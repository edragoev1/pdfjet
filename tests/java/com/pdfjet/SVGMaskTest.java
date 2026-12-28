/*
 * SVGMaskTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static com.pdfjet.SVGGradientTest.FADE;
import static com.pdfjet.SVGGradientTest.STOPS;
import static com.pdfjet.SVGGradientTest.count;
import static com.pdfjet.SVGGradientTest.gradientPDF;
import static com.pdfjet.SVGGradientTest.newSVG;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * The masks of the SVG images, and the gradients of strokes and texts, which
 * are drawn in forms of their own.
 */
class SVGMaskTest {
    // gradientPDF for an image of 100 by 100 with the content.
    static String[] maskPDF(String svg, Compliance compliance) throws Exception {
        return gradientPDF("<svg width=\"100\" height=\"100\">" + svg + "</svg>", compliance);
    }

    // Returns the streams of the forms of an uncompressed PDF, in turn.
    static List<String> forms(String pdf) {
        List<String> forms = new ArrayList<String>();
        String[] parts = pdf.split("/Subtype /Form", -1);
        for (int i = 1; i < parts.length; i++) {
            String stream = parts[i].substring(parts[i].indexOf("stream\n") + 7);
            forms.add(stream.substring(0, stream.indexOf("\nendstream")));
        }
        return forms;
    }

    private static final String MASK = "<mask id=\"m\"><rect width=\"60\" height=\"60\" fill=\"white\"/></mask>";
    private static final String MASKED = "<g mask=\"url(#m)\"><rect width=\"50\" height=\"50\" fill=\"red\"/>"
            + "<rect x=\"40\" width=\"50\" height=\"50\" fill=\"blue\"/></g>";

    @Test
    void aMaskFadesItsElementAsOneGroup() throws Exception {
        String[] result = maskPDF(MASK + MASKED, Compliance.PDF_1_7);
        String content = result[0];
        String pdf = result[1];
        List<String> forms = forms(pdf);
        assertEquals(2, forms.size());
        assertTrue(forms.get(0).contains("1 1 1 rg\n0 792 m\n60 792 l\n"), forms.get(0));
        assertTrue(forms.get(1).contains("1 0 0 rg\n") && forms.get(1).contains("0 0 1 rg\n"), forms.get(1));
        assertFalse(content.contains(" rg\n"), content);
        assertEquals(1, count(content, " gs\n"), content);
        assertEquals(1, count(content, " Do\n"), content);
        assertTrue(content.startsWith("q\n/SM"), content);
        assertEquals(1, count(pdf, "/SMask << /Type /Mask /S /Luminosity /G "));
        assertEquals(2, count(pdf, "/BBox [ 0 692 100 792 ] /Group << /S /Transparency /CS /DeviceRGB >>"));
        // 10 percent around the bounding box, 90 by 50, is where the mask is
        assertTrue(forms.get(0).contains("-9 797 m\n99 797 l\n99 737 l\n-9 737 l\n"), forms.get(0));
    }

    @Test
    void aMaskOfTypeAlphaFadesByItsAlpha() throws Exception {
        for (String mask : new String[] {
                "<mask id=\"m\" mask-type=\"alpha\">", "<mask id=\"m\" style=\"mask-type:alpha\">"}) {
            String pdf = maskPDF(mask + "<rect width=\"60\" height=\"60\" fill-opacity=\"0.5\"/></mask>" + MASKED,
                    Compliance.PDF_1_7)[1];
            assertTrue(pdf.contains("/SMask << /Type /Mask /S /Alpha /G ") && pdf.contains("/ca 0.5"), mask);
        }
    }

    @Test
    void theUnitsOfAMaskPlaceItsContentAndItsRegion() throws Exception {
        String pdf = maskPDF("<mask id=\"m\" maskContentUnits=\"objectBoundingBox\" maskUnits=\"userSpaceOnUse\""
                + " x=\"20\" y=\"20\" width=\"30\" height=\"30\">"
                + "<rect width=\"0.5\" height=\"1\" fill=\"white\"/></mask>"
                + "<rect x=\"10\" y=\"10\" width=\"40\" height=\"20\" mask=\"url(#m)\"/>", Compliance.PDF_1_7)[1];
        List<String> forms = forms(pdf);
        assertEquals(2, forms.size());
        assertTrue(forms.get(0).contains("20 772 m\n50 772 l\n50 742 l\n20 742 l\n")
                && forms.get(0).contains("10 782 m\n30 782 l\n30 762 l\n10 762 l\n"), forms.get(0));
    }

    @Test
    void aMaskInheritsFromTheElementsItIsInAndNotFromTheOneItMasks() throws Exception {
        String pdf = maskPDF("<g fill=\"lime\"><mask id=\"m\" opacity=\"0.5\" display=\"none\" transform=\"scale(2)\">"
                + "<rect width=\"60\" height=\"60\"/></mask></g>"
                + "<g fill=\"red\" mask=\"url(#m)\"><rect width=\"50\" height=\"50\"/></g>", Compliance.PDF_1_7)[1];
        List<String> forms = forms(pdf);
        assertEquals(2, forms.size());
        assertTrue(forms.get(0).contains("0 1 0 rg\n0 792 m\n60 792 l\n"), forms.get(0));
        assertFalse(pdf.contains("/ca 0.5"));
    }

    @Test
    void aMaskThatIsNotThereIsLeftOutAndAnEmptyOneHidesTheElement() throws Exception {
        for (String mask : new String[] {"", "<g id=\"m\"/>"}) {
            String[] result = maskPDF(mask + MASKED, Compliance.PDF_1_7);
            assertTrue(result[0].contains("1 0 0 rg\n"), result[0]);
            assertFalse(result[1].contains("/SMask"), mask);
        }
        for (String mask : new String[] {
                "<mask id=\"m\"/>", "<mask id=\"m\" width=\"0\"><rect width=\"9\" height=\"9\"/></mask>"}) {
            assertEquals("", maskPDF(mask + MASKED, Compliance.PDF_1_7)[0], mask);
        }
        // A mask that masks what it draws with itself is drawn without
        String content = maskPDF("<mask id=\"m\">"
                + "<rect width=\"60\" height=\"60\" fill=\"white\" mask=\"url(#m)\"/></mask>"
                + MASKED, Compliance.PDF_1_7)[0];
        assertEquals(1, count(content, " Do\n"), content);
    }

    @Test
    void masksAreNested() throws Exception {
        String[] result = maskPDF("<mask id=\"n\"><rect width=\"30\" height=\"30\" fill=\"white\"/></mask>"
                + "<mask id=\"m\"><rect width=\"60\" height=\"60\" fill=\"white\" mask=\"url(#n)\"/></mask>"
                + "<g mask=\"url(#m)\"><rect width=\"50\" height=\"50\" fill=\"red\" mask=\"url(#n)\"/></g>",
                Compliance.PDF_1_7);
        List<String> forms = forms(result[1]);
        // The mask n is one form in the region of the rect of 60 and one in that of 50
        assertEquals(6, forms.size());
        assertEquals(2, count(String.join("", forms), " gs\n"));
        assertEquals(1, count(result[0], " gs\n"), result[0]);
    }

    @Test
    void anImageDrawnTwiceWritesItsFormsOnce() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF doc = new PDF(bos);
        doc.setCompression(false);
        SVGImage image = newSVG("<svg width=\"100\" height=\"100\">" + MASK + MASKED + "</svg>");
        for (int i = 0; i < 2; i++) {
            image.drawOn(new Page(doc, Letter.PORTRAIT));
        }
        doc.complete();
        String pdf = TestSupport.latin1(bos.toByteArray());
        assertEquals(2, forms(pdf).size());
        assertEquals(1, count(pdf, "/SMask"));
    }

    @Test
    void pdfA1DrawsTheElementWhole() throws Exception {
        String[] result = maskPDF(MASK + MASKED, Compliance.PDF_A_1B);
        assertFalse(result[1].contains("/SMask") || result[1].contains("/Transparency"));
        assertTrue(result[0].contains("1 0 0 rg\n"), result[0]);
    }

    @Test
    void aGradientStrokeIsAPatternInAForm() throws Exception {
        String[] result = maskPDF("<linearGradient id=\"g\">" + STOPS + "</linearGradient>"
                + "<path d=\"M10 10 L90 40\" stroke=\"url(#g)\" stroke-width=\"4\" stroke-dasharray=\"6 2\""
                + " stroke-linecap=\"round\"/>", Compliance.PDF_1_7);
        List<String> forms = forms(result[1]);
        assertEquals(1, forms.size());
        assertTrue(forms.get(0).contains(
                "/Pattern CS\n/P1 SCN\n[6 2] 0 d\n1 J\n4 w\n10 782 m\n90 752 l\nS\n"), forms.get(0));
        assertTrue(result[0].contains("/Fm"), result[0]);
        assertFalse(result[1].contains("/SMask"));
        assertTrue(result[1].contains("/Pattern << /P1 << /Type /Pattern /PatternType 2"
                + " /Matrix [ 80 0 0 -30 10 782 ] /Shading << /ShadingType 2"));
    }

    @Test
    void aGradientStrokeFadesThroughASoftMaskButNotInPDFA1() throws Exception {
        String svg = "<linearGradient id=\"g\">" + FADE + "</linearGradient>"
                + "<path d=\"M10 10 L90 40\" stroke=\"url(#g)\"/>";
        String pdf = maskPDF(svg, Compliance.PDF_1_7)[1];
        assertEquals(2, forms(pdf).size());
        assertTrue(pdf.contains("/Group << /S /Transparency /CS /DeviceGray >>"));
        assertEquals(1, count(pdf, "/SMask"));
        pdf = maskPDF(svg, Compliance.PDF_A_1B)[1];
        assertEquals(1, forms(pdf).size());
        assertFalse(pdf.contains("/SMask") || pdf.contains("/Transparency"));
    }

    @Test
    void aStrokeOfARepeatedGradientIsPaintedToItsMiters() throws Exception {
        // 100 wide, and the stroke 2 times 4 past it on both sides: 2 copies more
        String pdf = maskPDF("<linearGradient id=\"g\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" x2=\"50\""
                + " spreadMethod=\"repeat\">" + STOPS + "</linearGradient>"
                + "<rect width=\"100\" height=\"50\" stroke=\"url(#g)\" stroke-width=\"4\"/>", Compliance.PDF_1_7)[1];
        assertTrue(pdf.contains("/Coords [ -50 0 150 0 ]"), "the gradient ends inside the stroke");
    }

    @Test
    void aTextOfAGradientIsTextInAForm() throws Exception {
        String[] result = maskPDF("<linearGradient id=\"g\">" + STOPS + "</linearGradient>"
                + "<text x=\"10\" y=\"50\" font-size=\"20\" fill=\"url(#g)\">Text</text>", Compliance.PDF_A_3A_UA_1);
        List<String> forms = forms(result[1]);
        assertEquals(1, forms.size());
        assertTrue(forms.get(0).contains("/Pattern cs\n/P1 scn\n") && forms.get(0).contains("BT\n"), forms.get(0));
        assertFalse(result[0].contains("BT\n"), result[0]);
        assertTrue(result[1].contains("/Resources << /Font << /F"));
    }

    @Test
    void aGradientOnTheStrokeOfATextIsDrawnInItsShape() throws Exception {
        String gradient = "<linearGradient id=\"g\">" + STOPS + "</linearGradient>";
        for (String attributes : new String[] {
                "fill=\"none\"",                            // Invisible, so that it is found and read
                "fill=\"red\"",                             // Its fill is read
                "fill=\"red\" paint-order=\"stroke\"",      // The stroke first
                "fill=\"none\" stroke-opacity=\"0.5\""}) {  // Faded as one
            String[] result = maskPDF(gradient + "<text x=\"10\" y=\"50\" font-size=\"20\" stroke=\"url(#g)\" "
                    + "stroke-width=\"2\" " + attributes + ">Text</text>", Compliance.PDF_A_3A_UA_1);
            String content = result[0];
            List<String> forms = forms(result[1]);
            // The shape, the gradient, which is a form of its own, and the group of it
            assertEquals(3, forms.size(), attributes);
            assertTrue(forms.get(0).contains("0 0 0 RG\n2 w\nBT\n") && forms.get(0).contains("\n1 Tr\n"), forms.get(0));
            assertTrue(forms.get(1).contains("/Pattern cs\n/P1 scn\n0 692 100 100 re\nf\n"), forms.get(1));
            assertFalse(String.join("", forms).contains("/Pattern CS"), attributes);
            assertFalse(content.contains(" RG\n"), content);
            assertEquals(1, count(content, "BT\n"), content);
            assertEquals(attributes.contains("none"), content.contains("3 Tr\n"), content);
            assertEquals(attributes.contains("opacity"), content.contains("/GS1 gs\n"), content);
            assertTrue(result[1].contains("/S /Alpha"), attributes);
            assertEquals(attributes.contains("paint-order"), content.indexOf("/SM") < content.indexOf("BT\n"), content);
        }
        // PDF/A-1 has no soft masks: the mean color of the stops; and so is a gradient of one color
        String[] result = maskPDF(gradient + "<text x=\"10\" y=\"50\" font-size=\"20\" fill=\"none\" "
                + "stroke=\"url(#g)\">Text</text>", Compliance.PDF_A_1A);
        assertTrue(result[0].contains("0.5 0 0.5 RG\n"), result[0]);
        assertFalse(result[1].contains("/SMask"));
        result = maskPDF("<linearGradient id=\"g\"><stop stop-color=\"#0f0\"/></linearGradient>"
                + "<text x=\"10\" y=\"50\" font-size=\"20\" fill=\"none\" stroke=\"url(#g)\">Text</text>",
                Compliance.PDF_1_7);
        assertTrue(result[0].contains("0 1 0 RG\n"), result[0]);
        assertEquals(0, forms(result[1]).size());
    }

    @Test
    void aFadingGradientOnTheStrokeOfATextHasAMaskOfItsOwn() throws Exception {
        String pdf = maskPDF("<linearGradient id=\"g\">" + FADE + "</linearGradient>"
                + "<text x=\"10\" y=\"50\" font-size=\"20\" fill=\"none\" stroke=\"url(#g)\">Text</text>",
                Compliance.PDF_1_7)[1];
        assertEquals(4, forms(pdf).size());
        assertEquals(1, count(pdf, "/S /Alpha"));
        assertEquals(1, count(pdf, "/S /Luminosity"));
    }

    @Test
    void aPageThatWasReadGetsTheFormsAndWhatTheyDrawWith() throws Exception {
        String svg = "<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + FADE + "</linearGradient>"
                + "<mask id=\"m\"><text x=\"5\" y=\"50\" font-size=\"30\" fill=\"url(#g)\">Mask</text></mask>"
                + "<g mask=\"url(#m)\"><rect width=\"100\" height=\"100\" fill=\"url(#g)\"/>"
                + "<path d=\"M10 10 L90 40\" stroke=\"url(#g)\"/></g></svg>";
        for (boolean merge : new boolean[] {false, true}) {
            List<PDFobj> objects = TestSupport.read(PDFTest.pdfWithObjects(new String[] {
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /XObject << /Fm7 5 0 R >> >> >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
                "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Length 0 >>\nstream\n\nendstream"}));
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            PDF pdf = new PDF(bos);
            SVGImage image = newSVG(svg);
            List<PDFobj> pages = pdf.getPageObjects(objects);
            for (int i = 0; i < pages.size(); i++) {
                Page page = new Page(pdf, pages.get(i));
                if (i == 0) {
                    Font font = new Font(objects, TestSupport.open("tests/fonts/IBMPlexSans-Regular.ttf"));
                    page.addResource(font, objects);
                    image.setFont(font);
                } else {
                    image.setFont(page.addResource(CoreFont.HELVETICA, objects));
                }
                image.drawOn(page);
                image.drawOn(page);
                page.complete(objects);
            }
            if (merge) {
                pdf.merge(objects);
            } else {
                pdf.addObjects(objects);
            }
            pdf.complete();
            objects = TestSupport.read(bos.toByteArray());
            // Every reference of a form is to an object that is there, and every
            // name its content uses is in its resources
            int forms = 0;
            for (PDFobj obj : objects) {
                if (!obj.dict.contains("/Form")) {
                    continue;
                }
                forms++;
                for (int i = 0; i < obj.dict.size(); i++) {
                    if (obj.dict.get(i).equals("R")) {
                        int n = Integer.parseInt(obj.dict.get(i - 2));
                        assertTrue(n >= 1 && n <= objects.size() && !objects.get(n - 1).dict.isEmpty(),
                                "merge " + merge + ": " + n + " is not an object");
                    }
                }
                for (String name : TestSupport.latin1(obj.getData()).split("\\s+")) {
                    if (name.startsWith("/") && !name.equals("/Pattern")) {
                        assertTrue(obj.dict.contains(name), "merge " + merge + ": no " + name + " in " + obj.dict);
                    }
                }
            }
            assertTrue(forms >= 10, "merge " + merge + ": " + forms + " forms");
        }
    }

    @Test
    void masksWithinMasksAreLimited() {
        // Each mask draws the next one ten times
        StringBuilder svg = new StringBuilder("<svg width=\"10\" height=\"10\">");
        for (int i = 0; i < 12; i++) {
            svg.append("<mask id=\"m").append(i).append("\">");
            for (int j = 0; j < 10; j++) {
                svg.append("<rect width=\"9\" height=\"9\" fill=\"white\" mask=\"url(#m").append(i + 1).append(")\"/>");
            }
            svg.append("</mask>");
        }
        svg.append("<rect width=\"9\" height=\"9\" mask=\"url(#m0)\"/></svg>");
        assertThrows(IllegalArgumentException.class, () -> newSVG(svg.toString()));
    }

    @Test
    void theMiterLimitOfAMaskedStrokeIsWritten() throws Exception {
        String svg = MASK + "<path d=\"M10 10 L40 10 L10 20\" fill=\"none\" stroke=\"red\" mask=\"url(#m)\"/>";
        String[] result = maskPDF(svg, Compliance.PDF_A_1B);
        assertTrue(result[0].contains("q\n4 M\n"), result[0]);
        result = maskPDF(svg, Compliance.PDF_1_7);
        assertFalse(result[0].contains(" M\n"), result[0]);
        assertTrue(forms(result[1]).get(1).contains("4 M\n"));
    }

    @Test
    void theTextsOfAnImageShareTheBudgetOfItsGradients() throws Exception {
        // About 430 copies a text, 60 texts: 26,000 with no budget
        StringBuilder svg = new StringBuilder("<linearGradient id=\"g\" gradientUnits=\"userSpaceOnUse\" x2=\"1\""
                + " spreadMethod=\"reflect\">" + STOPS + "</linearGradient>");
        for (int i = 0; i < 60; i++) {
            svg.append("<text x=\"").append(400 + i).append("\" y=\"50\" fill=\"url(#g)\">a</text>");
        }
        int pieces = maskPDF(svg.toString(), Compliance.PDF_1_7)[1].split("/FunctionType 2 ", -1).length - 1;
        assertTrue(pieces >= 5000 && pieces <= 12000, pieces + " pieces");
    }
}
