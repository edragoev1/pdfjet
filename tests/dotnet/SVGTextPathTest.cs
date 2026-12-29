/*
 * SVGTextPathTest.cs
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
/// The texts of the SVG images on a path, a textPath element.
/// </summary>
[Collection("Timing")]
public class SVGTextPathTest {
    private const string LINE = "<defs><path id=\"l\" d=\"M20 50 H220\"/></defs>";

    // Returns the letters of the texts of the SVG image drawn, in Helvetica, by
    // their characters, "a", or "a2" for the second a.
    internal static Dictionary<string, SVGLetter> Letters(string svg) {
        SVGImage image = new SVGImage(new MemoryStream(Encoding.UTF8.GetBytes(
                "<svg width=\"300\" height=\"300\">" + svg + "</svg>")));
        PDF pdf = TestSupport.NewPDF();
        image.SetFont(TestSupport.Helvetica(pdf));
        image.DrawOn(new Page(pdf, Letter.PORTRAIT));
        Dictionary<string, SVGLetter> letters = new Dictionary<string, SVGLetter>();
        foreach (SVGPath path in image.paths) {
            if (path.text == null) {
                continue;
            }
            foreach (SVGText.Run run in path.text.runs) {
                if (run.curve == null && run.text.Length > 0) {
                    SVGLetter plain = new SVGLetter();
                    plain.x = run.px;
                    plain.y = run.py;
                    plain.cos = 1.0;
                    letters[run.text] = plain;
                }
                if (run.letters != null) {
                    foreach (SVGLetter letter in run.letters) {
                        letters[letters.ContainsKey(letter.text) ? letter.text + "2" : letter.text] = letter;
                    }
                }
            }
        }
        return letters;
    }

    private static void IsAt(string name, SVGLetter letter, double x, double y, double degrees) {
        double angle = Math.Atan2(letter.sin, letter.cos)*180.0/Math.PI;
        Assert.False(letter.width == 0f && !string.IsNullOrEmpty(letter.text), name);
        Assert.True(Math.Abs(letter.x - x) <= 0.02 && Math.Abs(letter.y - y) <= 0.02
                && Math.Abs(angle - degrees) <= 0.5, name + ": " + letter.text + " at " + letter.x + " " + letter.y
                + ", turned " + angle + ", not " + x + " " + y + ", " + degrees);
    }

    // Checks the letters of a text of 10 points with the content: each a name,
    // where it is and how far it is turned.
    private static void AreAt(string name, string svg, params object[] at) {
        Dictionary<string, SVGLetter> letters = Letters(LINE + "<text font-size=\"10\">" + svg + "</text>");
        for (int i = 0; i < at.Length; i += 4) {
            IsAt(name, letters[(string) at[i]], (double) at[i + 1], (double) at[i + 2], (double) at[i + 3]);
        }
        if (name != "end") {
            Assert.Equal(at.Length/4, letters.Count);
        }
    }

    [Fact]
    public void ATextPathPlacesTheLettersAlongThePath() {
        // A letter of Helvetica of 10 points: a and b are 5.56 wide, c is 5
        AreAt("line", "<textPath href=\"#l\">abc</textPath>",
                "a", 20.0, 50.0, 0.0, "b", 25.56, 50.0, 0.0, "c", 31.12, 50.0, 0.0);
        AreAt("startOffset", "<textPath href=\"#l\" startOffset=\"30\">a</textPath>", "a", 50.0, 50.0, 0.0);
        AreAt("percent", "<textPath href=\"#l\" startOffset=\"25%\">a</textPath>", "a", 70.0, 50.0, 0.0);
        AreAt("anchor", "<textPath href=\"#l\" startOffset=\"50%\" text-anchor=\"middle\">ab</textPath>",
                "a", 114.44, 50.0, 0.0, "b", 120.0, 50.0, 0.0);
        AreAt("end", "<textPath href=\"#l\">a</textPath>b", "b", 220.0, 50.0, 0.0);
        AreAt("tspans", "<textPath href=\"#l\">a<tspan x=\"100\" y=\"7\">b</tspan><tspan dx=\"4\" "
                + "dy=\"-6\">c</tspan></textPath>",
                "a", 20.0, 50.0, 0.0, "b", 120.0, 50.0, 0.0, "c", 129.56, 44.0, 0.0);
        AreAt("side", "<textPath href=\"#l\" side=\"right\">a</textPath>", "a", 220.0, 50.0, 180.0);
        AreAt("path", "<textPath path=\"M9 9 V99\" href=\"#l\">a</textPath>", "a", 9.0, 9.0, 90.0);
        AreAt("past the ends", "<textPath href=\"#l\" startOffset=\"-4\">ab</textPath>"
                + "<textPath href=\"#l\" "
                + "startOffset=\"196\">cd</textPath>", "b", 21.56, 50.0, 0.0, "c", 216.0, 50.0, 0.0);
        AreAt("marks", "<textPath href=\"#l\">\u00e9 b</textPath>", "\u00e9", 20.0, 50.0, 0.0, "b", 28.34, 50.0, 0.0);
        // The x, dx and dy of the text move the text on the path, and its y does not
        Dictionary<string, SVGLetter> letters = Letters(LINE + "<text font-size=\"10\" x=\"40\" y=\"9\" "
                + "dx=\"3\" dy=\"5\">"
                + "\n" + "<textPath href=\"#l\">a</textPath></text>");
        IsAt("text", letters["a"], 63, 55, 0);
        // The transform of the path, its pathLength, and a shape
        letters = Letters("<rect id=\"r\" x=\"10\" y=\"10\" width=\"50\" height=\"100\" pathLength=\"30\" "
                + "transform=\"translate(5 0)\" fill=\"none\"/><text font-size=\"10\"><textPath href=\"#r\" "
                + "startOffset=\"6\">a"
                + "</textPath></text>");
        IsAt("shape", letters["a"], 65, 20, 90);
    }

    [Fact]
    public void ATextPathTurnsTheLettersOnACurve() {
        // A half circle of a radius of 100, from its left to its right
        string arc = "<path id=\"c\" fill=\"none\" d=\"M50 150 A100 100 0 0 1 250 150\"/>";
        Dictionary<string, SVGLetter> letters = Letters(arc + "<text font-size=\"10\"><textPath href=\"#c\" "
                + "startOffset=\"50%\" text-anchor=\"middle\">a</textPath></text>");
        IsAt("top", letters["a"], 147.22, 50, 0);
        letters = Letters(arc + "<text font-size=\"10\"><textPath href=\"#c\" startOffset=\"78.54\" "
                + "text-anchor=\"middle\">a</textPath></text>");
        double half = Math.Sqrt(2.0)/2.0;
        IsAt("eighth", letters["a"], 150.0 - 100.0*half - 2.78*half, 150.0 - 100.0*half + 2.78*half, -45);
    }

    [Fact]
    public void ATextPathOfNoPathIsNotDrawn() {
        foreach (string svg in new string[] {
            "<textPath href=\"#none\">a</textPath>", "<textPath>a</textPath>", "<textPath path=\"M9 9\">a</textPath>",
            "<textPath href=\"#l\"><textPath href=\"#l\">a</textPath></textPath>", "<textPath href=\"#t\">a</textPath>",
        }) {
            Assert.Empty(Letters(LINE + "<text id=\"t\" font-size=\"10\">" + svg + "</text>"));
        }
    }

    private static int Count(string text, string part) {
        return SVGGradientTest.Count(text, part);
    }

    [Fact]
    public void ATextPathIsTextInOneTextObject() {
        string content = SVGMaskTest.MaskPDF(
                "<text font-size=\"10\" fill=\"red\"><textPath path=\"M20 50 V200\">ab</textPath></text>",
                Compliance.PDF_1_7)[0];
        Assert.Equal(1, Count(content, "BT\n"));
        Assert.Equal(1, Count(content, "0 -1 1 0 20 742 Tm\n"));
        Assert.Equal(2, Count(content, " Tm\n"));
        // A gradient is across all of it, and a clip path clips with it
        string pdf = SVGMaskTest.MaskPDF("<linearGradient id=\"g\"><stop stop-color=\"red\"/>"
                + "<stop offset=\"1\" stop-color=\"blue\"/></linearGradient><clipPath id=\"c\"><text font-size=\"10\">"
                + "<textPath path=\"M0 90 H90\">abc</textPath></text></clipPath><text font-size=\"10\" "
                + "fill=\"url(#g)\">"
                + "<textPath path=\"M20 50 V200\">ab</textPath></text>"
                + "<rect width=\"99\" height=\"99\" clip-path=\"url(#c)\"/>", Compliance.PDF_1_7)[1];
        List<string> forms = SVGMaskTest.Forms(pdf);
        Assert.Single(forms);
        Assert.Equal(2, Count(forms[0], " Tm\n"));
        Assert.Equal(1, Count(pdf, "7 Tr\n"));
        Assert.Equal(5, Count(pdf, " Tm\n"));
    }

    [Fact]
    public void TextPathsReadAPathOnce() {
        StringBuilder svg = new StringBuilder("<path id=\"p\" fill=\"none\" d=\"M0 0");
        svg.Insert(svg.Length, " c1 1 2 2 3 0", 50000).Append("\"/>");
        svg.Insert(svg.Length, "<text font-size=\"3\"><textPath href=\"#p\" "
                + "startOffset=\"50%\">ab</textPath></text>", 20000);
        Stopwatch watch = Stopwatch.StartNew();
        Letters(svg.ToString());
        Assert.True(watch.Elapsed.TotalSeconds < 4, "took " + watch.Elapsed);
    }
}
}   // End of PDFjet.NET namespace
