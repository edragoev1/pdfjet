/*
 * MergeTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.pdfjet.encryption.Passwords;
import com.pdfjet.encryption.Permissions;
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import org.junit.jupiter.api.Test;

/** Merging the pages of documents that were read. */
class MergeTest {
    // Returns a document with one page for each text, drawn with Helvetica.
    private static byte[] document(String... texts) throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Font font = TestSupport.helvetica(pdf);
        for (String text : texts) {
            Page page = new Page(pdf, Letter.PORTRAIT);
            new TextLine(font, text).setLocation(50f, 50f).drawOn(page);
        }
        pdf.complete();
        return bos.toByteArray();
    }

    // Returns the decoded content of each page, in the order of the pages.
    private static List<String> pageContents(List<PDFobj> objects) {
        List<String> contents = new ArrayList<String>();
        for (PDFobj page : new PDF().getPageObjects(objects)) {
            contents.add(TestSupport.latin1(page.getContentObject(objects).getData()));
        }
        return contents;
    }

    // Checks that every reference of the document is to an object it has.
    private static void assertReferencesResolve(List<PDFobj> objects) {
        for (PDFobj obj : objects) {
            List<String> dict = obj.dict;
            for (int i = 0; i + 2 < dict.size(); i++) {
                if (dict.get(i + 2).equals("R") && dict.get(i).matches("\\d+") && dict.get(i + 1).matches("\\d+")) {
                    int number = Integer.parseInt(dict.get(i));
                    assertTrue(number >= 1 && number <= objects.size() && !objects.get(number - 1).dict.isEmpty(),
                            "object " + obj.number + " refers to the missing object " + number);
                }
            }
        }
    }

    @Test
    void mergesDocumentsInTheirOrder() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.merge(TestSupport.read(document("A1", "A2")));
        pdf.merge(TestSupport.read(document("B1")));
        pdf.complete();
        List<PDFobj> objects = TestSupport.read(bos.toByteArray());
        List<String> contents = pageContents(objects);
        assertEquals(3, contents.size());
        assertTrue(contents.get(0).contains(TestSupport.hex("A1")), contents.get(0));
        assertTrue(contents.get(1).contains(TestSupport.hex("A2")), contents.get(1));
        assertTrue(contents.get(2).contains(TestSupport.hex("B1")), contents.get(2));
        assertReferencesResolve(objects);
    }

    @Test
    void drawnPagesKeepTheirPlace() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Font font = TestSupport.helvetica(pdf);
        new TextLine(font, "G1").setLocation(50f, 50f).drawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.merge(TestSupport.read(document("B1")));
        new TextLine(font, "G2").setLocation(50f, 50f).drawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.complete();
        List<PDFobj> objects = TestSupport.read(bos.toByteArray());
        List<String> contents = pageContents(objects);
        assertEquals(3, contents.size());
        assertTrue(contents.get(0).contains(TestSupport.hex("G1")), contents.get(0));
        assertTrue(contents.get(1).contains(TestSupport.hex("B1")), contents.get(1));
        assertTrue(contents.get(2).contains(TestSupport.hex("G2")), contents.get(2));
        assertReferencesResolve(objects);
    }

    @Test
    void aPageOfSeveralContentStreamsHasAllOfThem() throws Exception {
        String first = "BT /F1 24 Tf 20 300 Td (First) Tj ET";
        String second = "BT /F1 24 Tf 20 200 Td (Second) Tj ET";
        String source = "%PDF-1.4\n"
                + "1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n"
                + "2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] >> endobj\n"
                + "3 0 obj << /Type /Page /Parent 2 0 R /Contents [5 0 R 6 0 R]"
                + " /Resources << /Font << /F1 4 0 R >> >> >> endobj\n"
                + "4 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj\n"
                + "5 0 obj << /Length " + first.length() + " >>\nstream\n" + first + "\nendstream\nendobj\n"
                + "6 0 obj << /Length " + second.length() + " >>\nstream\n" + second + "\nendstream\nendobj\n"
                + "trailer << /Root 1 0 R >>\n%%EOF\n";
        List<PDFobj> objects = TestSupport.read(source.getBytes(StandardCharsets.ISO_8859_1));
        String read = pageContents(objects).get(0);
        assertTrue(read.contains("(First) Tj") && read.contains("(Second) Tj"), read);

        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.merge(objects);
        pdf.complete();
        String merged = pageContents(TestSupport.read(bos.toByteArray())).get(0);
        assertTrue(merged.contains("(First) Tj") && merged.contains("(Second) Tj"), merged);
    }

    @Test
    void aMergedPageInheritsFromThePageTree() throws Exception {
        String content = "BT /F1 24 Tf 20 300 Td (Inherited) Tj ET";
        String source = "%PDF-1.4\n"
                + "1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n"
                + "2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] /Rotate 90"
                + " /Resources << /Font << /F1 4 0 R >> >> >> endobj\n"
                + "3 0 obj << /Type /Page /Parent 2 0 R /Contents 5 0 R >> endobj\n"
                + "4 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj\n"
                + "5 0 obj << /Length " + content.length() + " >>\nstream\n" + content + "\nendstream\nendobj\n"
                + "trailer << /Root 1 0 R >>\n%%EOF\n";
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.merge(TestSupport.read(source.getBytes(StandardCharsets.ISO_8859_1)));
        pdf.complete();

        List<PDFobj> objects = TestSupport.read(bos.toByteArray());
        PDFobj page = new PDF().getPageObjects(objects).get(0);
        assertEquals(300f, page.getPageSize().getWidth(), 0f);
        assertEquals(400f, page.getPageSize().getHeight(), 0f);
        assertEquals("90", page.getValue("/Rotate"));
        assertTrue(page.dict.contains("/F1"), page.dict.toString());
        int parent = page.getObjectNumbers("/Parent").get(0);
        assertEquals("/Pages", objects.get(parent - 1).getValue("/Type"));
        assertTrue(pageContents(objects).get(0).contains("(Inherited) Tj"));
        assertReferencesResolve(objects);
    }

    @Test
    void aReferenceWhoseNumberHasLeadingZerosIsMerged() throws Exception {
        // "0000000003 0 R", as pdf.js tests it in issue10491: a number of ten
        // digits was not a reference, so the /Parent of the page left "0 R"
        // behind, which MuPDF cannot read, and the page lost its contents.
        String content = "BT /F1 24 Tf 20 300 Td (Zeros) Tj ET";
        String source = "%PDF-1.4\n"
                + "0000000001 0 obj << /Type /Catalog /Pages 0000000002 0 R >> endobj\n"
                + "0000000002 0 obj << /Type /Pages /Kids [0000000003 0 R] /Count 1 >> endobj\n"
                + "0000000003 0 obj << /Type /Page /Parent 0000000002 0 R /MediaBox [0 0 300 400]"
                + " /Resources << /Font << /F1 0000000004 0 R >> >> /Contents 0000000005 0 R >> endobj\n"
                + "0000000004 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj\n"
                + "0000000005 0 obj << /Length " + content.length() + " >>\nstream\n" + content
                + "\nendstream\nendobj\n"
                + "trailer << /Root 0000000001 0 R >>\n%%EOF\n";
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.merge(TestSupport.read(source.getBytes(StandardCharsets.ISO_8859_1)));
        pdf.complete();

        List<PDFobj> objects = TestSupport.read(bos.toByteArray());
        PDFobj page = new PDF().getPageObjects(objects).get(0);
        assertEquals("[/Type, /Page, /MediaBox]", PDF.valueOf(page).subList(1, 4).toString());
        assertEquals(300f, page.getPageSize().getWidth(), 0f);
        assertTrue(pageContents(objects).get(0).contains("(Zeros) Tj"));
        assertReferencesResolve(objects);
    }

    @Test
    void linksPointAtTheMergedPages() throws Exception {
        ByteArrayOutputStream source = new ByteArrayOutputStream();
        PDF pdf1 = new PDF(source);
        Font font1 = TestSupport.helvetica(pdf1);
        Page page1 = new Page(pdf1, Letter.PORTRAIT);
        new TextLine(font1, "Go").setGoToAction("there").setLocation(50f, 50f).drawOn(page1);
        Page page2 = new Page(pdf1, Letter.PORTRAIT);
        page2.addDestination("there", 30f, 100f);
        pdf1.complete();

        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        new TextLine(TestSupport.helvetica(pdf), "Cover").setLocation(50f, 50f).drawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.merge(TestSupport.read(source.toByteArray()));
        pdf.complete();

        List<PDFobj> objects = TestSupport.read(bos.toByteArray());
        List<PDFobj> pages = new PDF().getPageObjects(objects);
        assertEquals(3, pages.size());
        PDFobj link = null;
        for (PDFobj obj : objects) {
            if (obj.getValue("/Subtype").equals("/Link")) {
                link = obj;
            }
        }
        assertNotNull(link);
        // The link on the second page points at the third page and is listed by the second.
        int dest = link.dict.indexOf("/Dest");
        assertEquals("[", link.dict.get(dest + 1));
        assertEquals(String.valueOf(pages.get(2).number), link.dict.get(dest + 2));
        assertEquals("R", link.dict.get(dest + 4));
        assertTrue(pages.get(1).getObjectNumbers("/Annots").contains(link.number));
        assertReferencesResolve(objects);
    }

    @Test
    void mergesTheListedPagesInTheirOrder() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.merge(TestSupport.read(document("A1", "A2", "A3")), 3, 1);
        pdf.complete();
        List<PDFobj> objects = TestSupport.read(bos.toByteArray());
        List<String> contents = pageContents(objects);
        assertEquals(2, contents.size());
        assertTrue(contents.get(0).contains(TestSupport.hex("A3")), contents.get(0));
        assertTrue(contents.get(1).contains(TestSupport.hex("A1")), contents.get(1));
        assertReferencesResolve(objects);
    }

    @Test
    void splitsADocumentIntoOnePDFPerPage() throws Exception {
        List<PDFobj> source = TestSupport.read(document("A1", "A2", "A3"));
        for (int i = 1; i <= 3; i++) {
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            PDF part = new PDF(bos);
            part.merge(source, i);
            part.complete();
            List<PDFobj> objects = TestSupport.read(bos.toByteArray());
            List<String> contents = pageContents(objects);
            assertEquals(1, contents.size());
            assertTrue(contents.get(0).contains(TestSupport.hex("A" + i)), contents.get(0));
            assertReferencesResolve(objects);
        }
    }

    @Test
    void aLinkToAPageThatIsNotMergedLeadsNowhere() throws Exception {
        ByteArrayOutputStream source = new ByteArrayOutputStream();
        PDF pdf1 = new PDF(source);
        Page page1 = new Page(pdf1, Letter.PORTRAIT);
        new TextLine(TestSupport.helvetica(pdf1), "Go").setGoToAction("there").setLocation(50f, 50f).drawOn(page1);
        Page page2 = new Page(pdf1, Letter.PORTRAIT);
        page2.addDestination("there", 30f, 100f);
        pdf1.complete();

        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.merge(TestSupport.read(source.toByteArray()), 1);
        pdf.complete();

        List<PDFobj> objects = TestSupport.read(bos.toByteArray());
        assertEquals(1, new PDF().getPageObjects(objects).size());
        PDFobj link = null;
        for (PDFobj obj : objects) {
            if (obj.getValue("/Subtype").equals("/Link")) {
                link = obj;
            }
        }
        assertNotNull(link);
        int dest = link.dict.indexOf("/Dest");
        assertEquals("[", link.dict.get(dest + 1));
        assertEquals("null", link.dict.get(dest + 2));
        assertReferencesResolve(objects);
    }

    @Test
    void anEncryptedDocumentMergesThePagesEncrypted() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.setEncryption(new Encryption(pdf, new Passwords(), new Permissions()));
        pdf.merge(TestSupport.read(document("Secret A", "Secret B")));
        pdf.complete();
        byte[] bytes = bos.toByteArray();
        assertTrue(TestSupport.latin1(bytes).contains("/Encrypt "));
        List<PDFobj> objects = TestSupport.read(bytes, "");
        List<String> contents = pageContents(objects);
        assertEquals(2, contents.size());
        assertTrue(contents.get(0).contains(TestSupport.hex("Secret A")), contents.get(0));
        assertTrue(contents.get(1).contains(TestSupport.hex("Secret B")), contents.get(1));
        assertReferencesResolve(objects);
    }

    @Test
    void anEncryptedDocumentIsMergedDecrypted() throws Exception {
        ByteArrayOutputStream source = new ByteArrayOutputStream();
        PDF pdf1 = new PDF(source);
        pdf1.setEncryption(new Encryption(pdf1, new Passwords(), new Permissions()));
        new TextLine(TestSupport.helvetica(pdf1), "Plain").setLocation(50f, 50f).drawOn(new Page(pdf1,
                Letter.PORTRAIT));
        pdf1.complete();

        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.merge(TestSupport.read(source.toByteArray(), ""));
        pdf.complete();
        byte[] bytes = bos.toByteArray();
        assertFalse(TestSupport.latin1(bytes).contains("/Encrypt "));
        List<PDFobj> objects = TestSupport.read(bytes);
        assertTrue(pageContents(objects).get(0).contains(TestSupport.hex("Plain")));
        assertReferencesResolve(objects);
    }

    @Test
    void mergesTheTestDocuments() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        for (String name : new String[] {"scanned-linearized.pdf", "sample-document.pdf", "PDFjetLogo.pdf"}) {
            pdf.merge(new PDF().read(TestSupport.open("resources/data/testPDFs/" + name)));
        }
        pdf.complete();
        List<PDFobj> objects = TestSupport.read(bos.toByteArray());
        List<PDFobj> pages = new PDF().getPageObjects(objects);
        assertEquals(8, pages.size());
        for (PDFobj page : pages) {
            assertNotNull(page.getContentObject(objects).getData());
        }
        assertReferencesResolve(objects);
    }

    @Test
    void mergeIsRefusedWhereItWouldBreakTheDocument() throws Exception {
        final List<PDFobj> objects = TestSupport.read(document("A"));

        final PDF ua = new PDF(new ByteArrayOutputStream(), Compliance.PDF_UA_1).setTitle("Test");
        assertEquals("Pages of an existing PDF cannot be merged into a PDF/UA or PDF/A document.",
                assertThrows(IllegalStateException.class, () -> ua.merge(objects)).getMessage());

        final PDF completed = new PDF(new ByteArrayOutputStream());
        new Page(completed, Letter.PORTRAIT);
        completed.complete();
        assertEquals("The PDF was already completed.",
                assertThrows(IllegalStateException.class, () -> completed.merge(objects)).getMessage());

        final PDF rewritten = new PDF(new ByteArrayOutputStream());
        rewritten.addObjects(TestSupport.read(document("B")));
        assertEquals("merge and addObjects cannot be used on the same PDF.",
                assertThrows(IllegalStateException.class, () -> rewritten.merge(objects)).getMessage());

        final PDF merged = new PDF(new ByteArrayOutputStream());
        merged.merge(objects);
        assertEquals("merge and addObjects cannot be used on the same PDF.",
                assertThrows(IllegalStateException.class,
                        () -> merged.addObjects(TestSupport.read(document("C")))).getMessage());

        final PDF empty = new PDF(new ByteArrayOutputStream());
        assertEquals("The objects have no root /Pages object.",
                assertThrows(IllegalArgumentException.class,
                        () -> empty.merge(new ArrayList<PDFobj>())).getMessage());

        final PDF split = new PDF(new ByteArrayOutputStream());
        assertEquals("The document has no page 0.",
                assertThrows(IllegalArgumentException.class, () -> split.merge(objects, 0)).getMessage());
        assertEquals("The document has no page 2.",
                assertThrows(IllegalArgumentException.class, () -> split.merge(objects, 2)).getMessage());
        assertEquals("Page 1 is listed twice.",
                assertThrows(IllegalArgumentException.class, () -> split.merge(objects, 1, 1)).getMessage());
    }

    @Test
    void aFontAddedToTheObjectsIsWritten() throws Exception {
        // A font added to the objects of a PDF, and drawn on one of their pages,
        // was left empty when the objects were merged rather than added (the
        // review of 9 October 2026), and its text was lost.
        List<PDFobj> objects = TestSupport.read(document("Existing"));
        Font font;
        try (java.io.InputStream in = TestSupport.open("tests/fonts/IBMPlexSans-Regular.ttf")) {
            font = new Font(objects, in);
        }
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Page page = new Page(pdf, pdf.getPageObjects(objects).get(0));
        page.addResource(font, objects);
        new TextLine(font, "Hello").setLocation(72f, 72f).drawOn(page);
        page.complete(objects);
        pdf.merge(objects);
        pdf.complete();
        List<PDFobj> merged = TestSupport.read(bos.toByteArray());
        assertNotNull(TestSupport.findObject(merged, "/Length1"), "no font program");
        boolean found = false;
        for (PDFobj obj : merged) {
            if ("/Type0".equals(obj.getValue("/Subtype")) && obj.getValue("/BaseFont").endsWith("+IBMPlexSans")) {
                found = true;
            }
        }
        assertTrue(found, "no Type0 font of a subset of IBM Plex Sans");
    }

    // Returns a PDF of the objects, numbered from 1, with a table of them.
    private static byte[] pdfWithObjects(List<String> objects) {
        StringBuilder sb = new StringBuilder("%PDF-1.4\n");
        int[] offsets = new int[objects.size()];
        for (int i = 0; i < objects.size(); i++) {
            offsets[i] = sb.length();
            sb.append(i + 1).append(" 0 obj\n").append(objects.get(i)).append("\nendobj\n");
        }
        int xref = sb.length();
        sb.append("xref\n0 ").append(objects.size() + 1).append("\n0000000000 65535 f \n");
        for (int offset : offsets) {
            sb.append(String.format(Locale.ROOT, "%010d 00000 n \n", offset));
        }
        sb.append("trailer\n<< /Size ").append(objects.size() + 1)
                .append(" /Root 1 0 R >>\nstartxref\n").append(xref).append("\n%%EOF\n");
        return sb.toString().getBytes(StandardCharsets.ISO_8859_1);
    }

    @Test
    void whatWasDrawnOnAPageThatWasReadIsMerged() throws Exception {
        // The content streams that Page.complete adds have no dictionary, and
        // merge took them for missing: /Contents [ null 3 0 R null ], and both
        // the drawing and the text of the page were lost (review of 30 October
        // 2026, B1).
        List<PDFobj> objects = TestSupport.read(document("Existing"));
        Font font;
        try (java.io.InputStream in = TestSupport.open("tests/fonts/IBMPlexSans-Regular.ttf")) {
            font = new Font(objects, in);
        }
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Page page = new Page(pdf, pdf.getPageObjects(objects).get(0));
        page.addResource(font, objects);
        page.drawString(font, null, 12f, "Hello", 72f, 72f);
        page.complete(objects);
        pdf.merge(objects);
        pdf.complete();
        List<PDFobj> merged = TestSupport.read(bos.toByteArray());
        PDFobj pageObj = pdf.getPageObjects(merged).get(0);
        assertFalse(pageObj.dict.contains("null"), pageObj.dict.toString());
        StringBuilder text = new StringBuilder();
        for (PDFobj obj : merged) {
            if (obj.stream != null) {
                text.append(new String(obj.getData(), StandardCharsets.ISO_8859_1));
            }
        }
        assertTrue(text.indexOf(TestSupport.hex("Existing")) != -1, "the text of the page is lost");
        assertTrue(text.indexOf("72 720 Td") != -1, "the drawing is lost");
    }

    // Returns a PDF of one page with the entries, a content stream as its object
    // 4, and the other objects after it.
    static byte[] onePagePDF(String entries, String... others) {
        List<String> objects = new ArrayList<String>();
        objects.add("<< /Type /Catalog /Pages 2 0 R >>");
        objects.add("<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
        objects.add("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R " + entries + " >>");
        objects.add("<< /Length 25 >>\nstream\n0 0 1 rg 10 10 50 50 re f\nendstream");
        objects.addAll(java.util.Arrays.asList(others));
        return PDFTest.pdfWithObjects(objects.toArray(new String[0]));
    }

    // Returns the value of the name in the dictionary of the resources of the
    // first page of the PDF, the tokens of the object it refers to when it is a
    // reference.
    static List<String> resource(byte[] buf, String category, String name) throws Exception {
        List<PDFobj> objects = TestSupport.read(buf);
        PDFobj page = new PDF(new ByteArrayOutputStream()).getPageObjects(objects).get(0);
        List<String> dict = page.getResourcesObject(objects).dict;
        int i = dict.indexOf(category);
        assertTrue(i != -1, "no " + category + " in " + dict);
        if (PDF.isReference(dict, i + 1)) {
            dict = objects.get(Integer.parseInt(dict.get(i + 1)) - 1).dict;
        } else {
            dict = dict.subList(i, dict.size());
        }
        i = dict.indexOf(name);
        assertTrue(i != -1, "no " + name + " in " + dict);
        if (PDF.isReference(dict, i + 1)) {
            return objects.get(Integer.parseInt(dict.get(i + 1)) - 1).dict;
        }
        return dict.subList(i + 1, dict.size());
    }

    @Test
    void aGraphicsStateOnAPageThatWasReadIsInItsResources() throws Exception {
        // The content named a /GS that the resources of the page did not have,
        // so the alpha was lost; the name has to be one the page does not use
        // (review of 30 October 2026, B2).
        for (boolean merge : new boolean[] {true, false}) {
            List<PDFobj> objects = TestSupport.read(
                    onePagePDF("/Resources << /ExtGState << /GS1 << /ca 0.1 >> >> >>"));
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            PDF pdf = new PDF(bos);
            Page page = new Page(pdf, pdf.getPageObjects(objects).get(0));
            GraphicsState state = new GraphicsState();
            state.setAlphaNonStroking(0.5f);
            page.setGraphicsState(state);
            page.fillRect(300f, 300f, 100f, 100f);
            page.complete(objects);
            if (merge) {
                pdf.merge(objects);
            } else {
                pdf.addObjects(objects);
            }
            pdf.complete();
            byte[] buf = bos.toByteArray();
            List<String> value = resource(buf, "/ExtGState", "/GS2");
            assertEquals("<<", value.get(0));
            assertEquals("/ca", value.get(3));
            assertEquals("0.5", value.get(4));
            assertEquals("0.1", resource(buf, "/ExtGState", "/GS1").get(2));
            boolean found = false;
            for (PDFobj obj : TestSupport.read(buf)) {
                found = found || (obj.stream != null
                        && new String(obj.getData(), StandardCharsets.ISO_8859_1).contains("/GS2 gs\n"));
            }
            assertTrue(found, "the content does not use /GS2");
        }
    }

    @Test
    void aStampAndOptionalContentOnAPageThatWasReadAreInItsResources() throws Exception {
        // The page has to name them past the names it holds (review of
        // 30 October 2026, B2); they are added to its objects, numbered first.
        List<PDFobj> objects = TestSupport.read(
                onePagePDF("/Resources << /XObject 5 0 R >>", "<< /Fm9 4 0 R >>"));
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Page page = new Page(pdf, pdf.getPageObjects(objects).get(0));
        Stamp stamp = new Stamp(pdf);
        stamp.setSize(100f, 100f);
        stamp.complete();
        stamp.setLocation(200f, 200f);
        stamp.drawOn(page);
        OptionalContentGroup group = new OptionalContentGroup(pdf, "Layer");
        group.add(new Rect(300f, 300f, 100f, 100f));
        group.drawOn(page);
        page.complete(objects);
        pdf.merge(objects);
        pdf.complete();
        byte[] buf = bos.toByteArray();
        assertTrue(resource(buf, "/XObject", "/Fm10").contains("/Form"));
        assertTrue(resource(buf, "/XObject", "/Fm9").contains("/Length"));
        assertTrue(resource(buf, "/Properties", "/OC10").contains("/OCG"));
    }

    // Returns a PDF of two pages with no content and no resources of their own.
    private static byte[] twoPagePDF() {
        return PDFTest.pdfWithObjects(new String[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"});
    }

    // Returns a completed stamp of a filled square.
    private static Stamp squareStamp(PDF pdf) throws Exception {
        Stamp stamp = new Stamp(pdf);
        stamp.setSize(50f, 50f);
        stamp.fillRect(0f, 0f, 50f, 50f);
        stamp.complete();
        stamp.setLocation(100f, 100f);
        return stamp;
    }

    // Adds the objects to the PDF, merged or as they are, completes it, checks
    // that every reference of what it wrote resolves, and returns what it wrote.
    private static List<PDFobj> addRead(PDF pdf, ByteArrayOutputStream bos, List<PDFobj> objects, boolean merge)
            throws Exception {
        if (merge) {
            pdf.merge(objects);
        } else {
            pdf.addObjects(objects);
        }
        pdf.complete();
        List<PDFobj> written = TestSupport.read(bos.toByteArray());
        for (PDFobj obj : written) {
            for (int i = 0; i + 2 < obj.dict.size(); i++) {
                if (PDF.isReference(obj.dict, i)) {
                    int number = Integer.parseInt(obj.dict.get(i));
                    assertTrue(number >= 1 && number <= written.size() && !written.get(number - 1).dict.isEmpty(),
                            "object " + obj.number + " refers to the missing object " + number);
                }
            }
        }
        return written;
    }

    // Returns the object number that the name of the category of the resources
    // of the page refers to, or 0.
    private static int pageResource(PDFobj page, List<PDFobj> objects, String category, String name) {
        List<String> dict = page.getResourcesObject(objects).dict;
        int i = dict.indexOf(category);
        if (i == -1) {
            return 0;
        }
        if (PDF.isReference(dict, i + 1)) {
            dict = objects.get(Integer.parseInt(dict.get(i + 1)) - 1).dict;
        }
        int j = dict.indexOf(name);
        if (j == -1 || !PDF.isReference(dict, j + 1)) {
            return 0;
        }
        return Integer.parseInt(dict.get(j + 1));
    }

    // Returns how many of the objects have the value for the key.
    private static int countType(List<PDFobj> objects, String key, String value) {
        int n = 0;
        for (PDFobj obj : objects) {
            if (value.equals(obj.getValue(key))) {
                n++;
            }
        }
        return n;
    }

    @Test
    void aStampOnPagesThatWereReadIsWrittenOnceAfterTheirObjects() throws Exception {
        // The stamp was written when it was completed, so the objects of the
        // PDF that was read, which keep their numbers, could no longer be
        // added: "object 1 is already taken".
        for (boolean merge : new boolean[] {false, true}) {
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            PDF pdf = new PDF(bos);
            Stamp stamp = squareStamp(pdf);
            List<PDFobj> objects = TestSupport.read(twoPagePDF());
            for (PDFobj pageObj : pdf.getPageObjects(objects)) {
                Page page = new Page(pdf, pageObj);
                stamp.drawOn(page);
                String content = TestSupport.content(page);
                assertTrue(content.contains("/Fm1 Do\n"), "merge " + merge + ": " + content);
                page.complete(objects);
            }
            assertEquals(1, countType(objects, "/Subtype", "/Form"), "merge " + merge);
            // The objects of a second read get a stamp of their own.
            List<PDFobj> again = TestSupport.read(twoPagePDF());
            Page page = new Page(pdf, pdf.getPageObjects(again).get(0));
            stamp.drawOn(page);
            page.complete(again);
            assertEquals(1, countType(again, "/Subtype", "/Form"), "merge " + merge);
            List<PDFobj> written = addRead(pdf, bos, objects, merge);
            List<PDFobj> pages = TestSupport.newPDF().getPageObjects(written);
            int first = pageResource(pages.get(0), written, "/XObject", "/Fm1");
            assertTrue(first != 0 && first == pageResource(pages.get(1), written, "/XObject", "/Fm1")
                    && "/Form".equals(written.get(first - 1).getValue("/Subtype")), "merge " + merge);
            assertEquals(1, countType(written, "/Subtype", "/Form"), "merge " + merge);
        }
    }

    @Test
    void aStampOnANewPageAndAPageThatWasReadIsDrawnOnBoth() throws Exception {
        // The objects of an existing PDF can be merged after pages of this
        // document; addObjects takes no pages of its own.
        for (boolean newFirst : new boolean[] {false, true}) {
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            PDF pdf = new PDF(bos);
            Stamp stamp = squareStamp(pdf);
            List<PDFobj> objects = TestSupport.read(onePagePDF("/Resources << >>"));
            if (newFirst) {
                stamp.drawOn(new Page(pdf, Letter.PORTRAIT));
            }
            Page page = new Page(pdf, pdf.getPageObjects(objects).get(0));
            stamp.drawOn(page);
            page.complete(objects);
            if (!newFirst) {
                stamp.drawOn(new Page(pdf, Letter.PORTRAIT));
            }
            List<PDFobj> written = addRead(pdf, bos, objects, true);
            List<PDFobj> pages = TestSupport.newPDF().getPageObjects(written);
            assertEquals(2, pages.size());
            for (PDFobj pageObj : pages) {
                StringBuilder content = new StringBuilder();
                List<String> dict = pageObj.dict;
                for (int j = dict.indexOf("/Contents") + 1; j < dict.size(); j += 3) {
                    if (dict.get(j).equals("[")) {
                        j -= 2;
                        continue;
                    }
                    if (!PDF.isReference(dict, j)) {
                        break;
                    }
                    content.append(TestSupport.latin1(written.get(Integer.parseInt(dict.get(j)) - 1).getData()));
                }
                java.util.regex.Matcher matcher = java.util.regex.Pattern.compile("/Fm\\d+").matcher(content);
                assertTrue(matcher.find(), "new first " + newFirst + ": " + content);
                String name = matcher.group();
                assertFalse(matcher.find(), "new first " + newFirst + ": " + content);
                int number = pageResource(pageObj, written, "/XObject", name);
                assertTrue(number != 0 && "/Form".equals(written.get(number - 1).getValue("/Subtype")),
                        "new first " + newFirst + ": " + name + " is " + number);
            }
        }
    }

    // Returns the catalog of the objects, the last, its tokens joined: the one
    // of the PDF that was read is among the objects addObjects writes.
    private static String catalog(List<PDFobj> written) {
        String catalog = "";
        for (PDFobj obj : written) {
            if ("/Catalog".equals(obj.getValue("/Type"))) {
                catalog = String.join(" ", obj.dict);
            }
        }
        return catalog;
    }

    @Test
    void aLayerOnAPageThatWasReadIsInItsObjectsAndTheOCProperties() throws Exception {
        // The group was written when it was first drawn, so the objects of the
        // PDF that was read could no longer be added.
        for (boolean merge : new boolean[] {false, true}) {
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            PDF pdf = new PDF(bos);
            OptionalContentGroup group = new OptionalContentGroup(pdf, "Layer");
            group.add(new Rect(300f, 300f, 100f, 100f));
            List<PDFobj> objects = TestSupport.read(twoPagePDF());
            for (PDFobj pageObj : pdf.getPageObjects(objects)) {
                Page page = new Page(pdf, pageObj);
                group.drawOn(page);
                String content = TestSupport.content(page);
                assertTrue(content.contains("/OC /OC1 BDC\n"), "merge " + merge + ": " + content);
                page.complete(objects);
            }
            List<PDFobj> written = addRead(pdf, bos, objects, merge);
            assertEquals(1, countType(written, "/Type", "/OCG"), "merge " + merge);
            String catalog = catalog(written);
            for (PDFobj pageObj : TestSupport.newPDF().getPageObjects(written)) {
                int number = pageResource(pageObj, written, "/Properties", "/OC1");
                String ref = " " + number + " 0 R";
                assertTrue(number != 0 && "/OCG".equals(written.get(number - 1).getValue("/Type"))
                        && catalog.contains("/OCGs [" + ref + " ]") && catalog.contains("/Order [" + ref),
                        "merge " + merge + ": /OC1 is " + number + ", catalog " + catalog);
            }
        }
    }

    @Test
    void aLayerOnANewPageAndAPageThatWasReadIsOneLayer() throws Exception {
        for (boolean newFirst : new boolean[] {false, true}) {
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            PDF pdf = new PDF(bos);
            OptionalContentGroup group = new OptionalContentGroup(pdf, "Layer");
            group.add(new Rect(300f, 300f, 100f, 100f));
            List<PDFobj> objects = TestSupport.read(onePagePDF("/Resources << >>"));
            if (newFirst) {
                group.drawOn(new Page(pdf, Letter.PORTRAIT));
            }
            Page page = new Page(pdf, pdf.getPageObjects(objects).get(0));
            group.drawOn(page);
            page.complete(objects);
            if (!newFirst) {
                group.drawOn(new Page(pdf, Letter.PORTRAIT));
            }
            List<PDFobj> written = addRead(pdf, bos, objects, true);
            assertEquals(1, countType(written, "/Type", "/OCG"), "new first " + newFirst);
            PDFobj merged = TestSupport.newPDF().getPageObjects(written).get(1);
            int number = pageResource(merged, written, "/Properties", "/OC1");
            String catalog = catalog(written);
            assertTrue(number != 0 && catalog.contains("/OCGs [ " + number + " 0 R ]"),
                    "new first " + newFirst + ": /OC1 is " + number + ", catalog " + catalog);
        }
    }

    @Test
    void aPageWithNoResourcesGetsThem() throws Exception {
        // A font added to it did nothing, and the text was lost with no error
        // (review of 30 October 2026, B5).
        List<PDFobj> objects = TestSupport.read(onePagePDF(""));
        Font font;
        try (java.io.InputStream in = TestSupport.open("tests/fonts/IBMPlexSans-Regular.ttf")) {
            font = new Font(objects, in);
        }
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Page page = new Page(pdf, pdf.getPageObjects(objects).get(0));
        page.addResource(font, objects);
        page.drawString(font, null, 12f, "Hello", 72f, 72f);
        page.complete(objects);
        pdf.addObjects(objects);
        pdf.complete();
        assertTrue(resource(bos.toByteArray(), "/Font", "/F" + font.objNumber).contains("/Type0"));

        objects = TestSupport.read(onePagePDF(""));
        PDFobj pageObj = pdf.getPageObjects(objects).get(0);
        GraphicsState state = new GraphicsState();
        state.setAlphaNonStroking(0.5f);
        pageObj.setGraphicsState(state, objects);
        assertTrue(pageObj.getResourcesObject(objects).dict.contains("/GS1"));
    }

    @Test
    void anImageOnAPageThatWasReadIsInItsResources() throws Exception {
        List<PDFobj> objects = TestSupport.read(onePagePDF(""));
        Image image;
        try (java.io.InputStream in = TestSupport.open("tests/data/PngSuite/TBRN2C08.PNG")) {
            image = new Image(objects, in);
        }
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Page page = new Page(pdf, pdf.getPageObjects(objects).get(0));
        page.addResource(image, objects);
        image.setLocation(72f, 72f);
        image.drawOn(page);
        page.complete(objects);
        pdf.addObjects(objects);
        pdf.complete();
        String name = "/Im" + image.objNumber;
        assertTrue(resource(bos.toByteArray(), "/XObject", name).contains("/Image"));
        assertTrue(pageContents(TestSupport.read(bos.toByteArray())).get(0).contains(name + " Do"));
    }

    @Test
    void thePagesOfAnArrayOfKidsThatIsAnObjectAndOfALeafWithNoType() throws Exception {
        // Both gave a PDF of no pages, and no error (review of 30 October 2026,
        // B3). The two are read and merged as the pages they are.
        byte[][] pdfs = {
            PDFTest.pdfWithObjects(new String[] {
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids 5 0 R /Count 2 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 500] >>",
                "[3 0 R 4 0 R]"}),
            PDFTest.pdfWithObjects(new String[] {
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
                "<< /Parent 2 0 R /MediaBox [0 0 200 300] >>",
                "<< /Parent 2 0 R /MediaBox [0 0 400 500] >>"})};
        for (byte[] buf : pdfs) {
            List<PDFobj> objects = TestSupport.read(buf);
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            PDF pdf = new PDF(bos);
            List<PDFobj> pages = pdf.getPageObjects(objects);
            assertEquals(2, pages.size());
            assertEquals(500f, pages.get(1).getPageSize().getHeight());
            pdf.merge(objects);
            pdf.complete();
            assertEquals(2, pdf.getPageObjects(TestSupport.read(bos.toByteArray())).size());
        }
    }

    // Returns a PDF of pages under one node that holds an inline /Resources of
    // the fonts, which the pages inherit.
    private static byte[] inheritedResources(int pages, int fonts) {
        StringBuilder resources = new StringBuilder("/Resources << /Font <<");
        for (int i = 1; i <= fonts; i++) {
            resources.append(" /F").append(i).append(" 3 0 R");
        }
        resources.append(" >> >>");
        StringBuilder kids = new StringBuilder();
        for (int i = 0; i < pages; i++) {
            kids.append(i == 0 ? "" : " ").append(i + 4).append(" 0 R");
        }
        List<String> objects = new ArrayList<String>();
        objects.add("<< /Type /Catalog /Pages 2 0 R >>");
        objects.add("<< /Type /Pages /Kids [" + kids + "] /Count " + pages
                + " /MediaBox [0 0 612 792] " + resources + " >>");
        objects.add("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>");
        for (int i = 0; i < pages; i++) {
            objects.add("<< /Type /Page /Parent 2 0 R >>");
        }
        return pdfWithObjects(objects);
    }

    @Test
    void aLargeInheritedResourcesIsWrittenOnce() throws Exception {
        // A large /Resources that pages inherit is shared by them, not copied
        // into each, and merge writes it once, an object that each page refers
        // to: 1,000 pages under a node of 20,000 fonts took 2.9 GB, and merge
        // wrote 189 MB (review of 11 October 2026, #34).
        byte[] source = inheritedResources(1000, 20000);
        List<PDFobj> objects = TestSupport.read(source);
        // The pages and the merge are timed on objects read again for each
        // run, as getPageObjects changes the objects it reads
        final byte[][] mergedPDF = new byte[1][];
        long elapsed = TestSupport.shortestMillis(5000, () -> {
            List<PDFobj> read = TestSupport.read(source);
            new PDF().getPageObjects(read);
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            PDF pdf = new PDF(bos);
            pdf.merge(read);
            pdf.complete();
            mergedPDF[0] = bos.toByteArray();
        });
        List<PDFobj> pages = new PDF().getPageObjects(objects);
        assertEquals(1000, pages.size());
        List<String> first = pages.get(0).inheritedResources;
        assertNotNull(first, "the page does not share its resources");
        assertTrue(first.size() >= 80000, first.size() + " tokens");
        assertSame(first, pages.get(999).inheritedResources, "the pages do not share their resources");
        PDFobj resources = pages.get(0).getResourcesObject(objects);
        assertTrue(resources != null && resources.getDict().contains("/F20000"),
                "the resources of a page are not read");
        byte[] merged = mergedPDF[0];
        assertTrue(elapsed <= 5000, "reading, pages and merge took " + elapsed + " ms");
        assertTrue(merged.length <= 2 * source.length,
                "the merged PDF is " + merged.length + " bytes, of a source of " + source.length);
        List<PDFobj> written = new PDF().getPageObjects(TestSupport.read(merged));
        assertEquals(1000, written.size());
        PDFobj r = written.get(999).getResourcesObject(TestSupport.read(merged));
        assertTrue(r != null && r.getDict().contains("/F20000"), "a merged page has lost its resources");
    }

    @Test
    void aSmallInheritedResourcesIsCopiedAndASharedOneIsCopiedWhenChanged() throws Exception {
        // A small /Resources that pages inherit is copied into each, as before,
        // and a resource added to a page that shares a large one is the page's
        // alone.
        List<PDFobj> objects = TestSupport.read(inheritedResources(2, 3));
        List<PDFobj> pages = new PDF().getPageObjects(objects);
        assertNull(pages.get(0).inheritedResources, "a small /Resources is shared");
        assertTrue(pages.get(0).getDict().contains("/F3"), "a small /Resources is not copied into the page");

        objects = TestSupport.read(inheritedResources(2, 100));
        pages = new PDF().getPageObjects(objects);
        pages.get(0).addResource(CoreFont.HELVETICA, objects);
        assertTrue(pages.get(0).getDict().contains("/HELVETICA"), "the font is not in the page");
        assertNull(pages.get(0).inheritedResources, "the page that a font was added to shares its resources");
        assertTrue(pages.get(0).getDict().contains("/F100"),
                "the page that a font was added to has no resources of its own");
        assertNotNull(pages.get(1).inheritedResources, "the other page no longer shares its resources");
        assertFalse(pages.get(1).inheritedResources.contains("/HELVETICA"),
                "the font added to one page is in the resources of the other");
    }

    @Test
    void svgTextOnAPageThatWasReadNeedsAFont() throws Exception {
        List<PDFobj> objects = TestSupport.read(document("A1"));
        PDF pdf = new PDF(new ByteArrayOutputStream());
        Page page = new Page(pdf, pdf.getPageObjects(objects).get(0));
        SVGImage image = new SVGImage(new java.io.ByteArrayInputStream(
                "<svg viewBox=\"0 0 10 10\"><text x=\"1\" y=\"5\">Hi</text></svg>".getBytes(StandardCharsets.UTF_8)));
        IllegalStateException e = assertThrows(IllegalStateException.class, () -> image.drawOn(page));
        assertTrue(e.getMessage().contains("read from a PDF needs a font"), e.getMessage());
    }

    // Returns the information dictionary of the objects, the one the trailer names.
    private static PDFobj info(List<PDFobj> objects) {
        for (PDFobj obj : objects) {
            if (obj.info) {
                return obj;
            }
        }
        return null;
    }

    @Test
    void mergeExceptLeavesTheListedPagesOut() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.mergeExcept(TestSupport.read(document("A1", "A2", "A3", "A4")), 2, 4);
        pdf.complete();
        List<PDFobj> objects = TestSupport.read(bos.toByteArray());
        List<String> contents = pageContents(objects);
        assertEquals(2, contents.size());
        assertTrue(contents.get(0).contains(TestSupport.hex("A1")), contents.get(0));
        assertTrue(contents.get(1).contains(TestSupport.hex("A3")), contents.get(1));
        assertReferencesResolve(objects);
    }

    @Test
    void mergeExceptRefusesAPageTheDocumentDoesNotHave() throws Exception {
        PDF pdf = new PDF(new ByteArrayOutputStream());
        List<PDFobj> objects = TestSupport.read(document("A1", "A2"));
        IllegalArgumentException e = assertThrows(IllegalArgumentException.class,
                () -> pdf.mergeExcept(objects, 3));
        assertEquals("The document has no page 3.", e.getMessage());
    }

    @Test
    void aPageReadIsTurnedBySetRotation() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        List<PDFobj> objects = TestSupport.read(document("A1", "A2"));
        List<PDFobj> pages = pdf.getPageObjects(objects);
        assertEquals(0, pages.get(0).getRotation());
        pages.get(0).setRotation(-90);
        pages.get(1).setRotation(pages.get(1).getRotation() + 90);
        pages.get(1).setRotation(45);       // Ignored
        pdf.merge(objects);
        pdf.complete();
        List<PDFobj> merged = new PDF().getPageObjects(TestSupport.read(bos.toByteArray()));
        assertEquals(270, merged.get(0).getRotation());
        assertEquals(90, merged.get(1).getRotation());
    }

    @Test
    void addedObjectsKeepTheInfoThatIsNotSet() throws Exception {
        ByteArrayOutputStream source = new ByteArrayOutputStream();
        PDF original = new PDF(source);
        original.setTitle("Quarterly report");
        original.setAuthor("Writer");
        new Page(original, Letter.PORTRAIT);
        original.complete();
        List<PDFobj> read = TestSupport.read(source.toByteArray());

        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.setAuthor("Reviewer");
        pdf.addObjects(TestSupport.read(source.toByteArray()));
        pdf.complete();
        PDFobj info = info(TestSupport.read(bos.toByteArray()));
        assertNotNull(info);
        assertEquals(info(read).getValue("/Title"), info.getValue("/Title"));
        assertFalse(info(read).getValue("/Author").equals(info.getValue("/Author")));
        assertFalse(info.getValue("/Author").isEmpty());
    }
}
