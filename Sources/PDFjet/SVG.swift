/**
 * SVG.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// Converts SVG path data to PDF path operations.
class SVG {

    // Capital letter commands use absolute coordinates, small letter commands
    // relative ones: moveto, lineto, horizontal and vertical lineto, quadratic
    // curveto and the smooth one, cubic curveto and the smooth one, elliptical
    // arc and close path.
    fileprivate static func isCommand(_ ch: UInt8) -> Bool {
        switch ch | 0x20 {      // In lower case; no other character becomes one of these letters
        case UInt8(ascii: "m"), UInt8(ascii: "l"), UInt8(ascii: "h"), UInt8(ascii: "v"),
                UInt8(ascii: "q"), UInt8(ascii: "t"), UInt8(ascii: "c"), UInt8(ascii: "s"),
                UInt8(ascii: "a"), UInt8(ascii: "z"):
            return true
        default:
            return false
        }
    }

    // Returns true when the character separates the numbers of path data: the
    // white space of SVG 1.1 section 8.3.9, which is the white space of XML.
    // Path data is often written over several lines.
    fileprivate static func isSpace(_ ch: UInt8) -> Bool {
        return ch == 0x20 || ch == 0x09 || ch == 0x0A || ch == 0x0D
    }

    // Returns how many numbers a command of path data takes, once or more often.
    fileprivate static func argumentCount(_ command: UInt8) -> Int {
        switch command | 0x20 {
        case UInt8(ascii: "m"), UInt8(ascii: "l"), UInt8(ascii: "t"):
            return 2
        case UInt8(ascii: "h"), UInt8(ascii: "v"):
            return 1
        case UInt8(ascii: "q"), UInt8(ascii: "s"):
            return 4
        case UInt8(ascii: "c"):
            return 6
        case UInt8(ascii: "a"):
            return 7
        default:
            return 0
        }
    }

    // Returns where the text goes on after white space.
    static func skipSpaces(_ text: [UInt8], _ start: Int) -> Int {
        var i = start
        while i < text.count && isSpace(text[i]) {
            i += 1
        }
        return i
    }

    // Returns the end of the number that starts there, as SVG 1.1 section 8.3.9
    // writes it: sign, digits, point and exponent, or the start when none does.
    // What follows may start another number, as in 10-3 and 1.5.5, or be an
    // error, as in 5px.
    static func numberEnd(_ text: [UInt8], _ start: Int) -> Int {
        func digits(_ start: Int) -> Int {
            var i = start
            while i < text.count && text[i] >= 0x30 && text[i] <= 0x39 {        // 0 to 9
                i += 1
            }
            return i
        }
        func isSign(_ i: Int) -> Bool {
            return i < text.count && (text[i] == UInt8(ascii: "-") || text[i] == UInt8(ascii: "+"))
        }
        var first = isSign(start) ? start + 1 : start
        var end = digits(first)
        var count = end - first
        if end < text.count && text[end] == UInt8(ascii: ".") {
            let point = end
            end = digits(point + 1)
            count += end - point - 1
        }
        if count == 0 {
            return start
        }
        if end < text.count && text[end] | 0x20 == UInt8(ascii: "e") {
            first = isSign(end + 1) ? end + 2 : end + 1
            let last = digits(first)
            if last > first {
                end = last
            }
        }
        return end
    }

    /// The path operations of SVG path data, one by one, each when its arguments
    /// are read, so that toPDF converts each before the next is read: a list of
    /// all, with a string for each number, took a gigabyte for a path of 19 MB.
    /// It ends at the first error, after what is before it, as browsers do.
    // The path is read by its bytes, as every character of path data is ASCII.
    struct Operations: Sequence, IteratorProtocol {
        private let path: [UInt8]
        private var i: Int
        private var failed = false

        init(_ path: String) {
            self.path = Array(path.utf8)
            self.i = SVG.skipSpaces(self.path, 0)
        }

        mutating func next() -> PathOp? {
            if failed || i >= path.count || !SVG.isCommand(path[i]) {
                return nil
            }
            let op = PathOp(Character(Unicode.Scalar(path[i])))
            let count = SVG.argumentCount(path[i])
            i = SVG.skipSpaces(path, i + 1)
            while count > 0 {
                let argument = op.args.count % count
                if !op.args.isEmpty && argument == 0 && (i == path.count || SVG.isCommand(path[i])) {
                    break
                }
                var end = SVG.numberEnd(path, i)
                if count == 7 && (argument == 3 || argument == 4) {
                    // A flag of an arc is one character, which needs no
                    // separator from what follows: 10 10 0 0120 20
                    end = i
                    if i < path.count && (path[i] == 0x30 || path[i] == 0x31) {     // 0 or 1
                        end += 1
                    }
                }
                if end == i {
                    failed = true
                    op.args.removeLast(argument)
                    if op.args.isEmpty {
                        return nil
                    }
                    break
                }
                op.args.append(String(decoding: path[i..<end], as: UTF8.self))
                i = SVG.skipSpaces(path, end)
                if i < path.count && path[i] == UInt8(ascii: ",") {
                    i = SVG.skipSpaces(path, i + 1)
                }
            }
            return op
        }
    }

    /// Parses SVG path data into path operations.
    static func getOperations(_ path: String) -> Operations {
        return Operations(path)
    }

    /// Returns the numbers of a list, up to the first error, and whether there is
    /// none.
    static func points(_ list: String) -> (numbers: [Double], valid: Bool) {
        let text = Array(list.utf8)
        var numbers = [Double]()
        var i = skipSpaces(text, 0)
        var comma = false
        while i < text.count {
            let end = numberEnd(text, i)
            guard end > i, let number = Double(String(decoding: text[i..<end], as: UTF8.self)),
                    number.isFinite else {
                return (numbers, false)
            }
            numbers.append(number)
            i = skipSpaces(text, end)
            comma = i < text.count && text[i] == UInt8(ascii: ",")
            if comma {
                i = skipSpaces(text, i + 1)
            }
        }
        return (numbers, !comma)
    }

    /// Returns the argument as a number, and throws when it is not one, as the
    /// other ports fail on such path data rather than stopping the program.
    /// A number is one of SVG's grammar alone, and not the others Float(_:)
    /// reads, as 0x1p3, inf or nan. A number past the range of a Float, such as
    /// 1e40, which Float(_:) makes an infinity, is refused too, as Go's
    /// ParseFloat refuses it.
    private static func number(_ args: [String], _ i: Int) throws -> Float {
        // A number of SVG's grammar, and no other that the parser of the language
        // reads, so that the four ports read the same numbers (the review of
        // 9 October 2026)
        guard i < args.count, isSVGNumber(args[i]), let value = Float(args[i]) else {
            throw PDFjetError(message: "Invalid path data: " +
                    (i < args.count ? args[i] : "missing argument"))
        }
        // A number is finite: an infinity or NaN, written as such or past the
        // range of a Float, is refused, in the four ports alike.
        if !value.isFinite {
            throw PDFjetError(message: "Invalid path data: " + args[i])
        }
        return value
    }

    /// Returns whether the text is a number as SVG writes one: a sign or none,
    /// digits with a fraction or a fraction alone, and an exponent or none.
    static func isSVGNumber(_ text: String) -> Bool {
        let bytes = Array(text.utf8)
        var i = 0
        func isDigit(_ at: Int) -> Bool {
            return at < bytes.count && bytes[at] >= 0x30 && bytes[at] <= 0x39     // 0 to 9
        }
        if i < bytes.count && (bytes[i] == 0x2B || bytes[i] == 0x2D) {         // + or -
            i += 1
        }
        var digits = 0
        while isDigit(i) {
            digits += 1
            i += 1
        }
        if i < bytes.count && bytes[i] == 0x2E {                                // .
            i += 1
            while isDigit(i) {
                digits += 1
                i += 1
            }
        }
        if digits == 0 {
            return false
        }
        if i < bytes.count && (bytes[i] == 0x65 || bytes[i] == 0x45) {         // e or E
            i += 1
            if i < bytes.count && (bytes[i] == 0x2B || bytes[i] == 0x2D) {
                i += 1
            }
            var exponent = 0
            while isDigit(i) {
                exponent += 1
                i += 1
            }
            if exponent == 0 {
                return false
            }
        }
        return i == bytes.count
    }

    /// Converts SVG path operations to PDF path operations, and throws if an
    /// argument of an operation is not a number.
    static func toPDF<S: Sequence>(_ list: S) throws -> [PathOp] where S.Element == PathOp {
        let (operations, error) = toPDFUpToError(list)
        if let error = error {
            throw error
        }
        return operations
    }

    /// Converts SVG path operations to PDF path operations, and returns those up
    /// to an argument of an operation that is not a number, with its error.
    static func toPDFUpToError<S: Sequence>(_ list: S) -> ([PathOp], Error?) where S.Element == PathOp {
        var operations = [PathOp]()
        do {
            try convert(list, &operations)
        } catch {
            return (operations, error)
        }
        return (operations, nil)
    }

    private static func convert<S: Sequence>(_ list: S, _ operations: inout [PathOp]) throws
            where S.Element == PathOp {
        // The current point starts at the origin: path data that begins with a
        // command that needs one is drawn from there rather than stopping.
        var lastOp = PathOp(" ")
        var x0: Float = 0.0 // Start of subpath
        var y0: Float = 0.0
        for op in list {
            // A command after Z other than a moveto starts the next subpath at
            // the start of the one it closed, as SVG 1.1 section 8.3.3 says.
            if lastOp.cmd == "Z" && op.cmd != "M" && op.cmd != "m" && op.cmd != "Z" && op.cmd != "z" {
                let pathOp = PathOp("M", x0, y0)
                pathOp.inner = true
                operations.append(pathOp)
                lastOp = pathOp
            }
            let first = operations.count
            if op.cmd == "M" || op.cmd == "m" {
                var i: Int = 0
                while i <= (op.args.count - 2) {
                    let pathOp: PathOp
                    var x = try number(op.args, i)
                    var y = try number(op.args, i + 1)
                    if op.cmd == "m" {
                        x += lastOp.x
                        y += lastOp.y
                    }
                    if i == 0 {
                        x0 = x
                        y0 = y
                        pathOp = PathOp("M", x, y)
                    } else {
                        pathOp = PathOp("L", x, y)
                    }
                    operations.append(pathOp)
                    lastOp = pathOp
                    i += 2
                }
            } else if op.cmd == "L" || op.cmd == "l" {
                var i: Int = 0
                while i <= (op.args.count - 2) {
                    var x = try number(op.args, i)
                    var y = try number(op.args, i + 1)
                    if op.cmd == "l" {
                        x += lastOp.x
                        y += lastOp.y
                    }
                    let pathOp = PathOp("L", x, y)
                    operations.append(pathOp)
                    lastOp = pathOp
                    i += 2
                }
            } else if op.cmd == "H" || op.cmd == "h" {
                var i: Int = 0
                while i < op.args.count {
                    var x = try number(op.args, i)
                    if op.cmd == "h" {
                        x += lastOp.x
                    }
                    let pathOp = PathOp("L", x, lastOp.y)
                    operations.append(pathOp)
                    lastOp = pathOp
                    i += 1
                }
            } else if op.cmd == "V" || op.cmd == "v" {
                var i: Int = 0
                while i < op.args.count {
                    var y = try number(op.args, i)
                    if op.cmd == "v" {
                        y += lastOp.y
                    }
                    let pathOp = PathOp("L", lastOp.x, y)
                    operations.append(pathOp)
                    lastOp = pathOp
                    i += 1
                }
            } else if op.cmd == "Q" || op.cmd == "q" {
                var i: Int = 0
                while i <= (op.args.count - 4) {
                    let pathOp = PathOp("C")
                    var x1 = try number(op.args, i)
                    var y1 = try number(op.args, i + 1)
                    var x = try number(op.args, i + 2)
                    var y = try number(op.args, i + 3)
                    if op.cmd == "q" {
                        x1 += lastOp.x
                        y1 += lastOp.y
                        x += lastOp.x
                        y += lastOp.y
                    }
                    // Save the original control point
                    pathOp.x1q = x1
                    pathOp.y1q = y1
                    // Calculate the coordinates of the cubic control points
                    let x1c = lastOp.x + (2.0/3.0)*(x1 - lastOp.x)
                    let y1c = lastOp.y + (2.0/3.0)*(y1 - lastOp.y)
                    let x2c = x + (2.0/3.0)*(x1 - x)
                    let y2c = y + (2.0/3.0)*(y1 - y)
                    pathOp.setCubicPoints(x1c, y1c, x2c, y2c, x, y)
                    operations.append(pathOp)
                    lastOp = pathOp
                    i += 4
                }
            } else if op.cmd == "T" || op.cmd == "t" {
                var i: Int = 0
                while i <= (op.args.count - 2) {
                    let pathOp = PathOp("C")
                    // The control point is the reflection of that of the curve
                    // before, if it is a quadratic one, and else the current point.
                    var x1 = lastOp.x
                    var y1 = lastOp.y
                    if lastOp.from == "Q" || lastOp.from == "T" {
                        x1 = 2*lastOp.x - lastOp.x1q
                        y1 = 2*lastOp.y - lastOp.y1q
                    }
                    pathOp.x1q = x1
                    pathOp.y1q = y1
                    var x = try number(op.args, i)
                    var y = try number(op.args, i + 1)
                    if op.cmd == "t" {
                        x += lastOp.x
                        y += lastOp.y
                    }
                    // Calculate the coordinates of the cubic control points
                    let x1c = lastOp.x + (2.0/3.0)*(x1 - lastOp.x)
                    let y1c = lastOp.y + (2.0/3.0)*(y1 - lastOp.y)
                    let x2c = x + (2.0/3.0)*(x1 - x)
                    let y2c = y + (2.0/3.0)*(y1 - y)
                    pathOp.setCubicPoints(x1c, y1c, x2c, y2c, x, y)
                    // Each pair of numbers is another T, whose next one
                    // reflects its control point too, as SVG 1.1 section
                    // 8.3.7 says.
                    pathOp.from = "T"
                    operations.append(pathOp)
                    lastOp = pathOp
                    i += 2
                }
            } else if op.cmd == "C" || op.cmd == "c" {
                var i: Int = 0
                while i <= (op.args.count - 6) {
                    let pathOp = PathOp("C")
                    var x1 = try number(op.args, i)
                    var y1 = try number(op.args, i + 1)
                    var x2 = try number(op.args, i + 2)
                    var y2 = try number(op.args, i + 3)
                    var x = try number(op.args, i + 4)
                    var y = try number(op.args, i + 5)
                    if op.cmd == "c" {
                        x1 += lastOp.x
                        y1 += lastOp.y
                        x2 += lastOp.x
                        y2 += lastOp.y
                        x += lastOp.x
                        y += lastOp.y
                    }
                    pathOp.setCubicPoints(x1, y1, x2, y2, x, y)
                    operations.append(pathOp)
                    lastOp = pathOp
                    i += 6
                }
            } else if op.cmd == "S" || op.cmd == "s" {
                var i: Int = 0
                while i <= (op.args.count - 4) {
                    let pathOp = PathOp("C")
                    // The first control point is the reflection of the second
                    // of the curve before, if it is a cubic one, and else the
                    // current point.
                    var x1 = lastOp.x
                    var y1 = lastOp.y
                    if lastOp.from == "C" || lastOp.from == "S" {
                        x1 = 2*lastOp.x - lastOp.x2
                        y1 = 2*lastOp.y - lastOp.y2
                    }
                    var x2 = try number(op.args, i)
                    var y2 = try number(op.args, i + 1)
                    var x = try number(op.args, i + 2)
                    var y = try number(op.args, i + 3)
                    if op.cmd == "s" {
                        x2 += lastOp.x
                        y2 += lastOp.y
                        x += lastOp.x
                        y += lastOp.y
                    }
                    pathOp.setCubicPoints(x1, y1, x2, y2, x, y)
                    // Each set of four numbers is another S, whose next one
                    // reflects its control point too, as SVG 1.1 section
                    // 8.3.6 says.
                    pathOp.from = "S"
                    operations.append(pathOp)
                    lastOp = pathOp
                    i += 4
                }
            } else if op.cmd == "A" || op.cmd == "a" {
                var i: Int = 0
                while i <= (op.args.count - 7) {
                    let rx = try number(op.args, i)
                    let ry = try number(op.args, i + 1)
                    let rotation = try number(op.args, i + 2)
                    let largeArc = op.args[i + 3] == "1"
                    let sweep = op.args[i + 4] == "1"
                    if !largeArc && op.args[i + 3] != "0" || !sweep && op.args[i + 4] != "0" {
                        throw PDFjetError(message: "Invalid arc flags: " + op.args[i + 3] + " " + op.args[i + 4])
                    }
                    var x = try number(op.args, i + 5)
                    var y = try number(op.args, i + 6)
                    if op.cmd == "a" {
                        x += lastOp.x
                        y += lastOp.y
                    }
                    lastOp = addArc(&operations, lastOp, rx, ry, rotation, largeArc, sweep, x, y)
                    i += 7
                }
            } else if op.cmd == "Z" || op.cmd == "z" {
                let pathOp = PathOp("Z")
                pathOp.x = x0
                pathOp.y = y0
                operations.append(pathOp)
                lastOp = pathOp
            }
            let from = Character(op.cmd.uppercased())
            for pathOp in operations[first...] {
                pathOp.from = from
            }
        }
    }

    /// Appends the cubic curves that draw the elliptical arc from the current
    /// point to (x, y), as SVG 1.1 section F.6.5 describes: the arc is split
    /// into pieces of at most a quarter turn, each approximated by one curve.
    /// Returns the last operation appended, or lastOp when the arc is empty.
    private static func addArc(_ operations: inout [PathOp], _ lastOp: PathOp,
            _ rx: Float, _ ry: Float, _ rotation: Float, _ largeArc: Bool, _ sweep: Bool,
            _ x: Float, _ y: Float) -> PathOp {
        let x1 = lastOp.x
        let y1 = lastOp.y
        if x1 == x && y1 == y {
            return lastOp
        }
        var rx = abs(rx)
        var ry = abs(ry)
        if rx == 0.0 || ry == 0.0 {
            let line = PathOp("L", x, y)
            operations.append(line)
            return line
        }
        let phi = Double(rotation) * Double.pi / 180.0
        let cosPhi = cos(phi)
        let sinPhi = sin(phi)
        let dx = Double(x1 - x) / 2.0
        let dy = Double(y1 - y) / 2.0
        let x1p = cosPhi * dx + sinPhi * dy
        let y1p = -sinPhi * dx + cosPhi * dy
        let lambda = (x1p * x1p) / (Double(rx) * Double(rx)) + (y1p * y1p) / (Double(ry) * Double(ry))
        if lambda > 1.0 {
            rx *= Float(lambda.squareRoot())
            ry *= Float(lambda.squareRoot())
        }
        // The center is on the line through the middle of the chord, this far
        // from it. Radii that were scaled to fit put it on the chord itself: the
        // arc is half the ellipse, and what follows is exact. Computing it there
        // would be the square root of the difference of two nearly equal numbers,
        // which the ports do not round alike.
        var coef = 0.0
        if lambda <= 1.0 {
            let rx2 = Double(rx) * Double(rx)
            let ry2 = Double(ry) * Double(ry)
            let num = rx2 * ry2 - rx2 * y1p * y1p - ry2 * x1p * x1p
            let den = rx2 * y1p * y1p + ry2 * x1p * x1p
            coef = max(0.0, num / den).squareRoot()
            if largeArc == sweep {
                coef = -coef
            }
        }
        let cxp = coef * Double(rx) * y1p / Double(ry)
        let cyp = -coef * Double(ry) * x1p / Double(rx)
        let cx = cosPhi * cxp - sinPhi * cyp + Double(x1 + x) / 2.0
        let cy = sinPhi * cxp + cosPhi * cyp + Double(y1 + y) / 2.0
        let ux = (x1p - cxp) / Double(rx)
        let uy = (y1p - cyp) / Double(ry)
        let vx = (-x1p - cxp) / Double(rx)
        let vy = (-y1p - cyp) / Double(ry)
        let theta = atan2(uy, ux)
        var delta = atan2(ux * vy - uy * vx, ux * vx + uy * vy)
        if !sweep && delta > 0.0 {
            delta -= 2.0 * Double.pi
        } else if sweep && delta < 0.0 {
            delta += 2.0 * Double.pi
        }
        // The arc is drawn in pieces of at most a quarter turn. A sweep that is
        // a whole number of quarter turns is not split once more for a rounding
        // error: it is computed with atan2, whose last bit differs between the
        // ports, so that the same arc would be drawn with another number of
        // curves in each.
        let quarters = abs(delta) / (Double.pi / 2.0)
        // Radii scaled up past what a Float holds, or end points whose
        // difference is past it, make the sweep NaN: the arc is left out, as
        // the other ports leave it, and not converted to an Int, which traps
        // (review of 11 October 2026, #36).
        if !quarters.isFinite {
            return lastOp
        }
        var segments = Int((quarters - 1e-9).rounded(.up))
        if segments < 1 && quarters > 0.0 {
            segments = 1    // A sweep smaller than the tolerance is still one piece.
        }
        if segments == 0 {
            return lastOp
        }
        let step = delta / Double(segments)
        let t = 4.0 / 3.0 * tan(step / 4.0)
        var pathOp = lastOp
        for i in 0..<segments {
            let a1 = theta + Double(i) * step
            let a2 = a1 + step
            let p1x = cos(a1)
            let p1y = sin(a1)
            let p2x = cos(a2)
            let p2y = sin(a2)
            let c1 = onEllipse(cx, cy, Double(rx), Double(ry), cosPhi, sinPhi, p1x - t * p1y, p1y + t * p1x)
            let c2 = onEllipse(cx, cy, Double(rx), Double(ry), cosPhi, sinPhi, p2x + t * p2y, p2y - t * p2x)
            let p2 = (i == segments - 1) ?
                    [x, y] : onEllipse(cx, cy, Double(rx), Double(ry), cosPhi, sinPhi, p2x, p2y)
            pathOp = PathOp("C")
            pathOp.setCubicPoints(c1[0], c1[1], c2[0], c2[1], p2[0], p2[1])
            pathOp.inner = i < segments - 1
            operations.append(pathOp)
        }
        return pathOp
    }

    // Maps a point of the unit circle to the ellipse with the center
    // (cx, cy), the radii rx and ry and the rotation with the given cosine and sine.
    private static func onEllipse(_ cx: Double, _ cy: Double, _ rx: Double, _ ry: Double,
            _ cosPhi: Double, _ sinPhi: Double, _ u: Double, _ v: Double) -> [Float] {
        return [
                Float(cx + rx * u * cosPhi - ry * v * sinPhi),
                Float(cy + rx * u * sinPhi + ry * v * cosPhi)]
    }
}
