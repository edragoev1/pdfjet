/*
 * SVGFeaturesTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static com.pdfjet.SVGGradientTest.count;
import static com.pdfjet.SVGGradientTest.gradientPDF;
import static com.pdfjet.SVGGradientTest.newSVG;
import static com.pdfjet.SVGImageTest.drawAsItIs;
import static com.pdfjet.SVGMaskTest.forms;
import static com.pdfjet.SVGMaskTest.maskPDF;
import static com.pdfjet.SVGPatternTest.repeat;
import static com.pdfjet.SVGTextPathTest.letters;
import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.charset.StandardCharsets;
import java.util.Base64;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * The parts of SVG 1.1 and SVG 2 beyond the shapes, the gradients, the filters and
 * the texts of the other tests, each as a browser draws it.
 */
class SVGFeaturesTest {
    private static final String RED = "1 0 0 rg\n";
    private static final String LIME = "0 1 0 rg\n";
    private static final String BLUE = "0 0 1 rg\n";
    private static final String STOPS = "<stop stop-color='red'/><stop offset='1' stop-color='blue'/>";

    private static String drawn(String svg) throws Exception {
        return drawAsItIs("<svg width='100' height='100'>" + svg + "</svg>");
    }

    // Fails unless the SVG of the size 100 draws each of the parts.
    private static void assertDraws(String svg, String... parts) throws Exception {
        String content = drawn(svg);
        for (String part : parts) {
            assertTrue(content.contains(part), svg + ": no " + part + " in " + content);
        }
    }

    // Fails if it draws one of them.
    private static void assertDrawsNone(String svg, String... parts) throws Exception {
        String content = drawn(svg);
        for (String part : parts) {
            assertFalse(content.contains(part), svg + ": " + part + " in " + content);
        }
    }

    // Returns the image of the size 100 with the content.
    private static SVGImage image(String svg) throws Exception {
        return newSVG("<svg width='100' height='100'>" + svg + "</svg>");
    }

    // at: a letter, its x and its y, and so on
    private static void assertLettersAt(String svg, Object... at) throws Exception {
        Map<String, SVGCurve.Letter> letters = letters(svg);
        for (int i = 0; i < at.length; i += 3) {
            SVGCurve.Letter letter = letters.get(at[i]);
            assertNotNull(letter, svg);
            assertEquals((Double) at[i + 1], letter.x, 0.02, svg);
            assertEquals((Double) at[i + 2], letter.y, 0.02, svg);
        }
    }

    @Test
    void displayAndUnknownElements() throws Exception {
        String rect = "<rect width='9' height='9' fill='red' display='inline'/>";
        assertDrawsNone("<g display='none'>" + rect + "</g>", RED);
        assertDrawsNone("<nothing>" + rect + "</nothing>", RED);
        assertDrawsNone("<g xmlns:x='http://example.org/x'><x:g>" + rect + "</x:g></g>", RED);
        assertDraws("<a>" + rect + "</a>", RED);
    }

    @Test
    void geometryInCSS() throws Exception {
        assertDraws("<rect width='9' height='9' style='width:20px;x:5px' fill='red'/>",
                "5 792 m\n25 792 l\n25 783 l\n");
        assertDraws("<style>path{d:path('M1 2L3 4')}</style><path d='M9 9L8 8' stroke='red'/>", "1 790 m\n3 788 l\n");
    }

    @Test
    void colorsThatAreErrors() throws Exception {
        assertDraws("<g fill='lime'><rect width='9' height='9' fill='rgb(0, 50%, 0)'/></g>", LIME);
        assertDraws("<g fill='lime'><rect width='9' height='9' fill='nothing'/></g>", LIME);
    }

    @Test
    void aStyleOfAnotherTypeIsNone() throws Exception {
        assertDrawsNone("<style type='text/other'>rect{fill:red}</style><rect width='9' height='9'/>", RED);
        assertDraws("<style type='text/css'>rect{fill:red}</style><rect width='9' height='9'/>", RED);
    }

    @Test
    void backgroundOfTheFile() throws Exception {
        SVGImage image = newSVG("<svg width='100' height='50' viewBox='10 10 10 10' style='background-color:red'/>");
        assertEquals(1, image.paths.size());
        assertEquals(Color.red, image.paths.get(0).fill);
        assertArrayEquals(new double[] {0.0, 0.0, 100.0, 50.0},
                SVGGradient.bounds(image.paths.get(0).operations, SVGState.IDENTITY));
        // It is no attribute
        assertEquals(0, newSVG("<svg width='100' height='50' background-color='red'/>").paths.size());
    }

    @Test
    void transformOfTheFile() throws Exception {
        // Around the middle of the image, after the viewBox is fitted to it
        SVGImage image = newSVG("<svg width='100' height='100' viewBox='0 0 10 10' transform='rotate(180)'>"
                + "<rect width='2' height='1'/></svg>");
        assertArrayEquals(new double[] {80.0, 90.0, 100.0, 100.0},
                SVGGradient.bounds(image.paths.get(0).operations, SVGState.IDENTITY), 1e-3);
    }

    @Test
    void paintOrderOfMarkers() throws Exception {
        for (String[] test : new String[][] {{"markers", "gfs"}, {"stroke markers", "sgf"}, {"fill", "fsg"},
                {"markers stroke", "gsf"}, {"stroke stroke", "fsg"}, {"stroke other", "fsg"}, {"normal", "fsg"}}) {
            String content = drawn("<marker id='m' markerUnits='userSpaceOnUse'><rect width='2' height='2' "
                    + "fill='lime'/>"
                    + "</marker><path d='M10 10H50V50' fill='red' stroke='blue' marker-start='url(#m)' paint-order='"
                    + test[0] + "'/>");
            int[] at = new int[3];
            for (int i = 0; i < 3; i++) {
                char part = test[1].charAt(i);
                at[i] = content.indexOf((part == 'g') ? LIME : (part == 'f') ? RED : "0 0 1 RG\n");
            }
            assertTrue(at[0] < at[1] && at[1] < at[2], test[0] + ": " + content);
        }
    }

    @Test
    void markersInheritAndHaveTheColorsOfTheirPath() throws Exception {
        assertDraws("<g fill='red'><marker id='m'><rect width='2' height='2'/></marker></g>"+
            "<path d='M10 10H50' stroke='blue' marker-end='url(#m)'/>", RED);
        assertDraws("<marker id='m'><rect width='2' height='2' fill='context-stroke'/></marker>"+
            "<path d='M10 10H50' stroke='blue' marker-end='url(#m)'/>", BLUE);
        assertDraws("<defs><rect id='r' width='2' height='2' fill='context-fill'/></defs><use href='#r' "
                + "fill='lime'/>", LIME);
        // The shorthand is a property, and no attribute
        assertDrawsNone("<marker id='m'><rect width='2' height='2' fill='red'/></marker>"+
            "<path d='M10 10H50' stroke='blue' marker='url(#m)'/>", RED);
    }

    @Test
    void aContextGradientIsThatOfTheWholeUse() throws Exception {
        SVGImage image = image("<linearGradient id='g'>" + STOPS + "</linearGradient><defs><g id='r'>"
                + "<rect width='10' height='10' fill='context-fill'/><rect x='90' width='10' height='10' "
                + "fill='context-fill'/>"
                + "</g></defs><use href='#r' fill='url(#g)'/>");
        assertEquals(2, image.paths.size());
        for (SVGPath path : image.paths) {
            assertNotNull(path.gradient);
            assertEquals(100.0, path.gradient.matrix[0]);
        }
    }

    @Test
    void dashesOfAPathLength() throws Exception {
        assertDraws("<path d='M0 10H100' stroke='red' stroke-dasharray='1' pathLength='10'/>", "[10 10] 0 d\n");
        assertDrawsNone("<path d='M0 10H100' stroke='red' stroke-dasharray='1' pathLength='0'/>", "[1 1] 0 d\n");
    }

    @Test
    void strokesOfAnUnevenPen() throws Exception {
        assertDraws("<path d='M0 10H10' transform='scale(4 1)' stroke='red' stroke-width='2'/>", "4 w\n",
                "2 0 0 0.5 ");
        assertDraws("<path d='M0 10H10' transform='scale(4 1)' stroke='red' stroke-width='2' "+
            "vector-effect='non-scaling-stroke'/>", "2 w\n");
    }

    @Test
    void squareCapsOfADot() throws Exception {
        assertDraws("<path d='M10 10L10 10' stroke='red' stroke-linecap='square'/>", "10 782 m\n10.02 782 l\n");
        assertDraws("<path d='M10 10L10 10' stroke='red' stroke-linecap='round'/>", "10 782 m\n10 782 l\n");
    }

    @Test
    void theFlagsOfAnArc() throws Exception {
        assertDraws("<path d='M10 10H20A5 5 0 2 0 30 30H90' stroke='red'/>", "10 782 m\n20 782 l\n");
        assertDrawsNone("<path d='M10 10H20A5 5 0 2 0 30 30H90' stroke='red'/>", " c\n", "90 762 l\n");
    }

    @Test
    void gradientAttributes() throws Exception {
        // An error leaves the transform to the gradient it names
        double[] matrix = matrixOf("<linearGradient id='a' gradientTransform='scale(2)'>" + STOPS
                + "</linearGradient>"
                + "<linearGradient id='g' href='#a' gradientTransform='none'/>");
        assertEquals(20.0, matrix[0]);
        matrix = matrixOf("<linearGradient id='g' gradientTransform='scale(2)' transform-origin='1 1'>" + STOPS
                + "</linearGradient>");
        assertEquals(20.0, matrix[0]);
        assertEquals(-10.0, matrix[4]);
        // The colors of linear RGB are in more pieces
        String rect = "<rect width='5' height='5' fill='url(#g)'/></svg>";
        String pdf = gradientPDF("<svg width='10' height='10'><g color-interpolation='linearRGB'><linearGradient "
                + "id='g'>"
                + STOPS + "</linearGradient></g>" + rect, Compliance.PDF_1_7)[1];
        assertEquals(16, count(pdf, "/FunctionType 2"));
        // A hard edge at an end is drawn
        pdf = gradientPDF("<svg width='10' height='10'><linearGradient id='g'><stop stop-color='lime'/>" + STOPS
                + "</linearGradient>" + rect, Compliance.PDF_1_7)[1];
        assertTrue(pdf.contains("/Domain [ -1 1 ]"), "no first color");
        assertTrue(pdf.contains("/C0 [ 0 1 0 ] /C1 [ 0 1 0 ]"), "no first color");
        // Nothing is drawn with the box of a line, and the last color with a radius of 0
        assertDrawsNone("<linearGradient id='g'>" + STOPS + "</linearGradient><path d='M0 9H9' stroke='url(#g)'/>",
                "RG\n", "Do\n");
        assertDraws("<radialGradient id='g' r='0'>" + STOPS + "</radialGradient>"
                + "<rect width='9' height='9' fill='url(#g)'/>", BLUE);
    }

    // Returns the matrix of the gradient that fills a rectangle of 10 by 10.
    private static double[] matrixOf(String svg) throws Exception {
        SVGImage image = image(svg + "<rect width='10' height='10' fill='url(#g)'/>");
        assertEquals(1, image.paths.size());
        assertNotNull(image.paths.get(0).gradient, svg);
        return image.paths.get(0).gradient.matrix;
    }

    @Test
    void masks() throws Exception {
        for (String[] test : new String[][] {
                {"<mask id='m'>", "", "luminance"},
                {"<mask id='m'>", "mask-mode:alpha", "alpha"},
                {"<mask id='m'>", "mask-mode:other", "luminance"},
                {"<mask id='m' mask-type='alpha'>", "", "alpha"},
                {"<mask id='m' mask-type='alpha'>", "mask-mode:luminance", "luminance"}}) {
            SVGImage image = image(test[0] + "<rect width='9' height='9'/></mask><rect width='9' height='9' "
                    + "fill='red' "
                    + "mask='url(#m)' style='" + test[1] + "'/>");
            assertEquals(1, image.paths.size(), test[0]);
            assertNotNull(image.paths.get(0).mask, test[0]);
            assertEquals(test[2].equals("alpha"), image.paths.get(0).maskAlpha, test[0] + test[1]);
        }
        String pdf = maskPDF("<mask id='m' color-interpolation='linearRGB'><rect width='9' height='9' "
                + "fill='#808080'/>"
                + "</mask><rect width='9' height='9' fill='red' mask='url(#m)'/>", Compliance.PDF_1_7)[1];
        assertTrue(forms(pdf).toString().contains("0.22 0.22 0.22 rg"), forms(pdf).toString());
        // The box of a line has no height, so nothing of it is in the mask
        assertDrawsNone("<mask id='m'><rect width='9' height='9' fill='white'/></mask>"
                + "<path d='M0 5H9' stroke='red' mask='url(#m)'/>", "RG\n", "Do\n");
    }

    @Test
    void clipPaths() throws Exception {
        String rect = "<rect width='50' height='50' fill='red' clip-path='url(#c)'/>";
        // In the bounding box, and clipped itself
        assertDraws("<clipPath id='c' clipPathUnits='objectBoundingBox'><rect width='.5' height='.5'/></clipPath>"
                + rect,
                "0 792 m\n25 792 l\n25 767 l\n0 767 l\nh\nW\n");
        assertDraws("<clipPath id='d'><rect width='7' height='7'/></clipPath><clipPath id='c' clip-path='url(#d)'>"
                + "<rect width='9' height='9'/></clipPath>" + rect, "7 785 l\n", "9 783 l\n");
        // A union of even-odd shapes is a mask
        String[] drawn = maskPDF("<clipPath id='c'><path clip-rule='evenodd' d='M0 0H30V30H0ZM5 5H20V20H5Z'/>"
                + "<rect x='10' y='10' width='5' height='5'/></clipPath>" + rect, Compliance.PDF_1_7);
        assertTrue(drawn[1].contains("/S /Alpha"), drawn[0]);
        // That of a use is moved with it
        assertDraws("<clipPath id='c'><rect width='5' height='5'/></clipPath><defs><rect id='r' width='50' "
                + "height='50'/>"
                + "</defs><use href='#r' x='20' clip-path='url(#c)'/>", "20 792 m\n25 792 l\n");
    }

    @Test
    void aFadedShapeIsOne() throws Exception {
        // The fill does not show under the stroke
        String[] drawn = maskPDF("<rect width='50' height='50' fill='red' stroke='blue' opacity='.5'/>",
                Compliance.PDF_1_7);
        assertTrue(drawn[0].contains("\nB\n"), drawn[0]);
        assertEquals(0, forms(drawn[1]).size());
        drawn = maskPDF("<rect width='50' height='50' fill='red' stroke='blue' stroke-opacity='.5' opacity='.5'/>",
                Compliance.PDF_1_7);
        assertEquals(1, forms(drawn[1]).size());
    }

    @Test
    void listsOfPlacesOfLetters() throws Exception {
        assertLettersAt("<text x='10 30 50' y='20 25'>abc</text>", "a", 10.0, 20.0, "b", 30.0, 25.0, "c", 50.0, 25.0);
        assertLettersAt("<text x='10' y='20'>a<tspan x='40' dy='5'>b</tspan></text>", "b", 40.0, 25.0);
        SVGCurve.Letter letter = letters("<text x='10 30' y='20' rotate='0 90'>ab</text>").get("b2");
        assertEquals(1.0, letter.sin, 1e-6);
    }

    @Test
    void textLengthAndSpacing() throws Exception {
        double plain = xOfTheEnd("");
        assertEquals(plain + 15.0, xOfTheEnd("letter-spacing='5'"), 0.02);
        assertTrue(xOfTheEnd("textLength='200'") >= 100.0);
    }

    // Returns the x of what is after three letters of a text with the attributes.
    private static double xOfTheEnd(String attributes) throws Exception {
        SVGImage image = newSVG("<svg width='300' height='100'><text y='50' font-size='20' " + attributes
                + ">iii<tspan id='end' fill='red'>x</tspan></text></svg>");
        image.drawOn(new Page(TestSupport.newPDF(), Letter.PORTRAIT));
        for (SVGText.Run run : image.paths.get(0).text.runs) {
            if (run.text.startsWith("x")) {
                return (run.letters != null && !run.letters.isEmpty()) ? run.letters.get(0).x : (double) run.px;
            }
        }
        return -1.0;
    }

    @Test
    void decorationsAndShifts() throws Exception {
        String[][] tests = {{"", "0"}, {"text-decoration='underline'", "1"},
            {"style='text-decoration:underline line-through'", "2"}};
        for (String[] test : tests) {
            String content = drawn("<text x='10' y='50' font-size='20' fill='red' " + test[0] + ">ab</text>");
            assertEquals(Integer.parseInt(test[1]), count(content, "h\n"), test[0]);
        }
        // A line through the letters in another color is over them, and one under them is not
        String content = drawn("<text y='50' fill='red' text-decoration='underline line-through'>"
                + "<tspan fill='blue'>a</tspan></text>");
        int letters = content.indexOf("Tj");
        assertTrue(content.indexOf(RED) < letters && letters < content.lastIndexOf(RED), content);
        SVGImage image = image("<text y='50' font-size='20'>a<tspan baseline-shift='5'>b</tspan></text>");
        image.drawOn(new Page(TestSupport.newPDF(), Letter.PORTRAIT));
        List<SVGText.Run> runs = image.paths.get(0).text.runs;
        assertEquals(5.0, (double) (runs.get(0).py - runs.get(1).py), 0.02);
    }

    @Test
    void spacesThatAreKept() throws Exception {
        SVGImage image = image("<text xml:space='preserve'>a  b</text><text>a  b</text>");
        assertEquals("a  b", image.paths.get(0).text.runs.get(0).text);
        assertEquals("a b", image.paths.get(1).text.runs.get(0).text);
    }

    @Test
    void anSVGInAnImage() throws Exception {
        assertDraws("<g fill='blue'><image x='20' y='20' width='30' height='40' href='" + hrefOf("") + "'/></g>", RED,
                "20 767 m\n50 767 l\n50 737 l\n20 737 l\nf\n");
        assertDraws("<image x='20' y='20' width='30' height='40' preserveAspectRatio='none' href='" + hrefOf("")
                + "'/>",
                "20 772 m\n50 772 l\n50 732 l\n20 732 l\nf\n");
        assertDraws("<image x='20' y='20' href='" + hrefOf(" width='5' height='5'") + "'/>",
                "20 772 m\n25 772 l\n25 767 l\n20 767 l\nf\n");
        assertDraws("<image width='10' height='10' href=\"data:image/svg+xml,%3Csvg "
                + "xmlns='http://www.w3.org/2000/svg'%3E"
                + "%3Cpath fill='lime' d='M0 0H9V9'/%3E%3C/svg%3E\"/>", LIME);
        // One that is not an SVG is left out
        assertDrawsNone("<image width='10' height='10' href='data:image/svg+xml,nothing'/>", " Do\n", "f\n");
    }

    // Returns the address of an SVG file of a red square, with the size.
    private static String hrefOf(String size) {
        String svg = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 10'" + size
                + "><rect width='10' height='10' fill='red'/></svg>";
        return "data:image/svg+xml;base64,"
                + Base64.getEncoder().encodeToString(svg.getBytes(StandardCharsets.UTF_8));
    }

    @Test
    void aSmoothPicture() throws Exception {
        String picture = SVGPatternTest.picture("width='50' height='50'");
        assertTrue(maskPDF(picture, Compliance.PDF_1_7)[1].contains("/Interpolate true"));
        assertFalse(maskPDF(picture, Compliance.PDF_A_2B)[1].contains("/Interpolate true"));
        picture = SVGPatternTest.picture("width='50' height='50' style='image-rendering:pixelated'");
        assertFalse(maskPDF(picture, Compliance.PDF_1_7)[1].contains("/Interpolate true"));
    }

    @Test
    void numbersAPDFCannotHold() throws Exception {
        assertDraws("<linearGradient id='g' gradientTransform='scale(1e30)'>" + STOPS + "</linearGradient>"
                + "<rect width='5' height='5' fill='url(#g)'/><rect width='5' height='5' fill='lime'/>", LIME);
        // Coordinates that are too large are smaller ones in a larger matrix
        String pdf = gradientPDF("<svg width='10' height='10'><linearGradient id='g' gradientUnits='userSpaceOnUse' "
                + "x2='1e10'>" + STOPS + "</linearGradient><rect width='5' height='5' fill='url(#g)'/></svg>",
                Compliance.PDF_1_7)[1];
        assertTrue(pdf.contains("/Coords [ 0 0 1000 0 ]"), "no coordinates of the gradient");
        assertThrows(Exception.class, () -> newSVG("<svg viewBox='0 0 200 1e300'/>"));
        String content = maskPDF("<rect x='-99999' y='-99999' width='199999' height='199999' fill='red'/>",
                Compliance.PDF_A_1B)[0];
        assertTrue(content.contains("32000 "), content);
        assertFalse(content.contains("99999"), content);
    }

    @Test
    void limitsOfWork() throws Exception {
        String[][] tests = {
            {"a text of many colors", "<linearGradient id='g'><stop stop-color='red'/><stop "
                    + "offset='1'/></linearGradient>"
                    + "<text fill='url(#g)'>" + repeat("<tspan>a</tspan>", 20000) + "</text>"},
            {"long selectors", "<style>" + repeat("g " + repeat("g ", 200) + "rect{fill:red}", 500) + "</style>"
                    + repeat("<g>", 40) + repeat("<rect/>", 200) + repeat("</g>", 40)},
            {"layers that draw nothing", "<filter id='f'>" + repeat("<feOffset in='SourceAlpha' dx='9999'/>", 60)
                    + "<feGaussianBlur stdDeviation='2'/></filter>"
                    + repeat("<rect width='5' height='5' filter='url(#f)'/>", 5000)},
        };
        for (String[] test : tests) {
            long start = System.nanoTime();
            try {
                drawn(test[1]);
            } catch (Exception e) {
                // An error is one way to end
            }
            assertTrue(System.nanoTime() - start < 20000000000L, test[0]);
        }
        StringBuilder attributes = new StringBuilder("<svg ");
        for (int i = 0; i <= SVGReader.MAX_ATTRIBUTES; i++) {
            attributes.append('a').append(i).append("='' ");
        }
        String many = attributes.append("/>").toString();
        assertThrows(Exception.class, () -> newSVG(many));
    }

    @Test
    void aFilterListThatIsNotOneIsNone() throws Exception {
        for (String list : new String[] {"url(#f", "url(#f) url(#f", "blur(url(#f))", "url(#(f))", "url()",
                "url(#f))",
                ") url(#f)", "url() url()", "URL(#f", "blur(1px) url(", "none url(#f)", "url(#a) url(#b)"}) {
            assertDraws("<filter id='f'><feOffset dx='3'/></filter><rect width='9' height='9' fill='red' filter='"
                    + list
                    + "'/>", RED);
        }
    }

    @Test
    void aPathEndsAtItsFirstError() throws Exception {
        for (String[] test : new String[][] {
                {"M5 5L60 60 70 L90 9", "M5 5L60 60"},
                {"M5 5L60 60x L90 9", "M5 5L60 60"},
                {"M5 5L50 1in L90 90", "M5 5L50 1"},
                {"M5 5L2em 40L90 90", "M5 5"},
                {"M5 5L60,,60 L9 90", "M5 5"},
                {"M5 M 5 5L60 60", ""},
                {"M5 5h50h h v50", "M5 5L55 5"},
                {"M5 5L60 60 , L9 90", "M5 5L60 60L9 90"},
                {"M5 5L6e1 60-1.5.5", "M5 5L60 60L-1.5 0.5"},
                {"M5 5L60 60Z 5 L9 90", "M5 5L60 60Z"},
                {"M5 5A9 9 0 1130 5 L9 90", null}}) {
            StringBuilder got = new StringBuilder();
            int curves = 0;
            for (PathOp op : SVG.toPDF(SVG.getOperations(test[0]))) {
                if (op.cmd == 'C') {
                    curves++;
                } else if (op.cmd == 'Z') {
                    got.append('Z');
                } else {
                    got.append(op.cmd).append(number(op.x)).append(' ').append(number(op.y));
                }
            }
            if (test[1] == null) {
                assertTrue(curves > 0 && got.toString().endsWith("L9 90"), test[0] + ": " + got);
            } else {
                assertEquals(test[1], got.toString(), test[0]);
            }
        }
        Object[][] lists = {{"5,5 60,60 9", 5}, {"5 5,,60 60", 2}, {"5 60%% 9", 2}, {"5,5,", 2}, {"", 0}};
        for (Object[] list : lists) {
            assertEquals(list[1], SVG.readPoints((String) list[0], new boolean[1]).length, (String) list[0]);
        }
    }

    private static String number(float value) {
        return (value == Math.rint(value)) ? String.valueOf((int) value) : String.valueOf(value);
    }

    @Test
    void aTransformAttributeHasNumbersAlone() throws Exception {
        Map<String, Boolean> values = new HashMap<String, Boolean>();
        for (String value : new String[] {"translate(20 20)", " translate(20,20) , scale(1)",
                "translate(20 20)scale(1)"}) {
            values.put(value, true);
        }
        for (String value : new String[] {"translate(20px,20px)", "translate(20,,20)", "translate(20,20),",
                "rotate(10deg)", "translateX(9)", "scale(50%)", "translate(20 20),,scale(1)", "translate(20,20,)"}) {
            values.put(value, false);
        }
        for (Map.Entry<String, Boolean> entry : values.entrySet()) {
            SVGImage image = image("<rect width='9' height='9' transform='" + entry.getKey() + "'/>");
            assertEquals(entry.getValue(), image.paths.get(0).operations.get(0).x != 0f, entry.getKey());
        }
        SVGImage image = image("<rect width='9' height='9' style='transform:translateX(20px)'/>");
        assertEquals(20f, image.paths.get(0).operations.get(0).x);
    }

    @Test
    void aUseOfAMarkerDrawsNothing() throws Exception {
        assertDrawsNone("<marker id='m'><rect width='9' height='9' fill='red'/></marker><use href='#m'/>", RED);
    }

    @Test
    void viewportsInUnitsOfTheFontSize() throws Exception {
        String rect = "<rect width='5' height='5' fill='red'/>";
        assertDraws("<g font-size='10'><svg x='1em' y='2ex'>" + rect + "</svg></g>", "10 782 m\n15 782 l\n");
        assertDraws("<defs><g id='r'>" + rect + "</g></defs><use href='#r' x='2em' y='1rem'/>",
                "32 776 m\n37 776 l\n");
    }

    @Test
    void aClipPathWithAHoleInAClipPath() throws Exception {
        String clip = "<svg width='200' height='200' viewBox='0 0 100 100'><clipPath id='in'>"
                + "<path d='M10 10H90V90H10zM30 30H70V70H30z' clip-rule='evenodd'/><circle cx='50' cy='50' "
                + "r='9'/></clipPath>";
        SVGPath path = newSVG(clip + "<clipPath id='o' clip-path='url(#in)'><rect width='60' "
                + "height='100'/></clipPath>"
                + "<rect width='100' height='100' clip-path='url(#o)'/></svg>").paths.get(0);
        // A mask of the two shapes, and a clip path in it
        assertEquals(2, path.mask.size());
        assertEquals(1, path.group.size());
        assertEquals(1, path.group.get(0).clips.size());
        assertEquals(20f, path.mask.get(0).operations.get(0).x);
        path = newSVG(clip + "<clipPath id='o'><rect width='60' height='100' clip-path='url(#in)'/>"
                + "<rect x='80' width='20' height='99'/></clipPath><rect width='100' height='100' "
                + "clip-path='url(#o)'/></svg>")
                .paths.get(0);
        // A mask of a masked shape and another
        assertEquals(2, path.mask.size());
        assertEquals(2, path.mask.get(0).mask.size());
        assertEquals(20f, path.mask.get(0).mask.get(0).operations.get(0).x);
    }

    @Test
    void theStrokeAtTheEdgeIsCutOff() throws Exception {
        String miter = "<path d='M35 60L50 8L65 60' fill='none' stroke-width='7'/>";
        String pen = "<g transform='scale(10 1)'><path d='M9 20V80' stroke-width='4'/></g>";
        for (String shape : new String[] {"<path d='M50 5V95' stroke-width='12'/>", miter,
                "<path d='M50 50L95 95' stroke-width='8' stroke-linecap='square'/>", pen,
                "<text x='20' y='30' font-size='12' stroke-width='30' stroke-linejoin='round'>a</text>"}) {
            assertTrue(isCut(shape), shape);
        }
        for (String shape : new String[] {"<path d='M50 5V95' stroke-width='9'/>",
                "<path d='M35 60L50 8L65 60' fill='none' stroke-width='7' stroke-linejoin='round'/>",
                "<path d='M50 50L95 95' stroke-width='8'/>",
                "<text x='20' y='30' font-size='12' stroke-width='2'>a</text>"}) {
            assertFalse(isCut(shape), shape);
        }
    }

    // Returns true when what the shape draws is cut off at the edge of the image.
    private static boolean isCut(String shape) throws Exception {
        String content = drawAsItIs("<svg width='100' height='100' stroke='red'>" + shape + "</svg>");
        return content.contains("0 792 m\n100 792 l\n100 692 l\n0 692 l\nW\n");
    }

    @Test
    void theFontSizeIsReadBeforeWhatIsOfIt() throws Exception {
        for (String attributes : new String[] {"stroke-width='1em' font-size='20'",
                "font-size='20' stroke-width='1em'",
                "style='stroke-width:1em;font-size:20px'", "style='stroke-width:1em;font:20px a'"}) {
            SVGImage image = image("<path d='M0 0H9' stroke='red' " + attributes + "/>");
            assertEquals(20f, image.paths.get(0).strokeWidth, attributes);
        }
        Object[][] sizes = {{"2rem", 32f}, {"3ex", 15f}, {"larger", 12f}, {"smaller", 10f/1.2f}, {"xxx-large", 48f},
            {"2em", 20f}};
        for (Object[] size : sizes) {
            assertEquals(size[1], SVGState.parseFontSize((String) size[0], 10f), (String) size[0]);
        }
    }

    @Test
    void theTransformOriginInTheBoxOfAShape() throws Exception {
        assertDraws("<rect x='20' y='20' width='40' height='20' transform='scale(2)' "
                + "style='transform-box:fill-box;transform-origin:center'/>",
                "0 782 m\n80 782 l\n80 742 l\n0 742 l\n");
        // It is no attribute
        assertDraws("<rect x='20' y='20' width='40' height='20' transform='scale(2)' transform-box='fill-box'/>",
                "40 752 m\n120 752 l\n120 712 l\n40 712 l\n");
    }

    @Test
    void theSelectorsForTheCopyOfAUse() throws Exception {
        String use = "<use href='#r'/>";
        assertDrawsNone("<style>g rect{fill:red}</style><defs><g><rect id='r' width='9' height='9'/></g></defs>"
                + use, RED);
        assertDraws("<style>g rect{fill:red}</style><defs><g id='r'><rect width='9' height='9'/></g></defs>" + use,
                RED);
        // What it names is where it is in the file
        assertDraws("<style>.d circle{fill:red}</style><defs class='d'><g id='r'><marker id='m' overflow='visible'>"+
            "<circle r='5'/></marker><path d='M20 20H40' stroke='blue' marker-end='url(#m)'/></g></defs>" + use, RED);
    }

    @Test
    void theLinesOfATextFadeWithIt() throws Exception {
        SVGPath path = image("<g opacity='0.5'><text y='20' opacity='0.5' "
                + "text-decoration='underline'>a<tspan>b</tspan>"
                + "</text></g>").paths.get(0);
        float alpha = path.opacity;
        while (path.group != null) {
            path = path.group.get(0);
            if (path.group != null) {
                alpha *= path.opacity;
            }
        }
        for (SVGText.Run run : path.text.runs) {
            assertEquals(0.25f, alpha*run.lines.get(0).alpha);
            assertEquals(run.fillAlpha, run.lines.get(0).alpha);
        }
    }

    @Test
    void theMarkerAtTheStartOfAClosedPath() throws Exception {
        List<double[]> vertices = SVGReader.vertices(image("<path d='M10 10H50V50H10Z'/>").paths.get(0).operations);
        assertEquals(-45.0, vertices.get(0)[2]);
        assertEquals(-45.0, vertices.get(4)[2]);
    }

    @Test
    void theNumbersOfPDFA1() throws Exception {
        for (String shape : new String[] {
                "<path d='M0 0H9' stroke='red' stroke-width='40000.5'/>",
                "<path d='M0 0H9' stroke='red' stroke-dasharray='40000.5 3'/>",
                "<text x='-40000.5'>a</text>",
                "<pattern id='p' width='50000.5' height='50000.5' patternUnits='userSpaceOnUse'>"
                        + "<rect width='9' height='9'/></pattern><rect width='9' height='9' fill='url(#p)'/>",
                "<linearGradient id='g' gradientUnits='userSpaceOnUse' x1='-40000.5' x2='40000.5'>" + STOPS
                        + "</linearGradient><rect width='9' height='9' fill='url(#g)'/>"}) {
            String pdf = maskPDF(shape, Compliance.PDF_A_1B)[1];
            assertFalse(pdf.contains("40000.5") || pdf.contains("50000.5"), shape);
        }
    }

    @Test
    void aGradientThatIsMovedFarIsDrawnInPDFA1() throws Exception {
        // As drawing programs write it: moved far, and its coordinates back
        String[] drawn = maskPDF("<radialGradient id='g' gradientUnits='userSpaceOnUse' cx='1000' cy='1010' "
                + "fx='1000' "
                + "fy='1010' r='1' gradientTransform='matrix(50 0 0 50 -49950 -50450)'><stop/><stop offset='1' "
                + "stop-color='red'/></radialGradient><rect width='100' height='100' fill='url(#g)'/>",
                Compliance.PDF_A_1B);
        assertTrue(drawn[0].contains("50 0 0 -50 0 792 cm\n/Sh1 sh\n"), drawn[0]);
        assertTrue(drawn[1].contains("/Coords [ 1 1 0 1 1 1 ]"), drawn[0]);
    }
}   // End of SVGFeaturesTest.java
