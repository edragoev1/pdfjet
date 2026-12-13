/*
 * ImageDataTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import com.pdfjet.encryption.Passwords;
import com.pdfjet.encryption.Permissions;
import java.io.ByteArrayOutputStream;
import java.lang.reflect.Field;
import java.nio.file.Files;
import java.nio.file.Paths;

import org.junit.jupiter.api.Test;

// An image read once as ImageData and written into many PDFs: each PDF is the
// one the bytes of the file make, and the data does not change.
class ImageDataTest {
    private static final String[] FILES = {
        "resources/images/rgba-8bit-chunks.png", "resources/images/qrcode.png", "resources/images/cmyk.jpg",
        "resources/images/palette.bmp", "resources/images/up-arrow.png"};

    // The PDF of a page with the image, made by make, with the date and the
    // ID of every PDF made here
    private interface Maker {
        Image make(PDF pdf) throws Exception;
    }

    private static byte[] pdf(Maker maker, boolean encrypted) throws Exception {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        PDF pdf = new PDF(out);
        set(pdf, "createDate", "2026-12-12T17:00:00Z");
        set(pdf, "uuid", "00000000000000000000000000000000");
        if (encrypted) {
            pdf.setEncryption(new Encryption(pdf, new Passwords(), new Permissions()));
        }
        Page page = new Page(pdf, Letter.PORTRAIT);
        Image image = maker.make(pdf);
        image.setLocation(50f, 50f);
        image.drawOn(page);
        pdf.complete();
        return out.toByteArray();
    }

    private static void set(PDF pdf, String name, String value) throws Exception {
        Field field = PDF.class.getDeclaredField(name);
        field.setAccessible(true);
        field.set(pdf, value);
    }

    private static byte[] read(String file) throws Exception {
        return Files.readAllBytes(Paths.get(file));
    }

    @Test
    void aPdfOfImageDataIsThePdfOfTheBytes() throws Exception {
        for (String file : FILES) {
            byte[] bytes = read(file);
            ImageData data = new ImageData(bytes);
            byte[] fromBytes = pdf(pdf -> new Image(pdf, bytes), false);
            assertArrayEquals(fromBytes, pdf(pdf -> new Image(pdf, data), false), file);
            assertArrayEquals(fromBytes, pdf(pdf -> new Image(pdf, new ImageData(file)), false), file);
        }
    }

    @Test
    void oneImageDataMakesManyPdfsAnEncryptedOneAmongThem() throws Exception {
        for (String file : FILES) {
            byte[] bytes = read(file);
            ImageData data = new ImageData(bytes);
            byte[] first = pdf(pdf -> new Image(pdf, data), false);
            byte[] encrypted = pdf(pdf -> new Image(pdf, data), true);
            assertFalse(java.util.Arrays.equals(first, encrypted), file);
            // The encrypted PDF encrypted its own copy: the data is as it was
            assertArrayEquals(first, pdf(pdf -> new Image(pdf, data), false), file);
            assertEquals(pdf(pdf -> new Image(pdf, bytes), true).length, encrypted.length, file);
        }
    }

    @Test
    void theBytesOfAJpegCanChangeAfterItIsRead() throws Exception {
        byte[] bytes = read("resources/images/cmyk.jpg");
        byte[] before = pdf(pdf -> new Image(pdf, bytes.clone()), false);
        ImageData data = new ImageData(bytes);
        java.util.Arrays.fill(bytes, 100, bytes.length, (byte) 0);
        assertArrayEquals(before, pdf(pdf -> new Image(pdf, data), false));
    }

    @Test
    void theSizeIsThePixelsOfTheFile() throws Exception {
        ImageData data = new ImageData("resources/images/qrcode.png");
        PNGImage png = new PNGImage(new java.io.ByteArrayInputStream(read("resources/images/qrcode.png")));
        assertEquals(png.getWidth(), data.getPixelWidth());
        assertEquals(png.getHeight(), data.getPixelHeight());
    }
}
