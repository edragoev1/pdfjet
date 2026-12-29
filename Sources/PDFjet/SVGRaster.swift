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
    private let memory: UnsafeMutableRawPointer
    // The alpha, or the alpha, the red, the green and the blue
    let channels: [UnsafeMutablePointer<UInt16>]

    init(_ size: Int, colored: Bool) {
        let count = colored ? 4 : 1
        // Zeros that are not written until a pixel of them is, as most are not
        guard let memory = calloc(max(1, size*count), 2) else {
            fatalError("There is no memory for a plane of \(size) pixels.")
        }
        let pixels = memory.bindMemory(to: UInt16.self, capacity: max(1, size*count))
        self.size = size
        self.memory = memory
        channels = (0..<count).map { pixels + size*$0 }
    }

    deinit {
        free(memory)
    }

    var alpha: UnsafeMutablePointer<UInt16> {
        return channels[0]
    }

    // Copies the pixels of a plane of as many channels, but for one of no pixels.
    func copy(_ other: SVGDrawnPlane) {
        for (k, channel) in channels.enumerated() {
            channel.update(from: other.channels[k], count: min(size, other.size))
        }
    }

    func copyAlpha(_ other: SVGDrawnPlane) {
        alpha.update(from: other.alpha, count: min(size, other.size))
    }

    // Returns the alpha and the color of a pixel.
    @inline(__always)
    func colorAt(_ i: Int) -> (UInt32, Int32) {
        let alpha = UInt32(channels[0][i])
        if alpha == 0 {
            return (0, 0)
        }
        var color: UInt32 = 0
        for k in 1..<4 {
            color = color << 8 | min(255, (UInt32(channels[k][i])*255 + alpha/2) / alpha)
        }
        return (alpha, Int32(truncatingIfNeeded: color))
    }
}

/// The alpha and the color of each step of a gradient, and of what is before it.
final class SVGGradientTable {
    let alpha: UInt32
    let color: Int32
    var alphas = [UInt32]()
    var colors = [Int32]()

    init(_ alpha: UInt32, _ color: Int32) {
        self.alpha = alpha
        self.color = color
    }
}

/// A gradient, faded.
struct SVGGradientKey: Hashable {
    let gradient: SVGGradient
    let alpha: Double

    static func == (a: SVGGradientKey, b: SVGGradientKey) -> Bool {
        return a.gradient === b.gradient && a.alpha == b.alpha
    }

    func hash(into hasher: inout Hasher) {
        hasher.combine(ObjectIdentifier(gradient))
        hasher.combine(alpha)
    }
}

/// A pattern of a text.
struct SVGTextPattern: Hashable {
    let text: SVGText
    let fill: SVGPatternFill

    static func == (a: SVGTextPattern, b: SVGTextPattern) -> Bool {
        return a.text === b.text && a.fill === b.fill
    }

    func hash(into hasher: inout Hasher) {
        hasher.combine(ObjectIdentifier(text))
        hasher.combine(ObjectIdentifier(fill))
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

    /// How many gradients, each with an opacity, the steps are kept of, and how many
    /// patterns of texts.
    static let MAX_GRADIENT_TABLES = 256

    /// The most pixels across and down of a tile drawn here.
    static let MAX_TILE_PIXELS = 1024

    /// The most cells of a pattern that are drawn one by one.
    static let MAX_SHOWN_CELLS = 9.0

    /// How many clip paths, and tiles, are kept, drawn.
    static let MAX_CLIP_PLANES = 8

    /// How many pixels of a picture that is made smaller are read for one, across and
    /// down.
    static let PICTURE_GRID = 8.0

    /// The work of a glyph besides its points and pixels.
    static let GLYPH_COST: Int64 = 2000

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

    /// What pixels are drawn in: an alpha and a color, not times the alpha, and the
    /// work of a pixel of it.
    enum Paint {
        case solid(UInt32, Int32)
        case at(Int64, (Int, Int) -> (UInt32, Int32))

        init(_ color: Int32, _ alpha: Double) {
            self = .solid(SVGRaster.fixed(alpha), color)
        }

        var cost: Int64 {
            switch self {
            case .solid:
                return 4
            case .at(let cost, _):
                return cost
            }
        }
    }

    // Where a tile is, the same for all that is filled with it there, as the runs of a
    // text are.
    private struct TileKey: Hashable {
        let tile: ObjectIdentifier?
        let cell: [Double]
        let matrix: [Double]
    }

    // The paint of a pattern, or nil for one so small that its mean is drawn. It keeps
    // the pattern, as its tile is found by its address.
    private struct Tile {
        let fill: SVGPatternFill
        let paint: ((Int, Int) -> (UInt32, Int32))?
    }

    private struct PlaneKey: Hashable {
        let plane: SVGPlane
        let colored: Bool
    }

    let image: SVGImage
    let width: Int
    let height: Int
    let matrix: [Double]                // From the space of the image to the pixels
    let scale: Double                   // Of a length by it, on average
    private let unit: (x: Double, y: Double)    // Pixels in a unit of the space of the filter
    // The clip paths the element is in, which clip what the filter draws
    private var outerClips: Int
    private var clips = [SVGPath: SVGDrawnPlane]()
    var glyphs: Glyphs
    private var drawn = [PlaneKey: SVGDrawnPlane]()
    var maxTile = 0                     // The most pixels across and down of the tile of a pattern
    var nested = 0                      // How many filters it is in the raster of
    private var tiles = [TileKey: Tile]()      // The paints of the patterns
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

    // Returns another raster of the same pixels, and as many filters around it.
    private func apart(_ matrix: [Double], _ scale: Double) -> SVGRaster {
        let raster = SVGRaster(image, width, height, matrix, scale: scale, unit: unit, outerClips: 0, glyphs: glyphs)
        raster.maxTile = maxTile
        raster.nested = nested
        return raster
    }

    // Takes what stopped the other raster.
    private func join(_ other: SVGRaster) {
        spent = spent || other.spent
        unread = unread || other.unread
    }

    // Draws the paths, in no clip paths but their own, by another matrix.
    func drawApart(_ plane: SVGDrawnPlane, _ paths: [SVGPath], _ matrix: [Double], _ scale: Double) {
        let raster = apart(matrix, scale)
        raster.draw(plane, paths)
        join(raster)
    }

    // Draws the picture of the path in no clip paths but its own.
    func drawUnclipped(_ plane: SVGDrawnPlane, _ path: SVGPath) {
        let outer = outerClips
        outerClips = 0
        drawPicture(plane, path)
        outerClips = outer
    }

    // Returns how much of each pixel the operations of a box, in pixels, cover.
    func boxCover(_ operations: [PathOp]) -> Cover? {
        return coverage(polygons(operations, SVGRaster.inverseOf(matrix)), false)
    }

    // Counts the work, and returns whether it can be done.
    @discardableResult
    func spend(_ work: Int64) -> Bool {
        image.filterWork += work
        if image.filterWork > SVGRaster.MAX_WORK {
            spent = true
        }
        return !spent
    }

    // Returns an empty plane, of its alpha or in colors, and one of no pixels, in
    // which nothing may be drawn, once the work is spent.
    func newPlane(_ colored: Bool) -> SVGDrawnPlane {
        let size = width*height
        return SVGDrawnPlane(spend(Int64(size)*(colored ? 4 : 1)) ? size : 0, colored: colored)
    }

    /// Returns the product of two fractions of ONE, which 32 bits hold.
    @inline(__always)
    static func times(_ a: UInt32, _ b: UInt32) -> UInt32 {
        return (a &* b &+ 32767) / 65535
    }

    /// Returns the fraction, from 0 to 1, as one of ONE.
    @inline(__always)
    static func fixed(_ value: Double) -> UInt32 {
        if !(value > 0.0) {     // Or none
            return 0
        }
        return UInt32(min(1.0, value)*65535.0 + 0.5)    // Rounded down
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

    /// Returns the inverse of a matrix that has one, or that which changes nothing.
    static func inverseOf(_ m: [Double]) -> [Double] {
        return finiteInverse(m) ?? SVGState.identity
    }

    // Draws the paths in the plane, over what is in it.
    @inline(never)
    func draw(_ plane: SVGDrawnPlane, _ paths: [SVGPath]) {
        for path in paths {
            if spent {
                return
            }
            if path.blend != .NORMAL && plane.channels.count > 1 {
                drawBlended(plane, path)
            } else if path.group != nil {
                drawGroup(plane, path)
            } else if path.text != nil {
                drawText(plane, path)
            } else if path.picture != nil {
                drawPicture(plane, path)
            } else if path.knocks && path.fillAlpha < 1.0 {
                drawKnocked(plane, path)
            } else {
                drawPath(plane, path)
            }
        }
    }

    // Draws the path mixed with what is in the plane by its blend mode.
    @inline(never)
    private func drawBlended(_ plane: SVGDrawnPlane, _ path: SVGPath) {
        let own = newPlane(true)
        let mixed = newPlane(true)
        let whole = path.copy()
        whole.blend = .NORMAL
        draw(own, [whole])
        if spent || unread {
            return
        }
        SVGPixelFilter.blend(mixed, own, plane, path.blend)
        plane.copy(mixed)
    }

    // Draws the fill and the stroke over it as one group, faded.
    @inline(never)
    private func drawKnocked(_ plane: SVGDrawnPlane, _ path: SVGPath) {
        let whole = path.copy()
        whole.fillAlpha = 1.0
        whole.strokeAlpha = 1.0
        whole.knocks = false
        let group = SVGPath()
        group.group = [whole]
        group.opacity = path.fillAlpha
        drawGroup(plane, group)
    }

    // Draws a group, faded by its opacity and its mask, or what its filter draws of it.
    @inline(never)
    private func drawGroup(_ plane: SVGDrawnPlane, _ path: SVGPath) {
        guard let group = drawnGroup(path, plane.channels.count > 1) else {
            return
        }
        var mask: SVGDrawnPlane?
        if path.mask != nil {
            mask = drawnMask(path)
        }
        if !spent {
            fade(plane, group, mask, SVGRaster.fixed(Double(path.opacity)))
        }
    }

    private func drawnGroup(_ path: SVGPath, _ colored: Bool) -> SVGDrawnPlane? {
        if path.filter != nil {
            return drawFiltered(path)
        }
        let group = newPlane(colored)
        draw(group, path.group!)
        return group
    }

    @inline(never)
    private func drawnMask(_ path: SVGPath) -> SVGDrawnPlane {
        let mask = newPlane(!path.maskAlpha)
        let outer = outerClips
        outerClips = 0      // The paths of a mask have its clip paths alone
        draw(mask, image.maskOf(path))
        outerClips = outer
        return mask
    }

    // Returns what the filter of the path draws, or nil for nothing.
    @inline(never)
    private func drawFiltered(_ path: SVGPath) -> SVGDrawnPlane? {
        let element = path.filter!
        let outer = outerClips
        outerClips = max(outer, path.clips?.count ?? 0)     // They clip what the filter draws
        let filtered = drawnFilter(element, path)
        outerClips = outer
        guard let group = filtered, !spent else {
            return nil
        }
        for clip in (path.clips ?? []).dropFirst(outer) {
            let cover = clipCover(clip)
            if spent {
                return nil
            }
            SVGPixelFilter.keep(group, cover.alpha)
        }
        return group
    }

    @inline(never)
    private func drawnFilter(_ element: SVGElementFilter, _ path: SVGPath) -> SVGDrawnPlane? {
        let filter = element.filter
        guard let inverse = SVGRaster.finiteInverse(element.matrix), !filter.steps.isEmpty else {
            return nil
        }
        var bounds = image.extent(path.group!, inverse, false).with(image.extent(element.unpainted, inverse, false))
        if bounds.x0 > bounds.x1 {
            if !filter.userSpace {
                return nil
            }
            bounds = SVGBox(0.0, 0.0, 0.0, 0.0)
        }
        var (region, ok) = filter.regionOf(element, bounds)
        let m = SVGState.multiply(matrix, element.matrix)
        if filter.unbounded {   // Farther than a filter in it can bring it back from
            region = around(m)
        }
        if !ok {
            return nil
        }
        if m[1] == 0.0 && m[2] == 0.0 && m[0] > 0.0 && m[3] > 0.0 && shows(region.around(m)) {
            return filtered(element, path.group!, bounds, region)
        }
        return filteredApart(element, path, bounds, region)
    }

    // Returns the pixels and as many around them on each side, by the inverse of the
    // matrix.
    private func around(_ m: [Double]) -> SVGBox {
        let all = SVGBox(0.0, 0.0, Double(width), Double(height))
        return all.wider(all.x1, all.y1).around(SVGRaster.inverseOf(m))
    }

    // Returns true when the box, of its pixels, is in the raster.
    private func shows(_ box: SVGBox) -> Bool {
        return box.x0 >= -0.01 && box.y0 >= -0.01 && box.x1 <= Double(width) + 0.01 && box.y1 <= Double(height) + 0.01
    }

    // Returns what the filter of the path draws, as filtered does, of an element that
    // is turned, whose filter works along the axes of the element, or that is not all
    // in the raster, where the filter can move what is outside it: drawn in a raster of
    // its own, upright, and the pixels taken from there.
    @inline(never)
    private func filteredApart(_ element: SVGElementFilter, _ path: SVGPath, _ bounds: SVGBox,
            _ region: SVGBox) -> SVGDrawnPlane? {
        guard let own = rasterApart(element, path, bounds, region) else {
            return nil
        }
        let drawn = own.raster.filtered(element, path.group!, bounds, element.filter.unbounded ? own.box : region)
        join(own.raster)
        guard let pixels = drawn, !spent && !unread else {
            return nil
        }
        return taken(pixels, own.raster)
    }

    @inline(never)
    private func rasterApart(_ element: SVGElementFilter, _ path: SVGPath, _ bounds: SVGBox,
            _ region: SVGBox) -> (raster: SVGRaster, box: SVGBox)? {
        let m = SVGState.multiply(matrix, element.matrix)
        guard SVGRaster.finiteInverse(m) != nil, let toImage = SVGRaster.finiteInverse(element.matrix),
                scale > 0.0 else {
            return nil
        }
        // What is farther out than the raster is large is not seen
        var box = region.within(around(m))
        let source = image.extent(path.group!, toImage, true)
        box = box.within(element.filter.drawnBox(element, bounds, source,
                1.0/SVGCurve.distance(m[0], m[1]), 1.0/SVGCurve.distance(m[2], m[3])))
        if box.isEmpty {
            return nil
        }
        let planes = (4*(3 + element.filter.steps.count + SVGImage.nesting(path.group!))) << min(8, nested + 1)
        guard let own = image.rasterOf(path, box, 1.0/scale, Int64(64*planes) + element.filter.cost, planes) else {
            return nil
        }
        own.nested = nested + 1
        own.glyphs = glyphs
        own.maxTile = maxTile
        return (own, box)
    }

    // Returns a plane of the pixels that another raster drew, each of the four nearest
    // to it there.
    @inline(never)
    private func taken(_ drawn: SVGDrawnPlane, _ own: SVGRaster) -> SVGDrawnPlane? {
        let plane = newPlane(true)
        guard let inverse = SVGRaster.finiteInverse(matrix), spend(20*Int64(width)*Int64(height)) else {
            return nil
        }
        let to = SVGAffine(SVGState.multiply(own.matrix, inverse))
        let across = own.width
        let down = own.height
        for i in 0..<plane.size {
            var (x, y) = to.at(Double(i % width) + 0.5, Double(i / width) + 0.5)
            x -= 0.5
            y -= 0.5
            if !(x > -1.0 && y > -1.0 && x < Double(across) && y < Double(down)) {
                continue
            }
            let left = x.rounded(.down)
            let top = y.rounded(.down)
            x -= left
            y -= top
            let at = Int(top)*across + Int(left)
            let isLeft = left >= 0.0
            let isRight = Int(left) + 1 < across
            let isAbove = top >= 0.0
            let isBelow = Int(top) + 1 < down
            let w0 = (1.0 - x)*(1.0 - y)
            let w1 = x*(1.0 - y)
            let w2 = (1.0 - x)*y
            let w3 = x*y
            for k in 0..<4 {
                let channel = drawn.channels[k]
                var value = 0.0
                if isLeft && isAbove {
                    value += w0*Double(channel[at])
                }
                if isRight && isAbove {
                    value += w1*Double(channel[at + 1])
                }
                if isLeft && isBelow {
                    value += w2*Double(channel[at + across])
                }
                if isRight && isBelow {
                    value += w3*Double(channel[at + across + 1])
                }
                plane.channels[k][i] = UInt16((value + 0.5).rounded(.down))
            }
        }
        return plane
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
                fill(plane, strokes(path), false, path.clips, paint)
            }
        }
    }

    // Returns the polygons that the stroke of the path is.
    @inline(never)
    private func strokes(_ path: SVGPath) -> [[SVGPoint]] {
        var pen = Pen(width: Double(path.strokeWidth), lineCap: path.lineCap, lineJoin: path.lineJoin,
                miterLimit: Double(path.miterLimit))
        if let dashArray = path.dashArray {
            pen.dashes = dashArray.map { Double($0) }
            pen.phase = Double(SVGImage.dashPhase(path))
        }
        if let p = path.pen {
            // The path goes through the inverse of the pen's matrix, and the stroke back
            let m = [p[0], p[1], p[2], p[3], 0.0, 0.0]
            if let inverse = SVGRaster.finiteInverse(m) {
                let raster = apart(SVGState.multiply(matrix, m), scale*SVGImage.largestScale(m))
                let polygons = raster.strokes(path.operations, inverse, pen)
                join(raster)
                return polygons
            }
        }
        return strokes(path.operations, SVGState.identity, pen)
    }

    // Returns the paint of a fill or a stroke: its color, its gradient, or the tile of
    // its pattern, or the mean of what that draws.
    private func paintOf(_ color: Int32, _ alpha: Float, _ gradient: SVGGradientFill?,
            _ pattern: SVGPatternFill?) -> Paint {
        if let pattern = pattern {
            if let paint = tilePaint(pattern, Double(alpha)) {
                return paint
            }
            let mean = meanOf(pattern)
            return Paint(mean.color, Double(alpha)*mean.alpha)
        }
        if let gradient = gradient {
            return gradientPaint(gradient, Double(alpha))
        }
        return Paint(color, Double(alpha))
    }

    // Returns the paint of a pattern: the pixels of its tile, or nil for one so small
    // that its mean is drawn.
    @inline(never)
    private func tilePaint(_ f: SVGPatternFill, _ alpha: Double) -> Paint? {
        let key = TileKey(tile: f.tile.map { ObjectIdentifier($0) }, cell: f.cell, matrix: f.matrix)
        var tile = tiles[key]
        if tile == nil {
            if tiles.count == SVGRaster.MAX_CLIP_PLANES {
                tiles = [:]
            }
            tile = Tile(fill: f, paint: drawnTile(f))
            tiles[key] = tile
        }
        guard let paint = tile!.paint else {
            return nil
        }
        let faded = SVGRaster.fixed(alpha)
        return .at(20, { (x, y) in
            let (alpha, color) = paint(x, y)
            return (SVGRaster.times(alpha, faded), color)
        })
    }

    // Draws the tile of a pattern, and returns the paint of it.
    @inline(never)
    private func drawnTile(_ f: SVGPatternFill) -> ((Int, Int) -> (UInt32, Int32))? {
        let m = SVGState.multiply(matrix, f.matrix)
        let cell = f.cell
        let across = cell[2]*SVGCurve.distance(m[0], m[1])
        let down = cell[3]*SVGCurve.distance(m[2], m[3])
        guard let tile = f.tile, let inverse = SVGRaster.finiteInverse(m), across >= 2.0 && down >= 2.0,
                across < 1e9 && down < 1e9 else {
            return nil
        }
        let most = Double((maxTile == 0) ? SVGRaster.MAX_TILE_PIXELS : maxTile)
        if maxTile == 0 && (across > most || down > most) {     // In a tile they would be kept for each level
            // Larger than its pixels here: the cells that are seen, as large as they are
            let shown = SVGBox(0.0, 0.0, Double(width), Double(height)).around(inverse)
            let x0 = ((shown.x0 - cell[0])/cell[2]).rounded(.down)
            let y0 = ((shown.y0 - cell[1])/cell[3]).rounded(.down)
            let x1 = ((shown.x1 - cell[0])/cell[2]).rounded(.up)
            let y1 = ((shown.y1 - cell[1])/cell[3]).rounded(.up)
            if (x1 - x0)*(y1 - y0) <= SVGRaster.MAX_SHOWN_CELLS {
                return drawnCells(f, tile, m, SVGRaster.whole(x1 - x0), SVGRaster.whole(y1 - y0), x0, y0,
                        shown.wider(cell[2]/across, cell[3]/down))
            }
        }
        let w = max(1, SVGRaster.whole(min(across, most).rounded(.up)))
        let h = max(1, SVGRaster.whole(min(down, most).rounded(.up)))
        guard let plane = drawnTile(tile, cell, w, h, max(64, Int(most)/2)) else {      // Of those in it
            return nil
        }
        let to = SVGAffine(inverse)
        let (left, top, right, bottom) = (cell[0], cell[1], cell[2], cell[3])
        return { (px, py) in
            var (x, y) = to.at(Double(px) + 0.5, Double(py) + 0.5)
            x = (x - left) / right
            y = (y - top) / bottom
            let column = min(w - 1, SVGRaster.whole((x - x.rounded(.down))*Double(w)))
            let row = min(h - 1, SVGRaster.whole((y - y.rounded(.down))*Double(h)))
            return plane.colorAt(row*w + column)
        }
    }

    // Returns the pixels of a tile, that many across and down, or nil once the work is
    // spent, or when a picture is not read.
    @inline(never)
    private func drawnTile(_ tile: SVGTile, _ cell: [Double], _ w: Int, _ h: Int, _ maxTile: Int) -> SVGDrawnPlane? {
        let t = tile.matrix
        let sx = Double(w) / (t[0]*cell[2])
        let sy = Double(h) / (t[3]*cell[3])
        let m = [sx, 0.0, 0.0, sy, -((t[0]*cell[0] + t[4])*sx), -((t[3]*cell[1] + t[5])*sy)]
        let part = SVGRaster(image, w, h, m, scale: (sx*sy).squareRoot(), unit: (0.0, 0.0), outerClips: 0,
                glyphs: glyphs)
        part.nested = nested
        part.maxTile = maxTile
        let plane = part.newPlane(true)
        part.draw(plane, SVGImage.chosen(tile.paths))
        join(part)
        return (spent || unread) ? nil : plane
    }

    // Draws the cells of the pattern, that many across and down from the one of the
    // column and the row, in the box that is shown, in the pixels of the raster, and
    // returns the paint of them.
    @inline(never)
    private func drawnCells(_ f: SVGPatternFill, _ tile: SVGTile, _ m: [Double], _ columns: Int, _ rows: Int,
            _ column: Double, _ row: Double, _ shown: SVGBox) -> ((Int, Int) -> (UInt32, Int32))? {
        guard let toTile = SVGRaster.finiteInverse(tile.matrix) else {
            return nil
        }
        let plane = newPlane(true)
        var i = 0
        while i < columns*rows && !spent {
            let x = (column + Double(i % columns))*f.cell[2]
            let y = (row + Double(i / columns))*f.cell[3]
            i += 1
            let moved = SVGState.multiply(SVGState.multiply(m, [1.0, 0.0, 0.0, 1.0, x, y]), toTile)
            let part = apart(moved, abs(moved[0]*moved[3] - moved[1]*moved[2]).squareRoot())
            part.maxTile = max(64, ((maxTile == 0) ? SVGRaster.MAX_TILE_PIXELS : maxTile)/2)
            let drawn = part.newPlane(true)
            part.draw(drawn, SVGImage.chosen(tile.paths))
            join(part)
            if spent || unread {
                return nil
            }
            let left = f.cell[0] + x
            let top = f.cell[1] + y
            let box = SVGBox(left, top, left + f.cell[2], top + f.cell[3]).within(shown)
            if box.isEmpty {
                continue
            }
            let cell = SVGPath()
            cell.operations = box.operations(f.matrix)
            let cover = clipCover(cell)
            if spent {
                break
            }
            SVGPixelFilter.keep(drawn, cover.alpha)
            SVGPixelFilter.over(plane, drawn)
        }
        if spent {
            return nil
        }
        let width = self.width
        return { (px, py) in plane.colorAt(py*width + px) }
    }

    // Returns the mean color of what a tile draws, and its alpha.
    func meanOf(_ f: SVGPatternFill) -> (color: Int32, alpha: Double) {
        if let mean = f.mean {
            unread = unread || f.unread
            return mean
        }
        let none = (color: Color.black, alpha: 0.0)
        guard let tile = f.tile else {
            return none
        }
        let size = SVGRaster.MEAN_SIZE
        let cell = f.cell
        let t = tile.matrix
        let across = t[0]*cell[2] / Double(size)
        let down = t[3]*cell[3] / Double(size)
        if !(across > 0.0 && down > 0.0) {
            return none
        }
        let m = [1.0 / across, 0.0, 0.0, 1.0 / down, -(t[0]*cell[0] + t[4]) / across, -(t[3]*cell[1] + t[5]) / down]
        let part = SVGRaster(image, size, size, m, scale: (m[0]*m[3]).squareRoot(), unit: (0.0, 0.0),
                outerClips: 0, glyphs: glyphs)
        let plane = part.newPlane(true)
        part.draw(plane, SVGImage.chosen(tile.paths))
        f.unread = part.unread
        join(part)
        if part.spent {
            return none
        }
        let sums = plane.channels.map { channel in (0..<plane.size).reduce(Int64(0)) { $0 + Int64(channel[$1]) } }
        var mean = (color: Int32(0), alpha: 0.0)
        if sums[0] > 0 {
            for sum in sums[1...] {
                mean.color = mean.color << 8 | Int32(truncatingIfNeeded: (sum*255 + sums[0]/2) / sums[0])
            }
            mean.alpha = Double(sums[0]) / Double(size*size*Int(SVGRaster.ONE))
        }
        f.mean = mean
        return mean
    }

    // Returns the steps of a gradient, each worked out once.
    @inline(never)
    private func gradientTable(_ g: SVGGradient, _ alpha: Double) -> SVGGradientTable {
        let key = SVGGradientKey(gradient: g, alpha: alpha)
        if let table = image.gradientTables[key] {
            return table
        }
        let steps = SVGRaster.GRADIENT_STEPS
        spend(20*Int64(steps))
        let table = SVGGradientTable(SVGRaster.fixed(alpha*g.stops[0].opacity), g.stops[0].color & 0xFFFFFF)
        table.alphas.reserveCapacity(steps + 1)
        table.colors.reserveCapacity(steps + 1)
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
            table.alphas.append(SVGRaster.fixed(alpha*(a.opacity + part*(b.opacity - a.opacity))))
            var color: Int32 = 0
            for shift in [Int32(16), 8, 0] {
                let from = Double(a.color >> shift & 0xFF)
                let to = Double(b.color >> shift & 0xFF)
                color = color << 8 | Int32((from + part*(to - from) + 0.5).rounded(.down))
            }
            table.colors.append(color)
        }
        if image.gradientTables.count >= SVGRaster.MAX_GRADIENT_TABLES {
            image.gradientTables = [:]
        }
        image.gradientTables[key] = table
        return table
    }

    // Returns the paint of a gradient.
    @inline(never)
    private func gradientPaint(_ f: SVGGradientFill, _ alpha: Double) -> Paint {
        guard let g = f.gradient, let inverse = SVGRaster.finiteInverse(SVGState.multiply(matrix, f.matrix)) else {
            return Paint(Color.black, 0.0)
        }
        let table = gradientTable(g, alpha)
        // The gradient from 0 to 1, without its copies
        let c = f.coords
        let radial = g.radial
        let spread = g.spread
        let to = SVGAffine(inverse)
        return .at(radial ? 40 : 20, { (px, py) in
            let (x, y) = to.at(Double(px) + 0.5, Double(py) + 0.5)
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
            if t < 0.0 {        // Several stops can be at 0, the first of them for what is before it
                return (table.alpha, table.color)
            }
            let i = Int(min(1.0, t)*Double(SVGRaster.GRADIENT_STEPS) + 0.5)
            return (table.alphas[i], table.colors[i])
        })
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

    // Draws the picture of an image element. The colors of a JPEG are not read.
    @inline(never)
    private func drawPicture(_ plane: SVGDrawnPlane, _ path: SVGPath) {
        let picture = path.picture!
        let data = picture.data.image
        let colored = plane.channels.count > 1
        var paint = Paint(Color.black, Double(path.fillAlpha))
        if colored || !data.alpha.isEmpty || data.colorKeyMask != nil {
            guard let samples = samplesOf(picture.data) else {
                unread = unread || colored
                return
            }
            guard let at = picturePaint(picture, samples, SVGRaster.fixed(Double(path.fillAlpha))) else {
                return
            }
            paint = .at(4, at)
        }
        fill(plane, polygons(path.operations, SVGState.identity), false, path.clips, paint)
    }

    // Returns what a picture draws in each pixel, or nil for nothing.
    @inline(never)
    private func picturePaint(_ picture: SVGPicture, _ samples: SVGPictureSamples,
            _ alpha: UInt32) -> ((Int, Int) -> (UInt32, Int32))? {
        let m = SVGState.multiply(matrix, picture.matrix)
        guard let inverse = SVGRaster.finiteInverse(m) else {
            return nil
        }
        let data = picture.data.image
        let w = Double(data.pixelWidth)
        let h = Double(data.pixelHeight)
        // The pixels of the picture in one of these, across and down
        let across = SVGState.goMax(abs(inverse[0]), abs(inverse[2]))*w
        let down = SVGState.goMax(abs(inverse[1]), abs(inverse[3]))*h
        let grid = SVGRaster.PICTURE_GRID
        let columns = Int(max(1.0, min(grid, (across - 0.001).rounded(.up))))
        let rows = Int(max(1.0, min(grid, (down - 0.001).rounded(.up))))
        let area = min(abs(m[0]*m[3] - m[1]*m[2]), Double(width*height))
        if !spend(8*Int64(columns*rows + 3)*Int64(area)) {
            return nil
        }
        let nearest = columns*rows > 1 || !data.interpolated
        let to = SVGAffine(inverse)
        return { (px, py) in
            var sum = PictureSum(samples, data.pixelWidth, data.pixelHeight)
            for row in 0..<rows {
                let dy = Double(py) + (Double(row) + 0.5)/Double(rows)
                for column in 0..<columns {
                    let dx = Double(px) + (Double(column) + 0.5)/Double(columns)
                    var (x, y) = to.at(dx, dy)
                    x = SVGState.goMax(0.0, SVGState.goMin(w, x*w))
                    y = SVGState.goMax(0.0, SVGState.goMin(h, y*h))
                    if nearest {        // As it is
                        sum.add(SVGRaster.whole(x), SVGRaster.whole(y), 1.0)
                        continue
                    }
                    x = max(0.0, x - 0.5)
                    y = max(0.0, y - 0.5)
                    let left = SVGRaster.whole(x)
                    let top = SVGRaster.whole(y)
                    x -= Double(left)
                    y -= Double(top)
                    sum.add(left, top, (1.0 - x)*(1.0 - y))
                    sum.add(left + 1, top, x*(1.0 - y))
                    sum.add(left, top + 1, (1.0 - x)*y)
                    sum.add(left + 1, top + 1, x*y)
                }
            }
            let (a, color) = sum.mean()
            return (SVGRaster.times(alpha, a), color)
        }
    }

    // Adds up pixels of a picture.
    private struct PictureSum {
        private let samples: SVGPictureSamples
        private let width: Int
        private let height: Int
        private var red = 0.0       // Times the alpha, as the others
        private var green = 0.0
        private var blue = 0.0
        private var alpha = 0.0
        private var weight = 0.0

        init(_ samples: SVGPictureSamples, _ width: Int, _ height: Int) {
            self.samples = samples
            self.width = width
            self.height = height
        }

        @inline(__always)
        mutating func add(_ x: Int, _ y: Int, _ part: Double) {
            let at = min(y, height - 1)*width + min(x, width - 1)
            weight += part
            let value = part*(samples.alpha.map { Double($0[at]) } ?? 255.0)
            alpha += value
            red += value*Double(samples.colors[3*at])
            green += value*Double(samples.colors[3*at + 1])
            blue += value*Double(samples.colors[3*at + 2])
        }

        // Returns the alpha and the color of what was added.
        func mean() -> (UInt32, Int32) {
            if !(alpha > 0.0) {
                return (0, 0)
            }
            func channel(_ value: Double) -> Int32 {
                return Int32(min(255.0, (value/alpha + 0.5).rounded(.down)))
            }
            return (SVGRaster.fixed(alpha/weight/255.0), channel(red) << 16 | channel(green) << 8 | channel(blue))
        }
    }

    // Draws the glyphs of a text, as their outlines, and its lines. A font with no
    // outlines, as Helvetica, draws nothing here.
    @inline(never)
    private func drawText(_ plane: SVGDrawnPlane, _ path: SVGPath) {
        let text = path.text!
        for run in text.runs {
            if run.drawn().isEmpty || !(run.fontSize > 0.0) || run.invisible {
                continue
            }
            fillLines(plane, path, run, SVGText.UNDERLINE | SVGText.OVERLINE)
            for pass in 0..<2 {
                if (pass == 0) != run.strokeFirst {
                    if run.fill != Color.transparent, let paint = paintOf(text, run, false) {
                        fillGlyphs(plane, text, run, nil, path.clips, paint)
                    }
                } else if run.stroke != Color.transparent, let paint = paintOf(text, run, true) {
                    let m = text.matrix
                    let scale = abs(m[0]*m[3] - m[1]*m[2]).squareRoot()
                    let pen = Pen(width: Double(run.strokeWidth)*scale, lineCap: CapStyle.BUTT, lineJoin: run.lineJoin,
                            miterLimit: Double(run.miterLimit))
                    fillGlyphs(plane, text, run, pen, path.clips, paint)
                }
            }
            fillLines(plane, path, run, SVGText.LINE_THROUGH)
        }
    }

    // Returns the paint of the fill or the stroke of a run, or nil for a pattern that
    // draws nothing.
    @inline(never)
    private func paintOf(_ text: SVGText, _ run: SVGText.Run, _ stroke: Bool) -> Paint? {
        var color = stroke ? run.stroke : run.fill
        var alpha = stroke ? run.strokeAlpha : run.fillAlpha
        var gradient: SVGGradientFill?
        if let g = stroke ? run.strokeGradient : run.fillGradient {
            var spent = 0
            let reach = stroke ? SVGImage.strokeReach(run.strokeWidth, run.miterLimit) : 0.0
            (color, alpha, gradient) = text.gradient(g, color, alpha, reach, &spent)
        }
        var pattern = stroke ? run.strokePattern : run.fillPattern
        if let f = pattern {
            pattern = patternOf(text, f)
            if pattern == nil {
                return nil
            }
        }
        return paintOf(color, alpha, gradient, pattern)
    }

    // Returns the pattern in the box of the text, made once for its runs, or nil for
    // one that draws nothing.
    private func patternOf(_ text: SVGText, _ f: SVGPatternFill) -> SVGPatternFill? {
        let key = SVGTextPattern(text: text, fill: f)
        if let pattern = image.textPatterns[key] {
            return pattern
        }
        if image.textPatterns.count >= SVGRaster.MAX_GRADIENT_TABLES {
            image.textPatterns = [:]
        }
        let pattern = text.pattern(f)
        image.textPatterns[key] = .some(pattern)
        return pattern
    }

    // Fills the lines of the kinds that are in another color than the run.
    private func fillLines(_ plane: SVGDrawnPlane, _ path: SVGPath, _ run: SVGText.Run, _ kinds: Int) {
        for line in run.lines where !line.own && line.kinds & kinds != 0 && line.fill != Color.transparent {
            fill(plane, polygons(run.linesOf(line, kinds), path.text!.matrix), false, path.clips,
                    paintOf(line.fill, line.alpha, nil, nil))
        }
    }

    // Fills the glyphs of a run, or strokes them with the pen.
    @inline(never)
    private func fillGlyphs(_ plane: SVGDrawnPlane, _ text: SVGText, _ run: SVGText.Run, _ pen: Pen?,
            _ clips: [SVGPath]?, _ paint: Paint) {
        func draw(_ operations: [PathOp], _ m: [Double]) {
            if let pen = pen {
                fill(plane, strokes(operations, m, pen), false, clips, paint)
            } else {
                fill(plane, polygons(operations, m), false, clips, paint)
            }
        }
        let lines = run.ownLines()
        if !lines.isEmpty {
            draw(lines, text.matrix)
        }
        eachGlyph(text, run, draw)
    }

    // Calls draw with the outline of each glyph of the run and the matrix from it to
    // the space of the image.
    @inline(never)
    private func eachGlyph(_ text: SVGText, _ run: SVGText.Run, _ draw: ([PathOp], [Double]) -> Void) {
        let font = run.font!
        guard !font.isCoreFont && !font.isCJK, let outline = try? font.program?.outlines() else {
            return
        }
        var letters = run.letters ?? []
        if run.letters == nil {
            var x = run.px
            let clusters = SVGText.clusters(run.drawn())
            for (i, cluster) in clusters.enumerated() {
                letters.append(SVGLetter(text: cluster, x: Double(x), y: Double(run.py)))
                x += run.advance(clusters, i)
            }
        }
        let size = Double(run.fontSize)
        let unit = size / Double(font.unitsPerEm)
        for letter in letters {
            let at = SVGState.multiply(text.matrix, letter.matrix)
            var along = 0.0
            var codePoints = [Int]()
            var gids = [Int]()
            var marked = false
            for ch in letter.text.unicodeScalars {
                let c = Int(ch.value)
                if Font.isJoinerOrRLM(ch.value) || c == 0xFEFF || Font.isIgnorable(c) {
                    continue
                }
                codePoints.append(c)
                gids.append(Page.glyphOf(font, c))
                marked = marked || Page.isMark(c)
            }
            var offsets: [Int]?
            if marked && font.gpos != nil {
                offsets = Page.markOffsets(font, codePoints, gids)
            }
            for (k, gid) in gids.enumerated() {
                var dx = along
                var dy = 0.0
                if let offsets = offsets {
                    dx += Double(offsets[2*k])*unit
                    dy = -(Double(offsets[2*k + 1])*unit)
                }
                let m = SVGState.multiply(at,
                        SVGState.multiply([size, 0.0, 0.0, -size, dx, dy], outline.matrixOf(gid)))
                spend(SVGRaster.GLYPH_COST)
                let operations = glyph(font, outline, gid)
                if !operations.isEmpty {
                    draw(operations, m)
                }
                along += Double(font.advanceWidthOf(codePoints[k]))*size / Double(font.unitsPerEm)
            }
        }
    }

    // Returns the outline of the glyph, in the units of its font.
    private func glyph(_ font: Font, _ outline: GlyphOutline, _ gid: Int) -> [PathOp] {
        let key = Glyphs.Key(font: ObjectIdentifier(font), gid: gid)
        if let operations = glyphs.operations[key] {
            return operations
        }
        var b = SVGBuilder()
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
    struct Flattened {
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
    struct Pen {
        let width: Double
        let lineCap: CapStyle
        let lineJoin: JoinStyle
        let miterLimit: Double
        var dashes = [Double]()     // None for a solid line
        var phase = 0.0
        // The sum of the dashes, the one a subpath starts in and what is left of it
        var started = false
        var sum = 0.0
        var left = 0.0
        var first = 0
    }

    // The point that far along the direction and to the side of it.
    private static func from(_ p: SVGPoint, _ d: SVGPoint, _ along: Double, _ side: Double) -> SVGPoint {
        return SVGPoint(x: p.x + d.x*along - d.y*side, y: p.y + d.y*along + d.x*side)
    }

    // Returns the polygons that a stroke of the operations is, all of them the same
    // way round: a rectangle for each line, and its joins and its caps.
    private func strokes(_ operations: [PathOp], _ m: [Double], _ pen: Pen) -> [[SVGPoint]] {
        var pen = pen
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
            var b = SVGBuilder()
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
            for line in dashed(&pen, subpath) {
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
    func dashed(_ pen: inout Pen, _ subpath: Flattened) -> [Flattened] {
        let dashes = pen.dashes
        if !pen.started {
            pen.sum = 0.0       // As a subpath before may have been left without dashes
            for length in dashes {
                pen.sum += length
            }
        }
        let sum = pen.sum
        if dashes.isEmpty || !(sum*scale >= 0.5) {
            return [subpath]
        }
        var points = subpath.points
        var corner = subpath.corner
        if subpath.closed {
            points.append(points[0])
            corner.append(true)
        }
        if !pen.started {       // Once, for all the subpaths
            var index = 0
            var left = pen.phase - (pen.phase/sum).rounded(.down)*sum
            while left > dashes[index] || left > 0.0 && left == dashes[index] {
                left -= dashes[index]
                index = (index + 1) % dashes.count
            }
            pen.first = index
            pen.left = dashes[index] - left
            pen.started = true
        }
        var index = pen.first
        var left = pen.left     // Of the dash or the gap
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
    struct Cover {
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
        if !spend(paint.cost*Int64(cover.width)*Int64(cover.height)) {
            return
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
        case .at(_, let paint):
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
        if clips.count >= SVGRaster.MAX_CLIP_PLANES {
            clips = [:]     // A plane is as large as all that is drawn
        }
        let plane = newPlane(false)
        let paint = Paint(Color.black, 1.0)
        if let parts = clip.parts, !parts.isEmpty {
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
            if made {
                if !make(key, paths) {
                    return nil
                }
                continue
            }
            if drawn[key] != nil {
                continue
            }
            // Its work is counted before that of those it is made of, as what is left
            // decides the size of the pixels of a filter in them
            drawn[key] = newPlane(key.colored)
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
        guard let result = drawn[key], !spent else {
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
    func shift(_ to: SVGDrawnPlane, _ from: SVGDrawnPlane, _ dx: Double, _ dy: Double) {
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
    static func convert(_ plane: SVGDrawnPlane, _ linear: Bool) {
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
    func blur(_ channel: UnsafeMutablePointer<UInt16>, _ across: Double, _ down: Double) {
        if spent {
            return      // The channel is of no pixels
        }
        blur(channel, SVGRaster.boxes(across, width), height, width, width, 1)
        blur(channel, SVGRaster.boxes(down, height), width, 1, height, width)
    }

    // Blurs so many lines of pixels, that far apart, each of so many pixels, a stride
    // apart.
    @inline(never)
    private func blur(_ channel: UnsafeMutablePointer<UInt16>, _ boxes: [(Int, Int)], _ count: Int, _ step: Int,
            _ size: Int, _ stride: Int) {
        if boxes.isEmpty || !spend(Int64(boxes.count*(width*height + count*boxes[0].0))) {
            return
        }
        // What a box spreads past the ends comes back in the next one
        var before = 0
        var after = 0
        for box in boxes {
            before += box.1
            after += box.0
        }
        let all = before + size + after
        var lines = [UInt16](repeating: 0, count: 2*all)
        lines.withUnsafeMutableBufferPointer { lines in
            var line = lines.baseAddress!
            var next = line + all
            for i in 0..<count {
                let pixels = channel + i*step
                line.update(repeating: 0, count: all)
                var k = 0
                var drawn: UInt16 = 0
                while k < size {
                    let value = pixels[k*stride]
                    line[before + k] = value
                    drawn |= value
                    k += 1
                }
                if drawn == 0 {
                    continue    // Nothing is blurred to nothing
                }
                for box in boxes {
                    SVGRaster.boxBlur(next, line, all, box)
                    swap(&line, &next)
                }
                SVGRaster.setPixels(pixels, line + before, size, stride)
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
            _ count: Int, _ box: (Int, Int)) {
        let (before, after) = box
        let size = UInt32(before + after + 1)
        // The mean by a multiplication, which is exact: the sum is under 2^53, and a
        // quotient that is not whole is at least one part of the size from the next
        let part = 1.0 / Double(size)
        let half = Double(size/2)
        var sum: Int64 = 0
        var i = 0
        while i < min(after, count) {
            sum += Int64(from[i])
            i += 1
        }
        i = 0
        while i < count {
            if i + after < count {
                sum += Int64(from[i + after])
            }
            if i - before - 1 >= 0 {
                sum -= Int64(from[i - before - 1])
            }
            let mean = (Double(sum) + half)*part
            to[i] = UInt16(truncatingIfNeeded: Int32(mean + 1e-9))
            i += 1
        }
    }

    // Sets each pixel to the most of those so many pixels around it, or, to shrink
    // what is drawn, to the least.
    func spread(_ channel: UnsafeMutablePointer<UInt16>, _ across: Double, _ down: Double, _ shrink: Bool) {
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

    /// Returns the matrix of a picture of all the pixels, from the box in the user space
    /// that they are of, by its matrix.
    func placed(_ m: [Double], _ box: SVGBox) -> [Double] {
        return SVGState.multiply(m, [Double(width) / unit.x, 0.0, 0.0, Double(height) / unit.y, box.x0, box.y0])
    }

    // Returns the bytes compressed, as those of a PNG are.
    static func deflated(_ data: [UInt8]) -> [UInt8] {
        var deflated = [UInt8]()
        FlateEncode(&deflated, data)
        return deflated
    }
}   // End of SVGRaster.swift
