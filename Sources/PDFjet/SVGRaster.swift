/**
 * SVGRaster.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// A point, in the space of the image or in pixels.
struct SVGPoint: Equatable {
    var x = 0.0
    var y = 0.0
}

/// The pixels of what a filter blurs: their alpha, and, in colors, their red,
/// green and blue times it, each a fraction of 65535. They are in memory of
/// their own, not in arrays, as the blurs read and write each of them many times.
final class SVGDrawnPlane {
    let size: Int
    private let pixels: UnsafeMutablePointer<UInt16>
    // The alpha, or the alpha, the red, the green and the blue
    let channels: [UnsafeMutablePointer<UInt16>]

    init(_ size: Int, colored: Bool) {
        let count = colored ? 4 : 1
        let pixels = UnsafeMutablePointer<UInt16>.allocate(capacity: size*count)
        pixels.initialize(repeating: 0, count: size*count)
        self.size = size
        self.pixels = pixels
        channels = (0..<count).map { pixels + size*$0 }
    }

    deinit {
        pixels.deallocate()
    }

    var alpha: UnsafeMutablePointer<UInt16> {
        return channels[0]
    }

    // Copies the pixels of a plane of as many channels.
    func copy(_ other: SVGDrawnPlane) {
        pixels.update(from: other.pixels, count: size*channels.count)
    }
}

/// Draws what an element draws as pixels, for the filter that blurs it. A PDF has
/// no blur, so what is blurred is a picture; what is not is drawn as it always is.
final class SVGRaster {
    /// The whole of a channel or of a coverage.
    static let ONE: UInt32 = 65535

    /// The most that is done for the filters of an image, about the pixels of all
    /// their planes and the edges that cross the rows of these.
    static let MAX_WORK: Int64 = 1000000000

    /// How many pixels across and down the mean of a tile is taken of.
    static let MEAN_SIZE = 32

    /// How many colors a gradient is drawn in here.
    static let GRADIENT_STEPS = 1024

    /// How many rows of a pixel its coverage is measured in.
    static let ROWS = 4

    /// The farthest point of what is drawn here, in pixels.
    static let MAX_COORDINATE = 1e9

    /// The outlines of the glyphs, in the units of their fonts.
    final class Glyphs {
        struct Key: Hashable {
            let font: ObjectIdentifier
            let gid: Int
        }

        var operations = [Key: [PathOp]]()
    }

    /// What pixels are drawn in: an alpha and a color, not times the alpha.
    enum Paint {
        case solid(UInt32, Int32)
        case at((Int, Int) -> (UInt32, Int32))

        init(_ color: Int32, _ alpha: Double) {
            self = .solid(SVGRaster.fixed(alpha), color)
        }
    }

    private struct PlaneKey: Hashable {
        let plane: SVGPlane
        let colored: Bool
    }

    private let image: SVGImage
    private let width: Int
    private let height: Int
    private let matrix: [Double]        // From the space of the image to the pixels
    private let scale: Double           // Of a length by it, on average
    private let unit: (x: Double, y: Double)    // Pixels in a unit of the space of the filter
    // The clip paths the element is in, which clip what the filter draws
    private var outerClips: Int
    private var clips = [SVGPath: SVGDrawnPlane]()
    private let glyphs: Glyphs
    private var drawn = [PlaneKey: SVGDrawnPlane]()
    private(set) var unread = false     // A picture is drawn in colors, which are not read
    private(set) var spent = false      // The image has more to draw than MAX_WORK

    init(_ image: SVGImage, _ width: Int, _ height: Int, _ matrix: [Double], scale: Double,
            unit: (x: Double, y: Double), outerClips: Int, glyphs: Glyphs) {
        self.image = image
        self.width = width
        self.height = height
        self.matrix = matrix
        self.scale = scale
        self.unit = unit
        self.outerClips = outerClips
        self.glyphs = glyphs
    }

    // Counts the work, and returns whether it can be done.
    private func spend(_ work: Int64) -> Bool {
        image.filterWork += work
        if image.filterWork > SVGRaster.MAX_WORK {
            spent = true
        }
        return !spent
    }

    // Returns an empty plane, of its alpha or in colors, and one of no pixels, in
    // which nothing may be drawn, once the work is spent.
    private func newPlane(_ colored: Bool) -> SVGDrawnPlane {
        let size = width*height
        return SVGDrawnPlane(spend(Int64(size)*(colored ? 4 : 1)) ? size : 0, colored: colored)
    }

    /// Returns the product of two fractions of ONE, which 32 bits hold.
    @inline(__always)
    static func times(_ a: UInt32, _ b: UInt32) -> UInt32 {
        return (a &* b &+ 32767) / 65535
    }

    /// Returns the fraction, from 0 to 1, as one of ONE.
    static func fixed(_ value: Double) -> UInt32 {
        return UInt32(whole(SVGState.goMax(0.0, SVGState.goMin(1.0, value))*Double(ONE) + 0.5))
    }

    /// Returns the whole number at the number or below it, within 32 bits, and 0
    /// for one that is not a number.
    static func whole(_ value: Double) -> Int {
        if value.isNaN {
            return 0
        }
        return Int(max(-2147483648.0, min(2147483647.0, value.rounded(.down))))
    }

    /// Returns the inverse of the matrix when its numbers can be calculated with.
    static func finiteInverse(_ m: [Double]) -> [Double]? {
        guard let inverse = SVGGradient.inverse(m), inverse.allSatisfy({ abs($0) <= 1e100 }) else {
            return nil
        }
        return inverse
    }

    // Draws the paths in the plane, over what is in it.
    private func draw(_ plane: SVGDrawnPlane, _ paths: [SVGPath]) {
        for path in paths {
            if spent {
                return
            }
            if path.group != nil {
                drawGroup(plane, path)
            } else if path.text != nil {
                drawText(plane, path)
            } else if path.picture != nil {
                drawPicture(plane, path)
            } else {
                drawPath(plane, path)
            }
        }
    }

    // Draws a group, faded by its opacity and its mask. A filter in what a filter
    // blurs is left out.
    private func drawGroup(_ plane: SVGDrawnPlane, _ path: SVGPath) {
        let group = newPlane(plane.channels.count > 1)
        draw(group, SVGElementFilter.recolored(path, image))
        var mask: SVGDrawnPlane?
        if let paths = path.mask {
            mask = newPlane(!path.maskAlpha)
            let outer = outerClips
            outerClips = 0      // The paths of a mask have its clip paths alone
            draw(mask!, paths)
            outerClips = outer
        }
        if !spent {
            fade(plane, group, mask, SVGRaster.fixed(Double(path.opacity)))
        }
    }

    // Draws the group over the plane.
    @inline(never)
    private func fade(_ plane: SVGDrawnPlane, _ group: SVGDrawnPlane, _ mask: SVGDrawnPlane?, _ opacity: UInt32) {
        let one = SVGRaster.ONE
        let count = plane.channels.count
        let alphas = group.alpha
        var i = 0
        while i < plane.size {
            let alpha = UInt32(alphas[i])
            if alpha != 0 {
                var fade = opacity
                if let mask = mask {
                    var m = UInt32(mask.alpha[i])
                    if mask.channels.count > 1 {    // The luminosity, on black
                        let red = 30*UInt32(mask.channels[1][i])
                        let green = 59*UInt32(mask.channels[2][i])
                        m = (red + green + 11*UInt32(mask.channels[3][i]) + 50) / 100
                    }
                    fade = SVGRaster.times(fade, m)
                }
                let rest = one - SVGRaster.times(alpha, fade)
                var k = 0
                while k < count {
                    let channel = plane.channels[k]
                    channel[i] = UInt16(min(one, SVGRaster.times(UInt32(channel[i]), rest)
                            + SVGRaster.times(UInt32(group.channels[k][i]), fade)))
                    k += 1
                }
            }
            i += 1
        }
    }

    // Draws the fill and the stroke of a path.
    @inline(never)
    private func drawPath(_ plane: SVGDrawnPlane, _ path: SVGPath) {
        for pass in 0..<2 {
            if (pass == 0) != path.strokeFirst {
                if path.fill == Color.transparent {
                    continue
                }
                let paint = paintOf(path.fill, path.fillAlpha, path.gradient, path.pattern)
                fill(plane, polygons(path.operations, SVGState.identity), path.evenOdd, path.clips, paint)
            } else if path.stroke != Color.transparent {
                let paint = paintOf(path.stroke, path.strokeAlpha, path.strokeGradient, path.strokePattern)
                var pen = Pen(width: Double(path.strokeWidth), lineCap: path.lineCap, lineJoin: path.lineJoin,
                        miterLimit: Double(path.miterLimit))
                if let dashArray = path.dashArray {
                    pen.dashes = dashArray.map { Double($0) }
                    pen.phase = Double(SVGImage.dashPhase(path))
                }
                fill(plane, strokes(path.operations, SVGState.identity, pen), false, path.clips, paint)
            }
        }
    }

    // Returns the paint of a fill or a stroke: its color, its gradient, or the mean
    // of what its pattern draws.
    private func paintOf(_ color: Int32, _ alpha: Float, _ gradient: SVGGradientFill?,
            _ pattern: SVGPatternFill?) -> Paint {
        if let pattern = pattern {
            let mean = meanOf(pattern)
            return Paint(mean.color, Double(alpha)*mean.alpha)
        }
        if let gradient = gradient {
            return gradientPaint(gradient, Double(alpha))
        }
        return Paint(color, Double(alpha))
    }

    // Returns the mean color of what a tile draws, and its alpha.
    func meanOf(_ f: SVGPatternFill) -> (color: Int32, alpha: Double) {
        if let mean = f.mean {
            unread = unread || f.unread
            return mean
        }
        f.mean = (0, 0.0)
        guard let tile = f.tile else {
            return (Color.black, 0.0)
        }
        let size = SVGRaster.MEAN_SIZE
        let cell = f.cell
        let t = tile.matrix
        let across = t[0]*cell[2] / Double(size)
        let down = t[3]*cell[3] / Double(size)
        if !(across > 0.0 && down > 0.0) {
            return (Color.black, 0.0)
        }
        let m = [1.0 / across, 0.0, 0.0, 1.0 / down, -(t[0]*cell[0] + t[4]) / across, -(t[3]*cell[1] + t[5]) / down]
        let part = SVGRaster(image, size, size, m, scale: (m[0]*m[3]).squareRoot(), unit: (0.0, 0.0),
                outerClips: 0, glyphs: glyphs)
        let plane = part.newPlane(true)
        part.draw(plane, SVGImage.chosen(tile.paths))
        spent = spent || part.spent
        f.unread = part.unread
        unread = unread || f.unread
        if part.spent {
            return (Color.black, 0.0)
        }
        let sums = plane.channels.map { channel in (0..<plane.size).reduce(Int64(0)) { $0 + Int64(channel[$1]) } }
        if sums[0] > 0 {
            var color: Int32 = 0
            for sum in sums[1...] {
                color = color << 8 | Int32((sum*255 + sums[0]/2) / sums[0])
            }
            f.mean = (color, Double(sums[0]) / Double(size*size*Int(SVGRaster.ONE)))
        }
        return f.mean!
    }

    // Returns the paint of a gradient.
    private func gradientPaint(_ f: SVGGradientFill, _ alpha: Double) -> Paint {
        guard let g = f.gradient, let inverse = SVGRaster.finiteInverse(SVGState.multiply(matrix, f.matrix)) else {
            return Paint(Color.black, 0.0)
        }
        let steps = SVGRaster.GRADIENT_STEPS
        var alphas = [UInt32]()
        var colors = [Int32]()
        alphas.reserveCapacity(steps + 1)
        colors.reserveCapacity(steps + 1)
        var next = 0    // The first stop after the step
        for i in 0...steps {
            let t = Double(i) / Double(steps)
            while next < g.stops.count && g.stops[next].offset <= t {
                next += 1
            }
            let a = g.stops[max(next - 1, 0)]
            let b = g.stops[min(next, g.stops.count - 1)]
            var part = 0.0
            if b.offset > a.offset {
                part = (t - a.offset) / (b.offset - a.offset)
            }
            alphas.append(SVGRaster.fixed(alpha*(a.opacity + part*(b.opacity - a.opacity))))
            var color: Int32 = 0
            for shift in [Int32(16), 8, 0] {
                let from = Double(a.color >> shift & 0xFF)
                let to = Double(b.color >> shift & 0xFF)
                color = color << 8 | Int32((from + part*(to - from) + 0.5).rounded(.down))
            }
            colors.append(color)
        }
        // The gradient from 0 to 1, without its copies
        let c = f.coords
        let radial = g.radial
        let spread = g.spread
        let (m0, m1, m2, m3, m4, m5) = (inverse[0], inverse[1], inverse[2], inverse[3], inverse[4], inverse[5])
        return .at { (px, py) in
            let dx = Double(px) + 0.5
            let dy = Double(py) + 0.5
            let x = m0*dx + m2*dy + m4
            let y = m1*dx + m3*dy + m5
            var t = 0.0
            if radial {
                guard let at = SVGRaster.radialAt(c, x, y) else {
                    return (0, 0)
                }
                t = at
            } else {
                let dx = c[2] - c[0]
                let dy = c[3] - c[1]
                t = ((x - c[0])*dx + (y - c[1])*dy) / (dx*dx + dy*dy)
            }
            if !t.isFinite {
                return (0, 0)
            }
            if spread != SVGGradient.SPREAD_PAD {
                t -= (t/2.0).rounded(.down)*2.0
                if t > 1.0 {
                    t = (spread == SVGGradient.SPREAD_REFLECT) ? 2.0 - t : t - 1.0
                }
            }
            let i = SVGRaster.whole(SVGState.goMax(0.0, SVGState.goMin(1.0, t))*Double(steps) + 0.5)
            return (alphas[i], colors[i])
        }
    }

    // Returns where the point is in a radial gradient, from the first of its
    // circles, 0, to the last, 1: the farthest circle it is on, or nil for none.
    private static func radialAt(_ c: [Double], _ x: Double, _ y: Double) -> Double? {
        let dx = c[3] - c[0]
        let dy = c[4] - c[1]
        let dr = c[5] - c[2]
        let px = x - c[0]
        let py = y - c[1]
        let r = c[2]
        // |p - t d| = r + t dr
        let qa = dx*dx + dy*dy - dr*dr
        let qb = px*dx + py*dy + r*dr
        let qc = px*px + py*py - r*r
        if qa == 0.0 {
            if qb == 0.0 {
                return nil
            }
            let t = qc / (2.0*qb)
            return (r + t*dr >= 0.0) ? t : nil
        }
        var root = qb*qb - qa*qc
        if root < 0.0 {
            return nil
        }
        root = root.squareRoot()
        var low = (qb - root) / qa
        var high = (qb + root) / qa
        if low > high {
            swap(&low, &high)
        }
        if r + high*dr >= 0.0 {
            return high
        }
        return (r + low*dr >= 0.0) ? low : nil
    }

    // Draws the picture of an image element. Its colors are not read, only its
    // alpha.
    @inline(never)
    private func drawPicture(_ plane: SVGDrawnPlane, _ path: SVGPath) {
        if plane.channels.count > 1 {
            unread = true
            return
        }
        let alpha = SVGRaster.fixed(Double(path.fillAlpha))
        var paint = Paint.solid(alpha, 0)
        let data = path.picture!.data.image
        if !data.alpha.isEmpty {
            let across = data.pixelWidth
            let down = data.pixelHeight
            if !spend(Int64(across)*Int64(down)) {
                return
            }
            guard let (samples, exact) = try? inflateExact(data.alpha, across*down), exact,
                  let m = SVGRaster.finiteInverse(SVGState.multiply(matrix, path.picture!.matrix)) else {
                return
            }
            paint = .at { (px, py) in
                let dx = Double(px) + 0.5
                let dy = Double(py) + 0.5
                let x = (m[0]*dx + m[2]*dy + m[4])*Double(across)
                let y = (m[1]*dx + m[3]*dy + m[5])*Double(down)
                let column = max(0, min(across - 1, SVGRaster.whole(x)))
                let row = max(0, min(down - 1, SVGRaster.whole(y)))
                return (SVGRaster.times(alpha, UInt32(samples[row*across + column])*257), 0)
            }
        }
        fill(plane, polygons(path.operations, SVGState.identity), false, path.clips, paint)
    }

    // Draws the glyphs of a text, as their outlines. A font with no outlines, as
    // Helvetica, draws nothing here.
    @inline(never)
    private func drawText(_ plane: SVGDrawnPlane, _ path: SVGPath) {
        let text = path.text!
        let m = text.matrix
        let scale = abs(m[0]*m[3] - m[1]*m[2]).squareRoot()
        for run in text.runs {
            if SVGText.text(run).isEmpty || !(run.fontSize > 0.0) || run.invisible {
                continue
            }
            for pass in 0..<2 {
                if (pass == 0) != run.strokeFirst {
                    if run.fill == Color.transparent {
                        continue
                    }
                    var (color, alpha) = (run.fill, run.fillAlpha)
                    var gradient: SVGGradientFill?
                    if let g = run.fillGradient {
                        var spent = 0
                        (color, alpha, gradient) = text.gradient(g, color, alpha, 0.0, &spent)
                    }
                    let paint = paintOf(color, alpha, gradient, run.fillPattern)
                    fillGlyphs(plane, text, run, nil, path.clips, paint)
                } else if run.stroke != Color.transparent {
                    let pen = Pen(width: Double(run.strokeWidth)*scale, lineCap: CapStyle.BUTT, lineJoin: run.lineJoin,
                            miterLimit: Double(run.miterLimit))
                    var (color, alpha) = (run.stroke, run.strokeAlpha)
                    var gradient: SVGGradientFill?
                    if let g = run.strokeGradient {
                        var spent = 0
                        (color, alpha, gradient) = text.gradient(g, color, alpha,
                                SVGImage.strokeReach(run.strokeWidth, run.miterLimit), &spent)
                    }
                    let paint = paintOf(color, alpha, gradient, run.strokePattern)
                    fillGlyphs(plane, text, run, pen, path.clips, paint)
                }
            }
        }
    }

    // Fills the glyphs of a run, or strokes them with the pen.
    private func fillGlyphs(_ plane: SVGDrawnPlane, _ text: SVGText, _ run: SVGText.Run, _ pen: Pen?,
            _ clips: [SVGPath]?, _ paint: Paint) {
        let font = run.font!
        guard !font.isCoreFont && !font.isCJK, let outline = try? font.program?.outlines() else {
            return
        }
        var letters = run.letters
        if run.curve == nil {
            var x = run.px
            let clusters = SVGText.clusters(SVGText.text(run))
            letters = []
            for (i, cluster) in clusters.enumerated() {
                letters.append(SVGLetter(text: cluster, x: Double(x), y: Double(run.py)))
                x += run.advance(clusters, i)
            }
        }
        let size = Double(run.fontSize)
        for letter in letters {
            let at = SVGState.multiply(text.matrix, letter.matrix)
            var along = 0.0
            for ch in letter.text.unicodeScalars {
                if Font.isJoinerOrRLM(ch.value) || ch.value == 0xFEFF || Font.isIgnorable(Int(ch.value)) {
                    continue
                }
                let gid = Page.glyphOf(font, Int(ch.value))
                let operations = glyph(font, outline, gid)
                if !operations.isEmpty {
                    let m = SVGState.multiply(at,
                            SVGState.multiply([size, 0.0, 0.0, -size, along, 0.0], outline.matrixOf(gid)))
                    if let pen = pen {
                        fill(plane, strokes(operations, m, pen), false, clips, paint)
                    } else {
                        fill(plane, polygons(operations, m), false, clips, paint)
                    }
                }
                along += Double(font.advanceWidthOf(Int(ch.value)))*size / Double(font.unitsPerEm)
            }
        }
    }

    // Returns the outline of the glyph, in the units of its font.
    private func glyph(_ font: Font, _ outline: GlyphOutline, _ gid: Int) -> [PathOp] {
        let key = Glyphs.Key(font: ObjectIdentifier(font), gid: gid)
        if let operations = glyphs.operations[key] {
            return operations
        }
        var b = SVGImage.Builder()
        if let path = try? outline.outline(gid) {
            var n = [Double]()
            // The contours are written to be filled, which closes them. A stroke
            // has their last line only when they are closed here.
            func close() {
                if !b.operations.isEmpty {
                    b.closePath()
                }
            }
            for token in path.operators.split(whereSeparator: { $0 == " " || $0 == "\n" }) {
                switch token {
                case "m":
                    close()
                    b.moveTo(n[0], n[1])
                case "l":
                    b.lineTo(n[0], n[1])
                case "c":
                    b.curveTo(n[0], n[1], n[2], n[3], n[4], n[5])
                default:
                    n.append(Double(token) ?? 0.0)
                    continue
                }
                n.removeAll(keepingCapacity: true)
            }
            close()
        }
        glyphs.operations[key] = b.operations
        return b.operations
    }

    // A subpath as points.
    private struct Flattened {
        var points: [SVGPoint]
        var corner: [Bool]      // The point is one of the path, not one between those of a curve
        var closed = false

        init(_ start: SVGPoint) {
            points = [start]
            corner = [true]
        }

        mutating func add(_ point: SVGPoint, _ corner: Bool) {
            points.append(point)
            self.corner.append(corner)
        }
    }

    // Returns the subpaths of the operations as points, the matrix taking them to
    // the space of the image.
    private func flatten(_ operations: [PathOp], _ m: [Double]) -> [Flattened] {
        var subpaths = [Flattened]()
        var current: Flattened?
        var last = SVGPoint()
        let (m0, m1, m2, m3, m4, m5) = (m[0], m[1], m[2], m[3], m[4], m[5])
        func at(_ x: Float, _ y: Float) -> SVGPoint {
            return SVGPoint(x: m0*Double(x) + m2*Double(y) + m4, y: m1*Double(x) + m3*Double(y) + m5)
        }
        func add(_ point: SVGPoint, _ corner: Bool) {
            if current == nil {
                current = Flattened(last)
            }
            if spend(1) {
                current!.add(point, corner)
            }
        }
        func end() {
            if let subpath = current {
                subpaths.append(subpath)
                current = nil
            }
        }
        for op in operations {
            let to = at(op.x, op.y)
            switch op.cmd {
            case "M":
                end()
                last = to
            case "L":
                add(to, true)
                last = to
            case "C":
                let p1 = at(op.x1, op.y1)
                let p2 = at(op.x2, op.y2)
                // How far the curve is from its chords, in pixels
                var bend = SVGState.goMax(0.0, abs(last.x - 2.0*p1.x + p2.x))
                bend = SVGState.goMax(bend, abs(p1.x - 2.0*p2.x + to.x))
                bend = SVGState.goMax(bend, abs(last.y - 2.0*p1.y + p2.y))
                bend = SVGState.goMax(bend, abs(p1.y - 2.0*p2.y + to.y))
                if !(bend <= SVGRaster.MAX_COORDINATE) {    // Not finite too: it is left out, in coverage
                    bend = 0.0
                }
                let chords = (bend*scale*8.0).squareRoot().rounded(.up)
                let steps = SVGRaster.whole(SVGState.goMax(1.0, SVGState.goMin(64.0, chords)))
                let x = SVGCubic(p0: last.x, p1: p1.x, p2: p2.x, p3: to.x)
                let y = SVGCubic(p0: last.y, p1: p1.y, p2: p2.y, p3: to.y)
                var i = 1
                while i < steps {
                    let t = Double(i) / Double(steps)
                    add(SVGPoint(x: x.at(t).value, y: y.at(t).value), false)
                    i += 1
                }
                add(to, true)
                last = to
            case "Z":
                if current != nil {
                    current!.closed = true
                    last = current!.points[0]
                    end()
                }
            default:
                break
            }
        }
        end()
        return subpaths
    }

    // Returns the polygons that a fill of the operations is, in pixels.
    private func polygons(_ operations: [PathOp], _ m: [Double]) -> [[SVGPoint]] {
        return flatten(operations, m).map { toPixels($0.points) }
    }

    // Takes the points from the space of the image to the pixels.
    private func toPixels(_ points: [SVGPoint]) -> [SVGPoint] {
        let (m0, m1, m2, m3, m4, m5) = (matrix[0], matrix[1], matrix[2], matrix[3], matrix[4], matrix[5])
        return points.map { SVGPoint(x: m0*$0.x + m2*$0.y + m4, y: m1*$0.x + m3*$0.y + m5) }
    }

    // What a path is stroked with, in the space of the image.
    private struct Pen {
        let width: Double
        let lineCap: CapStyle
        let lineJoin: JoinStyle
        let miterLimit: Double
        var dashes = [Double]()     // None for a solid line
        var phase = 0.0
    }

    // The point that far along the direction and to the side of it.
    private static func from(_ p: SVGPoint, _ d: SVGPoint, _ along: Double, _ side: Double) -> SVGPoint {
        return SVGPoint(x: p.x + d.x*along - d.y*side, y: p.y + d.y*along + d.x*side)
    }

    // Returns the polygons that a stroke of the operations is, all of them the same
    // way round: a rectangle for each line, and its joins and its caps.
    private func strokes(_ operations: [PathOp], _ m: [Double], _ pen: Pen) -> [[SVGPoint]] {
        var polygons = [[SVGPoint]]()
        let half = pen.width / 2.0
        if !(half > 0.0) || half.isInfinite {
            return polygons
        }
        let from = SVGRaster.from
        func add(_ points: [SVGPoint]) {
            if !spend(64*Int64(points.count)) {     // For its edges too
                return
            }
            var points = toPixels(points)
            var area = 0.0
            for i in 0..<points.count {
                let p = points[i]
                let q = points[(i + 1 == points.count) ? 0 : i + 1]
                area += p.x*q.y - q.x*p.y
            }
            if area < 0.0 {
                points.reverse()
            }
            polygons.append(points)
        }
        func round(_ p: SVGPoint) {
            var b = SVGImage.Builder()
            b.ellipse(p.x, p.y, half, half)
            for subpath in flatten(b.operations, SVGState.identity) {
                add(subpath.points)
            }
        }
        func join(_ p: SVGPoint, _ a: SVGPoint, _ b: SVGPoint, _ corner: Bool) {
            let turn = a.x*b.y - a.y*b.x
            let cos = a.x*b.x + a.y*b.y
            if turn == 0.0 && cos > 0.0 {
                return
            }
            if corner && pen.lineJoin == JoinStyle.ROUND {
                round(p)
                return
            }
            let side = (turn > 0.0) ? -half : half      // The outside of the turn
            let first = from(p, a, 0.0, side)
            let second = from(p, b, 0.0, side)
            // The length of the miter to the width is 1 / sin(angle / 2)
            let square = (1.0 + cos) / 2.0
            if corner && pen.lineJoin == JoinStyle.MITER && square > 0.0
                    && 1.0/square <= pen.miterLimit*pen.miterLimit {
                let reach = half*abs(turn) / (1.0 + cos)
                add([p, first, from(first, a, reach, 0.0), second])
                return
            }
            add([p, first, second])
        }
        // Strokes the points, none of them where the one before is
        func stroke(_ points: [SVGPoint], _ corner: [Bool], _ closed: Bool) {
            let square = pen.lineCap == CapStyle.PROJECTING_SQUARE
            if points.count < 2 {
                if pen.lineCap == CapStyle.ROUND {
                    round(points[0])
                } else if square {
                    let along = SVGPoint(x: 1.0, y: 0.0)
                    add([from(points[0], along, -half, -half), from(points[0], along, half, -half),
                            from(points[0], along, half, half), from(points[0], along, -half, half)])
                }
                return
            }
            let count = closed ? points.count : points.count - 1
            var first = SVGPoint()
            var before = SVGPoint()
            for i in 0..<count {
                let p = points[i]
                let q = points[(i + 1 == points.count) ? 0 : i + 1]
                // The unit vector from one point to the next
                let length = SVGCurve.distance(q.x - p.x, q.y - p.y)
                let d = SVGPoint(x: (q.x - p.x) / length, y: (q.y - p.y) / length)
                let start = (!closed && square && i == 0) ? -half : 0.0
                let end = (!closed && square && i == count - 1) ? half : 0.0
                add([from(p, d, start, -half), from(q, d, end, -half), from(q, d, end, half), from(p, d, start, half)])
                if i == 0 {
                    first = d
                } else {
                    join(p, before, d, corner[i])
                }
                before = d
            }
            if closed {
                join(points[0], before, first, true)
            } else if pen.lineCap == CapStyle.ROUND {
                round(points[0])
                round(points[points.count - 1])
            }
        }
        for subpath in flatten(operations, m) {
            for line in dashed(pen, subpath) {
                if !spend(16*Int64(line.points.count)) {
                    return polygons
                }
                var points = [line.points[0]]
                var corner = [line.corner[0]]
                points.reserveCapacity(line.points.count)
                corner.reserveCapacity(line.points.count)
                for i in 1..<max(1, line.points.count) where line.points[i] != points[points.count - 1] {
                    points.append(line.points[i])
                    corner.append(line.corner[i])
                }
                if line.closed && points.count > 1 && points[points.count - 1] == points[0] {
                    points.removeLast()
                    corner.removeLast()
                }
                stroke(points, corner, line.closed)
            }
        }
        return polygons
    }

    // Returns the dashes of the subpath, or the subpath itself without dashes, or
    // with ones too short to be seen.
    private func dashed(_ pen: Pen, _ subpath: Flattened) -> [Flattened] {
        let dashes = pen.dashes
        var sum = 0.0
        for length in dashes {
            sum += length
        }
        if dashes.isEmpty || !(sum*scale >= 0.5) {
            return [subpath]
        }
        var points = subpath.points
        var corner = subpath.corner
        if subpath.closed {
            points.append(points[0])
            corner.append(true)
        }
        var index = 0
        var left = pen.phase - (pen.phase/sum).rounded(.down)*sum
        while left >= dashes[index] {
            left -= dashes[index]
            index = (index + 1) % dashes.count
        }
        left = dashes[index] - left     // Of the dash or the gap
        var drawn = [Flattened]()
        if index % 2 == 0 {
            drawn.append(Flattened(points[0]))
        }
        func next() {
            index = (index + 1 == dashes.count) ? 0 : index + 1
            left = dashes[index]
        }
        // Goes that far along a line without its dashes
        func skip(_ distance: Double) {
            var distance = distance - (distance/sum).rounded(.down)*sum
            while distance > left && spend(1) {
                distance -= left
                next()
            }
            left -= distance
        }
        var near = SVGBox(0.0, 0.0, Double(width), Double(height))
        if let inverse = SVGRaster.finiteInverse(matrix) {
            let reach = pen.width*SVGState.goMax(1.0, pen.miterLimit)
            near = near.around(inverse).wider(reach, reach)
        }
        for i in 1..<max(1, points.count) {
            let p = points[i - 1]
            let q = points[i]
            func on(_ t: Double) -> SVGPoint {
                return SVGPoint(x: p.x + t*(q.x - p.x), y: p.y + t*(q.y - p.y))
            }
            let length = SVGCurve.distance(q.x - p.x, q.y - p.y)
            // The part of the line that is near the pixels
            let (t0, t1) = near.along(p, q)
            if !(t0 < t1) {
                skip(length)
                if index % 2 == 0 {
                    drawn.append(Flattened(q))
                }
                continue
            }
            var at = t0*length
            if t0 > 0.0 {
                skip(at)
                if index % 2 == 0 {
                    drawn.append(Flattened(on(t0)))
                }
            }
            let end = t1*length
            while end - at > left && spend(256) {
                at += left
                let cut = on(at / length)
                if index % 2 == 0 {
                    drawn[drawn.count - 1].add(cut, true)
                }
                next()
                if index % 2 == 0 {
                    drawn.append(Flattened(cut))
                }
            }
            left -= end - at
            if t1 < 1.0 {
                if index % 2 == 0 {
                    drawn[drawn.count - 1].add(on(t1), true)
                }
                skip(length - end)
                if index % 2 == 0 {
                    drawn.append(Flattened(q))
                }
            } else if index % 2 == 0 {
                drawn[drawn.count - 1].add(q, corner[i])
            }
        }
        return drawn
    }

    // A side of a polygon, from its top to its bottom.
    private struct Edge {
        var from: Int       // The rows it crosses, the last not
        var to: Int
        var x: Double
        var step: Double
        var winding: Int
    }

    // How much of each pixel polygons cover, of the box of pixels they are in.
    private struct Cover {
        var values: [UInt16]
        let left: Int
        let top: Int
        let width: Int
        let height: Int
    }

    // Returns how much of each pixel the polygons cover, or nil for none.
    private func coverage(_ polygons: [[SVGPoint]], _ evenOdd: Bool) -> Cover? {
        if spent {
            return nil
        }
        let rows = SVGRaster.ROWS
        let limit = SVGRaster.MAX_COORDINATE
        var edges = [Edge]()
        var left = Double.infinity
        var right = -Double.infinity
        var top = height*rows
        var bottom = 0
        var work: Int64 = 0
        for polygon in polygons {
            for i in 0..<polygon.count {
                var p = polygon[i]
                if !(abs(p.x) <= limit && abs(p.y) <= limit) {
                    return nil      // As a path that a PDF cannot hold is not drawn
                }
                var q = polygon[(i + 1 == polygon.count) ? 0 : i + 1]
                var winding = 1
                if p.y > q.y {
                    swap(&p, &q)
                    winding = -1
                }
                left = SVGState.goMin(left, SVGState.goMin(p.x, q.x))
                right = SVGState.goMax(right, SVGState.goMax(p.x, q.x))
                // The rows whose middle it crosses
                let from = SVGRaster.rowOf(p.y, height)
                let to = SVGRaster.rowOf(q.y, height)
                if from >= to {
                    continue
                }
                let step = (q.x - p.x) / (q.y - p.y)
                let x = p.x + ((Double(from) + 0.5)/Double(rows) - p.y)*step
                edges.append(Edge(from: from, to: to, x: x, step: step / Double(rows), winding: winding))
                top = min(top, from)
                bottom = max(bottom, to)
                work += Int64(to - from)
            }
        }
        if edges.isEmpty {
            return nil
        }
        let x0 = SVGRaster.whole(SVGState.goMax(0.0, SVGState.goMin(Double(width), left.rounded(.down))))
        let x1 = SVGRaster.whole(SVGState.goMax(0.0, SVGState.goMin(Double(width), right.rounded(.up))))
        let y0 = top / rows
        let y1 = (bottom + rows - 1) / rows
        let across = x1 - x0
        if x0 >= x1 || !spend(work + Int64(across*(y1 - y0))) {
            return nil
        }
        edges = SVGRaster.byFirstRow(edges, top, bottom)
        var sums = [Int32](repeating: 0, count: across*(y1 - y0))
        var active = [Edge]()
        var next = 0
        for row in top..<bottom {
            next = SVGRaster.nextRow(&active, edges, next, row)
            // Nearly in order already, or else sorted, which comes to the same order
            if !SVGRaster.order(&active) {
                if !spend(32*Int64(active.count)) {
                    return nil
                }
                active.sort { $0.x < $1.x }
            }
            sums.withUnsafeMutableBufferPointer { sums in
                let line = sums.baseAddress! + (row/rows - y0)*across
                active.withUnsafeBufferPointer { active in
                    var winding = 0
                    var i = 0
                    while i + 1 < active.count {
                        winding += active[i].winding
                        if winding != 0 && (!evenOdd || winding & 1 != 0) {
                            SVGRaster.cover(line, across, active[i].x - Double(x0), active[i + 1].x - Double(x0))
                        }
                        i += 1
                    }
                }
            }
        }
        return Cover(values: sums.map { UInt16(min(65535, $0)) }, left: x0, top: y0, width: across, height: y1 - y0)
    }

    // Returns the edges by their first rows, those of one row in their order.
    private static func byFirstRow(_ edges: [Edge], _ top: Int, _ bottom: Int) -> [Edge] {
        var starts = [Int](repeating: 0, count: bottom - top + 1)
        for edge in edges {
            starts[edge.from - top + 1] += 1
        }
        for i in 1..<starts.count {
            starts[i] += starts[i - 1]
        }
        var inOrder = edges
        for edge in edges {
            inOrder[starts[edge.from - top]] = edge
            starts[edge.from - top] += 1
        }
        return inOrder
    }

    // Makes the edges those that cross the row, moved to it, and returns the next
    // of all the edges, which are in the order of their tops.
    private static func nextRow(_ active: inout [Edge], _ edges: [Edge], _ next: Int, _ row: Int) -> Int {
        var next = next
        var count = 0
        active.withUnsafeMutableBufferPointer { active in
            var i = 0
            while i < active.count {
                if active[i].to > row {
                    active[count] = active[i]
                    active[count].x += active[count].step
                    count += 1
                }
                i += 1
            }
        }
        active.removeLast(active.count - count)
        while next < edges.count && edges[next].from == row {
            active.append(edges[next])
            next += 1
        }
        return next
    }

    // Puts the edges in the order they cross the row, or returns false when they
    // are too far from it.
    private static func order(_ active: inout [Edge]) -> Bool {
        return active.withUnsafeMutableBufferPointer { active in
            let most = 8*active.count
            var moves = 0
            var i = 1
            while i < active.count && moves <= most {
                let edge = active[i]
                var k = i
                while k > 0 && edge.x < active[k - 1].x {
                    active[k] = active[k - 1]
                    k -= 1
                }
                if k < i {
                    active[k] = edge
                    moves += i - k
                }
                i += 1
            }
            return moves <= most
        }
    }

    // Returns the first row whose middle is at y or below it.
    private static func rowOf(_ y: Double, _ height: Int) -> Int {
        let row = (y*Double(ROWS) - 0.5).rounded(.up)
        return whole(SVGState.goMax(0.0, SVGState.goMin(Double(height*ROWS), row)))
    }

    // Adds what a row of pixels has from one x to another, in 256ths of a pixel,
    // each a part of the ROWS rows that are together one.
    @inline(__always)
    private static func cover(_ line: UnsafeMutablePointer<Int32>, _ count: Int, _ from: Double, _ to: Double) {
        let part: Int32 = 64    // 65536 / ROWS / 256
        let limit = Double(count)
        let a = Int((max(0.0, min(limit, from))*256.0 + 0.5).rounded(.down))
        let b = Int((max(0.0, min(limit, to))*256.0 + 0.5).rounded(.down))
        if a >= b {
            return
        }
        let first = a >> 8
        let last = b >> 8
        if first == last {
            line[first] += Int32(b - a)*part
            return
        }
        line[first] += Int32(256 - a & 0xFF)*part
        var i = first + 1
        while i < last {
            line[i] += 256*part
            i += 1
        }
        if b & 0xFF != 0 {
            line[last] += Int32(b & 0xFF)*part
        }
    }

    // Fills the polygons with the paint, inside the clip paths.
    private func fill(_ plane: SVGDrawnPlane, _ polygons: [[SVGPoint]], _ evenOdd: Bool, _ clips: [SVGPath]?,
            _ paint: Paint) {
        guard var cover = coverage(polygons, evenOdd) else {
            return
        }
        for clip in (clips ?? []).dropFirst(outerClips) {
            let inside = clipCover(clip)
            if !spend(Int64(cover.width*cover.height)) {
                return
            }
            clipTo(inside.alpha, &cover)
        }
        cover.values.withUnsafeBufferPointer { values in
            for y in 0..<cover.height {
                fillRow(plane, values.baseAddress! + y*cover.width, cover.width, cover.left, cover.top + y, paint)
            }
        }
    }

    // Leaves of the coverage what is inside.
    private func clipTo(_ inside: UnsafeMutablePointer<UInt16>, _ cover: inout Cover) {
        let (left, top, across, down) = (cover.left, cover.top, cover.width, cover.height)
        let width = self.width
        cover.values.withUnsafeMutableBufferPointer { values in
            for y in 0..<down {
                let from = inside + (top + y)*width + left
                let to = values.baseAddress! + y*across
                var x = 0
                while x < across {
                    to[x] = UInt16(truncatingIfNeeded: SVGRaster.times(UInt32(to[x]), UInt32(from[x])))
                    x += 1
                }
            }
        }
    }

    // Fills a row of pixels, as much of each as it is covered.
    private func fillRow(_ plane: SVGDrawnPlane, _ cover: UnsafePointer<UInt16>, _ count: Int, _ left: Int, _ y: Int,
            _ paint: Paint) {
        let one = SVGRaster.ONE
        let start = y*width + left
        let alphas = plane.alpha + start
        let colored = plane.channels.count > 1
        var alpha: UInt32 = 0
        var rgb: Int32 = 0
        var at: ((Int, Int) -> (UInt32, Int32))?
        switch paint {
        case .solid(let a, let color):
            alpha = a
            rgb = color
        case .at(let paint):
            at = paint
        }
        var x = 0
        while x < count {
            if cover[x] != 0 {
                if let at = at {
                    (alpha, rgb) = at(left + x, y)
                }
                let a = SVGRaster.times(alpha, UInt32(cover[x]))
                let rest = one - a
                alphas[x] = UInt16(truncatingIfNeeded: SVGRaster.times(UInt32(alphas[x]), rest) + a)
                if colored {
                    var k = 1
                    while k < 4 {
                        let channel = plane.channels[k] + start
                        let value = UInt32(truncatingIfNeeded: rgb >> Int32(24 - 8*k) & 0xFF)*257
                        channel[x] = UInt16(min(one, SVGRaster.times(UInt32(channel[x]), rest)
                                + SVGRaster.times(value, a)))
                        k += 1
                    }
                }
            }
            x += 1
        }
    }

    // Returns how much of each pixel is inside the clip path, read once.
    private func clipCover(_ clip: SVGPath) -> SVGDrawnPlane {
        if let inside = clips[clip] {
            return inside
        }
        let plane = newPlane(false)
        let paint = Paint(Color.black, 1.0)
        if let parts = clip.parts {
            for part in parts {
                for run in part.text!.runs where run.clips() {
                    fillGlyphs(plane, part.text!, run, nil, nil, paint)
                }
            }
        } else {
            fill(plane, polygons(clip.operations, SVGState.identity), clip.evenOdd, nil, paint)
        }
        clips[clip] = plane
        return plane
    }

    /// Returns the pixels of the plane, drawn from those it is made of, each drawn
    /// once, or nil once the work is spent. In colors, what cuts it is of its alpha
    /// alone still.
    func drawnPlane(_ plane: SVGPlane, _ paths: [SVGPath], _ colored: Bool) -> SVGDrawnPlane? {
        var waiting = [(key: PlaneKey(plane: plane, colored: colored), made: false)]
        while let (key, made) = waiting.popLast() {
            if drawn[key] != nil {
                continue
            }
            if made {
                if !make(key, paths) {
                    return nil
                }
                continue
            }
            // It is drawn after those it is made of. Not by calls, as they can be
            // hundreds deep, and the stack of a thread small.
            waiting.append((key, true))
            if let b = key.plane.b {
                waiting.append((PlaneKey(plane: b, colored: false), false))
            }
            if let a = key.plane.a {
                waiting.append((PlaneKey(plane: a, colored: key.colored), false))
            }
        }
        return drawn[PlaneKey(plane: plane, colored: colored)]
    }

    // Draws the plane, once those it is made of are drawn, and returns false once
    // the work is spent.
    private func make(_ key: PlaneKey, _ paths: [SVGPath]) -> Bool {
        let (plane, colored) = (key.plane, key.colored)
        let result = newPlane(colored)
        drawn[key] = result
        if spent {
            return false
        }
        let a = plane.a.flatMap { drawn[PlaneKey(plane: $0, colored: colored)] }
        let b = plane.b.flatMap { drawn[PlaneKey(plane: $0, colored: false)] }
        // How far, in pixels: the pixels are upright in the space of the filter
        let dx = plane.x*unit.x
        let dy = plane.y*unit.y
        switch plane.kind {
        case .source:
            draw(result, paths)
        case .flood:
            result.alpha.update(repeating: UInt16(SVGRaster.ONE), count: result.size)
        case .offset:
            shift(result, a!, dx, dy)
        case .blur:
            result.copy(a!)
            if colored && plane.linear {
                SVGRaster.convert(result, true)
            }
            for channel in result.channels {
                blur(channel, dx, dy)
            }
            if colored && plane.linear {
                SVGRaster.convert(result, false)
            }
        case .spread:
            result.copy(a!)
            for channel in result.channels {
                spread(channel, dx, dy, plane.k[0] != 0.0)
            }
        case .scale:
            SVGRaster.scale(result, a!, plane.k[0], plane.k[1]*Double(SVGRaster.ONE))
        case .inside, .outside:
            SVGRaster.cut(result, a!, b!.alpha, plane.kind == .outside)
        case .arithmetic:
            SVGRaster.combine(result, a!, b!, plane.k)
        }
        return !spent
    }

    // Copies the plane moved by whole pixels.
    private func shift(_ to: SVGDrawnPlane, _ from: SVGDrawnPlane, _ dx: Double, _ dy: Double) {
        let moveX = SVGRaster.whole(SVGState.goMax(-1e6, SVGState.goMin(1e6, dx)) + 0.5)
        let moveY = SVGRaster.whole(SVGState.goMax(-1e6, SVGState.goMin(1e6, dy)) + 0.5)
        let first = max(0, moveX)
        let last = min(width, width + moveX)
        if first >= last {
            return
        }
        for (k, channel) in from.channels.enumerated() {
            var y = max(0, moveY)
            while y < min(height, height + moveY) {
                (to.channels[k] + (y*width + first)).update(
                        from: channel + ((y - moveY)*width + first - moveX), count: last - first)
                y += 1
            }
        }
    }

    // Sets the pixels to those of the other plane, their alpha times k plus c.
    private static func scale(_ to: SVGDrawnPlane, _ from: SVGDrawnPlane, _ k: Double, _ c: Double) {
        let alphas = from.alpha
        let faded = to.alpha
        var i = 0
        while i < to.size {
            let scaled = (Double(alphas[i])*k + c + 0.5).rounded(.down)
            faded[i] = UInt16(max(0.0, min(65535.0, scaled)))
            i += 1
        }
        for n in 1..<max(1, to.channels.count) {    // The color, times the new alpha
            let color = from.channels[n]
            let result = to.channels[n]
            i = 0
            while i < to.size {
                let alpha = UInt32(alphas[i])
                if alpha > 0 {
                    result[i] = UInt16(min(65535, (UInt32(color[i])*UInt32(faded[i]) + alpha/2) / alpha))
                }
                i += 1
            }
        }
    }

    // Sets the pixels to those of the other plane where the alpha is, or is not.
    private static func cut(_ to: SVGDrawnPlane, _ from: SVGDrawnPlane, _ by: UnsafeMutablePointer<UInt16>,
            _ outside: Bool) {
        let turned: UInt32 = outside ? 65535 : 0    // 65535 - by is by with its bits turned
        for (k, channel) in from.channels.enumerated() {
            let result = to.channels[k]
            var i = 0
            while i < to.size {
                result[i] = UInt16(truncatingIfNeeded: times(UInt32(channel[i]), UInt32(by[i]) ^ turned))
                i += 1
            }
        }
    }

    // Sets the alpha to k0 a b + k1 a + k2 b + k3.
    private static func combine(_ to: SVGDrawnPlane, _ a: SVGDrawnPlane, _ b: SVGDrawnPlane, _ k: [Double]) {
        let (k0, k1, k2, k3) = (k[0], k[1], k[2], k[3])
        let (result, alphaA, alphaB) = (to.alpha, a.alpha, b.alpha)
        var i = 0
        while i < to.size {
            let va = Double(alphaA[i]) / 65535.0
            let vb = Double(alphaB[i]) / 65535.0
            let value = k0*va*vb + k1*va + k2*vb + k3
            result[i] = UInt16((max(0.0, min(1.0, value))*65535.0 + 0.5).rounded(.down))
            i += 1
        }
    }

    // Takes the colors of the plane from sRGB to linear RGB, or back.
    private static func convert(_ plane: SVGDrawnPlane, _ linear: Bool) {
        let alphas = plane.alpha
        SVGFilter.linearized.withUnsafeBufferPointer { table in
            let table = table.baseAddress!
            for channel in plane.channels.dropFirst() {
                var i = 0
                while i < plane.size {
                    let a = UInt32(alphas[i])
                    if a != 0 {
                        var value = min(65535, (UInt32(channel[i])*65535 + a/2) / a)    // Not times the alpha
                        value = linear ? table[Int((value + 128)/257)] : SVGFilter.fromLinear(value, table)*257
                        channel[i] = UInt16(truncatingIfNeeded: times(value, a))
                    }
                    i += 1
                }
            }
        }
    }

    // Blurs the channel by a standard deviation of so many pixels across and down:
    // the mean of a box of pixels around each, three times, as SVG says a blur is
    // near enough (Filter Effects, 9.12).
    private func blur(_ channel: UnsafeMutablePointer<UInt16>, _ across: Double, _ down: Double) {
        let size = Int64(width*height)
        var line = [UInt16](repeating: 0, count: max(width, height))
        line.withUnsafeMutableBufferPointer { line in
            let line = line.baseAddress!
            for box in SVGRaster.boxes(across, width) {
                if !spend(size) {
                    return
                }
                for y in 0..<height {
                    SVGRaster.boxBlur(line, channel + y*width, width, 1, box)
                    (channel + y*width).update(from: line, count: width)
                }
            }
            for box in SVGRaster.boxes(down, height) {
                if !spend(size) {
                    return
                }
                for x in 0..<width {
                    SVGRaster.boxBlur(line, channel + x, height, width, box)
                    SVGRaster.setPixels(channel + x, line, height, width)
                }
            }
        }
    }

    // Sets pixels that far apart, as those of a column.
    private static func setPixels(_ to: UnsafeMutablePointer<UInt16>, _ from: UnsafeMutablePointer<UInt16>,
            _ count: Int, _ stride: Int) {
        var i = 0
        while i < count {
            to[i*stride] = from[i]
            i += 1
        }
    }

    // Returns the three boxes of a blur, how many pixels before each and after it,
    // or none for a blur of nothing.
    private static func boxes(_ deviation: Double, _ size: Int) -> [(Int, Int)] {
        // 3 * sqrt(2 * pi) / 4
        let d = whole(SVGState.goMin(deviation*1.8799712059732503 + 0.5, Double(2*size + 1)))
        if d < 2 {
            return []
        }
        let half = d / 2
        if d % 2 == 1 {
            return [(half, half), (half, half), (half, half)]
        }
        return [(half, half - 1), (half - 1, half), (half, half)]
    }

    // Sets each pixel to the mean of those in the box around it, those past the
    // ends being none.
    private static func boxBlur(_ to: UnsafeMutablePointer<UInt16>, _ from: UnsafeMutablePointer<UInt16>,
            _ count: Int, _ stride: Int, _ box: (Int, Int)) {
        let (before, after) = box
        let size = UInt64(before + after + 1)
        let half = size/2
        var sum: UInt64 = 0
        var i = 0
        while i < min(after, count) {
            sum += UInt64(from[i*stride])
            i += 1
        }
        i = 0
        while i < count {
            if i + after < count {
                sum += UInt64(from[(i + after)*stride])
            }
            if i - before - 1 >= 0 {
                sum -= UInt64(from[(i - before - 1)*stride])
            }
            to[i] = UInt16(truncatingIfNeeded: (sum + half) / size)
            i += 1
        }
    }

    // Sets each pixel to the most of those so many pixels around it, or, to shrink
    // what is drawn, to the least.
    private func spread(_ channel: UnsafeMutablePointer<UInt16>, _ across: Double, _ down: Double, _ shrink: Bool) {
        if !spend(4*Int64(width*height)) {
            return
        }
        var line = [UInt16](repeating: 0, count: max(width, height))
        var queue = [Int]()
        line.withUnsafeMutableBufferPointer { line in
            let line = line.baseAddress!
            func one(_ pixels: UnsafeMutablePointer<UInt16>, _ stride: Int, _ size: Int, _ radius: Double) {
                let reach = SVGRaster.whole(SVGState.goMin(radius, Double(size)) + 0.5)
                if reach > 0 {
                    SVGRaster.extreme(line, pixels, size, stride, reach, shrink, &queue)
                    SVGRaster.setPixels(pixels, line, size, stride)
                }
            }
            for y in 0..<height {
                one(channel + y*width, 1, width, across)
            }
            for x in 0..<width {
                one(channel + x, width, height, down)
            }
        }
    }

    // Sets each pixel to the most, or the least, of those within reach of it. Those
    // that can still be it are kept in order in a queue.
    private static func extreme(_ to: UnsafeMutablePointer<UInt16>, _ from: UnsafeMutablePointer<UInt16>,
            _ count: Int, _ stride: Int, _ reach: Int, _ least: Bool, _ queue: inout [Int]) {
        func value(_ i: Int) -> Int {   // Past the ends there is nothing
            let v = (i >= 0 && i < count) ? Int(from[i*stride]) : 0
            return least ? 65535 - v : v
        }
        if queue.count < count + 2*reach {
            queue = [Int](repeating: 0, count: count + 2*reach)
        }
        queue.withUnsafeMutableBufferPointer { queue in
            var head = 0
            var tail = 0
            var i = -reach
            while i < count + reach {
                let v = value(i)
                while tail > head && value(queue[tail - 1]) <= v {
                    tail -= 1
                }
                queue[tail] = i
                tail += 1
                if queue[head] < i - 2*reach {
                    head += 1
                }
                if i - reach >= 0 {
                    let extreme = value(queue[head])
                    to[i - reach] = UInt16(least ? 65535 - extreme : extreme)
                }
                i += 1
            }
        }
    }

    /// Returns the plane as a picture: its alpha the soft mask of one color or of
    /// its own, or nil when there is nothing in it.
    func picture(_ plane: SVGDrawnPlane, _ color: Int32) -> ImageData? {
        let size = plane.size
        let alphas = plane.alpha
        var alpha = [UInt8](repeating: 0, count: size)
        var drawn: UInt8 = 0
        alpha.withUnsafeMutableBufferPointer { alpha in
            var i = 0
            while i < size {
                alpha[i] = UInt8(truncatingIfNeeded: (UInt32(alphas[i]) + 128) / 257)
                drawn |= alpha[i]
                i += 1
            }
        }
        if drawn == 0 {
            return nil
        }
        if plane.channels.count == 1 {
            // A palette of the color alone
            let palette = [Int32(16), 8, 0].map { UInt8(truncatingIfNeeded: color >> $0) }
            return ImageData(width, height, bits: 1,
                    data: SVGRaster.deflated([UInt8](repeating: 0, count: (width + 7)/8*height)),
                    alpha: SVGRaster.deflated(alpha), palette: palette)
        }
        var pixels = [UInt8](repeating: 0, count: 3*size)
        pixels.withUnsafeMutableBufferPointer { pixels in
            for k in 0..<3 {
                let channel = plane.channels[k + 1]
                var i = 0
                while i < size {
                    if alpha[i] != 0 {
                        let a = UInt32(alphas[i])
                        pixels[3*i + k] = UInt8(min(255, (UInt32(channel[i])*255 + a/2) / a))
                    }
                    i += 1
                }
            }
        }
        return ImageData(width, height, bits: 8, data: SVGRaster.deflated(pixels), alpha: SVGRaster.deflated(alpha),
                palette: nil)
    }

    // Returns the bytes compressed, as those of a PNG are.
    static func deflated(_ data: [UInt8]) -> [UInt8] {
        var deflated = [UInt8]()
        FlateEncode(&deflated, data)
        return deflated
    }
}   // End of SVGRaster.swift
