/*
 * SVGRecolor.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.IO;

namespace PDFjet.NET {
/// <summary>
/// What a step of a filter does to the colors: the first three rows of its
/// matrix, or, of functions that are not straight lines, a table of each
/// channel.
/// </summary>
internal sealed class SVGColorStep {
    internal readonly double[] matrix;
    internal readonly byte[][] tables;  // Or null
    internal readonly bool linear;

    internal SVGColorStep(double[] matrix, byte[][] tables, bool linear) {
        this.matrix = matrix;
        this.tables = tables;
        this.linear = linear;
    }

    // Returns the step, or null for one that changes no color.
    internal static SVGColorStep Of(double[] matrix, byte[][] tables, bool linear) {
        if (tables == null) {
            bool same = true;
            for (int row = 0; row < 3; row++) {
                for (int column = 0; column < 5; column++) {
                    same = same && matrix[5*row + column] == ((row == column) ? 1.0 : 0.0);
                }
            }
            if (same) {
                return null;
            }
        }
        return new SVGColorStep(matrix, tables, linear);
    }

    // Returns the channel of sRGB, 0 to 255, from 0 to 1, in linear RGB or as
    // it is.
    internal static double Channel(int value, bool linear) {
        if (linear) {
            return (double) SVGFilter.LINEARIZED[value] / 65535.0;
        }
        return (double) value / 255.0;
    }

    // The other way around.
    internal static int ChannelOf(double value, bool linear) {
        value = Math.Max(0.0, Math.Min(1.0, value));
        if (linear) {
            return SVGFilter.FromLinear((int) Math.Floor(value*65535.0 + 0.5));
        }
        return (int) Math.Floor(value*255.0 + 0.5);
    }

    // Returns the color, opaque, after the step.
    internal int Of(int c) {
        int r = (c >> 16) & 0xFF;
        int g = (c >> 8) & 0xFF;
        int b = c & 0xFF;
        if (tables != null) {
            return (tables[0][r] << 16) | (tables[1][g] << 8) | tables[2][b];
        }
        double[] m = matrix;
        double red = Channel(r, linear);
        double green = Channel(g, linear);
        double blue = Channel(b, linear);
        int result = 0;
        for (int row = 0; row < 3; row++) {
            double value = m[5*row]*red + m[5*row + 1]*green + m[5*row + 2]*blue + m[5*row + 3] + m[5*row + 4];
            result = (result << 8) | ChannelOf(value, linear);
        }
        return result;
    }

    // Returns the color after all the steps, or after none for null.
    internal static int Recolored(SVGColorStep[] steps, int c) {
        if (steps != null) {
            foreach (SVGColorStep step in steps) {
                c = step.Of(c);
            }
        }
        return c;
    }

    // Returns the steps of both, the second after the first, each null for none.
    internal static SVGColorStep[] Join(SVGColorStep[] first, SVGColorStep[] second) {
        if (first == null) {
            return second;
        }
        if (second == null) {
            return first;
        }
        SVGColorStep[] steps = new SVGColorStep[first.Length + second.Length];
        first.CopyTo(steps, 0);
        second.CopyTo(steps, first.Length);
        return steps;
    }

    // Returns the matrix of a saturation, 0 for gray and 1 for the colors as
    // they are, of the weights of the red and the blue in the gray.
    internal static double[] Saturation(double s, double red, double blue) {
        double green = 1.0 - red - blue;
        double rest = 1.0 - s;
        double r = red*rest;
        double g = green*rest;
        double b = blue*rest;
        return new double[] {
            r + s, g, b, 0.0, 0.0,
            r, g + s, b, 0.0, 0.0,
            r, g, b + s, 0.0, 0.0,
            0.0, 0.0, 0.0, 1.0, 0.0};
    }

    // Returns the matrix that turns the hues, by degrees.
    internal static double[] HueRotation(double degrees) {
        double angle = SVGReader.ToRadians(degrees % 360.0);
        double c = Math.Cos(angle);
        double s = Math.Sin(angle);
        Func<double, double, double, double> at = (from, cosine, sine) => from + c*cosine + s*sine;
        return new double[] {
            at(0.213, 0.787, -0.213), at(0.715, -0.715, -0.715), at(0.072, -0.072, 0.928), 0.0, 0.0,
            at(0.213, -0.213, 0.143), at(0.715, 0.285, 0.140), at(0.072, -0.072, -0.283), 0.0, 0.0,
            at(0.213, -0.213, -0.787), at(0.715, -0.715, 0.715), at(0.072, 0.928, 0.072), 0.0, 0.0,
            0.0, 0.0, 0.0, 1.0, 0.0};
    }

    // Returns the matrix that takes each color times the slope, plus the
    // intercept.
    private static double[] Line(double slope, double intercept) {
        return new double[] {
            slope, 0.0, 0.0, 0.0, intercept,
            0.0, slope, 0.0, 0.0, intercept,
            0.0, 0.0, slope, 0.0, intercept,
            0.0, 0.0, 0.0, 1.0, 0.0};
    }

    // Returns the matrix of a function of a filter property, such as
    // grayscale(50%), or null for another, or for one with a value it cannot
    // have.
    internal static double[] ColorFunction(String name, String value) {
        if (name.Equals("hue-rotate")) {
            double degrees;
            return Angle(value, out degrees) ? HueRotation(degrees) : null;
        }
        double amount = 1.0;
        if (value.Length > 0) {
            double scale = 1.0;
            if (value.EndsWith("%", StringComparison.Ordinal)) {
                value = value.Substring(0, value.Length - 1);
                scale = 0.01;
            }
            double number;
            if (!SVGState.ParseNumber(SVGState.Trim(value), false, out number) || !(number >= 0.0 && number <= 1e6)) {
                return null;
            }
            amount = number*scale;
        }
        double part = Math.Min(1.0, amount);
        switch (name) {
            case "grayscale":
                return Saturation(1.0 - part, 0.2126, 0.0722);
            case "sepia":
                double rest = 1.0 - part;
                Func<double, double, double> at = (tone, own) => tone*part + own*rest;
                return new double[] {
                    at(0.393, 1.0), at(0.769, 0.0), at(0.189, 0.0), 0.0, 0.0,
                    at(0.349, 0.0), at(0.686, 1.0), at(0.168, 0.0), 0.0, 0.0,
                    at(0.272, 0.0), at(0.534, 0.0), at(0.131, 1.0), 0.0, 0.0,
                    0.0, 0.0, 0.0, 1.0, 0.0};
            case "saturate":
                return Saturation(amount, 0.213, 0.072);
            case "invert":
                return Line(1.0 - 2.0*part, part);
            case "brightness":
                return Line(amount, 0.0);
            case "contrast":
                return Line(amount, 0.5 - 0.5*amount);
        }
        return null;
    }

    private static readonly String[] ANGLE_UNITS = {"deg", "grad", "rad", "turn"};
    private static readonly double[] ANGLE_SCALES = {1.0, 0.9, 180.0/Math.PI, 360.0};

    // Reads an angle of CSS, in degrees.
    private static bool Angle(String value, out double degrees) {
        degrees = 0.0;
        double scale = 0.0;     // Of no unit only 0 is one
        for (int i = 0; i < ANGLE_UNITS.Length; i++) {
            if (value.EndsWith(ANGLE_UNITS[i], StringComparison.Ordinal)) {
                value = value.Substring(0, value.Length - ANGLE_UNITS[i].Length);
                scale = ANGLE_SCALES[i];
                break;
            }
        }
        if (value.Length == 0 && scale == 0.0) {
            return true;
        }
        double number;
        if (!SVGState.ParseNumber(value, false, out number) || !(Math.Abs(number) <= 1e6)
                || (scale == 0.0 && number != 0.0)) {
            return false;
        }
        degrees = number*scale;
        return true;
    }
}

/// <summary>
/// What the steps made of what an image draws, each made once.
/// </summary>
internal sealed class SVGRecoloring {
    // The work, of SVGRaster.MAX_WORK, of an operation or a stop that is recolored.
    private const int COST = 500;
    // The same of an element with a filter, which is drawn again in each of its
    // colors: filters in filters would draw it without end.
    private const int FILTER_COST = 100000;
    // The same of a byte of a JPEG, or of a pixel of another picture, which is in
    // the PDF again in each of its colors: 50 million at most. The bytes of
    // another depend on how each port compresses them.
    private const int PICTURE_COST = 20;
    // The colors along each side of the function that recolors a JPEG.
    private const int GRID = 17;
    // How many parts the colors between two stops are in, where they are not on
    // a line between the new colors of the two.
    private const int STOPS_BETWEEN = 8;

    private readonly SVGImage image;
    private readonly SVGColorStep[] steps;
    // By the first of the paths, which is in one group alone
    private readonly Dictionary<SVGPath, List<SVGPath>> groups = new Dictionary<SVGPath, List<SVGPath>>();
    private readonly Dictionary<SVGGradient, SVGGradient> gradients = new Dictionary<SVGGradient, SVGGradient>();
    private readonly Dictionary<SVGTile, SVGTile> tiles = new Dictionary<SVGTile, SVGTile>();
    private readonly Dictionary<ImageData, ImageData> pictures = new Dictionary<ImageData, ImageData>();
    // Of these steps and one more
    internal readonly Dictionary<SVGColorStep, SVGRecoloring> next = new Dictionary<SVGColorStep, SVGRecoloring>();

    internal SVGRecoloring(SVGImage image, SVGColorStep[] steps) {
        this.image = image;
        this.steps = steps;
    }

    // Returns the paths in the new colors, themselves for no recoloring. The
    // shapes, the clip paths and the masks are those of the paths.
    internal static List<SVGPath> Paths(SVGRecoloring recoloring, List<SVGPath> paths) {
        return (recoloring == null || paths.Count == 0) ? paths : recoloring.Paths(paths);
    }

    private List<SVGPath> Paths(List<SVGPath> paths) {
        if (paths.Count == 0) {
            return paths;
        }
        List<SVGPath> recolored;
        if (groups.TryGetValue(paths[0], out recolored)) {
            return recolored;
        }
        recolored = new List<SVGPath>(paths.Count);
        foreach (SVGPath path in paths) {
            int operations = (path.operations == null) ? 0 : path.operations.Count;
            image.filterWork += (long) COST*(1 + operations) + 8*steps.Length;
            if (image.filterWork > SVGRaster.MAX_WORK) {
                return paths;   // Too much to draw, which DrawFilter fails on
            }
            SVGPath copied = path.Copy();
            if (path.filter != null) {
                // What its filter draws is recolored, its shadows too
                image.filterWork += FILTER_COST;
                copied.filter = path.filter.Recolored(steps);
            } else if (path.group != null) {
                copied.group = Paths(path.group);
            } else if (path.text != null) {
                copied.text = Text(path.text);
                image.recoloredTexts.Add(copied);
            } else if (path.picture != null) {
                copied.picture = new SVGPicture(Picture(path.picture.data), path.picture.matrix);
            } else {
                copied.fill = ColorOf(path.fill);
                copied.stroke = ColorOf(path.stroke);
                copied.gradient = GradientFill(path.gradient);
                copied.strokeGradient = GradientFill(path.strokeGradient);
                copied.pattern = Pattern(path.pattern);
                copied.strokePattern = Pattern(path.strokePattern);
            }
            recolored.Add(copied);
        }
        groups[paths[0]] = recolored;
        return recolored;
    }

    private int ColorOf(int c) {
        return (c == Color.transparent) ? c : SVGColorStep.Recolored(steps, c);
    }

    private SVGText Text(SVGText text) {
        SVGText copied = text.Copy();
        Dictionary<SVGText.Run, SVGText.Run> made = new Dictionary<SVGText.Run, SVGText.Run>();
        copied.runs = Runs(text.runs, made);
        copied.all = Runs(text.all, made);
        return copied;
    }

    private List<SVGText.Run> Runs(List<SVGText.Run> runs, Dictionary<SVGText.Run, SVGText.Run> made) {
        if (runs == null) {
            return null;
        }
        List<SVGText.Run> result = new List<SVGText.Run>(runs.Count);
        foreach (SVGText.Run run in runs) {
            SVGText.Run one;
            if (!made.TryGetValue(run, out one)) {
                image.filterWork += (long) COST*(1 + Utf8Length(run.text));
                one = run.Copy();
                one.fill = ColorOf(run.fill);
                one.stroke = ColorOf(run.stroke);
                one.fillGradient = Gradient(run.fillGradient);
                one.strokeGradient = Gradient(run.strokeGradient);
                one.fillPattern = Pattern(run.fillPattern);
                one.strokePattern = Pattern(run.strokePattern);
                one.lines = SVGTextLine.CopyOf(run.lines);
                if (one.lines != null) {
                    foreach (SVGTextLine line in one.lines) {
                        line.fill = ColorOf(line.fill);
                    }
                }
                made[run] = one;
            }
            result.Add(one);
        }
        return result;
    }

    // The length of the text that is counted, the same in every port.
    private static int Utf8Length(String text) {
        return System.Text.Encoding.UTF8.GetByteCount(text);
    }

    internal SVGGradient Gradient(SVGGradient g) {
        if (g == null) {
            return null;
        }
        SVGGradient copied;
        if (gradients.TryGetValue(g, out copied)) {
            return copied;
        }
        copied = g.Copy();
        copied.stops = new List<SVGStop>(g.stops.Count);
        for (int i = 0; i < g.stops.Count; i++) {
            SVGStop stop = g.stops[i];
            if (i > 0 && stop.offset > g.stops[i - 1].offset && stop.color != g.stops[i - 1].color) {
                SVGStop from = g.stops[i - 1];
                int first = ColorOf(from.color);
                int last = ColorOf(stop.color);
                List<SVGStop> between = new List<SVGStop>(STOPS_BETWEEN - 1);
                bool bent = false;
                for (int k = 1; k < STOPS_BETWEEN; k++) {
                    double part = (double) k / (double) STOPS_BETWEEN;
                    int c = ColorOf(Between(from.color, stop.color, part));
                    int line = Between(first, last, part);
                    for (int shift = 0; shift <= 16; shift += 8) {
                        int apart = ((c >> shift) & 0xFF) - ((line >> shift) & 0xFF);
                        bent = bent || apart > 2 || apart < -2;
                    }
                    between.Add(Stop(from.offset + part*(stop.offset - from.offset), c,
                            from.opacity + part*(stop.opacity - from.opacity)));
                }
                if (bent) {
                    copied.stops.AddRange(between);
                }
            }
            copied.stops.Add(Stop(stop.offset, ColorOf(stop.color), stop.opacity));
        }
        image.filterWork += (long) COST*copied.stops.Count;
        gradients[g] = copied;
        return copied;
    }

    private static SVGStop Stop(double offset, int color, double opacity) {
        SVGStop stop = new SVGStop();
        stop.offset = offset;
        stop.color = color;
        stop.opacity = opacity;
        return stop;
    }

    // Returns the color that part of the way from one to the other.
    private static int Between(int from, int to, double part) {
        int result = 0;
        for (int shift = 16; shift >= 0; shift -= 8) {
            double a = (double) ((from >> shift) & 0xFF);
            double b = (double) ((to >> shift) & 0xFF);
            result = (result << 8) | (int) Math.Floor(a + part*(b - a) + 0.5);
        }
        return result;
    }

    private SVGGradientFill GradientFill(SVGGradientFill f) {
        if (f == null) {
            return null;
        }
        SVGGradientFill copied = f.Copy();
        copied.color = ColorOf(f.color);
        copied.gradient = Gradient(f.gradient);
        if (copied.gradient != null) {
            double pieces = (f.spanEnd - f.spanStart)*(double) (copied.gradient.stops.Count + 1);
            image.filterWork += (long) (pieces*(double) COST);
            if (image.filterWork <= SVGRaster.MAX_WORK) {
                copied.shading = copied.gradient.ShadingDictionary(f.spanCoords, f.spanStart, f.spanEnd, false);
            }
        }
        return copied;
    }

    private SVGPatternFill Pattern(SVGPatternFill f) {
        if (f == null) {
            return null;
        }
        SVGPatternFill copied = f.Copy();
        copied.averaged = false;
        copied.unread = false;
        copied.mean = 0;
        copied.meanAlpha = 0.0;
        if (f.tile != null) {
            SVGTile tile;
            if (!tiles.TryGetValue(f.tile, out tile)) {
                tile = new SVGTile();
                tile.paths = Paths(f.tile.paths);
                tile.matrix = f.tile.matrix;
                tiles[f.tile] = tile;
            }
            copied.tile = tile;
        }
        return copied;
    }

    // Returns the picture in the new colors: a JPEG through a function, and
    // another with its pixels, or the colors of its palette, changed. A CMYK
    // JPEG, and data that cannot be read, stay as they are.
    internal ImageData Picture(ImageData data) {
        ImageData made;
        if (pictures.TryGetValue(data, out made)) {
            return made;
        }
        long size = (data.imageType == ImageType.JPG)
                ? (long) data.data.Length : (long) data.pixelWidth*(long) data.pixelHeight;
        image.filterWork += PICTURE_COST*size;
        if (image.filterWork > SVGRaster.MAX_WORK) {
            return data;
        }
        made = data;
        if ("DeviceCMYK".Equals(data.colorSpace)) {
            // Its colors are not changed
        } else if (data.palette != null) {
            made = data.Copy();
            made.palette = new byte[data.palette.Length];
            for (int i = 0; i + 2 < data.palette.Length; i += 3) {
                Put(made.palette, i, ColorOf(
                        (data.palette[i] << 16) | (data.palette[i + 1] << 8) | data.palette[i + 2]));
            }
        } else if ("DeviceGray".Equals(data.colorSpace) && data.bitsPerComponent <= 8) {
            int levels = 1 << data.bitsPerComponent;
            made = data.Copy();
            made.palette = new byte[3*levels];
            for (int i = 0; i < levels; i++) {
                int gray = i*255/(levels - 1);
                Put(made.palette, 3*i, ColorOf((gray << 16) | (gray << 8) | gray));
            }
            made.colorSpace = "DeviceRGB";
        } else if (data.imageType == ImageType.JPG) {
            image.filterWork += (long) 8*GRID*GRID*GRID*steps.Length;
            byte[] samples = new byte[3*GRID*GRID*GRID];
            int at = 0;
            for (int b = 0; b < GRID; b++) {    // The red varies the fastest
                for (int g = 0; g < GRID; g++) {
                    for (int r = 0; r < GRID; r++) {
                        Put(samples, at, ColorOf((Level(r) << 16) | (Level(g) << 8) | Level(b)));
                        at += 3;
                    }
                }
            }
            made = data.Copy();
            made.recolor = SVGRaster.Deflated(samples);
        } else {
            byte[] alpha;
            byte[] pixels = Pixels(data, out alpha);
            if (pixels != null) {
                made = data.Copy();
                if (alpha != null) {
                    made.alpha = SVGRaster.Deflated(alpha);
                }
                made.data = SVGRaster.Deflated(pixels);
                made.colorSpace = "DeviceRGB";
                made.bitsPerComponent = 8;
                made.colorKeyMask = null;
                made.decodeColors = 0;
            }
        }
        pictures[data] = made;
        return made;
    }

    private static int Level(int i) {
        return (i*255 + (GRID - 1)/2)/(GRID - 1);
    }

    private static void Put(byte[] to, int at, int c) {
        to[at] = (byte) (c >> 16);
        to[at + 1] = (byte) (c >> 8);
        to[at + 2] = (byte) c;
    }

    // Returns the pixels of a PNG of 16 bits, or of red, green and blue, of a
    // BMP or of a WebP, in the new colors, and sets the alpha of its transparent color, or
    // null for none; or returns null for data that cannot be read.
    internal byte[] Pixels(ImageData data, out byte[] alpha) {
        alpha = null;
        int w = data.pixelWidth;
        int h = data.pixelHeight;
        image.filterWork += (long) w*(long) h*8L*(long) steps.Length;
        if (image.filterWork > SVGRaster.MAX_WORK) {
            return null;
        }
        int colors = "DeviceGray".Equals(data.colorSpace) ? 1 : 3;
        int size = data.bitsPerComponent/8;
        int row = w*colors*size;
        int filtered = (data.decodeColors != 0) ? 1 : 0;    // The filter type of each row of a PNG
        byte[] samples;
        try {
            bool exact;
            samples = Decompressor.InflateExact(data.data, h*(row + filtered), out exact);
        } catch (IOException) {
            return null;
        } catch (InvalidDataException) {
            return null;
        }
        if (samples.Length != h*(row + filtered)) {
            return null;
        }
        if (filtered != 0) {
            samples = Decompressor.ApplyPredictor(samples, 15, colors, data.bitsPerComponent, w);
            if (samples.Length != h*row) {
                return null;
            }
        }
        if (data.colorKeyMask != null) {
            alpha = new byte[w*h];
        }
        byte[] pixels = new byte[3*w*h];
        // The colors made last, as most pixels are of a color of one near them
        int[] known = new int[4096];
        int[] made = new int[4096];
        for (int i = 0; i < known.Length; i++) {
            known[i] = -1;
        }
        for (int i = 0; i < w*h; i++) {
            int at = i*colors*size;
            int c = samples[at];
            if (colors == 3) {
                c = (c << 16) | (samples[at + size] << 8) | samples[at + 2*size];
            } else {
                c = (c << 16) | (c << 8) | c;
            }
            int slot = (c ^ (c >> 9)) & 4095;
            if (known[slot] != c) {
                known[slot] = c;
                made[slot] = ColorOf(c);
            }
            Put(pixels, 3*i, made[slot]);
            if (alpha != null) {
                for (int k = 0; k < colors; k++) {
                    int sample = samples[at + k*size];
                    if (size == 2) {
                        sample = (sample << 8) | samples[at + k*size + 1];
                    }
                    if (sample != data.colorKeyMask[2*k]) {
                        alpha[i] = 255;
                    }
                }
            }
        }
        return pixels;
    }
}

public partial class SVGImage {
    // The new colors that filters give what is drawn, and the texts in them,
    // placed as the others are
    internal SVGRecoloring recolorings = null;
    internal List<SVGPath> recoloredTexts = new List<SVGPath>();
    // The colors of the gradients that filters draw, the pixels of their pictures,
    // and the patterns of their texts
    internal Dictionary<SVGGradientKey, SVGGradientTable> gradientTables = null;
    internal Dictionary<ImageData, SVGPictureSamples> samples = null;
    internal Dictionary<SVGTextPattern, SVGPatternFill> textPatterns = null;

    // Has what the filters draw made again when it is drawn next.
    private void ForgetFilters() {
        filtered = null;
        recolorings = null;
        gradientTables = null;
        samples = null;
        recoloredTexts = new List<SVGPath>();
        textPatterns = null;
        filterExtents = null;
    }

    // Returns the recoloring of the steps, the same for the same ones, or null
    // for none.
    internal SVGRecoloring Recoloring(SVGColorStep[] steps) {
        if (steps == null || steps.Length == 0) {
            return null;
        }
        if (recolorings == null) {
            recolorings = new SVGRecoloring(this, new SVGColorStep[0]);
        }
        SVGRecoloring made = recolorings;   // Of no steps, and from there a step at a time
        for (int i = 0; i < steps.Length; i++) {
            SVGRecoloring next;
            if (!made.next.TryGetValue(steps[i], out next)) {
                SVGColorStep[] some = new SVGColorStep[i + 1];
                Array.Copy(steps, some, i + 1);
                next = new SVGRecoloring(this, some);
                made.next[steps[i]] = next;
            }
            made = next;
        }
        return made;
    }

}

internal sealed partial class SVGReader {
    // Returns what a function of an feComponentTransfer that is not a straight
    // line makes of each value of a channel, or null for another.
    private static byte[] TransferTable(XMLNode node, bool linear) {
        Func<double, double> function;
        String kind = SVGState.Trim(Attribute(node, "type"));
        if (kind.Equals("gamma")) {
            double amplitude = FilterNumber(node, "amplitude", 1.0);
            double exponent = FilterNumber(node, "exponent", 1.0);
            double offset = FilterNumber(node, "offset", 0.0);
            function = c => amplitude*Math.Pow(c, exponent) + offset;
        } else if (kind.Equals("table") || kind.Equals("discrete")) {
            List<double> v = SVGState.ParseNumbers(Short(Attribute(node, "tableValues")));
            bool discrete = kind.Equals("discrete");
            if (v == null || v.Count == 0 || (!discrete && v.Count == 2)) {
                return null;
            }
            function = c => {
                if (discrete) {
                    return v[Math.Min((int) (c*(double) v.Count), v.Count - 1)];
                }
                double at = c*(double) (v.Count - 1);
                int k = Math.Min((int) at, v.Count - 1);
                int next = Math.Min(k + 1, v.Count - 1);
                return v[k] + (at - (double) k)*(v[next] - v[k]);
            };
        } else {
            return null;
        }
        byte[] table = new byte[256];
        for (int i = 0; i < table.Length; i++) {
            double value = function(SVGColorStep.Channel(i, linear));
            if (double.IsNaN(value)) {
                value = 0.0;
            }
            table[i] = (byte) SVGColorStep.ChannelOf(value, linear);
        }
        return table;
    }

    // Returns the tables of the red, the green and the blue of an
    // feComponentTransfer whose matrix it is, or null when it does all of them.
    private static byte[][] TransferTables(XMLNode node, double[] matrix, bool linear) {
        byte[][] tables = new byte[3][];
        foreach (XMLNode child in node.GetChildren()) {
            String name = child.GetLocalName();
            if (name.Length != 7 || !name.StartsWith("feFunc", StringComparison.Ordinal)) {
                continue;
            }
            int row = "RGB".IndexOf(name[6]);
            if (row >= 0) {
                tables[row] = TransferTable(child, linear);     // The last one of a channel counts
            }
        }
        if (tables[0] == null && tables[1] == null && tables[2] == null) {
            return null;
        }
        for (int row = 0; row < 3; row++) {
            if (tables[row] != null) {
                continue;
            }
            tables[row] = new byte[256];
            for (int i = 0; i < 256; i++) {
                double value = matrix[6*row]*SVGColorStep.Channel(i, linear) + matrix[5*row + 4];
                tables[row][i] = (byte) SVGColorStep.ChannelOf(value, linear);
            }
        }
        return tables;
    }
}
}   // End of PDFjet.NET namespace
