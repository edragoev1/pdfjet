/*
 * CoreFontFilesTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.util.Arrays;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import org.junit.jupiter.api.Test;

class CoreFontFilesTest {
    // The twelve standard fonts of text, CoreFont.COURIER to TIMES_BOLD_ITALIC,
    // with the font each is drawn in.
    private static final String[] NAMES = {
        "Cousine-Regular", "Cousine-Bold", "Cousine-Italic", "Cousine-BoldItalic",
        "Arimo-Regular", "Arimo-Bold", "Arimo-Italic", "Arimo-BoldItalic",
        "Tinos-Regular", "Tinos-Bold", "Tinos-Italic", "Tinos-BoldItalic",
    };
    // The sum of the widths of the characters U+0020 to U+007E in each
    // standard font, from its Adobe Font Metrics file.
    private static final float[] WIDTHS = {
        57000f, 57000f, 57000f, 57000f, 50058f, 52367f, 50058f, 52367f, 48458f, 50845f, 47816f, 48863f,
    };

    private static int count(String text, String part) {
        return text.split(java.util.regex.Pattern.quote(part), -1).length - 1;
    }

    @Test
    void areDrawnInEmbeddedFontsAsWide() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_A_3A_UA_1).setTitle("Test");
        pdf.objectStreamsOff = true;
        Page page = new Page(pdf, Letter.PORTRAIT);
        StringBuilder ascii = new StringBuilder();
        for (char c = ' '; c <= '~'; c++) {
            ascii.append(c);
        }
        for (int i = 0; i < NAMES.length; i++) {
            CoreFont coreFont = new CoreFont(i + 1);
            Font font = new Font(pdf, i + 1);
            assertEquals(NAMES[i], font.getName(), coreFont.name);
            // Each width is rounded to its own units per em, 1000 and 2048
            assertEquals(WIDTHS[i], font.stringWidth(1000f, ascii.toString()), 10f, coreFont.name + ": the width");
            // The measures up and down are those of the standard font exactly
            assertEquals(coreFont.bBoxURy, font.getAscent(1000f), 0f, coreFont.name + ": the ascent");
            assertEquals(-coreFont.bBoxLLy, font.getDescent(1000f), 0f, coreFont.name + ": the descent");
            assertEquals(0f, font.getLineGap(1000f), 0f, coreFont.name + ": the line gap");
            assertEquals(coreFont.underlineThickness, font.getUnderlineThickness(1000f), 0f,
                    coreFont.name + ": the underline");
            new TextLine(font, "Hamburg").setLocation(50f, 50f + 20f * i).drawOn(page);
        }
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        assertEquals(12, count(raw, "/Subtype /CIDFontType0C"), "the fonts embedded");
        assertFalse(raw.contains("/Type1\n"), "a font is not embedded");
    }

    // A program that makes a font for each text has one font in its PDF, and
    // each of the fonts keeps its own size, kerning and ligatures.
    @Test
    void ofOneNameAreOneFontOfThePDF() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.objectStreamsOff = true;
        Page page = new Page(pdf, Letter.PORTRAIT);
        Font first = TestSupport.helvetica(pdf).setSize(20f).setKernPairs(true).setLigatures(true);
        for (int i = 0; i < 30; i++) {
            Font font = TestSupport.helvetica(pdf);
            assertEquals(12f, font.getSize(), 0f);
            assertFalse(font.kernPairs || font.ligaturesOn, "the kerning or the ligatures of the first font");
            assertEquals(first.objNumber, font.objNumber);
            new TextLine(font, String.valueOf((char) ('A' + i % 26))).setLocation(50f, 50f + 20f * i).drawOn(page);
        }
        assertEquals(20f, first.getSize(), 0f);
        assertTrue(first.kernPairs && first.ligaturesOn, "the first font was changed");
        pdf.complete();
        assertEquals(1, count(TestSupport.latin1(bos.toByteArray()), "/Subtype /CIDFontType0C"));
    }

    // A second font of a standard font has every field of the first but those
    // that are each font's own: a field added to Font later is copied too.
    @Test
    void aSecondFontHasEveryFieldOfTheFirst() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font first = TestSupport.helvetica(pdf);
        Font second = TestSupport.helvetica(pdf);
        for (Field field : Font.class.getDeclaredFields()) {
            if (Modifier.isStatic(field.getModifiers()) || field.isSynthetic()) {
                continue;
            }
            field.setAccessible(true);
            Object a = field.get(first);
            Object b = field.get(second);
            if (a instanceof int[]) {
                assertTrue(Arrays.equals((int[]) a, (int[]) b), field.getName());
            } else if (a instanceof boolean[]) {
                assertTrue(Arrays.equals((boolean[]) a, (boolean[]) b), field.getName());
            } else {
                assertEquals(a, b, field.getName());
            }
        }
    }

    // Each page of an existing PDF that Helvetica is added to has it, embedded
    // once, with the glyphs of the text of all the pages.
    @Test
    void addedToThePagesOfAnExistingPDFIsEmbeddedOnce() throws Exception {
        ByteArrayOutputStream old = new ByteArrayOutputStream();
        PDF oldPDF = new PDF(old);
        for (int i = 0; i < 3; i++) {
            Page page = new Page(oldPDF, Letter.PORTRAIT);
            new TextLine(TestSupport.plexSans(oldPDF), "Old").setLocation(50f, 50f).drawOn(page);
        }
        oldPDF.complete();

        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        List<PDFobj> objects = TestSupport.read(old.toByteArray());
        List<PDFobj> pages = pdf.getPageObjects(objects);
        assertEquals(3, pages.size());
        Set<Integer> numbers = new HashSet<Integer>();
        for (int i = 0; i < pages.size(); i++) {
            Page page = new Page(pdf, pages.get(i));
            Font font = page.addResource(CoreFont.HELVETICA, objects);
            numbers.add(font.objNumber);
            new TextLine(font, "New " + (i + 1)).setLocation(50f, 90f).drawOn(page);
            page.complete(objects);
        }
        assertEquals(1, numbers.size());
        pdf.addObjects(objects);
        pdf.complete();

        int fonts = 0;
        for (PDFobj obj : TestSupport.read(bos.toByteArray())) {
            if (obj.getValue("/Type").equals("/Font") && obj.getValue("/Subtype").equals("/Type0")
                    && obj.getValue("/BaseFont").endsWith("+Arimo-Regular")) {
                fonts++;
            }
        }
        assertEquals(1, fonts, "the fonts of Helvetica");
    }

    // A page that has another font of the name gets the font by a free one.
    @Test
    void addedToAPageThatHasOneOfItsName() throws Exception {
        for (int coreFont : new int[] {CoreFont.HELVETICA, CoreFont.SYMBOL}) {
            String id = coreFont == CoreFont.HELVETICA ? "HELVETICA" : "SYMBOL";
            for (boolean indirect : new boolean[] {false, true}) {
                ByteArrayOutputStream old = new ByteArrayOutputStream();
                PDF oldPDF = new PDF(old);
                new Page(oldPDF, Letter.PORTRAIT);
                oldPDF.complete();
                List<PDFobj> objects = TestSupport.read(old.toByteArray());
                PDF pdf = new PDF(new ByteArrayOutputStream());
                PDFobj pageObj = pdf.getPageObjects(objects).get(0);
                PDFobj fonts = new PDFobj();
                fonts.dict.addAll(Arrays.asList("<<", "/" + id, "1", "0", "R", ">>"));
                fonts.number = objects.size() + 1;
                objects.add(fonts);
                int i = pageObj.dict.indexOf("/Resources");
                if (i != -1) {
                    int end = pageObj.dict.indexOf(">>");
                    pageObj.dict.subList(i, end + 1).clear();
                }
                List<String> entry = indirect
                        ? Arrays.asList("/Resources", "<<", "/Font", String.valueOf(fonts.number), "0", "R", ">>")
                        : Arrays.asList("/Resources", "<<", "/Font", "<<", "/" + id, "1", "0", "R", ">>", ">>");
                pageObj.dict.addAll(pageObj.dict.indexOf("<<") + 1, entry);

                Page page = new Page(pdf, pageObj);
                Font font = page.addResource(coreFont, objects);
                page.addResource(font, objects);
                assertEquals(id + "_2", font.fontID);
                String dict = String.join(" ", indirect ? fonts.dict : pageObj.dict);
                assertEquals(1, count(dict, "/" + id + "_2 " + font.objNumber + " 0 R"), dict);
                assertEquals(1, count(dict, "/" + id + " 1 0 R"), dict);
                // The font again is the same font, with the same name
                Font again = page.addResource(coreFont, objects);
                assertEquals(id + "_2", again.fontID);
            }
        }
    }

    // Symbol and ZapfDingbats are drawn in the fonts of PDFjetSymbols: the codes a
    // text of them is written in give the glyphs of the characters, as wide as in
    // the Adobe Font Metrics files, and so do the characters, and both copy as them.
    @Test
    void symbolAndZapfDingbatsAreDrawnInEmbeddedFonts() throws Exception {
        String[][] texts = {
            // The font, the text and its characters: × ÷ ¬ are codes of other characters
            {"PDFjetSymbols-Regular", "abc \u00b4\u00b8\u00d7\u00d8\u00ad\u00e5", "αβχ ×÷⋅¬↑∑"},
            {"PDFjetSymbols-Regular", "αβχ ⋅↑∑", "αβχ ⋅↑∑"},
            {"PDFjetSymbols-Dingbats", "34 \u0080\u00ad\u00ac\u00fe", "✓✔ ❨②①➾"},
            {"PDFjetSymbols-Dingbats", "✓✔ ❨②①➾", "✓✔ ❨②①➾"},
        };
        float[] widths = {
            631 + 549 + 549 + 250 + 549 + 549 + 250 + 713 + 603 + 713,
            631 + 549 + 549 + 250 + 250 + 603 + 713,
            755 + 846 + 278 + 390 + 788 + 788 + 918,
            755 + 846 + 278 + 390 + 788 + 788 + 918,
        };
        for (int i = 0; i < texts.length; i++) {
            String text = texts[i][1];
            CoreFont coreFont = new CoreFont((i < 2) ? CoreFont.SYMBOL : CoreFont.ZAPF_DINGBATS);
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            PDF pdf = new PDF(bos, Compliance.PDF_A_3A_UA_1).setTitle("Test");
            pdf.objectStreamsOff = true;
            Font font = new Font(pdf, (i < 2) ? CoreFont.SYMBOL : CoreFont.ZAPF_DINGBATS);
            assertEquals(texts[i][0], font.getName());
            assertEquals(widths[i], font.stringWidth(1000f, text), 0.01f, text);
            assertEquals(coreFont.bBoxURy, font.getAscent(1000f), 0f, text);
            assertEquals(-coreFont.bBoxLLy, font.getDescent(1000f), 0f, text);
            assertEquals(text.length(), font.getFitChars(text, font.stringWidth(text)), text);
            Page page = new Page(pdf, Letter.PORTRAIT);
            new TextLine(font, text).setLocation(50f, 50f).drawOn(page);
            new Stamp(pdf).setSize(100f, 50f).drawText(font, 12f, 5f, 20f, text).complete();
            String content = TestSupport.content(page);
            assertFalse(content.contains("/ActualText") || content.contains("<0000"), content);
            pdf.complete();
            Set<String> values = FontTest.toUnicodeValues(TestSupport.read(bos.toByteArray()));
            for (char c : texts[i][2].toCharArray()) {
                assertTrue(values.contains(String.format("%04X", (int) c)), text + " does not copy as " + c);
            }
            assertFalse(TestSupport.latin1(bos.toByteArray()).contains("/Type1\n"), "a font is not embedded");
        }
    }

    // Every code of the two fonts has a character that the font has.
    @Test
    void everyCodeOfSymbolAndZapfDingbatsHasAGlyph() throws Exception {
        for (int coreFont : new int[] {CoreFont.SYMBOL, CoreFont.ZAPF_DINGBATS}) {
            Font font = new Font(new PDF(new ByteArrayOutputStream()), coreFont);
            String codes = CoreFontFiles.codesOf(new CoreFont(coreFont));
            assertEquals(224, codes.length());
            for (int i = 0; i < codes.length(); i++) {
                assertFalse(font.lacks(codes.charAt(i)), coreFont + ": the code " + (32 + i));
                assertTrue(font.hasGlyph(32 + i), coreFont + ": the code " + (32 + i));
            }
        }
    }
}
