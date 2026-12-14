// table_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"fmt"
	"math"
	"os"
	"path/filepath"
	"reflect"
	"regexp"
	"slices"
	"sort"
	"strconv"
	"strings"
	"testing"

	"github.com/edragoev1/pdfjet/v9/src/alignment"
	"github.com/edragoev1/pdfjet/v9/src/border"
	"github.com/edragoev1/pdfjet/v9/src/color"
	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/corefont"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

func testRows(font *Font, count, columns int) [][]*Cell {
	data := make([][]*Cell, 0)
	for r := 0; r < count; r++ {
		row := make([]*Cell, 0)
		for c := 0; c < columns; c++ {
			text := fmt.Sprintf("r%dc%d", r, c)
			if columns == 1 {
				text = fmt.Sprintf("row%d", r)
			}
			row = append(row, NewCell(font, text))
		}
		data = append(data, row)
	}
	return data
}

// A cell drawn whole, as a TextBlock is, that is taller than a page ran off
// the page with no error, and what did not fit was lost (issue #4, 15 October
// 2026): it fails, and the same text in a text cell goes on over the pages.
func TestTableACellTallerThanAPageThatCannotBeSplitFails(t *testing.T) {
	var words strings.Builder
	for i := 0; i < 200; i++ {
		fmt.Fprintf(&words, "word%d ", i)
	}
	draw := func(textBlock bool) (*testDoc, []*Page) {
		doc := testNewDoc()
		font := testPlexSans(doc.pdf)
		cell := NewCell(font, words.String())
		if textBlock {
			cell = NewCell(font, "").SetTextBlock(NewTextBlock(font, words.String()))
		}
		cell.SetWidth(70)
		table := NewTable()
		table.SetTableData([][]*Cell{{NewCell(font, "header")}, {cell}}, 1)
		table.SetLocation(50, 50)
		table.SetBottomMargin(20)
		var pages []*Page
		table.DrawOnPages(doc.pdf, &pages, letter.Portrait())
		doc.pdf.AddPages(pages)
		return doc, pages
	}

	doc, pages := draw(true)
	if len(pages) != 1 {
		t.Errorf("%d pages, want the one the row would have been drawn on", len(pages))
	}
	err := doc.pdf.Complete()
	if err == nil || !strings.Contains(err.Error(), "cannot be split across pages") {
		t.Fatalf("got %v", err)
	}
	if !strings.Contains(err.Error(), "The row at index 1 of the table") {
		t.Errorf("got %v", err)
	}

	doc, pages = draw(false)
	if len(pages) != 6 {
		t.Errorf("the text cell takes %d pages, want 6", len(pages))
	}
	if err := doc.pdf.Complete(); err != nil {
		t.Fatal(err)
	}
}

func TestTableSetTextAlignmentIsBigTablesNameForSetTextAlignmentInColumn(t *testing.T) {
	pdf := testNewPDF()
	table := NewTable().SetTableData(testRows(testHelvetica(pdf), 4, 3), 1)
	table.SetTextAlignment(1, alignment.Right)
	for r := 0; r < 4; r++ {
		if a := table.GetRow(r)[0].GetTextAlignment(); a != alignment.Left {
			t.Errorf("row %d column 0: %v", r, a)
		}
		if a := table.GetRow(r)[1].GetTextAlignment(); a != alignment.Right {
			t.Errorf("row %d column 1: %v", r, a)
		}
	}
}

func TestTableMeasuringAndDrawingReturnTheSameCorner(t *testing.T) {
	pdf := testNewPDF()
	table := NewTable().SetTableData(testRows(testHelvetica(pdf), 5, 3), 1)
	table.SetLocation(20, 20)
	testAssertXY(t, 245, 109.36, table.DrawOn(nil))
	testAssertXY(t, 245, 109.36, table.DrawOn(NewPage(pdf, letter.Portrait())))
}

func TestTableMeasuringFirstStillDrawsEveryRowOnThePage(t *testing.T) {
	pdf := testNewPDF()
	table := NewTable().SetTableData(testRows(testHelvetica(pdf), 60, 1), 1)
	table.SetLocation(20, 20)
	table.DrawOn(nil)
	page := NewPage(pdf, letter.Portrait())
	table.DrawOn(page)
	content := testContent(page)
	if !strings.Contains(content, testHex("row0")) || !strings.Contains(content, testHex("row1")) {
		t.Error("the first rows were not drawn")
	}
	if got := table.GetRowsRendered(); got != 42 {
		t.Errorf("rows rendered %d", got)
	}
}

func TestTableHeaderRowsRepeatOnEveryPage(t *testing.T) {
	pdf := testNewPDF()
	table := NewTable().SetTableData(testRows(testHelvetica(pdf), 60, 1), 1)
	table.SetLocation(20, 20)
	pages := make([]*Page, 0)
	testAssertXY(t, 95, 341.696, table.DrawOnPages(pdf, &pages, letter.Portrait()))
	if len(pages) != 2 {
		t.Fatalf("pages %d", len(pages))
	}
	first := testContent(pages[0])
	second := testContent(pages[1])
	if !strings.Contains(first, testHex("row0")) || !strings.Contains(second, testHex("row0")) {
		t.Error("the header row is not on every page")
	}
	if !strings.Contains(first, testHex("row1")) || strings.Contains(second, testHex("row1")) {
		t.Error("row1 is not on the first page only")
	}
	if strings.Contains(first, testHex("row59")) || !strings.Contains(second, testHex("row59")) {
		t.Error("row59 is not on the second page only")
	}
}

func TestTableTheFileConstructorReadsQuotedFields(t *testing.T) {
	data := "\"Name\",\"Note\",\"Amount\"\n" +
		"\"Smith, John\",\"said \"\"hi\"\"\",\"1,200\"\n" +
		"Plain,,7\n"
	path := testWriteFile(t, "quoted.csv", []byte(data))
	font := testHelvetica(testNewPDF())
	table := NewTableFromFile(font, font, path)
	if len(table.GetRow(0)) != 3 {
		t.Errorf("row 0 has %d cells", len(table.GetRow(0)))
	}
	for _, want := range []struct {
		row, col int
		text     string
	}{{0, 0, "Name"}, {1, 0, "Smith, John"}, {1, 1, `said "hi"`}, {1, 2, "1,200"},
		{2, 0, "Plain"}, {2, 1, ""}, {2, 2, "7"}} {
		if got := table.GetCellAt(want.row, want.col).GetText(); got != want.text {
			t.Errorf("cell (%d, %d): want %q, got %q", want.row, want.col, want.text, got)
		}
	}
}

func TestTableTheFileConstructorReadsLineBreaksInQuotedFieldsAsSpaces(t *testing.T) {
	data := "Name,Address\r\n" +
		"\"Smith, John\",\"12 Main St\r\nApt 4\"\r\n" +
		"Plain,\"one\n\ntwo\"\n"
	path := testWriteFile(t, "breaks.csv", []byte(data))
	font := testHelvetica(testNewPDF())
	table := NewTableFromFile(font, font, path)
	for _, want := range []struct {
		row, col int
		text     string
	}{{1, 1, "12 Main St Apt 4"}, {2, 0, "Plain"}, {2, 1, "one  two"}} {
		if got := table.GetCellAt(want.row, want.col).GetText(); got != want.text {
			t.Errorf("cell (%d, %d): want %q, got %q", want.row, want.col, want.text, got)
		}
	}
	if n := len(table.GetColumn(0)); n != 3 {
		t.Errorf("rows %d", n)
	}
}

// A row taller than the page is refused, rather than asked a new page for
// forever, and no longer drawn off the page (issue #4).
// Header and footer rows that run off the page were lost with no error: a
// page total was drawn at 781.9 to 799.7 of 792 (the review of 30 October
// 2026, E3). They fail as a row of the body does, and rows that only reach
// into the bottom margin are drawn, as those of the body are.
func TestTableHeaderAndFooterRowsThatRunOffThePageFail(t *testing.T) {
	draw := func(y, bodySize float32) error {
		doc := testNewDoc()
		font := testHelvetica(doc.pdf)
		data := [][]*Cell{{NewCell(font, "header")}, {NewCell(font, "x").SetFontSize(bodySize)},
			{NewCell(font, "footer")}}
		table := NewTable().SetTableData(data, 1).SetNumberOfFooterRows(1)
		table.SetLocation(50, y)
		table.SetBottomMargin(20)
		var pages []*Page
		table.DrawOnPages(doc.pdf, &pages, letter.Portrait())
		doc.pdf.AddPages(pages)
		return doc.pdf.Complete()
	}
	for _, c := range []struct {
		y, size float32
		want    string
	}{
		{780, 12, "The header rows of the table"},
		{50, 610, "The footer rows of the table"},
	} {
		if err := draw(c.y, c.size); err == nil || !strings.Contains(err.Error(), c.want) {
			t.Errorf("got %v, want %q", err, c.want)
		}
	}
	if err := draw(30, 610); err != nil {
		t.Errorf("rows that reach into the bottom margin: %v", err)
	}
}

func TestTableARowTallerThanThePageIsRefusedRatherThanAskedForForever(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	var text strings.Builder
	for i := 0; i < 200; i++ {
		fmt.Fprintf(&text, "word%d ", i)
	}
	header := []*Cell{NewCell(font, "header")}
	tall := NewEmptyCell(font)
	tall.SetTextBlock(NewTextBlock(font, text.String())).SetWidth(70)
	table := NewTable().SetTableData([][]*Cell{header, {tall}}, 1)
	table.SetLocation(50, 50)
	table.SetBottomMargin(20)
	if tall.GetHeight(66) <= 792 { // taller than a Letter page
		t.Fatalf("height %f", tall.GetHeight(66))
	}
	pages := make([]*Page, 0)
	table.DrawOnPages(pdf, &pages, letter.Portrait()) // asked for pages forever before
	if len(pages) != 1 {
		t.Fatalf("pages %d", len(pages))
	}
	if table.GetRowsRendered() != -1 {
		t.Errorf("rows rendered %d", table.GetRowsRendered())
	}
	if err := pdf.Complete(); err == nil || !strings.Contains(err.Error(), "cannot be split across pages") {
		t.Errorf("got %v", err)
	}
}

func TestTableTheFileConstructorDropsAByteOrderMarkAndPadsShortRows(t *testing.T) {
	path := filepath.Join(t.TempDir(), "table.txt")
	if err := os.WriteFile(path, []byte("\uFEFFa|b|c\n1||\n2\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	font := testHelvetica(testNewPDF())
	table := NewTableFromFile(font, font, path)
	checks := []struct {
		row, col int
		text     string
	}{{0, 0, "a"}, {0, 2, "c"}, {1, 0, "1"}, {1, 2, ""}, {2, 2, ""}}
	for _, c := range checks {
		if got := table.GetCellAt(c.row, c.col).GetText(); got != c.text {
			t.Errorf("cell %d,%d: %q", c.row, c.col, got)
		}
	}
	if len(table.GetRow(1)) != 3 || len(table.GetRow(2)) != 3 || len(table.GetColumn(0)) != 3 {
		t.Error("the rows are not padded")
	}
}

func TestTableGetCellAtGetRowAndGetColumnAgree(t *testing.T) {
	table := NewTable().SetTableData(testRows(testHelvetica(testNewPDF()), 4, 3), 1)
	if table.GetCellAt(2, 1) != table.GetRow(2)[1] || table.GetCellAt(2, 1) != table.GetColumn(1)[2] {
		t.Error("different cells")
	}
	if got := table.GetCellAt(2, 1).GetText(); got != "r2c1" {
		t.Errorf("text %q", got)
	}
}

func TestTableRightAlignNumbersRightAlignsOnlyNumbers(t *testing.T) {
	font := testHelvetica(testNewPDF())
	data := make([][]*Cell, 0)
	for _, text := range []string{"header", "-1.5e3", "12a", "+7", "3."} {
		data = append(data, []*Cell{NewCell(font, text)})
	}
	table := NewTable().SetTableData(data, 1).RightAlignNumbers()
	want := []alignment.Alignment{alignment.Right, alignment.Left, alignment.Right, alignment.Right}
	for i, w := range want {
		if got := table.GetCellAt(i+1, 0).GetTextAlignment(); got != w {
			t.Errorf("row %d: %v", i+1, got)
		}
	}
	if table.GetCellAt(0, 0).GetTextAlignment() == alignment.Right {
		t.Error("the header is right aligned")
	}
}

func TestTableAnEmptyTableHasNoWidth(t *testing.T) {
	testNear(t, "width", 0, NewTable().GetWidth(), 0)
}

func TestTableAnEmptyTableDrawsNothing(t *testing.T) {
	pdf := testNewPDF()
	page := NewPage(pdf, letter.Portrait())
	testAssertXY(t, 20, 30, NewTable().SetLocation(20, 30).DrawOn(page))
	testAssertXY(t, 20, 30, NewTable().SetLocation(20, 30).DrawOn(nil))
	table := NewTable()
	table.SetLocation(20, 30)
	pages := make([]*Page, 0)
	testAssertXY(t, 20, 30, table.DrawOnPages(pdf, &pages, letter.Portrait()))
	if len(pages) != 0 {
		t.Errorf("pages %d", len(pages))
	}
	empty := NewTable().SetTableData(make([][]*Cell, 0), 1)
	empty.AutoAdjustColumnWidths().RightAlignNumbers()
	testAssertXY(t, 0, 0, empty.DrawOn(page))
	if got := testContent(page); got != "" {
		t.Errorf("content %q", got)
	}
}

func TestTableMoreHeaderRowsThanRowsDrawsTheRows(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	expected := NewTable().SetTableData(testRows(font, 2, 1), 1).SetLocation(20, 20).DrawOn(nil)
	xy := NewTable().SetTableData(testRows(font, 2, 1), 5).SetLocation(20, 20).DrawOn(NewPage(pdf, letter.Portrait()))
	testAssertXY(t, expected[0], expected[1], xy)
}

func TestTableInAPDFUADocumentIsTaggedAsATable(t *testing.T) {
	testAllowCoreFonts(t)
	doc := testNewDoc()
	doc.pdf.SetCompliance(compliance.PDF_UA_1).SetTitle("Test")
	doc.pdf.SetTitle("Title")
	font := testHelvetica(doc.pdf)
	underlined := NewCell(font, "b")
	underlined.SetUnderline(true)
	data := [][]*Cell{
		{NewCell(font, "Name"), NewCell(font, "Notes")},
		{NewCell(font, "a"), NewCell(font, "a note long enough to wrap to four lines")},
		{NewCell(font, "spanned").SetColSpan(2), NewCell(font, "")},
		{underlined, NewCell(font, "c")},
	}
	table := NewTable().SetTableData(data, 1)
	table.SetLocation(20, 20)
	table.DrawOn(NewPage(doc.pdf, letter.Portrait()))
	raw := string(doc.complete())
	counts := map[string]int{
		"/S /Table\n": 1,
		// The lines of the wrapped note are one row and one cell.
		"/S /TR\n":                        4,
		"/S /TH\n":                        2,
		"/S /TD\n":                        5,
		"/A <</O /Table /Scope /Column>>": 2,
		"/A <</O /Table /ColSpan 2>>":     1,
		// The text of a cell, and not the underline, is the marked content
		// of the cell itself, as in a BigTable: no P in a cell (7 December
		// 2026).
		"/S /P\n": 0,
	}
	for text, want := range counts {
		if got := strings.Count(raw, text); got != want {
			t.Errorf("%q is in the PDF %d times, not %d", text, got, want)
		}
	}
	// The note is one cell of four lines, as a screen reader reads it, not
	// four paragraphs (the review of PDFjet Forms, 5 October 2026)
	fourLines := regexp.MustCompile(`/S /TD\n[^\n]*\n/K \[\d+ \d+ \d+ \d+\]`)
	if n := len(fourLines.FindAllString(raw, -1)); n != 1 {
		t.Errorf("%d cells with the four lines of the note", n)
	}
}

func TestTableTheLinkedMarkerOfAWrappedCellIsAFigure(t *testing.T) {
	testAllowCoreFonts(t)
	// The lines of a wrapped cell are one paragraph, and a figure drawn in
	// it, as its linked marker, was made part of the paragraph, losing its
	// element and its description (the review of 9 October 2026).
	for _, text := range []string{"short", "a note long enough to wrap to four lines"} {
		doc := testNewDoc()
		doc.pdf.SetCompliance(compliance.PDF_UA_1).SetTitle("Test")
		font := testHelvetica(doc.pdf)
		marked := NewCell(font, text)
		marked.SetMarker(NewPoint(0, 0).SetURIAction("https://pdfjet.com").SetAltDescription("PDFjet"), alignment.Left)
		data := [][]*Cell{
			{NewCell(font, "Name"), NewCell(font, "Notes")},
			{NewCell(font, "a"), marked},
			{NewCell(font, "b"), NewCell(font, "a note long enough to wrap to four lines")},
		}
		table := NewTable().SetTableData(data, 1)
		table.SetLocation(20, 20)
		table.DrawOn(NewPage(doc.pdf, letter.Portrait()))
		raw := string(doc.complete())
		for item, want := range map[string]int{"/S /Figure\n": 1, "/S /Link\n": 1} {
			if got := strings.Count(raw, item); got != want {
				t.Errorf("%q: %q is in the PDF %d times, not %d", text, item, got, want)
			}
		}
	}
}

func TestTableHeaderRowsOnTheNextPagesAreArtifacts(t *testing.T) {
	testAllowCoreFonts(t)
	doc := testNewDoc()
	doc.pdf.SetCompliance(compliance.PDF_UA_1).SetTitle("Test")
	doc.pdf.SetTitle("Title")
	table := NewTable().SetTableData(testRows(testHelvetica(doc.pdf), 60, 2), 1)
	table.SetLocation(20, 20)
	pages := make([]*Page, 0)
	table.DrawOnPages(doc.pdf, &pages, letter.Portrait())
	if len(pages) != 2 {
		t.Fatalf("%d pages", len(pages))
	}
	content := testContent(pages[1])
	if !strings.HasPrefix(content, "/Artifact BMC\n") {
		t.Errorf("the second page starts with %q", content[:40])
	}
	end := strings.Index(content, "EMC\n")
	if strings.Index(content, testHex("r0c1")) > end || strings.Index(content, "BDC") < end {
		t.Error("the header row on the second page is not an artifact")
	}
	for _, page := range pages {
		doc.pdf.AddPage(page)
	}
	raw := string(doc.complete())
	counts := map[string]int{"/S /Table\n": 1, "/S /TR\n": 60, "/S /TH\n": 2, "/S /TD\n": 118}
	for text, want := range counts {
		if got := strings.Count(raw, text); got != want {
			t.Errorf("%q is in the PDF %d times, not %d", text, got, want)
		}
	}
}

func TestTableIsNotTaggedInADocumentThatIsNotPDFUA(t *testing.T) {
	pdf := testNewPDF()
	table := NewTable().SetTableData(testRows(testHelvetica(pdf), 60, 2), 1)
	table.SetLocation(20, 20)
	pages := make([]*Page, 0)
	table.DrawOnPages(pdf, &pages, letter.Portrait())
	content := testContent(pages[1])
	if strings.Contains(content, "BMC") || strings.Contains(content, "BDC") || strings.Contains(content, "EMC") {
		t.Error("marked content in a document that is not PDF/UA")
	}
}

func TestTableWithAPageLeftOutOfTheDocumentStillHasAStructureTree(t *testing.T) {
	testAllowCoreFonts(t)
	doc := testNewDoc()
	doc.pdf.SetCompliance(compliance.PDF_UA_1).SetTitle("Test")
	doc.pdf.SetTitle("Title")
	table := NewTable().SetTableData(testRows(testHelvetica(doc.pdf), 60, 2), 1)
	table.SetLocation(20, 20)
	pages := make([]*Page, 0)
	table.DrawOnPages(doc.pdf, &pages, letter.Portrait())
	doc.pdf.AddPage(pages[1]) // The page with the Table element is left out.
	raw := string(doc.complete())
	if strings.Contains(raw, "/P 0 0 R") || strings.Contains(raw, "/K [0 0 R") || strings.Contains(raw, " 0 0 R ]") {
		t.Error("a structure element refers to one that is not in the document")
	}
}

// testSpanningRows returns a table of rows by columns of cells with every
// border, the cell at 0,0 spanning the rows.
func testSpanningRows(font *Font, rows, columns, rowspan int) [][]*Cell {
	data := make([][]*Cell, 0, rows)
	for r := 0; r < rows; r++ {
		row := make([]*Cell, 0, columns)
		for c := 0; c < columns; c++ {
			text := fmt.Sprintf("r%dc%d", r, c)
			if r == 0 && c == 0 {
				text = "spans"
			} else if r < rowspan && c == 0 {
				text = ""
			}
			cell := NewCell(font, text)
			cell.SetWidth(60)
			cell.SetBorder(border.Top, true)
			cell.SetBorder(border.Bottom, true)
			cell.SetBorder(border.Left, true)
			cell.SetBorder(border.Right, true)
			row = append(row, cell)
		}
		data = append(data, row)
	}
	data[0][0].SetRowSpan(rowspan)
	return data
}

// testRules returns the y of the horizontal rules the page draws, top to bottom.
func testRules(page *Page) []float64 {
	re := regexp.MustCompile(`([-0-9.]+) ([-0-9.]+) m\n([-0-9.]+) ([-0-9.]+) l`)
	seen := map[float64]bool{}
	ys := make([]float64, 0)
	for _, m := range re.FindAllStringSubmatch(testContent(page), -1) {
		y1, _ := strconv.ParseFloat(m[2], 64)
		y2, _ := strconv.ParseFloat(m[4], 64)
		if math.Abs(y1-y2) < 0.01 && !seen[y1] {
			seen[y1] = true
			ys = append(ys, y1)
		}
	}
	sort.Sort(sort.Reverse(sort.Float64Slice(ys)))
	return ys
}

// testLinesAt returns the lines of the page at the rule at y, each as "x1 x2".
func testLinesAt(page *Page, y float64) []string {
	re := regexp.MustCompile(`([-0-9.]+) ([-0-9.]+) m\n([-0-9.]+) ([-0-9.]+) l`)
	lines := make([]string, 0)
	for _, m := range re.FindAllStringSubmatch(testContent(page), -1) {
		y1, _ := strconv.ParseFloat(m[2], 64)
		y2, _ := strconv.ParseFloat(m[4], 64)
		if y1 == y && y2 == y {
			lines = append(lines, m[1]+" "+m[3])
		}
	}
	return lines
}

// A table that goes on to the next page left the rows of each page but the
// last open at the bottom, as the line under a row is the top border of the
// row under it, which is on the next page: each page is closed with that line
// now, as the end of the table is.
func TestTableEachPageOfATableThatGoesOnIsClosedWithALine(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	table := NewTable().SetTableData(testRows(font, 200, 2), 1)
	table.SetLocation(50, 50)
	table.SetBottomMargin(50)
	pages := make([]*Page, 0)
	table.DrawOnPages(pdf, &pages, letter.Portrait())
	if len(pages) <= 2 {
		t.Fatalf("pages %d", len(pages))
	}
	for i, page := range pages {
		content := testContent(page)
		rowsOnPage := 0
		for r := 0; r < 200; r++ {
			if strings.Contains(content, testHex(fmt.Sprintf("r%dc0", r))) {
				rowsOnPage++
			}
		}
		// A rule over each row, and one under the last.
		ys := testRules(page)
		if len(ys) != rowsOnPage+1 {
			t.Fatalf("page %d: %d rules for %d rows: %v", i+1, len(ys), rowsOnPage, ys)
		}
		// The line under the last row is the line the top of a row draws.
		bottom := ys[len(ys)-1]
		above := ys[len(ys)-2]
		if !reflect.DeepEqual(testLinesAt(page, above), testLinesAt(page, bottom)) {
			t.Errorf("page %d: %v under the last row, %v over it",
				i+1, testLinesAt(page, bottom), testLinesAt(page, above))
		}
	}
	// The cells keep their borders: the line was drawn for the page alone.
	// The header row has a line under it, and the last row of the table.
	for r := 1; r < 199; r++ {
		if table.GetCellAt(r, 0).GetBorder(border.Bottom) {
			t.Errorf("row %d has a bottom border", r)
		}
	}
}

// A table without lines is not closed with one.
func TestTableATableWithoutLinesIsNotClosedWithALine(t *testing.T) {
	pdf := testNewPDF()
	table := NewTable().SetTableData(testRows(testHelvetica(pdf), 200, 2), 1)
	table.SetCellBorders(false)
	table.SetLocation(50, 50)
	table.SetBottomMargin(50)
	pages := make([]*Page, 0)
	table.DrawOnPages(pdf, &pages, letter.Portrait())
	if len(pages) <= 2 {
		t.Fatalf("pages %d", len(pages))
	}
	for i, page := range pages {
		if ys := testRules(page); len(ys) != 0 {
			t.Errorf("page %d: rules %v", i+1, ys)
		}
	}
}

// A table that fits on its page has the lines it had: a rule over each row,
// and the one under the last, the bottoms of its two cells joined into one
// line across the table.
func TestTableATableOnOnePageHasTheLinesItHad(t *testing.T) {
	pdf := testNewPDF()
	page := NewPage(pdf, letter.Portrait())
	table := NewTable().SetTableData(testRows(testHelvetica(pdf), 10, 2), 1)
	table.SetLocation(50, 50)
	table.DrawOn(page)
	ys := testRules(page)
	if len(ys) != 11 {
		t.Fatalf("%d rules: %v", len(ys), ys)
	}
	lines := testLinesAt(page, ys[10])
	if len(lines) != 1 {
		t.Fatalf("under the last row: %v", lines)
	}
	ends := strings.Fields(lines[0])
	x1, _ := strconv.ParseFloat(ends[0], 64)
	x2, _ := strconv.ParseFloat(ends[1], 64)
	if x1 > 50 || math.Abs(x2-float64(50+table.GetWidth())) > 0.01 {
		t.Errorf("under the last row: %v", lines)
	}
}

// With SetJoinedBorders(false) each cell strokes its own borders, as before
// the table joined them: two lines under a row of two cells.
func TestTableSeparateBordersAreEachCellsOwn(t *testing.T) {
	pdf := testNewPDF()
	page := NewPage(pdf, letter.Portrait())
	table := NewTable().SetTableData(testRows(testHelvetica(pdf), 10, 2), 1)
	table.SetJoinedBorders(false).SetLocation(50, 50)
	table.DrawOn(page)
	ys := testRules(page)
	if len(ys) != 11 {
		t.Fatalf("%d rules: %v", len(ys), ys)
	}
	if lines := testLinesAt(page, ys[10]); len(lines) != 2 {
		t.Errorf("under the last row: %v", lines)
	}
}

func TestTableACellThatSpansRowsIsDrawnOnceOverAllOfThem(t *testing.T) {
	doc := testNewDoc()
	font := testHelvetica(doc.pdf)
	page := NewPage(doc.pdf, letter.Portrait())
	// At a border width of 0, so that a border is the edge of its cell
	// exactly; a wider one runs half its width past each end, to close the
	// corners
	NewTable().SetTableData(testSpanningRows(font, 3, 2, 2), 0).SetCellBorderWidth(0).SetLocation(50, 50).DrawOn(page)
	content := testContent(page)
	// The spanning cell is drawn once, and the cell it covers not at all.
	if strings.Count(content, testHex("spans")) != 1 {
		t.Error("the spanning cell is not drawn once")
	}
	if strings.Contains(content, testHex("r1c0")) {
		t.Error("a cell the span covers was drawn")
	}
	if !strings.Contains(content, testHex("r1c1")) {
		t.Error("the cell beside the span was not drawn")
	}
	// It runs from the top of its row to the bottom of the row under it: of
	// the four rules the table draws, the one between its two rows does not
	// cross it, and the one under them does.
	ys := testRules(page)
	if len(ys) != 4 {
		t.Fatalf("%d rules: %v", len(ys), ys)
	}
	across := testRulesAcrossTheFirstColumn(page)
	if slices.Contains(across, ys[1]) {
		t.Errorf("a rule through the spanning cell: %v", across)
	}
	if !slices.Contains(across, ys[0]) || !slices.Contains(across, ys[2]) || !slices.Contains(across, ys[3]) {
		t.Errorf("the rules across the first column: %v, of %v", across, ys)
	}
}

func TestTableAPageBreakKeepsTheRowsOfASpanTogether(t *testing.T) {
	// The rows a cell spans go to the next page with it, so that a span is
	// never cut in two.
	for _, rowspan := range []int{1, 2, 3, 4} {
		doc := testNewDoc()
		font := testHelvetica(doc.pdf)
		data := testSpanningRows(font, 60, 2, rowspan)
		data[0][0].SetRowSpan(1)
		data[48][0].SetRowSpan(rowspan).SetText("spans")
		for r := 49; r < 48+rowspan; r++ {
			data[r][0].SetText("")
		}
		table := NewTable().SetTableData(data, 0)
		table.SetLocation(50, 50)
		table.SetBottomMargin(20)
		pages := make([]*Page, 0)
		table.DrawOnPages(doc.pdf, &pages, letter.Portrait())
		contents := make([]string, 0, len(pages))
		for _, page := range pages {
			contents = append(contents, testContent(page))
		}
		spanPage := -1
		for i, content := range contents {
			if strings.Contains(content, testHex("spans")) {
				spanPage = i
			}
		}
		if spanPage < 0 {
			t.Fatalf("row span %d: the spanning cell was not drawn", rowspan)
		}
		for r := 48; r < 48+rowspan; r++ {
			if !strings.Contains(contents[spanPage], testHex(fmt.Sprintf("r%dc1", r))) {
				t.Errorf("row span %d: row %d is not on the page of the span", rowspan, r)
			}
		}
	}
}

func TestTableACellThatSpansRowsSaysSoInAPDFUADocument(t *testing.T) {
	testAllowCoreFonts(t)
	doc := testNewDoc()
	doc.pdf.SetCompliance(compliance.PDF_UA_1).SetTitle("Test")
	doc.pdf.SetTitle("Title")
	font := testHelvetica(doc.pdf)
	data := testSpanningRows(font, 3, 2, 2)
	data[0][0].SetColSpan(2)
	data[0][1].SetText("")
	data[1][1].SetText("") // The second row is covered whole.
	NewTable().SetTableData(data, 1).SetLocation(50, 50).
		DrawOn(NewPage(doc.pdf, letter.Portrait()))
	raw := string(doc.complete())
	// The span covers the second row whole, which is then no row of the
	// table, so it spans one row of the table: it has no RowSpan.
	if strings.Count(raw, "<</O /Table /Scope /Column /ColSpan 2>>") != 1 {
		t.Error("the spanning cell does not say how many rows it spans")
	}
	// A row that a span covers whole holds no cell of its own.
	testWant(t, "2 rows, 1 header cell, 2 cells", fmt.Sprintf("%d rows, %d header cell, %d cells",
		strings.Count(raw, "/S /TR\n"), strings.Count(raw, "/S /TH\n"), strings.Count(raw, "/S /TD\n")))
}

const testLongText = "one two three four five six seven eight nine ten eleven twelve"

// testWrapping returns a one row table of a cell that wraps and a cell that
// does not, each with every border.
func testWrapping(font *Font) [][]*Cell {
	row := make([]*Cell, 0)
	for _, text := range []string{testLongText, "one"} {
		cell := NewCell(font, text)
		cell.SetWidth(60.0)
		cell.SetBorders(true)
		row = append(row, cell)
	}
	return [][]*Cell{row}
}

func TestTableACellWhoseTextWrapsDrawsOneBorderUnderIt(t *testing.T) {
	// The rows a table wraps the text of a cell into are one cell, so the
	// border under it is drawn once, under the last of its lines. Each of
	// those rows kept the borders of the cell, so a cell of seven lines drew
	// seven rules across itself.
	doc := testNewDoc()
	font := testHelvetica(doc.pdf)
	page := NewPage(doc.pdf, letter.Portrait())
	table := NewTable()
	table.SetTableData(testWrapping(font), 0)
	table.SetLocation(50, 50)
	xy := table.DrawOn(page)
	if table.GetRow(0)[0].GetText() == testLongText {
		t.Fatal("the text did not wrap")
	}
	// The table draws two rules: the one over the row and the one under it.
	ys := testRules(page)
	if len(ys) != 2 {
		t.Fatalf("the table drew %d rules, not 2: %v", len(ys), ys)
	}
	if math.Abs(ys[0]-float64(page.height-50.0)) > 0.01 {
		t.Errorf("the rule over the row is at %v, not %v", ys[0], page.height-50.0)
	}
	if math.Abs(ys[1]-float64(page.height-xy[1])) > 0.01 {
		t.Errorf("the rule under the row is at %v, not %v", ys[1], page.height-xy[1])
	}
}

func TestTableTheRowsACellWrapsIntoAreOneCellOfEveryBorderButTheirOwn(t *testing.T) {
	// The left and the right borders are drawn down every row of the wrap,
	// which is what makes the rows one cell; only the top and the bottom of
	// the cell are drawn once.
	doc := testNewDoc()
	font := testHelvetica(doc.pdf)
	page := NewPage(doc.pdf, letter.Portrait())
	table := NewTable()
	table.SetTableData(testWrapping(font), 0)
	table.SetCellBorderWidth(0) // The borders the cells' edges exactly, as above
	table.SetLocation(50, 50)
	xy := table.DrawOn(page)
	// A vertical rule of each row of the wrap, down each of the three edges
	// the two cells have between and beside them.
	re := regexp.MustCompile(`([-0-9.]+) ([-0-9.]+) m\n([-0-9.]+) ([-0-9.]+) l`)
	down := map[string]float64{}
	for _, m := range re.FindAllStringSubmatch(testContent(page), -1) {
		if m[1] == m[3] {
			y1, _ := strconv.ParseFloat(m[2], 64)
			y2, _ := strconv.ParseFloat(m[4], 64)
			down[m[1]] += math.Abs(y1 - y2)
		}
	}
	edges := make([]string, 0, len(down))
	for x := range down {
		edges = append(edges, x)
	}
	sort.Strings(edges)
	if want := []string{"110", "170", "50"}; !reflect.DeepEqual(edges, want) {
		t.Fatalf("the table drew rules down %v, not %v", edges, want)
	}
	height := float64(xy[1] - 50.0)
	// The edge between the two cells is the right border of the one and the
	// left border of the other, so it is drawn twice.
	for x, want := range map[string]float64{"50": height, "110": 2 * height, "170": height} {
		if math.Abs(down[x]-want) > 0.01 {
			t.Errorf("the rules down x=%s run %v, not %v", x, down[x], want)
		}
	}
}

// testRulesAcrossTheFirstColumn returns the y of every rule the page draws
// across the first column, from x = 50 to x = 110 or past it, top to bottom
// and with none left out: a line drawn twice is there twice.
func testRulesAcrossTheFirstColumn(page *Page) []float64 {
	re := regexp.MustCompile(`([-0-9.]+) ([-0-9.]+) m\n([-0-9.]+) ([-0-9.]+) l`)
	ys := make([]float64, 0)
	for _, m := range re.FindAllStringSubmatch(testContent(page), -1) {
		x1, _ := strconv.ParseFloat(m[1], 64)
		x2, _ := strconv.ParseFloat(m[3], 64)
		if m[2] == m[4] && x1 <= 50 && x2 >= 110 {
			y, _ := strconv.ParseFloat(m[2], 64)
			ys = append(ys, y)
		}
	}
	sort.Sort(sort.Reverse(sort.Float64Slice(ys)))
	return ys
}

// testStrokes returns the lines the page strokes, each as x1, y1, x2, y2 and
// the pen it is stroked with, red, green, blue and width.
func testStrokes(page *Page) [][8]float64 {
	strokes := make([][8]float64, 0)
	pen := [4]float64{0, 0, 0, 1}
	var from []float64
	for _, line := range strings.Split(testContent(page), "\n") {
		f := strings.Fields(line)
		num := func(i int) float64 { v, _ := strconv.ParseFloat(f[i], 64); return v }
		switch {
		case len(f) == 4 && f[3] == "RG":
			pen = [4]float64{num(0), num(1), num(2), pen[3]}
		case len(f) == 2 && f[1] == "w":
			pen[3] = num(0)
		case len(f) == 3 && f[2] == "m":
			from = []float64{num(0), num(1)}
		case len(f) == 3 && f[2] == "l" && from != nil:
			strokes = append(strokes, [8]float64{from[0], from[1], num(0), num(1), pen[0], pen[1], pen[2], pen[3]})
			from = nil
		}
	}
	return strokes
}

// The borders of the cells next to each other are joined: a rule across the
// table is one line from its left edge to its right, not a line for each
// cell, and a line down the table one line from its top to its bottom.
func TestTableTheBordersOfTheCellsAreJoinedIntoLines(t *testing.T) {
	pdf := testNewPDF()
	page := NewPage(pdf, letter.Portrait())
	table := NewTable().SetTableData(testRows(testHelvetica(pdf), 10, 4), 1)
	table.SetLocation(50, 50)
	xy := table.DrawOn(page)
	left := 50.0
	right := float64(50 + table.GetWidth())
	top := float64(page.height - 50)
	bottom := float64(page.height - xy[1])
	across, down := 0, 0
	for _, s := range testStrokes(page) {
		if s[1] == s[3] {
			across++
			if !(s[0] <= left && s[2] >= right-0.01) {
				t.Errorf("a rule not across the table: %v", s)
			}
		} else {
			down++
			if !(math.Max(s[1], s[3]) >= top-0.01 && math.Min(s[1], s[3]) <= bottom+0.01) {
				t.Errorf("a line not down the table: %v", s)
			}
		}
	}
	if rules := len(testRules(page)); across < rules || across > 2*rules {
		t.Errorf("%d lines across, for %d rules", across, rules)
	}
	if down < 5 || down > 10 {
		t.Errorf("%d lines down", down)
	}
}

// Each cell keeps its own borders: a cell of another color and width draws
// its own four lines with its pen, which the lines of the cells beside it do
// not join, and a side that a cell leaves out is left out.
func TestTableEachCellKeepsItsOwnBorders(t *testing.T) {
	pdf := testNewPDF()
	page := NewPage(pdf, letter.Portrait())
	data := testRows(testHelvetica(pdf), 3, 3)
	for _, row := range data {
		for _, cell := range row {
			cell.SetWidth(60)
		}
	}
	data[1][1].SetBorders(true).SetBorderColor(color.Red).SetBorderWidth(2)
	data[2][0].SetBorder(border.Left, false)
	table := NewTable().SetTableData(data, 0)
	table.SetLocation(50, 50)
	table.DrawOn(page)
	ys := testRules(page)
	middle := (ys[2] + ys[3]) / 2
	red := 0
	for _, s := range testStrokes(page) {
		if s[4] == 1 && s[5] == 0 && s[6] == 0 {
			red++
			if s[7] != 2 {
				t.Errorf("a red line %v wide", s[7])
			}
			x0, x1 := math.Min(s[0], s[2]), math.Max(s[0], s[2])
			y0, y1 := math.Min(s[1], s[3]), math.Max(s[1], s[3])
			if !(x0 >= 109 && x1 <= 171 && y0 >= ys[2]-1 && y1 <= ys[1]+1) {
				t.Errorf("a red line outside the red cell: %v", s)
			}
		} else if s[7] != 0.5 {
			t.Errorf("a black line %v wide", s[7])
		}
		// The middle of the left side of the last row is not drawn.
		if s[0] == 50 && s[2] == 50 && math.Min(s[1], s[3]) < middle && math.Max(s[1], s[3]) > middle {
			t.Errorf("the left border the last row leaves out: %v", s)
		}
	}
	if red != 4 {
		t.Errorf("%d red lines, not the red cell's four borders", red)
	}
}

// Drawing the table leaves the page with the pen of the last cell's borders,
// as when each cell stroked its own.
func TestTableThePageIsLeftWithThePenOfTheLastCell(t *testing.T) {
	pdf := testNewPDF()
	page := NewPage(pdf, letter.Portrait())
	data := testRows(testHelvetica(pdf), 3, 2)
	data[2][1].SetBorderColor(color.Blue).SetBorderWidth(1.5)
	table := NewTable().SetTableData(data, 0)
	table.SetLocation(50, 50)
	table.DrawOn(page)
	if page.GetPenColor() != [3]float32{0, 0, 1} || page.GetPenWidth() != 1.5 {
		t.Errorf("the pen %v, %v", page.GetPenColor(), page.GetPenWidth())
	}
}

func TestTableACellThatWrapsAndSpansRowsDrawsItsBorderUnderTheWholeSpan(t *testing.T) {
	// A cell that spans rows is drawn over all of them at once, so its bottom
	// border is drawn under the whole span and not at the end of the rows its
	// own text wraps into, which is where a cell that spans no rows draws it.
	doc := testNewDoc()
	font := testHelvetica(doc.pdf)
	data := testSpanningRows(font, 3, 2, 2)
	data[0][0].SetText(testLongText)
	page := NewPage(doc.pdf, letter.Portrait())
	table := NewTable()
	table.SetTableData(data, 0)
	table.SetCellBorderWidth(0) // The borders the cells' edges exactly, as above
	table.SetLocation(50, 50)
	xy := table.DrawOn(page)
	if table.GetRow(0)[0].GetText() == testLongText {
		t.Fatal("the text did not wrap")
	}
	// The rule over the span, the one under it, the one over the row below it,
	// which is the same line drawn by that row, and the one under the table.
	// The rows the text wrapped into draw none of their own.
	ys := testRulesAcrossTheFirstColumn(page)
	if len(ys) != 4 {
		t.Fatalf("the table drew %d rules across the first column, not 4: %v", len(ys), ys)
	}
	if math.Abs(ys[0]-float64(page.height-50.0)) > 0.01 {
		t.Errorf("the rule over the span is at %v, not %v", ys[0], page.height-50.0)
	}
	if math.Abs(ys[1]-ys[2]) > 0.01 {
		t.Errorf("the span ends at %v and the row under it starts at %v", ys[1], ys[2])
	}
	if !(ys[1] < ys[0] && ys[1] > ys[3]) {
		t.Errorf("the rule under the span, %v, is not between %v and %v", ys[1], ys[0], ys[3])
	}
	if math.Abs(ys[3]-float64(page.height-xy[1])) > 0.01 {
		t.Errorf("the rule under the table is at %v, not %v", ys[3], page.height-xy[1])
	}
}

func TestTableAPageBreakKeepsTheWrappedLinesOfARowTogether(t *testing.T) {
	// The lines a cell's text wraps into are rows of their own, which a page
	// break moves to the next page together, with the other cells of the row.
	// The row is put at each place near the end of the first page.
	moved := false
	for at := 30; at < 50; at++ {
		doc := testNewDoc()
		font := testHelvetica(doc.pdf)
		data := make([][]*Cell, 0, 60)
		for r := 0; r < 60; r++ {
			texts := []string{fmt.Sprintf("r%d", r), "x"}
			if r == at {
				texts = []string{testLongText, "beside"}
			}
			row := make([]*Cell, 0, 2)
			for _, text := range texts {
				row = append(row, NewCell(font, text).SetWidth(60))
			}
			data = append(data, row)
		}
		table := NewTable().SetTableData(data, 1)
		table.SetLocation(50, 50)
		table.SetBottomMargin(20)
		pages := make([]*Page, 0)
		table.DrawOnPages(doc.pdf, &pages, letter.Portrait())
		if table.GetRow(at)[0].GetText() == testLongText {
			t.Fatal("the text did not wrap")
		}
		first, last, beside := -1, -1, -1
		for i, page := range pages {
			content := testContent(page)
			if strings.Contains(content, testHex("one")) {
				first = i
			}
			if strings.Contains(content, testHex("twelve")) {
				last = i
			}
			if strings.Contains(content, testHex("beside")) {
				beside = i
			}
		}
		if first < 0 {
			t.Fatalf("row %d: the wrapped text was not drawn", at)
		}
		if last != first {
			t.Errorf("row %d: the page break cut the wrapped text", at)
		}
		if beside != first {
			t.Errorf("row %d: the other cell of the row is not with its lines", at)
		}
		if first == 1 && strings.Contains(testContent(pages[0]), testHex(fmt.Sprintf("r%d", at-1))) {
			moved = true
		}
	}
	if !moved {
		t.Error("no row was moved to the next page whole")
	}
}

func TestTableTheWrappedLinesOfARowThatFitNoPageAreCutWhereThePageEnds(t *testing.T) {
	// Moved to the next page, lines taller than a page would go past its end
	// there too, so they are drawn from where the row starts and go on over
	// the next pages.
	doc := testNewDoc()
	font := testHelvetica(doc.pdf)
	words := make([]string, 200)
	for i := range words {
		words[i] = fmt.Sprintf("word%d", i)
	}
	data := make([][]*Cell, 0, 3)
	for _, texts := range [][]string{{"header", "h"}, {"r1", "x"}, {strings.Join(words, " "), "beside"}} {
		row := make([]*Cell, 0, 2)
		for _, text := range texts {
			row = append(row, NewCell(font, text).SetWidth(60))
		}
		data = append(data, row)
	}
	table := NewTable().SetTableData(data, 1)
	table.SetLocation(50, 50)
	table.SetBottomMargin(20)
	pages := make([]*Page, 0)
	table.DrawOnPages(doc.pdf, &pages, letter.Portrait())
	if len(pages) < 3 {
		t.Fatalf("%d pages", len(pages))
	}
	if n := table.GetRowsRendered(); n != -1 {
		t.Errorf("%d rows rendered", n)
	}
	firstPage := testContent(pages[0])
	if !strings.Contains(firstPage, testHex("r1")) || !strings.Contains(firstPage, testHex("word0")) {
		t.Error("the row does not start on the first page, after the row above it")
	}
	if !strings.Contains(testContent(pages[len(pages)-1]), testHex("word199")) {
		t.Error("the last line is not on the last page")
	}
}

func TestTableACellTallerThanAPageHoldsItsTextAndAPOfItOnEachPageAfter(t *testing.T) {
	// A cell's text is the marked content of the cell, its TD, which is an
	// element of the page it starts on: the lines on the next pages are a P
	// of the cell there, one on each page, as an element is of one page.
	testAllowCoreFonts(t)
	doc := testNewDoc()
	doc.pdf.SetCompliance(compliance.PDF_UA_1).SetTitle("Test")
	font := testHelvetica(doc.pdf)
	words := make([]string, 200)
	for i := range words {
		words[i] = fmt.Sprintf("word%d", i)
	}
	data := make([][]*Cell, 0, 3)
	for _, texts := range [][]string{{"header", "h"}, {"r1", "x"}, {strings.Join(words, " "), "beside"}} {
		row := make([]*Cell, 0, 2)
		for _, text := range texts {
			row = append(row, NewCell(font, text).SetWidth(60))
		}
		data = append(data, row)
	}
	table := NewTable().SetTableData(data, 1)
	table.SetLocation(50, 50)
	table.SetBottomMargin(20)
	pages := make([]*Page, 0)
	table.DrawOnPages(doc.pdf, &pages, letter.Portrait())
	for _, page := range pages {
		doc.pdf.AddPage(page)
	}
	raw := string(doc.complete())
	paragraphs := regexp.MustCompile(`/S /P\n/P (\d+) 0 R /Pg (\d+) 0 R`).FindAllStringSubmatch(raw, -1)
	if len(paragraphs) != len(pages)-1 {
		t.Fatalf("%d P elements for a cell over %d pages", len(paragraphs), len(pages))
	}
	cellPages := map[string]bool{}
	for _, p := range paragraphs {
		if p[1] != paragraphs[0][1] {
			t.Errorf("a P of the cell is a kid of %s 0 R and another of %s 0 R", paragraphs[0][1], p[1])
		}
		cellPages[p[2]] = true
	}
	if len(cellPages) != len(pages)-1 {
		t.Errorf("the P elements are on %d pages, not %d", len(cellPages), len(pages)-1)
	}
	// The cell lists its text on its own page, and then its P elements, or
	// a screen reader would not find them in the tree
	kids := ""
	for _, p := range paragraphs {
		kids += " " + regexp.MustCompile(`(\d+) 0 obj\n<</S /P\n/P ` + p[1] + ` 0 R /Pg ` + p[2]).
			FindStringSubmatch(raw)[1] + " 0 R"
	}
	cell := regexp.MustCompile(`\n` + paragraphs[0][1] + ` 0 obj\n<</S /TD\n[^\n]*\n/K \[\d+[ \d]*` +
		regexp.QuoteMeta(kids) + `\]`)
	if !cell.MatchString(raw) {
		t.Error("the TD does not hold the text of its page and then the P elements of the pages after it")
	}
}

// testRowsWith returns a table of 60 rows of two cells, "r0" to "r59" and
// "x", whose row at index has the texts given instead.
func testRowsWith(font *Font, index int, texts ...string) [][]*Cell {
	data := make([][]*Cell, 0, 60)
	for r := 0; r < 60; r++ {
		cells := []string{fmt.Sprintf("r%d", r), "x"}
		if r == index {
			cells = texts
		}
		row := make([]*Cell, 0, len(cells))
		for _, text := range cells {
			row = append(row, NewCell(font, text).SetWidth(60))
		}
		data = append(data, row)
	}
	return data
}

// testPageOf returns the index of the last page that draws the text, or -1.
func testPageOf(pages []*Page, text string) int {
	index := -1
	for i, page := range pages {
		if strings.Contains(testContent(page), testHex(text)) {
			index = i
		}
	}
	return index
}

func TestTableARowKeptWithTheNextOneGoesToThePageOfTheNextOne(t *testing.T) {
	// A heading row, whose text wraps, is kept with the row under it: a page
	// break does not fall between them, and moves both to the next page. The
	// rows are put at each place near the end of the first page.
	moved := false
	for at := 30; at < 50; at++ {
		doc := testNewDoc()
		data := testRowsWith(testHelvetica(doc.pdf), at, testLongText, "heading")
		data[at+1][0].SetText("follows")
		table := NewTable().SetTableData(data, 1)
		table.SetLocation(50, 50)
		table.SetBottomMargin(20)
		table.KeepRowWithNext(at)
		pages := make([]*Page, 0)
		table.DrawOnPages(doc.pdf, &pages, letter.Portrait())
		heading := testPageOf(pages, "one")
		if heading < 0 {
			t.Fatal("the heading was not drawn")
		}
		if testPageOf(pages, "twelve") != heading {
			t.Errorf("row %d: the page break cut the heading", at)
		}
		if testPageOf(pages, "follows") != heading {
			t.Errorf("row %d: the heading is not with the next row", at)
		}
		if heading == 1 && testPageOf(pages, fmt.Sprintf("r%d", at-1)) == 0 {
			moved = true
		}
	}
	if !moved {
		t.Error("no heading was moved to the next page with the next row")
	}
}

func TestTableRowsKeptWithTheNextOneOneAfterAnotherAreKeptTogether(t *testing.T) {
	for at := 30; at < 50; at++ {
		doc := testNewDoc()
		table := NewTable().SetTableData(testRowsWith(testHelvetica(doc.pdf), -1), 1)
		table.SetLocation(50, 50)
		table.SetBottomMargin(20)
		table.KeepRowWithNext(at).KeepRowWithNext(at + 1).KeepRowWithNext(at + 2)
		pages := make([]*Page, 0)
		table.DrawOnPages(doc.pdf, &pages, letter.Portrait())
		page := testPageOf(pages, fmt.Sprintf("r%d", at))
		for r := at + 1; r <= at+3; r++ {
			if testPageOf(pages, fmt.Sprintf("r%d", r)) != page {
				t.Errorf("row %d is not with row %d", r, at)
			}
		}
	}
}

func TestTableRowsKeptTogetherThatFitNoPageAreDrawnEachOnItsOwn(t *testing.T) {
	// Moved to the next page, rows taller than a page would go past its end
	// there too, so they are drawn from where they start as if they were not
	// kept together: the pages hold the rows they hold without the marks.
	drawn := make([][]*Page, 0, 2)
	for _, kept := range []bool{false, true} {
		doc := testNewDoc()
		table := NewTable().SetTableData(testRowsWith(testHelvetica(doc.pdf), -1), 1)
		table.SetLocation(50, 50)
		table.SetBottomMargin(20)
		for r := 1; kept && r < 59; r++ {
			table.KeepRowWithNext(r)
		}
		pages := make([]*Page, 0)
		table.DrawOnPages(doc.pdf, &pages, letter.Portrait())
		if n := table.GetRowsRendered(); n != -1 {
			t.Errorf("%d rows rendered", n)
		}
		drawn = append(drawn, pages)
	}
	if len(drawn[1]) != 2 {
		t.Fatalf("%d pages", len(drawn[1]))
	}
	for r := 1; r < 60; r++ {
		text := fmt.Sprintf("r%d", r)
		if testPageOf(drawn[0], text) != testPageOf(drawn[1], text) {
			t.Errorf("row %d", r)
		}
	}
}

// testYOf returns the y of the baseline of the text on the page, or NaN.
func testYOf(page *Page, text string) float32 {
	re := regexp.MustCompile(`[-0-9.]+ ([-0-9.]+) Td\n(?:/F\d+ [0-9.]+ Tf\n)?\[<` + testHex(text) + `>\] TJ`)
	m := re.FindStringSubmatch(testContent(page))
	if m == nil {
		return float32(math.NaN())
	}
	y, _ := strconv.ParseFloat(m[1], 32)
	return float32(y)
}

// testWithFooter draws a table of 60 rows, a header row, the rows "r1" to
// "r58", and a footer row with the texts given, on as many pages as it needs.
func testWithFooter(t *testing.T, doc *testDoc, footer ...string) []*Page {
	t.Helper()
	data := testRowsWith(testHelvetica(doc.pdf), 59, footer...)
	table := NewTable().SetTableData(data, 1).SetNumberOfFooterRows(1)
	table.SetLocation(50, 50)
	table.SetBottomMargin(20)
	pages := make([]*Page, 0)
	table.DrawOnPages(doc.pdf, &pages, letter.Portrait())
	if n := table.GetRowsRendered(); n != -1 {
		t.Errorf("%d rows rendered", n)
	}
	return pages
}

func TestTableTheFooterRowsAreDrawnUnderTheLastRowOfEveryPage(t *testing.T) {
	pages := testWithFooter(t, testNewDoc(), "total", "sum")
	if len(pages) != 2 {
		t.Fatalf("%d pages", len(pages))
	}
	for r := 1; r < 59; r++ {
		n := 0
		for _, page := range pages {
			n += strings.Count(testContent(page), "<"+testHex(fmt.Sprintf("r%d", r))+">")
		}
		if n != 1 {
			t.Errorf("row %d is drawn %d times", r, n)
		}
	}
	rowHeight := testYOf(pages[0], "r1") - testYOf(pages[0], "r2")
	for i, page := range pages {
		last := 0
		for r := 1; r < 59; r++ {
			if !math.IsNaN(float64(testYOf(page, fmt.Sprintf("r%d", r)))) {
				last = r
			}
		}
		gap := testYOf(page, fmt.Sprintf("r%d", last)) - testYOf(page, "total")
		testNear(t, fmt.Sprintf("page %d: the footer under row %d", i, last), rowHeight, gap, 0.02)
		// The bottom of the footer, 4.7 under the baseline, is over the
		// bottom margin.
		if testYOf(page, "total")-4.7 < 20-0.01 {
			t.Errorf("page %d: the footer is in the margin", i)
		}
	}
}

func TestTableAFooterRowThatWrapsIsDrawnWholeOnEveryPage(t *testing.T) {
	pages := testWithFooter(t, testNewDoc(), testLongText, "sum")
	if len(pages) != 2 {
		t.Fatalf("%d pages", len(pages))
	}
	for i, page := range pages {
		content := testContent(page)
		if !strings.Contains(content, testHex("one")) || !strings.Contains(content, testHex("twelve")) {
			t.Errorf("page %d: the footer is not whole", i)
		}
		if n := strings.Count(content, testHex("sum")); n != 1 {
			t.Errorf("page %d: the footer is drawn %d times", i, n)
		}
	}
}

func TestTableTheFooterRowsBeforeTheEndOfTheTableAreArtifacts(t *testing.T) {
	testAllowCoreFonts(t)
	doc := testNewDoc()
	doc.pdf.SetCompliance(compliance.PDF_UA_1).SetTitle("Test")
	doc.pdf.SetTitle("Title")
	pages := testWithFooter(t, doc, "total", "sum")
	if len(pages) != 2 {
		t.Fatalf("%d pages", len(pages))
	}
	for i, page := range pages {
		content := testContent(page)
		at := strings.Index(content, testHex("total"))
		artifact := strings.LastIndex(content[:at], "/Artifact BMC") > strings.LastIndex(content[:at], "EMC")
		if artifact != (i < len(pages)-1) {
			t.Errorf("page %d: the footer is an artifact: %v", i, artifact)
		}
	}
	for _, page := range pages {
		doc.pdf.AddPage(page)
	}
	raw := string(doc.complete())
	counts := map[string]int{"/S /Table\n": 1, "/S /TR\n": 60, "/S /TH\n": 2, "/S /TD\n": 118}
	for text, want := range counts {
		if got := strings.Count(raw, text); got != want {
			t.Errorf("%q is in the PDF %d times, not %d", text, got, want)
		}
	}
}

func TestTableMeasuringATableWithFooterRowsReturnsTheCornerDrawingDoes(t *testing.T) {
	pdf := testNewPDF()
	data := testRows(testHelvetica(pdf), 5, 3)
	data[4][0].SetText("total")
	table := NewTable().SetTableData(data, 1).SetNumberOfFooterRows(1)
	table.SetLocation(20, 20)
	measured := table.DrawOn(nil)
	page := NewPage(pdf, letter.Portrait())
	testAssertXY(t, measured[0], measured[1], table.DrawOn(page))
	testAssertXY(t, 245, 109.36, measured)
	if n := strings.Count(testContent(page), testHex("total")); n != 1 {
		t.Errorf("the footer is drawn %d times", n)
	}
}

func TestTableTheFooterSumsAreTheTotalsOfThePageAndOfThePagesUpToIt(t *testing.T) {
	// Rows r1 to r57 hold r + 0.25 in their second cell, but for row 10,
	// which holds no number, and the two footer rows the page total and the
	// total carried forward.
	doc := testNewDoc()
	data := testRowsWith(testHelvetica(doc.pdf), -1)
	for r := 1; r < 59; r++ {
		if r == 10 {
			data[r][1].SetText("n/a")
		} else {
			data[r][1].SetText(fmt.Sprintf("%d.25", r))
		}
	}
	data[58][0].SetText("page")
	data[59][0].SetText("carried")
	table := NewTable().SetTableData(data, 1).SetNumberOfFooterRows(2).
		SetPageSum(58, 1, 2).SetRunningSum(59, 1, 2)
	table.SetLocation(50, 50)
	table.SetBottomMargin(20)
	// Until it is drawn, a cell has the sum of all the rows.
	testWant(t, "1,657.00", table.GetCellAt(58, 1).GetText())
	pages := make([]*Page, 0)
	table.DrawOnPages(doc.pdf, &pages, letter.Portrait())
	if len(pages) != 2 {
		t.Fatalf("%d pages", len(pages))
	}
	carried := int64(0)
	for i, page := range pages {
		total := int64(0)
		for r := 1; r < 58; r++ {
			if r != 10 && !math.IsNaN(float64(testYOf(page, fmt.Sprintf("r%d", r)))) {
				total += int64(100*r + 25)
			}
		}
		carried += total
		content := testContent(page)
		if !strings.Contains(content, "<"+testHex(formatSum(total, 2))+">") {
			t.Errorf("page %d: no page total %s", i, formatSum(total, 2))
		}
		if !strings.Contains(content, "<"+testHex(formatSum(carried, 2))+">") {
			t.Errorf("page %d: no total carried %s", i, formatSum(carried, 2))
		}
	}
	// Rows 1 to 57 but row 10: 1,643 and 56 quarters.
	if carried != 164300+1400 {
		t.Errorf("the total is %d", carried)
	}
}

// A sum reads each cell once, its whole text: the lines of a number wrapped in
// a narrow column were read as numbers, and 1,234,567.89 and 1,000,000.00 came
// to 686.89; the lines "12" and "30" of "boxes 12" and "pallets 30" came to 42
// (the review of 30 October 2026, E2).
func TestTableASumReadsTheWholeTextOfACell(t *testing.T) {
	for _, c := range []struct{ first, second, want, not string }{
		{"1,234,567.89", "1,000,000.00", "2,234,567.89", "686.89"},
		{"boxes 12", "pallets 30", "0.00", "42.00"},
	} {
		doc := testNewDoc()
		font := testHelvetica(doc.pdf)
		data := [][]*Cell{
			{NewCell(font, "Sum")}, {NewCell(font, c.first)}, {NewCell(font, c.second)}, {NewCell(font, "")},
		}
		table := NewTable().SetTableData(data, 1).SetNumberOfFooterRows(1).SetRunningSum(3, 0, 2)
		table.SetColumnWidth(0, 30)
		table.SetLocation(50, 50)
		page := NewPage(doc.pdf, letter.Portrait())
		table.DrawOn(page)
		content := testContent(page)
		if !strings.Contains(content, "<"+testHex(c.want)+">") || strings.Contains(content, "<"+testHex(c.not)+">") {
			t.Errorf("%s and %s: no sum %s: %q", c.first, c.second, c.want, content)
		}
	}
}

func TestTableASumReadsTheNumbersAsRightAlignNumbersDoes(t *testing.T) {
	for _, c := range []struct {
		text     string
		decimals int
		want     int64
		ok       bool
	}{
		{"1,234.50", 2, 123450, true},
		{"(1,234.50)", 2, -123450, true},
		{" -5 ", 0, -5, true},
		{"1.5E+3", 0, 1500, true},
		{"1.5e1", 0, 15, true},
		{"1'234", 0, 1234, true},
		{".5", 2, 50, true},
		// Halves away from zero.
		{"0.125", 2, 13, true},
		{"-0.125", 2, -13, true},
		{"0.004", 2, 0, true},
		{"0.5", 0, 1, true},
		{"1.234.567", 0, 0, false},
		{"n/a", 0, 0, false},
		{"", 0, 0, false},
		{"1234567890123456789", 0, 0, false},
		{"1E99999", 0, 0, false},
		// A space inside is not in a number (review of 11 October 2026, #15).
		{". 5", 0, 0, false},
		{"5 .", 0, 0, false},
		{"(. 5)", 2, 0, false},
	} {
		if got, ok := numberOf(c.text, c.decimals); got != c.want || ok != c.ok {
			t.Errorf("numberOf(%q, %d) = %d, %v", c.text, c.decimals, got, ok)
		}
	}
	for _, c := range []struct {
		sum      int64
		decimals int
		want     string
	}{
		{123450, 2, "1,234.50"}, {-1234567, 0, "-1,234,567"}, {5, 2, "0.05"}, {-5, 2, "-0.05"},
		{0, 2, "0.00"}, {999, 0, "999"}, {1000, 0, "1,000"},
	} {
		testWant(t, c.want, formatSum(c.sum, c.decimals))
	}
}

func TestTableTheTotalBroughtForwardIsTheTotalCarriedFromThePageBefore(t *testing.T) {
	// A header row, a header row that brings the total forward, the rows r2
	// to r58 with r + 0.25 in their second cell, and a footer row that
	// carries the total forward.
	doc := testNewDoc()
	data := testRowsWith(testHelvetica(doc.pdf), -1)
	for r := 2; r < 59; r++ {
		data[r][1].SetText(fmt.Sprintf("%d.25", r))
	}
	data[1][0].SetText("brought")
	data[59][0].SetText("carried")
	table := NewTable().SetTableData(data, 2).SetNumberOfFooterRows(1).
		SetBroughtForwardSum(1, 1, 2).SetRunningSum(59, 1, 2)
	table.SetLocation(50, 50)
	table.SetBottomMargin(20)
	pages := make([]*Page, 0)
	table.DrawOnPages(doc.pdf, &pages, letter.Portrait())
	if len(pages) != 2 {
		t.Fatalf("%d pages", len(pages))
	}
	isNaN := func(y float32) bool { return math.IsNaN(float64(y)) }
	if !isNaN(testYOf(pages[0], "brought")) {
		t.Error("the first page brings a total forward")
	}
	carried := int64(0)
	for r := 2; r < 59; r++ {
		if !isNaN(testYOf(pages[0], fmt.Sprintf("r%d", r))) {
			carried += int64(100*r + 25)
		}
	}
	next := testContent(pages[1])
	text := "<" + testHex(formatSum(carried, 2)) + ">"
	if !strings.Contains(testContent(pages[0]), text) {
		t.Errorf("the first page does not carry %s", formatSum(carried, 2))
	}
	if !strings.Contains(next, text) {
		t.Errorf("the second page does not bring %s forward", formatSum(carried, 2))
	}
	// Under the header row, and over the rows of the page.
	rowHeight := testYOf(pages[0], "r2") - testYOf(pages[0], "r3")
	testNear(t, "under the header row", rowHeight, testYOf(pages[1], "r0")-testYOf(pages[1], "brought"), 0.02)
	firstRow := 2
	for isNaN(testYOf(pages[1], fmt.Sprintf("r%d", firstRow))) {
		firstRow++
	}
	testNear(t, "over the rows", rowHeight, testYOf(pages[1], "brought")-testYOf(pages[1], fmt.Sprintf("r%d",
		firstRow)), 0.02)
	// The rows are each drawn once, and the total is that of all of them.
	for r := 2; r < 59; r++ {
		n := 0
		for _, page := range pages {
			n += strings.Count(testContent(page), "<"+testHex(fmt.Sprintf("r%d", r))+">")
		}
		if n != 1 {
			t.Errorf("row %d is drawn %d times", r, n)
		}
	}
	// Rows 2 to 58: 1,710 and 57 quarters.
	if !strings.Contains(next, "<"+testHex(formatSum(171000+1425, 2))+">") {
		t.Error("no total")
	}
}

// testFillOperator returns the operator that sets the fill color, as a page
// writes it.
func testFillOperator(pdf *PDF, c int32) string {
	page := NewPage(pdf, letter.Portrait())
	page.SetBrushColor(c)
	return strings.TrimSpace(testContent(page))
}

func TestTableEveryOtherRowOfTheBodyIsStriped(t *testing.T) {
	// A header row, the rows r1 to r6 of the body, of which r4 wraps, and a
	// cell of r2 with a background of its own.
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	data := testRowsWith(font, 4, testLongText, "x")[:7]
	data[2][1].SetBackgroundColor(0xFF0000)
	table := NewTable().SetTableData(data, 1).SetAlternateRowColor(0x336699)
	table.SetLocation(50, 50)
	page := NewPage(pdf, letter.Portrait())
	table.DrawOn(page)
	r4Lines := 0
	for r := 5; r < len(table.tableData); r++ {
		if table.isContinuation(r) {
			r4Lines++
		}
	}
	if r4Lines == 0 {
		t.Fatal("the text did not wrap")
	}
	// r2, the lines of r4 and r6, two cells each, but the cell of r2 that has
	// a background of its own.
	content := testContent(page)
	if got, want := strings.Count(content, testFillOperator(pdf, 0x336699)), 2*(1+1+r4Lines+1)-1; got != want {
		t.Errorf("%d striped cells, not %d", got, want)
	}
	if n := strings.Count(content, testFillOperator(pdf, 0xFF0000)); n != 1 {
		t.Errorf("%d cells of their own color", n)
	}
	// The cells are as they were.
	if table.GetCellAt(2, 0).GetBackgroundColor() != nil {
		t.Error("the stripe stayed in the cell")
	}
}

func TestTableTheHeaderAndTheFooterRowsHaveTheirStyle(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	bold := NewCoreFont(pdf, corefont.HelveticaBold()).SetSize(9)
	table := NewTable().SetTableData(testRowsWith(font, -1), 1).SetNumberOfFooterRows(1).
		SetHeaderRowStyle(bold, color.White, color.DarkBlue).
		SetFooterRowStyle(nil, color.Transparent, color.LightGray)
	header := table.GetCellAt(0, 1)
	if header.GetFont() != bold || header.fontSize != 9 {
		t.Error("the header is not in the font")
	}
	testAssertRGB(t, 1, 1, 1, header.GetTextColor())
	testWant(t, fmt.Sprint(color.DarkBlue), fmt.Sprint(header.backgroundColor))
	// The footer keeps its font and its text color, and the body is as it was.
	footer := table.GetCellAt(59, 0)
	if footer.GetFont() != font {
		t.Error("the footer has another font")
	}
	testAssertRGB(t, 0, 0, 0, footer.GetTextColor())
	testWant(t, fmt.Sprint(color.LightGray), fmt.Sprint(footer.backgroundColor))
	if table.GetCellAt(1, 0).GetBackgroundColor() != nil || table.GetCellAt(1, 0).GetFont() != font {
		t.Error("the body changed")
	}
}

// testAssertWidths checks the widths of the columns, in each of the first
// three rows.
func testAssertWidths(t *testing.T, table *Table, widths ...float32) {
	t.Helper()
	for i, w := range widths {
		testNear(t, fmt.Sprintf("column %d", i), w, table.GetColumnWidth(i), 0.001)
		for r := 0; r < 3; r++ {
			testNear(t, fmt.Sprintf("row %d, column %d", r, i), w, table.GetCellAt(r, i).GetWidth(), 0.001)
		}
	}
}

func TestTableTheColumnsShareTheWidthOfTheTable(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	// Two of four columns have percentages, and the other two share what is
	// left of 100; in either order of the calls.
	testAssertWidths(t, NewTable().SetTableData(testRows(font, 3, 4), 1).
		SetColumnWidthsInPercent(10, 40).SetWidth(500), 50, 200, 125, 125)
	testAssertWidths(t, NewTable().SetTableData(testRows(font, 3, 4), 1).
		SetWidth(500).SetColumnWidthsInPercent(10, 40), 50, 200, 125, 125)
	// Percentages that do not add up to 100 are shares.
	testAssertWidths(t, NewTable().SetTableData(testRows(font, 3, 2), 1).
		SetColumnWidthsInPercent(30, 90).SetWidth(400), 100, 300)
	// FitToWidth, and SetWidth with no percentages, share it by the widths.
	table := NewTable().SetTableData(testRows(font, 3, 2), 1).SetColumnWidth(0, 60).SetColumnWidth(1, 120)
	testAssertWidths(t, table.FitToWidth(360), 120, 240)
	testAssertWidths(t, table.SetWidth(90), 30, 60)
	testNear(t, "the width", 90, table.GetWidth(), 0.001)
}

func TestTableAColumnAsWideAsItsTextDoesNotWrapIt(t *testing.T) {
	// In IBM Plex Sans Bold at 11 points, the width that
	// AutoAdjustColumnWidths gives the column of "a", less the padding, comes
	// out a little less than the width of "a" in floating point.
	pdf := testNewPDF()
	font := NewFontFromFile(pdf, testRepoPath(t, "fonts/IBMPlexSans/IBMPlexSans-Bold.otf"))
	font.SetSize(11)
	rows := [][]*Cell{
		{NewCell(font, "a"), NewCell(font, "b")},
		{NewCell(font, "1"), NewCell(font, "2")},
	}
	table := NewTable().SetTableData(rows, 1)
	table.AutoAdjustColumnWidths()
	if n := getNumVerCells(table.GetRow(0), 0); n != 1 {
		t.Fatalf("the vertical cells: %d, want 1", n)
	}
	pages := make([]*Page, 0)
	table.DrawOnPages(pdf, &pages, letter.Portrait())
	if len(pages) != 1 {
		t.Fatalf("the pages: %d, want 1", len(pages))
	}
}

func TestTableAWordWiderThanItsColumnHasNoEmptyLine(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	cell := NewCell(font, "ab")
	cell.SetWidth(cell.GetLeftPadding() + cell.GetRightPadding() + 1)
	rows := [][]*Cell{{cell}}
	table := NewTable().SetTableData(rows, 0)
	// A line for each letter, and none before them.
	if n := getNumVerCells(table.GetRow(0), 0); n != 2 {
		t.Fatalf("the vertical cells: %d, want 2", n)
	}
	pages := make([]*Page, 0)
	table.DrawOnPages(pdf, &pages, letter.Portrait())
	if len(pages) != 1 {
		t.Fatalf("the pages: %d, want 1", len(pages))
	}
}

func TestTableAWordBrokenToFitAColumnKeepsItsCharactersWhole(t *testing.T) {
	// A character outside the basic plane is more than one byte of the text,
	// and the bytes are not drawn on more than one line.
	pdf := testNewPDF()
	font := NewFontFromFile(pdf, testRepoPath(t, "fonts/IBMPlexSans/IBMPlexSans-Regular.otf"))
	font.SetSize(11)
	cell := NewCell(font, "a\U0001F600b")
	// A column narrower than any of the characters.
	cell.SetWidth(6)
	table := NewTable().SetTableData([][]*Cell{{cell}}, 0)
	table.wrapAroundCellText()
	lines := make([]string, 0)
	for i := 0; i < 3; i++ {
		lines = append(lines, table.GetRow(i)[0].GetText())
	}
	if want := []string{"a", "\U0001F600", "b"}; !reflect.DeepEqual(lines, want) {
		t.Errorf("the lines: %q, want %q", lines, want)
	}
}

func TestTableALineBrokenBeforeAWordWiderThanItsColumnEndsWithoutTheSpace(t *testing.T) {
	// The second word does not fit the column, and its first character does
	// not fit after the first word, so the first line is the first word.
	pdf := testNewPDF()
	font := NewFontFromFile(pdf, testRepoPath(t, "fonts/IBMPlexSans/IBMPlexSans-Regular.otf"))
	font.SetSize(10)
	cell := NewCell(font, "abcd Wxyzwxyzw")
	cell.SetWidth(30)
	table := NewTable().SetTableData([][]*Cell{{cell}}, 0)
	table.wrapAroundCellText()
	if text := table.GetRow(0)[0].GetText(); text != "abcd" {
		t.Errorf("the first line: %q, want %q", text, "abcd")
	}
}

func TestTableTheLinesOfTheCellsAreBlackWhateverPenColorThePageHas(t *testing.T) {
	page := testNewPage()
	page.SetPenColor(color.Blue)
	table := NewTable().SetTableData(testRows(testHelvetica(page.pdf), 2, 2), 0)
	table.SetLocation(50, 50)
	table.DrawOn(page)
	content := string(page.buf)
	lines := strings.Index(content, " l\n")
	black := strings.LastIndex(content[:max(lines, 0)], "0 0 0 RG\n")
	if lines < 0 || black < 0 || strings.LastIndex(content[:lines], " RG\n") != black+len("0 0 0") {
		t.Errorf("the lines of the cells are not drawn in black:\n%s", content)
	}
}

func TestTableColumnPercentagesThatAreAll0ShareTheWidthEqually(t *testing.T) {
	pdf := testNewPDF()
	table := NewTable().SetTableData(testRows(testHelvetica(pdf), 1, 2), 0)
	table.SetColumnWidthsInPercent(0, 0)
	table.SetWidth(300)
	testNear(t, "the first column", 150, table.GetColumnWidth(0), testDelta)
	testNear(t, "the second column", 150, table.GetColumnWidth(1), testDelta)
}

func TestTableATableWithoutLinesHasNoneUnderItsHeader(t *testing.T) {
	page := testNewPage()
	table := NewTable().SetTableData(testRows(testHelvetica(page.pdf), 3, 2), 1)
	table.SetCellBorders(false)
	table.SetLocation(50, 50)
	table.DrawOn(page)
	if content := string(page.buf); strings.Contains(content, " l\n") {
		t.Errorf("a table without lines draws a line:\n%s", content)
	}
}

func TestTableDrawnFromAPageStartsOnItUnderItsContent(t *testing.T) {
	// The table starts on the page given, under the top margin of the first
	// page, and goes on to new pages, which are added to the list.
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	first := NewPageDetached(pdf, letter.Portrait())
	NewTextLine(font, "Heading").SetLocation(20, 40).DrawOn(first)
	table := NewTable().SetTableData(testRows(font, 60, 1), 1)
	table.SetLocation(20, 20)
	table.SetFirstPageTopMargin(500)
	pages := []*Page{first}
	table.DrawOnPagesFrom(pdf, first, &pages, letter.Portrait())
	if len(pages) != 3 || pages[0] != first {
		t.Fatalf("%d pages", len(pages))
	}
	content := testContent(first)
	heading := strings.Index(content, testHex("Heading"))
	if heading == -1 || heading > strings.Index(content, testHex("row0")) {
		t.Error("the table is not drawn on the first page after its heading")
	}
	if !strings.Contains(testContent(pages[2]), testHex("row59")) {
		t.Error("the last row is not on the last page")
	}
}

func TestTableAWordWiderThanItsColumnStartsALineOfItsOwn(t *testing.T) {
	// It is broken between its characters on lines of its own, not after the
	// words before it, nor after the end of another such word, which made
	// "listic e" a line (5 October 2026).
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	cell := NewCell(font, "Hi Supercalifragilistic expialidocious ok")
	cell.SetWidth(cell.GetLeftPadding() + cell.GetRightPadding() + 50)
	table := NewTable().SetTableData([][]*Cell{{cell}}, 0)
	want := []string{"Hi", "Supercal", "ifragilistic", "expialido", "cious ok"}
	if lines := wrapCellText(table.GetRow(0), 0); !slices.Equal(lines, want) {
		t.Errorf("the lines: %q, want %q", lines, want)
	}
}

func TestTableAHeaderTallerThanHalfThePageIsDrawnOnTheFirstPageAlone(t *testing.T) {
	// Repeated, a header that fills most of a page leaves a line or two of
	// the body to each page: a Markdown table of 20 rows ran to 553 pages
	// (found by fuzzing, 8 October 2026). It is drawn once, as TH cells, and
	// the body has the whole of the next pages.
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	var text strings.Builder
	for i := 0; i < 30; i++ {
		fmt.Fprintf(&text, "word%d ", i)
	}
	header := NewEmptyCell(font)
	header.SetTextBlock(NewTextBlock(font, text.String())).SetWidth(70)
	data := append([][]*Cell{{header}}, testRows(font, 60, 1)...)
	table := NewTable().SetTableData(data, 1)
	table.SetLocation(50, 50)
	table.SetBottomMargin(20)
	if h := header.GetHeight(66); h <= (792-20-50)/2 || h >= 792-20-50 {
		t.Fatalf("header height %f", h)
	}
	pages := make([]*Page, 0)
	table.DrawOnPages(pdf, &pages, letter.Portrait())
	if table.GetRowsRendered() != -1 {
		t.Fatalf("rows rendered %d", table.GetRowsRendered())
	}
	// About 17 rows under the header, 42 on the next page and the last one
	// on the third; repeated, the header left 17 to every page, 4 pages.
	if len(pages) != 3 {
		t.Errorf("pages %d, not 3", len(pages))
	}
	for i, page := range pages {
		if got := strings.Contains(testContent(page), testHex("word0")); got != (i == 0) {
			t.Errorf("page %d: the header drawn %v", i+1, got)
		}
	}
	last := testContent(pages[len(pages)-1])
	if !strings.Contains(last, testHex("row59")) {
		t.Error("the last row is not drawn")
	}
}

func TestTableSetCellPaddingIsThePaddingOfEveryCell(t *testing.T) {
	doc := testNewDoc()
	font := testHelvetica(doc.pdf)
	rows := func() [][]*Cell {
		return [][]*Cell{
			{NewCell(font, "Name"), NewCell(font, "Notes")},
			{NewCell(font, "a"), NewCell(font, "a note long enough to wrap to more than one line of its column")},
		}
	}
	// The table's padding, and the same set cell by cell, are the same table
	byTable := NewTable().SetTableData(rows(), 1).SetCellPadding(4, 3)
	byCell := NewTable().SetTableData(rows(), 1)
	for _, row := range byCell.tableData {
		for _, cell := range row {
			cell.SetLeftPadding(4).SetRightPadding(4).SetTopPadding(3).SetBottomPadding(3)
		}
	}
	plain := NewTable().SetTableData(rows(), 1)
	for _, table := range []*Table{byTable, byCell, plain} {
		table.SetColumnWidth(0, 60).SetColumnWidth(1, 90)
		table.SetLocation(20, 20)
	}
	a := byTable.DrawOn(NewPage(doc.pdf, letter.Portrait()))
	b := byCell.DrawOn(NewPage(doc.pdf, letter.Portrait()))
	c := plain.DrawOn(NewPage(doc.pdf, letter.Portrait()))
	if a != b {
		t.Errorf("set on the table, the table ends at %v; set on each cell, at %v", a, b)
	}
	// Where the four ports end it, the same in each
	if a != [2]float32{170, 123.23201} {
		t.Errorf("the table ends at %v, not at [170 123.23201]", a)
	}
	// More padding than NewCell's 2 points: a taller table
	if !(a[1] > c[1]) {
		t.Errorf("with the padding the table ends at %v, without at %v", a[1], c[1])
	}
	for _, row := range byTable.tableData {
		for _, cell := range row {
			if cell.properties&cellContinued != 0 {
				continue
			}
			if cell.GetLeftPadding() != 4 || cell.GetRightPadding() != 4 || cell.GetTopPadding() != 3 {
				t.Errorf("a cell of %v %v %v", cell.GetLeftPadding(), cell.GetRightPadding(), cell.GetTopPadding())
			}
		}
	}
}

func TestTableTheLinesOfAWrappedCellAreEvenlyApartWithItsPadding(t *testing.T) {
	// With 8 points over and under the text, the 8 under it were between
	// the first two lines of a wrapped cell, and its last line had NewCell's
	// 2 (the review of 9 October 2026). The lines are 2 apart, as the rows
	// of a wrap are, and the 8 are over the first and under the last.
	doc := testNewDoc()
	font := testHelvetica(doc.pdf)
	data := [][]*Cell{
		{NewCell(font, "a"), NewCell(font, "a note long enough to wrap to four lines or more of text")},
	}
	table := NewTable().SetTableData(data, 0)
	table.SetColumnWidth(0, 50)
	table.SetColumnWidth(1, 60)
	table.SetCellPadding(4, 8)
	table.SetLocation(20, 20)
	table.DrawOn(NewPage(doc.pdf, letter.Portrait()))
	heights := table.heights
	if len(heights) < 4 {
		t.Fatalf("%d rows", len(heights))
	}
	line := heights[1] - 2 // A middle line: none over it, 2 under it
	testNear(t, "the first line", line+8+2, heights[0], 0.001)
	for r := 1; r < len(heights)-1; r++ {
		testNear(t, "a middle line", line+2, heights[r], 0.001)
	}
	testNear(t, "the last line", line+8, heights[len(heights)-1], 0.001)
}

// Drawing a table leaves the caller's cells as they were: a long text was
// cut to its first line in the cell, and a table made again of the cells
// lost the rest (review of 11 October 2026, #12).
func TestTableDrawingLeavesTheCellsAsTheyWere(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	long := strings.Repeat("a long text that wraps over several lines ", 4)
	data := [][]*Cell{{NewCell(font, "Header")}, {NewCell(font, long)}}
	table := NewTable().SetTableData(data, 1)
	table.SetColumnWidth(0, 80)
	table.SetLocation(20, 20)
	table.DrawOn(NewPage(pdf, letter.Portrait()))
	if got := data[1][0].GetText(); got != long {
		t.Errorf("the cell's text is %q after drawing, not the text it had", got)
	}
}

// Drawing a table leaves the text block and the marker of a cell where the
// caller put them: it moved them to where the cell drew them (review of
// 12 October 2026, R22).
func TestTableDrawingLeavesTheTextBlockAndTheMarkerWhereTheyWere(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	textBlock := NewTextBlock(font, "a text block in a cell")
	textBlock.SetLocation(50, 60)
	point := NewPoint(5, 5)
	data := [][]*Cell{{NewCell(font, "Header")}, {NewCell(font, "").SetTextBlock(textBlock)},
		{NewCell(font, "marked").SetMarker(point, alignment.Left)}}
	table := NewTable().SetTableData(data, 1)
	table.SetColumnWidth(0, 120)
	table.SetLocation(200, 300)
	table.DrawOn(NewPage(pdf, letter.Portrait()))
	if textBlock.x != 50 || textBlock.y != 60 || point.x != 5 || point.y != 5 {
		t.Errorf("the text block is at %v, %v and the point at %v, %v", textBlock.x, textBlock.y, point.x, point.y)
	}
}

// AutoAdjustColumnWidths measures the cells of a row longer than the first:
// it sized the widths from the first row and indexed past them (review of 11
// October 2026, #17).
func TestTableAutoAdjustColumnWidthsMeasuresARowLongerThanTheFirst(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	data := [][]*Cell{
		{NewCell(font, "a"), NewCell(font, "b")},
		{NewCell(font, "a"), NewCell(font, "b"), NewCell(font, "a wide third cell")},
	}
	if message, panicked := testPanic(func() {
		NewTable().SetTableData(data, 1).AutoAdjustColumnWidths()
	}); panicked {
		t.Fatal(message)
	}
	if data[1][2].GetWidth() <= data[1][0].GetWidth() {
		t.Errorf("the third cell is %v wide, the first %v", data[1][2].GetWidth(), data[1][0].GetWidth())
	}
}

// A table whose first row is empty is drawn: its rows are completed from the
// first row that has cells, and the empty row was drawn from its first cell;
// rows of no cells draw nothing, as no rows do (review of 11 October 2026,
// #18).
func TestTableAnEmptyFirstRowIsDrawn(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	for _, data := range [][][]*Cell{{{}, {NewCell(font, "a")}}, {{}}, {{}, {}}} {
		table := NewTable().SetTableData(data, 1)
		table.SetLocation(20, 20)
		if message, panicked := testPanic(func() {
			table.DrawOn(NewPage(pdf, letter.Portrait()))
			table.AutoAdjustColumnWidths()
		}); panicked {
			t.Fatalf("%d rows: %s", len(data), message)
		}
	}
}

// A cell's word too wide for its column breaks at a soft hyphen, the line
// ending with a hyphen (review of 11 October 2026, #21).
func TestTableACellBreaksAWordAtASoftHyphen(t *testing.T) {
	font := testHelvetica(testNewPDF())
	cell := NewCell(font, testSoftHyphenWord)
	cell.SetWidth(testSoftHyphenWidth(font))
	cell.SetLeftPadding(0)
	cell.SetRightPadding(0)
	var lines []string
	for _, line := range wrapCellText([]*Cell{cell}, 0) {
		lines = append(lines, strings.ReplaceAll(line, "\u00ad", ""))
	}
	if len(lines) < 2 || lines[0] != "Donaudampf-" {
		t.Fatalf("the lines %q", lines)
	}
	if got := strings.ReplaceAll(strings.Join(lines, ""), "-", ""); got != "Donaudampfschifffahrt" {
		t.Errorf("the text %q", got)
	}
}

// A word of invalid UTF-8, as Latin-1 text, broken between its characters
// in a narrow column: the slice of a character ran past the text and
// panicked (review of 17 October 2026).
func TestACellOfInvalidUTF8IsBrokenWithoutAPanic(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	cell := NewCell(font, "Caf\xe9 Caf\xe9 R\xe9sum\xe9")
	table := NewTable()
	table.SetTableData([][]*Cell{{cell}}, 0)
	table.SetColumnWidth(0, 15)
	table.SetLocation(50, 50)
	table.DrawOn(NewPage(pdf, testLetterPortrait()))
}

// A row drawn whole that fits a page from its top, but not under the
// first-page top margin, goes on the next page: it was refused, though the
// next page had room for it (review of 17 October 2026).
func TestARowDrawnWholeGoesOnTheNextPageWhenTheFirstHasNoRoom(t *testing.T) {
	drawsWhole := func(words int, firstPageTopMargin float32) bool {
		pdf := testNewPDF()
		font := testHelvetica(pdf)
		var text strings.Builder
		for i := 0; i < words; i++ {
			fmt.Fprintf(&text, "word%d ", i)
		}
		cell := NewCell(font, "").SetTextBlock(NewTextBlock(font, text.String()))
		cell.SetWidth(70)
		table := NewTable().SetTableData([][]*Cell{{cell}}, 0)
		table.SetLocation(50, 50)
		table.SetBottomMargin(30)
		if firstPageTopMargin > 0 {
			table.SetFirstPageTopMargin(firstPageTopMargin)
		}
		var pages []*Page
		table.DrawOnPages(pdf, &pages, letter.Portrait())
		pdf.AddPages(pages)
		return pdf.Complete() == nil
	}
	moved := 0
	for words := 40; words <= 70; words++ {
		if !drawsWhole(words, 0) {
			continue
		}
		if !drawsWhole(words, 400) {
			t.Errorf("the row of %d words is refused under the margin", words)
		}
		moved++
	}
	if moved == 0 || moved == 31 {
		t.Errorf("the rows tried are not of every height: %d", moved)
	}
}

// A row or column that is not there is the port's error, not a panic: a
// SetVisibleColumns past the last column left rows of no cells, which panicked
// when they were drawn (the review of 30 October 2026, E7 and G9).
func TestTableAWrongIndexFailsTheDocument(t *testing.T) {
	for i, misuse := range []func(table *Table, font *Font){
		func(table *Table, font *Font) { table.SetVisibleColumns(5) },
		func(table *Table, font *Font) { table.SetVisibleColumns(-1) },
		func(table *Table, font *Font) { table.SetVisibleColumns() },
		func(table *Table, font *Font) { table.SetTextAlignmentInColumn(-1, alignment.Left) },
		func(table *Table, font *Font) { table.SetTextColorInColumn(-1, 0) },
		func(table *Table, font *Font) { table.SetFontInColumn(-1, font) },
		func(table *Table, font *Font) { table.SetColumnWidth(-1, 10) },
		func(table *Table, font *Font) { table.SetTextColorInRow(-1, 0) },
		func(table *Table, font *Font) { table.SetFontInRow(-1, font) },
		func(table *Table, font *Font) { table.RemoveLineBetweenRows(-1, 0) },
		func(table *Table, font *Font) { table.RemoveLineBetweenRows(0, 5) },
		func(table *Table, font *Font) { table.GetCellAt(5, 0).SetText("x") },
		func(table *Table, font *Font) { table.GetCellAt(-5, 0).SetText("x") },
		func(table *Table, font *Font) { table.GetCellAt(0, 5).SetText("x") },
		func(table *Table, font *Font) { table.GetRow(5) },
		func(table *Table, font *Font) { table.GetRow(-1) },
		func(table *Table, font *Font) { table.GetColumn(-1) },
		func(table *Table, font *Font) { table.GetColumnWidth(5) },
	} {
		doc := testNewDoc()
		font := testHelvetica(doc.pdf)
		table := NewTable().SetTableData([][]*Cell{{NewCell(font, "a")}, {NewCell(font, "b")}}, 1)
		misuse(table, font)
		table.DrawOn(NewPage(doc.pdf, letter.Portrait()))
		err := doc.pdf.Complete()
		if err == nil || !strings.Contains(err.Error(), "The table has no") {
			t.Errorf("misuse %d: got %v", i, err)
		}
	}
}

// The width and the percentages take effect whichever comes first, the data
// or they: given before the data, they were lost (the review of 30 October
// 2026, E8).
func TestTableAWidthSetBeforeTheDataIsKept(t *testing.T) {
	font := testHelvetica(testNewPDF())
	table := NewTable().SetColumnWidthsInPercent(25, 75).SetWidth(400).
		SetTableData([][]*Cell{{NewCell(font, "a"), NewCell(font, "b")}}, 0)
	testNear(t, "first", 100, table.GetColumnWidth(0), testDelta)
	testNear(t, "second", 300, table.GetColumnWidth(1), testDelta)
}

// A negative number of header rows is refused: -1 was the value of a table
// drawn whole, and the table drew nothing, with no error.
func TestTableANegativeNumberOfHeaderRowsIsRefused(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	NewTable().SetTableData(testRows(font, 5, 2), -1).DrawOn(NewPage(pdf, letter.Portrait()))
	testRefused(t, pdf, "The number of header rows cannot be negative.")
}

// A token broken into thousands of lines takes time in proportion to its
// length: the whole of the rest of it was measured for each line.
func TestTableALongTokenTakesLinearTime(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	testLinearTime(t, 20000, func(n int) {
		cell := NewCell(font, strings.Repeat("x", n))
		wrapText(cell, cell.text, 100)
	})
}
