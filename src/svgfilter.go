// svgfilter.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

// Floating point: every float multiplication in this file is wrapped in
// float64(...) on purpose; see svgtext.go.

import (
	"math"
	"slices"
	"strings"

	"github.com/edragoev1/pdfjet/v9/src/blendmode"
	"github.com/edragoev1/pdfjet/v9/src/color"
	"github.com/edragoev1/pdfjet/v9/src/xmlparser"
)

// svgFilter is a filter element, or the functions of a filter property: its
// steps, in their order, the last of which is what is drawn.
type svgFilter struct {
	steps     []svgFilterStep
	userSpace bool // filterUnits="userSpaceOnUse"
	inBox     bool // primitiveUnits="objectBoundingBox"
	blends    bool // A feBlend of it has a mode that is not normal
	unbounded bool // Functions, which have no x, y, width and height
	x, y      string
	w, h      string
}

// The inputs of a step that are not a step before it.
const (
	svgSourceGraphic = -1
	svgSourceAlpha   = -2
	svgNoSource      = -3 // Nothing, as of a step that is not drawn
)

// svgFilterStep is a primitive of a filter.
type svgFilterStep struct {
	name     string
	inputs   []int // Each a step before it or one of the sources
	x, y     float64
	color    int32
	alpha    float64
	linear   bool // color-interpolation-filters="linearRGB", as it is unless given
	operator string
	blend    blendmode.BlendMode // Of feBlend, or "" for normal
	k        [4]float64
	matrix   *[20]float64  // Of feColorMatrix and feComponentTransfer, or nil for one that is not drawn
	recolor  *svgColorStep // What it does to the colors, or nil for nothing
}

// The most steps of a filter, and the most layers, that are drawn: of a filter
// with more, the element is drawn as it is.
const (
	svgMaxFilterSteps  = 64
	svgMaxFilterLayers = 16
)

// svgLinearized are the channels of sRGB, 0 to 255, in linear RGB, 0 to 65535.
var svgLinearized = func() (table [256]int) {
	for i := range table {
		c := float64(i) / 255.0
		if c <= 0.04045 {
			c /= 12.92
		} else {
			c = math.Pow((c+0.055)/1.055, 2.4)
		}
		table[i] = int(math.Floor(float64(c*65535.0) + 0.5))
	}
	return table
}()

// svgFromLinear returns the channel of sRGB closest to that of linear RGB.
func svgFromLinear(value int) int {
	low, high := 0, 255
	for low < high {
		middle := (low + high) / 2
		if svgLinearized[middle]+svgLinearized[middle+1] < 2*value {
			low = middle + 1
		} else {
			high = middle
		}
	}
	return low
}

// svgFunctionsKey is a filter property, and what else its functions depend on.
type svgFunctionsKey struct {
	value      string
	color      int32
	colorAlpha float32
	fontSize   float32
}

// filterOf returns the filter of the element whose state it is, read once, or
// nil for none, or for one that is not there or is not drawn.
func (r *svgReader) filterOf(state *svgState) (*svgFilter, error) {
	id := svgURLId(state.filter)
	if id == "" {
		if state.filter == "" {
			return nil, nil
		}
		key := svgFunctionsKey{state.filter, state.color, state.colorAlpha, state.fontSize}
		filter, read := r.functions[key]
		if !read {
			var err error
			if filter, err = svgFilterFunctions(r.colorMap, state); err != nil {
				return nil, err
			}
			r.functions[key] = filter
		}
		return filter, nil
	}
	filter, read := r.filters[id]
	if !read {
		node := r.ids[id]
		if node != nil && node.LocalName() == "filter" {
			var err error
			if filter, err = r.readFilter(node); err != nil {
				return nil, err
			}
		}
		r.filters[id] = filter
	}
	return filter, nil
}

// readFilter reads a filter element, and returns nil for one with no steps or
// with too many.
func (r *svgReader) readFilter(node *xmlparser.XMLNode) (*svgFilter, error) {
	attribute := func(node *xmlparser.XMLNode, name string) string {
		return strings.TrimSpace(svgShort(svgAttribute(node, name)))
	}
	filter := &svgFilter{
		userSpace: attribute(node, "filterUnits") == "userSpaceOnUse",
		inBox:     attribute(node, "primitiveUnits") == "objectBoundingBox",
		x:         attribute(node, "x"), y: attribute(node, "y"),
		w: attribute(node, "width"), h: attribute(node, "height"),
	}
	const space = "color-interpolation-filters"
	given, err := r.properties(node, space)
	if err != nil {
		return nil, err
	}
	named := make(map[string]int)
	for _, child := range node.Children() {
		name := child.LocalName()
		if !strings.HasPrefix(name, "fe") {
			continue
		}
		if len(filter.steps) == svgMaxFilterSteps {
			return nil, nil
		}
		properties, err := r.properties(child, space, "flood-color", "flood-opacity")
		if err != nil {
			return nil, err
		}
		last := len(filter.steps) - 1 // The step before, or the element itself
		input := func(node *xmlparser.XMLNode, name string) int {
			value := attribute(node, name)
			switch value {
			case "SourceGraphic":
				return svgSourceGraphic
			case "SourceAlpha":
				return svgSourceAlpha
			case "BackgroundImage", "BackgroundAlpha", "FillPaint", "StrokePaint":
				return svgNoSource
			}
			if step, ok := named[value]; ok {
				return step
			}
			return last
		}
		number := func(name string, given float64) float64 {
			value, err := parseSVGFloat(attribute(child, name), 64)
			if err != nil || !(math.Abs(value) <= 1e6) {
				return given
			}
			return value
		}
		step := svgFilterStep{name: name, inputs: []int{input(child, "in")}, alpha: 1.0}
		linear := properties[space]
		if linear == "" || linear == "inherit" {
			linear = given[space]
		}
		step.linear = linear != "sRGB"
		switch name {
		case "feDropShadow", "feFlood":
			if step.color, step.alpha, err = svgFloodColor(r.colorMap, properties); err != nil {
				return nil, err
			}
			step.x, step.y = number("dx", 2.0), number("dy", 2.0)
			step.k[0], step.k[1] = svgPairOf(attribute(child, "stdDeviation"), 2.0)
		case "feGaussianBlur":
			step.x, step.y = svgPairOf(attribute(child, "stdDeviation"), 0.0)
		case "feMorphology":
			step.x, step.y = svgPairOf(attribute(child, "radius"), 0.0)
			step.operator = attribute(child, "operator")
		case "feOffset":
			step.x, step.y = number("dx", 0.0), number("dy", 0.0)
		case "feBlend":
			step.inputs = append(step.inputs, input(child, "in2"))
			step.blend = svgBlendModes[attribute(child, "mode")]
			filter.blends = filter.blends || step.blend != ""
		case "feComposite":
			step.inputs = append(step.inputs, input(child, "in2"))
			step.operator = attribute(child, "operator")
			step.k = [4]float64{number("k1", 0.0), number("k2", 0.0), number("k3", 0.0), number("k4", 0.0)}
		case "feMerge":
			step.inputs = step.inputs[:0]
			for _, merged := range child.Children() {
				if merged.LocalName() == "feMergeNode" && len(step.inputs) < svgMaxFilterLayers {
					step.inputs = append(step.inputs, input(merged, "in"))
				}
			}
		case "feColorMatrix":
			step.matrix = svgColorMatrix(attribute(child, "type"), svgAttribute(child, "values"))
			if step.matrix != nil {
				step.recolor = newSVGColorStep(step.matrix, nil, step.linear)
			}
		case "feComponentTransfer":
			step.matrix = svgTransferMatrix(child)
			step.recolor = newSVGColorStep(step.matrix, svgTransferTables(child, step.matrix, step.linear), step.linear)
		}
		filter.steps = append(filter.steps, step)
		if result := attribute(child, "result"); result != "" {
			named[result] = len(filter.steps) - 1
		}
	}
	if len(filter.steps) == 0 {
		return nil, nil
	}
	return filter, nil
}

// properties returns the properties of the names that the element has, by its
// attributes, the rules for it, and its style.
func (r *svgReader) properties(node *xmlparser.XMLNode, names ...string) (map[string]string, error) {
	declarations, err := r.stopDeclarations(node)
	if err != nil {
		return nil, err
	}
	properties := make(map[string]string)
	for _, name := range names {
		if value, ok := node.Attribute(name); ok {
			properties[name] = strings.TrimSpace(value)
		}
		for _, declaration := range declarations {
			if declaration[0] == name {
				properties[name] = strings.TrimSpace(declaration[1])
			}
		}
	}
	return properties, nil
}

// svgFloodColor returns the flood-color, black unless given, and its opacity.
func svgFloodColor(colorMap map[string]int32, properties map[string]string) (int32, float64, error) {
	state := newSVGState()
	if err := state.setProperty(colorMap, "fill", properties["flood-color"]); err != nil && properties["flood-color"] != "" {
		return 0, 0.0, err
	}
	alpha := float64(state.fillAlpha)
	if opacity, ok := parseSVGOpacity(properties["flood-opacity"]); ok {
		alpha = float64(alpha * float64(opacity))
	}
	if state.fill == color.Transparent {
		return color.Black, 0.0, nil
	}
	return state.fill, alpha, nil
}

// svgPairOf returns the one or two numbers of a stdDeviation or a radius, those
// given for none, and 0 for one below it.
func svgPairOf(value string, given float64) (x, y float64) {
	numbers, err := parseSVGNumbers(value)
	if err != nil || len(numbers) == 0 {
		return given, given
	}
	x, y = numbers[0], numbers[0]
	if len(numbers) > 1 {
		y = numbers[1]
	}
	if !(x >= 0.0 && y >= 0.0) || math.IsInf(x, 0) || math.IsInf(y, 0) {
		return 0.0, 0.0
	}
	return x, y
}

// svgColorMatrix returns the matrix of an feColorMatrix, or nil for one that
// makes an alpha of the colors, or that it cannot read.
func svgColorMatrix(kind, values string) *[20]float64 {
	if len(values) > 2000 {
		return nil
	}
	numbers, err := parseSVGNumbers(values)
	switch kind {
	case "", "matrix":
	case "saturate", "hueRotate":
		value := 1.0
		if kind == "hueRotate" {
			value = 0.0
		}
		if strings.TrimSpace(values) != "" {
			if err != nil || len(numbers) != 1 || !(math.Abs(numbers[0]) <= 1e6) {
				return nil
			}
			value = numbers[0]
		}
		if kind == "hueRotate" {
			return svgHueRotation(value)
		}
		return svgSaturation(value, 0.213, 0.072)
	default:
		return nil
	}
	if err != nil || len(numbers) != 20 {
		return nil
	}
	matrix := new([20]float64)
	copy(matrix[:], numbers)
	for _, v := range matrix {
		if !(math.Abs(v) <= 1e6) {
			return nil
		}
	}
	return matrix
}

// svgTransferMatrix returns what an feComponentTransfer does as the matrix of
// an feColorMatrix, its functions that are not straight lines left out: those
// of the colors are in svgTransferTables, and one of the alpha is not drawn.
func svgTransferMatrix(node *xmlparser.XMLNode) *[20]float64 {
	matrix := &[20]float64{0: 1, 6: 1, 12: 1, 18: 1}
	for _, child := range node.Children() {
		row := strings.Index("RGBA", strings.TrimPrefix(child.LocalName(), "feFunc"))
		if row < 0 || len(child.LocalName()) != 7 {
			continue
		}
		slope, intercept := 1.0, 0.0
		switch strings.TrimSpace(svgAttribute(child, "type")) {
		case "linear":
			if v, err := parseSVGFloat(svgShort(svgAttribute(child, "slope")), 64); err == nil {
				slope = v
			}
			if v, err := parseSVGFloat(svgShort(svgAttribute(child, "intercept")), 64); err == nil {
				intercept = v
			}
		case "table":
			v, err := parseSVGNumbers(svgShort(svgAttribute(child, "tableValues")))
			if err == nil && len(v) == 2 {
				slope, intercept = v[1]-v[0], v[0]
			}
		}
		if math.Abs(slope) <= 1e6 && math.Abs(intercept) <= 1e6 {
			matrix[6*row] = slope
			matrix[5*row+4] = intercept
		}
	}
	return matrix
}

// svgFilterFunctions returns the filter of the functions of a filter property:
// one that it cannot read left out, or nil for none.
func svgFilterFunctions(colorMap map[string]int32, state *svgState) (*svgFilter, error) {
	filter := &svgFilter{unbounded: true}
	text := strings.ToLower(state.filter)
	for len(filter.steps) < svgMaxFilterSteps {
		open := strings.IndexByte(text, '(')
		if open < 0 {
			break
		}
		name := strings.TrimSpace(text[:open])
		depth, end := 1, open+1
		for end < len(text) && depth > 0 {
			if text[end] == '(' {
				depth++
			} else if text[end] == ')' {
				depth--
			}
			end++
		}
		if depth > 0 {
			break
		}
		value := strings.TrimSpace(svgShort(text[open+1 : end-1]))
		text = text[end:]
		step := svgFilterStep{inputs: []int{len(filter.steps) - 1}, alpha: 1.0}
		switch name {
		case "blur":
			step.name = "feGaussianBlur"
			if length := svgTextLength(value, state.fontSize); length > 0.0 {
				step.x, step.y = length, length
			}
		case "drop-shadow":
			lengths := make([]float64, 0, 3)
			paint := make([]string, 0, 1)
			for _, part := range svgShadowParts(value) {
				if length := svgTextLength(part, state.fontSize); !math.IsNaN(length) {
					lengths = append(lengths, length)
				} else {
					paint = append(paint, part)
				}
			}
			if len(lengths) < 2 || len(lengths) > 3 || len(paint) > 1 {
				continue
			}
			step.name = "feDropShadow"
			step.x, step.y = lengths[0], lengths[1]
			if len(lengths) == 3 {
				step.k[0] = math.Max(lengths[2], 0.0)
				step.k[1] = step.k[0]
			}
			step.color, step.alpha = state.color, float64(state.colorAlpha)
			if len(paint) == 1 && paint[0] != "currentcolor" {
				var err error
				step.color, step.alpha, err = svgFloodColor(colorMap, map[string]string{"flood-color": paint[0]})
				if err != nil {
					return nil, err
				}
			}
		case "opacity":
			opacity, ok := parseSVGOpacity(value)
			if !ok {
				continue
			}
			step.name = "feColorMatrix"
			step.matrix = &[20]float64{0: 1, 6: 1, 12: 1, 18: float64(opacity)}
		default:
			if step.matrix = svgColorFunction(name, value); step.matrix == nil {
				continue
			}
			step.name = "feColorMatrix"
			step.recolor = newSVGColorStep(step.matrix, nil, false)
		}
		filter.steps = append(filter.steps, step)
	}
	if len(filter.steps) == 0 {
		return nil, nil
	}
	return filter, nil
}

// svgShadowParts returns the parts of a drop-shadow: those between the spaces
// that are not in the parentheses of a color.
func svgShadowParts(value string) []string {
	parts := make([]string, 0, 4)
	depth, start := 0, -1
	for i := 0; i <= len(value); i++ {
		if i == len(value) || depth == 0 && (value[i] == ' ' || value[i] == '\t' || value[i] == '\n' || value[i] == '\r') {
			if start >= 0 {
				parts = append(parts, value[start:i])
			}
			start = -1
			continue
		}
		if start < 0 {
			start = i
		}
		if value[i] == '(' {
			depth++
		} else if value[i] == ')' {
			depth--
		}
	}
	return parts
}

// svgPlane is how the alpha of a layer is made from that of the element, or,
// of a layer in the colors of the element, all of its channels.
type svgPlane struct {
	kind   byte // One of those below
	a, b   *svgPlane
	x, y   float64 // How far it is moved, blurred or spread, in the user space
	k      [4]float64
	linear bool
}

const (
	svgPlaneSource     byte = iota // The element
	svgPlaneFlood                  // The filter's box, whole
	svgPlaneOffset                 // a, moved
	svgPlaneBlur                   // a, blurred
	svgPlaneSpread                 // a, grown, or with k[0] shrunk
	svgPlaneScale                  // k[0] times a plus k[1], from 0 to 1
	svgPlaneIn                     // a where b is
	svgPlaneOut                    // a where b is not
	svgPlaneArithmetic             // k[0]ab + k[1]a + k[2]b + k[3]
)

// svgLayer is a part of what a filter draws, the first at the bottom: the
// element, in its colors, or its shape in one color.
type svgLayer struct {
	plane   *svgPlane
	graphic bool            // In the colors of the element
	recolor []*svgColorStep // What is done to these, or nil
	color   int32
	blend   blendmode.BlendMode // How it is mixed with the layers under it, or ""
	unknown bool                // In colors that are not known: it is not drawn, but its shape may be
}

// layers returns what the filter draws of an element whose bounding box is of
// the width and height, or false for a filter that is not drawn, whose element
// is drawn as it is.
func (filter *svgFilter) layers(width, height float64) ([]svgLayer, bool) {
	source := &svgPlane{kind: svgPlaneSource}
	flood := &svgPlane{kind: svgPlaneFlood}
	results := make([][]svgLayer, len(filter.steps))
	partly := false // Something of it is not drawn
	of := func(input int) []svgLayer {
		switch input {
		case svgSourceGraphic:
			return []svgLayer{{plane: source, graphic: true}}
		case svgSourceAlpha:
			return []svgLayer{{plane: source, color: color.Black}}
		case svgNoSource:
			return nil
		}
		return results[input]
	}
	scaleX, scaleY := 1.0, 1.0
	if filter.inBox {
		scaleX, scaleY = width, height
	}
	each := func(layers []svgLayer, change func(plane *svgPlane) *svgPlane) []svgLayer {
		changed := make([]svgLayer, len(layers))
		for i, layer := range layers {
			layer.plane = change(layer.plane)
			changed[i] = layer
		}
		return changed
	}
	for i := range filter.steps {
		step := &filter.steps[i]
		var in, in2 []svgLayer
		if len(step.inputs) > 0 {
			in = of(step.inputs[0])
		}
		if len(step.inputs) > 1 {
			in2 = of(step.inputs[1])
		}
		x, y := float64(step.x*scaleX), float64(step.y*scaleY)
		result := in
		switch step.name {
		case "feOffset":
			result = each(in, func(a *svgPlane) *svgPlane { return a.moved(x, y) })
		case "feGaussianBlur":
			result = each(in, func(a *svgPlane) *svgPlane { return a.blurred(x, y, step.linear) })
		case "feMorphology":
			if x == 0.0 && y == 0.0 {
				break // It does nothing
			}
			shrink := 1.0
			if step.operator == "dilate" {
				shrink = 0.0
			}
			result = each(in, func(a *svgPlane) *svgPlane {
				return &svgPlane{kind: svgPlaneSpread, a: a, x: x, y: y, k: [4]float64{shrink}}
			})
		case "feFlood":
			result = []svgLayer{{plane: flood.scaled(step.alpha, 0.0), color: step.color}}
		case "feDropShadow":
			result = nil
			if shape := svgShapeOf(in); shape != nil {
				shape = shape.blurred(float64(step.k[0]*scaleX), float64(step.k[1]*scaleY), false).moved(x, y)
				result = []svgLayer{{plane: shape.scaled(step.alpha, 0.0), color: step.color}}
			}
			result = append(result, in...)
		case "feMerge":
			result = nil
			for _, input := range step.inputs {
				result = append(result, of(input)...)
			}
		case "feBlend":
			result = append(append(make([]svgLayer, 0), in2...), in...)
			if step.blend != "" {
				for k := len(in2); k < len(result); k++ {
					if result[k].blend == "" {
						result[k].blend = step.blend
					}
				}
			}
		case "feColorMatrix", "feComponentTransfer":
			if step.matrix == nil {
				partly = true
				break
			}
			result = make([]svgLayer, len(in))
			for k, layer := range in {
				if fade := step.matrix[18]; fade > 0.0 && fade < 1.0 {
					// What is under another layer does not show through it once it fades
					if above := svgShapeOf(in[k+1:]); above != nil {
						layer.plane = &svgPlane{kind: svgPlaneOut, a: layer.plane, b: above}
					}
				}
				result[k] = layer.recolored(step)
			}
		case "feComposite":
			shape, shape2 := svgShapeOf(in), svgShapeOf(in2)
			with := func(kind byte, layers []svgLayer, shape *svgPlane) []svgLayer {
				if shape == nil {
					if kind == svgPlaneIn {
						return nil
					}
					return layers
				}
				return each(layers, func(a *svgPlane) *svgPlane { return &svgPlane{kind: kind, a: a, b: shape} })
			}
			switch step.operator {
			case "in":
				result = with(svgPlaneIn, in, shape2)
			case "out":
				result = with(svgPlaneOut, in, shape2)
			case "atop":
				result = append(append(make([]svgLayer, 0), in2...), with(svgPlaneIn, in, shape2)...)
			case "xor":
				result = append(with(svgPlaneOut, in2, shape), with(svgPlaneOut, in, shape2)...)
			case "arithmetic":
				empty := flood.scaled(0.0, 0.0)
				if shape == nil {
					shape = empty
				}
				if shape2 == nil {
					shape2 = empty
				}
				layer := svgLayer{color: color.Black, unknown: true}
				if step.k == [4]float64{0, -1, 1, 0} {
					// An inner shadow: where the second is and the first is not
					layer.plane = &svgPlane{kind: svgPlaneIn, a: shape.scaled(-1.0, 1.0), b: shape2}
				} else {
					layer.plane = &svgPlane{kind: svgPlaneArithmetic, a: shape, b: shape2, k: step.k}
				}
				result = []svgLayer{layer}
			default:
				result = append(append(make([]svgLayer, 0), in2...), in...)
			}
		case "feDisplacementMap", "feConvolveMatrix":
			partly = true // What they change is drawn as it is
		default:
			partly = true
			result = nil
		}
		if len(result) > svgMaxFilterLayers {
			return nil, false
		}
		results[i] = result
	}
	drawn := make([]svgLayer, 0)
	graphic := false
	for _, layer := range results[len(results)-1] {
		if layer.unknown {
			partly = true
			continue
		}
		graphic = graphic || layer.graphic
		layer.plane = layer.plane.ordered()
		drawn = append(drawn, layer)
	}
	return drawn, graphic || !partly
}

// svgShapeOf returns the alpha of the layers together, or nil for none.
func svgShapeOf(layers []svgLayer) *svgPlane {
	var shape *svgPlane
	for _, layer := range layers {
		if shape == nil {
			shape = layer.plane
		} else if shape != layer.plane {
			// One over the other: a + b - ab
			shape = &svgPlane{kind: svgPlaneArithmetic, a: layer.plane, b: shape, k: [4]float64{-1, 1, 1, 0}}
		}
	}
	return shape
}

// moved returns the plane moved, itself when it is not.
func (plane *svgPlane) moved(x, y float64) *svgPlane {
	if x == 0.0 && y == 0.0 || plane.kind == svgPlaneFlood {
		return plane
	}
	return &svgPlane{kind: svgPlaneOffset, a: plane, x: x, y: y}
}

// blurred returns the plane blurred, itself when it is not.
func (plane *svgPlane) blurred(x, y float64, linear bool) *svgPlane {
	if x == 0.0 && y == 0.0 || plane.kind == svgPlaneFlood {
		return plane
	}
	return &svgPlane{kind: svgPlaneBlur, a: plane, x: x, y: y, linear: linear}
}

// scaled returns the plane times k plus c, itself when that is the same.
func (plane *svgPlane) scaled(k, c float64) *svgPlane {
	if k == 1.0 && c == 0.0 {
		return plane
	}
	return &svgPlane{kind: svgPlaneScale, a: plane, k: [4]float64{k, c}}
}

// ordered returns the plane with what cuts it to another, or out of it, done
// last, where a faint one is made fainter after that: the shape of the element
// then cuts it as sharply as a path is drawn.
func (plane *svgPlane) ordered() *svgPlane {
	if plane.kind != svgPlaneScale || plane.k[1] != 0.0 || !(plane.k[0] >= 0.0 && plane.k[0] <= 1.0) {
		return plane
	}
	cut := plane.a.ordered()
	if cut.kind != svgPlaneIn && cut.kind != svgPlaneOut {
		return plane
	}
	return &svgPlane{kind: cut.kind, a: cut.a.scaled(plane.k[0], 0.0), b: cut.b}
}

// recolored returns the layer with its color, and its alpha, by the matrix of
// an feColorMatrix. The colors of the element itself are changed as it is
// drawn, but for a matrix that makes them all one.
func (layer svgLayer) recolored(step *svgFilterStep) svgLayer {
	m, linear := step.matrix, step.linear
	one := step.recolor == nil || step.recolor.tables == nil
	for row := 0; row < 3; row++ {
		one = one && m[5*row] == 0.0 && m[5*row+1] == 0.0 && m[5*row+2] == 0.0 && m[5*row+3] == 0.0
	}
	if (layer.graphic || layer.unknown) && !one {
		if layer.graphic && step.recolor != nil {
			layer.recolor = slices.Concat(layer.recolor, []*svgColorStep{step.recolor})
		}
		layer.plane = layer.plane.scaled(m[18], m[19])
		return layer
	}
	if one {
		layer.blend = "" // The same color as what is under it
	}
	if layer.graphic || layer.unknown {
		// The alpha is that of the element, whatever its colors
		layer.graphic, layer.unknown, layer.recolor = false, false, nil
		layer.plane = layer.plane.scaled(m[18], m[19])
	} else {
		mix := 0.0
		for i, shift := range [3]int{16, 8, 0} {
			mix += float64(m[15+i] * svgChannel(int(layer.color>>shift&0xFF), linear))
		}
		layer.plane = layer.plane.scaled(m[18], mix+m[19])
	}
	if one {
		layer.color = 0
		for row := 0; row < 3; row++ {
			layer.color = layer.color<<8 | int32(svgChannelOf(m[5*row+4], linear))
		}
	} else if step.recolor != nil {
		layer.color = step.recolor.of(layer.color)
	}
	return layer
}
