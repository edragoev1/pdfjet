// svgpattern.go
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
	"math"
	"slices"
	"strings"

	"github.com/edragoev1/pdfjet/v9/src/xmlparser"
)

// svgPattern is a pattern as its element and the patterns its href names give
// it: the element whose children are drawn, and where its tiles are.
type svgPattern struct {
	node         *xmlparser.XMLNode
	userSpace    bool    // patternUnits="userSpaceOnUse"
	fontSize     float32 // Of the pattern element, when its x, y, width or height is in its units
	contentInBox bool    // patternContentUnits="objectBoundingBox"
	x, y, w, h   string
	transform    [6]float64
	origin       string    // Its transform-origin, or ""
	viewBox      []float64 // Or nil
	aspect       string
}

// svgTile is what a pattern draws in a tile, read once for all the shapes it
// fills at about the same scale, and the matrix from its user space to that
// of the paths, which only scales and moves.
type svgTile struct {
	paths  []*svgPath
	matrix [6]float64
}

// svgTileKey is what the paths of a tile depend on.
type svgTileKey struct {
	node     *xmlparser.XMLNode
	scale    float64
	viewport [2]float64
}

// svgPatternFill is what a shape is filled or stroked with by a pattern: the
// tile, where it is in the user space of its content, its x, y, width and
// height, and the matrix from that space to the image.
type svgPatternFill struct {
	pattern *svgPattern
	tile    *svgTile
	cell    [4]float64
	matrix  [6]float64
	// The mean color of what a tile draws, and its alpha, once a filter needs it
	averaged  bool
	unread    bool // There is a picture in it, whose colors are not read
	mean      int32
	meanAlpha float64
}

// svgMinTile is the least width and height of a tile that is drawn, in points:
// a page of smaller ones would have a viewer draw hundreds of millions.
const svgMinTile = 0.0999999999 // Not 0.1, which the last bit of a sine would decide on

// readPatterns reads the patterns of the file, by their ids: each with the
// attributes it does not have, and the children when it has none, of the
// patterns its href names, up to ten of them, which may go round in a circle.
// A pattern of no children is none, and is left out.
func (r *svgReader) readPatterns() (map[string]*svgPattern, error) {
	patterns := make(map[string]*svgPattern)
	transforms := make(map[*xmlparser.XMLNode]*[6]float64)
	boxes := make(map[*xmlparser.XMLNode][]float64)
	links := make(svgLinks)
	for id, node := range r.ids {
		if node.LocalName() != "pattern" {
			continue
		}
		p := &svgPattern{transform: svgIdentity}
		given := make(map[string]string)
		haveTransform, haveBox := false, false
		chain := node
		for i := 0; i < 10 && chain != nil && chain.LocalName() == "pattern"; i++ {
			link := links.of(chain, r.ids)
			for _, name := range []string{"x", "y", "width", "height", "patternUnits", "patternContentUnits",
				"preserveAspectRatio"} {
				if _, found := given[name]; !found {
					if value, ok := link.values[name]; ok {
						given[name] = svgShort(value)
					}
				}
			}
			if value, ok := link.values["patternTransform"]; ok && !haveTransform {
				p.transform, haveTransform = svgTransformOf(transforms, chain, value)
			}
			if value, ok := link.values["viewBox"]; ok && !haveBox {
				box, read := boxes[chain]
				if !read {
					if numbers, err := parseSVGNumbers(value); err == nil && len(numbers) == 4 {
						box = numbers
					}
					boxes[chain] = box
				}
				p.viewBox = box
				haveBox = true
			}
			if p.node == nil && len(chain.Children()) > 0 {
				p.node = chain
			}
			chain = link.next
		}
		if p.node == nil {
			continue
		}
		p.x, p.y, p.w, p.h = given["x"], given["y"], given["width"], given["height"]
		var err error
		if p.fontSize, err = r.fontSizeOf(node, p.x, p.y, p.w, p.h); err != nil {
			return nil, err
		}
		p.userSpace = strings.TrimSpace(given["patternUnits"]) == "userSpaceOnUse"
		p.contentInBox = strings.TrimSpace(given["patternContentUnits"]) == "objectBoundingBox"
		p.aspect = given["preserveAspectRatio"]
		if p.transform != svgIdentity {
			properties, err := r.properties(node, "transform-origin")
			if err != nil {
				return nil, err
			}
			p.origin = svgShort(properties["transform-origin"])
		}
		patterns[id] = p
	}
	return patterns, nil
}

// svgTransformOf returns the transform of a gradient or a pattern element, or false
// for none or for one that is an error, which leaves it to the one it names, read
// once however many of them take it by href: N of them that name one of N
// transforms were N x N read, 20 s for 416 KB.
func svgTransformOf(read map[*xmlparser.XMLNode]*[6]float64, node *xmlparser.XMLNode, value string) ([6]float64, bool) {
	m, found := read[node]
	if !found {
		if given, ok := parseSVGTransform(value, nil); ok && strings.TrimSpace(value) != "" {
			m = &given
		}
		read[node] = m
	}
	if m == nil {
		return svgIdentity, false
	}
	return *m, true
}

// svgShort returns the value of an attribute that is a number or a word or two,
// or "" for one that is too long to be, which is read for each shape.
func svgShort(value string) string {
	if len(value) > 100 {
		return ""
	}
	return value
}

// fill returns how the shape of the operations, in the user space of the
// matrix, is filled with the pattern, without its tile, or false when it is
// not: for tiles of no size, a shape of no width or height for tiles in its
// bounding box, or a transform that flattens it.
func (p *svgPattern) fill(matrix [6]float64, viewport [2]float64, operations []*svgPathOp) (*svgPatternFill, bool) {
	f := &svgPatternFill{pattern: p}
	var bx, by, bw, bh float64
	if !p.userSpace || p.contentInBox && p.viewBox == nil {
		x0, y0, x1, y1, ok := svgBounds(operations)
		bx, by, bw, bh = x0, y0, x1-x0, y1-y0
		if !ok || !(bw > 0.0 && bh > 0.0) {
			return nil, false
		}
	}
	var x, y, w, h float64
	if p.userSpace {
		x = svgViewportLength(p.x, viewport[0], 0.0, p.fontSize)
		y = svgViewportLength(p.y, viewport[1], 0.0, p.fontSize)
		w = svgViewportLength(p.w, viewport[0], 0.0, p.fontSize)
		h = svgViewportLength(p.h, viewport[1], 0.0, p.fontSize)
	} else {
		x = bx + float64(svgFraction(p.x, 0.0)*bw)
		y = by + float64(svgFraction(p.y, 0.0)*bh)
		w = float64(svgFraction(p.w, 0.0) * bw)
		h = float64(svgFraction(p.h, 0.0) * bh)
	}
	if !(w > 0.0 && h > 0.0) {
		return nil, false
	}
	// The content starts at the corner of the tile, whatever its x and y
	transform := p.transform
	if p.origin != "" {
		moved := newSVGState()
		moved.viewport, moved.transform, moved.origin = viewport, p.transform, p.origin
		transform = moved.transformed()
	}
	m := svgMultiply(svgMultiply(matrix, transform), [6]float64{1, 0, 0, 1, x, y})
	f.cell = [4]float64{0, 0, w, h}
	if p.viewBox != nil {
		if !(p.viewBox[2] > 0.0 && p.viewBox[3] > 0.0) {
			return nil, false
		}
		sx, sy, tx, ty := svgFit(p.viewBox, w, h, p.aspect)
		m = svgMultiply(m, [6]float64{sx, 0, 0, sy,
			tx - float64(p.viewBox[0]*sx), ty - float64(p.viewBox[1]*sy)})
		f.cell = [4]float64{p.viewBox[0] - tx/sx, p.viewBox[1] - ty/sy, w / sx, h / sy}
	} else if p.contentInBox {
		m = svgMultiply(m, [6]float64{bw, 0, 0, bh, 0, 0})
		f.cell = [4]float64{0, 0, w / bw, h / bh}
	}
	f.matrix = m
	scale := f.scale()
	return f, scale > 1e-9 && scale < 1e9
}

// scale returns how much larger the content is in the image than in its user
// space.
func (f *svgPatternFill) scale() float64 {
	m := f.matrix
	return math.Sqrt(math.Abs(float64(m[0]*m[3]) - float64(m[1]*m[2])))
}

// patternFill returns how a shape is filled with the pattern, or nil when it is
// not drawn with it, as one that is being drawn is not in itself.
func (r *svgReader) patternFill(p *svgPattern, state *svgState, context *svgContext, operations []*svgPathOp) (
	*svgPatternFill, error) {
	if context != nil && context.box != nil {
		state, operations = context.state, context.box
	}
	if r.reusing[p.node] || r.drawing[p.node] {
		return nil, nil
	}
	f, ok := p.fill(state.matrix, state.viewport, operations)
	if !ok {
		return nil, nil
	}
	viewport := state.viewport
	if p.viewBox != nil {
		viewport = [2]float64{p.viewBox[2], p.viewBox[3]}
	} else if p.contentInBox {
		viewport = [2]float64{1.0, 1.0}
	}
	var err error
	f.tile, err = r.readTile(p, f.scale(), viewport, state)
	return f, err
}

// readTile reads what the pattern draws in a tile, as large as it is in the
// image or up to twice as large: its points are written in hundredths, and one
// tile is then that of shapes of about the same size.
func (r *svgReader) readTile(p *svgPattern, size float64, viewport [2]float64, state *svgState) (*svgTile, error) {
	scale := 1.0
	// The last bits of a size differ by the machine, as those of a sine do
	for float64(scale*1.000001) < size {
		scale = float64(scale * 2.0)
	}
	for float64(scale/2.0*1.000001) >= size {
		scale = scale / 2.0
	}
	key := svgTileKey{p.node, scale, viewport}
	if tile, ok := r.tiles[key]; ok {
		return tile, nil
	}
	base, _, err := r.stateOf(p.node, state)
	if err != nil {
		return nil, err
	}
	base.matrix = [6]float64{scale, 0, 0, scale, 0, 0}
	base.viewport = viewport
	base.choices = nil
	paths, err := r.drawApart(p.node, base)
	if err != nil {
		return nil, err
	}
	tile := &svgTile{paths: paths, matrix: base.matrix}
	r.image.clipShapes = append(r.image.clipShapes, paths...)
	r.image.tiles = append(r.image.tiles, tile)
	r.tiles[key] = tile
	return tile, nil
}

// stateOf returns the state of a mask or a pattern element, which inherits from
// the elements it is in, not from the one it is used by, and its attributes.
// Such an element is not displayed, and is itself neither moved, faded, clipped
// nor masked, as a browser has it.
func (r *svgReader) stateOf(node *xmlparser.XMLNode, state *svgState) (svgState, map[string]string, error) {
	defer r.rules.setCopied(r.rules.setCopied(nil))
	base := newSVGState()
	base.paints = state.paints
	base.gradients = state.gradients
	base.patterns = state.patterns
	base.choices = state.choices
	base.viewport = state.viewport
	elements := r.rules.withAncestors(node)
	if err := r.countOperations(len(elements)); err != nil {
		return base, nil, err
	}
	var attributes map[string]string
	for _, element := range elements {
		if err := r.countAttributes(element); err != nil {
			return base, nil, err
		}
		var order []string
		attributes, order = svgAttributes(element)
		var err error
		if base, err = elementState(base, r.colorMap, r.rules, element, attributes, order); err != nil {
			return base, nil, err
		}
	}
	base.hidden = false
	base.opacity = 1.0
	base.matrix = state.matrix
	return base, attributes, nil
}

// drawApart returns what the children of the element draw in the state, which
// is not added to the image.
func (r *svgReader) drawApart(node *xmlparser.XMLNode, state svgState) ([]*svgPath, error) {
	defer r.rules.setCopied(r.rules.setCopied(nil))
	image := r.image
	before := len(image.paths)
	outer := r.blended
	r.blended = false
	r.stack = append(r.stack, state)
	r.reusing[node] = true
	for _, child := range node.Children() {
		if err := r.draw(child, false); err != nil {
			return nil, err
		}
	}
	delete(r.reusing, node)
	r.stack = r.stack[:len(r.stack)-1]
	if r.blended { // With what is in it alone
		image.isolate(before)
	}
	r.blended = outer
	paths := slices.Clone(image.paths[before:])
	image.paths = image.paths[:before]
	return paths, nil
}

// paintPattern draws a fill or a stroke in the pattern: what paint draws, in a
// form whose color is a tiling pattern. What a tile draws is a form too, drawn
// once however many shapes have the pattern, each with a tiling of its own.
func (image *SVGImage) paintPattern(f *svgPatternFill, page *Page, stroke bool, paint func()) {
	m := f.matrix
	if len(f.tile.paths) == 0 || float64(f.cell[2]*math.Hypot(m[0], m[1])) < svgMinTile ||
		float64(f.cell[3]*math.Hypot(m[2], m[3])) < svgMinTile {
		return
	}
	inverse, ok := svgInverse(f.tile.matrix)
	if !ok {
		return
	}
	m = svgMultiply(m, inverse)
	// The tile is drawn as if it were the image, so its matrix goes from where
	// the image is on the page to there again
	left := float64(image.x)
	top := float64(page.height) - float64(image.y)
	matrix := []float32{
		float32(m[0]), float32(-m[1]), float32(-m[2]), float32(m[3]),
		float32(left - float64(m[0]*left) + float64(m[2]*top) + m[4]),
		float32(top + float64(m[1]*left) - float64(m[3]*top) - m[5]),
	}
	t := f.tile.matrix
	x := left + float64(t[0]*f.cell[0]) + t[4]
	y := top - (float64(t[3]*(f.cell[1]+f.cell[3])) + t[5])
	w := float64(t[0] * f.cell[2])
	h := float64(t[3] * f.cell[3])
	bbox := []float32{float32(x), float32(y), float32(x + w), float32(y + h)}
	steps := []float32{float32(w), float32(h)}
	for _, v := range slices.Concat(matrix, bbox, steps) {
		if !page.canHold(v) {
			return
		}
	}
	box, ok := image.formBox(page)
	if !ok {
		return
	}
	content := image.drawnTiles[f.tile]
	if content == nil {
		paths := f.tile.paths
		if len(image.switches) > 0 {
			paths = svgChosen(paths)
		}
		inTile, outer := image.inTile, image.outerClips
		image.inTile, image.outerClips = true, 0
		tileBox, _ := image.formBox(page)
		page.beginForm()
		if !page.pdf.isPDFA1() {
			// The opacity of the shape is that of the tiling, not of the tile too
			page.SetGraphicsState(NewGraphicsState())
		}
		image.drawPaths(paths, page)
		content = page.endForm(tileBox, "")
		image.inTile, image.outerClips = inTile, outer
		image.drawnTiles[f.tile] = content
	}
	page.beginForm()
	if matrix[1] != 0.0 || matrix[2] != 0.0 {
		// The bounding box clips a tile, but not every viewer clips one that is
		// turned: what is outside it by more than an edge covered the next tiles
		const edge = 0.25
		page.MoveTo(float32(x-edge), float32(float64(page.height)-(y+h+edge)))
		page.LineTo(float32(x+w+edge), float32(float64(page.height)-(y+h+edge)))
		page.LineTo(float32(x+w+edge), float32(float64(page.height)-(y-edge)))
		page.LineTo(float32(x-edge), float32(float64(page.height)-(y-edge)))
		page.ClipPath()
	}
	page.drawForm(content)
	tiling := page.endTiling(bbox, steps, matrix)
	page.beginForm()
	page.setTiling(tiling, stroke)
	paint()
	page.drawForm(page.endForm(box, ""))
}

// meanOf returns the mean color of what a tile of the pattern draws, or false
// when it draws nothing, or the given color for a tile with a picture, whose
// colors are not read.
func (image *SVGImage) meanOf(f *svgPatternFill, given int32, page *Page) (int32, bool) {
	r := &svgRaster{image: image, glyphs: make(map[svgGlyphKey][]*svgPathOp)}
	c, alpha := r.meanOf(f)
	if r.spent {
		page.pdf.fail(svgTooManyFilters)
		return c, false
	}
	if r.unread {
		return given, true
	}
	return c, alpha > 0.0
}
