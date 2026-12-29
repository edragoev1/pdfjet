/*
 * PDFTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.Locale;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.junit.jupiter.api.Test;

/** Writing a document and reading it back. */
class PDFTest {
    private static byte[] document(PageSize... sizes) throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Font font = TestSupport.helvetica(pdf);
        for (PageSize size : sizes) {
            Page page = new Page(pdf, size);
            new TextLine(font, "Page").setLocation(50f, 50f).drawOn(page);
        }
        pdf.complete();
        return bos.toByteArray();
    }

    @Test
    void startsWithTheHeaderAndEndsWithEof() throws Exception {
        String raw = TestSupport.latin1(document(Letter.PORTRAIT));
        assertTrue(raw.startsWith("%PDF-1.7\n%"));
        assertTrue(raw.endsWith("%%EOF\n"));
    }

    @Test
    void theCrossReferenceTablePointsAtEveryObject() throws Exception {
        String raw = TestSupport.latin1(document(Letter.PORTRAIT, A4.PORTRAIT));
        Matcher header = Pattern.compile("xref\n0 (\\d+)\n").matcher(raw);
        assertTrue(header.find());
        int count = Integer.parseInt(header.group(1));
        int entries = header.end();
        for (int number = 1; number < count; number++) {
            String entry = raw.substring(entries + 20 * number, entries + 20 * number + 20);
            if (entry.charAt(17) == 'n') {
                int offset = Integer.parseInt(entry.substring(0, 10));
                assertTrue(raw.startsWith(number + " 0 obj", offset), "object " + number + " at " + offset);
            }
        }
        Matcher startxref = Pattern.compile("startxref\n(\\d+)\n%%EOF\n$").matcher(raw);
        assertTrue(startxref.find());
        assertTrue(raw.startsWith("xref\n", Integer.parseInt(startxref.group(1))));
    }

    @Test
    void documentIdsAreRandomAndDifferent() throws Exception {
        Set<String> ids = new HashSet<String>();
        for (int i = 0; i < 100; i++) {
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            PDF pdf = new PDF(bos);
            new Page(pdf, A4.PORTRAIT);
            pdf.complete();
            String id = TestSupport.trailerID(bos.toByteArray());
            assertTrue(id.matches("[0-9a-f]{32}"), id);
            ids.add(id);
        }
        assertEquals(100, ids.size());
    }

    @Test
    void theXmpDocumentIdIsTheTrailerId() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.setTitle("Title");
        new Page(pdf, Letter.PORTRAIT);
        pdf.complete();
        String id = TestSupport.trailerID(bos.toByteArray());
        assertTrue(TestSupport.latin1(bos.toByteArray()).contains("<xapMM:DocumentID>uuid:" + id
                + "</xapMM:DocumentID>"));
    }

    @Test
    void theInfoDictionaryHasTheTitleInUtf16() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.setTitle("Grüße (x)").setAuthor("Author");
        new TextLine(TestSupport.helvetica(pdf), "x").setLocation(10f, 10f).drawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.complete();
        PDFobj info = TestSupport.findObject(TestSupport.read(bos.toByteArray()), "/Producer");
        assertNotNull(info);
        assertEquals("Grüße (x)", TestSupport.utf16Hex(info.getValue("/Title")));
        assertEquals("Author", TestSupport.utf16Hex(info.getValue("/Author")));
    }

    @Test
    void pageSizesSurviveReadingBack() throws Exception {
        List<PDFobj> objects = TestSupport.read(document(Letter.PORTRAIT, A4.LANDSCAPE, Letter.PORTRAIT));
        List<PDFobj> pages = new PDF().getPageObjects(objects);
        assertEquals(3, pages.size());
        assertEquals(612f, pages.get(0).getPageSize().getWidth(), 0f);
        assertEquals(842f, pages.get(1).getPageSize().getWidth(), 0f);
        assertEquals(595f, pages.get(1).getPageSize().getHeight(), 0f);
        assertEquals(792f, pages.get(2).getPageSize().getHeight(), 0f);
    }

    @Test
    void readsAPdfWhoseCrossReferenceOffsetIsWrong() throws Exception {
        String raw = TestSupport.latin1(document(Letter.PORTRAIT, Letter.PORTRAIT));
        String damaged = raw.replaceFirst("startxref\n\\d+\n", "startxref\n12\n");
        List<PDFobj> objects = TestSupport.read(damaged.getBytes("ISO-8859-1"));
        assertEquals(2, new PDF().getPageObjects(objects).size());
    }

    @Test
    void crossReferenceOffsetsAreTenDigits() throws Exception {
        assertEquals("0000000017", PDF.xrefOffset(17));
        assertEquals("9999999999", PDF.xrefOffset(9999999999L));
        IOException e = assertThrows(IOException.class, () -> PDF.xrefOffset(10000000000L));
        assertEquals("The PDF is too large for a cross-reference table: an object starts at byte 10000000000.",
                e.getMessage());
    }

    @Test
    void completeClosesTheStream() throws Exception {
        final boolean[] closed = {false};
        ByteArrayOutputStream bos = new ByteArrayOutputStream() {
            @Override
            public void close() throws IOException {
                closed[0] = true;
                super.close();
            }
        };
        PDF pdf = new PDF(bos);
        new Page(pdf, Letter.PORTRAIT);
        pdf.complete();
        assertTrue(closed[0]);
    }

    // complete(false), as GitHub Discussion #5 asks: several PDFs written into
    // one ZipOutputStream, each an entry, the stream left open for the next
    @Test
    void completeLeavesTheStreamOpenWhenAsked() throws Exception {
        final boolean[] closed = {false};
        ByteArrayOutputStream bos = new ByteArrayOutputStream() {
            @Override
            public void close() throws IOException {
                closed[0] = true;
                super.close();
            }
        };
        java.util.zip.ZipOutputStream zip = new java.util.zip.ZipOutputStream(bos);
        for (String name : new String[] {"one.pdf", "two.pdf"}) {
            zip.putNextEntry(new java.util.zip.ZipEntry(name));
            PDF pdf = new PDF(zip);
            new Page(pdf, Letter.PORTRAIT);
            pdf.complete(false);
            zip.closeEntry();
        }
        assertFalse(closed[0]);
        zip.close();
        assertTrue(closed[0]);

        java.util.zip.ZipInputStream in = new java.util.zip.ZipInputStream(
                new java.io.ByteArrayInputStream(bos.toByteArray()));
        int entries = 0;
        for (java.util.zip.ZipEntry entry; (entry = in.getNextEntry()) != null; ) {
            ByteArrayOutputStream pdf = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            for (int n; (n = in.read(buf)) > 0; ) {
                pdf.write(buf, 0, n);
            }
            String text = new String(pdf.toByteArray(), StandardCharsets.ISO_8859_1);
            assertTrue(text.startsWith("%PDF-") && text.trim().endsWith("%%EOF"), entry.getName());
            entries++;
        }
        assertEquals(2, entries);
    }

    @Test
    void readsAPdfWithABlankPage() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        new Page(pdf, Letter.PORTRAIT);
        pdf.complete();
        assertEquals(1, new PDF().getPageObjects(TestSupport.read(bos.toByteArray())).size());
    }

    // A PDF with one stream whose data starts with a line feed, the byte that
    // ends the stream keyword. Every stream of an encrypted PDF starts with a
    // random IV, so one in 256 of them starts that way.
    private static byte[] pdfWithStream(String data) {
        String o1 = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n";
        String o2 = "2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n";
        String o3 = "3 0 obj\n<< /Length " + data.length() + " >>\nstream\n" + data + "\nendstream\nendobj\n";
        String header = "%PDF-1.4\n";
        int off1 = header.length();
        int off2 = off1 + o1.length();
        int off3 = off2 + o2.length();
        int xref = off3 + o3.length();
        String body = header + o1 + o2 + o3
                + "xref\n0 4\n0000000000 65535 f \n"
                + String.format(Locale.ROOT, "%010d 00000 n \n%010d 00000 n \n%010d 00000 n \n", off1, off2, off3)
                + "trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n" + xref + "\n%%EOF\n";
        return body.getBytes(StandardCharsets.ISO_8859_1);
    }

    @Test
    void aStreamThatStartsWithALineFeedKeepsIt() throws Exception {
        List<PDFobj> objects = TestSupport.read(pdfWithStream("\nHELLO"));
        for (PDFobj obj : objects) {
            if (obj.getNumber() == 3) {
                assertEquals("\nHELLO", new String(obj.getData(), StandardCharsets.ISO_8859_1));
                return;
            }
        }
        throw new AssertionError("object 3 not read");
    }

    @Test
    void anEmptyDocumentPropertyIsNotWritten() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.setTitle("").setAuthor("").setSubject("").setKeywords("").setCreator("");
        new Page(pdf, Letter.PORTRAIT);
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        for (String key : new String[] {"/Title", "/Author", "/Subject", "/Keywords", "/Creator"}) {
            assertFalse(raw.contains(key), key);
        }
    }

    @Test
    void aShapeWithoutADescriptionWritesNoAltText() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.setTitle("Title");
        Page page = new Page(pdf, Letter.PORTRAIT);
        new Line(10f, 10f, 100f, 10f).drawOn(page);
        new Line(10f, 20f, 100f, 20f).setAltDescription("A rule").drawOn(page);
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        assertEquals(1, raw.split("/Alt <").length - 1);
        assertFalse(raw.contains("/ActualText"));
    }

    @Test
    void pointsAndTwoDimensionalBarcodesAreArtifacts() throws Exception {
        PDF pdf = new PDF(new ByteArrayOutputStream(), Compliance.PDF_UA_1).setTitle("Test");
        Drawable[] drawables = {
                new Point(50f, 50f),
                new com.pdfjet.qrcode.QRCode("https://pdfjet.com", com.pdfjet.qrcode.ErrorCorrectionLevel.M),
                new com.pdfjet.datamatrix.DataMatrix("PDFjet")};
        for (Drawable drawable : drawables) {
            Page page = new Page(pdf, Letter.PORTRAIT);
            drawable.drawOn(page);
            String content = TestSupport.content(page);
            assertTrue(content.startsWith("/Artifact BMC\n"), content);
            assertTrue(content.endsWith("EMC\n"), content);
        }
    }

    @Test
    void aLinkIsInALinkElementAndAnyOtherAnnotationInAnAnnotElement() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.setTitle("Title");
        Font font = new Font(pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(font, "PDFjet").setURIAction("https://pdfjet.com").setLocation(70f, 80f).drawOn(page);
        TextAnnotation note = new TextAnnotation();
        note.setLocation(70f, 100f);
        note.setContents("A note");
        note.drawOn(page);
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        assertEquals(1, raw.split("/S /Link\n").length - 1, raw);
        assertEquals(1, raw.split("/S /Annot\n").length - 1, raw);
    }

    // The structure elements of the raw PDF, by their object numbers: the S,
    // the P and the K of each.
    private static Map<String, String[]> elements(String raw) {
        Map<String, String[]> elements = new HashMap<String, String[]>();
        Matcher m = Pattern.compile(
                "(\\d+) 0 obj\n<</S /(\\w+)\n/P (\\d+) 0 R /Pg \\d+ 0 R\n(?:/K (\\[[^\n]*\\]|<<[^\n]*>>|\\d+)\n)?")
                .matcher(raw);
        while (m.find()) {
            elements.put(m.group(1), new String[] {m.group(2), m.group(3), m.group(4)});
        }
        return elements;
    }

    // The Link elements of the raw PDF.
    private static Map<String, String[]> links(String raw) {
        Map<String, String[]> links = new HashMap<String, String[]>();
        for (Map.Entry<String, String[]> entry : elements(raw).entrySet()) {
            if (entry.getValue()[0].equals("Link")) {
                links.put(entry.getKey(), entry.getValue());
            }
        }
        return links;
    }

    // A text line that is a link is the Link of its paragraph, holding its
    // text and its annotation both, as PDF/UA asks and PAC checks: a Link that
    // holds only the annotation is read as a link of no text.
    @Test
    void aLinkedTextLineIsTheLinkOfItsParagraph() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.setTitle("Title");
        Font font = new Font(pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(font, "PDFjet").setURIAction("https://pdfjet.com").setLocation(70f, 80f).drawOn(page);
        String content = new String(page.getContent(), StandardCharsets.ISO_8859_1);
        assertTrue(content.contains("/Link <</MCID 0>>\nBDC\n"), content);
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        Map<String, String[]> elements = elements(raw);
        Map<String, String[]> links = links(raw);
        assertEquals(1, links.size());
        for (String[] link : links.values()) {
            assertTrue(link[2].matches("\\[0 <</Type /OBJR /Obj \\d+ 0 R>>\\]"), link[2]);
            assertEquals("P", elements.get(link[1])[0]);
        }
        // The parent tree gives marked content 0 to the Link
        assertTrue(Pattern.compile("/Nums \\[\n0 \\[ (\\d+) 0 R\\]").matcher(raw).find(), raw);
    }

    // A word of a paragraph that is a link is a Link among the words, in its
    // place, holding its text and its annotation.
    @Test
    void aLinkedWordIsALinkAmongTheWordsOfItsParagraph() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.setTitle("Title");
        Font font = new Font(pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Paragraph paragraph = new Paragraph()
                .add(new TextLine(font, "Read").setStructureType(StructElem.SPAN))
                .add(new TextLine(font, "the site").setURIAction("https://pdfjet.com"))
                .add(new TextLine(font, "today"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextFrame(Arrays.asList(paragraph)).setWidth(400f).setLocation(70f, 80f).drawOn(page);
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        Map<String, String[]> elements = elements(raw);
        Map<String, String[]> links = links(raw);
        assertEquals(1, links.size());
        for (Map.Entry<String, String[]> entry : links.entrySet()) {
            String[] link = entry.getValue();
            assertTrue(link[2].matches("\\[\\d+ <</Type /OBJR /Obj \\d+ 0 R>>\\]"), link[2]);
            String[] parent = elements.get(link[1]);
            // The words before it, the Link, and the words after it
            assertEquals("P", parent[0]);
            assertTrue(parent[2].matches("\\[\\d+( \\d+)* " + entry.getKey() + " 0 R( \\d+)+\\]"), parent[2]);
        }
    }

    // A linked image is the Figure of its Link, which holds its annotation too.
    @Test
    void aLinkedImageIsTheFigureOfItsLink() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.setTitle("Title");
        new Font(pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        Image image = new Image(pdf, TestSupport.open("resources/images/up-arrow.png"));
        image.setAltDescription("Up").setURIAction("https://pdfjet.com").setLocation(70f, 80f);
        image.drawOn(page);
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        Map<String, String[]> elements = elements(raw);
        Map<String, String[]> links = links(raw);
        assertEquals(1, links.size());
        for (Map.Entry<String, String[]> entry : links.entrySet()) {
            String[] link = entry.getValue();
            assertTrue(link[2].matches("\\[\\d+ 0 R <</Type /OBJR /Obj \\d+ 0 R>>\\]"), link[2]);
            String figure = link[2].substring(1).split(" ")[0];
            assertEquals("Figure", elements.get(figure)[0]);
            assertEquals(entry.getKey(), elements.get(figure)[1]);
        }
    }

    // In a document that is not tagged, a link is drawn as before, and a linked
    // image leaves the structure elements begun around it as they were.
    @Test
    void aLinkOfADocumentNotTaggedIsNoElement() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Font font = new Font(pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        page.beginStructElement(StructElem.L);
        new Image(pdf, TestSupport.open("resources/images/up-arrow.png")).setURIAction("https://pdfjet.com").drawOn(
                page);
        new TextLine(font, "PDFjet").setURIAction("https://pdfjet.com").setLocation(70f, 80f).drawOn(page);
        page.endStructElement();
        Field stack = Page.class.getDeclaredField("structElementStack");
        stack.setAccessible(true);
        assertEquals(0, ((List<?>) stack.get(page)).size());
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        assertFalse(raw.contains("/StructElem"));
        assertEquals(2, raw.split("/Subtype /Link").length - 1);
    }

    // The /A of the structure element, or "".
    private static String elementAttributes(String raw, String number) {
        Matcher object = Pattern.compile(
                "(?s)\n" + number + " 0 obj\n<</S .*?\nendobj").matcher(raw);
        if (!object.find()) {
            return "";
        }
        Matcher m = Pattern.compile("\n/A ([^\n]*)\n").matcher(object.group());
        return m.find() ? m.group(1) : "";
    }

    // A figure, a link or an annotation that is not in a paragraph, a kid of
    // the Document, stands as a block and says so, as PAC asks of an element
    // that PDF makes inline; one in a paragraph, or a figure in its link, does
    // not.
    @Test
    void anInlineElementStandingAsABlockSaysSo() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.setTitle("Title");
        Font font = new Font(pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        Image image = new Image(pdf, TestSupport.open("resources/images/up-arrow.png"));
        image.setAltDescription("Up").setURIAction("https://pdfjet.com").setLocation(70f, 80f);
        image.drawOn(page);
        new TextLine(font, "PDFjet").setURIAction("https://pdfjet.com").setLocation(70f, 200f).drawOn(page);
        TextAnnotation note = new TextAnnotation();
        note.setLocation(70f, 300f);
        note.setContents("A note");
        note.drawOn(page);
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        Map<String, String[]> elements = elements(raw);
        for (Map.Entry<String, String[]> entry : elements.entrySet()) {
            String[] element = entry.getValue();
            String[] parentElement = elements.get(element[1]);
            String parent = parentElement == null ? "" : parentElement[0];
            boolean block = elementAttributes(raw, entry.getKey()).contains("/Placement /Block");
            boolean want = (element[0].equals("Link") || element[0].equals("Annot") || element[0].equals("Figure"))
                    && parent.isEmpty();
            assertEquals(want, block, "a " + element[0] + " in \"" + parent + "\"");
        }
    }

    // The text of a cell is drawn whole, and has no description of its own,
    // which PAC warns of on text.
    @Test
    void theTextOfACellHasNoAlt() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.setTitle("Title");
        Font font = new Font(pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        Table table = new Table().setTableData(Arrays.asList(
                Arrays.asList(new Cell(font, "Name"), new Cell(font, "City")),
                Arrays.asList(new Cell(font, "Jane"), new Cell(font, "Ottawa"))), 1);
        table.setLocation(70f, 80f);
        table.drawOn(page);
        pdf.complete();
        assertFalse(TestSupport.latin1(bos.toByteArray()).contains("/Alt "), "the text of a cell has an Alt");
    }

    // The rectangle of a polygon annotation is the box of its vertices, which
    // are relative to its location: its second corner is not set, and was
    // written as 0 and the height of the page.
    @Test
    void thePolygonAnnotationIsInTheBoxOfItsVertices() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Page page = new Page(pdf, Letter.PORTRAIT);
        PolygonAnnotation polygon = new PolygonAnnotation().setVertices(new float[] {0f, 60f, 30f, 0f, 60f, 60f, 0f,
                60f});
        polygon.setLocation(70f, 440f);
        polygon.drawOn(page);
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        // 792 - 440 = 352 at the top; the vertices from 0 to 60 across and down
        Matcher m = Pattern.compile("/Rect \\[[^\\]]*\\]").matcher(raw);
        assertTrue(raw.contains("/Rect [70 292 130 352]"),
                "the rectangle of the polygon is " + (m.find() ? m.group() : "missing"));
    }

    // An annotation that is not a link has an element described by what it
    // says, or by its title, so that it has text, which PAC reads as only
    // whitespace without it; a file attached is described by its own.
    @Test
    void anAnnotationIsDescribedByWhatItSays() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.setTitle("Title");
        new Font(pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        TextAnnotation note = new TextAnnotation();
        note.setLocation(70f, 100f);
        note.setContents("Check the figures");
        note.drawOn(page);
        SquareAnnotation square = new SquareAnnotation();
        square.setLocation(70f, 200f);
        square.setTitle("A square");
        square.drawOn(page);
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        for (String want : new String[] {"Check the figures", "A square"}) {
            assertTrue(raw.contains("/Alt " + textString(want)), "no Annot element is described as " + want);
        }
    }

    // The text as PDF writes a text string: UTF-16 with its byte order mark,
    // in lower case hexadecimal, as appendTextString writes it.
    private static String textString(String text) {
        StringBuilder sb = new StringBuilder("<feff");
        for (char c : text.toCharArray()) {
            sb.append(String.format("%04x", (int) c));
        }
        return sb.append(">").toString();
    }

    // The numbers of the page objects, in page order.
    private static String[] pageNumbers(byte[] pdf) throws Exception {
        List<PDFobj> pages = new PDF().getPageObjects(TestSupport.read(pdf));
        String[] numbers = new String[pages.size()];
        for (int i = 0; i < numbers.length; i++) {
            numbers[i] = String.valueOf(pages.get(i).getNumber());
        }
        return numbers;
    }

    @Test
    void aDetachedPageThatIsNeverAddedLeavesNoTrace() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.setTitle("Title");
        Font font = new Font(pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        // A dry run, like one that measures the text, on a page that is never added.
        Page dry = new Page(pdf, Letter.PORTRAIT, Page.DETACHED);
        new TextLine(font, "PDFjet").setURIAction("https://pdfjet.com").setLocation(70f, 80f).drawOn(dry);
        Page page1 = new Page(pdf, Letter.PORTRAIT);
        new TextLine(font, "Go to page 2").setGoToAction("dest2").setLocation(70f, 80f).drawOn(page1);
        Page page2 = new Page(pdf, Letter.PORTRAIT);
        page2.addDestination("dest2", 100f);
        pdf.complete();

        String raw = TestSupport.latin1(bos.toByteArray());
        assertFalse(raw.contains("/Pg 0 0 R"));
        assertEquals(1, raw.split("/Type /Annot\n").length - 1);
        // The link leads to the second page, not to the object before it.
        Matcher dest = Pattern.compile("/Dest \\[(\\d+) 0 R").matcher(raw);
        assertTrue(dest.find());
        assertEquals(pageNumbers(bos.toByteArray())[1], dest.group(1));
    }

    @Test
    void theStructureTreeFollowsThePagesNotTheOrderTheyWereDrawnIn() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.setTitle("Title");
        Font font = new Font(pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Page second = new Page(pdf, Letter.PORTRAIT, Page.DETACHED);
        new TextLine(font, "Second").setLocation(70f, 80f).drawOn(second);
        Page first = new Page(pdf, Letter.PORTRAIT, Page.DETACHED);
        new TextLine(font, "First").setLocation(70f, 80f).drawOn(first);
        pdf.addPage(first);
        pdf.addPage(second);
        pdf.complete();

        // The structure elements are written, and listed by the document
        // element, in the order of their pages.
        String[] pages = pageNumbers(bos.toByteArray());
        Matcher pg = Pattern.compile("/Pg (\\d+) 0 R").matcher(TestSupport.latin1(bos.toByteArray()));
        assertTrue(pg.find());
        assertEquals(pages[0], pg.group(1));
        assertTrue(pg.find());
        assertEquals(pages[1], pg.group(1));
    }

    @Test
    void textStringsAreUtf16SoThatEveryReaderDecodesThem() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.setTitle("Title");
        Page page = new Page(pdf, Letter.PORTRAIT);
        new Line(10f, 20f, 100f, 20f).setAltDescription("Gr\u00fc\u00dfe \u2013 \u7dda").drawOn(page);
        pdf.complete();
        PDFobj element = TestSupport.findObject(TestSupport.read(bos.toByteArray()), "/Alt");
        assertNotNull(element);
        assertTrue(element.getValue("/Alt").toLowerCase(Locale.ROOT).startsWith("<feff"), element.getValue("/Alt"));
        assertEquals("Gr\u00fc\u00dfe \u2013 \u7dda", TestSupport.utf16Hex(element.getValue("/Alt")));
    }

    // A PDF whose font has its widths and its encoding in objects of their own,
    // as the PDFs that Word makes do.
    private static byte[] pdfWithIndirectWidths() {
        String[] objects = {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792]"
                    + " /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>",
            "<< /Length 32 >>\nstream\nBT /F1 24 Tf 72 700 Td (H) Tj ET\nendstream",
            "<< /Type /Font /Subtype /TrueType /BaseFont /Helvetica /FirstChar 72 /LastChar 72"
                    + " /Widths 6 0 R /Encoding 7 0 R >>",
            "[ 722 ]",
            "<< /Type /Encoding /BaseEncoding /WinAnsiEncoding /Differences [ 72 /H ] >>",
        };
        return pdfWithObjects(objects);
    }

    static byte[] pdfWithObjects(String[] objects) {
        StringBuilder sb = new StringBuilder("%PDF-1.4\n");
        int[] offsets = new int[objects.length];
        for (int i = 0; i < objects.length; i++) {
            offsets[i] = sb.length();
            sb.append(i + 1).append(" 0 obj\n").append(objects[i]).append("\nendobj\n");
        }
        int xref = sb.length();
        sb.append("xref\n0 ").append(objects.length + 1).append("\n0000000000 65535 f \n");
        for (int offset : offsets) {
            sb.append(String.format(Locale.ROOT, "%010d 00000 n \n", offset));
        }
        sb.append("trailer\n<< /Size ").append(objects.length + 1)
                .append(" /Root 1 0 R >>\nstartxref\n").append(xref).append("\n%%EOF\n");
        return sb.toString().getBytes(StandardCharsets.ISO_8859_1);
    }

    @Test
    void aFontIsImportedWithTheObjectsItRefersTo() throws Exception {
        List<PDFobj> source = TestSupport.read(pdfWithIndirectWidths());
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.addResourceObjects(source);
        Page page = new Page(pdf, Letter.PORTRAIT);
        PDFobj content = pdf.getPageObjects(source).get(0).getContentObject(source);
        page.drawContents(content.getData(), 792f, 0f, 0f, 1f, 1f);
        pdf.complete();

        List<PDFobj> objects = TestSupport.read(bos.toByteArray());
        assertEquals("/Font", objects.get(4).getValue("/Type"));
        assertTrue(objects.get(5).getDict().contains("722"), objects.get(5).getDict().toString());
        assertEquals("/Encoding", objects.get(6).getValue("/Type"));
    }

    @Test
    void aPageTreeThatLoopsIsReadOnce() throws Exception {
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(new String[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R 99 0 R] /Count 1 >>",
            "<< /Type /Pages /Parent 2 0 R /Kids [3 0 R 2 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
        }));
        assertEquals(1, new PDF().getPageObjects(objects).size());
        PDF pdf = new PDF(new ByteArrayOutputStream());
        pdf.merge(objects);
        pdf.complete();
    }

    @Test
    void objectsWithoutAPageTreeHaveNoPages() throws Exception {
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(new String[] {"<< /Type /Catalog >>"}));
        assertEquals(0, new PDF().getPageObjects(objects).size());
    }

    // /UF is the name of an embedded file as a text string, and /F is the file
    // specification string of bytes, its characters from space to tilde as they
    // are and each other one, a pair of surrogates in UTF-16 too, an underscore.
    @Test
    void theNameOfAnEmbeddedFileIsATextStringInUFAndBytesInF() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Page page = new Page(pdf, Letter.PORTRAIT);
        EmbeddedFile file = new EmbeddedFile(pdf, "\u00dcbersicht \u2013 r\u00e9sum\u00e9 \ud83d\ude00.txt",
                new java.io.ByteArrayInputStream("Hello".getBytes(StandardCharsets.US_ASCII)), false);
        new FileAttachment(file).setLocation(100f, 100f).drawOn(page);
        pdf.complete();
        PDFobj spec = TestSupport.findObject(TestSupport.read(bos.toByteArray()), "/UF");
        assertNotNull(spec);
        assertEquals("/Filespec", spec.getValue("/Type"));
        assertEquals("\u00dcbersicht \u2013 r\u00e9sum\u00e9 \ud83d\ude00.txt", TestSupport.utf16Hex(spec.getValue(
                "/UF")));
        assertEquals("<5f6265727369636874205f20725f73756d5f205f2e747874>", spec.getValue("/F").toLowerCase(
                Locale.ROOT));
    }

    // /F is a file specification string of one component, the file name (ISO
    // 32000-2, 7.11.2): a solidus is preceded by a reverse solidus, and a
    // reverse solidus, which a reader removes, is an underscore; /UF is the
    // name as it is.
    @Test
    void theFOfAnEmbeddedFileEscapesASolidus() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Page page = new Page(pdf, Letter.PORTRAIT);
        EmbeddedFile file = new EmbeddedFile(pdf, "in/out\\a.txt",
                new java.io.ByteArrayInputStream("Hello".getBytes(StandardCharsets.US_ASCII)), false);
        new FileAttachment(file).setLocation(100f, 100f).drawOn(page);
        pdf.complete();
        PDFobj spec = TestSupport.findObject(TestSupport.read(bos.toByteArray()), "/UF");
        assertNotNull(spec);
        assertEquals("in/out\\a.txt", TestSupport.utf16Hex(spec.getValue("/UF")));
        // in\/out_a.txt
        assertEquals("<696e5c2f6f75745f612e747874>", spec.getValue("/F").toLowerCase(Locale.ROOT));
    }

    // The PDFs that are not valid, as the Go fuzz target of the reader found
    // them: each fails with a message or reads what it can, and none reads
    // past the file, allocates what the file does not have or traps in Swift.

    // The message that reading the PDF fails with, or "(no error)" when it
    // is read.
    private static String readError(String raw) throws Exception {
        try {
            TestSupport.read(raw.getBytes("ISO-8859-1"));
            return "(no error)";
        } catch (Exception e) {
            return e.getMessage();
        }
    }

    @Test
    void anObjectNumberedHigherThanTheFileHasBytesIsRefused() throws Exception {
        // One object of every number up to the one it says would take
        // gigabytes of memory for a file of 31 bytes.
        assertEquals("The PDF of 31 bytes cannot hold an object numbered 44444441.",
                readError("44444441 0 obj/Filter/Fl streil"));
    }

    @Test
    void aStreamLongerThanTheFileIsRefused() throws Exception {
        // The bytes of the stream are counted before it is made, so that a
        // file of a few bytes that says its stream is a gigabyte takes no
        // memory. A stream that has its endstream ends there, whatever its
        // /Length says.
        assertEquals("The stream of an object is not in the PDF.",
                readError("1 0 obj<</Length 1000000000>>stream\nx"));
        assertEquals("(no error)",
                readError("1 0 obj<</Length 1000000000>>stream\nx\nendstream endobj"));
    }

    @Test
    void aStreamWhoseLengthIsWrongEndsAtItsEndstream() throws Exception {
        // A /Length that is too short, too long or missing, as pdf.js tests it
        // in issue6108, issue6069 and issue1293r: the stream ends at the end of
        // line before endstream, as MuPDF and pdf.js read it, and not at the
        // /Length, which cut the page's content when it was merged. The /Length
        // is set to it, so that the stream is written whole.
        String[] dicts = {"<< /Length 3 >>", "<< /Length 300 >>", "<< >>", "<< /Length 16 >>"};
        for (String dict : dicts) {
            List<PDFobj> objects = TestSupport.read(pdfWithObjects(new String[] {
                dict + "\nstream\nBT (Hello) Tj ET\nendstream",
            }));
            assertEquals("BT (Hello) Tj ET", TestSupport.latin1(objects.get(0).getData()), dict);
            assertEquals("16", objects.get(0).getValue("/Length"), dict);
        }
        // A /Length that is right is kept, though the stream holds "endstream".
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(new String[] {
            "<< /Length 11 >>\nstream\nendstream x\nendstream",
        }));
        assertEquals("endstream x", TestSupport.latin1(objects.get(0).getData()));
    }

    @Test
    void aStreamThatCannotBeDecodedHasNoData() throws Exception {
        // A Flate stream cut short or with a wrong checksum, as pdf.js tests
        // them in comments.pdf and bug1050040: the rest of the PDF is read, and
        // a merge copies the stream as it is. It made the whole PDF unreadable.
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(new String[] {
            "<< /Length 5 /Filter /FlateDecode >>\nstream\nabcde\nendstream",
        }));
        assertNull(objects.get(0).getData());
        assertEquals("abcde", TestSupport.latin1(objects.get(0).stream));
        // The objects of an object stream that cannot be decoded cannot be read.
        assertEquals("incorrect header check",
                readError(
                "1 0 obj<</Type/ObjStm/N 1/First 4/Length 5/Filter/FlateDecode>>stream\nabcde\nendstream endobj"));
    }

    @Test
    void anObjectNumberedHigherThanTheFileHasBytesIsRead() throws Exception {
        // A PDF cut from a larger document can keep its object numbers, as
        // pdf.js tests it in issue16091: 41 objects numbered up to 156341 in a
        // file of 107,355 bytes, which MuPDF reads.
        List<PDFobj> objects = TestSupport.read(
                "156337 0 obj<</Type/Catalog>>endobj\n".getBytes("ISO-8859-1"));
        assertEquals(156337, objects.size());
        assertEquals("/Catalog", objects.get(156336).getValue("/Type"));
    }

    @Test
    void anObjectStreamThatIsNotANumberIsRefused() throws Exception {
        assertEquals("The object stream of the PDF is malformed: \"x\" is not a number.",
                readError("1 0 obj<</Type/ObjStm/First x>>stream\n\nendstream endobj"));
        // An object stream with no stream of its own has no objects.
        assertEquals("(no error)", readError("1 0 obj 1 0 obj/Type/ObjStm/First 0"));
    }

    @Test
    void aReferenceToAnObjectThatIsNotThereHasNoContents() throws Exception {
        // A page whose /Contents names an object the PDF does not have, and
        // one whose dictionary ends where a value belongs.
        List<PDFobj> objects = TestSupport.read((
                "1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n"
                + "2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n"
                + "3 0 obj<</Type/Page/Parent 2 0 R/Contents 99 0 R>>endobj\n"
                ).getBytes("ISO-8859-1"));
        List<PDFobj> pages = new PDF().getPageObjects(objects);
        assertEquals(1, pages.size());
        assertNull(pages.get(0).getContentObject(objects));
        assertNull(pages.get(0).getResourcesObject(objects));
        assertEquals("", pages.get(0).getValue("/Contents2"));
    }

    @Test
    void aLengthThatIsNotANumberIsAnError() throws Exception {
        // The /Length is read for every stream, so a PDF that writes anything
        // there, or that ends before it, has to fail with a message: it read
        // past the tokens in the Java, C# and Go ports.
        assertEquals("The /Length of a stream is not a number.",
                readError("1 0 obj<</Length stream\nx\nendstream endobj"));
        assertEquals("The stream of an object is not in the PDF.",
                readError("1 0 obj<</Length 1 stream"));
        // A /Length that names an object with no length of its own.
        assertEquals("The /Length of a stream is not a number.",
                readError("1 0 obj<</Length 2 0 R>>stream\nx\nendstream endobj\n2 0 obj endobj"));
    }

    @Test
    void aMediaBoxThatIsNotFourNumbersIsLetterSize() throws Exception {
        // The size of a page is read from its /MediaBox, which a PDF that was
        // read can write as anything: it was four tokens past the key, which
        // trapped in Swift and read past the tokens in the other ports.
        String[] boxes = {"[0 0 612", "[a b c d]", "5 0 R", "[]", "", "[0 0 0 0]", "[0 0 612 0]"};
        for (String box : boxes) {
            List<PDFobj> objects = TestSupport.read(pdfWithObjects(new String[] {
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox " + box + " >>",
            }));
            PageSize size = new PDF().getPageObjects(objects).get(0).getPageSize();
            assertEquals(612f, size.getWidth(), 0f, box);
            assertEquals(792f, size.getHeight(), 0f, box);
        }
    }

    @Test
    void aMediaBoxThatIsAnObjectOrRefersToItsNumbersIsRead() throws Exception {
        // A box that is an object of its own, inherited here, and one whose
        // numbers are, as pdf.js tests them in bug852992_reduced and issue7872:
        // the size of both pages was letter size.
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(new String[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox 5 0 R >>",
            "<< /Type /Page /Parent 2 0 R >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 6 0 R 7 0 R] >>",
            "[0 0 540 190]",
            "250",
            "50",
        }));
        List<PDFobj> pages = new PDF().getPageObjects(objects);
        float[][] sizes = {{540f, 190f}, {250f, 50f}};
        for (int i = 0; i < sizes.length; i++) {
            PageSize size = pages.get(i).getPageSize();
            assertEquals(sizes[i][0], size.getWidth(), 0f, "page " + (i + 1));
            assertEquals(sizes[i][1], size.getHeight(), 0f, "page " + (i + 1));
        }
        assertEquals("[ 0 0 250 50 ]", pages.get(1).getValue("/MediaBox"));

        // A box that refers to the page itself is left as it is, as the fuzz
        // target found it: the page, listed three times, grew each time it was
        // read, to 600 MB.
        objects = TestSupport.read(pdfWithObjects(new String[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 3 0 R 3 0 R] /Count 3 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [3 0 R 0 612 792] >>",
        }));
        pages = new PDF().getPageObjects(objects);
        assertEquals("[ 3 0 R 0 612 792 ]", pages.get(2).getValue("/MediaBox"));
    }

    @Test
    void thePageSizeIsTheDistanceBetweenTheCornersOfTheMediaBox() throws Exception {
        // The box is a rectangle of two opposite corners, in either order, and
        // its origin is not always 0 0: the size is what lies between them.
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(new String[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [9 9 621 801] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [612 792 0 0] >>",
        }));
        List<PDFobj> pages = new PDF().getPageObjects(objects);
        assertEquals(612f, pages.get(0).getPageSize().getWidth(), 0f);
        assertEquals(792f, pages.get(0).getPageSize().getHeight(), 0f);
        assertEquals(612f, pages.get(1).getPageSize().getWidth(), 0f);
        assertEquals(792f, pages.get(1).getPageSize().getHeight(), 0f);
    }

    // The pages of a PDF that a stamp is drawn on, each with a dictionary that
    // ends where a value belongs or that names an object the file does not have.
    private static final String[] BROKEN_PAGES = {
        "<< /Type /Page /Parent 2 0 R /Resources",
        "<< /Type /Page /Parent 2 0 R /Resources 99 0 R /Contents 99 0 R >>",
        "<< /Type /Page /Parent 2 0 R /Resources << /Font 99 0 R >> /Contents",
        "<< /Type /Page /Parent 2 0 R /Resources << /XObject 99 0 R >> /Contents 4 0 R >>",
        "<< /Type /Page /Parent 2 0 R /Resources << >> /Contents 4 0 R /MediaBox [0 0 612",
        "<< /Type /Page /Parent 2 0 R /Contents [ 4 0 R",
        "<< /Type /Page /Parent 2 0 R /Contents 4",
        "<< /Type /Page /Parent 2 0 R /Resources << /ExtGState 99 0 R >> /Contents 4 0 R >>",
    };

    @Test
    void aPageHoldsTheEntriesItInheritsFromThePageTree() throws Exception {
        // /Resources, /MediaBox, /CropBox and /Rotate can be written once on
        // a node above the pages, and a page of another program's PDF often
        // carries none of them: such a page read as letter size whatever its
        // size was, and had no resources, so its fonts and images were not
        // copied. The page that has one of its own keeps it.
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(new String[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [0 0 595 842]"
                    + " /Resources << /Font << /F1 5 0 R >> >> /Rotate 90 >>",
            "<< /Type /Page /Parent 2 0 R >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        }));
        List<PDFobj> pages = new PDF().getPageObjects(objects);
        assertEquals(595f, pages.get(0).getPageSize().getWidth(), 0f);
        assertEquals(842f, pages.get(0).getPageSize().getHeight(), 0f);
        assertNotNull(pages.get(0).getResourcesObject(objects));
        assertEquals("90", pages.get(0).getValue("/Rotate"));
        assertEquals(612f, pages.get(1).getPageSize().getWidth(), 0f);
        // The entries are added once, however often the pages are returned.
        int size = pages.get(0).getDict().size();
        assertEquals(size, new PDF().getPageObjects(objects).get(0).getDict().size());
    }

    @Test
    void theEntriesOfANodeWithThousandsOfPagesAreLookedUpOnce() throws Exception {
        // Each page looked up each entry it inherits, and each one it does
        // not have, in a copy of its node, and the node of a flat page tree
        // lists every page: reading and merging the 10000 pages of the
        // veraPDF test of the implementation limits took a minute.
        int count = 10000;
        String[] objects = new String[count + 2];
        objects[0] = "<< /Type /Catalog /Pages 2 0 R >>";
        StringBuilder kids = new StringBuilder();
        for (int i = 0; i < count; i++) {
            kids.append(i + 3).append(" 0 R ");
            objects[i + 2] = "<< /Type /Page /Parent 2 0 R >>";
        }
        objects[1] = "<< /Type /Pages /Kids [" + kids + "] /Count " + count
                + " /MediaBox [0 0 595 842] >>";
        List<PDFobj> source = TestSupport.read(pdfWithObjects(objects));
        long start = System.nanoTime();
        List<PDFobj> pages = new PDF().getPageObjects(source);
        PDF pdf = new PDF(new ByteArrayOutputStream());
        pdf.merge(source);
        pdf.complete();
        long seconds = (System.nanoTime() - start) / 1000000000L;
        assertEquals(count, pages.size());
        assertEquals(595f, pages.get(count - 1).getPageSize().getWidth(), 0f);
        assertTrue(seconds < 5, seconds + " s");
    }

    @Test
    void aResourcesObjectThatNamesItsOwnPageIsAddedToOnce() throws Exception {
        // The font was added to the page for every "/Resources" left in its
        // dictionary, and adding it grew that dictionary, so a resources
        // object whose /Font names the page itself never ended.
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(new String[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /Resources 4 0 R /Contents 5 0 R >>",
            "<< /Font 3 0 R >>",
            "<< /Length 5 >>\nstream\nHELLO\nendstream",
        }));
        PDFobj page = new PDF().getPageObjects(objects).get(0);
        page.addResource(CoreFont.HELVETICA, objects);
        assertTrue(page.getDict().size() <= 32, page.getDict().toString());
    }

    @Test
    void aStampOnAPageWhoseDictionaryIsBrokenDrawsNothing() throws Exception {
        // Every one of these crashed a port: the methods that add a font, an
        // image, a content stream or a graphics state to a page that was read
        // indexed its dictionary and the objects of the PDF unchecked.
        for (String page : BROKEN_PAGES) {
            List<PDFobj> objects = TestSupport.read(pdfWithObjects(new String[] {
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                page,
                "<< /Length 5 >>\nstream\nHELLO\nendstream",
            }));
            List<PDFobj> pages = new PDF().getPageObjects(objects);
            assertEquals(1, pages.size(), page);
            PDFobj obj = pages.get(0);
            obj.addResource(CoreFont.HELVETICA, objects);
            obj.addContent("BT ET\n".getBytes(StandardCharsets.US_ASCII), objects);
            obj.addPrefixContent("q Q\n".getBytes(StandardCharsets.US_ASCII), objects);
            obj.setGraphicsState(new GraphicsState().setAlphaStroking(0.5f), objects);
            // The objects that were read are written as they are.
            PDF stamped = new PDF(new ByteArrayOutputStream());
            stamped.addObjects(objects);
            stamped.complete();
            // The fonts and the images of the pages are copied into a new PDF.
            PDF imported = new PDF(new ByteArrayOutputStream());
            imported.addResourceObjects(objects);
            new Page(imported, Letter.PORTRAIT);
            imported.complete();
        }
    }

    @Test
    void aDictionaryThatEndsInTheMiddleOfAValueIsClosedThere() throws Exception {
        List<PDFobj> objects = TestSupport.read(
                "1 0 obj<</Type/Catalog/Kids[3 0 R\n".getBytes("ISO-8859-1"));
        assertEquals(1, objects.size());
        assertEquals("[ 3 0 R ]", objects.get(0).getValue("/Kids"));
        assertEquals("", objects.get(0).getValue("/Nothing"));
    }

    @Test
    void thePagesAreTheTreeThatTheCatalogOfTheTrailerNames() throws Exception {
        // A second page tree with no /Parent, before the one that the catalog
        // names, as pdf.js tests it in issue19281 (a tree of one page left
        // from an earlier version) and in xfa_issue13556 (the pages of an XFA
        // form behind a tree of one page): MuPDF and pdf.js find the pages
        // through the trailer's /Root, and the first tree found was taken.
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(new String[] {
            "<< /Type /Catalog /Pages 4 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
            "<< /Type /Pages /Kids [5 0 R 6 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 4 0 R /MediaBox [0 0 200 200] >>",
            "<< /Type /Page /Parent 4 0 R /MediaBox [0 0 300 300] >>",
        }));
        List<PDFobj> pages = new PDF().getPageObjects(objects);
        assertEquals(2, pages.size());
        assertEquals(5, pages.get(0).getNumber());
        assertEquals(6, pages.get(1).getNumber());
        // A catalog that the trailer does not name, like that of an older
        // version of the document, is not the one whose pages are read.
        String raw = new String(pdfWithObjects(new String[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R >>",
            "<< /Type /Pages /Kids [5 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 4 0 R >>",
            "<< /Type /Catalog /Pages 4 0 R >>",
        }), StandardCharsets.ISO_8859_1).replace("/Root 1 0 R", "/Root 6 0 R");
        pages = new PDF().getPageObjects(TestSupport.read(raw.getBytes(StandardCharsets.ISO_8859_1)));
        assertEquals(1, pages.size());
        assertEquals(5, pages.get(0).getNumber());
        // Objects with no trailer find the tree that has no /Parent, as before.
        objects = TestSupport.read(("1 0 obj<</Type/Pages/Kids[2 0 R]/Count 1>>endobj\n"
                + "2 0 obj<</Type/Page/Parent 1 0 R>>endobj\n").getBytes(StandardCharsets.ISO_8859_1));
        assertEquals(1, new PDF().getPageObjects(objects).size());
    }

    @Test
    void anEntryForObjectZeroThatIsInUseIsSkipped() throws Exception {
        // Object 0 heads the list of free objects, and a table that marks it
        // in use, as pdf.js tests it in issue10004, is read as MuPDF reads it:
        // the whole table was refused, and the objects were looked for by
        // scanning.
        String raw = new String(pdfWithObjects(new String[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R >>",
        }), StandardCharsets.ISO_8859_1).replace("0000000000 65535 f ", "0000000009 00000 n ");
        // The objects follow each other with no white space between them, as
        // there, so that scanning for them does not find them either.
        raw = raw.replace("\nendobj\n", "\n endobj");
        List<PDFobj> objects = TestSupport.read(raw.getBytes(StandardCharsets.ISO_8859_1));
        assertEquals(1, new PDF().getPageObjects(objects).size());
    }

    @Test
    void theLengthOfAStreamIsTheEntryOfItsDictionary() throws Exception {
        // A /Length that is the value of another entry, "/Height/Length", as
        // pdf.js tests it in issue19611, is not the /Length of the stream.
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(new String[] {
            "<< /Type /XObject /Height /Length /Length 5 >>\nstream\nabcde\nendstream",
        }));
        assertEquals("abcde", TestSupport.latin1(objects.get(0).getData()));
    }


    // A PDF, without a cross-reference table, so that it is read by scanning,
    // of a catalog, an object stream that holds one object, and a content
    // stream: each Flate, decoding to the given number of bytes.
    private static byte[] pdfOfStreams(int objectStreamBytes, int contentBytes) throws Exception {
        java.io.ByteArrayOutputStream pdf = new java.io.ByteArrayOutputStream();
        java.nio.charset.Charset latin1 = java.nio.charset.StandardCharsets.ISO_8859_1;
        pdf.write("%PDF-1.5\n".getBytes(latin1));
        pdf.write("1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".getBytes(latin1));
        pdf.write("2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n".getBytes(latin1));
        StringBuilder body = new StringBuilder("5 0 << /Padding /");
        while (body.length() < objectStreamBytes - 3) {
            body.append('x');
        }
        body.append(" >>");
        byte[] stream = deflate(body.toString().getBytes(latin1));
        pdf.write(("3 0 obj\n<< /Type /ObjStm /N 1 /First 4 /Length " + stream.length +
                " /Filter /FlateDecode >>\nstream\n").getBytes(latin1));
        pdf.write(stream);
        pdf.write("\nendstream\nendobj\n".getBytes(latin1));
        StringBuilder ops = new StringBuilder();
        for (int i = 0; i < contentBytes / 4; i++) {
            ops.append("q Q\n");
        }
        byte[] content = deflate(ops.toString().getBytes(latin1));
        pdf.write(("4 0 obj\n<< /Length " + content.length + " /Filter /FlateDecode >>\nstream\n").getBytes(latin1));
        pdf.write(content);
        pdf.write("\nendstream\nendobj\n".getBytes(latin1));
        pdf.write("trailer\n<< /Root 1 0 R /Size 6 >>\n%%EOF\n".getBytes(latin1));
        return pdf.toByteArray();
    }

    private static byte[] deflate(byte[] data) throws Exception {
        java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
        java.util.zip.DeflaterOutputStream deflater = new java.util.zip.DeflaterOutputStream(out);
        deflater.write(data);
        deflater.close();
        return out.toByteArray();
    }

    private static PDFobj objectOfNumber(List<PDFobj> objects, int number) {
        for (PDFobj obj : objects) {
            if (obj.number == number) {
                return obj;
            }
        }
        return null;
    }

    @Test
    void aStreamIsDecodedWhenItsDataIsFirstAskedFor() throws Exception {
        List<PDFobj> objects = TestSupport.newPDF().read(new java.io.ByteArrayInputStream(pdfOfStreams(100, 4000)));
        PDFobj content = objectOfNumber(objects, 4);
        assertTrue(content.undecoded, "the content stream is decoded before it is asked for");
        assertNull(content.data);
        assertEquals(4000, content.getData().length);
        assertFalse(content.undecoded);
        // The object stream was read when the PDF was: its object is there.
        assertFalse(objectOfNumber(objects, 5).getValue("/Padding").isEmpty());
    }

    @Test
    void theStreamsOfAPDFDecodeToNoMoreThanTheBudgetTogether() throws Exception {
        int was = PDFobj.MAX_DECODED_TOTAL;
        // 5000 for the streams: the one object of the object stream takes
        // nothing of it, as the PDF is long enough to hold it (R32)
        PDFobj.MAX_DECODED_TOTAL = 5000;
        try {
            // The object stream, read with the PDF, is within the budget, and
            // the content stream is decoded up to what is left of it: 4000
            // of 5000 is left after the object stream of 1000, so a content
            // of 4000 is decoded and one of 4004 is not.
            List<PDFobj> objects = TestSupport.newPDF().read(new java.io.ByteArrayInputStream(pdfOfStreams(1000,
                    4000)));
            assertEquals(4000, objectOfNumber(objects, 4).getData().length);
            objects = TestSupport.newPDF().read(new java.io.ByteArrayInputStream(pdfOfStreams(1000, 4004)));
            assertNull(objectOfNumber(objects, 4).getData());
            // An object stream past the budget is an error, as the PDF cannot
            // be read without its objects.
            Exception e = assertThrows(Exception.class, () ->
                    TestSupport.newPDF().read(new java.io.ByteArrayInputStream(pdfOfStreams(6000, 0))));
            assertEquals("the streams of the PDF decode to more than 5000 bytes together", e.getMessage());
        } finally {
            PDFobj.MAX_DECODED_TOTAL = was;
        }
    }

    // A page whose /Contents array names stream 4 the given number of times.
    private static PDFobj pageOfContents(int times) {
        PDFobj obj = new PDFobj();
        obj.dict.add("/Contents");
        obj.dict.add("[");
        for (int i = 0; i < times; i++) {
            obj.dict.add("4");
            obj.dict.add("0");
            obj.dict.add("R");
        }
        obj.dict.add("]");
        return obj;
    }

    // A /Contents array that names one stream again and again is charged to
    // the budget for each copy, as its data is copied each time: past the
    // budget the page has no content (review of 11 October 2026, #29).
    @Test
    void aContentStreamNamedAgainIsChargedAgain() throws Exception {
        int was = PDFobj.MAX_DECODED_TOTAL;
        PDFobj.MAX_DECODED_TOTAL = 5000;
        try {
            // 100 of the object stream, 1000 of the content decoded once,
            // 1001 for each copy: three copies take 4103 of 5000
            List<PDFobj> objects = TestSupport.newPDF().read(new java.io.ByteArrayInputStream(pdfOfStreams(100, 1000)));
            PDFobj content = pageOfContents(3).getContentObject(objects);
            assertNotNull(content, "three copies within the budget");
            assertEquals(3003, content.data.length);
            // Five take 6105, past it
            objects = TestSupport.newPDF().read(new java.io.ByteArrayInputStream(pdfOfStreams(100, 1000)));
            assertNull(pageOfContents(5).getContentObject(objects), "five copies past the budget");
        } finally {
            PDFobj.MAX_DECODED_TOTAL = was;
        }
    }

    // The content of pages joined from the same streams is charged to the
    // budget for each page, as each page has its copy: 64 pages of /Contents
    // [4 0 R 5 0 R], of a stream of 16 MB, held 1 GB against the budget of
    // 256 MB (review of 12 October 2026, R16).
    @Test
    void theJoinedContentOfEachPageIsCharged() throws Exception {
        int was = PDFobj.MAX_DECODED_TOTAL;
        PDFobj.MAX_DECODED_TOTAL = 5000;
        try {
            // 1100 decoded, and 2002 for each page: two pages take 5104, past it
            List<PDFobj> objects = TestSupport.newPDF().read(new java.io.ByteArrayInputStream(pdfOfStreams(100, 1000)));
            PDFobj content = pageOfContents(2).getContentObject(objects);
            assertNotNull(content, "the first page within the budget");
            assertEquals(2002, content.data.length);
            assertNull(pageOfContents(2).getContentObject(objects), "the second page past the budget");
        } finally {
            PDFobj.MAX_DECODED_TOTAL = was;
        }
    }

    // A PDF read by scanning of an object stream of the /N and the header,
    // followed by two objects.
    private static byte[] pdfOfObjectStream(int n, String header) throws Exception {
        java.io.ByteArrayOutputStream pdf = new java.io.ByteArrayOutputStream();
        java.nio.charset.Charset latin1 = java.nio.charset.StandardCharsets.ISO_8859_1;
        pdf.write("%PDF-1.5\n".getBytes(latin1));
        pdf.write("1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".getBytes(latin1));
        pdf.write("2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n".getBytes(latin1));
        byte[] stream = deflate((header + "<< /A 1 >> << /B 2 >>").getBytes(latin1));
        pdf.write(("3 0 obj\n<< /Type /ObjStm /N " + n + " /First " + header.length() + " /Length " +
                stream.length + " /Filter /FlateDecode >>\nstream\n").getBytes(latin1));
        pdf.write(stream);
        pdf.write("\nendstream\nendobj\n".getBytes(latin1));
        pdf.write("trailer\n<< /Root 1 0 R /Size 7 >>\n%%EOF\n".getBytes(latin1));
        return pdf.toByteArray();
    }

    // An object stream gives no more objects than its /N says, and each
    // object takes from the PDF's budget: a header of millions of "1 0 " is
    // refused, not millions of objects (review of 11 October 2026, #30).
    @Test
    void anObjectStreamGivesNoMoreObjectsThanItsN() throws Exception {
        // /N 1 of a header of two: object 5 alone
        List<PDFobj> objects = TestSupport.newPDF().read(
                new java.io.ByteArrayInputStream(pdfOfObjectStream(1, "5 0 6 11 ")));
        assertNotNull(objectOfNumber(objects, 5));
        assertNull(objectOfNumber(objects, 6), "an object stream of /N 1 gives objects other than its first");
        // The header is read no further than its /N: one of 16 MB was split
        // into its tokens first (review of 12 October 2026, R6)
        StringBuilder longHeader = new StringBuilder("5 0 ");
        for (int i = 0; i < 4 << 20; i++) {
            longHeader.append("1 0 ");
        }
        byte[] longPDF = pdfOfObjectStream(1, longHeader.toString());
        java.lang.management.ThreadMXBean bean = java.lang.management.ManagementFactory.getThreadMXBean();
        com.sun.management.ThreadMXBean threads = null;
        if (bean instanceof com.sun.management.ThreadMXBean
                && ((com.sun.management.ThreadMXBean) bean).isThreadAllocatedMemorySupported()) {
            threads = (com.sun.management.ThreadMXBean) bean;
            threads.setThreadAllocatedMemoryEnabled(true);
        }
        long id = Thread.currentThread().getId();
        long before = (threads != null) ? threads.getThreadAllocatedBytes(id) : 0;
        TestSupport.newPDF().read(new java.io.ByteArrayInputStream(longPDF));
        long after = (threads != null) ? threads.getThreadAllocatedBytes(id) : 0;
        assertTrue(after - before <= 128 << 20, ((after - before) >> 20) + " MB allocated");
        // A header of more objects than the budget takes is refused
        int was = PDFobj.MAX_DECODED_TOTAL;
        PDFobj.MAX_DECODED_TOTAL = 100 * PDF.OBJECT_COST;
        try {
            StringBuilder header = new StringBuilder();
            for (int i = 0; i < 1000; i++) {
                header.append("1 0 ");
            }
            final byte[] pdf = pdfOfObjectStream(1000, header.toString());
            assertThrows(Exception.class, () -> TestSupport.newPDF().read(new java.io.ByteArrayInputStream(pdf)),
                    "an object stream of 1000 objects past the budget is read");
        } finally {
            PDFobj.MAX_DECODED_TOTAL = was;
        }
    }

    // The objects of the object streams of a PDF long enough to hold them take
    // nothing of its budget: each took the cost of an object, and a real PDF of
    // 5 MB of 1.1 million objects was refused; a short one that makes as many
    // is still refused (review of 12 October 2026, R32).
    @Test
    void aPDFLongEnoughForTheObjectsOfItsObjectStreamsIsRead() throws Exception {
        int was = PDFobj.MAX_DECODED_TOTAL;
        PDFobj.MAX_DECODED_TOTAL = 1000 * PDF.OBJECT_COST;
        try {
            List<PDFobj> objects = TestSupport.newPDF().read(
                    new java.io.ByteArrayInputStream(pdfOfObjects(3000, 40000)));
            assertNotNull(objectOfNumber(objects, 3009), "the last object of the object stream");
            final byte[] shortPDF = pdfOfObjects(3000, 0);
            assertThrows(Exception.class, () -> TestSupport.newPDF().read(new java.io.ByteArrayInputStream(shortPDF)),
                    "a short PDF of 3,000 objects past the budget is read");
        } finally {
            PDFobj.MAX_DECODED_TOTAL = was;
        }
    }

    // A PDF of an object stream of n objects, null each, after a comment of so
    // many bytes.
    private static byte[] pdfOfObjects(int n, int padding) throws Exception {
        StringBuilder header = new StringBuilder();
        StringBuilder body = new StringBuilder();
        for (int i = 0; i < n; i++) {
            header.append(10 + i).append(' ').append(5 * i).append(' ');
            body.append("null ");
        }
        StringBuilder comment = new StringBuilder();
        for (int i = 0; i < padding; i++) {
            comment.append('x');
        }
        java.nio.charset.Charset latin1 = java.nio.charset.StandardCharsets.ISO_8859_1;
        java.io.ByteArrayOutputStream pdf = new java.io.ByteArrayOutputStream();
        pdf.write(("%PDF-1.5\n%" + comment + "\n").getBytes(latin1));
        pdf.write("1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".getBytes(latin1));
        pdf.write("2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n".getBytes(latin1));
        byte[] stream = deflate((header.toString() + body).getBytes(latin1));
        pdf.write(("3 0 obj\n<< /Type /ObjStm /N " + n + " /First " + header.length() + " /Length " +
                stream.length + " /Filter /FlateDecode >>\nstream\n").getBytes(latin1));
        pdf.write(stream);
        pdf.write("\nendstream\nendobj\ntrailer\n<< /Root 1 0 R /Size 3 >>\n%%EOF\n".getBytes(latin1));
        return pdf.toByteArray();
    }

    // A cross-reference stream of more objects than the PDF has room for, or
    // of offsets past its end, is not taken: the objects are found by
    // scanning, and the entries are not all kept first (review of 11 October
    // 2026, #31).
    @Test
    void aCrossReferenceStreamOfTooManyEntriesIsNotTaken() throws Exception {
        java.io.ByteArrayOutputStream pdf = new java.io.ByteArrayOutputStream();
        java.nio.charset.Charset latin1 = java.nio.charset.StandardCharsets.ISO_8859_1;
        pdf.write("%PDF-1.5\n".getBytes(latin1));
        pdf.write("1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".getBytes(latin1));
        pdf.write("2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n".getBytes(latin1));
        // 200,000 entries of type 1, at offset 0, with /W [1 0 0]
        byte[] rows = new byte[200000];
        Arrays.fill(rows, (byte) 1);
        byte[] stream = deflate(rows);
        int xref = pdf.size();
        pdf.write(("3 0 obj\n<< /Type /XRef /W [1 0 0] /Size 200000 /Root 1 0 R /Length " + stream.length +
                " /Filter /FlateDecode >>\nstream\n").getBytes(latin1));
        pdf.write(stream);
        pdf.write("\nendstream\nendobj\n".getBytes(latin1));
        pdf.write(("startxref\n" + xref + "\n%%EOF\n").getBytes(latin1));
        List<PDFobj> objects = TestSupport.newPDF().read(new java.io.ByteArrayInputStream(pdf.toByteArray()));
        assertNotNull(objectOfNumber(objects, 1), "the objects are not found by scanning");
        assertNotNull(objectOfNumber(objects, 2), "the objects are not found by scanning");
        assertTrue(objects.size() <= 10, objects.size() + " objects of a PDF of three");
    }

    // The id of a core font added to a page is in upper case in any locale:
    // in Turkish, "i" was "\u0130", and the name was not a PDF name (review of
    // 11 October 2026, #3).
    @Test
    void theIdOfAFontAddedToAPageIsTheSameInATurkishLocale() throws Exception {
        java.util.Locale was = java.util.Locale.getDefault();
        java.util.Locale.setDefault(java.util.Locale.forLanguageTag("tr-TR"));
        try {
            Font font = new PDFobj().addResource(CoreFont.ZAPF_DINGBATS, new java.util.ArrayList<PDFobj>());
            assertEquals("ZAPFDINGBATS", font.fontID);
            assertFalse(font.fontID.contains("\u0130"), font.fontID);
        } finally {
            java.util.Locale.setDefault(was);
        }
    }

    // A PDF of a stream of the 'z's of ASCII85, after FlateDecode.
    private static byte[] pdfOfASCII85Zs(int zs) throws Exception {
        java.io.ByteArrayOutputStream pdf = new java.io.ByteArrayOutputStream();
        java.nio.charset.Charset latin1 = java.nio.charset.StandardCharsets.ISO_8859_1;
        pdf.write("%PDF-1.5\n".getBytes(latin1));
        pdf.write("1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".getBytes(latin1));
        pdf.write("2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n".getBytes(latin1));
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < zs; i++) {
            text.append('z');
        }
        text.append("~>");
        byte[] stream = deflate(text.toString().getBytes(latin1));
        pdf.write(("4 0 obj\n<< /Length " + stream.length +
                " /Filter [/FlateDecode /ASCII85Decode] >>\nstream\n").getBytes(latin1));
        pdf.write(stream);
        pdf.write("\nendstream\nendobj\n".getBytes(latin1));
        pdf.write("trailer\n<< /Root 1 0 R /Size 5 >>\n%%EOF\n".getBytes(latin1));
        return pdf.toByteArray();
    }

    // The output of ASCII85Decode is taken from the budget, as the other
    // filters' is: a stream of 'z's after FlateDecode decodes to four bytes
    // for each, past the budget (review of 11 October 2026, #32).
    @Test
    void theOutputOfASCII85IsChargedToTheBudget() throws Exception {
        int was = PDFobj.MAX_DECODED_TOTAL;
        PDFobj.MAX_DECODED_TOTAL = 5000;
        try {
            // 500 'z's, 502 bytes deflated and 2000 decoded, within it
            List<PDFobj> objects = TestSupport.newPDF().read(
                    new java.io.ByteArrayInputStream(pdfOfASCII85Zs(500)));
            byte[] data = objectOfNumber(objects, 4).getData();
            assertNotNull(data, "500 z's decode to nothing");
            assertEquals(2000, data.length);
            // 2000, 8000 bytes, past it
            objects = TestSupport.newPDF().read(new java.io.ByteArrayInputStream(pdfOfASCII85Zs(2000)));
            assertNull(objectOfNumber(objects, 4).getData(), "2000 z's past the budget decode");
        } finally {
            PDFobj.MAX_DECODED_TOTAL = was;
        }
    }

    // addObjects writes every object and reference at generation 0, as the
    // cross-reference table has them: a PDF whose objects had generation 1
    // lost its pages (review of 11 October 2026, #4).
    @Test
    void addObjectsWritesTheGenerationsAsZero() throws Exception {
        String[] objects = {
            "<< /Type /Catalog /Pages 2 1 R >>",
            "<< /Type /Pages /Kids [3 1 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 1 R /MediaBox [0 0 612 792] >>",
        };
        StringBuilder sb = new StringBuilder("%PDF-1.4\n");
        int[] offsets = new int[objects.length];
        for (int i = 0; i < objects.length; i++) {
            offsets[i] = sb.length();
            sb.append(i + 1).append(" 1 obj\n").append(objects[i]).append("\nendobj\n");
        }
        int xref = sb.length();
        sb.append("xref\n0 4\n0000000000 65535 f \n");
        for (int offset : offsets) {
            sb.append(String.format(Locale.ROOT, "%010d 00001 n \n", offset));
        }
        sb.append("trailer\n<< /Root 1 1 R /Size 4 >>\nstartxref\n").append(xref).append("\n%%EOF\n");
        List<PDFobj> read = TestSupport.read(sb.toString().getBytes(StandardCharsets.ISO_8859_1));
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.addObjects(read);
        pdf.complete();
        String written = new String(bos.toByteArray(), StandardCharsets.ISO_8859_1);
        assertFalse(written.contains(" 1 R") || written.contains(" 1 obj"),
                "a generation of 1 is written: " + written);
        assertEquals(1, new PDF().getPageObjects(TestSupport.read(bos.toByteArray())).size());
    }

    // A page that /Kids lists again has its resources added once, and a name
    // is found in what was added without a look through it: one page listed
    // 2,000 times over 2,000 fonts took two minutes (review of 11 October
    // 2026, #35).
    @Test
    void addResourceObjectsAddsARepeatedPageOnce() throws Exception {
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(new String[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 3 0 R 3 0 R] /Count 3 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R /F2 5 0 R >> >> >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>",
        }));
        PDF pdf = new PDF(new ByteArrayOutputStream());
        pdf.addResourceObjects(objects);
        Field fonts = PDF.class.getDeclaredField("importedFonts");
        fonts.setAccessible(true);
        List<?> importedFonts = (List<?>) fonts.get(pdf);
        StringBuilder joined = new StringBuilder();
        for (Object token : importedFonts) {
            joined.append(joined.length() == 0 ? "" : " ").append(token);
        }
        assertEquals("/F1 4 0 R /F2 5 0 R", joined.toString());
        Field names = PDF.class.getDeclaredField("importedFontNames");
        names.setAccessible(true);
        assertEquals(4, ((Map<?, ?>) names.get(pdf)).get("/F2"), "where /F2 is in the fonts");
    }

    // Returns the objects of a PDF of one page of n fonts that /Kids lists n
    // times, under a node of the /MediaBox.
    static String[] repeatedPage(int n) {
        StringBuilder fonts = new StringBuilder();
        StringBuilder kids = new StringBuilder();
        for (int i = 0; i < n; i++) {
            fonts.append(i == 0 ? "" : " ").append("/F").append(i).append(" 4 0 R");
            kids.append(i == 0 ? "" : " ").append("3 0 R");
        }
        return new String[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [" + kids + "] /Count " + n + " /MediaBox [0 0 612 792] >>",
            "<< /Type /Page /Parent 2 0 R /Resources << /Font << " + fonts + " >> >> >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        };
    }

    // A page that /Kids lists again is returned again, but has its entries
    // added once: one page of 2,000 fonts listed 2,000 times copied the page
    // at each, 3.7 GB in Go for a file of 37 KB (review of 12 October 2026,
    // R5).
    @Test
    void aRepeatedPageHasItsEntriesAddedOnce() throws Exception {
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(repeatedPage(2000)));
        java.lang.management.ThreadMXBean bean = java.lang.management.ManagementFactory.getThreadMXBean();
        com.sun.management.ThreadMXBean threads = null;
        if (bean instanceof com.sun.management.ThreadMXBean
                && ((com.sun.management.ThreadMXBean) bean).isThreadAllocatedMemorySupported()) {
            threads = (com.sun.management.ThreadMXBean) bean;
            threads.setThreadAllocatedMemoryEnabled(true);
        }
        long id = Thread.currentThread().getId();
        long before = (threads != null) ? threads.getThreadAllocatedBytes(id) : 0;
        List<PDFobj> pages = new PDF().getPageObjects(objects);
        new PDF(new ByteArrayOutputStream()).merge(objects);
        long after = (threads != null) ? threads.getThreadAllocatedBytes(id) : 0;
        assertEquals(2000, pages.size());
        assertTrue(pages.get(0) == pages.get(1999));
        assertEquals("[ 0 0 612 792 ]", pages.get(0).getValue("/MediaBox"));
        assertTrue(after - before <= 64 << 20, ((after - before) >> 20) + " MB allocated");
    }

    // Returns the objects of a PDF of n pages under a node of a /CropBox of
    // 20,000 numbers.
    static String[] hugeInheritedBox(int n) {
        StringBuilder kids = new StringBuilder();
        for (int i = 0; i < n; i++) {
            kids.append(i == 0 ? "" : " ").append(3 + i).append(" 0 R");
        }
        StringBuilder box = new StringBuilder();
        for (int i = 0; i < 20000; i++) {
            box.append(" 1");
        }
        String[] objects = new String[2 + n];
        objects[0] = "<< /Type /Catalog /Pages 2 0 R >>";
        objects[1] = "<< /Type /Pages /Kids [" + kids + "] /Count " + n
                + " /MediaBox [0 0 612 792] /CropBox [" + box + "] >>";
        for (int i = 0; i < n; i++) {
            objects[2 + i] = "<< /Type /Page /Parent 2 0 R >>";
        }
        return objects;
    }

    // An inherited value too large for what it is, as a /CropBox of 20,000
    // numbers, is not inherited: 1,000 pages under it, a PDF of 117 KB, took
    // 6.2 GB in Go (review of 12 October 2026, R4).
    @Test
    void anInheritedValueTooLargeForWhatItIsIsNotInherited() throws Exception {
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(hugeInheritedBox(1000)));
        java.lang.management.ThreadMXBean bean = java.lang.management.ManagementFactory.getThreadMXBean();
        com.sun.management.ThreadMXBean threads = null;
        if (bean instanceof com.sun.management.ThreadMXBean
                && ((com.sun.management.ThreadMXBean) bean).isThreadAllocatedMemorySupported()) {
            threads = (com.sun.management.ThreadMXBean) bean;
            threads.setThreadAllocatedMemoryEnabled(true);
        }
        long id = Thread.currentThread().getId();
        long before = (threads != null) ? threads.getThreadAllocatedBytes(id) : 0;
        List<PDFobj> pages = new PDF().getPageObjects(objects);
        new PDF(new ByteArrayOutputStream()).merge(objects);
        long after = (threads != null) ? threads.getThreadAllocatedBytes(id) : 0;
        assertEquals(1000, pages.size());
        assertEquals("[ 0 0 612 792 ]", pages.get(0).getValue("/MediaBox"));
        assertEquals("", pages.get(0).getValue("/CropBox"));
        assertTrue(after - before <= 64 << 20, ((after - before) >> 20) + " MB allocated");
    }

    // Returns the objects of a PDF of n pages that share one /Resources of n
    // fonts: an object of its own, or a dictionary in their node.
    static String[] sharedResources(int n, boolean inNode) {
        StringBuilder fonts = new StringBuilder();
        StringBuilder kids = new StringBuilder();
        for (int i = 0; i < n; i++) {
            fonts.append(i == 0 ? "" : " ").append("/F").append(i).append(" 4 0 R");
            kids.append(i == 0 ? "" : " ").append(5 + i).append(" 0 R");
        }
        String resources = "<< /Font << " + fonts + " >> >>";
        String node = "<< /Type /Pages /Kids [" + kids + "] /Count " + n + " >>";
        String page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources 3 0 R >>";
        if (inNode) {
            node = "<< /Type /Pages /Kids [" + kids + "] /Count " + n + " /Resources " + resources + " >>";
            page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>";
        }
        String[] objects = new String[4 + n];
        objects[0] = "<< /Type /Catalog /Pages 2 0 R >>";
        objects[1] = node;
        objects[2] = resources;
        objects[3] = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";
        Arrays.fill(objects, 4, 4 + n, page);
        return objects;
    }

    // Pages that share their resources, as an object of their own or from
    // their node, have them added once: 4,000 pages of one resources object of
    // 4,000 fonts allocated 4.8 GB in Go (review of 12 October 2026, R8).
    @Test
    void sharedResourcesAreAddedOnce() throws Exception {
        java.lang.management.ThreadMXBean bean = java.lang.management.ManagementFactory.getThreadMXBean();
        com.sun.management.ThreadMXBean threads = null;
        if (bean instanceof com.sun.management.ThreadMXBean
                && ((com.sun.management.ThreadMXBean) bean).isThreadAllocatedMemorySupported()) {
            threads = (com.sun.management.ThreadMXBean) bean;
            threads.setThreadAllocatedMemoryEnabled(true);
        }
        long id = Thread.currentThread().getId();
        Field fonts = PDF.class.getDeclaredField("importedFonts");
        fonts.setAccessible(true);
        for (boolean inNode : new boolean[] {false, true}) {
            List<PDFobj> objects = TestSupport.read(pdfWithObjects(sharedResources(2000, inNode)));
            PDF pdf = new PDF(new ByteArrayOutputStream());
            long before = (threads != null) ? threads.getThreadAllocatedBytes(id) : 0;
            pdf.addResourceObjects(objects);
            long after = (threads != null) ? threads.getThreadAllocatedBytes(id) : 0;
            assertEquals(4 * 2000, ((List<?>) fonts.get(pdf)).size(), "in the node " + inNode);
            assertTrue(after - before <= 64 << 20,
                    "in the node " + inNode + ": " + ((after - before) >> 20) + " MB allocated");
        }
    }

    // The creation date is worked out by hand, as new PDF() took 37 ms of the
    // first PDF of a JVM with SimpleDateFormat: it gives what SimpleDateFormat
    // gives, at the edges of the days, the months, the leap years and the
    // centuries, and at times all over four centuries.
    @Test
    void theCreationDateIsThatOfSimpleDateFormat() {
        java.text.SimpleDateFormat format = new java.text.SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss", Locale.US);
        format.setTimeZone(java.util.TimeZone.getTimeZone("UTC"));
        long[] edges = {0L, 86399999L, 86400000L, 951782400000L, 951868799000L, 4107542400000L,
                4107456000000L, 1767225599999L, 1767225600000L, 253402300799000L};
        java.util.Random random = new java.util.Random(15);
        for (int i = 0; i < 10000 + edges.length; i++) {
            long millis = i < edges.length ? edges[i] : (long) (random.nextDouble() * 13600000000000L);
            assertEquals(format.format(new java.util.Date(millis)), PDF.utcDate(millis), "at " + millis);
        }
    }

    // A year below 1000 is in four digits, as Go writes it (review of
    // 17 October 2026)
    @Test
    void aYearBelow1000IsInFourDigits() {
        assertEquals("0999-01-01T00:00:00", PDF.utcDate(-30641760000000L));
        assertEquals("0005-01-01T00:00:00", PDF.utcDate(-62009366400000L));
        assertEquals("0001-01-01T00:00:00", PDF.utcDate(-62135596800000L));
    }

    // A PDF that cannot be completed leaves the stream open when it is to be
    // left open, and closes it when not (review of 17 October 2026)
    @Test
    void aPDFThatFailsLeavesTheStreamAsAsked() throws Exception {
        for (boolean closeStream : new boolean[] {false, true}) {
            final boolean[] closed = {false};
            ByteArrayOutputStream bos = new ByteArrayOutputStream() {
                @Override
                public void close() throws IOException {
                    closed[0] = true;
                    super.close();
                }
            };
            final PDF pdf = new PDF(bos, Compliance.PDF_UA_1);   // with no title
            new Page(pdf, Letter.PORTRAIT);
            org.junit.jupiter.api.Assertions.assertThrows(IllegalStateException.class,
                    () -> pdf.complete(closeStream));
            assertEquals(closeStream, closed[0], "closeStream " + closeStream);
        }
    }

    // A filled-in form that is drawn on keeps its fields: the catalog of the
    // document carries over the /AcroForm of the one that was read, which a
    // viewer needs to show the values (Stefan Ostermann's fork of PDFjet, 19
    // October 2026). Without one, there is none.
    @Test
    void aFormThatIsDrawnOnKeepsItsFields() throws Exception {
        String[] form = {
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /NeedAppearances true >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots [4 0 R] /Resources << >> /Contents 5 0 R >>",
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Alice) /Rect [20 100 200 130] /P 3 0 R >>",
        };
        String[] byReference = form.clone();
        byReference[0] = "<< /Type /Catalog /Pages 2 0 R /AcroForm 6 0 R >>";
        String[] noForm = form.clone();
        noForm[0] = "<< /Type /Catalog /Pages 2 0 R >>";
        // References of another generation take 0, as every object's (review of
        // 20 October 2026)
        String[] generationOne = form.clone();
        generationOne[0] = "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 1 R] /NeedAppearances true >> >>";
        String[] referenceOne = form.clone();
        referenceOne[0] = "<< /Type /Catalog /Pages 2 0 R /AcroForm 6 1 R >>";
        String[][] cases = {form, byReference, noForm, generationOne, referenceOne};
        String[] expected = {"/AcroForm << /Fields [ 4 0 R ] /NeedAppearances true >>\n", "/AcroForm 6 0 R\n", null,
                "/AcroForm << /Fields [ 4 0 R ] /NeedAppearances true >>\n", "/AcroForm 6 0 R\n"};
        for (int c = 0; c < cases.length; c++) {
            List<PDFobj> objects = TestSupport.read(TestSupport.minimalPDF(cases[c], "BT ET"));
            PDFobj page = new PDF().getPageObjects(objects).get(0);
            page.addContent("0 0 m 10 10 l S\n".getBytes(StandardCharsets.US_ASCII), objects);
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            PDF pdf = new PDF(bos);
            pdf.addObjects(objects);
            pdf.complete();
            String out = new String(bos.toByteArray(), StandardCharsets.ISO_8859_1);
            Matcher root = Pattern.compile("/Root (\\d+) 0 R").matcher(out);
            assertTrue(root.find(), out);
            int start = out.indexOf("\n" + root.group(1) + " 0 obj\n") + 1;
            String catalog = out.substring(start, out.indexOf("endobj", start));
            if (expected[c] == null) {
                assertFalse(catalog.contains("/AcroForm"), catalog);
            } else {
                assertTrue(catalog.contains(expected[c]), catalog);
            }
        }
    }
}
