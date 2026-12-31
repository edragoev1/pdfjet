// svgstate.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

// Floating point: every float multiplication in this file is wrapped in
// float32(...) or float64(...) on purpose, so that Go's arm64 compiler does
// not fuse it with an addition and round otherwise than amd64 and the other
// ports. Keep the wrapping; see "Floating point on ARM" in README.md.
// check-no-fma.sh fails if one is removed.

import (
	"fmt"
	"math"
	"slices"
	"strconv"
	"strings"

	"github.com/edragoev1/pdfjet/v9/src/capstyle"
	"github.com/edragoev1/pdfjet/v9/src/color"
	"github.com/edragoev1/pdfjet/v9/src/internal/fastfloat"
	"github.com/edragoev1/pdfjet/v9/src/joinstyle"
	"github.com/edragoev1/pdfjet/v9/src/xmlparser"
)

// svgState is what an element of an SVG file draws with: the properties it
// inherits from its parent, changed by its own attributes, the rules of the
// style sheet for its classes and its style attribute, in that order, and the
// transform from its user space to that of the svg element.
type svgState struct {
	fill          int32 // color.Transparent is none
	stroke        int32
	fillCurrent   bool // currentColor: the color property, as it is where it is used
	strokeCurrent bool
	color         int32   // The color property
	fillAlpha     float32 // The alpha of the fill color, as #f008 or rgba() has one
	strokeAlpha   float32
	colorAlpha    float32
	strokeWidth   float32 // In the user space of the element
	evenOdd       bool    // fill-rule="evenodd"
	clipEvenOdd   bool    // clip-rule="evenodd"
	lineCap       capstyle.CapStyle
	lineJoin      joinstyle.JoinStyle
	miterLimit    float32
	fillOpacity   float32
	strokeOpacity float32
	opacity       float32 // The opacities of the element and its ancestors, multiplied
	ownOpacity    float32 // The opacity of the element itself, not inherited
	matrix        [6]float64
	viewport      [2]float64  // The width and the height of the viewport, in user units
	hidden        bool        // In <defs> and the like, or under display="none": not drawn
	undisplayed   bool        // display="none", of the element itself, not inherited
	nonScaling    bool        // vector-effect="non-scaling-stroke", not inherited
	context       *svgContext // Of what is in a marker or a use: the element it is drawn for, or nil
	fillContext   *svgContext // Whose bounding box the gradient or the pattern of the fill is in, or nil
	strokeContext *svgContext
	invisible     bool      // visibility: not painted, but its children may be
	dashArray     []float32 // stroke-dasharray, in the user space; nil is a solid line
	dashOffset    float32
	strokeFirst   bool    // paint-order: the stroke drawn before the fill
	markersAt     int     // How many of the fill and the stroke are drawn after the markers
	pixelated     bool    // image-rendering, of a picture whose pixels stay squares
	linear        bool    // color-interpolation="linearRGB", of a gradient or a mask
	fontSize      float32 // In the user space; medium, as a browser has it
	fontWeight    int     // normal 400, bold 700
	// The size and the weight of the parent, which em, %, bolder and lighter are
	// relative to, whatever the element gave before them.
	parentFontSize   float32
	parentFontWeight int
	italic           bool // A font-style of italic or oblique
	fontFamily       int  // The family of the bundled fonts its names stand for
	letterSpacing    float64
	wordSpacing      float64
	keepsSpaces      bool    // xml:space="preserve", or a white-space of pre
	shift            float64 // The baseline-shifts of a tspan and of those around it, upwards
	ownShift         float64
	decoration       int           // The text-decoration of the element itself, not inherited
	lines            []svgTextLine // The text-decorations of the element and those around it; never changed in place
	textAnchor       int           // 0 start, 1 middle, 2 end
	baseline         int           // dominant-baseline: svgBaselineMiddle and the like
	markerStart      string        // The ids of the markers, inherited; "" for none
	markerMid        string
	markerEnd        string
	clipPath         string     // The id of the clip path of the element itself, not inherited
	mask             string     // The id of its mask, not inherited
	filter           string     // Its filter, as written, not inherited; "" for none
	blend            string     // mix-blend-mode, of the element itself, not inherited
	isolation        string     // isolation, not inherited
	maskAlpha        bool       // mask-type="alpha", of a mask element, not inherited
	transform        [6]float64 // Of the element itself, not inherited
	origin           string     // transform-origin, as written, not inherited
	originInBox      bool       // Which is in the bounding box of the shape
	maskMode         string     // The first one, not inherited
	background       int32      // Of the svg element of the file
	backgroundAlpha  float32
	variables        *svgVariables // The variables of CSS it has or inherits, or nil
	// The overflow of the element, not inherited unless it says inherit; "" unless given
	overflow string
	clips    []*svgPath // The clip paths of the element and of its ancestors; never changed in place
	// The children of the switches it is in, and its tests of systemLanguage; never changed in place
	choices []svgChoice
	paints  map[string]int32 // The colors of the gradients, by id, shared by every state
	// The gradients, by id, shared by every state, and those the fill and the
	// stroke are, or nil
	gradients      map[string]*svgGradient
	fillGradient   *svgGradient
	strokeGradient *svgGradient
	// The same of the patterns; the paint is the color after the url, if any
	patterns      map[string]*svgPattern
	fillPattern   *svgPattern
	strokePattern *svgPattern
}

// svgMiterLimit is the stroke-miterlimit of SVG unless given; that of a PDF
// is 10.
const svgMiterLimit = 4.0

// newSVGState returns the state of the svg element before its attributes: an
// SVG fills black, strokes nothing, and a stroke is one unit wide.
func newSVGState() svgState {
	return svgState{
		fill:          color.Black,
		stroke:        color.Transparent,
		color:         color.Black,
		fillAlpha:     1.0,
		strokeAlpha:   1.0,
		colorAlpha:    1.0,
		strokeWidth:   1.0,
		lineCap:       capstyle.Butt,
		lineJoin:      joinstyle.Miter,
		miterLimit:    svgMiterLimit,
		fillOpacity:   1.0,
		strokeOpacity: 1.0,
		opacity:       1.0,
		ownOpacity:    1.0,
		matrix:        svgIdentity,
		transform:     svgIdentity,
		fontSize:      16.0,
		fontWeight:    400,
		fontFamily:    bundledSans,
	}
}

// svgMaxProperty is how long the value of a property may be, in bytes. A longer
// one is left out, as it is read again for each element that has it: a rule with
// a fill of 1 MB and 20,000 elements took 43 s.
const svgMaxProperty = 4096

// svgDeclaration is a declaration of a style attribute or of a rule.
type svgDeclaration struct {
	name, value string
	important   bool
}

// parseSVGDeclarations returns the declarations of a style attribute or of a
// rule, name: value; each, but for those too long. The names of properties are
// in any case, and those of variables, which start with --, as they are written.
func parseSVGDeclarations(text string) []svgDeclaration {
	declarations := make([]svgDeclaration, 0)
	for _, declaration := range strings.Split(withoutSVGComments(text), ";") {
		colon := strings.Index(declaration, ":")
		if colon < 0 {
			continue
		}
		name := strings.TrimSpace(declaration[:colon])
		if !strings.HasPrefix(name, "--") {
			name = strings.ToLower(name)
		}
		value := strings.TrimSpace(declaration[colon+1:])
		important := false
		if mark := strings.LastIndexByte(value, '!'); mark >= 0 &&
			strings.EqualFold(strings.TrimSpace(value[mark+1:]), "important") {
			value = strings.TrimSpace(value[:mark])
			important = true
		}
		if name != "" && value != "" && len(value) <= svgMaxProperty {
			declarations = append(declarations, svgDeclaration{name, value, important})
		}
	}
	return declarations
}

// withoutSVGComments returns the text of CSS without its comments, a space for
// each. One that is not closed runs to the end of the text.
func withoutSVGComments(text string) string {
	if !strings.Contains(text, "/*") {
		return text
	}
	var uncommented strings.Builder
	for {
		start := strings.Index(text, "/*")
		if start < 0 {
			uncommented.WriteString(text)
			break
		}
		uncommented.WriteString(text[:start])
		end := strings.Index(text[start+2:], "*/")
		if end < 0 {
			break
		}
		uncommented.WriteString(" ")
		text = text[start+2+end+2:]
	}
	return uncommented.String()
}

// setProperty sets a property of the state, of a presentation attribute, a
// rule or a style attribute. Properties that PDFjet does not draw, and values
// it cannot read, are left as they are inherited.
func (state *svgState) setProperty(colorMap map[string]int32, name, value string) {
	value = strings.TrimSpace(value)
	if len(value) > svgMaxProperty {
		return
	}
	if name == "overflow" { // Read by elementState, inherit too
		state.overflow = strings.ToLower(value)
		return
	}
	// Read by elementState, inherit too, and a value that is none is left out
	if name == "mix-blend-mode" {
		value = strings.ToLower(value)
		if _, ok := svgBlendModes[value]; ok || value == "inherit" {
			state.blend = value
		}
		return
	}
	if name == "isolation" {
		state.isolation = strings.ToLower(value)
		return
	}
	if value == "inherit" {
		// The parent's value, not one the element gave before: <text
		// font-size="40" style="font-size:inherit"> in a group of 16 drew
		// at 40. The other properties keep what they are.
		if name == "font-size" {
			state.fontSize = state.parentFontSize
		} else if name == "font-weight" {
			state.fontWeight = state.parentFontWeight
		}
		return
	}
	switch name {
	case "fill", "stroke":
		if value == "context-fill" || value == "context-stroke" {
			state.takePaint(name == "stroke", value == "context-stroke")
			return
		}
		paint, alpha, current, ok := parseSVGPaint(colorMap, state.paints, value)
		if !ok {
			return
		}
		var gradient *svgGradient
		var pattern *svgPattern
		if svgIsURL(value) {
			gradient = state.gradients[svgURLId(value)]
			pattern = state.patterns[svgURLId(value)]
		}
		if name == "fill" {
			state.fillContext = nil
			state.fill = paint
			state.fillAlpha = alpha
			state.fillCurrent = current
			state.fillGradient = gradient
			state.fillPattern = pattern
		} else {
			state.strokeContext = nil
			state.stroke = paint
			state.strokeAlpha = alpha
			state.strokeCurrent = current
			state.strokeGradient = gradient
			state.strokePattern = pattern
		}
	case "color":
		if c, alpha, ok := parseSVGColor(colorMap, value); ok {
			state.color = c
			state.colorAlpha = alpha
		}
	case "stroke-width":
		if width, ok := state.length(value, state.diagonal()); ok && width >= 0.0 {
			state.strokeWidth = float32(width)
		}
	case "fill-rule":
		if value == "evenodd" {
			state.evenOdd = true
		} else if value == "nonzero" {
			state.evenOdd = false
		}
	case "clip-rule":
		if value == "evenodd" {
			state.clipEvenOdd = true
		} else if value == "nonzero" {
			state.clipEvenOdd = false
		}
	case "stroke-linecap":
		switch value {
		case "butt":
			state.lineCap = capstyle.Butt
		case "round":
			state.lineCap = capstyle.Round
		case "square":
			state.lineCap = capstyle.ProjectingSquare
		}
	case "stroke-linejoin":
		switch value {
		case "miter", "miter-clip", "arcs":
			state.lineJoin = joinstyle.Miter
		case "round":
			state.lineJoin = joinstyle.Round
		case "bevel":
			state.lineJoin = joinstyle.Bevel
		}
	case "stroke-miterlimit":
		// Below 1 is an error in SVG, and a PDF has to be able to hold it
		if limit, err := parseSVGFloat(value, 32); err == nil && limit >= 1.0 && fastfloat.IsWritable(float32(limit)) {
			state.miterLimit = float32(limit)
		}
	case "opacity", "fill-opacity", "stroke-opacity":
		alpha, ok := parseSVGOpacity(value)
		if !ok {
			return
		}
		if name == "opacity" {
			state.ownOpacity = alpha
		} else if name == "fill-opacity" {
			state.fillOpacity = alpha
		} else {
			state.strokeOpacity = alpha
		}
	case "display":
		state.undisplayed = value == "none"
	case "visibility":
		if value == "hidden" || value == "collapse" {
			state.invisible = true
		} else if value == "visible" {
			state.invisible = false
		}
	case "stroke-dasharray":
		state.dashArray = state.parseDashArray(value)
	case "stroke-dashoffset":
		if offset, ok := state.length(value, state.diagonal()); ok {
			state.dashOffset = float32(offset)
		}
	case "paint-order":
		order := strings.Fields(value)
		for i, name := range order {
			if name != "fill" && name != "stroke" && name != "markers" && (name != "normal" || len(order) > 1) ||
				slices.Contains(order[:i], name) {
				return // An error
			}
		}
		// Those that are not named come after the others, in the usual order
		for _, name := range []string{"fill", "stroke", "markers"} {
			if !slices.Contains(order, name) {
				order = append(order, name)
			}
		}
		order = slices.DeleteFunc(order, func(name string) bool { return name == "normal" })
		state.strokeFirst = slices.Index(order, "stroke") < slices.Index(order, "fill")
		state.markersAt = 2 - slices.Index(order, "markers")
	case "image-rendering":
		state.pixelated = value == "pixelated" || value == "crisp-edges" || value == "optimizeSpeed"
	case "color-interpolation":
		state.linear = value == "linearRGB"
	case "background", "background-color":
		if c, alpha, ok := parseSVGColor(colorMap, value); ok {
			state.background, state.backgroundAlpha = c, alpha
		}
	case "mask-mode":
		modes := strings.Split(value, ",")
		for i, mode := range modes {
			modes[i] = strings.TrimSpace(mode)
			if mode = modes[i]; mode != "alpha" && mode != "luminance" && mode != "match-source" {
				return
			}
		}
		state.maskMode = modes[0]
	case "font-size":
		if size, ok := parseSVGFontSize(value, state.parentFontSize); ok {
			state.fontSize = size
		}
	case "font-weight":
		if weight, ok := parseSVGFontWeight(value, state.parentFontWeight); ok {
			state.fontWeight = weight
		}
	case "font-style":
		if value == "italic" || strings.HasPrefix(value, "oblique") {
			state.italic = true
		} else if value == "normal" {
			state.italic = false
		}
	case "font-family":
		state.fontFamily = bundledFamilyOf(value)
	case "font":
		state.setFont(value)
	case "text-anchor":
		switch value {
		case "start":
			state.textAnchor = 0
		case "middle":
			state.textAnchor = 1
		case "end":
			state.textAnchor = 2
		}
	case "letter-spacing", "word-spacing":
		spacing, ok := state.length(value, float64(state.fontSize))
		if value == "normal" {
			spacing, ok = 0.0, true
		}
		if !ok {
			return
		}
		if name == "letter-spacing" {
			state.letterSpacing = spacing
		} else {
			state.wordSpacing = spacing
		}
	case "xml:space":
		state.keepsSpaces = value == "preserve"
	case "white-space":
		switch value {
		case "pre", "pre-wrap", "break-spaces", "preserve":
			state.keepsSpaces = true
		case "normal", "nowrap", "pre-line", "collapse":
			state.keepsSpaces = false
		}
	case "baseline-shift":
		switch value {
		case "baseline":
			state.ownShift = 0.0
		case "sub":
			state.ownShift = float64(-0.2 * float64(state.parentFontSize))
		case "super":
			state.ownShift = float64(0.33 * float64(state.parentFontSize))
		default:
			if shift, ok := state.length(value, float64(state.fontSize)); ok {
				state.ownShift = shift
			}
		}
	case "text-decoration", "text-decoration-line":
		state.decoration = 0
		for _, field := range strings.Fields(value) {
			switch field {
			case "underline":
				state.decoration |= svgUnderline
			case "overline":
				state.decoration |= svgOverline
			case "line-through":
				state.decoration |= svgLineThrough
			}
		}
	case "dominant-baseline", "alignment-baseline":
		switch value {
		case "middle":
			state.baseline = svgBaselineMiddle
		case "central":
			state.baseline = svgBaselineCentral
		case "hanging":
			state.baseline = svgBaselineHanging
		case "auto", "alphabetic", "baseline":
			state.baseline = svgBaselineAlphabetic
		case "ideographic", "text-after-edge", "after-edge", "text-bottom":
			state.baseline = svgBaselineBottom
		case "text-before-edge", "before-edge", "text-top":
			state.baseline = svgBaselineTop
		case "mathematical":
			state.baseline = svgBaselineMathematical
		}
	case "marker-start":
		state.markerStart = svgURLId(value)
	case "marker-mid":
		state.markerMid = svgURLId(value)
	case "marker-end":
		state.markerEnd = svgURLId(value)
	case "marker":
		state.markerStart = svgURLId(value)
		state.markerMid = state.markerStart
		state.markerEnd = state.markerStart
	case "clip-path":
		state.clipPath = svgURLId(value)
	case "mask":
		state.mask = svgURLId(value)
	case "filter":
		state.filter = value
		if value == "none" {
			state.filter = ""
		}
	case "transform":
		// One it cannot read is none
		if matrix, ok := parseSVGTransform(value, &state.viewport); ok {
			state.transform = matrix
		} else if value == "none" {
			state.transform = svgIdentity
		}
	case "vector-effect":
		state.nonScaling = value == "non-scaling-stroke"
	case "transform-origin":
		state.origin = value
	case "transform-box":
		state.originInBox = value == "fill-box"
	case "mask-type":
		state.maskAlpha = value == "alpha"
	}
}

// svgContext is what a marker or a use is drawn for: the element whose fill and
// stroke are the context-fill and the context-stroke of what is in it.
type svgContext struct {
	state *svgState
	box   []*svgPathOp       // Its bounding box, in its user space, or nil when it is not known
	uses  *xmlparser.XMLNode // The element a use names, until its box is
}

// takePaint makes the fill or the stroke that of the path that has the marker the
// element is in, or none.
func (state *svgState) takePaint(stroke, fromStroke bool) {
	paint, alpha := int32(color.Transparent), float32(1.0)
	var gradient *svgGradient
	var pattern *svgPattern
	from := (*svgState)(nil)
	box := state.context // The gradient or the pattern is in the bounding box of the same element
	if state.context != nil {
		from = state.context.state
		if fromStroke && from.strokeContext != nil {
			box = from.strokeContext
		} else if !fromStroke && from.fillContext != nil {
			box = from.fillContext
		}
	}
	if from != nil && fromStroke {
		paint, alpha, gradient, pattern = from.stroke, from.strokeAlpha, from.strokeGradient, from.strokePattern
		if from.strokeCurrent {
			paint, alpha, gradient, pattern = from.color, from.colorAlpha, nil, nil
		}
	} else if from != nil {
		paint, alpha, gradient, pattern = from.fill, from.fillAlpha, from.fillGradient, from.fillPattern
		if from.fillCurrent {
			paint, alpha, gradient, pattern = from.color, from.colorAlpha, nil, nil
		}
	}
	if stroke {
		state.stroke, state.strokeAlpha, state.strokeGradient, state.strokePattern = paint, alpha, gradient, pattern
		state.strokeCurrent = false
		state.strokeContext = box
	} else {
		state.fill, state.fillAlpha, state.fillGradient, state.fillPattern = paint, alpha, gradient, pattern
		state.fillCurrent = false
		state.fillContext = box
	}
}

// copyProperty makes the property what it is in the other state, and returns
// false for one that is not inherited, or not one of a state.
func (state *svgState) copyProperty(from *svgState, name string) bool {
	switch name {
	case "fill":
		state.fill, state.fillAlpha, state.fillCurrent = from.fill, from.fillAlpha, from.fillCurrent
		state.fillGradient, state.fillPattern = from.fillGradient, from.fillPattern
		state.fillContext = from.fillContext
	case "stroke":
		state.stroke, state.strokeAlpha, state.strokeCurrent = from.stroke, from.strokeAlpha, from.strokeCurrent
		state.strokeGradient, state.strokePattern = from.strokeGradient, from.strokePattern
		state.strokeContext = from.strokeContext
	case "color":
		state.color, state.colorAlpha = from.color, from.colorAlpha
	case "stroke-width":
		state.strokeWidth = from.strokeWidth
	case "fill-rule":
		state.evenOdd = from.evenOdd
	case "clip-rule":
		state.clipEvenOdd = from.clipEvenOdd
	case "stroke-linecap":
		state.lineCap = from.lineCap
	case "stroke-linejoin":
		state.lineJoin = from.lineJoin
	case "baseline-shift":
		state.ownShift = from.ownShift
	case "image-rendering":
		state.pixelated = from.pixelated
	case "color-interpolation":
		state.linear = from.linear
	case "paint-order":
		state.strokeFirst, state.markersAt = from.strokeFirst, from.markersAt
	case "stroke-miterlimit":
		state.miterLimit = from.miterLimit
	case "fill-opacity":
		state.fillOpacity = from.fillOpacity
	case "stroke-opacity":
		state.strokeOpacity = from.strokeOpacity
	case "visibility":
		state.invisible = from.invisible
	case "stroke-dasharray":
		state.dashArray = from.dashArray
	case "stroke-dashoffset":
		state.dashOffset = from.dashOffset
	case "font-size":
		state.fontSize = from.fontSize
	case "font-weight":
		state.fontWeight = from.fontWeight
	case "font-style":
		state.italic = from.italic
	case "font-family":
		state.fontFamily = from.fontFamily
	case "text-anchor":
		state.textAnchor = from.textAnchor
	case "letter-spacing":
		state.letterSpacing = from.letterSpacing
	case "word-spacing":
		state.wordSpacing = from.wordSpacing
	case "marker-start":
		state.markerStart = from.markerStart
	case "marker-mid":
		state.markerMid = from.markerMid
	case "marker-end":
		state.markerEnd = from.markerEnd
	case "opacity":
		state.ownOpacity = from.ownOpacity
	default:
		return false
	}
	return true
}

// fitDashes makes the dashes those of a path whose length is the pathLength it is
// given.
func (state *svgState) fitDashes(operations []*svgPathOp, pathLength string) {
	given, err := parseSVGLength(pathLength)
	if err == nil && given == 0.0 {
		state.dashArray = nil // The dashes are without end
		return
	}
	curve := newSVGCurve(operations)
	if err != nil || !(given > 0.0) || curve == nil {
		return
	}
	scale := float32(curve.length / float64(given))
	dashes := make([]float32, len(state.dashArray))
	for i, length := range state.dashArray {
		dashes[i] = float32(length * scale)
	}
	state.dashArray = dashes
	state.dashOffset = float32(state.dashOffset * scale)
}

// clipsOverflow reports whether what the element draws outside its viewport
// is cut off: hidden and scroll are, as a page has no scrolling.
func (state *svgState) clipsOverflow() bool {
	return state.overflow != "visible" && state.overflow != "auto"
}

// drawnFillAlpha returns the alpha the fill is drawn with: its opacities and
// the alpha of its color.
func (state *svgState) drawnFillAlpha() float32 {
	alpha := state.fillAlpha
	if state.fillCurrent {
		alpha = state.colorAlpha
	}
	return float32(float32(state.fillOpacity*state.opacity) * alpha)
}

// drawnStrokeAlpha returns the alpha the stroke is drawn with.
func (state *svgState) drawnStrokeAlpha() float32 {
	alpha := state.strokeAlpha
	if state.strokeCurrent {
		alpha = state.colorAlpha
	}
	return float32(float32(state.strokeOpacity*state.opacity) * alpha)
}

// svgIsURL reports whether the value starts as url(#id) does.
func svgIsURL(value string) bool {
	return len(value) > 4 && strings.ToLower(value[:4]) == "url("
}

// svgURLId returns the id of a reference, url(#id), with or without quotes,
// and "" for none or for a value of another kind.
func svgURLId(value string) string {
	value = strings.TrimSpace(value)
	if !svgIsURL(value) {
		return ""
	}
	end := strings.Index(value, ")")
	if end < 0 {
		return ""
	}
	id := strings.TrimSpace(value[4:end])
	if len(id) >= 2 && (id[0] == '"' || id[0] == '\'') && id[len(id)-1] == id[0] {
		id = strings.TrimSpace(id[1 : len(id)-1])
	}
	if len(id) < 2 || id[0] != '#' {
		return ""
	}
	return id[1:]
}

// parseDashArray reads a stroke-dasharray: the lengths of the dashes and
// the gaps, as many again when they are an odd number. It returns nil, a
// solid line, for none, for a length below zero or one it cannot read, and
// for lengths that are all zero.
func (state *svgState) parseDashArray(value string) []float32 {
	if value == "none" {
		return nil
	}
	lengths := make([]float32, 0)
	for _, field := range strings.Fields(strings.ReplaceAll(value, ",", " ")) {
		length, ok := state.length(field, state.diagonal())
		if !ok || length < 0.0 {
			return nil
		}
		lengths = append(lengths, float32(length))
	}
	sum := float32(0.0)
	for _, length := range lengths {
		sum += length
	}
	if len(lengths) == 0 || sum == 0.0 {
		return nil
	}
	count := len(lengths)
	dashes := make([]float32, count)
	if count%2 != 0 {
		dashes = make([]float32, 2*count)
	}
	for i := range dashes {
		dashes[i] = lengths[i%count]
	}
	return dashes
}

// svgFontSizes are the font sizes of the keywords, as a browser has them.
var svgFontSizes = map[string]float32{
	"xx-small": 9.0, "x-small": 10.0, "small": 13.0, "medium": 16.0,
	"large": 18.0, "x-large": 24.0, "xx-large": 32.0, "xxx-large": 48.0,
}

// parseSVGFontSize reads a font-size: a length, a number of em or a
// percentage of the font size of the parent, or a keyword. ok is false for a
// size it cannot read or one below zero.
func parseSVGFontSize(value string, parentSize float32) (float32, bool) {
	if size, ok := svgFontSizes[value]; ok {
		return size, true
	}
	switch value {
	case "larger":
		return float32(parentSize * 1.2), true
	case "smaller":
		return parentSize / 1.2, true
	}
	var size float32
	if strings.HasSuffix(value, "rem") {
		factor, ok := parseSVGFactor(value[:len(value)-3])
		if !ok {
			return 0.0, false
		}
		size = float32(factor * 16.0)
	} else if strings.HasSuffix(value, "ex") {
		factor, ok := parseSVGFactor(value[:len(value)-2])
		if !ok {
			return 0.0, false
		}
		size = float32(factor*parentSize) / 2.0
	} else if strings.HasSuffix(value, "em") {
		factor, ok := parseSVGFactor(value[:len(value)-2])
		if !ok {
			return 0.0, false
		}
		size = float32(factor * parentSize)
	} else if strings.HasSuffix(value, "%") {
		factor, ok := parseSVGFactor(value[:len(value)-1])
		if !ok {
			return 0.0, false
		}
		size = float32(factor*parentSize) / 100.0
	} else {
		length, err := parseSVGLength(value)
		if err != nil {
			return 0.0, false
		}
		size = length
	}
	if size < 0.0 || math.IsNaN(float64(size)) || math.IsInf(float64(size), 0) {
		return 0.0, false
	}
	return size, true
}

// parseSVGFactor reads a number; ok is false for one it cannot read.
func parseSVGFactor(text string) (float32, bool) {
	number, err := parseSVGFloat(strings.TrimSpace(text), 32)
	if err != nil {
		return 0.0, false
	}
	return float32(number), true
}

// parseSVGFontWeight reads a font-weight, from 1 to 1000: normal is 400 and
// bold 700, and bolder and lighter are those of CSS, from the weight of the
// parent. ok is false for a weight it cannot read.
func parseSVGFontWeight(value string, parentWeight int) (int, bool) {
	switch value {
	case "normal":
		return 400, true
	case "bold":
		return 700, true
	case "bolder":
		if parentWeight < 350 {
			return 400, true
		} else if parentWeight < 550 {
			return 700, true
		}
		return 900, true
	case "lighter":
		if parentWeight < 550 {
			return 100, true
		} else if parentWeight < 750 {
			return 400, true
		}
		return 700, true
	}
	weight, ok := parseSVGFactor(value)
	if !ok || !(weight >= 1.0 && weight <= 1000.0) {
		return 0, false
	}
	return int(math.Floor(float64(weight) + 0.5)), true // As Java's Math.round
}

// setFont sets the size, the weight, the style and the family of the font
// shorthand, such as "bold 10px sans-serif": the words before the size, then
// the size, which may have a line height after a slash, then the family. A
// shorthand without a weight is normal.
func (state *svgState) setFont(value string) {
	weight := 400
	italic := false
	fields := strings.Fields(value)
	for i, field := range fields {
		size := field
		slash := strings.Index(field, "/")
		if slash >= 0 {
			size = field[:slash]
		}
		// A size has a unit or is a keyword; a number alone is a weight.
		if size != "" && (size[len(size)-1] < '0' || size[len(size)-1] > '9') {
			if fontSize, ok := parseSVGFontSize(size, state.parentFontSize); ok {
				state.fontSize = fontSize
				state.fontWeight = weight
				state.italic = italic
				// The family after the size, and a line height after a
				// slash written apart from it
				from := i + 1
				if slash < 0 && from < len(fields) && strings.HasPrefix(fields[from], "/") {
					if fields[from] == "/" {
						from += 2
					} else {
						from++
					}
				}
				family := ""
				if from < len(fields) {
					family = strings.Join(fields[from:], " ")
				}
				state.fontFamily = bundledFamilyOf(family)
				return
			}
		}
		if field == "italic" || field == "oblique" {
			italic = true
			continue
		}
		if w, ok := parseSVGFontWeight(field, state.parentFontWeight); ok {
			weight = w
		}
	}
}

// parseSVGPaint reads the value of a fill or a stroke: none, currentColor, a
// color, or a url of a gradient, whose color in the paints is the mean of its
// stops. A url of anything else, a pattern, which
// setProperty finds, or an element that is not there, is the color after it, which SVG draws when it
// cannot draw the url, or none, as a browser draws it. ok is false for a
// value that leaves the paint as it is inherited. none and currentColor are
// keywords of CSS, in any case.
func parseSVGPaint(colorMap, paints map[string]int32, value string) (paint int32, alpha float32, current, ok bool) {
	if svgIsURL(value) {
		end := strings.Index(value, ")")
		if end < 0 {
			return 0, 1.0, false, false
		}
		if id := svgURLId(value[:end+1]); id != "" {
			if gradient, found := paints[id]; found {
				return gradient, 1.0, false, true
			}
		}
		value = strings.TrimSpace(value[end+1:])
		if value == "" {
			value = "none"
		}
	}
	switch strings.ToLower(value) {
	case "none":
		return color.Transparent, 1.0, false, true
	case "currentcolor":
		return 0, 1.0, true, true
	}
	paint, alpha, ok = parseSVGColor(colorMap, value)
	return paint, alpha, false, ok
}

// parseSVGColor reads a color and its alpha: #rgb, #rgba, #rrggbb, #rrggbbaa,
// rgb() of three numbers or percentages, hsl(), with an alpha after them in
// either, or a name. ok is false for a color it does not know.
func parseSVGColor(colorMap map[string]int32, value string) (int32, float32, bool) {
	if strings.HasPrefix(value, "#") {
		hex := value[1:]
		if len(hex) == 3 || len(hex) == 4 {
			doubled := make([]byte, 0, 8)
			for i := 0; i < len(hex); i++ {
				doubled = append(doubled, hex[i], hex[i])
			}
			hex = string(doubled)
		}
		if len(hex) != 6 && len(hex) != 8 {
			return 0, 1.0, false
		}
		c, err := strconv.ParseInt(hex[:6], 16, 32)
		if err != nil {
			return 0, 1.0, false
		}
		alpha := float32(1.0)
		if len(hex) == 8 {
			a, err := strconv.ParseInt(hex[6:], 16, 32)
			if err != nil {
				return 0, 1.0, false
			}
			alpha = float32(max(a, 0)) / 255.0
		}
		return int32(c), alpha, true
	}
	lower := strings.ToLower(value)
	hsl := strings.HasPrefix(lower, "hsl(") || strings.HasPrefix(lower, "hsla(")
	if hsl || strings.HasPrefix(lower, "rgb(") || strings.HasPrefix(lower, "rgba(") {
		open := strings.Index(lower, "(")
		end := strings.Index(lower, ")")
		if end < open {
			return 0, 1.0, false
		}
		parts := strings.FieldsFunc(lower[open+1:end], func(ch rune) bool {
			return ch == ',' || ch == '/' || isSVGSpace(ch)
		})
		if len(parts) < 3 {
			return 0, 1.0, false
		}
		alpha := float32(1.0)
		if len(parts) > 3 {
			if opacity, ok := parseSVGOpacity(parts[3]); ok {
				alpha = opacity
			}
		}
		if hsl {
			rgb, ok := parseSVGHSL(parts)
			return rgb, alpha, ok
		}
		var rgb int32
		percents := 0 // 1 for a number and 2 for a percentage
		for _, part := range parts[:3] {
			scale := 1.0
			if strings.HasSuffix(part, "%") {
				part = part[:len(part)-1]
				scale = 2.55
			}
			percents += int(scale)
			number, err := parseSVGFloat(part, 64)
			if err != nil || math.IsNaN(number) || math.IsInf(number, 0) {
				return 0, 1.0, false
			}
			channel := math.Round(float64(number * scale))
			rgb = rgb<<8 | int32(math.Max(0.0, math.Min(255.0, channel)))
		}
		if percents != 3 && percents != 6 {
			return 0, 1.0, false // Numbers and percentages
		}
		return rgb, alpha, true
	}
	if c, ok := colorMap[lower]; ok {
		return c, 1.0, true
	}
	return 0, 1.0, false
}

// parseSVGHSL returns the color of the hue, the saturation and the lightness
// of hsl(), by the formula of CSS Color 4; ok is false for one it cannot read.
func parseSVGHSL(parts []string) (int32, bool) {
	hue, ok := parseSVGHue(parts[0])
	saturation, ok2 := parseSVGPercentage(parts[1])
	lightness, ok3 := parseSVGPercentage(parts[2])
	if !ok || !ok2 || !ok3 {
		return 0, false
	}
	a := float64(saturation * math.Min(lightness, 1.0-lightness))
	var rgb int32
	for _, n := range [3]float64{0.0, 8.0, 4.0} {
		k := math.Mod(n+hue/30.0, 12.0)
		channel := lightness - float64(a*math.Max(-1.0, math.Min(math.Min(k-3.0, 9.0-k), 1.0)))
		rgb = rgb<<8 | int32(math.Max(0.0, math.Min(255.0, math.Round(float64(channel*255.0)))))
	}
	return rgb, true
}

// parseSVGHue reads a hue, in degrees unless it has a unit, and returns it
// from 0 to 360.
func parseSVGHue(text string) (float64, bool) {
	angle, ok := parseSVGAngle(text)
	if !ok {
		return 0.0, false
	}
	hue := math.Mod(angle, 360.0)
	if hue < 0.0 {
		hue += 360.0
	}
	return hue, true
}

// parseSVGAngle reads an angle, in degrees unless it has a unit, and returns it
// in degrees.
func parseSVGAngle(text string) (float64, bool) {
	scale := 1.0
	for _, unit := range []struct {
		suffix string
		scale  float64
	}{{"deg", 1.0}, {"grad", 0.9}, {"rad", 57.29577951308232}, {"turn", 360.0}} {
		if strings.HasSuffix(text, unit.suffix) {
			text = strings.TrimSuffix(text, unit.suffix)
			scale = unit.scale
			break
		}
	}
	number, err := parseSVGFloat(text, 64)
	angle := float64(number * scale)
	if err != nil || math.IsNaN(angle) || math.IsInf(angle, 0) {
		return 0.0, false // Or too large for its unit
	}
	return angle, true
}

// parseSVGPercentage reads a saturation or a lightness, with or without its
// percent sign, and returns it between 0 and 1.
func parseSVGPercentage(text string) (float64, bool) {
	number, err := parseSVGFloat(strings.TrimSuffix(text, "%"), 64)
	if err != nil || math.IsNaN(number) || math.IsInf(number, 0) {
		return 0.0, false
	}
	return math.Max(0.0, math.Min(1.0, number/100.0)), true
}

// parseSVGOpacity reads an opacity, a number or a percentage, and returns it
// between 0 and 1.
func parseSVGOpacity(value string) (float32, bool) {
	scale := 1.0
	if strings.HasSuffix(value, "%") {
		value = value[:len(value)-1]
		scale = 0.01
	}
	number, err := parseSVGFloat(strings.TrimSpace(value), 64)
	if err != nil || math.IsNaN(number) {
		return 0.0, false
	}
	return float32(math.Max(0.0, math.Min(1.0, float64(number*scale)))), true
}

// parseSVGLength reads a length in user units, with or without a unit, of which
// an inch has 96; an empty value is 0, as an omitted attribute.
func parseSVGLength(value string) (float32, error) {
	value, scale := svgUnitOf(value, svgUserUnits)
	number, err := parseFloatLenient(value)
	if err == nil && (math.IsInf(float64(number), 0) || math.IsNaN(float64(number))) {
		return 0.0, fmt.Errorf("%q is not a number", value)
	}
	return float32(number * scale), err
}

// length reads a length of the element, in user units: a percentage is of the
// whole, and an em, an ex and a rem are of the font size. ok is false for one it
// cannot read, or that is not finite as a float32.
func (state *svgState) length(value string, whole float64) (float64, bool) {
	return svgLength(value, whole, state.fontSize)
}

// svgLength is length for a font size.
func svgLength(value string, whole float64, fontSize float32) (float64, bool) {
	value = strings.TrimSpace(value)
	unit := 0.0
	size := 0
	switch {
	case strings.HasSuffix(value, "%"):
		unit, size = whole/100.0, 1
	case strings.HasSuffix(value, "rem"):
		unit, size = 16.0, 3
	case strings.HasSuffix(value, "em"):
		unit, size = float64(fontSize), 2
	case strings.HasSuffix(value, "ex"):
		unit, size = float64(fontSize)/2.0, 2
	default:
		length, err := parseSVGLength(value)
		return float64(length), err == nil && value != "" && !math.IsInf(float64(length), 0)
	}
	number, err := parseSVGFloat(strings.TrimSpace(value[:len(value)-size]), 64)
	length := float64(number * unit)
	if err != nil || math.IsNaN(length) || math.Abs(length) > math.MaxFloat32 {
		return 0.0, false
	}
	return length, true
}

// diagonal returns what a percentage that is neither of a width nor of a height
// is of: the diagonal of the viewport over the square root of 2.
func (state *svgState) diagonal() float64 {
	w, h := state.viewport[0], state.viewport[1]
	return math.Sqrt(float64(w*w)+float64(h*h)) / math.Sqrt2
}

// parseSVGCoordinate reads a coordinate or a size of a shape, and returns 0
// for one it cannot read, a percentage among them.
func parseSVGCoordinate(value string) float64 {
	length, err := parseSVGLength(value)
	if err != nil || strings.HasSuffix(strings.TrimSpace(value), "%") {
		return 0.0
	}
	return float64(length)
}

// parseSVGNumbers reads a list of numbers, as the points of a polygon or the
// arguments of a transform are written: separated by white space or a comma,
// or by nothing where a sign or a second point starts the next one.
func parseSVGNumbers(text string) ([]float64, error) {
	numbers := make([]float64, 0)
	var buf strings.Builder
	flush := func() error {
		if buf.Len() == 0 {
			return nil
		}
		number, err := parseSVGFloat(buf.String(), 64)
		if err == nil && (math.IsInf(number, 0) || math.IsNaN(number)) {
			err = fmt.Errorf("%q is not a number", buf.String())
		}
		buf.Reset()
		if err != nil {
			return err
		}
		numbers = append(numbers, number)
		return nil
	}
	for _, ch := range text {
		if isSVGSpace(ch) || ch == ',' {
			if err := flush(); err != nil {
				return nil, err
			}
		} else if (ch == '-' || ch == '+') && !afterExponent(buf.String()) ||
			ch == '.' && strings.Contains(buf.String(), ".") {
			if err := flush(); err != nil {
				return nil, err
			}
			buf.WriteRune(ch)
		} else {
			buf.WriteRune(ch)
		}
	}
	if err := flush(); err != nil {
		return nil, err
	}
	return numbers, nil
}

// The matrices of transforms are [a b c d e f], which take x, y to
// a*x + c*y + e, b*x + d*y + f, as SVG writes them.
var svgIdentity = [6]float64{1, 0, 0, 1, 0, 0}

// svgMultiply returns the transform that is n, then m.
func svgMultiply(m, n [6]float64) [6]float64 {
	return [6]float64{
		float64(m[0]*n[0]) + float64(m[2]*n[1]),
		float64(m[1]*n[0]) + float64(m[3]*n[1]),
		float64(m[0]*n[2]) + float64(m[2]*n[3]),
		float64(m[1]*n[2]) + float64(m[3]*n[3]),
		float64(m[0]*n[4]) + float64(m[2]*n[5]) + m[4],
		float64(m[1]*n[4]) + float64(m[3]*n[5]) + m[5],
	}
}

// svgSteady returns a sine, a cosine or a tangent to 14 decimals: the last bits
// are not the same in every language and on every computer, and may say whether
// what a transform makes flat has a size at all.
func svgSteady(value float64) float64 {
	return math.Floor(float64(value*1e14)+0.5) / 1e14
}

// parseSVGTransform returns the matrix of a transform, the list of its matrix,
// translate, scale, rotate, skewX and skewY, applied from the last to the first,
// and those of CSS alone: translateX and Y, scaleX and Y, and skew, lengths in
// px and the other units or, of the viewport, in percent, and angles in deg,
// grad, rad and turn. The transform attribute, which is read with no viewport,
// has numbers alone. ok is false for a list PDFjet cannot read, which is drawn
// as if the element had none.
func parseSVGTransform(text string, viewport *[2]float64) (matrix [6]float64, ok bool) {
	matrix = svgIdentity
	rest := strings.TrimSpace(text)
	for rest != "" {
		open := strings.Index(rest, "(")
		end := strings.Index(rest, ")")
		if open < 0 || end < open {
			return svgIdentity, false
		}
		name := strings.TrimSpace(rest[:open])
		args, ok := parseSVGArguments(name, rest[open+1:end], viewport)
		if !ok {
			return svgIdentity, false
		}
		rest = strings.TrimLeft(rest[end+1:], " \t\r\n")
		if next, comma := strings.CutPrefix(rest, ","); comma {
			if rest = strings.TrimLeft(next, " \t\r\n"); rest == "" {
				return svgIdentity, false
			}
		}
		if viewport == nil && (len(name) > 0 && name[len(name)-1] == 'Y' && name != "skewY" ||
			name == "translateX" || name == "scaleX" || name == "skew") {
			return svgIdentity, false
		}
		var m [6]float64
		switch {
		case name == "matrix" && len(args) == 6:
			m = [6]float64{args[0], args[1], args[2], args[3], args[4], args[5]}
		case (name == "translate" || name == "translateX") && len(args) == 1:
			m = [6]float64{1, 0, 0, 1, args[0], 0}
		case name == "translateY" && len(args) == 1:
			m = [6]float64{1, 0, 0, 1, 0, args[0]}
		case name == "translate" && len(args) == 2:
			m = [6]float64{1, 0, 0, 1, args[0], args[1]}
		case name == "scale" && len(args) == 1:
			m = [6]float64{args[0], 0, 0, args[0], 0, 0}
		case name == "scaleX" && len(args) == 1:
			m = [6]float64{args[0], 0, 0, 1, 0, 0}
		case name == "scaleY" && len(args) == 1:
			m = [6]float64{1, 0, 0, args[0], 0, 0}
		case name == "scale" && len(args) == 2:
			m = [6]float64{args[0], 0, 0, args[1], 0, 0}
		case name == "rotate" && (len(args) == 1 || len(args) == 3):
			angle := svgTurn(args[0])
			cos := svgSteady(math.Cos(angle))
			sin := svgSteady(math.Sin(angle))
			m = [6]float64{cos, sin, -sin, cos, 0, 0}
			if len(args) == 3 {
				m = svgMultiply([6]float64{1, 0, 0, 1, args[1], args[2]},
					svgMultiply(m, [6]float64{1, 0, 0, 1, -args[1], -args[2]}))
			}
		case (name == "skewX" || name == "skewY" || name == "skew") && len(args) > 0 &&
			(math.Mod(math.Abs(args[0]), 180) == 90 || math.Mod(math.Abs(args[len(args)-1]), 180) == 90):
			return svgIdentity, false // A skew of 90 degrees flattens everything: not a transform
		case (name == "skewX" || name == "skew") && len(args) == 1:
			m = [6]float64{1, 0, svgSteady(math.Tan(svgTurn(args[0]))), 1, 0, 0}
		case name == "skewY" && len(args) == 1:
			m = [6]float64{1, svgSteady(math.Tan(svgTurn(args[0]))), 0, 1, 0, 0}
		case name == "skew" && len(args) == 2:
			m = [6]float64{1, svgSteady(math.Tan(svgTurn(args[1]))), svgSteady(math.Tan(svgTurn(args[0]))), 1, 0, 0}
		default:
			return svgIdentity, false
		}
		matrix = svgMultiply(matrix, m)
	}
	return matrix, true
}

// svgTurn returns the radians of an angle of a transform.
func svgTurn(degrees float64) float64 {
	return float64(float64(degrees*math.Pi) / 180.0)
}

// parseSVGArguments reads the arguments of a function of a transform: numbers,
// or, for those of CSS, lengths and angles with their units.
func parseSVGArguments(name, text string, viewport *[2]float64) ([]float64, bool) {
	if viewport == nil {
		return svgPoints(text)
	}
	if args, err := parseSVGNumbers(text); err == nil {
		return args, true
	}
	fields := strings.FieldsFunc(text, func(ch rune) bool { return ch == ',' || isSVGSpace(ch) })
	args := make([]float64, 0, len(fields))
	for i, field := range fields {
		value, ok := 0.0, false
		switch {
		case strings.HasPrefix(name, "translate"):
			whole := viewport[0]
			if i == 1 || name == "translateY" {
				whole = viewport[1]
			}
			state := svgState{fontSize: 16.0}
			value, ok = state.length(field, whole)
		case strings.HasPrefix(name, "skew") || name == "rotate" && i == 0:
			value, ok = parseSVGAngle(field)
		case strings.HasPrefix(name, "scale"):
			value = svgFraction(field, math.NaN())
			ok = !math.IsNaN(value)
		}
		if !ok {
			return nil, false
		}
		args = append(args, value)
	}
	return args, true
}

// svgOrigin returns the point of a transform-origin, 0, 0 for one it cannot
// read: one or two lengths or percentages of the viewport, or words.
func svgOrigin(value string, state *svgState) (x, y float64) {
	words := map[string]string{"left": "0%", "top": "0%", "center": "50%", "right": "100%", "bottom": "100%"}
	fields := strings.Fields(value)
	if len(fields) == 0 || len(fields) > 3 {
		return 0.0, 0.0
	}
	if len(fields) == 1 {
		if fields[0] == "top" || fields[0] == "bottom" {
			fields = []string{"center", fields[0]}
		} else {
			fields = append(fields, "center")
		}
	}
	if fields[0] == "top" || fields[0] == "bottom" || fields[1] == "left" || fields[1] == "right" {
		fields[0], fields[1] = fields[1], fields[0]
	}
	for i := range 2 {
		if word, ok := words[fields[i]]; ok {
			fields[i] = word
		}
	}
	x, ok := state.length(fields[0], state.viewport[0])
	y, ok2 := state.length(fields[1], state.viewport[1])
	if !ok || !ok2 {
		return 0.0, 0.0
	}
	return x, y
}

// parseSVGFloat reads a number of an attribute as strconv.ParseFloat does,
// with inf, infinity and nan in any case, but only one written in decimal:
// a hexadecimal number, as 0x1p3, or one with underscores, as 1_000, is none
// of SVG's, and C# did not read them (review of 17 October 2026).
func parseSVGFloat(text string, bitSize int) (float64, error) {
	digits := strings.TrimLeft(text, "+-")
	switch strings.ToLower(digits) {
	case "inf", "infinity", "nan":
	default:
		if strings.Trim(text, "0123456789.eE+-") != "" {
			return 0, fmt.Errorf("%q is not a number", text)
		}
	}
	return strconv.ParseFloat(text, bitSize)
}
