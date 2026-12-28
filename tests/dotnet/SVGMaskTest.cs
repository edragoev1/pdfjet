/*
 * SVGMaskTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text;
using Xunit;

namespace PDFjet.NET {
/// <summary>
/// The masks of the SVG images, and the gradients of strokes and texts, which
/// are drawn in forms of their own.
/// </summary>
public class SVGMaskTest {
    private const string STOPS = SVGGradientTest.STOPS;
    private const string FADE = SVGGradientTest.FADE;
    private const string MASKED = "<g mask=\"url(#m)\"><rect width=\"50\" height=\"50\" fill=\"red\"/>"
            + "<rect x=\"40\" width=\"50\" height=\"50\" fill=\"blue\"/></g>";

    private static SVGImage Parse(string svg) {
        return new SVGImage(new MemoryStream(Encoding.UTF8.GetBytes(svg)));
    }

    // GradientPDF for an image of 100 by 100 with the content.
    internal static string[] MaskPDF(string svg, Compliance compliance) {
        return SVGGradientTest.GradientPDF("<svg width=\"100\" height=\"100\">" + svg + "</svg>", compliance);
    }

    private static int Count(string text, string part) {
        return SVGGradientTest.Count(text, part);
    }

    // Returns the streams of the forms of an uncompressed PDF, in turn.
    internal static List<string> Forms(string pdf) {
        List<string> forms = new List<string>();
        string[] parts = pdf.Split(new string[] {"/Subtype /Form"}, StringSplitOptions.None);
        for (int i = 1; i < parts.Length; i++) {
            int start = parts[i].IndexOf("stream\n", StringComparison.Ordinal) + "stream\n".Length;
            int end = parts[i].IndexOf("\nendstream", start, StringComparison.Ordinal);
            forms.Add(parts[i].Substring(start, end - start));
        }
        return forms;
    }

    [Fact]
    public void AMaskFadesItsElementAsOneGroup() {
        string[] drawn = MaskPDF("<mask id=\"m\"><rect width=\"60\" height=\"60\" fill=\"white\"/></mask>" + MASKED,
                Compliance.PDF_1_7);
        List<string> forms = Forms(drawn[1]);
        Assert.Equal(2, forms.Count);
        Assert.Contains("1 1 1 rg\n0 792 m\n60 792 l\n", forms[0]);
        Assert.Contains("1 0 0 rg\n", forms[1]);
        Assert.Contains("0 0 1 rg\n", forms[1]);
        Assert.DoesNotContain(" rg\n", drawn[0]);
        Assert.Equal(1, Count(drawn[0], " gs\n"));
        Assert.Equal(1, Count(drawn[0], " Do\n"));
        Assert.StartsWith("q\n/SM", drawn[0]);
        Assert.Equal(1, Count(drawn[1], "/SMask << /Type /Mask /S /Luminosity /G "));
        Assert.Equal(2, Count(drawn[1],
                "/BBox [ 0 692 100 792 ] /Group << /S /Transparency /CS /DeviceRGB >>"));
        // 10 percent around the bounding box, 90 by 50, is where the mask is
        Assert.Contains("-9 797 m\n99 797 l\n99 737 l\n-9 737 l\n", forms[0]);
    }

    [Fact]
    public void AMaskOfTypeAlphaFadesByItsAlpha() {
        foreach (string mask in new string[] {
            "<mask id=\"m\" mask-type=\"alpha\">", "<mask id=\"m\" style=\"mask-type:alpha\">",
        }) {
            string pdf = MaskPDF(mask + "<rect width=\"60\" height=\"60\" fill-opacity=\"0.5\"/></mask>" + MASKED,
                    Compliance.PDF_1_7)[1];
            Assert.Contains("/SMask << /Type /Mask /S /Alpha /G ", pdf);
            Assert.Contains("/ca 0.5", pdf);
        }
    }

    [Fact]
    public void TheUnitsOfAMaskPlaceItsContentAndItsRegion() {
        string pdf = MaskPDF("<mask id=\"m\" maskContentUnits=\"objectBoundingBox\" maskUnits=\"userSpaceOnUse\""
                + " x=\"20\" y=\"20\" width=\"30\" height=\"30\">"
                + "<rect width=\"0.5\" height=\"1\" fill=\"white\"/></mask>"
                + "<rect x=\"10\" y=\"10\" width=\"40\" height=\"20\" mask=\"url(#m)\"/>", Compliance.PDF_1_7)[1];
        List<string> forms = Forms(pdf);
        Assert.Equal(2, forms.Count);
        Assert.Contains("20 772 m\n50 772 l\n50 742 l\n20 742 l\n", forms[0]);
        Assert.Contains("10 782 m\n30 782 l\n30 762 l\n10 762 l\n", forms[0]);
    }

    [Fact]
    public void AMaskInheritsFromTheElementsItIsInAndNotFromTheOneItMasks() {
        string pdf = MaskPDF("<g fill=\"lime\"><mask id=\"m\" opacity=\"0.5\" display=\"none\" transform=\"scale(2)\">"
                + "<rect width=\"60\" height=\"60\"/></mask></g>"
                + "<g fill=\"red\" mask=\"url(#m)\"><rect width=\"50\" height=\"50\"/></g>", Compliance.PDF_1_7)[1];
        List<string> forms = Forms(pdf);
        Assert.Equal(2, forms.Count);
        Assert.Contains("0 1 0 rg\n0 792 m\n60 792 l\n", forms[0]);
        Assert.DoesNotContain("/ca 0.5", pdf);
    }

    [Fact]
    public void AMaskThatIsNotThereIsLeftOutAndAnEmptyOneHidesTheElement() {
        foreach (string mask in new string[] {"", "<g id=\"m\"/>"}) {
            string[] drawn = MaskPDF(mask + MASKED, Compliance.PDF_1_7);
            Assert.Contains("1 0 0 rg\n", drawn[0]);
            Assert.DoesNotContain("/SMask", drawn[1]);
        }
        foreach (string mask in new string[] {
            "<mask id=\"m\"/>", "<mask id=\"m\" width=\"0\"><rect width=\"9\" height=\"9\"/></mask>",
        }) {
            Assert.Equal("", MaskPDF(mask + MASKED, Compliance.PDF_1_7)[0]);
        }
        // A mask that masks what it draws with itself is drawn without
        string content = MaskPDF("<mask id=\"m\">"
                + "<rect width=\"60\" height=\"60\" fill=\"white\" mask=\"url(#m)\"/></mask>"
                + MASKED, Compliance.PDF_1_7)[0];
        Assert.Equal(1, Count(content, " Do\n"));
    }

    [Fact]
    public void MasksAreNested() {
        string[] drawn = MaskPDF("<mask id=\"n\"><rect width=\"30\" height=\"30\" fill=\"white\"/></mask>"
                + "<mask id=\"m\"><rect width=\"60\" height=\"60\" fill=\"white\" mask=\"url(#n)\"/></mask>"
                + "<g mask=\"url(#m)\"><rect width=\"50\" height=\"50\" fill=\"red\" mask=\"url(#n)\"/></g>",
                Compliance.PDF_1_7);
        List<string> forms = Forms(drawn[1]);
        // The mask n is one form in the region of the rect of 60 and one in that of 50
        Assert.Equal(6, forms.Count);
        Assert.Equal(2, Count(string.Join("", forms), " gs\n"));
        Assert.Equal(1, Count(drawn[0], " gs\n"));
    }

    [Fact]
    public void AnImageDrawnTwiceWritesItsFormsOnce() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.SetCompression(false);
        SVGImage image = Parse("<svg width=\"100\" height=\"100\"><mask id=\"m\">"
                + "<rect width=\"60\" height=\"60\" fill=\"white\"/></mask>" + MASKED + "</svg>");
        for (int i = 0; i < 2; i++) {
            image.DrawOn(new Page(pdf, Letter.PORTRAIT));
        }
        pdf.Complete();
        string written = TestSupport.Latin1(stream.ToArray());
        Assert.Equal(2, Forms(written).Count);
        Assert.Equal(1, Count(written, "/SMask"));
    }

    [Fact]
    public void PDFA1DrawsTheElementWhole() {
        string[] drawn = MaskPDF("<mask id=\"m\"><rect width=\"60\" height=\"60\" fill=\"white\"/></mask>" + MASKED,
                Compliance.PDF_A_1B);
        Assert.DoesNotContain("/SMask", drawn[1]);
        Assert.DoesNotContain("/Transparency", drawn[1]);
        Assert.Contains("1 0 0 rg\n", drawn[0]);
    }

    [Fact]
    public void AGradientStrokeIsAPatternInAForm() {
        string[] drawn = MaskPDF("<linearGradient id=\"g\">" + STOPS + "</linearGradient>"
                + "<path d=\"M10 10 L90 40\" stroke=\"url(#g)\" stroke-width=\"4\" stroke-dasharray=\"6 2\""
                + " stroke-linecap=\"round\"/>", Compliance.PDF_1_7);
        List<string> forms = Forms(drawn[1]);
        Assert.Single(forms);
        Assert.Contains("/Pattern CS\n/P1 SCN\n[6 2] 0 d\n1 J\n4 w\n10 782 m\n90 752 l\nS\n", forms[0]);
        Assert.Contains("/Fm", drawn[0]);
        Assert.DoesNotContain("/SMask", drawn[1]);
        Assert.Contains("/Pattern << /P1 << /Type /Pattern /PatternType 2 /Matrix [ 80 0 0 -30 10 782 ] "
                + "/Shading << /ShadingType 2", drawn[1]);
    }

    [Fact]
    public void AGradientStrokeFadesThroughASoftMaskButNotInPDFA1() {
        string svg = "<linearGradient id=\"g\">" + FADE + "</linearGradient>"
                + "<path d=\"M10 10 L90 40\" stroke=\"url(#g)\"/>";
        string pdf = MaskPDF(svg, Compliance.PDF_1_7)[1];
        Assert.Equal(2, Forms(pdf).Count);
        Assert.Contains("/Group << /S /Transparency /CS /DeviceGray >>", pdf);
        Assert.Equal(1, Count(pdf, "/SMask"));
        pdf = MaskPDF(svg, Compliance.PDF_A_1B)[1];
        Assert.Single(Forms(pdf));
        Assert.DoesNotContain("/SMask", pdf);
        Assert.DoesNotContain("/Transparency", pdf);
    }

    [Fact]
    public void AStrokeOfARepeatedGradientIsPaintedToItsMiters() {
        // 100 wide, and the stroke 2 times 4 past it on both sides: 2 copies more
        string pdf = MaskPDF("<linearGradient id=\"g\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" x2=\"50\""
                + " spreadMethod=\"repeat\">" + STOPS + "</linearGradient>"
                + "<rect width=\"100\" height=\"50\" stroke=\"url(#g)\" stroke-width=\"4\"/>", Compliance.PDF_1_7)[1];
        Assert.Contains("/Coords [ -50 0 150 0 ]", pdf);
    }

    [Fact]
    public void ATextOfAGradientIsTextInAForm() {
        string[] drawn = MaskPDF("<linearGradient id=\"g\">" + STOPS + "</linearGradient>"
                + "<text x=\"10\" y=\"50\" font-size=\"20\" fill=\"url(#g)\">Text</text>", Compliance.PDF_A_3A_UA_1);
        List<string> forms = Forms(drawn[1]);
        Assert.Single(forms);
        Assert.Contains("/Pattern cs\n/P1 scn\n", forms[0]);
        Assert.Contains("BT\n", forms[0]);
        Assert.DoesNotContain("BT\n", drawn[0]);
        Assert.Contains("/Resources << /Font << /F", drawn[1]);
    }

    [Fact]
    public void AGradientOnTheStrokeOfATextIsDrawnInItsShape() {
        const string gradient = "<linearGradient id=\"g\">" + STOPS + "</linearGradient>";
        foreach (string attributes in new string[] {
            "fill=\"none\"",                              // Invisible, so that it is found and read
            "fill=\"red\"",                               // Its fill is read
            "fill=\"red\" paint-order=\"stroke\"",        // The stroke first
            "fill=\"none\" stroke-opacity=\"0.5\"",       // Faded as one
        }) {
            string[] drawn = MaskPDF(gradient + "<text x=\"10\" y=\"50\" font-size=\"20\" stroke=\"url(#g)\" "
                    + "stroke-width=\"2\" " + attributes + ">Text</text>", Compliance.PDF_A_3A_UA_1);
            List<string> forms = Forms(drawn[1]);
            // The shape, the gradient, which is a form of its own, and the group of it
            Assert.Equal(3, forms.Count);
            Assert.Contains("0 0 0 RG\n2 w\nBT\n", forms[0]);
            Assert.Contains("\n1 Tr\n", forms[0]);
            Assert.Contains("/Pattern cs\n/P1 scn\n0 692 100 100 re\nf\n", forms[1]);
            Assert.DoesNotContain("/Pattern CS", string.Concat(forms));
            Assert.DoesNotContain(" RG\n", drawn[0]);
            Assert.Equal(1, Count(drawn[0], "BT\n"));
            Assert.Equal(attributes.Contains("none"), drawn[0].Contains("3 Tr\n"));
            Assert.Equal(attributes.Contains("opacity"), drawn[0].Contains("/GS1 gs\n"));
            Assert.Contains("/S /Alpha", drawn[1]);
            Assert.Equal(attributes.Contains("paint-order"), drawn[0].IndexOf("/SM", StringComparison.Ordinal)
                    < drawn[0].IndexOf("BT\n", StringComparison.Ordinal));
        }
        // PDF/A-1 has no soft masks: the mean color of the stops; and so is a gradient of one color
        const string text = "<text x=\"10\" y=\"50\" font-size=\"20\" fill=\"none\" stroke=\"url(#g)\">Text</text>";
        string[] mean = MaskPDF(gradient + text, Compliance.PDF_A_1A);
        Assert.Contains("0.5 0 0.5 RG\n", mean[0]);
        Assert.DoesNotContain("/SMask", mean[1]);
        string[] one = MaskPDF("<linearGradient id=\"g\"><stop stop-color=\"#0f0\"/></linearGradient>" + text,
                Compliance.PDF_1_7);
        Assert.Contains("0 1 0 RG\n", one[0]);
        Assert.Empty(Forms(one[1]));
    }

    [Fact]
    public void AFadingGradientOnTheStrokeOfATextHasAMaskOfItsOwn() {
        string pdf = MaskPDF("<linearGradient id=\"g\">" + FADE + "</linearGradient>"
                + "<text x=\"10\" y=\"50\" font-size=\"20\" fill=\"none\" stroke=\"url(#g)\">Text</text>",
                Compliance.PDF_1_7)[1];
        Assert.Equal(4, Forms(pdf).Count);
        Assert.Equal(1, Count(pdf, "/S /Alpha"));
        Assert.Equal(1, Count(pdf, "/S /Luminosity"));
    }

    [Fact]
    public void APageThatWasReadGetsTheFormsAndWhatTheyDrawWith() {
        string svg = "<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + FADE + "</linearGradient>"
                + "<mask id=\"m\"><text x=\"5\" y=\"50\" font-size=\"30\" fill=\"url(#g)\">Mask</text></mask>"
                + "<g mask=\"url(#m)\"><rect width=\"100\" height=\"100\" fill=\"url(#g)\"/>"
                + "<path d=\"M10 10 L90 40\" stroke=\"url(#g)\"/></g></svg>";
        foreach (bool merge in new bool[] {false, true}) {
            List<PDFobj> objects = TestSupport.Read(PDFTest.PdfWithObjects(new string[] {
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /XObject << /Fm7 5 0 R >> >> >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
                "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Length 0 >>\nstream\n\nendstream",
            }));
            MemoryStream stream = new MemoryStream();
            PDF pdf = new PDF(stream);
            SVGImage image = Parse(svg);
            List<PDFobj> pages = pdf.GetPageObjects(objects);
            for (int i = 0; i < pages.Count; i++) {
                Page page = new Page(pdf, pages[i]);
                if (i == 0) {
                    Font font = new Font(objects, TestSupport.Open("tests/fonts/IBMPlexSans-Regular.ttf"));
                    pages[i].AddResource(font, objects);
                    image.SetFont(font);
                } else {
                    image.SetFont(pages[i].AddResource(CoreFont.HELVETICA, objects));
                }
                image.DrawOn(page);
                image.DrawOn(page);
                page.Complete(objects);
            }
            if (merge) {
                pdf.Merge(objects);
            } else {
                pdf.AddObjects(objects);
            }
            pdf.Complete();
            objects = TestSupport.Read(stream.ToArray());
            // Every reference of a form is to an object that is there, and every
            // name its content uses is in its resources
            int forms = 0;
            foreach (PDFobj obj in objects) {
                if (!obj.dict.Contains("/Form")) {
                    continue;
                }
                forms++;
                for (int i = 0; i < obj.dict.Count; i++) {
                    if (obj.dict[i] == "R") {
                        int n = int.Parse(obj.dict[i - 2], CultureInfo.InvariantCulture);
                        Assert.True(n >= 1 && n <= objects.Count && objects[n - 1].dict.Count > 0,
                                "merge " + merge + ": " + n + " is not an object");
                    }
                }
                foreach (string name in TestSupport.Latin1(obj.GetData()).Split(
                        default(char[]), StringSplitOptions.RemoveEmptyEntries)) {
                    Assert.True(!name.StartsWith("/", StringComparison.Ordinal) || name == "/Pattern"
                            || obj.dict.Contains(name),
                            "merge " + merge + ": no " + name + " in " + string.Join(" ", obj.dict));
                }
            }
            Assert.True(forms >= 10, "merge " + merge + ": " + forms + " forms");
        }
    }

    [Fact]
    public void MasksWithinMasksAreLimited() {
        // Each mask draws the next one ten times
        StringBuilder svg = new StringBuilder("<svg width=\"10\" height=\"10\">");
        for (int i = 0; i < 12; i++) {
            svg.Append("<mask id=\"m" + i.ToString(CultureInfo.InvariantCulture) + "\">");
            for (int j = 0; j < 10; j++) {
                svg.Append("<rect width=\"9\" height=\"9\" fill=\"white\" mask=\"url(#m"
                        + (i + 1).ToString(CultureInfo.InvariantCulture) + ")\"/>");
            }
            svg.Append("</mask>");
        }
        svg.Append("<rect width=\"9\" height=\"9\" mask=\"url(#m0)\"/></svg>");
        Assert.Throws<ArgumentException>(() => Parse(svg.ToString()));
    }

    [Fact]
    public void TheMiterLimitOfAMaskedStrokeIsWritten() {
        string svg = "<mask id=\"m\"><rect width=\"60\" height=\"60\" fill=\"white\"/></mask>"
                + "<path d=\"M10 10 L40 10 L10 20\" fill=\"none\" stroke=\"red\" mask=\"url(#m)\"/>";
        Assert.Contains("q\n4 M\n", MaskPDF(svg, Compliance.PDF_A_1B)[0]);
        string[] drawn = MaskPDF(svg, Compliance.PDF_1_7);
        Assert.DoesNotContain(" M\n", drawn[0]);
        Assert.Contains("4 M\n", Forms(drawn[1])[1]);
    }

    [Fact]
    public void TheTextsOfAnImageShareTheBudgetOfItsGradients() {
        // About 430 copies a text, 60 texts: 26,000 with no budget
        StringBuilder svg = new StringBuilder("<linearGradient id=\"g\" gradientUnits=\"userSpaceOnUse\" x2=\"1\""
                + " spreadMethod=\"reflect\">" + STOPS + "</linearGradient>");
        for (int i = 0; i < 60; i++) {
            svg.Append("<text x=\"" + (400 + i).ToString(CultureInfo.InvariantCulture)
                    + "\" y=\"50\" fill=\"url(#g)\">a</text>");
        }
        string pdf = MaskPDF(svg.ToString(), Compliance.PDF_1_7)[1];
        int pieces = pdf.Split(new string[] {"/FunctionType 2 "}, StringSplitOptions.None).Length - 1;
        Assert.InRange(pieces, 5000, 12000);
    }
}
}
