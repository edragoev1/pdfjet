// svgfilterdraw.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

// Floating point: every float multiplication in this file is wrapped in
// float32(...) or float64(...) on purpose; see svgtext.go.

import (
	"fmt"
	"math"
	"slices"

	"github.com/edragoev1/pdfjet/v9/src/blendmode"
	"github.com/edragoev1/pdfjet/v9/src/color"
	"github.com/edragoev1/pdfjet/v9/src/internal/compressor"
	"github.com/edragoev1/pdfjet/v9/src/internal/fastfloat"
	"github.com/edragoev1/pdfjet/v9/src/joinstyle"
)

const (
	// The most pixels of what one filter blurs: a larger one has larger pixels.
	svgMaxFilterPixels = 2000000
	// A pixel is an eighth of the blur, in points, but not less than the first
	// nor more than the second: a blur is smooth, and needs no more.
	svgMinFilterPixel = 0.2
	svgMaxFilterPixel = 1.0
	// The farthest that a filter blurs, or that what it blurs is outside the
	// image, in points
	svgMaxFilterReach = 2000.0
)

// svgElementFilter is the filter of an element, and the user space of the
// element, its matrix to the space of the image and its viewport.
type svgElementFilter struct {
	filter   *svgFilter
	matrix   [6]float64
	viewport [2]float64
	recolor  []*svgColorStep // What the filters it is in do to the colors it draws, or nil
}

// svgFilterPart is what a layer of a filter draws: the element, or its shape in
// one color, moved, or a picture of what is blurred.
type svgFilterPart struct {
	graphic bool
	recolor *svgRecoloring // Of the element, or nil for its own colors
	color   int32
	alpha   float64
	dx, dy  float64
	cut     byte         // svgPlaneIn or svgPlaneOut, by the shape of the element, or 0
	region  []*svgPathOp // The box of the filter, when it cuts the element, or nil
	picture *svgPicture
	blend   blendmode.BlendMode // How it is mixed with the parts under it, or ""
}

// svgBox is a rectangle, from its left and top to its right and bottom.
type svgBox [4]float64

// svgNoBox is the box of nothing.
func svgNoBox() svgBox {
	return svgBox{math.Inf(1), math.Inf(1), math.Inf(-1), math.Inf(-1)}
}

func (box svgBox) isEmpty() bool {
	return !(box[0] < box[2] && box[1] < box[3])
}

// with returns the box around both.
func (box svgBox) with(other svgBox) svgBox {
	return svgBox{math.Min(box[0], other[0]), math.Min(box[1], other[1]),
		math.Max(box[2], other[2]), math.Max(box[3], other[3])}
}

// within returns what is in both.
func (box svgBox) within(other svgBox) svgBox {
	return svgBox{math.Max(box[0], other[0]), math.Max(box[1], other[1]),
		math.Min(box[2], other[2]), math.Min(box[3], other[3])}
}

// wider returns the box that much wider on each side.
func (box svgBox) wider(x, y float64) svgBox {
	return svgBox{box[0] - x, box[1] - y, box[2] + x, box[3] + y}
}

func (box svgBox) moved(x, y float64) svgBox {
	return svgBox{box[0] + x, box[1] + y, box[2] + x, box[3] + y}
}

// around returns the box around the box taken by the matrix.
func (box svgBox) around(m [6]float64) svgBox {
	result := svgNoBox()
	for _, x := range [2]float64{box[0], box[2]} {
		for _, y := range [2]float64{box[1], box[3]} {
			px := float64(m[0]*x) + float64(m[2]*y) + m[4]
			py := float64(m[1]*x) + float64(m[3]*y) + m[5]
			result = result.with(svgBox{px, py, px, py})
		}
	}
	return result
}

// operations returns the box as a path, taken by the matrix.
func (box svgBox) operations(m [6]float64) []*svgPathOp {
	b := new(svgBuilder)
	for i, corner := range [4][2]float64{{box[0], box[1]}, {box[2], box[1]}, {box[2], box[3]}, {box[0], box[3]}} {
		x := float64(m[0]*corner[0]) + float64(m[2]*corner[1]) + m[4]
		y := float64(m[1]*corner[0]) + float64(m[3]*corner[1]) + m[5]
		if i == 0 {
			b.moveTo(x, y)
		} else {
			b.lineTo(x, y)
		}
	}
	b.closePath()
	return b.operations
}

// addFilter makes what an element drew, the paths since before, a group that
// its filter draws.
func (r *svgReader) addFilter(state *svgState, before int) error {
	filter, err := r.filterOf(state)
	if err != nil || filter == nil {
		return err
	}
	image := r.image
	group := slices.Clone(image.paths[before:])
	image.clipShapes = append(image.clipShapes, group...)
	path := newSVGGroup(group)
	path.choices = state.choices
	path.clips = state.clips
	path.isolated = r.blended
	path.filter = &svgElementFilter{filter: filter, matrix: state.matrix, viewport: state.viewport}
	if err := r.countOperations(len(filter.steps) + svgClipOperations(state.clips)); err != nil {
		return err
	}
	image.paths = append(image.paths[:before], path)
	return nil
}

// svgExtent returns the box of the paths taken by the matrix, with their
// strokes or without.
func svgExtent(paths []*svgPath, m [6]float64, strokes bool) svgBox {
	box := svgNoBox()
	for _, path := range paths {
		if path.group != nil {
			box = box.with(svgExtent(path.group, m, strokes))
			continue
		}
		width := 0.0
		if path.stroke != color.Transparent {
			width = float64(path.strokeWidth) / 2.0
			if path.lineJoin == joinstyle.Miter {
				width = float64(width * math.Max(1.0, float64(path.miterLimit)))
			}
		}
		operations := path.operations
		if path.text != nil {
			corners := make([]*svgPathOp, 0)
			width = 0.0
			for _, run := range path.text.runs {
				if run.drawn() == "" || !(run.fontSize > 0.0) {
					continue
				}
				for _, p := range run.corners(run.font.GetAscent(run.fontSize), run.font.GetDescent(run.fontSize)) {
					corners = append(corners, newSVGPathOpXY('L', p[0], p[1]))
				}
				if run.stroke != color.Transparent {
					width = math.Max(width, float64(float64(run.strokeWidth)*svgMiterLimit)/2.0)
				}
			}
			svgTransformAll(path.text.matrix, corners)
			operations = corners
			width = float64(width * svgDistance(path.text.matrix[0], path.text.matrix[1]))
		}
		moved := make([]*svgPathOp, len(operations))
		for i, op := range operations {
			copied := *op
			moved[i] = &copied
		}
		svgTransformAll(m, moved)
		if x0, y0, x1, y1, ok := svgBounds(moved); ok {
			own := svgBox{x0, y0, x1, y1}
			if strokes && width > 0.0 {
				own = own.wider(float64(width*svgDistance(m[0], m[2])), float64(width*svgDistance(m[1], m[3])))
			}
			box = box.with(own)
		}
	}
	return box
}

// svgAreOpaque reports whether nothing of what the paths draw is see-through.
func svgAreOpaque(paths []*svgPath) bool {
	for _, path := range paths {
		switch {
		case path.group != nil:
			if path.filter != nil || path.mask != nil || path.opacity < 1.0 || !svgAreOpaque(path.group) {
				return false
			}
		case path.text != nil:
			for _, run := range path.text.runs {
				if run.fill != color.Transparent && (run.fillAlpha < 1.0 || run.fillPattern != nil) ||
					run.stroke != color.Transparent && (run.strokeAlpha < 1.0 || run.strokePattern != nil) {
					return false
				}
				for _, gradient := range []*svgGradient{run.fillGradient, run.strokeGradient} {
					if gradient == nil {
						continue
					}
					for _, stop := range gradient.stops {
						if stop.opacity < 1.0 {
							return false
						}
					}
				}
			}
		case path.picture != nil:
			if path.fillAlpha < 1.0 || path.picture.data.alpha != nil || path.picture.data.colorKeyMask != nil {
				return false
			}
		default:
			if path.fill != color.Transparent && (path.fillAlpha < 1.0 || path.pattern != nil ||
				path.gradient != nil && path.gradient.mask != "") ||
				path.stroke != color.Transparent && (path.strokeAlpha < 1.0 || path.strokePattern != nil ||
					path.strokeGradient != nil && path.strokeGradient.mask != "") {
				return false
			}
		}
	}
	return true
}

// svgOneColor reports whether all that the paths draw is in one color, and
// which; found is the color so far, or color.Transparent.
func svgOneColor(paths []*svgPath, found int32) (int32, bool) {
	same := func(c int32, only bool) bool {
		if c == color.Transparent {
			return true
		}
		if !only || found != color.Transparent && found != c {
			return false
		}
		found = c
		return true
	}
	for _, path := range paths {
		ok := true
		switch {
		case path.filter != nil && path.filter.recolor != nil:
			ok = false
		case path.group != nil:
			found, ok = svgOneColor(path.group, found)
		case path.text != nil:
			for _, run := range path.text.runs {
				ok = ok && same(run.fill, run.fillGradient == nil && run.fillPattern == nil) &&
					same(run.stroke, run.strokeGradient == nil && run.strokePattern == nil)
			}
		case path.picture != nil:
			ok = false
		default:
			ok = same(path.fill, path.gradient == nil && path.pattern == nil) &&
				same(path.stroke, path.strokeGradient == nil && path.strokePattern == nil)
		}
		if !ok {
			return found, false
		}
	}
	return found, true
}

// sharp returns the plane as the shape of the element moved and faded, which
// needs no picture, or false for another.
func (plane *svgPlane) sharp(opaque bool) (dx, dy, alpha float64, ok bool) {
	switch plane.kind {
	case svgPlaneSource:
		return 0.0, 0.0, 1.0, true
	case svgPlaneOffset:
		dx, dy, alpha, ok = plane.a.sharp(opaque)
		return dx + plane.x, dy + plane.y, alpha, ok
	case svgPlaneScale:
		if plane.k[1] == 0.0 && plane.k[0] >= 0.0 && (plane.k[0] <= 1.0 || opaque) {
			dx, dy, alpha, ok = plane.a.sharp(opaque)
			return dx, dy, math.Min(1.0, float64(alpha*plane.k[0])), ok
		}
	}
	return 0.0, 0.0, 0.0, false
}

// svgExtents are the boxes of the planes that a layer is made of, each found
// once however many are made of it.
type svgExtents struct {
	source, region svgBox
	boxes          map[*svgPlane]svgBox
	all            svgBox  // Around all of them
	least          float64 // The smallest blur, in points
	across, down   float64 // The points in a unit
}

// of returns the box of what is drawn in the plane.
func (e *svgExtents) of(plane *svgPlane) svgBox {
	if box, found := e.boxes[plane]; found {
		return box
	}
	var box, other svgBox
	if plane.a != nil {
		box = e.of(plane.a)
	}
	if plane.b != nil {
		other = e.of(plane.b)
	}
	switch plane.kind {
	case svgPlaneSource:
		box = e.source
	case svgPlaneFlood:
		box = e.region
	case svgPlaneOffset:
		box = box.moved(plane.x, plane.y)
	case svgPlaneBlur:
		box = box.wider(float64(3.0*plane.x), float64(3.0*plane.y))
		for _, deviation := range [2]float64{float64(plane.x * e.across), float64(plane.y * e.down)} {
			if deviation > 0.0 {
				e.least = math.Min(e.least, deviation)
			}
		}
	case svgPlaneSpread:
		if plane.k[0] == 0.0 {
			box = box.wider(plane.x, plane.y)
		}
	case svgPlaneScale:
		if plane.k[1] > 0.0 {
			box = e.region
		}
	case svgPlaneIn:
		box = box.within(other)
	case svgPlaneArithmetic:
		box = box.with(other)
		if plane.k[3] > 0.0 {
			box = e.region
		}
	}
	if !box.isEmpty() {
		e.all = e.all.with(box)
	}
	e.boxes[plane] = box
	return box
}

// filterParts returns what the filter of the path draws, or false to draw the
// element as it is.
func (image *SVGImage) filterParts(path *svgPath) ([]svgFilterPart, bool) {
	element := path.filter
	inverse, ok := svgFiniteInverse(element.matrix)
	if !ok {
		return nil, false
	}
	bounds := svgExtent(path.group, inverse, false)
	if bounds[0] > bounds[2] {
		return nil, true // Nothing is drawn
	}
	filter := element.filter
	width, height := bounds[2]-bounds[0], bounds[3]-bounds[1]
	source := svgExtent(path.group, inverse, true)
	visible := svgBox{-svgMaxFilterReach, -svgMaxFilterReach, 14400.0, 14400.0}
	if !image.inTile && image.w > 0.0 && image.h > 0.0 {
		visible = svgBox{0.0, 0.0, float64(image.w), float64(image.h)}.wider(svgMaxFilterReach, svgMaxFilterReach)
	}
	region := visible.around(inverse)
	if !filter.unbounded {
		var x, y, w, h float64
		if filter.userSpace {
			view := element.viewport
			x = svgViewportLength(filter.x, view[0], float64(-0.1*view[0]))
			y = svgViewportLength(filter.y, view[1], float64(-0.1*view[1]))
			w = svgViewportLength(filter.w, view[0], float64(1.2*view[0]))
			h = svgViewportLength(filter.h, view[1], float64(1.2*view[1]))
		} else {
			if !(width > 0.0 && height > 0.0) {
				return nil, false
			}
			x = bounds[0] + float64(width*svgFraction(filter.x, -0.1))
			y = bounds[1] + float64(height*svgFraction(filter.y, -0.1))
			w = float64(width * svgFraction(filter.w, 1.2))
			h = float64(height * svgFraction(filter.h, 1.2))
		}
		if !(w > 0.0 && h > 0.0) {
			return nil, false
		}
		region = region.within(svgBox{x, y, x + w, y + h})
	}
	layers, ok := filter.layers(width, height)
	if !ok {
		return nil, false
	}
	m := element.matrix
	across, down := svgDistance(m[0], m[1]), svgDistance(m[2], m[3]) // Points in a unit
	opaque := svgAreOpaque(path.group)
	covered := false // By the element itself, drawn after the layer
	parts := make([]svgFilterPart, 0, len(layers))
	for i := len(layers) - 1; i >= 0; i-- {
		layer := layers[i]
		part := svgFilterPart{graphic: layer.graphic, color: layer.color, alpha: 1.0, blend: layer.blend}
		if layer.graphic {
			part.recolor = image.recoloring(slices.Concat(layer.recolor, element.recolor))
		} else {
			part.color = svgRecolored(element.recolor, layer.color)
		}
		plane := layer.plane
		if plane.kind == svgPlaneIn || plane.kind == svgPlaneOut {
			if dx, dy, alpha, ok := plane.b.sharp(opaque); ok && dx == 0.0 && dy == 0.0 && alpha == 1.0 {
				part.cut = plane.kind
				plane = plane.a
				if part.cut == svgPlaneOut && covered && opaque {
					part.cut = 0
				}
			}
		}
		dx, dy, alpha, sharp := plane.sharp(opaque)
		if !sharp {
			ok, spent := image.blurLayer(path, layer, plane, source, region, &part)
			if spent {
				return nil, true
			}
			if !ok {
				continue
			}
			parts = append(parts, part)
			continue
		}
		if alpha == 0.0 {
			continue
		}
		part.alpha = alpha
		part.dx = float64(m[0]*dx) + float64(m[2]*dy)
		part.dy = float64(m[1]*dx) + float64(m[3]*dy)
		moved := source.moved(dx, dy)
		inside := region.wider(0.01/across, 0.01/down)
		if moved[0] < inside[0] || moved[1] < inside[1] || moved[2] > inside[2] || moved[3] > inside[3] {
			part.region = region.operations(m)
		}
		covered = covered || part.graphic && dx == 0.0 && dy == 0.0 && alpha == 1.0 && part.cut == 0 &&
			part.blend == ""
		parts = append(parts, part)
	}
	slices.Reverse(parts)
	if len(parts) > 0 {
		parts[0].blend = "" // There is nothing under it
	}
	return parts, true
}

// blurLayer draws a layer that needs a picture, as the part. It returns false
// for one that draws nothing, and spent for an image with more to draw than
// svgMaxFilterWork.
func (image *SVGImage) blurLayer(path *svgPath, layer svgLayer, plane *svgPlane, source, region svgBox,
	part *svgFilterPart) (ok, spent bool) {
	m := path.filter.matrix
	across, down := svgDistance(m[0], m[1]), svgDistance(m[2], m[3])
	extents := &svgExtents{source: source, region: region, boxes: make(map[*svgPlane]svgBox), all: svgNoBox(),
		least: math.Inf(1), across: across, down: down}
	if extents.of(plane).within(region).isEmpty() {
		return false, false
	}
	box := extents.all.within(region)
	if box.isEmpty() {
		return false, false
	}
	pixel := extents.least / 8.0
	if math.IsInf(pixel, 1) {
		pixel = 0.25 // It is not blurred, but grown or put together
	}
	pixel = math.Max(svgMinFilterPixel, math.Min(svgMaxFilterPixel, pixel))
	w, h := float64((box[2]-box[0])*across), float64((box[3]-box[1])*down)
	colored := layer.graphic
	paths := part.recolor.paths(path.group)
	if colored {
		if one, same := svgOneColor(paths, color.Transparent); same {
			part.color = one
			colored = false
		}
	}
	// Coarser once there is much of it, so that an image of many is drawn still
	cost := int64(64 * len(extents.boxes))
	if colored {
		cost *= 4
	}
	left := int64(svgMaxFilterWork/10*9) - image.filterWork
	most := float64(max(1024, min(svgMaxFilterPixels, left/cost)))
	pixel = math.Max(pixel, math.Sqrt(float64(w*h)/most))
	pixel = math.Max(pixel, math.Max(w, h)/most)
	if !(w > 0.0 && h > 0.0) || math.IsInf(pixel, 0) {
		return false, false
	}
	inverse, _ := svgFiniteInverse(m)
	unit := [2]float64{across / pixel, down / pixel}
	raster := &svgRaster{image: image, unit: unit, scale: 1.0 / pixel, outerClips: len(path.clips),
		width: int(math.Ceil(w / pixel)), height: int(math.Ceil(h / pixel)),
		clips: make(map[*svgPath][]uint16), glyphs: make(map[svgGlyphKey][]*svgPathOp),
		drawn: make(map[svgPlaneKey]*svgDrawnPlane),
		matrix: svgMultiply([6]float64{unit[0], 0, 0, unit[1], float64(-box[0] * unit[0]), float64(-box[1] * unit[1])},
			inverse)}
	drawn := raster.drawnPlane(plane, paths, colored)
	if raster.spent {
		return false, true
	}
	if raster.unread {
		// A picture blurred in its own colors is drawn as it is
		part.graphic = true
		part.region = region.operations(m)
		return true, false
	}
	data := raster.picture(drawn, part.color)
	if data == nil {
		return false, false
	}
	// One for all that are the same, as those of the pins of a map
	key := fmt.Sprintf("%d %d %x ", data.pixelWidth, data.pixelHeight, data.palette) + string(data.alpha)
	if data.palette != nil {
		if made := image.filterPictures[key]; made != nil {
			data = made
		}
		image.filterPictures[key] = data
	}
	part.graphic = false
	part.picture = &svgPicture{data, svgMultiply(m, [6]float64{
		float64(raster.width) / unit[0], 0, 0, float64(raster.height) / unit[1], box[0], box[1]})}
	return true, false
}

const svgTooManyFilters = "The shadows and the blurs of the SVG are too many to draw."

// drawFilter draws an element with a filter: its layers, from the bottom. What
// is blurred is drawn once however many pages have the image. PDF/A-1 has no
// transparency, so there only the element is drawn.
func (image *SVGImage) drawFilter(path *svgPath, page *Page) {
	if image.filterWork > svgMaxFilterWork {
		return // It failed: what is left is not worked through
	}
	parts, made := image.filtered[path]
	if !made {
		drawn, ok := image.filterParts(path)
		if image.filterWork > svgMaxFilterWork {
			page.pdf.fail(svgTooManyFilters)
			return
		}
		if !ok {
			drawn = []svgFilterPart{{graphic: true, alpha: 1.0, recolor: image.recoloring(path.filter.recolor)}}
		}
		parts = drawn
		for i := range parts {
			if parts[i].graphic {
				parts[i].recolor.paths(path.group) // Counted, and made once for all pages
			}
		}
		if image.filterWork > svgMaxFilterWork {
			page.pdf.fail(svgTooManyFilters)
			return
		}
		image.filtered[path] = parts
	}
	if page.pdf.isPDFA1() {
		for _, part := range parts {
			if part.graphic && part.dx == 0.0 && part.dy == 0.0 {
				image.drawPaths(part.recolor.paths(path.group), page)
				return
			}
		}
		return
	}
	plain := func(part *svgFilterPart) bool {
		return part.graphic && part.dx == 0.0 && part.dy == 0.0 && part.alpha == 1.0 && part.cut == 0 && part.region == nil &&
			part.blend == ""
	}
	uses := 0
	own := false // The element is drawn in its own colors, or its shape is
	dx, dy := 0.0, 0.0
	for i := range parts {
		part := &parts[i]
		if part.picture == nil {
			uses++
			own = own || !part.graphic || part.recolor == nil
		}
		if part.cut != 0 {
			uses++
			own = true
		}
		dx, dy = math.Max(dx, math.Abs(part.dx)), math.Max(dy, math.Abs(part.dy))
	}
	if uses == 1 && !path.isolated {
		for i := range parts {
			if plain(&parts[i]) {
				uses = 0 // Drawn as it is, with no form
			}
		}
	}
	// The element is drawn once, in a form for all parts, as each filter in it
	// would double what is drawn otherwise, and once in each of its new colors
	forms := make(map[*svgRecoloring]*pageForm)
	formOf := func(recolor *svgRecoloring, box [4]float32) *pageForm {
		if forms[recolor] == nil {
			page.beginForm()
			image.drawPaths(recolor.paths(path.group), page)
			forms[recolor] = page.endForm(box, svgGroupSpace(path.isolated))
		}
		return forms[recolor]
	}
	box, ok := image.formBox(page)
	if uses > 0 {
		// As far as what is moved into the image is outside it
		box[0] -= float32(math.Ceil(dx))
		box[1] -= float32(math.Ceil(dy))
		box[2] += float32(math.Ceil(dx))
		box[3] += float32(math.Ceil(dy))
		for _, v := range box {
			ok = ok && fastfloat.IsWritable(v)
		}
		if !ok { // A shadow too far away to be written
			for i := range parts {
				if plain(&parts[i]) {
					image.drawPaths(parts[i].recolor.paths(path.group), page)
					return
				}
			}
			return
		}
		if own {
			formOf(nil, box)
		}
	}
	for i := range parts {
		part := &parts[i]
		switch {
		case !plain(part):
			group := forms[nil]
			if part.graphic && part.recolor != nil {
				group = formOf(part.recolor, box)
			}
			image.drawFilterPart(path, part, group, forms[nil], box, page)
		case uses > 0:
			page.drawForm(formOf(part.recolor, box))
		default:
			image.drawPaths(part.recolor.paths(path.group), page)
		}
	}
}

// drawFilterPart draws a part of a filter that is not the element as it is. The
// group is the form of the element, in the colors of the part, the shape the
// form that cuts it, and the box that of the forms.
func (image *SVGImage) drawFilterPart(path *svgPath, part *svgFilterPart, group, shape *pageForm, box [4]float32,
	page *Page) {
	if !image.clipsAreWritable(path.clips, page) || !image.areWritable(part.region, page) {
		return
	}
	if part.blend != "" {
		normal := *part
		normal.blend = ""
		page.SaveGraphicsState()
		page.SetGraphicsState(NewGraphicsState().SetBlendMode(part.blend))
		image.drawFilterPart(path, &normal, group, shape, box, page)
		page.RestoreGraphicsState()
		return
	}
	if part.cut != 0 {
		uncut := *part
		uncut.cut = 0
		page.beginForm()
		image.drawFilterPart(path, &uncut, group, shape, box, page)
		form := page.endForm(box, "/DeviceRGB")
		inside := part.cut == svgPlaneIn
		if !inside { // White, but for the shape in black, whose luminosity it is
			page.beginForm()
			page.SetBrushColor(color.White)
			appendSVGBox(page, box)
			page.setFormMask(shape, true)
			page.SetBrushColor(color.Black)
			appendSVGBox(page, box)
			shape = page.endForm(box, "/DeviceRGB")
		}
		page.SaveGraphicsState()
		page.setFormMask(shape, inside)
		page.drawForm(form)
		page.RestoreGraphicsState()
		return
	}
	if part.picture != nil {
		drawn := newSVGGroup(nil)
		drawn.operations = svgBox{0.0, 0.0, 1.0, 1.0}.operations(part.picture.matrix)
		drawn.fillAlpha = 1.0
		drawn.clips = path.clips
		drawn.picture = part.picture
		image.drawPicture(drawn, page)
		return
	}
	matrix := []float32{1, 0, 0, 1, float32(part.dx), float32(-part.dy)}
	for _, v := range matrix {
		if !fastfloat.IsWritable(v) {
			return
		}
	}
	page.SaveGraphicsState()
	image.clip(path.clips, page)
	if part.region != nil {
		image.appendPath(page, part.region, true)
		page.ClipPath()
	}
	if part.dx != 0.0 || part.dy != 0.0 {
		page.appendString(string(appendMatrixOf(nil, matrix)))
		page.appendString(" cm\n")
	}
	if part.alpha < 1.0 {
		gs := NewGraphicsState()
		gs.SetAlphaNonStroking(float32(part.alpha))
		gs.SetAlphaStroking(float32(part.alpha))
		page.SetGraphicsState(gs)
	}
	if part.graphic {
		page.drawForm(group)
	} else {
		page.setFormMask(group, true)
		page.SetBrushColor(part.color)
		appendSVGBox(page, box)
	}
	page.RestoreGraphicsState()
}

// appendSVGBox fills the box, in the coordinates of the page.
func appendSVGBox(page *Page, box [4]float32) {
	page.appendString(string(appendNumbers(nil, []float32{box[0], box[1], box[2] - box[0], box[3] - box[1]})))
	page.appendString(" re\nf\n")
}

// svgDeflated returns the bytes compressed, as those of a PNG are.
func svgDeflated(data []byte) []byte {
	writer := compressor.NewImageWriter()
	writer.Write(data)
	return writer.Bytes()
}
