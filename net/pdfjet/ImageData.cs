/*
 * ImageData.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.IO;

namespace PDFjet.NET {
/// <summary>
/// A PNG, JPEG, BMP or WebP file read once, for the images of many PDFs: its pixels
/// decoded and compressed as a PDF holds them, its alpha, and its size. An
/// Image made of it with <c>new Image(pdf, imageData)</c> writes it into its
/// PDF without reading the file again, so a batch of documents with the same
/// logo reads the logo once.
/// <para>It does not change once made, so threads that make PDFs at the same
/// time can share it.</para>
/// </summary>
public sealed class ImageData {
    internal readonly ImageType imageType;
    // The pixels of the image across and down
    internal readonly int pixelWidth;
    internal readonly int pixelHeight;
    // The size the file asks for the image to be drawn at, or 0 by 0
    internal readonly float physicalWidth;
    internal readonly float physicalHeight;
    // The Exif orientation of a JPEG, 2 to 8, or 0
    internal readonly int orientation;
    // The stream of the image object: a JPEG's bytes, or the pixels compressed
    internal byte[] data;
    // The alpha of a PNG, a BMP or a WebP, compressed, or null
    internal byte[] alpha;
    // The color space, or null for a JPEG of no color space, which is not drawn
    internal String colorSpace;
    internal int bitsPerComponent;
    // The /Mask of the transparent color of a grayscale or truecolor PNG, or
    // null
    internal int[] colorKeyMask;
    // The colors of a pixel of a PNG whose stream is its IDAT data, for the
    // /DecodeParms that undo the PNG filters of its rows, or 0
    internal int decodeColors;
    // The colors of the /Indexed color space of a palette PNG, or null
    internal byte[] palette;
    // True for a CMYK JPEG that Adobe software wrote, with its inks inverted
    internal readonly bool invertedInks;
    // True for the picture of an SVG, which is smooth however large it is drawn
    internal bool interpolated = false;
    // The samples, compressed, of the function that gives an RGB JPEG of an SVG
    // other colors, SVGRecoloring.GRID of each of its three, or null
    internal byte[] recolor = null;

    /// <summary>
    /// Reads the image from the bytes of a PNG, JPEG, BMP or WebP file. The bytes
    /// are not kept: they can be changed after it.
    /// </summary>
    /// <param name="bytes">the bytes of the image file.</param>
    public ImageData(byte[] bytes) : this(bytes, true) {
    }

    /// <summary>
    /// Reads the image from a stream of a PNG, JPEG, BMP or WebP file.
    /// </summary>
    /// <param name="inputStream">the stream to read the image from.</param>
    public ImageData(Stream inputStream) : this(Content.GetFromStream(inputStream), false) {
    }

    /// <summary>
    /// Reads the image from a PNG, JPEG, BMP or WebP file.
    /// </summary>
    /// <param name="filePath">the path of the image file.</param>
    public ImageData(String filePath) : this(File.ReadAllBytes(filePath), false) {
    }

    // Returns a copy, for a filter of an SVG to give other colors before it is
    // drawn: nothing of an image data is set after that.
    internal ImageData Copy() {
        return (ImageData) MemberwiseClone();
    }

    // A picture made of alpha, compressed, for the filters of an SVG: of the one
    // color of the palette, or, with none, of the pixels of data.
    internal ImageData(int pixelWidth, int pixelHeight, byte[] data, byte[] alpha, byte[] palette) {
        this.imageType = ImageType.PNG;
        this.pixelWidth = pixelWidth;
        this.pixelHeight = pixelHeight;
        this.colorSpace = "DeviceRGB";
        this.bitsPerComponent = (palette != null) ? 1 : 8;
        this.data = data;
        this.alpha = alpha;
        this.palette = palette;
    }

    // copy: whether a JPEG's bytes, which are its stream, are copied, as bytes
    // the caller keeps can change; bytes read here, or written into a PDF at
    // once, are taken as they are.
    internal ImageData(byte[] bytes, bool copy) {
        imageType = Image.TypeOf(bytes);
        colorSpace = "DeviceRGB";
        bitsPerComponent = 8;
        if (imageType == ImageType.JPG) {
            JPGImage jpg = new JPGImage(bytes);
            data = copy ? (byte[]) jpg.GetData().Clone() : jpg.GetData();
            pixelWidth = jpg.GetWidth();
            pixelHeight = jpg.GetHeight();
            if (jpg.GetColorComponents() == 1) {
                colorSpace = "DeviceGray";
            } else if (jpg.GetColorComponents() == 4) {
                colorSpace = "DeviceCMYK";
                invertedInks = jpg.IsAdobe();
            } else if (jpg.GetColorComponents() != 3) {
                colorSpace = null;
            }
            physicalWidth = jpg.GetPhysicalWidth();
            physicalHeight = jpg.GetPhysicalHeight();
            orientation = jpg.orientation;
        } else if (imageType == ImageType.PNG) {
            using (Stream inputStream = new MemoryStream(bytes)) {
                PNGImage png = new PNGImage(inputStream);
                data = png.stream;
                pixelWidth = png.GetWidth();
                pixelHeight = png.GetHeight();
                colorKeyMask = png.GetColorKeyMask();
                decodeColors = png.decodeColors;
                palette = png.palette;
                alpha = png.GetAlpha();
                colorSpace = png.GetColorSpace(out bitsPerComponent);
                physicalWidth = png.GetPhysicalWidth();
                physicalHeight = png.GetPhysicalHeight();
            }
        } else if (imageType == ImageType.WEBP) {
            WebPImage webp = new WebPImage(bytes, false);
            data = webp.GetData();
            pixelWidth = webp.GetWidth();
            pixelHeight = webp.GetHeight();
            alpha = webp.GetAlpha();
        } else {
            using (Stream inputStream = new MemoryStream(bytes)) {
                BMPImage bmp = new BMPImage(inputStream);
                data = bmp.GetData();
                pixelWidth = bmp.GetWidth();
                pixelHeight = bmp.GetHeight();
                alpha = bmp.GetAlpha();
                physicalWidth = bmp.GetPhysicalWidth();
                physicalHeight = bmp.GetPhysicalHeight();
            }
        }
    }

    /// <summary>
    /// Returns the width of the image in pixels.
    /// </summary>
    /// <returns>the pixels of the image across.</returns>
    public int GetPixelWidth() {
        return pixelWidth;
    }

    /// <summary>
    /// Returns the height of the image in pixels.
    /// </summary>
    /// <returns>the pixels of the image down.</returns>
    public int GetPixelHeight() {
        return pixelHeight;
    }
}
}   // End of namespace PDFjet.NET
