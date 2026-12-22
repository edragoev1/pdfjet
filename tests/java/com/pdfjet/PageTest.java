/*
 * PageTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;

class PageTest {
    @AfterEach
    void forbidCoreFonts() {
        TestSupport.allowCoreFonts(false);
    }

    @Test
    void aNewPageTracksTheDefaultGraphicsState() throws Exception {
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        assertEquals(1f, page.getPenWidth(), 0f);
        TestSupport.assertRGB(0f, 0f, 0f, page.getPenColor());
        TestSupport.assertRGB(0f, 0f, 0f, page.getBrushColor());
    }

    @Test
    void cmykSettersWriteCmykAndTrackTheRgbOfTheStandard() throws Exception {
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        page.setPenColorCMYK(0f, 1f, 1f, 0f);
        page.setBrushColorCMYK(0f, 0f, 0f, 1f);
        assertEquals("0 1 1 0 K\n0 0 0 1 k\n", TestSupport.content(page));
        TestSupport.assertRGB(1f, 0f, 0f, page.getPenColor());
        TestSupport.assertRGB(0f, 0f, 0f, page.getBrushColor());
    }

    @Test
    void restoreGraphicsStateRestoresTheTrackedState() throws Exception {
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        page.setPenColor(0xFF0000);
        page.saveGraphicsState();
        page.setPenWidth(3f);
        page.setPenColor(0x00FF00);
        page.restoreGraphicsState();
        assertEquals(1f, page.getPenWidth(), 0f);
        TestSupport.assertRGB(1f, 0f, 0f, page.getPenColor());
        assertTrue(TestSupport.content(page).endsWith("q\n3 w\n0 1 0 RG\nQ\n"), TestSupport.content(page));
    }

    @Test
    void aColorOrPenWidthThatIsSetAlreadyIsNotWrittenAgain() throws Exception {
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        page.setBrushColor(Color.black);    // Written, as a new page has written no color
        page.setBrushColor(Color.black);
        page.setPenColor(Color.red);
        page.setPenColor(new float[] {1f, 0f, 0f});
        page.setPenWidth(0.5f);
        page.setDefaultPenWidth();          // 0.5, set already
        assertEquals("0 0 0 rg\n1 0 0 RG\n0.5 w\n", TestSupport.content(page));
    }

    @Test
    void qAndQKeepWhatTheContentHasWritten() throws Exception {
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        page.setBrushColor(Color.black);
        page.saveGraphicsState();
        page.setBrushColor(Color.blue);
        page.setBrushColor(Color.blue);
        page.restoreGraphicsState();
        page.setBrushColor(Color.black);    // Q restored black
        page.setBrushColor(Color.blue);
        assertEquals("0 0 0 rg\nq\n0 0 1 rg\nQ\n0 0 1 rg\n", TestSupport.content(page));
    }

    @Test
    void transformScalesTheHeightUntilTheStateIsRestored() throws Exception {
        // transform divides the height of the page by the vertical scale, so
        // the y coordinates that follow are measured in the space it made. A
        // restore has the height back, where every coordinate after it was
        // measured from the scaled height.
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        float[] values = new float[9];
        values[Page.MSCALE_X] = 2f;
        values[Page.MSCALE_Y] = 2f;
        page.moveTo(10f, 100f);
        page.saveGraphicsState();
        page.transform(values);
        page.moveTo(10f, 100f);
        page.restoreGraphicsState();
        page.moveTo(10f, 100f);
        assertEquals("10 692 m\nq\n2 0 0 2 0 0 cm\n10 296 m\nQ\n10 692 m\n",
                TestSupport.content(page));
    }

    @Test
    void anRgbColorAfterACmykColorIsWritten() throws Exception {
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        page.setBrushColor(Color.black);
        page.setBrushColorCMYK(0f, 0f, 0f, 1f);
        page.setBrushColor(Color.black);
        assertEquals("0 0 0 rg\n0 0 0 1 k\n0 0 0 rg\n", TestSupport.content(page));
    }

    @Test
    void theFontOfTheTextIsWrittenWhenItChanges() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(font, "a").setLocation(10f, 20f).drawOn(page);
        new TextLine(font, "b").setLocation(10f, 40f).drawOn(page);
        new TextLine(font, "c").setFontSize(14f).setLocation(10f, 60f).drawOn(page);
        page.saveGraphicsState();
        new TextLine(font, "d").setLocation(10f, 80f).drawOn(page);
        page.restoreGraphicsState();
        new TextLine(font, "e").setFontSize(14f).setLocation(10f, 100f).drawOn(page);
        String content = TestSupport.content(page);
        List<String> fonts = new ArrayList<String>();
        for (String line : content.split("\n")) {
            if (line.endsWith(" Tf")) {
                fonts.add(line.substring(line.indexOf(' ') + 1));
            }
        }
        assertEquals(Arrays.asList("12 Tf", "14 Tf", "12 Tf"), fonts, content);
    }

    @Test
    void fillRectWritesOneRectangleWithTheEdgesOfThePath() throws Exception {
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        page.fillRect(10f, 20f, 30f, 40f);
        assertEquals("10 732 30 40 re\nf\n", TestSupport.content(page));

        // A path wrote the top edge at 792 and the bottom one at 791.99, where
        // rounding the height alone would make it 0.
        page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        page.fillRect(0f, 0.004f, 1f, 0.004f);
        assertEquals("0 791.99 1 0.01 re\nf\n", TestSupport.content(page));

        // Far outside the page the rectangle is still a path.
        page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        page.fillRect(200000f, 0f, 10f, 10f);
        assertEquals("200000 792 m\n200010 792 l\n200010 782 l\n200000 782 l\nf\n", TestSupport.content(page));
    }

    @Test
    void gettersReturnCopies() throws Exception {
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        page.getPenColor()[0] = 1f;
        page.getBrushColor()[0] = 1f;
        TestSupport.assertRGB(0f, 0f, 0f, page.getPenColor());
        TestSupport.assertRGB(0f, 0f, 0f, page.getBrushColor());
        page.drawLine(0f, 0f, 10f, 10f);
        page.getContent()[0] = 'X';
        assertTrue(TestSupport.content(page).charAt(0) != 'X');
    }

    @Test
    void appendWritesStringsInUtf8AndIntegersAndNumbersInDecimal() throws Exception {
        StringBuilder euros = new StringBuilder();
        for (int i = 0; i < 256; i++) {
            euros.append('€');
        }
        StringBuilder digits = new StringBuilder();     // Longer than the page's first buffer
        for (int i = 0; i < 1000; i++) {
            digits.append("0123456789");
        }
        digits.append('é');
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        page.append("BT é≠😀 ");
        page.append(-2147483648);
        page.append(' ');
        page.append(2147483647);
        page.append(' ');
        page.append(-8388607.5f);
        page.append(' ');
        page.append(0.125f);
        page.append(' ');
        page.append(euros.toString());
        page.append(' ');
        page.append(digits.toString());
        String expected = "BT é≠😀 -2147483648 2147483647 -8388607.5 0.13 " + euros + " " + digits;
        assertArrayEquals(expected.getBytes(StandardCharsets.UTF_8), page.getContent());
    }

    @Test
    void drawLineWritesAStrokedPathWithTheYFlipped() throws Exception {
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        page.drawLine(10f, 20f, 30f, 40f);
        String content = TestSupport.content(page);
        assertTrue(content.contains("10 772 m\n30 752 l\nS\n"), content);
    }

    @Test
    void aGoToLinkPointsAtItsDestinationOnAnotherPage() throws Exception {
        java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Font font = TestSupport.helvetica(pdf);
        Page page1 = new Page(pdf, Letter.PORTRAIT);
        new TextLine(font, "Go").setGoToAction("there").setLocation(50f, 50f).drawOn(page1);
        new Rect(10f, 10f, 20f, 20f).setGoToAction("there").drawOn(page1);
        Page page2 = new Page(pdf, Letter.PORTRAIT);
        page2.addDestination("there", 30f, 100f);
        pdf.complete();
        String file = TestSupport.latin1(bos.toByteArray());
        // The text and the rect link to the destination, 100 points down page 2
        assertEquals(2, file.split("/Dest \\[").length - 1, file);
        assertEquals(2, file.split("/XYZ 30 692 0\\]").length - 1, file);
        assertEquals(2, file.split("/Subtype /Link").length - 1, file);
    }

    @Test
    void aTextLineAddsItsDestinationWhenItIsDrawn() throws Exception {
        java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Font font = TestSupport.helvetica(pdf);
        Page page1 = new Page(pdf, Letter.PORTRAIT);
        new TextLine(font, "Go").setGoToAction("there").setLocation(50f, 50f).drawOn(page1);
        Page page2 = new Page(pdf, Letter.PORTRAIT);
        TextLine target = new TextLine(font, "There").setDestination("there");
        target.setLocation(30f, 100f + font.getSize());
        target.drawOn(page2);
        pdf.complete();
        String file = TestSupport.latin1(bos.toByteArray());
        // The destination is at the left edge of page 2, a font size above the baseline.
        assertEquals("there", target.getDestination());
        assertEquals(1, file.split("/Dest \\[").length - 1, file);
        assertEquals(1, file.split("/XYZ 0 692 0\\]").length - 1, file);
    }

    @Test
    void positiveAnglesTurnClockwise() throws Exception {
        java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Font font = TestSupport.helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        // y grows downward, so text turned a quarter clockwise runs down the page
        // and text turned a quarter counterclockwise runs up from its location.
        float[] down = new TextLine(font, "Down").setTextRotation(90).setLocation(100f, 100f).drawOn(page);
        float[] up = new TextLine(font, "Up").setTextRotation(-90).setLocation(300f, 100f).drawOn(page);
        assertTrue(down[1] > 100f + font.stringWidth("Down") / 2f, "down " + down[1]);
        assertEquals(100f, up[1], 0.01f);
        page.setRotation(90);
        pdf.complete();
        String file = TestSupport.latin1(bos.toByteArray());
        assertTrue(file.contains("/Rotate 90"), "no /Rotate 90");
    }

    @Test
    void aPathWithFewerThanTwoPointsPaintsNothing() throws Exception {
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        List<Point> path = new ArrayList<Point>();
        page.drawPath(path, PathOperator.STROKE);
        path.add(new Point(10f, 10f));
        page.drawPath(path, PathOperator.STROKE);
        assertEquals("", TestSupport.content(page));
    }

    @Test
    void theShapesAreDrawnOrFilled() throws Exception {
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        page.drawCircle(50f, 50f, 10f);
        page.fillCircle(50f, 50f, 10f);
        page.drawRoundedRect(10f, 10f, 100f, 50f, 5f, 5f);
        page.fillRoundedRect(10f, 10f, 100f, 50f, 5f, 5f);
        // A drawn shape is stroked with S, and a filled one filled with f.
        List<String> painted = new ArrayList<String>();
        for (String token : TestSupport.content(page).split("\\s+")) {
            if (token.equals("S") || token.equals("f")) {
                painted.add(token);
            }
        }
        assertEquals(Arrays.asList("S", "f", "S", "f"), painted);
    }

    @Test
    void aRadioButtonFontSizeLeavesTheFontAlone() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        new RadioButton(font, "Yes").setLocation(50f, 50f).setFontSize(20f).drawOn(page);
        assertEquals(12f, font.getSize(), 0f);
        assertTrue(TestSupport.content(page).contains(" 20 Tf\n"), TestSupport.content(page));
    }

    @Test
    void importedContentIsSeparatedFromTheOperatorAfterIt() throws Exception {
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        page.drawContents("BT ET".getBytes("ISO-8859-1"), 100f, 0f, 0f, 1f, 1f);
        assertTrue(TestSupport.content(page).contains("BT ET\nQ\n"), TestSupport.content(page));
    }
    @Test
    void beginStructElementGroupsWhatIsDrawnIntoAList() throws Exception {
        TestSupport.allowCoreFonts(true); // What the document tags, in a core font
        // The items of a list are drawn one at a time, so nothing but the page
        // can hold them together: L for the list, LI for each item, and Lbl
        // and LBody for the label and the body of the item.
        java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.setTitle("Title");
        Font font = TestSupport.helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        page.beginStructElement(StructElem.L);
        String[] items = {"one", "two"};
        for (int i = 0; i < items.length; i++) {
            page.beginStructElement(StructElem.LI);
            new TextLine(font, (i + 1) + ".").setStructureType(StructElem.LBL)
                    .setLocation(50f, 50f + 20f*i).drawOn(page);
            page.beginStructElement(StructElem.LBODY);
            new TextLine(font, items[i]).setLocation(70f, 50f + 20f*i).drawOn(page);
            page.endStructElement();
            page.endStructElement();
        }
        page.endStructElement();
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        assertEquals(1, raw.split("/S /L\n", -1).length - 1, raw);
        assertEquals(2, raw.split("/S /LI\n", -1).length - 1, raw);
        assertEquals(2, raw.split("/S /Lbl\n", -1).length - 1, raw);
        assertEquals(2, raw.split("/S /LBody\n", -1).length - 1, raw);
    }

    @Test
    void endStructElementWithoutABeginIsRefused() throws Exception {
        PDF pdf = new PDF(new java.io.ByteArrayOutputStream(), Compliance.PDF_UA_1).setTitle("Test");
        pdf.setTitle("Title");
        final Page page = new Page(pdf, Letter.PORTRAIT);
        Exception e = assertThrows(IllegalStateException.class,
                () -> page.endStructElement());
        assertEquals("endStructElement was called without a matching beginStructElement.",
                e.getMessage());
    }

    @Test
    void drawStringWithDxPlacesEachCharacterOnItsOwn() throws Exception {
        // It writes no Tc: each character is a text of its own, dx after the last.
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        page.drawString(TestSupport.helvetica(pdf), 12f, "ABC", 100f, 200f, 30f);
        String content = TestSupport.content(page);
        assertArrayEquals(new float[] {100f, 592f}, TestSupport.positionOf(content, "A"));
        assertArrayEquals(new float[] {130f, 592f}, TestSupport.positionOf(content, "B"));
        assertArrayEquals(new float[] {160f, 592f}, TestSupport.positionOf(content, "C"));
        assertTrue(!content.contains(" Tc\n"), content);
    }

    @Test
    void drawXMarkStrokesTwoCrossingLines() throws Exception {
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        CheckBox.drawXMark(page, 10f, 20f, 5f);
        assertEquals("0 0 1 RG\n1 w\n10 772 m\n15 767 l\n10 767 m\n15 772 l\nS\n", TestSupport.content(page));
    }

}
