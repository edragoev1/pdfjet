/*
 * Table.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.io.BufferedInputStream;
import java.io.FileInputStream;
import java.io.IOException;
import java.util.*;

/**
 * Used to create table objects and draw them on a page. A Table is for
 * cells that need more than a line of text: text that wraps, an image, a
 * barcode or a chart in a cell, cells that span columns or rows, page
 * totals, a style for each cell. For a long table of plain one-line rows,
 * BigTable is faster and keeps its memory flat.
 *
 * Please see Example_20.
 */
public class Table implements Drawable {
    private List<List<Cell>> tableData;
    private int numOfHeaderRows = 1;
    private int numOfFooterRows = 0;
    // The index of the next row to draw, or -1 when all rows are drawn.
    private int rendered = 1;
    // True once the header rows are drawn: they are TH cells the first time,
    // even when no row of the body fits under them on that page.
    private boolean headerDrawn = false;
    // True when each cell strokes its own borders, as setJoinedBorders(false)
    // asks, rather than the table joining them into continuous lines.
    private boolean separateBorders = false;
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
    // The height of each row as it is drawn, measured once for each drawOn,
    // after the text is wrapped and the spans are worked out, rather than
    // for each page: a table of 2,546 pages measured its 124,716 rows on
    // every one of them.
    private float[] heights;
    // The color of every other row of the body, as a 0xRRGGBB value, or
    // Cell.NO_COLOR; and the rows it colors, found where the heights are.
    private int alternateRowColor = Cell.NO_COLOR;
    private boolean[] striped;
    // The width setWidth gives the table, or 0, and the percentages of it that
    // setColumnWidthsInPercent gives the columns, or null.
    private float tableWidth;
    private float[] columnPercents;
    // The numbers of the columns that setPageSum, setRunningSum and
    // setBroughtForwardSum add up, read once for each drawOn by column and
    // decimals, or null when the table is not being drawn: they were read
    // again for every page, which took 33 seconds for 40,000 rows.
    private Map<Integer, ColumnSums> columnSums;
    // The height of the header rows, wrapped, that getTotalHeight measures.
    float wrappedHeaderHeight;
    // The row the page being drawn breaks before, when the rows on it are
    // closed with a line under them, or -1.
    private int closeAt = -1;

    // The number of each row of a column, in units of the decimals, and their
    // sums from the first row to each row.
    private static final class ColumnSums {
        long[] values;
        long[] sums;        // The sum of the values before each row, and of them all
        // Whether no sum of values can have more than 18 digits, which the sum
        // of their magnitudes does not: the sum of the rows between two is
        // then the difference of the sums up to them.
        boolean exact = true;
    }

    /**
     * Create a table object.
     */
    public Table() {
        tableData = new ArrayList<List<Cell>>();
    }

    /**
     * Creates a table from a text file with comma, pipe or tab separated values.
     * The first line is the header row and uses f1; the other lines use f2.
     * Every row gets as many cells as the first line has fields. A quoted field
     * is read as RFC 4180 reads it, and a line break inside one goes on to the
     * next line of the file and is drawn as a space.
     *
     * @param f1 the font for the header row.
     * @param f2 the font for the other rows.
     * @param fileName the file name.
     * @throws IOException if the file cannot be read.
     */
    public Table(Font f1, Font f2, String fileName) throws IOException {
        tableData = new ArrayList<List<Cell>>();
        UTF8.LineReader reader = new UTF8.LineReader(
                new BufferedInputStream(new FileInputStream(fileName)));
        try {
            String delimiter = null;
            int numberOfFields = 0;
            int lineNumber = 0;
            String line;
            while ((line = reader.readLine()) != null) {
                if (lineNumber == 0) {
                    // A byte order mark at the start of the file is not part of the text.
                    if (line.startsWith("\uFEFF")) {
                        line = line.substring(1);
                    }
                    delimiter = getDelimiter(line);
                }
                List<Cell> row = new ArrayList<Cell>();
                // The empty fields at the end of the line are kept, a quoted
                // field holds its delimiters instead of being cut at them, and
                // its line breaks, which go on to the next lines, are spaces.
                String[] fields = Util.readRecord(line, reader, delimiter);
                if (lineNumber == 0) {
                    numberOfFields = fields.length;
                }
                for (String field : fields) {
                    if (lineNumber == 0) {
                        row.add(new Cell(f1, field));
                    } else {
                        row.add(new Cell(f2, field));
                    }
                }
                if (row.size() > numberOfFields) {
                    List<Cell> row2 = new ArrayList<Cell>();
                    for (int i = 0; i < numberOfFields; i++) {
                        row2.add(row.get(i));
                    }
                    tableData.add(row2);
                } else if (row.size() < numberOfFields) {
                    int diff = numberOfFields - row.size();
                    for (int i = 0; i < diff; i++) {
                        row.add(new Cell(f2, ""));
                    }
                    tableData.add(row);
                } else {
                    tableData.add(row);
                }
                lineNumber++;
            }
        } finally {
            reader.close();
        }
    }

    /**
     * Sets the location (x, y) of the top left corner of this table on the page.
     *
     * @param x the x coordinate of the top left point of the table.
     * @param y the y coordinate of the top left point of the table.
     * @return this Table object.
     */
    public Table setLocation(float x, float y) {
        this.x1 = x;
        this.y1 = y;
        return this;
    }

    /**
     * Sets the bottom margin for this table.
     *
     * @param bottomMargin the margin.
     * @return this Table object.
     */
    public Table setBottomMargin(float bottomMargin) {
        this.bottomMargin = bottomMargin;
        return this;
    }

    /**
     * Sets the table data.
     *
     * The table data is a perfect grid of cells.
     * All cell should be an unique object and you can not reuse blank cell objects.
     * Even if one or more cells have colspan bigger than zero the number of cells
     * in the row will not change.
     *
     * @param tableData the table data.
     * @return this Table object.
     */
    public Table setTableData(List<List<Cell>> tableData) {
        return setTableData(tableData, 0);
    }

    /**
     * Sets the table data and specifies the number of header rows in this data.
     * The header rows are drawn again at the top of every page.
     *
     * @param tableData       the table data.
     * @param numOfHeaderRows the number of header rows in this data.
     * @return this Table object.
     */
    public Table setTableData(List<List<Cell>> tableData, int numOfHeaderRows) {
        if (numOfHeaderRows < 0) {
            // -1 was the value of a table drawn whole, and nothing was drawn
            throw new IllegalArgumentException("The number of header rows cannot be negative.");
        }
        this.tableData = tableData;
        this.numOfHeaderRows = numOfHeaderRows;
        this.rendered = numOfHeaderRows;
        this.headerDrawn = false;
        addCellsToCompleteTheGrid();
        if (tableWidth > 0f) {
            // The width and the percentages given before the data: they were
            // lost (the review of 30 October 2026)
            setWidth(tableWidth);
        }
        return this;
    }

    /**
     * Makes the last rows of the table data footer rows, which are drawn again
     * at the end of the table on every page, under the last row the page
     * holds, as the header rows are drawn again at the top. A page leaves room
     * for them. In a PDF/UA document they are rows of the table once, where
     * the table ends, and artifacts on the other pages.
     *
     * @param numOfFooterRows the number of footer rows at the end of the data.
     * @return this Table object.
     */
    public Table setNumberOfFooterRows(int numOfFooterRows) {
        this.numOfFooterRows = Math.max(0, numOfFooterRows);
        return this;
    }

    // The index of the first footer row, after the header rows and the rows
    // of the table.
    private int footerStart() {
        return Math.max(numOfHeaderRows, tableData.size() - numOfFooterRows);
    }

    // Adds empty cells to the rows that are shorter than the first row, or,
    // when the first row is empty, than the first row that is not, in the font
    // of its first cell: an empty row was drawn from its first cell (review of
    // 11 October 2026, #18).
    private void addCellsToCompleteTheGrid() {
        int first = 0;
        while (first < tableData.size() && tableData.get(first).isEmpty()) {
            first++;
        }
        if (first == tableData.size()) {
            // Rows of no cells are a table of no rows, which draws nothing.
            tableData = new ArrayList<List<Cell>>();
            return;
        }
        int numOfColumns = tableData.get(first).size();
        Font font = tableData.get(first).get(0).font;
        for (List<Cell> row : tableData) {
            int diff = numOfColumns - row.size();
            for (int i = 0; i < diff; i++) {
                row.add(new Cell(font, ""));
            }
        }
    }

    /**
     * Aligns to the right the cells whose text is a number, such as 1,234.50,
     * (1,234.50), -5 or 1.5E+3. The periods, commas and apostrophes are ignored,
     * and the number can be in parentheses.
     *
     * @return this Table object.
     */
    public Table rightAlignNumbers() {
        for (List<Cell> row : tableData) {
            for (Cell cell : row) {
                if (cell.text != null && isNumber(cell.text)) {
                    cell.setTextAlignment(Alignment.RIGHT);
                }
            }
        }
        return this;
    }

    // Returns true if the text, without its periods, commas and apostrophes and
    // the parentheses around it, is an optional sign, ASCII digits and an
    // optional exponent, with optional spaces before and after.
    static boolean isNumber(String text) {
        String str = text;
        if (str.length() >= 2 && str.charAt(0) == '(' && str.charAt(str.length() - 1) == ')') {
            str = str.substring(1, str.length() - 1);
        }
        StringBuilder buf = new StringBuilder();
        for (int i = 0; i < str.length(); i++) {
            char ch = str.charAt(i);
            if (ch != '.' && ch != ',' && ch != '\'') {
                buf.append(ch);
            }
        }
        String number = buf.toString().trim();
        int i = 0;
        if (i < number.length() && (number.charAt(i) == '+' || number.charAt(i) == '-')) {
            i++;
        }
        int start = i;
        while (i < number.length() && number.charAt(i) >= '0' && number.charAt(i) <= '9') {
            i++;
        }
        if (i == start) {
            return false;
        }
        if (i < number.length() && (number.charAt(i) == 'e' || number.charAt(i) == 'E')) {
            i++;
            if (i < number.length() && (number.charAt(i) == '+' || number.charAt(i) == '-')) {
                i++;
            }
            start = i;
            while (i < number.length() && number.charAt(i) >= '0' && number.charAt(i) <= '9') {
                i++;
            }
            if (i == start) {
                return false;
            }
        }
        return i == number.length();
    }

    /**
     * Removes the horizontal lines between the rows from index1 to index2.
     *
     * @param index1 the index of the first specified row.
     * @param index2 the index of the second specified row.
     * @return this Table object.
     */
    public Table removeLineBetweenRows(int index1, int index2) {
        for (int i = index1; i < index2; i++) {
            List<Cell> row = tableData.get(i);
            for (Cell cell : row) {
                cell.setBorder(Border.BOTTOM, false);
            }
            row = tableData.get(i + 1);
            for (Cell cell : row) {
                cell.setBorder(Border.TOP, false);
            }
        }
        return this;
    }

    /**
     * Makes the cell of a footer row show the sum of its column over the rows
     * of each page: the page total. The numbers are read as rightAlignNumbers
     * reads them, with commas and apostrophes between the thousands and a
     * period before the decimals, and a cell that has no number is left out.
     * The sum has the number of decimals, rounded half away from zero, and
     * commas between the thousands. Until the table is drawn the cell has the
     * sum of all the rows, so that autoAdjustColumnWidths leaves room for it;
     * its text is not wrapped.
     *
     * @param row the index of a footer row, see setNumberOfFooterRows.
     * @param column the index of the column.
     * @param decimals the number of decimals, from 0 to 9.
     * @return this Table object.
     */
    public Table setPageSum(int row, int column, int decimals) {
        return setSum(row, column, decimals, Cell.PAGE_SUM);
    }

    /**
     * Makes the cell of a footer row show the sum of its column over all the
     * rows up to the end of each page: the total carried forward, which is
     * the total of the table on its last page. The numbers are read and the
     * sum is written as setPageSum reads and writes them.
     *
     * @param row the index of a footer row, see setNumberOfFooterRows.
     * @param column the index of the column.
     * @param decimals the number of decimals, from 0 to 9.
     * @return this Table object.
     */
    public Table setRunningSum(int row, int column, int decimals) {
        return setSum(row, column, decimals, Cell.RUNNING_SUM);
    }

    /**
     * Makes the cell of a header row show the sum of its column over all the
     * rows of the pages before: the total brought forward, which the cell that
     * setRunningSum marks shows at the end of the page before. A header row
     * with such a cell is drawn from the second page on, under the header
     * rows above it, and not on the first page, which has nothing to bring
     * forward; in a PDF/UA document it is an artifact, as the header rows are
     * on those pages. The numbers are read and the sum is written as
     * setPageSum reads and writes them.
     *
     * @param row the index of a header row, see setTableData.
     * @param column the index of the column.
     * @param decimals the number of decimals, from 0 to 9.
     * @return this Table object.
     */
    public Table setBroughtForwardSum(int row, int column, int decimals) {
        return setSum(row, column, decimals, Cell.BROUGHT_FORWARD_SUM);
    }

    private Table setSum(int row, int column, int decimals, int kind) {
        if (row < 0 || row >= tableData.size() || column < 0 || column >= tableData.get(row).size()) {
            return this;
        }
        int places = Math.max(0, Math.min(9, decimals));
        Cell cell = tableData.get(row).get(column);
        cell.properties = (cell.properties & ~Cell.SUM_BITS) | kind | (places << Cell.SUM_DECIMALS);
        int end = (kind == Cell.BROUGHT_FORWARD_SUM) ? footerStart() : Math.min(row, footerStart());
        cell.setText(formatSum(sumOf(column, numOfHeaderRows, end, places), places));
        return this;
    }

    // Writes the sums in the cells of the rows from start to stop that
    // setPageSum, setRunningSum and setBroughtForwardSum mark: those of the
    // rows of the page, from first to end, those of all the rows to end, and
    // those of all the rows before first.
    private void setSums(int start, int stop, int first, int end) {
        for (int r = start; r < stop && r < tableData.size(); r++) {
            List<Cell> row = tableData.get(r);
            for (int j = 0; j < row.size(); j++) {
                Cell cell = row.get(j);
                int kind = cell.properties & Cell.SUM_KIND;
                if (kind != 0) {
                    int places = (cell.properties >> Cell.SUM_DECIMALS) & 0xF;
                    int from = (kind == Cell.PAGE_SUM) ? first : numOfHeaderRows;
                    int to = (kind == Cell.BROUGHT_FORWARD_SUM) ? first : end;
                    cell.setText(formatSum(sumOf(j, from, to, places), places));
                }
            }
        }
    }

    private void setFooterSums(int first, int end) {
        setSums(footerStart(), tableData.size(), first, end);
    }

    // True when the row, or the row whose wrapped text it holds, has a cell
    // that brings a total forward, which the first page does not draw.
    private boolean isBroughtForwardRow(int r) {
        while (r > 0 && isContinuation(r)) {
            r--;
        }
        for (Cell cell : tableData.get(r)) {
            if ((cell.properties & Cell.SUM_KIND) == Cell.BROUGHT_FORWARD_SUM) {
                return true;
            }
        }
        return false;
    }

    // The largest sum, and number, in units of the decimals: 18 digits.
    private static final long MAX_SUM = 999999999999999999L;

    // The sum of the numbers in the column of the rows from first to end, in
    // units of the decimals. A number that would take the sum past 18 digits
    // is left out.
    private long sumOf(int column, int first, int end, int decimals) {
        first = Math.max(0, first);
        end = Math.min(end, tableData.size());
        if (first >= end) {
            return 0L;
        }
        Integer key = column * 16 + decimals;
        ColumnSums sums = (columnSums == null) ? null : columnSums.get(key);
        if (sums == null) {
            sums = readColumn(column, decimals);
            if (columnSums != null) {
                columnSums.put(key, sums);
            }
        }
        if (sums.exact) {
            return sums.sums[end] - sums.sums[first];
        }
        long sum = 0L;
        for (int r = first; r < end; r++) {
            long value = sums.values[r];
            if (Math.abs(sum + value) <= MAX_SUM) {
                sum += value;
            }
        }
        return sum;
    }

    // Reads the number of each row of the column, in units of the decimals: 0
    // for a cell that has no number, or that a cell above it covers. A cell is
    // read once, from its whole text, and the lines it wraps into add nothing:
    // they were read as numbers, and 1,234,567.89 wrapped in a narrow column
    // added 567.89 (the review of 30 October 2026).
    private ColumnSums readColumn(int column, int decimals) {
        int rows = tableData.size();
        ColumnSums sums = new ColumnSums();
        sums.values = new long[rows];
        sums.sums = new long[rows + 1];
        long magnitude = 0L;
        for (int r = 0; r < rows; r++) {
            sums.sums[r + 1] = sums.sums[r];
            List<Cell> row = tableData.get(r);
            if (column >= row.size()) {
                continue;
            }
            Cell cell = row.get(column);
            if ((cell.properties & (Cell.COVERED | Cell.CONTINUED)) != 0 || cell.text == null) {
                continue;
            }
            Long value = numberOf((cell.wholeText != null) ? cell.wholeText : cell.text, decimals);
            if (value != null) {
                sums.values[r] = value;
                if (sums.exact) {
                    // A value is at most MAX_SUM, so the sums cannot overflow
                    // before they are found to be past it.
                    magnitude += Math.abs(value);
                    sums.exact = magnitude <= MAX_SUM;
                    sums.sums[r + 1] += value;
                }
            }
        }
        return sums;
    }

    /**
     * Returns the number the text is, in units of the decimals, rounded half
     * away from zero, or null when the text is not a number, as isNumber
     * reads it, has more than one period, or is more than 18 digits in those
     * units. Commas and apostrophes are between the thousands, a period is
     * before the decimals, and parentheses make a number negative.
     */
    static Long numberOf(String text, int decimals) {
        if (!isNumber(text)) {
            return null;
        }
        String str = text;
        boolean negative = false;
        if (str.length() >= 2 && str.charAt(0) == '(' && str.charAt(str.length() - 1) == ')') {
            str = str.substring(1, str.length() - 1);
            negative = true;
        }
        StringBuilder buf = new StringBuilder();
        for (int i = 0; i < str.length(); i++) {
            char ch = str.charAt(i);
            if (ch != ',' && ch != '\'') {
                buf.append(ch);
            }
        }
        str = buf.toString().trim();
        if (str.charAt(0) == '+' || str.charAt(0) == '-') {
            negative ^= (str.charAt(0) == '-');
            str = str.substring(1);
        }
        int exponent = 0;
        int e = Math.max(str.indexOf('e'), str.indexOf('E'));
        if (e != -1) {
            String digits = str.substring(e + 1);
            int sign = 1;
            if (digits.charAt(0) == '+' || digits.charAt(0) == '-') {
                sign = (digits.charAt(0) == '-') ? -1 : 1;
                digits = digits.substring(1);
            }
            if (digits.length() > 4 || digits.indexOf('.') != -1) {
                return null;
            }
            exponent = sign * Integer.parseInt(digits);
            str = str.substring(0, e);
        }
        int point = str.indexOf('.');
        if (point != str.lastIndexOf('.')) {
            return null;
        }
        String fraction = (point == -1) ? "" : str.substring(point + 1);
        String digits = (point == -1) ? str : str.substring(0, point) + fraction;
        // A space inside the number, as in ". 5", is not in a number: isNumber
        // reads past it, and the parse threw on it (review of 11 October 2026,
        // #15)
        for (int i = 0; i < digits.length(); i++) {
            if (digits.charAt(i) < '0' || digits.charAt(i) > '9') {
                return null;
            }
        }
        int start = 0;
        while (start < digits.length() && digits.charAt(start) == '0') {
            start++;
        }
        digits = digits.substring(start);
        if (digits.isEmpty()) {
            return 0L;
        }
        // The number is the digits times 10 to the shift, in units of the
        // decimals.
        int shift = exponent - fraction.length() + decimals;
        long value;
        if (shift >= 0) {
            if (digits.length() + shift > 18) {
                return null;
            }
            value = Long.parseLong(digits);
            for (int i = 0; i < shift; i++) {
                value *= 10;
            }
        } else {
            int keep = digits.length() + shift;
            if (keep < 0) {
                return 0L;
            }
            if (keep > 18) {
                return null;
            }
            value = (keep == 0) ? 0L : Long.parseLong(digits.substring(0, keep));
            if (digits.charAt(keep) >= '5') {
                value++;
            }
            if (value > MAX_SUM) {
                return null;
            }
        }
        return negative ? -value : value;
    }

    /**
     * Returns the sum in units of the decimals as text: the decimals after a
     * period, and commas between the thousands.
     */
    static String formatSum(long sum, int decimals) {
        StringBuilder digits = new StringBuilder(String.valueOf(Math.abs(sum)));
        while (digits.length() <= decimals) {
            digits.insert(0, '0');
        }
        int point = digits.length() - decimals;
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < point; i++) {
            if (i > 0 && (point - i) % 3 == 0) {
                text.append(',');
            }
            text.append(digits.charAt(i));
        }
        if (decimals > 0) {
            text.append('.').append(digits, point, digits.length());
        }
        return (sum < 0) ? "-" + text : text.toString();
    }

    /**
     * Keeps the row with the specified index on the same page as the next
     * row, as a heading row is kept with the rows under it: a page break does
     * not fall between them, and moves both to the next page. Rows kept with
     * the next one one after another are kept together, unless together they
     * are taller than a page. Call it before the table is drawn.
     *
     * @param index the index of the row.
     * @return this Table object.
     */
    public Table keepRowWithNext(int index) {
        if (index >= 0 && index < tableData.size()) {
            for (Cell cell : tableData.get(index)) {
                cell.properties |= Cell.KEPT_WITH_NEXT;
            }
        }
        return this;
    }

    /**
     * Sets the text alignment of a column, as setTextAlignmentInColumn does,
     * by the name BigTable gives it, so that either table takes the call.
     * Call it after setData: it aligns the cells the column has.
     *
     * @param column    the index of the column.
     * @param alignment Alignment.LEFT, Alignment.RIGHT, Alignment.CENTER or
     *                  Alignment.JUSTIFY.
     * @return this Table object.
     */
    public Table setTextAlignment(int column, Alignment alignment) {
        return setTextAlignmentInColumn(column, alignment);
    }

    /**
     * Sets the text alignment in the specified column.
     *
     * @param index     the index of the specified column.
     * @param alignment the specified alignment. Supported values: Alignment.LEFT,
     *                  Alignment.RIGHT, Alignment.CENTER and Alignment.JUSTIFY.
     * @return this Table object.
     */
    public Table setTextAlignmentInColumn(int index, Alignment alignment) {
        for (List<Cell> row : tableData) {
            if (index < row.size()) {
                Cell cell = row.get(index);
                cell.setTextAlignment(alignment);
                if (cell.getTextBlock() != null) {
                    cell.getTextBlock().setTextAlignment(alignment);
                }
            }
        }
        return this;
    }

    /**
     * Sets the color of the text in the specified column.
     *
     * @param index the index of the specified column.
     * @param color the color specified as an integer.
     * @return this Table object.
     */
    public Table setTextColorInColumn(int index, int color) {
        for (List<Cell> row : tableData) {
            if (index < row.size()) {
                Cell cell = row.get(index);
                cell.setTextColor(color);
                if (cell.getTextBlock() != null) {
                    cell.getTextBlock().setTextColor(color);
                }
            }
        }
        return this;
    }

    /**
     * Sets the font and the font size of the cells in the specified column.
     *
     * @param index the column index.
     * @param font  the font.
     * @return this Table object.
     */
    public Table setFontInColumn(int index, Font font) {
        for (List<Cell> row : tableData) {
            if (index < row.size()) {
                Cell cell = row.get(index);
                cell.setFont(font).setFontSize(font.getSize());
                if (cell.getTextBlock() != null) {
                    cell.getTextBlock().setFont(font).setFontSize(font.getSize());
                }
            }
        }
        return this;
    }

    /**
     * Sets the color of the text in the specified row.
     *
     * @param index the index of the specified row.
     * @param color the color specified as an integer.
     * @return this Table object.
     */
    public Table setTextColorInRow(int index, int color) {
        if (index < tableData.size()) {
            List<Cell> row = tableData.get(index);
            for (Cell cell : row) {
                cell.setTextColor(color);
                if (cell.getTextBlock() != null) {
                    cell.getTextBlock().setTextColor(color);
                }
            }
        }
        return this;
    }

    /**
     * Sets the font and the font size of the cells in the specified row.
     *
     * @param index the row index.
     * @param font  the font.
     * @return this Table object.
     */
    public Table setFontInRow(int index, Font font) {
        if (index < tableData.size()) {
            List<Cell> row = tableData.get(index);
            for (Cell cell : row) {
                cell.setFont(font).setFontSize(font.getSize());
                if (cell.getTextBlock() != null) {
                    cell.getTextBlock().setFont(font).setFontSize(font.getSize());
                }
            }
        }
        return this;
    }

    /**
     * Colors every other row of the body of the table, the second, the fourth
     * and so on, counting the rows of the data and not those of each page, as
     * BigTable.setShadingColor shades its rows. The lines a row wraps into
     * have its color, and a cell with a background of its own keeps it; the
     * header and the footer rows are not striped. Color.transparent turns the
     * stripes off.
     *
     * @param color the color as a 0xRRGGBB value, for example Color.whitesmoke.
     * @return this Table object.
     */
    public Table setAlternateRowColor(int color) {
        this.alternateRowColor = (color == Color.transparent) ? Cell.NO_COLOR : color & 0xFFFFFF;
        return this;
    }

    /**
     * Colors every other row of the body of the table, as setAlternateRowColor(int)
     * does, with a color of red, green and blue values from 0 to 1. null
     * turns the stripes off.
     *
     * @param color the red, green and blue values.
     * @return this Table object.
     */
    public Table setAlternateRowColor(float[] color) {
        this.alternateRowColor = Util.toPackedRGB(color);
        return this;
    }

    // The rows of the body that setAlternateRowColor colors: the second row of
    // the data, the fourth and so on, with the lines each wraps into.
    private boolean[] getStripedRows() {
        if (alternateRowColor == Cell.NO_COLOR) {
            return null;
        }
        boolean[] rows = new boolean[tableData.size()];
        int count = 0;
        for (int r = numOfHeaderRows; r < footerStart(); r++) {
            if (!isContinuation(r)) {
                count++;
            }
            rows[r] = (count % 2 == 0);
        }
        return rows;
    }

    /**
     * Sets the font, the text color and the background color of the header
     * rows, the rows setTableData names, as setFontInRow and setTextColorInRow
     * set them for one row. Call it after setTableData and before
     * autoAdjustColumnWidths, which measures the text in the font.
     *
     * @param font the font, or null to keep the fonts of the cells.
     * @param textColor the text color, or Color.transparent to keep it.
     * @param backgroundColor the background color, or Color.transparent to keep it.
     * @return this Table object.
     */
    public Table setHeaderRowStyle(Font font, int textColor, int backgroundColor) {
        return setRowStyle(0, numOfHeaderRows, font, textColor, backgroundColor);
    }

    /**
     * Sets the font, the text color and the background color of the footer
     * rows, the rows setNumberOfFooterRows names, as setHeaderRowStyle sets
     * those of the header rows. Call it after setNumberOfFooterRows.
     *
     * @param font the font, or null to keep the fonts of the cells.
     * @param textColor the text color, or Color.transparent to keep it.
     * @param backgroundColor the background color, or Color.transparent to keep it.
     * @return this Table object.
     */
    public Table setFooterRowStyle(Font font, int textColor, int backgroundColor) {
        int start = (numOfFooterRows > 0) ? footerStart() : tableData.size();
        return setRowStyle(start, tableData.size(), font, textColor, backgroundColor);
    }

    private Table setRowStyle(int start, int end, Font font, int textColor, int backgroundColor) {
        for (int r = start; r < end && r < tableData.size(); r++) {
            if (font != null) {
                setFontInRow(r, font);
            }
            setTextColorInRow(r, textColor);
            if (backgroundColor != Color.transparent) {
                for (Cell cell : tableData.get(r)) {
                    cell.setBackgroundColor(backgroundColor);
                }
            }
        }
        return this;
    }

    /**
     * Sets the width of the table. The columns share it by the percentages
     * setColumnWidthsInPercent gives them, whichever of the two is called
     * first; without them, by the widths they have, as fitToWidth shares it.
     *
     * @param width the width of the table.
     * @return this Table object.
     */
    public Table setWidth(float width) {
        this.tableWidth = width;
        if (columnPercents != null) {
            applyColumnPercents();
            return this;
        }
        return fitToWidth(width);
    }

    /**
     * Gives the columns, from the first, their percentages of the width of the
     * table that setWidth sets, whichever of the two is called first. The
     * columns that have none share what is left of 100 equally, and the widths
     * are then made to add up to the width of the table, so percentages that
     * do not add up to 100 are shares of it. Text wraps to the widths.
     *
     * @param percents the percentages of the columns.
     * @return this Table object.
     */
    public Table setColumnWidthsInPercent(float... percents) {
        this.columnPercents = percents.clone();
        if (tableWidth > 0f) {
            applyColumnPercents();
        }
        return this;
    }

    private void applyColumnPercents() {
        if (tableData.isEmpty()) {
            return;
        }
        int columns = tableData.get(0).size();
        float[] shares = new float[columns];
        float given = 0f;
        int rest = columns;
        for (int i = 0; i < columns && i < columnPercents.length; i++) {
            shares[i] = Math.max(0f, columnPercents[i]);
            given += shares[i];
            rest--;
        }
        float each = (rest > 0) ? Math.max(0f, 100f - given) / rest : 0f;
        float total = given + each * rest;
        if (total <= 0f) {
            // Percentages that are all 0 share the width equally, as columns
            // with none do.
            for (int i = 0; i < columns; i++) {
                setColumnWidth(i, tableWidth / columns);
            }
            return;
        }
        for (int i = 0; i < columns; i++) {
            float share = (i < columnPercents.length) ? shares[i] : each;
            setColumnWidth(i, tableWidth * share / total);
        }
    }

    /**
     * Makes the table the width given, sharing it among the columns by the
     * widths they have: after autoAdjustColumnWidths, by the text each holds.
     * Text wraps to the widths.
     *
     * @param width the width of the table.
     * @return this Table object.
     */
    public Table fitToWidth(float width) {
        if (tableData.isEmpty()) {
            return this;
        }
        int columns = tableData.get(0).size();
        float total = 0f;
        for (int i = 0; i < columns; i++) {
            total += getColumnWidth(i);
        }
        if (total <= 0f) {
            return this;
        }
        float[] widths = new float[columns];
        for (int i = 0; i < columns; i++) {
            widths[i] = getColumnWidth(i) * width / total;
        }
        for (int i = 0; i < columns; i++) {
            setColumnWidth(i, widths[i]);
        }
        return this;
    }

    /**
     * Sets the width of the column with the specified index.
     *
     * @param index the index of specified column.
     * @param width the specified width.
     * @return this Table object.
     */
    public Table setColumnWidth(int index, float width) {
        for (List<Cell> row : tableData) {
            if (index < row.size()) {
                row.get(index).setWidth(width);
            }
        }
        return this;
    }

    /**
     * Returns the column width of the column at the specified index.
     *
     * @param index the index of the column.
     * @return the width of the column.
     */
    public float getColumnWidth(int index) {
        return getCellAt(0, index).getWidth();
    }

    /**
     * Returns the cell at the specified row and column.
     *
     * @param row the specified row.
     * @param col the specified column.
     *
     * @return the cell at the specified row and column.
     */
    public Cell getCellAt(int row, int col) {
        if (row >= 0) {
            return tableData.get(row).get(col);
        }
        return tableData.get(tableData.size() + row).get(col);
    }

    /**
     * Returns a list of cells for the specified row.
     *
     * @param index the index of the specified row.
     *
     * @return the list of cells.
     */
    public List<Cell> getRow(int index) {
        return tableData.get(index);
    }

    /**
     * Returns a list of cells for the specified column.
     *
     * @param index the index of the specified column.
     *
     * @return the list of cells.
     */
    public List<Cell> getColumn(int index) {
        List<Cell> column = new ArrayList<Cell>();
        for (List<Cell> row : tableData) {
            if (index < row.size()) {
                column.add(row.get(index));
            }
        }
        return column;
    }

    /**
     * Draws this table on the specified page.
     *
     * @param page the page to draw this table on.
     *
     * @return the x and y coordinates of the bottom right corner of the table.
     * @throws Exception If an input or output exception occurred
     */
    public float[] drawOn(Page page) throws Exception {
        if (tableData.isEmpty()) {
            return new float[] {x1, y1};    // An empty table draws nothing.
        }
        prepareToDraw();
        try {
            float[] xy = drawPage(page, 0);
            return new float[] {x1 + getWidth(), xy[1]};
        } finally {
            columnSums = null;
        }
    }

    /**
     * Draws this table on as many new pages as it needs.
     * The pages are created detached and added to the list; add them to the PDF afterwards.
     *
     * @param pdf the PDF document.
     * @param pages the list that receives the new pages.
     * @param pageSize the page size, for example Letter.PORTRAIT.
     * @return the x and y coordinates of the bottom right corner of the table on the last page.
     * @throws Exception if an input or output exception occurred.
     */
    public float[] drawOn(PDF pdf, List<Page> pages, PageSize pageSize) throws Exception {
        return drawOn(pdf, null, pages, pageSize);
    }

    /**
     * Draws this table as drawOn(pdf, pages, pageSize) does, starting on first:
     * a page that has other content above the table, such as a heading, which
     * setFirstPageTopMargin puts the table under. The next pages are new, and
     * are added to the list; first is not.
     *
     * @param pdf the PDF document.
     * @param first the page the table starts on.
     * @param pages the list that receives the new pages.
     * @param pageSize the page size, for example Letter.PORTRAIT.
     * @return the x and y coordinates of the bottom right corner of the table on the last page.
     * @throws Exception if an input or output exception occurred.
     */
    public float[] drawOn(PDF pdf, Page first, List<Page> pages, PageSize pageSize) throws Exception {
        if (tableData.isEmpty()) {
            return new float[] {x1, y1};    // An empty table needs no page.
        }
        prepareToDraw();
        try {
            // A table with no rows left to draw needs no page, and ends where it starts.
            float[] xy = new float[] {x1, y1};
            int pageNumber = startsOnNextPage(first, pageSize) ? 2 : 1;
            while (hasMoreData()) {
                Page page = first;
                if (pageNumber > 1 || first == null) {
                    page = new Page(pdf, pageSize, Page.DETACHED);
                    pages.add(page);
                }
                xy = drawPage(page, pageNumber);
                pageNumber++;
            }
            return new float[] {x1 + getWidth(), xy[1]};
        } finally {
            columnSums = null;
        }
    }

    // Readies the table for drawing: wraps the text of the cells, spans the
    // rows, closes the borders of the last column and row, and works out the
    // heights of the rows and the stripes, with no column sums yet.
    private void prepareToDraw() throws Exception {
        wrapAroundCellText();
        applyRowSpans();
        setRightBorderOnLastColumn();
        setBottomBorderOnLastRow();
        heights = getRowHeights();
        striped = getStripedRows();
        columnSums = new HashMap<Integer, ColumnSums>();
    }

    // Draws the header rows and the rows that fit on the page under them. The
    // borders of the cells are written when the page is done, as continuous
    // lines, unless the page strokes with a dash pattern, which would go on
    // from one cell to the next and look different.
    private float[] drawPage(Page page, int pageNumber) throws Exception {
        if (page == null || separateBorders || !page.strokeDashPattern.equals("[] 0")) {
            return drawTableRows(page, drawHeaderRows(page, pageNumber));
        }
        TableLines outer = page.tableLines;
        TableLines lines = new TableLines();
        page.tableLines = lines;
        try {
            float[] xy = drawTableRows(page, drawHeaderRows(page, pageNumber));
            lines.flush(page);
            return xy;
        } finally {
            page.tableLines = outer;
        }
    }

    // Returns the height of the header rows.
    private float headerHeight() {
        float height = 0f;
        for (int r = 0; r < numOfHeaderRows && r < heights.length; r++) {
            height += heights[r];
        }
        return height;
    }

    // Returns true when the header rows are drawn again at the top of the next
    // pages: unless they take more than half of the page under the top of the
    // table, where they would leave a line or two of the body to each page and
    // the table would run to hundreds of them (found by fuzzing, 8 October
    // 2026). Such a header is drawn on the first page alone.
    private boolean repeatsHeaderOn(Page page) {
        if (page == null) {
            return true;
        }
        return headerHeight() <= (page.height - bottomMargin - y1) / 2f;
    }

    // Returns true when the header and the footer rows do not fit on the first
    // page, under its top margin, and do on the next: the table starts there, as
    // a first row that does not fit does.
    private boolean startsOnNextPage(Page first, PageSize pageSize) {
        if (firstPageTopMargin <= 0f) {
            return false;
        }
        float height = (first != null) ? first.height : pageSize.getHeight();
        float rows = headerHeight();
        for (int r = footerStart(); r < heights.length; r++) {
            rows += heights[r];
        }
        return firstPageTopMargin + rows > height && y1 + rows <= height;
    }

    private float[] drawHeaderRows(Page page, int pageNumber) throws Exception {
        float x = x1;
        float y = y1;
        if (pageNumber == 1 && firstPageTopMargin > 0f) {
            y = firstPageTopMargin;
        }
        // In a PDF/UA document the table is a Table element, which the rows
        // drawn on the next pages go on adding to. The header rows are TH
        // cells the first time they are drawn, and artifacts on the next pages.
        boolean first = (rendered == numOfHeaderRows) && !headerDrawn;
        if (page != null && (first || structElement == null)) {
            structElement = page.addStructElement(
                    page.structParent, StructElem.TABLE, null, true);
        }
        if (page != null && !first && !repeatsHeaderOn(page)) {
            return new float[] {x, y};
        }
        float height = 0f;
        for (int i = 0; i < numOfHeaderRows && i < tableData.size(); i++) {
            if (!(first && isBroughtForwardRow(i))) {
                height += this.heights[i];
            }
        }
        checkFits(page, "header", y, height);
        if (page != null && !first && numOfHeaderRows > 0) {
            page.addArtifactBMC();
        }
        float[] heights = this.heights;
        // The rows that bring a total forward are drawn from the second page
        // on, with the total of the rows before the page.
        int last = -1;
        for (int i = 0; i < numOfHeaderRows && i < tableData.size(); i++) {
            if (!(first && isBroughtForwardRow(i))) {
                last = i;
            }
        }
        if (rendered != -1) {
            setSums(0, numOfHeaderRows, rendered, rendered);
        }
        for (int i = 0; i < numOfHeaderRows && i < tableData.size(); i++) {
            if (first && isBroughtForwardRow(i)) {
                continue;
            }
            List<Cell> row = tableData.get(i);
            if (page != null) {
                if (i == last) {
                    // A line under the header, below the cells that have lines:
                    // a table without lines has none.
                    for (Cell cell : row) {
                        if ((cell.properties & Border.ALL) != 0) {
                            cell.setBorder(Border.BOTTOM, true);
                        }
                    }
                }
                drawRow(page, row, x, y, heights, i, heights.length, first ? StructElem.TH : null);
            }
            y += heights[i];
        }
        if (page != null && !first && numOfHeaderRows > 0) {
            page.addEMC();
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
    private void drawRow(Page page, List<Cell> row, float x, float y, float[] heights,
            int rowIndex, int pageEnd, StructElem cellStructure) throws Exception {
        StructElement parent = page.structParent;
        boolean tagged = (structElement != null && cellStructure != null);
        boolean continued = (row.get(0).properties & Cell.CONTINUED) != 0;
        StructElement rowElement = null;
        if (tagged && !continued && !allCovered(row)) {
            rowElement = page.addStructElement(structElement, StructElem.TR, null);
            if (cellElements == null || cellElements.length != row.size()) {
                cellElements = new StructElement[row.size()];
            }
        }
        int i = 0;
        while (i < row.size()) {
            Cell cell = row.get(i);
            int colspan = colSpanIn(row, i);
            boolean covered = (cell.properties & Cell.COVERED) != 0;
            if (tagged && !covered) {
                if (!continued) {
                    cellElements[i] = page.addStructElement(rowElement, cellStructure,
                            getAttributes(cellStructure, colspan, tableRowsSpanned(rowIndex, cell.rowsSpanned)));
                }
                page.structParent = (cellElements != null && i < cellElements.length) ?
                        cellElements[i] : null;
            }
            float w = 0f;
            for (int j = 0; j < colspan; j++) {
                w += row.get(i++).getWidth();
            }
            if (!covered) {
                // A cell that spans rows is as tall as all the rows it covers
                // on this page.
                float cellHeight = 0f;
                int end = Math.min(Math.min(rowIndex + cell.rowsSpanned, heights.length),
                        Math.max(pageEnd, rowIndex + 1));
                for (int r = rowIndex; r < end; r++) {
                    cellHeight += heights[r];
                }
                page.setBrushColor(cell.textColor);
                // A row of the body that is striped colors the cells that
                // have no background of their own, while they are drawn.
                boolean stripe = striped != null && rowIndex < striped.length && striped[rowIndex]
                        && cell.backgroundColor == Cell.NO_COLOR;
                if (stripe) {
                    cell.backgroundColor = alternateRowColor;
                }
                StructElement mcidParent = page.mcidParent;
                boolean grouped = tagged && cell.text != null &&
                        cellParagraph(page, rowIndex, i - colspan, continued);
                boolean close = closesPage(cell, rowIndex, i - colspan, end, pageEnd);
                if (close) {
                    cell.properties |= Border.BOTTOM;
                }
                cell.drawOn(page, x, y, w, cellHeight);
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
    private boolean closesPage(Cell cell, int r, int column, int end, int pageEnd) {
        return closeAt != -1 && pageEnd == closeAt && end == closeAt
                && (cell.properties & Border.ALL) != 0
                && (cell.properties & Border.BOTTOM) == 0
                && spanAbove(r, column) == -1;
    }

    // Makes the cell's element, its TD or TH, the element of the marked content
    // of its text, every line of it, as a BigTable cell holds its text: a screen
    // reader reads the cell as one, and the PDF has no P of each cell, which was a
    // third of a large tagged table (7 December 2026). The lines of a wrapped cell
    // were each a P of their own before 5 October 2026 (the review of PDFjet
    // Forms), and then one P. An element is of one page, so the lines that go on
    // to the next page are a P of the cell there. Returns whether the page's
    // marked content goes to an element of the cell.
    private boolean cellParagraph(Page page, int r, int i, boolean continued) {
        int columns = tableData.get(r).size();
        if (cellParagraphs == null || cellParagraphs.length != columns) {
            cellParagraphs = new StructElement[columns];
            cellParagraphPages = new Page[columns];
        }
        StructElement element = cellParagraphs[i];
        if (!continued || element == null || cellParagraphPages[i] != page) {
            if (!continued && cellElements != null && i < cellElements.length) {
                element = cellElements[i];
            } else {
                element = page.addStructElement(page.structParent, StructElem.P, null);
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
    private static boolean allCovered(List<Cell> row) {
        for (Cell cell : row) {
            if ((cell.properties & Cell.COVERED) == 0) {
                return false;
            }
        }
        return !row.isEmpty();
    }

    // The number of rows of the table, its TR elements, that a cell spanning
    // count rows of the drawing from the row covers: the rows of the wrapped
    // text of a row are not rows of the table, and neither is a row every cell
    // of which a cell above it covers.
    private int tableRowsSpanned(int r, int count) {
        if (count < 2) {
            return count;
        }
        int rows = 0;
        for (int s = r; s < r + count && s < tableData.size(); s++) {
            if (!isContinuation(s) && !allCovered(tableData.get(s))) {
                rows++;
            }
        }
        return rows;
    }

    // The attributes of a table cell element: the scope of a header cell and
    // the number of rows and columns a cell spans, or null when it has none.
    private static String getAttributes(StructElem cellStructure, int colspan, int rowspan) {
        StringBuilder spans = new StringBuilder();
        if (colspan > 1) {
            spans.append(" /ColSpan ").append(colspan);
        }
        if (rowspan > 1) {
            spans.append(" /RowSpan ").append(rowspan);
        }
        if (cellStructure == StructElem.TH) {
            return "<</O /Table /Scope /Column" + spans + ">>";
        }
        return (spans.length() > 0) ? "<</O /Table" + spans + ">>" : null;
    }

    // Draws the rows from the next row to draw, as many as fit on the page,
    // and the footer rows under them. With no page it measures them all and
    // leaves the next row to draw as it is.
    private float[] drawTableRows(Page page, float[] xy) throws Exception {
        float x = xy[0];
        float y = xy[1];
        float[] heights = this.heights;
        int footer = footerStart();
        boolean done = (rendered == -1);
        int first = done ? footer : rendered;
        // Where the rows start on the next pages, under the header rows.
        float top = y1;
        if (repeatsHeaderOn(page)) {
            top += headerHeight();
        }
        // Where the rows end on a page, over the footer rows.
        float bottom = (page == null) ? 0f : page.height - bottomMargin;
        for (int r = footer; r < tableData.size(); r++) {
            bottom -= heights[r];
        }
        // The rows of the page are found before any of them is drawn, so that
        // a cell that spans rows past the end of the page is drawn down to the
        // last row of the page, and goes on at the top of the next.
        int end = footer;
        boolean more = false;
        if (page != null) {
            int[] rows = rowsOnPage(first, footer, y, top, bottom);
            end = rows[0];
            more = (rows[1] != 0);
            // The rows of a page that the table goes on from are closed with
            // a line under them, as the end of the table is, the line the
            // first row of the next page draws over itself: the grid was open
            // at the bottom of every page but the last. A footer row draws
            // that line itself.
            closeAt = (more && footer == tableData.size() && endsWithLine()) ? end : -1;
            drawSpansFromAbove(page, x, y, first, end);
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
                    // margin is drawn, as before. The PDF fails, which throws
                    // here and makes complete() throw too.
                    rendered = -1; // Nothing more is drawn, and no more pages are asked for
                    page.pdf.fail(new IllegalStateException(String.format(Locale.ROOT,
                            "The row at index %d of the table is %.0f points tall, "
                            + "and runs off the page, which has %.0f points for it: a cell with a TextBlock, "
                            + "an image or another drawable is drawn whole and cannot be split across pages. "
                            + "Put the text in a text cell, which is split across pages, or make the cell smaller.",
                            r, heights[r], page.height - bottomMargin - top)));
                    closeAt = -1;
                    return new float[] {x, y};
                }
                drawRow(page, tableData.get(r), x, y, heights, r, end, StructElem.TD);
            }
            y += heights[r];
        }
        closeAt = -1;
        if (more) {
            rendered = end;
            setFooterSums(first, end);
            return new float[] {x, drawFooterRows(page, x, y, heights, false)};
        }
        if (!done) {
            // The rows of the table are all drawn, and the footer rows end it.
            setFooterSums(first, footer);
            y = drawFooterRows(page, x, y, heights, true);
        }
        if (page != null) {
            rendered = -1; // We are done!
        }
        return new float[] {x, y};
    }

    // The row after the rows from index that go on the page, where they start
    // at y and end at bottom, and 1 when rows before the footer are left for
    // the next page, where they start at top, or 0.
    private int[] rowsOnPage(int index, int footer, float y, float top, float bottom) {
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
            boolean keepSpans = (index >= cutSpansUntil);
            boolean keepLines = keepSpans && (index >= cutLinesUntil);
            boolean keepRows = keepLines && (index >= cutRowsUntil);
            int end = Math.min(rowGroupEnd(index, keepSpans, keepLines, keepRows), footer);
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
                    return new int[] {index, 1};
                }
            }
            for (int r = index; r < end; r++) {
                y += heights[r];
            }
            index = end;
        }
        return new int[] {index, 0};
    }

    // Draws, over the first row of a page, the rest of each cell of the page
    // before that spans rows down into it: its background and its borders, as
    // far as the row at pageEnd, which is on the next page. The text of the
    // cell was drawn with the cell on the page before.
    private void drawSpansFromAbove(Page page, float x, float y, int first, int pageEnd) {
        if (first >= pageEnd || first <= numOfHeaderRows) {
            return;     // The first page has no page before it.
        }
        List<Cell> row = tableData.get(first);
        boolean continued = isContinuation(first);
        int i = 0;
        while (i < row.size()) {
            int colspan = 1;
            float w = row.get(i).getWidth();
            if (continued || (row.get(i).properties & Cell.COVERED) != 0) {
                int s = spanAbove(first, i);
                if (s != -1) {
                    Cell cell = tableData.get(s).get(i);
                    colspan = colSpanIn(tableData.get(s), i);
                    w = 0f;
                    for (int j = i; j < i + colspan; j++) {
                        w += row.get(j).getWidth();
                    }
                    float h = 0f;
                    for (int r = first; r < Math.min(s + cell.rowsSpanned, pageEnd); r++) {
                        h += heights[r];
                    }
                    if (cell.backgroundColor != Cell.NO_COLOR) {
                        cell.drawBackground(page, x, y, w, h);
                    }
                    // A span that goes on to the next page as well is closed
                    // at the bottom of this one.
                    int end = Math.min(s + cell.rowsSpanned, pageEnd);
                    boolean close = closesPage(cell, s, i, end, pageEnd);
                    if (close) {
                        cell.properties |= Border.BOTTOM;
                    }
                    cell.drawBorders(page, x, y, w, h);
                    if (close) {
                        cell.properties &= ~Border.BOTTOM;
                    }
                }
            }
            x += w;
            i += colspan;
        }
    }

    // The row of the cell in the column that spans rows down over the row, or
    // -1 when there is none: the first cell above the row that is neither
    // covered nor in a row of wrapped text.
    private int spanAbove(int r, int column) {
        for (int s = r - 1; s >= 0; s--) {
            Cell cell = tableData.get(s).get(column);
            if ((cell.properties & Cell.COVERED) != 0 || isContinuation(s)) {
                continue;
            }
            return (cell.rowsSpanned > r - s) ? s : -1;
        }
        return -1;
    }

    // Draws the footer rows at y and returns the y under them. In a PDF/UA
    // document they are rows of the table where it ends, and artifacts on the
    // pages before.
    private float drawFooterRows(Page page, float x, float y, float[] heights, boolean last)
            throws Exception {
        int footer = footerStart();
        float height = 0f;
        for (int r = footer; r < tableData.size(); r++) {
            height += heights[r];
        }
        checkFits(page, "footer", y, height);
        if (page != null && !last && footer < tableData.size()) {
            page.addArtifactBMC();
        }
        for (int r = footer; r < tableData.size(); r++) {
            if (page != null) {
                if (r == footer) {
                    for (Cell cell : tableData.get(r)) {
                        cell.setBorder(Border.TOP, true);
                    }
                }
                drawRow(page, tableData.get(r), x, y, heights, r, heights.length,
                        last ? StructElem.TD : null);
            }
            y += heights[r];
        }
        if (page != null && !last && footer < tableData.size()) {
            page.addEMC();
        }
        return y;
    }

    // Fails the document, as a row of the body does, when the header or footer
    // rows of the height, drawn at y, run off the page: what did not fit was
    // lost with no error, a page total among it (the review of 30 October
    // 2026). Rows that only reach into the bottom margin are drawn, as those
    // of the body are.
    private void checkFits(Page page, String rows, float y, float height) {
        if (page == null || height <= 0f || y + height <= page.height) {
            return;
        }
        rendered = -1; // Nothing more is drawn, and no more pages are asked for
        page.pdf.fail(new IllegalStateException(String.format(Locale.ROOT,
                "The %s rows of the table are %.0f points tall, and run off the page, "
                + "which has %.0f points for them. Make them smaller, or give the table more of the page.",
                rows, height, Math.max(page.height - bottomMargin - y, 0f))));
    }

    // Works out what each cell that spans rows covers, after the text is
    // wrapped: a row of the table is drawn as one row for each line its
    // tallest cell needs, so a cell that spans two rows of the table spans as
    // many rows of the drawing as those two were wrapped into. The cells the
    // span covers are marked, and draw nothing.
    private void applyRowSpans() {
        for (List<Cell> row : tableData) {
            for (Cell cell : row) {
                cell.properties &= ~Cell.COVERED;
                cell.rowsSpanned = 1;
            }
        }
        for (int r = 0; r < tableData.size(); r++) {
            if (isContinuation(r)) {
                continue;       // A span starts in a row of the table, not in the wrap of one.
            }
            List<Cell> row = tableData.get(r);
            int i = 0;
            while (i < row.size()) {
                Cell cell = row.get(i);
                int colspan = colSpanIn(row, i);
                if (cell.getRowSpan() > 1 && (cell.properties & Cell.COVERED) == 0) {
                    int end = rowAfter(r, cell.getRowSpan());
                    int ownEnd = rowAfter(r, 1);
                    cell.rowsSpanned = end - r;
                    // The rows the wrapped text of this cell takes keep their
                    // text and lose the border that would cross the cell.
                    for (int r2 = r + 1; r2 < ownEnd; r2++) {
                        setSpanned(r2, i, colspan, false);
                    }
                    for (int r2 = ownEnd; r2 < end; r2++) {
                        setSpanned(r2, i, colspan, true);
                    }
                }
                i += colspan;
            }
        }
    }

    // Marks the columns of the row that a span covers: a covered cell draws
    // nothing, and a row of the wrapped text of the spanning cell keeps its
    // text without the border under it.
    private void setSpanned(int r, int column, int colspan, boolean covered) {
        List<Cell> row = tableData.get(r);
        int i = 0;
        while (i < row.size()) {
            Cell cell = row.get(i);
            if (i >= column && i < column + colspan) {
                if (covered) {
                    cell.properties |= Cell.COVERED;
                } else {
                    cell.setBorder(Border.BOTTOM, false);
                }
            }
            i += colSpanIn(row, i);
        }
    }

    // The index of the row after the count rows of the table that start at r,
    // counting the rows the wrapped text of each of them takes.
    private int rowAfter(int r, int count) {
        int index = r;
        for (int i = 0; i < count && index < tableData.size(); i++) {
            index++;
            while (index < tableData.size() && isContinuation(index)) {
                index++;
            }
        }
        return index;
    }

    // True when the row holds the wrapped text of the row above it.
    private boolean isContinuation(int r) {
        List<Cell> row = tableData.get(r);
        return !row.isEmpty() && (row.get(0).properties & Cell.CONTINUED) != 0;
    }

    // The height of each row of the table as it is drawn. A cell that spans
    // rows is not what makes its first row tall; the rows it covers hold it
    // together, and the last of them grows when they do not.
    private float[] getRowHeights() throws Exception {
        float[] heights = new float[tableData.size()];
        for (int r = 0; r < tableData.size(); r++) {
            heights[r] = getMaxCellHeight(tableData.get(r));
        }
        for (int r = 0; r < tableData.size(); r++) {
            List<Cell> row = tableData.get(r);
            for (int i = 0; i < row.size(); i++) {
                Cell cell = row.get(i);
                if (cell.rowsSpanned < 2) {
                    continue;
                }
                int end = Math.min(r + cell.rowsSpanned, tableData.size());
                float have = 0f;
                for (int r2 = r; r2 < end; r2++) {
                    have += heights[r2];
                }
                float needed = cell.getHeight(getTotalWidth(row, i));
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
    private int rowGroupEnd(int index, boolean keepSpans, boolean keepLines, boolean keepRows) {
        int end = index + 1;
        for (int r = index; r < end && r < tableData.size(); r++) {
            for (Cell cell : tableData.get(r)) {
                if (keepSpans && r + cell.rowsSpanned > end) {
                    end = r + cell.rowsSpanned;
                }
            }
            if (r + 1 == end && end < tableData.size()) {
                if (keepLines && isContinuation(end)) {
                    end++;
                } else if (keepRows && isKeptWithNext(r)) {
                    end++;
                }
            }
        }
        return Math.min(end, tableData.size());
    }

    // True when the row, or the row whose wrapped text it holds, is kept with
    // the next row.
    private boolean isKeptWithNext(int r) {
        List<Cell> row = tableData.get(r);
        return !row.isEmpty() && (row.get(0).properties & Cell.KEPT_WITH_NEXT) != 0;
    }

    private float getMaxCellHeight(List<Cell> row) throws Exception {
        float maxCellHeight = 0f;
        float spanned = 0f;
        for (int i = 0; i < row.size(); i++) {
            Cell cell = row.get(i);
            if ((cell.properties & Cell.COVERED) != 0) {
                continue;       // A cell the one above it draws over.
            }
            float cellHeight = cell.getHeight(getTotalWidth(row, i));
            if (cell.rowsSpanned > 1) {
                // A cell that spans rows is as tall as all of them together,
                // which getRowHeights shares out; it is the height of the row
                // only when nothing else is in it.
                spanned = Math.max(spanned, cellHeight / cell.rowsSpanned);
                continue;
            }
            if (cellHeight > maxCellHeight) {
                maxCellHeight = cellHeight;
            }
        }
        return (maxCellHeight > 0f) ? maxCellHeight : spanned;
    }

    /**
     * Returns true if the table contains more data that needs to be drawn on a
     * page.
     *
     * @return whether the table has more data to be drawn on a page.
     */
    private boolean hasMoreData() {
        return rendered != -1;
    }

    /**
     * Returns the width of this table when drawn on a page.
     *
     * @return the width of this table.
     */
    public float getWidth() {
        float tableWidth = 0f;
        if (!tableData.isEmpty()) {
            for (Cell cell : tableData.get(0)) {
                tableWidth += cell.getWidth();
            }
        }
        return tableWidth;
    }

    /**
     * Returns the number of rows below the header rows that are drawn so far,
     * counting each line of wrapped cell text as a row, or -1 when all rows
     * are drawn.
     *
     * @return the number of rendered rows.
     */
    public int getRowsRendered() {
        return rendered == -1 ? rendered : rendered - numOfHeaderRows;
    }

    /**
     * Sets whether the borders of the cells are joined into continuous lines,
     * which they are by default: the borders that touch, on the same row or
     * column and of the same color and width, are one line across or down the
     * table, and the PDF is smaller. With false each cell strokes its own
     * borders, one short line for each side. The page looks the same either
     * way, and each cell keeps its own borders, sides, color and width.
     *
     * @param joined true to join the borders, false to draw each cell's own.
     * @return this Table object.
     */
    public Table setJoinedBorders(boolean joined) {
        this.separateBorders = !joined;
        return this;
    }

    /**
     * Sets all table cells borders.
     * @param borders true or false.
     * @return this Table object.
     */
    public Table setCellBorders(boolean borders) {
        for (List<Cell> row : tableData) {
            for (Cell cell : row) {
                cell.setBorders(borders);
            }
        }
        return this;
    }

    /**
     * Sets the color of the cell border lines.
     * Color.transparent leaves it unchanged.
     *
     * @param color the color of the cell border lines.
     * @return this Table object.
     */
    public Table setCellBorderColor(int color) {
        if (color == Color.transparent) {
            return this;
        }
        for (List<Cell> row : tableData) {
            for (Cell cell : row) {
                cell.setBorderColor(color);
            }
        }
        return this;
    }

    /**
     * Sets the border color of every cell.
     *
     * @param rgbColor the color as red, green and blue components from 0.0 to 1.0.
     * @return this Table object.
     */
    public Table setCellBorderColor(float[] rgbColor) {
        for (List<Cell> row : tableData) {
            for (Cell cell : row) {
                cell.setBorderColor(rgbColor);
            }
        }
        return this;
    }

    /**
     * Sets the width of the cell border lines.
     *
     * @param width the width of the border lines.
     * @return this Table object.
     */
    public Table setCellBorderWidth(float width) {
        for (List<Cell> row : tableData) {
            for (Cell cell : row) {
                cell.setBorderWidth(width);
            }
        }
        return this;
    }

    /**
     * Sets the padding of every cell of the table, as setCellBorders sets their
     * borders: side at the left and the right of the text, vertical over and
     * under it, in points. A table whose cells have borders reads better with
     * more than the 2 points of a new cell on every side, such as 4 at the sides
     * and 3 over and under. A cell set afterwards keeps its own padding, and the
     * rows a wrapped cell adds under it have the side padding of the cell, none
     * over them and a new cell's under them.
     *
     * @param side the padding at the left and the right of each cell.
     * @param vertical the padding over and under the text of each cell.
     * @return this Table object.
     */
    public Table setCellPadding(float side, float vertical) {
        for (List<Cell> row : tableData) {
            for (Cell cell : row) {
                cell.setLeftPadding(side);
                cell.setRightPadding(side);
                cell.setTopPadding(vertical);
                cell.setBottomPadding(vertical);
            }
        }
        return this;
    }

    // Sets the right border on all cells in the last column.
    private void setRightBorderOnLastColumn() {
        for (List<Cell> row : tableData) {
            if (!row.isEmpty() && row.get(0).getBorder(Border.LEFT) == false) {
                return;
            }
        }
        // Only run this code if all the cells in the first column have left border.
        for (List<Cell> row : tableData) {
            Cell cell = null;
            int i = 0;
            while (i < row.size()) {
                cell = row.get(i);
                i += colSpanIn(row, i);
            }
            if (cell != null) {
                cell.setBorder(Border.RIGHT, true);
            }
        }
    }

    // True when the table ends with a line under its last row: when all the
    // cells in its first row have top border.
    private boolean endsWithLine() {
        if (tableData.isEmpty()) {
            return false;
        }
        for (Cell cell : tableData.get(0)) {
            if (cell.getBorder(Border.TOP) == false) {
                return false;
            }
        }
        return true;
    }

    // Sets the bottom border on all cells in the last row.
    private void setBottomBorderOnLastRow() {
        // Only run this code if all the cells in the first row have top border.
        if (!endsWithLine()) {
            return;
        }
        List<Cell> lastRow = tableData.get(tableData.size() - 1);
        for (Cell cell : lastRow) {
            cell.setBorder(Border.BOTTOM, true);
        }
    }

    /**
     * Auto adjusts the widths of all columns so that they are just wide enough to
     * hold the text without truncation.
     *
     * @return this Table object.
     */
    public Table autoAdjustColumnWidths() {
        if (tableData.isEmpty()) {
            return this;
        }
        // As many widths as the longest row has cells, as a row may be longer
        // than the first (review of 11 October 2026, #17)
        int columns = 0;
        for (List<Cell> row : tableData) {
            columns = Math.max(columns, row.size());
        }
        float[] maxColWidths = new float[columns];
        for (List<Cell> row : tableData) {
            for (int i = 0; i < row.size(); i++) {
                Cell cell = row.get(i);
                if (cell.getColSpan() == 1) {
                    TextBlock textBlock = cell.getTextBlock();
                    if (textBlock != null) {
                        String[] tokens = Util.splitOnWhitespace(textBlock.textContent);
                        for (String token : tokens) {
                            float tokenWidth = textBlock.font.stringWidth(textBlock.fallbackFont, token);
                            tokenWidth += cell.getLeftPadding() + cell.getRightPadding();
                            if (tokenWidth > maxColWidths[i]) {
                                maxColWidths[i] = tokenWidth;
                            }
                        }
                    } else if (cell.drawable != null) {
                        float drawableWidth = Cell.measure(cell.drawable)[0] + cell.getLeftPadding()
                                + cell.getRightPadding();
                        if (drawableWidth > maxColWidths[i]) {
                            maxColWidths[i] = drawableWidth;
                        }
                    } else if (cell.text != null) {
                        float textWidth = 0f;
                        if ((cell.properties & Cell.LINE_BREAKS) != 0) {
                            // As wide as its widest line
                            for (String line : cell.text.split("\n", -1)) {
                                textWidth = Math.max(textWidth,
                                        cell.font.stringWidth(cell.fallbackFont, cell.fontSize, line));
                            }
                        } else {
                            textWidth = cell.font.stringWidth(cell.fallbackFont, cell.fontSize, cell.text);
                        }
                        textWidth += cell.getLeftPadding() + cell.getRightPadding();
                        if (textWidth > maxColWidths[i]) {
                            maxColWidths[i] = textWidth;
                        }
                    }
                }
            }
        }
        for (List<Cell> row : tableData) {
            for (int i = 0; i < row.size(); i++) {
                row.get(i).setWidth(maxColWidths[i]);
            }
        }
        return this;
    }

    // The number of columns the cell of the row at the index spans: at least
    // its own, and no more than the row has from it.
    private static int colSpanIn(List<Cell> row, int index) {
        return Math.max(1, Math.min(row.get(index).getColSpan(), row.size() - index));
    }

    private float getTotalWidth(List<Cell> row, int index) {
        Cell cell = row.get(index);
        int colspan = colSpanIn(row, index);
        float cellWidth = 0f;
        for (int i = 0; i < colspan; i++) {
            cellWidth += row.get(index + i).getWidth();
        }
        cellWidth -= (cell.getLeftPadding() + row.get(index + (colspan - 1)).getRightPadding());
        return cellWidth;
    }

    /**
     * Wraps around the text in all cells so it fits the column width.
     * This method should be called after all calls to setColumnWidth and
     * autoAdjustColumnWidths.
     */
    protected void wrapAroundCellText() {
        List<List<Cell>> tableData2 = new ArrayList<List<Cell>>();
        List<List<String>> lines = new ArrayList<List<String>>();
        int numOfHeaderRows2 = 0;
        // The footer rows are the rows of the wrap of the rows they were.
        int footer = (numOfFooterRows > 0) ? footerStart() : tableData.size();
        int footer2 = 0;
        for (int r = 0; r < tableData.size(); r++) {
            List<Cell> row = tableData.get(r);
            int first = tableData2.size();
            if (r == footer) {
                footer2 = first;
            }
            // A copy of the row, as its cells are given the lines of their
            // text: the caller's cells kept their first line, and a table
            // made again of them lost the rest (review of 11 October 2026, #12)
            List<Cell> copied = new ArrayList<Cell>(row.size());
            for (Cell cell : row) {
                copied.add((cell != null) ? new Cell(cell) : null);
            }
            row = copied;
            tableData2.add(row);
            // Every cell of the row is wrapped once, here. The lines it needs
            // are what the cells stacked below it get, and the most lines any
            // cell of the row needs is how many rows to stack. The rows added
            // below a header row are header rows too.
            lines.clear();
            int maxNumVerCells = 1;
            for (int i = 0; i < row.size(); i++) {
                // A cell that draws a line of text of its own draws no cell
                // text, so there is nothing to wrap. A cell that shows a sum
                // is not wrapped either, as its text is the sum of each page.
                List<String> cellLines = (row.get(i).text == null
                        || row.get(i).drawable instanceof BaselineDrawable
                        || (row.get(i).properties & Cell.SUM_BITS) != 0)
                        ? null : wrapCellText(row, i);
                lines.add(cellLines);
                if (cellLines != null && cellLines.size() > maxNumVerCells) {
                    maxNumVerCells = cellLines.size();
                }
            }
            // A cell whose text wraps is one cell drawn as the rows its lines
            // take, so the border under it belongs under the last of them and
            // not under every line of it. A cell that spans rows is drawn over
            // all of them at once and so draws its own bottom border under the
            // whole of it; applyRowSpans clears the rows of its wrap.
            boolean[] bottomBorder = new boolean[row.size()];
            for (int i = 0; i < row.size(); i++) {
                Cell cell = row.get(i);
                bottomBorder[i] = maxNumVerCells > 1 && cell.getRowSpan() == 1
                        && cell.getBorder(Border.BOTTOM);
                if (bottomBorder[i]) {
                    cell.setBorder(Border.BOTTOM, false);
                }
            }
            // The lines of a wrapped cell are as far apart as the rows of the wrap
            // are, the bottom padding of new Cell, and the bottom padding of the
            // cell is under its last line, so that a table of more padding, as
            // setCellPadding gives, has its lines evenly apart (the review of
            // 9 October 2026: the padding was between the first two lines).
            float[] bottomPadding = new float[row.size()];
            if (maxNumVerCells > 1) {
                for (int j = 0; j < row.size(); j++) {
                    Cell cell = row.get(j);
                    bottomPadding[j] = cell.getBottomPadding();
                    cell.setBottomPadding(2f);  // new Cell's, which the rows of the wrap have
                }
            }
            for (int i = 1; i < maxNumVerCells; i++) {
                List<Cell> row2 = new ArrayList<Cell>();
                for (int j = 0; j < row.size(); j++) {
                    Cell cell = row.get(j);
                    Cell cell2 = new Cell(cell.getFont());
                    cell2.setFallbackFont(cell.getFallbackFont());
                    cell2.setFontSize(cell.fontSize);
                    cell2.setWidth(cell.getWidth());
                    cell2.setLeftPadding(cell.getLeftPadding());
                    cell2.setRightPadding(cell.getRightPadding());
                    cell2.backgroundColor = cell.backgroundColor;
                    cell2.setBorderWidth(cell.getBorderWidth());
                    cell2.borderColor = cell.borderColor;
                    cell2.textColor = cell.textColor;
                    cell2.setColSpan(cell.getColSpan());
                    cell2.properties = cell.properties;
                    cell2.setTextAlignment(cell.getTextAlignment());
                    cell2.setVerticalAlignment(cell.getVerticalAlignment());
                    cell2.setTopPadding(0f);
                    if (i == maxNumVerCells - 1) {
                        cell2.setBottomPadding(bottomPadding[j]);
                    }
                    cell2.setBorder(Border.TOP, false);
                    cell2.setBorder(Border.BOTTOM, bottomBorder[j] && i == maxNumVerCells - 1);
                    cell2.properties |= Cell.CONTINUED;
                    cell2.properties &= ~Cell.SUM_BITS;
                    row2.add(cell2);
                }
                tableData2.add(row2);
            }
            for (int j = 0; j < row.size(); j++) {
                List<String> cellLines = lines.get(j);
                if (cellLines != null) {
                    String wholeText = row.get(j).wholeText;
                    if (wholeText == null && cellLines.size() > 1) {
                        wholeText = row.get(j).text;
                    }
                    for (int n = 0; n < cellLines.size(); n++) {
                        tableData2.get(first + n).get(j).setText(cellLines.get(n));
                    }
                    row.get(j).wholeText = wholeText;
                }
            }
            // The stacked rows are wrapped in their turn, as they were when
            // the rows were all added first and the table wrapped in one pass
            // afterwards: a line that ends in a space loses it here.
            for (int i = first + 1; i < tableData2.size(); i++) {
                List<Cell> row2 = tableData2.get(i);
                for (int j = 0; j < row2.size(); j++) {
                    if (row2.get(j).text != null) {
                        List<String> cellLines = wrapCellText(row2, j);
                        for (int n = 0; n < cellLines.size(); n++) {
                            tableData2.get(i + n).get(j).setText(cellLines.get(n));
                        }
                    }
                }
            }
            if (r < numOfHeaderRows) {
                numOfHeaderRows2 = tableData2.size();
            }
        }
        if (rendered != -1) {
            rendered += numOfHeaderRows2 - numOfHeaderRows;
        }
        numOfHeaderRows = numOfHeaderRows2;
        if (footer < tableData.size()) {
            numOfFooterRows = tableData2.size() - footer2;
        }
        tableData = tableData2;
    }

    // The height of the whole table, its rows wrapped as drawOn wraps them,
    // without drawing it: for Markdown, which keeps a table that fits on a
    // page whole. The table is left as it was.
    float getTotalHeight() throws Exception {
        List<List<Cell>> data = tableData;
        int header = numOfHeaderRows;
        int footer = numOfFooterRows;
        int done = rendered;
        try {
            wrapAroundCellText();
            applyRowSpans();
            float total = 0f;
            float[] heights = getRowHeights();
            wrappedHeaderHeight = 0f;
            for (int r = 0; r < heights.length; r++) {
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

    // The lines the text of the cell needs to fit the width of its column.
    // A token wider than the column is broken between two of its characters.
    // Text fits the width of a column when it is no more than this much wider:
    // autoAdjustColumnWidths makes a column as wide as its text and its
    // padding, and that width less the padding can come out a little less
    // than the width of the text in floating point.
    private static final float FIT_TOLERANCE = 0.01f;

    private static float cellTextWidth(Cell cell, String text) {
        return cell.font.stringWidth(cell.fallbackFont, cell.fontSize, text);
    }

    // Whether the text of the cell is wider than the width. A start of the text
    // wider than the width, found by doubling, is looked at first, so that a
    // token broken into thousands of lines is not measured whole for each: the
    // time grew with the square of its length.
    private static boolean widerThan(Cell cell, String text, float width) {
        for (int n = 64; n < text.length(); n *= 2) {
            int cut = n;
            if (Character.isLowSurrogate(text.charAt(cut))) {
                cut++;
            }
            if (cellTextWidth(cell, text.substring(0, cut)) > width) {
                return true;
            }
        }
        return cellTextWidth(cell, text) > width;
    }

    private List<String> wrapCellText(List<Cell> row, int index) {
        Cell cell = row.get(index);
        float cellWidth = getTotalWidth(row, index) + FIT_TOLERANCE;
        if ((cell.properties & Cell.LINE_BREAKS) != 0 && cell.text.indexOf('\n') >= 0) {
            // Each line of the text wrapped on its own
            List<String> lines = new ArrayList<String>();
            for (String line : cell.text.split("\n", -1)) {
                lines.addAll(wrapText(cell, line, cellWidth));
            }
            return lines;
        }
        return wrapText(cell, cell.text, cellWidth);
    }

    // The lines of the text of the cell, wrapped at the width.
    private static List<String> wrapText(Cell cell, String text, float cellWidth) {
        List<String> lines = new ArrayList<String>();
        StringBuilder buf = new StringBuilder();
        for (String token : Util.splitOnWhitespace(text)) {
            for (;;) {
                String joined = (buf.length() > 0) ? buf.toString() + " " + token : token;
                if (!widerThan(cell, joined, cellWidth)) {
                    buf.setLength(0);
                    buf.append(joined);
                    break;
                }
                // The token is broken at a soft hyphen, the line ending with a
                // hyphen, as far along as fits (review of 11 October 2026, #21)
                String line = (buf.length() > 0) ? buf.toString() + " " : "";
                String[] parts = TextBlock.softHyphenBreak(token, cellWidth,
                        head -> cellTextWidth(cell, line + head));
                if (parts != null) {
                    lines.add(line + parts[0]);
                    buf.setLength(0);
                    token = parts[1];
                    continue;
                }
                if (buf.length() > 0) {
                    lines.add(buf.toString().trim());
                    buf.setLength(0);
                    continue;
                }
                // A token wider than the column starts a line of its own and
                // is broken between its characters: after the words before it,
                // or the end of another such token, it was "listic e" (5
                // October 2026). A character is two chars when it is not of
                // the basic plane, and a line has at least one of them, even
                // one wider than the column. The rest is broken again, at a
                // soft hyphen if one fits: "1234<SHY>5678" was 123 / 4<SHY>56
                // / 78, where TextBlock and TextFrame draw 123 / 4- / 567 / 8
                // (review of 12 October 2026, T4).
                // A token with no soft hyphen is broken in place, to its end:
                // the rest of it, copied for each line, made the time grow
                // with the square of its length.
                boolean inPlace = token.indexOf('\u00AD') == -1;
                int from = 0;
                for (;;) {
                    int end = from;
                    while (end < token.length()) {
                        int next = end + Character.charCount(token.codePointAt(end));
                        if (end > from && cellTextWidth(cell, token.substring(from, next)) > cellWidth) {
                            break;
                        }
                        end = next;
                    }
                    if (end == token.length()) {
                        // The rest, which fits, or a character wider than the column
                        buf.append(token, from, end);
                        from = end;
                        break;
                    }
                    lines.add(token.substring(from, end).trim());
                    from = end;
                    if (!inPlace) {
                        break;
                    }
                }
                if (from == token.length()) {
                    break;
                }
                token = token.substring(from);
            }
        }
        lines.add(buf.toString().trim());
        return lines;
    }

    /**
     *  Use this method to find out how many vertically stacked cell are needed after call to wrapAroundCellText.
     *
     *  @param row the list of cells.
     *  @param index the index of the column.
     *  @return the number of vertical cells needed to wrap around the cell text.
     */
    protected int getNumVerCells(List<Cell> row, int index) {
        if (row.get(index).text == null) {
            return 1;
        }
        return wrapCellText(row, index).size();
    }


    // The delimiter of the line: the commonest of a comma, a pipe and a tab.
    // The ones inside a quoted field are not counted, or a file whose values
    // hold commas could be split on the wrong character altogether.
    private String getDelimiter(String str) {
        int comma = 0;
        int pipe = 0;
        int tab = 0;
        boolean quoted = false;
        for (int i = 0; i < str.length(); i++) {
            char ch = str.charAt(i);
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

    /**
     * Keeps only the specified columns in this table.
     *
     * @param columns the indexes of the columns to keep.
     * @return this Table object.
     */
    public Table setVisibleColumns(Integer... columns) {
        if (tableData.isEmpty()) {
            return this;
        }
        if (columns.length == 0) {
            throw new IllegalArgumentException("The table has no visible column: name at least one.");
        }
        int count = 0;
        for (List<Cell> row : tableData) {
            count = Math.max(count, row.size());
        }
        for (int column : columns) {
            if (column < 0 || column >= count) {
                throw new IllegalArgumentException("The table has no row or column at the index " + column + ".");
            }
        }
        List<List<Cell>> list = new ArrayList<List<Cell>>();
        List<Integer> visible = Arrays.asList(columns);
        for (List<Cell> row : tableData) {
            List<Cell> row2 = new ArrayList<Cell>();
            for (int i = 0; i < row.size(); i++) {
                if (visible.contains(i)) {
                    row2.add(row.get(i));
                }
            }
            list.add(row2);
        }
        tableData = list;
        return this;
    }

    /**
     * Sets the top margin on the first page, when the table is drawn on several pages.
     *
     * @param firstPageTopMargin the top margin.
     * @return this Table object.
     */
    public Table setFirstPageTopMargin(float firstPageTopMargin) {
        this.firstPageTopMargin = firstPageTopMargin;
        return this;
    }
} // End of Table.java
