/*
 * SVGFeaturesTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Text;
using Xunit;

namespace PDFjet.NET {
/// <summary>
/// The parts of SVG 1.1 and SVG 2 beyond the shapes, the gradients, the filters
/// and the texts of the other tests, each as a browser draws it.
/// </summary>
[Collection("Timing")]
public class SVGFeaturesTest {
    private const string RED = "1 0 0 rg\n";
    private const string LIME = "0 1 0 rg\n";
    private const string BLUE = "0 0 1 rg\n";
    private const string STOPS = "<stop stop-color='red'/><stop offset='1' stop-color='blue'/>";

    private static SVGImage Parse(string svg) {
        return new SVGImage(new MemoryStream(Encoding.UTF8.GetBytes(svg)));
    }

    // The image of the size 100 with the content.
    private static SVGImage Image(string svg) {
        return Parse("<svg width='100' height='100'>" + svg + "</svg>");
    }

    private static string DrawHundred(string svg) {
        return SVGImageTest.DrawAsItIs("<svg width='100' height='100'>" + svg + "</svg>");
    }

    private static string Repeat(string text, int count) {
        return new StringBuilder(text.Length*count).Insert(0, text, count).ToString();
    }

    private static int Count(string text, string part) {
        return SVGGradientTest.Count(text, part);
    }

    private static int At(string text, string part) {
        return text.IndexOf(part, StringComparison.Ordinal);
    }

    // Fails unless the SVG of the size 100 draws each of the parts.
    private static void DrawsAll(string svg, params string[] parts) {
        string content = DrawHundred(svg);
        foreach (string part in parts) {
            Assert.True(content.Contains(part), svg + ": no " + part + " in " + content);
        }
    }

    // Fails if it draws one of them.
    private static void DrawsNone(string svg, params string[] parts) {
        string content = DrawHundred(svg);
        foreach (string part in parts) {
            Assert.False(content.Contains(part), svg + ": " + part + " in " + content);
        }
    }

    private static void Draw(SVGImage image) {
        image.DrawOn(new Page(TestSupport.NewPDF(), Letter.PORTRAIT));
    }

    [Fact]
    public void DisplayAndUnknownElements() {
        const string rect = "<rect width='9' height='9' fill='red' display='inline'/>";
        DrawsNone("<g display='none'>" + rect + "</g>", RED);
        DrawsNone("<nothing>" + rect + "</nothing>", RED);
        DrawsNone("<g xmlns:x='http://example.org/x'><x:g>" + rect + "</x:g></g>", RED);
        DrawsAll("<a>" + rect + "</a>", RED);
    }

    [Fact]
    public void GeometryInCSS() {
        DrawsAll("<rect width='9' height='9' style='width:20px;x:5px' fill='red'/>",
                "5 792 m\n25 792 l\n25 783 l\n");
        DrawsAll("<style>path{d:path('M1 2L3 4')}</style><path d='M9 9L8 8' stroke='red'/>", "1 790 m\n3 788 l\n");
    }

    [Fact]
    public void ColorsThatAreErrors() {
        DrawsAll("<g fill='lime'><rect width='9' height='9' fill='rgb(0, 50%, 0)'/></g>", LIME);
        DrawsAll("<g fill='lime'><rect width='9' height='9' fill='nothing'/></g>", LIME);
    }

    [Fact]
    public void AStyleOfAnotherTypeIsNone() {
        DrawsNone("<style type='text/other'>rect{fill:red}</style><rect width='9' height='9'/>", RED);
        DrawsAll("<style type='text/css'>rect{fill:red}</style><rect width='9' height='9'/>", RED);
    }

    [Fact]
    public void TheBackgroundOfTheFile() {
        SVGImage image = Parse(
                "<svg width='100' height='50' viewBox='10 10 10 10' style='background-color:red'/>");
        SVGPath path = Assert.Single(image.paths);
        Assert.Equal(Color.red, path.fill);
        double x0;
        double y0;
        double x1;
        double y1;
        SVGGradient.Bounds(path.operations, out x0, out y0, out x1, out y1);
        Assert.Equal(new double[] {0.0, 0.0, 100.0, 50.0}, new double[] {x0, y0, x1, y1});
        // No attribute
        Assert.Empty(Parse("<svg width='100' height='50' background-color='red'/>").paths);
    }

    [Fact]
    public void TheTransformOfTheFile() {
        // Around the middle of the image, after the viewBox is fitted to it
        SVGImage image = Parse("<svg width='100' height='100' viewBox='0 0 10 10' transform='rotate(180)'>"
                + "<rect width='2' height='1'/></svg>");
        double x0;
        double y0;
        double x1;
        double y1;
        SVGGradient.Bounds(image.paths[0].operations, out x0, out y0, out x1, out y1);
        Assert.Equal(80.0, x0, 2);
        Assert.Equal(90.0, y0, 2);
        Assert.Equal(100.0, x1, 2);
        Assert.Equal(100.0, y1, 2);
    }

    [Fact]
    public void ThePaintOrderOfMarkers() {
        const string path = "<marker id='m' markerUnits='userSpaceOnUse'>"
                + "<rect width='2' height='2' fill='lime'/></marker>"
                + "<path d='M10 10H50V50' fill='red' stroke='blue' marker-start='url(#m)' paint-order='%s'/>";
        foreach ((string order, string want) in new[] {
            ("markers", "gfs"), ("stroke markers", "sgf"), ("fill", "fsg"), ("markers stroke", "gsf"),
            ("stroke stroke", "fsg"), ("stroke other", "fsg"), ("normal", "fsg"),
        }) {
            string content = DrawHundred(path.Replace("%s", order));
            Dictionary<char, int> at = new Dictionary<char, int>();
            at['g'] = At(content, LIME);
            at['f'] = At(content, RED);
            at['s'] = At(content, "0 0 1 RG\n");
            Assert.True(at[want[0]] < at[want[1]] && at[want[1]] < at[want[2]], order + ": " + content);
        }
    }

    [Fact]
    public void MarkersInheritAndHaveTheColorsOfTheirPath() {
        DrawsAll("<g fill='red'><marker id='m'><rect width='2' height='2'/></marker></g>"
                + "<path d='M10 10H50' stroke='blue' marker-end='url(#m)'/>", RED);
        DrawsAll("<marker id='m'><rect width='2' height='2' fill='context-stroke'/></marker>"
                + "<path d='M10 10H50' stroke='blue' marker-end='url(#m)'/>", BLUE);
        DrawsAll("<defs><rect id='r' width='2' height='2' fill='context-fill'/></defs><use href='#r' fill='lime'/>",
                LIME);
        // The shorthand is a property, and no attribute
        DrawsNone("<marker id='m'><rect width='2' height='2' fill='red'/></marker>"
                + "<path d='M10 10H50' stroke='blue' marker='url(#m)'/>", RED);
    }

    [Fact]
    public void AContextGradientIsThatOfTheWholeUse() {
        SVGImage image = Image("<linearGradient id='g'>" + STOPS + "</linearGradient><defs><g id='r'>"
                + "<rect width='10' height='10' fill='context-fill'/>"
                + "<rect x='90' width='10' height='10' fill='context-fill'/></g></defs>"
                + "<use href='#r' fill='url(#g)'/>");
        Assert.Equal(2, image.paths.Count);
        foreach (SVGPath path in image.paths) {
            Assert.Equal(100.0, path.gradient.matrix[0]);
        }
    }

    [Fact]
    public void DashesOfAPathLength() {
        DrawsAll("<path d='M0 10H100' stroke='red' stroke-dasharray='1' pathLength='10'/>", "[10 10] 0 d\n");
        DrawsNone("<path d='M0 10H100' stroke='red' stroke-dasharray='1' pathLength='0'/>", "[1 1] 0 d\n");
    }

    [Fact]
    public void StrokesOfAnUnevenPen() {
        DrawsAll("<path d='M0 10H10' transform='scale(4 1)' stroke='red' stroke-width='2'/>", "4 w\n", "2 0 0 0.5 ");
        DrawsAll("<path d='M0 10H10' transform='scale(4 1)' stroke='red' stroke-width='2' "
                + "vector-effect='non-scaling-stroke'/>", "2 w\n");
    }

    [Fact]
    public void SquareCapsOfADot() {
        DrawsAll("<path d='M10 10L10 10' stroke='red' stroke-linecap='square'/>", "10 782 m\n10.02 782 l\n");
        DrawsAll("<path d='M10 10L10 10' stroke='red' stroke-linecap='round'/>", "10 782 m\n10 782 l\n");
    }

    [Fact]
    public void TheFlagsOfAnArc() {
        const string arc = "<path d='M10 10H20A5 5 0 2 0 30 30H90' stroke='red'/>";
        DrawsAll(arc, "10 782 m\n20 782 l\n");
        DrawsNone(arc, " c\n", "90 762 l\n");
    }

    private static double[] GradientMatrix(string svg) {
        SVGPath path = Assert.Single(Image(svg + "<rect width='10' height='10' fill='url(#g)'/>").paths);
        Assert.NotNull(path.gradient);
        return path.gradient.matrix;
    }

    [Fact]
    public void TheAttributesOfAGradient() {
        // An error leaves the transform to the gradient it names
        Assert.Equal(20.0, GradientMatrix("<linearGradient id='a' gradientTransform='scale(2)'>" + STOPS
                + "</linearGradient><linearGradient id='g' href='#a' gradientTransform='none'/>")[0]);
        double[] got = GradientMatrix("<linearGradient id='g' gradientTransform='scale(2)' transform-origin='1 1'>"
                + STOPS + "</linearGradient>");
        Assert.Equal(20.0, got[0]);
        Assert.Equal(-10.0, got[4]);
        // The colors of linear RGB are in more pieces
        string pdf = SVGGradientTest.GradientPDF("<svg width='10' height='10'><g color-interpolation='linearRGB'>"
                + "<linearGradient id='g'>" + STOPS + "</linearGradient></g>"
                + "<rect width='5' height='5' fill='url(#g)'/></svg>", Compliance.PDF_1_7)[1];
        Assert.Equal(SVGGradient.LINEAR_STEPS, Count(pdf, "/FunctionType 2"));
        // A hard edge at an end is drawn
        pdf = SVGGradientTest.GradientPDF("<svg width='10' height='10'><linearGradient id='g'>"
                + "<stop stop-color='lime'/>" + STOPS
                + "</linearGradient><rect width='5' height='5' fill='url(#g)'/></svg>", Compliance.PDF_1_7)[1];
        Assert.Contains("/Domain [ -1 1 ]", pdf);
        Assert.Contains("/C0 [ 0 1 0 ] /C1 [ 0 1 0 ]", pdf);
        // Nothing is drawn with the box of a line, and the last color with a radius of 0
        DrawsNone("<linearGradient id='g'>" + STOPS + "</linearGradient><path d='M0 9H9' stroke='url(#g)'/>",
                "RG\n", "Do\n");
        DrawsAll("<radialGradient id='g' r='0'>" + STOPS + "</radialGradient>"
                + "<rect width='9' height='9' fill='url(#g)'/>", BLUE);
    }

    [Fact]
    public void Masks() {
        const string rect = "<rect width='9' height='9' fill='red' mask='url(#m)' style='%s'/>";
        foreach ((string mask, string style, bool alpha) in new[] {
            ("<mask id='m'>", "", false), ("<mask id='m'>", "mask-mode:alpha", true),
            ("<mask id='m'>", "mask-mode:other", false), ("<mask id='m' mask-type='alpha'>", "", true),
            ("<mask id='m' mask-type='alpha'>", "mask-mode:luminance", false),
        }) {
            SVGPath path = Assert.Single(Image(mask + "<rect width='9' height='9'/></mask>"
                    + rect.Replace("%s", style)).paths);
            Assert.NotNull(path.mask);
            Assert.Equal(alpha, path.maskAlpha);
        }
        string pdf = SVGMaskTest.MaskPDF("<mask id='m' color-interpolation='linearRGB'>"
                + "<rect width='9' height='9' fill='#808080'/></mask>" + rect.Replace("%s", ""),
                Compliance.PDF_1_7)[1];
        Assert.Contains("0.22 0.22 0.22 rg", string.Join("", SVGMaskTest.Forms(pdf)));
        // The box of a line has no height, so nothing of it is in the mask
        DrawsNone("<mask id='m'><rect width='9' height='9' fill='white'/></mask>"
                + "<path d='M0 5H9' stroke='red' mask='url(#m)'/>", "RG\n", "Do\n");
    }

    [Fact]
    public void ClipPaths() {
        const string rect = "<rect width='50' height='50' fill='red' clip-path='url(#c)'/>";
        // In the bounding box, and clipped itself
        DrawsAll("<clipPath id='c' clipPathUnits='objectBoundingBox'><rect width='.5' height='.5'/></clipPath>" + rect,
                "0 792 m\n25 792 l\n25 767 l\n0 767 l\nh\nW\n");
        DrawsAll("<clipPath id='d'><rect width='7' height='7'/></clipPath><clipPath id='c' clip-path='url(#d)'>"
                + "<rect width='9' height='9'/></clipPath>" + rect, "7 785 l\n", "9 783 l\n");
        // A union of even-odd shapes is a mask
        Assert.Contains("/S /Alpha", SVGMaskTest.MaskPDF(
                "<clipPath id='c'><path clip-rule='evenodd' d='M0 0H30V30H0ZM5 5H20V20H5Z'/>"
                + "<rect x='10' y='10' width='5' height='5'/></clipPath>" + rect, Compliance.PDF_1_7)[1]);
        // That of a use is moved with it
        DrawsAll("<clipPath id='c'><rect width='5' height='5'/></clipPath><defs><rect id='r' width='50' "
                + "height='50'/></defs><use href='#r' x='20' clip-path='url(#c)'/>", "20 792 m\n25 792 l\n");
    }

    [Fact]
    public void AFadedShapeIsOne() {
        // The fill does not show under the stroke
        string[] drawn = SVGMaskTest.MaskPDF(
                "<rect width='50' height='50' fill='red' stroke='blue' opacity='.5'/>", Compliance.PDF_1_7);
        Assert.Contains("\nB\n", drawn[0]);
        Assert.Empty(SVGMaskTest.Forms(drawn[1]));
        drawn = SVGMaskTest.MaskPDF(
                "<rect width='50' height='50' fill='red' stroke='blue' stroke-opacity='.5' opacity='.5'/>",
                Compliance.PDF_1_7);
        Assert.Single(SVGMaskTest.Forms(drawn[1]));
    }

    private static void LetterIsAt(string svg, string name, double x, double y) {
        SVGLetter letter = SVGTextPathTest.Letters(svg)[name];
        Assert.True(Math.Abs(letter.x - x) <= 0.02 && Math.Abs(letter.y - y) <= 0.02,
                svg + ": " + name + " at " + letter.x + " " + letter.y);
    }

    [Fact]
    public void ListsOfPlacesOfLetters() {
        const string three = "<text x='10 30 50' y='20 25'>abc</text>";
        LetterIsAt(three, "a", 10.0, 20.0);
        LetterIsAt(three, "b", 30.0, 25.0);
        LetterIsAt(three, "c", 50.0, 25.0);
        LetterIsAt("<text x='10' y='20'>a<tspan x='40' dy='5'>b</tspan></text>", "b", 40.0, 25.0);
        Assert.Equal(1.0, SVGTextPathTest.Letters("<text x='10 30' y='20' rotate='0 90'>ab</text>")["b2"].sin, 6);
    }

    // Where the x after three letters i is.
    private static double EndOf(string attributes) {
        SVGImage image = Parse("<svg width='300' height='100'><text y='50' font-size='20' " + attributes
                + ">iii<tspan id='end' fill='red'>x</tspan></text></svg>");
        Draw(image);
        foreach (SVGText.Run run in image.paths[0].text.runs) {
            if (run.text.StartsWith("x", StringComparison.Ordinal)) {
                return (run.letters != null && run.letters.Count > 0) ? run.letters[0].x : run.px;
            }
        }
        return -1.0;
    }

    [Fact]
    public void TheTextLengthAndTheSpacing() {
        double plain = EndOf("");
        Assert.InRange(EndOf("letter-spacing='5'") - plain, 14.98, 15.02);
        Assert.True(EndOf("textLength='200'") >= 100.0);
    }

    [Fact]
    public void DecorationsAndShifts() {
        const string line = "<text x='10' y='50' font-size='20' fill='red' %s>ab</text>";
        Assert.Equal(0, Count(DrawHundred(line.Replace("%s", "")), "h\n"));
        Assert.Equal(1, Count(DrawHundred(line.Replace("%s", "text-decoration='underline'")), "h\n"));
        Assert.Equal(2, Count(DrawHundred(line.Replace("%s", "style='text-decoration:underline line-through'")),
                "h\n"));
        // A line through the letters in another color is over them, and one under them is not
        string content = DrawHundred("<text y='50' fill='red' text-decoration='underline line-through'>"
                + "<tspan fill='blue'>a</tspan></text>");
        int letters = At(content, "Tj");
        int over = content.LastIndexOf(RED, StringComparison.Ordinal);
        Assert.True(At(content, RED) < letters && letters < over, content);
        SVGImage image = Image("<text y='50' font-size='20'>a<tspan baseline-shift='5'>b</tspan></text>");
        Draw(image);
        List<SVGText.Run> runs = image.paths[0].text.runs;
        Assert.InRange(runs[0].py - runs[1].py, 4.98, 5.02);
    }

    [Fact]
    public void SpacesThatAreKept() {
        SVGImage image = Image("<text xml:space='preserve'>a  b</text><text>a  b</text>");
        Assert.Equal("a  b", image.paths[0].text.runs[0].text);
        Assert.Equal("a b", image.paths[1].text.runs[0].text);
    }

    private static string InnerSVG(string size) {
        return "data:image/svg+xml;base64," + Convert.ToBase64String(Encoding.UTF8.GetBytes(
                "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 10'" + size
                + "><rect width='10' height='10' fill='red'/></svg>"));
    }

    [Fact]
    public void AnSVGInAnImage() {
        DrawsAll("<g fill='blue'><image x='20' y='20' width='30' height='40' href='" + InnerSVG("") + "'/></g>", RED,
                "20 767 m\n50 767 l\n50 737 l\n20 737 l\nf\n");
        DrawsAll("<image x='20' y='20' width='30' height='40' preserveAspectRatio='none' href='" + InnerSVG("")
                + "'/>", "20 772 m\n50 772 l\n50 732 l\n20 732 l\nf\n");
        DrawsAll("<image x='20' y='20' href='" + InnerSVG(" width='5' height='5'") + "'/>",
                "20 772 m\n25 772 l\n25 767 l\n20 767 l\nf\n");
        DrawsAll("<image width='10' height='10' href='data:image/svg+xml,%3Csvg xmlns=\"http://www.w3.org/2000/svg\"%3E"
                + "%3Cpath fill=\"lime\" d=\"M0 0H9V9\"/%3E%3C/svg%3E'/>", LIME);
        // One that is not an SVG is left out
        DrawsNone("<image width='10' height='10' href='data:image/svg+xml,nothing'/>", " Do\n", "f\n");
    }

    [Fact]
    public void ASmoothPicture() {
        foreach ((string attributes, Compliance compliance, bool smooth) in new[] {
            ("", Compliance.PDF_1_7, true), ("style='image-rendering:pixelated' ", Compliance.PDF_1_7, false),
            ("", Compliance.PDF_A_2B, false),
        }) {
            string pdf = SVGMaskTest.MaskPDF(SVGPatternTest.Picture(attributes + "width='50' height='50'"),
                    compliance)[1];
            Assert.Equal(smooth, pdf.Contains("/Interpolate true"));
        }
    }

    [Fact]
    public void NumbersAPDFCannotHold() {
        DrawsAll("<linearGradient id='g' gradientTransform='scale(1e30)'>" + STOPS + "</linearGradient>"
                + "<rect width='5' height='5' fill='url(#g)'/><rect width='5' height='5' fill='lime'/>", LIME);
        // Coordinates that are too large are smaller ones in a larger matrix
        Assert.Contains("/Coords [ 0 0 1000 0 ]", SVGGradientTest.GradientPDF(
                "<svg width='10' height='10'><linearGradient id='g' gradientUnits='userSpaceOnUse' x2='1e10'>" + STOPS
                + "</linearGradient><rect width='5' height='5' fill='url(#g)'/></svg>", Compliance.PDF_1_7)[1]);
        // An image too large for a PDF
        Assert.ThrowsAny<Exception>(() => Parse("<svg viewBox='0 0 200 1e300'/>"));
        string content = SVGMaskTest.MaskPDF(
                "<rect x='-99999' y='-99999' width='199999' height='199999' fill='red'/>", Compliance.PDF_A_1B)[0];
        Assert.Contains("32000 ", content);
        Assert.DoesNotContain("99999", content);
    }

    [Fact]
    public void ASizeAPDFCannotHoldIsAnError() {
        // 2 to the 31 and more, which an int does not hold
        foreach (string size in new string[] {"2147483648", "4e9", "1e30"}) {
            Exception e = Assert.ThrowsAny<Exception>(() => Parse("<svg viewBox='0 0 10 " + size + "'/>"));
            Assert.StartsWith("The SVG is too large", e.Message);
        }
    }

    [Fact]
    public void ASpaceOfSVGIsOneOfASCII() {
        // A no-break space is no space in a list of points, nor in a viewBox
        DrawsNone("<polygon points='10,10\u00A060,10 60,60' fill='red'/>", " l\n");
        Assert.ThrowsAny<Exception>(() => Parse("<svg viewBox='0\u00A00 10 10'/>"));
    }

    [Fact]
    public void TheLimitsOfTheWork() {
        foreach ((string name, string svg) in new[] {
            ("a text of many colors", "<linearGradient id='g'>" + STOPS + "</linearGradient>"
                    + "<text fill='url(#g)'>" + Repeat("<tspan>a</tspan>", 20000) + "</text>"),
            ("long selectors", "<style>" + Repeat("g " + Repeat("g ", 200) + "rect{fill:red}", 500) + "</style>"
                    + Repeat("<g>", 40) + Repeat("<rect/>", 200) + Repeat("</g>", 40)),
            ("layers that draw nothing", "<filter id='f'>" + Repeat("<feOffset in='SourceAlpha' dx='9999'/>", 60)
                    + "<feGaussianBlur stdDeviation='2'/></filter>"
                    + Repeat("<rect width='5' height='5' filter='url(#f)'/>", 5000)),
        }) {
            Stopwatch watch = Stopwatch.StartNew();
            Record.Exception(() => Draw(Image(svg)));
            Assert.True(watch.Elapsed.TotalSeconds < 20, name + " took " + watch.Elapsed);
        }
        StringBuilder all = new StringBuilder("<svg ");
        for (int i = 0; i <= SVGReader.MAX_ATTRIBUTES; i++) {
            all.Append('a').Append(i).Append("='' ");
        }
        Assert.ThrowsAny<Exception>(() => Parse(all + "/>"));
    }

    [Fact]
    public void AFilterListThatIsNotOneIsNone() {
        foreach (string list in new string[] {"url(#f", "url(#f) url(#f", "blur(url(#f))", "url(#(f))", "url()",
                "url(#f))", ") url(#f)", "url() url()", "URL(#f", "blur(1px) url(", "none url(#f)",
                "url(#a) url(#b)"}) {
            DrawsAll("<filter id='f'><feOffset dx='3'/></filter><rect width='9' height='9' fill='red' filter='" + list
                    + "'/>", RED);
        }
    }

    [Fact]
    public void APathEndsAtItsFirstError() {
        foreach ((string data, string want) in new[] {
            ("M5 5L60 60 70 L90 9", "M5 5L60 60"),
            ("M5 5L60 60x L90 9", "M5 5L60 60"),
            ("M5 5L50 1in L90 90", "M5 5L50 1"),
            ("M5 5L2em 40L90 90", "M5 5"),
            ("M5 5L60,,60 L9 90", "M5 5"),
            ("M5 M 5 5L60 60", ""),
            ("M5 5h50h h v50", "M5 5L55 5"),
            ("M5 5L60 60 , L9 90", "M5 5L60 60L9 90"),
            ("M5 5L6e1 60-1.5.5", "M5 5L60 60L-1.5 0.5"),
            ("M5 5L60 60Z 5 L9 90", "M5 5L60 60Z"),
            ("M5 5A9 9 0 1130 5 L9 90", "arc"),
        }) {
            StringBuilder got = new StringBuilder();
            int curves = 0;
            foreach (PathOp op in SVG.ToPDF(SVG.GetOperations(data))) {
                if (op.cmd == 'C') {
                    curves++;
                } else if (op.cmd == 'Z') {
                    got.Append('Z');
                } else {
                    got.Append(op.cmd).Append(op.x.ToString(CultureInfo.InvariantCulture)).Append(' ')
                            .Append(op.y.ToString(CultureInfo.InvariantCulture));
                }
            }
            if (want == "arc") {
                Assert.True(curves > 0, data);
                Assert.EndsWith("L9 90", got.ToString());
            } else {
                Assert.Equal(want, got.ToString());
            }
        }
        foreach ((string text, int count) in new[] {
            ("5,5 60,60 9", 5), ("5 5,,60 60", 2), ("5 60%% 9", 2), ("5,5,", 2), ("", 0),
        }) {
            bool ok;
            Assert.Equal(count, SVG.Points(text, out ok).Count);
        }
    }

    [Fact]
    public void ATransformAttributeHasNumbersAlone() {
        foreach ((string value, bool moved) in new[] {
            ("translate(20 20)", true), (" translate(20,20) , scale(1)", true), ("translate(20 20)scale(1)", true),
            ("translate(20px,20px)", false), ("translate(20,,20)", false), ("translate(20,20),", false),
            ("rotate(10deg)", false), ("translateX(9)", false), ("scale(50%)", false),
            ("translate(20 20),,scale(1)", false), ("translate(20,20,)", false),
        }) {
            SVGImage image = Image("<rect width='9' height='9' transform='" + value + "'/>");
            Assert.True((image.paths[0].operations[0].x != 0f) == moved, value);
        }
        Assert.Equal(20f, Image("<rect width='9' height='9' style='transform:translateX(20px)'/>")
                .paths[0].operations[0].x);
    }

    [Fact]
    public void AUseOfAMarkerDrawsNothing() {
        DrawsNone("<marker id='m'><rect width='9' height='9' fill='red'/></marker><use href='#m'/>", RED);
    }

    [Fact]
    public void ViewportsInUnitsOfTheFontSize() {
        const string rect = "<rect width='5' height='5' fill='red'/>";
        DrawsAll("<g font-size='10'><svg x='1em' y='2ex'>" + rect + "</svg></g>", "10 782 m\n15 782 l\n");
        DrawsAll("<defs><g id='r'>" + rect + "</g></defs><use href='#r' x='2em' y='1rem'/>", "32 776 m\n37 776 l\n");
    }

    [Fact]
    public void AClipPathWithAHoleInAClipPath() {
        const string clip = "<svg width='200' height='200' viewBox='0 0 100 100'><clipPath id='in'>"
                + "<path d='M10 10H90V90H10zM30 30H70V70H30z' clip-rule='evenodd'/>"
                + "<circle cx='50' cy='50' r='9'/></clipPath>";
        // A mask of the two shapes, and a clip path in it
        SVGPath path = Parse(clip + "<clipPath id='o' clip-path='url(#in)'><rect width='60' height='100'/></clipPath>"
                + "<rect width='100' height='100' clip-path='url(#o)'/></svg>").paths[0];
        Assert.Equal(2, path.mask.Count);
        Assert.Single(Assert.Single(path.group).clips);
        Assert.Equal(20f, path.mask[0].operations[0].x);
        // A mask of a masked shape and another
        path = Parse(clip + "<clipPath id='o'><rect width='60' height='100' clip-path='url(#in)'/>"
                + "<rect x='80' width='20' height='99'/></clipPath>"
                + "<rect width='100' height='100' clip-path='url(#o)'/></svg>").paths[0];
        Assert.Equal(2, path.mask.Count);
        Assert.Equal(2, path.mask[0].mask.Count);
        Assert.Equal(20f, path.mask[0].mask[0].operations[0].x);
    }

    [Fact]
    public void TheStrokeAtTheEdgeIsCutOff() {
        foreach ((string shape, bool cut) in new[] {
            ("<path d='M50 5V95' stroke-width='9'/>", false),
            ("<path d='M50 5V95' stroke-width='12'/>", true),
            ("<path d='M35 60L50 8L65 60' fill='none' stroke-width='7'/>", true),    // Its miter
            ("<path d='M35 60L50 8L65 60' fill='none' stroke-width='7' stroke-linejoin='round'/>", false),
            ("<path d='M50 50L95 95' stroke-width='8'/>", false),
            ("<path d='M50 50L95 95' stroke-width='8' stroke-linecap='square'/>", true),
            ("<g transform='scale(10 1)'><path d='M9 20V80' stroke-width='4'/></g>", true),     // Its pen
            ("<text x='20' y='30' font-size='12' stroke-width='2'>a</text>", false),
            ("<text x='20' y='30' font-size='12' stroke-width='30' stroke-linejoin='round'>a</text>", true),
        }) {
            string content = SVGImageTest.DrawAsItIs("<svg width='100' height='100' stroke='red'>" + shape + "</svg>");
            Assert.True(content.Contains("0 792 m\n100 792 l\n100 692 l\n0 692 l\nW\n") == cut, shape + ": " + content);
        }
    }

    [Fact]
    public void TheFontSizeIsReadBeforeWhatIsOfIt() {
        foreach (string attributes in new string[] {"stroke-width='1em' font-size='20'",
                "font-size='20' stroke-width='1em'", "style='stroke-width:1em;font-size:20px'",
                "style='stroke-width:1em;font:20px a'"}) {
            Assert.Equal(20f, Image("<path d='M0 0H9' stroke='red' " + attributes + "/>").paths[0].strokeWidth);
        }
        foreach ((string value, float want) in new[] {
            ("2rem", 32f), ("3ex", 15f), ("larger", 12f), ("smaller", 10f/1.2f), ("xxx-large", 48f), ("2em", 20f),
        }) {
            float size;
            Assert.True(SVGState.ParseFontSize(value, 10f, out size), value);
            Assert.Equal(want, size);
        }
    }

    [Fact]
    public void TheTransformOriginInTheBoxOfAShape() {
        const string rect = "<rect x='20' y='20' width='40' height='20' transform='scale(2)' ";
        DrawsAll(rect + "style='transform-box:fill-box;transform-origin:center'/>",
                "0 782 m\n80 782 l\n80 742 l\n0 742 l\n");
        DrawsAll(rect + "transform-box='fill-box'/>",
                "40 752 m\n120 752 l\n120 712 l\n40 712 l\n");     // It is no attribute
    }

    [Fact]
    public void TheSelectorsForTheCopyOfAUse() {
        const string use = "<use href='#r'/>";
        DrawsNone("<style>g rect{fill:red}</style><defs><g><rect id='r' width='9' height='9'/></g></defs>" + use, RED);
        DrawsAll("<style>g rect{fill:red}</style><defs><g id='r'><rect width='9' height='9'/></g></defs>" + use, RED);
        // What it names is where it is in the file
        DrawsAll("<style>.d circle{fill:red}</style><defs class='d'><g id='r'><marker id='m' overflow='visible'>"
                + "<circle r='5'/></marker><path d='M20 20H40' stroke='blue' marker-end='url(#m)'/></g></defs>" + use,
                RED);
    }

    [Fact]
    public void TheLinesOfATextFadeWithIt() {
        SVGPath path = Image("<g opacity='0.5'><text y='20' opacity='0.5' "
                + "text-decoration='underline'>a<tspan>b</tspan></text></g>").paths[0];
        float alpha = path.opacity;
        while (path.group != null) {
            path = path.group[0];
            if (path.group != null) {
                alpha *= path.opacity;
            }
        }
        foreach (SVGText.Run run in path.text.runs) {
            Assert.Equal(0.25f, (float) (alpha*run.lines[0].alpha));
            Assert.Equal(run.fillAlpha, run.lines[0].alpha);
        }
    }

    [Fact]
    public void TheMarkerAtTheStartOfAClosedPath() {
        List<double[]> vertices = SVGReader.Vertices(Image("<path d='M10 10H50V50H10Z'/>").paths[0].operations);
        Assert.Equal(-45.0, vertices[0][2]);
        Assert.Equal(-45.0, vertices[4][2]);
    }

    [Fact]
    public void TheNumbersOfPDFA1() {
        foreach (string shape in new string[] {
            "<path d='M0 0H9' stroke='red' stroke-width='40000.5'/>",
            "<path d='M0 0H9' stroke='red' stroke-dasharray='40000.5 3'/>",
            "<text x='-40000.5'>a</text>",
            "<pattern id='p' width='50000.5' height='50000.5' patternUnits='userSpaceOnUse'>"
                    + "<rect width='9' height='9'/></pattern><rect width='9' height='9' fill='url(#p)'/>",
            "<linearGradient id='g' gradientUnits='userSpaceOnUse' x1='-40000.5' x2='40000.5'><stop stop-color='red'/>"
                    + "<stop offset='1'/></linearGradient><rect width='9' height='9' fill='url(#g)'/>",
        }) {
            string pdf = SVGMaskTest.MaskPDF(shape, Compliance.PDF_A_1B)[1];
            Assert.False(pdf.Contains("40000.5") || pdf.Contains("50000.5"), shape);
        }
    }

    [Fact]
    public void AGradientThatIsMovedFarIsDrawnInPDFA1() {
        // As drawing programs write it: moved far, and its coordinates back
        string[] drawn = SVGMaskTest.MaskPDF("<radialGradient id='g' gradientUnits='userSpaceOnUse' "
                + "cx='1000' cy='1010' fx='1000' fy='1010' r='1' gradientTransform='matrix(50 0 0 50 -49950 -50450)'>"
                + "<stop/><stop offset='1' stop-color='red'/></radialGradient>"
                + "<rect width='100' height='100' fill='url(#g)'/>", Compliance.PDF_A_1B);
        Assert.Contains("50 0 0 -50 0 792 cm\n/Sh1 sh\n", drawn[0]);
        Assert.Contains("/Coords [ 1 1 0 1 1 1 ]", drawn[1]);
    }
}
}   // End of PDFjet.NET namespace
