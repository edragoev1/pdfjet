/*
 * SVGTextPath.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Text;

namespace PDFjet.NET {
/// <summary>
/// The path of a textPath element, in the user space of its text: its lines
/// and curves, each with how far along the path it starts.
/// </summary>
internal sealed class SVGCurve {
    internal List<Piece> pieces = new List<Piece>();
    internal double length = 0.0;
    internal double endX = 0.0;     // Where the text after the textPath goes on
    internal double endY = 0.0;
    internal double given = 0.0;    // The pathLength of the path, or 0

    // How many chords the length of a curve is measured along.
    private const int STEPS = 16;

    /// <summary>A line or a curve of the path.</summary>
    internal sealed class Piece {
        internal double[] x;        // A line has two points
        internal double[] y;
        internal bool line = false;
        internal double start = 0.0;    // How far along the path it starts
        internal double length = 0.0;   // How long it is

        // Returns how far along the curve each of its chords starts, and how
        // long the curve is.
        internal double[] Lengths() {
            double[] lengths = new double[STEPS + 1];
            double px = x[0];
            double py = y[0];
            for (int i = 1; i <= STEPS; i++) {
                double toX;
                double toY;
                double dx;
                double dy;
                At((double) i / (double) STEPS, out toX, out toY, out dx, out dy);
                lengths[i] = lengths[i - 1] + Distance(toX - px, toY - py);
                px = toX;
                py = toY;
            }
            return lengths;
        }

        // Returns the point of the piece at t, from 0 to 1, and the way it goes
        // there.
        internal void At(double t, out double px, out double py, out double dx, out double dy) {
            if (line) {
                dx = x[1] - x[0];
                dy = y[1] - y[0];
                px = x[0] + t*dx;
                py = y[0] + t*dy;
                return;
            }
            px = CubicAt(x[0], x[1], x[2], x[3], t, out dx);
            py = CubicAt(y[0], y[1], y[2], y[3], t, out dy);
        }
    }

    // Returns the path of the operations, or null for one of no length.
    internal static SVGCurve Of(List<PathOp> operations) {
        SVGCurve curve = new SVGCurve();
        double x = 0.0;
        double y = 0.0;
        double startX = 0.0;
        double startY = 0.0;
        foreach (PathOp op in operations) {
            double toX = (double) op.x;
            double toY = (double) op.y;
            if (op.cmd == 'M') {
                startX = toX;
                startY = toY;
            } else if (op.cmd == 'L') {
                curve.AddLine(x, y, toX, toY);
            } else if (op.cmd == 'C') {
                Piece piece = new Piece();
                piece.x = new double[] {x, (double) op.x1, (double) op.x2, toX};
                piece.y = new double[] {y, (double) op.y1, (double) op.y2, toY};
                piece.length = piece.Lengths()[STEPS];
                curve.Add(piece);
            } else if (op.cmd == 'Z') {
                toX = startX;
                toY = startY;
                curve.AddLine(x, y, toX, toY);
            }
            x = toX;
            y = toY;
        }
        curve.endX = x;
        curve.endY = y;
        if (curve.pieces.Count == 0 || double.IsInfinity(curve.length)) {
            return null;
        }
        return curve;
    }

    private void Add(Piece piece) {
        if (!(piece.length > 0.0) || double.IsInfinity(piece.length)) {
            return;     // Nothing can be on it, and it has no direction
        }
        piece.start = length;
        length += piece.length;
        pieces.Add(piece);
    }

    private void AddLine(double x, double y, double toX, double toY) {
        Piece piece = new Piece();
        piece.x = new double[] {x, toX};
        piece.y = new double[] {y, toY};
        piece.line = true;
        piece.length = Distance(toX - x, toY - y);
        Add(piece);
    }

    // Returns the length of the vector. Not SVGGradient.Hypot, whose last bit
    // can be another.
    internal static double Distance(double x, double y) {
        return Math.Sqrt(x*x + y*y);
    }

    private static double Mix(double a, double b, double t) {
        return a + t*(b - a);
    }

    // Returns the value of a cubic curve at t, and how fast it changes.
    internal static double CubicAt(double p0, double p1, double p2, double p3, double t, out double change) {
        double a = Mix(p0, p1, t);
        double b = Mix(p1, p2, t);
        double c = Mix(p2, p3, t);
        a = Mix(a, b, t);
        b = Mix(b, c, t);
        change = b - a;
        return Mix(a, b, t);
    }

    // Returns the point of the path that far along it, and the cosine and the
    // sine of the way it goes there. It returns false before its start and past
    // its end.
    internal bool At(double distance, out double x, out double y, out double cos, out double sin) {
        x = 0.0;
        y = 0.0;
        cos = 1.0;
        sin = 0.0;
        if (!(distance >= 0.0 && distance <= length)) {
            return false;
        }
        // The last piece that starts there or before
        int low = 0;
        int high = pieces.Count;
        while (low < high) {
            int middle = low + (high - low)/2;
            if (pieces[middle].start > distance) {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        Piece piece = pieces[low - 1];
        distance = Math.Min(distance - piece.start, piece.length);
        double t = distance / piece.length;
        if (!piece.line) {
            double[] lengths = piece.Lengths();
            int step = 1;
            while (step < STEPS && lengths[step] < distance) {
                step++;
            }
            double chord = lengths[step] - lengths[step - 1];
            t = (double) (step - 1) / (double) STEPS;
            if (chord > 0.0) {
                t += (distance - lengths[step - 1]) / chord / (double) STEPS;
            }
        }
        double dx;
        double dy;
        piece.At(t, out x, out y, out dx, out dy);
        if (dx == 0.0 && dy == 0.0) {
            // The end of a curve whose control point is there too
            double near = (t > 0.5) ? t - 1e-3 : t + 1e-3;
            double nearX;
            double nearY;
            piece.At(near, out nearX, out nearY, out dx, out dy);
        }
        double way = Distance(dx, dy);
        if (way > 0.0) {
            cos = dx / way;
            sin = dy / way;
        }
        return true;
    }
}

/// <summary>
/// A textPath element: its path, and how far along it its text starts.
/// </summary>
internal sealed class SVGTextCurve {
    internal readonly SVGCurve curve;
    internal readonly double start;

    internal SVGTextCurve(SVGCurve curve, double start) {
        this.curve = curve;
        this.start = start;
    }

    // What the path of a textPath is read once for.
    internal struct Key : IEquatable<Key> {
        private readonly XMLNode source;
        private readonly bool reversed;

        internal Key(XMLNode source, bool reversed) {
            this.source = source;
            this.reversed = reversed;
        }

        public bool Equals(Key other) {
            return source == other.source && reversed == other.reversed;
        }

        public override bool Equals(Object other) {
            return other is Key && Equals((Key) other);
        }

        public override int GetHashCode() {
            return 2*source.GetHashCode() + (reversed ? 1 : 0);
        }
    }
}

/// <summary>
/// A character of a text on a path, with the marks on it: where it starts, on
/// its baseline, which way it goes, its width, and how much wider than it is it
/// is drawn.
/// </summary>
internal sealed class SVGLetter {
    internal String text;
    internal double x;
    internal double y;
    internal double cos = 1.0;
    internal double sin = 0.0;
    internal float width;
    internal double stretch = 1.0;

    // Returns the matrix from the letter to the user space of its text, for
    // glyphs whose y goes down.
    internal double[] Matrix() {
        return new double[] {cos*stretch, sin*stretch, -sin, cos, x, y};
    }
}

/// <summary>
/// A string of a text and the text matrix it is drawn with.
/// </summary>
internal struct SVGTextPiece {
    internal readonly String text;
    internal readonly float[] matrix;

    internal SVGTextPiece(String text, float[] matrix) {
        this.text = text;
        this.matrix = matrix;
    }
}

internal sealed partial class SVGReader {
    // The paths of the textPath elements, null for none
    private readonly Dictionary<SVGTextCurve.Key, SVGCurve> curves = new Dictionary<SVGTextCurve.Key, SVGCurve>();

    // Returns the path of a textPath element and where its text starts on it,
    // or null for one with no path, whose text is not drawn: its path
    // attribute, or the shape its href names, with the transform of the shape.
    private SVGTextCurve TextCurve(XMLNode node, SVGState state) {
        bool reversed = SVGState.Trim(Attribute(node, "side")).Equals("right");
        String data = node.GetAttribute("path");
        XMLNode source = node;
        if (data == null) {
            source = ElementOf(Href(node));
            if (source == null) {
                return null;
            }
        }
        SVGTextCurve.Key key = new SVGTextCurve.Key(source, reversed);
        SVGCurve curve;
        if (!curves.TryGetValue(key, out curve)) {
            String name = "path";
            Dictionary<String, String> attributes = new Dictionary<String, String>();
            if (data != null) {
                attributes["d"] = data;
            } else {
                name = source.GetLocalName();
                attributes = Attributes(source, new List<String>());
            }
            SVGState path = new SVGState();
            path.viewport = state.viewport;
            List<PathOp> operations = ShapeOperations(name, attributes, path);
            double[] matrix = SVGState.ParseTransform(Attribute(attributes, "transform"), null);
            if (matrix != null) {
                SVGImage.Transform(matrix, operations);
            }
            if (reversed) {
                operations = Reversed(operations);
            }
            curve = SVGCurve.Of(operations);
            float given;
            if (curve != null && SVGState.ParseLength(Attribute(attributes, "pathLength"), out given) && given > 0f) {
                curve.given = (double) given;
            }
            curves[key] = curve;
        }
        if (curve == null) {
            return null;
        }
        double start = 0.0;
        String offset = SVGState.Trim(Short(Attribute(node, "startOffset")));
        if (offset.EndsWith("%", StringComparison.Ordinal)) {
            double value;
            if (SVGState.ParseNumber(offset.Substring(0, offset.Length - 1), false, out value)) {
                start = value/100.0*curve.length;
            }
        } else {
            double value = TextLength(offset, state);
            if (!double.IsNaN(value)) {
                start = value;
                if (curve.given > 0.0) {
                    start = value*curve.length/curve.given;
                }
            }
        }
        if (double.IsInfinity(start) || double.IsNaN(start)) {
            start = 0.0;
        }
        return new SVGTextCurve(curve, start);
    }

}

public partial class SVGImage {
    // Returns what is drawn of the run on the page: its characters, or each of
    // its letters placed one by one.
    private List<SVGTextPiece> TextPieces(SVGText text, SVGText.Run run, Page page) {
        if (run.letters == null) {
            return new List<SVGTextPiece> {new SVGTextPiece(SVGText.Text(run),
                    TextMatrix(text.matrix, (double) run.px, (double) run.py, page))};
        }
        List<SVGTextPiece> pieces = new List<SVGTextPiece>(run.letters.Count);
        foreach (SVGLetter letter in run.letters) {
            double[] m = SVGState.Multiply(text.matrix, letter.Matrix());
            m[4] = 0.0;
            m[5] = 0.0;
            float[] matrix = TextMatrix(m, 0.0, 0.0, page);
            // Where it starts, as a run that is not on a path
            float[] at = TextMatrix(text.matrix, letter.x, letter.y, page);
            matrix[4] = at[4];
            matrix[5] = at[5];
            pieces.Add(new SVGTextPiece(letter.text, matrix));
        }
        return pieces;
    }
}
}   // End of PDFjet.NET namespace
