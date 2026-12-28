/*
 * SVGRecolorTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static com.pdfjet.SVGFilterTest.filterPDF;
import static com.pdfjet.SVGGradientTest.count;
import static com.pdfjet.SVGGradientTest.newSVG;
import static com.pdfjet.SVGPatternTest.repeat;
import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNotSame;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Base64;
import java.util.Collections;
import java.util.List;
import java.util.zip.CRC32;
import javax.imageio.ImageIO;
import org.junit.jupiter.api.Test;

/**
 * The filters of the SVG images that change colors.
 */
class SVGRecolorTest {
    private static SVGRecolor.Step step(String function, String value) {
        return SVGRecolor.Step.of(SVGRecolor.function(function, value), null, false);
    }

    private static SVGRecolor recoloring(SVGImage image, SVGRecolor.Step step) {
        return image.recoloring(Collections.singletonList(step));
    }

    private static SVGImage empty() throws Exception {
        return newSVG("<svg width='300' height='300'/>");
    }

    @Test
    void theFunctionsOfTheFilterProperty() {
        int color = 0x336699;
        Object[][] tests = {
            {"grayscale", "", 0x5f5f5f}, {"grayscale", "100%", 0x5f5f5f}, {"grayscale", "7", 0x5f5f5f},
            {"grayscale", "50%", 0x49627c}, {"sepia", "1", 0x7f7158}, {"saturate", "0", 0x5f5f5f},
            {"saturate", "2", 0x076dd3}, {"invert", "1", 0xcc9966}, {"invert", "50%", 0x808080},
            {"brightness", "2", 0x66ccff}, {"brightness", "0", 0x000000}, {"contrast", "0", 0x808080},
            {"contrast", "200%", 0x004db3}, {"hue-rotate", "360deg", color}, {"hue-rotate", "180deg", 0x8b5825},
            {"hue-rotate", "0.5turn", 0x8b5825}, {"hue-rotate", "200grad", 0x8b5825}, {"hue-rotate", "", color}};
        for (Object[] test : tests) {
            SVGRecolor.Step step = step((String) test[0], (String) test[1]);
            assertEquals(test[2], (step == null) ? color : step.recolored(color), test[0] + " " + test[1]);
        }
        for (String[] test : new String[][] {{"grayscale", "-1"}, {"grayscale", "x"}, {"hue-rotate", "90"},
                {"hue-rotate", "1px"}, {"brightness", "NaN"}, {"contrast", "1e9"}, {"glow", "1"},
                {"grayscale", "1 1"}}) {
            assertNull(SVGRecolor.function(test[0], test[1]), test[0] + " " + test[1]);
        }
        for (String[] test : new String[][] {{"grayscale", "0"}, {"saturate", "1"}, {"brightness", "100%"},
                {"contrast", "1"}, {"invert", "0"}, {"sepia", "0"}, {"hue-rotate", "0"}}) {
            assertNull(step(test[0], test[1]), test[0] + " " + test[1]);
        }
    }

    private static void assertRecolored(String step, String fill, String want) throws Exception {
        String content = filterPDF("<filter id='f'>" + step + "</filter><rect x='50' y='50' width='60' height='40' "
                + "fill='" + fill + "' filter='url(#f)'/>", Compliance.PDF_1_7)[0];
        assertTrue(content.contains("\n" + want + " rg\n50 742 m\n"), step + ": " + content);
        assertFalse(content.contains(" Do\n"), step);
    }

    @Test
    void theStepsOfAFilterKeepAShapeAShape() throws Exception {
        String sRGB = " color-interpolation-filters='sRGB'";
        String transfer = "<feComponentTransfer" + sRGB + ">";
        String end = "</feComponentTransfer>";
        assertRecolored("<feColorMatrix type='saturate' values='0'" + sRGB + "/>", "red", "0.21 0.21 0.21");
        assertRecolored("<feColorMatrix type='saturate' values='0'/>", "red", "0.5 0.5 0.5");   // In linear RGB
        assertRecolored("<feColorMatrix type='saturate'/>", "red", "1 0 0");
        assertRecolored("<feColorMatrix type='hueRotate' values='0'/>", "red", "1 0 0");
        assertRecolored("<feColorMatrix type='luminanceToAlpha'/>", "red", "1 0 0");    // Not drawn
        assertRecolored("<feColorMatrix values='0 0 1 0 0 1 0 0 0 0 0 1 0 0 0 0 0 0 1 0'/>", "red", "0 1 0");
        assertRecolored(transfer + "<feFuncR type='gamma' exponent='2'/>" + end, "#800000", "0.25 0 0");
        assertRecolored(transfer + "<feFuncG type='table' tableValues='1 0 1'/>" + end, "red", "1 1 0");
        assertRecolored(transfer + "<feFuncB type='discrete' tableValues='.2 1'/><feFuncR type='linear' slope='.4'/>"
                + end, "red", "0.4 0 0.2");
        assertRecolored("<feComponentTransfer><feFuncB type='discrete' tableValues=''/>" + end, "red", "1 0 0");
    }

    @Test
    void whatAnInnerFilterDrawsToo() throws Exception {
        String content = filterPDF("<g style='filter:grayscale(1)'><rect x='50' y='50' width='60' height='40' "
                + "fill='red' style='filter:drop-shadow(3px 3px 0 blue)'/></g>", Compliance.PDF_1_7)[0];
        assertTrue(content.contains("0.07 0.07 0.07 rg\n"), content);
        assertFalse(content.contains("0 0 1 rg"), content);
    }

    @Test
    void theStopsOfAGradient() throws Exception {
        SVGImage image = empty();
        SVGGradient gradient = new SVGGradient();
        gradient.stops = Arrays.asList(new SVGGradient.Stop(0.0, 0xff0000, 1.0),
                new SVGGradient.Stop(1.0, 0x0000ff, 0.5));
        List<SVGGradient.Stop> line = recoloring(image, step("grayscale", "1")).gradient(gradient).stops;
        assertEquals(2, line.size());
        assertEquals(0x363636, line.get(0).color);
        assertEquals(0x121212, line.get(1).color);
        assertEquals(0.5, line.get(1).opacity);
        SVGRecolor.Step linear = SVGRecolor.Step.of(SVGRecolor.saturation(0.0, 0.213, 0.072), null, true);
        List<SVGGradient.Stop> bent = recoloring(image, linear).gradient(gradient).stops;
        assertEquals(9, bent.size());
        assertEquals(0.5, bent.get(4).offset);
        assertEquals(0.75, bent.get(4).opacity);
        // The stops of the gradient itself are as they were, and the recoloring is made once
        assertEquals(0xff0000, gradient.stops.get(0).color);
        assertEquals(2, image.recolorings.next.size());
        assertSame(image.recolorings.next.get(linear), recoloring(image, linear));
    }

    private static void chunk(DataOutputStream out, String type, byte[] data) throws Exception {
        CRC32 crc = new CRC32();
        crc.update(type.getBytes(StandardCharsets.US_ASCII));
        crc.update(data);
        out.writeInt(data.length);
        out.writeBytes(type);
        out.write(data);
        out.writeInt((int) crc.getValue());
    }

    // Returns a PNG of 7 by 40 pixels of so many colors, each of 8 or 16 bits,
    // its rows with all the filter types of a PNG.
    private static ImageData png(int colors, int bits) throws Exception {
        int pixel = colors*bits/8;
        ByteArrayOutputStream rows = new ByteArrayOutputStream();
        byte[] above = new byte[7*pixel];
        for (int y = 0; y < 40; y++) {
            byte[] row = new byte[7*pixel];
            for (int i = 0; i < row.length; i++) {
                int x = i/pixel;
                row[i] = (byte) ((colors == 1) ? x*y : rgb(x, y)[i % pixel*8/bits]);
            }
            int type = y % 5;
            rows.write(type);
            for (int i = 0; i < row.length; i++) {
                int a = (i < pixel) ? 0 : row[i - pixel] & 0xFF;
                int b = above[i] & 0xFF;
                int c = (i < pixel) ? 0 : above[i - pixel] & 0xFF;
                int p = a + b - c;
                int nearest = c;
                if (Math.abs(p - a) <= Math.abs(p - b) && Math.abs(p - a) <= Math.abs(p - c)) {
                    nearest = a;
                } else if (Math.abs(p - b) <= Math.abs(p - c)) {
                    nearest = b;
                }
                rows.write(row[i] - new int[] {0, a, b, (a + b)/2, nearest}[type]);
            }
            above = row;
        }
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        DataOutputStream out = new DataOutputStream(bos);
        out.writeLong(0x89504E470D0A1A0AL);
        chunk(out, "IHDR", new byte[] {0, 0, 0, 7, 0, 0, 0, 40, (byte) bits, (byte) ((colors == 1) ? 0 : 2), 0, 0, 0});
        chunk(out, "IDAT", Compressor.deflate(rows.toByteArray()));
        chunk(out, "IEND", new byte[0]);
        return new ImageData(bos.toByteArray());
    }

    private static int[] rgb(int x, int y) {
        return new int[] {x*30, y*6, x*y + 1 & 0xFF};
    }

    // Returns the image with another stream, color space or transparent color.
    private static ImageData with(ImageData from, byte[] data, String colorSpace, int[] mask) {
        return new ImageData(from, data, from.alpha, colorSpace, from.bitsPerComponent, mask, from.decodeColors,
                from.palette, from.recolor);
    }

    private static byte[] jpeg() throws Exception {
        BufferedImage picture = new BufferedImage(16, 16, BufferedImage.TYPE_INT_RGB);
        for (int i = 0; i < 256; i++) {
            picture.setRGB(i % 16, i/16, 0xFFFFFF);
        }
        ImageIO.setUseCache(false);
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        assertTrue(ImageIO.write(picture, "jpg", bos));
        return bos.toByteArray();
    }

    @Test
    void thePictures() throws Exception {
        SVGRecolor r = recoloring(empty(), step("invert", "1"));
        for (int bits : new int[] {8, 16}) {
            ImageData data = png(3, bits);
            ImageData made = r.picture(data);
            byte[] pixels = Decompressor.inflate(made.data);
            assertNotSame(data, made);
            assertEquals(3*7*40, pixels.length);
            assertEquals(8, made.bitsPerComponent);
            assertEquals(0, made.decodeColors);
            for (int i = 0; i < 7*40; i++) {
                int[] c = rgb(i % 7, i/7);
                assertArrayEquals(new int[] {255 - c[0], 255 - c[1], 255 - c[2]},
                        new int[] {pixels[3*i] & 0xFF, pixels[3*i + 1] & 0xFF, pixels[3*i + 2] & 0xFF},
                        bits + " bits, pixel " + i);
            }
            assertSame(made, r.picture(data));
        }
        ImageData gray = png(1, 8);
        ImageData made = r.picture(gray);
        assertEquals(768, made.palette.length);
        assertEquals(-1, made.palette[0]);
        assertEquals(0, made.palette[767]);
        assertSame(gray.data, made.data);
        assertEquals(gray.decodeColors, made.decodeColors);
        assertNull(gray.palette);
        // The transparent color of a PNG is that of its pixels before
        ImageData rgb = png(3, 8);
        made = r.picture(with(rgb, rgb.data, rgb.colorSpace, new int[] {30, 30, 6, 6, 2, 2}));
        byte[] alpha = Decompressor.inflate(made.alpha);
        assertNull(made.colorKeyMask);
        assertEquals(280, alpha.length);
        for (int i = 0; i < alpha.length; i++) {
            assertEquals((i == 8) ? 0 : -1, alpha[i], "alpha " + i);
        }
        ImageData photo = new ImageData(jpeg());
        made = r.picture(photo);
        assertNotNull(made.recolor);
        assertNull(photo.recolor);
        byte[] samples = Decompressor.inflate(made.recolor);
        assertEquals(3*17*17*17, samples.length);
        assertEquals(-1, samples[0]);
        assertEquals(0, samples[3*16]);
        assertEquals(-1, samples[3*16 + 1]);
        // A CMYK JPEG, and data that cannot be read, are left as they are
        ImageData inks = with(photo, photo.data, "DeviceCMYK", null);
        assertSame(inks, r.picture(inks));
        ImageData broken = with(rgb, Arrays.copyOf(rgb.data, rgb.data.length/2), rgb.colorSpace, null);
        assertSame(broken, r.picture(broken));
    }

    @Test
    void thePicturesInManyColorsAreLimited() throws Exception {
        ImageData photo = new ImageData(jpeg());
        SVGImage image = empty();
        SVGRecolor r = recoloring(image, step("invert", "1"));
        r.picture(photo);
        r.picture(photo);   // Made once
        assertEquals(20L*photo.data.length + 8*17*17*17, image.filterWork);
        long before = image.filterWork;
        r.picture(png(1, 8));
        assertEquals(before + 20*7*40, image.filterWork);
        ImageData large = with(photo, new byte[(int) (SVGRaster.MAX_WORK/20)], photo.colorSpace, null);
        assertSame(large, r.picture(large));
        assertTrue(image.filterWork > SVGRaster.MAX_WORK);
    }

    private static String photo() throws Exception {
        return "<image x='10' y='10' width='50' height='50' style='filter:sepia(1)' href='data:image/jpeg;base64,"
                + Base64.getEncoder().encodeToString(jpeg()) + "'/>";
    }

    @Test
    void aJPEGIsInTheFileAsItWas() throws Exception {
        String photo = TestSupport.latin1(jpeg());
        for (Compliance level : new Compliance[] {
                Compliance.PDF_1_7, Compliance.PDF_A_3A_UA_1, Compliance.PDF_A_1A}) {
            String pdf = filterPDF(photo(), level)[1];
            assertTrue(pdf.contains(photo), level.toString());
            assertEquals(1, count(pdf, "/ColorSpace [/DeviceN [/R /G /B] /DeviceRGB "), level.toString());
            assertEquals(1, count(pdf, "/FunctionType 0"), level.toString());
        }
    }

    @Test
    void aPictureOnAPageThatWasRead() throws Exception {
        ByteArrayOutputStream first = new ByteArrayOutputStream();
        PDF pdf = new PDF(first);
        new Page(pdf, new PageSize(300f, 300f));
        pdf.complete();
        ByteArrayOutputStream second = new ByteArrayOutputStream();
        pdf = new PDF(second);
        List<PDFobj> objects = TestSupport.read(first.toByteArray());
        Page page = new Page(pdf, pdf.getPageObjects(objects).get(0));
        newSVG("<svg width='300' height='300'>" + photo() + "</svg>").drawOn(page);
        page.complete(objects);
        pdf.addObjects(objects);
        pdf.complete();
        String text = TestSupport.latin1(second.toByteArray());
        assertTrue(text.contains("/NChannel"));
        assertEquals(1, count(text, "/FunctionType 0"));
    }

    private static int lengthOfPDF(SVGImage image) throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        image.drawOn(new Page(pdf, new PageSize(300f, 300f)));
        image.drawOn(new Page(pdf, new PageSize(300f, 300f)));
        pdf.complete();
        assertTrue(TestSupport.latin1(bos.toByteArray()).contains("/FontFile3"));
        return bos.size();
    }

    @Test
    void oneImageInTwoPDFsHasTheFontsOfEach() throws Exception {
        SVGImage image = newSVG("<svg width='300' height='300'><g style='filter:grayscale(1)'>"
                + "<text x='10' y='50' fill='red'>Text</text></g></svg>");
        assertEquals(lengthOfPDF(image), lengthOfPDF(image));
    }

    @Test
    void filtersInFiltersAreNotDrawnWithoutEnd() throws Exception {
        // Each filter draws what is in it in 16 colors
        StringBuilder filter = new StringBuilder("<filter id='f'>");
        StringBuilder merge = new StringBuilder();
        for (int i = 0; i < 16; i++) {
            filter.append("<feColorMatrix in='SourceGraphic' type='hueRotate' values='").append(1 + i % 9)
                    .append(repeat("0", i/9)).append("' result='s").append(i).append("'/>");
            merge.append("<feMergeNode in='s").append(i).append("'/>");
        }
        filter.append("<feMerge>").append(merge).append("</feMerge></filter>");
        SVGImage image = newSVG("<svg width='300' height='300'>" + filter + repeat("<g filter='url(#f)'>", 8)
                + "<rect width='50' height='50' fill='red'/>" + repeat("</g>", 8) + "</svg>");
        PDF pdf = TestSupport.newPDF();
        Page page = new Page(pdf, new PageSize(300f, 300f));
        assertEquals("The shadows and the blurs of the SVG are too many to draw.",
                assertThrows(IllegalStateException.class, () -> image.drawOn(page)).getMessage());
        assertThrows(Exception.class, pdf::complete);
    }
}
