/**
 * SVGFilter.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// A filter element, or the functions of a filter property: its steps, in their
/// order, the last of which is what is drawn.
final class SVGFilter {
    // The inputs of a step that are not a step before it.
    static let SOURCE_GRAPHIC = -1
    static let SOURCE_ALPHA = -2

    // The most steps of a filter, and the most layers, that are drawn: of a filter
    // with more, the element is drawn as it is.
    static let MAX_STEPS = 64

    // A filter property, and what else its functions depend on.
    struct FunctionsKey: Hashable {
        let value: [UInt8]
        let color: Int32
        let colorAlpha: Float
        let fontSize: Float
    }
    static let MAX_LAYERS = 16

    /// A primitive of a filter.
    struct Step {
        var name = ""
        var inputs: [Int]       // Each a step before it or one of the sources
        var x = 0.0
        var y = 0.0
        var color: Int32 = Color.black
        var alpha = 1.0
        var linear = false      // color-interpolation-filters="linearRGB", as it is unless given
        var operation = ""
        var blend = BlendMode.NORMAL    // Of feBlend
        var k = [0.0, 0.0, 0.0, 0.0]
        var matrix: [Double]?   // Of feColorMatrix and feComponentTransfer, or nil for one that is not drawn
        var recolor: SVGColorStep?  // What it does to the colors, or nil for nothing
        var pixels = SVGPixelStep()

        init(inputs: [Int]) {
            self.inputs = inputs
        }
    }

    var steps = [Step]()
    var userSpace = false       // filterUnits="userSpaceOnUse"
    var fontSize: Float = 0.0   // Of the filter element, when its x, y, width or height is in its units
    var inBox = false           // primitiveUnits="objectBoundingBox"
    var exact = false           // It is drawn as pixels whatever its layers are
    var blends = false          // A feBlend of it has a mode that is not normal
    var unbounded = false       // Functions, which have no x, y, width and height
    var x = ""
    var y = ""
    var width = ""
    var height = ""

    /// The channels of sRGB, 0 to 255, in linear RGB, 0 to 65535.
    static let linearized: [UInt32] = (0..<256).map { i in
        var c = Double(i) / 255.0
        if c <= 0.04045 {
            c /= 12.92
        } else {
            c = pow((c + 0.055)/1.055, 2.4)
        }
        return UInt32((c*65535.0 + 0.5).rounded(.down))
    }

    /// Returns the channel of sRGB closest to that of linear RGB, by the table of
    /// linearized.
    @inline(__always)
    static func fromLinear(_ value: UInt32, _ linearized: UnsafePointer<UInt32>) -> UInt32 {
        var low = 0
        var high = 255
        while low < high {
            let middle = (low &+ high) >> 1
            if linearized[middle] &+ linearized[middle &+ 1] < 2 &* value {
                low = middle &+ 1
            } else {
                high = middle
            }
        }
        return UInt32(truncatingIfNeeded: low)
    }

    // Returns the flood-color, black unless given, and its opacity.
    static func floodColor(_ properties: [String: String]) -> (Int32, Double) {
        let state = SVGState()
        state.setProperty("fill", properties["flood-color"] ?? "")
        var alpha = Double(state.fillAlpha)
        if let opacity = SVGState.parseOpacity(properties["flood-opacity"] ?? "") {
            alpha *= Double(opacity)
        }
        if state.fill == Color.transparent {
            return (Color.black, 0.0)
        }
        return (state.fill, alpha)
    }

    // Returns the one or two numbers of a stdDeviation or a radius, those given for
    // none, and 0 for one below it.
    static func pair(_ value: String, _ given: Double) -> (Double, Double) {
        guard let numbers = SVGState.parseNumbers(value), let x = numbers.first, numbers.count <= 2 else {
            return (given, given)
        }
        let y = (numbers.count > 1) ? numbers[1] : x
        return (x >= 0.0 && y >= 0.0 && x.isFinite && y.isFinite) ? (x, y) : (0.0, 0.0)
    }

    // Returns the matrix of an feColorMatrix, or nil for one that makes an alpha of
    // the colors, or that it cannot read.
    static func colorMatrix(_ kind: String, _ values: String) -> [Double]? {
        if values.utf8.count > 2000 {
            return nil
        }
        let numbers = SVGState.parseNumbers(values)
        switch kind {
        case "luminanceToAlpha":
            return nil
        case "saturate", "hueRotate":
            var value = (kind == "hueRotate") ? 0.0 : 1.0
            if !SVGState.trimSpace(values).isEmpty {
                guard let numbers = numbers, numbers.count == 1, abs(numbers[0]) <= 1e6 else {
                    return nil
                }
                value = numbers[0]
            }
            return (kind == "hueRotate") ? SVGColorStep.hueRotation(value)
                    : SVGColorStep.saturation(value, 0.213, 0.072)
        default:
            break       // One that is none is a matrix
        }
        guard let matrix = numbers, matrix.count == 20,
              matrix.allSatisfy({ abs($0) <= 1e6 }) else {
            return nil
        }
        return matrix
    }

    // The matrix that changes nothing, but for the alpha, which it multiplies.
    static func alphaMatrix(_ alpha: Double) -> [Double] {
        return [1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, alpha, 0]
    }

    // Returns what an feComponentTransfer does as the matrix of an feColorMatrix,
    // its functions that are not straight lines left out: those of the colors are
    // in SVGColorStep.transferTables, and one of the alpha is not drawn.
    static func transferMatrix(_ node: PDFjetXMLNode) -> [Double] {
        var matrix = alphaMatrix(1.0)
        for child in node.getChildren() {
            guard let row = ["feFuncR", "feFuncG", "feFuncB", "feFuncA"].firstIndex(of: child.getLocalName()) else {
                continue
            }
            var slope = 1.0
            var intercept = 0.0
            switch SVGState.trimSpace(child.getAttribute("type") ?? "") {
            case "linear":
                slope = SVGState.parseDouble(SVGReader.short(child.getAttribute("slope") ?? "")) ?? slope
                intercept = SVGState.parseDouble(SVGReader.short(child.getAttribute("intercept") ?? "")) ?? intercept
            case "table":
                if let v = SVGState.parseNumbers(SVGReader.short(child.getAttribute("tableValues") ?? "")),
                        v.count == 2 {
                    slope = v[1] - v[0]
                    intercept = v[0]
                }
            default:
                break
            }
            if abs(slope) <= 1e6 && abs(intercept) <= 1e6 {
                matrix[6*row] = slope
                matrix[5*row + 4] = intercept
            }
        }
        return matrix
    }

    // Returns the filter of the functions of a filter property, or nil for none, or
    // when it cannot read one of them.
    static func functions(_ state: SVGState) -> SVGFilter? {
        let filter = SVGFilter()
        filter.unbounded = true
        var text = Array(SVGState.toLower(state.filter).utf8)[...]
        while filter.steps.count < MAX_STEPS, let open = text.firstIndex(of: UInt8(ascii: "(")) {
            let name = SVGState.trimSpace(String(decoding: text[..<open], as: UTF8.self))
            var depth = 1
            var end = open + 1
            while end < text.endIndex && depth > 0 {
                if text[end] == UInt8(ascii: "(") {
                    depth += 1
                } else if text[end] == UInt8(ascii: ")") {
                    depth -= 1
                }
                end += 1
            }
            if depth > 0 {
                break
            }
            let value = SVGState.trimSpace(SVGReader.short(
                    String(decoding: text[(open + 1)..<(end - 1)], as: UTF8.self)))
            text = text[end...]
            guard var step = function(name, value, filter.steps.count - 1, state) else {
                return nil
            }
            step.pixels.matrix = step.matrix
            filter.steps.append(step)
        }
        return filter.steps.isEmpty ? nil : filter
    }

    // Returns the step of a function, or nil for one that it cannot read.
    private static func function(_ name: String, _ value: String, _ input: Int, _ state: SVGState) -> Step? {
        var step = Step(inputs: [input])
        switch name {
        case "blur":
            step.name = "feGaussianBlur"
            let length = SVGReader.textLength(value, state)
            if length > 0.0 {
                step.x = length
                step.y = length
            }
        case "drop-shadow":
            var lengths = [Double]()
            var paint = [String]()
            for part in shadowParts(value) {
                let length = SVGReader.textLength(part, state)
                if !length.isNaN {
                    lengths.append(length)
                } else {
                    paint.append(part)
                }
            }
            if lengths.count < 2 || lengths.count > 3 || paint.count > 1 {
                return nil
            }
            step.name = "feDropShadow"
            step.x = lengths[0]
            step.y = lengths[1]
            if lengths.count == 3 {
                step.k[0] = SVGState.goMax(lengths[2], 0.0)
                step.k[1] = step.k[0]
            }
            step.color = state.color
            step.alpha = Double(state.colorAlpha)
            if let color = paint.first, color != "currentcolor" {
                (step.color, step.alpha) = floodColor(["flood-color": color])
            }
        case "opacity":
            guard let opacity = SVGState.parseOpacity(value) else {
                return nil
            }
            step.name = "feColorMatrix"
            step.matrix = alphaMatrix(Double(opacity))
        default:
            guard let matrix = SVGColorStep.function(name, value) else {
                return nil
            }
            step.name = "feColorMatrix"
            step.matrix = matrix
            step.recolor = SVGColorStep(matrix, nil, false)
        }
        return step
    }

    // Returns the parts of a drop-shadow: those between the spaces that are not in
    // the parentheses of a color.
    private static func shadowParts(_ value: String) -> [String] {
        var parts = [String]()
        var part = String.UnicodeScalarView()
        var depth = 0
        for ch in value.unicodeScalars {
            if depth == 0 && (ch == " " || ch == "\t" || ch == "\n" || ch == "\r") {
                if !part.isEmpty {
                    parts.append(String(part))
                    part = String.UnicodeScalarView()
                }
                continue
            }
            part.append(ch)
            if ch == "(" {
                depth += 1
            } else if ch == ")" {
                depth -= 1
            }
        }
        if !part.isEmpty {
            parts.append(String(part))
        }
        return parts
    }
}

/// How the alpha of a layer is made from that of the element, or, of a layer in
/// the colors of the element, all of its channels.
final class SVGPlane: Hashable {
    enum Kind {
        case source         // The element
        case flood          // The filter's box, whole
        case offset         // a, moved
        case blur           // a, blurred
        case spread         // a, grown, or with k[0] shrunk
        case scale          // k[0] times a plus k[1], from 0 to 1
        case inside         // a where b is
        case outside        // a where b is not
        case arithmetic     // k[0]ab + k[1]a + k[2]b + k[3]
    }

    let kind: Kind
    let a: SVGPlane?
    let b: SVGPlane?
    let x: Double           // How far it is moved, blurred or spread, in the user space
    let y: Double
    let k: [Double]
    let linear: Bool

    // Reports whether the region of the filter, whose edges are seen once it is
    // moved or blurred, is in the plane.
    var isFlooded: Bool {
        var next: SVGPlane? = self
        while let plane = next {
            switch plane.kind {
            case .scale where plane.k[0] == 0.0:
                return plane.k[1] > 0.0
            case .scale where plane.k[1] > 0.0, .arithmetic where plane.k[3] > 0.0, .flood:
                return true
            case .inside:
                return false
            default:
                next = plane.a
            }
        }
        return false
    }

    init(_ kind: Kind, _ a: SVGPlane? = nil, _ b: SVGPlane? = nil, x: Double = 0.0, y: Double = 0.0,
            k: [Double] = [], linear: Bool = false) {
        self.kind = kind
        self.a = a
        self.b = b
        self.x = x
        self.y = y
        self.k = k
        self.linear = linear
    }

    static func == (a: SVGPlane, b: SVGPlane) -> Bool {
        return a === b
    }

    func hash(into hasher: inout Hasher) {
        hasher.combine(ObjectIdentifier(self))
    }

    // Returns the plane moved, itself when it is not.
    func moved(_ x: Double, _ y: Double) -> SVGPlane {
        if x == 0.0 && y == 0.0 || kind == .flood {
            return self
        }
        return SVGPlane(.offset, self, x: x, y: y)
    }

    // Returns the plane blurred, itself when it is not.
    func blurred(_ x: Double, _ y: Double, _ linear: Bool) -> SVGPlane {
        if x == 0.0 && y == 0.0 || kind == .flood {
            return self
        }
        return SVGPlane(.blur, self, x: x, y: y, linear: linear)
    }

    // Returns the plane times k plus c, itself when that is the same.
    func scaled(_ k: Double, _ c: Double) -> SVGPlane {
        if k == 1.0 && c == 0.0 {
            return self
        }
        return SVGPlane(.scale, self, k: [k, c])
    }

    // Returns the plane with what cuts it to another, or out of it, done last,
    // where a faint one is made fainter after that: the shape of the element then
    // cuts it as sharply as a path is drawn.
    func ordered() -> SVGPlane {
        if kind != .scale || k[1] != 0.0 || !(k[0] >= 0.0 && k[0] <= 1.0) {
            return self
        }
        let cut = a!.ordered()
        if cut.kind != .inside && cut.kind != .outside {
            return self
        }
        return SVGPlane(cut.kind, cut.a!.scaled(k[0], 0.0), cut.b)
    }

    // Returns the plane as the shape of the element moved and faded, which needs
    // no picture, or nil for another.
    func sharp(_ opaque: Bool) -> (dx: Double, dy: Double, alpha: Double)? {
        switch kind {
        case .source:
            return (0.0, 0.0, 1.0)
        case .offset:
            guard let shape = a!.sharp(opaque) else {
                return nil
            }
            return (shape.dx + x, shape.dy + y, shape.alpha)
        case .scale:
            guard k[1] == 0.0 && k[0] >= 0.0 && (k[0] <= 1.0 || opaque), let shape = a!.sharp(opaque) else {
                return nil
            }
            return (shape.dx, shape.dy, SVGState.goMin(1.0, shape.alpha*k[0]))
        default:
            return nil
        }
    }

    // Returns the planes that this one is made of, each once and after those it is
    // made of itself, and this one last. Not by calls, as they can be hundreds
    // deep, and the stack of a thread small.
    func parts() -> [SVGPlane] {
        var parts = [SVGPlane]()
        var found = Set<SVGPlane>()
        var waiting = [(plane: self, made: false)]
        while let (plane, made) = waiting.popLast() {
            if made {
                parts.append(plane)
            } else if found.insert(plane).inserted {
                waiting.append((plane, true))
                if let b = plane.b {
                    waiting.append((b, false))
                }
                if let a = plane.a {
                    waiting.append((a, false))
                }
            }
        }
        return parts
    }
}

/// A part of what a filter draws, the first at the bottom: the element, in its
/// colors, or its shape in one color.
struct SVGLayer {
    var plane: SVGPlane
    var graphic = false             // In the colors of the element
    var recolor = [SVGColorStep]()  // What is done to these
    var color: Int32 = Color.black
    var blend = BlendMode.NORMAL    // How it is mixed with the layers under it
    var unknown = false             // In colors that are not known: it is not drawn, but its shape may be

    // Returns the alpha of the layers together, or nil for none.
    static func shape(_ layers: ArraySlice<SVGLayer>) -> SVGPlane? {
        var shape: SVGPlane?
        for layer in layers {
            if let under = shape {
                if under !== layer.plane {
                    // One over the other: a + b - ab
                    shape = SVGPlane(.arithmetic, layer.plane, under, k: [-1.0, 1.0, 1.0, 0.0])
                }
            } else {
                shape = layer.plane
            }
        }
        return shape
    }

    // Reports whether the region of the filter is in one of the layers.
    static func hasFlood(_ layers: [SVGLayer]) -> Bool {
        return layers.contains { $0.plane.isFlooded }
    }

    // Reports whether the layers are the element as it is, or one made like it,
    // whose edges alone are mixed with what is under them.
    static func isSolid(_ layers: [SVGLayer]) -> Bool {
        return layers.allSatisfy { $0.graphic && ($0.plane.kind == .source || $0.plane.kind == .offset) }
    }

    // Returns the layers with their planes changed.
    static func each(_ layers: [SVGLayer], _ change: (SVGPlane) -> SVGPlane) -> [SVGLayer] {
        return layers.map { layer in
            var layer = layer
            layer.plane = change(layer.plane)
            return layer
        }
    }

    // Returns the layer with its color, and its alpha, by the matrix of an
    // feColorMatrix. The colors of the element itself are changed as it is drawn,
    // but for a matrix that makes them all one.
    func recolored(_ m: [Double], _ linear: Bool, _ recolor: SVGColorStep?) -> SVGLayer {
        var layer = self
        var one = recolor?.tables == nil
        for row in 0..<3 {
            one = one && m[5*row] == 0.0 && m[5*row + 1] == 0.0 && m[5*row + 2] == 0.0 && m[5*row + 3] == 0.0
        }
        if (graphic || unknown) && !one {
            if graphic, let recolor = recolor {
                layer.recolor.append(recolor)
            }
            layer.plane = plane.scaled(m[18], m[19])
            return layer
        }
        if one {
            layer.blend = .NORMAL   // The same color as what is under it
        }
        if graphic || unknown {
            // The alpha is that of the element, whatever its colors
            layer.graphic = false
            layer.unknown = false
            layer.recolor = []
            layer.plane = plane.scaled(m[18], m[19])
        } else {
            let red = SVGColorStep.channel(Int(color >> 16 & 0xFF), linear)
            let green = SVGColorStep.channel(Int(color >> 8 & 0xFF), linear)
            let blue = SVGColorStep.channel(Int(color & 0xFF), linear)
            layer.plane = plane.scaled(m[18], m[15]*red + m[16]*green + m[17]*blue + m[19])
        }
        if one {
            layer.color = 0
            for row in 0..<3 {
                layer.color = layer.color << 8 | Int32(SVGColorStep.channel(of: m[5*row + 4], linear))
            }
        } else if let recolor = recolor {
            layer.color = recolor.of(layer.color)
        }
        return layer
    }
}

/// What a filter draws of an element, as layers.
struct SVGLayers {
    var drawn = [SVGLayer]()
    var exact = false   // They are what the filter draws, and not only like it
    var mixes = false   // Their colors are mixed in linear RGB, which a PDF does not
    var ok = false      // False for a filter that is not drawn, whose element is drawn as it is
}

/// The layers of the steps of a filter, made one step after the other.
private struct SVGLayerMaker {
    let source = SVGPlane(.source)
    let flood = SVGPlane(.flood)
    let opaque: Bool
    var results = [[SVGLayer]]()
    var exact: Bool
    var mixes = false
    var partly = false      // Something of it is not drawn

    init(_ exact: Bool, _ opaque: Bool) {
        self.exact = exact
        self.opaque = opaque
    }

    func of(_ input: Int) -> [SVGLayer] {
        switch input {
        case SVGFilter.SOURCE_GRAPHIC:
            return [SVGLayer(plane: source, graphic: true)]
        case SVGFilter.SOURCE_ALPHA:
            return [SVGLayer(plane: source)]
        default:
            return results[input]
        }
    }

    // Returns what a step draws, of its x and y in the user space.
    mutating func layers(_ step: SVGFilter.Step, _ scaleX: Double, _ scaleY: Double, _ alone: Bool) -> [SVGLayer] {
        let below = !step.inputs.isEmpty ? of(step.inputs[0]) : []
        let second = (step.inputs.count > 1) ? of(step.inputs[1]) : []
        let x = step.x*scaleX
        let y = step.y*scaleY
        exact = exact && !step.pixels.given
        switch step.name {
        case "feOffset":
            exact = exact && !SVGLayer.hasFlood(below)
            return SVGLayer.each(below) { $0.moved(x, y) }
        case "feGaussianBlur":
            exact = exact && !SVGLayer.hasFlood(below) && below.count < 2
            return SVGLayer.each(below) { $0.blurred(x, y, step.linear) }
        case "feMorphology":
            if x == 0.0 && y == 0.0 {
                return below    // It does nothing
            }
            exact = exact && !SVGLayer.hasFlood(below)
            let shrink = (step.operation == "dilate") ? 0.0 : 1.0
            return SVGLayer.each(below) { SVGPlane(.spread, $0, x: x, y: y, k: [shrink]) }
        case "feFlood":
            exact = exact && !alone
            return (step.alpha > 0.0) ? [SVGLayer(plane: flood.scaled(step.alpha, 0.0), color: step.color)] : []
        case "feDropShadow":
            guard var shape = SVGLayer.shape(below[...]) else {
                return below
            }
            shape = shape.blurred(step.k[0]*scaleX, step.k[1]*scaleY, false).moved(x, y)
            mixes = mixes || step.linear && !opaque
            return [SVGLayer(plane: shape.scaled(step.alpha, 0.0), color: step.color)] + below
        case "feMerge":
            var result = [SVGLayer]()
            for input in step.inputs {
                let over = of(input)
                mixes = mixes || !result.isEmpty && step.linear && !(opaque && SVGLayer.isSolid(over))
                result += over
                if result.count > SVGFilter.MAX_LAYERS {
                    break       // Drawn as pixels
                }
            }
            return result
        case "feBlend":
            var result = second + below
            mixes = mixes || !second.isEmpty && step.linear
                    && !(step.blend == .NORMAL && opaque && SVGLayer.isSolid(below))
            if step.blend != .NORMAL {
                // The input is blended as one, not each of its layers
                exact = exact && below.count < 2 && (below.isEmpty || below[0].blend == .NORMAL)
                for k in second.count..<result.count where result[k].blend == .NORMAL {
                    result[k].blend = step.blend
                }
            }
            return result
        case "feColorMatrix", "feComponentTransfer":
            return recolored(step, below)
        case "feComposite":
            return composite(step, below, second)
        case "feDisplacementMap", "feConvolveMatrix":
            partly = true       // What they change is drawn as it is
            return below
        default:
            partly = true
            return []
        }
    }

    // Returns what an feColorMatrix or an feComponentTransfer draws of its input.
    private mutating func recolored(_ step: SVGFilter.Step, _ below: [SVGLayer]) -> [SVGLayer] {
        guard let matrix = step.matrix else {
            partly = true
            return below
        }
        var result = [SVGLayer]()
        for (k, layer) in below.enumerated() {
            var layer = layer
            if layer.graphic && (matrix[15] != 0.0 || matrix[16] != 0.0 || matrix[17] != 0.0) {
                exact = false
            }
            if let transfer = step.pixels.transfer, let alpha = transfer[0], alpha.kind != .line {
                exact = false
            }
            // What is under another layer does not show through it once it fades
            if matrix[18] > 0.0 && matrix[18] < 1.0, let above = SVGLayer.shape(below[(k + 1)...]) {
                layer.plane = SVGPlane(.outside, layer.plane, above)
            }
            result.append(layer.recolored(matrix, step.linear, step.recolor))
        }
        return result
    }

    // Returns what an feComposite draws of its first and its second input.
    private mutating func composite(_ step: SVGFilter.Step, _ first: [SVGLayer],
            _ second: [SVGLayer]) -> [SVGLayer] {
        let shape = SVGLayer.shape(first[...])
        let shape2 = SVGLayer.shape(second[...])
        exact = exact && first.count < 2 && (step.operation != "xor" || second.count < 2)
        func with(_ kind: SVGPlane.Kind, _ layers: [SVGLayer], _ shape: SVGPlane?) -> [SVGLayer] {
            guard let shape = shape else {
                return (kind == .inside) ? [] : layers
            }
            return SVGLayer.each(layers) { SVGPlane(kind, $0, shape) }
        }
        switch step.operation {
        case "in":
            return with(.inside, first, shape2)
        case "out":
            return with(.outside, first, shape2)
        case "atop":
            mixes = mixes || !second.isEmpty && step.linear && !(opaque && SVGLayer.isSolid(first))
            return second + with(.inside, first, shape2)
        case "xor":
            return with(.outside, second, shape) + with(.outside, first, shape2)
        case "lighter":
            exact = false
            return first
        case "arithmetic":
            let empty = flood.scaled(0.0, 0.0)
            let a = shape ?? empty
            let b = shape2 ?? empty
            if step.k == [0.0, -1.0, 1.0, 0.0] {
                // An inner shadow: where the second is and the first is not
                return [SVGLayer(plane: SVGPlane(.inside, a.scaled(-1.0, 1.0), b), unknown: true)]
            }
            return [SVGLayer(plane: SVGPlane(.arithmetic, a, b, k: step.k), unknown: true)]
        default:
            mixes = mixes || !second.isEmpty && step.linear && !(opaque && SVGLayer.isSolid(first))
            return second + first
        }
    }
}

extension SVGFilter {
    /// Returns what the filter, of a step or more, draws of an element whose
    /// bounding box is of the width and height. opaque is for an element that
    /// nothing shows through.
    @inline(never)
    func layers(_ width: Double, _ height: Double, _ opaque: Bool) -> SVGLayers {
        var maker = SVGLayerMaker(!exact, opaque)
        for step in steps {
            let result = maker.layers(step, inBox ? width : 1.0, inBox ? height : 1.0, steps.count == 1)
            if result.count > SVGFilter.MAX_LAYERS {
                return SVGLayers(ok: exact)
            }
            maker.results.append(result)
        }
        var layers = SVGLayers()
        var graphic = false
        for var layer in maker.results[steps.count - 1] {
            if layer.unknown {
                maker.partly = true
                continue
            }
            graphic = graphic || layer.graphic
            layer.plane = layer.plane.ordered()
            layers.drawn.append(layer)
        }
        layers.exact = maker.exact && !maker.partly
        layers.mixes = maker.mixes
        layers.ok = graphic || !maker.partly
        return layers
    }

    static func attribute(_ node: PDFjetXMLNode, _ name: String) -> String {
        return SVGState.trimSpace(SVGReader.short(node.getAttribute(name) ?? ""))
    }

    // Reads a step: last is the step before it, or the element itself, and named
    // the steps that have a name.
    fileprivate static func readStep(_ node: PDFjetXMLNode, _ properties: [String: String], _ last: Int,
            _ named: [[UInt8]: Int]) -> Step {
        func input(_ node: PDFjetXMLNode, _ name: String) -> Int {
            let value = attribute(node, name)
            switch value {
            case "SourceGraphic":
                return SOURCE_GRAPHIC
            case "SourceAlpha":
                return SOURCE_ALPHA
            default:
                return named[Array(value.utf8)] ?? last
            }
        }
        func number(_ name: String, _ given: Double) -> Double {
            guard let value = SVGState.parseDouble(attribute(node, name)), abs(value) <= 1e6 else {
                return given
            }
            return value
        }
        var step = Step(inputs: [input(node, "in")])
        step.name = node.getLocalName()
        switch step.name {
        case "feFlood":
            step.inputs = []
            (step.color, step.alpha) = floodColor(properties)
        case "feTurbulence", "feImage":
            step.inputs = []
        case "feDropShadow":
            (step.color, step.alpha) = floodColor(properties)
            step.x = number("dx", 2.0)
            step.y = number("dy", 2.0)
            (step.k[0], step.k[1]) = pair(attribute(node, "stdDeviation"), 2.0)
        case "feGaussianBlur":
            (step.x, step.y) = pair(attribute(node, "stdDeviation"), 0.0)
        case "feMorphology":
            (step.x, step.y) = pair(attribute(node, "radius"), 0.0)
            step.operation = attribute(node, "operator")
        case "feOffset":
            step.x = number("dx", 0.0)
            step.y = number("dy", 0.0)
        case "feBlend":
            step.inputs.append(input(node, "in2"))
            step.blend = SVGBlend.mode(attribute(node, "mode")) ?? .NORMAL
        case "feDisplacementMap":
            step.inputs.append(input(node, "in2"))
        case "feComposite":
            step.inputs.append(input(node, "in2"))
            step.operation = attribute(node, "operator")
            step.k = [number("k1", 0.0), number("k2", 0.0), number("k3", 0.0), number("k4", 0.0)]
        case "feMerge":
            step.inputs = []
            for merged in node.getChildren() where merged.getLocalName() == "feMergeNode" {
                step.inputs.append(input(merged, "in"))
            }
        case "feColorMatrix":
            step.matrix = colorMatrix(attribute(node, "type"), node.getAttribute("values") ?? "")
        case "feComponentTransfer":
            step.matrix = transferMatrix(node)
        default:
            break
        }
        return step
    }
}

extension SVGFilter.Step {
    // Reads what an feColorMatrix or an feComponentTransfer does to the colors, once
    // its matrix and whether it is in linear RGB are known.
    fileprivate mutating func readRecolor(_ node: PDFjetXMLNode) {
        guard let matrix = matrix else {
            return
        }
        let tables = (name == "feComponentTransfer") ? SVGColorStep.transferTables(node, matrix, linear) : nil
        recolor = SVGColorStep(matrix, tables, linear)
    }
}

extension SVGReader {
    // Returns the filter of the element whose state it is, read once, or nil for
    // none, or for one that is not there or is not drawn.
    @inline(never)
    func filterOf(_ state: SVGState) throws -> SVGFilter? {
        if state.filter.isEmpty {
            return nil
        }
        let value = Array(state.filter.utf8)
        var id = SVGState.urlId(state.filter)
        let after = value.firstIndex(of: UInt8(ascii: ")")).map { $0 + 1 } ?? 0
        if !SVGState.trimSpace(SVGState.string(value[after...])).isEmpty {
            id = ""     // It is not the only one
        }
        if !id.isEmpty {
            return try filterNamed(Array(id.utf8))
        }
        let key = SVGFilter.FunctionsKey(value: value, color: state.color,
                colorAlpha: state.colorAlpha, fontSize: state.fontSize)
        if let filter = functions[key] {
            return filter
        }
        let filter = SVGReader.namesFilter(state.filter) ? try filterList(state) : SVGFilter.functions(state)
        functions[key] = .some(filter)
        return filter
    }

    private static func namesFilter(_ value: String) -> Bool {
        return SVGState.toLower(value).contains("url(")
    }

    // Returns the filter element of the id, read once, or nil for one that is not
    // there or is not drawn.
    private func filterNamed(_ id: [UInt8]) throws -> SVGFilter? {
        if let filter = filters[id] {
            return filter
        }
        filters[id] = .some(nil)        // It may name an element that has it
        var filter: SVGFilter?
        if let node = ids[id], node.getLocalName() == "filter" {
            filter = try readFilter(node)
        }
        filters[id] = .some(filter)
        return filter
    }

    // Returns the filter of a filter property that names filters by their urls among
    // its functions, or several of them: the steps of all, one after the other, or
    // nil when one of them is none.
    @inline(never)
    private func filterList(_ state: SVGState) throws -> SVGFilter? {
        let all = SVGFilter()
        all.unbounded = true
        all.exact = true
        var text = Array(state.filter.utf8)[...]
        let one = state.copy()
        while !SVGState.trimSpace(SVGState.string(text)).isEmpty {
            var depth = 0
            var end = text.startIndex
            while end < text.endIndex {
                end += 1
                if text[end - 1] == UInt8(ascii: "(") {
                    depth += 1
                } else if text[end - 1] == UInt8(ascii: ")") {
                    depth -= 1
                    if depth <= 0 {
                        break
                    }
                }
            }
            one.filter = SVGState.trimSpace(SVGState.string(text[..<end]))
            text = text[end...]
            if depth != 0 {
                return nil      // A parenthesis is not closed, or not opened
            }
            var filter: SVGFilter?
            let id = SVGState.urlId(one.filter)
            if !id.isEmpty {
                filter = try filterNamed(Array(id.utf8))
                if filter == nil {
                    continue    // One that is not there does nothing
                }
            } else if !SVGReader.namesFilter(one.filter) {      // Not in a function
                filter = try filterOf(one)
            }
            guard let filter = filter, all.append(filter) else {
                return nil
            }
        }
        // An empty filter in a list does nothing
        return all.steps.isEmpty ? nil : all
    }

    // Reads a filter element, and returns nil for one with too many steps. One of
    // none draws nothing.
    @inline(never)
    private func readFilter(_ node: PDFjetXMLNode) throws -> SVGFilter? {
        let filter = SVGFilter()
        filter.userSpace = SVGFilter.attribute(node, "filterUnits") == "userSpaceOnUse"
        filter.inBox = SVGFilter.attribute(node, "primitiveUnits") == "objectBoundingBox"
        filter.x = SVGFilter.attribute(node, "x")
        filter.y = SVGFilter.attribute(node, "y")
        filter.width = SVGFilter.attribute(node, "width")
        filter.height = SVGFilter.attribute(node, "height")
        filter.fontSize = try fontSizeOf(node, [filter.x, filter.y, filter.width, filter.height])
        let space = "color-interpolation-filters"
        let given = try properties(node, space, "flood-color", "flood-opacity")
        var named = [[UInt8]: Int]()
        for child in node.getChildren() where SVGState.hasPrefix(child.getLocalName(), "fe") {
            if filter.steps.count == SVGFilter.MAX_STEPS {
                return nil
            }
            var properties = try self.properties(child, space, "flood-color", "flood-opacity")
            for name in ["flood-color", "flood-opacity"] where properties[name] == "inherit" {
                properties[name] = given[name]
            }
            var linear = properties[space] ?? ""
            if linear.isEmpty || linear == "inherit" {
                linear = given[space] ?? ""
            }
            var step = SVGFilter.readStep(child, properties, filter.steps.count - 1, named)
            step.linear = linear != "sRGB"
            step.readRecolor(child)
            filter.blends = filter.blends || step.blend != .NORMAL
            step.pixels = try readPixelStep(child, step)
            filter.steps.append(step)
            let result = SVGFilter.attribute(child, "result")
            if !result.isEmpty {
                named[Array(result.utf8)] = filter.steps.count - 1
            }
        }
        return filter
    }

    // Returns the properties of the names that the element has, by its attributes,
    // the rules for it, and its style.
    func properties(_ node: PDFjetXMLNode, _ names: String...) throws -> [String: String] {
        let declarations = try stopDeclarations(node)
        var properties = [String: String]()
        for name in names {
            if let value = node.getAttribute(name) {
                properties[name] = SVGState.trimSpace(value)
            }
            for declaration in declarations where declaration.name == name {
                properties[name] = declaration.value
            }
            if name == "flood-color" {
                properties[name] = try colorOf(node, properties[name] ?? "")
            } else if let value = properties[name] {
                properties[name] = try valueOf(node, value)
            }
        }
        return properties
    }
}

extension SVGFilter {
    // Adds the steps of a filter of a list after those there, and returns false when
    // they are too many.
    fileprivate func append(_ filter: SVGFilter) -> Bool {
        let before = steps.count
        if before + filter.steps.count + 1 > SVGFilter.MAX_STEPS {
            return false
        }
        var shape = SVGFilter.SOURCE_ALPHA
        if before > 0 && !filter.unbounded {    // The alpha of what the one before draws
            shape = before
            var step = Step(inputs: [before - 1])
            step.name = "feColorMatrix"
            step.matrix = [Double](repeating: 0.0, count: 20)
            step.matrix![18] = 1.0
            step.pixels.matrix = step.matrix
            steps.append(step)
        }
        let first = steps.count
        for var step in filter.steps {
            step.inputs = step.inputs.map { input in
                if input >= 0 {
                    return first + input
                } else if input == SVGFilter.SOURCE_ALPHA {
                    return shape
                }
                return (before > 0) ? before - 1 : input
            }
            if !filter.unbounded {
                step.pixels.region = filter
            }
            steps.append(step)
        }
        return true
    }
}   // End of SVGFilter.swift
