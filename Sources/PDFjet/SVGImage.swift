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
    private(set) var inUnits = false        // A size in a unit such as mm, and no viewBox
    private(set) var hasUnits = false       // Its width or its height is in a unit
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

    private(set) var scaled = 1.0   // How much larger scaleBy made it
    var clipShapes = [SVGPath]()    // The clip paths of the image
    var switches = [Switch]()
    var shadingPieces = 0           // The pieces of the shadings of its gradients, MAX_IMAGE_PIECES at most
    private var drawnPieces = 0     // The same, with those of its texts, as it is drawn
    // What the patterns draw, whose paths are among the clip paths, the forms of
    // those drawn since drawOn, and whether one is being drawn, which can be
    // outside the image
    var tiles = [SVGTile]()
    var drawnTiles = [ObjectIdentifier: PageForm]()
    var inTile = false
    // What the filters draw, once it is drawn, the pictures of them, and what
    // SVGRaster.MAX_WORK limits
    var filtered: [SVGPath: [SVGFilterPart]]?
    var filterPictures = [SVGFilterPictureKey: SVGPictureData]()
    var filterWork: Int64 = 0
    var filterExtents = [ObjectIdentifier: SVGBox]()    // Of what the filters of the elements draw
    // The new colors that filters give what is drawn, the texts in them, placed as
    // the others are, the patterns of the texts that are drawn as pixels, the colors
    // of the gradients and the pixels of the pictures that filters draw
    var recolorings: SVGRecoloring?
    var recoloredTexts = [SVGPath]()
    var textPatterns = [SVGTextPattern: SVGPatternFill?]()
    var gradientTables = [SVGGradientKey: SVGGradientTable]()
    var samples = [SVGPictureData: SVGPictureSamples?]()
    private(set) var noPixels = false    // It is drawn in PDF/A-1, which has no transparency
    var outerClips = 0      // The clip paths of what a filter draws, not of each thing in it
    var reach: [Float] = [0.0, 0.0]     // How far outside the image what filters move into it is
    private var flats = 0   // The clip paths in each other that are being drawn in PDF/A-1
    // The elements drawn again, by use elements and as markers, at most: a
    // use of a group of uses, and so on, draws ten to the power of the
    // number of groups, as an XML of entities in entities does.
    static let MAX_REUSED: Int64 = 1000000
    // The path operations drawn again, by use elements and as markers, and
    // written for the clip paths of what is drawn, at most: a use of a path of N
    // operations was N operations for each element counted by the limit above,
    // 506 MB for a file of 200 KB, and a clip path of N operations is read for
    // every element it clips and written for every path in it, 800 MB of page
    // for 320 KB (review of 30 October 2026). The operations of a file drawn
    // once are not counted: they grow with the file.
    static let MAX_OPERATIONS: Int64 = 4000000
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
    static let MAX_ATTRIBUTE_TEXT: Int64 = 20000000
    // How deep the elements being drawn may nest, by groups, use elements and
    // markers, a state on the stack for each: a chain of use elements is flat in
    // the file, so the limit of the XML parser does not see it, and each level
    // is a call. The number is the same in the four ports and leaves every one
    // of them room on a stack of 512 KB, where a level takes 7.8 KB of a debug
    // build of Swift (review of 30 October 2026).
    static let MAX_DEPTH = 48

    // How many clip paths of elements in each other are drawn in PDF/A-1, which
    // allows 28 graphics states inside each other.
    private static let MAX_FLATS = 16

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
     * It draws the <path>, <rect>, <circle>, <ellipse>, <line>, <polyline> and
     * <polygon> elements, in groups or not, with their transforms, and the fill,
     * stroke, stroke-width, stroke-dasharray, stroke-dashoffset, fill-rule,
     * stroke-linecap, stroke-linejoin, stroke-miterlimit, opacity, fill-opacity,
     * stroke-opacity, visibility, paint-order, clip-path, mask and markers they have
     * or inherit, as attributes, in a style attribute or in the rules of a <style>
     * element, wherever it is, for the names of elements, ids, classes and *, one or
     * several together, in others or, with >, directly in them; an @media and the
     * like are left out, and so is a value of a property of more than 4096 bytes. It
     * draws the elements a <use> element names, a <symbol> at the size of the <use>,
     * a nested <svg> at its x, y and viewBox, the first child of a <switch> that it
     * can draw and whose systemLanguage has the language of the PDF, which is known
     * when the image is drawn, and, of any element, one whose systemLanguage has
     * that language or that has none, and <text> and <tspan> elements with their x,
     * y, dx, dy, font-size, font-weight, text-anchor and dominant-baseline, in the
     * font set with setFont and setBoldFont, or else in the fonts PDFjet carries,
     * embedded: IBM Plex Sans for sans-serif and the like, IBM Plex Serif for serif,
     * Cascadia Mono for monospace, Arimo for Helvetica and Arial, Tinos for Times and
     * Times New Roman, Cousine for Courier and Courier New, in the face of the weight CSS matches to the font-weight,
     * upright or italic, as the font-family, font-weight and font-style of the text
     * ask. A linearGradient or radialGradient fill or stroke is drawn as a gradient
     * of the PDF, a shading, with its stops, gradientUnits, gradientTransform,
     * spreadMethod and the attributes and stops it takes by href; stops of different
     * opacities fade it, through a soft mask (opaque in PDF/A-1, which has no
     * transparency). The stroke of a text is drawn as a gradient in a soft mask, and
     * in PDF/A-1 in the mean color of the stops. The width, height, viewBox and
     * preserveAspectRatio of the <svg> element give the size of the image, and what
     * is drawn outside it is cut off, as a browser does, and so is what a <symbol>,
     * a <marker> or a nested <svg> draws outside its viewport, unless its overflow
     * is visible or auto.
     * A width or height in px, or with no unit, is that many points, where a browser
     * draws a px as three quarters of a point: a 24 px icon is 24 points wide, as in
     * earlier releases. A size in in, mm, cm, pt or pc is exact, so use one of those
     * when the printed size matters.
     * A <clipPath> clips with its shapes and its <text> elements, in its units and
     * inside its own clip-path. One that a single path of a PDF cannot hold, as of
     * shapes of different rules, is drawn as a soft mask, and in PDF/A-1, which has
     * none, by the nonzero rule. A <mask> fades what its element draws, as one
     * group, by the luminosity or, with a mask-type or mask-mode of alpha, the alpha
     * of what is in it, in its maskUnits, maskContentUnits and color-interpolation;
     * PDF/A-1 has no transparency, so there the element is drawn whole. A <pattern>
     * fills or strokes as a tiling pattern of the PDF, with its units, transform,
     * viewBox and what it takes by href; the stroke of a text is drawn in the mean
     * color of the pattern in PDF/A-1, and tiles of less than a tenth of a point are
     * not drawn. An <image> draws the PNG, JPEG, BMP, WebP or SVG picture that is in the
     * file itself, a data URL: PDFjet does not open the files and addresses an SVG
     * names. A picture with transparency is refused in PDF/A-1, as an Image is. An
     * opacity fades what an element draws as one group too, the fill and the stroke
     * of a shape together. A <textPath> places the letters of its text along the
     * path its href names, or that of its path attribute, by its startOffset and its
     * side, and those past the ends of the path are not drawn. A <filter> draws with
     * all the steps of SVG, and so do the functions of a filter property, such as
     * drop-shadow, blur, grayscale and sepia. Shadows, blurs, blends and changes of
     * color leave the shapes shapes, the texts texts and a JPEG as it is in the
     * file, with a picture under or over them for what is blurred. The other steps,
     * such as feTurbulence, feDiffuseLighting, feConvolveMatrix and
     * feDisplacementMap, make a picture of what the element draws, of 72 to 360
     * pixels to the inch, in which a JPEG is not drawn: an element that needs one
     * there is drawn without its filter. PDF/A-1 has no transparency, so there a
     * filter that needs it is left out, and the element drawn. An image with more
     * filters than can be drawn in some seconds has coarser ones, and then the PDF
     * is not completed.
     * The mix-blend-mode of an element mixes it with what is under it in the image,
     * not with what is on the page under the image, and up to the element it is in
     * that has an opacity, a clip-path, a mask, a filter, a blend mode or the
     * isolation isolate, as in a browser; plus-lighter, and the blend mode of a
     * tspan, are not drawn, what a filter blurs in its own colors is blurred without
     * blend modes, and PDF/A-1 has none. It throws an error for a file that nests
     * what it draws more than 48 deep, or that draws more than 4,000,000 path
     * operations again, by use elements, markers, clip paths and masks, or reads
     * more than 20,000,000 characters of attributes again for them, or whose PNG,
     * BMP and WebP pictures have more than 50,000,000 pixels.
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
        let reader = try SVGReader(document, self)
        try reader.draw(document, false)
        if reader.blended {     // With what is in the image, not with the page under it
            isolate(0)
        }
        try processPaths(paths)
        reader.close()
    }

    // Takes the size and the viewBox of the svg element of the document.
    func setSize(_ values: [String: String], _ state: SVGState) {
        w = SVGImage.size(values["width"] ?? "", state)
        h = SVGImage.size(values["height"] ?? "", state)
        // viewbox in lower case when there is no viewBox, as an HTML page's parser
        // reads an inline svg, whose files keep it
        viewBox = values["viewBox"] ?? values["viewbox"] ?? ""
        preserveAspectRatio = values["preserveAspectRatio"] ?? ""
        hasUnits = SVGImage.hasUnit(values["width"] ?? "") || SVGImage.hasUnit(values["height"] ?? "")
        inUnits = viewBox.isEmpty && w > 0.0 && h > 0.0 && hasUnits
    }

    // Returns the width or the height of the svg element in points, and 0 for a
    // length that PDFjet cannot read, a percentage among them, which leaves the
    // size to the viewBox. One in the units of the font size is of that of the state.
    private static func size(_ value: String, _ state: SVGState) -> Float {
        if SVGReader.isInFontUnits(value) {
            return Float(state.length(value, 0.0).0)
        }
        let (text, scale) = SVGState.unitOf(value, SVGImage.units)
        guard let number = SVGState.parseFloat(text), number.isFinite else {
            return 0.0
        }
        return number * scale
    }

    // Fades what an element drew, the paths since before, by its opacity: more
    // than one as one group, so that shapes that overlap fade as one, and one by
    // its own. A shape with a fill and a stroke is one here, and its stroke shows
    // half of the fill under it: a group for each would make a chart of
    // thousands of circles several times larger.
    @inline(never)
    func fade(_ opacity: Float, _ before: Int) {
        let painted = paintedSince(before).0
        if painted > 1 || painted == 1 && overlapsSince(before) {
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
                SVGImage.fade(text.runs, opacity)
                SVGImage.fade(text.all ?? [], opacity)  // Which the runs are made of again for a language
            }
        }
    }

    // Makes the runs as opaque as the opacity.
    private static func fade(_ runs: [SVGText.Run], _ opacity: Float) {
        for run in runs {
            run.fillAlpha *= opacity
            run.strokeAlpha *= opacity
            for i in run.lines.indices {
                run.lines[i].alpha *= opacity
            }
        }
    }

    // Returns true when what was drawn since is a shape whose stroke would show its
    // fill under it once both are faded. One whose fill and stroke are opaque does
    // not: a PDF fades what it fills and strokes at once as one.
    private func overlapsSince(_ before: Int) -> Bool {
        for path in paths[before...] where path.group == nil {
            if let text = path.text {
                if text.overlaps() {
                    return true
                }
                continue
            }
            if path.fill == Color.transparent || path.stroke == Color.transparent || path.knocks {
                continue
            }
            if !path.paintsAtOnce() || isUneven() || path.fillAlpha < 1.0 || path.strokeAlpha < 1.0 {
                return true
            }
            path.knocks = true
        }
        return false
    }

    // Returns true when the viewBox of the file may be stretched more in one
    // direction than in the other, which makes every pen uneven.
    private func isUneven() -> Bool {
        return !viewBox.isEmpty && SVGState.hasPrefix(SVGState.trimSpace(preserveAspectRatio), "none")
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
                let masked = path.copy()
                masked.group = SVGImage.chosen(group)
                masked.mask = path.mask.map { SVGImage.chosen($0) }     // None is not an empty one, which hides it
                chosen.append(masked)
            } else {
                chosen.append(path)
            }
        }
        return chosen
    }

    // Returns what the mask of the path draws, in linear RGB, whose luminance is the
    // mask then, when it says so.
    func maskOf(_ path: SVGPath) -> [SVGPath] {
        if !path.maskLinear {
            return path.mask!
        }
        return recoloring(SVGColorStep.toLinear)!.paths(path.mask!)
    }

    // The units of the width and the height of the svg element, in points. A
    // number without a unit is in the user unit of the file, which PDFjet draws as
    // a point, and so is a number in px.
    private static let units: [(String, Float)] = [
        ("px", 1.0), ("pt", 1.0), ("pc", 12.0),
        ("in", 72.0), ("mm", 72.0/25.4), ("cm", 72.0/2.54),
    ]

    // A user unit of an svg element whose size is in a unit such as mm and
    // that has no viewBox, in points. Such a size is the size of its pixels,
    // 96 in an inch, and what is in it is drawn in those.
    static let pixel: Float = 0.75

    // Returns true when the length has a unit that is not a pixel.
    private static func hasUnit(_ value: String) -> Bool {
        let text = SVGState.trimSpace(value)
        return units.contains { $0.0 != "px" && SVGState.hasSuffix(text, $0.0) }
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
        if !FastFloat.isWritable(w) || !FastFloat.isWritable(h) {
            throw PDFjetError(message:
                "The SVG is too large: its width and height have to be numbers below 2147483648.")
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
        let fittedScale = Float((Double(sx) * Double(sy)).squareRoot())
        var fitted = [Double(w / box[2]), 0.0, 0.0, Double(h / box[3]),
                -Double(box[0] * (w / box[2])), -Double(box[1] * (h / box[3]))]
        if uniform {
            fitted = [Double(sx), 0.0, 0.0, Double(sy),
                    Double(-box[0]*sx) + Double(tx), Double(-box[1]*sy) + Double(ty)]
        }
        for tile in tiles {
            tile.matrix = SVGState.multiply(fitted, tile.matrix)
        }
        let pixel: Float = hasUnits ? SVGImage.pixel : 1.0
        for path in paths + clipShapes {
            var strokeScale = fittedScale
            if path.nonScaling {
                strokeScale = pixel
            } else if fitted[0] != fitted[3] && path.stroke != Color.transparent {
                let pen = path.pen ?? SVGState.identity
                path.pen = SVGImage.strokePen(SVGState.multiply([fitted[0], 0.0, 0.0, fitted[3], 0.0, 0.0], pen))
            }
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
    static func alignOffset(_ align: ArraySlice<UInt8>, _ space: Float) -> Float {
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
    func forgetFilters() {
        filtered = nil
        recolorings = nil
        gradientTables = [:]
        samples = [:]
        recoloredTexts = []
        textPatterns = [:]
        filterExtents = [:]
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
        scaled *= Double(factor)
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
            if run.family == BundledFonts.MONO || run.family == BundledFonts.COUSINE, let mono = monoFont {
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

        if fill && stroke && path.paintsAtOnce()
                && (path.knocks || path.fillAlpha == 1.0 && path.strokeAlpha == 1.0) {
            page.setBrushColor(path.fill)
            page.setPenColor(path.stroke)
            page.setPenWidth(path.strokeWidth)
            appendOperations(path.operations, page, true)
            page.append(path.evenOdd ? "B*\n" : "B\n")
            if state {
                page.restoreGraphicsState()
            }
            return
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
                    strokePath(path, page)
                }
                if let pattern = path.strokePattern {
                    // A tiling is drawn with the alpha of a fill, whatever it strokes
                    let own = alpha && path.strokeAlpha != path.fillAlpha
                    if own {
                        page.saveGraphicsState()
                        let gs = GraphicsState()
                        gs.setAlphaNonStroking(path.strokeAlpha)
                        gs.setAlphaStroking(path.strokeAlpha)
                        page.setGraphicsState(gs)
                    }
                    paintPattern(pattern, page, true, paint)
                    if own {
                        page.restoreGraphicsState()
                    }
                } else {
                    paintGradient(path.strokeGradient!, page, true, paint)
                }
            } else if strokePass && stroke {
                page.setPenColor(path.stroke)
                page.setPenWidth(path.strokeWidth)
                // Z closes a subpath, and the path is stroked once, all of its
                // subpaths together, as SVG strokes it.
                strokePath(path, page)
            }
        }

        if state {
            page.restoreGraphicsState()
        }
    }

    // Strokes the path, with a pen that is not round when the transform of its
    // element is not as large across as it is down.
    private func strokePath(_ path: SVGPath, _ page: Page) {
        guard let pen = path.pen else {
            appendOperations(path.operations, page, true)
            page.strokePath()
            return
        }
        // The pen is that of the matrix, and the path goes through its inverse
        let m = [pen[0], pen[1], pen[2], pen[3], 0.0, 0.0]
        let left = Double(x)
        let top = Double(page.height) - Double(y)
        let across = Float(left - m[0]*left + m[2]*top)
        let up = Float(top + m[1]*left - m[3]*top)
        var operations = [PathOp]()
        var fits = page.canHold(across) && page.canHold(up)
        if fits, let inverse = SVGGradient.inverse(m) {
            operations = SVGReader.copied(path.operations)
            SVGReader.transform(inverse, operations)
            fits = areWritable(operations, page)
        } else {
            fits = false
        }
        if !fits {
            appendOperations(path.operations, page, true)
            page.strokePath()
            return
        }
        page.saveGraphicsState()
        for value in [m[0], -m[1], -m[2], m[3]] {
            page.appendPrecise(Float(value))
            page.append(Token.space)
        }
        page.append(across)
        page.append(Token.space)
        page.append(up)
        page.append(" cm\n")
        appendOperations(operations, page, true)
        page.strokePath()
        page.restoreGraphicsState()
    }

    // Returns the matrix of the pen of a stroke under the transform, of the area of a
    // round one, or nil for one that is round.
    static func strokePen(_ m: [Double]) -> [Double]? {
        let across = m[0]*m[0] + m[1]*m[1]
        let down = m[2]*m[2] + m[3]*m[3]
        let skew = m[0]*m[2] + m[1]*m[3]
        let scale = abs(m[0]*m[3] - m[1]*m[2]).squareRoot()
        let round = abs(across - down) <= 0.02*(across + down) && abs(skew) <= 0.01*(across + down)
        if round || !(scale > 1e-3*(across + down).squareRoot()) {
            return nil
        }
        return [m[0] / scale, m[1] / scale, m[2] / scale, m[3] / scale, 0.0, 0.0]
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
        if let flat = path.flat, page.pdf.isPDFA1() {
            drawFlat(path, flat, page)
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
        if path.mask != nil {
            let outer = outerClips
            outerClips = 0      // The paths of a mask have its clip paths alone
            page.beginForm()
            drawPaths(maskOf(path), page)
            outerClips = outer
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

    // Draws an element in PDF/A-1 inside its clip path. Deeper ones than MAX_FLATS
    // are not clipped.
    private func drawFlat(_ path: SVGPath, _ flat: SVGPath, _ page: Page) {
        if flats >= SVGImage.MAX_FLATS {
            drawContent(path, page)
            return
        }
        flats += 1
        page.saveGraphicsState()
        let outer = outerClips
        outerClips = 0      // It is none of the clip paths of what a filter draws
        clip([flat], page)
        outerClips = outer
        drawContent(path, page)
        page.restoreGraphicsState()
        flats -= 1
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
        let reached = [box[0] - reach[0], box[1] - reach[1], box[2] + reach[0], box[3] + reach[1]]
        return reached.allSatisfy { page.canHold($0) } ? reached : nil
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
            if !page.canHold(v) {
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
        let bounded = page.pdf.isPDFA1()    // Whose numbers are up to 32767
        let bottom: Float = -32000.0 + page.height
        func across(_ value: Float) -> Float {
            let value = value + x
            return bounded ? max(-32000.0, min(32000.0, value)) : value
        }
        func down(_ value: Float) -> Float {
            let value = value + y
            return bounded ? max(bottom, min(32000.0, value)) : value
        }
        for op in operations {
            if op.cmd == "M" {
                page.moveTo(across(op.x), down(op.y))
            } else if op.cmd == "L" {
                page.lineTo(across(op.x), down(op.y))
            } else if op.cmd == "C" {
                page.curveTo(across(op.x1), down(op.y1), across(op.x2), down(op.y2), across(op.x), down(op.y))
            } else if close && op.cmd == "Z" {
                page.append("h\n")
            }
        }
    }

    // Returns true when a PDF can hold the points and the stroke width of the
    // path where it is drawn: a transform or a scale such as scale(1e30) can
    // take them out of its range, and such a path is not drawn.
    func isWritable(_ path: SVGPath, _ page: Page) -> Bool {
        if !page.canHold(path.strokeWidth) {
            return false
        }
        if path.stroke != Color.transparent, let dashArray = path.dashArray {
            if !dashArray.allSatisfy({ page.canHold($0) }) || !page.canHold(SVGImage.dashPhase(path)) {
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
                if !page.canHold(run.fontSize) {
                    return false
                }
                if !SVGImage.areWritable(textPieces(part.text!, run, page), page) {
                    return false
                }
            }
        }
        return true
    }

    // Returns true when a PDF can hold the matrices of the text.
    private static func areWritable(_ pieces: [SVGTextPiece], _ page: Page) -> Bool {
        return pieces.allSatisfy { $0.matrix.allSatisfy { page.canHold($0) } }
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
        for clip in clips.dropFirst(outerClips) {
            if !(clip.parts ?? []).isEmpty {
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
    private func drawText(_ text: SVGText, _ clips: [SVGPath]?, _ page: Page) {
        let m = text.matrix
        let scale = abs(m[0]*m[3] - m[1]*m[2]).squareRoot()
        for run in text.runs {
            if run.text.isEmpty || !(run.fontSize > 0.0) {
                continue
            }
            drawLines(text, run, SVGText.UNDERLINE | SVGText.OVERLINE, clips, page)
            drawRun(text, run, scale, clips, page)
            drawLines(text, run, SVGText.LINE_THROUGH, clips, page)
        }
    }

    // Draws the text-decoration of the elements around the run that are in another
    // color than it, those of the kinds.
    private func drawLines(_ text: SVGText, _ run: SVGText.Run, _ kinds: Int, _ clips: [SVGPath]?, _ page: Page) {
        for line in run.lines {
            if line.own || line.kinds & kinds == 0 || line.fill == Color.transparent {
                continue
            }
            let path = SVGPath()
            path.operations = run.linesOf(line, kinds)
            SVGReader.transform(text.matrix, path.operations)
            path.fill = line.fill
            path.fillAlpha = line.alpha
            path.clips = clips
            drawPath(path, page)
        }
    }

    // Draws the characters of a run of a text, whose lines are drawn under and over
    // them.
    @inline(never)
    private func drawRun(_ text: SVGText, _ run: SVGText.Run, _ scale: Double, _ clips: [SVGPath]?, _ page: Page) {
        let pieces = textPieces(text, run, page)
        // The font size too, which a run that a PDF cannot hold is not
        // drawn for, as a path is not.
        let writable = clipsAreWritable(clips, page) && page.canHold(run.fontSize)
                && !pieces.isEmpty && SVGImage.areWritable(pieces, page)
        let strokeWidth = Float(Double(run.strokeWidth) * scale)
        var fill = run.fill != Color.transparent && run.fillAlpha > 0.0
        var stroke = run.stroke != Color.transparent && run.strokeAlpha > 0.0
                && strokeWidth > 0.0 && page.canHold(strokeWidth)
        if !writable || !fill && !stroke {
            return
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
                return
            }
        }
        var fillPattern: SVGPatternFill?
        if fill, let pattern = run.fillPattern {
            fillPattern = text.pattern(pattern)
            if fillPattern == nil && !stroke {
                return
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
        let lines = run.ownLines()
        SVGReader.transform(text.matrix, lines)
        func show(_ mode: Int) {
            if !lines.isEmpty && areWritable(lines, page) {
                appendOperations(lines, page, true)
                if mode == 1 {
                    page.strokePath()
                } else {
                    page.fillPath()
                }
            }
            page.drawSVGText(run.font!, run.fontSize, pieces, mode)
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
                    show(1)
                }
            } else if strokePass && stroke {
                page.setPenColor(strokeColor)
                page.setPenWidth(strokeWidth)
                show(1)
            } else if !strokePass && fill, let pattern = fillPattern {
                paintPattern(pattern, page, false) {
                    show(0)
                }
            } else if !strokePass && fill, let gradient = fillGradient {
                paintGradient(gradient, page, false) {
                    show(0)
                }
            } else if !strokePass && fill {
                page.setBrushColor(fillColor)
                show(0)
            }
        }
        if state {
            page.restoreGraphicsState()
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
                for run in text.runs where !run.text.isEmpty {
                    var margin: Float = 0.0
                    if run.stroke != Color.transparent {
                        margin = Float(SVGImage.strokeReach(run.strokeWidth, run.miterLimit)
                                * SVGImage.largestScale(m))
                    }
                    for (cx, cy) in run.corners(run.fontSize, 0.3 * run.fontSize) {
                        let (px, py) = SVGReader.transform(m, cx, cy)
                        if outside(px, py, margin) {
                            return true
                        }
                    }
                }
                continue
            }
            if !isWritable(path, page) {
                continue    // Not drawn
            }
            let margin: Float = (path.stroke != Color.transparent) ? SVGImage.reachOfStroke(path) : 0.0
            for op in path.operations {
                if outside(op.x, op.y, margin) || op.cmd == "C"
                        && (outside(op.x1, op.y1, margin) || outside(op.x2, op.y2, margin)) {
                    return true
                }
            }
        }
        return false
    }

    // Returns how far the stroke of the path is outside it, at most.
    private static func reachOfStroke(_ path: SVGPath) -> Float {
        var reach = Double(path.strokeWidth) / 2.0
        if path.lineCap == CapStyle.PROJECTING_SQUARE {
            reach *= 2.0.squareRoot()
        }
        if path.lineJoin == JoinStyle.MITER && path.operations.count > 2 {
            reach = SVGState.goMax(reach, strokeReach(path.strokeWidth, path.miterLimit))
        }
        if let pen = path.pen {
            reach *= largestScale(pen)
        }
        return Float(reach)
    }

    // Returns how much longer the matrix makes a line, at most.
    static func largestScale(_ m: [Double]) -> Double {
        let a = m[0]*m[0] + m[1]*m[1]
        let b = m[2]*m[2] + m[3]*m[3]
        let c = m[0]*m[2] + m[1]*m[3]
        let half = (a - b) / 2.0
        return ((a + b)*0.5 + (half*half + c*c).squareRoot()).squareRoot()
    }

    // Returns true when a point with the margin around it, half of its stroke, is
    // outside the size of the image, by more than a hundredth of a point.
    private func outside(_ px: Float, _ py: Float, _ margin: Float) -> Bool {
        let e: Float = 0.01 - margin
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
                if font == nil && page.pageObj != nil {
                    page.pdf.fail("The text of an SVG on a page read from a PDF needs a font: "
                            + "set one with setFont, and add it to the page with addResource.")
                    page.addEMC()
                    page.endLink(link)
                    return [self.x + self.w, self.y + self.h]
                }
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
        drawnTiles = [:]
        filterWork = 0
        filterExtents = [:]
        outerClips = 0
        reach = [0.0, 0.0]
        if noPixels != page.pdf.isPDFA1() {
            forgetFilters()
            noPixels = page.pdf.isPDFA1()
        }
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
            if !SVGReader.isSwitchable(child) {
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
