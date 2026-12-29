/*
 * SVGPixelsTest.cs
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
/// The filters of the SVG images that are drawn as pixels.
/// </summary>
[Collection("Timing")]
public class SVGPixelsTest {
    private const string SRGB = " color-interpolation-filters='sRGB'";
    // Steps that change nothing, and are drawn as pixels
    private const string SAME = "<feConvolveMatrix kernelMatrix='0 0 0 0 1 0 0 0 0'/>";
    private const string BOX = "<rect x='50' y='50' width='60' height='40' ";

    private static readonly int[] NONE = {0, 0, 0, 0};
    private static readonly int[] RED = {255, 0, 0, 255};
    private static readonly int[] GREEN = {0, 128, 0, 255};
    private static readonly int[] BLUE = {0, 0, 255, 255};
    private static readonly int[] LIME = {0, 255, 0, 255};

    private static string Repeat(string text, int count) {
        return new StringBuilder(text.Length*count).Insert(0, text, count).ToString();
    }

    // Returns the picture that the filter of the element draws, or fails when
    // it draws none.
    private static SVGPicture Picture(string svg) {
        SVGPicture picture = Assert.Single(SVGFilterTest.Parts(svg)).picture;
        Assert.NotNull(picture);
        return picture;
    }

    // The red, green, blue and alpha of the picture at the point.
    private static int[] PixelAt(SVGPicture picture, double x, double y) {
        int[] color;
        int alpha = SVGFilterTest.AlphaAt(picture, x, y, out color);
        return new int[] {color[0], color[1], color[2], alpha};
    }

    private static void PixelIs(string name, int[] got, int[] want) {
        if (got[3] == 0 && want[3] == 0) {
            return;
        }
        for (int k = 0; k < 4; k++) {
            Assert.True(Math.Abs(got[k] - want[k]) <= 3,
                    name + ": " + string.Join(" ", got) + ", not " + string.Join(" ", want));
        }
    }

    [Fact]
    public void TheStepsOfAFilter() {
        const string flood = "<feFlood flood-color='blue' x='60' y='60' ";
        const string tile = flood + "width='4' height='4'/><feOffset x='60' y='60' width='10' height='10'/><feTile/>";
        const string table = "<feComponentTransfer><feFuncA type='table' tableValues='1 0.5'/></feComponentTransfer>";
        const string spot = "<feDiffuseLighting><feSpotLight x='80' y='70' z='50' pointsAtX='80' pointsAtY='70' "
                + "limitingConeAngle='10'/></feDiffuseLighting>";
        const string moved = "<feFlood flood-color='red' result='a'/><feDisplacementMap in='SourceGraphic' in2='a' "
                + "scale='20' xChannelSelector='R' yChannelSelector='A'/>";
        foreach ((string steps, double x, double y, int[] want) in new[] {
            // A flood in its subregion, given in the units of the filter
            (flood + "width='10' height='10'/>", 65.0, 65.0, BLUE),
            (flood + "width='10' height='10'/>", 75.0, 65.0, NONE),
            (flood + "width='0' height='10'/><feMerge><feMergeNode/><feMergeNode in='SourceGraphic'/></feMerge>",
                    65.0, 65.0, new int[] {255, 128, 0, 255}),
            // The tile repeats what is in the subregion of its input
            (tile, 82.0, 82.0, BLUE),
            (tile, 87.0, 87.0, NONE),
            // The luminance of the color becomes the alpha
            ("<feColorMatrix type='luminanceToAlpha'/>", 80.0, 70.0, new int[] {0, 0, 0, 146}),
            (table, 80.0, 70.0, new int[] {255, 128, 0, 128}),
            (table, 47.0, 70.0, new int[] {0, 0, 0, 255}),
            // The light of a flat surface is that of its angle
            ("<feDiffuseLighting lighting-color='white'><feDistantLight elevation='30'/></feDiffuseLighting>",
                    80.0, 70.0, new int[] {128, 128, 128, 255}),
            ("<feSpecularLighting lighting-color='lime'><feDistantLight elevation='90'/></feSpecularLighting>",
                    80.0, 70.0, LIME),
            (spot, 80.0, 70.0, new int[] {255, 255, 255, 255}),
            (spot, 100.0, 70.0, new int[] {0, 0, 0, 255}),
            // The kernel moves the element by its one number
            ("<feConvolveMatrix order='3' kernelMatrix='0 0 0 0 0 1 0 0 0'/>", 110.4, 70.0,
                    new int[] {255, 128, 0, 255}),
            ("<feConvolveMatrix order='1' kernelMatrix='1' divisor='2' preserveAlpha='true'/>", 80.0, 70.0,
                    new int[] {128, 64, 0, 255}),
            // A displacement by a color that is the same everywhere is an offset
            (moved, 47.0, 47.0, new int[] {255, 128, 0, 255}),
            (moved, 105.0, 85.0, NONE),
            ("<feFlood flood-color='blue' result='a'/><feComposite in='SourceGraphic' in2='a' operator='lighter'/>",
                    80.0, 70.0, new int[] {255, 128, 255, 255}),
        }) {
            SVGPicture picture = Picture("<filter id='f'" + SRGB + ">" + steps + "</filter>" + BOX
                    + "fill='#ff8000' filter='url(#f)'/>");
            PixelIs(steps, PixelAt(picture, x, y), want);
        }
    }

    [Fact]
    public void AFilterInLinearRGB() {
        SVGPicture picture = Picture("<filter id='f'><feFlood flood-color='white' flood-opacity='.5'/>"
                + "<feBlend in2='SourceGraphic'/></filter>" + BOX + "fill='black' filter='url(#f)'/>");
        PixelIs("white over black", PixelAt(picture, 80, 70), new int[] {188, 188, 188, 255});
    }

    [Fact]
    public void AnFeImage() {
        const string rect = BOX + "filter='url(#f)'/>";
        SVGPicture picture = Picture("<defs><circle id='c' cx='10' cy='10' r='5' fill='red'/></defs><filter id='f'>"
                + "<feImage href='#c' x='60' y='60'/></filter>" + rect);
        PixelIs("element", PixelAt(picture, 70, 70), RED);
        PixelIs("beside", PixelAt(picture, 63, 63), NONE);
        // One that names the element that has the filter does not end in a circle
        SVGFilterTest.FilterPDF("<filter id='f'><feImage href='#r'/></filter><g id='r'>" + rect + "</g>",
                Compliance.PDF_1_7);
    }

    private static SVGPicture Noise(string attributes) {
        return Picture("<filter id='f' x='0' y='0' width='1' height='1'" + SRGB + "><feTurbulence "
                + "baseFrequency='.05' type='fractalNoise'" + attributes + "/></filter>" + BOX + "filter='url(#f)'/>");
    }

    [Fact]
    public void Turbulence() {
        SVGPicture picture = Noise("");
        SVGPicture again = Noise("");
        SVGPicture other = Noise(" seed='4'");
        bool same = true;
        for (double x = 52.0; x < 108.0; x += 7.0) {
            int[] pixel = PixelAt(picture, x, 63);
            Assert.Equal(pixel, PixelAt(again, x, 63));
            same = same && string.Join(" ", pixel) == string.Join(" ", PixelAt(other, x, 63));
        }
        Assert.False(same, "the seed changes nothing");
        // The points of the lattice are 0, which a fractalNoise takes to the middle
        PixelIs("lattice", PixelAt(picture, 60.0, 60.0), new int[] {128, 128, 128, 128});
    }

    [Fact]
    public void TurbulenceIsStitched() {
        Assert.Equal(0.03, SVGTurbulence.Fitted(0.03, 100.0));
        Assert.Equal(0.03, SVGTurbulence.Fitted(0.034, 100.0), 12);
        Assert.Equal(0.01, SVGTurbulence.Fitted(0.001, 100.0), 12);
    }

    [Fact]
    public void APatternInAFilter() {
        SVGPicture picture = Picture("<pattern id='p' width='20' height='20' patternUnits='userSpaceOnUse'>"
                + "<rect width='10' height='20' fill='red'/></pattern><filter id='f'>"
                + "<feConvolveMatrix order='1' kernelMatrix='1'/></filter>"
                + "<rect x='40' y='40' width='80' height='40' fill='url(#p)' filter='url(#f)'/>");
        PixelIs("stripe", PixelAt(picture, 65, 60), RED);
        PixelIs("between", PixelAt(picture, 75, 60), NONE);
    }

    [Fact]
    public void FiltersInAList() {
        SVGPicture picture = Picture("<filter id='a' x='0' y='0' width='1' height='1'><feFlood flood-color='red'/>"
                + "</filter><filter id='b' x='0' y='0' width='.5' height='1'><feOffset/></filter>" + BOX
                + "filter='url(#a) url(#none) url(#b) opacity(.5)'/>");
        PixelIs("in both", PixelAt(picture, 60, 70), new int[] {255, 0, 0, 128});
        PixelIs("in one", PixelAt(picture, 100, 70), NONE);
        // A function that is an error undoes all of them
        string content = SVGFilterTest.FilterPDF(BOX + "fill='red' filter='opacity(.5) none(1)'/>",
                Compliance.PDF_1_7)[0];
        Assert.Contains("1 0 0 rg\n", content);
        Assert.DoesNotContain(" gs\n", content);
    }

    [Fact]
    public void AFilterThatDrawsNothingHidesTheElement() {
        foreach (string filter in new string[] {
            "<filter id='f'/>", "<filter id='f' width='0'><feOffset/></filter>",
            "<filter id='f'><feOffset/><feTurbulence numOctaves='0'/></filter>",
            "<filter id='f'><feDiffuseLighting/></filter>",
            "<filter id='f'><feConvolveMatrix order='3' kernelMatrix='1 1 1 1 1 1 1 1'/></filter>",
        }) {
            string content = SVGFilterTest.FilterPDF(filter + BOX + "fill='red' filter='url(#f)'/>",
                    Compliance.PDF_1_7)[0];
            Assert.False(content.Contains(" rg\n") || content.Contains(" Do\n"), filter + ": " + content);
        }
    }

    [Fact]
    public void AFilterFillsARegionWithNothingInIt() {
        foreach (string element in new string[] {
            "<g filter='url(#f)'/>", "<rect x='5' y='5' width='9' height='9' fill='none' filter='url(#f)'/>",
        }) {
            SVGPicture picture = Picture("<filter id='f' filterUnits='userSpaceOnUse' x='20' y='20' width='30' "
                    + "height='30'><feFlood flood-color='lime'/></filter>" + element);
            PixelIs(element, PixelAt(picture, 30, 30), LIME);
        }
    }

    [Fact]
    public void AFilterInPDFA1DrawsWhatIsSharp() {
        foreach ((string steps, string want) in new[] {
            ("<feOffset dx='10'/>", "1 0 0 rg\n"),
            ("<feOffset dx='10' in='SourceAlpha'/>", "0 0 0 rg\n"),
            ("<feGaussianBlur stdDeviation='3'/>", "1 0 0 rg\n"),
            ("<feTurbulence baseFrequency='.1'/>", "1 0 0 rg\n"),
            ("<feDropShadow stdDeviation='3' dx='9'/>", "1 0 0 rg\n"),
        }) {
            string content = SVGFilterTest.FilterPDF("<filter id='f'>" + steps + "</filter>" + BOX
                    + "fill='red' filter='url(#f)'/>", Compliance.PDF_A_1B)[0];
            Assert.True(content.Contains(want) || content.Contains(want.Replace("0 0 0", "0.0 0.0 0.0")),
                    steps + ": " + content);
            Assert.DoesNotContain(" Do\n", content);
        }
    }

    private static void PixelsAre(string name, string svg, params (double x, double y, int[] want)[] pixels) {
        SVGPicture picture = Picture(svg);
        foreach ((double x, double y, int[] want) in pixels) {
            PixelIs(name, PixelAt(picture, x, y), want);
        }
    }

    [Fact]
    public void WhatAFilterDraws() {
        const string start = "<filter id='f'" + SRGB + ">";
        const string pixels = start + SAME + "</filter>";
        const string filtered = "filter='url(#f)'/>";
        PixelsAre("a blend mode", pixels + "<g filter='url(#f)'>" + BOX + "fill='red'/><rect x='50' y='50' width='30' "
                + "height='40' fill='blue' style='mix-blend-mode:screen'/></g>",
                (60, 70, new int[] {255, 0, 255, 255}), (100, 70, RED));
        PixelsAre("an uneven pen", pixels + "<g filter='url(#f)'><path transform='scale(4 1)' d='M10 80H30V20' "
                + "fill='none' stroke='red' stroke-width='4'/></g>",
                (113, 60, RED), (127, 60, RED), (60, 81, RED), (60, 84, NONE));
        PixelsAre("two stops at the start", pixels + "<linearGradient id='g' x1='.5'><stop stop-color='blue'/>"
                + "<stop stop-color='red'/><stop offset='1' stop-color='red'/></linearGradient>" + BOX
                + "fill='url(#g)' " + filtered, (60, 70, BLUE), (100, 70, RED));
        PixelsAre("a dash of no length", pixels + "<path d='M60 70H140V71' fill='none' stroke='red' "
                + "stroke-width='10' stroke-linecap='round' stroke-dasharray='0 20' " + filtered,
                (60, 70, RED), (70, 70, NONE), (80, 70, RED));
        PixelsAre("a large cell of a pattern", pixels + "<pattern id='p' width='9000' height='9000' "
                + "patternUnits='userSpaceOnUse'><rect x='60' y='60' width='1' height='20' fill='red'/></pattern>"
                + BOX + "fill='url(#p)' " + filtered, (60.5, 70, RED), (61.5, 70, NONE), (59.5, 70, NONE));
        PixelsAre("more than 16 inputs", start + "<feFlood flood-color='lime' result='g'/><feMerge>"
                + Repeat("<feMergeNode in='SourceGraphic'/>", 18) + "<feMergeNode in='g'/></feMerge></filter>" + BOX
                + "fill='red' " + filtered, (70, 70, LIME));
        PixelsAre("BackgroundImage after a step", start + "<feFlood flood-color='lime'/><feOffset dx='0' "
                + "in='BackgroundImage'/>" + SAME + "</filter>" + BOX + "fill='red' " + filtered, (70, 70, LIME));
        PixelsAre("the box of a step without a width", start + "<feFlood x='60' y='60' width='20' height='10' "
                + "flood-color='lime'/><feOffset dx='0' x='65'/></filter>" + BOX + filtered,
                (70, 65, LIME), (62, 65, NONE), (70, 75, NONE));
        PixelsAre("an SVG file", "<filter id='f' primitiveUnits='userSpaceOnUse' x='0' y='0' width='1' height='1'"
                + SRGB + "><feImage preserveAspectRatio='none' href='data:image/svg+xml,%3Csvg "
                + "xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"%3E%3Crect width=\"5\" height=\"10\" "
                + "fill=\"lime\"/%3E%3C/svg%3E'/></filter>" + BOX + filtered, (60, 70, LIME), (100, 70, NONE));
        // A filter in a filter that draws outside its shapes
        SVGFilterTest.Parts(pixels + "<filter id='i' x='-1' y='-1' width='3' height='3'" + SRGB
                + "><feOffset dx='50'/></filter><g filter='url(#f)'><g filter='url(#f)'><rect x='50' y='50' "
                + "width='40' height='40' fill='red' filter='url(#i)'/></g></g>");
        PixelsAre("the parts of a region outside it", "<filter id='f' filterUnits='userSpaceOnUse' x='70' y='60' "
                + "width='40' height='20'" + SRGB + "><feGaussianBlur stdDeviation='4'/>" + SAME
                + "</filter><rect x='40' y='30' width='100' height='80' fill='green' " + filtered,
                (71, 61, GREEN), (109, 79, GREEN));
        PixelsAre("a filter in a turned group", "<filter id='f' x='-3' y='-3' width='7' height='7'" + SRGB + ">"
                + SAME + "</filter><filter id='i' x='-1' y='-1' width='3' height='3'" + SRGB + "><feMorphology "
                + "operator='dilate' radius='20 0'/></filter><g filter='url(#f)'><rect x='90' y='-100' width='20' "
                + "height='20' fill='red' transform='rotate(90)' filter='url(#i)'/></g>",
                (90, 75, RED), (90, 125, RED), (75, 100, NONE));
        PixelsAre("no units of a filter in a list", "<filter id='f' x='0' y='0' width='1' height='1' "
                + "primitiveUnits='objectBoundingBox'" + SRGB + "><feFlood flood-color='lime' x='0' y='0' width='.5' "
                + "height='1'/></filter>" + BOX + filtered, (60, 70, LIME), (100, 70, NONE));
    }

    [Fact]
    public void DashesTooShortToBeSeenAreALineInEachSubpath() {
        SVGRaster raster = new SVGRaster(null, 100, 100, SVGState.IDENTITY, 1.0);
        SVGRaster.Pen pen = new SVGRaster.Pen();
        pen.width = 1.0;
        pen.dashes = new double[] {0.1, 0.1};
        for (int i = 0; i < 5; i++) {
            SVGRaster.Flattened line = new SVGRaster.Flattened(new SVGRaster.Dot(0.0, 5.0));
            line.Add(new SVGRaster.Dot(50.0, 5.0), true);
            Assert.Single(raster.Dashed(pen, line));
        }
    }

    [Fact]
    public void LayersAreMixedAsOne() {
        const string shadow = "<filter id='f'><feDropShadow stdDeviation='0'/></filter>";
        // Blurred layers
        Picture("<filter id='f'" + SRGB + "><feMerge><feMergeNode in='SourceGraphic'/><feMergeNode "
                + "in='SourceGraphic'/></feMerge><feGaussianBlur stdDeviation='5'/></filter>" + BOX
                + "filter='url(#f)'/>");
        // A see-through element over its shadow
        Picture(shadow + BOX + "fill-opacity='.5' filter='url(#f)'/>");
        // And an opaque one
        List<SVGFilterPart> parts = SVGFilterTest.Parts(shadow + BOX + "filter='url(#f)'/>");
        Assert.Equal(2, parts.Count);
        Assert.Null(parts[0].picture);
    }

    [Fact]
    public void FiltersThatAreTooMuch() {
        StringBuilder clips = new StringBuilder();
        StringBuilder open = new StringBuilder();
        for (int i = 0; i < 15; i++) {
            clips.Append("<clipPath id='c" + i + "'><path d='M0 0h200v" + (140 + i) + "H0z'/></clipPath>");
            open.Append("<g clip-path='url(#c" + i + ")'>");
        }
        const string small = "<rect width='9' height='9' filter='url(";
        foreach ((string name, string svg) in new[] {
            ("clip paths", "<filter id='o'>" + SAME + "</filter><filter id='i'>" + SAME + "</filter>" + clips
                    + "<g filter='url(#o)'>" + open + Repeat("<rect width='200' height='150' filter='url(#i)'/>", 60)
                    + Repeat("</g>", 16)),
            ("gammas", "<filter id='f'>" + Repeat("<feComponentTransfer><feFuncR type='gamma' exponent='2.1'/>"
                    + "</feComponentTransfer>", 60) + "</filter>" + Repeat(small + "#f)'/>", 100)),
            ("numbers that are none", "<filter id='f'><feConvolveMatrix kernelMatrix='1 1 1 1 1 1 1 1 1' "
                    + "divisor='1e-310'/></filter><filter id='g'><feSpecularLighting specularExponent='-1e6'>"
                    + "<feDistantLight/></feSpecularLighting></filter><filter id='h'><feTurbulence "
                    + "baseFrequency='1e6' numOctaves='9'/></filter>" + small + "#f)'/>" + small + "#g)'/>" + small
                    + "#h)'/>"),
        }) {
            SVGImage image = new SVGImage(new MemoryStream(Encoding.UTF8.GetBytes(
                    "<svg width='200' height='150'>" + svg + "</svg>")));
            Stopwatch watch = Stopwatch.StartNew();
            Exception e = Record.Exception(() => image.DrawOn(new Page(TestSupport.NewPDF(), Letter.PORTRAIT)));
            Assert.True(e == null || e.Message.Contains("too many to draw"), name + ": " + e);
            Assert.True(watch.Elapsed.TotalSeconds < 10, name + " took " + watch.Elapsed);
        }
    }
}
}   // End of PDFjet.NET namespace
