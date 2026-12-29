/*
 * SVGImageTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Test;

class SVGImageTest {
    // What the image draws, without the miter limit that is set around an
    // image that strokes, which theMiterLimitOfAStrokeIsWritten checks.
    static String withoutMiterLimit(String content) {
        return content.startsWith("q\n4 M\n") ? content.substring(6, content.length() - 2) : content;
    }

    static String draw(String svg) throws Exception {
        return withoutMiterLimit(drawUncut(svg));
    }

    // Returns the content without the clip to the size of the image.
    static String drawUncut(String svg) throws Exception {
        return uncut(drawAsItIs(svg));
    }

    static String uncut(String content) {
        int start = content.indexOf("q\n0 792 m\n");
        if (start != 0 && start != "q\n4 M\n".length()) {
            return content;
        }
        int end = content.indexOf("W\nn\n");
        if (end < 0 || content.substring(start, end).split("\n", -1).length - 1 != 5) {
            return content;     // With h it is a viewport in the image
        }
        int last = content.lastIndexOf("Q\n");
        if (start != 0) {
            last = content.lastIndexOf("Q\n", last - 1);
        }
        return content.substring(0, start) + content.substring(end + "W\nn\n".length(), last)
                + content.substring(last + 2);
    }

    static String drawAsItIs(String svg) throws Exception {
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        SVGImage image = new SVGImage(new ByteArrayInputStream(svg.getBytes(StandardCharsets.UTF_8)));
        image.setLocation(0f, 0f);
        TestSupport.assertXY(image.getWidth(), image.getHeight(), image.drawOn(page));
        return TestSupport.content(page);
    }

    @Test
    void readsTheSizeFromTheAttributes() throws Exception {
        SVGImage image = new SVGImage(new ByteArrayInputStream(
                "<svg width=\"100\" height=\"50\"><path d=\"M10 10 L90 40\"/></svg>".getBytes(StandardCharsets.UTF_8)));
        assertEquals(100f, image.getWidth(), 0f);
        assertEquals(50f, image.getHeight(), 0f);
    }

    @Test
    void scalingScalesTheSizeWithThePaths() throws Exception {
        SVGImage image = new SVGImage(new ByteArrayInputStream(
                "<svg width=\"100\" height=\"50\"><path d=\"M10 10 L90 40\"/></svg>".getBytes(StandardCharsets.UTF_8)));
        image.scaleBy(0.5f);
        assertEquals(50f, image.getWidth(), 0f);
        assertEquals(25f, image.getHeight(), 0f);
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        image.setLocation(0f, 0f);
        TestSupport.assertXY(50f, 25f, image.drawOn(page));
        assertTrue(TestSupport.content(page).contains("5 787 m\n45 772 l\n"));
    }

    @Test
    void keepsTheLastNumberOfAPathThatIsNotClosed() throws Exception {
        String content = draw("<svg width=\"100\" height=\"50\"><path d=\"M10 10 L90 40\"/></svg>");
        assertTrue(content.contains("10 782 m\n90 752 l\n"), content);
    }

    @Test
    void singleQuotesAndLineBreaksBetweenAttributesParseLikeDoubleQuotes() throws Exception {
        String doubleQuotes = draw(
                "<svg width=\"100\" height=\"50\"><path d=\"M10 10 L90 40 L10 40 Z\" fill=\"red\"/></svg>");
        String singleQuotes = draw(
                "<svg width='100' height='50'><path\n fill='red'\n d='M10 10 L90 40 L10 40 Z'/></svg>");
        assertEquals(doubleQuotes, singleQuotes);
        assertTrue(doubleQuotes.startsWith("1 0 0 rg\n"), doubleQuotes);
    }

    @Test
    void ellipticalArcsBecomeCubicCurves() throws Exception {
        String content = draw("<svg width=\"100\" height=\"50\"><path d=\"M10 10 A 20 20 0 0 1 50 10\"/></svg>");
        // A half circle over the top, from (10, 10) to (50, 10) in SVG coordinates.
        assertTrue(content.contains("10 793.05 18.95 802 30 802 c\n41.05 802 50 793.05 50 782 c\n"), content);
    }

    @Test
    void aStrokeOnlyPathIsStroked() throws Exception {
        String content = draw(
                "<svg width=\"100\" height=\"50\"><path d=\"M10 10 L90 40 L10 40 Z\" fill=\"none\" stroke=\"red\"/></svg>");
        assertTrue(content.contains("1 0 0 RG\n"), content);
        assertTrue(content.endsWith("h\nS\n"), content);
    }

    @Test
    void anOpenPathWithAStrokeIsStroked() throws Exception {
        String content = draw(
                "<svg width=\"100\" height=\"50\"><path d=\"M10 10 L90 40\" fill=\"none\" stroke=\"red\"/></svg>");
        assertTrue(content.endsWith("10 782 m\n90 752 l\nS\n"), content);
    }

    @Test
    void aClosedSubpathIsClosedAndThePathStrokedOnceAtTheEnd() throws Exception {
        String content = draw(
                "<svg width=\"100\" height=\"50\"><path d=\"M10 10 L90 40 Z M20 20 L30 30\" fill=\"none\" stroke=\"red\"/></svg>");
        assertTrue(content.endsWith("10 782 m\n90 752 l\nh\n20 772 m\n30 762 l\nS\n"), content);
    }

    @Test
    void fillNoneWithoutAStrokeDrawsNothing() throws Exception {
        assertEquals("", draw(
                "<svg width=\"100\" height=\"50\"><path d=\"M10 10 L90 40 L10 40 Z\" fill=\"none\"/></svg>"));
        assertEquals("", draw(
                "<svg width=\"100\" height=\"50\" fill=\"none\"><path d=\"M10 10 L90 40 L10 40 Z\"/></svg>"));
    }

    @Test
    void noneOnThePathWinsOverTheColorsOfTheSvgElement() throws Exception {
        String content = draw("<svg width=\"100\" height=\"50\" fill=\"red\" stroke=\"green\">"
                + "<path d=\"M10 10 L90 40 L10 40 Z\" fill=\"none\" stroke=\"blue\"/>"
                + "<path d=\"M20 20 L80 30 L20 30 Z\" stroke=\"none\"/></svg>");
        assertTrue(content.contains("0 0 1 RG\n"), content);
        assertFalse(content.contains("0 0.5 0 RG"), content);
        // The second path takes the red fill of the svg element and has no stroke.
        assertTrue(content.contains("1 0 0 rg\n"), content);
        assertEquals(1, content.split("\nf\n", -1).length - 1, content);
        assertEquals(1, content.split("\nh\nS\n", -1).length - 1, content);
    }

    @Test
    void aPathWithoutColorsIsFilledBlackAndOneOfAnUnknownURLIsNotFilled() throws Exception {
        String unset = draw("<svg width=\"100\" height=\"50\"><path d=\"M10 10 L90 40 L10 40 Z\"/></svg>");
        assertTrue(unset.startsWith("0 0 0 rg\n") && unset.endsWith("\nf\n"), unset);
        // A url of an element that is not there is none, as a browser draws it.
        String unknown = draw(
                "<svg width=\"100\" height=\"50\"><path d=\"M10 10 L90 40 L10 40 Z\" fill=\"url(#g)\"/></svg>");
        assertEquals("", unknown);
    }

    @Test
    void aGradientFillIsAShadingAndAGradientStrokeAForm() throws Exception {
        String stops = "<stop offset=\"0\" stop-color=\"#ff0000\"/><stop offset=\"1\" style=\"stop-color: blue\"/>";
        String content = draw("<svg width=\"100\" height=\"50\"><defs><linearGradient id=\"g\">" + stops
                + "</linearGradient><radialGradient id=\"h\" href=\"#g\"/></defs>"
                + "<path d=\"M10 10 L90 40 L10 40 Z\" fill=\"url(#g)\"/>"
                + "<path d=\"M10 10 L90 40\" fill=\"none\" stroke=\"url('#h')\"/></svg>");
        // The fill: the shading inside the triangle, its bounding box the space of
        // the gradient. The stroke: a form, whose pattern is the second gradient.
        String fill = "q\n10 782 m\n90 752 l\n10 752 l\nW\nn\n80 0 0 -30 10 782 cm\n/Sh1 sh\nQ\n";
        assertTrue(content.startsWith(fill + "q\n/Fm") && content.endsWith(" Do\nQ\n"), content);
    }
    // The numbers of path data are written as SVG 1.1 section 8.3.9 gives them:
    // a sign, digits, a point and an exponent, and a sign or a point starts the
    // next number where no space or comma separates them.

    @Test
    void readsTheNumbersOfPathDataAsSVGWritesThem() throws Exception {
        // Every path draws the line from 10, 10 to 90, 40, written another way.
        String[] paths = {
            "M10 10 L90 40",
            "M10,10L90,40",
            "M 1e1 1e1 L 9e1 4e1",
            "M 1000e-2 1000e-2 L 9000e-2 4000e-2",
            "M 1000E-2 1000E-2 L 9000E-2 4000E-2",
            "M+10+10L+90+40",
            "M 10.0 10.0 L 90.0 40.0",
            "M 10 10 L 9e+1 4e+1",
            "M10 10\nL90 40",      // Path data is often written over several lines
            "M10\t10\tL90\t40",
            "M10 10\r\nL90 40",
        };
        for (String data : paths) {
            String content = draw("<svg width=\"100\" height=\"50\"><path d=\"" + data + "\"/></svg>");
            assertTrue(content.contains("10 782 m\n90 752 l\n"), data + " draws " + content);
        }
    }

    @Test
    void pathDataThatStartsWithANumberDrawsNothing() throws Exception {
        // Path data starts with a moveto; the numbers before the first command
        // belong to no operation, and are left out rather than read as one.
        for (String data : new String[] {"10 10 L90 40", ".5.5L90 40", "-10L90 40"}) {
            String content = draw("<svg width=\"100\" height=\"50\"><path d=\"" + data + "\"/></svg>");
            assertFalse(content.contains(" m\n"), data + " draws " + content);
        }
    }
    @Test
    void aPathWithoutDataDrawsNothing() throws Exception {
        // A path element without a d attribute is one this port threw on.
        String content = draw("<svg width=\"100\" height=\"50\"><path/><path d=\"M10 10 L90 40\"/></svg>");
        assertTrue(content.contains("10 782 m\n90 752 l\n"), content);
    }

    @Test
    void pathDataThatDoesNotStartWithAMovetoDrawsNothing() throws Exception {
        // The first command of the path data needs a current point, which this
        // port left unset: it threw. Path data starts with a moveto, and SVG
        // 1.1 section 8.3.2 draws data in error up to where it is in error,
        // which here is nothing; a PDF has no current point to draw a line
        // from either.
        String[] paths = {
            "L90 40", "H90", "V40", "Q10 10 90 40", "T90 40",
            "C1 1 2 2 90 40", "S1 1 90 40", "A5 5 0 0 1 90 40", "l90 40", "Z L90 40",
        };
        for (String data : paths) {
            String content = draw("<svg width=\"100\" height=\"50\"><path d=\"" + data + "\"/>"
                    + "<path d=\"M1 1 L2 2\" fill=\"none\" stroke=\"red\"/></svg>");
            assertEquals("1 0 0 RG\n1 w\n1 791 m\n2 790 l\nS\n", content, data);
        }
    }

    @Test
    void theFlagsOfAnArcAreOneCharacterAndNeedNoSeparator() throws Exception {
        // SVG 1.1 section 8.3.9 writes each flag of an elliptical arc as a
        // single character, so that nothing has to separate it from what
        // follows. Every path here draws the two half circles of the first.
        String separated = draw("<svg width=\"100\" height=\"50\">"
                + "<path d=\"M10 10 A 20 20 0 0 1 50 10 A 20 20 0 1 0 90 10\"/></svg>");
        String[] paths = {
            "M10 10 A20 20 0 01 50 10 A20 20 0 10 90 10",
            "M10 10 A20 20 0 0150 10 A20 20 0 1090 10",
            "M10 10A20 20 0 0150,10A20 20 0 1090,10",
            "M10 10 a20 20 0 0140 0 a20 20 0 1040 0",
            "M10 10 A20,20,0,0,1,50,10 A20,20,0,1,0,90,10",
        };
        for (String data : paths) {
            String content = draw("<svg width=\"100\" height=\"50\"><path d=\"" + data + "\"/></svg>");
            assertEquals(separated, content, data);
        }
    }

    @Test
    void onlyTheFlagsOfAnArcAreReadOneCharacterAtATime() throws Exception {
        // The radii, the rotation and the end point of an arc are numbers like
        // any other, and the digits of every other command are too.
        String content = draw("<svg width=\"100\" height=\"50\">"
                + "<path d=\"M10 10 A10 10 0 0 1 10 40 L10 10 A10 10 0 0 0 10 40\"/></svg>");
        String other = draw("<svg width=\"100\" height=\"50\">"
                + "<path d=\"M10 10 A10 10 0 01 10 40 L10 10 A10 10 0 00 10 40\"/></svg>");
        assertEquals(content, other);
        assertTrue(content.contains("10 782 m\n") && content.contains(" c\n"), content);
    }

    @Test
    void arcRadiiTooSmallForTheEndPointsAreScaledToFitThem() throws Exception {
        // SVG 1.1 section F.6.6 scales up radii too small to reach the end
        // points until the ellipse just does: the arc is then half of it,
        // whichever way the large arc flag points, and the same as the arc of
        // the fitting radii.
        String fitted = draw("<svg width=\"200\" height=\"200\"><path d=\"M0 0 A50 50 0 0 1 100 0\"/></svg>");
        assertEquals(2, curves(fitted), fitted);
        String[] paths = {
            "M0 0 A10 10 0 0 1 100 0",
            "M0 0 A1 1 0 0 1 100 0",
            "M0 0 A10 10 0 1 1 100 0",
        };
        for (String data : paths) {
            assertEquals(fitted, draw("<svg width=\"200\" height=\"200\"><path d=\"" + data + "\"/></svg>"), data);
        }
    }

    @Test
    void anArcOfWholeQuarterTurnsIsDrawnInThatManyCurves() throws Exception {
        // An arc is drawn in pieces of at most a quarter turn. One of exactly a
        // quarter, a half or a whole turn is not split once more for the last
        // bit of the sweep, which the four ports do not compute alike.
        String[] paths = {
            "M0 0 A 120 120 120 0 0 120 120",   // A quarter turn, of the fuzz corpus
            "M10 10 A 20 20 0 0 1 50 10",
            "M0 0 A50 50 0 0 1 100 0",
        };
        int[] curves = {1, 2, 2};
        for (int i = 0; i < paths.length; i++) {
            String content = draw("<svg width=\"200\" height=\"200\"><path d=\"" + paths[i] + "\"/></svg>");
            assertEquals(curves[i], curves(content), paths[i] + " draws " + content);
        }
    }

    private static SVGImage image(String svg) throws Exception {
        return new SVGImage(new ByteArrayInputStream(svg.getBytes(StandardCharsets.UTF_8)));
    }

    @Test
    void aSizeWithAUnitIsReadInPoints() throws Exception {
        // A number is in the user unit of the file, which PDFjet draws as a
        // point, and so is a number in px; the units of length are converted.
        String[] sizes = {"48", "48px", "48pt", "1in", "1pc", "210mm", "21cm", " 48 "};
        float[] points = {48f, 48f, 48f, 72f, 12f, 595.2756f, 595.2756f, 48f};
        for (int i = 0; i < sizes.length; i++) {
            SVGImage svg = image("<svg width=\"" + sizes[i] + "\" height=\"" + sizes[i] + "\"/>");
            assertEquals(points[i], svg.getWidth(), 0.001f, sizes[i]);
            assertEquals(points[i], svg.getHeight(), 0.001f, sizes[i]);
        }
    }

    @Test
    void aViewBoxInLowerCaseIsRead() throws Exception {
        // A file saved from a web page may write viewbox, which an HTML page's
        // parser reads as viewBox; viewBox wins when a file has both.
        String[] svgs = {
            "<svg width=\"50\" height=\"25\" viewbox=\"10 10 100 50\"><path d=\"M20 20 L110 60\"/></svg>",
            "<svg width=\"50\" height=\"25\" viewBox=\"10 10 100 50\" viewbox=\"0 0 200 100\"><path d=\"M20 20 L110 60\"/></svg>",
        };
        for (String svg : svgs) {
            assertTrue(draw(svg).contains("5 787 m\n50 767 l\n"), svg);
        }
    }

    @Test
    void aSizeThatCannotBeReadIsTheSizeOfTheViewBox() throws Exception {
        // Scaling the paths by a width of zero would draw every one of them
        // at the origin, so a size in a unit PDFjet cannot read, a percentage
        // among them, and a size the file does not give, leave the drawing
        // 1:1 with its viewBox.
        String[] svgs = {
            "<svg viewBox=\"0 0 100 50\"><path d=\"M10 10 L90 40\"/></svg>",
            "<svg width=\"100%\" height=\"100%\" viewBox=\"0 0 100 50\"><path d=\"M10 10 L90 40\"/></svg>",
            "<svg width=\"10vw\" height=\"5vw\" viewBox=\"0 0 100 50\"><path d=\"M10 10 L90 40\"/></svg>",
        };
        for (String svg : svgs) {
            assertEquals(100f, image(svg).getWidth(), 0f, svg);
            assertEquals(50f, image(svg).getHeight(), 0f, svg);
            assertTrue(draw(svg).contains("10 782 m\n90 752 l\n"), svg);
        }
    }

    @Test
    void aViewBoxThatIsNotFourNumbersOrHasNoSizeFails() {
        String[] boxes = {"0 0", "0 0 10 10 10", "0 0 ten 10", "0 0 0 10", "0 0 10 0"};
        String[] messages = {
            "four numbers are needed.", "four numbers are needed.", "four numbers are needed.",
            "its width and height have to be above zero.", "its width and height have to be above zero.",
        };
        for (int i = 0; i < boxes.length; i++) {
            String svg = "<svg width=\"10\" height=\"10\" viewBox=\"" + boxes[i] + "\"/>";
            Exception e = assertThrows(Exception.class, () -> image(svg));
            assertEquals("Invalid SVG viewBox \"" + boxes[i] + "\": " + messages[i], e.getMessage());
        }
    }

    // What SVGImage draws of the SVG files of drawing programs: groups and what
    // they give their paths, transforms, the basic shapes, style attributes and
    // classes, fill rules, opacity, line caps and joins.

    @Test
    void aGroupGivesItsPathsItsColorsAndWidthUnlessTheyHaveTheirOwn() throws Exception {
        String content = draw("<svg width=\"100\" height=\"100\"><g fill=\"red\" stroke=\"blue\" stroke-width=\"2\">"
                + "<path d=\"M10 10 H90 V90 Z\"/><path d=\"M10 10 H50 V50 Z\" fill=\"green\" stroke-width=\"4\"/></g></svg>");
        assertEquals("1 0 0 rg\n0 0 1 RG\n2 w\n10 782 m\n90 782 l\n90 702 l\nh\nB\n"
                + "0 0.5 0 rg\n4 w\n10 782 m\n50 782 l\n50 742 l\nh\nB\n", content);
    }

    @Test
    void aPathIsFilledBlackUnlessItsFillIsNoneAndStrokedOneUnitWide() throws Exception {
        // As SVG draws them: a stroke does not take the fill away, and a stroke
        // width of 0 draws no stroke, where a PDF would draw the thinnest line.
        String content = draw(
                "<svg width=\"100\" height=\"50\"><path d=\"M10 10 L90 40 L10 40 Z\" stroke=\"red\"/></svg>");
        assertTrue(content.startsWith("0 0 0 rg\n") && content.contains("1 0 0 RG\n1 w\n"), content);
        content = draw(
                "<svg width=\"100\" height=\"50\"><path d=\"M10 10 L90 40 L10 40 Z\" stroke=\"red\" stroke-width=\"0\"/></svg>");
        assertTrue(!content.contains("RG") && content.endsWith("\nf\n"), content);
    }

    @Test
    void transformsOfGroupsAndPathsAreAppliedInTurn() throws Exception {
        // The path is scaled, then moved by the group; its stroke is scaled too.
        String content = draw("<svg width=\"100\" height=\"100\"><g transform=\"translate(10 20)\">"
                + "<path d=\"M0 0 L10 0\" transform=\"scale(2)\" stroke=\"red\" fill=\"none\"/></g></svg>");
        assertEquals("1 0 0 RG\n2 w\n10 772 m\n30 772 l\nS\n", content);
        String[][] transforms = {
            {"rotate(90)", "0 792 m\n0 782 l\n"},
            {"rotate(90 10 10)", "20 792 m\n20 782 l\n"},
            {"matrix(1 0 0 1 5 6)", "5 786 m\n15 786 l\n"},
            {"translate(5,6)", "5 786 m\n15 786 l\n"},
            {"translate(5)", "5 792 m\n15 792 l\n"},
            {"scale(2 3)", "0 792 m\n20 792 l\n"},
            {"skewY(45)", "0 792 m\n10 782 l\n"},
            {"translate(10) scale(2)", "10 792 m\n30 792 l\n"},
            {"scale(2) translate(10)", "20 792 m\n40 792 l\n"},
            {"translate(10)\n,rotate(90)", "10 792 m\n10 782 l\n"},
            {"translate(10) rotate", "0 792 m\n10 792 l\n"},    // Cannot be read: none
            {"translate(10) unknown(1 2)", "0 792 m\n10 792 l\n"},
            {"translate(10) scale(1 2 3)", "0 792 m\n10 792 l\n"},
            {"translate(1e1) scale(.5.5)", "10 792 m\n15 792 l\n"},
            {"translate(-5-5) scale(+1+1)", "-5 797 m\n5 797 l\n"},
        };
        for (String[] transform : transforms) {
            content = draw("<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0\" transform=\"" + transform[0]
                    + "\"/></svg>");
            assertTrue(content.contains(transform[1]), transform[0] + " draws " + content + ", not " + transform[1]);
        }
        // skewX leaves the line along the x axis as it is, and moves the point below.
        content = draw("<svg width=\"100\" height=\"100\"><path d=\"M0 0 L0 10\" transform=\"skewX(45)\"/></svg>");
        assertTrue(content.contains("0 792 m\n10 782 l\n"), content);
    }

    @Test
    void aShapeWithATransformThatFlattensItIsNotDrawn() throws Exception {
        assertEquals("", draw(
                "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" transform=\"scale(0)\"/></svg>"));
    }

    @Test
    void drawsTheBasicShapes() throws Exception {
        String[][] shapes = {
            {"<rect x=\"10\" y=\"20\" width=\"30\" height=\"40\"/>",
                    "0 0 0 rg\n10 772 m\n40 772 l\n40 732 l\n10 732 l\nf\n"},
            {"<rect x=\"10\" y=\"20\" width=\"30\" height=\"40\" rx=\"5\"/>", "0 0 0 rg\n15 772 m\n35 772 l\n"
                    + "37.76 772 40 769.76 40 767 c\n40 737 l\n40 734.24 37.76 732 35 732 c\n15 732 l\n"
                    + "12.24 732 10 734.24 10 737 c\n10 767 l\n10 769.76 12.24 772 15 772 c\nf\n"},
            // A radius larger than half the side is half the side, and one that
            // is not given is the other one.
            {"<rect width=\"10\" height=\"10\" ry=\"20\"/>", "0 0 0 rg\n5 792 m\n5 792 l\n"
                    + "7.76 792 10 789.76 10 787 c\n10 787 l\n10 784.24 7.76 782 5 782 c\n5 782 l\n"
                    + "2.24 782 0 784.24 0 787 c\n0 787 l\n0 789.76 2.24 792 5 792 c\nf\n"},
            {"<circle cx=\"50\" cy=\"50\" r=\"10\"/>", "0 0 0 rg\n60 742 m\n60 736.48 55.52 732 50 732 c\n"
                    + "44.48 732 40 736.48 40 742 c\n40 747.52 44.48 752 50 752 c\n55.52 752 60 747.52 60 742 c\nf\n"},
            {"<ellipse cx=\"50\" cy=\"50\" rx=\"20\" ry=\"10\"/>", "0 0 0 rg\n70 742 m\n70 736.48 61.05 732 50 732 c\n"
                    + "38.95 732 30 736.48 30 742 c\n30 747.52 38.95 752 50 752 c\n61.05 752 70 747.52 70 742 c\nf\n"},
            {"<line x1=\"10\" y1=\"20\" x2=\"30\" y2=\"40\" stroke=\"red\"/>",
            "1 0 0 RG\n1 w\n10 772 m\n30 752 l\nS\n"},
            {"<polyline points=\"10,10 20,20 10,20\" fill=\"none\" stroke=\"red\"/>", "1 0 0 RG\n1 w\n"
                    + "10 782 m\n20 772 l\n10 772 l\nS\n"},
            {"<polygon points=\"10 10 20 20 10 20 5\" fill=\"none\" stroke=\"red\"/>", "1 0 0 RG\n1 w\n"
                    + "10 782 m\n20 772 l\n10 772 l\nh\nS\n"},
            // Shapes of no size draw nothing.
            {"<rect width=\"0\" height=\"10\"/><circle r=\"0\"/><ellipse rx=\"5\" ry=\"0\"/>"
                + "<polygon points=\"1 2\"/><line/>",
                    ""},
        };
        for (String[] shape : shapes) {
            assertEquals(shape[1], draw("<svg width=\"100\" height=\"100\">" + shape[0] + "</svg>"), shape[0]);
        }
    }

    @Test
    void styleAttributesWinOverClassesWhichWinOverAttributes() throws Exception {
        String content = draw("<svg width=\"100\" height=\"100\"><defs><style>"
                + "/* the {colors} */ .red{fill:#ff0000} .blue, .other { fill: blue !important; stroke: red }"
                + "g .green{fill:green} .green:hover{fill:green}</style></defs>"
                + "<path d=\"M0 0 L10 0 L10 10 Z\" fill=\"yellow\" class=\"red\"/>"
                + "<path d=\"M0 0 L10 0 L10 10 Z\" class=\"blue red\" style=\"stroke: none\"/>"
                + "<path d=\"M0 0 L10 0 L10 10 Z\" class=\"red blue\" style=\"fill:yellow;stroke-width:3\"/>"
                + "<path d=\"M0 0 L10 0 L10 10 Z\" class=\"green\"/></svg>");
        StringBuilder fills = new StringBuilder();
        for (String line : content.split("\n")) {
            if (line.endsWith(" rg") || line.endsWith(" RG") || line.endsWith(" w")) {
                fills.append(fills.length() == 0 ? "" : "|").append(line);
            }
        }
        // The rules are applied in the order of the style sheet, whatever the
        // order of the classes, and one that is !important wins over the style;
        // .green is in no g, and a :hover is left out.
        assertEquals("1 0 0 rg|0 0 1 rg|1 0 0 RG|3 w|0 0 0 rg", fills.toString(), content);
    }

    @Test
    void colorsAreHexadecimalRGBNamesOrTheCurrentColor() throws Exception {
        String[][] fills = {
            {"fill=\"#F00\"", "1 0 0 rg"},
            {"fill=\"rgb(255, 0, 0)\"", "1 0 0 rg"},
            {"fill=\"rgb(100%,0%,0%)\"", "1 0 0 rg"},
            {"fill=\"RGBA(255 0 0 / 1)\"", "1 0 0 rg"},
            {"fill=\"Red\"", "1 0 0 rg"},
            {"fill=\"currentColor\" color=\"red\"", "1 0 0 rg"},
            {"fill=\"currentColor\"", "0 0 0 rg"},
            {"fill=\"url(#gradient) red\"", "1 0 0 rg"},
            {"fill=\"unknown\"", "0 0 0 rg"},
            {"fill=\"#zzzzzz\"", "0 0 0 rg"},
            {"fill=\"var(--none, var(--none, red))\"", "1 0 0 rg"},
            {"fill=\"rgb(nan, 0, 0)\"", "0 0 0 rg"},
            {"fill=\"rgb(inf, 0, 0)\"", "0 0 0 rg"},
            {"style=\"fill: currentColor; color: #0000ff\"", "0 0 1 rg"},
        };
        for (String[] fill : fills) {
            String content = draw("<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" " + fill[0]
                    + "/></svg>");
            assertTrue(content.startsWith(fill[1] + "\n"), fill[0] + " draws " + content);
        }
        // The current color is the color where the fill is used, not where it is set.
        String content = draw("<svg width=\"100\" height=\"100\" fill=\"currentColor\"><g color=\"red\">"
                + "<path d=\"M0 0 L10 0 L10 10 Z\"/></g></svg>");
        assertTrue(content.startsWith("1 0 0 rg\n"), content);
    }

    @Test
    void theEvenOddRuleFillsWithFStar() throws Exception {
        String content = draw("<svg width=\"100\" height=\"100\" style=\"fill-rule:evenodd\">"
                + "<path d=\"M0 0 H30 V30 H0 Z M10 10 H20 V20 H10 Z\"/><path d=\"M0 0 H30 V30 Z\" fill-rule=\"nonzero\"/></svg>");
        assertEquals(1, content.split("\nf\\*\n", -1).length - 1, content);
        assertTrue(content.endsWith("\nf\n"), content);
    }

    @Test
    void opacityIsSetInAGraphicsStateOfThePathsOwn() throws Exception {
        String content = draw("<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" opacity=\"0.5\"/>"
                + "<path d=\"M0 0 L10 0 L10 10 Z\"/></svg>");
        assertEquals(
                "q\n/GS1 gs\n0 0 0 rg\n0 792 m\n10 792 l\n10 782 l\nf\nQ\n0 0 0 rg\n0 792 m\n10 792 l\n10 782 l\nf\n",
                content);
        // The opacity of a group multiplies those of its paths, and a fill or a
        // stroke of no opacity is not drawn.
        SVGImage image = image("<svg width=\"100\" height=\"100\"><g opacity=\"0.5\"><g style=\"opacity:50%\">"
                + "<path d=\"M0 0 L10 0 L10 10 Z\" fill-opacity=\"0.5\" stroke=\"red\" stroke-opacity=\"0\"/></g></g></svg>");
        SVGPath path = image.paths.get(0);
        assertEquals(0.125f, path.fillAlpha, 0f);
        assertEquals(0f, path.strokeAlpha, 0f);
        assertEquals(-1, path.stroke);
    }

    @Test
    void lineCapsAndJoinsAreSetInAGraphicsStateOfThePathsOwn() throws Exception {
        String content = draw("<svg width=\"100\" height=\"100\" stroke-linecap=\"round\" stroke-linejoin=\"bevel\">"
                + "<path d=\"M0 0 L10 0\" stroke=\"red\" fill=\"none\"/><path d=\"M0 0 L10 0 L10 10 Z\"/></svg>");
        assertEquals("q\n1 J\n2 j\n1 0 0 RG\n1 w\n0 792 m\n10 792 l\nS\nQ\n0 0 0 rg\n0 792 m\n10 792 l\n10 782 l\nf\n",
                content);
    }

    @Test
    void theContentOfDefsAndOfWhatIsNotDisplayedIsNotDrawn() throws Exception {
        String content = draw("<svg width=\"100\" height=\"100\">"
                + "<defs><path d=\"M0 0 L10 0 L10 10 Z\"/></defs>"
                + "<clipPath><rect width=\"10\" height=\"10\"/></clipPath>"
                + "<symbol><circle r=\"5\"/></symbol>"
                + "<g display=\"none\"><path d=\"M0 0 L10 0 L10 10 Z\"/></g>"
                + "<g style=\"display:none\"><path d=\"M0 0 L10 0 L10 10 Z\" display=\"inline\"/></g>"
                + "<path d=\"M20 20 L30 20 L30 30 Z\"/></svg>");
        assertEquals("0 0 0 rg\n20 772 m\n30 772 l\n30 762 l\nf\n", content);
    }

    @Test
    void attributesOfOtherNamespacesAreLeftOut() throws Exception {
        String content = draw(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:x=\"urn:x\" width=\"100\" height=\"100\">"
                + "<path d=\"M0 0 L10 0 L10 10 Z\" x:fill=\"red\" x:transform=\"scale(2)\"/></svg>");
        assertEquals("0 0 0 rg\n0 792 m\n10 792 l\n10 782 l\nf\n", content);
    }

    @Test
    void theViewBoxScalesTheStrokesAndKeepsItsProportions() throws Exception {
        // The viewBox is scaled by 10 to fit the height, and centered across.
        String content = draw("<svg width=\"200\" height=\"100\" viewBox=\"0 0 10 10\">"
                + "<path d=\"M0 0 L10 10\" stroke=\"red\" fill=\"none\"/></svg>");
        assertEquals("1 0 0 RG\n10 w\n50 792 m\n150 692 l\nS\n", content);
        String[][] aspects = {
            {"xMinYMin", "0 792 m\n100 692 l\n"},
            {"xMaxYMax meet", "100 792 m\n200 692 l\n"},
            {"defer xMidYMid", "50 792 m\n150 692 l\n"},
            {"xMidYMin slice", "20 w\n0 792 m\n200 592 l\n"},  // Covers it, from the top
            // The pen of the stroke is as much wider than it is high as the image
            {"none", "14.14 w\nq\n1.41421 0 0 0.70711 0 231.97 cm\n0 792 m\n141.42 650.58 l\nS\nQ\n"},
        };
        for (String[] aspect : aspects) {
            content = draw("<svg width=\"200\" height=\"100\" viewBox=\"0 0 10 10\" preserveAspectRatio=\""
                    + aspect[0] + "\"><path d=\"M0 0 L10 10\" stroke=\"red\" fill=\"none\"/></svg>");
            assertTrue(content.contains(aspect[1]), aspect[0] + " draws " + content + ", not " + aspect[1]);
        }
    }

    @Test
    void aSizeThatIsNotGivenIsInTheProportionsOfTheViewBox() throws Exception {
        String[] svgs = {
            "<svg width=\"48\" viewBox=\"0 0 960 480\"/>",
            "<svg height=\"24\" viewBox=\"0 0 960 480\"/>",
            "<svg width=\"10%\" viewBox=\"0 0 960 480\"/>",
            "<svg width=\"100\" height=\"50\" viewBox=\"0 0 960 480\"/>",
        };
        float[][] sizes = {{48f, 24f}, {48f, 24f}, {960f, 480f}, {100f, 50f}};
        for (int i = 0; i < svgs.length; i++) {
            SVGImage image = image(svgs[i]);
            assertEquals(sizes[i][0], image.getWidth(), 0f, svgs[i]);
            assertEquals(sizes[i][1], image.getHeight(), 0f, svgs[i]);
        }
    }

    @Test
    void scalingScalesTheStrokes() throws Exception {
        SVGImage image = image(
                "<svg width=\"100\" height=\"50\"><path d=\"M10 10 L90 40\" stroke=\"red\" stroke-width=\"4\"/></svg>");
        image.scaleBy(0.5f);
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        image.setLocation(0f, 0f);
        image.drawOn(page);
        String content = TestSupport.content(page);
        assertTrue(content.contains("1 0 0 RG\n2 w\n"), content);
    }

    @Test
    void valuesThatCannotBeReadAreLeftOut() throws Exception {
        String content = draw("<svg width=\"100\" height=\"100\" viewBox=\"0,0,100,100\" stroke-width=\"3\">"
                + "<path d=\"M0 0 L10 0\" fill=\"none\" stroke=\"red\" stroke-width=\"calc(1px + 1px)\" opacity=\"half\"/>"
                + "<rect width=\"Inf\" height=\"10\" stroke-width=\"NaN\"/><polygon points=\"0 0 1e999 1 2 2\"/></svg>");
        assertEquals("1 0 0 RG\n3 w\n0 792 m\n10 792 l\nS\n", content);
    }

    @Test
    void drawsTheSeedOfTheFuzzTestOfGroupsTransformsShapesAndStyles() throws Exception {
        // The seed of the Go port's fuzz test for what drawing programs write.
        String content = drawAsItIs(
                "<svg width=\"100\" height=\"50\" viewBox=\"0 0 200 100\" preserveAspectRatio=\"xMinYMax slice\">"
                + "<style>.a{fill:rgb(10%,20,30);stroke:currentColor;stroke-width:2px} .b{opacity:.5}</style>"
                + "<g transform=\"translate(10,5) rotate(30 5 5) skewX(10)\" color=\"blue\" class=\"a\" fill-rule=\"evenodd\">"
                + "<rect x=\"1\" y=\"2\" width=\"30\" height=\"20\" rx=\"4\" class=\"b\"/><circle cx=\"50\" cy=\"20\" r=\"8\"/>"
                + "<ellipse cx=\"80\" cy=\"20\" rx=\"10\" ry=\"5\" style=\"fill-opacity:0.3;stroke-linecap:round\"/>"
                + "<line x1=\"0\" y1=\"40\" x2=\"90\" y2=\"45\" stroke-linejoin=\"bevel\"/>"
                + "<polyline points=\"0,50 10,60 20,50\"/><polygon points=\"30 50 40 60 50 50\"/></g>"
                + "<defs><path d=\"M0 0 L5 5\"/></defs><g display=\"none\"><rect width=\"5\" height=\"5\"/></g></svg>");
        // Every shape but the line, which has no inside, is filled with the
        // even-odd rule; the first is in a group, for its opacity.
        assertEquals(4, content.split("\n[fB]\\*\n", -1).length - 1, content);
        // The slice draws past the size of the image, which cuts it off.
        assertTrue(content.contains("q\n0 792 m\n100 792 l\n100 742 l\n0 742 l\nW\nn\n"
                + "q\n/GS1 gs\n/Fm"), content);
    }

    @Test
    void drawsTheSeedOfTheFuzzTestOfGradients() throws Exception {
        // The seed of the Go port's fuzz test for gradients: linear and radial,
        // their units, transforms, spreads, stops and hrefs, and a fill that
        // inherits one.
        String content = draw("<svg width=\"100\" height=\"100\" viewBox=\"0 0 50 50\"><defs>"
                + "<linearGradient id=\"a\" x1=\"0.2\" x2=\"0.4\" y2=\"0.3\" spreadMethod=\"reflect\">"
                + "<stop offset=\"0\" stop-color=\"red\"/>"
                + "<stop offset=\"50%\" stop-color=\"#0f0\" stop-opacity=\"0.5\"/>"
                + "<stop offset=\"0.5\" stop-color=\"blue\"/><stop offset=\"1\" style=\"stop-color:navy\"/>"
                + "</linearGradient>"
                + "<radialGradient id=\"b\" href=\"#a\" cx=\"20\" cy=\"20\" r=\"15\" fx=\"10\" fr=\"2\""
                + " gradientUnits=\"userSpaceOnUse\""
                + " gradientTransform=\"rotate(20) scale(1 0.5)\" spreadMethod=\"repeat\"/></defs>"
                + "<rect x=\"5\" y=\"5\" width=\"20\" height=\"10\" fill=\"url(#a)\"/>"
                + "<g fill=\"url(#b)\" transform=\"skewX(15)\"><circle cx=\"30\" cy=\"30\" r=\"12\"/>"
                + "<path d=\"M0 40 C10 50 20 30 30 45 Z\" fill-rule=\"evenodd\"/></g></svg>");
        // The rect, the circle and the path, each a shading of its own
        assertTrue(content.contains("/Sh1 sh\n") && content.contains("/Sh2 sh\n") && content.contains("/Sh3 sh\n"),
                content);
        assertTrue(content.contains("W*\nn\n"), content);
    }

    @Test
    void aSizeOrATransformTooLargeForAFloatDrawsNothing() throws Exception {
        // A PDF holds numbers below 2^31 and no infinity: a size of inf is no
        // size, and a path a transform takes out of that range is not drawn.
        SVGImage image = new SVGImage(new ByteArrayInputStream(
                "<svg width=\"inf\" height=\"nan\" viewBox=\"0 0 100 50\"/>".getBytes(StandardCharsets.UTF_8)));
        assertEquals(100f, image.getWidth());
        assertEquals(50f, image.getHeight());
        String content = draw(
                "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" transform=\"scale(1e30)\"/>"
                + "<path d=\"M0 0 L10 0\" stroke=\"red\" transform=\"scale(1e20 1)\"/><path d=\"M0 0 L10 0 L10 10 Z\"/></svg>");
        assertEquals("0 0 0 rg\n0 792 m\n10 792 l\n10 782 l\nf\n", content);
    }

    @Test
    void aSkewOfNinetyDegreesIsNotRead() throws Exception {
        for (String transform : new String[] {"skewX(90)", "skewY(-270)"}) {
            String content = draw("<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" transform=\""
                    + transform + "\"/></svg>");
            assertEquals("0 0 0 rg\n0 792 m\n10 792 l\n10 782 l\nf\n", content, transform);
        }
    }

    private static int curves(String content) {
        int count = 0;
        for (int i = content.indexOf(" c\n"); i != -1; i = content.indexOf(" c\n", i + 1)) {
            count++;
        }
        return count;
    }

    @Test
    void readsTheNumbersOfSVG() throws Exception {
        for (String number : new String[] {"5.", ".5", "-.5", "+5", "-0.5e+2", "5E-1", "007"}) {
            String svg = "<svg width=\"100\" height=\"100\"><path d=\"M 0 0 L " + number + " 5\"/></svg>";
            new SVGImage(new ByteArrayInputStream(svg.getBytes(StandardCharsets.UTF_8)));
        }
    }

    @Test
    void drawsPathDataUpToANumberThatIsNotOne() throws Exception {
        // The numbers the fuzzers made of path data: drawn up to them, in the
        // four ports, where Java failed with a NumberFormatException (found by
        // the fuzz replay, 8 October 2026).
        // And the numbers one language reads and the others do not, left out by
        // SVG's grammar in the four (the review of 9 October 2026).
        for (String number : new String[] {"-.", ".", "2.@5", "1d775", "1e40", "-1e40", "0x1p3", "1_0", "1f", "1e"}) {
            String content = draw("<svg width=\"100\" height=\"100\"><path d=\"M 0 0 L 9 0 9 9 " + number
                    + " 5\"/></svg>");
            assertEquals("0 0 0 rg\n0 792 m\n9 792 l\n9 783 l\nf\n", content, number);
        }
    }

    // The style sheet applies MAX_APPLIED declarations at most: N copies of a
    // rule for a class and N elements of it took seconds; and an element of
    // many classes is linear (review of 17 October 2026)
    @Test
    void aStyleSheetAppliesALimitedNumberOfDeclarations() throws Exception {
        StringBuilder svg = new StringBuilder("<svg viewBox=\"0 0 10 10\"><style>");
        for (int i = 0; i < 2300; i++) {
            svg.append(".a{fill:red}");
        }
        svg.append("</style>");
        for (int i = 0; i < 2300; i++) {
            svg.append("<g class=\"a\"/>");
        }
        svg.append("</svg>");
        Exception e = org.junit.jupiter.api.Assertions.assertThrows(Exception.class,
                () -> new SVGImage(new ByteArrayInputStream(svg.toString().getBytes(StandardCharsets.UTF_8))));
        assertTrue(e.getMessage().contains("applies more than 5000000 declarations"), e.getMessage());

        StringBuilder classes = new StringBuilder(
                "<svg viewBox=\"0 0 10 10\"><style>.c1{fill:red}</style><path class=\"");
        for (int i = 0; i < 50000; i++) {
            classes.append('c').append(i).append(' ');
        }
        classes.append("\" d=\"M0 0L5 5\"/></svg>");
        long start = System.nanoTime();
        new SVGImage(new ByteArrayInputStream(classes.toString().getBytes(StandardCharsets.UTF_8)));
        assertTrue(System.nanoTime() - start < 5_000_000_000L, "50,000 classes took too long");
    }

    // A number of an attribute is written in decimal: a hexadecimal one, as
    // 0x1p3, or one with underscores, as 1_000, is none of SVG's, and is not
    // read in any port (review of 17 October 2026)
    @Test
    void aNumberOfAnAttributeIsWrittenInDecimal() {
        for (String text : new String[] {"0x1p3", "1_000", "0x10", "1f"}) {
            org.junit.jupiter.api.Assertions.assertThrows(NumberFormatException.class,
                    () -> SVGState.parseNumber(text, false), text);
        }
        assertEquals(1000.0, SVGState.parseNumber("1e3", false));
        assertEquals(0.5, SVGState.parseNumber("+.5", false));
        assertEquals(Double.NEGATIVE_INFINITY, SVGState.parseNumber("-inf", false));
        assertTrue(Double.isNaN(SVGState.parseNumber("NaN", false)));
    }

    // The text of a chart: text and tspan elements, placed as a browser
    // places them, in the fonts PDFjet carries unless a font is set.

    @Test
    void drawsATextAtItsXAndY() throws Exception {
        String content = draw(
                "<svg width=\"200\" height=\"100\"><text x=\"10\" y=\"20\" font-size=\"12\">Hi</text></svg>");
        assertTrue(content.contains(" 12 Tf\n1 0 0 1 10 772 Tm\n<"), content);
        assertTrue(content.contains("> Tj\nET\n"), content);    // IBM Plex Sans, embedded
        assertFalse(content.contains("W\n"), content);   // Inside the image: nothing is cut off
    }

    @Test
    void anAnchorMovesTheTextByItsWidthAndDyIsInEm() throws Exception {
        // Hi is 957 thousandths of an em wide in IBM Plex Sans: 11.484 at 12.
        String content = draw("<svg width=\"200\" height=\"100\"><text x=\"100\" y=\"20\" dy=\"0.5em\" "
                + "font-size=\"12\" text-anchor=\"end\">Hi</text></svg>");
        assertTrue(content.contains("1 0 0 1 88.52 766 Tm\n"), content);
    }

    @Test
    void theTextAndTheTspansAreDrawnInTheOrderOfTheDocument() throws Exception {
        String content = draw("<svg width=\"200\" height=\"100\"><text x=\"0\" y=\"20\">"
                + " A <tspan font-weight=\"bold\">B</tspan>C<title>not drawn</title></text></svg>");
        // Three runs: "A " (the space at the start left out), the bold B in
        // IBM Plex Sans Bold, and C; the title is not drawn
        assertEquals(3, content.split(" Tj\n", -1).length - 1, content);
        String[] fonts = content.split(" 16 Tf\n");
        assertEquals(4, fonts.length, content);
        String regular = fonts[0].substring(fonts[0].lastIndexOf('/'));
        assertFalse(fonts[1].endsWith(regular), content);
        assertTrue(fonts[2].endsWith(regular), content);
    }

    @Test
    void aTspanWithAnXOrAYStartsAChunkAnchoredOnItsOwn() throws Exception {
        String content = draw("<svg width=\"200\" height=\"100\"><text text-anchor=\"middle\" "
                + "transform=\"translate(100,50)\" font-size=\"10\"><tspan y=\"-0.4em\">Go</tspan>"
                + "<tspan x=\"0\" y=\"0.7em\">12%</tspan></text></svg>");
        // Go is 1255 thousandths of an em, and 12% 2127.
        assertTrue(content.contains("1 0 0 1 93.72 746 Tm\n"), content);
        assertTrue(content.contains("1 0 0 1 89.36 735 Tm\n"), content);
    }

    @Test
    void theFontShorthandSetsTheSizeAndTheWeight() throws Exception {
        String content = draw("<svg width=\"200\" height=\"100\" style=\"font: bold 10px sans-serif\">"
                + "<text y=\"20\">A</text><text y=\"40\" font-weight=\"400\">B</text></svg>");
        assertEquals(2, content.split(" 10 Tf\n", -1).length - 1, content);
        assertTrue(content.indexOf("/F") != content.lastIndexOf("/F"), content);
    }

    @Test
    void aCoreFontDrawsTheMinusSignAsAHyphenMinus() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        image("<svg width=\"200\" height=\"100\"><text y=\"20\">\u22125</text></svg>")
                .setFont(new Font(pdf, CoreFont.HELVETICA)).drawOn(page);
        assertTrue(TestSupport.content(page).contains("[<2D35>] TJ"), TestSupport.content(page));
    }

    @Test
    void theFamilyTheWeightAndTheStyleChooseTheFontPDFjetCarries() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        image("<svg width=\"200\" height=\"100\">"
                + "<text y=\"10\" font-family=\"'Times New Roman', serif\" font-weight=\"600\" font-style=\"italic\">a</text>"
                + "<text y=\"20\" style=\"font: bold 10px Courier, monospace\">b</text>"
                + "<text y=\"30\" font-family=\"Unknown, Arial\">c</text>"
                + "<text y=\"40\" font-family=\"Unknown\" font-weight=\"bolder\">d</text></svg>").drawOn(page);
        // Another image draws in the same fonts of the document, not new ones
        image("<svg width=\"200\" height=\"100\"><text y=\"10\" font-family=\"Georgia\" "
                + "font-weight=\"600\" font-style=\"oblique\">e</text></svg>").drawOn(page);
        assertEquals(new java.util.TreeSet<String>(java.util.Arrays.asList(
                "IBMPlexSerif/IBMPlexSerif-SemiBoldItalic.otf", "CascadiaMono/CascadiaMono-Bold.otf",
                "IBMPlexSans/IBMPlexSans-Regular.otf", "IBMPlexSans/IBMPlexSans-Bold.otf")),
                new java.util.TreeSet<String>(pdf.bundledFonts.keySet()));
    }

    @Test
    void aStrokeBeforeTheFillDrawsAHaloUnderTheText() throws Exception {
        String content = draw("<svg width=\"200\" height=\"100\"><text y=\"20\" stroke=\"white\" stroke-width=\"3\" "
                + "stroke-linejoin=\"round\" paint-order=\"stroke\">A</text></svg>");
        int stroke = content.indexOf("1 Tr\n");
        int fill = content.indexOf("0 Tr\n");
        assertTrue(stroke > 0 && fill > stroke, content);
        assertTrue(content.contains("1 1 1 RG\n3 w\n"), content);
    }

    @Test
    void aSetFontDrawsTheText() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = new Font(pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        SVGImage image = image("<svg width=\"200\" height=\"100\"><text y=\"20\" font-weight=\"bold\">Hi</text></svg>");
        image.setFont(font);    // The bold text too, as no bold font is set
        image.drawOn(page);
        String content = TestSupport.content(page);
        assertTrue(content.contains("> Tj\n"), content);
        assertFalse(content.contains("TJ"), content);
    }

    @Test
    void theTextOfADocumentOfPDFAOrPDFUAIsInEmbeddedFonts() throws Exception {
        // The fonts PDFjet carries are embedded, so the text needs no font set
        String svg = "<svg width=\"200\" height=\"100\"><text y=\"20\">A</text></svg>";
        for (Compliance compliance : new Compliance[] {Compliance.PDF_A_3B, Compliance.PDF_UA_1}) {
            PDF pdf = new PDF(new ByteArrayOutputStream(), compliance);
            pdf.setTitle("SVG");
            Page page = new Page(pdf, Letter.PORTRAIT);
            image(svg).setAltDescription("A").drawOn(page);
            pdf.complete();
        }
    }

    @Test
    void aDashArrayOfAnOddNumberOfLengthsIsRepeated() throws Exception {
        String content = draw("<svg width=\"200\" height=\"100\"><path d=\"M0 10 L100 10\" stroke=\"red\" "
                + "stroke-dasharray=\"4, 2 1\" stroke-dashoffset=\"1\"/>"
                + "<path d=\"M0 20 L100 20\" stroke=\"red\" stroke-dasharray=\"0 0\"/>"
                + "<path d=\"M0 30 L100 30\" stroke=\"red\" stroke-dasharray=\"4 -2\"/></svg>");
        assertTrue(content.contains("q\n[4 2 1 4 2 1] 1 d\n"), content);
        assertEquals(1, content.split(" d\n", -1).length - 1, content);    // The others are solid
    }

    @Test
    void aUseDrawsTheElementItNamesMovedByItsXAndY() throws Exception {
        String content = draw("<svg xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"200\" height=\"100\">"
                + "<defs><rect id=\"r\" width=\"10\" height=\"10\"/><symbol id=\"s\"><circle r=\"2\"/></symbol></defs>"
                + "<use href=\"#r\" x=\"20\" y=\"30\" fill=\"red\"/><use xlink:href=\"#s\" x=\"50\" y=\"50\"/>"
                + "<g id=\"loop\"><use href=\"#loop\"/></g></svg>");
        assertTrue(content.startsWith("1 0 0 rg\n20 762 m\n30 762 l\n"), content);
        assertTrue(content.contains("\n52 742 m\n"), content);
    }

    @Test
    void usesOfUsesThatDrawTooManyElementsThrow() {
        StringBuilder svg = new StringBuilder(
                "<svg width=\"10\" height=\"10\"><rect id=\"g0\" width=\"1\" height=\"1\"/>");
        for (int level = 1; level <= 7; level++) {
            svg.append("<g id=\"g").append(level).append("\">");
            for (int i = 0; i < 10; i++) {
                svg.append("<use href=\"#g").append(level - 1).append("\"/>");
            }
            svg.append("</g>");
        }
        svg.append("</svg>");
        assertThrows(IllegalArgumentException.class, () -> image(svg.toString()));
    }

    @Test
    void aMarkerIsDrawnAtTheEndTurnedWithThePath() throws Exception {
        String content = draw("<svg width=\"200\" height=\"100\"><defs><marker id=\"m\" markerWidth=\"4\" "
                + "markerHeight=\"4\" orient=\"auto\" refX=\"1\"><rect width=\"2\" height=\"1\"/></marker></defs>"
                + "<path d=\"M10 10 L10 50\" stroke=\"black\" stroke-width=\"2\" marker-end=\"url(#m)\"/></svg>");
        // Turned 90 degrees down the path and twice the size, for the stroke
        // width: from 10, 48 to 8, 52.
        assertTrue(content.contains(
                "B\nq\n10 744 m\n10 736 l\n2 736 l\n2 744 l\nh\nW\nn\n10 744 m\n10 740 l\n8 740 l\n8 744 l\nf\nQ\n"),
                content);
    }

    @Test
    void aClipPathCutsOffWhatIsOutsideIt() throws Exception {
        String content = draw("<svg width=\"200\" height=\"100\"><clipPath id=\"c\"><rect width=\"50\" height=\"50\"/>"
                + "</clipPath><g clip-path=\"url(#c)\" transform=\"translate(10,0)\"><rect x=\"10\" y=\"10\" width=\"80\" "
                + "height=\"20\"/></g><clipPath id=\"none\"/><rect width=\"5\" height=\"5\" clip-path=\"url(#none)\"/></svg>");
        // The clip path is in the user space of the group, moved with it.
        assertEquals("q\n10 792 m\n60 792 l\n60 742 l\n10 742 l\nh\nW\nn\n"
                + "0 0 0 rg\n20 782 m\n100 782 l\n100 762 l\n20 762 l\nf\nQ\n", content);
    }

    // An SVG of a chain of use elements, flat in the file.
    private static String useChain(int links) {
        StringBuilder svg = new StringBuilder(
                "<svg width=\"10\" height=\"10\"><defs><rect id=\"u0\" width=\"1\" height=\"1\"/>");
        for (int i = 1; i <= links; i++) {
            svg.append("<use id=\"u").append(i).append("\" href=\"#u").append(i - 1).append("\"/>");
        }
        return svg.append("</defs><use href=\"#u").append(links).append("\"/></svg>").toString();
    }

    // An SVG of elements nested levels deep in the svg element, around the content.
    private static String nested(String open, String end, String content, int levels) {
        StringBuilder svg = new StringBuilder("<svg width=\"10\" height=\"10\">");
        for (int i = 0; i < levels; i++) {
            svg.append(open);
        }
        svg.append(content);
        for (int i = 0; i < levels; i++) {
            svg.append(end);
        }
        return svg.append("</svg>").toString();
    }

    // An SVG of markers each drawn by a path in the one before it.
    private static String markerChain(int links) {
        StringBuilder svg = new StringBuilder("<svg width=\"10\" height=\"10\">");
        for (int i = 0; i < links; i++) {
            svg.append("<marker id=\"m").append(i).append("\"><path d=\"M0 0 L1 1\" stroke=\"red\" marker-end=\"url(#m")
                    .append(i + 1).append(")\"/></marker>");
        }
        svg.append("<marker id=\"m").append(links).append("\"><rect width=\"1\" height=\"1\"/></marker>");
        return svg.append("<path d=\"M0 0 L1 1\" stroke=\"red\" marker-end=\"url(#m0)\"/></svg>").toString();
    }

    private static SVGImage read(String svg) throws Exception {
        return new SVGImage(new ByteArrayInputStream(svg.getBytes(StandardCharsets.UTF_8)));
    }

    private static String tspans(int levels) {
        return nested("<g>", "</g>", "<text>a" + nested("<tspan>b", "</tspan>", "", levels)
                .replace("<svg width=\"10\" height=\"10\">", "").replace("</svg>", "") + "</text>", 2);
    }

    @Test
    void theDepthOfWhatIsDrawnIsLimitedOnASmallStack() throws Exception {
        Throwable[] failure = new Throwable[1];
        Thread thread = new Thread(null, () -> {
            try {
                read(useChain(22));
                read(markerChain(14));
                read(nested("<g>", "</g>", "<rect width=\"1\" height=\"1\"/>", 46));
                read(tspans(43));
                for (String svg : new String[] {
                        useChain(23), useChain(2000), markerChain(15), tspans(44),
                        nested("<g>", "</g>", "<rect width=\"1\" height=\"1\"/>", 47), nested("<g>", "</g>", "",
                        250)}) {
                    IllegalArgumentException e = assertThrows(IllegalArgumentException.class, () -> read(svg));
                    assertTrue(e.getMessage().contains("deep"), e.getMessage());
                }
            } catch (Throwable e) {
                failure[0] = e;
            }
        }, "svg", 512*1024);
        thread.start();
        thread.join();
        if (failure[0] != null) {
            throw new AssertionError(failure[0]);
        }
    }

    @Test
    void manyGradientsOfOneGradientOfManyStopsAreReadOnce() throws Exception {
        final int count = 5000;
        Map<Integer, String> svgs = new HashMap<Integer, String>();
        for (int n : new int[] {count, 2*count}) {
            StringBuilder svg = new StringBuilder("<svg width=\"10\" height=\"10\"><linearGradient id=\"s\">");
            for (int i = 0; i < n; i++) {
                svg.append("<stop stop-color=\"red\"/>");
            }
            svg.append("</linearGradient>");
            for (int i = 0; i < n; i++) {
                svg.append("<linearGradient id=\"g").append(i).append("\" href=\"#s\"/>");
            }
            svg.append("<rect width=\"5\" height=\"5\" fill=\"url(#g7)\"/></svg>");
            svgs.put(n, svg.toString());
        }
        String[] content = new String[1];
        TestSupport.assertLinearTime(count, n -> content[0] = draw(svgs.get(n)));
        assertTrue(content[0].startsWith("1 0 0 rg\n"), content[0]);
    }

    private static String repeat(String text, int count) {
        StringBuilder repeated = new StringBuilder();
        for (int i = 0; i < count; i++) {
            repeated.append(text);
        }
        return repeated.toString();
    }

    private static String polygon(int points) {
        return "<polygon id=\"p\" points=\"" + repeat("0,0 1,1 ", points/2) + "\"/>";
    }

    @Test
    void theOperationsDrawnAgainAreLimited() throws Exception {
        String clipped = "<svg width=\"10\" height=\"10\"><clipPath id=\"c\">" + polygon(10000) + "</clipPath>";
        for (String svg : new String[] {
                "<svg width=\"10\" height=\"10\"><defs>" + polygon(10000) + "</defs>"
                        + repeat("<use href=\"#p\"/>", 1000) + "</svg>",
                clipped + repeat("<g clip-path=\"url(#c)\"/>", 1000) + "</svg>",
                clipped + "<g clip-path=\"url(#c)\">" + repeat("<rect width=\"1\" height=\"1\"/>", 1000) + "</g></svg>",
                clipped + "<g clip-path=\"url(#c)\"><text>" + repeat("<tspan>a</tspan>", 1000) + "</text></g></svg>",
                "<svg width=\"10\" height=\"10\"><defs><text id=\"p\">" + repeat("a", 10000) + "</text></defs>"
                        + repeat("<use href=\"#p\"/>", 1000) + "</svg>",
                "<svg width=\"10\" height=\"10\"><clipPath id=\"c\"><text>" + repeat("a", 1000)
                        + "</text></clipPath><g clip-path=\"url(#c)\">" + repeat("<rect width=\"1\" height=\"1\"/>",
                                5000) + "</g></svg>",
                "<svg width=\"10\" height=\"10\"><clipPath id=\"c\"><text>a" + repeat("<tspan/>", 100000)
                        + "</text></clipPath>" + repeat("<g clip-path=\"url(#c)\"/>", 100) + "</svg>",
                nested("<svg width=\"1\" height=\"1\">", "</svg>", repeat("<rect width=\"1\" height=\"1\"/>", 20000),
                45)}) {
            IllegalArgumentException e = assertThrows(IllegalArgumentException.class, () -> read(svg));
            assertTrue(e.getMessage().contains("path operations"), e.getMessage());
        }
        // A file drawn once is not counted, however large
        read("<svg width=\"10\" height=\"10\">" + repeat(polygon(10000), 500) + "</svg>");
        read("<svg width=\"10\" height=\"10\"><defs>" + polygon(1000) + "</defs>"
                + repeat("<use href=\"#p\"/>", 1000) + "</svg>");
    }

    @Test
    void aUseInAClipPathDrawsTheShapeItNames() throws Exception {
        {
            String content = draw(
                    "<svg width=\"200\" height=\"100\"><defs><rect id=\"r\" width=\"50\" height=\"50\"/></defs><clipPath id=\"c\"><use href=\"#r\" x=\"5\" y=\"5\" transform=\"translate(10,0)\"/></clipPath><g clip-path=\"url(#c)\"><rect x=\"10\" y=\"10\" width=\"80\" height=\"20\"/></g></svg>");
            assertEquals(
                    "q\n15 787 m\n65 787 l\n65 737 l\n15 737 l\nh\nW\nn\n0 0 0 rg\n10 782 m\n90 782 l\n90 762 l\n10 762 l\nf\nQ\n", content);
        }
        {
            String content = draw(
                    "<svg width=\"200\" height=\"100\"><clipPath id=\"c\"><use href=\"#missing\"/></clipPath><rect width=\"5\" height=\"5\" clip-path=\"url(#c)\"/></svg>");
            assertEquals("", content);
        }
    }

    @Test
    void theClipRuleOfAClipPathIsDrawn() throws Exception {
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><clipPath id=\"c\"><path clip-rule=\"evenodd\" d=\"M0 0 H50 V50 H0 Z\"/></clipPath><rect width=\"5\" height=\"5\" clip-path=\"url(#c)\"/></svg>");
            assertTrue(content.contains("h\nW*\nn\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><clipPath id=\"c\" style=\"clip-rule:evenodd\"><rect width=\"50\" height=\"50\"/></clipPath><rect width=\"5\" height=\"5\" clip-path=\"url(#c)\"/></svg>");
            assertTrue(content.contains("h\nW*\nn\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><clipPath id=\"c\"><rect width=\"50\" height=\"50\"/></clipPath><rect width=\"5\" height=\"5\" clip-path=\"url(#c)\"/></svg>");
            assertTrue(content.contains("h\nW\nn\n"), content);
        }
    }

    @Test
    void aTextInAClipPathClips() throws Exception {
        String content = draw(
                "<svg width=\"100\" height=\"100\"><clipPath id=\"c\"><text x=\"10\" y=\"20\" font-size=\"12\">Hi</text></clipPath><rect width=\"50\" height=\"50\" clip-path=\"url(#c)\"/></svg>");
        assertTrue(content.startsWith("q\nBT\n7 Tr\n/"), content);
        assertTrue(content.contains(" 12 Tf\n1 0 0 1 10 772 Tm\n<"), content);
        assertTrue(content.contains("> Tj\nET\n0 0 0 rg\n0 792 m\n"), content);
        assertTrue(content.endsWith("f\nQ\n"), content);
        assertFalse(content.contains("W\n"), content);
        // A text drawn in it is drawn in the mode of its own.
        content = draw(
                "<svg width=\"100\" height=\"100\"><clipPath id=\"c\"><text y=\"20\">Hi</text></clipPath><text y=\"20\" clip-path=\"url(#c)\">Hi</text></svg>");
        assertTrue(content.contains("0 Tr\n1 0 0 1 0 772 Tm\n"), content);
        // All the texts are in one text object, each with its transform.
        content = draw(
                "<svg width=\"100\" height=\"100\"><clipPath id=\"c\" transform=\"translate(5,0)\"><text x=\"1\" y=\"20\">a<tspan x=\"1\" y=\"40\" font-weight=\"bold\">b</tspan></text><text x=\"1\" y=\"60\" transform=\"scale(2)\">c</text></clipPath><rect width=\"50\" height=\"50\" clip-path=\"url(#c)\"/></svg>");
        assertEquals(2, content.split("BT\n", -1).length, content);
        assertEquals(4, content.split("> Tj\n", -1).length, content);
        assertEquals(4, content.split(" Tf\n", -1).length, content);
        assertTrue(content.contains("1 0 0 1 6 772 Tm\n"), content);
        assertTrue(content.contains("1 0 0 1 6 752 Tm\n"), content);
        assertTrue(content.contains("2 0 0 2 7 672 Tm\n"), content);
        // A use names a text.
        content = draw(
                "<svg width=\"100\" height=\"100\"><defs><text id=\"t\" y=\"20\">Hi</text></defs><clipPath id=\"c\"><use href=\"#t\" x=\"5\"/></clipPath><rect width=\"50\" height=\"50\" clip-path=\"url(#c)\"/></svg>");
        assertTrue(content.contains("1 0 0 1 5 772 Tm\n"), content);
        // Shapes and texts: a PDF cannot have them in one path, and a mask draws them.
        String both = "<clipPath id='c'><text y='20'>Hi</text><rect width='5' height='5'/></clipPath>"
                + "<rect width='50' height='50' clip-path='url(#c)'/>";
        String[] drawn = SVGMaskTest.maskPDF(both, Compliance.PDF_1_7);
        List<String> forms = SVGMaskTest.forms(drawn[1]);
        assertFalse(drawn[0].contains("W\n"), drawn[0]);
        assertTrue(drawn[0].contains("/SM"), drawn[0]);
        assertEquals(2, forms.size());
        assertTrue(forms.get(0).contains("BT\n"), forms.get(0));
        assertTrue(forms.get(0).contains("787 l\nf\n"), forms.get(0));
        // PDF/A-1 has none, and there the shapes stay
        content = SVGMaskTest.maskPDF(both, Compliance.PDF_A_1A)[0];
        assertFalse(content.contains(" Tr\n"), content);
        assertTrue(content.contains("h\nW\nn\n"), content);
        // With no glyph it clips all away; out of the range of a PDF nothing is drawn.
        for (String text : new String[] {"<text y=\"20\"> </text>", "<text y=\"20\" font-size=\"0\">Hi</text>",
                "<text y=\"20\" display=\"none\">Hi</text>", "<text y=\"20\" visibility=\"hidden\">Hi</text>",
                "<text y=\"20\"><tspan visibility=\"hidden\">Hi</tspan></text>",
                "<text y=\"20\" transform=\"scale(0)\">Hi</text>",
                "<text y=\"20\" transform=\"scale(1e30)\">Hi</text>"}) {
            assertEquals("", draw("<svg width=\"100\" height=\"100\"><clipPath id=\"c\">" + text
                    + "</clipPath><rect width=\"50\" height=\"50\" clip-path=\"url(#c)\"/></svg>"), text);
        }
        // In the fill of no color, too: a clip path takes the shape of the glyphs.
        content = draw(
                "<svg width=\"100\" height=\"100\"><clipPath id=\"c\"><text y=\"20\" fill=\"none\">Hi</text></clipPath><rect width=\"50\" height=\"50\" clip-path=\"url(#c)\"/></svg>");
        assertTrue(content.contains("7 Tr\n"), content);
        // In the space of the image, and of its scale.
        SVGImage image = new SVGImage(new ByteArrayInputStream(
                "<svg width=\"200\" height=\"200\" viewBox=\"0 0 100 100\"><clipPath id=\"c\"><text x=\"10\" y=\"20\" font-size=\"12\">Hi</text></clipPath><rect width=\"50\" height=\"50\" clip-path=\"url(#c)\"/></svg>".getBytes(StandardCharsets.UTF_8)));
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        image.setLocation(0f, 0f);
        image.drawOn(page);
        assertTrue(TestSupport.content(page).contains(" 12 Tf\n2 0 0 2 20 752 Tm\n"), TestSupport.content(page));
        image.scaleBy(0.5f);
        image.setLocation(10f, 0f);
        page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        image.drawOn(page);
        assertTrue(TestSupport.content(page).contains(" 12 Tf\n1 0 0 1 20 772 Tm\n"), TestSupport.content(page));
    }

    @Test
    void theShapesOfAClipPathGoTheSameWayRound() throws Exception {
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><clipPath id=\"c\"><polygon points=\"0,0 20,0 20,20 0,20\"/><polygon clip-rule=\"evenodd\" points=\"10,10 10,30 30,30 30,10\"/></clipPath><rect width=\"5\" height=\"5\" clip-path=\"url(#c)\"/></svg>");
            assertTrue(content.contains(
                    "0 792 m\n20 792 l\n20 772 l\n0 772 l\nh\n10 782 m\n30 782 l\n30 762 l\n10 762 l\n10 782 l\nW\nn\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><clipPath id=\"c\"><rect width=\"20\" height=\"20\"/><path d=\"M50 0 C50 10 60 20 70 20 L70 0 Z\"/></clipPath><rect width=\"5\" height=\"5\" clip-path=\"url(#c)\"/></svg>");
            assertTrue(content.contains("50 792 m\n70 792 l\n70 772 l\n60 772 50 782 50 792 c\nW\nn\n"), content);
        }
    }

    @Test
    void theAlphaOfAColorIsDrawn() throws Exception {
        assertEquals(0.5f, read(
                "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"rgba(255,0,0,0.5)\"/></svg>")
                .paths.get(0).fillAlpha, 0f);
        assertEquals(0.25f, read(
                "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"rgb(255 0 0 / 25%)\"/></svg>")
                .paths.get(0).fillAlpha, 0f);
        assertEquals(0.25f, read(
                "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"rgba(255,0,0,0.5)\" fill-opacity=\"0.5\"/></svg>").paths.get(0).fillAlpha, 0f);
        assertEquals(0.2509804f, read(
                "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"#ff000040\"/></svg>")
                .paths.get(0).fillAlpha, 0f);
        assertEquals(0.26666668f, read(
                "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"#f004\"/></svg>").paths.get(0)
                .fillAlpha, 0f);
        assertEquals(0.5019608f, read(
                "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" stroke=\"#00ff0080\"/></svg>")
                .paths.get(0).strokeAlpha, 0f);
        assertEquals(1.0f, read(
                "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"red\"/></svg>").paths.get(0)
                .fillAlpha, 0f);
        assertEquals(0.5f, read(
                "<svg width=\"100\" height=\"100\"><g fill=\"rgba(0,0,0,0.5)\"><path d=\"M0 0 L10 0 L10 10 Z\"/></g></svg>").paths.get(0).fillAlpha, 0f);
        assertEquals(0.5f, read(
                "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" color=\"rgba(0,0,255,0.5)\" fill=\"currentColor\"/></svg>").paths.get(0).fillAlpha, 0f);
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"rgba(0,0,0,0.5)\"/></svg>");
            assertTrue(content.startsWith("q\n/GS1 gs\n0 0 0 rg\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"#ff000040\"/></svg>");
            assertTrue(content.startsWith("q\n/GS1 gs\n1 0 0 rg\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"#f004\"/></svg>");
            assertTrue(content.startsWith("q\n/GS1 gs\n1 0 0 rg\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"#ff000000\"/></svg>");
            assertEquals("", content);
        }
    }

    @Test
    void hslColorsAreDrawn() throws Exception {
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"hsl(120, 100%, 50%)\"/></svg>");
            assertTrue(content.startsWith("0 1 0 rg\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"hsl(240deg 100% 50%)\"/></svg>");
            assertTrue(content.startsWith("0 0 1 rg\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"HSL(-120, 100%, 50%)\"/></svg>");
            assertTrue(content.startsWith("0 0 1 rg\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"hsl(0.5turn 100% 50%)\"/></svg>");
            assertTrue(content.startsWith("0 1 1 rg\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"hsl(0, 0%, 100%)\"/></svg>");
            assertTrue(content.startsWith("1 1 1 rg\n"), content);
        }
        assertEquals(0.5f, read(
                "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"hsla(0, 100%, 50%, 0.5)\"/></svg>").paths.get(0).fillAlpha, 0f);
        assertEquals(0.25f, read(
                "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"hsl(0 100% 50% / 25%)\"/></svg>").paths.get(0).fillAlpha, 0f);
    }

    @Test
    void theKeywordsOfAPaintAreInAnyCase() throws Exception {
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" color=\"red\" fill=\"currentcolor\"/></svg>");
            assertTrue(content.startsWith("1 0 0 rg\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" color=\"red\" fill=\"CURRENTCOLOR\"/></svg>");
            assertTrue(content.startsWith("1 0 0 rg\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"NONE\"/></svg>");
            assertEquals("", content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"None\"/></svg>");
            assertEquals("", content);
        }
    }

    @Test
    void whatIsNotVisibleIsNotDrawn() throws Exception {
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><g visibility=\"hidden\"><rect width=\"5\" height=\"5\"/></g></svg>");
            assertEquals("", content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><rect width=\"5\" height=\"5\" style=\"visibility:collapse\"/></svg>");
            assertEquals("", content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><g visibility=\"hidden\"><rect width=\"5\" height=\"5\" fill=\"red\"/><rect width=\"5\" height=\"5\" fill=\"blue\" visibility=\"visible\"/></g></svg>");
            assertTrue(content.startsWith("0 0 1 rg\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><text visibility=\"hidden\" x=\"1\" y=\"50\">a</text></svg>");
            assertEquals("", content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><text x=\"1\" y=\"9\">a<tspan visibility=\"hidden\">b</tspan>c</text></svg>");
            assertEquals(2, content.split("BT\n", -1).length - 1, content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><defs><rect id=\"r\" width=\"5\" height=\"5\"/></defs><use href=\"#r\" visibility=\"hidden\"/></svg>");
            assertEquals("", content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><clipPath id=\"c\"><rect width=\"5\" height=\"5\" visibility=\"hidden\"/></clipPath><rect width=\"5\" height=\"5\" clip-path=\"url(#c)\"/></svg>");
            assertEquals("", content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><marker id=\"m\"><rect width=\"5\" height=\"5\"/></marker><path d=\"M0 0 L1 1\" stroke=\"red\" visibility=\"hidden\" marker-end=\"url(#m)\"/></svg>");
            assertEquals("", content);
        }
    }

    @Test
    void aSwitchDrawsTheFirstChildItCan() throws Exception {
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><switch><rect width=\"5\" height=\"5\" fill=\"red\"/><rect width=\"5\" height=\"5\" fill=\"blue\"/></switch></svg>");
            assertEquals("1 0 0 rg\n0 792 m\n5 792 l\n5 787 l\n0 787 l\nf\n", content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><switch><title>a</title><foreignObject width=\"5\" height=\"5\"><rect width=\"5\" height=\"5\" fill=\"blue\"/></foreignObject><g><rect width=\"5\" height=\"5\" fill=\"red\"/></g><rect width=\"5\" height=\"5\" fill=\"blue\"/></switch></svg>");
            assertTrue(content.startsWith("1 0 0 rg\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><switch><rect width=\"5\" height=\"5\" requiredExtensions=\"http://a\" fill=\"blue\"/><rect width=\"5\" height=\"5\" fill=\"red\"/><rect width=\"5\" height=\"5\" fill=\"blue\"/></switch></svg>");
            assertEquals(0, content.split("0 0 1 rg", -1).length - 1, content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><switch><rect width=\"5\" height=\"5\" requiredExtensions=\"http://a\" fill=\"blue\"/><rect width=\"5\" height=\"5\" fill=\"red\"/><rect width=\"5\" height=\"5\" fill=\"blue\"/></switch></svg>");
            assertEquals(1, content.split("1 0 0 rg", -1).length - 1, content);
        }
    }

    private static String drawInLanguage(String svg, String language) throws Exception {
        PDF pdf = TestSupport.newPDF();
        if (!language.isEmpty()) {
            pdf.setLanguage(language);
        }
        Page page = new Page(pdf, Letter.PORTRAIT);
        SVGImage image = new SVGImage(new ByteArrayInputStream(svg.getBytes(StandardCharsets.UTF_8)));
        image.setLocation(0f, 0f);
        image.drawOn(page);
        return TestSupport.content(page);
    }

    @Test
    void aTextWithALanguageFades() throws Exception {
        for (String svg : new String[] {
                "<text y='20' opacity='0.5'>a<tspan systemLanguage='en'>b</tspan></text>",
                "<g opacity='0.5'><text y='20'>a<tspan systemLanguage='en'>b</tspan></text></g>"}) {
            String content = drawInLanguage("<svg width='100' height='50'>" + svg + "</svg>", "en");
            assertTrue(content.contains(" gs\n"), svg + ": " + content);
        }
    }

    @Test
    void aSwitchHonorsTheSystemLanguage() throws Exception {
        String svg =
                "<svg width=\"100\" height=\"100\"><switch><rect width=\"5\" height=\"5\" systemLanguage=\"de, fr-CA\" fill=\"red\"/><rect width=\"5\" height=\"5\" systemLanguage=\"\" fill=\"lime\"/><g systemLanguage=\"EN-gb\"><rect width=\"5\" height=\"5\" fill=\"blue\"/></g><rect width=\"5\" height=\"5\" fill=\"black\"/></switch></svg>";
        String[][] tests = {{"", "0 0 1 rg"}, {"en-US", "0 0 1 rg"}, {"en", "0 0 1 rg"}, {"de", "1 0 0 rg"}, {"de-AT",
                "1 0 0 rg"}, {"FR", "1 0 0 rg"}, {"bg", "0 0 0 rg"}, {"fra", "0 0 0 rg"}};
        for (String[] test : tests) {
            String content = drawInLanguage(svg, test[0]);
            assertTrue(content.contains(test[1]), content);
            assertEquals(1, content.split(" rg\n", -1).length - 1, content);
        }
        // No child of the language, and none without a systemLanguage: nothing.
        assertEquals("", drawInLanguage(
                "<svg width=\"100\" height=\"100\"><switch><rect width=\"5\" height=\"5\" systemLanguage=\"de\"/></switch></svg>", ""));
        // One image, drawn in the language of each PDF.
        SVGImage image = new SVGImage(new ByteArrayInputStream(svg.getBytes(StandardCharsets.UTF_8)));
        String[][] languages = {{"de", "1 0 0 rg"}, {"en", "0 0 1 rg"}};
        for (String[] test : languages) {
            PDF pdf = TestSupport.newPDF();
            pdf.setLanguage(test[0]);
            Page page = new Page(pdf, Letter.PORTRAIT);
            image.drawOn(page);
            assertTrue(TestSupport.content(page).contains(test[1]), TestSupport.content(page));
        }
        // Texts, in a switch in a used group, nested, and a marker in a child.
        String content = drawInLanguage(
                "<svg width=\"100\" height=\"100\"><defs><g id=\"g\"><switch><text systemLanguage=\"de\" y=\"10\" fill=\"red\">a</text><switch><text systemLanguage=\"en\" y=\"10\" fill=\"blue\">b</text></switch></switch></g></defs><use href=\"#g\"/></svg>", "en");
        assertTrue(content.contains("0 0 1 rg") && !content.contains("1 0 0 rg"), content);
        assertEquals("", drawInLanguage(
                "<svg width=\"100\" height=\"100\"><marker id=\"m\"><rect width=\"5\" height=\"5\" fill=\"red\"/></marker><switch><path systemLanguage=\"de\" d=\"M0 0 L9 9\" stroke=\"blue\" marker-end=\"url(#m)\"/></switch></svg>", "en"));
        // What is not drawn leaves no cut, and no miter limit, for itself.
        content = drawInLanguage(
                "<svg width=\"100\" height=\"100\"><switch><path systemLanguage=\"de\" d=\"M0 0 L900 900\" stroke=\"blue\"/><rect width=\"5\" height=\"5\"/></switch></svg>", "en");
        assertFalse(content.contains("W\n") || content.contains(" M\n"), content);
    }

    @Test
    void aUseGivesASymbolItsSize() throws Exception {
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><symbol id=\"s\" viewBox=\"0 0 10 10\"><rect width=\"10\" height=\"10\"/></symbol><use href=\"#s\" x=\"5\" y=\"5\" width=\"20\" height=\"20\"/></svg>");
            assertTrue(content.contains("5 787 m\n25 787 l\n25 767 l\n5 767 l\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><symbol id=\"s\" viewBox=\"0 0 10 10\"><rect width=\"10\" height=\"10\"/></symbol><use href=\"#s\" width=\"20\" height=\"40\"/></svg>");
            assertTrue(content.contains("0 782 m\n20 782 l\n20 762 l\n0 762 l\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><symbol id=\"s\" viewBox=\"0 0 10 10\" preserveAspectRatio=\"xMinYMin\"><rect width=\"10\" height=\"10\"/></symbol><use href=\"#s\" width=\"20\" height=\"40\"/></svg>");
            assertTrue(content.contains("0 792 m\n20 792 l\n20 772 l\n0 772 l\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><symbol id=\"s\" viewBox=\"0 0 10 10\" preserveAspectRatio=\"none\"><rect width=\"10\" height=\"10\"/></symbol><use href=\"#s\" width=\"20\" height=\"40\"/></svg>");
            assertTrue(content.contains("0 792 m\n20 792 l\n20 752 l\n0 752 l\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><symbol id=\"s\" viewBox=\"0 0 10 10\" preserveAspectRatio=\"xMaxYMax slice\"><rect width=\"10\" height=\"10\"/></symbol><use href=\"#s\" width=\"20\" height=\"40\"/></svg>");
            assertTrue(content.contains("-20 792 m\n20 792 l\n20 752 l\n-20 752 l\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><symbol id=\"s\" viewBox=\"0 0 10 10\"><rect width=\"10\" height=\"10\"/></symbol><use href=\"#s\"/></svg>");
            assertTrue(content.contains("0 792 m\n100 792 l\n100 692 l\n0 692 l\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><symbol id=\"s\" viewBox=\"0 0 10 10\"><rect width=\"10\" height=\"10\"/></symbol><use href=\"#s\" width=\"0\" height=\"20\"/></svg>");
            assertEquals("", content);
        }
    }

    @Test
    void aNestedSvgIsAViewport() throws Exception {
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><svg x=\"10\" y=\"20\" width=\"20\" height=\"20\" viewBox=\"0 0 10 10\"><rect width=\"10\" height=\"10\"/></svg></svg>");
            assertTrue(content.contains("10 772 m\n30 772 l\n30 752 l\n10 752 l\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><svg x=\"10\" y=\"20\"><rect width=\"10\" height=\"10\"/></svg></svg>");
            assertTrue(content.contains("10 772 m\n20 772 l\n20 762 l\n10 762 l\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><svg x=\"50%\" y=\"10%\" width=\"20\" height=\"20\" viewBox=\"5 5 10 10\"><rect x=\"5\" y=\"5\" width=\"10\" height=\"10\"/></svg></svg>");
            assertTrue(content.contains("50 782 m\n70 782 l\n70 762 l\n50 762 l\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\" viewBox=\"0 0 200 200\"><svg width=\"50%\" height=\"50%\" viewBox=\"0 0 10 10\"><rect width=\"10\" height=\"10\"/></svg></svg>");
            assertTrue(content.contains("0 792 m\n50 792 l\n50 742 l\n0 742 l\n"), content);
        }
        {
            String content = draw("<svg><svg viewBox=\"0 0 10 10\"><rect width=\"10\" height=\"10\"/></svg></svg>");
            assertTrue(content.contains("0 792 m\n10 792 l\n10 782 l\n0 782 l\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><svg width=\"0\" viewBox=\"0 0 10 10\"><rect width=\"10\" height=\"10\"/></svg></svg>");
            assertEquals("", content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><svg viewBox=\"0 0 -10 10\"><rect width=\"10\" height=\"10\"/></svg></svg>");
            assertEquals("", content);
        }
    }

    @Test
    void aSymbolAndANestedSvgClipToTheirViewports() throws Exception {
        final String clip = "h\nW\nn\n";
        assertEquals(
                "q\n5 787 m\n25 787 l\n25 767 l\n5 767 l\nh\nW\nn\n0 0 0 rg\n5 787 m\n45 787 l\n45 747 l\n5 747 l\nf\nQ\n", draw("<svg width=\"100\" height=\"100\"><symbol id=\"s\" viewBox=\"0 0 10 10\"><rect width=\"20\" height=\"20\"/></symbol><use href=\"#s\" x=\"5\" y=\"5\" width=\"20\" height=\"20\"/></svg>"));
        assertTrue(draw(
                "<svg width=\"100\" height=\"100\"><svg x=\"10\" y=\"20\" width=\"20\" height=\"20\"><rect width=\"50\" height=\"50\"/></svg></svg>").startsWith("q\n10 772 m\n30 772 l\n30 752 l\n10 752 l\n" + clip));
        // The viewport, not the viewBox, and in the space of the image.
        assertTrue(draw(
                "<svg width=\"100\" height=\"100\"><svg width=\"20\" height=\"40\" viewBox=\"0 0 10 10\" preserveAspectRatio=\"xMaxYMax slice\"><rect width=\"10\" height=\"10\"/></svg></svg>").contains("q\n0 792 m\n20 792 l\n20 752 l\n0 752 l\n" + clip));
        assertTrue(draw(
                "<svg width=\"200\" height=\"200\" viewBox=\"0 0 100 100\"><svg width=\"10\" height=\"10\"><rect width=\"5\" height=\"5\"/></svg></svg>").startsWith("q\n0 792 m\n20 792 l\n20 772 l\n0 772 l\n" + clip));
        // Moved and scaled by the scale of the image, too.
        SVGImage image = new SVGImage(new ByteArrayInputStream(
                "<svg width=\"100\" height=\"100\"><svg width=\"10\" height=\"10\"><rect width=\"5\" height=\"5\"/></svg></svg>".getBytes(StandardCharsets.UTF_8)));
        image.scaleBy(2f);
        image.setLocation(10f, 0f);
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        image.drawOn(page);
        assertTrue(TestSupport.content(page).startsWith("q\n10 792 m\n30 792 l\n30 772 l\n10 772 l\n" + clip));
        // Each viewport clips, and an overflow is not inherited.
        assertEquals(3, draw(
                "<svg width=\"100\" height=\"100\"><svg width=\"50\" height=\"50\"><svg width=\"20\" height=\"20\"><rect width=\"5\" height=\"5\"/></svg></svg></svg>").split(clip, -1).length);
        assertEquals(2, draw(
                "<svg width=\"100\" height=\"100\"><svg width=\"50\" height=\"50\" overflow=\"visible\"><svg width=\"20\" height=\"20\"><rect width=\"5\" height=\"5\"/></svg></svg></svg>").split(clip, -1).length);
        // Overflow, as an attribute, in a style and in rules; hidden and scroll clip.
        for (String overflow : new String[] {"overflow=\"visible\"", "overflow=\"auto\"", "overflow=\"VISIBLE\"",
                "style=\"overflow: visible\"", "class=\"o\""}) {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><style>.o { overflow: visible }</style>"
                    + "<symbol id=\"s\" " + overflow + "><rect width=\"500\" height=\"5\"/></symbol>"
                    + "<use href=\"#s\"/></svg>");
            assertFalse(content.contains(clip), content);
        }
        for (String overflow : new String[] {"overflow=\"hidden\"", "overflow=\"scroll\""}) {
            String content = draw("<svg width=\"100\" height=\"100\"><svg width=\"5\" height=\"5\" " + overflow
                    + "><rect width=\"5\" height=\"5\"/></svg></svg>");
            assertTrue(content.contains(clip), content);
        }
        // A viewport of no known size clips nothing, and one of no size hides.
        assertFalse(draw("<svg><svg x=\"1\"><rect width=\"5\" height=\"5\"/></svg></svg>").contains("W\n"));
        assertEquals("", draw(
                "<svg width=\"100\" height=\"100\"><svg width=\"0\"><rect width=\"5\" height=\"5\"/></svg></svg>"));
    }

    @Test
    void thePaintOrderOfAShapeIsDrawn() throws Exception {
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"red\" stroke=\"blue\" paint-order=\"stroke\"/></svg>");
            assertTrue(content.contains("S\n1 0 0 rg\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"red\" stroke=\"blue\" style=\"paint-order: stroke fill markers\"/></svg>");
            assertTrue(content.contains("S\n1 0 0 rg\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"red\" stroke=\"blue\" /></svg>");
            assertTrue(content.endsWith("h\nB\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"red\" stroke=\"blue\" paint-order=\"fill stroke\"/></svg>");
            assertTrue(content.endsWith("h\nB\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"red\" stroke=\"blue\" paint-order=\"normal\"/></svg>");
            assertTrue(content.endsWith("h\nB\n"), content);
        }
    }

    @Test
    void theMiterLimitOfAStrokeIsWritten() throws Exception {
        {
            String content = drawUncut(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"none\" stroke=\"red\" /></svg>");
            assertTrue(content.startsWith("q\n4 M\n1 0 0 RG\n"), content);
        }
        {
            String content = drawUncut(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"none\" stroke=\"red\" stroke-miterlimit=\"2.5\"/></svg>");
            assertTrue(content.startsWith("q\n2.5 M\n"), content);
        }
        {
            String content = drawUncut(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"none\" stroke=\"red\" style=\"stroke-miterlimit:1\"/></svg>");
            assertTrue(content.startsWith("q\n1 M\n"), content);
        }
        {
            String content = drawUncut(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"none\" stroke=\"red\" stroke-miterlimit=\"10\"/></svg>");
            assertTrue(content.startsWith("q\n10 M\n"), content);
        }
        {
            String content = drawUncut(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"none\" stroke=\"red\" stroke-miterlimit=\"0.5\"/></svg>");
            assertTrue(content.startsWith("q\n4 M\n1 0 0 RG\n"), content);
        }
        {
            String content = drawUncut(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"none\" stroke=\"red\" stroke-miterlimit=\"1e30\"/></svg>");
            assertTrue(content.startsWith("q\n4 M\n1 0 0 RG\n"), content);
        }
        {
            String content = drawUncut(
                    "<svg width=\"100\" height=\"100\"><g fill=\"none\" stroke=\"red\"><path d=\"M0 0 L10 0 L10 10 Z\"/><path d=\"M0 0 L9 0 L9 9 Z\"/></g></svg>");
            assertEquals(1, content.split(" M\n", -1).length - 1, content);
        }
        {
            String content = drawUncut(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"none\" stroke=\"red\" stroke-linejoin=\"round\"/></svg>");
            assertFalse(content.contains(" M\n"), content);
        }
        {
            String content = drawUncut("<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\"/></svg>");
            assertFalse(content.contains(" M\n"), content);
        }
        {
            String content = drawUncut(
                    "<svg width=\"100\" height=\"100\"><text x=\"1\" y=\"50\" stroke=\"red\">a</text></svg>");
            assertTrue(content.startsWith("q\n4 M\n"), content);
        }
        {
            String content = drawUncut(
                    "<svg width=\"100\" height=\"100\"><text x=\"1\" y=\"50\" stroke=\"red\" stroke-miterlimit=\"3\">a</text></svg>");
            assertTrue(content.contains("3 M\n"), content);
        }
        {
            String content = drawUncut("<svg width=\"100\" height=\"100\"><text x=\"1\" y=\"50\">a</text></svg>");
            assertFalse(content.contains(" M\n"), content);
        }
    }

    @Test
    void aDashOffsetBelowZeroIsWrittenInsideThePattern() throws Exception {
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 10 L100 10\" stroke=\"red\" stroke-dasharray=\"4 2\" stroke-dashoffset=\"-1\"/></svg>");
            assertTrue(content.contains("[4 2] 5 d\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 10 L100 10\" stroke=\"red\" stroke-dasharray=\"4 2\" stroke-dashoffset=\"-7\"/></svg>");
            assertTrue(content.contains("[4 2] 5 d\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 10 L100 10\" stroke=\"red\" stroke-dasharray=\"4 2\" stroke-dashoffset=\"-6\"/></svg>");
            assertTrue(content.contains("[4 2] 0 d\n"), content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 10 L100 10\" stroke=\"red\" stroke-dasharray=\"4 2\" stroke-dashoffset=\"7\"/></svg>");
            assertTrue(content.contains("[4 2] 7 d\n"), content);
        }
    }

    @Test
    void hugeDashesAndClipPathsSkipThePath() throws Exception {
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 10 L100 10\" stroke=\"red\" stroke-dasharray=\"1e30 1\"/></svg>");
            assertEquals("", content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 10 L100 10\" stroke=\"red\" stroke-dasharray=\"4 2\" stroke-dashoffset=\"1e30\"/></svg>");
            assertEquals("", content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 10 L100 10\" stroke=\"red\" stroke-dasharray=\"1e30 1e30\" stroke-dashoffset=\"-1\"/></svg>");
            assertEquals("", content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><clipPath id=\"c\"><rect width=\"1e30\" height=\"5\"/></clipPath><rect width=\"5\" height=\"5\" clip-path=\"url(#c)\"/></svg>");
            assertEquals("", content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><clipPath id=\"c\"><rect width=\"1e30\" height=\"5\"/></clipPath><text x=\"1\" y=\"50\" clip-path=\"url(#c)\">a</text></svg>");
            assertEquals("", content);
        }
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 10 L100 10 L0 20\" stroke-dasharray=\"1e30 1\"/></svg>");
            assertTrue(content.startsWith("0 0 0 rg\n"), content);
        }
    }

    @Test
    void aSizeInAUnitWithoutAViewBoxIsInPixels() throws Exception {
        {
            String content = draw("<svg width=\"75pt\" height=\"75pt\"><rect width=\"100\" height=\"100\"/></svg>");
            assertEquals("0 0 0 rg\n0 792 m\n75 792 l\n75 717 l\n0 717 l\nf\n", content);
        }
        {
            String content = draw("<svg width=\"1in\" height=\"1in\"><rect width=\"96\" height=\"96\"/></svg>");
            assertEquals("0 0 0 rg\n0 792 m\n72 792 l\n72 720 l\n0 720 l\nf\n", content);
        }
        {
            String content = draw("<svg width=\"10mm\" height=\"10mm\"><rect width=\"37.79\" height=\"37.79\"/></svg>");
            assertFalse(content.contains("W\n"), content);
        }
        assertEquals(75f, read("<svg width=\"75pt\" height=\"75pt\"><rect width=\"100\" height=\"100\"/></svg>")
                .getWidth(), 0f);
        assertEquals(75f, read("<svg width=\"75pt\" height=\"75pt\"><rect width=\"100\" height=\"100\"/></svg>")
                .getHeight(), 0f);
        {
            String content = draw("<svg width=\"100px\" height=\"100\"><rect width=\"100\" height=\"100\"/></svg>");
            assertEquals("0 0 0 rg\n0 792 m\n100 792 l\n100 692 l\n0 692 l\nf\n", content);
        }
        {
            String content = draw(
                    "<svg width=\"75pt\" height=\"75pt\" viewBox=\"0 0 10 10\"><rect width=\"10\" height=\"10\"/></svg>");
            assertEquals("0 0 0 rg\n0 792 m\n75 792 l\n75 717 l\n0 717 l\nf\n", content);
        }
        {
            String content = draw(
                    "<svg width=\"75pt\" height=\"75pt\"><rect width=\"10\" height=\"10\" fill=\"none\" stroke=\"red\" stroke-width=\"4\"/></svg>");
            assertTrue(content.contains("3 w\n"), content);
        }
    }

    @Test
    void aViewBoxOfNegativeSizeIsRefused() throws Exception {
        assertTrue(assertThrows(Exception.class, () -> read("<svg width=\"10\" height=\"10\" viewBox=\"0 0 -10 10\"/>"))
                .getMessage().contains("have to be above zero"));
        assertTrue(assertThrows(Exception.class, () -> read("<svg width=\"10\" height=\"10\" viewBox=\"0 0 10 -10\"/>"))
                .getMessage().contains("have to be above zero"));
    }

    @Test
    void aHueTooLargeForItsUnitIsNotAColor() throws Exception {
        {
            String content = draw(
                    "<svg width=\"100\" height=\"100\"><path d=\"M0 0 L10 0 L10 10 Z\" fill=\"hsl(1e308turn, 100%, 50%)\"/></svg>");
            assertTrue(content.startsWith("0 0 0 rg\n"), content);
        }
    }

    @Test
    void aMarkerClipsToItsViewport() throws Exception {
        final String head =
                "<svg width=\"100\" height=\"100\"><style>.o { overflow: visible }</style><marker id=\"m\" ";
        final String tail =
                "><rect width=\"20\" height=\"20\"/></marker><path d=\"M10 10 L20 20\" fill=\"none\" marker-end=\"url(#m)\"/></svg>";
        for (String[] test : new String[][] {
            {"markerWidth=\"4\" markerHeight=\"4\" markerUnits=\"userSpaceOnUse\"",
                    "q\n20 772 m\n24 772 l\n24 768 l\n20 768 l\nh\nW\nn\n"},
            // Its size is 3 unless given, in units of the stroke width.
            {"", "q\n20 772 m\n23 772 l\n23 769 l\n20 769 l\nh\nW\nn\n"},
            // The reference point goes to the vertex, and the viewport with it.
            {"markerWidth=\"4\" markerHeight=\"4\" refX=\"1\" refY=\"2\"",
                    "q\n19 774 m\n23 774 l\n23 770 l\n19 770 l\nh\nW\nn\n"},
            // A viewBox, which may start anywhere, fitted to the viewport.
            {"markerWidth=\"5\" markerHeight=\"5\" viewBox=\"0 0 10 10\"",
                    "q\n20 772 m\n25 772 l\n25 767 l\n20 767 l\nh\nW\nn\n"},
            {"markerWidth=\"6\" markerHeight=\"6\" viewBox=\"0 -5 10 10\" refX=\"5\"",
            "q\n17 775 m\n23 775 l\n23 769 l\n17 769 l\nh\nW\nn\n"},
            // The viewport, not the viewBox: the aspect moves one in the other.
            {"markerWidth=\"20\" markerHeight=\"10\" viewBox=\"0 0 10 10\"",
                    "q\n15 772 m\n35 772 l\n35 762 l\n15 762 l\nh\nW\nn\n"},
            {"markerWidth=\"20\" markerHeight=\"10\" viewBox=\"0 0 10 10\" preserveAspectRatio=\"xMinYMin\"",
            "q\n20 772 m\n40 772 l\n40 762 l\n20 762 l\nh\nW\nn\n"},
            {"markerWidth=\"20\" markerHeight=\"10\" viewBox=\"0 0 10 10\" preserveAspectRatio=\"xMaxYMax\"",
            "q\n10 772 m\n30 772 l\n30 762 l\n10 762 l\nh\nW\nn\n"},
            {"markerWidth=\"20\" markerHeight=\"10\" viewBox=\"0 0 10 10\" preserveAspectRatio=\"none\"",
            "q\n20 772 m\n40 772 l\n40 762 l\n20 762 l\nh\nW\nn\n"},
            {"markerWidth=\"20\" markerHeight=\"10\" viewBox=\"0 0 10 10\" preserveAspectRatio=\"xMidYMid slice\"",
            "q\n20 767 m\n40 767 l\n40 757 l\n20 757 l\nh\nW\nn\n"},
            // Hidden and scroll clip, in an attribute and a style.
            {"markerWidth=\"4\" markerHeight=\"4\" overflow=\"hidden\"",
                    "q\n20 772 m\n24 772 l\n24 768 l\n20 768 l\nh\nW\nn\n"},
            {"markerWidth=\"4\" markerHeight=\"4\" style=\"overflow: scroll\"",
            "q\n20 772 m\n24 772 l\n24 768 l\n20 768 l\nh\nW\nn\n"},
        }) {
            String content = draw(head + test[0] + tail);
            assertTrue(content.startsWith(test[1]), test[0] + " " + content);
        }
        for (String attributes : new String[] {"overflow=\"visible\"", "overflow=\"auto\"",
                "style=\"overflow: visible\"", "class=\"o\""}) {
            String content = draw(head + attributes + tail);
            assertTrue(!content.contains("W\n") && content.contains("f\n"), attributes + " " + content);
        }
        // Turned with the path, and the rectangle with it.
        assertTrue(draw(
                "<svg width=\"100\" height=\"100\"><marker id=\"m\" markerWidth=\"4\" markerHeight=\"2\" orient=\"auto\"><rect width=\"20\" height=\"20\"/></marker><path d=\"M20 10 L20 20\" fill=\"none\" marker-end=\"url(#m)\"/></svg>").startsWith("q\n20 772 m\n20 768 l\n18 768 l\n18 772 l\nh\nW\nn\n"));
        // The clip is on the marker, what is in it stays in it, and each is clipped.
        assertEquals(4, draw(
                "<svg width=\"100\" height=\"100\"><marker id=\"m\" markerWidth=\"4\" markerHeight=\"4\"><rect width=\"20\" height=\"20\"/><rect width=\"30\" height=\"30\"/></marker><path d=\"M10 10 L20 20 L30 20\" fill=\"none\" marker-mid=\"url(#m)\" marker-end=\"url(#m)\"/></svg>").split("h\nW\nn\n", -1).length - 1);
        // A size of nothing draws nothing, with a viewBox or without.
        for (String attributes : new String[] {"markerWidth=\"0\"", "markerHeight=\"0\"",
                "markerWidth=\"0\" overflow=\"visible\"", "markerHeight=\"0\" viewBox=\"0 0 10 10\""}) {
            assertEquals("", draw(head + attributes + tail), attributes);
        }
    }

    @Test
    void anOverflowOfInheritTakesThatOfTheParent() throws Exception {
        for (String[] test : new String[][] {
            {"<g overflow=\"visible\"><svg width=\"20\" height=\"20\" overflow=\"inherit\"><rect width=\"50\" height=\"50\"/></svg></g>", "0"},
            {"<g overflow=\"auto\"><svg width=\"20\" height=\"20\" overflow=\"inherit\"><rect width=\"50\" height=\"50\"/></svg></g>", "0"},
            {"<g overflow=\"hidden\"><svg width=\"20\" height=\"20\" overflow=\"inherit\"><rect width=\"50\" height=\"50\"/></svg></g>", "1"},
            {"<g overflow=\"scroll\"><svg width=\"20\" height=\"20\" overflow=\"inherit\"><rect width=\"50\" height=\"50\"/></svg></g>", "1"},
            // A group's own overflow is visible, unless given.
            {"<g><svg width=\"20\" height=\"20\" overflow=\"inherit\"><rect width=\"50\" height=\"50\"/></svg></g>",
                    "0"},
            {"<svg width=\"20\" height=\"20\" overflow=\"inherit\"><rect width=\"50\" height=\"50\"/></svg>", "0"},
            // That of a nested svg is hidden, which clips it too, unless given.
            {"<svg width=\"50\" height=\"50\"><svg width=\"20\" height=\"20\" overflow=\"inherit\"><rect width=\"50\" height=\"50\"/></svg></svg>", "2"},
            {"<svg width=\"50\" height=\"50\" overflow=\"visible\"><svg width=\"20\" height=\"20\" overflow=\"inherit\"><rect width=\"50\" height=\"50\"/></svg></svg>", "0"},
            {"<svg width=\"50\" height=\"50\" overflow=\"auto\"><svg width=\"20\" height=\"20\" overflow=\"inherit\"><rect width=\"50\" height=\"50\"/></svg></svg>", "0"},
            // Up the chain, which inherit passes on.
            {"<g overflow=\"visible\"><g overflow=\"inherit\"><svg width=\"20\" height=\"20\" overflow=\"inherit\"><rect width=\"50\" height=\"50\"/></svg></g></g>", "0"},
            {"<g overflow=\"hidden\"><g overflow=\"inherit\"><svg width=\"20\" height=\"20\" overflow=\"inherit\"><rect width=\"50\" height=\"50\"/></svg></g></g>", "1"},
            {"<g overflow=\"visible\"><g><svg width=\"20\" height=\"20\" overflow=\"inherit\"><rect width=\"50\" height=\"50\"/></svg></g></g>", "0"},
            {"<g overflow=\"hidden\"><g><svg width=\"20\" height=\"20\" overflow=\"inherit\"><rect width=\"50\" height=\"50\"/></svg></g></g>", "0"},
            // In a style and in rules; the last of them counts.
            {"<g overflow=\"visible\"><svg width=\"20\" height=\"20\" style=\"overflow: inherit\"><rect width=\"50\" height=\"50\"/></svg></g>", "0"},
            {"<style>.o { overflow: inherit }</style><g overflow=\"visible\"><svg width=\"20\" height=\"20\" class=\"o\"><rect width=\"50\" height=\"50\"/></svg></g>", "0"},
            {"<g overflow=\"visible\"><svg width=\"20\" height=\"20\" overflow=\"INHERIT\"><rect width=\"50\" height=\"50\"/></svg></g>", "0"},
            {"<g overflow=\"visible\"><svg width=\"20\" height=\"20\" overflow=\"inherit\" style=\"overflow: hidden\"><rect width=\"50\" height=\"50\"/></svg></g>", "1"},
            {"<g overflow=\"visible\"><svg width=\"20\" height=\"20\" overflow=\"hidden\" style=\"overflow: inherit\"><rect width=\"50\" height=\"50\"/></svg></g>", "0"},
            // A symbol takes it from the use element.
            {"<symbol id=\"s\" overflow=\"inherit\"><rect width=\"500\" height=\"5\"/></symbol><use href=\"#s\" overflow=\"visible\"/>", "0"},
            {"<symbol id=\"s\" overflow=\"inherit\"><rect width=\"500\" height=\"5\"/></symbol><use href=\"#s\" overflow=\"hidden\"/>", "1"},
            {"<symbol id=\"s\" overflow=\"inherit\"><rect width=\"500\" height=\"5\"/></symbol><use href=\"#s\"/>",
            "0"},
            // A marker takes it from the base it is drawn on: visible.
            {"<marker id=\"m\" overflow=\"inherit\"><rect width=\"20\" height=\"20\"/></marker><path d=\"M0 0 L9 9\" fill=\"none\" marker-end=\"url(#m)\"/>", "0"},
        }) {
            String content = draw("<svg width=\"100\" height=\"100\">" + test[0] + "</svg>");
            assertEquals(Integer.parseInt(test[1]), content.split("h\nW\nn\n", -1).length - 1, test[0] + " " + content);
            assertTrue(content.contains("f\n"), test[0] + " " + content);
        }
    }

    @Test
    void anyElementHonorsTheSystemLanguage() throws Exception {
        // The rule of a switch: the primary subtag of the language of the PDF, en
        // when it has none, and an empty systemLanguage matches none.
        for (String[] test : new String[][] {
            {"de", "de", "true"},
            {"de", "de-AT", "true"},
            {"de-CH", "de", "true"},
            {"DE", "de", "true"},
            {"fr, de", "de", "true"},
            {"de", "", "false"},
            {"en", "", "true"},
            {"en-GB", "en-US", "true"},
            {"de", "en", "false"},
            {"", "en", "false"},
            {"", "", "false"},
            {" , ", "de", "false"},
        }) {
            String content = drawInLanguage(
                    "<svg width=\"100\" height=\"100\"><rect width=\"5\" height=\"5\" systemLanguage=\"" + test[0]
                    + "\"/></svg>", test[1]);
            assertEquals(test[2].equals("true"), !content.isEmpty(), test[0] + " in " + test[1] + ": " + content);
        }
        // The element and what is in it, in every kind of element that draws, and
        // through what is around it.
        for (String body : new String[] {
            "<g systemLanguage=\"de\"><rect width=\"5\" height=\"5\"/></g>",
            "<g systemLanguage=\"de\"><g><g><rect width=\"5\" height=\"5\"/></g></g></g>",
            "<a systemLanguage=\"de\" href=\"https://example.com\"><rect width=\"5\" height=\"5\"/></a>",
            "<svg systemLanguage=\"de\" width=\"50\" height=\"50\"><rect width=\"5\" height=\"5\"/></svg>",
            "<circle systemLanguage=\"de\" r=\"5\"/>",
            "<ellipse systemLanguage=\"de\" rx=\"5\" ry=\"5\"/>",
            "<line systemLanguage=\"de\" x2=\"5\" y2=\"5\" stroke=\"black\"/>",
            "<path systemLanguage=\"de\" d=\"M0 0 L5 5 L0 5 Z\"/>",
            "<polygon systemLanguage=\"de\" points=\"0,0 5,5 0,5\"/>",
            "<polyline systemLanguage=\"de\" points=\"0,0 5,5 0,5\"/>",
            "<text systemLanguage=\"de\" y=\"10\">a</text>",
            "<rect id=\"r\" systemLanguage=\"de\" width=\"5\" height=\"5\"/><use href=\"#r\"/>",
            "<defs><rect id=\"r\" width=\"5\" height=\"5\"/></defs><use systemLanguage=\"de\" href=\"#r\"/>",
            "<defs><rect id=\"r\" systemLanguage=\"de\" width=\"5\" height=\"5\"/></defs><use href=\"#r\"/>",
            "<symbol id=\"s\" systemLanguage=\"de\" viewBox=\"0 0 5 5\"><rect width=\"5\" height=\"5\"/></symbol><use href=\"#s\"/>",
            "<symbol id=\"s\" viewBox=\"0 0 5 5\"><g systemLanguage=\"de\"><rect width=\"5\" height=\"5\"/></g></symbol><use href=\"#s\"/>",
            "<marker id=\"m\" systemLanguage=\"de\"><rect width=\"5\" height=\"5\"/></marker><path d=\"M0 0 L9 9\" fill=\"none\" marker-end=\"url(#m)\"/>",
            "<marker id=\"m\"><rect systemLanguage=\"de\" width=\"5\" height=\"5\"/></marker><path d=\"M0 0 L9 9\" fill=\"none\" marker-end=\"url(#m)\"/>",
            "<marker id=\"m\"><rect width=\"5\" height=\"5\"/></marker><path systemLanguage=\"de\" d=\"M0 0 L9 9\" fill=\"none\" marker-end=\"url(#m)\"/>",
            "<switch systemLanguage=\"de\"><rect width=\"5\" height=\"5\"/></switch>",
            "<switch systemLanguage=\"de\"><rect systemLanguage=\"en\" width=\"5\" height=\"5\"/><rect width=\"5\" height=\"5\"/></switch>",
            "<switch><g systemLanguage=\"en\"><rect systemLanguage=\"de\" width=\"5\" height=\"5\"/></g></switch>",
        }) {
            String svg = "<svg width=\"100\" height=\"100\">" + body + "</svg>";
            assertEquals("", drawInLanguage(svg, "en"), body);
            assertTrue(!drawInLanguage(svg, "de").isEmpty() || body.contains("systemLanguage=\"en\""), body);
        }
        // A template is not drawn for matching, and what matches beside it is.
        assertEquals("", drawInLanguage(
                "<svg width=\"100\" height=\"100\"><defs systemLanguage=\"en\"><rect width=\"5\" height=\"5\"/></defs></svg>", "en"));
        String beside = drawInLanguage(
                "<svg width=\"100\" height=\"100\"><rect systemLanguage=\"de\" width=\"5\" height=\"5\" fill=\"red\"/><rect systemLanguage=\"en\" width=\"5\" height=\"5\" fill=\"lime\"/></svg>", "en");
        assertTrue(!beside.contains("1 0 0 rg") && beside.split(" rg\n", -1).length == 2, beside);
        // One image, drawn in the language of each PDF.
        SVGImage image = new SVGImage(new ByteArrayInputStream(
                "<svg width=\"100\" height=\"100\"><g systemLanguage=\"de\"><rect width=\"5\" height=\"5\" fill=\"red\"/></g><g systemLanguage=\"en\"><rect width=\"5\" height=\"5\" fill=\"blue\"/></g></svg>".getBytes(StandardCharsets.UTF_8)));
        for (String[] test : new String[][] {{"de", "1 0 0 rg"}, {"en", "0 0 1 rg"}, {"de", "1 0 0 rg"}}) {
            PDF pdf = TestSupport.newPDF();
            pdf.setLanguage(test[0]);
            Page page = new Page(pdf, Letter.PORTRAIT);
            image.drawOn(page);
            String drawn = TestSupport.content(page);
            assertTrue(drawn.contains(test[1]) && drawn.split(" rg\n", -1).length == 2, test[0] + " " + drawn);
        }
        // What is not drawn leaves no cut for itself.
        assertFalse(drawInLanguage(
                "<svg width=\"100\" height=\"100\"><path systemLanguage=\"de\" d=\"M0 0 L900 900\" stroke=\"blue\"/><rect width=\"5\" height=\"5\"/></svg>", "en").contains("W\n"));
        // The limits count what is read: the language is known when it is drawn.
        String nested = "<svg width=\"100\" height=\"100\">" + repeat("<g systemLanguage=\"de\">", SVGImage.MAX_DEPTH
                + 1) + repeat("</g>", SVGImage.MAX_DEPTH + 1) + "</svg>";
        assertThrows(Exception.class, () -> read(nested));
    }

    @Test
    void aTspanHonorsTheSystemLanguage() throws Exception {
        for (String[] test : new String[][] {
            // What it would have started at goes to the next that is drawn.
            {"<text x=\"10\" y=\"20\"><tspan systemLanguage=\"de\">Hallo</tspan><tspan systemLanguage=\"en\">Hello</tspan></text>", "<text x=\"10\" y=\"20\">Hello</text>"},
            // Its own place goes with it.
            {"<text x=\"10\" y=\"20\"><tspan systemLanguage=\"de\" x=\"50\" y=\"60\" dx=\"3\" dy=\"4\">Hallo</tspan><tspan systemLanguage=\"en\">Hello</tspan></text>", "<text x=\"10\" y=\"20\">Hello</text>"},
            {"<text x=\"10\" y=\"20\"><tspan systemLanguage=\"de\" x=\"50\">Hallo</tspan>Hello</text>",
            "<text x=\"10\" y=\"20\">Hello</text>"},
            // A place of its own in the run after it stays.
            {"<text y=\"20\"><tspan systemLanguage=\"de\" x=\"50\">Hallo</tspan><tspan x=\"70\">Hello</tspan></text>",
                    "<text y=\"20\" x=\"70\">Hello</text>"},
            {"<text x=\"10\" y=\"20\" dx=\"2\"><tspan systemLanguage=\"de\">Hallo</tspan><tspan dx=\"3\">Hello</tspan></text>", "<text x=\"10\" y=\"20\" dx=\"3\">Hello</text>"},
            // Spaces collapse among what is drawn.
            {"<text x=\"10\" y=\"20\"> <tspan systemLanguage=\"de\">Hallo</tspan> <tspan systemLanguage=\"en\">Hello</tspan> </text>", "<text x=\"10\" y=\"20\">Hello</text>"},
            {"<text x=\"10\" y=\"20\">Hello <tspan systemLanguage=\"de\">Welt</tspan> <tspan systemLanguage=\"de\">x</tspan></text>", "<text x=\"10\" y=\"20\">Hello</text>"},
            {"<text x=\"10\" y=\"20\">a<tspan systemLanguage=\"de\"> b</tspan> c</text>",
            "<text x=\"10\" y=\"20\">a<tspan> c</tspan></text>"},
            // In a tspan, and what is in it.
            {"<text x=\"10\" y=\"20\"><tspan systemLanguage=\"de\" x=\"50\"><tspan x=\"60\">Hallo</tspan></tspan><tspan>Hello</tspan></text>", "<text x=\"10\" y=\"20\">Hello</text>"},
            {"<text x=\"10\" y=\"20\"><tspan systemLanguage=\"en\">He<tspan systemLanguage=\"de\">xx</tspan>llo</tspan></text>", "<text x=\"10\" y=\"20\">He<tspan>llo</tspan></text>"},
            // In an a, as a text has them, and of a used text.
            {"<text x=\"10\" y=\"20\"><a systemLanguage=\"de\">Hallo</a>Hello</text>",
                    "<text x=\"10\" y=\"20\">Hello</text>"},
            {"<defs><text id=\"t\" x=\"10\" y=\"20\"><tspan systemLanguage=\"de\">Hallo</tspan><tspan>Hello</tspan></text></defs><use href=\"#t\"/>", "<text x=\"10\" y=\"20\">Hello</text>"},
            // A text-anchor, of the runs drawn.
            {"<text x=\"100\" y=\"20\" text-anchor=\"end\"><tspan systemLanguage=\"de\">Hallo</tspan><tspan>Hello</tspan></text>", "<text x=\"100\" y=\"20\" text-anchor=\"end\">Hello</text>"},
        }) {
            String content = drawInLanguage("<svg width=\"200\" height=\"100\">" + test[0] + "</svg>", "en");
            assertEquals(drawInLanguage("<svg width=\"200\" height=\"100\">" + test[1] + "</svg>", "en"), content,
                    test[0]);
            assertFalse(content.isEmpty(), test[0]);
        }
        // All of it left out: nothing.
        assertEquals("", drawInLanguage(
                "<svg width=\"200\" height=\"100\"><text x=\"10\" y=\"20\"><tspan systemLanguage=\"de\">Hallo</tspan></text></svg>", "en"));
        // One image, in the language of each PDF, each drawing it as read.
        SVGImage image = new SVGImage(new ByteArrayInputStream(
                "<svg width=\"200\" height=\"100\"><text x=\"10\" y=\"20\"> <tspan systemLanguage=\"de\" dx=\"7\">Hallo</tspan> <tspan systemLanguage=\"en\">Hello</tspan> </text></svg>".getBytes(StandardCharsets.UTF_8)));
        image.setLocation(0f, 0f);
        for (String[] test : new String[][] {{"en",
                "<svg width=\"200\" height=\"100\"><text x=\"10\" y=\"20\">Hello</text></svg>"}, {"de",
                "<svg width=\"200\" height=\"100\"><text x=\"17\" y=\"20\">Hallo</text></svg>"}, {"en",
                "<svg width=\"200\" height=\"100\"><text x=\"10\" y=\"20\">Hello</text></svg>"}}) {
            PDF pdf = TestSupport.newPDF();
            pdf.setLanguage(test[0]);
            Page page = new Page(pdf, Letter.PORTRAIT);
            image.drawOn(page);
            assertEquals(drawInLanguage(test[1], test[0]), TestSupport.content(page));
        }
        // A clipPath reads its shapes and texts with no language.
        assertFalse(drawInLanguage(
                "<svg width=\"200\" height=\"100\"><clipPath id=\"c\"><text y=\"20\"><tspan systemLanguage=\"de\">Hallo</tspan></text></clipPath><rect width=\"50\" height=\"50\" clip-path=\"url(#c)\"/></svg>", "en").isEmpty());
    }

    private static String content(String svg) throws Exception {
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        image(svg).drawOn(page);
        return page.buf.toString("ISO-8859-1");
    }

    private static String matrixOf(String content) {
        int end = content.indexOf(" Tm\n");
        return content.substring(content.lastIndexOf('\n', end) + 1, end);
    }

    // A relative size is of the parent, whichever declarations came first.
    @Test
    void aFontSizeRepeatedOnAnElementIsNotCompounded() throws Exception {
        String content = content(
                "<svg viewBox=\"0 0 100 100\" width=\"100\" height=\"100\"><text font-size=\"2em\" style=\"font-size:2em\" x=\"1\" y=\"50\">a</text></svg>");
        assertTrue(content.contains(" 32 Tf"), content);
    }

    // The dash, cap and join of the page are not those of an SVG, and are back after it.
    @Test
    void drawsWithTheStrokeOfSVGNotThatOfThePage() throws Exception {
        String svg =
                "<svg viewBox=\"0 0 10 10\" width=\"10\" height=\"10\"><path stroke=\"red\" d=\"M0 0L5 5\"/></svg>";
        assertFalse(content(svg).contains("[] 0 d"));
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        page.setStrokeDashPattern("[3 3] 0");
        page.setLineCapStyle(CapStyle.ROUND);
        page.setLineJoinStyle(JoinStyle.ROUND);
        image(svg).drawOn(page);
        String content = page.buf.toString("ISO-8859-1");
        assertTrue(content.contains("q\n[] 0 d\n0 J\n0 j\n"), content);
        assertEquals("[3 3] 0", page.strokeDashPattern);
        assertEquals(CapStyle.ROUND, page.lineCapStyle);
        assertEquals(JoinStyle.ROUND, page.lineJoinStyle);
    }

    // The spaces before a tspan, which collapse to nothing, do not choose the anchor.
    @Test
    void theAnchorOfAChunkIsThatOfItsFirstText() throws Exception {
        assertEquals(matrixOf(content(
                "<svg viewBox=\"0 0 200 100\" width=\"200\" height=\"100\"><text x=\"100\" y=\"50\" text-anchor=\"end\">Right</text></svg>")), matrixOf(content("<svg viewBox=\"0 0 200 100\" width=\"200\" height=\"100\"><text x=\"100\" y=\"50\">\n  <tspan text-anchor=\"end\">Right</tspan>\n</text></svg>")));
    }

    // A run with text but no width, of a font-size of 0, is the first text of
    // its chunk, and chooses the anchor: through the content, as anchor is private.
    @Test
    void theAnchorOfAChunkIsThatOfItsFirstTextOfNoWidth() throws Exception {
        assertEquals(matrixOf(content(
                "<svg viewBox=\"0 0 200 100\" width=\"200\" height=\"100\"><text x=\"100\" y=\"50\">Right</text></svg>")), matrixOf(content("<svg viewBox=\"0 0 200 100\" width=\"200\" height=\"100\"><text x=\"100\" y=\"50\"><tspan font-size=\"0\">x</tspan><tspan text-anchor=\"end\">Right</tspan></text></svg>")));
    }

    // inherit is the parent's size and weight, not what the element gave before
    // it: 40, a weight of 700.
    @Test
    void inheritIsOfTheParent() throws Exception {
        String content = content(
                "<svg viewBox=\"0 0 100 100\" width=\"100\" height=\"100\"><g font-size=\"16\"><text font-size=\"40\" style=\"font-size:inherit\" x=\"1\" y=\"50\">a</text></g></svg>");
        assertTrue(content.contains(" 16 Tf"), content);
        SVGState state = new SVGState();
        state.parentFontSize = 16f;
        state.setProperty(null, "font-size", "40");
        state.setProperty(null, "font-weight", "bold");
        state.setProperty(null, "font-size", "inherit");
        state.setProperty(null, "font-weight", "inherit");
        assertEquals(16f, state.fontSize, 0f);
        assertEquals(400, state.fontWeight);
    }

    // SVG text in a font and a size of text drawn before, rounded, writes its
    // size whole: the Tf of 0.13 was kept for it.
    @Test
    void svgTextInTheFontOfTextBeforeHasItsOwnSize() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        Font font = TestSupport.helvetica(pdf);
        List<SVGText.Piece> pieces = Collections.singletonList(
                new SVGText.Piece("a", new float[] {1f, 0f, 0f, 1f, 0f, 0f}));
        page.setTextFont(font, 0.125f);
        page.drawSVGText(font, 0.125f, pieces, 0);
        page.drawSVGText(font, 0.125f, pieces, 0);
        String content = page.buf.toString("ISO-8859-1");
        assertEquals(2, content.split(" Tf\n", -1).length - 1, content);
        assertTrue(content.contains(" 0.125 Tf\n"), content);
    }

    // The review of 16 November 2026

    @Test
    void eachSetOfASmoothCurveReflectsTheControlPointOfTheOneBefore() throws Exception {
        // Each set of numbers of an S or a T is another S or T (SVG 1.1
        // sections 8.3.6 and 8.3.7): written once or twice, they draw the
        // same curves.
        String[][] pairs = {
                {"M0 0 C 0 10 10 10 10 0 S 20 -10 20 0 30 10 30 0",
                        "M0 0 C 0 10 10 10 10 0 S 20 -10 20 0 S 30 10 30 0"},
                {"M0 0 Q 5 10 10 0 T 20 0 30 0", "M0 0 Q 5 10 10 0 T 20 0 T 30 0"},
                {"M2 12 s4.48 10 10 10 10-4.48 10-10", "M2 12 s4.48 10 10 10 s10-4.48 10-10"}};
        for (String[] pair : pairs) {
            assertEquals(draw("<svg width=\"100\" height=\"100\"><path d=\"" + pair[1] + "\"/></svg>"),
                    draw("<svg width=\"100\" height=\"100\"><path d=\"" + pair[0] + "\"/></svg>"), pair[0]);
        }
        String content = draw("<svg width=\"100\" height=\"100\"><path d=\"" + pairs[0][0] + "\"/></svg>");
        assertTrue(content.contains("\n20 782 30 782 30 792 c\n"), content);
        content = draw("<svg width=\"100\" height=\"100\"><path d=\"" + pairs[1][0] + "\"/></svg>");
        assertTrue(content.contains("\n23.33 785.33 26.67 785.33 30 792 c\n"), content);
    }

    @Test
    void theAttributesReadAgainAreLimited() throws Exception {
        // 10,000 characters, read again for each of 2,500 elements
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < 20; i++) {
            text.append(" a").append(i).append("=\"").append(repeat("x", 494)).append("\"");
        }
        String attributes = text.toString();
        for (String svg : new String[] {
                "<svg width=\"10\" height=\"10\"><defs><g id=\"t\"" + attributes + "/></defs>"
                        + repeat("<use href=\"#t\"/>", 2500) + "</svg>",
                "<svg width=\"10\" height=\"10\"><defs><text id=\"t\">a<tspan" + attributes + "/></text></defs>"
                        + repeat("<use href=\"#t\"/>", 2500) + "</svg>",
                "<svg width=\"10\" height=\"10\"><clipPath id=\"c\"><rect width=\"1\" height=\"1\"" + attributes
                        + "/></clipPath>" + repeat("<g clip-path=\"url(#c)\"/>", 2500) + "</svg>",
                "<svg width=\"10\" height=\"10\"><marker id=\"m\"" + attributes + "/>"
                        + "<path d=\"M0 0" + repeat(" L1 1", 2500)
                                + "\" stroke=\"red\" marker-mid=\"url(#m)\"/></svg>"}) {
            IllegalArgumentException e = assertThrows(IllegalArgumentException.class, () -> read(svg));
            assertTrue(e.getMessage().contains("characters of attributes"), e.getMessage());
        }
        read("<svg width=\"10\" height=\"10\"><defs><g id=\"t\"" + attributes + "/></defs>"
                + repeat("<use href=\"#t\"/>", 100) + "</svg>");
    }

    @Test
    void aTextOfAFontSizeAPDFCannotHoldIsNotDrawn() throws Exception {
        for (String svg : new String[] {
                "<svg width=\"200\" height=\"200\" viewBox=\"0 0 100 100\"><text y=\"10\" font-size=\"3e38\">x</text>"
                        + "<rect width=\"5\" height=\"5\"/></svg>",
                "<svg width=\"200\" height=\"200\" viewBox=\"0 0 100 100\"><clipPath id=\"c\"><text y=\"10\" font-size=\"3e38\">x</text>"
                        + "</clipPath><text y=\"10\" clip-path=\"url(#c)\">x</text><rect width=\"5\" height=\"5\"/></svg>"}) {
            String content = draw(svg);
            assertFalse(content.contains("Tf"), content);
            assertTrue(content.contains("\nf\n"), content);   // The rect is drawn
        }
    }

    @Test
    void markersAreAtTheVerticesOfThePathData() throws Exception {
        String marker = "<marker id=\"m\" markerWidth=\"2\" markerHeight=\"2\" refX=\"1\" refY=\"1\" "
                + "markerUnits=\"userSpaceOnUse\"><rect width=\"2\" height=\"2\" fill=\"red\"/></marker>";
        // An arc is one segment, however many curves draw it.
        String content = draw("<svg width=\"100\" height=\"100\" viewBox=\"0 0 100 100\">" + marker
                + "<path fill=\"none\" stroke=\"black\" d=\"M10 50 A40 40 0 0 1 90 50 L 90 90\" marker-mid=\"url(#m)\"/></svg>");
        assertEquals(1, content.split("\nf\n", -1).length - 1, content);
        assertFalse(content.contains("\n49 783 m\n"), content);
        // A command after Z goes on from the vertex Z ends at, once.
        content = draw("<svg width=\"100\" height=\"100\" viewBox=\"0 0 100 100\">" + marker
                + "<path fill=\"none\" stroke=\"black\" d=\"M0 0 L10 0 L10 10 Z L0 20\" marker-mid=\"url(#m)\"/></svg>");
        assertEquals(3, content.split("\nf\n", -1).length - 1, content);
    }

    @Test
    void anIdNamesTheFirstElementInTheOrderOfTheDocument() throws Exception {
        String content = draw(
                "<svg width=\"100\" height=\"100\"><defs><g><rect id=\"a\" width=\"10\" height=\"10\" fill=\"red\"/></g>"
                + "<rect id=\"a\" width=\"10\" height=\"10\" fill=\"blue\"/></defs><use href=\"#a\"/></svg>");
        assertTrue(content.contains("1 0 0 rg"), content);
        assertFalse(content.contains("0 0 1 rg"), content);
    }

    @Test
    void aUseOfAnElementItIsInIsNotDrawn() throws Exception {
        for (String svg : new String[] {
                "<svg width=\"100\" height=\"100\"><g id=\"a\"><rect width=\"5\" height=\"5\"/><use href=\"#a\" x=\"10\"/></g></svg>",
                "<svg width=\"100\" height=\"100\"><g id=\"a\"><rect width=\"5\" height=\"5\"/><use href=\"#b\" x=\"10\"/></g>"
                        + "<defs><g id=\"b\"><use href=\"#a\" x=\"10\"/></g></defs></svg>"}) {
            String content = draw(svg);
            assertEquals("0 0 0 rg\n0 792 m\n5 792 l\n5 787 l\n0 787 l\nf\n", content);
        }
    }

    // The review of 16 November 2026, after its fixes

    @Test
    void pathDataUsedAgainCountsAQuarterOfItsCharacters() throws Exception {
        // A symbol and a clip path of 1,000 curves, 62,000 characters, used 350
        // times: 350,000 operations, which MAX_OPERATIONS holds, and 21,700,000
        // characters, which counted whole were more than MAX_ATTRIBUTE_TEXT.
        StringBuilder d = new StringBuilder("M0.123456 0.123456");
        for (int i = 0; i < 1000; i++) {
            for (int j = 0; j < 6; j++) {
                d.append(j == 0 ? " C" : " ").append(10 + (i * 7 + j) % 90).append(".123456");
            }
        }
        read("<svg width=\"100\" height=\"100\"><defs><path id=\"c\" d=\"" + d + "\"/></defs>"
                + repeat("<use href=\"#c\" x=\"1\" y=\"2\"/>", 350) + "</svg>");
        read("<svg width=\"100\" height=\"100\"><clipPath id=\"c\"><path d=\"" + d + "\"/></clipPath>"
                + repeat("<rect width=\"10\" height=\"10\" clip-path=\"url(#c)\"/>", 350) + "</svg>");
        // Path data of few operations and many characters is counted.
        IllegalArgumentException e = assertThrows(IllegalArgumentException.class, () -> read(
                "<svg width=\"10\" height=\"10\"><defs><path id=\"p\" d=\"M0 0" + repeat(" ", 1000000)
                        + "L1 1\"/></defs>" + repeat("<use href=\"#p\"/>", 100) + "</svg>"));
        assertTrue(e.getMessage().contains("characters of attributes"), e.getMessage());
    }

    @Test
    void eachOfXAndDxOfATextIsOfTheElementClosestToTheCharacter() throws Exception {
        for (String[] test : new String[][] {
            // The x of a tspan keeps the dx of the text, as a browser draws it.
            {"<text x=\"10\" y=\"50\" dx=\"5\"><tspan x=\"20\">A</tspan></text>", "<text x=\"25\" y=\"50\">A</text>"},
            {"<text x=\"10\" y=\"50\" dy=\"5\"><tspan y=\"20\">A</tspan></text>", "<text x=\"10\" y=\"25\">A</text>"},
            // The dx of a tspan replaces that of the text.
            {"<text x=\"10\" y=\"50\" dx=\"5\"><tspan dx=\"3\">B</tspan></text>", "<text x=\"13\" y=\"50\">B</text>"},
            {"<text x=\"10\" y=\"50\" dy=\"5\"><tspan dy=\"3\">B</tspan></text>", "<text x=\"10\" y=\"53\">B</text>"},
            {"<text x=\"10\" y=\"50\"><tspan dx=\"5\">C</tspan></text>", "<text x=\"15\" y=\"50\">C</text>"},
        }) {
            String content = draw("<svg width=\"200\" height=\"100\">" + test[0] + "</svg>");
            assertEquals(draw("<svg width=\"200\" height=\"100\">" + test[1] + "</svg>"), content, test[0]);
            assertFalse(content.isEmpty(), test[0]);
        }
    }
}
