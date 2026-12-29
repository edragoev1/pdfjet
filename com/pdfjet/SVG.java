/*
 * SVG.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Iterator;
import java.util.List;
import java.util.NoSuchElementException;

/**
 * The SVG class.
 */
class SVG {
    /** The default constructor */
    SVG() {
    }

    private static boolean isCommand(char ch) {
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
    private static boolean isSpace(char ch) {
        return ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r';
    }

    // Returns how many numbers a command of path data takes, once or more often.
    private static int argumentsOf(char command) {
        switch (command) {
        case 'M': case 'm': case 'L': case 'l': case 'T': case 't':
            return 2;
        case 'H': case 'h': case 'V': case 'v':
            return 1;
        case 'Q': case 'q': case 'S': case 's':
            return 4;
        case 'C': case 'c':
            return 6;
        case 'A': case 'a':
            return 7;
        default:
            return 0;
        }
    }

    // Returns where the text goes on after white space.
    private static int skipSpaces(String text, int i) {
        while (i < text.length() && isSpace(text.charAt(i))) {
            i++;
        }
        return i;
    }

    // Returns where the text goes on after digits.
    private static int skipDigits(String text, int i) {
        while (i < text.length() && text.charAt(i) >= '0' && text.charAt(i) <= '9') {
            i++;
        }
        return i;
    }

    // Returns where the text goes on after a sign, if there is one.
    private static int skipSign(String text, int i) {
        return i < text.length() && (text.charAt(i) == '-' || text.charAt(i) == '+') ? i + 1 : i;
    }

    // Returns the end of the number that starts there, as SVG 1.1 section 8.3.9
    // writes it: sign, digits, point and exponent, or the start when none does.
    // What follows may start another number, as in 10-3 and 1.5.5, or be an
    // error, as in 5px.
    static int numberEnd(String text, int start) {
        int first = skipSign(text, start);
        int end = skipDigits(text, first);
        int count = end - first;
        if (end < text.length() && text.charAt(end) == '.') {
            int point = end;
            end = skipDigits(text, point + 1);
            count += end - point - 1;
        }
        if (count == 0) {
            return start;
        }
        if (end < text.length() && (text.charAt(end) == 'e' || text.charAt(end) == 'E')) {
            first = skipSign(text, end + 1);
            int last = skipDigits(text, first);
            if (last > first) {
                end = last;
            }
        }
        return end;
    }

    /**
     * Returns the operations of the path data, one by one, each when its
     * arguments are read, so that toPDF converts each before the next is read:
     * a list of all, with a string for each number, is far larger than the path.
     * They end at the first error, after what is before it, as in browsers.
     *
     * @param path the path data.
     * @return the operations.
     */
    static Iterable<PathOp> getOperations(final String path) {
        return new Iterable<PathOp>() {
            @Override
            public Iterator<PathOp> iterator() {
                return new Operations(path);
            }
        };
    }

    // Reads the operations of path data.
    private static class Operations implements Iterator<PathOp> {
        private final String path;
        private int i;
        private boolean failed;
        private PathOp next;

        Operations(String path) {
            this.path = path;
            this.i = skipSpaces(path, 0);
            this.next = read();
        }

        @Override
        public boolean hasNext() {
            return next != null;
        }

        @Override
        public PathOp next() {
            if (next == null) {
                throw new NoSuchElementException();
            }
            PathOp op = next;
            next = read();
            return op;
        }

        // Java 8 has it as a default method, and older class libraries have not.
        @Override
        public void remove() {
            throw new UnsupportedOperationException();
        }

        private PathOp read() {
            if (failed || i >= path.length() || !isCommand(path.charAt(i))) {
                return null;
            }
            PathOp op = new PathOp(path.charAt(i));
            int count = argumentsOf(op.cmd);
            i = skipSpaces(path, i + 1);
            while (count > 0) {
                int argument = op.args.size() % count;
                if (!op.args.isEmpty() && argument == 0 && (i == path.length() || isCommand(path.charAt(i)))) {
                    break;
                }
                int end;
                if (count == 7 && (argument == 3 || argument == 4)) {
                    // A flag of an arc is one character, which needs no
                    // separator from what follows: 10 10 0 0120 20
                    end = i < path.length() && (path.charAt(i) == '0' || path.charAt(i) == '1') ? i + 1 : i;
                } else {
                    end = numberEnd(path, i);
                }
                if (end == i) {
                    failed = true;
                    op.args.subList(op.args.size() - argument, op.args.size()).clear();
                    break;
                }
                op.args.add(path.substring(i, end));
                i = skipSpaces(path, end);
                if (i < path.length() && path.charAt(i) == ',') {
                    i = skipSpaces(path, i + 1);
                }
            }
            return failed && op.args.isEmpty() ? null : op;
        }
    }

    // Returns the numbers of a list, up to the first error, and in valid[0]
    // whether there is none.
    static double[] readPoints(String text, boolean[] valid) {
        double[] numbers = new double[16];
        int size = 0;
        int i = skipSpaces(text, 0);
        boolean comma = false;
        valid[0] = false;
        while (i < text.length()) {
            int end = numberEnd(text, i);
            if (end == i) {
                return Arrays.copyOf(numbers, size);
            }
            double number;
            try {
                number = SVGState.parseNumber(text.substring(i, end), false);
            } catch (NumberFormatException e) {
                return Arrays.copyOf(numbers, size);
            }
            if (size == numbers.length) {
                numbers = Arrays.copyOf(numbers, 2*size);
            }
            numbers[size++] = number;
            i = skipSpaces(text, end);
            comma = i < text.length() && text.charAt(i) == ',';
            if (comma) {
                i = skipSpaces(text, i + 1);
            }
        }
        valid[0] = !comma;
        return Arrays.copyOf(numbers, size);
    }

    // Returns the argument as a number, and refuses path data with one that is
    // not, such as "-." or "2.@5", in words, as the other ports do, rather
    // than with a NumberFormatException.
    private static float number(String arg) {
        // A number of SVG's grammar, and no other that the parser of the language
        // reads, as 0x1p3, 1f or 1d, so that the four ports read the same numbers
        // (the review of 9 October 2026). SVG's grammar of a number is the
        // decimal one of Util.isDecimalNumber: a sign or none, digits with a
        // fraction or a fraction alone, and an exponent or none.
        if (!Util.isDecimalNumber(arg)) {
            throw new IllegalArgumentException("Invalid path data: " + arg);
        }
        float value;
        try {
            value = Float.parseFloat(arg);
        } catch (NumberFormatException e) {
            throw new IllegalArgumentException("Invalid path data: " + arg);
        }
        // A number is finite: an infinity or NaN, written as such or past the
        // range of a float, is refused, in the four ports alike.
        if (Float.isInfinite(value) || Float.isNaN(value)) {
            throw new IllegalArgumentException("Invalid path data: " + arg);
        }
        return value;
    }

    /**
     * Returns the PDF path operations of the SVG path operations, up to an
     * argument of an operation that is not a number, as browsers draw a path.
     *
     * @param list the SVG path operations.
     * @return the PDF path operations.
     */
    static List<PathOp> toPDF(Iterable<PathOp> list) {
        List<PathOp> operations = new ArrayList<PathOp>();
        try {
            toPDF(list, operations);
        } catch (IllegalArgumentException e) {
            return operations;      // What is before the error
        }
        return operations;
    }

    /**
     * Adds the PDF path operations of the SVG path operations to the list, and
     * throws for an argument of an operation that is not a number, with those
     * before it added.
     *
     * @param list the SVG path operations.
     * @param operations the PDF path operations.
     */
    static void toPDF(Iterable<PathOp> list, List<PathOp> operations) {
        // The current point starts at the origin: path data that begins with a
        // command that needs one is drawn from there rather than throwing.
        PathOp lastOp = new PathOp(' ');
        PathOp pathOp;
        float x0 = 0f;  // Start of subpath
        float y0 = 0f;
        for (PathOp op : list) {
            // A command after Z other than a moveto starts the next subpath at
            // the start of the one it closed, as SVG 1.1 section 8.3.3 says.
            if (lastOp.cmd == 'Z' && op.cmd != 'M' && op.cmd != 'm' && op.cmd != 'Z' && op.cmd != 'z') {
                pathOp = new PathOp('M', x0, y0);
                pathOp.inner = true;
                operations.add(pathOp);
                lastOp = pathOp;
            }
            int first = operations.size();
            if (op.cmd == 'M' || op.cmd == 'm') {
                for (int i = 0; i <= op.args.size() - 2; i += 2) {
                    float x = number(op.args.get(i));
                    float y = number(op.args.get(i + 1));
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
                    operations.add(pathOp);
                    lastOp = pathOp;
                }
            } else if (op.cmd == 'L' || op.cmd == 'l') {
                for (int i = 0; i <= op.args.size() - 2; i += 2) {
                    float x = number(op.args.get(i));
                    float y = number(op.args.get(i + 1));
                    if (op.cmd == 'l' ) {
                        x += lastOp.x;
                        y += lastOp.y;
                    }
                    pathOp = new PathOp('L', x, y);
                    operations.add(pathOp);
                    lastOp = pathOp;
                }
            } else if (op.cmd == 'H' || op.cmd == 'h') {
                for (String arg : op.args) {
                    float x = number(arg);
                    if (op.cmd == 'h' ) {
                        x += lastOp.x;
                    }
                    pathOp = new PathOp('L', x, lastOp.y);
                    operations.add(pathOp);
                    lastOp = pathOp;
                }
            } else if (op.cmd == 'V' || op.cmd == 'v') {
                for (String arg : op.args) {
                    float y = number(arg);
                    if (op.cmd == 'v' ) {
                        y += lastOp.y;
                    }
                    pathOp = new PathOp('L', lastOp.x, y);
                    operations.add(pathOp);
                    lastOp = pathOp;
                }
            } else if (op.cmd == 'Q' || op.cmd == 'q') {
                for (int i = 0; i <= op.args.size() - 4; i += 4) {
                    pathOp = new PathOp('C');
                    float x1 = number(op.args.get(i));
                    float y1 = number(op.args.get(i + 1));
                    float x = number(op.args.get(i + 2));
                    float y = number(op.args.get(i + 3));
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
                    float x1c = lastOp.x + (2f/3f)*(x1 - lastOp.x);
                    float y1c = lastOp.y + (2f/3f)*(y1 - lastOp.y);
                    float x2c = x + (2f/3f)*(x1 - x);
                    float y2c = y + (2f/3f)*(y1 - y);
                    pathOp.setCubicPoints(x1c, y1c, x2c, y2c, x, y);
                    operations.add(pathOp);
                    lastOp = pathOp;
                }
            } else if (op.cmd == 'T' || op.cmd == 't') {
                for (int i = 0; i <= op.args.size() - 2; i += 2) {
                    pathOp = new PathOp('C');
                    // The control point is the reflection of that of the curve
                    // before, if it is a quadratic one, and else the current point.
                    float x1 = lastOp.x;
                    float y1 = lastOp.y;
                    if (lastOp.from == 'Q' || lastOp.from == 'T') {
                        x1 = 2*lastOp.x - lastOp.x1q;
                        y1 = 2*lastOp.y - lastOp.y1q;
                    }
                    pathOp.x1q = x1;
                    pathOp.y1q = y1;
                    float x = number(op.args.get(i));
                    float y = number(op.args.get(i + 1));
                    if (op.cmd == 't') {
                        x += lastOp.x;
                        y += lastOp.y;
                    }
                    // Calculate the coordinates of the cubic control points
                    float x1c = lastOp.x + (2f/3f)*(x1 - lastOp.x);
                    float y1c = lastOp.y + (2f/3f)*(y1 - lastOp.y);
                    float x2c = x + (2f/3f)*(x1 - x);
                    float y2c = y + (2f/3f)*(y1 - y);
                    pathOp.setCubicPoints(x1c, y1c, x2c, y2c, x, y);
                    // Each pair of numbers is another T, whose next one
                    // reflects its control point too, as SVG 1.1 section
                    // 8.3.7 says.
                    pathOp.from = 'T';
                    operations.add(pathOp);
                    lastOp = pathOp;
                }
            } else if (op.cmd == 'C' || op.cmd == 'c') {
                for (int i = 0; i <= op.args.size() - 6; i += 6) {
                    pathOp = new PathOp('C');
                    float x1 = number(op.args.get(i));
                    float y1 = number(op.args.get(i + 1));
                    float x2 = number(op.args.get(i + 2));
                    float y2 = number(op.args.get(i + 3));
                    float x = number(op.args.get(i + 4));
                    float y = number(op.args.get(i + 5));
                    if (op.cmd == 'c') {
                        x1 += lastOp.x;
                        y1 += lastOp.y;
                        x2 += lastOp.x;
                        y2 += lastOp.y;
                        x += lastOp.x;
                        y += lastOp.y;
                    }
                    pathOp.setCubicPoints(x1, y1, x2, y2, x, y);
                    operations.add(pathOp);
                    lastOp = pathOp;
                }
            } else if (op.cmd == 'S' || op.cmd == 's') {
                for (int i = 0; i <= op.args.size() - 4; i += 4) {
                    pathOp = new PathOp('C');
                    // The first control point is the reflection of the second
                    // of the curve before, if it is a cubic one, and else the
                    // current point.
                    float x1 = lastOp.x;
                    float y1 = lastOp.y;
                    if (lastOp.from == 'C' || lastOp.from == 'S') {
                        x1 = 2*lastOp.x - lastOp.x2;
                        y1 = 2*lastOp.y - lastOp.y2;
                    }
                    float x2 = number(op.args.get(i));
                    float y2 = number(op.args.get(i + 1));
                    float x = number(op.args.get(i + 2));
                    float y = number(op.args.get(i + 3));
                    if (op.cmd == 's') {
                        x2 += lastOp.x;
                        y2 += lastOp.y;
                        x += lastOp.x;
                        y += lastOp.y;
                    }
                    pathOp.setCubicPoints(x1, y1, x2, y2, x, y);
                    // Each set of four numbers is another S, whose next one
                    // reflects its control point too, as SVG 1.1 section
                    // 8.3.6 says.
                    pathOp.from = 'S';
                    operations.add(pathOp);
                    lastOp = pathOp;
                }
            } else if (op.cmd == 'A' || op.cmd == 'a') {
                for (int i = 0; i <= op.args.size() - 7; i += 7) {
                    float rx = number(op.args.get(i));
                    float ry = number(op.args.get(i + 1));
                    float rotation = number(op.args.get(i + 2));
                    boolean largeArc = op.args.get(i + 3).equals("1");
                    boolean sweep = op.args.get(i + 4).equals("1");
                    if (!largeArc && !op.args.get(i + 3).equals("0") || !sweep && !op.args.get(i + 4).equals("0")) {
                        throw new IllegalArgumentException("Invalid path data: the flags of an arc are not 0 or 1");
                    }
                    float x = number(op.args.get(i + 5));
                    float y = number(op.args.get(i + 6));
                    if (op.cmd == 'a') {
                        x += lastOp.x;
                        y += lastOp.y;
                    }
                    lastOp = addArc(operations, lastOp, rx, ry, rotation, largeArc, sweep, x, y);
                }
            } else if (op.cmd == 'Z' || op.cmd == 'z') {
                pathOp = new PathOp('Z');
                pathOp.x = x0;
                pathOp.y = y0;
                operations.add(pathOp);
                lastOp = pathOp;
            }
            for (int i = first; i < operations.size(); i++) {
                operations.get(i).from = Character.toUpperCase(op.cmd);
            }
        }
    }

    /**
     * Appends the cubic curves that draw the elliptical arc from the current
     * point to (x, y), as SVG 1.1 section F.6.5 describes: the arc is split
     * into pieces of at most a quarter turn, each approximated by one curve.
     *
     * @return the last operation appended, or lastOp when the arc is empty.
     */
    private static PathOp addArc(List<PathOp> operations, PathOp lastOp,
            float rx, float ry, float rotation, boolean largeArc, boolean sweep,
            float x, float y) {
        float x1 = lastOp.x;
        float y1 = lastOp.y;
        if (x1 == x && y1 == y) {
            return lastOp;
        }
        rx = Math.abs(rx);
        ry = Math.abs(ry);
        if (rx == 0f || ry == 0f) {
            PathOp line = new PathOp('L', x, y);
            operations.add(line);
            return line;
        }
        double phi = rotation * Math.PI / 180.0;
        double cosPhi = Math.cos(phi);
        double sinPhi = Math.sin(phi);
        double dx = (x1 - x) / 2.0;
        double dy = (y1 - y) / 2.0;
        double x1p = cosPhi * dx + sinPhi * dy;
        double y1p = -sinPhi * dx + cosPhi * dy;
        double lambda = (x1p * x1p) / ((double) rx * rx) + (y1p * y1p) / ((double) ry * ry);
        if (lambda > 1.0) {
            rx *= (float) Math.sqrt(lambda);
            ry *= (float) Math.sqrt(lambda);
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
            coef = Math.sqrt(Math.max(0.0, num / den));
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
        double theta = Math.atan2(uy, ux);
        double delta = Math.atan2(ux * vy - uy * vx, ux * vx + uy * vy);
        if (!sweep && delta > 0.0) {
            delta -= 2.0 * Math.PI;
        } else if (sweep && delta < 0.0) {
            delta += 2.0 * Math.PI;
        }
        // The arc is drawn in pieces of at most a quarter turn. A sweep that is
        // a whole number of quarter turns is not split once more for a rounding
        // error: it is computed with atan2, whose last bit differs between the
        // ports, so that the same arc would be drawn with another number of
        // curves in each.
        double quarters = Math.abs(delta) / (Math.PI / 2.0);
        int segments = (int) Math.ceil(quarters - 1e-9);
        if (segments < 1 && quarters > 0.0) {
            segments = 1;   // A sweep smaller than the tolerance is still one piece.
        }
        if (segments == 0) {
            return lastOp;
        }
        double step = delta / segments;
        double t = 4.0 / 3.0 * Math.tan(step / 4.0);
        PathOp pathOp = lastOp;
        for (int i = 0; i < segments; i++) {
            double a1 = theta + i * step;
            double a2 = a1 + step;
            double p1x = Math.cos(a1);
            double p1y = Math.sin(a1);
            double p2x = Math.cos(a2);
            double p2y = Math.sin(a2);
            float[] c1 = onEllipse(cx, cy, rx, ry, cosPhi, sinPhi, p1x - t * p1y, p1y + t * p1x);
            float[] c2 = onEllipse(cx, cy, rx, ry, cosPhi, sinPhi, p2x + t * p2y, p2y - t * p2x);
            float[] p2 = (i == segments - 1) ?
                    new float[] {x, y} : onEllipse(cx, cy, rx, ry, cosPhi, sinPhi, p2x, p2y);
            pathOp = new PathOp('C');
            pathOp.setCubicPoints(c1[0], c1[1], c2[0], c2[1], p2[0], p2[1]);
            pathOp.inner = i < segments - 1;
            operations.add(pathOp);
        }
        return pathOp;
    }

    // Maps a point of the unit circle to the ellipse with the center
    // (cx, cy), the radii rx and ry and the rotation with the given cosine and sine.
    private static float[] onEllipse(double cx, double cy, double rx, double ry,
            double cosPhi, double sinPhi, double u, double v) {
        return new float[] {
                (float) (cx + rx * u * cosPhi - ry * v * sinPhi),
                (float) (cy + rx * u * sinPhi + ry * v * cosPhi)};
    }
}   // End of SVG.java
