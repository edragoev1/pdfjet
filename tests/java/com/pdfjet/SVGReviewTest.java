/*
 * SVGReviewTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static com.pdfjet.SVGFilterTest.at;
import static com.pdfjet.SVGGradientTest.newSVG;
import static com.pdfjet.SVGImageTest.drawAsItIs;
import static com.pdfjet.SVGMaskTest.maskPDF;
import static com.pdfjet.SVGPatternTest.repeat;
import static com.pdfjet.SVGPixelsTest.assertPixel;
import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * The findings of the review of the SVG images of 29 December 2026.
 */
class SVGReviewTest {
    private static final String RECT = "<rect width='40' height='30'/>";
    private static final String STOPS = "<stop stop-color='red'/><stop offset='1' stop-color='blue'/>";
    private static final String FILTERED = "<rect x='50' y='50' width='60' height='40' filter='url(#f)'/>";

    private static final String HALF = "<g id='h' style='transform-box:fill-box;transform-origin:center;"
            + "transform:rotate(45deg)'><rect width='50%' height='10'/></g>";

    // Fails unless the two are drawn the same: what a browser draws for the first is
    // plain in the second.
    private static void assertSame(String name, String svg, String plain) throws Exception {
        String got = drawAsItIs("<svg width='100' height='100'>" + svg + "</svg>");
        assertEquals(drawAsItIs("<svg width='100' height='100'>" + plain + "</svg>"), got, name);
        assertTrue(got.contains("\n"), name);
    }

    @Test
    void theSameIsDrawnForTheSame() throws Exception {
        // A font is before the font-size that is after it
        assertSame("font",
                "<text y='50' style='font:10px serif;font-size:30px'>a</text>",
                "<text y='50' font-family='serif' font-size='30'>a</text>");
        assertSame("font last",
                "<text y='50' style='font-size:30px;font:10px serif'>a</text>",
                "<text y='50' font-family='serif' font-size='10'>a</text>");
        // A size that is no length leaves the attribute
        assertSame("calc",
                "<rect width='40' height='30' style='width:calc(1px + 2px);height:none'/>",
                RECT);
        assertSame("negative",
                "<rect width='40' height='30' style='width:-4px'/>",
                RECT);
        assertSame("auto",
                "<rect width='40' height='30' rx='5' style='rx:auto'/>",
                RECT);
        assertSame("auto width",
                RECT + "<rect width='40' height='30' style='width:auto'/>",
                RECT);
        assertSame("em",
                "<rect width='4' height='30' font-size='10' style='width:4em'/>",
                RECT);
        assertSame("negative x",
                "<rect x='4' width='40' height='30' style='x:-9px'/>",
                "<rect x='-9' width='40' height='30'/>");
        // An svg element in another has those of its attributes
        assertSame("nested",
                "<svg x='5' width='40' height='30' style='x:20px;width:9px'>" + RECT + "</svg>",
                "<svg x='5' width='40' height='30'>" + RECT + "</svg>");
        // What is not inherited is not taken from the element around it
        assertSame("unset",
                "<g opacity='.5'><rect width='40' height='30' style='opacity:unset'/></g>",
                "<g opacity='.5'>" + RECT + "</g>");
        assertSame("no variable",
                "<g opacity='.5'><rect width='40' height='30' style='opacity:var(--none)'/></g>",
                "<g opacity='.5'>" + RECT + "</g>");
        assertSame("inherit",
                "<g opacity='.5'><rect width='40' height='30' style='opacity:inherit'/></g>",
                "<g opacity='.5'><rect width='40' height='30' opacity='.5'/></g>");
        assertSame("unset fill",
                "<g fill='red'><rect width='40' height='30' fill='lime' style='fill:unset'/></g>",
                "<g fill='red'>" + RECT + "</g>");
        // Lengths in the font size
        assertSame("pattern",
                "<pattern id='p' font-size='10' width='2em' height='4ex' "
                        + "patternUnits='userSpaceOnUse'><circle r='9'/></pattern>"
                        + "<rect width='40' height='30' fill='url(#p)'/>",
                "<pattern id='p' width='20' height='20' patternUnits='userSpaceOnUse'><circle r='9'/>"
                        + "</pattern><rect width='40' height='30' fill='url(#p)'/>");
        assertSame("gradient",
                "<linearGradient id='g' font-size='10' x2='3em' gradientUnits='userSpaceOnUse'>" + STOPS
                        + "</linearGradient><rect width='40' height='30' fill='url(#g)'/>",
                "<linearGradient id='g' x2='30' gradientUnits='userSpaceOnUse'>" + STOPS
                        + "</linearGradient><rect width='40' height='30' fill='url(#g)'/>");
        assertSame("marker",
                "<marker id='m' font-size='10' markerWidth='2em' markerHeight='1em' refX='.5em'>" + RECT
                        + "</marker><path d='M20 20H50' marker-end='url(#m)'/>",
                "<marker id='m' markerWidth='20' markerHeight='10' refX='5'>" + RECT
                        + "</marker><path d='M20 20H50' marker-end='url(#m)'/>");
        // The variables of a stop
        assertSame("stop-opacity",
                "<g style='--o:.2'><linearGradient id='g'>"
                        + "<stop stop-color='red' style='stop-opacity:var(--o)'/></linearGradient></g>"
                        + "<rect width='40' height='30' fill='url(#g)'/>",
                "<linearGradient id='g'><stop stop-color='red' stop-opacity='.2'/></linearGradient>"
                        + "<rect width='40' height='30' fill='url(#g)'/>");
        // The fill-box of a group and a use is that of what is in it
        assertSame("fill-box",
                "<g style='transform-box:fill-box;transform-origin:center;transform:scale(2)'>"
                        + "<rect x='20' y='20' width='10' height='10'/><g transform='translate(20 20)'>"
                        + "<rect x='20' y='20' width='10' height='10'/></g></g>",
                "<g transform='translate(35 35) scale(2) translate(-35 -35)'>"
                        + "<rect x='20' y='20' width='10' height='10'/><g transform='translate(20 20)'>"
                        + "<rect x='20' y='20' width='10' height='10'/></g></g>");
        assertSame("fill-box use",
                "<defs><rect id='r' x='20' y='20' width='10' height='10'/></defs>"
                        + "<use href='#r' x='10' style='transform-box:fill-box;transform-origin:0 "
                        + "0;transform:scale(2)'/>",
                "<g transform='translate(30 20) scale(2)'><rect width='10' height='10'/></g>");
        String symbol = "<symbol id='s' style='transform-box:fill-box;transform-origin:0 0;transform:scale(2)'>"
                + "<rect x='20' y='20' width='10' height='10'/></symbol>";
        assertSame("fill-box symbol",
                symbol + "<use href='#s' width='50' height='50'/>",
                "<defs>" + symbol + "</defs><use href='#s' width='50' height='50'/>");
        assertSame("fill-box in two viewports",
                HALF + "<svg width='40' height='40'><use href='#h'/></svg>",
                HALF + "<svg width='40' height='40'>" + HALF.replace(" id='h'", "") + "</svg>");
        assertSame("fill-box around",
                "<g style='transform-box:fill-box;transform-origin:0 0;transform:scale(2)'>"
                        + "<g style='transform-box:fill-box;transform-origin:0 0;transform:scale(3)'>"
                        + "<rect x='20' y='20' width='10' height='10'/></g></g>",
                "<g transform='translate(20 20) scale(6)'><rect width='10' height='10'/></g>");
    }

    private static void assertSize(String attributes, float w, float h) throws Exception {
        SVGImage image = newSVG("<svg " + attributes + "><rect width='9' height='9'/></svg>");
        assertEquals(w, image.getWidth(), attributes);
        assertEquals(h, image.getHeight(), attributes);
    }

    @Test
    void theSizeOfTheRootInItsStyle() throws Exception {
        assertSize("width='80' height='40' style='width:100%;height:auto'", 80f, 40f);
        assertSize("width='80' height='40' style='width:calc(1px);height:9vh'", 80f, 40f);
        assertSize("width='80' height='40' style='width:20px;height:2em;font-size:10px'", 20f, 20f);
        assertSize("width='2em' height='1ex'", 32f, 8f);
    }

    @Test
    void theRegionOfAFilterInTheFontSize() throws Exception {
        String flood = "color-interpolation-filters='sRGB'><feFlood flood-color='blue' ";
        String size = "x='6em' y='6em' width='2em' height='1em' ";
        for (String filter : new String[] {
                "<filter id='f' font-size='10' " + flood + size + "/></filter>",
                "<filter id='f' font-size='10' filterUnits='userSpaceOnUse' " + size + flood
                        + "/><feTile/></filter>"}) {
            SVGPicture picture = SVGPixelsTest.picture(filter + FILTERED);
            assertPixel(filter, picture, 75, 65, 0, 0, 255, 255);
            assertPixel(filter, picture, 85, 65);
            assertPixel(filter, picture, 75, 75);
        }
    }

    @Test
    void theVariablesOfAFlood() throws Exception {
        SVGPicture picture = SVGPixelsTest.picture("<g style='--o:.2'><filter id='f' "
                + "color-interpolation-filters='sRGB'><feFlood flood-color='blue' style='flood-opacity:var(--o)'/>"
                + "<feTile/></filter></g>" + FILTERED);
        assertPixel("flood", picture, 75, 65, 0, 0, 255, 51);
    }

    @Test
    void theBiasOfAConvolution() throws Exception {
        // The bias is of what is there: none is added around the shape
        SVGPicture picture = SVGPixelsTest.picture("<filter id='f' color-interpolation-filters='sRGB'>"
                + "<feConvolveMatrix order='1' kernelMatrix='0' divisor='1' bias='.5'/></filter>"
                + "<rect x='50' y='50' width='60' height='40' fill-opacity='.4' filter='url(#f)'/>");
        assertEquals(51.0, (double) at(picture, 75, 65)[0], 3.0);
        assertPixel("around", picture, 47, 47);
    }

    // Returns the x of what is after a tspan of the content.
    private static double endOf(String content, String attributes) throws Exception {
        SVGImage image = newSVG("<svg width='300' height='100'><text y='50' font-size='20'><tspan " + attributes + ">"
                + content + "</tspan><tspan>|</tspan></text></svg>");
        image.drawOn(new Page(TestSupport.newPDF(), Letter.PORTRAIT));
        List<SVGText.Run> runs = image.paths.get(0).text.runs;
        SVGText.Run last = runs.get(runs.size() - 1);
        return (last.letters != null && !last.letters.isEmpty()) ? last.letters.get(0).x : (double) last.px;
    }

    @Test
    void aTextLengthAroundAnother() throws Exception {
        String inner = "<tspan textLength='30'>At</tspan>";
        for (String adjust : new String[] {"", " lengthAdjust='spacingAndGlyphs'"}) {
            for (String content : new String[] {"AV" + inner + "o", inner + "o", "AV" + inner, inner,
                    "A<tspan textLength='60'>V" + inner + "o</tspan>x", "A<tspan>V</tspan>t"}) {
                // One thing has no space to spread
                double want = (adjust.isEmpty() && content.equals(inner)) ? 30.0 : 120.0;
                assertEquals(want, endOf(content, "textLength='120'" + adjust), 0.02, content + adjust);
            }
        }
    }

    @Test
    void theClipOfAFilteredGroupInPDFA1() throws Exception {
        String content = maskPDF("<clipPath id='c'><rect x='7' y='7' width='20' height='20'/></clipPath>"
                + "<filter id='f'><feOffset dx='3'/></filter><g clip-path='url(#c)' filter='url(#f)'>"
                + "<rect width='50' height='50'/><rect x='9' width='50' height='50' fill='red'/></g>",
                Compliance.PDF_A_1B)[0];
        assertTrue(content.contains("7 785 m\n27 785 l\n"), content);
    }

    @Test
    void theRootOfAFileInAnImage() throws Exception {
        String content = drawAsItIs("<svg width='100' height='100'><image width='50' height='50' "
                + "href=\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='100' height='100' "
                + "style='background:red;transform:scale(.5)'%3E%3Crect width='100' height='100' fill='blue'/%3E"
                + "%3C/svg%3E\"/></svg>");
        int background = content.indexOf("1 0 0 rg\n");
        int shape = content.indexOf("0 0 1 rg\n");
        assertTrue(background >= 0 && shape > background, content);
        assertTrue(content.substring(shape).contains("12.5 779.5 m\n37.5 779.5 l\n"), content);
    }

    @Test
    void aPictureAddedToAFileIsNotInterpolated() throws Exception {
        // The file may be a PDF/A, which does not allow it
        List<PDFobj> objects = TestSupport.read(MergeTest.onePagePDF("/Resources << >>"));
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, pdf.getPageObjects(objects).get(0));
        newSVG("<svg width='100' height='100'>" + SVGPatternTest.picture("width='50' height='50'") + "</svg>")
                .drawOn(page);
        page.complete(objects);
        int pictures = 0;
        for (PDFobj obj : objects) {
            if (obj.dict.contains("/Image")) {
                pictures++;
            }
            assertFalse(obj.dict.contains("/Interpolate"), obj.dict.toString());
        }
        assertTrue(pictures > 0);
    }

    @Test
    void fillBoxesInEachOtherAreMeasuredOnce() throws Exception {
        String group = "<g style='transform-box:fill-box;transform-origin:center;transform:scale(.99)'>";
        newSVG("<svg width='100' height='100'>" + repeat(group, 40) + "<rect width='50' height='50'/>"
                + repeat("</g>", 40) + "</svg>");
    }

    @Test
    void sinesAreSteady() {
        assertArrayEquals(new double[] {0, 1, -1, 0, 0, 0}, SVGState.parseTransform("rotate(90)", null), 0.0);
        double[] flat = SVGState.parseTransform("matrix(1 1.8 0 0 0 0) rotate(10)", null);
        assertEquals(0.98480775301221, flat[0], 0.0);
        assertEquals(-0.17364817766693, flat[2], 0.0);
    }
}
