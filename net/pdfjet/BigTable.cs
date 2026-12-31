/*
 * BigTable.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text;

namespace PDFjet.NET {
    /// <summary>
    /// A table of plain rows of any length, a statement, a list or an export: every
    /// row has one style, and a field too wide for its column wraps onto more lines, the
    /// row as tall as its tallest field, or, with SetWrapText(false), is cut short. For
    /// drawables in cells, spanned cells or page totals, use Table. The rows are read
    /// row by row from a delimited text file or from an
    /// IEnumerable. Each page is written as soon as it is full, so the memory
    /// stays flat however many rows there are. A PDF/UA document holds no more than
    /// that either: the table is tagged as a table, and the structure elements of a
    /// page are written with it. What is left is one cross-reference entry for each of
    /// them, which every object of a PDF has.
    /// </summary>
    public class BigTable {
        private readonly PDF pdf;
        private readonly Font f1;
        private readonly Font f2;
        private readonly PageSize pageSize;
        private float x;
        private float y;
        private float yText;
        private float top;          // The top of the table on the page being drawn
        private Page firstPage;     // The page the table starts on, or null for a new one
        private float firstPageY;   // The top of the table on firstPage
        private List<Page> pages;
        private Page page;
        internal float[] widths;
        private string[] headerFields;
        private Alignment[] alignment;
        internal float[] vertLines;
        // The width the text of each column has when the table is too wide
        // for the page and the last of its columns are cut back to fit it, or
        // null when the table fits: a column that is as wide as its widest
        // field holds every field of it whole and needs no measuring as it is
        // drawn.
        private float[] clipped;
        private float bottomMargin = 20.0f;
        private float padding = 2.0f;
        private float verticalPadding = 0f;     // Above and below the text of a row
        private bool highlightRow = true;
        // In a PDF/UA document the table is a Table element that the rows of
        // every page go on adding to; see DrawFieldsAndLine.
        private StructElement structElement = null;
        private float[] shadingColor = Util.ToRGB(0xF0F0F0);   // null for no shading
        private float[] headerColor = null;             // null for the shading of every other row
        private float[] borderColor = Util.ToRGB(0xB0B0B0);    // null for no lines
        private float borderWidth = 0.5f;               // The width of the lines, 0.5 points unless set
        // The y of the line above each row of the page being drawn, stroked
        // with the vertical lines and the line under the last row, one path
        // for the page when it is done, rather than a path for each row.
        private readonly List<float> rowLines = new List<float>();
        private bool verticalLines = true;              // false for the rows' lines alone
        private bool topLine = true;                    // false for no line above the header
        private string footerText = "Page {page} of {pages}";
        private Font footerFont;                        // null for the header font
        private float footerFontSize = 0f;              // 0 for the size of the footer's font
        private float footerOffset = -1f;               // Below 0 for the ascent of the footer's font
        private IEnumerable<string[]> rows;
        private bool checkLineBreaks;   // The rows are not read from a file, which has no line breaks left
        private int[] columns = new int[0];     // The fields drawn, in the order they are drawn
        private int numberOfColumns;            // The length of columns
        private float[] percents;               // The width of each column, as a percent of the table's, or null
        private float[] points;                 // The width of each column in points, or null
        private int fieldsNeeded;               // The fields a row needs: the largest index plus 1
        private bool startNewPage = true;
        private int dataRows;           // The rows under the header, counted by SetTableData
        private string[] firstRow;      // The first of them, or null
        private int pageCount;          // The pages they take, counted by Complete
        private int pageNumber;         // The page being drawn
        private bool footerDrawn;
        // With SetWrapText: the fields wrap within their columns, textWidths the
        // width of the text of each column, headerLines the header's lines, and
        // firstRowOnPage whether no row is drawn yet on the page.
        private bool wrapText = true;       // As SetWrapText sets it
        private bool wrap;                  // A column is narrower than its widest field, so fields wrap
        internal float[] textWidths;
        internal string[][] headerLines;
        internal int headerCount;       // The most lines of a header field
        private bool firstRowOnPage;
        // With SetFallbackFonts: the fonts of the characters the header's font
        // and the rows' font do not have, or null
        private Font fallback1;
        private Font fallback2;

        /// <summary>
        /// Creates a table with the specified fonts and page size.
        /// </summary>
        /// <param name="pdf">the PDF.</param>
        /// <param name="f1">the header font.</param>
        /// <param name="f2">the body font.</param>
        /// <param name="pageSize">the page size, for example Letter.PORTRAIT.</param>
        public BigTable(PDF pdf, Font f1, Font f2, PageSize pageSize) {
            this.pdf = pdf;
            this.f1 = f1;
            this.f2 = f2;
            this.pageSize = pageSize;
            this.pages = new List<Page>();
        }

        /// <summary>Sets the location of the top left corner of this table.</summary>
        public BigTable SetLocation(float x, float y) {
            this.x = x;
            this.y = y;
            if (this.vertLines != null) {
                SetVertLines();
            }
            return this;
        }

        /// <summary>
        /// Sets the number of columns in this table: the first fields of every row, in their
        /// order. It is the same as SetColumns(0, 1, ... numberOfColumns - 1).
        /// </summary>
        public BigTable SetNumberOfColumns(int numberOfColumns) {
            int[] columns = new int[Math.Max(numberOfColumns, 0)];
            for (int i = 0; i < columns.Length; i++) {
                columns[i] = i;
            }
            return SetColumns(columns);
        }

        /// <summary>
        /// Sets the fields of every row that the table draws, by their index from 0, in the order
        /// they are drawn, so SetColumns(3, 0, 11) draws the fourth field, then the first, then
        /// the twelfth. The indexes pick the header fields the same way. A row without a field for
        /// every index is skipped. Call it before SetTableData; SetTextAlignment counts the
        /// columns as they are drawn.
        /// </summary>
        /// <param name="columns">the indexes of the fields to draw.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetColumns(params int[] columns) {
            int fieldsNeeded = 0;
            foreach (int column in columns) {
                if (column < 0) {
                    pdf.Fail(new ArgumentException("A column index cannot be negative."));
                }
                fieldsNeeded = Math.Max(fieldsNeeded, column + 1);
            }
            this.columns = (int[]) columns.Clone();
            this.numberOfColumns = columns.Length;
            this.fieldsNeeded = fieldsNeeded;
            return this;
        }

        /// <summary>
        /// Gives the columns, in the order SetColumns draws them, their
        /// percentages of the width of the table, the width of the page less
        /// the margin of SetLocation on each side, as Table's
        /// SetColumnWidthsInPercent does; percentages that do not add up to 100
        /// are shares of it. A field wider than its column is cut to fit it,
        /// its text ending in " ...". Without them each column is as wide as
        /// its widest field. Call it after SetColumns or SetNumberOfColumns:
        /// percentages that are not one for each column, or one that is
        /// negative or not a number, are refused.
        /// </summary>
        public BigTable SetColumnWidthsInPercent(params float[] percents) {
            if (percents.Length != numberOfColumns) {
                pdf.Fail(new ArgumentException("The table has " + numberOfColumns.ToString(CultureInfo.InvariantCulture)
                        + " columns, and " + percents.Length.ToString(CultureInfo.InvariantCulture)
                        + " percentages: give one for each column."));
                return this;
            }
            foreach (float percent in percents) {
                if (!(percent >= 0f) || float.IsPositiveInfinity(percent)) {
                    pdf.Fail(new ArgumentException(
                            "The width of a column cannot be a negative percentage, or not a number."));
                    return this;
                }
            }
            this.percents = (float[]) percents.Clone();
            this.points = null;
            if (vertLines != null) {
                SetVertLines();
            }
            return this;
        }

        /// <summary>
        /// Gives the columns, in the order SetColumns draws them, their widths
        /// in points, as Table's cells have them, the padding of each side in
        /// them; the table is as wide as their sum. A field wider than its
        /// column is cut to fit it, its text ending in " ...", or wraps in it
        /// with SetWrapText. It takes the place of SetColumnWidthsInPercent, as
        /// that takes the place of it. Call it after SetColumns or
        /// SetNumberOfColumns: widths that are not one for each column, or one
        /// that is negative or not a number, are refused.
        /// </summary>
        /// <param name="widths">the width of each column, in points.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetColumnWidths(params float[] widths) {
            if (widths.Length != numberOfColumns) {
                pdf.Fail(new ArgumentException("The table has " + numberOfColumns.ToString(CultureInfo.InvariantCulture)
                        + " columns, and " + widths.Length.ToString(CultureInfo.InvariantCulture)
                        + " widths: give one for each column."));
                return this;
            }
            foreach (float width in widths) {
                if (!(width >= 0f) || float.IsPositiveInfinity(width)) {
                    pdf.Fail(new ArgumentException(
                            "The width of a column cannot be negative, or not a number."));
                    return this;
                }
            }
            this.points = (float[]) widths.Clone();
            this.percents = null;
            if (vertLines != null) {
                SetVertLines();
            }
            return this;
        }

        /// <summary>
        /// Sets whether the line above the header is drawn, on every page. It
        /// is unless set; without it a table of lines under its rows alone,
        /// with SetVerticalLines(false), looks as a Table of cells with a
        /// bottom border alone.
        /// </summary>
        /// <param name="topLine">false to leave the line above the header out.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetTopLine(bool topLine) {
            this.topLine = topLine;
            return this;
        }

        /// <summary>
        /// Sets the text alignment of the specified column, which is one of
        /// the columns of the table. Call it after SetTableData, which makes
        /// the columns: a column that the table does not have is refused.
        /// </summary>
        public BigTable SetTextAlignment(int column, Alignment alignment) {
            if (this.alignment == null || column < 0 || column >= this.alignment.Length) {
                pdf.Fail(new ArgumentException("The table has no column " + column.ToString(
                        CultureInfo.InvariantCulture)
                        + ": set the alignment of a column after SetTableData."));
            }
            this.alignment[column] = alignment;
            return this;
        }

        /// <summary>
        /// Sets whether a field too wide for its column wraps onto more lines, at its
        /// spaces, a word longer than its column broken between its characters, rather
        /// than being cut short; a row is then as tall as its tallest field. The columns
        /// keep the widths of SetColumnWidthsInPercent, or, without them, their widths,
        /// as wide as their widest fields, when the table fits its page; when it does
        /// not, the narrow columns keep theirs and the others share what is left equally.
        /// A row that does not fit what is left of a page starts the next; one taller
        /// than a whole page is cut at the lines that fit, ending in " ...", its cell
        /// keeping the whole of its text. The rows of a table with a field too wide for
        /// its column are read once more to count the pages, three times in all, and the
        /// memory stays flat. The fields wrap unless this is set to false.
        /// </summary>
        /// <param name="wrap">true for the fields to wrap, false for them to be cut short.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetWrapText(bool wrap) {
            this.wrapText = wrap;
            if (this.vertLines != null) {
                SetVertLines();
            }
            return this;
        }

        /// <summary>
        /// Sets the fonts that draw the characters the header's font and the rows' font
        /// do not have, such as Korean or Chinese in a table of a Latin font: each
        /// character in the font of its row if it has it, else in the fallback font, and
        /// measured so. A null font is none, as unless set. Call it before SetTableData,
        /// which measures the columns.
        /// </summary>
        /// <param name="header">the fallback font of the header's font, or null.</param>
        /// <param name="rows">the fallback font of the rows' font, or null.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetFallbackFonts(Font header, Font rows) {
            this.fallback1 = header;
            this.fallback2 = rows;
            return this;
        }

        /// <summary>
        /// Sets the color of every other row, starting with the header. Color.transparent turns
        /// the shading off.
        /// </summary>
        /// <param name="color">the color as a 0xRRGGBB value, for example Color.lightgray.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetShadingColor(int color) {
            this.shadingColor = (color == Color.transparent) ? null : Util.ToRGB(color);
            return this;
        }

        /// <summary>
        /// Sets the color of every other row, starting with the header, from its red, green and
        /// blue values from 0 to 1. null turns the shading off.
        /// </summary>
        /// <param name="color">the red, green and blue values.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetShadingColor(float[] color) {
            this.shadingColor = Util.CopyOf(color);
            return this;
        }

        /// <summary>
        /// Sets whether the vertical lines between the columns and at the sides of
        /// the table are drawn. They are unless set; without them the table has
        /// only the lines between its rows, a lighter look for a long table.
        /// </summary>
        /// <param name="verticalLines">false to leave the vertical lines out.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetVerticalLines(bool verticalLines) {
            this.verticalLines = verticalLines;
            return this;
        }

        /// <summary>
        /// Sets the color of the lines between the rows and the columns and around the table.
        /// Color.transparent leaves the lines out.
        /// </summary>
        /// <param name="color">the color as a 0xRRGGBB value, for example Color.gray.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetBorderColor(int color) {
            this.borderColor = (color == Color.transparent) ? null : Util.ToRGB(color);
            return this;
        }

        /// <summary>
        /// Sets the color of the lines between the rows and the columns and around the table from
        /// its red, green and blue values from 0 to 1. null leaves the lines out.
        /// </summary>
        /// <param name="color">the red, green and blue values.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetBorderColor(float[] color) {
            this.borderColor = Util.CopyOf(color);
            return this;
        }

        /// <summary>
        /// Sets the width of the lines between the rows and the columns and around the table, 0.5
        /// points unless set, as every line PDFjet draws by default (9.1.9); 0 is the thinnest
        /// line of the device, a pixel on a screen, faint or gone in print. A negative width, or
        /// one that is not a number, is recorded on the PDF as misuse, and the width is left as
        /// it was.
        /// </summary>
        /// <param name="width">the width, 0 or more.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetBorderWidth(float width) {
            if (!(width >= 0f) || float.IsInfinity(width)) {
                pdf.Fail(new ArgumentException("The width of the lines must be a number, 0 or more."));
                return this;
            }
            this.borderWidth = width;
            return this;
        }

        /// <summary>
        /// Sets the space between the text of a column and the lines on its left and right. It is
        /// 2 points by default.
        /// </summary>
        /// <param name="padding">the padding.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetPadding(float padding) {
            if (padding < 0f) {
                pdf.Fail(new ArgumentException("The padding cannot be negative."));
            }
            this.padding = padding;
            if (this.vertLines != null) {
                SetVertLines();
            }
            return this;
        }

        /// <summary>
        /// Sets the space between the text of a row and the lines above and below it, the header
        /// row's too. It is 0 by default, and a row is as tall as its font; a table with it takes
        /// more pages.
        /// </summary>
        /// <param name="verticalPadding">the padding, 0 or more.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetVerticalPadding(float verticalPadding) {
            if (!(verticalPadding >= 0f) || float.IsInfinity(verticalPadding)) {
                pdf.Fail(new ArgumentException("The vertical padding must be a number, 0 or more."));
                return this;
            }
            this.verticalPadding = verticalPadding;
            return this;
        }

        /// <summary>
        /// Sets the background color of the header row, on every page. Unless it is set, the
        /// header is shaded as the first of every other row, in the shading color.
        /// Color.transparent goes back to that.
        /// </summary>
        /// <param name="color">the color as a 0xRRGGBB value, for example 0xE6E6E6.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetHeaderColor(int color) {
            this.headerColor = (color == Color.transparent) ? null : Util.ToRGB(color);
            return this;
        }

        /// <summary>
        /// Sets the footer drawn at the bottom of every page, centered. In the text, {page} stands
        /// for the number of the page and {pages} for the number of pages. The footer is
        /// "Page {page} of {pages}" in the header font by default. A null or empty text leaves the
        /// footer out.
        /// </summary>
        /// <param name="text">the text, for example "Seite {page} von {pages}".</param>
        /// <param name="font">the font, or null for the header font.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetFooter(string text, Font font) {
            this.footerText = text;
            this.footerFont = font;
            return this;
        }

        /// <summary>
        /// Sets the size of the footer's text, so that it can be smaller than the table's with the
        /// same font. It is the size of the footer's font unless it is set.
        /// </summary>
        /// <param name="size">the size in points, more than 0.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetFooterFontSize(float size) {
            if (!(size > 0f) || float.IsInfinity(size)) {
                pdf.Fail(new ArgumentException("The size of the footer must be a number more than 0."));
                return this;
            }
            this.footerFontSize = size;
            return this;
        }

        /// <summary>
        /// Sets the distance from the bottom of the page to the baseline of the footer, as
        /// Page.AddFooter takes it, so that the footer can sit at the bottom margin. It is the
        /// ascent of the footer's font unless it is set, the footer just above the edge of the page.
        /// </summary>
        /// <param name="offset">the distance in points, 0 or more.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetFooterOffset(float offset) {
            if (!(offset >= 0f) || float.IsInfinity(offset)) {
                pdf.Fail(new ArgumentException("The offset of the footer must be a number, 0 or more."));
                return this;
            }
            this.footerOffset = offset;
            return this;
        }

        /// <summary>Sets the bottom margin.</summary>
        public BigTable SetBottomMargin(float bottomMargin) {
            this.bottomMargin = bottomMargin;
            return this;
        }

        /// <summary>
        /// Starts the table on a page of the PDF that has other content above it,
        /// such as a heading, at y on that page. The next pages are new, and the
        /// table starts on them at the y of its location. The page is one that
        /// new Page(pdf, pageSize) has added to the PDF, and nothing is drawn on it
        /// after the table. When the header and the first row do not fit on the page
        /// above its bottom margin, the table starts on a new page instead, and draws
        /// nothing on it.
        /// </summary>
        /// <param name="page">the first page.</param>
        /// <param name="y">the top of the table on it.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetFirstPage(Page page, float y) {
            // A page of another PDF is refused: the table was drawn on it, and
            // its mistakes recorded on the other PDF (review of 17 October 2026)
            if (page != null && page.pdf != pdf) {
                pdf.Fail(new ArgumentException("The page belongs to another PDF."));
                return this;
            }
            this.firstPage = page;
            this.firstPageY = y;
            return this;
        }

        /// <summary>Returns the pages, which Complete has already added to the PDF.</summary>
        public List<Page> GetPages() {
            return pages;
        }

        // Creates the next page. It is added to the PDF right away, so the content
        // of the page before it is compressed and written, and its memory freed.
        private void NewPage() {
            if (pageNumber == 0 && StartsOnFirstPage()) {
                page = firstPage;
                top = firstPageY;
            } else {
                page = new Page(pdf, pageSize);
                top = this.y;
            }
            pages.Add(page);
            pageNumber++;
            footerDrawn = false;
            page.SetPenWidth(borderWidth);
            this.yText = top + verticalPadding + f1.ascent;
            this.highlightRow = true;
            // The header fields are the TH cells of the table the first time
            // they are drawn, and an artifact where they repeat on the next pages.
            StructElem? header = null;
            if (structElement == null) {
                structElement = page.AddStructElement(
                        page.structParent, StructElem.TABLE, null, true);
                header = StructElem.TH;
            }
            if (wrap) {
                DrawWrappedFields(headerLines, headerCount, null, f1, header, true);
            } else {
                DrawFieldsAndLine(headerFields, f1, header, true);
            }
            float extra = HeaderExtra();
            if (extra > 0f) {
                this.yText += extra;
            }
            this.yText += f1.descent + 2 * verticalPadding + f2.ascent;
            startNewPage = false;
            firstRowOnPage = true;
        }

        // Returns how much taller than one line the header is: 0 unless its
        // fields wrap onto more lines.
        private float HeaderExtra() {
            if (!wrap || headerCount <= 1) {
                return 0f;
            }
            return (float) ((float) (headerCount - 1) * (f1.ascent + f1.descent));
        }

        // Returns true when the table starts on the page SetFirstPage set: when the
        // header and the first row fit on it above its bottom margin. A first row
        // that wraps onto more lines than fit there, but fits a new page, starts
        // the table on the next page, so that the header is not left alone at
        // the bottom of this one; a first row too tall for a new page as well
        // starts here, as it is cut wherever it starts.
        private bool StartsOnFirstPage() {
            if (firstPage == null) {
                return false;
            }
            float need = firstPageY + f1.ascent + f1.descent + f2.ascent + f2.descent
                    + 4 * verticalPadding;
            float extra = HeaderExtra();
            if (extra > 0f) {
                need += extra;
            }
            float limit = firstPage.GetHeight() - bottomMargin;
            if (need > limit) {
                return false;
            }
            if (wrap && firstRow != null) {
                WrapFields(firstRow, false, out int lines);
                float lineHeight = f2.ascent + f2.descent;
                if (lines > 1 && FirstRowY(firstPageY) + (float) ((float) (lines - 1) * lineHeight) > limit
                        && FitsNewPage(lines)) {
                    return false;
                }
            }
            return true;
        }

        // Draws the footer of the page that was just finished, once. The page is
        // finished before the next one is created, so it is written complete.
        private void DrawFooter() {
            if (!footerDrawn && !string.IsNullOrEmpty(footerText)) {
                string text = footerText
                        .Replace("{page}", pageNumber.ToString(CultureInfo.InvariantCulture))
                        .Replace("{pages}", pageCount.ToString(CultureInfo.InvariantCulture));
                // The page number repeats on every page, which makes it an artifact:
                // AddFooter marks it as a pagination artifact, a footer.
                TextLine footer = new TextLine(footerFont ?? f1, text);
                if (footerFontSize > 0f) {
                    footer.SetFontSize(footerFontSize);
                }
                if (footerOffset >= 0f) {
                    page.AddFooter(footer, footerOffset);
                } else {
                    page.AddFooter(footer);
                }
            }
            footerDrawn = true;
        }

        private void DrawTextAndLine(string[] fields) {
            if (wrap) {
                DrawWrappedRow(fields);
                return;
            }
            if (startNewPage) {
                NewPage();
            }

            DrawFieldsAndLine(fields, f2, StructElem.TD, false);
            this.yText += f2.descent + 2 * verticalPadding + f2.ascent;
            if (this.yText > (this.page.GetHeight() - this.bottomMargin)) {
                DrawTheVerticalLines();
                DrawFooter();
                startNewPage = true;
            }
        }

        // Returns the baseline of the first row of a page, of a table whose top
        // is there, in the order NewPage adds it up: added up otherwise, it can
        // round to another float, and the count was a page off the drawing.
        private float FirstRowY(float top) {
            float y = top + verticalPadding + f1.ascent;
            float extra = HeaderExtra();
            if (extra > 0f) {
                y += extra;
            }
            y += f1.descent + 2 * verticalPadding + f2.ascent;
            return y;
        }

        // The y of the first row, where the pages are counted from, and the
        // height of its page: the first page can be of another size than the
        // next ones.
        private float FirstCountedRow(out float pageHeight) {
            if (StartsOnFirstPage()) {
                pageHeight = firstPage.GetHeight();
                return FirstRowY(firstPageY);
            }
            pageHeight = pageSize.GetHeight();
            return FirstRowY(this.y);
        }

        // Counts the pages the rows take, as DrawTextAndLine breaks them, so that
        // the "Page i of N" footer of a page can be drawn before the next page is
        // created. The location and the bottom margin are set after SetTableData,
        // so the pages are counted when the table is drawn.
        private int CountPages() {
            if (wrap) {
                return CountWrappedPages();
            }
            float yTop = FirstRowY(this.y);
            float yPos = FirstCountedRow(out float pageHeight);
            int count = 1;
            bool newPage = false;
            for (int i = 0; i < this.dataRows; i++) {
                if (newPage) {
                    count++;
                    pageHeight = pageSize.GetHeight();
                    yPos = yTop;
                    newPage = false;
                }
                yPos += f2.descent + 2 * verticalPadding + f2.ascent;
                if (yPos > (pageHeight - this.bottomMargin)) {
                    newPage = true;
                }
            }
            return count;
        }

        // Draws a row of the table. In a PDF/UA document the row is a TR element
        // and each field a TH or TD element that holds the text, and the shading
        // and the lines are artifacts. A row with no cell structure is drawn as
        // an artifact, which is what the header rows that repeat on the next
        // pages are.
        private void DrawFieldsAndLine(string[] fields, Font font, StructElem? cellStructure, bool header) {
            BeginRow(font, header, 0f);

            bool tagged = structElement != null && cellStructure != null;
            StructElement parent = page.structParent;
            StructElement rowElement = null;
            if (tagged) {
                rowElement = page.AddStructElement(structElement, StructElem.TR, null);
            }
            for (int i = 0; i < this.numberOfColumns; i++) {
                String text = checkLineBreaks ? Util.LineBreaksToSpaces(fields[columns[i]]) : fields[columns[i]];
                // A column the page was too narrow for holds as much of the
                // text as fits it, ending in " ..."; the cell of the structure
                // tree keeps the whole of the text, which is what a reader
                // reads. A column that was not cut is as wide as its widest
                // field, so every field of it is drawn whole and none is
                // measured here.
                String drawn = (clipped != null && clipped[i] < widths[i])
                        ? Fit(text, MeasureOf(header), clipped[i]) : text;
                float xText = TextX(i, header, drawn);
                if (tagged) {
                    // A cell holds its text and nothing else, so the cell
                    // element holds the marked content of the text: it needs
                    // no paragraph of its own, which would be another object
                    // for every cell.
                    page.structParent = rowElement;
                    // A text cut short to fit its column is described by the
                    // whole of it; a text drawn whole needs no description,
                    // which PAC warns of on text
                    String description = (drawn != text) ? text : null;
                    page.AddBDC(cellStructure.Value, null, null, description,
                            CellAttributes(cellStructure.Value));
                } else if (drawn.Length == 0) {
                    continue;   // An empty field draws nothing
                } else {
                    page.AddArtifactBMC();
                }
                if (drawn.Length > 0) {
                    DrawText(header, drawn, xText, this.yText);
                }
                page.AddEMC();
            }
            page.structParent = parent;
        }

        // Begins a row, extra taller than one line: its shading, and the line
        // above it, which is stroked with the page's other lines.
        private void BeginRow(Font font, bool header, float extra) {
            // The shading carries no meaning of its own.
            float[] shading = ShadingOf(header);
            if (shading != null) {
                page.AddArtifactBMC();
                HighlightRows(page, font, shading, extra);
                page.AddEMC();
            }
            // The line above the text, but above the header when SetTopLine
            // leaves it out
            if (borderColor != null && (topLine || !header)) {
                rowLines.Add(this.yText - font.ascent - verticalPadding);
            }
            page.SetBrushColor(Color.black);
        }

        // Returns the color of the row being drawn, or null when it is not
        // shaded: the header's color for the header, if it has one, and the
        // shading of every other row.
        private float[] ShadingOf(bool header) {
            if (header && headerColor != null) {
                this.highlightRow = false;
                return headerColor;
            }
            if (this.highlightRow) {
                this.highlightRow = false;
                return shadingColor;
            }
            this.highlightRow = true;
            return null;
        }

        // Returns true when the field has no text to draw, on any of its lines.
        private static bool IsEmpty(string[] lines) {
            foreach (string line in lines) {
                if (line.Length > 0) {
                    return false;
                }
            }
            return true;
        }

        // The attributes of a cell element: a header cell heads the column it is in.
        private static String CellAttributes(StructElem cellStructure) {
            return (cellStructure == StructElem.TH) ? "<</O /Table /Scope /Column>>" : null;
        }

        // Draws the lines of the page when it is done, as one path: the line
        // above each row, the vertical lines and the line under the last row.
        private void DrawTheVerticalLines() {
            if (borderColor == null) {
                rowLines.Clear();
                return;
            }
            // The lines of the table carry no meaning of their own.
            page.AddArtifactBMC();
            float[] original = page.GetPenColor();
            page.SetPenColor(borderColor);
            page.SetPenWidth(borderWidth);
            // The lines close the corners as a Table's do: each horizontal
            // line starts half the width of the pen left of the table, and
            // each vertical line runs half of it past the top and the bottom.
            float hWidth = borderWidth / 2;
            foreach (float y in rowLines) {
                page.MoveTo(vertLines[0] - hWidth, y);
                page.LineTo(vertLines[this.numberOfColumns], y);
            }
            rowLines.Clear();
            float bottom = this.yText - f2.ascent - verticalPadding;
            for (int i = 0; verticalLines && i <= this.numberOfColumns; i++) {
                page.MoveTo(vertLines[i], top - hWidth);
                page.LineTo(vertLines[i], bottom + hWidth);
            }
            // The line under the last row
            page.MoveTo(vertLines[0] - hWidth, bottom);
            page.LineTo(vertLines[this.numberOfColumns], bottom);
            page.StrokePath();
            page.SetPenColor(original);
            page.AddEMC();
        }

        // Counts, in each column, the fields that have text and the numbers
        // among them, as Table.RightAlignNumbers reads a number: a column most
        // of whose values are numbers is aligned to the right, and any other to
        // the left. A field that starts with a letter is not a number, and is
        // not read further, as a table can have a million of them.
        private void CountNumbers(string[] fields, int[] values, int[] numbers) {
            for (int i = 0; i < this.numberOfColumns; i++) {
                string text = fields[columns[i]];
                int start = 0;
                while (start < text.Length && text[start] == ' ') {
                    start++;
                }
                if (start == text.Length) {
                    continue;
                }
                values[i]++;
                char ch = text[start];
                if (!(ch >= 'A' && ch <= 'Z') && !(ch >= 'a' && ch <= 'z') && Table.IsNumber(text)) {
                    numbers[i]++;
                }
            }
        }

        /// <summary>
        /// Reads the data file to set the column widths, the column alignment and the header fields.
        /// The file is read as UTF-8. Its first line with a field for every column is the header,
        /// and the lines after it are the rows. A quoted field is read as RFC 4180 reads it, so a
        /// delimiter inside one is text, and a line break inside one goes on to the next line of
        /// the file and is drawn as a space.
        /// </summary>
        /// <param name="fileName">the data file.</param>
        /// <param name="delimiter">the field delimiter.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetTableData(string fileName, string delimiter) {
            int fieldsNeeded = this.fieldsNeeded;
            string[] header = new string[0];
            foreach (string[] fields in ReadDataFile(fileName, delimiter, fieldsNeeded, false)) {
                if (fields.Length >= fieldsNeeded) {
                    header = fields;
                    break;
                }
            }
            return SetTableData(header, false, ReadDataFile(fileName, delimiter, fieldsNeeded, true));
        }

        /// <summary>
        /// Sets the column widths, the column alignment and the header fields from rows that are
        /// not in a file: the results of a query, or a list of objects. The rows are enumerated
        /// twice, once here to measure the columns and once by Complete to draw them, and neither
        /// keeps them, so an IEnumerable that runs the query again, or maps the objects to fields
        /// as it goes, keeps the memory flat. A row without a field for every column is skipped,
        /// as a short line of a file is, and a line break in a field is drawn as a space.
        /// </summary>
        /// <param name="header">the header fields, with a field for every column.</param>
        /// <param name="rows">the fields of each row, in the order they are drawn.</param>
        /// <returns>this BigTable object.</returns>
        public BigTable SetTableData(string[] header, IEnumerable<string[]> rows) {
            return SetTableData(header, true, rows);
        }

        // With checkLineBreaks, each field is looked at for line breaks to draw as
        // spaces; the rows of a data file have them as spaces already.
        private BigTable SetTableData(string[] header, bool checkLineBreaks, IEnumerable<string[]> rows) {
            this.checkLineBreaks = checkLineBreaks;
            if (header.Length < this.fieldsNeeded) {
                pdf.Fail(new ArgumentException("The header does not have a field for every column."));
            }
            this.rows = rows;
            this.firstRow = null;
            this.vertLines = new float[this.numberOfColumns + 1];
            this.headerFields = (string[]) header.Clone();
            this.widths = new float[this.numberOfColumns];
            this.alignment = new Alignment[this.numberOfColumns];

            Measure(header, true);
            int rowNumber = 0;
            int[] values = new int[this.numberOfColumns];
            int[] numbers = new int[this.numberOfColumns];
            foreach (string[] fields in rows) {
                if (fields.Length < this.fieldsNeeded) {
                    continue;
                }
                if (rowNumber == 0) {
                    firstRow = (string[]) fields.Clone();
                }
                Measure(fields, false);
                CountNumbers(fields, values, numbers);
                rowNumber++;
            }
            this.dataRows = rowNumber;
            for (int i = 0; i < this.numberOfColumns; i++) {
                alignment[i] = (numbers[i] > values[i] - numbers[i]) ? Alignment.RIGHT : Alignment.LEFT;
            }

            SetVertLines();
            return this;
        }

        // Widens the columns to fit the fields of a row. The widths are those of
        // the text, and SetVertLines adds the padding, so it can be set later.
        // Widens the columns to fit the fields of a row, measured in the font
        // the row is drawn with: the header font for the header and the body
        // font for a row under it.
        private void Measure(string[] fields, bool header) {
            for (int i = 0; i < this.numberOfColumns; i++) {
                String text = checkLineBreaks ? Util.LineBreaksToSpaces(fields[columns[i]]) : fields[columns[i]];
                float width = MeasureOf(header).Width(text);
                if (width > widths[i]) {
                    this.widths[i] = width;
                }
            }
        }

        // Sets the x coordinates of the vertical lines from the location, the
        // column widths and the padding.
        // Puts each vertical line where the columns before it end, and cuts
        // the last of the columns back when they run past the right edge of
        // the page: a column as wide as its widest field is what the table
        // asks for, and a table wider than its page draws the last of its
        // columns off the edge, where they are lost. The columns are cut from
        // the last one back, so the table keeps the widths it asked for as
        // far as the page allows, and the fields of a column that was cut are
        // drawn with the end of their text replaced by " ...".
        private void SetVertLines() {
            if (percents != null && percents.Length != this.widths.Length) {
                // The columns were set again after the percentages: fewer threw, and
            // more were drawn past the page (review of 12 October 2026, C4)
                int count = percents.Length;
                percents = null;
                pdf.Fail(new ArgumentException("The table has " + this.widths.Length.ToString(
                        CultureInfo.InvariantCulture)
                        + " columns, and " + count.ToString(CultureInfo.InvariantCulture)
                        + " percentages: give one for each column."));
            }
            if (points != null && points.Length != this.widths.Length) {
                int count = points.Length;
                points = null;
                pdf.Fail(new ArgumentException("The table has " + this.widths.Length.ToString(
                        CultureInfo.InvariantCulture)
                        + " columns, and " + count.ToString(CultureInfo.InvariantCulture)
                        + " widths: give one for each column."));
            }
            this.wrap = wrapText;
            if (wrap) {
                SetWrapWidths();
                return;
            }
            if (percents != null || points != null) {
                SetVertLinesInPercent();
                return;
            }
            float[] widths = (float[]) this.widths.Clone();
            // The table is drawn between the margin it starts at and the same
            // margin on the right of the page.
            float room = pageSize.GetWidth() - 2 * this.x - widths.Length * 2 * this.padding;
            float least = Math.Max(f1.StringWidth(ELLIPSIS), f2.StringWidth(ELLIPSIS));
            float total = 0f;
            foreach (float width in widths) {
                total += width;
            }
            this.clipped = null;
            for (int i = widths.Length - 1; i >= 0 && total > room; i--) {
                float cut = Math.Min(total - room, Math.Max(widths[i] - least, 0f));
                if (cut > 0f) {
                    widths[i] -= cut;
                    total -= cut;
                    if (this.clipped == null) {
                        this.clipped = (float[]) this.widths.Clone();
                    }
                    this.clipped[i] = widths[i];
                }
            }
            float vertLineX = this.x;
            this.vertLines[0] = vertLineX;
            for (int i = 0; i < widths.Length; i++) {
                vertLineX += widths[i] + 2 * this.padding;
                this.vertLines[i + 1] = vertLineX;
            }
        }

        // Puts each vertical line where the columns before it end, each column
        // the percentage of the table's width SetColumnWidthsInPercent gives
        // it, its padding in it, and cuts the fields of a column narrower than
        // its widest field.
        private void SetVertLinesInPercent() {
            float[] given = GivenWidths();
            this.clipped = null;
            float vertLineX = this.x;
            this.vertLines[0] = vertLineX;
            for (int i = 0; i < given.Length; i++) {
                float width = given[i];
                float text = Math.Max(0f, width - 2 * this.padding);
                if (this.widths[i] > text) {
                    if (this.clipped == null) {
                        this.clipped = (float[]) this.widths.Clone();
                    }
                    this.clipped[i] = text;
                }
                vertLineX += width;
                this.vertLines[i + 1] = vertLineX;
            }
        }

        // The mark that ends a field whose text was cut to fit its column,
        // which takes the place of the last four characters of what fits.
        private const string ELLIPSIS = " ...";

        // The width of each column, in points: those of SetColumnWidths, or
        // the percentages of SetColumnWidthsInPercent of the table's width,
        // the width of the page less the margin of SetLocation on each side.
        private float[] GivenWidths() {
            if (points != null) {
                return (float[]) points.Clone();
            }
            float tableWidth = pageSize.GetWidth() - 2 * this.x;
            if (!(tableWidth > 0f)) {
                // The columns were as wide as less than nothing (review of 12 October
                // 2026, T5)
                pdf.Fail(new ArgumentException(
                        "The margin of the table, its x, is half the width of the page or more: the columns have no room."));
                tableWidth = 0f;
            }
            // The shares are added up and taken in double, the largest float a
            // share as any other: tableWidth*percent was an infinity, and the
            // document failed (review of 12 October 2026, T5)
            double total = 0.0;
            foreach (float percent in percents) {
                total += percent;
            }
            float[] widths = new float[percents.Length];
            for (int i = 0; i < percents.Length; i++) {
                // Percentages that are all 0 share the width equally.
                widths[i] = (total > 0.0) ? (float) ((
                        double) tableWidth * percents[i] / total) : tableWidth / percents.Length;
            }
            return widths;
        }

        // The text as much of it as fits the width, ending in the mark that
        // says it was cut. The mark takes the place of the last four
        // characters of what fits, rather than being added to them, so the
        // text stays inside the column. The text is cut between code points,
        // as in the other ports, and a surrogate pair is never cut in half.
        internal static string Fit(string text, TextMeasure m, float width) {
            if (m.Width(text) <= width) {
                return text;
            }
            return Cut(text, m, width);
        }

        // As much of the text as fits the width with the mark that says it was
        // cut, the mark in place of the last four characters of what fits; or
        // "" when the width is too narrow for the mark.
        internal static string Cut(string text, TextMeasure m, float width) {
            // Where each code point starts, and where the text ends.
            List<int> starts = new List<int>(text.Length + 1);
            for (int i = 0; i < text.Length; i += Util.CharCount(text, i)) {
                starts.Add(i);
            }
            starts.Add(text.Length);
            int end = 0;                    // The most code points that fit.
            int high = starts.Count - 1;
            while (end < high) {
                int middle = end + (high - end + 1) / 2;
                if (m.Width(text.Substring(0, starts[middle])) <= width) {
                    end = middle;
                } else {
                    high = middle - 1;
                }
            }
            end = Math.Max(0, end - ELLIPSIS.Length);
            while (end > 0 && m.Width(text.Substring(0, starts[end]) + ELLIPSIS) > width) {
                end--;
            }
            if (m.font.StringWidth(ELLIPSIS) > width) {
                // A column too narrow for the mark draws nothing: the mark was drawn
                // over the next column (review of 12 October 2026, T5)
                return "";
            }
            return text.Substring(0, starts[end]) + ELLIPSIS;
        }

        // Yields the fields of the lines of the data file, which is read as UTF-8
        // only, as in the other ports, after the byte order mark at its start, if
        // there is one. The quoted fields are read as RFC 4180 does, so a delimiter
        // inside one is text and not a column break, and one with line breaks takes
        // the lines up to its closing quote. With skipHeader, the rows
        // start after the header: the first line with at least fieldsNeeded fields.
        private static IEnumerable<string[]> ReadDataFile(
                string fileName, string delimiter, int fieldsNeeded, bool skipHeader) {
            using (StreamReader reader = new StreamReader(fileName, new UTF8Encoding(false), false)) {
                if (reader.Peek() == '\uFEFF') {
                    reader.Read();
                }
                string line;
                while ((line = reader.ReadLine()) != null) {
                    string[] fields = Util.ReadRecord(line, reader, delimiter);
                    if (skipHeader) {
                        skipHeader = fields.Length < fieldsNeeded;
                        continue;
                    }
                    yield return fields;
                }
            }
        }

        /// <summary>
        /// Draws the rows, then the vertical lines, with the footer on every page.
        /// The pages are added to the PDF as they are drawn, so the document does not hold them
        /// all. Call it after the location, the bottom margin and the table data have been set.
        /// A table without data draws nothing.
        /// </summary>
        public void Complete() {
            if (rows == null) {
                return;
            }
            this.pageCount = CountPages();
            NewPage();
            foreach (string[] fields in rows) {
                if (fields.Length < this.fieldsNeeded) {
                    continue;
                }
                this.DrawTextAndLine(fields);
            }
            if (!startNewPage) {    // Else the last row filled the page, whose lines are drawn
                DrawTheVerticalLines();
            }
            DrawFooter();
        }

        // The wrapping of the fields, with SetWrapText

        // Gives each column the width of its text, and puts each vertical line
        // where the columns before it end: the widths of SetColumnWidthsInPercent,
        // or each column as wide as its widest field when they fit the page; when
        // they do not, the columns narrower than an equal share of what is left
        // keep their widths, from the narrowest, and the others share the rest
        // equally. No field is cut: each wraps within its column.
        private void SetWrapWidths() {
            int n = this.widths.Length;
            this.clipped = null;
            this.textWidths = new float[n];
            float vertLineX = this.x;
            this.vertLines[0] = vertLineX;
            if (percents != null || points != null) {
                float[] given = GivenWidths();
                for (int i = 0; i < given.Length; i++) {
                    float width = given[i];
                    this.textWidths[i] = Math.Max(0f, width - 2 * this.padding);
                    vertLineX += width;
                    this.vertLines[i + 1] = vertLineX;
                }
            } else {
                Array.Copy(this.widths, this.textWidths, n);
                float room = pageSize.GetWidth() - 2 * this.x - (float) ((float) (n * 2) * this.padding);
                float total = 0f;
                foreach (float width in this.widths) {
                    total += width;
                }
                if (total > room) {
                    // From the narrowest column, in the order of the columns among
                    // those as wide: a stable sort, as Go's sort.SliceStable, which
                    // Array.Sort is not
                    int[] order = new int[n];
                    for (int i = 0; i < n; i++) {
                        order[i] = i;
                        for (int j = i; j > 0 && this.widths[order[j]] < this.widths[order[j - 1]]; j--) {
                            int swap = order[j];
                            order[j] = order[j - 1];
                            order[j - 1] = swap;
                        }
                    }
                    float remaining = room;
                    int left = n;
                    float share = -1f;
                    foreach (int i in order) {
                        if (share < 0f) {
                            float fair = Math.Max(0f, remaining / (float) left);
                            if (this.widths[i] <= fair) {
                                remaining -= this.widths[i];
                                left--;
                                continue;
                            }
                            share = fair;
                        }
                        this.textWidths[i] = share;
                    }
                }
                for (int i = 0; i < n; i++) {
                    vertLineX += this.textWidths[i] + 2 * this.padding;
                    this.vertLines[i + 1] = vertLineX;
                }
            }
            // When every field fits its column, the rows are drawn as they are,
            // without a look at where they wrap
            this.wrap = false;
            for (int i = 0; i < n; i++) {
                this.wrap |= this.widths[i] > this.textWidths[i];
            }
            if (!wrap) {
                return;
            }
            this.headerLines = WrapFields(headerFields, true, out this.headerCount);
        }

        // Returns the lines of each field of the row drawn, wrapped to the width
        // of its column in the font, and the most lines of any of them.
        private string[][] WrapFields(string[] fields, bool header, out int count) {
            string[][] lines = new string[this.numberOfColumns][];
            count = 1;
            for (int i = 0; i < this.numberOfColumns; i++) {
                string text = checkLineBreaks ? Util.LineBreaksToSpaces(fields[columns[i]]) : fields[columns[i]];
                lines[i] = Wrap(text, MeasureOf(header), textWidths[i]);
                count = Math.Max(count, lines[i].Length);
            }
            return lines;
        }

        // Where each code point of the text starts, and where the text ends.
        internal static List<int> CodePointStarts(string text) {
            List<int> starts = new List<int>(text.Length + 1);
            for (int i = 0; i < text.Length; i += Util.CharCount(text, i)) {
                starts.Add(i);
            }
            starts.Add(text.Length);
            return starts;
        }

        // Returns the lines of the text within the width: its words, the parts
        // between its spaces, as many on a line as fit, a word wider than the
        // width broken between its characters, its code points, at least one on
        // a line. An empty text, or one of spaces, is one empty line.
        internal static string[] Wrap(string text, TextMeasure m, float width) {
            // A field that needs shaping, a mark or a joiner anywhere in it, is
            // drawn with no ligatures, though a word of it alone would have them
            if (m.ByRuns() && !(m.font.Ligates() && Page.NeedsShaping(m.font, text))) {
                return WrapByRuns(text, m, width);
            }
            List<string> lines = new List<string>(1);
            string line = "";
            foreach (string word in text.Split(' ')) {
                if (word.Length == 0) {
                    continue;
                }
                if (line.Length != 0) {
                    string candidate = line + " " + word;
                    if (m.Width(candidate) <= width) {
                        line = candidate;
                        continue;
                    }
                    lines.Add(line);
                    line = "";
                }
                if (m.Width(word) <= width) {
                    line = word;
                    continue;
                }
                line = BreakWord(lines, word, m, width);
            }
            lines.Add(line);
            return lines.ToArray();
        }

        // Wrap of a text drawn in the font alone: the line measured as it
        // grows, a word at a time, by the runs of the font, and built in one
        // buffer, the same lines to the bit as the line measured and copied
        // whole again for each word, which made a field cost about the square
        // of its words (9.2.3), as TextBlock measures its lines.
        private static string[] WrapByRuns(string text, TextMeasure m, float width) {
            Font font = m.font;
            List<string> lines = new List<string>(1);
            StringBuilder line = new StringBuilder();
            Font.Run lineRun = default(Font.Run);
            Font.Run space = font.TextRun(" ");
            foreach (string word in text.Split(' ')) {
                if (word.Length == 0) {
                    continue;
                }
                Font.Run wordRun = font.TextRun(word);
                float w;
                if (line.Length > 0) {
                    Font.Run joined = font.JoinRuns(font.JoinRuns(lineRun, space), wordRun);
                    w = font.RunWidth(joined, font.size);
                    if (w < 0f) {
                        // Too many units to sum exactly: the line measured whole
                        w = m.Width(line + " " + word);
                    }
                    if (w <= width) {
                        line.Append(' ').Append(word);
                        lineRun = joined;
                        continue;
                    }
                    lines.Add(line.ToString());
                    line.Clear();
                }
                w = font.RunWidth(wordRun, font.size);
                if (w < 0f) {
                    w = m.Width(word);
                }
                if (w <= width) {
                    line.Append(word);
                    lineRun = wordRun;
                    continue;
                }
                string rest = BreakWord(lines, word, m, width);
                line.Append(rest);
                lineRun = font.TextRun(rest);
            }
            lines.Add(line.ToString());
            return lines.ToArray();
        }

        // Adds the lines of a word wider than the width, broken between its
        // code points, and returns the rest of it, which fits on a line.
        private static string BreakWord(List<string> lines, string word, TextMeasure m, float width) {
            List<int> starts = CodePointStarts(word);
            int first = 0;                  // The first code point left
            int last = starts.Count - 1;    // The code points of the word
            while (true) {
                int end = CodePointsThatFit(word, starts, first, m, width);
                if (first + end == last) {
                    return word.Substring(starts[first]);
                }
                lines.Add(word.Substring(starts[first], starts[first + end] - starts[first]));
                first += end;
            }
        }

        // Returns how many of the code points of the word from the first fit the
        // width: at least one, so that a column too narrow for a character still
        // draws the text, a character on each line.
        internal static int CodePointsThatFit(string word, List<int> starts, int first, TextMeasure m, float width) {
            int end = 1;
            int high = starts.Count - 1 - first;
            // The search goes no further than the first start of the code
            // points, found by doubling, that is too wide: from the whole of
            // them, a word broken into thousands of lines took time that grew
            // with the square of its length.
            for (int n = 2; n < high; n *= 2) {
                if (m.Width(word.Substring(starts[first], starts[first + n] - starts[first])) > width) {
                    high = n - 1;
                    break;
                }
                end = n;
            }
            while (end < high) {
                int middle = end + (high - end + 1) / 2;
                if (m.Width(word.Substring(starts[first], starts[first + middle] - starts[first])) <= width) {
                    end = middle;
                } else {
                    high = middle - 1;
                }
            }
            return end;
        }

        // Returns the most lines of a row whose first line is at y that the page
        // holds above the limit: at least one.
        internal static int MostLines(float y, float limit, float lineHeight) {
            int most = 1;
            while (y + (float) ((float) most * lineHeight) <= limit) {
                most++;
            }
            return most;
        }

        // Draws a row of fields that wrap: on the next page when it does not fit
        // what is left of this one, cut at the lines a whole page holds when it
        // does not fit that either.
        private void DrawWrappedRow(string[] fields) {
            if (startNewPage) {
                NewPage();
            }
            Font font = f2;
            float lineHeight = font.ascent + font.descent;
            string[][] lines = WrapFields(fields, false, out int count);
            float limit = page.GetHeight() - bottomMargin;
            if (count > 1 && this.yText + (float) ((float) (count - 1) * lineHeight) > limit && !firstRowOnPage) {
                DrawTheVerticalLines();
                DrawFooter();
                NewPage();
                limit = page.GetHeight() - bottomMargin;
            }
            string[] whole = null;
            if (count > 1 && this.yText + (float) ((float) (count - 1) * lineHeight) > limit) {
                int most = MostLines(this.yText, limit, lineHeight);
                if (most < count) {
                    whole = new string[this.numberOfColumns];
                    for (int i = 0; i < lines.Length; i++) {
                        if (lines[i].Length > most) {
                            whole[i] = checkLineBreaks ? Util.LineBreaksToSpaces(
                                    fields[columns[i]]) : fields[columns[i]];
                            string[] cut = new string[most];
                            Array.Copy(lines[i], cut, most);
                            cut[most - 1] = Mark(cut[most - 1], MeasureOf(false), textWidths[i]);
                            lines[i] = cut;
                        }
                    }
                    count = most;
                }
            }
            DrawWrappedFields(lines, count, whole, font, StructElem.TD, false);
            firstRowOnPage = false;
            if (count > 1) {
                this.yText += (float) ((float) (count - 1) * lineHeight);
            }
            this.yText += font.descent + 2 * verticalPadding + font.ascent;
            if (this.yText > limit) {
                DrawTheVerticalLines();
                DrawFooter();
                startNewPage = true;
            }
        }

        // Returns true when a row of the lines fits whole on a new page. The
        // first row, which may have room for one line on the page SetFirstPage
        // set, starts the table on the next page when it fits there: it was cut
        // at the lines that fit, though the next page had room for all of them.
        private bool FitsNewPage(int lines) {
            float lineHeight = f2.ascent + f2.descent;
            return FirstRowY(this.y) + (float) ((float) (
                    lines - 1) * lineHeight) <= pageSize.GetHeight() - bottomMargin;
        }

        // Returns the line with the mark that says the text goes on, cut to make
        // room for it within the width.
        private static string Mark(string line, TextMeasure m, float width) {
            string marked = line + ELLIPSIS;
            if (m.Width(marked) <= width) {
                return marked;
            }
            return Cut(line, m, width);
        }

        // Draws a row of the lines of its fields, count lines tall, as
        // DrawFieldsAndLine draws a row of one line: the cell of a field holds all
        // of its lines, and the whole of the text of a field that was cut,
        // whole[i] when there is one.
        private void DrawWrappedFields(
                string[][] lines, int count, string[] whole, Font font, StructElem? cellStructure, bool header) {
            float lineHeight = font.ascent + font.descent;
            float extra = 0f;
            if (count > 1) {
                extra = (float) ((float) (count - 1) * lineHeight);
            }
            BeginRow(font, header, extra);

            bool tagged = structElement != null && cellStructure != null;
            StructElement parent = page.structParent;
            StructElement rowElement = null;
            if (tagged) {
                rowElement = page.AddStructElement(structElement, StructElem.TR, null);
            }
            for (int i = 0; i < this.numberOfColumns; i++) {
                if (tagged) {
                    page.structParent = rowElement;
                    string description = (whole != null) ? whole[i] : null;
                    page.AddBDC(cellStructure.Value, null, null, description,
                            CellAttributes(cellStructure.Value));
                } else if (IsEmpty(lines[i])) {
                    continue;   // An empty field draws nothing
                } else {
                    page.AddArtifactBMC();
                }
                for (int k = 0; k < lines[i].Length; k++) {
                    string line = lines[i][k];
                    if (line.Length == 0) {
                        continue;
                    }
                    float xText = TextX(i, header, line);
                    float yText = this.yText;
                    if (k > 0) {
                        yText += (float) ((float) k * lineHeight);
                    }
                    DrawText(header, line, xText, yText);
                }
                page.AddEMC();
            }
            page.structParent = parent;
        }

        // Fills the background of a row, extra taller than one line.
        private void HighlightRows(Page page, Font font, float[] color, float extra) {
            float[] original = page.GetBrushColor();
            page.SetBrushColor(color);
            float bottom = this.yText + font.descent + verticalPadding;
            if (extra > 0f) {
                bottom = this.yText + extra + font.descent + verticalPadding;
            }
            page.FillRectBetween(vertLines[0], this.yText - font.ascent - verticalPadding,
                    vertLines[this.numberOfColumns], bottom);
            page.SetBrushColor(original);
        }

        // Counts the pages the rows take as DrawWrappedRow breaks them, reading the
        // rows once more, so that the footer of each page says how many there are.
        // The arithmetic is that of the drawing, in its order.
        private int CountWrappedPages() {
            Font font = f2;
            float lineHeight = font.ascent + font.descent;
            float yTop = FirstRowY(this.y);
            float yPos = FirstCountedRow(out float pageHeight);
            int count = 1;
            bool newPage = false;
            bool first = true;
            foreach (string[] fields in rows) {
                if (fields.Length < this.fieldsNeeded) {
                    continue;
                }
                if (newPage) {
                    count++;
                    pageHeight = pageSize.GetHeight();
                    yPos = yTop;
                    newPage = false;
                    first = true;
                }
                WrapFields(fields, false, out int lines);
                float limit = pageHeight - this.bottomMargin;
                if (lines > 1 && yPos + (float) ((float) (lines - 1) * lineHeight) > limit && !first) {
                    count++;
                    pageHeight = pageSize.GetHeight();
                    yPos = yTop;
                    limit = pageHeight - this.bottomMargin;
                }
                if (lines > 1 && yPos + (float) ((float) (lines - 1) * lineHeight) > limit) {
                    lines = Math.Min(lines, MostLines(yPos, limit, lineHeight));
                }
                if (lines > 1) {
                    yPos += (float) ((float) (lines - 1) * lineHeight);
                }
                yPos += font.descent + 2 * verticalPadding + font.ascent;
                first = false;
                if (yPos > limit) {
                    newPage = true;
                }
            }
            return count;
        }

        // Measures text in a font, and in its fallback font, if it has one, the
        // characters the font does not have.
        internal sealed class TextMeasure {
            internal readonly Font font;
            internal readonly Font fallback;

            internal TextMeasure(Font font, Font fallback) {
                this.font = font;
                this.fallback = fallback;
            }

            // Whether the text can be measured by the runs of the font: with
            // no fallback font, which measures in its own way, and a font
            // whose widths are sums of whole font units.
            internal bool ByRuns() {
                return fallback == null && font.MeasuresByRuns();
            }

            internal float Width(string text) {
                if (fallback == null) {
                    return font.StringWidth(font.size, text);
                }
                return font.StringWidth(fallback, font.size, text);
            }
        }

        // Returns where the text of the column starts: after the padding on the
        // left, or before it on the right for a right-aligned column, or halfway
        // between the two for a centered one. A column set to CENTER was drawn on
        // the left until 9.2.7.
        private float TextX(int i, bool header, String text) {
            float left = vertLines[i] + this.padding;
            if (alignment[i] == Alignment.RIGHT) {
                return (vertLines[i + 1] - this.padding) - MeasureOf(header).Width(text);
            }
            if (alignment[i] == Alignment.CENTER) {
                float right = vertLines[i + 1] - this.padding;
                return left + (right - left - MeasureOf(header).Width(text)) / 2f;
            }
            return left;
        }

        // Returns the measure of the header's font with its fallback font, or
        // of the rows' with theirs: by the row, not by the font, as the header
        // and the rows can have one font and fallback fonts of their own.
        internal TextMeasure MeasureOf(bool header) {
            if (header) {
                return new TextMeasure(f1, fallback1);
            }
            return new TextMeasure(f2, fallback2);
        }

        // Draws the text at its baseline, in the font and its fallback font, if
        // it has one.
        private void DrawText(bool header, string text, float x, float y) {
            TextMeasure m = MeasureOf(header);
            Font font = m.font;
            Font fallback = m.fallback;
            if (fallback == null) {
                page.DrawTextLine(font, text, x, y);
                return;
            }
            page.DrawString(font, fallback, font.size, text, x, y);
        }
    }
}
