/*
 * ReadPageAnnotationTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * An annotation drawn on a page read from a PDF joins the page's own
 * annotations: they were lost without a word until 9.2.4.
 */
class ReadPageAnnotationTest {
    private static final String CATALOG = "<< /Type /Catalog /Pages 2 0 R >>";
    private static final String PAGES = "<< /Type /Pages /Kids [3 0 R] /Count 1 >>";

    // Draws a note at 70, 100 on the first page of the PDF, adds or merges its
    // objects, and returns the objects of the PDF written.
    private static List<PDFobj> annotated(String[] objects, boolean merge) throws Exception {
        List<PDFobj> read = TestSupport.read(PDFTest.pdfWithObjects(objects));
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Page page = new Page(pdf, pdf.getPageObjects(read).get(0));
        TextAnnotation note = new TextAnnotation();
        note.setLocation(70f, 100f);
        note.setSize(24f, 24f);
        note.setTitle("Reviewer");
        note.setContents("Check this date.");
        note.drawOn(page);
        page.complete(read);
        if (merge) {
            pdf.merge(read);
        } else {
            pdf.addObjects(read);
        }
        pdf.complete();
        return TestSupport.read(bos.toByteArray());
    }

    // The numbers of the annotations of the first page, of its array or of the
    // array that is an object of its own.
    private static List<Integer> annots(List<PDFobj> objects) {
        PDFobj page = new PDF().getPageObjects(objects).get(0);
        List<String> value = page.valueTokens("/Annots");
        if (value.size() == 3 && value.get(2).equals("R")) {
            PDFobj array = PDFobj.objectAt(objects, value.get(0));
            value = array.dict.subList(array.dict.indexOf("["), array.dict.lastIndexOf("]") + 1);
        }
        List<Integer> numbers = new ArrayList<Integer>();
        for (int i = 0; i + 2 < value.size(); i++) {
            if (value.get(i + 2).equals("R")) {
                numbers.add(Integer.parseInt(value.get(i)));
                i += 2;
            }
        }
        return numbers;
    }

    // The note among the annotations, with its rectangle.
    private static PDFobj note(List<PDFobj> objects) {
        for (int number : annots(objects)) {
            PDFobj obj = PDFobj.objectNumbered(objects, number);
            if (obj != null && "/Text".equals(obj.getValue("/Subtype"))) {
                return obj;
            }
        }
        return null;
    }

    private static void assertRect(PDFobj note, String rect) {
        assertNotNull(note, "no note on the page");
        assertEquals(rect, note.getValue("/Rect"));
    }

    @Test
    void aPageWithNoAnnotationsGetsTheNote() throws Exception {
        for (boolean merge : new boolean[] {false, true}) {
            List<PDFobj> objects = annotated(new String[] {CATALOG, PAGES,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"}, merge);
            assertEquals(1, annots(objects).size(), "merge " + merge);
            assertRect(note(objects), "[ 70 668 94 692 ]");
        }
    }

    @Test
    void aPageKeepsItsAnnotationsAndGetsTheNote() throws Exception {
        for (boolean merge : new boolean[] {false, true}) {
            List<PDFobj> objects = annotated(new String[] {CATALOG, PAGES,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> /Annots [4 0 R] >>",
                "<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] >>"}, merge);
            assertEquals(2, annots(objects).size(), "merge " + merge);
            assertRect(note(objects), "[ 70 668 94 692 ]");
        }
    }

    @Test
    void anArrayThatIsAnObjectOfItsOwnGetsTheNote() throws Exception {
        for (boolean merge : new boolean[] {false, true}) {
            List<PDFobj> objects = annotated(new String[] {CATALOG, PAGES,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> /Annots 4 0 R >>",
                "[5 0 R]",
                "<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] >>"}, merge);
            assertEquals(2, annots(objects).size(), "merge " + merge);
            assertRect(note(objects), "[ 70 668 94 692 ]");
        }
    }

    @Test
    void anAnnotationThatIsADictionaryInTheArrayStays() throws Exception {
        List<PDFobj> objects = annotated(new String[] {CATALOG, PAGES,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> "
                    + "/Annots [<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] >>] >>"}, false);
        String annots = String.join(" ", new PDF().getPageObjects(objects).get(0).valueTokens("/Annots"));
        assertTrue(annots.contains("/Square"), annots);
        assertRect(note(objects), "[ 70 668 94 692 ]");
    }

    @Test
    void theNoteIsPlacedFromTheCornerOfTheMediaBox() throws Exception {
        // The content is drawn from the corner of the /MediaBox; the note was
        // not, and sat 100 points off it.
        List<PDFobj> objects = annotated(new String[] {CATALOG, PAGES,
            "<< /Type /Page /Parent 2 0 R /MediaBox [100 100 712 892] /Resources << >> >>"}, false);
        assertRect(note(objects), "[ 170 768 194 792 ]");
    }

    // The objects of a PDF of one page, with a note drawn on the page and the
    // page completed.
    private static List<PDFobj> completedNote() throws Exception {
        List<PDFobj> read = TestSupport.read(PDFTest.pdfWithObjects(new String[] {CATALOG, PAGES,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"}));
        PDF pdf = new PDF(new ByteArrayOutputStream());
        Page page = new Page(pdf, pdf.getPageObjects(read).get(0));
        TextAnnotation note = new TextAnnotation();
        note.setLocation(70f, 100f);
        note.setSize(24f, 24f);
        note.setContents("Check this date.");
        note.drawOn(page);
        page.complete(read);
        return read;
    }

    // For every page of the PDF that has annotations, the number of its one
    // annotation, which has to be a note that the PDF has.
    private static List<Integer> pageNotes(byte[] pdf) throws Exception {
        List<PDFobj> objects = TestSupport.read(pdf);
        List<Integer> notes = new ArrayList<Integer>();
        List<PDFobj> pages = new PDF().getPageObjects(objects);
        for (int i = 0; i < pages.size(); i++) {
            List<String> value = pages.get(i).valueTokens("/Annots");
            if (value.isEmpty()) {
                continue;
            }
            assertEquals(5, value.size(), "page " + (i + 1) + ": /Annots " + value);
            int number = Integer.parseInt(value.get(1));
            PDFobj obj = PDFobj.objectNumbered(objects, number);
            assertTrue(obj != null && "/Text".equals(obj.getValue("/Subtype")),
                    "page " + (i + 1) + ": annotation " + number + " is not a note the PDF has");
            notes.add(number);
        }
        return notes;
    }

    // The objects of a page that has a note, merged twice to repeat the page,
    // gave both pages the second number: the first page's annotation was never
    // written (review of 11 December 2026, A). A note is an annotation of one
    // page, so each page has its own.
    @Test
    void aPageMergedTwiceHasANoteOfItsOwnEachTime() throws Exception {
        List<PDFobj> read = completedNote();
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.merge(read);
        pdf.merge(read);
        pdf.complete();
        List<Integer> notes = pageNotes(bos.toByteArray());
        assertEquals(2, notes.size());
        assertTrue(!notes.get(0).equals(notes.get(1)), "the notes of the pages are " + notes);
    }

    // Merged into two PDFs, the note was written in the first under the number
    // the second gave it (review of 11 December 2026, A).
    @Test
    void aPageMergedIntoTwoPDFsHasItsNoteInEach() throws Exception {
        List<PDFobj> read = completedNote();
        ByteArrayOutputStream bos1 = new ByteArrayOutputStream();
        ByteArrayOutputStream bos2 = new ByteArrayOutputStream();
        PDF pdf1 = new PDF(bos1);
        PDF pdf2 = new PDF(bos2);
        // The second PDF has a page of its own first, so that the numbers differ.
        new Page(pdf2, Letter.PORTRAIT);
        pdf1.merge(read);
        pdf2.merge(read);
        pdf1.complete();
        pdf2.complete();
        assertEquals(1, pageNotes(bos1.toByteArray()).size());
        assertEquals(1, pageNotes(bos2.toByteArray()).size());
    }

    // A link on a page read from a PDF to a destination on that page: complete
    // refused the document, as the destinations of a read page were never
    // known (review of 11 December 2026, B).
    @Test
    void aLinkGoesToADestinationOnAReadPage() throws Exception {
        for (boolean merge : new boolean[] {false, true}) {
            List<PDFobj> read = TestSupport.read(PDFTest.pdfWithObjects(new String[] {CATALOG, PAGES,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 100 612 892] /Resources << >> >>"}));
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            PDF pdf = new PDF(bos);
            Page page = new Page(pdf, pdf.getPageObjects(read).get(0));
            page.addDestination("top", 10f);
            Rect rect = new Rect(70f, 100f, 100f, 20f);
            rect.setGoToAction("top");
            rect.drawOn(page);
            page.complete(read);
            if (merge) {
                pdf.merge(read);
            } else {
                pdf.addObjects(read);
            }
            pdf.complete();
            List<PDFobj> objects = TestSupport.read(bos.toByteArray());
            PDFobj pageObj = new PDF().getPageObjects(objects).get(0);
            String dest = null;
            for (int number : annots(objects)) {
                PDFobj obj = PDFobj.objectNumbered(objects, number);
                if (obj != null && "/Link".equals(obj.getValue("/Subtype"))) {
                    dest = obj.getValue("/Dest");
                }
            }
            // The top of the page is at 892, and the destination 10 points below it.
            assertEquals("[ " + pageObj.number + " 0 R /XYZ 0 882 0 ]", dest, "merge " + merge);
        }
    }
}
