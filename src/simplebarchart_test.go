// simplebarchart_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"math"
	"regexp"
	"strconv"
	"strings"
	"testing"

	"github.com/edragoev1/pdfjet/v9/src/color"
)

func testSimpleBarChart(pdf *PDF) *SimpleBarChart {
	font := testHelvetica(pdf)
	chart := NewSimpleBarChart(font, font).SetWidth(330)
	chart.SetLocation(50, 50)
	return chart.SetTitle("Statement, 12 pages").SetSubtitle("warm ms").
		Add("PDFjet", 7.3).Add("iText", 72.6).Add("OpenPDF", 18.4).Add("PDFBox", 44.1)
}

// testRectWidths returns the widths of the rectangles filled on the page, in
// the order they were drawn.
func testRectWidths(t *testing.T, content string) []float32 {
	t.Helper()
	widths := make([]float32, 0)
	for _, m := range regexp.MustCompile(`([-\d.]+) ([-\d.]+) ([-\d.]+) ([-\d.]+) re`).
		FindAllStringSubmatch(content, -1) {
		w, err := strconv.ParseFloat(m[3], 32)
		if err != nil {
			t.Fatal(err)
		}
		widths = append(widths, float32(w))
	}
	return widths
}

func TestSimpleBarChartEachBarIsItsShareOfTheLargestValue(t *testing.T) {
	pdf := testNewPDF()
	page := NewPage(pdf, testLetterPortrait())
	chart := testSimpleBarChart(pdf)
	chart.DrawOn(page)
	widths := testRectWidths(t, testContent(page))
	if len(widths) != 5 {
		t.Fatalf("%d rectangles, not the panel and 4 bars: %v", len(widths), widths)
	}
	testNear(t, "the panel", 330, widths[0], testDelta)
	longest := widths[2] // iText's 72.6
	testNear(t, "PDFjet", longest*7.3/72.6, widths[1], 0.05)
	testNear(t, "OpenPDF", longest*18.4/72.6, widths[3], 0.05)
	testNear(t, "PDFBox", longest*44.1/72.6, widths[4], 0.05)
}

func TestSimpleBarChartTheHighlightedBarHasItsOwnColor(t *testing.T) {
	for _, highlighted := range []bool{true, false} {
		pdf := testNewPDF()
		page := NewPage(pdf, testLetterPortrait())
		chart := testSimpleBarChart(pdf).SetHighlightColor(color.Red)
		if highlighted {
			chart.SetHighlight(0)
		}
		chart.DrawOn(page)
		if got := strings.Contains(testContent(page), "1 0 0 rg"); got != highlighted {
			t.Errorf("highlighted %v: the highlight color drawn %v", highlighted, got)
		}
	}
}

func TestSimpleBarChartDescribesItselfFromItsValues(t *testing.T) {
	chart := testSimpleBarChart(testNewPDF()).SetFractionDigits(1)
	want := "Statement, 12 pages. Warm ms: PDFjet 7.3, iText 72.6, OpenPDF 18.4, PDFBox 44.1."
	if got := chart.getAltDescription(); got != want {
		t.Errorf("got %q, want %q", got, want)
	}
	chart.SetAltDescription("Four libraries")
	if got := chart.getAltDescription(); got != "Four libraries" {
		t.Errorf("the description set: got %q", got)
	}
}

func TestSimpleBarChartValuesHaveTheDigitsTheyNeedUnlessSet(t *testing.T) {
	chart := testSimpleBarChart(testNewPDF())
	if got := chart.label(7.25); got != "7.25" {
		t.Errorf("7.25 written %q", got)
	}
	if got := chart.label(72); got != "72" {
		t.Errorf("72 written %q", got)
	}
	chart.SetFractionDigits(1)
	if got := chart.label(72); got != "72.0" {
		t.Errorf("72 with one digit written %q", got)
	}
}

func TestSimpleBarChartIsAsTallAsItsRows(t *testing.T) {
	pdf := testNewPDF()
	page := NewPage(pdf, testLetterPortrait())
	chart := testSimpleBarChart(pdf)
	h := chart.GetHeight()
	xy := chart.DrawOn(page)
	testAssertXY(t, 380, 50+h, xy)
	taller := testSimpleBarChart(pdf).Add("Another", 10)
	testNear(t, "a row more", h+chart.rowHeight(), taller.GetHeight(), testDelta)
}

func TestSimpleBarChartANegativeValueHasNoBarButItsValue(t *testing.T) {
	pdf := testNewPDF()
	page := NewPage(pdf, testLetterPortrait())
	font := testHelvetica(pdf)
	chart := NewSimpleBarChart(font, font).Add("up", 5).Add("down", -2)
	chart.DrawOn(page)
	content := testContent(page)
	if widths := testRectWidths(t, content); len(widths) != 2 {
		t.Errorf("%d rectangles, not the panel and one bar: %v", len(widths), widths)
	}
	if !strings.Contains(content, testHex("-2")) {
		t.Errorf("the negative value not written in %q", content)
	}
}

func TestSimpleBarChartWithoutBarsDrawsNothing(t *testing.T) {
	pdf := testNewPDF()
	page := NewPage(pdf, testLetterPortrait())
	font := testHelvetica(pdf)
	NewSimpleBarChart(font, font).SetTitle("Nothing").DrawOn(page)
	if len(page.GetContent()) != 0 {
		t.Errorf("content %q", testContent(page))
	}
}

// A name wider than two fifths of the chart is shortened with an ellipsis,
// and the bars keep their room: in a chart narrower than its names they went
// to nothing, the values past the panel (review of 26 October 2026). The
// description keeps the name whole.
func TestSimpleBarChartALongNameIsShortened(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	page := NewPage(pdf, testLetterPortrait())
	name := "A name far too long for the column of names of this chart"
	chart := NewSimpleBarChart(font, font).SetWidth(200).Add(name, 5).Add("b", 3)
	chart.DrawOn(page)
	content := testContent(page)
	if strings.Contains(content, testHex(name)) {
		t.Errorf("the name is drawn whole in %q", content)
	}
	shortened := shorten(font, font.size, name, float32(0.4*(200-float32(2*font.size))))
	// The ellipsis is 85 in WinAnsi, the encoding of a core font
	start := strings.TrimSuffix(shortened, "…")
	if !strings.HasSuffix(shortened, "…") || !strings.Contains(content, testHex(start)+"85>") {
		t.Errorf("%q is not drawn in %q", shortened, content)
	}
	if !strings.Contains(chart.getAltDescription(), name) {
		t.Errorf("the description %q does not keep the name whole", chart.getAltDescription())
	}
	cases := []struct {
		text  string
		width float32
		want  string
	}{
		{"A name", font.StringWidth(10, "A n…"), "A n…"},
		{"A name", 100, "A name"},
		{"A  name", font.StringWidth(10, "A …") - 0.1, "A…"}, // The spaces before the ellipsis go
	}
	for _, c := range cases {
		if got := shorten(font, 10, c.text, c.width); got != c.want {
			t.Errorf("shorten(%q, %v) = %q, want %q", c.text, c.width, got, c.want)
		}
	}
}

// A chart without its fonts draws nothing and has no height; a title too long
// for the chart is shortened; a value of 3e38 is written short (the review of
// 26 October 2026, the second).
func TestSimpleBarChartTheSecondReviewOfTheCharts(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	page := NewPage(pdf, testLetterPortrait())
	none := NewSimpleBarChart(nil, nil).Add("a", 1)
	none.DrawOn(page)
	if content := testContent(page); content != "" {
		t.Errorf("a chart without its fonts drew %q", content)
	}
	if h := none.GetHeight(); h != 0 {
		t.Errorf("a chart without its fonts is %v high", h)
	}
	title := "A title far too long for a chart two hundred points wide"
	NewSimpleBarChart(font, font).SetWidth(200).SetTitle(title).Add("a", 3e38).DrawOn(page)
	content := testContent(page)
	if strings.Contains(content, testHex(title)) {
		t.Errorf("the title is not shortened: %q", content)
	}
	if !strings.Contains(content, testHex("3e38")) {
		t.Errorf("3e38 is not written short: %q", content)
	}
	if got := format(1.2345e20, 0, 2); got != "1.23e20" {
		t.Errorf("1.2345e20 is %q", got)
	}
	if got := groupDigits(format(-4.5e16, 0, 2)); got != "-4.5e16" {
		t.Errorf("-4.5e16 is %q", got)
	}
}

// Values are grouped in thousands, as in the other charts (the third review
// of 26 October 2026); and a chart with no room for its bars is an error, the
// document not completed, where it was drawn with no bars (the owner, 4
// November 2026).
func TestSimpleBarChartTheThirdReviewOfTheCharts(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	page := NewPage(pdf, testLetterPortrait())
	NewSimpleBarChart(font, font).SetWidth(300).Add("a", 23507).DrawOn(page)
	if content := testContent(page); !strings.Contains(content, testHex("23,507")) {
		t.Errorf("not grouped: %q", content)
	}
	page = NewPage(pdf, testLetterPortrait())
	narrow := NewSimpleBarChart(font, font).SetWidth(90).Add("A long name", 1234567)
	narrow.SetLocation(0, 0)
	narrow.DrawOn(page)
	if pdf.err == nil || !strings.Contains(pdf.err.Error(), "has no room for its plot") {
		t.Errorf("a chart of 90 with no room for its bars: %v", pdf.err)
	}
	if content := testContent(page); strings.Contains(content, testHex("1,234,567")) {
		t.Errorf("drawn: %q", content)
	}
}

// A title that ends a sentence is not followed by a colon, where it was
// "Sales.: a 5" (the review of 28 October 2026).
func TestSimpleBarChartTheDescriptionAfterATitleThatEndsASentence(t *testing.T) {
	font := testHelvetica(testNewPDF())
	chart := NewSimpleBarChart(font, font).SetTitle("Sales.").Add("a", 5).Add("b", 6)
	if got, want := chart.getAltDescription(), "Sales. a 5, b 6."; got != want {
		t.Errorf("got %q, want %q", got, want)
	}
}

// The polish of 29 October 2026: the bar the chart highlights itself, a
// reference line and rounded bars, each off unless set.

func TestSimpleBarChartTheChartHighlightsTheLowestOrTheHighestValue(t *testing.T) {
	chart := testSimpleBarChart(testNewPDF()) // 7.3, 72.6, 18.4, 44.1
	check := func(what string, want, got int) {
		t.Helper()
		if got != want {
			t.Errorf("%s: %d, want %d", what, got, want)
		}
	}
	check("none", -1, chart.highlighted())
	check("lowest", 0, chart.SetHighlightLowest().highlighted())
	check("highest", 1, chart.SetHighlightHighest().highlighted())
	// A bar added later counts, as the chart finds the bar when it is drawn
	chart.Add("Faster", 100)
	check("added later", 4, chart.highlighted())
	// The index set takes the place of the value found, and the other way
	check("index", 2, chart.SetHighlight(2).highlighted())
	check("lowest again", 0, chart.SetHighlightLowest().highlighted())
}

func TestSimpleBarChartTheFirstOfEqualValuesIsHighlightedAndNoValueIsSkipped(t *testing.T) {
	font := testHelvetica(testNewPDF())
	nan := float32(math.NaN())
	chart := NewSimpleBarChart(font, font).Add("none", nan).Add("a", 3).Add("b", 1).Add("c", 1).Add("d", 3)
	if got := chart.SetHighlightLowest().highlighted(); got != 2 {
		t.Errorf("lowest: %d", got)
	}
	if got := chart.SetHighlightHighest().highlighted(); got != 1 {
		t.Errorf("highest: %d", got)
	}
	if got := NewSimpleBarChart(font, font).Add("none", nan).SetHighlightLowest().highlighted(); got != -1 {
		t.Errorf("no value: %d", got)
	}
}

func TestSimpleBarChartAReferenceLineIsDashedAndLabeledUnderTheBars(t *testing.T) {
	pdf := testNewPDF()
	page := NewPage(pdf, testLetterPortrait())
	plain := testSimpleBarChart(pdf).SetFractionDigits(1)
	chart := testSimpleBarChart(pdf).SetFractionDigits(1).SetReferenceLine(50, "Target")
	size := testHelvetica(pdf).GetSize()
	testNear(t, "the height", plain.GetHeight()+float32(1.4*float32(0.8*size)), chart.GetHeight(), testDelta)
	want := "Statement, 12 pages. Warm ms: PDFjet 7.3, iText 72.6, OpenPDF 18.4, PDFBox 44.1; Target 50.0."
	if got := chart.getAltDescription(); got != want {
		t.Errorf("got %q, want %q", got, want)
	}
	want = "Statement, 12 pages. Warm ms: PDFjet 7.3, iText 72.6, OpenPDF 18.4, PDFBox 44.1; reference line at 50.0."
	if got := testSimpleBarChart(pdf).SetFractionDigits(1).SetReferenceLine(50, "").getAltDescription(); got != want {
		t.Errorf("got %q, want %q", got, want)
	}
	chart.DrawOn(page)
	content := testContent(page)
	dashed := strings.Index(content, "[2 2] 0 d")
	if dashed <= 0 {
		t.Fatalf("no dashed line: %s", content)
	}
	if !strings.Contains(content[dashed:], "[] 0 d") {
		t.Error("the dash pattern not set back")
	}
}

func TestSimpleBarChartAReferenceLinePastTheLargestValueShortensTheBars(t *testing.T) {
	pdf := testNewPDF()
	page1 := NewPage(pdf, testLetterPortrait())
	testSimpleBarChart(pdf).DrawOn(page1)
	plain := testRectWidths(t, testContent(page1))
	page2 := NewPage(pdf, testLetterPortrait())
	testSimpleBarChart(pdf).SetReferenceLine(float32(2*72.6), "").DrawOn(page2)
	shorter := testRectWidths(t, testContent(page2))
	testNear(t, "iText's bar", plain[2]/2, shorter[2], 0.05)
}

func TestSimpleBarChartAReferenceLineThatIsNoValueDrawsNothing(t *testing.T) {
	pdf := testNewPDF()
	page := NewPage(pdf, testLetterPortrait())
	chart := testSimpleBarChart(pdf).SetReferenceLine(float32(math.NaN()), "Target")
	testNear(t, "the height", testSimpleBarChart(pdf).GetHeight(), chart.GetHeight(), testDelta)
	chart.DrawOn(page)
	if strings.Contains(testContent(page), "[2 2] 0 d") {
		t.Error("a line drawn for NaN")
	}
}

func TestSimpleBarChartRoundedBarsAreCurvesNotRectangles(t *testing.T) {
	pdf := testNewPDF()
	page := NewPage(pdf, testLetterPortrait())
	testSimpleBarChart(pdf).SetRoundedBars(true).DrawOn(page)
	content := testContent(page)
	if n := len(testRectWidths(t, content)); n != 1 {
		t.Errorf("%d rectangles, not the panel alone", n)
	}
	if !strings.Contains(content, " c\n") {
		t.Error("the bars' corners are not curves")
	}
}

// A negative reference value draws no line, so it takes no room and is not described.
func TestSimpleBarChartANegativeReferenceIsNoLine(t *testing.T) {
	pdf := testNewPDF()
	plain := testSimpleBarChart(pdf)
	chart := testSimpleBarChart(pdf).SetReferenceLine(-5, "Target")
	if chart.GetHeight() != plain.GetHeight() {
		t.Errorf("the height is %v, not %v", chart.GetHeight(), plain.GetHeight())
	}
	if chart.getAltDescription() != plain.getAltDescription() {
		t.Errorf("the description is %q", chart.getAltDescription())
	}
}

// A reference line at 0 draws no line when no bar is above 0.
func TestSimpleBarChartAReferenceAtZeroWithNoBarsIsNoLine(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	plain := NewSimpleBarChart(font, font).Add("a", 0)
	chart := NewSimpleBarChart(font, font).Add("a", 0).SetReferenceLine(0, "Target")
	if chart.GetHeight() != plain.GetHeight() {
		t.Errorf("the height is %v, not %v", chart.GetHeight(), plain.GetHeight())
	}
}
