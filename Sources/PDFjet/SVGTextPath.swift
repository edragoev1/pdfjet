/**
 * SVGTextPath.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// The values of a cubic curve across or down.
struct SVGCubic {
    var p0 = 0.0
    var p1 = 0.0
    var p2 = 0.0
    var p3 = 0.0

    /// Returns the value of the curve at t, and how fast it changes.
    func at(_ t: Double) -> (value: Double, change: Double) {
        var a = p0 + t*(p1 - p0)
        var b = p1 + t*(p2 - p1)
        let c = p2 + t*(p3 - p2)
        a = a + t*(b - a)
        b = b + t*(c - b)
        return (a + t*(b - a), b - a)
    }
}

/// The path of a textPath element, in the user space of its text: its lines and
/// curves, each with how far along the path it starts.
final class SVGCurve {
    /// How many chords the length of a curve is measured along.
    static let STEPS = 16

    /// What the path of a textPath is read once for.
    struct Key: Hashable {
        let source: ObjectIdentifier
        let reversed: Bool
    }

    /// A line, whose points are the first two, or a curve.
    struct Piece {
        var x: SVGCubic
        var y: SVGCubic
        var line: Bool
        var start = 0.0     // How far along the path it starts
        var length = 0.0    // How long it is

        // Returns how far along the curve each of its chords starts, and how long
        // the curve is.
        func lengths() -> [Double] {
            var lengths = [Double](repeating: 0.0, count: SVGCurve.STEPS + 1)
            var px = x.p0
            var py = y.p0
            for i in 1...SVGCurve.STEPS {
                let t = Double(i) / Double(SVGCurve.STEPS)
                let toX = x.at(t).value
                let toY = y.at(t).value
                lengths[i] = lengths[i - 1] + SVGCurve.distance(toX - px, toY - py)
                px = toX
                py = toY
            }
            return lengths
        }

        // Returns the point of the piece at t, from 0 to 1, and the way it goes
        // there.
        func at(_ t: Double) -> (x: Double, y: Double, dx: Double, dy: Double) {
            if line {
                let dx = x.p1 - x.p0
                let dy = y.p1 - y.p0
                return (x.p0 + t*dx, y.p0 + t*dy, dx, dy)
            }
            let (px, dx) = x.at(t)
            let (py, dy) = y.at(t)
            return (px, py, dx, dy)
        }
    }

    private(set) var pieces = [Piece]()
    private(set) var length = 0.0
    private(set) var endX = 0.0     // Where the text after the textPath goes on
    private(set) var endY = 0.0
    var given = 0.0                 // The pathLength of the path, or 0

    /// Returns nil for a path of no length.
    init?(_ operations: [PathOp]) {
        var x = 0.0
        var y = 0.0
        var startX = 0.0
        var startY = 0.0
        for op in operations {
            var toX = Double(op.x)
            var toY = Double(op.y)
            switch op.cmd {
            case "M":
                startX = toX
                startY = toY
            case "L", "Z":
                if op.cmd == "Z" {
                    toX = startX
                    toY = startY
                }
                add(Piece(x: SVGCubic(p0: x, p1: toX), y: SVGCubic(p0: y, p1: toY), line: true,
                        length: SVGCurve.distance(toX - x, toY - y)))
            case "C":
                var piece = Piece(x: SVGCubic(p0: x, p1: Double(op.x1), p2: Double(op.x2), p3: toX),
                        y: SVGCubic(p0: y, p1: Double(op.y1), p2: Double(op.y2), p3: toY), line: false)
                piece.length = piece.lengths()[SVGCurve.STEPS]
                add(piece)
            default:
                break
            }
            x = toX
            y = toY
        }
        endX = x
        endY = y
        if pieces.isEmpty || length.isInfinite {
            return nil
        }
    }

    private func add(_ piece: Piece) {
        if !(piece.length > 0.0) || piece.length.isInfinite {
            return      // Nothing can be on it, and it has no direction
        }
        var piece = piece
        piece.start = length
        length += piece.length
        pieces.append(piece)
    }

    /// Returns the length of the vector. Not SVGGradient.hypot, whose last bit is
    /// another.
    static func distance(_ x: Double, _ y: Double) -> Double {
        return (x*x + y*y).squareRoot()
    }

    /// Returns the point of the path that far along it, and the cosine and the
    /// sine of the way it goes there, or nil before its start and past its end.
    func at(_ distance: Double) -> (x: Double, y: Double, cos: Double, sin: Double)? {
        if !(distance >= 0.0 && distance <= length) {
            return nil
        }
        // The first piece that starts past it, and the one before that
        var low = 0
        var high = pieces.count
        while low < high {
            let middle = (low + high) / 2
            if pieces[middle].start > distance {
                high = middle
            } else {
                low = middle + 1
            }
        }
        let piece = pieces[low - 1]
        let along = SVGState.goMin(distance - piece.start, piece.length)
        var t = along / piece.length
        if !piece.line {
            let steps = Double(SVGCurve.STEPS)
            let lengths = piece.lengths()
            var step = 1
            while step < SVGCurve.STEPS && lengths[step] < along {
                step += 1
            }
            let chord = lengths[step] - lengths[step - 1]
            t = Double(step - 1) / steps
            if chord > 0.0 {
                t += (along - lengths[step - 1]) / chord / steps
            }
        }
        var (x, y, dx, dy) = piece.at(t)
        if dx == 0.0 && dy == 0.0 {
            // The end of a curve whose control point is there too
            (_, _, dx, dy) = piece.at((t > 0.5) ? t - 1e-3 : t + 1e-3)
        }
        let length = SVGCurve.distance(dx, dy)
        if !(length > 0.0) {
            return (x, y, 1.0, 0.0)
        }
        return (x, y, dx / length, dy / length)
    }
}

/// A textPath element: its path, and how far along it its text starts.
final class SVGTextCurve {
    let curve: SVGCurve
    let start: Double

    init(_ curve: SVGCurve, _ start: Double) {
        self.curve = curve
        self.start = start
    }
}

/// A character of a text on a path, with the marks on it: where it starts, on
/// its baseline, which way it goes, and its width.
struct SVGLetter {
    var text = ""
    var x = 0.0
    var y = 0.0
    var cos = 1.0
    var sin = 0.0
    var width: Float = 0.0
    var stretch = 1.0       // How much wider than it is it is drawn

    // The matrix from the space of the letter, where it starts at 0,0, to that of
    // the text.
    var matrix: [Double] {
        return [cos*stretch, sin*stretch, -sin, cos, x, y]
    }
}

/// A string of a text and the text matrix it is drawn with.
struct SVGTextPiece {
    let text: String
    var matrix: [Float]
}

extension SVGText.Run {
    /// Places the letters of the run, once the run is placed: on its path, as if that
    /// were a line, each with the middle of its width on the path and turned the way
    /// the path goes there, or in a line. One whose middle is before the start of the
    /// path or past its end is not drawn.
    func placeLetters() {
        var placed = [SVGLetter]()
        let clusters = SVGText.clusters(drawn())
        placed.reserveCapacity(clusters.count)
        var along = Double(px)
        let down = Double(py)
        var turnCos = 1.0
        var turnSin = 0.0
        if turn != 0.0 {
            let radians = turn * Double.pi / 180.0
            turnSin = SVGState.steady(Foundation.sin(radians))
            turnCos = SVGState.steady(Foundation.cos(radians))
        }
        for (i, cluster) in clusters.enumerated() {
            let width = font!.stringWidth(fontSize, cluster)
            var letter = SVGLetter(text: cluster, x: along, y: down, width: width, stretch: stretch)
            let half = Double(width) * stretch / 2.0
            let middle = along + half
            along += spaced(clusters, i)
            if let curve = curve {
                guard let at = curve.curve.at(middle), !SVGState.equal(cluster, " ") else {
                    continue
                }
                letter.cos = at.cos
                letter.sin = at.sin
                letter.x = at.x - at.cos*half - at.sin*down
                letter.y = at.y - at.sin*half + at.cos*down
            }
            if turn != 0.0 {
                let cos = letter.cos
                let sin = letter.sin
                letter.cos = cos*turnCos - sin*turnSin
                letter.sin = sin*turnCos + cos*turnSin
            }
            placed.append(letter)
        }
        letters = placed
    }

    /// Returns how far the next of the characters is from one of them, the
    /// kerning between them in it.
    func advance(_ clusters: [String], _ i: Int) -> Float {
        if i + 1 == clusters.count {
            return font!.stringWidth(fontSize, clusters[i])
        }
        return font!.stringWidth(fontSize, clusters[i] + clusters[i + 1])
                - font!.stringWidth(fontSize, clusters[i + 1])
    }

    /// Returns the corners of the run, from above its baseline to below it, or
    /// those of each of its letters placed one by one, in the user space of the text.
    func corners(_ above: Float, _ below: Float) -> [(Float, Float)] {
        guard let letters = letters else {
            return [(px, py - above), (px + width, py - above), (px, py + below), (px + width, py + below)]
        }
        var corners = [(Float, Float)]()
        corners.reserveCapacity(4*letters.count)
        for letter in letters {
            let m = letter.matrix
            corners.append(SVGReader.transform(m, 0.0, -above))
            corners.append(SVGReader.transform(m, letter.width, -above))
            corners.append(SVGReader.transform(m, 0.0, below))
            corners.append(SVGReader.transform(m, letter.width, below))
        }
        return corners
    }
}

extension SVGText {
    /// Returns true for a mark, a joiner or what else is not drawn, which stay with
    /// the character before them.
    static func isAttached(_ ch: Unicode.Scalar) -> Bool {
        return Page.isMark(Int(ch.value)) || Font.isJoinerOrRLM(ch.value) || Font.isIgnorable(Int(ch.value))
    }

    /// Returns the characters of the string, each with the marks, the joiners and
    /// what else is not drawn after it.
    static func clusters(_ text: String) -> [String] {
        var clusters = [String]()
        var cluster = String.UnicodeScalarView()
        for ch in text.unicodeScalars {
            if !cluster.isEmpty && !isAttached(ch) {
                clusters.append(String(cluster))
                cluster = String.UnicodeScalarView()
            }
            cluster.append(ch)
        }
        if !cluster.isEmpty {
            clusters.append(String(cluster))
        }
        return clusters
    }
}

extension SVGReader {
    /// Returns the path of a textPath element and where its text starts on it, or
    /// nil for one with no path, whose text is not drawn: its path attribute, or
    /// the shape its href names, with the transform of the shape.
    @inline(never)
    func textCurve(_ node: PDFjetXMLNode, _ state: SVGState) throws -> SVGTextCurve? {
        let reversed = SVGState.trimSpace(node.getAttribute("side") ?? "") == "right"
        let data = node.getAttribute("path")
        guard let source = (data != nil) ? node : ids[SVGReader.href(node)] else {
            return nil
        }
        let key = SVGCurve.Key(source: ObjectIdentifier(source), reversed: reversed)
        var read = curves[key]
        if read == nil {
            read = .some(try readCurve(source, data, reversed, state))
            curves[key] = read
        }
        guard let curve = read! else {
            return nil
        }
        var start = 0.0
        let offset = SVGState.trimSpace(SVGReader.short(node.getAttribute("startOffset") ?? ""))
        if SVGState.hasSuffix(offset, "%") {
            if let value = SVGState.parseDouble(SVGState.string(offset.unicodeScalars.dropLast())) {
                start = value/100.0 * curve.length
            }
        } else {
            let value = SVGReader.textLength(offset, state)
            if !value.isNaN {
                start = value
                if curve.given > 0.0 {
                    start = value*curve.length / curve.given
                }
            }
        }
        return SVGTextCurve(curve, start.isFinite ? start : 0.0)
    }

    // Reads the path data, or the shape of the element when there is none.
    private func readCurve(_ source: PDFjetXMLNode, _ data: String?, _ reversed: Bool,
            _ state: SVGState) throws -> SVGCurve? {
        var name = "path"
        var attributes = [String: String]()
        if let data = data {
            attributes["d"] = data
        } else {
            var order = [String]()
            name = source.getLocalName()
            attributes = SVGReader.attributes(source, &order)
        }
        let path = SVGState()
        path.viewport = state.viewport
        var operations = SVGReader.shapeOperations(name, attributes, path)
        if let matrix = SVGState.parseTransform(attributes["transform"] ?? "", nil) {
            SVGReader.transform(matrix, operations)
        }
        if reversed {
            operations = SVGReader.reversed(operations)
        }
        let curve = SVGCurve(operations)
        if let given = SVGState.parseLength(attributes["pathLength"] ?? ""), given > 0.0 {
            curve?.given = Double(given)
        }
        return curve
    }
}

extension SVGImage {
    /// Returns what is drawn of the run on the page: its characters, or each of
    /// its letters placed one by one.
    func textPieces(_ text: SVGText, _ run: SVGText.Run, _ page: Page) -> [SVGTextPiece] {
        guard let letters = run.letters else {
            return [SVGTextPiece(text: run.drawn(),
                    matrix: textMatrix(text.matrix, Double(run.px), Double(run.py), page))]
        }
        return letters.map { letter in
            var m = SVGState.multiply(text.matrix, letter.matrix)
            m[4] = 0.0
            m[5] = 0.0
            var piece = SVGTextPiece(text: letter.text, matrix: textMatrix(m, 0.0, 0.0, page))
            // Where it starts, as a run that is not on a path
            let at = textMatrix(text.matrix, letter.x, letter.y, page)
            piece.matrix[4] = at[4]
            piece.matrix[5] = at[5]
            return piece
        }
    }
}   // End of SVGTextPath.swift
