/*
 * SVGRecolor.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.DoubleUnaryOperator;

/**
 * What the steps of the filters that change colors made of what an SVG image
 * draws, each made once.
 */
class SVGRecolor {
    static final List<Step> NONE = Collections.<Step>emptyList();

    // The work, of SVGRaster.MAX_WORK, of an operation or a stop that is
    // recolored.
    private static final int COST = 500;
    // The same of an element with a filter, which is drawn again in each of its
    // colors: filters in filters would draw it without end.
    private static final int FILTER_COST = 100000;
    // The same of a byte of a JPEG, or of a pixel of another picture, which is in
    // the PDF again in each of its colors: 50 million at most. The bytes of
    // another depend on how each port compresses them.
    private static final int PICTURE_COST = 20;
    // The colors along each side of the function that recolors a JPEG.
    private static final int GRID = 17;
    // How many parts the colors between two stops are in, where they are not on
    // a line between the new colors of the two.
    private static final int STOPS_BETWEEN = 8;

    private static final String[] ANGLE_UNITS = {"deg", "grad", "rad", "turn"};
    private static final double[] ANGLE_SCALES = {1.0, 0.9, 180.0/Math.PI, 360.0};

    private final SVGImage image;
    private final List<Step> steps;
    // By the first of the paths, which is in one group alone
    private final Map<SVGPath, List<SVGPath>> groups = new IdentityHashMap<SVGPath, List<SVGPath>>();
    private final Map<SVGGradient, SVGGradient> gradients = new IdentityHashMap<SVGGradient, SVGGradient>();
    private final Map<SVGPattern.Tile, SVGPattern.Tile> tiles =
            new IdentityHashMap<SVGPattern.Tile, SVGPattern.Tile>();
    private final Map<ImageData, ImageData> pictures = new IdentityHashMap<ImageData, ImageData>();
    final Map<Step, SVGRecolor> next = new IdentityHashMap<Step, SVGRecolor>();     // Of these steps and one more

    SVGRecolor(SVGImage image, List<Step> steps) {
        this.image = image;
        this.steps = steps;
    }

    /**
     * What a step of a filter does to the colors: the first three rows of its
     * matrix, or, of functions that are not straight lines, a table of each
     * channel.
     */
    static final class Step {
        final double[] matrix;
        final int[][] tables;   // Or null
        final boolean linear;

        private Step(double[] matrix, int[][] tables, boolean linear) {
            this.matrix = matrix;
            this.tables = tables;
            this.linear = linear;
        }

        // Returns the step, or null for one that changes no color.
        static Step of(double[] matrix, int[][] tables, boolean linear) {
            if (tables == null) {
                boolean same = true;
                for (int row = 0; row < 3; row++) {
                    for (int column = 0; column < 5; column++) {
                        same = same && matrix[5*row + column] == ((row == column) ? 1.0 : 0.0);
                    }
                }
                if (same) {
                    return null;
                }
            }
            return new Step(matrix, tables, linear);
        }

        // Returns the color, opaque, after the step.
        int recolored(int color) {
            int r = color >> 16 & 0xFF;
            int g = color >> 8 & 0xFF;
            int b = color & 0xFF;
            if (tables != null) {
                return tables[0][r] << 16 | tables[1][g] << 8 | tables[2][b];
            }
            double[] m = matrix;
            double red = channel(r, linear);
            double green = channel(g, linear);
            double blue = channel(b, linear);
            int result = 0;
            for (int row = 0; row < 3; row++) {
                double value = m[5*row]*red + m[5*row + 1]*green + m[5*row + 2]*blue + m[5*row + 3] + m[5*row + 4];
                result = result << 8 | channelOf(value, linear);
            }
            return result;
        }
    }

    // Returns the channel of sRGB, 0 to 255, from 0 to 1, in linear RGB or as it
    // is.
    static double channel(int value, boolean linear) {
        return linear ? ((double) SVGFilter.LINEARIZED[value])/65535.0 : ((double) value)/255.0;
    }

    // The other way around.
    static int channelOf(double value, boolean linear) {
        value = Math.max(0.0, Math.min(1.0, value));
        if (linear) {
            return SVGFilter.fromLinear((int) Math.floor(value*65535.0 + 0.5));
        }
        return (int) Math.floor(value*255.0 + 0.5);
    }

    // Returns the color after all the steps.
    static int recolored(List<Step> steps, int color) {
        for (Step step : steps) {
            color = step.recolored(color);
        }
        return color;
    }

    // Returns the steps, and after them the others.
    static List<Step> joined(List<Step> steps, List<Step> others) {
        if (steps.isEmpty() || others.isEmpty()) {
            return steps.isEmpty() ? others : steps;
        }
        List<Step> joined = new ArrayList<Step>(steps);
        joined.addAll(others);
        return joined;
    }

    // Returns the matrix of a saturation, 0 for gray and 1 for the colors as they
    // are, of the weights of the red and the blue in the gray.
    static double[] saturation(double s, double red, double blue) {
        double green = 1.0 - red - blue;
        double rest = 1.0 - s;
        double r = red*rest;
        double g = green*rest;
        double b = blue*rest;
        return new double[] {
            r + s, g, b, 0, 0,
            r, g + s, b, 0, 0,
            r, g, b + s, 0, 0,
            0, 0, 0, 1, 0};
    }

    // Returns the matrix that turns the hues, by degrees.
    static double[] hueRotation(double degrees) {
        double angle = (degrees % 360.0)*0.017453292519943295;
        double c = Math.cos(angle);
        double s = Math.sin(angle);
        return new double[] {
            0.213 + c*0.787 + s*-0.213, 0.715 + c*-0.715 + s*-0.715, 0.072 + c*-0.072 + s*0.928, 0, 0,
            0.213 + c*-0.213 + s*0.143, 0.715 + c*0.285 + s*0.140, 0.072 + c*-0.072 + s*-0.283, 0, 0,
            0.213 + c*-0.213 + s*-0.787, 0.715 + c*-0.715 + s*0.715, 0.072 + c*0.928 + s*0.072, 0, 0,
            0, 0, 0, 1, 0};
    }

    // Returns the matrix that takes each color times the slope, plus the
    // intercept.
    private static double[] line(double slope, double intercept) {
        return new double[] {
            slope, 0, 0, 0, intercept,
            0, slope, 0, 0, intercept,
            0, 0, slope, 0, intercept,
            0, 0, 0, 1, 0};
    }

    // Returns the matrix of a function of a filter property, such as
    // grayscale(50%), or null for another, or for one with a value it cannot have.
    static double[] function(String name, String value) {
        if (name.equals("hue-rotate")) {
            double degrees = angle(value);
            return Double.isNaN(degrees) ? null : hueRotation(degrees);
        }
        double amount = 1.0;
        if (!value.isEmpty()) {
            double scale = 1.0;
            if (value.endsWith("%")) {
                value = value.substring(0, value.length() - 1);
                scale = 0.01;
            }
            double number = SVGFilter.parse(SVGState.trim(value));
            if (!(number >= 0.0 && number <= 1e6)) {
                return null;
            }
            amount = number*scale;
        }
        double part = Math.min(1.0, amount);
        switch (name) {
        case "grayscale":
            return saturation(1.0 - part, 0.2126, 0.0722);
        case "sepia":
            double rest = 1.0 - part;
            return new double[] {
                0.393*part + rest, 0.769*part, 0.189*part, 0, 0,
                0.349*part, 0.686*part + rest, 0.168*part, 0, 0,
                0.272*part, 0.534*part, 0.131*part + rest, 0, 0,
                0, 0, 0, 1, 0};
        case "saturate":
            return saturation(amount, 0.213, 0.072);
        case "invert":
            return line(1.0 - 2.0*part, part);
        case "brightness":
            return line(amount, 0.0);
        case "contrast":
            return line(amount, 0.5 - 0.5*amount);
        default:
            return null;
        }
    }

    // Reads an angle of CSS, in degrees, and returns NaN for one it cannot read.
    private static double angle(String value) {
        double scale = 0.0;     // Of no unit only 0 is one
        for (int i = 0; i < ANGLE_UNITS.length; i++) {
            if (value.endsWith(ANGLE_UNITS[i])) {
                value = value.substring(0, value.length() - ANGLE_UNITS[i].length());
                scale = ANGLE_SCALES[i];
                break;
            }
        }
        if (value.isEmpty() && scale == 0.0) {
            return 0.0;
        }
        double number = SVGFilter.parse(value);
        if (!(Math.abs(number) <= 1e6) || scale == 0.0 && number != 0.0) {
            return Double.NaN;
        }
        return number*scale;
    }

    // Returns what a function of an feComponentTransfer that is not a straight
    // line makes of each value of a channel, or null for another.
    private static int[] transferTable(XMLNode node, boolean linear) {
        DoubleUnaryOperator function;
        String kind = SVGState.trim(SVGFilter.raw(node, "type"));
        if (kind.equals("gamma")) {
            double amplitude = SVGFilter.number(node, "amplitude", 1.0);
            double exponent = SVGFilter.number(node, "exponent", 1.0);
            double offset = SVGFilter.number(node, "offset", 0.0);
            function = c -> amplitude*Math.pow(c, exponent) + offset;
        } else if (kind.equals("table") || kind.equals("discrete")) {
            double[] v = SVGState.parseNumbers(SVGPattern.shortValue(SVGFilter.raw(node, "tableValues")));
            if (v == null || v.length == 0 || kind.equals("table") && v.length == 2) {
                return null;
            }
            int last = v.length - 1;
            if (kind.equals("discrete")) {
                function = c -> v[Math.min((int) (c*((double) v.length)), last)];
            } else {
                function = c -> {
                    double at = c*((double) last);
                    int k = Math.min((int) at, last);
                    return v[k] + (at - (double) k)*(v[Math.min(k + 1, last)] - v[k]);
                };
            }
        } else {
            return null;
        }
        int[] table = new int[256];
        for (int i = 0; i < table.length; i++) {
            double value = function.applyAsDouble(channel(i, linear));
            table[i] = channelOf(Double.isNaN(value) ? 0.0 : value, linear);
        }
        return table;
    }

    // Returns the tables of the red, the green and the blue of an
    // feComponentTransfer whose matrix it is, or null when it does all of them.
    static int[][] transferTables(XMLNode node, double[] matrix, boolean linear) {
        int[][] tables = new int[3][];
        for (XMLNode child : node.getChildren()) {
            String name = child.getLocalName();
            int row = (name.length() == 7 && name.startsWith("feFunc")) ? "RGB".indexOf(name.charAt(6)) : -1;
            if (row >= 0) {
                tables[row] = transferTable(child, linear);     // The last one of a channel counts
            }
        }
        if (tables[0] == null && tables[1] == null && tables[2] == null) {
            return null;
        }
        for (int row = 0; row < 3; row++) {
            if (tables[row] == null) {
                tables[row] = new int[256];
                for (int i = 0; i < 256; i++) {
                    tables[row][i] = channelOf(matrix[6*row]*channel(i, linear) + matrix[5*row + 4], linear);
                }
            }
        }
        return tables;
    }

    // Returns the paths in the new colors of the recoloring, themselves for null.
    static List<SVGPath> paths(SVGRecolor recolor, List<SVGPath> paths) {
        return (recolor == null) ? paths : recolor.paths(paths);
    }

    // Returns the paths in the new colors. The shapes, the clip paths and the
    // masks are those of the paths.
    List<SVGPath> paths(List<SVGPath> paths) {
        if (paths.isEmpty()) {
            return paths;
        }
        List<SVGPath> made = groups.get(paths.get(0));
        if (made != null) {
            return made;
        }
        List<SVGPath> recolored = new ArrayList<SVGPath>(paths.size());
        for (SVGPath path : paths) {
            long operations = (path.operations == null) ? 0 : path.operations.size();
            image.filterWork += COST*(1 + operations) + 8*steps.size();
            if (image.filterWork > SVGRaster.MAX_WORK) {
                return paths;   // Too much to draw, which the drawing of a filter fails on
            }
            SVGPath copied = path.clone();
            if (path.filter != null) {
                // What its filter draws is recolored, its shadows too
                image.filterWork += FILTER_COST;
                copied.filter = path.filter.recolored(steps);
            } else if (path.group != null) {
                copied.group = paths(path.group);
            } else if (path.text != null) {
                copied.text = text(path.text);
                image.recoloredTexts.add(copied);
            } else if (path.picture != null) {
                copied.picture = new SVGPicture(picture(path.picture.data), path.picture.matrix);
            } else {
                copied.fill = color(path.fill);
                copied.stroke = color(path.stroke);
                copied.gradient = gradientFill(path.gradient);
                copied.strokeGradient = gradientFill(path.strokeGradient);
                copied.pattern = pattern(path.pattern);
                copied.strokePattern = pattern(path.strokePattern);
            }
            recolored.add(copied);
        }
        groups.put(paths.get(0), recolored);
        return recolored;
    }

    private int color(int color) {
        return (color == Color.transparent) ? color : recolored(steps, color);
    }

    private SVGText text(SVGText text) {
        SVGText copied = text.clone();
        Map<SVGText.Run, SVGText.Run> made = new IdentityHashMap<SVGText.Run, SVGText.Run>();
        copied.runs = runs(text.runs, made);
        copied.all = runs(text.all, made);
        return copied;
    }

    private List<SVGText.Run> runs(List<SVGText.Run> runs, Map<SVGText.Run, SVGText.Run> made) {
        if (runs == null) {
            return null;
        }
        List<SVGText.Run> result = new ArrayList<SVGText.Run>(runs.size());
        for (SVGText.Run run : runs) {
            SVGText.Run one = made.get(run);
            if (one == null) {
                image.filterWork += (long) COST*(1 + Util.utf8(run.text).length);
                one = run.clone();
                one.fill = color(run.fill);
                one.stroke = color(run.stroke);
                one.fillGradient = gradient(run.fillGradient);
                one.strokeGradient = gradient(run.strokeGradient);
                one.fillPattern = pattern(run.fillPattern);
                one.strokePattern = pattern(run.strokePattern);
                one.lines = SVGText.Line.copyOf(run.lines);
                for (SVGText.Line line : one.lines) {
                    line.fill = color(line.fill);
                }
                made.put(run, one);
            }
            result.add(one);
        }
        return result;
    }

    SVGGradient gradient(SVGGradient g) {
        if (g == null) {
            return null;
        }
        SVGGradient made = gradients.get(g);
        if (made != null) {
            return made;
        }
        SVGGradient copied = g.clone();
        copied.stops = new ArrayList<SVGGradient.Stop>(g.stops.size());
        for (int i = 0; i < g.stops.size(); i++) {
            SVGGradient.Stop stop = g.stops.get(i);
            SVGGradient.Stop from = (i > 0) ? g.stops.get(i - 1) : stop;
            if (stop.offset > from.offset && stop.color != from.color) {
                int first = color(from.color);
                int last = color(stop.color);
                List<SVGGradient.Stop> between = new ArrayList<SVGGradient.Stop>(STOPS_BETWEEN - 1);
                boolean bent = false;
                for (int k = 1; k < STOPS_BETWEEN; k++) {
                    double part = ((double) k)/STOPS_BETWEEN;
                    int c = color(between(from.color, stop.color, part));
                    int line = between(first, last, part);
                    for (int shift = 0; shift <= 16; shift += 8) {
                        bent = bent || Math.abs((c >> shift & 0xFF) - (line >> shift & 0xFF)) > 2;
                    }
                    between.add(new SVGGradient.Stop(from.offset + part*(stop.offset - from.offset), c,
                            from.opacity + part*(stop.opacity - from.opacity)));
                }
                if (bent) {
                    copied.stops.addAll(between);
                }
            }
            copied.stops.add(new SVGGradient.Stop(stop.offset, color(stop.color), stop.opacity));
        }
        image.filterWork += (long) COST*copied.stops.size();
        gradients.put(g, copied);
        return copied;
    }

    // Returns the color that part of the way from one to the other.
    private static int between(int from, int to, double part) {
        int result = 0;
        for (int shift = 16; shift >= 0; shift -= 8) {
            double a = (double) (from >> shift & 0xFF);
            double b = (double) (to >> shift & 0xFF);
            result = result << 8 | (int) Math.floor(a + part*(b - a) + 0.5);
        }
        return result;
    }

    private SVGGradient.Fill gradientFill(SVGGradient.Fill f) {
        if (f == null) {
            return null;
        }
        SVGGradient.Fill copied = f.clone();
        copied.color = color(f.color);
        copied.gradient = gradient(f.gradient);
        if (copied.gradient != null) {
            double pieces = (f.span[1] - f.span[0])*((double) (copied.gradient.stops.size() + 1));
            image.filterWork += (long) (pieces*COST);
            if (image.filterWork <= SVGRaster.MAX_WORK) {
                copied.shading = copied.gradient.shadingDictionary(f.spanCoords, f.span[0], f.span[1], false);
            }
        }
        return copied;
    }

    private SVGPattern.Fill pattern(SVGPattern.Fill f) {
        if (f == null) {
            return null;
        }
        SVGPattern.Fill copied = f.clone();
        copied.averaged = false;
        copied.unread = false;
        copied.mean = 0;
        copied.meanAlpha = 0.0;
        if (f.tile != null) {
            SVGPattern.Tile tile = tiles.get(f.tile);
            if (tile == null) {
                tile = new SVGPattern.Tile(paths(f.tile.paths), f.tile.matrix);
                tiles.put(f.tile, tile);
            }
            copied.tile = tile;
        }
        return copied;
    }

    private static void put(byte[] colors, int i, int color) {
        colors[i] = (byte) (color >> 16);
        colors[i + 1] = (byte) (color >> 8);
        colors[i + 2] = (byte) color;
    }

    // Returns the picture in the new colors: a JPEG through a function, and
    // another with its pixels, or the colors of its palette, changed. A CMYK JPEG,
    // and data that cannot be read, stay as they are.
    ImageData picture(ImageData data) {
        ImageData made = pictures.get(data);
        if (made != null) {
            return made;
        }
        long size = (long) data.pixelWidth*(long) data.pixelHeight;
        if (data.imageType == ImageType.JPG) {
            size = data.data.length;
        }
        image.filterWork += PICTURE_COST*size;
        if (image.filterWork > SVGRaster.MAX_WORK) {
            return data;
        }
        made = data;
        if ("DeviceCMYK".equals(data.colorSpace)) {
            made = data;
        } else if (data.palette != null) {
            byte[] from = data.palette;
            byte[] palette = new byte[from.length];
            for (int i = 0; i + 2 < from.length; i += 3) {
                put(palette, i, color((from[i] & 0xFF) << 16 | (from[i + 1] & 0xFF) << 8 | from[i + 2] & 0xFF));
            }
            made = data.withPalette(palette);
        } else if ("DeviceGray".equals(data.colorSpace) && data.bitsPerComponent <= 8) {
            int levels = 1 << data.bitsPerComponent;
            byte[] palette = new byte[3*levels];
            for (int i = 0; i < levels; i++) {
                put(palette, 3*i, color(i*255/(levels - 1)*0x010101));
            }
            made = data.withPalette(palette);
        } else if (data.imageType == ImageType.JPG) {
            image.filterWork += 8L*GRID*GRID*GRID*steps.size();
            byte[] samples = new byte[3*GRID*GRID*GRID];
            int at = 0;
            for (int b = 0; b < GRID; b++) {    // The red varies the fastest
                for (int g = 0; g < GRID; g++) {
                    for (int r = 0; r < GRID; r++) {
                        put(samples, at, color(level(r) << 16 | level(g) << 8 | level(b)));
                        at += 3;
                    }
                }
            }
            made = data.withFunction(SVGRaster.deflated(samples));
        } else {
            ImageData changed = pixels(data);
            if (changed != null) {
                made = changed;
            }
        }
        pictures.put(data, made);
        return made;
    }

    // Returns the value, 0 to 255, of a color along a side of the function.
    private static int level(int i) {
        return (i*255 + (GRID - 1)/2)/(GRID - 1);
    }

    // Returns the picture of a PNG of 16 bits, or of red, green and blue, of a
    // BMP or of a WebP, with its pixels in the new colors, and with the alpha of its
    // transparent color, or null for data that cannot be read.
    private ImageData pixels(ImageData data) {
        byte[][] alpha = {null};
        byte[] pixels = pixels(data, alpha);
        if (pixels == null) {
            return null;
        }
        return data.withPixels(SVGRaster.deflated(pixels),
                (alpha[0] != null) ? SVGRaster.deflated(alpha[0]) : data.alpha);
    }

    // Returns the red, the green and the blue of each pixel, and sets madeAlpha to the
    // alpha of a picture with a transparent color.
    byte[] pixels(ImageData data, byte[][] madeAlpha) {
        int w = data.pixelWidth;
        int h = data.pixelHeight;
        image.filterWork += (long) w*(long) h*8*steps.size();
        if (image.filterWork > SVGRaster.MAX_WORK) {
            return null;
        }
        int colors = "DeviceGray".equals(data.colorSpace) ? 1 : 3;
        int size = data.bitsPerComponent/8;
        int row = w*colors*size;
        int filtered = (data.decodeColors != 0) ? 1 : 0;    // The filter type of each row of a PNG
        byte[] samples;
        try {
            samples = Decompressor.inflateExact(data.data, h*(row + filtered)).data;
        } catch (Exception e) {
            return null;
        }
        if (samples.length != h*(row + filtered)) {
            return null;
        }
        if (filtered != 0) {
            samples = Decompressor.applyPredictor(samples, 15, colors, data.bitsPerComponent, w);
            if (samples.length != h*row) {
                return null;
            }
        }
        int[] mask = data.colorKeyMask;
        byte[] alpha = (mask != null) ? new byte[w*h] : null;
        byte[] pixels = new byte[3*w*h];
        // The colors made last, as most pixels are of a color of one near them
        int[] known = new int[4096];
        int[] made = new int[4096];
        Arrays.fill(known, -1);
        for (int i = 0; i < w*h; i++) {
            int at = i*colors*size;
            int c = samples[at] & 0xFF;
            if (colors == 3) {
                c = c << 16 | (samples[at + size] & 0xFF) << 8 | samples[at + 2*size] & 0xFF;
            } else {
                c = c << 16 | c << 8 | c;
            }
            int slot = (c ^ c >> 9) & 4095;
            if (known[slot] != c) {
                known[slot] = c;
                made[slot] = color(c);
            }
            put(pixels, 3*i, made[slot]);
            for (int k = 0; alpha != null && k < colors; k++) {
                int sample = samples[at + k*size] & 0xFF;
                if (size == 2) {
                    sample = sample << 8 | samples[at + k*size + 1] & 0xFF;
                }
                if (sample != mask[2*k]) {
                    alpha[i] = (byte) 255;
                }
            }
        }
        madeAlpha[0] = alpha;
        return pixels;
    }
}   // End of SVGRecolor.java
