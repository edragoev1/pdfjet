/*
 * SVGPatternTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Text;
using Xunit;

namespace PDFjet.NET {
/// <summary>
/// The patterns of the SVG images, and the pictures in them.
/// </summary>
public class SVGPatternTest {
    private const string DOTS = "<pattern id=\"p\" width=\"10\" height=\"5\" patternUnits=\"userSpaceOnUse\">"
            + "<rect width=\"4\" height=\"4\" fill=\"red\"/></pattern>";

    // A PNG of 2 by 1 pixels.
    internal const string PICTURE_DATA = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGP4"
            + "z8DAwPAfAAcAAf9+CLHQAAAAAElFTkSuQmCC";

    private static SVGImage Parse(string svg) {
        return new SVGImage(new MemoryStream(Encoding.UTF8.GetBytes(svg)));
    }

    private static string[] Draw(string svg) {
        return SVGMaskTest.MaskPDF(svg, Compliance.PDF_1_7);
    }

    private static int Count(string text, string part) {
        return SVGGradientTest.Count(text, part);
    }

    // Returns the dictionaries of the tiling patterns of the PDF.
    private static List<string> Tilings(string pdf) {
        List<string> tilings = new List<string>();
        string[] parts = pdf.Split(new string[] {"/PatternType 1 "}, StringSplitOptions.None);
        for (int i = 1; i < parts.Length; i++) {
            int end = parts[i].IndexOf(" /Resources", StringComparison.Ordinal);
            tilings.Add((end == -1) ? parts[i] : parts[i].Substring(0, end));
        }
        return tilings;
    }

    internal static string Picture(string attributes) {
        return "<image " + attributes + " href=\"data:image/png;base64," + PICTURE_DATA + "\"/>";
    }

    [Fact]
    public void AFillIsATilingPatternInAForm() {
        string[] drawn = Draw(DOTS + "<rect x=\"20\" y=\"10\" width=\"50\" height=\"50\" fill=\"url(#p)\"/>");
        Assert.Equal("/PaintType 1 /TilingType 1 /XStep 10 /YStep 5 /Matrix [ 1 0 0 1 0 0 ] /BBox [ 0 787 10 792 ]",
                Assert.Single(Tilings(drawn[1])));
        List<string> forms = SVGMaskTest.Forms(drawn[1]);
        Assert.Equal(2, forms.Count);
        Assert.Contains("1 0 0 rg\n0 792 m\n4 792 l\n4 788 l\n0 788 l\nf\n", forms[0]);
        Assert.Contains("/Pattern cs\n/T", forms[1]);
        Assert.Contains(" scn\n20 782 m\n", forms[1]);
        Assert.Equal(1, Count(drawn[0], " Do\n"));
        Assert.DoesNotContain(" rg\n", drawn[0]);
    }

    [Fact]
    public void WhatATileDrawsIsWrittenOnce() {
        // The tiles of a bounding box are as many as the shapes, and what is in them one
        string pdf = Draw("<pattern id=\"p\" width=\"0.5\" height=\"0.5\"><circle r=\"3\"/></pattern>"
                + "<rect width=\"40\" height=\"20\" fill=\"url(#p)\"/>"
                + "<rect y=\"50\" width=\"20\" height=\"30\" fill=\"url(#p)\"/>")[1];
        List<string> tilings = Tilings(pdf);
        Assert.Equal(2, tilings.Count);
        Assert.Contains("/XStep 20 /YStep 10 ", tilings[0]);
        Assert.Contains("/XStep 10 /YStep 15 /Matrix [ 1 0 0 1 0 -50 ]", tilings[1]);
        Assert.Equal(3, SVGMaskTest.Forms(pdf).Count);
    }

    [Theory]
    [InlineData("width=\".5\" height=\".5\" patternContentUnits=\"objectBoundingBox\"",
            "/XStep 32 /YStep 32 /Matrix [ 0.625 0 0 0.625 ")]
    [InlineData("width=\"20\" height=\"10\" patternUnits=\"userSpaceOnUse\" viewBox=\"0 0 10 10\"",
            "/XStep 20 /YStep 10 /Matrix [ 1 0 0 1 ")]
    [InlineData("width=\"20\" height=\"10\" patternUnits=\"userSpaceOnUse\" viewBox=\"0 0 10 10\" "
            + "preserveAspectRatio=\"none\"", "/XStep 20 /YStep 20 /Matrix [ 1 0 0 0.5 ")]
    [InlineData("width=\"20%\" height=\"10%\" patternUnits=\"userSpaceOnUse\" patternTransform=\"rotate(90)\"",
            "/XStep 20 /YStep 10 /Matrix [ 0 -1 1 0 ")]
    public void TheUnitsTheViewBoxAndTheTransform(string attributes, string want) {
        string pdf = Draw("<pattern id=\"p\" " + attributes + "><rect width=\"4\" height=\"4\"/></pattern>"
                + "<rect width=\"40\" height=\"40\" fill=\"url(#p)\"/>")[1];
        Assert.Contains(want, Assert.Single(Tilings(pdf)));
    }

    [Fact]
    public void APatternTakesWhatItHasNotFromThatOfItsHref() {
        string pdf = Draw(DOTS + "<pattern id=\"q\" href=\"#p\" width=\"25\"/>"
                + "<pattern id=\"r\" xlink:href=\"#q\" x=\"3\"/>"
                + "<rect width=\"40\" height=\"40\" fill=\"url(#r)\"/>")[1];
        Assert.Contains("/XStep 25 /YStep 5 /Matrix [ 1 0 0 1 3 0 ]", Assert.Single(Tilings(pdf)));
    }

    [Theory]
    [InlineData("<pattern id=\"p\" width=\"0\" height=\"5\"><rect width=\"5\" height=\"5\"/></pattern>")]
    [InlineData("<pattern id=\"p\" width=\"5\" height=\"5\"/>")]
    [InlineData("<pattern id=\"p\" href=\"#p\"/>")]
    [InlineData("<pattern id=\"p\" height=\"5\"><rect width=\"5\" height=\"5\"/></pattern>")]
    [InlineData("<pattern id=\"p\" width=\"1\" height=\"1\" viewBox=\"0 0 0 1\">"
            + "<rect width=\"5\" height=\"5\"/></pattern>")]
    public void APatternThatCannotBeDrawnIsTheColorAfterIt(string pattern) {
        string[] drawn = Draw(pattern + "<rect width=\"40\" height=\"40\" fill=\"url(#p) red\"/>"
                + "<rect width=\"40\" height=\"40\" fill=\"url(#p)\"/>");
        Assert.Empty(Tilings(drawn[1]));
        Assert.Equal(1, Count(drawn[0], "f\n"));
        Assert.Contains("1 0 0 rg\n", drawn[0]);
    }

    [Fact]
    public void APatternInItselfAndTilesTooSmallAreNotDrawn() {
        string pdf = Draw("<pattern id=\"p\" width=\"10\" height=\"10\" patternUnits=\"userSpaceOnUse\">"
                + "<rect width=\"5\" height=\"5\" fill=\"url(#p) red\"/></pattern>"
                + "<rect width=\"40\" height=\"40\" fill=\"url(#p)\"/>")[1];
        Assert.Single(Tilings(pdf));
        Assert.Contains("1 0 0 rg\n", pdf);
        // A tile of less than a tenth of a point
        Assert.Equal("", Draw("<pattern id=\"p\" width=\"0.05\" height=\"9\" patternUnits=\"userSpaceOnUse\">"
                + "<rect width=\"5\" height=\"5\"/></pattern>"
                + "<rect width=\"40\" height=\"40\" fill=\"url(#p)\"/>")[0]);
    }

    [Fact]
    public void AStrokeAndItsOpacity() {
        string[] drawn = SVGMaskTest.MaskPDF(DOTS + "<rect x=\"9\" y=\"9\" width=\"40\" height=\"40\" fill=\"none\" "
                + "stroke=\"url(#p)\" stroke-width=\"4\" stroke-opacity=\"0.5\"/>", Compliance.PDF_A_3A_UA_1);
        List<string> forms = SVGMaskTest.Forms(drawn[1]);
        Assert.Equal(2, forms.Count);
        Assert.Contains("/Pattern CS\n/T", forms[1]);
        Assert.Contains(" SCN\n", forms[1]);
        Assert.Contains("S\n", forms[1]);
        Assert.Contains(" gs\n", drawn[0]);
        Assert.Contains("/CA 0.5", drawn[1]);
    }

    [Fact]
    public void APatternOfATextIsInItsBoundingBox() {
        List<string> tilings = Tilings(Draw(DOTS
                + "<pattern id=\"q\" width=\"1\" height=\"1\"><rect width=\"9\" height=\"9\"/></pattern>"
                + "<text y=\"20\" fill=\"url(#p)\">a</text><text y=\"50\" fill=\"url(#q)\">b</text>")[1]);
        Assert.Equal(2, tilings.Count);
        Assert.Contains("/XStep 10 /YStep 5 ", tilings[0]);
        Assert.DoesNotContain("/XStep 16 ", tilings[1]);
    }

    [Fact]
    public void APatternIsScaledWithTheImage() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.SetCompression(false);
        Page page = new Page(pdf, Letter.PORTRAIT);
        SVGImage image = Parse("<svg width=\"100\" height=\"100\" viewBox=\"0 0 200 200\">" + DOTS
                + "<rect width=\"40\" height=\"40\" fill=\"url(#p)\"/></svg>");
        image.ScaleBy(4f).SetLocation(50f, 60f);
        image.DrawOn(page);
        pdf.Complete();
        Assert.Contains("/XStep 20 /YStep 10 /Matrix [ 1 0 0 1 0 0 ] /BBox [ 50 722 70 732 ]",
                Assert.Single(Tilings(TestSupport.Latin1(stream.ToArray()))));
    }

    // Ten patterns, each of ten shapes in the next, are ten tiles.
    [Fact]
    public void PatternsInPatternsAreDrawnOnce() {
        StringBuilder svg = new StringBuilder();
        for (int i = 0; i < 10; i++) {
            svg.Append("<pattern id=\"p" + i + "\" width=\"9\" height=\"9\" patternUnits=\"userSpaceOnUse\">");
            for (int j = 0; j < 10; j++) {
                svg.Append("<rect width=\"9\" height=\"9\" fill=\"url(#p" + (i + 1) + ") red\"/>");
            }
            svg.Append("</pattern>");
        }
        Stopwatch time = Stopwatch.StartNew();
        string pdf = Draw(svg + "<rect width=\"50\" height=\"50\" fill=\"url(#p0)\"/>")[1];
        Assert.Equal(10, Tilings(pdf).Count);
        Assert.True(time.ElapsedMilliseconds < 5000, time.ElapsedMilliseconds + " ms");
    }

    [Theory]
    [InlineData("x=\"10\" y=\"20\" width=\"40\" height=\"40\"", "q\n40 0 0 20 10 742 cm\n/Im")]
    [InlineData("x=\"10\" y=\"20\" width=\"40\" height=\"40\" preserveAspectRatio=\"xMinYMin\"",
            "q\n40 0 0 20 10 752 cm\n/Im")]
    [InlineData("x=\"10\" y=\"20\" width=\"40\" height=\"40\" preserveAspectRatio=\"none\"",
            "q\n40 0 0 40 10 732 cm\n/Im")]
    [InlineData("width=\"40\" height=\"40\" preserveAspectRatio=\"xMidYMid slice\"",
            "q\n0 792 m\n40 792 l\n40 752 l\n0 752 l\nh\nW\nn\n80 0 0 40 -20 752 cm\n/Im")]
    [InlineData("width=\"40\"", "q\n40 0 0 20 0 772 cm\n/Im")]
    [InlineData("height=\"40\" width=\"auto\"", "q\n80 0 0 40 0 752 cm\n/Im")]
    [InlineData("", "q\n2 0 0 1 0 791 cm\n/Im")]
    [InlineData("width=\"50%\" height=\"10%\"", "q\n20 0 0 10 15 782 cm\n/Im")]
    [InlineData("width=\"40\" transform=\"rotate(90 0 0) translate(0 -20)\"", "q\n0 -40 20 0 0 792 cm\n/Im")]
    public void APictureIsFittedToItsWidthAndHeight(string attributes, string want) {
        Assert.Contains(want, Draw(Picture(attributes))[0]);
    }

    [Theory]
    [InlineData("width=\"0\"")]
    [InlineData("width=\"40\" height=\"-1\"")]
    [InlineData("width=\"9\" visibility=\"hidden\"")]
    public void APictureOfNoSizeOrHiddenIsNotDrawn(string attributes) {
        Assert.Equal("", Draw(Picture(attributes))[0]);
    }

    [Fact]
    public void APictureIsReadFromTheFileItselfAlone() {
        byte[] data = Convert.FromBase64String(PICTURE_DATA);
        foreach (string href in new string[] {
                "data:image/png;base64," + PICTURE_DATA.Substring(0, 20) + "\n \t" + PICTURE_DATA.Substring(20),
                "DATA:;Base64," + PICTURE_DATA.TrimEnd('='),
                " data:image/jpeg;x=y; base64 ," + PICTURE_DATA.Replace("/", "%2f").Replace("+", "%2B")}) {
            Assert.Equal(data, SVGPicture.DataOf(href.Trim()));
            Assert.Contains("/Im", Draw("<image href=\"" + href + "\"/>")[0]);
        }
        foreach (string href in new string[] {
                "", "#a", "../images/logo.png", "file:///etc/passwd", "https://example.com/a.png",
                "data:image/png," + PICTURE_DATA, "data:image/png;base64", "data:;base64,", "data:;base64,AAAA",
                "data:;base64,!" + PICTURE_DATA, "data:;base64,\u0141" + PICTURE_DATA,
                "data:;base64,%zz" + PICTURE_DATA, "data:;base64," + PICTURE_DATA.Substring(0, 60),
                "data:image/svg+xml;base64," + Convert.ToBase64String(
                        Encoding.ASCII.GetBytes("<svg width='9' height='9'></svg>"))}) {
            Assert.Equal("", Draw("<image width=\"9\" height=\"9\" href=\"" + href + "\"/>")[0]);
        }
    }

    [Fact]
    public void APictureIsAddedToThePDFOnce() {
        string[] drawn = SVGMaskTest.MaskPDF("<defs>" + Picture("id=\"i\" width=\"9\"")
                + "</defs><use href=\"#i\"/><use href=\"#i\" x=\"20\" opacity=\"0.5\"/>" + Picture("width=\"20\""),
                Compliance.PDF_A_3A_UA_1);
        Assert.Equal(3, Count(drawn[0], " Do\n"));
        Assert.Equal(1, Count(drawn[1], "/Subtype /Image"));
        Assert.Equal(1, Count(drawn[0], " gs\n"));
        Assert.Contains("/ca 0.5", drawn[1]);
    }

    [Fact]
    public void APictureInAPatternAndUnderAMask() {
        string pdf = Draw("<pattern id=\"p\" width=\"4\" height=\"4\" patternUnits=\"userSpaceOnUse\">"
                + Picture("width=\"4\"") + "</pattern><mask id=\"m\">" + Picture("width=\"50\"") + "</mask>"
                + "<rect width=\"50\" height=\"50\" fill=\"url(#p)\" mask=\"url(#m)\"/>")[1];
        Assert.Equal(2, Count(pdf, "/XObject << /Im"));
        Assert.Equal(1, Count(pdf, "/Subtype /Image"));
    }

    // A PNG of 1 by 1 pixel of half of black.
    private static string TransparentPicture() {
        MemoryStream png = new MemoryStream();
        png.Write(new byte[] {0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A}, 0, 8);
        Chunk(png, "IHDR", new byte[] {0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0});
        Chunk(png, "IDAT", Compressor.Deflate(new byte[] {0, 0, 0, 0, 128}));
        Chunk(png, "IEND", new byte[0]);
        return "<image width=\"9\" href=\"data:;base64," + Convert.ToBase64String(png.ToArray()) + "\"/>";
    }

    private static void Chunk(Stream png, string type, byte[] data) {
        byte[] chunk = new byte[4 + data.Length];
        Encoding.ASCII.GetBytes(type, 0, 4, chunk, 0);
        Array.Copy(data, 0, chunk, 4, data.Length);
        uint crc = 0xFFFFFFFF;
        foreach (byte b in chunk) {
            crc ^= b;
            for (int i = 0; i < 8; i++) {
                crc = ((crc & 1) != 0) ? (crc >> 1) ^ 0xEDB88320 : crc >> 1;
            }
        }
        Number(png, (uint) data.Length);
        png.Write(chunk, 0, chunk.Length);
        Number(png, ~crc);
    }

    private static void Number(Stream png, uint value) {
        png.Write(new byte[] {(byte) (value >> 24), (byte) (value >> 16), (byte) (value >> 8), (byte) value}, 0, 4);
    }

    [Fact]
    public void APictureWithTransparencyIsRefusedInPDFA1() {
        string svg = TransparentPicture() + "<pattern id=\"p\" width=\"9\" height=\"9\" "
                + "patternUnits=\"userSpaceOnUse\">" + TransparentPicture() + "</pattern>"
                + "<rect width=\"50\" height=\"50\" fill=\"url(#p)\"/>";
        Exception e = Assert.ThrowsAny<Exception>(() => SVGMaskTest.MaskPDF(svg, Compliance.PDF_A_1B));
        Assert.Contains("cannot hold an image with transparency", e.Message);
        Assert.Equal(1, Count(Draw(svg)[1], "/SMask"));
    }

    [Fact]
    public void AnImageIsDrawnAgainAfterAPatternThatThrew() {
        SVGImage image = Parse("<svg width=\"100\" height=\"100\"><pattern id=\"p\" width=\"9\" height=\"9\" "
                + "patternUnits=\"userSpaceOnUse\">" + TransparentPicture() + "</pattern>"
                + "<rect width=\"50\" height=\"50\" fill=\"url(#p)\"/></svg>");
        PDF refusing = new PDF(new MemoryStream());
        refusing.SetCompliance(Compliance.PDF_A_1B);
        Page page = new Page(refusing, Letter.PORTRAIT);
        Assert.ThrowsAny<Exception>(() => image.DrawOn(page));
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.SetCompression(false);
        image.DrawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.Complete();
        // The form of the fill is in the box of the image, that of the tile is not
        string text = TestSupport.Latin1(stream.ToArray());
        Assert.Equal(1, Count(text, "/BBox [ 0 692 100 792 ]"));
        Assert.Equal(1, Count(text, "/BBox [ -14400 -14400 14400 14400 ]"));
    }

    private static string Large(uint width, uint height) {
        byte[] large = Convert.FromBase64String(PICTURE_DATA);
        for (int i = 0; i < 4; i++) {
            large[16 + i] = (byte) (width >> (24 - 8*i));
            large[20 + i] = (byte) (height >> (24 - 8*i));
        }
        return "<image href=\"data:;base64," + Convert.ToBase64String(large) + "\"/>";
    }

    [Fact]
    public void ThePicturesHaveALimitedNumberOfPixels() {
        foreach (string svg in new string[] {
                Large(10000, 5001), Large(4000000000, 4000000000), Large(10000, 3000) + Large(10000, 2001)}) {
            Exception e = Assert.Throws<ArgumentException>(() => Parse("<svg>" + svg + "</svg>"));
            Assert.Equal("The pictures of the SVG have more than 50000000 pixels.", e.Message);
        }
        // A BMP of the older header, which is not read, is left out
        Parse("<svg><image href=\"data:;base64,Qk0AAAAAAAAAAAAAAAAMAAAAZABkAAEAGAAAAAAA\"/></svg>");
        // The same one twice is read once, and one that is not displayed is not read
        Parse("<svg>" + Large(10000, 3000) + Large(10000, 3000) + "<defs>" + Large(10000, 5001) + "</defs></svg>");
    }

    [Fact]
    public void PatternsAndPicturesOnPagesThatWereRead() {
        List<PDFobj> objects = TestSupport.Read(PDFTest.PdfWithObjects(new string[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
        }));
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.SetCompression(false);
        SVGImage image = Parse("<svg width=\"100\" height=\"100\">" + DOTS
                + "<rect width=\"50\" height=\"50\" fill=\"url(#p)\"/>" + Picture("y=\"50\" width=\"50\"") + "</svg>");
        foreach (PDFobj pageObj in pdf.GetPageObjects(objects)) {
            Page page = new Page(pdf, pageObj);
            image.DrawOn(page);
            page.Complete(objects);
        }
        pdf.AddObjects(objects);
        pdf.Complete();
        string text = TestSupport.Latin1(stream.ToArray());
        Assert.Single(Tilings(text));
        Assert.Equal(1, Count(text, "/Subtype /Image"));
        Assert.True(Count(text, "/Pic") >= 4, Count(text, "/Pic") + " names");
    }

    private static string Repeat(string text, int count) {
        return new StringBuilder(text.Length*count).Insert(0, text, count).ToString();
    }

    // What many patterns, gradients or uses share is read once.
    [Fact]
    public void PatternsGradientsAndUsesReadWhatTheyShareOnce() {
        string transform = Repeat("translate(0 0) ", 14000);
        string id = new string('a', 1000000);
        foreach (string svg in new string[] {
                "<pattern id=\"p\" href=\"#" + id + "\"><g/></pattern>"
                        + Repeat("<pattern id=\"ID\" href=\"#p\"/>", 20000),
                "<linearGradient id=\"p\" href=\"#" + id + "\" gradientUnits=\"" + new string(' ', 1000000) + "\"><stop/></linearGradient>"
                        + Repeat("<linearGradient id=\"ID\" href=\"#p\"/>", 20000),
                "<pattern id=\"p\" patternTransform=\"" + transform + "\" viewBox=\"" + new string(' ', 200000)
                        + "0 0 9 9\"><g/></pattern>" + Repeat("<pattern id=\"ID\" href=\"#p\"/>", 4000),
                "<linearGradient id=\"p\" gradientTransform=\"" + transform + "\"><stop/></linearGradient>"
                        + Repeat("<linearGradient id=\"ID\" href=\"#p\"/>", 4000),
                "<image id=\"p\" href=\"data:;base64," + new string('A', 1000000) + "\"/>"
                        + "<image href=\"data:;base64," + new string('A', 1000001) + "\"/>"
                        + Repeat("<use href=\"#p\"/>", 50000)}) {
            StringBuilder numbered = new StringBuilder();
            string[] parts = svg.Split(new string[] {"ID"}, StringSplitOptions.None);
            for (int i = 0; i < parts.Length; i++) {
                if (i > 0) {
                    numbered.Append('q').Append(i);
                }
                numbered.Append(parts[i]);
            }
            Stopwatch time = Stopwatch.StartNew();
            Parse("<svg>" + numbered + "</svg>");
            Assert.True(time.ElapsedMilliseconds < 5000,
                    svg.Substring(0, 20) + " took " + time.ElapsedMilliseconds + " ms");
        }
    }

    private static string PatternsInTspans(int patterns) {
        StringBuilder svg = new StringBuilder("<svg>");
        for (int i = 0; i < patterns; i++) {
            svg.Append("<pattern id=\"p" + i + "\" width=\"9\" height=\"9\" patternUnits=\"userSpaceOnUse\"><text>"
                    + Repeat("<tspan>", 8) + "<tspan fill=\"url(#p" + (i + 1) + ")\">a</tspan>"
                    + Repeat("</tspan>", 8) + "</text></pattern>");
        }
        return svg + "<rect width=\"9\" height=\"9\" fill=\"url(#p0)\"/></svg>";
    }

    // A pattern in a tspan is as deep as the tspan.
    [Fact]
    public void PatternsInTspansNestToALimit() {
        Parse(PatternsInTspans(3));
        Exception e = Assert.Throws<ArgumentException>(() => Parse(PatternsInTspans(6)));
        Assert.Contains("48 deep", e.Message);
    }

    // A picture that is sliced is cut off whatever its overflow, as in a browser.
    [Fact]
    public void ASlicedPictureIsAlwaysCutOff() {
        Assert.Contains("0 752 l\nh\nW\nn\n80 0 0 40 -20 752 cm\n/Im", Draw(Picture(
                "width=\"40\" height=\"40\" preserveAspectRatio=\"xMidYMid slice\" overflow=\"visible\""))[0]);
    }

    private const string TEXT_STROKE =
            "<text x=\"10\" y=\"50\" font-size=\"20\" stroke=\"url(#p) red\" stroke-width=\"2\" ";

    [Theory]
    [InlineData("fill=\"none\"", true)]     // Invisible, so that it is found and read
    [InlineData("fill=\"blue\"", false)]
    [InlineData("fill=\"blue\" paint-order=\"stroke\"", false)]
    [InlineData("fill=\"none\" stroke-opacity=\"0.5\"", true)]
    public void APatternOnTheStrokeOfATextIsDrawnInItsShape(string attributes, bool invisible) {
        string[] drawn = SVGMaskTest.MaskPDF(DOTS + TEXT_STROKE + attributes + ">Text</text>",
                Compliance.PDF_A_3A_UA_1);
        string content = drawn[0];
        string all = string.Join("\0", SVGMaskTest.Forms(drawn[1]));
        Assert.Contains("0 0 0 RG\n2 w\nBT\n", all);
        Assert.Contains("\n1 Tr\n", all);
        Assert.Contains(" scn\n0 692 100 100 re\nf\n", all);
        Assert.DoesNotContain("/Pattern CS", all);
        Assert.Single(Tilings(drawn[1]));
        Assert.Equal(1, Count(drawn[1], "/S /Alpha"));
        Assert.DoesNotContain(" RG\n", content);
        Assert.Equal(1, Count(content, "BT\n"));
        Assert.Equal(invisible, content.Contains("3 Tr\n"));
        Assert.Equal(attributes.Contains("opacity"), content.Contains("/GS1 gs\n"));
        Assert.Equal(attributes.Contains("paint-order"), content.IndexOf("/SM", StringComparison.Ordinal)
                < content.IndexOf("BT\n", StringComparison.Ordinal));
    }

    [Fact]
    public void APatternOnTheFillAndTheStrokeOfATextIsOneTiling() {
        Assert.Single(Tilings(Draw(DOTS + TEXT_STROKE + "fill=\"url(#p)\">Text</text>")[1]));
    }

    [Fact]
    public void APatternOnTheStrokeOfATextInPDFA1IsItsMeanColor() {
        const string pattern = "<pattern id=\"p\" width=\"4\" height=\"4\" patternUnits=\"userSpaceOnUse\">";
        string[] drawn = SVGMaskTest.MaskPDF(pattern + "<rect width=\"2\" height=\"4\" fill=\"red\"/>"
                + "<rect x=\"2\" width=\"2\" height=\"4\" fill=\"blue\"/></pattern>"
                + TEXT_STROKE + "fill=\"none\">Text</text>", Compliance.PDF_A_1A);
        Assert.Contains("0.5 0 0.5 RG\n2 w\n", drawn[0]);
        Assert.DoesNotContain("/SMask", drawn[1]);
        // Tiles that draw nothing
        Assert.DoesNotContain("BT\n", SVGMaskTest.MaskPDF(pattern + "<g/></pattern>"
                + TEXT_STROKE + "fill=\"none\">Text</text>", Compliance.PDF_A_1A)[0]);
    }

    [Theory]
    [InlineData("url(#p) red", "1 0 0 RG\n")]
    [InlineData("url(#p)", "0 0 0 RG\n")]
    public void APatternOfAPictureOnTheStrokeOfATextInPDFA1IsTheColorAfterIt(string stroke, string color) {
        string text = "<text y=\"40\" font-size=\"20\" fill=\"none\" stroke=\"" + stroke + "\">Text</text>";
        // Twice, as the mean is taken once
        string content = SVGMaskTest.MaskPDF("<pattern id=\"p\" width=\"4\" height=\"4\" "
                + "patternUnits=\"userSpaceOnUse\"><image width=\"4\" height=\"4\" href=\"data:image/jpeg;base64,"
                + Convert.ToBase64String(SVGRecolorTest.Jpeg()) + "\"/></pattern>" + text + text,
                Compliance.PDF_A_1A)[0];
        Assert.Equal(2, Count(content, "\n1 Tr\n"));
        Assert.Equal(1, Count(content, color));
    }

    [Fact]
    public void APatternOnTheStrokeOfATextThatIsNotDrawnIsTheColorAfterIt() {
        Assert.Contains("1 0 0 RG\n2 w\n", Draw("<pattern id=\"p\" width=\"0\" height=\"4\">"
                + "<rect width=\"9\" height=\"9\"/></pattern>" + TEXT_STROKE + "fill=\"none\">Text</text>")[0]);
    }
}
}   // End of namespace PDFjet.NET
