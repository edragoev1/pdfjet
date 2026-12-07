/*
 * PNGImageTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.pdfjet.encryption.Passwords;
import com.pdfjet.encryption.Permissions;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.FilterInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.zip.CRC32;
import org.junit.jupiter.api.Test;

/**
 * PNG decoding against the PngSuite images. The samples are compared as the
 * CRC-32 of the decompressed data. MuPDF and Pillow decode the 8-bit, filtered
 * and palette images, and the alpha of BASN6A08, BASN4A08 and TP1N3P08, to the
 * same samples, and Pillow the colors of BASN6A08 and the gray of BASN4A08; the
 * 1, 2, 4 and 16 bit grayscale and 16 bit RGB samples keep their bit depth here.
 * Every CRC of the table was read from Pillow as well as from this decoder.
 *
 * <p>The table covers the bit depths and the color types, the five filter
 * types, the four deflate levels, the images written in one, two, four and
 * nine IDAT chunks, the palette images of every width from 1 to 40 pixels,
 * and the transparency of a palette against four background colors.
 */
class PNGImageTest {
    // name, width, height, color type, bit depth, sample bytes, sample CRC, alpha bytes, alpha CRC
    private static final String[][] SUITE = {
        {"BASN0G01", "32", "32", "0", "1", "128", "b71a0667", "", ""},
        {"BASN0G02", "32", "32", "0", "2", "256", "c429db1d", "", ""},
        {"BASN0G04", "32", "32", "0", "4", "512", "8089a6e9", "", ""},
        {"BASN0G08", "32", "32", "0", "8", "1024", "784b4a4e", "", ""},
        {"BASN0G16", "32", "32", "0", "16", "2048", "9362f0f0", "", ""},
        {"BASN2C08", "32", "32", "2", "8", "3072", "7855b9bf", "", ""},
        {"BASN2C16", "32", "32", "2", "16", "6144", "c278125a", "", ""},
        {"BASN4A16", "32", "32", "4", "16", "2048", "992bd988", "1024", "8ce873a2"},
        {"BASN6A16", "32", "32", "6", "16", "6144", "cd7d40ad", "1024", "8ce873a2"},
        {"BGAN6A16", "32", "32", "6", "16", "6144", "cd7d40ad", "1024", "8ce873a2"},
        {"BGGN4A16", "32", "32", "4", "16", "2048", "992bd988", "1024", "8ce873a2"},
        {"BGYN6A16", "32", "32", "6", "16", "6144", "cd7d40ad", "1024", "8ce873a2"},
        {"BASN3P01", "32", "32", "3", "1", "3072", "31ec284b", "", ""},
        {"BASN3P02", "32", "32", "3", "2", "3072", "279a463a", "", ""},
        {"BASN3P04", "32", "32", "3", "4", "3072", "3a9e038e", "", ""},
        {"BASN3P08", "32", "32", "3", "8", "3072", "ff6e2940", "", ""},
        {"BASN6A08", "32", "32", "6", "8", "3072", "a9b0c6b5", "1024", "fa6029ad"},
        {"TP1N3P08", "32", "32", "3", "8", "3072", "8b0a6c2c", "1024", "f83b2838"},
        {"F00N2C08", "32", "32", "2", "8", "3072", "3f1d66ad", "", ""},
        {"F01N2C08", "32", "32", "2", "8", "3072", "11c1b27e", "", ""},
        {"F02N2C08", "32", "32", "2", "8", "3072", "7f1ca785", "", ""},
        {"F03N2C08", "32", "32", "2", "8", "3072", "31645d89", "", ""},
        {"F04N2C08", "32", "32", "2", "8", "3072", "77056a6f", "", ""},
        {"F00N0G08", "32", "32", "0", "8", "1024", "1f18265f", "", ""},
        {"F04N0G08", "32", "32", "0", "8", "1024", "b8006228", "", ""},
        {"S01N3P01", "1", "1", "3", "1", "3", "d243369f", "", ""},
        {"S05N3P02", "5", "5", "3", "2", "75", "1242b6fb", "", ""},
        {"BGAN6A08", "32", "32", "6", "8", "3072", "a9b0c6b5", "1024", "fa6029ad"},
        {"F01N0G08", "32", "32", "0", "8", "1024", "1868217f", "", ""},
        {"F02N0G08", "32", "32", "0", "8", "1024", "79b9c9de", "", ""},
        {"F03N0G08", "32", "32", "0", "8", "1024", "a373c644", "", ""},
        {"OI1N0G16", "32", "32", "0", "16", "2048", "9362f0f0", "", ""},
        {"OI1N2C16", "32", "32", "2", "16", "6144", "c278125a", "", ""},
        {"OI2N0G16", "32", "32", "0", "16", "2048", "9362f0f0", "", ""},
        {"OI2N2C16", "32", "32", "2", "16", "6144", "c278125a", "", ""},
        {"OI4N0G16", "32", "32", "0", "16", "2048", "9362f0f0", "", ""},
        {"OI4N2C16", "32", "32", "2", "16", "6144", "c278125a", "", ""},
        {"OI9N0G16", "32", "32", "0", "16", "2048", "9362f0f0", "", ""},
        {"OI9N2C16", "32", "32", "2", "16", "6144", "c278125a", "", ""},
        {"S02N3P01", "2", "2", "3", "1", "12", "9e931d85", "", ""},
        {"S03N3P01", "3", "3", "3", "1", "27", "6916380e", "", ""},
        {"S04N3P01", "4", "4", "3", "1", "48", "c2e0d49b", "", ""},
        {"S06N3P02", "6", "6", "3", "2", "108", "d7589540", "", ""},
        {"S07N3P02", "7", "7", "3", "2", "147", "d2ccf489", "", ""},
        {"S08N3P02", "8", "8", "3", "2", "192", "2ba1b03e", "", ""},
        {"S09N3P02", "9", "9", "3", "2", "243", "9762d2ed", "", ""},
        {"S32N3P04", "32", "32", "3", "4", "3072", "ad01f44d", "", ""},
        {"S33N3P04", "33", "33", "3", "4", "3267", "d2f4ae68", "", ""},
        {"S34N3P04", "34", "34", "3", "4", "3468", "bbeda3f7", "", ""},
        {"S35N3P04", "35", "35", "3", "4", "3675", "99293acf", "", ""},
        {"S36N3P04", "36", "36", "3", "4", "3888", "f51a96e0", "", ""},
        {"S37N3P04", "37", "37", "3", "4", "4107", "920758a4", "", ""},
        {"S38N3P04", "38", "38", "3", "4", "4332", "eb3bf324", "", ""},
        {"S39N3P04", "39", "39", "3", "4", "4563", "c06d7da1", "", ""},
        {"S40N3P04", "40", "40", "3", "4", "4800", "0d4658a0", "", ""},
        {"TBBN3P08", "32", "32", "3", "8", "3072", "8b0a6c2c", "1024", "f83b2838"},
        {"TBGN3P08", "32", "32", "3", "8", "3072", "8b0a6c2c", "1024", "f83b2838"},
        {"TBWN3P08", "32", "32", "3", "8", "3072", "8b0a6c2c", "1024", "f83b2838"},
        {"TBYN3P08", "32", "32", "3", "8", "3072", "8b0a6c2c", "1024", "f83b2838"},
        {"Z00N2C08", "32", "32", "2", "8", "3072", "f8f7d651", "", ""},
        {"Z03N2C08", "32", "32", "2", "8", "3072", "f8f7d651", "", ""},
        {"Z06N2C08", "32", "32", "2", "8", "3072", "f8f7d651", "", ""},
        {"Z09N2C08", "32", "32", "2", "8", "3072", "f8f7d651", "", ""},
    };

    private static String crc(byte[] data) {
        CRC32 crc = new CRC32();
        crc.update(data);
        return String.format("%08x", crc.getValue());
    }

    private static PNGImage decode(String name) throws Exception {
        InputStream in = TestSupport.open("tests/data/PngSuite/" + name + ".PNG");
        try {
            return new PNGImage(in);
        } finally {
            in.close();
        }
    }

    @Test
    void decodesThePngSuiteImages() throws Exception {
        for (String[] row : SUITE) {
            PNGImage png = decode(row[0]);
            String name = row[0];
            assertEquals(Integer.parseInt(row[1]), png.getWidth(), name);
            assertEquals(Integer.parseInt(row[2]), png.getHeight(), name);
            assertEquals(Integer.parseInt(row[3]), png.getColorType(), name);
            assertEquals(Integer.parseInt(row[4]), png.getBitDepth(), name);
            byte[] samples = Decompressor.inflate(png.getData());
            assertEquals(Integer.parseInt(row[5]), samples.length, name);
            assertEquals(row[6], crc(samples), name);
            if (row[7].isEmpty()) {
                assertNull(png.getAlpha(), name);
            } else {
                byte[] alpha = Decompressor.inflate(png.getAlpha());
                assertEquals(Integer.parseInt(row[7]), alpha.length, name);
                assertEquals(row[8], crc(alpha), name);
            }
        }
    }

    @Test
    void theTransparentColorOfAGrayscaleOrTruecolorPngIsItsColorKeyMask() throws Exception {
        // The samples are as they were, with no soft mask: TBRN2C08 has the
        // samples of TP1N3P08.
        PNGImage png = decode("TBRN2C08");
        assertEquals("8b0a6c2c", crc(Decompressor.inflate(png.getData())));
        assertNull(png.getAlpha());
        assertArrayEquals(new int[] {127, 127, 127, 127, 127, 127}, png.getColorKeyMask());
        // In the bits of the samples: 4 and 16 bits of gray, 16 bits of RGB.
        assertArrayEquals(new int[] {7, 7}, decode("TBBN1G04").getColorKeyMask());
        assertArrayEquals(new int[] {32639, 32639}, decode("TBWN1G16").getColorKeyMask());
        assertArrayEquals(new int[] {32639, 32639, 32639, 32639, 32639, 32639},
                decode("TBBN2C16").getColorKeyMask());
        assertNull(decode("BASN2C08").getColorKeyMask());
    }

    // A PNG of one pixel, a sample of the bit depth, of the color type, with
    // the tRNS chunk.
    private static byte[] pngWithTrns(int bitDepth, int colorType, byte[] trns) {
        int bytes = (colorType == 2) ? 3 * bitDepth / 8 : 1;
        java.util.zip.Deflater deflater = new java.util.zip.Deflater();
        deflater.setInput(new byte[1 + bytes]);
        deflater.finish();
        byte[] idat = new byte[64];
        idat = java.util.Arrays.copyOf(idat, deflater.deflate(idat));
        deflater.end();
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        bos.write(new byte[] {(byte) 0x89, 'P', 'N', 'G', '\r', '\n', 0x1A, '\n'}, 0, 8);
        chunk(bos, "IHDR", ByteBuffer.allocate(13).putInt(1).putInt(1)
                .put((byte) bitDepth).put((byte) colorType).array());
        chunk(bos, "tRNS", trns);
        chunk(bos, "IDAT", idat);
        chunk(bos, "IEND", new byte[0]);
        return bos.toByteArray();
    }

    @Test
    void theBitsOfTheImageAreReadOfATrnsSampleAndAChunkOfAnotherLengthIsIgnored() throws Exception {
        assertArrayEquals(new int[] {200, 200},
                new PNGImage(new ByteArrayInputStream(pngWithTrns(8, 0, new byte[] {0, (byte) 200})))
                .getColorKeyMask());
        // The bits of the image, as libpng reads them: 255 in 1 bit is white.
        assertArrayEquals(new int[] {1, 1},
                new PNGImage(new ByteArrayInputStream(pngWithTrns(1, 0, new byte[] {0, (byte) 255})))
                .getColorKeyMask());
        assertArrayEquals(new int[] {0, 0},
                new PNGImage(new ByteArrayInputStream(pngWithTrns(4, 0, new byte[] {0, 16}))).getColorKeyMask());
        // Chunks of another length than the samples of a pixel.
        for (byte[] png : new byte[][] {
                pngWithTrns(8, 0, new byte[] {0, 1, 0, 2, 0, 3}),
                pngWithTrns(8, 2, new byte[] {0, 1, 0, 2})}) {
            assertNull(new PNGImage(new ByteArrayInputStream(png)).getColorKeyMask());
        }
    }

    @Test
    void theImageOfAPngWithATransparentColorHasItsMask() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        new Image(pdf, TestSupport.open("tests/data/PngSuite/TBRN2C08.PNG"));
        new Image(pdf, TestSupport.open("tests/data/PngSuite/TBWN1G16.PNG"));
        new Page(pdf, Letter.PORTRAIT);
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        assertTrue(raw.contains("/Mask [127 127 127 127 127 127]\n"), raw.substring(0, Math.min(raw.length(), 2000)));
        assertTrue(raw.contains("/Mask [32639 32639]\n"));
        assertFalse(raw.contains("/SMask"));
        // And an image added to the objects of a PDF that was read.
        java.util.List<PDFobj> objects = new java.util.ArrayList<PDFobj>();
        new Image(objects, TestSupport.open("tests/data/PngSuite/TBRN2C08.PNG"));
        String dict = String.join(" ", objects.get(objects.size() - 1).dict);
        assertTrue(dict.contains("/Mask [ 127 127 127 127 127 127 ]"), dict);
    }

    @Test
    void rejectsDataThatIsNotAPng() {
        assertThrows(Exception.class, () -> new PNGImage(new ByteArrayInputStream("not a png file".getBytes(
                "US-ASCII"))));
    }

    @Test
    void anImageFromAPngHasItsSize() throws Exception {
        InputStream in = TestSupport.open("tests/data/PngSuite/BASN2C08.PNG");
        try {
            Image image = new Image(TestSupport.newPDF(), in);
            assertEquals(32f, image.getWidth(), 0f);
            assertEquals(32f, image.getHeight(), 0f);
        } finally {
            in.close();
        }
    }

    // A PNG file with the IHDR of the size, bit depth and color type, a PLTE
    // chunk when there is a palette, and one IDAT chunk.
    private static byte[] png(int width, int height, int bitDepth, int colorType, byte[] palette, byte[] idat) {
        return png(width, height, bitDepth, colorType, 0, 0, palette, idat);
    }

    // The same file with the compression and the filter method of its IHDR
    // chunk, which are 0 in every PNG file that is defined.
    private static byte[] png(int width, int height, int bitDepth, int colorType,
            int compression, int filter, byte[] palette, byte[] idat) {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        bos.write(new byte[] {(byte) 0x89, 'P', 'N', 'G', '\r', '\n', 0x1A, '\n'}, 0, 8);
        ByteBuffer ihdr = ByteBuffer.allocate(13);
        ihdr.putInt(width).putInt(height).put((byte) bitDepth).put((byte) colorType)
                .put((byte) compression).put((byte) filter);
        chunk(bos, "IHDR", ihdr.array());
        if (palette != null) {
            chunk(bos, "PLTE", palette);
        }
        if (idat != null) {
            chunk(bos, "IDAT", idat);
        }
        chunk(bos, "IEND", new byte[0]);
        return bos.toByteArray();
    }

    private static void chunk(ByteArrayOutputStream bos, String type, byte[] data) {
        byte[] name = type.getBytes(StandardCharsets.US_ASCII);
        CRC32 crc = new CRC32();
        crc.update(name);
        crc.update(data);
        bos.write(ByteBuffer.allocate(4).putInt(data.length).array(), 0, 4);
        bos.write(name, 0, 4);
        bos.write(data, 0, data.length);
        bos.write(ByteBuffer.allocate(4).putInt((int) crc.getValue()).array(), 0, 4);
    }

    private static String decodeError(byte[] png) {
        return assertThrows(Exception.class, () -> new PNGImage(new ByteArrayInputStream(png))).getMessage();
    }

    @Test
    void decodesTheRowsOfTheImageAndIgnoresDataAfterThem() throws Exception {
        byte[] rgb = {1, 2, 3, 4, 5, 6};
        byte[] rows = {0, 1, 2, 3, 4, 5, 6};
        byte[] longer = {0, 1, 2, 3, 4, 5, 6, 9, 9, 9};
        for (byte[] data : new byte[][] {rows, longer}) {
            PNGImage png = new PNGImage(new ByteArrayInputStream(png(2, 1, 8, 2, null, Compressor.deflate(data))));
            assertArrayEquals(rgb, Decompressor.inflate(png.getData()));
        }
    }

    @Test
    void rejectsImageDataShorterThanTheImage() {
        byte[] rows = {0, 1, 2, 3};
        assertEquals("The PNG image data is shorter than the image.",
                decodeError(png(2, 1, 8, 2, null, Compressor.deflate(rows))));
    }

    // A PNG whose header claims rows of tens of millions of pixels over a few
    // bytes of image data fails as data shorter than the image, and takes
    // memory for the data it has, not for the rows it claims: fuzzing found
    // 88 bytes that took 1.2 GB.
    @Test
    void aWideHeaderOverLittleDataTakesLittleMemory() {
        com.sun.management.ThreadMXBean threads =
                (com.sun.management.ThreadMXBean) java.lang.management.ManagementFactory.getThreadMXBean();
        long thread = Thread.currentThread().getId();
        byte[] idat = Compressor.deflate(new byte[1]);
        for (byte[] png : new byte[][] {
                png(60000000, 1, 8, 0, null, idat),             // Gray, its IDAT embedded
                png(20000000, 2, 8, 6, null, idat),             // RGB and alpha, decoded
                png(50000000, 1, 8, 3, new byte[6], idat)}) {   // Palette, decoded
            long before = threads.getThreadAllocatedBytes(thread);
            assertEquals("The PNG image data is shorter than the image.", decodeError(png));
            long allocated = threads.getThreadAllocatedBytes(thread) - before;
            assertTrue(allocated < 16 << 20, allocated + " bytes allocated");
        }
    }

    @Test
    void rejectsAnImageLargerThanTheLimitBeforeDecodingIt() {
        // 20000 x 20000 RGB samples are 1.2 GB.
        assertEquals("The PNG image is larger than 268435456 bytes.",
                decodeError(png(20000, 20000, 8, 2, null, Compressor.deflate(new byte[1]))));
        // 10000 x 10000 palette indexes of 1 bit are 12.5 MB, but 400 MB of RGB and alpha.
        assertEquals("The PNG image is larger than 268435456 bytes.",
                decodeError(png(10000, 10000, 1, 3, new byte[6], Compressor.deflate(new byte[1]))));
        // The largest size, where the sizes multiplied overflow a long.
        int max = Integer.MAX_VALUE;
        assertEquals("The PNG image is larger than 268435456 bytes.",
                decodeError(png(max, max, 16, 6, null, Compressor.deflate(new byte[1]))));
        assertEquals("The PNG image is larger than 268435456 bytes.",
                decodeError(png(max, max, 1, 3, new byte[6], Compressor.deflate(new byte[1]))));
        assertEquals("The PNG image is larger than 268435456 bytes.",
                decodeError(png(max, 1, 16, 6, null, Compressor.deflate(new byte[1]))));
    }

    @Test
    void rejectsAnInvalidSizeBitDepthColorTypeOrPalette() {
        byte[] idat = Compressor.deflate(new byte[] {0, 0, 0, 0});
        assertEquals("Invalid PNG image size.", decodeError(png(0, 1, 8, 2, null, idat)));
        assertEquals("Invalid PNG image size.", decodeError(png(-1, 1, 8, 2, null, idat)));
        assertEquals("Invalid PNG bit depth 4 for color type 2.", decodeError(png(1, 1, 4, 2, null, idat)));
        assertEquals("Invalid PNG color type 5.", decodeError(png(1, 1, 8, 5, null, idat)));
        assertEquals("Invalid PNG color type 200.", decodeError(png(1, 1, 8, 200, null, idat)));
        assertEquals("Invalid PNG bit depth 200 for color type 2.", decodeError(png(1, 1, 200, 2, null, idat)));
        assertEquals("The PNG palette image has no PLTE chunk.", decodeError(png(1, 1, 8, 3, null, idat)));
        assertEquals("The PNG image has no image data.", decodeError(png(1, 1, 8, 2, null, null)));
    }

    @Test
    void aPaletteIndexPastThePaletteIsBlack() throws Exception {
        // A palette of 2 colors, and the indexes 1, 2 and 255.
        byte[] palette = {10, 20, 30, 40, 50, 60};
        PNGImage png = new PNGImage(new ByteArrayInputStream(
                png(3, 1, 8, 3, palette, Compressor.deflate(new byte[] {0, 1, 2, (byte) 255}))));
        assertArrayEquals(new byte[] {40, 50, 60, 0, 0, 0, 0, 0, 0}, Decompressor.inflate(png.getData()));
    }

    @Test
    void rejectsAPaletteOfNoColorsOrMoreThan256() {
        byte[] idat = Compressor.deflate(new byte[] {0, 0});
        assertEquals("Incorrect palette length.", decodeError(png(1, 1, 8, 3, new byte[0], idat)));
        assertEquals("Incorrect palette length.", decodeError(png(1, 1, 8, 3, new byte[3*257], idat)));
        assertEquals("Incorrect palette length.", decodeError(png(1, 1, 8, 3, new byte[4], idat)));
    }

    @Test
    void rejectsAnUnknownCompressionOrFilterMethod() throws Exception {
        // Only the deflate compression method and the adaptive filter method
        // are defined. libpng refuses a file of another one, and so does
        // Pillow for the filter method, where the rows of this one would be
        // read as if it were 0.
        byte[] idat = Compressor.deflate(new byte[] {0, 0});
        assertEquals("Unknown PNG compression method.",
                decodeError(png(1, 1, 8, 0, 1, 0, null, idat)));
        assertEquals("Unknown PNG filter method.",
                decodeError(png(1, 1, 8, 0, 0, 1, null, idat)));
        new PNGImage(new ByteArrayInputStream(png(1, 1, 8, 0, 0, 0, null, idat)));
    }

    // A 1 x 1 gray PNG of the interlace method, with a chunk of the type and
    // data after its IHDR chunk when the type is not null.
    private static byte[] pngWithChunk(int interlace, String type, byte[] data) {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        bos.write(new byte[] {(byte) 0x89, 'P', 'N', 'G', '\r', '\n', 0x1A, '\n'}, 0, 8);
        chunk(bos, "IHDR", new byte[] {0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, (byte) interlace});
        if (type != null) {
            chunk(bos, type, data);
        }
        chunk(bos, "IDAT", Compressor.deflate(new byte[] {0, 0}));
        chunk(bos, "IEND", new byte[0]);
        return bos.toByteArray();
    }

    private static String sizeError(byte[] png) {
        return assertThrows(Exception.class, () -> ImageSize.read(new ByteArrayInputStream(png))).getMessage();
    }

    @Test
    void rejectsAnUnknownInterlaceMethodOrCriticalChunk() throws Exception {
        // Only the interlace methods 0 and 1 are defined, and a critical chunk
        // that is not known cannot be passed over (ISO/IEC 15948, 11.2.2 and
        // 5.4). The rows of the image were read as if the method were 0, and
        // the chunk was passed over.
        for (int interlace : new int[] {2, 255}) {
            assertEquals("Unknown PNG interlace method.", decodeError(pngWithChunk(interlace, null, null)));
            assertEquals("Unknown PNG interlace method.", sizeError(pngWithChunk(interlace, null, null)));
        }
        byte[] critical = pngWithChunk(0, "CgBI", new byte[4]);
        assertEquals("Unknown critical PNG chunk CgBI.", decodeError(critical));
        assertEquals("Unknown critical PNG chunk CgBI.", sizeError(critical));
        // An unknown ancillary chunk, of a lowercase first letter, is passed over.
        byte[] ancillary = pngWithChunk(0, "cgBI", new byte[4]);
        new PNGImage(new ByteArrayInputStream(ancillary));
        ImageSize.read(new ByteArrayInputStream(ancillary));
    }

    @Test
    void rejectsAChunkLengthThatTheFileDoesNotHave() {
        byte[] valid = png(1, 1, 8, 2, null, Compressor.deflate(new byte[] {0, 0, 0, 0}));
        // The IDAT chunk starts after the signature and the 25 bytes of the IHDR chunk.
        byte[] lying = java.util.Arrays.copyOf(valid, 33 + 18);
        lying[33] = 0x7F;
        lying[34] = (byte) 0xFF;
        lying[35] = (byte) 0xFF;
        lying[36] = (byte) 0xF0;
        assertEquals("Unexpected end of the PNG stream.", decodeError(lying));
    }

    @Test
    void readsAStreamThatReturnsFewBytesAtATime() throws Exception {
        InputStream in = new FilterInputStream(TestSupport.open("tests/data/PngSuite/BASN2C08.PNG")) {
            @Override
            public int read(byte[] b, int off, int len) throws IOException {
                return super.read(b, off, Math.min(len, 3));
            }
        };
        try {
            assertEquals("7855b9bf", crc(Decompressor.inflate(new PNGImage(in).getData())));
        } finally {
            in.close();
        }
    }

    @Test
    void aTruecolorImageWithASuggestedPaletteIsDecodedAsTruecolor() throws Exception {
        PNGImage png = decode("PS1N2C16");
        assertEquals(2, png.getColorType());
        assertEquals(6144, Decompressor.inflate(png.getData()).length);
    }

    @Test
    void decodesGrayscaleWithAlpha() throws Exception {
        PNGImage png = decode("BASN4A08");
        assertEquals(32, png.getWidth());
        assertEquals(32, png.getHeight());
        assertEquals(4, png.getColorType());
        assertEquals(8, png.getBitDepth());
        byte[] gray = Decompressor.inflate(png.getData());
        byte[] alpha = Decompressor.inflate(png.getAlpha());
        assertEquals(1024, gray.length);
        assertEquals("bfc7e22b", crc(gray));
        assertEquals(1024, alpha.length);
        assertEquals("fa6029ad", crc(alpha));
    }

    @Test
    void anImageFromAGrayscalePngWithAlphaIsGrayWithASoftMask() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        InputStream in = TestSupport.open("tests/data/PngSuite/BASN4A08.PNG");
        try {
            Image image = new Image(pdf, in);
            image.drawOn(new Page(pdf, Letter.PORTRAIT));
        } finally {
            in.close();
        }
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        assertTrue(raw.contains("DeviceGray"), "gray color space");
        assertTrue(raw.contains("/SMask"), "soft mask");
        assertFalse(raw.contains("DeviceRGB"), "no RGB color space");
    }

    @Test
    void anImageFromA16BitPngWithAlphaKeeps16BitsWithASoftMask() throws Exception {
        for (String name : new String[] {"BASN4A16", "BASN6A16"}) {
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            PDF pdf = new PDF(bos);
            try (InputStream in = TestSupport.open("tests/data/PngSuite/" + name + ".PNG")) {
                new Image(pdf, in).drawOn(new Page(pdf, Letter.PORTRAIT));
            }
            pdf.complete();
            String raw = TestSupport.latin1(bos.toByteArray());
            assertTrue(raw.contains("/BitsPerComponent 16"), name);
            assertTrue(raw.contains("/SMask"), name);
        }
    }

    @Test
    void rejectsInterlacedImagesWithAClearError() {
        Exception e = assertThrows(Exception.class, () -> decode("BASI0G08"));
        assertEquals("Interlaced PNG images are not supported.\n"
                + "Convert the image using OptiPNG:\noptipng -i0 -o7 myimage.png", e.getMessage());
    }

    // A one pixel truecolor PNG with a pHYs chunk of the given pixels per unit
    // and unit: 1 is the metre and 0 is a ratio of the axes with no size.
    private static byte[] pngWithPhys(int width, int height, int x, int y, int unit) {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        bos.write(new byte[] {(byte) 0x89, 'P', 'N', 'G', '\r', '\n', 0x1A, '\n'}, 0, 8);
        ByteBuffer ihdr = ByteBuffer.allocate(13);
        ihdr.putInt(width).putInt(height).put((byte) 8).put((byte) 2)
                .put((byte) 0).put((byte) 0).put((byte) 0);
        chunk(bos, "IHDR", ihdr.array());
        chunk(bos, "pHYs", ByteBuffer.allocate(9).putInt(x).putInt(y).put((byte) unit).array());
        byte[] rows = new byte[height*(1 + 3*width)];
        chunk(bos, "IDAT", Compressor.deflate(rows));
        chunk(bos, "IEND", new byte[0]);
        return bos.toByteArray();
    }

    @Test
    void thePhysicalSizeChunkGivesTheSizeTheImageIsDrawnAt() throws Exception {
        // A pHYs chunk whose unit is the metre says how large the image is
        // meant to be, so it is drawn that size rather than one point for each
        // of its pixels. 11811 pixels per metre is 300 dots per inch, and 1520
        // by 400 of them are 364.8 by 96 points.
        PNGImage png = new PNGImage(TestSupport.open("resources/images/rgba-8bit-chunks.png"));
        assertEquals(1520, png.getWidth());
        assertEquals(400, png.getHeight());
        assertEquals(364.8f, png.getPhysicalWidth(), 0.01f);
        assertEquals(96f, png.getPhysicalHeight(), 0.01f);

        PDF pdf = TestSupport.newPDF();
        Image image = new Image(pdf, TestSupport.open("resources/images/rgba-8bit-chunks.png"));
        assertEquals(364.8f, image.getWidth(), 0.01f, "the image is not drawn at the size it asks for");
        assertEquals(96f, image.getHeight(), 0.01f, "the image is not drawn at the size it asks for");
    }

    @Test
    void thePhysicalSizeLeavesThePixelsOfTheImageObjectAlone() throws Exception {
        // The size the image is drawn at is not the size of its samples: the
        // image object of the PDF holds the pixels, whatever the chunk says.
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Image image = new Image(pdf, TestSupport.open("resources/images/rgba-8bit-chunks.png"));
        image.setLocation(0f, 0f);
        image.drawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.complete();
        String raw = TestSupport.latin1(bos.toByteArray());
        assertTrue(raw.contains("/Width 1520\n"), "the image object lost the pixels of the image");
        assertTrue(raw.contains("/Height 400\n"), "the image object lost the pixels of the image");
    }

    @Test
    void anImageWithNoPhysicalSizeIsDrawnAtOnePointForEachPixel() throws Exception {
        // Most PNG files carry no pHYs chunk, and are drawn as they were.
        PNGImage png = new PNGImage(TestSupport.open("tests/data/PngSuite/BASN2C08.PNG"));
        assertEquals(0f, png.getPhysicalWidth());
        assertEquals(0f, png.getPhysicalHeight());
        PDF pdf = TestSupport.newPDF();
        Image image = new Image(pdf, TestSupport.open("tests/data/PngSuite/BASN2C08.PNG"));
        assertEquals(32f, image.getWidth(), 0.01f);
        assertEquals(32f, image.getHeight(), 0.01f);
    }

    @Test
    void aPhysicalSizeChunkThatGivesNoSizeIsPassedOver() throws Exception {
        // Unit 0 is the ratio of the two axes and says nothing about how large
        // the image is, and a count of zero pixels gives no size either. The
        // image keeps the size of its pixels for both, and for a chunk that is
        // not the nine bytes the format has.
        assertEquals(0f, new PNGImage(new ByteArrayInputStream(
                pngWithPhys(8, 8, 1, 4, 0))).getPhysicalWidth(), "a ratio is not a size");
        assertEquals(0f, new PNGImage(new ByteArrayInputStream(
                pngWithPhys(8, 8, 0, 4724, 1))).getPhysicalWidth(), "no pixels per metre");
        assertEquals(0f, new PNGImage(new ByteArrayInputStream(
                pngWithPhys(8, 8, 4724, 0, 1))).getPhysicalWidth(), "no pixels per metre");
    }

    @Test
    void anImageOfPixelsThatAreNotSquareIsDrawnWithEachAxisOfItsOwnSize() throws Exception {
        // The chunk gives the pixels per metre of each axis on its own, so an
        // image of 4724 across and 2362 down is twice as tall as it is wide
        // for the same count of pixels.
        PNGImage png = new PNGImage(new ByteArrayInputStream(pngWithPhys(20, 20, 4724, 2362, 1)));
        assertEquals(12f, png.getPhysicalWidth(), 0.01f);
        assertEquals(24f, png.getPhysicalHeight(), 0.01f);
    }

    // The name of a file whose samples must be those of another, and why: the
    // PngSuite images of these groups are one image written in several ways,
    // so a decoder that reads them all gets the same pixels from each.
    private static final String[][] SAME = {
        {"BASN0G16", "OI1N0G16", "OI2N0G16", "OI4N0G16", "OI9N0G16"},
        {"BASN2C16", "OI1N2C16", "OI2N2C16", "OI4N2C16", "OI9N2C16"},
        {"Z00N2C08", "Z03N2C08", "Z06N2C08", "Z09N2C08"},
        {"TP1N3P08", "TBBN3P08", "TBGN3P08", "TBWN3P08", "TBYN3P08"},
        {"BASN6A08", "BGAN6A08"},
    };

    @Test
    void theImagesThatAreOneImageWrittenSeveralWaysDecodeAlike() throws Exception {
        // The IDAT chunks of an image may be split any way the writer likes,
        // its data deflated at any level, and a background color or a
        // background with alpha carried beside it; none of that is the image.
        // These are the groups of PngSuite that say so, and each of them is
        // one image: a decoder that reads the four OI files differently, or
        // the four Z files, has read the chunks and not the image.
        for (String[] group : SAME) {
            byte[] first = Decompressor.inflate(decode(group[0]).getData());
            for (int i = 1; i < group.length; i++) {
                PNGImage png = decode(group[i]);
                assertEquals(crc(first), crc(Decompressor.inflate(png.getData())),
                        group[i] + " does not have the samples of " + group[0]);
            }
        }
    }

    @Test
    void anImageOfEverySizeFromOneToFortyPixelsIsDecodedWhole() throws Exception {
        // The rows of a palette image of 1, 2 or 4 bits end in the bits that
        // pad them to a byte, and a width that is not a whole number of bytes
        // is where a decoder reads the padding as pixels or loses the last
        // ones. PngSuite has a file of every such width.
        String[] names = {"S01N3P01", "S02N3P01", "S03N3P01", "S04N3P01",
                "S05N3P02", "S06N3P02", "S07N3P02", "S08N3P02", "S09N3P02",
                "S32N3P04", "S33N3P04", "S34N3P04", "S35N3P04", "S36N3P04",
                "S37N3P04", "S38N3P04", "S39N3P04", "S40N3P04"};
        for (String name : names) {
            PNGImage png = decode(name);
            // The number in the name is the width and the height of the file.
            int size = Integer.parseInt(name.substring(1, 3));
            assertEquals(size, png.getWidth(), name);
            assertEquals(size, png.getHeight(), name);
            // A palette image is three bytes a pixel, whatever its bit depth.
            assertEquals(3*size*size, Decompressor.inflate(png.getData()).length, name);
        }
    }

    // A PNG of the palette with the alpha of its colors.
    private static byte[] palettePng(int width, int height, int bitDepth,
            byte[] palette, byte[] alpha, byte[] idat) {
        byte[] png = png(width, height, bitDepth, 3, palette, idat);
        // The tRNS chunk goes after the signature, the IHDR and the PLTE chunks.
        int at = 8 + 25 + 12 + palette.length;
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        bos.write(png, 0, at);
        chunk(bos, "tRNS", alpha);
        bos.write(png, at, png.length - at);
        return bos.toByteArray();
    }

    // The PDF of a page with the image of the PNG, and the dictionary of the
    // image added to the objects of a PDF that was read.
    private static String[] pngDictionaries(byte[] png) throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        new Image(pdf, new ByteArrayInputStream(png));
        new Page(pdf, Letter.PORTRAIT);
        java.util.List<PDFobj> objects = new java.util.ArrayList<PDFobj>();
        new Image(objects, new ByteArrayInputStream(png));
        pdf.complete();
        return new String[] {
            TestSupport.latin1(bos.toByteArray()),
            String.join(" ", objects.get(objects.size() - 1).dict)
        };
    }

    private static byte[] concat(byte[]... parts) {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        for (byte[] part : parts) {
            bos.write(part, 0, part.length);
        }
        return bos.toByteArray();
    }

    private static byte[] repeat(int value, int count) {
        byte[] bytes = new byte[count];
        java.util.Arrays.fill(bytes, (byte) value);
        return bytes;
    }

    @Test
    void theIdatDataOfAGrayscaleTruecolorOrPaletteImageIsEmbeddedAsItIs() throws Exception {
        byte[] gray = Compressor.deflate(new byte[] {0, (byte) 0xA5, (byte) 0x80, 2, (byte) 0xFF, 0x00});
        byte[] rgb = Compressor.deflate(new byte[] {1, 1, 2, 3, 4, 5, 6, 4, 1, 2, 3, 4, 5, 6});
        byte[] rgb16 = Compressor.deflate(concat(
                new byte[] {3}, repeat(7, 12), new byte[] {2}, repeat(9, 12)));
        byte[] indexes = Compressor.deflate(new byte[] {0, 0x1B, 1, (byte) 0xE4});
        Object[][] cases = {
            {"gray of 1 bit", png(9, 2, 1, 0, null, gray), gray,
                "/ColorSpace /DeviceGray\n/BitsPerComponent 1\n" +
                    "/DecodeParms <</Predictor 15 /Colors 1 /BitsPerComponent 1 /Columns 9>>\n",
                "/ColorSpace /DeviceGray /BitsPerComponent 1 " +
                    "/DecodeParms << /Predictor 15 /Colors 1 /BitsPerComponent 1 /Columns 9 >>"},
            {"RGB of 8 bits", png(2, 2, 8, 2, null, rgb), rgb,
                "/ColorSpace /DeviceRGB\n/BitsPerComponent 8\n" +
                    "/DecodeParms <</Predictor 15 /Colors 3 /BitsPerComponent 8 /Columns 2>>\n",
                "/ColorSpace /DeviceRGB /BitsPerComponent 8 " +
                    "/DecodeParms << /Predictor 15 /Colors 3 /BitsPerComponent 8 /Columns 2 >>"},
            {"RGB of 16 bits", png(2, 2, 16, 2, null, rgb16), rgb16,
                "/ColorSpace /DeviceRGB\n/BitsPerComponent 16\n" +
                    "/DecodeParms <</Predictor 15 /Colors 3 /BitsPerComponent 16 /Columns 2>>\n",
                "/ColorSpace /DeviceRGB /BitsPerComponent 16 " +
                    "/DecodeParms << /Predictor 15 /Colors 3 /BitsPerComponent 16 /Columns 2 >>"},
            // Two colors, and the four indexes of 2 bits: the ones past the
            // palette are black.
            {"palette of 2 bits", png(4, 2, 2, 3, new byte[] {10, 20, 30, 40, 50, 60}, indexes), indexes,
                "/ColorSpace [/Indexed /DeviceRGB 3 <0a141e28323c000000000000>]\n/BitsPerComponent 2\n" +
                    "/DecodeParms <</Predictor 15 /Colors 1 /BitsPerComponent 2 /Columns 4>>\n",
                "/ColorSpace [ /Indexed /DeviceRGB 3 <0a141e28323c000000000000> ] /BitsPerComponent 2 " +
                    "/DecodeParms << /Predictor 15 /Colors 1 /BitsPerComponent 2 /Columns 4 >>"},
        };
        for (Object[] c : cases) {
            String name = (String) c[0];
            byte[] idat = (byte[]) c[2];
            String[] dicts = pngDictionaries((byte[]) c[1]);
            assertTrue(dicts[0].contains(c[3] + "/Length " + idat.length + "\n>>\nstream\n" +
                    TestSupport.latin1(idat)), name);
            assertFalse(dicts[0].contains("/SMask"), name);
            assertTrue(dicts[1].contains((String) c[4]), name + ": " + dicts[1]);
        }
    }

    @Test
    void thePaletteImageWithAlphaHasTheSoftMaskOfItsIndexes() throws Exception {
        // Two rows of 4 indexes of 2 bits, the second one filtered with Up,
        // and the alpha of the first two colors.
        byte[] idat = Compressor.deflate(new byte[] {0, 0x1B, 2, (byte) 0xC9});
        byte[] png = palettePng(4, 2, 2, new byte[] {10, 20, 30, 40, 50, 60}, new byte[] {0, (byte) 128}, idat);
        String[] dicts = pngDictionaries(png);
        for (String want : new String[] {
                "/ColorSpace /DeviceGray\n/BitsPerComponent 8\n",
                "/SMask ",
                "/ColorSpace [/Indexed /DeviceRGB 3 <0a141e28323c000000000000>]\n/BitsPerComponent 2\n" +
                    "/DecodeParms <</Predictor 15 /Colors 1 /BitsPerComponent 2 /Columns 4>>\n" +
                    "/Length " + idat.length + "\n>>\nstream\n" + TestSupport.latin1(idat)}) {
            assertTrue(dicts[0].contains(want), want);
        }
        assertTrue(dicts[1].contains("/SMask") && dicts[1].contains("/Indexed"), dicts[1]);
        // The indexes 0 1 2 3 and, with the row above added, 3 2 1 0.
        PNGImage image = new PNGImage(new ByteArrayInputStream(png));
        assertArrayEquals(new byte[] {0, (byte) 128, (byte) 255, (byte) 255, (byte) 255, (byte) 255, (byte) 128, 0},
                Decompressor.inflate(image.getAlpha()));
        assertArrayEquals(new byte[] {10, 20, 30, 40, 50, 60, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 40, 50, 60, 10, 20,
                30},
                Decompressor.inflate(image.getData()));
    }

    @Test
    void idatDataThatIsMoreThanTheRowsIsDecodedAndCompressedAgain() throws Exception {
        byte[] rows = {0, 1, 2, 3, 4, 5, 6};
        byte[] deflated = Compressor.deflate(rows);
        byte[][] pngs = {
            // Data after the rows, bytes after the stream, no checksum.
            png(2, 1, 8, 2, null, Compressor.deflate(concat(rows, new byte[] {9, 9, 9}))),
            png(2, 1, 8, 2, null, concat(deflated, new byte[] {0})),
            png(2, 1, 8, 2, null, java.util.Arrays.copyOf(deflated, deflated.length - 4)),
            // A palette image.
            png(2, 1, 8, 3, new byte[] {10, 20, 30, 40, 50, 60}, Compressor.deflate(new byte[] {0, 1, 0, 0})),
        };
        for (byte[] png : pngs) {
            String[] dicts = pngDictionaries(png);
            assertTrue(dicts[0].contains("/ColorSpace /DeviceRGB\n/BitsPerComponent 8\n/Length "), dicts[0]);
            assertFalse(dicts[0].contains("/DecodeParms"));
            assertFalse(dicts[1].contains("/DecodeParms"));
        }
        PNGImage png = new PNGImage(new ByteArrayInputStream(
                png(2, 1, 8, 2, null, Compressor.deflate(concat(rows, new byte[] {9})))));
        assertArrayEquals(png.getData(), png.stream);
        assertEquals(0, png.decodeColors);
    }

    @Test
    void anUnknownFilterTypeOfARowOfIdatDataEmbeddedAsItIsIsRefused() {
        byte[] palette = {10, 20, 30};
        assertEquals("Invalid PNG filter type 5.",
                decodeError(png(8, 2, 1, 0, null, Compressor.deflate(new byte[] {0, (byte) 0xFF, 5, 0x00}))));
        assertEquals("Invalid PNG filter type 7.",
                decodeError(png(2, 2, 8, 2, null, Compressor.deflate(
                        new byte[] {1, 1, 2, 3, 4, 5, 6, 7, 1, 2, 3, 4, 5, 6}))));
        assertEquals("Invalid PNG filter type 255.",
                decodeError(png(4, 1, 2, 3, palette, Compressor.deflate(new byte[] {(byte) 255, 0}))));
        assertEquals("Invalid PNG filter type 5.",
                decodeError(palettePng(4, 1, 2, palette, new byte[] {0}, Compressor.deflate(new byte[] {5, 0}))));
    }

    @Test
    void anImageWhoseAlphaIsOpaqueInEveryPixelHasNoSoftMask() throws Exception {
        // The second row of each image is filtered with Up, so that its alpha
        // is only 255 once the filter is undone.
        byte[] rgba = Compressor.deflate(new byte[] {
                0, 1, 2, 3, (byte) 255, 4, 5, 6, (byte) 255, 2, 1, 1, 1, 0, 1, 1, 1, 0});
        byte[] grayAlpha = Compressor.deflate(new byte[] {0, 7, (byte) 255, 8, (byte) 255, 2, 1, 0, 1, 0});
        byte[] palette = {10, 20, 30, 40, 50, 60};
        // Three indexes 0 of 2 bits, and the index 1 in the bits after them.
        byte[] indexes = Compressor.deflate(new byte[] {0, 0x01, 0, 0x01});
        byte[] sixColors = {10, 20, 30, 10, 20, 30, 10, 20, 30, 10, 20, 30, 10, 20, 30, 10, 20, 30};
        Object[][] cases = {
            {"RGBA", png(2, 2, 8, 6, null, rgba), new byte[] {1, 2, 3, 4, 5, 6, 2, 3, 4, 5, 6, 7}},
            {"gray with alpha", png(2, 2, 8, 4, null, grayAlpha), new byte[] {7, 8, 8, 9}},
            {"a palette of opaque colors",
                palettePng(3, 2, 2, palette, new byte[] {(byte) 255, (byte) 255}, indexes), sixColors},
            {"a transparent color that no pixel is",
                palettePng(3, 2, 2, palette, new byte[] {(byte) 255, 0}, indexes), sixColors},
        };
        for (Object[] c : cases) {
            String name = (String) c[0];
            String[] dicts = pngDictionaries((byte[]) c[1]);
            assertFalse(dicts[0].contains("/SMask") || dicts[1].contains("/SMask"), name);
            PNGImage image = new PNGImage(new ByteArrayInputStream((byte[]) c[1]));
            assertNull(image.getAlpha(), name);
            assertArrayEquals((byte[]) c[2], Decompressor.inflate(image.getData()), name);
        }
        // One pixel that is not quite opaque keeps the alpha of all four.
        rgba = Compressor.deflate(new byte[] {
                0, 1, 2, 3, (byte) 255, 4, 5, 6, (byte) 255, 2, 1, 1, 1, 0, 1, 1, 1, (byte) 255});
        PNGImage image = new PNGImage(new ByteArrayInputStream(png(2, 2, 8, 6, null, rgba)));
        assertArrayEquals(new byte[] {(byte) 255, (byte) 255, (byte) 255, (byte) 254},
                Decompressor.inflate(image.getAlpha()));
        // An image of alpha 0 in every pixel is transparent, and keeps its alpha.
        grayAlpha = Compressor.deflate(new byte[] {0, 7, 0, 8, 0});
        image = new PNGImage(new ByteArrayInputStream(png(2, 1, 8, 4, null, grayAlpha)));
        assertArrayEquals(new byte[] {0, 0}, Decompressor.inflate(image.getAlpha()));
    }

    @Test
    void aPDFA1DocumentHoldsAPngWithAlphaWhenEveryPixelIsOpaque() throws Exception {
        // PDF/A-1 has no soft masks, and an image whose pixels are all opaque
        // needs none; one pixel that is not refuses the image.
        byte[] opaque = Compressor.deflate(new byte[] {0, 1, 2, 3, (byte) 255, 4, 5, 6, (byte) 255});
        assertEquals("", ReviewMediaTest.pdfaImageError(Compliance.PDF_A_1B,
                new ByteArrayInputStream(png(2, 1, 8, 6, null, opaque))));
        byte[] translucent = Compressor.deflate(new byte[] {0, 1, 2, 3, (byte) 255, 4, 5, 6, (byte) 128});
        assertEquals("A document of PDF_A_1B cannot hold an image with transparency: "
                + "PDF/A-1 has no soft masks, so its images are opaque.",
                ReviewMediaTest.pdfaImageError(Compliance.PDF_A_1B,
                        new ByteArrayInputStream(png(2, 1, 8, 6, null, translucent))));
    }

    // PNG files whose IDAT data is embedded as it is, each with the samples
    // of its rows, the filters of the rows undone.
    private static Object[][] sampleCases() {
        return new Object[][] {
            // Two rows of 9 pixels of 1 bit, the second filtered with Up.
            {"gray of 1 bit", png(9, 2, 1, 0, null, Compressor.deflate(
                    new byte[] {0, (byte) 0xA5, (byte) 0x80, 2, (byte) 0xFF, 0x00})),
                new byte[] {(byte) 0xA5, (byte) 0x80, (byte) 0xA4, (byte) 0x80}},
            // Sub, then Paeth.
            {"RGB of 8 bits", png(2, 2, 8, 2, null, Compressor.deflate(
                    new byte[] {1, 1, 2, 3, 4, 5, 6, 4, 1, 2, 3, 4, 5, 6})),
                new byte[] {1, 2, 3, 5, 7, 9, 2, 4, 6, 9, 12, 15}},
            // The indexes of 2 bits, not the colors, as the stream is /Indexed; Up.
            {"palette of 2 bits", png(4, 2, 2, 3, new byte[] {10, 20, 30, 40, 50, 60},
                    Compressor.deflate(new byte[] {0, 0x1B, 2, (byte) 0xE4})),
                new byte[] {0x1B, (byte) 0xFF}},
        };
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

    // A PDF with a page that draws each PNG.
    private static byte[] pngSamplesDocument() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Page page = new Page(pdf, Letter.PORTRAIT);
        for (Object[] c : sampleCases()) {
            new Image(pdf, new ByteArrayInputStream((byte[]) c[1])).drawOn(page);
        }
        pdf.complete();
        return bos.toByteArray();
    }

    @Test
    void theDataOfAnImageEmbeddedAsItIsIsItsSamplesWhenRead() throws Exception {
        java.util.List<PDFobj> images = imageObjects(TestSupport.read(pngSamplesDocument()));
        Object[][] cases = sampleCases();
        assertEquals(cases.length, images.size());
        for (int i = 0; i < cases.length; i++) {
            String name = (String) cases[i][0];
            assertFalse(images.get(i).getValue("/DecodeParms").isEmpty(), name);
            assertArrayEquals((byte[]) cases[i][2], images.get(i).getData(), name);
        }
    }

    @Test
    void anImageCopiedFromAPDFThatWasReadKeepsItsStream() throws Exception {
        java.util.List<PDFobj> read = imageObjects(TestSupport.read(pngSamplesDocument()));
        // An image made from the object, and the page merged whole.
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Page page = new Page(pdf, Letter.PORTRAIT);
        for (PDFobj obj : read) {
            new Image(pdf, obj).drawOn(page);
        }
        pdf.complete();
        ByteArrayOutputStream merged = new ByteArrayOutputStream();
        PDF pdf2 = new PDF(merged);
        pdf2.merge(TestSupport.read(pngSamplesDocument()));
        pdf2.complete();
        Object[][] cases = sampleCases();
        for (byte[] copy : new byte[][] {bos.toByteArray(), merged.toByteArray()}) {
            java.util.List<PDFobj> copies = imageObjects(TestSupport.read(copy));
            assertEquals(read.size(), copies.size());
            for (int i = 0; i < cases.length; i++) {
                String name = (String) cases[i][0];
                assertArrayEquals(read.get(i).stream, copies.get(i).stream, name);
                assertEquals(read.get(i).getValue("/DecodeParms"), copies.get(i).getValue("/DecodeParms"), name);
                assertEquals(read.get(i).getValue("/ColorSpace"), copies.get(i).getValue("/ColorSpace"), name);
                assertArrayEquals((byte[]) cases[i][2], copies.get(i).getData(), name);
            }
        }
    }

    // An image copied from a PDF that was read keeps its soft mask, the alpha
    // of a PNG, an image of its own copied with it, and its color key mask:
    // both were left out, and a logo on a transparent background was drawn
    // on a solid box (22 October 2026).
    @Test
    void anImageCopiedFromAPDFThatWasReadKeepsItsMasks() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Page page = new Page(pdf, Letter.PORTRAIT);
        for (String name : new String[] {"BASN6A08", "TBRN2C08"}) {
            InputStream in = TestSupport.open("tests/data/PngSuite/" + name + ".PNG");
            try {
                new Image(pdf, in).drawOn(page);
            } finally {
                in.close();
            }
        }
        pdf.complete();
        java.util.List<PDFobj> read = TestSupport.read(bos.toByteArray());
        java.util.List<PDFobj> drawn = drawnImages(read);
        assertEquals(2, drawn.size());
        assertNotEquals("", drawn.get(0).getValue("/SMask"));
        assertNotEquals("", drawn.get(1).getValue("/Mask"));
        java.util.Map<Integer, PDFobj> numbered = new java.util.HashMap<Integer, PDFobj>();
        for (PDFobj obj : read) {
            numbered.put(obj.number, obj);
        }
        for (boolean encrypted : new boolean[] {false, true}) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            PDF copied = new PDF(out);
            if (encrypted) {
                copied.setEncryption(new Encryption(copied, new Passwords(), new Permissions()));
            }
            Page copiedPage = new Page(copied, Letter.PORTRAIT);
            for (PDFobj obj : drawn) {
                new Image(copied, obj).drawOn(copiedPage);
            }
            copied.complete();
            java.util.List<PDFobj> objects = TestSupport.read(out.toByteArray(), "");
            java.util.Map<Integer, PDFobj> copies = new java.util.HashMap<Integer, PDFobj>();
            for (PDFobj obj : objects) {
                copies.put(obj.number, obj);
            }
            java.util.List<PDFobj> images = drawnImages(objects);
            assertEquals(2, images.size(), "encrypted " + encrypted);
            PDFobj softMask = copies.get(images.get(0).getObjectNumbers("/SMask").get(0));
            PDFobj alpha = numbered.get(drawn.get(0).getObjectNumbers("/SMask").get(0));
            assertArrayEquals(alpha.getData(), softMask.getData(), "the soft mask, encrypted " + encrypted);
            assertEquals(drawn.get(1).getValue("/Mask"), images.get(1).getValue("/Mask"), "encrypted " + encrypted);
        }
    }

    // The images drawn, not their soft masks.
    private static java.util.List<PDFobj> drawnImages(java.util.List<PDFobj> objects) {
        java.util.List<PDFobj> drawn = new java.util.ArrayList<PDFobj>();
        for (PDFobj obj : imageObjects(objects)) {
            if (!obj.getValue("/ColorSpace").equals("/DeviceGray")) {
                drawn.add(obj);
            }
        }
        return drawn;
    }

    // The mask of an image that was not read from a PDF, which has no other
    // objects to copy it from, is refused, as a color space that refers to
    // one is.
    @Test
    void aMaskThatCannotBeCopiedIsRefused() {
        PDFobj obj = new PDFobj();
        obj.dict = new java.util.ArrayList<String>(java.util.Arrays.asList(
                "<<", "/Width", "1", "/Height", "1", "/SMask", "5", "0", "R", ">>"));
        Exception e = assertThrows(IllegalArgumentException.class,
                () -> new Image(new PDF(new ByteArrayOutputStream()), obj));
        assertTrue(e.getMessage().contains("/SMask 5 0 R"), e.getMessage());
    }

    // The PDF of a page that draws the PngSuite images of the names.
    private static byte[] pngSuiteDocument(String... names) throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Page page = new Page(pdf, Letter.PORTRAIT);
        for (String name : names) {
            InputStream in = TestSupport.open("tests/data/PngSuite/" + name + ".PNG");
            try {
                new Image(pdf, in).drawOn(page);
            } finally {
                in.close();
            }
        }
        pdf.complete();
        return bos.toByteArray();
    }

    // An image copied from a PDF that was read keeps its stencil mask, a /Mask
    // that refers to an image of one bit with /ImageMask true, copied with it
    // as its soft mask is: only the soft mask and the color key mask were
    // tested (the review of 28 October 2026). PDFjet draws no image with a
    // stencil mask, so the PDF read is one of two PNGs of 32 by 32 pixels, its
    // objects edited after they were read: the gray image of one bit made the
    // stencil mask of the color one.
    @Test
    void anImageCopiedFromAPDFThatWasReadKeepsItsStencilMask() throws Exception {
        java.util.List<PDFobj> read = imageObjects(TestSupport.read(pngSuiteDocument("BASN2C08", "BASN0G01")));
        assertEquals(2, read.size());
        PDFobj drawn = read.get(0);
        PDFobj stencil = read.get(1);
        int i = stencil.dict.indexOf("/ColorSpace");
        assertTrue(i != -1 && stencil.dict.get(i + 1).equals("/DeviceGray"), String.join(" ", stencil.dict));
        assertEquals("1", stencil.getValue("/BitsPerComponent"));
        stencil.dict.set(i, "/ImageMask");
        stencil.dict.set(i + 1, "true");
        int open = drawn.dict.indexOf("<<");
        drawn.dict.addAll(open + 1, java.util.Arrays.asList("/Mask", String.valueOf(stencil.number), "0", "R"));

        for (boolean encrypted : new boolean[] {false, true}) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            PDF copied = new PDF(out);
            if (encrypted) {
                copied.setEncryption(new Encryption(copied, new Passwords(), new Permissions()));
            }
            new Image(copied, drawn).drawOn(new Page(copied, Letter.PORTRAIT));
            copied.complete();
            java.util.List<PDFobj> objects = TestSupport.read(out.toByteArray(), "");
            java.util.Map<Integer, PDFobj> copies = new java.util.HashMap<Integer, PDFobj>();
            for (PDFobj obj : objects) {
                copies.put(obj.number, obj);
            }
            PDFobj image = null;
            for (PDFobj obj : imageObjects(objects)) {
                if (obj.getValue("/ImageMask").isEmpty()) {
                    image = obj;
                }
            }
            String message = "encrypted " + encrypted;
            assertTrue(image != null, message);
            java.util.List<String> tokens = image.valueTokens("/Mask");
            assertTrue(tokens.size() == 3 && tokens.get(2).equals("R"), message + ": /Mask " + tokens);
            PDFobj mask = copies.get(image.getObjectNumbers("/Mask").get(0));
            assertTrue(mask != null, message);
            assertEquals("/Image", mask.getValue("/Subtype"), message);
            assertEquals("true", mask.getValue("/ImageMask"), message);
            assertEquals("", mask.getValue("/ColorSpace"), message);
            assertEquals("32", mask.getValue("/Width"), message);
            assertArrayEquals(stencil.stream, mask.stream, message);
            assertEquals(stencil.getValue("/DecodeParms"), mask.getValue("/DecodeParms"), message);
        }
    }

    // The soft mask of an image copied from a PDF that was read keeps its
    // /Matte, the color the image was blended with (the review of 28 October
    // 2026). PDFjet writes no /Matte, so the soft mask of a PNG with alpha has
    // one added after it was read.
    @Test
    void theSoftMaskOfACopiedImageKeepsItsMatte() throws Exception {
        PDFobj drawn = null;
        for (PDFobj obj : imageObjects(TestSupport.read(pngSuiteDocument("BASN6A08")))) {
            if (!obj.getValue("/SMask").isEmpty()) {
                drawn = obj;
            }
        }
        assertTrue(drawn != null, "the PNG is not drawn with an /SMask");
        PDFobj softMask = drawn.readObjects.get(drawn.getObjectNumbers("/SMask").get(0));
        int open = softMask.dict.indexOf("<<");
        softMask.dict.addAll(open + 1, java.util.Arrays.asList("/Matte", "[", "1", "1", "1", "]"));

        ByteArrayOutputStream out = new ByteArrayOutputStream();
        PDF copied = new PDF(out);
        new Image(copied, drawn).drawOn(new Page(copied, Letter.PORTRAIT));
        copied.complete();
        java.util.List<PDFobj> objects = TestSupport.read(out.toByteArray());
        java.util.Map<Integer, PDFobj> copies = new java.util.HashMap<Integer, PDFobj>();
        for (PDFobj obj : objects) {
            copies.put(obj.number, obj);
        }
        PDFobj image = null;
        for (PDFobj obj : imageObjects(objects)) {
            if (!obj.getValue("/SMask").isEmpty()) {
                image = obj;
            }
        }
        assertTrue(image != null, "the copy has no /SMask");
        PDFobj mask = copies.get(image.getObjectNumbers("/SMask").get(0));
        assertEquals("[ 1 1 1 ]", mask.getValue("/Matte"));
        assertArrayEquals(softMask.stream, mask.stream);
    }

    @Test
    void theDataOfEveryPngSuiteImageEmbeddedAsItIsHasNoFilterTypes() throws Exception {
        int embedded = 0;
        for (String[] row : SUITE) {
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            PDF pdf = new PDF(bos);
            InputStream in = TestSupport.open("tests/data/PngSuite/" + row[0] + ".PNG");
            try {
                new Image(pdf, in).drawOn(new Page(pdf, Letter.PORTRAIT));
            } finally {
                in.close();
            }
            pdf.complete();
            for (PDFobj obj : imageObjects(TestSupport.read(bos.toByteArray()))) {
                if (obj.getValue("/DecodeParms").isEmpty()) {
                    continue;
                }
                embedded++;
                int colors = row[3].equals("2") ? 3 : 1;
                int rowLength = (Integer.parseInt(row[1]) * colors * Integer.parseInt(row[4]) + 7) / 8;
                assertEquals(Integer.parseInt(row[2]) * rowLength, obj.getData().length, row[0]);
            }
        }
        assertTrue(embedded > 0);
    }

    // An image copied from a PDF into an encrypted one is encrypted with it,
    // its stream and the palette of its color space, which a reader decrypts
    // back to what they were: they were copied as they were, and a viewer found
    // no image (review of 11 October 2026, #11).
    @Test
    void anImageCopiedIntoAnEncryptedPDFIsEncrypted() throws Exception {
        java.util.List<PDFobj> read = imageObjects(TestSupport.read(pngSamplesDocument()));
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        pdf.setEncryption(new Encryption(pdf, new Passwords(), new Permissions()));
        Page page = new Page(pdf, Letter.PORTRAIT);
        for (PDFobj obj : read) {
            new Image(pdf, obj).drawOn(page);
        }
        pdf.complete();
        byte[] bytes = bos.toByteArray();
        java.util.List<PDFobj> copies = imageObjects(TestSupport.read(bytes, ""));
        assertEquals(read.size(), copies.size(), "images");
        String text = new String(bytes, StandardCharsets.ISO_8859_1);
        int palettes = 0;
        Object[][] cases = sampleCases();
        for (int i = 0; i < cases.length; i++) {
            String name = (String) cases[i][0];
            assertArrayEquals(read.get(i).stream, copies.get(i).stream, name + ": the stream");
            String colorSpace = read.get(i).getValue("/ColorSpace");
            assertEquals(colorSpace, copies.get(i).getValue("/ColorSpace"), name);
            if (colorSpace.contains("/Indexed")) {
                palettes++;
                String palette = colorSpace.substring(colorSpace.indexOf('<') + 1, colorSpace.indexOf('>'));
                assertFalse(text.contains(palette), name + ": the palette is in the PDF as it was");
            }
        }
        assertTrue(palettes > 0, "no image of a palette was copied");
    }

    // An image whose color space refers to another object of the PDF it was
    // read from is refused, as the object is not copied with it.
    @Test
    void anImageThatRefersToAnotherObjectIsRefused() throws Exception {
        final PDFobj obj = new PDFobj();
        obj.dict = new java.util.ArrayList<String>(java.util.Arrays.asList(
                "<<", "/Type", "/XObject", "/Subtype", "/Image", "/Width", "1", "/Height", "1",
                "/ColorSpace", "[", "/ICCBased", "5", "0", "R", "]", "/BitsPerComponent", "8", ">>"));
        Exception e = assertThrows(Exception.class, () -> new Image(TestSupport.newPDF(), obj));
        assertTrue(String.valueOf(e.getMessage()).contains("/ICCBased 5 0 R"), e.toString());
        obj.dict = new java.util.ArrayList<String>(java.util.Arrays.asList(
                "<<", "/Width", "1", "/Height", "1", "/ColorSpace", "5", "0", "R", ">>"));
        assertThrows(Exception.class, () -> new Image(TestSupport.newPDF(), obj),
                "a color space of a reference is copied");
    }

    // IHDR is the first chunk, and the only IHDR: a tRNS before it was read for a
    // gray image, and an RGB image was written with the /Mask of a gray one
    // (review of 11 October 2026, #38).
    @Test
    void theIHDRChunkIsFirstAndOnce() throws Exception {
        byte[] ihdr = ByteBuffer.allocate(13).putInt(1).putInt(1).put((byte) 8).put((byte) 2).array(); // RGB of 8 bits
        byte[] idat = Compressor.deflate(new byte[] {0, 7, 7, 7});
        byte[] trns = {0, 7};
        String want = "Invalid PNG: the IHDR chunk must be the first chunk, and only the first.";
        byte[] tRNSFirst = chunks("tRNS", trns, "IHDR", ihdr, "IDAT", idat, "IEND", new byte[0]);
        assertEquals(want, decodeError(tRNSFirst), "tRNS first");
        byte[] twoIHDR = chunks("IHDR", ihdr, "IHDR", ihdr, "IDAT", idat, "IEND", new byte[0]);
        assertEquals(want, decodeError(twoIHDR), "two IHDR");
        // And ImageSize refuses what the constructor refuses (review of
        // 12 October 2026, R28)
        for (byte[] file : new byte[][] {tRNSFirst, twoIHDR}) {
            Exception e = assertThrows(Exception.class, () -> ImageSize.read(new ByteArrayInputStream(file)));
            assertEquals(want, e.getMessage());
        }
        // In its place, the tRNS of an RGB image is its three samples.
        byte[] file = chunks("IHDR", ihdr, "tRNS", new byte[] {0, 7, 0, 7, 0, 7}, "IDAT", idat, "IEND", new byte[0]);
        new PNGImage(new ByteArrayInputStream(file));
    }

    // A PNG file of the signature and the chunks, given as pairs of a type and
    // its data.
    private static byte[] chunks(Object... typesAndData) {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        bos.write(new byte[] {(byte) 0x89, 'P', 'N', 'G', '\r', '\n', 0x1A, '\n'}, 0, 8);
        for (int i = 0; i < typesAndData.length; i += 2) {
            chunk(bos, (String) typesAndData[i], (byte[]) typesAndData[i + 1]);
        }
        return bos.toByteArray();
    }
}
