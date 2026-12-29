/*
 * SVGTextPathTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static com.pdfjet.SVGGradientTest.count;
import static com.pdfjet.SVGGradientTest.newSVG;
import static com.pdfjet.SVGMaskTest.forms;
import static com.pdfjet.SVGMaskTest.maskPDF;
import static com.pdfjet.SVGPatternTest.repeat;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.HashMap;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * The texts of the SVG images on a path, a textPath element.
 */
class SVGTextPathTest {
    private static final String LINE = "<defs><path id='l' d='M20 50 H220'/></defs>";

    // Returns the letters of the texts of the SVG image drawn, in Helvetica, by
    // their characters, "a", or "a2" for the second a.
    static Map<String, SVGCurve.Letter> letters(String svg) throws Exception {
        SVGImage image = newSVG("<svg width='300' height='300'>" + svg + "</svg>");
        PDF pdf = TestSupport.newPDF();
        image.setFont(TestSupport.helvetica(pdf));
        image.drawOn(new Page(pdf, Letter.PORTRAIT));
        Map<String, SVGCurve.Letter> letters = new HashMap<String, SVGCurve.Letter>();
        for (SVGPath path : image.paths) {
            for (SVGText.Run run : path.text.runs) {
                if (run.curve == null && !run.text.isEmpty()) {
                    SVGCurve.Letter letter = new SVGCurve.Letter();
                    letter.text = "";
                    letter.x = (double) run.px;
                    letter.y = (double) run.py;
                    letters.put(run.text, letter);
                }
                if (run.letters == null) {
                    continue;
                }
                for (SVGCurve.Letter letter : run.letters) {
                    letters.put(letters.containsKey(letter.text) ? letter.text + "2" : letter.text, letter);
                }
            }
        }
        return letters;
    }

    private static void assertAt(String name, SVGCurve.Letter letter, double x, double y, double degrees) {
        assertNotNull(letter, name);
        double angle = Math.toDegrees(Math.atan2(letter.sin, letter.cos));
        assertTrue(letter.width != 0f || letter.text.isEmpty(), name);
        assertEquals(x, letter.x, 0.02, name);
        assertEquals(y, letter.y, 0.02, name);
        assertEquals(degrees, angle, 0.5, name);
    }

    // at: a character, its x, y and angle, and so on
    private static void assertLetters(String name, String svg, Object... at) throws Exception {
        Map<String, SVGCurve.Letter> letters = letters(LINE + "<text font-size='10'>" + svg + "</text>");
        for (int i = 0; i < at.length; i += 4) {
            assertAt(name, letters.get(at[i]), (Double) at[i + 1], (Double) at[i + 2], (Double) at[i + 3]);
        }
        if (!name.equals("end")) {
            assertEquals(at.length/4, letters.size(), name);
        }
    }

    @Test
    void placesTheLettersAlongThePath() throws Exception {
        // A letter of Helvetica of 10 points: a and b are 5.56 wide, c is 5
        assertLetters("line", "<textPath href='#l'>abc</textPath>",
                "a", 20.0, 50.0, 0.0, "b", 25.56, 50.0, 0.0, "c", 31.12, 50.0, 0.0);
        assertLetters("startOffset", "<textPath href='#l' startOffset='30'>a</textPath>", "a", 50.0, 50.0, 0.0);
        assertLetters("percent", "<textPath href='#l' startOffset='25%'>a</textPath>", "a", 70.0, 50.0, 0.0);
        assertLetters("anchor", "<textPath href='#l' startOffset='50%' text-anchor='middle'>ab</textPath>",
                "a", 114.44, 50.0, 0.0, "b", 120.0, 50.0, 0.0);
        assertLetters("end", "<textPath href='#l'>a</textPath>b", "b", 220.0, 50.0, 0.0);
        assertLetters("tspans", "<textPath href='#l'>a<tspan x='100' y='7'>b</tspan>"
                + "<tspan dx='4' dy='-6'>c</tspan></textPath>",
                "a", 20.0, 50.0, 0.0, "b", 120.0, 50.0, 0.0, "c", 129.56, 44.0, 0.0);
        assertLetters("side", "<textPath href='#l' side='right'>a</textPath>", "a", 220.0, 50.0, 180.0);
        assertLetters("path", "<textPath path='M9 9 V99' href='#l'>a</textPath>", "a", 9.0, 9.0, 90.0);
        assertLetters("past the ends", "<textPath href='#l' startOffset='-4'>ab</textPath>"
                + "<textPath href='#l' startOffset='196'>cd</textPath>",
                "b", 21.56, 50.0, 0.0, "c", 216.0, 50.0, 0.0);
        assertLetters("marks", "<textPath href='#l'>\u00E9 b</textPath>",
                "\u00E9", 20.0, 50.0, 0.0, "b", 28.34, 50.0, 0.0);
        // The x, dx and dy of the text move the text on the path, and its y does not
        assertAt("text", letters(LINE + "<text font-size='10' x='40' y='9' dx='3' dy='5'>\n"
                + "\t\t<textPath href='#l'>a</textPath></text>").get("a"), 63.0, 55.0, 0.0);
        // The transform of the path, its pathLength, and a shape
        assertAt("shape", letters("<rect id='r' x='10' y='10' width='50' height='100' pathLength='30' "
                + "transform='translate(5 0)' fill='none'/><text font-size='10'>"
                + "<textPath href='#r' startOffset='6'>a</textPath></text>").get("a"), 65.0, 20.0, 90.0);
    }

    @Test
    void turnsTheLettersOnACurve() throws Exception {
        // A half circle of a radius of 100, from its left to its right
        String arc = "<path id='c' fill='none' d='M50 150 A100 100 0 0 1 250 150'/>";
        assertAt("top", letters(arc + "<text font-size='10'><textPath href='#c' startOffset='50%' "
                + "text-anchor='middle'>a</textPath></text>").get("a"), 147.22, 50.0, 0.0);
        double half = Math.sqrt(2.0)/2.0;
        assertAt("eighth", letters(arc + "<text font-size='10'><textPath href='#c' startOffset='78.54' "
                + "text-anchor='middle'>a</textPath></text>").get("a"),
                150.0 - 100.0*half - 2.78*half, 150.0 - 100.0*half + 2.78*half, -45.0);
    }

    @Test
    void ofNoPathIsNotDrawn() throws Exception {
        for (String svg : new String[] {
                "<textPath href='#none'>a</textPath>", "<textPath>a</textPath>", "<textPath path='M9 9'>a</textPath>",
                "<textPath href='#l'><textPath href='#l'>a</textPath></textPath>",
                "<textPath href='#t'>a</textPath>"}) {
            assertEquals(0, letters(LINE + "<text id='t' font-size='10'>" + svg + "</text>").size(), svg);
        }
    }

    @Test
    void isTextInOneTextObject() throws Exception {
        String content = maskPDF("<text font-size='10' fill='red'><textPath path='M20 50 V200'>ab</textPath></text>",
                Compliance.PDF_1_7)[0];
        assertEquals(1, count(content, "BT\n"), content);
        assertEquals(1, count(content, "0 -1 1 0 20 742 Tm\n"), content);
        assertEquals(2, count(content, " Tm\n"), content);
        // A gradient is across all of it, and a clip path clips with it
        String pdf = maskPDF("<linearGradient id='g'><stop stop-color='red'/><stop offset='1' stop-color='blue'/>"
                + "</linearGradient><clipPath id='c'><text font-size='10'><textPath path='M0 90 H90'>abc</textPath>"
                + "</text></clipPath><text font-size='10' fill='url(#g)'><textPath path='M20 50 V200'>ab</textPath>"
                + "</text><rect width='99' height='99' clip-path='url(#c)'/>", Compliance.PDF_1_7)[1];
        assertEquals(1, forms(pdf).size());
        assertEquals(2, count(forms(pdf).get(0), " Tm\n"), forms(pdf).get(0));
        assertEquals(1, count(pdf, "7 Tr\n"));
        assertEquals(5, count(pdf, " Tm\n"));
    }

    @Test
    void readsAPathOnce() throws Exception {
        String svg = "<path id='p' fill='none' d='M0 0" + repeat(" c1 1 2 2 3 0", 50000) + "'/>"
                + repeat("<text font-size='3'><textPath href='#p' startOffset='50%'>ab</textPath></text>", 20000);
        long took = TestSupport.shortestMillis(2000, () -> letters(svg));
        assertTrue(took < 2000, "took " + took + " ms");
    }
}
