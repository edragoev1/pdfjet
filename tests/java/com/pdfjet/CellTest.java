/*
 * CellTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.pdfjet.barcodes.Barcode;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.junit.jupiter.api.Test;

class CellTest {
    // A drawable that is 30 wide and 20 high, and remembers where it was
    // placed and how many times it was drawn.
    private static final class Box implements Drawable {
        float x;
        float y;
        float[] drawn;  // Where it was drawn last
        int draws;

        @Override
        public float[] drawOn(Page page) {
            if (page != null) {
                draws++;
                drawn = new float[] {x, y};
            }
            return new float[] {x + 30f, y + 20f};
        }

        @Override
        public Drawable setLocation(float x, float y) {
            this.x = x;
            this.y = y;
            return this;
        }
    }

    @Test
    void theLastContentSetterWins() throws Exception {
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        Cell cell = new Cell(font, "text");
        Barcode barcode = new Barcode(Barcode.CODE_128, "x");
        cell.setTextBlock(new TextBlock(font, "block")).setBarcode(barcode);
        assertNull(cell.getTextBlock());
        assertSame(barcode, cell.getBarcode());
        assertSame(barcode, cell.getDrawable());
        Box box = new Box();
        cell.setDrawable(box);
        assertNull(cell.getBarcode());
        assertNull(cell.getImage());
        assertNull(cell.getTextColumn());
        assertSame(box, cell.getDrawable());
        assertNull(cell.getText());
    }

    @Test
    void anyDrawableIsMeasuredAndAlignedInTheCell() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Box box = new Box();
        box.setLocation(7f, 8f);
        Cell cell = new Cell(TestSupport.helvetica(pdf)).setDrawable(box);
        assertEquals(24f, cell.getHeight(100f), TestSupport.DELTA);   // 20 and the paddings of 2
        Page page = new Page(pdf, Letter.PORTRAIT);
        cell.drawOn(page, 10f, 50f, 100f, 24f);
        TestSupport.assertXY(12f, 52f, box.drawn);
        cell.setTextAlignment(Alignment.CENTER).drawOn(page, 10f, 50f, 100f, 24f);
        TestSupport.assertXY(45f, 52f, box.drawn);
        cell.setTextAlignment(Alignment.RIGHT).drawOn(page, 10f, 50f, 100f, 24f);
        TestSupport.assertXY(78f, 52f, box.drawn);
        // Drawn, the caller's drawable is where the caller put it (review of
        // 12 October 2026, R22)
        TestSupport.assertXY(7f, 8f, new float[] {box.x, box.y});
        assertEquals(3, box.draws);
    }

    @Test
    void textSetAfterTheDrawableIsDrawnAndMeasuredInstead() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Box box = new Box();
        Cell cell = new Cell(TestSupport.helvetica(pdf)).setDrawable(box);
        cell.setText("x");
        assertEquals(17.872f, cell.getHeight(100f), TestSupport.DELTA);
        cell.drawOn(new Page(pdf, Letter.PORTRAIT), 10f, 50f, 100f, 24f);
        assertEquals(0, box.draws);
        assertSame(box, cell.getDrawable());
    }

    @Test
    void aTableFitsItsColumnsToAnyDrawable() throws Exception {
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font, "a"))));
        data.add(new ArrayList<Cell>(Arrays.asList(new Cell(font).setDrawable(new Box()))));
        Table table = new Table().setTableData(data, 1).autoAdjustColumnWidths();
        assertEquals(34f, table.getColumnWidth(0), TestSupport.DELTA);
    }

    @Test
    void aCellWithoutTextHasNoHeight() throws Exception {
        assertEquals(0f, new Cell(TestSupport.helvetica(TestSupport.newPDF())).getHeight(100f), 0f);
    }

    @Test
    void emptyTextIsOneLineTallWithThePaddings() throws Exception {
        Cell cell = new Cell(TestSupport.helvetica(TestSupport.newPDF()), "");
        assertEquals(2f, cell.getTopPadding(), 0f);
        assertEquals(2f, cell.getBottomPadding(), 0f);
        assertEquals(17.872f, cell.getHeight(100f), TestSupport.DELTA);
    }

    @Test
    void theFourPaddingsAreKeptApart() throws Exception {
        Cell cell = new Cell(TestSupport.helvetica(TestSupport.newPDF()), "x");
        cell.setTopPadding(2f).setBottomPadding(3.5f).setLeftPadding(1.25f).setRightPadding(0f);
        assertEquals(2f, cell.getTopPadding(), 0f);
        assertEquals(3.5f, cell.getBottomPadding(), 0f);
        assertEquals(1.25f, cell.getLeftPadding(), 0f);
        assertEquals(0f, cell.getRightPadding(), 0f);
    }

    @Test
    void aPaddingIsKeptToTheNearestQuarterBetween0And63_75() throws Exception {
        Cell cell = new Cell(TestSupport.helvetica(TestSupport.newPDF()), "x");
        float[][] cases = {
            {2.1f, 2f}, {2.13f, 2.25f}, {2.125f, 2.25f}, {63.75f, 63.75f}, {100f, 63.75f}, {-5f, 0f},
            {Float.NaN, 0f}, {Float.POSITIVE_INFINITY, 63.75f}, {Float.NEGATIVE_INFINITY, 0f}, {1e10f, 63.75f},
        };
        for (float[] c : cases) {
            cell.setTopPadding(c[0]);
            assertEquals(c[1], cell.getTopPadding(), 0f, String.valueOf(c[0]));
        }
    }

    @Test
    void theCellFontSizeSetsTheHeight() throws Exception {
        Cell cell = new Cell(TestSupport.helvetica(TestSupport.newPDF()), "x");
        cell.setFontSize(24f);
        assertEquals(31.744f, cell.getHeight(100f), TestSupport.DELTA);
    }

    @Test
    void settingATextBlockClearsTheText() throws Exception {
        Font font = TestSupport.helvetica(TestSupport.newPDF());
        Cell withBlock = new Cell(font, "text");
        withBlock.setTextBlock(new TextBlock(font, "block"));
        assertNull(withBlock.getText());
    }

    @Test
    void aNewCellHasTopAndLeftBordersAndSpansOneColumn() throws Exception {
        // A table adds the right border of its last column and the bottom border of its last row.
        Cell cell = new Cell(TestSupport.helvetica(TestSupport.newPDF()), "x");
        assertTrue(cell.getBorder(Border.TOP));
        assertTrue(cell.getBorder(Border.LEFT));
        assertFalse(cell.getBorder(Border.RIGHT));
        assertFalse(cell.getBorder(Border.BOTTOM));
        assertEquals(1, cell.getColSpan());
    }

    @Test
    void setBorderChangesOneBorderAndKeepsTheColumnSpan() throws Exception {
        Cell cell = new Cell(TestSupport.helvetica(TestSupport.newPDF()), "x");
        cell.setColSpan(3);
        cell.setBorder(Border.TOP, false).setBorder(Border.BOTTOM, true);
        assertFalse(cell.getBorder(Border.TOP));
        assertTrue(cell.getBorder(Border.LEFT));
        assertTrue(cell.getBorder(Border.BOTTOM));
        assertEquals(3, cell.getColSpan());
        cell.setBorders(false);
        assertFalse(cell.getBorder(Border.LEFT) || cell.getBorder(Border.BOTTOM));
        assertEquals(3, cell.getColSpan());
    }

    @Test
    void transparentLeavesTheTextColorUnchanged() throws Exception {
        Cell cell = new Cell(TestSupport.helvetica(TestSupport.newPDF()), "x");
        cell.setTextColor(Color.blue).setTextColor(Color.transparent);
        TestSupport.assertRGB(0f, 0f, 1f, cell.getTextColor());
    }

    @Test
    void colorsAreKeptToTheNearestOf256Steps() throws Exception {
        Cell cell = new Cell(TestSupport.helvetica(TestSupport.newPDF()), "x");
        TestSupport.assertRGB(0f, 0f, 0f, cell.getTextColor());         // black by default
        assertNull(cell.getBackgroundColor());
        assertNull(cell.getBorderColor());
        cell.setTextColor(new float[] {0.5f, 0.25f, 1f});
        TestSupport.assertRGB(128 / 255f, 64 / 255f, 1f, cell.getTextColor());
        cell.setBackgroundColor(new float[] {-1f, 2f, 0.1f});           // kept between 0 and 1
        TestSupport.assertRGB(0f, 1f, 26 / 255f, cell.getBackgroundColor());
        cell.setBorderColor(0x336699);
        TestSupport.assertRGB(0x33 / 255f, 0x66 / 255f, 0x99 / 255f, cell.getBorderColor());
        cell.setBackgroundColor(Color.transparent);
        assertNull(cell.getBackgroundColor());
        cell.setBorderColor((float[]) null);
        assertNull(cell.getBorderColor());
    }

    @Test
    void theUnderlineAndTheStrikeoutAreDrawnInTheTextColor() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        Cell cell = new Cell(TestSupport.helvetica(pdf), "Text");
        cell.setTextColor(Color.red).setBorderColor(Color.blue).setBorderWidth(2f)
                .setBackgroundColor(Color.yellow).setUnderline(true).setStrikeout(true);
        cell.drawOn(page, 10f, 50f, 100f, 20f);
        String content = TestSupport.content(page);
        // The text, the underline and the strikeout are red; only the borders are blue.
        assertTrue(content.indexOf("1 0 0 RG") < content.indexOf("0 0 1 RG"));
        assertEquals(1, content.split("0 0 1 RG", -1).length - 1);
        // Each border starts half the pen width back, so that the corners close.
        assertTrue(content.contains("9 742 m"));
    }

    @Test
    void theBordersOfACellAreOnePathAndNoBorderWritesNothing() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        new Cell(font, "x").drawOn(page, 10f, 50f, 100f, 20f);   // the top and left borders
        String content = TestSupport.content(page);
        assertEquals(2, content.split(" m\n", -1).length - 1);  // two subpaths
        assertEquals(1, content.split("\nS\n", -1).length - 1);  // stroked once
        Page bare = new Page(pdf, Letter.PORTRAIT);
        new Cell(font, "x").setBorders(false).drawOn(bare, 10f, 50f, 100f, 20f);
        assertFalse(TestSupport.content(bare).contains("S"));    // no path, no pen width
        assertFalse(TestSupport.content(bare).contains(" w"));
    }

    @Test
    void transparentLeavesTheBordersTheColorOfThePen() throws Exception {
        Cell cell = new Cell(TestSupport.helvetica(TestSupport.newPDF()), "x");
        cell.setBorderColor(Color.blue).setBorderColor(Color.transparent);
        assertNull(cell.getBorderColor());
    }

    @Test
    void aNullTextColorLeavesTheTextColorUnchanged() throws Exception {
        Cell cell = new Cell(TestSupport.helvetica(TestSupport.newPDF()), "x");
        cell.setTextColor(Color.blue).setTextColor((float[]) null);
        TestSupport.assertRGB(0f, 0f, 1f, cell.getTextColor());
    }

    @Test
    void setFontChangesTheFallbackFontUnlessAnotherWasSet() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font helvetica = TestSupport.helvetica(pdf);
        Font courier = new Font(pdf, CoreFont.COURIER);
        Cell cell = new Cell(helvetica, "x").setFont(courier);
        assertSame(courier, cell.getFallbackFont());
        cell.setFallbackFont(helvetica).setFont(new Font(pdf, CoreFont.TIMES_ROMAN));
        assertSame(helvetica, cell.getFallbackFont());
    }

    // An image or a barcode in a table cell is where the caller put it after
    // the table is drawn, as a text block is: one at 7, 8 was left at 202,
    // 319.9 (review of 12 October 2026, R22).
    @Test
    void aDrawableOfACellStaysWhereTheCallerPutIt() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Image image = new Image(pdf, TestSupport.open("tests/data/PngSuite/BASN2C08.PNG"));
        image.setLocation(7f, 8f);
        Barcode barcode = new Barcode(Barcode.CODE_128, "12345");
        barcode.setLocation(7f, 8f);
        float[][] before = {image.drawOn(null), barcode.drawOn(null)};
        Table table = new Table();
        table.setTableData(Arrays.asList(Arrays.asList(new Cell(font).setImage(image), new Cell(font).setBarcode(
                barcode))), 0);
        table.setLocation(200f, 300f);
        table.drawOn(new Page(pdf, Letter.PORTRAIT));
        TestSupport.assertXY(before[0][0], before[0][1], image.drawOn(null));
        TestSupport.assertXY(before[1][0], before[1][1], barcode.drawOn(null));
    }

    // An image is put back exactly, not as its corner less its size in float
    // arithmetic, which brought 7.13 back as 7.130005.
    @Test
    void aBarcodeOfACellIsPutBackExactly() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Barcode barcode = new Barcode(Barcode.CODE_128, "x");
        barcode.setLocation(7.13f, 8.29f);
        Cell cell = new Cell(font).setBarcode(barcode);
        cell.setTextAlignment(Alignment.RIGHT);
        Table table = new Table();
        table.setTableData(Arrays.asList(Arrays.asList(cell)), 0);
        table.setLocation(200f, 300f);
        table.drawOn(new Page(pdf, Letter.PORTRAIT));
        assertEquals(7.13f, barcode.getLocation()[0]);
        assertEquals(8.29f, barcode.getLocation()[1]);
    }

    @Test
    void anImageOfACellIsPutBackExactly() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = TestSupport.helvetica(pdf);
        Image image = new Image(pdf, TestSupport.open("tests/data/PngSuite/BASN2C08.PNG"));
        image.setLocation(7.13f, 8.29f);
        Cell cell = new Cell(font).setImage(image);
        cell.setTextAlignment(Alignment.RIGHT);
        Table table = new Table();
        table.setTableData(Arrays.asList(Arrays.asList(cell)), 0);
        table.setLocation(200f, 300f);
        table.drawOn(new Page(pdf, Letter.PORTRAIT));
        assertEquals(7.13f, image.x);
        assertEquals(8.29f, image.y);
    }

    // Text at the bottom of a cell is over the padding, descent and all: in a cell
    // as tall as its line it is where text at the top is (the review of 30 October
    // 2026, E5).
    private static String drawnAt(Alignment valign) throws Exception {
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        data.add(new ArrayList<Cell>(Arrays.asList(
                new Cell(TestSupport.helvetica(pdf), "gyp").setVerticalAlignment(valign))));
        Table table = new Table().setTableData(data, 0);
        table.setLocation(50f, 50f);
        table.drawOn(page);
        return TestSupport.content(page);
    }

    @Test
    void bottomAlignedTextIsOverThePadding() throws Exception {
        assertEquals(drawnAt(Alignment.TOP), drawnAt(Alignment.BOTTOM));
    }
}
