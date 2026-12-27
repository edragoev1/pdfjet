/*
 * WordProcessorLayoutTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;

/** TextFrame's setWordProcessorLayout; the same tests are in every port. */
class WordProcessorLayoutTest {
    private final List<String> texts = new ArrayList<>();   // Of each row drawn
    private final List<Float> ys = new ArrayList<>();       // The baseline of each
    private final List<Float> labels = new ArrayList<>();   // The x of each label

    @AfterEach
    void forbidCoreFonts() {
        TestSupport.allowCoreFonts(false);
    }

    private static Paragraph text(Font font, float size, String text) {
        TextLine line = new TextLine(font, text);
        line.setFontSize(size);
        return new Paragraph(line);
    }

    private static Paragraph heading(Font font, float size, String text) {
        return text(font, size, text).setStructureType(StructElem.H2);
    }

    // A frame at 40, 50 in the layout, which tells of its rows
    private TextFrame frame(float width, Paragraph... paragraphs) {
        texts.clear();
        ys.clear();
        labels.clear();
        TextFrame frame = new TextFrame(Arrays.asList(paragraphs)).setLocation(40f, 50f).setWidth(width);
        frame.setListener((line, x, y, source) -> {
            if (source == null) {
                labels.add(x);
            } else if (!ys.isEmpty() && ys.get(ys.size() - 1) == y) {
                texts.set(texts.size() - 1, texts.get(texts.size() - 1) + line.getText());
            } else {
                texts.add(line.getText());
                ys.add(y);
            }
        });
        return frame.setWordProcessorLayout(true);
    }

    // The lines of the grid of the font at 12 points the rows are on
    private String lines(Font font) {
        float step = font.getBodyHeight(12f) + font.getLineGap(12f);
        StringBuilder buf = new StringBuilder();
        for (float y : ys) {
            float line = (y - 50f - font.getAscent(12f)) / step;
            assertEquals(Math.round(line), line, 0.001f, "off the grid: " + ys);
            buf.append(Math.round(line)).append(' ');
        }
        return buf.toString().trim();
    }

    @Test
    void paragraphsAreOnTheNextLineAndHeadingsAfterAnEmptyOne() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        frame(300f, text(font, 12f, "one"), text(font, 12f, "two"), text(font, 12f, "\u00A0"),
                text(font, 12f, "after the empty line"), heading(font, 12f, "A heading"),
                text(font, 12f, "its text"), heading(font, 8f, "Smaller than the text"),
                text(font, 12f, "more of the text")).drawOn(new Page(pdf, Letter.PORTRAIT));
        // The no-break space of the third, an empty line, is told of or not
        // by its row; the rows after it are where they are either way
        assertTrue(lines(font).endsWith("3 5 6 7 8"), lines(font));
        assertTrue(lines(font).startsWith("0 1"), lines(font));
    }

    @Test
    void aHeadingIsNeverTheLastOfAFrame() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        TextFrame frame = frame(300f, text(font, 12f, "one"), heading(font, 12f, "A heading"),
                text(font, 12f, "its text"));
        // Room for the heading on line 2, not for its text on line 3
        float step = font.getBodyHeight(12f) + font.getLineGap(12f);
        frame.setHeight(font.getAscent(12f) + 2.5f * step + font.getDescent(12f));
        Page page = new Page(pdf, Letter.PORTRAIT);
        frame.drawOn(page);
        assertEquals("[one ]", texts.toString());
        frame.setLocation(40f, 300f).drawOn(page);
        assertEquals("[one , A heading , its text ]", texts.toString());
    }

    @Test
    void theFirstRowsOfFramesSideBySideAreLevel() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        TextFrame large = frame(300f, text(font, 30f, "Large"), text(font, 12f, "a longer text under it"));
        large.drawOn(page);
        float first = ys.get(0);
        assertEquals(50f + font.getAscent(30f), first, TestSupport.DELTA);
        float needs = large.getFirstRowAscent();
        assertEquals(font.getAscent(30f), needs, TestSupport.DELTA);
        TextFrame small = frame(300f, text(font, 12f, "Small"), text(font, 12f, "the text under it"));
        small.setFirstRowAscent(needs).drawOn(page);
        assertEquals(first, ys.get(0), TestSupport.DELTA);
        assertEquals(font.getBodyHeight(12f) + font.getLineGap(12f), ys.get(1) - ys.get(0), TestSupport.DELTA);
        // What its own text needs is told still
        assertEquals(font.getAscent(12f), small.getFirstRowAscent(), TestSupport.DELTA);
    }

    @Test
    void listsHangAndTheNumberedAreTaggedSo() throws Exception {
        TestSupport.allowCoreFonts(true);
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.objectStreamsOff = true;    // Its elements read in its bytes
        Font font = TestSupport.helvetica(pdf);
        String[] marks = {"1.", "2.", "-", "1.", "1."};
        Paragraph[] items = new Paragraph[marks.length];
        for (int i = 0; i < marks.length; i++) {
            items[i] = text(font, 12f, "an item of two rows").setListLabel(new TextLine(font, marks[i]), 20f);
        }
        TextFrame frame = frame(90f, items);
        List<Float> xs = new ArrayList<>();
        frame.setListener((line, x, y, source) -> (source == null ? labels : xs).add(x));
        // The label of an item over two frames is drawn once
        float step = font.getBodyHeight(12f) + font.getLineGap(12f);
        frame.setHeight(font.getAscent(12f) + 2.5f * step);
        Page page = new Page(pdf, Letter.PORTRAIT);
        while (frame.hasMoreText()) {
            frame.drawOn(null);
            frame.drawOn(page);
        }
        assertEquals("[40.0, 40.0, 40.0, 40.0, 40.0]", labels.toString());
        assertEquals(10, xs.size());
        for (float x : xs) {
            assertEquals(60f, x, TestSupport.DELTA);
        }
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        assertEquals(5, raw.split("/S /Lbl\n", -1).length - 1);
        assertEquals(raw.split("/S /L\n", -1).length - 2, raw.split("/ListNumbering /Decimal", -1).length - 1,
                "every list but the one of the dash is numbered");
    }

    @Test
    void aLongWordOfJoinedTextLinesFillsItsRows() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        StringBuilder is = new StringBuilder();
        for (int i = 0; i < 100; i++) {
            is.append('i');
        }
        // 100 i are narrower than the frame, and more than the room after "wwwwwwwwwwwwwwwwwwww"
        float width = font.stringWidth(12f, is + "wwwww");
        TextLine first = new TextLine(font, "wwwwwwwwwwwwwwwwwwww " + is);
        TextLine second = new TextLine(font, "wwwwwwwwww end");
        first.setFontSize(12f);
        second.setFontSize(12f);
        frame(width, new Paragraph(first).addJoined(second)).drawOn(new Page(pdf, Letter.PORTRAIT));
        assertEquals(2, texts.size(), texts.toString());
        assertTrue(texts.get(0).startsWith("wwwwwwwwwwwwwwwwwwww iiiiiiiiii"), texts.toString());
        assertEquals("wwwwwwwwwwwwwwwwwwww " + is + "wwwwwwwwww end ", String.join("", texts));
    }

    // A frame measured in the middle of a long word draws as one not measured.
    @Test
    void measuringInsideALongWordChangesNothing() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        String expected = null;
        for (boolean measured : new boolean[] {false, true}) {
            Paragraph paragraph = new Paragraph(new TextLine(font, "wwwwwwwwwwwwwwwwwwwwwwwww"))
                    .addJoined(new TextLine(font, "wwwww")).addJoined(new TextLine(font, "wwwwwww and more words"));
            TextFrame frame = frame(100f, paragraph).setHeight(1f);
            Page page = new Page(pdf, Letter.PORTRAIT);
            for (int i = 0; i < 20 && frame.hasMoreText(); i++) {
                if (measured) {
                    frame.setHeight(500f).drawOn(null);
                }
                frame.setHeight(1f).setLocation(40f, 50f + 20f * i).drawOn(page);
            }
            if (expected == null) {
                expected = texts.toString();
            }
            assertEquals(expected, texts.toString());
        }
    }
}
