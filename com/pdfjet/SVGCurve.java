/*
 * SVGCurve.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.ArrayList;
import java.util.List;

/**
 * The path of a textPath element, in the user space of its text: its lines and
 * curves, each with how far along the path it starts.
 */
class SVGCurve {
    // How many chords the length of a curve is measured along.
    private static final int STEPS = 16;

    private final List<Piece> pieces = new ArrayList<Piece>();
    double length = 0.0;
    double endX = 0.0;      // Where the text after the textPath goes on
    double endY = 0.0;
    double given = 0.0;     // The pathLength of the path, or 0

    // A textPath element: its path, and how far along it its text starts.
    static final class Text {
        final SVGCurve curve;
        final double start;

        Text(SVGCurve curve, double start) {
            this.curve = curve;
            this.start = start;
        }
    }

    // A character of a text on a path, with the marks on it: where it starts, on
    // its baseline, which way it goes, and its width.
    static final class Letter {
        String text;
        double x;
        double y;
        double cos = 1.0;
        double sin = 0.0;
        float width;
        double stretch = 1.0;   // How much wider than it is it is drawn

        // Returns the matrix from the space of the letter, where it starts at
        // 0,0, to that of the text.
        double[] matrix() {
            return new double[] {cos*stretch, sin*stretch, -sin, cos, x, y};
        }
    }

    // What the path of a textPath is read once for: its element, and whether it
    // is reversed.
    static final class Key {
        private final XMLNode source;
        private final boolean reversed;

        Key(XMLNode source, boolean reversed) {
            this.source = source;
            this.reversed = reversed;
        }

        @Override
        public boolean equals(Object other) {
            return other instanceof Key && source == ((Key) other).source && reversed == ((Key) other).reversed;
        }

        @Override
        public int hashCode() {
            return 2*System.identityHashCode(source) + (reversed ? 1 : 0);
        }
    }

    // A line or a curve of the path.
    private static final class Piece {
        final double[] x;       // A line has two points
        final double[] y;
        final boolean line;
        double start = 0.0;     // How far along the path it starts
        double length = 0.0;    // How long it is

        Piece(double[] x, double[] y) {
            this.x = x;
            this.y = y;
            this.line = x.length == 2;
        }

        // Returns how far along the curve each of its chords starts, and how
        // long the curve is.
        double[] lengths() {
            double[] lengths = new double[STEPS + 1];
            double px = x[0];
            double py = y[0];
            for (int i = 1; i <= STEPS; i++) {
                double[] to = at(((double) i)/STEPS);
                lengths[i] = lengths[i - 1] + distance(to[0] - px, to[1] - py);
                px = to[0];
                py = to[1];
            }
            return lengths;
        }

        // Returns the point of the piece at t, from 0 to 1, and the way it goes
        // there: x, y, dx and dy.
        double[] at(double t) {
            if (line) {
                double dx = x[1] - x[0];
                double dy = y[1] - y[0];
                return new double[] {x[0] + t*dx, y[0] + t*dy, dx, dy};
            }
            double[] across = cubicAt(x[0], x[1], x[2], x[3], t);
            double[] down = cubicAt(y[0], y[1], y[2], y[3], t);
            return new double[] {across[0], down[0], across[1], down[1]};
        }
    }

    // Returns the path of the operations, or null for one of no length.
    static SVGCurve of(List<PathOp> operations) {
        SVGCurve curve = new SVGCurve();
        double x = 0.0;
        double y = 0.0;
        double startX = 0.0;
        double startY = 0.0;
        for (PathOp op : operations) {
            double toX = (double) op.x;
            double toY = (double) op.y;
            if (op.cmd == 'M') {
                startX = toX;
                startY = toY;
            } else if (op.cmd == 'L') {
                curve.addLine(x, y, toX, toY);
            } else if (op.cmd == 'C') {
                Piece piece = new Piece(new double[] {x, (double) op.x1, (double) op.x2, toX},
                        new double[] {y, (double) op.y1, (double) op.y2, toY});
                piece.length = piece.lengths()[STEPS];
                curve.add(piece);
            } else if (op.cmd == 'Z') {
                toX = startX;
                toY = startY;
                curve.addLine(x, y, toX, toY);
            }
            x = toX;
            y = toY;
        }
        curve.endX = x;
        curve.endY = y;
        return (curve.pieces.isEmpty() || Double.isInfinite(curve.length)) ? null : curve;
    }

    private void addLine(double x, double y, double toX, double toY) {
        Piece piece = new Piece(new double[] {x, toX}, new double[] {y, toY});
        piece.length = distance(toX - x, toY - y);
        add(piece);
    }

    private void add(Piece piece) {
        if (!(piece.length > 0.0) || Double.isInfinite(piece.length)) {
            return;     // Nothing can be on it, and it has no direction
        }
        piece.start = length;
        length += piece.length;
        pieces.add(piece);
    }

    // Returns the length of the vector. Not Math.hypot, whose last bit is not the
    // same in every port.
    static double distance(double x, double y) {
        return Math.sqrt(x*x + y*y);
    }

    // Returns the value of a cubic curve at t, and how fast it changes.
    static double[] cubicAt(double p0, double p1, double p2, double p3, double t) {
        double a = p0 + t*(p1 - p0);
        double b = p1 + t*(p2 - p1);
        double c = p2 + t*(p3 - p2);
        a = a + t*(b - a);
        b = b + t*(c - b);
        return new double[] {a + t*(b - a), b - a};
    }

    // Returns the point of the path that far along it, and the cosine and the
    // sine of the way it goes there, or null before its start and past its end.
    double[] at(double distance) {
        if (!(distance >= 0.0 && distance <= length)) {
            return null;
        }
        // The last piece that starts there or before
        int low = 0;
        int high = pieces.size();
        while (low < high) {
            int middle = (low + high) >>> 1;
            if (pieces.get(middle).start > distance) {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        Piece piece = pieces.get(low - 1);
        distance = Math.min(distance - piece.start, piece.length);
        double t = distance / piece.length;
        if (!piece.line) {
            double[] lengths = piece.lengths();
            int step = 1;
            while (step < STEPS && lengths[step] < distance) {
                step++;
            }
            double chord = lengths[step] - lengths[step - 1];
            t = ((double) (step - 1))/STEPS;
            if (chord > 0.0) {
                t += (distance - lengths[step - 1]) / chord / STEPS;
            }
        }
        double[] point = piece.at(t);
        double dx = point[2];
        double dy = point[3];
        if (dx == 0.0 && dy == 0.0) {
            // The end of a curve whose control point is there too
            double[] near = piece.at((t > 0.5) ? t - 1e-3 : t + 1e-3);
            dx = near[2];
            dy = near[3];
        }
        double length = distance(dx, dy);
        if (!(length > 0.0)) {
            return new double[] {point[0], point[1], 1.0, 0.0};
        }
        return new double[] {point[0], point[1], dx/length, dy/length};
    }

    // Returns the characters of the string, each with the marks, the joiners and
    // what else is not drawn after it.
    static List<String> clusters(String text) {
        List<String> clusters = new ArrayList<String>();
        int start = 0;
        int i = 0;
        while (i < text.length()) {
            int c = text.codePointAt(i);
            if (i > start && !Page.isMark(c) && !Font.isJoinerOrRLM(c) && !Font.isIgnorable(c)) {
                clusters.add(text.substring(start, i));
                start = i;
            }
            i += Character.charCount(c);
        }
        if (start < text.length()) {
            clusters.add(text.substring(start));
        }
        return clusters;
    }
}   // End of SVGCurve.java
