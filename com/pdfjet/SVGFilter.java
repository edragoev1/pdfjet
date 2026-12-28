/*
 * SVGFilter.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.UnaryOperator;

/**
 * A filter element, or the functions of a filter property: its steps, in their
 * order, the last of which is what is drawn.
 */
class SVGFilter {
    // The inputs of a step that are not a step before it.
    private static final int SOURCE_GRAPHIC = -1;
    private static final int SOURCE_ALPHA = -2;
    private static final int NO_SOURCE = -3;    // Nothing, as of a step that is not drawn

    // The most steps of a filter, and the most layers, that are drawn: of a
    // filter with more, the element is drawn as it is.
    private static final int MAX_STEPS = 64;
    private static final int MAX_LAYERS = 16;

    private static final String SPACE = "color-interpolation-filters";

    // The channels of sRGB, 0 to 255, in linear RGB, 0 to 65535.
    static final int[] LINEARIZED = linearized();

    final List<Step> steps = new ArrayList<Step>();
    boolean userSpace = false;      // filterUnits="userSpaceOnUse"
    boolean inBox = false;          // primitiveUnits="objectBoundingBox"
    boolean blends = false;         // A feBlend of it has a mode that is not normal
    boolean unbounded = false;      // Functions, which have no x, y, width and height
    String x = "";
    String y = "";
    String w = "";
    String h = "";

    // A primitive of a filter.
    static final class Step {
        String name = "";
        int[] inputs;           // Each a step before it or one of the sources
        double x = 0.0;
        double y = 0.0;
        int color = 0;
        double alpha = 1.0;
        boolean linear = false; // color-interpolation-filters="linearRGB", as it is unless given
        String operator = "";
        BlendMode blend = null; // Of feBlend, or null for normal
        double[] k = {0.0, 0.0, 0.0, 0.0};
        double[] matrix = null; // Of feColorMatrix and feComponentTransfer, or null for one that is not drawn
        SVGRecolor.Step recolor = null;     // What it does to the colors, or null for nothing

        Step(int... inputs) {
            this.inputs = inputs;
        }
    }

    private static int[] linearized() {
        int[] table = new int[256];
        for (int i = 0; i < table.length; i++) {
            double c = ((double) i)/255.0;
            if (c <= 0.04045) {
                c /= 12.92;
            } else {
                c = Math.pow((c + 0.055)/1.055, 2.4);
            }
            table[i] = (int) Math.floor(c*65535.0 + 0.5);
        }
        return table;
    }

    // Returns the channel of sRGB closest to that of linear RGB.
    static int fromLinear(int value) {
        int low = 0;
        int high = 255;
        while (low < high) {
            int middle = (low + high)/2;
            if (LINEARIZED[middle] + LINEARIZED[middle + 1] < 2*value) {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        return low;
    }

    // Returns the attribute of the element, or an empty value.
    static String raw(XMLNode node, String name) {
        String value = node.getAttribute(name);
        return (value == null) ? "" : value;
    }

    // Returns the attribute of the element, one that is a number or a word or two.
    private static String attribute(XMLNode node, String name) {
        return SVGState.trim(SVGPattern.shortValue(raw(node, name)));
    }

    // Returns the number of the attribute, or the given one.
    static double number(XMLNode node, String name, double given) {
        double value = parse(attribute(node, name));
        return (Math.abs(value) <= 1e6) ? value : given;
    }

    // Returns the number, or NaN for one that it cannot read.
    static double parse(String text) {
        try {
            return SVGState.parseNumber(text, false);
        } catch (NumberFormatException e) {
            return Double.NaN;
        }
    }

    // Reads a filter element, and returns null for one with no steps or with too
    // many.
    static SVGFilter read(XMLNode node, ColorMap colorMap, SVGStyleSheet rules) {
        SVGFilter filter = new SVGFilter();
        filter.userSpace = attribute(node, "filterUnits").equals("userSpaceOnUse");
        filter.inBox = attribute(node, "primitiveUnits").equals("objectBoundingBox");
        filter.x = attribute(node, "x");
        filter.y = attribute(node, "y");
        filter.w = attribute(node, "width");
        filter.h = attribute(node, "height");
        String given = properties(node, rules, SPACE).get(SPACE);
        Map<String, Integer> named = new HashMap<String, Integer>();
        for (XMLNode child : node.getChildren()) {
            String name = child.getLocalName();
            if (!name.startsWith("fe")) {
                continue;
            }
            if (filter.steps.size() == MAX_STEPS) {
                return null;
            }
            Map<String, String> properties = properties(child, rules, SPACE, "flood-color", "flood-opacity");
            int last = filter.steps.size() - 1;     // The step before, or the element itself
            Step step = new Step(input(child, "in", named, last));
            step.name = name;
            String linear = properties.get(SPACE);
            if (linear.isEmpty() || linear.equals("inherit")) {
                linear = given;
            }
            step.linear = !linear.equals("sRGB");
            switch (name) {
            case "feDropShadow":
            case "feFlood":
                setFlood(step, colorMap, properties.get("flood-color"), properties.get("flood-opacity"));
                step.x = number(child, "dx", 2.0);
                step.y = number(child, "dy", 2.0);
                double[] blur = pairOf(attribute(child, "stdDeviation"), 2.0);
                step.k[0] = blur[0];
                step.k[1] = blur[1];
                break;
            case "feGaussianBlur":
            case "feMorphology":
                double[] pair = pairOf(attribute(child, name.equals("feMorphology") ? "radius" : "stdDeviation"), 0.0);
                step.x = pair[0];
                step.y = pair[1];
                step.operator = attribute(child, "operator");
                break;
            case "feOffset":
                step.x = number(child, "dx", 0.0);
                step.y = number(child, "dy", 0.0);
                break;
            case "feBlend":
                step.inputs = new int[] {step.inputs[0], input(child, "in2", named, last)};
                step.blend = SVGBlend.MODES.get(attribute(child, "mode"));
                filter.blends = filter.blends || step.blend != null;
                break;
            case "feComposite":
                step.inputs = new int[] {step.inputs[0], input(child, "in2", named, last)};
                step.operator = attribute(child, "operator");
                step.k = new double[] {number(child, "k1", 0.0), number(child, "k2", 0.0),
                        number(child, "k3", 0.0), number(child, "k4", 0.0)};
                break;
            case "feMerge":
                List<Integer> merged = new ArrayList<Integer>();
                for (XMLNode part : child.getChildren()) {
                    if (part.getLocalName().equals("feMergeNode") && merged.size() < MAX_LAYERS) {
                        merged.add(input(part, "in", named, last));
                    }
                }
                step.inputs = new int[merged.size()];
                for (int i = 0; i < step.inputs.length; i++) {
                    step.inputs[i] = merged.get(i);
                }
                break;
            case "feColorMatrix":
                step.matrix = colorMatrix(attribute(child, "type"), raw(child, "values"));
                if (step.matrix != null) {
                    step.recolor = SVGRecolor.Step.of(step.matrix, null, step.linear);
                }
                break;
            case "feComponentTransfer":
                step.matrix = transferMatrix(child);
                step.recolor = SVGRecolor.Step.of(step.matrix,
                        SVGRecolor.transferTables(child, step.matrix, step.linear), step.linear);
                break;
            default:
                break;
            }
            filter.steps.add(step);
            String result = attribute(child, "result");
            if (!result.isEmpty()) {
                named.put(result, filter.steps.size() - 1);
            }
        }
        return filter.steps.isEmpty() ? null : filter;
    }

    // Returns the input of the attribute: a source, the step of the name, or else
    // the last one.
    private static int input(XMLNode node, String name, Map<String, Integer> named, int last) {
        String value = attribute(node, name);
        switch (value) {
        case "SourceGraphic":
            return SOURCE_GRAPHIC;
        case "SourceAlpha":
            return SOURCE_ALPHA;
        case "BackgroundImage":
        case "BackgroundAlpha":
        case "FillPaint":
        case "StrokePaint":
            return NO_SOURCE;
        default:
            Integer step = named.get(value);
            return (step == null) ? last : step;
        }
    }

    // Returns the properties of the names, each by the attributes of the element,
    // the rules for it, and its style, or "" for one that it does not have.
    private static Map<String, String> properties(XMLNode node, SVGStyleSheet rules, String... names) {
        List<String[]> declarations = SVGImage.stopDeclarations(node, rules);
        Map<String, String> properties = new HashMap<String, String>();
        for (String name : names) {
            properties.put(name, SVGState.trim(raw(node, name)));
            for (String[] declaration : declarations) {
                if (declaration[0].equals(name)) {
                    properties.put(name, SVGState.trim(declaration[1]));
                }
            }
        }
        return properties;
    }

    // Sets the color and the alpha of the step to the flood-color, black unless
    // given, and its opacity.
    private static void setFlood(Step step, ColorMap colorMap, String color, String floodOpacity) {
        SVGState state = new SVGState();
        if (!color.isEmpty()) {
            state.setProperty(colorMap, "fill", color);
        }
        double alpha = (double) state.fillAlpha;
        Float opacity = SVGState.parseOpacity(floodOpacity);
        if (opacity != null) {
            alpha = alpha*((double) opacity);
        }
        if (state.fill == Color.transparent) {
            step.color = Color.black;
            step.alpha = 0.0;
        } else {
            step.color = state.fill;
            step.alpha = alpha;
        }
    }

    // Returns the one or two numbers of a stdDeviation or a radius, those given
    // for none, and 0 for one below it.
    private static double[] pairOf(String value, double given) {
        double[] numbers = SVGState.parseNumbers(value);
        if (numbers == null || numbers.length == 0) {
            return new double[] {given, given};
        }
        double x = numbers[0];
        double y = (numbers.length > 1) ? numbers[1] : x;
        if (!(x >= 0.0 && y >= 0.0) || Double.isInfinite(x) || Double.isInfinite(y)) {
            return new double[] {0.0, 0.0};
        }
        return new double[] {x, y};
    }

    // Returns the matrix of an feColorMatrix, or null for one that makes an alpha
    // of the colors, or that it cannot read.
    private static double[] colorMatrix(String kind, String values) {
        if (Util.utf8(values).length > 2000) {
            return null;
        }
        double[] matrix = SVGState.parseNumbers(values);
        if (kind.equals("saturate") || kind.equals("hueRotate")) {
            boolean hue = kind.equals("hueRotate");
            double value = hue ? 0.0 : 1.0;
            if (!SVGState.trim(values).isEmpty()) {
                if (matrix == null || matrix.length != 1 || !(Math.abs(matrix[0]) <= 1e6)) {
                    return null;
                }
                value = matrix[0];
            }
            return hue ? SVGRecolor.hueRotation(value) : SVGRecolor.saturation(value, 0.213, 0.072);
        }
        if (!kind.isEmpty() && !kind.equals("matrix")) {
            return null;
        }
        if (matrix == null || matrix.length != 20) {
            return null;
        }
        for (double v : matrix) {
            if (!(Math.abs(v) <= 1e6)) {
                return null;
            }
        }
        return matrix;
    }

    // Returns the matrix that leaves the colors as they are and has the alpha so
    // many times.
    private static double[] fadeMatrix(double alpha) {
        double[] matrix = new double[20];
        matrix[0] = 1.0;
        matrix[6] = 1.0;
        matrix[12] = 1.0;
        matrix[18] = alpha;
        return matrix;
    }

    // Returns what an feComponentTransfer does as the matrix of an feColorMatrix,
    // its functions that are not straight lines left out: those of the colors are
    // in SVGRecolor.transferTables, and one of the alpha is not drawn.
    private static double[] transferMatrix(XMLNode node) {
        double[] matrix = fadeMatrix(1.0);
        for (XMLNode child : node.getChildren()) {
            String name = child.getLocalName();
            int row = (name.length() == 7 && name.startsWith("feFunc")) ? "RGBA".indexOf(name.charAt(6)) : -1;
            if (row < 0) {
                continue;
            }
            double slope = 1.0;
            double intercept = 0.0;
            String type = SVGState.trim(raw(child, "type"));
            if (type.equals("linear")) {
                slope = parseOr(raw(child, "slope"), slope);
                intercept = parseOr(raw(child, "intercept"), intercept);
            } else if (type.equals("table")) {
                double[] v = SVGState.parseNumbers(SVGPattern.shortValue(raw(child, "tableValues")));
                if (v != null && v.length == 2) {
                    slope = v[1] - v[0];
                    intercept = v[0];
                }
            }
            if (Math.abs(slope) <= 1e6 && Math.abs(intercept) <= 1e6) {
                matrix[6*row] = slope;
                matrix[5*row + 4] = intercept;
            }
        }
        return matrix;
    }

    private static double parseOr(String value, double given) {
        try {
            return SVGState.parseNumber(SVGPattern.shortValue(value), false);
        } catch (NumberFormatException e) {
            return given;
        }
    }

    // Returns the filter of the functions of a filter property: one that it
    // cannot read left out, or null for none.
    static SVGFilter functions(ColorMap colorMap, SVGState state) {
        SVGFilter filter = new SVGFilter();
        filter.unbounded = true;
        String text = SVGState.toLower(state.filter);
        while (filter.steps.size() < MAX_STEPS) {
            int open = text.indexOf('(');
            if (open < 0) {
                break;
            }
            String name = SVGState.trim(text.substring(0, open));
            int depth = 1;
            int end = open + 1;
            while (end < text.length() && depth > 0) {
                if (text.charAt(end) == '(') {
                    depth++;
                } else if (text.charAt(end) == ')') {
                    depth--;
                }
                end++;
            }
            if (depth > 0) {
                break;
            }
            String value = SVGState.trim(SVGPattern.shortValue(text.substring(open + 1, end - 1)));
            text = text.substring(end);
            Step step = new Step(filter.steps.size() - 1);
            if (name.equals("blur")) {
                step.name = "feGaussianBlur";
                double length = SVGImage.textLength(value, state.fontSize);
                if (length > 0.0) {
                    step.x = length;
                    step.y = length;
                }
            } else if (name.equals("drop-shadow")) {
                if (!setShadow(step, colorMap, state, value)) {
                    continue;
                }
            } else if (name.equals("opacity")) {
                Float opacity = SVGState.parseOpacity(value);
                if (opacity == null) {
                    continue;
                }
                step.name = "feColorMatrix";
                step.matrix = fadeMatrix((double) opacity);
            } else {
                step.matrix = SVGRecolor.function(name, value);
                if (step.matrix == null) {
                    continue;
                }
                step.name = "feColorMatrix";
                step.recolor = SVGRecolor.Step.of(step.matrix, null, false);
            }
            filter.steps.add(step);
        }
        return filter.steps.isEmpty() ? null : filter;
    }

    // Makes the step that of a drop-shadow, or returns false for one that it
    // cannot read.
    private static boolean setShadow(Step step, ColorMap colorMap, SVGState state, String value) {
        List<Double> lengths = new ArrayList<Double>();
        List<String> paint = new ArrayList<String>();
        for (String part : shadowParts(value)) {
            double length = SVGImage.textLength(part, state.fontSize);
            if (!Double.isNaN(length)) {
                lengths.add(length);
            } else {
                paint.add(part);
            }
        }
        if (lengths.size() < 2 || lengths.size() > 3 || paint.size() > 1) {
            return false;
        }
        step.name = "feDropShadow";
        step.x = lengths.get(0);
        step.y = lengths.get(1);
        if (lengths.size() == 3) {
            step.k[0] = Math.max(lengths.get(2), 0.0);
            step.k[1] = step.k[0];
        }
        step.color = state.color;
        step.alpha = (double) state.colorAlpha;
        if (paint.size() == 1 && !paint.get(0).equals("currentcolor")) {
            setFlood(step, colorMap, paint.get(0), "");
        }
        return true;
    }

    // Returns the parts of a drop-shadow: those between the spaces that are not in
    // the parentheses of a color.
    private static List<String> shadowParts(String value) {
        List<String> parts = new ArrayList<String>();
        int depth = 0;
        int start = -1;
        for (int i = 0; i <= value.length(); i++) {
            char ch = (i < value.length()) ? value.charAt(i) : ' ';
            if (i == value.length() || depth == 0 && (ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r')) {
                if (start >= 0) {
                    parts.add(value.substring(start, i));
                }
                start = -1;
                continue;
            }
            if (start < 0) {
                start = i;
            }
            if (ch == '(') {
                depth++;
            } else if (ch == ')') {
                depth--;
            }
        }
        return parts;
    }

    // How the alpha of a layer is made from that of the element, or, of a layer in
    // the colors of the element, all of its channels. It is not changed, and one
    // is a part of several others.
    static final class Plane {
        static final int SOURCE = 0;        // The element
        static final int FLOOD = 1;         // The filter's box, whole
        static final int OFFSET = 2;        // a, moved
        static final int BLUR = 3;          // a, blurred
        static final int SPREAD = 4;        // a, grown, or with k[0] shrunk
        static final int SCALE = 5;         // k[0] times a plus k[1], from 0 to 1
        static final int IN = 6;            // a where b is
        static final int OUT = 7;           // a where b is not
        static final int ARITHMETIC = 8;    // k[0]ab + k[1]a + k[2]b + k[3]

        private static final double[] ZEROS = {0.0, 0.0, 0.0, 0.0};

        final int kind;
        final Plane a;
        final Plane b;
        final double x;     // How far it is moved, blurred or spread, in the user space
        final double y;
        final double[] k;
        final boolean linear;

        private Plane(int kind, Plane a, Plane b, double x, double y, double[] k, boolean linear) {
            this.kind = kind;
            this.a = a;
            this.b = b;
            this.x = x;
            this.y = y;
            this.k = k;
            this.linear = linear;
        }

        Plane(int kind) {
            this(kind, null, null, 0.0, 0.0, ZEROS, false);
        }

        Plane(int kind, Plane a, Plane b) {
            this(kind, a, b, 0.0, 0.0, ZEROS, false);
        }

        static Plane arithmetic(Plane a, Plane b, double... k) {
            return new Plane(ARITHMETIC, a, b, 0.0, 0.0, k, false);
        }

        // Returns the plane moved, itself when it is not.
        Plane moved(double x, double y) {
            if (x == 0.0 && y == 0.0 || kind == FLOOD) {
                return this;
            }
            return new Plane(OFFSET, this, null, x, y, ZEROS, false);
        }

        // Returns the plane blurred, itself when it is not.
        Plane blurred(double x, double y, boolean linear) {
            if (x == 0.0 && y == 0.0 || kind == FLOOD) {
                return this;
            }
            return new Plane(BLUR, this, null, x, y, ZEROS, linear);
        }

        Plane spread(double x, double y, boolean shrink) {
            return new Plane(SPREAD, this, null, x, y, new double[] {shrink ? 1.0 : 0.0, 0.0, 0.0, 0.0}, false);
        }

        // Returns the plane times k plus c, itself when that is the same.
        Plane scaled(double k, double c) {
            if (k == 1.0 && c == 0.0) {
                return this;
            }
            return new Plane(SCALE, this, null, 0.0, 0.0, new double[] {k, c, 0.0, 0.0}, false);
        }

        // Returns the plane with what cuts it to another, or out of it, done
        // last, where a faint one is made fainter after that: the shape of the
        // element then cuts it as sharply as a path is drawn.
        Plane ordered() {
            if (kind != SCALE || k[1] != 0.0 || !(k[0] >= 0.0 && k[0] <= 1.0)) {
                return this;
            }
            Plane cut = a.ordered();
            if (cut.kind != IN && cut.kind != OUT) {
                return this;
            }
            return new Plane(cut.kind, cut.a.scaled(k[0], 0.0), cut.b);
        }

        // Returns the plane as the shape of the element moved and faded, its dx,
        // dy and alpha, which needs no picture, or null for another.
        double[] sharp(boolean opaque) {
            if (kind == SOURCE) {
                return new double[] {0.0, 0.0, 1.0};
            }
            if (kind == OFFSET) {
                double[] at = a.sharp(opaque);
                return (at == null) ? null : new double[] {at[0] + x, at[1] + y, at[2]};
            }
            if (kind == SCALE && k[1] == 0.0 && k[0] >= 0.0 && (k[0] <= 1.0 || opaque)) {
                double[] at = a.sharp(opaque);
                return (at == null) ? null : new double[] {at[0], at[1], Math.min(1.0, at[2]*k[0])};
            }
            return null;
        }
    }

    // A part of what a filter draws, the first at the bottom: the element, in its
    // colors, or its shape in one color. It is not changed.
    static final class Layer {
        final Plane plane;
        final boolean graphic;  // In the colors of the element
        final List<SVGRecolor.Step> recolor;    // What is done to these
        final int color;
        final BlendMode blend;  // How it is mixed with the layers under it, or null
        final boolean unknown;  // In colors that are not known: it is not drawn, but its shape may be

        Layer(Plane plane, boolean graphic, int color, boolean unknown) {
            this(plane, graphic, SVGRecolor.NONE, color, null, unknown);
        }

        private Layer(Plane plane, boolean graphic, List<SVGRecolor.Step> recolor, int color, BlendMode blend,
                boolean unknown) {
            this.plane = plane;
            this.graphic = graphic;
            this.recolor = recolor;
            this.color = color;
            this.blend = blend;
            this.unknown = unknown;
        }

        Layer of(Plane plane) {
            return new Layer(plane, graphic, recolor, color, blend, unknown);
        }

        // Returns the layer mixed so with those under it, itself when it is
        // blended already.
        Layer blended(BlendMode mode) {
            return (blend == null) ? new Layer(plane, graphic, recolor, color, mode, unknown) : this;
        }

        // Returns the layer with its color, and its alpha, by the matrix of an
        // feColorMatrix. The colors of the element itself are changed as it is
        // drawn, but for a matrix that makes them all one.
        Layer recolored(Step step) {
            double[] m = step.matrix;
            boolean one = step.recolor == null || step.recolor.tables == null;
            for (int row = 0; row < 3; row++) {
                one = one && m[5*row] == 0.0 && m[5*row + 1] == 0.0 && m[5*row + 2] == 0.0 && m[5*row + 3] == 0.0;
            }
            boolean own = graphic || unknown;
            if (own && !one) {
                List<SVGRecolor.Step> steps = recolor;
                if (graphic && step.recolor != null) {
                    steps = SVGRecolor.joined(recolor, Collections.singletonList(step.recolor));
                }
                return new Layer(plane.scaled(m[18], m[19]), graphic, steps, color, blend, unknown);
            }
            double mix = 0.0;   // The alpha of the element is its own, whatever its colors
            for (int i = 0; !own && i < 3; i++) {
                mix += m[15 + i]*SVGRecolor.channel(color >> (16 - 8*i) & 0xFF, step.linear);
            }
            int rgb = color;
            if (one) {
                rgb = 0;
                for (int row = 0; row < 3; row++) {
                    rgb = rgb << 8 | SVGRecolor.channelOf(m[5*row + 4], step.linear);
                }
            } else if (step.recolor != null) {
                rgb = step.recolor.recolored(color);
            }
            // Of one color, it is the same color as what is under it
            return new Layer(plane.scaled(m[18], mix + m[19]), false, SVGRecolor.NONE, rgb, one ? null : blend, false);
        }
    }

    private static List<Layer> each(List<Layer> layers, UnaryOperator<Plane> change) {
        List<Layer> changed = new ArrayList<Layer>(layers.size());
        for (Layer layer : layers) {
            changed.add(layer.of(change.apply(layer.plane)));
        }
        return changed;
    }

    // Returns the layers cut by the shape, to it or out of it.
    private static List<Layer> cut(int kind, List<Layer> layers, Plane shape) {
        if (shape == null) {
            return (kind == Plane.IN) ? new ArrayList<Layer>() : layers;
        }
        return each(layers, a -> new Plane(kind, a, shape));
    }

    private static List<Layer> joined(List<Layer> below, List<Layer> above) {
        List<Layer> joined = new ArrayList<Layer>(below);
        joined.addAll(above);
        return joined;
    }

    // Returns the alpha of the layers together, or null for none.
    private static Plane shapeOf(List<Layer> layers) {
        Plane shape = null;
        for (Layer layer : layers) {
            if (shape == null) {
                shape = layer.plane;
            } else if (shape != layer.plane) {
                // One over the other: a + b - ab
                shape = Plane.arithmetic(layer.plane, shape, -1.0, 1.0, 1.0, 0.0);
            }
        }
        return shape;
    }

    // Returns what the filter draws of an element whose bounding box is of the
    // width and height, or null for a filter that is not drawn, whose element is
    // drawn as it is.
    List<Layer> layers(double width, double height) {
        Plane source = new Plane(Plane.SOURCE);
        Plane flood = new Plane(Plane.FLOOD);
        List<List<Layer>> results = new ArrayList<List<Layer>>(steps.size());
        boolean partly = false;     // Something of it is not drawn
        double scaleX = inBox ? width : 1.0;
        double scaleY = inBox ? height : 1.0;
        for (Step step : steps) {
            List<List<Layer>> inputs = new ArrayList<List<Layer>>(step.inputs.length);
            for (int input : step.inputs) {
                List<Layer> layers = new ArrayList<Layer>();
                if (input == SOURCE_GRAPHIC) {
                    layers.add(new Layer(source, true, 0, false));
                } else if (input == SOURCE_ALPHA) {
                    layers.add(new Layer(source, false, Color.black, false));
                } else if (input != NO_SOURCE) {
                    layers = results.get(input);
                }
                inputs.add(layers);
            }
            List<Layer> in = (inputs.size() > 0) ? inputs.get(0) : new ArrayList<Layer>();
            List<Layer> in2 = (inputs.size() > 1) ? inputs.get(1) : new ArrayList<Layer>();
            double x = step.x*scaleX;
            double y = step.y*scaleY;
            List<Layer> result = in;
            switch (step.name) {
            case "feOffset":
                result = each(in, a -> a.moved(x, y));
                break;
            case "feGaussianBlur":
                result = each(in, a -> a.blurred(x, y, step.linear));
                break;
            case "feMorphology":
                if (x != 0.0 || y != 0.0) {     // Or else it does nothing
                    result = each(in, a -> a.spread(x, y, !step.operator.equals("dilate")));
                }
                break;
            case "feFlood":
                result = new ArrayList<Layer>();
                result.add(new Layer(flood.scaled(step.alpha, 0.0), false, step.color, false));
                break;
            case "feDropShadow":
                result = new ArrayList<Layer>();
                Plane shadow = shapeOf(in);
                if (shadow != null) {
                    shadow = shadow.blurred(step.k[0]*scaleX, step.k[1]*scaleY, false).moved(x, y);
                    result.add(new Layer(shadow.scaled(step.alpha, 0.0), false, step.color, false));
                }
                result.addAll(in);
                break;
            case "feMerge":
                result = new ArrayList<Layer>();
                for (List<Layer> layers : inputs) {
                    result.addAll(layers);
                }
                break;
            case "feBlend":
                result = new ArrayList<Layer>(in2);
                for (Layer layer : in) {
                    result.add((step.blend != null) ? layer.blended(step.blend) : layer);
                }
                break;
            case "feColorMatrix":
            case "feComponentTransfer":
                if (step.matrix == null) {
                    partly = true;
                    break;
                }
                result = new ArrayList<Layer>(in.size());
                for (int k = 0; k < in.size(); k++) {
                    Layer layer = in.get(k);
                    double fade = step.matrix[18];
                    if (fade > 0.0 && fade < 1.0) {
                        // What is under another layer does not show through it once it fades
                        Plane above = shapeOf(in.subList(k + 1, in.size()));
                        if (above != null) {
                            layer = layer.of(new Plane(Plane.OUT, layer.plane, above));
                        }
                    }
                    result.add(layer.recolored(step));
                }
                break;
            case "feComposite":
                result = composite(step, in, in2, flood);
                break;
            case "feDisplacementMap":
            case "feConvolveMatrix":
                partly = true;      // What they change is drawn as it is
                break;
            default:
                partly = true;
                result = new ArrayList<Layer>();
                break;
            }
            if (result.size() > MAX_LAYERS) {
                return null;
            }
            results.add(result);
        }
        List<Layer> drawn = new ArrayList<Layer>();
        boolean graphic = false;
        for (Layer layer : results.get(results.size() - 1)) {
            if (layer.unknown) {
                partly = true;
                continue;
            }
            graphic = graphic || layer.graphic;
            drawn.add(layer.of(layer.plane.ordered()));
        }
        return (graphic || !partly) ? drawn : null;
    }

    private static List<Layer> composite(Step step, List<Layer> in, List<Layer> in2, Plane flood) {
        Plane shape = shapeOf(in);
        Plane shape2 = shapeOf(in2);
        switch (step.operator) {
        case "in":
            return cut(Plane.IN, in, shape2);
        case "out":
            return cut(Plane.OUT, in, shape2);
        case "atop":
            return joined(in2, cut(Plane.IN, in, shape2));
        case "xor":
            return joined(cut(Plane.OUT, in2, shape), cut(Plane.OUT, in, shape2));
        case "arithmetic":
            Plane empty = flood.scaled(0.0, 0.0);
            shape = (shape == null) ? empty : shape;
            shape2 = (shape2 == null) ? empty : shape2;
            double[] k = step.k;
            Plane plane;
            if (k[0] == 0.0 && k[1] == -1.0 && k[2] == 1.0 && k[3] == 0.0) {
                // An inner shadow: where the second is and the first is not
                plane = new Plane(Plane.IN, shape.scaled(-1.0, 1.0), shape2);
            } else {
                plane = Plane.arithmetic(shape, shape2, k);
            }
            List<Layer> layers = new ArrayList<Layer>();
            layers.add(new Layer(plane, false, Color.black, true));
            return layers;
        default:
            return joined(in2, in);
        }
    }
}   // End of SVGFilter.java
