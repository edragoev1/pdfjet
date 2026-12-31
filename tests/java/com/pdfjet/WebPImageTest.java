/*
 * WebPImageTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayInputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Base64;
import java.util.List;
import java.util.zip.CRC32;
import org.junit.jupiter.api.Test;

/**
 * The WebP files of tests/data/webp, which the tests of every port read, and
 * expected.txt there: the name, the width and the height of each, and the CRC-32
 * of its colors and of its alpha, or - for an opaque one.
 */
class WebPImageTest {
    private static final String END = "Unexpected end of the WebP stream.";
    private static final String TOO_LARGE = "The WebP image is larger than 50331648 pixels.";

    // The small files, of which every start and every change of a byte is read
    private static final String[] SMALL = {
        "animation-lossless", "animation-lossy", "lossless-four", "lossless-ten",
        "lossless-two", "lossy-low", "lossy-sharp", "metadata"};

    private static byte[] webp(String name) throws Exception {
        return Files.readAllBytes(TestSupport.file("tests/data/webp/" + name + ".webp").toPath());
    }

    private static String crc(byte[] deflated) throws Exception {
        CRC32 crc = new CRC32();
        crc.update(Decompressor.inflate(deflated));
        return Long.toHexString(crc.getValue());
    }

    // Returns the line of expected.txt for the image, or the message of its error.
    private static String line(String name, byte[] data) {
        try {
            WebPImage image = new WebPImage(data, false);
            return name + ".webp " + image.getWidth() + " " + image.getHeight() + " " + crc(image.getData()) + " "
                    + (image.getAlpha() == null ? "-" : crc(image.getAlpha()));
        } catch (RuntimeException e) {
            throw e;
        } catch (Exception e) {
            return e.getMessage();
        }
    }

    @Test
    void thePixelsAreThoseExpected() throws Exception {
        List<String> lines = Files.readAllLines(TestSupport.file("tests/data/webp/expected.txt").toPath());
        assertEquals(28, lines.size());
        List<String> problems = new ArrayList<>();
        for (String expected : lines) {
            String name = expected.substring(0, expected.indexOf('.'));
            assertEquals(expected, line(name, webp(name)));
            assertTrue(ImageSizeTest.agrees(name, webp(name), problems), name);
        }
        assertEquals(new ArrayList<String>(), problems);
    }

    @Test
    void oneCutShortIsRefused() throws Exception {
        for (String name : SMALL) {
            byte[] data = webp(name);
            String whole = line(name, data);
            for (int length = 0; length < data.length; length++) {
                String got = line(name, Arrays.copyOf(data, length));
                // Whole without what comes after the image; one cut between two chunks has no image
                assertTrue(got.equals(whole) || got.equals(END) || got.endsWith("has no image.")
                        || got.endsWith("has no frame."), length + " bytes of " + name + ": " + got);
            }
            assertNotEquals(whole, line(name, Arrays.copyOf(data, data.length / 2)));
        }
    }

    // One made large is not decoded, as that of a few bytes can be of 50 million pixels.
    private static boolean isLarge(byte[] data) {
        try {
            WebPImage image = new WebPImage(data, true);
            return image.getWidth()*image.getHeight() > 1 << 20;
        } catch (RuntimeException e) {
            throw e;
        } catch (Exception e) {
            return false;
        }
    }

    @Test
    void oneDamagedIsReadOrRefused() throws Exception {
        for (String name : SMALL) {
            byte[] data = webp(name);
            for (int i = 12; i < data.length; i++) {
                for (int change : new int[] {0xFF, 0x10, 0x01}) {
                    byte[] damaged = data.clone();
                    damaged[i] ^= (byte) change;
                    if (!isLarge(damaged)) {
                        line(name, damaged);
                    }
                }
            }
        }
    }

    private long random;

    private int next(int n) {
        random = (random*1103515245 + 12345) & 0x7FFFFFFF;
        return (int) (random >> 8) % n;
    }

    // Files damaged at random, the same ones in every port, are read alike in
    // them: the sum is of the lines of all of them.
    @Test
    void oneDamagedAtRandomIsReadAsInTheOtherPorts() throws Exception {
        random = 1;
        int sum = 0;
        for (int i = 0; i < 2000; i++) {
            String name = SMALL[i % SMALL.length];
            byte[] data = webp(name);
            for (int changes = 1 + next(6); changes > 0; changes--) {
                int at = 12 + next(data.length - 12);
                data[at] = (byte) (next(4) == 0 ? 255 : next(256));
            }
            if (next(8) == 0) {
                data = Arrays.copyOf(data, 30 + next(data.length - 30));
            }
            String line = isLarge(data) ? "large" : line(name, data);
            for (int k = 0; k < line.length(); k++) {
                sum = 31*sum + line.charAt(k);
            }
        }
        assertEquals(451930813L, sum & 0xFFFFFFFFL);
    }

    // No writer makes data of a lossy image that starts with the byte 255.
    @Test
    void lossyDataOf255IsRefused() throws Exception {
        byte[] data = webp("lossy-low");
        // The coefficients come after the header of the frame, whose length is
        // in its first three bytes
        int header = (data[20] & 0xFF) >> 5 | (data[21] & 0xFF) << 3 | (data[22] & 0xFF) << 11;
        data[30 + header] = (byte) 255;
        assertEquals("Invalid data of the lossy WebP image.", line("", data));
    }

    private static byte[] canvas(int width, int height) throws Exception {
        byte[] data = webp("metadata");
        for (int i = 0; i < 3; i++) {
            data[24 + i] = (byte) ((width - 1) >> 8 * i);
            data[27 + i] = (byte) ((height - 1) >> 8 * i);
        }
        return data;
    }

    private static void refuses(byte[] data, String message) {
        assertEquals(message, assertThrows(Exception.class,
                () -> new Image(TestSupport.newPDF(), new ByteArrayInputStream(data))).getMessage());
    }

    @Test
    void whatIsNotReadIsRefusedWithAMessage() throws Exception {
        refuses(canvas(16384, 16384), TOO_LARGE);
        refuses(canvas(8193, 6144), TOO_LARGE);
        assertEquals(TOO_LARGE, assertThrows(Exception.class,
                () -> ImageSize.read(new ByteArrayInputStream(canvas(16384, 16384)))).getMessage());
        refuses(canvas(38, 21), "The WebP image is not of the size of its header.");
        refuses("RIFF    WEBPABCD\4\0\0\0abcd".getBytes(StandardCharsets.US_ASCII),
                "The WebP file does not start with its image.");
        refuses("GIF89a and the rest of it, which is not read".getBytes(StandardCharsets.US_ASCII),
                "The image is not a PNG, JPEG, BMP or WebP file.");
    }

    @Test
    void oneIsDrawnInAnSVG() throws Exception {
        String[] drawn = SVGMaskTest.maskPDF("<image width='37' href='data:image/webp;base64,"
                + Base64.getEncoder().encodeToString(webp("lossless-ten")) + "'/>", Compliance.PDF_1_7);
        assertTrue(drawn[0].contains("37 0 0 21 0 771 cm\n/Im"), drawn[0]);
        assertTrue(drawn[1].contains("/Width 37\n/Height 21\n"));
    }
}
