/**
 * SVGImage.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/**
 * Used to embed SVG images in the PDF document.
 */
public class SVGImage : Drawable {
    var x: Float = 0.0  // location x
    var y: Float = 0.0  // location y
    var w: Float = 0.0  // SVG width
    var h: Float = 0.0  // SVG height
    var viewBox = ""
    var preserveAspectRatio = ""
    private var inUnits = false     // A size in a unit such as mm, and no viewBox
    var paths = [SVGPath]()
    var uri: String?
    var key: String?
    var language: String?
    var actualText: String?
    var altDescription: String?
    private var font: Font?
    private var boldFont: Font?
    // The italic, bold italic and monospace fonts Markdown gives the image,
    // with its regular and bold ones, so that its text keeps the style the
    // SVG asks for in the fonts of the document (setMarkdownFonts)
    private var italicFont: Font?
    private var boldItalicFont: Font?
    private var monoFont: Font?

    // While the file is read: the elements by the bytes of their ids, the
    // clip paths of the image, and the elements drawn again by a use element
    // or as a marker, which are not drawn inside themselves; the rules of its
    // style sheet, the states of the elements open, and whether the svg
    // element of the document is still to come.
    private(set) var ids = [[UInt8]: PDFjetXMLNode]()
    var clipShapes = [SVGPath]()
    var reusing = Set<ObjectIdentifier>()
    var drawing = Set<ObjectIdentifier>()   // The element being drawn and those it is in
    var blended = false     // Whether something in the element being read is blended with what is outside it
    private var reused = 0
    private var counted = 0
    private var attributeText = 0   // The characters of attributes counted by MAX_ATTRIBUTE_TEXT
    private var patternRuns = [PatternRun]()    // Of the text being read
    private var tspans = 0          // How deep the tspan is whose pattern is read
    private var useSize: (String, String)?  // The width and the height of the use element of the element drawn next
    private var marker: [Double]?           // The viewport of the marker drawn next, in its user space
    private var clipping = false    // A text of a clip path is read, for each element it clips
    private var switchOf = [ObjectIdentifier: Switch]()
    private var testOf = [ObjectIdentifier: Switch]()
    var switches = [Switch]()
    private var shadingPieces = 0   // The pieces of the shadings of its gradients, MAX_IMAGE_PIECES at most
    private var drawnPieces = 0     // The same, with those of its texts, as it is drawn
    // What the patterns draw, whose paths are among the clip paths, and what they
    // draw by its node, scale and viewport while the file is read; the forms of
    // those drawn since drawOn, and whether one is being drawn, which can be
    // outside the image
    var tiles = [SVGTile]()
    var tileOf = [SVGTile.Key: SVGTile]()
    var drawnTiles = [ObjectIdentifier: PageForm]()
    var inTile = false
    // What the filters draw, once it is drawn, the pictures of them, and what
    // SVGRaster.MAX_WORK limits
    var filtered: [SVGPath: [SVGFilterPart]]?
    var filterPictures = [SVGFilterPictureKey: SVGPictureData]()
    var filterWork: Int64 = 0
    // The new colors that filters give what is drawn, and the texts in them, placed
    // as the others are
    var recolorings: SVGRecoloring?
    var recoloredTexts = [SVGPath]()
    // The elements that those of the gradients and the patterns name by href, nil
    // for none, while the file is read
    var targetOf = [ObjectIdentifier: PDFjetXMLNode?]()
    // The pictures while the file is read, nil for one that is not drawn, by
    // their image elements and by their hrefs, and their pixels, which
    // MAX_PIXELS limits
    var pictureOf = [ObjectIdentifier: SVGPictureData?]()
    var pictures = [String: SVGPictureData?]()
    var pixels: Int64 = 0
    // The filters by the bytes of their ids, nil for one that is not drawn, those
    // of the filter properties, and the paths of the textPath elements, nil for
    // none, while the file is read
    var filters = [[UInt8]: SVGFilter?]()
    var functions = [SVGFilter.FunctionsKey: SVGFilter?]()
    var curves = [SVGCurve.Key: SVGCurve?]()
    var rules = SVGStyleSheet(nil)
    var stack = [SVGState]()
    private var root = true
    // The elements drawn again, by use elements and as markers, at most: a
    // use of a group of uses, and so on, draws ten to the power of the
    // number of groups, as an XML of entities in entities does.
    static let MAX_REUSED = 1000000
    // The path operations drawn again, by use elements and as markers, and
    // written for the clip paths of what is drawn, at most: a use of a path of N
    // operations was N operations for each element counted by the limit above,
    // 506 MB for a file of 200 KB, and a clip path of N operations is read for
    // every element it clips and written for every path in it, 800 MB of page
    // for 320 KB (review of 30 October 2026). The operations of a file drawn
    // once are not counted: they grow with the file.
    static let MAX_OPERATIONS = 4000000
    // The characters of attributes read again, at most: those of the elements
    // drawn again, by use elements and as markers, and of the clipPath
    // elements, their shapes and the tspans of their texts, read for each
    // element they clip. Each reading sets the properties, classes, styles and
    // transforms again: a use of an element of N attributes cost N for each
    // element counted by MAX_REUSED, and no operation, 24 s for 249 KB (review
    // of 16 November 2026). An attribute counts as it is written, its name, its
    // value, the = and the quotes, and a space; the limit is the most a file
    // holds. The attributes of a file read once are not counted: they grow
    // with the file.
    // Path data, the d of a path and the points of a polyline or a polygon,
    // counts a quarter of its characters, about 4 for each operation
    // MAX_OPERATIONS counts: counted whole, a path of 1,000 operations used
    // 1,700 times, 73 KB drawn in 2 s, was refused, and a quarter still
    // refuses path data padded with spaces or long numbers, few operations and
    // many characters, at 80,000,000 characters read again (review of 16
    // November 2026).
    static let MAX_ATTRIBUTE_TEXT = 20000000
    // How deep the elements being drawn may nest, by groups, use elements and
    // markers, a state on the stack for each: a chain of use elements is flat in
    // the file, so the limit of the XML parser does not see it, and each level
    // is a call. The number is the same in the four ports and leaves every one
    // of them room on a stack of 512 KB, where a level takes 7.8 KB of a debug
    // build of Swift (review of 30 October 2026).
    static let MAX_DEPTH = 48

    // The elements whose content is not drawn where it is, but used by other
    // elements, which PDFjet does not draw.
    private static let templates: Set<String> = [
        "defs", "clipPath", "mask", "pattern", "symbol",
        "marker", "linearGradient", "radialGradient",
    ]

    /**
     * Used to embed SVG images in the PDF document.
     *
     * - Parameter fileAtPath: the path to the SVG file.
     */
    public convenience init?(fileAtPath: String) throws {
        guard FileManager.default.fileExists(atPath: fileAtPath),
                let fileStream = InputStream(fileAtPath: fileAtPath) else {
            return nil  // cannot open file
        }
        // This constructor owns the stream it created, so it closes it
        // once reading is done. (Deferred until after self.init returns,
        // since reading happens inside the designated initializer.)
        defer { fileStream.close() }
        try self.init(stream: fileStream)
    }

    /**
     * Used to embed SVG images in the PDF document.
     *
     * It draws the <path>, <rect>, <circle>, <ellipse>, <line>, <polyline>
     * and <polygon> elements, in groups or not, with their transforms, and
     * the fill, stroke, stroke-width, stroke-dasharray, stroke-dashoffset,
     * fill-rule, stroke-linecap, stroke-linejoin, stroke-miterlimit, opacity,
     * fill-opacity, stroke-opacity, visibility, paint-order, clip-path, mask
     * and markers they have or
     * inherit, as attributes, in a style attribute or in the rules of a
     * <style> element, wherever it is, for the names of elements, ids, classes
     * and *, one or several together, in others or, with >, directly in them;
     * an @media and the like are left out, and so is a value of a property of
     * more than 4096 bytes. It draws the elements a <use>
     * element names, a <symbol> at the size of the <use>, a
     * nested <svg> at its x, y and viewBox, the first child of a <switch> that
     * it can draw and whose systemLanguage has the language of the PDF, which
     * is known when the image is drawn, and, of any element, one whose
     * systemLanguage has that language or that has none, and <text> and <tspan> elements with
     * their x, y, dx, dy, font-size, font-weight, text-anchor and
     * dominant-baseline, in the font set with setFont and setBoldFont, or
     * else in the fonts PDFjet carries, embedded: IBM
     * Plex Sans for sans-serif, Helvetica, Arial and the like, IBM Plex Serif
     * for serif, Times and the like, Cascadia Mono for monospace, Courier and
     * the like, regular, semibold or bold, upright or italic, as the
     * font-family, font-weight and font-style of the text ask. A
     * linearGradient or radialGradient fill or stroke is drawn as a gradient of
     * the PDF, a shading, with its stops, gradientUnits, gradientTransform,
     * spreadMethod and the attributes and stops it takes by href; stops of
     * different opacities fade it, through a soft mask (opaque in PDF/A-1,
     * which has no transparency). The stroke of a text is drawn as a gradient
     * in a soft mask, and in PDF/A-1 in the mean color of the stops. The
     * width, height,
     * viewBox and preserveAspectRatio of the <svg> element
     * give the size of the image, and what is drawn outside it is cut off, as
     * a browser does, and so is what a <symbol>, a <marker> or a nested <svg> draws
     * outside its viewport, unless its overflow is visible or auto.
     * A width or height in px, or with no unit, is that many points, where a
     * browser draws a px as three quarters of a point: a 24 px icon is 24
     * points wide, as in earlier releases. A size in in, mm, cm, pt or pc is
     * exact, so use one of those when the printed size matters.
     * A <clipPath> clips
     * with its shapes or, when it has none, with its <text> elements, in those
     * fonts, by the text rendering mode 7 of a PDF. A text cannot be in one path
     * with other shapes, as a text object holds no path and clip paths do not
     * add up, so the texts of a <clipPath> that has shapes too are left out, and
     * the glyphs of a text clip by the nonzero rule, whatever its clip-rule. The
     * shapes of a <clipPath> of several are one path, their union, by the nonzero
     * rule, so a clip-rule of evenodd is drawn only in a <clipPath> of one shape:
     * clip paths in a PDF only intersect and a path has one rule, so even-odd
     * shapes in one union would have to be cut where they cross, and a soft mask,
     * which PDF/A-1 forbids, is not used for it. A <mask> fades what its
     * element draws, as one group, by the luminosity or, with a mask-type of
     * alpha, the alpha of what is in it, in its maskUnits and
     * maskContentUnits; PDF/A-1 has no transparency, so there the element is
     * drawn whole. A <pattern> fills or strokes as a tiling pattern of the PDF,
     * with its units, transform, viewBox and what it takes by href; the stroke
     * of a text is drawn in the mean color of the pattern in PDF/A-1, and tiles
     * of less than a tenth of a point are not drawn. An <image> draws the PNG,
     * JPEG or BMP picture that is in the file itself, a data URL in base64:
     * PDFjet does not open the files and addresses an SVG names. A picture with
     * transparency is refused in PDF/A-1, as an Image is. An opacity fades what
     * an element draws as one group too,
     * but for the fill and the stroke of one shape, each faded by itself.
     * A <textPath> places the letters of its text along the path its href
     * names, or that of its path attribute, by its startOffset and its side, and
     * those past the ends of the path are not drawn. A <filter> draws shadows,
     * blurs and changes of color: its feGaussianBlur, feDropShadow, feOffset,
     * feFlood, feComposite, feMerge, feMorphology, feBlend, feColorMatrix and
     * feComponentTransfer; and so do all the functions of a filter property, such
     * as drop-shadow, blur, grayscale and sepia. A change of color changes the
     * colors of the shapes, the texts and the pictures, and none becomes a picture
     * for it: a JPEG stays in the PDF as it is, drawn through a function, but for a
     * CMYK one, whose colors do not change. An alpha made of the colors, as by
     * luminanceToAlpha, is not drawn. What is blurred is a
     * picture under the element or over it, of 72 to 360 pixels to the inch, and
     * the element itself is drawn as it is without one. The steps of other kinds
     * are left out, an element that would not be drawn without them is drawn as
     * it is, and so is a picture blurred in its own colors. PDF/A-1 has no
     * transparency, so there only the element is drawn. An image with more
     * shadows and blurs than can be drawn in some seconds has coarser ones, and
     * then the PDF is not completed. The mix-blend-mode of an element mixes it
     * with what is under it in the image, not with what is on the page under the
     * image, and up to the element it is in that has an opacity, a clip-path, a
     * mask, a filter, a blend mode or the isolation isolate, as in a browser;
     * plus-lighter, and the blend mode of a tspan, are not drawn, what a filter
     * blurs in its own colors is blurred without blend modes, and PDF/A-1 has
     * none. It
     * throws for a file that nests what it draws more than
     * 48 deep, or that draws more than 4,000,000 path operations again, by use
     * elements, markers, clip paths and masks, or reads more than 20,000,000
     * characters of attributes again for them, or whose PNG and BMP pictures
     * have more than 50,000,000 pixels.
     *
     * - Parameter stream: the input stream.
     */
    public init(stream: InputStream) throws {
        // The caller retains ownership of the stream — we read from it
        // but do not close it, consistent with the Java and .NET editions.
        stream.open()
        var bytes = [UInt8]()
        var buffer = [UInt8](repeating: 0, count: 4096)
        // Up to the 20 MB a document may be and one byte more, which the
        // parser refuses: a larger stream, or one that does not end, is not
        // read into memory to the end.
        while bytes.count <= PDFjetXMLParser.MAX_SIZE && stream.hasBytesAvailable {
            let read = stream.read(&buffer, maxLength: buffer.count)
            if read <= 0 {
                break
            }
            bytes.append(contentsOf: buffer[0..<read])
        }
        // A stream that cannot be read, as one of a missing file, was an
        // empty SVG (review of 17 October 2026)
        if stream.streamStatus == .error {
            throw stream.streamError ?? PDFjetError(message: "Cannot read the stream.")
        }

        let document: PDFjetXMLNode
        do {
            document = try PDFjetXMLParser.parseSkippingDoctype(bytes)
        } catch let error as PDFjetXMLError {
            throw PDFjetError(message: "parsing SVG: " + error.message)
        }
        rules = SVGStyleSheet(document)
        // The first element of an id, in the order of the document, is the
        // one it names, as getElementById finds it: an element in a group
        // before another of its id, not the one less deep. A stack, not
        // recursion.
        var elements = [document]
        while let element = elements.popLast() {
            if let id = element.getAttribute("id"), ids[Array(id.utf8)] == nil {
                ids[Array(id.utf8)] = element
            }
            if element.getLocalName() == "style" {
                rules.add(SVGRule.parseStyleSheet(element.getText()))
            }
            elements.append(contentsOf: element.getChildren().reversed())
        }
        var svg = SVGState()
        svg.paints = try gradientColors()
        svg.gradients = try readGradients()
        let patterns = readPatterns()
        svg.patterns = patterns.isEmpty ? nil : patterns
        stack = [svg]
        try draw(document, false)
        if blended {    // With what is in the image, not with the page under it
            isolate(0)
            blended = false
        }
        try processPaths(paths)
        ids = [:]
        reusing = []
        drawing = []
        rules = SVGStyleSheet(nil)
        stack = []
        tileOf = [:]
        pictureOf = [:]
        targetOf = [:]
        pictures = [:]
        filters = [:]
        functions = [:]
        curves = [:]
        for pattern in patterns.values {
            pattern.node = nil      // The fills of texts keep the pattern, not the document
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
            while i < 10, let node = gradient, SVGImage.isGradient(node) {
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
            var state = SVGState()
            state.fill = Color.black    // stop-color is black unless given
            if let color = stop.getAttribute("stop-color") {
                try state.setProperty("fill", color)
            }
            for (name, value) in try stopDeclarations(stop) where name == "stop-color" {
                try state.setProperty("fill", value)
            }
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
        stops.next = SVGImage.href(node).flatMap { ids[Array($0.utf8)] }
        return stops
    }

    // Returns the declarations for a stop: those of the rules for it, and then
    // those of its style.
    func stopDeclarations(_ stop: PDFjetXMLNode) throws -> [(String, String)] {
        var declarations = [(String, String)]()
        for rule in try rules.forElement(stop) {
            declarations += rule.declarations
        }
        return declarations + SVGState.parseDeclarations(stop.getAttribute("style") ?? "")
    }

    static func isGradient(_ node: PDFjetXMLNode) -> Bool {
        let name = node.getLocalName()
        return name == "linearGradient" || name == "radialGradient"
    }

    // Returns the id that the href of an element names, #id, or nil.
    static func href(_ node: PDFjetXMLNode) -> String? {
        let scalars = hrefValue(node).unicodeScalars
        guard scalars.first == "#", scalars.count > 1 else {
            return nil
        }
        return String(scalars.dropFirst())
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

    // Counts an element drawn again, and throws when there are too many.
    private func countReused() throws {
        reused += 1
        if reused > SVGImage.MAX_REUSED {
            throw PDFjetError(message:
                "The SVG draws more than \(SVGImage.MAX_REUSED) elements again, with use elements or markers.")
        }
    }

    // The attributes of no namespace of the element, and their order:
    // xlink:href, xml:space and the namespaces' own declarations, xmlns:...,
    // are not read.
    static func attributes(_ node: PDFjetXMLNode, _ order: inout [String]) -> [String: String] {
        var attributes = [String: String]()
        for (name, value) in node.getAttributes() where !name.unicodeScalars.contains(":") {
            attributes[name] = value
            order.append(name)
        }
        return attributes
    }

    // Counts the characters of the attributes of an element read again, and
    // throws when there are too many.
    func countAttributes(_ node: PDFjetXMLNode) throws {
        for (name, value) in node.getAttributes() {
            if name == "d" || name == "points" {
                // Path data: a quarter of its characters
                attributeText += value.unicodeScalars.count / 4
                continue
            }
            if SVGState.hasSuffix(name, "href") && node.getLocalName() == "image" {
                continue    // The data of a picture, which is read once
            }
            attributeText += 4 + name.unicodeScalars.count + value.unicodeScalars.count
        }
        if attributeText > SVGImage.MAX_ATTRIBUTE_TEXT {
            throw PDFjetError(message: "The SVG reads more than \(SVGImage.MAX_ATTRIBUTE_TEXT)"
                    + " characters of attributes again, with use elements, markers, clip paths or masks.")
        }
    }

    // Counts operations drawn again or written again, and throws when there
    // are too many.
    func countOperations(_ count: Int) throws {
        counted += count
        if counted > SVGImage.MAX_OPERATIONS {
            throw PDFjetError(message: "The SVG draws more than \(SVGImage.MAX_OPERATIONS)"
                    + " path operations again, with use elements, markers, clip paths or masks.")
        }
    }

    // Returns the operations written for the clip paths of one path, and of
    // a run of a text.
    static func clipOperations(_ clips: [SVGPath]?) -> Int {
        return (clips ?? []).reduce(0) { $0 + $1.operations.count + $1.glyphs }
    }

    // The error of elements nested too deep.
    private static func depthError() -> PDFjetError {
        return PDFjetError(message:
            "The SVG nests elements, use elements and markers more than \(MAX_DEPTH) deep.")
    }

    // Draws the element, then the ones in it, in the order of the document. An
    // element that is used, by a use element or as a marker, is drawn even where it is a
    // template, as a symbol or a marker is.
    // draw calls itself for each element in another, up to MAX_DEPTH deep, so
    // the state of an element and the work done with it are in the functions
    // it calls, whose frames are gone when it goes on to the children. A frame
    // of draw that held them took 10 KB of stack in a debug build, and an SVG
    // of 45 nested elements stopped a debug build on a thread of 512 KB, the
    // size of the threads other than the main one on macOS (11 December 2026).
    func draw(_ node: PDFjetXMLNode, _ used: Bool) throws {
        let before = paths.count
        let outer = setBlended(false)
        let (masked, own) = try drawElement(node, used)
        if let masked = masked, paths.count > before {
            try filter(masked, before)
            try mask(masked, before)
        }
        composite(own, before, outer)
    }

    // Fades what an element drew, the paths since before, by its opacity: more
    // than one as one group, so that shapes that overlap fade as one, and one by
    // its own. A shape with a fill and a stroke is one here, and its stroke shows
    // half of the fill under it: a group for each would make a chart of
    // thousands of circles several times larger.
    @inline(never)
    func fade(_ opacity: Float, _ before: Int) {
        if paintedSince(before).0 > 1 {
            groupSince(before)
        }
        for path in paths[before...] {
            path.opacity *= opacity
            path.fillAlpha *= opacity
            path.strokeAlpha *= opacity
            if path.fillAlpha == 0.0 {
                path.fill = Color.transparent
            }
            if path.strokeAlpha == 0.0 {
                path.stroke = Color.transparent
            }
            if let text = path.text {
                for run in text.runs {
                    run.fillAlpha *= opacity
                    run.strokeAlpha *= opacity
                }
            }
        }
    }

    // A run of a text that a pattern fills or strokes, and its state.
    private struct PatternRun {
        let run: SVGText.Run
        let pattern: SVGPattern
        let stroke: Bool
        let state: SVGState
        let depth: Int

        // Sets what the pattern is drawn with.
        @inline(never)
        func set(_ f: SVGPatternFill) {
            if !stroke {
                run.fillPattern = f
                run.fill = Color.black      // Not drawn: the pattern is
                run.fillAlpha = state.fillOpacity * state.opacity
                return
            }
            run.strokePattern = f
            if run.stroke == Color.transparent {    // Or the color after the pattern
                run.stroke = Color.black
            }
            run.strokeAlpha = state.strokeOpacity * state.opacity
        }
    }

    // The state of an element with a mask or a filter, kept out of the frames of draw.
    private final class Masked {
        let state: SVGState

        init(_ state: SVGState) {
            self.state = state
        }
    }

    // Draws what an element drew, the paths since before, by its filter, if any.
    @inline(never)
    private func filter(_ masked: Masked, _ before: Int) throws {
        if masked.state.filter != nil {
            try addFilter(masked.state, before)
        }
    }

    // Draws the element for draw, and returns its state when it has a mask or a
    // filter, and how what it draws is composited.
    private func drawElement(_ node: PDFjetXMLNode, _ used: Bool) throws -> (Masked?, SVGCompositing) {
        if stack.count + tspans > SVGImage.MAX_DEPTH {
            throw SVGImage.depthError()
        }
        drawing.insert(ObjectIdentifier(node))
        defer {
            drawing.remove(ObjectIdentifier(node))
        }
        let name = node.getLocalName()
        let (values, masked, own) = try enter(node, name, used)
        defer {
            stack.removeLast()
        }

        if name == "text" {
            if !stack[stack.count - 1].hidden {
                try addText(node, stack[stack.count - 1], values)
            }
            return (masked, own)
        }
        if name == "use" {
            try drawUse(node, values)
            return (masked, own)
        }
        try drawShape(node, name, values)

        if name == "switch" {
            try drawSwitch(node)
        } else {
            for child in node.getChildren() {
                try draw(child, false)
            }
        }
        return (masked, own)
    }

    // Puts the state of the element, from its parent's and its attributes, on
    // the stack, and returns its attributes, the state when it has a mask or
    // a filter, and how what it draws is composited, which is not in the state.
    @inline(never)
    private func enter(_ node: PDFjetXMLNode, _ name: String,
            _ used: Bool) throws -> ([String: String], Masked?, SVGCompositing) {
        if !reusing.isEmpty {
            try countReused()
            try countAttributes(node)
        }
        var order = [String]()
        let values = SVGImage.attributes(node, &order)
        var state = try elementState(stack[stack.count - 1], node, values, order)
        if SVGImage.templates.contains(name) && !used {
            state.hidden = true
        }
        state.choices = withLanguage(node, state.choices)
        var own = SVGCompositing()
        own.opacity = state.opacity
        own.isolates = state.opacity != 1.0 || state.clipPath != nil || state.mask != nil || state.filter != nil
                || state.isolated
        if name != "marker" {   // It is not blended, as in a browser
            own.blend = state.blend
            own.isolates = own.isolates || own.blend != .NORMAL
        }
        state.opacity = 1.0
        if state.clipPath != nil && !state.hidden {
            try clip(&state)
        }
        let masked = (state.mask != nil || state.filter != nil) ? Masked(state) : nil
        let size = useSize
        useSize = nil
        let viewport = marker
        marker = nil
        if name == "svg" && root {
            root = false
            // The width and the height in points, and 0 for a length that
            // PDFjet cannot read, a percentage among them, which leaves the
            // size to the viewBox.
            w = SVGState.parseLength(values["width"] ?? "") ?? 0.0
            h = SVGState.parseLength(values["height"] ?? "") ?? 0.0
            // viewbox in lower case when there is no viewBox, as an
            // HTML page's parser reads an inline svg, whose files keep it
            viewBox = values["viewBox"] ?? values["viewbox"] ?? ""
            preserveAspectRatio = values["preserveAspectRatio"] ?? ""
            inUnits = viewBox.isEmpty && w > 0.0 && h > 0.0
                    && (SVGImage.hasUnit(values["width"] ?? "") || SVGImage.hasUnit(values["height"] ?? ""))
            if let box = SVGState.parseNumbers(viewBox), box.count == 4 {
                state.viewport = [box[2], box[3]]
            } else {
                state.viewport = [Double(w), Double(h)]
            }
            if inUnits {
                state.viewport = [Double(w / SVGImage.pixel), Double(h / SVGImage.pixel)]
            }
        } else if name == "svg" || name == "symbol" && used {
            try enterViewport(&state, values, size)
        } else if let viewport = viewport {
            if state.overflow == nil {
                state.overflow = "hidden"
            }
            if !state.hidden && state.clipsOverflow() {
                try clipToViewport(&state, viewport[0], viewport[1], viewport[2], viewport[3])
            }
        }
        stack.append(state)
        return (values, masked, own)
    }

    @inline(never)
    private func drawUse(_ node: PDFjetXMLNode, _ values: [String: String]) throws {
        let state = stack[stack.count - 1]
        // A use of an element being drawn, one the use is in, is a
        // circular reference, which SVG 1.1 section 5.6 makes an error,
        // and is not drawn.
        if let target = SVGImage.href(node).flatMap({ ids[Array($0.utf8)] }), !state.hidden,
                !reusing.contains(ObjectIdentifier(target)), !drawing.contains(ObjectIdentifier(target)) {
            // The element is drawn as a child of the use element, moved
            // by its x and y.
            var parent = state
            parent.matrix = SVGState.multiply(state.matrix, [
                    1.0, 0.0, 0.0, 1.0, SVGImage.number(values, "x"), SVGImage.number(values, "y")])
            stack.append(parent)
            reusing.insert(ObjectIdentifier(target))
            useSize = (values["width"] ?? "", values["height"] ?? "")
            try draw(target, true)
            reusing.remove(ObjectIdentifier(target))
            stack.removeLast()
        }
    }

    @inline(never)
    private func drawShape(_ node: PDFjetXMLNode, _ name: String, _ values: [String: String]) throws {
        var state = stack[stack.count - 1]
        let operations = try SVGImage.shapeOperations(name, values)
        var count = reusing.isEmpty ? 0 : operations.count
        if !state.hidden && !operations.isEmpty {
            count += SVGImage.clipOperations(state.clips) + (state.dashArray?.count ?? 0)
        }
        try countOperations(count)
        if name == "line" {
            state.fill = Color.transparent  // A line has no inside to fill
            state.fillCurrent = false
            state.fillPattern = nil
        }
        var vertices: [[Double]]?
        if !state.hidden && !state.invisible && !operations.isEmpty
                && (state.markerStart != nil || state.markerMid != nil || state.markerEnd != nil)
                && (name == "path" || name == "line" || name == "polyline" || name == "polygon") {
            vertices = SVGImage.vertices(operations)    // Before addPath moves the points
        }
        if name == "image" {
            try addPicture(state, node, values)
        }
        if let path = newPath(state, operations) {
            if state.fillPattern != nil || state.strokePattern != nil {
                try addPatterns(path, state)
            }
            addPath(path, state)
        }
        if let vertices = vertices {
            try drawMarkers(state, vertices)
        }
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

    // Returns the primary subtags of the languages of a systemLanguage, a list
    // split by commas. That of an empty one has none: it matches no language,
    // as SVG says.
    static func languages(_ value: String) -> [String] {
        var languages = [String]()
        for language in value.components(separatedBy: ",") {
            if !language.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                languages.append(primaryLanguage(language))
            }
        }
        return languages
    }

    // Returns the primary subtag of a language, en-US's en, in lower case, and
    // en for no language.
    private static func primaryLanguage(_ language: String) -> String {
        var language = language.trimmingCharacters(in: .whitespacesAndNewlines)
        if let dash = language.firstIndex(of: "-") {
            language = String(language[..<dash])
        }
        return language.isEmpty ? "en" : language.lowercased()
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
            switches.append(found!)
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
            switches.append(test!)
        }
        return (choices ?? []) + [Choice(of: test!, child: 0)]
    }

    // Returns the paths drawn in the language of the PDF, those in a child of a
    // switch that is not chosen left out.
    private func chosenPaths(_ language: String) -> [SVGPath] {
        if switches.isEmpty {
            return paths
        }
        let primary = SVGImage.primaryLanguage(language)
        for choice in switches {
            choice.choose(primary)
        }
        return SVGImage.chosen(paths)
    }

    // Returns the paths that are chosen, and those of the elements with a mask
    // and of their masks.
    static func chosen(_ paths: [SVGPath]) -> [SVGPath] {
        var chosen = [SVGPath]()
        chosen.reserveCapacity(paths.count)
        for path in paths where path.isChosen() {
            if let group = path.group {
                // A copy of the path, which has nothing else
                let masked = SVGPath()
                masked.choices = path.choices
                masked.group = SVGImage.chosen(group)
                masked.opacity = path.opacity
                masked.mask = path.mask.map { SVGImage.chosen($0) }
                masked.maskAlpha = path.maskAlpha
                masked.blend = path.blend
                masked.isolated = path.isolated
                masked.filter = path.filter
                masked.clips = path.clips
                chosen.append(masked)
            } else {
                chosen.append(path)
            }
        }
        return chosen
    }

    // Returns the state of an element whose parent has the given one: its
    // presentation attributes, in their order, then the rules of the style
    // sheet for it, the least specific first, then its style attribute, and its
    // transform.
    func elementState(_ parent: SVGState, _ node: PDFjetXMLNode,
            _ attributes: [String: String], _ order: [String]) throws -> SVGState {
        var state = parent
        state.parentFontSize = parent.fontSize
        state.parentFontWeight = parent.fontWeight
        state.ownOpacity = 1.0
        state.clipPath = nil
        state.mask = nil
        state.filter = nil
        state.maskAlpha = false
        state.overflow = nil
        state.blend = .NORMAL
        state.blendInherited = false
        state.isolated = false
        state.isolationInherited = false
        // Those left out are properties of CSS, which are no attributes
        for name in order where name != "mix-blend-mode" && name != "isolation" {
            try state.setProperty(name, attributes[name]!)
        }
        for rule in try rules.forElement(node) {
            for (name, value) in rule.declarations {
                try state.setProperty(name, value)
            }
        }
        for (name, value) in SVGState.parseDeclarations(attributes["style"] ?? "") {
            try state.setProperty(name, value)
        }
        if state.overflow == "inherit" {
            state.overflow = parent.overflow ?? "visible"   // What an element has unless given
        }
        if state.blendInherited {
            state.blend = parent.blend
        }
        if state.isolationInherited {
            state.isolated = parent.isolated
        }
        state.opacity *= state.ownOpacity
        if let transform = attributes["transform"], let matrix = SVGState.parseTransform(transform) {
            state.matrix = SVGState.multiply(parent.matrix, matrix)
        }
        return state
    }

    // How far the control points of the cubic curve that draws a quarter of a
    // circle are from its ends, for a radius of 1.
    private static let kappa = 0.5522847498307936

    // Builds the PDF path operations of a shape.
    struct Builder {
        var operations = [PathOp]()
        var x0 = 0.0    // The start of the subpath
        var y0 = 0.0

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
            let kx = kappa * rx
            let ky = kappa * ry
            moveTo(cx + rx, cy)
            curveTo(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry)
            curveTo(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy)
            curveTo(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry)
            curveTo(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy)
            closePath()
        }
    }

    // Returns the PDF path operations of an element that draws a path or a
    // basic shape, in its user space, and none for another element or a shape
    // of no size. It throws for path data that is not numbers.
    static func shapeOperations(
            _ name: String, _ attributes: [String: String]) throws -> [PathOp] {
        func number(_ name: String) -> Double {
            return SVGImage.number(attributes, name)
        }
        var b = Builder()
        switch name {
        case "path":
            let operations = try SVG.toPDF(SVG.getOperations(attributes["d"] ?? ""))
            // Path data starts with a moveto; data that does not is in error
            // from its start, and SVG 1.1 section 8.3.2 draws it up to there.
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
            var rx = radius(attributes["rx"] ?? "")
            var ry = radius(attributes["ry"] ?? "")
            if rx == nil {
                rx = ry
            }
            if ry == nil {
                ry = rx
            }
            let rw = SVGState.goMin(rx ?? 0.0, w/2.0)
            let rh = SVGState.goMin(ry ?? 0.0, h/2.0)
            if rw <= 0.0 || rh <= 0.0 {
                b.moveTo(x, y)
                b.lineTo(x + w, y)
                b.lineTo(x + w, y + h)
                b.lineTo(x, y + h)
                b.closePath()
                return b.operations
            }
            let kx = kappa * rw
            let ky = kappa * rh
            b.moveTo(x + rw, y)
            b.lineTo(x + w - rw, y)
            b.curveTo(x + w - rw + kx, y, x + w, y + rh - ky, x + w, y + rh)
            b.lineTo(x + w, y + h - rh)
            b.curveTo(x + w, y + h - rh + ky, x + w - rw + kx, y + h, x + w - rw, y + h)
            b.lineTo(x + rw, y + h)
            b.curveTo(x + rw - kx, y + h, x, y + h - rh + ky, x, y + h - rh)
            b.lineTo(x, y + rh)
            b.curveTo(x, y + rh - ky, x + rw - kx, y, x + rw, y)
            b.closePath()
        case "circle":
            let r = number("r")
            if r <= 0.0 {
                return []
            }
            b.ellipse(number("cx"), number("cy"), r, r)
        case "ellipse":
            let rx = number("rx")
            let ry = number("ry")
            if rx <= 0.0 || ry <= 0.0 {
                return []
            }
            b.ellipse(number("cx"), number("cy"), rx, ry)
        case "line":
            b.moveTo(number("x1"), number("y1"))
            b.lineTo(number("x2"), number("y2"))
        case "polyline", "polygon":
            guard let points = SVGState.parseNumbers(attributes["points"] ?? ""), points.count >= 4 else {
                return []   // Drawn as far as it can be read, which is not a line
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

    // Returns a coordinate or a size of a shape.
    private static func number(_ attributes: [String: String], _ name: String) -> Double {
        return SVGState.parseCoordinate(attributes[name] ?? "")
    }

    // Reads the rx or the ry of a rectangle; nil when it is not given, is
    // auto or is not a length of zero or more.
    private static func radius(_ value: String) -> Double? {
        let value = SVGState.trimSpace(value)
        if value.isEmpty || value == "auto" {
            return nil
        }
        guard let length = SVGState.parseLength(value), length >= 0.0,
              !SVGState.hasSuffix(value, "%") else {
            return nil
        }
        return Double(length)
    }

    // Returns a path or a shape of the operations, in the user space of the
    // state, with the colors and the gradients the state draws it with, or nil
    // for one that draws nothing: in <defs> or of no size.
    private func newPath(_ state: SVGState, _ operations: [PathOp]) -> SVGPath? {
        let m = state.matrix
        let det = m[0]*m[3] - m[1]*m[2]
        if state.hidden || state.invisible || operations.isEmpty || det == 0.0 {
            return nil
        }
        let path = SVGPath()
        path.operations = operations
        path.fill = state.fillCurrent ? state.color : state.fill
        path.stroke = state.strokeCurrent ? state.color : state.stroke
        path.fillAlpha = state.drawnFillAlpha()
        path.strokeAlpha = state.drawnStrokeAlpha()
        // A fill of a gradient: its shading, or its one color, at the opacity of
        // its stops, in the space of the shape as it is before it is moved
        if let gradient = state.fillGradient, !state.fillCurrent, path.fill != Color.transparent {
            if let f = gradient.fill(state, operations, 0.0, &shadingPieces) {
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
            if let f = gradient.fill(state, operations, reach, &shadingPieces) {
                if f.solid {
                    path.stroke = f.color
                } else {
                    path.strokeGradient = f
                }
                path.strokeAlpha = Float(Double(path.strokeAlpha) * f.alpha)
            }
        }
        return path
    }

    // Sets the patterns the state draws the path with. It is apart from addPath,
    // as what is in a pattern is drawn within it, for the size of its frame.
    @inline(never)
    private func addPatterns(_ path: SVGPath, _ state: SVGState) throws {
        if let pattern = state.fillPattern, let f = try patternFill(pattern, state, path.operations) {
            path.pattern = f
            path.fill = Color.black     // Not drawn: the pattern is
            path.fillAlpha = state.fillOpacity * state.opacity
        }
        if let pattern = state.strokePattern, state.strokeWidth > 0.0,
                let f = try patternFill(pattern, state, path.operations) {
            path.strokePattern = f
            path.stroke = Color.black
            path.strokeAlpha = state.strokeOpacity * state.opacity
        }
    }

    // Adds the path to the image, in the space of the svg element, with what else
    // the state draws it with, unless it has neither a fill nor a stroke.
    private func addPath(_ path: SVGPath, _ state: SVGState) {
        let m = state.matrix
        let det = m[0]*m[3] - m[1]*m[2]
        if path.fillAlpha == 0.0 {
            path.fill = Color.transparent
        }
        if path.strokeAlpha == 0.0 || state.strokeWidth == 0.0 {
            path.stroke = Color.transparent
        }
        if path.fill == Color.transparent && path.stroke == Color.transparent {
            return
        }
        let scale = abs(det).squareRoot()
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
        SVGImage.transform(m, path.operations)
        paths.append(path)
    }

    // Moves the points of the operations by the matrix.
    static func transform(_ m: [Double], _ operations: [PathOp]) {
        if m == SVGState.identity {
            return
        }
        for op in operations {
            (op.x, op.y) = SVGImage.transform(m, op.x, op.y)
            if op.cmd == "C" {
                (op.x1, op.y1) = SVGImage.transform(m, op.x1, op.y1)
                (op.x2, op.y2) = SVGImage.transform(m, op.x2, op.y2)
            }
        }
    }

    // Sets the clip paths of the element: those of its ancestors and the one
    // its clip-path names, the shapes of the clipPath element in the user
    // space of the element. A use in it names a shape, moved by its x and y. A
    // clip path of one shape keeps the clip-rule of the shape; several are
    // one path whose nonzero rule draws their union, each turned the same way
    // round, as opposite ways would cancel out where they overlap. A clip path
    // with no shape clips with its texts, which are read again, as their
    // matrices are, for each element it clips. A clip path that is not there,
    // or one in objectBoundingBox units, which PDFjet does not draw, is left
    // out; one with neither a shape nor a glyph hides the element, as SVG clips
    // all of it away.
    private func clip(_ state: inout SVGState) throws {
        guard let id = state.clipPath, let clipPath = ids[Array(id.utf8)],
              clipPath.getLocalName() == "clipPath",
              SVGState.trimSpace(clipPath.getAttribute("clipPathUnits") ?? "") != "objectBoundingBox" else {
            return
        }
        try countAttributes(clipPath)
        var svg = SVGState()
        svg.matrix = state.matrix
        var order = [String]()
        var attributes = SVGImage.attributes(clipPath, &order)
        var base = try elementState(svg, clipPath, attributes, order)
        base.hidden = false     // A clipPath element is not displayed anyway
        let clip = SVGPath()
        var shapes = [[PathOp]]()
        var texts = [SVGPath]()
        var read = 0    // What is read of the texts
        for child in clipPath.getChildren() {
            try countAttributes(child)
            order = []
            attributes = SVGImage.attributes(child, &order)
            var shape = try elementState(base, child, attributes, order)
            var node = child
            var name = child.getLocalName()
            if name == "use" {
                guard let target = SVGImage.href(child).flatMap({ ids[Array($0.utf8)] }) else {
                    continue
                }
                try countAttributes(target)
                shape.matrix = SVGState.multiply(shape.matrix, [
                        1.0, 0.0, 0.0, 1.0, SVGImage.number(attributes, "x"), SVGImage.number(attributes, "y")])
                order = []
                attributes = SVGImage.attributes(target, &order)
                shape = try elementState(shape, target, attributes, order)
                node = target
                name = target.getLocalName()
            }
            if shape.hidden || shape.invisible {
                continue
            }
            if name == "text" {
                clipping = true
                let text = try readText(node, shape, attributes)
                clipping = false
                read += text.operations()
                let m = shape.matrix
                if text.clips() && m[0]*m[3] - m[1]*m[2] != 0.0 {
                    let part = SVGPath()
                    part.text = text
                    texts.append(part)
                }
                continue
            }
            let operations = try SVGImage.shapeOperations(name, attributes)
            if operations.isEmpty {
                continue
            }
            SVGImage.transform(shape.matrix, operations)
            shapes.append(operations)
            clip.evenOdd = shape.clipEvenOdd
        }
        for operations in shapes {
            if shapes.count > 1 {
                clip.evenOdd = false
                clip.operations += (SVGImage.area(operations) < 0.0) ? SVGImage.reversed(operations) : operations
            } else {
                clip.operations += operations
            }
        }
        try countOperations(clipPath.getChildren().count + clip.operations.count + read)
        if shapes.isEmpty && !texts.isEmpty {
            clip.parts = texts
            clip.glyphs = read
            clipShapes += texts
        }
        if clip.operations.isEmpty && clip.parts == nil {
            state.hidden = true
            return
        }
        addClip(&state, clip)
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
    private func mask(_ masked: Masked, _ before: Int) throws {
        guard let id = masked.state.mask, let node = ids[Array(id.utf8)], node.getLocalName() == "mask",
              !reusing.contains(ObjectIdentifier(node)), !drawing.contains(ObjectIdentifier(node)) else {
            return
        }
        let group = Array(paths[before...])
        guard let maskAlpha = try enterMask(node, masked.state, group, before) else {
            return
        }
        let mask = try drawApart(node)
        if mask.isEmpty {
            return
        }
        clipShapes += group
        clipShapes += mask
        let path = SVGPath()
        path.choices = masked.state.choices
        path.group = group
        path.mask = mask
        path.maskAlpha = maskAlpha
        path.isolated = blended
        paths.append(path)
    }

    // Takes the group out of the paths, puts the state that the children of the
    // mask are drawn with on the stack, and returns whether its alpha is the
    // mask. Returns nil when there is nothing more to draw: the mask is left
    // out, or nothing is inside it. It is apart from mask, which draw calls
    // within itself, for the size of its frame.
    @inline(never)
    private func enterMask(_ node: PDFjetXMLNode, _ state: SVGState, _ group: [SVGPath],
            _ before: Int) throws -> Bool? {
        var (base, attributes) = try stateOf(node, state)
        let maskAlpha = base.maskAlpha
        let userSpace = SVGState.trimSpace(attributes["maskUnits"] ?? "") == "userSpaceOnUse"
        let inBox = SVGState.trimSpace(attributes["maskContentUnits"] ?? "") == "objectBoundingBox"
        var box: [Double]?      // The x, y, width and height of the bounding box
        if !userSpace || inBox {
            var operations = [PathOp]()
            let known = SVGImage.addOperations(group, &operations)
            try countOperations(known ? operations.count : 0)
            if known {
                box = SVGImage.boundingBox(operations, state.matrix)
            }
        }
        if inBox && box == nil {
            return nil
        }
        var x = 0.0
        var y = 0.0
        var w = 0.0
        var h = 0.0
        var known = box != nil
        if userSpace {
            let width = state.viewport[0]
            let height = state.viewport[1]
            x = SVGImage.viewportLength(attributes["x"] ?? "", width, -0.1*width)
            y = SVGImage.viewportLength(attributes["y"] ?? "", height, -0.1*height)
            w = SVGImage.viewportLength(attributes["width"] ?? "", width, 1.2*width)
            h = SVGImage.viewportLength(attributes["height"] ?? "", height, 1.2*height)
            known = width > 0.0 && height > 0.0 || w > 0.0 && h > 0.0
        } else if let box = box {
            x = box[0] + SVGGradient.fraction(attributes["x"] ?? "", -0.1)*box[2]
            y = box[1] + SVGGradient.fraction(attributes["y"] ?? "", -0.1)*box[3]
            w = SVGGradient.fraction(attributes["width"] ?? "", 1.2)*box[2]
            h = SVGGradient.fraction(attributes["height"] ?? "", 1.2)*box[3]
        }
        paths.removeSubrange(before...)
        if known {
            if !(w > 0.0 && h > 0.0) {
                return nil      // Nothing is inside the mask
            }
            try clipToViewport(&base, x, y, w, h)
        }
        if inBox, let box = box {
            base.matrix = SVGState.multiply(base.matrix, [box[2], 0.0, 0.0, box[3], box[0], box[1]])
            base.viewport = [1.0, 1.0]
        }
        stack.append(base)
        return maskAlpha
    }

    // Takes the operations back to the user space of the matrix, and returns
    // their bounding box there, its x, y, width and height, or nil for one of no
    // width or height.
    private static func boundingBox(_ operations: [PathOp], _ matrix: [Double]) -> [Double]? {
        guard let inverse = SVGGradient.inverse(matrix) else {
            return nil
        }
        SVGImage.transform(inverse, operations)
        guard let (x0, y0, x1, y1) = SVGGradient.bounds(operations), x1 > x0, y1 > y0 else {
            return nil
        }
        return [x0, y0, x1 - x0, y1 - y0]
    }

    // Adds copies of the operations of the paths, and of those in the elements
    // with a mask among them, or returns false when there is a text, whose size
    // is not known before its font is.
    private static func addOperations(_ paths: [SVGPath], _ operations: inout [PathOp]) -> Bool {
        for path in paths {
            if path.text != nil {
                return false
            }
            for op in path.operations {
                let moved = PathOp(op.cmd)
                moved.setCubicPoints(op.x1, op.y1, op.x2, op.y2, op.x, op.y)
                operations.append(moved)
            }
            if let group = path.group, !addOperations(group, &operations) {
                return false
            }
        }
        return true
    }

    // Adds the clip path to those of the element.
    private func addClip(_ state: inout SVGState, _ clip: SVGPath) {
        clipShapes.append(clip)
        state.clips = (state.clips ?? []) + [clip]
    }

    // Sets the user space of a nested svg element, or of a symbol a use
    // element draws: moved by its x and y, and its viewBox fitted to its width
    // and height, which the use element may give, and which are those of the
    // viewport it is in unless given; a percentage is of that viewport. A
    // viewBox or a size of nothing draws nothing. What is drawn is clipped to
    // the viewport, as hidden is the overflow of these elements unless given
    // or inherit, the value of the parent; a viewport of no known size clips nothing.
    private func enterViewport(_ state: inout SVGState, _ attributes: [String: String],
            _ size: (String, String)?) throws {
        if state.overflow == nil {
            state.overflow = "hidden"
        }
        let width = (size != nil && !size!.0.isEmpty) ? size!.0 : attributes["width"] ?? ""
        let height = (size != nil && !size!.1.isEmpty) ? size!.1 : attributes["height"] ?? ""
        var w = SVGImage.viewportLength(width, state.viewport[0], state.viewport[0])
        var h = SVGImage.viewportLength(height, state.viewport[1], state.viewport[1])
        let x = SVGImage.viewportLength(attributes["x"] ?? "", state.viewport[0], 0.0)
        let y = SVGImage.viewportLength(attributes["y"] ?? "", state.viewport[1], 0.0)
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
            try clipToViewport(&state, x, y, w, h)
        }
        guard fitted, let box = numbers else {
            state.viewport = [w, h]
            state.matrix = SVGState.multiply(state.matrix, m)
            return
        }
        let fit = SVGImage.fit(box, w, h, attributes["preserveAspectRatio"] ?? "")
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

    // Clips the element to the rectangle, in the user space it is in before it
    // enters its viewport.
    func clipToViewport(_ state: inout SVGState, _ x: Double, _ y: Double, _ w: Double, _ h: Double) throws {
        var b = Builder()
        b.moveTo(x, y)
        b.lineTo(x + w, y)
        b.lineTo(x + w, y + h)
        b.lineTo(x, y + h)
        b.closePath()
        SVGImage.transform(state.matrix, b.operations)
        let clip = SVGPath()
        clip.operations = b.operations
        addClip(&state, clip)
        try countOperations(clip.operations.count)
    }

    // Reads an x, a y, a width or a height of a viewport, which may be a
    // percentage of the size of the one it is in, the given one if it has none.
    static func viewportLength(_ value: String, _ whole: Double, _ given: Double) -> Double {
        let value = SVGState.trimSpace(value)
        if value.isEmpty {
            return given
        }
        if SVGState.hasSuffix(value, "%") {
            guard let number = SVGState.parseDouble(SVGState.string(value.unicodeScalars.dropLast())),
                  number.isFinite else {
                return given
            }
            return number*whole/100.0
        }
        return SVGState.parseCoordinate(value)
    }

    // Returns twice the area of the path, its sign the way it goes round, by
    // the points of its lines and curves, and closed.
    private static func area(_ operations: [PathOp]) -> Double {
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
    private static func vertices(_ operations: [PathOp]) -> [[Double]] {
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
            }
            x = Double(op.x)
            y = Double(op.y)
        }
        var result = [[Double]]()
        for v in vertices {
            let inLength = hypot(v[2], v[3])
            let outLength = hypot(v[4], v[5])
            var dx = 0.0
            var dy = 0.0
            if inLength > 0.0 {
                dx += v[2] / inLength
                dy += v[3] / inLength
            }
            if outLength > 0.0 {
                dx += v[4] / outLength
                dy += v[5] / outLength
            }
            if dx == 0.0 && dy == 0.0 && inLength > 0.0 {
                dx = v[2]       // A path that turns back: the direction in
                dy = v[3]
            }
            result.append([v[0], v[1], atan2(dy, dx) * degreesPerRadian])
        }
        return result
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
    private func drawMarkers(_ state: SVGState, _ vertices: [[Double]]) throws {
        let last = vertices.count - 1
        for i in 0..<vertices.count {
            if i == 0 {
                try drawMarker(state.markerStart, state, vertices[i], true)
            }
            if i > 0 && i < last {
                try drawMarker(state.markerMid, state, vertices[i], false)
            }
            if i == last {
                try drawMarker(state.markerEnd, state, vertices[i], false)
            }
        }
    }

    // Draws the marker at the vertex: its refX, refY there, turned as its
    // orient says, and its viewBox fitted to its markerWidth and
    // markerHeight, which are in units of the stroke width unless its
    // markerUnits are userSpaceOnUse. A size of nothing draws nothing. What is
    // drawn is clipped to that viewport, as hidden is the overflow of a marker
    // unless given, and the viewport is where the viewBox fitted to it leaves it.
    private func drawMarker(_ id: String?, _ state: SVGState, _ vertex: [Double], _ start: Bool) throws {
        guard let id = id, let marker = ids[Array(id.utf8)], marker.getLocalName() == "marker",
              !reusing.contains(ObjectIdentifier(marker)) else {
            return
        }
        var orient = SVGState.trimSpace(marker.getAttribute("orient") ?? "")
        var angle = 0.0
        if orient == "auto" {
            angle = vertex[2]
        } else if orient == "auto-start-reverse" {
            angle = start ? vertex[2] + 180.0 : vertex[2]
        } else {
            if SVGState.hasSuffix(orient, "deg") {
                orient = SVGState.string(orient.unicodeScalars.dropLast(3))
            }
            angle = SVGState.parseDouble(SVGState.trimSpace(orient)) ?? 0.0
            if !angle.isFinite {
                angle = 0.0
            }
        }
        let units = SVGState.trimSpace(marker.getAttribute("markerUnits") ?? "") == "userSpaceOnUse"
                ? 1.0 : Double(state.strokeWidth)
        let width = SVGImage.markerSize(marker.getAttribute("markerWidth") ?? "")
        let height = SVGImage.markerSize(marker.getAttribute("markerHeight") ?? "")
        if width == 0.0 || height == 0.0 {
            return
        }
        var sx = 1.0
        var sy = 1.0
        var viewport = [0.0, 0.0, width, height]
        if let box = SVGState.parseNumbers(marker.getAttribute("viewBox") ?? ""), box.count == 4 {
            if box[2] <= 0.0 || box[3] <= 0.0 {
                return      // A viewBox of no size draws nothing
            }
            let fit = SVGImage.fit(box, width, height, marker.getAttribute("preserveAspectRatio") ?? "")
            sx = fit[0]
            sy = fit[1]
            viewport = [box[0] - fit[2] / sx, box[1] - fit[3] / sy, width / sx, height / sy]
        }
        let radians = angle * SVGImage.radiansPerDegree
        let cosine = cos(radians)
        let sine = sin(radians)
        var m = SVGState.multiply(state.matrix, [cosine, sine, -sine, cosine, vertex[0], vertex[1]])
        m = SVGState.multiply(m, [units * sx, 0.0, 0.0, units * sy, 0.0, 0.0])
        m = SVGState.multiply(m, [
                1.0, 0.0, 0.0, 1.0, -SVGState.parseCoordinate(marker.getAttribute("refX") ?? ""),
                -SVGState.parseCoordinate(marker.getAttribute("refY") ?? "")])
        // The marker inherits from the svg element, not from the path.
        var base = SVGState()
        base.paints = state.paints
        base.gradients = state.gradients
        base.patterns = state.patterns
        base.clips = state.clips
        base.choices = state.choices
        base.matrix = m
        stack.append(base)
        reusing.insert(ObjectIdentifier(marker))
        self.marker = viewport
        try draw(marker, true)
        reusing.remove(ObjectIdentifier(marker))
        stack.removeLast()
    }

    // Reads the markerWidth or the markerHeight: 3 unless given.
    private static func markerSize(_ value: String) -> Double {
        if SVGState.trimSpace(value).isEmpty {
            return 3.0
        }
        let size = SVGState.parseCoordinate(value)
        return (size > 0.0) ? size : 0.0
    }

    // Adds a text element, with its tspan elements, as the runs of its
    // characters.
    private func addText(_ node: PDFjetXMLNode, _ state: SVGState, _ attributes: [String: String]) throws {
        let text = try readText(node, state, attributes)
        let empty = text.runs.allSatisfy { $0.text.isEmpty }
        var count = text.runs.count * SVGImage.clipOperations(state.clips)
        if !reusing.isEmpty {
            count += text.runs.reduce(0) { $0 + 1 + $1.text.unicodeScalars.count }
        }
        try countOperations(count)
        let m = state.matrix
        if empty || m[0]*m[3] - m[1]*m[2] == 0.0 {
            return
        }
        let path = SVGPath()
        path.text = text
        path.clips = state.clips
        path.choices = state.choices
        paths.append(path)
    }

    // Returns the text of a text element, as its runs.
    private func readText(_ node: PDFjetXMLNode, _ state: SVGState, _ attributes: [String: String]) throws -> SVGText {
        let text = SVGText()
        text.matrix = state.matrix
        text.viewport = state.viewport
        var pending = [Double.nan, Double.nan, 0.0, 0.0]
        try addRuns(text, node, state, attributes, &pending, stack.count + tspans)
        if !patternRuns.isEmpty {
            try addPatterns(patternRuns)
        }
        if text.languages {
            text.keepRuns()
        }
        text.collapseSpaces()
        return text
    }

    // Sets the patterns of the runs. It is done once the runs are read, not in
    // addRuns, so that the calls for the tspans they are in are over.
    @inline(never)
    private func addPatterns(_ runs: [PatternRun]) throws {
        patternRuns = []
        for item in runs {
            // The size of the text is known once its font is: until then, a box of
            // about it is for how large the tile is read
            let size = Double(item.state.fontSize)
            let box = [PathOp("M", 0.0, 0.0),
                    PathOp("L", Float(size*0.5*Double(1 + item.run.text.unicodeScalars.count)), Float(size))]
            // The pattern is as deep as the tspan
            let outer = tspans
            tspans = item.depth - stack.count
            let f = try patternFill(item.pattern, item.state, box)
            tspans = outer
            if let f = f {
                item.set(f)
            }
        }
    }

    // Keeps the patterns of the run, for addPatterns.
    @inline(never)
    private func keepPatterns(_ run: SVGText.Run, _ state: SVGState, _ depth: Int) {
        if state.invisible || clipping {
            return
        }
        if let pattern = state.fillPattern {
            patternRuns.append(PatternRun(run: run, pattern: pattern, stroke: false, state: state, depth: depth))
        }
        if let pattern = state.strokePattern, state.strokeWidth > 0.0 {
            patternRuns.append(PatternRun(run: run, pattern: pattern, stroke: true, state: state, depth: depth))
        }
    }

    // Adds the runs of a text or a tspan element. Its x, y, dx and dy apply to
    // its first character, which may be in a tspan in it; they are kept in
    // pending until then. A tspan counts as a level of the depth of the
    // elements.
    private func addRuns(_ text: SVGText, _ node: PDFjetXMLNode, _ state: SVGState,
            _ attributes: [String: String], _ pending: inout [Double], _ depth: Int) throws {
        if depth > SVGImage.MAX_DEPTH {
            throw SVGImage.depthError()
        }
        if clipping {
            try countOperations(1)
        }
        let move = SVGText.Move(choices: state.choices, at: [
                SVGImage.textLength(attributes["x"] ?? "", state.fontSize),
                SVGImage.textLength(attributes["y"] ?? "", state.fontSize),
                SVGImage.textLength(attributes["dx"] ?? "", state.fontSize),
                SVGImage.textLength(attributes["dy"] ?? "", state.fontSize)])
        move.apply(to: &pending)
        text.moves.append(move)
        for item in node.getContent() {
            switch item {
            case .text(let characters):
                let run = SVGText.Run()
                run.text = characters
                run.x = pending[0]
                run.y = pending[1]
                run.dx = pending[2]
                run.dy = pending[3]
                pending = [Double.nan, Double.nan, 0.0, 0.0]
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
                keepPatterns(run, state, depth)
                if state.invisible {
                    // It keeps its place in the text
                    run.fill = Color.transparent
                    run.stroke = Color.transparent
                    run.invisible = true
                }
                run.strokeWidth = state.strokeWidth
                run.strokeFirst = state.strokeFirst
                run.fillGradient = state.fillGradient
                run.strokeGradient = state.strokeCurrent ? nil : state.strokeGradient
                run.lineJoin = state.lineJoin
                run.miterLimit = state.miterLimit
                run.choices = state.choices
                run.curve = text.curve
                run.moves = text.moves
                text.moves = []
                text.runs.append(run)
            case .element(let child):
                let name = child.getLocalName()
                if name != "tspan" && name != "a" && (name != "textPath" || text.curve != nil) {
                    continue    // A title or a desc is not drawn
                }
                if !reusing.isEmpty || clipping {
                    try countAttributes(child)
                }
                var childOrder = [String]()
                let childAttributes = SVGImage.attributes(child, &childOrder)
                var childState = try elementState(state, child, childAttributes, childOrder)
                childState.matrix = state.matrix    // A tspan has no transform
                if !clipping {
                    text.languages = text.languages || child.getAttribute("systemLanguage") != nil
                    childState.choices = withLanguage(child, childState.choices)
                }
                if childState.hidden {
                    continue
                }
                if name != "textPath" {
                    try addRuns(text, child, childState, childAttributes, &pending, depth + 1)
                    continue
                }
                text.curve = try textCurve(child, childState.fontSize)
                if text.curve != nil {
                    try addRuns(text, child, childState, [:], &pending, depth + 1)     // It has no x, y, dx and dy
                }
                text.curve = nil
            }
        }
    }

    // Reads the first length of an x, y, dx or dy of a text, which may be in
    // em of its font size, and returns NaN for none.
    static func textLength(_ value: String, _ fontSize: Float) -> Double {
        let fields = SVGState.fields(SVGState.string(value.unicodeScalars.map { $0 == "," ? " " : $0 }))
        guard let first = fields.first else {
            return Double.nan
        }
        let length: Double
        if SVGState.hasSuffix(first, "em") {
            guard let number = SVGState.parseDouble(SVGState.string(first.unicodeScalars.dropLast(2))) else {
                return Double.nan
            }
            length = number * Double(fontSize)
        } else if SVGState.hasSuffix(first, "%") {
            return Double.nan
        } else {
            guard let points = SVGState.parseLength(first) else {
                return Double.nan
            }
            length = Double(points)
        }
        return length.isInfinite ? Double.nan : length
    }

    // Returns the point that the matrix takes the point to.
    static func transform(_ m: [Double], _ x: Float, _ y: Float) -> (Float, Float) {
        return (Float(m[0]*Double(x) + m[2]*Double(y) + m[4]),
                Float(m[1]*Double(x) + m[3]*Double(y) + m[5]))
    }

    // The units of a length of an SVG file, in points. A number without a
    // unit is in the user unit of the file, which PDFjet draws as a point,
    // and so is a number in px.
    static let units: [(String, Float)] = [
        ("px", 1.0), ("pt", 1.0), ("pc", 12.0),
        ("in", 72.0), ("mm", 72.0/25.4), ("cm", 72.0/2.54),
    ]

    // A user unit of an svg element whose size is in a unit such as mm and
    // that has no viewBox, in points. Such a size is the size of its pixels,
    // 96 in an inch, and what is in it is drawn in those.
    private static let pixel: Float = 0.75

    // Returns true when the length has a unit that is not a pixel.
    private static func hasUnit(_ value: String) -> Bool {
        let text = SVGState.trimSpace(value)
        return units.contains { $0.0 != "px" && SVGState.hasSuffix(text, $0.0) }
    }

    // Parses a numeric attribute value, treating an empty value as 0 —
    // consistent with how an omitted attribute is handled. Returns nil for a
    // value that is not a number.
    static func parseFloatLenient(_ value: String) -> Float? {
        let text = SVGState.trimSpace(value)
        if text.isEmpty {
            return 0.0
        }
        return SVGState.parseFloat(text)
    }

    func processPaths(_ paths: [SVGPath]) throws {
        if viewBox.isEmpty && !inUnits {
            return
        }
        var box: [Float] = [0.0, 0.0, w / SVGImage.pixel, h / SVGImage.pixel]
        if !inUnits {
            guard let list = SVGState.parseNumbers(viewBox), list.count == 4 else {
                throw PDFjetError(message: "Invalid SVG viewBox \"\(viewBox)\": four numbers are needed.")
            }
            box = list.map { Float($0) }
            guard box[2] > 0.0, box[3] > 0.0 else {
                throw PDFjetError(
                    message: "Invalid SVG viewBox \"\(viewBox)\": its width and height have to be above zero.")
            }
        }
        // A size the file does not give, or one in a unit PDFjet cannot read,
        // is the other one in the proportions of the viewBox, or the size of
        // the viewBox when both are missing, where scaling it by a width of
        // zero would draw every path at the origin.
        if w == 0.0 && h == 0.0 {
            w = box[2]
            h = box[3]
        } else if w == 0.0 {
            w = h * box[2] / box[3]
        } else if h == 0.0 {
            h = w * box[3] / box[2]
        }

        // The viewBox is scaled to the size, and, unless preserveAspectRatio
        // is none, by the same factor across and down, as large as it fits
        // (meet) or as small as it covers (slice), and placed as it says, in
        // the middle by default.
        var sx = w / box[2]
        var sy = h / box[3]
        var tx: Float = 0.0
        var ty: Float = 0.0
        var fields = SVGState.fields(preserveAspectRatio)
        if !fields.isEmpty && fields[0] == "defer" {
            fields.removeFirst()
        }
        var align = Array((fields.first ?? "xMidYMid").utf8)
        let uniform = !SVGState.equal(fields.first ?? "", "none") && sx != sy
        if uniform {
            var scale = Float(SVGState.goMin(Double(sx), Double(sy)))
            if fields.count > 1 && fields[1] == "slice" {
                scale = Float(SVGState.goMax(Double(sx), Double(sy)))
            }
            sx = scale
            sy = scale
            if align.count != 8 {
                align = Array("xMidYMid".utf8)
            }
            tx = SVGImage.alignOffset(align[1..<4], w - box[2]*scale)
            ty = SVGImage.alignOffset(align[5..<8], h - box[3]*scale)
        }
        let strokeScale = Float((Double(sx) * Double(sy)).squareRoot())
        var fitted = [Double(w / box[2]), 0.0, 0.0, Double(h / box[3]),
                -Double(box[0] * (w / box[2])), -Double(box[1] * (h / box[3]))]
        if uniform {
            fitted = [Double(sx), 0.0, 0.0, Double(sy),
                    Double(-box[0]*sx) + Double(tx), Double(-box[1]*sy) + Double(ty)]
        }
        for tile in tiles {
            tile.matrix = SVGState.multiply(fitted, tile.matrix)
        }
        for path in paths + clipShapes {
            path.strokeWidth *= strokeScale
            if let dashArray = path.dashArray {
                path.dashArray = dashArray.map { $0 * strokeScale }
                path.dashOffset *= strokeScale
            }
            if let text = path.text {
                let m = text.matrix
                let ax = Double(uniform ? sx : w / box[2])
                let ay = Double(uniform ? sy : h / box[3])
                let ox = uniform ? Double(tx) : 0.0
                let oy = uniform ? Double(ty) : 0.0
                text.matrix = [
                        m[0]*ax, m[1]*ay, m[2]*ax, m[3]*ay,
                        (m[4] - Double(box[0]))*ax + ox, (m[5] - Double(box[1]))*ay + oy]
            }
            for gradient in path.gradients() {
                gradient.matrix = SVGState.multiply(fitted, gradient.matrix)
            }
            path.transformPaints(fitted)
            for op in path.operations {
                if uniform {
                    op.x = (op.x - box[0])*sx + tx
                    op.y = (op.y - box[1])*sy + ty
                    op.x1 = (op.x1 - box[0])*sx + tx
                    op.y1 = (op.y1 - box[1])*sy + ty
                    op.x2 = (op.x2 - box[0])*sx + tx
                    op.y2 = (op.y2 - box[1])*sy + ty
                } else {
                    op.x = (op.x - box[0]) * w / box[2]
                    op.y = (op.y - box[1]) * h / box[3]
                    op.x1 = (op.x1 - box[0]) * w / box[2]
                    op.y1 = (op.y1 - box[1]) * h / box[3]
                    op.x2 = (op.x2 - box[0]) * w / box[2]
                    op.y2 = (op.y2 - box[1]) * h / box[3]
                }
            }
        }
    }

    // Returns how far the viewBox is moved across or down in the space left
    // over by it: none for Min, half for Mid and all for Max.
    private static func alignOffset(_ align: ArraySlice<UInt8>, _ space: Float) -> Float {
        if align.elementsEqual("Min".utf8) {
            return 0.0
        }
        if align.elementsEqual("Max".utf8) {
            return space
        }
        return space / 2.0
    }

    /**
     *  Sets the location of this SVG on the page.
     *
     *  - Parameter x: the x coordinate of the top left corner of this box when drawn on the page.
     *  - Parameter y: the y coordinate of the top left corner of this box when drawn on the page.
     *  - Returns: this SVG object, to allow method chaining.
     */
    @discardableResult
    public func setLocation(_ x: Float, _ y: Float) -> Self {
        self.x = x
        self.y = y
        return self
    }

    // Has what the filters draw made again when it is drawn next.
    private func forgetFilters() {
        filtered = nil
        recolorings = nil
        recoloredTexts = []
    }

    /// Scales this SVG image by the specified factor.
    @discardableResult
    public func scaleBy(_ factor: Float) -> SVGImage {
        forgetFilters()
        let scale = [Double(factor), 0.0, 0.0, Double(factor), 0.0, 0.0]
        for tile in tiles {
            tile.matrix = SVGState.multiply(scale, tile.matrix)
        }
        for path in paths + clipShapes {
            path.strokeWidth *= factor
            if let dashArray = path.dashArray {
                path.dashArray = dashArray.map { $0 * factor }
                path.dashOffset *= factor
            }
            if let text = path.text {
                let m = text.matrix
                let f = Double(factor)
                text.matrix = [m[0]*f, m[1]*f, m[2]*f, m[3]*f, m[4]*f, m[5]*f]
            }
            for gradient in path.gradients() {
                gradient.matrix = SVGState.multiply(scale, gradient.matrix)
            }
            path.transformPaints(scale)
            for op in path.operations {
                op.x1 *= factor
                op.y1 *= factor
                op.x2 *= factor
                op.y2 *= factor
                op.x *= factor
                op.y *= factor
            }
        }
        w *= factor
        h *= factor
        return self
    }

    /// Sets the URI for the "click box" action.
    @discardableResult
    public func setURIAction(_ uri: String) -> SVGImage {
        self.uri = uri
        return self
    }

    /// Sets the destination key for the action.
    @discardableResult
    public func setGoToAction(_ key: String) -> SVGImage {
        self.key = key
        return self
    }

    /// Sets the alternate description of this image.
    @discardableResult
    public func setAltDescription(_ altDescription: String) -> SVGImage {
        self.altDescription = altDescription
        return self
    }

    /// Sets the actual text of this image.
    @discardableResult
    public func setActualText(_ actualText: String) -> SVGImage {
        self.actualText = actualText
        return self
    }

    /// Sets the language of this image, for example "en-US".
    @discardableResult
    public func setLanguage(_ language: String) -> SVGImage {
        self.language = language
        return self
    }

    ///
    /// Sets the font of the text of the image, in place of the fonts PDFjet
    /// carries: for the text of a language they do not have, such as Chinese,
    /// or for a font of one's own.
    ///
    /// - Parameter font: the font.
    /// - Returns: this SVGImage object.
    ///
    @discardableResult
    public func setFont(_ font: Font) -> SVGImage {
        forgetFilters()
        self.font = font
        return self
    }

    ///
    /// Sets the font of the bold text of the image, whose font-weight is bold
    /// or 600 or more, when a font is set with setFont; unless set, that font
    /// draws the bold text too.
    ///
    /// - Parameter font: the bold font.
    /// - Returns: this SVGImage object.
    ///
    @discardableResult
    public func setBoldFont(_ font: Font) -> SVGImage {
        forgetFilters()
        self.boldFont = font
        return self
    }

    // Gives the image the italic, bold italic and monospace fonts of a
    // Markdown document, with the regular and bold ones of setFont and
    // setBoldFont: its text in the document's fonts keeps the style the SVG
    // asks for, where the regular and bold ones alone drew all of it upright
    // (code review, 23 November 2026).
    func setMarkdownFonts(_ italic: Font, _ boldItalic: Font, _ mono: Font) {
        forgetFilters()
        self.italicFont = italic
        self.boldItalicFont = boldItalic
        self.monoFont = mono
    }

    // Returns the font of a run: of the fonts set, the monospace one for a
    // monospace family, the bold italic or italic one for italic text, the
    // bold one for a weight of 600 or more, each when it is set, or else the
    // one of setFont; with none set, the face of the fonts PDFjet carries of
    // its family, weight and style. A face that is neither in resources/fonts
    // nor in the bundle of PDFjetFonts, which PDFjet depends on, is refused:
    // nil, and the document records why, as no core font is drawn in its
    // place.
    func fontOf(_ run: SVGText.Run, _ page: Page) -> Font? {
        if let font = font {
            if run.family == BundledFonts.MONO, let mono = monoFont {
                return mono
            }
            if run.italic, run.weight >= 600, let boldItalic = boldItalicFont {
                return boldItalic
            }
            if run.italic, let italic = italicFont {
                return italic
            }
            return (run.weight >= 600 && boldFont != nil) ? boldFont! : font
        }
        let pdf = page.pdf
        // A font PDFjet carries would not reach the resources of a page that was
        // read: the text was lost, or the PDF did not open.
        if page.pageObj != nil {
            pdf.fail("The text of an SVG on a page read from a PDF needs a font: "
                    + "set one with setFont, and add it to the page with addResource.")
            return nil
        }
        if let bundled = BundledFonts.get(pdf, run.family, run.weight, run.italic) {
            return bundled
        }
        pdf.fail("The font " + BundledFonts.fileName(run.family, run.weight, run.italic)
                + " is neither in resources/fonts nor in the bundle of PDFjetFonts: "
                + "set a font with setFont.")
        return nil
    }

    /// Returns the width of this SVG image.
    public func getWidth() -> Float {
        return self.w
    }

    /// Returns the height of this SVG image.
    public func getHeight() -> Float {
        return self.h
    }

    // Draws a path, filled and then stroked, or stroked first when its
    // paint-order says. An opacity, a line cap and a line join are set in a
    // graphics state of the path's own.
    private func drawPath(_ path: SVGPath, _ page: Page) {
        let fill = path.fill != Color.transparent
        let stroke = path.stroke != Color.transparent
        if path.operations.isEmpty || !fill && !stroke || !isWritable(path, page) {
            return
        }
        // PDF/A-1 has no transparency, so there the path is drawn opaque, as
        // an annotation is (review of 12 October 2026, R9).
        let alpha = !page.pdf.isPDFA1() && (fill && path.fillAlpha < 1.0 || stroke && path.strokeAlpha < 1.0)
        let lineCap = stroke && path.lineCap != CapStyle.BUTT
        let lineJoin = stroke && path.lineJoin != JoinStyle.MITER
        // A limit of 4 is set around the whole image, in drawOn
        let miter = stroke && path.lineJoin == JoinStyle.MITER && path.miterLimit != 4.0
        let dash = stroke && path.dashArray != nil
        let state = alpha || lineCap || lineJoin || miter || dash || path.clips != nil
        if state {
            page.saveGraphicsState()
            clip(path.clips, page)
            if dash {
                appendDash(path, page)
            }
            if alpha {
                let gs = GraphicsState()
                gs.setAlphaNonStroking(path.fillAlpha)
                gs.setAlphaStroking(path.strokeAlpha)
                page.setGraphicsState(gs)
            }
            if lineCap {
                page.setLineCapStyle(path.lineCap)
            }
            if lineJoin {
                page.setLineJoinStyle(path.lineJoin)
            }
            if miter {
                page.append(path.miterLimit)
                page.append(" M\n")
            }
        }

        for pass in 0..<2 {
            let strokePass = (pass == 0) == path.strokeFirst
            if !strokePass && fill, let pattern = path.pattern {
                paintPattern(pattern, page, false) {
                    appendOperations(path.operations, page, false)
                    if path.evenOdd {
                        page.append("f*\n")
                    } else {
                        page.fillPath()
                    }
                }
            } else if !strokePass && fill && path.gradient != nil {
                fillGradient(path, page)
            } else if !strokePass && fill {
                page.setBrushColor(path.fill)
                appendOperations(path.operations, page, false)
                if path.evenOdd {
                    page.append("f*\n")
                } else {
                    page.fillPath()
                }
            }

            if strokePass && stroke && (path.strokeGradient != nil || path.strokePattern != nil) {
                let paint = { [self] in
                    if dash {
                        appendDash(path, page)
                    }
                    if lineCap {
                        page.setLineCapStyle(path.lineCap)
                    }
                    if lineJoin {
                        page.setLineJoinStyle(path.lineJoin)
                    }
                    if miter {
                        page.append(path.miterLimit)
                        page.append(" M\n")
                    }
                    page.setPenWidth(path.strokeWidth)
                    appendOperations(path.operations, page, true)
                    page.strokePath()
                }
                if let pattern = path.strokePattern {
                    paintPattern(pattern, page, true, paint)
                } else {
                    paintGradient(path.strokeGradient!, page, true, paint)
                }
            } else if strokePass && stroke {
                page.setPenColor(path.stroke)
                page.setPenWidth(path.strokeWidth)
                // Z closes a subpath, and the path is stroked once, all of its
                // subpaths together, as SVG strokes it.
                appendOperations(path.operations, page, true)
                page.strokePath()
            }
        }

        if state {
            page.restoreGraphicsState()
        }
    }

    // Sets the dashes of the stroke of the path.
    private func appendDash(_ path: SVGPath, _ page: Page) {
        page.append("[")
        for (i, length) in path.dashArray!.enumerated() {
            if i > 0 {
                page.append(Token.space)
            }
            page.append(length)
        }
        page.append("] ")
        page.append(SVGImage.dashPhase(path))
        page.append(" d\n")
    }

    // Draws the paths, the texts, the pictures and the elements with a mask, in
    // turn.
    func drawPaths(_ paths: [SVGPath], _ page: Page) {
        for path in paths {
            let blend = page.beginBlend(path.blend)
            if path.group != nil {
                drawGroup(path, page)
            } else if let text = path.text {
                drawText(text, path.clips, page)
            } else if path.picture != nil {
                drawPicture(path, page)
            } else {
                drawPath(path, page)
            }
            if blend {
                page.restoreGraphicsState()
            }
        }
    }

    // Draws an element with a mask, an opacity or a blend mode: what it draws is one
    // transparency group, so that shapes in it that overlap fade as one, and
    // what its mask draws is the group of the soft mask that fades it. PDF/A-1
    // has no transparency, so there the element is drawn whole.
    private func drawGroup(_ path: SVGPath, _ page: Page) {
        if path.opacity == 0.0 {
            return
        }
        if page.pdf.isPDFA1() || path.isFilterAlone() {
            drawContent(path, page)
            return
        }
        guard let box = formBox(page) else {
            return
        }
        var mask: PageForm?
        if let paths = path.mask {
            page.beginForm()
            drawPaths(paths, page)
            mask = page.endForm(box, "/DeviceRGB")
        }
        page.beginForm()
        drawContent(path, page)
        let group = page.endForm(box, SVGBlend.groupSpace(path.isolated || path.filterBlends()))
        page.saveGraphicsState()
        if let mask = mask {
            page.setFormMask(mask, path.maskAlpha)
        }
        if path.opacity < 1.0 {
            let gs = GraphicsState()
            gs.setAlphaNonStroking(path.opacity)
            gs.setAlphaStroking(path.opacity)
            page.setGraphicsState(gs)
        }
        page.drawForm(group)
        page.restoreGraphicsState()
    }

    // Draws what is in the group, by its filter when it has one.
    private func drawContent(_ path: SVGPath, _ page: Page) {
        if path.filter != nil {
            drawFilter(path, page)
        } else {
            drawPaths(path.group!, page)
        }
    }

    // Returns the bounding box of the forms of the image on the page: the image,
    // outside which nothing is drawn, or, of an image of no known size or of what
    // a pattern draws, which its tiling puts in the image, more than a page.
    // Returns nil for one a PDF cannot hold.
    func formBox(_ page: Page) -> [Float]? {
        if inTile || w <= 0.0 || h <= 0.0 {
            return [-14400.0, -14400.0, 14400.0, 14400.0]
        }
        let top = Double(page.height) - Double(y)
        let box = [
            Float(Double(x).rounded(.down)),
            Float((top - Double(h)).rounded(.down)),
            Float((Double(x) + Double(w)).rounded(.up)),
            Float(top.rounded(.up)),
        ]
        return box.allSatisfy { FastFloat.isWritable($0) } ? box : nil
    }

    // Returns how far a stroke is outside its path: its miter joins reach as far
    // as their limit, and square caps by their corner; a limit far above the usual
    // ones counts as 10.
    static func strokeReach(_ width: Float, _ miterLimit: Float) -> Double {
        return Double(width) / 2.0 * SVGState.goMax(1.5, SVGState.goMin(Double(miterLimit), 10.0))
    }

    // Draws the stroke of a text in the pattern, or else the gradient: all over, in
    // a soft mask whose shape is the stroke, which paint draws. A stroke whose color
    // is a pattern, as that of a path, is drawn in black, or not at all, by some
    // viewers when it is that of a text. PDF/A-1 has no soft masks, so there it is
    // drawn in the mean color.
    @inline(never)
    private func strokeText(_ pattern: SVGPatternFill?, _ gradient: SVGGradientFill?, _ alpha: Float,
            _ page: Page, _ paint: () -> Void) {
        guard let box = formBox(page) else {
            return
        }
        page.beginForm()
        page.setPenColor(Color.black)
        paint()
        let mask = page.endForm(box, "/DeviceRGB")
        page.beginForm()
        if let pattern = pattern {
            paintPattern(pattern, page, false) {
                page.fillBox(box)
            }
        } else if let gradient = gradient {
            paintGradient(gradient, page, false) {
                page.fillBox(box)
            }
        }
        let form = page.endForm(box, "/DeviceRGB")
        page.saveGraphicsState()
        page.setFormMask(mask, true)
        if alpha < 1.0 {
            let gs = GraphicsState()
            gs.setAlphaNonStroking(alpha)
            gs.setAlphaStroking(alpha)
            page.setGraphicsState(gs)
        }
        page.drawForm(form)
        page.restoreGraphicsState()
    }

    // Draws a stroke, or the fill of a text, in the gradient: what paint draws,
    // in a form whose color is a pattern of the shading. A fade is the same, in
    // the opacities of the stops, as a soft mask, but in PDF/A-1, which has no
    // transparency.
    private func paintGradient(_ f: SVGGradientFill, _ page: Page, _ stroke: Bool, _ paint: () -> Void) {
        guard let numbers = gradientMatrix(f, page) else {
            page.pdf.fail(FastFloat.NOT_WRITABLE)
            return
        }
        guard let box = formBox(page) else {
            return
        }
        let matrix = String(decoding: numbers, as: UTF8.self)
        func form(_ shading: String, _ group: String) -> PageForm {
            page.beginForm()
            page.setPattern(shading, matrix, stroke)
            paint()
            return page.endForm(box, group)
        }
        page.saveGraphicsState()
        if f.mask != "" && !page.pdf.isPDFA1() {
            page.setFormMask(form(f.mask, "/DeviceGray"), false)
        }
        page.drawForm(form(f.shading, ""))
        page.restoreGraphicsState()
    }

    // Returns the matrix from the space of the gradient's coordinates to the
    // page, its six numbers written, or nil for one that a PDF cannot hold.
    private func gradientMatrix(_ f: SVGGradientFill, _ page: Page) -> [UInt8]? {
        let m = f.matrix
        let values = [
            Float(m[0]), Float(-m[1]), Float(m[2]), Float(-m[3]),
            Float(m[4] + Double(x)), Float(Double(page.height) - Double(y) - m[5]),
        ]
        var cm = [UInt8]()
        cm.reserveCapacity(96)
        for (i, v) in values.enumerated() {
            if !FastFloat.isWritable(v) {
                return nil
            }
            if i < 4 {
                cm.append(contentsOf: FastFloat.toPreciseByteArray(v))
            } else {
                FastFloat.append(v, to: &cm)
            }
            if i < 5 {
                cm.append(UInt8(ascii: " "))
            }
        }
        return cm
    }

    // Fills the path with its gradient: the shading painted inside the path as
    // a clip, in the space of the gradient's coordinates, which the matrix
    // takes to the image's and cm to the page's.
    private func fillGradient(_ path: SVGPath, _ page: Page) {
        guard var cm = gradientMatrix(path.gradient!, page) else {
            page.pdf.fail(FastFloat.NOT_WRITABLE)
            return
        }
        cm.append(contentsOf: " cm\n".utf8)
        page.saveGraphicsState()
        // A fade: the shading of the opacities of the stops, painted the same,
        // is the soft mask of the fill. PDF/A-1 has no transparency, so there the
        // fill is drawn opaque, as the other paths are.
        if path.gradient!.mask != "" && !page.pdf.isPDFA1() {
            if let (x0, y0, x1, y1) = SVGGradient.bounds(path.operations) {
                let box = [
                    Float((x0 + Double(x)).rounded(.down)),
                    Float((Double(page.height) - Double(y) - y1).rounded(.down)),
                    Float((x1 + Double(x)).rounded(.up)),
                    Float((Double(page.height) - Double(y) - y0).rounded(.up)),
                ]
                let content = String(decoding: cm, as: UTF8.self) + "/Sh1 sh\n"
                page.append(page.softMaskName(path.gradient!.mask, content, box))
                page.append(" gs\n")
            }
        }
        appendOperations(path.operations, page, false)
        if path.evenOdd {
            page.append("W*\nn\n")
        } else {
            page.clipPath()
        }
        page.append(cm)
        page.append(page.shadingName(path.gradient!.shading))
        page.append(" sh\n")
        page.restoreGraphicsState()
    }

    // Writes the moves, the lines and the curves of the path where the image
    // is, and with close true its Z as h, which closes a subpath; a fill
    // needs no h, as it closes every subpath.
    func appendOperations(_ operations: [PathOp], _ page: Page, _ close: Bool) {
        for op in operations {
            if op.cmd == "M" {
                page.moveTo(op.x + x, op.y + y)
            } else if op.cmd == "L" {
                page.lineTo(op.x + x, op.y + y)
            } else if op.cmd == "C" {
                page.curveTo(op.x1 + x, op.y1 + y, op.x2 + x, op.y2 + y, op.x + x, op.y + y)
            } else if close && op.cmd == "Z" {
                page.append("h\n")
            }
        }
    }

    // Returns true when a PDF can hold the points and the stroke width of the
    // path where it is drawn: a transform or a scale such as scale(1e30) can
    // take them out of its range, and such a path is not drawn.
    func isWritable(_ path: SVGPath, _ page: Page) -> Bool {
        if !FastFloat.isWritable(path.strokeWidth) {
            return false
        }
        if path.stroke != Color.transparent, let dashArray = path.dashArray {
            if !dashArray.allSatisfy({ FastFloat.isWritable($0) })
                    || !FastFloat.isWritable(SVGImage.dashPhase(path)) {
                return false
            }
        }
        return areWritable(path.operations, page) && clipsAreWritable(path.clips, page)
    }

    // Returns the dash offset as a PDF writes it, which is not below zero: an
    // offset below zero starts as far before the pattern, the same place as
    // that far from the end of the pattern (review of 30 October 2026).
    static func dashPhase(_ path: SVGPath) -> Float {
        if path.dashOffset >= 0.0 {
            return path.dashOffset
        }
        let sum = (path.dashArray ?? []).reduce(0.0) { $0 + Double($1) }
        var phase = Double(path.dashOffset).truncatingRemainder(dividingBy: sum)
        if phase < 0.0 {
            phase += sum
        }
        return Float(abs(phase))
    }

    // Returns true when a PDF can hold the clip paths.
    func clipsAreWritable(_ clips: [SVGPath]?, _ page: Page) -> Bool {
        return (clips ?? []).allSatisfy { areWritable($0.operations, page) && partsAreWritable($0, page) }
    }

    // Returns true when a PDF can hold the text matrices and the font sizes of
    // the texts of the clip path.
    private func partsAreWritable(_ clip: SVGPath, _ page: Page) -> Bool {
        for part in clip.parts ?? [] {
            for run in part.text!.runs where run.clips() {
                if !FastFloat.isWritable(run.fontSize) {
                    return false
                }
                if !SVGImage.areWritable(textPieces(part.text!, run, page)) {
                    return false
                }
            }
        }
        return true
    }

    // Returns true when a PDF can hold the points of the operations.
    func areWritable(_ operations: [PathOp], _ page: Page) -> Bool {
        func point(_ px: Float, _ py: Float) -> Bool {
            let px = px + x
            let py = py + y
            return FastFloat.isWritable(px) && FastFloat.isWritable(py) &&
                    FastFloat.isWritable(page.height - py)
        }
        for op in operations {
            if !point(op.x, op.y) || op.cmd == "C" && (!point(op.x1, op.y1) || !point(op.x2, op.y2)) {
                return false
            }
        }
        return true
    }

    // Clips what is drawn next to the clip paths, each in turn.
    func clip(_ clips: [SVGPath]?, _ page: Page) {
        guard let clips = clips else {
            return
        }
        for clip in clips {
            if clip.parts != nil {
                clipToText(clip, page)
                continue
            }
            appendOperations(clip.operations, page, true)
            if clip.evenOdd {
                page.append("W*\nn\n")
            } else {
                page.clipPath()
            }
        }
    }

    // Clips what is drawn next to the glyphs of the texts of the clip path,
    // their union, as they are in one text object.
    private func clipToText(_ clip: SVGPath, _ page: Page) {
        page.beginSVGClipText()
        for part in clip.parts ?? [] {
            for run in part.text!.runs where run.clips() {
                page.addSVGClipText(run.font!, run.fontSize, textPieces(part.text!, run, page))
            }
        }
        page.endSVGClipText()
    }

    // Returns the text matrix that takes glyphs, whose y goes up, from the user
    // space of the text, where they start at the point, to the page.
    func textMatrix(_ m: [Double], _ px: Double, _ py: Double, _ page: Page) -> [Float] {
        return [
            Float(m[0]),
            Float(-m[1]),
            Float(-m[2]),
            Float(m[3]),
            Float(m[0]*px + m[2]*py + m[4]) + x,
            page.height - (Float(m[1]*px + m[3]*py + m[5]) + y)]
    }

    // Returns the pattern the run is stroked with, or nil in PDF/A-1, where color is
    // then its mean color. stroke is false when there is nothing to draw.
    @inline(never)
    private func patternOfStroke(_ text: SVGText, _ run: SVGText.Run, _ page: Page, _ color: inout Int32,
            _ stroke: inout Bool) -> SVGPatternFill? {
        if page.pdf.isPDFA1() {
            let mean = meanOf(run.strokePattern!, color, page)
            color = mean ?? color
            stroke = mean != nil
            return nil
        }
        let pattern = text.pattern(run.strokePattern!)
        stroke = pattern != nil
        return pattern
    }

    // Draws a text: each run filled and then stroked, or stroked first when
    // its paint-order says.
    @inline(never)
    private func drawText(_ text: SVGText, _ clips: [SVGPath]?, _ page: Page) {
        let m = text.matrix
        let scale = abs(m[0]*m[3] - m[1]*m[2]).squareRoot()
        for run in text.runs {
            if SVGText.text(run).isEmpty || !(run.fontSize > 0.0) {
                continue
            }
            let pieces = textPieces(text, run, page)
            // The font size too, which a run that a PDF cannot hold is not
            // drawn for, as a path is not.
            let writable = clipsAreWritable(clips, page) && FastFloat.isWritable(run.fontSize)
                    && !pieces.isEmpty && SVGImage.areWritable(pieces)
            let strokeWidth = Float(Double(run.strokeWidth) * scale)
            var fill = run.fill != Color.transparent && run.fillAlpha > 0.0
            var stroke = run.stroke != Color.transparent && run.strokeAlpha > 0.0
                    && strokeWidth > 0.0 && FastFloat.isWritable(strokeWidth)
            if !writable || !fill && !stroke {
                continue
            }
            var fillColor = run.fill
            var fillAlpha = run.fillAlpha
            var fillGradient: SVGGradientFill?
            if fill, let gradient = run.fillGradient {
                (fillColor, fillAlpha, fillGradient) = text.gradient(gradient, fillColor, fillAlpha, 0.0, &drawnPieces)
            }
            var strokeColor = run.stroke
            var strokeAlpha = run.strokeAlpha
            var strokeGradient: SVGGradientFill?
            if stroke, let gradient = run.strokeGradient, !page.pdf.isPDFA1() {
                (strokeColor, strokeAlpha, strokeGradient) = text.gradient(gradient, strokeColor, strokeAlpha,
                        SVGImage.strokeReach(run.strokeWidth, run.miterLimit), &drawnPieces)
            }
            var strokePattern: SVGPatternFill?
            if stroke && run.strokePattern != nil {
                strokePattern = patternOfStroke(text, run, page, &strokeColor, &stroke)
                if !stroke && !fill {
                    continue
                }
            }
            var fillPattern: SVGPatternFill?
            if fill, let pattern = run.fillPattern {
                fillPattern = text.pattern(pattern)
                if fillPattern == nil && !stroke {
                    continue
                }
                fill = fillPattern != nil
            }
            let alpha = !page.pdf.isPDFA1() && (fill && fillAlpha < 1.0 || stroke && strokeAlpha < 1.0)
            let lineJoin = stroke && run.lineJoin != JoinStyle.MITER
            let miter = stroke && run.lineJoin == JoinStyle.MITER && run.miterLimit != 4.0
            let state = alpha || lineJoin || miter || clips != nil
            if state {
                page.saveGraphicsState()
                clip(clips, page)
                if alpha {
                    let gs = GraphicsState()
                    gs.setAlphaNonStroking(fillAlpha)
                    gs.setAlphaStroking(strokeAlpha)
                    page.setGraphicsState(gs)
                }
                if lineJoin {
                    page.setLineJoinStyle(run.lineJoin)
                }
                if miter {
                    page.append(run.miterLimit)
                    page.append(" M\n")
                }
            }
            for pass in 0..<2 {
                let strokePass = (pass == 0) == run.strokeFirst
                if strokePass && stroke && (strokeGradient != nil || strokePattern != nil) {
                    if !fill {  // Found and read, though not drawn as text
                        page.drawSVGText(run.font!, run.fontSize, pieces, 3)
                    }
                    strokeText(strokePattern, strokeGradient, strokeAlpha, page) {
                        if lineJoin {
                            page.setLineJoinStyle(run.lineJoin)
                        }
                        if miter {
                            page.append(run.miterLimit)
                            page.append(" M\n")
                        }
                        page.setPenWidth(strokeWidth)
                        page.drawSVGText(run.font!, run.fontSize, pieces, 1)
                    }
                } else if strokePass && stroke {
                    page.setPenColor(strokeColor)
                    page.setPenWidth(strokeWidth)
                    page.drawSVGText(run.font!, run.fontSize, pieces, 1)
                } else if !strokePass && fill, let pattern = fillPattern {
                    paintPattern(pattern, page, false) {
                        page.drawSVGText(run.font!, run.fontSize, pieces, 0)
                    }
                } else if !strokePass && fill, let gradient = fillGradient {
                    paintGradient(gradient, page, false) {
                        page.drawSVGText(run.font!, run.fontSize, pieces, 0)
                    }
                } else if !strokePass && fill {
                    page.setBrushColor(fillColor)
                    page.drawSVGText(run.font!, run.fontSize, pieces, 0)
                }
            }
            if state {
                page.restoreGraphicsState()
            }
        }
    }

    // Returns true when a path or a run of a text is stroked with miter
    // joins and the limit of SVG unless given. What is in a form is drawn with
    // that limit already, so that of an element with a mask is looked at in
    // PDF/A-1 alone, where it is drawn on the page.
    private func strokesMiters(_ paths: [SVGPath], _ page: Page) -> Bool {
        for path in paths {
            if let group = path.group, page.pdf.isPDFA1() || path.filter != nil, strokesMiters(group, page) {
                return true
            }
            if let text = path.text {
                if text.runs.contains(where: { $0.stroke != Color.transparent
                        && $0.lineJoin == JoinStyle.MITER && $0.miterLimit == 4.0 }) {
                    return true
                }
            } else if path.stroke != Color.transparent && path.lineJoin == JoinStyle.MITER
                    && path.miterLimit == 4.0 {
                return true
            }
        }
        return false
    }

    // Returns true when something of the image is drawn outside its size,
    // which is cut off then: a point of a path, wider by half its stroke, or
    // the box of a run of a text, from its ascent to its descent.
    private func overflows(_ paths: [SVGPath], _ page: Page) -> Bool {
        if w <= 0.0 || h <= 0.0 {
            return false
        }
        for path in paths {
            if path.filter != nil {
                return true
            }
            if let group = path.group, overflows(group, page) {
                return true
            }
            if let text = path.text {
                let m = text.matrix
                for run in text.runs {
                    for (cx, cy) in run.corners(run.fontSize, 0.3 * run.fontSize) {
                        let (px, py) = SVGImage.transform(m, cx, cy)
                        if outside(px, py, 0.0) {
                            return true
                        }
                    }
                }
                continue
            }
            if !isWritable(path, page) {
                continue    // Not drawn
            }
            let margin: Float = (path.stroke != Color.transparent) ? path.strokeWidth / 2.0 : 0.0
            for op in path.operations {
                if outside(op.x, op.y, margin) || op.cmd == "C"
                        && (outside(op.x1, op.y1, margin) || outside(op.x2, op.y2, margin)) {
                    return true
                }
            }
        }
        return false
    }

    // Returns true for a point outside the size of the image, by more than a
    // hundredth of a point and the margin.
    private func outside(_ px: Float, _ py: Float, _ margin: Float) -> Bool {
        let e: Float = 0.01 + margin
        return px < -e || py < -e || px > w + e || py > h + e
    }

    /// Draws this SVG image on the specified page.
    @discardableResult
    public func drawOn(_ page: Page?) -> [Float] {
        guard let page = page else {
            return [self.x + self.w, self.y + self.h]   // Measured, not drawn
        }
        // A linked image is a Figure in the Link its annotation joins
        var link: StructElement?
        if uri != nil || key != nil {
            link = page.beginLink()
        }
        page.addBDC(StructElem.FIGURE, language, actualText, altDescription)
        let paths = chosenPaths(page.pdf.language)
        if !switches.isEmpty {      // What is chosen can be other than before
            forgetFilters()
        }
        // A font that is missing is refused, and nothing is drawn, as the
        // other ports throw; the figure is closed, empty
        for path in paths + clipShapes + recoloredTexts {
            if let text = path.text {
                text.choose()
                for run in text.runs {
                    guard let font = fontOf(run, page) else {
                        page.addEMC()
                        page.endLink(link)
                        return [self.x + self.w, self.y + self.h]
                    }
                    run.font = font
                }
                text.place()
            }
        }
        // A path that sets no dash, cap or join has the ones of SVG, not the
        // caller's, which dashed its lines. Written only when the page has others.
        let reset = page.strokeDashPattern != "[] 0" || page.lineCapStyle != CapStyle.BUTT
                || page.lineJoinStyle != JoinStyle.MITER
        if reset {
            page.saveGraphicsState()
            page.setDefaultStrokeDashPattern()
            page.setLineCapStyle(CapStyle.BUTT)
            page.setLineJoinStyle(JoinStyle.MITER)
        }
        // The miter limit, set once: a stroked map has as many paths as a
        // PDF would hold, and the few with another limit set their own.
        let miter = strokesMiters(paths, page)
        if miter {
            page.saveGraphicsState()
            page.append(Float(4.0))
            page.append(" M\n")
        }
        let clip = overflows(paths, page)
        if clip {
            page.saveGraphicsState()
            page.clipRect(x, y, w, h)
        }
        drawnPieces = shadingPieces
        filterWork = 0
        if filtered == nil {
            filtered = [:]
            filterPictures = [:]
        }
        drawPaths(paths, page)
        drawnTiles = [:]
        if clip {
            page.restoreGraphicsState()
        }
        if miter {
            page.restoreGraphicsState()
        }
        if reset {
            page.restoreGraphicsState()
        }
        page.setFigureBoundingBox(x, y, w, h)
        page.addEMC()
        page.endLink(link)
        if (uri != nil || key != nil) {
            page.addAnnotation(Annotation.link(
                    x, y, x + w, y + h,
                    uri, key, language, actualText, altDescription).joining(link))
        }
        return [self.x + self.w, self.y + self.h]
    }
}   // End of SVGImage.swift

/// A switch element: the children it can draw, up to the first with no
/// systemLanguage, which is drawn when none before it is, and the languages of
/// each, nil for no systemLanguage. A PDF has no reader's language, so the
/// language is that of the PDF, and an image is read before it is known: each
/// child is read, and the one that is drawn is chosen in drawOn.
final class Switch {
    var children = [PDFjetXMLNode]()
    var languages = [[String]?]()
    var chosen = -1     // The child drawn in the language of the PDF, or -1

    // The test of the systemLanguage of an element: a switch of the one child.
    init(languages: [String]) {
        self.languages = [languages]
    }

    init(_ node: PDFjetXMLNode) {
        for child in node.getChildren() {
            if !SVGImage.isSwitchable(child) {
                continue
            }
            children.append(child)
            guard let value = child.getAttribute("systemLanguage") else {
                languages.append(nil)
                break   // Nothing after it can be drawn
            }
            languages.append(SVGImage.languages(value))
        }
    }

    // Chooses the first child that has the language, or no systemLanguage.
    func choose(_ language: String) {
        chosen = -1
        for (i, list) in languages.enumerated() {
            if list == nil || list!.contains(language) {
                chosen = i
                return
            }
        }
    }
}

/// The child of a switch that an element is in.
struct Choice {
    private let of: AnyObject
    private let child: Int

    init(of: Switch, child: Int) {
        self.of = of
        self.child = child
    }

    func isChosen() -> Bool {
        return (of as! Switch).chosen == child
    }
}
