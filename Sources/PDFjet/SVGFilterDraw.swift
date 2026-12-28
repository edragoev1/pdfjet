/**
 * SVGFilterDraw.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// The filter of an element, and the user space of the element, its matrix to the
/// space of the image and its viewport.
final class SVGElementFilter {
    // The most pixels of what one filter blurs: a larger one has larger pixels.
    static let MAX_PIXELS: Int64 = 2000000
    // A pixel is an eighth of the blur, in points, but not less than the first nor
    // more than the second: a blur is smooth, and needs no more.
    static let MIN_PIXEL = 0.2
    static let MAX_PIXEL = 1.0
    // The farthest that a filter blurs, or that what it blurs is outside the image,
    // in points
    static let MAX_REACH = 2000.0

    let filter: SVGFilter
    var matrix: [Double]
    let viewport: [Double]
    let recolor: [SVGColorStep]     // What the filters it is in do to the colors it draws

    init(_ filter: SVGFilter, _ matrix: [Double], _ viewport: [Double], recolor: [SVGColorStep] = []) {
        self.filter = filter
        self.matrix = matrix
        self.viewport = viewport
        self.recolor = recolor
    }

    // Returns the filter with what it draws changed by the steps too.
    func recolored(_ steps: [SVGColorStep]) -> SVGElementFilter {
        return SVGElementFilter(filter, matrix, viewport, recolor: recolor + steps)
    }

    // Returns the paths of the group, those of a filter in the colors that the
    // filters it is in give them.
    @inline(never)
    static func recolored(_ path: SVGPath, _ image: SVGImage) -> [SVGPath] {
        let group = path.group!
        guard let filter = path.filter else {
            return group
        }
        return image.recoloring(filter.recolor)?.paths(group) ?? group
    }
}

/// What a layer of a filter draws: the element, or its shape in one color, moved,
/// or a picture of what is blurred.
struct SVGFilterPart {
    var graphic = false
    var recolor: SVGRecoloring?     // Of the element, or nil for its own colors
    var color: Int32 = Color.black
    var alpha = 1.0
    var dx = 0.0
    var dy = 0.0
    var cut: SVGPlane.Kind?     // Inside or outside the shape of the element, or nil
    var region: [PathOp]?       // The box of the filter, when it cuts the element, or nil
    var picture: SVGPicture?
    var blend = BlendMode.NORMAL    // How it is mixed with the parts under it

    // Returns the paths of the element in the colors of the part.
    func paths(_ group: [SVGPath]) -> [SVGPath] {
        return recolor?.paths(group) ?? group
    }

    // Returns true for the element as it is, or as it is in other colors.
    func isPlain() -> Bool {
        return graphic && dx == 0.0 && dy == 0.0 && alpha == 1.0 && cut == nil && region == nil
                && blend == .NORMAL
    }
}

/// What the pictures of filters that are one picture have the same of.
struct SVGFilterPictureKey: Hashable {
    let width: Int
    let height: Int
    let palette: [UInt8]
    let alpha: [UInt8]
}

/// A rectangle, from its left and top to its right and bottom.
struct SVGBox {
    var x0: Double
    var y0: Double
    var x1: Double
    var y1: Double

    init(_ x0: Double, _ y0: Double, _ x1: Double, _ y1: Double) {
        self.x0 = x0
        self.y0 = y0
        self.x1 = x1
        self.y1 = y1
    }

    // The box of nothing.
    static let none = SVGBox(Double.infinity, Double.infinity, -Double.infinity, -Double.infinity)

    var isEmpty: Bool {
        return !(x0 < x1 && y0 < y1)
    }

    // Returns the box around both.
    func with(_ other: SVGBox) -> SVGBox {
        return SVGBox(SVGState.goMin(x0, other.x0), SVGState.goMin(y0, other.y0),
                SVGState.goMax(x1, other.x1), SVGState.goMax(y1, other.y1))
    }

    // Returns what is in both.
    func within(_ other: SVGBox) -> SVGBox {
        return SVGBox(SVGState.goMax(x0, other.x0), SVGState.goMax(y0, other.y0),
                SVGState.goMin(x1, other.x1), SVGState.goMin(y1, other.y1))
    }

    // Returns the box that much wider on each side.
    func wider(_ x: Double, _ y: Double) -> SVGBox {
        return SVGBox(x0 - x, y0 - y, x1 + x, y1 + y)
    }

    func moved(_ x: Double, _ y: Double) -> SVGBox {
        return SVGBox(x0 + x, y0 + y, x1 + x, y1 + y)
    }

    // Returns the box around the box taken by the matrix.
    func around(_ m: [Double]) -> SVGBox {
        var result = SVGBox.none
        for x in [x0, x1] {
            for y in [y0, y1] {
                let px = m[0]*x + m[2]*y + m[4]
                let py = m[1]*x + m[3]*y + m[5]
                result = result.with(SVGBox(px, py, px, py))
            }
        }
        return result
    }

    // Returns the box as a path, taken by the matrix.
    func operations(_ m: [Double]) -> [PathOp] {
        var b = SVGImage.Builder()
        for (i, (x, y)) in [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].enumerated() {
            let px = m[0]*x + m[2]*y + m[4]
            let py = m[1]*x + m[3]*y + m[5]
            if i == 0 {
                b.moveTo(px, py)
            } else {
                b.lineTo(px, py)
            }
        }
        b.closePath()
        return b.operations
    }

    // Returns the part of the line from p to q that is in the box, as from where to
    // where of it, 0 to 1, or the first past the second for none.
    func along(_ p: SVGPoint, _ q: SVGPoint) -> (Double, Double) {
        var t0 = 0.0
        var t1 = 1.0
        for (p, q, low, high) in [(p.x, q.x, x0, x1), (p.y, q.y, y0, y1)] {
            let change = q - p
            if change == 0.0 {
                if p < low || p > high {
                    return (1.0, 0.0)
                }
                continue
            }
            let a = (low - p)/change
            let b = (high - p)/change
            t0 = SVGState.goMax(t0, SVGState.goMin(a, b))
            t1 = SVGState.goMin(t1, SVGState.goMax(a, b))
        }
        return (t0, t1)
    }
}

/// The boxes of the planes that a layer is made of, each found once however many
/// are made of it.
struct SVGExtents {
    private(set) var boxes = [SVGPlane: SVGBox]()
    private(set) var all = SVGBox.none          // Around all of them
    private(set) var least = Double.infinity    // The smallest blur, in points

    // Finds the boxes of the plane and of those it is made of, of an element whose
    // box is source, the filter's region, and the points in a unit across and down.
    init(_ plane: SVGPlane, _ source: SVGBox, _ region: SVGBox, _ across: Double, _ down: Double) {
        for plane in plane.parts() {
            var box = plane.a.flatMap { boxes[$0] } ?? SVGBox(0.0, 0.0, 0.0, 0.0)
            let other = plane.b.flatMap { boxes[$0] } ?? SVGBox(0.0, 0.0, 0.0, 0.0)
            switch plane.kind {
            case .source:
                box = source
            case .flood:
                box = region
            case .offset:
                box = box.moved(plane.x, plane.y)
            case .blur:
                box = box.wider(3.0*plane.x, 3.0*plane.y)
                for deviation in [plane.x*across, plane.y*down] where deviation > 0.0 {
                    least = SVGState.goMin(least, deviation)
                }
            case .spread:
                if plane.k[0] == 0.0 {
                    box = box.wider(plane.x, plane.y)
                }
            case .scale:
                if plane.k[1] > 0.0 {
                    box = region
                }
            case .inside:
                box = box.within(other)
            case .outside:
                break
            case .arithmetic:
                box = box.with(other)
                if plane.k[3] > 0.0 {
                    box = region
                }
            }
            if !box.isEmpty {
                all = all.with(box)
            }
            boxes[plane] = box
        }
    }
}

/// What is left to draw of an element with a filter, and the forms of the element,
/// in its own colors and in others, that are drawn for it.
final class SVGFilterDrawing {
    let path: SVGPath
    let box: [Float]?       // Of the forms, or nil when the element is drawn with none
    private let parts: [SVGFilterPart]
    private var next = 0
    private var own = false     // The form in the colors of the element is drawn first
    private var forms = [ObjectIdentifier?: PageForm]()     // By their recoloring, nil for none
    private var open: ObjectIdentifier?     // The recoloring of the form being drawn

    init(_ path: SVGPath, _ parts: [SVGFilterPart], _ box: [Float]?) {
        self.path = path
        self.parts = parts
        self.box = box
        if box != nil {
            // The element is drawn in its own colors, or its shape is
            own = parts.contains { $0.cut != nil || $0.picture == nil && (!$0.graphic || $0.recolor == nil) }
        }
    }

    var isDone: Bool {
        return next == parts.count
    }

    // Returns the paths of a form that is drawn before the next part, or nil for
    // none.
    @inline(never)
    func nextForm() -> [SVGPath]? {
        if own {
            own = false
            open = nil
            return path.group!
        }
        let part = parts[next]
        guard box != nil, part.graphic, let recolor = part.recolor, form(part) == nil else {
            return nil
        }
        open = ObjectIdentifier(recolor)
        return recolor.paths(path.group!)
    }

    @inline(never)
    func endForm(_ page: Page) {
        forms[open] = page.endForm(box!, SVGBlend.groupSpace(path.isolated))
    }

    // Returns the paths of the next part, and goes on to the one after it, when it
    // is the element drawn with no form, or else nil.
    @inline(never)
    func nextAlone() -> [SVGPath]? {
        if box != nil || !parts[next].isPlain() {
            return nil
        }
        return takePart().paths(path.group!)
    }

    func takePart() -> SVGFilterPart {
        next += 1
        return parts[next - 1]
    }

    // Returns the form of the element in the colors of the part, or in its own for
    // nil and for a part in one color.
    func form(_ part: SVGFilterPart?) -> PageForm? {
        guard let part = part, part.graphic, let recolor = part.recolor else {
            return forms[nil]
        }
        return forms[ObjectIdentifier(recolor)]
    }
}

extension SVGImage {
    static let TOO_MANY_FILTERS = "The shadows and the blurs of the SVG are too many to draw."

    // Makes what an element drew, the paths since before, a group that its filter
    // draws.
    @inline(never)
    func addFilter(_ state: SVGState, _ before: Int) throws {
        guard let filter = try filterOf(state) else {
            return
        }
        let group = Array(paths[before...])
        clipShapes += group
        let path = SVGPath()
        path.group = group
        path.choices = state.choices
        path.clips = state.clips
        path.isolated = blended
        path.filter = SVGElementFilter(filter, state.matrix, state.viewport)
        try countOperations(filter.steps.count + SVGImage.clipOperations(state.clips))
        paths.removeSubrange(before...)
        paths.append(path)
    }

    // Returns the box of the paths taken by the matrix, with their strokes or
    // without.
    private static func extent(_ paths: [SVGPath], _ m: [Double], _ strokes: Bool) -> SVGBox {
        var box = SVGBox.none
        for path in paths {
            if let group = path.group {
                box = box.with(extent(group, m, strokes))
            } else {
                box = box.with(extent(path, m, strokes))
            }
        }
        return box
    }

    // The same of a path that is no group.
    @inline(never)
    private static func extent(_ path: SVGPath, _ m: [Double], _ strokes: Bool) -> SVGBox {
        var width = 0.0
        if path.stroke != Color.transparent {
            width = Double(path.strokeWidth) / 2.0
            if path.lineJoin == JoinStyle.MITER {
                width *= SVGState.goMax(1.0, Double(path.miterLimit))
            }
        }
        var moved = [PathOp]()
        if let text = path.text {
            width = 0.0
            for run in text.runs where !SVGText.text(run).isEmpty && run.fontSize > 0.0 {
                for (x, y) in run.corners(run.font!.getAscent(run.fontSize), run.font!.getDescent(run.fontSize)) {
                    moved.append(PathOp("L", x, y))
                }
                if run.stroke != Color.transparent {
                    width = SVGState.goMax(width, Double(run.strokeWidth)*4.0/2.0)
                }
            }
            transform(text.matrix, moved)
            width *= SVGCurve.distance(text.matrix[0], text.matrix[1])
        } else {
            moved.reserveCapacity(path.operations.count)
            for op in path.operations {
                let copy = PathOp(op.cmd)
                copy.setCubicPoints(op.x1, op.y1, op.x2, op.y2, op.x, op.y)
                moved.append(copy)
            }
        }
        transform(m, moved)
        guard let (x0, y0, x1, y1) = SVGGradient.bounds(moved) else {
            return SVGBox.none
        }
        let box = SVGBox(x0, y0, x1, y1)
        if strokes && width > 0.0 {
            return box.wider(width*SVGCurve.distance(m[0], m[2]), width*SVGCurve.distance(m[1], m[3]))
        }
        return box
    }

    // Returns true when nothing of what the paths draw is see-through.
    private static func areOpaque(_ paths: [SVGPath]) -> Bool {
        for path in paths {
            if let group = path.group {
                if path.filter != nil || path.mask != nil || path.opacity < 1.0 || !areOpaque(group) {
                    return false
                }
            } else if let text = path.text {
                if !text.runs.allSatisfy(isOpaque) {
                    return false
                }
            } else if let picture = path.picture {
                let data = picture.data.image
                if path.fillAlpha < 1.0 || !data.alpha.isEmpty || data.colorKeyMask != nil {
                    return false
                }
            } else {
                if path.fill != Color.transparent && (path.fillAlpha < 1.0 || path.pattern != nil
                        || path.gradient != nil && path.gradient!.mask != "") {
                    return false
                }
                if path.stroke != Color.transparent && (path.strokeAlpha < 1.0 || path.strokePattern != nil
                        || path.strokeGradient != nil && path.strokeGradient!.mask != "") {
                    return false
                }
            }
        }
        return true
    }

    private static func isOpaque(_ run: SVGText.Run) -> Bool {
        if run.fill != Color.transparent && (run.fillAlpha < 1.0 || run.fillPattern != nil)
                || run.stroke != Color.transparent && (run.strokeAlpha < 1.0 || run.strokePattern != nil) {
            return false
        }
        return [run.fillGradient, run.strokeGradient].allSatisfy {
            $0?.stops.allSatisfy { !($0.opacity < 1.0) } ?? true
        }
    }

    // Returns true when all that the paths draw is in one color, which found is
    // then: it is the color so far, or Color.transparent.
    private static func areOfOneColor(_ paths: [SVGPath], _ found: inout Int32) -> Bool {
        func same(_ color: Int32, _ only: Bool) -> Bool {
            if color == Color.transparent {
                return true
            }
            if !only || found != Color.transparent && found != color {
                return false
            }
            found = color
            return true
        }
        for path in paths {
            if let filter = path.filter, !filter.recolor.isEmpty {
                return false
            }
            if let group = path.group {
                if !areOfOneColor(group, &found) {
                    return false
                }
            } else if let text = path.text {
                for run in text.runs {
                    if !same(run.fill, run.fillGradient == nil && run.fillPattern == nil)
                            || !same(run.stroke, run.strokeGradient == nil && run.strokePattern == nil) {
                        return false
                    }
                }
            } else if path.picture != nil || !same(path.fill, path.gradient == nil && path.pattern == nil)
                    || !same(path.stroke, path.strokeGradient == nil && path.strokePattern == nil) {
                return false
            }
        }
        return true
    }

    // Returns the box of the filter, in the user space of the element, whose
    // bounding box it is given, or nil for a filter that is not drawn.
    private func filterRegion(_ element: SVGElementFilter, _ inverse: [Double], _ bounds: SVGBox) -> SVGBox? {
        let filter = element.filter
        let far = SVGElementFilter.MAX_REACH
        var visible = SVGBox(-far, -far, 14400.0, 14400.0)
        if !inTile && w > 0.0 && h > 0.0 {
            visible = SVGBox(0.0, 0.0, Double(w), Double(h)).wider(far, far)
        }
        let region = visible.around(inverse)
        if filter.unbounded {
            return region
        }
        let x: Double
        let y: Double
        let w: Double
        let h: Double
        if filter.userSpace {
            let view = element.viewport
            x = SVGImage.viewportLength(filter.x, view[0], -0.1*view[0])
            y = SVGImage.viewportLength(filter.y, view[1], -0.1*view[1])
            w = SVGImage.viewportLength(filter.width, view[0], 1.2*view[0])
            h = SVGImage.viewportLength(filter.height, view[1], 1.2*view[1])
        } else {
            let width = bounds.x1 - bounds.x0
            let height = bounds.y1 - bounds.y0
            if !(width > 0.0 && height > 0.0) {
                return nil
            }
            x = bounds.x0 + width*SVGGradient.fraction(filter.x, -0.1)
            y = bounds.y0 + height*SVGGradient.fraction(filter.y, -0.1)
            w = width*SVGGradient.fraction(filter.width, 1.2)
            h = height*SVGGradient.fraction(filter.height, 1.2)
        }
        if !(w > 0.0 && h > 0.0) {
            return nil
        }
        return region.within(SVGBox(x, y, x + w, y + h))
    }

    // Returns what the filter of the path draws, or nil to draw the element as it
    // is.
    @inline(never)
    private func filterParts(_ path: SVGPath) -> [SVGFilterPart]? {
        let element = path.filter!
        let group = path.group!
        let m = element.matrix
        guard let inverse = SVGRaster.finiteInverse(m) else {
            return nil
        }
        let bounds = SVGImage.extent(group, inverse, false)
        if bounds.x0 > bounds.x1 {
            return []   // Nothing is drawn
        }
        let source = SVGImage.extent(group, inverse, true)
        guard let region = filterRegion(element, inverse, bounds),
              let layers = element.filter.layers(bounds.x1 - bounds.x0, bounds.y1 - bounds.y0) else {
            return nil
        }
        let across = SVGCurve.distance(m[0], m[1])      // Points in a unit
        let down = SVGCurve.distance(m[2], m[3])
        let opaque = SVGImage.areOpaque(group)
        var covered = false     // By the element itself, drawn after the layer
        var parts = [SVGFilterPart]()
        for layer in layers.reversed() {
            var part = SVGFilterPart()
            part.graphic = layer.graphic
            if layer.graphic {
                part.recolor = recoloring(layer.recolor + element.recolor)
            } else {
                part.color = SVGColorStep.recolored(element.recolor, layer.color)
            }
            part.blend = layer.blend
            var plane = layer.plane
            if plane.kind == .inside || plane.kind == .outside, let shape = plane.b!.sharp(opaque),
                    shape.dx == 0.0 && shape.dy == 0.0 && shape.alpha == 1.0 {
                part.cut = plane.kind
                plane = plane.a!
                if part.cut == .outside && covered && opaque {
                    part.cut = nil
                }
            }
            guard let shape = plane.sharp(opaque) else {
                if blurLayer(path, layer, plane, source, region, &part) {
                    parts.append(part)
                } else if filterWork > SVGRaster.MAX_WORK {
                    return []
                }
                continue
            }
            if shape.alpha == 0.0 {
                continue
            }
            part.alpha = shape.alpha
            part.dx = m[0]*shape.dx + m[2]*shape.dy
            part.dy = m[1]*shape.dx + m[3]*shape.dy
            let moved = source.moved(shape.dx, shape.dy)
            let inside = region.wider(0.01/across, 0.01/down)
            if moved.x0 < inside.x0 || moved.y0 < inside.y0 || moved.x1 > inside.x1 || moved.y1 > inside.y1 {
                part.region = region.operations(m)
            }
            covered = covered || part.graphic && shape.dx == 0.0 && shape.dy == 0.0 && shape.alpha == 1.0
                    && part.cut == nil && part.blend == .NORMAL
            parts.append(part)
        }
        parts.reverse()
        if !parts.isEmpty {
            parts[0].blend = .NORMAL    // There is nothing under it
        }
        return parts
    }

    // Draws a layer that needs a picture, as the part. It returns false for one that
    // draws nothing, and for an image with more to draw than SVGRaster.MAX_WORK.
    @inline(never)
    private func blurLayer(_ path: SVGPath, _ layer: SVGLayer, _ plane: SVGPlane, _ source: SVGBox,
            _ region: SVGBox, _ part: inout SVGFilterPart) -> Bool {
        let m = path.filter!.matrix
        let across = SVGCurve.distance(m[0], m[1])
        let down = SVGCurve.distance(m[2], m[3])
        let extents = SVGExtents(plane, source, region, across, down)
        let box = extents.all.within(region)
        if extents.boxes[plane]!.within(region).isEmpty || box.isEmpty {
            return false
        }
        var pixel = extents.least / 8.0
        if pixel == Double.infinity {
            pixel = 0.25    // It is not blurred, but grown or put together
        }
        pixel = SVGState.goMax(SVGElementFilter.MIN_PIXEL, SVGState.goMin(SVGElementFilter.MAX_PIXEL, pixel))
        let w = (box.x1 - box.x0)*across
        let h = (box.y1 - box.y0)*down
        var colored = layer.graphic
        let paths = part.paths(path.group!)
        if colored {
            var one = Color.transparent
            if SVGImage.areOfOneColor(paths, &one) {
                part.color = one
                colored = false
            }
        }
        // Coarser once there is much of it, so that an image of many is drawn still
        let cost = Int64(64*extents.boxes.count*(colored ? 4 : 1))
        let left = SVGRaster.MAX_WORK/10*9 - filterWork
        let most = Double(max(1024, min(SVGElementFilter.MAX_PIXELS, left/cost)))
        pixel = SVGState.goMax(pixel, (w*h/most).squareRoot())
        pixel = SVGState.goMax(pixel, SVGState.goMax(w, h)/most)
        if !(w > 0.0 && h > 0.0) || !pixel.isFinite {
            return false
        }
        guard let inverse = SVGRaster.finiteInverse(m) else {
            return false
        }
        let unit = (x: across / pixel, y: down / pixel)
        let width = SVGRaster.whole((w / pixel).rounded(.up))
        let height = SVGRaster.whole((h / pixel).rounded(.up))
        let toPixels = SVGState.multiply([unit.x, 0.0, 0.0, unit.y, -box.x0*unit.x, -box.y0*unit.y], inverse)
        let raster = SVGRaster(self, width, height, toPixels, scale: 1.0 / pixel, unit: unit,
                outerClips: path.clips?.count ?? 0, glyphs: SVGRaster.Glyphs())
        guard let drawn = raster.drawnPlane(plane, paths, colored) else {
            return false
        }
        if raster.unread {
            // A picture blurred in its own colors is drawn as it is
            part.graphic = true
            part.region = region.operations(m)
            return true
        }
        guard let image = raster.picture(drawn, part.color) else {
            return false
        }
        // One for all that are the same, as those of the pins of a map
        var data = SVGPictureData(image)
        if let palette = image.palette {
            let key = SVGFilterPictureKey(width: width, height: height, palette: palette, alpha: image.alpha)
            data = filterPictures[key] ?? data
            filterPictures[key] = data
        }
        part.graphic = false
        part.picture = SVGPicture(data, SVGState.multiply(m, [
                Double(width) / unit.x, 0.0, 0.0, Double(height) / unit.y, box.x0, box.y0]))
        return true
    }

    // Returns what the filter of the path draws, found once however many pages have
    // the image, or nil once there is too much of it.
    private func partsOf(_ path: SVGPath, _ page: Page) -> [SVGFilterPart]? {
        if filterWork > SVGRaster.MAX_WORK {
            return nil      // It failed: what is left is not worked through
        }
        if let parts = filtered?[path] {
            return parts
        }
        var parts = filterParts(path)
        if filterWork <= SVGRaster.MAX_WORK {
            parts = parts ?? [SVGFilterPart(graphic: true, recolor: recoloring(path.filter!.recolor))]
            for part in parts! where part.graphic {
                _ = part.paths(path.group!)     // Counted, and made once for all pages
            }
        }
        if filterWork > SVGRaster.MAX_WORK {
            page.pdf.fail(SVGImage.TOO_MANY_FILTERS)
            return nil
        }
        filtered?[path] = parts
        return parts
    }

    // Returns how the filter of the path is drawn, or nil for nothing. PDF/A-1 has
    // no transparency, so there only the element is drawn.
    @inline(never)
    private func filterDrawing(_ path: SVGPath, _ page: Page) -> SVGFilterDrawing? {
        guard let parts = partsOf(path, page) else {
            return nil
        }
        if page.pdf.isPDFA1() {
            return parts.first { $0.graphic && $0.dx == 0.0 && $0.dy == 0.0 }.map {
                SVGFilterDrawing(path, [SVGFilterPart(graphic: true, recolor: $0.recolor)], nil)
            }
        }
        if !SVGImage.needForm(parts, path.isolated) {
            return SVGFilterDrawing(path, parts, nil)
        }
        guard let box = filterBox(parts, page) else {   // A shadow too far away to be written
            return parts.first { $0.isPlain() }.map { SVGFilterDrawing(path, [$0], nil) }
        }
        return SVGFilterDrawing(path, parts, box)
    }

    // Draws an element with a filter: its layers, from the bottom. The element is
    // drawn once, in a form for all parts, as each filter in it would double what is
    // drawn otherwise, and once in each of its new colors. That is done here and not
    // in a function of its own, for the stack that filters in filters need.
    func drawFilter(_ path: SVGPath, _ page: Page) {
        guard let drawing = filterDrawing(path, page) else {
            return
        }
        while !drawing.isDone {
            if let paths = drawing.nextForm() {
                page.beginForm()
                drawPaths(paths, page)
                drawing.endForm(page)
            } else if let paths = drawing.nextAlone() {
                drawPaths(paths, page)
            } else {
                drawNext(drawing, page)
            }
        }
    }

    // Returns true when the element is drawn as more than itself, once, or when what
    // is blended in it is mixed with what is in it alone.
    private static func needForm(_ parts: [SVGFilterPart], _ isolated: Bool) -> Bool {
        var uses = 0
        var plain = false
        for part in parts {
            uses += (part.picture == nil) ? 1 : 0
            uses += (part.cut != nil) ? 1 : 0
            plain = plain || part.isPlain()
        }
        return uses > 1 || uses == 1 && (!plain || isolated)
    }

    // Returns the box of the form of the element: that of the image, as far as what
    // is moved into it is outside it, or nil for one a PDF cannot hold.
    private func filterBox(_ parts: [SVGFilterPart], _ page: Page) -> [Float]? {
        guard var box = formBox(page) else {
            return nil
        }
        var dx = 0.0
        var dy = 0.0
        for part in parts {
            dx = SVGState.goMax(dx, abs(part.dx))
            dy = SVGState.goMax(dy, abs(part.dy))
        }
        box[0] -= Float(dx.rounded(.up))
        box[1] -= Float(dy.rounded(.up))
        box[2] += Float(dx.rounded(.up))
        box[3] += Float(dy.rounded(.up))
        return box.allSatisfy { FastFloat.isWritable($0) } ? box : nil
    }

    // Draws the next part, whose form is made.
    @inline(never)
    private func drawNext(_ drawing: SVGFilterDrawing, _ page: Page) {
        let part = drawing.takePart()
        let form = drawing.form(part)
        if part.isPlain() {
            page.drawForm(form!)
        } else {
            drawFilterPart(drawing.path, part, form, drawing.form(nil), drawing.box ?? [], page)
        }
    }

    // Draws a part of a filter that is not the element as it is. The group is the
    // form of the element, in the colors of the part, the shape the form that cuts
    // it, and the box that of the forms.
    @inline(never)
    private func drawFilterPart(_ path: SVGPath, _ part: SVGFilterPart, _ group: PageForm?, _ shape: PageForm?,
            _ box: [Float], _ page: Page) {
        if !clipsAreWritable(path.clips, page) || !areWritable(part.region ?? [], page) {
            return
        }
        if page.beginBlend(part.blend) {
            var normal = part
            normal.blend = .NORMAL
            drawFilterPart(path, normal, group, shape, box, page)
            page.restoreGraphicsState()
            return
        }
        if let cut = part.cut {
            var uncut = part
            uncut.cut = nil
            page.beginForm()
            drawFilterPart(path, uncut, group, shape, box, page)
            let form = page.endForm(box, "/DeviceRGB")
            var shape = shape!
            if cut == .outside {    // White, but for the shape in black, whose luminosity it is
                page.beginForm()
                page.setBrushColor(Color.white)
                page.fillBox(box)
                page.setFormMask(shape, true)
                page.setBrushColor(Color.black)
                page.fillBox(box)
                shape = page.endForm(box, "/DeviceRGB")
            }
            page.saveGraphicsState()
            page.setFormMask(shape, cut == .inside)
            page.drawForm(form)
            page.restoreGraphicsState()
            return
        }
        if let picture = part.picture {
            let drawn = SVGPath()
            drawn.operations = SVGBox(0.0, 0.0, 1.0, 1.0).operations(picture.matrix)
            drawn.clips = path.clips
            drawn.picture = picture
            drawPicture(drawn, page)
            return
        }
        let matrix = [1.0, 0.0, 0.0, 1.0, Float(part.dx), Float(-part.dy)]
        if !matrix.allSatisfy({ FastFloat.isWritable($0) }) {
            return
        }
        page.saveGraphicsState()
        clip(path.clips, page)
        if let region = part.region {
            appendOperations(region, page, true)
            page.clipPath()
        }
        if part.dx != 0.0 || part.dy != 0.0 {
            var cm = [UInt8]()
            Page.appendMatrix(matrix, &cm)
            page.append(cm)
            page.append(" cm\n")
        }
        if part.alpha < 1.0 {
            let gs = GraphicsState()
            gs.setAlphaNonStroking(Float(part.alpha))
            gs.setAlphaStroking(Float(part.alpha))
            page.setGraphicsState(gs)
        }
        if part.graphic {
            page.drawForm(group!)
        } else {
            page.setFormMask(group!, true)
            page.setBrushColor(part.color)
            page.fillBox(box)
        }
        page.restoreGraphicsState()
    }
}

extension Page {
    // Fills the box, in the coordinates of the page.
    final func fillBox(_ box: [Float]) {
        var numbers = [UInt8]()
        Page.appendNumbers([box[0], box[1], box[2] - box[0], box[3] - box[1]], &numbers)
        append(numbers)
        append(" re\nf\n")
    }
}   // End of SVGFilterDraw.swift
