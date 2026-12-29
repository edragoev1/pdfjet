/*
 * SVGReviewTest.cs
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
/// The findings of the code review of the SVG images of 29 December 2026.
/// </summary>
public class SVGReviewTest {
    private const string RECT = "<rect width='40' height='30'/>";
    private const string SQUARE = "<rect x='20' y='20' width='10' height='10'/>";
    private const string STOPS = "<stop stop-color='red'/><stop offset='1' stop-color='blue'/>";
    private const string PAINTED = "<rect width='40' height='30' fill='url(#p)'/>";
    private const string BOX = "transform-box:fill-box;transform-origin:";

    private static SVGImage Parse(string svg) {
        return new SVGImage(new MemoryStream(Encoding.UTF8.GetBytes(svg)));
    }

    // The same is drawn for the first as for the second.
    private static void AreTheSame(string name, string first, string second) {
        string got = SVGImageTest.DrawAsItIs("<svg width='100' height='100'>" + first + "</svg>");
        string want = SVGImageTest.DrawAsItIs("<svg width='100' height='100'>" + second + "</svg>");
        Assert.True(got == want && got.Contains("\n"), name + ": " + got + "\nnot " + want);
    }

    // Each pair is drawn the same: what a browser draws for the first is plain in
    // the second.
    [Fact]
    public void TheSameIsDrawnForTheSame() {
        // A font is before the font-size that is after it
        AreTheSame("font", "<text y='50' style='font:10px serif;font-size:30px'>a</text>",
                "<text y='50' font-family='serif' font-size='30'>a</text>");
        AreTheSame("font last", "<text y='50' style='font-size:30px;font:10px serif'>a</text>",
                "<text y='50' font-family='serif' font-size='10'>a</text>");
        // A size that is no length leaves the attribute
        AreTheSame("calc", "<rect width='40' height='30' style='width:calc(1px + 2px);height:none'/>", RECT);
        AreTheSame("negative", "<rect width='40' height='30' style='width:-4px'/>", RECT);
        AreTheSame("auto", "<rect width='40' height='30' rx='5' style='rx:auto'/>", RECT);
        AreTheSame("auto width", RECT + "<rect width='40' height='30' style='width:auto'/>", RECT);
        AreTheSame("em", "<rect width='4' height='30' font-size='10' style='width:4em'/>", RECT);
        AreTheSame("negative x", "<rect x='4' width='40' height='30' style='x:-9px'/>",
                "<rect x='-9' width='40' height='30'/>");
        // An svg element in another has those of its attributes
        AreTheSame("nested", "<svg x='5' width='40' height='30' style='x:20px;width:9px'>" + RECT + "</svg>",
                "<svg x='5' width='40' height='30'>" + RECT + "</svg>");
        // What is not inherited is not taken from the element around it
        AreTheSame("unset", "<g opacity='.5'><rect width='40' height='30' style='opacity:unset'/></g>",
                "<g opacity='.5'>" + RECT + "</g>");
        AreTheSame("no variable", "<g opacity='.5'><rect width='40' height='30' style='opacity:var(--none)'/></g>",
                "<g opacity='.5'>" + RECT + "</g>");
        AreTheSame("inherit", "<g opacity='.5'><rect width='40' height='30' style='opacity:inherit'/></g>",
                "<g opacity='.5'><rect width='40' height='30' opacity='.5'/></g>");
        AreTheSame("unset fill", "<g fill='red'><rect width='40' height='30' fill='lime' style='fill:unset'/></g>",
                "<g fill='red'>" + RECT + "</g>");
    }

    [Fact]
    public void TheLengthsInTheFontSize() {
        AreTheSame("pattern", "<pattern id='p' font-size='10' width='2em' height='4ex' patternUnits='userSpaceOnUse'>"
                + "<circle r='9'/></pattern>" + PAINTED,
                "<pattern id='p' width='20' height='20' patternUnits='userSpaceOnUse'>"
                + "<circle r='9'/></pattern>" + PAINTED);
        AreTheSame("gradient", "<linearGradient id='p' font-size='10' x2='3em' gradientUnits='userSpaceOnUse'>"
                + STOPS + "</linearGradient>" + PAINTED,
                "<linearGradient id='p' x2='30' gradientUnits='userSpaceOnUse'>"
                + STOPS + "</linearGradient>" + PAINTED);
        const string path = "</marker><path d='M20 20H50' marker-end='url(#m)'/>";
        AreTheSame("marker", "<marker id='m' font-size='10' markerWidth='2em' markerHeight='1em' refX='.5em'>"
                + RECT + path, "<marker id='m' markerWidth='20' markerHeight='10' refX='5'>" + RECT + path);
    }

    [Fact]
    public void TheVariablesOfAStop() {
        AreTheSame("stop-opacity", "<g style='--o:.2'><linearGradient id='p'>"
                + "<stop stop-color='red' style='stop-opacity:var(--o)'/></linearGradient></g>" + PAINTED,
                "<linearGradient id='p'><stop stop-color='red' stop-opacity='.2'/></linearGradient>" + PAINTED);
    }

    // The fill-box of a group and a use is that of what is in it.
    [Fact]
    public void TheFillBoxOfAGroup() {
        const string content = SQUARE + "<g transform='translate(20 20)'>" + SQUARE + "</g></g>";
        AreTheSame("fill-box", "<g style='" + BOX + "center;transform:scale(2)'>" + content,
                "<g transform='translate(35 35) scale(2) translate(-35 -35)'>" + content);
        AreTheSame("fill-box use", "<defs><rect id='r' x='20' y='20' width='10' height='10'/></defs>"
                + "<use href='#r' x='10' style='" + BOX + "0 0;transform:scale(2)'/>",
                "<g transform='translate(30 20) scale(2)'><rect width='10' height='10'/></g>");
        const string symbol = "<symbol id='s' style='" + BOX + "0 0;transform:scale(2)'>" + SQUARE + "</symbol>";
        const string use = "<use href='#s' width='50' height='50'/>";
        AreTheSame("fill-box symbol", symbol + use, "<defs>" + symbol + "</defs>" + use);
        const string turned = " style='" + BOX + "center;transform:rotate(45deg)'><rect width='50%' height='10'/></g>";
        AreTheSame("fill-box in two viewports",
                "<g id='h'" + turned + "<svg width='40' height='40'><use href='#h'/></svg>",
                "<g id='h'" + turned + "<svg width='40' height='40'><g" + turned + "</svg>");
        AreTheSame("fill-box around", "<g style='" + BOX + "0 0;transform:scale(2)'>"
                + "<g style='" + BOX + "0 0;transform:scale(3)'>" + SQUARE + "</g></g>",
                "<g transform='translate(20 20) scale(6)'><rect width='10' height='10'/></g>");
    }

    [Theory]
    [InlineData("width='80' height='40' style='width:100%;height:auto'", 80f, 40f)]
    [InlineData("width='80' height='40' style='width:calc(1px);height:9vh'", 80f, 40f)]
    [InlineData("width='80' height='40' style='width:20px;height:2em;font-size:10px'", 20f, 20f)]
    [InlineData("width='2em' height='1ex'", 32f, 8f)]
    public void TheSizeOfTheRootInItsStyle(string attributes, float w, float h) {
        SVGImage image = Parse("<svg " + attributes + "><rect width='9' height='9'/></svg>");
        Assert.Equal(w, image.GetWidth());
        Assert.Equal(h, image.GetHeight());
    }

    // Returns the red, green, blue and alpha at the point of the picture that the
    // filter of the SVG draws.
    private static int[] PixelAt(string svg, double x, double y) {
        SVGPicture picture = Assert.Single(SVGFilterTest.Parts(svg)).picture;
        Assert.NotNull(picture);
        int[] color;
        int alpha = SVGFilterTest.AlphaAt(picture, x, y, out color);
        return new int[] {color[0], color[1], color[2], alpha};
    }

    private static void IsBlue(int[] pixel, int alpha) {
        int[] want = {0, 0, 255, alpha};
        for (int k = 0; k < 4; k++) {
            Assert.InRange(pixel[k], want[k] - 3, want[k] + 3);
        }
    }

    [Fact]
    public void TheRegionOfAFilterInTheFontSize() {
        const string rect = "<rect x='50' y='50' width='60' height='40' filter='url(#f)'/>";
        const string flood = "color-interpolation-filters='sRGB'><feFlood flood-color='blue' ";
        const string region = "x='6em' y='6em' width='2em' height='1em' ";
        foreach (string filter in new string[] {
                "<filter id='f' font-size='10' " + flood + region + "/></filter>",
                "<filter id='f' font-size='10' filterUnits='userSpaceOnUse' " + region + flood + "/><feTile/></filter>",
        }) {
            IsBlue(PixelAt(filter + rect, 75.0, 65.0), 255);
            Assert.Equal(0, PixelAt(filter + rect, 85.0, 65.0)[3]);
            Assert.Equal(0, PixelAt(filter + rect, 75.0, 75.0)[3]);
        }
    }

    [Fact]
    public void TheVariablesOfAFlood() {
        IsBlue(PixelAt("<g style='--o:.2'><filter id='f' color-interpolation-filters='sRGB'>"
                + "<feFlood flood-color='blue' style='flood-opacity:var(--o)'/><feTile/></filter></g>"
                + "<rect x='50' y='50' width='60' height='40' filter='url(#f)'/>", 75.0, 65.0), 51);
    }

    [Fact]
    public void TheBiasOfAConvolution() {
        // The bias is of what is there: none is added around the shape
        const string svg = "<filter id='f' color-interpolation-filters='sRGB'><feConvolveMatrix order='1' "
                + "kernelMatrix='0' divisor='1' bias='.5'/></filter>"
                + "<rect x='50' y='50' width='60' height='40' fill-opacity='.4' filter='url(#f)'/>";
        Assert.InRange(PixelAt(svg, 75.0, 65.0)[3], 48, 54);
        Assert.Equal(0, PixelAt(svg, 47.0, 47.0)[3]);
    }

    // Returns where the character after the tspan of the content is.
    private static double EndOf(string content, string attributes) {
        SVGImage image = Parse("<svg width='300' height='100'><text y='50' font-size='20'><tspan " + attributes + ">"
                + content + "</tspan><tspan>|</tspan></text></svg>");
        image.DrawOn(new Page(TestSupport.NewPDF(), Letter.PORTRAIT));
        List<SVGText.Run> runs = image.paths[0].text.runs;
        SVGText.Run last = runs[runs.Count - 1];
        return (last.letters != null && last.letters.Count > 0) ? last.letters[0].x : (double) last.px;
    }

    [Fact]
    public void ATextLengthAroundAnother() {
        const string inner = "<tspan textLength='30'>At</tspan>";
        foreach (string adjust in new string[] {"", " lengthAdjust='spacingAndGlyphs'"}) {
            foreach (string content in new string[] {
                    "AV" + inner + "o",
                    inner + "o",
                    "AV" + inner,
                    inner,
                    "A<tspan textLength='60'>V" + inner + "o</tspan>x",
                    "A<tspan>V</tspan>t",
            }) {
                // One thing has no space to spread
                double want = (adjust.Length == 0 && content == inner) ? 30.0 : 120.0;
                double got = EndOf(content, "textLength='120'" + adjust);
                Assert.True(Math.Abs(got - want) <= 0.02, content + adjust + ": " + got);
            }
        }
    }

    [Fact]
    public void TheClipOfAFilteredGroupInPDFA1() {
        string content = SVGMaskTest.MaskPDF("<clipPath id='c'><rect x='7' y='7' width='20' height='20'/></clipPath>"
                + "<filter id='f'><feOffset dx='3'/></filter><g clip-path='url(#c)' filter='url(#f)'>"
                + "<rect width='50' height='50'/><rect x='9' width='50' height='50' fill='red'/></g>",
                Compliance.PDF_A_1B)[0];
        Assert.Contains("7 785 m\n27 785 l\n", content);
    }

    [Fact]
    public void TheRootOfAFileInAnImage() {
        string content = SVGImageTest.DrawAsItIs("<svg width='100' height='100'><image width='50' height='50' "
                + "href=\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='100' height='100' "
                + "style='background:red;transform:scale(.5)'%3E%3Crect width='100' height='100' "
                + "fill='blue'/%3E%3C/svg%3E\"/></svg>");
        int background = content.IndexOf("1 0 0 rg\n", StringComparison.Ordinal);
        int shape = content.IndexOf("0 0 1 rg\n", StringComparison.Ordinal);
        Assert.True(background >= 0 && shape > background, content);
        Assert.Contains("12.5 779.5 m\n37.5 779.5 l\n", content.Substring(shape));
    }

    [Fact]
    public void APictureAddedToAFileIsNotInterpolated() {
        // The file may be a PDF/A, which does not allow it
        List<PDFobj> objects = TestSupport.Read(PDFTest.PdfWithObjects(new string[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
        }));
        PDF pdf = TestSupport.NewPDF();
        Page page = new Page(pdf, pdf.GetPageObjects(objects)[0]);
        Parse("<svg width='100' height='100'>" + SVGPatternTest.Picture("width='50' height='50'") + "</svg>")
                .DrawOn(page);
        page.Complete(objects);
        int pictures = 0;
        foreach (PDFobj obj in objects) {
            if (obj.dict.Contains("/Image")) {
                pictures++;
            }
            Assert.DoesNotContain("/Interpolate", obj.dict);
        }
        Assert.True(pictures > 0, "no picture");
    }

    [Fact]
    public void FillBoxesInEachOtherAreMeasuredOnce() {
        Parse(SVGImageTest.Nested("<g style='" + BOX + "center;transform:scale(.99)'>", "</g>",
                "<rect width='50' height='50'/>", 40));
    }

    [Fact]
    public void SinesAreSteady() {
        Assert.Equal(new double[] {0.0, 1.0, -1.0, 0.0, 0.0, 0.0}, SVGState.ParseTransform("rotate(90)", null));
        double[] flat = SVGState.ParseTransform("matrix(1 1.8 0 0 0 0) rotate(10)", null);
        Assert.Equal(0.98480775301221, flat[0]);
        Assert.Equal(-0.17364817766693, flat[2]);
    }
}
}   // End of PDFjet.NET namespace
