/*
 * SVGGradientTest.cs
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
public class SVGGradientTest {
    private static SVGImage Parse(string svg) {
        return new SVGImage(new MemoryStream(Encoding.UTF8.GetBytes(svg)));
    }

    // Draws the SVG at 0, 0 on a Letter page and returns the page's content
    // and the PDF, uncompressed.
    internal static string[] GradientPDF(string svg, Compliance compliance) {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.SetCompression(false);
        pdf.SetCompliance(compliance);
        pdf.SetTitle("Gradients");
        Page page = new Page(pdf, Letter.PORTRAIT);
        SVGImage image = Parse(svg);
        image.SetAltDescription("A gradient");
        image.SetLocation(0f, 0f);
        image.DrawOn(page);
        string content = TestSupport.Content(page);
        pdf.Complete();
        return new string[] {content, TestSupport.Latin1(stream.ToArray())};
    }

    internal const string STOPS =
            "<stop offset=\"0\" stop-color=\"#ff0000\"/><stop offset=\"1\" stop-color=\"#0000ff\"/>";

    internal static int Count(string text, string part) {
        int count = 0;
        for (int i = text.IndexOf(part, StringComparison.Ordinal); i >= 0;
                i = text.IndexOf(part, i + part.Length, StringComparison.Ordinal)) {
            count++;
        }
        return count;
    }

    [Fact]
    public void ALinearGradientIsAnAxialShadingInTheBoundingBox() {
        string[] drawn = GradientPDF("<svg width=\"200\" height=\"100\"><linearGradient id=\"g\">" + STOPS
                + "</linearGradient><rect x=\"20\" y=\"10\" width=\"100\" height=\"50\" fill=\"url(#g)\"/></svg>",
                Compliance.PDF_1_7);
        Assert.Contains("W\nn\n100 0 0 -50 20 782 cm\n/Sh1 sh\nQ\n", drawn[0]);
        string want = "/Shading <<\n/Sh1 << /ShadingType 2 /ColorSpace /DeviceRGB /Coords [ 0 0 1 0 ] /Domain [ 0 1 ] "
                + "/Function << /FunctionType 3 /Domain [ 0 1 ] /Functions [ << /FunctionType 2 /Domain [ 0 1 ] "
                + "/C0 [ 1 0 0 ] /C1 [ 0 0 1 ] /N 1 >> ] /Bounds [ ] /Encode [ 0 1 ] >> /Extend [ true true ] >>\n>>";
        Assert.Contains(want, drawn[1]);
    }

    [Fact]
    public void ARadialGradientIsARadialShadingFromItsFocalPoint() {
        string[] drawn = GradientPDF("<svg width=\"200\" height=\"200\"><radialGradient id=\"g\" fx=\"0.25\">" + STOPS
                + "</radialGradient><circle cx=\"100\" cy=\"100\" r=\"80\" fill=\"url(#g)\"/></svg>",
                Compliance.PDF_1_7);
        Assert.Contains("/ShadingType 3 /ColorSpace /DeviceRGB /Coords [ 0.25 0.5 0 0.5 0.5 0.5 ]", drawn[1]);
    }

    [Fact]
    public void StopsOfOneOffsetMakeAHardEdgeAndOffsetsDoNotGoBack() {
        string[] drawn = GradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                + "<stop offset=\"20%\" stop-color=\"#ff0000\"/><stop offset=\"0.5\" stop-color=\"#00ff00\"/>"
                + "<stop offset=\"0.3\" stop-color=\"#0000ff\"/><stop offset=\"1\" stop-color=\"#000000\"/>"
                + "</linearGradient><rect width=\"100\" height=\"100\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7);
        // Red to 0.2, red to green, then blue from 0.5 (its 0.3 is the 0.5 before
        // it) to black: four stops, a fifth at 0, and the empty piece left out
        Assert.Contains("/Bounds [ 0.2 0.5 ] /Encode [ 0 1 0 1 0 1 ]", drawn[1]);
        Assert.Contains("/C0 [ 0 0 1 ] /C1 [ 0 0 0 ]", drawn[1]);
    }

    [Fact]
    public void UserSpaceUnitsAndTheGradientTransformArePlaced() {
        string[] drawn = GradientPDF("<svg width=\"200\" height=\"200\"><linearGradient id=\"g\""
                + " gradientUnits=\"userSpaceOnUse\" x1=\"50\" x2=\"150\" gradientTransform=\"translate(0 10)\">"
                + STOPS + "</linearGradient><g transform=\"scale(2)\">"
                + "<rect width=\"50\" height=\"50\" fill=\"url(#g)\"/></g></svg>",
                Compliance.PDF_1_7);
        Assert.Contains("2 0 0 -2 0 772 cm\n", drawn[0]);
        Assert.Contains("/Coords [ 50 0 150 0 ]", drawn[1]);
    }

    [Fact]
    public void AReflectedGradientRunsBackAndForthOverTheShape() {
        string[] drawn = GradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\" x1=\"0\" x2=\"0.5\""
                + " spreadMethod=\"reflect\">" + STOPS
                + "</linearGradient><rect width=\"100\" height=\"100\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7);
        // Two copies over the shape, the second backwards: blue to red
        Assert.Contains("/Coords [ 0 0 1 0 ] /Domain [ 0 2 ]", drawn[1]);
        Assert.Contains("/C0 [ 1 0 0 ] /C1 [ 0 0 1 ] /N 1 >> << /FunctionType 2 /Domain [ 0 1 ] "
                + "/C0 [ 0 0 1 ] /C1 [ 1 0 0 ]", drawn[1]);
        Assert.Contains("/Bounds [ 1 ]", drawn[1]);
    }

    [Fact]
    public void AGradientThatWouldRepeatTooOftenIsPadded() {
        string[] drawn = GradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\" x2=\"0.0001\""
                + " spreadMethod=\"repeat\">" + STOPS
                + "</linearGradient><rect width=\"100\" height=\"100\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7);
        Assert.Contains("/Domain [ 0 1 ] /Function", drawn[1]);
    }

    [Fact]
    public void AGradientOfOneColorIsAFillOfThatColor() {
        string[] drawn = GradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                + "<stop offset=\"0\" stop-color=\"#00ff00\"/><stop offset=\"1\" stop-color=\"lime\"/>"
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7);
        Assert.DoesNotContain(" sh\n", drawn[0]);
        Assert.StartsWith("0 1 0 rg\n", drawn[0]);
    }

    [Fact]
    public void StopsOfOneOpacityDrawTheFillAtIt() {
        string[] drawn = GradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                + "<stop offset=\"0\" stop-color=\"red\" stop-opacity=\"0.5\"/>"
                + "<stop offset=\"1\" stop-color=\"rgba(0,0,255,0.5)\"/>"
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7);
        Assert.Contains(" gs\n", drawn[0]);
        Assert.Contains("/ca 0.5", drawn[1]);
    }

    [Fact]
    public void OneShadingIsWrittenForTheShapesItFillsAlike() {
        string[] drawn = GradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + STOPS
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/>"
                + "<rect x=\"50\" width=\"30\" height=\"20\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7);
        Assert.Equal(2, Count(drawn[0], "/Sh1 sh\n"));
        Assert.Equal(1, Count(drawn[1], "/ShadingType"));
    }

    [Fact]
    public void TheShadingIsTheSameInPDFA1() {
        string[] drawn = GradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + STOPS
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>", Compliance.PDF_A_1B);
        Assert.Contains("/ShadingType 2", drawn[1]);
    }

    [Fact]
    public void APageThatWasReadGetsTheShadingInItsOwnResources() {
        List<PDFobj> objects = TestSupport.Read(PDFTest.PdfWithObjects(new string[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
        }));
        PDF pdf = TestSupport.NewPDF();
        Page page = new Page(pdf, pdf.GetPageObjects(objects)[0]);
        SVGImage image = Parse("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + STOPS
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>");
        image.SetLocation(0f, 0f);
        image.DrawOn(page);
        page.Complete(objects);
        string dict = string.Join(" ", pdf.GetPageObjects(objects)[0].dict);
        Assert.Contains("/Shading << /Sh1 << /ShadingType 2", dict);
    }

    [Fact]
    public void TheBoundingBoxOfACurveIsItsReachNotItsControlPoints() {
        PathOp move = new PathOp('M', 0f, 0f);
        PathOp curve = new PathOp('C', 100f, 0f);
        curve.x1 = 0f;
        curve.y1 = 100f;
        curve.x2 = 100f;
        curve.y2 = 100f;
        double x0;
        double y0;
        double x1;
        double y1;
        bool ok = SVGGradient.Bounds(new List<PathOp> {move, curve}, out x0, out y0, out x1, out y1);
        Assert.True(ok && x0 == 0.0 && y0 == 0.0 && x1 == 100.0 && y1 == 75.0, x0 + " " + y0 + " " + x1 + " " + y1);
    }

    internal const string FADE = "<stop offset=\"0\" stop-color=\"#ff0000\"/>"
            + "<stop offset=\"1\" stop-color=\"#0000ff\" stop-opacity=\"0\"/>";

    [Fact]
    public void StopsOfDifferentOpacitiesFadeTheFillThroughASoftMask() {
        string[] drawn = GradientPDF("<svg width=\"200\" height=\"100\"><linearGradient id=\"g\">" + FADE
                + "</linearGradient><rect x=\"20\" y=\"10\" width=\"100\" height=\"50\" fill=\"url(#g)\"/></svg>",
                Compliance.PDF_1_7);
        Assert.StartsWith("q\n/SM", drawn[0]);
        Assert.Contains(" gs\n20 782 m\n", drawn[0]);
        Assert.Contains("W\nn\n100 0 0 -50 20 782 cm\n/Sh1 sh\nQ\n", drawn[0]);
        Assert.DoesNotContain("/ca", drawn[1]);
        foreach (string want in new string[] {
            "/BBox [20 732 120 782]\n/Group << /S /Transparency /CS /DeviceGray >>\n"
                    + "/Resources << /Shading << /Sh1 << /ShadingType 2 /ColorSpace /DeviceGray /Coords [ 0 0 1 0 ] ",
            "/C0 [ 1 ] /C1 [ 0 ] /N 1 >> ] /Bounds [ ] /Encode [ 0 1 ] >> /Extend [ true true ] >> >> >>\n"
                    + "/Length 30\n>>\nstream\n100 0 0 -50 20 782 cm\n/Sh1 sh\n\nendstream\n",
            "<< /Type /ExtGState /SMask << /Type /Mask /S /Luminosity /G ",
            "/C0 [ 1 0 0 ] /C1 [ 0 0 1 ] /N 1",
        }) {
            Assert.Contains(want, drawn[1]);
        }
    }

    [Fact]
    public void OneColorOfDifferentOpacitiesIsAFade() {
        string[] drawn = GradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                + "<stop offset=\"0\" stop-color=\"#fff\" stop-opacity=\"0.8\"/>"
                + "<stop offset=\"0.6\" stop-color=\"#fff\" stop-opacity=\"0\"/>"
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7);
        Assert.Contains("/Sh1 sh\n", drawn[0]);
        Assert.Contains("/C0 [ 0.8 ] /C1 [ 0 ]", drawn[1]);
    }

    [Fact]
    public void OneSoftMaskIsWrittenForTheShapesItFadesAlike() {
        string[] drawn = GradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + FADE
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/>"
                + "<rect width=\"10\" height=\"10\" fill=\"url(#g)\"/>"
                + "<rect x=\"50\" width=\"30\" height=\"20\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7);
        Assert.Equal(3, Count(drawn[0], "/SM"));
        Assert.Equal(2, Count(drawn[1], "/Subtype /Form"));
        Assert.Equal(2, Count(drawn[1], "/SMask"));
    }

    [Fact]
    public void AFadeIsOpaqueInPDFA1() {
        string[] drawn = GradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + FADE
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>", Compliance.PDF_A_1B);
        Assert.DoesNotContain(" gs\n", drawn[0]);
        Assert.DoesNotContain("/SMask", drawn[1]);
        Assert.Contains("/ShadingType 2", drawn[1]);
    }

    [Fact]
    public void APageThatWasReadGetsTheSoftMaskInItsOwnResources() {
        List<PDFobj> objects = TestSupport.Read(PDFTest.PdfWithObjects(new string[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
        }));
        PDF pdf = TestSupport.NewPDF();
        Page page = new Page(pdf, pdf.GetPageObjects(objects)[0]);
        SVGImage image = Parse("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + FADE
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>");
        image.SetLocation(0f, 0f);
        image.DrawOn(page);
        page.Complete(objects);
        string dict = string.Join(" ", pdf.GetPageObjects(objects)[0].dict);
        Assert.Contains("/ExtGState << /SM", dict);
        Assert.Contains("/Shading << /Sh1 << /ShadingType 2", dict);
    }

    // Draws two shapes of a fade on the page of the PDF with the entries, and
    // adds the objects to a new PDF, merged or as they are: returns the PDF
    // written and the content drawn.
    private static byte[] FadeOnAReadPage(string entries, bool merge, out string content) {
        List<PDFobj> objects = TestSupport.Read(MergeTest.OnePagePDF(entries));
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Page page = new Page(pdf, pdf.GetPageObjects(objects)[0]);
        SVGImage image = Parse("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + FADE
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/>"
                + "<rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>");
        image.SetLocation(0f, 0f);
        image.DrawOn(page);
        content = TestSupport.Content(page);
        page.Complete(objects);
        if (merge) {
            pdf.Merge(objects);
        } else {
            pdf.AddObjects(objects);
        }
        pdf.Complete();
        return stream.ToArray();
    }

    // Returns how many of the objects have a soft mask.
    private static int Masks(List<PDFobj> objects) {
        int masks = 0;
        foreach (PDFobj obj in objects) {
            if (obj.dict.Contains("/SMask")) {
                masks++;
            }
        }
        return masks;
    }

    [Fact]
    public void AFadeOnAPageThatWasReadIsWrittenAfterTheObjectsOfThePDF() {
        // The mask was written when it was drawn, so the objects of the PDF
        // that was read, which keep their numbers, could no longer be added:
        // "object 1 is already taken".
        foreach (bool merge in new bool[] {false, true}) {
            string content;
            byte[] buf = FadeOnAReadPage("/Resources << >>", merge, out content);
            Assert.Equal(2, Count(content, "/SM1 gs\n"));
            List<string> state = MergeTest.Resource(buf, "/ExtGState", "/SM1");
            int i = state.IndexOf("/G");
            Assert.True(i != -1 && state.Contains("/Luminosity"), "/SM1 is " + string.Join(" ", state));
            List<PDFobj> objects = TestSupport.Read(buf);
            PDFobj group = objects[int.Parse(state[i + 1], CultureInfo.InvariantCulture) - 1];
            string dict = string.Join(" ", group.dict);
            Assert.Contains("/Subtype /Form", dict);
            Assert.Contains("/S /Transparency", dict);
            Assert.Equal("10 0 0 -10 0 792 cm\n/Sh1 sh\n", TestSupport.Latin1(group.GetData()));
            Assert.Equal(1, Masks(objects));
        }
    }

    [Fact]
    public void AFadeOnPagesThatWereReadIsAddedOnceForTheirObjects() {
        byte[] read = PDFTest.PdfWithObjects(new string[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
        });
        PDF pdf = TestSupport.NewPDF();
        // The second objects, read again, get objects of their own.
        for (int n = 0; n < 2; n++) {
            List<PDFobj> objects = TestSupport.Read(read);
            foreach (PDFobj pageObj in pdf.GetPageObjects(objects)) {
                Page page = new Page(pdf, pageObj);
                Parse("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + FADE
                        + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>")
                        .DrawOn(page);
                page.Complete(objects);
            }
            List<PDFobj> pages = pdf.GetPageObjects(objects);
            int i = pages[0].dict.IndexOf("/SM1");
            int j = pages[1].dict.IndexOf("/SM1");
            Assert.Equal(1, Masks(objects));
            Assert.True(i != -1 && j != -1 && pages[0].dict[i + 1] == pages[1].dict[j + 1],
                    string.Join(" ", pages[0].dict) + " and " + string.Join(" ", pages[1].dict));
        }
    }

    [Fact]
    public void TheShadingAndMaskOfAReadPageAreNotThoseItHas() {
        // A page that had /Sh1 and /SM1, as one that PDFjet drew a fade on, had
        // the new names taken: the fade drew the page's own shading.
        foreach (bool merge in new bool[] {false, true}) {
            string content;
            byte[] buf = FadeOnAReadPage("/Resources << /Shading << /Sh1 << /ShadingType 2 /ColorSpace "
                    + "/DeviceRGB /Coords [ 0 0 1 0 ] /Function << /FunctionType 2 /Domain [ 0 1 ] /C0 [ 0 0 0 ] "
                    + "/C1 [ 1 1 1 ] /N 1 >> >> >> /ExtGState << /SM2 << /ca 0.5 >> >> >>", merge, out content);
            Assert.Contains("/SM3 gs\n", content);
            Assert.Contains("/Sh3 sh\n", content);
            Assert.Contains("/Function", MergeTest.Resource(buf, "/Shading", "/Sh1"));
            Assert.Contains("/Extend", MergeTest.Resource(buf, "/Shading", "/Sh3"));
            Assert.Contains("/ca", MergeTest.Resource(buf, "/ExtGState", "/SM2"));
            Assert.Contains("/SMask", MergeTest.Resource(buf, "/ExtGState", "/SM3"));
        }
    }

    [Fact]
    public void AnImageOfManyCopiesDrawsTheGradientsPastItsBudgetPadded() {
        // 7 stops reflected 511 times, 4088 pieces a rect: 8 rects spend 32704
        StringBuilder svg = new StringBuilder();
        svg.Append("<svg width=\"200\" height=\"100\"><linearGradient id=\"g\" gradientUnits=\"userSpaceOnUse\""
                + " x2=\"0.2\" spreadMethod=\"reflect\">");
        for (int i = 0; i < 7; i++) {
            svg.Append("<stop offset=\"" + i.ToString(CultureInfo.InvariantCulture) + "e-1\" stop-color=\"#"
                    + (100000 + i*11111).ToString(CultureInfo.InvariantCulture) + "\"/>");
        }
        svg.Append("</linearGradient>");
        for (int i = 0; i < 10; i++) {
            svg.Append("<rect y=\"" + i.ToString(CultureInfo.InvariantCulture)
                    + "\" width=\"102.2\" height=\"1\" fill=\"url(#g)\"/>");
        }
        svg.Append("</svg>");
        string[] drawn = GradientPDF(svg.ToString(), Compliance.PDF_1_7);
        Assert.Equal(2, Count(drawn[1], "/Domain [ 0 511 ]"));
        Assert.Equal(2, Count(drawn[1], "/ShadingType 2"));
    }

    [Fact]
    public void AFillPastTheBudgetOfTheImageIsTheMeanColorOfItsStops() {
        // 256 stops, 257 pieces a fill: 255 fills spend 65535, and the rest are a color
        StringBuilder svg = new StringBuilder();
        svg.Append("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">");
        for (int i = 0; i < 256; i++) {
            string color = i%2 == 0 ? "#ffffff" : "#000000";
            svg.Append("<stop offset=\"" + i.ToString(CultureInfo.InvariantCulture) + "e-3\" stop-color=\""
                    + color + "\"/>");
        }
        svg.Append("</linearGradient>");
        for (int i = 0; i < 260; i++) {
            svg.Append("<rect width=\"10\" height=\"10\" fill=\"url(#g)\"/>");
        }
        svg.Append("</svg>");
        string content = GradientPDF(svg.ToString(), Compliance.PDF_1_7)[0];
        Assert.Equal(255, Count(content, "/Sh1 sh\n"));
        Assert.True(Count(content, " re\n") + Count(content, "f\n") > 0);
    }

    [Fact]
    public void AGradientOfPiecesThatAreNotANumberIsPadded() {
        // The inverse of the transform reaches -Infinity, and the t of the corners is NaN
        string[] drawn = GradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\""
                + " gradientUnits=\"userSpaceOnUse\" x2=\"0\" y2=\"1\" gradientTransform=\"matrix(1e-300 0 0 1 1e9 0)\""
                + " spreadMethod=\"reflect\">" + STOPS
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>",
                Compliance.PDF_1_7);
        Assert.Contains("0 0 0 -1 1000000000 792 cm\n/Sh1 sh\n", drawn[0]);
        Assert.Contains("/Coords [ 0 0 0 1 ] /Domain [ 0 1 ]", drawn[1]);
        Assert.Contains("/C0 [ 1 0 0 ] /C1 [ 0 0 1 ]", drawn[1]);
    }
}
}
