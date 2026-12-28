// textframe_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bytes"
	"encoding/hex"
	"fmt"
	"math"
	"regexp"
	"strconv"
	"strings"
	"testing"
	"time"
	"unicode/utf8"

	"github.com/edragoev1/pdfjet/v9/src/alignment"
	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/corefont"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// testParagraphDistance draws two paragraphs of one line and returns how far
// below the first the second starts.
func testParagraphDistance() float32 {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	first := NewParagraph().Add(NewTextLine(font, "one"))
	second := NewParagraph().Add(NewTextLine(font, "two"))
	frame := NewTextFrameFromParagraphs([]*Paragraph{first, second}).SetWidth(300)
	frame.SetLocation(10, 10)
	frame.DrawOn(NewPage(pdf, testLetterPortrait()))
	return second.GetY1() - first.GetY1()
}

func TestTextFrameGetTextBottomIsTheBottomOfTheTextInAFrameWithAHeight(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	page := NewPage(pdf, testLetterPortrait())
	first := NewParagraph().Add(NewTextLine(font, "one"))
	second := NewParagraph().Add(NewTextLine(font, "two"))
	frame := NewTextFrameFromParagraphs([]*Paragraph{first, second}).SetWidth(300)
	frame.SetLocation(10, 10)
	frame.SetHeight(500)
	testNear(t, "before DrawOn", 0, frame.GetTextBottom(), testDelta)
	xy := frame.DrawOn(page)
	testNear(t, "the frame's bottom", 510, xy[1], testDelta)
	testNear(t, "the text's bottom", second.GetY2(), frame.GetTextBottom(), testDelta)
	if frame.GetTextBottom() >= 100 {
		t.Errorf("two lines of text end at %v", frame.GetTextBottom())
	}

	// With no height, DrawOn returns the bottom of the text too.
	third := NewParagraph().Add(NewTextLine(font, "three"))
	frame = NewTextFrameFromParagraphs([]*Paragraph{third}).SetWidth(300)
	frame.SetLocation(10, 200)
	xy = frame.DrawOn(page)
	testNear(t, "no height", xy[1], frame.GetTextBottom(), testDelta)
	testNear(t, "no height, the text's bottom", third.GetY2(), frame.GetTextBottom(), testDelta)
}

// One empty line, one line of the grid, separates two paragraphs.
func TestTextFrameTheGapBetweenParagraphsIsOneLine(t *testing.T) {
	helvetica := testHelvetica(testNewPDF())
	line := helvetica.GetBodyHeight(helvetica.GetSize())
	testNear(t, "the gap", 2*line, testParagraphDistance(), testDelta)
}

// testOnGrid reports a baseline that is not on the grid of the text of the
// font at its size in a frame at the top.
func testOnGrid(t *testing.T, name string, font *Font, top, baseline float32) {
	t.Helper()
	step := float64(font.GetBodyHeight(font.GetSize()) + font.GetLineGap(font.GetSize()))
	lines := (float64(baseline) - float64(top+font.GetAscent(font.GetSize()))) / step
	if math.Abs(lines-math.Round(lines)) > 0.001 || lines < -0.001 {
		t.Errorf("%s: baseline %v is %.4f lines of the grid below the first", name, baseline, lines)
	}
}

// testRows draws the frame and returns the baselines of its rows, and the
// deepest descent of the text drawn on each.
func testFrameRows(tf *TextFrame, page *Page) (rows, descents []float32) {
	tf.SetListener(func(line *TextLine, x, y float32, source *TextLine) {
		descent := line.font.GetDescent(line.fontSize)
		if len(rows) == 0 || rows[len(rows)-1] != y {
			rows = append(rows, y)
			descents = append(descents, descent)
		}
		descents[len(descents)-1] = max(descents[len(descents)-1], descent)
	})
	tf.DrawOn(page)
	return rows, descents
}

// The rows of a paragraph of mostly inline code are one line of its text
// apart: the code, at 0.9 of the size, counts for the text, which sets the
// grid. With the grid of the code every row of the larger text took two
// lines (the review of 11 December 2026).
func TestTextFrameTheRowsOfMostlyCodeAreOneLineApart(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	code := NewCoreFont(pdf, corefont.Courier())
	paragraph := NewParagraph().
		Add(NewTextLine(code, "TextFrame.setLineSpacing(float) and TextFrame.setLocation(float, float)").
			SetFontSize(10.8)).
		Add(NewTextLine(font, " are two of the setters"))
	frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph}).SetWidth(120)
	frame.SetLocation(10, 10)
	rows, _ := testFrameRows(frame, NewPage(pdf, testLetterPortrait()))
	step := font.GetBodyHeight(12) + font.GetLineGap(12)
	if len(rows) < 4 {
		t.Fatalf("%d rows", len(rows))
	}
	for i := 1; i < len(rows); i++ {
		testNear(t, fmt.Sprintf("rows %d and %d", i-1, i), step, rows[i]-rows[i-1], testDelta)
	}
	testNear(t, "the first row", 10+font.GetAscent(12), rows[0], testDelta)
}

// A paragraph that starts with a long code span, longer than the text after
// it, is one empty line below the one before (the review of 11 December
// 2026: two).
func TestTextFrameAParagraphThatStartsWithLongCodeIsOneLineBelow(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	code := NewCoreFont(pdf, corefont.Courier())
	first := NewParagraph().Add(NewTextLine(font, "one"))
	second := NewParagraph().Add(NewTextLine(code, "someLongFunctionName()").SetFontSize(10.8)).
		Add(NewTextLine(font, " is it"))
	frame := NewTextFrameFromParagraphs([]*Paragraph{first, second}).SetWidth(300)
	frame.SetLocation(10, 10)
	frame.DrawOn(NewPage(pdf, testLetterPortrait()))
	step := font.GetBodyHeight(12) + font.GetLineGap(12)
	testNear(t, "two lines", 2*step, second.GetTextY()-first.GetTextY(), testDelta)
	// The top of the paragraph is the top of its text, not of the code
	testNear(t, "the top", second.GetTextY()-font.GetAscent(12), second.GetY1(), testDelta)
}

// At a line spacing below 1 one empty line of that spacing separates two
// paragraphs: two lines of the grid, not three (the review of 11 December
// 2026).
func TestTextFrameALineSpacingBelowOneKeepsOneEmptyLine(t *testing.T) {
	for _, spacing := range []float32{0.8, 0.9, 0.99, 1, 1.5} {
		pdf := testNewPDF()
		font := testHelvetica(pdf)
		frame := NewTextFrameFromParagraphs([]*Paragraph{
			NewParagraph().Add(NewTextLine(font, "one")),
			NewParagraph().Add(NewTextLine(font, "two")),
		}).SetWidth(300).SetLineSpacing(spacing)
		frame.SetLocation(10, 10)
		rows, _ := testFrameRows(frame, NewPage(pdf, testLetterPortrait()))
		step := float32((font.GetBodyHeight(12) + font.GetLineGap(12)) * spacing)
		testNear(t, fmt.Sprintf("spacing %v", spacing), 2*step, rows[1]-rows[0], testDelta)
	}
}

// A larger text that wraps takes the lines it needs on each row once: 20
// point rows in a frame of 10 point text are two lines apart, not three (the
// fuzz of 11 December 2026: the row was put on the grid twice).
func TestTextFrameALargerTextThatWrapsTakesItsLinesOnce(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	paragraph := NewParagraph().
		Add(NewTextLine(font, strings.Repeat("one two three four five ", 6)).SetFontSize(10)).
		Add(NewTextLine(font, "Big words wrap onto several rows here").SetFontSize(20))
	frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph}).SetWidth(200)
	frame.SetLocation(10, 10)
	rows, _ := testFrameRows(frame, NewPage(pdf, testLetterPortrait()))
	step := font.GetBodyHeight(10) + font.GetLineGap(10)
	last := len(rows) - 1
	testNear(t, "the last two rows", 2*step, rows[last]-rows[last-1], testDelta)
}

// No row is drawn past the bottom of a frame of a height, also a row that a
// larger text wraps onto, or that a joined word of a deeper descent goes on
// (the fuzz of 11 December 2026: up to 172 points past it).
func TestTextFrameNoRowIsDrawnPastTheBottom(t *testing.T) {
	for height := float32(40); height <= 160; height += 7 {
		pdf := testNewPDF()
		font := testHelvetica(pdf)
		paragraph := NewParagraph().
			Add(NewTextLine(font, strings.Repeat("one two three four five ", 6)).SetFontSize(10)).
			Add(NewTextLine(font, "Big words wrap onto several rows here and more").SetFontSize(20))
		frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph}).SetWidth(200).SetHeight(height)
		page := NewPage(pdf, testLetterPortrait())
		for i := 0; frame.HasMoreText() && i < 20; i++ {
			frame.SetLocation(10, 10)
			rows, descents := testFrameRows(frame, page)
			for r := 1; r < len(rows); r++ {
				if rows[r]+descents[r] > 10+height {
					t.Errorf("height %v, frame %d: row %d ends at %v, past %v", height, i, r,
						rows[r]+descents[r], 10+height)
				}
			}
		}
	}
}

// The baselines of a long text in a frame of no height are on the grid to
// the last: found from the number of the line, not added up row by row.
func TestTextFrameTheLinesOfALongTextAreOnTheGrid(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	paragraph := NewParagraph().Add(NewTextLine(font, strings.Repeat("word ", 20000)))
	frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph}).SetWidth(30)
	frame.SetLocation(0, 0)
	rows, _ := testFrameRows(frame, NewPage(pdf, testLetterPortrait()))
	step := font.GetBodyHeight(12) + font.GetLineGap(12)
	for i, y := range rows {
		if want := font.GetAscent(12) + float32(float32(i)*step); y != want {
			t.Fatalf("row %d of %d at %v, want %v", i, len(rows), y, want)
		}
	}
}

// Text in Japanese that ends in spaces is drawn as it is without them: no
// row of spaces after it (the fuzz of 11 December 2026).
func TestTextFrameJapaneseTextEndingInSpaces(t *testing.T) {
	pdf := testNewPDF()
	font := NewFontFromFile(pdf, testRepoPath(t, "resources/fonts/world/IBMPlexSansJP/IBMPlexSansJP-Regular.otf"))
	var drawn []string
	for _, text := range []string{"日本語のテキスト", "日本語のテキスト  ", "日本語の  テキスト"} {
		frame := NewTextFrameFromParagraphs([]*Paragraph{
			NewParagraph().Add(NewTextLine(font, text).SetFontSize(10)),
		}).SetWidth(22.5)
		frame.SetLocation(10, 10)
		var pieces []string
		frame.SetListener(func(line *TextLine, x, y float32, source *TextLine) {
			pieces = append(pieces, line.text)
		})
		frame.DrawOn(NewPage(pdf, testLetterPortrait()))
		drawn = append(drawn, strings.Join(pieces, "|"))
	}
	if drawn[1] != drawn[0] || drawn[2] != drawn[0] {
		t.Errorf("drawn %q, with spaces at the end %q, in the middle %q", drawn[0], drawn[1], drawn[2])
	}
}

// A paragraph that starts with smaller inline code is one empty line below
// the one before, as any other: its row was placed for the code and lowered
// a whole line of the grid for the text after it (11 December 2026,
// Example_18's list).
func TestTextFrameAParagraphThatStartsWithCodeIsOneLineBelow(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	code := NewCoreFont(pdf, corefont.Courier())
	first := NewParagraph().Add(NewTextLine(font, "one"))
	second := NewParagraph().Add(NewTextLine(code, "code").SetFontSize(font.GetSize() * 0.9)).
		Add(NewTextLine(font, " and text"))
	frame := NewTextFrameFromParagraphs([]*Paragraph{first, second}).SetWidth(300)
	frame.SetLocation(10, 10)
	frame.DrawOn(NewPage(pdf, testLetterPortrait()))
	line := font.GetBodyHeight(font.GetSize()) + font.GetLineGap(font.GetSize())
	testNear(t, "two lines", 2*line, second.GetTextY()-first.GetTextY(), testDelta)
	testOnGrid(t, "the second", font, 10, second.GetTextY())
}

// A heading in a larger size takes whole lines of the grid of the main text,
// and so the rows of two frames side by side line up, the first starting
// with the heading, the second going on with the text (11 December 2026:
// the columns of Example_17 did not line up).
func TestTextFrameTheLinesOfFramesSideBySideLineUp(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	text := "The rows of the text are on the grid of its lines, so that the columns line up. "
	paragraphs := []*Paragraph{NewParagraph().Add(NewTextLine(font, "Heading").SetFontSize(24))}
	for i := 0; i < 6; i++ {
		paragraphs = append(paragraphs, NewParagraph().Add(NewTextLine(font, strings.Repeat(text, i%3+1))))
	}
	var baselines []float32
	frame := NewTextFrameFromParagraphs(paragraphs).SetWidth(150).SetHeight(200)
	frame.SetListener(func(line *TextLine, x, y float32, source *TextLine) {
		if len(baselines) == 0 || baselines[len(baselines)-1] != y {
			baselines = append(baselines, y)
		}
	})
	page := NewPage(pdf, testLetterPortrait())
	for _, x := range []float32{10, 200} {
		frame.SetLocation(x, 50)
		frame.DrawOn(page)
	}
	if len(baselines) < 20 || !frame.HasMoreText() {
		t.Fatalf("%d rows, more text %v", len(baselines), frame.HasMoreText())
	}
	for i, y := range baselines {
		testOnGrid(t, fmt.Sprint("row ", i), font, 50, y)
	}
	// The heading lower than the first line of the grid, as it is taller
	testNear(t, "the heading", 50+font.GetAscent(font.GetSize())+
		font.GetBodyHeight(font.GetSize())+font.GetLineGap(font.GetSize()), paragraphs[0].GetTextY(), testDelta)
}

// testDrawAligned draws one paragraph with the alignment in a frame 200 wide
// at x 10, and returns it.
func testDrawAligned(textAlignment alignment.Alignment, text string) *Paragraph {
	return testDrawAlignedIn(textAlignment, text, 200)
}

// testDrawAlignedIn draws it in a frame of the width.
func testDrawAlignedIn(textAlignment alignment.Alignment, text string, width float32) *Paragraph {
	pdf := testNewPDF()
	paragraph := NewParagraph().Add(NewTextLine(testHelvetica(pdf), text))
	paragraph.SetTextAlignment(textAlignment)
	frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph}).SetWidth(width)
	frame.SetLocation(10, 10)
	frame.DrawOn(NewPage(pdf, testLetterPortrait()))
	return paragraph
}

// testTextHeight draws one paragraph in a frame of the width at x 0, and
// returns how far down its text reaches.
func testTextHeight(text string, width float32) float32 {
	pdf := testNewPDF()
	paragraph := NewParagraph().Add(NewTextLine(testHelvetica(pdf), text))
	frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph}).SetWidth(width)
	frame.SetLocation(0, 10)
	frame.DrawOn(NewPage(pdf, testLetterPortrait()))
	return paragraph.GetY2() - paragraph.GetY1()
}

func TestTextFrameARowTakesTheWordsThatFitWithoutTheSpaceAfterThem(t *testing.T) {
	font := testHelvetica(testNewPDF())
	oneRow := testTextHeight("one two", 300)
	width := font.StringWidth(font.GetSize(), "one ") + font.StringWidth(font.GetSize(), "two")
	testNear(t, "one row", oneRow, testTextHeight("one two", width), testDelta)
	if testTextHeight("one two", width-0.1) <= oneRow {
		t.Error("the text is not two rows")
	}
	// A word as wide as the frame is not broken.
	testNear(t, "a whole word", oneRow, testTextHeight("Hello", font.StringWidth(font.GetSize(), "Hello")), testDelta)
}

func TestTextFrameARightAlignedParagraphEndsAtTheRightEdge(t *testing.T) {
	font := testHelvetica(testNewPDF())
	paragraph := testDrawAligned(alignment.Right, "Hello")
	// The text ends at the right edge; the space after it is past the edge.
	testNear(t, "text x", 210-font.StringWidth(font.GetSize(), "Hello"), paragraph.GetTextX(), testDelta)
	testNear(t, "x2", 210+font.StringWidth(font.GetSize(), " "), paragraph.GetX2(), testDelta)
}

func TestTextFrameACenteredParagraphHasTheSameSpaceOnBothSides(t *testing.T) {
	font := testHelvetica(testNewPDF())
	paragraph := testDrawAligned(alignment.Center, "Hello")
	testNear(t, "text x", 10+(200-font.StringWidth(font.GetSize(), "Hello"))/2, paragraph.GetTextX(), testDelta)
}

// Centered or right-aligned, it ran out to the left of the frame
func TestTextFrameALetterWiderThanTheFrameStartsAtItsLeftWhateverItsAlignment(t *testing.T) {
	font := testHelvetica(testNewPDF())
	// WW, a W a row in a frame 10 wide: each W wider than the frame
	if font.StringWidth(font.GetSize(), "W") <= 10 {
		t.Fatal("the letter is not wider than the frame")
	}
	testNear(t, "centered", 10, testDrawAlignedIn(alignment.Center, "WW", 10).GetTextX(), testDelta)
	testNear(t, "right", 10, testDrawAlignedIn(alignment.Right, "WW", 10).GetTextX(), testDelta)
	// A lone W in a frame 5 wide: its row ended at once, and the end of its
	// text line went in an empty row after it, centered at 12.5
	testNear(t, "lone centered", 10, testDrawAlignedIn(alignment.Center, "W", 5).GetTextX(), testDelta)
	testNear(t, "lone right", 10, testDrawAlignedIn(alignment.Right, "W", 5).GetTextX(), testDelta)
}

func TestTextFrameAJustifiedParagraphLeavesItsLastRowAsItIs(t *testing.T) {
	text := "one two three four five six seven eight nine ten eleven twelve thirteen"
	left := testDrawAligned(alignment.Left, text)
	justified := testDrawAligned(alignment.Justify, text)
	if left.GetY2()-left.GetY1() <= 20 {
		t.Error("the text is not more than one row")
	}
	testNear(t, "y2", left.GetY2(), justified.GetY2(), testDelta)
	testNear(t, "x2", left.GetX2(), justified.GetX2(), testDelta)
}

func TestTextFrameParagraphsWithALabelAreAList(t *testing.T) {
	testAllowCoreFonts(t)
	// The label of an item is drawn where the item begins, so that it reads
	// before the text of the item and not after all of the text.
	doc := testNewDoc()
	doc.pdf.SetCompliance(compliance.PDF_UA_1).SetTitle("Test")
	doc.pdf.SetTitle("Title")
	font := testHelvetica(doc.pdf)
	paragraphs := make([]*Paragraph, 0)
	for i, text := range []string{"alpha beta", "gamma delta"} {
		paragraphs = append(paragraphs, NewParagraph().
			Add(NewTextLine(font, text)).
			SetListLabel(NewTextLine(font, strconv.Itoa(i+1)+"."), 15))
	}
	// A paragraph with no label ends the list.
	paragraphs = append(paragraphs, NewParagraph().Add(NewTextLine(font, "epsilon")))
	frame := NewTextFrameFromParagraphs(paragraphs)
	frame.SetLocation(70, 50)
	frame.SetWidth(300)
	page := NewPage(doc.pdf, letter.Portrait())
	frame.DrawOn(page)
	content := testContent(page)
	// The label of an item is drawn before the text of the item.
	if strings.Index(content, testHex("1.")) > strings.Index(content, testHex("alpha")) {
		t.Error("the label of the first item is drawn after its text")
	}
	raw := string(doc.complete())
	counts := map[string]int{
		"/S /L\n": 1, "/S /LI\n": 2, "/S /Lbl\n": 2, "/S /LBody\n": 2,
	}
	for text, want := range counts {
		if got := strings.Count(raw, text); got != want {
			t.Errorf("%q is in the PDF %d times, not %d", text, got, want)
		}
	}
}

// testNovel returns a frame of 200 paragraphs of a few lines each, the first
// word of each its number, p000 to p199, which no other word begins with.
func testNovel(font *Font) *TextFrame {
	paragraphs := make([]string, 0, 200)
	for i := 0; i < 200; i++ {
		var text strings.Builder
		fmt.Fprintf(&text, "p%03d", i)
		for j := 0; j < 30+i%17; j++ {
			fmt.Fprintf(&text, " word%d", j)
		}
		paragraphs = append(paragraphs, text.String())
	}
	tf := NewTextFrame(font, paragraphs)
	tf.SetLocation(72, 72)
	tf.SetWidth(468)
	return tf
}

// testPagesOf returns the page each paragraph starts on, by its number.
func testPagesOf(t *testing.T, pages []*Page) []int {
	pageOf := make([]int, 200)
	for i := range pageOf {
		pageOf[i] = -1
	}
	for p, page := range pages {
		content := testContent(page)
		for i := 0; i < 200; i++ {
			if strings.Contains(content, testHex(fmt.Sprintf("p%03d", i))) {
				if pageOf[i] != -1 {
					t.Errorf("paragraph %d starts on two pages", i)
				}
				pageOf[i] = p
			}
		}
	}
	return pageOf
}

func TestTextFrameAFrameFlowsOntoAsManyPagesAsTheTextNeeds(t *testing.T) {
	pdf := testNewPDF()
	tf := testNovel(testHelvetica(pdf))
	pages := make([]*Page, 0)
	tf.DrawOnPages(pdf, &pages, letter.Portrait())
	if len(pages) <= 5 {
		t.Fatalf("%d pages", len(pages))
	}
	if tf.HasMoreText() {
		t.Error("text is left")
	}
	// Every paragraph is drawn once, in order, and every page has text.
	pageOf := testPagesOf(t, pages)
	for i := 0; i < 200; i++ {
		if pageOf[i] < 0 {
			t.Errorf("paragraph %d is not drawn", i)
		} else if i > 0 && pageOf[i] < pageOf[i-1] {
			t.Errorf("paragraph %d is out of order", i)
		}
	}
	if pageOf[199] != len(pages)-1 {
		t.Errorf("the last paragraph is on page %d of %d", pageOf[199], len(pages))
	}
	// The text keeps the margin of its location at the bottom too: no
	// baseline under 72 points from the bottom of the page.
	td := regexp.MustCompile(`[-0-9.]+ ([-0-9.]+) Td\n`)
	baselines := 0
	for _, page := range pages {
		for _, m := range td.FindAllStringSubmatch(testContent(page), -1) {
			if y, _ := strconv.ParseFloat(m[1], 32); y < 72 {
				t.Errorf("a baseline at y = %s", m[1])
			}
			baselines++
		}
	}
	if baselines <= 100 {
		t.Errorf("%d baselines", baselines)
	}
	// The frame has no height of its own, as before.
	testNear(t, "the height", 0, tf.GetHeight(), 0)
}

func TestTextFrameAFrameWithAHeightHasItOnEveryPage(t *testing.T) {
	pdf := testNewPDF()
	tall := make([]*Page, 0)
	testNovel(testHelvetica(pdf)).DrawOnPages(pdf, &tall, letter.Portrait())
	tf := testNovel(testHelvetica(pdf))
	tf.SetHeight(300)
	pages := make([]*Page, 0)
	xy := tf.DrawOnPages(pdf, &pages, letter.Portrait())
	if len(pages) <= len(tall) {
		t.Errorf("%d pages, not more than %d", len(pages), len(tall))
	}
	testNear(t, "the height", 300, tf.GetHeight(), 0)
	testAssertXY(t, 540, 372, xy)
	// An empty frame needs no page.
	none := make([]*Page, 0)
	empty := NewTextFrameFromParagraphs(make([]*Paragraph, 0))
	empty.SetLocation(10, 20)
	testAssertXY(t, 10, 20, empty.DrawOnPages(pdf, &none, letter.Portrait()))
	if len(none) != 0 {
		t.Errorf("%d pages", len(none))
	}
}

// testJoinedParagraph returns a paragraph of text lines in the font, each
// added with Add, or with AddJoined when it starts with "+", which is not part
// of its text.
func testJoinedParagraph(font *Font, texts ...string) *Paragraph {
	paragraph := NewParagraph()
	for _, text := range texts {
		if strings.HasPrefix(text, "+") {
			paragraph.AddJoined(NewTextLine(font, text[1:]))
		} else {
			paragraph.Add(NewTextLine(font, text))
		}
	}
	return paragraph
}

// testDrawJoined draws a frame of the joined paragraph and returns the content
// of the page. With no alignment the paragraph has none of its own.
func testDrawJoined(width float32, textAlignment *alignment.Alignment, texts ...string) string {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	paragraph := testJoinedParagraph(font, texts...)
	if textAlignment != nil {
		paragraph.SetTextAlignment(*textAlignment)
	}
	page := NewPage(pdf, letter.Portrait())
	frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph}).SetWidth(width)
	frame.SetLocation(10, 10)
	frame.DrawOn(page)
	return testContent(page)
}

func TestTextFrameAJoinedTextLineHasNoSpaceBeforeIt(t *testing.T) {
	font := testHelvetica(testNewPDF())
	content := testDrawJoined(300, nil, "one", "+,", "two")
	one := testPositionOf(t, content, "one")
	comma := testPositionOf(t, content, ",")
	two := testPositionOf(t, content, "two")
	testNear(t, "the comma", one[0]+font.StringWidth(font.GetSize(), "one"), comma[0], testDelta)
	testNear(t, "two", comma[0]+font.StringWidth(font.GetSize(), ", "), two[0], testDelta)
	testNear(t, "the row", one[1], two[1], testDelta)
}

func TestTextFrameARowDoesNotBreakInsideAJoinedWord(t *testing.T) {
	font := testHelvetica(testNewPDF())
	// "aaa bbb" fits in the row, and "aaa bbbccc" does not, so bbb goes on the
	// next row with the ccc joined to it.
	width := font.StringWidth(font.GetSize(), "aaa bbb") + 1
	content := testDrawJoined(width, nil, "aaa bbb", "+ccc")
	aaa := testPositionOf(t, content, "aaa")
	bbb := testPositionOf(t, content, "bbb")
	ccc := testPositionOf(t, content, "ccc")
	if !(bbb[1] < aaa[1]) {
		t.Errorf("bbb is not on the second row: %v, %v", aaa, bbb)
	}
	testNear(t, "bbb", 10, bbb[0], testDelta)
	testNear(t, "the row of ccc", bbb[1], ccc[1], testDelta)
	testNear(t, "ccc", bbb[0]+font.StringWidth(font.GetSize(), "bbb"), ccc[0], testDelta)
}

func TestTextFrameAJoinedWordWiderThanTheFrameBreaksWhereItIsJoined(t *testing.T) {
	font := testHelvetica(testNewPDF())
	content := testDrawJoined(font.StringWidth(font.GetSize(), "abc")+1, nil, "abc", "+def")
	abc := testPositionOf(t, content, "abc")
	def := testPositionOf(t, content, "def")
	if !(def[1] < abc[1]) {
		t.Errorf("def is not on the second row: %v, %v", abc, def)
	}
	testNear(t, "def", 10, def[0], testDelta)
}

func TestTextFrameASpaceWhereTheyMeetKeepsJoinedTextLinesApart(t *testing.T) {
	if testDrawJoined(300, nil, "one", "two") != testDrawJoined(300, nil, "one", "+ two") {
		t.Error("a space at the start of the joined text line")
	}
	if testDrawJoined(300, nil, "one ", "two") != testDrawJoined(300, nil, "one ", "+two") {
		t.Error("a space at the end of the text line before")
	}
}

func TestTextFrameAJustifiedRowDrawsEachWordWithTheSpaceAfterIt(t *testing.T) {
	justify := alignment.Justify
	content := testDrawJoined(200, &justify,
		"one two three four five six seven eight nine ten eleven twelve thirteen")
	// So that a screen reader and a text extractor see the word breaks;
	// the stretch of the row still places each word.
	for _, word := range []string{"one ", "two "} {
		if !strings.Contains(content, "<"+testHex(word)+">") {
			t.Errorf("%q is not drawn with its space in %q", word, content)
		}
	}
	// The last row is not justified, and is drawn whole, as before
	if !strings.Contains(content, "<"+testHex("eight nine ten eleven twelve thirteen")) {
		t.Errorf("the last row is not drawn whole in %q", content)
	}
}

// testDrawLinked draws a paragraph whose link keeps no space after it:
// Paragraph.spaceMovesToNext moves the space to the start of the text line
// after the link.
func testDrawLinked(width float32, textAlignment alignment.Alignment) string {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	paragraph := NewParagraph()
	paragraph.Add(NewTextLine(font, "Please see"))
	paragraph.Add(NewTextLine(font, "our website").SetURIAction("https://pdfjet.com"))
	paragraph.Add(NewTextLine(font, "for more details about the library and what it does."))
	paragraph.SetTextAlignment(textAlignment)
	page := NewPage(pdf, letter.Portrait())
	frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph}).SetWidth(width)
	frame.SetLocation(10, 10)
	frame.DrawOn(page)
	return testContent(page)
}

func TestTextFrameTheSpaceAfterALinkIsDrawn(t *testing.T) {
	font := testHelvetica(testNewPDF())
	// In a justified row the space moved to the next text line is drawn after
	// the link; and when the word after the link starts the next row, the row
	// ends with it, justified or not.
	onOneRow := font.StringWidth(font.GetSize(), "Please see our website for more details") + 5
	rowEndsAtLink := font.StringWidth(font.GetSize(), "Please see our website") + 5
	cases := []struct {
		width float32
		align alignment.Alignment
		want  string
	}{
		{onOneRow, alignment.Justify, testHex("website ")},
		{rowEndsAtLink, alignment.Justify, testHex("website ")},
		{rowEndsAtLink, alignment.Left, testHex("website ")},
		// A row not justified draws the space at the start of the next text line
		{onOneRow, alignment.Left, "<" + testHex(" for")},
	}
	for _, c := range cases {
		if content := testDrawLinked(c.width, c.align); !strings.Contains(content, c.want) {
			t.Errorf("%v %v: no %s in %q", c.width, c.align, c.want, content)
		}
	}
}

func TestTextFrameAJustifiedRowDoesNotWidenAJoin(t *testing.T) {
	font := testHelvetica(testNewPDF())
	justify := alignment.Justify
	content := testDrawJoined(200, &justify,
		"one two three", "+,", "four five six seven eight nine ten eleven twelve")
	three := testPositionOf(t, content, "three")
	comma := testPositionOf(t, content, ",")
	four := testPositionOf(t, content, "four")
	testNear(t, "the row of four", three[1], four[1], testDelta)
	testNear(t, "the comma", three[0]+font.StringWidth(font.GetSize(), "three"), comma[0], testDelta)
	// The spaces are widened: four is further than one space after the comma.
	if !(four[0] > comma[0]+font.StringWidth(font.GetSize(), ", ")+1) {
		t.Errorf("the row is not justified: %v, %v", comma, four)
	}
}

// testDrawMixed draws two text lines, the first in Courier, whose space is
// wide, and the second in Helvetica, or the other way round when courierFirst
// is false.
func testDrawMixed(width float32, textAlignment *alignment.Alignment, courierFirst bool,
	first, second string, column bool) string {
	pdf := testNewPDF()
	courier := NewCoreFont(pdf, corefont.Courier())
	helvetica := testHelvetica(pdf)
	firstFont, secondFont := courier, helvetica
	if !courierFirst {
		firstFont, secondFont = helvetica, courier
	}
	paragraph := NewParagraph().
		Add(NewTextLine(firstFont, first)).
		Add(NewTextLine(secondFont, second))
	if textAlignment != nil {
		paragraph.SetTextAlignment(*textAlignment)
	}
	page := NewPage(pdf, letter.Portrait())
	if column {
		textColumn := NewTextColumn()
		textColumn.SetWidth(width)
		if textAlignment == nil {
			textColumn.SetTextAlignment(alignment.Left)
		} else {
			textColumn.SetTextAlignment(*textAlignment)
		}
		textColumn.AddParagraph(paragraph)
		textColumn.SetLocation(10, 10)
		textColumn.DrawOn(page)
	} else {
		frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph}).SetWidth(width)
		frame.SetLocation(10, 10)
		frame.DrawOn(page)
	}
	return testContent(page)
}

func testCheckTheNarrowerSpaceIsUsed(t *testing.T, column bool) {
	t.Helper()
	courier := NewCoreFont(testNewPDF(), corefont.Courier())
	helvetica := testHelvetica(testNewPDF())
	// Code, then text: the space is Helvetica's, at the start of the text.
	content := testDrawMixed(300, nil, true, "x", "and more", column)
	x := testPositionOf(t, content, "x")
	if !strings.Contains(content, "<"+testHex("x")+">") {
		t.Errorf("x has a space after it:\n%s", content)
	}
	testNear(t, "the space before and", x[0]+courier.StringWidth(courier.GetSize(), "x"),
		testPositionOf(t, content, " and")[0], testDelta)
	// Text, then code: the space is still Helvetica's, after the text.
	content = testDrawMixed(300, nil, false, "use", "x", column)
	testNear(t, "x", testPositionOf(t, content, "use")[0]+helvetica.StringWidth(helvetica.GetSize(), "use "),
		testPositionOf(t, content, "x")[0], testDelta)
}

func testCheckAMovedSpaceDoesNotStartARow(t *testing.T, column bool) {
	t.Helper()
	courier := NewCoreFont(testNewPDF(), corefont.Courier())
	content := testDrawMixed(courier.StringWidth(courier.GetSize(), "aaa")+5, nil, true, "aaa", "bbb", column)
	aaa := testPositionOf(t, content, "aaa")
	bbb := testPositionOf(t, content, "bbb")
	if !(bbb[1] < aaa[1]) {
		t.Errorf("bbb is not on the second row: %v, %v", aaa, bbb)
	}
	testNear(t, "bbb", 10, bbb[0], testDelta)
	if strings.Contains(content, "<"+testHex(" bbb")) {
		t.Errorf("bbb has a space before it:\n%s", content)
	}
}

func testCheckAJustifiedRowWidensAMovedSpace(t *testing.T, column bool) {
	t.Helper()
	courier := NewCoreFont(testNewPDF(), corefont.Courier())
	helvetica := testHelvetica(testNewPDF())
	justify := alignment.Justify
	content := testDrawMixed(150, &justify, true, "x",
		"one two three four five six seven eight nine ten eleven twelve", column)
	x := testPositionOf(t, content, "x")
	oneText := "one"
	if column {
		oneText = " one"
	}
	one := testPositionOf(t, content, oneText)
	two := testPositionOf(t, content, "two")
	// Where one and two start; a text column draws the space before one with it.
	oneStart := one[0]
	if column {
		oneStart = one[0] + helvetica.StringWidth(helvetica.GetSize(), " ")
	}
	testNear(t, "the row of one", x[1], one[1], testDelta)
	// The space before one, which Courier's text line left to it, is as wide
	// as the space after it: both are widened alike.
	before := oneStart - (x[0] + courier.StringWidth(courier.GetSize(), "x"))
	after := two[0] - (oneStart + helvetica.StringWidth(helvetica.GetSize(), "one"))
	if !(before > helvetica.StringWidth(helvetica.GetSize(), " ")+0.1) {
		t.Errorf("the row is not justified: %v", before)
	}
	testNear(t, "the space before one", after, before, testDelta)
}

func TestTextFrameTheSpaceBetweenTwoTextLinesIsTheNarrowerOfTheirSpaces(t *testing.T) {
	testCheckTheNarrowerSpaceIsUsed(t, false)
}

func TestTextFrameAMovedSpaceDoesNotStartARow(t *testing.T) {
	testCheckAMovedSpaceDoesNotStartARow(t, false)
}

func TestTextFrameAJustifiedRowWidensAMovedSpace(t *testing.T) {
	testCheckAJustifiedRowWidensAMovedSpace(t, false)
}

func testCheckALinkEndsBeforeTheSpaceAfterIt(t *testing.T, column bool) {
	t.Helper()
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	paragraph := NewParagraph().
		Add(NewTextLine(font, "see the link").SetURIAction("https://pdfjet.com").SetUnderline(true)).
		Add(NewTextLine(font, "after it"))
	page := NewPage(pdf, letter.Portrait())
	if column {
		textColumn := NewTextColumn()
		textColumn.SetWidth(300)
		textColumn.AddParagraph(paragraph)
		textColumn.SetLocation(10, 10)
		textColumn.DrawOn(page)
	} else {
		frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph}).SetWidth(300)
		frame.SetLocation(10, 10)
		frame.DrawOn(page)
	}
	content := testContent(page)
	// The underlined text ends at the word, and the space is the text's after it.
	if !strings.Contains(content, testHex("link")+">") {
		t.Errorf("the link ends with a space:\n%s", content)
	}
	if !strings.Contains(content, "<"+testHex(" after")) {
		t.Errorf("after has no space before it:\n%s", content)
	}
}

func TestTextFrameALinkEndsBeforeTheSpaceAfterIt(t *testing.T) {
	testCheckALinkEndsBeforeTheSpaceAfterIt(t, false)
}

// A link that ends a paragraph has the space that every word has after it:
// its underline stopped one space after the word (14 October 2026).
func TestTextFrameTheUnderlineOfTheLastWordStopsAtTheWord(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	paragraph := NewParagraph().
		Add(NewTextLine(font, "Tell the")).
		Add(NewTextLine(font, "users").SetURIAction("https://pdfjet.com").SetUnderline(true))
	page := NewPage(pdf, letter.Portrait())
	frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph}).SetWidth(300)
	frame.SetLocation(10, 10)
	frame.DrawOn(page)
	line := regexp.MustCompile(`([0-9.]+) [0-9.]+ m\n([0-9.]+) [0-9.]+ l`).FindStringSubmatch(testContent(page))
	if line == nil {
		t.Fatalf("no underline:\n%s", testContent(page))
	}
	x1, _ := strconv.ParseFloat(line[1], 32)
	x2, _ := strconv.ParseFloat(line[2], 32)
	testNear(t, "the underline", font.StringWidth(font.GetSize(), "users"), float32(x2-x1), testDelta)
}

// Every text line is one word joined to the word before it, so the width of
// the words joined to a word was measured over and over. Four times as many
// lines take about four times the time, not sixteen; the two times are
// measured in the same run, the shortest of three each, so that a busy
// computer slows both (a limit of 3 s failed under a fuzzer's load,
// 9 October 2026). At most twelve times: a limit of ten failed at 10.4 on a
// slow runner of the CI (29 October 2026), and measuring over and over again
// would take sixteen.
func TestTextFrameManyJoinedTextLinesAreMeasuredInLinearTime(t *testing.T) {
	small := testJoinedLinesTime(5000)
	large := testJoinedLinesTime(20000)
	if large > 12*small {
		t.Errorf("20000 joined lines took %v, and 5000 %v", large, small)
	}
}

// testJoinedLinesTime returns the shortest of three times a paragraph of the
// joined lines is drawn.
func testJoinedLinesTime(count int) time.Duration {
	shortest := time.Duration(math.MaxInt64)
	for run := 0; run < 3; run++ {
		pdf := testNewPDF()
		font := testHelvetica(pdf)
		paragraph := NewParagraph().Add(NewTextLine(font, "word"))
		for i := 0; i < count; i++ {
			paragraph.AddJoined(NewTextLine(font, "x"))
		}
		page := NewPage(pdf, letter.Portrait())
		frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph}).SetWidth(300)
		frame.SetLocation(10, 10)
		start := time.Now()
		frame.DrawOn(page)
		shortest = min(shortest, time.Since(start))
	}
	return shortest
}

// A word wider than the frame is cut between its characters as TextBlock
// cuts one: never before a Thai vowel that stays with the letter before it,
// nor after one written before its letter. TextFrame cut after any code point
// and drew a row "าษาไ" (review of 11 October 2026, #14).
func TestTextFrameCutsAWordWhereTextBlockDoes(t *testing.T) {
	font := NewFontFromFile(testNewPDF(), testRepoPath(t, "fonts/IBMPlexSansThai/IBMPlexSansThai-Regular.otf"))
	font.SetSize(12)
	word := "ภาษาไทยภาษาไทยภาษาไทย"
	textLine := NewTextLine(font, word)
	for w := float32(1); w <= 120; w++ {
		tf := &TextFrame{w: w}
		rest := word
		for rest != "" {
			head := tf.headThatFits(textLine, rest)
			runes := []rune(head)
			if isLeadingVowel(runes[len(runes)-1]) && len(head) < len(rest) {
				t.Fatalf("width %v: %q ends on a vowel written before its letter", w, head)
			}
			rest = rest[len(head):]
			if r := []rune(rest); len(r) > 0 && staysWithPrevious(r[0]) {
				t.Fatalf("width %v: %q starts a row on a vowel that stays with the letter before it", w, rest)
			}
		}
	}
}

// A word too wide for the frame breaks at a soft hyphen, the row ending with
// a hyphen, and no soft hyphen is drawn (review of 11 October 2026, #21).
func TestTextFrameBreaksAWordAtASoftHyphen(t *testing.T) {
	font := testHelvetica(testNewPDF())
	content := testDrawJoined(testSoftHyphenWidth(font), nil, testSoftHyphenWord)
	donaudampf := strings.ToUpper(fmt.Sprintf("%x", "Donaudampf-"))
	if !strings.Contains(content, donaudampf) {
		t.Errorf("no row of Donaudampf-: %s", content)
	}
	for _, match := range regexp.MustCompile(`<([0-9A-F]+)>`).FindAllStringSubmatch(content, -1) {
		if drawn, _ := hex.DecodeString(match[1]); bytes.IndexByte(drawn, 0xAD) != -1 {
			t.Errorf("a soft hyphen is drawn: %s", content)
		}
	}
}

// testRow is a row of text that a core font drew: its baseline, from the top
// of the page, and its text.
type testRow struct {
	y    float32
	text string
}

// testRowsOf returns the rows of text that a core font drew on the page, one
// text line each, in the order they were drawn.
func testRowsOf(page *Page) []testRow {
	var rows []testRow
	pattern := regexp.MustCompile(`([0-9.]+) ([0-9.]+) Td\n\[<([0-9A-F]*)>\] TJ`)
	for _, m := range pattern.FindAllStringSubmatch(testContent(page), -1) {
		y, _ := strconv.ParseFloat(m[2], 32)
		text, _ := hex.DecodeString(m[3])
		rows = append(rows, testRow{page.height - float32(y), string(text)})
	}
	return rows
}

// A frame that breaks inside a text line ends below the last row it drew of
// it: GetTextBottom gave the bottom of the last whole text line, here the top
// of the frame, as if nothing were drawn (the review of 28 October 2026).
func TestTextFrameGetTextBottomIsTheBottomOfTheLastRowWhenTheFrameBreaksInsideATextLine(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	words := make([]string, 400)
	for i := range words {
		words[i] = strconv.Itoa(i + 1)
	}
	frame := NewTextFrame(font, []string{strings.Join(words, " ")}).SetWidth(200).SetHeight(100)
	descent := font.GetDescent(font.GetSize())
	next := 1 // The number of the word the frame draws next
	for _, y := range []float32{100, 300} {
		page := NewPage(pdf, letter.Portrait())
		frame.SetLocation(10, y)
		frame.DrawOn(page)
		rows := testRowsOf(page)
		if len(rows) < 2 {
			t.Fatalf("at %v: %d rows", y, len(rows))
		}
		// The frame goes on with the word after the last one it drew.
		if first := strings.Fields(rows[0].text)[0]; first != strconv.Itoa(next) {
			t.Errorf("at %v: the first word is %s, not %d", y, first, next)
		}
		last := rows[len(rows)-1]
		testNear(t, "the bottom of the last row", last.y+descent, frame.GetTextBottom(), testDelta)
		if frame.GetTextBottom() <= y+90 || frame.GetTextBottom() > y+100 {
			t.Errorf("at %v: the text of the frame ends at %v", y, frame.GetTextBottom())
		}
		lastWords := strings.Fields(last.text)
		next, _ = strconv.Atoi(lastWords[len(lastWords)-1])
		next++
	}
}

// A font that kerns a space with the letters beside it, as Source Serif 4 does
// T, V, W and Y, made a justified row too wide: it was measured whole, with
// the kerning, and its words placed one by one, without it, so the rows ended
// past the right edge (the review of 28 October 2026).
func TestTextFrameAJustifiedRowInAKernedFontEndsAtTheRightEdge(t *testing.T) {
	pdf := testNewPDF()
	font := testKernedFont(t, pdf, "tests/fonts/SourceSerif4-Regular.ttf", true)
	font.SetSize(14)
	text := "A Vote Was Taken Yesterday To Vary The Way We Work, and To Try It Today: " +
		"We Vote, You Wait, They Vary It, We Try Again, Today, Tomorrow, Yesterday."
	paragraph := NewParagraph().Add(NewTextLine(font, text)).SetTextAlignment(alignment.Justify)
	frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph}).SetWidth(300)
	frame.SetLocation(40, 40)
	page := NewPage(pdf, letter.Portrait())
	frame.DrawOn(page)
	// Each word of a justified row is drawn at a location of its own, and the
	// last row whole, at one: the last location of a row is its last word's.
	words := strings.Fields(text)
	locations := regexp.MustCompile(`([0-9.]+) ([0-9.]+) Td`).FindAllStringSubmatch(testContent(page), -1)
	rows := 0
	for i := 0; i < len(locations)-1; i++ {
		if locations[i+1][2] != locations[i][2] {
			x, _ := strconv.ParseFloat(locations[i][1], 32)
			testNear(t, "the end of the row of "+words[i], 340, float32(x)+font.StringWidth(14, words[i]), testDelta)
			rows++
		}
	}
	if rows < 2 {
		t.Errorf("%d justified rows", rows)
	}
}

// A text line wrapped into rows keeps its destination, in a TextFrame and a
// TextColumn, and the destination is where the text line starts: a link to it
// failed the document (the review of 30 October 2026).
func TestTextFrameAWrappedTextLineKeepsItsDestination(t *testing.T) {
	for _, column := range []bool{false, true} {
		doc := testNewDoc()
		font := testHelvetica(doc.pdf)
		page := NewPage(doc.pdf, letter.Portrait())
		NewTextLine(font, "Go").SetGoToAction("there").SetLocation(50, 50).DrawOn(page)
		line := NewTextLine(font, "one two three four five six seven").SetDestination("there")
		paragraph := NewParagraph().Add(line)
		if column {
			textColumn := NewTextColumn()
			textColumn.SetWidth(60)
			textColumn.SetLocation(100, 200)
			textColumn.AddParagraph(paragraph)
			textColumn.DrawOn(page)
		} else {
			frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph}).SetWidth(60)
			frame.SetLocation(100, 200)
			frame.DrawOn(page)
		}
		file := string(doc.complete())
		if strings.Count(file, "/Dest [") != 1 {
			t.Fatalf("column %v: no link", column)
		}
		// The first row, a font size above its baseline, and not the last
		y := page.height - (paragraph.GetTextY() - font.size)
		match := regexp.MustCompile(`/XYZ 0 ([0-9.]+) 0\]`).FindStringSubmatch(file)
		if got, _ := strconv.ParseFloat(match[1], 32); math.Abs(got-float64(y)) > 0.1 {
			t.Errorf("column %v: at %v, not %v", column, got, y)
		}
	}
}

func TestTextFrameADestinationNameUsedTwiceGoesToTheFirst(t *testing.T) {
	doc := testNewDoc()
	font := testHelvetica(doc.pdf)
	page := NewPage(doc.pdf, letter.Portrait())
	NewTextLine(font, "Go").SetGoToAction("x").SetLocation(50, 50).DrawOn(page)
	NewTextLine(font, "first").SetDestination("x").SetLocation(50, 100+font.size).DrawOn(page)
	NewTextLine(font, "second").SetDestination("x").SetLocation(50, 200+font.size).DrawOn(page)
	if file := string(doc.complete()); !strings.Contains(file, "/XYZ 0 692 0]") {
		t.Error("not the first")
	}
}

// A word broken into thousands of rows, with a text line joined to it, looked
// through the whole word for each row: quadratic time.
func TestTextFrameALongWordJoinedToTheNextIsDrawnInLinearTime(t *testing.T) {
	markup := testAdditionsMarkup(testNewPDF())
	const letters = 80000
	paragraphs := map[int]*Paragraph{
		letters:     markup.Paragraph("**" + strings.Repeat("x", letters) + "**y"),
		2 * letters: markup.Paragraph("**" + strings.Repeat("x", 2*letters) + "**y"),
	}
	testLinearTime(t, letters, func(n int) {
		frame := NewTextFrameFromParagraphs([]*Paragraph{paragraphs[n]}).SetWidth(300)
		frame.SetLocation(10, 10)
		frame.DrawOn(nil)
	})
}

// Each frame drawn copied the words left of the text line.
func TestTextFrameManyFramesOfOneTextLineAreDrawnInLinearTime(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	const words = 100000
	text := strings.Repeat("word ", 2*words)
	testLinearTime(t, words, func(n int) {
		line := NewTextLine(font, text[:5*n])
		frame := NewTextFrameFromParagraphs([]*Paragraph{NewParagraph().Add(line)}).SetWidth(300).SetHeight(60)
		frame.SetLocation(10, 10)
		for frame.HasMoreText() {
			frame.DrawOn(NewPageDetached(pdf, letter.Portrait()))
		}
	})
}

// Measured, the text is kept for the frame that draws it.
func TestTextFrameMeasuringInsideATextLineKeepsItsWords(t *testing.T) {
	doc := testNewDoc()
	font := testHelvetica(doc.pdf)
	text := strings.TrimSpace(strings.Repeat("alpha ", 40))
	frame := NewTextFrameFromParagraphs([]*Paragraph{NewParagraph().Add(NewTextLine(font, text))}).SetWidth(100).
		SetHeight(40)
	frame.SetLocation(10, 10)
	page := NewPage(doc.pdf, letter.Portrait())
	frame.DrawOn(page)
	frame.DrawOn(nil)
	before := strings.Count(testContent(page), testHex("alpha"))
	second := NewPage(doc.pdf, letter.Portrait())
	frame.DrawOn(second)
	if before == 0 || strings.Count(testContent(second), testHex("alpha")) == 0 {
		t.Errorf("%d words, then none", before)
	}
}

// A row is below the row before it, or the top of the frame, by its tallest
// text: a 48 point word after 12 point text rose out of the frame. It is
// lowered to the line of the grid that leaves it room.
func TestTextFrameALargerWordLowersItsRow(t *testing.T) {
	doc := testNewDoc()
	font := testHelvetica(doc.pdf)
	large := NewTextLine(font, "B").SetFontSize(48)
	paragraph := NewParagraph().Add(NewTextLine(font, "a").SetFontSize(12)).Add(large)
	frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph}).SetWidth(300)
	frame.SetLocation(10, 100)
	frame.DrawOn(NewPage(doc.pdf, letter.Portrait()))
	step := font.GetBodyHeight(12) + font.GetLineGap(12)
	lines := float32(math.Ceil(float64((font.GetAscent(48) - font.GetAscent(12)) / step)))
	want := 100 + font.GetAscent(12) + lines*step
	if paragraph.GetTextY() < 100+font.GetAscent(48) || math.Abs(float64(paragraph.GetTextY()-want)) > 0.01 {
		t.Errorf("baseline %v, want %v", paragraph.GetTextY(), want)
	}
	if y2 := want + font.GetDescent(48); math.Abs(float64(paragraph.GetY2()-y2)) > 0.01 ||
		math.Abs(float64(frame.GetTextBottom()-y2)) > 0.01 {
		t.Errorf("bottom %v and %v, want %v", paragraph.GetY2(), frame.GetTextBottom(), y2)
	}
	// Words of one size in two fonts stay on the baseline of the first
	mono := NewCoreFont(doc.pdf, corefont.Courier())
	even := NewParagraph().Add(NewTextLine(font, "a")).Add(NewTextLine(mono, "b"))
	frame = NewTextFrameFromParagraphs([]*Paragraph{even}).SetWidth(300)
	frame.SetLocation(10, 100)
	frame.DrawOn(NewPage(doc.pdf, letter.Portrait()))
	if want := 100 + font.GetAscent(font.size); even.GetTextY() != want {
		t.Errorf("baseline %v, want %v", even.GetTextY(), want)
	}
}

// Rows of text with smaller code in it are evenly apart wherever the code
// falls: a row that started with code was lowered for the text after it, and
// one after a row that ended in code was closer, spaced by the code's height
// (the CHANGELOG through md2pdf, 4 November 2026). A row is spaced by the
// tallest text of the row before it.
func TestTextFrameRowsWithSmallerCodeAreEvenlyApart(t *testing.T) {
	doc := testNewDoc()
	font := testHelvetica(doc.pdf)
	code := testHelvetica(doc.pdf)
	paragraph := NewParagraph()
	for i := 0; i < 8; i++ {
		paragraph.Add(NewTextLine(font, "words of text here").SetFontSize(12))
		paragraph.Add(NewTextLine(code, "code").SetFontSize(10.8))
	}
	for _, width := range []float32{60, 75, 90, 120} {
		frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph}).SetWidth(width)
		frame.SetLocation(10, 100)
		page := NewPage(doc.pdf, letter.Portrait())
		frame.DrawOn(page)
		var rows []float64
		for _, m := range regexp.MustCompile(`([\d.]+) ([\d.]+) Td`).FindAllStringSubmatch(testContent(page), -1) {
			y, _ := strconv.ParseFloat(m[2], 64)
			if len(rows) == 0 || rows[len(rows)-1] != y {
				rows = append(rows, y)
			}
		}
		if len(rows) < 4 {
			t.Fatalf("width %v: %d rows", width, len(rows))
		}
		want := float64(font.GetBodyHeight(12) + font.GetLineGap(12))
		for i := 1; i < len(rows); i++ {
			if gap := rows[i-1] - rows[i]; math.Abs(gap-want) > 0.02 {
				t.Errorf("width %v: rows %d and %d %v apart, want %v", width, i-1, i, gap, want)
			}
		}
	}
}

// A larger word makes its own row taller, not the rows after it: its row
// and the row after it are whole lines of the grid apart, the rows after
// that one line (6 December 2026: a 24 pt word in 11 pt text left an empty
// line's room under its row).
func TestTextFrameALargerWordMakesOnlyItsOwnRowTaller(t *testing.T) {
	doc := testNewDoc()
	font := testHelvetica(doc.pdf)
	big := testHelvetica(doc.pdf)
	paragraph := NewParagraph().
		Add(NewTextLine(font, "Some words of text before the ").SetFontSize(11)).
		Add(NewTextLine(big, "BIG").SetFontSize(24)).
		Add(NewTextLine(font,
			" word, and many more words after it, so that the paragraph wraps into several rows of text in a narrow frame.").SetFontSize(11))
	frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph}).SetWidth(160)
	frame.SetLocation(10, 100)
	page := NewPage(doc.pdf, letter.Portrait())
	frame.DrawOn(page)
	var rows []float64
	for _, m := range regexp.MustCompile(`([\d.]+) ([\d.]+) Td`).FindAllStringSubmatch(testContent(page), -1) {
		y, _ := strconv.ParseFloat(m[2], 64)
		if len(rows) == 0 || rows[len(rows)-1] != y {
			rows = append(rows, y)
		}
	}
	if len(rows) < 5 {
		t.Fatalf("%d rows", len(rows))
	}
	advance := float64(font.GetBodyHeight(11) + font.GetLineGap(11))
	// The word on the second row: that row lowered for it by whole lines of
	// the grid, the third under it by whole lines, the rest one line apart
	if gap := rows[0] - rows[1]; gap < 2*advance-0.02 || math.Abs(gap/advance-math.Round(gap/advance)) > 0.002 {
		t.Errorf("the large word's row %v below the first, want it lowered by whole lines", gap)
	}
	if gap := rows[1] - rows[2]; gap < advance-0.02 || math.Abs(gap/advance-math.Round(gap/advance)) > 0.002 {
		t.Errorf("the row under the large word %v below it, want whole lines", gap)
	}
	for i := 3; i < len(rows); i++ {
		if gap := rows[i-1] - rows[i]; math.Abs(gap-advance) > 0.02 {
			t.Errorf("rows %d and %d %v apart, want %v", i-1, i, gap, advance)
		}
	}
}

// A word a little taller than the main text, in a font of less descent
// (Times 11 among Courier 11): the rows after it no closer than the main
// text's advance (6 December 2026, a word in Gentium among Domitian).
func TestTextFrameAWordALittleTallerDoesNotBringTheNextRowCloser(t *testing.T) {
	doc := testNewDoc()
	font := NewCoreFont(doc.pdf, corefont.Courier())
	word := NewCoreFont(doc.pdf, corefont.TimesRoman())
	if !(word.GetAscent(11) > font.GetAscent(11) &&
		word.GetBodyHeight(11)+word.GetLineGap(11) > font.GetBodyHeight(11)+font.GetLineGap(11) &&
		word.GetBodyHeight(11)+word.GetLineGap(11)-word.GetAscent(11) <
			font.GetBodyHeight(11)+font.GetLineGap(11)-font.GetAscent(11)) {
		t.Fatal("the fonts no longer make the case")
	}
	paragraph := NewParagraph().
		Add(NewTextLine(word, "Word").SetFontSize(11)).
		Add(NewTextLine(font, " and many more words after it, so that the paragraph wraps into several rows.").
			SetFontSize(11))
	frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph}).SetWidth(200)
	frame.SetLocation(10, 100)
	page := NewPage(doc.pdf, letter.Portrait())
	frame.DrawOn(page)
	var rows []float64
	for _, m := range regexp.MustCompile(`([\d.]+) ([\d.]+) Td`).FindAllStringSubmatch(testContent(page), -1) {
		y, _ := strconv.ParseFloat(m[2], 64)
		if len(rows) == 0 || rows[len(rows)-1] != y {
			rows = append(rows, y)
		}
	}
	if len(rows) < 3 {
		t.Fatalf("%d rows", len(rows))
	}
	advance := float64(font.GetBodyHeight(11) + font.GetLineGap(11))
	for i := 1; i < len(rows); i++ {
		if gap := rows[i-1] - rows[i]; math.Abs(gap-advance) > 0.02 {
			t.Errorf("rows %d and %d %v apart, want %v", i-1, i, gap, advance)
		}
	}
}

// The alternate description of a text line in a paragraph, of a tagged
// document, is of one Span among the words, however many rows it wraps into.
func TestTextFrameATextLineInATaggedParagraphKeepsItsDescription(t *testing.T) {
	doc := testNewDoc()
	doc.pdf.SetCompliance(compliance.PDF_UA_1).SetTitle("Test")
	font := testPlexSans(doc.pdf)
	paragraph := NewParagraph().
		Add(NewTextLine(font, "Before")).
		Add(NewTextLine(font, "H2O is a very long formula").SetAltDescription("Water")).
		Add(NewTextLine(font, "after"))
	frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph}).SetWidth(60)
	frame.SetLocation(10, 10)
	page := NewPage(doc.pdf, letter.Portrait())
	frame.DrawOn(page)
	content := testContent(page)
	if strings.Count(content, "/Span <</MCID") < 2 {
		t.Errorf("%d Span marked contents", strings.Count(content, "/Span <</MCID"))
	}
	if strings.Index(content, "/P <</MCID 0") != strings.Index(content, "/P <</MCID") {
		t.Error("the first word is not of the paragraph")
	}
	raw := string(doc.complete())
	if strings.Count(raw, "/S /Span") != 1 || strings.Count(raw, "/Alt ") != 1 {
		t.Errorf("%d Span and %d Alt", strings.Count(raw, "/S /Span"), strings.Count(raw, "/Alt "))
	}
}

// Spaces in code are as they are written, in a TextFrame: `a  b` was a b.
func TestTextFrameCodeKeepsItsSpaces(t *testing.T) {
	testWant(t, `["a " "b"]`, fmt.Sprintf("%q", splitKeepingSpaces("a  b")))
	testWant(t, `["a  " "b"]`, fmt.Sprintf("%q", splitKeepingSpaces("a   b")))
	testWant(t, `[" a" "b "]`, fmt.Sprintf("%q", splitKeepingSpaces(" a b  ")))
	doc := testNewDoc()
	markup := testAdditionsMarkup(doc.pdf)
	frame := NewTextFrameFromParagraphs([]*Paragraph{markup.Paragraph("x `a  b` y z  w")}).SetWidth(300)
	frame.SetLocation(10, 10)
	page := NewPage(doc.pdf, letter.Portrait())
	frame.DrawOn(page)
	content := testContent(page)
	if !strings.Contains(content, testHex("a  b ")) {
		t.Errorf("no a  b in %q", content)
	}
	if !strings.Contains(content, testHex(" y z w")) && !strings.Contains(content, testHex("y z w")) {
		t.Errorf("the spaces of plain text stay one: %q", content)
	}
}

func TestParagraphAnEmptyParagraphStartsWithNothing(t *testing.T) {
	if NewParagraph().StartsWith("a") || NewParagraph().StartsWith("") {
		t.Error("an empty paragraph starts with a token")
	}
}

// A larger word lowers its row: when that takes the row past the height of
// the frame, the word stays for the next frame, and the row is drawn without it.
func TestTextFrameALargerWordThatLowersARowOutOfTheFrameStaysForTheNextFrame(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	font.SetSize(10)
	big := testHelvetica(pdf)
	big.SetSize(40)
	page := NewPage(pdf, testLetterPortrait())
	paragraphs := func(words ...*TextLine) []*Paragraph {
		second := NewParagraph()
		for _, word := range words {
			second.Add(word)
		}
		return []*Paragraph{NewParagraph().Add(NewTextLine(font, "one")), second}
	}
	sized := paragraphs(NewTextLine(font, "two"))
	measured := NewTextFrameFromParagraphs(sized).SetWidth(300)
	measured.SetLocation(10, 10)
	measured.DrawOn(page)
	height := sized[1].GetY2() - 10 + 1

	frame := NewTextFrameFromParagraphs(paragraphs(NewTextLine(font, "two"), NewTextLine(big, "BIG"))).SetWidth(300)
	frame.SetLocation(10, 10)
	frame.SetHeight(height)
	frame.DrawOn(page)
	if frame.GetTextBottom() > 10+height {
		t.Errorf("the text ends at %v, below the frame, which ends at %v", frame.GetTextBottom(), 10+height)
	}
	if !frame.HasMoreText() {
		t.Error("the frame took the larger word")
	}
	frame.SetLocation(10, 100)
	frame.SetHeight(100)
	frame.DrawOn(page)
	if frame.HasMoreText() {
		t.Error("the next frame did not take the larger word")
	}
}

// The matrix of SVG text keeps a small scale: hundredths made 0.075 come out as
// 0.08, and 0.004 as nothing.
func TestSVGTextKeepsTheScaleOfItsMatrix(t *testing.T) {
	pdf := testNewPDF()
	page := NewPage(pdf, testLetterPortrait())
	page.showSVGText(testHelvetica(pdf), "a", [6]float32{0.075, 0, 0, 0.004, 1.5, 2})
	if !strings.Contains(string(page.buf), "0.075 0 0 0.004 1.5 2 Tm") {
		t.Errorf("the page has %q", page.buf)
	}
}

// The size of SVG text keeps a small value: hundredths made 0.125 come out as
// 0.13, and 0.004 as nothing.
func TestSVGTextKeepsItsFontSize(t *testing.T) {
	pdf := testNewPDF()
	page := NewPage(pdf, testLetterPortrait())
	page.drawSVGText(testHelvetica(pdf), 0.125, []svgTextPiece{{"a", [6]float32{1, 0, 0, 1, 0, 0}}}, 0)
	if !strings.Contains(string(page.buf), " 0.125 Tf") {
		t.Errorf("the page has %q", page.buf)
	}
}

// testBaselines returns the baselines of the rows a frame draws, as its
// listener is told them; a negative spacing leaves the default.
func testBaselines(lineSpacing float32) []float32 {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	text := NewParagraph().Add(NewTextLine(font, "one two three four five six seven eight nine ten"))
	frame := NewTextFrameFromParagraphs([]*Paragraph{text}).SetWidth(60)
	frame.SetLocation(10, 10)
	if lineSpacing >= 0 || lineSpacing != lineSpacing {
		frame.SetLineSpacing(lineSpacing)
	}
	var ys []float32
	frame.SetListener(func(line *TextLine, x, y float32, source *TextLine) {
		if len(ys) == 0 || ys[len(ys)-1] != y {
			ys = append(ys, y)
		}
	})
	frame.DrawOn(NewPage(pdf, testLetterPortrait()))
	return ys
}

func TestTextFrameLineSpacingOfOneIsTheLayoutAsItWas(t *testing.T) {
	before := testBaselines(-1)
	if len(before) < 3 {
		t.Fatalf("rows: %v", before)
	}
	for _, spacing := range []float32{1, float32(math.NaN())} {
		after := testBaselines(spacing)
		if fmt.Sprint(after) != fmt.Sprint(before) {
			t.Errorf("spacing %v: %v, not %v", spacing, after, before)
		}
	}
}

// The line spacing spaces the rows, and the empty line between two paragraphs
// is one line of the same spacing.
func TestTextFrameLineSpacingSpacesTheRowsAndTheEmptyLine(t *testing.T) {
	one := testBaselines(-1)
	two := testBaselines(2)
	testNear(t, "double", 2*(one[1]-one[0]), two[1]-two[0], testDelta)
	most := testBaselines(10)
	testNear(t, "at most 3", 3*(one[1]-one[0]), most[1]-most[0], testDelta)
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	first := NewParagraph().Add(NewTextLine(font, "one"))
	second := NewParagraph().Add(NewTextLine(font, "two"))
	frame := NewTextFrameFromParagraphs([]*Paragraph{first, second}).SetWidth(300).SetLineSpacing(2)
	frame.SetLocation(10, 10)
	frame.DrawOn(NewPage(pdf, testLetterPortrait()))
	testNear(t, "the paragraphs' gap", 2*(two[1]-two[0]), second.GetY1()-first.GetY1(), testDelta)
}

func TestTextFrameTheListenerIsToldOfEachPieceDrawnWithItsSourceAndNotOfMeasuring(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	plain := NewTextLine(font, "Some words, ")
	bold := NewTextLine(font, "then more words")
	text := NewParagraph().Add(plain).Add(bold)
	frame := NewTextFrameFromParagraphs([]*Paragraph{text}).SetWidth(70)
	frame.SetLocation(10, 10)
	drawn := map[*TextLine]string{}
	var xs []float32
	frame.SetListener(func(line *TextLine, x, y float32, source *TextLine) {
		drawn[source] += line.GetText()
		xs = append(xs, x)
	})
	frame.DrawOn(nil)
	if len(drawn) != 0 {
		t.Fatalf("told of measuring: %v", drawn)
	}
	frame.DrawOn(NewPage(pdf, testLetterPortrait()))
	if got := strings.ReplaceAll(drawn[plain], " ", ""); got != "Somewords," {
		t.Errorf("the first source's pieces: %q", got)
	}
	if got := strings.ReplaceAll(drawn[bold], " ", ""); got != "thenmorewords" {
		t.Errorf("the second source's pieces: %q", got)
	}
	testNear(t, "the first piece's x", 10, xs[0], testDelta)
}

// testPieces returns the pieces a frame of the width at x 10 tells its
// listener of, with their baselines.
func testPieces(pdf *PDF, paragraphs []*Paragraph, width, lineSpacing float32) ([]string, []float32) {
	frame := NewTextFrameFromParagraphs(paragraphs).SetWidth(width).SetLineSpacing(lineSpacing)
	frame.SetLocation(10, 10)
	var texts []string
	var ys []float32
	frame.SetListener(func(line *TextLine, x, y float32, source *TextLine) {
		texts = append(texts, line.GetText())
		ys = append(ys, y)
	})
	frame.DrawOn(NewPage(pdf, testLetterPortrait()))
	return texts, ys
}

// The empty rows of <br><br> are as far apart as the rows of text, with the
// line spacing too.
func TestTextFrameLineSpacingSpacesTheEmptyRowsOfLineBreaks(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	markup := NewMarkup(font, font, font, font, font)
	for _, spacing := range []float32{1, 2} {
		texts, ys := testPieces(pdf, []*Paragraph{markup.Paragraph("one<br><br>two<br>three")}, 300, spacing)
		if len(ys) != 3 {
			t.Fatalf("spacing %v: %q", spacing, texts)
		}
		testNear(t, fmt.Sprint("one to two at spacing ", spacing), 2*(ys[2]-ys[1]), ys[1]-ys[0], testDelta)
	}
}

// A word joined to a letter wider than the frame was drawn whole on the
// letter's row, far past the right edge: room was kept for it, though it was
// never measured. It goes on the next row, broken as it needs.
func TestTextFrameAWordJoinedToALetterWiderThanTheFrameIsBrokenOnTheNextRows(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	for _, first := range []string{"W", "i"} {
		paragraph := NewParagraph().Add(NewTextLine(font, first)).AddJoined(NewTextLine(font, "ords next"))
		texts, _ := testPieces(pdf, []*Paragraph{paragraph}, 5, 1)
		for _, text := range texts {
			if utf8.RuneCountInString(strings.TrimSpace(text)) > 1 {
				t.Errorf("%s: a piece of more than one letter in a frame 5 wide: %q", first, texts)
				break
			}
		}
	}
}

// A text line whose first word goes on the next row leaves an empty part at
// the end of the row, which draws nothing, and the listener is not told of it.
func TestTextFrameTheListenerIsNotToldOfAnEmptyPiece(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	paragraph := NewParagraph().
		Add(NewTextLine(font, "Some words ")).
		Add(NewTextLine(font, "boldly here"))
	texts, _ := testPieces(pdf, []*Paragraph{paragraph}, font.StringWidth(font.GetSize(), "Some words")+1, 1)
	for _, text := range texts {
		if text == "" {
			t.Errorf("an empty piece in %q", texts)
			break
		}
	}
	if strings.ReplaceAll(strings.Join(texts, ""), " ", "") != "Somewordsboldlyhere" {
		t.Errorf("the pieces: %q", texts)
	}
}

// A letter with more combining marks than a row is measured in at once, and
// wider than the frame, is drawn whole, with every mark, on a row of its own.
func TestTextFrameALetterWithManyMarksWiderThanTheFrameKeepsThemAll(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	letter := "W" + strings.Repeat("́", 300)
	texts, _ := testPieces(pdf, []*Paragraph{NewParagraph().Add(NewTextLine(font, letter+" end"))}, 5, 1)
	if len(texts) == 0 || texts[0] != letter+" " || strings.Join(texts, "") != letter+" end " {
		t.Errorf("%d characters drawn of %d", utf8.RuneCountInString(strings.Join(texts, "")),
			utf8.RuneCountInString(letter+" end "))
	}
}

// Skip goes past what fits as DrawOn(page) does, drawing nothing: the next
// DrawOn goes on from the same place (5 December 2026, for columns
// balanced).
func TestTextFrameSkipGoesOnAsDrawOnDoes(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	words := strings.Repeat("Words of a column, a line of them, and more words after. ", 12)
	frameOf := func(text string, w, h float32) *TextFrame {
		frame := NewTextFrameFromParagraphs([]*Paragraph{
			NewParagraph().Add(NewTextLine(font, text)),
			NewParagraph().Add(NewTextLine(font, text)),
		}).SetWidth(w).SetHeight(h)
		frame.SetLocation(10, 10)
		return frame
	}
	drawn := frameOf(words, 150, 80)
	skipped := frameOf(words, 150, 80)
	page := NewPage(pdf, testLetterPortrait())
	columns := 0
	for drawn.HasMoreText() {
		a := drawn.DrawOn(page)
		b := skipped.Skip()
		if a != b || drawn.GetTextBottom() != skipped.GetTextBottom() || drawn.HasMoreText() != skipped.HasMoreText() {
			t.Fatalf("column %d: drawn %v %v, skipped %v %v", columns, a, drawn.GetTextBottom(), b,
				skipped.GetTextBottom())
		}
		columns++
	}
	if columns <= 3 {
		t.Errorf("the text in %d columns", columns)
	}
	// Measuring keeps the place; skipping does not
	measured := frameOf("one two three", 300, 100)
	measured.DrawOn(nil)
	if !measured.HasMoreText() {
		t.Error("measuring went on")
	}
	measured.Skip()
	if measured.HasMoreText() {
		t.Error("skipping did not go on")
	}
}

// A U+3000 IDEOGRAPHIC SPACE where two joined text lines of Korean, or of
// Latin, meet keeps them apart, as a space does; and a joined text line of
// only U+3000, which has no word, does not stop the frame.
func TestTextFrameAnIdeographicSpaceWhereTheyMeetKeepsJoinedTextLinesApart(t *testing.T) {
	for _, words := range [][2]string{{"안녕", "세계"}, {"one", "two"}} {
		apart := testDrawJoined(300, nil, words[0], words[1])
		for _, texts := range [][]string{{words[0] + "\u3000", "+" + words[1]}, {words[0], "+\u3000" + words[1]}} {
			if got := testDrawJoined(300, nil, texts...); got != apart {
				t.Errorf("%q drawn as\n%s\nnot as\n%s", texts, got, apart)
			}
		}
	}
	if message, panicked := testPanic(func() { testDrawJoined(300, nil, "안녕", "+\u3000", "+세계") }); panicked {
		t.Errorf("a joined text line of only U+3000: %s", message)
	}
}

// testThreeRows draws a paragraph of 10 pt text, one of the size, and one of
// 10 pt text again, each one line, and returns their baselines and the step
// of the grid.
func testThreeRows(size float32, gap ...float32) (rows []float32, step float32) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	body := func() *Paragraph {
		return NewParagraph().Add(NewTextLine(font, "The text of the paragraph, longer than the name").SetFontSize(10))
	}
	name := NewParagraph().Add(NewTextLine(font, "Name").SetFontSize(size))
	frame := NewTextFrameFromParagraphs([]*Paragraph{body(), name, body()}).SetWidth(400)
	if len(gap) > 0 {
		frame.SetParagraphGap(gap[0])
	}
	frame.SetLocation(10, 10)
	rows, _ = testFrameRows(frame, NewPage(pdf, testLetterPortrait()))
	return rows, font.GetBodyHeight(10) + font.GetLineGap(10)
}

// A paragraph a little larger than the text, a name of 13 points among
// paragraphs of 10, is on the next line but one, as a paragraph of the text
// is: the empty lines above and below it take what it rises above the text
// and reaches below it. Each such paragraph took two lines more, so a notice
// of eight names ran past the bottom of the page (the benchmark of 12
// December 2026).
func TestTextFrameASlightlyLargerParagraphTakesNoMoreLines(t *testing.T) {
	rows, step := testThreeRows(13)
	if len(rows) != 3 {
		t.Fatalf("%d rows: %v", len(rows), rows)
	}
	testNear(t, "the name below the text", 2*step, rows[1]-rows[0], testDelta)
	testNear(t, "the text below the name", 2*step, rows[2]-rows[1], testDelta)
}

// A heading much larger than the text still goes lower by whole lines, for
// what it rises above the text past half the empty line, the rows on the
// grid; the text after it is on the next line but one, the empty line taking
// the little it reaches below the text.
func TestTextFrameAMuchLargerParagraphTakesWholeLines(t *testing.T) {
	rows, step := testThreeRows(30)
	if len(rows) != 3 {
		t.Fatalf("%d rows: %v", len(rows), rows)
	}
	testNear(t, "the heading below the text", 4*step, rows[1]-rows[0], testDelta)
	testNear(t, "the text below the heading", 2*step, rows[2]-rows[1], testDelta)
}

// SetParagraphGap sets the space from the bottom of the text of a paragraph
// to the top of the text of the next, off the grid.
func TestTextFrameSetParagraphGapIsTheSpaceBetweenTheParagraphs(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	first := NewParagraph().Add(NewTextLine(font, "one"))
	second := NewParagraph().Add(NewTextLine(font, "two"))
	frame := NewTextFrameFromParagraphs([]*Paragraph{first, second}).SetWidth(300).SetParagraphGap(6)
	frame.SetLocation(10, 10)
	frame.DrawOn(NewPage(pdf, testLetterPortrait()))
	testNear(t, "the gap", 6, second.GetY1()-first.GetY2(), testDelta)

	// A larger paragraph goes lower by as much as it rises above the text,
	// not by whole lines
	rows, _ := testThreeRows(13, 6)
	rise := font.GetAscent(13) - font.GetAscent(10)
	want := font.GetDescent(10) + 6 + font.GetAscent(10) + rise
	testNear(t, "the name below the text", want, rows[1]-rows[0], testDelta)
	deeper := font.GetDescent(13) - font.GetDescent(10)
	want = font.GetDescent(10) + 6 + font.GetAscent(10) + deeper
	testNear(t, "the text below the name", want, rows[2]-rows[1], testDelta)

	// A negative gap is taken as 0
	frame = NewTextFrameFromParagraphs([]*Paragraph{first, second}).SetWidth(300).SetParagraphGap(-5)
	frame.SetLocation(10, 10)
	frame.DrawOn(NewPage(pdf, testLetterPortrait()))
	testNear(t, "a negative gap", 0, second.GetY1()-first.GetY2(), testDelta)
}

// With SetParagraphGap, the gap is from the text of the paragraphs, in any
// font and size: a paragraph in a font taller or deeper than the main text's,
// or smaller, is as far from its neighbors as the gap. It was measured from
// the main text's ascent and descent, so a deeper font overlapped the next
// paragraph at a gap of 0, and smaller text was further away (the review of
// 12 December 2026).
func TestTextFrameSetParagraphGapIsFromTheTextInAnyFontAndSize(t *testing.T) {
	pdf := testNewPDF()
	helvetica := testHelvetica(pdf)
	plex := NewFontFromFile(pdf, testRepoPath(t, "resources/fonts/IBMPlexSans/IBMPlexSans-Regular.otf"))
	mono := NewFontFromFile(pdf, testRepoPath(t, "resources/fonts/CascadiaMono/CascadiaMono-Regular.otf"))
	text := "The main text of the frame, in Helvetica at 10 points, the most of its characters. "
	paragraph := func(font *Font, size float32, s string) *Paragraph {
		return NewParagraph().Add(NewTextLine(font, s).SetFontSize(size))
	}
	for _, gap := range []float32{0, 6} {
		paragraphs := []*Paragraph{
			paragraph(helvetica, 10, text+text+text), paragraph(plex, 10, "Plex at 10"),
			paragraph(helvetica, 8, "Helvetica at 8"), paragraph(mono, 10, "Cascadia Mono at 10"),
			paragraph(plex, 7, "Plex at 7"), paragraph(helvetica, 10, text),
		}
		frame := NewTextFrameFromParagraphs(paragraphs).SetWidth(300).SetParagraphGap(gap)
		frame.SetLocation(10, 10)
		frame.DrawOn(NewPage(pdf, testLetterPortrait()))
		for i := 1; i < len(paragraphs); i++ {
			testNear(t, "the gap above paragraph "+strconv.Itoa(i), gap,
				paragraphs[i].GetY1()-paragraphs[i-1].GetY2(), testDelta)
		}
	}
}
