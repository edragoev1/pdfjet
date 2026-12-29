/*
 * SVGNoise.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

/**
 * The noise of an feTurbulence: the function that the Filter Effects Module, 9.21,
 * defines by its numbers, so that all draw the same one.
 */
class SVGNoise {
    private static final int LATTICE_SIZE = 256;

    // The most octaves: more do not change a channel of 8 bits.
    private static final int MAX_OCTAVES = 9;

    // Keeps the points of the lattice above zero.
    private static final int OFFSET = 4096;

    // Of the generator of Park and Miller.
    private static final long MOST = 2147483647L;

    private double across;      // The baseFrequency
    private double down;
    private int octaves;
    private boolean fractal;    // type="fractalNoise"
    private boolean stitched;
    private final int[] lattice = new int[2*LATTICE_SIZE + 2];
    private final double[][][] gradients = new double[4][2*LATTICE_SIZE + 2][];
    private long seed;

    // Reads an feTurbulence, or returns null for one that is an error.
    static SVGNoise read(XMLNode node) {
        SVGNoise t = new SVGNoise();
        t.fractal = SVGState.trim(SVGFilter.raw(node, "type")).equals("fractalNoise");
        t.stitched = SVGState.trim(SVGFilter.raw(node, "stitchTiles")).equals("stitch");
        double[] frequency = SVGFilter.pairOf(SVGPattern.shortValue(SVGFilter.raw(node, "baseFrequency")), 0.0);
        t.across = frequency[0];
        t.down = frequency[1];
        double octaves = SVGFilter.number(node, "numOctaves", 1.0);
        if (!(octaves >= 1.0) || t.across > 1e6 || t.down > 1e6) {
            return null;
        }
        t.octaves = (int) Math.min(octaves, MAX_OCTAVES);
        t.seed = (long) SVGFilter.number(node, "seed", 0.0);
        if (t.seed <= 0) {
            t.seed = -(t.seed % (MOST - 1)) + 1;
        }
        t.seed = Math.min(t.seed, MOST - 1);
        for (double[][] gradient : t.gradients) {
            for (int i = 0; i < LATTICE_SIZE; i++) {
                t.lattice[i] = i;
                double x = ((double) (t.random() % (2*LATTICE_SIZE) - LATTICE_SIZE))/LATTICE_SIZE;
                double y = ((double) (t.random() % (2*LATTICE_SIZE) - LATTICE_SIZE))/LATTICE_SIZE;
                double length = SVGCurve.distance(x, y);
                if (length > 0.0) {
                    x /= length;
                    y /= length;
                }
                gradient[i] = new double[] {x, y};
            }
        }
        for (int i = LATTICE_SIZE - 1; i > 0; i--) {
            int k = (int) (t.random() % LATTICE_SIZE);
            int value = t.lattice[i];
            t.lattice[i] = t.lattice[k];
            t.lattice[k] = value;
        }
        for (int i = 0; i < LATTICE_SIZE + 2; i++) {
            t.lattice[LATTICE_SIZE + i] = t.lattice[i % LATTICE_SIZE];
            for (double[][] gradient : t.gradients) {
                gradient[LATTICE_SIZE + i] = gradient[i % LATTICE_SIZE];
            }
        }
        return t;
    }

    private long random() {
        seed = seed*16807L % MOST;
        return seed;
    }

    // Where the lattice goes round, for tiles that fit together.
    private static final class Stitch {
        int width;
        int height;
        int wrapX;
        int wrapY;
    }

    // Returns the noise of a channel at the point, from -1 to 1.
    private double noise(int channel, double x, double y, Stitch stitch) {
        x += OFFSET;
        y += OFFSET;
        double x0 = Math.floor(x);
        double y0 = Math.floor(y);
        double dx = x - x0;
        double dy = y - y0;
        if (stitch == null) {   // The lattice goes round anyway, and a frequency may be large
            x0 -= Math.floor(x0/LATTICE_SIZE)*LATTICE_SIZE;
            y0 -= Math.floor(y0/LATTICE_SIZE)*LATTICE_SIZE;
        }
        int left = (int) Math.max(-1e9, Math.min(1e9, x0));
        int top = (int) Math.max(-1e9, Math.min(1e9, y0));
        int right = left + 1;
        int bottom = top + 1;
        if (stitch != null) {
            if (left >= stitch.wrapX) {
                left -= stitch.width;
            }
            if (right >= stitch.wrapX) {
                right -= stitch.width;
            }
            if (top >= stitch.wrapY) {
                top -= stitch.height;
            }
            if (bottom >= stitch.wrapY) {
                bottom -= stitch.height;
            }
        }
        int i = lattice[left & (LATTICE_SIZE - 1)];
        int k = lattice[right & (LATTICE_SIZE - 1)];
        double sx = curve(dx);
        double sy = curve(dy);
        double above = mix(sx, at(channel, i, top, dx, dy), at(channel, k, top, dx - 1.0, dy));
        double below = mix(sx, at(channel, i, bottom, dx, dy - 1.0), at(channel, k, bottom, dx - 1.0, dy - 1.0));
        return mix(sy, above, below);
    }

    private double at(int channel, int corner, int row, double x, double y) {
        double[] g = gradients[channel][lattice[corner + (row & (LATTICE_SIZE - 1))]];
        return x*g[0] + y*g[1];
    }

    private static double curve(double v) {
        return v*v*(3.0 - 2.0*v);
    }

    private static double mix(double part, double a, double b) {
        return a + part*(b - a);
    }

    // Returns the frequency with which a whole number of waves is in the size.
    static double fitted(double frequency, double size) {
        if (frequency == 0.0) {
            return 0.0;
        }
        double low = Math.floor(size*frequency)/size;
        double high = Math.ceil(size*frequency)/size;
        return (low > 0.0 && frequency/low < high/frequency) ? low : high;
    }

    // Returns the work of a pixel.
    long cost() {
        return 80L*octaves;
    }

    // Draws the noise in the box.
    void draw(SVGPixels pixels, char[][] out, SVGBox box) {
        SVGRaster r = pixels.raster;
        if (box.isEmpty() || !r.spend(cost()*(r.width*r.height))) {
            return;
        }
        double across = this.across;
        double down = this.down;
        Stitch first = new Stitch();
        if (stitched) {
            double w = box.x1 - box.x0;
            double h = box.y1 - box.y0;
            across = fitted(across, w);
            down = fitted(down, h);
            first.width = (int) Math.min(1e6, Math.floor(w*across + 0.5));
            first.height = (int) Math.min(1e6, Math.floor(h*down + 0.5));
            first.wrapX = (int) Math.floor(Math.max(-1e6, Math.min(1e6, box.x0*across))) + OFFSET + first.width;
            first.wrapY = (int) Math.floor(Math.max(-1e6, Math.min(1e6, box.y0*down))) + OFFSET + first.height;
        }
        int[] values = new int[4];      // The red, the green, the blue and the alpha
        Stitch stitch = stitched ? new Stitch() : null;
        for (int i = 0; i < out[0].length; i++) {
            double[] point = pixels.pointOf(i % r.width, i / r.width);
            double x = point[0];
            double y = point[1];
            if (x < box.x0 || y < box.y0 || x > box.x1 || y > box.y1) {
                continue;
            }
            for (int channel = 0; channel < 4; channel++) {
                double sum = 0.0;
                double px = x*across;
                double py = y*down;
                double ratio = 1.0;
                if (stitch != null) {
                    stitch.width = first.width;
                    stitch.height = first.height;
                    stitch.wrapX = first.wrapX;
                    stitch.wrapY = first.wrapY;
                }
                for (int octave = 0; octave < octaves; octave++) {
                    double value = noise(channel, px, py, stitch);
                    sum += (fractal ? value : Math.abs(value))/ratio;
                    px *= 2.0;
                    py *= 2.0;
                    ratio *= 2.0;
                    if (stitch != null) {
                        stitch.width *= 2;
                        stitch.height *= 2;
                        stitch.wrapX = 2*stitch.wrapX - OFFSET;
                        stitch.wrapY = 2*stitch.wrapY - OFFSET;
                    }
                }
                if (fractal) {
                    sum = (sum + 1.0)/2.0;
                }
                values[channel] = SVGRaster.fixed(sum);
            }
            out[0][i] = (char) values[3];
            for (int k = 0; k < 3; k++) {
                out[k + 1][i] = (char) SVGRaster.times(values[k], values[3]);
            }
        }
    }
}   // End of SVGNoise.java
