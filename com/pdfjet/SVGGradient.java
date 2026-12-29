/*
 * SVGGradient.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * The gradients of an SVG file, drawn as the shadings of a PDF: a
 * linearGradient as an axial shading (ShadingType 2) and a radialGradient as a
 * radial one (ShadingType 3), of their stops joined by a stitching function
 * (FunctionType 3) of exponential ones (FunctionType 2), as the SVG 1.1
 * specification, chapter 13, and the PDF specification, ISO 32000-1, 8.7.4.5
 * and 7.10, describe them. The fill of a shape is the shading painted with sh
 * inside the shape as a clip, so that it is drawn the same in a page, a
 * stamp or a page that was read.
 *
 * A gradient is as its element and the gradients its href names give it: its
 * geometry, in the attributes it names, its units, transform, spread and
 * stops.
 */
class SVGGradient implements Cloneable {
    // The spreadMethod of a gradient: what is drawn past its ends.
    static final int SPREAD_PAD = 0;
    static final int SPREAD_REFLECT = 1;
    static final int SPREAD_REPEAT = 2;

    // The most stops of a gradient that are read, and the most pieces of the
    // function of a shading: a gradient that repeats more is drawn padded.
    static final int MAX_STOPS = 256;
    static final int MAX_SHADING_PIECES = 4096;
    static final int MAX_GRADIENT_COPIES = 512;

    // The most pieces of the shadings of an SVG image, those of its fades
    // counted too, and the most it has drawn before its gradients that reflect
    // or repeat are drawn padded: a small file of many shapes, each filled
    // with a gradient of many copies, would make a PDF of hundreds of
    // megabytes. A fill past the most is drawn in the mean color of its stops,
    // as when it has no shading.
    static final int MAX_IMAGE_PIECES = 65536;
    static final int MAX_IMAGE_COPYING = 32768;

    boolean radial = false;
    boolean userSpace = false;              // gradientUnits="userSpaceOnUse"
    float fontSize = 0f;                    // Of its element, for a geometry in the units of it
    // x1, y1, x2, y2, or cx, cy, r, fx, fy, fr, as given
    Map<String, String> geometry = new HashMap<String, String>();
    double[] transform = SVGState.IDENTITY;
    String origin = "";                     // Its transform-origin, or ""
    int spread = SPREAD_PAD;
    List<Stop> stops = null;

    /** The default constructor */
    SVGGradient() {
    }

    // Returns a copy, of the same parts.
    @Override
    protected SVGGradient clone() {
        try {
            return (SVGGradient) super.clone();
        } catch (CloneNotSupportedException e) {
            throw new IllegalStateException(e);
        }
    }

    /**
     * A stop of a gradient: where it is, from 0 to 1, its color and its
     * opacity, its stop-opacity times the alpha of its stop-color.
     */
    static class Stop {
        double offset;
        int color;
        double opacity;

        Stop(double offset, int color, double opacity) {
            this.offset = offset;
            this.color = color;
            this.opacity = opacity;
        }
    }

    /**
     * What a shape is filled with by a gradient: the shading, as the entries
     * of its dictionary, and the matrix from the space of its coordinates to
     * that of the svg element; or, for a gradient that draws one color, solid,
     * that color. alpha is the opacity the fill is drawn with, the stops' one
     * opacity, or their mean when they differ and the fill is one color. When
     * the opacities of the stops of a shading differ, mask is the shading of
     * them, in gray, that fades the fill as a soft mask, and alpha 1.
     */
    static class Fill implements Cloneable {
        String shading = null;
        String mask = null;
        double[] matrix = SVGState.IDENTITY;
        boolean solid = false;
        int color = 0;
        double alpha = 1.0;
        // Of a shading: the gradient and its geometry, from its start to its end
        SVGGradient gradient = null;
        double[] coords = null;
        // The geometry and the values of the shading, with its copies
        double[] spanCoords = null;
        double[] span = null;

        // Returns a copy, of the same parts.
        @Override
        protected Fill clone() {
            try {
                return (Fill) super.clone();
            } catch (CloneNotSupportedException e) {
                throw new IllegalStateException(e);
            }
        }
    }

    // A piece of the function of a shading: from where to where its stops run.
    private static class Piece {
        final double from;
        final double to;
        final Stop s0;
        final Stop s1;

        Piece(double from, double to, Stop s0, Stop s1) {
            this.from = from;
            this.to = to;
            this.s0 = s0;
            this.s1 = s1;
        }
    }

    // Returns the gradients of the file, by their ids: each with the
    // attributes and the stops it inherits by href from the gradients it
    // names, up to ten of them, which may go round in a circle. A gradient
    // without stops is none, and is left out, as gradientColors leaves it out.
    static Map<String, SVGGradient> readGradients(SVGReader r) {
        Links links = new Links(r.ids);
        Map<String, SVGGradient> gradients = new HashMap<String, SVGGradient>();
        Map<XMLNode, List<Stop>> stopsOf = new HashMap<XMLNode, List<Stop>>();
        Map<XMLNode, double[]> transforms = new HashMap<XMLNode, double[]>();
        for (Map.Entry<String, XMLNode> entry : r.ids.entrySet()) {
            XMLNode node = entry.getValue();
            if (!isGradient(node)) {
                continue;
            }
            SVGGradient g = new SVGGradient();
            g.transform = SVGState.IDENTITY;
            g.radial = node.getLocalName().equals("radialGradient");
            String[] names = {"x1", "y1", "x2", "y2"};
            if (g.radial) {
                names = new String[] {"cx", "cy", "r", "fx", "fy", "fr"};
            }
            String units = "";
            String spread = "";
            boolean haveUnits = false;
            boolean haveTransform = false;
            boolean haveSpread = false;
            boolean haveStops = false;
            XMLNode chain = node;
            for (int i = 0; i < 10 && chain != null && isGradient(chain); i++) {
                Link link = links.of(chain);
                // Those of the other kind of gradient are none of this one's
                if (chain.getLocalName().equals(node.getLocalName())) {
                    for (String name : names) {
                        String value = link.values.get(name);
                        if (value != null && !g.geometry.containsKey(name)) {
                            g.geometry.put(name, SVGPattern.shortValue(value));
                        }
                    }
                }
                String value = link.values.get("gradientUnits");
                if (value != null && !haveUnits) {
                    units = SVGPattern.shortValue(value);
                    haveUnits = true;
                }
                value = link.values.get("gradientTransform");
                if (value != null && !haveTransform) {
                    double[] transform = SVGPattern.transformOf(transforms, chain, value);
                    haveTransform = transform != null;
                    g.transform = haveTransform ? transform : SVGState.IDENTITY;
                }
                value = link.values.get("spreadMethod");
                if (value != null && !haveSpread) {
                    spread = SVGPattern.shortValue(value);
                    haveSpread = true;
                }
                if (!haveStops) {
                    List<Stop> stops = stopsOf.get(chain);
                    if (stops == null) {
                        stops = readStops(r, chain);
                        stopsOf.put(chain, stops);
                    }
                    if (stops.size() > 0) {
                        g.stops = stops;
                        haveStops = true;
                    }
                }
                chain = link.next;
            }
            if (!haveStops) {
                continue;
            }
            g.userSpace = SVGState.trim(units).equals("userSpaceOnUse");
            spread = SVGState.trim(spread);
            if (spread.equals("reflect")) {
                g.spread = SPREAD_REFLECT;
            } else if (spread.equals("repeat")) {
                g.spread = SPREAD_REPEAT;
            }
            if (!SVGState.isIdentity(g.transform)) {
                g.origin = SVGPattern.shortValue(r.property(node, "transform-origin"));
            }
            SVGState state = r.inherited(node);
            g.fontSize = state.fontSize;
            if (state.linear) {
                g.stops = linearStops(g.stops);
            }
            gradients.put(entry.getKey(), g);
        }
        return gradients;
    }

    // Returns true when the element is a gradient.
    static boolean isGradient(XMLNode node) {
        String name = node.getLocalName();
        return name.equals("linearGradient") || name.equals("radialGradient");
    }

    /**
     * A gradient or a pattern element in a chain of those that take what they do
     * not have from the next by href: its own values, and the next element.
     */
    static final class Link {
        final Map<String, String> values = new HashMap<String, String>();
        XMLNode next = null;
    }

    /**
     * The elements of the chains, each read once however many chains it is in.
     */
    static final class Links {
        // The attributes that such an element has or takes
        private static final Set<String> VALUES = new HashSet<String>(Arrays.asList(
                "x1", "y1", "x2", "y2", "cx", "cy", "r", "fx", "fy", "fr",
                "gradientUnits", "gradientTransform", "spreadMethod",
                "x", "y", "width", "height", "patternUnits", "patternContentUnits",
                "preserveAspectRatio", "patternTransform", "viewBox"));

        private final Map<XMLNode, Link> links = new HashMap<XMLNode, Link>();
        private final Map<String, XMLNode> ids;

        Links(Map<String, XMLNode> ids) {
            this.ids = ids;
        }

        // Returns the link of the element.
        Link of(XMLNode node) {
            Link link = links.get(node);
            if (link == null) {
                link = new Link();
                link.next = ids.get(SVGReader.href(node));
                for (Map.Entry<String, String> attribute : node.getAttributes().entrySet()) {
                    if (VALUES.contains(attribute.getKey())) {
                        link.values.put(attribute.getKey(), attribute.getValue());
                    }
                }
                links.put(node, link);
            }
            return link;
        }
    }

    // Returns the stops of a gradient element itself, at most MAX_STOPS: an
    // offset is a number or a percentage, kept from 0 to 1 and never before the
    // offset of the stop before it; a stop-color is black and a stop-opacity 1
    // unless given, as attributes, in rules for it or in its style.
    private static List<Stop> readStops(SVGReader r, XMLNode gradient) {
        List<Stop> stops = new ArrayList<Stop>();
        double previous = 0.0;
        for (XMLNode node : gradient.getChildren()) {
            if (!node.getLocalName().equals("stop") || stops.size() == MAX_STOPS) {
                continue;
            }
            String offset = attribute(node, "offset");
            String stopColor = attribute(node, "stop-color");
            String stopOpacity = attribute(node, "stop-opacity");
            for (SVGState.Declaration declaration : r.stopDeclarations(node)) {
                if (declaration.name.equals("stop-color")) {
                    stopColor = declaration.value;
                } else if (declaration.name.equals("stop-opacity")) {
                    stopOpacity = declaration.value;
                }
            }
            Stop stop = new Stop(0.0, Color.black, 1.0);
            stop.offset = Math.max(previous, Math.min(1.0, Math.max(0.0, fraction(offset, 0.0))));
            previous = stop.offset;
            if (SVGState.trim(stopColor).equals("inherit")) {
                // From the gradient, which has it for nothing else
                stopColor = r.property(gradient, "stop-color");
            }
            if (!stopColor.isEmpty()) {
                stopColor = r.colorOf(node, stopColor);
                float[] alpha = {1f};
                Integer c = SVGState.parseColor(r.colorMap, SVGState.trim(stopColor), alpha);
                if (c != null && c != Color.transparent) {
                    stop.color = c;
                    stop.opacity = (double) alpha[0];
                } else if (c != null) {
                    stop.opacity = 0.0;
                }
            }
            stopOpacity = r.valueOf(node, stopOpacity);
            if (!stopOpacity.isEmpty()) {
                stop.opacity = stop.opacity*Math.min(1.0, Math.max(0.0, fraction(stopOpacity, 1.0)));
            }
            stops.add(stop);
        }
        return stops;
    }

    // How many pieces each part of a gradient in linear RGB is drawn in, as a PDF
    // mixes its colors in sRGB.
    private static final int LINEAR_STEPS = 16;

    // Returns the stops with those between them that mix their colors in linear
    // RGB.
    static List<Stop> linearStops(List<Stop> stops) {
        int steps = Math.min(LINEAR_STEPS, Math.max(1, MAX_STOPS/stops.size()));
        List<Stop> all = new ArrayList<Stop>(stops.size()*steps);
        for (int i = 0; i < stops.size(); i++) {
            Stop stop = stops.get(i);
            if (i > 0 && stop.offset > stops.get(i - 1).offset && stop.color != stops.get(i - 1).color) {
                Stop from = stops.get(i - 1);
                for (int k = 1; k < steps; k++) {
                    double part = ((double) k)/((double) steps);
                    int color = 0;
                    for (int shift = 16; shift >= 0; shift -= 8) {
                        double a = SVGRecolor.channel(from.color >> shift & 0xFF, true);
                        double b = SVGRecolor.channel(stop.color >> shift & 0xFF, true);
                        color = color << 8 | SVGRecolor.channelOf(a + part*(b - a), true);
                    }
                    all.add(new Stop(from.offset + part*(stop.offset - from.offset), color,
                            from.opacity + part*(stop.opacity - from.opacity)));
                }
            }
            all.add(stop);
        }
        return all;
    }

    // Returns the attribute of the element, or an empty value.
    private static String attribute(XMLNode node, String name) {
        String value = node.getAttribute(name);
        return (value == null) ? "" : value;
    }

    // Reads a number or a percentage, 50% as 0.5; empty or not a number is
    // the given one.
    static double fraction(String value, double given) {
        value = SVGState.trim(value);
        boolean percent = value.endsWith("%");
        if (percent) {
            value = value.substring(0, value.length() - 1);
        }
        if (value.isEmpty()) {
            return given;
        }
        double v;
        try {
            v = SVGState.parseNumber(value, false);
        } catch (NumberFormatException e) {
            return given;
        }
        if (Double.isNaN(v) || Double.isInfinite(v)) {
            return given;
        }
        if (percent) {
            return v / 100.0;
        }
        return v;
    }

    // Returns how the shape of the operations, in the user space of the state,
    // is filled with the gradient, or null when it is not drawn with it: a
    // shape of no width or height for a gradient of objectBoundingBox, or a
    // transform that flattens it.
    //
    // spent[0] is the number of pieces of the shadings of the image so far,
    // which the fill adds its own to.
    //
    // The context is what the gradient is of when it is not the shape itself,
    // whose bounding box and user space it is then in, or null.
    //
    // reach is how far from the shape is drawn, in its user space, for a
    // stroke: a reflected or repeated gradient goes as far.
    Fill fill(SVGState state, SVGState.Context context, List<PathOp> operations, double reach, int[] spent) {
        Fill f = new Fill();
        f.alpha = stops.get(0).opacity;
        double sum = 0.0;
        boolean same = true;
        for (Stop stop : stops) {
            sum += stop.opacity;
            if (Math.abs(stop.opacity - stops.get(0).opacity) > 1.0/512.0) {
                same = false;
            }
        }
        if (!same) {
            f.alpha = sum / (double) stops.size();
        }
        // A gradient of one color and one opacity, of one stop or of stops of the
        // same color and opacity, is that color
        Stop last = stops.get(stops.size() - 1);
        boolean oneColor = true;
        for (Stop stop : stops) {
            oneColor = oneColor && stop.color == last.color;
        }
        if (oneColor && same) {
            f.solid = true;
            f.color = last.color;
            return f;
        }
        // The space of the gradient's coordinates: the bounding box of the shape,
        // or the user space, and the gradientTransform in it
        double[] m = state.matrix;
        double w = state.viewport[0];
        double h = state.viewport[1];
        List<PathOp> around = operations;
        if (context != null && context.box != null) {
            m = context.state.matrix;
            around = context.box;
            w = context.state.viewport[0];
            h = context.state.viewport[1];
        }
        if (!userSpace) {
            double[] box = bounds(around);
            if (box == null || box[2] - box[0] <= 0.0 || box[3] - box[1] <= 0.0) {
                f.solid = true;
                f.color = last.color;
                f.alpha = 0.0;      // Nothing is drawn with it
                return f;
            }
            m = SVGState.multiply(m, new double[] {box[2] - box[0], 0, 0, box[3] - box[1], box[0], box[1]});
            w = 1.0;
            h = 1.0;
        }
        m = SVGState.multiply(m, transformAbout(origin, transform, state, new double[] {w, h}));
        if (m[0]*m[3] - m[1]*m[2] == 0.0) {
            return null;
        }
        double diagonal = Math.sqrt(w*w + h*h) / Math.sqrt(2.0);
        // The shape's points in the space of the gradient, for how far a reflected
        // or repeated gradient has to go
        double[] inverse = inverse(m);
        List<double[]> points = null;
        if (spread != SPREAD_PAD) {
            points = corners(operations, reach, SVGState.multiply(inverse, state.matrix));
        }
        double[] coords;
        double t0 = 0.0;
        double t1 = 1.0;
        if (radial) {
            double cx = value("cx", "50%", w);
            double cy = value("cy", "50%", h);
            double r = value("r", "50%", diagonal);
            double fx = cx;
            double fy = cy;
            if (geometry.containsKey("fx")) {
                fx = value("fx", "50%", w);
            }
            if (geometry.containsKey("fy")) {
                fy = value("fy", "50%", h);
            }
            double fr = value("fr", "0%", diagonal);
            if (r <= 0.0) {
                f.solid = true;
                f.color = last.color;
                f.alpha = last.opacity;
                return f;
            }
            fr = Math.max(0.0, fr);
            if (fr == r && fx == cx && fy == cy) {
                r = r*1.0001;   // An edge between the first color and the last
            }
            // A repeat to the farthest point, when the focal circle is inside the
            // last one, so that the circles grow faster than they move
            double moved = hypot(cx - fx, cy - fy);
            double grows = r - fr;
            if (points != null && grows > moved) {
                double far = 0.0;
                for (double[] p : points) {
                    far = Math.max(far, hypot(p[0] - fx, p[1] - fy));
                }
                t1 = Math.max(1.0, Math.ceil((far + fr)/(grows - moved)));
            }
            f.coords = new double[] {fx, fy, fr, cx, cy, r};
            coords = new double[] {
                fx + t0*(cx - fx), fy + t0*(cy - fy), fr + t0*(r - fr),
                fx + t1*(cx - fx), fy + t1*(cy - fy), fr + t1*(r - fr)};
        } else {
            double x1 = value("x1", "0%", w);
            double y1 = value("y1", "0%", h);
            double x2 = value("x2", "100%", w);
            double y2 = value("y2", "0%", h);
            double dx = x2 - x1;
            double dy = y2 - y1;
            double length = dx*dx + dy*dy;
            if (length == 0.0) {
                f.solid = true;
                f.color = last.color;
                f.alpha = last.opacity;
                return f;
            }
            if (points == null) {
                // A stop with another at the same end is what is before it, or past it
                int n = stops.size();
                if (n > 1 && stops.get(0).offset == 0.0 && stops.get(1).offset == 0.0) {
                    t0 = -1.0;
                }
                if (n > 1 && stops.get(n - 1).offset == 1.0 && stops.get(n - 2).offset == 1.0) {
                    t1 = 2.0;
                }
            } else {
                double lo = Double.POSITIVE_INFINITY;
                double hi = Double.NEGATIVE_INFINITY;
                for (double[] p : points) {
                    double t = ((p[0] - x1)*dx + (p[1] - y1)*dy) / length;
                    lo = Math.min(lo, t);
                    hi = Math.max(hi, t);
                }
                t0 = Math.min(0.0, Math.floor(lo));
                t1 = Math.max(1.0, Math.ceil(hi));
            }
            f.coords = new double[] {x1, y1, x2, y2};
            coords = new double[] {x1 + t0*dx, y1 + t0*dy, x1 + t1*dx, y1 + t1*dy};
        }
        m = moveNear(m, coords, f.coords);
        // Coordinates a PDF cannot hold are smaller ones, and the matrix larger
        double largest = 0.0;
        for (double value : coords) {
            largest = Math.max(largest, Math.abs(value));
        }
        if (largest > 32000.0) {    // In PDF/A-1 too
            double factor = largest/1000.0;
            for (int i = 0; i < coords.length; i++) {
                coords[i] /= factor;
            }
            for (int i = 0; i < f.coords.length; i++) {
                f.coords[i] /= factor;
            }
            m = SVGState.multiply(m, new double[] {factor, 0, 0, factor, 0, 0});
        }
        double pieces = (t1 - t0)*((double) (stops.size() + 1));
        if (t1 - t0 > MAX_GRADIENT_COPIES || !(pieces <= MAX_SHADING_PIECES)) {
            return paddedFill(state, context, operations, spent);
        }
        if (!same) {
            pieces = pieces*2.0;    // The mask, as many pieces again
        }
        if (spread != SPREAD_PAD && (double) spent[0] + pieces > MAX_IMAGE_COPYING) {
            return paddedFill(state, context, operations, spent);
        }
        if ((double) spent[0] + pieces > MAX_IMAGE_PIECES) {
            return null;
        }
        spent[0] += (int) pieces;
        f.spanCoords = coords;
        f.span = new double[] {t0, t1};
        f.shading = shadingDictionary(coords, t0, t1, false);
        if (!same) {
            f.mask = shadingDictionary(coords, t0, t1, true);
            f.alpha = 1.0;
        }
        f.matrix = m;
        f.gradient = this;
        return f;
    }

    // Returns the transform about its origin, "" for none, in the viewport.
    static double[] transformAbout(String origin, double[] transform, SVGState state, double[] viewport) {
        if (origin.isEmpty()) {
            return transform;
        }
        SVGState moved = state.copy();
        moved.viewport = viewport;
        moved.transform = transform;
        moved.origin = origin;
        return moved.transformed();
    }

    // Returns the matrix with the coordinates moved to where it moves less. One
    // that moves far, as that of a drawing program does, moves less from the
    // point that it takes to the corner of the image: PDF/A-1 has numbers up to
    // 32767.
    private static double[] moveNear(double[] m, double[]... coords) {
        double[] inverse = inverse(m);
        if (inverse == null || !(Math.max(Math.abs(m[4]), Math.abs(m[5])) > 1000.0)
                || !(Math.max(Math.abs(inverse[4]), Math.abs(inverse[5])) < 1e9)) {
            return m;
        }
        for (double[] points : coords) {
            int second = (points.length == 4) ? 2 : 3;
            for (int i : new int[] {0, second}) {
                points[i] -= inverse[4];
                points[i + 1] -= inverse[5];
            }
        }
        return new double[] {m[0], m[1], m[2], m[3], 0.0, 0.0};
    }

    // Returns the coordinate or the length of the geometry of the name, or the
    // given one, in the space of the gradient: a fraction of the bounding box,
    // or a length or a percentage of the whole in the user space.
    private double value(String name, String given, double whole) {
        String text = geometry.get(name);
        if (text == null) {
            text = given;
        }
        text = SVGState.trim(text);
        if (!userSpace) {
            return fraction(text, fraction(given, 0.0));
        }
        if (text.endsWith("%")) {
            return fraction(text, 0.0)*whole;
        }
        if (SVGReader.isInFontUnits(text)) {
            Double length = SVGState.length(text, whole, fontSize);
            if (length != null) {
                return length;
            }
        }
        Float length = SVGState.parseLength(text);
        if (length == null) {
            return fraction(given, 0.0)*whole;
        }
        return (double) length;
    }

    // Returns the fill of a gradient whose reflections or repeats would be too
    // many to draw: it is drawn padded instead.
    private Fill paddedFill(SVGState state, SVGState.Context context, List<PathOp> operations, int[] spent) {
        SVGGradient padded = clone();
        padded.spread = SPREAD_PAD;
        return padded.fill(state, context, operations, 0.0, spent);
    }

    // Returns the entries of the shading of the gradient, of the coordinates
    // and the values t0 to t1 of its function: the stops from 0 to 1, and,
    // past them, their copies for a gradient that reflects or repeats, each
    // copy a value of t long. The shading is of the stops' colors, or, opacity,
    // of their opacities, in gray. Its tokens are separated by spaces, as the
    // resources of a page that was read are read.
    String shadingDictionary(double[] coords, double t0, double t1, boolean opacity) {
        List<Piece> pieces = new ArrayList<Piece>();
        for (double k = t0; k < t1; k++) {
            if (spread == SPREAD_PAD && k != 0.0) {
                Stop stop = stops.get((k > 0.0) ? stops.size() - 1 : 0);
                pieces.add(new Piece(k, k + 1.0, stop, stop));
                continue;
            }
            boolean reflected = spread == SPREAD_REFLECT && ((long) Math.abs(k)) % 2 == 1;
            // The stops, from 0 to 1, the first color before the first stop and the
            // last one after the last
            List<Stop> all = new ArrayList<Stop>(stops.size() + 2);
            if (stops.get(0).offset > 0.0) {
                all.add(new Stop(0.0, stops.get(0).color, stops.get(0).opacity));
            }
            all.addAll(stops);
            Stop last = stops.get(stops.size() - 1);
            if (last.offset < 1.0) {
                all.add(new Stop(1.0, last.color, last.opacity));
            }
            for (int i = 0; i + 1 < all.size(); i++) {
                Stop a = all.get(i);
                Stop b = all.get(i + 1);
                if (b.offset <= a.offset) {
                    continue;   // A hard edge: the next piece starts in the next color
                }
                if (reflected) {
                    pieces.add(new Piece(k + 1.0 - b.offset, k + 1.0 - a.offset, b, a));
                } else {
                    pieces.add(new Piece(k + a.offset, k + b.offset, a, b));
                }
            }
        }
        if (spread == SPREAD_REFLECT) {
            // The pieces of a reflected copy run backwards: in order of where they start
            int j;
            for (int i = 0; i < pieces.size(); i = j) {
                for (j = i + 1; j < pieces.size() && pieces.get(j).from < pieces.get(j - 1).from; j++) {
                }
                for (int a = i, b = j - 1; a < b; a++, b--) {
                    Piece swap = pieces.get(a);
                    pieces.set(a, pieces.get(b));
                    pieces.set(b, swap);
                }
            }
        }
        StringBuilder buf = new StringBuilder(256 + pieces.size()*96);
        if (coords.length == 4) {
            buf.append("/ShadingType 2 ");
        } else {
            buf.append("/ShadingType 3 ");
        }
        if (opacity) {
            buf.append("/ColorSpace /DeviceGray /Coords [ ");
        } else {
            buf.append("/ColorSpace /DeviceRGB /Coords [ ");
        }
        for (double v : coords) {
            number(buf, v);
        }
        buf.append("] /Domain [ ");
        number(buf, t0);
        number(buf, t1);
        buf.append("] /Function << /FunctionType 3 /Domain [ ");
        number(buf, t0);
        number(buf, t1);
        buf.append("] /Functions [ ");
        for (Piece p : pieces) {
            buf.append("<< /FunctionType 2 /Domain [ 0 1 ] /C0 ");
            value(buf, p.s0, opacity);
            buf.append("/C1 ");
            value(buf, p.s1, opacity);
            buf.append("/N 1 >> ");
        }
        buf.append("] /Bounds [ ");
        for (int i = 1; i < pieces.size(); i++) {
            number(buf, pieces.get(i).from);
        }
        buf.append("] /Encode [ ");
        for (int i = 0; i < pieces.size(); i++) {
            buf.append("0 1 ");
        }
        buf.append("] >> /Extend [ true true ]");
        return buf.toString();
    }

    // Appends a number of the shading, with five decimals, and a space.
    private static void number(StringBuilder buf, double v) {
        buf.append(new String(FastFloat.toPreciseByteArray((float) v), StandardCharsets.US_ASCII));
        buf.append(' ');
    }

    // Appends a value of the shading of the stop: its color, its red, green and
    // blue from 0 to 1, or, opacity, its opacity.
    private static void value(StringBuilder buf, Stop stop, boolean opacity) {
        buf.append("[ ");
        if (opacity) {
            number(buf, stop.opacity);
        } else {
            int c = stop.color;
            number(buf, ((double) ((c >> 16) & 0xFF)) / 255.0);
            number(buf, ((double) ((c >> 8) & 0xFF)) / 255.0);
            number(buf, ((double) (c & 0xFF)) / 255.0);
        }
        buf.append("] ");
    }

    // Returns the bounding box of the shape of the operations, x0, y0, x1 and
    // y1: of its points and of the farthest reach of its curves, not of their
    // control points; or null for none.
    static double[] bounds(List<PathOp> operations) {
        return bounds(operations, SVGState.IDENTITY);
    }

    // Returns the same of the shape taken by the matrix, its points in floats as
    // those of a path are.
    static double[] bounds(List<PathOp> operations, double[] m) {
        boolean moved = !SVGState.isIdentity(m);
        double[] box = {
            Double.POSITIVE_INFINITY, Double.POSITIVE_INFINITY,
            Double.NEGATIVE_INFINITY, Double.NEGATIVE_INFINITY};
        double px = 0.0;
        double py = 0.0;
        for (PathOp op : operations) {
            float toX = op.x;
            float toY = op.y;
            if (moved) {
                float[] to = SVGImage.transform(m, toX, toY);
                toX = to[0];
                toY = to[1];
            }
            if (op.cmd == 'M' || op.cmd == 'L') {
                add(box, (double) toX, (double) toY);
            } else if (op.cmd == 'C') {
                float[] p1 = {op.x1, op.y1};
                float[] p2 = {op.x2, op.y2};
                if (moved) {
                    p1 = SVGImage.transform(m, op.x1, op.y1);
                    p2 = SVGImage.transform(m, op.x2, op.y2);
                }
                double[] x = cubicReach(px, (double) p1[0], (double) p2[0], (double) toX);
                double[] y = cubicReach(py, (double) p1[1], (double) p2[1], (double) toY);
                add(box, x[0], y[0]);
                add(box, x[1], y[1]);
            } else {
                continue;
            }
            px = (double) toX;
            py = (double) toY;
        }
        return (box[0] <= box[2] && box[1] <= box[3]) ? box : null;
    }

    // Adds the point to the bounding box.
    private static void add(double[] box, double x, double y) {
        box[0] = SVGBox.least(box[0], x);
        box[1] = SVGBox.least(box[1], y);
        box[2] = SVGBox.most(box[2], x);
        box[3] = SVGBox.most(box[3], y);
    }

    // Returns the least and the greatest value of a cubic Bézier of the four
    // values, at its ends and where its derivative is zero.
    static double[] cubicReach(double p0, double p1, double p2, double p3) {
        double[] reach = {SVGBox.least(p0, p3), SVGBox.most(p0, p3)};
        // The derivative over 3: a t² + b t + c
        double a = -p0 + 3.0*p1 - 3.0*p2 + p3;
        double b = 2.0*p0 - 4.0*p1 + 2.0*p2;
        double c = p1 - p0;
        if (Math.abs(a) < 1e-12) {
            if (b != 0.0) {
                double t = -c / b;
                if (t > 0.0 && t < 1.0) {
                    reachAt(reach, t, p0, p1, p2, p3);
                }
            }
            return reach;
        }
        double d = b*b - (4.0*a)*c;
        if (d < 0.0) {
            return reach;
        }
        double s = Math.sqrt(d);
        for (double t : new double[] {(-b + s) / (2.0*a), (-b - s) / (2.0*a)}) {
            if (t > 0.0 && t < 1.0) {
                reachAt(reach, t, p0, p1, p2, p3);
            }
        }
        return reach;
    }

    // Widens the reach by the value of the cubic Bézier at t.
    private static void reachAt(double[] reach, double t, double p0, double p1, double p2, double p3) {
        double u = 1.0 - t;
        double v = (u*u)*(u*p0) + (3.0*u)*(u*(t*p1)) + (3.0*u)*(t*(t*p2)) + (t*t)*(t*p3);
        reach[0] = SVGBox.least(reach[0], v);
        reach[1] = SVGBox.most(reach[1], v);
    }

    // Returns the points of the operations, their control points too, moved
    // by the matrix: a hull of the shape, for how far a gradient goes.
    static List<double[]> corners(List<PathOp> operations, double reach, double[] m) {
        List<double[]> points = new ArrayList<double[]>(operations.size()*3);
        for (PathOp op : operations) {
            if (op.cmd == 'C') {
                addCorners(points, reach, m, op.x1, op.y1);
                addCorners(points, reach, m, op.x2, op.y2);
                addCorners(points, reach, m, op.x, op.y);
            } else if (op.cmd == 'M' || op.cmd == 'L') {
                addCorners(points, reach, m, op.x, op.y);
            }
        }
        return points;
    }

    // Adds the point moved by the matrix, or the corners of the square that
    // reaches as far around it.
    private static void addCorners(List<double[]> points, double reach, double[] m, float x, float y) {
        if (reach == 0.0) {
            points.add(moved(m, (double) x, (double) y));
            return;
        }
        points.add(moved(m, (double) x - reach, (double) y - reach));
        points.add(moved(m, (double) x + reach, (double) y - reach));
        points.add(moved(m, (double) x - reach, (double) y + reach));
        points.add(moved(m, (double) x + reach, (double) y + reach));
    }

    // Returns the point moved by the matrix.
    private static double[] moved(double[] m, double x, double y) {
        return new double[] {
            m[0]*x + m[2]*y + m[4],
            m[1]*x + m[3]*y + m[5]};
    }

    // Returns the inverse of a matrix, or null for one that flattens.
    static double[] inverse(double[] m) {
        double det = m[0]*m[3] - m[1]*m[2];
        if (det == 0.0) {
            return null;
        }
        double a = m[3]/det;
        double b = -m[1]/det;
        double c = -m[2]/det;
        double d = m[0]/det;
        return new double[] {a, b, c, d, -(a*m[4] + c*m[5]), -(b*m[4] + d*m[5])};
    }

    // Returns the length of the hypotenuse as Go's math.Hypot computes it, the
    // larger times the root of one and the square of the smaller over it, so
    // that the ports agree to the last bit; Java's Math.hypot rounds otherwise.
    static double hypot(double p, double q) {
        p = Math.abs(p);
        q = Math.abs(q);
        if (Double.isInfinite(p) || Double.isInfinite(q)) {
            return Double.POSITIVE_INFINITY;
        }
        if (Double.isNaN(p) || Double.isNaN(q)) {
            return Double.NaN;
        }
        if (p < q) {
            double swap = p;
            p = q;
            q = swap;
        }
        if (p == 0.0) {
            return 0.0;
        }
        q = q / p;
        return p * Math.sqrt(1.0 + q*q);
    }
}
