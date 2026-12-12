// textframe.go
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

	"github.com/edragoev1/pdfjet/v9/src/alignment"
	"github.com/edragoev1/pdfjet/v9/src/color"
	"github.com/edragoev1/pdfjet/v9/src/internal/single"
	"github.com/edragoev1/pdfjet/v9/src/pagesize"
	"github.com/edragoev1/pdfjet/v9/src/structelem"
)

// TextFrame is paragraphs of text lines, wrapped at the width of the frame,
// with an optional border. A frame with a height draws as much of the text as
// fits and keeps the rest for the next frame, so text flows from frame to
// frame. A frame without a height draws all of the text. Drawing consumes the
// text: a second DrawOn draws what is left, so build a new frame to draw the
// same text again.
//
// Use a TextFrame for text that continues from one frame to the next: the
// columns of an article, or the pages of a long text. Use a TextColumn to
// draw paragraphs in one place, with justified text or a rotation, and a
// TextBlock for one run of text in one font. Please see Example_14 and
// Example_15.
// TextFrameListener is told of each line of text as a TextFrame draws it: the
// line as drawn, its text, font, size and color, at x, the left of its first
// letter, and y, its baseline; and the text line of the paragraph it is a
// piece of, or nil for a list's label, so that a program can tell which of
// its text a point on the page is (hit testing). The pieces of a source are
// drawn in the order of its text, whole words, or a word cut at a soft hyphen
// (ending with a hyphen) or where it does not fit.
//
// Two things to know when matching the pieces with their sources: a space at
// the start of a text line (before a bold word, say) is drawn at the end of
// the piece before it, so it comes with the source before; and a word's soft
// hyphens (U+00AD) where it is not broken stay in the text of its piece, drawn
// as nothing.
type TextFrameListener func(line *TextLine, x, y float32, source *TextLine)

type TextFrame struct {
	paragraphs    []*Paragraph
	listener      TextFrameListener
	lineSpacing   float32
	x, y, w, h    float32
	textBottom    float32 // The bottom of the text drawn by the last DrawOn
	border        bool
	borderColor   [3]float32
	borderWidth   float32
	borderPattern string
	// The text line that sets the grid of the lines, found the first time
	// the frame places a row, and whether it was looked for
	gridLine  *TextLine
	gridFound bool
	// The main text of the paragraph a row was last opened in, found once
	// for each paragraph: counting the characters of a long text line for
	// each frame it flows into made the time grow with its square
	leadOf   *Paragraph
	leadMain *TextLine

	// The text that is not drawn yet starts at this paragraph, at this text
	// line of the paragraph and at this token of the text line. The tokens are
	// nil when the text line has not been started.
	paragraphIndex int
	lineIndex      int
	tokens         []string
	tokenIndex     int

	// The paragraph whose structure element the text of the rows belongs to,
	// and the element. A paragraph is one element however many rows it takes;
	// one that the frame draws the rest of on another page gets an element of
	// its own there, since an element belongs to the page it is drawn on.
	elementParagraph *Paragraph
	element          *structElement
	// The paragraph that an earlier frame drew the start of and this one goes
	// on with, or nil: its label and its heading are not drawn or noted again.
	continuedParagraph *Paragraph
	// Whether a list, and an item of it, are open: a run of paragraphs that
	// have a label is one list.
	inList bool
	inItem bool

	// The row of text being drawn: where the text goes next, whether the row
	// can take more text, whether the frame has a row yet, and where the next
	// row goes.
	xText, yText float32
	rowOpen      bool
	rowPlaced    bool
	// firstRow is true while the open row is the first of the frame.
	firstRow bool
	// The text line the row has room for: the row's first text line in the
	// first row of a frame or of a paragraph, whose ascent placed it; in the
	// rows after, the tallest text line of the row before, whose height set
	// the row's baseline. lowerRow and risesOutOfFrame measure a larger text
	// against it, so that rows of text with smaller inline code in it, at 0.9
	// of the size, are evenly apart wherever the code falls, and a larger word
	// still has its room.
	rowLine         *TextLine
	spacingLine     *TextLine  // The text line that set nextBaseline, for rowLine
	rowTallest      *TextLine  // The tallest text line of the row drawn last
	baseLine        *TextLine  // The paragraph's main text: its text line of the most characters
	baseOf          *Paragraph // The paragraph of baseLine
	nextBaseline    float32
	startsParagraph bool    // The next row starts a paragraph
	rowBottom       float32 // The bottom of the last row drawn
	// True when the row has room for the first word of the next text line,
	// which goes on from the last word of this one: see Paragraph.AddJoined.
	joinReserved bool
	// True when the next text line starts with the space after the last word
	// of this one: see Paragraph.spaceMovesToNext.
	leadingSpace bool
	// True when the row ends where a space moved to the next text line, and
	// the word that has it goes on the next row: the space is drawn after the
	// last word of the row, so that the word break is in the text.
	rowEndSpace bool

	// The text of the row being drawn, drawn when the row is complete, so that
	// it can be aligned: each part is a text line with some of its text.
	row []*rowPart
}

type rowPart struct {
	textLine        *TextLine
	text            string
	x               float32
	paragraph       *Paragraph
	startsParagraph bool // The first text of the paragraph
	endsTextLine    bool // The last text of the text line
}

// NewTextFrame creates a text frame from strings, one paragraph each, in the
// font at its size. An empty line separates the paragraphs.
func NewTextFrame(f1 *Font, inputList []string) *TextFrame {
	paragraphs := make([]*Paragraph, 0, len(inputList))
	for _, text := range inputList {
		paragraphs = append(paragraphs, NewParagraph().Add(NewTextLine(f1, text)))
	}
	return NewTextFrameFromParagraphs(paragraphs)
}

// NewTextFrameFromParagraphs creates a text frame from paragraphs of text
// lines. The lines of the frame are on a grid: each is one line of the main
// text of the frame lower than the one before, a line in a larger size, a
// heading, takes as many whole lines as it needs, and one empty line
// separates the paragraphs. So the lines of frames side by side line up, as
// the columns of a page.
func NewTextFrameFromParagraphs(paragraphs []*Paragraph) *TextFrame {
	return &TextFrame{
		paragraphs:    paragraphs,
		lineSpacing:   1,
		borderColor:   [3]float32{0.0, 0.0, 0.0},
		borderWidth:   0.5,
		borderPattern: "[] 0",
	}
}

// SetLocation sets the location of the top left corner of this text frame.
func (tf *TextFrame) SetLocation(x, y float32) Drawable {
	tf.x = x
	tf.y = y
	return tf
}

// SetWidth sets the width at which the lines wrap.
func (tf *TextFrame) SetWidth(w float32) *TextFrame {
	tf.w = w
	return tf
}

// SetHeight sets the height of this text frame. With a height of 0, the
// default, the frame draws all of its text.
func (tf *TextFrame) SetHeight(h float32) *TextFrame {
	tf.h = h
	return tf
}

// GetWidth returns the width of this text frame.
func (tf *TextFrame) GetWidth() float32 {
	return tf.w
}

// GetHeight returns the height of this text frame.
func (tf *TextFrame) GetHeight() float32 {
	return tf.h
}

// SetListener sets the listener told of each line of text as it is drawn,
// or nil for none: not of the lines DrawOn(nil) only measures.
func (tf *TextFrame) SetListener(listener TextFrameListener) *TextFrame {
	tf.listener = listener
	return tf
}

// SetLineSpacing sets the space between the lines of a paragraph, as a
// factor of the font's own: 1 as the font has it, 1.5 half again as much,
// from 0.8 to 3; NaN is taken as 1. The empty line between paragraphs is
// one line of the same spacing.
func (tf *TextFrame) SetLineSpacing(lineSpacing float32) *TextFrame {
	if lineSpacing != lineSpacing {
		lineSpacing = 1
	}
	tf.lineSpacing = max(0.8, min(3, lineSpacing))
	return tf
}

// draw draws a line of text, a piece of the source, and tells the listener;
// not when the frame only measures (no page), as nothing is drawn then, and
// not of an empty piece, which draws nothing: the part a text line leaves at
// the end of a row when its first word goes on the next.
func (tf *TextFrame) draw(line *TextLine, source *TextLine, page *Page) {
	if tf.listener != nil && page != nil && line.text != "" {
		tf.listener(line, line.x+line.xOffset, line.y, source)
	}
	line.DrawOn(page)
}

// SetParagraphGap does nothing: one empty line separates the paragraphs,
// as the lines of a frame are on a grid of lines of its main text.
//
// Deprecated: the gap between paragraphs is one line, so that the lines of
// frames side by side line up.
func (tf *TextFrame) SetParagraphGap(paragraphGap float32) *TextFrame {
	return tf
}

// onGrid returns the baseline of the first line of the grid at or below the
// baseline: the grid of the frame's main text, whose first baseline is its
// ascent below the top of the frame, and the next ones its line advance apart.
// A baseline within a thousandth of a line below a line of the grid is on it.
func (tf *TextFrame) onGrid(baseline float32) float32 {
	line := tf.grid(nil)
	if line == nil {
		return baseline
	}
	step := tf.lineAdvance(line)
	if !(step > 0) {
		return baseline
	}
	origin := tf.y + line.font.GetAscent(line.fontSize)
	lines := float32(math.Ceil(float64(float32((baseline-origin)/step) - 0.001)))
	if !(lines > 0) {
		return origin
	}
	return origin + float32(lines*step)
}

// grid returns the text line of the grid, found the first time, or the text
// line given when the frame has no text.
func (tf *TextFrame) grid(textLine *TextLine) *TextLine {
	if !tf.gridFound {
		tf.gridLine = gridText(tf.paragraphs)
		tf.gridFound = true
	}
	if tf.gridLine == nil {
		return textLine
	}
	return tf.gridLine
}

// gridText returns the frame's main text: the first of its text lines in
// the font and the size that most of its characters are in, or nil for a
// frame of no text.
func gridText(paragraphs []*Paragraph) *TextLine {
	type style struct {
		font *Font
		size float32
	}
	counts := make(map[style]int)
	var first []*TextLine
	for _, paragraph := range paragraphs {
		for _, line := range paragraph.lines {
			key := style{line.font, line.fontSize}
			if _, seen := counts[key]; !seen {
				first = append(first, line)
			}
			counts[key] += utf8.RuneCountInString(line.text)
		}
	}
	var best *TextLine
	most := -1
	for _, line := range first {
		if n := counts[style{line.font, line.fontSize}]; n > most {
			best, most = line, n
		}
	}
	return best
}

// SetBorders sets whether a border is drawn around this text frame.
func (tf *TextFrame) SetBorders(border bool) *TextFrame {
	tf.border = border
	return tf
}

// SetBorderColor sets the border color as a 0xRRGGBB value and draws a border
// around this text frame. color.Transparent removes the border.
func (tf *TextFrame) SetBorderColor(c int32) *TextFrame {
	if c == color.Transparent {
		tf.border = false
		return tf
	}
	return tf.SetBorderColorRGB(colorToRGB(c))
}

// SetBorderColorRGB sets the border color from red, green and blue values and
// draws a border around this text frame.
func (tf *TextFrame) SetBorderColorRGB(borderColor [3]float32) *TextFrame {
	tf.borderColor = borderColor
	tf.border = true
	return tf
}

// SetBorderWidth sets the border width.
func (tf *TextFrame) SetBorderWidth(borderWidth float32) *TextFrame {
	tf.borderWidth = borderWidth
	return tf
}

// SetBorderDashPattern sets the dash pattern of the border, for example "[3] 0".
func (tf *TextFrame) SetBorderDashPattern(borderPattern string) *TextFrame {
	tf.borderPattern = borderPattern
	return tf
}

// GetTextBottom returns the y coordinate of the bottom of the text drawn by the
// last DrawOn, or measured by it with no page: where what comes under the text
// goes. DrawOn returns the bottom of the frame when the frame has a height, and
// this the bottom of the text in it. It is 0 before the first DrawOn.
func (tf *TextFrame) GetTextBottom() float32 {
	return tf.textBottom
}

// HasMoreText returns true if some of the text has not been drawn yet.
func (tf *TextFrame) HasMoreText() bool {
	return tf.paragraphIndex < len(tf.paragraphs)
}

// DrawOnPages draws the text on as many new pages as it needs, at the location
// and the width of this frame on each: a whole book, page after page. The
// height of the frame is the height of the text on each page; a frame without
// one reaches down to the margin its location leaves at the top, so text at
// 72, 72 keeps 72 points free at the bottom too. The pages are created
// detached and added to the list, so that a footer or a page number can be
// drawn on each before they are added to the PDF. A frame with no text left
// needs no page. It returns the x and y coordinates of the bottom right corner
// of this frame on the last page.
func (tf *TextFrame) DrawOnPages(pdf *PDF, pages *[]*Page, pageSize pagesize.PageSize) [2]float32 {
	xy := [2]float32{tf.x + tf.w, tf.y}
	height := tf.h
	if !finite(tf.x, tf.y, tf.w, tf.h) {
		// No word is placed at NaN, and pages were made until the memory
		// ran out (review of 12 October 2026, F4)
		pdf.fail("The text frame's location and size must be numbers, not NaN or infinite.")
		return xy
	}
	if height <= 0 && pageSize.GetHeight()-float32(2*tf.y) <= 0 {
		// A frame in the bottom half of the page leaves no height above the
		// margin, and a frame with no height would draw all of the text on
		// the first page, past its bottom edge.
		pdf.fail("The text frame has no height and is in the bottom half of the page: " +
			"set its height, or put it higher on the page.")
		return xy
	}
	defer func() { tf.h = height }()
	for tf.HasMoreText() {
		page := NewPageDetached(pdf, pageSize)
		*pages = append(*pages, page)
		if height <= 0 {
			tf.h = page.height - float32(2*tf.y)
		}
		// Each frame draws at least a line, so the text always flows.
		xy = tf.DrawOn(page)
	}
	return xy
}

// DrawOn draws the text on the page: all of it when this frame has no height,
// or as much as fits in the height, keeping the rest for the next frame. The
// first line of a frame is drawn even when it does not fit, so the text always
// flows, and a word wider than the frame is broken. With no page nothing is
// drawn, the paragraphs get their coordinates and the text is kept. It returns
// the x and y coordinates of the bottom right corner of this frame, or of the
// text when the frame has no height; GetTextBottom gives the bottom of the text
// in either case.
func (tf *TextFrame) DrawOn(page *Page) [2]float32 {
	return tf.flow(page, page == nil)
}

// Skip skips the text that fits in this frame: goes past it as DrawOn(page)
// does, drawing nothing, so that the next DrawOn or Skip goes on after it.
// With SetHeight and HasMoreText it tells how much of the text a column of a
// height takes: for columns of one height, the text shared out evenly among
// them, the shortest height at which none is left. It returns what DrawOn
// returns.
func (tf *TextFrame) Skip() [2]float32 {
	return tf.flow(nil, false)
}

// flow draws the text on the page, or with none only places it; it keeps the
// text, where the frame started, when measured.
func (tf *TextFrame) flow(page *Page, measured bool) [2]float32 {
	if !finite(tf.x, tf.y, tf.w, tf.h) {
		// No word is placed at NaN, and the frame hung (the review of 30
		// October 2026)
		if page != nil {
			page.pdf.fail("The text frame's location and size must be numbers, not NaN or infinite.")
		}
		if !measured {
			tf.paragraphIndex = len(tf.paragraphs) // No more text to ask for
		}
		return [2]float32{tf.x + tf.w, tf.y}
	}
	startParagraph := tf.paragraphIndex
	startLine := tf.lineIndex
	continued := startLine > 0 || tf.tokens != nil
	var startTokens []string
	if measured && tf.tokens != nil {
		// Measured, not drawn, so the text is kept: copied only then, as for
		// every frame it made the time grow with the square of the words
		startTokens = make([]string, len(tf.tokens))
		copy(startTokens, tf.tokens)
	}
	startToken := tf.tokenIndex

	tf.elementParagraph = nil
	tf.element = nil
	tf.continuedParagraph = nil
	if continued {
		tf.continuedParagraph = tf.paragraphs[startParagraph]
	}
	bottom := tf.drawParagraphs(page)
	tf.closeList(page)
	tf.textBottom = bottom
	if tf.h > 0 {
		bottom = tf.y + tf.h
	}
	if tf.border {
		rect := NewRect(tf.x, tf.y, tf.w, bottom-tf.y)
		rect.SetBorderColorRGB(tf.borderColor)
		rect.SetBorderWidth(tf.borderWidth)
		rect.SetBorderDashPattern(tf.borderPattern)
		rect.DrawOn(page)
	}

	if measured {
		tf.paragraphIndex = startParagraph
		tf.lineIndex = startLine
		tf.tokens = startTokens
		tf.tokenIndex = startToken
	}
	return [2]float32{tf.x + tf.w, bottom}
}

// drawParagraphs draws the text that is left, as much of it as fits in the
// height of the frame, and returns the bottom of the text drawn: of the last
// row, also when the frame breaks inside a text line, whose rows drawn are
// below the last whole text line (the review of 28 October 2026).
func (tf *TextFrame) drawParagraphs(page *Page) float32 {
	tf.xText = tf.x
	tf.rowOpen = false
	tf.rowPlaced = false
	tf.firstRow = false
	tf.startsParagraph = false
	tf.joinReserved = false
	tf.leadingSpace = false
	tf.rowEndSpace = false
	tf.row = tf.row[:0]
	tf.rowBottom = tf.y
	bottom := tf.y
	for tf.paragraphIndex < len(tf.paragraphs) {
		paragraph := tf.paragraphs[tf.paragraphIndex]
		for tf.lineIndex < len(paragraph.lines) {
			textLine := paragraph.lines[tf.lineIndex]
			if !tf.rowOpen && !tf.openRow(textLine) {
				tf.drawRow(page, false)
				return max(bottom, tf.rowBottom)
			}
			if tf.lineIndex == 0 && tf.baseOf != paragraph {
				tf.baseLine = mainText(paragraph)
				tf.baseOf = paragraph
			}
			if tf.tokens == nil {
				if tf.lineIndex == 0 {
					paragraph.x1 = tf.x
					paragraph.y1 = tf.yText - textLine.font.GetAscent(textLine.fontSize)
					paragraph.xText = tf.xText
					paragraph.yText = tf.yText
				}
				tf.tokens = tf.tokenize(textLine)
				tf.tokenIndex = 0
			}
			if !tf.drawTokens(page, paragraph, textLine) {
				tf.drawRow(page, false)
				return max(bottom, tf.rowBottom)
			}
			paragraph.x2 = tf.xText
			paragraph.y2 = tf.yText + textLine.font.GetDescent(textLine.fontSize)
			bottom = paragraph.y2
			tf.tokens = nil
			tf.tokenIndex = 0
			tf.lineIndex++
			if textLine.lineBreaks > 0 && tf.lineIndex < len(paragraph.lines) {
				// A hard line break: the row ends here, as the last row of a
				// paragraph does, not justified, and the next text line
				// starts the next row, or a row lower for each more break,
				// as <br><br> leaves an empty row
				tf.drawRow(page, true)
				tf.xText = tf.x
				tf.rowOpen = false
				tf.spaceAfterRow(textLine)
				if textLine.lineBreaks > 1 {
					// Each empty row as far apart as the rows of text, with
					// the line spacing: without it an empty row was a row
					// at spacing 1, half the others' at spacing 2
					tf.nextBaseline += float32(float32(textLine.lineBreaks-1) * tf.lineAdvance(textLine))
				}
			}
		}
		tf.drawRow(page, true)
		tf.xText = tf.x
		tf.rowOpen = false
		if len(paragraph.lines) > 0 {
			// The next paragraph starts below the descent of this one, after the gap.
			lastLine := paragraph.lines[len(paragraph.lines)-1]
			descent := lastLine.font.GetDescent(lastLine.fontSize)
			// A larger text in the last row: the next paragraph under its
			// descent, the deeper
			if tallest := tf.tallerThanBase(); tallest != nil {
				descent = max(descent, tallest.font.GetDescent(tallest.fontSize))
			}
			tf.nextBaseline = tf.yText + descent
			tf.startsParagraph = true
		}
		tf.paragraphIndex++
		tf.lineIndex = 0
	}
	return max(bottom, tf.rowBottom)
}

// openRow starts a row of text for the text line, below the previous row or at
// the top of the frame. It returns false when the row does not fit in the
// height of the frame. The first row of a frame always fits, so the text keeps
// flowing.
func (tf *TextFrame) openRow(textLine *TextLine) bool {
	// The first row of a paragraph, or of the frame, is placed for the
	// paragraph's main text when it is larger than the text the row starts
	// with, inline code: placed for the code, the row was lowered for the
	// text after it, by a whole line of the grid.
	lead := textLine
	if (!tf.rowPlaced || tf.startsParagraph) && tf.paragraphIndex < len(tf.paragraphs) {
		if paragraph := tf.paragraphs[tf.paragraphIndex]; tf.leadOf != paragraph {
			tf.leadOf = paragraph
			tf.leadMain = mainText(paragraph)
		}
		if main := tf.leadMain; main != nil && main.fontSize > textLine.fontSize {
			lead = main
		}
	}
	baseline := tf.y + lead.font.GetAscent(lead.fontSize)
	if tf.rowPlaced {
		baseline = tf.nextBaseline
		if tf.startsParagraph {
			// The empty line, one line of the grid, then the ascent.
			baseline += tf.lineAdvance(tf.grid(textLine)) + lead.font.GetAscent(lead.fontSize)
		}
	}
	baseline = tf.onGrid(baseline)
	if tf.h > 0 && tf.rowPlaced &&
		(baseline+lead.font.GetDescent(lead.fontSize)) > (tf.y+tf.h) {
		return false
	}
	tf.xText = tf.x
	tf.yText = baseline
	tf.rowLine = lead
	if tf.rowPlaced && !tf.startsParagraph && tf.spacingLine != nil {
		tf.rowLine = tf.spacingLine
	}
	tf.rowOpen = true
	tf.firstRow = !tf.rowPlaced
	tf.rowPlaced = true
	tf.startsParagraph = false
	return true
}

// drawTokens draws the tokens of the text line that are left, wrapping them at
// the width of the frame. It returns false when a row does not fit in the
// height of the frame; the tokens that are left stay for the next frame.
func (tf *TextFrame) drawTokens(page *Page, paragraph *Paragraph, textLine *TextLine) bool {
	if tf.risesOutOfFrame(textLine) {
		return false
	}
	var buf strings.Builder
	var runLength float32
	// Found once: each looks through the text of the text lines, and a word
	// broken into rows comes here for every row
	joinsNextLine := paragraph.joinsPrevious(tf.lineIndex + 1)
	spaceMoves := !joinsNextLine && paragraph.spaceMovesToNext(tf.lineIndex)
	for tf.tokenIndex < len(tf.tokens) {
		if !tf.rowOpen && !tf.openRow(textLine) {
			return false
		}
		token := tf.tokens[tf.tokenIndex]
		// The last word of a text line that the next text line goes on from
		// has no space after it, and it is measured with the words joined to
		// it, so that the row does not break between them.
		last := (tf.tokenIndex == len(tf.tokens)-1)
		joinsNext := last && joinsNextLine
		// The space after the last word goes at the start of the next text
		// line when that one's space is narrower.
		spaceToNext := last && spaceMoves
		// The token with the space after it, made only when the token is
		// drawn whole: made for each row of a word broken into thousands of
		// rows, it copied the rest of the word each time
		text := func() string {
			if joinsNext || spaceToNext {
				return token
			}
			return token + single.Space
		}
		// The first word of a text line starts with the space the text line
		// before left to it, unless the word starts a row: when it does not
		// fit, the row is drawn and the word starts the next one, without it.
		leading := tf.leadingSpace && tf.tokenIndex == 0 && tf.xText > tf.x
		tf.leadingSpace = false
		if leading {
			token = single.Space + token
		}
		available := (tf.x + tf.w) - tf.xText
		// The first word of a text line joined to the word before it is in
		// the row already when that word made room for it.
		reserved := tf.joinReserved && tf.tokenIndex == 0
		tf.joinReserved = false
		// The token is measured without the space that follows it, as in
		// TextColumn: a row is as wide as the text it shows.
		tokenWidth := widthWithin(textLine, token, available-runLength)
		var joined float32
		if joinsNext {
			joined = tf.joinedWidth(paragraph, tf.lineIndex, runLength+tokenWidth, available)
		}
		if reserved || (runLength+tokenWidth+joined) <= available {
			text := text()
			buf.WriteString(text)
			runLength += textWidth(textLine, text)
			tf.tokenIndex++
			tf.joinReserved = joinsNext
			tf.leadingSpace = spaceToNext
			continue
		}
		if joinsNext && buf.Len() == 0 && tf.xText == tf.x &&
			(runLength+tokenWidth) <= available {
			// With the words joined to it the word is wider than the frame,
			// so they go on the next row.
			text := text()
			buf.WriteString(text)
			runLength += textWidth(textLine, text)
			tf.tokenIndex++
			continue
		}
		if head, rest, ok := softHyphenBreak(token, available-runLength, func(head string) float32 {
			return textWidth(textLine, head)
		}); ok {
			// The token is broken at a soft hyphen, the row ending with a
			// hyphen, as far along as fits (review of 11 October 2026, #21)
			buf.WriteString(head)
			tf.tokens[tf.tokenIndex] = rest
		} else if buf.Len() == 0 && tf.xText == tf.x {
			// The token does not fit in an empty row, so the row takes as much of it as fits.
			head := tf.headThatFits(textLine, token)
			if len(head) == len(token) {
				// The whole token, as one letter wider than the frame: the
				// row takes it as it takes a token that fits, and stays
				// open, so that the end of the text line is in it, not in an
				// empty row after it. The words joined to it were not
				// measured, so no room is kept for them: they go on the
				// next row, broken there as they need, and not past the
				// right edge of this one
				text := text()
				buf.WriteString(text)
				runLength += textWidth(textLine, text)
				tf.tokenIndex++
				tf.leadingSpace = spaceToNext
				continue
			}
			buf.WriteString(head)
			tf.tokens[tf.tokenIndex] = token[len(head):]
		}
		if leading && buf.Len() == 0 {
			// The word starts the next row without the space before it,
			// which this row then ends with.
			tf.rowEndSpace = true
		}
		tf.addToRow(paragraph, textLine, buf.String(), false)
		tf.drawRow(page, false)
		buf.Reset()
		runLength = 0
		tf.xText = tf.x
		tf.rowOpen = false
		tf.spaceAfterRow(textLine)
	}
	tf.addToRow(paragraph, textLine, buf.String(), true)
	tf.xText += textLine.widthOf(buf.String())
	return true
}

// joinedWidth returns the width of the text joined to the end of the text
// line at the index: the first word of each text line that goes on from it, up
// to the first of them that has more than one word. It stops as soon as the
// width after the width before is more than the available width, since the
// words then do not fit however many more there are: the sum is then the same
// for the caller's test, and a paragraph of many text lines of one word each,
// all joined, is measured in linear time and not in quadratic time.
func (tf *TextFrame) joinedWidth(paragraph *Paragraph, index int, before, available float32) float32 {
	var width float32
	// The caller knows the first one is joined: the test looks through the
	// text of the text line, and a word broken into rows comes here for each
	for i := index + 1; i < len(paragraph.lines) && (i == index+1 || paragraph.joinsPrevious(i)); i++ {
		textLine := paragraph.lines[i]
		words := splitOnWhitespace(textLine.text)
		width += textWidth(textLine, words[0])
		if len(words) > 1 || before+width > available {
			break
		}
	}
	return width
}

// widthWithin returns the width of the text when it is no more than the
// limit, and otherwise a width that is more than the limit: that of as much
// of the start of the text as shows that it does not fit, measured in runs
// that double in length. A word wider than the frame is then measured a row's
// worth at a time and not whole for every row it is broken into, which made
// the time grow with the square of the word: 75 seconds for 100,000
// characters.
func widthWithin(textLine *TextLine, text string, limit float32) float32 {
	end := 0
	runes := 0
	for count := 64; ; count *= 2 {
		for runes < count && end < len(text) {
			_, size := utf8.DecodeRuneInString(text[end:])
			end += size
			runes++
		}
		width := textWidth(textLine, text[:end])
		if end == len(text) || width > limit {
			return width
		}
	}
}

// headThatFits returns the longest start of the token that fits in the width
// of the frame, and at least its first character. The token is cut between
// its characters as TextBlock cuts a word, never before a combining mark or a
// Thai vowel that stays with the letter before it (review of 11 October
// 2026, #14).
func (tf *TextFrame) headThatFits(textLine *TextLine, token string) string {
	end := nextCharacterBreakIn(token, 0)
	for end < len(token) {
		next := nextCharacterBreakIn(token, end)
		if textLine.widthOf(token[:next]) > tf.w {
			break
		}
		end = next
	}
	return token[:end]
}

// nextCharacterBreakIn returns the byte index of the next place after the one
// at i where the text may be cut between its characters, as nextCharacterBreak
// finds it in runes: read as far as it, so that a long word is cut in time
// proportional to its length.
func nextCharacterBreakIn(text string, i int) int {
	ch, size := utf8.DecodeRuneInString(text[i:])
	i += size
	for isLeadingVowel(ch) && i < len(text) {
		ch, size = utf8.DecodeRuneInString(text[i:])
		i += size
	}
	for i < len(text) {
		ch, size = utf8.DecodeRuneInString(text[i:])
		if !staysWithPrevious(ch) {
			break
		}
		i += size
	}
	return i
}

// risesOutOfFrame returns true when the text line, which goes on the open row,
// is larger than the row was placed for, and lowerRow would then move the row
// past the height of the frame, where nothing would hold it back. The text
// line stays for the next frame. The first row of a frame always fits, as
// openRow says.
func (tf *TextFrame) risesOutOfFrame(textLine *TextLine) bool {
	if tf.h <= 0 || tf.firstRow || !tf.rowOpen || textLine.fontSize <= tf.rowLine.fontSize {
		return false
	}
	rise := textLine.font.GetAscent(textLine.fontSize) - tf.rowLine.font.GetAscent(tf.rowLine.fontSize)
	return tf.onGrid(tf.yText+rise)+textLine.font.GetDescent(textLine.fontSize) > tf.y+tf.h
}

// addToRow adds the string to the row, at the current text position.
func (tf *TextFrame) addToRow(paragraph *Paragraph, textLine *TextLine, str string, endsTextLine bool) {
	first := len(tf.row) == 0 && tf.lineIndex == 0 && tf.xText == paragraph.xText &&
		tf.yText == paragraph.yText
	tf.row = append(tf.row, &rowPart{textLine, str, tf.xText, paragraph, first, endsTextLine})
}

// drawRow draws the parts of the row, with every setting of their text lines,
// including the vertical offset and the link, as TextColumn does. A paragraph
// aligned to the right or to the center moves the row, and a justified one
// widens the spaces of every row but its last.
func (tf *TextFrame) drawRow(page *Page, lastRowOfParagraph bool) {
	tf.joinReserved = false
	tf.leadingSpace = false
	endSpace := tf.rowEndSpace
	tf.rowEndSpace = false
	if len(tf.row) == 0 {
		return
	}
	tf.lowerRow()
	tf.rowTallest = nil
	for _, part := range tf.row {
		if part.text != "" && (tf.rowTallest == nil ||
			tf.lineAdvance(part.textLine) > tf.lineAdvance(tf.rowTallest)) {
			tf.rowTallest = part.textLine
		}
	}
	for _, part := range tf.row {
		if part.text != "" {
			tf.rowBottom = max(tf.rowBottom, tf.yText+part.textLine.font.GetDescent(part.textLine.fontSize))
		}
	}
	paragraph := tf.row[0].paragraph
	textAlignment := alignment.Left
	if paragraph.explicitAlignment {
		textAlignment = paragraph.alignment
	}
	last := tf.row[len(tf.row)-1]
	rowWidth := last.x + textWidth(last.textLine, trimTrailingSpaces(last.text)) - tf.x

	if textAlignment == alignment.Justify && !lastRowOfParagraph {
		tf.drawJustifiedRow(page, endSpace)
	} else {
		var shift float32
		if textAlignment == alignment.Right {
			shift = tf.w - rowWidth
		} else if textAlignment == alignment.Center {
			shift = float32((tf.w - rowWidth) / 2)
		}
		// A row wider than the frame, as one character wider than a narrow
		// column, starts at the frame's left and runs past its right, as a word
		// processor has it: centered or right-aligned it ran out to the left, past
		// the frame's edge (PDFjet Write's fuzz, 9 November 2026)
		if shift < 0 {
			shift = 0
		}
		lastWithText := tf.lastWithText()
		for i, part := range tf.row {
			line := part.textLine.copyWithText(part.text)
			if endSpace && i == lastWithText && !strings.HasSuffix(part.text, single.Space) {
				// The space of the word break, drawn after the last word of
				// the row, and left out of its underline
				line = part.textLine.copyWithText(part.text + single.Space)
				line.isLastToken = true
			} else if lastRowOfParagraph && i == lastWithText && strings.HasSuffix(part.text, single.Space) {
				// The last word of the paragraph, with the space that every
				// word has after it, left out of its underline too: a link
				// that ended a paragraph was underlined one space too far
				// (14 October 2026)
				line.isLastToken = true
			}
			line.SetLocation(part.x+shift, tf.yText)
			restore := tf.beginParagraphElement(page, part.paragraph, part.x+shift, tf.yText)
			tf.draw(line, part.textLine, page)
			restore()
			if part.startsParagraph {
				part.paragraph.xText += shift
			}
			if part.endsTextLine {
				part.paragraph.x2 = part.x + textWidth(part.textLine, part.text) + shift
			}
		}
	}
	tf.row = tf.row[:0]
}

// spaceAfterRow sets the baseline of the next row in the paragraph: below the
// row drawn last by its tallest text, as a row is as tall as its tallest
// text, or by the text line when the row had no text. When the tallest text
// is larger than the paragraph's main text, only the part of its advance
// under the baseline counts, and then the main text's ascent: a large word
// makes its own row taller, not the rows after it.
func (tf *TextFrame) spaceAfterRow(textLine *TextLine) {
	if tallest := tf.tallerThanBase(); tallest != nil {
		// Never less than the main text's own: a word a little taller in
		// a font of less descent does not bring the next row closer
		below := max(float32(tf.lineAdvance(tallest)-tallest.font.GetAscent(tallest.fontSize)),
			float32(tf.lineAdvance(tf.baseLine)-tf.baseLine.font.GetAscent(tf.baseLine.fontSize)))
		tf.nextBaseline = tf.yText + float32(below+tf.baseLine.font.GetAscent(tf.baseLine.fontSize))
		tf.spacingLine = tf.baseLine
		return
	}
	tallest := textLine
	if tf.rowTallest != nil {
		tallest = tf.rowTallest
	}
	tf.nextBaseline = tf.yText + tf.lineAdvance(tallest)
	tf.spacingLine = tallest
}

// tallerThanBase is the row's tallest text line when its ascent is above
// that of the paragraph's main text, or nil.
func (tf *TextFrame) tallerThanBase() *TextLine {
	t, b := tf.rowTallest, tf.baseLine
	if t == nil || b == nil || !slices.Contains(tf.baseOf.lines, t) {
		return nil
	}
	if t.font.GetAscent(t.fontSize) > b.font.GetAscent(b.fontSize) {
		return t
	}
	return nil
}

// mainText is the paragraph's text line of the most characters, the first
// of them.
func mainText(paragraph *Paragraph) *TextLine {
	var best *TextLine
	most := 0
	for _, line := range paragraph.lines {
		if n := utf8.RuneCountInString(line.text); best == nil || n > most {
			best, most = line, n
		}
	}
	return best
}

// lineAdvance is how far the baseline of the next row is below the text
// line's: its height and its font's line gap, times the line spacing. The
// product rounded on its own, so that a sum it goes into is not fused with
// it on arm64 ("Floating point on ARM" in README.md).
func (tf *TextFrame) lineAdvance(textLine *TextLine) float32 {
	return float32((textLine.GetHeight() + textLine.font.GetLineGap(textLine.fontSize)) * tf.lineSpacing)
}

// lowerRow moves the row down so that its tallest text is below the row before
// it, or the top of the frame: the row was placed for its first text line, and
// a larger word after that one rose out of it. Fonts of one size stay on the
// baseline they have, or the rows of a paragraph with a word in another font
// would not be evenly apart.
func (tf *TextFrame) lowerRow() {
	ascent := tf.rowLine.font.GetAscent(tf.rowLine.fontSize)
	var rise float32
	for _, part := range tf.row {
		if part.text != "" && part.textLine.fontSize > tf.rowLine.fontSize {
			rise = max(rise, part.textLine.font.GetAscent(part.textLine.fontSize)-ascent)
		}
	}
	if rise == 0 {
		return
	}
	// Lowered to the next line of the grid that leaves it room
	rise = tf.onGrid(tf.yText+rise) - tf.yText
	tf.yText += rise
	for _, part := range tf.row {
		if part.startsParagraph {
			part.paragraph.yText += rise
		}
		if part.endsTextLine {
			part.paragraph.y2 = tf.yText + part.textLine.font.GetDescent(part.textLine.fontSize)
		}
	}
}

// beginParagraphElement makes the text that is drawn next belong to the
// structure element of the paragraph, and returns what puts back the element
// it belonged to before. A paragraph is one element, however many rows and
// words it is drawn in.
func (tf *TextFrame) beginParagraphElement(page *Page, paragraph *Paragraph, x, y float32) func() {
	if page == nil || paragraph == nil {
		return func() {}
	}
	if paragraph != tf.elementParagraph {
		tf.elementParagraph = paragraph
		tf.closeItem(page)
		// A paragraph that an earlier frame began goes on here: its label
		// was drawn where it began, and its heading noted there.
		continued := paragraph == tf.continuedParagraph
		if paragraph.listLabel != nil {
			// The label of the item is drawn where the item begins, so that a
			// reader reads it before the text of the item.
			if !tf.inList {
				page.BeginStructElement(structelem.L)
				tf.inList = true
			}
			page.BeginStructElement(structelem.LI)
			if !continued {
				label := paragraph.listLabel
				label.SetStructureType(structelem.Lbl)
				label.SetLocation(x-paragraph.listLabelIndent, y)
				tf.draw(label, nil, page)
			}
			page.BeginStructElement(structelem.LBody)
			tf.inItem = true
		} else {
			tf.closeList(page)
		}
		tf.element = page.addStructElement(page.structParent, paragraph.structureType, "")
		if tf.element != nil && len(paragraph.lines) > 0 && !continued {
			page.noteHeading(paragraph.structureType, paragraph.text(), x, y-paragraph.lines[0].fontSize)
		}
	}
	if tf.element == nil {
		return func() {}
	}
	parent, mcidParent := page.structParent, page.mcidParent
	page.structParent, page.mcidParent = tf.element, tf.element
	return func() { page.structParent, page.mcidParent = parent, mcidParent }
}

// closeItem ends the item of the list that is open, if there is one.
func (tf *TextFrame) closeItem(page *Page) {
	if tf.inItem {
		page.EndStructElement() // The LBody
		page.EndStructElement() // The LI
		tf.inItem = false
	}
}

// closeList ends the list that is open, if there is one.
func (tf *TextFrame) closeList(page *Page) {
	if page == nil {
		return
	}
	tf.closeItem(page)
	if tf.inList {
		page.EndStructElement() // The L
		tf.inList = false
	}
}

// drawJustifiedRow draws the words of the row one by one, with the width left
// in the row shared out among the spaces between them. The width of the row is
// measured as its words are placed, a word and a space at a time: measured
// whole, it has the kerning between a space and the letters beside it, which
// the words placed one by one do not, and a row in a font that kerns them ran
// past the right edge (the review of 28 October 2026).
func (tf *TextFrame) drawJustifiedRow(page *Page, endSpace bool) {
	spaces := 0
	for i, part := range tf.row {
		for j := 0; j < len(part.text); j++ {
			if part.text[j] == ' ' && tf.hasWordAfter(i, j+1) {
				spaces++
			}
		}
	}
	var dx float32
	if spaces > 0 {
		dx = ((tf.x + tf.w) - tf.placeWords(page, 0, endSpace, false)) / float32(spaces)
	}
	tf.placeWords(page, dx, endSpace, true)
}

// placeWords places the words of the row from the left edge of the frame, dx
// further apart at each space with a word after it, and draws them when draw
// is true. It returns where the last word ends.
func (tf *TextFrame) placeWords(page *Page, dx float32, endSpace, draw bool) float32 {
	xWord := tf.x
	wordEnd := tf.x
	for i, part := range tf.row {
		text := part.text
		start := 0
		for start < len(text) {
			end := strings.IndexByte(text[start:], ' ')
			if end == -1 {
				end = len(text)
			} else {
				end += start
			}
			if end > start && !draw {
				xWord += textWidth(part.textLine, text[start:end])
				wordEnd = xWord
			} else if end > start {
				word := text[start:end]
				line := part.textLine.copyWithText(word)
				// The space after the word may be the first character of the
				// next part, where Paragraph.spaceMovesToNext put it, or have
				// gone with the word to the next row.
				spaceAfter := end < len(text)
				if !spaceAfter {
					if next, ok := tf.textAfter(i); ok {
						spaceAfter = strings.HasPrefix(next, single.Space)
					} else {
						spaceAfter = endSpace
					}
				}
				if spaceAfter {
					// The word with the space after it, so that a screen
					// reader and a text extractor see the word break; the
					// stretch of the row places the next word, so nothing
					// moves, and the underline stops at the word, as the
					// last token of a line in a TextColumn does.
					line = part.textLine.copyWithText(word + single.Space)
					line.isLastToken = true
				}
				line.SetLocation(xWord, tf.yText)
				restore := tf.beginParagraphElement(page, part.paragraph, xWord, tf.yText)
				tf.draw(line, part.textLine, page)
				restore()
				xWord += textWidth(part.textLine, word)
				wordEnd = xWord
			}
			if end < len(text) {
				xWord += textWidth(part.textLine, single.Space)
				if tf.hasWordAfter(i, end+1) {
					xWord += dx
				}
			}
			start = end + 1
		}
		if draw && part.endsTextLine {
			part.paragraph.x2 = xWord
		}
	}
	return wordEnd
}

// hasWordAfter returns true when a word follows this position of the row.
// lastWithText returns the index of the last part of the row that has text,
// or -1: a text line whose first word goes on the next row leaves an empty
// part at the end of the row.
func (tf *TextFrame) lastWithText() int {
	for i := len(tf.row) - 1; i >= 0; i-- {
		if tf.row[i].text != "" {
			return i
		}
	}
	return -1
}

// textAfter returns the text of the first part after this one in the row
// that has text, and false when there is none.
func (tf *TextFrame) textAfter(partIndex int) (string, bool) {
	for i := partIndex + 1; i < len(tf.row); i++ {
		if tf.row[i].text != "" {
			return tf.row[i].text, true
		}
	}
	return "", false
}

func (tf *TextFrame) hasWordAfter(partIndex, byteIndex int) bool {
	for i := partIndex; i < len(tf.row); i++ {
		text := tf.row[i].text
		j := 0
		if i == partIndex {
			j = byteIndex
		}
		for ; j < len(text); j++ {
			if text[j] != ' ' {
				return true
			}
		}
	}
	return false
}

func trimTrailingSpaces(text string) string {
	return strings.TrimRight(text, " ")
}

// textWidth is the width of the text in the text line's style: of its
// glyphs, for text such as Hindi, as the TextLine draws it
func textWidth(textLine *TextLine, text string) float32 {
	return textLine.widthOf(text)
}

// tokenize splits the text of the text line into words, or, for CJK text,
// which has no spaces between its words, into runs of characters that fit in
// the width. The tokens are never nil.
func (tf *TextFrame) tokenize(textLine *TextLine) []string {
	list := make([]string, 0)
	if !isCJK(textLine.text) {
		if textLine.keepSpaces && strings.Contains(textLine.text, "  ") {
			return append(list, splitKeepingSpaces(textLine.text)...)
		}
		return append(list, splitOnWhitespace(textLine.text)...)
	}
	var buf strings.Builder
	for _, ch := range textLine.text {
		if textLine.font.StringWidthUsingFallbackFont(textLine.fallbackFont, textLine.fontSize,
			buf.String()+string(ch)) <= tf.w {
			buf.WriteRune(ch)
		} else {
			full := []rune(buf.String())
			end := cjkLineEnd(full, ch)
			if end > 0 {
				list = append(list, string(full[:end]))
			}
			buf.Reset()
			buf.WriteString(string(full[end:]))
			buf.WriteRune(ch)
		}
	}
	if buf.Len() > 0 {
		list = append(list, buf.String())
	}
	return list
}

// splitKeepingSpaces splits the text of code into words at the last space of
// each run, which the frame draws after a word, as it does the space between
// two words. The other spaces of the run stay with the word before them, or
// the word after them at the start of the text: `a  b` is "a " and "b".
func splitKeepingSpaces(text string) []string {
	list := make([]string, 0)
	start := 0
	for i := 0; i < len(text); i++ {
		if text[i] == ' ' && i > start && (i+1 == len(text) || text[i+1] != ' ') {
			list = append(list, text[start:i])
			start = i + 1
		}
	}
	if start < len(text) {
		list = append(list, text[start:])
	}
	return list
}

// finite returns true if none of the values is NaN or infinite.
func finite(values ...float32) bool {
	for _, v := range values {
		if math.IsNaN(float64(v)) || math.IsInf(float64(v), 0) {
			return false
		}
	}
	return true
}
