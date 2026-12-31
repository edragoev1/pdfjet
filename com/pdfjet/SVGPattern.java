/*
 * SVGPattern.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * A pattern as its element and the patterns its href names give it: the element
 * whose children are drawn, and where its tiles are.
 */
class SVGPattern {
    // The least width and height of a tile that is drawn, in points: a page of
    // smaller ones would have a viewer draw hundreds of millions.
    static final double MIN_TILE = 0.0999999999;     // Not 0.1, which the last bit of a sine would decide on

    private static final String[] ATTRIBUTES = {
        "x", "y", "width", "height", "patternUnits", "patternContentUnits",
        "preserveAspectRatio"};

    XMLNode node = null;
    boolean userSpace = false;      // patternUnits="userSpaceOnUse"
    private float fontSize = 0f;    // Of the pattern element, when its x, y, width or height is in its units
    boolean contentInBox = false;   // patternContentUnits="objectBoundingBox"
    double[] viewBox = null;        // Or null
    private String x;
    private String y;
    private String w;
    private String h;
    private double[] transform = SVGState.IDENTITY;
    private String origin = "";     // Its transform-origin, or ""
    private String aspect;

    // What a pattern draws in a tile, read once for all the shapes it fills at
    // about the same scale, and the matrix from its user space to that of the
    // paths, which only scales and moves.
    static final class Tile {
        final List<SVGPath> paths;
        double[] matrix;

        Tile(List<SVGPath> paths, double[] matrix) {
            this.paths = paths;
            this.matrix = matrix;
        }
    }

    // What the paths of a tile depend on.
    static final class TileKey {
        private final XMLNode node;
        private final double scale;
        private final double[] viewport;

        TileKey(XMLNode node, double scale, double[] viewport) {
            this.node = node;
            this.scale = scale;
            this.viewport = viewport;
        }

        @Override
        public boolean equals(Object other) {
            if (!(other instanceof TileKey)) {
                return false;
            }
            TileKey key = (TileKey) other;
            return node == key.node && scale == key.scale
                    && viewport[0] == key.viewport[0] && viewport[1] == key.viewport[1];
        }

        @Override
        public int hashCode() {
            // 0 and -0 are equal, so they have one hash
            return 31*(31*(31*System.identityHashCode(node) + Double.hashCode(scale))
                    + Double.hashCode(viewport[0] + 0.0)) + Double.hashCode(viewport[1] + 0.0);
        }
    }

    // What a shape is filled or stroked with by a pattern: the tile, where it is
    // in the user space of its content, its x, y, width and height, and the
    // matrix from that space to the image.
    static final class Fill implements Cloneable {
        final SVGPattern pattern;
        final double[] cell;
        double[] matrix;
        Tile tile = null;
        // The mean color of what a tile draws, and its alpha, once a filter needs it
        boolean averaged = false;
        boolean unread = false;     // There is a picture in it, whose colors are not read
        int mean = 0;
        double meanAlpha = 0.0;

        Fill(SVGPattern pattern, double[] cell, double[] matrix) {
            this.pattern = pattern;
            this.cell = cell;
            this.matrix = matrix;
        }

        // Returns a copy, of the same parts.
        @Override
        protected Fill clone() {
            try {
                return (Fill) super.clone();
            } catch (CloneNotSupportedException e) {
                throw new IllegalStateException(e);
            }
        }

        // Returns how much larger the content is in the image than in its user
        // space.
        double scale() {
            double[] m = matrix;
            return Math.sqrt(Math.abs(m[0]*m[3] - m[1]*m[2]));
        }
    }

    // Reads the patterns of the file, by their ids: each with the attributes it
    // does not have, and the children when it has none, of the patterns its href
    // names, up to ten of them, which may go round in a circle. A pattern of no
    // children is none, and is left out.
    static Map<String, SVGPattern> readPatterns(SVGReader r) {
        SVGGradient.Links links = new SVGGradient.Links(r.ids);
        Map<String, SVGPattern> patterns = new HashMap<String, SVGPattern>();
        Map<XMLNode, double[]> transforms = new HashMap<XMLNode, double[]>();
        Map<XMLNode, double[]> boxes = new HashMap<XMLNode, double[]>();
        for (Map.Entry<String, XMLNode> entry : r.ids.entrySet()) {
            XMLNode chain = entry.getValue();
            if (!chain.getLocalName().equals("pattern")) {
                continue;
            }
            SVGPattern p = new SVGPattern();
            Map<String, String> given = new HashMap<String, String>();
            boolean haveTransform = false;
            boolean haveBox = false;
            for (int i = 0; i < 10 && chain != null && chain.getLocalName().equals("pattern"); i++) {
                SVGGradient.Link link = links.of(chain);
                for (String name : ATTRIBUTES) {
                    String value = link.values.get(name);
                    if (value != null && !given.containsKey(name)) {
                        given.put(name, shortValue(value));
                    }
                }
                String transform = link.values.get("patternTransform");
                if (transform != null && !haveTransform) {
                    double[] read = transformOf(transforms, chain, transform);
                    haveTransform = read != null;
                    p.transform = haveTransform ? read : SVGState.IDENTITY;
                }
                String viewBox = link.values.get("viewBox");
                if (viewBox != null && !haveBox) {
                    if (!boxes.containsKey(chain)) {
                        double[] numbers = SVGState.parseNumbers(viewBox);
                        boxes.put(chain, (numbers != null && numbers.length == 4) ? numbers : null);
                    }
                    p.viewBox = boxes.get(chain);
                    haveBox = true;
                }
                if (p.node == null && !chain.getChildren().isEmpty()) {
                    p.node = chain;
                }
                chain = link.next;
            }
            if (p.node == null) {
                continue;
            }
            p.x = value(given, "x");
            p.y = value(given, "y");
            p.w = value(given, "width");
            p.h = value(given, "height");
            p.fontSize = r.fontSizeOf(entry.getValue(), p.x, p.y, p.w, p.h);
            p.userSpace = SVGState.trim(value(given, "patternUnits")).equals("userSpaceOnUse");
            p.contentInBox = SVGState.trim(value(given, "patternContentUnits")).equals("objectBoundingBox");
            p.aspect = value(given, "preserveAspectRatio");
            if (!SVGState.isIdentity(p.transform)) {
                p.origin = shortValue(r.property(entry.getValue(), "transform-origin"));
            }
            patterns.put(entry.getKey(), p);
        }
        return patterns;
    }

    // Returns the transform of a gradient or a pattern element, or null for none
    // or for one that is an error, which leaves it to the one it names, read once
    // however many of them take it by href: N of them that name one of N
    // transforms were N x N read, 20 s for 416 KB.
    static double[] transformOf(Map<XMLNode, double[]> read, XMLNode node, String value) {
        if (!read.containsKey(node)) {
            read.put(node, SVGState.trim(value).isEmpty() ? null : SVGState.parseTransform(value, null));
        }
        return read.get(node);
    }

    // Returns the value of an attribute that is a number or a word or two, or ""
    // for one that is too long to be, which is read for each shape. It is counted
    // in bytes of UTF-8, as the Go port counts it.
    static String shortValue(String value) {
        return (value.length() > 100 || Util.utf8(value).length > 100) ? "" : value;
    }

    private static String value(Map<String, String> given, String name) {
        String value = given.get(name);
        return (value == null) ? "" : value;
    }

    // Returns how the shape of the operations, in the user space of the matrix,
    // is filled with the pattern, without its tile, or null when it is not: for
    // tiles of no size, a shape of no width or height for tiles in its bounding
    // box, or a transform that flattens it.
    Fill fill(double[] matrix, double[] viewport, List<PathOp> operations) {
        double bx = 0.0;
        double by = 0.0;
        double bw = 0.0;
        double bh = 0.0;
        if (!userSpace || contentInBox && viewBox == null) {
            double[] b = SVGGradient.bounds(operations);
            if (b == null) {
                return null;
            }
            bx = b[0];
            by = b[1];
            bw = b[2] - b[0];
            bh = b[3] - b[1];
            if (!(bw > 0.0 && bh > 0.0)) {
                return null;
            }
        }
        double tileX;
        double tileY;
        double tileW;
        double tileH;
        if (userSpace) {
            tileX = SVGReader.viewportLength(x, viewport[0], 0.0, fontSize);
            tileY = SVGReader.viewportLength(y, viewport[1], 0.0, fontSize);
            tileW = SVGReader.viewportLength(w, viewport[0], 0.0, fontSize);
            tileH = SVGReader.viewportLength(h, viewport[1], 0.0, fontSize);
        } else {
            tileX = bx + SVGGradient.fraction(x, 0.0)*bw;
            tileY = by + SVGGradient.fraction(y, 0.0)*bh;
            tileW = SVGGradient.fraction(w, 0.0)*bw;
            tileH = SVGGradient.fraction(h, 0.0)*bh;
        }
        if (!(tileW > 0.0 && tileH > 0.0)) {
            return null;
        }
        // The content starts at the corner of the tile, whatever its x and y
        double[] m = SVGState.multiply(SVGState.multiply(matrix,
                SVGGradient.transformAbout(origin, transform, new SVGState(), viewport)),
                new double[] {1, 0, 0, 1, tileX, tileY});
        double[] cell = {0, 0, tileW, tileH};
        if (viewBox != null) {
            if (!(viewBox[2] > 0.0 && viewBox[3] > 0.0)) {
                return null;
            }
            double[] fit = SVGImage.fit(viewBox, tileW, tileH, aspect);
            double sx = fit[0];
            double sy = fit[1];
            double tx = fit[2];
            double ty = fit[3];
            m = SVGState.multiply(m, new double[] {sx, 0, 0, sy, tx - viewBox[0]*sx, ty - viewBox[1]*sy});
            cell = new double[] {viewBox[0] - tx/sx, viewBox[1] - ty/sy, tileW/sx, tileH/sy};
        } else if (contentInBox) {
            m = SVGState.multiply(m, new double[] {bw, 0, 0, bh, 0, 0});
            cell = new double[] {0, 0, tileW/bw, tileH/bh};
        }
        Fill f = new Fill(this, cell, m);
        double scale = f.scale();
        return (scale > 1e-9 && scale < 1e9) ? f : null;
    }
}   // End of SVGPattern.java
