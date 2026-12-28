/*
 * SVGPatternTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static com.pdfjet.SVGGradientTest.count;
import static com.pdfjet.SVGGradientTest.newSVG;
import static com.pdfjet.SVGMaskTest.forms;
import static com.pdfjet.SVGMaskTest.maskPDF;
import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Base64;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * The patterns of the SVG images, and the pictures in them.
 */
class SVGPatternTest {
    private static final String DOTS = "<pattern id='p' width='10' height='5' patternUnits='userSpaceOnUse'>"
            + "<rect width='4' height='4' fill='red'/></pattern>";

    // Returns the dictionaries of the tiling patterns of the PDF.
    private static List<String> tilings(String pdf) {
        List<String> tilings = new ArrayList<String>();
        String[] parts = pdf.split("/PatternType 1 ", -1);
        for (int i = 1; i < parts.length; i++) {
            int end = parts[i].indexOf(" /Resources");
            tilings.add((end < 0) ? parts[i] : parts[i].substring(0, end));
        }
        return tilings;
    }

    static String repeat(String text, int times) {
        StringBuilder buf = new StringBuilder();
        for (int i = 0; i < times; i++) {
            buf.append(text);
        }
        return buf.toString();
    }

    @Test
    void aFillIsATilingPatternInAForm() throws Exception {
        String[] result = maskPDF(DOTS + "<rect x='20' y='10' width='50' height='50' fill='url(#p)'/>",
                Compliance.PDF_1_7);
        List<String> tilings = tilings(result[1]);
        assertEquals(1, tilings.size());
        assertEquals("/PaintType 1 /TilingType 1 /XStep 10 /YStep 5 /Matrix [ 1 0 0 1 0 0 ] /BBox [ 0 787 10 792 ]",
                tilings.get(0));
        List<String> forms = forms(result[1]);
        assertEquals(2, forms.size());
        assertTrue(forms.get(0).contains("1 0 0 rg\n0 792 m\n4 792 l\n4 788 l\n0 788 l\nf\n"), forms.get(0));
        assertTrue(forms.get(1).contains("/Pattern cs\n/T") && forms.get(1).contains(" scn\n20 782 m\n"),
                forms.get(1));
        assertEquals(1, count(result[0], " Do\n"), result[0]);
        assertFalse(result[0].contains(" rg\n"), result[0]);
    }

    @Test
    void whatATileDrawsIsWrittenOnce() throws Exception {
        // The tiles of a bounding box are as many as the shapes, and what is in them one
        String pdf = maskPDF("<pattern id='p' width='0.5' height='0.5'><circle r='3'/></pattern>"
                + "<rect width='40' height='20' fill='url(#p)'/><rect y='50' width='20' height='30' fill='url(#p)'/>",
                Compliance.PDF_1_7)[1];
        List<String> tilings = tilings(pdf);
        assertEquals(2, tilings.size());
        assertTrue(tilings.get(0).contains("/XStep 20 /YStep 10 "), tilings.get(0));
        assertTrue(tilings.get(1).contains("/XStep 10 /YStep 15 /Matrix [ 1 0 0 1 0 -50 ]"), tilings.get(1));
        assertEquals(3, forms(pdf).size());
    }

    @Test
    void theUnitsTheViewBoxAndTheTransform() throws Exception {
        for (String[] test : new String[][] {
                {"width='.5' height='.5' patternContentUnits='objectBoundingBox'",
                    "/XStep 32 /YStep 32 /Matrix [ 0.625 0 0 0.625 "},
                {"width='20' height='10' patternUnits='userSpaceOnUse' viewBox='0 0 10 10'",
                    "/XStep 20 /YStep 10 /Matrix [ 1 0 0 1 "},
                {"width='20' height='10' patternUnits='userSpaceOnUse' viewBox='0 0 10 10' preserveAspectRatio='none'",
                    "/XStep 20 /YStep 20 /Matrix [ 1 0 0 0.5 "},
                {"width='20%' height='10%' patternUnits='userSpaceOnUse' patternTransform='rotate(90)'",
                    "/XStep 20 /YStep 10 /Matrix [ 0 -1 1 0 "}}) {
            List<String> tilings = tilings(maskPDF("<pattern id='p' " + test[0]
                    + "><rect width='4' height='4'/></pattern><rect width='40' height='40' fill='url(#p)'/>",
                    Compliance.PDF_1_7)[1]);
            assertTrue(tilings.size() == 1 && tilings.get(0).contains(test[1]), test[0] + ": " + tilings);
        }
    }

    @Test
    void aPatternTakesWhatItHasNotFromThatOfItsHref() throws Exception {
        List<String> tilings = tilings(maskPDF(DOTS + "<pattern id='q' href='#p' width='25'/>"
                + "<pattern id='r' xlink:href='#q' x='3'/><rect width='40' height='40' fill='url(#r)'/>",
                Compliance.PDF_1_7)[1]);
        assertTrue(tilings.size() == 1
                && tilings.get(0).contains("/XStep 25 /YStep 5 /Matrix [ 1 0 0 1 3 0 ]"), tilings.toString());
    }

    @Test
    void aPatternThatCannotBeDrawnIsTheColorAfterIt() throws Exception {
        for (String pattern : new String[] {
                "<pattern id='p' width='0' height='5'><rect width='5' height='5'/></pattern>",
                "<pattern id='p' width='5' height='5'/>", "<pattern id='p' href='#p'/>",
                "<pattern id='p' height='5'><rect width='5' height='5'/></pattern>",
                "<pattern id='p' width='1' height='1' viewBox='0 0 0 1'><rect width='5' height='5'/></pattern>"}) {
            String[] result = maskPDF(pattern + "<rect width='40' height='40' fill='url(#p) red'/>"
                    + "<rect width='40' height='40' fill='url(#p)'/>", Compliance.PDF_1_7);
            assertTrue(tilings(result[1]).isEmpty() && count(result[0], "f\n") == 1
                    && result[0].contains("1 0 0 rg\n"), pattern + ": " + result[0]);
        }
        // In itself, and a tile of less than a tenth of a point
        String pdf = maskPDF("<pattern id='p' width='10' height='10' patternUnits='userSpaceOnUse'>"
                + "<rect width='5' height='5' fill='url(#p) red'/></pattern>"
                + "<rect width='40' height='40' fill='url(#p)'/>", Compliance.PDF_1_7)[1];
        assertTrue(tilings(pdf).size() == 1 && pdf.contains("1 0 0 rg\n"), "a pattern in itself");
        assertEquals("", maskPDF("<pattern id='p' width='0.05' height='9' patternUnits='userSpaceOnUse'>"
                + "<rect width='5' height='5'/></pattern><rect width='40' height='40' fill='url(#p)'/>",
                Compliance.PDF_1_7)[0]);
    }

    @Test
    void aPatternOfAStrokeAndItsOpacity() throws Exception {
        String[] result = maskPDF(DOTS + "<rect x='9' y='9' width='40' height='40' fill='none' stroke='url(#p)' "
                + "stroke-width='4' stroke-opacity='0.5'/>", Compliance.PDF_A_3A_UA_1);
        List<String> forms = forms(result[1]);
        assertEquals(2, forms.size());
        assertTrue(forms.get(1).contains("/Pattern CS\n/T") && forms.get(1).contains(" SCN\n")
                && forms.get(1).contains("S\n"), forms.get(1));
        assertTrue(result[0].contains(" gs\n") && result[1].contains("/CA 0.5"), result[0]);
    }

    @Test
    void aPatternOfATextIsInItsBoundingBox() throws Exception {
        List<String> tilings = tilings(maskPDF(DOTS
                + "<pattern id='q' width='1' height='1'><rect width='9' height='9'/></pattern>"
                + "<text y='20' fill='url(#p)'>a</text><text y='50' fill='url(#q)'>b</text>",
                Compliance.PDF_1_7)[1]);
        assertTrue(tilings.size() == 2 && tilings.get(0).contains("/XStep 10 /YStep 5 ")
                && !tilings.get(1).contains("/XStep 16 "), tilings.toString());
    }

    @Test
    void aPatternIsScaledWithTheImage() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.setCompression(false);
        Page page = new Page(pdf, Letter.PORTRAIT);
        SVGImage image = newSVG("<svg width='100' height='100' viewBox='0 0 200 200'>" + DOTS
                + "<rect width='40' height='40' fill='url(#p)'/></svg>");
        image.scaleBy(4f).setLocation(50f, 60f);
        image.drawOn(page);
        pdf.complete();
        List<String> tilings = tilings(TestSupport.latin1(bos.toByteArray()));
        assertTrue(tilings.size() == 1 && tilings.get(0).contains(
                "/XStep 20 /YStep 10 /Matrix [ 1 0 0 1 0 0 ] /BBox [ 50 722 70 732 ]"), tilings.toString());
    }

    // Ten patterns, each of ten shapes in the next, are ten tiles.
    @Test
    void patternsInPatternsAreDrawnOnce() throws Exception {
        StringBuilder svg = new StringBuilder();
        for (int i = 0; i < 10; i++) {
            svg.append("<pattern id='p").append((char) ('0' + i))
                    .append("' width='9' height='9' patternUnits='userSpaceOnUse'>")
                    .append(repeat("<rect width='9' height='9' fill='url(#p" + (char) ('1' + i) + ") red'/>", 10))
                    .append("</pattern>");
        }
        long start = System.nanoTime();
        String pdf = maskPDF(svg + "<rect width='50' height='50' fill='url(#p0)'/>", Compliance.PDF_1_7)[1];
        assertEquals(10, tilings(pdf).size());
        assertTrue(System.nanoTime() - start < 2000000000L);
    }

    // A PNG of 2 by 1 pixels, and one of 1 by 1 with transparency.
    static final String PICTURE = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGP4"
            + "z8DAwPAfAAcAAf9+CLHQAAAAAElFTkSuQmCC";
    private static final String TRANSPARENT = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4"
            + "z8DQAAAEgQGALFXOsAAAAABJRU5ErkJggg==";

    static String picture(String attributes) {
        return "<image " + attributes + " href='data:image/png;base64," + PICTURE + "'/>";
    }

    @Test
    void aPictureIsFittedToItsWidthAndHeight() throws Exception {
        for (String[] test : new String[][] {
                {"x='10' y='20' width='40' height='40'", "q\n40 0 0 20 10 742 cm\n/Im"},
                {"x='10' y='20' width='40' height='40' preserveAspectRatio='xMinYMin'",
                    "q\n40 0 0 20 10 752 cm\n/Im"},
                {"x='10' y='20' width='40' height='40' preserveAspectRatio='none'", "q\n40 0 0 40 10 732 cm\n/Im"},
                {"width='40' height='40' preserveAspectRatio='xMidYMid slice'",
                    "q\n0 792 m\n40 792 l\n40 752 l\n0 752 l\nh\nW\nn\n80 0 0 40 -20 752 cm\n/Im"},
                {"width='40'", "q\n40 0 0 20 0 772 cm\n/Im"},
                {"height='40' width='auto'", "q\n80 0 0 40 0 752 cm\n/Im"},
                {"", "q\n2 0 0 1 0 791 cm\n/Im"},
                {"width='50%' height='10%'", "q\n20 0 0 10 15 782 cm\n/Im"},
                {"width='40' transform='rotate(90 0 0) translate(0 -20)'", "q\n0 -40 20 0 0 792 cm\n/Im"}}) {
            String content = maskPDF(picture(test[0]), Compliance.PDF_1_7)[0];
            assertTrue(content.contains(test[1]), test[0] + ": " + content);
        }
        for (String attributes : new String[] {
                "width='0'", "width='40' height='-1'", "width='9' visibility='hidden'"}) {
            assertEquals("", maskPDF(picture(attributes), Compliance.PDF_1_7)[0], attributes);
        }
    }

    @Test
    void aPictureIsReadFromTheFileItselfAlone() throws Exception {
        byte[] data = Base64.getDecoder().decode(PICTURE);
        String spaced = PICTURE.substring(0, 20) + "\n \t" + PICTURE.substring(20);
        for (String href : new String[] {
                "data:image/png;base64," + spaced,
                "DATA:;Base64," + PICTURE.replace("=", ""),
                " data:image/jpeg;x=y; base64 ," + PICTURE.replace("/", "%2f").replace("+", "%2B")}) {
            assertArrayEquals(data, SVGPicture.dataOf(href.trim()), href);
            assertTrue(maskPDF("<image href='" + href + "'/>", Compliance.PDF_1_7)[0].contains("/Im"), href);
        }
        for (String href : new String[] {
                "", "#a", "../images/logo.png", "file:///etc/passwd", "https://example.com/a.png",
                "data:image/png," + PICTURE, "data:image/png;base64", "data:;base64,", "data:;base64,AAAA",
                "data:;base64,!" + PICTURE,
                "data:;base64,%zz" + PICTURE, "data:;base64," + PICTURE.substring(0, 60),
                "data:image/svg+xml;base64," + Base64.getEncoder().encodeToString(
                        "<svg width='9' height='9'></svg>".getBytes(StandardCharsets.UTF_8))}) {
            assertEquals("", maskPDF("<image width='9' height='9' href='" + href + "'/>", Compliance.PDF_1_7)[0],
                    href);
        }
    }

    @Test
    void aPictureIsAddedToThePDFOnce() throws Exception {
        String[] result = maskPDF("<defs>" + picture("id='i' width='9'") + "</defs><use href='#i'/>"
                + "<use href='#i' x='20' opacity='0.5'/>" + picture("width='20'"), Compliance.PDF_A_3A_UA_1);
        assertTrue(count(result[0], " Do\n") == 3 && count(result[1], "/Subtype /Image") == 1
                && count(result[0], " gs\n") == 1 && result[1].contains("/ca 0.5"), result[0]);
    }

    @Test
    void aPictureInAPatternAndUnderAMask() throws Exception {
        String pdf = maskPDF("<pattern id='p' width='4' height='4' patternUnits='userSpaceOnUse'>"
                + picture("width='4'") + "</pattern><mask id='m'>" + picture("width='50'") + "</mask>"
                + "<rect width='50' height='50' fill='url(#p)' mask='url(#m)'/>", Compliance.PDF_1_7)[1];
        assertEquals(2, count(pdf, "/XObject << /Im"));
        assertEquals(1, count(pdf, "/Subtype /Image"));
    }

    @Test
    void aPictureWithTransparencyIsRefusedInPDFA1() throws Exception {
        String svg = "<image href='data:;base64," + TRANSPARENT + "'/>";
        IllegalStateException e = assertThrows(IllegalStateException.class,
                () -> maskPDF(svg, Compliance.PDF_A_1B));
        assertTrue(e.getMessage().contains("cannot hold an image with transparency"), e.getMessage());
        assertTrue(maskPDF(svg, Compliance.PDF_A_3A_UA_1)[1].contains("/SMask "));
    }

    // Returns the picture with another width and height in its header.
    private static String large(int width, int height) {
        byte[] large = Base64.getDecoder().decode(PICTURE);
        ByteBuffer.wrap(large).putInt(16, width).putInt(20, height);
        return "<image href='data:;base64," + Base64.getEncoder().encodeToString(large) + "'/>";
    }

    @Test
    void picturesHaveALimitedNumberOfPixels() throws Exception {
        for (String svg : new String[] {
                large(10000, 5001), large((int) 4000000000L, (int) 4000000000L),
                large(10000, 3000) + large(10000, 2001)}) {
            Exception e = assertThrows(Exception.class, () -> newSVG("<svg>" + svg + "</svg>"));
            assertEquals("The pictures of the SVG have more than 50000000 pixels.", e.getMessage());
        }
        // A BMP of the older header, which is not read, is left out
        newSVG("<svg><image href='data:;base64,Qk0AAAAAAAAAAAAAAAAMAAAAZABkAAEAGAAAAAAA'/></svg>");
        // The same one twice is read once, and one that is not displayed is not read
        newSVG("<svg>" + large(10000, 3000) + large(10000, 3000) + "<defs>" + large(10000, 5001) + "</defs></svg>");
    }

    @Test
    void patternsAndPicturesOnPagesThatWereRead() throws Exception {
        List<PDFobj> objects = TestSupport.read(PDFTest.pdfWithObjects(new String[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"}));
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.setCompression(false);
        SVGImage image = newSVG("<svg width='100' height='100'>" + DOTS
                + "<rect width='50' height='50' fill='url(#p)'/>" + picture("y='50' width='50'") + "</svg>");
        for (PDFobj pageObj : pdf.getPageObjects(objects)) {
            Page page = new Page(pdf, pageObj);
            image.drawOn(page);
            page.complete(objects);
        }
        pdf.addObjects(objects);
        pdf.complete();
        String written = TestSupport.latin1(bos.toByteArray());
        assertEquals(1, tilings(written).size());
        assertEquals(1, count(written, "/Subtype /Image"));
        assertTrue(count(written, "/Pic") >= 4);
    }

    // What many patterns, gradients or uses share is read once.
    @Test
    void patternsGradientsAndUsesReadWhatTheyShareOnce() throws Exception {
        String transform = repeat("translate(0 0) ", 14000);
        String id = repeat("a", 1000000);
        for (String svg : new String[] {
                "<pattern id='p' href='#" + id + "'><g/></pattern>" + repeat("<pattern id='ID' href='#p'/>", 20000),
                "<linearGradient id='p' href='#" + id + "' gradientUnits='" + repeat(" ", 1000000)
                    + "'><stop/></linearGradient>" + repeat("<linearGradient id='ID' href='#p'/>", 20000),
                "<pattern id='p' patternTransform='" + transform + "' viewBox='" + repeat(" ", 200000)
                    + "0 0 9 9'><g/></pattern>" + repeat("<pattern id='ID' href='#p'/>", 4000),
                "<linearGradient id='p' gradientTransform='" + transform + "'><stop/></linearGradient>"
                    + repeat("<linearGradient id='ID' href='#p'/>", 4000),
                "<image id='p' href='data:;base64," + repeat("A", 1000000) + "'/>"
                    + "<image href='data:;base64," + repeat("A", 1000001) + "'/>"
                    + repeat("<use href='#p'/>", 50000)}) {
            String[] parts = svg.split("ID", -1);
            StringBuilder numbered = new StringBuilder("<svg>").append(parts[0]);
            for (int i = 1; i < parts.length; i++) {
                numbered.append('q').append(i).append(parts[i]);
            }
            String text = numbered.append("</svg>").toString();
            long start = System.nanoTime();
            newSVG(text);
            long millis = (System.nanoTime() - start)/1000000;
            assertTrue(millis < 2000, svg.substring(0, 20) + " took " + millis + " ms");
        }
    }

    // Returns patterns in one another, each in the ninth tspan of a text.
    private static String nested(int patterns) {
        StringBuilder svg = new StringBuilder("<svg>");
        for (int i = 0; i < patterns; i++) {
            svg.append("<pattern id='p").append(i).append("' width='9' height='9' patternUnits='userSpaceOnUse'>")
                    .append("<text>").append(repeat("<tspan>", 8))
                    .append("<tspan fill='url(#p").append(i + 1).append(")'>a</tspan>")
                    .append(repeat("</tspan>", 8)).append("</text></pattern>");
        }
        return svg.append("<rect width='9' height='9' fill='url(#p0)'/></svg>").toString();
    }

    // A pattern in a tspan is as deep as the tspan.
    @Test
    void patternsInTspansNestToALimit() throws Exception {
        newSVG(nested(3));
        Exception e = assertThrows(Exception.class, () -> newSVG(nested(6)));
        assertTrue(e.getMessage().contains("48 deep"), e.getMessage());
    }

    private static final String TEXT_STROKE =
            "<text x='10' y='50' font-size='20' stroke='url(#p) red' stroke-width='2' ";

    @Test
    void aPatternOnTheStrokeOfATextIsDrawnInItsShape() throws Exception {
        for (String attributes : new String[] {
                "fill='none'", "fill='blue'", "fill='blue' paint-order='stroke'",
                "fill='none' stroke-opacity='0.5'"}) {
            String[] result = maskPDF(DOTS + TEXT_STROKE + attributes + ">Text</text>", Compliance.PDF_A_3A_UA_1);
            String content = result[0];
            String pdf = result[1];
            String all = String.join("\0", forms(pdf));
            assertTrue(all.contains("0 0 0 RG\n2 w\nBT\n") && all.contains("\n1 Tr\n")
                    && all.contains(" scn\n0 692 100 100 re\nf\n") && !all.contains("/Pattern CS"),
                    attributes + ": " + all);
            assertEquals(1, tilings(pdf).size(), attributes);
            assertEquals(1, count(pdf, "/S /Alpha"), attributes);
            // Without a fill it is invisible, so that it is found and read
            assertEquals(attributes.contains("none"), content.contains("3 Tr\n"), attributes + ": " + content);
            assertFalse(content.contains(" RG\n"), attributes + ": " + content);
            assertEquals(1, count(content, "BT\n"), attributes + ": " + content);
            assertEquals(attributes.contains("opacity"), content.contains("/GS1 gs\n"), attributes + ": " + content);
            assertEquals(attributes.contains("paint-order"), content.indexOf("/SM") < content.indexOf("BT\n"),
                    attributes + ": " + content);
        }
        String pdf = maskPDF(DOTS + TEXT_STROKE + "fill='url(#p)'>Text</text>", Compliance.PDF_1_7)[1];
        assertEquals(1, tilings(pdf).size());   // One for both
    }

    @Test
    void aPatternOnTheStrokeOfATextInPDFA1IsItsMeanColor() throws Exception {
        String pattern = "<pattern id='p' width='4' height='4' patternUnits='userSpaceOnUse'>";
        String[] result = maskPDF(pattern + "<rect width='2' height='4' fill='red'/>"
                + "<rect x='2' width='2' height='4' fill='blue'/></pattern>" + TEXT_STROKE + "fill='none'>Text</text>",
                Compliance.PDF_A_1A);
        assertTrue(result[0].contains("0.5 0 0.5 RG\n2 w\n"), result[0]);
        assertFalse(result[1].contains("/SMask"));
        // Tiles that draw nothing
        String content = maskPDF(pattern + "<g/></pattern>" + TEXT_STROKE + "fill='none'>Text</text>",
                Compliance.PDF_A_1A)[0];
        assertFalse(content.contains("BT\n"), content);
    }

    @Test
    void aPatternOnTheStrokeOfATextThatIsNotDrawnIsTheColorAfterIt() throws Exception {
        String content = maskPDF("<pattern id='p' width='0' height='4'><rect width='9' height='9'/></pattern>"
                + TEXT_STROKE + "fill='none'>Text</text>", Compliance.PDF_1_7)[0];
        assertTrue(content.contains("1 0 0 RG\n2 w\n"), content);
    }

    @Test
    void aPatternOfAPictureOnTheStrokeOfATextInPDFA1IsTheColorAfterIt() throws Exception {
        String pattern = "<pattern id='p' width='4' height='4' patternUnits='userSpaceOnUse'>"
                + "<image width='4' height='4' href='data:image/jpeg;base64,"
                + Base64.getEncoder().encodeToString(SVGRecolorTest.jpeg()) + "'/></pattern>";
        for (String[] stroke : new String[][] {{"url(#p) red", "1 0 0 RG\n"}, {"url(#p)", "0 0 0 RG\n"}}) {
            String text = "<text y='40' font-size='20' fill='none' stroke='" + stroke[0] + "'>Text</text>";
            // Twice, as the mean is taken once
            String content = maskPDF(pattern + text + text, Compliance.PDF_A_1A)[0];
            assertEquals(2, count(content, "\n1 Tr\n"), stroke[0] + ": " + content);
            assertEquals(1, count(content, stroke[1]), stroke[0] + ": " + content);
        }
    }
}
