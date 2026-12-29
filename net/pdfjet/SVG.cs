/*
 * SVG.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.IO;
using System.Collections.Generic;
using System.Globalization;

namespace PDFjet.NET {
    /// <summary>Converts SVG path data to PDF path operations.</summary>
    internal class SVG {
        private static bool isCommand(char ch) {
            // Capital letter commands use absolute coordinates
            // Small letter commands use relative coordinates
            switch (ch) {
                case 'M':  // moveto
                case 'm':  // moveto (lowercase)
                case 'L':  // lineto
                case 'l':  // lineto (lowercase)
                case 'H':  // horizontal lineto
                case 'h':  // horizontal lineto (lowercase)
                case 'V':  // vertical lineto
                case 'v':  // vertical lineto (lowercase)
                case 'Q':  // quadratic curveto
                case 'q':  // quadratic curveto (lowercase)
                case 'T':  // smooth quadratic curveto
                case 't':  // smooth quadratic curveto (lowercase)
                case 'C':  // cubic curveto
                case 'c':  // cubic curveto (lowercase)
                case 'S':  // smooth cubic curveto
                case 's':  // smooth cubic curveto (lowercase)
                case 'A':  // elliptical arc
                case 'a':  // elliptical arc (lowercase)
                case 'Z':  // close path
                case 'z':  // close path (lowercase)
                    return true;
                default:
                    return false;
            }
        }

        // Returns true when the character separates the numbers of path data: the
        // white space of SVG 1.1 section 8.3.9, which is the white space of XML.
        // Path data is often written over several lines.
        internal static bool IsSpace(char ch) {
            return ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r';
        }

        // Returns how many numbers a command of path data takes, once or more
        // often.
        private static int ArgumentsOf(char command) {
            switch (command) {
                case 'M':
                case 'm':
                case 'L':
                case 'l':
                case 'T':
                case 't':
                    return 2;
                case 'H':
                case 'h':
                case 'V':
                case 'v':
                    return 1;
                case 'Q':
                case 'q':
                case 'S':
                case 's':
                    return 4;
                case 'C':
                case 'c':
                    return 6;
                case 'A':
                case 'a':
                    return 7;
                default:
                    return 0;
            }
        }

        // Returns where the text goes on after white space.
        private static int SkipSpaces(String text, int i) {
            while (i < text.Length && IsSpace(text[i])) {
                i++;
            }
            return i;
        }

        private static int SkipDigits(String text, int i) {
            while (i < text.Length && text[i] >= '0' && text[i] <= '9') {
                i++;
            }
            return i;
        }

        // Returns the end of the number that starts there, as SVG 1.1 section
        // 8.3.9 writes it: sign, digits, point and exponent, or the start when
        // none does. What follows may start another number, as in 10-3 and
        // 1.5.5, or be an error, as in 5px.
        private static int NumberEnd(String text, int start) {
            int first = start;
            if (first < text.Length && (text[first] == '-' || text[first] == '+')) {
                first++;
            }
            int end = SkipDigits(text, first);
            int count = end - first;
            if (end < text.Length && text[end] == '.') {
                int point = end;
                end = SkipDigits(text, point + 1);
                count += end - point - 1;
            }
            if (count == 0) {
                return start;
            }
            if (end < text.Length && (text[end] == 'e' || text[end] == 'E')) {
                first = end + 1;
                if (first < text.Length && (text[first] == '-' || text[first] == '+')) {
                    first++;
                }
                int last = SkipDigits(text, first);
                if (last > first) {
                    end = last;
                }
            }
            return end;
        }

        /// <summary>
        /// Parses SVG path data into path operations, one by one, each when its
        /// arguments are read, so that ToPDF converts each before the next is
        /// read: a list of all took ten times the memory of what is drawn. It
        /// ends at the first error, after what is before it, as browsers do.
        /// </summary>
        internal static IEnumerable<PathOp> GetOperations(String path) {
            int i = SkipSpaces(path, 0);
            while (i < path.Length && isCommand(path[i])) {
                PathOp op = new PathOp(path[i]);
                op.args = new List<String>();
                int count = ArgumentsOf(path[i]);
                i = SkipSpaces(path, i + 1);
                bool failed = false;
                while (count > 0) {
                    int argument = op.args.Count % count;
                    if (op.args.Count > 0 && argument == 0 && (i == path.Length || isCommand(path[i]))) {
                        break;
                    }
                    int end;
                    if (count == 7 && (argument == 3 || argument == 4)) {
                        // A flag of an arc is one character, which needs no
                        // separator from what follows: 10 10 0 0120 20
                        end = i;
                        if (i < path.Length && (path[i] == '0' || path[i] == '1')) {
                            end++;
                        }
                    } else {
                        end = NumberEnd(path, i);
                    }
                    if (end == i) {
                        failed = true;
                        op.args.RemoveRange(op.args.Count - argument, argument);
                        break;
                    }
                    op.args.Add(path.Substring(i, end - i));
                    i = SkipSpaces(path, end);
                    if (i < path.Length && path[i] == ',') {
                        i = SkipSpaces(path, i + 1);
                    }
                }
                if (failed && op.args.Count == 0) {
                    yield break;
                }
                yield return op;
                if (failed) {
                    yield break;
                }
            }
        }

        // Returns the numbers of a list, up to the first error, and in ok
        // whether there is none.
        internal static List<double> Points(String text, out bool ok) {
            List<double> numbers = new List<double>();
            int i = SkipSpaces(text, 0);
            bool comma = false;
            ok = false;
            while (i < text.Length) {
                int end = NumberEnd(text, i);
                double number;
                if (end == i || !SVGState.ParseNumber(text.Substring(i, end - i), false, out number)
                        || double.IsInfinity(number) || double.IsNaN(number)) {
                    return numbers;
                }
                numbers.Add(number);
                i = SkipSpaces(text, end);
                comma = i < text.Length && text[i] == ',';
                if (comma) {
                    i = SkipSpaces(text, i + 1);
                }
            }
            ok = !comma;
            return numbers;
        }

        // Returns the argument as a number, and refuses path data with one that is
        // not, such as "-." or "2.@5", or that is past the range of a float, in
        // words, as the other ports do, rather than with a FormatException or
        // an infinity.
        private static float Number(string arg) {
            float value;
            // A number of SVG's grammar, and no other that the parser of a
            // language reads, as 0x1p3 or 1_0 in Go, so that the four ports
            // read the same numbers (the review of 9 October 2026)
            if (IsSVGNumber(arg) && float.TryParse(arg, NumberStyles.Float | NumberStyles.AllowThousands,
                    CultureInfo.InvariantCulture, out value) && !float.IsInfinity(value) && !float.IsNaN(value)) {
                return value;
            }
            throw new InvalidDataException("Invalid path data: " + arg);
        }

        // Returns whether the text is a number as SVG writes one: a sign or
        // none, digits with a fraction or a fraction alone, and an exponent or
        // none.
        internal static bool IsSVGNumber(string text) {
            int i = 0;
            if (i < text.Length && (text[i] == '+' || text[i] == '-')) {
                i++;
            }
            int digits = 0;
            for (; i < text.Length && text[i] >= '0' && text[i] <= '9'; i++) {
                digits++;
            }
            if (i < text.Length && text[i] == '.') {
                i++;
                for (; i < text.Length && text[i] >= '0' && text[i] <= '9'; i++) {
                    digits++;
                }
            }
            if (digits == 0) {
                return false;
            }
            if (i < text.Length && (text[i] == 'e' || text[i] == 'E')) {
                i++;
                if (i < text.Length && (text[i] == '+' || text[i] == '-')) {
                    i++;
                }
                int exponent = 0;
                for (; i < text.Length && text[i] >= '0' && text[i] <= '9'; i++) {
                    exponent++;
                }
                if (exponent == 0) {
                    return false;
                }
            }
            return i == text.Length;
        }

        /// <summary>
        /// Converts SVG path operations to PDF path operations, those up to an
        /// argument of an operation that is not a number.
        /// </summary>
        internal static List<PathOp> ToPDF(IEnumerable<PathOp> list) {
            List<PathOp> operations = new List<PathOp>();
            try {
                Convert(list, operations);
            } catch (InvalidDataException) {
                // What is before it is drawn, as browsers do
            }
            return operations;
        }

        private static void Convert(IEnumerable<PathOp> list, List<PathOp> operations) {
            // The current point starts at the origin: path data that begins with a
            // command that needs one is drawn from there rather than throwing.
            PathOp lastOp = new PathOp(' ');
            PathOp pathOp;
            float x0 = 0f;  // Start of subpath
            float y0 = 0f;
            foreach (PathOp op in list) {
                // A command after Z other than a moveto starts the next subpath
                // at the start of the one it closed, as SVG 1.1 section 8.3.3
                // says.
                if (lastOp.cmd == 'Z' && op.cmd != 'M' && op.cmd != 'm' && op.cmd != 'Z' && op.cmd != 'z') {
                    pathOp = new PathOp('M', x0, y0);
                    pathOp.inner = true;
                    operations.Add(pathOp);
                    lastOp = pathOp;
                }
                int first = operations.Count;
                if (op.cmd == 'M' || op.cmd == 'm') {
                    for (int i = 0; i <= op.args.Count - 2; i += 2) {
                        float x = Number(op.args[i]);
                        float y = Number(op.args[i + 1]);
                        if (op.cmd == 'm' ) {
                            x += lastOp.x;
                            y += lastOp.y;
                        }
                        if (i == 0) {
                            x0 = x;
                            y0 = y;
                            pathOp = new PathOp('M', x, y);
                        } else {
                            pathOp = new PathOp('L', x, y);
                        }
                        operations.Add(pathOp);
                        lastOp = pathOp;
                    }
                } else if (op.cmd == 'L' || op.cmd == 'l') {
                    for (int i = 0; i <= op.args.Count - 2; i += 2) {
                        float x = Number(op.args[i]);
                        float y = Number(op.args[i + 1]);
                        if (op.cmd == 'l' ) {
                            x += lastOp.x;
                            y += lastOp.y;
                        }
                        pathOp = new PathOp('L', x, y);
                        operations.Add(pathOp);
                        lastOp = pathOp;
                    }
                } else if (op.cmd == 'H' || op.cmd == 'h') {
                    foreach (String arg in op.args) {
                        float x = Number(arg);
                        if (op.cmd == 'h' ) {
                            x += lastOp.x;
                        }
                        pathOp = new PathOp('L', x, lastOp.y);
                        operations.Add(pathOp);
                        lastOp = pathOp;
                    }
                } else if (op.cmd == 'V' || op.cmd == 'v') {
                    foreach (String arg in op.args) {
                        float y = Number(arg);
                        if (op.cmd == 'v' ) {
                            y += lastOp.y;
                        }
                        pathOp = new PathOp('L', lastOp.x, y);
                        operations.Add(pathOp);
                        lastOp = pathOp;
                    }
                } else if (op.cmd == 'Q' || op.cmd == 'q') {
                    for (int i = 0; i <= op.args.Count - 4; i += 4) {
                        pathOp = new PathOp('C');
                        float x1 = Number(op.args[i]);
                        float y1 = Number(op.args[i + 1]);
                        float x = Number(op.args[i + 2]);
                        float y = Number(op.args[i + 3]);
                        if (op.cmd == 'q') {
                            x1 += lastOp.x;
                            y1 += lastOp.y;
                            x += lastOp.x;
                            y += lastOp.y;
                        }
                        // Save the original control point
                        pathOp.x1q = x1;
                        pathOp.y1q = y1;
                        // Calculate the coordinates of the cubic control points
                        float x1c = lastOp.x + (2f / 3f) * (x1 - lastOp.x);
                        float y1c = lastOp.y + (2f / 3f) * (y1 - lastOp.y);
                        float x2c = x + (2f / 3f) * (x1 - x);
                        float y2c = y + (2f / 3f) * (y1 - y);
                        pathOp.SetCubicPoints(x1c, y1c, x2c, y2c, x, y);
                        operations.Add(pathOp);
                        lastOp = pathOp;
                    }
                } else if (op.cmd == 'T' || op.cmd == 't') {
                    for (int i = 0; i <= op.args.Count - 2; i += 2) {
                        pathOp = new PathOp('C');
                        // The control point is the reflection of that of the
                        // curve before, if it is a quadratic one, and else the
                        // current point.
                        float x1 = lastOp.x;
                        float y1 = lastOp.y;
                        if (lastOp.from == 'Q' || lastOp.from == 'T') {
                            x1 = 2 * lastOp.x - lastOp.x1q;
                            y1 = 2 * lastOp.y - lastOp.y1q;
                        }
                        pathOp.x1q = x1;
                        pathOp.y1q = y1;
                        float x = Number(op.args[i]);
                        float y = Number(op.args[i + 1]);
                        if (op.cmd == 't') {
                            x += lastOp.x;
                            y += lastOp.y;
                        }
                        // Calculate the coordinates of the cubic control points
                        float x1c = lastOp.x + (2f / 3f) * (x1 - lastOp.x);
                        float y1c = lastOp.y + (2f / 3f) * (y1 - lastOp.y);
                        float x2c = x + (2f / 3f) * (x1 - x);
                        float y2c = y + (2f / 3f) * (y1 - y);
                        pathOp.SetCubicPoints(x1c, y1c, x2c, y2c, x, y);
                        // Each pair of numbers is another T, whose next one
                        // reflects its control point too, as SVG 1.1 section
                        // 8.3.7 says.
                        pathOp.from = 'T';
                        operations.Add(pathOp);
                        lastOp = pathOp;
                    }
                } else if (op.cmd == 'C' || op.cmd == 'c') {
                    for (int i = 0; i <= op.args.Count - 6; i += 6) {
                        pathOp = new PathOp('C');
                        float x1 = Number(op.args[i]);
                        float y1 = Number(op.args[i + 1]);
                        float x2 = Number(op.args[i + 2]);
                        float y2 = Number(op.args[i + 3]);
                        float x = Number(op.args[i + 4]);
                        float y = Number(op.args[i + 5]);
                        if (op.cmd == 'c') {
                            x1 += lastOp.x;
                            y1 += lastOp.y;
                            x2 += lastOp.x;
                            y2 += lastOp.y;
                            x += lastOp.x;
                            y += lastOp.y;
                        }
                        pathOp.SetCubicPoints(x1, y1, x2, y2, x, y);
                        operations.Add(pathOp);
                        lastOp = pathOp;
                    }
                } else if (op.cmd == 'S' || op.cmd == 's') {
                    for (int i = 0; i <= op.args.Count - 4; i += 4) {
                        pathOp = new PathOp('C');
                        // The first control point is the reflection of the
                        // second of the curve before, if it is a cubic one,
                        // and else the current point.
                        float x1 = lastOp.x;
                        float y1 = lastOp.y;
                        if (lastOp.from == 'C' || lastOp.from == 'S') {
                            x1 = 2 * lastOp.x - lastOp.x2;
                            y1 = 2 * lastOp.y - lastOp.y2;
                        }
                        float x2 = Number(op.args[i]);
                        float y2 = Number(op.args[i + 1]);
                        float x = Number(op.args[i + 2]);
                        float y = Number(op.args[i + 3]);
                        if (op.cmd == 's') {
                            x2 += lastOp.x;
                            y2 += lastOp.y;
                            x += lastOp.x;
                            y += lastOp.y;
                        }
                        pathOp.SetCubicPoints(x1, y1, x2, y2, x, y);
                        // Each set of four numbers is another S, whose next
                        // one reflects its control point too, as SVG 1.1
                        // section 8.3.6 says.
                        pathOp.from = 'S';
                        operations.Add(pathOp);
                        lastOp = pathOp;
                    }
                } else if (op.cmd == 'A' || op.cmd == 'a') {
                    for (int i = 0; i <= op.args.Count - 7; i += 7) {
                        float rx = Number(op.args[i]);
                        float ry = Number(op.args[i + 1]);
                        float rotation = Number(op.args[i + 2]);
                        bool largeArc = op.args[i + 3] != "0";
                        bool sweep = op.args[i + 4] != "0";
                        float x = Number(op.args[i + 5]);
                        float y = Number(op.args[i + 6]);
                        if (op.cmd == 'a') {
                            x += lastOp.x;
                            y += lastOp.y;
                        }
                        lastOp = AddArc(operations, lastOp, rx, ry, rotation, largeArc, sweep, x, y);
                    }
                } else if (op.cmd == 'Z' || op.cmd == 'z') {
                    pathOp = new PathOp('Z');
                    pathOp.x = x0;
                    pathOp.y = y0;
                    operations.Add(pathOp);
                    lastOp = pathOp;
                }
                for (int i = first; i < operations.Count; i++) {
                    operations[i].from = Char.ToUpperInvariant(op.cmd);
                }
            }
        }

        /// <summary>
        /// Appends the cubic curves that draw the elliptical arc from the current
        /// point to (x, y), as SVG 1.1 section F.6.5 describes: the arc is split
        /// into pieces of at most a quarter turn, each approximated by one curve.
        /// </summary>
        /// <returns>the last operation appended, or lastOp when the arc is empty.</returns>
        private static PathOp AddArc(List<PathOp> operations, PathOp lastOp,
                float rx, float ry, float rotation, bool largeArc, bool sweep,
                float x, float y) {
            float x1 = lastOp.x;
            float y1 = lastOp.y;
            if (x1 == x && y1 == y) {
                return lastOp;
            }
            rx = Math.Abs(rx);
            ry = Math.Abs(ry);
            if (rx == 0f || ry == 0f) {
                PathOp line = new PathOp('L', x, y);
                operations.Add(line);
                return line;
            }
            double phi = rotation * Math.PI / 180.0;
            double cosPhi = Math.Cos(phi);
            double sinPhi = Math.Sin(phi);
            double dx = (x1 - x) / 2.0;
            double dy = (y1 - y) / 2.0;
            double x1p = cosPhi * dx + sinPhi * dy;
            double y1p = -sinPhi * dx + cosPhi * dy;
            double lambda = (x1p * x1p) / ((double) rx * rx) + (y1p * y1p) / ((double) ry * ry);
            if (lambda > 1.0) {
                rx *= (float) Math.Sqrt(lambda);
                ry *= (float) Math.Sqrt(lambda);
            }
            // The center is on the line through the middle of the chord, this far
            // from it. Radii that were scaled to fit put it on the chord itself: the
            // arc is half the ellipse, and what follows is exact. Computing it there
            // would be the square root of the difference of two nearly equal numbers,
            // which the ports do not round alike.
            double coef = 0.0;
            if (lambda <= 1.0) {
                double rx2 = (double) rx * rx;
                double ry2 = (double) ry * ry;
                double num = rx2 * ry2 - rx2 * y1p * y1p - ry2 * x1p * x1p;
                double den = rx2 * y1p * y1p + ry2 * x1p * x1p;
                coef = Math.Sqrt(Math.Max(0.0, num / den));
                if (largeArc == sweep) {
                    coef = -coef;
                }
            }
            double cxp = coef * rx * y1p / ry;
            double cyp = -coef * ry * x1p / rx;
            double cx = cosPhi * cxp - sinPhi * cyp + (x1 + x) / 2.0;
            double cy = sinPhi * cxp + cosPhi * cyp + (y1 + y) / 2.0;
            double ux = (x1p - cxp) / rx;
            double uy = (y1p - cyp) / ry;
            double vx = (-x1p - cxp) / rx;
            double vy = (-y1p - cyp) / ry;
            double theta = Math.Atan2(uy, ux);
            double delta = Math.Atan2(ux * vy - uy * vx, ux * vx + uy * vy);
            if (!sweep && delta > 0.0) {
                delta -= 2.0 * Math.PI;
            } else if (sweep && delta < 0.0) {
                delta += 2.0 * Math.PI;
            }
            // The arc is drawn in pieces of at most a quarter turn. A sweep that
            // is a whole number of quarter turns is not split once more for a
            // rounding error: it is computed with atan2, whose last bit differs
            // between the ports, so that the same arc would be drawn with
            // another number of curves in each.
            double quarters = Math.Abs(delta) / (Math.PI / 2.0);
            int segments = (int) Math.Ceiling(quarters - 1e-9);
            if (segments < 1 && quarters > 0.0) {
                segments = 1;   // A sweep smaller than the tolerance is still one piece.
            }
            if (segments == 0) {
                return lastOp;
            }
            double step = delta / segments;
            double t = 4.0 / 3.0 * Math.Tan(step / 4.0);
            PathOp pathOp = lastOp;
            for (int i = 0; i < segments; i++) {
                double a1 = theta + i * step;
                double a2 = a1 + step;
                double p1x = Math.Cos(a1);
                double p1y = Math.Sin(a1);
                double p2x = Math.Cos(a2);
                double p2y = Math.Sin(a2);
                float[] c1 = OnEllipse(cx, cy, rx, ry, cosPhi, sinPhi, p1x - t * p1y, p1y + t * p1x);
                float[] c2 = OnEllipse(cx, cy, rx, ry, cosPhi, sinPhi, p2x + t * p2y, p2y - t * p2x);
                float[] p2 = (i == segments - 1) ?
                        new float[] {x, y} : OnEllipse(cx, cy, rx, ry, cosPhi, sinPhi, p2x, p2y);
                pathOp = new PathOp('C');
                pathOp.SetCubicPoints(c1[0], c1[1], c2[0], c2[1], p2[0], p2[1]);
                pathOp.inner = i < segments - 1;
                operations.Add(pathOp);
            }
            return pathOp;
        }

        // Maps a point of the unit circle to the ellipse with the center
        // (cx, cy), the radii rx and ry and the rotation with the given cosine and sine.
        private static float[] OnEllipse(double cx, double cy, double rx, double ry,
                double cosPhi, double sinPhi, double u, double v) {
            return new float[] {
                    (float) (cx + rx * u * cosPhi - ry * v * sinPhi),
                    (float) (cy + rx * u * sinPhi + ry * v * cosPhi)};
        }
    }
}   // End of SVG.cs
