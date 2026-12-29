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

    // A pixel of a filter that is drawn as pixels, in points
    static let PIXEL = 0.25
    // The most pixels of channels that are kept at a time
    static let MAX_LIVE_PIXELS: Int64 = 64000000
    // The work of a part of a filter that is drawn, for the forms and the masks that
    // are written for it
    static let PART_COST: Int64 = 8000

    var width = 0.0     // Of its bounding box, once it is drawn
    var height = 0.0
    let filter: SVGFilter
    var matrix: [Double]
    let viewport: [Double]
    var unpainted = [SVGPath]()     // What it does not paint, but is in its bounding box
    let recolor: [SVGColorStep]     // What the filters it is in do to the colors it draws

    init(_ filter: SVGFilter, _ matrix: [Double], _ viewport: [Double], recolor: [SVGColorStep] = []) {
        self.filter = filter
        self.matrix = matrix
        self.viewport = viewport
        self.recolor = recolor
    }

    // Returns the filter with what it draws changed by the steps too.
    func recolored(_ steps: [SVGColorStep]) -> SVGElementFilter {
        let copy = SVGElementFilter(filter, matrix, viewport, recolor: recolor + steps)
        copy.width = width
        copy.height = height
        copy.unpainted = unpainted
        return copy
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
    var flat: SVGRecoloring?    // To the color, for PDF/A-1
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

    // The box of the bounds of a shape, of nothing for nil.
    init(_ bounds: (Double, Double, Double, Double)?) {
        self = SVGBox.none
        if let (x0, y0, x1, y1) = bounds {
            self = SVGBox(x0, y0, x1, y1)
        }
    }

    // The box of nothing.
    static let none = SVGBox(Double.infinity, Double.infinity, -Double.infinity, -Double.infinity)

    static let endless = SVGBox(-Double.infinity, -Double.infinity, Double.infinity, Double.infinity)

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

    // Returns true when the other is in the box.
    func contains(_ other: SVGBox) -> Bool {
        return other.isEmpty || other.x0 >= x0 && other.y0 >= y0 && other.x1 <= x1 && other.y1 <= y1
    }

    // Returns the box as a path, taken by the matrix.
    func operations(_ m: [Double]) -> [PathOp] {
        var b = SVGBuilder()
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
        let parts = plane.parts()
        boxes.reserveCapacity(parts.count)
        for plane in parts {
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
    private let opaque: Bool    // In PDF/A-1, each part a copy of the element
    private var next = 0
    private var own = false     // The form in the colors of the element is drawn first
    private var forms = [ObjectIdentifier?: PageForm]()     // By their recoloring, nil for none
    private var open: ObjectIdentifier?     // The recoloring of the form being drawn
    // What is put back once the paths are drawn
    private var finish: ((Page) -> Void)?

    init(_ path: SVGPath, _ parts: [SVGFilterPart], _ box: [Float]?, opaque: Bool = false) {
        self.path = path
        self.parts = parts
        self.box = box
        self.opaque = opaque
        if box != nil {
            // The element is drawn in its own colors, or its shape is
            own = parts.contains { $0.cut != nil || $0.picture == nil && (!$0.graphic || $0.recolor == nil) }
        }
    }

    var isDone: Bool {
        return next == parts.count
    }

    // Starts what is drawn next, and returns its paths, after which end is called, or
    // nil when it is not the element that is.
    @inline(never)
    func start(_ image: SVGImage, _ page: Page) -> [SVGPath]? {
        if own {
            own = false
            open = nil
            startForm(image, page)
            return path.group!
        }
        let part = parts[next]
        if opaque {
            next += 1
            if !part.isPlain() {
                startMoved(part, image, page)
            }
            return (part.graphic ? part.recolor : part.flat)?.paths(path.group!) ?? path.group!
        }
        if box == nil {
            return part.isPlain() ? takePart().paths(path.group!) : nil
        }
        guard part.graphic, let recolor = part.recolor, form(part) == nil else {
            return nil
        }
        open = ObjectIdentifier(recolor)
        startForm(image, page)
        return recolor.paths(path.group!)
    }

    // Starts the form of the element, without its clip paths, which stay where they are
    // when it is moved, and with what is moved into the image from outside it.
    private func startForm(_ image: SVGImage, _ page: Page) {
        let clips = image.outerClips
        let reach = image.reach
        let (dx, dy) = SVGFilterDrawing.reach(parts)
        image.outerClips = path.clips?.count ?? 0
        image.reach[0] += dx
        image.reach[1] += dy
        page.beginForm()
        finish = { [unowned self, unowned image] page in
            self.forms[self.open] = page.endForm(self.box!, SVGBlend.groupSpace(self.path.isolated))
            image.outerClips = clips
            image.reach = reach
        }
    }

    // Starts a copy of the element, moved.
    private func startMoved(_ part: SVGFilterPart, _ image: SVGImage, _ page: Page) {
        page.saveGraphicsState()
        image.clip(path.clips, page)
        var cm = [UInt8]()
        Page.appendMatrix([1.0, 0.0, 0.0, 1.0, Float(part.dx), Float(-part.dy)], &cm)
        page.append(cm)
        page.append(" cm\n")
        let outer = image.outerClips
        image.outerClips = path.clips?.count ?? 0
        finish = { [unowned image] page in
            image.outerClips = outer
            page.restoreGraphicsState()
        }
    }

    @inline(never)
    func end(_ page: Page) {
        finish?(page)
        finish = nil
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

    // Returns how far the parts move the element, in whole points.
    static func reach(_ parts: [SVGFilterPart]) -> (Float, Float) {
        var dx = 0.0
        var dy = 0.0
        for part in parts {
            dx = SVGState.goMax(dx, abs(part.dx))
            dy = SVGState.goMax(dy, abs(part.dy))
        }
        return (Float(dx.rounded(.up)), Float(dy.rounded(.up)))
    }
}

extension SVGReader {
    // Returns true when the element is a group of nothing whose filter draws in a
    // region that is not its own.
    @inline(never)
    func fillsRegion(_ node: PDFjetXMLNode, _ state: SVGState) -> Bool {
        if node.getLocalName() != "g" || !node.getChildren().isEmpty {
            return false
        }
        guard let filter = try? filterOf(state) else {
            return false
        }
        return filter.userSpace
    }

    // Makes what an element drew, the paths since before, a group that its filter
    // draws.
    @inline(never)
    func addFilter(_ state: SVGState, _ before: Int, _ unpainted: [SVGPath]) throws {
        guard let filter = try filterOf(state) else {
            return
        }
        let group = Array(image.paths[before...])
        image.clipShapes += group
        let path = SVGPath()
        path.group = group
        path.choices = state.choices
        path.clips = state.clips
        path.isolated = blended
        path.filter = SVGElementFilter(filter, state.matrix, state.viewport)
        path.filter!.unpainted = unpainted
        try countOperations(filter.steps.count + SVGReader.clipOperations(state.clips))
        image.paths.removeSubrange(before...)
        image.paths.append(path)
    }
}

extension SVGImage {
    static let TOO_MANY_FILTERS = "The shadows and the blurs of the SVG are too many to draw."

    // Returns the box of the paths taken by the matrix, with their strokes or
    // without.
    func extent<Paths: Sequence>(_ paths: Paths, _ m: [Double], _ strokes: Bool) -> SVGBox
            where Paths.Element == SVGPath {
        var box = SVGBox.none
        for path in paths where strokes || !path.outside {
            if let group = path.group {
                if strokes && path.filter != nil {
                    box = box.with(filteredExtent(path, m))
                } else {
                    box = box.with(extent(group, m, strokes))
                }
            } else {
                filterWork += Int64(1 + path.operations.count)
                box = box.with(SVGImage.extent(path, m, strokes))
            }
        }
        return box
    }

    // Returns the box, taken by the matrix, of what the filter of the path draws.
    @inline(never)
    private func filteredExtent(_ path: SVGPath, _ m: [Double]) -> SVGBox {
        let element = path.filter!
        let region: SVGBox
        if let known = filterExtents[ObjectIdentifier(element)] {
            region = known
        } else {        // Once, as filters can be in filters
            region = drawnRegion(path)
            filterExtents[ObjectIdentifier(element)] = region
        }
        if region.isEmpty {
            return SVGBox.none
        }
        return region.around(SVGState.multiply(m, element.matrix))
    }

    // Returns the box of what the filter of the path draws, in the user space of the
    // element.
    @inline(never)
    private func drawnRegion(_ path: SVGPath) -> SVGBox {
        let element = path.filter!
        let filter = element.filter
        guard let inverse = SVGRaster.finiteInverse(element.matrix), !filter.steps.isEmpty,
                let bounds = boundsOf(path, inverse) else {
            return SVGBox.none
        }
        let (region, ok) = filter.regionOf(element, bounds)
        if !ok {
            return SVGBox.none
        }
        return filter.unbounded ? filter.listBox(element, bounds, extent(path.group!, inverse, true)) : region
    }

    // Returns the bounding box of the element that the path is, which has a filter, by
    // the inverse of its matrix, or nil for one of nothing whose filter draws nothing.
    @inline(never)
    func boundsOf(_ path: SVGPath, _ inverse: [Double]) -> SVGBox? {
        let element = path.filter!
        let bounds = extent(path.group!, inverse, false).with(extent(element.unpainted, inverse, false))
        if bounds.x0 > bounds.x1 {
            return element.filter.userSpace ? SVGBox(0.0, 0.0, 0.0, 0.0) : nil
        }
        return bounds
    }

    // The box of a path that is no group.
    @inline(never)
    private static func extent(_ path: SVGPath, _ m: [Double], _ strokes: Bool) -> SVGBox {
        var width = 0.0
        if path.stroke != Color.transparent {
            width = Double(path.strokeWidth) / 2.0
            if path.lineJoin == JoinStyle.MITER {
                width *= SVGState.goMax(1.0, Double(path.miterLimit))
            }
        }
        var box = SVGBox.none
        if let text = path.text {
            width = 0.0
            var corners = [PathOp]()
            for run in text.runs {
                guard let font = run.font, !run.drawn().isEmpty, run.fontSize > 0.0 else {
                    continue
                }
                for (x, y) in run.corners(font.getAscent(run.fontSize), font.getDescent(run.fontSize)) {
                    corners.append(PathOp("L", x, y))
                }
                if run.stroke != Color.transparent {
                    width = SVGState.goMax(width, Double(run.strokeWidth)*4.0/2.0)
                }
            }
            SVGReader.transform(text.matrix, corners)
            box = SVGBox(SVGGradient.bounds(corners, m))
            width *= SVGCurve.distance(text.matrix[0], text.matrix[1])
        } else {
            box = SVGBox(SVGGradient.bounds(path.operations, m))
        }
        if box.x0 > box.x1 {
            return SVGBox.none
        }
        if strokes && width > 0.0 {
            return box.wider(width*SVGCurve.distance(m[0], m[2]), width*SVGCurve.distance(m[1], m[3]))
        }
        return box
    }

    // Returns true when there is a text in the paths.
    private static func haveText(_ paths: [SVGPath]) -> Bool {
        return paths.contains { $0.text != nil || haveText($0.group ?? []) }
    }

    // Returns how many groups are in one another in the paths, each of which has pixels
    // of its own as it is drawn.
    static func nesting(_ paths: [SVGPath]) -> Int {
        var deepest = 0
        for path in paths {
            if let group = path.group {
                deepest = max(deepest, 1 + max(nesting(group), nesting(path.mask ?? [])))
            }
        }
        return deepest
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
            if path.filter != nil {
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

    // Returns the box that is as far out of the image as what is drawn can be, in the
    // user space of the inverse matrix, or as far out as the image is large, or nil for
    // an image of no size of its own.
    private func imageBox(_ inverse: [Double], _ far: Double?) -> SVGBox? {
        if inTile || !(w > 0.0 && h > 0.0) {
            return nil
        }
        let shown = SVGBox(0.0, 0.0, Double(w), Double(h))
        return shown.wider(far ?? shown.x1, far ?? shown.y1).around(inverse)
    }

    // Returns what the filter of the path draws, or nil to draw the element as it
    // is.
    @inline(never)
    private func filterParts(_ path: SVGPath) -> [SVGFilterPart]? {
        let element = path.filter!
        let filter = element.filter
        let group = path.group!
        guard let inverse = SVGRaster.finiteInverse(element.matrix) else {
            return nil
        }
        // A filter of nothing draws nothing
        guard !filter.steps.isEmpty, let bounds = boundsOf(path, inverse) else {
            return []
        }
        element.width = bounds.x1 - bounds.x0
        element.height = bounds.y1 - bounds.y0
        let source = extent(group, inverse, true)
        let far = SVGElementFilter.MAX_REACH
        let visible = imageBox(inverse, far) ?? SVGBox(-far, -far, 14400.0, 14400.0).around(inverse)
        let (whole, ok) = filter.regionOf(element, bounds)
        if !ok {
            return []       // One of no size draws nothing
        }
        let region = whole.within(visible)
        let opaque = SVGImage.areOpaque(group)
        let layers = filter.layers(element.width, element.height, opaque)
        // A text stays one, though its shadow is then mixed with it in sRGB
        if (!layers.exact || layers.mixes && !SVGImage.haveText(group)) && !noPixels,
                let part = pixelLayer(path, source, bounds, region, whole, inverse) {
            return part
        }
        if !layers.ok {
            return nil
        }
        var covered = false     // By the element itself, drawn after the layer
        var parts = [SVGFilterPart]()
        for layer in layers.drawn.reversed() {
            if let part = filterPart(path, layer, source, region, opaque, &covered) {
                parts.append(part)
            } else if filterWork > SVGRaster.MAX_WORK {
                return []
            }
        }
        parts.reverse()
        if !parts.isEmpty {
            parts[0].blend = .NORMAL    // There is nothing under it
        }
        return parts
    }

    // Returns what a layer draws, or nil for nothing, or for too much. covered is
    // whether the element itself is drawn after it.
    @inline(never)
    private func filterPart(_ path: SVGPath, _ layer: SVGLayer, _ source: SVGBox, _ region: SVGBox, _ opaque: Bool,
            _ covered: inout Bool) -> SVGFilterPart? {
        let element = path.filter!
        let m = element.matrix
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
            return blurLayer(path, layer, plane, source, region, &part) ? part : nil
        }
        if shape.alpha == 0.0 {
            return nil
        }
        part.alpha = shape.alpha
        part.dx = m[0]*shape.dx + m[2]*shape.dy
        part.dy = m[1]*shape.dx + m[3]*shape.dy
        let moved = source.moved(shape.dx, shape.dy)
        let inside = region.wider(0.01/SVGCurve.distance(m[0], m[1]), 0.01/SVGCurve.distance(m[2], m[3]))
        if moved.x0 < inside.x0 || moved.y0 < inside.y0 || moved.x1 > inside.x1 || moved.y1 > inside.y1 {
            part.region = region.operations(m)
        }
        if noPixels && !part.graphic {
            part.flat = recoloring([SVGColorStep(flat: part.color)])
        }
        covered = covered || part.graphic && shape.dx == 0.0 && shape.dy == 0.0 && shape.alpha == 1.0
                && part.cut == nil && part.blend == .NORMAL
        return part
    }

    // Draws all of the filter as a picture, for one whose layers are not what it is. It
    // returns nil when it cannot, as with a JPEG, which is not decoded, and no part for
    // a filter that draws nothing, or too much.
    @inline(never)
    private func pixelLayer(_ path: SVGPath, _ source: SVGBox, _ bounds: SVGBox, _ region: SVGBox, _ whole: SVGBox,
            _ inverse: [Double]) -> [SVGFilterPart]? {
        let element = path.filter!
        let filter = element.filter
        let m = element.matrix
        let pixelX = 1.0/SVGCurve.distance(m[0], m[1])
        let pixelY = 1.0/SVGCurve.distance(m[2], m[3])
        var box = region.within(filter.drawnBox(element, bounds, source, pixelX, pixelY))
        // The part of the element outside the region that a step moves or blurs into it
        let (x, y) = filter.sourceReach(bounds.x1 - bounds.x0, bounds.y1 - bounds.y0)
        if x > 0.0 || y > 0.0 {
            let around = box.wider(x + pixelX, y + pixelY).within(source)
            if !box.isEmpty && !around.isEmpty {
                box = box.with(around)
            }
        }
        if let shown = imageBox(inverse, nil) {
            // What is farther out of the image than it is large is not seen
            box = box.within(shown)
        }
        if box.isEmpty {
            return []
        }
        let planes = 4*(3 + filter.steps.count + SVGImage.nesting(path.group!))
        guard let raster = rasterOf(path, box, SVGElementFilter.PIXEL, Int64(64*planes) + filter.cost, planes) else {
            return nil
        }
        let plane = raster.filtered(element, path.group!, bounds, filter.unbounded ? box : whole)
        if raster.spent {
            return []
        }
        if raster.unread {
            return nil
        }
        guard let drawn = plane, let data = raster.picture(drawn, Color.black) else {
            return []
        }
        var part = SVGFilterPart()
        part.picture = SVGPicture(SVGPictureData(data), raster.placed(m, box))
        return [part]
    }

    // Returns a raster for the box, in the user space of the filter of the path, or nil
    // for one of no size. The pixel is in points, and larger once there is much to draw,
    // of a cost for each pixel, or many channels are kept, so that an image of many is
    // drawn still.
    @inline(never)
    func rasterOf(_ path: SVGPath, _ box: SVGBox, _ pixel: Double, _ cost: Int64, _ channels: Int) -> SVGRaster? {
        let m = path.filter!.matrix
        let across = SVGCurve.distance(m[0], m[1])
        let down = SVGCurve.distance(m[2], m[3])
        let w = (box.x1 - box.x0)*across
        let h = (box.y1 - box.y0)*down
        let left = SVGRaster.MAX_WORK/10*9 - filterWork
        let kept = SVGElementFilter.MAX_LIVE_PIXELS/Int64(max(1, channels))
        let most = Double(max(1024, min(SVGElementFilter.MAX_PIXELS, left/cost, kept)))
        var pixel = SVGState.goMax(pixel, (w*h/most).squareRoot())
        pixel = SVGState.goMax(pixel, SVGState.goMax(w, h)/most)
        guard let inverse = SVGRaster.finiteInverse(m), w > 0.0 && h > 0.0, pixel.isFinite else {
            return nil
        }
        let unit = (x: across / pixel, y: down / pixel)
        let toPixels = SVGState.multiply([unit.x, 0.0, 0.0, unit.y, -box.x0*unit.x, -box.y0*unit.y], inverse)
        return SVGRaster(self, SVGRaster.whole((w / pixel).rounded(.up)), SVGRaster.whole((h / pixel).rounded(.up)),
                toPixels, scale: 1.0 / pixel, unit: unit, outerClips: path.clips?.count ?? 0,
                glyphs: SVGRaster.Glyphs())
    }

    // Draws a layer that needs a picture, as the part. It returns false for one that
    // draws nothing, and for an image with more to draw than SVGRaster.MAX_WORK.
    @inline(never)
    private func blurLayer(_ path: SVGPath, _ layer: SVGLayer, _ plane: SVGPlane, _ source: SVGBox,
            _ region: SVGBox, _ part: inout SVGFilterPart) -> Bool {
        let element = path.filter!
        let m = element.matrix
        let across = SVGCurve.distance(m[0], m[1])
        let down = SVGCurve.distance(m[2], m[3])
        let extents = SVGExtents(plane, source, region, across, down)
        filterWork += Int64(64*extents.boxes.count)     // Though nothing may be drawn
        if extents.boxes[plane]!.within(region).isEmpty {
            return false
        }
        var box = extents.all.within(region)
        if !region.contains(source) {
            // What is outside the region and is blurred or moved into it is drawn too
            let (x, y) = element.filter.sourceReach(element.width, element.height)
            if x > 0.0 || y > 0.0 {
                box = extents.all.within(region.wider(x + 1.0/across, y + 1.0/down))
                part.region = region.operations(m)
            }
        }
        if box.isEmpty {
            return false
        }
        var pixel = extents.least / 8.0
        if pixel == Double.infinity {
            pixel = 0.25    // It is not blurred, but grown or put together
        }
        pixel = SVGState.goMax(SVGElementFilter.MIN_PIXEL, SVGState.goMin(SVGElementFilter.MAX_PIXEL, pixel))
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
        let channels = (extents.boxes.count + 2 + SVGImage.nesting(path.group!))*(colored ? 4 : 1)
        guard let raster = rasterOf(path, box, pixel, cost, channels) else {
            return false
        }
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
            let key = SVGFilterPictureKey(width: raster.width, height: raster.height, palette: palette,
                    alpha: image.alpha)
            data = filterPictures[key] ?? data
            filterPictures[key] = data
        }
        part.graphic = false
        part.picture = SVGPicture(data, raster.placed(m, box))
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
            for part in parts! {
                if part.graphic {
                    _ = part.paths(path.group!)     // Counted, and made once for all pages
                } else {
                    _ = part.flat?.paths(path.group!)
                }
                filterWork += SVGElementFilter.PART_COST + 20*Int64(SVGReader.clipOperations(path.clips))
            }
        }
        if filterWork > SVGRaster.MAX_WORK {
            failFilters(page)
            return nil
        }
        filtered?[path] = parts
        return parts
    }

    // Fails the PDF for filters that are too much to draw. What was made since they
    // were is not kept for another PDF.
    private func failFilters(_ page: Page) {
        page.pdf.fail(SVGImage.TOO_MANY_FILTERS)
        forgetFilters()
        filtered = [:]
        filterPictures = [:]
    }

    // Returns how the filter of the path is drawn, or nil for nothing.
    @inline(never)
    private func filterDrawing(_ path: SVGPath, _ page: Page) -> SVGFilterDrawing? {
        guard let parts = partsOf(path, page) else {
            return nil
        }
        if page.pdf.isPDFA1() {
            return SVGFilterDrawing(path, opaqueParts(path, parts, page), nil, opaque: true)
        }
        if !SVGImage.needForm(parts, path.isolated) {
            return SVGFilterDrawing(path, parts, nil)
        }
        guard let box = filterBox(parts, page) else {   // A shadow too far away to be written
            return parts.first { $0.isPlain() }.map { SVGFilterDrawing(path, [$0], nil) }
        }
        return SVGFilterDrawing(path, parts, box)
    }

    // Returns what a filter draws in PDF/A-1, which has no transparency: the element, or
    // else what is as sharp and as opaque as it, or else the element without its filter.
    private func opaqueParts(_ path: SVGPath, _ parts: [SVGFilterPart], _ page: Page) -> [SVGFilterPart] {
        if parts.isEmpty {
            return []
        }
        if let part = parts.first(where: { $0.graphic && $0.dx == 0.0 && $0.dy == 0.0 }) {
            return [SVGFilterPart(graphic: true, recolor: part.recolor)]
        }
        let drawn = parts.filter { part in
            return part.picture == nil && !(part.alpha < 0.999) && part.cut == nil
                    && FastFloat.isWritable(Float(part.dx)) && FastFloat.isWritable(Float(-part.dy))
                    && clipsAreWritable(path.clips, page)
        }
        return drawn.isEmpty ? [SVGFilterPart(graphic: true, recolor: recoloring(path.filter!.recolor))] : drawn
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
            if let paths = drawing.start(self, page) {
                drawPaths(paths, page)
                drawing.end(page)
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
        let (dx, dy) = SVGFilterDrawing.reach(parts)
        box[0] -= dx
        box[1] -= dy
        box[2] += dx
        box[3] += dy
        return box.allSatisfy { FastFloat.isWritable($0) } ? box : nil
    }

    // Draws the next part, whose form is made.
    @inline(never)
    private func drawNext(_ drawing: SVGFilterDrawing, _ page: Page) {
        let part = drawing.takePart()
        let form = drawing.form(part)
        let path = drawing.path
        if !part.isPlain() {
            drawFilterPart(path, part, form, drawing.form(nil), drawing.box ?? [], page)
            return
        }
        let clipped = (path.clips?.count ?? 0) > outerClips && clipsAreWritable(path.clips, page)
        if clipped {
            page.saveGraphicsState()
            clip(path.clips, page)
        }
        page.drawForm(form!)
        if clipped {
            page.restoreGraphicsState()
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
            if let region = part.region {
                let clip = SVGPath()
                clip.operations = region
                drawn.clips = (path.clips ?? []) + [clip]
            }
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

extension SVGFilter {
    /// Returns the region of the filter for an element of the bounding box, in its user
    /// space, and false for one of no size.
    func regionOf(_ element: SVGElementFilter, _ bounds: SVGBox) -> (SVGBox, Bool) {
        if unbounded {
            return (SVGBox.endless, true)
        }
        let left: Double
        let top: Double
        let w: Double
        let h: Double
        if userSpace {
            let view = element.viewport
            left = SVGReader.viewportLength(x, view[0], -0.1*view[0], fontSize)
            top = SVGReader.viewportLength(y, view[1], -0.1*view[1], fontSize)
            w = SVGReader.viewportLength(width, view[0], 1.2*view[0], fontSize)
            h = SVGReader.viewportLength(height, view[1], 1.2*view[1], fontSize)
        } else {
            let across = bounds.x1 - bounds.x0
            let down = bounds.y1 - bounds.y0
            if !(across > 0.0 && down > 0.0) {
                return (SVGBox(0.0, 0.0, 0.0, 0.0), false)
            }
            left = bounds.x0 + across*SVGGradient.fraction(x, -0.1)
            top = bounds.y0 + down*SVGGradient.fraction(y, -0.1)
            w = across*SVGGradient.fraction(width, 1.2)
            h = down*SVGGradient.fraction(height, 1.2)
        }
        return (SVGBox(left, top, left + w, top + h), w > 0.0 && h > 0.0)
    }

    /// The work of the steps for each pixel that is more than that of others.
    var cost: Int64 {
        var cost: Int64 = 0
        for step in steps {
            if let convolve = step.pixels.convolve {
                cost += 4*Int64(convolve.kernel.count)
            } else if let noise = step.pixels.noise {
                cost += 80*Int64(noise.octaves)
            } else if step.pixels.light != nil {
                cost += 60
            }
        }
        return cost
    }

    /// Returns the box that what the filter draws is in, or an endless one.
    func drawnBox(_ element: SVGElementFilter, _ bounds: SVGBox, _ source: SVGBox, _ pixelX: Double,
            _ pixelY: Double) -> SVGBox {
        if unbounded || exact {
            return listBox(element, bounds, source)
        }
        let (x, y) = reach(bounds.x1 - bounds.x0, bounds.y1 - bounds.y0)
        if x != Double.infinity && !source.isEmpty {
            return source.wider(x + pixelX, y + pixelY)
        }
        return SVGBox.endless
    }

    /// Returns how far the steps bring the element itself.
    func sourceReach(_ width: Double, _ height: Double) -> (Double, Double) {
        var x = 0.0
        var y = 0.0
        for step in steps where SVGPixelFilter.movesSource(step.name) && step.inputs[0] < 0 {
            let (dx, dy) = SVGFilter.reach([step], inBox ? width : 1.0, inBox ? height : 1.0)
            x = SVGState.goMax(x, dx)
            y = SVGState.goMax(y, dy)
        }
        return (x, y)
    }

    /// Returns the box of all that the steps of a list of filters draw: each filter in
    /// its region, and each function around what it is of.
    func listBox(_ element: SVGElementFilter, _ bounds: SVGBox, _ source: SVGBox) -> SVGBox {
        var all = source
        var last = source
        for step in steps {
            if let own = step.pixels.region {
                let (region, ok) = own.regionOf(element, bounds)
                last = ok ? region : SVGBox.none
            } else {
                let (x, y) = SVGFilter.reach([step], 1.0, 1.0)
                if x != Double.infinity && !last.isEmpty {
                    last = last.wider(x + 1.0, y + 1.0)
                }
            }
            all = all.with(last)
        }
        return all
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
