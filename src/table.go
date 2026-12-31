// table.go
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
	"fmt"
	"os"
	"slices"
	"strconv"
	"strings"
	"unicode/utf8"

	"github.com/edragoev1/pdfjet/v9/src/alignment"
	"github.com/edragoev1/pdfjet/v9/src/border"
	"github.com/edragoev1/pdfjet/v9/src/color"
	"github.com/edragoev1/pdfjet/v9/src/internal/utf8text"
	"github.com/edragoev1/pdfjet/v9/src/pagesize"
	"github.com/edragoev1/pdfjet/v9/src/structelem"
)

// Table is used to create table objects and draw them on a page. A Table is for
// cells that need more than a line of text: text that wraps, an image, a barcode
// or a chart in a cell, cells that span columns or rows, page totals, a style for
// each cell. For a long table of plain one-line rows, BigTable is faster and
// keeps its memory flat.
// Please see Example_20.
type Table struct {
	tableData       [][]*Cell
	numOfHeaderRows int
	numOfFooterRows int
	// The index of the next row to draw, or -1 when all rows are drawn.
	rendered int
	// True when each cell strokes its own borders, as SetJoinedBorders(false)
	// asks, rather than the table joining them into continuous lines.
	separateBorders bool
	// True once the header rows are drawn: they are TH cells the first time,
	// even when no row of the body fits under them on that page.
	headerDrawn        bool
	x1, y1             float32
	firstPageTopMargin float32
	bottomMargin       float32
	// The Table element of a PDF/UA document, while the table is drawn, and
	// the TH or TD elements of the last row, by column, that the rows with
	// the next lines of its wrapped text add to.
	structElement *structElement
	cellElements  []*structElement
	// The P of the text of a cell that wraps, by column, and the page it is
	// on, that the lines after its first on the page add to, so that the
	// cell is one paragraph to a screen reader and not one a line
	cellParagraphs     []*structElement
	cellParagraphPages []*Page
	// The height of each row as it is drawn, measured once for each DrawOn,
	// after the text is wrapped and the spans are worked out, rather than for
	// each page: a table of 2,546 pages measured its 124,716 rows on every one
	// of them.
	heights []float32
	// The color of every other row of the body, as a 0xRRGGBB value, or
	// color.Transparent; and the rows it colors, found where the heights are.
	alternateRowColor int32
	striped           []bool
	// The width SetWidth gives the table, or 0, and the percentages of it that
	// SetColumnWidthsInPercent gives the columns, or nil.
	tableWidth     float32
	columnPercents []float32
	// The numbers of the columns that SetPageSum, SetRunningSum and
	// SetBroughtForwardSum add up, read once for each DrawOn by column and
	// decimals, or nil when the table is not being drawn: they were read
	// again for every page, which took 33 seconds for 40,000 rows.
	columnSums map[[2]int]*columnSums
	// The height of the header rows, wrapped, that getTotalHeight measures.
	wrappedHeaderHeight float32
	// The row the page being drawn breaks before, when the rows on it are
	// closed with a line under them, or -1.
	closeAt int
	// The first wrong index given, which the methods that take one have no
	// error to return for, and which DrawOn fails the document with.
	misuse string
}

// columnSums is the number of each row of a column, in units of the decimals,
// and their sums from the first row to each row.
type columnSums struct {
	values []int64
	sums   []int64 // The sum of the values before each row, and of them all
	// Whether no sum of values can have more than 18 digits, which the sum of
	// their magnitudes does not: the sum of the rows between two is then the
	// difference of the sums up to them.
	exact bool
}

// NewTable creates table objects.
func NewTable() *Table {
	table := new(Table)
	table.tableData = make([][]*Cell, 0)
	table.numOfHeaderRows = 1
	table.rendered = 1
	table.alternateRowColor = color.Transparent
	table.closeAt = -1
	return table
}

// NewTableFromFile creates a table from a text file with comma, pipe or tab
// separated values. The first line is the header row and uses f1; the other
// lines use f2. Every row gets as many cells as the first line has fields. A
// quoted field is read as RFC 4180 reads it, and a line break inside one goes
// on to the next line of the file and is drawn as a space. It panics if the
// file cannot be read, or has a quoted field that is not closed; use
// ReadTableFromFile to have the error returned.
func NewTableFromFile(f1, f2 *Font, fileName string) *Table {
	table, err := ReadTableFromFile(f1, f2, fileName)
	if err != nil {
		panic(err)
	}
	return table
}

// ReadTableFromFile creates a table from a text file as NewTableFromFile does,
// and returns the error, rather than panic, if the file cannot be read or has
// a quoted field that is not closed, as the other ports throw it.
func ReadTableFromFile(f1, f2 *Font, fileName string) (table *Table, err error) {
	defer func() {
		if r := recover(); r != nil {
			if e, ok := r.(delimitedError); ok {
				table, err = nil, e
				return
			}
			panic(r)
		}
	}()
	table = NewTable()
	delimiter := ""
	numberOfFields := 0
	lineNumber := 0
	f, err := os.Open(fileName)
	if err != nil {
		return nil, err
	}
	defer func(f *os.File) {
		err := f.Close()
		if err != nil {
			panic(err)
		}
	}(f)
	// The byte order mark is taken off the first line below, not by
	// newDataScanner, so that a file of a byte order mark alone is a row of one
	// empty cell.
	scanner := newLineScanner(f)
	nextLine := func() (string, bool) {
		if scanner.Scan() {
			return utf8text.Decode(scanner.Bytes()), true
		}
		return "", false
	}
	for scanner.Scan() {
		line := utf8text.Decode(scanner.Bytes())
		if lineNumber == 0 {
			// A byte order mark at the start of the file is not part of the text.
			line = strings.TrimPrefix(line, "\uFEFF")
			delimiter = getDelimiter(line)
		}
		row := make([]*Cell, 0)
		// The empty fields at the end of the line are kept, a quoted field holds
		// its delimiters instead of being cut at them, and its line breaks, which
		// go on to the next lines, are spaces.
		fields := readDelimitedRecord(line, delimiter, nextLine)
		if lineNumber == 0 {
			numberOfFields = len(fields)
		}
		for _, field := range fields {
			if lineNumber == 0 {
				row = append(row, NewCell(f1, field))
			} else {
				row = append(row, NewCell(f2, field))
			}
		}
		if len(row) > numberOfFields {
			row2 := make([]*Cell, 0)
			for i := 0; i < numberOfFields; i++ {
				row2 = append(row2, row[i])
			}
			table.tableData = append(table.tableData, row2)
		} else if len(row) < numberOfFields {
			diff := numberOfFields - len(row)
			for i := 0; i < diff; i++ {
				row = append(row, NewCell(f2, ""))
			}
			table.tableData = append(table.tableData, row)
		} else {
			table.tableData = append(table.tableData, row)
		}
		lineNumber++
	}
	if err := scanner.Err(); err != nil {
		return nil, err
	}
	return table, nil
}

// SetLocation sets the location (x, y) of the top left corner of table on the page.
//   - x: the x coordinate of the top left point of the table.
//   - y: the y coordinate of the top left point of the table.
func (table *Table) SetLocation(x, y float32) Drawable {
	table.x1 = x
	table.y1 = y
	return table
}

// SetBottomMargin sets the bottom margin for table.
//   - bottomMargin: the margin.
func (table *Table) SetBottomMargin(bottomMargin float32) *Table {
	table.bottomMargin = bottomMargin
	return table
}

// SetTableData sets the table data and specifies the number of header rows in table data.
// The header rows are drawn again at the top of every page.
func (table *Table) SetTableData(tableData [][]*Cell, numOfHeaderRows int) *Table {
	table.tableData = tableData
	table.numOfHeaderRows = numOfHeaderRows
	table.rendered = numOfHeaderRows
	table.headerDrawn = false
	table.misuse = "" // An index that was wrong for the data before
	if numOfHeaderRows < 0 {
		// -1 was the value of a table drawn whole, and nothing was drawn
		table.refuse("The number of header rows cannot be negative.")
		table.numOfHeaderRows = 0
		table.rendered = 0
	}
	table.addCellsToCompleteTheGrid()
	if table.tableWidth > 0 {
		// The width and the percentages given before the data: they were lost
		// (the review of 30 October 2026)
		table.SetWidth(table.tableWidth)
	}
	return table
}

// SetNumberOfFooterRows makes the last rows of the table data footer rows,
// which are drawn again at the end of the table on every page, under the last
// row the page holds, as the header rows are drawn again at the top. A page
// leaves room for them. In a PDF/UA document they are rows of the table once,
// where the table ends, and artifacts on the other pages.
func (table *Table) SetNumberOfFooterRows(numOfFooterRows int) *Table {
	table.numOfFooterRows = max(0, numOfFooterRows)
	return table
}

// refuse records the misuse of an index, which DrawOn fails the document with:
// a row or column that is not there panicked (the review of 30 October 2026).
func (table *Table) refuse(message string) {
	if table.misuse == "" {
		table.misuse = message
	}
}

// noIndex records that the table has no row or column at the index.
func (table *Table) noIndex(index int) *Table {
	table.refuse("The table has no row or column at the index " + strconv.Itoa(index) + ".")
	return table
}

// refused fails the document when an index was misused, and draws nothing.
func (table *Table) refused(pdf *PDF) bool {
	if table.misuse == "" {
		return false
	}
	pdf.fail(table.misuse)
	table.rendered = -1 // Nothing more is drawn, and no more pages are asked for
	return true
}

// footerStart returns the index of the first footer row, after the header
// rows and the rows of the table.
func (table *Table) footerStart() int {
	return max(table.numOfHeaderRows, len(table.tableData)-table.numOfFooterRows)
}

// addCellsToCompleteTheGrid adds empty cells to the rows that are shorter
// than the first row, or, when the first row is empty, than the first row
// that is not, in the font of its first cell: an empty row was drawn from its
// first cell (review of 11 October 2026, #18).
func (table *Table) addCellsToCompleteTheGrid() {
	first := slices.IndexFunc(table.tableData, func(row []*Cell) bool { return len(row) > 0 })
	if first == -1 {
		// Rows of no cells are a table of no rows, which draws nothing.
		table.tableData = nil
		return
	}
	numOfColumns := len(table.tableData[first])
	font := table.tableData[first][0].font
	for i, row := range table.tableData {
		diff := numOfColumns - len(row)
		for j := 0; j < diff; j++ {
			table.tableData[i] = append(table.tableData[i], NewCell(font, ""))
		}
	}
}

// RightAlignNumbers aligns to the right the cells whose text is a number,
// such as 1,234.50, (1,234.50), -5 or 1.5E+3. The periods, commas and
// apostrophes are ignored, and the number can be in parentheses.
func (table *Table) RightAlignNumbers() *Table {
	for _, row := range table.tableData {
		for _, cell := range row {
			if isNumber(cell.text) {
				cell.SetTextAlignment(alignment.Right)
			}
		}
	}
	return table
}

// isNumber returns true if the text, without its periods, commas and
// apostrophes and the parentheses around it, is an optional sign, ASCII
// digits and an optional exponent, with optional spaces before and after.
func isNumber(text string) bool {
	str := text
	if len(str) >= 2 && str[0] == '(' && str[len(str)-1] == ')' {
		str = str[1 : len(str)-1]
	}
	// Copied only when there is something to leave out: a BigTable reads a
	// million fields
	if strings.ContainsAny(str, ".,'") {
		var buf strings.Builder
		for _, ch := range str {
			if ch != '.' && ch != ',' && ch != '\'' {
				buf.WriteRune(ch)
			}
		}
		str = buf.String()
	}
	number := trimSpace(str)
	i := 0
	if i < len(number) && (number[i] == '+' || number[i] == '-') {
		i++
	}
	start := i
	for i < len(number) && number[i] >= '0' && number[i] <= '9' {
		i++
	}
	if i == start {
		return false
	}
	if i < len(number) && (number[i] == 'e' || number[i] == 'E') {
		i++
		if i < len(number) && (number[i] == '+' || number[i] == '-') {
			i++
		}
		start = i
		for i < len(number) && number[i] >= '0' && number[i] <= '9' {
			i++
		}
		if i == start {
			return false
		}
	}
	return i == len(number)
}

// RemoveLineBetweenRows removes the horizontal lines between the rows from index1 to index2.
func (table *Table) RemoveLineBetweenRows(index1, index2 int) *Table {
	if index1 < index2 && index1 < 0 {
		return table.noIndex(index1)
	}
	if index1 < index2 && index2 >= len(table.tableData) {
		return table.noIndex(index2)
	}
	for i := index1; i < index2; i++ {
		row := table.tableData[i]
		for _, cell := range row {
			cell.properties &= ^border.Bottom
		}
		row = table.tableData[i+1]
		for _, cell := range row {
			cell.properties &= ^border.Top
		}
	}
	return table
}

// SetPageSum makes the cell of a footer row show the sum of its column over
// the rows of each page: the page total. The numbers are read as
// RightAlignNumbers reads them, with commas and apostrophes between the
// thousands and a period before the decimals, and a cell that has no number
// is left out. The sum has the number of decimals, from 0 to 9, rounded half
// away from zero, and commas between the thousands. Until the table is drawn
// the cell has the sum of all the rows, so that AutoAdjustColumnWidths leaves
// room for it; its text is not wrapped. The row is the index of a footer row,
// see SetNumberOfFooterRows.
func (table *Table) SetPageSum(row, column, decimals int) *Table {
	return table.setSum(row, column, decimals, cellPageSum)
}

// SetRunningSum makes the cell of a footer row show the sum of its column
// over all the rows up to the end of each page: the total carried forward,
// which is the total of the table on its last page. The numbers are read and
// the sum is written as SetPageSum reads and writes them.
func (table *Table) SetRunningSum(row, column, decimals int) *Table {
	return table.setSum(row, column, decimals, cellRunningSum)
}

// SetBroughtForwardSum makes the cell of a header row show the sum of its
// column over all the rows of the pages before: the total brought forward,
// which the cell that SetRunningSum marks shows at the end of the page
// before. A header row with such a cell is drawn from the second page on,
// under the header rows above it, and not on the first page, which has
// nothing to bring forward; in a PDF/UA document it is an artifact, as the
// header rows are on those pages. The numbers are read and the sum is written
// as SetPageSum reads and writes them. The row is the index of a header row,
// see SetTableData.
func (table *Table) SetBroughtForwardSum(row, column, decimals int) *Table {
	return table.setSum(row, column, decimals, cellBroughtForwardSum)
}

func (table *Table) setSum(row, column, decimals int, kind uint32) *Table {
	if row < 0 || row >= len(table.tableData) || column < 0 || column >= len(table.tableData[row]) {
		return table
	}
	places := max(0, min(9, decimals))
	cell := table.tableData[row][column]
	cell.properties = (cell.properties &^ cellSumBits) | kind | (uint32(places) << cellSumDecimals)
	end := min(row, table.footerStart())
	if kind == cellBroughtForwardSum {
		end = table.footerStart()
	}
	cell.SetText(formatSum(table.sumOf(column, table.numOfHeaderRows, end, places), places))
	return table
}

// setSums writes the sums in the cells of the rows from start to stop that
// SetPageSum, SetRunningSum and SetBroughtForwardSum mark: those of the rows
// of the page, from first to end, those of all the rows to end, and those of
// all the rows before first.
func (table *Table) setSums(start, stop, first, end int) {
	for r := start; r < stop && r < len(table.tableData); r++ {
		for j, cell := range table.tableData[r] {
			kind := cell.properties & cellSumKind
			if kind == 0 {
				continue
			}
			places := int((cell.properties >> cellSumDecimals) & 0xF)
			from := table.numOfHeaderRows
			if kind == cellPageSum {
				from = first
			}
			to := end
			if kind == cellBroughtForwardSum {
				to = first
			}
			cell.SetText(formatSum(table.sumOf(j, from, to, places), places))
		}
	}
}

func (table *Table) setFooterSums(first, end int) {
	table.setSums(table.footerStart(), len(table.tableData), first, end)
}

// isBroughtForwardRow is true when the row, or the row whose wrapped text it
// holds, has a cell that brings a total forward, which the first page does
// not draw.
func (table *Table) isBroughtForwardRow(r int) bool {
	for r > 0 && table.isContinuation(r) {
		r--
	}
	for _, cell := range table.tableData[r] {
		if cell.properties&cellSumKind == cellBroughtForwardSum {
			return true
		}
	}
	return false
}

// maxSum is the largest sum, and number, in units of the decimals: 18 digits.
const maxSum int64 = 999999999999999999

// sumOf returns the sum of the numbers in the column of the rows from first
// to end, in units of the decimals. A number that would take the sum past 18
// digits is left out.
func (table *Table) sumOf(column, first, end, decimals int) int64 {
	first = max(0, first)
	end = min(end, len(table.tableData))
	if first >= end {
		return 0
	}
	sums := table.columnSums[[2]int{column, decimals}]
	if sums == nil {
		sums = table.readColumn(column, decimals)
		if table.columnSums != nil {
			table.columnSums[[2]int{column, decimals}] = sums
		}
	}
	if sums.exact {
		return sums.sums[end] - sums.sums[first]
	}
	sum := int64(0)
	for _, value := range sums.values[first:end] {
		if total := sum + value; total <= maxSum && total >= -maxSum {
			sum = total
		}
	}
	return sum
}

// readColumn reads the number of each row of the column, in units of the
// decimals: 0 for a cell that has no number, or that a cell above it covers. A
// cell is read once, from its whole text, and the lines it wraps into add
// nothing: they were read as numbers, and 1,234,567.89 wrapped in a narrow
// column added 567.89 (the review of 30 October 2026).
func (table *Table) readColumn(column, decimals int) *columnSums {
	rows := len(table.tableData)
	sums := &columnSums{values: make([]int64, rows), sums: make([]int64, rows+1), exact: true}
	magnitude := int64(0)
	for r, row := range table.tableData {
		sums.sums[r+1] = sums.sums[r]
		if column >= len(row) {
			continue
		}
		cell := row[column]
		if cell.properties&(cellCovered|cellContinued) != 0 || !cell.hasText {
			continue
		}
		text := cell.text
		if cell.wholeText != "" {
			text = cell.wholeText
		}
		if value, ok := numberOf(text, decimals); ok {
			sums.values[r] = value
			if sums.exact {
				// A value is at most maxSum, so the sums cannot overflow
				// before they are found to be past it.
				magnitude += max(value, -value)
				sums.exact = magnitude <= maxSum
				sums.sums[r+1] += value
			}
		}
	}
	return sums
}

// numberOf returns the number the text is, in units of the decimals, rounded
// half away from zero, and false when the text is not a number, as isNumber
// reads it, has more than one period, or is more than 18 digits in those
// units. Commas and apostrophes are between the thousands, a period is before
// the decimals, and parentheses make a number negative.
func numberOf(text string, decimals int) (int64, bool) {
	if !isNumber(text) {
		return 0, false
	}
	str := text
	negative := false
	if len(str) >= 2 && str[0] == '(' && str[len(str)-1] == ')' {
		str = str[1 : len(str)-1]
		negative = true
	}
	str = trimSpace(thousandsSeparators.Replace(str))
	if str[0] == '+' || str[0] == '-' {
		negative = negative != (str[0] == '-')
		str = str[1:]
	}
	exponent := 0
	if e := strings.IndexAny(str, "eE"); e != -1 {
		digits := str[e+1:]
		sign := 1
		if digits[0] == '+' || digits[0] == '-' {
			if digits[0] == '-' {
				sign = -1
			}
			digits = digits[1:]
		}
		if len(digits) > 4 || strings.Contains(digits, ".") {
			return 0, false
		}
		n, _ := strconv.Atoi(digits)
		exponent = sign * n
		str = str[:e]
	}
	point := strings.Index(str, ".")
	if point != strings.LastIndex(str, ".") {
		return 0, false
	}
	fraction := ""
	digits := str
	if point != -1 {
		fraction = str[point+1:]
		digits = str[:point] + fraction
	}
	// A space inside the number, as in ". 5", is not in a number: isNumber
	// reads past it, and Java's parse threw on it (review of 11 October 2026,
	// #15)
	if strings.Trim(digits, "0123456789") != "" {
		return 0, false
	}
	digits = strings.TrimLeft(digits, "0")
	if digits == "" {
		return 0, true
	}
	// The number is the digits times 10 to the shift, in units of the
	// decimals.
	shift := exponent - len(fraction) + decimals
	var value int64
	if shift >= 0 {
		if len(digits)+shift > 18 {
			return 0, false
		}
		value, _ = strconv.ParseInt(digits, 10, 64)
		for i := 0; i < shift; i++ {
			value *= 10
		}
	} else {
		keep := len(digits) + shift
		if keep < 0 {
			return 0, true
		}
		if keep > 18 {
			return 0, false
		}
		if keep > 0 {
			value, _ = strconv.ParseInt(digits[:keep], 10, 64)
		}
		if digits[keep] >= '5' {
			value++
		}
		if value > maxSum {
			return 0, false
		}
	}
	if negative {
		value = -value
	}
	return value, true
}

// thousandsSeparators takes the commas and the apostrophes out of a number.
var thousandsSeparators = strings.NewReplacer(",", "", "'", "")

// formatSum returns the sum in units of the decimals as text: the decimals
// after a period, and commas between the thousands.
func formatSum(sum int64, decimals int) string {
	magnitude := sum
	if magnitude < 0 {
		magnitude = -magnitude
	}
	digits := strconv.FormatInt(magnitude, 10)
	for len(digits) <= decimals {
		digits = "0" + digits
	}
	point := len(digits) - decimals
	var text strings.Builder
	if sum < 0 {
		text.WriteByte('-')
	}
	for i := 0; i < point; i++ {
		if i > 0 && (point-i)%3 == 0 {
			text.WriteByte(',')
		}
		text.WriteByte(digits[i])
	}
	if decimals > 0 {
		text.WriteByte('.')
		text.WriteString(digits[point:])
	}
	return text.String()
}

// KeepRowWithNext keeps the row with the specified index on the same page as
// the next row, as a heading row is kept with the rows under it: a page break
// does not fall between them, and moves both to the next page. Rows kept with
// the next one one after another are kept together, unless together they are
// taller than a page. Call it before the table is drawn.
func (table *Table) KeepRowWithNext(index int) *Table {
	if index >= 0 && index < len(table.tableData) {
		for _, cell := range table.tableData[index] {
			cell.properties |= cellKeptWithNext
		}
	}
	return table
}

// SetTextAlignment sets the text alignment of a column, as
// SetTextAlignmentInColumn does, by the name BigTable gives it, so that either
// table takes the call. Call it after SetData: it aligns the cells the column
// has.
func (table *Table) SetTextAlignment(column int, textAlignment alignment.Alignment) *Table {
	return table.SetTextAlignmentInColumn(column, textAlignment)
}

// SetTextAlignmentInColumn sets the text alignment in the specified column.
//
//   - index: the index of the specified column.
//   - alignment: the specified alignment.
//
// Supported values: alignment.Left, alignment.Right, alignment.Center and alignment.Justify.
func (table *Table) SetTextAlignmentInColumn(index int, textAlignment alignment.Alignment) *Table {
	if index < 0 {
		return table.noIndex(index)
	}
	for _, row := range table.tableData {
		if index < len(row) {
			cell := row[index]
			cell.SetTextAlignment(textAlignment)
			if cell.GetTextBlock() != nil {
				cell.GetTextBlock().SetTextAlignment(textAlignment)
			}
		}
	}
	return table
}

// SetTextColorInColumn sets the color of the text in the specified column.
//   - index: the index of the specified column.
//   - color: the color specified as an integer.
func (table *Table) SetTextColorInColumn(index int, color int32) *Table {
	if index < 0 {
		return table.noIndex(index)
	}
	for _, row := range table.tableData {
		if index < len(row) {
			cell := row[index]
			cell.SetTextColor(color)
			if cell.GetTextBlock() != nil {
				cell.GetTextBlock().SetTextColor(color)
			}
		}
	}
	return table
}

// SetFontInColumn sets the font and the font size of the cells in the specified column.
//   - index: the column index.
//   - font: the font.
func (table *Table) SetFontInColumn(index int, font *Font) *Table {
	if index < 0 {
		return table.noIndex(index)
	}
	for _, row := range table.tableData {
		if index < len(row) {
			cell := row[index]
			cell.SetFont(font).SetFontSize(font.size)
			if cell.GetTextBlock() != nil {
				cell.GetTextBlock().SetFont(font).SetFontSize(font.GetSize())
			}
		}
	}
	return table
}

// SetTextColorInRow sets the color of the text in the specified row.
//   - index: the index of the specified row.
//   - color: the color specified as an integer.
func (table *Table) SetTextColorInRow(index int, color int32) *Table {
	if index < 0 {
		return table.noIndex(index)
	}
	if index < len(table.tableData) {
		row := table.tableData[index]
		for _, cell := range row {
			cell.SetTextColor(color)
			if cell.GetTextBlock() != nil {
				cell.GetTextBlock().SetTextColor(color)
			}
		}
	}
	return table
}

// SetFontInRow sets the font and the font size of the cells in the specified row.
//   - index: the row index.
//   - font: the font.
func (table *Table) SetFontInRow(index int, font *Font) *Table {
	if index < 0 {
		return table.noIndex(index)
	}
	if index < len(table.tableData) {
		row := table.tableData[index]
		for _, cell := range row {
			cell.SetFont(font).SetFontSize(font.size)
			if cell.GetTextBlock() != nil {
				cell.GetTextBlock().SetFont(font).SetFontSize(font.GetSize())
			}
		}
	}
	return table
}

// SetAlternateRowColor colors every other row of the body of the table, the
// second, the fourth and so on, counting the rows of the data and not those of
// each page, as BigTable.SetShadingColor shades its rows. The lines a row
// wraps into have its color, and a cell with a background of its own keeps
// it; the header and the footer rows are not striped. color.Transparent turns
// the stripes off.
func (table *Table) SetAlternateRowColor(c int32) *Table {
	if c == color.Transparent {
		table.alternateRowColor = color.Transparent
	} else {
		table.alternateRowColor = c & 0xFFFFFF
	}
	return table
}

// SetAlternateRowColorRGB colors every other row of the body of the table,
// as SetAlternateRowColor does, with a color of red, green and blue values
// from 0 to 1.
func (table *Table) SetAlternateRowColorRGB(rgbColor [3]float32) *Table {
	table.alternateRowColor = rgbToColor(rgbColor)
	return table
}

// getStripedRows returns the rows of the body that SetAlternateRowColor
// colors: the second row of the data, the fourth and so on, with the lines
// each wraps into.
func (table *Table) getStripedRows() []bool {
	if table.alternateRowColor == color.Transparent {
		return nil
	}
	rows := make([]bool, len(table.tableData))
	count := 0
	for r := table.numOfHeaderRows; r < table.footerStart(); r++ {
		if !table.isContinuation(r) {
			count++
		}
		rows[r] = count%2 == 0
	}
	return rows
}

// SetHeaderRowStyle sets the font, the text color and the background color of
// the header rows, the rows SetTableData names, as SetFontInRow and
// SetTextColorInRow set them for one row. A nil font keeps the fonts of the
// cells, and color.Transparent keeps a color. Call it after SetTableData and
// before AutoAdjustColumnWidths, which measures the text in the font.
func (table *Table) SetHeaderRowStyle(font *Font, textColor, backgroundColor int32) *Table {
	return table.setRowStyle(0, table.numOfHeaderRows, font, textColor, backgroundColor)
}

// SetFooterRowStyle sets the font, the text color and the background color of
// the footer rows, the rows SetNumberOfFooterRows names, as SetHeaderRowStyle
// sets those of the header rows. Call it after SetNumberOfFooterRows.
func (table *Table) SetFooterRowStyle(font *Font, textColor, backgroundColor int32) *Table {
	start := len(table.tableData)
	if table.numOfFooterRows > 0 {
		start = table.footerStart()
	}
	return table.setRowStyle(start, len(table.tableData), font, textColor, backgroundColor)
}

func (table *Table) setRowStyle(start, end int, font *Font, textColor, backgroundColor int32) *Table {
	for r := start; r < end && r < len(table.tableData); r++ {
		if font != nil {
			table.SetFontInRow(r, font)
		}
		table.SetTextColorInRow(r, textColor)
		if backgroundColor != color.Transparent {
			for _, cell := range table.tableData[r] {
				cell.SetBackgroundColor(backgroundColor)
			}
		}
	}
	return table
}

// SetWidth sets the width of the table. The columns share it by the
// percentages SetColumnWidthsInPercent gives them, whichever of the two is
// called first; without them, by the widths they have, as FitToWidth shares
// it.
func (table *Table) SetWidth(width float32) *Table {
	table.tableWidth = width
	if table.columnPercents != nil {
		table.applyColumnPercents()
		return table
	}
	return table.FitToWidth(width)
}

// SetColumnWidthsInPercent gives the columns, from the first, their
// percentages of the width of the table that SetWidth sets, whichever of the
// two is called first. The columns that have none share what is left of 100
// equally, and the widths are then made to add up to the width of the table,
// so percentages that do not add up to 100 are shares of it. Text wraps to
// the widths.
func (table *Table) SetColumnWidthsInPercent(percents ...float32) *Table {
	table.columnPercents = append([]float32(nil), percents...)
	if table.tableWidth > 0 {
		table.applyColumnPercents()
	}
	return table
}

func (table *Table) applyColumnPercents() {
	if len(table.tableData) == 0 {
		return
	}
	columns := len(table.tableData[0])
	shares := make([]float32, columns)
	given := float32(0)
	rest := columns
	for i := 0; i < columns && i < len(table.columnPercents); i++ {
		shares[i] = max(0, table.columnPercents[i])
		given += shares[i]
		rest--
	}
	each := float32(0)
	if rest > 0 {
		each = max(0, 100-given) / float32(rest)
	}
	total := given + float32(each*float32(rest))
	if total <= 0 {
		// Percentages that are all 0 share the width equally, as columns
		// with none do.
		for i := 0; i < columns; i++ {
			table.SetColumnWidth(i, table.tableWidth/float32(columns))
		}
		return
	}
	for i := 0; i < columns; i++ {
		share := each
		if i < len(table.columnPercents) {
			share = shares[i]
		}
		table.SetColumnWidth(i, float32(table.tableWidth*share)/total)
	}
}

// FitToWidth makes the table the width given, sharing it among the columns by
// the widths they have: after AutoAdjustColumnWidths, by the text each holds.
// Text wraps to the widths.
func (table *Table) FitToWidth(width float32) *Table {
	if len(table.tableData) == 0 {
		return table
	}
	columns := len(table.tableData[0])
	total := float32(0)
	for i := 0; i < columns; i++ {
		total += table.GetColumnWidth(i)
	}
	if total <= 0 {
		return table
	}
	widths := make([]float32, columns)
	for i := 0; i < columns; i++ {
		widths[i] = float32(table.GetColumnWidth(i)*width) / total
	}
	for i, w := range widths {
		table.SetColumnWidth(i, w)
	}
	return table
}

// SetColumnWidth sets the width of the column with the specified index.
//   - index: the index of specified column.
//   - width: the specified width.
func (table *Table) SetColumnWidth(index int, width float32) *Table {
	if index < 0 {
		return table.noIndex(index)
	}
	for _, row := range table.tableData {
		if index < len(row) {
			row[index].SetWidth(width)
		}
	}
	return table
}

// GetColumnWidth returns the column width of the column at the specified index.
//   - index: the index of the column.
//
// Returns the width of the column.
func (table *Table) GetColumnWidth(index int) float32 {
	return table.GetCellAt(0, index).GetWidth()
}

// GetCellAt returns the cell at the specified row and column.
//   - row: the specified row.
//   - col: the specified column.
//
// Returns the cell at the specified row and column.
func (table *Table) GetCellAt(rowIndex, colIndex int) *Cell {
	row := rowIndex
	if rowIndex < 0 {
		row += len(table.tableData) // A row counted from the last
	}
	if row < 0 || row >= len(table.tableData) {
		table.noIndex(rowIndex)
		return new(Cell) // Not in the table
	}
	if colIndex < 0 || colIndex >= len(table.tableData[row]) {
		table.noIndex(colIndex)
		return new(Cell) // Not in the table
	}
	return table.tableData[row][colIndex]
}

// GetRow returns a list of cells for the specified row.
//   - index: the index of the specified row.
//
// Returns the list of cells.
func (table *Table) GetRow(index int) []*Cell {
	if index < 0 || index >= len(table.tableData) {
		table.noIndex(index)
		return nil
	}
	return table.tableData[index]
}

// GetColumn returns a list of cells for the specified column.
//   - index: the index of the specified column.
//
// Returns the list of cells.
func (table *Table) GetColumn(index int) []*Cell {
	column := make([]*Cell, 0)
	if index < 0 {
		table.noIndex(index)
		return column
	}
	for _, row := range table.tableData {
		if index < len(row) {
			column = append(column, row[index])
		}
	}
	return column
}

// DrawOn draws this table on the specified page.
//   - page: the page to draw this table on.
//
// Returns the x and y coordinates of the bottom right corner of the table.
func (table *Table) DrawOn(page *Page) [2]float32 {
	// An empty table, or one refused, draws nothing.
	if len(table.tableData) == 0 || (page != nil && table.refused(page.pdf)) {
		return [2]float32{table.x1, table.y1}
	}
	table.prepare()
	defer func() { table.columnSums = nil }()
	xy := table.drawPage(page, 0)
	return [2]float32{table.x1 + table.GetWidth(), xy[1]}
}

// DrawOnPages draws this table on as many new pages as it needs.
// The pages are created detached and added to the list; add them to the PDF afterwards.
// It returns the x and y coordinates of the bottom right corner of the table on
// the last page.
func (table *Table) DrawOnPages(pdf *PDF, pages *[]*Page, pageSize pagesize.PageSize) [2]float32 {
	return table.drawOnPages(pdf, nil, pages, pageSize)
}

// DrawOnPagesFrom draws this table as DrawOnPages does, starting on first: a
// page that has other content above the table, such as a heading, which
// SetFirstPageTopMargin puts the table under. The next pages are new, and are
// added to the list; first is not.
func (table *Table) DrawOnPagesFrom(pdf *PDF, first *Page, pages *[]*Page, pageSize pagesize.PageSize) [2]float32 {
	return table.drawOnPages(pdf, first, pages, pageSize)
}

// drawOnPages draws the table as DrawOnPages does, from the first page when it
// is not nil: a page that has other content above the table, which
// SetFirstPageTopMargin puts the table under. The next pages are new.
func (table *Table) drawOnPages(pdf *PDF, first *Page, pages *[]*Page, pageSize pagesize.PageSize) [2]float32 {
	// An empty table, or one refused, needs no page.
	if len(table.tableData) == 0 || table.refused(pdf) {
		return [2]float32{table.x1, table.y1}
	}
	table.prepare()
	defer func() { table.columnSums = nil }()
	// A table with no rows left to draw needs no page, and ends where it starts.
	xy := [2]float32{table.x1, table.y1}
	pageNumber := 1
	if table.startsOnNextPage(first, pageSize) {
		pageNumber = 2
	}
	for table.hasMoreData() {
		page := first
		if pageNumber > 1 || first == nil {
			page = NewPageDetached(pdf, pageSize)
			*pages = append(*pages, page)
		}
		xy = table.drawPage(page, pageNumber)
		pageNumber++
	}
	return [2]float32{table.x1 + table.GetWidth(), xy[1]}
}

// prepare readies the table to be drawn: it wraps the text of the cells,
// spans the rows, sets the borders of the last column and row, and measures
// the rows. The sums of the columns are kept while it is drawn.
func (table *Table) prepare() {
	table.wrapAroundCellText()
	table.applyRowSpans()
	table.setRightBorderOnLastColumn()
	table.setBottomBorderOnLastRow()
	table.heights = table.getRowHeights()
	table.striped = table.getStripedRows()
	table.columnSums = make(map[[2]int]*columnSums)
}

// drawPage draws the header rows and the rows that fit on the page under
// them. The borders of the cells are written when the page is done, as
// continuous lines, unless the page strokes with a dash pattern, which would
// go on from one cell to the next and look different.
func (table *Table) drawPage(page *Page, pageNumber int) [2]float32 {
	if page == nil || table.separateBorders || page.strokeDashPattern != "[] 0" {
		return table.drawTableRows(page, table.drawHeaderRows(page, pageNumber))
	}
	outer := page.tableLines
	lines := &tableLines{}
	page.tableLines = lines
	defer func() { page.tableLines = outer }()
	xy := table.drawTableRows(page, table.drawHeaderRows(page, pageNumber))
	lines.flush(page)
	return xy
}

// startsOnNextPage returns true when the header and the footer rows do not fit
// on the first page, under its top margin, and do on the next: the table
// starts there, as a first row that does not fit does.
func (table *Table) startsOnNextPage(first *Page, pageSize pagesize.PageSize) bool {
	if table.firstPageTopMargin <= 0 {
		return false
	}
	height := pageSize.GetHeight()
	if first != nil {
		height = first.height
	}
	rows := table.headerHeight()
	for r := table.footerStart(); r < len(table.heights); r++ {
		rows += table.heights[r]
	}
	return table.firstPageTopMargin+rows > height && table.y1+rows <= height
}

// headerHeight returns the height of the header rows.
func (table *Table) headerHeight() float32 {
	height := float32(0.0)
	for r := 0; r < table.numOfHeaderRows && r < len(table.heights); r++ {
		height += table.heights[r]
	}
	return height
}

// repeatsHeaderOn returns true when the header rows are drawn again at the
// top of the next pages: unless they take more than half of the page under
// the top of the table, where they would leave a line or two of the body to
// each page and the table would run to hundreds of them (found by fuzzing,
// 8 October 2026). Such a header is drawn on the first page alone.
func (table *Table) repeatsHeaderOn(page *Page) bool {
	if page == nil {
		return true
	}
	return table.headerHeight() <= (page.height-table.bottomMargin-table.y1)/2
}

// drawHeaderRows draws the header rows at the top of the page and returns
// the point below them.
func (table *Table) drawHeaderRows(page *Page, pageNumber int) [2]float32 {
	x := table.x1
	y := table.y1
	if pageNumber == 1 && table.firstPageTopMargin > 0.0 {
		y = table.firstPageTopMargin
	}
	// In a PDF/UA document the table is a Table element, which the rows drawn
	// on the next pages go on adding to. The header rows are TH cells the
	// first time they are drawn, and artifacts on the next pages.
	first := (table.rendered == table.numOfHeaderRows) && !table.headerDrawn
	if page != nil && (first || table.structElement == nil) {
		table.structElement = page.addStructElementOpen(
			page.structParent, structelem.Table, "", true)
	}
	if page != nil && !first && !table.repeatsHeaderOn(page) {
		return [2]float32{x, y}
	}
	height := float32(0.0)
	for i := 0; i < table.numOfHeaderRows && i < len(table.tableData); i++ {
		if !(first && table.isBroughtForwardRow(i)) {
			height += table.heights[i]
		}
	}
	if table.runsOff(page, "header", y, height) {
		return [2]float32{x, y}
	}
	if page != nil && !first && table.numOfHeaderRows > 0 {
		page.AddArtifactBMC()
	}
	heights := table.heights
	// The rows that bring a total forward are drawn from the second page on,
	// with the total of the rows before the page.
	last := -1
	for i := 0; i < table.numOfHeaderRows && i < len(table.tableData); i++ {
		if !(first && table.isBroughtForwardRow(i)) {
			last = i
		}
	}
	if table.rendered != -1 {
		table.setSums(0, table.numOfHeaderRows, table.rendered, table.rendered)
	}
	for i := 0; i < table.numOfHeaderRows && i < len(table.tableData); i++ {
		if first && table.isBroughtForwardRow(i) {
			continue
		}
		row := table.tableData[i]
		if page != nil {
			if i == last {
				// A line under the header, below the cells that have lines:
				// a table without lines has none.
				for _, cell := range row {
					if cell.properties&border.All != 0 {
						cell.properties |= border.Bottom
					}
				}
			}
			cellStructure := structelem.StructElem("")
			if first {
				cellStructure = structelem.TH
			}
			table.drawRow(page, row, x, y, heights, i, len(heights), cellStructure)
		}
		y += heights[i]
	}
	if page != nil && !first && table.numOfHeaderRows > 0 {
		page.AddEMC()
	}
	if page != nil {
		table.headerDrawn = true
	}
	return [2]float32{x, y}
}

// drawRow draws the cells of the row. In a PDF/UA document the row is a TR
// element and each cell a TH or TD element, which holds what the cell draws;
// a row that goes on with the wrapped text of the row above adds to its
// elements. With no cell structure the row is not tagged, as it is an artifact.
// A cell that spans rows is drawn down to the last of them before the row at
// pageEnd, which is on the next page.
func (table *Table) drawRow(page *Page, row []*Cell, x, y float32, heights []float32,
	rowIndex, pageEnd int, cellStructure structelem.StructElem) {
	parent := page.structParent
	tagged := table.structElement != nil && cellStructure != ""
	continued := (row[0].properties & cellContinued) != 0
	var rowElement *structElement
	if tagged && !continued && !allCovered(row) {
		rowElement = page.addStructElement(table.structElement, structelem.TR, "")
		if len(table.cellElements) != len(row) {
			table.cellElements = make([]*structElement, len(row))
		}
	}
	for i := 0; i < len(row); {
		cell := row[i]
		colspan := colSpanIn(row, i)
		covered := (cell.properties & cellCovered) != 0
		if tagged && !covered {
			if !continued {
				table.cellElements[i] = page.addStructElement(rowElement, cellStructure,
					cellAttributes(cellStructure, colspan, table.tableRowsSpanned(rowIndex, cell.rowsSpanned)))
			}
			page.structParent = nil
			if i < len(table.cellElements) {
				page.structParent = table.cellElements[i]
			}
		}
		w := float32(0.0)
		for j := 0; j < colspan; j++ {
			w += row[i].GetWidth()
			i++
		}
		if !covered {
			// A cell that spans rows is as tall as all the rows it covers
			// on this page.
			cellHeight := float32(0.0)
			end := min(rowIndex+cell.rowsSpanned, len(heights), max(pageEnd, rowIndex+1))
			for r := rowIndex; r < end; r++ {
				cellHeight += heights[r]
			}
			page.SetBrushColor(cell.textColor)
			// A row of the body that is striped colors the cells that have
			// no background of their own, while they are drawn.
			stripe := rowIndex < len(table.striped) && table.striped[rowIndex] &&
				cell.backgroundColor == color.Transparent
			if stripe {
				cell.backgroundColor = table.alternateRowColor
			}
			var restore func()
			if tagged && cell.hasText {
				restore = table.cellParagraph(page, rowIndex, i-colspan, continued)
			}
			closes := table.closesPage(cell, rowIndex, i-colspan, end, pageEnd)
			if closes {
				cell.properties |= border.Bottom
			}
			cell.drawOn(page, x, y, w, cellHeight)
			if closes {
				cell.properties &^= border.Bottom
			}
			if restore != nil {
				restore()
			}
			if stripe {
				cell.backgroundColor = color.Transparent
			}
		}
		x += w
	}
	page.structParent = parent
}

// closesPage returns true when the cell at the row and column, drawn down to
// the row before end, is drawn with a line under it, which it does not have,
// as the last of the rows of a page the table goes on from: when the cell has
// lines, as a header row's line is drawn, and is not in the wrapped text of a
// cell that spans rows, which draws the line under the both of them.
func (table *Table) closesPage(cell *Cell, r, column, end, pageEnd int) bool {
	return table.closeAt != -1 && pageEnd == table.closeAt && end == table.closeAt &&
		cell.properties&border.All != 0 &&
		cell.properties&border.Bottom == 0 &&
		table.spanAbove(r, column) == -1
}

// cellParagraph makes the cell's element, its TD or TH, the element of the
// marked content of its text, every line of it, as a BigTable cell holds its
// text: a screen reader reads the cell as one, and the PDF has no P of each
// cell, which was a third of a large tagged table (7 December 2026). The
// lines of a wrapped cell were each a P of their own before 5 October 2026
// (the review of PDFjet Forms), and then one P. An element is of one page,
// so the lines that go on to the next page are a P of the cell there. It
// returns what puts the page back.
func (table *Table) cellParagraph(page *Page, r, i int, continued bool) func() {
	if len(table.cellParagraphs) != len(table.tableData[r]) {
		table.cellParagraphs = make([]*structElement, len(table.tableData[r]))
		table.cellParagraphPages = make([]*Page, len(table.tableData[r]))
	}
	element := table.cellParagraphs[i]
	if !continued || element == nil || table.cellParagraphPages[i] != page {
		if !continued && i < len(table.cellElements) {
			element = table.cellElements[i]
		} else {
			element = page.addStructElement(page.structParent, structelem.P, "")
		}
		table.cellParagraphs[i] = element
		table.cellParagraphPages[i] = page
	}
	if element == nil {
		return nil
	}
	mcidParent := page.mcidParent
	page.mcidParent = element
	return func() { page.mcidParent = mcidParent }
}

// tableRowsSpanned returns the number of rows of the table, its TR elements,
// that a cell spanning count rows of the drawing from the row covers: the
// rows of the wrapped text of a row are not rows of the table, and neither is
// a row every cell of which a cell above it covers.
func (table *Table) tableRowsSpanned(r, count int) int {
	if count < 2 {
		return count
	}
	rows := 0
	for s := r; s < r+count && s < len(table.tableData); s++ {
		if !table.isContinuation(s) && !allCovered(table.tableData[s]) {
			rows++
		}
	}
	return rows
}

// cellAttributes returns the attributes of a table cell element: the scope of
// a header cell and the number of columns a cell spans, or "" when it has
// neither.
func cellAttributes(cellStructure structelem.StructElem, colspan, rowspan int) string {
	spans := ""
	if colspan > 1 {
		spans += " /ColSpan " + strconv.Itoa(colspan)
	}
	if rowspan > 1 {
		spans += " /RowSpan " + strconv.Itoa(rowspan)
	}
	if cellStructure == structelem.TH {
		return "<</O /Table /Scope /Column" + spans + ">>"
	}
	if spans != "" {
		return "<</O /Table" + spans + ">>"
	}
	return ""
}

// allCovered is true when every cell of the row is one that a cell above it
// spans over, so the row holds no cell of its own and is not a row of the
// table.
func allCovered(row []*Cell) bool {
	for _, cell := range row {
		if (cell.properties & cellCovered) == 0 {
			return false
		}
	}
	return len(row) > 0
}

// drawTableRows draws the rows from the next row to draw, as many as fit on
// the page, and the footer rows under them. With no page it measures them all
// and leaves the next row to draw as it is.
func (table *Table) drawTableRows(page *Page, xy [2]float32) [2]float32 {
	x := xy[0]
	y := xy[1]
	footer := table.footerStart()
	done := table.rendered == -1
	first := table.rendered
	if done {
		first = footer
	}
	heights := table.heights
	// Where the rows start on the next pages, under the header rows.
	top := table.y1
	if table.repeatsHeaderOn(page) {
		top += table.headerHeight()
	}
	// Where the rows end on a page, over the footer rows.
	bottom := float32(0.0)
	if page != nil {
		bottom = page.height - table.bottomMargin
	}
	for r := footer; r < len(table.tableData); r++ {
		bottom -= heights[r]
	}
	// The rows of the page are found before any of them is drawn, so that a
	// cell that spans rows past the end of the page is drawn down to the last
	// row of the page, and goes on at the top of the next.
	end := footer
	more := false
	if page != nil {
		end, more = table.rowsOnPage(first, footer, y, top, bottom)
		// The rows of a page that the table goes on from are closed with a
		// line under them, as the end of the table is, the line the first
		// row of the next page draws over itself: the grid was open at the
		// bottom of every page but the last. A footer row draws that line
		// itself.
		table.closeAt = -1
		if more && footer == len(table.tableData) && table.endsWithLine() {
			table.closeAt = end
		}
		table.drawSpansFromAbove(page, x, y, first, end)
	}
	for r := first; r < end; r++ {
		if page != nil {
			if y+heights[r] > page.height {
				// The first row of the first page, which starts lower than the next
				// pages do, under a first-page top margin, goes on the next page when it
				// fits there: it was refused, though the next page had room for it
				// (review of 17 October 2026).
				if r == first && y > top && top+heights[r] <= page.height {
					end = r
					more = true
					break
				}
				// A row of a cell drawn whole, such as a TextBlock or an
				// image, is taller than a page: drawn, it ran off the page,
				// and what did not fit was lost with no error (issue #4,
				// 15 October 2026). A row that only reaches into the bottom
				// margin is drawn, as before.
				page.pdf.fail(fmt.Sprintf("The row at index %d of the table is %.0f points tall, "+
					"and runs off the page, which has %.0f points for it: a cell with a TextBlock, "+
					"an image or another drawable is drawn whole and cannot be split across pages. "+
					"Put the text in a text cell, which is split across pages, or make the cell smaller.",
					r, heights[r], page.height-table.bottomMargin-top))
				table.rendered = -1 // Nothing more is drawn, and no more pages are asked for
				table.closeAt = -1
				return [2]float32{x, y}
			}
			table.drawRow(page, table.tableData[r], x, y, heights, r, end, structelem.TD)
		}
		y += heights[r]
	}
	table.closeAt = -1
	if more {
		table.rendered = end
		table.setFooterSums(first, end)
		return [2]float32{x, table.drawFooterRows(page, x, y, heights, false)}
	}
	if !done {
		// The rows of the table are all drawn, and the footer rows end it.
		table.setFooterSums(first, footer)
		y = table.drawFooterRows(page, x, y, heights, true)
	}
	if page != nil {
		table.rendered = -1 // We are done!
	}
	return [2]float32{x, y}
}

// rowsOnPage returns the row after the rows from index that go on the page,
// where they start at y and end at bottom, and true when rows before the
// footer are left for the next page, where they start at top.
func (table *Table) rowsOnPage(index, footer int, y, top, bottom float32) (int, bool) {
	first := index
	heights := table.heights
	// The rows before the first of these are not kept with the next row, the
	// lines of the rows before the second are cut where the page ends, as
	// rows of their own, and so are the rows that a cell spans before the
	// third.
	cutRowsUntil := -1
	cutLinesUntil := -1
	cutSpansUntil := -1
	for index < footer {
		// The rows a cell spans, the lines a row wraps into and the rows kept
		// with the next one are drawn together, so that a page break never
		// cuts one of them in two. The footer rows are not in them.
		keepSpans := index >= cutSpansUntil
		keepLines := keepSpans && index >= cutLinesUntil
		keepRows := keepLines && index >= cutRowsUntil
		end := min(table.rowGroupEnd(index, keepSpans, keepLines, keepRows), footer)
		groupHeight := float32(0.0)
		for r := index; r < end; r++ {
			groupHeight += heights[r]
		}
		if (y + groupHeight) > bottom {
			if keepSpans && groupHeight > bottom-top {
				// Rows that would not fit the next page either are drawn
				// from here: first each on its own, then, for a row that is
				// taller than a page, each line on its own, and then, for a
				// cell that spans rows taller than a page, each of the rows,
				// the cell being drawn on each page over the rows it covers
				// there. They are cut where the page ends.
				if keepRows {
					cutRowsUntil = end
				} else if keepLines {
					cutLinesUntil = end
				} else {
					cutSpansUntil = end
				}
				continue
			}
			// Rows that do not fit go on the next page, where they fit, even
			// the first rows of this one, which starts lower than the next
			// when there is something above the table. Only a line taller than
			// a page is drawn where it is, as it fits no page, and leaving it
			// for the next page would ask for pages forever.
			if index > first || groupHeight <= bottom-top {
				return index, true
			}
		}
		for r := index; r < end; r++ {
			y += heights[r]
		}
		index = end
	}
	return index, false
}

// drawSpansFromAbove draws, over the first row of a page, the rest of each
// cell of the page before that spans rows down into it: its background and
// its borders, as far as the row at pageEnd, which is on the next page. The
// text of the cell was drawn with the cell on the page before.
func (table *Table) drawSpansFromAbove(page *Page, x, y float32, first, pageEnd int) {
	if first >= pageEnd || first <= table.numOfHeaderRows {
		return // The first page has no page before it.
	}
	row := table.tableData[first]
	continued := table.isContinuation(first)
	for i := 0; i < len(row); {
		colspan := 1
		w := row[i].GetWidth()
		if continued || row[i].properties&cellCovered != 0 {
			if s := table.spanAbove(first, i); s != -1 {
				cell := table.tableData[s][i]
				colspan = colSpanIn(table.tableData[s], i)
				w = 0
				for j := i; j < i+colspan; j++ {
					w += row[j].GetWidth()
				}
				h := float32(0.0)
				for r := first; r < min(s+cell.rowsSpanned, pageEnd); r++ {
					h += table.heights[r]
				}
				if cell.backgroundColor != color.Transparent {
					cell.drawBackground(page, x, y, w, h)
				}
				// A span that goes on to the next page as well is closed at
				// the bottom of this one.
				end := min(s+cell.rowsSpanned, pageEnd)
				closes := table.closesPage(cell, s, i, end, pageEnd)
				if closes {
					cell.properties |= border.Bottom
				}
				cell.drawBorders(page, x, y, w, h)
				if closes {
					cell.properties &^= border.Bottom
				}
			}
		}
		x += w
		i += colspan
	}
}

// spanAbove returns the row of the cell in the column that spans rows down
// over the row, or -1 when there is none: the first cell above the row that
// is neither covered nor in a row of wrapped text.
func (table *Table) spanAbove(r, column int) int {
	for s := r - 1; s >= 0; s-- {
		cell := table.tableData[s][column]
		if cell.properties&cellCovered != 0 || table.isContinuation(s) {
			continue
		}
		if cell.rowsSpanned > r-s {
			return s
		}
		return -1
	}
	return -1
}

// drawFooterRows draws the footer rows at y and returns the y under them. In
// a PDF/UA document they are rows of the table where it ends, and artifacts on
// the pages before.
func (table *Table) drawFooterRows(page *Page, x, y float32, heights []float32, last bool) float32 {
	footer := table.footerStart()
	height := float32(0.0)
	for r := footer; r < len(table.tableData); r++ {
		height += heights[r]
	}
	if table.runsOff(page, "footer", y, height) {
		return y
	}
	artifact := page != nil && !last && footer < len(table.tableData)
	if artifact {
		page.AddArtifactBMC()
	}
	cellStructure := structelem.StructElem("")
	if last {
		cellStructure = structelem.TD
	}
	for r := footer; r < len(table.tableData); r++ {
		if page != nil {
			if r == footer {
				for _, cell := range table.tableData[r] {
					cell.properties |= border.Top
				}
			}
			table.drawRow(page, table.tableData[r], x, y, heights, r, len(heights), cellStructure)
		}
		y += heights[r]
	}
	if artifact {
		page.AddEMC()
	}
	return y
}

// runsOff tells if the header or footer rows of the height, drawn at y, run
// off the page, which fails the document as a row of the body that does: what
// did not fit was lost with no error, a page total among it (the review of 30
// October 2026). Rows that only reach into the bottom margin are drawn, as
// those of the body are.
func (table *Table) runsOff(page *Page, rows string, y, height float32) bool {
	if page == nil || height <= 0.0 || y+height <= page.height {
		return false
	}
	page.pdf.fail(fmt.Sprintf("The %s rows of the table are %.0f points tall, and run off the page, "+
		"which has %.0f points for them. Make them smaller, or give the table more of the page.",
		rows, height, max(page.height-table.bottomMargin-y, 0.0)))
	table.rendered = -1 // Nothing more is drawn, and no more pages are asked for
	return true
}

// applyRowSpans works out what each cell that spans rows covers, after the
// text is wrapped: a row of the table is drawn as one row for each line its
// tallest cell needs, so a cell that spans two rows of the table spans as many
// rows of the drawing as those two were wrapped into. The cells the span
// covers are marked, and draw nothing.
// getTotalHeight returns the height of the whole table, its rows wrapped as
// DrawOn wraps them, without drawing it: for Markdown, which keeps a table that
// fits on a page whole. The table is left as it was.
func (table *Table) getTotalHeight() float32 {
	data := table.tableData
	header := table.numOfHeaderRows
	footer := table.numOfFooterRows
	done := table.rendered
	defer func() {
		table.tableData = data
		table.numOfHeaderRows = header
		table.numOfFooterRows = footer
		table.rendered = done
	}()
	table.wrapAroundCellText()
	table.applyRowSpans()
	var total float32
	table.wrappedHeaderHeight = 0
	for r, height := range table.getRowHeights() {
		total += height
		if r < table.numOfHeaderRows {
			table.wrappedHeaderHeight += height
		}
	}
	return total
}

func (table *Table) applyRowSpans() {
	for _, row := range table.tableData {
		for _, cell := range row {
			cell.properties &^= cellCovered
			cell.rowsSpanned = 1
		}
	}
	for r := 0; r < len(table.tableData); r++ {
		if table.isContinuation(r) {
			continue // A span starts in a row of the table, not in the wrap of one.
		}
		row := table.tableData[r]
		for i := 0; i < len(row); {
			cell := row[i]
			colspan := colSpanIn(row, i)
			if cell.GetRowSpan() > 1 && (cell.properties&cellCovered) == 0 {
				end := table.rowAfter(r, cell.GetRowSpan())
				ownEnd := table.rowAfter(r, 1)
				cell.rowsSpanned = end - r
				// The rows the wrapped text of this cell takes keep their text
				// and lose the border that would cross the cell.
				for r2 := r + 1; r2 < ownEnd; r2++ {
					table.setSpanned(r2, i, colspan, false)
				}
				for r2 := ownEnd; r2 < end; r2++ {
					table.setSpanned(r2, i, colspan, true)
				}
			}
			i += colspan
		}
	}
}

// setSpanned marks the columns of the row that a span covers: a covered cell
// draws nothing, and a row of the wrapped text of the spanning cell keeps its
// text without the border under it.
func (table *Table) setSpanned(r, column, colspan int, covered bool) {
	row := table.tableData[r]
	for i := 0; i < len(row); {
		cell := row[i]
		if i >= column && i < column+colspan {
			if covered {
				cell.properties |= cellCovered
			} else {
				cell.properties &^= border.Bottom
			}
		}
		i += colSpanIn(row, i)
	}
}

// rowAfter returns the index of the row after the count rows of the table that
// start at r, counting the rows the wrapped text of each of them takes.
func (table *Table) rowAfter(r, count int) int {
	index := r
	for i := 0; i < count && index < len(table.tableData); i++ {
		index++
		for index < len(table.tableData) && table.isContinuation(index) {
			index++
		}
	}
	return index
}

// isContinuation is true when the row holds the wrapped text of the row above it.
func (table *Table) isContinuation(r int) bool {
	row := table.tableData[r]
	return len(row) > 0 && (row[0].properties&cellContinued) != 0
}

// isKeptWithNext is true when the row, or the row whose wrapped text it holds,
// is kept with the next row.
func (table *Table) isKeptWithNext(r int) bool {
	row := table.tableData[r]
	return len(row) > 0 && (row[0].properties&cellKeptWithNext) != 0
}

// getRowHeights returns the height of each row of the table as it is drawn. A
// cell that spans rows is not what makes its first row tall; the rows it
// covers hold it together, and the last of them grows when they do not.
func (table *Table) getRowHeights() []float32 {
	heights := make([]float32, len(table.tableData))
	for r, row := range table.tableData {
		heights[r] = table.getMaxCellHeight(row)
	}
	for r, row := range table.tableData {
		for i, cell := range row {
			if cell.rowsSpanned < 2 {
				continue
			}
			end := r + cell.rowsSpanned
			if end > len(table.tableData) {
				end = len(table.tableData)
			}
			have := float32(0.0)
			for r2 := r; r2 < end; r2++ {
				have += heights[r2]
			}
			needed := cell.GetHeight(getTotalWidth(row, i))
			if needed > have && end > r {
				heights[end-1] += needed - have
			}
		}
	}
	return heights
}

// rowGroupEnd returns the row after the rows that a page break keeps on one
// page: with keepSpans those that a span holds together, with keepLines the
// lines the last of them wraps into, and with keepRows the rows that the last
// of them is kept with.
func (table *Table) rowGroupEnd(index int, keepSpans, keepLines, keepRows bool) int {
	end := index + 1
	for r := index; r < end && r < len(table.tableData); r++ {
		for _, cell := range table.tableData[r] {
			if keepSpans && r+cell.rowsSpanned > end {
				end = r + cell.rowsSpanned
			}
		}
		if r+1 == end && end < len(table.tableData) {
			if keepLines && table.isContinuation(end) {
				end++
			} else if keepRows && table.isKeptWithNext(r) {
				end++
			}
		}
	}
	if end > len(table.tableData) {
		end = len(table.tableData)
	}
	return end
}

func (table *Table) getMaxCellHeight(row []*Cell) float32 {
	var maxCellHeight float32 = 0.0
	var spanned float32 = 0.0
	for i, cell := range row {
		if (cell.properties & cellCovered) != 0 {
			continue // A cell the one above it draws over.
		}
		cellHeight := cell.GetHeight(getTotalWidth(row, i))
		if cell.rowsSpanned > 1 {
			// A cell that spans rows is as tall as all of them together, which
			// getRowHeights shares out; it is the height of the row only when
			// nothing else is in it.
			if h := cellHeight / float32(cell.rowsSpanned); h > spanned {
				spanned = h
			}
			continue
		}
		if cellHeight > maxCellHeight {
			maxCellHeight = cellHeight
		}
	}
	if maxCellHeight > 0.0 {
		return maxCellHeight
	}
	return spanned
}

// hasMoreData returns true if the table contains more data that needs to be drawn on a page.
func (table *Table) hasMoreData() bool {
	return table.rendered != -1
}

// GetWidth returns the width of the table when drawn on a page.
// Returns the width of the table.
func (table *Table) GetWidth() float32 {
	var tableWidth float32
	if len(table.tableData) > 0 {
		for _, cell := range table.tableData[0] {
			tableWidth += cell.GetWidth()
		}
	}
	return tableWidth
}

// GetRowsRendered returns the number of rows below the header rows that are
// drawn so far, counting each line of wrapped cell text as a row, or -1 when
// all rows are drawn.
func (table *Table) GetRowsRendered() int {
	if table.rendered != -1 {
		return table.rendered - table.numOfHeaderRows
	}
	return -1
}

// SetJoinedBorders sets whether the borders of the cells are joined into
// continuous lines, which they are by default: the borders that touch, on the
// same row or column and of the same color and width, are one line across or
// down the table, and the PDF is smaller. With false each cell strokes its own
// borders, one short line for each side. The page looks the same either way,
// and each cell keeps its own borders, sides, color and width.
func (table *Table) SetJoinedBorders(joined bool) *Table {
	table.separateBorders = !joined
	return table
}

// SetCellBorders sets all table cells borders to false or true.
func (table *Table) SetCellBorders(borders bool) *Table {
	for _, row := range table.tableData {
		for _, cell := range row {
			cell.SetBorders(borders)
		}
	}
	return table
}

// SetCellBorderColor sets the color of the cell border lines.
//   - color: the color of the cell border lines.
//
// color.Transparent leaves it unchanged.
func (table *Table) SetCellBorderColor(c int32) *Table {
	if c == color.Transparent {
		return table
	}
	for _, row := range table.tableData {
		for _, cell := range row {
			cell.SetBorderColor(c)
		}
	}
	return table
}

// SetCellBorderColorRGB sets the color of the cell border lines from red,
// green and blue values.
func (table *Table) SetCellBorderColorRGB(rgbColor [3]float32) *Table {
	for _, row := range table.tableData {
		for _, cell := range row {
			cell.SetBorderColorRGB(rgbColor)
		}
	}
	return table
}

// SetCellBorderWidth sets the width of the cell border lines.
//   - width: the width of the border lines.
func (table *Table) SetCellBorderWidth(width float32) *Table {
	for _, row := range table.tableData {
		for _, cell := range row {
			cell.SetBorderWidth(width)
		}
	}
	return table
}

// SetCellPadding sets the padding of every cell of the table, as
// SetCellBorders sets their borders: side at the left and the right of the
// text, vertical over and under it, in points. A table whose cells have
// borders reads better with more than NewCell's 2 points on every side,
// such as 4 at the sides and 3 over and under. A cell set afterwards keeps
// its own padding, and the rows a wrapped cell adds under it have the side
// padding of the cell, none over them and NewCell's under them, as with
// Cell's SetPadding.
//   - side: the padding at the left and the right of each cell.
//   - vertical: the padding over and under the text of each cell.
func (table *Table) SetCellPadding(side, vertical float32) *Table {
	for _, row := range table.tableData {
		for _, cell := range row {
			cell.SetLeftPadding(side)
			cell.SetRightPadding(side)
			cell.SetTopPadding(vertical)
			cell.SetBottomPadding(vertical)
		}
	}
	return table
}

// Sets the right border on all cells in the last column.
func (table *Table) setRightBorderOnLastColumn() {
	for _, row := range table.tableData {
		if len(row) > 0 && row[0].properties&border.Left == 0 {
			return
		}
	}
	// Only run this code if all the cells in the first column have left border.
	for _, row := range table.tableData {
		var cell *Cell
		var i = 0
		for i < len(row) {
			cell = row[i]
			i += colSpanIn(row, i)
		}
		if cell != nil {
			cell.properties |= border.Right
		}
	}
}

// endsWithLine returns true when the table ends with a line under its last
// row: when all the cells in its first row have top border.
func (table *Table) endsWithLine() bool {
	if len(table.tableData) == 0 {
		return false
	}
	for _, cell := range table.tableData[0] {
		if cell.properties&border.Top == 0 {
			return false
		}
	}
	return true
}

// Sets the bottom border on all cells in the last row.
func (table *Table) setBottomBorderOnLastRow() {
	// Only run this code if all the cells in the first row have top border.
	if !table.endsWithLine() {
		return
	}
	lastRow := table.tableData[len(table.tableData)-1]
	for _, cell := range lastRow {
		cell.properties |= border.Bottom
	}
}

// AutoAdjustColumnWidths adjusts the widths of all columns so that they are just wide enough to
// hold the text without truncation.
func (table *Table) AutoAdjustColumnWidths() *Table {
	if len(table.tableData) == 0 {
		return table
	}
	// As many widths as the longest row has cells, as a row may be longer
	// than the first (review of 11 October 2026, #17)
	columns := 0
	for _, row := range table.tableData {
		columns = max(columns, len(row))
	}
	maxColWidths := make([]float32, columns)
	for _, row := range table.tableData {
		for i := 0; i < len(row); i++ {
			cell := row[i]
			if cell.GetColSpan() == 1 {
				if textBlock := cell.GetTextBlock(); textBlock != nil {
					tokens := splitOnWhitespace(textBlock.textContent)
					for _, token := range tokens {
						tokenWidth := textBlock.font.StringWidthUsingFallbackFont(
							textBlock.fallbackFont, textBlock.font.size, token)
						tokenWidth += cell.paddingAt(cellLeftPadding) + cell.paddingAt(cellRightPadding)
						if tokenWidth > maxColWidths[i] {
							maxColWidths[i] = tokenWidth
						}
					}
				} else if cell.drawable != nil {
					drawableWidth := measureDrawable(cell.drawable)[0] + cell.paddingAt(cellLeftPadding) +
						cell.paddingAt(cellRightPadding)
					if drawableWidth > maxColWidths[i] {
						maxColWidths[i] = drawableWidth
					}
				} else if cell.hasText {
					var textWidth float32
					if cell.properties&cellLineBreaks != 0 {
						// As wide as its widest line
						for _, line := range strings.Split(cell.text, "\n") {
							textWidth = max(textWidth,
								cell.font.StringWidthUsingFallbackFont(cell.fallbackFont, cell.fontSize, line))
						}
					} else {
						textWidth = cell.font.StringWidthUsingFallbackFont(cell.fallbackFont, cell.fontSize, cell.text)
					}
					textWidth += cell.paddingAt(cellLeftPadding) + cell.paddingAt(cellRightPadding)
					if textWidth > maxColWidths[i] {
						maxColWidths[i] = textWidth
					}
				}
			}
		}
	}
	for _, row := range table.tableData {
		for i, cell := range row {
			cell.SetWidth(maxColWidths[i])
		}
	}
	return table
}

// colSpanIn returns the number of columns the cell of the row at the index
// spans: at least its own, and no more than the row has from it.
func colSpanIn(row []*Cell, index int) int {
	return max(1, min(row[index].GetColSpan(), len(row)-index))
}

func getTotalWidth(row []*Cell, index int) float32 {
	cell := row[index]
	colspan := colSpanIn(row, index)
	cellWidth := float32(0.0)
	for i := 0; i < colspan; i++ {
		cellWidth += row[index+i].GetWidth()
	}
	cellWidth -= cell.paddingAt(cellLeftPadding) + row[index+(colspan-1)].paddingAt(cellRightPadding)
	return cellWidth
}

// wrapAroundCellText wraps around the text in all cells so it fits the column width.
// This method should be called after all calls to setColumnWidth and autoAdjustColumnWidths.
func (table *Table) wrapAroundCellText() {
	tableData2 := make([][]*Cell, 0)
	lines := make([][]string, 0)
	numOfHeaderRows2 := 0
	// The footer rows are the rows of the wrap of the rows they were.
	footer := len(table.tableData)
	if table.numOfFooterRows > 0 {
		footer = table.footerStart()
	}
	footer2 := 0
	for r, row := range table.tableData {
		first := len(tableData2)
		if r == footer {
			footer2 = first
		}
		// A copy of the row, as its cells are given the lines of their text:
		// the caller's cells kept their first line, and a table made again of
		// them lost the rest (review of 11 October 2026, #12)
		copied := make([]*Cell, len(row))
		for k, cell := range row {
			if cell != nil {
				clone := *cell
				copied[k] = &clone
			}
		}
		row = copied
		tableData2 = append(tableData2, row)
		// Every cell of the row is wrapped once, here. The lines it needs are
		// what the cells stacked below it get, and the most lines any cell of
		// the row needs is how many rows to stack. The rows added below a
		// header row are header rows too.
		lines = lines[:0]
		maxNumVerCells := 1
		for i := 0; i < len(row); i++ {
			var cellLines []string
			// A cell that draws a line of text of its own draws no cell text,
			// so there is nothing to wrap, and a cell that shows a sum is not
			// wrapped either, as its text is the sum of each page.
			_, hasLine := row[i].drawable.(BaselineDrawable)
			if row[i].hasText && !hasLine && row[i].properties&cellSumBits == 0 {
				cellLines = wrapCellText(row, i)
				if len(cellLines) > maxNumVerCells {
					maxNumVerCells = len(cellLines)
				}
			}
			lines = append(lines, cellLines)
		}
		// A cell whose text wraps is one cell drawn as the rows its lines
		// take, so the border under it belongs under the last of them and not
		// under every line of it. A cell that spans rows is drawn over all of
		// them at once and so draws its own bottom border under the whole of
		// it; applyRowSpans clears the rows of its wrap.
		bottomBorder := make([]bool, len(row))
		for i, cell := range row {
			bottomBorder[i] = maxNumVerCells > 1 && cell.GetRowSpan() == 1 &&
				cell.GetBorder(border.Bottom)
			if bottomBorder[i] {
				cell.SetBorder(border.Bottom, false)
			}
		}
		// The lines of a wrapped cell are as far apart as the rows of the wrap
		// are, NewCell's bottom padding, and the bottom padding of the cell is
		// under its last line, so that a table of more padding, as
		// SetCellPadding gives, has its lines evenly apart (the review of
		// 9 October 2026: the padding was between the first two lines).
		bottomPadding := make([]float32, len(row))
		if maxNumVerCells > 1 {
			for j, cell := range row {
				bottomPadding[j] = cell.GetBottomPadding()
				cell.SetBottomPadding(2.0) // NewCell's, which the rows of the wrap have
			}
		}
		for i := 1; i < maxNumVerCells; i++ {
			row2 := make([]*Cell, 0)
			for j, cell := range row {
				cell2 := NewCell(cell.GetFont(), "")
				cell2.hasText = false // Java's new Cell(font) has no text
				cell2.SetFallbackFont(cell.GetFallbackFont())
				cell2.SetFontSize(cell.fontSize)
				cell2.SetWidth(cell.GetWidth())
				cell2.SetLeftPadding(cell.GetLeftPadding())
				cell2.SetRightPadding(cell.GetRightPadding())
				cell2.backgroundColor = cell.backgroundColor
				cell2.SetBorderWidth(cell.GetBorderWidth())
				cell2.borderColor = cell.borderColor
				cell2.textColor = cell.textColor
				cell2.SetColSpan(cell.GetColSpan())
				cell2.properties = cell.properties
				cell2.SetTextAlignment(cell.GetTextAlignment())
				cell2.SetVerticalAlignment(cell.GetVerticalAlignment())
				cell2.SetTopPadding(0.0)
				if i == maxNumVerCells-1 {
					cell2.SetBottomPadding(bottomPadding[j])
				}
				cell2.properties &= ^border.Top
				cell2.SetBorder(border.Bottom, bottomBorder[j] && i == maxNumVerCells-1)
				cell2.properties |= cellContinued
				cell2.properties &^= cellSumBits
				row2 = append(row2, cell2)
			}
			tableData2 = append(tableData2, row2)
		}
		for j := 0; j < len(row); j++ {
			wholeText := row[j].wholeText
			if wholeText == "" && len(lines[j]) > 1 {
				wholeText = row[j].text
			}
			for n, line := range lines[j] {
				tableData2[first+n][j].SetText(line)
			}
			row[j].wholeText = wholeText
		}
		// The stacked rows are wrapped in their turn, as they were when the
		// rows were all added first and the table wrapped in one pass
		// afterwards: a line that ends in a space loses it here.
		for i := first + 1; i < len(tableData2); i++ {
			row2 := tableData2[i]
			for j := 0; j < len(row2); j++ {
				if row2[j].hasText {
					for n, line := range wrapCellText(row2, j) {
						tableData2[i+n][j].SetText(line)
					}
				}
			}
		}
		if r < table.numOfHeaderRows {
			numOfHeaderRows2 = len(tableData2)
		}
	}
	if table.rendered != -1 {
		table.rendered += numOfHeaderRows2 - table.numOfHeaderRows
	}
	table.numOfHeaderRows = numOfHeaderRows2
	if footer < len(table.tableData) {
		table.numOfFooterRows = len(tableData2) - footer2
	}
	table.tableData = tableData2
}

// Text fits the width of a column when it is no more than this much wider:
// AutoAdjustColumnWidths makes a column as wide as its text and its padding,
// and that width less the padding can come out a little less than the width
// of the text in floating point.
const fitTolerance = 0.01

// wrapCellText returns the lines the text of the cell needs to fit the width
// of its column. A token wider than the column starts a line of its own and is
// broken between two of its characters: after the words before it, or the
// end of another such token, it was "listic e" (5 October 2026).
func wrapCellText(row []*Cell, index int) []string {
	cell := row[index]
	cellWidth := getTotalWidth(row, index) + fitTolerance
	if cell.properties&cellLineBreaks != 0 && strings.IndexByte(cell.text, '\n') >= 0 {
		// Each line of the text wrapped on its own
		lines := make([]string, 0)
		for _, line := range strings.Split(cell.text, "\n") {
			lines = append(lines, wrapText(cell, line, cellWidth)...)
		}
		return lines
	}
	return wrapText(cell, cell.text, cellWidth)
}

// wrapText returns the lines of the text of the cell, wrapped at the width.
func wrapText(cell *Cell, text string, cellWidth float32) []string {
	lines := make([]string, 0, 1)
	var buf strings.Builder
	width := func(text string) float32 {
		return cell.font.StringWidthUsingFallbackFont(cell.fallbackFont, cell.fontSize, text)
	}
	for _, token := range splitOnWhitespace(text) {
		for {
			joined := token
			if buf.Len() > 0 {
				joined = buf.String() + " " + token
			}
			if !widerThan(joined, cellWidth, width) {
				buf.Reset()
				buf.WriteString(joined)
				break
			}
			// The token is broken at a soft hyphen, the line ending with a
			// hyphen, as far along as fits (review of 11 October 2026, #21)
			line := buf.String()
			if line != "" {
				line += " "
			}
			if head, rest, ok := softHyphenBreak(token, cellWidth, func(head string) float32 {
				return width(line + head)
			}); ok {
				lines = append(lines, line+head)
				buf.Reset()
				token = rest
				continue
			}
			if buf.Len() > 0 {
				lines = append(lines, trimSpace(buf.String()))
				buf.Reset()
				continue
			}
			// A token wider than the column starts a line of its own and is
			// broken between its characters, the line as long as fits, with
			// at least one character, even one wider than the column. The
			// rest is broken again, at a soft hyphen if one fits: "1234<SHY>
			// 5678" was 123 / 4<SHY>56 / 78, where TextBlock and TextFrame
			// draw 123 / 4- / 567 / 8 (review of 12 October 2026, T4).
			end := 0
			for i := range token {
				// The bytes of the character in the text: RuneLen of the
				// U+FFFD that range gives for an invalid byte is 3, where the
				// byte is 1, and the slice ran past the text (review of 17
				// October 2026)
				_, size := utf8.DecodeRuneInString(token[i:])
				next := i + size
				if end > 0 && width(token[:next]) > cellWidth {
					break
				}
				end = next
			}
			if end == len(token) {
				buf.WriteString(token) // A character wider than the column
				break
			}
			lines = append(lines, trimSpace(token[:end]))
			token = token[end:]
		}
	}
	return append(lines, trimSpace(buf.String()))
}

// widerThan returns true when the text is wider than the width. A start of the
// text wider than the width, found by doubling, is looked at first, so that a
// token broken into thousands of lines is not measured whole for each: the
// time grew with the square of its length.
func widerThan(text string, width float32, measure func(string) float32) bool {
	for n := 64; n < len(text); n *= 2 {
		cut := n
		for cut < len(text) && !utf8.RuneStart(text[cut]) {
			cut++
		}
		if measure(text[:cut]) > width {
			return true
		}
	}
	return measure(text) > width
}

// getNumVerCells returns the number of vertically stacked cells that the
// wrapped text of the cell needs.
func getNumVerCells(row []*Cell, index int) int {
	if !row[index].hasText {
		return 1
	}
	return len(wrapCellText(row, index))
}

// getDelimiter returns the delimiter of the line: the commonest of a comma, a
// pipe and a tab. The ones inside a quoted field are not counted, or a file
// whose values hold commas could be split on the wrong character altogether.
func getDelimiter(str string) string {
	comma := 0
	pipe := 0
	tab := 0
	quoted := false
	for _, ch := range str {
		if ch == '"' {
			quoted = !quoted
			continue
		}
		if quoted {
			continue
		}
		switch ch {
		case ',':
			comma++
		case '|':
			pipe++
		case '\t':
			tab++
		}
	}
	if comma >= pipe {
		if comma >= tab {
			return ","
		}
		return "\t"
	} else {
		if pipe >= tab {
			return "|"
		}
		return "\t"
	}
}

func (table *Table) contains(visible []int, index int) bool {
	for _, i := range visible {
		if i == index {
			return true
		}
	}
	return false
}

// noVisibleColumn is the message of SetVisibleColumns with no column, which
// left rows of no cells, the same in the four ports.
const noVisibleColumn = "The table has no visible column: name at least one."

// SetVisibleColumns keeps only the columns with the specified indexes.
func (table *Table) SetVisibleColumns(visible ...int) *Table {
	if len(table.tableData) == 0 {
		return table
	}
	if len(visible) == 0 {
		table.refuse(noVisibleColumn)
		return table
	}
	columns := 0
	for _, row := range table.tableData {
		columns = max(columns, len(row))
	}
	for _, index := range visible {
		if index < 0 || index >= columns {
			return table.noIndex(index)
		}
	}
	list := make([][]*Cell, 0)
	for _, row := range table.tableData {
		row2 := make([]*Cell, 0)
		for i := 0; i < len(row); i++ {
			if table.contains(visible, i) {
				row2 = append(row2, row[i])
			}
		}
		list = append(list, row2)
	}
	table.tableData = list
	return table
}

// SetFirstPageTopMargin sets the top margin on the first page when the table spans several pages.
func (table *Table) SetFirstPageTopMargin(firstPageTopMargin float32) *Table {
	table.firstPageTopMargin = firstPageTopMargin
	return table
}
