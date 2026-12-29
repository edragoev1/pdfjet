/*
 * SVGStyleTest.cs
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
/// <summary>The rules of the style sheets of the SVG images, and the opacity of groups.</summary>
[Collection("Timing")]
public class SVGStyleTest {
    private const string OVERLAP = "<rect width=\"50\" height=\"50\"/>"
            + "<rect x=\"25\" width=\"50\" height=\"50\" fill=\"red\"/>";

    private static SVGImage Parse(string svg) {
        return new SVGImage(new MemoryStream(Encoding.UTF8.GetBytes(svg)));
    }

    private static string Draw(string svg) {
        Page page = new Page(TestSupport.NewPDF(), Letter.PORTRAIT);
        SVGImage image = Parse(svg);
        image.SetLocation(0f, 0f);
        image.DrawOn(page);
        return SVGImageTest.WithoutMiterLimit(SVGImageTest.WithoutTheCut(TestSupport.Content(page)));
    }

    private static int Count(string text, string part) {
        return SVGGradientTest.Count(text, part);
    }

    private static string Repeat(string text, int count) {
        StringBuilder buf = new StringBuilder();
        for (int i = 0; i < count; i++) {
            buf.Append(text);
        }
        return buf.ToString();
    }

    // Returns the fill of the rect of class b and id i, in a g of class a, in
    // an svg, after the style.
    private static string StyledFill(string style) {
        string content = Draw("<svg width=\"10\" height=\"10\"><style>" + style + "</style><g class=\"a\"><g>"
                + "<rect id=\"i\" class=\"b c\" width=\"5\" height=\"5\" fill=\"blue\"/></g></g></svg>");
        int end = content.IndexOf(" rg\n", StringComparison.Ordinal);
        return (end == -1) ? content : content.Substring(0, end);
    }

    [Fact]
    public void SelectorsOfNamesIdsAndClasses() {
        foreach (string selector in new string[] {"rect", "*", "#i", ".b", "rect.b", "rect#i.c.b", "*.c", "g rect",
                ".a .b", ".a>g>.b", ".a > g > rect", "svg g>rect", "svg > .a rect", "g > g rect", "g g .b",
                "\n svg\t#i ", "circle, .b", ":is(.x, .y), rect", "/* a */rect", ".a > * > .b",
                ":root rect", "svg:root g > .b", "[id]", "rect[id=i][width='5'].b", "[class~=\"c\"]", "[class^=b]",
                "[class$=c]", "[class*=c]", "[id|=i]"}) {
            string fill = StyledFill(selector + "{fill:red}");
            Assert.True(fill == "1 0 0", selector + " fills " + fill);
        }
        foreach (string selector in new string[] {"circle", ".a", "#b", ".a > .b", "svg > rect", "g > g > g > rect",
                "rect g", ".b.a", "rect#x", "Rect", "", ">", "g >", "> rect", "g > > rect", "rect:hover",
                "rect::before", "[x]", "rect:root", ":root", "[id=j]", "[id", "[]", "[=i]", "[class=b]", "[class~='']",
                "[id='i]", "[id^='']", "g + rect", "g ~ rect", ".", "#", ":is(.a, .b, .c)", "rect.", "..b", "rect*",
                "svg > svg g rect"}) {
            string fill = StyledFill(selector + "{fill:red}");
            Assert.True(fill == "0 0 1", selector + " fills " + fill);
        }
    }

    [Fact]
    public void TheMostSpecificRuleWins() {
        string red = "{fill:red}";
        string lime = "{fill:lime}";
        foreach (string[] pair in new string[][] {
            new[] {"#i", ".b.c"}, new[] {".b", "svg g g rect"}, new[] {".b", "rect"}, new[] {"rect.b", ".b"},
            new[] {".a .b", ".b"}, new[] {"g rect", "rect"}, new[] {"rect", "*"}, new[] {"#i.b", "#i"},
        }) {
            foreach (string style in new string[] {pair[0] + red + pair[1] + lime, pair[1] + lime + pair[0] + red}) {
                string fill = StyledFill(style);
                Assert.True(fill == "1 0 0", style + " fills " + fill);
            }
        }
        // The last of two as specific as each other
        Assert.Equal("1 0 0", StyledFill(".c" + lime + ".b" + red));
        // And of many, which an unstable sort would mix
        Assert.Equal("1 0 0", StyledFill(Repeat(".c" + lime, 40) + ".b" + red));
    }

    [Fact]
    public void AtRulesAreLeftOut() {
        foreach (string style in new string[] {
            "@media (prefers-color-scheme: dark) { .b{fill:lime} rect{fill:lime} #i{fill:lime} } rect{fill:red}",
            "@import url(a.css); rect{fill:red}",
            "@charset 'utf-8';@namespace svg url(x);rect{fill:red}",
            "@font-face { font-family: a; src: url(b) } rect{fill:red}",
            "rect{fill:red} @media print { rect{fill:lime}",
            "rect{fill:red",
        }) {
            string fill = StyledFill(style);
            Assert.True(fill == "1 0 0", style + " fills " + fill);
        }
    }

    [Fact]
    public void ARuleIsForTheElementsBeforeItAndForStops() {
        Assert.StartsWith("1 0 0 rg\n", Draw("<svg width=\"10\" height=\"10\"><rect width=\"5\" height=\"5\"/>"
                + "<style>rect{fill:red}</style></svg>"));
        string pdf = SVGGradientTest.GradientPDF("<svg width=\"10\" height=\"10\">"
                + "<style>.x{stop-color:red} #g > .y{stop-color:lime}</style>"
                + "<linearGradient id=\"g\"><stop class=\"x\"/><stop offset=\"1\" class=\"y\" stop-color=\"blue\"/>"
                + "</linearGradient><rect width=\"5\" height=\"5\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7)[1];
        Assert.Contains("/C0 [ 1 0 0 ] /C1 [ 0 1 0 ]", pdf);
        // An element drawn again is in no element of the file: neither in those
        // around it nor in those around the use, as in a browser
        string content = Draw("<svg width=\"10\" height=\"10\"><style>.u rect{fill:red} .d rect{stroke:blue}</style>"
                + "<g class=\"d\"><rect id=\"r\" width=\"5\" height=\"5\"/></g>"
                + "<g class=\"u\"><use href=\"#r\"/></g></svg>");
        Assert.DoesNotContain("1 0 0 rg", content);
        Assert.Equal(1, Count(content, "h\nB\n"));
    }

    [Fact]
    public void AValueOfMoreThan4096BytesIsLeftOut() {
        foreach (string[] test in new string[][] {
                new string[] {Repeat("x", 4086), "1 0 0", "1 0 0"}, new string[] {Repeat("x", 4087), "0 0 1", "0 0 0"},
                new string[] {Repeat("\u00e9", 2043), "1 0 0", "1 0 0"},
                new string[] {Repeat("\u00e9", 2043) + "x", "0 0 1", "0 0 0"}}) {
            string value = "url(#" + test[0] + ") red";
            Assert.Equal(test[1], StyledFill("rect{fill:" + value + "}"));
            foreach (string attribute in new string[] {"fill=\"" + value + "\"", "style=\"fill:" + value + "\""}) {
                string content = Draw("<svg width=\"10\" height=\"10\"><rect width=\"5\" height=\"5\" "
                        + attribute + "/></svg>");
                Assert.Equal(test[2], content.Substring(0, content.IndexOf(" rg\n", StringComparison.Ordinal)));
            }
        }
    }

    [Fact]
    public void LongValuesAreReadInLittleTime() {
        Stopwatch watch = Stopwatch.StartNew();
        foreach (string declaration in new string[] {"fill:" + Repeat("a() ", 250000),
                "stroke-dasharray:" + Repeat("1 ", 500000), "font:" + Repeat("1 ", 500000)}) {
            Parse("<svg><style>rect{" + declaration + "}</style>" + Repeat("<rect/>", 20000) + "</svg>");
        }
        // Many that are not too long count as more declarations
        string svg = "<svg><style>" + Repeat("rect{fill:" + Repeat("a() ", 1000) + "}", 40) + "</style>"
                + Repeat("<rect/>", 20000) + "</svg>";
        ArgumentException e = Assert.Throws<ArgumentException>(() => Parse(svg));
        Assert.Contains("applies more than 5000000 declarations", e.Message);
        Assert.True(watch.ElapsedMilliseconds < 10000, "it took " + watch.ElapsedMilliseconds + " ms");
    }

    [Fact]
    public void TheComparisonsAreLimited() {
        Stopwatch watch = Stopwatch.StartNew();
        string svg = "<svg><style>" + Repeat("g g g g g g g g g g rect,", 3000) + "x{fill:red}</style>"
                + Repeat("<g>", 40) + Repeat("<rect/>", 3000) + Repeat("</g>", 40) + "</svg>";
        ArgumentException e = Assert.Throws<ArgumentException>(() => Parse(svg));
        Assert.Contains("compared with its elements more than 50000000 times", e.Message);
        Assert.True(watch.ElapsedMilliseconds < 10000, "it took " + watch.ElapsedMilliseconds + " ms");
    }

    [Fact]
    public void OpacityOfAGroupFadesItAsOne() {
        string[] drawn = SVGMaskTest.MaskPDF("<g opacity=\"0.5\">" + OVERLAP + "</g>", Compliance.PDF_1_7);
        List<string> forms = SVGMaskTest.Forms(drawn[1]);
        Assert.Single(forms);
        Assert.DoesNotContain(" gs\n", forms[0]);
        Assert.Contains("1 0 0 rg\n", forms[0]);
        Assert.Equal(1, Count(drawn[0], " gs\n"));
        Assert.Equal(1, Count(drawn[0], " Do\n"));
        Assert.DoesNotContain(" rg\n", drawn[0]);
        Assert.DoesNotContain("/SMask", drawn[1]);
        Assert.Contains("/ca 0.5", drawn[1]);
    }

    [Fact]
    public void OpacityOfOneShapeIsItsOwn() {
        string[] drawn = SVGMaskTest.MaskPDF("<g opacity=\"0.5\"><g opacity=\"0.5\">"
                + "<rect width=\"50\" height=\"50\" stroke=\"red\"/><path d=\"M0 0\" fill=\"none\"/></g></g>",
                Compliance.PDF_1_7);
        Assert.Empty(SVGMaskTest.Forms(drawn[1]));
        Assert.Contains("/ca 0.25", drawn[1]);
        Assert.Equal(1, Count(drawn[0], " gs\n"));
    }

    [Fact]
    public void OpacityAndMaskAreOneGroup() {
        string[] drawn = SVGMaskTest.MaskPDF("<mask id=\"m\"><rect width=\"60\" height=\"60\" fill=\"white\"/></mask>"
                + "<g opacity=\"0.5\"><g mask=\"url(#m)\" opacity=\"0.5\">" + OVERLAP + "</g></g>",
                Compliance.PDF_1_7);
        Assert.Equal(2, SVGMaskTest.Forms(drawn[1]).Count);
        Assert.Equal(2, Count(drawn[0], " gs\n"));
        Assert.Contains("/ca 0.25", drawn[1]);
    }

    [Fact]
    public void OpacityOfGroupsInGroupsAndOfNone() {
        string pdf = SVGMaskTest.MaskPDF("<g opacity=\"0.5\"><g opacity=\"0.8\">" + OVERLAP
                + "</g><circle r=\"9\"/></g>", Compliance.PDF_1_7)[1];
        List<string> forms = SVGMaskTest.Forms(pdf);
        Assert.Equal(2, forms.Count);
        Assert.Equal(1, Count(forms[1], " Do\n"));
        Assert.Equal(1, Count(forms[1], " gs\n"));
        foreach (string opacity in new string[] {"0", "0%"}) {
            Assert.Equal("", SVGMaskTest.MaskPDF("<g opacity=\"" + opacity + "\">" + OVERLAP + "</g>",
                    Compliance.PDF_1_7)[0]);
        }
    }

    [Fact]
    public void OpacityFadesTheMarkersOfAPathWithIt() {
        string pdf = SVGMaskTest.MaskPDF("<marker id=\"k\"><rect width=\"3\" height=\"3\" fill=\"red\"/></marker>"
                + "<path d=\"M10 10L50 50\" stroke=\"blue\" marker-end=\"url(#k)\" opacity=\"0.5\"/>",
                Compliance.PDF_1_7)[1];
        List<string> forms = SVGMaskTest.Forms(pdf);
        Assert.Single(forms);
        Assert.Contains("1 0 0 rg\n", forms[0]);
        Assert.Contains("/ca 0.5", pdf);
    }

    [Fact]
    public void OpacityOfAGroupIsNotDrawnInPDFA1() {
        string[] drawn = SVGMaskTest.MaskPDF("<g opacity=\"0.5\">" + OVERLAP + "</g>", Compliance.PDF_A_1B);
        Assert.Empty(SVGMaskTest.Forms(drawn[1]));
        Assert.DoesNotContain(" gs\n", drawn[0]);
        Assert.Contains("1 0 0 rg\n", drawn[0]);
    }

    [Fact]
    public void OpacityOfATextAndOfItsSpans() {
        string pdf = SVGMaskTest.MaskPDF("<text y=\"20\" opacity=\"0.5\">a<tspan opacity=\"0.5\">b</tspan></text>",
                Compliance.PDF_A_3A_UA_1)[1];
        Assert.Contains("/ca 0.5", pdf);
        Assert.Contains("/ca 0.25", pdf);
        Assert.Empty(SVGMaskTest.Forms(pdf));
    }

    [Fact]
    public void OpacityOfAGroupInALanguageHasNoMask() {
        // The mask it has not would be an empty one, once the languages are
        // chosen, and hide the group
        string pdf = SVGMaskTest.MaskPDF("<g systemLanguage=\"en\" opacity=\"0.5\">" + OVERLAP + "</g>",
                Compliance.PDF_1_7)[1];
        Assert.Single(SVGMaskTest.Forms(pdf));
        Assert.DoesNotContain("/SMask", pdf);
    }

    [Fact]
    public void ASelectorIsReadUpToThePartThatIsForNoElement() {
        // The parts after it would be gone through for each element, and not counted
        string svg = "<svg><style>.x " + Repeat("g ", 50000) + "rect{fill:red}</style>" + Repeat("<rect/>", 5000)
                + "</svg>";
        Stopwatch watch = Stopwatch.StartNew();
        Parse(svg);
        Assert.True(watch.ElapsedMilliseconds < 2000, "it took " + watch.ElapsedMilliseconds + " ms");
    }

    [Fact]
    public void TheVariablesOfCSSAreRead() {
        foreach (string[] pair in new string[][] {
            new[] {":root{--a:red}.b{fill:var(--a)}", "1 0 0"},
            // The class wins, and is inherited
            new[] {"svg{--a:lime}.a{--a:red}g{--a:blue}g>g{--b:0}.a>g{--a:red}.b{fill:var( --a )}", "1 0 0"},
            new[] {".b{fill:var(--A, red);--a:lime}", "1 0 0"},     // In the case they are written
            new[] {".b{fill:rgb(var(--a),0,0);--a:var(--b);--b:255}", "1 0 0"},
            new[] {".b{fill:var(--x, rgb(255, 0, 0))}", "1 0 0"},
            new[] {".b{fill:red}.c{fill:var(--x)}", "0 0 0"},       // Of none: as if not given
            new[] {".b{fill:var(--a)}.a{--a:var(--b);--b:red}.b{--b:lime}", "1 0 0"},  // Where it is declared
            new[] {".b{fill:red}#i{fill:var(--a);--a:var(--b);--b:var(--a)}", "0 0 0"},    // Of each other
            new[] {".b{fill:red!important}#i{fill:lime}", "1 0 0"},
            new[] {".b{FILL:Red ! IMPORTANT}", "1 0 0"},
        }) {
            string fill = StyledFill(pair[0]);
            Assert.True(fill == pair[1], pair[0] + " fills " + fill);
        }
        // Variables that name each other many times do not take long
        StringBuilder style = new StringBuilder(".b{--a0:x");
        for (int i = 1; i < 12; i++) {
            style.Append(";--a" + i + ":" + Repeat("var(--a" + (i - 1) + ",)", 300));
        }
        Stopwatch watch = Stopwatch.StartNew();
        Assert.ThrowsAny<Exception>(() => Parse("<svg><style>" + style + ";fill:var(--a11)}</style>"
                + "<rect class='b'/></svg>"));
        Assert.True(watch.Elapsed.TotalSeconds < 2, "it took " + watch.Elapsed);
    }

    [Fact]
    public void ColorsOfStopsAndFloodsMayBeTheCurrentColorOrAVariable() {
        foreach (string stop in new string[] {"stop-color='currentColor'", "style='stop-color:var(--a)'",
                "style='color:red;stop-color:currentcolor'"}) {
            string content = Draw("<svg width='10' height='10' color='red' style='--a:red'><g><linearGradient id='g'>"
                    + "<stop " + stop + "/></linearGradient></g><rect width='5' height='5' fill='url(#g)'/></svg>");
            Assert.True(content.StartsWith("1 0 0 rg\n"), stop + " draws " + content);
        }
    }

    [Fact]
    public void LengthsHaveUnitsAndPercentages() {
        foreach (string[] pair in new string[][] {
            new[] {"<rect x='10%' y='10%' width='50%' height='1in'/>",
                "<rect x='20' y='10' width='100' height='96'/>"},
            new[] {"<g font-size='10'><rect x='1em' width='2ex' height='1rem'/></g>",
                "<rect x='10' width='10' height='16'/>"},
            new[] {"<circle cx='3pc' cy='9pt' r='25.4mm'/>", "<circle cx='48' cy='12' r='96'/>"},
            new[] {"<ellipse cx='9' cy='9' rx='5'/>", "<circle cx='9' cy='9' r='5'/>"},
            new[] {"<ellipse cx='9' cy='9' rx='-1' ry='5'/>", "<circle cx='9' cy='9' r='5'/>"},
            new[] {"<path d='M0 0H9' stroke='red' style='stroke-width:3pt'/>",
                "<path d='M0 0H9' stroke='red' stroke-width='4'/>"},
            new[] {"<rect width='9' height='9' style='transform:translate(5px,10%)'/>",
                "<rect x='5' y='10' width='9' height='9'/>"},
            new[] {"<rect width='9' height='9' transform='rotate(90)' transform-origin='4.5 4.5'/>",
                "<rect width='9' height='9' transform='rotate(90 4.5 4.5)'/>"},
            new[] {"<rect width='9' height='9' style='transform:rotate(.25turn);transform-origin:right 50%'/>",
                "<rect width='9' height='9' transform='rotate(90 200 50)'/>"},
            new[] {"<rect width='9' height='9'><rect width='99' height='9'/></rect>", "<rect width='9' height='9'/>"},
        }) {
            string content = Draw("<svg width='200' height='100'>" + pair[0] + "</svg>");
            Assert.NotEqual("", content);
            Assert.Equal(Draw("<svg width='200' height='100'>" + pair[1] + "</svg>"), content);
        }
    }
}
}
