/*
 * SVGFilterDraw.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Text;

namespace PDFjet.NET {
/// <summary>
/// The filter of an element, and the user space of the element, its matrix to
/// the space of the image and its viewport.
/// </summary>
internal sealed class SVGElementFilter {
    internal readonly SVGFilter filter;
    internal double[] matrix;
    internal readonly double[] viewport;
    internal SVGColorStep[] recolor = null; // What the filters it is in do to the colors it draws, or null

    internal SVGElementFilter(SVGFilter filter, double[] matrix, double[] viewport) {
        this.filter = filter;
        this.matrix = matrix;
        this.viewport = viewport;
    }

    // Returns the filter with the steps done to all it draws, after those of it.
    internal SVGElementFilter Recolored(SVGColorStep[] steps) {
        SVGElementFilter element = new SVGElementFilter(filter, matrix, viewport);
        element.recolor = SVGColorStep.Join(recolor, steps);
        return element;
    }
}

/// <summary>
/// What a layer of a filter draws: the element, or its shape in one color,
/// moved, or a picture of what is blurred.
/// </summary>
internal sealed class SVGFilterPart {
    internal bool graphic = false;
    internal SVGRecoloring recolor = null;  // Of the element, or null for its own colors
    internal int color = 0;
    internal double alpha = 1.0;
    internal double dx = 0.0;
    internal double dy = 0.0;
    internal int cut = 0;       // SVGPlane.IN or SVGPlane.OUT, by the shape of the element, or 0
    internal List<PathOp> region = null;    // The box of the filter, when it cuts the element, or null
    internal SVGPicture picture = null;
    internal BlendMode? blend = null;       // How it is mixed with the parts under it, or null

    // Returns true for the element as it is.
    internal bool IsPlain() {
        return graphic && dx == 0.0 && dy == 0.0 && alpha == 1.0 && cut == 0 && region == null
                && blend == null;
    }

    // Returns the part before it is cut.
    internal SVGFilterPart Uncut() {
        SVGFilterPart part = (SVGFilterPart) MemberwiseClone();
        part.cut = 0;
        return part;
    }

    // Returns the part before it is blended.
    internal SVGFilterPart Unblended() {
        SVGFilterPart part = (SVGFilterPart) MemberwiseClone();
        part.blend = null;
        return part;
    }
}

/// <summary>
/// A rectangle, from its left and top to its right and bottom.
/// </summary>
internal struct SVGBox {
    internal readonly double x0;
    internal readonly double y0;
    internal readonly double x1;
    internal readonly double y1;

    internal SVGBox(double x0, double y0, double x1, double y1) {
        this.x0 = x0;
        this.y0 = y0;
        this.x1 = x1;
        this.y1 = y1;
    }

    // The box of nothing.
    internal static readonly SVGBox NONE = new SVGBox(double.PositiveInfinity, double.PositiveInfinity,
            double.NegativeInfinity, double.NegativeInfinity);

    internal bool IsEmpty() {
        return !(x0 < x1 && y0 < y1);
    }

    // Returns the box around both.
    internal SVGBox With(SVGBox other) {
        return new SVGBox(Math.Min(x0, other.x0), Math.Min(y0, other.y0),
                Math.Max(x1, other.x1), Math.Max(y1, other.y1));
    }

    // Returns what is in both.
    internal SVGBox Within(SVGBox other) {
        return new SVGBox(Math.Max(x0, other.x0), Math.Max(y0, other.y0),
                Math.Min(x1, other.x1), Math.Min(y1, other.y1));
    }

    // Returns the box that much wider on each side.
    internal SVGBox Wider(double x, double y) {
        return new SVGBox(x0 - x, y0 - y, x1 + x, y1 + y);
    }

    internal SVGBox Moved(double x, double y) {
        return new SVGBox(x0 + x, y0 + y, x1 + x, y1 + y);
    }

    // Returns the box around the box taken by the matrix.
    internal SVGBox Around(double[] m) {
        SVGBox result = NONE;
        for (int i = 0; i < 4; i++) {
            double x = (i < 2) ? x0 : x1;
            double y = (i % 2 == 0) ? y0 : y1;
            double px = m[0]*x + m[2]*y + m[4];
            double py = m[1]*x + m[3]*y + m[5];
            result = result.With(new SVGBox(px, py, px, py));
        }
        return result;
    }

    // Returns the box as a path, taken by the matrix.
    internal List<PathOp> Operations(double[] m) {
        SVGImage.Builder b = new SVGImage.Builder();
        for (int i = 0; i < 4; i++) {
            double cx = (i == 0 || i == 3) ? x0 : x1;
            double cy = (i < 2) ? y0 : y1;
            double x = m[0]*cx + m[2]*cy + m[4];
            double y = m[1]*cx + m[3]*cy + m[5];
            if (i == 0) {
                b.MoveTo(x, y);
            } else {
                b.LineTo(x, y);
            }
        }
        b.ClosePath();
        return b.operations;
    }

    // Sets the part of the line from p to q that is in the box, as from where to
    // where of it, 0 to 1, or the first past the second for none.
    internal void Along(SVGRaster.Dot p, SVGRaster.Dot q, out double t0, out double t1) {
        t0 = 0.0;
        t1 = 1.0;
        if (!Along(p.x, q.x, x0, x1, ref t0, ref t1) || !Along(p.y, q.y, y0, y1, ref t0, ref t1)) {
            t0 = 1.0;
            t1 = 0.0;
        }
    }

    private static bool Along(double p, double q, double from, double to, ref double t0, ref double t1) {
        double change = q - p;
        if (change == 0.0) {
            return !(p < from || p > to);
        }
        double a = (from - p)/change;
        double b = (to - p)/change;
        t0 = Math.Max(t0, Math.Min(a, b));
        t1 = Math.Min(t1, Math.Max(a, b));
        return true;
    }
}

/// <summary>
/// The boxes of the planes that a layer is made of, each found once however many
/// are made of it.
/// </summary>
internal sealed class SVGExtents {
    internal readonly Dictionary<SVGPlane, SVGBox> boxes = new Dictionary<SVGPlane, SVGBox>();
    internal SVGBox all = SVGBox.NONE;      // Around all of them
    internal double least = double.PositiveInfinity;    // The smallest blur, in points
    private readonly SVGBox source;
    private readonly SVGBox region;
    private readonly double across;     // The points in a unit
    private readonly double down;

    internal SVGExtents(SVGBox source, SVGBox region, double across, double down) {
        this.source = source;
        this.region = region;
        this.across = across;
        this.down = down;
    }

    // Returns the box of what is drawn in the plane.
    internal SVGBox Of(SVGPlane plane) {
        SVGBox box;
        if (boxes.TryGetValue(plane, out box)) {
            return box;
        }
        SVGBox other = new SVGBox(0.0, 0.0, 0.0, 0.0);
        box = other;
        if (plane.a != null) {
            box = Of(plane.a);
        }
        if (plane.b != null) {
            other = Of(plane.b);
        }
        switch (plane.kind) {
            case SVGPlane.SOURCE:
                box = source;
                break;
            case SVGPlane.FLOOD:
                box = region;
                break;
            case SVGPlane.OFFSET:
                box = box.Moved(plane.x, plane.y);
                break;
            case SVGPlane.BLUR:
                box = box.Wider(3.0*plane.x, 3.0*plane.y);
                Least(plane.x*across);
                Least(plane.y*down);
                break;
            case SVGPlane.SPREAD:
                if (plane.k[0] == 0.0) {
                    box = box.Wider(plane.x, plane.y);
                }
                break;
            case SVGPlane.SCALE:
                if (plane.k[1] > 0.0) {
                    box = region;
                }
                break;
            case SVGPlane.IN:
                box = box.Within(other);
                break;
            case SVGPlane.ARITHMETIC:
                box = box.With(other);
                if (plane.k[3] > 0.0) {
                    box = region;
                }
                break;
        }
        if (!box.IsEmpty()) {
            all = all.With(box);
        }
        boxes[plane] = box;
        return box;
    }

    private void Least(double deviation) {
        if (deviation > 0.0) {
            least = Math.Min(least, deviation);
        }
    }
}

public partial class SVGImage {
    // The most pixels of what one filter blurs: a larger one has larger pixels.
    private const int MAX_FILTER_PIXELS = 2000000;
    // A pixel is an eighth of the blur, in points, but not less than the first
    // nor more than the second: a blur is smooth, and needs no more.
    private const double MIN_FILTER_PIXEL = 0.2;
    private const double MAX_FILTER_PIXEL = 1.0;
    // The farthest that a filter blurs, or that what it blurs is outside the
    // image, in points
    private const double MAX_FILTER_REACH = 2000.0;

    // Makes what an element drew, the paths since before, a group that its
    // filter draws.
    private void AddFilter(SVGState state, SVGStyleSheet rules, int before) {
        SVGFilter filter = FilterOf(state, rules);
        if (filter == null) {
            return;
        }
        List<SVGPath> group = paths.GetRange(before, paths.Count - before);
        clipShapes.AddRange(group);
        SVGPath path = NewGroup(group);
        path.choices = state.choices;
        path.clips = state.clips;
        path.isolated = blended;
        path.filter = new SVGElementFilter(filter, state.matrix, state.viewport);
        CountOperations(filter.steps.Count + ClipOperations(state.clips));
        paths.RemoveRange(before, paths.Count - before);
        paths.Add(path);
    }

    // Returns the box of the paths taken by the matrix, with their strokes or
    // without.
    private static SVGBox Extent(List<SVGPath> paths, double[] m, bool strokes) {
        SVGBox box = SVGBox.NONE;
        foreach (SVGPath path in paths) {
            if (path.group != null) {
                box = box.With(Extent(path.group, m, strokes));
                continue;
            }
            double width = 0.0;
            if (path.stroke != Color.transparent) {
                width = (double) path.strokeWidth/2.0;
                if (path.lineJoin == JoinStyle.MITER) {
                    width = width*Math.Max(1.0, (double) path.miterLimit);
                }
            }
            List<PathOp> operations = path.operations;
            if (path.text != null) {
                List<PathOp> corners = new List<PathOp>();
                width = 0.0;
                foreach (SVGText.Run run in path.text.runs) {
                    if (SVGText.Text(run).Length == 0 || !(run.fontSize > 0f)) {
                        continue;
                    }
                    foreach (float[] p in run.Corners(run.font.GetAscent(run.fontSize),
                            run.font.GetDescent(run.fontSize))) {
                        corners.Add(new PathOp('L', p[0], p[1]));
                    }
                    if (run.stroke != Color.transparent) {
                        width = Math.Max(width, (double) run.strokeWidth*4.0/2.0);     // The miter limit unless given
                    }
                }
                Transform(path.text.matrix, corners);
                operations = corners;
                width = width*SVGCurve.Distance(path.text.matrix[0], path.text.matrix[1]);
            }
            List<PathOp> moved = new List<PathOp>(operations.Count);
            foreach (PathOp op in operations) {
                PathOp copy = new PathOp(op.cmd, op.x, op.y);
                copy.x1 = op.x1;
                copy.y1 = op.y1;
                copy.x2 = op.x2;
                copy.y2 = op.y2;
                moved.Add(copy);
            }
            Transform(m, moved);
            double x0;
            double y0;
            double x1;
            double y1;
            if (SVGGradient.Bounds(moved, out x0, out y0, out x1, out y1)) {
                SVGBox own = new SVGBox(x0, y0, x1, y1);
                if (strokes && width > 0.0) {
                    own = own.Wider(width*SVGCurve.Distance(m[0], m[2]), width*SVGCurve.Distance(m[1], m[3]));
                }
                box = box.With(own);
            }
        }
        return box;
    }

    // Returns true when nothing of what the paths draw is see-through.
    private static bool AreOpaque(List<SVGPath> paths) {
        foreach (SVGPath path in paths) {
            if (path.group != null) {
                if (path.filter != null || path.mask != null || path.opacity < 1f || !AreOpaque(path.group)) {
                    return false;
                }
            } else if (path.text != null) {
                foreach (SVGText.Run run in path.text.runs) {
                    if ((run.fill != Color.transparent && (run.fillAlpha < 1f || run.fillPattern != null))
                            || (run.stroke != Color.transparent
                                    && (run.strokeAlpha < 1f || run.strokePattern != null))) {
                        return false;
                    }
                    foreach (SVGGradient gradient in new SVGGradient[] {run.fillGradient, run.strokeGradient}) {
                        if (gradient == null) {
                            continue;
                        }
                        foreach (SVGStop stop in gradient.stops) {
                            if (stop.opacity < 1.0) {
                                return false;
                            }
                        }
                    }
                }
            } else if (path.picture != null) {
                if (path.fillAlpha < 1f || path.picture.data.alpha != null
                        || path.picture.data.colorKeyMask != null) {
                    return false;
                }
            } else {
                if (path.fill != Color.transparent && (path.fillAlpha < 1f || path.pattern != null
                        || (path.gradient != null && path.gradient.mask != null))) {
                    return false;
                }
                if (path.stroke != Color.transparent && (path.strokeAlpha < 1f || path.strokePattern != null
                        || (path.strokeGradient != null && path.strokeGradient.mask != null))) {
                    return false;
                }
            }
        }
        return true;
    }

    // Returns true when the color is the one found, or the first; plain is false
    // for a gradient or a pattern, which are not one color.
    private static bool IsSame(int color, bool plain, ref int found) {
        if (color == Color.transparent) {
            return true;
        }
        if (!plain || (found != Color.transparent && found != color)) {
            return false;
        }
        found = color;
        return true;
    }

    // Returns true when all that the paths draw is in one color; found is the
    // color so far, or Color.transparent, and is set to it.
    private static bool AreOneColor(List<SVGPath> paths, ref int found) {
        foreach (SVGPath path in paths) {
            bool ok = true;
            if (path.filter != null && path.filter.recolor != null) {
                ok = false;
            } else if (path.group != null) {
                ok = AreOneColor(path.group, ref found);
            } else if (path.text != null) {
                foreach (SVGText.Run run in path.text.runs) {
                    ok = ok && IsSame(run.fill, run.fillGradient == null && run.fillPattern == null, ref found)
                            && IsSame(run.stroke, run.strokeGradient == null && run.strokePattern == null, ref found);
                }
            } else if (path.picture != null) {
                ok = false;
            } else {
                ok = IsSame(path.fill, path.gradient == null && path.pattern == null, ref found)
                        && IsSame(path.stroke, path.strokeGradient == null && path.strokePattern == null, ref found);
            }
            if (!ok) {
                return false;
            }
        }
        return true;
    }

    // Returns what the filter of the path draws, or null to draw the element as
    // it is.
    private List<SVGFilterPart> FilterParts(SVGPath path) {
        SVGElementFilter element = path.filter;
        double[] m = element.matrix;
        double[] inverse = SVGRaster.FiniteInverse(m);
        if (inverse == null) {
            return null;
        }
        List<SVGFilterPart> parts = new List<SVGFilterPart>();
        SVGBox bounds = Extent(path.group, inverse, false);
        if (bounds.x0 > bounds.x1) {
            return parts;   // Nothing is drawn
        }
        SVGFilter filter = element.filter;
        double width = bounds.x1 - bounds.x0;
        double height = bounds.y1 - bounds.y0;
        SVGBox source = Extent(path.group, inverse, true);
        SVGBox visible = new SVGBox(-MAX_FILTER_REACH, -MAX_FILTER_REACH, 14400.0, 14400.0);
        if (!inTile && this.w > 0f && this.h > 0f) {
            visible = new SVGBox(0.0, 0.0, (double) this.w, (double) this.h).Wider(MAX_FILTER_REACH, MAX_FILTER_REACH);
        }
        SVGBox region = visible.Around(inverse);
        if (!filter.unbounded) {
            double x;
            double y;
            double w;
            double h;
            if (filter.userSpace) {
                double[] view = element.viewport;
                x = ViewportLength(filter.x, view[0], -0.1*view[0]);
                y = ViewportLength(filter.y, view[1], -0.1*view[1]);
                w = ViewportLength(filter.w, view[0], 1.2*view[0]);
                h = ViewportLength(filter.h, view[1], 1.2*view[1]);
            } else {
                if (!(width > 0.0 && height > 0.0)) {
                    return null;
                }
                x = bounds.x0 + width*SVGGradient.Fraction(filter.x, -0.1);
                y = bounds.y0 + height*SVGGradient.Fraction(filter.y, -0.1);
                w = width*SVGGradient.Fraction(filter.w, 1.2);
                h = height*SVGGradient.Fraction(filter.h, 1.2);
            }
            if (!(w > 0.0 && h > 0.0)) {
                return null;
            }
            region = region.Within(new SVGBox(x, y, x + w, y + h));
        }
        List<SVGLayer> layers = filter.Layers(width, height);
        if (layers == null) {
            return null;
        }
        double across = SVGCurve.Distance(m[0], m[1]);  // Points in a unit
        double down = SVGCurve.Distance(m[2], m[3]);
        bool opaque = AreOpaque(path.group);
        bool covered = false;   // By the element itself, drawn after the layer
        for (int i = layers.Count - 1; i >= 0; i--) {
            SVGLayer layer = layers[i];
            SVGFilterPart part = new SVGFilterPart();
            part.graphic = layer.graphic;
            if (layer.graphic) {
                part.recolor = Recoloring(SVGColorStep.Join(layer.recolor, element.recolor));
                part.color = layer.color;
            } else {
                part.color = SVGColorStep.Recolored(element.recolor, layer.color);
            }
            part.blend = layer.blend;
            SVGPlane plane = layer.plane;
            double dx;
            double dy;
            double alpha;
            if (plane.kind == SVGPlane.IN || plane.kind == SVGPlane.OUT) {
                if (plane.b.Sharp(opaque, out dx, out dy, out alpha) && dx == 0.0 && dy == 0.0 && alpha == 1.0) {
                    part.cut = plane.kind;
                    plane = plane.a;
                    if (part.cut == SVGPlane.OUT && covered && opaque) {
                        part.cut = 0;
                    }
                }
            }
            if (!plane.Sharp(opaque, out dx, out dy, out alpha)) {
                bool spent;
                bool ok = BlurLayer(path, layer, plane, source, region, part, out spent);
                if (spent) {
                    return new List<SVGFilterPart>();
                }
                if (ok) {
                    parts.Add(part);
                }
                continue;
            }
            if (alpha == 0.0) {
                continue;
            }
            part.alpha = alpha;
            part.dx = m[0]*dx + m[2]*dy;
            part.dy = m[1]*dx + m[3]*dy;
            SVGBox moved = source.Moved(dx, dy);
            SVGBox inside = region.Wider(0.01/across, 0.01/down);
            if (moved.x0 < inside.x0 || moved.y0 < inside.y0 || moved.x1 > inside.x1 || moved.y1 > inside.y1) {
                part.region = region.Operations(m);
            }
            covered = covered || (part.graphic && dx == 0.0 && dy == 0.0 && alpha == 1.0 && part.cut == 0
                    && part.blend == null);
            parts.Add(part);
        }
        parts.Reverse();
        if (parts.Count > 0) {
            parts[0].blend = null;      // There is nothing under it
        }
        return parts;
    }

    // Draws a layer that needs a picture, as the part. Returns false for one
    // that draws nothing, and sets spent for an image with more to draw than
    // SVGRaster.MAX_WORK.
    private bool BlurLayer(SVGPath path, SVGLayer layer, SVGPlane plane, SVGBox source, SVGBox region,
            SVGFilterPart part, out bool spent) {
        spent = false;
        double[] m = path.filter.matrix;
        double across = SVGCurve.Distance(m[0], m[1]);
        double down = SVGCurve.Distance(m[2], m[3]);
        SVGExtents extents = new SVGExtents(source, region, across, down);
        if (extents.Of(plane).Within(region).IsEmpty()) {
            return false;
        }
        SVGBox box = extents.all.Within(region);
        if (box.IsEmpty()) {
            return false;
        }
        double pixel = extents.least/8.0;
        if (double.IsPositiveInfinity(pixel)) {
            pixel = 0.25;   // It is not blurred, but grown or put together
        }
        pixel = Math.Max(MIN_FILTER_PIXEL, Math.Min(MAX_FILTER_PIXEL, pixel));
        double w = (box.x1 - box.x0)*across;
        double h = (box.y1 - box.y0)*down;
        bool colored = layer.graphic;
        List<SVGPath> group = SVGRecoloring.Paths(part.recolor, path.group);
        if (colored) {
            int one = Color.transparent;
            if (AreOneColor(group, ref one)) {
                part.color = one;
                colored = false;
            }
        }
        // Coarser once there is much of it, so that an image of many is drawn still
        long cost = 64L*extents.boxes.Count;
        if (colored) {
            cost *= 4;
        }
        long left = SVGRaster.MAX_WORK/10*9 - filterWork;
        double most = (double) Math.Max(1024L, Math.Min((long) MAX_FILTER_PIXELS, left/cost));
        pixel = Math.Max(pixel, Math.Sqrt(w*h/most));
        pixel = Math.Max(pixel, Math.Max(w, h)/most);
        if (!(w > 0.0 && h > 0.0) || double.IsInfinity(pixel)) {
            return false;
        }
        double[] unit = {across/pixel, down/pixel};
        SVGRaster raster = new SVGRaster(this, (int) Math.Ceiling(w/pixel), (int) Math.Ceiling(h/pixel),
                SVGState.Multiply(new double[] {unit[0], 0.0, 0.0, unit[1], -box.x0*unit[0], -box.y0*unit[1]},
                        SVGGradient.Inverse(m)), 1.0/pixel);
        raster.unit = unit;
        raster.outerClips = (path.clips == null) ? 0 : path.clips.Count;
        ushort[][] drawn = raster.DrawnPlane(plane, group, colored);
        if (raster.spent) {
            spent = true;
            return false;
        }
        if (raster.unread) {
            // A picture blurred in its own colors is drawn as it is
            part.graphic = true;
            part.region = region.Operations(m);
            return true;
        }
        ImageData data = raster.Picture(drawn, part.color);
        if (data == null) {
            return false;
        }
        if (data.palette != null) {
            // One for all that are the same, as those of the pins of a map
            String key = data.pixelWidth + " " + data.pixelHeight + " " + Util.ToHexString(data.palette) + " "
                    + Encoding.Latin1.GetString(data.alpha);
            ImageData made;
            if (filterPictures.TryGetValue(key, out made)) {
                data = made;
            } else {
                filterPictures[key] = data;
            }
        }
        part.graphic = false;
        part.picture = new SVGPicture(data, SVGState.Multiply(m, new double[] {
            (double) raster.width/unit[0], 0.0, 0.0, (double) raster.height/unit[1], box.x0, box.y0}));
        return true;
    }

    private const String TOO_MANY_FILTERS = "The shadows and the blurs of the SVG are too many to draw.";

    // Draws an element with a filter: its layers, from the bottom. What is
    // blurred is drawn once however many pages have the image. PDF/A-1 has no
    // transparency, so there only the element is drawn.
    private void DrawFilter(SVGPath path, Page page) {
        if (filterWork > SVGRaster.MAX_WORK) {
            return;     // It failed: what is left is not worked through
        }
        List<SVGFilterPart> parts;
        if (!filtered.TryGetValue(path, out parts)) {
            parts = FilterParts(path);
            if (filterWork > SVGRaster.MAX_WORK) {
                page.pdf.Fail(new ArgumentException(TOO_MANY_FILTERS));
                return;
            }
            if (parts == null) {
                SVGFilterPart whole = new SVGFilterPart();
                whole.graphic = true;
                whole.recolor = Recoloring(path.filter.recolor);
                parts = new List<SVGFilterPart> {whole};
            }
            foreach (SVGFilterPart part in parts) {
                if (part.graphic) {
                    SVGRecoloring.Paths(part.recolor, path.group);  // Counted, and made once for all pages
                }
            }
            if (filterWork > SVGRaster.MAX_WORK) {
                page.pdf.Fail(new ArgumentException(TOO_MANY_FILTERS));
                return;
            }
            filtered[path] = parts;
        }
        if (page.pdf.IsPDFA1()) {
            foreach (SVGFilterPart part in parts) {
                if (part.graphic && part.dx == 0.0 && part.dy == 0.0) {
                    DrawPaths(SVGRecoloring.Paths(part.recolor, path.group), page);
                    return;
                }
            }
            return;
        }
        int uses = 0;
        double dx = 0.0;
        double dy = 0.0;
        SVGFilterPart plain = null;     // The first that is the element as it is
        bool own = false;       // The element is drawn in its own colors, or its shape is
        foreach (SVGFilterPart part in parts) {
            if (part.picture == null) {
                uses++;
                own = own || !part.graphic || part.recolor == null;
            }
            if (part.cut != 0) {
                uses++;
                own = true;
            }
            dx = Math.Max(dx, Math.Abs(part.dx));
            dy = Math.Max(dy, Math.Abs(part.dy));
            if (plain == null && part.IsPlain()) {
                plain = part;
            }
        }
        if (uses == 1 && plain != null && !path.isolated) {
            uses = 0;   // Drawn as it is, with no form
        }
        float[] box = FormBox(page);
        if (uses > 0) {
            // As far as what is moved into the image is outside it
            bool ok = box != null;
            if (ok) {
                box[0] = (float) (box[0] - (float) Math.Ceiling(dx));
                box[1] = (float) (box[1] - (float) Math.Ceiling(dy));
                box[2] = (float) (box[2] + (float) Math.Ceiling(dx));
                box[3] = (float) (box[3] + (float) Math.Ceiling(dy));
                foreach (float v in box) {
                    ok = ok && FastFloat.IsWritable(v);
                }
            }
            if (!ok) {  // A shadow too far away to be written
                if (plain != null) {
                    DrawPaths(SVGRecoloring.Paths(plain.recolor, path.group), page);
                }
                return;
            }
        }
        // The element is drawn once, in a form for all parts, as each filter in
        // it would double what is drawn otherwise, and once in each of its new
        // colors
        PageForm shape = (uses > 0 && own) ? FormOf(path, null, box, page) : null;
        Dictionary<SVGRecoloring, PageForm> forms = new Dictionary<SVGRecoloring, PageForm>();
        foreach (SVGFilterPart part in parts) {
            if (uses == 0 && part.IsPlain()) {
                DrawPaths(SVGRecoloring.Paths(part.recolor, path.group), page);
                continue;
            }
            PageForm form = shape;
            if (part.graphic && part.recolor != null && !forms.TryGetValue(part.recolor, out form)) {
                form = FormOf(path, part.recolor, box, page);
                forms[part.recolor] = form;
            }
            if (part.IsPlain()) {
                page.DrawForm(form);
            } else {
                DrawFilterPart(path, part, form, shape, box, page);
            }
        }
    }

    // Returns the form of the element in the colors.
    private PageForm FormOf(SVGPath path, SVGRecoloring recolor, float[] box, Page page) {
        page.BeginForm();
        DrawPaths(SVGRecoloring.Paths(recolor, path.group), page);
        return page.EndForm(box, SVGBlend.GroupSpace(path.isolated));
    }

    // Draws a part of a filter that is not the element as it is. The group is
    // the form of the element, in the colors of the part, the shape the form
    // that cuts it, and the box that of the forms.
    private void DrawFilterPart(SVGPath path, SVGFilterPart part, PageForm group, PageForm shape, float[] box,
            Page page) {
        if (!ClipsAreWritable(path.clips, page)
                || (part.region != null && !AreWritable(part.region, page))) {
            return;
        }
        if (part.blend != null) {
            page.SaveGraphicsState();
            page.SetGraphicsState(new GraphicsState().SetBlendMode(part.blend));
            DrawFilterPart(path, part.Unblended(), group, shape, box, page);
            page.RestoreGraphicsState();
            return;
        }
        if (part.cut != 0) {
            page.BeginForm();
            DrawFilterPart(path, part.Uncut(), group, shape, box, page);
            PageForm uncut = page.EndForm(box, "/DeviceRGB");
            bool inside = part.cut == SVGPlane.IN;
            if (!inside) {  // White, but for the shape in black, whose luminosity it is
                page.BeginForm();
                page.SetBrushColor(Color.white);
                AppendBox(page, box);
                page.SetFormMask(shape, true);
                page.SetBrushColor(Color.black);
                AppendBox(page, box);
                shape = page.EndForm(box, "/DeviceRGB");
            }
            page.SaveGraphicsState();
            page.SetFormMask(shape, inside);
            page.DrawForm(uncut);
            page.RestoreGraphicsState();
            return;
        }
        if (part.picture != null) {
            SVGPath drawn = new SVGPath();
            drawn.operations = new SVGBox(0.0, 0.0, 1.0, 1.0).Operations(part.picture.matrix);
            drawn.clips = path.clips;
            drawn.picture = part.picture;
            DrawPicture(drawn, page);
            return;
        }
        float[] matrix = {1f, 0f, 0f, 1f, (float) part.dx, (float) -part.dy};
        foreach (float v in matrix) {
            if (!FastFloat.IsWritable(v)) {
                return;
            }
        }
        page.SaveGraphicsState();
        Clip(path, page);
        if (part.region != null) {
            AppendClosed(part.region, page);
            page.ClipPath();
        }
        if (part.dx != 0.0 || part.dy != 0.0) {
            page.Append(Page.MatrixOf(matrix));
            page.Append(" cm\n");
        }
        if (part.alpha < 1.0) {
            GraphicsState gs = new GraphicsState();
            gs.SetAlphaNonStroking((float) part.alpha);
            gs.SetAlphaStroking((float) part.alpha);
            page.SetGraphicsState(gs);
        }
        if (part.graphic) {
            page.DrawForm(group);
        } else {
            page.SetFormMask(group, true);
            page.SetBrushColor(part.color);
            AppendBox(page, box);
        }
        page.RestoreGraphicsState();
    }

    // Fills the box, in the coordinates of the page.
    private static void AppendBox(Page page, float[] box) {
        page.Append(Page.NumbersOf(new float[] {box[0], box[1], box[2] - box[0], box[3] - box[1]}, 0));
        page.Append(" re\nf\n");
    }
}
}   // End of PDFjet.NET namespace
