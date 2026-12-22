/*
 * TableTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.File;
import java.io.FileOutputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class TableTest {
    @AfterEach
    void forbidCoreFonts() {
        TestSupport.allowCoreFonts(false);
    }

    @TempDir
    File tempDir;

    private static List<List<Cell>> rows(Font font, int count, int columns) {
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        for (int r = 0; r < count; r++) {
            List<Cell> row = new ArrayList<Cell>();
            for (int c = 0; c < columns; c++) {
                row.add(new Cell(font, columns == 1 ? "row" + r : "r" + r + "c" + c));
            }
            data.add(row);
        }
        return data;
    }

    @Test
    void setTextAlignmentIsBigTablesNameForSetTextAlignmentInColumn() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Table table = new Table().setTableData(rows(TestSupport.helvetica(pdf), 4, 3), 1);
        table.setTextAlignment(1, Alignment.RIGHT);
        for (int r = 0; r < 4; r++) {
            assertEquals(Alignment.LEFT, table.getRow(r).get(0).getTextAlignment());
            assertEquals(Alignment.RIGHT, table.getRow(r).get(1).getTextAlignment());
        }
    }

    @Test
    void measuringAndDrawingReturnTheSameCorner() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Table table = new Table().setTableData(rows(font, 5, 3), 1).setLocation(20f, 20f);
        TestSupport.assertXY(245f, 109.36f, table.drawOn((Page) null));
        TestSupport.assertXY(245f, 109.36f, table.drawOn(new Page(pdf, Letter.PORTRAIT)));
    }

    @Test
    void measuringFirstStillDrawsEveryRowOnThePage() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Table table = new Table().setTableData(rows(TestSupport.helvetica(pdf), 60, 1), 1).setLocation(20f, 20f);
        table.drawOn((Page) null);
        Page page = new Page(pdf, Letter.PORTRAIT);
        table.drawOn(page);
        String content = TestSupport.content(page);
        assertTrue(content.contains(TestSupport.hex("row0")));
        assertTrue(content.contains(TestSupport.hex("row1")));
        assertEquals(42, table.getRowsRendered());
    }

    @Test
    void headerRowsRepeatOnEveryPage() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Table table = new Table().setTableData(rows(TestSupport.helvetica(pdf), 60, 1), 1).setLocation(20f, 20f);
        List<Page> pages = new ArrayList<Page>();
        TestSupport.assertXY(95f, 341.696f, table.drawOn(pdf, pages, Letter.PORTRAIT));
        assertEquals(2, pages.size());
        String first = TestSupport.content(pages.get(0));
        String second = TestSupport.content(pages.get(1));
        assertTrue(first.contains(TestSupport.hex("row0")) && second.contains(TestSupport.hex("row0")));
        assertTrue(first.contains(TestSupport.hex("row1")) && !second.contains(TestSupport.hex("row1")));
        assertTrue(!first.contains(TestSupport.hex("row59")) && second.contains(TestSupport.hex("row59")));
    }

    // A row taller than the page is refused, rather than asked a new page for
    // forever, and no longer drawn off the page (issue #4).
    @Test
    void aRowTallerThanThePageIsRefusedRatherThanAskedForForever() throws Exception {
        final PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < 200; i++) {
            text.append("word").append(i).append(' ');
        }
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        List<Cell> header = new ArrayList<Cell>();
        header.add(new Cell(font, "header"));
        data.add(header);
        List<Cell> row = new ArrayList<Cell>();
        Cell tall = new Cell(font);
        tall.setTextBlock(new TextBlock(font, text.toString())).setWidth(70f);
        row.add(tall);
        data.add(row);
        final Table table = new Table().setTableData(data, 1).setLocation(50f, 50f).setBottomMargin(20f);
        assertTrue(tall.getHeight(66f) > 792f);      // taller than a Letter page
        final List<Page> pages = new ArrayList<Page>();
        // Asked for pages forever before, and then drawn off the page.
        assertThrows(IllegalStateException.class, () -> table.drawOn(pdf, pages, Letter.PORTRAIT));
        assertEquals(1, pages.size());
        assertEquals(-1, table.getRowsRendered());
        Exception e = assertThrows(IllegalStateException.class, () -> pdf.complete());
        assertTrue(e.getMessage().contains("cannot be split across pages"), e.getMessage());
    }

    // A cell drawn whole, as a TextBlock is, that is taller than a page ran off
    // the page with no error, and what did not fit was lost (issue #4, 15 October
    // 2026): it fails, and the same text in a text cell goes on over the pages.
    private static void drawThreeRows(PDF pdf, float y, float bodySize) throws Exception {
        Font font = TestSupport.helvetica(pdf);
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "header"))));
        data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "x").setFontSize(bodySize))));
        data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "footer"))));
        Table table = new Table().setTableData(data, 1).setNumberOfFooterRows(1);
        table.setLocation(50f, y);
        table.setBottomMargin(20f);
        List<Page> pages = new ArrayList<Page>();
        table.drawOn(pdf, pages, Letter.PORTRAIT);
        pdf.addPages(pages);
    }

    // Header and footer rows that run off the page were lost with no error: a
    // page total was drawn at 781.9 to 799.7 of 792 (the review of 30 October
    // 2026, E3). They fail as a row of the body does, and rows that only reach
    // into the bottom margin are drawn, as those of the body are.
    @Test
    void headerAndFooterRowsThatRunOffThePageFail() throws Exception {
        Exception e = assertThrows(IllegalStateException.class,
                () -> drawThreeRows(TestSupport.newPDF(), 780f, 12f));
        assertTrue(e.getMessage().contains("The header rows of the table"), e.getMessage());
        e = assertThrows(IllegalStateException.class, () -> drawThreeRows(TestSupport.newPDF(), 50f, 610f));
        assertTrue(e.getMessage().contains("The footer rows of the table"), e.getMessage());
        PDF pdf = TestSupport.newPDF();
        drawThreeRows(pdf, 30f, 610f);
        pdf.complete();
    }

    @Test
    void aCellTallerThanAPageThatCannotBeSplitFails() throws Exception {
        StringBuilder words = new StringBuilder();
        for (int i = 0; i < 200; i++) {
            words.append("word").append(i).append(' ');
        }

        final PDF pdf = TestSupport.newPDF();
        final List<Page> pages = new ArrayList<Page>();
        final Table table = tallCellTable(pdf, words.toString(), true);
        assertThrows(IllegalStateException.class, () -> table.drawOn(pdf, pages, Letter.PORTRAIT));
        assertEquals(1, pages.size(), "want the one page the row would have been drawn on");
        pdf.addPages(pages);
        Exception e = assertThrows(IllegalStateException.class, () -> pdf.complete());
        assertTrue(e.getMessage().contains("cannot be split across pages"), e.getMessage());
        assertTrue(e.getMessage().contains("The row at index 1 of the table"), e.getMessage());

        PDF text = TestSupport.newPDF();
        List<Page> textPages = new ArrayList<Page>();
        tallCellTable(text, words.toString(), false).drawOn(text, textPages, Letter.PORTRAIT);
        assertEquals(6, textPages.size(), "the text cell takes 6 pages");
        text.addPages(textPages);
        text.complete();
    }

    private static Table tallCellTable(PDF pdf, String words, boolean textBlock) throws Exception {
        Font font = TestSupport.plexSans(pdf);
        Cell cell = new Cell(font, words);
        if (textBlock) {
            cell = new Cell(font, "");
            cell.setTextBlock(new TextBlock(font, words));
        }
        cell.setWidth(70f);
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "header"))));
        data.add(new ArrayList<Cell>(Arrays.asList(cell)));
        return new Table().setTableData(data, 1).setLocation(50f, 50f).setBottomMargin(20f);
    }

    @Test
    void aHeaderTallerThanHalfThePageIsDrawnOnTheFirstPageAlone() throws Exception {
        // Repeated, a header that fills most of a page leaves a line or two of
        // the body to each page: a Markdown table of 20 rows ran to 553 pages
        // (found by fuzzing, 8 October 2026). It is drawn once, as TH cells,
        // and the body has the whole of the next pages.
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < 30; i++) {
            text.append("word").append(i).append(' ');
        }
        Cell header = new Cell(font);
        header.setTextBlock(new TextBlock(font, text.toString())).setWidth(70f);
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        List<Cell> headerRow = new ArrayList<Cell>();
        headerRow.add(header);
        data.add(headerRow);
        data.addAll(rows(font, 60, 1));
        Table table = new Table().setTableData(data, 1).setLocation(50f, 50f).setBottomMargin(20f);
        float h = header.getHeight(66f);
        assertTrue(h > (792f - 20f - 50f) / 2f && h < 792f - 20f - 50f, "header height " + h);
        List<Page> pages = new ArrayList<Page>();
        table.drawOn(pdf, pages, Letter.PORTRAIT);
        assertEquals(-1, table.getRowsRendered());
        // About 17 rows under the header, 42 on the next page and the last one
        // on the third; repeated, the header left 17 to every page, 4 pages.
        assertEquals(3, pages.size());
        for (int i = 0; i < pages.size(); i++) {
            assertEquals(i == 0, TestSupport.content(pages.get(i)).contains(TestSupport.hex("word0")),
                    "page " + (i + 1));
        }
        assertTrue(TestSupport.content(pages.get(pages.size() - 1)).contains(TestSupport.hex("row59")));
    }

    @Test
    void theFileConstructorDropsAByteOrderMarkAndPadsShortRows() throws Exception {
        File file = new File(tempDir, "table.txt");
        OutputStream out = new FileOutputStream(file);
        try {
            out.write("﻿a|b|c\n1||\n2\n".getBytes(StandardCharsets.UTF_8));
        } finally {
            out.close();
        }
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        Table table = new Table(font, font, file.getPath());
        assertEquals("a", table.getCellAt(0, 0).getText());
        assertEquals("c", table.getCellAt(0, 2).getText());
        assertEquals(3, table.getRow(1).size());
        assertEquals("1", table.getCellAt(1, 0).getText());
        assertEquals("", table.getCellAt(1, 2).getText());
        assertEquals(3, table.getRow(2).size());
        assertEquals("", table.getCellAt(2, 2).getText());
        assertEquals(3, table.getColumn(0).size());
    }

    @Test
    void theFileConstructorReadsQuotedFields() throws Exception {
        File file = new File(tempDir, "quoted.csv");
        OutputStream out = new FileOutputStream(file);
        try {
            // The commas inside the quotes are text, so the delimiter is the
            // comma between the fields and every row has three of them.
            out.write(("\"Name\",\"Note\",\"Amount\"\n"
                    + "\"Smith, John\",\"said \"\"hi\"\"\",\"1,200\"\n"
                    + "Plain,,7\n").getBytes(StandardCharsets.UTF_8));
        } finally {
            out.close();
        }
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        Table table = new Table(font, font, file.getPath());
        assertEquals(3, table.getRow(0).size());
        assertEquals("Name", table.getCellAt(0, 0).getText());
        assertEquals("Smith, John", table.getCellAt(1, 0).getText());
        assertEquals("said \"hi\"", table.getCellAt(1, 1).getText());
        assertEquals("1,200", table.getCellAt(1, 2).getText());
        assertEquals(3, table.getRow(2).size());
        assertEquals("Plain", table.getCellAt(2, 0).getText());
        assertEquals("", table.getCellAt(2, 1).getText());
        assertEquals("7", table.getCellAt(2, 2).getText());
    }

    @Test
    void theFileConstructorReadsLineBreaksInQuotedFieldsAsSpaces() throws Exception {
        File file = new File(tempDir, "breaks.csv");
        OutputStream out = new FileOutputStream(file);
        try {
            out.write(("Name,Address\r\n"
                    + "\"Smith, John\",\"12 Main St\r\nApt 4\"\r\n"
                    + "Plain,\"one\n\ntwo\"\n").getBytes(StandardCharsets.UTF_8));
        } finally {
            out.close();
        }
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        Table table = new Table(font, font, file.getPath());
        assertEquals("12 Main St Apt 4", table.getCellAt(1, 1).getText());
        assertEquals("Plain", table.getCellAt(2, 0).getText());
        assertEquals("one  two", table.getCellAt(2, 1).getText());
        assertEquals(3, table.getColumn(0).size());
    }

    @Test
    void getCellAtGetRowAndGetColumnAgree() throws Exception {
        Table table = new Table().setTableData(rows(TestSupport.helvetica(TestSupport.newPDF()), 4, 3), 1);
        assertSame(table.getCellAt(2, 1), table.getRow(2).get(1));
        assertSame(table.getCellAt(2, 1), table.getColumn(1).get(2));
        assertEquals("r2c1", table.getCellAt(2, 1).getText());
    }

    @Test
    void rightAlignNumbersRightAlignsOnlyNumbers() throws Exception {
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        for (String text : new String[] {"header", "-1.5e3", "12a", "+7", "3."}) {
            List<Cell> row = new ArrayList<Cell>();
            row.add(new Cell(font, text));
            data.add(row);
        }
        Table table = new Table().setTableData(data, 1).rightAlignNumbers();
        assertEquals(Alignment.RIGHT, table.getCellAt(1, 0).getTextAlignment());
        assertEquals(Alignment.LEFT, table.getCellAt(2, 0).getTextAlignment());
        assertEquals(Alignment.RIGHT, table.getCellAt(3, 0).getTextAlignment());
        assertEquals(Alignment.RIGHT, table.getCellAt(4, 0).getTextAlignment());
        assertFalse(table.getCellAt(0, 0).getTextAlignment() == Alignment.RIGHT);
    }

    @Test
    void anEmptyTableHasNoWidth() throws Exception {
        assertEquals(0f, new Table().getWidth(), 0f);
    }

    @Test
    void anEmptyTableDrawsNothing() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        TestSupport.assertXY(20f, 30f, new Table().setLocation(20f, 30f).drawOn(page));
        TestSupport.assertXY(20f, 30f, new Table().setLocation(20f, 30f).drawOn((Page) null));
        List<Page> pages = new ArrayList<Page>();
        TestSupport.assertXY(20f, 30f, new Table().setLocation(20f, 30f).drawOn(pdf, pages, Letter.PORTRAIT));
        assertEquals(0, pages.size());
        Table empty = new Table().setTableData(new ArrayList<List<Cell>>(), 1);
        empty.autoAdjustColumnWidths().rightAlignNumbers();
        TestSupport.assertXY(0f, 0f, empty.drawOn(page));
        assertEquals("", TestSupport.content(page));
    }

    @Test
    void moreHeaderRowsThanRowsDrawsTheRows() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        float[] expected = new Table().setTableData(rows(font, 2, 1), 1).setLocation(20f, 20f).drawOn((Page) null);
        float[] xy = new Table().setTableData(rows(font, 2, 1), 5).setLocation(20f, 20f).drawOn(new Page(pdf,
                Letter.PORTRAIT));
        TestSupport.assertXY(expected[0], expected[1], xy);
    }
    // The number of times the text is in the string.
    private static int count(String str, String text) {
        return str.split(java.util.regex.Pattern.quote(text), -1).length - 1;
    }

    @Test
    void aTableInAPDFUADocumentIsTaggedAsATable() throws Exception {
        TestSupport.allowCoreFonts(true); // What the document tags, in a core font
        java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.setTitle("Title");
        Font font = TestSupport.helvetica(pdf);
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        data.add(new ArrayList<Cell>(java.util.Arrays.asList(new Cell(font, "Name"), new Cell(font, "Notes"))));
        data.add(new ArrayList<Cell>(java.util.Arrays.asList(new Cell(font, "a"),
                new Cell(font, "a note long enough to wrap to four lines"))));
        Cell spanned = new Cell(font, "spanned").setColSpan(2);
        data.add(new ArrayList<Cell>(java.util.Arrays.asList(spanned, new Cell(font, ""))));
        Cell underlined = new Cell(font, "b");
        underlined.setUnderline(true);
        data.add(new ArrayList<Cell>(java.util.Arrays.asList(underlined, new Cell(font, "c"))));
        new Table().setTableData(data, 1).setLocation(20f, 20f).drawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        assertEquals(1, count(raw, "/S /Table\n"), raw);
        // The lines of the wrapped note are one row and one cell.
        assertEquals(4, count(raw, "/S /TR\n"), raw);
        assertEquals(2, count(raw, "/S /TH\n"), raw);
        assertEquals(5, count(raw, "/S /TD\n"), raw);
        assertEquals(2, count(raw, "/A <</O /Table /Scope /Column>>"), raw);
        assertEquals(1, count(raw, "/A <</O /Table /ColSpan 2>>"), raw);
        // The note is one cell of four lines, as a screen reader reads it,
        // not four paragraphs (the review of PDFjet Forms, 5 October 2026)
        assertEquals(1, raw.split("/S /TD\n[^\n]*\n/K \\[\\d+ \\d+ \\d+ \\d+\\]", -1).length - 1, raw);
        // The text of a cell, and not the underline, is the marked content of the
        // cell itself, as in a BigTable: no P in a cell (7 December 2026).
        assertEquals(0, count(raw, "/S /P\n"), raw);
    }

    @Test
    void theLinkedMarkerOfAWrappedCellIsAFigure() throws Exception {
        TestSupport.allowCoreFonts(true); // What the document tags, in a core font
        // The lines of a wrapped cell are one paragraph, and a figure drawn in
        // it, as its linked marker, was made part of the paragraph, losing its
        // element and its description (the review of 9 October 2026).
        for (String text : new String[] {"short", "a note long enough to wrap to four lines"}) {
            java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
            PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
            pdf.objectStreamsOff = true; // Its elements read in its bytes
            Font font = TestSupport.helvetica(pdf);
            Cell marked = new Cell(font, text);
            marked.setMarker(new Point(0f, 0f).setURIAction("https://pdfjet.com").setAltDescription("PDFjet"),
                    Alignment.LEFT);
            List<List<Cell>> data = new ArrayList<List<Cell>>();
            data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "Name"), new Cell(font, "Notes"))));
            data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "a"), marked)));
            data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "b"),
                    new Cell(font, "a note long enough to wrap to four lines"))));
            new Table().setTableData(data, 1).setLocation(20f, 20f).drawOn(new Page(pdf, Letter.PORTRAIT));
            pdf.complete();
            String raw = TestSupport.latin1(bos.toByteArray());
            assertEquals(1, count(raw, "/S /Figure\n"), text);
            assertEquals(1, count(raw, "/S /Link\n"), text);
        }
    }

    @Test
    void theHeaderRowsOnTheNextPagesAreArtifacts() throws Exception {
        TestSupport.allowCoreFonts(true); // What the document tags, in a core font
        java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.setTitle("Title");
        Table table = new Table().setTableData(rows(TestSupport.helvetica(pdf), 60, 2), 1).setLocation(20f, 20f);
        List<Page> pages = new ArrayList<Page>();
        table.drawOn(pdf, pages, Letter.PORTRAIT);
        assertEquals(2, pages.size());
        String content = TestSupport.content(pages.get(1));
        assertTrue(content.startsWith("/Artifact BMC\n"), content);
        int end = content.indexOf("EMC\n");
        assertTrue(content.indexOf(TestSupport.hex("r0c1")) < end, content);
        assertTrue(content.indexOf("BDC") > end, content);
        for (Page page : pages) {
            pdf.addPage(page);
        }
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        assertEquals(1, count(raw, "/S /Table\n"), raw);
        assertEquals(60, count(raw, "/S /TR\n"), raw);
        assertEquals(2, count(raw, "/S /TH\n"), raw);
        assertEquals(118, count(raw, "/S /TD\n"), raw);
    }

    @Test
    void aTableIsNotTaggedInADocumentThatIsNotPDFUA() throws Exception {
        java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Table table = new Table().setTableData(rows(TestSupport.helvetica(pdf), 60, 2), 1).setLocation(20f, 20f);
        List<Page> pages = new ArrayList<Page>();
        table.drawOn(pdf, pages, Letter.PORTRAIT);
        String content = TestSupport.content(pages.get(1));
        assertFalse(content.contains("BMC") || content.contains("BDC") || content.contains("EMC"), content);
    }

    @Test
    void aTableWithAPageLeftOutOfTheDocumentStillHasAStructureTree() throws Exception {
        TestSupport.allowCoreFonts(true); // What the document tags, in a core font
        java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.setTitle("Title");
        Table table = new Table().setTableData(rows(TestSupport.helvetica(pdf), 60, 2), 1).setLocation(20f, 20f);
        List<Page> pages = new ArrayList<Page>();
        table.drawOn(pdf, pages, Letter.PORTRAIT);
        pdf.addPage(pages.get(1));  // The page with the Table element is left out.
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        assertFalse(raw.contains("/P 0 0 R"), raw);
        assertFalse(raw.contains("/K [0 0 R") || raw.contains(" 0 0 R ]"), raw);
    }
    // The y coordinates of the horizontal rules the page draws, top to bottom.
    private static List<Float> rules(Page page) {
        java.util.TreeSet<Float> ys = new java.util.TreeSet<Float>();
        java.util.regex.Matcher m = java.util.regex.Pattern.compile(
                "([-0-9.]+) ([-0-9.]+) m\\n([-0-9.]+) ([-0-9.]+) l").matcher(TestSupport.content(page));
        while (m.find()) {
            if (Math.abs(Float.parseFloat(m.group(2)) - Float.parseFloat(m.group(4))) < 0.01f) {
                ys.add(Float.parseFloat(m.group(2)));
            }
        }
        List<Float> list = new ArrayList<Float>(ys);
        java.util.Collections.reverse(list);
        return list;
    }

    // The lines of the page at its lowest rule, the bottom of the table on it,
    // and at the rule above that, each as "x1 x2".
    private static List<String> linesAt(Page page, float y) {
        List<String> lines = new ArrayList<String>();
        java.util.regex.Matcher m = java.util.regex.Pattern.compile(
                "([-0-9.]+) ([-0-9.]+) m\\n([-0-9.]+) ([-0-9.]+) l").matcher(TestSupport.content(page));
        while (m.find()) {
            if (Float.parseFloat(m.group(2)) == y && Float.parseFloat(m.group(4)) == y) {
                lines.add(m.group(1) + " " + m.group(3));
            }
        }
        return lines;
    }

    // A table that goes on to the next page left the rows of each page but
    // the last open at the bottom, as the line under a row is the top border
    // of the row under it, which is on the next page: each page is closed
    // with that line now, as the end of the table is.
    @Test
    void eachPageOfATableThatGoesOnIsClosedWithALine() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Table table = new Table().setTableData(rows(font, 200, 2), 1);
        table.setLocation(50f, 50f);
        table.setBottomMargin(50f);
        List<Page> pages = new ArrayList<Page>();
        table.drawOn(pdf, pages, Letter.PORTRAIT);
        assertTrue(pages.size() > 2, "pages " + pages.size());
        for (int i = 0; i < pages.size(); i++) {
            Page page = pages.get(i);
            String content = TestSupport.content(page);
            int rowsOnPage = 0;
            for (int r = 0; r < 200; r++) {
                if (content.contains(TestSupport.hex("r" + r + "c0"))) {
                    rowsOnPage++;
                }
            }
            // A rule over each row, and one under the last.
            List<Float> ys = rules(page);
            assertEquals(rowsOnPage + 1, ys.size(), "page " + (i + 1) + ": " + ys);
            // The line under the last row is the line the top of a row draws.
            float bottom = ys.get(ys.size() - 1);
            float above = ys.get(ys.size() - 2);
            assertEquals(linesAt(page, above), linesAt(page, bottom), "page " + (i + 1));
        }
        // The cells keep their borders: the line was drawn for the page alone.
        // The header row has a line under it, and the last row of the table.
        for (int r = 1; r < 199; r++) {
            assertFalse(table.getCellAt(r, 0).getBorder(Border.BOTTOM), "row " + r);
        }
    }

    // A table without lines is not closed with one.
    @Test
    void aTableWithoutLinesIsNotClosedWithALine() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Table table = new Table().setTableData(rows(TestSupport.helvetica(pdf), 200, 2), 1);
        table.setCellBorders(false);
        table.setLocation(50f, 50f);
        table.setBottomMargin(50f);
        List<Page> pages = new ArrayList<Page>();
        table.drawOn(pdf, pages, Letter.PORTRAIT);
        assertTrue(pages.size() > 2, "pages " + pages.size());
        for (Page page : pages) {
            assertEquals(0, rules(page).size());
        }
    }

    // A table that fits on its page has the lines it had: a rule over each
    // row, and the one under the last, the bottoms of its two cells joined
    // into one line across the table.
    @Test
    void aTableOnOnePageHasTheLinesItHad() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        Table table = new Table().setTableData(rows(TestSupport.helvetica(pdf), 10, 2), 1);
        table.setLocation(50f, 50f);
        table.drawOn(page);
        assertEquals(11, rules(page).size());
        List<String> under = linesAt(page, rules(page).get(10));
        assertEquals(1, under.size(), under.toString());
        String[] ends = under.get(0).split(" ");
        assertTrue(Float.parseFloat(ends[0]) <= 50f, under.toString());
        assertEquals(50f + table.getWidth(), Float.parseFloat(ends[1]), 0.01f, under.toString());
    }

    // With setJoinedBorders(false) each cell strokes its own borders, as
    // before the table joined them: two lines under a row of two cells.
    @Test
    void separateBordersAreEachCellsOwn() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        Table table = new Table().setTableData(rows(TestSupport.helvetica(pdf), 10, 2), 1);
        table.setJoinedBorders(false).setLocation(50f, 50f);
        table.drawOn(page);
        assertEquals(11, rules(page).size());
        assertEquals(2, linesAt(page, rules(page).get(10)).size());
    }

    // A table of rows by columns of cells with every border, the cell at 0,0
    // spanning the rows.
    private static List<List<Cell>> spanning(Font font, int rows, int columns, int rowspan) {
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        for (int r = 0; r < rows; r++) {
            List<Cell> row = new ArrayList<Cell>();
            for (int c = 0; c < columns; c++) {
                Cell cell = new Cell(font, (r == 0 && c == 0) ? "spans" : (r < rowspan && c == 0) ? "" : "r" + r
                        + "c" + c);
                cell.setWidth(60f);
                cell.setBorder(Border.TOP, true);
                cell.setBorder(Border.BOTTOM, true);
                cell.setBorder(Border.LEFT, true);
                cell.setBorder(Border.RIGHT, true);
                row.add(cell);
            }
            data.add(row);
        }
        data.get(0).get(0).setRowSpan(rowspan);
        return data;
    }

    @Test
    void aCellThatSpansRowsIsDrawnOnceOverAllOfThem() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        // At a border width of 0, so that a border is the edge of its cell
        // exactly; a wider one runs half its width past each end, to close the
        // corners
        new Table().setTableData(spanning(font, 3, 2, 2)).setCellBorderWidth(0f).setLocation(50f, 50f).drawOn(page);
        String content = TestSupport.content(page);
        // The spanning cell is drawn once, and the cell it covers not at all.
        assertEquals(1, count(content, TestSupport.hex("spans")), content);
        assertEquals(0, count(content, TestSupport.hex("r1c0")), content);
        assertEquals(1, count(content, TestSupport.hex("r1c1")), content);
        // It runs from the top of its row to the bottom of the row under it:
        // of the four rules the table draws, the one between its two rows
        // does not cross it, and the one under them does.
        List<Float> ys = rules(page);
        assertEquals(4, ys.size(), ys.toString());
        List<Float> across = rulesAcrossTheFirstColumn(page);
        assertFalse(across.contains(ys.get(1)), "a rule through the spanning cell: " + across);
        assertTrue(across.contains(ys.get(0)) && across.contains(ys.get(2)) && across.contains(ys.get(3)),
                across.toString());
    }

    @Test
    void aPageBreakKeepsTheRowsOfASpanTogether() throws Exception {
        // The rows a cell spans go to the next page with it, so that a span is
        // never cut in two.
        for (int rowspan : new int[] {1, 2, 3, 4}) {
            PDF pdf = TestSupport.newPDF();
            Font font = TestSupport.helvetica(pdf);
            List<List<Cell>> data = spanning(font, 60, 2, rowspan);
            // The span sits where the first page ends.
            data.get(0).get(0).setRowSpan(1);
            data.get(48).get(0).setRowSpan(rowspan).setText("spans");
            for (int r = 49; r < 48 + rowspan; r++) {
                data.get(r).get(0).setText("");
            }
            Table table = new Table().setTableData(data).setLocation(50f, 50f);
            table.setBottomMargin(20f);
            List<Page> pages = new ArrayList<Page>();
            table.drawOn(pdf, pages, Letter.PORTRAIT);
            List<String> contents = new ArrayList<String>();
            for (Page page : pages) {
                contents.add(TestSupport.content(page));
            }
            int spanPage = -1;
            for (int i = 0; i < contents.size(); i++) {
                if (count(contents.get(i), TestSupport.hex("spans")) > 0) {
                    spanPage = i;
                }
            }
            assertTrue(spanPage >= 0, "the spanning cell was not drawn");
            for (int r = 48; r < 48 + rowspan; r++) {
                assertEquals(1, count(contents.get(spanPage), TestSupport.hex("r" + r + "c1")),
                        "row " + r + " is not on the page of the span it belongs to");
            }
        }
    }

    @Test
    void aCellThatSpansRowsSaysSoInAPDFUADocument() throws Exception {
        TestSupport.allowCoreFonts(true); // What the document tags, in a core font
        java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.setTitle("Title");
        Font font = TestSupport.helvetica(pdf);
        List<List<Cell>> data = spanning(font, 3, 2, 2);
        data.get(0).get(0).setColSpan(2);
        data.get(0).get(1).setText("");
        data.get(1).get(1).setText("");     // The second row is covered whole.
        new Table().setTableData(data, 1).setLocation(50f, 50f).drawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        // The span covers the second row whole, which is then no row of the
        // table, so it spans one row of the table: it has no RowSpan.
        assertEquals(1, count(raw, "/A <</O /Table /Scope /Column /ColSpan 2>>"), raw);
        // A row that a span covers whole holds no cell of its own.
        assertEquals(2, count(raw, "/S /TR\n"), raw);
        assertEquals(1, count(raw, "/S /TH\n"), raw);
        assertEquals(2, count(raw, "/S /TD\n"), raw);
    }

    private static final String LONG_TEXT =
            "one two three four five six seven eight nine ten eleven twelve";

    // A one row table of a cell that wraps and a cell that does not, each with
    // every border.
    private static List<List<Cell>> wrapping(Font font) {
        List<Cell> row = new ArrayList<Cell>();
        for (String text : new String[] {LONG_TEXT, "one"}) {
            Cell cell = new Cell(font, text);
            cell.setWidth(60f);
            cell.setBorders(true);
            row.add(cell);
        }
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        data.add(row);
        return data;
    }

    @Test
    void aCellWhoseTextWrapsDrawsOneBorderUnderIt() throws Exception {
        // The rows a table wraps the text of a cell into are one cell, so the
        // border under it is drawn once, under the last of its lines. Each of
        // those rows kept the borders of the cell, so a cell of seven lines
        // drew seven rules across itself.
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        Table table = new Table().setTableData(wrapping(font)).setLocation(50f, 50f);
        float[] xy = table.drawOn(page);
        assertNotEquals(LONG_TEXT, table.getRow(0).get(0).getText(), "the text did not wrap");
        // The table draws two rules: the one over the row and the one under it.
        List<Float> ys = rules(page);
        assertEquals(2, ys.size(), ys.toString());
        assertEquals(page.height - 50f, ys.get(0), 0.01f, "the rule over the row");
        assertEquals(page.height - xy[1], ys.get(1), 0.01f, "the rule under the row");
    }

    @Test
    void theRowsACellWrapsIntoAreOneCellOfEveryBorderButTheirOwn() throws Exception {
        // The left and the right borders are drawn down every row of the wrap,
        // which is what makes the rows one cell; only the top and the bottom
        // of the cell are drawn once.
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        // The borders the cells' edges exactly, as above
        Table table = new Table().setTableData(wrapping(font)).setCellBorderWidth(0f).setLocation(50f, 50f);
        float[] xy = table.drawOn(page);
        String content = TestSupport.content(page);
        // A vertical rule of each row of the wrap, down each of the three
        // edges the two cells have between and beside them.
        java.util.regex.Matcher m = java.util.regex.Pattern.compile(
                "([-0-9.]+) ([-0-9.]+) m\\n([-0-9.]+) ([-0-9.]+) l").matcher(content);
        Map<String, Float> down = new java.util.TreeMap<String, Float>();
        while (m.find()) {
            if (m.group(1).equals(m.group(3))) {
                float height = Float.parseFloat(m.group(2)) - Float.parseFloat(m.group(4));
                Float sum = down.get(m.group(1));
                down.put(m.group(1), (sum == null ? 0f : sum) + Math.abs(height));
            }
        }
        assertEquals(new ArrayList<String>(Arrays.asList("110", "170", "50")),
                new ArrayList<String>(down.keySet()), down.toString());
        float height = xy[1] - 50f;
        // The edge between the two cells is the right border of the one and
        // the left border of the other, so it is drawn twice.
        assertEquals(height, down.get("50"), 0.01f, "the left edge of the row");
        assertEquals(2 * height, down.get("110"), 0.01f, "the edge between the cells");
        assertEquals(height, down.get("170"), 0.01f, "the right edge of the row");
    }

    // The y of every rule the page draws across the first column, from x = 50
    // to x = 110 or past it, top to bottom and with none of them left out: a
    // line drawn twice is there twice.
    private static List<Float> rulesAcrossTheFirstColumn(Page page) {
        List<Float> ys = new ArrayList<Float>();
        java.util.regex.Matcher m = java.util.regex.Pattern.compile(
                "([-0-9.]+) ([-0-9.]+) m\\n([-0-9.]+) ([-0-9.]+) l").matcher(TestSupport.content(page));
        while (m.find()) {
            if (m.group(2).equals(m.group(4)) &&
                    Float.parseFloat(m.group(1)) <= 50f && Float.parseFloat(m.group(3)) >= 110f) {
                ys.add(Float.parseFloat(m.group(2)));
            }
        }
        Collections.sort(ys, Collections.reverseOrder());
        return ys;
    }

    // The lines the page strokes, each as x1, y1, x2, y2 and the pen it is
    // stroked with, red, green, blue and width.
    private static List<float[]> strokes(Page page) {
        List<float[]> strokes = new ArrayList<float[]>();
        float[] pen = {0f, 0f, 0f, 1f};
        float[] from = null;
        for (String line : TestSupport.content(page).split("\n")) {
            String[] t = line.split(" ");
            if (line.endsWith(" RG") && t.length == 4) {
                pen = new float[] {Float.parseFloat(t[0]), Float.parseFloat(t[1]), Float.parseFloat(t[2]), pen[3]};
            } else if (line.endsWith(" w") && t.length == 2) {
                pen = new float[] {pen[0], pen[1], pen[2], Float.parseFloat(t[0])};
            } else if (line.endsWith(" m") && t.length == 3) {
                from = new float[] {Float.parseFloat(t[0]), Float.parseFloat(t[1])};
            } else if (line.endsWith(" l") && t.length == 3 && from != null) {
                strokes.add(new float[] {from[0], from[1], Float.parseFloat(t[0]), Float.parseFloat(t[1]),
                        pen[0], pen[1], pen[2], pen[3]});
                from = null;
            }
        }
        return strokes;
    }

    // The borders of the cells next to each other are joined: a rule across
    // the table is one line from its left edge to its right, not a line for
    // each cell, and a line down the table one line from its top to its
    // bottom.
    @Test
    void theBordersOfTheCellsAreJoinedIntoLines() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        List<List<Cell>> data = rows(TestSupport.helvetica(pdf), 10, 4);
        Table table = new Table().setTableData(data, 1).setLocation(50f, 50f);
        float[] xy = table.drawOn(page);
        float left = 50f;
        float right = 50f + table.getWidth();
        float top = page.height - 50f;
        float bottom = page.height - xy[1];
        int across = 0;
        int down = 0;
        for (float[] s : strokes(page)) {
            if (s[1] == s[3]) {
                across++;
                assertTrue(s[0] <= left && s[2] >= right - 0.01f, Arrays.toString(s));
            } else {
                down++;
                assertTrue(Math.max(s[1], s[3]) >= top - 0.01f && Math.min(s[1], s[3]) <= bottom + 0.01f,
                        Arrays.toString(s));
            }
        }
        assertTrue(across >= rules(page).size() && across <= 2 * rules(page).size(), "" + across);
        assertTrue(down >= 5 && down <= 2 * 5, "" + down);
    }

    // Each cell keeps its own borders: a cell of another color and width
    // draws its own four lines with its pen, which the lines of the cells
    // beside it do not join, and a side that a cell leaves out is left out.
    @Test
    void eachCellKeepsItsOwnBorders() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        List<List<Cell>> data = rows(TestSupport.helvetica(pdf), 3, 3);
        for (List<Cell> row : data) {
            for (Cell cell : row) {
                cell.setWidth(60f);
            }
        }
        data.get(1).get(1).setBorders(true).setBorderColor(Color.red).setBorderWidth(2f);
        data.get(2).get(0).setBorder(Border.LEFT, false);
        new Table().setTableData(data, 0).setLocation(50f, 50f).drawOn(page);
        List<Float> ys = rules(page);
        // The middle cell: x from 110 to 170, y from the second rule to the third.
        int red = 0;
        for (float[] s : strokes(page)) {
            boolean isRed = s[4] == 1f && s[5] == 0f && s[6] == 0f;
            if (isRed) {
                red++;
                assertEquals(2f, s[7], "the width of the red lines");
                float x0 = Math.min(s[0], s[2]);
                float x1 = Math.max(s[0], s[2]);
                float y0 = Math.min(s[1], s[3]);
                float y1 = Math.max(s[1], s[3]);
                assertTrue(x0 >= 109f && x1 <= 171f && y0 >= ys.get(2) - 1f && y1 <= ys.get(1) + 1f,
                        "a red line outside the red cell: " + Arrays.toString(s));
            } else {
                assertEquals(0.5f, s[7], "the width of the black lines");
            }
            // The middle of the left side of the last row is not drawn.
            float middle = (ys.get(2) + ys.get(3)) / 2;
            if (s[0] == 50f && s[2] == 50f) {
                assertFalse(Math.min(s[1], s[3]) < middle && Math.max(s[1], s[3]) > middle,
                        "the left border the last row leaves out: " + Arrays.toString(s));
            }
        }
        assertEquals(4, red, "the red cell's four borders");
    }

    // Drawing the table leaves the page with the pen of the last cell's
    // borders, as when each cell stroked its own.
    @Test
    void thePageIsLeftWithThePenOfTheLastCell() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        List<List<Cell>> data = rows(TestSupport.helvetica(pdf), 3, 2);
        data.get(2).get(1).setBorderColor(Color.blue).setBorderWidth(1.5f);
        new Table().setTableData(data, 0).setLocation(50f, 50f).drawOn(page);
        assertArrayEquals(new float[] {0f, 0f, 1f}, page.getPenColor());
        assertEquals(1.5f, page.getPenWidth());
    }

    @Test
    void aCellThatWrapsAndSpansRowsDrawsItsBorderUnderTheWholeSpan() throws Exception {
        // A cell that spans rows is drawn over all of them at once, so its
        // bottom border is drawn under the whole span and not at the end of
        // the rows its own text wraps into, which is where a cell that spans
        // no rows draws it.
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        List<List<Cell>> data = spanning(font, 3, 2, 2);
        data.get(0).get(0).setText(LONG_TEXT);
        Page page = new Page(pdf, Letter.PORTRAIT);
        // The borders the cells' edges exactly, as above
        Table table = new Table().setTableData(data).setCellBorderWidth(0f).setLocation(50f, 50f);
        float[] xy = table.drawOn(page);
        assertNotEquals(LONG_TEXT, table.getRow(0).get(0).getText(), "the text did not wrap");
        // The rule over the span, the one under it, the one over the row below
        // it, which is the same line drawn by that row, and the one under the
        // table. The rows the text wrapped into draw none of their own.
        List<Float> ys = rulesAcrossTheFirstColumn(page);
        assertEquals(4, ys.size(), ys.toString());
        assertEquals(page.height - 50f, ys.get(0), 0.01f, "the rule over the span");
        assertEquals(ys.get(1), ys.get(2), 0.01f,
                "the span and the row under it do not meet");
        assertTrue(ys.get(1) < ys.get(0) && ys.get(1) > ys.get(3),
                "the rule under the span is not between the top and the bottom of the table");
        assertEquals(page.height - xy[1], ys.get(3), 0.01f, "the rule under the table");
    }

    @Test
    void aPageBreakKeepsTheWrappedLinesOfARowTogether() throws Exception {
        // The lines a cell's text wraps into are rows of their own, which a
        // page break moves to the next page together, with the other cells of
        // the row. The row is put at each place near the end of the first page.
        boolean moved = false;
        for (int at = 30; at < 50; at++) {
            PDF pdf = TestSupport.newPDF();
            Font font = TestSupport.helvetica(pdf);
            List<List<Cell>> data = new ArrayList<List<Cell>>();
            for (int r = 0; r < 60; r++) {
                List<Cell> row = new ArrayList<Cell>();
                for (String text : (r == at) ? new String[] {LONG_TEXT, "beside"} : new String[] {"r" + r, "x"}) {
                    row.add(new Cell(font, text).setWidth(60f));
                }
                data.add(row);
            }
            Table table = new Table().setTableData(data, 1).setLocation(50f, 50f).setBottomMargin(20f);
            List<Page> pages = new ArrayList<Page>();
            table.drawOn(pdf, pages, Letter.PORTRAIT);
            assertNotEquals(LONG_TEXT, table.getRow(at).get(0).getText(), "the text did not wrap");
            int first = -1;
            int last = -1;
            int beside = -1;
            for (int i = 0; i < pages.size(); i++) {
                String content = TestSupport.content(pages.get(i));
                if (content.contains(TestSupport.hex("one"))) {
                    first = i;
                }
                if (content.contains(TestSupport.hex("twelve"))) {
                    last = i;
                }
                if (content.contains(TestSupport.hex("beside"))) {
                    beside = i;
                }
            }
            assertTrue(first >= 0, "the wrapped text was not drawn");
            assertEquals(first, last, "row " + at + ": the page break cut the wrapped text");
            assertEquals(first, beside, "row " + at + ": the other cell of the row is not with its lines");
            moved |= (first == 1 && TestSupport.content(pages.get(0)).contains(TestSupport.hex("r" + (at - 1))));
        }
        assertTrue(moved, "no row was moved to the next page whole");
    }

    @Test
    void theWrappedLinesOfARowThatFitNoPageAreCutWhereThePageEnds() throws Exception {
        // Moved to the next page, lines taller than a page would go past its
        // end there too, so they are drawn from where the row starts and go
        // on over the next pages.
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < 200; i++) {
            text.append("word").append(i).append(' ');
        }
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        for (String[] texts : new String[][] {{"header", "h"}, {"r1", "x"}, {text.toString().trim(), "beside"}}) {
            List<Cell> row = new ArrayList<Cell>();
            for (String t : texts) {
                row.add(new Cell(font, t).setWidth(60f));
            }
            data.add(row);
        }
        Table table = new Table().setTableData(data, 1).setLocation(50f, 50f).setBottomMargin(20f);
        List<Page> pages = new ArrayList<Page>();
        table.drawOn(pdf, pages, Letter.PORTRAIT);
        assertTrue(pages.size() >= 3, pages.size() + " pages");
        assertEquals(-1, table.getRowsRendered());
        String firstPage = TestSupport.content(pages.get(0));
        assertTrue(firstPage.contains(TestSupport.hex("r1")) && firstPage.contains(TestSupport.hex("word0")),
                "the row does not start on the first page, after the row above it");
        assertTrue(TestSupport.content(pages.get(pages.size() - 1)).contains(TestSupport.hex("word199")));
    }

    @Test
    void aCellTallerThanAPageHoldsItsTextAndAPOfItOnEachPageAfter() throws Exception {
        // A cell's text is the marked content of the cell, its TD, which is an
        // element of the page it starts on: the lines on the next pages are a P
        // of the cell there, one on each page, as an element is of one page, and
        // the TD lists them after its text, or a screen reader would not find them.
        TestSupport.allowCoreFonts(true); // What the document tags, in a core font
        java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        Font font = TestSupport.helvetica(pdf);
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < 200; i++) {
            text.append("word").append(i).append(' ');
        }
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        for (String[] texts : new String[][] {{"header", "h"}, {"r1", "x"}, {text.toString().trim(), "beside"}}) {
            List<Cell> row = new ArrayList<Cell>();
            for (String t : texts) {
                row.add(new Cell(font, t).setWidth(60f));
            }
            data.add(row);
        }
        Table table = new Table().setTableData(data, 1).setLocation(50f, 50f).setBottomMargin(20f);
        List<Page> pages = new ArrayList<Page>();
        table.drawOn(pdf, pages, Letter.PORTRAIT);
        pdf.addPages(pages);
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        java.util.regex.Matcher p = java.util.regex.Pattern.compile(
                "(\\d+) 0 obj\n<</S /P\n/P (\\d+) 0 R /Pg (\\d+) 0 R").matcher(raw);
        String parent = null;
        StringBuilder kids = new StringBuilder();
        java.util.Set<String> onPages = new java.util.HashSet<String>();
        while (p.find()) {
            if (parent == null) {
                parent = p.group(2);
            }
            assertEquals(parent, p.group(2), "the P elements of the cell have two parents");
            kids.append(' ').append(p.group(1)).append(" 0 R");
            onPages.add(p.group(3));
        }
        assertEquals(pages.size() - 1, onPages.size(), "P elements on " + onPages.size() + " pages");
        assertTrue(java.util.regex.Pattern.compile("\n" + parent + " 0 obj\n<</S /TD\n[^\n]*\n/K \\[\\d+[ \\d]*"
                + java.util.regex.Pattern.quote(kids.toString()) + "\\]").matcher(raw).find(),
                "the TD does not hold the text of its page and then the P elements of the pages after it");
    }

    // A table of 60 rows of two cells, "r0" to "r59" and "x", whose row at
    // index has the texts given instead.
    private static List<List<Cell>> rowsWith(Font font, int index, String... texts) {
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        for (int r = 0; r < 60; r++) {
            List<Cell> row = new ArrayList<Cell>();
            for (String text : (r == index) ? texts : new String[] {"r" + r, "x"}) {
                row.add(new Cell(font, text).setWidth(60f));
            }
            data.add(row);
        }
        return data;
    }

    // The index of the last page that draws the text, or -1.
    private static int pageOf(List<Page> pages, String text) {
        int page = -1;
        for (int i = 0; i < pages.size(); i++) {
            if (TestSupport.content(pages.get(i)).contains(TestSupport.hex(text))) {
                page = i;
            }
        }
        return page;
    }

    @Test
    void aRowKeptWithTheNextOneGoesToThePageOfTheNextOne() throws Exception {
        // A heading row, whose text wraps, is kept with the row under it: a
        // page break does not fall between them, and moves both to the next
        // page. The rows are put at each place near the end of the first page.
        boolean moved = false;
        for (int at = 30; at < 50; at++) {
            PDF pdf = TestSupport.newPDF();
            List<List<Cell>> data = rowsWith(TestSupport.helvetica(pdf), at, LONG_TEXT, "heading");
            data.get(at + 1).get(0).setText("follows");
            Table table = new Table().setTableData(data, 1).setLocation(50f, 50f).setBottomMargin(20f);
            table.keepRowWithNext(at);
            List<Page> pages = new ArrayList<Page>();
            table.drawOn(pdf, pages, Letter.PORTRAIT);
            int heading = pageOf(pages, "one");
            assertTrue(heading >= 0, "the heading was not drawn");
            assertEquals(heading, pageOf(pages, "twelve"), "row " + at + ": the page break cut the heading");
            assertEquals(heading, pageOf(pages, "follows"), "row " + at + ": the heading is not with the next row");
            moved |= (heading == 1 && pageOf(pages, "r" + (at - 1)) == 0);
        }
        assertTrue(moved, "no heading was moved to the next page with the next row");
    }

    @Test
    void rowsKeptWithTheNextOneOneAfterAnotherAreKeptTogether() throws Exception {
        for (int at = 30; at < 50; at++) {
            PDF pdf = TestSupport.newPDF();
            Table table = new Table().setTableData(rowsWith(TestSupport.helvetica(pdf), -1), 1)
                    .setLocation(50f, 50f).setBottomMargin(20f);
            table.keepRowWithNext(at).keepRowWithNext(at + 1).keepRowWithNext(at + 2);
            List<Page> pages = new ArrayList<Page>();
            table.drawOn(pdf, pages, Letter.PORTRAIT);
            int page = pageOf(pages, "r" + at);
            for (int r = at + 1; r <= at + 3; r++) {
                assertEquals(page, pageOf(pages, "r" + r), "row " + r + " is not with row " + at);
            }
        }
    }

    @Test
    void rowsKeptTogetherThatFitNoPageAreDrawnEachOnItsOwn() throws Exception {
        // Moved to the next page, rows taller than a page would go past its
        // end there too, so they are drawn from where they start as if they
        // were not kept together: the pages hold the rows they hold without
        // the marks.
        List<List<Page>> drawn = new ArrayList<List<Page>>();
        for (boolean kept : new boolean[] {false, true}) {
            PDF pdf = TestSupport.newPDF();
            Table table = new Table().setTableData(rowsWith(TestSupport.helvetica(pdf), -1), 1)
                    .setLocation(50f, 50f).setBottomMargin(20f);
            for (int r = 1; kept && r < 59; r++) {
                table.keepRowWithNext(r);
            }
            List<Page> pages = new ArrayList<Page>();
            table.drawOn(pdf, pages, Letter.PORTRAIT);
            assertEquals(-1, table.getRowsRendered());
            drawn.add(pages);
        }
        assertEquals(2, drawn.get(1).size());
        for (int r = 1; r < 60; r++) {
            assertEquals(pageOf(drawn.get(0), "r" + r), pageOf(drawn.get(1), "r" + r), "row " + r);
        }
    }

    // The y of the baseline of the text on the page, or NaN.
    private static float yOf(Page page, String text) {
        java.util.regex.Matcher m = java.util.regex.Pattern.compile(
                "[-0-9.]+ ([-0-9.]+) Td\\n(?:/F\\d+ [0-9.]+ Tf\\n)?\\[<" + TestSupport.hex(text) + ">\\] TJ")
                .matcher(TestSupport.content(page));
        return m.find() ? Float.parseFloat(m.group(1)) : Float.NaN;
    }

    // A table of 60 rows, a header row, the rows "r1" to "r58", and a footer
    // row with the texts given, drawn on as many pages as it needs.
    private static List<Page> withFooter(PDF pdf, String... footer) throws Exception {
        List<List<Cell>> data = rowsWith(TestSupport.helvetica(pdf), 59, footer);
        Table table = new Table().setTableData(data, 1).setNumberOfFooterRows(1)
                .setLocation(50f, 50f).setBottomMargin(20f);
        List<Page> pages = new ArrayList<Page>();
        table.drawOn(pdf, pages, Letter.PORTRAIT);
        assertEquals(-1, table.getRowsRendered());
        return pages;
    }

    @Test
    void theFooterRowsAreDrawnUnderTheLastRowOfEveryPage() throws Exception {
        List<Page> pages = withFooter(TestSupport.newPDF(), "total", "sum");
        assertEquals(2, pages.size());
        for (int r = 1; r < 59; r++) {
            int n = 0;
            for (Page page : pages) {
                n += count(TestSupport.content(page), "<" + TestSupport.hex("r" + r) + ">");
            }
            assertEquals(1, n, "row " + r + " is drawn " + n + " times");
        }
        float rowHeight = yOf(pages.get(0), "r1") - yOf(pages.get(0), "r2");
        for (int i = 0; i < pages.size(); i++) {
            Page page = pages.get(i);
            int last = 0;
            for (int r = 1; r < 59; r++) {
                if (!Float.isNaN(yOf(page, "r" + r))) {
                    last = r;
                }
            }
            assertEquals(rowHeight, yOf(page, "r" + last) - yOf(page, "total"), 0.02f,
                    "page " + i + ": the footer is not under row " + last);
            // The bottom of the footer, 4.7 under the baseline, is over the
            // bottom margin.
            assertTrue(yOf(page, "total") - 4.7f >= 20f - 0.01f, "page " + i + ": the footer is in the margin");
        }
    }

    @Test
    void aFooterRowThatWrapsIsDrawnWholeOnEveryPage() throws Exception {
        List<Page> pages = withFooter(TestSupport.newPDF(), LONG_TEXT, "sum");
        assertEquals(2, pages.size());
        for (Page page : pages) {
            String content = TestSupport.content(page);
            assertTrue(content.contains(TestSupport.hex("one")) && content.contains(TestSupport.hex("twelve")),
                    content);
            assertEquals(1, count(content, TestSupport.hex("sum")), content);
        }
    }

    @Test
    void theFooterRowsBeforeTheEndOfTheTableAreArtifacts() throws Exception {
        TestSupport.allowCoreFonts(true); // What the document tags, in a core font
        java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.setTitle("Title");
        List<Page> pages = withFooter(pdf, "total", "sum");
        assertEquals(2, pages.size());
        for (int i = 0; i < pages.size(); i++) {
            String content = TestSupport.content(pages.get(i));
            int at = content.indexOf(TestSupport.hex("total"));
            boolean artifact = content.lastIndexOf("/Artifact BMC", at) > content.lastIndexOf("EMC", at);
            assertEquals(i < pages.size() - 1, artifact, "page " + i);
        }
        for (Page page : pages) {
            pdf.addPage(page);
        }
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        assertEquals(1, count(raw, "/S /Table\n"), raw);
        assertEquals(60, count(raw, "/S /TR\n"), raw);
        assertEquals(2, count(raw, "/S /TH\n"), raw);
        assertEquals(118, count(raw, "/S /TD\n"), raw);
    }

    @Test
    void measuringATableWithFooterRowsReturnsTheCornerDrawingDoes() throws Exception {
        PDF pdf = TestSupport.newPDF();
        List<List<Cell>> data = rows(TestSupport.helvetica(pdf), 5, 3);
        data.get(4).get(0).setText("total");
        Table table = new Table().setTableData(data, 1).setNumberOfFooterRows(1).setLocation(20f, 20f);
        float[] measured = table.drawOn((Page) null);
        Page page = new Page(pdf, Letter.PORTRAIT);
        TestSupport.assertXY(measured[0], measured[1], table.drawOn(page));
        TestSupport.assertXY(245f, 109.36f, measured);
        assertEquals(1, count(TestSupport.content(page), TestSupport.hex("total")));
    }

    @Test
    void theFooterSumsAreTheTotalsOfThePageAndOfThePagesUpToIt() throws Exception {
        // Rows r1 to r57 hold r + 0.25 in their second cell, but for row 10,
        // which holds no number, and the two footer rows the page total and
        // the total carried forward.
        PDF pdf = TestSupport.newPDF();
        List<List<Cell>> data = rowsWith(TestSupport.helvetica(pdf), -1);
        for (int r = 1; r < 59; r++) {
            data.get(r).get(1).setText(r == 10 ? "n/a" : r + ".25");
        }
        data.get(58).get(0).setText("page");
        data.get(59).get(0).setText("carried");
        Table table = new Table().setTableData(data, 1).setNumberOfFooterRows(2)
                .setPageSum(58, 1, 2).setRunningSum(59, 1, 2)
                .setLocation(50f, 50f).setBottomMargin(20f);
        // Until it is drawn, a cell has the sum of all the rows.
        assertEquals("1,657.00", table.getCellAt(58, 1).getText());
        List<Page> pages = new ArrayList<Page>();
        table.drawOn(pdf, pages, Letter.PORTRAIT);
        assertEquals(2, pages.size());
        long carried = 0;
        for (Page page : pages) {
            long total = 0;
            for (int r = 1; r < 58; r++) {
                if (r != 10 && !Float.isNaN(yOf(page, "r" + r))) {
                    total += 100 * r + 25;
                }
            }
            carried += total;
            String content = TestSupport.content(page);
            assertTrue(content.contains("<" + TestSupport.hex(Table.formatSum(total, 2)) + ">"),
                    "no page total " + Table.formatSum(total, 2));
            assertTrue(content.contains("<" + TestSupport.hex(Table.formatSum(carried, 2)) + ">"),
                    "no total carried " + Table.formatSum(carried, 2));
        }
        // Rows 1 to 57 but row 10: 1,643 and 56 quarters.
        assertEquals(164300 + 1400, carried);
    }

    // A sum reads each cell once, its whole text: the lines of a number wrapped
    // in a narrow column were read as numbers, and 1,234,567.89 and
    // 1,000,000.00 came to 686.89; the lines "12" and "30" of "boxes 12" and
    // "pallets 30" came to 42 (the review of 30 October 2026, E2).
    @Test
    void aSumReadsTheWholeTextOfACell() throws Exception {
        String[][] cases = {
            {"1,234,567.89", "1,000,000.00", "2,234,567.89", "686.89"},
            {"boxes 12", "pallets 30", "0.00", "42.00"},
        };
        for (String[] c : cases) {
            PDF pdf = TestSupport.newPDF();
            Font font = TestSupport.helvetica(pdf);
            List<List<Cell>> data = new ArrayList<List<Cell>>();
            for (String text : new String[] {"Sum", c[0], c[1], ""}) {
                List<Cell> row = new ArrayList<Cell>();
                row.add(new Cell(font, text));
                data.add(row);
            }
            Table table = new Table().setTableData(data, 1).setNumberOfFooterRows(1).setRunningSum(3, 0, 2);
            table.setColumnWidth(0, 30f);
            table.setLocation(50f, 50f);
            Page page = new Page(pdf, Letter.PORTRAIT);
            table.drawOn(page);
            String content = TestSupport.content(page);
            assertTrue(content.contains("<" + TestSupport.hex(c[2]) + ">"), content);
            assertFalse(content.contains("<" + TestSupport.hex(c[3]) + ">"), content);
        }
    }

    @Test
    void aSumReadsTheNumbersAsRightAlignNumbersDoes() {
        assertEquals(Long.valueOf(123450), Table.numberOf("1,234.50", 2));
        assertEquals(Long.valueOf(-123450), Table.numberOf("(1,234.50)", 2));
        assertEquals(Long.valueOf(-5), Table.numberOf(" -5 ", 0));
        assertEquals(Long.valueOf(1500), Table.numberOf("1.5E+3", 0));
        assertEquals(Long.valueOf(15), Table.numberOf("1.5e1", 0));
        assertEquals(Long.valueOf(1234), Table.numberOf("1'234", 0));
        assertEquals(Long.valueOf(50), Table.numberOf(".5", 2));
        // Halves away from zero.
        assertEquals(Long.valueOf(13), Table.numberOf("0.125", 2));
        assertEquals(Long.valueOf(-13), Table.numberOf("-0.125", 2));
        assertEquals(Long.valueOf(0), Table.numberOf("0.004", 2));
        assertEquals(Long.valueOf(1), Table.numberOf("0.5", 0));
        assertEquals(null, Table.numberOf("1.234.567", 0));
        assertEquals(null, Table.numberOf("n/a", 0));
        assertEquals(null, Table.numberOf("", 0));
        assertEquals(null, Table.numberOf("1234567890123456789", 0));
        assertEquals(null, Table.numberOf("1E99999", 0));
        // A space inside is not in a number (review of 11 October 2026, #15).
        assertEquals(null, Table.numberOf(". 5", 0));
        assertEquals(null, Table.numberOf("5 .", 0));
        assertEquals(null, Table.numberOf("(. 5)", 2));
        assertEquals("1,234.50", Table.formatSum(123450, 2));
        assertEquals("-1,234,567", Table.formatSum(-1234567, 0));
        assertEquals("0.05", Table.formatSum(5, 2));
        assertEquals("-0.05", Table.formatSum(-5, 2));
        assertEquals("0.00", Table.formatSum(0, 2));
        assertEquals("999", Table.formatSum(999, 0));
        assertEquals("1,000", Table.formatSum(1000, 0));
    }

    @Test
    void theTotalBroughtForwardIsTheTotalCarriedFromThePageBefore() throws Exception {
        // A header row, a header row that brings the total forward, the rows
        // r2 to r58 with r + 0.25 in their second cell, and a footer row that
        // carries the total forward.
        PDF pdf = TestSupport.newPDF();
        List<List<Cell>> data = rowsWith(TestSupport.helvetica(pdf), -1);
        for (int r = 2; r < 59; r++) {
            data.get(r).get(1).setText(r + ".25");
        }
        data.get(1).get(0).setText("brought");
        data.get(59).get(0).setText("carried");
        Table table = new Table().setTableData(data, 2).setNumberOfFooterRows(1)
                .setBroughtForwardSum(1, 1, 2).setRunningSum(59, 1, 2)
                .setLocation(50f, 50f).setBottomMargin(20f);
        List<Page> pages = new ArrayList<Page>();
        table.drawOn(pdf, pages, Letter.PORTRAIT);
        assertEquals(2, pages.size());
        assertTrue(Float.isNaN(yOf(pages.get(0), "brought")), "the first page brings a total forward");
        long carried = 0;
        for (int r = 2; r < 59; r++) {
            if (!Float.isNaN(yOf(pages.get(0), "r" + r))) {
                carried += 100 * r + 25;
            }
        }
        String next = TestSupport.content(pages.get(1));
        String text = "<" + TestSupport.hex(Table.formatSum(carried, 2)) + ">";
        assertTrue(TestSupport.content(pages.get(0)).contains(text), "the first page does not carry " + text);
        assertTrue(next.contains(text), "the second page does not bring " + text + " forward");
        // Under the header row, and over the rows of the page.
        float rowHeight = yOf(pages.get(0), "r2") - yOf(pages.get(0), "r3");
        assertEquals(rowHeight, yOf(pages.get(1), "r0") - yOf(pages.get(1), "brought"), 0.02f);
        int firstRow = 2;
        while (Float.isNaN(yOf(pages.get(1), "r" + firstRow))) {
            firstRow++;
        }
        assertEquals(rowHeight, yOf(pages.get(1), "brought") - yOf(pages.get(1), "r" + firstRow), 0.02f);
        // The rows are each drawn once, and the total is that of all of them.
        for (int r = 2; r < 59; r++) {
            int n = 0;
            for (Page page : pages) {
                n += count(TestSupport.content(page), "<" + TestSupport.hex("r" + r) + ">");
            }
            assertEquals(1, n, "row " + r);
        }
        // Rows 2 to 58: 1,710 and 57 quarters.
        assertTrue(next.contains("<" + TestSupport.hex(Table.formatSum(171000 + 1425, 2)) + ">"), "no total");
    }

    // The operator that sets the fill color, as a page writes it.
    private static String fillOperator(PDF pdf, int color) throws Exception {
        Page page = new Page(pdf, Letter.PORTRAIT);
        page.setBrushColor(color);
        return TestSupport.content(page).trim();
    }

    @Test
    void everyOtherRowOfTheBodyIsStriped() throws Exception {
        // A header row, the rows r1 to r6 of the body, of which r4 wraps, and
        // a cell of r2 with a background of its own.
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        List<List<Cell>> data = rowsWith(font, 4, LONG_TEXT, "x");
        data = new ArrayList<List<Cell>>(data.subList(0, 7));
        data.get(2).get(1).setBackgroundColor(0xFF0000);
        Table table = new Table().setTableData(data, 1).setAlternateRowColor(0x336699).setLocation(50f, 50f);
        Page page = new Page(pdf, Letter.PORTRAIT);
        table.drawOn(page);
        // r2, the lines of r4 and r6, two cells each, but the cell of r2 that
        // has a background of its own.
        int r4Lines = 0;
        for (int r = 0; ; r++) {
            try {
                List<Cell> row = table.getRow(r);
                if (r > 4 && (row.get(0).properties & Cell.CONTINUED) != 0) {
                    r4Lines++;
                }
            } catch (IndexOutOfBoundsException e) {
                break;
            }
        }
        assertTrue(r4Lines > 0, "the text did not wrap");
        String content = TestSupport.content(page);
        assertEquals(2 * (1 + 1 + r4Lines + 1) - 1, count(content, fillOperator(pdf, 0x336699)), content);
        assertEquals(1, count(content, fillOperator(pdf, 0xFF0000)));
        // The cells are as they were.
        assertEquals(null, table.getCellAt(2, 0).getBackgroundColor());
    }

    @Test
    void theHeaderAndTheFooterRowsHaveTheirStyle() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Font bold = new Font(pdf, CoreFont.HELVETICA_BOLD).setSize(9f);
        List<List<Cell>> data = rowsWith(font, -1);
        Table table = new Table().setTableData(data, 1).setNumberOfFooterRows(1)
                .setHeaderRowStyle(bold, Color.white, Color.darkblue)
                .setFooterRowStyle(null, Color.transparent, Color.lightgray);
        Cell header = table.getCellAt(0, 1);
        assertSame(bold, header.getFont());
        assertEquals(9f, header.fontSize, 0f);
        TestSupport.assertRGB(1f, 1f, 1f, header.getTextColor());
        assertEquals(Color.darkblue, Util.toPackedRGB(header.getBackgroundColor()));
        // The footer keeps its font and its text color, and the body is as it was.
        Cell footer = table.getCellAt(59, 0);
        assertSame(font, footer.getFont());
        TestSupport.assertRGB(0f, 0f, 0f, footer.getTextColor());
        assertEquals(Color.lightgray, Util.toPackedRGB(footer.getBackgroundColor()));
        assertEquals(null, table.getCellAt(1, 0).getBackgroundColor());
        assertSame(font, table.getCellAt(1, 0).getFont());
    }

    @Test
    void theColumnsShareTheWidthOfTheTable() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        // Two of four columns have percentages, and the other two share what
        // is left of 100; in either order of the calls.
        Table table = new Table().setTableData(rows(font, 3, 4), 1)
                .setColumnWidthsInPercent(10f, 40f).setWidth(500f);
        assertWidths(table, 50f, 200f, 125f, 125f);
        table = new Table().setTableData(rows(font, 3, 4), 1)
                .setWidth(500f).setColumnWidthsInPercent(10f, 40f);
        assertWidths(table, 50f, 200f, 125f, 125f);
        // Percentages that do not add up to 100 are shares.
        table = new Table().setTableData(rows(font, 3, 2), 1).setColumnWidthsInPercent(30f, 90f).setWidth(400f);
        assertWidths(table, 100f, 300f);
        // fitToWidth, and setWidth with no percentages, share it by the widths.
        table = new Table().setTableData(rows(font, 3, 2), 1).setColumnWidth(0, 60f).setColumnWidth(1, 120f);
        assertWidths(table.fitToWidth(360f), 120f, 240f);
        assertWidths(table.setWidth(90f), 30f, 60f);
        assertEquals(90f, table.getWidth(), 0.001f);
    }

    private static void assertWidths(Table table, float... widths) {
        for (int i = 0; i < widths.length; i++) {
            assertEquals(widths[i], table.getColumnWidth(i), 0.001f, "column " + i);
            for (int r = 0; r < 3; r++) {
                assertEquals(widths[i], table.getCellAt(r, i).getWidth(), 0.001f, "row " + r + ", column " + i);
            }
        }
    }

    @Test
    void aColumnAsWideAsItsTextDoesNotWrapIt() throws Exception {
        // In IBM Plex Sans Bold at 11 points, the width that
        // autoAdjustColumnWidths gives the column of "a", less the padding,
        // comes out a little less than the width of "a" in floating point.
        PDF pdf = TestSupport.newPDF();
        Font font = new Font(pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Bold.otf")).setSize(11f);
        List<List<Cell>> rows = new ArrayList<List<Cell>>();
        rows.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "a"), new Cell(font, "b"))));
        rows.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "1"), new Cell(font, "2"))));
        Table table = new Table().setTableData(rows, 1);
        table.autoAdjustColumnWidths();
        assertEquals(1, table.getNumVerCells(table.getRow(0), 0));
        List<Page> pages = new ArrayList<Page>();
        table.drawOn(pdf, pages, Letter.PORTRAIT);
        assertEquals(1, pages.size());
    }

    @Test
    void aWordWiderThanItsColumnHasNoEmptyLine() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Cell cell = new Cell(font, "ab");
        cell.setWidth(cell.getLeftPadding() + cell.getRightPadding() + 1f);
        List<List<Cell>> rows = new ArrayList<List<Cell>>();
        rows.add(new ArrayList<Cell>(Arrays.asList(cell)));
        Table table = new Table().setTableData(rows, 0);
        // A line for each letter, and none before them.
        assertEquals(2, table.getNumVerCells(table.getRow(0), 0));
        List<Page> pages = new ArrayList<Page>();
        table.drawOn(pdf, pages, Letter.PORTRAIT);
        assertEquals(1, pages.size());
    }

    @Test
    void aWordBrokenToFitAColumnKeepsItsCharactersWhole() throws Exception {
        // A character outside the basic plane is two chars of the text, and
        // the two are not drawn on two lines.
        PDF pdf = TestSupport.newPDF();
        Font font = new Font(pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf")).setSize(11f);
        Cell cell = new Cell(font, "a\uD83D\uDE00b");
        // A column narrower than any of the characters.
        cell.setWidth(6f);
        List<List<Cell>> rows = new ArrayList<List<Cell>>();
        rows.add(new ArrayList<Cell>(Arrays.asList(cell)));
        Table table = new Table().setTableData(rows, 0);
        table.wrapAroundCellText();
        List<String> lines = new ArrayList<String>();
        for (int i = 0; i < 3; i++) {
            lines.add(table.getRow(i).get(0).getText());
        }
        assertEquals(Arrays.asList("a", "\uD83D\uDE00", "b"), lines);
    }

    @Test
    void aWordWiderThanItsColumnStartsALineOfItsOwn() throws Exception {
        // It is broken between its characters on lines of its own, not after
        // the words before it, nor after the end of another such word, which
        // made "listic e" a line (5 October 2026).
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Cell cell = new Cell(font, "Hi Supercalifragilistic expialidocious ok");
        cell.setWidth(cell.getLeftPadding() + cell.getRightPadding() + 50f);
        List<List<Cell>> rows = new ArrayList<List<Cell>>();
        rows.add(new ArrayList<Cell>(Arrays.asList(cell)));
        Table table = new Table().setTableData(rows, 0);
        table.wrapAroundCellText();
        List<String> lines = new ArrayList<String>();
        for (int i = 0; i < 5; i++) {
            lines.add(table.getRow(i).get(0).getText());
        }
        assertEquals(Arrays.asList("Hi", "Supercal", "ifragilistic", "expialido", "cious ok"), lines);
    }

    @Test
    void aLineBrokenBeforeAWordWiderThanItsColumnEndsWithoutTheSpace() throws Exception {
        // The second word does not fit the column, and its first character does
        // not fit after the first word, so the first line is the first word.
        PDF pdf = TestSupport.newPDF();
        Font font = new Font(pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf")).setSize(10f);
        Cell cell = new Cell(font, "abcd Wxyzwxyzw");
        cell.setWidth(30f);
        List<List<Cell>> rows = new ArrayList<List<Cell>>();
        rows.add(new ArrayList<Cell>(Arrays.asList(cell)));
        Table table = new Table().setTableData(rows, 0);
        table.wrapAroundCellText();
        assertEquals("abcd", table.getRow(0).get(0).getText());
    }

    @Test
    void theLinesOfTheCellsAreBlackWhateverPenColorThePageHas() throws Exception {
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        page.setPenColor(Color.blue);
        Table table = new Table().setTableData(rows(TestSupport.helvetica(page.pdf), 2, 2), 0);
        table.setLocation(50f, 50f);
        table.drawOn(page);
        String content = TestSupport.content(page);
        int lines = content.indexOf(" l\n");
        assertTrue(lines >= 0, content);
        String before = content.substring(0, lines);
        assertEquals(before.lastIndexOf("0 0 0 RG\n") + "0 0 0".length(), before.lastIndexOf(" RG\n"), content);
    }

    @Test
    void columnPercentagesThatAreAll0ShareTheWidthEqually() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Table table = new Table().setTableData(rows(TestSupport.helvetica(pdf), 1, 2), 0);
        table.setColumnWidthsInPercent(0f, 0f);
        table.setWidth(300f);
        assertEquals(150f, table.getColumnWidth(0), TestSupport.DELTA);
        assertEquals(150f, table.getColumnWidth(1), TestSupport.DELTA);
    }

    @Test
    void aTableWithoutLinesHasNoneUnderItsHeader() throws Exception {
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        Table table = new Table().setTableData(rows(TestSupport.helvetica(page.pdf), 3, 2), 1);
        table.setCellBorders(false);
        table.setLocation(50f, 50f);
        table.drawOn(page);
        String content = TestSupport.content(page);
        assertFalse(content.contains(" l\n"), content);
    }

    @Test
    void drawnFromAPageStartsOnItUnderItsContent() throws Exception {
        // The table starts on the page given, under the top margin of the
        // first page, and goes on to new pages, which are added to the list.
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Page first = new Page(pdf, Letter.PORTRAIT, Page.DETACHED);
        new TextLine(font, "Heading").setLocation(20f, 40f).drawOn(first);
        Table table = new Table().setTableData(rows(font, 60, 1), 1).setLocation(20f, 20f);
        table.setFirstPageTopMargin(500f);
        List<Page> pages = new ArrayList<Page>();
        pages.add(first);
        table.drawOn(pdf, first, pages, Letter.PORTRAIT);
        assertEquals(3, pages.size());
        assertSame(first, pages.get(0));
        String content = TestSupport.content(first);
        int heading = content.indexOf(TestSupport.hex("Heading"));
        assertTrue(heading != -1 && heading < content.indexOf(TestSupport.hex("row0")),
                "the table is not drawn on the first page after its heading");
        assertTrue(TestSupport.content(pages.get(2)).contains(TestSupport.hex("row59")),
                "the last row is not on the last page");
    }

    static List<List<Cell>> paddingRows(Font font) {
        List<List<Cell>> rows = new ArrayList<List<Cell>>();
        rows.add(new ArrayList<Cell>(java.util.Arrays.asList(new Cell(font, "Name"), new Cell(font, "Notes"))));
        rows.add(new ArrayList<Cell>(java.util.Arrays.asList(new Cell(font, "a"),
                new Cell(font, "a note long enough to wrap to more than one line of its column"))));
        return rows;
    }

    @Test
    void setCellPaddingIsThePaddingOfEveryCell() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        // The table's padding, and the same set cell by cell, are the same table
        List<List<Cell>> cells = paddingRows(font);
        for (List<Cell> row : cells) {
            for (Cell cell : row) {
                cell.setLeftPadding(4f).setRightPadding(4f).setTopPadding(3f).setBottomPadding(3f);
            }
        }
        Table byTable = new Table().setTableData(paddingRows(font), 1).setCellPadding(4f, 3f);
        Table byCell = new Table().setTableData(cells, 1);
        Table plain = new Table().setTableData(paddingRows(font), 1);
        for (Table table : new Table[] {byTable, byCell, plain}) {
            table.setColumnWidth(0, 60f).setColumnWidth(1, 90f);
            table.setLocation(20f, 20f);
        }
        float[] a = byTable.drawOn(new Page(pdf, Letter.PORTRAIT));
        float[] b = byCell.drawOn(new Page(pdf, Letter.PORTRAIT));
        float[] c = plain.drawOn(new Page(pdf, Letter.PORTRAIT));
        assertArrayEquals(b, a, 0f);
        assertTrue(a[1] > c[1], a[1] + " not over " + c[1]);
        // Where the four ports end it, the same in each
        assertArrayEquals(new float[] {170f, 123.23201f}, a, 0f);
    }

    @Test
    void theLinesOfAWrappedCellAreEvenlyApartWithItsPadding() throws Exception {
        // With 8 points over and under the text, the 8 under it were between
        // the first two lines of a wrapped cell, and its last line had new
        // Cell's 2 (the review of 9 October 2026). The lines are 2 apart, as
        // the rows of a wrap are, and the 8 are over the first and under the last.
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "a"),
                new Cell(font, "a note long enough to wrap to four lines or more of text"))));
        Table table = new Table().setTableData(data, 0);
        table.setColumnWidth(0, 50f);
        table.setColumnWidth(1, 60f);
        table.setCellPadding(4f, 8f);
        table.setLocation(20f, 20f);
        table.drawOn(new Page(pdf, Letter.PORTRAIT));
        java.lang.reflect.Field field = Table.class.getDeclaredField("heights");
        field.setAccessible(true);
        float[] heights = (float[]) field.get(table);
        assertTrue(heights.length >= 4, heights.length + " rows");
        float line = heights[1] - 2f;   // A middle line: none over it, 2 under it
        assertEquals(line + 8f + 2f, heights[0], 0.001f, "the first line");
        for (int r = 1; r < heights.length - 1; r++) {
            assertEquals(line + 2f, heights[r], 0.001f, "a middle line");
        }
        assertEquals(line + 8f, heights[heights.length - 1], 0.001f, "the last line");
    }

    // Drawing a table leaves the caller's cells as they were: a long text was
    // cut to its first line in the cell, and a table made again of the cells
    // lost the rest (review of 11 October 2026, #12).
    @Test
    void drawingLeavesTheCellsAsTheyWere() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < 4; i++) {
            sb.append("a long text that wraps over several lines ");
        }
        String text = sb.toString();
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "Header"))));
        data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, text))));
        Table table = new Table().setTableData(data, 1);
        table.setColumnWidth(0, 80f);
        table.setLocation(20f, 20f);
        table.drawOn(new Page(pdf, Letter.PORTRAIT));
        assertEquals(text, data.get(1).get(0).getText(), "the cell's text after drawing");
    }

    // Drawing a table leaves the text block and the marker of a cell where the
    // caller put them: it moved them to where the cell drew them (review of
    // 12 October 2026, R22).
    @Test
    void drawingLeavesTheTextBlockAndTheMarkerWhereTheyWere() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        TextBlock textBlock = new TextBlock(font, "a text block in a cell");
        textBlock.setLocation(50f, 60f);
        Point point = new Point(5f, 5f);
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "Header"))));
        data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "").setTextBlock(textBlock))));
        data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "marked").setMarker(point, Alignment.LEFT))));
        Table table = new Table().setTableData(data, 1);
        table.setColumnWidth(0, 120f);
        table.setLocation(200f, 300f);
        table.drawOn(new Page(pdf, Letter.PORTRAIT));
        assertEquals(50f, textBlock.x);
        assertEquals(60f, textBlock.y);
        assertEquals(5f, point.getX());
        assertEquals(5f, point.getY());
    }

    // autoAdjustColumnWidths measures the cells of a row longer than the
    // first: it sized the widths from the first row and indexed past them
    // (review of 11 October 2026, #17).
    @Test
    void autoAdjustColumnWidthsMeasuresARowLongerThanTheFirst() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "a"), new Cell(font, "b"))));
        data.add(new ArrayList<Cell>(Arrays.asList(
                new Cell(font, "a"), new Cell(font, "b"), new Cell(font, "a wide third cell"))));
        new Table().setTableData(data, 1).autoAdjustColumnWidths();
        assertTrue(data.get(1).get(2).getWidth() > data.get(1).get(0).getWidth(),
                "the third cell is " + data.get(1).get(2).getWidth()
                + " wide, the first " + data.get(1).get(0).getWidth());
    }

    // A table whose first row is empty is drawn: its rows are completed from
    // the first row that has cells, and the empty row was drawn from its first
    // cell; rows of no cells draw nothing, as no rows do (review of 11 October
    // 2026, #18).
    @Test
    void anEmptyFirstRowIsDrawn() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        List<List<List<Cell>>> dataSets = new ArrayList<List<List<Cell>>>();
        dataSets.add(new ArrayList<List<Cell>>(Arrays.asList(
                new ArrayList<Cell>(), new ArrayList<Cell>(Arrays.asList(new Cell(font, "a"))))));
        dataSets.add(new ArrayList<List<Cell>>(Arrays.asList(new ArrayList<Cell>())));
        dataSets.add(new ArrayList<List<Cell>>(Arrays.asList(new ArrayList<Cell>(), new ArrayList<Cell>())));
        for (List<List<Cell>> data : dataSets) {
            Table table = new Table().setTableData(data, 1);
            table.setLocation(20f, 20f);
            table.drawOn(new Page(pdf, Letter.PORTRAIT));
            table.autoAdjustColumnWidths();
        }
    }

    // A cell's word too wide for its column breaks at a soft hyphen, the line
    // ending with a hyphen (review of 11 October 2026, #21).
    @Test
    void aCellBreaksAWordAtASoftHyphen() throws Exception {
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        Cell cell = new Cell(font, TextBlockTest.SOFT_HYPHEN_WORD);
        cell.setWidth(TextBlockTest.softHyphenWidth(font));
        cell.setLeftPadding(0f);
        cell.setRightPadding(0f);
        java.lang.reflect.Method wrapCellText = Table.class.getDeclaredMethod("wrapCellText", List.class, int.class);
        wrapCellText.setAccessible(true);
        List<String> lines = new ArrayList<>();
        @SuppressWarnings("unchecked")
        List<String> wrapped = (List<String>) wrapCellText.invoke(new Table(), Arrays.asList(cell), 0);
        for (String line : wrapped) {
            lines.add(line.replace("\u00ad", ""));
        }
        assertTrue(lines.size() >= 2 && lines.get(0).equals("Donaudampf-"), "the lines " + lines);
        assertEquals("Donaudampfschifffahrt", String.join("", lines).replace("-", ""), "the text");
    }

    // A row drawn whole that fits a page from its top, but not under the
    // first-page top margin, goes on the next page: it was refused, though the
    // next page had room for it (review of 17 October 2026). Whatever the
    // height of the row, a table that can be drawn from the top of a page can
    // be drawn under the margin.
    @Test
    void aRowDrawnWholeGoesOnTheNextPageWhenTheFirstHasNoRoom() throws Exception {
        int moved = 0;
        for (int words = 40; words <= 70; words++) {
            if (!drawsWhole(words, 0f)) {
                continue;
            }
            assertTrue(drawsWhole(words, 400f), "the row of " + words + " words is refused under the margin");
            moved++;
        }
        assertTrue(moved > 0 && moved < 31, "the rows tried are of every height: " + moved);
    }

    private static boolean drawsWhole(int words, float firstPageTopMargin) throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < words; i++) {
            text.append("word").append(i).append(' ');
        }
        Cell cell = new Cell(font, "");
        cell.setTextBlock(new TextBlock(font, text.toString()));
        cell.setWidth(70f);
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        data.add(new ArrayList<Cell>(java.util.Arrays.asList(cell)));
        Table table = new Table().setTableData(data, 0).setLocation(50f, 50f).setBottomMargin(30f);
        if (firstPageTopMargin > 0f) {
            table.setFirstPageTopMargin(firstPageTopMargin);
        }
        List<Page> pages = new ArrayList<Page>();
        try {
            table.drawOn(pdf, pages, Letter.PORTRAIT);
            pdf.addPages(pages);
            pdf.complete();
            return true;
        } catch (IllegalStateException e) {
            return false;
        }
    }

    // A row or column that is not there is the port's error, not a panic: a
    // SetVisibleColumns past the last column left rows of no cells, which panicked
    // when they were drawn (the review of 30 October 2026, E7 and G9).
    @Test
    void aWrongIndexIsAnError() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "a"))));
        data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "b"))));
        Table table = new Table().setTableData(data, 1);
        assertThrows(IllegalArgumentException.class, () -> table.setVisibleColumns(5));
        assertThrows(IllegalArgumentException.class, () -> table.setVisibleColumns(-1));
        assertThrows(IllegalArgumentException.class, () -> table.setVisibleColumns());
        assertThrows(IndexOutOfBoundsException.class, () -> table.setColumnWidth(-1, 10f));
        assertThrows(IndexOutOfBoundsException.class, () -> table.setTextColorInRow(-1, 0));
        assertThrows(IndexOutOfBoundsException.class, () -> table.getRow(5));
        assertThrows(IndexOutOfBoundsException.class, () -> table.getCellAt(0, 5));
    }

    // The width and the percentages take effect whichever comes first, the data
    // or they: given before the data, they were lost (the review of 30 October
    // 2026, E8).
    @Test
    void aWidthSetBeforeTheDataIsKept() throws Exception {
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "a"), new Cell(font, "b"))));
        Table table = new Table().setColumnWidthsInPercent(25f, 75f).setWidth(400f).setTableData(data, 0);
        assertEquals(100f, table.getColumnWidth(0), 1e-3f);
        assertEquals(300f, table.getColumnWidth(1), 1e-3f);
    }

    // A negative number of header rows is refused: -1 was the value of a
    // table drawn whole, and the table drew nothing, with no error.
    @Test
    void aNegativeNumberOfHeaderRowsIsRefused() throws Exception {
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        final List<List<Cell>> data = new ArrayList<List<Cell>>();
        data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "a"), new Cell(font, "b"))));
        Exception e = assertThrows(IllegalArgumentException.class, () -> new Table().setTableData(data, -1));
        assertEquals("The number of header rows cannot be negative.", e.getMessage());
    }

    // A token broken into thousands of lines takes time in proportion to its
    // length: the whole of the rest of it was measured for each line.
    @Test
    void aLongTokenTakesLinearTime() throws Exception {
        final PDF pdf = TestSupport.newPDF();
        final Font font = TestSupport.helvetica(pdf);
        TestSupport.assertLinearTime(20000, n -> {
            StringBuilder text = new StringBuilder();
            for (int i = 0; i < n; i++) {
                text.append('x');
            }
            List<List<Cell>> data = new ArrayList<List<Cell>>();
            data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "a"), new Cell(font, text.toString()))));
            Table table = new Table().setTableData(data, 0);
            table.setColumnWidth(0, 100f).setColumnWidth(1, 100f);
            table.drawOn(pdf, new ArrayList<Page>(), Letter.PORTRAIT);
        });
    }
}

