/*
 * SVGPicture.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Map;

/**
 * The picture of an image element: a PNG, JPEG, BMP or WebP file in the SVG itself,
 * and the matrix from the unit square, its corner the upper left one, to where
 * it is in the image.
 */
class SVGPicture {
    // The most pixels of the PNG, BMP and WebP pictures of an SVG file, each counted
    // once: a few kilobytes of a PNG can hold millions of one color. A JPEG is
    // not decoded.
    static final long MAX_PIXELS = 50000000;

    final ImageData data;
    double[] matrix;

    SVGPicture(ImageData data, double[] matrix) {
        this.data = data;
        this.matrix = matrix;
    }

    /**
     * The href of a picture, and whether it is smooth when it is larger than its
     * pixels, as it is unless its image-rendering says otherwise.
     */
    static final class Key {
        private final String href;
        private final boolean smooth;

        Key(String href, boolean smooth) {
            this.href = href;
            this.smooth = smooth;
        }

        @Override
        public boolean equals(Object other) {
            return other instanceof Key && smooth == ((Key) other).smooth && href.equals(((Key) other).href);
        }

        @Override
        public int hashCode() {
            return 2*href.hashCode() + (smooth ? 1 : 0);
        }
    }

    /** An SVG file in an image element. */
    static final class File {
        final SVGReader reader;             // Or null for one that cannot be read
        double[] natural = {0.0, 0.0};      // Its size, or that of its viewBox
        boolean sized = false;              // It has a size of its own

        File(SVGReader reader) {
            this.reader = reader;
            if (reader != null) {
                measure();
            }
        }

        // Reads the size of the file, once however often it is drawn.
        private void measure() {
            List<String> order = new ArrayList<String>();
            Map<String, String> given = SVGReader.attributes(reader.document, order);
            SVGState state;
            try {
                state = SVGReader.elementState(
                        new SVGState(), reader.colorMap, reader.rules, reader.document, given, order);
            } catch (IllegalArgumentException e) {
                return;     // Drawing it says so
            }
            String width = SVGReader.attribute(given, "width");
            String height = SVGReader.attribute(given, "height");
            sized = !givenLength(width).isEmpty() || !givenLength(height).isEmpty();
            double w = SVGReader.viewportLength(state, width, 0.0, 0.0);
            double h = SVGReader.viewportLength(state, height, 0.0, 0.0);
            double[] box = SVGState.parseNumbers(SVGReader.attribute(given, "viewBox"));
            if (box != null && box.length == 4 && box[2] > 0.0 && box[3] > 0.0) {
                if (!(w > 0.0) && !(h > 0.0)) {
                    w = box[2];
                    h = box[3];
                } else if (!(w > 0.0)) {
                    w = h*box[2]/box[3];
                } else if (!(h > 0.0)) {
                    h = w*box[3]/box[2];
                }
            }
            natural = new double[] {w, h};
        }
    }

    // Returns true when the href is an SVG file in a data URL.
    static boolean isSVG(String href) {
        String kind = "data:image/svg+xml";
        return href.length() > kind.length() && SVGState.toLower(href.substring(0, kind.length())).equals(kind);
    }

    // Returns the text with its %XX read, in UTF-8.
    static byte[] unescaped(String text) {
        byte[] bytes = Util.utf8(text);
        int length = 0;
        for (int i = 0; i < bytes.length; i++) {
            if (bytes[i] == '%' && i + 2 < bytes.length) {
                int high = hexDigit((char) (bytes[i + 1] & 0xFF));
                int low = hexDigit((char) (bytes[i + 2] & 0xFF));
                if (high >= 0 && low >= 0) {
                    bytes[length++] = (byte) (high << 4 | low);
                    i += 2;
                    continue;
                }
            }
            bytes[length++] = bytes[i];
        }
        return Arrays.copyOf(bytes, length);
    }

    // Returns the width and the height of an image element: as given, one of them
    // in proportion to the other when it is not, or those of the picture, or null
    // for none. A picture of no size has that of the element, which natural is
    // set to.
    static double[] sizeOf(SVGState state, Map<String, String> attributes, double[] natural) {
        String width = givenLength(SVGReader.attribute(attributes, "width"));
        String height = givenLength(SVGReader.attribute(attributes, "height"));
        double w = SVGReader.viewportLength(state, width, state.viewport[0], -1.0);
        double h = SVGReader.viewportLength(state, height, state.viewport[1], -1.0);
        if (!(natural[0] > 0.0 && natural[1] > 0.0)) {
            boolean given = w > 0.0 && h > 0.0;
            natural[0] = given ? w : 300.0;
            natural[1] = given ? h : 150.0;
        }
        if (width.isEmpty()) {
            w = height.isEmpty() ? natural[0] : h*natural[0]/natural[1];
        }
        if (height.isEmpty()) {
            h = w*natural[1]/natural[0];
        }
        return (w > 0.0 && h > 0.0) ? new double[] {w, h} : null;
    }

    // Returns the pixels a PNG, a BMP or a WebP says it has, 0 for a JPEG, or -1 for
    // another file.
    static long pixelsOf(byte[] buf) {
        if (buf.length < 26) {
            return -1;
        }
        if ((buf[0] & 0xFF) == 0x89 && buf[1] == 'P' && buf[2] == 'N' && buf[3] == 'G') {
            return pixels(bigEndian(buf, 16) & 0xFFFFFFFFL, bigEndian(buf, 20) & 0xFFFFFFFFL);
        }
        if (buf[0] == 'B' && buf[1] == 'M') {
            if (Integer.reverseBytes(bigEndian(buf, 14)) == 12) {
                return -1;  // The older header, with its size elsewhere, is not read
            }
            // The height is below 0 from the top down
            return pixels(Math.abs((long) Integer.reverseBytes(bigEndian(buf, 18))),
                    Math.abs((long) Integer.reverseBytes(bigEndian(buf, 22))));
        }
        if (WebPImage.isWebP(buf, buf.length)) {
            try {
                WebPImage webp = new WebPImage(buf, true);
                return pixels(webp.getWidth(), webp.getHeight());
            } catch (Exception e) {
                return -1;
            }
        }
        return ((buf[0] & 0xFF) == 0xFF && (buf[1] & 0xFF) == 0xD8) ? 0 : -1;
    }

    private static int bigEndian(byte[] buf, int i) {
        return (buf[i] & 0xFF) << 24 | (buf[i + 1] & 0xFF) << 16 | (buf[i + 2] & 0xFF) << 8 | (buf[i + 3] & 0xFF);
    }

    // Returns the product, or one past the most when it is more.
    private static long pixels(long width, long height) {
        if (width > MAX_PIXELS || height > MAX_PIXELS) {
            return MAX_PIXELS + 1;
        }
        return Math.min(width*height, MAX_PIXELS + 1);
    }

    // Returns the bytes of a data URL in base64, or null for another URL. White
    // space in it is passed over, and so is what is missing at its end.
    static byte[] dataOf(String href) {
        if (!href.regionMatches(true, 0, "data:", 0, 5)) {
            return null;
        }
        int comma = href.indexOf(',');
        if (comma < 0) {
            return null;
        }
        String kind = href.substring(0, comma);
        if (!SVGState.toLower(SVGState.trim(kind.substring(kind.lastIndexOf(';') + 1))).equals("base64")) {
            return null;
        }
        byte[] buf = new byte[(href.length() - comma)/4*3 + 3];
        int length = 0;
        int bits = 0;
        int count = 0;
        for (int i = comma + 1; i < href.length(); i++) {
            int ch = href.charAt(i);
            if (ch == '%' && i + 2 < href.length()) {   // %2B is a +
                int high = hexDigit(href.charAt(i + 1));
                int low = hexDigit(href.charAt(i + 2));
                if (high < 0 || low < 0) {
                    return null;
                }
                ch = high << 4 | low;
                i += 2;
            }
            int value;
            if (ch >= 'A' && ch <= 'Z') {
                value = ch - 'A';
            } else if (ch >= 'a' && ch <= 'z') {
                value = ch - 'a' + 26;
            } else if (ch >= '0' && ch <= '9') {
                value = ch - '0' + 52;
            } else if (ch == '+') {
                value = 62;
            } else if (ch == '/') {
                value = 63;
            } else if (ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r' || ch == '\f') {
                continue;
            } else if (ch == '=') {
                break;
            } else {
                return null;
            }
            bits = (bits << 6 | value) & 0xFFFF;
            count += 6;
            if (count >= 8) {
                count -= 8;
                buf[length++] = (byte) (bits >> count);
            }
        }
        return Arrays.copyOf(buf, length);
    }

    // Returns the value of a hexadecimal digit, or -1.
    private static int hexDigit(char ch) {
        if (ch >= '0' && ch <= '9') {
            return ch - '0';
        } else if (ch >= 'A' && ch <= 'F') {
            return ch - 'A' + 10;
        } else if (ch >= 'a' && ch <= 'f') {
            return ch - 'a' + 10;
        }
        return -1;
    }

    // Returns the length, or "" for auto, as for none.
    static String givenLength(String value) {
        value = SVGState.trim(value);
        return value.equals("auto") ? "" : value;
    }

    // A picture of an SVG image drawn on pages that were read, whose object
    // complete adds to the objects.
    static final class ReadPicture {
        final int n;            // The number of its name
        private final ImageData data;
        private PDFobj object;  // Once it is added to the objects

        ReadPicture(int n, ImageData data) {
            this.n = n;
            this.data = data;
        }

        // Adds the picture to the objects of a PDF that was read, once for all
        // the pages of the same objects, and returns a reference to it.
        List<String> addToObjects(List<PDFobj> objects) {
            if (!Page.inObjects(object, objects)) {
                object = objects.get(Image.addToObjects(objects, data) - 1);
            }
            return Page.reference(object.number);
        }
    }
}   // End of SVGPicture.java
