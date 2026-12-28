/**
 * SVGGradient.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

// The gradients of an SVG file, drawn as the shadings of a PDF: a
// linearGradient as an axial shading (ShadingType 2) and a radialGradient as a
// radial one (ShadingType 3), of their stops joined by a stitching function
// (FunctionType 3) of exponential ones (FunctionType 2), as the SVG 1.1
// specification, chapter 13, and the PDF specification, ISO 32000-1, 8.7.4.5
// and 7.10, describe them. The fill of a shape is the shading painted with sh
// inside the shape as a clip, so that it is drawn the same in a page, a
// stamp or a page that was read.

/// A stop of a gradient: where it is, from 0 to 1, its color and its opacity,
/// its stop-opacity times the alpha of its stop-color.
struct SVGStop {
    var offset = 0.0
    var color: Int32 = Color.black
    var opacity = 1.0
}

/// A gradient as its element and the gradients its href names give it: its
/// geometry, in the attributes it names, its units, transform, spread and
/// stops. A copy of it in other colors is made once, found by which one it is.
final class SVGGradient {
    // The spreadMethod of a gradient: what is drawn past its ends.
    static let SPREAD_PAD = 0
    static let SPREAD_REFLECT = 1
    static let SPREAD_REPEAT = 2

    // The most stops of a gradient that are read, and the most pieces of the
    // function of a shading: a gradient that repeats more is drawn padded.
    static let MAX_STOPS = 256
    static let MAX_SHADING_PIECES = 4096
    static let MAX_GRADIENT_COPIES = 512

    // The most pieces of the shadings of an SVG image, those of its fades
    // counted too, and the most it has drawn before its gradients that reflect
    // or repeat are drawn padded: a small file of many shapes, each filled
    // with a gradient of many copies, would make a PDF of hundreds of
    // megabytes. A fill past the most is drawn in the mean color of its stops,
    // as when it has no shading.
    static let MAX_IMAGE_PIECES = 65536
    static let MAX_IMAGE_COPYING = 32768

    var radial = false
    var userSpace = false                   // gradientUnits="userSpaceOnUse"
    var geometry = [String: String]()       // x1, y1, x2, y2, or cx, cy, r, fx, fy, fr, as given
    var transform = SVGState.identity
    var spread = SVGGradient.SPREAD_PAD
    var stops = [SVGStop]()

    func copy() -> SVGGradient {
        let copy = SVGGradient()
        copy.radial = radial
        copy.userSpace = userSpace
        copy.geometry = geometry
        copy.transform = transform
        copy.spread = spread
        copy.stops = stops
        return copy
    }

    /// Reads a number or a percentage, 50% as 0.5; empty or not a number is
    /// the given one.
    static func fraction(_ value: String, _ given: Double) -> Double {
        var value = SVGState.trimSpace(value)
        let percent = SVGState.hasSuffix(value, "%")
        if percent {
            value = SVGState.string(value.unicodeScalars.dropLast())
        }
        if value.isEmpty {
            return given
        }
        guard let v = SVGState.parseDouble(value), v.isFinite else {
            return given
        }
        if percent {
            return v / 100.0
        }
        return v
    }

    /// Returns how the shape of the operations, in the user space of the
    /// state, is filled with the gradient, or nil when it is not drawn with
    /// it: a shape of no width or height for a gradient of objectBoundingBox,
    /// or a transform that flattens it.
    ///
    /// spent is the number of pieces of the shadings of the image so far,
    /// which the fill adds its own to.
    ///
    /// reach is how far from the shape is drawn, in its user space, for a
    /// stroke: a reflected or repeated gradient goes as far.
    func fill(_ state: SVGState, _ operations: [PathOp], _ reach: Double, _ spent: inout Int) -> SVGGradientFill? {
        let f = SVGGradientFill()
        f.alpha = stops[0].opacity
        var sum = 0.0
        var same = true
        for stop in stops {
            sum += stop.opacity
            if abs(stop.opacity - stops[0].opacity) > 1.0/512.0 {
                same = false
            }
        }
        if !same {
            f.alpha = sum / Double(stops.count)
        }
        // A gradient of one color and one opacity, of one stop or of stops of the
        // same color and opacity, is that color
        let last = stops[stops.count - 1]
        var oneColor = true
        for stop in stops {
            oneColor = oneColor && stop.color == last.color
        }
        if oneColor && same {
            f.solid = true
            f.color = last.color
            return f
        }
        // The space of the gradient's coordinates: the bounding box of the shape,
        // or the user space, and the gradientTransform in it
        var m = state.matrix
        var w = state.viewport[0]
        var h = state.viewport[1]
        if !userSpace {
            guard let (x0, y0, x1, y1) = SVGGradient.bounds(operations), x1 - x0 > 0.0, y1 - y0 > 0.0 else {
                return nil
            }
            m = SVGState.multiply(m, [x1 - x0, 0.0, 0.0, y1 - y0, x0, y0])
            w = 1.0
            h = 1.0
        }
        m = SVGState.multiply(m, transform)
        if m[0]*m[3] - m[1]*m[2] == 0.0 {
            return nil
        }
        func value(_ name: String, _ given: String, _ whole: Double) -> Double {
            let text = SVGState.trimSpace(geometry[name] ?? given)
            if !userSpace {
                return SVGGradient.fraction(text, SVGGradient.fraction(given, 0.0))
            }
            if SVGState.hasSuffix(text, "%") {
                return SVGGradient.fraction(text, 0.0) * whole
            }
            guard let length = SVGState.parseLength(text) else {
                return SVGGradient.fraction(given, 0.0) * whole
            }
            return Double(length)
        }
        let diagonal = (w*w + h*h).squareRoot() / 2.0.squareRoot()
        // The shape's points in the space of the gradient, for how far a reflected
        // or repeated gradient has to go
        let inverse = SVGGradient.inverse(m) ?? SVGState.identity
        var points: [[Double]]? = nil
        if spread != SVGGradient.SPREAD_PAD {
            points = SVGGradient.corners(operations, reach, SVGState.multiply(inverse, state.matrix))
        }
        var coords: [Double]
        var t0 = 0.0
        var t1 = 1.0
        if radial {
            let cx = value("cx", "50%", w)
            let cy = value("cy", "50%", h)
            let r = value("r", "50%", diagonal)
            var fx = cx
            var fy = cy
            if geometry["fx"] != nil {
                fx = value("fx", "50%", w)
            }
            if geometry["fy"] != nil {
                fy = value("fy", "50%", h)
            }
            var fr = value("fr", "0%", diagonal)
            if r <= 0.0 {
                f.solid = true
                f.color = last.color
                return f
            }
            fr = SVGState.goMax(0.0, SVGState.goMin(fr, r))
            // A repeat to the farthest point, when the focal circle is inside the
            // last one, so that the circles grow faster than they move
            let moved = SVGGradient.hypot(cx - fx, cy - fy)
            let grows = r - fr
            if let points = points, grows > moved {
                var far = 0.0
                for p in points {
                    far = SVGState.goMax(far, SVGGradient.hypot(p[0] - fx, p[1] - fy))
                }
                t1 = SVGState.goMax(1.0, ((far + fr) / (grows - moved)).rounded(.up))
            }
            f.coords = [fx, fy, fr, cx, cy, r]
            func circle(_ t: Double) -> [Double] {
                return [fx + t*(cx - fx), fy + t*(cy - fy), fr + t*(r - fr)]
            }
            coords = circle(t0) + circle(t1)
        } else {
            let x1 = value("x1", "0%", w)
            let y1 = value("y1", "0%", h)
            let x2 = value("x2", "100%", w)
            let y2 = value("y2", "0%", h)
            let dx = x2 - x1
            let dy = y2 - y1
            let length = dx*dx + dy*dy
            if length == 0.0 {
                f.solid = true
                f.color = last.color
                return f
            }
            if let points = points {
                var lo = Double.infinity
                var hi = -Double.infinity
                for p in points {
                    let t = ((p[0] - x1)*dx + (p[1] - y1)*dy) / length
                    lo = SVGState.goMin(lo, t)
                    hi = SVGState.goMax(hi, t)
                }
                t0 = SVGState.goMin(0.0, lo.rounded(.down))
                t1 = SVGState.goMax(1.0, hi.rounded(.up))
            }
            f.coords = [x1, y1, x2, y2]
            coords = [x1 + t0*dx, y1 + t0*dy, x1 + t1*dx, y1 + t1*dy]
        }
        var pieces = (t1 - t0)*Double(stops.count + 1)
        if t1 - t0 > Double(SVGGradient.MAX_GRADIENT_COPIES) || !(pieces <= Double(SVGGradient.MAX_SHADING_PIECES)) {
            return paddedFill(state, operations, &spent)
        }
        if !same {
            pieces = pieces*2.0    // The mask, as many pieces again
        }
        if spread != SVGGradient.SPREAD_PAD && Double(spent) + pieces > Double(SVGGradient.MAX_IMAGE_COPYING) {
            return paddedFill(state, operations, &spent)
        }
        if Double(spent) + pieces > Double(SVGGradient.MAX_IMAGE_PIECES) {
            return nil
        }
        spent += Int(pieces)
        f.spanCoords = coords
        f.span = (t0, t1)
        f.shading = shadingDictionary(coords, t0, t1, false)
        if !same {
            f.mask = shadingDictionary(coords, t0, t1, true)
            f.alpha = 1.0
        }
        f.matrix = m
        f.gradient = self
        return f
    }

    // fill for a gradient whose reflections or repeats would be too many to
    // draw: it is drawn padded instead.
    private func paddedFill(_ state: SVGState, _ operations: [PathOp], _ spent: inout Int) -> SVGGradientFill? {
        let padded = copy()
        padded.spread = SVGGradient.SPREAD_PAD
        return padded.fill(state, operations, 0.0, &spent)
    }

    // A piece of the function of a shading: from where to where, and its stops.
    private struct Piece {
        var from: Double
        var to: Double
        var s0: SVGStop
        var s1: SVGStop
    }

    /// Returns the entries of the shading of the gradient, of the coordinates
    /// and the values t0 to t1 of its function: the stops from 0 to 1, and,
    /// past them, their copies for a gradient that reflects or repeats, each
    /// copy a value of t long. The shading is of the stops' colors, or,
    /// opacity, of their opacities, in gray. Its tokens are separated by
    /// spaces, as the resources of a page that was read are read.
    func shadingDictionary(_ coords: [Double], _ t0: Double, _ t1: Double, _ opacity: Bool) -> String {
        var pieces = [Piece]()
        var k = t0
        while k < t1 {
            let reflected = spread == SVGGradient.SPREAD_REFLECT && Int64(abs(k)) % 2 == 1
            // The stops, from 0 to 1, the first color before the first stop and the
            // last one after the last
            var all = [SVGStop]()
            all.reserveCapacity(stops.count + 2)
            if stops[0].offset > 0.0 {
                all.append(SVGStop(offset: 0.0, color: stops[0].color, opacity: stops[0].opacity))
            }
            all.append(contentsOf: stops)
            let last = stops[stops.count - 1]
            if last.offset < 1.0 {
                all.append(SVGStop(offset: 1.0, color: last.color, opacity: last.opacity))
            }
            var i = 0
            while i + 1 < all.count {
                let a = all[i]
                let b = all[i + 1]
                i += 1
                if b.offset <= a.offset {
                    continue    // A hard edge: the next piece starts in the next color
                }
                if reflected {
                    pieces.append(Piece(from: k + 1.0 - b.offset, to: k + 1.0 - a.offset, s0: b, s1: a))
                } else {
                    pieces.append(Piece(from: k + a.offset, to: k + b.offset, s0: a, s1: b))
                }
            }
            k += 1.0
        }
        if spread == SVGGradient.SPREAD_REFLECT {
            // The pieces of a reflected copy run backwards: in order of where they start
            var i = 0
            while i < pieces.count {
                var j = i + 1
                while j < pieces.count && pieces[j].from < pieces[j - 1].from {
                    j += 1
                }
                var a = i
                var b = j - 1
                while a < b {
                    pieces.swapAt(a, b)
                    a += 1
                    b -= 1
                }
                i = j
            }
        }
        var buf = [UInt8]()
        buf.reserveCapacity(256 + pieces.count*96)
        func append(_ text: String) {
            buf.append(contentsOf: text.utf8)
        }
        func number(_ v: Double) {
            buf.append(contentsOf: FastFloat.toPreciseByteArray(Float(v)))
            buf.append(UInt8(ascii: " "))
        }
        func value(_ stop: SVGStop) {
            append("[ ")
            if opacity {
                number(stop.opacity)
            } else {
                let c = stop.color
                number(Double((c >> 16) & 0xFF) / 255.0)
                number(Double((c >> 8) & 0xFF) / 255.0)
                number(Double(c & 0xFF) / 255.0)
            }
            append("] ")
        }
        if coords.count == 4 {
            append("/ShadingType 2 ")
        } else {
            append("/ShadingType 3 ")
        }
        if opacity {
            append("/ColorSpace /DeviceGray /Coords [ ")
        } else {
            append("/ColorSpace /DeviceRGB /Coords [ ")
        }
        for v in coords {
            number(v)
        }
        append("] /Domain [ ")
        number(t0)
        number(t1)
        append("] /Function << /FunctionType 3 /Domain [ ")
        number(t0)
        number(t1)
        append("] /Functions [ ")
        for p in pieces {
            append("<< /FunctionType 2 /Domain [ 0 1 ] /C0 ")
            value(p.s0)
            append("/C1 ")
            value(p.s1)
            append("/N 1 >> ")
        }
        append("] /Bounds [ ")
        for p in pieces.dropFirst() {
            number(p.from)
        }
        append("] /Encode [ ")
        for _ in pieces {
            append("0 1 ")
        }
        append("] >> /Extend [ true true ]")
        return String(decoding: buf, as: UTF8.self)
    }

    /// Returns the bounding box of the shape of the operations, x0, y0, x1,
    /// y1: of its points and of the farthest reach of its curves, not of their
    /// control points; nil for one of no points.
    static func bounds(_ operations: [PathOp]) -> (Double, Double, Double, Double)? {
        var x0 = Double.infinity
        var y0 = Double.infinity
        var x1 = -Double.infinity
        var y1 = -Double.infinity
        func add(_ x: Double, _ y: Double) {
            x0 = SVGState.goMin(x0, x)
            y0 = SVGState.goMin(y0, y)
            x1 = SVGState.goMax(x1, x)
            y1 = SVGState.goMax(y1, y)
        }
        var px = 0.0
        var py = 0.0
        for op in operations {
            switch op.cmd {
            case "M", "L":
                add(Double(op.x), Double(op.y))
            case "C":
                let (ax, bx) = cubicReach(px, Double(op.x1), Double(op.x2), Double(op.x))
                let (ay, by) = cubicReach(py, Double(op.y1), Double(op.y2), Double(op.y))
                add(ax, ay)
                add(bx, by)
            default:
                continue
            }
            px = Double(op.x)
            py = Double(op.y)
        }
        if x0 <= x1 && y0 <= y1 {
            return (x0, y0, x1, y1)
        }
        return nil
    }

    // Returns the least and the greatest value of a cubic Bézier of the four
    // values, at its ends and where its derivative is zero.
    static func cubicReach(_ p0: Double, _ p1: Double, _ p2: Double, _ p3: Double) -> (Double, Double) {
        var lo = SVGState.goMin(p0, p3)
        var hi = SVGState.goMax(p0, p3)
        func at(_ t: Double) {
            let u = 1.0 - t
            let v = (u*u)*(u*p0) + (3.0*u)*(u*(t*p1)) + (3.0*u)*(t*(t*p2)) + (t*t)*(t*p3)
            lo = SVGState.goMin(lo, v)
            hi = SVGState.goMax(hi, v)
        }
        // The derivative over 3: a t² + b t + c
        let a = -p0 + 3.0*p1 - 3.0*p2 + p3
        let b = 2.0*p0 - 4.0*p1 + 2.0*p2
        let c = p1 - p0
        if abs(a) < 1e-12 {
            if b != 0.0 {
                let t = -c / b
                if t > 0.0 && t < 1.0 {
                    at(t)
                }
            }
            return (lo, hi)
        }
        let d = b*b - (4.0*a)*c
        if d < 0.0 {
            return (lo, hi)
        }
        let s = d.squareRoot()
        for t in [(-b + s) / (2.0*a), (-b - s) / (2.0*a)] where t > 0.0 && t < 1.0 {
            at(t)
        }
        return (lo, hi)
    }

    // Returns the points of the operations, their control points too, moved
    // by the matrix: a hull of the shape, for how far a gradient goes.
    private static func corners(_ operations: [PathOp], _ reach: Double, _ m: [Double]) -> [[Double]] {
        var points = [[Double]]()
        points.reserveCapacity(operations.count*3)
        func point(_ x: Double, _ y: Double) {
            points.append([m[0]*x + m[2]*y + m[4], m[1]*x + m[3]*y + m[5]])
        }
        func add(_ x: Float, _ y: Float) {
            if reach == 0.0 {
                point(Double(x), Double(y))
                return
            }
            point(Double(x) - reach, Double(y) - reach)
            point(Double(x) + reach, Double(y) - reach)
            point(Double(x) - reach, Double(y) + reach)
            point(Double(x) + reach, Double(y) + reach)
        }
        for op in operations {
            switch op.cmd {
            case "C":
                add(op.x1, op.y1)
                add(op.x2, op.y2)
                add(op.x, op.y)
            case "M", "L":
                add(op.x, op.y)
            default:
                break
            }
        }
        return points
    }

    /// Returns the inverse of a matrix, or nil for one that flattens.
    static func inverse(_ m: [Double]) -> [Double]? {
        let det = m[0]*m[3] - m[1]*m[2]
        if det == 0.0 {
            return nil
        }
        let a = m[3]/det
        let b = -m[1]/det
        let c = -m[2]/det
        let d = m[0]/det
        return [a, b, c, d, -(a*m[4] + c*m[5]), -(b*m[4] + d*m[5])]
    }

    // The length of the vector x, y, as the other ports compute it: the
    // larger of the two times the square root of 1 plus the square of their
    // ratio, so that the result is the same to the last bit.
    static func hypot(_ x: Double, _ y: Double) -> Double {
        var p = abs(x)
        var q = abs(y)
        if p.isInfinite || q.isInfinite {
            return Double.infinity
        }
        if p.isNaN || q.isNaN {
            return Double.nan
        }
        if p < q {
            swap(&p, &q)
        }
        if p == 0.0 {
            return 0.0
        }
        q = q / p
        return p * (1.0 + q*q).squareRoot()
    }
}

/// What a shape is filled with by a gradient: the shading, as the entries of
/// its dictionary, and the matrix from the space of its coordinates to that of
/// the svg element; or, for a gradient that draws one color, solid, that
/// color. alpha is the opacity the fill is drawn with, the stops' one opacity,
/// or their mean when they differ and the fill is one color. When the
/// opacities of the stops of a shading differ, mask is the shading of them, in
/// gray, that fades the fill as a soft mask, and alpha 1.
final class SVGGradientFill {
    var shading = ""
    var mask = ""
    var matrix = SVGState.identity
    var solid = false
    var color: Int32 = Color.black
    var alpha = 1.0
    // Of a shading: the gradient and its geometry, from its start to its end
    var gradient: SVGGradient?
    var coords = [Double]()
    // The geometry and the values of the shading, with its copies
    var spanCoords = [Double]()
    var span = (0.0, 0.0)

    func copy() -> SVGGradientFill {
        let copy = SVGGradientFill()
        copy.shading = shading
        copy.mask = mask
        copy.matrix = matrix
        copy.solid = solid
        copy.color = color
        copy.alpha = alpha
        copy.gradient = gradient
        copy.coords = coords
        copy.spanCoords = spanCoords
        copy.span = span
        return copy
    }
}

extension SVGImage {
    /// Reads the gradients of the file, by the bytes of their ids: each with
    /// the attributes and the stops it inherits by href from the gradients it
    /// names, up to ten of them, which may go round in a circle. A gradient
    /// without stops is none, and is left out, as gradientColors leaves it out.
    func readGradients() throws -> [[UInt8]: SVGGradient] {
        var gradients = [[UInt8]: SVGGradient]()
        var stopsOf = [ObjectIdentifier: [SVGStop]]()
        var transforms = [ObjectIdentifier: [Double]]()
        for (id, node) in ids {
            if !SVGImage.isGradient(node) {
                continue
            }
            let g = SVGGradient()
            g.radial = node.getLocalName() == "radialGradient"
            let names = g.radial ? ["cx", "cy", "r", "fx", "fy", "fr"] : ["x1", "y1", "x2", "y2"]
            var units: String? = nil
            var haveTransform = false
            var spread: String? = nil
            var haveStops = false
            var chain: PDFjetXMLNode? = node
            var i = 0
            while i < 10, let element = chain, SVGImage.isGradient(element) {
                for name in names where g.geometry[name] == nil {
                    if let value = element.getAttribute(name) {
                        g.geometry[name] = SVGImage.short(value)
                    }
                }
                if units == nil {
                    units = element.getAttribute("gradientUnits").map(SVGImage.short)
                }
                if !haveTransform, let value = element.getAttribute("gradientTransform") {
                    g.transform = SVGImage.transform(of: element, value, &transforms)
                    haveTransform = true
                }
                if spread == nil {
                    spread = element.getAttribute("spreadMethod").map(SVGImage.short)
                }
                if !haveStops {
                    var stops = stopsOf[ObjectIdentifier(element)]
                    if stops == nil {
                        stops = try readStops(element)
                        stopsOf[ObjectIdentifier(element)] = stops
                    }
                    if !stops!.isEmpty {
                        g.stops = stops!
                        haveStops = true
                    }
                }
                chain = target(of: element)
                i += 1
            }
            if !haveStops {
                continue
            }
            g.userSpace = SVGState.trimSpace(units ?? "") == "userSpaceOnUse"
            switch SVGState.trimSpace(spread ?? "") {
            case "reflect":
                g.spread = SVGGradient.SPREAD_REFLECT
            case "repeat":
                g.spread = SVGGradient.SPREAD_REPEAT
            default:
                break
            }
            gradients[id] = g
        }
        return gradients
    }

    // Reads the stops of a gradient element itself, at most MAX_STOPS: an
    // offset is a number or a percentage, kept from 0 to 1 and never before
    // the offset of the stop before it; a stop-color is black and a
    // stop-opacity 1 unless given, as attributes, in rules for it or in its
    // style.
    private func readStops(_ gradient: PDFjetXMLNode) throws -> [SVGStop] {
        var stops = [SVGStop]()
        var previous = 0.0
        for node in gradient.getChildren() {
            if node.getLocalName() != "stop" || stops.count == SVGGradient.MAX_STOPS {
                continue
            }
            let offset = node.getAttribute("offset") ?? ""
            var stopColor = node.getAttribute("stop-color") ?? ""
            var stopOpacity = node.getAttribute("stop-opacity") ?? ""
            for (name, value) in try stopDeclarations(node) {
                if name == "stop-color" {
                    stopColor = value
                } else if name == "stop-opacity" {
                    stopOpacity = value
                }
            }
            var stop = SVGStop()
            stop.offset = SVGState.goMax(previous,
                    SVGState.goMin(1.0, SVGState.goMax(0.0, SVGGradient.fraction(offset, 0.0))))
            previous = stop.offset
            if !stopColor.isEmpty {
                if let (c, alpha) = try SVGState.parseColor(SVGState.trimSpace(stopColor)) {
                    if c != Color.transparent {
                        stop.color = c
                        stop.opacity = Double(alpha)
                    } else {
                        stop.opacity = 0.0
                    }
                }
            }
            if !stopOpacity.isEmpty {
                stop.opacity = stop.opacity
                        * SVGState.goMin(1.0, SVGState.goMax(0.0, SVGGradient.fraction(stopOpacity, 1.0)))
            }
            stops.append(stop)
        }
        return stops
    }
}   // End of SVGGradient.swift
