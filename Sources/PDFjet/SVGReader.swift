/**
 * SVGReader.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// What is needed while an SVG file is read: the elements by the bytes of their
/// ids, the states of the elements being drawn, and the elements drawn again by a
/// use element or as a marker, which are not drawn inside themselves. What it draws
/// is added to the image. An SVG file in an image element has a reader of its own.
///
/// draw calls itself for each element in another, up to MAX_DEPTH deep, so the
/// state of an element and the work done with it are in the functions it calls,
/// whose frames are gone when it goes on to the children. A frame of draw that held
/// them took 10 KB of stack in a debug build, and an SVG of 45 nested elements
/// stopped a debug build on a thread of 512 KB, the size of the threads other than
/// the main one on macOS (11 December 2026).
final class SVGReader {
    // The most attributes of an element: they are gone through for each of the
    // elements that name it.
    static let MAX_ATTRIBUTES = 1000

    let image: SVGImage
    let document: PDFjetXMLNode
    let rules: SVGStyleSheet
    private(set) var ids = [[UInt8]: PDFjetXMLNode]()
    var stack = [SVGState]()
    var root = true                         // The svg element of the document is still to come
    var reusing = Set<ObjectIdentifier>()
    var drawing = Set<ObjectIdentifier>()   // The element being drawn and those it is in
    var blended = false     // Whether something in the element being read is blended with what is outside it
    var embeddedRoot = false    // The svg element of a file in an image element is about to be drawn
    private var unmoved: PDFjetXMLNode?     // The element being measured, which is drawn without its transform
    private var boxes = [BoxKey: SVGBox]()  // The bounding boxes of elements, see boxOf
    var measuring = 0       // How many of the elements being drawn are in need of their bounding box
    var unpainted = [SVGPath]()     // What is in those and is not painted, but is in their bounding boxes
    // The states of the elements that are not drawn, and of those they are in, once
    // a color of theirs is read from them
    private var states = [ObjectIdentifier: SVGState]()
    private var markers = [ObjectIdentifier: SVGMarker]()
    var reused: Int64 = 0
    var counted: Int64 = 0                  // The operations MAX_OPERATIONS limits
    var attributeText: Int64 = 0            // The characters of attributes MAX_ATTRIBUTE_TEXT limits
    var pixels: Int64 = 0                   // Those SVGPicture.MAX_PIXELS limits
    var tspans = 0                          // How deep the tspan is whose pattern is read
    private var useSize = ("", "")          // The width and the height of the use element of the element drawn next
    private var marker: [Double]?           // The viewport of the marker drawn next, in its user space
    private var clipping = false            // A text of a clip path is read, for each element it clips
    private var switchOf = [ObjectIdentifier: Switch]()
    private var testOf = [ObjectIdentifier: Switch]()
    var tileOf = [SVGTile.Key: SVGTile]()   // What the patterns draw, by their nodes, scales and viewports
    // The pictures, nil for one that is not drawn, by their image elements and by
    // their hrefs, and the SVG files, nil for one that cannot be read, or for
    // another picture
    var pictureOf = [ObjectIdentifier: SVGPictureData?]()
    var pictures = [SVGPictureKey: SVGPictureData?]()
    var embedded = [[UInt8]: SVGReader?]()
    var files = [ObjectIdentifier: SVGFile?]()
    // The filters by the bytes of their ids, nil for one that is not drawn, those
    // of the filter properties, and the paths of the textPath elements, nil for
    // none
    var filters = [[UInt8]: SVGFilter?]()
    var functions = [SVGFilter.FunctionsKey: SVGFilter?]()
    var curves = [SVGCurve.Key: SVGCurve?]()

    // The elements whose content is not drawn where it is, but used by other
    // elements, which PDFjet does not draw.
    private static let templates: Set<String> = [
        "defs", "clipPath", "mask", "pattern", "symbol",
        "marker", "linearGradient", "radialGradient",
    ]

    // The elements that draw their children.
    private static let containers: Set<String> = ["svg", "g", "a", "symbol", "marker"]

    // The namespace of SVG. An element of none is read as one of it, as those of an
    // svg element in a page are.
    private static let namespace = "http://www.w3.org/2000/svg"

    init(_ document: PDFjetXMLNode, _ image: SVGImage) throws {
        self.document = document
        self.image = image
        rules = SVGStyleSheet(document)
        // The first element of an id, in the order of the document, is the
        // one it names, as getElementById finds it: an element in a group
        // before another of its id, not the one less deep. A stack, not
        // recursion.
        var elements = [document]
        while let element = elements.popLast() {
            if element.getAttributes().count > SVGReader.MAX_ATTRIBUTES {
                throw PDFjetError(message:
                    "An element of the SVG has more than \(SVGReader.MAX_ATTRIBUTES) attributes.")
            }
            if let id = element.getAttribute("id"), !id.isEmpty, ids[Array(id.utf8)] == nil {
                ids[Array(id.utf8)] = element
            }
            if element.getLocalName() == "style" {
                let kind = SVGState.toLower(SVGState.trimSpace(element.getAttribute("type") ?? ""))
                if kind.isEmpty || kind == "text/css" {
                    rules.add(SVGRule.parseStyleSheet(element.getText()))
                }
            }
            elements.append(contentsOf: element.getChildren().reversed())
        }
        let svg = SVGState()
        svg.paints = try gradientColors()
        svg.gradients = try readGradients()
        svg.patterns = try readPatterns()
        stack = [svg]
    }

    // Lets go of the document: the fills of texts keep the patterns, not the
    // elements they are of.
    func close() {
        for pattern in stack.first?.patterns.values ?? [:].values {
            pattern.node = nil
        }
        for reader in embedded.values {
            reader?.close()
        }
    }

    // Returns the colors the gradients are drawn in, by the bytes of their
    // ids: the mean of the colors of their stops, or of the stops of the
    // gradient they name with href when they have none. A gradient without
    // stops is none, and is left out.
    private func gradientColors() throws -> [[UInt8]: Int32] {
        var colors = [[UInt8]: Int32]()
        var read = [ObjectIdentifier: Stops]()
        for (id, element) in ids {
            var gradient: PDFjetXMLNode? = element
            var i = 0
            // Up to ten gradients along the hrefs, which may go round in a circle.
            while i < 10, let node = gradient, SVGReader.isGradient(node) {
                var stops = read[ObjectIdentifier(node)]
                if stops == nil {
                    stops = try gradientStops(node)
                    read[ObjectIdentifier(node)] = stops
                }
                if let color = stops!.color {
                    colors[id] = color
                    break
                }
                gradient = stops!.next
                i += 1
            }
        }
        return colors
    }

    // What a gradient itself says of its color: the mean of its stops, if it
    // has any, and the gradient its href names.
    private struct Stops {
        var color: Int32?
        var next: PDFjetXMLNode?
    }

    // Reads the gradient, once however many gradients name it: N gradients
    // that name one of N stops were N x N stops read, 50 s for 3.4 MB (review
    // of 30 October 2026).
    private func gradientStops(_ node: PDFjetXMLNode) throws -> Stops {
        var red: Int64 = 0
        var green: Int64 = 0
        var blue: Int64 = 0
        var count: Int64 = 0
        for stop in node.getChildren() where stop.getLocalName() == "stop" {
            let state = SVGState()
            var given = stop.getAttribute("stop-color") ?? "black"      // stop-color is black unless given
            for declaration in try stopDeclarations(stop) where declaration.name == "stop-color" {
                given = declaration.value
            }
            state.setProperty("fill", try colorOf(stop, given))
            let c = (state.fill == Color.transparent) ? Color.black : state.fill
            red += Int64((c >> 16) & 0xFF)
            green += Int64((c >> 8) & 0xFF)
            blue += Int64(c & 0xFF)
            count += 1
        }
        var stops = Stops()
        if count > 0 {
            let half = count / 2
            stops.color = Int32(truncatingIfNeeded: (((red + half) / count) << 16)
                    | (((green + half) / count) << 8) | ((blue + half) / count))
        }
        stops.next = ids[SVGReader.href(node)]
        return stops
    }

    // Returns the declarations for a stop: those of the rules for it, and then
    // those of its style. Their variables are read by colorOf, as those it inherits
    // are.
    func stopDeclarations(_ stop: PDFjetXMLNode) throws -> [SVGState.Declaration] {
        var variables: SVGVariables?
        return try rules.declarationsFor(stop, stop.getAttribute("style") ?? "", &variables)
    }

    // Returns a stop-color or a flood-color of the element with its variables read,
    // and the color property of the element for currentColor, both of which the
    // element may inherit.
    func colorOf(_ node: PDFjetXMLNode, _ value: String) throws -> String {
        let current = SVGReader.isCurrentColor(value)
        if !current && !SVGStyleSheet.hasVariable(value) {
            return value
        }
        let state = try inherited(node)
        if !current {
            let read = try rules.value(value, state.variables)
            if read == nil || !SVGReader.isCurrentColor(read!) {
                return read ?? ""
            }
        }
        let alpha = Int((Double(state.colorAlpha)*255.0).rounded())
        return "#" + SVGReader.hex(Int(state.color), 6) + SVGReader.hex(alpha, 2)
    }

    // Returns the value of another property of the element with its variables read, or
    // "" for one of a variable that has none.
    func valueOf(_ node: PDFjetXMLNode, _ value: String) throws -> String {
        if !SVGStyleSheet.hasVariable(value) {
            return value
        }
        return SVGState.trimSpace(try rules.value(value, try inherited(node).variables) ?? "")
    }

    private static func isCurrentColor(_ value: String) -> Bool {
        return SVGState.toLower(SVGState.trimSpace(value)) == "currentcolor"
    }

    private static func hex(_ value: Int, _ size: Int) -> String {
        let digits = String(value, radix: 16)
        return String(repeating: "0", count: max(0, size - digits.utf8.count)) + digits
    }

    // Returns the state of an element that is not drawn, of what those it is in give
    // it, each read once. It is not to be changed.
    func inherited(_ node: PDFjetXMLNode) throws -> SVGState {
        let copied = rules.setCopied(nil)
        defer { _ = rules.setCopied(copied) }
        var state = SVGState()
        for element in rules.withAncestors(node) {
            let id = ObjectIdentifier(element)
            if let read = states[id] {
                state = read
                continue
            }
            var order = [String]()
            var attributes = SVGReader.attributes(element, &order)
            state = try elementState(state, element, &attributes, order)
            states[id] = state
        }
        return state
    }

    static func isGradient(_ node: PDFjetXMLNode) -> Bool {
        let name = node.getLocalName()
        return name == "linearGradient" || name == "radialGradient"
    }

    // Returns true for an element in another namespace than SVG.
    private static func isForeign(_ node: PDFjetXMLNode) -> Bool {
        let namespace = node.getNamespace()
        return !namespace.isEmpty && namespace != SVGReader.namespace
    }

    // Returns the bytes of the id that the href of an element names, #id, or none.
    static func href(_ node: PDFjetXMLNode) -> [UInt8] {
        let value = hrefValue(node).utf8
        guard value.count > 1, value.first == UInt8(ascii: "#") else {
            return []
        }
        return Array(value.dropFirst())
    }

    // Returns the href of an element, with or without the xlink prefix, or "".
    static func hrefValue(_ node: PDFjetXMLNode) -> String {
        var href: String?
        for (name, value) in node.getAttributes() {
            if name == "href" || href == nil && SVGState.hasSuffix(name, ":href") {
                href = value
            }
        }
        return SVGState.trimSpace(href ?? "")
    }

    // The attributes of no namespace of the element, and their order:
    // xlink:href, and the namespaces' own declarations, xmlns:..., are not read.
    static func attributes(_ node: PDFjetXMLNode, _ order: inout [String]) -> [String: String] {
        var attributes = [String: String]()
        for (name, value) in node.getAttributes()
                where !name.utf8.contains(UInt8(ascii: ":")) || name == "xml:space" {
            attributes[name] = value
            order.append(name)
        }
        return attributes
    }

    // Counts an element drawn again, and throws when there are too many.
    func countReused() throws {
        reused += 1
        if reused > SVGImage.MAX_REUSED {
            throw PDFjetError(message:
                "The SVG draws more than \(SVGImage.MAX_REUSED) elements again, with use elements or markers.")
        }
    }

    // Counts operations drawn again or written again, and throws when there
    // are too many.
    func countOperations(_ count: Int, times: Int = 1) throws {
        counted += Int64(count)*Int64(times)    // Which an Int of 32 bits may not hold
        if counted > SVGImage.MAX_OPERATIONS {
            throw PDFjetError(message: "The SVG draws more than \(SVGImage.MAX_OPERATIONS)"
                    + " path operations again, with use elements, markers, clip paths or masks.")
        }
    }

    // Counts the characters of the attributes of an element read again, and
    // throws when there are too many.
    func countAttributes(_ node: PDFjetXMLNode) throws {
        for (name, value) in node.getAttributes() {
            if name == "d" || name == "points" {
                // Path data: a quarter of its characters
                attributeText += Int64(value.unicodeScalars.count / 4)
                continue
            }
            if SVGState.hasSuffix(name, "href") && node.getLocalName() == "image" {
                continue    // The data of a picture, which is read once
            }
            attributeText += Int64(4 + name.unicodeScalars.count + value.unicodeScalars.count)
        }
        if attributeText > SVGImage.MAX_ATTRIBUTE_TEXT {
            throw PDFjetError(message: "The SVG reads more than \(SVGImage.MAX_ATTRIBUTE_TEXT)"
                    + " characters of attributes again, with use elements, markers, clip paths or masks.")
        }
    }

    // Returns the operations written for the clip paths of one path, and of
    // a run of a text.
    static func clipOperations(_ clips: [SVGPath]?) -> Int {
        return (clips ?? []).reduce(0) { $0 + $1.operations.count + $1.glyphs }
    }

    // Returns the clip paths of both, or nil when there are none.
    static func joined(_ clips: [SVGPath]?, _ more: [SVGPath]?) -> [SVGPath]? {
        guard let more = more, !more.isEmpty else {
            return clips
        }
        return (clips ?? []) + more
    }

    // The error of elements nested too deep.
    private static func depthError() -> PDFjetError {
        return PDFjetError(message:
            "The SVG nests elements, use elements and markers more than \(SVGImage.MAX_DEPTH) deep.")
    }

    // Draws the element, then the ones in it, in the order of the document. An
    // element that is used, by a use element or as a marker, is drawn even where it is
    // a template, as a symbol or a marker is.
    func draw(_ node: PDFjetXMLNode, _ used: Bool) throws {
        if !root && SVGReader.isForeign(node) {
            return
        }
        let before = image.paths.count
        let around = unpainted.count
        let outer = blended
        blended = false
        let (masked, own) = try drawElement(node, used)
        try finish(node, masked, own, before, around)
        blended = blended || outer
        if measuring == 0 {
            unpainted = []
        }
    }

    // Puts what an element drew, the paths since before, on what is under it: through
    // its filter, its clip path and its mask, faded and blended. What it did not
    // paint is since around.
    @inline(never)
    private func finish(_ node: PDFjetXMLNode, _ masked: SVGState?, _ own: SVGCompositing, _ before: Int,
            _ around: Int) throws {
        if let masked = masked {
            let left = Array(unpainted[min(around, unpainted.count)...])
            if !masked.filter.isEmpty && (image.paths.count > before
                    || !masked.hidden && (!left.isEmpty || fillsRegion(node, masked))) {
                try addFilter(masked, before, left)
            }
            if own.clips && image.paths.count > before {
                try clipDrawn(masked, before, left, own.clip)
            }
            if !masked.mask.isEmpty && image.paths.count > before {
                try mask(masked, before, left)
            }
        }
        if own.isolates && blended {
            image.isolate(before)
            blended = false
        }
        if own.opacity != 1.0 {
            image.fade(own.opacity, before)
        }
        if own.blend != .NORMAL && image.blend(own.blend, before) {
            blended = true
        }
    }

    // Draws the element for draw, and returns its state when it has a mask, a
    // filter or a clip path that waits for what it draws, and how what it draws is
    // composited.
    private func drawElement(_ node: PDFjetXMLNode, _ used: Bool) throws -> (SVGState?, SVGCompositing) {
        if stack.count + tspans > SVGImage.MAX_DEPTH {
            throw SVGReader.depthError()
        }
        drawing.insert(ObjectIdentifier(node))
        defer {
            drawing.remove(ObjectIdentifier(node))
        }
        let name = node.getLocalName()
        let (values, masked, own) = try enter(node, name, used)
        defer {
            stack.removeLast()
            measuring -= (masked != nil) ? 1 : 0
        }
        if name == "text" {
            if !stack[stack.count - 1].hidden {
                try addText(node, stack[stack.count - 1], values)
            }
        } else if name == "use" {
            try drawUse(node, values)
        } else if try !drawShape(node, name, values) {
            if name == "switch" {
                try drawSwitch(node)
            } else if SVGReader.containers.contains(name) {     // What is in one that is none of SVG's is not drawn
                for child in node.getChildren() {
                    try draw(child, false)
                }
            }
        }
        return (masked, own)
    }

    // Puts the state of the element, from its parent's and its attributes, on
    // the stack, and returns its attributes, the state when it has a mask, a filter
    // or a clip path that waits, and how what it draws is composited, which is not in
    // the state.
    @inline(never)
    private func enter(_ node: PDFjetXMLNode, _ name: String,
            _ used: Bool) throws -> ([String: String], SVGState?, SVGCompositing) {
        if !reusing.isEmpty {
            try countReused()
            try countAttributes(node)
        }
        var order = [String]()
        var values = SVGReader.attributes(node, &order)
        let parent = stack[stack.count - 1]
        let state = try elementState(parent, node, &values, order)
        if state.originInBox && state.transform != SVGState.identity {
            try moveInBox(state, parent, node, name, values, used)
        }
        if SVGReader.templates.contains(name) && !used {
            state.hidden = true
        }
        if name == "use" {
            // The element it names is drawn as its child, moved by its x and y, and so
            // are its clip path, its mask and its filter
            state.matrix = SVGState.multiply(state.matrix, [1.0, 0.0, 0.0, 1.0,
                    state.viewportLength(values["x"], state.viewport[0], 0.0),
                    state.viewportLength(values["y"], state.viewport[1], 0.0)])
        }
        state.choices = withLanguage(node, state.choices)
        var own = SVGCompositing()
        own.opacity = state.opacity
        own.isolates = state.opacity != 1.0 || !state.clipPath.isEmpty || !state.mask.isEmpty
                || !state.filter.isEmpty || state.isolation == "isolate"
        if name != "marker" {   // It is not blended, as in a browser
            own.blend = SVGBlend.mode(state.blend) ?? .NORMAL
            own.isolates = own.isolates || own.blend != .NORMAL
        }
        state.opacity = 1.0
        let count = state.lines.count
        if count > parent.lines.count {
            state.lines[count - 1].alpha = state.drawnFillAlpha()   // Faded with the element
        }
        if !state.clipPath.isEmpty && !state.hidden {
            (own.clip, own.clips) = try clip(state, nil)
        }
        var masked: SVGState?
        if !state.mask.isEmpty || !state.filter.isEmpty || own.clips {
            masked = state.copy()
            measuring += 1
        }
        try enterViewport(state, name, values, used)
        stack.append(state)
        return (values, masked, own)
    }

    // Gives the state the transform of the element about its transform-origin, which
    // is in the bounding box of the shape, or of what is in a group, not in the viewport.
    @inline(never)
    private func moveInBox(_ state: SVGState, _ parent: SVGState, _ node: PDFjetXMLNode, _ name: String,
            _ values: [String: String], _ used: Bool) throws {
        if let (x0, y0, x1, y1) = SVGGradient.bounds(SVGReader.shapeOperations(name, values, state)) {
            SVGReader.moveInBox(state, parent, SVGBox(x0, y0, x1, y1))
        } else if SVGReader.containers.contains(name) && name != "svg" || name == "use" || name == "switch"
                || name == "image" {
            if node === unmoved {
                state.transform = SVGState.identity
                state.matrix = parent.matrix
                return
            }
            let box = try boxOf(node, used)
            if !box.isEmpty {
                SVGReader.moveInBox(state, parent, box)
            }
        }
    }

    @inline(never)
    private static func moveInBox(_ state: SVGState, _ parent: SVGState, _ box: SVGBox) {
        if state.origin.isEmpty {
            state.origin = "0 0"
        }
        let moved = state.copy()
        moved.viewport = [box.x1 - box.x0, box.y1 - box.y0]
        let m = SVGState.multiply(SVGState.multiply(parent.matrix, [1.0, 0.0, 0.0, 1.0, box.x0, box.y0]),
                moved.transformed())
        state.matrix = SVGState.multiply(m, [1.0, 0.0, 0.0, 1.0, -box.x0, -box.y0])
    }

    // Sets the viewport of the element, when it has one of its own.
    @inline(never)
    private func enterViewport(_ state: SVGState, _ name: String, _ values: [String: String],
            _ used: Bool) throws {
        let size = useSize
        useSize = ("", "")
        let viewport = marker
        marker = nil
        if name == "svg" && root {
            root = false
            image.setSize(values, state)
            state.viewport = [Double(image.w), Double(image.h)]
            if image.inUnits {
                state.viewport = [Double(image.w / SVGImage.pixel), Double(image.h / SVGImage.pixel)]
            }
            if let box = SVGState.parseNumbers(image.viewBox), box.count == 4 {
                state.viewport = [box[2], box[3]]
            }
            try enterRoot(state)
        } else if name == "svg" || name == "symbol" && used {
            if embeddedRoot {
                embeddedRoot = false
                try enterEmbeddedRoot(state)
            }
            try enterViewport(state, values, size)
        } else if let viewport = viewport {
            if state.overflow.isEmpty {
                state.overflow = "hidden"
            }
            if !state.hidden && state.clipsOverflow() {
                state.clips = try clipToViewport(state, viewport[0], viewport[1], viewport[2], viewport[3])
            }
        }
    }

    @inline(never)
    private func drawUse(_ node: PDFjetXMLNode, _ values: [String: String]) throws {
        let state = stack[stack.count - 1]
        // A use of an element being drawn, one the use is in, is a circular
        // reference, which SVG 1.1 section 5.6 makes an error, and is not drawn. A
        // marker is drawn on paths alone.
        guard let target = ids[SVGReader.href(node)], target.getLocalName() != "marker", !state.hidden,
                !reusing.contains(ObjectIdentifier(target)), !drawing.contains(ObjectIdentifier(target)) else {
            return
        }
        let parent = state.copy()
        parent.context = SVGContext(state, uses: target)    // A context-fill in it is that of the use
        stack.append(parent)
        reusing.insert(ObjectIdentifier(target))
        useSize = (values["width"] ?? "", values["height"] ?? "")
        let copied = rules.setCopied(target)
        try draw(target, true)
        _ = rules.setCopied(copied)
        reusing.remove(ObjectIdentifier(target))
        stack.removeLast()
    }

    // Draws the path, the shape or the picture that the element is, and returns
    // whether it is one: what is in it is not drawn then.
    @inline(never)
    private func drawShape(_ node: PDFjetXMLNode, _ name: String, _ values: [String: String]) throws -> Bool {
        var state = stack[stack.count - 1]
        let operations = SVGReader.shapeOperations(name, values, state)
        var count = reusing.isEmpty ? 0 : operations.count
        if !state.hidden && !operations.isEmpty {
            count += SVGReader.clipOperations(state.clips) + (state.dashArray?.count ?? 0)
        }
        try countOperations(count)
        if name == "image" {
            try addPicture(state, node, values)
            return true
        }
        if operations.isEmpty {
            return false
        }
        let pathLength = values["pathLength"] ?? ""
        let fits = state.dashArray != nil && !pathLength.isEmpty
        if name == "line" || fits {
            state = state.copy()
        }
        if name == "line" {
            state.fill = Color.transparent  // A line has no inside to fill
            state.fillCurrent = false
            state.fillPattern = nil
        }
        var vertices: [[Double]]?
        if !state.hidden && !state.invisible
                && !(state.markerStart.isEmpty && state.markerMid.isEmpty && state.markerEnd.isEmpty)
                && (name == "path" || name == "line" || name == "polyline" || name == "polygon") {
            vertices = SVGReader.vertices(operations)   // Before addPath moves the points
        }
        if fits {
            state.fitDashes(operations, pathLength)
        }
        if let vertices = vertices {
            try addMarkedPath(state, operations, vertices)
        } else {
            try addPath(state, operations)
        }
        return true
    }

    // The elements PDFjet draws, and a switch can choose.
    private static let drawn: Set<String> = [
        "a", "circle", "ellipse", "g", "image", "line", "path", "polygon",
        "polyline", "rect", "svg", "switch", "text", "use",
    ]

    // Returns true when a switch can draw the element: one PDFjet draws,
    // which asks for no extension, as PDFjet has none.
    static func isSwitchable(_ node: PDFjetXMLNode) -> Bool {
        return drawn.contains(node.getLocalName()) && node.getAttribute("requiredExtensions") == nil
    }

    // Reads the children of the switch that may be drawn. A switch that is drawn
    // again by a use element is the same switch, so the number of switches is
    // that of the file.
    private func drawSwitch(_ node: PDFjetXMLNode) throws {
        let id = ObjectIdentifier(node)
        var found = switchOf[id]
        if found == nil {
            found = Switch(node)
            switchOf[id] = found
            image.switches.append(found!)
        }
        let choice = found!
        let top = stack.count - 1
        let choices = stack[top].choices ?? []
        for (i, child) in choice.children.enumerated() {
            stack[top].choices = choices + [Choice(of: choice, child: i)]
            try draw(child, false)
        }
    }

    // Returns the choices of an element with the test of its systemLanguage, by
    // the rule of a switch. It is the same test each time the element is drawn,
    // so the number of them is that of the file.
    private func withLanguage(_ node: PDFjetXMLNode, _ choices: [Choice]?) -> [Choice]? {
        guard let value = node.getAttribute("systemLanguage") else {
            return choices
        }
        let id = ObjectIdentifier(node)
        var test = testOf[id]
        if test == nil {
            test = Switch(languages: SVGImage.languages(value))
            testOf[id] = test
            image.switches.append(test!)
        }
        return (choices ?? []) + [Choice(of: test!, child: 0)]
    }

    // The attributes that CSS has as properties.
    private static let geometry: Set<String> = ["x", "y", "width", "height", "cx", "cy", "r", "rx", "ry", "d"]

    // The properties read here that are no attributes.
    private static let onlyCSS: Set<String> = [
        "mix-blend-mode", "isolation", "marker", "mask-mode", "background", "background-color", "transform-box",
    ]

    // Returns true when the value of a property that is an attribute too is one to use
    // for it: a length that can be read, and auto for the sizes that have it. The
    // attribute stays for any other, such as a calc(). An svg element in another has the
    // sizes of its attributes alone, as in a browser, and that of the file those of its
    // style unless they are of the page around it.
    private func givesGeometry(_ state: SVGState, _ name: String, _ value: String, _ node: PDFjetXMLNode) -> Bool {
        let value = SVGState.trimSpace(value)
        let size = name == "width" || name == "height"
        if node.getLocalName() == "svg"
                && (node !== document || !size || value == "auto" || SVGState.hasSuffix(value, "%")) {
            return false
        }
        if value == "auto" {
            return size || name == "rx" || name == "ry"
        }
        let (length, ok) = state.length(value, 100.0)
        return ok && (length >= 0.0 || name == "x" || name == "cx" || name == "y" || name == "cy")
    }

    // Returns the state of an element whose parent has the given one: its
    // presentation attributes, in their order, then the rules of the style
    // sheet for it, the least specific first, then its style attribute, and its
    // transform. The size and the place that CSS gives a shape are put in its
    // attributes.
    @inline(never)
    func elementState(_ parent: SVGState, _ node: PDFjetXMLNode, _ attributes: inout [String: String],
            _ order: [String]) throws -> SVGState {
        let state = parent.copy()
        state.maskMode = ""
        state.background = 0
        state.backgroundAlpha = 0.0
        state.parentFontSize = parent.fontSize
        state.parentFontWeight = parent.fontWeight
        state.ownOpacity = 1.0
        state.ownShift = 0.0
        state.undisplayed = false
        state.nonScaling = false
        state.clipPath = ""
        state.mask = ""
        state.filter = ""
        state.maskAlpha = false
        state.overflow = ""
        state.blend = ""
        state.isolation = ""
        state.transform = SVGState.identity
        state.origin = ""
        state.originInBox = false
        let declarations = try rules.declarationsFor(node, attributes["style"] ?? "", &state.variables)
        // The font size first, which the em of the other properties are of
        if let size = attributes["font-size"] {
            try set(state, parent, "font-size", size)
        }
        for declaration in declarations where declaration.name == "font-size" || declaration.name == "font" {
            try set(state, parent, declaration.name, declaration.value)
        }
        for name in order where name != "font-size" && !SVGReader.onlyCSS.contains(name) {
            if name == "transform" {
                if let matrix = SVGState.parseTransform(attributes[name]!, nil) {
                    state.transform = matrix
                }
            } else {
                try set(state, parent, name, attributes[name]!)
            }
        }
        if !declarations.isEmpty {
            let name = node.getLocalName()
            let geometry = name != "text" && name != "tspan"
            for declaration in declarations where declaration.name != "font-size" {
                if geometry && SVGReader.geometry.contains(declaration.name) {
                    // Its size and place, which are properties too, win over the attributes
                    if let value = try rules.value(declaration.value, state.variables),
                            let given = (declaration.name == "d") ? SVGReader.pathOf(value) : value,
                            declaration.name == "d" || givesGeometry(state, declaration.name, value, node) {
                        attributes[declaration.name] = given
                    }
                    continue
                }
                let fontSize = state.fontSize
                try set(state, parent, declaration.name, declaration.value)
                state.fontSize = fontSize   // A font may be before the font-size that was read first
            }
        }
        state.hidden = state.hidden || state.undisplayed
        if state.overflow == "inherit" {
            state.overflow = parent.overflow.isEmpty ? "visible" : parent.overflow  // What an element has unless given
        }
        if state.blend == "inherit" {
            state.blend = parent.blend
        }
        if state.isolation == "inherit" {
            state.isolation = parent.isolation
        }
        state.opacity *= state.ownOpacity
        if state.decoration != 0 {
            var line = SVGText.Line(kinds: state.decoration, fill: state.fill, alpha: state.drawnFillAlpha())
            if state.fillCurrent {
                line.fill = state.color
            }
            if state.invisible {
                line.fill = Color.transparent
            }
            state.decoration = 0
            state.lines.append(line)
        }
        if state.transform != SVGState.identity {
            state.matrix = SVGState.multiply(parent.matrix, state.transformed())
        }
        return state
    }

    // Returns the path data of a path() of CSS, or nil for another value.
    private static func pathOf(_ value: String) -> String? {
        guard SVGState.hasPrefix(value, "path(") else {
            return nil
        }
        var bytes = Array(SVGState.trimSpace(SVGState.string(value.utf8.dropFirst(5))).utf8)[...]
        if bytes.last == UInt8(ascii: ")") {
            bytes = bytes.dropLast()
        }
        while let ch = bytes.first, "\"' \t\r\n".utf8.contains(ch) {
            bytes = bytes.dropFirst()
        }
        while let ch = bytes.last, "\"' \t\r\n".utf8.contains(ch) {
            bytes = bytes.dropLast()
        }
        return SVGState.string(bytes)
    }

    // Sets a property of the state of an element, its variables read.
    private func set(_ state: SVGState, _ parent: SVGState, _ name: String, _ text: String) throws {
        let value = try rules.value(text, state.variables)
        if value == nil && !SVGStyleSheet.hasVariable(text) {
            return
        }
        var keyword = SVGState.trimSpace(value ?? "unset")  // As if it were not given at all
        if keyword == "unset" {     // The opacity and the baseline-shift are not inherited
            keyword = (name == "opacity" || name == "baseline-shift") ? "initial" : "inherit"
        }
        if keyword == "inherit" && state.copyProperty(parent, name)
                || keyword == "initial" && state.copyProperty(SVGState(), name) {
            return
        }
        if let value = value {
            state.setProperty(name, value)
        }
    }

    // How far the control points of the cubic curve that draws a quarter of a
    // circle are from its ends, for a radius of 1.
    fileprivate static let kappa = 0.5522847498307936

    // Returns the PDF path operations of an element that draws a path or a
    // basic shape, in its user space, and none for another element or a shape
    // of no size.
    static func shapeOperations(_ name: String, _ attributes: [String: String], _ state: SVGState) -> [PathOp] {
        func number(_ name: String) -> Double {
            guard let value = attributes[name] else {
                return 0.0
            }
            let whole: Double
            switch name {
            case "x", "cx", "x1", "x2", "width":
                whole = state.viewport[0]
            case "y", "cy", "y1", "y2", "height":
                whole = state.viewport[1]
            default:
                whole = state.diagonal()
            }
            return state.length(value, whole).0
        }
        var b = SVGBuilder()
        switch name {
        case "path":
            // Path data that is in error is drawn up to there, as SVG 1.1 section
            // 8.3.2 says, and so is data that does not start with a moveto
            let (operations, _) = SVG.toPDFUpToError(SVG.getOperations(attributes["d"] ?? ""))
            if let first = operations.first, first.cmd != "M" {
                return []
            }
            return operations
        case "rect":
            let x = number("x")
            let y = number("y")
            let w = number("width")
            let h = number("height")
            if w <= 0.0 || h <= 0.0 {
                return []
            }
            // A radius that is not given is the other one, and neither is
            // more than half the side.
            var (rx, ry) = radii(attributes, state)
            rx = SVGState.goMin(rx, w/2.0)
            ry = SVGState.goMin(ry, h/2.0)
            if rx <= 0.0 || ry <= 0.0 {
                b.moveTo(x, y)
                b.lineTo(x + w, y)
                b.lineTo(x + w, y + h)
                b.lineTo(x, y + h)
                b.closePath()
                return b.operations
            }
            let kx = kappa * rx
            let ky = kappa * ry
            b.moveTo(x + rx, y)
            b.lineTo(x + w - rx, y)
            b.curveTo(x + w - rx + kx, y, x + w, y + ry - ky, x + w, y + ry)
            b.lineTo(x + w, y + h - ry)
            b.curveTo(x + w, y + h - ry + ky, x + w - rx + kx, y + h, x + w - rx, y + h)
            b.lineTo(x + rx, y + h)
            b.curveTo(x + rx - kx, y + h, x, y + h - ry + ky, x, y + h - ry)
            b.lineTo(x, y + ry)
            b.curveTo(x, y + ry - ky, x + rx - kx, y, x + rx, y)
            b.closePath()
        case "circle":
            let r = number("r")
            if r <= 0.0 {
                return []
            }
            b.ellipse(number("cx"), number("cy"), r, r)
        case "ellipse":
            let (rx, ry) = radii(attributes, state)     // One that is not given is the other
            if rx <= 0.0 || ry <= 0.0 {
                return []
            }
            b.ellipse(number("cx"), number("cy"), rx, ry)
        case "line":
            b.moveTo(number("x1"), number("y1"))
            b.lineTo(number("x2"), number("y2"))
        case "polyline", "polygon":
            let (points, _) = SVG.points(attributes["points"] ?? "")
            if points.count < 4 {
                return []       // Drawn as far as it can be read, which is not a line
            }
            b.moveTo(points[0], points[1])
            var i = 2
            while i + 1 < points.count {
                b.lineTo(points[i], points[i + 1])
                i += 2
            }
            if name == "polygon" {
                b.closePath()
            }
        default:
            break
        }
        return b.operations
    }

    // Returns the rx and the ry of a rectangle or an ellipse: one that is not given,
    // is auto or is not a length of zero or more is the other one.
    private static func radii(_ attributes: [String: String], _ state: SVGState) -> (Double, Double) {
        var (rx, ok) = state.length(attributes["rx"] ?? "", state.viewport[0])
        var (ry, ok2) = state.length(attributes["ry"] ?? "", state.viewport[1])
        ok = ok && rx >= 0.0
        ok2 = ok2 && ry >= 0.0
        if !ok && !ok2 {
            return (0.0, 0.0)
        }
        if !ok {
            rx = ry
        } else if !ok2 {
            ry = rx
        }
        return (rx, ry)
    }

    // Keeps the operations of what is not painted, for the bounding box of the
    // element it is in, when that is needed.
    func addUnpainted(_ operations: [PathOp], _ m: [Double]) throws {
        if measuring == 0 {
            return
        }
        let path = SVGPath()
        path.operations = operations
        SVGReader.transform(m, operations)
        unpainted.append(path)
        image.clipShapes.append(path)       // Scaled and moved with the image
        try countOperations(operations.count)
    }

    // Gives the svg element of the file its background, and its transform, which
    // moves the image as it is drawn, after its viewBox is fitted to its size, and
    // around the middle of it unless its transform-origin says where.
    @inline(never)
    private func enterRoot(_ state: SVGState) throws {
        if state.transform == SVGState.identity && state.backgroundAlpha == 0.0 {
            return
        }
        let pixel = image.hasUnits ? Double(SVGImage.pixel) : 1.0
        var w = Double(image.w) / pixel
        var h = Double(image.h) / pixel
        var fit = SVGState.identity
        if let box = SVGState.parseNumbers(image.viewBox), box.count == 4, box[2] > 0.0, box[3] > 0.0 {
            if w == 0.0 && h == 0.0 {
                w = box[2]
                h = box[3]
            } else if w == 0.0 {
                w = h*box[2] / box[3]
            } else if h == 0.0 {
                h = w*box[3] / box[2]
            }
            let s = SVGReader.fit(box, w, h, image.preserveAspectRatio)
            fit = [s[0], 0.0, 0.0, s[1], s[2] - box[0]*s[0], s[3] - box[1]*s[1]]
        }
        guard let inverse = SVGRaster.finiteInverse(fit), w > 0.0, h > 0.0 else {
            return
        }
        if state.transform != SVGState.identity {
            let moved = state.copy()
            moved.viewport = [w, h]
            if moved.origin.isEmpty {
                moved.origin = "50% 50%"
            }
            state.matrix = SVGState.multiply(inverse, SVGState.multiply(moved.transformed(), fit))
        }
        if state.backgroundAlpha > 0.0 && !state.hidden {
            let behind = SVGState()
            behind.matrix = inverse
            behind.fill = state.background
            behind.fillAlpha = state.backgroundAlpha
            behind.choices = state.choices
            try addPath(behind, SVGBox(0.0, 0.0, w, h).operations(SVGState.identity))
        }
    }

    // enterRoot for a file in an image element, whose size is that of the viewport it is
    // in.
    @inline(never)
    private func enterEmbeddedRoot(_ state: SVGState) throws {
        let around = stack[stack.count - 1]
        if state.transform != SVGState.identity && state.origin.isEmpty {
            state.origin = "50% 50%"
            state.matrix = SVGState.multiply(around.matrix, state.transformed())
        }
        if state.backgroundAlpha == 0.0 || state.hidden {
            return
        }
        let behind = SVGState()
        behind.matrix = around.matrix
        behind.fill = state.background
        behind.fillAlpha = state.backgroundAlpha
        behind.clips = around.clips
        behind.choices = around.choices
        try addPath(behind, SVGBox(0.0, 0.0, around.viewport[0], around.viewport[1]).operations(SVGState.identity))
    }

    // Adds a path with markers, in the order of its paint-order: its fill, its stroke
    // and the markers.
    @inline(never)
    private func addMarkedPath(_ state: SVGState, _ operations: [PathOp], _ vertices: [[Double]]) throws {
        let context = SVGContext(state)
        if let (x0, y0, x1, y1) = SVGGradient.bounds(operations) {
            context.box = [PathOp("M", Float(x0), Float(y0)), PathOp("L", Float(x1), Float(y1))]
        }
        if state.markersAt < 2 {
            let first = state.markersAt == 0 ? state : SVGReader.without(state, stroke: !state.strokeFirst)
            try addPath(first, SVGReader.copied(operations))
        }
        try drawMarkers(state, context, vertices)
        if state.markersAt > 0 {
            let last = state.markersAt == 2 ? state : SVGReader.without(state, stroke: state.strokeFirst)
            try addPath(last, operations)
        }
    }

    // Returns the state with no stroke, or with no fill.
    private static func without(_ state: SVGState, stroke: Bool) -> SVGState {
        let state = state.copy()
        if stroke {
            state.stroke = Color.transparent
            state.strokeGradient = nil
            state.strokePattern = nil
            state.strokeCurrent = false
        } else {
            state.fill = Color.transparent
            state.fillGradient = nil
            state.fillPattern = nil
            state.fillCurrent = false
        }
        return state
    }

    // What the bounding box of an element is of: the element, and what the sizes in it
    // depend on where it is used.
    private struct BoxKey: Hashable {
        let node: ObjectIdentifier
        let used: Bool      // A template is drawn, which is not where it stands
        let width: String
        let height: String
        let viewport: [Double]
        let fontSize: Float
    }

    // Returns the bounding box of what an element draws, in the user space it is in, by
    // drawing it once more without its transform, once for each place it has other sizes
    // in. The size of a text is not known yet, so it is in none.
    @inline(never)
    private func boxOf(_ node: PDFjetXMLNode, _ used: Bool) throws -> SVGBox {
        let id = ObjectIdentifier(node)
        let parent = stack[stack.count - 1]
        let key = BoxKey(node: id, used: used, width: used ? useSize.0 : "", height: used ? useSize.1 : "",
                viewport: parent.viewport, fontSize: parent.fontSize)
        if let box = boxes[key] {
            return box
        }
        guard let inverse = SVGRaster.finiteInverse(parent.matrix) else {
            return SVGBox.none
        }
        let before = image.paths.count
        let within = blended
        let around = unpainted.count
        let (size, viewport, measured) = (useSize, marker, unmoved)
        unmoved = node
        measuring += 1
        drawing.remove(id)
        try draw(node, used)
        drawing.insert(id)
        measuring -= 1
        (useSize, marker, unmoved) = (size, viewport, measured)
        blended = within
        let left = min(around, unpainted.count)
        var box = image.extent(image.paths[before...], inverse, false)
        box = box.with(image.extent(unpainted[left...], inverse, false))
        image.paths.removeSubrange(before...)
        unpainted.removeSubrange(left...)
        boxes[key] = box
        return box
    }

    // Finds the bounding box of the use whose gradient or pattern the state paints
    // with, by drawing once more what it names.
    @inline(never)
    private func measureContexts(_ state: SVGState) throws {
        if state.fillGradient != nil || state.fillPattern != nil, let context = state.fillContext {
            try measure(context)
        }
        if state.strokeGradient != nil || state.strokePattern != nil, let context = state.strokeContext {
            try measure(context)
        }
    }

    private func measure(_ context: SVGContext) throws {
        guard let target = context.uses else {
            return
        }
        context.uses = nil
        guard let inverse = SVGRaster.finiteInverse(context.state.matrix) else {
            return
        }
        let before = image.paths.count
        let within = blended
        let around = unpainted.count
        let id = ObjectIdentifier(target)
        let isReused = reusing.contains(id)
        let state = context.state.copy()
        state.context = nil
        stack.append(state)
        reusing.insert(id)
        measuring += 1
        let size = useSize
        let viewport = marker
        let copied = rules.setCopied(target)
        try draw(target, true)
        _ = rules.setCopied(copied)
        useSize = size
        marker = viewport
        measuring -= 1
        if !isReused {
            reusing.remove(id)
        }
        stack.removeLast()
        blended = within
        let left = min(around, unpainted.count)
        var box = image.extent(image.paths[before...], inverse, false)
        box = box.with(image.extent(unpainted[left...], inverse, false))
        image.paths.removeSubrange(before...)
        unpainted.removeSubrange(left...)
        if !box.isEmpty {
            context.box = box.operations(SVGState.identity)
        }
    }

    // Makes a subpath of no length, which a PDF does not draw the square caps of, one
    // of the least length, along the x of the user space.
    private static func stretchDots(_ operations: [PathOp], _ m: [Double]) {
        let length = SVGCurve.distance(m[0], m[1])
        if !(length > 0.0) {
            return
        }
        var i = 0
        while i < operations.count {
            let start = operations[i]
            var end = i + 1
            var same = start.cmd == "M"
            while end < operations.count && operations[end].cmd != "M" {
                let op = operations[end]
                same = same && op.x == start.x && op.y == start.y
                if op.cmd == "C" {
                    same = same && op.x1 == op.x && op.y1 == op.y && op.x2 == op.x && op.y2 == op.y
                }
                end += 1
            }
            if same && end > i + 1 && operations[i + 1].cmd != "Z" {
                for op in operations[(i + 1)..<end] {
                    op.cmd = "L"
                    op.x += Float(m[0]/length * 0.02)
                    op.y += Float(m[1]/length * 0.02)
                }
            }
            i = end
        }
    }

    // Adds the operations of a path or a shape to the image, in the space of the svg
    // element, with what the state draws them with, unless they draw nothing: a shape
    // in <defs> or of no size, or with neither a fill nor a stroke.
    @inline(never)
    func addPath(_ state: SVGState, _ operations: [PathOp]) throws {
        let m = state.matrix
        let det = m[0]*m[3] - m[1]*m[2]
        if state.hidden || operations.isEmpty || det == 0.0 {
            return
        }
        if state.invisible {
            try addUnpainted(operations, m)
            return
        }
        try measureContexts(state)
        let path = SVGPath()
        path.operations = operations
        setPaints(path, state)
        if state.fillPattern != nil || state.strokePattern != nil {
            try addPatterns(path, state)
        }
        if path.fillAlpha == 0.0 {
            path.fill = Color.transparent
        }
        if path.strokeAlpha == 0.0 || state.strokeWidth == 0.0 {
            path.stroke = Color.transparent
        }
        if path.fill == Color.transparent && path.stroke == Color.transparent {
            try addUnpainted(operations, m)
            return
        }
        var scale = abs(det).squareRoot()
        if state.nonScaling {   // As wide in the image as it says, whatever the transform
            scale = 1.0
            path.nonScaling = true
        } else if path.stroke != Color.transparent {
            path.pen = SVGImage.strokePen(m)
        }
        path.strokeWidth = Float(Double(state.strokeWidth) * scale)
        path.evenOdd = state.evenOdd
        path.lineCap = state.lineCap
        path.lineJoin = state.lineJoin
        path.miterLimit = state.miterLimit
        path.strokeFirst = state.strokeFirst
        if let dashArray = state.dashArray {
            path.dashArray = dashArray.map { Float(Double($0) * scale) }
            path.dashOffset = Float(Double(state.dashOffset) * scale)
        }
        path.clips = state.clips
        path.choices = state.choices
        SVGReader.transform(m, operations)
        if path.stroke != Color.transparent && state.lineCap == CapStyle.PROJECTING_SQUARE {
            SVGReader.stretchDots(operations, m)
        }
        image.paths.append(path)
    }

    // Sets the colors and the gradients the state draws the path with.
    private func setPaints(_ path: SVGPath, _ state: SVGState) {
        path.fill = state.fillCurrent ? state.color : state.fill
        path.stroke = state.strokeCurrent ? state.color : state.stroke
        path.fillAlpha = state.drawnFillAlpha()
        path.strokeAlpha = state.drawnStrokeAlpha()
        // A fill of a gradient: its shading, or its one color, at the opacity of
        // its stops, in the space of the shape as it is before it is moved
        if let gradient = state.fillGradient, !state.fillCurrent, path.fill != Color.transparent {
            if let f = gradient.fill(state, state.fillContext, path.operations, 0.0, &image.shadingPieces) {
                if f.solid {
                    path.fill = f.color
                } else {
                    path.gradient = f
                }
                path.fillAlpha = Float(Double(path.fillAlpha) * f.alpha)
            }
        }
        if let gradient = state.strokeGradient, !state.strokeCurrent, path.stroke != Color.transparent,
                state.strokeWidth > 0.0 {
            let reach = SVGImage.strokeReach(state.strokeWidth, state.miterLimit)
            if let f = gradient.fill(state, state.strokeContext, path.operations, reach, &image.shadingPieces) {
                if f.solid {
                    path.stroke = f.color
                } else {
                    path.strokeGradient = f
                }
                path.strokeAlpha = Float(Double(path.strokeAlpha) * f.alpha)
            }
        }
    }

    // Sets the patterns the state draws the path with. It is apart from addPath,
    // as what is in a pattern is drawn within it, for the size of its frame.
    @inline(never)
    private func addPatterns(_ path: SVGPath, _ state: SVGState) throws {
        if let pattern = state.fillPattern,
                let f = try patternFill(pattern, state, state.fillContext, path.operations) {
            path.pattern = f
            path.fill = Color.black     // Not drawn: the pattern is
            path.fillAlpha = state.fillOpacity * state.opacity
        }
        if let pattern = state.strokePattern, state.strokeWidth > 0.0,
                let f = try patternFill(pattern, state, state.strokeContext, path.operations) {
            path.strokePattern = f
            path.stroke = Color.black
            path.strokeAlpha = state.strokeOpacity * state.opacity
        }
    }

    // Moves the points of the operations by the matrix.
    static func transform(_ m: [Double], _ operations: [PathOp]) {
        if m == SVGState.identity {
            return
        }
        for op in operations {
            (op.x, op.y) = SVGReader.transform(m, op.x, op.y)
            if op.cmd == "C" {
                (op.x1, op.y1) = SVGReader.transform(m, op.x1, op.y1)
                (op.x2, op.y2) = SVGReader.transform(m, op.x2, op.y2)
            }
        }
    }

    // Returns the point that the matrix takes the point to.
    static func transform(_ m: [Double], _ x: Float, _ y: Float) -> (Float, Float) {
        return (Float(m[0]*Double(x) + m[2]*Double(y) + m[4]),
                Float(m[1]*Double(x) + m[3]*Double(y) + m[5]))
    }

    // Returns copies of the operations.
    static func copied(_ operations: [PathOp]) -> [PathOp] {
        return operations.map { op in
            let copy = PathOp(op.cmd)
            copy.setCubicPoints(op.x1, op.y1, op.x2, op.y2, op.x, op.y)
            return copy
        }
    }

    // Adds the clip path the clip-path of the element names to those of the state,
    // when it can before the element is drawn: one in objectBoundingBox units and one
    // that is a mask wait until then, and it returns true. A clip path that is not
    // there, or that is being read, is left out; one with neither a shape nor a glyph
    // hides the element, as SVG clips all of it away.
    private func clip(_ state: SVGState, _ operations: [PathOp]?) throws -> (SVGClip?, Bool) {
        guard let node = ids[Array(state.clipPath.utf8)], node.getLocalName() == "clipPath",
                !reusing.contains(ObjectIdentifier(node)) else {
            return (nil, false)
        }
        var box = SVGState.identity
        if SVGState.trimSpace(node.getAttribute("clipPathUnits") ?? "") == "objectBoundingBox" {
            guard let (x0, y0, x1, y1) = SVGGradient.bounds(operations ?? []) else {
                return (nil, operations == nil)
            }
            if !(x1 > x0 && y1 > y0) {
                state.hidden = true
                return (nil, false)
            }
            box = [x1 - x0, 0.0, 0.0, y1 - y0, x0, y0]
        }
        guard let clip = try readClip(node, state.matrix, box, state.viewport) else {
            state.hidden = true
            return (nil, false)
        }
        state.clips = SVGReader.joined(state.clips, clip.outer)
        if clip.mask != nil {
            return (clip, true)
        }
        state.clips = SVGReader.joined(state.clips, [clip.path])
        return (clip.within, clip.within != nil)
    }

    // What is read of the shapes and the texts of a clip path.
    private struct ClipParts {
        var shapes = [SVGPath]()
        var texts = [SVGPath]()
        var read = 0                    // What is read of the texts
        var maskedTexts = [SVGPath]()   // The texts and the shapes, in the masks of their clip paths
        var maskedShapes = [SVGPath]()
        var wrapped = false
        var masked = false
    }

    // Reads the clipPath element for the user space of the matrix, in which the box
    // takes its units, or returns nil for one that clips all away. Its shapes are
    // those of its children, or that a use in it names, moved by its x and y. A clip
    // path of one shape keeps the clip-rule of the shape; several are one path whose
    // nonzero rule draws their union, each turned the same way round, as opposite
    // ways would cancel out where they overlap. It is read again for each element it
    // clips, as the matrices of its texts are.
    private func readClip(_ clipPath: PDFjetXMLNode, _ matrix: [Double], _ box: [Double],
            _ viewport: [Double]) throws -> SVGClip? {
        let copied = rules.setCopied(nil)
        defer { _ = rules.setCopied(copied) }
        if stack.count + tspans + reusing.count > 2*SVGImage.MAX_DEPTH {
            throw SVGReader.depthError()
        }
        reusing.insert(ObjectIdentifier(clipPath))
        defer { reusing.remove(ObjectIdentifier(clipPath)) }
        try countAttributes(clipPath)
        let base = try inherited(clipPath).copy()
        base.hidden = false     // A clipPath element is not displayed anyway
        base.viewport = viewport
        base.matrix = SVGState.multiply(SVGState.multiply(matrix, base.transformed()), box)
        base.opacity = 1.0
        base.clips = nil
        let clip = SVGClip()
        if !base.clipPath.isEmpty {
            let own = base.copy()
            own.matrix = matrix
            let (inner, _) = try self.clip(own, nil)
            if own.hidden {
                return nil
            }
            clip.outer = own.clips ?? []
            clip.within = inner
        }
        base.clipPath = ""
        var parts = ClipParts()
        for child in clipPath.getChildren() {
            try readClipPart(child, base, &parts)
        }
        let count = clipPath.getChildren().count + parts.read
        if parts.shapes.isEmpty && parts.texts.isEmpty {
            try countOperations(count)
            return nil
        }
        join(parts, clip)
        try countOperations(count + clip.path.operations.count)
        return clip
    }

    // Reads a shape or a text of a clip path.
    @inline(never)
    private func readClipPart(_ child: PDFjetXMLNode, _ base: SVGState, _ parts: inout ClipParts) throws {
        try countAttributes(child)
        var order = [String]()
        var attributes = SVGReader.attributes(child, &order)
        var shape = try elementState(base, child, &attributes, order)
        var node = child
        var name = child.getLocalName()
        var own = [shape]       // The states with the clip paths of the shape
        if name == "use" {
            shape.matrix = SVGState.multiply(shape.matrix, [1.0, 0.0, 0.0, 1.0,
                    shape.viewportLength(attributes["x"], shape.viewport[0], 0.0),
                    shape.viewportLength(attributes["y"], shape.viewport[1], 0.0)])
            guard let target = ids[SVGReader.href(child)] else {
                return
            }
            try countAttributes(target)
            order = []
            attributes = SVGReader.attributes(target, &order)
            let copied = rules.setCopied(target)
            shape = try elementState(shape, target, &attributes, order)
            _ = rules.setCopied(copied)
            own.append(shape)
            node = target
            name = target.getLocalName()
        }
        if shape.hidden || shape.invisible {
            return
        }
        let path = SVGPath()
        path.fill = Color.black
        path.miterLimit = SVGState.miterLimit
        var operations: [PathOp]?
        if name == "text" {
            let text = try readClipText(node, shape, attributes)
            parts.read += text.operations()
            let m = shape.matrix
            if !text.clips() || m[0]*m[3] - m[1]*m[2] == 0.0 {
                return
            }
            path.text = text
        } else {
            operations = SVGReader.shapeOperations(name, attributes, shape)
            if operations!.isEmpty {
                return
            }
        }
        var hidden = false
        var wraps = [SVGClip]()     // The clip paths of the shape that are masks
        for state in own where !state.clipPath.isEmpty {
            state.clips = path.clips
            var (inner, _) = try clip(state, operations)
            hidden = hidden || state.hidden
            path.clips = state.clips
            while let wrap = inner {
                wraps.append(wrap)
                inner = wrap.within
            }
        }
        if hidden {
            return
        }
        parts.masked = parts.masked || !(path.clips ?? []).isEmpty
        var drawn = path
        for wrap in wraps {
            let group = SVGPath()
            group.group = [drawn]
            image.clipShapes.append(drawn)
            group.mask = wrap.mask
            group.maskAlpha = true
            group.flat = wrap.path
            drawn = group
        }
        parts.wrapped = parts.wrapped || !wraps.isEmpty
        guard let shapes = operations else {
            parts.texts.append(path)
            parts.maskedTexts.append(drawn)
            return
        }
        parts.maskedShapes.append(drawn)
        SVGReader.transform(shape.matrix, shapes)
        path.operations = shapes
        path.evenOdd = shape.clipEvenOdd
        parts.masked = parts.masked || name == "path" && (path.evenOdd || SVGReader.turnsBothWays(shapes))
        parts.shapes.append(path)
    }

    // Reads a text of a clip path, which is drawn in black, whatever its paints.
    private func readClipText(_ node: PDFjetXMLNode, _ shape: SVGState,
            _ attributes: [String: String]) throws -> SVGText {
        let state = shape.copy()
        state.fill = Color.black
        state.stroke = Color.transparent
        state.fillCurrent = false
        state.strokeCurrent = false
        state.fillAlpha = 1.0
        state.fillOpacity = 1.0
        state.opacity = 1.0
        state.fillGradient = nil
        state.strokeGradient = nil
        clipping = true
        let text = try readText(node, state, attributes)
        clipping = false
        return text
    }

    // Makes the clip path of its parts: one path, or what a mask draws when that
    // cannot hold them.
    private func join(_ parts: ClipParts, _ clip: SVGClip) {
        var masked = parts.masked
        let shapes = parts.shapes
        if shapes.count + parts.texts.count == 1 {
            // The clip paths of the only shape are clip paths of the element
            masked = false
            for path in parts.texts + shapes {
                clip.outer += path.clips ?? []
                path.clips = nil
            }
        }
        masked = masked || parts.wrapped || !shapes.isEmpty && !parts.texts.isEmpty
        if masked {
            clip.mask = parts.maskedTexts + parts.maskedShapes
            image.clipShapes += clip.mask!
        }
        for part in shapes {
            var operations = part.operations
            clip.path.evenOdd = part.evenOdd && shapes.count == 1
            if masked {
                operations = SVGReader.copied(operations)
            }
            if shapes.count > 1 && SVGReader.area(operations[...]) < 0.0 {
                operations = SVGReader.reversed(operations)
            }
            clip.path.operations += operations
        }
        if shapes.isEmpty {
            clip.path.parts = parts.texts
            clip.path.glyphs = parts.read
            if !masked {
                image.clipShapes += parts.texts
            }
        }
        image.clipShapes.append(clip.path)
    }

    // Clips what an element drew, the paths since before, to a clip path that had to
    // wait for it: one in objectBoundingBox units, or one that is a mask, given. The
    // bounding box of an element with text is not known until its fonts are, so there
    // one in those units is left out.
    @inline(never)
    private func clipDrawn(_ state: SVGState, _ before: Int, _ unpainted: [SVGPath], _ clip: SVGClip?) throws {
        var clip = clip
        if clip == nil {
            var operations = [PathOp]()
            let known = SVGReader.addOperations(unpainted + image.paths[before...], &operations)
            try countOperations(known ? operations.count : 0)
            guard known, let inverse = SVGGradient.inverse(state.matrix) else {
                return
            }
            SVGReader.transform(inverse, operations)
            let own = state.copy()
            own.hidden = false
            own.clips = nil
            (clip, _) = try self.clip(own, operations)
            if own.hidden {
                image.paths.removeSubrange(before...)
                return
            }
            try clipPaths(Array(image.paths[before...]), own.clips)
        }
        while let mask = clip {
            let path = image.groupSince(before)
            path.choices = state.choices
            path.mask = mask.mask
            path.maskAlpha = true
            path.flat = mask.path
            path.isolated = blended
            clip = mask.within
        }
    }

    // Adds the clip paths to those of the paths, and of what is in them.
    private func clipPaths(_ paths: [SVGPath], _ clips: [SVGPath]?) throws {
        try countOperations(paths.count, times: 1 + SVGReader.clipOperations(clips))
        for path in paths {
            path.clips = SVGReader.joined(path.clips, clips)
            if let group = path.group, path.filter == nil {
                try clipPaths(group, clips)
            }
        }
    }

    // Makes what an element drew, the paths since before, a group that its mask
    // fades: what the mask element draws, in the user space of the element,
    // inside its x, y, width and height, by its luminosity, or by its alpha for
    // a mask-type of alpha. A mask that is not there, or that is being drawn, is
    // left out; one that draws nothing hides the element. The mask is read again
    // for each element it masks, and counted as an element drawn again is. The
    // bounding box of an element with text is not known until its fonts are: a
    // mask in objectBoundingBox units is then not cut to its x, y, width and
    // height, and one whose content is in those units is left out.
    @inline(never)
    private func mask(_ state: SVGState, _ before: Int, _ unpainted: [SVGPath]) throws {
        guard let node = ids[Array(state.mask.utf8)], node.getLocalName() == "mask",
              !reusing.contains(ObjectIdentifier(node)), !drawing.contains(ObjectIdentifier(node)) else {
            return
        }
        let path = SVGPath()
        let group = Array(image.paths[before...])
        path.group = group
        if try !enterMask(node, state, path, before, unpainted) {
            return
        }
        let mask = try drawApart(node)
        if mask.isEmpty {
            return
        }
        image.clipShapes += group
        image.clipShapes += mask
        path.choices = state.choices
        path.mask = mask
        path.isolated = blended
        image.paths.append(path)
    }

    // Takes the group of the path out of the paths, puts the state that the children
    // of the mask are drawn with on the stack, and sets what of them is the mask.
    // Returns false when there is nothing more to draw: the mask is left out, or
    // nothing is inside it. It is apart from mask, which draw calls within itself,
    // for the size of its frame.
    @inline(never)
    private func enterMask(_ node: PDFjetXMLNode, _ state: SVGState, _ path: SVGPath, _ before: Int,
            _ unpainted: [SVGPath]) throws -> Bool {
        let (base, attributes) = try stateOf(node, state)
        path.maskAlpha = base.maskAlpha
        if state.maskMode == "alpha" {
            path.maskAlpha = true
        } else if state.maskMode == "luminance" {
            path.maskAlpha = false
        }
        path.maskLinear = base.linear && !path.maskAlpha
        let userSpace = SVGState.trimSpace(attributes["maskUnits"] ?? "") == "userSpaceOnUse"
        let inBox = SVGState.trimSpace(attributes["maskContentUnits"] ?? "") == "objectBoundingBox"
        var box: [Double]?      // The x, y, width and height of the bounding box
        var measured = false
        if !userSpace || inBox {
            var operations = [PathOp]()
            measured = SVGReader.addOperations(unpainted + path.group!, &operations)
            try countOperations(measured ? operations.count : 0)
            if measured {
                box = SVGReader.boundingBox(operations, state.matrix)
            }
        }
        if box == nil && measured && !userSpace {
            image.paths.removeSubrange(before...)   // In a mask of no size
            return false
        }
        if inBox && box == nil {
            return false
        }
        var x = 0.0
        var y = 0.0
        var w = 0.0
        var h = 0.0
        var known = box != nil
        if userSpace {
            let width = state.viewport[0]
            let height = state.viewport[1]
            x = state.viewportLength(attributes["x"], width, -0.1*width)
            y = state.viewportLength(attributes["y"], height, -0.1*height)
            w = state.viewportLength(attributes["width"], width, 1.2*width)
            h = state.viewportLength(attributes["height"], height, 1.2*height)
            known = width > 0.0 && height > 0.0 || w > 0.0 && h > 0.0
        } else if let box = box {
            x = box[0] + SVGGradient.fraction(attributes["x"] ?? "", -0.1)*box[2]
            y = box[1] + SVGGradient.fraction(attributes["y"] ?? "", -0.1)*box[3]
            w = SVGGradient.fraction(attributes["width"] ?? "", 1.2)*box[2]
            h = SVGGradient.fraction(attributes["height"] ?? "", 1.2)*box[3]
        }
        image.paths.removeSubrange(before...)
        if known {
            if !(w > 0.0 && h > 0.0) {
                return false    // Nothing is inside the mask
            }
            base.clips = try clipToViewport(base, x, y, w, h)
        }
        if inBox, let box = box {
            base.matrix = SVGState.multiply(base.matrix, [box[2], 0.0, 0.0, box[3], box[0], box[1]])
            base.viewport = [1.0, 1.0]
        }
        stack.append(base)
        return true
    }

    // Takes the operations back to the user space of the matrix, and returns
    // their bounding box there, its x, y, width and height, or nil for one of no
    // width or height.
    private static func boundingBox(_ operations: [PathOp], _ matrix: [Double]) -> [Double]? {
        guard let inverse = SVGGradient.inverse(matrix) else {
            return nil
        }
        SVGReader.transform(inverse, operations)
        guard let (x0, y0, x1, y1) = SVGGradient.bounds(operations), x1 > x0, y1 > y0 else {
            return nil
        }
        return [x0, y0, x1 - x0, y1 - y0]
    }

    // Adds copies of the operations of the paths, and of those in the elements
    // with a mask among them, or returns false when there is a text, whose size
    // is not known before its font is.
    private static func addOperations(_ paths: [SVGPath], _ operations: inout [PathOp]) -> Bool {
        for path in paths where !path.outside {
            if path.text != nil {
                return false
            }
            operations += copied(path.operations)
            if let group = path.group, !addOperations(group, &operations) {
                return false
            }
        }
        return true
    }

    // Sets the user space of a nested svg element, or of a symbol a use
    // element draws: moved by its x and y, and its viewBox fitted to its width
    // and height, which the use element may give, and which are those of the
    // viewport it is in unless given; a percentage is of that viewport. A
    // viewBox or a size of nothing draws nothing. What is drawn is clipped to
    // the viewport, as hidden is the overflow of these elements unless given
    // or inherit, the value of the parent; a viewport of no known size clips nothing.
    private func enterViewport(_ state: SVGState, _ attributes: [String: String], _ size: (String, String)) throws {
        if state.overflow.isEmpty {
            state.overflow = "hidden"
        }
        let width = size.0.isEmpty ? attributes["width"] ?? "" : size.0
        let height = size.1.isEmpty ? attributes["height"] ?? "" : size.1
        var w = state.viewportLength(width, state.viewport[0], state.viewport[0])
        var h = state.viewportLength(height, state.viewport[1], state.viewport[1])
        let x = state.viewportLength(attributes["x"], state.viewport[0], 0.0)
        let y = state.viewportLength(attributes["y"], state.viewport[1], 0.0)
        var m = [1.0, 0.0, 0.0, 1.0, x, y]
        let numbers = SVGState.parseNumbers(attributes["viewBox"] ?? "")
        let fitted = numbers != nil && numbers!.count == 4
        // A viewport of no known size, of an svg element with neither a size
        // nor a viewBox, leaves the viewBox as it is.
        if fitted && w == 0.0 && width.isEmpty {
            w = numbers![2]
        }
        if fitted && h == 0.0 && height.isEmpty {
            h = numbers![3]
        }
        if fitted && (numbers![2] <= 0.0 || numbers![3] <= 0.0)
                || !width.isEmpty && w <= 0.0 || !height.isEmpty && h <= 0.0 {
            state.hidden = true
            return
        }
        if !state.hidden && w > 0.0 && h > 0.0 && state.clipsOverflow() {
            state.clips = try clipToViewport(state, x, y, w, h)
        }
        guard fitted, let box = numbers else {
            state.viewport = [w, h]
            state.matrix = SVGState.multiply(state.matrix, m)
            return
        }
        let fit = SVGReader.fit(box, w, h, attributes["preserveAspectRatio"] ?? "")
        m = SVGState.multiply(m, [fit[0], 0.0, 0.0, fit[1], fit[2], fit[3]])
        m = SVGState.multiply(m, [1.0, 0.0, 0.0, 1.0, -box[0], -box[1]])
        state.viewport = [box[2], box[3]]
        state.matrix = SVGState.multiply(state.matrix, m)
    }

    // Returns the scales and the move, sx, sy, tx and ty, that fit a viewBox to a
    // viewport of the width and the height, as its preserveAspectRatio says.
    static func fit(_ box: [Double], _ w: Double, _ h: Double, _ aspect: String) -> [Double] {
        var sx = w / box[2]
        var sy = h / box[3]
        var tx = 0.0
        var ty = 0.0
        var fields = SVGState.fields(aspect)
        if !fields.isEmpty && fields[0] == "defer" {
            fields.removeFirst()
        }
        var align = Array((fields.first ?? "xMidYMid").utf8)
        if !SVGState.equal(fields.first ?? "", "none") {
            sx = SVGState.goMin(sx, sy)
            if fields.count > 1 && fields[1] == "slice" {
                sx = SVGState.goMax(w / box[2], h / box[3])
            }
            sy = sx
            if align.count != 8 {
                align = Array("xMidYMid".utf8)
            }
            tx = Double(SVGImage.alignOffset(align[1..<4], 1.0)) * (w - box[2]*sx)
            ty = Double(SVGImage.alignOffset(align[5..<8], 1.0)) * (h - box[3]*sy)
        }
        return [sx, sy, tx, ty]
    }

    // Returns the clip paths of the element and the rectangle, in the user space it is
    // in before it enters its viewport.
    func clipToViewport(_ state: SVGState, _ x: Double, _ y: Double, _ w: Double, _ h: Double) throws -> [SVGPath] {
        var b = SVGBuilder()
        b.moveTo(x, y)
        b.lineTo(x + w, y)
        b.lineTo(x + w, y + h)
        b.lineTo(x, y + h)
        b.closePath()
        SVGReader.transform(state.matrix, b.operations)
        let clip = SVGPath()
        clip.operations = b.operations
        image.clipShapes.append(clip)
        try countOperations(clip.operations.count)
        return (state.clips ?? []) + [clip]
    }

    // Reads an x, a y, a width or a height of a viewport, which may be a
    // percentage of the size of the one it is in, the given one if it has none.
    static func viewportLength(_ value: String, _ whole: Double, _ given: Double, _ fontSize: Float) -> Double {
        let value = SVGState.trimSpace(value)
        if value.isEmpty {
            return given
        }
        if isInFontUnits(value) {
            return SVGState.length(value, whole, fontSize).0
        }
        if SVGState.hasSuffix(value, "%") {
            guard let number = SVGState.parseDouble(SVGState.string(value.utf8.dropLast())),
                  number.isFinite else {
                return given
            }
            return number*whole / 100.0
        }
        return SVGState.parseCoordinate(value)
    }

    // Returns true for a length in the units of a font size.
    static func isInFontUnits(_ value: String) -> Bool {
        let value = SVGState.trimSpace(value)
        return SVGState.hasSuffix(value, "em") || SVGState.hasSuffix(value, "ex")
    }

    // Returns the font size that lengths of an element that is not drawn are of, such as
    // those of a filter, or 0 when none of them is in its units.
    func fontSizeOf(_ node: PDFjetXMLNode, _ values: [String]) throws -> Float {
        return values.contains(where: SVGReader.isInFontUnits) ? try inherited(node).fontSize : 0.0
    }

    // Returns true when subpaths of the path go round opposite ways, as those of a
    // hole do.
    private static func turnsBothWays(_ operations: [PathOp]) -> Bool {
        var first = 0.0
        var start = 0
        for i in stride(from: 1, through: operations.count, by: 1)
                where i == operations.count || operations[i].cmd == "M" {
            let area = SVGReader.area(operations[start..<i])
            if area*first < 0.0 {
                return true
            }
            if first == 0.0 && area != 0.0 {
                first = (area.sign == .minus) ? -1.0 : 1.0
            }
            start = i
        }
        return false
    }

    // Returns twice the area of the path, its sign the way it goes round, by
    // the points of its lines and curves, and closed.
    private static func area(_ operations: ArraySlice<PathOp>) -> Double {
        var area = 0.0
        var x0 = 0.0
        var y0 = 0.0
        var x = 0.0
        var y = 0.0
        func line(_ px: Double, _ py: Double) {
            area += x*py - px*y
            x = px
            y = py
        }
        for op in operations {
            if op.cmd == "M" {
                line(x0, y0)
                x0 = Double(op.x)
                y0 = Double(op.y)
                x = x0
                y = y0
                continue
            }
            if op.cmd == "C" {
                line(Double(op.x1), Double(op.y1))
                line(Double(op.x2), Double(op.y2))
            }
            line(Double(op.x), Double(op.y))
        }
        line(x0, y0)
        return area
    }

    // Returns the path going the other way round, each subpath from its end.
    // Only a clip path needs this, whose subpaths close of themselves.
    static func reversed(_ operations: [PathOp]) -> [PathOp] {
        var reversed = [PathOp]()
        var start = 0
        for end in stride(from: 1, through: operations.count, by: 1) {
            if end < operations.count && operations[end].cmd != "M" {
                continue
            }
            let last = operations[end - 1]
            reversed.append(PathOp("M", last.x, last.y))
            for i in stride(from: end - 1, to: start, by: -1) {
                let op = operations[i]
                let before = operations[i - 1]
                if op.cmd == "C" {
                    let curve = PathOp("C")
                    curve.setCubicPoints(op.x2, op.y2, op.x1, op.y1, before.x, before.y)
                    reversed.append(curve)
                } else {
                    reversed.append(PathOp("L", before.x, before.y))
                }
            }
            start = end
        }
        return reversed
    }

    // The degrees of a radian, and the radians of a degree, as Java's
    // Math.toDegrees and Math.toRadians multiply by them.
    private static let degreesPerRadian = 57.29577951308232
    static let radiansPerDegree = 0.017453292519943295

    // Returns the vertices of the path, where its markers are drawn, in its
    // user space: x, y and the angle of the path there, in degrees, which is
    // halfway between the directions in and out of a vertex in the middle.
    static func vertices(_ operations: [PathOp]) -> [[Double]] {
        var vertices = [[Double]]()     // x, y, in x, in y, out x, out y
        var x = 0.0
        var y = 0.0
        var start = 0       // The vertex where the subpath starts
        for op in operations {
            let inward: [Double]
            let out: [Double]
            if op.cmd == "M" && op.inner {
                // The moveto after Z: the next subpath starts at the vertex
                // the Z ends at, which goes on as the command after it does.
                if !vertices.isEmpty {
                    start = vertices.count - 1
                    vertices[start][4] = 0.0
                    vertices[start][5] = 0.0
                }
                x = Double(op.x)
                y = Double(op.y)
                continue
            } else if op.cmd == "M" {
                start = vertices.count
                vertices.append([Double(op.x), Double(op.y), 0.0, 0.0, 0.0, 0.0])
                x = Double(op.x)
                y = Double(op.y)
                continue
            } else if op.cmd == "C" {
                out = direction(x, y, [Double(op.x1), Double(op.y1), Double(op.x2), Double(op.y2),
                        Double(op.x), Double(op.y)])
                let back = direction(Double(op.x), Double(op.y), [Double(op.x2), Double(op.y2),
                        Double(op.x1), Double(op.y1), x, y])
                inward = [-back[0], -back[1]]
            } else {
                // A line, or Z, the line back to the start of the subpath.
                out = [Double(op.x) - x, Double(op.y) - y]
                inward = out
            }
            if vertices.isEmpty {
                continue
            }
            let last = vertices.count - 1
            if vertices[last][4] == 0.0 && vertices[last][5] == 0.0 {
                vertices[last][4] = out[0]
                vertices[last][5] = out[1]
            }
            if op.inner {
                // A point inside an elliptical arc, which is one segment of
                // the path data, as SVG 1.1 section 11.6.2 has the vertices.
                x = Double(op.x)
                y = Double(op.y)
                continue
            }
            vertices.append([Double(op.x), Double(op.y), inward[0], inward[1], 0.0, 0.0])
            if op.cmd == "Z" {
                // The vertex that closes the subpath goes on as its start does.
                let closing = vertices.count - 1
                vertices[closing][4] = vertices[start][4]
                vertices[closing][5] = vertices[start][5]
                // And its start comes from its end
                vertices[start][2] = vertices[closing][2]
                vertices[start][3] = vertices[closing][3]
            }
            x = Double(op.x)
            y = Double(op.y)
        }
        return vertices.map { v in
            [v[0], v[1], angle(v[2], v[3], v[4], v[5])]
        }
    }

    // Returns the angle of the path at a vertex, by the directions in and out of it.
    private static func angle(_ inX: Double, _ inY: Double, _ outX: Double, _ outY: Double) -> Double {
        let inLength = SVGGradient.hypot(inX, inY)
        let outLength = SVGGradient.hypot(outX, outY)
        var dx = 0.0
        var dy = 0.0
        if inLength > 0.0 {
            dx += inX / inLength
            dy += inY / inLength
        }
        if outLength > 0.0 {
            dx += outX / outLength
            dy += outY / outLength
        }
        if abs(dx) < 1e-9 && abs(dy) < 1e-9 && inLength > 0.0 {
            dx = -inY       // A path that turns back: halfway between the two
            dy = inX
            if outLength > 0.0 && inX*1e-9 < outX {
                dx = inY
                dy = -inX
            }
        }
        return atan2(dy, dx) * degreesPerRadian
    }

    // Returns the direction from x, y to the first of the points that is not
    // there, as a curve leaves its start.
    private static func direction(_ x: Double, _ y: Double, _ points: [Double]) -> [Double] {
        var i = 0
        while i + 1 < points.count {
            if points[i] != x || points[i + 1] != y {
                return [points[i] - x, points[i + 1] - y]
            }
            i += 2
        }
        return [0.0, 0.0]
    }

    // Draws the markers of a path at its vertices: the start marker at the
    // first, the end marker at the last and the mid marker at the others.
    private func drawMarkers(_ state: SVGState, _ context: SVGContext, _ vertices: [[Double]]) throws {
        let before = image.paths.count
        let last = vertices.count - 1
        for i in 0..<vertices.count {
            if i == 0 {
                try drawMarker(state.markerStart, context, vertices[i], true)
            }
            if i > 0 && i < last {
                try drawMarker(state.markerMid, context, vertices[i], false)
            }
            if i == last {
                try drawMarker(state.markerEnd, context, vertices[i], false)
            }
        }
        for path in image.paths[before...] {
            path.outside = true
        }
    }

    // Draws the marker at the vertex: its refX, refY there, turned as its
    // orient says, and its viewBox fitted to its markerWidth and
    // markerHeight, which are in units of the stroke width unless its
    // markerUnits are userSpaceOnUse. A size of nothing draws nothing. What is
    // drawn is clipped to that viewport, as hidden is the overflow of a marker
    // unless given, and the viewport is where the viewBox fitted to it leaves it.
    private func drawMarker(_ id: String, _ context: SVGContext, _ vertex: [Double], _ start: Bool) throws {
        if id.isEmpty {
            return
        }
        guard let node = ids[Array(id.utf8)], node.getLocalName() == "marker",
              !reusing.contains(ObjectIdentifier(node)) else {
            return
        }
        let copied = rules.setCopied(nil)
        defer { _ = rules.setCopied(copied) }
        guard let base = try enterMarker(node, context, vertex, start) else {
            return
        }
        stack.append(base)
        reusing.insert(ObjectIdentifier(node))
        try draw(node, true)
        reusing.remove(ObjectIdentifier(node))
        stack.removeLast()
    }

    // Returns the state that the marker is drawn in, and sets its viewport, or nil for
    // one of no size.
    @inline(never)
    private func enterMarker(_ node: PDFjetXMLNode, _ context: SVGContext, _ vertex: [Double],
            _ start: Bool) throws -> SVGState? {
        let state = context.state
        let read = try markerOf(node)
        var angle = read.angle
        if read.auto {
            angle = (start && read.reversed) ? vertex[2] + 180.0 : vertex[2]
        }
        let units = read.userSpace ? 1.0 : Double(state.strokeWidth)
        let width = SVGMarker.size(read.width, state.viewport[0], read.fontSize)
        let height = SVGMarker.size(read.height, state.viewport[1], read.fontSize)
        if width == 0.0 || height == 0.0 {
            return nil
        }
        var sx = 1.0
        var sy = 1.0
        var viewport = [0.0, 0.0, width, height]
        if let box = read.viewBox {
            if box[2] <= 0.0 || box[3] <= 0.0 {
                return nil      // A viewBox of no size draws nothing
            }
            let fit = SVGReader.fit(box, width, height, read.aspect)
            sx = fit[0]
            sy = fit[1]
            viewport = [box[0] - fit[2] / sx, box[1] - fit[3] / sy, width / sx, height / sy]
        }
        let radians = angle * SVGReader.radiansPerDegree
        let cosine = SVGState.steady(cos(radians))
        let sine = SVGState.steady(sin(radians))
        var m = SVGState.multiply(state.matrix, [cosine, sine, -sine, cosine, vertex[0], vertex[1]])
        m = SVGState.multiply(m, [units * sx, 0.0, 0.0, units * sy, 0.0, 0.0])
        m = SVGState.multiply(m, [1.0, 0.0, 0.0, 1.0,
                -SVGMarker.point(read.refX, "left", "right", viewport[2], state.viewport[0], read.fontSize),
                -SVGMarker.point(read.refY, "top", "bottom", viewport[3], state.viewport[1], read.fontSize)])
        // The marker inherits from the elements it is in, not from the path.
        let base = read.around.copy()
        base.paints = state.paints
        base.gradients = state.gradients
        base.patterns = state.patterns
        base.clips = state.clips
        base.choices = state.choices
        base.viewport = state.viewport
        base.hidden = false
        base.opacity = 1.0
        base.matrix = m
        base.context = context
        marker = viewport
        return base
    }

    // Reads the marker element.
    private func markerOf(_ node: PDFjetXMLNode) throws -> SVGMarker {
        if let marker = markers[ObjectIdentifier(node)] {
            return marker
        }
        let elements = rules.withAncestors(node)
        let around = (elements.count > 1) ? try inherited(elements[elements.count - 2]) : SVGState()
        let marker = SVGMarker(node, around)
        marker.fontSize = try fontSizeOf(node, [marker.width, marker.height, marker.refX, marker.refY])
        markers[ObjectIdentifier(node)] = marker
        return marker
    }

    // Adds a text element, with its tspan elements, as the runs of its
    // characters.
    @inline(never)
    private func addText(_ node: PDFjetXMLNode, _ state: SVGState, _ attributes: [String: String]) throws {
        let state = state.copy()
        state.shift = state.ownShift
        let text = try readText(node, state, attributes)
        let empty = text.runs.allSatisfy { $0.text.isEmpty }
        if !reusing.isEmpty {
            counted += Int64(text.runs.reduce(0) { $0 + 1 + $1.text.unicodeScalars.count })
        }
        try countOperations(text.runs.count, times: SVGReader.clipOperations(state.clips))
        let m = state.matrix
        if empty || m[0]*m[3] - m[1]*m[2] == 0.0 {
            return
        }
        let path = SVGPath()
        path.text = text
        path.clips = state.clips
        path.choices = state.choices
        image.paths.append(path)
    }

    // Returns the text of a text element, as its runs.
    private func readText(_ node: PDFjetXMLNode, _ state: SVGState, _ attributes: [String: String]) throws -> SVGText {
        let text = SVGText()
        text.matrix = state.matrix
        text.viewport = state.viewport
        try addRuns(text, node, state, attributes, stack.count + tspans)
        if text.languages {
            text.keepRuns()
        }
        text.collapseSpaces()
        try countOperations(text.spread())
        return text
    }

    // Adds the runs of a text or a tspan element. A tspan counts as a level of the
    // depth of the elements.
    private func addRuns(_ text: SVGText, _ node: PDFjetXMLNode, _ state: SVGState,
            _ attributes: [String: String], _ depth: Int) throws {
        if depth > SVGImage.MAX_DEPTH {
            throw SVGReader.depthError()
        }
        if clipping {
            try countOperations(1)
        }
        let places = text.places
        let fit = text.fit
        defer {
            text.places = places
            text.fit = fit
        }
        try beginText(text, state, attributes)
        for item in node.getContent() {
            switch item {
            case .text(let characters):
                try addRun(text, characters, state, depth)
            case .element(let child):
                guard let (next, values) = try enterText(text, child, state) else {
                    continue
                }
                let curve = text.curve
                if child.getLocalName() == "textPath" {
                    text.curve = try textCurve(child, next)
                    if text.curve == nil {
                        continue
                    }
                }
                try addRuns(text, child, next, values, depth + 1)
                text.curve = curve
            }
        }
    }

    // Returns the state and the attributes of an element in a text, or nil for one that
    // is not drawn.
    @inline(never)
    private func enterText(_ text: SVGText, _ child: PDFjetXMLNode,
            _ parent: SVGState) throws -> (SVGState, [String: String])? {
        let name = child.getLocalName()
        if name != "tspan" && name != "a" && (name != "textPath" || text.curve != nil) {
            return nil      // A title or a desc is not drawn
        }
        if !reusing.isEmpty || clipping {
            try countAttributes(child)
        }
        var order = [String]()
        var attributes = SVGReader.attributes(child, &order)
        let state = try elementState(parent, child, &attributes, order)
        state.matrix = parent.matrix        // A tspan has no transform
        state.shift = parent.shift + state.ownShift
        if !clipping {
            text.languages = text.languages || child.getAttribute("systemLanguage") != nil
            state.choices = withLanguage(child, state.choices)
        }
        if state.hidden {
            return nil
        }
        return (state, (name == "textPath") ? [:] : attributes)     // It has no x, y, dx and dy
    }

    // Adds a run of the characters, drawn as the state says.
    @inline(never)
    private func addRun(_ text: SVGText, _ characters: String, _ state: SVGState, _ depth: Int) throws {
        let run = SVGText.Run()
        run.text = characters
        run.places = text.places
        run.fit = text.fit
        run.shift = state.shift
        run.letterSpacing = state.letterSpacing
        run.wordSpacing = state.wordSpacing
        run.keepsSpaces = state.keepsSpaces
        run.fontSize = state.fontSize
        run.weight = state.fontWeight
        run.italic = state.italic
        run.family = state.fontFamily
        run.anchor = state.textAnchor
        run.baseline = state.baseline
        run.fill = state.fillCurrent ? state.color : state.fill
        run.stroke = state.strokeCurrent ? state.color : state.stroke
        run.fillAlpha = state.drawnFillAlpha()
        run.strokeAlpha = state.drawnStrokeAlpha()
        run.strokeWidth = state.strokeWidth
        run.strokeFirst = state.strokeFirst
        run.fillGradient = state.fillGradient
        run.strokeGradient = state.strokeCurrent ? nil : state.strokeGradient
        run.lineJoin = state.lineJoin
        run.miterLimit = state.miterLimit
        run.choices = state.choices
        run.curve = text.curve
        run.lines = state.lines
        if !state.invisible && !clipping && (state.fillPattern != nil || state.strokePattern != nil) {
            try setPatterns(run, state, depth)
        }
        if state.invisible {
            // It keeps its place in the text
            run.fill = Color.transparent
            run.stroke = Color.transparent
            run.invisible = true
        }
        // The lines of an element around it in the same paint are drawn with it
        for i in run.lines.indices {
            run.lines[i].own = run.lines[i].fill == run.fill && run.lines[i].alpha == run.fillAlpha
        }
        text.runs.append(run)
    }

    // Sets the patterns of the run.
    @inline(never)
    private func setPatterns(_ run: SVGText.Run, _ state: SVGState, _ depth: Int) throws {
        // The size of the text is known once its font is: until then, a box of
        // about it is for how large the tile is read
        let size = Double(state.fontSize)
        let box = [PathOp("M", 0.0, 0.0),
                PathOp("L", Float(size*0.5*Double(1 + run.text.unicodeScalars.count)), Float(size))]
        // The pattern is as deep as the tspan
        let outer = tspans
        tspans = depth - stack.count
        if let pattern = state.fillPattern, let f = try patternFill(pattern, state, nil, box) {
            run.fillPattern = f
            run.fill = Color.black      // Not drawn: the pattern is
            run.fillAlpha = state.fillOpacity * state.opacity
        }
        if let pattern = state.strokePattern, state.strokeWidth > 0.0,
                let f = try patternFill(pattern, state, nil, box) {
            run.strokePattern = f
            if run.stroke == Color.transparent {    // Or the color after the pattern
                run.stroke = Color.black
            }
            run.strokeAlpha = state.strokeOpacity * state.opacity
        }
        tspans = outer
    }

    // Reads a list of the lengths of a text, NaN for one it cannot read, whose
    // percentages are of the whole.
    private static func textLengths(_ value: String?, _ whole: Double, _ state: SVGState) -> [Double] {
        guard let value = value, !value.isEmpty else {
            return []
        }
        return SVGState.list(value).map { field in
            let (length, ok) = state.length(field, whole)
            return ok ? length : Double.nan
        }
    }

    // Reads a length, and returns NaN for one it cannot read or a percentage.
    static func textLength(_ value: String, _ state: SVGState) -> Double {
        let (length, ok) = state.length(value, Double.nan)
        return ok ? length : Double.nan
    }

    // Adds to the text what the element says of its characters: their places and its
    // textLength. They are taken away again when the text is as it was.
    private func beginText(_ text: SVGText, _ state: SVGState, _ attributes: [String: String]) throws {
        let places = SVGText.Places([
            SVGReader.textLengths(attributes["x"], state.viewport[0], state),
            SVGReader.textLengths(attributes["y"], state.viewport[1], state),
            SVGReader.textLengths(attributes["dx"], state.viewport[0], state),
            SVGReader.textLengths(attributes["dy"], state.viewport[1], state),
        ])
        if let value = attributes["rotate"], !value.isEmpty {
            places.rotate = SVGState.list(value).map { field in
                let angle = SVGState.parseDouble(field) ?? 0.0
                return angle.isInfinite ? 0.0 : angle
            }
        }
        let count = places.at.reduce(places.rotate.count) { $0 + $1.count }
        if count > 0 {
            text.places.append(places)
        }
        if let value = attributes["textLength"], !value.isEmpty {
            let (length, ok) = state.length(value, state.viewport[0])
            if ok && length > 0.0 {
                text.fit = SVGText.Fit(length,
                        SVGState.trimSpace(attributes["lengthAdjust"] ?? "") == "spacingAndGlyphs", text.fit)
            }
        }
        try countOperations(count)
    }
}

extension SVGState {
    // SVGReader.viewportLength for the font size of the element.
    func viewportLength(_ value: String?, _ whole: Double, _ given: Double) -> Double {
        guard let value = value else {
            return given
        }
        return SVGReader.viewportLength(value, whole, given, fontSize)
    }
}

/// Builds the PDF path operations of a shape.
struct SVGBuilder {
    var operations = [PathOp]()
    private var x0 = 0.0    // The start of the subpath
    private var y0 = 0.0

    init() {
    }

    mutating func moveTo(_ x: Double, _ y: Double) {
        x0 = x
        y0 = y
        operations.append(PathOp("M", Float(x), Float(y)))
    }

    mutating func lineTo(_ x: Double, _ y: Double) {
        operations.append(PathOp("L", Float(x), Float(y)))
    }

    mutating func curveTo(_ x1: Double, _ y1: Double,
            _ x2: Double, _ y2: Double, _ x: Double, _ y: Double) {
        let op = PathOp("C")
        op.setCubicPoints(Float(x1), Float(y1), Float(x2), Float(y2), Float(x), Float(y))
        operations.append(op)
    }

    mutating func closePath() {
        operations.append(PathOp("Z", Float(x0), Float(y0)))
    }

    // Adds the ellipse as four cubic curves, from its right end.
    mutating func ellipse(_ cx: Double, _ cy: Double, _ rx: Double, _ ry: Double) {
        let kx = SVGReader.kappa * rx
        let ky = SVGReader.kappa * ry
        moveTo(cx + rx, cy)
        curveTo(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry)
        curveTo(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy)
        curveTo(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry)
        curveTo(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy)
        closePath()
    }
}

/// What a clipPath element clips to: a path, the union of its shapes, or its texts
/// when it has none, and the clip paths of its own, inside which it is. What a path
/// cannot hold, several shapes of which one is even-odd or has a clip path of its own,
/// or shapes and texts, is what a mask draws.
final class SVGClip {
    let path = SVGPath()
    var outer = [SVGPath]()
    var mask: [SVGPath]?
    var within: SVGClip?    // The clip path of the clip path, when that is a mask too, or nil
}

/// What the attributes of a marker element say, read once however many vertices have
/// it, and the state of the element it is in.
final class SVGMarker {
    let auto: Bool
    let reversed: Bool
    let angle: Double
    let userSpace: Bool
    let width: String
    let height: String
    let viewBox: [Double]?
    let aspect: String
    let refX: String
    let refY: String
    var fontSize: Float = 0.0   // Of the marker element, when one of these is in its units
    let around: SVGState

    init(_ node: PDFjetXMLNode, _ around: SVGState) {
        func short(_ name: String) -> String {
            return SVGState.trimSpace(SVGReader.short(node.getAttribute(name) ?? ""))
        }
        width = short("markerWidth")
        height = short("markerHeight")
        aspect = short("preserveAspectRatio")
        refX = short("refX")
        refY = short("refY")
        userSpace = short("markerUnits") == "userSpaceOnUse"
        let orient = short("orient")
        reversed = orient == "auto-start-reverse"
        auto = orient == "auto" || reversed
        angle = auto ? 0.0 : SVGState.parseAngle(orient) ?? 0.0
        let box = SVGState.parseNumbers(node.getAttribute("viewBox") ?? "")
        viewBox = (box?.count == 4) ? box : nil
        self.around = around
    }

    // Reads the refX or the refY, which may be a word, for a part of the marker, or a
    // percentage of the viewport it is in.
    static func point(_ value: String, _ least: String, _ most: String, _ size: Double, _ whole: Double,
            _ fontSize: Float) -> Double {
        switch value {
        case least:
            return 0.0
        case "center":
            return size / 2.0
        case most:
            return size
        default:
            return SVGReader.viewportLength(value, whole, 0.0, fontSize)
        }
    }

    // Reads the markerWidth or the markerHeight: 3 unless given.
    static func size(_ value: String, _ whole: Double, _ fontSize: Float) -> Double {
        if value.isEmpty {
            return 3.0
        }
        let size = SVGReader.viewportLength(value, whole, 0.0, fontSize)
        return (size > 0.0) ? size : 0.0
    }
}   // End of SVGReader.swift
