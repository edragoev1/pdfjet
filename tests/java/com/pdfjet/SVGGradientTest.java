/*
 * SVGGradientTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

class SVGGradientTest {
    // Draws the SVG at 0, 0 on a Letter page and returns the page's content
    // and the PDF, uncompressed.
    private static String[] gradientPDF(String svg, Compliance compliance) throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.setCompression(false);
        pdf.setCompliance(compliance);
        pdf.setTitle("Gradients");
        Page page = new Page(pdf, Letter.PORTRAIT);
        SVGImage image = newSVG(svg);
        image.setAltDescription("A gradient");
        image.setLocation(0f, 0f);
        image.drawOn(page);
        String content = TestSupport.content(page);
        pdf.complete();
        return new String[] {content, TestSupport.latin1(bos.toByteArray())};
    }

    private static SVGImage newSVG(String svg) throws Exception {
        return new SVGImage(new ByteArrayInputStream(svg.getBytes(StandardCharsets.UTF_8)));
    }

    // Returns how many times the part is in the text.
    private static int count(String text, String part) {
        int n = 0;
        for (int i = text.indexOf(part); i >= 0; i = text.indexOf(part, i + part.length())) {
            n++;
        }
        return n;
    }

    private static final String STOPS =
            "<stop offset=\"0\" stop-color=\"#ff0000\"/><stop offset=\"1\" stop-color=\"#0000ff\"/>";

    @Test
    void aLinearGradientIsAnAxialShadingInTheBoundingBox() throws Exception {
        String[] result = gradientPDF("<svg width=\"200\" height=\"100\"><linearGradient id=\"g\">" + STOPS
                + "</linearGradient><rect x=\"20\" y=\"10\" width=\"100\" height=\"50\" fill=\"url(#g)\"/></svg>",
                Compliance.PDF_1_7);
        assertTrue(result[0].contains("W\nn\n100 0 0 -50 20 782 cm\n/Sh1 sh\nQ\n"), result[0]);
        String want = "/Shading <<\n/Sh1 << /ShadingType 2 /ColorSpace /DeviceRGB /Coords [ 0 0 1 0 ] /Domain [ 0 1 ] "
                + "/Function << /FunctionType 3 /Domain [ 0 1 ] /Functions [ << /FunctionType 2 /Domain [ 0 1 ] "
                + "/C0 [ 1 0 0 ] /C1 [ 0 0 1 ] /N 1 >> ] /Bounds [ ] /Encode [ 0 1 ] >> /Extend [ true true ] >>\n>>";
        assertTrue(result[1].contains(want), "no shading " + want);
    }

    @Test
    void aRadialGradientIsARadialShadingFromItsFocalPoint() throws Exception {
        String[] result = gradientPDF("<svg width=\"200\" height=\"200\"><radialGradient id=\"g\" fx=\"0.25\">"
                + STOPS + "</radialGradient><circle cx=\"100\" cy=\"100\" r=\"80\" fill=\"url(#g)\"/></svg>",
                Compliance.PDF_1_7);
        assertTrue(result[1].contains("/ShadingType 3 /ColorSpace /DeviceRGB /Coords [ 0.25 0.5 0 0.5 0.5 0.5 ]"),
                "no radial shading");
    }

    @Test
    void stopsOfOneOffsetMakeAHardEdgeAndOffsetsDoNotGoBack() throws Exception {
        String[] result = gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                + "<stop offset=\"20%\" stop-color=\"#ff0000\"/><stop offset=\"0.5\" stop-color=\"#00ff00\"/>"
                + "<stop offset=\"0.3\" stop-color=\"#0000ff\"/><stop offset=\"1\" stop-color=\"#000000\"/>"
                + "</linearGradient><rect width=\"100\" height=\"100\" fill=\"url(#g)\"/></svg>",
                Compliance.PDF_1_7);
        // Red to 0.2, red to green, then blue from 0.5 (its 0.3 is the 0.5 before
        // it) to black: four stops, a fifth at 0, and the empty piece left out
        String want = "/Bounds [ 0.2 0.5 ] /Encode [ 0 1 0 1 0 1 ]";
        assertTrue(result[1].contains(want) && result[1].contains("/C0 [ 0 0 1 ] /C1 [ 0 0 0 ]"), "no " + want);
    }

    @Test
    void userSpaceUnitsAndTheGradientTransformArePlaced() throws Exception {
        String[] result = gradientPDF("<svg width=\"200\" height=\"200\"><linearGradient id=\"g\""
                + " gradientUnits=\"userSpaceOnUse\" x1=\"50\" x2=\"150\" gradientTransform=\"translate(0 10)\">"
                + STOPS + "</linearGradient><g transform=\"scale(2)\"><rect width=\"50\" height=\"50\""
                + " fill=\"url(#g)\"/></g></svg>", Compliance.PDF_1_7);
        assertTrue(result[0].contains("2 0 0 -2 0 772 cm\n"), result[0]);
        assertTrue(result[1].contains("/Coords [ 50 0 150 0 ]"), result[0]);
    }

    @Test
    void aReflectedGradientRunsBackAndForthOverTheShape() throws Exception {
        String[] result = gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\" x1=\"0\" x2=\"0.5\""
                + " spreadMethod=\"reflect\">" + STOPS
                + "</linearGradient><rect width=\"100\" height=\"100\" fill=\"url(#g)\"/></svg>",
                Compliance.PDF_1_7);
        // Two copies over the shape, the second backwards: blue to red
        assertTrue(result[1].contains("/Coords [ 0 0 1 0 ] /Domain [ 0 2 ]")
                && result[1].contains("/C0 [ 1 0 0 ] /C1 [ 0 0 1 ] /N 1 >> << /FunctionType 2 /Domain [ 0 1 ] "
                        + "/C0 [ 0 0 1 ] /C1 [ 1 0 0 ]")
                && result[1].contains("/Bounds [ 1 ]"), "no reflected shading");
    }

    @Test
    void aGradientThatWouldRepeatTooOftenIsPadded() throws Exception {
        String[] result = gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\" x2=\"0.0001\""
                + " spreadMethod=\"repeat\">" + STOPS
                + "</linearGradient><rect width=\"100\" height=\"100\" fill=\"url(#g)\"/></svg>",
                Compliance.PDF_1_7);
        assertTrue(result[1].contains("/Domain [ 0 1 ] /Function"), "not padded");
    }

    @Test
    void aGradientOfOneColorIsAFillOfThatColor() throws Exception {
        String[] result = gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                + "<stop offset=\"0\" stop-color=\"#00ff00\"/><stop offset=\"1\" stop-color=\"lime\"/>"
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7);
        assertFalse(result[0].contains(" sh\n"), result[0]);
        assertTrue(result[0].startsWith("0 1 0 rg\n"), result[0]);
    }

    @Test
    void stopsOfOneOpacityDrawTheFillAtIt() throws Exception {
        String[] result = gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                + "<stop offset=\"0\" stop-color=\"red\" stop-opacity=\"0.5\"/>"
                + "<stop offset=\"1\" stop-color=\"rgba(0,0,255,0.5)\"/>"
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7);
        assertTrue(result[0].contains(" gs\n"), result[0]);
        assertTrue(result[1].contains("/ca 0.5"), result[0]);
    }

    @Test
    void oneShadingIsWrittenForTheShapesItFillsAlike() throws Exception {
        String[] result = gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + STOPS
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/>"
                + "<rect x=\"50\" width=\"30\" height=\"20\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7);
        assertEquals(2, count(result[0], "/Sh1 sh\n"), result[0]);
        assertEquals(1, count(result[1], "/ShadingType"), result[0]);
    }

    @Test
    void theShadingIsTheSameInPDFA1() throws Exception {
        String[] result = gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + STOPS
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>", Compliance.PDF_A_1B);
        assertTrue(result[1].contains("/ShadingType 2"), "no shading");
    }

    @Test
    void aPageThatWasReadGetsTheShadingInItsOwnResources() throws Exception {
        List<PDFobj> objects = TestSupport.read(PDFTest.pdfWithObjects(new String[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"}));
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, pdf.getPageObjects(objects).get(0));
        SVGImage image = newSVG("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + STOPS
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>");
        image.setLocation(0f, 0f);
        image.drawOn(page);
        page.complete(objects);
        String dict = String.join(" ", pdf.getPageObjects(objects).get(0).getDict());
        assertTrue(dict.contains("/Shading << /Sh1 << /ShadingType 2"), "page " + dict);
    }

    @Test
    void theBoundingBoxOfACurveIsItsReachNotItsControlPoints() {
        List<PathOp> operations = new ArrayList<PathOp>();
        operations.add(new PathOp('M', 0f, 0f));
        PathOp curve = new PathOp('C');
        curve.setCubicPoints(0f, 100f, 100f, 100f, 100f, 0f);
        operations.add(curve);
        double[] box = SVGGradient.bounds(operations);
        assertNotNull(box);
        assertTrue(box[0] == 0 && box[1] == 0 && box[2] == 100 && box[3] == 75,
                "box " + box[0] + " " + box[1] + " " + box[2] + " " + box[3]);
    }

    private static final String FADE = "<stop offset=\"0\" stop-color=\"#ff0000\"/>"
            + "<stop offset=\"1\" stop-color=\"#0000ff\" stop-opacity=\"0\"/>";

    @Test
    void stopsOfDifferentOpacitiesFadeTheFillThroughASoftMask() throws Exception {
        String[] result = gradientPDF("<svg width=\"200\" height=\"100\"><linearGradient id=\"g\">" + FADE
                + "</linearGradient><rect x=\"20\" y=\"10\" width=\"100\" height=\"50\" fill=\"url(#g)\"/></svg>",
                Compliance.PDF_1_7);
        String content = result[0];
        String pdf = result[1];
        assertTrue(content.startsWith("q\n/SM") && content.contains(" gs\n20 782 m\n")
                && content.contains("W\nn\n100 0 0 -50 20 782 cm\n/Sh1 sh\nQ\n") && !pdf.contains("/ca"), content);
        String[] wants = {
            "/BBox [20 732 120 782]\n/Group << /S /Transparency /CS /DeviceGray >>\n"
                + "/Resources << /Shading << /Sh1 << /ShadingType 2 /ColorSpace /DeviceGray /Coords [ 0 0 1 0 ] ",
            "/C0 [ 1 ] /C1 [ 0 ] /N 1 >> ] /Bounds [ ] /Encode [ 0 1 ] >> /Extend [ true true ] >> >> >>\n"
                + "/Length 30\n>>\nstream\n100 0 0 -50 20 782 cm\n/Sh1 sh\n\nendstream\n",
            "<< /Type /ExtGState /SMask << /Type /Mask /S /Luminosity /G ",
            "/C0 [ 1 0 0 ] /C1 [ 0 0 1 ] /N 1",
        };
        for (String want : wants) {
            assertTrue(pdf.contains(want), "no " + want);
        }
    }

    @Test
    void oneColorOfDifferentOpacitiesIsAFade() throws Exception {
        String[] result = gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                + "<stop offset=\"0\" stop-color=\"#fff\" stop-opacity=\"0.8\"/>"
                + "<stop offset=\"0.6\" stop-color=\"#fff\" stop-opacity=\"0\"/>"
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7);
        assertTrue(result[0].contains("/Sh1 sh\n") && result[1].contains("/C0 [ 0.8 ] /C1 [ 0 ]"), result[0]);
    }

    @Test
    void oneSoftMaskIsWrittenForTheShapesItFadesAlike() throws Exception {
        String[] result = gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + FADE
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/>"
                + "<rect width=\"10\" height=\"10\" fill=\"url(#g)\"/>"
                + "<rect x=\"50\" width=\"30\" height=\"20\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7);
        assertTrue(count(result[0], "/SM") == 3 && count(result[1], "/Subtype /Form") == 2
                && count(result[1], "/SMask") == 2, result[0]);
    }

    @Test
    void aFadeIsOpaqueInPDFA1() throws Exception {
        String[] result = gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + FADE
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>", Compliance.PDF_A_1B);
        assertTrue(!result[0].contains(" gs\n") && !result[1].contains("/SMask")
                && result[1].contains("/ShadingType 2"), result[0]);
    }

    @Test
    void aPageThatWasReadGetsTheSoftMaskInItsOwnResources() throws Exception {
        List<PDFobj> objects = TestSupport.read(PDFTest.pdfWithObjects(new String[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"}));
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, pdf.getPageObjects(objects).get(0));
        SVGImage image = newSVG("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + FADE
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>");
        image.setLocation(0f, 0f);
        image.drawOn(page);
        page.complete(objects);
        String dict = String.join(" ", pdf.getPageObjects(objects).get(0).getDict());
        assertTrue(dict.contains("/ExtGState << /SM") && dict.contains("/Shading << /Sh1 << /ShadingType 2"),
                "page " + dict);
    }

    // Draws two shapes of a fade on the page of the PDF with the entries, and
    // adds the objects to a new PDF, merged or as they are: returns the PDF
    // written and the content drawn.
    private static Object[] fadeOnAReadPage(String entries, boolean merge) throws Exception {
        List<PDFobj> objects = TestSupport.read(MergeTest.onePagePDF(entries));
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Page page = new Page(pdf, pdf.getPageObjects(objects).get(0));
        SVGImage image = newSVG("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + FADE
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/>"
                + "<rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>");
        image.setLocation(0f, 0f);
        image.drawOn(page);
        String content = TestSupport.content(page);
        page.complete(objects);
        if (merge) {
            pdf.merge(objects);
        } else {
            pdf.addObjects(objects);
        }
        pdf.complete();
        return new Object[] {bos.toByteArray(), content};
    }

    // Returns how many of the objects have a soft mask.
    private static int masks(List<PDFobj> objects) {
        int masks = 0;
        for (PDFobj obj : objects) {
            if (obj.dict.contains("/SMask")) {
                masks++;
            }
        }
        return masks;
    }

    @Test
    void aFadeOnAPageThatWasReadIsWrittenAfterTheObjectsOfThePDF() throws Exception {
        // The mask was written when it was drawn, so the objects of the PDF
        // that was read, which keep their numbers, could no longer be added:
        // "object 1 is already taken".
        for (boolean merge : new boolean[] {false, true}) {
            Object[] result = fadeOnAReadPage("/Resources << >>", merge);
            byte[] buf = (byte[]) result[0];
            assertEquals(2, count((String) result[1], "/SM1 gs\n"), "merge " + merge + ": " + result[1]);
            List<String> state = MergeTest.resource(buf, "/ExtGState", "/SM1");
            int i = state.indexOf("/G");
            assertTrue(i != -1 && state.contains("/Luminosity"), "merge " + merge + ": /SM1 is " + state);
            List<PDFobj> objects = TestSupport.read(buf);
            PDFobj group = objects.get(Integer.parseInt(state.get(i + 1)) - 1);
            String dict = String.join(" ", group.dict);
            assertTrue(dict.contains("/Subtype /Form") && dict.contains("/S /Transparency"),
                    "merge " + merge + ": the group is " + dict);
            assertEquals("10 0 0 -10 0 792 cm\n/Sh1 sh\n", TestSupport.latin1(group.getData()));
            assertEquals(1, masks(objects), "merge " + merge);
        }
    }

    @Test
    void aFadeOnPagesThatWereReadIsAddedOnceForTheirObjects() throws Exception {
        byte[] read = PDFTest.pdfWithObjects(new String[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"});
        PDF pdf = TestSupport.newPDF();
        // The second objects, read again, get objects of their own.
        for (int n = 0; n < 2; n++) {
            List<PDFobj> objects = TestSupport.read(read);
            for (PDFobj pageObj : pdf.getPageObjects(objects)) {
                Page page = new Page(pdf, pageObj);
                newSVG("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + FADE
                        + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>")
                        .drawOn(page);
                page.complete(objects);
            }
            List<PDFobj> pages = pdf.getPageObjects(objects);
            int i = pages.get(0).dict.indexOf("/SM1");
            int j = pages.get(1).dict.indexOf("/SM1");
            assertTrue(masks(objects) == 1 && i != -1 && j != -1
                    && pages.get(0).dict.get(i + 1).equals(pages.get(1).dict.get(j + 1)),
                    masks(objects) + " masks, pages " + pages.get(0).dict + " and " + pages.get(1).dict);
        }
    }

    @Test
    void theShadingAndMaskOfAReadPageAreNotThoseItHas() throws Exception {
        // A page that had /Sh1 and /SM1, as one that PDFjet drew a fade on, had
        // the new names taken: the fade drew the page's own shading.
        for (boolean merge : new boolean[] {false, true}) {
            Object[] result = fadeOnAReadPage("/Resources << /Shading << /Sh1 << /ShadingType 2 /ColorSpace "
                    + "/DeviceRGB /Coords [ 0 0 1 0 ] /Function << /FunctionType 2 /Domain [ 0 1 ] /C0 [ 0 0 0 ] "
                    + "/C1 [ 1 1 1 ] /N 1 >> >> >> /ExtGState << /SM2 << /ca 0.5 >> >> >>", merge);
            byte[] buf = (byte[]) result[0];
            String content = (String) result[1];
            assertTrue(content.contains("/SM3 gs\n") && content.contains("/Sh3 sh\n"),
                    "merge " + merge + ": " + content);
            assertTrue(MergeTest.resource(buf, "/Shading", "/Sh1").contains("/Function"), "merge " + merge);
            assertTrue(MergeTest.resource(buf, "/Shading", "/Sh3").contains("/Extend"), "merge " + merge);
            assertTrue(MergeTest.resource(buf, "/ExtGState", "/SM2").contains("/ca"), "merge " + merge);
            assertTrue(MergeTest.resource(buf, "/ExtGState", "/SM3").contains("/SMask"), "merge " + merge);
        }
    }

    @Test
    void anImageOfManyCopiesDrawsTheGradientsPastItsBudgetPadded() throws Exception {
        // 7 stops reflected 511 times, 4088 pieces a rect: 8 rects spend 32704
        StringBuilder svg = new StringBuilder();
        svg.append("<svg width=\"200\" height=\"100\"><linearGradient id=\"g\" gradientUnits=\"userSpaceOnUse\""
                + " x2=\"0.2\" spreadMethod=\"reflect\">");
        for (int i = 0; i < 7; i++) {
            svg.append("<stop offset=\"" + i + "e-1\" stop-color=\"#" + (100000 + i*11111) + "\"/>");
        }
        svg.append("</linearGradient>");
        for (int i = 0; i < 10; i++) {
            svg.append("<rect y=\"" + i + "\" width=\"102.2\" height=\"1\" fill=\"url(#g)\"/>");
        }
        svg.append("</svg>");
        String pdf = gradientPDF(svg.toString(), Compliance.PDF_1_7)[1];
        assertTrue(count(pdf, "/Domain [ 0 511 ]") == 2 && count(pdf, "/ShadingType 2") == 2,
                count(pdf, "/Domain [ 0 511 ]") + " reflected, " + count(pdf, "/ShadingType") + " shadings");
    }

    @Test
    void aFillPastTheBudgetOfTheImageIsTheMeanColorOfItsStops() throws Exception {
        // 256 stops, 257 pieces a fill: 255 fills spend 65535, and the rest are a color
        StringBuilder svg = new StringBuilder();
        svg.append("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">");
        for (int i = 0; i < 256; i++) {
            if (i % 2 == 0) {
                svg.append("<stop offset=\"" + i + "e-3\" stop-color=\"#ffffff\"/>");
            } else {
                svg.append("<stop offset=\"" + i + "e-3\" stop-color=\"#000000\"/>");
            }
        }
        svg.append("</linearGradient>");
        for (int i = 0; i < 260; i++) {
            svg.append("<rect width=\"10\" height=\"10\" fill=\"url(#g)\"/>");
        }
        svg.append("</svg>");
        String content = gradientPDF(svg.toString(), Compliance.PDF_1_7)[0];
        assertTrue(count(content, "/Sh1 sh\n") == 255 && count(content, " re\n") + count(content, "f\n") != 0,
                count(content, "/Sh1 sh\n") + " shadings drawn");
    }

    @Test
    void aGradientOfPiecesThatAreNotANumberIsPadded() throws Exception {
        // The inverse of the transform reaches -Infinity, and the t of the corners is NaN
        String[] result = gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\""
                + " gradientUnits=\"userSpaceOnUse\" x2=\"0\" y2=\"1\" gradientTransform=\"matrix(1e-300 0 0 1 1e9 0)\""
                + " spreadMethod=\"reflect\">" + STOPS
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>",
                Compliance.PDF_1_7);
        assertTrue(result[0].contains("0 0 0 -1 1000000000 792 cm\n/Sh1 sh\n"), result[0]);
        assertTrue(result[1].contains("/Coords [ 0 0 0 1 ] /Domain [ 0 1 ]"), "not padded");
        assertTrue(result[1].contains("/C0 [ 1 0 0 ] /C1 [ 0 0 1 ]"), "not padded");
    }
}
