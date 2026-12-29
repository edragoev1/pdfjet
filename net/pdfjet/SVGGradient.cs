/*
 * SVGGradient.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Text;

namespace PDFjet.NET {
// The gradients of an SVG file, drawn as the shadings of a PDF: a
// linearGradient as an axial shading (ShadingType 2) and a radialGradient as a
// radial one (ShadingType 3), of their stops joined by a stitching function
// (FunctionType 3) of exponential ones (FunctionType 2), as the SVG 1.1
// specification, chapter 13, and the PDF specification, ISO 32000-1, 8.7.4.5
// and 7.10, describe them. The fill of a shape is the shading painted with sh
// inside the shape as a clip, so that it is drawn the same in a page, a
// stamp or a page that was read.

/// <summary>
/// A stop of a gradient: where it is, from 0 to 1, its color and its opacity,
/// its stop-opacity times the alpha of its stop-color.
/// </summary>
internal class SVGStop {
    internal double offset = 0.0;
    internal int color = Color.black;
    internal double opacity = 1.0;
}

/// <summary>
/// What a shape is filled with by a gradient: the shading, as the entries of
/// its dictionary, and the matrix from the space of its coordinates to that of
/// the svg element; or, for a gradient that draws one color, solid, that color.
/// alpha is the opacity the fill is drawn with, the stops' one opacity, or
/// their mean when they differ and the fill is one color. When the opacities
/// of the stops of a shading differ, mask is the shading of them, in gray,
/// that fades the fill as a soft mask, and alpha 1.
/// </summary>
internal class SVGGradientFill {
    internal String shading = null;
    internal String mask = null;
    internal double[] matrix = SVGState.IDENTITY;
    internal bool solid = false;
    internal int color = 0;
    internal double alpha = 1.0;
    // Of a shading: the gradient and its geometry, from its start to its end
    internal SVGGradient gradient = null;
    internal double[] coords = null;
    // The geometry and the values of the shading, with its copies
    internal double[] spanCoords = null;
    internal double spanStart = 0.0;
    internal double spanEnd = 0.0;

    // Returns a copy, for other colors.
    internal SVGGradientFill Copy() {
        return (SVGGradientFill) MemberwiseClone();
    }
}

/// <summary>
/// A gradient as its element and the gradients its href names give it: its
/// geometry, in the attributes it names, its units, transform, spread and
/// stops.
/// </summary>
internal class SVGGradient {
    // The spreadMethod of a gradient: what is drawn past its ends.
    internal const int SPREAD_PAD = 0;
    internal const int SPREAD_REFLECT = 1;
    internal const int SPREAD_REPEAT = 2;

    // The most stops of a gradient that are read, and the most pieces of the
    // function of a shading: a gradient that repeats more is drawn padded.
    internal const int MAX_STOPS = 256;
    internal const int MAX_SHADING_PIECES = 4096;
    internal const int MAX_GRADIENT_COPIES = 512;

    // The most pieces of the shadings of an SVG image, those of its fades
    // counted too, and the most it has drawn before its gradients that reflect
    // or repeat are drawn padded: a small file of many shapes, each filled with
    // a gradient of many copies, would make a PDF of hundreds of megabytes. A
    // fill past the most is drawn in the mean color of its stops, as when it
    // has no shading.
    internal const int MAX_IMAGE_PIECES = 65536;
    internal const int MAX_IMAGE_COPYING = 32768;

    internal bool radial = false;
    internal bool userSpace = false;    // gradientUnits="userSpaceOnUse"
    internal float fontSize = 0f;       // Of its element, for a geometry in the units of it
    // x1, y1, x2, y2, or cx, cy, r, fx, fy, fr, as given
    internal Dictionary<String, String> geometry = new Dictionary<String, String>();
    internal double[] transform = SVGState.IDENTITY;
    internal String origin = "";        // Its transform-origin, or ""
    internal int spread = SPREAD_PAD;
    internal List<SVGStop> stops = null;

    // Returns a copy, for other colors, of the same stops until it has its own.
    internal SVGGradient Copy() {
        return (SVGGradient) MemberwiseClone();
    }

    // Reads a number or a percentage, 50% as 0.5; empty or not a number is
    // the given one.
    internal static double Fraction(String value, double given) {
        value = SVGState.Trim(value);
        bool percent = value.EndsWith("%", StringComparison.Ordinal);
        if (percent) {
            value = value.Substring(0, value.Length - 1);
        }
        if (value.Length == 0) {
            return given;
        }
        double v;
        if (!SVGState.ParseNumber(value, false, out v) || double.IsNaN(v) || double.IsInfinity(v)) {
            return given;
        }
        if (percent) {
            return v / 100.0;
        }
        return v;
    }

    // Returns how the shape of the operations, in the user space of the state,
    // is filled with the gradient, or null when it is not drawn with it: a
    // shape of no width or height for a gradient of objectBoundingBox, or a
    // transform that flattens it.
    //
    // spent is the number of pieces of the shadings of the image so far, which
    // the fill adds its own to.
    //
    // The context is what the gradient is of when it is not the shape itself,
    // whose bounding box and user space it is then in, or null.
    //
    // reach is how far from the shape is drawn, in its user space, for a
    // stroke: a reflected or repeated gradient goes as far.
    internal SVGGradientFill Fill(
            SVGState state, SVGContext context, List<PathOp> operations, double reach, ref int spent) {
        SVGGradientFill f = new SVGGradientFill();
        f.alpha = stops[0].opacity;
        double sum = 0.0;
        bool same = true;
        foreach (SVGStop stop in stops) {
            sum += stop.opacity;
            if (Math.Abs(stop.opacity - stops[0].opacity) > 1.0/512.0) {
                same = false;
            }
        }
        if (!same) {
            f.alpha = sum / (double) stops.Count;
        }
        // A gradient of one color and one opacity, of one stop or of stops of the
        // same color and opacity, is that color
        SVGStop last = stops[stops.Count - 1];
        bool oneColor = true;
        foreach (SVGStop stop in stops) {
            oneColor = oneColor && stop.color == last.color;
        }
        if (oneColor && same) {
            f.solid = true;
            f.color = last.color;
            return f;
        }
        // The space of the gradient's coordinates: the bounding box of the shape,
        // or the user space, and the gradientTransform in it
        double[] m = state.matrix;
        double w = state.viewport[0];
        double h = state.viewport[1];
        List<PathOp> around = operations;
        if (context != null && context.box != null) {
            m = context.state.matrix;
            around = context.box;
            w = context.state.viewport[0];
            h = context.state.viewport[1];
        }
        if (!userSpace) {
            double bx0;
            double by0;
            double bx1;
            double by1;
            if (!Bounds(around, out bx0, out by0, out bx1, out by1) || bx1 - bx0 <= 0.0 || by1 - by0 <= 0.0) {
                f.solid = true;
                f.color = last.color;
                f.alpha = 0.0;      // Nothing is drawn with it
                return f;
            }
            m = SVGState.Multiply(m, new double[] {bx1 - bx0, 0.0, 0.0, by1 - by0, bx0, by0});
            w = 1.0;
            h = 1.0;
        }
        if (origin.Length == 0) {
            m = SVGState.Multiply(m, transform);
        } else {
            SVGState shifted = state.Copy();
            shifted.viewport = new double[] {w, h};
            shifted.transform = transform;
            shifted.origin = origin;
            m = SVGState.Multiply(m, shifted.Transformed());
        }
        if (m[0]*m[3] - m[1]*m[2] == 0.0) {
            return null;
        }
        double diagonal = Math.Sqrt(w*w + h*h) / SQRT2;
        // The shape's points in the space of the gradient, for how far a reflected
        // or repeated gradient has to go
        double[] inverse = Inverse(m);
        List<double[]> points = null;
        if (spread != SPREAD_PAD) {
            points = Corners(operations, reach, SVGState.Multiply(inverse, state.matrix));
        }
        double[] coords;
        double t0 = 0.0;
        double t1 = 1.0;
        if (radial) {
            double cx = Value("cx", "50%", w);
            double cy = Value("cy", "50%", h);
            double r = Value("r", "50%", diagonal);
            double fx = cx;
            double fy = cy;
            if (geometry.ContainsKey("fx")) {
                fx = Value("fx", "50%", w);
            }
            if (geometry.ContainsKey("fy")) {
                fy = Value("fy", "50%", h);
            }
            double fr = Value("fr", "0%", diagonal);
            if (r <= 0.0) {
                f.solid = true;
                f.color = last.color;
                f.alpha = last.opacity;
                return f;
            }
            fr = Math.Max(0.0, fr);
            if (fr == r && fx == cx && fy == cy) {
                r = r*1.0001;       // An edge between the first color and the last
            }
            // A repeat to the farthest point, when the focal circle is inside the
            // last one, so that the circles grow faster than they move
            double moved = Hypot(cx - fx, cy - fy);
            double grows = r - fr;
            if (points != null && grows > moved) {
                double far = 0.0;
                foreach (double[] p in points) {
                    far = SVGBox.Most(far, Hypot(p[0] - fx, p[1] - fy));
                }
                t1 = Math.Max(1.0, Math.Ceiling((far + fr)/(grows - moved)));
            }
            f.coords = new double[] {fx, fy, fr, cx, cy, r};
            coords = new double[] {
                fx + t0*(cx - fx), fy + t0*(cy - fy), fr + t0*(r - fr),
                fx + t1*(cx - fx), fy + t1*(cy - fy), fr + t1*(r - fr)};
        } else {
            double x1 = Value("x1", "0%", w);
            double y1 = Value("y1", "0%", h);
            double x2 = Value("x2", "100%", w);
            double y2 = Value("y2", "0%", h);
            double dx = x2 - x1;
            double dy = y2 - y1;
            double length = dx*dx + dy*dy;
            if (length == 0.0) {
                f.solid = true;
                f.color = last.color;
                f.alpha = last.opacity;
                return f;
            }
            if (points == null) {
                // A stop with another at the same end is what is before it, or past it
                int n = stops.Count;
                if (n > 1 && stops[0].offset == 0.0 && stops[1].offset == 0.0) {
                    t0 = -1.0;
                }
                if (n > 1 && stops[n - 1].offset == 1.0 && stops[n - 2].offset == 1.0) {
                    t1 = 2.0;
                }
            } else {
                double lo = double.PositiveInfinity;
                double hi = double.NegativeInfinity;
                foreach (double[] p in points) {
                    double t = ((p[0] - x1)*dx + (p[1] - y1)*dy) / length;
                    lo = SVGBox.Least(lo, t);
                    hi = SVGBox.Most(hi, t);
                }
                t0 = Math.Min(0.0, Math.Floor(lo));
                t1 = Math.Max(1.0, Math.Ceiling(hi));
            }
            f.coords = new double[] {x1, y1, x2, y2};
            coords = new double[] {x1 + t0*dx, y1 + t0*dy, x1 + t1*dx, y1 + t1*dy};
        }
        // A matrix that moves far, as that of a drawing program does, moves less
        // from the point that it takes to the corner of the image: PDF/A-1 has
        // numbers up to 32767
        if (SVGBox.Most(Math.Abs(m[4]), Math.Abs(m[5])) > 1000.0
                && SVGBox.Most(Math.Abs(inverse[4]), Math.Abs(inverse[5])) < 1e9) {
            m[4] = 0.0;
            m[5] = 0.0;
            foreach (double[] ends in new double[][] {coords, f.coords}) {
                int second = ends.Length / 2;
                ends[0] -= inverse[4];
                ends[1] -= inverse[5];
                ends[second] -= inverse[4];
                ends[second + 1] -= inverse[5];
            }
        }
        // Coordinates a PDF cannot hold are smaller ones, and the matrix larger
        double largest = 0.0;
        foreach (double value in coords) {
            largest = SVGBox.Most(largest, Math.Abs(value));
        }
        if (largest > 32000.0) {    // In PDF/A-1 too
            double factor = largest / 1000.0;
            foreach (double[] ends in new double[][] {coords, f.coords}) {
                for (int i = 0; i < ends.Length; i++) {
                    ends[i] /= factor;
                }
            }
            m = SVGState.Multiply(m, new double[] {factor, 0.0, 0.0, factor, 0.0, 0.0});
        }
        double pieces = (t1 - t0)*(double) (stops.Count + 1);
        if (t1 - t0 > MAX_GRADIENT_COPIES || !(pieces <= MAX_SHADING_PIECES)) {
            return PaddedFill(state, context, operations, ref spent);
        }
        if (!same) {
            pieces = pieces*2.0;    // The mask, as many pieces again
        }
        if (spread != SPREAD_PAD && (double) spent + pieces > MAX_IMAGE_COPYING) {
            return PaddedFill(state, context, operations, ref spent);
        }
        if ((double) spent + pieces > MAX_IMAGE_PIECES) {
            return null;
        }
        spent += (int) pieces;
        f.spanCoords = coords;
        f.spanStart = t0;
        f.spanEnd = t1;
        f.shading = ShadingDictionary(coords, t0, t1, false);
        if (!same) {
            f.mask = ShadingDictionary(coords, t0, t1, true);
            f.alpha = 1.0;
        }
        f.matrix = m;
        f.gradient = this;
        return f;
    }

    // The square root of 2, as Go's math.Sqrt2 is.
    private const double SQRT2 = 1.4142135623730951;

    // Returns a coordinate of the geometry: a fraction of the bounding box for
    // objectBoundingBox, and for userSpaceOnUse a length, or a percentage of
    // the whole, the width, the height or the diagonal of the viewport.
    private double Value(String name, String given, double whole) {
        String text;
        if (!geometry.TryGetValue(name, out text)) {
            text = given;
        }
        text = SVGState.Trim(text);
        if (!userSpace) {
            return Fraction(text, Fraction(given, 0.0));
        }
        if (text.EndsWith("%", StringComparison.Ordinal)) {
            return Fraction(text, 0.0) * whole;
        }
        double own;
        if (SVGState.IsInFontUnits(text) && SVGState.Length(text, whole, fontSize, out own)) {
            return own;
        }
        float length;
        if (!SVGState.ParseLength(text, out length)) {
            return Fraction(given, 0.0) * whole;
        }
        return (double) length;
    }

    // Fill for a gradient whose reflections or repeats would be too many to
    // draw: it is drawn padded instead.
    private SVGGradientFill PaddedFill(
            SVGState state, SVGContext context, List<PathOp> operations, ref int spent) {
        SVGGradient padded = (SVGGradient) MemberwiseClone();
        padded.spread = SPREAD_PAD;
        return padded.Fill(state, context, operations, 0.0, ref spent);
    }

    // How many pieces each part of a gradient in linear RGB is drawn in, as a
    // PDF mixes its colors in sRGB.
    internal const int LINEAR_STEPS = 16;

    // Returns the stops with those between them that mix their colors in linear
    // RGB.
    internal static List<SVGStop> LinearStops(List<SVGStop> stops) {
        int steps = Math.Min(LINEAR_STEPS, Math.Max(1, MAX_STOPS/stops.Count));
        List<SVGStop> all = new List<SVGStop>(stops.Count*steps);
        for (int i = 0; i < stops.Count; i++) {
            SVGStop stop = stops[i];
            if (i > 0 && stop.offset > stops[i - 1].offset && stop.color != stops[i - 1].color) {
                SVGStop from = stops[i - 1];
                for (int k = 1; k < steps; k++) {
                    double part = (double) k / (double) steps;
                    SVGStop mixed = new SVGStop();
                    mixed.color = 0;
                    mixed.offset = from.offset + part*(stop.offset - from.offset);
                    mixed.opacity = from.opacity + part*(stop.opacity - from.opacity);
                    for (int shift = 16; shift >= 0; shift -= 8) {
                        double a = SVGColorStep.Channel(from.color >> shift & 0xFF, true);
                        double b = SVGColorStep.Channel(stop.color >> shift & 0xFF, true);
                        mixed.color = mixed.color << 8 | SVGColorStep.ChannelOf(a + part*(b - a), true);
                    }
                    all.Add(mixed);
                }
            }
            all.Add(stop);
        }
        return all;
    }

    // A piece of the function of a shading: from where to where, and the
    // stops at its ends.
    private class Piece {
        internal double from;
        internal double to;
        internal SVGStop s0;
        internal SVGStop s1;

        internal Piece(double from, double to, SVGStop s0, SVGStop s1) {
            this.from = from;
            this.to = to;
            this.s0 = s0;
            this.s1 = s1;
        }
    }

    // Writes the entries of the shading of the gradient, of the coordinates
    // and the values t0 to t1 of its function: the stops from 0 to 1, and,
    // past them, their copies for a gradient that reflects or repeats, each
    // copy a value of t long. The shading is of the stops' colors, or,
    // opacity, of their opacities, in gray. Its tokens are separated by
    // spaces, as the resources of a page that was read are read.
    internal String ShadingDictionary(double[] coords, double t0, double t1, bool opacity) {
        List<Piece> pieces = new List<Piece>();
        for (double k = t0; k < t1; k++) {
            if (spread == SPREAD_PAD && k != 0.0) {
                SVGStop stop = (k > 0.0) ? stops[stops.Count - 1] : stops[0];
                pieces.Add(new Piece(k, k + 1.0, stop, stop));
                continue;
            }
            bool reflected = spread == SPREAD_REFLECT && ((long) Math.Abs(k)) % 2 == 1;
            // The stops, from 0 to 1, the first color before the first stop and the
            // last one after the last
            List<SVGStop> all = new List<SVGStop>(stops.Count + 2);
            if (stops[0].offset > 0.0) {
                SVGStop first = new SVGStop();
                first.offset = 0.0;
                first.color = stops[0].color;
                first.opacity = stops[0].opacity;
                all.Add(first);
            }
            all.AddRange(stops);
            SVGStop last = stops[stops.Count - 1];
            if (last.offset < 1.0) {
                SVGStop end = new SVGStop();
                end.offset = 1.0;
                end.color = last.color;
                end.opacity = last.opacity;
                all.Add(end);
            }
            for (int i = 0; i + 1 < all.Count; i++) {
                SVGStop a = all[i];
                SVGStop b = all[i + 1];
                if (b.offset <= a.offset) {
                    continue;   // A hard edge: the next piece starts in the next color
                }
                if (reflected) {
                    pieces.Add(new Piece(k + 1.0 - b.offset, k + 1.0 - a.offset, b, a));
                } else {
                    pieces.Add(new Piece(k + a.offset, k + b.offset, a, b));
                }
            }
        }
        if (spread == SPREAD_REFLECT) {
            // The pieces of a reflected copy run backwards: in order of where they start
            for (int i = 0, j = 0; i < pieces.Count; i = j) {
                for (j = i + 1; j < pieces.Count && pieces[j].from < pieces[j - 1].from; j++) {
                }
                for (int a = i, b = j - 1; a < b; a++, b--) {
                    Piece piece = pieces[a];
                    pieces[a] = pieces[b];
                    pieces[b] = piece;
                }
            }
        }
        StringBuilder buf = new StringBuilder(256 + pieces.Count*96);
        if (coords.Length == 4) {
            buf.Append("/ShadingType 2 ");
        } else {
            buf.Append("/ShadingType 3 ");
        }
        if (opacity) {
            buf.Append("/ColorSpace /DeviceGray /Coords [ ");
        } else {
            buf.Append("/ColorSpace /DeviceRGB /Coords [ ");
        }
        foreach (double v in coords) {
            Number(buf, v);
        }
        buf.Append("] /Domain [ ");
        Number(buf, t0);
        Number(buf, t1);
        buf.Append("] /Function << /FunctionType 3 /Domain [ ");
        Number(buf, t0);
        Number(buf, t1);
        buf.Append("] /Functions [ ");
        foreach (Piece p in pieces) {
            buf.Append("<< /FunctionType 2 /Domain [ 0 1 ] /C0 ");
            Value(buf, p.s0, opacity);
            buf.Append("/C1 ");
            Value(buf, p.s1, opacity);
            buf.Append("/N 1 >> ");
        }
        buf.Append("] /Bounds [ ");
        for (int i = 1; i < pieces.Count; i++) {
            Number(buf, pieces[i].from);
        }
        buf.Append("] /Encode [ ");
        for (int i = 0; i < pieces.Count; i++) {
            buf.Append("0 1 ");
        }
        buf.Append("] >> /Extend [ true true ]");
        return buf.ToString();
    }

    // Appends a number of the shading, with five decimals, and a space.
    private static void Number(StringBuilder buf, double v) {
        buf.Append(Encoding.ASCII.GetString(FastFloat.ToPreciseByteArray((float) v)));
        buf.Append(' ');
    }

    // Appends a value of the shading at a stop: the array of its red, green
    // and blue, or, opacity, of its opacity, in gray.
    private static void Value(StringBuilder buf, SVGStop stop, bool opacity) {
        buf.Append("[ ");
        if (opacity) {
            Number(buf, stop.opacity);
        } else {
            int c = stop.color;
            Number(buf, (double) ((c >> 16) & 0xFF) / 255.0);
            Number(buf, (double) ((c >> 8) & 0xFF) / 255.0);
            Number(buf, (double) (c & 0xFF) / 255.0);
        }
        buf.Append("] ");
    }

    // Returns the bounding box of the shape of the operations: of its points
    // and of the farthest reach of its curves, not of their control points.
    // Returns false for a shape without points.
    internal static bool Bounds(List<PathOp> operations,
            out double x0, out double y0, out double x1, out double y1) {
        x0 = double.PositiveInfinity;
        y0 = double.PositiveInfinity;
        x1 = double.NegativeInfinity;
        y1 = double.NegativeInfinity;
        double px = 0.0;
        double py = 0.0;
        foreach (PathOp op in operations) {
            if (op.cmd == 'M' || op.cmd == 'L') {
                x0 = SVGBox.Least(x0, (double) op.x);
                y0 = SVGBox.Least(y0, (double) op.y);
                x1 = SVGBox.Most(x1, (double) op.x);
                y1 = SVGBox.Most(y1, (double) op.y);
            } else if (op.cmd == 'C') {
                double ax;
                double bx;
                double ay;
                double by;
                CubicReach(px, (double) op.x1, (double) op.x2, (double) op.x, out ax, out bx);
                CubicReach(py, (double) op.y1, (double) op.y2, (double) op.y, out ay, out by);
                x0 = SVGBox.Least(x0, ax);
                y0 = SVGBox.Least(y0, ay);
                x1 = SVGBox.Most(x1, ax);
                y1 = SVGBox.Most(y1, ay);
                x0 = SVGBox.Least(x0, bx);
                y0 = SVGBox.Least(y0, by);
                x1 = SVGBox.Most(x1, bx);
                y1 = SVGBox.Most(y1, by);
            } else {
                continue;
            }
            px = (double) op.x;
            py = (double) op.y;
        }
        return x0 <= x1 && y0 <= y1;
    }

    // Returns the least and the greatest value of a cubic Bézier of the four
    // values, at its ends and where its derivative is zero.
    internal static void CubicReach(double p0, double p1, double p2, double p3, out double lo, out double hi) {
        lo = SVGBox.Least(p0, p3);
        hi = SVGBox.Most(p0, p3);
        // The derivative over 3: a t² + b t + c
        double a = -p0 + 3.0*p1 - 3.0*p2 + p3;
        double b = 2.0*p0 - 4.0*p1 + 2.0*p2;
        double c = p1 - p0;
        if (Math.Abs(a) < 1e-12) {
            if (b != 0.0) {
                double t = -c / b;
                if (t > 0.0 && t < 1.0) {
                    At(t, p0, p1, p2, p3, ref lo, ref hi);
                }
            }
            return;
        }
        double d = b*b - (4.0*a)*c;
        if (d < 0.0) {
            return;
        }
        double s = Math.Sqrt(d);
        foreach (double t in new double[] {(-b + s) / (2.0*a), (-b - s) / (2.0*a)}) {
            if (t > 0.0 && t < 1.0) {
                At(t, p0, p1, p2, p3, ref lo, ref hi);
            }
        }
    }

    // Widens lo and hi to the value of the cubic Bézier at t.
    private static void At(double t, double p0, double p1, double p2, double p3, ref double lo, ref double hi) {
        double u = 1.0 - t;
        double v = (u*u)*(u*p0) + (3.0*u)*(u*(t*p1)) + (3.0*u)*(t*(t*p2)) + (t*t)*(t*p3);
        lo = SVGBox.Least(lo, v);
        hi = SVGBox.Most(hi, v);
    }

    // Returns the points of the operations, their control points too, moved by
    // the matrix: a hull of the shape, for how far a gradient goes.
    internal static List<double[]> Corners(List<PathOp> operations, double reach, double[] m) {
        List<double[]> points = new List<double[]>(operations.Count*3);
        foreach (PathOp op in operations) {
            if (op.cmd == 'C') {
                AddCorners(points, reach, m, op.x1, op.y1);
                AddCorners(points, reach, m, op.x2, op.y2);
                AddCorners(points, reach, m, op.x, op.y);
            } else if (op.cmd == 'M' || op.cmd == 'L') {
                AddCorners(points, reach, m, op.x, op.y);
            }
        }
        return points;
    }

    // Adds the point moved by the matrix, or the corners as far as the reach from it.
    private static void AddCorners(List<double[]> points, double reach, double[] m, float x, float y) {
        if (reach == 0.0) {
            points.Add(Moved(m, (double) x, (double) y));
            return;
        }
        points.Add(Moved(m, (double) x - reach, (double) y - reach));
        points.Add(Moved(m, (double) x + reach, (double) y - reach));
        points.Add(Moved(m, (double) x - reach, (double) y + reach));
        points.Add(Moved(m, (double) x + reach, (double) y + reach));
    }

    // Returns the point moved by the matrix.
    private static double[] Moved(double[] m, double x, double y) {
        return new double[] {
            m[0]*x + m[2]*y + m[4],
            m[1]*x + m[3]*y + m[5]};
    }

    // Returns the inverse of a matrix, or the identity for one that flattens.
    internal static double[] Inverse(double[] m) {
        double det = m[0]*m[3] - m[1]*m[2];
        if (det == 0.0) {
            return SVGState.IDENTITY;
        }
        double a = m[3]/det;
        double b = -m[1]/det;
        double c = -m[2]/det;
        double d = m[0]/det;
        return new double[] {a, b, c, d, -(a*m[4] + c*m[5]), -(b*m[4] + d*m[5])};
    }

    // The length of the vector p, q, as Go's math.Hypot computes it: the
    // larger times the square root of 1 and the square of their ratio.
    internal static double Hypot(double p, double q) {
        p = Math.Abs(p);
        q = Math.Abs(q);
        if (double.IsInfinity(p) || double.IsInfinity(q)) {
            return double.PositiveInfinity;
        }
        if (double.IsNaN(p) || double.IsNaN(q)) {
            return double.NaN;
        }
        if (p < q) {
            double swap = p;
            p = q;
            q = swap;
        }
        if (p == 0.0) {
            return 0.0;
        }
        q = q / p;
        return p * Math.Sqrt(1.0 + q*q);
    }
}
}
