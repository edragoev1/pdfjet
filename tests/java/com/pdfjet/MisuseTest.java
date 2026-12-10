/*
 * MisuseTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.pdfjet.encryption.Passwords;
import com.pdfjet.encryption.Permissions;
import java.io.ByteArrayOutputStream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.function.Executable;

/**
 * A program that uses the API the wrong way gets an exception, and complete()
 * then refuses to finish the document, so no broken PDF is written.
 */
class MisuseTest {
    private static final String EARLIER = "The PDF was not completed because of an earlier error: ";

    private static void assertRefused(PDF pdf, String message) {
        IllegalStateException e = assertThrows(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { pdf.complete(); }
        });
        assertEquals(EARLIER + message, e.getMessage());
    }

    private static String fails(Class<? extends RuntimeException> type, Executable executable) {
        return assertThrows(type, executable).getMessage();
    }

    @Test
    void aNumberThatIsNotFiniteOrTooLargeIsRefused() throws Exception {
        for (final float bad : new float[] {Float.NaN, Float.POSITIVE_INFINITY, -1e30f, 2147483648f}) {
            final PDF pdf = TestSupport.newPDF();
            final Page page = new Page(pdf, Letter.PORTRAIT);
            String message = fails(IllegalArgumentException.class, new Executable() {
                public void execute() throws Throwable { page.drawLine(10f, 10f, bad, 200f); }
            });
            assertEquals("A coordinate, size or width is NaN, infinite or too large for a PDF.", message);
            assertRefused(pdf, message);
        }
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        page.drawLine(0f, 0f, 100000000f, 0f);
        assertTrue(TestSupport.content(page).contains("100000000 792 l\n"), TestSupport.content(page));
    }

    @Test
    void aNaNFontSizeIsRefused() throws Exception {
        final PDF pdf = TestSupport.newPDF();
        final Font font = TestSupport.helvetica(pdf);
        final Page page = new Page(pdf, Letter.PORTRAIT);
        font.setSize(Float.NaN);
        fails(IllegalArgumentException.class, new Executable() {
            public void execute() throws Throwable { new TextLine(font, "Hello").setLocation(50f, 50f).drawOn(page); }
        });
    }

    @Test
    void aDashPatternIsAnArrayAndAPhase() throws Exception {
        Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        page.setStrokeDashPattern("[] 0");
        page.setStrokeDashPattern("[3 3] 0");
        page.setStrokeDashPattern(" [2.5 .5 1]  0.5 ");
        assertTrue(TestSupport.content(page).endsWith(" [2.5 .5 1]  0.5  d\n"), TestSupport.content(page));
        for (final String bad : new String[] {"3 3", "[3 3]", "[a] 0", "[0 0] 0", "[-1 2] 0", "[3-3] 0", "[1.5.5] 0",
                "[3 3] 0 ET", ""}) {
            final PDF pdf = TestSupport.newPDF();
            final Page page2 = new Page(pdf, Letter.PORTRAIT);
            String message = fails(IllegalArgumentException.class, new Executable() {
                public void execute() throws Throwable { page2.setStrokeDashPattern(bad); }
            });
            assertEquals("The dash pattern \"" + bad + "\" is not an array of non-negative numbers, "
                    + "not all zero, followed by a phase, such as \"[3 3] 0\".", message);
            assertEquals("", TestSupport.content(page2));
        }
    }

    @Test
    void aNegativePenWidthIsRefused() throws Exception {
        final Page page = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        assertEquals("The pen width cannot be negative.", fails(IllegalArgumentException.class, new Executable() {
            public void execute() throws Throwable { page.setPenWidth(-2f); }
        }));
        page.setPenWidth(0f);
    }

    @Test
    void theGraphicsStatesMustBePaired() throws Exception {
        final PDF pdf = TestSupport.newPDF();
        final Page page = new Page(pdf, Letter.PORTRAIT);
        String message = fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { page.restoreGraphicsState(); }
        });
        assertEquals("restoreGraphicsState was called without a matching saveGraphicsState.", message);
        assertEquals("", TestSupport.content(page));

        final PDF pdf2 = TestSupport.newPDF();
        new Page(pdf2, Letter.PORTRAIT).saveGraphicsState();
        message = fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { new Page(pdf2, Letter.PORTRAIT); }
        });
        assertEquals("A page ends with a saveGraphicsState that has no restoreGraphicsState.", message);

        final PDF pdf3 = TestSupport.newPDF();
        new Page(pdf3, Letter.PORTRAIT).saveGraphicsState();
        assertEquals("A page ends with a saveGraphicsState that has no restoreGraphicsState.",
                fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { pdf3.complete(); }
        }));
    }

    @Test
    void theMarkedContentMustBePaired() throws Exception {
        for (Compliance compliance : new Compliance[] {Compliance.PDF_1_7, Compliance.PDF_UA_1}) {
            PDF pdf = new PDF(new ByteArrayOutputStream(), compliance).setTitle("Test");
            final Page page = new Page(pdf, Letter.PORTRAIT);
            String message = fails(IllegalStateException.class, new Executable() {
                public void execute() throws Throwable { page.addEMC(); }
            });
            assertEquals("addEMC was called without a matching addBDC or addArtifactBMC.", message);

            final PDF pdf2 = new PDF(new ByteArrayOutputStream(), compliance).setTitle("Test");
            new Page(pdf2, Letter.PORTRAIT).addBDC(StructElem.P, "x", "x");
            assertEquals("A page ends with an addBDC or addArtifactBMC that has no addEMC.",
                    fails(IllegalStateException.class, new Executable() {
                public void execute() throws Throwable { pdf2.complete(); }
            }));

            PDF pdf3 = new PDF(new ByteArrayOutputStream(), compliance).setTitle("Test");
            Page page3 = new Page(pdf3, Letter.PORTRAIT);
            page3.addArtifactBMC();
            page3.addEMC();
            pdf3.complete();
        }
    }

    @Test
    void aWrittenPageCannotBeDrawnOn() throws Exception {
        final PDF pdf = TestSupport.newPDF();
        final Font font = TestSupport.helvetica(pdf);
        final Page page1 = new Page(pdf, Letter.PORTRAIT);
        new Page(pdf, Letter.PORTRAIT);
        String message = fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { new TextLine(font, "Late").setLocation(50f, 50f).drawOn(page1); }
        });
        assertEquals("The page was already written to the PDF: draw on a page before "
                + "creating the next page or completing the PDF.", message);
        assertRefused(pdf, message);
    }

    @Test
    void completeFinishesADocumentOnce() throws Exception {
        final PDF pdf = TestSupport.newPDF();
        new Page(pdf, Letter.PORTRAIT);
        pdf.complete();
        assertEquals("complete() was already called.", fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { pdf.complete(); }
        }));
        assertEquals("The PDF was already completed.", fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { new Page(pdf, Letter.PORTRAIT); }
        }));
    }

    @Test
    void aDocumentNeedsAPage() throws Exception {
        PDF pdf = TestSupport.newPDF();
        IllegalStateException e = assertThrows(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { pdf.complete(); }
        });
        assertEquals("A PDF needs at least one page.", e.getMessage());
    }

    @Test
    void aPageIsAddedOnceAndToItsOwnDocument() throws Exception {
        final PDF pdf = TestSupport.newPDF();
        final Page page = new Page(pdf, Letter.PORTRAIT, Page.DETACHED);
        pdf.addPage(page);
        assertEquals("The page was already added to the PDF.", fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { pdf.addPage(page); }
        }));

        final PDF pdf2 = TestSupport.newPDF();
        final Page foreign = new Page(TestSupport.newPDF(), Letter.PORTRAIT, Page.DETACHED);
        assertEquals("The page belongs to another PDF.", fails(IllegalArgumentException.class, new Executable() {
            public void execute() throws Throwable { pdf2.addPage(foreign); }
        }));
    }

    @Test
    void fontsImagesStampsAndGroupsBelongToOneDocument() throws Exception {
        final PDF other = TestSupport.newPDF();
        final PDF pdf = TestSupport.newPDF();
        final Page page = new Page(pdf, Letter.PORTRAIT);

        final Font font = TestSupport.helvetica(other);
        assertEquals("The font belongs to another PDF.", fails(IllegalArgumentException.class, new Executable() {
            public void execute() throws Throwable { new TextLine(font, "Hello").setLocation(50f, 50f).drawOn(page); }
        }));

        final Image image = new Image(other, TestSupport.open("tests/data/PngSuite/BASN2C08.PNG"));
        assertEquals("The image belongs to another PDF.", fails(IllegalArgumentException.class, new Executable() {
            public void execute() throws Throwable { image.setLocation(50f, 50f).drawOn(page); }
        }));

        final Stamp stamp = new Stamp(other).setSize(50f, 50f);
        stamp.complete();
        assertEquals("The stamp belongs to another PDF.", fails(IllegalArgumentException.class, new Executable() {
            public void execute() throws Throwable { stamp.drawOn(page); }
        }));
        final Stamp stamp2 = new Stamp(pdf).setSize(50f, 50f);
        assertEquals("The font belongs to another PDF.", fails(IllegalArgumentException.class, new Executable() {
            public void execute() throws Throwable { stamp2.addFont(font); }
        }));

        final OptionalContentGroup group = new OptionalContentGroup(other, "Layer");
        group.add(new Rect(0f, 0f, 1f, 1f));
        assertEquals("The optional content group belongs to another PDF.",
                fails(IllegalArgumentException.class, new Executable() {
            public void execute() throws Throwable { group.drawOn(page); }
        }));
    }

    @Test
    void aStampIsCompletedOnceBeforeItIsDrawn() throws Exception {
        final PDF pdf = TestSupport.newPDF();
        final Page page = new Page(pdf, Letter.PORTRAIT);
        final Stamp stamp = new Stamp(pdf).setSize(50f, 50f);
        assertEquals("Call complete() on the stamp before drawing it.",
                fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { stamp.drawOn(page); }
        }));

        final PDF pdf2 = TestSupport.newPDF();
        final Stamp stamp2 = new Stamp(pdf2).setSize(50f, 50f);
        stamp2.complete();
        assertEquals("complete() was already called on the stamp.", fails(IllegalStateException.class,
                new Executable() {
            public void execute() throws Throwable { stamp2.complete(); }
        }));
        assertEquals("The stamp was already completed.", fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { stamp2.drawRect(0f, 0f, 10f, 10f); }
        }));
    }

    @Test
    void stampTextNeedsAFontAndAText() throws Exception {
        final PDF pdf = TestSupport.newPDF();
        final Stamp stamp = new Stamp(pdf).setSize(100f, 50f);
        for (final TextParameters parameters : new TextParameters[] {
                new TextParameters().setText("Paid"), new TextParameters().setFont(TestSupport.helvetica(pdf))}) {
            assertEquals("Stamp text needs a font and a text.", fails(IllegalArgumentException.class, new Executable() {
                public void execute() throws Throwable { stamp.drawText(parameters); }
            }));
        }
    }

    @Test
    void stampTextAddsItsFont() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        final PDF pdf = new PDF(bos);
        Font font = new Font(pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        final Font core = TestSupport.helvetica(pdf);
        final Stamp stamp = new Stamp(pdf).setSize(100f, 50f);
        assertEquals("A stamp draws text with an embedded font, not a core or CJK font.",
                fails(IllegalArgumentException.class, new Executable() {
            public void execute() throws Throwable { stamp.drawText(core, 12f, 5f, 20f, "Paid"); }
        }));
        stamp.drawText(font, 12f, 5f, 20f, "Paid");
        stamp.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        assertTrue(raw.contains("/Font <<\n/F" + font.objNumber + " " + font.objNumber + " 0 R\n"), raw);
    }

    @Test
    void encryptionAndComplianceComeBeforeTheContent() throws Exception {
        final PDF pdf = TestSupport.newPDF();
        TestSupport.helvetica(pdf);
        assertEquals("Set the encryption before adding fonts, images or pages to the PDF.",
                fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { new Encryption(pdf, new Passwords(), new Permissions()); }
        }));
        assertEquals("Set the compliance before adding fonts, images or pages to the PDF.",
                fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { pdf.setCompliance(Compliance.PDF_UA_1); }
        }));
        pdf.setCompliance(Compliance.PDF_1_7);   // No change.

        final PDF pdf2 = TestSupport.newPDF();
        new Page(pdf2, Letter.PORTRAIT, Page.DETACHED);
        assertEquals("Set the compliance before adding fonts, images or pages to the PDF.",
                fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { pdf2.setCompliance(Compliance.PDF_UA_1); }
        }));

        final PDF pdf3 = TestSupport.newPDF();
        final Encryption encryption = new Encryption(pdf3, new Passwords(), new Permissions());
        TestSupport.helvetica(pdf3);
        assertEquals("Set the encryption before adding fonts, images or pages to the PDF.",
                fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { pdf3.setEncryption(encryption); }
        }));
    }

    @Test
    void aPageIsFromThreeTo14400PointsWideAndHigh() throws Exception {
        new Page(TestSupport.newPDF(), new PageSize(3f, 3f));
        new Page(TestSupport.newPDF(), new PageSize(14400f, 14400f));
        for (final PageSize bad : new PageSize[] {
                new PageSize(0f, 0f), new PageSize(612f, 2f), new PageSize(14401f, 792f), new PageSize(Float.NaN,
                        792f)}) {
            final PDF pdf = TestSupport.newPDF();
            assertEquals("A page must be from 3 to 14400 points wide and high.",
                    fails(IllegalArgumentException.class, new Executable() {
                public void execute() throws Throwable { new Page(pdf, bad); }
            }));
        }
    }

    @Test
    void theXmpMetadataLeavesOutControlCharacters() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1).setTitle("Test");
        pdf.setTitle("Report\u0001 2026\uFFFF \uD800");
        new Page(pdf, Letter.PORTRAIT);
        pdf.complete();
        String raw = new String(bos.toByteArray(), "UTF-8");
        assertTrue(raw.contains("<rdf:li xml:lang=\"x-default\">Report 2026 </rdf:li>"), raw);
    }

    @Test
    void aZeroSizeImageStampOrContainerDrawsNothing() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        Image image = new Image(pdf, TestSupport.open("tests/data/PngSuite/BASN2C08.PNG"));
        image.scaleBy(0f);
        image.setLocation(50f, 50f).drawOn(page);
        Stamp stamp = new Stamp(pdf).setSize(50f, 50f);
        stamp.complete();
        stamp.scaleBy(0f).setLocation(50f, 50f).drawOn(page);
        Container container = new Container(100f, 100f);
        container.add(new Rect(0f, 0f, 10f, 10f));
        container.scaleBy(0f).setLocation(50f, 50f).drawOn(page);
        assertFalse(TestSupport.content(page).contains(" cm\n"), TestSupport.content(page));
    }

    // The objects of a small PDF, as read() returns them.
    private static java.util.List<PDFobj> existingObjects() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        new TextLine(TestSupport.helvetica(pdf), "Existing").setLocation(50f, 50f).drawOn(new Page(pdf,
                Letter.PORTRAIT));
        pdf.complete();
        return TestSupport.read(bos.toByteArray());
    }

    @Test
    void theObjectsOfAnExistingPdfComeBeforeTheContent() throws Exception {
        final java.util.List<PDFobj> objects = existingObjects();
        String message = "Add the objects of an existing PDF before fonts, images or pages "
                + "are added to the PDF: object 1 is already taken.";

        final PDF pdf = TestSupport.newPDF();
        TestSupport.helvetica(pdf);     // Object 1, which the objects would replace.
        assertEquals(message, fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { pdf.addResourceObjects(objects); }
        }));
        assertRefused(pdf, message);

        final PDF pdf2 = TestSupport.newPDF();
        TestSupport.helvetica(pdf2);
        assertEquals(message, fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { pdf2.addObjects(objects); }
        }));

        // An embedded font only reserves its number, written at complete: the
        // objects could take it too (the review of 9 October 2026).
        final PDF pdf4 = TestSupport.newPDF();
        new Font(pdf4, TestSupport.file("fonts/IBMPlexSans/IBMPlexSans-Regular.otf").getPath());
        assertEquals(message, fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { pdf4.addObjects(objects); }
        }));

        // The objects first, and the font after them.
        PDF pdf3 = TestSupport.newPDF();
        pdf3.addResourceObjects(objects);
        TestSupport.helvetica(pdf3);
        new Page(pdf3, Letter.PORTRAIT);
        pdf3.complete();
    }

    @Test
    void theObjectsOfAnExistingPdfCannotBeAddedToAnEncryptedPdf() throws Exception {
        final java.util.List<PDFobj> objects = existingObjects();
        final PDF pdf = TestSupport.newPDF();
        pdf.setEncryption(new Encryption(pdf, new Passwords(), new Permissions()));
        String message = "The objects of an existing PDF cannot be added to an encrypted PDF.";
        assertEquals(message, fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { pdf.addResourceObjects(objects); }
        }));
        assertRefused(pdf, message);
    }

    @Test
    void aPdfACannotBeEncrypted() throws Exception {
        final PDF pdf = new PDF(new ByteArrayOutputStream(), Compliance.PDF_A_2B);
        final Encryption encryption = new Encryption(pdf, new Passwords(), new Permissions());
        String message = "A PDF/A document cannot be encrypted.";
        assertEquals(message, fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { pdf.setEncryption(encryption); }
        }));
        assertRefused(pdf, message);

        // Nor one that is PDF/UA too.
        final PDF both = new PDF(new ByteArrayOutputStream(), Compliance.PDF_A_3A_UA_1).setTitle("Test");
        final Encryption encryptionOfBoth = new Encryption(both, new Passwords(), new Permissions());
        assertEquals(message, fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { both.setEncryption(encryptionOfBoth); }
        }));

        // A PDF/UA document can be.
        PDF ua = new PDF(new ByteArrayOutputStream(), Compliance.PDF_UA_1).setTitle("Test");
        ua.setEncryption(new Encryption(ua, new Passwords(), new Permissions()));
    }

    // Set after the encryption, a PDF/A compliance is refused for what it is,
    // and another compliance for the order, since the encryption is written
    // for it.
    @Test
    void theComplianceIsSetBeforeTheEncryption() throws Exception {
        final PDF pdf = new PDF(new ByteArrayOutputStream());
        pdf.setEncryption(new Encryption(pdf, new Passwords(), new Permissions()));
        assertEquals("A PDF/A document cannot be encrypted.", fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { pdf.setCompliance(Compliance.PDF_A_2B); }
        }));

        final PDF ua = new PDF(new ByteArrayOutputStream());
        ua.setEncryption(new Encryption(ua, new Passwords(), new Permissions()));
        assertEquals("Set the compliance before the encryption, which is written for it.",
                fails(IllegalStateException.class, new Executable() {
                    public void execute() throws Throwable { ua.setCompliance(Compliance.PDF_UA_1); }
                }));
    }

    // An image object of a PDF that was read, with no /Filter, is copied
    // with no "/Filter " that takes /Width for its value; one with no stream
    // is refused before any of it is written, and the PDF completes whole
    // (review of 17 October 2026)
    @Test
    void anImageObjectOfAReadPdfIsCopiedWhole() throws Exception {
        String unfiltered = "%PDF-1.4\n1 0 obj\n<< /Type /XObject /Subtype /Image /Width 2 /Height 1"
                + " /BitsPerComponent 8 /ColorSpace /DeviceGray /Length 2 >>\nstream\nAB\nendstream\nendobj\n"
                + "2 0 obj\n<< /Type /XObject /Subtype /Image /Width 10 /Height 10 /BitsPerComponent 8"
                + " /ColorSpace /DeviceGray >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n";
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        java.util.List<PDFobj> objects = pdf.read(new java.io.ByteArrayInputStream(
                unfiltered.getBytes(java.nio.charset.StandardCharsets.ISO_8859_1)));
        new Image(pdf, objects.get(0));
        IllegalArgumentException e = assertThrows(IllegalArgumentException.class, () -> new Image(pdf, objects.get(1)));
        assertEquals("The image object has no stream.", e.getMessage());
        new Page(pdf, Letter.PORTRAIT);
        pdf.complete();
        String written = new String(bos.toByteArray(), java.nio.charset.StandardCharsets.ISO_8859_1);
        assertFalse(written.contains("/Filter \n"), "an empty /Filter");
        assertFalse(written.contains("/BitsPerComponent \n"), "an empty /BitsPerComponent");
        assertTrue(written.contains("/Subtype /Image\n/Width 2\n"));
        assertEquals(1, written.split("/Subtype /Image", -1).length - 1, "one image object, whole");
    }

    // The /Contents of a page, not that of an annotation in its /Annots
    // before it: the note's string was taken for the page's content
    // (review of 17 October 2026)
    @Test
    void thePagesContentsIsItsOwnNotAnAnnotations() throws Exception {
        String text = "%PDF-1.4\n1 0 obj\n<< /Type /Page /Annots [ << /Subtype /Text /Contents (note) >> ]"
                + " /Contents 2 0 R >>\nendobj\n2 0 obj\n<< /Length 4 >>\nstream\nq Q\n\nendstream\nendobj\n"
                + "trailer\n<< /Root 1 0 R >>\n%%EOF\n";
        PDF pdf = new PDF(new ByteArrayOutputStream());
        java.util.List<PDFobj> objects = pdf.read(new java.io.ByteArrayInputStream(
                text.getBytes(java.nio.charset.StandardCharsets.ISO_8859_1)));
        PDFobj page = objects.get(0);
        assertEquals(java.util.Arrays.asList(2), page.getObjectNumbers("/Contents"));
        PDFobj contents = page.getContentObject(objects);
        assertTrue(contents != null && contents.stream != null, "the page's own content stream");
    }

    // The first page of a big table is a page of its PDF: one of another PDF
    // was drawn on, its mistakes recorded on the other (review of 17 October 2026)
    @Test
    void aBigTableStartsOnlyOnAPageOfItsPDF() throws Exception {
        final PDF pdf = TestSupport.newPDF();
        final Font font = TestSupport.helvetica(pdf);
        final Page foreign = new Page(TestSupport.newPDF(), Letter.PORTRAIT);
        assertEquals("The page belongs to another PDF.", fails(IllegalArgumentException.class, new Executable() {
            public void execute() throws Throwable {
                new BigTable(pdf, font, font, Letter.PORTRAIT).setFirstPage(foreign, 100f);
            }
        }));
    }

    // A lone surrogate is written as the replacement character, EF BF BD, as
    // in the other ports: Java's getBytes made it '?' (review of
    // 17 October 2026)
    @Test
    void aLoneSurrogateIsTheReplacementCharacter() throws Exception {
        org.junit.jupiter.api.Assertions.assertArrayEquals(
                new byte[] {'a', (byte) 0xEF, (byte) 0xBF, (byte) 0xBD, 'b', (byte) 0xF0, (byte) 0x9F, (byte) 0x98, (
                byte) 0x80},
                Util.utf8("a\uD800b\uD83D\uDE00"));
        org.junit.jupiter.api.Assertions.assertArrayEquals(
                new com.pdfjet.qrcode.QRCode("a\uFFFDb", com.pdfjet.qrcode.ErrorCorrectionLevel.M).getModules(),
                new com.pdfjet.qrcode.QRCode("a\uDC00b", com.pdfjet.qrcode.ErrorCorrectionLevel.M).getModules());
        org.junit.jupiter.api.Assertions.assertArrayEquals(
                new com.pdfjet.datamatrix.DataMatrix("a\uFFFDb").getModules(),
                new com.pdfjet.datamatrix.DataMatrix("a\uDC00b").getModules());
    }

    // The width and height of an image object are numbers in decimal, in the
    // four ports: Java read 100f and hex (review of 17 October 2026)
    @Test
    void theSizeOfAnImageObjectIsANumberInDecimal() throws Exception {
        for (String width : new String[] {"NaN", "nan", "100f", "0x10", "inf", " 12", "5 0 R"}) {
            PDFobj obj = new PDFobj();
            obj.dict = new java.util.ArrayList<String>(java.util.Arrays.asList(
                    "<<", "/Type", "/XObject", "/Subtype", "/Image", "/Width", width, "/Height", "1", ">>"));
            obj.stream = new byte[1];
            assertEquals("The /Width of the image object is not a number: " + width,
                    org.junit.jupiter.api.Assertions.assertThrows(IllegalArgumentException.class,
                            () -> new Image(TestSupport.newPDF(), obj)).getMessage());
        }
        PDFobj obj = new PDFobj();
        obj.dict = new java.util.ArrayList<String>(java.util.Arrays.asList(
                "<<", "/Type", "/XObject", "/Subtype", "/Image", "/Width", "1e400", "/Height", "12.7", ">>"));
        obj.stream = new byte[1];
        Image image = new Image(TestSupport.newPDF(), obj);
        assertEquals((float) Integer.MAX_VALUE, image.getWidth());
        assertEquals(12f, image.getHeight());
    }

    // The numbers of a /MediaBox are in decimal, as in the four ports: Java
    // read 595f and hex, and Go and Swift hex (review of 17 October 2026)
    @Test
    void theNumbersOfAMediaBoxAreInDecimal() {
        for (String width : new String[] {"595f", "0x253p0", "595d"}) {
            PDFobj page = new PDFobj();
            page.dict = new java.util.ArrayList<String>(java.util.Arrays.asList(
                    "<<", "/Type", "/Page", "/MediaBox", "[", "0", "0", width, "842", "]", ">>"));
            assertEquals(Letter.PORTRAIT.getWidth(), page.getPageSize().getWidth(), width);
        }
        PDFobj page = new PDFobj();
        page.dict = new java.util.ArrayList<String>(java.util.Arrays.asList(
                "<<", "/Type", "/Page", "/MediaBox", "[", "0", "0", "595", "842", "]", ">>"));
        assertEquals(595f, page.getPageSize().getWidth());
    }

    // A number in decimal, as the four ports read one of an image object or of
    // a /MediaBox (review of 17 October 2026)
    @Test
    void aDecimalNumber() {
        for (String text : new String[] {"1", "-1.5", ".5", "5.", "1e3", "1E-3", "+.5e+2", "0012"}) {
            assertTrue(Util.isDecimalNumber(text), text);
        }
        for (String text : new String[] {"", "+", ".", "-.", "e3", "1e", "1e+", "0x10", "1f", " 1", "1 ",
                "1_0", "inf", "NaN", "1.2.3"}) {
            assertFalse(Util.isDecimalNumber(text), text);
        }
    }

    // NaN and absurd sizes are the port's error, not a hang or a crash (the review
    // of 30 October 2026, G6 to G8).
    @Test
    void naNAndAbsurdSizesAreRefused() throws Exception {
        final PDF frames = TestSupport.newPDF();
        final TextFrame frame = new TextFrame(TestSupport.helvetica(frames), java.util.Arrays.asList(
                "Hello frame text"))
                .setWidth(120f).setHeight(200f);
        frame.setLocation(Float.NaN, Float.NaN);
        String message = fails(IllegalArgumentException.class, new Executable() {
            public void execute() throws Throwable { frame.drawOn(new Page(frames, Letter.PORTRAIT)); }
        });
        assertEquals("The text frame's location and size must be numbers, not NaN or infinite.", message);
        assertFalse(frame.hasMoreText());

        final PDF bars = TestSupport.newPDF();
        final Font font = TestSupport.helvetica(bars);
        message = fails(IllegalArgumentException.class, new Executable() {
            public void execute() throws Throwable {
                new BarChart(font, font).setCategories("a").addSeries("one", new float[] {1f})
                        .setFractionDigits(1 << 30).drawOn(new Page(bars, Letter.PORTRAIT));
            }
        });
        assertEquals("The fraction digits of a chart are at most 100.", message);
        message = fails(IllegalArgumentException.class, new Executable() {
            public void execute() throws Throwable {
                new SimpleBarChart(font, font).add("a", 1f).setFractionDigits(1 << 30)
                        .drawOn(new Page(TestSupport.newPDF(), Letter.PORTRAIT));
            }
        });
        assertEquals("The fraction digits of a chart are at most 100.", message);

        for (final float size : new float[] {Float.NaN, Float.POSITIVE_INFINITY, 1e30f}) {
            fails(IllegalArgumentException.class, new Executable() {
                public void execute() throws Throwable {
                    new SimpleLineChart(font, font).setSize(size, size).setCategories("a", "b")
                            .addLine("one", new float[] {1f, 2f}).drawOn(new Page(TestSupport.newPDF(),
                                    Letter.PORTRAIT));
                }
            });
        }
    }

    // An annotation drawn on a page read from a PDF was lost without a word,
    // as the page keeps its own /Annots (9.2.4).
    @Test
    void anAnnotationOnAPageReadFromAPDFIsRefused() throws Exception {
        java.util.List<PDFobj> objects = TestSupport.read(PDFTest.pdfWithObjects(new String[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"}));
        final PDF pdf = TestSupport.newPDF();
        final Page page = new Page(pdf, pdf.getPageObjects(objects).get(0));
        final TextAnnotation note = new TextAnnotation();
        note.setLocation(70f, 70f);
        note.setSize(24f, 24f);
        note.setContents("A note");
        String message = fails(IllegalStateException.class, new Executable() {
            public void execute() throws Throwable { note.drawOn(page); }
        });
        assertEquals("A page read from a PDF cannot take annotations, links or attached files: "
                + "PDFjet draws on such a page, and keeps the annotations it has.", message);
        assertRefused(pdf, message);
    }
}
