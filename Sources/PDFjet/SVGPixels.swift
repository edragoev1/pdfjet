/**
 * SVGPixels.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

// A filter whose steps SVGFilter.layers cannot say exactly is drawn as pixels, each
// step from those of the steps before it, as the Filter Effects Module of the W3C
// defines it, and what comes out is a picture.

/// What a step of a filter needs to be drawn as pixels, besides what an
/// SVGFilter.Step has.
struct SVGPixelStep {
    var box = ["", "", "", ""]  // Its x, y, width and height, "" for one not given
    var given = false           // One of them is
    var fontSize: Float = 0.0   // Of the element, when one of them is in its units
    var region: SVGFilter?
    var matrix: [Double]?       // Of feColorMatrix
    var transfer: [SVGTransfer?]?   // Of feComponentTransfer, nil for a channel that stays
    var convolve: SVGConvolution?
    var image: SVGFilterImage?
    var noise: SVGTurbulence?
    var light: SVGLight?
    var scale = 0.0             // Of feDisplacementMap
    var channels = [0, 0]       // Its xChannelSelector and yChannelSelector, 0 the alpha

    // Reads an attribute that is a number, or returns the one given.
    static func number(_ node: PDFjetXMLNode, _ name: String, _ given: Double) -> Double {
        guard let value = SVGState.parseDouble(SVGFilter.attribute(node, name)), abs(value) <= 1e6 else {
            return given
        }
        return value
    }

    // Returns the channel that a letter says, 0 the alpha, as for what is not one.
    static func channel(_ value: String) -> Int {
        return ["A", "R", "G", "B"].firstIndex(of: value) ?? 0
    }
}

/// A function of an feComponentTransfer.
final class SVGTransfer {
    enum Kind {
        case table, discrete, line, gamma
    }

    /// How many values of a channel a function is worked out for.
    static let LEVELS = 4096

    let kind: Kind
    var values = [Double]()
    var a = 1.0             // The slope or the amplitude
    var b = 0.0             // The intercept or the offset
    var power = 1.0

    // The values of the function for each of the levels, worked out once.
    private(set) lazy var levels: [UInt16] = (0..<SVGTransfer.LEVELS).map { i in
        UInt16(SVGRaster.fixed(of(Double(i) / Double(SVGTransfer.LEVELS - 1))))
    }

    private init(_ kind: Kind) {
        self.kind = kind
    }

    // Reads a function, or returns nil for one that changes nothing.
    static func read(_ node: PDFjetXMLNode) -> SVGTransfer? {
        let kind = SVGState.trimSpace(node.getAttribute("type") ?? "")
        switch kind {
        case "linear":
            let function = SVGTransfer(.line)
            function.a = SVGPixelStep.number(node, "slope", 1.0)
            function.b = SVGPixelStep.number(node, "intercept", 0.0)
            return function
        case "gamma":
            let function = SVGTransfer(.gamma)
            function.a = SVGPixelStep.number(node, "amplitude", 1.0)
            function.b = SVGPixelStep.number(node, "offset", 0.0)
            function.power = SVGPixelStep.number(node, "exponent", 1.0)
            return function
        case "table", "discrete":
            guard let values = SVGState.parseNumbers(SVGReader.short(node.getAttribute("tableValues") ?? "")),
                    !values.isEmpty else {
                return nil
            }
            let function = SVGTransfer((kind == "table") ? .table : .discrete)
            function.values = values
            return function
        default:
            return nil
        }
    }

    // Returns the value of the function, from 0 to 1.
    private func of(_ c: Double) -> Double {
        var value: Double
        switch kind {
        case .table:
            let at = c*Double(values.count - 1)
            let k = min(Int(at), values.count - 1)
            let next = min(k + 1, values.count - 1)
            value = values[k] + (at - Double(k))*(values[next] - values[k])
        case .discrete:
            value = values[min(Int(c*Double(values.count)), values.count - 1)]
        case .line:
            value = a*c + b
        case .gamma:
            value = a*pow(c, power) + b
        }
        if value.isNaN {
            value = 0.0
        }
        return max(0.0, min(1.0, value))
    }
}

/// What an feConvolveMatrix does.
final class SVGConvolution {
    enum Edge {
        case none, wrap, duplicate
    }

    /// The most numbers of the kernelMatrix.
    static let MAX_KERNEL = 1024

    let columns: Int
    let rows: Int
    let targetX: Int
    let targetY: Int
    let kernel: [Double]    // Divided already, and turned around as it is used
    let bias: Double
    let edge: Edge
    let keepsAlpha: Bool

    // Reads it, or returns nil for one that is an error, which draws nothing.
    init?(_ node: PDFjetXMLNode) {
        var order = [3.0, 3.0]
        let given = SVGReader.short(node.getAttribute("order") ?? "")
        if !given.isEmpty {
            guard let numbers = SVGState.parseNumbers(given), let first = numbers.first, numbers.count <= 2 else {
                return nil
            }
            order = [first, numbers[numbers.count - 1]]
        }
        let most = SVGConvolution.MAX_KERNEL
        if !order.allSatisfy({ $0 >= 1.0 && $0 <= Double(most) && $0 == $0.rounded(.down) }) {
            return nil
        }
        columns = Int(order[0])
        rows = Int(order[1])
        switch SVGState.trimSpace(node.getAttribute("edgeMode") ?? "") {
        case "none":
            edge = .none
        case "wrap":
            edge = .wrap
        default:
            edge = .duplicate
        }
        bias = SVGPixelStep.number(node, "bias", 0.0)
        keepsAlpha = SVGState.trimSpace(node.getAttribute("preserveAlpha") ?? "") == "true"
        let text = node.getAttribute("kernelMatrix") ?? ""
        guard columns*rows <= most, text.utf8.count <= 40*most, var numbers = SVGState.parseNumbers(text),
                numbers.count == columns*rows else {
            return nil
        }
        var divisor = SVGPixelStep.number(node, "divisor", 0.0)
        if divisor == 0.0 {
            divisor = numbers.reduce(divisor, +)
            if divisor == 0.0 {
                divisor = 1.0
            }
        }
        for i in numbers.indices {
            numbers[i] /= divisor
        }
        kernel = numbers
        let x = SVGPixelStep.number(node, "targetX", (order[0]/2.0).rounded(.down))
        let y = SVGPixelStep.number(node, "targetY", (order[1]/2.0).rounded(.down))
        if !numbers.allSatisfy({ abs($0) < 1e12 }) || !(x >= 0.0 && x < order[0] && y >= 0.0 && y < order[1])
                || x != x.rounded(.down) || y != y.rounded(.down) {
            return nil
        }
        targetX = Int(x)
        targetY = Int(y)
    }
}

/// What an feImage draws: a picture or an element.
final class SVGFilterImage {
    let aspect: String
    var picture: SVGPictureData?
    var tile: SVGTile?
    var size = [0.0, 0.0]   // Of a tile that is a file of its own, fitted in the box as a picture is

    init(_ aspect: String) {
        self.aspect = aspect
    }
}

extension SVGReader {
    // Reads the rest of a primitive of a filter.
    @inline(never)
    func readPixelStep(_ node: PDFjetXMLNode, _ step: SVGFilter.Step) throws -> SVGPixelStep {
        var p = SVGPixelStep()
        for (i, name) in ["x", "y", "width", "height"].enumerated() {
            p.box[i] = SVGFilter.attribute(node, name)
            p.given = p.given || !p.box[i].isEmpty
        }
        p.fontSize = try fontSizeOf(node, p.box)
        switch step.name {
        case "feColorMatrix":
            p.matrix = step.matrix
            if SVGState.trimSpace(node.getAttribute("type") ?? "") == "luminanceToAlpha" {
                var matrix = [Double](repeating: 0.0, count: 20)
                matrix[15] = 0.2125
                matrix[16] = 0.7154
                matrix[17] = 0.0721
                p.matrix = matrix
            }
        case "feComponentTransfer":
            var functions = [SVGTransfer?](repeating: nil, count: 4)
            for child in node.getChildren() {
                if let channel = ["feFuncA", "feFuncR", "feFuncG", "feFuncB"].firstIndex(of: child.getLocalName()) {
                    functions[channel] = SVGTransfer.read(child)
                }
            }
            p.transfer = functions
        case "feConvolveMatrix":
            p.convolve = SVGConvolution(node)
        case "feTurbulence":
            p.noise = SVGTurbulence(node)
        case "feDisplacementMap":
            p.scale = SVGPixelStep.number(node, "scale", 0.0)
            p.channels = ["xChannelSelector", "yChannelSelector"].map {
                SVGPixelStep.channel(SVGFilter.attribute(node, $0))
            }
        case "feDiffuseLighting", "feSpecularLighting":
            p.light = try readLight(node)
        case "feImage":
            p.image = try filterImage(node)
        default:
            break
        }
        return p
    }

    @inline(never)
    private func filterImage(_ node: PDFjetXMLNode) throws -> SVGFilterImage {
        let image = SVGFilterImage(SVGFilter.attribute(node, "preserveAspectRatio"))
        if let target = ids[SVGReader.href(node)] {
            image.tile = try readFilterImage(target)
        } else if let file = file(of: node) {
            image.size = file.natural
            image.tile = try readFilterFile(file)
        } else {
            image.picture = try readPicture(SVGReader.hrefValue(node), true)
        }
        return image
    }

    // Reads what an element that an feImage names draws, in its own user space.
    @inline(never)
    private func readFilterImage(_ node: PDFjetXMLNode) throws -> SVGTile? {
        let copied = rules.setCopied(nil)
        defer { _ = rules.setCopied(copied) }
        guard let last = stack.last, !reusing.contains(ObjectIdentifier(node)),
                !drawing.contains(ObjectIdentifier(node)) else {
            return nil
        }
        let elements = rules.withAncestors(node)
        let state = (elements.count > 1) ? try inherited(elements[elements.count - 2]).copy() : SVGState()
        state.paints = last.paints
        state.gradients = last.gradients
        state.patterns = last.patterns
        state.viewport = stack[min(1, stack.count - 1)].viewport
        state.hidden = false
        state.opacity = 1.0
        state.matrix = SVGState.identity
        state.clips = nil
        state.choices = nil
        let before = image.paths.count
        let (outer, unpaintedBefore) = (blended, unpainted)
        blended = false
        stack.append(state)
        reusing.insert(ObjectIdentifier(node))
        try draw(node, true)
        unpainted = unpaintedBefore     // Not of the element that has the filter
        reusing.remove(ObjectIdentifier(node))
        stack.removeLast()
        blended = outer
        return apart(before)
    }

    // Reads what the SVG file that an feImage names draws.
    @inline(never)
    private func readFilterFile(_ file: SVGFile) throws -> SVGTile? {
        let size = file.natural
        if file.reader == nil || !(size[0] > 0.0 && size[1] > 0.0) || stack.isEmpty {
            return nil
        }
        let state = SVGState()
        state.viewport = size
        let before = image.paths.count
        let (outer, unpaintedBefore) = (blended, unpainted)
        try addEmbedded(state, [:], file)
        blended = outer
        unpainted = unpaintedBefore
        return apart(before)
    }

    // Takes the paths from there on out of the image, for a tile of their own.
    private func apart(_ before: Int) -> SVGTile {
        let tile = SVGTile(Array(image.paths[before...]), SVGState.identity)
        image.paths.removeSubrange(before...)
        image.clipShapes += tile.paths
        image.tiles.append(tile)
        return tile
    }
}

/// A matrix, for a function called for each of many pixels.
struct SVGAffine {
    let a: Double, b: Double, c: Double, d: Double, e: Double, f: Double

    init(_ m: [Double]) {
        a = m[0]
        b = m[1]
        c = m[2]
        d = m[3]
        e = m[4]
        f = m[5]
    }

    @inline(__always)
    func at(_ x: Double, _ y: Double) -> (Double, Double) {
        return (a*x + c*y + e, b*x + d*y + f)
    }
}

/// What a step draws: its pixels, in linear RGB or in sRGB, and the box they are in,
/// in the user space of the element.
final class SVGStepPixels {
    let plane: SVGDrawnPlane
    let linear: Bool
    let box: SVGBox
    let whole: SVGBox       // Before the region of the filter cuts it

    init(_ plane: SVGDrawnPlane, _ linear: Bool, _ box: SVGBox, _ whole: SVGBox) {
        self.plane = plane
        self.linear = linear
        self.box = box
        self.whole = whole
    }
}

extension SVGFilter {
    // Returns how much wider than the element what the filter draws can be, on each
    // side, in the user space, or infinity for one that fills its region.
    func reach(_ width: Double, _ height: Double) -> (Double, Double) {
        return SVGFilter.reach(steps, inBox ? width : 1.0, inBox ? height : 1.0)
    }

    // The same of the steps, whose lengths are times the scale.
    static func reach(_ steps: [Step], _ scaleX: Double, _ scaleY: Double) -> (Double, Double) {
        let all = (Double.infinity, Double.infinity)
        var x = 0.0
        var y = 0.0
        for step in steps {
            let dx = abs(step.x*scaleX)
            let dy = abs(step.y*scaleY)
            switch step.name {
            case "feOffset", "feMorphology":
                x += dx
                y += dy
            case "feGaussianBlur":
                x += 3.0*dx
                y += 3.0*dy
            case "feDropShadow":
                x += dx + 3.0*step.k[0]*scaleX
                y += dy + 3.0*step.k[1]*scaleY
            case "feMerge", "feBlend":
                break
            case "feComposite":
                if step.operation == "arithmetic" && step.k[3] != 0.0 {
                    return all
                }
            case "feColorMatrix":
                if step.matrix == nil || step.matrix![19] != 0.0 {
                    return all
                }
            default:
                return all
            }
        }
        return (x, y)
    }
}

/// Draws a filter as pixels.
final class SVGPixelFilter {
    let raster: SVGRaster
    let element: SVGElementFilter
    let bounds: SVGBox                  // The bounding box of the element
    let across: (x: Double, y: Double)  // The pixels in a unit across, of a blur and the like
    private let paths: [SVGPath]
    private let extent: SVGBox          // Of the element, with its strokes
    private let region: SVGBox
    private let matrix: [Double]        // From the user space of the element to the pixels
    private let toPixels: SVGAffine
    private let toUser: SVGAffine
    private var results = [SVGStepPixels?]()
    private var last: [Int]             // The last step that needs each of the results
    private var source: SVGDrawnPlane?
    private var all: SVGDrawnPlane?     // The element, with what is outside the region of the filter

    @inline(never)
    init?(_ raster: SVGRaster, _ element: SVGElementFilter, _ paths: [SVGPath], _ bounds: SVGBox, _ region: SVGBox) {
        self.raster = raster
        self.element = element
        self.paths = paths
        self.bounds = bounds
        self.region = region
        if let toElement = SVGRaster.finiteInverse(element.matrix) {
            extent = raster.image.extent(paths, toElement, true)
        } else {
            extent = SVGBox.endless
        }
        let m = SVGState.multiply(raster.matrix, element.matrix)
        guard let inverse = SVGRaster.finiteInverse(m) else {
            return nil
        }
        matrix = m
        toPixels = SVGAffine(m)
        toUser = SVGAffine(inverse)
        let x = SVGCurve.distance(m[0], m[1])
        let y = SVGCurve.distance(m[2], m[3])
        across = (abs(m[1]) > abs(m[0])) ? (y, x) : (x, y)      // Turned on its side, or not
        let steps = element.filter.steps
        last = [Int](repeating: 0, count: steps.count)
        for (i, step) in steps.enumerated() {
            for input in step.inputs where input >= 0 {
                last[input] = i
            }
        }
    }

    // Returns what the filter draws, in sRGB, or nil once the work is spent, or when a
    // picture is not read.
    @inline(never)
    func draw() -> SVGDrawnPlane? {
        for i in element.filter.steps.indices {
            results.append(step(i))
            if raster.spent || raster.unread {
                return nil
            }
            for k in 0..<i where last[k] <= i {
                results[k] = nil    // Its pixels are not needed
            }
        }
        let result = results[results.count - 1]!
        let drawn = turned(result.plane, result.linear, false)
        cut(drawn, region)
        if !element.recolor.isEmpty && !raster.spent {
            raster.recolor(drawn, element.recolor)
        }
        return drawn
    }

    // Returns the point of the user space of the middle of a pixel.
    @inline(__always)
    func pointOf(_ px: Int, _ py: Int) -> (Double, Double) {
        return toUser.at(Double(px) + 0.5, Double(py) + 0.5)
    }

    // Returns the plane in linear RGB or in sRGB, itself when it is.
    private func turned(_ plane: SVGDrawnPlane, _ linear: Bool, _ wanted: Bool) -> SVGDrawnPlane {
        if linear == wanted {
            return plane
        }
        let copied = self.copied(plane)
        if !raster.spent {
            SVGRaster.convert(copied, wanted)
        }
        return copied
    }

    private func copied(_ plane: SVGDrawnPlane) -> SVGDrawnPlane {
        let copied = raster.newPlane(true)
        copied.copy(plane)
        return copied
    }

    // Returns the pixels of an input of a step, in linear RGB or in sRGB, which are
    // not changed; whole is for the element with what is outside the region.
    @inline(never)
    private func input(_ input: Int, _ linear: Bool, _ whole: Bool) -> SVGDrawnPlane {
        if input >= 0 {
            let result = results[input]!
            return turned(result.plane, result.linear, linear)
        }
        if source == nil {
            let drawn = raster.newPlane(true)
            raster.draw(drawn, paths)
            all = drawn         // With what is outside the region, for the steps that move it
            source = drawn
            if !region.contains(extent) {
                source = copied(drawn)
                cut(source!, region)
            }
        }
        let drawn = whole ? all! : source!
        if input == SVGFilter.SOURCE_GRAPHIC {
            return turned(drawn, false, linear)
        }
        let shape = raster.newPlane(true)
        shape.copyAlpha(drawn)
        return shape
    }

    // Returns the subregion of the step: as given, or around those of its inputs, or
    // the region of the filter; and the same before the region cuts it.
    @inline(never)
    private func boxOf(_ step: SVGFilter.Step) -> (SVGBox, SVGBox) {
        var uncut = SVGBox.none
        var filter = element.filter
        var region = self.region
        if let own = step.pixels.region {       // One of several filters
            filter = own
            let (box, ok) = own.regionOf(element, bounds)
            if ok {
                region = region.within(box)
            }
        } else if filter.unbounded {
            return (region, region)     // A function has none of its own
        }
        var box = SVGBox.none
        if step.inputs.isEmpty || step.name == "feTile" {
            box = region
        }
        for input in step.inputs {
            if input < 0 {
                box = region
                uncut = region
            } else if step.name != "feTile" {
                box = box.with(results[input]!.box)
                uncut = uncut.with(results[input]!.whole)
            }
        }
        if !step.pixels.given {
            return (box.within(region), uncut.isEmpty ? box : uncut)
        }
        let around = box.isEmpty ? region : box     // What is not given is as it is without the others
        let size = [bounds.x1 - bounds.x0, bounds.y1 - bounds.y0]
        let corner = [bounds.x0, bounds.y0]
        var given = [around.x0, around.y0, around.x1 - around.x0, around.y1 - around.y0]
        for (i, value) in step.pixels.box.enumerated() where !value.isEmpty {
            let k = i & 1
            if filter.inBox {
                given[i] = SVGGradient.fraction(value, 0.0)*size[k]
                if i < 2 {
                    given[i] += corner[k]
                }
            } else {
                given[i] = SVGReader.viewportLength(value, element.viewport[k], 0.0, step.pixels.fontSize)
            }
        }
        if !(given[2] > 0.0 && given[3] > 0.0) {
            return (SVGBox.none, SVGBox.none)
        }
        let whole = SVGBox(given[0], given[1], given[0] + given[2], given[1] + given[3])
        return (whole.within(region), whole)
    }

    // Leaves of the plane what is in the box.
    @inline(never)
    private func cut(_ plane: SVGDrawnPlane, _ box: SVGBox) {
        let width = raster.width
        let height = raster.height
        let pixels = box.around(matrix)
        if matrix[1] == 0.0 && matrix[2] == 0.0 && pixels.x0 <= 0.01 && pixels.y0 <= 0.01
                && pixels.x1 >= Double(width) - 0.01 && pixels.y1 >= Double(height) - 0.01 {
            return
        }
        var cover: SVGRaster.Cover?
        if !box.isEmpty {
            cover = raster.boxCover(box.operations(matrix))
        }
        if raster.spent || !raster.spend(Int64(width*height)) {
            return
        }
        guard let inside = cover else {
            for channel in plane.channels {
                channel.update(repeating: 0, count: plane.size)
            }
            return
        }
        inside.values.withUnsafeBufferPointer { values in
            for channel in plane.channels {
                for y in 0..<height {
                    let line = channel + y*width
                    if y < inside.top || y >= inside.top + inside.height {
                        line.update(repeating: 0, count: width)
                        continue
                    }
                    let from = values.baseAddress! + (y - inside.top)*inside.width
                    line.update(repeating: 0, count: inside.left)
                    let end = inside.left + inside.width
                    (line + end).update(repeating: 0, count: width - end)
                    let within = line + inside.left
                    var x = 0
                    while x < inside.width {
                        within[x] = UInt16(truncatingIfNeeded:
                                SVGRaster.times(UInt32(within[x]), UInt32(from[x])))
                        x += 1
                    }
                }
            }
        }
    }

    // The steps that bring what is outside the region into it, as in a browser, when
    // their input is the element.
    static func movesSource(_ name: String) -> Bool {
        return ["feOffset", "feGaussianBlur", "feMorphology", "feDropShadow"].contains(name)
    }

    // Draws a step of the filter.
    @inline(never)
    private func step(_ i: Int) -> SVGStepPixels {
        let step = element.filter.steps[i]
        let (box, whole) = boxOf(step)
        var first: SVGDrawnPlane?
        var second: SVGDrawnPlane?
        if step.name != "feMerge" {
            if step.inputs.count > 0 {
                first = input(step.inputs[0], step.linear, SVGPixelFilter.movesSource(step.name))
            }
            if step.inputs.count > 1 {
                second = input(step.inputs[1], step.linear, false)
            }
        }
        let out = raster.newPlane(true)
        let result = SVGStepPixels(out, step.linear, box, whole)
        if raster.spent || raster.unread || !raster.spend(Int64(8*raster.width*raster.height)) {
            return result
        }
        if let first = first {
            change(out, step, first, second, box)
        } else {
            make(out, step, box, whole)
        }
        if !raster.spent {
            cut(out, box)
        }
        return result
    }

    // Draws a step that has no input, and an feMerge, which can have none.
    @inline(never)
    private func make(_ out: SVGDrawnPlane, _ step: SVGFilter.Step, _ box: SVGBox, _ whole: SVGBox) {
        switch step.name {
        case "feFlood":
            flood(out, step.color, step.alpha, step.linear)
        case "feMerge":
            for input in step.inputs {
                let layer = self.input(input, step.linear, false)
                if raster.spend(Int64(8*raster.width*raster.height)) && !raster.unread {
                    SVGPixelFilter.over(out, layer)
                }
            }
        case "feImage":
            if let image = step.pixels.image {
                draw(image, out, whole)
            }
            if step.linear && !raster.spent && !raster.unread {
                SVGRaster.convert(out, true)
            }
        case "feTurbulence":
            turbulence(out, step.pixels.noise, box)
        default:
            break
        }
    }

    // Draws a step of an input or two.
    @inline(never)
    private func change(_ out: SVGDrawnPlane, _ step: SVGFilter.Step, _ first: SVGDrawnPlane,
            _ second: SVGDrawnPlane?, _ box: SVGBox) {
        let filter = element.filter
        let inBox = filter.inBox || step.pixels.region?.inBox ?? false
        let scaleX = inBox ? bounds.x1 - bounds.x0 : 1.0
        let scaleY = inBox ? bounds.y1 - bounds.y0 : 1.0
        let x = step.x*scaleX
        let y = step.y*scaleY
        let m = matrix
        switch step.name {
        case "feOffset":
            raster.shift(out, first, m[0]*x + m[2]*y, m[1]*x + m[3]*y)
        case "feGaussianBlur":
            out.copy(first)
            for channel in out.channels {
                raster.blur(channel, x*across.x, y*across.y)
            }
        case "feDropShadow":
            dropShadow(out, first, step, scaleX, scaleY)
        case "feMorphology":
            out.copy(first)
            if x > 0.0 || y > 0.0 {
                for channel in out.channels {
                    raster.spread(channel, x*across.x, y*across.y, step.operation != "dilate")
                }
            }
        case "feBlend":
            SVGPixelFilter.blend(out, first, second!, step.blend)
        case "feComposite":
            SVGPixelFilter.composite(out, first, second!, step.operation, step.k)
        case "feColorMatrix":
            SVGPixelFilter.colorMatrix(out, first, step.pixels.matrix ?? SVGFilter.alphaMatrix(1.0))
        case "feComponentTransfer":
            SVGPixelFilter.transfer(out, first, step.pixels.transfer!)
        case "feConvolveMatrix":
            convolve(out, first, step.pixels.convolve)
        case "feDisplacementMap":
            displace(out, first, second!, step.pixels.scale*abs(scaleX*scaleY).squareRoot(), step.pixels.channels)
        case "feTile":
            let input = step.inputs[0]
            tile(out, first, (input >= 0) ? results[input]!.whole : region)
        case "feDiffuseLighting", "feSpecularLighting":
            lighting(out, first, step)
        default:
            out.copy(first)
        }
    }

    @inline(never)
    private func dropShadow(_ out: SVGDrawnPlane, _ below: SVGDrawnPlane, _ step: SVGFilter.Step, _ scaleX: Double,
            _ scaleY: Double) {
        let shape = raster.newPlane(true)
        shape.copyAlpha(below)
        raster.blur(shape.alpha, step.k[0]*scaleX*across.x, step.k[1]*scaleY*across.y)
        let moved = raster.newPlane(true)
        if raster.spent {
            return
        }
        let x = step.x*scaleX
        let y = step.y*scaleY
        raster.shift(moved, shape, matrix[0]*x + matrix[2]*y, matrix[1]*x + matrix[3]*y)
        flood(out, step.color, step.alpha, step.linear)
        SVGPixelFilter.keep(out, moved.alpha)
        SVGPixelFilter.over(out, below)
    }

    // Fills the plane with the color.
    private func flood(_ out: SVGDrawnPlane, _ color: Int32, _ alpha: Double, _ linear: Bool) {
        let a = SVGRaster.fixed(alpha)
        out.alpha.update(repeating: UInt16(a), count: out.size)
        for k in 1..<4 {
            let level = Int(color >> Int32(24 - 8*k) & 0xFF)
            let value = linear ? SVGFilter.linearized[level] : UInt32(level*257)
            out.channels[k].update(repeating: UInt16(SVGRaster.times(value, a)), count: out.size)
        }
    }

    // Leaves of the plane what the coverage has.
    static func keep(_ plane: SVGDrawnPlane, _ cover: UnsafeMutablePointer<UInt16>) {
        for channel in plane.channels {
            var i = 0
            while i < plane.size {
                channel[i] = UInt16(truncatingIfNeeded: SVGRaster.times(UInt32(channel[i]), UInt32(cover[i])))
                i += 1
            }
        }
    }

    // Draws the layer over what is in the plane.
    static func over(_ plane: SVGDrawnPlane, _ layer: SVGDrawnPlane) {
        let one = SVGRaster.ONE
        let alphas = layer.alpha
        for (k, channel) in plane.channels.enumerated() {
            let above = layer.channels[k]
            var i = 0
            while i < plane.size {
                let rest = one &- UInt32(alphas[i])
                if rest != one {
                    channel[i] = UInt16(truncatingIfNeeded:
                            min(one, SVGRaster.times(UInt32(channel[i]), rest) &+ UInt32(above[i])))
                }
                i += 1
            }
        }
    }

    // Puts the two inputs of an feComposite together.
    @inline(never)
    private static func composite(_ out: SVGDrawnPlane, _ first: SVGDrawnPlane, _ second: SVGDrawnPlane,
            _ operation: String, _ k: [Double]) {
        if operation == "arithmetic" {
            arithmetic(out, first, second, k)
            return
        }
        // What is left of the first is so much, or the other way around, of the alpha
        // of the second, and the same of the second: with its bits turned, or all or
        // none of them
        var (keepA, turnA): (UInt32, UInt32) = (0, 65535)
        var (keepB, turnB): (UInt32, UInt32) = (65535, 65535)
        switch operation {
        case "in":
            (keepA, turnA, keepB, turnB) = (65535, 0, 0, 0)
        case "out":
            (keepA, turnA, keepB, turnB) = (65535, 65535, 0, 0)
        case "atop":
            (keepA, turnA) = (65535, 0)
        case "xor":
            (keepA, turnA) = (65535, 65535)
        case "lighter":
            (keepB, turnB) = (0, 65535)
        default:
            break
        }
        let one = SVGRaster.ONE
        for (n, channel) in out.channels.enumerated() {
            let (a, b) = (first.channels[n], second.channels[n])
            let (alphaA, alphaB) = (first.alpha, second.alpha)
            var i = 0
            while i < out.size {
                let fa = (UInt32(alphaB[i]) & keepA) ^ turnA
                let fb = (UInt32(alphaA[i]) & keepB) ^ turnB
                channel[i] = UInt16(truncatingIfNeeded:
                        min(one, SVGRaster.times(UInt32(a[i]), fa) &+ SVGRaster.times(UInt32(b[i]), fb)))
                i += 1
            }
        }
    }

    private static func arithmetic(_ out: SVGDrawnPlane, _ first: SVGDrawnPlane, _ second: SVGDrawnPlane,
            _ k: [Double]) {
        let (k0, k1, k2, k3) = (k[0], k[1], k[2], k[3])
        let alphas = out.alpha
        for (n, channel) in out.channels.enumerated() {
            let (from, under) = (first.channels[n], second.channels[n])
            var i = 0
            while i < out.size {
                let a = Double(from[i]) / 65535.0
                let b = Double(under[i]) / 65535.0
                let value = UInt16(truncatingIfNeeded: SVGRaster.fixed(k0*a*b + k1*a + k2*b + k3))
                channel[i] = (n > 0) ? min(value, alphas[i]) : value
                i += 1
            }
        }
    }

    // Changes the pixels by the matrix, which goes by the colors not times the alpha.
    @inline(never)
    private static func colorMatrix(_ out: SVGDrawnPlane, _ input: SVGDrawnPlane, _ matrix: [Double]) {
        let (a0, r0, g0, b0) = (input.channels[0], input.channels[1], input.channels[2], input.channels[3])
        let (a1, r1, g1, b1) = (out.channels[0], out.channels[1], out.channels[2], out.channels[3])
        matrix.withUnsafeBufferPointer { matrix in
            let m = matrix.baseAddress!
            var red = 0.0
            var green = 0.0
            var blue = 0.0
            var alpha = 0.0
            func row(_ m: UnsafePointer<Double>) -> UInt32 {
                let sum = m[0]*red + m[1]*green + m[2]*blue
                return SVGRaster.fixed(sum + m[3]*alpha + m[4])
            }
            for i in 0..<out.size {
                let whole = Double(a0[i])
                alpha = whole / 65535.0
                red = 0.0
                green = 0.0
                blue = 0.0
                if whole > 0.0 {
                    red = min(1.0, Double(r0[i]) / whole)
                    green = min(1.0, Double(g0[i]) / whole)
                    blue = min(1.0, Double(b0[i]) / whole)
                }
                let a = row(m + 15)
                a1[i] = UInt16(truncatingIfNeeded: a)
                if a > 0 {
                    r1[i] = UInt16(truncatingIfNeeded: SVGRaster.times(row(m), a))
                    g1[i] = UInt16(truncatingIfNeeded: SVGRaster.times(row(m + 5), a))
                    b1[i] = UInt16(truncatingIfNeeded: SVGRaster.times(row(m + 10), a))
                }
            }
        }
    }

    // Changes each channel by its function.
    @inline(never)
    private static func transfer(_ out: SVGDrawnPlane, _ input: SVGDrawnPlane, _ functions: [SVGTransfer?]) {
        // The levels of the channels one after the other, and which have them
        let size = SVGTransfer.LEVELS
        var table = [UInt16](repeating: 0, count: 4*size)
        for (k, function) in functions.enumerated() {
            if let levels = function?.levels {
                table.replaceSubrange(k*size..<(k + 1)*size, with: levels)
            }
        }
        let some = functions.map { $0 != nil }
        let last = UInt32(size - 1)
        table.withUnsafeBufferPointer { table in
            let levels = table.baseAddress!
            let alphas = input.alpha
            let faded = out.alpha
            for i in 0..<out.size {
                let alpha = UInt32(alphas[i])
                faded[i] = some[0] ? levels[Int((alpha*last + 32767) / 65535)] : alphas[i]
            }
            for k in 1..<4 {
                let (from, to, own) = (input.channels[k], out.channels[k], levels + k*size)
                let changed = some[k]
                for i in 0..<out.size where faded[i] != 0 {
                    let alpha = UInt32(alphas[i])
                    var value: UInt32 = 0
                    if alpha > 0 {
                        value = min(65535, (UInt32(from[i])*65535 + alpha/2) / alpha)
                    }
                    if changed {
                        value = UInt32(own[Int((value*last + 32767) / 65535)])
                    }
                    to[i] = UInt16(truncatingIfNeeded: SVGRaster.times(value, UInt32(faded[i])))
                }
            }
        }
    }

    // Returns the number of pixels nearest to a move, which may be far.
    @inline(__always)
    private static func wholeMove(_ move: Double) -> Int {
        return Int((SVGState.goMax(-1e6, SVGState.goMin(1e6, move)) + 0.5).rounded(.down))
    }

    // Sets each pixel to the sum of those around it, a pixel of the image apart, each
    // times its number in the kernel.
    @inline(never)
    private func convolve(_ out: SVGDrawnPlane, _ input: SVGDrawnPlane, _ convolution: SVGConvolution?) {
        let width = raster.width
        let height = raster.height
        guard let c = convolution, raster.spend(4*Int64(width*height)*Int64(c.kernel.count)) else {
            return
        }
        // A pixel of the image in its own size apart, or one of these
        var unit = raster.scale*raster.image.scaled
        if raster.image.hasUnits {
            unit *= 0.75
        }
        unit = max(1.0, (min(1e6, unit) + 0.5).rounded(.down))
        let count = c.kernel.count
        var moves = [(x: Int, y: Int)]()    // Of the pixels, for each number of the kernel
        for row in 0..<c.rows {
            for column in 0..<c.columns {
                moves.append((SVGPixelFilter.wholeMove(Double(column - c.targetX)*unit),
                        SVGPixelFilter.wholeMove(Double(row - c.targetY)*unit)))
            }
        }
        let numbers = [Double](c.kernel.reversed())
        let left = -min(0, moves[0].x)
        let top = -min(0, moves[0].y)
        let right = max(0, moves[count - 1].x)
        let bottom = max(0, moves[count - 1].y)
        var places = [Int](repeating: -1, count: count)     // The pixels, or -1 for none
        let alphas = input.alpha
        let keepsAlpha = c.keepsAlpha
        // Returns the sum of a channel at the places
        func sum(_ channel: UnsafeMutablePointer<UInt16>, _ colored: Bool, _ numbers: UnsafePointer<Double>,
                _ places: UnsafePointer<Int>, _ shift: Int) -> Double {
            var sum = 0.0
            var i = 0
            if colored && keepsAlpha {
                while i < count {
                    let from = places[i] + shift
                    if from >= 0 {
                        let alpha = alphas[from]
                        sum += numbers[i]*(Double(channel[from]) / (alpha > 0 ? Double(alpha) : 65535.0))
                    }
                    i += 1
                }
                return sum
            }
            while i < count {
                let from = places[i] + shift
                if from >= 0 {
                    sum += numbers[i]*(Double(channel[from]) / 65535.0)
                }
                i += 1
            }
            return sum
        }
        numbers.withUnsafeBufferPointer { numbers in
            places.withUnsafeMutableBufferPointer { places in
                let numbers = numbers.baseAddress!
                let places = places.baseAddress!
                var inside = false      // The places are those of a pixel far from the edges
                for at in 0..<out.size {
                    let x = at % width
                    let y = at / width
                    var shift = 0
                    if x >= left && y >= top && x < width - right && y < height - bottom {
                        if !inside {
                            for (i, move) in moves.enumerated() {
                                places[i] = move.y*width + move.x
                            }
                            inside = true
                        }
                        shift = at
                    } else {
                        for (i, move) in moves.enumerated() {
                            places[i] = SVGPixelFilter.place(x + move.x, y + move.y, width, height, c.edge)
                        }
                        inside = false
                    }
                    var alpha = Double(alphas[at]) / 65535.0
                    let bias = c.bias * alpha       // None where there is nothing
                    if !keepsAlpha {
                        alpha = max(0.0, min(1.0, sum(alphas, false, numbers, places, shift) + bias))
                    }
                    out.alpha[at] = UInt16(truncatingIfNeeded: SVGRaster.fixed(alpha))
                    for k in 1..<4 {
                        let color = sum(input.channels[k], true, numbers, places, shift)
                        var value: Double
                        if keepsAlpha {
                            value = max(0.0, min(1.0, color + c.bias))*alpha
                        } else {
                            value = min(alpha, color + bias)
                        }
                        out.channels[k][at] = UInt16(truncatingIfNeeded: SVGRaster.fixed(value))
                    }
                }
            }
        }
    }

    // Returns the index of a pixel, or of what is there past the edges, or -1 for
    // nothing.
    private static func place(_ x: Int, _ y: Int, _ width: Int, _ height: Int, _ edge: SVGConvolution.Edge) -> Int {
        var (x, y) = (x, y)
        if x < 0 || y < 0 || x >= width || y >= height {
            switch edge {
            case .none:
                return -1
            case .wrap:
                x = wrapped(x, width)
                y = wrapped(y, height)
            case .duplicate:
                x = max(0, min(width - 1, x))
                y = max(0, min(height - 1, y))
            }
        }
        return y*width + x
    }

    // Returns the index in a row that goes round.
    private static func wrapped(_ i: Int, _ size: Int) -> Int {
        let rest = i % size
        return (rest < 0) ? rest + size : rest
    }

    // Takes each pixel from where the colors of the second input say.
    @inline(never)
    private func displace(_ out: SVGDrawnPlane, _ input: SVGDrawnPlane, _ by: SVGDrawnPlane, _ scale: Double,
            _ channels: [Int]) {
        let width = raster.width
        let height = raster.height
        let alphas = by.alpha
        let (across, down) = (by.channels[channels[0]], by.channels[channels[1]])
        let (alphaX, alphaY) = (channels[0] == 0, channels[1] == 0)
        func move(_ channel: UnsafeMutablePointer<UInt16>, _ alpha: UInt16, _ ofAlpha: Bool, _ i: Int) -> Double {
            var value = 0.0
            if ofAlpha {
                value = Double(alpha) / 65535.0
            } else if alpha > 0 {
                value = min(1.0, Double(channel[i]) / Double(alpha))
            }
            return scale*(value - 0.5)
        }
        let m = toPixels
        let (a0, r0, g0, b0) = (input.channels[0], input.channels[1], input.channels[2], input.channels[3])
        let (a1, r1, g1, b1) = (out.channels[0], out.channels[1], out.channels[2], out.channels[3])
        for i in 0..<out.size {
            let moveX = move(across, alphas[i], alphaX, i)
            let moveY = move(down, alphas[i], alphaY, i)
            let x = i % width + SVGPixelFilter.wholeMove(m.a*moveX + m.c*moveY)
            let y = i / width + SVGPixelFilter.wholeMove(m.b*moveX + m.d*moveY)
            if x < 0 || y < 0 || x >= width || y >= height {
                continue
            }
            let from = y*width + x
            a1[i] = a0[from]
            r1[i] = r0[from]
            g1[i] = g0[from]
            b1[i] = b0[from]
        }
    }

    // Repeats what is in the box.
    @inline(never)
    private func tile(_ out: SVGDrawnPlane, _ input: SVGDrawnPlane, _ box: SVGBox) {
        let width = raster.width
        let height = raster.height
        let w = box.x1 - box.x0
        let h = box.y1 - box.y0
        if !(w > 0.0 && h > 0.0) {
            return
        }
        for i in 0..<out.size {
            var (x, y) = pointOf(i % width, i / width)
            x -= ((x - box.x0)/w).rounded(.down)*w
            y -= ((y - box.y0)/h).rounded(.down)*h
            let (px, py) = toPixels.at(x, y)
            let column = SVGPixelFilter.floored(px)
            let row = SVGPixelFilter.floored(py)
            if column < 0 || row < 0 || column >= width || row >= height {
                continue
            }
            for k in 0..<4 {
                out.channels[k][i] = input.channels[k][row*width + column]
            }
        }
    }

    // Returns the whole number at or below one from -1 to 1e6, or -1 for none.
    @inline(__always)
    private static func floored(_ value: Double) -> Int {
        return (value >= -1.0) ? Int(min(1e6, value).rounded(.down)) : -1
    }

    // Draws what an feImage names: a picture in its box, or an element in the user
    // space.
    @inline(never)
    private func draw(_ image: SVGFilterImage, _ out: SVGDrawnPlane, _ box: SVGBox) {
        if box.isEmpty {
            return
        }
        let w = box.x1 - box.x0
        let h = box.y1 - box.y0
        if let tile = image.tile {
            // Its user space starts at the corner of the subregion, as in a browser
            var place = [1.0, 0.0, 0.0, 1.0, box.x0, box.y0]
            if image.size[0] > 0.0 {
                let fit = SVGReader.fit([0.0, 0.0, image.size[0], image.size[1]], w, h, image.aspect)
                place = [fit[0], 0.0, 0.0, fit[1], box.x0 + fit[2], box.y0 + fit[3]]
            }
            let m = SVGState.multiply(SVGState.multiply(matrix, place), SVGRaster.inverseOf(tile.matrix))
            let scale = abs(m[0]*m[3] - m[1]*m[2]).squareRoot()
            raster.drawApart(out, SVGImage.chosen(tile.paths), m, scale)
            return
        }
        guard let data = image.picture else {
            return
        }
        var across = Double(data.image.pixelWidth)
        var down = Double(data.image.pixelHeight)
        let fit = SVGReader.fit([0.0, 0.0, across, down], w, h, image.aspect)
        across *= fit[0]
        down *= fit[1]
        let placed = SVGState.multiply(element.matrix, [across, 0.0, 0.0, down, box.x0 + fit[2], box.y0 + fit[3]])
        let path = SVGPath()
        path.operations = SVGBox(0.0, 0.0, 1.0, 1.0).operations(placed)
        path.fill = Color.transparent
        path.stroke = Color.transparent
        path.fillAlpha = 1.0
        path.picture = SVGPicture(data, placed)
        raster.drawUnclipped(out, path)
    }
}

/// The formulas of the blend modes, by ISO 32000-1, 11.3.5.
private enum SVGBlending {
    // Returns the color of the source blended with the backdrop.
    static func mixed(_ mode: BlendMode, _ b: SIMD3<Double>, _ s: SIMD3<Double>) -> SIMD3<Double> {
        switch mode {
        case .HUE:
            return withLuminosity(withSaturation(s, saturation(b)), luminosity(b))
        case .SATURATION:
            return withLuminosity(withSaturation(b, saturation(s)), luminosity(b))
        case .COLOR:
            return withLuminosity(s, luminosity(b))
        case .LUMINOSITY:
            return withLuminosity(b, luminosity(s))
        default:
            return SIMD3(channel(mode, b.x, s.x), channel(mode, b.y, s.y), channel(mode, b.z, s.z))
        }
    }

    private static func hard(_ b: Double, _ s: Double) -> Double {
        if s <= 0.5 {
            return b*(2.0*s)
        }
        let s = 2.0*s - 1.0
        return b + s - b*s
    }

    private static func channel(_ mode: BlendMode, _ b: Double, _ s: Double) -> Double {
        switch mode {
        case .MULTIPLY:
            return b*s
        case .SCREEN:
            return b + s - b*s
        case .OVERLAY:
            return hard(s, b)
        case .DARKEN:
            return min(b, s)
        case .LIGHTEN:
            return max(b, s)
        case .COLOR_DODGE:
            if b == 0.0 {
                return 0.0
            }
            return (s >= 1.0) ? 1.0 : min(1.0, b/(1.0 - s))
        case .COLOR_BURN:
            if b >= 1.0 {
                return 1.0
            }
            return (s <= 0.0) ? 0.0 : 1.0 - min(1.0, (1.0 - b)/s)
        case .HARD_LIGHT:
            return hard(b, s)
        case .SOFT_LIGHT:
            if s <= 0.5 {
                return b - (1.0 - 2.0*s)*b*(1.0 - b)
            }
            var d = b.squareRoot()
            if b <= 0.25 {
                d = ((16.0*b - 12.0)*b + 4.0)*b
            }
            return b + (2.0*s - 1.0)*(d - b)
        case .DIFFERENCE:
            return abs(b - s)
        case .EXCLUSION:
            return b + s - 2.0*b*s
        default:
            return s
        }
    }

    private static func luminosity(_ c: SIMD3<Double>) -> Double {
        return 0.3*c.x + 0.59*c.y + 0.11*c.z
    }

    private static func least(_ c: SIMD3<Double>) -> Double {
        return min(c.x, min(c.y, c.z))
    }

    private static func most(_ c: SIMD3<Double>) -> Double {
        return max(c.x, max(c.y, c.z))
    }

    private static func saturation(_ c: SIMD3<Double>) -> Double {
        return most(c) - least(c)
    }

    private static func withLuminosity(_ color: SIMD3<Double>, _ luminosity: Double) -> SIMD3<Double> {
        let d = luminosity - SVGBlending.luminosity(color)
        var c = SIMD3(color.x + d, color.y + d, color.z + d)
        let l = SVGBlending.luminosity(c)
        let least = SVGBlending.least(c)
        let most = SVGBlending.most(c)
        for i in 0..<3 {
            if least < 0.0 {
                c[i] = l + (c[i] - l)*l/(l - least)
            }
            if most > 1.0 {
                c[i] = l + (c[i] - l)*(1.0 - l)/(most - l)
            }
        }
        return c
    }

    private static func withSaturation(_ color: SIMD3<Double>, _ saturation: Double) -> SIMD3<Double> {
        let least = SVGBlending.least(color)
        let all = SVGBlending.saturation(color)
        if !(all > 0.0) {
            return SIMD3()
        }
        return SIMD3((color.x - least)*saturation/all, (color.y - least)*saturation/all,
                (color.z - least)*saturation/all)
    }
}

extension SVGPixelFilter {
    // Blends the first input with the second, under it.
    @inline(never)
    static func blend(_ out: SVGDrawnPlane, _ above: SVGDrawnPlane, _ under: SVGDrawnPlane, _ mode: BlendMode) {
        let one = SVGRaster.ONE
        let (a0, r0, g0, b0) = (above.channels[0], above.channels[1], above.channels[2], above.channels[3])
        let (a1, r1, g1, b1) = (under.channels[0], under.channels[1], under.channels[2], under.channels[3])
        let normal = mode == .NORMAL
        for i in 0..<out.size {
            let a = UInt32(a0[i])
            let b = UInt32(a1[i])
            let rest = one &- a
            if a == 0 || b == 0 || normal {
                for n in 0..<4 {
                    let value = UInt32(above.channels[n][i]) &+ SVGRaster.times(UInt32(under.channels[n][i]), rest)
                    out.channels[n][i] = UInt16(truncatingIfNeeded: min(one, value))
                }
                continue
            }
            let (alphaA, alphaB) = (Double(a), Double(b))
            let source = SIMD3(min(1.0, Double(r0[i])/alphaA), min(1.0, Double(g0[i])/alphaA),
                    min(1.0, Double(b0[i])/alphaA))
            let backdrop = SIMD3(min(1.0, Double(r1[i])/alphaB), min(1.0, Double(g1[i])/alphaB),
                    min(1.0, Double(b1[i])/alphaB))
            let mixed = SVGBlending.mixed(mode, backdrop, source)
            out.alpha[i] = UInt16(truncatingIfNeeded: min(one, a &+ SVGRaster.times(b, rest)))
            let both = SVGRaster.times(a, b)
            for n in 0..<3 {
                let value = SVGRaster.times(UInt32(above.channels[n + 1][i]), one &- b)
                        &+ SVGRaster.times(UInt32(under.channels[n + 1][i]), rest)
                        &+ SVGRaster.times(SVGRaster.fixed(mixed[n]), both)
                out.channels[n + 1][i] = UInt16(truncatingIfNeeded: min(one, value))
            }
        }
    }
}

/// The red, the green and the blue of each pixel of a picture, and their alpha, or
/// nil for one that has none.
final class SVGPictureSamples {
    let colors: [UInt8]
    let alpha: [UInt8]?

    init(_ colors: [UInt8], _ alpha: [UInt8]?) {
        self.colors = colors
        self.alpha = alpha
    }
}

extension SVGRaster {
    // Returns what the filter of the element draws of the paths, in sRGB, or nil for
    // nothing. The bounds are the bounding box of the element, and the region that of
    // the filter, in its user space.
    @inline(never)
    func filtered(_ element: SVGElementFilter, _ paths: [SVGPath], _ bounds: SVGBox,
            _ region: SVGBox) -> SVGDrawnPlane? {
        return SVGPixelFilter(self, element, paths, bounds, region)?.draw()
    }

    // Changes the colors of the plane by the steps.
    @inline(never)
    func recolor(_ plane: SVGDrawnPlane, _ steps: [SVGColorStep]) {
        if plane.channels.count < 4 || !spend(24*Int64(steps.count)*Int64(plane.size)) {
            return
        }
        var known: Int32 = -1
        var made: Int32 = 0
        for i in 0..<plane.size {
            let alpha = UInt32(plane.alpha[i])
            if alpha == 0 {
                continue
            }
            var c: Int32 = 0
            for k in 1..<4 {
                let value = min(255, (UInt32(plane.channels[k][i])*255 + alpha/2) / alpha)
                c = c << 8 | Int32(truncatingIfNeeded: value)
            }
            if c != known {
                known = c
                made = SVGColorStep.recolored(steps, c)
            }
            for k in 1..<4 {
                let value = UInt32(truncatingIfNeeded: made >> Int32(24 - 8*k) & 0xFF)*257
                plane.channels[k][i] = UInt16(truncatingIfNeeded: SVGRaster.times(value, alpha))
            }
        }
    }

    // Returns the pixels of a PNG, a BMP or a WebP, read once, or nil for a JPEG, which is not
    // decoded, and for one that cannot be read.
    @inline(never)
    func samplesOf(_ picture: SVGPictureData) -> SVGPictureSamples? {
        if let samples = image.samples[picture] {
            return samples
        }
        image.samples[picture] = .some(nil)
        let samples = readSamples(picture.image)
        image.samples[picture] = .some(samples)
        return samples
    }

    private func readSamples(_ data: ImageData) -> SVGPictureSamples? {
        let count = data.pixelWidth*data.pixelHeight
        if data.imageType == ImageType.JPG || data.colorSpace == "DeviceCMYK" || !spend(8*Int64(count)) {
            return nil
        }
        var copied = data
        let read = (data.bitsPerComponent < 8 || data.palette != nil) ? SVGRaster.unpacked(data)
                : SVGRecoloring(image, []).pixels(data, &copied)
        guard let colors = read else {
            return nil
        }
        if !copied.alpha.isEmpty {
            guard let (alpha, exact) = try? inflateExact(copied.alpha, count), exact else {
                return nil
            }
            return SVGPictureSamples(colors, alpha)
        }
        guard let mask = data.colorKeyMask else {
            return SVGPictureSamples(colors, nil)
        }
        let levels = (1 << data.bitsPerComponent) - 1
        let alpha = (0..<count).map { i -> UInt8 in
            let gray = Int(colors[3*i])*levels / 255
            return (data.palette != nil || gray != mask[0]) ? 255 : 0
        }
        return SVGPictureSamples(colors, alpha)
    }

    // Returns the colors of a picture of a palette, or of a gray of less than 8 bits.
    private static func unpacked(_ data: ImageData) -> [UInt8]? {
        let (w, h, bits) = (data.pixelWidth, data.pixelHeight, data.bitsPerComponent)
        let row = (w*bits + 7) / 8
        let filtered = (data.decodeColors != 0) ? 1 : 0
        guard var packed = try? inflateExact(data.data, h*(row + filtered)).0,
                packed.count == h*(row + filtered) else {
            return nil
        }
        if filtered != 0 {
            packed = applyPredictor(packed, 15, 1, bits, w)
            if packed.count != h*row {
                return nil
            }
        }
        let most = (1 << bits) - 1
        // The red, the green and the blue of each level
        var levels = [UInt8](repeating: 0, count: 3*(most + 1))
        for value in 0...most {
            for k in 0..<3 {
                if let palette = data.palette {
                    levels[3*value + k] = (3*value + 2 < palette.count) ? palette[3*value + k] : 0
                } else {
                    levels[3*value + k] = UInt8(value*255 / most)
                }
            }
        }
        var colors = [UInt8](repeating: 0, count: 3*w*h)
        colors.withUnsafeMutableBufferPointer { colors in
            packed.withUnsafeBufferPointer { packed in
                levels.withUnsafeBufferPointer { levels in
                    var to = 0
                    for y in 0..<h {
                        for x in 0..<w {
                            let at = x*bits
                            let value = Int(packed[y*row + at/8]) >> (8 - bits - at%8) & most
                            colors[to] = levels[3*value]
                            colors[to + 1] = levels[3*value + 1]
                            colors[to + 2] = levels[3*value + 2]
                            to += 3
                        }
                    }
                }
            }
        }
        return colors
    }
}   // End of SVGPixels.swift
