/*
 * SVGBlendTest.cs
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
/// The blend modes of the SVG images.
/// </summary>
[Collection("Timing")]
public class SVGBlendTest {
    private const string UNDER = "<rect width=\"50\" height=\"50\" fill=\"#e08020\"/>";
    private const string BLENDED = "<rect x=\"20\" width=\"50\" height=\"50\" fill=\"#3080c0\" "
            + "style=\"mix-blend-mode:multiply\"/>";

    private static SVGImage Parse(string svg) {
        return new SVGImage(new MemoryStream(Encoding.UTF8.GetBytes(svg)));
    }

    private static string Repeat(string text, int count) {
        return new StringBuilder(text.Length*count).Insert(0, text, count).ToString();
    }

    private static int Count(string text, string part) {
        return SVGGradientTest.Count(text, part);
    }

    // Returns what is drawn: a shape is s, a text t, a picture i, and a group
    // what is in it in parentheses, after ! when it is isolated, each after its
    // blend mode.
    private static string Tree(List<SVGPath> paths) {
        StringBuilder tree = new StringBuilder();
        foreach (SVGPath path in paths) {
            if (path.blend != null) {
                tree.Append(path.blend.Value.ToPDFName()).Append(':');
            }
            if (path.group != null) {
                tree.Append(path.isolated ? "!(" : "(").Append(Tree(path.group)).Append(')');
            } else if (path.text != null) {
                tree.Append('t');
            } else {
                tree.Append(path.picture != null ? 'i' : 's');
            }
        }
        return tree.ToString();
    }

    [Fact]
    public void AnElementIsBlendedUpToTheOneThatIsolatesIt() {
        const string defs = "<clipPath id=\"c\"><rect width=\"50\" height=\"50\"/></clipPath><mask id=\"m\">"
                + "<rect width=\"50\" height=\"50\" fill=\"#fff\"/></mask><filter id=\"f\"><feDropShadow/></filter>"
                + "<rect id=\"r\" width=\"50\" height=\"50\" style=\"mix-blend-mode:multiply\"/>";
        string[,] tests = {
            {UNDER, "s"},
            {UNDER + BLENDED, "!(sMultiply:s)"},
            {UNDER + "<g>" + BLENDED + "</g>", "!(sMultiply:s)"},
            {UNDER + "<g transform=\"rotate(5)\">" + BLENDED + "</g>", "!(sMultiply:s)"},
            {UNDER + "<svg width=\"50\" height=\"50\">" + BLENDED + "</svg>", "!(sMultiply:s)"},
            {UNDER + "<use href=\"#r\"/>", "!(sMultiply:s)"},
            {UNDER + "<g opacity=\".5\">" + BLENDED + "</g>", "s!(Multiply:s)"},
            {UNDER + "<g clip-path=\"url(#c)\">" + BLENDED + "</g>", "s!(Multiply:s)"},
            {UNDER + "<g clip-path=\"url(#none)\">" + BLENDED + "</g>", "s!(Multiply:s)"},
            {UNDER + "<g mask=\"url(#m)\">" + BLENDED + "</g>", "s!(Multiply:s)"},
            {UNDER + "<g filter=\"url(#f)\">" + BLENDED + "</g>", "s!(Multiply:s)"},
            {UNDER + "<g filter=\"url(#f)\" mask=\"url(#m)\" opacity=\".5\">" + BLENDED + "</g>", "s!(!(Multiply:s))"},
            {UNDER + "<g style=\"isolation:isolate\">" + BLENDED + "</g>", "s!(Multiply:s)"},
            {UNDER + "<g isolation=\"isolate\">" + BLENDED + "</g>", "!(sMultiply:s)"},
            {UNDER + "<g style=\"isolation:isolate\"><circle r=\"9\"/></g>", "ss"},
            {UNDER + "<g style=\"mix-blend-mode:screen\">" + BLENDED + "</g>", "!(sScreen:!(Multiply:s))"},
            {UNDER + "<g style=\"mix-blend-mode:normal\">" + BLENDED + "</g>", "!(sMultiply:s)"},
            {UNDER + "<g style=\"isolation:isolate\"><g opacity=\".5\" style=\"mix-blend-mode:screen\">" + BLENDED
                    + "</g></g>", "s!(Screen:!(Multiply:s))"},
            // Nothing drawn is not blended
            {UNDER + "<g style=\"mix-blend-mode:multiply\"/>", "s"},
            {UNDER + "<rect width=\"9\" height=\"9\" fill=\"none\" style=\"mix-blend-mode:multiply\"/>", "s"},
            // A shape of a fill and a stroke, two shapes and a text are blended as one
            {UNDER + "<rect width=\"9\" height=\"9\" stroke=\"red\" style=\"mix-blend-mode:multiply\"/>",
                    "!(sMultiply:!(s))"},
            {UNDER + "<g style=\"mix-blend-mode:darken\"><circle r=\"9\"/><circle r=\"8\"/></g>", "!(sDarken:!(ss))"},
            {UNDER + "<text y=\"9\" style=\"mix-blend-mode:darken\">a</text>", "!(sDarken:!(t))"},
            {UNDER + "<g opacity=\".5\" style=\"mix-blend-mode:darken\"><circle r=\"9\"/><circle r=\"8\"/></g>",
                    "!(sDarken:(ss))"},
            {UNDER + SVGPatternTest.Picture("width=\"9\" height=\"9\" style=\"mix-blend-mode:hue\""), "!(sHue:i)"},
            // A property of CSS, no attribute, in any case, the last one that is one, and not inherited
            {UNDER + "<circle r=\"9\" mix-blend-mode=\"multiply\"/>", "ss"},
            {UNDER + "<circle r=\"9\" style=\"mix-blend-mode:MULTIPLY\"/>", "!(sMultiply:s)"},
            {UNDER + "<circle r=\"9\" style=\"mix-blend-mode:multiply;mix-blend-mode:plus-lighter\"/>",
                    "!(sMultiply:s)"},
            {UNDER + "<circle r=\"9\" style=\"mix-blend-mode:plus-lighter\"/>", "ss"},
            {"<style>.a{mix-blend-mode:color-dodge}</style>" + UNDER + "<circle r=\"9\" class=\"a\"/>",
                    "!(sColorDodge:s)"},
            {UNDER + "<g style=\"mix-blend-mode:screen\"><circle r=\"9\" style=\"mix-blend-mode:inherit\"/></g>",
                    "!(sScreen:!(Screen:s))"},
        };
        for (int i = 0; i < tests.GetLength(0); i++) {
            SVGImage image = Parse("<svg width=\"100\" height=\"100\"><defs>" + defs + "</defs>" + tests[i, 0]
                    + "</svg>");
            string tree = Tree(image.paths);
            Assert.True(tree == tests[i, 1], tests[i, 0] + "\n" + tree + ", want " + tests[i, 1]);
        }
    }

    [Fact]
    public void TheModesAreThoseOfThePDF() {
        HashSet<BlendMode> modes = new HashSet<BlendMode>();
        foreach (KeyValuePair<string, BlendMode?> entry in SVGBlend.MODES) {
            if (entry.Value == null) {
                continue;
            }
            string name = entry.Value.Value.ToPDFName();
            modes.Add(entry.Value.Value);
            string[] drawn = SVGMaskTest.MaskPDF("<rect width=\"50\" height=\"50\" fill=\"red\"/>"
                    + "<circle r=\"30\" style=\"mix-blend-mode:" + entry.Key + "\"/>", Compliance.PDF_1_7);
            // The image is one isolated group, so nothing is blended with the page
            Assert.DoesNotContain(" gs\n", drawn[0]);
            Assert.Equal(1, Count(drawn[1], "/BM /" + name + " "));
            Assert.Equal(1, Count(drawn[1], "/Group << /S /Transparency /CS /DeviceRGB /I true >>"));
            Assert.Equal(entry.Key.Replace("-", ""), name.ToLowerInvariant());
        }
        Assert.Equal(15, modes.Count);
    }

    [Fact]
    public void AnImageWithoutBlendModesHasNoGroup() {
        string pdf = SVGMaskTest.MaskPDF("<g style=\"isolation:isolate;mix-blend-mode:normal\"><circle r=\"30\"/></g>",
                Compliance.PDF_1_7)[1];
        Assert.DoesNotContain("/Group", pdf);
        Assert.DoesNotContain("/BM", pdf);
    }

    [Fact]
    public void WhatATileOrAMaskBlendsIsInAGroupOfItsOwn() {
        const string blended = "<rect width=\"9\" height=\"9\" fill=\"red\"/>"
                + "<circle r=\"5\" style=\"mix-blend-mode:screen\"/>";
        SVGImage image = Parse("<svg width=\"100\" height=\"100\"><pattern id=\"p\" width=\"10\" height=\"10\" "
                + "patternUnits=\"userSpaceOnUse\">" + blended + "</pattern><mask id=\"m\">" + blended + "</mask>"
                + "<rect width=\"50\" height=\"50\" fill=\"url(#p)\"/>"
                + "<rect width=\"50\" height=\"50\" mask=\"url(#m)\"/></svg>");
        Assert.Equal("s(s)", Tree(image.paths));
        Assert.Equal("!(sScreen:s)", Tree(image.paths[0].pattern.tile.paths));
        Assert.Equal("!(sScreen:s)", Tree(image.paths[1].mask));
    }

    [Theory]
    [InlineData("<marker id=\"k\" style=\"mix-blend-mode:screen\"><circle r=\"5\"/></marker>", "ss")]
    [InlineData("<marker id=\"k\"><circle r=\"5\" style=\"mix-blend-mode:screen\"/></marker>", "!(sScreen:s)")]
    public void AMarkerIsNotBlendedButWhatIsInItIs(string marker, string want) {
        SVGImage image = Parse("<svg width=\"100\" height=\"100\">" + marker
                + "<path d=\"M5 5L50 50\" stroke=\"red\" marker-end=\"url(#k)\"/></svg>");
        Assert.Equal(want, Tree(image.paths));
    }

    private const string FLOOD = "<feFlood flood-color=\"#e08020\" result=\"a\"/>";
    private const string SHAPE = "<rect x=\"20\" y=\"20\" width=\"60\" height=\"60\" fill=\"#3080c0\" "
            + "filter=\"url(#f)\"/>";

    private const string FILTER = "<filter id=\"f\" color-interpolation-filters=\"sRGB\">";

    private static void LayersAre(string steps, params BlendMode?[] want) {
        List<BlendMode?> modes = new List<BlendMode?>();
        foreach (SVGFilterPart part in SVGFilterTest.Parts(FILTER + steps + "</filter>" + SHAPE)) {
            modes.Add(part.blend);
        }
        Assert.Equal(want, modes.ToArray());
    }

    [Fact]
    public void AStepOfAFilterBlendsItsLayers() {
        LayersAre(FLOOD + "<feBlend in=\"SourceGraphic\" in2=\"a\" mode=\"multiply\"/>", null, BlendMode.MULTIPLY);
        LayersAre(FLOOD + "<feBlend in=\"SourceGraphic\" in2=\"a\"/>", null, null);
        LayersAre(FLOOD + "<feBlend in=\"a\" in2=\"SourceGraphic\" mode=\"soft-light\"/>", null, BlendMode.SOFT_LIGHT);
        // Nothing is under it
        LayersAre("<feFlood flood-opacity=\"0\" result=\"a\"/>"
                + "<feBlend in=\"SourceGraphic\" in2=\"a\" mode=\"overlay\"/>", new BlendMode?[] {null});
        // In one color, whatever was blended
        LayersAre(FLOOD + "<feBlend in=\"SourceGraphic\" in2=\"a\" mode=\"multiply\"/>"
                + "<feColorMatrix values=\"0 0 0 0 1 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0\"/>", null, null);
        // With what the filter draws, not with what is under the element
        string pdf = SVGFilterTest.FilterPDF(FILTER + FLOOD
                + "<feBlend in=\"SourceGraphic\" in2=\"a\" mode=\"multiply\"/></filter>" + SHAPE,
                Compliance.PDF_1_7)[1];
        Assert.Equal(1, Count(pdf, "/CS /DeviceRGB /I true >>"));
        Assert.Equal(1, Count(pdf, "/BM /Multiply "));
    }

    [Fact]
    public void AShadowUnderABlendedElementIsNotCutByIt() {
        // The shadow shows through the element that is multiplied with it
        List<SVGFilterPart> parts = SVGFilterTest.Parts(FILTER + "<feFlood flood-color=\"red\" result=\"a\"/>"
                + "<feComposite in=\"a\" in2=\"SourceAlpha\" operator=\"out\" result=\"b\"/>"
                + "<feBlend in=\"SourceGraphic\" in2=\"b\" mode=\"multiply\"/></filter>"
                + "<rect x=\"20\" y=\"20\" width=\"60\" height=\"60\" filter=\"url(#f)\"/>");
        Assert.Equal(2, parts.Count);
        Assert.Equal(SVGPlane.OUT, parts[0].cut);
        Assert.Equal(BlendMode.MULTIPLY, parts[1].blend);
    }

    [Fact]
    public void PDFA1HasNoBlendModes() {
        string pdf = SVGMaskTest.MaskPDF("<rect width=\"50\" height=\"50\" fill=\"red\"/>"
                + "<circle r=\"30\" style=\"mix-blend-mode:screen\"/>"
                + "<g style=\"mix-blend-mode:hue\"><circle r=\"9\"/><circle r=\"8\"/></g>", Compliance.PDF_A_1A)[1];
        Assert.DoesNotContain("/BM", pdf);
        Assert.DoesNotContain("/Transparency", pdf);
    }

    [Fact]
    public void DeepAndManyBlendModesAreReadInTime() {
        const string g = "<g style=\"mix-blend-mode:multiply;isolation:isolate\" opacity=\".9\">";
        Stopwatch watch = Stopwatch.StartNew();
        foreach (string svg in new string[] {
            SVGImageTest.Nested(g, "</g>",
                    Repeat("<path d=\"M0 0L9 9 9 0\" style=\"mix-blend-mode:screen\"/>", 20000), 40),
            "<svg width=\"10\" height=\"10\">"
                    + Repeat(g + "<path d=\"M0 0L9 9 9 0\"/><path d=\"M0 0L9 9\"/></g>", 20000) + "</svg>",
        }) {
            PDF pdf = TestSupport.NewPDF();
            Parse(svg).DrawOn(new Page(pdf, Letter.PORTRAIT));
            pdf.Complete();
        }
        Assert.True(watch.Elapsed.TotalSeconds < 10, "it took " + watch.Elapsed);
    }
}
}   // End of namespace PDFjet.NET
