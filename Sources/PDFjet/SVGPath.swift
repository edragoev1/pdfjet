/**
 * SVGPath.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// A path or a shape of an SVG file, as PDF path operations in the space of
/// the svg element, and what it is drawn with.
class SVGPath {
    var operations = [PathOp]()             // The PDF path operations
    var fill: Int32 = Color.transparent     // The fill color, or Color.transparent for none
    var stroke: Int32 = Color.transparent   // The stroke color, or Color.transparent for none
    var strokeWidth: Float = 0.0            // The stroke width, in the space of the svg element
    var evenOdd = false                     // Filled, or clipped to, with the even-odd rule
    var lineCap = CapStyle.BUTT
    var lineJoin = JoinStyle.MITER
    var miterLimit: Float = 4.0
    var fillAlpha: Float = 1.0
    var strokeAlpha: Float = 1.0
    var dashArray: [Float]? = nil           // The dashes and the gaps, in the space of the svg element; nil is solid
    var dashOffset: Float = 0.0
    var nonScaling = false                  // The stroke width is that of the image, whatever the viewBox
    var pen: [Double]? = nil                // The pen of the stroke, or nil for a round one: see strokePen
    var outside = false                     // In a marker, and not in the bounding box of its element
    var knocks = false                      // Faded with its stroke over its fill, as one
    var maskLinear = false                  // The luminance of its mask is that of linear RGB
    var strokeFirst = false                 // paint-order: the stroke drawn before the fill
    var clips: [SVGPath]? = nil             // The clip paths it is drawn inside, all of them
    var choices: [Choice]? = nil            // The children of the switches it is in
    var text: SVGText? = nil                // A text, drawn instead of the operations
    var parts: [SVGPath]? = nil             // Of a clip path that clips with texts: one for each, with its text
    var glyphs = 0                          // Of such a clip path: what is written for its texts, as operations
    var gradient: SVGGradientFill? = nil    // The gradient the fill is, or nil for its color
    var strokeGradient: SVGGradientFill? = nil  // The gradient the stroke is, or nil for its color
    var pattern: SVGPatternFill? = nil      // The pattern the fill is, or nil
    var strokePattern: SVGPatternFill? = nil    // The pattern the stroke is, or nil
    var picture: SVGPicture? = nil          // Of an image element, whose operations are its bounding box
    // Of an element with a mask or an opacity, which has no operations: what it
    // draws, its opacity, and what its mask draws, or nil, whose alpha fades it,
    // or else its luminosity
    var group: [SVGPath]? = nil
    var opacity: Float = 1.0
    var mask: [SVGPath]? = nil
    var maskAlpha = false
    var flat: SVGPath? = nil                // Of a mask that is a clip path, the union of its shapes, for PDF/A-1
    var blend = BlendMode.NORMAL            // How it is mixed with what is under it
    var isolated = false                    // A group in which something is blended, with what is in the group alone
    var filter: SVGElementFilter? = nil     // The filter of the element, whose clip paths are those of the group

    // Returns a copy of the path, of the same operations, clip paths and paints.
    @inline(never)
    func copy() -> SVGPath {
        let copy = SVGPath()
        copy.operations = operations
        copy.fill = fill
        copy.stroke = stroke
        copy.strokeWidth = strokeWidth
        copy.evenOdd = evenOdd
        copy.lineCap = lineCap
        copy.lineJoin = lineJoin
        copy.miterLimit = miterLimit
        copy.fillAlpha = fillAlpha
        copy.strokeAlpha = strokeAlpha
        copy.dashArray = dashArray
        copy.dashOffset = dashOffset
        copy.nonScaling = nonScaling
        copy.pen = pen
        copy.outside = outside
        copy.knocks = knocks
        copy.maskLinear = maskLinear
        copy.strokeFirst = strokeFirst
        copy.clips = clips
        copy.choices = choices
        copy.text = text
        copy.parts = parts
        copy.glyphs = glyphs
        copy.gradient = gradient
        copy.strokeGradient = strokeGradient
        copy.pattern = pattern
        copy.strokePattern = strokePattern
        copy.picture = picture
        copy.group = group
        copy.opacity = opacity
        copy.mask = mask
        copy.maskAlpha = maskAlpha
        copy.flat = flat
        copy.blend = blend
        copy.isolated = isolated
        copy.filter = filter
        return copy
    }

    // Returns true when one operator can fill and stroke the path.
    func paintsAtOnce() -> Bool {
        return !strokeFirst && pen == nil && gradient == nil && strokeGradient == nil
                && pattern == nil && strokePattern == nil && !nonScaling
    }

    // Returns true for a group that has a filter in which something is blended.
    @inline(never)
    func filterBlends() -> Bool {
        return filter?.filter.blends ?? false
    }

    // Returns true for a group that is only drawn by its filter, in no group of its
    // own.
    @inline(never)
    func isFilterAlone() -> Bool {
        return filter != nil && mask == nil && opacity == 1.0 && blend == .NORMAL && !filterBlends()
    }

    // Returns the gradients of the fill and of the stroke, those it has.
    func gradients() -> [SVGGradientFill] {
        if gradient == nil && strokeGradient == nil {
            return []
        }
        return [gradient, strokeGradient].compactMap { $0 }
    }

    // Moves the patterns and the picture of the path by the matrix.
    func transformPaints(_ m: [Double]) {
        if let pattern = pattern {
            pattern.matrix = SVGState.multiply(m, pattern.matrix)
        }
        if let pattern = strokePattern {
            pattern.matrix = SVGState.multiply(m, pattern.matrix)
        }
        if let filter = filter {
            filter.matrix = SVGState.multiply(m, filter.matrix)
        }
        if let picture = picture {
            picture.matrix = SVGState.multiply(m, picture.matrix)
        }
    }

    // Returns true when it is in the children chosen of the switches it is in.
    func isChosen() -> Bool {
        return SVGPath.areChosen(choices)
    }

    // Returns true when each of the choices is the child chosen.
    static func areChosen(_ choices: [Choice]?) -> Bool {
        return choices?.allSatisfy { $0.isChosen() } ?? true
    }
}

// A path is itself the key of what is kept for it.
extension SVGPath: Hashable {
    static func == (a: SVGPath, b: SVGPath) -> Bool {
        return a === b
    }

    func hash(into hasher: inout Hasher) {
        hasher.combine(ObjectIdentifier(self))
    }
}

extension Page {
    // Returns true when the PDF of the page can hold the number: PDF/A-1 has a limit
    // of its own for those with a decimal point.
    final func canHold(_ value: Float) -> Bool {
        if pdf.isPDFA1() {
            return abs(value) <= 32767.0
        }
        return FastFloat.isWritable(value)
    }
}
