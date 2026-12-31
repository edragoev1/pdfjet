/*
 * WebPImage.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.IO;

namespace PDFjet.NET {
/// <summary>
/// A WebP image: lossy, lossless, with alpha or without. Of an animation it is
/// the first frame, where it is on the canvas. A color profile and the metadata
/// are passed over.
///
/// The WebP reader is written from RFC 9649, the WebP image format with its
/// lossless bitstream, and from the text of RFC 6386, the VP8 data format of the
/// lossy one. It computes in integers alone, so the ports give the same pixels.
/// </summary>
internal sealed class WebPImage {
    // The most bytes the header of a WebP takes: the RIFF header, the header of
    // the first chunk and the size of the image in it.
    internal const int HEADER_LENGTH = 30;

    // The most pixels of an image, 8192 by 6144. The file of one can be of a few
    // bytes, and its pixels are in memory whole, 4 or 5 bytes each, as each is made
    // from others: these take less than 256 MB.
    private const int MAX_PIXELS = 3 << 24;

    internal const String END = "Unexpected end of the WebP stream.";

    private readonly byte[] buf;
    private int w = 0;              // Image width in pixels
    private int h = 0;              // Image height in pixels
    private int frameX = 0;         // The first frame of an animation on its canvas, or the image
    private int frameY = 0;
    private int frameWidth;
    private int frameHeight;
    private int[] pixels;           // Of a lossless one, each its alpha, red, green and blue
    private WebPLossy planes;       // Of a lossy one
    private byte[] alpha;           // Of a lossy one, or null
    private byte[] deflated;
    private byte[] deflatedAlpha;   // Or null when all of the pixels are opaque

    // Reads the image from the bytes of a WebP file, or throws the error of one it
    // cannot read. With headerOnly it reads the size alone, for which
    // HEADER_LENGTH bytes are enough.
    internal WebPImage(byte[] buf, bool headerOnly) {
        this.buf = buf;
        ReadSize();
        if (headerOnly) {
            return;
        }
        Decode();
        Deflate();
        pixels = null;
        planes = null;
        alpha = null;
    }

    internal int GetWidth() {
        return w;
    }

    internal int GetHeight() {
        return h;
    }

    // Returns the deflated red, green and blue of the pixels.
    internal byte[] GetData() {
        return deflated;
    }

    // Returns the deflated alpha of the pixels, one byte a pixel, or null when
    // the image is opaque.
    internal byte[] GetAlpha() {
        return deflatedAlpha;
    }

    // Returns whether the bytes are the start of a WebP file.
    internal static bool IsWebP(byte[] buf, int length) {
        return length >= 12 && IsKind(buf, 0, "RIFF") && IsKind(buf, 8, "WEBP");
    }

    private static bool IsKind(byte[] buf, int at, String kind) {
        for (int i = 0; i < 4; i++) {
            if (buf[at + i] != (byte) kind[i]) {
                return false;
            }
        }
        return true;
    }

    // Returns the 24 bit little endian number at the offset.
    internal static int Uint24(byte[] buf, int at) {
        return (buf[at] & 0xFF) | ((buf[at + 1] & 0xFF) << 8) | ((buf[at + 2] & 0xFF) << 16);
    }

    // Returns the 32 bit little endian number at the offset.
    internal static long Uint32(byte[] buf, int at) {
        return (long) Uint24(buf, at) | ((long) (buf[at + 3] & 0xFF) << 24);
    }

    // Reads the size of the image: that of the canvas of an extended file, or
    // that of the lossy or the lossless image.
    private void ReadSize() {
        if (!IsWebP(buf, buf.Length) || buf.Length < 20) {
            throw new EndOfStreamException(END);
        }
        int end = (int) Math.Min((long) buf.Length, 20L + Uint32(buf, 16));
        int[] size;
        if (IsKind(buf, 12, "VP8X")) {
            if (end < 30) {
                throw new EndOfStreamException(END);
            }
            size = new int[] {Uint24(buf, 24) + 1, Uint24(buf, 27) + 1};
        } else if (IsKind(buf, 12, "VP8L")) {
            size = WebPLossless.SizeOf(buf, 20, end);
        } else if (IsKind(buf, 12, "VP8 ")) {
            size = WebPLossy.SizeOf(buf, 20, end);
        } else {
            throw new InvalidDataException("The WebP file does not start with its image.");
        }
        w = size[0];
        h = size[1];
        if ((long) w * h > MAX_PIXELS) {
            throw new NotSupportedException("The WebP image is larger than " + MAX_PIXELS + " pixels.");
        }
    }

    // Returns where the chunk at the offset ends, without the byte of padding
    // after one of an odd length, which some files leave out at their end.
    private int EndOf(int at, int end) {
        if (end - at < 8) {
            throw new EndOfStreamException(END);
        }
        long length = Uint32(buf, at + 4);
        if (length > end - at - 8) {
            throw new EndOfStreamException(END);
        }
        return at + 8 + (int) length;
    }

    private static int NextOf(int at, int chunkEnd, int end) {
        return Math.Min(chunkEnd + ((chunkEnd - at) & 1), end);
    }

    private void Decode() {
        // The length of the RIFF header ends the file, and what is after it is
        // not of the image. A length past the end is that of a file cut short,
        // whose chunks tell whether the image is whole.
        int end = (int) Math.Min((long) buf.Length, Math.Max(12L, Uint32(buf, 4) + 8));
        int chunkEnd = EndOf(12, end);
        if (!IsKind(buf, 12, "VP8X")) {
            DecodeFrame(12, end, w, h);
            return;
        }
        int at = NextOf(12, chunkEnd, end);
        if ((buf[20] & 0x02) == 0) {    // Not an animation
            DecodeFrame(at, end, w, h);
            return;
        }
        while (true) {
            if (at == end) {
                throw new InvalidDataException("The WebP animation has no frame.");
            }
            chunkEnd = EndOf(at, end);
            if (IsKind(buf, at, "ANMF")) {
                DecodeFirstFrame(at + 8, chunkEnd);
                return;
            }
            at = NextOf(at, chunkEnd, end);
        }
    }

    // Decodes the first frame of the animation.
    private void DecodeFirstFrame(int at, int end) {
        if (end - at < 16) {
            throw new EndOfStreamException(END);
        }
        int x = 2*Uint24(buf, at);
        int y = 2*Uint24(buf, at + 3);
        int width = Uint24(buf, at + 6) + 1;
        int height = Uint24(buf, at + 9) + 1;
        if (x + width > w || y + height > h) {
            throw new InvalidDataException("The frame of the WebP animation is not in its canvas.");
        }
        frameX = x;
        frameY = y;
        DecodeFrame(at + 16, end, width, height);
    }

    // Deflates the colors and the alpha of the canvas a row at a time. The canvas is
    // transparent where the frame is not.
    private void Deflate() {
        using (var color = new Compressor.ImageWriter())
        using (var mask = new Compressor.ImageWriter()) {
            byte[] rgb = new byte[3*w];
            byte[] opacity = new byte[w];
            for (int y = 0; y < h; y++) {
                if (y >= frameY && y < frameY + frameHeight) {
                    ReadRow(y - frameY, rgb, opacity);
                } else {
                    Array.Clear(rgb, 0, rgb.Length);
                    Array.Clear(opacity, 0, opacity.Length);
                }
                color.Write(rgb);
                mask.Write(opacity);
            }
            deflated = color.ToArray();
            if (!mask.AllAre(255)) {
                deflatedAlpha = mask.ToArray();
            }
        }
    }

    // Writes the colors and the alpha of a row of the frame, which are at x.
    private void ReadRow(int y, byte[] rgb, byte[] opacity) {
        int from = y*frameWidth;
        if (planes != null) {
            planes.Colors(y, rgb, 3*frameX);
            for (int x = 0; x < frameWidth; x++) {
                opacity[frameX + x] = (alpha != null) ? alpha[from + x] : (byte) 255;
            }
            return;
        }
        int j = 3*frameX;
        for (int x = 0; x < frameWidth; x++) {
            int pixel = pixels[from + x];
            rgb[j] = (byte) (pixel >> 16);
            rgb[j + 1] = (byte) (pixel >> 8);
            rgb[j + 2] = (byte) pixel;
            opacity[frameX + x] = (byte) (pixel >> 24);
            j += 3;
        }
    }

    // Decodes the lossy or the lossless image of the chunks, of the size given,
    // with the alpha of the ALPH chunk before a lossy one.
    private void DecodeFrame(int at, int end, int width, int height) {
        frameWidth = width;
        frameHeight = height;
        int alphaAt = -1;
        int alphaEnd = 0;
        while (true) {
            if (at == end) {
                throw new InvalidDataException("The WebP file has no image.");
            }
            int chunkEnd = EndOf(at, end);
            int data = at + 8;
            if (IsKind(buf, at, "ALPH")) {
                if (alphaAt < 0) {
                    alphaAt = data;
                    alphaEnd = chunkEnd;
                }
            } else if (IsKind(buf, at, "VP8L")) {
                CheckSize(WebPLossless.SizeOf(buf, data, chunkEnd), width, height);
                pixels = WebPLossless.Decode(buf, data + 5, chunkEnd, width, height);
                return;
            } else if (IsKind(buf, at, "VP8 ")) {
                CheckSize(WebPLossy.SizeOf(buf, data, chunkEnd), width, height);
                // The alpha first, which takes the more memory while it is decoded
                if (alphaAt >= 0) {
                    DecodeAlpha(alphaAt, alphaEnd, width, height);
                }
                planes = new WebPLossy(buf, data, chunkEnd, width, height);
                return;
            }
            at = NextOf(at, chunkEnd, end);
        }
    }

    private static void CheckSize(int[] size, int width, int height) {
        if (size[0] != width || size[1] != height) {
            throw new InvalidDataException("The WebP image is not of the size of its header.");
        }
    }

    // Decodes the alpha of a lossy image from its ALPH chunk: as it is or as the
    // green of a lossless image, each less a prediction of it from the pixels
    // before it.
    private void DecodeAlpha(int at, int end, int width, int height) {
        if (at == end) {
            throw new EndOfStreamException(END);
        }
        byte[] a = new byte[width*height];
        int method = buf[at] & 3;
        int filter = (buf[at] >> 2) & 3;
        if (method == 0) {
            if (end - at - 1 < a.Length) {
                throw new EndOfStreamException(END);
            }
            Array.Copy(buf, at + 1, a, 0, a.Length);
        } else if (method == 1) {
            int[] greens = WebPLossless.Decode(buf, at + 1, end, width, height);
            for (int i = 0; i < a.Length; i++) {
                a[i] = (byte) (greens[i] >> 8);
            }
        } else {
            throw new NotSupportedException("Unknown compression of the alpha of the WebP image.");
        }
        alpha = a;
        if (filter == 0) {
            return;
        }
        for (int x = 1; x < width; x++) {   // The top row, from the left
            a[x] = (byte) (a[x] + a[x - 1]);
        }
        for (int y = 1; y < height; y++) {
            int row = y*width;
            a[row] = (byte) (a[row] + a[row - width]);  // The left column, from above
            for (int i = row + 1; i < row + width; i++) {
                int prediction;
                if (filter == 1) {
                    prediction = a[i - 1];
                } else if (filter == 2) {
                    prediction = a[i - width];
                } else {
                    prediction = Clamp((a[i - 1] & 0xFF) + (a[i - width] & 0xFF) - (a[i - width - 1] & 0xFF));
                }
                a[i] = (byte) (a[i] + prediction);
            }
        }
    }

    // Returns the value, or 0 when it is less and 255 when it is more.
    internal static int Clamp(int value) {
        return (value < 0) ? 0 : ((value > 255) ? 255 : value);
    }
}
}   // End of namespace PDFjet.NET
