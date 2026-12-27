// wordprocessorlayout_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"fmt"
	"math"
	"strings"
	"testing"

	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/structelem"
)

// TextFrame's SetWordProcessorLayout; the same tests are in every port.

// wpRows is the rows a frame draws: the text and the baseline of each, and the
// x of each label.
type wpRows struct {
	texts  []string
	ys     []float32
	labels []float32
}

func wpText(font *Font, size float32, text string) *Paragraph {
	return NewParagraph().Add(NewTextLine(font, text).SetFontSize(size))
}

func wpHeading(font *Font, size float32, text string) *Paragraph {
	return wpText(font, size, text).SetStructureType(structelem.H2)
}

// wpFrame returns a frame at 40, 50 in the layout, which tells of its rows.
func wpFrame(rows *wpRows, width float32, paragraphs ...*Paragraph) *TextFrame {
	*rows = wpRows{}
	frame := NewTextFrameFromParagraphs(paragraphs).SetWidth(width).SetWordProcessorLayout(true)
	frame.SetLocation(40, 50)
	return frame.SetListener(func(line *TextLine, x, y float32, source *TextLine) {
		last := len(rows.ys) - 1
		switch {
		case source == nil:
			rows.labels = append(rows.labels, x)
		case last >= 0 && rows.ys[last] == y:
			rows.texts[last] += line.GetText()
		default:
			rows.texts = append(rows.texts, line.GetText())
			rows.ys = append(rows.ys, y)
		}
	})
}

func wpNear(t *testing.T, want, got float32) {
	t.Helper()
	if math.Abs(float64(want-got)) > 0.01 {
		t.Errorf("%v, not %v", got, want)
	}
}

// lines returns the lines of the grid of the font at 12 points the rows are on.
func (rows *wpRows) lines(t *testing.T, font *Font) string {
	t.Helper()
	step := font.GetBodyHeight(12) + font.GetLineGap(12)
	var lines []string
	for _, y := range rows.ys {
		line := float64((y - 50 - font.GetAscent(12)) / step)
		if math.Abs(line-math.Round(line)) > 0.001 {
			t.Errorf("off the grid: %v", rows.ys)
		}
		lines = append(lines, fmt.Sprint(math.Round(line)))
	}
	return strings.Join(lines, " ")
}

func TestWordProcessorLayoutParagraphsAreOnTheNextLineAndHeadingsAfterAnEmptyOne(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	var rows wpRows
	wpFrame(&rows, 300, wpText(font, 12, "one"), wpText(font, 12, "two"), wpText(font, 12, "\u00A0"),
		wpText(font, 12, "after the empty line"), wpHeading(font, 12, "A heading"),
		wpText(font, 12, "its text"), wpHeading(font, 8, "Smaller than the text"),
		wpText(font, 12, "more of the text")).DrawOn(NewPage(pdf, testLetterPortrait()))
	// The no-break space of the third, an empty line, is told of or not by its
	// row; the rows after it are where they are either way
	lines := rows.lines(t, font)
	if !strings.HasPrefix(lines, "0 1") || !strings.HasSuffix(lines, "3 5 6 7 8") {
		t.Error(lines)
	}
}

func TestWordProcessorLayoutAHeadingIsNeverTheLastOfAFrame(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	var rows wpRows
	frame := wpFrame(&rows, 300, wpText(font, 12, "one"), wpHeading(font, 12, "A heading"),
		wpText(font, 12, "its text"))
	// Room for the heading on line 2, not for its text on line 3
	step := font.GetBodyHeight(12) + font.GetLineGap(12)
	frame.SetHeight(font.GetAscent(12) + float32(2.5*step) + font.GetDescent(12))
	page := NewPage(pdf, testLetterPortrait())
	frame.DrawOn(page)
	if got := strings.Join(rows.texts, "|"); got != "one " {
		t.Error(got)
	}
	frame.SetLocation(40, 300)
	frame.DrawOn(page)
	if got := strings.Join(rows.texts, "|"); got != "one |A heading |its text " {
		t.Error(got)
	}
}

func TestWordProcessorLayoutTheFirstRowsOfFramesSideBySideAreLevel(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	page := NewPage(pdf, testLetterPortrait())
	var rows wpRows
	large := wpFrame(&rows, 300, wpText(font, 30, "Large"), wpText(font, 12, "a longer text under it"))
	large.DrawOn(page)
	first := rows.ys[0]
	wpNear(t, 50+font.GetAscent(30), first)
	needs := large.GetFirstRowAscent()
	wpNear(t, font.GetAscent(30), needs)
	small := wpFrame(&rows, 300, wpText(font, 12, "Small"), wpText(font, 12, "the text under it"))
	small.SetFirstRowAscent(needs).DrawOn(page)
	wpNear(t, first, rows.ys[0])
	wpNear(t, font.GetBodyHeight(12)+font.GetLineGap(12), rows.ys[1]-rows.ys[0])
	// What its own text needs is told still
	wpNear(t, font.GetAscent(12), small.GetFirstRowAscent())
}

func TestWordProcessorLayoutListsHangAndTheNumberedAreTaggedSo(t *testing.T) {
	testAllowCoreFonts(t)
	doc := testNewDoc()
	doc.pdf.SetCompliance(compliance.PDF_UA_1).SetTitle("Test")
	font := testHelvetica(doc.pdf)
	var items []*Paragraph
	for _, mark := range []string{"1.", "2.", "-", "1.", "1."} {
		items = append(items, wpText(font, 12, "an item of two rows").SetListLabel(NewTextLine(font, mark), 20))
	}
	var rows wpRows
	frame := wpFrame(&rows, 90, items...)
	var xs []float32
	frame.SetListener(func(_ *TextLine, x, _ float32, source *TextLine) {
		if source == nil {
			rows.labels = append(rows.labels, x)
		} else {
			xs = append(xs, x)
		}
	})
	// The label of an item over two frames is drawn once
	step := font.GetBodyHeight(12) + font.GetLineGap(12)
	frame.SetHeight(font.GetAscent(12) + float32(2.5*step))
	page := NewPage(doc.pdf, testLetterPortrait())
	for frame.HasMoreText() {
		frame.DrawOn(nil)
		frame.DrawOn(page)
	}
	if got := fmt.Sprint(rows.labels); got != "[40 40 40 40 40]" {
		t.Error(got)
	}
	if len(xs) != 10 {
		t.Errorf("%d pieces, not 10", len(xs))
	}
	for _, x := range xs {
		wpNear(t, 60, x)
	}
	raw := string(doc.complete())
	if got := strings.Count(raw, "/S /Lbl\n"); got != 5 {
		t.Errorf("%d labels, not 5", got)
	}
	lists, numbered := strings.Count(raw, "/S /L\n"), strings.Count(raw, "/ListNumbering /Decimal")
	if numbered != lists-1 {
		t.Errorf("%d of %d lists are numbered, not every one but the one of the dash", numbered, lists)
	}
}

func TestWordProcessorLayoutALongWordOfJoinedTextLinesFillsItsRows(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	is := strings.Repeat("i", 100)
	// 100 i are narrower than the frame, and more than the room after "wwwwwwwwwwwwwwwwwwww"
	width := font.StringWidth(12, is+"wwwww")
	paragraph := NewParagraph().Add(NewTextLine(font, "wwwwwwwwwwwwwwwwwwww "+is).SetFontSize(12)).
		AddJoined(NewTextLine(font, "wwwwwwwwww end").SetFontSize(12))
	var rows wpRows
	wpFrame(&rows, width, paragraph).DrawOn(NewPage(pdf, testLetterPortrait()))
	if len(rows.texts) != 2 || !strings.HasPrefix(rows.texts[0], "wwwwwwwwwwwwwwwwwwww iiiiiiiiii") ||
		strings.Join(rows.texts, "") != "wwwwwwwwwwwwwwwwwwww "+is+"wwwwwwwwww end " {
		t.Error(rows.texts)
	}
}

// A frame measured in the middle of a long word draws as one not measured.
func TestWordProcessorLayoutMeasuringInsideALongWordChangesNothing(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	var expected string
	for _, measured := range []bool{false, true} {
		paragraph := NewParagraph().Add(NewTextLine(font, "wwwwwwwwwwwwwwwwwwwwwwwww")).
			AddJoined(NewTextLine(font, "wwwww")).AddJoined(NewTextLine(font, "wwwwwww and more words"))
		var rows wpRows
		frame := wpFrame(&rows, 100, paragraph)
		page := NewPage(pdf, testLetterPortrait())
		for i := 0; i < 20 && frame.HasMoreText(); i++ {
			if measured {
				frame.SetHeight(500).DrawOn(nil)
			}
			frame.SetHeight(1).SetLocation(40, 50+float32(20*float32(i)))
			frame.DrawOn(page)
		}
		got := strings.Join(rows.texts, "|")
		if !measured {
			expected = got
		} else if got != expected {
			t.Errorf("%q, not %q", got, expected)
		}
	}
}
