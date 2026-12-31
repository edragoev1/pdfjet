/*
 * SVGPicture.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;

namespace PDFjet.NET {
/// <summary>
/// The picture of an image element: a PNG, JPEG, BMP or WebP file in the SVG itself,
/// and the matrix from the unit square, its corner the upper left one, to where
/// it is in the image.
/// </summary>
internal sealed class SVGPicture {
    internal readonly ImageData data;
    internal double[] matrix;

    // The most pixels of the PNG, BMP and WebP pictures of an SVG file, each counted
    // once: a few kilobytes of a PNG can hold millions of one color. A JPEG is
    // not decoded.
    internal const long MAX_PIXELS = 50000000;

    internal SVGPicture(ImageData data, double[] matrix) {
        this.data = data;
        this.matrix = matrix;
    }

    // Returns the pixels a PNG, a BMP or a WebP says it has, 0 for a JPEG, or -1 for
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
        if (WebPImage.IsWebP(buf, buf.Length)) {
            try {
                WebPImage webp = new WebPImage(buf, true);
                return Pixels(webp.GetWidth(), webp.GetHeight());
            } catch (Exception) {
                return -1;
            }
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
    internal static int HexDigit(char ch) {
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

/// <summary>
/// An SVG file in an image element.
/// </summary>
internal sealed class SVGFile {
    internal SVGReader reader = null;   // Or null for one that cannot be read
    internal double width = 0.0;        // Its size, or that of its viewBox
    internal double height = 0.0;
    internal bool sized = false;        // It has a size of its own
}

internal sealed partial class SVGReader {
    private long pixels = 0;            // Those SVGPicture.MAX_PIXELS limits
    // The pictures by their href, those that are smooth and those whose pixels
    // stay squares, and by their elements, null for one that is not drawn
    private readonly Dictionary<String, ImageData> smoothPictures =
            new Dictionary<String, ImageData>(StringComparer.Ordinal);
    private readonly Dictionary<String, ImageData> pixelatedPictures =
            new Dictionary<String, ImageData>(StringComparer.Ordinal);
    private readonly Dictionary<XMLNode, ImageData> pictureOf = new Dictionary<XMLNode, ImageData>();
    // The SVG files in it by their href, null for one that cannot be read, and by
    // their elements, null for another picture
    private readonly Dictionary<String, SVGReader> embedded =
            new Dictionary<String, SVGReader>(StringComparer.Ordinal);
    private readonly Dictionary<XMLNode, SVGFile> files = new Dictionary<XMLNode, SVGFile>();

    // Returns the picture of the href of an image element, read once however
    // many elements have it, or null for one that is not drawn: a file or an
    // address outside the SVG, which PDFjet does not open, or data that is not a
    // PNG, JPEG, BMP or WebP file it can read. It is smooth when it is larger than its
    // pixels, as it is unless its image-rendering says otherwise.
    private ImageData ReadPicture(String href, bool smooth) {
        Dictionary<String, ImageData> pictures = smooth ? smoothPictures : pixelatedPictures;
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
                data.interpolated = smooth;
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
        SVGFile file = FileOf(node);
        if (file != null) {
            AddEmbedded(state, attributes, file);
            return;
        }
        ImageData data;
        if (!pictureOf.TryGetValue(node, out data)) {   // By the element too: an href can be megabytes
            data = ReadPicture(HrefValue(node), !state.pixelated);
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
        double x = state.ViewportLength(Attribute(attributes, "x"), state.viewport[0], 0.0);
        double y = state.ViewportLength(Attribute(attributes, "y"), state.viewport[1], 0.0);
        double w;
        double h;
        if (!PictureSize(state, attributes, ref across, ref down, out w, out h)) {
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
        SVGImage.Transform(m, b.operations);
        SVGPath path = new SVGPath();
        path.operations = b.operations;     // Its bounding box
        path.fillAlpha = state.opacity;
        path.clips = drawn.clips;
        path.choices = state.choices;
        path.picture = new SVGPicture(data,
                SVGState.Multiply(m, new double[] {across, 0.0, 0.0, down, x + tx, y + ty}));
        image.paths.Add(path);
    }

    // Returns true when the href is an SVG file in a data URL.
    private static bool IsSVG(String href) {
        const String kind = "data:image/svg+xml";
        return href.Length > kind.Length && href.StartsWith(kind, StringComparison.OrdinalIgnoreCase);
    }

    // Returns the SVG file of an image element, read once, or null for another
    // picture.
    private SVGFile FileOf(XMLNode node) {
        SVGFile file;
        if (files.TryGetValue(node, out file)) {    // By the element: an href can be megabytes
            return file;
        }
        String href = HrefValue(node);
        if (IsSVG(href)) {
            file = new SVGFile();
            file.reader = EmbeddedOf(href);
            if (file.reader != null) {
                Measure(file);
            }
        }
        files[node] = file;
        return file;
    }

    // Returns the reader of the SVG file in the href, read once, or null for one
    // that cannot be.
    private SVGReader EmbeddedOf(String href) {
        SVGReader reader;
        if (embedded.TryGetValue(href, out reader)) {
            return reader;
        }
        embedded[href] = null;
        byte[] buf = SVGPicture.DataOf(href);
        int comma = href.IndexOf(',');
        if (buf == null && comma >= 0) {
            buf = Unescaped(href.Substring(comma + 1));
        }
        if (buf == null) {
            return null;
        }
        try {
            XMLNode file = XMLParser.ParseSkippingDoctype(new MemoryStream(buf));
            if (!file.GetLocalName().Equals("svg")) {
                return null;
            }
            reader = new SVGReader(file, image);
        } catch (Exception) {
            return null;        // It is left out
        }
        reader.root = false;
        embedded[href] = reader;
        return reader;
    }

    // Reads the size of the file, once however often it is drawn.
    private static void Measure(SVGFile file) {
        List<String> order = new List<String>();
        Dictionary<String, String> given = Attributes(file.reader.document, order);
        SVGState state;
        try {
            state = file.reader.ElementState(new SVGState(), file.reader.document, given, order);
        } catch (ArgumentException) {
            return;     // Drawing it says so
        }
        String width = Attribute(given, "width");
        String height = Attribute(given, "height");
        file.sized = GivenLength(width).Length > 0 || GivenLength(height).Length > 0;
        file.width = state.ViewportLength(width, 0.0, 0.0);
        file.height = state.ViewportLength(height, 0.0, 0.0);
        List<double> box = SVGState.ParseNumbers(Attribute(given, "viewBox"));
        if (box != null && box.Count == 4 && box[2] > 0.0 && box[3] > 0.0) {
            if (!(file.width > 0.0) && !(file.height > 0.0)) {
                file.width = box[2];
                file.height = box[3];
            } else if (!(file.width > 0.0)) {
                file.width = file.height*box[2]/box[3];
            } else if (!(file.height > 0.0)) {
                file.height = file.width*box[3]/box[2];
            }
        }
    }

    // Returns the text, in UTF-8, with its %XX read.
    private static byte[] Unescaped(String text) {
        byte[] from = Encoding.UTF8.GetBytes(text);
        byte[] buf = new byte[from.Length];
        int length = 0;
        for (int i = 0; i < from.Length; i++) {
            if (from[i] == '%' && i + 2 < from.Length) {
                int high = SVGPicture.HexDigit((char) from[i + 1]);
                int low = SVGPicture.HexDigit((char) from[i + 2]);
                if (high >= 0 && low >= 0) {
                    buf[length++] = (byte) (high << 4 | low);
                    i += 2;
                    continue;
                }
            }
            buf[length++] = from[i];
        }
        Array.Resize(ref buf, length);
        return buf;
    }

    // Draws the SVG file of an image element, as large as it is, or its viewBox,
    // fitted as a picture is. It inherits nothing, as a file of its own.
    private void AddEmbedded(SVGState state, Dictionary<String, String> attributes, SVGFile file) {
        SVGReader inner = file.reader;
        if (inner == null || drawing.Contains(inner.document)) {
            return;
        }
        CountReused();
        double across = file.width;
        double down = file.height;
        double x = state.ViewportLength(Attribute(attributes, "x"), state.viewport[0], 0.0);
        double y = state.ViewportLength(Attribute(attributes, "y"), state.viewport[1], 0.0);
        double w;
        double h;
        if (!PictureSize(state, attributes, ref across, ref down, out w, out h)) {
            return;
        }
        String aspect = Attribute(attributes, "preserveAspectRatio");
        if (!file.sized && !SVGState.Trim(aspect).StartsWith("none", StringComparison.Ordinal)) {
            across = w;     // It fits its viewBox to that itself
            down = h;
        }
        double[] fit = Fit(new List<double> {0.0, 0.0, across, down}, w, h, aspect);
        SVGState drawn = state.Copy();
        ClipToViewport(drawn, x, y, w, h);
        AddUnpainted(new SVGBox(x, y, x + w, y + h).Operations(SVGState.IDENTITY), state.matrix);
        SVGState first = inner.stack[0].Copy();
        first.matrix = SVGState.Multiply(
                state.matrix, new double[] {fit[0], 0.0, 0.0, fit[1], x + fit[2], y + fit[3]});
        first.viewport = new double[] {across, down};
        first.clips = drawn.clips;
        first.choices = state.choices;
        int before = image.paths.Count;
        // What it draws counts for the limits of the file it is in
        inner.stack = new List<SVGState> {first};
        inner.tspans = stack.Count + tspans;
        inner.counted = counted;
        inner.attributeText = attributeText;
        inner.reused = reused;
        inner.pixels = pixels;
        inner.reusing.Add(null);
        inner.blended = false;
        inner.embeddedRoot = true;
        inner.Draw(inner.document, false);
        inner.tspans = 0;
        counted = inner.counted;
        attributeText = inner.attributeText;
        reused = inner.reused;
        pixels = inner.pixels;
        if (inner.blended) {
            image.Isolate(before);
        }
        for (int i = before; i < image.paths.Count; i++) {
            // The bounding box of the element is that of its width and height
            image.paths[i].outside = true;
        }
    }

    // Returns the width and the height of an image element: as given, one of them in
    // proportion to the other when it is not, or those of the picture. Returns
    // false for none. A picture of no size has that of the element.
    private static bool PictureSize(SVGState state, Dictionary<String, String> attributes,
            ref double across, ref double down, out double w, out double h) {
        String width = GivenLength(Attribute(attributes, "width"));
        String height = GivenLength(Attribute(attributes, "height"));
        w = state.ViewportLength(width, state.viewport[0], -1.0);
        h = state.ViewportLength(height, state.viewport[1], -1.0);
        if (!(across > 0.0 && down > 0.0)) {
            bool given = w > 0.0 && h > 0.0;
            across = given ? w : 300.0;
            down = given ? h : 150.0;
        }
        if (width.Length == 0) {
            w = (height.Length > 0) ? h*across/down : across;
        }
        if (height.Length == 0) {
            h = w*down/across;
        }
        return w > 0.0 && h > 0.0;
    }

    // Returns the length, or "" for auto, as for none.
    private static String GivenLength(String value) {
        value = SVGState.Trim(value);
        return value.Equals("auto") ? "" : value;
    }
}

public partial class SVGImage {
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
            if (!page.CanHold(v)) {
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
        Clip(path.clips, page);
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
