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
    var fontSize: Float = 0.0               // Of its element, for a geometry in the units of it
    var geometry = [String: String]()       // x1, y1, x2, y2, or cx, cy, r, fx, fy, fr, as given
    var transform = SVGState.identity
    var origin = ""                         // Its transform-origin, or ""
    var spread = SVGGradient.SPREAD_PAD
    var stops = [SVGStop]()

    func copy() -> SVGGradient {
        let copy = SVGGradient()
        copy.radial = radial
        copy.userSpace = userSpace
        copy.fontSize = fontSize
        copy.geometry = geometry
        copy.transform = transform
        copy.origin = origin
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
    /// The context is what the gradient is of when it is not the shape itself,
    /// whose bounding box and user space it is then in, or nil.
    ///
    /// reach is how far from the shape is drawn, in its user space, for a
    /// stroke: a reflected or repeated gradient goes as far.
    @inline(never)
    func fill(_ state: SVGState, _ context: SVGContext?, _ operations: [PathOp], _ reach: Double,
            _ spent: inout Int) -> SVGGradientFill? {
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
        var around = operations
        if let context = context, let box = context.box {
            m = context.state.matrix
            around = box
            w = context.state.viewport[0]
            h = context.state.viewport[1]
        }
        if !userSpace {
            guard let (x0, y0, x1, y1) = SVGGradient.bounds(around), x1 - x0 > 0.0, y1 - y0 > 0.0 else {
                f.solid = true
                f.color = last.color
                f.alpha = 0.0       // Nothing is drawn with it
                return f
            }
            m = SVGState.multiply(m, [x1 - x0, 0.0, 0.0, y1 - y0, x0, y0])
            w = 1.0
            h = 1.0
        }
        if origin.isEmpty {
            m = SVGState.multiply(m, transform)
        } else {
            let moved = state.copy()
            moved.viewport = [w, h]
            moved.transform = transform
            moved.origin = origin
            m = SVGState.multiply(m, moved.transformed())
        }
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
            if SVGReader.isInFontUnits(text) {
                let (length, ok) = SVGState.length(text, whole, fontSize)
                if ok {
                    return length
                }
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
            var r = value("r", "50%", diagonal)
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
                f.alpha = last.opacity
                return f
            }
            fr = SVGState.goMax(0.0, fr)
            if fr == r && fx == cx && fy == cy {
                r = r*1.0001        // An edge between the first color and the last
            }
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
                f.alpha = last.opacity
                return f
            }
            let n = stops.count
            if points == nil && n > 1 {
                // A stop with another at the same end is what is before it, or past it
                if stops[0].offset == 0.0 && stops[1].offset == 0.0 {
                    t0 = -1.0
                }
                if stops[n - 1].offset == 1.0 && stops[n - 2].offset == 1.0 {
                    t1 = 2.0
                }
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
        // A matrix that moves far, as that of a drawing program does, moves less from the
        // point that it takes to the corner of the image: PDF/A-1 has numbers up to 32767
        if SVGState.goMax(abs(m[4]), abs(m[5])) > 1000.0, let inverse = SVGGradient.inverse(m),
                SVGState.goMax(abs(inverse[4]), abs(inverse[5])) < 1e9 {
            m[4] = 0.0
            m[5] = 0.0
            SVGGradient.move(&coords, inverse[4], inverse[5])
            SVGGradient.move(&f.coords, inverse[4], inverse[5])
        }
        // Coordinates a PDF cannot hold are smaller ones, and the matrix larger
        var largest = 0.0
        for value in coords {
            largest = SVGState.goMax(largest, abs(value))
        }
        if largest > 32000.0 {      // In PDF/A-1 too
            let factor = largest / 1000.0
            coords = coords.map { $0 / factor }
            f.coords = f.coords.map { $0 / factor }
            m = SVGState.multiply(m, [factor, 0.0, 0.0, factor, 0.0, 0.0])
        }
        var pieces = (t1 - t0)*Double(stops.count + 1)
        if t1 - t0 > Double(SVGGradient.MAX_GRADIENT_COPIES) || !(pieces <= Double(SVGGradient.MAX_SHADING_PIECES)) {
            return paddedFill(state, context, operations, &spent)
        }
        if !same {
            pieces = pieces*2.0    // The mask, as many pieces again
        }
        if spread != SVGGradient.SPREAD_PAD && Double(spent) + pieces > Double(SVGGradient.MAX_IMAGE_COPYING) {
            return paddedFill(state, context, operations, &spent)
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
    private func paddedFill(_ state: SVGState, _ context: SVGContext?, _ operations: [PathOp],
            _ spent: inout Int) -> SVGGradientFill? {
        let padded = copy()
        padded.spread = SVGGradient.SPREAD_PAD
        return padded.fill(state, context, operations, 0.0, &spent)
    }

    // Moves the points of the coordinates of a shading, x, y or x, y and a radius.
    private static func move(_ coords: inout [Double], _ x: Double, _ y: Double) {
        let second = (coords.count == 4) ? 2 : 3
        coords[0] -= x
        coords[1] -= y
        coords[second] -= x
        coords[second + 1] -= y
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
            if spread == SVGGradient.SPREAD_PAD && k != 0.0 {
                let stop = (k > 0.0) ? stops[stops.count - 1] : stops[0]
                pieces.append(Piece(from: k, to: k + 1.0, s0: stop, s1: stop))
                k += 1.0
                continue
            }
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
    /// control points; nil for one of no points. The matrix, if any, takes the points
    /// first, as SVGReader.transform does, with no copy of them made.
    static func bounds(_ operations: [PathOp], _ m: [Double] = SVGState.identity) -> (Double, Double, Double, Double)? {
        let moved = m != SVGState.identity
        let (a, b, c, d, e, f) = (m[0], m[1], m[2], m[3], m[4], m[5])
        func point(_ x: Float, _ y: Float) -> (Double, Double) {
            if !moved {
                return (Double(x), Double(y))
            }
            return (Double(Float(a*Double(x) + c*Double(y) + e)), Double(Float(b*Double(x) + d*Double(y) + f)))
        }
        var x0 = Double.infinity
        var y0 = Double.infinity
        var x1 = -Double.infinity
        var y1 = -Double.infinity
        var px = 0.0
        var py = 0.0
        for op in operations {
            let code = op.code
            let (x, y) = point(op.x, op.y)
            if code == UInt8(ascii: "M") || code == UInt8(ascii: "L") {
                x0 = SVGState.goMin(x0, x)
                y0 = SVGState.goMin(y0, y)
                x1 = SVGState.goMax(x1, x)
                y1 = SVGState.goMax(y1, y)
            } else if code == UInt8(ascii: "C") {
                let (cx1, cy1) = point(op.x1, op.y1)
                let (cx2, cy2) = point(op.x2, op.y2)
                let (ax, bx) = cubicReach(px, cx1, cx2, x)
                let (ay, by) = cubicReach(py, cy1, cy2, y)
                x0 = SVGState.goMin(SVGState.goMin(x0, ax), bx)
                y0 = SVGState.goMin(SVGState.goMin(y0, ay), by)
                x1 = SVGState.goMax(SVGState.goMax(x1, ax), bx)
                y1 = SVGState.goMax(SVGState.goMax(y1, ay), by)
            } else {
                continue
            }
            px = x
            py = y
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

/// The gradient and the pattern elements that take what they do not have from the
/// next by href, each read once however many chains it is in.
struct SVGLinks {
    /// An element of a chain: its own values, and the next element.
    final class Link {
        var values = [String: String]()
        var next: PDFjetXMLNode?
    }

    // The attributes that such an element has or takes.
    private static let names: Set<String> = [
        "x1", "y1", "x2", "y2", "cx", "cy", "r", "fx", "fy",
        "fr", "gradientUnits", "gradientTransform", "spreadMethod",
        "x", "y", "width", "height", "patternUnits", "patternContentUnits",
        "preserveAspectRatio", "patternTransform", "viewBox",
    ]

    private var links = [ObjectIdentifier: Link]()

    // Returns the link of the element.
    mutating func of(_ node: PDFjetXMLNode, _ ids: [[UInt8]: PDFjetXMLNode]) -> Link {
        if let link = links[ObjectIdentifier(node)] {
            return link
        }
        let link = Link()
        link.next = ids[SVGReader.href(node)]
        for (name, value) in node.getAttributes() where SVGLinks.names.contains(name) {
            link.values[name] = value
        }
        links[ObjectIdentifier(node)] = link
        return link
    }
}

extension SVGReader {
    /// Reads the gradients of the file, by the bytes of their ids: each with
    /// the attributes and the stops it inherits by href from the gradients it
    /// names, up to ten of them, which may go round in a circle. A gradient
    /// without stops is none, and is left out, as gradientColors leaves it out.
    func readGradients() throws -> [[UInt8]: SVGGradient] {
        var gradients = [[UInt8]: SVGGradient]()
        var stopsOf = [ObjectIdentifier: [SVGStop]]()
        var links = SVGLinks()
        var transforms = [ObjectIdentifier: [Double]?]()
        for (id, node) in ids where SVGReader.isGradient(node) {
            let g = SVGGradient()
            g.radial = node.getLocalName() == "radialGradient"
            let names = g.radial ? ["cx", "cy", "r", "fx", "fy", "fr"] : ["x1", "y1", "x2", "y2"]
            var units: String?
            var spread: String?
            var haveTransform = false
            var haveStops = false
            var chain: PDFjetXMLNode? = node
            var i = 0
            while i < 10, let element = chain, SVGReader.isGradient(element) {
                let link = links.of(element, ids)
                // Those of the other kind of gradient are none of this one's
                if element.getLocalName() == node.getLocalName() {
                    for name in names where g.geometry[name] == nil {
                        g.geometry[name] = link.values[name].map(SVGReader.short)
                    }
                }
                units = units ?? link.values["gradientUnits"].map(SVGReader.short)
                if !haveTransform, let value = link.values["gradientTransform"],
                        let transform = SVGReader.transform(of: element, value, &transforms) {
                    g.transform = transform
                    haveTransform = true
                }
                spread = spread ?? link.values["spreadMethod"].map(SVGReader.short)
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
                chain = link.next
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
            if g.transform != SVGState.identity {
                g.origin = SVGReader.short(try properties(node, "transform-origin")["transform-origin"] ?? "")
            }
            let state = try inherited(node)
            g.fontSize = state.fontSize
            if state.linear {
                g.stops = SVGReader.linearStops(g.stops)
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
            for declaration in try stopDeclarations(node) {
                if declaration.name == "stop-color" {
                    stopColor = declaration.value
                } else if declaration.name == "stop-opacity" {
                    stopOpacity = declaration.value
                }
            }
            var stop = SVGStop()
            stop.offset = SVGState.goMax(previous,
                    SVGState.goMin(1.0, SVGState.goMax(0.0, SVGGradient.fraction(offset, 0.0))))
            previous = stop.offset
            if SVGState.trimSpace(stopColor) == "inherit" {     // From the gradient, which has it for nothing else
                stopColor = try properties(gradient, "stop-color")["stop-color"] ?? ""
            }
            if !stopColor.isEmpty {
                stopColor = try colorOf(node, stopColor)
                if let (c, alpha) = SVGState.parseColor(SVGState.trimSpace(stopColor)) {
                    if c != Color.transparent {
                        stop.color = c
                        stop.opacity = Double(alpha)
                    } else {
                        stop.opacity = 0.0
                    }
                }
            }
            stopOpacity = try valueOf(node, stopOpacity)
            if !stopOpacity.isEmpty {
                stop.opacity = stop.opacity
                        * SVGState.goMin(1.0, SVGState.goMax(0.0, SVGGradient.fraction(stopOpacity, 1.0)))
            }
            stops.append(stop)
        }
        return stops
    }

    // How many pieces each part of a gradient in linear RGB is drawn in, as a PDF
    // mixes its colors in sRGB.
    static let linearSteps = 16

    // Returns the stops with those between them that mix their colors in linear RGB.
    private static func linearStops(_ stops: [SVGStop]) -> [SVGStop] {
        let steps = min(linearSteps, max(1, SVGGradient.MAX_STOPS / stops.count))
        var all = [SVGStop]()
        for (i, stop) in stops.enumerated() {
            if i > 0 && stop.offset > stops[i - 1].offset && stop.color != stops[i - 1].color {
                let from = stops[i - 1]
                for k in 1..<max(steps, 1) {
                    let part = Double(k) / Double(steps)
                    var mixed = SVGStop()
                    mixed.offset = from.offset + part*(stop.offset - from.offset)
                    mixed.opacity = from.opacity + part*(stop.opacity - from.opacity)
                    mixed.color = 0
                    for shift in [Int32(16), 8, 0] {
                        let a = SVGColorStep.channel(Int((from.color >> shift) & 0xFF), true)
                        let b = SVGColorStep.channel(Int((stop.color >> shift) & 0xFF), true)
                        mixed.color = mixed.color << 8 | Int32(SVGColorStep.channel(of: a + part*(b - a), true))
                    }
                    all.append(mixed)
                }
            }
            all.append(stop)
        }
        return all
    }
}   // End of SVGGradient.swift
