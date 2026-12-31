/*
 * ImageData.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.io.*;

/**
 * A PNG, JPEG, BMP or WebP file read once, for the images of many PDFs: its pixels
 * decoded and compressed as a PDF holds them, its alpha, and its size. An
 * Image made of it with {@link Image#Image(PDF, ImageData)} writes it into its
 * PDF without reading the file again, so a batch of documents with the same
 * logo reads the logo once.
 *
 * <p>It does not change once made, so threads that make PDFs at the same time
 * can share it.
 */
public final class ImageData {
    final ImageType imageType;
    // The pixels of the image across and down
    final int pixelWidth;
    final int pixelHeight;
    // The size the file asks for the image to be drawn at, or 0 by 0
    final float physicalWidth;
    final float physicalHeight;
    // The Exif orientation of a JPEG, 2 to 8, or 0
    final int orientation;
    // The stream of the image object: a JPEG's bytes, or the pixels compressed
    final byte[] data;
    // The alpha of a PNG, a BMP or a WebP, compressed, or null
    final byte[] alpha;
    final String colorSpace;
    final int bitsPerComponent;
    // The /Mask of the transparent color of a grayscale or truecolor PNG, or
    // null
    final int[] colorKeyMask;
    // The colors of a pixel of a PNG whose stream is its IDAT data, for the
    // /DecodeParms that undo the PNG filters of its rows, or 0
    final int decodeColors;
    // The colors of the /Indexed color space of a palette PNG, or null
    final byte[] palette;
    // True for a CMYK JPEG that Adobe software wrote, with its inks inverted
    final boolean invertedInks;
    // The samples, compressed, of the function that gives an RGB JPEG of an SVG
    // other colors, 17 of each of its three, or null
    final byte[] recolor;
    // The picture of an SVG, which is smooth however large it is drawn
    boolean interpolated = false;

    /**
     * Reads the image from the bytes of a PNG, JPEG, BMP or WebP file. The bytes are
     * not kept: they can be changed after it.
     *
     * @param bytes the bytes of the image file.
     * @throws Exception  If the bytes are not a PNG, JPEG, BMP or WebP file
     */
    public ImageData(byte[] bytes) throws Exception {
        this(bytes, true);
    }

    /**
     * Reads the image from a stream of a PNG, JPEG, BMP or WebP file.
     *
     * @param inputStream the stream to read the image from.
     * @throws Exception  If an input or output exception occurred, or the
     *     stream is not a PNG, JPEG, BMP or WebP file
     */
    public ImageData(InputStream inputStream) throws Exception {
        this(Content.getFromStream(inputStream), false);
    }

    /**
     * Reads the image from a PNG, JPEG, BMP or WebP file.
     *
     * @param filePath the path of the image file.
     * @throws Exception  If an input or output exception occurred, or the
     *     file is not a PNG, JPEG, BMP or WebP file
     */
    public ImageData(String filePath) throws Exception {
        this(readFile(filePath), false);
    }

    private static byte[] readFile(String filePath) throws Exception {
        try (InputStream stream = new FileInputStream(filePath)) {
            return Content.getFromStream(stream);
        }
    }

    // The image of pixels compressed, a byte each of the red, the green and the
    // blue, or one bit each of a palette, and of their alpha, compressed.
    ImageData(int width, int height, byte[] data, byte[] alpha, byte[] palette, int bits) {
        this.imageType = ImageType.PNG;
        this.pixelWidth = width;
        this.pixelHeight = height;
        this.physicalWidth = 0f;
        this.physicalHeight = 0f;
        this.orientation = 0;
        this.data = data;
        this.alpha = alpha;
        this.colorSpace = "DeviceRGB";
        this.bitsPerComponent = bits;
        this.colorKeyMask = null;
        this.decodeColors = 0;
        this.palette = palette;
        this.invertedInks = false;
        this.recolor = null;
    }

    // The image of another, with another stream, alpha, color space or colors.
    ImageData(ImageData from, byte[] data, byte[] alpha, String colorSpace, int bits, int[] colorKeyMask,
            int decodeColors, byte[] palette, byte[] recolor) {
        this.imageType = from.imageType;
        this.pixelWidth = from.pixelWidth;
        this.pixelHeight = from.pixelHeight;
        this.physicalWidth = from.physicalWidth;
        this.physicalHeight = from.physicalHeight;
        this.orientation = from.orientation;
        this.data = data;
        this.alpha = alpha;
        this.colorSpace = colorSpace;
        this.bitsPerComponent = bits;
        this.colorKeyMask = colorKeyMask;
        this.decodeColors = decodeColors;
        this.palette = palette;
        this.invertedInks = from.invertedInks;
        this.interpolated = from.interpolated;
        this.recolor = recolor;
    }

    // Returns the image with its samples as those of the palette.
    ImageData withPalette(byte[] palette) {
        return new ImageData(this, data, alpha, "DeviceRGB", bitsPerComponent, colorKeyMask, decodeColors, palette,
                recolor);
    }

    // Returns the image of a JPEG with the function of its colors.
    ImageData withFunction(byte[] recolor) {
        return new ImageData(this, data, alpha, colorSpace, bitsPerComponent, colorKeyMask, decodeColors, palette,
                recolor);
    }

    // Returns the image with other pixels, a byte each of the red, the green and
    // the blue, compressed, and the alpha.
    ImageData withPixels(byte[] pixels, byte[] alpha) {
        return new ImageData(this, pixels, alpha, "DeviceRGB", 8, null, 0, palette, recolor);
    }

    // copy: whether a JPEG's bytes, which are its stream, are copied, as bytes
    // the caller keeps can change; bytes read here, or written into a PDF at
    // once, are taken as they are.
    ImageData(byte[] bytes, boolean copy) throws Exception {
        ImageType type = Image.typeOf(bytes);
        int[] mask = null;
        int colors = 0;
        byte[] indexed = null;
        boolean inverted = false;
        int turned = 0;
        byte[] a = null;
        String space = "DeviceRGB";
        int bits = 8;
        if (type == ImageType.JPG) {
            JPGImage jpg = new JPGImage(bytes);
            data = copy ? jpg.getData().clone() : jpg.getData();
            pixelWidth = jpg.getWidth();
            pixelHeight = jpg.getHeight();
            if (jpg.getColorComponents() == 1) {
                space = "DeviceGray";
            } else if (jpg.getColorComponents() == 4) {
                space = "DeviceCMYK";
                inverted = jpg.isAdobe();
            } else if (jpg.getColorComponents() != 3) {
                space = null;   // An image of no color space is not drawn
            }
            physicalWidth = jpg.getPhysicalWidth();
            physicalHeight = jpg.getPhysicalHeight();
            turned = jpg.orientation;
        } else if (type == ImageType.PNG) {
            PNGImage png = new PNGImage(new ByteArrayInputStream(bytes));
            data = png.stream;
            pixelWidth = png.getWidth();
            pixelHeight = png.getHeight();
            mask = png.getColorKeyMask();
            colors = png.decodeColors;
            indexed = png.palette;
            a = png.getAlpha();
            space = png.getColorSpace();
            bits = png.getBitsPerComponent();
            physicalWidth = png.getPhysicalWidth();
            physicalHeight = png.getPhysicalHeight();
        } else if (type == ImageType.WEBP) {
            WebPImage webp = new WebPImage(bytes, false);
            data = webp.getData();
            pixelWidth = webp.getWidth();
            pixelHeight = webp.getHeight();
            a = webp.getAlpha();
            physicalWidth = 0f;
            physicalHeight = 0f;
        } else {
            BMPImage bmp = new BMPImage(new ByteArrayInputStream(bytes));
            data = bmp.getData();
            pixelWidth = bmp.getWidth();
            pixelHeight = bmp.getHeight();
            a = bmp.getAlpha();
            physicalWidth = bmp.getPhysicalWidth();
            physicalHeight = bmp.getPhysicalHeight();
        }
        imageType = type;
        colorKeyMask = mask;
        decodeColors = colors;
        palette = indexed;
        invertedInks = inverted;
        recolor = null;
        orientation = turned;
        alpha = a;
        colorSpace = space;
        bitsPerComponent = bits;
    }

    /**
     * Returns the width of the image in pixels.
     *
     * @return the pixels of the image across.
     */
    public int getPixelWidth() {
        return pixelWidth;
    }

    /**
     * Returns the height of the image in pixels.
     *
     * @return the pixels of the image down.
     */
    public int getPixelHeight() {
        return pixelHeight;
    }
}   // End of ImageData.java
