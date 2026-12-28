/*
 * SVGFilterTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static com.pdfjet.SVGGradientTest.count;
import static com.pdfjet.SVGGradientTest.gradientPDF;
import static com.pdfjet.SVGGradientTest.newSVG;
import static com.pdfjet.SVGMaskTest.forms;
import static com.pdfjet.SVGPatternTest.repeat;
import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * The filters of the SVG images: their shadows and their blurs.
 */
class SVGFilterTest {
    private static final String SHADOW = "<filter id='f' x='-1' y='-1' width='3' height='3'>"
            + "<feDropShadow dx='10' dy='20' stdDeviation='4' flood-color='#0000ff' flood-opacity='0.5'/></filter>";

    private static String svgOf(String content) {
        return "<svg width='300' height='300'>" + content + "</svg>";
    }

    // Returns what the filters of the SVG image draw, the parts of each after
    // those of the one before.
    static List<SVGFilterDraw.Part> parts(String svg) throws Exception {
        SVGImage image = newSVG(svgOf(svg));
        PDF pdf = TestSupport.newPDF();
        image.drawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.complete();
        List<SVGFilterDraw.Part> parts = new ArrayList<SVGFilterDraw.Part>();
        for (SVGPath path : image.paths) {
            if (image.filtered.containsKey(path)) {
                parts.addAll(image.filtered.get(path));
            }
        }
        return parts;
    }

    // Returns the parts, and that there are so many of them.
    private static List<SVGFilterDraw.Part> parts(int count, String svg) throws Exception {
        List<SVGFilterDraw.Part> parts = parts(svg);
        assertEquals(count, parts.size(), svg);
        return parts;
    }

    // Returns the content of the page and the PDF of an image of 300 by 300 with
    // the content.
    static String[] filterPDF(String svg, Compliance compliance) throws Exception {
        return gradientPDF(svgOf(svg), compliance);
    }

    // Returns the alpha, 0 to 255, of the picture at the point of the image, and
    // its color there.
    private static int[] at(SVGPicture picture, double x, double y) throws Exception {
        assertNotNull(picture);
        double[] inverse = SVGRaster.inverse(picture.matrix);
        ImageData data = picture.data;
        int column = (int) Math.floor((inverse[0]*x + inverse[2]*y + inverse[4])*data.pixelWidth);
        int row = (int) Math.floor((inverse[1]*x + inverse[3]*y + inverse[5])*data.pixelHeight);
        if (column < 0 || row < 0 || column >= data.pixelWidth || row >= data.pixelHeight) {
            return new int[4];
        }
        byte[] alpha = Decompressor.inflate(data.alpha);
        assertEquals(data.pixelWidth*data.pixelHeight, alpha.length);
        int at = row*data.pixelWidth + column;
        byte[] colors = data.palette;
        int first = 0;
        if (colors == null) {
            colors = Decompressor.inflate(data.data);
            assertEquals(3*alpha.length, colors.length);
            first = 3*at;
        }
        return new int[] {alpha[at] & 0xFF, colors[first] & 0xFF, colors[first + 1] & 0xFF, colors[first + 2] & 0xFF};
    }

    private static void assertAlpha(String name, SVGPicture picture, double x, double y, int alpha) throws Exception {
        assertEquals((double) alpha, (double) at(picture, x, y)[0], 5.0, name);
    }

    private static void assertColor(SVGPicture picture, double x, double y, int r, int g, int b) throws Exception {
        int[] at = at(picture, x, y);
        assertArrayEquals(new int[] {at[0], r, g, b}, at);
    }

    @Test
    void aShadowIsAPictureUnderTheElement() throws Exception {
        String svg = SHADOW + "<rect x='50' y='50' width='60' height='40' fill='red' filter='url(#f)'/>";
        List<SVGFilterDraw.Part> parts = parts(2, svg);
        assertTrue(parts.get(1).graphic);
        SVGPicture picture = parts.get(0).picture;
        // The rectangle moved by 10, 20: half of it at its edge, a quarter at a corner
        assertAlpha("middle", picture, 90, 90, 127);
        assertAlpha("edge", picture, 60, 90, 64);
        assertAlpha("corner", picture, 60, 70, 32);
        assertAlpha("a deviation out", picture, 56, 90, 20);
        assertAlpha("outside", picture, 46, 90, 0);
        assertColor(picture, 90, 90, 0, 0, 255);
        String[] result = filterPDF(svg, Compliance.PDF_1_7);
        int at = result[0].indexOf(" Do\n");
        assertTrue(at >= 0 && at <= result[0].indexOf("1 0 0 rg\n50 742 m\n"), result[0]);
        assertEquals(2, count(result[1], "/Subtype /Image"));
    }

    @Test
    void aShadowWithNoBlurIsNoPicture() throws Exception {
        String[] result = filterPDF("<filter id='f'><feDropShadow dx='1' dy='2' stdDeviation='0' flood-color='blue' "
                + "flood-opacity='.5'/></filter><rect x='50' y='50' width='60' height='40' fill='red' "
                + "filter='url(#f)'/>", Compliance.PDF_1_7);
        assertFalse(result[1].contains("/Subtype /Image"));
        assertTrue(result[0].contains("1 0 0 1 1 -2 cm\n"), result[0]);
        assertTrue(result[0].contains("0 0 1 rg\n"), result[0]);
        assertTrue(result[1].contains("/S /Alpha"));
    }

    @Test
    void aBlurIsInTheColorsOfTheElement() throws Exception {
        String blur = "' x='-1' y='-1' width='3' height='3'><feGaussianBlur stdDeviation='4'/></filter>";
        SVGPicture picture = parts(1, "<filter id='f" + blur + "<rect x='50' y='50' width='60' height='40' "
                + "fill='#c80' opacity='0.4' filter='url(#f)'/>").get(0).picture;
        assertNotNull(picture.data.palette);
        assertAlpha("one color", picture, 80, 70, 255);     // The opacity is that of the group
        // Of two colors they mix in linear RGB, where half and half is lighter
        for (boolean linear : new boolean[] {true, false}) {
            picture = parts(1, "<filter id='f" + (linear ? "" : "' color-interpolation-filters='sRGB") + blur
                    + "<g filter='url(#f)'><rect x='50' y='50' width='30' height='60' fill='red'/>"
                    + "<rect x='80' y='50' width='30' height='60' fill='lime'/></g>").get(0).picture;
            int[] left = at(picture, 80, 80);
            int[] right = at(picture, 79.7, 80);
            double mixed = linear ? 188.0 : 128.0;
            assertEquals(mixed, (double) ((left[1] + right[1])/2), 8.0);
            assertEquals(mixed, (double) ((left[2] + right[2])/2), 8.0);
            assertEquals(0.0, (double) ((left[3] + right[3])/2), 8.0);
        }
    }

    @Test
    void theStepsOfAnExportedShadowAreOne() throws Exception {
        String filter = "<filter id='f' x='0' y='0' width='300' height='300' filterUnits='userSpaceOnUse'>"
                + "<feFlood flood-opacity='0' result='bg'/><feColorMatrix in='SourceAlpha' values='0 0 0 0 0 0 0 0 0 0 "
                + "0 0 0 0 0 0 0 0 127 0' result='hard'/><feOffset dy='20'/><feGaussianBlur stdDeviation='4'/>"
                + "<feComposite in2='hard' operator='out'/>"
                + "<feColorMatrix values='0 0 0 0 1 0 0 0 0 0 0 0 0 0 0 0 0 0 0.5 0'/>"
                + "<feBlend in2='bg' result='shadow'/><feBlend in='SourceGraphic' in2='shadow'/></filter>";
        List<SVGFilterDraw.Part> parts = parts(2, filter
                + "<rect x='50' y='50' width='60' height='40' fill='white' filter='url(#f)'/>");
        assertEquals(0, parts.get(0).cut);
        assertTrue(parts.get(1).graphic);
        assertAlpha("shadow", parts.get(0).picture, 80, 95, 125);
        assertColor(parts.get(0).picture, 80, 95, 255, 0, 0);
        // Under an element that is see-through the shadow is cut out by its shape
        parts = parts(2, filter
                + "<rect x='50' y='50' width='60' height='40' fill-opacity='.5' filter='url(#f)'/>");
        assertAlpha("cut", parts.get(0).picture, 80, 80, 0);
    }

    @Test
    void aShadowDoesNotShowThroughAnElementFadedWithIt() throws Exception {
        List<SVGFilterDraw.Part> parts = parts(2, "<filter id='f'><feDropShadow dx='0' dy='9' stdDeviation='2'/>"
                + "<feComponentTransfer><feFuncA type='linear' slope='0.5'/></feComponentTransfer></filter>"
                + "<rect x='50' y='50' width='60' height='40' fill='red' filter='url(#f)'/>");
        assertEquals(SVGFilter.Plane.OUT, parts.get(0).cut);
        assertEquals(0.5, parts.get(1).alpha, 0.0);
        assertAlpha("beside", parts.get(0).picture, 80, 93, 125);
    }

    @Test
    void anInnerShadowIsCutByTheElement() throws Exception {
        String svg = "<filter id='f'><feOffset in='SourceAlpha' dx='8'/><feGaussianBlur stdDeviation='3'/>"
                + "<feComposite in2='SourceAlpha' operator='arithmetic' k2='-1' k3='1'/>"
                + "<feColorMatrix values='0 0 0 0 0 0 0 0 0 1 0 0 0 0 0 0 0 0 1 0'/><feBlend in2='SourceGraphic'/>"
                + "</filter><rect x='50' y='50' width='60' height='40' fill='red' filter='url(#f)'/>";
        List<SVGFilterDraw.Part> parts = parts(2, svg);
        assertTrue(parts.get(0).graphic);
        assertEquals(SVGFilter.Plane.IN, parts.get(1).cut);
        assertAlpha("left", parts.get(1).picture, 51, 70, 250);
        assertAlpha("middle", parts.get(1).picture, 80, 70, 0);
        assertEquals(1, count(filterPDF(svg, Compliance.PDF_1_7)[1], "/S /Alpha"));
    }

    @Test
    void theFunctionsOfAFilterProperty() throws Exception {
        String rect = "<rect x='50' y='50' width='60' height='40' color='lime' style='filter:";
        assertAlpha("edge", parts(2, rect + "drop-shadow(rgba(0, 0, 255, 0.5) 10px 20px 4px)'/>").get(0).picture,
                60, 90, 64);
        assertAlpha("blur", parts(1, rect + "grayscale(1) blur(4px) opacity(50%)'/>").get(0).picture, 50, 70, 64);
        SVGFilterDraw.Part part = parts(2, rect + "drop-shadow(1px 2px)'/>").get(0);
        assertNull(part.picture);
        assertEquals(0x00FF00, part.color);
        assertEquals(1.0, part.dx, 0.0);
        assertEquals(2.0, part.dy, 0.0);
    }

    @Test
    void oneThatIsNotDrawnLeavesTheElementAsItIs() throws Exception {
        String rect = "<rect x='50' y='50' width='60' height='40' fill='red' filter='url(#f)'/>";
        String plain = filterPDF(rect, Compliance.PDF_1_7)[0];
        for (String filter : new String[] {
                "", "<filter id='f'/>", "<filter id='f'><feTurbulence/></filter>",
                "<filter id='f'><feTurbulence/><feDisplacementMap in='SourceGraphic' in2='t'/></filter>",
                "<filter id='f'><feColorMatrix type='luminanceToAlpha' values='0'/></filter>",
                "<filter id='f'><feOffset/><feGaussianBlur stdDeviation='0'/></filter>",
                "<filter id='f' width='0'><feGaussianBlur stdDeviation='3'/></filter>",
                "<filter id='f'>" + repeat("<feGaussianBlur stdDeviation='3'/>", 65) + "</filter>"}) {
            String content = filterPDF(filter + rect, Compliance.PDF_1_7)[0];
            // An image with a filter is cut off at its edge
            content = content.replace("q\n0 792 m\n300 792 l\n300 492 l\n0 492 l\nh\nW\nn\n", "");
            assertTrue(content.contains("1 0 0 rg\n50 742 m\n110 742 l\n110 702 l\n50 702 l\nf\n"), content);
            assertFalse(content.contains(" Do\n"), content);
            assertTrue(content.length() <= plain.length() + 100, content);
        }
    }

    @Test
    void ofATextAndUnderAClipPath() throws Exception {
        SVGPicture picture = parts(2, SHADOW + "<text x='50' y='90' font-size='80' filter='url(#f)'>l</text>")
                .get(0).picture;
        int most = 0;
        for (int x = 60; x < 90; x++) {
            most = Math.max(most, at(picture, x, 80)[0]);
        }
        assertTrue(most >= 60 && most <= 120, "an alpha of " + most);
        // The clip path of the element clips its shadow, but not what is blurred
        String svg = SHADOW + "<clipPath id='c'><rect x='50' y='50' width='70' height='70'/></clipPath>"
                + "<rect x='50' y='50' width='90' height='40' clip-path='url(#c)' filter='url(#f)'/>";
        String content = filterPDF(svg, Compliance.PDF_1_7)[0];
        assertEquals(2, count(content, "120 672 l\n"), content);
        assertAlpha("past the clip", parts(svg).get(0).picture, 135, 90, 127);
    }

    @Test
    void ofAStrokeAGradientAndAPicture() throws Exception {
        String filter = "<filter id='f' x='-1' y='-1' width='3' height='3'>"
                + "<feDropShadow dx='0' dy='0' stdDeviation='2'/></filter>";
        // A box of no height, so the filter is not drawn
        parts(1, filter + "<path d='M40 60 H140' stroke='red' stroke-width='20' stroke-dasharray='40 20' "
                + "filter='url(#f)'/>");
        SVGPicture picture = parts(filter + "<path d='M40 60 H140 V100' stroke='red' fill='none' stroke-width='20' "
                + "stroke-dasharray='40 20' filter='url(#f)'/>").get(0).picture;
        assertAlpha("dash", picture, 60, 60, 255);
        assertAlpha("gap", picture, 90, 60, 0);
        assertAlpha("end of a dash", picture, 80, 60, 124);
        picture = parts(filter + "<linearGradient id='g'><stop/><stop offset='1' stop-opacity='0'/></linearGradient>"
                + "<rect x='50' y='50' width='100' height='40' fill='url(#g)' filter='url(#f)'/>").get(0).picture;
        assertAlpha("gradient", picture, 75, 70, 191);
        assertAlpha("gradient", picture, 125, 70, 64);
        picture = parts(2, filter + "<image x='50' y='50' width='100' height='100' href='data:;base64,"
                + SVGPatternTest.PICTURE + "' filter='url(#f)'/>").get(0).picture;
        assertAlpha("picture", picture, 100, 100, 255);
    }

    @Test
    void isScaledWithTheImageAndDrawnOnce() throws Exception {
        SVGImage image = newSVG(svgOf(SHADOW + "<rect x='50' y='50' width='60' height='40' filter='url(#f)'/>"
                + "<rect x='150' y='50' width='60' height='40' filter='url(#f)'/>"));
        image.scaleBy(0.5f);
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        for (int i = 0; i < 3; i++) {
            image.drawOn(new Page(pdf, Letter.PORTRAIT));
        }
        pdf.complete();
        // A picture and its soft mask
        assertEquals(2, count(TestSupport.latin1(bos.toByteArray()), "/Subtype /Image"));
        assertAlpha("half", image.filtered.get(image.paths.get(0)).get(0).picture, 45, 45, 127);
        assertAlpha("half", image.filtered.get(image.paths.get(1)).get(0).picture, 95, 45, 127);
    }

    @Test
    void isLeftOutInPDFA1() throws Exception {
        String[] result = filterPDF(SHADOW + "<rect x='50' y='50' width='60' height='40' fill='red' "
                + "filter='url(#f)'/>", Compliance.PDF_A_1B);
        assertFalse(result[1].contains("/SMask"));
        assertFalse(result[0].contains(" Do\n"), result[0]);
        assertTrue(result[0].contains("1 0 0 rg\n"), result[0]);
    }

    private static void assertTakes(String name, long limit, String svg) throws Exception {
        long took = TestSupport.shortestMillis(limit, () -> parts(svg));
        assertTrue(took < limit, name + " took " + took + " ms");
    }

    @Test
    void areLimited() throws Exception {
        String page = "<rect width='300' height='300' filter='url(#f)'/>";
        String wide = "<filter id='f'><feGaussianBlur stdDeviation='1'/>";
        assertTakes("many", 10000, wide + "</filter>" + repeat(page, 1000));
        assertTakes("doubled", 10000, wide
                + repeat("<feComposite operator='arithmetic' k1='.5' k2='.3' k3='.3'/>", 60)
                + "<feColorMatrix values='0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0'/></filter>" + page);
        assertTakes("merged", 10000, wide
                + repeat("<feMerge><feMergeNode/><feMergeNode/></feMerge>", 60) + "</filter>" + page);
        assertTakes("far", 10000, wide
                + "</filter><path d='M0 0L1e8 1e8' stroke='red' stroke-dasharray='1 1' filter='url(#f)'/>");
        assertTakes("huge", 10000, "<filter id='f'><feDropShadow dx='1e30' dy='1e5' stdDeviation='1e30'/></filter>"
                + page + "<rect x='1e30' width='1e35' height='1e38' stroke='red' stroke-width='1e20' "
                + "filter='url(#f)'/>");
        SVGImage image = newSVG(svgOf(wide + "</filter><path filter='url(#f)' d='M0 0"
                + repeat("L300 300L1 0", 400000) + "'/>"));
        PDF pdf = TestSupport.newPDF();
        Page drawn = new Page(pdf, Letter.PORTRAIT);
        assertEquals("The shadows and the blurs of the SVG are too many to draw.",
                assertThrows(IllegalStateException.class, () -> image.drawOn(drawn)).getMessage());
        assertThrows(Exception.class, pdf::complete);
    }

    @Test
    void onAPageThatWasRead() throws Exception {
        List<PDFobj> objects = TestSupport.read(PDFTest.pdfWithObjects(new String[] {
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"}));
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        SVGImage image = newSVG(svgOf(SHADOW
                + "<rect x='50' y='50' width='60' height='40' filter='url(#f)'/>"));
        Page page = new Page(pdf, pdf.getPageObjects(objects).get(0));
        image.drawOn(page);
        page.complete(objects);
        pdf.addObjects(objects);
        pdf.complete();
        assertEquals(2, count(TestSupport.latin1(bos.toByteArray()), "/Subtype /Image"));
    }

    @Test
    void aShadowTooFarAwayLeavesTheElement() throws Exception {
        String content = filterPDF("<filter id='f' filterUnits='userSpaceOnUse' x='-1e6' y='0' width='2e6' "
                + "height='300'><feDropShadow dx='1e6' dy='0' stdDeviation='0'/></filter><g transform='scale(1e5)'>"
                + "<rect width='9e-5' height='9e-5' fill='red' filter='url(#f)'/></g>", Compliance.PDF_1_7)[0];
        assertTrue(content.contains("1 0 0 rg\n0 792 m\n"), content);
    }

    @Test
    void filtersInFiltersDrawWhatTheyHoldOnce() throws Exception {
        String in = repeat("<g filter='url(#f)'>", 40) + "<rect width='9' height='9'/>" + repeat("</g>", 40);
        assertEquals(40, forms(filterPDF("<filter id='f' x='-9' y='-9' width='19' height='19'>"
                + "<feDropShadow dx='1' dy='1' stdDeviation='0'/></filter>" + in, Compliance.PDF_1_7)[1]).size());
        // Nor twice in PDF/A-1
        String content = filterPDF("<filter id='f'><feMerge><feMergeNode in='SourceGraphic'/>"
                + "<feMergeNode in='SourceGraphic'/></feMerge></filter>" + in, Compliance.PDF_A_1B)[0];
        assertEquals(1, count(content, "0 792 m\n9 792 l\n"), content);
    }

    @Test
    void ofAGradientThatHasNoInverse() throws Exception {
        for (String attributes : new String[] {
                "gradientTransform='matrix(1e160 1e160 1e160 1e160 0 0)'",
                "gradientTransform='matrix(1e-160 0 0 1e-160 0 0)'",
                "gradientTransform='scale(1e-120)' x2='1e200'", "x1='1e300' x2='-1e300'", "x1='5' x2='5'"}) {
            for (String blurred : new String[] {"", " in='SourceAlpha'"}) {
                parts("<filter id='f'><feGaussianBlur" + blurred + " stdDeviation='2'/></filter>"
                        + "<linearGradient id='g' gradientUnits='userSpaceOnUse' " + attributes + "><stop/>"
                        + "<stop offset='1' stop-color='red' stop-opacity='.5'/></linearGradient>"
                        + "<rect width='50' height='50' fill='url(#g)' filter='url(#f)'/>");
            }
        }
    }

    @Test
    void ofAMaskHasTheClipsOfTheMask() throws Exception {
        String svg = "<filter id='f' filterUnits='userSpaceOnUse' x='0' y='0' width='300' height='300'>"
                + "<feDropShadow dx='0' dy='120' stdDeviation='2'/></filter><clipPath id='c'>"
                + "<rect width='300' height='300'/></clipPath><mask id='m' maskUnits='userSpaceOnUse' x='0' y='0' "
                + "width='50' height='100'><rect width='300' height='300' fill='white'/></mask>";
        for (String clip : new String[] {"", " clip-path='url(#c)'"}) {
            SVGPicture picture = parts(svg + "<g filter='url(#f)'" + clip
                    + "><g mask='url(#m)'><rect width='200' height='80'/></g></g>").get(0).picture;
            assertAlpha("masked", picture, 25, 160, 255);
            assertAlpha("masked out", picture, 90, 160, 0);
        }
    }

    @Test
    void ofManyLinesInNoOrder() throws Exception {
        StringBuilder path = new StringBuilder("M0 0");
        long x = 1;
        for (int i = 0; i < 40000; i++) {
            x = x*7919 % 299993;
            path.append('L').append(x/1000).append('.').append(x % 1000).append(' ').append(1 - i % 2);
        }
        String blur = "<filter id='f' x='-1' width='3' y='-9' height='19'><feGaussianBlur stdDeviation='2'/></filter>";
        assertTakes("sorted", 6000, blur + "<path filter='url(#f)' d='" + path + "'/>");
        assertTakes("functions", 6000, "<style>rect{filter:" + repeat("a() ", 250000) + "blur(1px)}g{filter:"
                + repeat("a() ", 450) + "blur(1px)}</style>" + repeat("<g/><rect/>", 20000));
        // More than is drawn, but no more time either
        assertRefused("dashes", blur + "<path filter='url(#f)' fill='none' stroke='red' stroke-width='9' "
                + "stroke-dasharray='1 1' stroke-linejoin='round' stroke-linecap='round' d='M0 0"
                + repeat("L300 300L0 299", 2000) + "'/>");
        assertRefused("clips", blur + "<clipPath id='c'><rect width='300' height='300'/></clipPath>"
                + "<g filter='url(#f)'>" + repeat("<g clip-path='url(#c)'>", 40)
                + repeat("<rect width='300' height='300'/>", 100) + repeat("</g>", 41));
    }

    @Test
    void theBlurredStrokeOfATextIsClosed() throws Exception {
        // The left side of the E, which closes its contour, is as dark as its other upright
        SVGPicture picture = parts(1, "<filter id='f' x='-1' y='-1' width='3' height='3'>"
                + "<feGaussianBlur stdDeviation='1'/></filter><text x='50' y='200' font-size='200' "
                + "font-family='IBM Plex Sans' fill='none' stroke='#f00' stroke-width='6' filter='url(#f)'>BDEH</text>")
                .get(0).picture;
        // Across the middle of the lower half of each letter there are the edges of its contours, in pairs
        int edges = 0;
        boolean inside = false;
        for (double x = 40.0; x < 600.0; x += 0.5) {
            if ((at(picture, x, 165.0)[0] > 100) != inside) {
                inside = !inside;
                edges++;
            }
        }
        assertEquals(2*(4 + 4 + 2 + 4), edges);
    }

    private static void assertRefused(String name, String svg) throws Exception {
        long took = TestSupport.shortestMillis(6000,
                () -> assertThrows(IllegalStateException.class, () -> parts(svg), name));
        assertTrue(took < 6000, name + " took " + took + " ms");
    }
}
