/*
 * SVGBox.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.List;

/**
 * A rectangle, from its left and top to its right and bottom, for the filters of
 * SVG images. It is not changed.
 */
final class SVGBox {
    // The box of nothing.
    static final SVGBox NONE = new SVGBox(Double.POSITIVE_INFINITY, Double.POSITIVE_INFINITY,
            Double.NEGATIVE_INFINITY, Double.NEGATIVE_INFINITY);

    final double x0;
    final double y0;
    final double x1;
    final double y1;

    SVGBox(double x0, double y0, double x1, double y1) {
        this.x0 = x0;
        this.y0 = y0;
        this.x1 = x1;
        this.y1 = y1;
    }

    boolean isEmpty() {
        return !(x0 < x1 && y0 < y1);
    }

    // Returns true when the other is in the box.
    boolean contains(SVGBox other) {
        return other.isEmpty() || other.x0 >= x0 && other.y0 >= y0 && other.x1 <= x1 && other.y1 <= y1;
    }

    // Returns the smaller of the two. Of an endless one and one that is not a number,
    // which numbers past the largest make, it is the endless one, as in the other
    // ports, where Math.min returns the other.
    static double least(double a, double b) {
        return (a == Double.NEGATIVE_INFINITY || b == Double.NEGATIVE_INFINITY)
                ? Double.NEGATIVE_INFINITY : Math.min(a, b);
    }

    // Returns the larger of the two, as least does the smaller.
    static double most(double a, double b) {
        return (a == Double.POSITIVE_INFINITY || b == Double.POSITIVE_INFINITY)
                ? Double.POSITIVE_INFINITY : Math.max(a, b);
    }

    // Returns the box around both.
    SVGBox with(SVGBox other) {
        return new SVGBox(least(x0, other.x0), least(y0, other.y0),
                most(x1, other.x1), most(y1, other.y1));
    }

    // Returns what is in both.
    SVGBox within(SVGBox other) {
        return new SVGBox(most(x0, other.x0), most(y0, other.y0),
                least(x1, other.x1), least(y1, other.y1));
    }

    // Returns the box that much wider on each side.
    SVGBox wider(double x, double y) {
        return new SVGBox(x0 - x, y0 - y, x1 + x, y1 + y);
    }

    SVGBox moved(double x, double y) {
        return new SVGBox(x0 + x, y0 + y, x1 + x, y1 + y);
    }

    // Returns the box around the box taken by the matrix.
    SVGBox around(double[] m) {
        SVGBox result = NONE;
        for (double x : new double[] {x0, x1}) {
            for (double y : new double[] {y0, y1}) {
                double px = m[0]*x + m[2]*y + m[4];
                double py = m[1]*x + m[3]*y + m[5];
                result = result.with(new SVGBox(px, py, px, py));
            }
        }
        return result;
    }

    // Returns the box as a path, taken by the matrix.
    List<PathOp> operations(double[] m) {
        SVGImage.ShapeBuilder b = new SVGImage.ShapeBuilder();
        double[][] corners = {{x0, y0}, {x1, y0}, {x1, y1}, {x0, y1}};
        for (int i = 0; i < corners.length; i++) {
            double x = m[0]*corners[i][0] + m[2]*corners[i][1] + m[4];
            double y = m[1]*corners[i][0] + m[3]*corners[i][1] + m[5];
            if (i == 0) {
                b.moveTo(x, y);
            } else {
                b.lineTo(x, y);
            }
        }
        b.closePath();
        return b.operations;
    }

    // Returns the part of the line from p to q that is in the box, as from where
    // to where of it, 0 to 1, or the first past the second for none.
    double[] along(double px, double py, double qx, double qy) {
        double[] t = {0.0, 1.0};
        return (part(t, px, qx, x0, x1) && part(t, py, qy, y0, y1)) ? t : new double[] {1.0, 0.0};
    }

    private static boolean part(double[] t, double p, double q, double low, double high) {
        double change = q - p;
        if (change == 0.0) {
            return !(p < low || p > high);
        }
        double a = (low - p)/change;
        double b = (high - p)/change;
        t[0] = Math.max(t[0], Math.min(a, b));
        t[1] = Math.min(t[1], Math.max(a, b));
        return true;
    }
}   // End of SVGBox.java
