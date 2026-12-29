// svgpath.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"github.com/edragoev1/pdfjet/v9/src/blendmode"
	"github.com/edragoev1/pdfjet/v9/src/capstyle"
	"github.com/edragoev1/pdfjet/v9/src/joinstyle"
)

// svgPath holds a path or a shape of an SVG file, as PDF path operations in
// the space of the svg element, and what it is drawn with.
type svgPath struct {
	operations  []*svgPathOp // The PDF path operations
	fill        int32        // The fill color, or color.Transparent for none
	stroke      int32        // The stroke color, or color.Transparent for none
	strokeWidth float32      // The stroke width, in the space of the svg element
	evenOdd     bool         // Filled, or clipped to, with the even-odd rule
	lineCap     capstyle.CapStyle
	lineJoin    joinstyle.JoinStyle
	miterLimit  float32
	fillAlpha   float32
	strokeAlpha float32
	dashArray   []float32 // The dashes and the gaps, in the space of the svg element; nil is solid
	dashOffset  float32
	nonScaling  bool             // The stroke width is that of the image, whatever the viewBox
	pen         *[4]float64      // The pen of the stroke, or nil for a round one: see svgStrokePen
	outside     bool             // In a marker, and not in the bounding box of its element
	knocks      bool             // Faded with its stroke over its fill, as one
	maskLinear  bool             // The luminance of its mask is that of linear RGB
	strokeFirst bool             // paint-order: the stroke drawn before the fill
	clips       []*svgPath       // The clip paths it is drawn inside, all of them
	choices     []svgChoice      // The children of the switches it is in
	text        *svgText         // A text, drawn instead of the operations
	parts       []*svgPath       // Of a clip path that clips with texts: one for each, with its text
	glyphs      int              // Of such a clip path: what is written for its texts, as operations
	gradient    *svgGradientFill // The gradient the fill is, or nil for its color
	// The gradient the stroke is, or nil for its color
	strokeGradient *svgGradientFill
	// The pattern the fill and the stroke are, or nil
	pattern       *svgPatternFill
	strokePattern *svgPatternFill
	picture       *svgPicture // Of an image element, whose operations are its bounding box
	// Of an element with a mask or an opacity, which has no operations: what it
	// draws, its opacity, and what its mask draws, or nil, whose alpha fades it,
	// or else its luminosity
	group     []*svgPath
	opacity   float32
	mask      []*svgPath
	maskAlpha bool
	// Of a mask that is a clip path, the union of its shapes, for PDF/A-1
	flat *svgPath
	// How it is mixed with what is under it, or "" for painted over it
	blend    blendmode.BlendMode
	isolated bool              // A group in which something is blended, with what is in the group alone
	filter   *svgElementFilter // The filter of the element, or nil, and the clip paths are those of the element
}

// isChosen reports whether it is in the children chosen of the switches it is in.
func (path *svgPath) isChosen() bool {
	return svgAreChosen(path.choices)
}

// svgAreChosen reports whether each of the choices is the child chosen.
func svgAreChosen(choices []svgChoice) bool {
	for _, choice := range choices {
		if choice.of.chosen != choice.child {
			return false
		}
	}
	return true
}

// transformPaints moves the patterns and the picture of the path by the matrix.
func (path *svgPath) transformPaints(m [6]float64) {
	for _, pattern := range []*svgPatternFill{path.pattern, path.strokePattern} {
		if pattern != nil {
			pattern.matrix = svgMultiply(m, pattern.matrix)
		}
	}
	if path.filter != nil {
		path.filter.matrix = svgMultiply(m, path.filter.matrix)
	}
	if path.picture != nil {
		path.picture.matrix = svgMultiply(m, path.picture.matrix)
	}
}
