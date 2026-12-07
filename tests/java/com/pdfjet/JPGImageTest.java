/*
 * JPGImageTest.java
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
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.file.Files;
import org.junit.jupiter.api.Test;

/**
 * A CMYK JPEG that Adobe software wrote, as resources/images/cmyk.jpg is, has
 * an APP14 marker and stores its inks inverted, so the image is written with a
 * Decode array that inverts them back; one without the marker is written as
 * it is.
 */
class JPGImageTest {
    private static final String CMYK = "resources/images/cmyk.jpg";

    // Returns the JPEG without its APP14 segment.
    private static byte[] withoutAPP14(byte[] jpeg) {
        for (int i = 2; i + 3 < jpeg.length; i++) {
            if ((jpeg[i] & 0xFF) == 0xFF && (jpeg[i + 1] & 0xFF) == 0xEE) {
                int end = i + 2 + (((jpeg[i + 2] & 0xFF) << 8) | (jpeg[i + 3] & 0xFF));
                byte[] stripped = new byte[jpeg.length - (end - i)];
                System.arraycopy(jpeg, 0, stripped, 0, i);
                System.arraycopy(jpeg, end, stripped, i, jpeg.length - end);
                return stripped;
            }
        }
        return jpeg;
    }

    private static String pdfWith(byte[] jpeg) throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        new Image(pdf, new ByteArrayInputStream(jpeg)).drawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.complete();
        return TestSupport.latin1(bos.toByteArray());
    }

    @Test
    void theInksOfACmykJpegAreInvertedBackOnlyWhenAdobeSoftwareWroteIt() throws Exception {
        assumeTrue(TestSupport.file(CMYK).exists(), "the images directory is not here");
        byte[] jpeg = Files.readAllBytes(TestSupport.file(CMYK).toPath());
        assertTrue(new JPGImage(new ByteArrayInputStream(jpeg)).isAdobe());
        assertTrue(pdfWith(jpeg).contains("/Decode [1.0 0.0 1.0 0.0 1.0 0.0 1.0 0.0]"));

        byte[] plain = withoutAPP14(jpeg);
        assertFalse(new JPGImage(new ByteArrayInputStream(plain)).isAdobe());
        String raw = pdfWith(plain);
        assertTrue(raw.contains("/DeviceCMYK"), raw.substring(0, 200));
        assertFalse(raw.contains("/Decode ["));
    }

    // A CMYK JPEG of Adobe software copied from a PDF that was read keeps the
    // /Decode array that inverts its inks back: without it, the copy would be
    // drawn as a negative (the review of 28 October 2026).
    @Test
    void aCmykJpegCopiedFromAPDFThatWasReadKeepsItsDecodeArray() throws Exception {
        assumeTrue(TestSupport.file(CMYK).exists(), "the images directory is not here");
        byte[] jpeg = Files.readAllBytes(TestSupport.file(CMYK).toPath());
        String want = "[ 1.0 0.0 1.0 0.0 1.0 0.0 1.0 0.0 ]";
        java.util.List<PDFobj> read = imageObjects(TestSupport.read(pdfWith(jpeg).getBytes("ISO-8859-1")));
        assertEquals(1, read.size());
        assertEquals(want, read.get(0).getValue("/Decode"));
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        new Image(pdf, read.get(0)).drawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.complete();
        java.util.List<PDFobj> copies = imageObjects(TestSupport.read(bos.toByteArray()));
        assertEquals(1, copies.size());
        assertEquals(want, copies.get(0).getValue("/Decode"));
        assertEquals("/DeviceCMYK", copies.get(0).getValue("/ColorSpace"));
        assertTrue(java.util.Arrays.equals(jpeg, copies.get(0).stream));
    }

    // The image objects, in the order of their numbers.
    private static java.util.List<PDFobj> imageObjects(java.util.List<PDFobj> objects) {
        java.util.List<PDFobj> images = new java.util.ArrayList<PDFobj>();
        for (PDFobj obj : objects) {
            if (obj.getValue("/Subtype").equals("/Image")) {
                images.add(obj);
            }
        }
        return images;
    }

    // The frame header of the JPEG is what PDFjet reads it for, so a marker
    // before it that is read as one more segment hides it.

    // Returns a JPEG of 8 by 8 pixels: the SOI marker, the bytes given, and a
    // frame header of the number of color components.
    private static byte[] jpegOf(byte[] before, int components) throws Exception {
        ByteArrayOutputStream jpeg = new ByteArrayOutputStream();
        jpeg.write(new byte[] {(byte) 0xFF, (byte) 0xD8});
        jpeg.write(before);
        int length = 8 + 3*components;
        jpeg.write(new byte[] {(byte) 0xFF, (byte) 0xC0, (byte) (length >> 8), (byte) length,
                8, 0, 8, 0, 8, (byte) components});
        for (int i = 0; i < components; i++) {
            jpeg.write(new byte[] {(byte) (i + 1), 0x11, 0});
        }
        jpeg.write(scanOf(components));
        return jpeg.toByteArray();
    }

    // Returns a scan of the color components, its header and two bytes of
    // data, and the EOI marker, which a JPEG cut short has not.
    private static byte[] scanOf(int components) {
        int length = 6 + 2*components;
        byte[] scan = new byte[2 + length + 4];
        scan[0] = (byte) 0xFF;
        scan[1] = (byte) 0xDA;
        scan[2] = (byte) (length >> 8);
        scan[3] = (byte) length;
        scan[4] = (byte) components;
        for (int i = 0; i < components; i++) {
            scan[5 + 2*i] = (byte) (i + 1);
        }
        int at = 5 + 2*components;
        scan[at + 1] = 63;
        scan[at + 3] = 0x12;
        scan[at + 4] = 0x34;
        scan[at + 5] = (byte) 0xFF;
        scan[at + 6] = (byte) 0xD9;
        return scan;
    }

    // Returns the JPEG without its scan: the header alone.
    private static byte[] headerOf(byte[] jpeg, int components) {
        return java.util.Arrays.copyOf(jpeg, jpeg.length - scanOf(components).length);
    }

    // Returns an APP14 segment of the bytes.
    private static byte[] app14(int... payload) {
        byte[] segment = new byte[4 + payload.length];
        segment[0] = (byte) 0xFF;
        segment[1] = (byte) 0xEE;
        segment[2] = (byte) ((payload.length + 2) >> 8);
        segment[3] = (byte) (payload.length + 2);
        for (int i = 0; i < payload.length; i++) {
            segment[4 + i] = (byte) payload[i];
        }
        return segment;
    }

    // The segment Adobe software writes: "Adobe", the version, two flags and
    // the color transform.
    private static final byte[] ADOBE_APP14 =
            app14('A', 'd', 'o', 'b', 'e', 0, 100, 0, 0, 0, 0, 2);

    @Test
    void theMarkersWithoutAParameterSegmentAreNotReadAsSegments() throws Exception {
        byte[][] markers = {
                {(byte) 0xFF, 0x00, 0x30},      // A stuffed 0xFF byte
                {(byte) 0xFF, (byte) 0xD3},     // A restart marker
                {(byte) 0xFF, 0x01},            // A TEM marker
                {(byte) 0xFF, (byte) 0xD8},     // A nested SOI marker
                {(byte) 0xFF, (byte) 0xFF},     // A fill byte
        };
        for (byte[] before : markers) {
            JPGImage image = new JPGImage(new ByteArrayInputStream(jpegOf(before, 3)));
            assertTrue(image.getWidth() == 8 && image.getHeight() == 8 &&
                    image.getColorComponents() == 3, "the frame header is hidden");
        }
    }

    @Test
    void aJPEGThatEndsBeforeItsFrameHeaderFails() {
        assertThrows(IOException.class, () -> new JPGImage(new ByteArrayInputStream(
                new byte[] {(byte) 0xFF, (byte) 0xD8, (byte) 0xFF, (byte) 0xD9})));
    }

    @Test
    void aJPEGOfOtherThanEightBitsPerComponentFails() throws Exception {
        // A PDF image stream of DCTDecode data delivers eight bit samples, and
        // PDFjet writes 8 as the bits per component, so a 12-bit JPEG would be
        // drawn as noise rather than refused.
        for (int precision : new int[] {0, 12, 16}) {
            byte[] jpeg = jpegOf(new byte[0], 3);
            jpeg[6] = (byte) precision;     // After the SOI marker, the SOF0 marker and the length
            assertThrows(IOException.class,
                    () -> new JPGImage(new ByteArrayInputStream(jpeg)));
        }
        new JPGImage(new ByteArrayInputStream(jpegOf(new byte[0], 3)));
    }

    @Test
    void aFrameHeaderOfTheWrongLengthFails() throws Exception {
        // The frame header holds three bytes for each component after its
        // eight, which libjpeg checks; a reader a PDF is drawn with refuses an
        // image of another length, where MuPDF draws nothing and says "Bogus
        // marker length", so PDFjet does not embed one.
        for (int wrong : new int[] {17 - 3, 17 + 3}) {
            byte[] jpeg = jpegOf(new byte[0], 3);
            jpeg[5] = (byte) wrong;     // The low byte of the length of the frame header
            assertThrows(IOException.class,
                    () -> new JPGImage(new ByteArrayInputStream(jpeg)));
        }
        new JPGImage(new ByteArrayInputStream(jpegOf(new byte[0], 3)));
    }

    @Test
    void onlyTheWholeAdobeAPP14SegmentMarksTheImage() throws Exception {
        assertTrue(new JPGImage(new ByteArrayInputStream(
                jpegOf(ADOBE_APP14, 4))).isAdobe());

        // Adobe's segment is twelve bytes; a shorter one is another APP14.
        assertFalse(new JPGImage(new ByteArrayInputStream(
                jpegOf(app14('A', 'd', 'o', 'b', 'e'), 4))).isAdobe());
    }

    @Test
    void theAdobeAPP14SegmentIsFoundAfterTheFrameHeader() throws Exception {
        // libjpeg reads the markers of a header to the scan, so an APP14 segment
        // between the frame header and the scan marks the image too; one after
        // the scan, which no header reads, does not.
        byte[] header = headerOf(jpegOf(new byte[0], 4), 4);
        ByteArrayOutputStream after = new ByteArrayOutputStream();
        after.write(header);
        after.write(ADOBE_APP14);
        after.write(scanOf(4));
        assertTrue(new JPGImage(new ByteArrayInputStream(after.toByteArray())).isAdobe());

        ByteArrayOutputStream afterTheScan = new ByteArrayOutputStream();
        afterTheScan.write(header);
        afterTheScan.write(new byte[] {(byte) 0xFF, (byte) 0xDA, 0x00, 0x02});
        afterTheScan.write(ADOBE_APP14);
        afterTheScan.write(new byte[] {(byte) 0xFF, (byte) 0xD9});
        assertFalse(new JPGImage(new ByteArrayInputStream(afterTheScan.toByteArray())).isAdobe());
    }

    @Test
    void theComponentsOfTheFrameHeaderAreNotReadAsMarkers() throws Exception {
        // The component specifications fill the rest of the frame header and can
        // hold any bytes, the 0xFF of a marker among them; here they are the
        // bytes of an Adobe APP14 segment, which is none.
        byte[] jpeg = jpegOf(new byte[0], 4);
        byte[] components = {(byte) 0xFF, (byte) 0xEE, 0x00, 0x0E,
                'A', 'd', 'o', 'b', 'e', 0x00, 0x64, 0x00};
        System.arraycopy(components, 0, jpeg, jpeg.length - scanOf(4).length - 12, 12);
        assertFalse(new JPGImage(new ByteArrayInputStream(jpeg)).isAdobe());
    }

    @Test
    void aJPEGCutShortIsRefused() throws Exception {
        // As in an upload or a copy: one that ends in its image data, or
        // before it, is refused; not one whose thumbnail, in an APP1 segment
        // before the scan, ends with its own EOI marker, nor one with data
        // after its end, which cameras append (5 October 2026).
        byte[] whole = jpegOf(new byte[0], 3);
        for (byte[] cut : new byte[][] {
                java.util.Arrays.copyOf(whole, whole.length - 2), headerOf(whole, 3),
                java.util.Arrays.copyOf(whole, 10)}) {
            assertThrows(Exception.class, () -> new JPGImage(new ByteArrayInputStream(cut)));
        }
        Exception e = assertThrows(Exception.class, () -> new JPGImage(
                new ByteArrayInputStream(java.util.Arrays.copyOf(whole, whole.length - 2))));
        assertEquals(JPGImage.CUT_SHORT, e.getMessage());

        byte[] thumbnail = {(byte) 0xFF, (byte) 0xE1, 0x00, 0x08, 'E', 'x', 'i', 'f',
                (byte) 0xFF, (byte) 0xD9};
        byte[] withThumbnail = jpegOf(thumbnail, 3);
        e = assertThrows(Exception.class, () -> new JPGImage(new ByteArrayInputStream(
                java.util.Arrays.copyOf(withThumbnail, withThumbnail.length - 2))));
        assertEquals(JPGImage.CUT_SHORT, e.getMessage());
        assertNotNull(new JPGImage(new ByteArrayInputStream(withThumbnail)));

        ByteArrayOutputStream trailer = new ByteArrayOutputStream();
        trailer.write(whole);
        trailer.write("trailer".getBytes("UTF-8"));
        assertNotNull(new JPGImage(new ByteArrayInputStream(trailer.toByteArray())));
    }

    // A JPEG whose only fault is a missing end-of-image marker, its scans
    // whole, is drawn, the marker added; one that stops in its scan is still
    // refused.
    @Test
    void aJPEGWithoutItsEndMarkerIsDrawnWhenItsScanIsWhole() throws Exception {
        for (String name : new String[] {"restart.jpg", "orientation-1.jpg"}) {
            byte[] data = Files.readAllBytes(TestSupport.file("tests/data/jpeg/" + name).toPath());
            assertEquals(0xFF, data[data.length - 2] & 0xFF, name);
            assertEquals(0xD9, data[data.length - 1] & 0xFF, name);
            byte[] without = java.util.Arrays.copyOf(data, data.length - 2);
            assertTrue(java.util.Arrays.equals(data, new JPGImage(without).getData()),
                    name + " without its end marker: the end marker is not added");
            assertTrue(pdfWith(without).contains("/Subtype /Image"), name);
            for (int cut : new int[] {data.length/2, data.length - 40}) {
                byte[] shorter = java.util.Arrays.copyOf(data, cut);
                Exception e = assertThrows(Exception.class, () -> new JPGImage(shorter));
                assertEquals(JPGImage.CUT_SHORT, e.getMessage(), name + " cut at " + cut);
            }
        }
    }

    @Test
    void anotherAPP14SegmentDoesNotUnmarkAnAdobeImage() throws Exception {
        ByteArrayOutputStream before = new ByteArrayOutputStream();
        before.write(ADOBE_APP14);
        before.write(app14('N', 'o', 't', ' ', 'A', 'd', 'o', 'b', 'e', 0, 0, 0));
        assertTrue(new JPGImage(new ByteArrayInputStream(
                jpegOf(before.toByteArray(), 4))).isAdobe());
    }

    @Test
    void theJfifDensityGivesTheSizeTheImageIsDrawnAt() throws Exception {
        // The JFIF segment of a JPEG holds the pixel density and the unit it
        // is in, and says how large the image is meant to be. cmyk.jpg is
        // 1200 by 800 pixels at 300 dots per inch, which is 288 by 192 points.
        JPGImage jpg = new JPGImage(TestSupport.open("resources/images/cmyk.jpg"));
        assertEquals(1200, jpg.getWidth());
        assertEquals(800, jpg.getHeight());
        assertEquals(288f, jpg.getPhysicalWidth(), 0.01f);
        assertEquals(192f, jpg.getPhysicalHeight(), 0.01f);

        PDF pdf = TestSupport.newPDF();
        Image image = new Image(pdf, TestSupport.open("resources/images/cmyk.jpg"));
        assertEquals(288f, image.getWidth(), 0.01f, "the image is not drawn at the size it asks for");
        assertEquals(192f, image.getHeight(), 0.01f, "the image is not drawn at the size it asks for");
    }

    @Test
    void aJfifDensityThatGivesNoSizeIsPassedOver() throws Exception {
        // Unit 0 of the JFIF segment is the ratio of the two axes and says
        // nothing about how large the image is, and a JPEG with no JFIF
        // segment at all gives no size either. Both keep one point for each
        // of their pixels.
        JPGImage ratio = new JPGImage(TestSupport.open("resources/images/italy-admin.jpg"));
        assertEquals(0f, ratio.getPhysicalWidth(), "a ratio is not a size");
        JPGImage none = new JPGImage(TestSupport.open("resources/images/gr-map.jpg"));
        assertEquals(0f, none.getPhysicalWidth(), "there is no JFIF segment");

        PDF pdf = TestSupport.newPDF();
        Image image = new Image(pdf, TestSupport.open("resources/images/italy-admin.jpg"));
        assertEquals(ratio.getWidth(), image.getWidth(), 0.01f);
        assertEquals(ratio.getHeight(), image.getHeight(), 0.01f);
    }

    @Test
    void theJfifDensityLeavesThePixelsOfTheImageObjectAlone() throws Exception {
        // The size the image is drawn at is not the size of its samples: the
        // image object of the PDF holds the pixels, whatever the segment says.
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Image image = new Image(pdf, TestSupport.open("resources/images/cmyk.jpg"));
        image.setLocation(0f, 0f);
        image.drawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        assertTrue(raw.contains("/Width 1200\n"), "the image object lost the pixels of the image");
        assertTrue(raw.contains("/Height 800\n"), "the image object lost the pixels of the image");
    }
    // The PDF of one image drawn on a page, the image made from a copy of the
    // bytes of its file, which are overwritten after the image is made, before
    // it is drawn and the PDF completed, when asked.
    private static byte[] imagePDF(byte[] file, boolean overwrite) throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        byte[] buf = file.clone();
        Image image = new Image(pdf, buf);
        if (overwrite) {
            java.util.Arrays.fill(buf, (byte) 0xA5);
        }
        image.drawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.complete();
        return bos.toByteArray();
    }

    // The PDF of imagePDF without its ID, a new one for each document, and the
    // time it was made.
    private static String pdfOf(byte[] file, boolean overwrite) throws Exception {
        byte[] bytes = imagePDF(file, overwrite);
        return TestSupport.latin1(bytes).replace(TestSupport.trailerID(bytes), "")
                .replaceAll("\\d{4}-?\\d\\d-?\\d\\dT?\\d\\d:?\\d\\d:?\\d\\dZ", "")
                .replaceAll("/CreationDate <[0-9a-f]*>", "");
    }

    // The bytes given to the constructor are the caller's to reuse after it:
    // overwritten then, the PDF is the one of bytes left as they were, and its
    // image is the image of the file, a JPEG as it is and the indexes of the
    // palette of a PNG, f147fd07 their CRC-32 as Go's image/png decodes them.
    // This test compared the PDF of the bytes with the one of a stream of
    // them, which the constructor of a stream makes with the one of bytes, so
    // it compared a code path with itself (the review of 28 October 2026).
    @Test
    void theBytesOfAnImageFileCanBeReusedAfterTheImageIsMade() throws Exception {
        for (String name : new String[] {"resources/images/italy-admin.jpg", "resources/images/cmyk.jpg",
                "resources/images/ee-map.png",
                "tests/data/jpeg/restart.jpg"}) {
            assumeTrue(TestSupport.file(name).exists(), "the images directory is not here");
            byte[] file = Files.readAllBytes(TestSupport.file(name).toPath());
            assertEquals(pdfOf(file, false), pdfOf(file, true), name);
            java.util.List<PDFobj> images = imageObjects(TestSupport.read(imagePDF(file, true)));
            assertEquals(1, images.size(), name);
            if (name.endsWith(".jpg")) {
                assertEquals("/DCTDecode", images.get(0).getValue("/Filter"), name);
                assertTrue(java.util.Arrays.equals(file, images.get(0).stream), name);
            } else {
                java.util.zip.CRC32 crc = new java.util.zip.CRC32();
                crc.update(images.get(0).getData());
                assertEquals("f147fd07", String.format("%08x", crc.getValue()), name);
            }
        }
        // A JPEG with bytes after its end marker, as cameras append, is read
        // past the last two bytes, as it was.
        byte[] data = Files.readAllBytes(TestSupport.file("tests/data/jpeg/restart.jpg").toPath());
        byte[] trailing = java.util.Arrays.copyOf(data, data.length + 3);
        assertTrue(java.util.Arrays.equals(trailing, new JPGImage(trailing).getData()));
    }
}
