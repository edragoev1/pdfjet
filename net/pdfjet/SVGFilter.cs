/*
 * SVGFilter.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Text;

namespace PDFjet.NET {
/// <summary>
/// A filter element, or the functions of a filter property: its steps, in their
/// order, the last of which is what is drawn.
/// </summary>
internal sealed partial class SVGFilter {
    internal List<SVGFilterStep> steps = new List<SVGFilterStep>();
    internal bool userSpace = false;    // filterUnits="userSpaceOnUse"
    internal float fontSize = 0f;       // Of the filter element, when its x, y, width or height is in its units
    internal bool inBox = false;        // primitiveUnits="objectBoundingBox"
    internal bool exact = false;        // It is drawn as pixels whatever its layers are
    internal bool blends = false;       // A feBlend of it has a mode that is not normal
    internal bool unbounded = false;    // Functions, which have no x, y, width and height
    internal String x = "";
    internal String y = "";
    internal String w = "";
    internal String h = "";

    // The inputs of a step that are not a step before it.
    internal const int SOURCE_GRAPHIC = -1;
    internal const int SOURCE_ALPHA = -2;
    internal const int NO_SOURCE = -3;  // Nothing, as of a step that is not drawn

    // The most steps of a filter, and the most layers, that are drawn: of a
    // filter with more, the element is drawn as it is.
    internal const int MAX_STEPS = 64;
    internal const int MAX_LAYERS = 16;

    // A filter property, and what else its functions depend on.
    internal struct FunctionsKey : IEquatable<FunctionsKey> {
        private readonly String value;
        private readonly int color;
        private readonly float colorAlpha;
        private readonly float fontSize;

        internal FunctionsKey(SVGState state) {
            this.value = state.filter;
            this.color = state.color;
            this.colorAlpha = state.colorAlpha;
            this.fontSize = state.fontSize;
        }

        public bool Equals(FunctionsKey other) {
            return color == other.color && colorAlpha == other.colorAlpha && fontSize == other.fontSize
                    && String.Equals(value, other.value);
        }

        public override bool Equals(Object other) {
            return other is FunctionsKey && Equals((FunctionsKey) other);
        }

        public override int GetHashCode() {
            int hash = 31*value.GetHashCode() + color;
            return 31*(31*hash + colorAlpha.GetHashCode()) + fontSize.GetHashCode();
        }
    }

    // The channels of sRGB, 0 to 255, in linear RGB, 0 to 65535.
    internal static readonly int[] LINEARIZED = NewLinearized();

    private static int[] NewLinearized() {
        int[] table = new int[256];
        for (int i = 0; i < table.Length; i++) {
            double c = (double) i / 255.0;
            if (c <= 0.04045) {
                c /= 12.92;
            } else {
                c = Math.Pow((c + 0.055)/1.055, 2.4);
            }
            table[i] = (int) Math.Floor(c*65535.0 + 0.5);
        }
        return table;
    }

    // Returns the channel of sRGB closest to that of linear RGB.
    internal static int FromLinear(int value) {
        int low = 0;
        int high = 255;
        while (low < high) {
            int middle = (low + high) / 2;
            if (LINEARIZED[middle] + LINEARIZED[middle + 1] < 2*value) {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        return low;
    }

    // Returns the one or two numbers of a stdDeviation or a radius, those given
    // for none, and 0 for one below it.
    internal static void PairOf(String value, double given, out double x, out double y) {
        List<double> numbers = SVGState.ParseNumbers(value);
        if (numbers == null || numbers.Count == 0 || numbers.Count > 2) {
            x = given;
            y = given;
            return;
        }
        x = numbers[0];
        y = numbers[0];
        if (numbers.Count > 1) {
            y = numbers[1];
        }
        if (!(x >= 0.0 && y >= 0.0) || double.IsInfinity(x) || double.IsInfinity(y)) {
            x = 0.0;
            y = 0.0;
        }
    }

    // Returns the matrix of an feColorMatrix, or null for one that makes an
    // alpha of the colors, or that it cannot read.
    internal static double[] ColorMatrix(String kind, String values) {
        if (values.Length > 2000) {
            return null;
        }
        List<double> numbers = SVGState.ParseNumbers(values);
        bool hue = kind.Equals("hueRotate");
        if (hue || kind.Equals("saturate")) {
            double value = hue ? 0.0 : 1.0;
            if (SVGState.Trim(values).Length > 0) {
                if (numbers == null || numbers.Count != 1 || !(Math.Abs(numbers[0]) <= 1e6)) {
                    return null;
                }
                value = numbers[0];
            }
            return hue ? SVGColorStep.HueRotation(value) : SVGColorStep.Saturation(value, 0.213, 0.072);
        }
        if (kind.Equals("luminanceToAlpha")) {
            return null;
        }
        // One that is none is a matrix
        if (numbers == null || numbers.Count != 20) {
            return null;
        }
        foreach (double v in numbers) {
            if (!(Math.Abs(v) <= 1e6)) {
                return null;
            }
        }
        return numbers.ToArray();
    }

    // Returns the matrix of an feColorMatrix that only fades by the opacity.
    internal static double[] FadeMatrix(double opacity) {
        double[] matrix = new double[20];
        matrix[0] = 1.0;
        matrix[6] = 1.0;
        matrix[12] = 1.0;
        matrix[18] = opacity;
        return matrix;
    }

    // Returns the parts of a drop-shadow: those between the spaces that are not
    // in the parentheses of a color.
    internal static List<String> ShadowParts(String value) {
        List<String> parts = new List<String>();
        int depth = 0;
        int start = -1;
        for (int i = 0; i <= value.Length; i++) {
            if (i == value.Length || (depth == 0
                    && (value[i] == ' ' || value[i] == '\t' || value[i] == '\n' || value[i] == '\r'))) {
                if (start >= 0) {
                    parts.Add(value.Substring(start, i - start));
                }
                start = -1;
                continue;
            }
            if (start < 0) {
                start = i;
            }
            if (value[i] == '(') {
                depth++;
            } else if (value[i] == ')') {
                depth--;
            }
        }
        return parts;
    }

    // Changes the plane of a layer.
    private delegate SVGPlane Change(SVGPlane plane);

    private static List<SVGLayer> Each(List<SVGLayer> layers, Change change) {
        List<SVGLayer> changed = new List<SVGLayer>(layers.Count);
        foreach (SVGLayer layer in layers) {
            SVGLayer copy = layer;
            copy.plane = change(layer.plane);
            changed.Add(copy);
        }
        return changed;
    }

    // The layers, cut to the shape or out of it.
    private static List<SVGLayer> With(int kind, List<SVGLayer> layers, SVGPlane shape) {
        if (shape == null) {
            return (kind == SVGPlane.IN) ? new List<SVGLayer>() : layers;
        }
        return Each(layers, delegate(SVGPlane a) { return new SVGPlane(kind, a, shape); });
    }

    // Returns what the filter draws of an element whose bounding box is of the
    // width and height, or null for a filter that is not drawn, whose element
    // is drawn as it is. exact is false for one whose layers are not what it
    // is, and opaque is for an element that nothing shows through, and mixes is
    // true for one that mixes their colors in linear RGB, which a PDF does not.
    internal List<SVGLayer> Layers(double width, double height, bool opaque, out bool exact, out bool mixes) {
        SVGPlane source = new SVGPlane(SVGPlane.SOURCE, null, null);
        SVGPlane flood = new SVGPlane(SVGPlane.FLOOD, null, null);
        List<SVGLayer>[] results = new List<SVGLayer>[steps.Count];
        bool partly = false;    // Something of it is not drawn
        exact = !this.exact;
        mixes = false;
        double scaleX = 1.0;
        double scaleY = 1.0;
        if (inBox) {
            scaleX = width;
            scaleY = height;
        }
        for (int i = 0; i < steps.Count; i++) {
            SVGFilterStep step = steps[i];
            List<SVGLayer> input = (step.inputs.Count > 0)
                    ? ResultOf(step.inputs[0], results, source) : new List<SVGLayer>();
            List<SVGLayer> input2 = (step.inputs.Count > 1)
                    ? ResultOf(step.inputs[1], results, source) : new List<SVGLayer>();
            double dx = step.x*scaleX;
            double dy = step.y*scaleY;
            List<SVGLayer> result = input;
            exact = exact && !step.pixels.given;
            switch (step.name) {
                case "feOffset":
                    exact = exact && !HasFlood(input);
                    result = Each(input, delegate(SVGPlane a) { return a.Moved(dx, dy); });
                    break;
                case "feGaussianBlur":
                    exact = exact && !HasFlood(input) && input.Count < 2;
                    result = Each(input, delegate(SVGPlane a) { return a.Blurred(dx, dy, step.linear); });
                    break;
                case "feMorphology":
                    if (dx == 0.0 && dy == 0.0) {
                        break;  // It does nothing
                    }
                    exact = exact && !HasFlood(input);
                    double shrink = step.operation.Equals("dilate") ? 0.0 : 1.0;
                    result = Each(input, delegate(SVGPlane a) {
                        SVGPlane spread = new SVGPlane(SVGPlane.SPREAD, a, null);
                        spread.x = dx;
                        spread.y = dy;
                        spread.k = new double[] {shrink, 0.0, 0.0, 0.0};
                        return spread;
                    });
                    break;
                case "feFlood":
                    exact = exact && steps.Count > 1;
                    result = new List<SVGLayer>();
                    if (step.alpha > 0.0) {
                        result.Add(new SVGLayer(flood.Scaled(step.alpha, 0.0), step.color));
                    }
                    break;
                case "feDropShadow":
                    result = new List<SVGLayer>();
                    SVGPlane shadow = ShapeOf(input, 0);
                    if (shadow != null) {
                        shadow = shadow.Blurred(step.k[0]*scaleX, step.k[1]*scaleY, false).Moved(dx, dy);
                        result.Add(new SVGLayer(shadow.Scaled(step.alpha, 0.0), step.color));
                        mixes = mixes || (step.linear && !opaque);
                    }
                    result.AddRange(input);
                    break;
                case "feMerge":
                    result = new List<SVGLayer>();
                    foreach (int merged in step.inputs) {
                        List<SVGLayer> over = ResultOf(merged, results, source);
                        mixes = mixes || (result.Count > 0 && step.linear && !(opaque && IsSolid(over)));
                        result.AddRange(over);
                        if (result.Count > MAX_LAYERS) {
                            break;      // Drawn as pixels
                        }
                    }
                    break;
                case "feBlend":
                    result = Over(input2, input);
                    mixes = mixes || (input2.Count > 0 && step.linear
                            && !(step.blend == null && opaque && IsSolid(input)));
                    if (step.blend != null) {
                        // The input is blended as one, not each of its layers
                        exact = exact && input.Count < 2 && (input.Count == 0 || input[0].blend == null);
                        for (int k = input2.Count; k < result.Count; k++) {
                            SVGLayer mixed = result[k];
                            if (mixed.blend == null) {
                                mixed.blend = step.blend;
                                result[k] = mixed;
                            }
                        }
                    }
                    break;
                case "feColorMatrix":
                case "feComponentTransfer":
                    if (step.matrix == null) {
                        partly = true;
                        break;
                    }
                    result = new List<SVGLayer>(input.Count);
                    for (int k = 0; k < input.Count; k++) {
                        SVGLayer layer = input[k];
                        SVGTransfer[] transfer = step.pixels.transfer;
                        if ((layer.graphic && (step.matrix[15] != 0.0 || step.matrix[16] != 0.0
                                || step.matrix[17] != 0.0))
                                || (transfer != null && transfer[0] != null && transfer[0].kind != 'l')) {
                            exact = false;
                        }
                        double fade = step.matrix[18];
                        if (fade > 0.0 && fade < 1.0) {
                            // What is under another layer does not show through it once it fades
                            SVGPlane above = ShapeOf(input, k + 1);
                            if (above != null) {
                                layer.plane = new SVGPlane(SVGPlane.OUT, layer.plane, above);
                            }
                        }
                        result.Add(layer.Recolored(step));
                    }
                    break;
                case "feComposite":
                    exact = exact && input.Count < 2 && (!step.operation.Equals("xor") || input2.Count < 2)
                            && !step.operation.Equals("lighter");
                    mixes = mixes || (IsOver(step.operation) && input2.Count > 0 && step.linear
                            && !(opaque && IsSolid(input)));
                    result = Composite(step, input, input2, flood);
                    break;
                case "feDisplacementMap":
                case "feConvolveMatrix":
                    partly = true;  // What they change is drawn as it is
                    break;
                default:
                    partly = true;
                    result = new List<SVGLayer>();
                    break;
            }
            if (result.Count > MAX_LAYERS) {
                exact = false;
                mixes = false;
                return this.exact ? new List<SVGLayer>() : null;
            }
            results[i] = result;
        }
        List<SVGLayer> drawn = new List<SVGLayer>();
        bool graphic = false;
        foreach (SVGLayer last in results[results.Length - 1]) {
            if (last.unknown) {
                partly = true;
                continue;
            }
            graphic = graphic || last.graphic;
            SVGLayer layer = last;
            layer.plane = layer.plane.Ordered();
            drawn.Add(layer);
        }
        exact = exact && !partly;
        return (graphic || !partly) ? drawn : null;
    }

    // Returns true for an operator of feComposite that draws both inputs, the
    // first over the second.
    private static bool IsOver(String operation) {
        switch (operation) {
            case "in":
            case "out":
            case "xor":
            case "lighter":
            case "arithmetic":
                return false;
        }
        return true;
    }

    // Returns true when one of the layers is of the region of the filter, whose
    // edges are seen once it is moved or blurred.
    private static bool HasFlood(List<SVGLayer> layers) {
        foreach (SVGLayer layer in layers) {
            if (IsFlooded(layer.plane)) {
                return true;
            }
        }
        return false;
    }

    private static bool IsFlooded(SVGPlane plane) {
        for (; plane != null; plane = plane.a) {
            if (plane.kind == SVGPlane.SCALE && plane.k[0] == 0.0) {
                return plane.k[1] > 0.0;
            }
            if (plane.kind == SVGPlane.FLOOD || (plane.kind == SVGPlane.SCALE && plane.k[1] > 0.0)
                    || (plane.kind == SVGPlane.ARITHMETIC && plane.k[3] > 0.0)) {
                return true;
            }
            if (plane.kind == SVGPlane.IN) {
                return false;
            }
        }
        return false;
    }

    // Returns true when the layers are the element as it is, or one made like
    // it, whose edges alone are mixed with what is under them.
    private static bool IsSolid(List<SVGLayer> layers) {
        foreach (SVGLayer layer in layers) {
            if (!layer.graphic || (layer.plane.kind != SVGPlane.SOURCE && layer.plane.kind != SVGPlane.OFFSET)) {
                return false;
            }
        }
        return true;
    }

    // Returns the layers of an input of a step.
    private static List<SVGLayer> ResultOf(int input, List<SVGLayer>[] results, SVGPlane source) {
        List<SVGLayer> layers = new List<SVGLayer>();
        if (input == SOURCE_GRAPHIC) {
            SVGLayer layer = new SVGLayer(source, 0);
            layer.graphic = true;
            layers.Add(layer);
        } else if (input == SOURCE_ALPHA) {
            layers.Add(new SVGLayer(source, Color.black));
        } else if (input != NO_SOURCE) {
            return results[input];
        }
        return layers;
    }

    // Returns the layers of both, the second over the first.
    private static List<SVGLayer> Over(List<SVGLayer> under, List<SVGLayer> over) {
        List<SVGLayer> layers = new List<SVGLayer>(under);
        layers.AddRange(over);
        return layers;
    }

    // Returns what an feComposite draws of its two inputs.
    private static List<SVGLayer> Composite(SVGFilterStep step, List<SVGLayer> input, List<SVGLayer> input2,
            SVGPlane flood) {
        SVGPlane shape = ShapeOf(input, 0);
        SVGPlane shape2 = ShapeOf(input2, 0);
        switch (step.operation) {
            case "in":
                return With(SVGPlane.IN, input, shape2);
            case "out":
                return With(SVGPlane.OUT, input, shape2);
            case "atop":
                return Over(input2, With(SVGPlane.IN, input, shape2));
            case "xor":
                return Over(With(SVGPlane.OUT, input2, shape), With(SVGPlane.OUT, input, shape2));
            case "lighter":
                return input;   // Without pixels, the first input as it is
            case "arithmetic":
                SVGPlane empty = flood.Scaled(0.0, 0.0);
                if (shape == null) {
                    shape = empty;
                }
                if (shape2 == null) {
                    shape2 = empty;
                }
                double[] k = step.k;
                SVGPlane plane;
                if (k[0] == 0.0 && k[1] == -1.0 && k[2] == 1.0 && k[3] == 0.0) {
                    // An inner shadow: where the second is and the first is not
                    plane = new SVGPlane(SVGPlane.IN, shape.Scaled(-1.0, 1.0), shape2);
                } else {
                    plane = new SVGPlane(SVGPlane.ARITHMETIC, shape, shape2);
                    plane.k = k;
                }
                SVGLayer layer = new SVGLayer(plane, Color.black);
                layer.unknown = true;
                return new List<SVGLayer> {layer};
            default:
                return Over(input2, input);
        }
    }

    // Returns the alpha of the layers together, from the one at the index, or
    // null for none.
    private static SVGPlane ShapeOf(List<SVGLayer> layers, int from) {
        SVGPlane shape = null;
        for (int i = from; i < layers.Count; i++) {
            SVGLayer layer = layers[i];
            if (shape == null) {
                shape = layer.plane;
            } else if (shape != layer.plane) {
                // One over the other: a + b - ab
                shape = new SVGPlane(SVGPlane.ARITHMETIC, layer.plane, shape);
                shape.k = new double[] {-1.0, 1.0, 1.0, 0.0};
            }
        }
        return shape;
    }
}

/// <summary>A primitive of a filter.</summary>
internal sealed class SVGFilterStep {
    internal String name = "";
    internal List<int> inputs = new List<int>();    // Each a step before it or one of the sources
    internal double x = 0.0;
    internal double y = 0.0;
    internal int color = 0;
    internal double alpha = 1.0;
    internal bool linear = false;   // color-interpolation-filters="linearRGB", as it is unless given
    internal String operation = ""; // Its operator
    internal BlendMode? blend = null;   // Of feBlend, or null for normal
    internal double[] k = new double[4];
    // Of feColorMatrix and feComponentTransfer, or null for one that is not drawn
    internal double[] matrix = null;
    internal SVGColorStep recolor = null;   // What it does to the colors, or null for nothing
    internal SVGPixelStep pixels = null;

    internal SVGFilterStep(int input) {
        inputs.Add(input);
    }

    // Returns a copy, with inputs and pixels of its own.
    internal SVGFilterStep Copy() {
        SVGFilterStep step = (SVGFilterStep) MemberwiseClone();
        step.inputs = new List<int>(inputs);
        step.pixels = pixels.Copy();
        return step;
    }
}

/// <summary>
/// How the alpha of a layer is made from that of the element, or, of a layer in
/// the colors of the element, all of its channels.
/// </summary>
internal sealed class SVGPlane {
    internal const int SOURCE = 0;      // The element
    internal const int FLOOD = 1;       // The filter's box, whole
    internal const int OFFSET = 2;      // a, moved
    internal const int BLUR = 3;        // a, blurred
    internal const int SPREAD = 4;      // a, grown, or with k[0] shrunk
    internal const int SCALE = 5;       // k[0] times a plus k[1], from 0 to 1
    internal const int IN = 6;          // a where b is
    internal const int OUT = 7;         // a where b is not
    internal const int ARITHMETIC = 8;  // k[0]ab + k[1]a + k[2]b + k[3]

    private static readonly double[] NONE = new double[4];

    internal readonly int kind;     // One of those above
    internal readonly SVGPlane a;
    internal readonly SVGPlane b;
    internal double x = 0.0;        // How far it is moved, blurred or spread, in the user space
    internal double y = 0.0;
    internal double[] k = NONE;     // Never changed in place
    internal bool linear = false;

    internal SVGPlane(int kind, SVGPlane a, SVGPlane b) {
        this.kind = kind;
        this.a = a;
        this.b = b;
    }

    // Returns the plane moved, itself when it is not.
    internal SVGPlane Moved(double dx, double dy) {
        if ((dx == 0.0 && dy == 0.0) || kind == FLOOD) {
            return this;
        }
        SVGPlane plane = new SVGPlane(OFFSET, this, null);
        plane.x = dx;
        plane.y = dy;
        return plane;
    }

    // Returns the plane blurred, itself when it is not.
    internal SVGPlane Blurred(double dx, double dy, bool linear) {
        if ((dx == 0.0 && dy == 0.0) || kind == FLOOD) {
            return this;
        }
        SVGPlane plane = new SVGPlane(BLUR, this, null);
        plane.x = dx;
        plane.y = dy;
        plane.linear = linear;
        return plane;
    }

    // Returns the plane times m plus c, itself when that is the same.
    internal SVGPlane Scaled(double m, double c) {
        if (m == 1.0 && c == 0.0) {
            return this;
        }
        SVGPlane plane = new SVGPlane(SCALE, this, null);
        plane.k = new double[] {m, c, 0.0, 0.0};
        return plane;
    }

    // Returns the plane with what cuts it to another, or out of it, done last,
    // where a faint one is made fainter after that: the shape of the element
    // then cuts it as sharply as a path is drawn.
    internal SVGPlane Ordered() {
        if (kind != SCALE || k[1] != 0.0 || !(k[0] >= 0.0 && k[0] <= 1.0)) {
            return this;
        }
        SVGPlane cut = a.Ordered();
        if (cut.kind != IN && cut.kind != OUT) {
            return this;
        }
        return new SVGPlane(cut.kind, cut.a.Scaled(k[0], 0.0), cut.b);
    }

    // Returns the plane as the shape of the element moved and faded, which
    // needs no picture, or false for another.
    internal bool Sharp(bool opaque, out double dx, out double dy, out double alpha) {
        bool ok;
        if (kind == SOURCE) {
            dx = 0.0;
            dy = 0.0;
            alpha = 1.0;
            return true;
        } else if (kind == OFFSET) {
            ok = a.Sharp(opaque, out dx, out dy, out alpha);
            dx = dx + x;
            dy = dy + y;
            return ok;
        } else if (kind == SCALE && k[1] == 0.0 && k[0] >= 0.0 && (k[0] <= 1.0 || opaque)) {
            ok = a.Sharp(opaque, out dx, out dy, out alpha);
            alpha = Math.Min(1.0, alpha*k[0]);
            return ok;
        }
        dx = 0.0;
        dy = 0.0;
        alpha = 0.0;
        return false;
    }
}

/// <summary>
/// A part of what a filter draws, the first at the bottom: the element, in its
/// colors, or its shape in one color.
/// </summary>
internal struct SVGLayer {
    internal SVGPlane plane;
    internal bool graphic;      // In the colors of the element
    internal SVGColorStep[] recolor;    // What is done to these, or null
    internal int color;
    internal BlendMode? blend;  // How it is mixed with the layers under it, or null
    internal bool unknown;      // In colors that are not known: it is not drawn, but its shape may be

    internal SVGLayer(SVGPlane plane, int color) {
        this.plane = plane;
        this.graphic = false;
        this.recolor = null;
        this.color = color;
        this.blend = null;
        this.unknown = false;
    }

    // Returns the layer with its color, and its alpha, by the matrix of an
    // feColorMatrix. The colors of the element itself are changed as it is
    // drawn, but for a matrix that makes them all one.
    internal SVGLayer Recolored(SVGFilterStep step) {
        SVGLayer layer = this;
        double[] m = step.matrix;
        bool one = step.recolor == null || step.recolor.tables == null;
        for (int row = 0; row < 3; row++) {
            one = one && m[5*row] == 0.0 && m[5*row + 1] == 0.0 && m[5*row + 2] == 0.0 && m[5*row + 3] == 0.0;
        }
        if ((layer.graphic || layer.unknown) && !one) {
            if (layer.graphic && step.recolor != null) {
                layer.recolor = SVGColorStep.Join(layer.recolor, new SVGColorStep[] {step.recolor});
            }
            layer.plane = layer.plane.Scaled(m[18], m[19]);
            return layer;
        }
        if (one) {
            layer.blend = null;     // The same color as what is under it
        }
        if (layer.graphic || layer.unknown) {
            // The alpha is that of the element, whatever its colors
            layer.graphic = false;
            layer.unknown = false;
            layer.recolor = null;
            layer.plane = layer.plane.Scaled(m[18], m[19]);
        } else {
            double mix = 0.0;
            for (int i = 0; i < 3; i++) {
                mix += m[15 + i]*SVGColorStep.Channel((layer.color >> (16 - 8*i)) & 0xFF, step.linear);
            }
            layer.plane = layer.plane.Scaled(m[18], mix + m[19]);
        }
        if (one) {
            layer.color = 0;
            for (int row = 0; row < 3; row++) {
                layer.color = (layer.color << 8) | SVGColorStep.ChannelOf(m[5*row + 4], step.linear);
            }
        } else if (step.recolor != null) {
            layer.color = step.recolor.Of(layer.color);
        }
        return layer;
    }
}

internal sealed partial class SVGReader {
    // Returns the filter of the element whose state it is, read once, or null
    // for none, or for one that is not there or is not drawn.
    private SVGFilter FilterOf(SVGState state) {
        if (String.IsNullOrEmpty(state.filter)) {
            return null;
        }
        String id = SVGState.UrlId(state.filter);
        if (!String.IsNullOrEmpty(id)
                && SVGState.Trim(state.filter.Substring(state.filter.IndexOf(')') + 1)).Length == 0) {
            return FilterNamed(id);
        }
        // Functions, or it is not the only one
        SVGFilter.FunctionsKey key = new SVGFilter.FunctionsKey(state);
        SVGFilter read;
        if (!functions.TryGetValue(key, out read)) {
            read = HasUrl(state.filter) ? FilterList(state) : FilterFunctions(state);
            functions[key] = read;
        }
        return read;
    }

    private static bool HasUrl(String filter) {
        return SVGState.ToLower(filter).IndexOf("url(", StringComparison.Ordinal) >= 0;
    }

    // Returns the filter element of the id, read once, or null for one that is
    // not there or is not drawn.
    private SVGFilter FilterNamed(String id) {
        SVGFilter filter;
        if (!filters.TryGetValue(id, out filter)) {
            filters[id] = null;     // It may name an element that has it
            XMLNode node = ElementOf(id);
            if (node != null && node.GetLocalName().Equals("filter")) {
                filter = ReadFilter(node);
            }
            filters[id] = filter;
        }
        return filter;
    }

    // Returns the filter of a filter property that names filters by their urls
    // among its functions, or several of them: the steps of all, one after the
    // other, or null when one of them is none.
    private SVGFilter FilterList(SVGState state) {
        SVGFilter all = new SVGFilter();
        all.unbounded = true;
        all.exact = true;
        String text = state.filter;
        while (SVGState.Trim(text).Length > 0) {
            int depth = 0;
            int end = 0;
            while (end < text.Length) {
                end++;
                if (text[end - 1] == '(') {
                    depth++;
                } else if (text[end - 1] == ')') {
                    depth--;
                    if (depth <= 0) {
                        break;
                    }
                }
            }
            SVGState one = state.Copy();
            one.filter = SVGState.Trim(text.Substring(0, end));
            text = text.Substring(end);
            if (depth != 0) {
                return null;    // A parenthesis is not closed, or not opened
            }
            SVGFilter filter = null;
            String id = SVGState.UrlId(one.filter);
            if (!String.IsNullOrEmpty(id)) {
                filter = FilterNamed(id);
                if (filter == null) {
                    continue;   // One that is not there does nothing
                }
            } else if (!HasUrl(one.filter)) {   // Not in a function
                filter = FilterOf(one);
            }
            if (filter == null) {
                return null;
            }
            int before = all.steps.Count;
            if (before + filter.steps.Count + 1 > SVGFilter.MAX_STEPS) {
                return null;
            }
            int shape = SVGFilter.SOURCE_ALPHA;
            if (before > 0 && !filter.unbounded) {  // The alpha of what the one before draws
                shape = before;
                SVGFilterStep step = new SVGFilterStep(before - 1);
                step.name = "feColorMatrix";
                step.matrix = new double[20];
                step.matrix[18] = 1.0;
                step.pixels = new SVGPixelStep();
                step.pixels.matrix = step.matrix;
                all.steps.Add(step);
            }
            int first = all.steps.Count;
            foreach (SVGFilterStep given in filter.steps) {
                SVGFilterStep step = given.Copy();
                for (int i = 0; i < step.inputs.Count; i++) {
                    int input = step.inputs[i];
                    if (input >= 0) {
                        step.inputs[i] = first + input;
                    } else if (input == SVGFilter.SOURCE_ALPHA) {
                        step.inputs[i] = shape;
                    } else if (input == SVGFilter.SOURCE_GRAPHIC && before > 0) {
                        step.inputs[i] = before - 1;
                    }
                }
                if (!filter.unbounded) {
                    step.pixels.region = filter;
                }
                all.steps.Add(step);
            }
        }
        return (all.steps.Count == 0) ? null : all;     // An empty filter in a list does nothing
    }

    // Returns the attribute of an element of a filter, or "" for none or for
    // one too long.
    private static String FilterAttribute(XMLNode node, String name) {
        return SVGState.Trim(Short(Attribute(node, name)));
    }

    // Returns the number of an attribute of a step.
    private static double FilterNumber(XMLNode node, String name, double given) {
        double value;
        if (!SVGState.ParseNumber(FilterAttribute(node, name), false, out value) || !(Math.Abs(value) <= 1e6)) {
            return given;
        }
        return value;
    }

    // Returns the input of a step: the step before, last, unless it names another.
    private static int FilterInput(XMLNode node, String name, Dictionary<String, int> named, int last) {
        String value = FilterAttribute(node, name);
        switch (value) {
            case "SourceGraphic":
                return SVGFilter.SOURCE_GRAPHIC;
            case "SourceAlpha":
                return SVGFilter.SOURCE_ALPHA;
        }
        int step;
        return named.TryGetValue(value, out step) ? step : last;
    }

    // Reads a filter element, and returns null for one with too many steps. One
    // of none draws nothing.
    private SVGFilter ReadFilter(XMLNode node) {
        SVGFilter filter = new SVGFilter();
        filter.userSpace = FilterAttribute(node, "filterUnits").Equals("userSpaceOnUse");
        filter.inBox = FilterAttribute(node, "primitiveUnits").Equals("objectBoundingBox");
        filter.x = FilterAttribute(node, "x");
        filter.y = FilterAttribute(node, "y");
        filter.w = FilterAttribute(node, "width");
        filter.h = FilterAttribute(node, "height");
        filter.fontSize = FontSizeOf(node, filter.x, filter.y, filter.w, filter.h);
        const String space = "color-interpolation-filters";
        Dictionary<String, String> own = Properties(node, space, "flood-color", "flood-opacity");
        String given = Attribute(own, space);
        Dictionary<String, int> named = new Dictionary<String, int>(StringComparer.Ordinal);
        foreach (XMLNode child in node.GetChildren()) {
            String name = child.GetLocalName();
            if (!name.StartsWith("fe", StringComparison.Ordinal)) {
                continue;
            }
            if (filter.steps.Count == SVGFilter.MAX_STEPS) {
                return null;
            }
            Dictionary<String, String> properties = Properties(child, space, "flood-color", "flood-opacity");
            foreach (String inherited in new String[] {"flood-color", "flood-opacity"}) {
                if (Attribute(properties, inherited).Equals("inherit")) {
                    properties[inherited] = Attribute(own, inherited);
                }
            }
            int last = filter.steps.Count - 1;  // The step before, or the element itself
            SVGFilterStep step = new SVGFilterStep(FilterInput(child, "in", named, last));
            step.name = name;
            if (name.Equals("feFlood") || name.Equals("feTurbulence") || name.Equals("feImage")) {
                step.inputs.Clear();
            }
            String linear = Attribute(properties, space);
            if (linear.Length == 0 || linear.Equals("inherit")) {
                linear = given;
            }
            step.linear = !linear.Equals("sRGB");
            switch (name) {
                case "feDropShadow":
                case "feFlood":
                    step.color = FloodColor(Attribute(properties, "flood-color"),
                            Attribute(properties, "flood-opacity"), out step.alpha);
                    if (name.Equals("feFlood")) {
                        break;
                    }
                    step.x = FilterNumber(child, "dx", 2.0);
                    step.y = FilterNumber(child, "dy", 2.0);
                    SVGFilter.PairOf(FilterAttribute(child, "stdDeviation"), 2.0, out step.k[0], out step.k[1]);
                    break;
                case "feGaussianBlur":
                    SVGFilter.PairOf(FilterAttribute(child, "stdDeviation"), 0.0, out step.x, out step.y);
                    break;
                case "feMorphology":
                    SVGFilter.PairOf(FilterAttribute(child, "radius"), 0.0, out step.x, out step.y);
                    step.operation = FilterAttribute(child, "operator");
                    break;
                case "feOffset":
                    step.x = FilterNumber(child, "dx", 0.0);
                    step.y = FilterNumber(child, "dy", 0.0);
                    break;
                case "feBlend":
                    step.inputs.Add(FilterInput(child, "in2", named, last));
                    step.blend = SVGBlend.ModeOf(FilterAttribute(child, "mode"));
                    filter.blends = filter.blends || step.blend != null;
                    break;
                case "feDisplacementMap":
                    step.inputs.Add(FilterInput(child, "in2", named, last));
                    break;
                case "feComposite":
                    step.inputs.Add(FilterInput(child, "in2", named, last));
                    step.operation = FilterAttribute(child, "operator");
                    step.k = new double[] {FilterNumber(child, "k1", 0.0), FilterNumber(child, "k2", 0.0),
                        FilterNumber(child, "k3", 0.0), FilterNumber(child, "k4", 0.0)};
                    break;
                case "feMerge":
                    step.inputs.Clear();
                    foreach (XMLNode merged in child.GetChildren()) {
                        if (merged.GetLocalName().Equals("feMergeNode")) {
                            step.inputs.Add(FilterInput(merged, "in", named, last));
                        }
                    }
                    break;
                case "feColorMatrix":
                    step.matrix = SVGFilter.ColorMatrix(FilterAttribute(child, "type"), Attribute(child, "values"));
                    if (step.matrix != null) {
                        step.recolor = SVGColorStep.Of(step.matrix, null, step.linear);
                    }
                    break;
                case "feComponentTransfer":
                    step.matrix = TransferMatrix(child);
                    step.recolor = SVGColorStep.Of(step.matrix, TransferTables(child, step.matrix, step.linear),
                            step.linear);
                    break;
            }
            step.pixels = ReadPixelStep(child, step);
            filter.steps.Add(step);
            String result = FilterAttribute(child, "result");
            if (result.Length > 0) {
                named[result] = filter.steps.Count - 1;
            }
        }
        return filter;
    }

    // Returns the flood-color, black unless given, and its opacity.
    private static int FloodColor(String color, String opacity, out double alpha) {
        SVGState state = new SVGState();
        if (color.Length > 0) {
            state.SetProperty("fill", color);
        }
        alpha = (double) state.fillAlpha;
        float value;
        if (SVGState.ParseOpacity(opacity, out value)) {
            alpha = alpha*(double) value;
        }
        if (state.fill == Color.transparent) {
            alpha = 0.0;
            return Color.black;
        }
        return state.fill;
    }

    // Returns what an feComponentTransfer does as the matrix of an
    // feColorMatrix, its functions that are not straight lines left out: those
    // of the colors are in TransferTables, and one of the alpha is not drawn.
    private static double[] TransferMatrix(XMLNode node) {
        double[] matrix = SVGFilter.FadeMatrix(1.0);
        foreach (XMLNode child in node.GetChildren()) {
            String name = child.GetLocalName();
            if (name.Length != 7 || !name.StartsWith("feFunc", StringComparison.Ordinal)) {
                continue;
            }
            int row = "RGBA".IndexOf(name[6]);
            if (row < 0) {
                continue;
            }
            double slope = 1.0;
            double intercept = 0.0;
            String type = SVGState.Trim(Attribute(child, "type"));
            if (type.Equals("linear")) {
                double v;
                if (SVGState.ParseNumber(Short(Attribute(child, "slope")), false, out v)) {
                    slope = v;
                }
                if (SVGState.ParseNumber(Short(Attribute(child, "intercept")), false, out v)) {
                    intercept = v;
                }
            } else if (type.Equals("table")) {
                List<double> v = SVGState.ParseNumbers(Short(Attribute(child, "tableValues")));
                if (v != null && v.Count == 2) {
                    slope = v[1] - v[0];
                    intercept = v[0];
                }
            }
            if (Math.Abs(slope) <= 1e6 && Math.Abs(intercept) <= 1e6) {
                matrix[6*row] = slope;
                matrix[5*row + 4] = intercept;
            }
        }
        return matrix;
    }

    // Returns the filter of the functions of a filter property: null for
    // none, or when it cannot read one of them.
    private static SVGFilter FilterFunctions(SVGState state) {
        SVGFilter filter = new SVGFilter();
        filter.unbounded = true;
        String text = SVGState.ToLower(state.filter);
        int at = 0;     // An index, as a copy of the rest for each function is N x N characters
        while (filter.steps.Count < SVGFilter.MAX_STEPS) {
            int open = text.IndexOf('(', at);
            if (open < 0) {
                break;
            }
            String name = SVGState.Trim(text.Substring(at, open - at));
            int depth = 1;
            int end = open + 1;
            while (end < text.Length && depth > 0) {
                if (text[end] == '(') {
                    depth++;
                } else if (text[end] == ')') {
                    depth--;
                }
                end++;
            }
            if (depth > 0) {
                break;
            }
            at = end;
            String value = SVGState.Trim(Short(text.Substring(open + 1, end - open - 2)));
            SVGFilterStep step = new SVGFilterStep(filter.steps.Count - 1);
            if (name.Equals("blur")) {
                step.name = "feGaussianBlur";
                double length = TextLength(value, state);
                if (length > 0.0) {
                    step.x = length;
                    step.y = length;
                }
            } else if (name.Equals("drop-shadow")) {
                List<double> lengths = new List<double>();
                List<String> paint = new List<String>();
                foreach (String part in SVGFilter.ShadowParts(value)) {
                    double length = TextLength(part, state);
                    if (!double.IsNaN(length)) {
                        lengths.Add(length);
                    } else {
                        paint.Add(part);
                    }
                }
                if (lengths.Count < 2 || lengths.Count > 3 || paint.Count > 1) {
                    return null;
                }
                step.name = "feDropShadow";
                step.x = lengths[0];
                step.y = lengths[1];
                if (lengths.Count == 3) {
                    step.k[0] = Math.Max(lengths[2], 0.0);
                    step.k[1] = step.k[0];
                }
                step.color = state.color;
                step.alpha = (double) state.colorAlpha;
                if (paint.Count == 1 && !paint[0].Equals("currentcolor")) {
                    step.color = FloodColor(paint[0], "", out step.alpha);
                }
            } else if (name.Equals("opacity")) {
                float opacity;
                if (!SVGState.ParseOpacity(value, out opacity)) {
                    return null;
                }
                step.name = "feColorMatrix";
                step.matrix = SVGFilter.FadeMatrix((double) opacity);
            } else {
                step.matrix = SVGColorStep.ColorFunction(name, value);
                if (step.matrix == null) {
                    return null;
                }
                step.name = "feColorMatrix";
                step.recolor = SVGColorStep.Of(step.matrix, null, false);
            }
            step.pixels = new SVGPixelStep();
            step.pixels.matrix = step.matrix;
            filter.steps.Add(step);
        }
        return (filter.steps.Count == 0) ? null : filter;
    }
}
}   // End of PDFjet.NET namespace
