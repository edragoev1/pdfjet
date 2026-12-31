/*
 * SVGPixels.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.Arrays;
import java.util.HashSet;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Set;

/**
 * Draws a filter as pixels, one whose steps SVGFilter.layers cannot say exactly:
 * each step from those of the steps before it, as the Filter Effects Module of the
 * W3C defines it, and what comes out is a picture.
 */
class SVGPixels {
    private static final int ONE = SVGRaster.ONE;

    // How many values of a channel a function is worked out for.
    private static final int LEVELS = 4096;

    // The most numbers of the kernelMatrix of an feConvolveMatrix.
    private static final int MAX_KERNEL = 1024;

    private static final double[] SAME = {
        1, 0, 0, 0, 0,
        0, 1, 0, 0, 0,
        0, 0, 1, 0, 0,
        0, 0, 0, 1, 0};

    // The steps that bring what is outside the region into it, as in a browser, when
    // their input is the element.
    static final Set<String> MOVES_SOURCE = new HashSet<String>(Arrays.asList(
            "feOffset", "feGaussianBlur", "feMorphology", "feDropShadow"));

    /**
     * What a step of a filter needs to be drawn as pixels, besides what an
     * SVGFilter.Step has.
     */
    static final class Step implements Cloneable {
        final String[] box = {"", "", "", ""};  // Its x, y, width and height, "" for one not given
        boolean given = false;          // One of them is
        float fontSize = 0f;            // Of the element, when one of them is in its units
        SVGFilter region = null;        // The filter it is of, one of several, or null
        double[] matrix = null;         // Of feColorMatrix
        Transfer[] transfer = null;     // Of feComponentTransfer, null for a channel that stays
        Convolution convolve = null;
        FilterImage image = null;
        SVGNoise noise = null;
        SVGLight light = null;
        double scale = 0.0;             // Of feDisplacementMap
        final int[] channels = {0, 0};  // Its xChannelSelector and yChannelSelector, 0 the alpha

        // Returns a copy, of the same parts.
        @Override
        protected Step clone() {
            try {
                return (Step) super.clone();
            } catch (CloneNotSupportedException e) {
                throw new IllegalStateException(e);
            }
        }

        // Reads the rest of a primitive of a filter.
        static Step read(SVGReader r, XMLNode node, SVGFilter.Step step) throws Exception {
            Step p = new Step();
            String[] names = {"x", "y", "width", "height"};
            for (int i = 0; i < names.length; i++) {
                p.box[i] = SVGFilter.attribute(node, names[i]);
                p.given = p.given || !p.box[i].isEmpty();
            }
            p.fontSize = r.fontSizeOf(node, p.box);
            switch (step.name) {
            case "feColorMatrix":
                p.matrix = step.matrix;
                if (SVGState.trim(SVGFilter.raw(node, "type")).equals("luminanceToAlpha")) {
                    p.matrix = new double[20];
                    p.matrix[15] = 0.2125;
                    p.matrix[16] = 0.7154;
                    p.matrix[17] = 0.0721;
                }
                break;
            case "feComponentTransfer":
                p.transfer = new Transfer[4];
                for (XMLNode child : node.getChildren()) {
                    String name = child.getLocalName();
                    int channel = (name.length() == 7 && name.startsWith("feFunc"))
                            ? "ARGB".indexOf(name.charAt(6)) : -1;
                    if (channel >= 0) {
                        p.transfer[channel] = Transfer.read(child);
                    }
                }
                break;
            case "feConvolveMatrix":
                p.convolve = Convolution.read(node);
                break;
            case "feTurbulence":
                p.noise = SVGNoise.read(node);
                break;
            case "feDisplacementMap":
                p.scale = SVGFilter.number(node, "scale", 0.0);
                p.channels[0] = channelOf(SVGFilter.attribute(node, "xChannelSelector"));
                p.channels[1] = channelOf(SVGFilter.attribute(node, "yChannelSelector"));
                break;
            case "feDiffuseLighting":
            case "feSpecularLighting":
                p.light = SVGLight.read(r, node);
                break;
            case "feImage":
                p.image = new FilterImage();
                p.image.aspect = SVGFilter.attribute(node, "preserveAspectRatio");
                String id = SVGReader.href(node);
                XMLNode target = (id == null) ? null : r.ids.get(id);
                String href = SVGReader.hrefValue(node);
                if (target != null) {
                    p.image.tile = r.readFilterImage(target);
                } else if (SVGPicture.isSVG(href)) {
                    SVGPicture.File file = r.fileOf(node, href);
                    p.image.tile = r.readFilterFile(file);
                    p.image.size = file.natural;
                } else {
                    p.image.picture = r.readPicture(href, true);
                }
                break;
            default:
                break;
            }
            return p;
        }

        // Returns the channel of the letter, the alpha for what is not one.
        private static int channelOf(String letter) {
            return (letter.length() == 1) ? Math.max(0, "ARGB".indexOf(letter)) : 0;
        }
    }

    /** A function of an feComponentTransfer. */
    static final class Transfer {
        final char kind;        // 't' for a table, 'd' for a discrete one, 'l' for a line and 'g' for a gamma
        private double[] values = null;
        private double a = 0.0;     // The slope and the intercept, or the amplitude and the offset
        private double b = 0.0;
        private double power = 0.0;
        private char[] table = null;    // Its values for each of the levels, once they are asked for

        private Transfer(char kind) {
            this.kind = kind;
        }

        // Reads a function, and returns null for one that changes nothing.
        static Transfer read(XMLNode node) {
            String type = SVGState.trim(SVGFilter.raw(node, "type"));
            Transfer f = null;
            if (type.equals("linear")) {
                f = new Transfer('l');
                f.a = SVGFilter.number(node, "slope", 1.0);
                f.b = SVGFilter.number(node, "intercept", 0.0);
            } else if (type.equals("gamma")) {
                f = new Transfer('g');
                f.a = SVGFilter.number(node, "amplitude", 1.0);
                f.b = SVGFilter.number(node, "offset", 0.0);
                f.power = SVGFilter.number(node, "exponent", 1.0);
            } else if (type.equals("table") || type.equals("discrete")) {
                double[] values = SVGState.parseNumbers(
                        SVGPattern.shortValue(SVGFilter.raw(node, "tableValues")));
                if (values != null && values.length > 0) {
                    f = new Transfer(type.charAt(0));
                    f.values = values;
                }
            }
            return f;
        }

        // Returns the value of the function, from 0 to 1.
        double of(double c) {
            double value = c;
            if (kind == 't') {
                double at = c*((double) (values.length - 1));
                int k = Math.min((int) at, values.length - 1);
                int next = Math.min(k + 1, values.length - 1);
                value = values[k] + (at - (double) k)*(values[next] - values[k]);
            } else if (kind == 'd') {
                value = values[Math.min((int) (c*((double) values.length)), values.length - 1)];
            } else if (kind == 'l') {
                value = a*c + b;
            } else {
                value = a*Math.pow(c, power) + b;
            }
            return Double.isNaN(value) ? 0.0 : Math.max(0.0, Math.min(1.0, value));
        }

        // Returns the values of the function for each of the levels, worked out
        // once.
        char[] levels() {
            if (table == null) {
                table = new char[LEVELS];
                for (int i = 0; i < LEVELS; i++) {
                    table[i] = (char) SVGRaster.fixed(of(((double) i)/((double) (LEVELS - 1))));
                }
            }
            return table;
        }
    }

    /** What an feConvolveMatrix does. */
    static final class Convolution {
        int columns;
        int rows;
        int targetX;
        int targetY;
        double[] kernel;        // Divided already, and turned around as it is used
        double bias;
        String edge;
        boolean keepsAlpha;

        // Reads an feConvolveMatrix, and returns null for one that is an error,
        // which draws nothing.
        static Convolution read(XMLNode node) {
            double[] order = {3.0, 3.0};
            String value = SVGPattern.shortValue(SVGFilter.raw(node, "order"));
            if (!value.isEmpty()) {
                double[] numbers = SVGState.parseNumbers(value);
                if (numbers == null || numbers.length == 0 || numbers.length > 2) {
                    return null;
                }
                order[0] = numbers[0];
                order[1] = numbers[numbers.length - 1];
            }
            for (double v : order) {
                if (!(v >= 1.0 && v <= (double) MAX_KERNEL) || v != Math.floor(v)) {
                    return null;
                }
            }
            Convolution c = new Convolution();
            c.columns = (int) order[0];
            c.rows = (int) order[1];
            c.edge = SVGState.trim(SVGFilter.raw(node, "edgeMode"));
            c.bias = SVGFilter.number(node, "bias", 0.0);
            c.keepsAlpha = SVGState.trim(SVGFilter.raw(node, "preserveAlpha")).equals("true");
            String numbers = SVGFilter.raw(node, "kernelMatrix");
            if (c.columns*c.rows > MAX_KERNEL || Util.utf8(numbers).length > 40*MAX_KERNEL) {
                return null;
            }
            double[] kernel = SVGState.parseNumbers(numbers);
            if (kernel == null || kernel.length != c.columns*c.rows) {
                return null;
            }
            double divisor = SVGFilter.number(node, "divisor", 0.0);
            if (divisor == 0.0) {
                for (double v : kernel) {
                    divisor += v;
                }
                if (divisor == 0.0) {
                    divisor = 1.0;
                }
            }
            for (int i = 0; i < kernel.length; i++) {
                kernel[i] /= divisor;
                if (!(Math.abs(kernel[i]) < 1e12)) {
                    return null;
                }
            }
            c.kernel = kernel;
            double x = SVGFilter.number(node, "targetX", Math.floor(order[0]/2.0));
            double y = SVGFilter.number(node, "targetY", Math.floor(order[1]/2.0));
            if (!(x >= 0.0 && x < order[0] && y >= 0.0 && y < order[1]) || x != Math.floor(x) || y != Math.floor(y)) {
                return null;
            }
            c.targetX = (int) x;
            c.targetY = (int) y;
            return c;
        }
    }

    /** What an feImage draws: a picture or an element. */
    static final class FilterImage {
        ImageData picture = null;
        String aspect = "";
        SVGPattern.Tile tile = null;
        // Of a tile that is a file of its own, fitted in the box as a picture is
        double[] size = {0.0, 0.0};
    }

    /**
     * The red, the green and the blue of each pixel of a picture, and their alpha, or
     * null for one that has none.
     */
    static final class Samples {
        final byte[] colors;
        final byte[] alpha;

        Samples(byte[] colors, byte[] alpha) {
            this.colors = colors;
            this.alpha = alpha;
        }
    }

    // What a step draws: its pixels, in linear RGB or in sRGB, and the box they are
    // in, in the user space of the element.
    private static final class Result {
        char[][] plane;
        boolean linear;
        SVGBox box;
        SVGBox whole;       // Before the region of the filter cuts it
    }

    final SVGRaster raster;
    final SVGFilterDraw.ElementFilter element;
    final SVGBox bounds;        // The bounding box of the element
    final double[] across;      // The pixels in a unit across and down, of a blur and the like
    private final SVGFilter filter;
    private final List<SVGPath> paths;
    private final SVGBox region;
    private final double[] matrix;      // From the user space of the element to the pixels
    private final double[] inverse;
    private final Result[] results;
    private char[][] source = null;
    private char[][] all = null;        // The element, with what is outside the region of the filter

    // Of what the filter of an element draws of the paths. The bounds are the bounding
    // box of the element, and the region that of the filter, in its user space.
    SVGPixels(SVGRaster raster, SVGFilterDraw.ElementFilter element, List<SVGPath> paths, SVGBox bounds,
            SVGBox region) {
        this.raster = raster;
        this.element = element;
        this.filter = element.filter;
        this.paths = paths;
        this.bounds = bounds;
        this.region = region;
        double[] m = SVGState.multiply(raster.matrix, element.matrix);
        this.matrix = m;
        this.inverse = SVGRaster.finiteInverse(m);
        double x = SVGCurve.distance(m[0], m[1]);
        double y = SVGCurve.distance(m[2], m[3]);
        boolean turned = Math.abs(m[1]) > Math.abs(m[0]);   // On its side
        this.across = turned ? new double[] {y, x} : new double[] {x, y};
        this.results = new Result[filter.steps.size()];
    }

    // Returns what the filter draws, in sRGB, or null for nothing.
    char[][] draw() {
        SVGBox extent = new SVGBox(Double.NEGATIVE_INFINITY, Double.NEGATIVE_INFINITY,
                Double.POSITIVE_INFINITY, Double.POSITIVE_INFINITY);
        double[] toElement = SVGRaster.finiteInverse(element.matrix);
        if (toElement != null) {    // The element, with its strokes
            extent = raster.image.extent(paths, toElement, true);
        }
        if (inverse == null) {
            return null;
        }
        // The last step that needs each of the results
        int[] last = new int[results.length];
        for (int i = 0; i < results.length; i++) {
            for (int input : filter.steps.get(i).inputs) {
                if (input >= 0) {
                    last[input] = i;
                }
            }
        }
        for (int i = 0; i < results.length; i++) {
            results[i] = step(filter.steps.get(i), extent);
            if (raster.spent || raster.unread) {
                return null;
            }
            for (int k = 0; k < i; k++) {
                if (last[k] <= i) {
                    results[k] = null;      // Its pixels are not needed
                }
            }
        }
        Result result = results[results.length - 1];
        char[][] drawn = in(result.plane, result.linear, false);
        cut(drawn, region);
        if (!element.recolor.isEmpty() && !raster.spent) {
            recolor(drawn, element.recolor);
        }
        return drawn;
    }

    // Changes the colors of the plane by the steps.
    private void recolor(char[][] plane, List<SVGRecolor.Step> steps) {
        if (plane.length < 4 || !raster.spend(24L*steps.size()*plane[0].length)) {
            return;
        }
        int known = -1;
        int made = 0;
        for (int i = 0; i < plane[0].length; i++) {
            long alpha = plane[0][i];
            if (alpha == 0) {
                continue;
            }
            int color = 0;
            for (int k = 1; k < 4; k++) {
                color = color << 8 | (int) Math.min(255, (((long) plane[k][i])*255 + alpha/2)/alpha);
            }
            if (color != known) {
                known = color;
                made = SVGRecolor.recolored(steps, color);
            }
            for (int k = 1; k < 4; k++) {
                plane[k][i] = (char) SVGRaster.times((made >> (24 - 8*k) & 0xFF)*257, (int) alpha);
            }
        }
    }

    // Returns the plane in linear RGB or in sRGB, itself when it is.
    private char[][] in(char[][] plane, boolean linear, boolean wanted) {
        if (linear == wanted) {
            return plane;
        }
        char[][] copied = copied(plane);
        if (!raster.spent) {
            SVGRaster.convert(copied, wanted);
        }
        return copied;
    }

    private char[][] copied(char[][] plane) {
        char[][] copied = raster.newPlane(true);
        for (int k = 0; k < plane.length; k++) {
            copy(copied[k], plane[k]);
        }
        return copied;
    }

    // Copies a channel, of which there may be none once too much is drawn.
    private static void copy(char[] to, char[] from) {
        System.arraycopy(from, 0, to, 0, Math.min(from.length, to.length));
    }

    // Returns the pixels of an input of a step, in linear RGB or in sRGB, which are
    // not changed; whole is for the element with what is outside the region.
    private char[][] input(int input, boolean linear, boolean whole, SVGBox extent) {
        if (input >= 0) {
            return in(results[input].plane, results[input].linear, linear);
        }
        if (source == null) {
            source = raster.newPlane(true);
            raster.draw(source, paths);
            all = source;       // With what is outside the region, for the steps that move it
            if (!region.contains(extent)) {
                source = copied(all);
                cut(source, region);
            }
        }
        char[][] drawn = whole ? all : source;
        if (input == SVGFilter.SOURCE_GRAPHIC) {
            return in(drawn, false, linear);
        }
        char[][] shape = raster.newPlane(true);
        copy(shape[0], drawn[0]);
        return shape;
    }

    // Finds the subregion of the step: as given, or around those of its inputs, or the
    // region of the filter; and the same before the region cuts it.
    private void findBox(SVGFilter.Step step, Result result) {
        SVGFilter filter = this.filter;
        SVGBox region = this.region;
        if (step.pixels.region != null) {   // One of several filters
            filter = step.pixels.region;
            SVGBox own = filter.regionOf(element, bounds);
            if (own != null) {
                region = region.within(own);
            }
        } else if (filter.unbounded) {      // A function has none of its own
            result.box = region;
            result.whole = region;
            return;
        }
        SVGBox uncut = SVGBox.NONE;
        SVGBox box = SVGBox.NONE;
        boolean tiles = step.name.equals("feTile");
        if (step.inputs.length == 0 || tiles) {
            box = region;
        }
        for (int input : step.inputs) {
            if (input < 0) {
                box = region;
                uncut = region;
            } else if (!tiles) {
                box = box.with(results[input].box);
                uncut = uncut.with(results[input].whole);
            }
        }
        if (!step.pixels.given) {
            result.box = box.within(region);
            result.whole = uncut.isEmpty() ? box : uncut;
            return;
        }
        double[] view = element.viewport;
        double[] size = {bounds.x1 - bounds.x0, bounds.y1 - bounds.y0};
        double[] corner = {bounds.x0, bounds.y0};
        SVGBox around = box.isEmpty() ? region : box;   // What is not given is as it is without the others
        double[] given = {around.x0, around.y0, around.x1 - around.x0, around.y1 - around.y0};
        for (int i = 0; i < given.length; i++) {
            String value = step.pixels.box[i];
            if (value.isEmpty()) {
                continue;
            }
            int k = i & 1;
            if (filter.inBox) {
                given[i] = SVGGradient.fraction(value, 0.0)*size[k];
                if (i < 2) {
                    given[i] += corner[k];
                }
            } else {
                given[i] = SVGReader.viewportLength(value, view[k], 0.0, step.pixels.fontSize);
            }
        }
        result.box = SVGBox.NONE;
        result.whole = SVGBox.NONE;
        if (given[2] > 0.0 && given[3] > 0.0) {
            result.whole = new SVGBox(given[0], given[1], given[0] + given[2], given[1] + given[3]);
            result.box = result.whole.within(region);
        }
    }

    // Leaves of the plane what is in the box.
    private void cut(char[][] plane, SVGBox box) {
        SVGRaster r = raster;
        SVGBox pixels = box.around(matrix);
        boolean upright = matrix[1] == 0.0 && matrix[2] == 0.0;
        if (upright && pixels.x0 <= 0.01 && pixels.y0 <= 0.01
                && pixels.x1 >= ((double) r.width) - 0.01 && pixels.y1 >= ((double) r.height) - 0.01) {
            return;
        }
        SVGRaster.Cover cover = null;
        if (!box.isEmpty()) {
            cover = r.coverage(r.polygons(box.operations(matrix), SVGRaster.inverseOf(r.matrix)), false);
        }
        if (r.spent || !r.spend((long) r.width*r.height)) {
            return;
        }
        for (int y = 0; y < r.height; y++) {
            for (int x = 0; x < r.width; x++) {
                int inside = 0;
                if (cover != null && x >= cover.x && x < cover.x + cover.width
                        && y >= cover.y && y < cover.y + cover.height) {
                    inside = cover.values[(y - cover.y)*cover.width + x - cover.x];
                }
                if (inside == ONE) {
                    continue;
                }
                int at = y*r.width + x;
                for (char[] channel : plane) {
                    channel[at] = (char) SVGRaster.times(channel[at], inside);
                }
            }
        }
    }

    // Returns the point of the user space of the middle of a pixel.
    double[] pointOf(int px, int py) {
        double[] m = inverse;
        double dx = ((double) px) + 0.5;
        double dy = ((double) py) + 0.5;
        return new double[] {m[0]*dx + m[2]*dy + m[4], m[1]*dx + m[3]*dy + m[5]};
    }

    // Draws a step of the filter.
    private Result step(SVGFilter.Step step, SVGBox extent) {
        SVGRaster r = raster;
        Result result = new Result();
        result.linear = step.linear;
        findBox(step, result);
        double scaleX = 1.0;
        double scaleY = 1.0;
        if (isInBox(step)) {
            scaleX = bounds.x1 - bounds.x0;
            scaleY = bounds.y1 - bounds.y0;
        }
        double x = step.x*scaleX;
        double y = step.y*scaleY;
        char[][] in = null;
        char[][] in2 = null;
        boolean merges = step.name.equals("feMerge");
        if (step.inputs.length > 0 && !merges) {
            in = input(step.inputs[0], step.linear, MOVES_SOURCE.contains(step.name), extent);
        }
        if (step.inputs.length > 1 && !merges) {
            in2 = input(step.inputs[1], step.linear, false, extent);
        }
        char[][] out = r.newPlane(true);
        result.plane = out;
        long size = (long) r.width*r.height;
        if (r.spent || r.unread || !r.spend(8*size)) {
            return result;
        }
        double[] m = matrix;
        switch (step.name) {
        case "feFlood":
            flood(out, step.color, step.alpha, step.linear);
            break;
        case "feOffset":
            r.shift(out, in, m[0]*x + m[2]*y, m[1]*x + m[3]*y);
            break;
        case "feGaussianBlur":
            for (int k = 0; k < in.length; k++) {
                copy(out[k], in[k]);
                r.blur(out[k], x*across[0], y*across[1]);
            }
            break;
        case "feDropShadow":
            char[][] shape = r.newPlane(true);
            copy(shape[0], in[0]);
            r.blur(shape[0], step.k[0]*scaleX*across[0], step.k[1]*scaleY*across[1]);
            char[][] moved = r.newPlane(true);
            if (r.spent) {
                return result;
            }
            r.shift(moved, shape, m[0]*x + m[2]*y, m[1]*x + m[3]*y);
            flood(out, step.color, step.alpha, step.linear);
            keep(out, moved[0]);
            over(out, in);
            break;
        case "feMorphology":
            for (int k = 0; k < in.length; k++) {
                copy(out[k], in[k]);
                if (x > 0.0 || y > 0.0) {
                    r.spread(out[k], x*across[0], y*across[1], !step.operator.equals("dilate"));
                }
            }
            break;
        case "feMerge":
            for (int input : step.inputs) {
                char[][] layer = input(input, step.linear, false, extent);
                if (r.spend(8*size) && !r.unread) {
                    over(out, layer);
                }
            }
            break;
        case "feBlend":
            blend(out, in, in2, step.blend);
            break;
        case "feComposite":
            composite(out, in, in2, step);
            break;
        case "feColorMatrix":
            colorMatrix(out, in, step.pixels.matrix);
            break;
        case "feComponentTransfer":
            transfer(out, in, step.pixels.transfer);
            break;
        case "feConvolveMatrix":
            convolve(out, in, step.pixels.convolve);
            break;
        case "feDisplacementMap":
            displace(out, in, in2, step.pixels.scale*Math.sqrt(Math.abs(scaleX*scaleY)), step.pixels.channels);
            break;
        case "feTile":
            tile(out, in, (step.inputs[0] >= 0) ? results[step.inputs[0]].whole : region);
            break;
        case "feImage":
            image(out, step.pixels.image, result.whole);
            if (step.linear && !r.spent && !r.unread) {
                SVGRaster.convert(out, true);
            }
            break;
        case "feTurbulence":
            if (step.pixels.noise != null) {
                step.pixels.noise.draw(this, out, result.box);
            }
            break;
        case "feDiffuseLighting":
        case "feSpecularLighting":
            if (step.pixels.light != null) {
                step.pixels.light.draw(this, out, in[0], step);
            }
            break;
        default:
            for (int k = 0; in != null && k < out.length; k++) {
                copy(out[k], in[k]);
            }
            break;
        }
        if (!r.spent) {
            cut(out, result.box);
        }
        return result;
    }

    // Returns true when the numbers of the step are parts of the bounding box.
    boolean isInBox(SVGFilter.Step step) {
        return filter.inBox || step.pixels.region != null && step.pixels.region.inBox;
    }

    // Fills the plane with the color.
    private static void flood(char[][] out, int color, double alpha, boolean linear) {
        int a = SVGRaster.fixed(alpha);
        Arrays.fill(out[0], (char) a);
        for (int k = 1; k < 4; k++) {
            int value = color >> (24 - 8*k) & 0xFF;
            value = linear ? SVGFilter.LINEARIZED[value] : value*257;
            Arrays.fill(out[k], (char) SVGRaster.times(value, a));
        }
    }

    // Leaves of the plane what the coverage has.
    static void keep(char[][] plane, char[] cover) {
        for (char[] channel : plane) {
            for (int i = 0; i < channel.length; i++) {
                channel[i] = (char) SVGRaster.times(channel[i], cover[i]);
            }
        }
    }

    // Draws the layer over what is in the plane.
    static void over(char[][] plane, char[][] layer) {
        for (int i = 0; i < layer[0].length; i++) {
            int alpha = layer[0][i];
            if (alpha == 0) {
                continue;
            }
            int rest = ONE - alpha;
            for (int k = 0; k < plane.length; k++) {
                plane[k][i] = (char) Math.min(ONE, SVGRaster.times(plane[k][i], rest) + layer[k][i]);
            }
        }
    }

    // Puts the two inputs of an feComposite together.
    private static void composite(char[][] out, char[][] in, char[][] in2, SVGFilter.Step step) {
        if (step.operator.equals("arithmetic")) {
            double[] k = step.k;
            for (int i = 0; i < out[0].length; i++) {
                for (int n = 0; n < out.length; n++) {
                    double a = ((double) in[n][i])/ONE;
                    double b = ((double) in2[n][i])/ONE;
                    int value = SVGRaster.fixed(k[0]*a*b + k[1]*a + k[2]*b + k[3]);
                    out[n][i] = (char) ((n > 0) ? Math.min(value, out[0][i]) : value);
                }
            }
            return;
        }
        for (int i = 0; i < out[0].length; i++) {
            int a = in[0][i];
            int b = in2[0][i];
            int fa = ONE;
            int fb = ONE - a;
            switch (step.operator) {
            case "in":
                fa = b;
                fb = 0;
                break;
            case "out":
                fa = ONE - b;
                fb = 0;
                break;
            case "atop":
                fa = b;
                break;
            case "xor":
                fa = ONE - b;
                break;
            case "lighter":
                fb = ONE;
                break;
            default:
                break;
            }
            for (int n = 0; n < out.length; n++) {
                out[n][i] = (char) Math.min(ONE, SVGRaster.times(in[n][i], fa) + SVGRaster.times(in2[n][i], fb));
            }
        }
    }

    // Blends the first input with the second, under it.
    static void blend(char[][] out, char[][] in, char[][] in2, BlendMode mode) {
        double[] source = new double[3];
        double[] backdrop = new double[3];
        for (int i = 0; i < out[0].length; i++) {
            int a = in[0][i];
            int b = in2[0][i];
            if (a == 0 || b == 0 || mode == null) {
                for (int n = 0; n < out.length; n++) {
                    out[n][i] = (char) Math.min(ONE, in[n][i] + SVGRaster.times(in2[n][i], ONE - a));
                }
                continue;
            }
            for (int n = 0; n < 3; n++) {
                source[n] = Math.min(1.0, ((double) in[n + 1][i])/((double) a));
                backdrop[n] = Math.min(1.0, ((double) in2[n + 1][i])/((double) b));
            }
            double[] mixed = blended(mode, backdrop, source);
            out[0][i] = (char) Math.min(ONE, a + SVGRaster.times(b, ONE - a));
            int both = SVGRaster.times(a, b);
            for (int n = 0; n < 3; n++) {
                int value = SVGRaster.times(in[n + 1][i], ONE - b) + SVGRaster.times(in2[n + 1][i], ONE - a)
                        + SVGRaster.times(SVGRaster.fixed(mixed[n]), both);
                out[n + 1][i] = (char) Math.min(ONE, value);
            }
        }
    }

    // Returns the color of the source blended with the backdrop, by the formulas of
    // ISO 32000-1, 11.3.5.
    static double[] blended(BlendMode mode, double[] b, double[] s) {
        switch (mode) {
        case HUE:
            return withLuminosity(withSaturation(s, saturationOf(b)), luminosityOf(b));
        case SATURATION:
            return withLuminosity(withSaturation(b, saturationOf(s)), luminosityOf(b));
        case COLOR:
            return withLuminosity(s, luminosityOf(b));
        case LUMINOSITY:
            return withLuminosity(b, luminosityOf(s));
        default:
            double[] result = new double[3];
            for (int i = 0; i < 3; i++) {
                result[i] = blended(mode, b[i], s[i]);
            }
            return result;
        }
    }

    private static double hard(double b, double s) {
        if (s <= 0.5) {
            return b*(2.0*s);
        }
        s = 2.0*s - 1.0;
        return b + s - b*s;
    }

    private static double blended(BlendMode mode, double b, double s) {
        switch (mode) {
        case MULTIPLY:
            return b*s;
        case SCREEN:
            return b + s - b*s;
        case OVERLAY:
            return hard(s, b);
        case DARKEN:
            return Math.min(b, s);
        case LIGHTEN:
            return Math.max(b, s);
        case COLOR_DODGE:
            if (b == 0.0) {
                return 0.0;
            }
            return (s >= 1.0) ? 1.0 : Math.min(1.0, b/(1.0 - s));
        case COLOR_BURN:
            if (b >= 1.0) {
                return 1.0;
            }
            return (s <= 0.0) ? 0.0 : 1.0 - Math.min(1.0, (1.0 - b)/s);
        case HARD_LIGHT:
            return hard(b, s);
        case SOFT_LIGHT:
            if (s <= 0.5) {
                return b - (1.0 - 2.0*s)*b*(1.0 - b);
            }
            double d = (b <= 0.25) ? ((16.0*b - 12.0)*b + 4.0)*b : Math.sqrt(b);
            return b + (2.0*s - 1.0)*(d - b);
        case DIFFERENCE:
            return Math.abs(b - s);
        case EXCLUSION:
            return b + s - 2.0*b*s;
        default:
            return s;
        }
    }

    private static double luminosityOf(double[] c) {
        return 0.3*c[0] + 0.59*c[1] + 0.11*c[2];
    }

    private static double least(double[] c) {
        return Math.min(c[0], Math.min(c[1], c[2]));
    }

    private static double most(double[] c) {
        return Math.max(c[0], Math.max(c[1], c[2]));
    }

    private static double saturationOf(double[] c) {
        return most(c) - least(c);
    }

    private static double[] withLuminosity(double[] from, double luminosity) {
        double d = luminosity - luminosityOf(from);
        double[] c = {from[0] + d, from[1] + d, from[2] + d};
        double l = luminosityOf(c);
        double least = least(c);
        double most = most(c);
        for (int i = 0; i < 3; i++) {
            if (least < 0.0) {
                c[i] = l + (c[i] - l)*l/(l - least);
            }
            if (most > 1.0) {
                c[i] = l + (c[i] - l)*(1.0 - l)/(most - l);
            }
        }
        return c;
    }

    private static double[] withSaturation(double[] from, double saturation) {
        double least = least(from);
        double range = saturationOf(from);
        double[] c = new double[3];
        for (int i = 0; i < 3; i++) {
            c[i] = (range > 0.0) ? (from[i] - least)*saturation/range : 0.0;
        }
        return c;
    }

    // Changes the pixels by the matrix, which goes by the colors not times the alpha,
    // or leaves them as they are for none.
    private static void colorMatrix(char[][] out, char[][] in, double[] matrix) {
        double[] m = (matrix == null) ? SAME : matrix;
        double[] from = new double[3];
        double[] to = new double[4];
        for (int i = 0; i < in[0].length; i++) {
            int alpha = in[0][i];
            for (int k = 0; k < 3; k++) {
                from[k] = (alpha > 0) ? Math.min(1.0, ((double) in[k + 1][i])/((double) alpha)) : 0.0;
            }
            double part = ((double) alpha)/ONE;
            for (int row = 0; row < 4; row++) {
                to[row] = m[5*row]*from[0] + m[5*row + 1]*from[1] + m[5*row + 2]*from[2]
                        + m[5*row + 3]*part + m[5*row + 4];
            }
            int a = SVGRaster.fixed(to[3]);
            out[0][i] = (char) a;
            for (int k = 0; a > 0 && k < 3; k++) {
                out[k + 1][i] = (char) SVGRaster.times(SVGRaster.fixed(to[k]), a);
            }
        }
    }

    // Changes each channel by its function.
    private static void transfer(char[][] out, char[][] in, Transfer[] functions) {
        char[][] levels = new char[4][];
        for (int k = 0; k < 4; k++) {
            if (functions[k] != null) {
                levels[k] = functions[k].levels();
            }
        }
        for (int i = 0; i < in[0].length; i++) {
            int alpha = in[0][i];
            int a = level(levels[0], alpha);
            out[0][i] = (char) a;
            if (a == 0) {
                continue;
            }
            for (int k = 1; k < 4; k++) {
                int value = 0;
                if (alpha > 0) {
                    value = (int) Math.min(ONE, (((long) in[k][i])*ONE + alpha/2)/alpha);
                }
                out[k][i] = (char) SVGRaster.times(level(levels[k], value), a);
            }
        }
    }

    private static int level(char[] levels, int value) {
        return (levels == null) ? value : levels[(value*(LEVELS - 1) + ONE/2)/ONE];
    }

    // Sets each pixel to the sum of those around it, a pixel of the image apart, each
    // times its number in the kernel.
    private void convolve(char[][] out, char[][] in, Convolution c) {
        SVGRaster r = raster;
        if (c == null || !r.spend(4L*(r.width*r.height)*c.kernel.length)) {
            return;
        }
        // A pixel of the image in its own size apart, or one of these
        double unit = r.scale*r.image.scaled;
        if (r.image.hasUnits) {
            unit *= (double) SVGImage.PIXEL;
        }
        unit = Math.max(1.0, Math.floor(Math.min(1e6, unit) + 0.5));
        int count = c.kernel.length;
        int[] moveX = new int[count];   // Of the pixels, for each number of the kernel
        int[] moveY = new int[count];
        double[] numbers = new double[count];
        for (int row = 0; row < c.rows; row++) {
            for (int column = 0; column < c.columns; column++) {
                int i = row*c.columns + column;
                moveX[i] = wholeMove(((double) (column - c.targetX))*unit);
                moveY[i] = wholeMove(((double) (row - c.targetY))*unit);
                numbers[i] = c.kernel[count - 1 - i];
            }
        }
        boolean none = c.edge.equals("none");
        boolean wraps = c.edge.equals("wrap");
        double[] sums = new double[4];
        for (int y = 0; y < r.height; y++) {
            for (int x = 0; x < r.width; x++) {
                Arrays.fill(sums, 0.0);
                int at = y*r.width + x;
                for (int i = 0; i < count; i++) {
                    int px = x + moveX[i];
                    int py = y + moveY[i];
                    if (px < 0 || py < 0 || px >= r.width || py >= r.height) {
                        if (none) {
                            continue;
                        } else if (wraps) {
                            px = Math.floorMod(px, r.width);
                            py = Math.floorMod(py, r.height);
                        } else {
                            px = Math.max(0, Math.min(r.width - 1, px));
                            py = Math.max(0, Math.min(r.height - 1, py));
                        }
                    }
                    int from = py*r.width + px;
                    for (int k = 0; k < 4; k++) {
                        double value = ((double) in[k][from])/ONE;
                        if (k > 0 && c.keepsAlpha && in[0][from] > 0) {
                            value = ((double) in[k][from])/((double) in[0][from]);
                        }
                        sums[k] += numbers[i]*value;
                    }
                }
                double alpha = ((double) in[0][at])/ONE;
                double bias = c.bias*alpha;     // None where there is nothing
                if (!c.keepsAlpha) {
                    alpha = Math.max(0.0, Math.min(1.0, sums[0] + bias));
                }
                out[0][at] = (char) SVGRaster.fixed(alpha);
                for (int k = 1; k < 4; k++) {
                    double value;
                    if (c.keepsAlpha) {
                        value = Math.max(0.0, Math.min(1.0, sums[k] + c.bias))*alpha;
                    } else {
                        value = Math.min(alpha, sums[k] + bias);
                    }
                    out[k][at] = (char) SVGRaster.fixed(value);
                }
            }
        }
    }

    // Returns the number of pixels nearest to a move, which may be far.
    private static int wholeMove(double move) {
        return (int) Math.floor(Math.max(-1e6, Math.min(1e6, move)) + 0.5);
    }

    // Takes each pixel from where the colors of the second input say.
    private void displace(char[][] out, char[][] in, char[][] in2, double scale, int[] channels) {
        SVGRaster r = raster;
        double[] m = matrix;
        double[] move = new double[2];
        for (int i = 0; i < out[0].length; i++) {
            int alpha = in2[0][i];
            for (int k = 0; k < 2; k++) {
                double value = 0.0;
                if (channels[k] == 0) {
                    value = ((double) alpha)/ONE;
                } else if (alpha > 0) {
                    value = Math.min(1.0, ((double) in2[channels[k]][i])/((double) alpha));
                }
                move[k] = scale*(value - 0.5);
            }
            int x = i % r.width + wholeMove(m[0]*move[0] + m[2]*move[1]);
            int y = i / r.width + wholeMove(m[1]*move[0] + m[3]*move[1]);
            if (x < 0 || y < 0 || x >= r.width || y >= r.height) {
                continue;
            }
            for (int k = 0; k < out.length; k++) {
                out[k][i] = in[k][y*r.width + x];
            }
        }
    }

    // Repeats what is in the box.
    private void tile(char[][] out, char[][] in, SVGBox box) {
        SVGRaster r = raster;
        double[] m = matrix;
        double w = box.x1 - box.x0;
        double h = box.y1 - box.y0;
        if (!(w > 0.0 && h > 0.0)) {
            return;
        }
        for (int i = 0; i < out[0].length; i++) {
            double[] at = pointOf(i % r.width, i / r.width);
            double x = at[0] - Math.floor((at[0] - box.x0)/w)*w;
            double y = at[1] - Math.floor((at[1] - box.y0)/h)*h;
            double px = m[0]*x + m[2]*y + m[4];
            double py = m[1]*x + m[3]*y + m[5];
            int column = (int) Math.floor(Math.max(-1.0, Math.min(1e6, px)));
            int row = (int) Math.floor(Math.max(-1.0, Math.min(1e6, py)));
            if (column < 0 || row < 0 || column >= r.width || row >= r.height) {
                continue;
            }
            for (int k = 0; k < out.length; k++) {
                out[k][i] = in[k][row*r.width + column];
            }
        }
    }

    // Draws what an feImage names: a picture in its box, or an element in the user
    // space.
    private void image(char[][] out, FilterImage image, SVGBox box) {
        SVGRaster r = raster;
        if (box.isEmpty()) {
            return;
        }
        double w = box.x1 - box.x0;
        double h = box.y1 - box.y0;
        if (image.tile != null) {
            // Its user space starts at the corner of the subregion, as in a browser
            double[] placed = {1, 0, 0, 1, box.x0, box.y0};
            if (image.size[0] > 0.0) {
                double[] fit = SVGImage.fit(new double[] {0, 0, image.size[0], image.size[1]}, w, h, image.aspect);
                placed = new double[] {fit[0], 0, 0, fit[1], box.x0 + fit[2], box.y0 + fit[3]};
            }
            SVGRaster drawn = r.apart(SVGState.multiply(
                    SVGState.multiply(matrix, placed), SVGRaster.inverseOf(image.tile.matrix)));
            drawn.draw(out, SVGImage.chosen(image.tile.paths));
            r.spent = r.spent || drawn.spent;
            r.unread = r.unread || drawn.unread;
            return;
        }
        ImageData data = image.picture;
        if (data == null) {
            return;
        }
        double width = (double) data.pixelWidth;
        double height = (double) data.pixelHeight;
        double[] fit = SVGImage.fit(new double[] {0, 0, width, height}, w, h, image.aspect);
        double[] placed = SVGState.multiply(element.matrix, new double[] {
                width*fit[0], 0, 0, height*fit[1], box.x0 + fit[2], box.y0 + fit[3]});
        SVGPath path = new SVGPath();
        path.operations = new SVGBox(0.0, 0.0, 1.0, 1.0).operations(placed);
        path.picture = new SVGPicture(data, placed);
        int outer = r.outerClips;
        r.outerClips = 0;
        r.drawPicture(out, path);
        r.outerClips = outer;
    }

    // Returns the pixels of a PNG, a BMP or a WebP, read once, or null for a JPEG, which is
    // not decoded, and for one that cannot be read.
    static Samples samplesOf(SVGRaster r, ImageData data) {
        SVGImage image = r.image;
        if (image.samples == null) {
            image.samples = new IdentityHashMap<ImageData, Samples>();
        }
        if (!image.samples.containsKey(data)) {
            image.samples.put(data, readSamples(r, data));
        }
        return image.samples.get(data);
    }

    private static Samples readSamples(SVGRaster r, ImageData data) {
        int size = data.pixelWidth*data.pixelHeight;
        if (data.imageType == ImageType.JPG || "DeviceCMYK".equals(data.colorSpace) || !r.spend(8L*size)) {
            return null;
        }
        byte[][] alpha = {null};
        byte[] colors;
        if (data.bitsPerComponent < 8 || data.palette != null) {
            colors = unpacked(data);
        } else {
            colors = new SVGRecolor(r.image, SVGRecolor.NONE).pixels(data, alpha);
        }
        if (colors == null) {
            return null;
        }
        if (alpha[0] == null && data.alpha != null) {
            Decompressor.Inflated inflated;
            try {
                inflated = Decompressor.inflateExact(data.alpha, size);
            } catch (Exception e) {
                return null;
            }
            if (!inflated.exact) {
                return null;
            }
            alpha[0] = inflated.data;
        } else if (alpha[0] == null && data.colorKeyMask != null) {
            alpha[0] = new byte[size];
            for (int i = 0; i < size; i++) {
                int gray = (colors[3*i] & 0xFF)*((1 << data.bitsPerComponent) - 1)/255;
                if (data.palette != null || gray != data.colorKeyMask[0]) {
                    alpha[0][i] = (byte) 255;
                }
            }
        }
        return new Samples(colors, alpha[0]);
    }

    // Returns the colors of a picture of a palette, or of a gray of less than 8 bits.
    private static byte[] unpacked(ImageData data) {
        int w = data.pixelWidth;
        int h = data.pixelHeight;
        int bits = data.bitsPerComponent;
        int row = (w*bits + 7)/8;
        int filtered = (data.decodeColors != 0) ? 1 : 0;
        byte[] packed;
        try {
            packed = Decompressor.inflateExact(data.data, h*(row + filtered)).data;
        } catch (Exception e) {
            return null;
        }
        if (packed.length != h*(row + filtered)) {
            return null;
        }
        if (filtered != 0) {
            packed = Decompressor.applyPredictor(packed, 15, 1, bits, w);
            if (packed.length != h*row) {
                return null;
            }
        }
        byte[] colors = new byte[3*w*h];
        int most = (1 << bits) - 1;
        for (int y = 0; y < h; y++) {
            for (int x = 0; x < w; x++) {
                int at = x*bits;
                int value = (packed[y*row + at/8] & 0xFF) >> (8 - bits - at % 8) & most;
                int to = 3*(y*w + x);
                if (data.palette == null) {
                    Arrays.fill(colors, to, to + 3, (byte) (value*255/most));
                } else if (3*value + 2 < data.palette.length) {
                    System.arraycopy(data.palette, 3*value, colors, to, 3);
                }
            }
        }
        return colors;
    }
}   // End of SVGPixels.java
