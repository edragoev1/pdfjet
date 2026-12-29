// svgtext.go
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
	"unicode/utf8"

	"github.com/edragoev1/pdfjet/v9/src/color"
	"github.com/edragoev1/pdfjet/v9/src/joinstyle"
)

// svgText is a text element of an SVG file, with its tspan elements: the runs
// of its characters, each with where it starts, if it says, and what it is
// drawn with. The runs are placed when the text is drawn, as their widths are
// those of the font it is drawn with.
type svgText struct {
	// The transform from the user space of the text element to the space of
	// the svg element, and after the svg element is drawn at its size, to the
	// space of the image.
	matrix   [6]float64
	viewport [2]float64 // Of the svg element it is in, in user units, for its gradients
	runs     []*svgTextRun

	// A tspan with a systemLanguage: an image is read before the language is
	// known, so all the runs are kept as they were read, and the ones drawn
	// are chosen, placed and collapsed when it is drawn.
	languages bool
	all       []*svgTextRun

	box    []*svgPathOp     // Two corners of its bounding box, once it is placed
	curve  *svgTextCurve    // The textPath being read, or nil
	places []*svgTextPlaces // Of the elements being read
	fit    *svgTextFit      // The textLength being read, or nil
}

// svgTextPlaces is where a text or a tspan element puts its characters, those in
// the elements in it among them: its x, y, dx, dy and rotate, one value for each
// character (SVG 1.1 section 10.5). The last rotate is that of the rest.
type svgTextPlaces struct {
	at     [4][]float64
	rotate []float64
	count  int // The characters placed so far
}

// svgTextFit is the textLength of an element, which its characters are spread or
// stretched to.
type svgTextFit struct {
	length float64
	glyphs bool        // The lengthAdjust: the glyphs are stretched too
	outer  *svgTextFit // That of an element around it, or nil
}

// svgTextFitted is the runs that a textLength is of, and whether they are fitted to
// it.
type svgTextFitted struct {
	first, end int
	depth      int
	fitted     bool
}

// svgTextLine is a text-decoration of a run: its lines, in the paint of the run,
// or in the color of the element around it that has them.
type svgTextLine struct {
	kinds int // svgUnderline and the like
	own   bool
	fill  int32
	alpha float32
}

const (
	svgUnderline = 1 << iota
	svgOverline
	svgLineThrough
)

// svgTextRun holds the characters of a text or a tspan element between the
// elements in it.
type svgTextRun struct {
	text           string
	x, y           float64 // Where the run starts, if it says, or NaN: a new chunk
	dx, dy         float64 // How far it moves from where the run before it ends
	fontSize       float32
	weight         int // The font-weight, 400 normal and 700 bold
	italic         bool
	family         int     // bundledSans, bundledSerif or bundledMono
	anchor         int     // 0 start, 1 middle, 2 end
	baseline       int     // svgBaselineMiddle and the like
	shift          float64 // The baseline-shift, upwards
	letterSpacing  float64
	wordSpacing    float64
	turn           float64          // The rotate of its characters, in degrees
	keepsSpaces    bool             // Its white space is not collapsed
	places         []*svgTextPlaces // Of its element and those around it, the closest last
	fit            *svgTextFit      // The textLength of the closest of them that has one, or nil
	lines          []svgTextLine    // Its text-decoration
	fill           int32
	stroke         int32
	fillAlpha      float32
	strokeAlpha    float32
	strokeWidth    float32         // In the user space of the text element
	fillGradient   *svgGradient    // The gradient the fill is, or nil
	strokeGradient *svgGradient    // The gradient the stroke is, or nil
	fillPattern    *svgPatternFill // The same of a pattern, without where its tiles are
	strokePattern  *svgPatternFill
	strokeFirst    bool
	miterLimit     float32
	lineJoin       joinstyle.JoinStyle
	invisible      bool        // It keeps its place in the text, and a clip path leaves it out
	choices        []svgChoice // Those of its element, and of the text
	read           string      // The text as read, of a text with languages

	// Where the run is placed: its start, on its baseline, and its width.
	px, py float32
	width  float32
	font   *Font

	// How far apart its characters are, besides their widths, and how much
	// wider than they are, as its spacing and its textLength ask
	spacing float64
	stretch float64

	// Of the characters in a textPath: its path, where px and py are along it
	// and off it
	curve *svgTextCurve
	// The characters placed one by one, on a path, turned or spaced, once they
	// are placed, or nil
	letters []svgLetter
}

// clips reports whether the run has glyphs for a clip path to clip with.
func (run *svgTextRun) clips() bool {
	return run.text != "" && run.fontSize > 0.0 && !run.invisible
}

// clips reports whether the text has glyphs for a clip path to clip with.
func (text *svgText) clips() bool {
	for _, run := range text.runs {
		if run.clips() {
			return true
		}
	}
	return false
}

// operations returns what a clip path writes for the text, as operations.
func (text *svgText) operations() int {
	count := 0
	for _, run := range text.runs {
		count += 1 + utf8.RuneCountInString(run.text)
	}
	return count
}

// keepRuns keeps the runs as they were read, for choose.
func (text *svgText) keepRuns() {
	text.all = append(text.all, text.runs...)
	for _, run := range text.all {
		run.read = run.text
	}
}

// choose makes the runs those of the language chosen, each where the moves of
// the elements chosen put it, and white space collapsed among them alone.
func (text *svgText) choose() {
	if text.all == nil {
		return
	}
	text.runs = make([]*svgTextRun, 0, len(text.all))
	for _, run := range text.all {
		if svgAreChosen(run.choices) {
			run.text = run.read
			text.runs = append(text.runs, run)
		}
	}
	text.collapseSpaces()
	text.spread()
}

// spread gives the characters the places of the elements they are in: a run is
// divided where a character has one, or a rotate, of its own. A character takes
// each of x, y, dx and dy from the element closest to it that has it, and a mark
// stays with its letter. It returns about how much it made, as operations.
func (text *svgText) spread() int {
	for _, run := range text.runs {
		for _, places := range run.places {
			places.count = 0
		}
	}
	made := 0
	runs := make([]*svgTextRun, 0, len(text.runs))
	for _, run := range text.runs {
		first := *run
		first.x, first.y, first.dx, first.dy, first.turn = math.NaN(), math.NaN(), 0.0, 0.0, 0.0
		part := &first
		start := 0
		runs = append(runs, part)
		cost := svgRunCost * (1 + len(run.lines))
		if run.fillGradient != nil || run.fillPattern != nil {
			cost += svgPaintCost
		}
		if run.strokeGradient != nil || run.strokePattern != nil {
			cost += svgPaintCost
		}
		if run.curve != nil { // Whose letters have their lines each
			made += svgRunCost * len(run.lines) * utf8.RuneCountInString(run.text)
		}
		for i, c := range run.text {
			at := [4]float64{math.NaN(), math.NaN(), 0.0, 0.0}
			turn := 0.0
			more := false
			for _, places := range run.places {
				for k, values := range places.at {
					if places.count < len(values) {
						more = true
						if !math.IsNaN(values[places.count]) {
							at[k] = values[places.count]
						}
					}
				}
				if len(places.rotate) > 0 {
					more = true
					turn = places.rotate[min(places.count, len(places.rotate)-1)]
				}
				places.count++
			}
			if !more { // None of the characters after it has either
				if part.turn == 0.0 {
					break
				}
			}
			if i > start && (isMark(c) || isJoinerOrRLM(c) || isIgnorable(c)) {
				continue
			}
			if i > 0 {
				if math.IsNaN(at[0]) && math.IsNaN(at[1]) && at[2] == 0.0 && at[3] == 0.0 &&
					turn == 0.0 && part.turn == 0.0 {
					continue
				}
				next := *run
				part.text = run.text[start:i]
				part = &next
				start = i
				runs = append(runs, part)
				made += cost
			}
			part.x, part.y, part.dx, part.dy, part.turn = at[0], at[1], at[2], at[3], turn
		}
		part.text = run.text[start:]
	}
	text.runs = runs
	return made
}

// svgRunCost is what a run counts for as operations, as it is as large as some.
const svgRunCost = 8

// svgPaintCost is what a gradient or a pattern of a run counts for: each run has
// its own.
const svgPaintCost = 50

// overlaps reports whether parts of the text are over each other: a fill and a
// stroke, or a line and the letters.
func (text *svgText) overlaps() bool {
	for _, run := range text.runs {
		if len(run.lines) > 0 || run.letterSpacing < 0.0 ||
			run.fill != color.Transparent && run.stroke != color.Transparent {
			return true
		}
	}
	return false
}

// svgSpaceReplacer makes the white space of XML spaces.
var svgSpaceReplacer = strings.NewReplacer("\r\n", " ", "\n", " ", "\r", " ", "\t", " ")

// collapseSpaces collapses the white space of the runs as a browser does: a
// newline or a tab is a space, spaces one after the other are one, and the
// text has none at its start and at its end.
func (text *svgText) collapseSpaces() {
	space := true // A space before the text: one at its start is left out
	for _, run := range text.runs {
		if run.keepsSpaces { // As xml:space="preserve" asks
			run.text = svgSpaceReplacer.Replace(run.text)
			if run.text != "" {
				space = strings.HasSuffix(run.text, " ")
			}
			continue
		}
		var buf strings.Builder
		for i := 0; i < len(run.text); i++ {
			ch := run.text[i]
			if ch == '\n' || ch == '\r' || ch == '\t' || ch == ' ' {
				if !space {
					buf.WriteByte(' ')
				}
				space = true
			} else {
				buf.WriteByte(ch)
				space = false
			}
		}
		run.text = buf.String()
	}
	for i := len(text.runs) - 1; i >= 0; i-- {
		run := text.runs[i]
		if strings.HasSuffix(run.text, " ") && !run.keepsSpaces {
			run.text = run.text[:len(run.text)-1]
			break
		}
		if run.text != "" {
			break
		}
	}
}

// place places the runs, in the user space of the text element, in the fonts
// they are given: each where it says or after the run before it, and each
// chunk, the runs from one that says where it starts to the next, moved by
// its width as its text-anchor asks. A textPath is a chunk too, whose x is along
// its path, whose dy is off it, and whose y is none; the text after it goes on
// from the end of the path.
func (text *svgText) place() {
	text.measure()
	x := 0.0
	y := 0.0
	chunk := 0     // The first run of the chunk
	drawn := false // A run before has characters
	down := 0.0    // How far dy moved the text before the first of them
	var curve *svgTextCurve
	for i, run := range text.runs {
		if i == 0 || !math.IsNaN(run.x) || !math.IsNaN(run.y) && run.curve == nil || run.curve != curve {
			text.anchor(chunk, i)
			chunk = i
		}
		if run.curve != curve {
			if run.curve == nil {
				x, y = curve.curve.endX, curve.curve.endY
			} else {
				y = down
				if drawn {
					x, y = 0.0, 0.0
				}
				x += run.curve.start
			}
			curve = run.curve
		}
		if !math.IsNaN(run.x) {
			x = run.x
			if curve != nil {
				x += curve.start
			}
		}
		if !math.IsNaN(run.y) && curve == nil {
			y = run.y
		}
		down += run.dy
		drawn = drawn || run.text != ""
		x += run.dx
		y += run.dy
		run.px = float32(x)
		run.py = float32(y) + run.baselineOffset() - float32(run.shift)
		x += float64(run.width)
	}
	text.anchor(chunk, len(text.runs))
	for _, run := range text.runs {
		if run.curve != nil || run.turn != 0.0 || run.isSpaced() {
			run.placeLetters()
		}
	}
	text.box = text.bounds()
}

// measure measures the runs in their fonts, with the spacing of their
// characters, and spreads or stretches those of an element with a textLength to
// it, those of an element in another first.
func (text *svgText) measure() {
	fits := make([]*svgTextFit, 0)
	all := make(map[*svgTextFit]*svgTextFitted)
	for i, run := range text.runs {
		run.letters = nil
		run.spacing = run.letterSpacing
		run.stretch = 1.0
		run.width = run.measured()
		for fit := run.fit; fit != nil; fit = fit.outer {
			of := all[fit]
			if of == nil {
				of = &svgTextFitted{first: i}
				for around := fit.outer; around != nil; around = around.outer {
					of.depth++
				}
				all[fit] = of
				fits = append(fits, fit)
			}
			of.end = i + 1
		}
	}
	slices.SortStableFunc(fits, func(a, b *svgTextFit) int { return all[b].depth - all[a].depth })
	for _, fit := range fits {
		text.fitRuns(fit, all)
	}
}

// fitRuns fits the runs of an element with a textLength to it: n characters have
// n - 1 spaces between them, those of an element in it that are fitted to a length
// of their own being one. One whose characters start again at an x of their own is
// left as it is.
func (text *svgText) fitRuns(fit *svgTextFit, all map[*svgTextFit]*svgTextFitted) {
	of := all[fit]
	// The end of the runs from k that are one, and whether they are fitted
	unit := func(k int) (int, bool) {
		end, fitted := k+1, false
		for inner := text.runs[k].fit; inner != fit; inner = inner.outer {
			if all[inner].fitted {
				end, fitted = all[inner].end, true
			}
		}
		return end, fitted
	}
	length := 0.0
	count := 0
	last := -1 // The last run with a text
	for k := of.first; k < of.end; {
		end, fitted := unit(k)
		drawn := false
		for ; k < end; k++ {
			run := text.runs[k]
			if run.text == "" {
				continue
			}
			if last >= 0 {
				if !math.IsNaN(run.x) || !math.IsNaN(run.y) {
					return
				}
				length += run.dx
			}
			length += float64(run.width)
			if !fitted {
				count += len(svgClusters(run.drawn()))
			}
			drawn = true
			last = k
		}
		if fitted && drawn {
			count++
		}
	}
	if count == 0 || !(length > 0.0) || !fit.glyphs && count == 1 {
		return
	}
	of.fitted = true
	stretch := fit.length / length
	extra := (fit.length - length) / float64(count-1)
	for k := of.first; k <= last; {
		end, fitted := unit(k)
		if fitted { // It keeps its length, and what is after it is moved
			width := 0.0
			final := -1
			for ; k < end; k++ {
				if text.runs[k].text != "" {
					width += float64(text.runs[k].width)
					final = k
				}
			}
			if final >= 0 && fit.glyphs {
				text.runs[final].width += float32(float64(width * (stretch - 1.0)))
			} else if final >= 0 && final != last {
				text.runs[final].width += float32(extra)
			}
			continue
		}
		run := text.runs[k]
		if fit.glyphs {
			run.stretch = stretch
			run.width = float32(float64(run.width) * stretch)
		} else {
			run.spacing += extra
			run.width = run.measured()
			if k == last {
				run.width -= float32(extra)
			}
		}
		k++
	}
}

// isSpaced reports whether the characters are not as far apart as in the font.
func (run *svgTextRun) isSpaced() bool {
	return run.spacing != 0.0 || run.wordSpacing != 0.0 || run.stretch != 1.0
}

// measured returns the width of the run, with the spacing of its characters.
func (run *svgTextRun) measured() float32 {
	if !run.isSpaced() {
		return run.font.StringWidth(run.fontSize, run.drawn())
	}
	width := 0.0
	clusters := svgClusters(run.drawn())
	for i := range clusters {
		width += run.spaced(clusters, i)
	}
	return float32(width)
}

// spaced returns how far the next of the characters is from one of them, with
// the spacing.
func (run *svgTextRun) spaced(clusters []string, i int) float64 {
	advance := float64(run.advance(clusters, i)) + run.spacing
	if clusters[i] == " " || clusters[i] == "\u00A0" {
		advance += run.wordSpacing
	}
	return float64(advance * run.stretch)
}

// The baselines of a text, by the font but for the middle ones and the hanging
// one, which are about where they are in the fonts of a browser.
const (
	svgBaselineAlphabetic = iota
	svgBaselineCentral
	svgBaselineHanging
	svgBaselineMiddle // Half of the height of an x
	svgBaselineMathematical
	svgBaselineBottom
	svgBaselineTop
)

// baselineOffset returns how far below its baseline the run is drawn.
func (run *svgTextRun) baselineOffset() float32 {
	switch run.baseline {
	case svgBaselineCentral:
		return float32(0.35 * run.fontSize)
	case svgBaselineHanging:
		return float32(0.8 * run.fontSize)
	case svgBaselineMiddle:
		return float32(0.26 * run.fontSize)
	case svgBaselineMathematical:
		return float32(0.5 * run.fontSize)
	case svgBaselineBottom:
		return -run.font.GetDescent(run.fontSize)
	case svgBaselineTop:
		return run.font.GetAscent(run.fontSize)
	}
	return 0.0
}

// decoration returns a line of the text-decoration of the run, one of the kinds,
// as a path in the space of the text, along the run or under each of its letters
// on a path. It is where a browser has it, and as thick.
func (run *svgTextRun) decoration(kind int) []*svgPathOp {
	thickness := float32(run.fontSize / 10.0)
	middle := thickness // Below the baseline by half of the line
	switch kind {
	case svgOverline:
		middle = float32(thickness/-2.0) - run.font.GetAscent(run.fontSize)
	case svgLineThrough:
		middle = float32(run.font.GetAscent(run.fontSize) / -3.0)
	}
	above, below := float32(thickness/2.0)-middle, float32(thickness/2.0)+middle
	b := new(svgBuilder)
	quad := func(m [6]float64, width float32) {
		for i, corner := range [4][2]float32{{0, -above}, {width, -above}, {width, below}, {0, below}} {
			x, y := svgTransform(m, corner[0], corner[1])
			if i == 0 {
				b.moveTo(float64(x), float64(y))
			} else {
				b.lineTo(float64(x), float64(y))
			}
		}
		b.closePath()
	}
	if run.curve == nil {
		quad([6]float64{1, 0, 0, 1, float64(run.px), float64(run.py)}, run.width)
		return b.operations
	}
	for i := range run.letters {
		quad(run.letters[i].matrix(), run.letters[i].width)
	}
	return b.operations
}

// anchor moves the runs of a chunk by its width as the text-anchor of its
// first run with text asks: the spaces before a tspan collapse to nothing.
func (text *svgText) anchor(from, to int) {
	if from >= to {
		return
	}
	anchor := text.runs[from].anchor
	for i := from; i < to; i++ {
		if text.runs[i].text != "" { // Of a width or not, as of a font-size of 0
			anchor = text.runs[i].anchor
			break
		}
	}
	moved := false // With a dx after the first characters
	first := true
	var start, left, right float64
	for i := from; i < to; i++ {
		run := text.runs[i]
		if run.text == "" {
			continue
		}
		x := float64(run.px)
		if first {
			start, left, right = x, x, x
		} else if run.dx != 0.0 {
			moved = true
		}
		first = false
		left, right = math.Min(left, x), math.Max(right, x+float64(run.width))
	}
	if moved {
		shift := start - left
		if anchor == 1 {
			shift = start - float64((left+right)/2.0)
		} else if anchor == 2 {
			shift = start - right
		}
		for i := from; i < to; i++ {
			text.runs[i].px += float32(shift)
		}
		return
	}
	if anchor == 0 {
		return
	}
	width := float32(0.0)
	for i := from; i < to; i++ {
		width += text.runs[i].width
	}
	shift := -width
	if anchor == 1 {
		shift = float32(-width / 2.0)
	}
	for i := from; i < to; i++ {
		text.runs[i].px += shift
	}
}

// drawn returns the characters of the run as its font draws them: a core
// font, which has no minus sign, draws the hyphen-minus for it, as the
// numbers of a chart are written with it.
func (run *svgTextRun) drawn() string {
	if run.font.isCoreFont {
		return strings.ReplaceAll(run.text, "−", "-")
	}
	return run.text
}

// gradient returns how a run of the text is drawn in the gradient: the color
// and the alpha, those given unless the gradient is one color, and the gradient
// itself, or nil when it is one color or cannot be drawn. The bounding box of a
// gradient in objectBoundingBox units is that of the whole text element, from
// the ascent to the descent of its fonts, once its runs are placed. spent is as
// in fill.
func (text *svgText) gradient(g *svgGradient, color int32, alpha float32, reach float64, spent *int) (
	int32, float32, *svgGradientFill) {
	state := newSVGState()
	state.matrix = text.matrix
	state.viewport = text.viewport
	f, ok := g.fill(&state, nil, text.box, reach, spent)
	if !ok {
		return color, alpha, nil
	}
	alpha = float32(float64(alpha) * f.alpha)
	if f.solid {
		return f.color, alpha, nil
	}
	return color, alpha, f
}

// pattern returns how a run of the text is drawn in the pattern of it, or nil
// when it cannot be. The bounding box is as for a gradient.
func (text *svgText) pattern(f *svgPatternFill) *svgPatternFill {
	if fill, ok := f.pattern.fill(text.matrix, text.viewport, text.box); ok {
		fill.tile = f.tile
		return fill
	}
	return nil
}

// bounds returns two corners of the bounding box of the text, once its runs are
// placed.
func (text *svgText) bounds() []*svgPathOp {
	first := true
	var x0, y0, x1, y1 float32
	for _, run := range text.runs {
		if run.drawn() == "" || !(run.fontSize > 0.0) {
			continue
		}
		for _, corner := range run.corners(run.font.GetAscent(run.fontSize), run.font.GetDescent(run.fontSize)) {
			if first || corner[0] < x0 {
				x0 = corner[0]
			}
			if first || corner[1] < y0 {
				y0 = corner[1]
			}
			if first || corner[0] > x1 {
				x1 = corner[0]
			}
			if first || corner[1] > y1 {
				y1 = corner[1]
			}
			first = false
		}
	}
	b := new(svgBuilder)
	b.moveTo(float64(x0), float64(y0))
	b.lineTo(float64(x1), float64(y1))
	return b.operations
}

// linesOf returns the lines of the text-decoration that are of the kinds, in the
// space of the text.
func (run *svgTextRun) linesOf(line *svgTextLine, kinds int) []*svgPathOp {
	operations := make([]*svgPathOp, 0)
	for _, kind := range [3]int{svgUnderline, svgOverline, svgLineThrough} {
		if line.kinds&kinds&kind != 0 {
			operations = append(operations, run.decoration(kind)...)
		}
	}
	return operations
}

// ownLines returns the lines that are in the paint of the run.
func (run *svgTextRun) ownLines() []*svgPathOp {
	var operations []*svgPathOp
	for i := range run.lines {
		if run.lines[i].own {
			operations = append(operations, run.linesOf(&run.lines[i], run.lines[i].kinds)...)
		}
	}
	return operations
}
