/**
 * SVGState.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// What an element of an SVG file draws with: the properties it inherits from
/// its parent, changed by its own attributes, the rules of the style sheet for
/// its classes and its style attribute, in that order, and the transform from
/// its user space to that of the svg element. It starts as the svg element
/// before its attributes: an SVG fills black, strokes nothing, and a stroke is
/// one unit wide.
///
/// It is a class, and what changes a state changes a copy of it: a struct of this
/// size in the frames of the functions that call each other for the elements in
/// others took more stack than a thread other than the main one has.
final class SVGState {
    var fill: Int32 = Color.black           // Color.transparent is none
    var stroke: Int32 = Color.transparent
    var fillCurrent = false                 // currentColor: the color property, as it is where it is used
    var strokeCurrent = false
    var color: Int32 = Color.black          // The color property
    var fillAlpha: Float = 1.0              // The alpha of the fill color, as #f008 or rgba() has one
    var strokeAlpha: Float = 1.0
    var colorAlpha: Float = 1.0
    var strokeWidth: Float = 1.0            // In the user space of the element
    var evenOdd = false                     // fill-rule="evenodd"
    var clipEvenOdd = false                 // clip-rule="evenodd"
    var lineCap = CapStyle.BUTT
    var lineJoin = JoinStyle.MITER
    var miterLimit: Float = SVGState.miterLimit
    var fillOpacity: Float = 1.0
    var strokeOpacity: Float = 1.0
    var opacity: Float = 1.0                // The opacities of the element and its ancestors, multiplied
    var ownOpacity: Float = 1.0             // The opacity of the element itself, not inherited
    var matrix = SVGState.identity
    var viewport = [0.0, 0.0]               // The width and the height of the viewport, in user units
    var hidden = false                      // In <defs> and the like, or under display="none": not drawn
    var undisplayed = false                 // display="none", of the element itself, not inherited
    var nonScaling = false                  // vector-effect="non-scaling-stroke", not inherited
    // Of what is in a marker or a use: the element it is drawn for, or nil
    var context: SVGContext? = nil
    // Whose bounding box the gradient or the pattern of the fill is in, or nil
    var fillContext: SVGContext? = nil
    var strokeContext: SVGContext? = nil
    var invisible = false                   // visibility: not painted, but its children may be
    var dashArray: [Float]? = nil           // stroke-dasharray, in the user space; nil is a solid line
    var dashOffset: Float = 0.0
    var strokeFirst = false                 // paint-order: the stroke drawn before the fill
    var markersAt = 0                       // How many of the fill and the stroke are drawn after the markers
    var pixelated = false                   // image-rendering, of a picture whose pixels stay squares
    var linear = false                      // color-interpolation="linearRGB", of a gradient or a mask
    var fontSize: Float = 16.0              // In the user space; medium, as a browser has it
    var fontWeight = 400                    // normal 400, bold 700
    // The size and the weight of the parent, which em, %, bolder and lighter are
    // relative to, whatever the element gave before them.
    var parentFontSize: Float = 0.0
    var parentFontWeight = 0
    var italic = false                      // A font-style of italic or oblique
    var fontFamily = BundledFonts.SANS      // The family of the bundled fonts its names stand for
    var letterSpacing = 0.0
    var wordSpacing = 0.0
    var keepsSpaces = false                 // xml:space="preserve", or a white-space of pre
    var shift = 0.0                         // The baseline-shifts of a tspan and of those around it, upwards
    var ownShift = 0.0
    var decoration = 0                      // The text-decoration of the element itself, not inherited
    var lines = [SVGText.Line]()            // The text-decorations of the element and those around it
    var textAnchor = 0                      // 0 start, 1 middle, 2 end
    var baseline = 0                        // dominant-baseline: SVGText.BASELINE_MIDDLE and the like
    var markerStart = ""                    // The ids of the markers, inherited; "" for none
    var markerMid = ""
    var markerEnd = ""
    var clipPath = ""                       // The id of the clip path of the element itself, not inherited
    var mask = ""                           // The id of its mask, not inherited
    var filter = ""                         // Its filter, as written, not inherited; "" for none
    var blend = ""                          // mix-blend-mode, of the element itself, not inherited
    var isolation = ""                      // isolation, not inherited
    var maskAlpha = false                   // mask-type="alpha", of a mask element, not inherited
    var transform = SVGState.identity       // Of the element itself, not inherited
    var origin = ""                         // transform-origin, as written, not inherited
    var originInBox = false                 // Which is in the bounding box of the shape
    var maskMode = ""                       // The first one, not inherited
    var background: Int32 = 0               // Of the svg element of the file
    var backgroundAlpha: Float = 0.0
    var variables: SVGVariables? = nil      // The variables of CSS it has or inherits, or nil
    // The overflow of the element, not inherited unless it says inherit; "" unless given
    var overflow = ""
    var clips: [SVGPath]? = nil             // The clip paths of the element and of its ancestors
    var choices: [Choice]? = nil            // The children of the switches it is in, and its tests of systemLanguage
    var paints = [[UInt8]: Int32]()         // The colors of the gradients, by the bytes of their ids
    // The gradients, by the bytes of their ids, shared by every state, and those the
    // fill and the stroke are, or nil
    var gradients = [[UInt8]: SVGGradient]()
    var fillGradient: SVGGradient? = nil
    var strokeGradient: SVGGradient? = nil
    // The same of the patterns; the paint is the color after the url, if any
    var patterns = [[UInt8]: SVGPattern]()
    var fillPattern: SVGPattern? = nil
    var strokePattern: SVGPattern? = nil

    // Returns a copy of the state, which is changed without changing this one.
    func copy() -> SVGState {
        let copy = SVGState()
        copy.fill = fill
        copy.stroke = stroke
        copy.fillCurrent = fillCurrent
        copy.strokeCurrent = strokeCurrent
        copy.color = color
        copy.fillAlpha = fillAlpha
        copy.strokeAlpha = strokeAlpha
        copy.colorAlpha = colorAlpha
        copy.strokeWidth = strokeWidth
        copy.evenOdd = evenOdd
        copy.clipEvenOdd = clipEvenOdd
        copy.lineCap = lineCap
        copy.lineJoin = lineJoin
        copy.miterLimit = miterLimit
        copy.fillOpacity = fillOpacity
        copy.strokeOpacity = strokeOpacity
        copy.opacity = opacity
        copy.ownOpacity = ownOpacity
        copy.matrix = matrix
        copy.viewport = viewport
        copy.hidden = hidden
        copy.undisplayed = undisplayed
        copy.nonScaling = nonScaling
        copy.context = context
        copy.fillContext = fillContext
        copy.strokeContext = strokeContext
        copy.invisible = invisible
        copy.dashArray = dashArray
        copy.dashOffset = dashOffset
        copy.strokeFirst = strokeFirst
        copy.markersAt = markersAt
        copy.pixelated = pixelated
        copy.linear = linear
        copy.fontSize = fontSize
        copy.fontWeight = fontWeight
        copy.parentFontSize = parentFontSize
        copy.parentFontWeight = parentFontWeight
        copy.italic = italic
        copy.fontFamily = fontFamily
        copy.letterSpacing = letterSpacing
        copy.wordSpacing = wordSpacing
        copy.keepsSpaces = keepsSpaces
        copy.shift = shift
        copy.ownShift = ownShift
        copy.decoration = decoration
        copy.lines = lines
        copy.textAnchor = textAnchor
        copy.baseline = baseline
        copy.markerStart = markerStart
        copy.markerMid = markerMid
        copy.markerEnd = markerEnd
        copy.clipPath = clipPath
        copy.mask = mask
        copy.filter = filter
        copy.blend = blend
        copy.isolation = isolation
        copy.maskAlpha = maskAlpha
        copy.transform = transform
        copy.origin = origin
        copy.originInBox = originInBox
        copy.maskMode = maskMode
        copy.background = background
        copy.backgroundAlpha = backgroundAlpha
        copy.variables = variables
        copy.overflow = overflow
        copy.clips = clips
        copy.choices = choices
        copy.paints = paints
        copy.gradients = gradients
        copy.fillGradient = fillGradient
        copy.strokeGradient = strokeGradient
        copy.patterns = patterns
        copy.fillPattern = fillPattern
        copy.strokePattern = strokePattern
        return copy
    }

    // The matrices of transforms are [a b c d e f], which take x, y to
    // a*x + c*y + e, b*x + d*y + f, as SVG writes them.
    static let identity: [Double] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]

    // The stroke-miterlimit of SVG unless given; that of a PDF is 10.
    static let miterLimit: Float = 4.0

    // Built once per process; avoids reflecting over ColorMap on every
    // color parsed.
    private static let colorMap: [String: Int32] = {
        var map: [String: Int32] = [:]
        let mirror = Mirror(reflecting: ColorMap())
        for child in mirror.children {
            if let label = child.label, let value = child.value as? Int32 {
                map[label] = value
            }
        }
        return map
    }()

    /// How long the value of a property may be, in bytes. A longer one is left
    /// out, as it is read again for each element that has it: a rule with a fill
    /// of 1 MB and 20,000 elements took 43 s.
    static let maxProperty = 4096

    /// A declaration of a style attribute or of a rule.
    struct Declaration {
        let name: String
        let value: String
        let important: Bool
    }

    /// Returns the declarations of a style attribute or of a rule, name: value;
    /// each, but for those too long. The names of properties are in any case, and
    /// those of variables, which start with --, as they are written.
    static func parseDeclarations(_ text: String) -> [Declaration] {
        var declarations = [Declaration]()
        let bytes = withoutComments(Array(text.utf8))
        for declaration in bytes.split(separator: UInt8(ascii: ";")) {
            guard let colon = declaration.firstIndex(of: UInt8(ascii: ":")) else {
                continue
            }
            var name = trimSpace(string(declaration[..<colon]))
            if !hasPrefix(name, "--") {
                name = toLower(name)
            }
            var value = trimSpace(string(declaration[(colon + 1)...]))
            var important = false
            if let mark = value.utf8.lastIndex(of: UInt8(ascii: "!")),
                    toLower(trimSpace(String(value[value.utf8.index(after: mark)...]))) == "important" {
                value = trimSpace(String(value[..<mark]))
                important = true
            }
            if !name.isEmpty && !value.isEmpty && value.utf8.count <= maxProperty {
                declarations.append(Declaration(name: name, value: value, important: important))
            }
        }
        return declarations
    }

    /// Returns the text of CSS without its comments, a space for each. One that is
    /// not closed runs to the end of the text.
    static func withoutComments(_ text: [UInt8]) -> [UInt8] {
        let slash = UInt8(ascii: "/")
        let star = UInt8(ascii: "*")
        if !text.contains(slash) {
            return text
        }
        var uncommented = [UInt8]()
        uncommented.reserveCapacity(text.count)
        var i = 0
        while i < text.count {
            if text[i] != slash || i + 1 == text.count || text[i + 1] != star {
                uncommented.append(text[i])
                i += 1
                continue
            }
            i += 2
            while i + 1 < text.count && !(text[i] == star && text[i + 1] == slash) {
                i += 1
            }
            if i + 1 >= text.count {
                break
            }
            uncommented.append(UInt8(ascii: " "))
            i += 2
        }
        return uncommented
    }

    /// Sets a property of the state, of a presentation attribute, a rule or a
    /// style attribute. Properties that PDFjet does not draw, and values it
    /// cannot read, are left as they are inherited.
    func setProperty(_ name: String, _ value: String) {
        let value = SVGState.trimSpace(value)
        if value.utf8.count > SVGState.maxProperty {
            return
        }
        if name == "overflow" {     // Read by elementState, inherit too
            overflow = SVGState.toLower(value)
            return
        }
        // Read by elementState, inherit too, and a value that is none is left out
        if name == "mix-blend-mode" {
            let value = SVGState.toLower(value)
            if value == "inherit" || SVGBlend.mode(value) != nil {
                blend = value
            }
            return
        }
        if name == "isolation" {
            isolation = SVGState.toLower(value)
            return
        }
        if value == "inherit" {
            // The parent's value, not one the element gave before: <text
            // font-size="40" style="font-size:inherit"> in a group of 16 drew
            // at 40. The other properties keep what they are.
            if name == "font-size" {
                fontSize = parentFontSize
            } else if name == "font-weight" {
                fontWeight = parentFontWeight
            }
            return
        }
        switch name {
        case "fill", "stroke":
            setPaint(name == "stroke", value)
        case "color":
            if let (c, alpha) = SVGState.parseColor(value) {
                color = c
                colorAlpha = alpha
            }
        case "stroke-width":
            let (width, ok) = length(value, diagonal())
            if ok && width >= 0.0 {
                strokeWidth = Float(width)
            }
        case "fill-rule":
            if value == "evenodd" {
                evenOdd = true
            } else if value == "nonzero" {
                evenOdd = false
            }
        case "clip-rule":
            if value == "evenodd" {
                clipEvenOdd = true
            } else if value == "nonzero" {
                clipEvenOdd = false
            }
        case "stroke-linecap":
            switch value {
            case "butt": lineCap = CapStyle.BUTT
            case "round": lineCap = CapStyle.ROUND
            case "square": lineCap = CapStyle.PROJECTING_SQUARE
            default: break
            }
        case "stroke-linejoin":
            switch value {
            case "miter", "miter-clip", "arcs": lineJoin = JoinStyle.MITER
            case "round": lineJoin = JoinStyle.ROUND
            case "bevel": lineJoin = JoinStyle.BEVEL
            default: break
            }
        case "stroke-miterlimit":
            // Below 1 is an error in SVG, and a PDF has to be able to hold it
            if let limit = SVGState.parseFloat(value), limit >= 1.0, FastFloat.isWritable(limit) {
                miterLimit = limit
            }
        case "opacity", "fill-opacity", "stroke-opacity":
            guard let alpha = SVGState.parseOpacity(value) else {
                return
            }
            if name == "opacity" {
                ownOpacity = alpha
            } else if name == "fill-opacity" {
                fillOpacity = alpha
            } else {
                strokeOpacity = alpha
            }
        case "display":
            undisplayed = value == "none"
        case "visibility":
            if value == "hidden" || value == "collapse" {
                invisible = true
            } else if value == "visible" {
                invisible = false
            }
        case "stroke-dasharray":
            dashArray = parseDashArray(value)
        case "stroke-dashoffset":
            let (offset, ok) = length(value, diagonal())
            if ok {
                dashOffset = Float(offset)
            }
        case "paint-order":
            setPaintOrder(value)
        case "image-rendering":
            pixelated = value == "pixelated" || value == "crisp-edges" || value == "optimizeSpeed"
        case "color-interpolation":
            linear = value == "linearRGB"
        case "background", "background-color":
            if let (c, alpha) = SVGState.parseColor(value) {
                background = c
                backgroundAlpha = alpha
            }
        case "mask-mode":
            let modes = value.utf8.split(separator: UInt8(ascii: ","), omittingEmptySubsequences: false)
                    .map { SVGState.trimSpace(SVGState.string($0)) }
            if modes.allSatisfy({ $0 == "alpha" || $0 == "luminance" || $0 == "match-source" }) {
                maskMode = modes[0]
            }
        case "transform":
            // One it cannot read is none
            if let matrix = SVGState.parseTransform(value, viewport) {
                transform = matrix
            } else if value == "none" {
                transform = SVGState.identity
            }
        case "vector-effect":
            nonScaling = value == "non-scaling-stroke"
        case "transform-origin":
            origin = value
        case "transform-box":
            originInBox = value == "fill-box"
        case "mask-type":
            maskAlpha = value == "alpha"
        case "clip-path":
            clipPath = SVGState.urlId(value)
        case "mask":
            mask = SVGState.urlId(value)
        case "filter":
            filter = (value == "none") ? "" : value
        case "marker-start":
            markerStart = SVGState.urlId(value)
        case "marker-mid":
            markerMid = SVGState.urlId(value)
        case "marker-end":
            markerEnd = SVGState.urlId(value)
        case "marker":
            markerStart = SVGState.urlId(value)
            markerMid = markerStart
            markerEnd = markerStart
        default:
            setTextProperty(name, value)
        }
    }

    // Sets a property of a text.
    private func setTextProperty(_ name: String, _ value: String) {
        switch name {
        case "font-size":
            if let size = SVGState.parseFontSize(value, parentFontSize) {
                fontSize = size
            }
        case "font-weight":
            if let weight = SVGState.parseFontWeight(value, parentFontWeight) {
                fontWeight = weight
            }
        case "font-style":
            if value == "italic" || SVGState.hasPrefix(value, "oblique") {
                italic = true
            } else if value == "normal" {
                italic = false
            }
        case "font-family":
            fontFamily = BundledFonts.familyOf(value)
        case "font":
            setFont(value)
        case "text-anchor":
            switch value {
            case "start": textAnchor = 0
            case "middle": textAnchor = 1
            case "end": textAnchor = 2
            default: break
            }
        case "letter-spacing", "word-spacing":
            var (spacing, ok) = length(value, Double(fontSize))
            if value == "normal" {
                (spacing, ok) = (0.0, true)
            }
            if !ok {
                return
            }
            if name == "letter-spacing" {
                letterSpacing = spacing
            } else {
                wordSpacing = spacing
            }
        case "xml:space":
            keepsSpaces = value == "preserve"
        case "white-space":
            switch value {
            case "pre", "pre-wrap", "break-spaces", "preserve": keepsSpaces = true
            case "normal", "nowrap", "pre-line", "collapse": keepsSpaces = false
            default: break
            }
        case "baseline-shift":
            switch value {
            case "baseline":
                ownShift = 0.0
            case "sub":
                ownShift = -0.2 * Double(parentFontSize)
            case "super":
                ownShift = 0.33 * Double(parentFontSize)
            default:
                let (shift, ok) = length(value, Double(fontSize))
                if ok {
                    ownShift = shift
                }
            }
        case "text-decoration", "text-decoration-line":
            decoration = 0
            for field in SVGState.fields(value) {
                switch field {
                case "underline": decoration |= SVGText.UNDERLINE
                case "overline": decoration |= SVGText.OVERLINE
                case "line-through": decoration |= SVGText.LINE_THROUGH
                default: break
                }
            }
        case "dominant-baseline", "alignment-baseline":
            switch value {
            case "middle": baseline = SVGText.BASELINE_MIDDLE
            case "central": baseline = SVGText.BASELINE_CENTRAL
            case "hanging": baseline = SVGText.BASELINE_HANGING
            case "auto", "alphabetic", "baseline": baseline = SVGText.BASELINE_ALPHABETIC
            case "ideographic", "text-after-edge", "after-edge", "text-bottom": baseline = SVGText.BASELINE_BOTTOM
            case "text-before-edge", "before-edge", "text-top": baseline = SVGText.BASELINE_TOP
            case "mathematical": baseline = SVGText.BASELINE_MATHEMATICAL
            default: break
            }
        default:
            break
        }
    }

    // Sets the fill or the stroke.
    private func setPaint(_ isStroke: Bool, _ value: String) {
        if value == "context-fill" || value == "context-stroke" {
            takePaint(isStroke, value == "context-stroke")
            return
        }
        guard let (paint, alpha, current) = SVGState.parsePaint(value, paints) else {
            return
        }
        var gradient: SVGGradient? = nil
        var pattern: SVGPattern? = nil
        if SVGState.isURL(value) {
            let id = Array(SVGState.urlId(value).utf8)
            gradient = gradients[id]
            pattern = patterns[id]
        }
        if isStroke {
            strokeContext = nil
            stroke = paint
            strokeAlpha = alpha
            strokeCurrent = current
            strokeGradient = gradient
            strokePattern = pattern
        } else {
            fillContext = nil
            fill = paint
            fillAlpha = alpha
            fillCurrent = current
            fillGradient = gradient
            fillPattern = pattern
        }
    }

    // Sets the order of the fill, the stroke and the markers: those that are not
    // named come after the others, in the usual order. A list with an error is
    // left out.
    private func setPaintOrder(_ value: String) {
        let names = ["fill", "stroke", "markers"]
        var order = SVGState.fields(value)
        for (i, name) in order.enumerated() {
            if !names.contains(name) && (name != "normal" || order.count > 1) || order[..<i].contains(name) {
                return
            }
        }
        for name in names where !order.contains(name) {
            order.append(name)
        }
        order.removeAll { $0 == "normal" }
        strokeFirst = order.firstIndex(of: "stroke")! < order.firstIndex(of: "fill")!
        markersAt = 2 - order.firstIndex(of: "markers")!
    }

    // Makes the fill or the stroke that of the path that has the marker the element
    // is in, or none.
    private func takePaint(_ isStroke: Bool, _ fromStroke: Bool) {
        var paint: Int32 = Color.transparent
        var alpha: Float = 1.0
        var gradient: SVGGradient? = nil
        var pattern: SVGPattern? = nil
        var box = context       // The gradient or the pattern is in the bounding box of the same element
        if let from = context?.state {
            if fromStroke && from.strokeContext != nil {
                box = from.strokeContext
            } else if !fromStroke && from.fillContext != nil {
                box = from.fillContext
            }
            if fromStroke ? from.strokeCurrent : from.fillCurrent {
                paint = from.color
                alpha = from.colorAlpha
            } else if fromStroke {
                paint = from.stroke
                alpha = from.strokeAlpha
                gradient = from.strokeGradient
                pattern = from.strokePattern
            } else {
                paint = from.fill
                alpha = from.fillAlpha
                gradient = from.fillGradient
                pattern = from.fillPattern
            }
        }
        if isStroke {
            stroke = paint
            strokeAlpha = alpha
            strokeGradient = gradient
            strokePattern = pattern
            strokeCurrent = false
            strokeContext = box
        } else {
            fill = paint
            fillAlpha = alpha
            fillGradient = gradient
            fillPattern = pattern
            fillCurrent = false
            fillContext = box
        }
    }

    // Makes the property what it is in the other state, and returns false for one
    // that is not inherited, or not one of a state.
    func copyProperty(_ from: SVGState, _ name: String) -> Bool {
        switch name {
        case "fill":
            fill = from.fill
            fillAlpha = from.fillAlpha
            fillCurrent = from.fillCurrent
            fillGradient = from.fillGradient
            fillPattern = from.fillPattern
            fillContext = from.fillContext
        case "stroke":
            stroke = from.stroke
            strokeAlpha = from.strokeAlpha
            strokeCurrent = from.strokeCurrent
            strokeGradient = from.strokeGradient
            strokePattern = from.strokePattern
            strokeContext = from.strokeContext
        case "color":
            color = from.color
            colorAlpha = from.colorAlpha
        case "stroke-width": strokeWidth = from.strokeWidth
        case "fill-rule": evenOdd = from.evenOdd
        case "clip-rule": clipEvenOdd = from.clipEvenOdd
        case "stroke-linecap": lineCap = from.lineCap
        case "stroke-linejoin": lineJoin = from.lineJoin
        case "baseline-shift": ownShift = from.ownShift
        case "image-rendering": pixelated = from.pixelated
        case "color-interpolation": linear = from.linear
        case "paint-order":
            strokeFirst = from.strokeFirst
            markersAt = from.markersAt
        case "stroke-miterlimit": miterLimit = from.miterLimit
        case "fill-opacity": fillOpacity = from.fillOpacity
        case "stroke-opacity": strokeOpacity = from.strokeOpacity
        case "visibility": invisible = from.invisible
        case "stroke-dasharray": dashArray = from.dashArray
        case "stroke-dashoffset": dashOffset = from.dashOffset
        case "font-size": fontSize = from.fontSize
        case "font-weight": fontWeight = from.fontWeight
        case "font-style": italic = from.italic
        case "font-family": fontFamily = from.fontFamily
        case "text-anchor": textAnchor = from.textAnchor
        case "letter-spacing": letterSpacing = from.letterSpacing
        case "word-spacing": wordSpacing = from.wordSpacing
        case "marker-start": markerStart = from.markerStart
        case "marker-mid": markerMid = from.markerMid
        case "marker-end": markerEnd = from.markerEnd
        case "opacity": ownOpacity = from.ownOpacity
        default: return false
        }
        return true
    }

    // Makes the dashes those of a path whose length is the pathLength it is given.
    func fitDashes(_ operations: [PathOp], _ pathLength: String) {
        guard let given = SVGState.parseLength(pathLength) else {
            return
        }
        if given == 0.0 {
            dashArray = nil     // The dashes are without end
            return
        }
        guard given > 0.0, let curve = SVGCurve(operations) else {
            return
        }
        let scale = Float(curve.length / Double(given))
        dashArray = dashArray?.map { $0 * scale }
        dashOffset *= scale
    }

    // Reports whether what the element draws outside its viewport is cut off:
    // hidden and scroll are, as a page has no scrolling.
    func clipsOverflow() -> Bool {
        return overflow != "visible" && overflow != "auto"
    }

    // The alpha the fill is drawn with: its opacities and the alpha of its
    // color.
    func drawnFillAlpha() -> Float {
        return fillOpacity * opacity * (fillCurrent ? colorAlpha : fillAlpha)
    }

    // The alpha the stroke is drawn with.
    func drawnStrokeAlpha() -> Float {
        return strokeOpacity * opacity * (strokeCurrent ? colorAlpha : strokeAlpha)
    }

    // Reports whether the value starts as url(#id) does.
    static func isURL(_ value: String) -> Bool {
        return value.utf8.count > 4 && toLower(string(value.utf8.prefix(4))) == "url("
    }

    /// Returns the id of a reference, url(#id), with or without quotes, and ""
    /// for none or for a value of another kind.
    static func urlId(_ value: String) -> String {
        let value = trimSpace(value)
        let bytes = Array(value.utf8)
        guard isURL(value), let end = bytes.firstIndex(of: UInt8(ascii: ")")) else {
            return ""
        }
        if end < 4 {
            return ""
        }
        var id = Array(trimSpace(string(bytes[4..<end])).utf8)
        if id.count >= 2 && (id[0] == UInt8(ascii: "\"") || id[0] == UInt8(ascii: "'")) && id[id.count - 1] == id[0] {
            id = Array(trimSpace(string(id[1..<(id.count - 1)])).utf8)
        }
        if id.count < 2 || id[0] != UInt8(ascii: "#") {
            return ""
        }
        return string(id[1...])
    }

    // Reads a stroke-dasharray: the lengths of the dashes and the gaps, as many
    // again when they are an odd number. Returns nil, a solid line, for none, for a
    // length below zero or one it cannot read, and for lengths that are all zero.
    private func parseDashArray(_ value: String) -> [Float]? {
        if value == "none" {
            return nil
        }
        var lengths = [Float]()
        for field in SVGState.list(value) {
            let (length, ok) = self.length(field, diagonal())
            if !ok || length < 0.0 {
                return nil
            }
            lengths.append(Float(length))
        }
        var sum: Float = 0.0
        for length in lengths {
            sum += length
        }
        if lengths.isEmpty || sum == 0.0 {
            return nil
        }
        return (lengths.count % 2 == 0) ? lengths : lengths + lengths
    }

    // The font sizes of the keywords, as a browser has them.
    private static let fontSizes: [String: Float] = [
        "xx-small": 9.0, "x-small": 10.0, "small": 13.0, "medium": 16.0,
        "large": 18.0, "x-large": 24.0, "xx-large": 32.0, "xxx-large": 48.0,
    ]

    /// Reads a font-size: a length, a number of em or a percentage of the font
    /// size of the parent, or a keyword. Returns nil for a size it cannot read or
    /// one below zero.
    static func parseFontSize(_ value: String, _ parentSize: Float) -> Float? {
        if let size = fontSizes[value] {
            return size
        }
        if value == "larger" {
            return parentSize * 1.2
        }
        if value == "smaller" {
            return parentSize / 1.2
        }
        var size: Float?
        if hasSuffix(value, "rem") {
            size = parseFactor(value, 3).map { $0 * 16.0 }
        } else if hasSuffix(value, "ex") {
            size = parseFactor(value, 2).map { $0 * parentSize / 2.0 }
        } else if hasSuffix(value, "em") {
            size = parseFactor(value, 2).map { $0 * parentSize }
        } else if hasSuffix(value, "%") {
            size = parseFactor(value, 1).map { $0 * parentSize / 100.0 }
        } else {
            size = parseLength(value)
        }
        guard let fontSize = size, fontSize >= 0.0, fontSize.isFinite else {
            return nil
        }
        return fontSize
    }

    // Reads a number before a unit of as many bytes, or returns nil.
    private static func parseFactor(_ text: String, _ unit: Int) -> Float? {
        return parseFloat(trimSpace(string(text.utf8.dropLast(unit))))
    }

    /// Reads a font-weight, from 1 to 1000: normal is 400 and bold 700, and
    /// bolder and lighter are those of CSS, from the weight of the parent.
    /// Returns nil for a weight it cannot read.
    static func parseFontWeight(_ value: String, _ parentWeight: Int) -> Int? {
        if value == "normal" {
            return 400
        } else if value == "bold" {
            return 700
        } else if value == "bolder" {
            return (parentWeight < 350) ? 400 : (parentWeight < 550) ? 700 : 900
        } else if value == "lighter" {
            return (parentWeight < 550) ? 100 : (parentWeight < 750) ? 400 : 700
        }
        guard let weight = parseFactor(value, 0), weight >= 1.0, weight <= 1000.0 else {
            return nil
        }
        return Int((Double(weight) + 0.5).rounded(.down))     // Java's Math.round
    }

    // Sets the size, the weight, the style and the family of the font
    // shorthand, such as "bold 10px sans-serif": the words before the size,
    // then the size, which may have a line height after a slash, then the
    // family. A shorthand without a weight is normal.
    private func setFont(_ value: String) {
        var weight = 400
        var italic = false
        let fields = SVGState.fields(value)
        for (i, field) in fields.enumerated() {
            let slash = field.utf8.contains(UInt8(ascii: "/"))
            let size = SVGState.string(field.utf8.prefix(while: { $0 != UInt8(ascii: "/") }))
            // A size has a unit or is a keyword; a number alone is a weight.
            if let last = size.utf8.last, last < 0x30 || last > 0x39,
                    let fontSize = SVGState.parseFontSize(size, self.parentFontSize) {
                self.fontSize = fontSize
                self.fontWeight = weight
                self.italic = italic
                // The family after the size, and a line height after a slash
                // written apart from it
                var from = i + 1
                if !slash && from < fields.count && SVGState.hasPrefix(fields[from], "/") {
                    from += (fields[from] == "/") ? 2 : 1
                }
                self.fontFamily = BundledFonts.familyOf(
                        (from < fields.count) ? fields[from...].joined(separator: " ") : "")
                return
            }
            if field == "italic" || field == "oblique" {
                italic = true
                continue
            }
            if let w = SVGState.parseFontWeight(field, self.parentFontWeight) {
                weight = w
            }
        }
    }

    // Reads the value of a fill or a stroke: none, currentColor, a color, or a
    // url of a gradient, whose color in the paints is the mean of its stops. A
    // url of anything else, a pattern, which setProperty finds, or an element that
    // is not there, is the color after it, which SVG draws when it cannot draw
    // the url, or none, as a browser draws it. Returns the paint, its alpha and
    // whether it is currentColor, or nil for a value that leaves the paint as it is
    // inherited. none and currentColor are keywords of CSS, in any case.
    static func parsePaint(_ value: String, _ paints: [[UInt8]: Int32]) -> (Int32, Float, Bool)? {
        var value = value
        if isURL(value) {
            let bytes = Array(value.utf8)
            guard let end = bytes.firstIndex(of: UInt8(ascii: ")")) else {
                return nil
            }
            if let gradient = paints[Array(urlId(string(bytes[...end])).utf8)] {
                return (gradient, 1.0, false)
            }
            value = trimSpace(string(bytes[(end + 1)...]))
            if value.isEmpty {
                value = "none"
            }
        }
        let keyword = toLower(value)
        if keyword == "none" {
            return (Color.transparent, 1.0, false)
        }
        if keyword == "currentcolor" {
            return (0, 1.0, true)
        }
        guard let (color, alpha) = parseColor(value) else {
            return nil
        }
        return (color, alpha, false)
    }

    /// Reads a color and its alpha: #rgb, #rgba, #rrggbb, #rrggbbaa, rgb() of
    /// three numbers or percentages, hsl(), with an alpha after them in either,
    /// or a name. Returns nil for a color it does not know.
    static func parseColor(_ value: String) -> (Int32, Float)? {
        if hasPrefix(value, "#") {
            // The digits are counted in bytes, as the other ports count them.
            var hex = Array(value.utf8.dropFirst())
            if hex.count == 3 || hex.count == 4 {
                hex = hex.flatMap { [$0, $0] }
            }
            guard hex.count == 6 || hex.count == 8, let c = Int32(string(hex[0..<6]), radix: 16) else {
                return nil
            }
            if hex.count == 6 {
                return (c, 1.0)
            }
            return Int32(string(hex[6...]), radix: 16).map { (c, Float(max($0, 0)) / 255.0) }
        }
        let lower = toLower(value)
        let hsl = hasPrefix(lower, "hsl(") || hasPrefix(lower, "hsla(")
        if hsl || hasPrefix(lower, "rgb(") || hasPrefix(lower, "rgba(") {
            return parseFunction(Array(lower.utf8), hsl)
        }
        return colorMap[lower].map { ($0, 1.0) }
    }

    // Reads the color of rgb() or of hsl().
    private static func parseFunction(_ lower: [UInt8], _ hsl: Bool) -> (Int32, Float)? {
        guard let open = lower.firstIndex(of: UInt8(ascii: "(")),
                let end = lower.firstIndex(of: UInt8(ascii: ")")), end > open else {
            return nil
        }
        let parts = lower[(open + 1)..<end].split(whereSeparator: {
            $0 == UInt8(ascii: ",") || $0 == UInt8(ascii: "/") || isSVGSpace($0)
        }).map { string($0) }
        if parts.count < 3 {
            return nil
        }
        let alpha = (parts.count > 3) ? parseOpacity(parts[3]) ?? 1.0 : 1.0
        if hsl {
            return parseHSL(parts).map { ($0, alpha) }
        }
        var rgb: Int32 = 0
        var percents = 0    // 1 for a number and 2 for a percentage
        for part in parts[0..<3] {
            let percent = hasSuffix(part, "%")
            percents += percent ? 2 : 1
            guard let number = parseDouble(percent ? string(part.utf8.dropLast()) : part), number.isFinite else {
                return nil
            }
            let channel = (number * (percent ? 2.55 : 1.0)).rounded()
            rgb = rgb << 8 | Int32(goMax(0.0, goMin(255.0, channel)))
        }
        if percents != 3 && percents != 6 {
            return nil      // Numbers and percentages
        }
        return (rgb, alpha)
    }

    // Returns the color of the hue, the saturation and the lightness of
    // hsl(), by the formula of CSS Color 4, or nil for one it cannot read.
    private static func parseHSL(_ parts: [String]) -> Int32? {
        guard let hue = parseHue(parts[0]), let saturation = parsePercentage(parts[1]),
              let lightness = parsePercentage(parts[2]) else {
            return nil
        }
        let a = saturation * goMin(lightness, 1.0 - lightness)
        var rgb: Int32 = 0
        for n in [0.0, 8.0, 4.0] {
            let k = (n + hue / 30.0).truncatingRemainder(dividingBy: 12.0)
            let channel = lightness - a * goMax(-1.0, goMin(goMin(k - 3.0, 9.0 - k), 1.0))
            rgb = rgb << 8 | Int32(goMax(0.0, goMin(255.0, (channel * 255.0).rounded())))
        }
        return rgb
    }

    // Reads a hue, in degrees unless it has a unit, and returns it from 0 to
    // 360, or nil for one it cannot read.
    private static func parseHue(_ text: String) -> Double? {
        guard let angle = parseAngle(text) else {
            return nil
        }
        let hue = angle.truncatingRemainder(dividingBy: 360.0)
        return (hue < 0.0) ? hue + 360.0 : hue
    }

    /// Reads an angle, in degrees unless it has a unit, and returns it in degrees,
    /// or nil for one it cannot read or that is too large for its unit.
    static func parseAngle(_ text: String) -> Double? {
        var scale = 1.0
        var digits = text
        for (unit, degrees) in [("deg", 1.0), ("grad", 0.9), ("rad", 57.29577951308232), ("turn", 360.0)]
                where hasSuffix(digits, unit) {
            digits = string(digits.utf8.dropLast(unit.utf8.count))
            scale = degrees
            break
        }
        guard let number = parseDouble(digits), (number * scale).isFinite else {
            return nil
        }
        return number * scale
    }

    // Reads a saturation or a lightness, with or without its percent sign,
    // and returns it between 0 and 1, or nil for one it cannot read.
    private static func parsePercentage(_ text: String) -> Double? {
        guard let number = parseDouble(hasSuffix(text, "%") ? string(text.utf8.dropLast()) : text),
                number.isFinite else {
            return nil
        }
        return goMax(0.0, goMin(1.0, number / 100.0))
    }

    /// Reads an opacity, a number or a percentage, and returns it between 0 and 1,
    /// or nil for one it cannot read.
    static func parseOpacity(_ value: String) -> Float? {
        let percent = hasSuffix(value, "%")
        guard let number = parseDouble(trimSpace(percent ? string(value.utf8.dropLast()) : value)),
                !number.isNaN else {
            return nil
        }
        return Float(goMax(0.0, goMin(1.0, number * (percent ? 0.01 : 1.0))))
    }

    // The units of a length in an SVG file, in its user units, pixels, of which an
    // inch has 96.
    private static let userUnits: [(String, Float)] = [
        ("px", 1.0), ("pt", 96.0/72.0), ("pc", 16.0),
        ("in", 96.0), ("mm", 96.0/25.4), ("cm", 96.0/2.54), ("Q", 96.0/101.6),
    ]

    /// Returns the number of the length, its unit taken off, and the size of its
    /// unit, 1 for a length without one.
    static func unitOf(_ value: String, _ units: [(String, Float)]) -> (String, Float) {
        let value = trimSpace(value)
        for (suffix, size) in units where hasSuffix(value, suffix) {
            return (trimSpace(string(value.utf8.dropLast(suffix.utf8.count))), size)
        }
        return (value, 1.0)
    }

    /// Reads a length in user units, with or without a unit, of which an inch has
    /// 96; an empty value is 0, as an omitted attribute. Returns nil for one that
    /// is not a number.
    static func parseLength(_ value: String) -> Float? {
        let (text, scale) = unitOf(value, userUnits)
        if text.isEmpty {
            return 0.0
        }
        guard let number = parseFloat(text), number.isFinite else {
            return nil
        }
        return number * scale
    }

    /// Reads a length of the element, in user units: a percentage is of the whole,
    /// and an em, an ex and a rem are of the font size. The second is false for one
    /// it cannot read, or that is not finite as a Float.
    func length(_ value: String, _ whole: Double) -> (Double, Bool) {
        return SVGState.length(value, whole, fontSize)
    }

    static func length(_ value: String, _ whole: Double, _ fontSize: Float) -> (Double, Bool) {
        let value = trimSpace(value)
        var unit = 0.0
        var size = 0
        if hasSuffix(value, "%") {
            unit = whole/100.0
            size = 1
        } else if hasSuffix(value, "rem") {
            unit = 16.0
            size = 3
        } else if hasSuffix(value, "em") {
            unit = Double(fontSize)
            size = 2
        } else if hasSuffix(value, "ex") {
            unit = Double(fontSize)/2.0
            size = 2
        } else {
            guard let length = parseLength(value) else {
                return (0.0, false)
            }
            return (Double(length), !value.isEmpty && !length.isInfinite)
        }
        guard let number = parseDouble(trimSpace(string(value.utf8.dropLast(size)))) else {
            return (0.0, false)
        }
        let length = number * unit
        if length.isNaN || abs(length) > Double(Float.greatestFiniteMagnitude) {
            return (0.0, false)
        }
        return (length, true)
    }

    /// Returns what a percentage that is neither of a width nor of a height is of:
    /// the diagonal of the viewport over the square root of 2.
    func diagonal() -> Double {
        let w = viewport[0]
        let h = viewport[1]
        return (w*w + h*h).squareRoot() / 2.0.squareRoot()
    }

    /// Reads a coordinate or a size of a shape, and returns 0 for one it
    /// cannot read, a percentage among them.
    static func parseCoordinate(_ value: String) -> Double {
        guard let length = parseLength(value), !hasSuffix(trimSpace(value), "%") else {
            return 0.0
        }
        return Double(length)
    }

    /// Reads a list of numbers, as the points of a polygon or the arguments of
    /// a transform are written: separated by white space or a comma, or by
    /// nothing where a sign or a second point starts the next one. Returns nil
    /// for a list with something that is not a finite number.
    static func parseNumbers(_ text: String) -> [Double]? {
        let bytes = Array(text.utf8)
        var numbers = [Double]()
        var start = 0           // Of the number being read
        var point = false       // Whether it has its decimal point
        func flush(_ end: Int) -> Bool {
            if start < end {
                guard let number = parseDouble(string(bytes[start..<end])), number.isFinite else {
                    return false
                }
                numbers.append(number)
            }
            start = end
            point = false
            return true
        }
        for (i, ch) in bytes.enumerated() {
            if isSVGSpace(ch) || ch == UInt8(ascii: ",") {
                if !flush(i) {
                    return nil
                }
                start = i + 1
            } else if (ch == UInt8(ascii: "-") || ch == UInt8(ascii: "+"))
                    && !(i > start && bytes[i - 1] | 0x20 == UInt8(ascii: "e")) || ch == UInt8(ascii: ".") && point {
                if !flush(i) {
                    return nil
                }
            }
            point = point || ch == UInt8(ascii: ".")
        }
        return flush(bytes.count) ? numbers : nil
    }

    /// Returns the transform that is n, then m.
    static func multiply(_ m: [Double], _ n: [Double]) -> [Double] {
        return [
            m[0]*n[0] + m[2]*n[1],
            m[1]*n[0] + m[3]*n[1],
            m[0]*n[2] + m[2]*n[3],
            m[1]*n[2] + m[3]*n[3],
            m[0]*n[4] + m[2]*n[5] + m[4],
            m[1]*n[4] + m[3]*n[5] + m[5],
        ]
    }

    /// Returns a sine, a cosine or a tangent to 14 decimals: the last bits are not the
    /// same in every language and on every computer, and may say whether what a transform
    /// makes flat has a size at all.
    static func steady(_ value: Double) -> Double {
        return (value*1e14 + 0.5).rounded(.down) / 1e14
    }

    /// Returns the matrix of a transform, the list of its matrix, translate,
    /// scale, rotate, skewX and skewY, applied from the last to the first, and
    /// those of CSS alone: translateX and Y, scaleX and Y, and skew, lengths in px
    /// and the other units or, of the viewport, in percent, and angles in deg, grad,
    /// rad and turn. The transform attribute, which is read with no viewport, has
    /// numbers alone. Returns nil for a list PDFjet cannot read, which is drawn as
    /// if the element had none.
    static func parseTransform(_ text: String, _ viewport: [Double]?) -> [Double]? {
        var matrix = identity
        let bytes = Array(trimSpace(text).utf8)
        var i = 0
        while i < bytes.count {
            guard let open = bytes[i...].firstIndex(of: UInt8(ascii: "(")),
                    let end = bytes[i...].firstIndex(of: UInt8(ascii: ")")), end >= open else {
                return nil
            }
            let name = trimSpace(string(bytes[i..<open]))
            guard let args = parseArguments(name, string(bytes[(open + 1)..<end]), viewport),
                    let m = matrixOf(name, args, viewport != nil) else {
                return nil
            }
            matrix = multiply(matrix, m)
            i = SVG.skipSpaces(bytes, end + 1)
            if i < bytes.count && bytes[i] == UInt8(ascii: ",") {
                i = SVG.skipSpaces(bytes, i + 1)
                if i == bytes.count {
                    return nil
                }
            }
        }
        return matrix
    }

    // Returns the matrix of a function of a transform, or nil for one that is none;
    // css is whether those of CSS alone are read.
    private static func matrixOf(_ name: String, _ args: [Double], _ css: Bool) -> [Double]? {
        if !css && (name == "translateX" || name == "translateY" || name == "scaleX" || name == "scaleY"
                || name == "skew") {
            return nil
        }
        switch (name, args.count) {
        case ("matrix", 6):
            return args
        case ("translate", 1), ("translateX", 1):
            return [1.0, 0.0, 0.0, 1.0, args[0], 0.0]
        case ("translateY", 1):
            return [1.0, 0.0, 0.0, 1.0, 0.0, args[0]]
        case ("translate", 2):
            return [1.0, 0.0, 0.0, 1.0, args[0], args[1]]
        case ("scale", 1):
            return [args[0], 0.0, 0.0, args[0], 0.0, 0.0]
        case ("scaleX", 1):
            return [args[0], 0.0, 0.0, 1.0, 0.0, 0.0]
        case ("scaleY", 1):
            return [1.0, 0.0, 0.0, args[0], 0.0, 0.0]
        case ("scale", 2):
            return [args[0], 0.0, 0.0, args[1], 0.0, 0.0]
        case ("rotate", 1), ("rotate", 3):
            let angle = turn(args[0])
            let cosine = steady(cos(angle))
            let sine = steady(sin(angle))
            let m = [cosine, sine, -sine, cosine, 0.0, 0.0]
            if args.count == 1 {
                return m
            }
            return multiply([1.0, 0.0, 0.0, 1.0, args[1], args[2]],
                    multiply(m, [1.0, 0.0, 0.0, 1.0, -args[1], -args[2]]))
        case ("skewX", 1), ("skewY", 1), ("skew", 1), ("skew", 2):
            for angle in args where abs(angle).truncatingRemainder(dividingBy: 180.0) == 90.0 {
                return nil      // A skew of 90 degrees flattens everything: not a transform
            }
            if name == "skewY" {
                return [1.0, steady(tan(turn(args[0]))), 0.0, 1.0, 0.0, 0.0]
            }
            return [1.0, (args.count == 2) ? steady(tan(turn(args[1]))) : 0.0, steady(tan(turn(args[0]))),
                    1.0, 0.0, 0.0]
        default:
            return nil
        }
    }

    // Returns the radians of an angle of a transform.
    private static func turn(_ degrees: Double) -> Double {
        return degrees * Double.pi / 180.0
    }

    // Reads the arguments of a function of a transform: numbers, or, for those of
    // CSS, lengths and angles with their units.
    private static func parseArguments(_ name: String, _ text: String, _ viewport: [Double]?) -> [Double]? {
        guard let viewport = viewport else {
            let (numbers, valid) = SVG.points(text)
            return valid ? numbers : nil
        }
        if let args = parseNumbers(text) {
            return args
        }
        var args = [Double]()
        let fields = text.utf8.split(whereSeparator: { $0 == UInt8(ascii: ",") || isSVGSpace($0) }).map { string($0) }
        for (i, field) in fields.enumerated() {
            var value: Double?
            if hasPrefix(name, "translate") {
                let (length, ok) = SVGState.length(field, viewport[(i == 1 || name == "translateY") ? 1 : 0], 16.0)
                value = ok ? length : nil
            } else if hasPrefix(name, "skew") || name == "rotate" && i == 0 {
                value = parseAngle(field)
            } else if hasPrefix(name, "scale") {
                let fraction = SVGGradient.fraction(field, Double.nan)
                value = fraction.isNaN ? nil : fraction
            }
            guard let argument = value else {
                return nil
            }
            args.append(argument)
        }
        return args
    }

    // Returns the transform of the element about its transform-origin.
    func transformed() -> [Double] {
        if origin.isEmpty || transform == SVGState.identity {
            return transform
        }
        let (x, y) = originPoint()
        return SVGState.multiply([1.0, 0.0, 0.0, 1.0, x, y],
                SVGState.multiply(transform, [1.0, 0.0, 0.0, 1.0, -x, -y]))
    }

    // Returns the point of the transform-origin, 0, 0 for one it cannot read: one
    // or two lengths or percentages of the viewport, or words.
    private func originPoint() -> (Double, Double) {
        let words = ["left": "0%", "top": "0%", "center": "50%", "right": "100%", "bottom": "100%"]
        var fields = SVGState.fields(origin)
        if fields.isEmpty || fields.count > 3 {
            return (0.0, 0.0)
        }
        if fields.count == 1 {
            if fields[0] == "top" || fields[0] == "bottom" {
                fields.insert("center", at: 0)
            } else {
                fields.append("center")
            }
        }
        if fields[0] == "top" || fields[0] == "bottom" || fields[1] == "left" || fields[1] == "right" {
            fields.swapAt(0, 1)
        }
        let (x, ok) = length(words[fields[0]] ?? fields[0], viewport[0])
        let (y, ok2) = length(words[fields[1]] ?? fields[1], viewport[1])
        return (ok && ok2) ? (x, y) : (0.0, 0.0)
    }

    // The text below is read as the other ports read it: by code point, with
    // the white space of Unicode, and compared byte for byte, where Swift
    // compares characters, of one or more code points, and treats canonically
    // equivalent ones as equal.

    // Returns true for the white space of Unicode, as Go's unicode.IsSpace.
    static func isSpace(_ ch: Unicode.Scalar) -> Bool {
        if ch.value < 0x80 {    // Without a look at Unicode's tables, which is slow
            return ch.value == 0x20 || (ch.value >= 0x09 && ch.value <= 0x0D)
        }
        return ch.properties.isWhitespace
    }

    static func string<S: Sequence>(_ scalars: S) -> String where S.Element == Unicode.Scalar {
        return String(String.UnicodeScalarView(scalars))
    }

    static func hasPrefix(_ text: String, _ prefix: String) -> Bool {
        return text.utf8.starts(with: prefix.utf8)
    }

    static func hasSuffix(_ text: String, _ suffix: String) -> Bool {
        return text.utf8.reversed().starts(with: suffix.utf8.reversed())
    }

    static func equal(_ a: String, _ b: String) -> Bool {
        return a.utf8.elementsEqual(b.utf8)
    }

    /// Returns the text without the Unicode white space at its ends.
    static func trimSpace(_ text: String) -> String {
        let scalars = text.unicodeScalars
        var start = scalars.startIndex
        var end = scalars.endIndex
        while start < end && isSpace(scalars[start]) {
            start = scalars.index(after: start)
        }
        while end > start && isSpace(scalars[scalars.index(before: end)]) {
            end = scalars.index(before: end)
        }
        return String(scalars[start..<end])
    }

    /// Returns the words of the text, between its Unicode white space.
    static func fields(_ text: String) -> [String] {
        return text.unicodeScalars
                .split(whereSeparator: { isSpace($0) })
                .map { String($0) }
    }

    // Returns the text in lower case, a code point at a time.
    static func toLower(_ text: String) -> String {
        if text.utf8.allSatisfy({ $0 < 0x80 }) {
            let lower = text.utf8.map { ($0 >= 0x41 && $0 <= 0x5A) ? $0 + 0x20 : $0 }
            return String(decoding: lower, as: UTF8.self)
        }
        var lower = String.UnicodeScalarView()
        for scalar in text.unicodeScalars {
            if scalar == "\u{130}" {
                lower.append("i")   // The simple lower case of İ
            } else {
                lower.append(contentsOf: scalar.properties.lowercaseMapping.unicodeScalars)
            }
        }
        return String(lower)
    }

    /// Returns the words of the text, between its Unicode white space or commas.
    static func list(_ text: String) -> [String] {
        return text.unicodeScalars
                .split(whereSeparator: { $0 == "," || isSpace($0) })
                .map { String($0) }
    }

    static func string<S: Collection>(_ bytes: S) -> String where S.Element == UInt8 {
        return String(decoding: bytes, as: UTF8.self)
    }

    // Returns true for the white space of XML, which separates the numbers of a
    // list and the parts of a color.
    static func isSVGSpace(_ ch: UInt8) -> Bool {
        return ch == 0x20 || ch == 0x09 || ch == 0x0A || ch == 0x0D
    }

    /// Returns the number of the text, or nil for text that is not one: a
    /// number is written in decimal, a NaN is written nan, and a
    /// number too large for a Double is not read as an infinity.
    static func parseDouble(_ text: String) -> Double? {
        guard let number = Double(text), isNumber(text, number) else {
            return nil
        }
        return number
    }

    /// Returns the number of the text as a Float, as parseDouble reads it.
    static func parseFloat(_ text: String) -> Float? {
        guard let number = Float(text), isNumber(text, Double(number)) else {
            return nil
        }
        return number
    }

    // Only a number written in decimal: a hexadecimal number, as 0x1p3, is none
    // of SVG's, and C# did not read one (review of 17 October 2026).
    private static func isNumber(_ text: String, _ number: Double) -> Bool {
        if number.isFinite {
            return text.utf8.allSatisfy { ch in
                (ch >= 0x30 && ch <= 0x39) || ch == 0x2E || ch | 0x20 == 0x65 || ch == 0x2B || ch == 0x2D
            }
        }
        let digits = text.lowercased()
        if number.isNaN {
            return digits == "nan"
        }
        return digits.hasSuffix("inf") || digits.hasSuffix("infinity")
    }

    // The math.Min and math.Max of the other ports: NaN if either number is,
    // and -0 less than +0.
    static func goMin(_ x: Double, _ y: Double) -> Double {
        if x == -Double.infinity || y == -Double.infinity {
            return -Double.infinity
        }
        if x.isNaN || y.isNaN {
            return Double.nan
        }
        if x == 0.0 && y == 0.0 {
            return x.sign == .minus ? x : y
        }
        return x < y ? x : y
    }

    static func goMax(_ x: Double, _ y: Double) -> Double {
        if x == Double.infinity || y == Double.infinity {
            return Double.infinity
        }
        if x.isNaN || y.isNaN {
            return Double.nan
        }
        if x == 0.0 && y == 0.0 {
            return x.sign == .minus ? y : x
        }
        return x > y ? x : y
    }
}

/// What a marker or a use is drawn for: the element whose fill and stroke are the
/// context-fill and the context-stroke of what is in it.
final class SVGContext {
    let state: SVGState
    var box: [PathOp]?          // Its bounding box, in its user space, or nil when it is not known
    var uses: PDFjetXMLNode?    // The element a use names, until its box is

    init(_ state: SVGState, uses: PDFjetXMLNode? = nil) {
        self.state = state
        self.uses = uses
    }
}   // End of SVGState.swift
