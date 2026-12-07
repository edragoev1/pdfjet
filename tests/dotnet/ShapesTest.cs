/*
 * ShapesTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using Xunit;

namespace PDFjet.NET {
/// <summary>Line, Rect, Arc, Path, RadioButton and CheckBox locations and corners.</summary>
public class ShapesTest {
    private static Page NewPage() {
        return new Page(TestSupport.NewPDF(), Letter.PORTRAIT);
    }

    [Fact]
    public void LineSetLocationMovesTheWholeLine() {
        Line line = new Line(10f, 10f, 50f, 30f).SetLocation(100f, 100f);
        Assert.Equal(100f, line.GetStartPoint().GetX());
        Assert.Equal(100f, line.GetStartPoint().GetY());
        Assert.Equal(140f, line.GetEndPoint().GetX());
        Assert.Equal(120f, line.GetEndPoint().GetY());
        TestSupport.AssertXY(140f, 120f, line.DrawOn(NewPage()));
    }

    [Fact]
    public void RectScaleByKeepsTheLocation() {
        TestSupport.AssertXY(70f, 100f, new Rect(10f, 20f, 30f, 40f).ScaleBy(2f).DrawOn(NewPage()));
    }

    // The content of a rect 20 high with the corner radius, drawn on a page of its own.
    private static string RoundRect(float radius) {
        Page page = new Page(TestSupport.NewPDF(), Letter.PORTRAIT);
        Rect rect = new Rect(10f, 20f, 100f, 20f);
        rect.SetCornerRadius(radius);
        rect.SetBorderColor(Color.black);
        rect.DrawOn(page);
        return TestSupport.Content(page);
    }

    [Fact]
    public void RectACornerRadiusOverHalfTheShorterSideIsDrawnAsHalfOfIt() {
        // A radius of 30 is drawn as one of 10, a pill, rather than with the
        // sides turned back as crossed loops.
        Assert.Equal(RoundRect(10f), RoundRect(30f));
    }

    [Fact]
    public void ArcDrawOnReturnsTheBottomRightCornerOfItsCircle() {
        Arc arc = new Arc().SetLocation(100f, 100f).SetRadius(20f).SetStartAngle(0f).SetSweep(90f);
        TestSupport.AssertXY(120f, 120f, arc.DrawOn(NewPage()));
    }

    [Fact]
    public void PathSetLocationSetsTheOffsetInsteadOfAddingToIt() {
        Path path = new Path().Add(new Point(0f, 0f)).Add(new Point(10f, 20f));
        path.SetLocation(5f, 5f);
        path.SetLocation(5f, 5f);
        TestSupport.AssertXY(15f, 25f, path.DrawOn(NewPage()));
    }

    [Fact]
    public void RadioButtonAndCheckBoxCorners() {
        Page page = NewPage();
        Font font = TestSupport.Helvetica(page.pdf);
        RadioButton radio = new RadioButton(font, "rb");
        radio.SetLocation(1f, 2f);
        TestSupport.AssertXY(45.184f, 15.872f, radio.DrawOn(page));
        TestSupport.AssertXY(47.188f, 15.872f, new CheckBox(font, "cb").SetLocation(1f, 2f).DrawOn(page));
    }

    [Fact]
    public void ColorsAreSetAsAnIntOrAsAnArray() {
        PDF pdf = TestSupport.NewPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        new Line(10f, 10f, 50f, 10f).SetStrokeColor(Color.red).DrawOn(page);
        new Line(10f, 20f, 50f, 20f).SetStrokeColor(new float[] {0f, 0f, 1f}).DrawOn(page);
        Path path = new Path();
        path.Add(new Point(10f, 30f));
        path.Add(new Point(50f, 30f));
        path.SetStrokeColor(new float[] {0f, 1f, 0f}).DrawOn(page);
        string content = TestSupport.Content(page);
        Assert.Contains("1 0 0 RG", content);
        Assert.Contains("0 0 1 RG", content);
        Assert.Contains("0 1 0 RG", content);
    }

    // An arc that starts at the end of a line finds its center and its start
    // angle with the precision of Go's port, double where Go computes in
    // double: in float, 4 of 2,000 random arcs were drawn a hundredth apart
    // (review of 11 October 2026, #25). The expected paths are Go's.
    [Fact]
    public void AnArcAtTheEndOfALineIsDrawnAsTheGoPortDrawsIt() {
        PDF pdf = TestSupport.NewPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        new Arc().SetRadiusX(158.77583f).SetRadiusY(189.22208f)
                .SetStartAngle(-28.21344f).SetSweep(186.41852f)
                .SetStartPointToEndOf(new Line(2.7493358f, 91.162384f, 462.71942f, 1.1617184f))
                .SetStrokeColor(0x000000).SetLocation(487.1806f, 508.14288f).DrawOn(page);
        Assert.Contains("650.51 662.6 657.22 587.87 632.4 524.28 c\n", TestSupport.Content(page));

        page = new Page(pdf, Letter.PORTRAIT);
        new Arc().SetRadiusX(151.92659f).SetRadiusY(46.18809f)
                .SetStartAngle(23.969238f).SetSweep(100.79004f)
                .SetStartPointToEndOf(new Line(21.53635f, 363.53027f, 226.3573f, 534.09174f))
                .SetStrokeColor(0x000000).SetLocation(7.1584225f, 76.66633f).DrawOn(page);
        Assert.Contains("226.36 257.91 m\n", TestSupport.Content(page));
    }

    // An Arc, and so an Ellipse, given a stroke width and no color is drawn a
    // black line of that width: it was drawn 0 wide, a hairline, whatever the
    // width; with no width it is 0.5 points wide, as every line PDFjet draws.
    [Fact]
    public void AnArcOfAWidthAndNoColorIsDrawnThatWide() {
        foreach (Arc arc in new Arc[] {new Arc(), new Ellipse()}) {
            PDF pdf = TestSupport.NewPDF();
            Page page = new Page(pdf, Letter.PORTRAIT);
            arc.SetLocation(100f, 100f).SetRadius(40f).SetSweep(270f).SetStrokeWidth(4f).DrawOn(page);
            Assert.Contains("\n4 w\n", TestSupport.Content(page));
        }
        PDF pdf2 = TestSupport.NewPDF();
        Page page2 = new Page(pdf2, Letter.PORTRAIT);
        new Arc().SetLocation(100f, 100f).SetRadius(40f).SetSweep(90f).DrawOn(page2);
        Assert.Contains("\n0.5 w\n", TestSupport.Content(page2));
        Assert.DoesNotContain(" d\n", TestSupport.Content(page2));
        // And dashed when it has a dash (review of 12 October 2026, R21)
        Page page3 = new Page(pdf2, Letter.PORTRAIT);
        new Arc().SetLocation(100f, 100f).SetRadius(40f).SetSweep(120f).SetStrokeWidth(3f)
                .SetStrokeDashPattern("[6 3] 0").DrawOn(page3);
        Assert.Contains("[6 3] 0 d\n", TestSupport.Content(page3));
    }

    // An Arc and an Ellipse of a stroke color and no width are 0.5 points wide,
    // as every line PDFjet draws: they were 0 wide, the hairline of the device.
    [Fact]
    public void AnArcAndAnEllipseAreHalfAPointWideUnlessSet() {
        foreach (Arc arc in new Arc[] {new Arc().SetSweep(90f), new Ellipse()}) {
            Page page = NewPage();
            arc.SetLocation(100f, 100f).SetRadius(40f).SetStrokeColor(Color.red).DrawOn(page);
            Assert.Contains("\n0.5 w\n", TestSupport.Content(page));
        }
    }

    // An elliptical arc started at the end of a slanted line starts there: the
    // angle of the point from the center was taken for the parameter of the
    // ellipse, and the arc started 13 points away.
    [Fact]
    public void AnEllipticalArcStartsAtTheEndOfItsLine() {
        foreach (float sweep in new float[] {90f, -90f}) {
            Page page = NewPage();
            new Arc().SetStartPointToEndOf(new Line(0f, 0f, 100f, 100f))
                    .SetRadiusX(50f).SetRadiusY(20f).SetSweep(sweep).DrawOn(page);
            string content = TestSupport.Content(page);
            int i = content.IndexOf(" m\n", System.StringComparison.Ordinal);
            Assert.True(i != -1, content);
            string[] xy = content.Substring(content.LastIndexOf('\n', i) + 1, i - content.LastIndexOf('\n', i) - 1)
                    .Split(' ');
            Assert.InRange(float.Parse(xy[0], System.Globalization.CultureInfo.InvariantCulture), 99.98f, 100.02f);
            Assert.InRange(float.Parse(xy[1], System.Globalization.CultureInfo.InvariantCulture), 691.98f, 692.02f);
        }
    }
}
}
