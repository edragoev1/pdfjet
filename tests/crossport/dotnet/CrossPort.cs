/**
 * CrossPort.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text;

namespace PDFjet.NET {
/// <summary>
/// The C# port's side of the cross-port check,
/// tests/crossport/check-crossport.sh: the shapes of tests/crossport/go, drawn
/// with the same random numbers, and the content of each page written.
///
///     dotnet CrossPort.dll SEED CASES OUT
/// </summary>
public class CrossPort {
    // SplitMix64, which every port computes the same.
    private ulong state;

    private CrossPort(ulong seed) {
        this.state = seed;
    }

    private ulong Next() {
        unchecked {
            state += 0x9E3779B97F4A7C15UL;
            ulong z = state;
            z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9UL;
            z = (z ^ (z >> 27)) * 0x94D049BB133111EBUL;
            return z ^ (z >> 31);
        }
    }

    // A number from lo up to hi, of 24 bits, which a float holds exactly.
    private float Between(float lo, float hi) {
        float unit = (float) (Next() >> 40) / 16777216f;
        return lo + unit * (hi - lo);
    }

    // A whole number from 0 up to n.
    private int Below(int n) {
        return (int) (Next() % (ulong) n);
    }

    private int Color() {
        return Below(0x1000000);
    }

    // A number from lo up to hi, and one time in two hundred a number no page
    // holds: NaN, an infinity or a huge one.
    private float Place(float lo, float hi) {
        if (Below(200) == 0) {
            switch (Below(5)) {
            case 0:
                return float.NaN;
            case 1:
                return float.PositiveInfinity;
            case 2:
                return float.NegativeInfinity;
            case 3:
                return 1e30f;
            default:
                return -1e30f;
            }
        }
        return Between(lo, hi);
    }

    // A dash pattern.
    private string Dash() {
        int on = 1 + Below(9);
        int off = 1 + Below(9);
        return "[" + on.ToString(CultureInfo.InvariantCulture) + " "
                + off.ToString(CultureInfo.InvariantCulture) + "] 0";
    }

    // The start of the message of a document that failed before it completed.
    private const string EARLIER = "The PDF was not completed because of an earlier error: ";

    public static void Main(string[] args) {
        ulong seed = ulong.Parse(args[0], CultureInfo.InvariantCulture);
        int cases = int.Parse(args[1], CultureInfo.InvariantCulture);
        using (Stream output = new BufferedStream(new FileStream(args[2], FileMode.Create))) {
            for (int i = 0; i < cases; i++) {
                byte[] header = Encoding.ASCII.GetBytes("case " + i.ToString(CultureInfo.InvariantCulture) + "\n");
                output.Write(header, 0, header.Length);
                byte[] content = new CrossPort(seed + (ulong) i).DrawCase();
                output.Write(content, 0, content.Length);
            }
        }
    }

    // Gives the arc a stroke width, a stroke color or none, a dash pattern or
    // none, a fill color or none, and a rotation.
    private void StyleArc(Arc arc) {
        arc.SetStrokeWidth(Between(0f, 10f));
        if (Below(2) == 0) {
            arc.SetStrokeColor(Color());
        }
        if (Below(2) == 0) {
            arc.SetStrokeDashPattern(Dash());
        }
        if (Below(2) == 0) {
            arc.SetFillColor(Color());
        }
        arc.SetRotation(Between(-360f, 360f));
    }

    // Draws the shapes of one case on a page of a document of its own, and
    // returns the content of the page, or "error: " and the message of the
    // first error when the document fails.
    private byte[] DrawCase() {
        try {
            PDF pdf = new PDF(new MemoryStream());
            Font font = new Font(pdf, CoreFont.HELVETICA);
            Page page = new Page(pdf, Letter.PORTRAIT);
            int shapes = 1 + Below(4);
            for (int k = 0; k < shapes; k++) {
                switch (Below(9)) {
                case 0: {
                    Arc arc = new Arc();
                    arc.SetLocation(Place(0f, 612f), Place(0f, 792f));
                    arc.SetRadiusX(Between(0f, 300f));
                    arc.SetRadiusY(Between(0f, 300f));
                    arc.SetStartAngle(Between(-720f, 720f));
                    arc.SetSweep(Between(-720f, 720f));
                    StyleArc(arc);
                    arc.DrawOn(page);
                    break;
                }
                case 1: {
                    // The whole of an ellipse, which a random sweep never is
                    Ellipse ellipse = new Ellipse();
                    ellipse.SetLocation(Place(0f, 612f), Place(0f, 792f));
                    ellipse.SetRadiusX(Between(0f, 300f));
                    ellipse.SetRadiusY(Between(0f, 300f));
                    StyleArc(ellipse);
                    ellipse.DrawOn(page);
                    break;
                }
                case 2: {
                    DonutChart chart = new DonutChart(font, font);
                    chart.SetLocation(Place(0f, 612f), Place(0f, 792f));
                    float outer = Between(1f, 200f);
                    chart.SetRadii(outer, Between(0f, outer));
                    int slices = 1 + Below(6);
                    for (int s = 0; s < slices; s++) {
                        chart.Add("s" + s.ToString(CultureInfo.InvariantCulture), Between(0f, 100f), Color());
                    }
                    chart.DrawOn(page);
                    break;
                }
                case 3: {
                    Path path = new Path();
                    int points = 2 + Below(6);
                    for (int p = 0; p < points; p++) {
                        float x = Place(0f, 612f);
                        float y = Place(0f, 792f);
                        if (p > 0 && p < points - 2 && Below(3) == 0) {
                            // A curve: its two control points and the point it ends at
                            path.Add(new Point(x, y, Point.CONTROL_POINT_C));
                            path.Add(new Point(Between(0f, 612f), Between(0f, 792f), Point.CONTROL_POINT_C));
                            path.Add(new Point(Between(0f, 612f), Between(0f, 792f)));
                            p += 2;
                        } else {
                            path.Add(new Point(x, y));
                        }
                    }
                    path.SetClosed(Below(2) == 0);
                    path.SetFillShape(Below(2) == 0);
                    path.SetStrokeWidth(Between(0f, 5f));
                    path.DrawOn(page);
                    break;
                }
                case 4: {
                    Line line = new Line(Place(0f, 612f), Place(0f, 792f), Place(0f, 612f), Place(0f, 792f));
                    line.SetStrokeWidth(Between(0f, 10f));
                    if (Below(2) == 0) {
                        line.SetStrokeColor(Color());
                    }
                    if (Below(2) == 0) {
                        line.SetStrokeDashPattern(Dash());
                    }
                    line.DrawOn(page);
                    break;
                }
                case 5: {
                    // A size below zero too, and rounded corners
                    Rect rect = new Rect(Place(0f, 612f), Place(0f, 792f), Between(-200f, 300f), Between(-200f, 300f));
                    if (Below(2) == 0) {
                        rect.SetCornerRadius(Between(0f, 50f));
                    }
                    if (Below(2) == 0) {
                        rect.SetFillColor(Color());
                    }
                    rect.SetBorderColor(Color());
                    rect.SetBorderWidth(Between(0f, 5f));
                    rect.DrawOn(page);
                    break;
                }
                case 6: {
                    // Every shape of a point, in the order of the enum in every port
                    Point point = new Point(Place(0f, 612f), Place(0f, 792f));
                    point.SetRadius(Between(0f, 20f));
                    point.SetShape((Shape) Below(14));
                    if (Below(2) == 0) {
                        point.SetFillColor(Color());
                    }
                    point.SetStrokeColor(Color());
                    point.DrawOn(page);
                    break;
                }
                case 7: {
                    DrawFrame(font, page);
                    break;
                }
                default: {
                    TextLine line = new TextLine(font, "Text " + k.ToString(CultureInfo.InvariantCulture));
                    line.SetFontSize(Between(4f, 40f));
                    line.SetLocation(Place(0f, 612f), Place(0f, 792f));
                    line.SetTextRotation(Below(361) - 180);
                    line.DrawOn(page);
                    break;
                }
                }
            }
            byte[] content = page.GetContent();
            pdf.Complete();
            byte[] withNewline = new byte[content.Length + 1];
            Array.Copy(content, withNewline, content.Length);
            withNewline[content.Length] = (byte) '\n';
            return withNewline;
        } catch (Exception e) {
            string message = e.Message;
            if (message.StartsWith(EARLIER, StringComparison.Ordinal)) {
                message = message.Substring(EARLIER.Length);
            }
            return Encoding.UTF8.GetBytes("error: " + message + "\n");
        }
    }

    // Flows paragraphs of random words through frames on the page: headings,
    // lists, joined text lines, words longer than a row, every alignment, with
    // SetWordProcessorLayout three times in four.
    private void DrawFrame(Font font, Page page) {
        float[] sizes = {8f, 12f, 12f, 12f, 20f, 32f};
        Alignment[] alignments = {Alignment.LEFT, Alignment.RIGHT, Alignment.CENTER, Alignment.JUSTIFY};
        List<Paragraph> paragraphs = new List<Paragraph>();
        int count = 1 + Below(8);
        for (int i = 0; i < count; i++) {
            Paragraph paragraph = new Paragraph();
            int lines = 1 + Below(3);
            for (int j = 0; j < lines; j++) {
                StringBuilder text = new StringBuilder();
                int words = Below(8);
                for (int k = 0; k < words; k++) {
                    int length = Below(12) == 0 ? 20 + Below(90) : 1 + Below(9);
                    if (k > 0) {
                        text.Append(' ');
                    }
                    for (int c = 0; c < length; c++) {
                        text.Append((char) ('a' + Below(26)));
                    }
                }
                if (j > 0 && Below(4) == 0) {
                    text.Insert(0, ' ');
                }
                TextLine line = new TextLine(font, text.ToString());
                line.SetFontSize(sizes[Below(6)]);
                if (j > 0 && Below(2) == 0) {
                    paragraph.AddJoined(line);
                } else {
                    paragraph.Add(line);
                }
            }
            if (Below(4) == 0) {
                paragraph.SetStructureType(StructElem.H2);
            }
            if (Below(3) == 0) {
                string label = Below(2) == 0 ? (1 + Below(3)).ToString(CultureInfo.InvariantCulture) + "." : "-";
                paragraph.SetListLabel(new TextLine(font, label), Between(0f, 60f));
            }
            paragraph.SetTextAlignment(alignments[Below(4)]);
            paragraphs.Add(paragraph);
        }
        TextFrame frame = new TextFrame(paragraphs);
        frame.SetWidth(Between(20f, 300f));
        if (Below(3) == 0) {
            frame.SetLineSpacing(Between(0.8f, 3f));
        }
        if (Below(4) == 0) {
            frame.SetParagraphGap(Between(0f, 20f));
        }
        frame.SetWordProcessorLayout(Below(4) != 0);
        frame.SetHeight(Between(10f, 300f));
        for (int i = 0; i < 8 && frame.HasMoreText(); i++) {
            float x = Between(0f, 500f);
            frame.SetLocation(x, Between(0f, 600f));
            switch (Below(4)) {
            case 0:
                frame.DrawOn(null);
                break;
            case 1:
                frame.Skip();
                break;
            case 2:
                frame.SetFirstRowAscent(frame.GetFirstRowAscent() + Between(0f, 10f));
                break;
            default:
                break;
            }
            frame.DrawOn(page);
        }
    }
}
}   // End of namespace PDFjet.NET
