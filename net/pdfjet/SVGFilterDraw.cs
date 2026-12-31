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
    internal double width = 0.0;            // Of its bounding box, once it is drawn
    internal double height = 0.0;
    internal List<SVGPath> unpainted = new List<SVGPath>();     // What it does not paint, but is in its bounding box
    internal SVGColorStep[] recolor = null; // What the filters it is in do to the colors it draws, or null

    internal SVGElementFilter(SVGFilter filter, double[] matrix, double[] viewport) {
        this.filter = filter;
        this.matrix = matrix;
        this.viewport = viewport;
    }

    // Returns the filter with the steps done to all it draws, after those of it.
    internal SVGElementFilter Recolored(SVGColorStep[] steps) {
        SVGElementFilter element = (SVGElementFilter) MemberwiseClone();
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
    internal SVGRecoloring flat = null;     // To the color, for PDF/A-1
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

    // Returns the smaller of the two. Of an endless one and one that is not a
    // number, which numbers past the largest make, it is the endless one, as in
    // the other ports, where Math.Min returns the other.
    internal static double Least(double a, double b) {
        return (a == double.NegativeInfinity || b == double.NegativeInfinity)
                ? double.NegativeInfinity : Math.Min(a, b);
    }

    // Returns the larger of the two, as Least does the smaller.
    internal static double Most(double a, double b) {
        return (a == double.PositiveInfinity || b == double.PositiveInfinity)
                ? double.PositiveInfinity : Math.Max(a, b);
    }

    // Returns the box around both.
    internal SVGBox With(SVGBox other) {
        return new SVGBox(SVGBox.Least(x0, other.x0), SVGBox.Least(y0, other.y0),
                SVGBox.Most(x1, other.x1), SVGBox.Most(y1, other.y1));
    }

    // Returns what is in both.
    internal SVGBox Within(SVGBox other) {
        return new SVGBox(SVGBox.Most(x0, other.x0), SVGBox.Most(y0, other.y0),
                SVGBox.Least(x1, other.x1), SVGBox.Least(y1, other.y1));
    }

    // Returns the box that much wider on each side.
    internal SVGBox Wider(double x, double y) {
        return new SVGBox(x0 - x, y0 - y, x1 + x, y1 + y);
    }

    internal SVGBox Moved(double x, double y) {
        return new SVGBox(x0 + x, y0 + y, x1 + x, y1 + y);
    }

    // Returns true when the other is in the box.
    internal bool Contains(SVGBox other) {
        return other.IsEmpty() || (other.x0 >= x0 && other.y0 >= y0 && other.x1 <= x1 && other.y1 <= y1);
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
        SVGReader.Builder b = new SVGReader.Builder();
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
        t0 = SVGBox.Most(t0, SVGBox.Least(a, b));
        t1 = SVGBox.Least(t1, SVGBox.Most(a, b));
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
            least = SVGBox.Least(least, deviation);
        }
    }
}

internal sealed partial class SVGFilter {
    // Returns the region of the filter for an element of the bounding box, in its
    // user space, or false for one of no size.
    internal bool RegionOf(SVGElementFilter element, SVGBox bounds, out SVGBox region) {
        region = new SVGBox(double.NegativeInfinity, double.NegativeInfinity,
                double.PositiveInfinity, double.PositiveInfinity);
        if (unbounded) {
            return true;
        }
        double width = bounds.x1 - bounds.x0;
        double height = bounds.y1 - bounds.y0;
        double left;
        double top;
        double across;
        double down;
        if (userSpace) {
            double[] view = element.viewport;
            left = SVGReader.ViewportLength(x, view[0], -0.1*view[0], fontSize);
            top = SVGReader.ViewportLength(y, view[1], -0.1*view[1], fontSize);
            across = SVGReader.ViewportLength(w, view[0], 1.2*view[0], fontSize);
            down = SVGReader.ViewportLength(h, view[1], 1.2*view[1], fontSize);
        } else {
            if (!(width > 0.0 && height > 0.0)) {
                return false;
            }
            left = bounds.x0 + width*SVGGradient.Fraction(x, -0.1);
            top = bounds.y0 + height*SVGGradient.Fraction(y, -0.1);
            across = width*SVGGradient.Fraction(w, 1.2);
            down = height*SVGGradient.Fraction(h, 1.2);
        }
        region = new SVGBox(left, top, left + across, top + down);
        return across > 0.0 && down > 0.0;
    }

    // Returns the work of the steps for each pixel that is more than that of
    // others.
    internal long Cost() {
        long cost = 0;
        foreach (SVGFilterStep step in steps) {
            SVGPixelStep p = step.pixels;
            if (p.convolve != null) {
                cost += 4L*p.convolve.kernel.Length;
            } else if (p.noise != null) {
                cost += 80L*p.noise.octaves;
            } else if (p.light != null) {
                cost += 60;
            }
        }
        return cost;
    }

    // Returns the box that what the filter draws is in, or an endless one.
    internal SVGBox DrawnBox(SVGElementFilter element, SVGBox bounds, SVGBox source, double pixelX, double pixelY) {
        if (unbounded || exact) {
            return ListBox(element, bounds, source);
        }
        double x;
        double y;
        Reach(bounds.x1 - bounds.x0, bounds.y1 - bounds.y0, out x, out y);
        if (!double.IsPositiveInfinity(x) && !source.IsEmpty()) {
            return source.Wider(x + pixelX, y + pixelY);
        }
        return new SVGBox(double.NegativeInfinity, double.NegativeInfinity,
                double.PositiveInfinity, double.PositiveInfinity);
    }

    // The steps that bring what is outside the region into it, as in a browser,
    // when their input is the element.
    internal static bool MovesSource(String name) {
        return name.Equals("feOffset") || name.Equals("feGaussianBlur") || name.Equals("feMorphology")
                || name.Equals("feDropShadow");
    }

    // Sets how far the steps bring the element itself.
    internal void SourceReach(double width, double height, out double x, out double y) {
        x = 0.0;
        y = 0.0;
        foreach (SVGFilterStep step in steps) {
            if (MovesSource(step.name) && step.inputs[0] < 0) {
                SVGFilter one = new SVGFilter();
                one.inBox = inBox;
                one.steps.Add(step);
                double dx;
                double dy;
                one.Reach(width, height, out dx, out dy);
                x = SVGBox.Most(x, dx);
                y = SVGBox.Most(y, dy);
            }
        }
    }

    // Returns the box of all that the steps of a list of filters draw: each
    // filter in its region, and each function around what it is of.
    internal SVGBox ListBox(SVGElementFilter element, SVGBox bounds, SVGBox source) {
        SVGBox all = source;
        SVGBox last = source;
        foreach (SVGFilterStep step in steps) {
            if (step.pixels.region != null) {
                SVGBox region;
                if (!step.pixels.region.RegionOf(element, bounds, out region)) {
                    region = SVGBox.NONE;
                }
                last = region;
            } else {
                SVGFilter one = new SVGFilter();
                one.steps.Add(step);
                double x;
                double y;
                one.Reach(0.0, 0.0, out x, out y);
                if (!double.IsPositiveInfinity(x) && !last.IsEmpty()) {
                    last = last.Wider(x + 1.0, y + 1.0);
                }
            }
            all = all.With(last);
        }
        return all;
    }
}

internal sealed partial class SVGReader {
    // Returns true when the element is a group of nothing whose filter draws in
    // a region that is not its own.
    private bool FillsRegion(XMLNode node, SVGState state) {
        if (!node.GetLocalName().Equals("g") || node.GetChildren().Count > 0) {
            return false;
        }
        SVGFilter filter = FilterOf(state);
        return filter != null && filter.userSpace;
    }

    // Makes what an element drew, the paths since before, a group that its
    // filter draws.
    private void AddFilter(SVGState state, int before, List<SVGPath> unpainted) {
        SVGFilter filter = FilterOf(state);
        if (filter == null) {
            return;
        }
        List<SVGPath> paths = image.paths;
        List<SVGPath> group = paths.GetRange(before, paths.Count - before);
        image.clipShapes.AddRange(group);
        SVGPath path = SVGImage.NewGroup(group);
        path.choices = state.choices;
        path.clips = state.clips;
        path.isolated = blended;
        path.filter = new SVGElementFilter(filter, state.matrix, state.viewport);
        path.filter.unpainted = unpainted;
        CountOperations(filter.steps.Count + ClipOperations(state.clips));
        paths.RemoveRange(before, paths.Count - before);
        paths.Add(path);
    }
}

public partial class SVGImage {
    // Of what the filters of the elements draw, each found once
    private Dictionary<SVGElementFilter, SVGBox> filterExtents = null;

    // The most pixels of what one filter blurs: a larger one has larger pixels.
    private const int MAX_FILTER_PIXELS = 2000000;
    // A pixel is an eighth of the blur, in points, but not less than the first
    // nor more than the second: a blur is smooth, and needs no more.
    private const double MIN_FILTER_PIXEL = 0.2;
    private const double MAX_FILTER_PIXEL = 1.0;
    // The farthest that a filter blurs, or that what it blurs is outside the
    // image, in points
    private const double MAX_FILTER_REACH = 2000.0;

    // Returns the box of the paths taken by the matrix, with their strokes or
    // without.
    internal SVGBox Extent(List<SVGPath> paths, double[] m, bool strokes) {
        SVGBox box = SVGBox.NONE;
        foreach (SVGPath path in paths) {
            if (path.outside && !strokes) {
                continue;
            }
            if (path.group != null) {
                box = box.With((strokes && path.filter != null)
                        ? FilteredExtent(path, m) : Extent(path.group, m, strokes));
                continue;
            }
            filterWork += 1 + path.operations.Count;
            double width = 0.0;
            if (path.stroke != Color.transparent) {
                width = (double) path.strokeWidth/2.0;
                if (path.lineJoin == JoinStyle.MITER) {
                    width = width*SVGBox.Most(1.0, (double) path.miterLimit);
                }
            }
            List<PathOp> operations = path.operations;
            if (path.text != null) {
                List<PathOp> corners = new List<PathOp>();
                width = 0.0;
                foreach (SVGText.Run run in path.text.runs) {
                    if (run.font == null || SVGText.Text(run).Length == 0 || !(run.fontSize > 0f)) {
                        continue;   // The fonts are not known while the SVG is read
                    }
                    foreach (float[] p in run.Corners(run.font.GetAscent(run.fontSize),
                            run.font.GetDescent(run.fontSize))) {
                        corners.Add(new PathOp('L', p[0], p[1]));
                    }
                    if (run.stroke != Color.transparent) {
                        // The miter limit unless given
                        width = SVGBox.Most(width, (double) run.strokeWidth*4.0/2.0);
                    }
                }
                Transform(path.text.matrix, corners);
                operations = corners;
                width = width*SVGCurve.Distance(path.text.matrix[0], path.text.matrix[1]);
            }
            List<PathOp> moved = new List<PathOp>(operations.Count);
            foreach (PathOp op in operations) {
                moved.Add(op.Copy());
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

    // Returns true when there is a text in the paths.
    private static bool HasText(List<SVGPath> paths) {
        if (paths != null) {
            foreach (SVGPath path in paths) {
                if (path.text != null || HasText(path.group)) {
                    return true;
                }
            }
        }
        return false;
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
            if (path.filter != null) {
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
        SVGFilter filter = element.filter;
        if (filter.steps.Count == 0) {
            return parts;   // A filter of nothing draws nothing
        }
        SVGBox bounds = Extent(path.group, inverse, false).With(Extent(element.unpainted, inverse, false));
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
        SVGBox source = Extent(path.group, inverse, true);
        SVGBox visible = new SVGBox(-MAX_FILTER_REACH, -MAX_FILTER_REACH, 14400.0, 14400.0);
        if (!inTile && this.w > 0f && this.h > 0f) {
            visible = new SVGBox(0.0, 0.0, (double) this.w, (double) this.h).Wider(MAX_FILTER_REACH, MAX_FILTER_REACH);
        }
        SVGBox whole;
        if (!filter.RegionOf(element, bounds, out whole)) {
            return parts;   // One of no size draws nothing
        }
        SVGBox region = whole.Within(visible.Around(inverse));
        bool opaque = AreOpaque(path.group);
        bool exact;
        bool mixes;
        List<SVGLayer> layers = filter.Layers(width, height, opaque, out exact, out mixes);
        // A text stays one, though its shadow is then mixed with it in sRGB
        if ((!exact || (mixes && !HasText(path.group))) && !noPixels) {
            bool drawn;
            bool spent;
            SVGFilterPart part = PixelLayer(path, source, bounds, region, whole, out drawn, out spent);
            if (spent || drawn) {
                if (part != null) {
                    parts.Add(part);
                }
                return parts;
            }
        }
        if (layers == null) {
            return null;
        }
        double across = SVGCurve.Distance(m[0], m[1]);  // Points in a unit
        double down = SVGCurve.Distance(m[2], m[3]);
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
            if (noPixels && !part.graphic) {
                double[] one = new double[20];
                one[4] = (double) ((part.color >> 16) & 0xFF)/255.0;
                one[9] = (double) ((part.color >> 8) & 0xFF)/255.0;
                one[14] = (double) (part.color & 0xFF)/255.0;
                one[18] = 1.0;
                part.flat = Recoloring(new SVGColorStep[] {new SVGColorStep(one, null, false)});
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

    // Draws all of the filter as a picture, for one whose layers are not what it
    // is. Sets drawn to false when it cannot, as with a JPEG, which is not
    // decoded, and returns no part for a filter that draws nothing.
    private SVGFilterPart PixelLayer(SVGPath path, SVGBox source, SVGBox bounds, SVGBox region, SVGBox whole,
            out bool drawn, out bool spent) {
        drawn = false;
        spent = false;
        SVGElementFilter element = path.filter;
        double[] m = element.matrix;
        double across = SVGCurve.Distance(m[0], m[1]);
        double down = SVGCurve.Distance(m[2], m[3]);
        SVGBox box = region.Within(element.filter.DrawnBox(element, bounds, source, 1.0/across, 1.0/down));
        // The part of the element outside the region that a step moves or blurs into it
        double x;
        double y;
        element.filter.SourceReach(bounds.x1 - bounds.x0, bounds.y1 - bounds.y0, out x, out y);
        if (x > 0.0 || y > 0.0) {
            SVGBox around = box.Wider(x + 1.0/across, y + 1.0/down).Within(source);
            if (!box.IsEmpty() && !around.IsEmpty()) {
                box = box.With(around);
            }
        }
        if (!inTile && this.w > 0f && this.h > 0f) {
            // What is farther out of the image than it is large is not seen
            SVGBox shown = new SVGBox(0.0, 0.0, (double) this.w, (double) this.h);
            box = box.Within(shown.Wider(shown.x1, shown.y1).Around(SVGRaster.FiniteInverse(m)));
        }
        if (box.IsEmpty()) {
            drawn = true;
            return null;
        }
        int planes = 4*(3 + element.filter.steps.Count + Nesting(path.group));
        SVGRaster raster = RasterOf(path, box, FILTER_PIXEL, 64L*planes + element.filter.Cost(), planes);
        if (raster == null) {
            return null;
        }
        if (element.filter.unbounded) {
            whole = box;
        }
        ushort[][] plane = raster.Filtered(element, path.group, bounds, whole);
        if (raster.spent) {
            spent = true;
            return null;
        }
        if (raster.unread) {
            return null;
        }
        drawn = true;
        ImageData data = (plane != null) ? raster.Picture(plane, Color.black) : null;
        if (data == null) {
            return null;
        }
        SVGFilterPart part = new SVGFilterPart();
        part.picture = PictureOf(data, raster, box, m);
        return part;
    }

    // Returns the picture where the box is that the raster is of.
    private static SVGPicture PictureOf(ImageData data, SVGRaster raster, SVGBox box, double[] m) {
        return new SVGPicture(data, SVGState.Multiply(m, new double[] {
            (double) raster.width/raster.unit[0], 0.0, 0.0, (double) raster.height/raster.unit[1], box.x0, box.y0}));
    }

    // Returns the box, taken by the matrix, of what the filter of the path draws.
    private SVGBox FilteredExtent(SVGPath path, double[] m) {
        SVGElementFilter element = path.filter;
        SVGBox region;
        if (filterExtents == null) {
            filterExtents = new Dictionary<SVGElementFilter, SVGBox>();
        }
        if (!filterExtents.TryGetValue(element, out region)) {  // Once, as filters can be in filters
            region = DrawnRegion(path);
            filterExtents[element] = region;
        }
        return region.IsEmpty() ? SVGBox.NONE : region.Around(SVGState.Multiply(m, element.matrix));
    }

    // Returns the box of what the filter of the path draws, in the user space of
    // the element.
    private SVGBox DrawnRegion(SVGPath path) {
        SVGElementFilter element = path.filter;
        SVGFilter filter = element.filter;
        double[] inverse = SVGRaster.FiniteInverse(element.matrix);
        if (inverse == null || filter.steps.Count == 0) {
            return SVGBox.NONE;
        }
        SVGBox bounds = Extent(path.group, inverse, false).With(Extent(element.unpainted, inverse, false));
        if (bounds.x0 > bounds.x1) {
            if (!filter.userSpace) {
                return SVGBox.NONE;
            }
            bounds = new SVGBox(0.0, 0.0, 0.0, 0.0);
        }
        SVGBox region;
        if (!filter.RegionOf(element, bounds, out region)) {
            return SVGBox.NONE;
        }
        if (filter.unbounded) {
            region = filter.ListBox(element, bounds, Extent(path.group, inverse, true));
        }
        return region;
    }

    // A pixel of a filter that is drawn as pixels, in points.
    private const double FILTER_PIXEL = 0.25;

    // Returns how many groups are in one another in the paths, each of which has
    // pixels of its own as it is drawn.
    internal static int Nesting(List<SVGPath> paths) {
        int deepest = 0;
        if (paths != null) {
            foreach (SVGPath path in paths) {
                if (path.group != null) {
                    deepest = Math.Max(deepest, 1 + Math.Max(Nesting(path.group), Nesting(path.mask)));
                }
            }
        }
        return deepest;
    }

    // The most pixels of channels that are kept at a time.
    private const int MAX_LIVE_PIXELS = 64000000;

    // Returns a raster for the box, in the user space of the filter of the path,
    // or null for one of no size. The pixel is in points, and larger once there
    // is much to draw, of a cost for each pixel, or many channels are kept, so
    // that an image of many is drawn still.
    internal SVGRaster RasterOf(SVGPath path, SVGBox box, double pixel, long cost, int channels) {
        double[] m = path.filter.matrix;
        double across = SVGCurve.Distance(m[0], m[1]);
        double down = SVGCurve.Distance(m[2], m[3]);
        double w = (box.x1 - box.x0)*across;
        double h = (box.y1 - box.y0)*down;
        long left = SVGRaster.MAX_WORK/10*9 - filterWork;
        double most = (double) Math.Max(1024L, Math.Min(Math.Min((long) MAX_FILTER_PIXELS, left/cost),
                (long) (MAX_LIVE_PIXELS/Math.Max(1, channels))));
        pixel = SVGBox.Most(pixel, Math.Sqrt(w*h/most));
        pixel = SVGBox.Most(pixel, SVGBox.Most(w, h)/most);
        double[] inverse = SVGRaster.FiniteInverse(m);
        if (inverse == null || !(w > 0.0 && h > 0.0) || double.IsInfinity(pixel)) {
            return null;
        }
        double[] unit = {across/pixel, down/pixel};
        SVGRaster raster = new SVGRaster(this, (int) Math.Ceiling(w/pixel), (int) Math.Ceiling(h/pixel),
                SVGState.Multiply(new double[] {unit[0], 0.0, 0.0, unit[1], -box.x0*unit[0], -box.y0*unit[1]},
                        inverse), 1.0/pixel);
        raster.unit = unit;
        raster.outerClips = SVGRaster.CountOf(path.clips);
        return raster;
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
        SVGBox within = extents.Of(plane).Within(region);
        filterWork += 64L*extents.boxes.Count;  // Though nothing may be drawn
        if (within.IsEmpty()) {
            return false;
        }
        SVGBox box = extents.all.Within(region);
        if (!region.Contains(source)) {
            // What is outside the region and is blurred or moved into it is drawn too
            double x;
            double y;
            path.filter.filter.SourceReach(path.filter.width, path.filter.height, out x, out y);
            if (x > 0.0 || y > 0.0) {
                box = extents.all.Within(region.Wider(x + 1.0/across, y + 1.0/down));
                part.region = region.Operations(m);
            }
        }
        if (box.IsEmpty()) {
            return false;
        }
        double pixel = extents.least/8.0;
        if (double.IsPositiveInfinity(pixel)) {
            pixel = 0.25;   // It is not blurred, but grown or put together
        }
        pixel = SVGBox.Most(MIN_FILTER_PIXEL, SVGBox.Least(MAX_FILTER_PIXEL, pixel));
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
        int channels = extents.boxes.Count + 2 + Nesting(path.group);
        if (colored) {
            channels *= 4;
        }
        SVGRaster raster = RasterOf(path, box, pixel, cost, channels);
        if (raster == null) {
            return false;
        }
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
        part.picture = PictureOf(data, raster, box, m);
        return true;
    }

    private const String TOO_MANY_FILTERS = "The shadows and the blurs of the SVG are too many to draw.";

    // The work of a part of a filter that is drawn, for the forms and the masks
    // that are written for it.
    private const int FILTER_PART_COST = 8000;

    // Draws what a filter draws in PDF/A-1, which has no transparency: the
    // element, or else what is as sharp and as opaque as it, or else the element
    // without its filter.
    private void DrawOpaque(SVGPath path, List<SVGFilterPart> parts, Page page) {
        foreach (SVGFilterPart part in parts) {
            if (part.graphic && part.dx == 0.0 && part.dy == 0.0) {
                DrawPaths(SVGRecoloring.Paths(part.recolor, path.group), page);
                return;
            }
        }
        bool drawn = parts.Count == 0;
        foreach (SVGFilterPart part in parts) {
            float[] matrix = {1f, 0f, 0f, 1f, (float) part.dx, (float) -part.dy};
            if (part.picture != null || part.alpha < 0.999 || part.cut != 0 || !FastFloat.IsWritable(matrix[4])
                    || !FastFloat.IsWritable(matrix[5]) || !ClipsAreWritable(path.clips, page)) {
                continue;
            }
            drawn = true;
            page.SaveGraphicsState();
            Clip(path.clips, page);
            page.Append(Page.MatrixOf(matrix));
            page.Append(" cm\n");
            int outer = outerClips;
            outerClips = SVGRaster.CountOf(path.clips);
            DrawPaths(SVGRecoloring.Paths(part.graphic ? part.recolor : part.flat, path.group), page);
            outerClips = outer;
            page.RestoreGraphicsState();
        }
        if (!drawn) {
            DrawPaths(SVGRecoloring.Paths(Recoloring(path.filter.recolor), path.group), page);
        }
    }

    // Fails the PDF for filters that are too much to draw. What was made since
    // they were is not kept for another PDF.
    private void FailFilters(Page page) {
        page.pdf.Fail(new ArgumentException(TOO_MANY_FILTERS));
        ForgetFilters();
        filtered = new Dictionary<SVGPath, List<SVGFilterPart>>();
        filterPictures = new Dictionary<String, ImageData>();
    }

    // Draws an element with a filter: its layers, from the bottom. What is
    // blurred is drawn once however many pages have the image.
    private void DrawFilter(SVGPath path, Page page) {
        if (filterWork > SVGRaster.MAX_WORK) {
            return;     // It failed: what is left is not worked through
        }
        List<SVGFilterPart> parts;
        if (!filtered.TryGetValue(path, out parts)) {
            parts = FilterParts(path);
            if (filterWork > SVGRaster.MAX_WORK) {
                FailFilters(page);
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
                } else if (part.flat != null) {
                    SVGRecoloring.Paths(part.flat, path.group);
                }
                filterWork += FILTER_PART_COST + 20*SVGReader.ClipOperations(path.clips);
            }
            if (filterWork > SVGRaster.MAX_WORK) {
                FailFilters(page);
                return;
            }
            filtered[path] = parts;
        }
        if (page.pdf.IsPDFA1()) {
            DrawOpaque(path, parts, page);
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
            dx = SVGBox.Most(dx, Math.Abs(part.dx));
            dy = SVGBox.Most(dy, Math.Abs(part.dy));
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
        PageForm shape = (uses > 0 && own) ? FormOf(path, null, box, dx, dy, page) : null;
        Dictionary<SVGRecoloring, PageForm> forms = new Dictionary<SVGRecoloring, PageForm>();
        foreach (SVGFilterPart part in parts) {
            if (uses == 0 && part.IsPlain()) {
                DrawPaths(SVGRecoloring.Paths(part.recolor, path.group), page);
                continue;
            }
            PageForm form = shape;
            if (part.graphic && part.recolor != null && !forms.TryGetValue(part.recolor, out form)) {
                form = FormOf(path, part.recolor, box, dx, dy, page);
                forms[part.recolor] = form;
            }
            if (part.IsPlain()) {
                bool clipped = SVGRaster.CountOf(path.clips) > outerClips && ClipsAreWritable(path.clips, page);
                if (clipped) {
                    page.SaveGraphicsState();
                    Clip(path.clips, page);
                }
                page.DrawForm(form);
                if (clipped) {
                    page.RestoreGraphicsState();
                }
            } else {
                DrawFilterPart(path, part, form, shape, box, page);
            }
        }
    }

    // Returns the form of the element in the colors, without the clip paths of
    // the element, which stay where they are when it is moved, and with what is
    // moved into the image, by dx and dy at most, from outside it.
    private PageForm FormOf(SVGPath path, SVGRecoloring recolor, float[] box, double dx, double dy, Page page) {
        int clips = outerClips;
        float across = reachX;
        float down = reachY;
        outerClips = SVGRaster.CountOf(path.clips);
        reachX += (float) Math.Ceiling(dx);
        reachY += (float) Math.Ceiling(dy);
        page.BeginForm();
        DrawPaths(SVGRecoloring.Paths(recolor, path.group), page);
        PageForm form = page.EndForm(box, SVGBlend.GroupSpace(path.isolated));
        outerClips = clips;
        reachX = across;
        reachY = down;
        return form;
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
            if (part.region != null) {
                SVGPath cut = new SVGPath();
                cut.operations = part.region;
                drawn.clips = (path.clips == null) ? new List<SVGPath>() : new List<SVGPath>(path.clips);
                drawn.clips.Add(cut);
            }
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
        Clip(path.clips, page);
        if (part.region != null) {
            AppendPath(page, part.region, true);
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
