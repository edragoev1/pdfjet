/*
 * SVGLight.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.Map;

/**
 * The light of an feDiffuseLighting or an feSpecularLighting, whose surface is the
 * alpha of its input.
 */
class SVGLight {
    private static final double RADIANS = 0.017453292519943295;

    private char kind;          // 'd' for a distant light, 'p' for a point and 's' for a spot
    private double[] at = {0.0, 0.0, 0.0};
    private double[] points = {0.0, 0.0, 0.0};
    private double azimuth = 0.0;
    private double elevation = 0.0;
    private double focus = 0.0;     // The specularExponent of an feSpotLight
    private double cone = -1.0;     // The cosine of its limitingConeAngle, or -1 for none
    private int color = 0xFFFFFF;
    private double surfaceScale;
    private double constant;        // The diffuseConstant or the specularConstant
    private double exponent;

    // Reads the lighting of a step, or returns null for one without a light.
    static SVGLight read(SVGReader r, XMLNode node) {
        Map<String, String> properties = r.properties(node, "lighting-color");
        SVGLight light = new SVGLight();
        light.surfaceScale = SVGFilter.number(node, "surfaceScale", 1.0);
        light.exponent = Math.max(1.0, Math.min(128.0, SVGFilter.number(node, "specularExponent", 1.0)));
        light.constant = SVGFilter.number(node, "specularConstant", 1.0);
        if (node.getLocalName().equals("feDiffuseLighting")) {
            light.constant = SVGFilter.number(node, "diffuseConstant", 1.0);
        }
        String value = properties.get("lighting-color");
        if (value != null && !value.isEmpty()) {
            Integer color = SVGState.parseColor(r.colorMap, r.colorOf(node, value), new float[] {1f});
            if (color != null && color >= 0) {
                light.color = color;
            }
        }
        for (XMLNode child : node.getChildren()) {
            light.at = new double[] {SVGFilter.number(child, "x", 0.0), SVGFilter.number(child, "y", 0.0),
                    SVGFilter.number(child, "z", 0.0)};
            switch (child.getLocalName()) {
            case "feDistantLight":
                light.kind = 'd';
                light.azimuth = SVGFilter.number(child, "azimuth", 0.0)*RADIANS;
                light.elevation = SVGFilter.number(child, "elevation", 0.0)*RADIANS;
                return light;
            case "fePointLight":
                light.kind = 'p';
                return light;
            case "feSpotLight":
                light.kind = 's';
                light.points = new double[] {SVGFilter.number(child, "pointsAtX", 0.0),
                        SVGFilter.number(child, "pointsAtY", 0.0), SVGFilter.number(child, "pointsAtZ", 0.0)};
                light.focus = SVGFilter.number(child, "specularExponent", 1.0);
                double angle = SVGFilter.number(child, "limitingConeAngle", Double.NaN);
                if (!Double.isNaN(angle)) {
                    light.cone = Math.cos(Math.min(90.0, Math.abs(angle))*RADIANS);
                }
                return light;
            default:
                break;
            }
        }
        return null;
    }

    private static double[] unit(double... v) {
        double length = Math.sqrt(dot(v, v));
        if (!(length > 0.0)) {
            return v;
        }
        return new double[] {v[0]/length, v[1]/length, v[2]/length};
    }

    private static double dot(double[] a, double[] b) {
        return a[0]*b[0] + a[1]*b[1] + a[2]*b[2];
    }

    // Returns how the height of the surface changes at the pixel, across or down,
    // over a unit of the user space, or a pixel when that is more.
    private static double slope(SVGPixels pixels, char[] alpha, int x, int y, boolean across, int[] reach) {
        SVGRaster r = pixels.raster;
        int dx = across ? reach[0] : reach[1];
        int dy = across ? reach[1] : reach[0];
        int limit = across ? r.width : r.height;
        int size = across ? r.height : r.width;
        int at = across ? x : y;
        int other = across ? y : x;
        int from = Math.max(0, at - dx);
        int to = Math.min(limit - 1, at + dx);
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
            int a = across ? line*r.width + from : from*r.width + line;
            int b = across ? line*r.width + to : to*r.width + line;
            sum += weight*(double) (alpha[b] - alpha[a]);
            weights += weight;
        }
        double units = ((double) (to - from))/pixels.across[across ? 0 : 1];
        return 2.0*sum/SVGRaster.ONE/weights/units;
    }

    // Returns the point, of the space of the bounding box when the filter goes by
    // that.
    private static double[] placed(SVGPixels pixels, SVGFilter.Step step, double[] p) {
        if (!pixels.isInBox(step)) {
            return p;
        }
        SVGBox bounds = pixels.bounds;
        double w = bounds.x1 - bounds.x0;
        double h = bounds.y1 - bounds.y0;
        return new double[] {bounds.x0 + p[0]*w, bounds.y0 + p[1]*h, p[2]*Math.sqrt(Math.abs(w*h))};
    }

    // Draws the surface of the alpha in the light.
    void draw(SVGPixels pixels, char[][] out, char[] alpha, SVGFilter.Step step) {
        SVGRaster r = pixels.raster;
        if (!r.spend(60L*(r.width*r.height))) {
            return;
        }
        double[] at = placed(pixels, step, this.at);
        double[] points = placed(pixels, step, this.points);
        double[] channels = new double[3];
        for (int k = 0; k < 3; k++) {
            channels[k] = SVGRecolor.channel(color >> (16 - 8*k) & 0xFF, step.linear);
        }
        int[] reach = {
            Math.max(1, (int) Math.floor(Math.min(1e6, pixels.across[0]) + 0.5)),
            Math.max(1, (int) Math.floor(Math.min(1e6, pixels.across[1]) + 0.5))};
        double flat = Math.cos(elevation);
        double[] toLight = {Math.cos(azimuth)*flat, Math.sin(azimuth)*flat, Math.sin(elevation)};
        double[] spot = unit(points[0] - at[0], points[1] - at[1], points[2] - at[2]);
        boolean specular = step.name.equals("feSpecularLighting");
        for (int i = 0; i < alpha.length; i++) {
            int x = i % r.width;
            int y = i / r.width;
            double[] normal = unit(-surfaceScale*slope(pixels, alpha, x, y, true, reach),
                    -surfaceScale*slope(pixels, alpha, x, y, false, reach), 1.0);
            double strength = 1.0;
            if (kind != 'd') {
                double[] point = pixels.pointOf(x, y);
                double height = surfaceScale*((double) alpha[i])/SVGRaster.ONE;
                toLight = unit(at[0] - point[0], at[1] - point[1], at[2] - height);
                if (kind == 's') {
                    double along = -dot(toLight, spot);
                    strength = (along <= 0.0 || along < cone) ? 0.0 : Math.pow(along, focus);
                }
            }
            double amount;
            if (specular) {
                double[] half = unit(toLight[0], toLight[1], toLight[2] + 1.0);
                amount = constant*Math.pow(Math.max(0.0, dot(normal, half)), exponent);
            } else {
                amount = constant*dot(normal, toLight);
            }
            amount *= strength;
            int most = 0;
            for (int k = 0; k < 3; k++) {
                int value = SVGRaster.fixed(amount*channels[k]);
                out[k + 1][i] = (char) value;
                most = Math.max(most, value);
            }
            out[0][i] = (char) (specular ? most : SVGRaster.ONE);
        }
    }
}   // End of SVGLight.java
