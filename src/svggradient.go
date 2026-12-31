// svggradient.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

// The gradients of an SVG file, drawn as the shadings of a PDF: a
// linearGradient as an axial shading (ShadingType 2) and a radialGradient as a
// radial one (ShadingType 3), of their stops joined by a stitching function
// (FunctionType 3) of exponential ones (FunctionType 2), as the SVG 1.1
// specification, chapter 13, and the PDF specification, ISO 32000-1, 8.7.4.5
// and 7.10, describe them. The fill of a shape is the shading painted with sh
// inside the shape as a clip, so that it is drawn the same in a page, a
// stamp or a page that was read.
//
// Floating point: every float multiplication in this file is wrapped in
// float64(...) on purpose, so that Go's arm64 compiler does not fuse it with
// an addition and round otherwise than amd64 and the other ports. Keep the
// wrapping; see "Floating point on ARM" in README.md. check-no-fma.sh fails if
// one is removed.

import (
	"math"
	"strings"

	"github.com/edragoev1/pdfjet/v9/src/color"
	"github.com/edragoev1/pdfjet/v9/src/internal/fastfloat"
	"github.com/edragoev1/pdfjet/v9/src/xmlparser"
)

// The spreadMethod of a gradient: what is drawn past its ends.
const (
	svgSpreadPad = iota
	svgSpreadReflect
	svgSpreadRepeat
)

// The most stops of a gradient that are read, and the most pieces of the
// function of a shading: a gradient that repeats more is drawn padded.
const (
	svgMaxStops          = 256
	svgMaxShadingPieces  = 4096
	svgMaxGradientCopies = 512
)

// The most pieces of the shadings of an SVG image, those of its fades counted
// too, and the most it has drawn before its gradients that reflect or repeat
// are drawn padded: a small file of many shapes, each filled with a gradient
// of many copies, would make a PDF of hundreds of megabytes. A fill past the
// most is drawn in the mean color of its stops, as when it has no shading.
const (
	svgMaxImagePieces  = 65536
	svgMaxImageCopying = 32768
)

// svgStop is a stop of a gradient: where it is, from 0 to 1, its color and its
// opacity, its stop-opacity times the alpha of its stop-color.
type svgStop struct {
	offset  float64
	color   int32
	opacity float64
}

// svgGradient is a gradient as its element and the gradients its href names
// give it: its geometry, in the attributes it names, its units, transform,
// spread and stops.
type svgGradient struct {
	radial    bool
	userSpace bool              // gradientUnits="userSpaceOnUse"
	fontSize  float32           // Of its element, for a geometry in the units of it
	geometry  map[string]string // x1, y1, x2, y2, or cx, cy, r, fx, fy, fr, as given
	transform [6]float64
	origin    string // Its transform-origin, or ""
	spread    int
	stops     []svgStop
}

// svgGradientFill is what a shape is filled with by a gradient: the shading,
// as the entries of its dictionary, and the matrix from the space of its
// coordinates to that of the svg element; or, for a gradient that draws one
// color, solid, that color. alpha is the opacity the fill is drawn with, the
// stops' one opacity, or their mean when they differ and the fill is one
// color. When the opacities of the stops of a shading differ, mask is the
// shading of them, in gray, that fades the fill as a soft mask, and alpha 1.
type svgGradientFill struct {
	shading string
	mask    string
	matrix  [6]float64
	solid   bool
	color   int32
	alpha   float64
	// Of a shading: the gradient and its geometry, from its start to its end
	gradient *svgGradient
	coords   []float64
	// The geometry and the values of the shading, with its copies
	spanCoords []float64
	span       [2]float64
}

// readGradients reads the gradients of the file, by their ids: each with the
// attributes and the stops it inherits by href from the gradients it names,
// up to ten of them, which may go round in a circle. A gradient without stops
// is none, and is left out, as gradientColors leaves it out.
func (r *svgReader) readGradients() (map[string]*svgGradient, error) {
	gradients := make(map[string]*svgGradient)
	stopsOf := make(map[*xmlparser.XMLNode][]svgStop)
	links := make(svgLinks)
	transforms := make(map[*xmlparser.XMLNode]*[6]float64)
	for id, node := range r.ids {
		if !isSVGGradient(node) {
			continue
		}
		g := &svgGradient{radial: node.LocalName() == "radialGradient", geometry: make(map[string]string),
			transform: svgIdentity}
		names := []string{"x1", "y1", "x2", "y2"}
		if g.radial {
			names = []string{"cx", "cy", "r", "fx", "fy", "fr"}
		}
		var units, spread string
		haveUnits, haveTransform, haveSpread, haveStops := false, false, false, false
		chain := node
		for i := 0; i < 10 && chain != nil && isSVGGradient(chain); i++ {
			link := links.of(chain, r.ids)
			for _, name := range names {
				if chain.LocalName() != node.LocalName() {
					break // Those of the other kind of gradient are none of this one's
				}
				if _, found := g.geometry[name]; !found {
					if value, ok := link.values[name]; ok {
						g.geometry[name] = svgShort(value)
					}
				}
			}
			if value, ok := link.values["gradientUnits"]; ok && !haveUnits {
				units, haveUnits = svgShort(value), true
			}
			if value, ok := link.values["gradientTransform"]; ok && !haveTransform {
				g.transform, haveTransform = svgTransformOf(transforms, chain, value)
			}
			if value, ok := link.values["spreadMethod"]; ok && !haveSpread {
				spread, haveSpread = svgShort(value), true
			}
			if !haveStops {
				stops, read := stopsOf[chain]
				if !read {
					var err error
					stops, err = r.readStops(chain)
					if err != nil {
						return nil, err
					}
					stopsOf[chain] = stops
				}
				if len(stops) > 0 {
					g.stops = stops
					haveStops = true
				}
			}
			chain = link.next
		}
		if !haveStops {
			continue
		}
		g.userSpace = strings.TrimSpace(units) == "userSpaceOnUse"
		switch strings.TrimSpace(spread) {
		case "reflect":
			g.spread = svgSpreadReflect
		case "repeat":
			g.spread = svgSpreadRepeat
		}
		if g.transform != svgIdentity {
			properties, err := r.properties(node, "transform-origin")
			if err != nil {
				return nil, err
			}
			g.origin = svgShort(properties["transform-origin"])
		}
		state, err := r.inherited(node)
		if err != nil {
			return nil, err
		}
		g.fontSize = state.fontSize
		if state.linear {
			g.stops = svgLinearStops(g.stops)
		}
		gradients[id] = g
	}
	return gradients, nil
}

// svgLink is a gradient or a pattern element in a chain of those that take what
// they do not have from the next by href: its own values, and the next element.
type svgLink struct {
	values map[string]string
	next   *xmlparser.XMLNode
}

// svgLinks are the elements of the chains, each read once however many chains it
// is in.
type svgLinks map[*xmlparser.XMLNode]*svgLink

// svgLinkValues are the attributes that such an element has or takes.
var svgLinkValues = map[string]bool{
	"x1": true, "y1": true, "x2": true, "y2": true, "cx": true, "cy": true, "r": true, "fx": true, "fy": true,
	"fr": true, "gradientUnits": true, "gradientTransform": true, "spreadMethod": true,
	"x": true, "y": true, "width": true, "height": true, "patternUnits": true, "patternContentUnits": true,
	"preserveAspectRatio": true, "patternTransform": true, "viewBox": true,
}

// of returns the link of the element.
func (links svgLinks) of(node *xmlparser.XMLNode, ids map[string]*xmlparser.XMLNode) *svgLink {
	link := links[node]
	if link == nil {
		link = &svgLink{make(map[string]string), ids[svgHref(node)]}
		for _, attr := range node.Attributes() {
			if svgLinkValues[attr.Name] {
				link.values[attr.Name] = attr.Value
			}
		}
		links[node] = link
	}
	return link
}

// readStops reads the stops of a gradient element itself, at most svgMaxStops:
// an offset is a number or a percentage, kept from 0 to 1 and never before the
// offset of the stop before it; a stop-color is black and a stop-opacity 1
// unless given, as attributes, in rules for it or in its style.
func (r *svgReader) readStops(gradient *xmlparser.XMLNode) ([]svgStop, error) {
	stops := make([]svgStop, 0)
	previous := 0.0
	for _, node := range gradient.Children() {
		if node.LocalName() != "stop" || len(stops) == svgMaxStops {
			continue
		}
		offset, _ := node.Attribute("offset")
		stopColor, _ := node.Attribute("stop-color")
		stopOpacity, _ := node.Attribute("stop-opacity")
		declarations, err := r.stopDeclarations(node)
		if err != nil {
			return nil, err
		}
		for _, declaration := range declarations {
			switch declaration.name {
			case "stop-color":
				stopColor = declaration.value
			case "stop-opacity":
				stopOpacity = declaration.value
			}
		}
		stop := svgStop{color: color.Black, opacity: 1.0}
		stop.offset = math.Max(previous, math.Min(1.0, math.Max(0.0, svgFraction(offset, 0.0))))
		previous = stop.offset
		if strings.TrimSpace(stopColor) == "inherit" { // From the gradient, which has it for nothing else
			properties, err := r.properties(gradient, "stop-color")
			if err != nil {
				return nil, err
			}
			stopColor = properties["stop-color"]
		}
		if stopColor != "" {
			if stopColor, err = r.colorOf(node, stopColor); err != nil {
				return nil, err
			}
			c, alpha, ok := parseSVGColor(r.colorMap, strings.TrimSpace(stopColor))
			if ok && c != color.Transparent {
				stop.color = c
				stop.opacity = float64(alpha)
			} else if ok {
				stop.opacity = 0.0
			}
		}
		if stopOpacity, err = r.valueOf(node, stopOpacity); err != nil {
			return nil, err
		}
		if stopOpacity != "" {
			stop.opacity = float64(stop.opacity * math.Min(1.0, math.Max(0.0, svgFraction(stopOpacity, 1.0))))
		}
		stops = append(stops, stop)
	}
	return stops, nil
}

// svgLinearSteps is how many pieces each part of a gradient in linear RGB is drawn
// in, as a PDF mixes its colors in sRGB.
const svgLinearSteps = 16

// svgLinearStops returns the stops with those between them that mix their colors in
// linear RGB.
func svgLinearStops(stops []svgStop) []svgStop {
	steps := min(svgLinearSteps, max(1, svgMaxStops/len(stops)))
	all := make([]svgStop, 0, len(stops)*steps)
	for i, stop := range stops {
		if i > 0 && stop.offset > stops[i-1].offset && stop.color != stops[i-1].color {
			from := stops[i-1]
			for k := 1; k < steps; k++ {
				part := float64(k) / float64(steps)
				mixed := svgStop{offset: from.offset + float64(part*(stop.offset-from.offset)),
					opacity: from.opacity + float64(part*(stop.opacity-from.opacity))}
				for shift := 16; shift >= 0; shift -= 8 {
					a, b := svgChannel(int(from.color>>shift&0xFF), true), svgChannel(int(stop.color>>shift&0xFF), true)
					mixed.color = mixed.color<<8 | int32(svgChannelOf(a+float64(part*(b-a)), true))
				}
				all = append(all, mixed)
			}
		}
		all = append(all, stop)
	}
	return all
}

// svgFraction reads a number or a percentage, 50% as 0.5; empty or not a
// number is the given one.
func svgFraction(value string, given float64) float64 {
	value = strings.TrimSpace(value)
	percent := strings.HasSuffix(value, "%")
	value = strings.TrimSuffix(value, "%")
	if value == "" {
		return given
	}
	v, err := parseSVGFloat(value, 64)
	if err != nil || math.IsNaN(v) || math.IsInf(v, 0) {
		return given
	}
	if percent {
		return v / 100.0
	}
	return v
}

// fill returns how the shape of the operations, in the user space of the state,
// is filled with the gradient, or false when it is not drawn with it: a shape of
// no width or height for a gradient of objectBoundingBox, or a transform that
// flattens it.
//
// spent is the number of pieces of the shadings of the image so far, which
// the fill adds its own to.
//
// The context is what the gradient is of when it is not the shape itself, whose
// bounding box and user space it is then in, or nil.
//
// reach is how far from the shape is drawn, in its user space, for a stroke: a
// reflected or repeated gradient goes as far.
func (g *svgGradient) fill(state *svgState, context *svgContext, operations []*svgPathOp, reach float64, spent *int) (
	*svgGradientFill, bool) {
	f := &svgGradientFill{alpha: g.stops[0].opacity}
	sum := 0.0
	same := true
	for _, stop := range g.stops {
		sum += stop.opacity
		if math.Abs(stop.opacity-g.stops[0].opacity) > 1.0/512.0 {
			same = false
		}
	}
	if !same {
		f.alpha = sum / float64(len(g.stops))
	}
	// A gradient of one color and one opacity, of one stop or of stops of the
	// same color and opacity, is that color
	last := g.stops[len(g.stops)-1]
	oneColor := true
	for _, stop := range g.stops {
		oneColor = oneColor && stop.color == last.color
	}
	if oneColor && same {
		f.solid, f.color = true, last.color
		return f, true
	}
	// The space of the gradient's coordinates: the bounding box of the shape,
	// or the user space, and the gradientTransform in it
	m := state.matrix
	w, h := state.viewport[0], state.viewport[1]
	around := operations
	if context != nil && context.box != nil {
		m, around = context.state.matrix, context.box
		w, h = context.state.viewport[0], context.state.viewport[1]
	}
	if !g.userSpace {
		x0, y0, x1, y1, ok := svgBounds(around)
		if !ok || x1-x0 <= 0.0 || y1-y0 <= 0.0 {
			f.solid, f.color, f.alpha = true, last.color, 0.0 // Nothing is drawn with it
			return f, true
		}
		m = svgMultiply(m, [6]float64{x1 - x0, 0, 0, y1 - y0, x0, y0})
		w, h = 1.0, 1.0
	}
	if g.origin == "" {
		m = svgMultiply(m, g.transform)
	} else {
		moved := *state
		moved.viewport, moved.transform, moved.origin = [2]float64{w, h}, g.transform, g.origin
		m = svgMultiply(m, moved.transformed())
	}
	if float64(m[0]*m[3])-float64(m[1]*m[2]) == 0.0 {
		return nil, false
	}
	value := func(name, given string, whole float64) float64 {
		text, ok := g.geometry[name]
		if !ok {
			text = given
		}
		text = strings.TrimSpace(text)
		if !g.userSpace {
			return svgFraction(text, svgFraction(given, 0.0))
		}
		if strings.HasSuffix(text, "%") {
			return float64(svgFraction(text, 0.0) * whole)
		}
		if svgIsInFontUnits(text) {
			if length, ok := svgLength(text, whole, g.fontSize); ok {
				return length
			}
		}
		length, err := parseSVGLength(text)
		if err != nil {
			return float64(svgFraction(given, 0.0) * whole)
		}
		return float64(length)
	}
	diagonal := math.Sqrt(float64(w*w)+float64(h*h)) / math.Sqrt2
	// The shape's points in the space of the gradient, for how far a reflected
	// or repeated gradient has to go
	inverse, _ := svgInverse(m)
	var points [][2]float64
	if g.spread != svgSpreadPad {
		points = svgCorners(operations, reach, svgMultiply(inverse, state.matrix))
	}
	var coords []float64
	t0, t1 := 0.0, 1.0
	if g.radial {
		cx := value("cx", "50%", w)
		cy := value("cy", "50%", h)
		r := value("r", "50%", diagonal)
		fx, fy := cx, cy
		if _, ok := g.geometry["fx"]; ok {
			fx = value("fx", "50%", w)
		}
		if _, ok := g.geometry["fy"]; ok {
			fy = value("fy", "50%", h)
		}
		fr := value("fr", "0%", diagonal)
		if r <= 0.0 {
			f.solid, f.color, f.alpha = true, last.color, last.opacity
			return f, true
		}
		fr = math.Max(0.0, fr)
		if fr == r && fx == cx && fy == cy {
			r = float64(r * 1.0001) // An edge between the first color and the last
		}
		// A repeat to the farthest point, when the focal circle is inside the
		// last one, so that the circles grow faster than they move
		if moved, grows := math.Hypot(cx-fx, cy-fy), r-fr; points != nil && grows > moved {
			far := 0.0
			for _, p := range points {
				far = math.Max(far, math.Hypot(p[0]-fx, p[1]-fy))
			}
			t1 = math.Max(1.0, math.Ceil((far+fr)/(grows-moved)))
		}
		f.coords = []float64{fx, fy, fr, cx, cy, r}
		circle := func(t float64) []float64 {
			return []float64{fx + float64(t*(cx-fx)), fy + float64(t*(cy-fy)), fr + float64(t*(r-fr))}
		}
		coords = append(circle(t0), circle(t1)...)
	} else {
		x1 := value("x1", "0%", w)
		y1 := value("y1", "0%", h)
		x2 := value("x2", "100%", w)
		y2 := value("y2", "0%", h)
		dx, dy := x2-x1, y2-y1
		length := float64(dx*dx) + float64(dy*dy)
		if length == 0.0 {
			f.solid, f.color, f.alpha = true, last.color, last.opacity
			return f, true
		}
		if points == nil {
			// A stop with another at the same end is what is before it, or past it
			if len(g.stops) > 1 && g.stops[0].offset == 0.0 && g.stops[1].offset == 0.0 {
				t0 = -1.0
			}
			if n := len(g.stops); n > 1 && g.stops[n-1].offset == 1.0 && g.stops[n-2].offset == 1.0 {
				t1 = 2.0
			}
		}
		if points != nil {
			lo, hi := math.Inf(1), math.Inf(-1)
			for _, p := range points {
				t := (float64((p[0]-x1)*dx) + float64((p[1]-y1)*dy)) / length
				lo, hi = math.Min(lo, t), math.Max(hi, t)
			}
			t0, t1 = math.Min(0.0, math.Floor(lo)), math.Max(1.0, math.Ceil(hi))
		}
		f.coords = []float64{x1, y1, x2, y2}
		coords = []float64{x1 + float64(t0*dx), y1 + float64(t0*dy), x1 + float64(t1*dx), y1 + float64(t1*dy)}
	}
	// A matrix that moves far, as that of a drawing program does, moves less from the
	// point that it takes to the corner of the image: PDF/A-1 has numbers up to 32767
	if inverse, ok := svgInverse(m); ok && math.Max(math.Abs(m[4]), math.Abs(m[5])) > 1000.0 &&
		math.Max(math.Abs(inverse[4]), math.Abs(inverse[5])) < 1e9 {
		x, y := inverse[4], inverse[5]
		m[4], m[5] = 0.0, 0.0
		for _, points := range [][]float64{coords, f.coords} {
			points[0] -= x
			points[1] -= y
			if len(points) == 4 {
				points[2] -= x
				points[3] -= y
			} else {
				points[3] -= x
				points[4] -= y
			}
		}
	}
	// Coordinates a PDF cannot hold are smaller ones, and the matrix larger
	largest := 0.0
	for _, value := range coords {
		largest = math.Max(largest, math.Abs(value))
	}
	if largest > 32000.0 { // In PDF/A-1 too
		factor := largest / 1000.0
		for i := range coords {
			coords[i] /= factor
		}
		for i := range f.coords {
			f.coords[i] /= factor
		}
		m = svgMultiply(m, [6]float64{factor, 0, 0, factor, 0, 0})
	}
	pieces := float64((t1 - t0) * float64(len(g.stops)+1))
	if t1-t0 > svgMaxGradientCopies || !(pieces <= svgMaxShadingPieces) {
		return g.paddedFill(state, context, operations, spent)
	}
	if !same {
		pieces = float64(pieces * 2.0) // The mask, as many pieces again
	}
	if g.spread != svgSpreadPad && float64(*spent)+pieces > svgMaxImageCopying {
		return g.paddedFill(state, context, operations, spent)
	}
	if float64(*spent)+pieces > svgMaxImagePieces {
		return nil, false
	}
	*spent += int(pieces)
	f.spanCoords, f.span = coords, [2]float64{t0, t1}
	f.shading = g.shadingDictionary(coords, t0, t1, false)
	if !same {
		f.mask = g.shadingDictionary(coords, t0, t1, true)
		f.alpha = 1.0
	}
	f.matrix = m
	f.gradient = g
	return f, true
}

// paddedFill is fill for a gradient whose reflections or repeats would be too
// many to draw: it is drawn padded instead.
func (g *svgGradient) paddedFill(state *svgState, context *svgContext, operations []*svgPathOp, spent *int) (
	*svgGradientFill, bool) {
	padded := *g
	padded.spread = svgSpreadPad
	return padded.fill(state, context, operations, 0.0, spent)
}

// shadingDictionary writes the entries of the shading of the gradient, of the
// coordinates and the values t0 to t1 of its function: the stops from 0 to 1,
// and, past them, their copies for a gradient that reflects or repeats, each
// copy a value of t long. The shading is of the stops' colors, or, opacity,
// of their opacities, in gray. Its tokens are separated by spaces, as the
// resources of a page that was read are read.
func (g *svgGradient) shadingDictionary(coords []float64, t0, t1 float64, opacity bool) string {
	type piece struct {
		from, to float64
		s0, s1   svgStop
	}
	pieces := make([]piece, 0)
	for k := t0; k < t1; k++ {
		if g.spread == svgSpreadPad && k != 0.0 {
			stop := g.stops[0]
			if k > 0.0 {
				stop = g.stops[len(g.stops)-1]
			}
			pieces = append(pieces, piece{k, k + 1.0, stop, stop})
			continue
		}
		reflected := g.spread == svgSpreadReflect && int64(math.Abs(k))%2 == 1
		// The stops, from 0 to 1, the first color before the first stop and the
		// last one after the last
		stops := make([]svgStop, 0, len(g.stops)+2)
		if g.stops[0].offset > 0.0 {
			stops = append(stops, svgStop{offset: 0.0, color: g.stops[0].color, opacity: g.stops[0].opacity})
		}
		stops = append(stops, g.stops...)
		if last := g.stops[len(g.stops)-1]; last.offset < 1.0 {
			stops = append(stops, svgStop{offset: 1.0, color: last.color, opacity: last.opacity})
		}
		for i := 0; i+1 < len(stops); i++ {
			a, b := stops[i], stops[i+1]
			if b.offset <= a.offset {
				continue // A hard edge: the next piece starts in the next color
			}
			if reflected {
				pieces = append(pieces, piece{k + 1.0 - b.offset, k + 1.0 - a.offset, b, a})
			} else {
				pieces = append(pieces, piece{k + a.offset, k + b.offset, a, b})
			}
		}
	}
	if g.spread == svgSpreadReflect {
		// The pieces of a reflected copy run backwards: in order of where they start
		for i, j := 0, 0; i < len(pieces); i = j {
			for j = i + 1; j < len(pieces) && pieces[j].from < pieces[j-1].from; j++ {
			}
			for a, b := i, j-1; a < b; a, b = a+1, b-1 {
				pieces[a], pieces[b] = pieces[b], pieces[a]
			}
		}
	}
	buf := make([]byte, 0, 256+len(pieces)*96)
	number := func(v float64) {
		buf = fastfloat.AppendPrecise(buf, float32(v))
		buf = append(buf, ' ')
	}
	value := func(stop svgStop) {
		buf = append(buf, "[ "...)
		if opacity {
			number(stop.opacity)
		} else {
			c := stop.color
			number(float64((c>>16)&0xFF) / 255.0)
			number(float64((c>>8)&0xFF) / 255.0)
			number(float64(c&0xFF) / 255.0)
		}
		buf = append(buf, "] "...)
	}
	if len(coords) == 4 {
		buf = append(buf, "/ShadingType 2 "...)
	} else {
		buf = append(buf, "/ShadingType 3 "...)
	}
	if opacity {
		buf = append(buf, "/ColorSpace /DeviceGray /Coords [ "...)
	} else {
		buf = append(buf, "/ColorSpace /DeviceRGB /Coords [ "...)
	}
	for _, v := range coords {
		number(v)
	}
	buf = append(buf, "] /Domain [ "...)
	number(t0)
	number(t1)
	buf = append(buf, "] /Function << /FunctionType 3 /Domain [ "...)
	number(t0)
	number(t1)
	buf = append(buf, "] /Functions [ "...)
	for _, p := range pieces {
		buf = append(buf, "<< /FunctionType 2 /Domain [ 0 1 ] /C0 "...)
		value(p.s0)
		buf = append(buf, "/C1 "...)
		value(p.s1)
		buf = append(buf, "/N 1 >> "...)
	}
	buf = append(buf, "] /Bounds [ "...)
	for i := 1; i < len(pieces); i++ {
		number(pieces[i].from)
	}
	buf = append(buf, "] /Encode [ "...)
	for range pieces {
		buf = append(buf, "0 1 "...)
	}
	buf = append(buf, "] >> /Extend [ true true ]"...)
	return string(buf)
}

// svgBounds returns the bounding box of the shape of the operations: of its
// points and of the farthest reach of its curves, not of their control points.
func svgBounds(operations []*svgPathOp) (x0, y0, x1, y1 float64, ok bool) {
	x0, y0 = math.Inf(1), math.Inf(1)
	x1, y1 = math.Inf(-1), math.Inf(-1)
	add := func(x, y float64) {
		x0, y0 = math.Min(x0, x), math.Min(y0, y)
		x1, y1 = math.Max(x1, x), math.Max(y1, y)
	}
	var px, py float64
	for _, op := range operations {
		switch op.cmd {
		case 'M', 'L':
			add(float64(op.x), float64(op.y))
		case 'C':
			ax, bx := svgCubicReach(px, float64(op.x1), float64(op.x2), float64(op.x))
			ay, by := svgCubicReach(py, float64(op.y1), float64(op.y2), float64(op.y))
			add(ax, ay)
			add(bx, by)
		default:
			continue
		}
		px, py = float64(op.x), float64(op.y)
	}
	return x0, y0, x1, y1, x0 <= x1 && y0 <= y1
}

// svgCubicReach returns the least and the greatest value of a cubic Bézier of
// the four values, at its ends and where its derivative is zero.
func svgCubicReach(p0, p1, p2, p3 float64) (float64, float64) {
	lo, hi := math.Min(p0, p3), math.Max(p0, p3)
	at := func(t float64) {
		u := 1.0 - t
		v := float64(float64(u*u)*float64(u*p0)) + float64(float64(3.0*u)*float64(u*float64(t*p1))) +
			float64(float64(3.0*u)*float64(t*float64(t*p2))) + float64(float64(t*t)*float64(t*p3))
		lo, hi = math.Min(lo, v), math.Max(hi, v)
	}
	// The derivative over 3: a t² + b t + c
	a := -p0 + float64(3.0*p1) - float64(3.0*p2) + p3
	b := float64(2.0*p0) - float64(4.0*p1) + float64(2.0*p2)
	c := p1 - p0
	if math.Abs(a) < 1e-12 {
		if b != 0.0 {
			if t := -c / b; t > 0.0 && t < 1.0 {
				at(t)
			}
		}
		return lo, hi
	}
	d := float64(b*b) - float64(float64(4.0*a)*c)
	if d < 0.0 {
		return lo, hi
	}
	s := math.Sqrt(d)
	for _, t := range []float64{(-b + s) / float64(2.0*a), (-b - s) / float64(2.0*a)} {
		if t > 0.0 && t < 1.0 {
			at(t)
		}
	}
	return lo, hi
}

// svgCorners returns the points of the operations, their control points too,
// moved by the matrix: a hull of the shape, for how far a gradient goes.
func svgCorners(operations []*svgPathOp, reach float64, m [6]float64) [][2]float64 {
	points := make([][2]float64, 0, len(operations)*3)
	point := func(x, y float64) {
		points = append(points, [2]float64{
			float64(m[0]*x) + float64(m[2]*y) + m[4],
			float64(m[1]*x) + float64(m[3]*y) + m[5]})
	}
	add := func(x, y float32) {
		if reach == 0.0 {
			point(float64(x), float64(y))
			return
		}
		point(float64(x)-reach, float64(y)-reach)
		point(float64(x)+reach, float64(y)-reach)
		point(float64(x)-reach, float64(y)+reach)
		point(float64(x)+reach, float64(y)+reach)
	}
	for _, op := range operations {
		switch op.cmd {
		case 'C':
			add(op.x1, op.y1)
			add(op.x2, op.y2)
			add(op.x, op.y)
		case 'M', 'L':
			add(op.x, op.y)
		}
	}
	return points
}

// svgInverse returns the inverse of a matrix, or false for one that flattens.
func svgInverse(m [6]float64) ([6]float64, bool) {
	det := float64(m[0]*m[3]) - float64(m[1]*m[2])
	if det == 0.0 {
		return svgIdentity, false
	}
	a, b, c, d := m[3]/det, -m[1]/det, -m[2]/det, m[0]/det
	return [6]float64{a, b, c, d,
		-(float64(a*m[4]) + float64(c*m[5])), -(float64(b*m[4]) + float64(d*m[5]))}, true
}
