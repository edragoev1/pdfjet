// svgraster.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

// Floating point: every float multiplication in this file is wrapped in
// float64(...) on purpose; see svgtext.go.

import (
	"math"
	"slices"
	"sort"
	"strconv"
	"strings"

	"github.com/edragoev1/pdfjet/v9/src/capstyle"
	"github.com/edragoev1/pdfjet/v9/src/color"
	"github.com/edragoev1/pdfjet/v9/src/internal/device"
	"github.com/edragoev1/pdfjet/v9/src/internal/imagetype"
	"github.com/edragoev1/pdfjet/v9/src/joinstyle"
)

// svgOne is the whole of a channel or of a coverage in a svgDrawnPlane.
const svgOne = 65535

// svgDrawnPlane holds the pixels of what a filter blurs: their alpha, and, in
// colors, their red, green and blue times it.
type svgDrawnPlane struct {
	channels [][]uint16 // The alpha, or the alpha, the red, the green and the blue
}

// svgRaster draws what an element draws as pixels, for the filter that blurs
// it. A PDF has no blur, so what is blurred is a picture; what is not is drawn
// as it always is.
type svgRaster struct {
	image         *SVGImage
	width, height int
	matrix        [6]float64 // From the space of the image to the pixels
	scale         float64    // Of a length by it, on average
	unit          [2]float64 // Pixels in a unit of the space of the filter
	outerClips    int        // The clip paths the element is in, which clip what the filter draws
	clips         map[*svgPath][]uint16
	glyphs        map[svgGlyphKey][]*svgPathOp
	drawn         map[svgPlaneKey]*svgDrawnPlane
	maxTile       int                         // The most pixels across and down of the tile of a pattern
	nested        int                         // How many filters it is in the raster of
	tiles         map[svgTilePlace]svgPaintAt // The paints of the patterns
	unread        bool                        // A picture is drawn in colors, which are not read
	spent         bool                        // The image has more to draw than svgMaxFilterWork
}

// svgPlaneKey is a plane, of its alpha or in colors.
type svgPlaneKey struct {
	plane   *svgPlane
	colored bool
}

// svgTilePlace is where a tile is, the same for all that is filled with it there, as
// the runs of a text are.
type svgTilePlace struct {
	tile   *svgTile
	cell   [4]float64
	matrix [6]float64
}

// svgGlyphKey is a glyph of a font.
type svgGlyphKey struct {
	font *Font
	gid  int
}

// svgMaxFilterWork is the most that is done for the filters of an image, about
// the pixels of all their planes and the edges that cross the rows of these.
const svgMaxFilterWork = 1000000000

// spend counts the work, and reports whether it can be done.
func (r *svgRaster) spend(work int64) bool {
	r.image.filterWork += work
	if r.image.filterWork > svgMaxFilterWork {
		r.spent = true
	}
	return !r.spent
}

// newPlane returns an empty plane, of its alpha or in colors.
func (r *svgRaster) newPlane(colored bool) *svgDrawnPlane {
	plane := &svgDrawnPlane{channels: make([][]uint16, 1)}
	if colored {
		plane.channels = make([][]uint16, 4)
	}
	size := r.width * r.height
	if !r.spend(int64(size * len(plane.channels))) {
		size = 0
	}
	for i := range plane.channels {
		plane.channels[i] = make([]uint16, size)
	}
	return plane
}

// svgTimes returns the product of two fractions of svgOne.
func svgTimes(a, b int) int {
	return int((int64(a)*int64(b) + svgOne/2) / svgOne)
}

// svgPaintAt gives the alpha and the color, not times the alpha, of a pixel, and
// the work of that.
type svgPaintAt struct {
	at   func(x, y int) (alpha int, rgb int32)
	cost int
}

// svgSolid returns the paint of one color.
func svgSolid(c int32, alpha float64) svgPaintAt {
	a := svgFixed(alpha)
	return svgPaintAt{func(int, int) (int, int32) { return a, c }, 4}
}

// svgFixed returns the fraction, from 0 to 1, as one of svgOne.
func svgFixed(value float64) int {
	if !(value > 0.0) { // Or none
		return 0
	}
	return int(math.Floor(float64(math.Min(1.0, value)*svgOne) + 0.5))
}

// draw draws the paths in the plane, over what is in it.
func (r *svgRaster) draw(plane *svgDrawnPlane, paths []*svgPath) {
	for _, path := range paths {
		if r.spent {
			return
		}
		if path.blend != "" && len(plane.channels) > 1 {
			r.drawBlended(plane, path)
			continue
		}
		switch {
		case path.group != nil:
			r.drawGroup(plane, path)
		case path.text != nil:
			r.drawText(plane, path)
		case path.picture != nil:
			r.drawPicture(plane, path)
		case path.knocks && path.fillAlpha < 1.0:
			// One group, of the fill and the stroke over it
			whole := *path
			whole.fillAlpha, whole.strokeAlpha = 1.0, 1.0
			whole.knocks = false
			group := newSVGGroup([]*svgPath{&whole})
			group.opacity = path.fillAlpha
			r.drawGroup(plane, group)
		default:
			r.drawPath(plane, path)
		}
	}
}

// drawBlended draws the path mixed with what is in the plane by its blend mode.
func (r *svgRaster) drawBlended(plane *svgDrawnPlane, path *svgPath) {
	own, mixed := r.newPlane(true), r.newPlane(true)
	whole := *path
	whole.blend = ""
	r.draw(own, []*svgPath{&whole})
	if r.spent || r.unread {
		return
	}
	svgBlendPlanes(mixed, own, plane, path.blend)
	plane.channels = mixed.channels
}

// drawGroup draws a group, faded by its opacity and its mask, or what its filter
// draws of it.
func (r *svgRaster) drawGroup(plane *svgDrawnPlane, path *svgPath) {
	colored := len(plane.channels) > 1
	var group *svgDrawnPlane
	if path.filter != nil {
		if group = r.drawFiltered(path); group == nil {
			return
		}
	} else {
		group = r.newPlane(colored)
		r.draw(group, path.group)
	}
	var mask *svgDrawnPlane
	if path.mask != nil {
		mask = r.newPlane(!path.maskAlpha)
		outer := r.outerClips
		r.outerClips = 0 // The paths of a mask have its clip paths alone
		r.draw(mask, r.image.maskOf(path))
		r.outerClips = outer
	}
	if r.spent {
		return
	}
	opacity := svgFixed(float64(path.opacity))
	for i, alpha := range group.channels[0] {
		if alpha == 0 {
			continue
		}
		fade := opacity
		if mask != nil {
			m := int(mask.channels[0][i])
			if !path.maskAlpha { // The luminosity, on black
				m = (30*int(mask.channels[1][i]) + 59*int(mask.channels[2][i]) + 11*int(mask.channels[3][i]) + 50) / 100
			}
			fade = svgTimes(fade, m)
		}
		rest := svgOne - svgTimes(int(alpha), fade)
		for k, channel := range plane.channels {
			channel[i] = uint16(min(svgOne, svgTimes(int(channel[i]), rest)+svgTimes(int(group.channels[k][i]), fade)))
		}
	}
}

// drawFiltered returns what the filter of the path draws, or nil for nothing.
func (r *svgRaster) drawFiltered(path *svgPath) *svgDrawnPlane {
	element := path.filter
	inverse, ok := svgFiniteInverse(element.matrix)
	if !ok || len(element.filter.steps) == 0 {
		return nil
	}
	bounds := r.image.extent(path.group, inverse, false).with(r.image.extent(element.unpainted, inverse, false))
	if bounds[0] > bounds[2] {
		if !element.filter.userSpace {
			return nil
		}
		bounds = svgBox{}
	}
	region, ok := element.filter.regionOf(element, bounds)
	if element.filter.unbounded { // Farther than a filter in it can bring it back from
		all := svgBox{0.0, 0.0, float64(r.width), float64(r.height)}
		region = all.wider(all[2], all[3]).around(svgInverseOf(svgMultiply(r.matrix, element.matrix)))
	}
	outer := r.outerClips
	r.outerClips = max(outer, len(path.clips)) // They clip what the filter draws
	var group *svgDrawnPlane
	if ok {
		if m := svgMultiply(r.matrix, element.matrix); m[1] == 0.0 && m[2] == 0.0 && m[0] > 0.0 && m[3] > 0.0 &&
			r.shows(region.around(m)) {
			group = r.filtered(element, path.group, bounds, region)
		} else {
			group = r.filteredApart(path, bounds, region)
		}
	}
	r.outerClips = outer
	if group == nil || r.spent {
		return nil
	}
	for _, clip := range path.clips[min(outer, len(path.clips)):] {
		cover := r.clipCover(clip)
		if r.spent {
			return nil
		}
		svgKeep(group, cover)
	}
	return group
}

// shows reports whether the box, of its pixels, is in the raster.
func (r *svgRaster) shows(box svgBox) bool {
	return box[0] >= -0.01 && box[1] >= -0.01 && box[2] <= float64(r.width)+0.01 && box[3] <= float64(r.height)+0.01
}

// filteredApart returns what the filter of the path draws, as filtered does, of an
// element that is turned, whose filter works along the axes of the element, or that
// is not all in the raster, where the filter can move what is outside it: drawn in a
// raster of its own, upright, and the pixels taken from there.
func (r *svgRaster) filteredApart(path *svgPath, bounds, region svgBox) *svgDrawnPlane {
	element := path.filter
	m := svgMultiply(r.matrix, element.matrix)
	inverse, ok := svgFiniteInverse(m)
	toImage, ok2 := svgFiniteInverse(element.matrix)
	if !ok || !ok2 || !(r.scale > 0.0) {
		return nil
	}
	// What is farther out than the raster is large is not seen
	all := svgBox{0.0, 0.0, float64(r.width), float64(r.height)}
	box := region.within(all.wider(all[2], all[3]).around(inverse))
	source := r.image.extent(path.group, toImage, true)
	box = box.within(element.filter.drawnBox(element, bounds, source, 1.0/svgDistance(m[0], m[1]), 1.0/svgDistance(m[2], m[3])))
	if box.isEmpty() {
		return nil
	}
	planes := (4 * (3 + len(element.filter.steps) + svgNesting(path.group))) << min(8, r.nested+1)
	own := r.image.rasterOf(path, box, 1.0/r.scale, int64(64*planes)+element.filter.cost(), planes)
	if own == nil {
		return nil
	}
	own.nested, own.glyphs, own.maxTile = r.nested+1, r.glyphs, r.maxTile
	whole := region
	if element.filter.unbounded {
		whole = box
	}
	drawn := own.filtered(element, path.group, bounds, whole)
	r.spent = r.spent || own.spent
	r.unread = r.unread || own.unread
	if drawn == nil || r.spent || r.unread {
		return nil
	}
	plane := r.newPlane(true)
	to, ok := svgFiniteInverse(r.matrix)
	if !ok || !r.spend(20*int64(r.width)*int64(r.height)) {
		return nil
	}
	to = svgMultiply(own.matrix, to)
	for i := range plane.channels[0] {
		dx, dy := float64(i%r.width)+0.5, float64(i/r.width)+0.5
		x := float64(to[0]*dx) + float64(to[2]*dy) + to[4] - 0.5
		y := float64(to[1]*dx) + float64(to[3]*dy) + to[5] - 0.5
		if !(x > -1.0 && y > -1.0 && x < float64(own.width) && y < float64(own.height)) {
			continue
		}
		left, top := math.Floor(x), math.Floor(y)
		x, y = x-left, y-top
		for k, channel := range drawn.channels {
			value := 0.0
			for corner, weight := range [4]float64{float64((1.0 - x) * (1.0 - y)), float64(x * (1.0 - y)),
				float64((1.0 - x) * y), float64(x * y)} {
				column, row := int(left)+corner&1, int(top)+corner>>1
				if column >= 0 && row >= 0 && column < own.width && row < own.height {
					value += float64(weight * float64(channel[row*own.width+column]))
				}
			}
			plane.channels[k][i] = uint16(math.Floor(value + 0.5))
		}
	}
	return plane
}

// drawPath draws the fill and the stroke of a path.
func (r *svgRaster) drawPath(plane *svgDrawnPlane, path *svgPath) {
	for pass := 0; pass < 2; pass++ {
		if (pass == 0) != path.strokeFirst {
			if path.fill == color.Transparent {
				continue
			}
			paint := r.paintOf(path.fill, path.fillAlpha, path.gradient, path.pattern)
			r.fill(plane, r.polygons(path.operations, svgIdentity), path.evenOdd, path.clips, paint)
		} else if path.stroke != color.Transparent {
			paint := r.paintOf(path.stroke, path.strokeAlpha, path.strokeGradient, path.strokePattern)
			pen := &svgPen{width: float64(path.strokeWidth), lineCap: path.lineCap, lineJoin: path.lineJoin,
				miterLimit: float64(path.miterLimit)}
			for _, length := range path.dashArray {
				pen.dashes = append(pen.dashes, float64(length))
			}
			if pen.dashes != nil {
				pen.phase = float64(svgDashPhase(path))
			}
			operations, drawn, m := path.operations, r, svgIdentity
			if path.pen != nil {
				// The path goes through the inverse of the pen's matrix, and the stroke back
				m = [6]float64{path.pen[0], path.pen[1], path.pen[2], path.pen[3], 0.0, 0.0}
				inverse, ok := svgFiniteInverse(m)
				if ok {
					copied := *r
					copied.matrix = svgMultiply(r.matrix, m)
					copied.scale = float64(r.scale * svgLargestScale(m))
					drawn, m = &copied, inverse
				} else {
					m = svgIdentity
				}
			}
			polygons := drawn.strokes(operations, m, pen)
			r.spent = r.spent || drawn.spent
			r.fill(plane, polygons, false, path.clips, paint)
		}
	}
}

// paintOf returns the paint of a fill or a stroke: its color, its gradient, or
// the mean of what its pattern draws.
func (r *svgRaster) paintOf(c int32, alpha float32, gradient *svgGradientFill, pattern *svgPatternFill) svgPaintAt {
	if pattern != nil {
		if paint := r.tilePaint(pattern, float64(alpha)); paint.at != nil {
			return paint
		}
		mean, meanAlpha := r.meanOf(pattern)
		return svgSolid(mean, float64(float64(alpha)*meanAlpha))
	}
	if gradient != nil {
		return r.gradientPaint(gradient, float64(alpha))
	}
	return svgSolid(c, float64(alpha))
}

// svgMaxTilePixels is the most pixels across and down of a tile drawn here.
const svgMaxTilePixels = 1024

// tilePaint returns the paint of a pattern: the pixels of its tile, or nil for one
// so small that its mean is drawn.
func (r *svgRaster) tilePaint(f *svgPatternFill, alpha float64) svgPaintAt {
	key := svgTilePlace{f.tile, f.cell, f.matrix}
	at, read := r.tiles[key]
	if !read {
		if len(r.tiles) == svgMaxClipPlanes || r.tiles == nil {
			r.tiles = make(map[svgTilePlace]svgPaintAt)
		}
		at = r.drawnTile(f)
		r.tiles[key] = at
	}
	if at.at == nil {
		return at
	}
	faded := svgFixed(alpha)
	return svgPaintAt{func(x, y int) (int, int32) {
		a, c := at.at(x, y)
		return svgTimes(a, faded), c
	}, at.cost}
}

// drawnTile draws the tile of a pattern, and returns the paint of it.
func (r *svgRaster) drawnTile(f *svgPatternFill) svgPaintAt {
	m := svgMultiply(r.matrix, f.matrix)
	inverse, ok := svgFiniteInverse(m)
	cell, t := f.cell, f.tile.matrix
	across, down := float64(cell[2]*svgDistance(m[0], m[1])), float64(cell[3]*svgDistance(m[2], m[3]))
	if !ok || !(across >= 2.0 && down >= 2.0) || !(across < 1e9 && down < 1e9) {
		return svgPaintAt{}
	}
	most := float64(r.maxTile)
	if r.maxTile == 0 {
		most = svgMaxTilePixels
	}
	if r.maxTile == 0 && (across > most || down > most) { // In a tile they would be kept for each level
		// Larger than its pixels here: the cells that are seen, as large as they are
		shown := svgBox{0.0, 0.0, float64(r.width), float64(r.height)}.around(inverse)
		x0, y0 := math.Floor((shown[0]-cell[0])/cell[2]), math.Floor((shown[1]-cell[1])/cell[3])
		x1, y1 := math.Ceil((shown[2]-cell[0])/cell[2]), math.Ceil((shown[3]-cell[1])/cell[3])
		if float64((x1-x0)*(y1-y0)) <= svgMaxShownCells {
			return r.drawnCells(f, m, int(x1-x0), int(y1-y0), x0, y0, shown.wider(cell[2]/across, cell[3]/down))
		}
	}
	w, h := max(1, int(math.Ceil(math.Min(across, most)))), max(1, int(math.Ceil(math.Min(down, most))))
	sx, sy := float64(w)/float64(t[0]*cell[2]), float64(h)/float64(t[3]*cell[3])
	part := &svgRaster{image: r.image, width: w, height: h, glyphs: r.glyphs, clips: make(map[*svgPath][]uint16),
		scale: math.Sqrt(float64(sx * sy)), nested: r.nested, maxTile: max(64, int(most)/2), // Of those in it
		matrix: [6]float64{sx, 0, 0, sy,
			-float64((float64(t[0]*cell[0]) + t[4]) * sx), -float64((float64(t[3]*cell[1]) + t[5]) * sy)}}
	plane := part.newPlane(true)
	part.draw(plane, svgChosen(f.tile.paths))
	r.spent = r.spent || part.spent
	r.unread = r.unread || part.unread
	if r.spent || r.unread {
		return svgPaintAt{}
	}
	return svgPaintAt{func(px, py int) (int, int32) {
		dx, dy := float64(px)+0.5, float64(py)+0.5
		x := (float64(inverse[0]*dx) + float64(inverse[2]*dy) + inverse[4] - cell[0]) / cell[2]
		y := (float64(inverse[1]*dx) + float64(inverse[3]*dy) + inverse[5] - cell[1]) / cell[3]
		column := min(w-1, int(float64((x-math.Floor(x))*float64(w))))
		row := min(h-1, int(float64((y-math.Floor(y))*float64(h))))
		return plane.colorAt(row*w + column)
	}, 20}
}

// colorAt returns the alpha and the color of a pixel of the plane.
func (plane *svgDrawnPlane) colorAt(i int) (int, int32) {
	alpha := int64(plane.channels[0][i])
	if alpha == 0 {
		return 0, 0
	}
	c := int32(0)
	for k := 1; k < 4; k++ {
		c = c<<8 | int32(min(255, (int64(plane.channels[k][i])*255+alpha/2)/alpha))
	}
	return int(alpha), c
}

// svgMaxShownCells is the most cells of a pattern that are drawn one by one.
const svgMaxShownCells = 9

// drawnCells draws the cells of the pattern, that many across and down from the
// one of the column and the row, in the box that is shown, in the pixels of the raster, and returns the paint
// of them.
func (r *svgRaster) drawnCells(f *svgPatternFill, m [6]float64, columns, rows int, column, row float64,
	shown svgBox) svgPaintAt {
	toTile, ok := svgFiniteInverse(f.tile.matrix)
	if !ok {
		return svgPaintAt{}
	}
	plane := r.newPlane(true)
	for i := 0; i < columns*rows && !r.spent; i++ {
		x := float64((column + float64(i%columns)) * f.cell[2])
		y := float64((row + float64(i/columns)) * f.cell[3])
		part := *r
		part.matrix = svgMultiply(svgMultiply(m, [6]float64{1, 0, 0, 1, x, y}), toTile)
		part.scale = math.Sqrt(math.Abs(float64(part.matrix[0]*part.matrix[3]) - float64(part.matrix[1]*part.matrix[2])))
		part.outerClips, part.tiles, part.clips = 0, nil, make(map[*svgPath][]uint16)
		if part.maxTile == 0 {
			part.maxTile = svgMaxTilePixels
		}
		part.maxTile = max(64, part.maxTile/2)
		drawn := part.newPlane(true)
		part.draw(drawn, svgChosen(f.tile.paths))
		r.spent = r.spent || part.spent
		r.unread = r.unread || part.unread
		if r.spent || r.unread {
			return svgPaintAt{}
		}
		left, top := f.cell[0]+x, f.cell[1]+y
		box := svgBox{left, top, left + f.cell[2], top + f.cell[3]}.within(shown)
		if box.isEmpty() {
			continue
		}
		cell := &svgPath{operations: box.operations(f.matrix)}
		cover := r.clipCover(cell)
		if r.spent {
			break
		}
		svgKeep(drawn, cover)
		svgOver(plane, drawn)
	}
	if r.spent {
		return svgPaintAt{}
	}
	width := r.width
	return svgPaintAt{func(px, py int) (int, int32) { return plane.colorAt(py*width + px) }, 20}
}

// svgMeanSize is how many pixels across and down the mean of a tile is taken of.
const svgMeanSize = 32

// meanOf returns the mean color of what a tile draws, and its alpha.
func (r *svgRaster) meanOf(f *svgPatternFill) (int32, float64) {
	if f.averaged {
		r.unread = r.unread || f.unread
		return f.mean, f.meanAlpha
	}
	cell := f.cell
	t := f.tile.matrix
	across, down := float64(t[0]*cell[2])/svgMeanSize, float64(t[3]*cell[3])/svgMeanSize
	if !(across > 0.0 && down > 0.0) {
		return color.Black, 0.0
	}
	part := &svgRaster{image: r.image, width: svgMeanSize, height: svgMeanSize, glyphs: r.glyphs,
		clips: make(map[*svgPath][]uint16),
		matrix: [6]float64{1.0 / across, 0, 0, 1.0 / down,
			-(float64(t[0]*cell[0]) + t[4]) / across, -(float64(t[3]*cell[1]) + t[5]) / down}}
	part.scale = math.Sqrt(float64(part.matrix[0] * part.matrix[3]))
	plane := part.newPlane(true)
	part.draw(plane, svgChosen(f.tile.paths))
	r.spent = r.spent || part.spent
	f.unread = part.unread
	r.unread = r.unread || f.unread
	if part.spent {
		return color.Black, 0.0
	}
	f.averaged = true
	var sums [4]int64
	for k, channel := range plane.channels {
		for _, value := range channel {
			sums[k] += int64(value)
		}
	}
	if sums[0] > 0 {
		for k := 1; k < 4; k++ {
			f.mean = f.mean<<8 | int32((sums[k]*255+sums[0]/2)/sums[0])
		}
		f.meanAlpha = float64(sums[0]) / (svgMeanSize * svgMeanSize * svgOne)
	}
	return f.mean, f.meanAlpha
}

// svgGradientSteps is how many colors a gradient is drawn in here.
const svgGradientSteps = 1024

// svgGradientTable holds the alpha and the color of each step of a gradient.
type svgGradientTable struct {
	alpha  int // Before the gradient
	color  int32
	alphas [svgGradientSteps + 1]int
	colors [svgGradientSteps + 1]int32
}

// svgGradientKey is a gradient, faded.
type svgGradientKey struct {
	gradient *svgGradient
	alpha    float64
}

// svgMaxGradientTables is how many of them are kept.
const svgMaxGradientTables = 256

// gradientTable works out the steps of a gradient.
func (r *svgRaster) gradientTable(g *svgGradient, alpha float64) *svgGradientTable {
	table := new(svgGradientTable)
	alphas, colors := &table.alphas, &table.colors
	r.spend(int64(20 * svgGradientSteps))
	first := g.stops[0]
	table.alpha, table.color = svgFixed(float64(alpha*first.opacity)), first.color&0xFFFFFF
	next := 0 // The first stop after the step
	for i := range colors {
		t := float64(float64(i) / svgGradientSteps)
		for next < len(g.stops) && g.stops[next].offset <= t {
			next++
		}
		a, b := g.stops[max(next-1, 0)], g.stops[min(next, len(g.stops)-1)]
		part := 0.0
		if b.offset > a.offset {
			part = (t - a.offset) / (b.offset - a.offset)
		}
		mix := func(from, to float64) float64 { return from + float64(part*(to-from)) }
		alphas[i] = svgFixed(float64(alpha * mix(a.opacity, b.opacity)))
		for shift := 16; shift >= 0; shift -= 8 {
			value := mix(float64(a.color>>shift&0xFF), float64(b.color>>shift&0xFF))
			colors[i] = colors[i]<<8 | int32(math.Floor(value+0.5))
		}
	}
	return table
}

// gradientPaint returns the paint of a gradient.
func (r *svgRaster) gradientPaint(f *svgGradientFill, alpha float64) svgPaintAt {
	g := f.gradient
	inverse, ok := svgFiniteInverse(svgMultiply(r.matrix, f.matrix))
	if !ok || g == nil {
		return svgSolid(color.Black, 0.0)
	}
	key := svgGradientKey{g, alpha}
	table := r.image.gradientTables[key]
	if table == nil {
		table = r.gradientTable(g, alpha)
		if r.image.gradientTables == nil || len(r.image.gradientTables) >= svgMaxGradientTables {
			r.image.gradientTables = make(map[svgGradientKey]*svgGradientTable)
		}
		r.image.gradientTables[key] = table
	}
	// The gradient from 0 to 1, without its copies
	c := f.coords
	cost := 20
	if g.radial {
		cost = 40
	}
	return svgPaintAt{func(px, py int) (int, int32) {
		dx, dy := float64(px)+0.5, float64(py)+0.5
		x := float64(inverse[0]*dx) + float64(inverse[2]*dy) + inverse[4]
		y := float64(inverse[1]*dx) + float64(inverse[3]*dy) + inverse[5]
		var t float64
		if g.radial {
			if t, ok = svgRadialAt(c, x, y); !ok {
				return 0, 0
			}
		} else {
			dx, dy := c[2]-c[0], c[3]-c[1]
			t = (float64((x-c[0])*dx) + float64((y-c[1])*dy)) / (float64(dx*dx) + float64(dy*dy))
		}
		if math.IsNaN(t) || math.IsInf(t, 0) {
			return 0, 0
		}
		if g.spread != svgSpreadPad {
			t -= float64(math.Floor(t/2.0) * 2.0)
			if t > 1.0 {
				if g.spread == svgSpreadReflect {
					t = 2.0 - t
				} else {
					t -= 1.0
				}
			}
		}
		if t < 0.0 { // Several stops can be at 0, the first of them for what is before it
			return table.alpha, table.color
		}
		i := int(math.Floor(float64(math.Min(1.0, t)*svgGradientSteps) + 0.5))
		return table.alphas[i], table.colors[i]
	}, cost}
}

// svgRadialAt returns where the point is in a radial gradient, from the first
// of its circles, 0, to the last, 1: the farthest circle it is on, or false for
// none.
func svgRadialAt(c []float64, x, y float64) (float64, bool) {
	dx, dy, dr := c[3]-c[0], c[4]-c[1], c[5]-c[2]
	px, py, r := x-c[0], y-c[1], c[2]
	// |p - t d| = r + t dr
	qa := float64(dx*dx) + float64(dy*dy) - float64(dr*dr)
	qb := float64(px*dx) + float64(py*dy) + float64(r*dr)
	qc := float64(px*px) + float64(py*py) - float64(r*r)
	if qa == 0.0 {
		if qb == 0.0 {
			return 0.0, false
		}
		t := qc / float64(2.0*qb)
		return t, r+float64(t*dr) >= 0.0
	}
	root := float64(qb*qb) - float64(qa*qc)
	if root < 0.0 {
		return 0.0, false
	}
	root = math.Sqrt(root)
	low, high := (qb-root)/qa, (qb+root)/qa
	if low > high {
		low, high = high, low
	}
	if r+float64(high*dr) >= 0.0 {
		return high, true
	}
	return low, r+float64(low*dr) >= 0.0
}

// drawPicture draws the picture of an image element. The colors of a JPEG are
// not read.
func (r *svgRaster) drawPicture(plane *svgDrawnPlane, path *svgPath) {
	alpha := svgFixed(float64(path.fillAlpha))
	paint := svgSolid(color.Black, float64(path.fillAlpha))
	data := path.picture.data
	colored := len(plane.channels) > 1
	if colored || data.alpha != nil || data.colorKeyMask != nil {
		samples := r.samplesOf(data)
		if samples == nil {
			r.unread = r.unread || colored
			return
		}
		inverse, ok := svgFiniteInverse(svgMultiply(r.matrix, path.picture.matrix))
		if !ok {
			return
		}
		w, h := float64(data.pixelWidth), float64(data.pixelHeight)
		// The pixels of the picture in one of these, across and down
		across := float64(math.Max(math.Abs(inverse[0]), math.Abs(inverse[2])) * w)
		down := float64(math.Max(math.Abs(inverse[1]), math.Abs(inverse[3])) * h)
		columns := int(math.Max(1.0, math.Min(svgPictureGrid, math.Ceil(across-0.001))))
		rows := int(math.Max(1.0, math.Min(svgPictureGrid, math.Ceil(down-0.001))))
		m := svgMultiply(r.matrix, path.picture.matrix)
		area := math.Abs(float64(m[0]*m[3]) - float64(m[1]*m[2]))
		if !r.spend(8 * int64(columns*rows+3) * int64(math.Min(area, float64(r.width*r.height)))) {
			return
		}
		paint.at = func(px, py int) (int, int32) {
			sum := svgPictureSum{samples: samples, width: data.pixelWidth, height: data.pixelHeight}
			for row := 0; row < rows; row++ {
				for column := 0; column < columns; column++ {
					dx := float64(px) + float64((float64(column)+0.5)/float64(columns))
					dy := float64(py) + float64((float64(row)+0.5)/float64(rows))
					x := float64((float64(inverse[0]*dx) + float64(inverse[2]*dy) + inverse[4]) * w)
					y := float64((float64(inverse[1]*dx) + float64(inverse[3]*dy) + inverse[5]) * h)
					if columns*rows > 1 || !data.interpolated { // Or as it is
						sum.add(int(math.Floor(math.Max(0.0, math.Min(w, x)))), int(math.Floor(math.Max(0.0, math.Min(h, y)))), 1.0)
						continue
					}
					x, y = math.Max(0.0, math.Min(w, x)-0.5), math.Max(0.0, math.Min(h, y)-0.5)
					left, top := math.Floor(x), math.Floor(y)
					x, y = x-left, y-top
					sum.add(int(left), int(top), float64((1.0-x)*(1.0-y)))
					sum.add(int(left)+1, int(top), float64(x*(1.0-y)))
					sum.add(int(left), int(top)+1, float64((1.0-x)*y))
					sum.add(int(left)+1, int(top)+1, float64(x*y))
				}
			}
			a, c := sum.mean()
			return svgTimes(alpha, a), c
		}
	}
	r.fill(plane, r.polygons(path.operations, svgIdentity), false, path.clips, paint)
}

// svgPictureGrid is how many pixels of a picture that is made smaller are read for
// one, across and down.
const svgPictureGrid = 8

// svgPictureSum adds up pixels of a picture.
type svgPictureSum struct {
	samples       *svgPictureSamples
	width, height int
	colors        [3]float64 // Times their alpha
	alpha, weight float64
}

func (sum *svgPictureSum) add(x, y int, weight float64) {
	at := min(y, sum.height-1)*sum.width + min(x, sum.width-1)
	sum.weight += weight
	if sum.samples.alpha != nil {
		weight = float64(weight * float64(sum.samples.alpha[at]))
	} else {
		weight = float64(weight * 255.0)
	}
	sum.alpha += weight
	for k := range sum.colors {
		sum.colors[k] += float64(weight * float64(sum.samples.colors[3*at+k]))
	}
}

// mean returns the alpha and the color of what was added.
func (sum *svgPictureSum) mean() (int, int32) {
	if !(sum.alpha > 0.0) {
		return 0, 0
	}
	c := int32(0)
	for _, v := range sum.colors {
		c = c<<8 | int32(math.Min(255.0, math.Floor(v/sum.alpha+0.5)))
	}
	return svgFixed(sum.alpha / sum.weight / 255.0), c
}

// drawText draws the glyphs of a text, as their outlines. A font with no
// outlines, as Helvetica, draws nothing here.
func (r *svgRaster) drawText(plane *svgDrawnPlane, path *svgPath) {
	text := path.text
	m := text.matrix
	scale := math.Sqrt(math.Abs(float64(m[0]*m[3]) - float64(m[1]*m[2])))
	for _, run := range text.runs {
		if run.drawn() == "" || !(run.fontSize > 0.0) || run.invisible {
			continue
		}
		r.fillLines(plane, path, run, svgUnderline|svgOverline)
		for pass := 0; pass < 2; pass++ {
			if (pass == 0) != run.strokeFirst {
				if run.fill == color.Transparent {
					continue
				}
				c, alpha := run.fill, run.fillAlpha
				var gradient *svgGradientFill
				spent := 0
				if run.fillGradient != nil {
					c, alpha, gradient = text.gradient(run.fillGradient, c, alpha, 0.0, &spent)
				}
				pattern := run.fillPattern
				if pattern != nil {
					if pattern = r.patternOf(text, pattern); pattern == nil {
						continue
					}
				}
				r.fillGlyphs(plane, text, run, nil, path.clips, r.paintOf(c, alpha, gradient, pattern))
			} else if run.stroke != color.Transparent {
				pen := &svgPen{width: float64(float64(run.strokeWidth) * scale), lineJoin: run.lineJoin,
					miterLimit: float64(run.miterLimit)}
				c, alpha := run.stroke, run.strokeAlpha
				var gradient *svgGradientFill
				spent := 0
				if run.strokeGradient != nil {
					c, alpha, gradient = text.gradient(run.strokeGradient, c, alpha,
						svgStrokeReach(run.strokeWidth, run.miterLimit), &spent)
				}
				pattern := run.strokePattern
				if pattern != nil {
					if pattern = r.patternOf(text, pattern); pattern == nil {
						continue
					}
				}
				r.fillGlyphs(plane, text, run, pen, path.clips, r.paintOf(c, alpha, gradient, pattern))
			}
		}
		r.fillLines(plane, path, run, svgLineThrough)
	}
}

// patternOf returns the pattern in the box of the text, made once for its runs, or
// nil for one that draws nothing.
func (r *svgRaster) patternOf(text *svgText, f *svgPatternFill) *svgPatternFill {
	key := svgTextPattern{text, f}
	pattern, made := r.image.textPatterns[key]
	if !made {
		if r.image.textPatterns == nil || len(r.image.textPatterns) >= svgMaxGradientTables {
			r.image.textPatterns = make(map[svgTextPattern]*svgPatternFill)
		}
		pattern = text.pattern(f)
		r.image.textPatterns[key] = pattern
	}
	return pattern
}

// svgTextPattern is a pattern of a text.
type svgTextPattern struct {
	text *svgText
	fill *svgPatternFill
}

// fillLines fills the lines of the kinds that are in another color than the run.
func (r *svgRaster) fillLines(plane *svgDrawnPlane, path *svgPath, run *svgTextRun, kinds int) {
	for i := range run.lines {
		line := &run.lines[i]
		if !line.own && line.kinds&kinds != 0 && line.fill != color.Transparent {
			r.fill(plane, r.polygons(run.linesOf(line, kinds), path.text.matrix), false, path.clips,
				r.paintOf(line.fill, line.alpha, nil, nil))
		}
	}
}

// fillGlyphs fills the glyphs of a run, or strokes them with the pen.
func (r *svgRaster) fillGlyphs(plane *svgDrawnPlane, text *svgText, run *svgTextRun, pen *svgPen,
	clips []*svgPath, paint svgPaintAt) {
	if operations := run.ownLines(); len(operations) > 0 {
		if pen != nil {
			r.fill(plane, r.strokes(operations, text.matrix, pen), false, clips, paint)
		} else {
			r.fill(plane, r.polygons(operations, text.matrix), false, clips, paint)
		}
	}
	r.eachGlyph(text, run, func(operations []*svgPathOp, m [6]float64) {
		if pen != nil {
			r.fill(plane, r.strokes(operations, m, pen), false, clips, paint)
		} else {
			r.fill(plane, r.polygons(operations, m), false, clips, paint)
		}
	})
}

// svgGlyphCost is the work of a glyph besides its points and pixels.
const svgGlyphCost = 2000

// eachGlyph calls draw with the outline of each glyph of the run and the matrix
// from it to the space of the image.
func (r *svgRaster) eachGlyph(text *svgText, run *svgTextRun, draw func(operations []*svgPathOp, m [6]float64)) {
	program := run.font.program
	if run.font.isCoreFont || run.font.isCJK || program == nil {
		return
	}
	outline, err := program.outlines()
	if err != nil {
		return
	}
	letters := run.letters
	if letters == nil {
		x := run.px
		clusters := svgClusters(run.drawn())
		letters = make([]svgLetter, len(clusters))
		for i, cluster := range clusters {
			letters[i] = svgLetter{text: cluster, x: float64(x), y: float64(run.py), cos: 1.0, stretch: 1.0}
			x += run.advance(clusters, i)
		}
	}
	size := float64(run.fontSize)
	for i := range letters {
		letter := &letters[i]
		at := svgMultiply(text.matrix, letter.matrix())
		along := 0.0
		codePoints, gids := make([]rune, 0, 1), make([]int, 0, 1)
		marked := false
		for _, c := range letter.text {
			if isJoinerOrRLM(c) || c == 0xFEFF || isIgnorable(c) {
				continue
			}
			codePoints, gids = append(codePoints, c), append(gids, glyphOf(run.font, c))
			marked = marked || isMark(c)
		}
		var offsets []int
		if marked && run.font.gpos != nil {
			offsets = markOffsets(run.font, codePoints, gids)
		}
		unit := size / float64(run.font.unitsPerEm)
		for k, gid := range gids {
			c := codePoints[k]
			dx, dy := along, 0.0
			if offsets != nil {
				dx += float64(float64(offsets[2*k]) * unit)
				dy = -float64(float64(offsets[2*k+1]) * unit)
			}
			m := svgMultiply(at, svgMultiply([6]float64{size, 0, 0, -size, dx, dy}, outline.matrixOf(gid)))
			r.spend(int64(svgGlyphCost))
			if operations := r.glyph(run.font, outline, gid); len(operations) > 0 {
				draw(operations, m)
			}
			along += float64(float64(run.font.advanceWidthOf(c))*size) / float64(run.font.unitsPerEm)
		}
	}
}

// glyph returns the outline of the glyph, in the units of its font.
func (r *svgRaster) glyph(font *Font, outline *glyphOutline, gid int) []*svgPathOp {
	key := svgGlyphKey{font, gid}
	operations, read := r.glyphs[key]
	if read {
		return operations
	}
	path, err := outline.outline(gid)
	if err == nil {
		b := new(svgBuilder)
		numbers := make([]float64, 0, 6)
		// The contours are written to be filled, which closes them. A stroke has
		// their last line only when they are closed here.
		closed := func() {
			if len(b.operations) > 0 {
				b.closePath()
			}
		}
		for _, token := range strings.Fields(path.operators) {
			switch token {
			case "m":
				closed()
				b.moveTo(numbers[0], numbers[1])
			case "l":
				b.lineTo(numbers[0], numbers[1])
			case "c":
				b.curveTo(numbers[0], numbers[1], numbers[2], numbers[3], numbers[4], numbers[5])
			default:
				number, _ := strconv.ParseFloat(token, 64)
				numbers = append(numbers, number)
				continue
			}
			numbers = numbers[:0]
		}
		closed()
		operations = b.operations
	}
	r.glyphs[key] = operations
	return operations
}

// svgFlattened is a subpath as points.
type svgFlattened struct {
	points [][2]float64
	corner []bool // The point is one of the path, not one between those of a curve
	closed bool
}

// flatten returns the subpaths of the operations as points, the matrix taking
// them to the space of the image.
func (r *svgRaster) flatten(operations []*svgPathOp, m [6]float64) []svgFlattened {
	subpaths := make([]svgFlattened, 0)
	var current *svgFlattened
	var last [2]float64
	at := func(x, y float32) [2]float64 {
		return [2]float64{
			float64(m[0]*float64(x)) + float64(m[2]*float64(y)) + m[4],
			float64(m[1]*float64(x)) + float64(m[3]*float64(y)) + m[5]}
	}
	add := func(point [2]float64, corner bool) {
		if current == nil {
			subpaths = append(subpaths, svgFlattened{points: [][2]float64{last}, corner: []bool{true}})
			current = &subpaths[len(subpaths)-1]
		}
		if !r.spend(1) {
			return
		}
		current.points = append(current.points, point)
		current.corner = append(current.corner, corner)
	}
	for _, op := range operations {
		to := at(op.x, op.y)
		switch op.cmd {
		case 'M':
			current = nil
			last = to
		case 'L':
			add(to, true)
			last = to
		case 'C':
			p1, p2 := at(op.x1, op.y1), at(op.x2, op.y2)
			// How far the curve is from its chords, in pixels
			bend := 0.0
			for k := range to {
				bend = math.Max(bend, math.Abs(last[k]-float64(2.0*p1[k])+p2[k]))
				bend = math.Max(bend, math.Abs(p1[k]-float64(2.0*p2[k])+to[k]))
			}
			if !(bend <= svgMaxCoordinate) { // Not finite too: it is left out, in coverage
				bend = 0.0
			}
			steps := int(math.Max(1.0, math.Min(64.0, math.Ceil(math.Sqrt(float64(float64(bend*r.scale)*8.0))))))
			x := [4]float64{last[0], p1[0], p2[0], to[0]}
			y := [4]float64{last[1], p1[1], p2[1], to[1]}
			for i := 1; i < steps; i++ {
				t := float64(i) / float64(steps)
				px, _ := svgCubicAt(x, t)
				py, _ := svgCubicAt(y, t)
				add([2]float64{px, py}, false)
			}
			add(to, true)
			last = to
		case 'Z':
			if current != nil {
				current.closed = true
				last = current.points[0]
				current = nil
			}
		}
	}
	return subpaths
}

// polygons returns the polygons that a fill of the operations is, in pixels.
func (r *svgRaster) polygons(operations []*svgPathOp, m [6]float64) [][][2]float64 {
	polygons := make([][][2]float64, 0)
	for _, subpath := range r.flatten(operations, m) {
		polygons = append(polygons, r.toPixels(subpath.points))
	}
	return polygons
}

// toPixels takes the points from the space of the image to the pixels.
func (r *svgRaster) toPixels(points [][2]float64) [][2]float64 {
	m := r.matrix
	for i, p := range points {
		points[i] = [2]float64{
			float64(m[0]*p[0]) + float64(m[2]*p[1]) + m[4],
			float64(m[1]*p[0]) + float64(m[3]*p[1]) + m[5]}
	}
	return points
}

// svgPen is what a path is stroked with, in the space of the image.
type svgPen struct {
	width      float64
	lineCap    capstyle.CapStyle
	lineJoin   joinstyle.JoinStyle
	miterLimit float64
	dashes     []float64
	phase      float64
	// The sum of the dashes, the one a subpath starts in and what is left of it
	started   bool
	sum, left float64
	first     int
}

// strokes returns the polygons that a stroke of the operations is, all of them
// the same way round: a rectangle for each line, and its joins and its caps.
func (r *svgRaster) strokes(operations []*svgPathOp, m [6]float64, pen *svgPen) [][][2]float64 {
	polygons := make([][][2]float64, 0)
	half := pen.width / 2.0
	if !(half > 0.0) || math.IsInf(half, 0) {
		return polygons
	}
	add := func(points ...[2]float64) {
		if !r.spend(int64(64 * len(points))) { // For its edges too
			return
		}
		points = r.toPixels(points)
		area := 0.0
		for i, p := range points {
			q := points[(i+1)%len(points)]
			area += float64(p[0]*q[1]) - float64(q[0]*p[1])
		}
		if area < 0.0 {
			slices.Reverse(points)
		}
		polygons = append(polygons, points)
	}
	round := func(p [2]float64) {
		b := new(svgBuilder)
		b.ellipse(p[0], p[1], half, half)
		for _, subpath := range r.flatten(b.operations, svgIdentity) {
			add(subpath.points...)
		}
	}
	// The unit vector from one point to the next
	direction := func(p, q [2]float64) [2]float64 {
		length := svgDistance(q[0]-p[0], q[1]-p[1])
		return [2]float64{(q[0] - p[0]) / length, (q[1] - p[1]) / length}
	}
	// The point that far along the direction and to the side of it
	from := func(p, d [2]float64, along, side float64) [2]float64 {
		return [2]float64{
			p[0] + float64(d[0]*along) - float64(d[1]*side),
			p[1] + float64(d[1]*along) + float64(d[0]*side)}
	}
	join := func(p, a, b [2]float64, corner bool) {
		turn := float64(a[0]*b[1]) - float64(a[1]*b[0])
		cos := float64(a[0]*b[0]) + float64(a[1]*b[1])
		if turn == 0.0 && cos > 0.0 {
			return
		}
		if corner && pen.lineJoin == joinstyle.Round {
			round(p)
			return
		}
		side := half
		if turn > 0.0 {
			side = -half // The outside of the turn
		}
		first, second := from(p, a, 0.0, side), from(p, b, 0.0, side)
		// The length of the miter to the width is 1 / sin(angle / 2)
		if square := (1.0 + cos) / 2.0; corner && pen.lineJoin == joinstyle.Miter && square > 0.0 &&
			1.0/square <= float64(pen.miterLimit*pen.miterLimit) {
			reach := float64(half*math.Abs(turn)) / (1.0 + cos)
			add(p, first, from(first, a, reach, 0.0), second)
			return
		}
		add(p, first, second)
	}
	for _, subpath := range r.flatten(operations, m) {
		for _, line := range r.dashed(pen, subpath) {
			if !r.spend(int64(16 * len(line.points))) {
				return polygons
			}
			// The points that are not where the one before is
			points, corner := line.points[:1], line.corner[:1]
			for i := 1; i < len(line.points); i++ {
				if line.points[i] != points[len(points)-1] {
					points, corner = append(points, line.points[i]), append(corner, line.corner[i])
				}
			}
			if line.closed && len(points) > 1 && points[len(points)-1] == points[0] {
				points, corner = points[:len(points)-1], corner[:len(corner)-1]
			}
			if len(points) < 2 {
				if pen.lineCap == capstyle.Round {
					round(points[0])
				} else if pen.lineCap == capstyle.ProjectingSquare {
					along := [2]float64{1.0, 0.0}
					add(from(points[0], along, -half, -half), from(points[0], along, half, -half),
						from(points[0], along, half, half), from(points[0], along, -half, half))
				}
				continue
			}
			count := len(points) - 1
			if line.closed {
				count++
			}
			var first, before [2]float64
			for i := 0; i < count; i++ {
				p, q := points[i], points[(i+1)%len(points)]
				d := direction(p, q)
				start, end := 0.0, 0.0
				if !line.closed && pen.lineCap == capstyle.ProjectingSquare {
					if i == 0 {
						start = -half
					}
					if i == count-1 {
						end = half
					}
				}
				add(from(p, d, start, -half), from(q, d, end, -half), from(q, d, end, half), from(p, d, start, half))
				if i == 0 {
					first = d
				} else {
					join(p, before, d, corner[i])
				}
				before = d
			}
			if line.closed {
				join(points[0], before, first, true)
			} else if pen.lineCap == capstyle.Round {
				round(points[0])
				round(points[len(points)-1])
			}
		}
	}
	return polygons
}

// dashed returns the dashes of the subpath, or the subpath itself without
// dashes, or with ones too short to be seen.
func (r *svgRaster) dashed(pen *svgPen, subpath svgFlattened) []svgFlattened {
	if !pen.started {
		pen.sum = 0.0 // As a subpath before may have been left without dashes
		for _, length := range pen.dashes {
			pen.sum += length
		}
	}
	sum := pen.sum
	if pen.dashes == nil || !(float64(sum*r.scale) >= 0.5) {
		return []svgFlattened{subpath}
	}
	points, corner := subpath.points, subpath.corner
	if subpath.closed {
		points, corner = append(points, points[0]), append(corner, true)
	}
	index, left := 0, pen.phase-float64(math.Floor(pen.phase/sum)*sum)
	if !pen.started { // Once, for all the subpaths
		for left > pen.dashes[index] || left > 0.0 && left == pen.dashes[index] {
			left -= pen.dashes[index]
			index = (index + 1) % len(pen.dashes)
		}
		pen.first, pen.left, pen.started = index, pen.dashes[index]-left, true
	}
	index, left = pen.first, pen.left // Of the dash or the gap
	dashes := make([]svgFlattened, 0)
	begin := func(p [2]float64) {
		dashes = append(dashes, svgFlattened{points: [][2]float64{p}, corner: []bool{true}})
	}
	if index%2 == 0 {
		begin(points[0])
	}
	add := func(p [2]float64, corner bool) {
		dash := &dashes[len(dashes)-1]
		dash.points, dash.corner = append(dash.points, p), append(dash.corner, corner)
	}
	// Goes that far along a line without its dashes
	skip := func(distance float64) {
		distance -= float64(math.Floor(distance/sum) * sum)
		for distance > left && r.spend(1) {
			distance -= left
			index = (index + 1) % len(pen.dashes)
			left = pen.dashes[index]
		}
		left -= distance
	}
	near := svgBox{0.0, 0.0, float64(r.width), float64(r.height)}
	if inverse, ok := svgFiniteInverse(r.matrix); ok {
		reach := float64(pen.width * math.Max(1.0, pen.miterLimit))
		near = near.around(inverse).wider(reach, reach)
	}
	for i := 1; i < len(points); i++ {
		p, q := points[i-1], points[i]
		length := svgDistance(q[0]-p[0], q[1]-p[1])
		// The part of the line that is near the pixels
		t0, t1 := near.along(p, q)
		if !(t0 < t1) {
			skip(length)
			if index%2 == 0 {
				begin(q)
			}
			continue
		}
		at := float64(t0 * length)
		if t0 > 0.0 {
			skip(at)
			if index%2 == 0 {
				begin([2]float64{p[0] + float64(t0*(q[0]-p[0])), p[1] + float64(t0*(q[1]-p[1]))})
			}
		}
		end := float64(t1 * length)
		for end-at > left && r.spend(256) {
			at += left
			t := at / length
			cut := [2]float64{p[0] + float64(t*(q[0]-p[0])), p[1] + float64(t*(q[1]-p[1]))}
			if index%2 == 0 {
				add(cut, true)
			}
			index = (index + 1) % len(pen.dashes)
			left = pen.dashes[index]
			if index%2 == 0 {
				begin(cut)
			}
		}
		left -= end - at
		if t1 < 1.0 {
			if index%2 == 0 {
				add([2]float64{p[0] + float64(t1*(q[0]-p[0])), p[1] + float64(t1*(q[1]-p[1]))}, true)
			}
			skip(length - end)
			if index%2 == 0 {
				begin(q)
			}
		} else if index%2 == 0 {
			add(q, corner[i])
		}
	}
	return dashes
}

// along returns the part of the line from p to q that is in the box, as from
// where to where of it, 0 to 1, or the first past the second for none.
func (box svgBox) along(p, q [2]float64) (t0, t1 float64) {
	t0, t1 = 0.0, 1.0
	for k := range p {
		change := q[k] - p[k]
		if change == 0.0 {
			if p[k] < box[k] || p[k] > box[k+2] {
				return 1.0, 0.0
			}
			continue
		}
		a, b := (box[k]-p[k])/change, (box[k+2]-p[k])/change
		t0, t1 = math.Max(t0, math.Min(a, b)), math.Min(t1, math.Max(a, b))
	}
	return t0, t1
}

// svgFiniteInverse is svgInverse, of a matrix whose inverse has numbers that
// can be calculated with.
func svgFiniteInverse(m [6]float64) ([6]float64, bool) {
	inverse, ok := svgInverse(m)
	for _, v := range inverse {
		ok = ok && math.Abs(v) <= 1e100
	}
	return inverse, ok
}

// svgRows is how many rows of a pixel its coverage is measured in.
const svgRows = 4

// svgMaxCoordinate is the farthest point of what is drawn here, in pixels.
const svgMaxCoordinate = 1e9

// svgEdge is a side of a polygon, from its top to its bottom.
type svgEdge struct {
	from, to int // The rows it crosses, the last not
	x, step  float64
	winding  int
}

// coverage returns how much of each pixel the polygons cover, of the box of
// pixels they are in, whose left, top, width and height it returns.
func (r *svgRaster) coverage(polygons [][][2]float64, evenOdd bool) (cover []uint16, box [4]int) {
	if r.spent {
		return nil, box
	}
	edges := make([]svgEdge, 0)
	left, right := math.Inf(1), math.Inf(-1)
	top, bottom := r.height*svgRows, 0
	work := int64(0)
	for _, polygon := range polygons {
		for i, p := range polygon {
			if !(math.Abs(p[0]) <= svgMaxCoordinate && math.Abs(p[1]) <= svgMaxCoordinate) {
				return nil, box // As a path that a PDF cannot hold is not drawn
			}
			q := polygon[(i+1)%len(polygon)]
			winding := 1
			if p[1] > q[1] {
				p, q = q, p
				winding = -1
			}
			left, right = math.Min(left, math.Min(p[0], q[0])), math.Max(right, math.Max(p[0], q[0]))
			// The rows whose middle it crosses
			from := svgRowOf(p[1], r.height)
			to := svgRowOf(q[1], r.height)
			if from >= to {
				continue
			}
			step := (q[0] - p[0]) / (q[1] - p[1])
			x := p[0] + float64((float64((float64(from)+0.5)/svgRows)-p[1])*step)
			edges = append(edges, svgEdge{from, to, x, step / svgRows, winding})
			top, bottom = min(top, from), max(bottom, to)
			work += int64(to - from)
		}
	}
	if len(edges) == 0 {
		return nil, box
	}
	x0 := int(math.Max(0.0, math.Min(float64(r.width), math.Floor(left))))
	x1 := int(math.Max(0.0, math.Min(float64(r.width), math.Ceil(right))))
	y0, y1 := top/svgRows, (bottom+svgRows-1)/svgRows
	box = [4]int{x0, y0, x1 - x0, y1 - y0}
	if x0 >= x1 || !r.spend(work+int64(box[2])*int64(box[3])) {
		return nil, box
	}
	// By their first rows, those of one row in their order
	starts := make([]int, bottom-top+1)
	for _, edge := range edges {
		starts[edge.from-top+1]++
	}
	for i := 1; i < len(starts); i++ {
		starts[i] += starts[i-1]
	}
	inOrder := make([]svgEdge, len(edges))
	for _, edge := range edges {
		inOrder[starts[edge.from-top]] = edge
		starts[edge.from-top]++
	}
	edges = inOrder
	sums := make([]int32, box[2]*box[3])
	active := make([]svgEdge, 0)
	next := 0
	for row := top; row < bottom; row++ {
		kept := active[:0]
		for _, edge := range active {
			if edge.to > row {
				edge.x += edge.step
				kept = append(kept, edge)
			}
		}
		active = kept
		for next < len(edges) && edges[next].from == row {
			active = append(active, edges[next])
			next++
		}
		// Nearly in order already, or else sorted, which comes to the same order
		moves := 0
		for i := 1; i < len(active) && moves <= 8*len(active); i++ {
			for k := i; k > 0 && active[k].x < active[k-1].x; k-- {
				active[k], active[k-1] = active[k-1], active[k]
				moves++
			}
		}
		if moves > 8*len(active) {
			if !r.spend(int64(32 * len(active))) {
				return nil, box
			}
			sort.SliceStable(active, func(i, k int) bool { return active[i].x < active[k].x })
		}
		line := sums[(row/svgRows-y0)*box[2]:][:box[2]]
		winding := 0
		for i := 0; i+1 < len(active); i++ {
			winding += active[i].winding
			if winding != 0 && (!evenOdd || winding&1 != 0) {
				svgCover(line, active[i].x-float64(x0), active[i+1].x-float64(x0))
			}
		}
	}
	cover = make([]uint16, len(sums))
	for i, sum := range sums {
		cover[i] = uint16(min(svgOne, sum))
	}
	return cover, box
}

// svgRowOf returns the first row whose middle is at y or below it.
func svgRowOf(y float64, height int) int {
	return int(math.Max(0.0, math.Min(float64(height*svgRows), math.Ceil(float64(y*svgRows)-0.5))))
}

// svgCover adds what a row of pixels has from one x to another, in 256ths of a
// pixel, each a part of the svgRows rows that are together one.
func svgCover(line []int32, from, to float64) {
	const part = (svgOne + 1) / svgRows / 256
	limit := float64(len(line))
	a := int(math.Floor(float64(math.Max(0.0, math.Min(limit, from))*256.0) + 0.5))
	b := int(math.Floor(float64(math.Max(0.0, math.Min(limit, to))*256.0) + 0.5))
	if a >= b {
		return
	}
	first, last := a>>8, b>>8
	if first == last {
		line[first] += int32((b - a) * part)
		return
	}
	line[first] += int32((256 - a&0xFF) * part)
	for i := first + 1; i < last; i++ {
		line[i] += 256 * part
	}
	if b&0xFF != 0 {
		line[last] += int32((b & 0xFF) * part)
	}
}

// fill fills the polygons with the paint, inside the clip paths.
func (r *svgRaster) fill(plane *svgDrawnPlane, polygons [][][2]float64, evenOdd bool, clips []*svgPath,
	paint svgPaintAt) {
	cover, box := r.coverage(polygons, evenOdd)
	if cover == nil {
		return
	}
	for _, clip := range clips[min(r.outerClips, len(clips)):] {
		inside := r.clipCover(clip)
		if !r.spend(int64(box[2] * box[3])) {
			return
		}
		for y := 0; y < box[3]; y++ {
			row := inside[(box[1]+y)*r.width+box[0]:][:box[2]]
			for x, value := range row {
				i := y*box[2] + x
				cover[i] = uint16(svgTimes(int(cover[i]), int(value)))
			}
		}
	}
	if !r.spend(int64(paint.cost) * int64(box[2]) * int64(box[3])) {
		return
	}
	for i, value := range cover {
		if value == 0 {
			continue
		}
		x, y := box[0]+i%box[2], box[1]+i/box[2]
		alpha, rgb := paint.at(x, y)
		alpha = svgTimes(alpha, int(value))
		at := y*r.width + x
		rest := svgOne - alpha
		alphas := plane.channels[0]
		alphas[at] = uint16(svgTimes(int(alphas[at]), rest) + alpha)
		for k := 1; k < len(plane.channels); k++ {
			channel := plane.channels[k]
			value := int(rgb>>(24-8*k)&0xFF) * 257
			channel[at] = uint16(min(svgOne, svgTimes(int(channel[at]), rest)+svgTimes(value, alpha)))
		}
	}
}

// svgMaxClipPlanes is how many clip paths are kept, drawn.
const svgMaxClipPlanes = 8

// clipCover returns how much of each pixel is inside the clip path, read once.
func (r *svgRaster) clipCover(clip *svgPath) []uint16 {
	inside, read := r.clips[clip]
	if read {
		return inside
	}
	if len(r.clips) >= svgMaxClipPlanes {
		clear(r.clips) // A plane is as large as all that is drawn
	}
	plane := r.newPlane(false)
	paint := svgSolid(color.Black, 1.0)
	if len(clip.parts) == 0 {
		r.fill(plane, r.polygons(clip.operations, svgIdentity), clip.evenOdd, nil, paint)
	}
	for _, part := range clip.parts {
		for _, run := range part.text.runs {
			if run.clips() {
				r.fillGlyphs(plane, part.text, run, nil, nil, paint)
			}
		}
	}
	r.clips[clip] = plane.channels[0]
	return plane.channels[0]
}

// drawnPlane returns the pixels of the plane, drawn once.
func (r *svgRaster) drawnPlane(plane *svgPlane, paths []*svgPath, colored bool) *svgDrawnPlane {
	key := svgPlaneKey{plane, colored}
	if drawn := r.drawn[key]; drawn != nil {
		return drawn
	}
	result := r.newPlane(colored)
	r.drawn[key] = result
	var a, b *svgDrawnPlane
	if plane.a != nil {
		a = r.drawnPlane(plane.a, paths, colored)
	}
	if plane.b != nil {
		b = r.drawnPlane(plane.b, paths, false)
	}
	if r.spent {
		return result
	}
	// How far, in pixels: the pixels are upright in the space of the filter
	dx, dy := float64(plane.x*r.unit[0]), float64(plane.y*r.unit[1])
	switch plane.kind {
	case svgPlaneSource:
		r.draw(result, paths)
	case svgPlaneFlood:
		for i := range result.channels[0] {
			result.channels[0][i] = svgOne
		}
	case svgPlaneOffset:
		svgShift(result, a, r.width, r.height, dx, dy)
	case svgPlaneBlur:
		for k, channel := range a.channels {
			copy(result.channels[k], channel)
		}
		if colored && plane.linear {
			svgConvert(result, true)
		}
		for _, channel := range result.channels {
			r.blur(channel, dx, dy)
		}
		if colored && plane.linear {
			svgConvert(result, false)
		}
	case svgPlaneSpread:
		for k, channel := range a.channels {
			copy(result.channels[k], channel)
			r.spread(result.channels[k], dx, dy, plane.k[0] != 0.0)
		}
	case svgPlaneScale:
		k, c := plane.k[0], float64(plane.k[1]*svgOne)
		for n, channel := range a.channels {
			for i, value := range channel {
				if n > 0 { // The color, times the new alpha
					alpha := int(a.channels[0][i])
					if alpha > 0 {
						result.channels[n][i] = uint16(min(svgOne,
							(int64(value)*int64(result.channels[0][i])+int64(alpha/2))/int64(alpha)))
					}
					continue
				}
				scaled := math.Floor(float64(float64(value)*k) + c + 0.5)
				result.channels[0][i] = uint16(math.Max(0.0, math.Min(svgOne, scaled)))
			}
		}
	case svgPlaneIn, svgPlaneOut:
		for k, channel := range a.channels {
			for i, value := range channel {
				by := int(b.channels[0][i])
				if plane.kind == svgPlaneOut {
					by = svgOne - by
				}
				result.channels[k][i] = uint16(svgTimes(int(value), by))
			}
		}
	case svgPlaneArithmetic:
		k := plane.k
		for i := range result.channels[0] {
			va, vb := float64(a.channels[0][i])/svgOne, float64(b.channels[0][i])/svgOne
			value := float64(float64(k[0]*va)*vb) + float64(k[1]*va) + float64(k[2]*vb) + k[3]
			result.channels[0][i] = uint16(svgFixed(value))
		}
	}
	return result
}

// svgShift copies the plane moved by whole pixels.
func svgShift(to, from *svgDrawnPlane, width, height int, dx, dy float64) {
	moveX := int(math.Floor(math.Max(-1e6, math.Min(1e6, dx)) + 0.5))
	moveY := int(math.Floor(math.Max(-1e6, math.Min(1e6, dy)) + 0.5))
	first, last := max(0, moveX), min(width, width+moveX)
	if first >= last {
		return
	}
	for k, channel := range from.channels {
		for y := max(0, moveY); y < min(height, height+moveY); y++ {
			copy(to.channels[k][y*width+first:y*width+last], channel[(y-moveY)*width+first-moveX:])
		}
	}
}

// svgConvert takes the colors of the plane from sRGB to linear RGB, or back.
func svgConvert(plane *svgDrawnPlane, linear bool) {
	for i, alpha := range plane.channels[0] {
		if alpha == 0 {
			continue
		}
		a := int64(alpha)
		for _, channel := range plane.channels[1:] {
			value := min(svgOne, (int64(channel[i])*svgOne+a/2)/a) // Not times the alpha
			if linear {
				value = int64(svgLinearized[(value+128)/257])
			} else {
				value = int64(svgFromLinear(int(value))) * 257
			}
			channel[i] = uint16((value*a + svgOne/2) / svgOne)
		}
	}
}

// blur blurs the channel by a standard deviation of so many pixels across and
// down: the mean of a box of pixels around each, three times, as SVG says a
// blur is near enough (Filter Effects, 9.12).
func (r *svgRaster) blur(channel []uint16, across, down float64) {
	one := func(boxes [][2]int, count, step, size, stride int) {
		if boxes == nil || !r.spend(int64(len(boxes)*(len(channel)+count*boxes[0][0]))) {
			return
		}
		// What a box spreads past the ends comes back in the next one
		before, after := 0, 0
		for _, box := range boxes {
			before, after = before+box[1], after+box[0]
		}
		line, next := make([]uint16, before+size+after), make([]uint16, before+size+after)
		for i := 0; i < count; i++ {
			clear(line)
			for k := 0; k < size; k++ {
				line[before+k] = channel[i*step+k*stride]
			}
			for _, box := range boxes {
				svgBoxBlur(next, line, box)
				line, next = next, line
			}
			for k := 0; k < size; k++ {
				channel[i*step+k*stride] = line[before+k]
			}
		}
	}
	if len(channel) > 0 {
		one(svgBoxes(across, r.width), r.height, r.width, r.width, 1)
		one(svgBoxes(down, r.height), r.width, 1, r.height, r.width)
	}
}

// svgBoxes returns the three boxes of a blur, how many pixels before each and
// after it, or none for a blur of nothing.
func svgBoxes(deviation float64, size int) [][2]int {
	// 3 * sqrt(2 * pi) / 4
	d := int(math.Floor(math.Min(float64(deviation*1.8799712059732503)+0.5, float64(2*size+1))))
	if d < 2 {
		return nil
	}
	half := d / 2
	if d%2 == 1 {
		return [][2]int{{half, half}, {half, half}, {half, half}}
	}
	return [][2]int{{half, half - 1}, {half - 1, half}, {half, half}}
}

// svgBoxBlur sets each pixel to the mean of those in the box around it, those
// past the ends being none.
func svgBoxBlur(to, from []uint16, box [2]int) {
	size := int64(box[0] + box[1] + 1)
	sum := int64(0)
	for i := 0; i < min(box[1], len(to)); i++ {
		sum += int64(from[i])
	}
	for i := range to {
		if i+box[1] < len(to) {
			sum += int64(from[i+box[1]])
		}
		if i-box[0]-1 >= 0 {
			sum -= int64(from[i-box[0]-1])
		}
		to[i] = uint16((sum + size/2) / size)
	}
}

// spread sets each pixel to the most of those so many pixels around it, or, to
// shrink what is drawn, to the least.
func (r *svgRaster) spread(channel []uint16, across, down float64, shrink bool) {
	line := make([]uint16, max(r.width, r.height))
	one := func(offset, stride, size int, radius float64) {
		reach := int(math.Floor(math.Min(radius, float64(size)) + 0.5))
		if reach > 0 {
			svgExtreme(line[:size], channel[offset:], stride, reach, shrink)
			for i := 0; i < size; i++ {
				channel[offset+i*stride] = line[i]
			}
		}
	}
	if !r.spend(int64(4 * len(channel))) {
		return
	}
	for y := 0; y < r.height; y++ {
		one(y*r.width, 1, r.width, across)
	}
	for x := 0; x < r.width; x++ {
		one(x, r.width, r.height, down)
	}
}

// svgExtreme sets each pixel to the most, or the least, of those within reach
// of it. Those that can still be it are kept in order in a queue.
func svgExtreme(to, from []uint16, stride, reach int, least bool) {
	value := func(i int) int { // Past the ends there is nothing
		v := 0
		if i >= 0 && i < len(to) {
			v = int(from[i*stride])
		}
		if least {
			return svgOne - v
		}
		return v
	}
	queue := make([]int, 0, len(to)+2*reach)
	head := 0
	for i := -reach; i < len(to)+reach; i++ {
		for len(queue) > head && value(queue[len(queue)-1]) <= value(i) {
			queue = queue[:len(queue)-1]
		}
		queue = append(queue, i)
		if queue[head] < i-2*reach {
			head++
		}
		if at := i - reach; at >= 0 {
			extreme := value(queue[head])
			if least {
				extreme = svgOne - extreme
			}
			to[at] = uint16(extreme)
		}
	}
}

// picture returns the plane as a picture: its alpha the soft mask of
// one color or of its own, or nil when there is nothing in it.
func (r *svgRaster) picture(plane *svgDrawnPlane, c int32) *ImageData {
	alpha := make([]byte, len(plane.channels[0]))
	drawn := false
	for i, value := range plane.channels[0] {
		alpha[i] = byte((int(value) + 128) / 257)
		drawn = drawn || alpha[i] != 0
	}
	if !drawn {
		return nil
	}
	data := &ImageData{imageType: imagetype.PNG, pixelWidth: r.width, pixelHeight: r.height,
		colorSpace: device.RGB, bitsPerComponent: 8, alpha: svgDeflated(alpha)}
	if len(plane.channels) == 1 {
		// A palette of the color alone
		data.palette = []byte{byte(c >> 16), byte(c >> 8), byte(c)}
		data.bitsPerComponent = 1
		data.data = svgDeflated(make([]byte, (r.width+7)/8*r.height))
		return data
	}
	pixels := make([]byte, 3*len(alpha))
	for i, a := range plane.channels[0] {
		if alpha[i] == 0 {
			continue
		}
		for k := 0; k < 3; k++ {
			value := (int64(plane.channels[k+1][i])*255 + int64(a)/2) / int64(a)
			pixels[3*i+k] = byte(min(255, value))
		}
	}
	data.data = svgDeflated(pixels)
	return data
}
