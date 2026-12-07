/*
 * ReviewReaderTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.function.Executable;

/**
 * Reading PDFs that are made to be slow to read, or to break what is made of
 * them. The time limits are generous: each of these took from five seconds to
 * more than a minute, or ran out of stack, and takes a time in proportion to
 * its size now.
 */
class ReviewReaderTest {
    private static final String EARLIER = "The PDF was not completed because of an earlier error: ";

    // Reads the PDF, which must take less than five seconds, and returns its
    // objects, or null when it cannot be read.
    private static List<PDFobj> readQuickly(final byte[] pdf) {
        final List<List<PDFobj>> objects = new ArrayList<List<PDFobj>>();
        long elapsed;
        try {
            elapsed = TestSupport.shortestMillis(5000L, () -> {
                objects.clear();
                try {
                    objects.add(TestSupport.read(pdf));
                } catch (Exception e) {
                    objects.add(null);
                }
            });
        } catch (Exception e) {
            throw new AssertionError(e);    // The work catches what it throws
        }
        assertTrue(elapsed < 5000L, "reading " + pdf.length + " bytes took " + elapsed + " ms");
        return objects.get(0);
    }

    // Checks that the PDF of size 2n takes less than three times the PDF of size
    // n to read, and returns the objects of the PDF of size n, or null when it
    // cannot be read.
    private static List<PDFobj> readLinearly(int n, java.util.function.IntFunction<byte[]> pdf) throws Exception {
        final byte[] small = pdf.apply(n);
        final byte[] large = pdf.apply(2*n);
        final int size = n;
        TestSupport.assertLinearTime(n, k -> {
            try {
                TestSupport.read((k == size) ? small : large);
            } catch (Exception e) {
                // The time of a PDF that cannot be read counts as well
            }
        });
        try {
            return TestSupport.read(small);
        } catch (Exception e) {
            return null;
        }
    }

    private static String repeat(String text, int count) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < count; i++) {
            sb.append(text);
        }
        return sb.toString();
    }

    private static byte[] latin1(String text) {
        return text.getBytes(StandardCharsets.ISO_8859_1);
    }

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
        return latin1(sb.toString());
    }

    private static byte[] pdfWithObjects(String... objects) {
        return pdfWithObjects(Arrays.asList(objects));
    }

    private static String readError(String raw) {
        try {
            TestSupport.read(latin1(raw));
            return "(no error)";
        } catch (Exception e) {
            return e.getMessage();
        }
    }

    private static void assertRefused(final PDF pdf, String message) {
        IllegalStateException e = assertThrows(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { pdf.complete(); }
        });
        assertEquals(EARLIER + message, e.getMessage());
    }

    // Returns the objects of a small PDF of one page, as read() returns them.
    private static List<PDFobj> existingObjects() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Font font = TestSupport.helvetica(pdf);
        new TextLine(font, "Existing").setLocation(50f, 50f).drawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.complete();
        return TestSupport.read(bos.toByteArray());
    }

    // Returns a PDF with no cross-reference table, of a catalog, a page tree
    // of one page and then count objects "<< /A i >>", with or without their
    // endobj.
    private static byte[] numberedObjects(int count, boolean endobj) {
        List<String> objects = new ArrayList<String>(Arrays.asList(
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>"));
        for (int i = 0; i < count; i++) {
            objects.add("<< /A " + i + " >>");
        }
        StringBuilder sb = new StringBuilder("%PDF-1.7\n");
        for (int i = 0; i < objects.size(); i++) {
            sb.append(i + 1).append(" 0 obj\n").append(objects.get(i)).append("\n");
            if (endobj) {
                sb.append("endobj\n");
            }
        }
        sb.append("trailer\n<< /Size ").append(objects.size() + 1).append(" /Root 1 0 R >>\n");
        return latin1(sb.toString());
    }

    @Test
    void aRunOfWhiteSpaceIsScannedOnce() {
        // Every space looked at all the spaces after it for a number.
        readQuickly(latin1("%PDF-1.7\n" + repeat(" ", 400000)));
        readQuickly(latin1("%PDF-1.7\n1" + repeat("\n", 400000)));
    }

    @Test
    void objectsWithNoEndobjAreReadOnce() {
        // Every object was read to the end of the PDF.
        readQuickly(latin1(repeat("1 0 obj\n", 31000)));

        // Each object ends where the next one starts.
        List<PDFobj> objects = readQuickly(numberedObjects(20000, false));
        assertNotNull(objects);
        assertEquals(20003, objects.size());
        assertEquals("7", objects.get(10).getValue("/A"));
        assertEquals("[ 3 0 R ]", objects.get(1).getValue("/Kids"));
        assertEquals(1, new PDF().getPageObjects(objects).size());
    }

    @Test
    void objectsWithNoEndobjThatTheTableListsAreReadOnce() {
        // Every object that the cross-reference table lists was read to the
        // end of the PDF.
        List<String> objects = new ArrayList<String>(Arrays.asList(
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>"));
        for (int i = 0; i < 20000; i++) {
            objects.add("<< /A " + i + " >>");
        }
        StringBuilder sb = new StringBuilder("%PDF-1.7\n");
        int[] offsets = new int[objects.size()];
        for (int i = 0; i < objects.size(); i++) {
            offsets[i] = sb.length();
            sb.append(i + 1).append(" 0 obj\n").append(objects.get(i)).append("\n");
        }
        int xref = sb.length();
        sb.append("xref\n0 ").append(objects.size() + 1).append("\n0000000000 65535 f \n");
        for (int offset : offsets) {
            sb.append(String.format(Locale.ROOT, "%010d 00000 n \n", offset));
        }
        sb.append("trailer\n<< /Size ").append(objects.size() + 1)
                .append(" /Root 1 0 R >>\nstartxref\n").append(xref).append("\n%%EOF\n");
        List<PDFobj> read = readQuickly(latin1(sb.toString()));
        assertNotNull(read);
        assertEquals(20003, read.size());
        assertEquals("7", read.get(10).getValue("/A"));
        // The object is "11 0 obj << /A 7 >>", without the objects after it.
        assertEquals("11 0 obj << /A 7 >>", String.join(" ", read.get(10).dict));
    }

    @Test
    void aCrossReferenceSectionThatIsItsOwnPrevIsReadOnce() {
        // The section of a big table was read a thousand times: its /Prev is
        // itself. The PDF is then read by looking for its objects.
        String pdf = new String(pdfWithObjects(
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>"), StandardCharsets.ISO_8859_1);
        int xref = pdf.indexOf("xref");
        StringBuilder sb = new StringBuilder(pdf.substring(0, xref));
        sb.append("xref\n0 4\n0000000000 65535 f \n");
        for (int i = 1; i <= 3; i++) {
            sb.append(String.format(Locale.ROOT, "%010d 00000 n \n", pdf.indexOf(i + " 0 obj")));
        }
        // Free entries, which make the table big.
        sb.append(repeat("0000000000 65535 f \n", 100000));
        sb.append("trailer\n<< /Size 4 /Root 1 0 R /Prev ").append(xref)
                .append(" >>\nstartxref\n").append(xref).append("\n%%EOF\n");
        List<PDFobj> objects = readQuickly(latin1(sb.toString()));
        assertNotNull(objects);
        assertEquals(1, new PDF().getPageObjects(objects).size());
    }

    // Returns a PDF of count streams whose /Length is 1 and that have no
    // endstream, each followed by 1,000 bytes and its endobj, which the
    // cross-reference table lists.
    private static byte[] streamsWithNoEndstream(int count) {
        StringBuilder sb = new StringBuilder("%PDF-1.7\n");
        String filler = repeat("x", 1000);
        int[] offsets = new int[count];
        for (int i = 0; i < count; i++) {
            offsets[i] = sb.length();
            sb.append(i + 1).append(" 0 obj\n<< /Length 1 >>\nstream\n").append(filler).append("\nendobj\n");
        }
        int xref = sb.length();
        sb.append("xref\n0 ").append(count + 1).append("\n0000000000 65535 f \n");
        for (int offset : offsets) {
            sb.append(String.format(Locale.ROOT, "%010d 00000 n \n", offset));
        }
        sb.append("trailer\n<< /Size ").append(count + 1)
                .append(" /Root 1 0 R >>\nstartxref\n").append(xref).append("\n%%EOF\n");
        return latin1(sb.toString());
    }

    @Test
    void streamsWithAWrongLengthAndNoEndstreamAreSearchedOnce() {
        // The endstream of every stream was looked for to the end of the PDF:
        // 8,000 streams, 8.5 MB, took 25 seconds. It is looked for in the
        // object.
        List<PDFobj> objects = readQuickly(streamsWithNoEndstream(8000));
        assertNotNull(objects);
        assertEquals(8000, objects.size());
        assertEquals("1", objects.get(7999).getValue("/Length"));
        assertEquals("x", TestSupport.latin1(objects.get(7999).stream));
    }

    @Test
    void aStreamThatTheTableListsManyTimesIsSearchedWithinABudget() throws Exception {
        // Each entry of the stream is an object of its own, which ends at the
        // end of the PDF, and its endstream was looked for there 10,000 times.
        // What the reader may read in all is eight times the length of the
        // PDF: the streams past it keep their /Length.
        List<PDFobj> objects = readLinearly(5000, entries -> {
            StringBuilder sb = new StringBuilder("%PDF-1.7\n1 0 obj\n<< /Length 1 >>\nstream\n");
            sb.append(repeat("x", 100*entries));
            int xref = sb.length();
            sb.append("\nxref\n");
            sb.append(repeat("1 1\n0000000009 00000 n \n", entries));
            sb.append("trailer\n<< /Size 2 >>\nstartxref\n").append(xref + 1).append("\n%%EOF\n");
            return latin1(sb.toString());
        });
        assertNotNull(objects);
        assertEquals(1, objects.size());
        assertEquals("1", objects.get(0).getValue("/Length"));
    }

    @Test
    void sectionsWithNoStartxrefAreReadWithinABudget() {
        // A thousand sections chained by /Prev, with no startxref after them,
        // were each read to the end of the PDF. The sections past the budget
        // are not read, and the PDF is read by looking for its objects.
        StringBuilder sb = new StringBuilder("%PDF-1.7\n");
        int prev = -1;
        for (int i = 0; i < 1000; i++) {
            int offset = sb.length();
            if (prev == -1) {
                sb.append("xref\n0 0\ntrailer\n<< /Size 1 >>\n");
            } else {
                sb.append("xref\n0 0\ntrailer\n<< /Size 1 /Prev ").append(prev).append(" >>\n");
            }
            prev = offset;
        }
        sb.append(repeat("a ", 500000));
        sb.append("\nstartxref\n").append(prev).append("\n%%EOF\n");
        readQuickly(latin1(sb.toString()));
    }

    @Test
    void anObjectThatTheTableListsManyTimesIsReadWithinABudget() throws Exception {
        // The object with no endobj was read to the end of the PDF for each of
        // its 1,000 entries.
        List<PDFobj> objects = readLinearly(100, entries -> {
            StringBuilder sb = new StringBuilder("%PDF-1.7\n1 0 obj\n<< /A [");
            sb.append(repeat("1 ", 500*entries));
            sb.append("] >>\n");
            int xref = sb.length();
            sb.append("xref\n");
            sb.append(repeat("1 1\n0000000009 00000 n \n", entries));
            sb.append("trailer\n<< /Size 2 >>\nstartxref\n").append(xref).append("\n%%EOF\n");
            return latin1(sb.toString());
        });
        assertNotNull(objects);
        assertEquals(1, objects.size());
        assertEquals("1 0 obj << /A [ 1", String.join(" ", objects.get(0).dict.subList(0, 7)));
    }

    @Test
    void anObjectThatAnObjectStreamListsManyTimesIsReadWithinABudget() {
        // The objects of an object stream at offsets 0 and 1,000,000 by turns
        // were each read from 0 to 1,000,000, the next offset. Its objects are
        // read in no more than its length in all, and those past it have no
        // tokens.
        StringBuilder header = new StringBuilder();
        for (int i = 0; i < 1000; i++) {
            header.append(i + 2).append(' ').append((i % 2) * 1000000).append(' ');
        }
        String data = header + repeat("1 ", 500000) + "<< >>";
        List<PDFobj> objects = readQuickly(pdfWithObjects("<< /Type /ObjStm /N 1000 /First " + header.length()
                + " /Length " + data.length() + " >>\nstream\n" + data + "\nendstream"));
        assertNotNull(objects);
        assertEquals(1001, objects.size());
        assertEquals("2 0 obj 1 1", String.join(" ", objects.get(1).dict.subList(0, 5)));
        assertEquals("1001 0 obj", String.join(" ", objects.get(1000).dict));
    }

    @Test
    void theEndstreamOfAStreamIsLookedForInItsObject() throws Exception {
        // A stream with a wrong /Length ends at the endstream in its object,
        // and one with none keeps its /Length: the endstream of the next
        // object, which the search found, made it the bytes up to there.
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(
                "<< /Length 3 >>\nstream\nBT (Hello) Tj ET\nendstream",
                "<< /Length 5 >>\nstream\nhello world",
                "<< /Length 3 >>\nstream\nabc\nendstream"));
        assertEquals("BT (Hello) Tj ET", TestSupport.latin1(objects.get(0).getData()));
        assertEquals("16", objects.get(0).getValue("/Length"));
        assertEquals("hello", TestSupport.latin1(objects.get(1).getData()));
        assertEquals("5", objects.get(1).getValue("/Length"));
        assertEquals("abc", TestSupport.latin1(objects.get(2).getData()));

        // A stream whose /Length is right goes on past where its object ends
        // at the latest, which is the next "number generation obj" in a PDF
        // with no cross-reference table, and past an endstream in it, and the
        // object in it is not read.
        String data = "x\n2 0 obj\nendstream y";
        objects = TestSupport.read(latin1("%PDF-1.4\n1 0 obj\n<< /Length " + data.length()
                + " >>\nstream\n" + data + "\nendstream\nendobj\n"));
        assertEquals(1, objects.size());
        assertEquals(data, TestSupport.latin1(objects.get(0).getData()));
    }

    @Test
    void theLengthOfAStreamIsFoundByItsNumber() throws Exception {
        // Every stream looked for its /Length among all the objects.
        List<PDFobj> read = readLinearly(10000, count -> {
            List<String> objects = new ArrayList<String>(Arrays.asList(
                    "<< /Type /Catalog /Pages 2 0 R >>",
                    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>"));
            for (int i = 0; i < count; i++) {
                objects.add("<< /Length " + (objects.size() + 2) + " 0 R >>\nstream\nq Q\nendstream");
                objects.add("3");
            }
            return pdfWithObjects(objects);
        });
        assertNotNull(read);
        assertEquals(20003, read.size());
        assertEquals("q Q", new String(read.get(19999).getData(), StandardCharsets.ISO_8859_1));
    }

    @Test
    void theLengthOfAStreamIsItsNewestVersion() throws Exception {
        // The /Length of the stream is updated from 2 to 15 at the end of the
        // PDF, and the stream holds the keyword that the first length ends at.
        String pdf = new String(pdfWithObjects(
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
                "<< /Length 5 0 R >>\nstream\nAB endstream CD\nendstream",
                "2"), StandardCharsets.ISO_8859_1);
        int prev = pdf.indexOf("xref");
        StringBuilder sb = new StringBuilder(pdf);
        int offset = sb.length();
        sb.append("5 0 obj\n15\nendobj\n");
        int xref = sb.length();
        sb.append(String.format(Locale.ROOT, "xref\n0 1\n0000000000 65535 f \n5 1\n%010d 00000 n \n", offset));
        sb.append("trailer\n<< /Size 6 /Root 1 0 R /Prev ").append(prev)
                .append(" >>\nstartxref\n").append(xref).append("\n%%EOF\n");
        List<PDFobj> objects = TestSupport.read(latin1(sb.toString()));
        assertEquals("AB endstream CD", new String(objects.get(3).getData(), StandardCharsets.ISO_8859_1));
    }

    // Returns a PDF whose page uses a form XObject that refers to the next
    // object, which refers to the next, count times, and whose page tree has
    // count nodes, one under the other.
    private static byte[] chainOfObjects(int count) {
        List<String> objects = new ArrayList<String>();
        objects.add("");    // The catalog, below
        objects.add("<< /Type /Page /MediaBox [0 0 612 792] /Resources << /XObject << /X0 3 0 R >> >> >>");
        for (int i = 0; i < count; i++) {   // Objects 3 and on
            objects.add("<< /Next " + (objects.size() + 2) + " 0 R >>");
        }
        objects.add("<< >>");
        int first = objects.size() + 1;
        for (int i = 0; i < count; i++) {
            int kid = (i == count - 1) ? 2 : objects.size() + 2;   // The last is the page.
            objects.add("<< /Type /Pages /Kids [" + kid + " 0 R] /Count 1 >>");
        }
        objects.set(0, "<< /Type /Catalog /Pages " + first + " 0 R >>");
        return pdfWithObjects(objects);
    }

    @Test
    void longChainsOfObjectsAreFollowedWithoutRecursion() throws Exception {
        // They ran out of stack.
        int count = 100000;
        List<PDFobj> objects = TestSupport.read(chainOfObjects(count));
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        assertEquals(1, pdf.getPageObjects(objects).size());
        pdf.addResourceObjects(objects);
        new Page(pdf, Letter.PORTRAIT);
        pdf.complete();
        List<PDFobj> written = TestSupport.read(bos.toByteArray());
        assertEquals(Arrays.asList("<<", ">>"), PDF.valueOf(written.get(count + 2)));
    }

    @Test
    void addObjectsIsRefusedWhereItWouldLosePages() throws Exception {
        final List<PDFobj> objects = existingObjects();
        final PDF pdf = TestSupport.newPDF();
        new Page(pdf, Letter.PORTRAIT);
        assertEquals("The objects of an existing PDF cannot be added to a PDF that has pages of its own.",
                assertThrows(IllegalStateException.class, new Executable() {
                    public void execute() throws Throwable { pdf.addObjects(objects); }
                }).getMessage());

        // A page after the objects is not in their page tree.
        final PDF pdf2 = TestSupport.newPDF();
        pdf2.addObjects(existingObjects());
        String message = "A page cannot be added to a PDF that addObjects added the objects of an existing PDF to.";
        assertEquals(message, assertThrows(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { new Page(pdf2, Letter.PORTRAIT); }
        }).getMessage());
        assertRefused(pdf2, message);

        // The pages were not made for the compliance of the document.
        final PDF pdf3 = new PDF(new ByteArrayOutputStream(), Compliance.PDF_UA_1);
        assertEquals("The objects of an existing PDF cannot be added to a PDF/UA or PDF/A document.",
                assertThrows(IllegalStateException.class, new Executable() {
                    public void execute() throws Throwable { pdf3.addObjects(objects); }
                }).getMessage());
    }

    @Test
    void aNumberWithNoObjectIsAFreeEntry() throws Exception {
        // Object 4 is not in the PDF, and was written as "4 0 obj endobj".
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
                "<< /Removed true >>",
                "<< /Kept true >>"));
        PDFobj empty = new PDFobj();    // As read() gives a number with no object
        empty.setNumber(4);
        objects.set(3, empty);
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.addObjects(objects);
        pdf.complete();
        String raw = new String(bos.toByteArray(), StandardCharsets.ISO_8859_1);
        assertFalse(raw.contains("\n4 0 obj"), "an empty object is written");
        String[] entries = raw.substring(raw.lastIndexOf("\nxref\n")).split("\n");
        assertEquals("0000000000 65535 f ", entries[7]);    // Object 4
        assertEquals("true", TestSupport.read(bos.toByteArray()).get(4).getValue("/Kept"));
    }

    @Test
    void twoPagesThatNameDifferentResourcesAlikeAreRefused() throws Exception {
        final List<PDFobj> objects = TestSupport.read(pdfWithObjects(
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
                "<< /Type /Page /Parent 2 0 R /Resources << /XObject << /X0 5 0 R >> >> >>",
                "<< /Type /Page /Parent 2 0 R /Resources << /XObject << /X0 6 0 R >> >> >>",
                "<< /Subtype /Form /BBox [0 0 10 10] /Length 0 >>\nstream\n\nendstream",
                "<< /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\nstream\n\nendstream"));
        final PDF pdf = TestSupport.newPDF();
        String message = "The pages of the PDF use the name /X0 for different resources, "
                + "and the pages of this document share one resources dictionary.";
        assertEquals(message, assertThrows(IllegalArgumentException.class, new Executable() {
            public void execute() throws Throwable { pdf.addResourceObjects(objects); }
        }).getMessage());
        assertRefused(pdf, message);

        // Pages that use the same resource under the same name share it.
        List<PDFobj> shared = TestSupport.read(pdfWithObjects(
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
                "<< /Type /Page /Parent 2 0 R /Resources << /XObject << /X0 5 0 R >> >> >>",
                "<< /Type /Page /Parent 2 0 R /Resources << /XObject << /X0 5 0 R >> >> >>",
                "<< /Subtype /Form /BBox [0 0 10 10] /Length 0 >>\nstream\n\nendstream"));
        PDF pdf2 = TestSupport.newPDF();
        pdf2.addResourceObjects(shared);
        new Page(pdf2, Letter.PORTRAIT);
        pdf2.complete();
    }

    @Test
    void theTypeOfAnObjectIsAnEntryOfItsOwn() throws Exception {
        // The /Type of the /Group was taken for the type of the page, which a
        // form refers to, and the page was copied with the form.
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Group << /Type /Group /S /Transparency >> /Type /Page /Parent 2 0 R"
                        + " /Resources << /XObject << /X0 4 0 R >> >> >>",
                "<< /Subtype /Form /BBox [0 0 10 10] /Page 3 0 R /Length 0 >>\nstream\n\nendstream"));
        assertEquals("/Page", objects.get(2).getValue("/Type"));
        assertEquals("", objects.get(2).getValue("/S"));
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.addResourceObjects(objects);
        new Page(pdf, Letter.PORTRAIT);
        pdf.complete();
        assertFalse(new String(bos.toByteArray(), StandardCharsets.ISO_8859_1).contains("/Transparency"),
                "the page is copied with the form");
    }

    @Test
    void aNumberThatIsNotAnObjectNumberIsSkipped() throws Exception {
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /Resources << /XObject <<"
                        + " /Im1 abc 0 R /Im2 99999999999 0 R /Im3 4 0 R >> >> >>",
                "<< /Subtype /Form /BBox [0 0 10 10] /Ref 2147483648 0 R /Length 0 >>\nstream\n\nendstream"));
        PDF pdf = TestSupport.newPDF();
        pdf.addResourceObjects(objects);
        new Page(pdf, Letter.PORTRAIT);
        pdf.complete();
    }

    @Test
    void theNumbersOfAnObjectStreamAreDigits() {
        assertEquals("The object stream of the PDF is malformed: \"+5\" is not a number.",
                readError("1 0 obj<</Type/ObjStm/N 1/First 5/Length 9>>stream\n+5 0 <<>>\nendstream endobj"));
        assertEquals("The object stream of the PDF is malformed: \"2147483648\" is not a number.",
                readError("1 0 obj<</Type/ObjStm/N 1/First 2147483648/Length 9>>stream\n5 0 <<>>\nendstream endobj"));
        // An offset past the end of the stream, which overflowed an int.
        assertEquals("(no error)",
                readError(
                "1 0 obj<</Type/ObjStm/N 2/First 2147483000/Length 13>>stream\n5 1000 6 1001\nendstream endobj"));
    }

    // Returns the bytes as LZW data with a code for each, in codes that get one
    // bit longer as the /EarlyChange says.
    private static byte[] lzw(byte[] data, int earlyChange) {
        java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
        int[] state = {0, 0};   // The bits still to write, and how many
        int next = 258;
        int length = 9;
        writeCode(out, state, 256, length);
        for (byte b : data) {
            writeCode(out, state, b & 0xFF, length);
            next++;
            if (next + earlyChange - 1 >= (1 << length)) {
                length++;
            }
        }
        writeCode(out, state, 257, length);
        out.write(state[0] << (8 - state[1]));
        return out.toByteArray();
    }

    private static void writeCode(java.io.ByteArrayOutputStream out, int[] state, int code, int length) {
        state[0] = (state[0] << length) | code;
        state[1] += length;
        while (state[1] >= 8) {
            state[1] -= 8;
            out.write(state[0] >> state[1]);
        }
        state[0] &= (1 << state[1]) - 1;
    }

    // Returns the data of a stream, of hexadecimal digits, with the entries of
    // its dictionary, in a PDF.
    private static byte[] streamData(String entries, String hex) throws Exception {
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
                "<< /Length " + hex.length() + " " + entries + " >>\nstream\n" + hex + "\nendstream"));
        return objects.get(3).getData();
    }

    @Test
    void anLZWStreamHasItsEarlyChange() throws Exception {
        // /EarlyChange 0 was ignored, and the stream decoded to wrong bytes with
        // no error (review of 30 October 2026, B7).
        byte[] data = new byte[600];
        for (int i = 0; i < data.length; i++) {
            data[i] = (byte) (i * i % 251);
        }
        for (int earlyChange : new int[] {1, 0}) {
            String entries = "/Filter [/ASCIIHexDecode /LZWDecode] /DecodeParms [null << /EarlyChange " + earlyChange
                    + " >>]";
            org.junit.jupiter.api.Assertions.assertArrayEquals(data,
                    streamData(entries, Util.toHexString(lzw(data, earlyChange)) + ">"));
        }
    }

    @Test
    void aFlateStreamCanLackItsChecksum() throws Exception {
        // It was refused, and in an object stream that failed the PDF (review of
        // 30 October 2026, B8).
        byte[] data = "0 0 1 rg 10 10 50 50 re f\n".getBytes(StandardCharsets.US_ASCII);
        byte[] deflated = Compressor.deflate(data);
        org.junit.jupiter.api.Assertions.assertArrayEquals(data, streamData("/Filter [/ASCIIHexDecode /FlateDecode]",
                Util.toHexString(Arrays.copyOf(deflated, deflated.length - 4)) + ">"));
    }

    @Test
    void aFilterThatIsAnObjectAndACryptFilterAreDecoded() throws Exception {
        // The data was the raw bytes (review of 30 October 2026, B10).
        for (String filter : new String[] {"/ASCIIHexDecode", "[/ASCIIHexDecode]"}) {
            List<PDFobj> objects = TestSupport.read(pdfWithObjects(
                    "<< /Type /Catalog /Pages 2 0 R >>",
                    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
                    "<< /Length 5 /Filter 5 0 R >>\nstream\n4142>\nendstream",
                    filter));
            assertEquals("AB", TestSupport.latin1(objects.get(3).getData()), filter);
        }
        assertEquals("AB", TestSupport.latin1(streamData(
                "/Filter [/Crypt /ASCIIHexDecode] /DecodeParms [<< /Name /Identity >> null]", "4142>")));
    }

    @Test
    void anIdentityCryptFilterSaysTheStreamIsNotEncrypted() throws Exception {
        String[] entries = {
            "/Filter /Crypt",
            "/Filter [/Crypt /FlateDecode] /DecodeParms [<< /Name /Identity >> null]",
            "/Filter /Crypt /DecodeParms << /Name /StdCF >>",
            "/Filter /FlateDecode",
            "/Filter /Crypt /DecodeParms 5 0 R",
            "/Filter [/Crypt /FlateDecode] /DecodeParms [5 0 R null]"};
        boolean[] wanted = {true, true, false, false, false, false};
        for (int i = 0; i < entries.length; i++) {
            List<PDFobj> objects = TestSupport.read(pdfWithObjects(
                    "<< /Type /Catalog /Pages 2 0 R >>",
                    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
                    "<< /Length 1 " + entries[i] + " >>\nstream\nx\nendstream"));
            assertEquals(wanted[i], objects.get(3).hasIdentityCrypt(), entries[i]);
        }
    }

    @Test
    void aLengthThatIsARealOrNullIsRead() throws Exception {
        // The PDF was refused (review of 30 October 2026, B11).
        for (String length : new String[] {"5.0", "null", "5 0 R"}) {
            List<PDFobj> objects = TestSupport.read(pdfWithObjects(
                    "<< /Type /Catalog /Pages 2 0 R >>",
                    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
                    "<< /Length " + length + " >>\nstream\n0 0 m\nendstream",
                    "5.0"));
            assertEquals("0 0 m", TestSupport.latin1(objects.get(3).getData()), length);
        }
    }

    @Test
    void decodeParmsInAnObjectOfTheirOwnAreRead() throws Exception {
        for (boolean identity : new boolean[] {true, false}) {
            List<PDFobj> objects = TestSupport.read(pdfWithObjects(
                    "<< /Type /Catalog /Pages 2 0 R >>",
                    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
                    "<< /Length 1 /Filter /Crypt /DecodeParms 5 0 R >>\nstream\nx\nendstream",
                    identity ? "<< /Name /Identity >>" : "<< /Name /StdCF >>"));
            assertEquals(identity, objects.get(3).hasIdentityCrypt());
        }
    }

    @Test
    void aResourceInAnInlineResourceIsNotTakenForThePages() throws Exception {
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Pattern << /P0 << /ExtGState << /G0 << /CA 1 >> >> >> >> >> >>"));
        PDFobj page = objects.get(2);
        page.setGraphicsState(new GraphicsState().setAlphaStroking(0.5f), objects);
        assertTrue(page.dict.indexOf("/ExtGState") < page.dict.indexOf("/Pattern"), page.dict.toString());
    }

    @Test
    void theFiltersOfACopiedImageAreNames() throws Exception {
        assertEquals("/FlateDecode", Image.filterValue(java.util.Arrays.asList("/FlateDecode")));
        assertEquals("[/ASCII85Decode /FlateDecode]",
                Image.filterValue(java.util.Arrays.asList("/ASCII85Decode", "/FlateDecode")));
        assertEquals("", Image.filterValue(new java.util.ArrayList<String>()));
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
                "<< /Length 1 /Filter 5 0 R >>\nstream\nx\nendstream",
                "/DCTDecode"));
        assertEquals("/DCTDecode", Image.filterValue(objects.get(3).getFilters()));
    }

    // The array was taken for the parameters of the first filter, and those of
    // the second were not read: through hasIdentityCrypt, as getDecodeParms is
    // private.
    @Test
    void decodeParmsThatAreAnArrayOfTheirOwnAreRead() throws Exception {
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
                "<< /Length 1 /Filter [/FlateDecode /Crypt] /DecodeParms 5 0 R >>\nstream\nx\nendstream",
                "[null << /Name /Identity >>]"));
        assertTrue(objects.get(3).hasIdentityCrypt());
        objects = TestSupport.read(pdfWithObjects(
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
                "<< /Length 1 /Filter [/Crypt /FlateDecode] /DecodeParms 5 0 R >>\nstream\nx\nendstream",
                "[<< >> << /Name /StdCF >>]"));
        assertTrue(objects.get(3).hasIdentityCrypt());
        objects = TestSupport.read(pdfWithObjects(
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
                "<< /Length 1 /Filter [/ASCII85Decode /FlateDecode] /DecodeParms 5 0 R >>\nstream\nx\nendstream",
                "[null << /Predictor 12 /Columns 5 >>]"));
        assertEquals("[ null << /Predictor 12 /Columns 5 >> ]",
                String.join(" ", objects.get(3).copiedDecodeParms()));
    }

    // A copy refused /DecodeParms in an object of its own, which a read PDF
    // has with /Filter in one too.
    @Test
    void aCopiedImageHasItsDecodeParmsWritten() throws Exception {
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
                "<< /Length 1 /Filter [/FlateDecode /DCTDecode] /DecodeParms [6 0 R null] >>\nstream\nx\nendstream",
                "<< /Type /XObject >>",
                "<< /Predictor 12 /Columns 5 >>"));
        assertEquals("[ << /Predictor 12 /Columns 5 >> null ]",
                String.join(" ", objects.get(3).copiedDecodeParms()));
    }

    // It was written with no /Filter, its compressed samples taken for its own.
    @Test
    void aCopiedImageWithAFilterNotReadIsRefused() throws Exception {
        final List<PDFobj> objects = TestSupport.read(pdfWithObjects(
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
                "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 "
                        + "/ColorSpace /DeviceGray /Length 1 /Filter 9 0 R >>\nstream\nx\nendstream"));
        final PDF pdf = TestSupport.newPDF();
        String message = assertThrows(IllegalArgumentException.class, new Executable() {
            public void execute() throws Throwable { new Image(pdf, objects.get(3)); }
        }).getMessage();
        assertTrue(message.contains("9 0 R"), message);
    }

    // A null for /Crypt in an array that is read is the Identity filter: it was
    // taken for a name not known, and the stream decrypted.
    @Test
    void aNullCryptInAnArrayThatIsReadIsIdentity() throws Exception {
        List<PDFobj> objects = TestSupport.read(pdfWithObjects(
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
                "<< /Length 1 /Filter [/FlateDecode /Crypt] /DecodeParms 5 0 R >>\nstream\nx\nendstream",
                "[<< >> null]"));
        assertTrue(objects.get(3).hasIdentityCrypt());
        objects = TestSupport.read(pdfWithObjects(
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
                "<< /Length 1 /Filter /Crypt /DecodeParms 9 0 R >>\nstream\nx\nendstream"));
        assertFalse(objects.get(3).hasIdentityCrypt());
    }

    // Returns a PDF whose page content has its /Length in object 5, an object
    // of an object stream, as pdfTeX and Ghostscript write them, and a
    // cross-reference stream.
    private static byte[] pdfWithLengthInObjectStream(String content) throws Exception {
        String[] inStream = {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>",
            "<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>",
            String.valueOf(content.length())
        };
        int[] numbers = {1, 2, 3, 5};
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(latin1("%PDF-1.7\n"));
        int offset4 = out.size();
        out.write(latin1("4 0 obj\n<< /Length 5 0 R >>\nstream\n" + content + "\nendstream\nendobj\n"));
        StringBuilder header = new StringBuilder();
        StringBuilder body = new StringBuilder();
        for (int i = 0; i < numbers.length; i++) {
            header.append(numbers[i]).append(' ').append(body.length()).append(' ');
            body.append(inStream[i]).append('\n');
        }
        int offset6 = out.size();
        out.write(latin1("6 0 obj\n<< /Type /ObjStm /N 4 /First " + header.length()
                + " /Length " + (header.length() + body.length()) + " >>\nstream\n"
                + header + body + "\nendstream\nendobj\n"));
        int offset7 = out.size();
        int[] index = {-1, 0, 1, 2, -1, 3, -1, -1};
        int[] offsets = {0, 0, 0, 0, offset4, 0, offset6, offset7};
        ByteArrayOutputStream rows = new ByteArrayOutputStream();
        for (int number = 0; number < index.length; number++) {
            if (number == 0) {
                rows.write(new byte[] {0, 0, 0, 0, 0, (byte) 0xff, (byte) 0xff});
            } else if (index[number] == -1) {
                int offset = offsets[number];
                rows.write(new byte[] {1, (byte) (offset >> 24), (byte) (offset >> 16),
                        (byte) (offset >> 8), (byte) offset, 0, 0});
            } else {
                rows.write(new byte[] {2, 0, 0, 0, 6, 0, (byte) index[number]});
            }
        }
        out.write(latin1("7 0 obj\n<< /Type /XRef /Size 8 /W [1 4 2] /Root 1 0 R /Length "
                + rows.size() + " >>\nstream\n"));
        rows.writeTo(out);
        out.write(latin1("\nendstream\nendobj\nstartxref\n" + offset7 + "\n%%EOF\n"));
        return out.toByteArray();
    }

    @Test
    void aLengthInAnObjectStreamIsTheLengthOfTheStream() throws Exception {
        // It was not found, as the objects of the object streams were not
        // read yet, and the stream ended at the first endstream, the one in
        // its text, or lost the carriage return its data ends with.
        String[] contents = {
            "BT /F1 12 Tf 72 700 Td (a endstream b) Tj ET\nBT 72 680 Td (second line) Tj ET\n",
            "q Q\r"
        };
        for (String content : contents) {
            List<PDFobj> objects = TestSupport.read(pdfWithLengthInObjectStream(content));
            assertEquals(content, new String(objects.get(3).getData(), StandardCharsets.ISO_8859_1));
        }
    }

    @Test
    void theEmptyObjectsUpToAHighNumberAreTakenFromTheBudget() throws Exception {
        // A PDF of 2 MB that numbers its one object 2,000,000 made two million
        // empty objects, hundreds of bytes for each byte of the PDF.
        final byte[] pdf = pdfWithObjectNumbered(2000000, 2000000);
        Exception e = assertThrows(Exception.class, () -> TestSupport.read(pdf));
        assertEquals("The PDF of 2000000 bytes cannot hold an object numbered 2000000.", e.getMessage());
        // One of 1 MB numbered 300,000 is read, its empty objects within
        // those a PDF of its length may have.
        assertEquals(300000, TestSupport.read(pdfWithObjectNumbered(1000000, 300000)).size());
    }

    // Returns a PDF of size bytes of three objects and one more of the number.
    private static byte[] pdfWithObjectNumbered(int size, int number) throws Exception {
        String[] objects = {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>"
        };
        StringBuilder sb = new StringBuilder("%PDF-1.4\n");
        int[] offsets = new int[3];
        for (int i = 0; i < 3; i++) {
            offsets[i] = sb.length();
            sb.append(i + 1).append(" 0 obj\n").append(objects[i]).append("\nendobj\n");
        }
        String tail = number + " 0 obj\nnull\nendobj\n";
        String xref = String.format(Locale.ROOT,
                "xref\n0 4\n0000000000 65535 f \n%010d 00000 n \n%010d 00000 n \n%010d 00000 n \n%d 1\n",
                offsets[0], offsets[1], offsets[2], number);
        String trailer = "trailer\n<< /Size " + (number + 1) + " /Root 1 0 R >>\nstartxref\n";
        // The padding is a comment, and the offsets are written in 10 digits.
        int fixed = sb.length() + tail.length() + xref.length() + "0000000000 00000 n \n".length()
                + trailer.length() + "0000000000\n%%EOF\n".length();
        sb.append('%');
        for (int i = 0; i < size - fixed - 2; i++) {
            sb.append('x');
        }
        sb.append('\n');
        int objOffset = sb.length();
        sb.append(tail);
        int xrefOffset = sb.length();
        sb.append(xref);
        sb.append(String.format(Locale.ROOT, "%010d 00000 n \n", objOffset));
        sb.append(trailer);
        sb.append(String.format(Locale.ROOT, "%010d\n%%%%EOF\n", xrefOffset));
        return latin1(sb.toString());
    }
}
