// svgtextpath.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

// Floating point: every float multiplication in this file is wrapped in
// float64(...) on purpose; see svgtext.go.

import (
	"math"
	"sort"
	"strings"

	"github.com/edragoev1/pdfjet/v9/src/xmlparser"
)

// svgCurve is the path of a textPath element, in the user space of its text:
// its lines and curves, each with how far along the path it starts.
type svgCurve struct {
	pieces     []svgCurvePiece
	length     float64
	endX, endY float64 // Where the text after the textPath goes on
	given      float64 // The pathLength of the path, or 0
}

// svgCurveSteps is how many chords the length of a curve is measured along.
const svgCurveSteps = 16

// svgCurvePiece is a line or a curve of a svgCurve.
type svgCurvePiece struct {
	x, y   [4]float64 // A line has two points
	line   bool
	start  float64 // How far along the path it starts
	length float64 // How long it is
}

// svgTextCurve is a textPath element: its path, and how far along it its text
// starts.
type svgTextCurve struct {
	curve *svgCurve
	start float64
}

// svgLetter is a character of a text on a path, with the marks on it: where it
// starts, on its baseline, which way it goes, and its width.
type svgLetter struct {
	text    string
	x, y    float64
	cos     float64
	sin     float64
	width   float32
	stretch float64 // How much wider than it is it is drawn
}

// svgTextPiece is a string of a text and the text matrix it is drawn with.
type svgTextPiece struct {
	text   string
	matrix [6]float32
}

// newSVGCurve returns the path of the operations, or nil for one of no length.
func newSVGCurve(operations []*svgPathOp) *svgCurve {
	curve := new(svgCurve)
	var x, y, startX, startY float64
	add := func(piece svgCurvePiece) {
		if !(piece.length > 0.0) || math.IsInf(piece.length, 0) {
			return // Nothing can be on it, and it has no direction
		}
		piece.start = curve.length
		curve.length += piece.length
		curve.pieces = append(curve.pieces, piece)
	}
	line := func(toX, toY float64) {
		add(svgCurvePiece{x: [4]float64{x, toX}, y: [4]float64{y, toY}, line: true, length: svgDistance(toX-x, toY-y)})
	}
	for _, op := range operations {
		toX, toY := float64(op.x), float64(op.y)
		switch op.cmd {
		case 'M':
			startX, startY = toX, toY
		case 'L':
			line(toX, toY)
		case 'C':
			piece := svgCurvePiece{x: [4]float64{x, float64(op.x1), float64(op.x2), toX},
				y: [4]float64{y, float64(op.y1), float64(op.y2), toY}}
			lengths := piece.lengths()
			piece.length = lengths[svgCurveSteps]
			add(piece)
		case 'Z':
			toX, toY = startX, startY
			line(toX, toY)
		}
		x, y = toX, toY
	}
	curve.endX, curve.endY = x, y
	if len(curve.pieces) == 0 || math.IsInf(curve.length, 0) {
		return nil
	}
	return curve
}

// svgDistance returns the length of the vector. Not math.Hypot, whose last bit
// is not the same in every port.
func svgDistance(x, y float64) float64 {
	return math.Sqrt(float64(x*x) + float64(y*y))
}

// lengths returns how far along the curve each of its chords starts, and how
// long the curve is.
func (piece *svgCurvePiece) lengths() (lengths [svgCurveSteps + 1]float64) {
	x, y := piece.x[0], piece.y[0]
	for i := 1; i <= svgCurveSteps; i++ {
		toX, toY, _, _ := piece.at(float64(i) / svgCurveSteps)
		lengths[i] = lengths[i-1] + svgDistance(toX-x, toY-y)
		x, y = toX, toY
	}
	return lengths
}

// at returns the point of the piece at t, from 0 to 1, and the way it goes
// there.
func (piece *svgCurvePiece) at(t float64) (x, y, dx, dy float64) {
	if piece.line {
		dx, dy = piece.x[1]-piece.x[0], piece.y[1]-piece.y[0]
		return piece.x[0] + float64(t*dx), piece.y[0] + float64(t*dy), dx, dy
	}
	x, dx = svgCubicAt(piece.x, t)
	y, dy = svgCubicAt(piece.y, t)
	return x, y, dx, dy
}

// svgCubicAt returns the value of a cubic curve at t, and how fast it changes.
func svgCubicAt(p [4]float64, t float64) (value, change float64) {
	mix := func(a, b float64) float64 { return a + float64(t*(b-a)) }
	a, b, c := mix(p[0], p[1]), mix(p[1], p[2]), mix(p[2], p[3])
	a, b = mix(a, b), mix(b, c)
	return mix(a, b), b - a
}

// at returns the point of the path that far along it, and the cosine and the
// sine of the way it goes there. It returns false before its start and past its
// end.
func (curve *svgCurve) at(distance float64) (x, y, cos, sin float64, ok bool) {
	if !(distance >= 0.0 && distance <= curve.length) {
		return 0.0, 0.0, 1.0, 0.0, false
	}
	i := sort.Search(len(curve.pieces), func(i int) bool { return curve.pieces[i].start > distance }) - 1
	piece := &curve.pieces[i]
	distance = math.Min(distance-piece.start, piece.length)
	t := distance / piece.length
	if !piece.line {
		lengths := piece.lengths()
		step := 1
		for step < svgCurveSteps && lengths[step] < distance {
			step++
		}
		chord := lengths[step] - lengths[step-1]
		t = float64(float64(step-1) / svgCurveSteps)
		if chord > 0.0 {
			t += float64((distance - lengths[step-1]) / chord / svgCurveSteps)
		}
	}
	x, y, dx, dy := piece.at(t)
	if dx == 0.0 && dy == 0.0 {
		// The end of a curve whose control point is there too
		near := t + 1e-3
		if t > 0.5 {
			near = t - 1e-3
		}
		_, _, dx, dy = piece.at(near)
	}
	length := svgDistance(dx, dy)
	if !(length > 0.0) {
		return x, y, 1.0, 0.0, true
	}
	return x, y, dx / length, dy / length, true
}

// textCurve returns the path of a textPath element and where its text starts on
// it, or nil for one with no path, whose text is not drawn: its path attribute,
// or the shape its href names, with the transform of the shape.
func (r *svgReader) textCurve(node *xmlparser.XMLNode, state *svgState) (*svgTextCurve, error) {
	reversed := strings.TrimSpace(svgAttribute(node, "side")) == "right"
	data, ok := node.Attribute("path")
	source := node
	if !ok {
		source = r.ids[svgHref(node)]
		if source == nil {
			return nil, nil
		}
	}
	key := svgCurveKey{source, reversed}
	curve, read := r.curves[key]
	if !read {
		name, attributes := source.LocalName(), map[string]string{"d": data}
		if ok {
			name = "path"
		} else {
			attributes, _ = svgAttributes(source)
		}
		path := newSVGState()
		path.viewport = state.viewport
		operations := shapeOperations(name, attributes, &path)
		if matrix, ok := parseSVGTransform(attributes["transform"], nil); ok {
			svgTransformAll(matrix, operations)
		}
		if reversed {
			operations = svgReversed(operations)
		}
		if curve = newSVGCurve(operations); curve != nil {
			if given, err := parseSVGLength(attributes["pathLength"]); err == nil && given > 0.0 {
				curve.given = float64(given)
			}
		}
		r.curves[key] = curve
	}
	if curve == nil {
		return nil, nil
	}
	start := 0.0
	offset := strings.TrimSpace(svgShort(svgAttribute(node, "startOffset")))
	if percent, found := strings.CutSuffix(offset, "%"); found {
		if value, err := parseSVGFloat(percent, 64); err == nil {
			start = float64(value/100.0) * curve.length
		}
	} else if value := svgTextLength(offset, state); !math.IsNaN(value) {
		start = value
		if curve.given > 0.0 {
			start = float64(value*curve.length) / curve.given
		}
	}
	if math.IsInf(start, 0) || math.IsNaN(start) {
		start = 0.0
	}
	return &svgTextCurve{curve, start}, nil
}

// svgCurveKey is what the path of a textPath is read once for.
type svgCurveKey struct {
	source   *xmlparser.XMLNode
	reversed bool
}

// placeLetters places the letters of the run, once the run is placed: on its
// path, as if that were a line, each with the middle of its width on the path and
// turned the way the path goes there, or in a line. One whose middle is before
// the start of the path or past its end is not drawn.
func (run *svgTextRun) placeLetters() {
	run.letters = make([]svgLetter, 0)
	clusters := svgClusters(run.drawn())
	along := float64(run.px)
	turnCos, turnSin := 1.0, 0.0
	if run.turn != 0.0 {
		turnSin, turnCos = math.Sincos(float64(run.turn * math.Pi / 180.0))
		turnSin, turnCos = svgSteady(turnSin), svgSteady(turnCos)
	}
	for i, cluster := range clusters {
		width := run.font.StringWidth(run.fontSize, cluster)
		letter := svgLetter{text: cluster, x: along, y: float64(run.py), cos: 1.0, width: width, stretch: run.stretch}
		half := float64(float64(float64(width)*run.stretch) / 2.0)
		middle := along + half
		along += run.spaced(clusters, i)
		if run.curve != nil {
			x, y, cos, sin, ok := run.curve.curve.at(middle)
			if !ok || cluster == " " {
				continue
			}
			down := float64(run.py)
			letter.cos, letter.sin = cos, sin
			letter.x = x - float64(cos*half) - float64(sin*down)
			letter.y = y - float64(sin*half) + float64(cos*down)
		}
		if run.turn != 0.0 {
			cos, sin := letter.cos, letter.sin
			letter.cos = float64(cos*turnCos) - float64(sin*turnSin)
			letter.sin = float64(sin*turnCos) + float64(cos*turnSin)
		}
		run.letters = append(run.letters, letter)
	}
}

// matrix returns the matrix from the space of the letter, where it starts at
// 0,0, to that of the text.
func (letter *svgLetter) matrix() [6]float64 {
	return [6]float64{float64(letter.cos * letter.stretch), float64(letter.sin * letter.stretch),
		-letter.sin, letter.cos, letter.x, letter.y}
}

// advance returns how far the next of the characters is from one of them, the
// kerning between them in it.
func (run *svgTextRun) advance(clusters []string, i int) float32 {
	if i+1 == len(clusters) {
		return run.font.StringWidth(run.fontSize, clusters[i])
	}
	return run.font.StringWidth(run.fontSize, clusters[i]+clusters[i+1]) -
		run.font.StringWidth(run.fontSize, clusters[i+1])
}

// svgClusters returns the characters of the string, each with the marks, the
// joiners and what else is not drawn after it.
func svgClusters(text string) []string {
	clusters := make([]string, 0, len(text))
	start := 0
	for i, c := range text {
		if i > start && !isMark(c) && !isJoinerOrRLM(c) && !isIgnorable(c) {
			clusters = append(clusters, text[start:i])
			start = i
		}
	}
	if start < len(text) {
		clusters = append(clusters, text[start:])
	}
	return clusters
}

// corners returns the corners of the run, from above its baseline to below it,
// or those of each of its letters placed one by one, in the user space of the text.
func (run *svgTextRun) corners(above, below float32) [][2]float32 {
	if run.letters == nil {
		return [][2]float32{
			{run.px, run.py - above}, {run.px + run.width, run.py - above},
			{run.px, run.py + below}, {run.px + run.width, run.py + below}}
	}
	corners := make([][2]float32, 0, 4*len(run.letters))
	for i := range run.letters {
		letter := &run.letters[i]
		m := letter.matrix()
		for _, corner := range [4][2]float32{{0, -above}, {letter.width, -above}, {0, below}, {letter.width, below}} {
			x, y := svgTransform(m, corner[0], corner[1])
			corners = append(corners, [2]float32{x, y})
		}
	}
	return corners
}

// textPieces returns what is drawn of the run on the page: its characters, or
// each of its letters placed one by one.
func (image *SVGImage) textPieces(text *svgText, run *svgTextRun, page *Page) []svgTextPiece {
	if run.letters == nil {
		return []svgTextPiece{{run.drawn(), image.textMatrix(text.matrix, float64(run.px), float64(run.py), page)}}
	}
	pieces := make([]svgTextPiece, len(run.letters))
	for i := range run.letters {
		letter := &run.letters[i]
		m := svgMultiply(text.matrix, letter.matrix())
		m[4], m[5] = 0.0, 0.0
		pieces[i] = svgTextPiece{letter.text, image.textMatrix(m, 0.0, 0.0, page)}
		// Where it starts, as a run that is not on a path
		at := image.textMatrix(text.matrix, letter.x, letter.y, page)
		pieces[i].matrix[4], pieces[i].matrix[5] = at[4], at[5]
	}
	return pieces
}
