/*
 * SVGFilterTest.cs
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
/// The filters of the SVG images: their shadows and their blurs.
/// </summary>
[Collection("Timing")]
public class SVGFilterTest {
    private const string SHADOW = "<filter id=\"f\" x=\"-1\" y=\"-1\" width=\"3\" height=\"3\">"
            + "<feDropShadow dx=\"10\" dy=\"20\" stdDeviation=\"4\" flood-color=\"#0000ff\" "
            + "flood-opacity=\"0.5\"/></filter>";

    private static SVGImage Parse(string svg) {
        return new SVGImage(new MemoryStream(Encoding.UTF8.GetBytes(
                "<svg width=\"300\" height=\"300\">" + svg + "</svg>")));
    }

    private static string Repeat(string text, int count) {
        return new StringBuilder(text.Length*count).Insert(0, text, count).ToString();
    }

    // Returns what the filters of the SVG image draw, the parts of each after
    // those of the one before.
    internal static List<SVGFilterPart> Parts(string svg) {
        SVGImage image = Parse(svg);
        PDF pdf = TestSupport.NewPDF();
        image.DrawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.Complete();
        List<SVGFilterPart> parts = new List<SVGFilterPart>();
        foreach (SVGPath path in image.paths) {
            List<SVGFilterPart> own;
            if (image.filtered.TryGetValue(path, out own)) {
                parts.AddRange(own);
            }
        }
        return parts;
    }

    // GradientPDF for an image of 300 by 300 with the content.
    internal static string[] FilterPDF(string svg, Compliance compliance) {
        return SVGGradientTest.GradientPDF("<svg width=\"300\" height=\"300\">" + svg + "</svg>", compliance);
    }

    private static int Count(string text, string part) {
        return SVGGradientTest.Count(text, part);
    }

    // Returns the alpha, 0 to 255, of the picture at the point of the image,
    // and its red, green and blue there.
    private static int AlphaAt(SVGPicture picture, double x, double y, out int[] color) {
        double[] inverse = SVGGradient.Inverse(picture.matrix);
        ImageData data = picture.data;
        int column = (int) Math.Floor((inverse[0]*x + inverse[2]*y + inverse[4])*(double) data.pixelWidth);
        int row = (int) Math.Floor((inverse[1]*x + inverse[3]*y + inverse[5])*(double) data.pixelHeight);
        color = new int[3];
        if (column < 0 || row < 0 || column >= data.pixelWidth || row >= data.pixelHeight) {
            return 0;
        }
        byte[] alpha = Decompressor.Inflate(data.alpha);
        Assert.Equal(data.pixelWidth*data.pixelHeight, alpha.Length);
        int at = row*data.pixelWidth + column;
        if (data.palette != null) {
            color = new int[] {data.palette[0], data.palette[1], data.palette[2]};
            return alpha[at];
        }
        byte[] pixels = Decompressor.Inflate(data.data);
        Assert.Equal(3*alpha.Length, pixels.Length);
        color = new int[] {pixels[3*at], pixels[3*at + 1], pixels[3*at + 2]};
        return alpha[at];
    }

    private static void AlphaIs(string name, SVGPicture picture, double x, double y, int alpha) {
        int[] color;
        int got = AlphaAt(picture, x, y, out color);
        Assert.True(got >= alpha - 5 && got <= alpha + 5,
                name + ": an alpha of " + got + " at " + x + " " + y + ", not " + alpha);
    }

    [Fact]
    public void AShadowIsAPictureUnderTheElement() {
        string svg = SHADOW + "<rect x=\"50\" y=\"50\" width=\"60\" height=\"40\" fill=\"red\" filter=\"url(#f)\"/>";
        List<SVGFilterPart> parts = Parts(svg);
        Assert.Equal(2, parts.Count);
        SVGPicture picture = parts[0].picture;
        Assert.NotNull(picture);
        Assert.True(parts[1].graphic);
        // The rectangle moved by 10, 20: half of it at its edge, a quarter at a corner
        AlphaIs("middle", picture, 90, 90, 127);
        AlphaIs("edge", picture, 60, 90, 64);
        AlphaIs("corner", picture, 60, 70, 32);
        AlphaIs("a deviation out", picture, 56, 90, 20);
        AlphaIs("outside", picture, 46, 90, 0);
        int[] color;
        AlphaAt(picture, 90, 90, out color);
        Assert.Equal(new int[] {0, 0, 255}, color);
        string[] drawn = FilterPDF(svg, Compliance.PDF_1_7);
        int at = drawn[0].IndexOf(" Do\n", StringComparison.Ordinal);
        Assert.True(at >= 0 && at < drawn[0].IndexOf("1 0 0 rg\n50 742 m\n", StringComparison.Ordinal), drawn[0]);
        Assert.Equal(2, Count(drawn[1], "/Subtype /Image"));
    }

    [Fact]
    public void AShadowWithNoBlurIsNoPicture() {
        string[] drawn = FilterPDF("<filter id=\"f\"><feDropShadow dx=\"1\" dy=\"2\" stdDeviation=\"0\" "
                + "flood-color=\"blue\" "
                + "flood-opacity=\".5\"/></filter><rect x=\"50\" y=\"50\" width=\"60\" height=\"40\" fill=\"red\" "
                + "filter=\"url(#f)\"/>", Compliance.PDF_1_7);
        Assert.DoesNotContain("/Subtype /Image", drawn[1]);
        Assert.Contains("1 0 0 1 1 -2 cm\n", drawn[0]);
        Assert.Contains("0 0 1 rg\n", drawn[0]);
        Assert.Contains("/S /Alpha", drawn[1]);
    }

    [Fact]
    public void ABlurIsInTheColorsOfTheElement() {
        string blur = "<filter id=\"f\" x=\"-1\" y=\"-1\" width=\"3\" height=\"3\"><feGaussianBlur "
                + "stdDeviation=\"4\"/></filter>";
        List<SVGFilterPart> parts = Parts(blur
                + "<rect x=\"50\" y=\"50\" width=\"60\" height=\"40\" fill=\"#c80\" opacity=\"0.4\" "
                + "filter=\"url(#f)\"/>");
        Assert.Single(parts);
        Assert.NotNull(parts[0].picture.data.palette);
        AlphaIs("one color", parts[0].picture, 80, 70, 255);    // The opacity is that of the group
        // Of two colors they mix in linear RGB, where half and half is lighter
        string[] filters = {
            blur, blur.Replace("id=\"f\"", "id=\"f\" color-interpolation-filters=\"sRGB\"")};
        int[] mixed = {188, 128};
        for (int i = 0; i < 2; i++) {
            parts = Parts(filters[i] + "<g filter=\"url(#f)\"><rect x=\"50\" y=\"50\" width=\"30\" "
                    + "height=\"60\" fill=\"red\"/>"
                    + "<rect x=\"80\" y=\"50\" width=\"30\" height=\"60\" fill=\"lime\"/></g>");
            Assert.Single(parts);
            int[] left;
            int[] right;
            AlphaAt(parts[0].picture, 80, 80, out left);
            AlphaAt(parts[0].picture, 79.7, 80, out right);
            for (int k = 0; k < 3; k++) {
                int wanted = (k == 2) ? 0 : mixed[i];
                Assert.InRange((left[k] + right[k])/2, wanted - 8, wanted + 8);
            }
        }
    }

    [Fact]
    public void TheStepsOfAnExportedShadowAreOne() {
        string filter = "<filter id=\"f\" x=\"0\" y=\"0\" width=\"300\" height=\"300\" filterUnits=\"userSpaceOnUse\">"
                + "<feFlood flood-opacity=\"0\" result=\"bg\"/><feColorMatrix in=\"SourceAlpha\" values=\"0 0 0 "
                + "0 0 0 0 0 "
                + "0 0 0 0 0 0 0 0 0 0 127 0\" result=\"hard\"/><feOffset dy=\"20\"/><feGaussianBlur "
                + "stdDeviation=\"4\"/>"
                + "<feComposite in2=\"hard\" operator=\"out\"/>"
                + "<feColorMatrix values=\"0 0 0 0 1 0 0 0 0 0 0 0 0 0 0 0 0 0 0.5 0\"/>"
                + "<feBlend in2=\"bg\" result=\"shadow\"/><feBlend in=\"SourceGraphic\" in2=\"shadow\"/></filter>";
        List<SVGFilterPart> parts = Parts(filter
                + "<rect x=\"50\" y=\"50\" width=\"60\" height=\"40\" fill=\"white\" filter=\"url(#f)\"/>");
        Assert.Equal(2, parts.Count);
        Assert.NotNull(parts[0].picture);
        Assert.Equal(0, parts[0].cut);
        Assert.True(parts[1].graphic);
        AlphaIs("shadow", parts[0].picture, 80, 95, 125);
        int[] color;
        AlphaAt(parts[0].picture, 80, 95, out color);
        Assert.Equal(new int[] {255, 0, 0}, color);
        // Under an element that is see-through the shadow is cut out by its shape
        parts = Parts(filter + "<rect x=\"50\" y=\"50\" width=\"60\" height=\"40\" fill-opacity=\".5\" "
                + "filter=\"url(#f)\"/>");
        Assert.Equal(2, parts.Count);
        AlphaIs("cut", parts[0].picture, 80, 80, 0);
    }

    [Fact]
    public void AShadowDoesNotShowThroughAnElementFadedWithIt() {
        List<SVGFilterPart> parts = Parts("<filter id=\"f\"><feDropShadow dx=\"0\" dy=\"9\" stdDeviation=\"2\"/>"
                + "<feComponentTransfer><feFuncA type=\"linear\" slope=\"0.5\"/></feComponentTransfer></filter>"
                + "<rect x=\"50\" y=\"50\" width=\"60\" height=\"40\" fill=\"red\" filter=\"url(#f)\"/>");
        Assert.Equal(2, parts.Count);
        Assert.Equal(SVGPlane.OUT, parts[0].cut);
        Assert.Equal(0.5, parts[1].alpha);
        AlphaIs("beside", parts[0].picture, 80, 93, 125);
    }

    [Fact]
    public void AnInnerShadowIsCutByTheElement() {
        string svg = "<filter id=\"f\"><feOffset in=\"SourceAlpha\" dx=\"8\"/><feGaussianBlur stdDeviation=\"3\"/>"
                + "<feComposite in2=\"SourceAlpha\" operator=\"arithmetic\" k2=\"-1\" k3=\"1\"/>"
                + "<feColorMatrix values=\"0 0 0 0 0 0 0 0 0 1 0 0 0 0 0 0 0 0 1 0\"/><feBlend in2=\"SourceGraphic\"/>"
                + "</filter><rect x=\"50\" y=\"50\" width=\"60\" height=\"40\" fill=\"red\" filter=\"url(#f)\"/>";
        List<SVGFilterPart> parts = Parts(svg);
        Assert.Equal(2, parts.Count);
        Assert.True(parts[0].graphic);
        Assert.Equal(SVGPlane.IN, parts[1].cut);
        AlphaIs("left", parts[1].picture, 51, 70, 250);
        AlphaIs("middle", parts[1].picture, 80, 70, 0);
        Assert.Equal(1, Count(FilterPDF(svg, Compliance.PDF_1_7)[1], "/S /Alpha"));
    }

    [Fact]
    public void TheFunctionsOfAFilterProperty() {
        string rect = "<rect x=\"50\" y=\"50\" width=\"60\" height=\"40\" color=\"lime\" style=\"filter:";
        List<SVGFilterPart> parts = Parts(rect + "drop-shadow(rgba(0, 0, 255, 0.5) 10px 20px 4px)\"/>");
        Assert.Equal(2, parts.Count);
        AlphaIs("edge", parts[0].picture, 60, 90, 64);
        parts = Parts(rect + "grayscale(1) blur(4px) opacity(50%)\"/>");
        Assert.Single(parts);
        AlphaIs("blur", parts[0].picture, 50, 70, 64);
        parts = Parts(rect + "drop-shadow(1px 2px)\"/>");
        Assert.Equal(2, parts.Count);
        Assert.Null(parts[0].picture);
        Assert.Equal(0x00FF00, parts[0].color);
        Assert.Equal(1.0, parts[0].dx);
        Assert.Equal(2.0, parts[0].dy);
    }

    [Fact]
    public void AFilterThatIsNotDrawnLeavesTheElementAsItIs() {
        string rect = "<rect x=\"50\" y=\"50\" width=\"60\" height=\"40\" fill=\"red\" filter=\"url(#f)\"/>";
        string plain = FilterPDF(rect, Compliance.PDF_1_7)[0];
        foreach (string filter in new string[] {
            "", "<filter id=\"f\"/>", "<filter id=\"f\"><feTurbulence/></filter>",
            "<filter id=\"f\"><feTurbulence/><feDisplacementMap in=\"SourceGraphic\" in2=\"t\"/></filter>",
            "<filter id=\"f\"><feColorMatrix type=\"luminanceToAlpha\" values=\"0\"/></filter>",
            "<filter id=\"f\"><feOffset/><feGaussianBlur stdDeviation=\"0\"/></filter>",
            "<filter id=\"f\" width=\"0\"><feGaussianBlur stdDeviation=\"3\"/></filter>",
            "<filter id=\"f\">" + Repeat("<feGaussianBlur stdDeviation=\"3\"/>", 65) + "</filter>",
        }) {
            string content = FilterPDF(filter + rect, Compliance.PDF_1_7)[0];
            // An image with a filter is cut off at its edge
            content = content.Replace("q\n0 792 m\n300 792 l\n300 492 l\n0 492 l\nh\nW\nn\n", "");
            Assert.Contains("1 0 0 rg\n50 742 m\n110 742 l\n110 702 l\n50 702 l\nf\n", content);
            Assert.DoesNotContain(" Do\n", content);
            Assert.True(content.Length <= plain.Length + 100, content);
        }
    }

    [Fact]
    public void AFilterOfATextAndUnderAClipPath() {
        List<SVGFilterPart> parts = Parts(SHADOW + "<text x=\"50\" y=\"90\" font-size=\"80\" "
                + "filter=\"url(#f)\">l</text>");
        Assert.Equal(2, parts.Count);
        int most = 0;
        for (double x = 60.0; x < 90.0; x++) {
            int[] color;
            most = Math.Max(most, AlphaAt(parts[0].picture, x, 80, out color));
        }
        Assert.InRange(most, 60, 120);
        // The clip path of the element clips its shadow, but not what is blurred
        string svg = SHADOW + "<clipPath id=\"c\"><rect x=\"50\" y=\"50\" width=\"70\" height=\"70\"/></clipPath>"
                + "<rect x=\"50\" y=\"50\" width=\"90\" height=\"40\" clip-path=\"url(#c)\" filter=\"url(#f)\"/>";
        Assert.Equal(2, Count(FilterPDF(svg, Compliance.PDF_1_7)[0], "120 672 l\n"));
        AlphaIs("past the clip", Parts(svg)[0].picture, 135, 90, 127);
    }

    [Fact]
    public void AFilterOfAStrokeAGradientAndAPicture() {
        string filter = "<filter id=\"f\" x=\"-1\" y=\"-1\" width=\"3\" height=\"3\">"
                + "<feDropShadow dx=\"0\" dy=\"0\" stdDeviation=\"2\"/></filter>";
        List<SVGFilterPart> parts = Parts(filter
                + "<path d=\"M40 60 H140\" stroke=\"red\" stroke-width=\"20\" stroke-dasharray=\"40 20\" "
                + "filter=\"url(#f)\"/>");
        Assert.Single(parts);   // A box of no height, so the filter is not drawn
        parts = Parts(filter + "<path d=\"M40 60 H140 V100\" stroke=\"red\" fill=\"none\" stroke-width=\"20\" "
                + "stroke-dasharray=\"40 20\" filter=\"url(#f)\"/>");
        AlphaIs("dash", parts[0].picture, 60, 60, 255);
        AlphaIs("gap", parts[0].picture, 90, 60, 0);
        AlphaIs("end of a dash", parts[0].picture, 80, 60, 124);
        parts = Parts(filter + "<linearGradient id=\"g\"><stop/><stop offset=\"1\" "
                + "stop-opacity=\"0\"/></linearGradient>"
                + "<rect x=\"50\" y=\"50\" width=\"100\" height=\"40\" fill=\"url(#g)\" filter=\"url(#f)\"/>");
        AlphaIs("gradient", parts[0].picture, 75, 70, 191);
        AlphaIs("gradient", parts[0].picture, 125, 70, 64);
        parts = Parts(filter + "<image x=\"50\" y=\"50\" width=\"100\" height=\"100\" href=\"data:;base64,"
                + SVGPatternTest.PICTURE_DATA + "\" filter=\"url(#f)\"/>");
        Assert.Equal(2, parts.Count);
        AlphaIs("picture", parts[0].picture, 100, 100, 255);
    }

    [Fact]
    public void AFilterIsScaledWithTheImageAndDrawnOnce() {
        SVGImage image = Parse(SHADOW + "<rect x=\"50\" y=\"50\" width=\"60\" height=\"40\" filter=\"url(#f)\"/>"
                + "<rect x=\"150\" y=\"50\" width=\"60\" height=\"40\" filter=\"url(#f)\"/>");
        image.ScaleBy(0.5f);
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        for (int i = 0; i < 3; i++) {
            image.DrawOn(new Page(pdf, Letter.PORTRAIT));
        }
        pdf.Complete();
        // A picture and its soft mask
        Assert.Equal(2, Count(Encoding.Latin1.GetString(stream.ToArray()), "/Subtype /Image"));
        AlphaIs("half", image.filtered[image.paths[0]][0].picture, 45, 45, 127);
        AlphaIs("half", image.filtered[image.paths[1]][0].picture, 95, 45, 127);
    }

    [Fact]
    public void AFilterIsLeftOutInPDFA1() {
        string[] drawn = FilterPDF(SHADOW
                + "<rect x=\"50\" y=\"50\" width=\"60\" height=\"40\" fill=\"red\" "
                + "filter=\"url(#f)\"/>", Compliance.PDF_A_1B);
        Assert.DoesNotContain("/SMask", drawn[1]);
        Assert.DoesNotContain(" Do\n", drawn[0]);
        Assert.Contains("1 0 0 rg\n", drawn[0]);
    }

    private static void IsQuick(string name, int seconds, Action draw) {
        Stopwatch watch = Stopwatch.StartNew();
        draw();
        Assert.True(watch.Elapsed.TotalSeconds < seconds, name + " took " + watch.Elapsed);
    }

    [Fact]
    public void FiltersAreLimited() {
        const string page = "<rect width=\"300\" height=\"300\" filter=\"url(#f)\"/>";
        const string wide = "<filter id=\"f\"><feGaussianBlur stdDeviation=\"1\"/>";
        string[][] files = {
            new string[] {"many", wide + "</filter>" + Repeat(page, 1000)},
            new string[] {"doubled",
                wide + Repeat("<feComposite operator=\"arithmetic\" k1=\".5\" k2=\".3\" k3=\".3\"/>", 60)
                + "<feColorMatrix values=\"0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0\"/></filter>" + page},
            new string[] {"merged",
                wide + Repeat("<feMerge><feMergeNode/><feMergeNode/></feMerge>", 60) + "</filter>" + page},
            new string[] {"far",
                wide + "</filter><path d=\"M0 0L1e8 1e8\" stroke=\"red\" stroke-dasharray=\"1 1\" "
                        + "filter=\"url(#f)\"/>"},
            new string[] {"huge",
                "<filter id=\"f\"><feDropShadow dx=\"1e30\" dy=\"1e5\" stdDeviation=\"1e30\"/></filter>" + page
                + "<rect x=\"1e30\" width=\"1e35\" height=\"1e38\" stroke=\"red\" stroke-width=\"1e20\" "
                + "filter=\"url(#f)\"/>"},
        };
        foreach (string[] file in files) {
            IsQuick(file[0], 10, () => Parts(file[1]));
        }
        SVGImage image = Parse(wide + "</filter><path filter=\"url(#f)\" d=\"M0 0"
                + Repeat("L300 300L1 0", 400000) + "\"/>");
        PDF pdf = TestSupport.NewPDF();
        Page last = new Page(pdf, Letter.PORTRAIT);
        Exception e = Assert.ThrowsAny<Exception>(() => image.DrawOn(last));
        Assert.Equal("The shadows and the blurs of the SVG are too many to draw.", e.Message);
        Assert.ThrowsAny<Exception>(() => pdf.Complete());
    }

    [Fact]
    public void AFilterOnAPageThatWasRead() {
        List<PDFobj> objects = TestSupport.Read(PDFTest.PdfWithObjects(new string[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
        }));
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        SVGImage image = Parse(SHADOW + "<rect x=\"50\" y=\"50\" width=\"60\" height=\"40\" filter=\"url(#f)\"/>");
        Page page = new Page(pdf, pdf.GetPageObjects(objects)[0]);
        image.DrawOn(page);
        page.Complete(objects);
        pdf.AddObjects(objects);
        pdf.Complete();
        Assert.Equal(2, Count(Encoding.Latin1.GetString(stream.ToArray()), "/Subtype /Image"));
    }

    [Fact]
    public void AShadowTooFarAwayLeavesTheElement() {
        string[] drawn = FilterPDF("<filter id=\"f\" filterUnits=\"userSpaceOnUse\" x=\"-1e6\" y=\"0\" width=\"2e6\" "
                + "height=\"300\"><feDropShadow dx=\"1e6\" dy=\"0\" stdDeviation=\"0\"/></filter><g "
                + "transform=\"scale(1e5)\">"
                + "<rect width=\"9e-5\" height=\"9e-5\" fill=\"red\" filter=\"url(#f)\"/></g>", Compliance.PDF_1_7);
        Assert.Contains("1 0 0 rg\n0 792 m\n", drawn[0]);
    }

    [Fact]
    public void FiltersInFiltersDrawWhatTheyHoldOnce() {
        string nested = Repeat("<g filter=\"url(#f)\">", 40) + "<rect width=\"9\" height=\"9\"/>" + Repeat("</g>", 40);
        string hard = "<filter id=\"f\" x=\"-9\" y=\"-9\" width=\"19\" height=\"19\">"
                + "<feDropShadow dx=\"1\" dy=\"1\" stdDeviation=\"0\"/></filter>";
        Assert.Equal(40, SVGMaskTest.Forms(FilterPDF(hard + nested, Compliance.PDF_1_7)[1]).Count);
        // Nor twice in PDF/A-1
        string twice = "<filter id=\"f\"><feMerge><feMergeNode in=\"SourceGraphic\"/>"
                + "<feMergeNode in=\"SourceGraphic\"/></feMerge></filter>";
        Assert.Equal(1, Count(FilterPDF(twice + nested, Compliance.PDF_A_1B)[0], "0 792 m\n9 792 l\n"));
    }

    [Fact]
    public void AFilterOfAGradientThatHasNoInverse() {
        foreach (string attributes in new string[] {
            "gradientTransform=\"matrix(1e160 1e160 1e160 1e160 0 0)\"",
            "gradientTransform=\"matrix(1e-160 0 0 1e-160 0 0)\"",
            "gradientTransform=\"scale(1e-120)\" x2=\"1e200\"", "x1=\"1e300\" x2=\"-1e300\"", "x1=\"5\" x2=\"5\"",
        }) {
            foreach (string blurred in new string[] {"", " in=\"SourceAlpha\""}) {
                Parts("<filter id=\"f\"><feGaussianBlur" + blurred + " stdDeviation=\"2\"/></filter>"
                        + "<linearGradient id=\"g\" gradientUnits=\"userSpaceOnUse\" " + attributes
                        + "><stop/><stop offset=\"1\" stop-color=\"red\" stop-opacity=\".5\"/></linearGradient>"
                        + "<rect width=\"50\" height=\"50\" fill=\"url(#g)\" filter=\"url(#f)\"/>");
            }
        }
    }

    [Fact]
    public void AFilterOfAMaskHasTheClipsOfTheMask() {
        string svg = "<filter id=\"f\" filterUnits=\"userSpaceOnUse\" x=\"0\" y=\"0\" width=\"300\" height=\"300\">"
                + "<feDropShadow dx=\"0\" dy=\"120\" stdDeviation=\"2\"/></filter><clipPath id=\"c\">"
                + "<rect width=\"300\" height=\"300\"/></clipPath><mask id=\"m\" maskUnits=\"userSpaceOnUse\" "
                + "x=\"0\" y=\"0\" "
                + "width=\"50\" height=\"100\"><rect width=\"300\" height=\"300\" fill=\"white\"/></mask>";
        foreach (string clip in new string[] {"", " clip-path=\"url(#c)\""}) {
            List<SVGFilterPart> parts = Parts(svg + "<g filter=\"url(#f)\"" + clip
                    + "><g mask=\"url(#m)\"><rect width=\"200\" height=\"80\"/></g></g>");
            AlphaIs("masked", parts[0].picture, 25, 160, 255);
            AlphaIs("masked out", parts[0].picture, 90, 160, 0);
        }
    }

    [Fact]
    public void AFilterOfManyLinesInNoOrder() {
        StringBuilder path = new StringBuilder("M0 0");
        long x = 1;
        for (int i = 0; i < 40000; i++) {
            x = x*7919 % 299993;
            path.Append('L').Append(x/1000).Append('.').Append(x % 1000).Append(' ').Append(1 - i % 2);
        }
        string blur = "<filter id=\"f\" x=\"-1\" width=\"3\" y=\"-9\" height=\"19\"><feGaussianBlur "
                + "stdDeviation=\"2\"/></filter>";
        IsQuick("sorted", 6, () => Parts(blur + "<path filter=\"url(#f)\" d=\"" + path + "\"/>"));
        string functions = "<style>rect{filter:" + Repeat("a() ", 250000) + "blur(1px)}g{filter:"
                + Repeat("a() ", 450) + "blur(1px)}</style>" + Repeat("<g/><rect/>", 20000);
        IsQuick("functions", 6, () => Parts(functions));
        string clips = blur + "<clipPath id=\"c\"><rect width=\"300\" height=\"300\"/></clipPath>"
                + "<g filter=\"url(#f)\">" + Repeat("<g clip-path=\"url(#c)\">", 40)
                + Repeat("<rect width=\"300\" height=\"300\"/>", 100) + Repeat("</g>", 41);
        string dashes = blur + "<path filter=\"url(#f)\" fill=\"none\" stroke=\"red\" stroke-width=\"9\" "
                + "stroke-dasharray=\"1 1\" stroke-linejoin=\"round\" stroke-linecap=\"round\" d=\"M0 0"
                + Repeat("L300 300L0 299", 2000) + "\"/>";
        foreach (string svg in new string[] {clips, dashes}) {
            IsQuick((svg == clips) ? "clips" : "dashes", 6, () => {
                // More than can be drawn, which it throws for in some seconds
                Exception e = Assert.ThrowsAny<Exception>(() => Parts(svg));
                Assert.Contains("too many to draw", e.Message);
            });
        }
    }

    [Fact]
    public void TheBlurredStrokeOfATextIsClosed() {
        // The left side of the E, which closes its contour, is as dark as its other upright
        List<SVGFilterPart> parts = Parts("<filter id=\"f\" x=\"-1\" y=\"-1\" width=\"3\" height=\"3\">"
                + "<feGaussianBlur stdDeviation=\"1\"/></filter><text x=\"50\" y=\"200\" font-size=\"200\" "
                + "font-family=\"IBM Plex Sans\" fill=\"none\" stroke=\"#f00\" stroke-width=\"6\" "
                + "filter=\"url(#f)\">BDEH</text>");
        Assert.Single(parts);
        Assert.NotNull(parts[0].picture);
        // Across the middle of the lower half of each letter there are the edges of its contours, in pairs
        int edges = 0;
        bool inside = false;
        for (double x = 40.0; x < 600.0; x += 0.5) {
            int[] color;
            int alpha = AlphaAt(parts[0].picture, x, 165.0, out color);
            if ((alpha > 100) != inside) {
                inside = !inside;
                edges++;
            }
        }
        Assert.Equal(2*(4 + 4 + 2 + 4), edges);
    }
}
}   // End of PDFjet.NET namespace
