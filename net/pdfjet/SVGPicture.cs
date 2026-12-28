/*
 * SVGPicture.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;

namespace PDFjet.NET {
/// <summary>
/// The picture of an image element: a PNG, JPEG or BMP file in the SVG itself,
/// and the matrix from the unit square, its corner the upper left one, to where
/// it is in the image.
/// </summary>
internal sealed class SVGPicture {
    internal readonly ImageData data;
    internal double[] matrix;

    // The most pixels of the PNG and BMP pictures of an SVG file, each counted
    // once: a few kilobytes of a PNG can hold millions of one color. A JPEG is
    // not decoded.
    internal const long MAX_PIXELS = 50000000;

    internal SVGPicture(ImageData data, double[] matrix) {
        this.data = data;
        this.matrix = matrix;
    }

    // Returns the pixels a PNG or a BMP says it has, 0 for a JPEG, or -1 for
    // another file.
    internal static long PixelsOf(byte[] buf) {
        if (buf.Length < 26) {
            return -1;
        }
        if (buf[0] == 0x89 && buf[1] == 'P' && buf[2] == 'N' && buf[3] == 'G') {
            return Pixels(
                    ((long) buf[16] << 24) | ((long) buf[17] << 16) | ((long) buf[18] << 8) | (long) buf[19],
                    ((long) buf[20] << 24) | ((long) buf[21] << 16) | ((long) buf[22] << 8) | (long) buf[23]);
        }
        if (buf[0] == 'B' && buf[1] == 'M') {
            if (buf[14] == 12 && buf[15] == 0 && buf[16] == 0 && buf[17] == 0) {
                return -1;  // The older header, with its size elsewhere, is not read
            }
            long width = buf[18] | (buf[19] << 8) | (buf[20] << 16) | (buf[21] << 24);
            long height = buf[22] | (buf[23] << 8) | (buf[24] << 16) | (buf[25] << 24);
            return Pixels(Math.Abs(width), Math.Abs(height));   // Below 0 from the top down
        }
        return (buf[0] == 0xFF && buf[1] == 0xD8) ? 0 : -1;
    }

    // Returns the product, or one past the most when it is more.
    private static long Pixels(long width, long height) {
        if (width > MAX_PIXELS || height > MAX_PIXELS) {
            return MAX_PIXELS + 1;
        }
        return Math.Min(width*height, MAX_PIXELS + 1);
    }

    // Returns the bytes of a data URL in base64, or null for another URL. White
    // space in it is passed over, and so is what is missing at its end.
    internal static byte[] DataOf(String href) {
        if (!href.StartsWith("data:", StringComparison.OrdinalIgnoreCase)) {
            return null;
        }
        int comma = href.IndexOf(',');
        if (comma < 0) {
            return null;
        }
        String kind = href.Substring(0, comma);
        if (!SVGState.Trim(kind.Substring(kind.LastIndexOf(';') + 1)).Equals(
                "base64", StringComparison.OrdinalIgnoreCase)) {
            return null;
        }
        byte[] buf = new byte[(href.Length - comma)/4*3 + 3];
        int length = 0;
        int bits = 0;
        int count = 0;
        for (int i = comma + 1; i < href.Length; i++) {
            char ch = href[i];
            if (ch == '%' && i + 2 < href.Length) {     // %2B is a +
                int high = HexDigit(href[i + 1]);
                int low = HexDigit(href[i + 2]);
                if (high < 0 || low < 0) {
                    return null;
                }
                ch = (char) (high << 4 | low);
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
        Array.Resize(ref buf, length);
        return buf;
    }

    // Returns the value of a hexadecimal digit, or -1.
    private static int HexDigit(char ch) {
        if (ch >= '0' && ch <= '9') {
            return ch - '0';
        }
        if (ch >= 'A' && ch <= 'F') {
            return ch - 'A' + 10;
        }
        if (ch >= 'a' && ch <= 'f') {
            return ch - 'a' + 10;
        }
        return -1;
    }
}

public partial class SVGImage {
    // Returns the picture of the href of an image element, read once however
    // many elements have it, or null for one that is not drawn: a file or an
    // address outside the SVG, which PDFjet does not open, or data that is not a
    // PNG, JPEG or BMP file it can read.
    private ImageData ReadPicture(String href) {
        ImageData data;
        if (pictures.TryGetValue(href, out data)) {
            return data;
        }
        byte[] buf = SVGPicture.DataOf(href);
        long count = (buf != null) ? SVGPicture.PixelsOf(buf) : -1;
        if (count >= 0) {
            pixels += count;
            if (pixels > SVGPicture.MAX_PIXELS) {
                throw new ArgumentException(
                        "The pictures of the SVG have more than " + SVGPicture.MAX_PIXELS + " pixels.");
            }
            try {
                data = new ImageData(buf, false);
            } catch (Exception) {
                data = null;    // One that cannot be read is left out
            }
        }
        pictures[href] = data;
        return data;
    }

    // Adds the picture of an image element: in its x, y, width and height, one
    // of which is in proportion to the other when it is not given, or its pixels
    // when neither is, as its preserveAspectRatio fits it there. A JPEG is turned
    // as its Exif orientation says.
    private void AddPicture(SVGState state, Dictionary<String, String> attributes, XMLNode node) {
        double[] m = state.matrix;
        if (state.hidden || state.invisible || m[0]*m[3] - m[1]*m[2] == 0.0) {
            return;
        }
        ImageData data;
        if (!pictureOf.TryGetValue(node, out data)) {   // By the element too: an href can be megabytes
            data = ReadPicture(HrefValue(node));
            pictureOf[node] = data;
        }
        if (data == null) {
            return;
        }
        double across = data.pixelWidth;
        double down = data.pixelHeight;
        if (data.orientation >= 5) {
            across = data.pixelHeight;
            down = data.pixelWidth;
        }
        String width = GivenLength(Attribute(attributes, "width"));
        String height = GivenLength(Attribute(attributes, "height"));
        double x = ViewportLength(Attribute(attributes, "x"), state.viewport[0], 0.0);
        double y = ViewportLength(Attribute(attributes, "y"), state.viewport[1], 0.0);
        double w = ViewportLength(width, state.viewport[0], -1.0);
        double h = ViewportLength(height, state.viewport[1], -1.0);
        if (width.Length == 0) {
            w = across;
            if (height.Length > 0) {
                w = h*across/down;
            }
        }
        if (height.Length == 0) {
            h = w*down/across;
        }
        if (!(w > 0.0 && h > 0.0)) {
            return;
        }
        double[] fit = Fit(new List<double> {0.0, 0.0, across, down}, w, h,
                Attribute(attributes, "preserveAspectRatio"));
        double tx = fit[2];
        double ty = fit[3];
        across = across*fit[0];
        down = down*fit[1];
        SVGState drawn = state.Copy();
        // Sliced, by more than rounding, and cut off whatever its overflow, as in a browser
        if (across > w*1.000001 || down > h*1.000001) {
            ClipToViewport(drawn, x, y, w, h);
        }
        Builder b = new Builder();
        b.MoveTo(x + tx, y + ty);
        b.LineTo(x + tx + across, y + ty);
        b.LineTo(x + tx + across, y + ty + down);
        b.LineTo(x + tx, y + ty + down);
        b.ClosePath();
        CountOperations(b.operations.Count + ClipOperations(drawn.clips));
        Transform(m, b.operations);
        SVGPath path = new SVGPath();
        path.operations = b.operations;     // Its bounding box
        path.fillAlpha = state.opacity;
        path.clips = drawn.clips;
        path.choices = state.choices;
        path.picture = new SVGPicture(data,
                SVGState.Multiply(m, new double[] {across, 0.0, 0.0, down, x + tx, y + ty}));
        paths.Add(path);
    }

    // Returns the length, or "" for auto, as for none.
    private static String GivenLength(String value) {
        value = SVGState.Trim(value);
        return value.Equals("auto") ? "" : value;
    }

    // Draws the picture of an image element. A PDF/A-1 file cannot hold one with
    // transparency, as it cannot an Image.
    private void DrawPicture(SVGPath path, Page page) {
        double[] m = path.picture.matrix;
        float[] matrix = new float[] {
            (float) m[0], (float) -m[1], (float) -m[2], (float) m[3],
            (float) (m[2] + m[4] + (double) x),
            (float) ((double) page.height - (double) y - m[3] - m[5]),
        };
        foreach (float v in matrix) {
            if (!FastFloat.IsWritable(v)) {
                return;
            }
        }
        if (path.fillAlpha == 0f || !IsWritable(path, page)) {
            return;
        }
        String name = page.PictureName(path.picture.data);
        if (name == null) {
            return;
        }
        page.SaveGraphicsState();
        Clip(path, page);
        if (path.fillAlpha < 1f && !page.pdf.IsPDFA1()) {
            GraphicsState gs = new GraphicsState();
            gs.SetAlphaNonStroking(path.fillAlpha);
            gs.SetAlphaStroking(path.fillAlpha);
            page.SetGraphicsState(gs);
        }
        page.Append(Page.MatrixOf(matrix));
        page.Append(" cm\n");
        page.Append(Image.OrientationMatrix(path.picture.data.orientation));
        page.Append(name);
        page.Append(" Do\n");
        page.RestoreGraphicsState();
    }
}

/// <summary>
/// A picture of an SVG image drawn on pages that were read, whose object
/// Complete adds to the objects.
/// </summary>
internal sealed class ReadPicture {
    internal readonly int n;    // The number of its name
    private readonly ImageData data;
    private PDFobj obj = null;  // Once it is added to the objects

    internal ReadPicture(int n, ImageData data) {
        this.n = n;
        this.data = data;
    }

    // Adds the picture to the objects of a PDF that was read, once for all the
    // pages of the same objects, and returns a reference to it.
    internal List<String> AddToObjects(List<PDFobj> objects) {
        if (!Page.InObjects(obj, objects)) {
            obj = objects[new Image(objects, data).objNumber - 1];
        }
        return PageForm.Reference(obj.number);
    }
}
}   // End of namespace PDFjet.NET
