/*
 * TextFrameTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import java.util.Arrays;
import static org.junit.jupiter.api.Assertions.assertTrue;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Collections;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;

class TextFrameTest {
    @AfterEach
    void forbidCoreFonts() {
        TestSupport.allowCoreFonts(false);
    }

    // Draws two paragraphs of one line and returns how far below the first the second starts.
    private static float paragraphDistance() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Paragraph first = new Paragraph(new TextLine(font, "one"));
        Paragraph second = new Paragraph(new TextLine(font, "two"));
        TextFrame frame = new TextFrame(Arrays.asList(first, second)).setLocation(10f, 10f).setWidth(300f);
        frame.drawOn(new Page(pdf, Letter.PORTRAIT));
        return second.getY1() - first.getY1();
    }

    @Test
    void getTextBottomIsTheBottomOfTheTextInAFrameWithAHeight() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        Paragraph first = new Paragraph(new TextLine(font, "one"));
        Paragraph second = new Paragraph(new TextLine(font, "two"));
        TextFrame frame = new TextFrame(Arrays.asList(first, second)).setLocation(10f, 10f).setWidth(300f)
                .setHeight(500f);
        assertEquals(0f, frame.getTextBottom(), TestSupport.DELTA);     // before drawOn
        float[] xy = frame.drawOn(page);
        assertEquals(510f, xy[1], TestSupport.DELTA);                   // the frame's bottom
        assertEquals(second.getY2(), frame.getTextBottom(), TestSupport.DELTA);
        assertTrue(frame.getTextBottom() < 100f);

        // With no height, drawOn returns the bottom of the text too.
        Paragraph third = new Paragraph(new TextLine(font, "three"));
        frame = new TextFrame(Arrays.asList(third)).setLocation(10f, 200f).setWidth(300f);
        xy = frame.drawOn(page);
        assertEquals(xy[1], frame.getTextBottom(), TestSupport.DELTA);
        assertEquals(third.getY2(), frame.getTextBottom(), TestSupport.DELTA);
    }

    // One empty line, one line of the grid, separates two paragraphs.
    @Test
    void theGapBetweenParagraphsIsOneLine() throws Exception {
        float line = TestSupport.helvetica(TestSupport.newPDF()).getBodyHeight();
        assertEquals(2f * line, paragraphDistance(), TestSupport.DELTA);
    }

    // Asserts that the baseline is on the grid of the text of the font at its
    // size in a frame at the top.
    private static void assertOnGrid(String name, Font font, float top, float baseline) {
        double step = font.getBodyHeight(font.getSize()) + font.getLineGap(font.getSize());
        double lines = ((double) baseline - (double) (top + font.getAscent(font.getSize()))) / step;
        assertTrue(Math.abs(lines - Math.rint(lines)) <= 0.001 && lines >= -0.001,
                name + ": baseline " + baseline + " is " + lines + " lines of the grid below the first");
    }

    // Draws the frame and returns the baselines of its rows, and the deepest
    // descent of the text drawn on each.
    private static List<float[]> rowsOf(TextFrame frame, Page page) throws Exception {
        final List<float[]> rows = new ArrayList<float[]>();
        frame.setListener((line, x, y, source) -> {
            float descent = line.font.getDescent(line.fontSize);
            if (rows.isEmpty() || rows.get(rows.size() - 1)[0] != y) {
                rows.add(new float[] {y, descent});
            }
            float[] row = rows.get(rows.size() - 1);
            row[1] = Math.max(row[1], descent);
        });
        frame.drawOn(page);
        return rows;
    }

    // The rows of a paragraph of mostly inline code are one line of its text
    // apart: the code, at 0.9 of the size, counts for the text, which sets the
    // grid. With the grid of the code every row of the larger text took two
    // lines (the review of 11 December 2026).
    @Test
    void theRowsOfMostlyCodeAreOneLineApart() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Font code = new Font(pdf, CoreFont.COURIER);
        Paragraph paragraph = new Paragraph()
                .add(new TextLine(code, "TextFrame.setLineSpacing(float) and TextFrame.setLocation(float, float)")
                        .setFontSize(10.8f))
                .add(new TextLine(font, " are two of the setters"));
        TextFrame frame = new TextFrame(Arrays.asList(paragraph)).setLocation(10f, 10f).setWidth(120f);
        List<float[]> rows = rowsOf(frame, new Page(pdf, Letter.PORTRAIT));
        float step = font.getBodyHeight(12f) + font.getLineGap(12f);
        assertTrue(rows.size() >= 4, rows.size() + " rows");
        for (int i = 1; i < rows.size(); i++) {
            assertEquals(step, rows.get(i)[0] - rows.get(i - 1)[0], TestSupport.DELTA, "rows " + i);
        }
        assertEquals(10f + font.getAscent(12f), rows.get(0)[0], TestSupport.DELTA);
    }

    // A paragraph that starts with a long code span, longer than the text after
    // it, is one empty line below the one before (the review of 11 December
    // 2026: two).
    @Test
    void aParagraphThatStartsWithLongCodeIsOneLineBelow() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Font code = new Font(pdf, CoreFont.COURIER);
        Paragraph first = new Paragraph(new TextLine(font, "one"));
        Paragraph second = new Paragraph().add(new TextLine(code, "someLongFunctionName()").setFontSize(10.8f))
                .add(new TextLine(font, " is it"));
        new TextFrame(Arrays.asList(first, second)).setLocation(10f, 10f).setWidth(300f)
                .drawOn(new Page(pdf, Letter.PORTRAIT));
        float step = font.getBodyHeight(12f) + font.getLineGap(12f);
        assertEquals(2f * step, second.getTextY() - first.getTextY(), TestSupport.DELTA);
        // The top of the paragraph is the top of its text, not of the code
        assertEquals(second.getTextY() - font.getAscent(12f), second.getY1(), TestSupport.DELTA);
    }

    // At a line spacing below 1 one empty line of that spacing separates two
    // paragraphs: two lines of the grid, not three (the review of 11 December
    // 2026).
    @Test
    void aLineSpacingBelowOneKeepsOneEmptyLine() throws Exception {
        for (float spacing : new float[] {0.8f, 0.9f, 0.99f, 1f, 1.5f}) {
            PDF pdf = TestSupport.newPDF();
            Font font = TestSupport.helvetica(pdf);
            TextFrame frame = new TextFrame(Arrays.asList(new Paragraph(new TextLine(font, "one")),
                    new Paragraph(new TextLine(font, "two")))).setLocation(10f, 10f).setWidth(300f)
                    .setLineSpacing(spacing);
            List<float[]> rows = rowsOf(frame, new Page(pdf, Letter.PORTRAIT));
            float step = (font.getBodyHeight(12f) + font.getLineGap(12f)) * spacing;
            assertEquals(2f * step, rows.get(1)[0] - rows.get(0)[0], TestSupport.DELTA, "spacing " + spacing);
        }
    }

    // A larger text that wraps takes the lines it needs on each row once: 20
    // point rows in a frame of 10 point text are two lines apart, not three
    // (the fuzz of 11 December 2026: the row was put on the grid twice).
    @Test
    void aLargerTextThatWrapsTakesItsLinesOnce() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Paragraph paragraph = new Paragraph()
                .add(new TextLine(font, repeat("one two three four five ", 6)).setFontSize(10f))
                .add(new TextLine(font, "Big words wrap onto several rows here").setFontSize(20f));
        TextFrame frame = new TextFrame(Arrays.asList(paragraph)).setLocation(10f, 10f).setWidth(200f);
        List<float[]> rows = rowsOf(frame, new Page(pdf, Letter.PORTRAIT));
        float step = font.getBodyHeight(10f) + font.getLineGap(10f);
        int last = rows.size() - 1;
        assertEquals(2f * step, rows.get(last)[0] - rows.get(last - 1)[0], TestSupport.DELTA);
    }

    // No row is drawn past the bottom of a frame of a height, also a row that a
    // larger text wraps onto, or that a joined word of a deeper descent goes
    // on (the fuzz of 11 December 2026: up to 172 points past it).
    @Test
    void noRowIsDrawnPastTheBottom() throws Exception {
        for (float height = 40f; height <= 160f; height += 7f) {
            PDF pdf = TestSupport.newPDF();
            Font font = TestSupport.helvetica(pdf);
            Paragraph paragraph = new Paragraph()
                    .add(new TextLine(font, repeat("one two three four five ", 6)).setFontSize(10f))
                    .add(new TextLine(font, "Big words wrap onto several rows here and more").setFontSize(20f));
            TextFrame frame = new TextFrame(Arrays.asList(paragraph)).setWidth(200f).setHeight(height);
            Page page = new Page(pdf, Letter.PORTRAIT);
            for (int i = 0; frame.hasMoreText() && i < 20; i++) {
                frame.setLocation(10f, 10f);
                List<float[]> rows = rowsOf(frame, page);
                for (int r = 1; r < rows.size(); r++) {
                    float bottom = rows.get(r)[0] + rows.get(r)[1];
                    assertTrue(bottom <= 10f + height, "height " + height + ", row " + r + " ends at " + bottom);
                }
            }
        }
    }

    // The baselines of a long text in a frame of no height are on the grid to
    // the last: found from the number of the line, not added up row by row.
    @Test
    void theLinesOfALongTextAreOnTheGrid() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Paragraph paragraph = new Paragraph(new TextLine(font, repeat("word ", 20000)));
        TextFrame frame = new TextFrame(Arrays.asList(paragraph)).setLocation(0f, 0f).setWidth(30f);
        List<float[]> rows = rowsOf(frame, new Page(pdf, Letter.PORTRAIT));
        float step = font.getBodyHeight(12f) + font.getLineGap(12f);
        for (int i = 0; i < rows.size(); i++) {
            assertEquals(font.getAscent(12f) + (float) i * step, rows.get(i)[0], 0f, "row " + i);
        }
    }

    // Text in Japanese that ends in spaces is drawn as it is without them: no
    // row of spaces after it (the fuzz of 11 December 2026).
    @Test
    void japaneseTextEndingInSpaces() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = new Font(pdf, TestSupport.open("resources/fonts/world/IBMPlexSansJP/IBMPlexSansJP-Regular.otf"));
        List<String> drawn = new ArrayList<String>();
        for (String text : new String[] {"日本語のテキスト", "日本語のテキスト  ", "日本語の  テキスト"}) {
            TextFrame frame = new TextFrame(Arrays.asList(new Paragraph(new TextLine(font, text).setFontSize(10f))))
                    .setLocation(10f, 10f).setWidth(22.5f);
            final StringBuilder pieces = new StringBuilder();
            frame.setListener((line, x, y, source) -> pieces.append(line.text).append('|'));
            frame.drawOn(new Page(pdf, Letter.PORTRAIT));
            drawn.add(pieces.toString());
        }
        assertEquals(drawn.get(0), drawn.get(1));
        assertEquals(drawn.get(0), drawn.get(2));
    }

    private static String repeat(String text, int count) {
        StringBuilder buf = new StringBuilder();
        for (int i = 0; i < count; i++) {
            buf.append(text);
        }
        return buf.toString();
    }

    // A paragraph that starts with smaller inline code is one empty line below
    // the one before, as any other: its row was placed for the code and
    // lowered a whole line of the grid for the text after it (11 December
    // 2026, Example_18's list).
    @Test
    void aParagraphThatStartsWithCodeIsOneLineBelow() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Font code = new Font(pdf, CoreFont.COURIER);
        Paragraph first = new Paragraph(new TextLine(font, "one"));
        Paragraph second = new Paragraph().add(new TextLine(code, "code").setFontSize(font.getSize() * 0.9f))
                .add(new TextLine(font, " and text"));
        new TextFrame(Arrays.asList(first, second)).setLocation(10f, 10f).setWidth(300f)
                .drawOn(new Page(pdf, Letter.PORTRAIT));
        float line = font.getBodyHeight(font.getSize()) + font.getLineGap(font.getSize());
        assertEquals(2f * line, second.getTextY() - first.getTextY(), TestSupport.DELTA);
        assertOnGrid("the second", font, 10f, second.getTextY());
    }

    // A heading in a larger size takes whole lines of the grid of the main text,
    // and so the rows of two frames side by side line up, the first starting
    // with the heading, the second going on with the text (11 December 2026:
    // the columns of Example_17 did not line up).
    @Test
    void theLinesOfFramesSideBySideLineUp() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        String text = "The rows of the text are on the grid of its lines, so that the columns line up. ";
        List<Paragraph> paragraphs = new ArrayList<Paragraph>();
        paragraphs.add(new Paragraph(new TextLine(font, "Heading").setFontSize(24f)));
        for (int i = 0; i < 6; i++) {
            StringBuilder repeated = new StringBuilder();
            for (int j = 0; j < i % 3 + 1; j++) {
                repeated.append(text);
            }
            paragraphs.add(new Paragraph(new TextLine(font, repeated.toString())));
        }
        final List<Float> baselines = new ArrayList<Float>();
        TextFrame frame = new TextFrame(paragraphs).setWidth(150f).setHeight(200f);
        frame.setListener((line, x, y, source) -> {
            if (baselines.isEmpty() || baselines.get(baselines.size() - 1) != y) {
                baselines.add(y);
            }
        });
        Page page = new Page(pdf, Letter.PORTRAIT);
        for (float x : new float[] {10f, 200f}) {
            frame.setLocation(x, 50f);
            frame.drawOn(page);
        }
        assertTrue(baselines.size() >= 20 && frame.hasMoreText(), baselines.size() + " rows");
        for (int i = 0; i < baselines.size(); i++) {
            assertOnGrid("row " + i, font, 50f, baselines.get(i));
        }
        // The heading lower than the first line of the grid, as it is taller
        assertEquals(50f + font.getAscent(font.getSize()) + font.getBodyHeight(font.getSize())
                + font.getLineGap(font.getSize()), paragraphs.get(0).getTextY(), TestSupport.DELTA);
    }

    // Draws one paragraph with the alignment in a frame 200 wide at x 10, and returns it.
    private static Paragraph drawAligned(Alignment alignment, String text) throws Exception {
        return drawAligned(alignment, text, 200f);
    }

    // The same in a frame of the width
    private static Paragraph drawAligned(Alignment alignment, String text, float width) throws Exception {
        PDF pdf = TestSupport.newPDF();
        Paragraph paragraph = new Paragraph(new TextLine(TestSupport.helvetica(pdf), text));
        paragraph.setTextAlignment(alignment);
        new TextFrame(Arrays.asList(paragraph)).setLocation(10f, 10f).setWidth(width)
                .drawOn(new Page(pdf, Letter.PORTRAIT));
        return paragraph;
    }

    // Draws one paragraph in a frame of the width at x 0, and returns how far down its text reaches.
    private static float textHeight(String text, float width) throws Exception {
        PDF pdf = TestSupport.newPDF();
        Paragraph paragraph = new Paragraph(new TextLine(TestSupport.helvetica(pdf), text));
        new TextFrame(Arrays.asList(paragraph)).setLocation(0f, 10f).setWidth(width)
                .drawOn(new Page(pdf, Letter.PORTRAIT));
        return paragraph.getY2() - paragraph.getY1();
    }

    @Test
    void aRowTakesTheWordsThatFitWithoutTheSpaceAfterThem() throws Exception {
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        float oneRow = textHeight("one two", 300f);
        float width = font.stringWidth("one ") + font.stringWidth("two");
        assertEquals(oneRow, textHeight("one two", width), TestSupport.DELTA);
        assertEquals(true, textHeight("one two", width - 0.1f) > oneRow, "two rows");
        // A word as wide as the frame is not broken.
        assertEquals(oneRow, textHeight("Hello", font.stringWidth("Hello")), TestSupport.DELTA);
    }

    @Test
    void aRightAlignedParagraphEndsAtTheRightEdge() throws Exception {
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        Paragraph paragraph = drawAligned(Alignment.RIGHT, "Hello");
        // The text ends at the right edge; the space after it is past the edge.
        assertEquals(210f - font.stringWidth("Hello"), paragraph.getTextX(), TestSupport.DELTA);
        assertEquals(210f + font.stringWidth(" "), paragraph.getX2(), TestSupport.DELTA);
    }

    @Test
    void aCenteredParagraphHasTheSameSpaceOnBothSides() throws Exception {
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        Paragraph paragraph = drawAligned(Alignment.CENTER, "Hello");
        assertEquals(10f + (200f - font.stringWidth("Hello")) / 2f, paragraph.getTextX(), TestSupport.DELTA);
    }

    @Test
    void aLetterWiderThanTheFrameStartsAtItsLeftWhateverItsAlignment() throws Exception {
        // Centered or right-aligned, it ran out to the left of the frame
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        // WW, a W a row in a frame 10 wide: each W wider than the frame
        assertTrue(font.stringWidth("W") > 10f, "the letter is wider than the frame");
        assertEquals(10f, drawAligned(Alignment.CENTER, "WW", 10f).getTextX(), TestSupport.DELTA);
        assertEquals(10f, drawAligned(Alignment.RIGHT, "WW", 10f).getTextX(), TestSupport.DELTA);
        // A lone W in a frame 5 wide: its row ended at once, and the end of
        // its text line went in an empty row after it, centered at 12.5
        assertEquals(10f, drawAligned(Alignment.CENTER, "W", 5f).getTextX(), TestSupport.DELTA);
        assertEquals(10f, drawAligned(Alignment.RIGHT, "W", 5f).getTextX(), TestSupport.DELTA);
    }

    @Test
    void aJustifiedParagraphLeavesItsLastRowAsItIs() throws Exception {
        String text = "one two three four five six seven eight nine ten eleven twelve thirteen";
        Paragraph left = drawAligned(Alignment.LEFT, text);
        Paragraph justified = drawAligned(Alignment.JUSTIFY, text);
        assertEquals(true, left.getY2() - left.getY1() > 20f, "more than one row");
        assertEquals(left.getY2(), justified.getY2(), TestSupport.DELTA);
        assertEquals(left.getX2(), justified.getX2(), TestSupport.DELTA);
    }
    @Test
    void paragraphsWithALabelAreAList() throws Exception {
        TestSupport.allowCoreFonts(true); // What the document tags, in a core font
        // The label of an item is drawn where the item begins, so that it
        // reads before the text of the item and not after all of the text.
        java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.setTitle("Title");
        Font font = TestSupport.helvetica(pdf);
        List<Paragraph> paragraphs = new ArrayList<Paragraph>();
        String[] texts = {"alpha beta", "gamma delta"};
        for (int i = 0; i < texts.length; i++) {
            paragraphs.add(new Paragraph().add(new TextLine(font, texts[i]))
                    .setListLabel(new TextLine(font, (i + 1) + "."), 15f));
        }
        // A paragraph with no label ends the list.
        paragraphs.add(new Paragraph().add(new TextLine(font, "epsilon")));
        TextFrame frame = new TextFrame(paragraphs);
        frame.setLocation(70f, 50f);
        frame.setWidth(300f);
        Page page = new Page(pdf, Letter.PORTRAIT);
        frame.drawOn(page);
        String content = TestSupport.latin1(page.getContent());
        // The label of an item is drawn before the text of the item.
        assertTrue(content.indexOf(TestSupport.hex("1.")) < content.indexOf(TestSupport.hex("alpha")),
                content);
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        assertEquals(1, raw.split("/S /L\n", -1).length - 1, raw);
        assertEquals(2, raw.split("/S /LI\n", -1).length - 1, raw);
        assertEquals(2, raw.split("/S /Lbl\n", -1).length - 1, raw);
        assertEquals(2, raw.split("/S /LBody\n", -1).length - 1, raw);
    }

    // 200 paragraphs of a few lines each, the first word of each its number,
    // p000 to p199, which no other word begins with.
    private static TextFrame novel(Font font) {
        List<String> paragraphs = new ArrayList<String>();
        for (int i = 0; i < 200; i++) {
            StringBuilder text = new StringBuilder(String.format(Locale.ROOT, "p%03d", i));
            for (int j = 0; j < 30 + i % 17; j++) {
                text.append(" word").append(j);
            }
            paragraphs.add(text.toString());
        }
        return new TextFrame(font, paragraphs).setLocation(72f, 72f).setWidth(468f);
    }

    // The page each paragraph starts on, by its number.
    private static int[] pagesOf(List<Page> pages) {
        int[] pageOf = new int[200];
        java.util.Arrays.fill(pageOf, -1);
        for (int p = 0; p < pages.size(); p++) {
            String content = TestSupport.content(pages.get(p));
            for (int i = 0; i < 200; i++) {
                if (content.contains(TestSupport.hex(String.format(Locale.ROOT, "p%03d", i)))) {
                    assertEquals(-1, pageOf[i], "paragraph " + i + " starts on two pages");
                    pageOf[i] = p;
                }
            }
        }
        return pageOf;
    }

    @Test
    void aFrameFlowsOntoAsManyPagesAsTheTextNeeds() throws Exception {
        PDF pdf = TestSupport.newPDF();
        TextFrame frame = novel(TestSupport.helvetica(pdf));
        List<Page> pages = new ArrayList<Page>();
        frame.drawOn(pdf, pages, Letter.PORTRAIT);
        assertTrue(pages.size() > 5, pages.size() + " pages");
        assertTrue(!frame.hasMoreText());
        // Every paragraph is drawn once, in order, and every page has text.
        int[] pageOf = pagesOf(pages);
        for (int i = 0; i < 200; i++) {
            assertTrue(pageOf[i] >= 0, "paragraph " + i + " is not drawn");
            assertTrue(i == 0 || pageOf[i] >= pageOf[i - 1], "paragraph " + i + " is out of order");
        }
        assertEquals(pages.size() - 1, pageOf[199]);
        // The text keeps the margin of its location at the bottom too: no
        // baseline under 72 points from the bottom of the page.
        java.util.regex.Pattern td = java.util.regex.Pattern.compile("[-0-9.]+ ([-0-9.]+) Td\n");
        int baselines = 0;
        for (Page page : pages) {
            java.util.regex.Matcher m = td.matcher(TestSupport.content(page));
            while (m.find()) {
                assertTrue(Float.parseFloat(m.group(1)) >= 72f, "a baseline at y = " + m.group(1));
                baselines++;
            }
        }
        assertTrue(baselines > 100, baselines + " baselines");
        // The frame has no height of its own, as before.
        assertEquals(0f, frame.getHeight(), 0f);
    }

    @Test
    void aFrameWithAHeightHasItOnEveryPage() throws Exception {
        PDF pdf = TestSupport.newPDF();
        List<Page> tall = new ArrayList<Page>();
        novel(TestSupport.helvetica(pdf)).drawOn(pdf, tall, Letter.PORTRAIT);
        TextFrame frame = novel(TestSupport.helvetica(pdf)).setHeight(300f);
        List<Page> pages = new ArrayList<Page>();
        float[] xy = frame.drawOn(pdf, pages, Letter.PORTRAIT);
        assertTrue(pages.size() > tall.size(), pages.size() + " pages, not more than " + tall.size());
        assertEquals(300f, frame.getHeight(), 0f);
        TestSupport.assertXY(540f, 372f, xy);
        // An empty frame needs no page.
        List<Page> none = new ArrayList<Page>();
        TestSupport.assertXY(10f, 20f, new TextFrame(new ArrayList<Paragraph>()).setLocation(10f, 20f)
                .drawOn(pdf, none, Letter.PORTRAIT));
        assertEquals(0, none.size());
    }

    // A paragraph of text lines in the font, each added with add, or with
    // addJoined when it starts with "+", which is not part of its text.
    static Paragraph joinedParagraph(Font font, String... texts) {
        Paragraph paragraph = new Paragraph();
        for (String text : texts) {
            if (text.startsWith("+")) {
                paragraph.addJoined(new TextLine(font, text.substring(1)));
            } else {
                paragraph.add(new TextLine(font, text));
            }
        }
        return paragraph;
    }

    private static String drawJoined(float width, Alignment alignment, String... texts)
            throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Paragraph paragraph = joinedParagraph(font, texts);
        if (alignment != null) {
            paragraph.setTextAlignment(alignment);
        }
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextFrame(Arrays.asList(paragraph)).setLocation(10f, 10f).setWidth(width).drawOn(page);
        return TestSupport.content(page);
    }

    @Test
    void aJoinedTextLineHasNoSpaceBeforeIt() throws Exception {
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        String content = drawJoined(300f, null, "one", "+,", "two");
        float[] one = TestSupport.positionOf(content, "one");
        float[] comma = TestSupport.positionOf(content, ",");
        float[] two = TestSupport.positionOf(content, "two");
        assertEquals(one[0] + font.stringWidth("one"), comma[0], TestSupport.DELTA);
        assertEquals(comma[0] + font.stringWidth(", "), two[0], TestSupport.DELTA);
        assertEquals(one[1], two[1], TestSupport.DELTA);
    }

    @Test
    void aRowDoesNotBreakInsideAJoinedWord() throws Exception {
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        // "aaa bbb" fits in the row, and "aaa bbbccc" does not, so bbb goes on
        // the next row with the ccc joined to it.
        float width = font.stringWidth("aaa bbb") + 1f;
        String content = drawJoined(width, null, "aaa bbb", "+ccc");
        float[] aaa = TestSupport.positionOf(content, "aaa");
        float[] bbb = TestSupport.positionOf(content, "bbb");
        float[] ccc = TestSupport.positionOf(content, "ccc");
        assertTrue(bbb[1] < aaa[1], "bbb is on the second row");
        assertEquals(10f, bbb[0], TestSupport.DELTA);
        assertEquals(bbb[1], ccc[1], TestSupport.DELTA);
        assertEquals(bbb[0] + font.stringWidth("bbb"), ccc[0], TestSupport.DELTA);
    }

    @Test
    void aJoinedWordWiderThanTheFrameBreaksWhereItIsJoined() throws Exception {
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        String content = drawJoined(font.stringWidth("abc") + 1f, null, "abc", "+def");
        float[] abc = TestSupport.positionOf(content, "abc");
        float[] def = TestSupport.positionOf(content, "def");
        assertTrue(def[1] < abc[1], "def is on the second row");
        assertEquals(10f, def[0], TestSupport.DELTA);
    }

    @Test
    void aSpaceWhereTheyMeetKeepsJoinedTextLinesApart() throws Exception {
        assertEquals(drawJoined(300f, null, "one", "two"), drawJoined(300f, null, "one", "+ two"));
        assertEquals(drawJoined(300f, null, "one ", "two"), drawJoined(300f, null, "one ", "+two"));
    }

    // A U+3000 IDEOGRAPHIC SPACE where two joined text lines of Korean, or of
    // Latin, meet keeps them apart, as a space does; and a joined text line of
    // only U+3000, which has no word, does not stop the frame.
    @Test
    void anIdeographicSpaceWhereTheyMeetKeepsJoinedTextLinesApart() throws Exception {
        for (String[] words : new String[][] {{"안녕", "세계"}, {"one", "two"}}) {
            String apart = drawJoined(300f, null, words[0], words[1]);
            assertEquals(apart, drawJoined(300f, null, words[0] + "\u3000", "+" + words[1]));
            assertEquals(apart, drawJoined(300f, null, words[0], "+\u3000" + words[1]));
        }
        drawJoined(300f, null, "안녕", "+\u3000", "+세계");
    }

    @Test
    void aJustifiedRowDrawsEachWordWithTheSpaceAfterIt() throws Exception {
        String content = drawJoined(200f, Alignment.JUSTIFY,
                "one two three four five six seven eight nine ten eleven twelve thirteen");
        // So that a screen reader and a text extractor see the word breaks;
        // the stretch of the row still places each word.
        assertTrue(content.contains("<" + TestSupport.hex("one ") + ">"), content);
        assertTrue(content.contains("<" + TestSupport.hex("two ") + ">"), content);
        // The last row is not justified, and is drawn whole, as before
        assertTrue(content.contains("<" + TestSupport.hex("eight nine ten eleven twelve thirteen")), content);
    }

    // A paragraph whose link keeps no space after it: Paragraph.spaceMovesToNext
    // moves the space to the start of the text line after the link.
    private static String drawLinked(float width, Alignment alignment) throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Paragraph paragraph = new Paragraph();
        paragraph.add(new TextLine(font, "Please see"));
        paragraph.add(new TextLine(font, "our website").setURIAction("https://pdfjet.com"));
        paragraph.add(new TextLine(font, "for more details about the library and what it does."));
        paragraph.setTextAlignment(alignment);
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextFrame(Arrays.asList(paragraph)).setLocation(10f, 10f).setWidth(width).drawOn(page);
        return TestSupport.content(page);
    }

    @Test
    void theSpaceAfterALinkIsDrawn() throws Exception {
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        // In a justified row the space moved to the next text line is drawn
        // after the link; and when the word after the link starts the next row,
        // the row ends with it, justified or not.
        float onOneRow = font.stringWidth("Please see our website for more details") + 5f;
        float rowEndsAtLink = font.stringWidth("Please see our website") + 5f;
        String content = drawLinked(onOneRow, Alignment.JUSTIFY);
        assertTrue(content.contains(TestSupport.hex("website ")), content);
        content = drawLinked(rowEndsAtLink, Alignment.JUSTIFY);
        assertTrue(content.contains(TestSupport.hex("website ")), content);
        content = drawLinked(rowEndsAtLink, Alignment.LEFT);
        assertTrue(content.contains(TestSupport.hex("website ")), content);
        // A row not justified draws the space at the start of the next text line
        content = drawLinked(onOneRow, Alignment.LEFT);
        assertTrue(content.contains("<" + TestSupport.hex(" for")), content);
    }

    @Test
    void aJustifiedRowDoesNotWidenAJoin() throws Exception {
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        String content = drawJoined(200f, Alignment.JUSTIFY,
                "one two three", "+,", "four five six seven eight nine ten eleven twelve");
        float[] three = TestSupport.positionOf(content, "three");
        float[] comma = TestSupport.positionOf(content, ",");
        float[] four = TestSupport.positionOf(content, "four");
        assertEquals(three[1], four[1], TestSupport.DELTA);
        assertEquals(three[0] + font.stringWidth("three"), comma[0], TestSupport.DELTA);
        // The spaces are widened: four is further than one space after the comma.
        assertTrue(four[0] > comma[0] + font.stringWidth(", ") + 1f, "the row is justified");
    }

    // Two text lines, the first in Courier, whose space is wide, and the second
    // in Helvetica, or the other way round when courierFirst is false.
    private static String drawMixed(float width, Alignment alignment, boolean courierFirst,
            String first, String second, boolean column) throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font courier = new Font(pdf, CoreFont.COURIER);
        Font helvetica = TestSupport.helvetica(pdf);
        Paragraph paragraph = new Paragraph()
                .add(new TextLine(courierFirst ? courier : helvetica, first))
                .add(new TextLine(courierFirst ? helvetica : courier, second));
        if (alignment != null) {
            paragraph.setTextAlignment(alignment);
        }
        Page page = new Page(pdf, Letter.PORTRAIT);
        if (column) {
            TextColumn textColumn = new TextColumn();
            textColumn.setWidth(width);
            textColumn.setTextAlignment(alignment == null ? Alignment.LEFT : alignment);
            textColumn.addParagraph(paragraph);
            textColumn.setLocation(10f, 10f);
            textColumn.drawOn(page);
        } else {
            new TextFrame(Arrays.asList(paragraph)).setLocation(10f, 10f).setWidth(width).drawOn(page);
        }
        return TestSupport.content(page);
    }

    static void checkTheNarrowerSpaceIsUsed(boolean column) throws Exception {
        Font courier = new Font(TestSupport.newPDF(), CoreFont.COURIER);
        Font helvetica = TestSupport.helvetica(TestSupport.newPDF());
        // Code, then text: the space is Helvetica's, at the start of the text.
        String content = drawMixed(300f, null, true, "x", "and more", column);
        float[] x = TestSupport.positionOf(content, "x");
        assertTrue(content.contains("<" + TestSupport.hex("x") + ">"), "x has no space after it");
        assertEquals(x[0] + courier.stringWidth("x"), TestSupport.positionOf(content, " and")[0],
                TestSupport.DELTA);
        // Text, then code: the space is still Helvetica's, after the text.
        content = drawMixed(300f, null, false, "use", "x", column);
        assertEquals(TestSupport.positionOf(content, "use")[0] + helvetica.stringWidth("use "),
                TestSupport.positionOf(content, "x")[0], TestSupport.DELTA);
    }

    static void checkAMovedSpaceDoesNotStartARow(boolean column) throws Exception {
        Font courier = new Font(TestSupport.newPDF(), CoreFont.COURIER);
        String content = drawMixed(courier.stringWidth("aaa") + 5f, null, true, "aaa", "bbb", column);
        float[] aaa = TestSupport.positionOf(content, "aaa");
        float[] bbb = TestSupport.positionOf(content, "bbb");
        assertTrue(bbb[1] < aaa[1], "bbb is on the second row");
        assertEquals(10f, bbb[0], TestSupport.DELTA);
        assertTrue(!content.contains("<" + TestSupport.hex(" bbb")), "bbb has no space before it");
    }

    static void checkAJustifiedRowWidensAMovedSpace(boolean column) throws Exception {
        Font courier = new Font(TestSupport.newPDF(), CoreFont.COURIER);
        Font helvetica = TestSupport.helvetica(TestSupport.newPDF());
        String content = drawMixed(150f, Alignment.JUSTIFY, true, "x",
                "one two three four five six seven eight nine ten eleven twelve", column);
        float[] x = TestSupport.positionOf(content, "x");
        float[] one = TestSupport.positionOf(content, column ? " one" : "one");
        float[] two = TestSupport.positionOf(content, "two");
        // Where one and two start; a text column draws the space before one with it.
        float oneStart = column ? one[0] + helvetica.stringWidth(" ") : one[0];
        assertEquals(x[1], one[1], TestSupport.DELTA);
        // The space before one, which Courier's text line left to it, is as
        // wide as the space after it: both are widened alike.
        float before = oneStart - (x[0] + courier.stringWidth("x"));
        float after = two[0] - (oneStart + helvetica.stringWidth("one"));
        assertTrue(before > helvetica.stringWidth(" ") + 0.1f, "the row is justified");
        assertEquals(after, before, TestSupport.DELTA);
    }

    @Test
    void theSpaceBetweenTwoTextLinesIsTheNarrowerOfTheirSpaces() throws Exception {
        checkTheNarrowerSpaceIsUsed(false);
    }

    @Test
    void aMovedSpaceDoesNotStartARow() throws Exception {
        checkAMovedSpaceDoesNotStartARow(false);
    }

    @Test
    void aJustifiedRowWidensAMovedSpace() throws Exception {
        checkAJustifiedRowWidensAMovedSpace(false);
    }

    static void checkALinkEndsBeforeTheSpaceAfterIt(boolean column) throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Paragraph paragraph = new Paragraph()
                .add(new TextLine(font, "see the link").setURIAction("https://pdfjet.com").setUnderline(true))
                .add(new TextLine(font, "after it"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        if (column) {
            TextColumn textColumn = new TextColumn();
            textColumn.setWidth(300f);
            textColumn.addParagraph(paragraph);
            textColumn.setLocation(10f, 10f);
            textColumn.drawOn(page);
        } else {
            new TextFrame(Arrays.asList(paragraph)).setLocation(10f, 10f).setWidth(300f).drawOn(page);
        }
        String content = TestSupport.content(page);
        // The underlined text ends at the word, and the space is the text's after it.
        assertTrue(content.contains(TestSupport.hex("link") + ">"), content);
        assertTrue(content.contains("<" + TestSupport.hex(" after")), content);
    }

    @Test
    void aLinkEndsBeforeTheSpaceAfterIt() throws Exception {
        checkALinkEndsBeforeTheSpaceAfterIt(false);
    }

    // A link that ends a paragraph has the space that every word has after it:
    // its underline stopped one space after the word (14 October 2026).
    @Test
    void theUnderlineOfTheLastWordStopsAtTheWord() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Paragraph paragraph = new Paragraph()
                .add(new TextLine(font, "Tell the"))
                .add(new TextLine(font, "users").setURIAction("https://pdfjet.com").setUnderline(true));
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextFrame(Arrays.asList(paragraph)).setLocation(10f, 10f).setWidth(300f).drawOn(page);
        String content = TestSupport.content(page);
        Matcher line = Pattern.compile("([0-9.]+) [0-9.]+ m\n([0-9.]+) [0-9.]+ l").matcher(content);
        assertTrue(line.find(), "no underline:\n" + content);
        float x1 = Float.parseFloat(line.group(1));
        float x2 = Float.parseFloat(line.group(2));
        assertEquals(font.stringWidth(font.getSize(), "users"), x2 - x1, TestSupport.DELTA);
    }

    // Every text line is one word joined to the word before it, so the width
    // of the words joined to a word was measured over and over. Four times as
    // many lines take about four times the time, not sixteen; the two times
    // are measured in the same run, the shortest of three each, so that a
    // busy computer slows both (a limit of 3 s failed under a fuzzer's load,
    // 9 October 2026). At most twelve times: a limit of ten failed at 10.4 on
    // a slow runner of the CI (29 October 2026), and measuring over and over
    // again would take sixteen.
    @Test
    void manyJoinedTextLinesAreMeasuredInLinearTime() throws Exception {
        long small = joinedLinesTime(5000);
        long large = joinedLinesTime(20000);
        assertTrue(large <= 12 * small, "20000 joined lines took " + large / 1000000
                + " ms, and 5000 " + small / 1000000 + " ms");
    }

    // The shortest of three times a paragraph of the joined lines is drawn, in nanoseconds.
    private static long joinedLinesTime(int count) throws Exception {
        long shortest = Long.MAX_VALUE;
        for (int run = 0; run < 3; run++) {
            PDF pdf = TestSupport.newPDF();
            Font font = TestSupport.helvetica(pdf);
            Paragraph paragraph = new Paragraph(new TextLine(font, "word"));
            for (int i = 0; i < count; i++) {
                paragraph.addJoined(new TextLine(font, "x"));
            }
            Page page = new Page(pdf, Letter.PORTRAIT);
            long time0 = System.nanoTime();
            new TextFrame(Arrays.asList(paragraph)).setLocation(10f, 10f).setWidth(300f).drawOn(page);
            shortest = Math.min(shortest, System.nanoTime() - time0);
        }
        return shortest;
    }

    // A word wider than the frame is cut between its characters as TextBlock
    // cuts one: never before a Thai vowel that stays with the letter before it,
    // nor after one written before its letter. TextFrame cut after any code
    // point and drew a row "าษาไ" (review of 11 October 2026, #14).
    @Test
    void cutsAWordWhereTextBlockDoes() throws Exception {
        Font font = new Font(TestSupport.newPDF(),
                TestSupport.open("fonts/IBMPlexSansThai/IBMPlexSansThai-Regular.otf"));
        font.setSize(12f);
        String word = "ภาษาไทยภาษาไทยภาษาไทย";
        TextLine textLine = new TextLine(font, word);
        for (float w = 1f; w <= 120f; w++) {
            TextFrame tf = new TextFrame(new ArrayList<Paragraph>()).setWidth(w);
            String rest = word;
            while (!rest.isEmpty()) {
                String head = tf.headThatFits(textLine, rest);
                int last = head.codePointBefore(head.length());
                if (TextBlock.isLeadingVowel(last) && head.length() < rest.length()) {
                    throw new AssertionError("width " + w + ": \"" + head
                            + "\" ends on a vowel written before its letter");
                }
                rest = rest.substring(head.length());
                if (!rest.isEmpty() && TextBlock.staysWithPrevious(rest.codePointAt(0))) {
                    throw new AssertionError("width " + w + ": \"" + rest
                            + "\" starts a row on a vowel that stays with the letter before it");
                }
            }
        }
    }

    // A word too wide for the frame breaks at a soft hyphen, the row ending
    // with a hyphen, and no soft hyphen is drawn (review of 11 October 2026,
    // #21).
    @Test
    void breaksAWordAtASoftHyphen() throws Exception {
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        String content = drawJoined(TextBlockTest.softHyphenWidth(font), null, TextBlockTest.SOFT_HYPHEN_WORD);
        assertTrue(content.contains(TestSupport.hex("Donaudampf-")), "no row of Donaudampf-: " + content);
        java.util.regex.Matcher m = java.util.regex.Pattern.compile("<([0-9A-F]+)>").matcher(content);
        while (m.find()) {
            String drawn = m.group(1);
            for (int i = 0; i + 2 <= drawn.length(); i += 2) {
                assertFalse(drawn.substring(i, i + 2).equals("AD"), "a soft hyphen is drawn: " + content);
            }
        }
    }

    // Returns the rows of text that a core font drew on the page, one text line
    // each, in the order they were drawn: the baseline of each, from the top
    // of the page, and its text.
    private static List<Object[]> rowsOf(Page page) {
        List<Object[]> rows = new ArrayList<>();
        Matcher m = Pattern.compile("([0-9.]+) ([0-9.]+) Td\n\\[<([0-9A-F]*)>\\] TJ").matcher(TestSupport.content(
                page));
        while (m.find()) {
            StringBuilder text = new StringBuilder();
            for (int i = 0; i + 2 <= m.group(3).length(); i += 2) {
                text.append((char) Integer.parseInt(m.group(3).substring(i, i + 2), 16));
            }
            rows.add(new Object[] {page.getHeight() - Float.parseFloat(m.group(2)), text.toString()});
        }
        return rows;
    }

    // A frame that breaks inside a text line ends below the last row it drew
    // of it: getTextBottom gave the bottom of the last whole text line, here
    // the top of the frame, as if nothing were drawn (the review of 28 October
    // 2026).
    @Test
    void getTextBottomIsTheBottomOfTheLastRowWhenTheFrameBreaksInsideATextLine() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        StringBuilder words = new StringBuilder();
        for (int i = 1; i <= 400; i++) {
            words.append(i == 1 ? "" : " ").append(i);
        }
        TextFrame frame = new TextFrame(font, Arrays.asList(words.toString())).setWidth(200f).setHeight(100f);
        float descent = font.getDescent(font.getSize());
        int next = 1;   // The number of the word the frame draws next
        for (float y : new float[] {100f, 300f}) {
            Page page = new Page(pdf, Letter.PORTRAIT);
            frame.setLocation(10f, y).drawOn(page);
            List<Object[]> rows = rowsOf(page);
            assertTrue(rows.size() >= 2, "at " + y + ": " + rows.size() + " rows");
            // The frame goes on with the word after the last one it drew.
            assertEquals(String.valueOf(next), ((String) rows.get(0)[1]).trim().split(" ")[0]);
            Object[] last = rows.get(rows.size() - 1);
            assertEquals((Float) last[0] + descent, frame.getTextBottom(), TestSupport.DELTA);
            assertTrue(frame.getTextBottom() > y + 90f && frame.getTextBottom() <= y + 100f,
                    "at " + y + ": the text of the frame ends at " + frame.getTextBottom());
            String[] lastWords = ((String) last[1]).trim().split(" ");
            next = Integer.parseInt(lastWords[lastWords.length - 1]) + 1;
        }
    }

    // A font that kerns a space with the letters beside it, as Source Serif 4
    // does T, V, W and Y, made a justified row too wide: it was measured whole,
    // with the kerning, and its words placed one by one, without it, so the
    // rows ended past the right edge (the review of 28 October 2026).
    @Test
    void aJustifiedRowInAKernedFontEndsAtTheRightEdge() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = KerningTest.kernedFont(pdf, "tests/fonts/SourceSerif4-Regular.ttf", true);
        font.setSize(14f);
        String text = "A Vote Was Taken Yesterday To Vary The Way We Work, and To Try It Today: "
                + "We Vote, You Wait, They Vary It, We Try Again, Today, Tomorrow, Yesterday.";
        Paragraph paragraph = new Paragraph().add(new TextLine(font, text)).setTextAlignment(Alignment.JUSTIFY);
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextFrame(Arrays.asList(paragraph)).setLocation(40f, 40f).setWidth(300f).drawOn(page);
        // Each word of a justified row is drawn at a location of its own, and
        // the last row whole, at one: the last location of a row is its last
        // word's.
        String[] words = text.split(" ");
        List<String[]> locations = new ArrayList<>();
        Matcher m = Pattern.compile("([0-9.]+) ([0-9.]+) Td").matcher(TestSupport.content(page));
        while (m.find()) {
            locations.add(new String[] {m.group(1), m.group(2)});
        }
        int rows = 0;
        for (int i = 0; i < locations.size() - 1; i++) {
            if (!locations.get(i + 1)[1].equals(locations.get(i)[1])) {
                float x = Float.parseFloat(locations.get(i)[0]);
                assertEquals(340f, x + font.stringWidth(14f, words[i]), TestSupport.DELTA,
                        "the end of the row of " + words[i]);
                rows++;
            }
        }
        assertTrue(rows >= 2, rows + " justified rows");
    }

    // A text line wrapped into rows keeps its destination, in a TextFrame and
    // a TextColumn, and the destination is where the text line starts: a link
    // to it failed the document (the review of 30 October 2026).
    @Test
    void aWrappedTextLineKeepsItsDestination() throws Exception {
        for (boolean column : new boolean[] {false, true}) {
            java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
            PDF pdf = new PDF(bos);
            Font font = TestSupport.helvetica(pdf);
            Page page = new Page(pdf, Letter.PORTRAIT);
            new TextLine(font, "Go").setGoToAction("there").setLocation(50f, 50f).drawOn(page);
            TextLine line = new TextLine(font, "one two three four five six seven").setDestination("there");
            Paragraph paragraph = new Paragraph().add(line);
            if (column) {
                TextColumn textColumn = new TextColumn();
                textColumn.setWidth(60f);
                textColumn.setLocation(100f, 200f);
                textColumn.addParagraph(paragraph);
                textColumn.drawOn(page);
            } else {
                new TextFrame(Arrays.asList(paragraph)).setLocation(100f, 200f).setWidth(60f).drawOn(page);
            }
            pdf.complete();
            String file = TestSupport.latin1(bos.toByteArray());
            assertEquals(1, file.split("/Dest \\[").length - 1, file);
            // The first row, a font size above its baseline, and not the last
            float y = page.getHeight() - (paragraph.getTextY() - font.getSize());
            Matcher matcher = Pattern.compile("/XYZ 0 ([0-9.]+) 0\\]").matcher(file);
            assertTrue(matcher.find());
            assertEquals(y, Float.parseFloat(matcher.group(1)), 0.1f);
        }
    }

    @Test
    void aDestinationNameUsedTwiceGoesToTheFirst() throws Exception {
        java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Font font = TestSupport.helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(font, "Go").setGoToAction("x").setLocation(50f, 50f).drawOn(page);
        new TextLine(font, "first").setDestination("x").setLocation(50f, 100f + font.getSize()).drawOn(page);
        new TextLine(font, "second").setDestination("x").setLocation(50f, 200f + font.getSize()).drawOn(page);
        pdf.complete();
        assertTrue(TestSupport.latin1(bos.toByteArray()).contains("/XYZ 0 692 0]"));
    }

    // A word broken into thousands of rows, with a text line joined to it,
    // looked through the whole word for each row: quadratic time.
    @Test
    void aLongWordJoinedToTheNextIsDrawnInLinearTime() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        final int letters = 80000;
        Map<Integer, Paragraph> paragraphs = new HashMap<Integer, Paragraph>();
        for (int n : new int[] {letters, 2*letters}) {
            StringBuilder text = new StringBuilder("**");
            for (int i = 0; i < n; i++) {
                text.append('x');
            }
            paragraphs.put(n, new Markup(font, font, font, font, font).paragraph(text.append("**y").toString()));
        }
        TestSupport.assertLinearTime(letters, n -> {
            new TextFrame(Arrays.asList(paragraphs.get(n))).setLocation(10f, 10f).setWidth(300f).drawOn(null);
        });
    }

    // Each frame drawn copied the words left of the text line.
    @Test
    void manyFramesOfOneTextLineAreDrawnInLinearTime() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        final int words = 100000;
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < 2*words; i++) {
            text.append("word ");
        }
        TestSupport.assertLinearTime(words, n -> {
            TextLine line = new TextLine(font, text.substring(0, 5*n));
            TextFrame frame = new TextFrame(Arrays.asList(new Paragraph().add(line)))
                    .setLocation(10f, 10f).setWidth(300f).setHeight(60f);
            while (frame.hasMoreText()) {
                frame.drawOn(new Page(pdf, Letter.PORTRAIT, false));
            }
        });
    }

    // Measured, the text is kept for the frame that draws it.
    @Test
    void measuringInsideATextLineKeepsItsWords() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        StringBuilder text = new StringBuilder("alpha");
        for (int i = 0; i < 39; i++) {
            text.append(" alpha");
        }
        TextFrame frame = new TextFrame(Arrays.asList(new Paragraph().add(new TextLine(font, text.toString()))))
                .setLocation(10f, 10f).setWidth(100f).setHeight(40f);
        frame.drawOn(new Page(pdf, Letter.PORTRAIT));
        frame.drawOn(null);
        Page second = new Page(pdf, Letter.PORTRAIT);
        frame.drawOn(second);
        assertTrue(TestSupport.content(second).contains(TestSupport.hex("alpha")));
    }

    // A row is below the row before it, or the top of the frame, by its tallest
    // text: a 48 point word after 12 point text rose out of the frame. It is
    // lowered to the line of the grid that leaves it room.
    @Test
    void aLargerWordLowersItsRow() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Paragraph paragraph = new Paragraph().add(new TextLine(font, "a").setFontSize(12f))
                .add(new TextLine(font, "B").setFontSize(48f));
        TextFrame frame = new TextFrame(Arrays.asList(paragraph)).setLocation(10f, 100f).setWidth(300f);
        frame.drawOn(new Page(pdf, Letter.PORTRAIT));
        float step = font.getBodyHeight(12f) + font.getLineGap(12f);
        float lines = (float) Math.ceil((font.getAscent(48f) - font.getAscent(12f)) / step);
        float want = 100f + font.getAscent(12f) + lines * step;
        assertTrue(paragraph.getTextY() >= 100f + font.getAscent(48f));
        assertEquals(want, paragraph.getTextY(), 0.01f);
        assertEquals(want + font.getDescent(48f), paragraph.getY2(), 0.01f);
        assertEquals(want + font.getDescent(48f), frame.getTextBottom(), 0.01f);
        // Words of one size in two fonts stay on the baseline of the first
        Font mono = new Font(pdf, CoreFont.COURIER);
        Paragraph even = new Paragraph().add(new TextLine(font, "a")).add(new TextLine(mono, "b"));
        new TextFrame(Arrays.asList(even)).setLocation(10f, 100f).setWidth(300f).drawOn(new Page(pdf, Letter.PORTRAIT));
        assertEquals(100f + font.getAscent(font.getSize()), even.getTextY(), 0f);
    }

    // Rows of text with smaller code in it are evenly apart wherever the code
    // falls: a row that started with code was lowered for the text after it,
    // and one after a row that ended in code was closer, spaced by the code's
    // height (the CHANGELOG through md2pdf, 4 November 2026). A row is spaced
    // by the tallest text of the row before it.
    @Test
    void rowsWithSmallerCodeAreEvenlyApart() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Font code = TestSupport.helvetica(pdf);
        Paragraph paragraph = new Paragraph();
        for (int i = 0; i < 8; i++) {
            paragraph.add(new TextLine(font, "words of text here").setFontSize(12f));
            paragraph.add(new TextLine(code, "code").setFontSize(10.8f));
        }
        java.util.regex.Pattern td = java.util.regex.Pattern.compile("[-0-9.]+ ([-0-9.]+) Td\n");
        for (float width : new float[] {60f, 75f, 90f, 120f}) {
            Page page = new Page(pdf, Letter.PORTRAIT);
            new TextFrame(Arrays.asList(paragraph)).setLocation(10f, 100f).setWidth(width).drawOn(page);
            java.util.List<Double> rows = new java.util.ArrayList<>();
            java.util.regex.Matcher m = td.matcher(TestSupport.content(page));
            while (m.find()) {
                double y = Double.parseDouble(m.group(1));
                if (rows.isEmpty() || rows.get(rows.size() - 1) != y) {
                    rows.add(y);
                }
            }
            assertTrue(rows.size() >= 4, "width " + width + ": " + rows.size() + " rows");
            double want = font.getBodyHeight(12f) + font.getLineGap(12f);
            for (int i = 1; i < rows.size(); i++) {
                assertEquals(want, rows.get(i - 1) - rows.get(i), 0.02,
                        "width " + width + ": rows " + (i - 1) + " and " + i);
            }
        }
    }

    // A larger word makes its own row taller, not the rows after it: its row
    // and the row after it are whole lines of the grid apart, the rows after
    // that one line (6 December 2026: a 24 pt word in 11 pt text left an empty
    // line's room under its row).
    @Test
    void aLargerWordMakesOnlyItsOwnRowTaller() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Font big = TestSupport.helvetica(pdf);
        Paragraph paragraph = new Paragraph();
        paragraph.add(new TextLine(font, "Some words of text before the ").setFontSize(11f));
        paragraph.add(new TextLine(big, "BIG").setFontSize(24f));
        paragraph.add(new TextLine(font, " word, and many more words after it, so that the paragraph wraps"
                + " into several rows of text in a narrow frame.").setFontSize(11f));
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextFrame(Arrays.asList(paragraph)).setLocation(10f, 100f).setWidth(160f).drawOn(page);
        java.util.List<Double> rows = new java.util.ArrayList<>();
        java.util.regex.Matcher m = java.util.regex.Pattern.compile("[-0-9.]+ ([-0-9.]+) Td\n")
                .matcher(TestSupport.content(page));
        while (m.find()) {
            double y = Double.parseDouble(m.group(1));
            if (rows.isEmpty() || rows.get(rows.size() - 1) != y) {
                rows.add(y);
            }
        }
        assertTrue(rows.size() >= 5, rows.size() + " rows");
        double advance = font.getBodyHeight(11f) + font.getLineGap(11f);
        // The word on the second row: that row lowered for it by whole lines of
        // the grid, the third under it by whole lines, the rest one line apart
        double lowered = (rows.get(0) - rows.get(1)) / advance;
        assertTrue(lowered > 1.99 && Math.abs(lowered - Math.rint(lowered)) < 0.002, "lowered " + lowered);
        double under = (rows.get(1) - rows.get(2)) / advance;
        assertTrue(under > 0.99 && Math.abs(under - Math.rint(under)) < 0.002, "under " + under);
        for (int i = 3; i < rows.size(); i++) {
            assertEquals(advance, rows.get(i - 1) - rows.get(i), 0.02, "rows " + (i - 1) + " and " + i);
        }
    }

    // A word a little taller than the main text, in a font of less descent
    // (Times 11 among Courier 11): the rows after it no closer than the main
    // text's advance (6 December 2026, a word in Gentium among Domitian).
    @Test
    void aWordALittleTallerDoesNotBringTheNextRowCloser() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = new Font(pdf, CoreFont.COURIER);
        Font word = new Font(pdf, CoreFont.TIMES_ROMAN);
        assertTrue(word.getAscent(11f) > font.getAscent(11f)
                && word.getBodyHeight(11f) + word.getLineGap(11f) > font.getBodyHeight(11f) + font.getLineGap(11f)
                && word.getBodyHeight(11f) + word.getLineGap(11f) - word.getAscent(11f)
                        < font.getBodyHeight(11f) + font.getLineGap(11f) - font.getAscent(11f),
                "the fonts no longer make the case");
        Paragraph paragraph = new Paragraph();
        paragraph.add(new TextLine(word, "Word").setFontSize(11f));
        paragraph.add(new TextLine(font, " and many more words after it, so that the paragraph wraps into"
                + " several rows.").setFontSize(11f));
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextFrame(Arrays.asList(paragraph)).setLocation(10f, 100f).setWidth(200f).drawOn(page);
        java.util.List<Double> rows = new java.util.ArrayList<>();
        java.util.regex.Matcher m = java.util.regex.Pattern.compile("[-0-9.]+ ([-0-9.]+) Td\n")
                .matcher(TestSupport.content(page));
        while (m.find()) {
            double y = Double.parseDouble(m.group(1));
            if (rows.isEmpty() || rows.get(rows.size() - 1) != y) {
                rows.add(y);
            }
        }
        assertTrue(rows.size() >= 3, rows.size() + " rows");
        double advance = font.getBodyHeight(11f) + font.getLineGap(11f);
        for (int i = 1; i < rows.size(); i++) {
            assertEquals(advance, rows.get(i - 1) - rows.get(i), 0.02, "rows " + (i - 1) + " and " + i);
        }
    }

    // The alternate description of a text line in a paragraph, of a tagged
    // document, is of one Span among the words, however many rows it wraps into.
    @Test
    void aTextLineInATaggedParagraphKeepsItsDescription() throws Exception {
        java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        Font font = TestSupport.plexSans(pdf);
        Paragraph paragraph = new Paragraph().add(new TextLine(font, "Before"))
                .add(new TextLine(font, "H2O is a very long formula").setAltDescription("Water"))
                .add(new TextLine(font, "after"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextFrame(Arrays.asList(paragraph)).setLocation(10f, 10f).setWidth(60f).drawOn(page);
        assertTrue(TestSupport.content(page).split("/Span <</MCID").length - 1 >= 2);
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        assertEquals(1, raw.split("/S /Span").length - 1);
        assertEquals(1, raw.split("/Alt ").length - 1);
    }

    // Spaces in code are as they are written: `a  b` was a b.
    @Test
    void codeKeepsItsSpaces() throws Exception {
        assertEquals(Arrays.asList("a ", "b"), TextFrame.splitKeepingSpaces("a  b"));
        assertEquals(Arrays.asList("a  ", "b"), TextFrame.splitKeepingSpaces("a   b"));
        assertEquals(Arrays.asList(" a", "b "), TextFrame.splitKeepingSpaces(" a b  "));
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextFrame(Arrays.asList(new Markup(font, font, font, font, font).paragraph("x `a  b` y z  w")))
                .setLocation(10f, 10f).setWidth(300f).drawOn(page);
        String content = TestSupport.content(page);
        assertTrue(content.contains(TestSupport.hex("a  b ")), content);
        assertTrue(content.contains(TestSupport.hex("y z w")), content);
    }

    @Test
    void anEmptyParagraphStartsWithNothing() {
        assertFalse(new Paragraph().startsWith("a"));
        assertFalse(new Paragraph().startsWith(""));
    }

    // A larger word lowers its row: when that takes the row past the height of
    // the frame, the word stays for the next frame, and the row is drawn without it.
    @Test
    void aLargerWordThatLowersARowOutOfTheFrameStaysForTheNextFrame() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        font.setSize(10f);
        Font big = TestSupport.helvetica(pdf);
        big.setSize(40f);
        Page page = new Page(pdf, Letter.PORTRAIT);
        Paragraph one = new Paragraph().add(new TextLine(font, "one"));
        Paragraph two = new Paragraph().add(new TextLine(font, "two"));
        new TextFrame(Arrays.asList(one, two)).setLocation(10f, 10f).setWidth(300f).drawOn(page);
        float height = two.getY2() - 10f + 1f;

        Paragraph first = new Paragraph().add(new TextLine(font, "one"));
        Paragraph second = new Paragraph().add(new TextLine(font, "two")).add(new TextLine(big, "BIG"));
        TextFrame frame = new TextFrame(Arrays.asList(first, second)).setLocation(10f, 10f).setWidth(300f)
                .setHeight(height);
        frame.drawOn(page);
        assertTrue(frame.getTextBottom() <= 10f + height, "the text ends at " + frame.getTextBottom());
        assertTrue(frame.hasMoreText(), "the frame took the larger word");
        frame.setLocation(10f, 100f).setHeight(100f);
        frame.drawOn(page);
        assertFalse(frame.hasMoreText(), "the next frame did not take the larger word");
    }

    // The matrix of SVG text keeps a small scale: hundredths made 0.075 come out
    // as 0.08, and 0.004 as nothing.
    @Test
    void svgTextKeepsTheScaleOfItsMatrix() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        page.drawSVGText(TestSupport.helvetica(pdf), 10f, Collections.singletonList(
                new SVGText.Piece("a", new float[] {0.075f, 0f, 0f, 0.004f, 1.5f, 2f})), 0);
        String content = page.buf.toString("ISO-8859-1");
        assertTrue(content.contains("0.075 0 0 0.004 1.5 2 Tm"), content);
    }

    // The size of SVG text keeps a small value: 0.125 came out as 0.13, and 0.004 as nothing.
    @Test
    void svgTextKeepsItsFontSize() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        page.drawSVGText(TestSupport.helvetica(pdf), 0.125f, Collections.singletonList(
                new SVGText.Piece("a", new float[] {1f, 0f, 0f, 1f, 0f, 0f})), 0);
        String content = page.buf.toString("ISO-8859-1");
        assertTrue(content.contains(" 0.125 Tf"), content);
    }

    // The baselines of the rows a frame draws, as its listener is told them
    private static List<Float> baselines(Float lineSpacing) throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Paragraph text = new Paragraph(new TextLine(font, "one two three four five six seven eight nine ten"));
        TextFrame frame = new TextFrame(Arrays.asList(text)).setLocation(10f, 10f).setWidth(60f);
        if (lineSpacing != null) {
            frame.setLineSpacing(lineSpacing);
        }
        List<Float> ys = new ArrayList<>();
        frame.setListener((line, x, y, source) -> {
            if (ys.isEmpty() || ys.get(ys.size() - 1) != y) {
                ys.add(y);
            }
        });
        frame.drawOn(new Page(pdf, Letter.PORTRAIT));
        return ys;
    }

    @Test
    void lineSpacingOfOneIsTheLayoutAsItWas() throws Exception {
        List<Float> before = baselines(null);
        assertTrue(before.size() >= 3, "rows: " + before);
        assertEquals(before, baselines(1f));
        assertEquals(before, baselines(Float.NaN));
    }

    // The line spacing spaces the rows, and the empty line between two
    // paragraphs is one line of the same spacing.
    @Test
    void lineSpacingSpacesTheRowsAndTheEmptyLine() throws Exception {
        List<Float> one = baselines(null);
        List<Float> two = baselines(2f);
        assertEquals(2f * (one.get(1) - one.get(0)), two.get(1) - two.get(0), TestSupport.DELTA);
        assertEquals(3f * (one.get(1) - one.get(0)), baselines(10f).get(1) - baselines(10f).get(0),
                TestSupport.DELTA);     // at most 3
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Paragraph first = new Paragraph(new TextLine(font, "one"));
        Paragraph second = new Paragraph(new TextLine(font, "two"));
        new TextFrame(Arrays.asList(first, second)).setLocation(10f, 10f).setWidth(300f).setLineSpacing(2f)
                .drawOn(new Page(pdf, Letter.PORTRAIT));
        assertEquals(2f * (two.get(1) - two.get(0)), second.getY1() - first.getY1(), TestSupport.DELTA);
    }

    @Test
    void theListenerIsToldOfEachPieceDrawnWithItsSourceAndNotOfMeasuring() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        TextLine plain = new TextLine(font, "Some words, ");
        TextLine bold = new TextLine(font, "then more words");
        Paragraph text = new Paragraph(plain);
        text.add(bold);
        TextFrame frame = new TextFrame(Arrays.asList(text)).setLocation(10f, 10f).setWidth(70f);
        Map<TextLine, StringBuilder> drawn = new HashMap<>();
        List<Float> xs = new ArrayList<>();
        frame.setListener((line, x, y, source) -> {
            drawn.computeIfAbsent(source, k -> new StringBuilder()).append(line.getText());
            xs.add(x);
        });
        frame.drawOn(null);
        assertTrue(drawn.isEmpty(), "told of measuring: " + drawn);
        frame.drawOn(new Page(pdf, Letter.PORTRAIT));
        // Each source's pieces, in order, are its words
        assertEquals("Somewords,", drawn.get(plain).toString().replace(" ", ""));
        assertEquals("thenmorewords", drawn.get(bold).toString().replace(" ", ""));
        assertEquals(10f, xs.get(0), TestSupport.DELTA);
    }

    // The pieces a frame of the width at x 10 tells its listener of, and
    // their baselines
    private static List<String> pieces(PDF pdf, List<Paragraph> paragraphs, float width, float lineSpacing,
            List<Float> ys) throws Exception {
        TextFrame frame = new TextFrame(paragraphs).setLocation(10f, 10f).setWidth(width)
                .setLineSpacing(lineSpacing);
        List<String> texts = new ArrayList<>();
        frame.setListener((line, x, y, source) -> {
            texts.add(line.getText());
            ys.add(y);
        });
        frame.drawOn(new Page(pdf, Letter.PORTRAIT));
        return texts;
    }

    // The empty rows of <br><br> are as far apart as the rows of text, with
    // the line spacing too.
    @Test
    void lineSpacingSpacesTheEmptyRowsOfLineBreaks() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Markup markup = new Markup(font, font, font, font, font);
        for (float spacing : new float[] {1f, 2f}) {
            List<Float> ys = new ArrayList<>();
            List<String> texts = pieces(pdf, Arrays.asList(markup.paragraph("one<br><br>two<br>three")), 300f, spacing,
                    ys);
            assertEquals(3, ys.size(), texts.toString());
            assertEquals(2f * (ys.get(2) - ys.get(1)), ys.get(1) - ys.get(0), TestSupport.DELTA,
                    "one to two at spacing " + spacing);
        }
    }

    // A word joined to a letter wider than the frame was drawn whole on the
    // letter's row, far past the right edge: room was kept for it, though it
    // was never measured. It goes on the next row, broken as it needs.
    @Test
    void aWordJoinedToALetterWiderThanTheFrameIsBrokenOnTheNextRows() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        for (String first : new String[] {"W", "i"}) {
            Paragraph paragraph = new Paragraph(new TextLine(font, first)).addJoined(new TextLine(font, "ords next"));
            List<String> texts = pieces(pdf, Arrays.asList(paragraph), 5f, 1f, new ArrayList<>());
            for (String text : texts) {
                String trimmed = text.trim();
                assertTrue(trimmed.codePointCount(0, trimmed.length()) <= 1,
                        first + ": a piece of more than one letter in a frame 5 wide: " + texts);
            }
        }
    }

    // A text line whose first word goes on the next row leaves an empty part
    // at the end of the row, which draws nothing, and the listener is not
    // told of it.
    @Test
    void theListenerIsNotToldOfAnEmptyPiece() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Paragraph paragraph = new Paragraph(new TextLine(font, "Some words "));
        paragraph.add(new TextLine(font, "boldly here"));
        List<String> texts = pieces(pdf, Arrays.asList(paragraph),
                font.stringWidth(font.getSize(), "Some words") + 1f, 1f, new ArrayList<>());
        assertFalse(texts.contains(""), "an empty piece in " + texts);
        assertEquals("Somewordsboldlyhere", String.join("", texts).replace(" ", ""));
    }

    // A letter with more combining marks than a row is measured in at once,
    // and wider than the frame, is drawn whole, with every mark, on a row of
    // its own.
    @Test
    void aLetterWithManyMarksWiderThanTheFrameKeepsThemAll() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        StringBuilder letter = new StringBuilder("W");
        for (int i = 0; i < 300; i++) {
            letter.append('\u0301');
        }
        List<String> texts = pieces(pdf, Arrays.asList(new Paragraph(new TextLine(font, letter + " end"))),
                5f, 1f, new ArrayList<>());
        assertEquals(letter + " ", texts.get(0));
        assertEquals(letter + " end ", String.join("", texts));
    }

    // skip goes past what fits as drawOn(page) does, drawing nothing: the
    // next drawOn goes on from the same place (5 December 2026, for columns
    // balanced).
    @Test
    void skipGoesOnAsDrawOnDoes() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        StringBuilder many = new StringBuilder();
        for (int i = 0; i < 12; i++) {
            many.append("Words of a column, a line of them, and more words after. ");
        }
        String words = many.toString();
        TextFrame drawn = new TextFrame(Arrays.asList(new Paragraph(new TextLine(font, words)),
                new Paragraph(new TextLine(font, words)))).setLocation(10f, 10f).setWidth(150f).setHeight(80f);
        TextFrame skipped = new TextFrame(Arrays.asList(new Paragraph(new TextLine(font, words)),
                new Paragraph(new TextLine(font, words)))).setLocation(10f, 10f).setWidth(150f).setHeight(80f);
        Page page = new Page(pdf, Letter.PORTRAIT);
        int columns = 0;
        while (drawn.hasMoreText()) {
            float[] a = drawn.drawOn(page);
            float[] b = skipped.skip();
            assertEquals(a[1], b[1], TestSupport.DELTA);
            assertEquals(drawn.getTextBottom(), skipped.getTextBottom(), TestSupport.DELTA);
            assertEquals(drawn.hasMoreText(), skipped.hasMoreText());
            columns++;
        }
        assertTrue(columns > 3, "the text in " + columns + " columns");
        // Measuring keeps the place; skipping does not
        TextFrame measured = new TextFrame(Arrays.asList(new Paragraph(new TextLine(font, "one two three"))))
                .setLocation(0f, 0f).setWidth(300f).setHeight(100f);
        measured.drawOn(null);
        assertTrue(measured.hasMoreText());
        measured.skip();
        assertFalse(measured.hasMoreText());
    }

    // Draws a paragraph of 10 pt text, one of the size, and one of 10 pt text
    // again, each one line, and returns their baselines.
    private static float[] threeRows(float size, Float gap) throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        String text = "The text of the paragraph, longer than the name";
        Paragraph name = new Paragraph(new TextLine(font, "Name").setFontSize(size));
        TextFrame frame = new TextFrame(Arrays.asList(new Paragraph(new TextLine(font, text).setFontSize(10f)),
                name, new Paragraph(new TextLine(font, text).setFontSize(10f))))
                .setLocation(10f, 10f).setWidth(400f);
        if (gap != null) {
            frame.setParagraphGap(gap);
        }
        List<float[]> rows = rowsOf(frame, new Page(pdf, Letter.PORTRAIT));
        assertEquals(3, rows.size());
        return new float[] {rows.get(0)[0], rows.get(1)[0], rows.get(2)[0]};
    }

    // A paragraph a little larger than the text, a name of 13 points among
    // paragraphs of 10, is on the next line but one, as a paragraph of the
    // text is: the empty lines above and below it take what it rises above the
    // text and reaches below it. Each such paragraph took two lines more, so a
    // notice of eight names ran past the bottom of the page (the benchmark of
    // 12 December 2026).
    @Test
    void aSlightlyLargerParagraphTakesNoMoreLines() throws Exception {
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        float step = font.getBodyHeight(10f) + font.getLineGap(10f);
        float[] rows = threeRows(13f, null);
        assertEquals(2f * step, rows[1] - rows[0], TestSupport.DELTA);
        assertEquals(2f * step, rows[2] - rows[1], TestSupport.DELTA);
    }

    // A heading much larger than the text still goes lower by whole lines, for
    // what it rises above the text past half the empty line, the rows on the
    // grid; the text after it is on the next line but one, the empty line
    // taking the little it reaches below the text.
    @Test
    void aMuchLargerParagraphTakesWholeLines() throws Exception {
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        float step = font.getBodyHeight(10f) + font.getLineGap(10f);
        float[] rows = threeRows(30f, null);
        assertEquals(4f * step, rows[1] - rows[0], TestSupport.DELTA);
        assertEquals(2f * step, rows[2] - rows[1], TestSupport.DELTA);
    }

    // setParagraphGap sets the space from the bottom of the text of a
    // paragraph to the top of the text of the next, off the grid.
    @Test
    void setParagraphGapIsTheSpaceBetweenTheParagraphs() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Paragraph first = new Paragraph(new TextLine(font, "one"));
        Paragraph second = new Paragraph(new TextLine(font, "two"));
        new TextFrame(Arrays.asList(first, second)).setLocation(10f, 10f).setWidth(300f).setParagraphGap(6f)
                .drawOn(new Page(pdf, Letter.PORTRAIT));
        assertEquals(6f, second.getY1() - first.getY2(), TestSupport.DELTA);

        // A larger paragraph goes lower by as much as it rises above the
        // text, not by whole lines
        float[] rows = threeRows(13f, 6f);
        float rise = font.getAscent(13f) - font.getAscent(10f);
        float deeper = font.getDescent(13f) - font.getDescent(10f);
        float apart = font.getDescent(10f) + 6f + font.getAscent(10f);
        assertEquals(apart + rise, rows[1] - rows[0], TestSupport.DELTA);
        assertEquals(apart + deeper, rows[2] - rows[1], TestSupport.DELTA);

        // A negative gap is taken as 0
        new TextFrame(Arrays.asList(first, second)).setLocation(10f, 10f).setWidth(300f).setParagraphGap(-5f)
                .drawOn(new Page(pdf, Letter.PORTRAIT));
        assertEquals(0f, second.getY1() - first.getY2(), TestSupport.DELTA);
    }

    // With setParagraphGap, the gap is from the text of the paragraphs, in
    // any font and size: a paragraph in a font taller or deeper than the main
    // text's, or smaller, is as far from its neighbors as the gap. It was
    // measured from the main text's ascent and descent, so a deeper font
    // overlapped the next paragraph at a gap of 0, and smaller text was
    // further away (the review of 12 December 2026).
    @Test
    void setParagraphGapIsFromTheTextInAnyFontAndSize() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font helvetica = TestSupport.helvetica(pdf);
        Font plex = new Font(pdf, TestSupport.open("resources/fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Font mono = new Font(pdf, TestSupport.open("resources/fonts/CascadiaMono/CascadiaMono-Regular.otf"));
        String text = "The main text of the frame, in Helvetica at 10 points, the most of its characters. ";
        for (float gap : new float[] {0f, 6f}) {
            List<Paragraph> paragraphs = Arrays.asList(
                    paragraph(helvetica, 10f, text + text + text), paragraph(plex, 10f, "Plex at 10"),
                    paragraph(helvetica, 8f, "Helvetica at 8"), paragraph(mono, 10f, "Cascadia Mono at 10"),
                    paragraph(plex, 7f, "Plex at 7"), paragraph(helvetica, 10f, text));
            new TextFrame(paragraphs).setLocation(10f, 10f).setWidth(300f).setParagraphGap(gap)
                    .drawOn(new Page(pdf, Letter.PORTRAIT));
            for (int i = 1; i < paragraphs.size(); i++) {
                assertEquals(gap, paragraphs.get(i).getY1() - paragraphs.get(i - 1).getY2(), TestSupport.DELTA,
                        "the gap above paragraph " + i);
            }
        }
    }

    private static Paragraph paragraph(Font font, float size, String text) {
        TextLine line = new TextLine(font, text);
        line.setFontSize(size);
        return new Paragraph(line);
    }
}
