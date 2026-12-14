/*
 * Table.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Globalization;
using System.Collections.Generic;
using System.IO;
using System.Text;

namespace PDFjet.NET {
/// <summary>
/// Used to create table objects and draw them on a page. A Table is for cells
/// that need more than a line of text: text that wraps, an image, a barcode or a
/// chart in a cell, cells that span columns or rows, page totals, a style for
/// each cell. For a long table of plain one-line rows, BigTable is faster and
/// keeps its memory flat.
///
/// Please see Example_20.
/// </summary>
public class Table : IDrawable {
    private List<List<Cell>> tableData;
    private int numOfHeaderRows = 1;
    private int numOfFooterRows = 0;
    // The index of the next row to draw, or -1 when all rows are drawn.
    private int rendered = 1;
    // True once the header rows are drawn: they are TH cells the first time,
    // even when no row of the body fits under them on that page.
    private bool headerDrawn = false;
    // True when each cell strokes its own borders, as SetJoinedBorders(false)
    // asks, rather than the table joining them into continuous lines.
    private bool separateBorders = false;
    private float x1;
    private float y1;
    private float firstPageTopMargin;
    private float bottomMargin;
    // The Table element of a PDF/UA document, while the table is drawn, and
    // the TH or TD elements of the last row, by column, that the rows with
    // the next lines of its wrapped text add to.
    private StructElement structElement;
    private StructElement[] cellElements;
    // The P of the text of a cell that wraps, by column, and the page it is
    // on, that the lines after its first on the page add to, so that the cell
    // is one paragraph to a screen reader and not one a line
    private StructElement[] cellParagraphs;
    private Page[] cellParagraphPages;
    // The height of each row as it is drawn, measured once for each DrawOn,
    // after the text is wrapped and the spans are worked out, rather than
    // for each page: a table of 2,546 pages measured its 124,716 rows on
    // every one of them.
    private float[] heights;
    // The color of every other row of the body, as a 0xRRGGBB value, or
    // Cell.NO_COLOR; and the rows it colors, found where the heights are.
    private int alternateRowColor = Cell.NO_COLOR;
    private bool[] striped;
    // The width SetWidth gives the table, or 0, and the percentages of it that
    // SetColumnWidthsInPercent gives the columns, or null.
    private float tableWidth;
    private float[] columnPercents;
    // The numbers of the columns that SetPageSum, SetRunningSum and
    // SetBroughtForwardSum add up, read once for each DrawOn by column and
    // decimals, or null when the table is not being drawn: they were read
    // again for every page, which took 33 seconds for 40,000 rows.
    private Dictionary<long, ColumnSums> columnSums;
    // The height of the header rows, wrapped, that GetTotalHeight measures.
    internal float wrappedHeaderHeight;
    // The row the page being drawn breaks before, when the rows on it are
    // closed with a line under them, or -1.
    private int closeAt = -1;

    // The number of each row of a column, in units of the decimals, and their
    // sums from the first row to each row.
    private sealed class ColumnSums {
        internal long[] values;
        internal long[] sums;       // The sum of the values before each row, and of them all
        // Whether no sum of values can have more than 18 digits, which the sum
        // of their magnitudes does not: the sum of the rows between two is
        // then the difference of the sums up to them.
        internal bool exact;
    }

    /// <summary>
    /// Create a table object.
    /// </summary>
    public Table() {
        tableData = new List<List<Cell>>();
    }

    /// <summary>
    /// Creates a table from a text file with comma, pipe or tab separated values.
    /// The first line is the header row and uses f1; the other lines use f2.
    /// Every row gets as many cells as the first line has fields. A quoted field is read as
    /// RFC 4180 reads it, and a line break inside one goes on to the next line of the file and
    /// is drawn as a space.
    /// </summary>
    /// <param name="f1">the font for the header row.</param>
    /// <param name="f2">the font for the other rows.</param>
    /// <param name="fileName">the file name.</param>
    public Table(Font f1, Font f2, String fileName) {
        tableData = new List<List<Cell>>();
        // UTF-8 only, as in the other ports: the reader does not look for UTF-16
        // and UTF-32 byte order marks, and keeps a UTF-8 one.
        using (StreamReader reader = new StreamReader(fileName, new UTF8Encoding(false), false)) {
            String delimiter = null;
            int numberOfFields = 0;
            int lineNumber = 0;
            String line;
            while ((line = reader.ReadLine()) != null) {
                if (lineNumber == 0) {
                    // A byte order mark at the start of the file is not part of the text.
                    if (line.StartsWith("\uFEFF", StringComparison.Ordinal)) {
                        line = line.Substring(1);
                    }
                    delimiter = GetDelimiter(line);
                }
                List<Cell> row = new List<Cell>();
                // The empty fields at the end of the line are kept, a quoted field
                // holds its delimiters instead of being cut at them, and its line
                // breaks, which go on to the next lines, are spaces.
                String[] fields = Util.ReadRecord(line, reader, delimiter);
                if (lineNumber == 0) {
                    numberOfFields = fields.Length;
                }
                foreach (String field in fields) {
                    if (lineNumber == 0) {
                        row.Add(new Cell(f1, field));
                    } else {
                        row.Add(new Cell(f2, field));
                    }
                }
                if (row.Count > numberOfFields) {
                    List<Cell> row2 = new List<Cell>();
                    for (int i = 0; i < numberOfFields; i++) {
                        row2.Add(row[i]);
                    }
                    tableData.Add(row2);
                } else if (row.Count < numberOfFields) {
                    int diff = numberOfFields - row.Count;
                    for (int i = 0; i < diff; i++) {
                        row.Add(new Cell(f2, ""));
                    }
                    tableData.Add(row);
                } else {
                    tableData.Add(row);
                }
                lineNumber++;
            }
        }
    }

    /// <summary>
    /// Sets the location (x, y) of the top left corner of this table on the page.
    /// </summary>
    /// <param name="x">the x coordinate of the top left point of the table.</param>
    /// <param name="y">the y coordinate of the top left point of the table.</param>
    public Table SetLocation(float x, float y) {
        this.x1 = x;
        this.y1 = y;
        return this;
    }

    IDrawable IDrawable.SetLocation(float x, float y) {
        return SetLocation(x, y);
    }

    /// <summary>
    /// Sets the bottom margin for this table.
    /// </summary>
    /// <param name="bottomMargin">the margin.</param>
    /// <returns>this Table object.</returns>
    public Table SetBottomMargin(float bottomMargin) {
        this.bottomMargin = bottomMargin;
        return this;
    }

    /// <summary>
    /// Sets the table data.
    /// </summary>
    /// <param name="tableData">the table data.</param>
    /// <returns>this Table object.</returns>
    public Table SetTableData(List<List<Cell>> tableData) {
        return SetTableData(tableData, 0);
    }

    /// <summary>
    /// Sets the table data and specifies the number of header rows in this data.
    /// The header rows are drawn again at the top of every page.
    /// </summary>
    /// <param name="tableData">the table data.</param>
    /// <param name="numOfHeaderRows">the number of header rows in this data.</param>
    /// <returns>this Table object.</returns>
    public Table SetTableData(List<List<Cell>> tableData, int numOfHeaderRows) {
        if (numOfHeaderRows < 0) {
            // -1 was the value of a table drawn whole, and nothing was drawn
            throw new ArgumentException("The number of header rows cannot be negative.");
        }
        this.tableData = tableData;
        this.numOfHeaderRows = numOfHeaderRows;
        this.rendered = numOfHeaderRows;
        this.headerDrawn = false;
        AddCellsToCompleteTheGrid();
        if (tableWidth > 0f) {
            // The width and the percentages given before the data: they were
            // lost (the review of 30 October 2026)
            SetWidth(tableWidth);
        }
        return this;
    }

    /// <summary>
    /// Makes the last rows of the table data footer rows, which are drawn again
    /// at the end of the table on every page, under the last row the page
    /// holds, as the header rows are drawn again at the top. A page leaves room
    /// for them. In a PDF/UA document they are rows of the table once, where
    /// the table ends, and artifacts on the other pages.
    /// </summary>
    /// <param name="numOfFooterRows">the number of footer rows at the end of the data.</param>
    /// <returns>this Table object.</returns>
    public Table SetNumberOfFooterRows(int numOfFooterRows) {
        this.numOfFooterRows = Math.Max(0, numOfFooterRows);
        return this;
    }

    // The index of the first footer row, after the header rows and the rows
    // of the table.
    private int FooterStart() {
        return Math.Max(numOfHeaderRows, tableData.Count - numOfFooterRows);
    }

    // Adds empty cells to the rows that are shorter than the first row, or,
    // when the first row is empty, than the first row that is not, in the font
    // of its first cell: an empty row was drawn from its first cell (review of
    // 11 October 2026, #18).
    private void AddCellsToCompleteTheGrid() {
        int first = tableData.FindIndex(row => row.Count > 0);
        if (first == -1) {
            // Rows of no cells are a table of no rows, which draws nothing.
            tableData = new List<List<Cell>>();
            return;
        }
        int numOfColumns = tableData[first].Count;
        Font font = tableData[first][0].font;
        foreach (List<Cell> row in tableData) {
            int diff = numOfColumns - row.Count;
            for (int i = 0; i < diff; i++) {
                row.Add(new Cell(font, ""));
            }
        }
    }

    /// <summary>
    /// Aligns to the right the cells whose text is a number, such as 1,234.50,
    /// (1,234.50), -5 or 1.5E+3. The periods, commas and apostrophes are ignored,
    /// and the number can be in parentheses.
    /// </summary>
    public Table RightAlignNumbers() {
        foreach (List<Cell> row in tableData) {
            foreach (Cell cell in row) {
                if (cell.text != null && IsNumber(cell.text)) {
                    cell.SetTextAlignment(Alignment.RIGHT);
                }
            }
        }
        return this;
    }

    // Returns true if the text, without its periods, commas and apostrophes and
    // the parentheses around it, is an optional sign, ASCII digits and an
    // optional exponent, with optional spaces before and after.
    internal static bool IsNumber(String text) {
        String str = text;
        if (str.Length >= 2 && str[0] == '(' && str[str.Length - 1] == ')') {
            str = str.Substring(1, str.Length - 2);
        }
        StringBuilder buf = new StringBuilder();
        foreach (char ch in str) {
            if (ch != '.' && ch != ',' && ch != '\'') {
                buf.Append(ch);
            }
        }
        String number = Util.Trim(buf.ToString());
        int i = 0;
        if (i < number.Length && (number[i] == '+' || number[i] == '-')) {
            i++;
        }
        int start = i;
        while (i < number.Length && number[i] >= '0' && number[i] <= '9') {
            i++;
        }
        if (i == start) {
            return false;
        }
        if (i < number.Length && (number[i] == 'e' || number[i] == 'E')) {
            i++;
            if (i < number.Length && (number[i] == '+' || number[i] == '-')) {
                i++;
            }
            start = i;
            while (i < number.Length && number[i] >= '0' && number[i] <= '9') {
                i++;
            }
            if (i == start) {
                return false;
            }
        }
        return i == number.Length;
    }

    /// <summary>
    /// Removes the horizontal lines between the rows from index1 to index2.
    /// </summary>
    public Table RemoveLineBetweenRows(int index1, int index2) {
        for (int i = index1; i < index2; i++) {
            List<Cell> row = tableData[i];
            foreach (Cell cell in row) {
                cell.SetBorder(Border.BOTTOM, false);
            }
            row = tableData[i + 1];
            foreach (Cell cell in row) {
                cell.SetBorder(Border.TOP, false);
            }
        }
        return this;
    }

    /// <summary>
    /// Makes the cell of a footer row show the sum of its column over the rows
    /// of each page: the page total. The numbers are read as RightAlignNumbers
    /// reads them, with commas and apostrophes between the thousands and a
    /// period before the decimals, and a cell that has no number is left out.
    /// The sum has the number of decimals, rounded half away from zero, and
    /// commas between the thousands. Until the table is drawn the cell has the
    /// sum of all the rows, so that AutoAdjustColumnWidths leaves room for it;
    /// its text is not wrapped.
    /// </summary>
    /// <param name="row">the index of a footer row, see SetNumberOfFooterRows.</param>
    /// <param name="column">the index of the column.</param>
    /// <param name="decimals">the number of decimals, from 0 to 9.</param>
    /// <returns>this Table object.</returns>
    public Table SetPageSum(int row, int column, int decimals) {
        return SetSum(row, column, decimals, Cell.PAGE_SUM);
    }

    /// <summary>
    /// Makes the cell of a footer row show the sum of its column over all the
    /// rows up to the end of each page: the total carried forward, which is
    /// the total of the table on its last page. The numbers are read and the
    /// sum is written as SetPageSum reads and writes them.
    /// </summary>
    /// <param name="row">the index of a footer row, see SetNumberOfFooterRows.</param>
    /// <param name="column">the index of the column.</param>
    /// <param name="decimals">the number of decimals, from 0 to 9.</param>
    /// <returns>this Table object.</returns>
    public Table SetRunningSum(int row, int column, int decimals) {
        return SetSum(row, column, decimals, Cell.RUNNING_SUM);
    }

    /// <summary>
    /// Makes the cell of a header row show the sum of its column over all the
    /// rows of the pages before: the total brought forward, which the cell that
    /// SetRunningSum marks shows at the end of the page before. A header row
    /// with such a cell is drawn from the second page on, under the header
    /// rows above it, and not on the first page, which has nothing to bring
    /// forward; in a PDF/UA document it is an artifact, as the header rows are
    /// on those pages. The numbers are read and the sum is written as
    /// SetPageSum reads and writes them.
    /// </summary>
    /// <param name="row">the index of a header row, see SetTableData.</param>
    /// <param name="column">the index of the column.</param>
    /// <param name="decimals">the number of decimals, from 0 to 9.</param>
    /// <returns>this Table object.</returns>
    public Table SetBroughtForwardSum(int row, int column, int decimals) {
        return SetSum(row, column, decimals, Cell.BROUGHT_FORWARD_SUM);
    }

    private Table SetSum(int row, int column, int decimals, uint kind) {
        if (row < 0 || row >= tableData.Count || column < 0 || column >= tableData[row].Count) {
            return this;
        }
        int places = Math.Max(0, Math.Min(9, decimals));
        Cell cell = tableData[row][column];
        cell.properties = (cell.properties & ~Cell.SUM_BITS) | kind | ((uint) places << Cell.SUM_DECIMALS);
        int end = (kind == Cell.BROUGHT_FORWARD_SUM) ? FooterStart() : Math.Min(row, FooterStart());
        cell.SetText(FormatSum(SumOf(column, numOfHeaderRows, end, places), places));
        return this;
    }

    // Writes the sums in the cells of the rows from start to stop that
    // SetPageSum, SetRunningSum and SetBroughtForwardSum mark: those of the
    // rows of the page, from first to end, those of all the rows to end, and
    // those of all the rows before first.
    private void SetSums(int start, int stop, int first, int end) {
        for (int r = start; r < stop && r < tableData.Count; r++) {
            List<Cell> row = tableData[r];
            for (int j = 0; j < row.Count; j++) {
                Cell cell = row[j];
                uint kind = cell.properties & Cell.SUM_KIND;
                if (kind != 0) {
                    int places = (int) ((cell.properties >> Cell.SUM_DECIMALS) & 0xF);
                    int from = (kind == Cell.PAGE_SUM) ? first : numOfHeaderRows;
                    int to = (kind == Cell.BROUGHT_FORWARD_SUM) ? first : end;
                    cell.SetText(FormatSum(SumOf(j, from, to, places), places));
                }
            }
        }
    }

    private void SetFooterSums(int first, int end) {
        SetSums(FooterStart(), tableData.Count, first, end);
    }

    // True when the row, or the row whose wrapped text it holds, has a cell
    // that brings a total forward, which the first page does not draw.
    private bool IsBroughtForwardRow(int r) {
        while (r > 0 && IsContinuation(r)) {
            r--;
        }
        foreach (Cell cell in tableData[r]) {
            if ((cell.properties & Cell.SUM_KIND) == Cell.BROUGHT_FORWARD_SUM) {
                return true;
            }
        }
        return false;
    }

    // The largest sum, and number, in units of the decimals: 18 digits.
    private const long MAX_SUM = 999999999999999999L;

    // The sum of the numbers in the column of the rows from first to end, in
    // units of the decimals. A number that would take the sum past 18 digits
    // is left out.
    private long SumOf(int column, int first, int end, int decimals) {
        first = Math.Max(0, first);
        end = Math.Min(end, tableData.Count);
        if (first >= end) {
            return 0L;
        }
        long key = ((long) column << 4) | (uint) decimals;
        ColumnSums sums;
        if (columnSums == null || !columnSums.TryGetValue(key, out sums)) {
            sums = ReadColumn(column, decimals);
            if (columnSums != null) {
                columnSums[key] = sums;
            }
        }
        if (sums.exact) {
            return sums.sums[end] - sums.sums[first];
        }
        long sum = 0L;
        for (int r = first; r < end; r++) {
            long total = sum + sums.values[r];
            if (total <= MAX_SUM && total >= -MAX_SUM) {
                sum = total;
            }
        }
        return sum;
    }

    // Reads the number of each row of the column, in units of the decimals: 0
    // for a cell that has no number, or that a cell above it covers. A cell is
    // read once, from its whole text, and the lines it wraps into add nothing:
    // they were read as numbers, and 1,234,567.89 wrapped in a narrow column
    // added 567.89 (the review of 30 October 2026).
    private ColumnSums ReadColumn(int column, int decimals) {
        int rows = tableData.Count;
        ColumnSums sums = new ColumnSums();
        sums.values = new long[rows];
        sums.sums = new long[rows + 1];
        sums.exact = true;
        long magnitude = 0L;
        for (int r = 0; r < rows; r++) {
            sums.sums[r + 1] = sums.sums[r];
            List<Cell> row = tableData[r];
            if (column >= row.Count) {
                continue;
            }
            Cell cell = row[column];
            if ((cell.properties & (Cell.COVERED | Cell.CONTINUED)) != 0 || cell.text == null) {
                continue;
            }
            long? value = NumberOf(cell.wholeText ?? cell.text, decimals);
            if (value != null) {
                sums.values[r] = value.Value;
                if (sums.exact) {
                    // A value is at most MAX_SUM, so the sums cannot overflow
                    // before they are found to be past it.
                    magnitude += Math.Abs(value.Value);
                    sums.exact = magnitude <= MAX_SUM;
                    sums.sums[r + 1] += value.Value;
                }
            }
        }
        return sums;
    }

    /// <summary>
    /// Returns the number the text is, in units of the decimals, rounded half
    /// away from zero, or null when the text is not a number, as IsNumber
    /// reads it, has more than one period, or is more than 18 digits in those
    /// units. Commas and apostrophes are between the thousands, a period is
    /// before the decimals, and parentheses make a number negative.
    /// </summary>
    internal static long? NumberOf(String text, int decimals) {
        if (!IsNumber(text)) {
            return null;
        }
        String str = text;
        bool negative = false;
        if (str.Length >= 2 && str[0] == '(' && str[str.Length - 1] == ')') {
            str = str.Substring(1, str.Length - 2);
            negative = true;
        }
        str = Util.Trim(str.Replace(",", "").Replace("'", ""));
        if (str[0] == '+' || str[0] == '-') {
            negative ^= (str[0] == '-');
            str = str.Substring(1);
        }
        int exponent = 0;
        int e = str.IndexOfAny(EXPONENT);
        if (e != -1) {
            String exp = str.Substring(e + 1);
            int sign = 1;
            if (exp[0] == '+' || exp[0] == '-') {
                sign = (exp[0] == '-') ? -1 : 1;
                exp = exp.Substring(1);
            }
            if (exp.Length > 4 || exp.Contains('.')) {
                return null;
            }
            exponent = sign * (int) ParseDigits(exp);
            str = str.Substring(0, e);
        }
        int point = str.IndexOf('.');
        if (point != str.LastIndexOf('.')) {
            return null;
        }
        String fraction = (point == -1) ? "" : str.Substring(point + 1);
        String digits = (point == -1) ? str : str.Substring(0, point) + fraction;
        // A space inside the number, as in ". 5", is not in a number: IsNumber
        // reads past it, and Java's parse threw on it (review of 11 October
        // 2026, #15)
        foreach (char ch in digits) {
            if (ch < '0' || ch > '9') {
                return null;
            }
        }
        digits = digits.TrimStart('0');
        if (digits.Length == 0) {
            return 0L;
        }
        // The number is the digits times 10 to the shift, in units of the
        // decimals.
        int shift = exponent - fraction.Length + decimals;
        long value;
        if (shift >= 0) {
            if (digits.Length + shift > 18) {
                return null;
            }
            value = ParseDigits(digits);
            for (int i = 0; i < shift; i++) {
                value *= 10;
            }
        } else {
            int keep = digits.Length + shift;
            if (keep < 0) {
                return 0L;
            }
            if (keep > 18) {
                return null;
            }
            value = (keep == 0) ? 0L : ParseDigits(digits.Substring(0, keep));
            if (digits[keep] >= '5') {
                value++;
            }
            if (value > MAX_SUM) {
                return null;
            }
        }
        return negative ? -value : value;
    }

    private static readonly char[] EXPONENT = {'e', 'E'};

    // Returns the number the ASCII digits are, or 0 when the text is not all
    // digits, as Go's strconv reads it: long.Parse took a space, and threw for
    // anything else.
    private static long ParseDigits(String digits) {
        long value = 0L;
        foreach (char ch in digits) {
            if (ch < '0' || ch > '9') {
                return 0L;
            }
            value = value * 10 + (ch - '0');
        }
        return value;
    }

    /// <summary>
    /// Returns the sum in units of the decimals as text: the decimals after a
    /// period, and commas between the thousands.
    /// </summary>
    internal static String FormatSum(long sum, int decimals) {
        String digits = Math.Abs(sum).ToString(System.Globalization.CultureInfo.InvariantCulture);
        while (digits.Length <= decimals) {
            digits = "0" + digits;
        }
        int point = digits.Length - decimals;
        StringBuilder text = new StringBuilder();
        if (sum < 0) {
            text.Append('-');
        }
        for (int i = 0; i < point; i++) {
            if (i > 0 && (point - i) % 3 == 0) {
                text.Append(',');
            }
            text.Append(digits[i]);
        }
        if (decimals > 0) {
            text.Append('.').Append(digits, point, digits.Length - point);
        }
        return text.ToString();
    }

    /// <summary>
    /// Keeps the row with the specified index on the same page as the next
    /// row, as a heading row is kept with the rows under it: a page break does
    /// not fall between them, and moves both to the next page. Rows kept with
    /// the next one one after another are kept together, unless together they
    /// are taller than a page. Call it before the table is drawn.
    /// </summary>
    /// <param name="index">the index of the row.</param>
    /// <returns>this Table object.</returns>
    public Table KeepRowWithNext(int index) {
        if (index >= 0 && index < tableData.Count) {
            foreach (Cell cell in tableData[index]) {
                cell.properties |= Cell.KEPT_WITH_NEXT;
            }
        }
        return this;
    }

    /// <summary>
    /// Sets the text alignment of a column, as SetTextAlignmentInColumn does, by the name BigTable gives it, so
    /// that either table takes the call. Call it after SetData: it aligns the cells the column has.
    /// </summary>
    /// <param name="column">the index of the column.</param>
    /// <param name="alignment">Alignment.LEFT, Alignment.RIGHT, Alignment.CENTER or Alignment.JUSTIFY.</param>
    /// <returns>this Table object.</returns>
    public Table SetTextAlignment(int column, Alignment alignment) {
        return SetTextAlignmentInColumn(column, alignment);
    }

    /// <summary>
    /// Sets the text alignment in the specified column.
    /// </summary>
    /// <param name="index">the index of the specified column.</param>
    /// <param name="alignment">the specified alignment. Supported values: Alignment.LEFT, Alignment.RIGHT,
    /// Alignment.CENTER and Alignment.JUSTIFY.</param>
    /// <returns>this Table object.</returns>
    public Table SetTextAlignmentInColumn(int index, Alignment alignment) {
        foreach (List<Cell> row in tableData) {
            if (index < row.Count) {
                Cell cell = row[index];
                cell.SetTextAlignment(alignment);
                if (cell.GetTextBlock() != null) {
                    cell.GetTextBlock().SetTextAlignment(alignment);
                }
            }
        }
        return this;
    }

    /// <summary>
    /// Sets the color of the text in the specified column.
    /// </summary>
    /// <param name="index">the index of the specified column.</param>
    /// <param name="color">the color specified as an integer.</param>
    /// <returns>this Table object.</returns>
    public Table SetTextColorInColumn(int index, int color) {
        foreach (List<Cell> row in tableData) {
            if (index < row.Count) {
                Cell cell = row[index];
                cell.SetTextColor(color);
                if (cell.GetTextBlock() != null) {
                    cell.GetTextBlock().SetTextColor(color);
                }
            }
        }
        return this;
    }

    /// <summary>
    /// Sets the font and the font size of the cells in the specified column.
    /// </summary>
    /// <param name="index">the column index.</param>
    /// <param name="font">the font.</param>
    /// <returns>this Table object.</returns>
    public Table SetFontInColumn(int index, Font font) {
        foreach (List<Cell> row in tableData) {
            if (index < row.Count) {
                Cell cell = row[index];
                cell.SetFont(font).SetFontSize(font.GetSize());
                if (cell.GetTextBlock() != null) {
                    cell.GetTextBlock().SetFont(font).SetFontSize(font.GetSize());
                }
            }
        }
        return this;
    }

    /// <summary>
    /// Sets the color of the text in the specified row.
    /// </summary>
    /// <param name="index">the index of the specified row.</param>
    /// <param name="color">the color specified as an integer.</param>
    /// <returns>this Table object.</returns>
    public Table SetTextColorInRow(int index, int color) {
        if (index < tableData.Count) {
            List<Cell> row = tableData[index];
            foreach (Cell cell in row) {
                cell.SetTextColor(color);
                if (cell.GetTextBlock() != null) {
                    cell.GetTextBlock().SetTextColor(color);
                }
            }
        }
        return this;
    }

    /// <summary>
    /// Sets the font and the font size of the cells in the specified row.
    /// </summary>
    /// <param name="index">the row index.</param>
    /// <param name="font">the font.</param>
    /// <returns>this Table object.</returns>
    public Table SetFontInRow(int index, Font font) {
        if (index < tableData.Count) {
            List<Cell> row = tableData[index];
            foreach (Cell cell in row) {
                cell.SetFont(font).SetFontSize(font.GetSize());
                if (cell.GetTextBlock() != null) {
                    cell.GetTextBlock().SetFont(font).SetFontSize(font.GetSize());
                }
            }
        }
        return this;
    }

    /// <summary>
    /// Colors every other row of the body of the table, the second, the fourth
    /// and so on, counting the rows of the data and not those of each page, as
    /// BigTable.SetShadingColor shades its rows. The lines a row wraps into
    /// have its color, and a cell with a background of its own keeps it; the
    /// header and the footer rows are not striped. Color.transparent turns the
    /// stripes off.
    /// </summary>
    /// <param name="color">the color as a 0xRRGGBB value, for example Color.whitesmoke.</param>
    /// <returns>this Table object.</returns>
    public Table SetAlternateRowColor(int color) {
        this.alternateRowColor = (color == Color.transparent) ? Cell.NO_COLOR : color & 0xFFFFFF;
        return this;
    }

    /// <summary>
    /// Colors every other row of the body of the table, as SetAlternateRowColor(int)
    /// does, with a color of red, green and blue values from 0 to 1. null
    /// turns the stripes off.
    /// </summary>
    /// <param name="color">the red, green and blue values.</param>
    /// <returns>this Table object.</returns>
    public Table SetAlternateRowColor(float[] color) {
        this.alternateRowColor = Util.ToPackedRGB(color);
        return this;
    }

    // The rows of the body that SetAlternateRowColor colors: the second row of
    // the data, the fourth and so on, with the lines each wraps into.
    private bool[] GetStripedRows() {
        if (alternateRowColor == Cell.NO_COLOR) {
            return null;
        }
        bool[] rows = new bool[tableData.Count];
        int count = 0;
        for (int r = numOfHeaderRows; r < FooterStart(); r++) {
            if (!IsContinuation(r)) {
                count++;
            }
            rows[r] = (count % 2 == 0);
        }
        return rows;
    }

    /// <summary>
    /// Sets the font, the text color and the background color of the header
    /// rows, the rows SetTableData names, as SetFontInRow and SetTextColorInRow
    /// set them for one row. Call it after SetTableData and before
    /// AutoAdjustColumnWidths, which measures the text in the font.
    /// </summary>
    /// <param name="font">the font, or null to keep the fonts of the cells.</param>
    /// <param name="textColor">the text color, or Color.transparent to keep it.</param>
    /// <param name="backgroundColor">the background color, or Color.transparent to keep it.</param>
    /// <returns>this Table object.</returns>
    public Table SetHeaderRowStyle(Font font, int textColor, int backgroundColor) {
        return SetRowStyle(0, numOfHeaderRows, font, textColor, backgroundColor);
    }

    /// <summary>
    /// Sets the font, the text color and the background color of the footer
    /// rows, the rows SetNumberOfFooterRows names, as SetHeaderRowStyle sets
    /// those of the header rows. Call it after SetNumberOfFooterRows.
    /// </summary>
    /// <param name="font">the font, or null to keep the fonts of the cells.</param>
    /// <param name="textColor">the text color, or Color.transparent to keep it.</param>
    /// <param name="backgroundColor">the background color, or Color.transparent to keep it.</param>
    /// <returns>this Table object.</returns>
    public Table SetFooterRowStyle(Font font, int textColor, int backgroundColor) {
        int start = (numOfFooterRows > 0) ? FooterStart() : tableData.Count;
        return SetRowStyle(start, tableData.Count, font, textColor, backgroundColor);
    }

    private Table SetRowStyle(int start, int end, Font font, int textColor, int backgroundColor) {
        for (int r = start; r < end && r < tableData.Count; r++) {
            if (font != null) {
                SetFontInRow(r, font);
            }
            SetTextColorInRow(r, textColor);
            if (backgroundColor != Color.transparent) {
                foreach (Cell cell in tableData[r]) {
                    cell.SetBackgroundColor(backgroundColor);
                }
            }
        }
        return this;
    }

    /// <summary>
    /// Sets the width of the table. The columns share it by the percentages
    /// SetColumnWidthsInPercent gives them, whichever of the two is called
    /// first; without them, by the widths they have, as FitToWidth shares it.
    /// </summary>
    /// <param name="width">the width of the table.</param>
    /// <returns>this Table object.</returns>
    public Table SetWidth(float width) {
        this.tableWidth = width;
        if (columnPercents != null) {
            ApplyColumnPercents();
            return this;
        }
        return FitToWidth(width);
    }

    /// <summary>
    /// Gives the columns, from the first, their percentages of the width of the
    /// table that SetWidth sets, whichever of the two is called first. The
    /// columns that have none share what is left of 100 equally, and the widths
    /// are then made to add up to the width of the table, so percentages that
    /// do not add up to 100 are shares of it. Text wraps to the widths.
    /// </summary>
    /// <param name="percents">the percentages of the columns.</param>
    /// <returns>this Table object.</returns>
    public Table SetColumnWidthsInPercent(params float[] percents) {
        this.columnPercents = (float[]) percents.Clone();
        if (tableWidth > 0f) {
            ApplyColumnPercents();
        }
        return this;
    }

    private void ApplyColumnPercents() {
        if (tableData.Count == 0) {
            return;
        }
        int columns = tableData[0].Count;
        float[] shares = new float[columns];
        float given = 0f;
        int rest = columns;
        for (int i = 0; i < columns && i < columnPercents.Length; i++) {
            shares[i] = Math.Max(0f, columnPercents[i]);
            given += shares[i];
            rest--;
        }
        float each = (rest > 0) ? Math.Max(0f, 100f - given) / rest : 0f;
        float total = given + each * rest;
        if (total <= 0f) {
            // Percentages that are all 0 share the width equally, as columns
            // with none do.
            for (int i = 0; i < columns; i++) {
                SetColumnWidth(i, tableWidth / columns);
            }
            return;
        }
        for (int i = 0; i < columns; i++) {
            float share = (i < columnPercents.Length) ? shares[i] : each;
            SetColumnWidth(i, tableWidth * share / total);
        }
    }

    /// <summary>
    /// Makes the table the width given, sharing it among the columns by the
    /// widths they have: after AutoAdjustColumnWidths, by the text each holds.
    /// Text wraps to the widths.
    /// </summary>
    /// <param name="width">the width of the table.</param>
    /// <returns>this Table object.</returns>
    public Table FitToWidth(float width) {
        if (tableData.Count == 0) {
            return this;
        }
        int columns = tableData[0].Count;
        float total = 0f;
        for (int i = 0; i < columns; i++) {
            total += GetColumnWidth(i);
        }
        if (total <= 0f) {
            return this;
        }
        float[] widths = new float[columns];
        for (int i = 0; i < columns; i++) {
            widths[i] = GetColumnWidth(i) * width / total;
        }
        for (int i = 0; i < columns; i++) {
            SetColumnWidth(i, widths[i]);
        }
        return this;
    }

    /// <summary>
    /// Sets the width of the column with the specified index.
    /// </summary>
    /// <param name="index">the index of specified column.</param>
    /// <param name="width">the specified width.</param>
    /// <returns>this Table object.</returns>
    public Table SetColumnWidth(int index, float width) {
        foreach (List<Cell> row in tableData) {
            if (index < row.Count) {
                row[index].SetWidth(width);
            }
        }
        return this;
    }

    /// <summary>
    /// Returns the column width of the column at the specified index.
    /// </summary>
    /// <param name="index">the index of the column.</param>
    /// <returns>the width of the column.</returns>
    public float GetColumnWidth(int index) {
        return GetCellAt(0, index).GetWidth();
    }

    /// <summary>
    /// Returns the cell at the specified row and column.
    /// </summary>
    /// <param name="row">the specified row.</param>
    /// <param name="col">the specified column.</param>
    /// <returns>the cell at the specified row and column.</returns>
    public Cell GetCellAt(int row, int col) {
        if (row >= 0) {
            return tableData[row][col];
        }
        return tableData[tableData.Count + row][col];
    }

    /// <summary>
    /// Returns a list of cells for the specified row.
    /// </summary>
    /// <param name="index">the index of the specified row.</param>
    /// <returns>the list of cells.</returns>
    public List<Cell> GetRow(int index) {
        return tableData[index];
    }

    /// <summary>
    /// Returns a list of cells for the specified column.
    /// </summary>
    /// <param name="index">the index of the specified column.</param>
    /// <returns>the list of cells.</returns>
    public List<Cell> GetColumn(int index) {
        List<Cell> column = new List<Cell>();
        foreach (List<Cell> row in tableData) {
            if (index < row.Count) {
                column.Add(row[index]);
            }
        }
        return column;
    }

    /// <summary>
    /// Draws this table on the specified page.
    /// </summary>
    /// <param name="page">the page to draw this table on.</param>
    /// <returns>the x and y coordinates of the bottom right corner of the table.</returns>
    public float[] DrawOn(Page page) {
        if (tableData.Count == 0) {
            return new float[] {x1, y1};    // An empty table draws nothing.
        }
        PrepareToDraw();
        try {
            float[] xy = DrawPage(page, 0);
            return new float[] {x1 + GetWidth(), xy[1]};
        } finally {
            columnSums = null;
        }
    }

    /// <summary>
    /// Draws this table on as many new pages as it needs.
    /// The pages are created detached and added to the list; add them to the PDF afterwards.
    /// </summary>
    /// <param name="pdf">the PDF document.</param>
    /// <param name="pages">the list that receives the new pages.</param>
    /// <param name="pageSize">the page size, for example Letter.PORTRAIT.</param>
    /// <returns>the x and y coordinates of the bottom right corner of the table on the last page.</returns>
    public float[] DrawOn(PDF pdf, List<Page> pages, PageSize pageSize) {
        return DrawOn(pdf, null, pages, pageSize);
    }

    /// <summary>
    /// Draws this table as DrawOn(pdf, pages, pageSize) does, starting on first:
    /// a page that has other content above the table, such as a heading, which
    /// SetFirstPageTopMargin puts the table under. The next pages are new, and
    /// are added to the list; first is not.
    /// </summary>
    /// <param name="pdf">the PDF document.</param>
    /// <param name="first">the page the table starts on.</param>
    /// <param name="pages">the list that receives the new pages.</param>
    /// <param name="pageSize">the page size, for example Letter.PORTRAIT.</param>
    /// <returns>the x and y coordinates of the bottom right corner of the table on the last page.</returns>
    public float[] DrawOn(PDF pdf, Page first, List<Page> pages, PageSize pageSize) {
        if (tableData.Count == 0) {
            return new float[] {x1, y1};    // An empty table needs no page.
        }
        PrepareToDraw();
        try {
            // A table with no rows left to draw needs no page, and ends where it starts.
            float[] xy = new float[] {x1, y1};
            int pageNumber = StartsOnNextPage(first, pageSize) ? 2 : 1;
            while (HasMoreData()) {
                Page page = first;
                if (pageNumber > 1 || first == null) {
                    page = new Page(pdf, pageSize, false);
                    pages.Add(page);
                }
                xy = DrawPage(page, pageNumber);
                pageNumber++;
            }
            return new float[] {x1 + GetWidth(), xy[1]};
        } finally {
            columnSums = null;
        }
    }

    // Makes the cells ready to be drawn: the text wrapped, the row spans
    // applied, the borders of the last column and row set, the heights and
    // the stripes of the rows found, and the sums of the columns started.
    private void PrepareToDraw() {
        WrapAroundCellText();
        ApplyRowSpans();
        SetRightBorderOnLastColumn();
        SetBottomBorderOnLastRow();
        heights = GetRowHeights();
        striped = GetStripedRows();
        columnSums = new Dictionary<long, ColumnSums>();
    }

    // Draws the header rows and the rows that fit on the page under them. The
    // borders of the cells are written when the page is done, as continuous
    // lines, unless the page strokes with a dash pattern, which would go on
    // from one cell to the next and look different.
    private float[] DrawPage(Page page, int pageNumber) {
        if (page == null || separateBorders || !page.strokeDashPattern.Equals("[] 0")) {
            return DrawTableRows(page, DrawHeaderRows(page, pageNumber));
        }
        TableLines outer = page.tableLines;
        TableLines lines = new TableLines();
        page.tableLines = lines;
        try {
            float[] xy = DrawTableRows(page, DrawHeaderRows(page, pageNumber));
            lines.Flush(page);
            return xy;
        } finally {
            page.tableLines = outer;
        }
    }

    // Returns the height of the header rows.
    private float HeaderHeight() {
        float height = 0f;
        for (int r = 0; r < numOfHeaderRows && r < heights.Length; r++) {
            height += heights[r];
        }
        return height;
    }

    // Returns true when the header rows are drawn again at the top of the next
    // pages: unless they take more than half of the page under the top of the
    // table, where they would leave a line or two of the body to each page and
    // the table would run to hundreds of them (found by fuzzing, 8 October
    // 2026). Such a header is drawn on the first page alone.
    private bool RepeatsHeaderOn(Page page) {
        if (page == null) {
            return true;
        }
        return HeaderHeight() <= (page.height - bottomMargin - y1) / 2f;
    }

    // Returns true when the header and the footer rows do not fit on the first
    // page, under its top margin, and do on the next: the table starts there, as
    // a first row that does not fit does.
    private bool StartsOnNextPage(Page first, PageSize pageSize) {
        if (firstPageTopMargin <= 0f) {
            return false;
        }
        float height = (first != null) ? first.height : pageSize.GetHeight();
        float rows = HeaderHeight();
        for (int r = FooterStart(); r < heights.Length; r++) {
            rows += heights[r];
        }
        return firstPageTopMargin + rows > height && y1 + rows <= height;
    }

    private float[] DrawHeaderRows(Page page, int pageNumber) {
        float x = x1;
        float y = y1;
        if (pageNumber == 1 && firstPageTopMargin > 0f) {
            y = firstPageTopMargin;
        }
        // In a PDF/UA document the table is a Table element, which the rows
        // drawn on the next pages go on adding to. The header rows are TH
        // cells the first time they are drawn, and artifacts on the next pages.
        bool first = (rendered == numOfHeaderRows) && !headerDrawn;
        if (page != null && (first || structElement == null)) {
            structElement = page.AddStructElement(
                    page.structParent, StructElem.TABLE, null, true);
        }
        if (page != null && !first && !RepeatsHeaderOn(page)) {
            return new float[] {x, y};
        }
        float height = 0f;
        for (int i = 0; i < numOfHeaderRows && i < tableData.Count; i++) {
            if (!(first && IsBroughtForwardRow(i))) {
                height += this.heights[i];
            }
        }
        CheckFits(page, "header", y, height);
        if (page != null && !first && numOfHeaderRows > 0) {
            page.AddArtifactBMC();
        }
        float[] heights = this.heights;
        // The rows that bring a total forward are drawn from the second page
        // on, with the total of the rows before the page.
        int last = -1;
        for (int i = 0; i < numOfHeaderRows && i < tableData.Count; i++) {
            if (!(first && IsBroughtForwardRow(i))) {
                last = i;
            }
        }
        if (rendered != -1) {
            SetSums(0, numOfHeaderRows, rendered, rendered);
        }
        for (int i = 0; i < numOfHeaderRows && i < tableData.Count; i++) {
            if (first && IsBroughtForwardRow(i)) {
                continue;
            }
            List<Cell> row = tableData[i];
            if (page != null) {
                if (i == last) {
                    // A line under the header, below the cells that have lines:
                    // a table without lines has none.
                    foreach (Cell cell in row) {
                        if ((cell.properties & Border.ALL) != 0) {
                            cell.SetBorder(Border.BOTTOM, true);
                        }
                    }
                }
                DrawRow(page, row, x, y, heights, i, heights.Length, first ? StructElem.TH : (StructElem?) null);
            }
            y += heights[i];
        }
        if (page != null && !first && numOfHeaderRows > 0) {
            page.AddEMC();
        }
        if (page != null) {
            headerDrawn = true;
        }
        return new float[] {x, y};
    }

    // Draws the cells of the row. In a PDF/UA document the row is a TR element
    // and each cell a TH or TD element, which holds what the cell draws; a row
    // that goes on with the wrapped text of the row above adds to its elements.
    // With no cell structure the row is not tagged, as it is an artifact. A
    // cell that spans rows is drawn down to the last of them before the row at
    // pageEnd, which is on the next page.
    private void DrawRow(Page page, List<Cell> row, float x, float y, float[] heights,
            int rowIndex, int pageEnd, StructElem? cellStructure) {
        StructElement parent = page.structParent;
        bool tagged = (structElement != null && cellStructure != null);
        bool continued = (row[0].properties & Cell.CONTINUED) != 0;
        StructElement rowElement = null;
        if (tagged && !continued && !AllCovered(row)) {
            rowElement = page.AddStructElement(structElement, StructElem.TR, null);
            if (cellElements == null || cellElements.Length != row.Count) {
                cellElements = new StructElement[row.Count];
            }
        }
        int i = 0;
        while (i < row.Count) {
            Cell cell = row[i];
            int colspan = ColSpanIn(row, i);
            bool covered = (cell.properties & Cell.COVERED) != 0;
            if (tagged && !covered) {
                if (!continued) {
                    cellElements[i] = page.AddStructElement(rowElement, cellStructure.Value,
                            GetAttributes(cellStructure.Value, colspan, TableRowsSpanned(rowIndex, cell.rowsSpanned)));
                }
                page.structParent = (cellElements != null && i < cellElements.Length) ?
                        cellElements[i] : null;
            }
            float w = 0f;
            for (int j = 0; j < colspan; j++) {
                w += row[i++].GetWidth();
            }
            if (!covered) {
                // A cell that spans rows is as tall as all the rows it covers
                // on this page.
                float cellHeight = 0f;
                int end = Math.Min(Math.Min(rowIndex + cell.rowsSpanned, heights.Length),
                        Math.Max(pageEnd, rowIndex + 1));
                for (int r = rowIndex; r < end; r++) {
                    cellHeight += heights[r];
                }
                page.SetBrushColor(cell.textColor);
                // A row of the body that is striped colors the cells that
                // have no background of their own, while they are drawn.
                bool stripe = striped != null && rowIndex < striped.Length && striped[rowIndex]
                        && cell.backgroundColor == Cell.NO_COLOR;
                if (stripe) {
                    cell.backgroundColor = alternateRowColor;
                }
                StructElement mcidParent = page.mcidParent;
                bool grouped = tagged && cell.text != null &&
                        CellParagraph(page, rowIndex, i - colspan, continued);
                bool close = ClosesPage(cell, rowIndex, i - colspan, end, pageEnd);
                if (close) {
                    cell.properties |= Border.BOTTOM;
                }
                cell.DrawOn(page, x, y, w, cellHeight);
                if (close) {
                    cell.properties &= ~Border.BOTTOM;
                }
                if (grouped) {
                    page.mcidParent = mcidParent;
                }
                if (stripe) {
                    cell.backgroundColor = Cell.NO_COLOR;
                }
            }
            x += w;
        }
        page.structParent = parent;
    }

    // True when the cell at the row and column, drawn down to the row before
    // end, is drawn with a line under it, which it does not have, as the
    // last of the rows of a page the table goes on from: when the cell has
    // lines, as a header row's line is drawn, and is not in the wrapped text
    // of a cell that spans rows, which draws the line under the both of them.
    private bool ClosesPage(Cell cell, int r, int column, int end, int pageEnd) {
        return closeAt != -1 && pageEnd == closeAt && end == closeAt
                && (cell.properties & Border.ALL) != 0
                && (cell.properties & Border.BOTTOM) == 0
                && SpanAbove(r, column) == -1;
    }

    // Makes the cell's element, its TD or TH, the element of the marked content
    // of its text, every line of it, as a BigTable cell holds its text: a screen
    // reader reads the cell as one, and the PDF has no P of each cell, which was a
    // third of a large tagged table (7 December 2026). The lines of a wrapped cell
    // were each a P of their own before 5 October 2026 (the review of PDFjet
    // Forms), and then one P. An element is of one page, so the lines that go on
    // to the next page are a P of the cell there. Returns whether the page's
    // marked content goes to an element of the cell.
    private bool CellParagraph(Page page, int r, int i, bool continued) {
        int columns = tableData[r].Count;
        if (cellParagraphs == null || cellParagraphs.Length != columns) {
            cellParagraphs = new StructElement[columns];
            cellParagraphPages = new Page[columns];
        }
        StructElement element = cellParagraphs[i];
        if (!continued || element == null || cellParagraphPages[i] != page) {
            if (!continued && cellElements != null && i < cellElements.Length) {
                element = cellElements[i];
            } else {
                element = page.AddStructElement(page.structParent, StructElem.P, null);
            }
            cellParagraphs[i] = element;
            cellParagraphPages[i] = page;
        }
        if (element == null) {
            return false;
        }
        page.mcidParent = element;
        return true;
    }

    // True when every cell of the row is one that a cell above it spans over,
    // so the row holds no cell of its own and is not a row of the table.
    private static bool AllCovered(List<Cell> row) {
        foreach (Cell cell in row) {
            if ((cell.properties & Cell.COVERED) == 0) {
                return false;
            }
        }
        return row.Count > 0;
    }

    // Returns the number of rows of the table, its TR elements, that a cell
    // spanning count rows of the drawing from the row covers: the rows of the
    // wrapped text of a row are not rows of the table, and neither is a row
    // every cell of which a cell above it covers.
    private int TableRowsSpanned(int r, int count) {
        if (count < 2) {
            return count;
        }
        int rows = 0;
        for (int s = r; s < r + count && s < tableData.Count; s++) {
            if (!IsContinuation(s) && !AllCovered(tableData[s])) {
                rows++;
            }
        }
        return rows;
    }

    // The attributes of a table cell element: the scope of a header cell and
    // the number of rows and columns a cell spans, or null when it has none.
    private static String GetAttributes(StructElem cellStructure, int colspan, int rowspan) {
        String spans = "";
        if (colspan > 1) {
            spans += " /ColSpan " + colspan.ToString(CultureInfo.InvariantCulture);
        }
        if (rowspan > 1) {
            spans += " /RowSpan " + rowspan.ToString(CultureInfo.InvariantCulture);
        }
        if (cellStructure == StructElem.TH) {
            return "<</O /Table /Scope /Column" + spans + ">>";
        }
        return (spans.Length > 0) ? "<</O /Table" + spans + ">>" : null;
    }

    // Draws the rows from the next row to draw, as many as fit on the page,
    // and the footer rows under them. With no page it measures them all and
    // leaves the next row to draw as it is.
    private float[] DrawTableRows(Page page, float[] xy) {
        float x = xy[0];
        float y = xy[1];
        int footer = FooterStart();
        bool done = (rendered == -1);
        int first = done ? footer : rendered;
        float[] heights = this.heights;
        // Where the rows start on the next pages, under the header rows.
        float top = y1;
        if (RepeatsHeaderOn(page)) {
            top += HeaderHeight();
        }
        // Where the rows end on a page, over the footer rows.
        float bottom = (page == null) ? 0f : page.height - bottomMargin;
        for (int r = footer; r < tableData.Count; r++) {
            bottom -= heights[r];
        }
        // The rows of the page are found before any of them is drawn, so that
        // a cell that spans rows past the end of the page is drawn down to the
        // last row of the page, and goes on at the top of the next.
        int end = footer;
        bool more = false;
        if (page != null) {
            end = RowsOnPage(first, footer, y, top, bottom, out more);
            // The rows of a page that the table goes on from are closed with
            // a line under them, as the end of the table is, the line the
            // first row of the next page draws over itself: the grid was open
            // at the bottom of every page but the last. A footer row draws
            // that line itself.
            closeAt = (more && footer == tableData.Count && EndsWithLine()) ? end : -1;
            DrawSpansFromAbove(page, x, y, first, end);
        }
        for (int r = first; r < end; r++) {
            if (page != null) {
                if (y + heights[r] > page.height) {
                    // The first row of the first page, which starts lower than the next
                    // pages do, under a first-page top margin, goes on the next page when it
                    // fits there: it was refused, though the next page had room for it
                    // (review of 17 October 2026).
                    if (r == first && y > top && top + heights[r] <= page.height) {
                        end = r;
                        more = true;
                        break;
                    }
                    // A row of a cell drawn whole, such as a TextBlock or an
                    // image, is taller than a page: drawn, it ran off the page,
                    // and what did not fit was lost with no error (issue #4,
                    // 15 October 2026). A row that only reaches into the bottom
                    // margin is drawn, as before. Fail throws, so nothing more
                    // is drawn, and no more pages are asked for.
                    rendered = -1;
                    page.pdf.Fail(new InvalidOperationException(String.Format(CultureInfo.InvariantCulture,
                            "The row at index {0} of the table is {1:F0} points tall, "
                            + "and runs off the page, which has {2:F0} points for it: a cell with a TextBlock, "
                            + "an image or another drawable is drawn whole and cannot be split across pages. "
                            + "Put the text in a text cell, which is split across pages, or make the cell smaller.",
                            r, heights[r], page.height - bottomMargin - top)));
                    closeAt = -1;
                    return new float[] {x, y};
                }
                DrawRow(page, tableData[r], x, y, heights, r, end, StructElem.TD);
            }
            y += heights[r];
        }
        closeAt = -1;
        if (more) {
            rendered = end;
            SetFooterSums(first, end);
            return new float[] {x, DrawFooterRows(page, x, y, heights, false)};
        }
        if (!done) {
            // The rows of the table are all drawn, and the footer rows end it.
            SetFooterSums(first, footer);
            y = DrawFooterRows(page, x, y, heights, true);
        }
        if (page != null) {
            rendered = -1; // We are done!
        }
        return new float[] {x, y};
    }

    // Returns the row after the rows from index that go on the page, where
    // they start at y and end at bottom, and sets more when rows before the
    // footer are left for the next page, where they start at top.
    private int RowsOnPage(int index, int footer, float y, float top, float bottom, out bool more) {
        more = false;
        int first = index;
        float[] heights = this.heights;
        // The rows before the first of these are not kept with the next row,
        // the lines of the rows before the second are cut where the page ends,
        // as rows of their own, and so are the rows that a cell spans before
        // the third.
        int cutRowsUntil = -1;
        int cutLinesUntil = -1;
        int cutSpansUntil = -1;
        while (index < footer) {
            // The rows a cell spans, the lines a row wraps into and the rows
            // kept with the next one are drawn together, so that a page break
            // never cuts one of them in two. The footer rows are not in them.
            bool keepSpans = (index >= cutSpansUntil);
            bool keepLines = keepSpans && (index >= cutLinesUntil);
            bool keepRows = keepLines && (index >= cutRowsUntil);
            int end = Math.Min(RowGroupEnd(index, keepSpans, keepLines, keepRows), footer);
            float groupHeight = 0f;
            for (int r = index; r < end; r++) {
                groupHeight += heights[r];
            }
            if ((y + groupHeight) > bottom) {
                if (keepSpans && groupHeight > bottom - top) {
                    // Rows that would not fit the next page either are drawn
                    // from here: first each on its own, then, for a row that
                    // is taller than a page, each line on its own, and then,
                    // for a cell that spans rows taller than a page, each of
                    // the rows, the cell being drawn on each page over the
                    // rows it covers there. They are cut where the page ends.
                    if (keepRows) {
                        cutRowsUntil = end;
                    } else if (keepLines) {
                        cutLinesUntil = end;
                    } else {
                        cutSpansUntil = end;
                    }
                    continue;
                }
                // Rows that do not fit go on the next page, where they fit,
                // even the first rows of this one, which starts lower than the
                // next when there is something above the table. Only a line
                // taller than a page is drawn where it is, as it fits no page,
                // and leaving it for the next page would ask for pages forever.
                if (index > first || groupHeight <= bottom - top) {
                    more = true;
                    return index;
                }
            }
            for (int r = index; r < end; r++) {
                y += heights[r];
            }
            index = end;
        }
        return index;
    }

    // Draws, over the first row of a page, the rest of each cell of the page
    // before that spans rows down into it: its background and its borders, as
    // far as the row at pageEnd, which is on the next page. The text of the
    // cell was drawn with the cell on the page before.
    private void DrawSpansFromAbove(Page page, float x, float y, int first, int pageEnd) {
        if (first >= pageEnd || first <= numOfHeaderRows) {
            return;     // The first page has no page before it.
        }
        List<Cell> row = tableData[first];
        bool continued = IsContinuation(first);
        int i = 0;
        while (i < row.Count) {
            int colspan = 1;
            float w = row[i].GetWidth();
            if (continued || (row[i].properties & Cell.COVERED) != 0) {
                int s = SpanAbove(first, i);
                if (s != -1) {
                    Cell cell = tableData[s][i];
                    colspan = ColSpanIn(tableData[s], i);
                    w = 0f;
                    for (int j = i; j < i + colspan; j++) {
                        w += row[j].GetWidth();
                    }
                    float h = 0f;
                    for (int r = first; r < Math.Min(s + cell.rowsSpanned, pageEnd); r++) {
                        h += heights[r];
                    }
                    if (cell.backgroundColor != Cell.NO_COLOR) {
                        cell.DrawBackground(page, x, y, w, h);
                    }
                    // A span that goes on to the next page as well is closed
                    // at the bottom of this one.
                    int end = Math.Min(s + cell.rowsSpanned, pageEnd);
                    bool close = ClosesPage(cell, s, i, end, pageEnd);
                    if (close) {
                        cell.properties |= Border.BOTTOM;
                    }
                    cell.DrawBorders(page, x, y, w, h);
                    if (close) {
                        cell.properties &= ~Border.BOTTOM;
                    }
                }
            }
            x += w;
            i += colspan;
        }
    }

    // Returns the row of the cell in the column that spans rows down over the
    // row, or -1 when there is none: the first cell above the row that is
    // neither covered nor in a row of wrapped text.
    private int SpanAbove(int r, int column) {
        for (int s = r - 1; s >= 0; s--) {
            Cell cell = tableData[s][column];
            if ((cell.properties & Cell.COVERED) != 0 || IsContinuation(s)) {
                continue;
            }
            return (cell.rowsSpanned > r - s) ? s : -1;
        }
        return -1;
    }

    // Draws the footer rows at y and returns the y under them. In a PDF/UA
    // document they are rows of the table where it ends, and artifacts on the
    // pages before.
    private float DrawFooterRows(Page page, float x, float y, float[] heights, bool last) {
        int footer = FooterStart();
        float height = 0f;
        for (int r = footer; r < tableData.Count; r++) {
            height += heights[r];
        }
        CheckFits(page, "footer", y, height);
        bool artifact = (page != null && !last && footer < tableData.Count);
        if (artifact) {
            page.AddArtifactBMC();
        }
        for (int r = footer; r < tableData.Count; r++) {
            if (page != null) {
                if (r == footer) {
                    foreach (Cell cell in tableData[r]) {
                        cell.SetBorder(Border.TOP, true);
                    }
                }
                DrawRow(page, tableData[r], x, y, heights, r, heights.Length, last ? StructElem.TD : (
                        StructElem?) null);
            }
            y += heights[r];
        }
        if (artifact) {
            page.AddEMC();
        }
        return y;
    }

    // Fails the document, as a row of the body does, when the header or footer
    // rows of the height, drawn at y, run off the page: what did not fit was
    // lost with no error, a page total among it (the review of 30 October
    // 2026). Rows that only reach into the bottom margin are drawn, as those
    // of the body are.
    private void CheckFits(Page page, String rows, float y, float height) {
        if (page == null || height <= 0f || y + height <= page.height) {
            return;
        }
        rendered = -1;  // Nothing more is drawn, and no more pages are asked for
        page.pdf.Fail(new InvalidOperationException(String.Format(CultureInfo.InvariantCulture,
                "The {0} rows of the table are {1:F0} points tall, and run off the page, "
                + "which has {2:F0} points for them. Make them smaller, or give the table more of the page.",
                rows, height, Math.Max(page.height - bottomMargin - y, 0f))));
    }

    // Works out what each cell that spans rows covers, after the text is
    // wrapped: a row of the table is drawn as one row for each line its
    // tallest cell needs, so a cell that spans two rows of the table spans as
    // many rows of the drawing as those two were wrapped into. The cells the
    // span covers are marked, and draw nothing.
    // The height of the whole table, its rows wrapped as DrawOn wraps them,
    // without drawing it: for Markdown, which keeps a table that fits on a
    // page whole. The table is left as it was.
    internal float GetTotalHeight() {
        List<List<Cell>> data = tableData;
        int header = numOfHeaderRows;
        int footer = numOfFooterRows;
        int done = rendered;
        try {
            WrapAroundCellText();
            ApplyRowSpans();
            float total = 0f;
            float[] heights = GetRowHeights();
            wrappedHeaderHeight = 0f;
            for (int r = 0; r < heights.Length; r++) {
                total += heights[r];
                if (r < numOfHeaderRows) {
                    wrappedHeaderHeight += heights[r];
                }
            }
            return total;
        } finally {
            tableData = data;
            numOfHeaderRows = header;
            numOfFooterRows = footer;
            rendered = done;
        }
    }

    private void ApplyRowSpans() {
        foreach (List<Cell> row in tableData) {
            foreach (Cell cell in row) {
                cell.properties &= ~Cell.COVERED;
                cell.rowsSpanned = 1;
            }
        }
        for (int r = 0; r < tableData.Count; r++) {
            if (IsContinuation(r)) {
                continue;   // A span starts in a row of the table, not in the wrap of one.
            }
            List<Cell> row = tableData[r];
            int i = 0;
            while (i < row.Count) {
                Cell cell = row[i];
                int colspan = ColSpanIn(row, i);
                if (cell.GetRowSpan() > 1 && (cell.properties & Cell.COVERED) == 0) {
                    int end = RowAfter(r, cell.GetRowSpan());
                    int ownEnd = RowAfter(r, 1);
                    cell.rowsSpanned = end - r;
                    // The rows the wrapped text of this cell takes keep their
                    // text and lose the border that would cross the cell.
                    for (int r2 = r + 1; r2 < ownEnd; r2++) {
                        SetSpanned(r2, i, colspan, false);
                    }
                    for (int r2 = ownEnd; r2 < end; r2++) {
                        SetSpanned(r2, i, colspan, true);
                    }
                }
                i += colspan;
            }
        }
    }

    // Marks the columns of the row that a span covers: a covered cell draws
    // nothing, and a row of the wrapped text of the spanning cell keeps its
    // text without the border under it.
    private void SetSpanned(int r, int column, int colspan, bool covered) {
        List<Cell> row = tableData[r];
        int i = 0;
        while (i < row.Count) {
            Cell cell = row[i];
            if (i >= column && i < column + colspan) {
                if (covered) {
                    cell.properties |= Cell.COVERED;
                } else {
                    cell.SetBorder(Border.BOTTOM, false);
                }
            }
            i += ColSpanIn(row, i);
        }
    }

    // The index of the row after the count rows of the table that start at r,
    // counting the rows the wrapped text of each of them takes.
    private int RowAfter(int r, int count) {
        int index = r;
        for (int i = 0; i < count && index < tableData.Count; i++) {
            index++;
            while (index < tableData.Count && IsContinuation(index)) {
                index++;
            }
        }
        return index;
    }

    // True when the row holds the wrapped text of the row above it.
    private bool IsContinuation(int r) {
        List<Cell> row = tableData[r];
        return row.Count > 0 && (row[0].properties & Cell.CONTINUED) != 0;
    }

    // True when the row, or the row whose wrapped text it holds, is kept with
    // the next row.
    private bool IsKeptWithNext(int r) {
        List<Cell> row = tableData[r];
        return row.Count > 0 && (row[0].properties & Cell.KEPT_WITH_NEXT) != 0;
    }

    // The height of each row of the table as it is drawn. A cell that spans
    // rows is not what makes its first row tall; the rows it covers hold it
    // together, and the last of them grows when they do not.
    private float[] GetRowHeights() {
        float[] heights = new float[tableData.Count];
        for (int r = 0; r < tableData.Count; r++) {
            heights[r] = GetMaxCellHeight(tableData[r]);
        }
        for (int r = 0; r < tableData.Count; r++) {
            List<Cell> row = tableData[r];
            for (int i = 0; i < row.Count; i++) {
                Cell cell = row[i];
                if (cell.rowsSpanned < 2) {
                    continue;
                }
                int end = Math.Min(r + cell.rowsSpanned, tableData.Count);
                float have = 0f;
                for (int r2 = r; r2 < end; r2++) {
                    have += heights[r2];
                }
                float needed = cell.GetHeight(GetTotalWidth(row, i));
                if (needed > have && end > r) {
                    heights[end - 1] += needed - have;
                }
            }
        }
        return heights;
    }

    // The row after the rows that a page break keeps on one page: with
    // keepSpans those that a span holds together, with keepLines the lines the
    // last of them wraps into, and with keepRows the rows that the last of
    // them is kept with.
    private int RowGroupEnd(int index, bool keepSpans, bool keepLines, bool keepRows) {
        int end = index + 1;
        for (int r = index; r < end && r < tableData.Count; r++) {
            foreach (Cell cell in tableData[r]) {
                if (keepSpans && r + cell.rowsSpanned > end) {
                    end = r + cell.rowsSpanned;
                }
            }
            if (r + 1 == end && end < tableData.Count) {
                if (keepLines && IsContinuation(end)) {
                    end++;
                } else if (keepRows && IsKeptWithNext(r)) {
                    end++;
                }
            }
        }
        return Math.Min(end, tableData.Count);
    }

    private float GetMaxCellHeight(List<Cell> row) {
        float maxCellHeight = 0f;
        float spanned = 0f;
        for (int i = 0; i < row.Count; i++) {
            Cell cell = row[i];
            if ((cell.properties & Cell.COVERED) != 0) {
                continue;   // A cell the one above it draws over.
            }
            float cellHeight = cell.GetHeight(GetTotalWidth(row, i));
            if (cell.rowsSpanned > 1) {
                // A cell that spans rows is as tall as all of them together,
                // which GetRowHeights shares out; it is the height of the row
                // only when nothing else is in it.
                spanned = Math.Max(spanned, cellHeight / cell.rowsSpanned);
                continue;
            }
            if (cellHeight > maxCellHeight) {
                maxCellHeight = cellHeight;
            }
        }
        return (maxCellHeight > 0f) ? maxCellHeight : spanned;
    }

    /// <summary>
    /// Returns true if the table contains more data that needs to be drawn on a page.
    /// </summary>
    private bool HasMoreData() {
        return rendered != -1;
    }

    /// <summary>
    /// Returns the width of this table when drawn on a page.
    /// </summary>
    /// <returns>the width of this table.</returns>
    public float GetWidth() {
        float tableWidth = 0f;
        if (tableData.Count > 0) {
            foreach (Cell cell in tableData[0]) {
                tableWidth += cell.GetWidth();
            }
        }
        return tableWidth;
    }

    /// <summary>
    /// Returns the number of rows below the header rows that are drawn so far,
    /// counting each line of wrapped cell text as a row, or -1 when all rows
    /// are drawn.
    /// </summary>
    /// <returns>the number of rendered rows.</returns>
    public int GetRowsRendered() {
        return rendered == -1 ? rendered : rendered - numOfHeaderRows;
    }

    /// <summary>
    /// Sets whether the borders of the cells are joined into continuous lines,
    /// which they are by default: the borders that touch, on the same row or
    /// column and of the same color and width, are one line across or down the
    /// table, and the PDF is smaller. With false each cell strokes its own
    /// borders, one short line for each side. The page looks the same either
    /// way, and each cell keeps its own borders, sides, color and width.
    /// </summary>
    /// <param name="joined">true to join the borders, false to draw each cell's own.</param>
    /// <returns>this Table object.</returns>
    public Table SetJoinedBorders(bool joined) {
        this.separateBorders = !joined;
        return this;
    }

    /// <summary>
    /// Sets all table cells borders.
    /// </summary>
    /// <param name="borders">true or false.</param>
    /// <returns>this Table object.</returns>
    public Table SetCellBorders(bool borders) {
        foreach (List<Cell> row in tableData) {
            foreach (Cell cell in row) {
                cell.SetBorders(borders);
            }
        }
        return this;
    }

    /// <summary>
    /// Sets the color of the cell border lines.
    /// Color.transparent leaves it unchanged.
    /// </summary>
    /// <param name="color">the color of the cell border lines.</param>
    /// <returns>this Table object.</returns>
    public Table SetCellBorderColor(int color) {
        if (color == Color.transparent) {
            return this;
        }
        foreach (List<Cell> row in tableData) {
            foreach (Cell cell in row) {
                cell.SetBorderColor(color);
            }
        }
        return this;
    }

    /// <summary>Sets the color of the cell border lines.</summary>
    /// <param name="rgbColor">the color as red, green and blue components from 0.0 to 1.0.</param>
    /// <returns>this Table object.</returns>
    public Table SetCellBorderColor(float[] rgbColor) {
        foreach (List<Cell> row in tableData) {
            foreach (Cell cell in row) {
                cell.SetBorderColor(rgbColor);
            }
        }
        return this;
    }

    /// <summary>
    /// Sets the width of the cell border lines.
    /// </summary>
    /// <param name="width">the width of the cell border lines.</param>
    /// <returns>this Table object.</returns>
    public Table SetCellBorderWidth(float width) {
        foreach (List<Cell> row in tableData) {
            foreach (Cell cell in row) {
                cell.SetBorderWidth(width);
            }
        }
        return this;
    }

    /// <summary>
    /// Sets the padding of every cell of the table, as SetCellBorders sets their
    /// borders: side at the left and the right of the text, vertical over and
    /// under it, in points. A table whose cells have borders reads better with
    /// more than the 2 points of a new cell on every side, such as 4 at the sides
    /// and 3 over and under. A cell set afterwards keeps its own padding, and the
    /// rows a wrapped cell adds under it have the side padding of the cell, none
    /// over them and a new cell's under them.
    /// </summary>
    /// <param name="side">the padding at the left and the right of each cell.</param>
    /// <param name="vertical">the padding over and under the text of each cell.</param>
    /// <returns>this Table object.</returns>
    public Table SetCellPadding(float side, float vertical) {
        foreach (List<Cell> row in tableData) {
            foreach (Cell cell in row) {
                cell.SetLeftPadding(side);
                cell.SetRightPadding(side);
                cell.SetTopPadding(vertical);
                cell.SetBottomPadding(vertical);
            }
        }
        return this;
    }

    // Sets the right border on all cells in the last column.
    private void SetRightBorderOnLastColumn() {
        foreach (List<Cell> row in tableData) {
            if (row.Count > 0 && row[0].GetBorder(Border.LEFT) == false) {
                return;
            }
        }
        // Only run this code if all the cells in the first column have left border.
        foreach (List<Cell> row in tableData) {
            Cell cell = null;
            int i = 0;
            while (i < row.Count) {
                cell = row[i];
                i += ColSpanIn(row, i);
            }
            if (cell != null) {
                cell.SetBorder(Border.RIGHT, true);
            }
        }
    }

    // True when the table ends with a line under its last row: when all the
    // cells in its first row have top border.
    private bool EndsWithLine() {
        if (tableData.Count == 0) {
            return false;
        }
        foreach (Cell cell in tableData[0]) {
            if (cell.GetBorder(Border.TOP) == false) {
                return false;
            }
        }
        return true;
    }

    // Sets the bottom border on all cells in the last row.
    private void SetBottomBorderOnLastRow() {
        // Only run this code if all the cells in the first row have top border.
        if (!EndsWithLine()) {
            return;
        }
        List<Cell> lastRow = tableData[tableData.Count - 1];
        foreach (Cell cell in lastRow) {
            cell.SetBorder(Border.BOTTOM, true);
        }
    }

    /// <summary>
    /// Auto adjusts the widths of all columns so that they are just wide enough to
    /// hold the text without truncation.
    /// </summary>
    /// <returns>this Table object.</returns>
    public Table AutoAdjustColumnWidths() {
        if (tableData.Count == 0) {
            return this;
        }
        // As many widths as the longest row has cells, as a row may be longer
        // than the first (review of 11 October 2026, #17)
        int columns = 0;
        foreach (List<Cell> row in tableData) {
            columns = Math.Max(columns, row.Count);
        }
        float[] maxColWidths = new float[columns];
        foreach (List<Cell> row in tableData) {
            for (int i = 0; i < row.Count; i++) {
                Cell cell = row[i];
                if (cell.GetColSpan() == 1) {
                    TextBlock textBlock = cell.GetTextBlock();
                    if (textBlock != null) {
                        String[] tokens = Util.SplitOnWhitespace(textBlock.textContent);
                        foreach (String token in tokens) {
                            float tokenWidth = textBlock.font.StringWidth(textBlock.fallbackFont, token);
                            tokenWidth += cell.GetLeftPadding() + cell.GetRightPadding();
                            if (tokenWidth > maxColWidths[i]) {
                                maxColWidths[i] = tokenWidth;
                            }
                        }
                    } else if (cell.drawable != null) {
                        float drawableWidth = Cell.Measure(cell.drawable)[0] + cell.GetLeftPadding()
                                + cell.GetRightPadding();
                        if (drawableWidth > maxColWidths[i]) {
                            maxColWidths[i] = drawableWidth;
                        }
                    } else if (cell.text != null) {
                        float textWidth = 0f;
                        if ((cell.properties & Cell.LINE_BREAKS) != 0) {
                            // As wide as its widest line
                            foreach (String line in cell.text.Split('\n')) {
                                textWidth = Math.Max(textWidth,
                                        cell.font.StringWidth(cell.fallbackFont, cell.fontSize, line));
                            }
                        } else {
                            textWidth = cell.font.StringWidth(cell.fallbackFont, cell.fontSize, cell.text);
                        }
                        textWidth += cell.GetLeftPadding() + cell.GetRightPadding();
                        if (textWidth > maxColWidths[i]) {
                            maxColWidths[i] = textWidth;
                        }
                    }
                }
            }
        }
        foreach (List<Cell> row in tableData) {
            for (int i = 0; i < row.Count; i++) {
                row[i].SetWidth(maxColWidths[i]);
            }
        }
        return this;
    }

    // Returns the number of columns the cell of the row at the index spans: at
    // least its own, and no more than the row has from it.
    private static int ColSpanIn(List<Cell> row, int index) {
        return Math.Max(1, Math.Min(row[index].GetColSpan(), row.Count - index));
    }

    private float GetTotalWidth(List<Cell> row, int index) {
        Cell cell = row[index];
        int colspan = ColSpanIn(row, index);
        float cellWidth = 0f;
        for (int i = 0; i < colspan; i++) {
            cellWidth += row[index + i].GetWidth();
        }
        cellWidth -= (cell.GetLeftPadding() + row[index + (colspan - 1)].GetRightPadding());
        return cellWidth;
    }

    /// <summary>
    /// Wraps around the text in all cells so it fits the column width.
    /// This method should be called after all calls to setColumnWidth and autoAdjustColumnWidths.
    /// </summary>
    protected internal void WrapAroundCellText() {
        List<List<Cell>> tableData2 = new List<List<Cell>>();
        List<List<String>> lines = new List<List<String>>();
        int numOfHeaderRows2 = 0;
        // The footer rows are the rows of the wrap of the rows they were.
        int footer = (numOfFooterRows > 0) ? FooterStart() : tableData.Count;
        int footer2 = 0;
        for (int r = 0; r < tableData.Count; r++) {
            List<Cell> row = tableData[r];
            int first = tableData2.Count;
            if (r == footer) {
                footer2 = first;
            }
            // A copy of the row, as its cells are given the lines of their
            // text: the caller's cells kept their first line, and a table made
            // again of them lost the rest (review of 11 October 2026, #12)
            List<Cell> copied = new List<Cell>(row.Count);
            foreach (Cell cell in row) {
                copied.Add(cell?.ShallowCopy());
            }
            row = copied;
            tableData2.Add(row);
            // Every cell of the row is wrapped once, here. The lines it needs
            // are what the cells stacked below it get, and the most lines any
            // cell of the row needs is how many rows to stack. The rows added
            // below a header row are header rows too.
            lines.Clear();
            int maxNumVerCells = 1;
            for (int i = 0; i < row.Count; i++) {
                // A cell that draws a line of text of its own draws no cell
                // text, so there is nothing to wrap. A cell that shows a sum
                // is not wrapped either, as its text is the sum of each page.
                List<String> cellLines = (row[i].text == null
                        || row[i].drawable is IBaselineDrawable
                        || (row[i].properties & Cell.SUM_BITS) != 0)
                        ? null : WrapCellText(row, i);
                lines.Add(cellLines);
                if (cellLines != null && cellLines.Count > maxNumVerCells) {
                    maxNumVerCells = cellLines.Count;
                }
            }
            // A cell whose text wraps is one cell drawn as the rows its lines
            // take, so the border under it belongs under the last of them and
            // not under every line of it. A cell that spans rows is drawn over
            // all of them at once and so draws its own bottom border under the
            // whole of it; ApplyRowSpans clears the rows of its wrap.
            bool[] bottomBorder = new bool[row.Count];
            for (int i = 0; i < row.Count; i++) {
                Cell cell = row[i];
                bottomBorder[i] = maxNumVerCells > 1 && cell.GetRowSpan() == 1
                        && cell.GetBorder(Border.BOTTOM);
                if (bottomBorder[i]) {
                    cell.SetBorder(Border.BOTTOM, false);
                }
            }
            // The lines of a wrapped cell are as far apart as the rows of the wrap
            // are, NewCell's bottom padding, and the bottom padding of the cell is
            // under its last line, so that a table of more padding, as
            // SetCellPadding gives, has its lines evenly apart (the review of
            // 9 October 2026: the padding was between the first two lines).
            float[] bottomPadding = new float[row.Count];
            if (maxNumVerCells > 1) {
                for (int j = 0; j < row.Count; j++) {
                    bottomPadding[j] = row[j].GetBottomPadding();
                    row[j].SetBottomPadding(2f);  // NewCell's, which the rows of the wrap have
                }
            }
            for (int i = 1; i < maxNumVerCells; i++) {
                List<Cell> row2 = new List<Cell>();
                for (int j = 0; j < row.Count; j++) {
                    Cell cell = row[j];
                    Cell cell2 = new Cell(cell.GetFont());
                    cell2.SetFallbackFont(cell.GetFallbackFont());
                    cell2.SetFontSize(cell.fontSize);
                    cell2.SetWidth(cell.GetWidth());
                    cell2.SetLeftPadding(cell.GetLeftPadding());
                    cell2.SetRightPadding(cell.GetRightPadding());
                    cell2.backgroundColor = cell.backgroundColor;
                    cell2.SetBorderWidth(cell.GetBorderWidth());
                    cell2.borderColor = cell.borderColor;
                    cell2.textColor = cell.textColor;
                    cell2.SetColSpan(cell.GetColSpan());
                    cell2.properties = cell.properties;
                    cell2.SetTextAlignment(cell.GetTextAlignment());
                    cell2.SetVerticalAlignment(cell.GetVerticalAlignment());
                    cell2.SetTopPadding(0f);
                    if (i == maxNumVerCells - 1) {
                        cell2.SetBottomPadding(bottomPadding[j]);
                    }
                    cell2.SetBorder(Border.TOP, false);
                    cell2.SetBorder(Border.BOTTOM, bottomBorder[j] && i == maxNumVerCells - 1);
                    cell2.properties |= Cell.CONTINUED;
                    cell2.properties &= ~Cell.SUM_BITS;
                    row2.Add(cell2);
                }
                tableData2.Add(row2);
            }
            for (int j = 0; j < row.Count; j++) {
                List<String> cellLines = lines[j];
                if (cellLines != null) {
                    String wholeText = row[j].wholeText;
                    if (wholeText == null && cellLines.Count > 1) {
                        wholeText = row[j].text;
                    }
                    for (int n = 0; n < cellLines.Count; n++) {
                        tableData2[first + n][j].SetText(cellLines[n]);
                    }
                    row[j].wholeText = wholeText;
                }
            }
            // The stacked rows are wrapped in their turn, as they were when
            // the rows were all added first and the table wrapped in one pass
            // afterwards: a line that ends in a space loses it here.
            for (int i = first + 1; i < tableData2.Count; i++) {
                List<Cell> row2 = tableData2[i];
                for (int j = 0; j < row2.Count; j++) {
                    if (row2[j].text != null) {
                        List<String> cellLines = WrapCellText(row2, j);
                        for (int n = 0; n < cellLines.Count; n++) {
                            tableData2[i + n][j].SetText(cellLines[n]);
                        }
                    }
                }
            }
            if (r < numOfHeaderRows) {
                numOfHeaderRows2 = tableData2.Count;
            }
        }
        if (rendered != -1) {
            rendered += numOfHeaderRows2 - numOfHeaderRows;
        }
        numOfHeaderRows = numOfHeaderRows2;
        if (footer < tableData.Count) {
            numOfFooterRows = tableData2.Count - footer2;
        }
        tableData = tableData2;
    }

    // The lines the text of the cell needs to fit the width of its column.
    // A token wider than the column is broken between two of its characters.
    // Text fits the width of a column when it is no more than this much wider:
    // AutoAdjustColumnWidths makes a column as wide as its text and its
    // padding, and that width less the padding can come out a little less
    // than the width of the text in floating point.
    private const float FIT_TOLERANCE = 0.01f;

    internal List<String> WrapCellText(List<Cell> row, int index) {
        Cell cell = row[index];
        float cellWidth = GetTotalWidth(row, index) + FIT_TOLERANCE;
        if ((cell.properties & Cell.LINE_BREAKS) != 0 && cell.text.IndexOf('\n') >= 0) {
            // Each line of the text wrapped on its own
            List<String> lines = new List<String>();
            foreach (String line in cell.text.Split('\n')) {
                lines.AddRange(WrapText(cell, line, cellWidth));
            }
            return lines;
        }
        return WrapText(cell, cell.text, cellWidth);
    }

    // Returns true when the text is wider than the width. A start of the text
    // wider than the width, found by doubling, is looked at first, so that a
    // token broken into thousands of lines is not measured whole for each: the
    // time grew with the square of its length.
    private static bool WiderThan(String text, float width, Func<String, float> measure) {
        for (int n = 64; n < text.Length; n *= 2) {
            int cut = n;
            if (Char.IsLowSurrogate(text[cut])) {
                cut++;
            }
            if (measure(text.Substring(0, cut)) > width) {
                return true;
            }
        }
        return measure(text) > width;
    }

    // The lines of the text of the cell, wrapped at the width.
    private static List<String> WrapText(Cell cell, String text, float cellWidth) {
        List<String> lines = new List<String>();
        StringBuilder buf = new StringBuilder();
        Func<String, float> width = s => cell.font.StringWidth(cell.fallbackFont, cell.fontSize, s);
        foreach (String word in Util.SplitOnWhitespace(text)) {
            String token = word;
            while (true) {
                String joined = (buf.Length > 0) ? buf.ToString() + " " + token : token;
                if (!WiderThan(joined, cellWidth, width)) {
                    buf.Length = 0;
                    buf.Append(joined);
                    break;
                }
                // The token is broken at a soft hyphen, the line ending with a
                // hyphen, as far along as fits (review of 11 October 2026, #21)
                String line = buf.ToString();
                if (line.Length > 0) {
                    line += " ";
                }
                if (TextBlock.SoftHyphenBreak(token, cellWidth, h => width(line + h),
                        out String head, out String rest)) {
                    lines.Add(line + head);
                    buf.Length = 0;
                    token = rest;
                    continue;
                }
                if (buf.Length > 0) {
                    lines.Add(Util.Trim(buf.ToString()));
                    buf.Length = 0;
                    continue;
                }
                // A token wider than the column starts a line of its own:
                // after the words before it, or the end of another such token,
                // it was "listic e" (5 October 2026). It is broken between its
                // characters, a character two chars when it is not of the
                // basic plane, and a line has at least one of them, even one
                // wider than the column. The rest is broken again, at a soft
                // hyphen if one fits: "1234<SHY>5678" was 123 / 4<SHY>56 / 78,
                // where TextBlock and TextFrame draw 123 / 4- / 567 / 8
                // (review of 12 October 2026, T4).
                // A token with no soft hyphen is broken in place, to its end:
                // the rest of it, copied for each line, made the time grow
                // with the square of its length.
                bool inPlace = token.IndexOf('\u00AD') == -1;
                int from = 0;
                while (true) {
                    int end = from;
                    while (end < token.Length) {
                        int next = end + Util.CharCount(token, end);
                        if (end > from && width(token.Substring(from, next - from)) > cellWidth) {
                            break;
                        }
                        end = next;
                    }
                    if (end == token.Length) {
                        // The rest, which fits, or a character wider than the column
                        buf.Append(token, from, end - from);
                        from = end;
                        break;
                    }
                    lines.Add(Util.Trim(token.Substring(from, end - from)));
                    from = end;
                    if (!inPlace) {
                        break;
                    }
                }
                if (from == token.Length) {
                    break;
                }
                token = token.Substring(from);
            }
        }
        lines.Add(Util.Trim(buf.ToString()));
        return lines;
    }

    /// <summary>
    /// Use this method to find out how many vertically stacked cell are needed after call to wrapAroundCellText.
    /// </summary>
    /// <returns>the number of vertical cells needed to wrap around the cell text.</returns>
    internal int GetNumVerCells(List<Cell> row, int index) {
        if (row[index].text == null) {
            return 1;
        }
        return WrapCellText(row, index).Count;
    }

    // The delimiter of the line: the commonest of a comma, a pipe and a tab.
    // The ones inside a quoted field are not counted, or a file whose values
    // hold commas could be split on the wrong character altogether.
    private String GetDelimiter(String str) {
        int comma = 0;
        int pipe = 0;
        int tab = 0;
        bool quoted = false;
        foreach (char ch in str) {
            if (ch == '"') {
                quoted = !quoted;
            } else if (quoted) {
                continue;
            } else if (ch == ',') {
                comma++;
            } else if (ch == '|') {
                pipe++;
            } else if (ch == '\t') {
                tab++;
            }
        }
        if (comma >= pipe) {
            if (comma >= tab) {
                return ",";
            }
            return "\t";
        } else {
            if (pipe >= tab) {
                return "|";
            }
            return "\t";
        }
    }

    /// <summary>Keeps only the columns with the specified indexes.</summary>
    public Table SetVisibleColumns(params int[] columns) {
        if (tableData.Count == 0) {
            return this;
        }
        if (columns.Length == 0) {
            throw new ArgumentException("The table has no visible column: name at least one.");
        }
        int count = 0;
        foreach (List<Cell> row in tableData) {
            count = Math.Max(count, row.Count);
        }
        foreach (int column in columns) {
            if (column < 0 || column >= count) {
                throw new ArgumentException("The table has no row or column at the index " + column + ".");
            }
        }
        List<List<Cell>> list = new List<List<Cell>>();
        List<int> visible = new List<int>(columns);
        foreach (List<Cell> row in tableData) {
            List<Cell> row2 = new List<Cell>();
            for (int i = 0; i < row.Count; i++) {
                if (visible.Contains(i)) {
                    row2.Add(row[i]);
                }
            }
            list.Add(row2);
        }
        tableData = list;
        return this;
    }

    /// <summary>Sets the top margin on the first page when the table spans several pages.</summary>
    public Table SetFirstPageTopMargin(float firstPageTopMargin) {
        this.firstPageTopMargin = firstPageTopMargin;
        return this;
    }
}   // End of Table.cs
}   // End of namespace PDFjet.NET
