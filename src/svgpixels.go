// svgpixels.go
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
	"github.com/edragoev1/pdfjet/v9/src/internal/decompressor"
	"github.com/edragoev1/pdfjet/v9/src/internal/device"
	"github.com/edragoev1/pdfjet/v9/src/internal/imagetype"
	"github.com/edragoev1/pdfjet/v9/src/xmlparser"
)

// A filter whose steps svgFilter.layers cannot say exactly is drawn as pixels,
// each step from those of the steps before it, as the Filter Effects Module of
// the W3C defines it, and what comes out is a picture.

// svgPixelStep is what a step of a filter needs to be drawn as pixels, besides
// what an svgFilterStep has.
type svgPixelStep struct {
	box      [4]string // Its x, y, width and height, "" for one not given
	given    bool      // One of them is
	fontSize float32   // Of the element, when one of them is in its units
	region   *svgFilter
	matrix   *[20]float64     // Of feColorMatrix
	transfer *[4]*svgTransfer // Of feComponentTransfer, nil for a channel that stays
	convolve *svgConvolution
	image    *svgFilterImage
	noise    *svgTurbulence
	light    *svgLight
	scale    float64 // Of feDisplacementMap
	channels [2]int  // Its xChannelSelector and yChannelSelector, 0 the alpha
}

// svgTransfer is a function of an feComponentTransfer.
type svgTransfer struct {
	table  []uint16 // Its values for each of the levels, once they are asked for
	kind   byte     // 't' for a table, 'd' for a discrete one, 'l' for a line and 'g' for a gamma
	values []float64
	a, b   float64 // The slope and the intercept, or the amplitude and the offset
	power  float64
}

// svgTransferLevels is how many values of a channel a function is worked out for.
const svgTransferLevels = 4096

// of returns the value of the function, from 0 to 1.
func (f *svgTransfer) of(c float64) float64 {
	value := c
	switch f.kind {
	case 't':
		at := float64(c * float64(len(f.values)-1))
		k := min(int(at), len(f.values)-1)
		next := min(k+1, len(f.values)-1)
		value = f.values[k] + float64((at-float64(k))*(f.values[next]-f.values[k]))
	case 'd':
		value = f.values[min(int(float64(c*float64(len(f.values)))), len(f.values)-1)]
	case 'l':
		value = float64(f.a*c) + f.b
	case 'g':
		value = float64(f.a*math.Pow(c, f.power)) + f.b
	}
	if math.IsNaN(value) {
		return 0.0
	}
	return math.Max(0.0, math.Min(1.0, value))
}

// levels returns the values of the function for each of the levels, worked out once.
func (f *svgTransfer) levels() []uint16 {
	if f.table != nil {
		return f.table
	}
	levels := make([]uint16, svgTransferLevels)
	for i := range levels {
		levels[i] = uint16(svgFixed(f.of(float64(i) / (svgTransferLevels - 1))))
	}
	f.table = levels
	return levels
}

// svgConvolution is what an feConvolveMatrix does.
type svgConvolution struct {
	columns, rows    int
	targetX, targetY int
	kernel           []float64 // Divided already, and turned around as it is used
	bias             float64
	edge             string
	keepsAlpha       bool
}

// svgMaxKernel is the most numbers of the kernelMatrix of an feConvolveMatrix.
const svgMaxKernel = 1024

// svgFilterImage is what an feImage draws: a picture or an element.
type svgFilterImage struct {
	picture *ImageData
	aspect  string
	tile    *svgTile
	size    [2]float64 // Of a tile that is a file of its own, fitted in the box as a picture is
}

// svgNumberOf reads an attribute that is a number, or returns the one given.
func svgNumberOf(node *xmlparser.XMLNode, name string, given float64) float64 {
	value, err := parseSVGFloat(strings.TrimSpace(svgShort(svgAttribute(node, name))), 64)
	if err != nil || !(math.Abs(value) <= 1e6) {
		return given
	}
	return value
}

// readPixelStep reads the rest of a primitive of a filter.
func (r *svgReader) readPixelStep(node *xmlparser.XMLNode, step *svgFilterStep) (*svgPixelStep, error) {
	p := new(svgPixelStep)
	for i, name := range [4]string{"x", "y", "width", "height"} {
		p.box[i] = strings.TrimSpace(svgShort(svgAttribute(node, name)))
		p.given = p.given || p.box[i] != ""
	}
	var err error
	if p.fontSize, err = r.fontSizeOf(node, p.box[:]...); err != nil {
		return nil, err
	}
	switch step.name {
	case "feColorMatrix":
		p.matrix = step.matrix
		if strings.TrimSpace(svgAttribute(node, "type")) == "luminanceToAlpha" {
			p.matrix = &[20]float64{15: 0.2125, 16: 0.7154, 17: 0.0721}
		}
	case "feComponentTransfer":
		p.transfer = new([4]*svgTransfer)
		for _, child := range node.Children() {
			channel := strings.Index("ARGB", strings.TrimPrefix(child.LocalName(), "feFunc"))
			if channel >= 0 && len(child.LocalName()) == 7 {
				p.transfer[channel] = svgTransferOf(child)
			}
		}
	case "feConvolveMatrix":
		p.convolve = svgConvolutionOf(node)
	case "feTurbulence":
		p.noise = newSVGTurbulence(node)
	case "feDisplacementMap":
		p.scale = svgNumberOf(node, "scale", 0.0)
		for i, name := range [2]string{"xChannelSelector", "yChannelSelector"} {
			p.channels[i] = max(0, strings.Index("ARGB", svgOneLetter(svgAttribute(node, name))))
		}
	case "feDiffuseLighting", "feSpecularLighting":
		var err error
		if p.light, err = r.readLight(node); err != nil {
			return nil, err
		}
	case "feImage":
		p.image = &svgFilterImage{aspect: strings.TrimSpace(svgShort(svgAttribute(node, "preserveAspectRatio")))}
		if target := r.ids[svgHref(node)]; target != nil {
			tile, err := r.readFilterImage(target)
			if err != nil {
				return nil, err
			}
			p.image.tile = tile
		} else if href := svgHrefValue(node); svgIsSVG(href) {
			var err error
			if p.image.tile, p.image.size, err = r.readFilterFile(node, href); err != nil {
				return nil, err
			}
		} else {
			data, err := r.readPicture(href, true)
			if err != nil {
				return nil, err
			}
			p.image.picture = data
		}
	}
	return p, nil
}

// svgOneLetter returns the letter, or A for what is not one.
func svgOneLetter(value string) string {
	value = strings.TrimSpace(svgShort(value))
	if len(value) != 1 {
		return "A"
	}
	return value
}

// readFilterImage reads what an element that an feImage names draws, in its own
// user space.
func (r *svgReader) readFilterImage(node *xmlparser.XMLNode) (*svgTile, error) {
	defer r.rules.setCopied(r.rules.setCopied(nil))
	if r.reusing[node] || r.drawing[node] || len(r.stack) == 0 {
		return nil, nil
	}
	around := newSVGState()
	base := &around
	if elements := r.rules.withAncestors(node); len(elements) > 1 {
		var err error
		if base, err = r.inherited(elements[len(elements)-2]); err != nil {
			return nil, err
		}
	}
	state := *base
	last := r.stack[len(r.stack)-1]
	state.paints, state.gradients, state.patterns = last.paints, last.gradients, last.patterns
	state.viewport = r.stack[0].viewport
	if len(r.stack) > 1 {
		state.viewport = r.stack[1].viewport
	}
	state.hidden = false
	state.opacity = 1.0
	state.matrix = svgIdentity
	state.clips, state.choices = nil, nil
	image := r.image
	before := len(image.paths)
	outer, unpainted := r.blended, r.unpainted
	r.blended = false
	r.stack = append(r.stack, state)
	r.reusing[node] = true
	err := r.draw(node, true)
	r.unpainted = unpainted // Not of the element that has the filter
	delete(r.reusing, node)
	r.stack = r.stack[:len(r.stack)-1]
	r.blended = outer
	if err != nil {
		return nil, err
	}
	tile := &svgTile{paths: slices.Clone(image.paths[before:]), matrix: svgIdentity}
	image.paths = image.paths[:before]
	image.clipShapes = append(image.clipShapes, tile.paths...)
	image.tiles = append(image.tiles, tile)
	return tile, nil
}

// readFilterFile reads what the SVG file that an feImage names draws, and its size.
func (r *svgReader) readFilterFile(node *xmlparser.XMLNode, href string) (*svgTile, [2]float64, error) {
	file := r.fileOf(node, href)
	size := file.natural
	if file.reader == nil || !(size[0] > 0.0 && size[1] > 0.0) || len(r.stack) == 0 {
		return nil, size, nil
	}
	state := newSVGState()
	state.viewport = size
	image := r.image
	before := len(image.paths)
	blended, unpainted := r.blended, r.unpainted
	err := r.addEmbedded(&state, map[string]string{}, file)
	r.blended, r.unpainted = blended, unpainted
	if err != nil {
		return nil, size, err
	}
	tile := &svgTile{paths: slices.Clone(image.paths[before:]), matrix: svgIdentity}
	image.paths = image.paths[:before]
	image.clipShapes = append(image.clipShapes, tile.paths...)
	image.tiles = append(image.tiles, tile)
	return tile, size, nil
}

// svgTransferOf reads a function of an feComponentTransfer, or returns nil for
// one that changes nothing.
func svgTransferOf(node *xmlparser.XMLNode) *svgTransfer {
	switch strings.TrimSpace(svgAttribute(node, "type")) {
	case "linear":
		return &svgTransfer{kind: 'l', a: svgNumberOf(node, "slope", 1.0), b: svgNumberOf(node, "intercept", 0.0)}
	case "gamma":
		return &svgTransfer{kind: 'g', a: svgNumberOf(node, "amplitude", 1.0), b: svgNumberOf(node, "offset", 0.0),
			power: svgNumberOf(node, "exponent", 1.0)}
	case "table", "discrete":
		values, err := parseSVGNumbers(svgShort(svgAttribute(node, "tableValues")))
		if err != nil || len(values) == 0 {
			return nil
		}
		return &svgTransfer{kind: strings.TrimSpace(svgAttribute(node, "type"))[0], values: values}
	}
	return nil
}

// svgConvolutionOf reads an feConvolveMatrix, or returns nil for one that is an
// error, which draws nothing.
func svgConvolutionOf(node *xmlparser.XMLNode) *svgConvolution {
	order := []float64{3, 3}
	if value := svgShort(svgAttribute(node, "order")); value != "" {
		numbers, err := parseSVGNumbers(value)
		if err != nil || len(numbers) == 0 || len(numbers) > 2 {
			return nil
		}
		order[0], order[1] = numbers[0], numbers[len(numbers)-1]
	}
	for _, v := range order {
		if !(v >= 1.0 && v <= svgMaxKernel) || v != math.Floor(v) {
			return nil
		}
	}
	c := &svgConvolution{columns: int(order[0]), rows: int(order[1]),
		edge: strings.TrimSpace(svgAttribute(node, "edgeMode")), bias: svgNumberOf(node, "bias", 0.0),
		keepsAlpha: strings.TrimSpace(svgAttribute(node, "preserveAlpha")) == "true"}
	if c.columns*c.rows > svgMaxKernel || len(svgAttribute(node, "kernelMatrix")) > 40*svgMaxKernel {
		return nil
	}
	kernel, err := parseSVGNumbers(svgAttribute(node, "kernelMatrix"))
	if err != nil || len(kernel) != c.columns*c.rows {
		return nil
	}
	divisor := svgNumberOf(node, "divisor", 0.0)
	if divisor == 0.0 {
		for _, v := range kernel {
			divisor += v
		}
		if divisor == 0.0 {
			divisor = 1.0
		}
	}
	for i := range kernel {
		kernel[i] /= divisor
		if !(math.Abs(kernel[i]) < 1e12) {
			return nil
		}
	}
	c.kernel = kernel
	x, y := svgNumberOf(node, "targetX", math.Floor(order[0]/2.0)), svgNumberOf(node, "targetY", math.Floor(order[1]/2.0))
	if !(x >= 0.0 && x < order[0] && y >= 0.0 && y < order[1]) || x != math.Floor(x) || y != math.Floor(y) {
		return nil
	}
	c.targetX, c.targetY = int(x), int(y)
	return c
}

// svgStepPixels is what a step draws: its pixels, in linear RGB or in sRGB, and the
// box they are in, in the user space of the element.
type svgStepPixels struct {
	plane  *svgDrawnPlane
	linear bool
	box    svgBox
	whole  svgBox // Before the region of the filter cuts it
}

// svgPixelFilter draws a filter as pixels.
type svgPixelFilter struct {
	all     *svgDrawnPlane // The element, with what is outside the region of the filter
	extent  svgBox         // Of the element, with its strokes
	raster  *svgRaster
	element *svgElementFilter
	paths   []*svgPath
	matrix  [6]float64 // From the user space of the element to the pixels
	inverse [6]float64
	across  [2]float64 // The pixels in a unit across, of a blur and the like
	bounds  svgBox     // The bounding box of the element
	region  svgBox
	results []*svgStepPixels
	last    []int // The last step that needs each of the results
	source  *svgDrawnPlane
}

// reach returns how much wider than the element what the filter draws can be, on
// each side, in the user space, or infinity for one that fills its region.
func (filter *svgFilter) reach(width, height float64) (x, y float64) {
	scaleX, scaleY := 1.0, 1.0
	if filter.inBox {
		scaleX, scaleY = width, height
	}
	for i := range filter.steps {
		step := &filter.steps[i]
		dx, dy := math.Abs(float64(step.x*scaleX)), math.Abs(float64(step.y*scaleY))
		switch step.name {
		case "feOffset", "feMorphology":
			x, y = x+dx, y+dy
		case "feGaussianBlur":
			x, y = x+float64(3.0*dx), y+float64(3.0*dy)
		case "feDropShadow":
			x += dx + float64(3.0*step.k[0]*scaleX)
			y += dy + float64(3.0*step.k[1]*scaleY)
		case "feMerge", "feBlend":
		case "feComposite":
			if step.operator == "arithmetic" && step.k[3] != 0.0 {
				return math.Inf(1), math.Inf(1)
			}
		case "feColorMatrix":
			if step.matrix == nil || step.matrix[19] != 0.0 {
				return math.Inf(1), math.Inf(1)
			}
		default:
			return math.Inf(1), math.Inf(1)
		}
	}
	return x, y
}

// filtered returns what the filter of the path draws of the paths, in sRGB, or
// nil for nothing. The bounds are the bounding box of the element, and the region
// that of the filter, in its user space.
func (r *svgRaster) filtered(element *svgElementFilter, paths []*svgPath, bounds, region svgBox) *svgDrawnPlane {
	filter := element.filter
	source := svgBox{math.Inf(-1), math.Inf(-1), math.Inf(1), math.Inf(1)}
	if toElement, ok := svgFiniteInverse(element.matrix); ok {
		source = r.image.extent(paths, toElement, true)
	}
	f := &svgPixelFilter{raster: r, extent: source, element: element, paths: paths, bounds: bounds, region: region,
		matrix: svgMultiply(r.matrix, element.matrix), results: make([]*svgStepPixels, len(filter.steps)),
		last: make([]int, len(filter.steps))}
	var ok bool
	if f.inverse, ok = svgFiniteInverse(f.matrix); !ok {
		return nil
	}
	m := f.matrix
	f.across = [2]float64{svgDistance(m[0], m[1]), svgDistance(m[2], m[3])}
	if math.Abs(m[1]) > math.Abs(m[0]) { // Turned on its side
		f.across[0], f.across[1] = f.across[1], f.across[0]
	}
	for i := range filter.steps {
		for _, input := range filter.steps[i].inputs {
			if input >= 0 {
				f.last[input] = i
			}
		}
	}
	for i := range filter.steps {
		f.results[i] = f.step(i)
		if r.spent || r.unread {
			return nil
		}
		for k := range f.results[:i] {
			if f.last[k] <= i {
				f.results[k] = nil // Its pixels are not needed
			}
		}
	}
	result := f.results[len(f.results)-1]
	drawn := f.in(result.plane, result.linear, false)
	f.cut(drawn, region)
	if len(element.recolor) > 0 && !r.spent {
		r.recolor(drawn, element.recolor)
	}
	return drawn
}

// recolor changes the colors of the plane by the steps.
func (r *svgRaster) recolor(plane *svgDrawnPlane, steps []*svgColorStep) {
	if len(plane.channels) < 4 || !r.spend(24*int64(len(steps))*int64(len(plane.channels[0]))) {
		return
	}
	known, made := int32(-1), int32(0)
	for i, alpha := range plane.channels[0] {
		if alpha == 0 {
			continue
		}
		c := int32(0)
		for k := 1; k < 4; k++ {
			c = c<<8 | int32(min(255, (int64(plane.channels[k][i])*255+int64(alpha)/2)/int64(alpha)))
		}
		if c != known {
			known, made = c, svgRecolored(steps, c)
		}
		for k := 1; k < 4; k++ {
			plane.channels[k][i] = uint16(svgTimes(int(made>>(24-8*k)&0xFF)*257, int(alpha)))
		}
	}
}

// in returns the plane in linear RGB or in sRGB, itself when it is.
func (f *svgPixelFilter) in(plane *svgDrawnPlane, linear, wanted bool) *svgDrawnPlane {
	if linear == wanted {
		return plane
	}
	copied := f.copied(plane)
	if !f.raster.spent {
		svgConvert(copied, wanted)
	}
	return copied
}

// copied returns a copy of the plane.
func (f *svgPixelFilter) copied(plane *svgDrawnPlane) *svgDrawnPlane {
	copied := f.raster.newPlane(true)
	for k, channel := range plane.channels {
		copy(copied.channels[k], channel)
	}
	return copied
}

// input returns the pixels of an input of a step, in linear RGB or in sRGB,
// which are not changed; whole is for the element with what is outside the region.
func (f *svgPixelFilter) input(input int, linear, whole bool) *svgDrawnPlane {
	switch input {
	case svgSourceGraphic, svgSourceAlpha:
		if f.source == nil {
			f.source = f.raster.newPlane(true)
			f.raster.draw(f.source, f.paths)
			f.all = f.source // With what is outside the region, for the steps that move it
			if !f.region.contains(f.extent) {
				f.source = f.copied(f.all)
				f.cut(f.source, f.region)
			}
		}
		source := f.source
		if whole {
			source = f.all
		}
		if input == svgSourceGraphic {
			return f.in(source, false, linear)
		}
		shape := f.raster.newPlane(true)
		copy(shape.channels[0], source.channels[0])
		return shape
	case svgNoSource:
		return f.raster.newPlane(true)
	}
	return f.in(f.results[input].plane, f.results[input].linear, linear)
}

// boxOf returns the subregion of the step: as given, or around those of its
// inputs, or the region of the filter; and the same before the region cuts it.
func (f *svgPixelFilter) boxOf(step *svgFilterStep) (box, whole svgBox) {
	uncut := svgNoBox()
	filter := f.element.filter
	region := f.region
	if step.pixels.region != nil { // One of several filters
		filter = step.pixels.region
		if own, ok := filter.regionOf(f.element, f.bounds); ok {
			region = region.within(own)
		}
	}
	if step.pixels.region == nil && f.element.filter.unbounded {
		return region, region // A function has none of its own
	}
	box = svgNoBox()
	if len(step.inputs) == 0 || step.name == "feTile" {
		box = region
	}
	for _, input := range step.inputs {
		if input < 0 {
			box, uncut = region, region
		} else if step.name != "feTile" {
			box, uncut = box.with(f.results[input].box), uncut.with(f.results[input].whole)
		}
	}
	if !step.pixels.given {
		if uncut.isEmpty() {
			uncut = box
		}
		return box.within(region), uncut
	}
	view := f.element.viewport
	size := [2]float64{f.bounds[2] - f.bounds[0], f.bounds[3] - f.bounds[1]}
	around := box // What is not given is as it is without the others
	if around.isEmpty() {
		around = region
	}
	given := around
	for i, value := range step.pixels.box {
		if value == "" {
			if i < 2 {
				given[i] = around[i]
			} else {
				given[i] = around[i] - around[i-2]
			}
			continue
		}
		k := i & 1
		if filter.inBox {
			given[i] = float64(svgFraction(value, 0.0) * size[k])
			if i < 2 {
				given[i] += f.bounds[k]
			}
		} else {
			given[i] = svgViewportLength(value, view[k], 0.0, step.pixels.fontSize)
		}
	}
	if !(given[2] > 0.0 && given[3] > 0.0) {
		return svgNoBox(), svgNoBox()
	}
	whole = svgBox{given[0], given[1], given[0] + given[2], given[1] + given[3]}
	return whole.within(region), whole
}

// cut leaves of the plane what is in the box.
func (f *svgPixelFilter) cut(plane *svgDrawnPlane, box svgBox) {
	r := f.raster
	all := svgBox{0.0, 0.0, float64(r.width), float64(r.height)}
	pixels := box.around(f.matrix)
	upright := f.matrix[1] == 0.0 && f.matrix[2] == 0.0
	if upright && pixels[0] <= all[0]+0.01 && pixels[1] <= all[1]+0.01 &&
		pixels[2] >= all[2]-0.01 && pixels[3] >= all[3]-0.01 {
		return
	}
	var cover []uint16
	var at [4]int
	if !box.isEmpty() {
		cover, at = r.coverage(r.polygons(box.operations(f.matrix), svgInverseOf(r.matrix)), false)
	}
	if r.spent || !r.spend(int64(r.width*r.height)) {
		return
	}
	for y := 0; y < r.height; y++ {
		for x := 0; x < r.width; x++ {
			inside := 0
			if cover != nil && x >= at[0] && x < at[0]+at[2] && y >= at[1] && y < at[1]+at[3] {
				inside = int(cover[(y-at[1])*at[2]+x-at[0]])
			}
			if inside == svgOne {
				continue
			}
			for _, channel := range plane.channels {
				channel[y*r.width+x] = uint16(svgTimes(int(channel[y*r.width+x]), inside))
			}
		}
	}
}

// svgInverseOf returns the inverse of a matrix that has one.
func svgInverseOf(m [6]float64) [6]float64 {
	inverse, _ := svgFiniteInverse(m)
	return inverse
}

// svgMovesSource are the steps that bring what is outside the region into it, as in a
// browser, when their input is the element.
var svgMovesSource = map[string]bool{"feOffset": true, "feGaussianBlur": true, "feMorphology": true, "feDropShadow": true}

// pixelOf returns the pixel of a point of the user space.
func (f *svgPixelFilter) pixelOf(x, y float64) (px, py float64) {
	m := &f.matrix
	return float64(m[0]*x) + float64(m[2]*y) + m[4], float64(m[1]*x) + float64(m[3]*y) + m[5]
}

// pointOf returns the point of the user space of the middle of a pixel.
func (f *svgPixelFilter) pointOf(px, py int) (x, y float64) {
	m := &f.inverse
	dx, dy := float64(px)+0.5, float64(py)+0.5
	return float64(m[0]*dx) + float64(m[2]*dy) + m[4], float64(m[1]*dx) + float64(m[3]*dy) + m[5]
}

// step draws a step of the filter.
func (f *svgPixelFilter) step(i int) *svgStepPixels {
	r := f.raster
	filter := f.element.filter
	step := &filter.steps[i]
	box, whole := f.boxOf(step)
	result := &svgStepPixels{linear: step.linear, box: box, whole: whole}
	scaleX, scaleY := 1.0, 1.0
	if filter.inBox || step.pixels.region != nil && step.pixels.region.inBox {
		scaleX, scaleY = f.bounds[2]-f.bounds[0], f.bounds[3]-f.bounds[1]
	}
	x, y := float64(step.x*scaleX), float64(step.y*scaleY)
	var in, in2 *svgDrawnPlane
	if len(step.inputs) > 0 && step.name != "feMerge" {
		in = f.input(step.inputs[0], step.linear, svgMovesSource[step.name])
	}
	if len(step.inputs) > 1 && step.name != "feMerge" {
		in2 = f.input(step.inputs[1], step.linear, false)
	}
	out := r.newPlane(true)
	result.plane = out
	size := r.width * r.height
	if r.spent || r.unread || !r.spend(int64(8*size)) {
		return result
	}
	m := &f.matrix
	switch step.name {
	case "feFlood":
		f.flood(out, step.color, step.alpha, step.linear)
	case "feOffset":
		svgShift(out, in, r.width, r.height, float64(m[0]*x)+float64(m[2]*y), float64(m[1]*x)+float64(m[3]*y))
	case "feGaussianBlur":
		f.blurred(out, in, x, y)
	case "feDropShadow":
		shape := r.newPlane(true)
		copy(shape.channels[0], in.channels[0])
		r.blur(shape.channels[0], float64(step.k[0]*scaleX*f.across[0]), float64(step.k[1]*scaleY*f.across[1]))
		moved := r.newPlane(true)
		if r.spent {
			return result
		}
		svgShift(moved, shape, r.width, r.height, float64(m[0]*x)+float64(m[2]*y), float64(m[1]*x)+float64(m[3]*y))
		f.flood(out, step.color, step.alpha, step.linear)
		svgKeep(out, moved.channels[0])
		svgOver(out, in)
	case "feMorphology":
		for k, channel := range in.channels {
			copy(out.channels[k], channel)
			if x > 0.0 || y > 0.0 {
				r.spread(out.channels[k], float64(x*f.across[0]), float64(y*f.across[1]), step.operator != "dilate")
			}
		}
	case "feMerge":
		for _, input := range step.inputs {
			if layer := f.input(input, step.linear, false); r.spend(8*int64(size)) && !r.unread {
				svgOver(out, layer)
			}
		}
	case "feBlend":
		svgBlendPlanes(out, in, in2, step.blend)
	case "feComposite":
		svgCompositePlanes(out, in, in2, step)
	case "feColorMatrix":
		f.colorMatrix(out, in, step.pixels.matrix)
	case "feComponentTransfer":
		f.transfer(out, in, step.pixels.transfer)
	case "feConvolveMatrix":
		f.convolve(out, in, step.pixels.convolve)
	case "feDisplacementMap":
		scale := float64(step.pixels.scale * math.Sqrt(math.Abs(float64(scaleX*scaleY))))
		f.displace(out, in, in2, scale, step.pixels.channels)
	case "feTile":
		if input := step.inputs[0]; input >= 0 {
			f.tile(out, in, f.results[input].whole)
		} else {
			f.tile(out, in, f.region)
		}
	case "feImage":
		f.image(out, step.pixels.image, whole)
		if step.linear && !r.spent && !r.unread {
			svgConvert(out, true)
		}
	case "feTurbulence":
		f.turbulence(out, step.pixels.noise, box)
	case "feDiffuseLighting", "feSpecularLighting":
		f.lighting(out, in, step)
	default:
		for k, channel := range out.channels {
			if in != nil {
				copy(channel, in.channels[k])
			}
		}
	}
	if !r.spent {
		f.cut(out, box)
	}
	return result
}

// flood fills the plane with the color.
func (f *svgPixelFilter) flood(out *svgDrawnPlane, c int32, alpha float64, linear bool) {
	a := svgFixed(alpha)
	values := [4]uint16{uint16(a)}
	for k := 1; k < 4; k++ {
		value := int(c >> (24 - 8*k) & 0xFF)
		if linear {
			value = svgLinearized[value]
		} else {
			value *= 257
		}
		values[k] = uint16(svgTimes(value, a))
	}
	for k, channel := range out.channels {
		for i := range channel {
			channel[i] = values[k]
		}
	}
}

// blurred blurs the input.
func (f *svgPixelFilter) blurred(out, in *svgDrawnPlane, x, y float64) {
	for k, channel := range in.channels {
		copy(out.channels[k], channel)
		f.raster.blur(out.channels[k], float64(x*f.across[0]), float64(y*f.across[1]))
	}
}

// svgKeep leaves of the plane what the coverage has.
func svgKeep(plane *svgDrawnPlane, cover []uint16) {
	for _, channel := range plane.channels {
		for i, value := range channel {
			channel[i] = uint16(svgTimes(int(value), int(cover[i])))
		}
	}
}

// svgOver draws the layer over what is in the plane.
func svgOver(plane, layer *svgDrawnPlane) {
	for i, alpha := range layer.channels[0] {
		if alpha == 0 {
			continue
		}
		rest := svgOne - int(alpha)
		for k, channel := range plane.channels {
			channel[i] = uint16(min(svgOne, svgTimes(int(channel[i]), rest)+int(layer.channels[k][i])))
		}
	}
}

// svgCompositePlanes puts the two inputs of an feComposite together.
func svgCompositePlanes(out, in, in2 *svgDrawnPlane, step *svgFilterStep) {
	if step.operator == "arithmetic" {
		k := step.k
		for i := range out.channels[0] {
			for n := range out.channels {
				a, b := float64(in.channels[n][i])/svgOne, float64(in2.channels[n][i])/svgOne
				value := float64(float64(k[0]*a)*b) + float64(k[1]*a) + float64(k[2]*b) + k[3]
				out.channels[n][i] = uint16(svgFixed(value))
				if n > 0 {
					out.channels[n][i] = min(out.channels[n][i], out.channels[0][i])
				}
			}
		}
		return
	}
	for i := range out.channels[0] {
		a, b := int(in.channels[0][i]), int(in2.channels[0][i])
		fa, fb := svgOne, svgOne-a
		switch step.operator {
		case "in":
			fa, fb = b, 0
		case "out":
			fa, fb = svgOne-b, 0
		case "atop":
			fa = b
		case "xor":
			fa = svgOne - b
		case "lighter":
			fb = svgOne
		}
		for n := range out.channels {
			out.channels[n][i] = uint16(min(svgOne,
				svgTimes(int(in.channels[n][i]), fa)+svgTimes(int(in2.channels[n][i]), fb)))
		}
	}
}

// svgBlendPlanes blends the first input with the second, under it.
func svgBlendPlanes(out, in, in2 *svgDrawnPlane, mode blendmode.BlendMode) {
	for i := range out.channels[0] {
		a, b := int(in.channels[0][i]), int(in2.channels[0][i])
		if a == 0 || b == 0 || mode == "" {
			for n := range out.channels {
				out.channels[n][i] = uint16(min(svgOne, int(in.channels[n][i])+svgTimes(int(in2.channels[n][i]), svgOne-a)))
			}
			continue
		}
		var source, backdrop [3]float64
		for n := range source {
			source[n] = math.Min(1.0, float64(in.channels[n+1][i])/float64(a))
			backdrop[n] = math.Min(1.0, float64(in2.channels[n+1][i])/float64(b))
		}
		mixed := svgBlended(mode, backdrop, source)
		out.channels[0][i] = uint16(min(svgOne, a+svgTimes(b, svgOne-a)))
		both := svgTimes(a, b)
		for n := range mixed {
			value := svgTimes(int(in.channels[n+1][i]), svgOne-b) + svgTimes(int(in2.channels[n+1][i]), svgOne-a) +
				svgTimes(svgFixed(mixed[n]), both)
			out.channels[n+1][i] = uint16(min(svgOne, value))
		}
	}
}

// svgBlended returns the color of the source blended with the backdrop, by the
// formulas of ISO 32000-1, 11.3.5.
func svgBlended(mode blendmode.BlendMode, b, s [3]float64) [3]float64 {
	var result [3]float64
	switch mode {
	case blendmode.Hue:
		return svgWithLuminosity(svgWithSaturation(s, svgSaturationOf(b)), svgLuminosityOf(b))
	case blendmode.Saturation:
		return svgWithLuminosity(svgWithSaturation(b, svgSaturationOf(s)), svgLuminosityOf(b))
	case blendmode.Color:
		return svgWithLuminosity(s, svgLuminosityOf(b))
	case blendmode.Luminosity:
		return svgWithLuminosity(b, svgLuminosityOf(s))
	}
	for i := range result {
		result[i] = svgBlendedChannel(mode, b[i], s[i])
	}
	return result
}

func svgBlendedChannel(mode blendmode.BlendMode, b, s float64) float64 {
	hard := func(b, s float64) float64 {
		if s <= 0.5 {
			return float64(b * float64(2.0*s))
		}
		s = float64(2.0*s) - 1.0
		return b + s - float64(b*s)
	}
	switch mode {
	case blendmode.Multiply:
		return float64(b * s)
	case blendmode.Screen:
		return b + s - float64(b*s)
	case blendmode.Overlay:
		return hard(s, b)
	case blendmode.Darken:
		return math.Min(b, s)
	case blendmode.Lighten:
		return math.Max(b, s)
	case blendmode.ColorDodge:
		if b == 0.0 {
			return 0.0
		} else if s >= 1.0 {
			return 1.0
		}
		return math.Min(1.0, b/(1.0-s))
	case blendmode.ColorBurn:
		if b >= 1.0 {
			return 1.0
		} else if s <= 0.0 {
			return 0.0
		}
		return 1.0 - math.Min(1.0, (1.0-b)/s)
	case blendmode.HardLight:
		return hard(b, s)
	case blendmode.SoftLight:
		if s <= 0.5 {
			return b - float64(float64((1.0-float64(2.0*s))*b)*(1.0-b))
		}
		d := math.Sqrt(b)
		if b <= 0.25 {
			d = float64((float64((float64(16.0*b)-12.0)*b) + 4.0) * b)
		}
		return b + float64((float64(2.0*s)-1.0)*(d-b))
	case blendmode.Difference:
		return math.Abs(b - s)
	case blendmode.Exclusion:
		return b + s - float64(float64(2.0*b)*s)
	}
	return s
}

func svgLuminosityOf(c [3]float64) float64 {
	return float64(0.3*c[0]) + float64(0.59*c[1]) + float64(0.11*c[2])
}

func svgSaturationOf(c [3]float64) float64 {
	return math.Max(c[0], math.Max(c[1], c[2])) - math.Min(c[0], math.Min(c[1], c[2]))
}

func svgWithLuminosity(c [3]float64, luminosity float64) [3]float64 {
	d := luminosity - svgLuminosityOf(c)
	for i := range c {
		c[i] += d
	}
	l := svgLuminosityOf(c)
	least, most := math.Min(c[0], math.Min(c[1], c[2])), math.Max(c[0], math.Max(c[1], c[2]))
	for i := range c {
		if least < 0.0 {
			c[i] = l + float64((c[i]-l)*l)/(l-least)
		}
		if most > 1.0 {
			c[i] = l + float64((c[i]-l)*(1.0-l))/(most-l)
		}
	}
	return c
}

func svgWithSaturation(c [3]float64, saturation float64) [3]float64 {
	least, all := math.Min(c[0], math.Min(c[1], c[2])), svgSaturationOf(c)
	for i := range c {
		if all > 0.0 {
			c[i] = float64((c[i]-least)*saturation) / all
		} else {
			c[i] = 0.0
		}
	}
	return c
}

// colorMatrix changes the pixels by the matrix, which goes by the colors not
// times the alpha, or leaves them as they are for none.
func (f *svgPixelFilter) colorMatrix(out, in *svgDrawnPlane, m *[20]float64) {
	if m == nil {
		m = &[20]float64{0: 1, 6: 1, 12: 1, 18: 1}
	}
	var from, to [4]float64
	for i, alpha := range in.channels[0] {
		from = [4]float64{0, 0, 0, float64(alpha) / svgOne}
		if alpha > 0 {
			for k := 0; k < 3; k++ {
				from[k] = math.Min(1.0, float64(in.channels[k+1][i])/float64(alpha))
			}
		}
		for row := range to {
			to[row] = float64(m[5*row]*from[0]) + float64(m[5*row+1]*from[1]) + float64(m[5*row+2]*from[2]) +
				float64(m[5*row+3]*from[3]) + m[5*row+4]
		}
		a := svgFixed(to[3])
		out.channels[0][i] = uint16(a)
		if a > 0 {
			for k := 0; k < 3; k++ {
				out.channels[k+1][i] = uint16(svgTimes(svgFixed(to[k]), a))
			}
		}
	}
}

// transfer changes each channel by its function.
func (f *svgPixelFilter) transfer(out, in *svgDrawnPlane, functions *[4]*svgTransfer) {
	var levels [4][]uint16
	for k, function := range functions {
		if function != nil {
			levels[k] = function.levels()
		}
	}
	level := func(k, value int) int {
		if levels[k] == nil {
			return value
		}
		return int(levels[k][(value*(svgTransferLevels-1)+svgOne/2)/svgOne])
	}
	for i, alpha := range in.channels[0] {
		a := level(0, int(alpha))
		out.channels[0][i] = uint16(a)
		if a == 0 {
			continue
		}
		for k := 1; k < 4; k++ {
			value := 0
			if alpha > 0 {
				value = int(min(svgOne, (int64(in.channels[k][i])*svgOne+int64(alpha)/2)/int64(alpha)))
			}
			out.channels[k][i] = uint16(svgTimes(level(k, value), a))
		}
	}
}

// convolve sets each pixel to the sum of those around it, a pixel of the image
// apart, each times its number in the kernel.
func (f *svgPixelFilter) convolve(out, in *svgDrawnPlane, c *svgConvolution) {
	r := f.raster
	if c == nil || !r.spend(4*int64(r.width*r.height)*int64(len(c.kernel))) {
		return
	}
	// A pixel of the image in its own size apart, or one of these
	unit := float64(r.scale * r.image.scaled)
	if r.image.hasUnits {
		unit = float64(unit * svgPixel)
	}
	unit = math.Max(1.0, math.Floor(math.Min(1e6, unit)+0.5))
	moves := make([][2]int, len(c.kernel)) // Of the pixels, for each number of the kernel
	numbers := make([]float64, len(c.kernel))
	for row := 0; row < c.rows; row++ {
		for column := 0; column < c.columns; column++ {
			x, y := float64(column-c.targetX), float64(row-c.targetY)
			i := row*c.columns + column
			moves[i] = [2]int{svgWholeMove(float64(x * unit)), svgWholeMove(float64(y * unit))}
			numbers[i] = c.kernel[len(c.kernel)-1-i]
		}
	}
	for y := 0; y < r.height; y++ {
		for x := 0; x < r.width; x++ {
			var sums [4]float64
			at := y*r.width + x
			for i, move := range moves {
				px, py := x+move[0], y+move[1]
				if px < 0 || py < 0 || px >= r.width || py >= r.height {
					if c.edge == "none" {
						continue
					} else if c.edge == "wrap" {
						px, py = svgWrapped(px, r.width), svgWrapped(py, r.height)
					} else {
						px, py = max(0, min(r.width-1, px)), max(0, min(r.height-1, py))
					}
				}
				from := py*r.width + px
				for k, channel := range in.channels {
					value := float64(channel[from]) / svgOne
					if k > 0 && c.keepsAlpha && in.channels[0][from] > 0 {
						value = float64(channel[from]) / float64(in.channels[0][from])
					}
					sums[k] += float64(numbers[i] * value)
				}
			}
			alpha := float64(in.channels[0][at]) / svgOne
			bias := float64(c.bias * alpha) // None where there is nothing
			if !c.keepsAlpha {
				alpha = math.Max(0.0, math.Min(1.0, sums[0]+bias))
			}
			out.channels[0][at] = uint16(svgFixed(alpha))
			for k := 1; k < 4; k++ {
				if c.keepsAlpha {
					value := math.Max(0.0, math.Min(1.0, sums[k]+c.bias))
					out.channels[k][at] = uint16(svgFixed(float64(value * alpha)))
				} else {
					out.channels[k][at] = uint16(svgFixed(math.Min(alpha, sums[k]+bias)))
				}
			}
		}
	}
}

// svgWholeMove returns the number of pixels nearest to a move, which may be far.
func svgWholeMove(move float64) int {
	return int(math.Floor(math.Max(-1e6, math.Min(1e6, move)) + 0.5))
}

// svgWrapped returns the index in a row that goes round.
func svgWrapped(i, size int) int {
	i %= size
	if i < 0 {
		i += size
	}
	return i
}

// displace takes each pixel from where the colors of the second input say.
func (f *svgPixelFilter) displace(out, in, in2 *svgDrawnPlane, scale float64, channels [2]int) {
	r := f.raster
	m := &f.matrix
	for i := range out.channels[0] {
		var move [2]float64
		alpha := in2.channels[0][i]
		for k, channel := range channels {
			value := 0.0
			if channel == 0 {
				value = float64(alpha) / svgOne
			} else if alpha > 0 {
				value = math.Min(1.0, float64(in2.channels[channel][i])/float64(alpha))
			}
			move[k] = float64(scale * (value - 0.5))
		}
		x := i%r.width + svgWholeMove(float64(m[0]*move[0])+float64(m[2]*move[1]))
		y := i/r.width + svgWholeMove(float64(m[1]*move[0])+float64(m[3]*move[1]))
		if x < 0 || y < 0 || x >= r.width || y >= r.height {
			continue
		}
		for k := range out.channels {
			out.channels[k][i] = in.channels[k][y*r.width+x]
		}
	}
}

// tile repeats what is in the box.
func (f *svgPixelFilter) tile(out, in *svgDrawnPlane, box svgBox) {
	r := f.raster
	w, h := box[2]-box[0], box[3]-box[1]
	if !(w > 0.0 && h > 0.0) {
		return
	}
	for i := range out.channels[0] {
		x, y := f.pointOf(i%r.width, i/r.width)
		x = x - float64(math.Floor((x-box[0])/w)*w)
		y = y - float64(math.Floor((y-box[1])/h)*h)
		px, py := f.pixelOf(x, y)
		column, row := int(math.Floor(math.Max(-1.0, math.Min(1e6, px)))), int(math.Floor(math.Max(-1.0, math.Min(1e6, py))))
		if column < 0 || row < 0 || column >= r.width || row >= r.height {
			continue
		}
		for k := range out.channels {
			out.channels[k][i] = in.channels[k][row*r.width+column]
		}
	}
}

// image draws what an feImage names: a picture in its box, or an element in the
// user space.
func (f *svgPixelFilter) image(out *svgDrawnPlane, image *svgFilterImage, box svgBox) {
	r := f.raster
	if image.tile != nil {
		if box.isEmpty() {
			return
		}
		// Its user space starts at the corner of the subregion, as in a browser
		fit := [6]float64{1, 0, 0, 1, box[0], box[1]}
		if image.size[0] > 0.0 {
			sx, sy, tx, ty := svgFit([]float64{0, 0, image.size[0], image.size[1]}, box[2]-box[0], box[3]-box[1], image.aspect)
			fit = [6]float64{sx, 0, 0, sy, box[0] + tx, box[1] + ty}
		}
		m := svgMultiply(svgMultiply(f.matrix, fit), svgInverseOf(image.tile.matrix))
		drawn := *r
		drawn.matrix = m
		drawn.scale = math.Sqrt(math.Abs(float64(m[0]*m[3]) - float64(m[1]*m[2])))
		drawn.outerClips = 0
		drawn.clips = make(map[*svgPath][]uint16)
		drawn.tiles = nil
		drawn.draw(out, svgChosen(image.tile.paths))
		r.spent = r.spent || drawn.spent
		r.unread = r.unread || drawn.unread
		return
	}
	data := image.picture
	if data == nil || box.isEmpty() {
		return
	}
	across, down := float64(data.pixelWidth), float64(data.pixelHeight)
	w, h := box[2]-box[0], box[3]-box[1]
	sx, sy, tx, ty := svgFit([]float64{0, 0, across, down}, w, h, image.aspect)
	across, down = float64(across*sx), float64(down*sy)
	placed := svgMultiply(f.element.matrix, [6]float64{across, 0, 0, down, box[0] + tx, box[1] + ty})
	path := &svgPath{operations: svgBox{0.0, 0.0, 1.0, 1.0}.operations(placed), fill: color.Transparent,
		stroke: color.Transparent, fillAlpha: 1.0, picture: &svgPicture{data, placed}}
	outer := r.outerClips
	r.outerClips = 0
	r.drawPicture(out, path)
	r.outerClips = outer
}

// svgPictureSamples are the red, the green and the blue of each pixel of a
// picture, and their alpha, or nil for one that has none.
type svgPictureSamples struct {
	colors, alpha []byte
}

// samplesOf returns the pixels of a PNG, a BMP or a WebP, read once, or nil for a JPEG,
// which is not decoded, and for one that cannot be read.
func (r *svgRaster) samplesOf(data *ImageData) *svgPictureSamples {
	if samples, read := r.image.samples[data]; read {
		return samples
	}
	if r.image.samples == nil {
		r.image.samples = make(map[*ImageData]*svgPictureSamples)
	}
	r.image.samples[data] = nil
	w, h := data.pixelWidth, data.pixelHeight
	if data.imageType == imagetype.JPG || data.colorSpace == device.CMYK || !r.spend(int64(8*w*h)) {
		return nil
	}
	copied := *data
	var colors []byte
	if data.bitsPerComponent < 8 || data.palette != nil {
		colors = svgUnpacked(data)
	} else {
		recoloring := &svgRecoloring{image: r.image}
		colors = recoloring.pixels(data, &copied)
	}
	if colors == nil {
		return nil
	}
	samples := &svgPictureSamples{colors: colors}
	if copied.alpha != nil {
		alpha, exact, err := decompressor.InflateExact(copied.alpha, w*h)
		if err != nil || !exact {
			return nil
		}
		samples.alpha = alpha
	} else if data.colorKeyMask != nil {
		samples.alpha = make([]byte, w*h)
		for i := range samples.alpha {
			gray := int(colors[3*i]) * (1<<data.bitsPerComponent - 1) / 255
			if data.palette != nil || gray != data.colorKeyMask[0] {
				samples.alpha[i] = 255
			}
		}
	}
	r.image.samples[data] = samples
	return samples
}

// svgUnpacked returns the colors of a picture of a palette, or of a gray of less
// than 8 bits.
func svgUnpacked(data *ImageData) []byte {
	w, h, bits := data.pixelWidth, data.pixelHeight, data.bitsPerComponent
	row := (w*bits + 7) / 8
	filtered := 0
	if data.decodeColors != 0 {
		filtered = 1
	}
	packed, _, err := decompressor.InflateExact(data.data, h*(row+filtered))
	if err != nil || len(packed) != h*(row+filtered) {
		return nil
	}
	if filtered != 0 {
		packed = decompressor.ApplyPredictor(packed, 15, 1, bits, w)
		if len(packed) != h*row {
			return nil
		}
	}
	colors := make([]byte, 3*w*h)
	most := 1<<bits - 1
	for y := 0; y < h; y++ {
		for x := 0; x < w; x++ {
			at := x * bits
			value := int(packed[y*row+at/8]) >> (8 - bits - at%8) & most
			to := colors[3*(y*w+x):][:3]
			if data.palette == nil {
				gray := byte(value * 255 / most)
				to[0], to[1], to[2] = gray, gray, gray
			} else if 3*value+2 < len(data.palette) {
				copy(to, data.palette[3*value:])
			}
		}
	}
	return colors
}
