/*
 * SVGNoise.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;

namespace PDFjet.NET {
/// <summary>
/// The noise of an feTurbulence: the function that the Filter Effects Module,
/// 9.21, defines by its numbers, so that all draw the same one.
/// </summary>
internal sealed class SVGTurbulence {
    private const int SIZE = 256;   // Of the lattice
    private const int MASK = SIZE - 1;

    // The most octaves: more do not change a channel of 8 bits.
    private const double MAX_OCTAVES = 9.0;

    // Keeps the points of the lattice above zero.
    internal const int OFFSET = 4096;

    internal readonly double across;    // The baseFrequency
    internal readonly double down;
    internal readonly int octaves;
    internal readonly bool fractal;     // type="fractalNoise"
    internal readonly bool stitched;
    private readonly int[] lattice = new int[2*SIZE + 2];
    private readonly double[][] gradientsX = new double[4][];
    private readonly double[][] gradientsY = new double[4][];
    private long seed;

    // Where the lattice goes round, for tiles that fit together.
    internal struct Stitch {
        internal int width;
        internal int height;
        internal int wrapX;
        internal int wrapY;
    }

    internal SVGTurbulence(double across, double down, double octaves, double seed, bool fractal, bool stitched) {
        this.across = across;
        this.down = down;
        this.octaves = (int) Math.Min(octaves, MAX_OCTAVES);
        this.fractal = fractal;
        this.stitched = stitched;
        this.seed = (long) Math.Truncate(seed);
        if (this.seed <= 0) {
            this.seed = -(this.seed % (MOST - 1)) + 1;
        }
        this.seed = Math.Min(this.seed, MOST - 1);
        for (int k = 0; k < 4; k++) {
            gradientsX[k] = new double[lattice.Length];
            gradientsY[k] = new double[lattice.Length];
            for (int i = 0; i < SIZE; i++) {
                lattice[i] = i;
                double x = (double) (Random() % (2*SIZE) - SIZE)/(double) SIZE;
                double y = (double) (Random() % (2*SIZE) - SIZE)/(double) SIZE;
                double length = SVGCurve.Distance(x, y);
                if (length > 0.0) {
                    x = x/length;
                    y = y/length;
                }
                gradientsX[k][i] = x;
                gradientsY[k][i] = y;
            }
        }
        for (int i = SIZE - 1; i > 0; i--) {
            int k = (int) (Random() % SIZE);
            int swap = lattice[i];
            lattice[i] = lattice[k];
            lattice[k] = swap;
        }
        for (int i = 0; i < SIZE + 2; i++) {
            lattice[SIZE + i] = lattice[i % SIZE];
            for (int k = 0; k < 4; k++) {
                gradientsX[k][SIZE + i] = gradientsX[k][i % SIZE];
                gradientsY[k][SIZE + i] = gradientsY[k][i % SIZE];
            }
        }
    }

    // The generator of Park and Miller
    private const long MOST = 2147483647;

    private long Random() {
        seed = seed*16807 % MOST;
        return seed;
    }

    private static double Curve(double v) {
        return v*v*(3.0 - 2.0*v);
    }

    private static double Mix(double part, double a, double b) {
        return a + part*(b - a);
    }

    // Returns what a corner of the lattice has at a point from it.
    private double At(int channel, int corner, int row, double x, double y) {
        int i = lattice[corner + (row & MASK)];
        return x*gradientsX[channel][i] + y*gradientsY[channel][i];
    }

    // Returns the noise of a channel at the point, from -1 to 1.
    internal double Noise(int channel, double x, double y, bool stitches, Stitch stitch) {
        x += (double) OFFSET;
        y += (double) OFFSET;
        double x0 = Math.Floor(x);
        double y0 = Math.Floor(y);
        double dx = x - x0;
        double dy = y - y0;
        if (!stitches) {    // The lattice goes round anyway, and a frequency may be large
            x0 -= Math.Floor(x0/(double) SIZE)*(double) SIZE;
            y0 -= Math.Floor(y0/(double) SIZE)*(double) SIZE;
        }
        int left = (int) Math.Max(-1e9, Math.Min(1e9, x0));
        int top = (int) Math.Max(-1e9, Math.Min(1e9, y0));
        int right = left + 1;
        int bottom = top + 1;
        if (stitches) {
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
        int i = lattice[left & MASK];
        int k = lattice[right & MASK];
        double sx = Curve(dx);
        double sy = Curve(dy);
        double above = Mix(sx, At(channel, i, top, dx, dy), At(channel, k, top, dx - 1.0, dy));
        double below = Mix(sx, At(channel, i, bottom, dx, dy - 1.0), At(channel, k, bottom, dx - 1.0, dy - 1.0));
        return Mix(sy, above, below);
    }

    // Returns the frequency with which a whole number of waves is in the size.
    internal static double Fitted(double frequency, double size) {
        if (frequency == 0.0) {
            return 0.0;
        }
        double low = Math.Floor(size*frequency)/size;
        double high = Math.Ceiling(size*frequency)/size;
        if (low > 0.0 && frequency/low < high/frequency) {
            return low;
        }
        return high;
    }
}

/// <summary>
/// The light of an feDiffuseLighting or an feSpecularLighting, whose surface is the
/// alpha of its input.
/// </summary>
internal sealed class SVGLight {
    internal char kind;     // 'd' for a distant light, 'p' for a point and 's' for a spot
    internal double[] at;
    internal double[] points = new double[3];
    internal double azimuth = 0.0;
    internal double elevation = 0.0;
    internal double focus = 0.0;        // The specularExponent of an feSpotLight
    internal double cone = -1.0;        // The cosine of its limitingConeAngle, or -1 for none
    internal int color = 0xFFFFFF;
    internal double surfaceScale;
    internal double constant;           // The diffuseConstant or the specularConstant
    internal double exponent;
}

internal sealed partial class SVGReader {
    // Reads an feTurbulence, or returns null for one that is an error.
    private static SVGTurbulence ReadTurbulence(XMLNode node) {
        double across;
        double down;
        SVGFilter.PairOf(Short(Attribute(node, "baseFrequency")), 0.0, out across, out down);
        double octaves = FilterNumber(node, "numOctaves", 1.0);
        if (!(octaves >= 1.0) || across > 1e6 || down > 1e6) {
            return null;
        }
        return new SVGTurbulence(across, down, octaves, FilterNumber(node, "seed", 0.0),
                SVGState.Trim(Attribute(node, "type")).Equals("fractalNoise"),
                SVGState.Trim(Attribute(node, "stitchTiles")).Equals("stitch"));
    }

    // Reads the lighting of a step, or returns null for one without a light.
    private SVGLight ReadLight(XMLNode node) {
        SVGLight light = new SVGLight();
        light.surfaceScale = FilterNumber(node, "surfaceScale", 1.0);
        light.exponent = Math.Max(1.0, Math.Min(128.0, FilterNumber(node, "specularExponent", 1.0)));
        light.constant = FilterNumber(node, node.GetLocalName().Equals("feDiffuseLighting")
                ? "diffuseConstant" : "specularConstant", 1.0);
        String value = Attribute(Properties(node, "lighting-color"), "lighting-color");
        if (value.Length > 0) {
            int c;
            float alpha;
            if (SVGState.ParseColor(ColorOf(node, value), out c, out alpha) && c >= 0) {
                light.color = c;
            }
        }
        foreach (XMLNode child in node.GetChildren()) {
            light.at = PointOf(child, "x", "y", "z");
            switch (child.GetLocalName()) {
                case "feDistantLight":
                    light.kind = 'd';
                    light.azimuth = ToRadians(FilterNumber(child, "azimuth", 0.0));
                    light.elevation = ToRadians(FilterNumber(child, "elevation", 0.0));
                    return light;
                case "fePointLight":
                    light.kind = 'p';
                    return light;
                case "feSpotLight":
                    light.kind = 's';
                    light.points = PointOf(child, "pointsAtX", "pointsAtY", "pointsAtZ");
                    light.focus = FilterNumber(child, "specularExponent", 1.0);
                    double angle = FilterNumber(child, "limitingConeAngle", double.NaN);
                    if (!double.IsNaN(angle)) {
                        light.cone = Math.Cos(ToRadians(Math.Min(90.0, Math.Abs(angle))));
                    }
                    return light;
            }
        }
        return null;
    }

    private static double[] PointOf(XMLNode node, String x, String y, String z) {
        return new double[] {FilterNumber(node, x, 0.0), FilterNumber(node, y, 0.0), FilterNumber(node, z, 0.0)};
    }
}

internal sealed partial class SVGPixelFilter {
    private static int WholeOf(double value) {
        return (int) Math.Floor(Math.Max(-1e6, Math.Min(1e6, value)));
    }

    // Draws the noise.
    private void Turbulence(ushort[][] drawn, SVGTurbulence t, SVGBox box) {
        if (t == null || box.IsEmpty() || !raster.Spend(80L*t.octaves*((long) width*height))) {
            return;
        }
        double wavesX = t.across;
        double wavesY = t.down;
        SVGTurbulence.Stitch first = new SVGTurbulence.Stitch();
        if (t.stitched) {
            double w = box.x1 - box.x0;
            double h = box.y1 - box.y0;
            wavesX = SVGTurbulence.Fitted(wavesX, w);
            wavesY = SVGTurbulence.Fitted(wavesY, h);
            first.width = (int) Math.Min(1e6, Math.Floor(w*wavesX + 0.5));
            first.height = (int) Math.Min(1e6, Math.Floor(h*wavesY + 0.5));
            first.wrapX = WholeOf(box.x0*wavesX) + SVGTurbulence.OFFSET + first.width;
            first.wrapY = WholeOf(box.y0*wavesY) + SVGTurbulence.OFFSET + first.height;
        }
        int[] values = new int[4];      // The red, the green, the blue and the alpha
        for (int i = 0; i < drawn[0].Length; i++) {
            double x;
            double y;
            PointOf(i%width, i/width, out x, out y);
            if (x < box.x0 || y < box.y0 || x > box.x1 || y > box.y1) {
                continue;
            }
            for (int channel = 0; channel < 4; channel++) {
                double sum = 0.0;
                double px = x*wavesX;
                double py = y*wavesY;
                double ratio = 1.0;
                SVGTurbulence.Stitch stitch = first;
                for (int octave = 0; octave < t.octaves; octave++) {
                    double value = t.Noise(channel, px, py, t.stitched, stitch);
                    if (!t.fractal) {
                        value = Math.Abs(value);
                    }
                    sum += value/ratio;
                    px = px*2.0;
                    py = py*2.0;
                    ratio = ratio*2.0;
                    stitch.width *= 2;
                    stitch.height *= 2;
                    stitch.wrapX = 2*stitch.wrapX - SVGTurbulence.OFFSET;
                    stitch.wrapY = 2*stitch.wrapY - SVGTurbulence.OFFSET;
                }
                if (t.fractal) {
                    sum = (sum + 1.0)/2.0;
                }
                values[channel] = SVGRaster.Fixed(sum);
            }
            drawn[0][i] = (ushort) values[3];
            for (int k = 0; k < 3; k++) {
                drawn[k + 1][i] = (ushort) SVGRaster.Times(values[k], values[3]);
            }
        }
    }

    // A direction or a point in space.
    private struct Vector {
        internal double x;
        internal double y;
        internal double z;

        internal Vector(double x, double y, double z) {
            this.x = x;
            this.y = y;
            this.z = z;
        }

        internal double Dot(Vector other) {
            return x*other.x + y*other.y + z*other.z;
        }

        internal Vector Unit() {
            double length = Math.Sqrt(Dot(this));
            if (!(length > 0.0)) {
                return this;
            }
            return new Vector(x/length, y/length, z/length);
        }
    }

    // Returns how the height of the surface changes at the pixel, across or down, over
    // a unit of the user space, or a pixel when that is more.
    private double Slope(ushort[] alpha, bool horizontal, int x, int y, int[] reach) {
        int dx = horizontal ? reach[0] : reach[1];
        int dy = horizontal ? reach[1] : reach[0];
        int limit = horizontal ? width : height;
        int size = horizontal ? height : width;
        int at = horizontal ? x : y;
        int other = horizontal ? y : x;
        int from = Math.Max(0, at - dx);
        int to = Math.Min(limit - 1, at + dx);
        if (from == to) {
            return 0.0;
        }
        double sum = 0.0;
        double weights = 0.0;
        for (int row = -1; row <= 1; row++) {
            int line = other + row*dy;
            if (line < 0 || line >= size) {
                continue;
            }
            double weight = (double) (2 - row*row);
            int a = horizontal ? line*width + from : from*width + line;
            int b = horizontal ? line*width + to : to*width + line;
            sum += weight*(double) (alpha[b] - alpha[a]);
            weights += weight;
        }
        double units = (double) (to - from)/(horizontal ? across[0] : across[1]);
        return 2.0*sum/(double) ONE/weights/units;
    }

    // Returns the point, of fractions of the bounding box when the step has these.
    private Vector PlaceOf(double[] p, bool isInBox) {
        if (!isInBox) {
            return new Vector(p[0], p[1], p[2]);
        }
        double w = bounds.x1 - bounds.x0;
        double h = bounds.y1 - bounds.y0;
        return new Vector(bounds.x0 + p[0]*w, bounds.y0 + p[1]*h, p[2]*Math.Sqrt(Math.Abs(w*h)));
    }

    // Draws the surface of the input in the light.
    private void Lighting(ushort[][] drawn, ushort[][] first, SVGFilterStep step) {
        SVGLight light = step.pixels.light;
        if (light == null || !raster.Spend(60L*width*height)) {
            return;
        }
        Vector at = PlaceOf(light.at, IsInBox(step));
        Vector points = PlaceOf(light.points, IsInBox(step));
        double[] channels = new double[3];
        for (int k = 0; k < 3; k++) {
            channels[k] = SVGColorStep.Channel((light.color >> (16 - 8*k)) & 0xFF, step.linear);
        }
        int[] reach = {
            Math.Max(1, (int) Math.Floor(Math.Min(1e6, across[0]) + 0.5)),
            Math.Max(1, (int) Math.Floor(Math.Min(1e6, across[1]) + 0.5))};
        double flat = Math.Cos(light.elevation);
        Vector toLight = new Vector(Math.Cos(light.azimuth)*flat, Math.Sin(light.azimuth)*flat,
                Math.Sin(light.elevation));
        Vector spot = new Vector(points.x - at.x, points.y - at.y, points.z - at.z).Unit();
        bool specular = step.name.Equals("feSpecularLighting");
        ushort[] alpha = first[0];
        for (int i = 0; i < alpha.Length; i++) {
            int x = i%width;
            int y = i/width;
            Vector normal = new Vector(-light.surfaceScale*Slope(alpha, true, x, y, reach),
                    -light.surfaceScale*Slope(alpha, false, x, y, reach), 1.0).Unit();
            double strength = 1.0;
            if (light.kind != 'd') {
                double px;
                double py;
                PointOf(x, y, out px, out py);
                double high = light.surfaceScale*(double) alpha[i]/(double) ONE;
                toLight = new Vector(at.x - px, at.y - py, at.z - high).Unit();
                if (light.kind == 's') {
                    double along = -toLight.Dot(spot);
                    if (along <= 0.0 || along < light.cone) {
                        strength = 0.0;
                    } else {
                        strength = Math.Pow(along, light.focus);
                    }
                }
            }
            double amount;
            if (specular) {
                Vector half = new Vector(toLight.x, toLight.y, toLight.z + 1.0).Unit();
                amount = light.constant*Math.Pow(Math.Max(0.0, normal.Dot(half)), light.exponent);
            } else {
                amount = light.constant*normal.Dot(toLight);
            }
            amount = amount*strength;
            int most = 0;
            for (int k = 0; k < 3; k++) {
                int value = SVGRaster.Fixed(amount*channels[k]);
                drawn[k + 1][i] = (ushort) value;
                most = Math.Max(most, value);
            }
            drawn[0][i] = (ushort) (specular ? most : ONE);
        }
    }
}
}   // End of PDFjet.NET namespace
