/*
 * SVGRecolorTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using Xunit;

namespace PDFjet.NET {
/// <summary>
/// The filters of the SVG images that change colors.
/// </summary>
public class SVGRecolorTest {
    private static SVGImage Parse(string svg) {
        return new SVGImage(new MemoryStream(Encoding.UTF8.GetBytes(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"300\" height=\"300\">" + svg + "</svg>")));
    }

    private static SVGColorStep Step(string function, string value) {
        return SVGColorStep.Of(SVGColorStep.ColorFunction(function, value), null, false);
    }

    private static int Count(string text, string part) {
        return SVGGradientTest.Count(text, part);
    }

    [Fact]
    public void TheFunctionsOfTheFilterProperty() {
        const int c = 0x336699;
        foreach ((string function, string value, int want) in new[] {
            ("grayscale", "", 0x5f5f5f), ("grayscale", "100%", 0x5f5f5f), ("grayscale", "7", 0x5f5f5f),
            ("grayscale", "50%", 0x49627c), ("sepia", "1", 0x7f7158), ("saturate", "0", 0x5f5f5f),
            ("saturate", "2", 0x076dd3), ("invert", "1", 0xcc9966), ("invert", "50%", 0x808080),
            ("brightness", "2", 0x66ccff), ("brightness", "0", 0x000000), ("contrast", "0", 0x808080),
            ("contrast", "200%", 0x004db3), ("hue-rotate", "360deg", c), ("hue-rotate", "180deg", 0x8b5825),
            ("hue-rotate", "0.5turn", 0x8b5825), ("hue-rotate", "200grad", 0x8b5825), ("hue-rotate", "", c),
        }) {
            SVGColorStep step = Step(function, value);
            int got = (step == null) ? c : step.Of(c);
            Assert.True(got == want,
                    function + "(" + value + "): " + got.ToString("x6") + ", not " + want.ToString("x6"));
        }
        foreach ((string function, string value) in new[] {
            ("grayscale", "-1"), ("grayscale", "x"), ("hue-rotate", "90"), ("hue-rotate", "1px"),
            ("brightness", "NaN"), ("contrast", "1e9"), ("glow", "1"), ("grayscale", "1 1"),
        }) {
            Assert.True(SVGColorStep.ColorFunction(function, value) == null, function + "(" + value + ") is read");
        }
        foreach ((string function, string value) in new[] {
            ("grayscale", "0"), ("saturate", "1"), ("brightness", "100%"), ("contrast", "1"),
            ("invert", "0"), ("sepia", "0"), ("hue-rotate", "0"),
        }) {
            Assert.True(Step(function, value) == null, function + "(" + value + ") changes a color");
        }
    }

    // Returns the color that a rectangle of the fill is drawn in after the step.
    private static string Recolored(string step, string fill) {
        string content = SVGFilterTest.FilterPDF("<filter id=\"f\">" + step + "</filter>"
                + "<rect x=\"50\" y=\"50\" width=\"60\" height=\"40\" fill=\"" + fill + "\" filter=\"url(#f)\"/>",
                Compliance.PDF_1_7)[0];
        int end = content.IndexOf(" rg\n50 742 m\n", StringComparison.Ordinal);
        Assert.True(end >= 0, step + ": " + content);
        Assert.DoesNotContain(" Do\n", content);
        int start = content.LastIndexOf('\n', end) + 1;
        return content.Substring(start, end - start);
    }

    [Fact]
    public void TheStepsOfAFilterKeepAShapeAShape() {
        const string sRGB = " color-interpolation-filters=\"sRGB\"";
        foreach ((string step, string fill, string want) in new[] {
            ("<feColorMatrix type=\"saturate\" values=\"0\"" + sRGB + "/>", "red", "0.21 0.21 0.21"),
            ("<feColorMatrix type=\"saturate\" values=\"0\"/>", "red", "0.5 0.5 0.5"),     // In linear RGB
            ("<feColorMatrix type=\"saturate\"/>", "red", "1 0 0"),
            ("<feColorMatrix type=\"hueRotate\" values=\"0\"/>", "red", "1 0 0"),
            ("<feColorMatrix type=\"luminanceToAlpha\"/>", "red", "1 0 0"),    // Not drawn
            ("<feColorMatrix values=\"0 0 1 0 0 1 0 0 0 0 0 1 0 0 0 0 0 0 1 0\"/>", "red", "0 1 0"),
            ("<feComponentTransfer" + sRGB + "><feFuncR type=\"gamma\" exponent=\"2\"/></feComponentTransfer>",
                    "#800000", "0.25 0 0"),
            ("<feComponentTransfer" + sRGB + "><feFuncG type=\"table\" tableValues=\"1 0 1\"/></feComponentTransfer>",
                    "red", "1 1 0"),
            ("<feComponentTransfer" + sRGB + "><feFuncB type=\"discrete\" tableValues=\".2 1\"/>"
                    + "<feFuncR type=\"linear\" slope=\".4\"/></feComponentTransfer>", "red", "0.4 0 0.2"),
            ("<feComponentTransfer><feFuncB type=\"discrete\" tableValues=\"\"/></feComponentTransfer>",
                    "red", "1 0 0"),
        }) {
            string got = Recolored(step, fill);
            Assert.True(got == want, step + ": " + got + ", not " + want);
        }
    }

    [Fact]
    public void WhatAnInnerFilterDrawsToo() {
        string content = SVGFilterTest.FilterPDF("<g style=\"filter:grayscale(1)\"><rect x=\"50\" y=\"50\" "
                + "width=\"60\" height=\"40\" fill=\"red\" style=\"filter:drop-shadow(3px 3px 0 blue)\"/></g>",
                Compliance.PDF_1_7)[0];
        Assert.Contains("0.07 0.07 0.07 rg\n", content);
        Assert.DoesNotContain("0 0 1 rg", content);
    }

    private static SVGStop Stop(double offset, int color, double opacity) {
        return new SVGStop {offset = offset, color = color, opacity = opacity};
    }

    [Fact]
    public void TheStopsOfAGradient() {
        SVGImage image = Parse("");
        SVGGradient gradient = new SVGGradient();
        gradient.stops = new List<SVGStop> {Stop(0.0, 0xff0000, 1.0), Stop(1.0, 0x0000ff, 0.5)};
        List<SVGStop> line = image.Recoloring(new SVGColorStep[] {Step("grayscale", "1")}).Gradient(gradient).stops;
        Assert.Equal(2, line.Count);
        Assert.Equal(0x363636, line[0].color);
        Assert.Equal(0x121212, line[1].color);
        Assert.Equal(0.5, line[1].opacity);
        SVGColorStep linear = SVGColorStep.Of(SVGColorStep.Saturation(0.0, 0.213, 0.072), null, true);
        List<SVGStop> bent = image.Recoloring(new SVGColorStep[] {linear}).Gradient(gradient).stops;
        Assert.Equal(9, bent.Count);
        Assert.Equal(0.5, bent[4].offset);
        Assert.Equal(0.75, bent[4].opacity);
        // The gradient itself is as it was, and the recoloring is made once
        Assert.Equal(0xff0000, gradient.stops[0].color);
        Assert.Equal(2, image.recolorings.next.Count);
        Assert.Same(image.recolorings.next[linear], image.Recoloring(new SVGColorStep[] {linear}));
    }

    private static void WriteChunk(MemoryStream png, string type, byte[] data) {
        byte[] named = new byte[4 + data.Length];
        Encoding.ASCII.GetBytes(type).CopyTo(named, 0);
        data.CopyTo(named, 4);
        Put32(png, data.Length);
        png.Write(named);
        Put32(png, Convert.ToInt32(TestSupport.Crc32(named), 16));
    }

    private static void Put32(MemoryStream png, int value) {
        png.Write(new byte[] {(byte) (value >> 24), (byte) (value >> 16), (byte) (value >> 8), (byte) value});
    }

    // Returns the image data of a PNG of the samples, whose rows have all the
    // filter types of a PNG in turn.
    private static ImageData PngOf(int width, int height, int bits, int colors, byte[] samples) {
        int step = colors*bits/8;
        int row = width*step;
        MemoryStream rows = new MemoryStream();
        for (int y = 0; y < height; y++) {
            int type = y % 5;
            rows.WriteByte((byte) type);
            for (int i = 0; i < row; i++) {
                int left = (i >= step) ? samples[y*row + i - step] : 0;
                int above = (y > 0) ? samples[(y - 1)*row + i] : 0;
                int corner = (i >= step && y > 0) ? samples[(y - 1)*row + i - step] : 0;
                int guess = 0;
                if (type == 1) {
                    guess = left;
                } else if (type == 2) {
                    guess = above;
                } else if (type == 3) {
                    guess = (left + above)/2;
                } else if (type == 4) {
                    int a = Math.Abs(above - corner);
                    int b = Math.Abs(left - corner);
                    int c = Math.Abs(left + above - 2*corner);
                    guess = (a <= b && a <= c) ? left : (b <= c) ? above : corner;
                }
                rows.WriteByte((byte) (samples[y*row + i] - guess));
            }
        }
        MemoryStream png = new MemoryStream();
        png.Write(new byte[] {0x89, (byte) 'P', (byte) 'N', (byte) 'G', (byte) '\r', (byte) '\n', 0x1A, (byte) '\n'});
        WriteChunk(png, "IHDR", new byte[] {
            0, 0, 0, (byte) width, 0, 0, 0, (byte) height, (byte) bits, (byte) ((colors == 3) ? 2 : 0), 0, 0, 0});
        WriteChunk(png, "IDAT", Compressor.Deflate(rows.ToArray()));
        WriteChunk(png, "IEND", new byte[0]);
        return new ImageData(png.ToArray());
    }

    internal static byte[] Jpeg() {
        return File.ReadAllBytes(TestSupport.RepoPath("tests/data/jpeg/restart.jpg"));
    }

    [Fact]
    public void ThePictures() {
        SVGRecoloring r = Parse("").Recoloring(new SVGColorStep[] {Step("invert", "1")});
        const int size = 7*40;
        byte[] rgb = new byte[3*size];
        byte[] deep = new byte[6*size];
        byte[] gray = new byte[size];
        for (int i = 0; i < size; i++) {
            int x = i % 7;
            int y = i / 7;
            byte[] c = {(byte) (x*30), (byte) (y*6), (byte) (x*y + 1)};
            for (int k = 0; k < 3; k++) {
                rgb[3*i + k] = c[k];
                deep[6*i + 2*k] = c[k];
                deep[6*i + 2*k + 1] = c[k];
            }
            gray[i] = (byte) (x*y);
        }
        ImageData made;
        foreach (int bits in new int[] {8, 16}) {
            ImageData data = PngOf(7, 40, bits, 3, (bits == 8) ? rgb : deep);
            made = r.Picture(data);
            Assert.NotSame(data, made);
            Assert.Equal(8, made.bitsPerComponent);
            Assert.Equal(0, made.decodeColors);
            byte[] pixels = Decompressor.Inflate(made.data);
            Assert.Equal(rgb.Length, pixels.Length);
            for (int i = 0; i < pixels.Length; i++) {
                Assert.True(pixels[i] == 255 - rgb[i], bits + " bits: sample " + i + " is " + pixels[i]);
            }
            Assert.Same(made, r.Picture(data));     // Made once
        }
        ImageData grays = PngOf(7, 40, 8, 1, gray);
        made = r.Picture(grays);
        Assert.Equal(768, made.palette.Length);
        Assert.Equal(255, made.palette[0]);
        Assert.Equal(0, made.palette[767]);
        Assert.Same(grays.data, made.data);
        Assert.Equal(grays.decodeColors, made.decodeColors);
        Assert.Null(grays.palette);
        // The transparent color of a PNG is that of its pixels before
        ImageData keyed = PngOf(7, 40, 8, 3, rgb);
        keyed.colorKeyMask = new int[] {30, 30, 6, 6, 2, 2};
        made = r.Picture(keyed);
        Assert.Null(made.colorKeyMask);
        byte[] alpha = Decompressor.Inflate(made.alpha);
        Assert.Equal(size, alpha.Length);
        for (int i = 0; i < size; i++) {
            Assert.Equal((i == 8) ? 0 : 255, alpha[i]);
        }
        ImageData photo = new ImageData(Jpeg());
        made = r.Picture(photo);
        byte[] samples = Decompressor.Inflate(made.recolor);
        Assert.Equal(3*17*17*17, samples.Length);
        Assert.Equal(255, samples[0]);
        Assert.Equal(0, samples[3*16]);
        Assert.Equal(255, samples[3*16 + 1]);
        Assert.Null(photo.recolor);
        // A CMYK JPEG, and data that cannot be read, are left as they are
        ImageData inks = photo.Copy();
        inks.colorSpace = "DeviceCMYK";
        Assert.Same(inks, r.Picture(inks));
        ImageData broken = PngOf(7, 40, 8, 3, rgb);
        Array.Resize(ref broken.data, broken.data.Length/2);
        Assert.Same(broken, r.Picture(broken));
    }

    private static string Photo() {
        return "<image x=\"10\" y=\"10\" width=\"50\" height=\"50\" style=\"filter:sepia(1)\" "
                + "href=\"data:image/jpeg;base64," + Convert.ToBase64String(Jpeg()) + "\"/>";
    }

    [Fact]
    public void AJPEGIsInTheFileAsItWas() {
        string photo = TestSupport.Latin1(Jpeg());
        foreach (Compliance level in new Compliance[] {
            Compliance.PDF_1_7, Compliance.PDF_A_3A_UA_1, Compliance.PDF_A_1A}) {
            string pdf = SVGFilterTest.FilterPDF(Photo(), level)[1];
            Assert.True(pdf.Contains(photo, StringComparison.Ordinal), level + ": the JPEG is not in the PDF");
            Assert.Equal(1, Count(pdf, "/ColorSpace [/DeviceN [/R /G /B] /DeviceRGB "));
            Assert.Equal(1, Count(pdf, "/FunctionType 0"));
        }
    }

    [Fact]
    public void APictureOnAPageThatWasRead() {
        MemoryStream first = new MemoryStream();
        PDF pdf = new PDF(first);
        new Page(pdf, new PageSize(300f, 300f));
        pdf.Complete();
        MemoryStream second = new MemoryStream();
        pdf = new PDF(second);
        List<PDFobj> objects = pdf.Read(new MemoryStream(first.ToArray()));
        Page page = new Page(pdf, pdf.GetPageObjects(objects)[0]);
        Parse(Photo()).DrawOn(page);
        page.Complete(objects);
        pdf.AddObjects(objects);
        pdf.Complete();
        string text = TestSupport.Latin1(second.ToArray());
        Assert.Contains("/NChannel", text);
        Assert.Equal(1, Count(text, "/FunctionType 0"));
    }

    private static long DrawnTwice(SVGImage image) {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        image.DrawOn(new Page(pdf, new PageSize(300f, 300f)));
        image.DrawOn(new Page(pdf, new PageSize(300f, 300f)));
        pdf.Complete();
        Assert.Contains("/FontFile3", TestSupport.Latin1(stream.ToArray()));
        return stream.ToArray().Length;
    }

    [Fact]
    public void OneImageInTwoPDFsHasTheFontsOfEach() {
        SVGImage shared = Parse("<g style=\"filter:grayscale(1)\">"
                + "<text x=\"10\" y=\"50\" fill=\"red\">Text</text></g>");
        Assert.Equal(DrawnTwice(shared), DrawnTwice(shared));
    }

    [Fact]
    public void FiltersInFiltersAreNotDrawnWithoutEnd() {
        // Each filter draws what is in it in 16 colors
        StringBuilder svg = new StringBuilder("<filter id=\"f\">");
        StringBuilder merge = new StringBuilder();
        for (int i = 0; i < 16; i++) {
            string name = "s" + (char) ('a' + i);
            svg.Append("<feColorMatrix in=\"SourceGraphic\" type=\"hueRotate\" values=\"" + (1 + i%9)
                    + new string('0', i/9) + "\" result=\"" + name + "\"/>");
            merge.Append("<feMergeNode in=\"" + name + "\"/>");
        }
        svg.Append("<feMerge>" + merge + "</feMerge></filter>");
        for (int i = 0; i < 8; i++) {
            svg.Append("<g filter=\"url(#f)\">");
        }
        svg.Append("<rect width=\"50\" height=\"50\" fill=\"red\"/>");
        for (int i = 0; i < 8; i++) {
            svg.Append("</g>");
        }
        SVGImage image = Parse(svg.ToString());
        PDF pdf = TestSupport.NewPDF();
        Exception e = Assert.Throws<ArgumentException>(() => image.DrawOn(new Page(pdf, new PageSize(300f, 300f))));
        Assert.Contains("too many to draw", e.Message);
    }

    [Fact]
    public void ThePicturesInManyColorsAreLimited() {
        ImageData photo = new ImageData(Jpeg());
        SVGImage image = Parse("");
        SVGRecoloring r = image.Recoloring(new SVGColorStep[] {Step("invert", "1")});
        r.Picture(photo);
        r.Picture(photo);   // Made once
        Assert.Equal(20L*photo.data.Length + 8*17*17*17, image.filterWork);
        long before = image.filterWork;
        r.Picture(PngOf(7, 40, 8, 1, new byte[7*40]));
        Assert.Equal(before + 20*7*40, image.filterWork);
        ImageData large = photo.Copy();
        large.data = new byte[SVGRaster.MAX_WORK/20];
        Assert.Same(large, r.Picture(large));
        Assert.True(image.filterWork > SVGRaster.MAX_WORK);
    }
}
}   // End of PDFjet.NET namespace
