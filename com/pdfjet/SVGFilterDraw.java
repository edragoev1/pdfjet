/*
 * SVGFilterDraw.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;

/**
 * Draws the elements of an SVG image that have a filter: what is blurred as a
 * picture, and the elements themselves, and shapes of them that are not blurred,
 * as they are without one.
 */
class SVGFilterDraw {
    // The most pixels of what one filter blurs: a larger one has larger pixels.
    private static final long MAX_PIXELS = 2000000;
    // A pixel is an eighth of the blur, in points, but not less than the first
    // nor more than the second: a blur is smooth, and needs no more.
    private static final double MIN_PIXEL = 0.2;
    private static final double MAX_PIXEL = 1.0;
    // The farthest that a filter blurs, or that what it blurs is outside the
    // image, in points.
    private static final double MAX_REACH = 2000.0;

    // A pixel of a filter that is drawn as pixels, in points.
    private static final double FILTER_PIXEL = 0.25;

    // The most pixels of channels that are kept at a time.
    private static final int MAX_LIVE_PIXELS = 64000000;

    // The work of a part of a filter that is drawn, for the forms and the masks
    // that are written for it.
    private static final int PART_COST = 8000;

    static final String TOO_MANY = "The shadows and the blurs of the SVG are too many to draw.";

    private final SVGImage image;

    SVGFilterDraw(SVGImage image) {
        this.image = image;
    }

    // The filter of an element, and the user space of the element, its matrix to
    // the space of the image and its viewport.
    static final class ElementFilter {
        final SVGFilter filter;
        double[] matrix;
        final double[] viewport;
        double width = 0.0;                     // Of its bounding box, once it is drawn
        double height = 0.0;
        final List<SVGPath> unpainted;          // What it does not paint, but is in its bounding box
        final List<SVGRecolor.Step> recolor;    // What the filters it is in do to the colors it draws

        ElementFilter(SVGFilter filter, double[] matrix, double[] viewport, List<SVGPath> unpainted) {
            this(filter, matrix, viewport, unpainted, SVGRecolor.NONE);
        }

        private ElementFilter(SVGFilter filter, double[] matrix, double[] viewport, List<SVGPath> unpainted,
                List<SVGRecolor.Step> recolor) {
            this.filter = filter;
            this.matrix = matrix;
            this.viewport = viewport;
            this.unpainted = unpainted;
            this.recolor = recolor;
        }

        // Returns the filter with the steps after those of the filters it is in.
        ElementFilter recolored(List<SVGRecolor.Step> steps) {
            return new ElementFilter(filter, matrix, viewport, unpainted, SVGRecolor.joined(recolor, steps));
        }
    }

    // What a layer of a filter draws: the element, or its shape in one color,
    // moved, or a picture of what is blurred.
    static final class Part {
        boolean graphic;
        SVGRecolor recolor = null;      // Of the element, or null for its own colors
        int color;
        double alpha = 1.0;
        double dx = 0.0;
        double dy = 0.0;
        int cut = 0;                    // Plane.IN or Plane.OUT, by the shape of the element, or 0
        List<PathOp> region = null;     // The box of the filter, when it cuts the element, or null
        SVGPicture picture = null;
        SVGRecolor flat = null;         // To the color, for PDF/A-1
        BlendMode blend = null;         // How it is mixed with the parts under it, or null

        Part(boolean graphic, int color) {
            this.graphic = graphic;
            this.color = color;
        }

        // Returns true for the element where it is.
        boolean isInPlace() {
            return graphic && dx == 0.0 && dy == 0.0;
        }

        // Returns true for the element as it is.
        boolean isPlain() {
            return isInPlace() && alpha == 1.0 && cut == 0 && region == null && blend == null;
        }

        // Returns the part with the cut, painted over what is under it.
        Part normal(int cut) {
            Part part = new Part(graphic, color);
            part.recolor = recolor;
            part.alpha = alpha;
            part.dx = dx;
            part.dy = dy;
            part.cut = cut;
            part.region = region;
            part.picture = picture;
            part.flat = flat;
            return part;
        }
    }

    // Returns the box of the paths taken by the matrix, with their strokes or
    // without.
    SVGBox extent(List<SVGPath> paths, double[] m, boolean strokes) {
        SVGBox box = SVGBox.NONE;
        for (SVGPath path : paths) {
            if (path.outside && !strokes) {
                continue;
            }
            if (path.group != null) {
                if (strokes && path.filter != null) {
                    box = box.with(filteredExtent(path, m));
                } else {
                    box = box.with(extent(path.group, m, strokes));
                }
                continue;
            }
            image.filterWork += 1 + path.operations.size();
            double width = 0.0;
            if (path.stroke != Color.transparent) {
                width = ((double) path.strokeWidth)/2.0;
                if (path.lineJoin == JoinStyle.MITER) {
                    width = width*Math.max(1.0, (double) path.miterLimit);
                }
            }
            List<PathOp> operations = path.operations;
            if (path.text != null) {
                operations = new ArrayList<PathOp>();
                width = 0.0;
                for (SVGText.Run run : path.text.runs) {
                    if (run.font == null || run.drawn().isEmpty() || !(run.fontSize > 0f)) {
                        continue;
                    }
                    float ascent = run.font.getAscent(run.fontSize);
                    for (float[] p : run.corners(ascent, run.font.getDescent(run.fontSize))) {
                        operations.add(new PathOp('L', p[0], p[1]));
                    }
                    if (run.stroke != Color.transparent) {
                        width = Math.max(width, ((double) run.strokeWidth)*SVGImage.MITER_LIMIT/2.0);
                    }
                }
                SVGImage.transform(path.text.matrix, operations);
                width = width*SVGCurve.distance(path.text.matrix[0], path.text.matrix[1]);
            }
            double[] b = SVGGradient.bounds(operations, m);
            if (b != null) {
                SVGBox own = new SVGBox(b[0], b[1], b[2], b[3]);
                if (strokes && width > 0.0) {
                    own = own.wider(width*SVGCurve.distance(m[0], m[2]), width*SVGCurve.distance(m[1], m[3]));
                }
                box = box.with(own);
            }
        }
        return box;
    }

    // Returns the box, taken by the matrix, of what the filter of the path draws.
    private SVGBox filteredExtent(SVGPath path, double[] m) {
        ElementFilter element = path.filter;
        if (image.filterExtents == null) {
            image.filterExtents = new IdentityHashMap<ElementFilter, SVGBox>();
        }
        SVGBox region = image.filterExtents.get(element);
        if (region == null) {       // Once, as filters can be in filters
            region = drawnRegion(path);
            image.filterExtents.put(element, region);
        }
        return region.isEmpty() ? SVGBox.NONE : region.around(SVGState.multiply(m, element.matrix));
    }

    // Returns the box of what the filter of the path draws, in the user space of
    // the element.
    private SVGBox drawnRegion(SVGPath path) {
        ElementFilter element = path.filter;
        SVGFilter filter = element.filter;
        double[] inverse = SVGRaster.finiteInverse(element.matrix);
        if (inverse == null || filter.steps.isEmpty()) {
            return SVGBox.NONE;
        }
        SVGBox bounds = extent(path.group, inverse, false).with(extent(element.unpainted, inverse, false));
        if (bounds.x0 > bounds.x1) {
            if (!filter.userSpace) {
                return SVGBox.NONE;
            }
            bounds = new SVGBox(0.0, 0.0, 0.0, 0.0);
        }
        SVGBox region = filter.regionOf(element, bounds);
        if (region == null) {
            return SVGBox.NONE;
        }
        return filter.unbounded ? filter.listBox(element, bounds, extent(path.group, inverse, true)) : region;
    }

    // Returns true when there is a text in the paths.
    private static boolean hasText(List<SVGPath> paths) {
        for (SVGPath path : paths) {
            if (path.text != null || path.group != null && hasText(path.group)) {
                return true;
            }
        }
        return false;
    }

    // Returns how many groups are in one another in the paths, each of which has
    // pixels of its own as it is drawn.
    static int nesting(List<SVGPath> paths) {
        int deepest = 0;
        for (SVGPath path : paths) {
            if (path.group != null) {
                int mask = (path.mask == null) ? 0 : nesting(path.mask);
                deepest = Math.max(deepest, 1 + Math.max(nesting(path.group), mask));
            }
        }
        return deepest;
    }

    // Returns true when nothing of what the paths draw is see-through.
    private static boolean areOpaque(List<SVGPath> paths) {
        for (SVGPath path : paths) {
            if (path.group != null) {
                if (path.filter != null || path.mask != null || path.opacity < 1f || !areOpaque(path.group)) {
                    return false;
                }
            } else if (path.text != null) {
                for (SVGText.Run run : path.text.runs) {
                    if (run.fill != Color.transparent && (run.fillAlpha < 1f || run.fillPattern != null)
                            || run.stroke != Color.transparent && (run.strokeAlpha < 1f || run.strokePattern != null)) {
                        return false;
                    }
                    for (SVGGradient gradient : new SVGGradient[] {run.fillGradient, run.strokeGradient}) {
                        if (gradient == null) {
                            continue;
                        }
                        for (SVGGradient.Stop stop : gradient.stops) {
                            if (stop.opacity < 1.0) {
                                return false;
                            }
                        }
                    }
                }
            } else if (path.picture != null) {
                ImageData data = path.picture.data;
                if (path.fillAlpha < 1f || data.alpha != null || data.colorKeyMask != null) {
                    return false;
                }
            } else if (path.fill != Color.transparent && (path.fillAlpha < 1f || path.pattern != null
                            || path.gradient != null && path.gradient.mask != null)
                    || path.stroke != Color.transparent && (path.strokeAlpha < 1f || path.strokePattern != null
                            || path.strokeGradient != null && path.strokeGradient.mask != null)) {
                return false;
            }
        }
        return true;
    }

    // Returns true when all that the paths draw is in one color, found[0], which
    // is the color so far, or Color.transparent.
    private static boolean areOneColor(List<SVGPath> paths, int[] found) {
        for (SVGPath path : paths) {
            boolean ok = true;
            if (path.filter != null) {
                ok = false;
            } else if (path.group != null) {
                ok = areOneColor(path.group, found);
            } else if (path.text != null) {
                for (SVGText.Run run : path.text.runs) {
                    ok = ok && isSame(run.fill, run.fillGradient == null && run.fillPattern == null, found)
                            && isSame(run.stroke, run.strokeGradient == null && run.strokePattern == null, found);
                }
            } else if (path.picture != null) {
                ok = false;
            } else {
                ok = isSame(path.fill, path.gradient == null && path.pattern == null, found)
                        && isSame(path.stroke, path.strokeGradient == null && path.strokePattern == null, found);
            }
            if (!ok) {
                return false;
            }
        }
        return true;
    }

    // only: it is painted in the color alone.
    private static boolean isSame(int color, boolean only, int[] found) {
        if (color == Color.transparent) {
            return true;
        }
        if (!only || found[0] != Color.transparent && found[0] != color) {
            return false;
        }
        found[0] = color;
        return true;
    }

    // The boxes of the planes that a layer is made of, each found once however
    // many are made of it.
    private static final class Extents {
        final SVGBox source;
        final SVGBox region;
        final double across;    // The points in a unit
        final double down;
        final Map<SVGFilter.Plane, SVGBox> boxes = new IdentityHashMap<SVGFilter.Plane, SVGBox>();
        SVGBox all = SVGBox.NONE;                   // Around all of them
        double least = Double.POSITIVE_INFINITY;    // The smallest blur, in points

        Extents(SVGBox source, SVGBox region, double across, double down) {
            this.source = source;
            this.region = region;
            this.across = across;
            this.down = down;
        }

        // Returns the box of what is drawn in the plane.
        SVGBox of(SVGFilter.Plane plane) {
            SVGBox box = boxes.get(plane);
            if (box != null) {
                return box;
            }
            box = (plane.a != null) ? of(plane.a) : null;
            SVGBox other = (plane.b != null) ? of(plane.b) : null;
            switch (plane.kind) {
            case SVGFilter.Plane.SOURCE:
                box = source;
                break;
            case SVGFilter.Plane.FLOOD:
                box = region;
                break;
            case SVGFilter.Plane.OFFSET:
                box = box.moved(plane.x, plane.y);
                break;
            case SVGFilter.Plane.BLUR:
                box = box.wider(3.0*plane.x, 3.0*plane.y);
                for (double deviation : new double[] {plane.x*across, plane.y*down}) {
                    if (deviation > 0.0) {
                        least = Math.min(least, deviation);
                    }
                }
                break;
            case SVGFilter.Plane.SPREAD:
                if (plane.k[0] == 0.0) {
                    box = box.wider(plane.x, plane.y);
                }
                break;
            case SVGFilter.Plane.SCALE:
                if (plane.k[1] > 0.0) {
                    box = region;
                }
                break;
            case SVGFilter.Plane.IN:
                box = box.within(other);
                break;
            case SVGFilter.Plane.ARITHMETIC:
                box = (plane.k[3] > 0.0) ? region : box.with(other);
                break;
            default:
                break;
            }
            if (!box.isEmpty()) {
                all = all.with(box);
            }
            boxes.put(plane, box);
            return box;
        }
    }

    // Returns what the filter of the path draws, or null to draw the element as
    // it is.
    private List<Part> parts(SVGPath path) {
        ElementFilter element = path.filter;
        double[] inverse = SVGRaster.finiteInverse(element.matrix);
        if (inverse == null) {
            return null;
        }
        SVGFilter filter = element.filter;
        List<Part> parts = new ArrayList<Part>();
        if (filter.steps.isEmpty()) {
            return parts;   // A filter of nothing draws nothing
        }
        SVGBox bounds = extent(path.group, inverse, false).with(extent(element.unpainted, inverse, false));
        if (bounds.x0 > bounds.x1) {
            if (!filter.userSpace) {
                return parts;   // Nothing is drawn
            }
            bounds = new SVGBox(0.0, 0.0, 0.0, 0.0);
        }
        double width = bounds.x1 - bounds.x0;
        double height = bounds.y1 - bounds.y0;
        element.width = width;
        element.height = height;
        SVGBox source = extent(path.group, inverse, true);
        SVGBox visible = new SVGBox(-MAX_REACH, -MAX_REACH, 14400.0, 14400.0);
        if (!image.inTile && image.w > 0f && image.h > 0f) {
            visible = new SVGBox(0.0, 0.0, (double) image.w, (double) image.h).wider(MAX_REACH, MAX_REACH);
        }
        SVGBox whole = filter.regionOf(element, bounds);
        if (whole == null) {
            return parts;   // One of no size draws nothing
        }
        SVGBox region = whole.within(visible.around(inverse));
        boolean opaque = areOpaque(path.group);
        SVGFilter.Drawn drawn = filter.layers(width, height, opaque);
        // A text stays one, though its shadow is then mixed with it in sRGB
        if ((!drawn.exact || drawn.mixes && !hasText(path.group)) && !image.noPixels) {
            boolean[] unread = {false};
            Part part = pixelLayer(path, source, bounds, region, whole, unread);
            if (!unread[0]) {
                if (part != null) {
                    parts.add(part);
                }
                return parts;
            }
        }
        if (!drawn.ok) {
            return null;
        }
        List<SVGFilter.Layer> layers = drawn.layers;
        double[] m = element.matrix;
        double across = SVGCurve.distance(m[0], m[1]);      // Points in a unit
        double down = SVGCurve.distance(m[2], m[3]);
        boolean covered = false;    // By the element itself, drawn after the layer
        for (int i = layers.size() - 1; i >= 0; i--) {
            SVGFilter.Layer layer = layers.get(i);
            Part part = new Part(layer.graphic, layer.color);
            part.blend = layer.blend;
            if (layer.graphic) {
                part.recolor = image.recoloring(SVGRecolor.joined(layer.recolor, element.recolor));
            } else {
                part.color = SVGRecolor.recolored(element.recolor, layer.color);
            }
            SVGFilter.Plane plane = layer.plane;
            if (plane.kind == SVGFilter.Plane.IN || plane.kind == SVGFilter.Plane.OUT) {
                double[] by = plane.b.sharp(opaque);
                if (by != null && by[0] == 0.0 && by[1] == 0.0 && by[2] == 1.0) {
                    part.cut = plane.kind;
                    plane = plane.a;
                    if (part.cut == SVGFilter.Plane.OUT && covered && opaque) {
                        part.cut = 0;
                    }
                }
            }
            double[] sharp = plane.sharp(opaque);
            if (sharp == null) {
                boolean[] spent = {false};
                boolean made = blurLayer(path, layer, plane, source, region, part, spent);
                if (spent[0]) {
                    return new ArrayList<Part>();
                }
                if (made) {
                    parts.add(part);
                }
                continue;
            }
            double dx = sharp[0];
            double dy = sharp[1];
            if (sharp[2] == 0.0) {
                continue;
            }
            part.alpha = sharp[2];
            part.dx = m[0]*dx + m[2]*dy;
            part.dy = m[1]*dx + m[3]*dy;
            SVGBox moved = source.moved(dx, dy);
            SVGBox inside = region.wider(0.01/across, 0.01/down);
            if (moved.x0 < inside.x0 || moved.y0 < inside.y0 || moved.x1 > inside.x1 || moved.y1 > inside.y1) {
                part.region = region.operations(m);
            }
            if (image.noPixels && !part.graphic) {
                double[] matrix = new double[20];
                matrix[4] = ((double) (part.color >> 16 & 0xFF))/255.0;
                matrix[9] = ((double) (part.color >> 8 & 0xFF))/255.0;
                matrix[14] = ((double) (part.color & 0xFF))/255.0;
                matrix[18] = 1.0;
                part.flat = image.recoloring(Collections.singletonList(SVGRecolor.Step.of(matrix, null, false)));
            }
            covered = covered || part.graphic && dx == 0.0 && dy == 0.0 && part.alpha == 1.0 && part.cut == 0
                    && part.blend == null;
            parts.add(part);
        }
        Collections.reverse(parts);
        if (!parts.isEmpty()) {
            parts.get(0).blend = null;  // There is nothing under it
        }
        return parts;
    }

    // Draws all of the filter as a picture, for one whose layers are not what it is,
    // and returns null for one that draws nothing. unread is set when it cannot, as
    // with a JPEG, which is not decoded.
    private Part pixelLayer(SVGPath path, SVGBox source, SVGBox bounds, SVGBox region, SVGBox whole,
            boolean[] unread) {
        ElementFilter element = path.filter;
        SVGFilter filter = element.filter;
        double[] m = element.matrix;
        double across = SVGCurve.distance(m[0], m[1]);
        double down = SVGCurve.distance(m[2], m[3]);
        SVGBox box = region.within(filter.drawnBox(element, bounds, source, 1.0/across, 1.0/down));
        // The part of the element outside the region that a step moves or blurs into it
        double[] reach = filter.sourceReach(bounds.x1 - bounds.x0, bounds.y1 - bounds.y0);
        if (reach[0] > 0.0 || reach[1] > 0.0) {
            SVGBox around = box.wider(reach[0] + 1.0/across, reach[1] + 1.0/down).within(source);
            if (!box.isEmpty() && !around.isEmpty()) {
                box = box.with(around);
            }
        }
        if (!image.inTile && image.w > 0f && image.h > 0f) {
            // What is farther out of the image than it is large is not seen
            SVGBox shown = new SVGBox(0.0, 0.0, (double) image.w, (double) image.h);
            box = box.within(shown.wider(shown.x1, shown.y1).around(SVGRaster.inverseOf(m)));
        }
        if (box.isEmpty()) {
            return null;
        }
        int planes = 4*(3 + filter.steps.size() + nesting(path.group));
        SVGRaster raster = rasterOf(path, box, FILTER_PIXEL, 64L*planes + filter.cost(), planes);
        if (raster == null) {
            unread[0] = true;
            return null;
        }
        char[][] plane = new SVGPixels(raster, element, path.group, bounds, filter.unbounded ? box : whole).draw();
        if (raster.spent) {
            return null;
        }
        if (raster.unread) {
            unread[0] = true;
            return null;
        }
        ImageData data = (plane == null) ? null : raster.picture(plane, Color.black);
        if (data == null) {
            return null;
        }
        Part part = new Part(false, 0);
        part.picture = pictureOf(raster, data, m, box);
        return part;
    }

    // Returns the pixels of the raster as a picture in the box.
    private static SVGPicture pictureOf(SVGRaster raster, ImageData data, double[] m, SVGBox box) {
        return new SVGPicture(data, SVGState.multiply(m, new double[] {
                ((double) raster.width)/raster.unit[0], 0, 0, ((double) raster.height)/raster.unit[1],
                box.x0, box.y0}));
    }

    // Returns a raster for the box, in the user space of the filter of the path, or
    // null for one of no size. The pixel is in points, and larger once there is much
    // to draw, of a cost for each pixel, or many channels are kept, so that an image
    // of many is drawn still.
    SVGRaster rasterOf(SVGPath path, SVGBox box, double pixel, long cost, int channels) {
        double[] m = path.filter.matrix;
        double across = SVGCurve.distance(m[0], m[1]);
        double down = SVGCurve.distance(m[2], m[3]);
        double w = (box.x1 - box.x0)*across;
        double h = (box.y1 - box.y0)*down;
        long left = SVGRaster.MAX_WORK/10*9 - image.filterWork;
        double most = (double) Math.max(1024, Math.min(Math.min(MAX_PIXELS, left/cost),
                (long) (MAX_LIVE_PIXELS/Math.max(1, channels))));
        pixel = Math.max(pixel, Math.sqrt(w*h/most));
        pixel = Math.max(pixel, Math.max(w, h)/most);
        double[] inverse = SVGRaster.finiteInverse(m);
        if (inverse == null || !(w > 0.0 && h > 0.0) || Double.isInfinite(pixel)) {
            return null;
        }
        double[] unit = {across/pixel, down/pixel};
        double[] toPixels = SVGState.multiply(
                new double[] {unit[0], 0, 0, unit[1], -box.x0*unit[0], -box.y0*unit[1]}, inverse);
        return new SVGRaster(image, (int) Math.ceil(w/pixel), (int) Math.ceil(h/pixel), toPixels,
                1.0/pixel, unit, (path.clips == null) ? 0 : path.clips.size());
    }

    // Draws a layer that needs a picture, as the part, and returns false for one
    // that draws nothing. spent is set for an image with more to draw than
    // SVGRaster.MAX_WORK.
    private boolean blurLayer(SVGPath path, SVGFilter.Layer layer, SVGFilter.Plane plane, SVGBox source,
            SVGBox region, Part part, boolean[] spent) {
        double[] m = path.filter.matrix;
        double across = SVGCurve.distance(m[0], m[1]);
        double down = SVGCurve.distance(m[2], m[3]);
        Extents extents = new Extents(source, region, across, down);
        SVGBox seen = extents.of(plane).within(region);
        image.filterWork += 64*extents.boxes.size();    // Though nothing may be drawn
        if (seen.isEmpty()) {
            return false;
        }
        SVGBox box = extents.all.within(region);
        if (!region.contains(source)) {
            // What is outside the region and is blurred or moved into it is drawn too
            double[] reach = path.filter.filter.sourceReach(path.filter.width, path.filter.height);
            if (reach[0] > 0.0 || reach[1] > 0.0) {
                box = extents.all.within(region.wider(reach[0] + 1.0/across, reach[1] + 1.0/down));
                part.region = region.operations(m);
            }
        }
        if (box.isEmpty()) {
            return false;
        }
        double pixel = extents.least / 8.0;
        if (Double.isInfinite(pixel)) {
            pixel = 0.25;   // It is not blurred, but grown or put together
        }
        pixel = Math.max(MIN_PIXEL, Math.min(MAX_PIXEL, pixel));
        boolean colored = layer.graphic;
        List<SVGPath> paths = SVGRecolor.paths(part.recolor, path.group);
        if (colored) {
            int[] one = {Color.transparent};
            if (areOneColor(paths, one)) {
                part.color = one[0];
                colored = false;
            }
        }
        // Coarser once there is much of it, so that an image of many is drawn still
        long cost = 64*extents.boxes.size();
        if (colored) {
            cost *= 4;
        }
        int channels = extents.boxes.size() + 2 + nesting(path.group);
        if (colored) {
            channels *= 4;
        }
        SVGRaster raster = rasterOf(path, box, pixel, cost, channels);
        if (raster == null) {
            return false;
        }
        char[][] drawn = raster.drawnPlane(plane, paths, colored);
        if (raster.spent) {
            spent[0] = true;
            return false;
        }
        if (raster.unread) {
            // A picture blurred in its own colors is drawn as it is
            part.graphic = true;
            part.region = region.operations(m);
            return true;
        }
        ImageData data = raster.picture(drawn, part.color);
        if (data == null) {
            return false;
        }
        if (data.palette != null) {
            // One for all that are the same, as those of the pins of a map
            String key = data.pixelWidth + " " + data.pixelHeight + " " + part.color + " "
                    + new String(data.alpha, StandardCharsets.ISO_8859_1);
            ImageData made = image.filterPictures.get(key);
            if (made != null) {
                data = made;
            } else {
                image.filterPictures.put(key, data);
            }
        }
        part.graphic = false;
        part.picture = pictureOf(raster, data, m, box);
        return true;
    }

    // Fails the PDF for filters that are too much to draw. What was made since they
    // were is not kept for another PDF.
    private void fail(Page page) {
        image.forgetFilters();
        image.filtered = new IdentityHashMap<SVGPath, List<Part>>();
        image.filterPictures = new HashMap<String, ImageData>();
        page.pdf.fail(new IllegalStateException(TOO_MANY));
    }

    // Draws what a filter draws in PDF/A-1, which has no transparency: the element,
    // or else what is as sharp and as opaque as it, or else the element without its
    // filter.
    private void drawOpaque(SVGPath path, List<Part> parts, Page page) {
        for (Part part : parts) {
            if (part.isInPlace()) {
                image.drawPaths(SVGRecolor.paths(part.recolor, path.group), page);
                return;
            }
        }
        boolean drawn = parts.isEmpty();
        for (Part part : parts) {
            float[] matrix = {1f, 0f, 0f, 1f, (float) part.dx, (float) -part.dy};
            if (part.picture != null || part.alpha < 0.999 || part.cut != 0 || !FastFloat.isWritable(matrix[4])
                    || !FastFloat.isWritable(matrix[5]) || !image.clipsAreWritable(path.clips, page)) {
                continue;
            }
            drawn = true;
            page.saveGraphicsState();
            image.clip(path.clips, page);
            page.append(Page.matrixOf(matrix));
            page.append(" cm\n");
            int outer = image.outerClips;
            image.outerClips = (path.clips == null) ? 0 : path.clips.size();
            image.drawPaths(SVGRecolor.paths(part.graphic ? part.recolor : part.flat, path.group), page);
            image.outerClips = outer;
            page.restoreGraphicsState();
        }
        if (!drawn) {
            image.drawPaths(SVGRecolor.paths(image.recoloring(path.filter.recolor), path.group), page);
        }
    }

    // Draws an element with a filter: its layers, from the bottom. What is blurred
    // is drawn once however many pages have the image.
    void draw(SVGPath path, Page page) {
        if (image.filterWork > SVGRaster.MAX_WORK) {
            return;     // It failed: what is left is not worked through
        }
        List<Part> parts = image.filtered.get(path);
        if (parts == null) {
            parts = parts(path);
            if (image.filterWork > SVGRaster.MAX_WORK) {
                fail(page);
                return;
            }
            if (parts == null) {
                Part whole = new Part(true, 0);
                whole.recolor = image.recoloring(path.filter.recolor);
                parts = Collections.singletonList(whole);
            }
            for (Part part : parts) {
                if (part.graphic) {
                    SVGRecolor.paths(part.recolor, path.group);     // Counted, and made once for all pages
                } else if (part.flat != null) {
                    SVGRecolor.paths(part.flat, path.group);
                }
                image.filterWork += PART_COST + 20*SVGReader.clipOperations(path.clips);
            }
            if (image.filterWork > SVGRaster.MAX_WORK) {
                fail(page);
                return;
            }
            image.filtered.put(path, parts);
        }
        if (page.pdf.isPDFA1()) {
            drawOpaque(path, parts, page);
            return;
        }
        int uses = 0;
        boolean own = false;    // The element is drawn in its own colors, or its shape is
        Part plain = null;
        double dx = 0.0;
        double dy = 0.0;
        for (Part part : parts) {
            if (part.picture == null) {
                uses++;
                own = own || !part.graphic || part.recolor == null;
            }
            if (part.cut != 0) {
                uses++;
                own = true;
            }
            if (plain == null && part.isPlain()) {
                plain = part;
            }
            dx = Math.max(dx, Math.abs(part.dx));
            dy = Math.max(dy, Math.abs(part.dy));
        }
        if (uses == 1 && plain != null && !path.isolated) {
            uses = 0;   // Drawn as it is, with no form
        }
        // The element is drawn once, in a form for all parts, as each filter in it
        // would double what is drawn otherwise, and once in each of its new colors
        Map<SVGRecolor, PageForm> forms = new IdentityHashMap<SVGRecolor, PageForm>();
        float[] box = image.formBox(page);
        float[] wider = {(float) Math.ceil(dx), (float) Math.ceil(dy)};
        if (uses > 0) {
            // As far as what is moved into the image is outside it
            if (!widen(box, wider[0], wider[1])) {
                if (plain != null) {    // A shadow too far away to be written
                    image.drawPaths(SVGRecolor.paths(plain.recolor, path.group), page);
                }
                return;
            }
            if (own) {
                form(forms, path, null, box, wider, page);
            }
        }
        for (Part part : parts) {
            if (!part.isPlain()) {
                PageForm shape = forms.get(null);
                PageForm group = shape;
                if (part.graphic && part.recolor != null) {
                    group = form(forms, path, part.recolor, box, wider, page);
                }
                draw(path, part, group, shape, box, page);
            } else if (uses > 0) {
                PageForm form = form(forms, path, part.recolor, box, wider, page);
                boolean clipped = path.clips != null && path.clips.size() > image.outerClips
                        && image.clipsAreWritable(path.clips, page);
                if (clipped) {
                    page.saveGraphicsState();
                    image.clip(path.clips, page);
                }
                page.drawForm(form);
                if (clipped) {
                    page.restoreGraphicsState();
                }
            } else {
                image.drawPaths(SVGRecolor.paths(part.recolor, path.group), page);
            }
        }
    }

    // Returns the form of the element in the colors, made once, or in its own for
    // null: without the clip paths of the element, which stay where they are when it
    // is moved, and with what is moved into the image from that far outside it.
    private PageForm form(Map<SVGRecolor, PageForm> forms, SVGPath path, SVGRecolor recolor, float[] box,
            float[] moved, Page page) {
        PageForm form = forms.get(recolor);
        if (form == null) {
            int clips = image.outerClips;
            float[] reach = image.reach;
            image.outerClips = (path.clips == null) ? 0 : path.clips.size();
            image.reach = new float[] {reach[0] + moved[0], reach[1] + moved[1]};
            page.beginForm();
            image.drawPaths(SVGRecolor.paths(recolor, path.group), page);
            form = page.endForm(box, SVGBlend.groupSpace(path.isolated));
            forms.put(recolor, form);
            image.outerClips = clips;
            image.reach = reach;
        }
        return form;
    }

    // Makes the box that much wider on each side, and returns false for one that
    // a PDF cannot hold, as null is.
    private static boolean widen(float[] box, float x, float y) {
        if (box == null) {
            return false;
        }
        box[0] -= x;
        box[1] -= y;
        box[2] += x;
        box[3] += y;
        for (float v : box) {
            if (!FastFloat.isWritable(v)) {
                return false;
            }
        }
        return true;
    }

    // Draws a part of a filter that is not the element as it is. The group is the
    // form of the element, in the colors of the part, the shape the form that cuts
    // it, and the box that of the forms.
    private void draw(SVGPath path, Part part, PageForm group, PageForm shape, float[] box, Page page) {
        if (!image.clipsAreWritable(path.clips, page)
                || part.region != null && !image.areWritable(part.region, page)) {
            return;
        }
        if (part.blend != null) {
            page.saveGraphicsState();
            page.setGraphicsState(new GraphicsState().setBlendMode(part.blend));
            draw(path, part.normal(part.cut), group, shape, box, page);
            page.restoreGraphicsState();
            return;
        }
        if (part.cut != 0) {
            page.beginForm();
            draw(path, part.normal(0), group, shape, box, page);
            PageForm form = page.endForm(box, "/DeviceRGB");
            boolean inside = part.cut == SVGFilter.Plane.IN;
            if (!inside) {      // White, but for the shape in black, whose luminosity it is
                page.beginForm();
                page.setBrushColor(Color.white);
                fillBox(page, box);
                page.setFormMask(shape, true);
                page.setBrushColor(Color.black);
                fillBox(page, box);
                shape = page.endForm(box, "/DeviceRGB");
            }
            page.saveGraphicsState();
            page.setFormMask(shape, inside);
            page.drawForm(form);
            page.restoreGraphicsState();
            return;
        }
        if (part.picture != null) {
            SVGPath drawn = new SVGPath();
            drawn.operations = new SVGBox(0.0, 0.0, 1.0, 1.0).operations(part.picture.matrix);
            drawn.fillAlpha = 1f;
            drawn.clips = path.clips;
            if (part.region != null) {
                SVGPath region = new SVGPath();
                region.operations = part.region;
                drawn.clips = (path.clips == null) ? new ArrayList<SVGPath>() : new ArrayList<SVGPath>(path.clips);
                drawn.clips.add(region);
            }
            drawn.picture = part.picture;
            image.drawPicture(drawn, page);
            return;
        }
        float[] matrix = {1f, 0f, 0f, 1f, (float) part.dx, (float) -part.dy};
        for (float v : matrix) {
            if (!FastFloat.isWritable(v)) {
                return;
            }
        }
        page.saveGraphicsState();
        image.clip(path.clips, page);
        if (part.region != null) {
            image.appendPath(page, part.region, true);
            page.clipPath();
        }
        if (part.dx != 0.0 || part.dy != 0.0) {
            page.append(Page.matrixOf(matrix));
            page.append(" cm\n");
        }
        if (part.alpha < 1.0) {
            GraphicsState gs = new GraphicsState();
            gs.setAlphaNonStroking((float) part.alpha);
            gs.setAlphaStroking((float) part.alpha);
            page.setGraphicsState(gs);
        }
        if (part.graphic) {
            page.drawForm(group);
        } else {
            page.setFormMask(group, true);
            page.setBrushColor(part.color);
            fillBox(page, box);
        }
        page.restoreGraphicsState();
    }

    // Fills the box, in the coordinates of the page.
    static void fillBox(Page page, float[] box) {
        StringBuilder buf = new StringBuilder(64);
        Page.appendNumbers(buf, new float[] {box[0], box[1], box[2] - box[0], box[3] - box[1]}, 0);
        page.append(buf.append(" re\nf\n").toString());
    }
}   // End of SVGFilterDraw.java
