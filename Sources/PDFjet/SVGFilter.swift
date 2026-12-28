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
    static let NO_SOURCE = -3   // Nothing, as of a step that is not drawn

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

        init(inputs: [Int]) {
            self.inputs = inputs
        }
    }

    var steps = [Step]()
    var userSpace = false       // filterUnits="userSpaceOnUse"
    var inBox = false           // primitiveUnits="objectBoundingBox"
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
    static func floodColor(_ properties: [String: String]) throws -> (Int32, Double) {
        var state = SVGState()
        if let color = properties["flood-color"], !color.isEmpty {
            try state.setProperty("fill", color)
        }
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
        guard let numbers = SVGState.parseNumbers(value), let x = numbers.first else {
            return (given, given)
        }
        let y = (numbers.count > 1) ? numbers[1] : x
        return (x >= 0.0 && y >= 0.0) ? (x, y) : (0.0, 0.0)
    }

    // Returns the matrix of an feColorMatrix, or nil for one that makes an alpha of
    // the colors, or that it cannot read.
    static func colorMatrix(_ kind: String, _ values: String) -> [Double]? {
        if values.utf8.count > 2000 {
            return nil
        }
        let numbers = SVGState.parseNumbers(values)
        switch kind {
        case "", "matrix":
            break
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
            return nil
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
                slope = SVGState.parseDouble(SVGImage.short(child.getAttribute("slope") ?? "")) ?? slope
                intercept = SVGState.parseDouble(SVGImage.short(child.getAttribute("intercept") ?? "")) ?? intercept
            case "table":
                if let v = SVGState.parseNumbers(SVGImage.short(child.getAttribute("tableValues") ?? "")),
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

    // Returns the filter of the functions of a filter property: one that it cannot
    // read left out, or nil for none.
    static func functions(_ state: SVGState) throws -> SVGFilter? {
        let filter = SVGFilter()
        filter.unbounded = true
        var text = Array(SVGState.toLower(state.filter ?? "").utf8)[...]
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
            let value = SVGState.trimSpace(SVGImage.short(
                    String(decoding: text[(open + 1)..<(end - 1)], as: UTF8.self)))
            text = text[end...]
            if let step = try function(name, value, filter.steps.count - 1, state) {
                filter.steps.append(step)
            }
        }
        return filter.steps.isEmpty ? nil : filter
    }

    // Returns the step of a function, or nil for one that is left out.
    private static func function(_ name: String, _ value: String, _ input: Int, _ state: SVGState) throws -> Step? {
        var step = Step(inputs: [input])
        switch name {
        case "blur":
            step.name = "feGaussianBlur"
            let length = SVGImage.textLength(value, state.fontSize)
            if length > 0.0 {
                step.x = length
                step.y = length
            }
        case "drop-shadow":
            var lengths = [Double]()
            var paint = [String]()
            for part in shadowParts(value) {
                let length = SVGImage.textLength(part, state.fontSize)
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
                (step.color, step.alpha) = try floodColor(["flood-color": color])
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

extension SVGFilter {
    /// Returns what the filter draws of an element whose bounding box is of the
    /// width and height, or nil for a filter that is not drawn, whose element is
    /// drawn as it is.
    func layers(_ width: Double, _ height: Double) -> [SVGLayer]? {
        let source = SVGPlane(.source)
        let flood = SVGPlane(.flood)
        var results = [[SVGLayer]]()
        var partly = false      // Something of it is not drawn
        func of(_ input: Int) -> [SVGLayer] {
            switch input {
            case SVGFilter.SOURCE_GRAPHIC:
                return [SVGLayer(plane: source, graphic: true)]
            case SVGFilter.SOURCE_ALPHA:
                return [SVGLayer(plane: source)]
            case SVGFilter.NO_SOURCE:
                return []
            default:
                return results[input]
            }
        }
        let scaleX = inBox ? width : 1.0
        let scaleY = inBox ? height : 1.0
        for step in steps {
            let below = !step.inputs.isEmpty ? of(step.inputs[0]) : []
            let x = step.x*scaleX
            let y = step.y*scaleY
            var result = below
            switch step.name {
            case "feOffset":
                result = SVGLayer.each(below) { $0.moved(x, y) }
            case "feGaussianBlur":
                result = SVGLayer.each(below) { $0.blurred(x, y, step.linear) }
            case "feMorphology":
                if x == 0.0 && y == 0.0 {
                    break       // It does nothing
                }
                let shrink = (step.operation == "dilate") ? 0.0 : 1.0
                result = SVGLayer.each(below) { SVGPlane(.spread, $0, x: x, y: y, k: [shrink]) }
            case "feFlood":
                result = [SVGLayer(plane: flood.scaled(step.alpha, 0.0), color: step.color)]
            case "feDropShadow":
                result = []
                if var shape = SVGLayer.shape(below[...]) {
                    shape = shape.blurred(step.k[0]*scaleX, step.k[1]*scaleY, false).moved(x, y)
                    result = [SVGLayer(plane: shape.scaled(step.alpha, 0.0), color: step.color)]
                }
                result += below
            case "feMerge":
                result = step.inputs.flatMap(of)
            case "feBlend":
                let under = of(step.inputs[1])
                result = under + below
                if step.blend != .NORMAL {
                    for k in under.count..<result.count where result[k].blend == .NORMAL {
                        result[k].blend = step.blend
                    }
                }
            case "feColorMatrix", "feComponentTransfer":
                guard let matrix = step.matrix else {
                    partly = true
                    break
                }
                result = below.enumerated().map { (k, layer) in
                    var layer = layer
                    // What is under another layer does not show through it once it fades
                    if matrix[18] > 0.0 && matrix[18] < 1.0, let above = SVGLayer.shape(below[(k + 1)...]) {
                        layer.plane = SVGPlane(.outside, layer.plane, above)
                    }
                    return layer.recolored(matrix, step.linear, step.recolor)
                }
            case "feComposite":
                result = composite(step, below, of(step.inputs[1]), flood)
            case "feDisplacementMap", "feConvolveMatrix":
                partly = true   // What they change is drawn as it is
            default:
                partly = true
                result = []
            }
            if result.count > SVGFilter.MAX_LAYERS {
                return nil
            }
            results.append(result)
        }
        var drawn = [SVGLayer]()
        var graphic = false
        for var layer in results[results.count - 1] {
            if layer.unknown {
                partly = true
                continue
            }
            graphic = graphic || layer.graphic
            layer.plane = layer.plane.ordered()
            drawn.append(layer)
        }
        return (graphic || !partly) ? drawn : nil
    }

    // Returns what an feComposite draws of its first and its second input.
    private func composite(_ step: Step, _ first: [SVGLayer], _ second: [SVGLayer], _ flood: SVGPlane) -> [SVGLayer] {
        let shape = SVGLayer.shape(first[...])
        let shape2 = SVGLayer.shape(second[...])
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
            return second + with(.inside, first, shape2)
        case "xor":
            return with(.outside, second, shape) + with(.outside, first, shape2)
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
            return second + first
        }
    }
}

extension SVGImage {
    // Returns the filter of the element whose state it is, read once, or nil for
    // none, or for one that is not there or is not drawn.
    func filterOf(_ state: SVGState) throws -> SVGFilter? {
        guard let id = SVGState.urlId(state.filter ?? "").map({ Array($0.utf8) }) else {
            guard let value = state.filter, !value.isEmpty else {
                return nil
            }
            let key = SVGFilter.FunctionsKey(value: Array(value.utf8), color: state.color,
                    colorAlpha: state.colorAlpha, fontSize: state.fontSize)
            if let filter = functions[key] {
                return filter
            }
            let filter = try SVGFilter.functions(state)
            functions[key] = .some(filter)
            return filter
        }
        if let filter = filters[id] {
            return filter
        }
        var filter: SVGFilter?
        if let node = ids[id], node.getLocalName() == "filter" {
            filter = try readFilter(node)
        }
        filters[id] = .some(filter)
        return filter
    }

    // Reads a filter element, and returns nil for one with no steps or with too
    // many.
    private func readFilter(_ node: PDFjetXMLNode) throws -> SVGFilter? {
        let filter = SVGFilter()
        filter.userSpace = SVGFilter.attribute(node, "filterUnits") == "userSpaceOnUse"
        filter.inBox = SVGFilter.attribute(node, "primitiveUnits") == "objectBoundingBox"
        filter.x = SVGFilter.attribute(node, "x")
        filter.y = SVGFilter.attribute(node, "y")
        filter.width = SVGFilter.attribute(node, "width")
        filter.height = SVGFilter.attribute(node, "height")
        let space = "color-interpolation-filters"
        let given = try properties(node, [space])[space] ?? ""
        var named = [[UInt8]: Int]()
        for child in node.getChildren() where SVGState.hasPrefix(child.getLocalName(), "fe") {
            if filter.steps.count == SVGFilter.MAX_STEPS {
                return nil
            }
            let properties = try self.properties(child, [space, "flood-color", "flood-opacity"])
            var linear = properties[space] ?? ""
            if linear.isEmpty || linear == "inherit" {
                linear = given
            }
            var step = try SVGFilter.readStep(child, properties, filter.steps.count - 1, named)
            step.linear = linear != "sRGB"
            step.readRecolor(child)
            filter.blends = filter.blends || step.blend != .NORMAL
            filter.steps.append(step)
            let result = SVGFilter.attribute(child, "result")
            if !result.isEmpty {
                named[Array(result.utf8)] = filter.steps.count - 1
            }
        }
        return filter.steps.isEmpty ? nil : filter
    }

    // Returns the properties of the names that the element has, by its attributes,
    // the rules for it, and its style.
    private func properties(_ node: PDFjetXMLNode, _ names: [String]) throws -> [String: String] {
        let declarations = try stopDeclarations(node)
        var properties = [String: String]()
        for name in names {
            if let value = node.getAttribute(name) {
                properties[name] = SVGState.trimSpace(value)
            }
            for (declared, value) in declarations where declared == name {
                properties[name] = SVGState.trimSpace(value)
            }
        }
        return properties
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

extension SVGFilter {
    fileprivate static func attribute(_ node: PDFjetXMLNode, _ name: String) -> String {
        return SVGState.trimSpace(SVGImage.short(node.getAttribute(name) ?? ""))
    }

    // Reads a step: last is the step before it, or the element itself, and named
    // the steps that have a name.
    fileprivate static func readStep(_ node: PDFjetXMLNode, _ properties: [String: String], _ last: Int,
            _ named: [[UInt8]: Int]) throws -> Step {
        func input(_ node: PDFjetXMLNode, _ name: String) -> Int {
            let value = attribute(node, name)
            switch value {
            case "SourceGraphic":
                return SOURCE_GRAPHIC
            case "SourceAlpha":
                return SOURCE_ALPHA
            case "BackgroundImage", "BackgroundAlpha", "FillPaint", "StrokePaint":
                return NO_SOURCE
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
        case "feDropShadow", "feFlood":
            (step.color, step.alpha) = try floodColor(properties)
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
        case "feComposite":
            step.inputs.append(input(node, "in2"))
            step.operation = attribute(node, "operator")
            step.k = [number("k1", 0.0), number("k2", 0.0), number("k3", 0.0), number("k4", 0.0)]
        case "feMerge":
            step.inputs = []
            for merged in node.getChildren()
                    where merged.getLocalName() == "feMergeNode" && step.inputs.count < MAX_LAYERS {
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
}   // End of SVGFilter.swift
