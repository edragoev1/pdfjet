/*
 * SVGRaster.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Globalization;

namespace PDFjet.NET {
/// <summary>
/// Draws what an element draws as pixels, for the filter that blurs it. A PDF
/// has no blur, so what is blurred is a picture; what is not is drawn as it
/// always is.
/// </summary>
/// <remarks>
/// A plane holds the pixels of what a filter blurs: its channels are their
/// alpha, or their alpha, and their red, green and blue times it.
/// </remarks>
internal sealed class SVGRaster {
    // The whole of a channel or of a coverage.
    private const int ONE = 65535;

    // The most that is done for the filters of an image, about the pixels of
    // all their planes and the edges that cross the rows of these.
    internal const long MAX_WORK = 1000000000;

    private readonly SVGImage image;
    internal readonly int width;
    internal readonly int height;
    private readonly double[] matrix;       // From the space of the image to the pixels
    private readonly double scale;          // Of a length by it, on average
    internal double[] unit = {0.0, 0.0};    // Pixels in a unit of the space of the filter
    internal int outerClips = 0;    // The clip paths the element is in, which clip what the filter draws
    private readonly Dictionary<SVGPath, ushort[]> clips = new Dictionary<SVGPath, ushort[]>();
    private Dictionary<GlyphKey, List<PathOp>> glyphs = new Dictionary<GlyphKey, List<PathOp>>();
    // The planes drawn, of their alpha and in colors
    private readonly Dictionary<SVGPlane, ushort[][]> drawn = new Dictionary<SVGPlane, ushort[][]>();
    private readonly Dictionary<SVGPlane, ushort[][]> drawnInColors = new Dictionary<SVGPlane, ushort[][]>();
    internal bool unread = false;   // A picture is drawn in colors, which are not read
    internal bool spent = false;    // The image has more to draw than MAX_WORK

    internal SVGRaster(SVGImage image, int width, int height, double[] matrix, double scale) {
        this.image = image;
        this.width = width;
        this.height = height;
        this.matrix = matrix;
        this.scale = scale;
    }

    // A glyph of a font.
    private struct GlyphKey : IEquatable<GlyphKey> {
        private readonly Font font;
        private readonly int gid;

        internal GlyphKey(Font font, int gid) {
            this.font = font;
            this.gid = gid;
        }

        public bool Equals(GlyphKey other) {
            return font == other.font && gid == other.gid;
        }

        public override bool Equals(Object other) {
            return other is GlyphKey && Equals((GlyphKey) other);
        }

        public override int GetHashCode() {
            return 31*font.GetHashCode() + gid;
        }
    }

    // A point, in the space of the image or in pixels, or a direction.
    internal struct Dot {
        internal double x;
        internal double y;

        internal Dot(double x, double y) {
            this.x = x;
            this.y = y;
        }

        internal bool Is(Dot other) {
            return x == other.x && y == other.y;
        }
    }

    // Counts the work, and returns true when it can be done.
    private bool Spend(long work) {
        image.filterWork += work;
        if (image.filterWork > MAX_WORK) {
            spent = true;
        }
        return !spent;
    }

    // Returns an empty plane, of its alpha or in colors.
    private ushort[][] NewPlane(bool colored) {
        ushort[][] plane = new ushort[colored ? 4 : 1][];
        int size = width*height;
        if (!Spend((long) size*plane.Length)) {
            size = 0;
        }
        for (int i = 0; i < plane.Length; i++) {
            plane[i] = new ushort[size];
        }
        return plane;
    }

    // Returns the product of two fractions of ONE.
    private static int Times(int a, int b) {
        return (int) (((long) a*(long) b + ONE/2) / ONE);
    }

    // Returns the alpha of a pixel, and its color, not times the alpha.
    private delegate int PaintAt(int x, int y, out int rgb);

    // Returns the paint of one color.
    private static PaintAt Solid(int c, double alpha) {
        int a = Fixed(alpha);
        return delegate(int x, int y, out int rgb) {
            rgb = c;
            return a;
        };
    }

    // Returns the fraction, from 0 to 1, as one of ONE.
    private static int Fixed(double value) {
        return (int) Math.Floor(Math.Max(0.0, Math.Min(1.0, value))*(double) ONE + 0.5);
    }

    // Draws the paths in the plane, over what is in it.
    private void Draw(ushort[][] plane, List<SVGPath> paths) {
        foreach (SVGPath path in paths) {
            if (spent) {
                return;
            }
            if (path.group != null) {
                DrawGroup(plane, path);
            } else if (path.text != null) {
                DrawText(plane, path);
            } else if (path.picture != null) {
                DrawPicture(plane, path);
            } else {
                DrawPath(plane, path);
            }
        }
    }

    // Draws a group, faded by its opacity and its mask. A filter in what a
    // filter blurs is left out.
    private void DrawGroup(ushort[][] plane, SVGPath path) {
        ushort[][] group = NewPlane(plane.Length > 1);
        List<SVGPath> paths = path.group;
        if (path.filter != null) {
            paths = SVGRecoloring.Paths(image.Recoloring(path.filter.recolor), paths);
        }
        Draw(group, paths);
        ushort[][] mask = null;
        if (path.mask != null) {
            mask = NewPlane(!path.maskAlpha);
            int outer = outerClips;
            outerClips = 0;     // The paths of a mask have its clip paths alone
            Draw(mask, path.mask);
            outerClips = outer;
        }
        if (spent) {
            return;
        }
        int opacity = Fixed((double) path.opacity);
        ushort[] alphas = group[0];
        for (int i = 0; i < alphas.Length; i++) {
            int alpha = alphas[i];
            if (alpha == 0) {
                continue;
            }
            int fade = opacity;
            if (mask != null) {
                int m = mask[0][i];
                if (!path.maskAlpha) {  // The luminosity, on black
                    m = (30*mask[1][i] + 59*mask[2][i] + 11*mask[3][i] + 50) / 100;
                }
                fade = Times(fade, m);
            }
            int rest = ONE - Times(alpha, fade);
            for (int k = 0; k < plane.Length; k++) {
                ushort[] channel = plane[k];
                channel[i] = (ushort) Math.Min(ONE, Times(channel[i], rest) + Times(group[k][i], fade));
            }
        }
    }

    // Draws the fill and the stroke of a path.
    private void DrawPath(ushort[][] plane, SVGPath path) {
        for (int pass = 0; pass < 2; pass++) {
            if ((pass == 0) != path.strokeFirst) {
                if (path.fill == Color.transparent) {
                    continue;
                }
                PaintAt paint = PaintOf(path.fill, path.fillAlpha, path.gradient, path.pattern);
                Fill(plane, Polygons(path.operations, SVGState.IDENTITY), path.evenOdd, path.clips, outerClips, paint);
            } else if (path.stroke != Color.transparent) {
                PaintAt paint = PaintOf(path.stroke, path.strokeAlpha, path.strokeGradient, path.strokePattern);
                Pen pen = new Pen();
                pen.width = (double) path.strokeWidth;
                pen.lineCap = path.lineCap;
                pen.lineJoin = path.lineJoin;
                pen.miterLimit = (double) path.miterLimit;
                if (path.dashArray != null && path.dashArray.Length > 0) {
                    pen.dashes = new double[path.dashArray.Length];
                    for (int i = 0; i < pen.dashes.Length; i++) {
                        pen.dashes[i] = (double) path.dashArray[i];
                    }
                    pen.phase = (double) SVGImage.DashPhase(path);
                }
                Fill(plane, Strokes(path.operations, SVGState.IDENTITY, pen), false, path.clips, outerClips, paint);
            }
        }
    }

    // Returns the paint of a fill or a stroke: its color, its gradient, or the
    // mean of what its pattern draws.
    private PaintAt PaintOf(int c, float alpha, SVGGradientFill gradient, SVGPatternFill pattern) {
        if (pattern != null) {
            double meanAlpha;
            int mean = MeanOf(pattern, out meanAlpha);
            return Solid(mean, (double) alpha*meanAlpha);
        }
        if (gradient != null) {
            return GradientPaint(gradient, (double) alpha);
        }
        return Solid(c, (double) alpha);
    }

    // How many pixels across and down the mean of a tile is taken of.
    private const int MEAN_SIZE = 32;

    // Returns the mean color of what a tile draws, and its alpha.
    internal int MeanOf(SVGPatternFill f, out double alpha) {
        alpha = 0.0;
        if (f.averaged) {
            unread = unread || f.unread;
            alpha = f.meanAlpha;
            return f.mean;
        }
        f.averaged = true;
        double[] cell = f.cell;
        double[] t = f.tile.matrix;
        double across = t[0]*cell[2]/(double) MEAN_SIZE;
        double down = t[3]*cell[3]/(double) MEAN_SIZE;
        if (!(across > 0.0 && down > 0.0)) {
            return Color.black;
        }
        double[] m = {1.0/across, 0.0, 0.0, 1.0/down,
            -(t[0]*cell[0] + t[4])/across, -(t[3]*cell[1] + t[5])/down};
        SVGRaster part = new SVGRaster(image, MEAN_SIZE, MEAN_SIZE, m, Math.Sqrt(m[0]*m[3]));
        part.glyphs = glyphs;
        ushort[][] plane = part.NewPlane(true);
        part.Draw(plane, SVGImage.Chosen(f.tile.paths));
        spent = spent || part.spent;
        f.unread = part.unread;
        unread = unread || f.unread;
        if (part.spent) {
            return Color.black;
        }
        long[] sums = new long[4];
        for (int k = 0; k < 4; k++) {
            foreach (ushort value in plane[k]) {
                sums[k] += value;
            }
        }
        if (sums[0] > 0) {
            for (int k = 1; k < 4; k++) {
                f.mean = (f.mean << 8) | (int) ((sums[k]*255 + sums[0]/2) / sums[0]);
            }
            f.meanAlpha = (double) sums[0] / (double) (MEAN_SIZE*MEAN_SIZE*ONE);
        }
        alpha = f.meanAlpha;
        return f.mean;
    }

    // How many colors a gradient is drawn in here.
    private const int GRADIENT_STEPS = 1024;

    private static double Mix(double from, double to, double part) {
        return from + part*(to - from);
    }

    // Returns the paint of a gradient.
    private PaintAt GradientPaint(SVGGradientFill f, double alpha) {
        SVGGradient g = f.gradient;
        double[] inverse = FiniteInverse(SVGState.Multiply(matrix, f.matrix));
        if (inverse == null || g == null) {
            return Solid(Color.black, 0.0);
        }
        int[] alphas = new int[GRADIENT_STEPS + 1];
        int[] colors = new int[GRADIENT_STEPS + 1];
        int next = 0;   // The first stop after the step
        for (int i = 0; i < colors.Length; i++) {
            double t = (double) i / (double) GRADIENT_STEPS;
            while (next < g.stops.Count && g.stops[next].offset <= t) {
                next++;
            }
            SVGStop a = g.stops[Math.Max(next - 1, 0)];
            SVGStop b = g.stops[Math.Min(next, g.stops.Count - 1)];
            double part = 0.0;
            if (b.offset > a.offset) {
                part = (t - a.offset) / (b.offset - a.offset);
            }
            alphas[i] = Fixed(alpha*Mix(a.opacity, b.opacity, part));
            for (int shift = 16; shift >= 0; shift -= 8) {
                double value = Mix((double) ((a.color >> shift) & 0xFF), (double) ((b.color >> shift) & 0xFF), part);
                colors[i] = (colors[i] << 8) | (int) Math.Floor(value + 0.5);
            }
        }
        // The gradient from 0 to 1, without its copies
        double[] c = f.coords;
        return delegate(int px, int py, out int rgb) {
            double dx = (double) px + 0.5;
            double dy = (double) py + 0.5;
            double x = inverse[0]*dx + inverse[2]*dy + inverse[4];
            double y = inverse[1]*dx + inverse[3]*dy + inverse[5];
            double t;
            if (g.radial) {
                if (!RadialAt(c, x, y, out t)) {
                    rgb = 0;
                    return 0;
                }
            } else {
                dx = c[2] - c[0];
                dy = c[3] - c[1];
                t = ((x - c[0])*dx + (y - c[1])*dy) / (dx*dx + dy*dy);
            }
            if (double.IsNaN(t) || double.IsInfinity(t)) {
                rgb = 0;
                return 0;
            }
            if (g.spread != SVGGradient.SPREAD_PAD) {
                t -= Math.Floor(t/2.0)*2.0;
                if (t > 1.0) {
                    if (g.spread == SVGGradient.SPREAD_REFLECT) {
                        t = 2.0 - t;
                    } else {
                        t -= 1.0;
                    }
                }
            }
            int i = (int) Math.Floor(Math.Max(0.0, Math.Min(1.0, t))*(double) GRADIENT_STEPS + 0.5);
            rgb = colors[i];
            return alphas[i];
        };
    }

    // Returns the inverse of the matrix, or null for one that has none, or whose
    // inverse has numbers that cannot be calculated with.
    internal static double[] FiniteInverse(double[] m) {
        if (m[0]*m[3] - m[1]*m[2] == 0.0) {
            return null;
        }
        double[] inverse = SVGGradient.Inverse(m);
        foreach (double v in inverse) {
            if (!(Math.Abs(v) <= 1e100)) {
                return null;
            }
        }
        return inverse;
    }

    // Returns where the point is in a radial gradient, from the first of its
    // circles, 0, to the last, 1: the farthest circle it is on, or false for
    // none.
    private static bool RadialAt(double[] c, double x, double y, out double t) {
        double dx = c[3] - c[0];
        double dy = c[4] - c[1];
        double dr = c[5] - c[2];
        double px = x - c[0];
        double py = y - c[1];
        double r = c[2];
        // |p - t d| = r + t dr
        double qa = dx*dx + dy*dy - dr*dr;
        double qb = px*dx + py*dy + r*dr;
        double qc = px*px + py*py - r*r;
        t = 0.0;
        if (qa == 0.0) {
            if (qb == 0.0) {
                return false;
            }
            t = qc / (2.0*qb);
            return r + t*dr >= 0.0;
        }
        double root = qb*qb - qa*qc;
        if (root < 0.0) {
            return false;
        }
        root = Math.Sqrt(root);
        double low = (qb - root)/qa;
        double high = (qb + root)/qa;
        if (low > high) {
            double swap = low;
            low = high;
            high = swap;
        }
        if (r + high*dr >= 0.0) {
            t = high;
            return true;
        }
        t = low;
        return r + low*dr >= 0.0;
    }

    // Draws the picture of an image element. Its colors are not read, only its
    // alpha.
    private void DrawPicture(ushort[][] plane, SVGPath path) {
        if (plane.Length > 1) {
            unread = true;
            return;
        }
        int alpha = Fixed((double) path.fillAlpha);
        PaintAt paint = delegate(int px, int py, out int rgb) {
            rgb = 0;
            return alpha;
        };
        ImageData data = path.picture.data;
        if (data.alpha != null) {
            if (!Spend((long) data.pixelWidth*data.pixelHeight)) {
                return;
            }
            byte[] samples;
            bool exact;
            try {
                samples = Decompressor.InflateExact(data.alpha, data.pixelWidth*data.pixelHeight, out exact);
            } catch (Exception) {
                return;
            }
            double[] inverse = FiniteInverse(SVGState.Multiply(matrix, path.picture.matrix));
            if (!exact || inverse == null) {
                return;
            }
            paint = delegate(int px, int py, out int rgb) {
                double dx = (double) px + 0.5;
                double dy = (double) py + 0.5;
                double x = (inverse[0]*dx + inverse[2]*dy + inverse[4])*(double) data.pixelWidth;
                double y = (inverse[1]*dx + inverse[3]*dy + inverse[5])*(double) data.pixelHeight;
                int column = (int) Math.Max(0.0, Math.Min((double) (data.pixelWidth - 1), Math.Floor(x)));
                int row = (int) Math.Max(0.0, Math.Min((double) (data.pixelHeight - 1), Math.Floor(y)));
                rgb = 0;
                return Times(alpha, samples[row*data.pixelWidth + column]*257);
            };
        }
        Fill(plane, Polygons(path.operations, SVGState.IDENTITY), false, path.clips, outerClips, paint);
    }

    // Draws the glyphs of a text, as their outlines. A font with no outlines,
    // as Helvetica, draws nothing here.
    private void DrawText(ushort[][] plane, SVGPath path) {
        SVGText text = path.text;
        double[] m = text.matrix;
        double size = Math.Sqrt(Math.Abs(m[0]*m[3] - m[1]*m[2]));
        foreach (SVGText.Run run in text.runs) {
            if (SVGText.Text(run).Length == 0 || !(run.fontSize > 0f) || run.invisible) {
                continue;
            }
            for (int pass = 0; pass < 2; pass++) {
                if ((pass == 0) != run.strokeFirst) {
                    if (run.fill == Color.transparent) {
                        continue;
                    }
                    int c = run.fill;
                    float alpha = run.fillAlpha;
                    SVGGradientFill gradient = null;
                    int pieces = 0;
                    if (run.fillGradient != null) {
                        gradient = text.Gradient(run.fillGradient, ref c, ref alpha, 0.0, ref pieces);
                    }
                    FillGlyphs(plane, text, run, null, path.clips, outerClips,
                            PaintOf(c, alpha, gradient, run.fillPattern));
                } else if (run.stroke != Color.transparent) {
                    Pen pen = new Pen();
                    pen.width = (double) run.strokeWidth*size;
                    pen.lineJoin = run.lineJoin;
                    pen.miterLimit = (double) run.miterLimit;
                    int c = run.stroke;
                    float alpha = run.strokeAlpha;
                    SVGGradientFill gradient = null;
                    int pieces = 0;
                    if (run.strokeGradient != null) {
                        gradient = text.Gradient(run.strokeGradient, ref c, ref alpha,
                                SVGImage.StrokeReach(run.strokeWidth, run.miterLimit), ref pieces);
                    }
                    FillGlyphs(plane, text, run, pen, path.clips, outerClips,
                            PaintOf(c, alpha, gradient, run.strokePattern));
                }
            }
        }
    }

    // Fills the glyphs of a run, or strokes them with the pen: the outline of
    // each, with the matrix from it to the space of the image.
    private void FillGlyphs(ushort[][] plane, SVGText text, SVGText.Run run, Pen pen,
            List<SVGPath> clips, int outer, PaintAt paint) {
        Font font = run.font;
        if (font.isCoreFont || font.isCJK || font.program == null) {
            return;
        }
        GlyphOutline outline;
        try {
            outline = font.program.Outlines();
        } catch (ArgumentException) {
            return;
        }
        List<SVGLetter> letters = run.letters;
        if (run.curve == null) {
            float x = run.px;
            List<String> clusters = SVGText.Run.Clusters(SVGText.Text(run));
            letters = new List<SVGLetter>(clusters.Count);
            for (int i = 0; i < clusters.Count; i++) {
                SVGLetter letter = new SVGLetter();
                letter.text = clusters[i];
                letter.x = (double) x;
                letter.y = (double) run.py;
                letter.cos = 1.0;
                letters.Add(letter);
                x = (float) (x + run.Advance(clusters, i));
            }
        }
        double size = (double) run.fontSize;
        foreach (SVGLetter letter in letters) {
            double[] at = SVGState.Multiply(text.matrix, letter.Matrix());
            double along = 0.0;
            String str = letter.text;
            for (int i = 0; i < str.Length; i += Util.CharCount(str, i)) {
                int c = Util.CodePointAt(str, i);
                if (Font.IsJoinerOrRLM(c) || c == 0xFEFF || Font.IsIgnorable(c)) {
                    continue;
                }
                int gid = Page.GlyphOf(font, c);
                double[] m = SVGState.Multiply(at, SVGState.Multiply(
                        new double[] {size, 0.0, 0.0, -size, along, 0.0}, outline.MatrixOf(gid)));
                List<PathOp> operations = Glyph(font, outline, gid);
                if (operations.Count > 0) {
                    Fill(plane, (pen != null) ? Strokes(operations, m, pen) : Polygons(operations, m),
                            false, clips, outer, paint);
                }
                along += (double) font.AdvanceWidthOf(c)*size/(double) font.unitsPerEm;
            }
        }
    }

    // Returns the outline of the glyph, in the units of its font.
    private List<PathOp> Glyph(Font font, GlyphOutline outline, int gid) {
        GlyphKey key = new GlyphKey(font, gid);
        List<PathOp> operations;
        if (glyphs.TryGetValue(key, out operations)) {
            return operations;
        }
        SVGImage.Builder b = new SVGImage.Builder();
        String operators;
        try {
            operators = outline.Outline(gid).operators;
        } catch (ArgumentException) {
            operators = "";
        }
        double[] numbers = new double[6];
        int count = 0;
        // The contours are written to be filled, which closes them. A stroke has
        // their last line only when they are closed here.
        foreach (String token in operators.Split(SPACES, StringSplitOptions.RemoveEmptyEntries)) {
            if (token.Equals("m")) {
                if (b.operations.Count > 0) {
                    b.ClosePath();
                }
                b.MoveTo(numbers[0], numbers[1]);
            } else if (token.Equals("l")) {
                b.LineTo(numbers[0], numbers[1]);
            } else if (token.Equals("c")) {
                b.CurveTo(numbers[0], numbers[1], numbers[2], numbers[3], numbers[4], numbers[5]);
            } else {
                numbers[count++] = Double.Parse(token, NumberStyles.Float, CultureInfo.InvariantCulture);
                continue;
            }
            count = 0;
        }
        if (b.operations.Count > 0) {
            b.ClosePath();
        }
        glyphs[key] = b.operations;
        return b.operations;
    }

    private static readonly char[] SPACES = {' ', '\n', '\r', '\t'};

    // A subpath as points.
    private sealed class Flattened {
        internal readonly List<Dot> points = new List<Dot>();
        // The point is one of the path, not one between those of a curve
        internal readonly List<bool> corner = new List<bool>();
        internal bool closed = false;

        internal Flattened(Dot first) {
            Add(first, true);
        }

        internal void Add(Dot point, bool isCorner) {
            points.Add(point);
            corner.Add(isCorner);
        }
    }

    private static Dot At(double[] m, float x, float y) {
        return new Dot(m[0]*(double) x + m[2]*(double) y + m[4], m[1]*(double) x + m[3]*(double) y + m[5]);
    }

    // How far a curve is from its chords, of one of its coordinates.
    private static double Bend(double bend, double p0, double p1, double p2, double p3) {
        bend = Math.Max(bend, Math.Abs(p0 - 2.0*p1 + p2));
        return Math.Max(bend, Math.Abs(p1 - 2.0*p2 + p3));
    }

    // Returns the subpaths of the operations as points, the matrix taking them
    // to the space of the image.
    private List<Flattened> Flatten(List<PathOp> operations, double[] m) {
        List<Flattened> subpaths = new List<Flattened>();
        Flattened current = null;
        Dot last = new Dot(0.0, 0.0);
        foreach (PathOp op in operations) {
            Dot to = At(m, op.x, op.y);
            if (op.cmd == 'M') {
                current = null;
                last = to;
            } else if (op.cmd == 'L' || op.cmd == 'C') {
                if (current == null) {
                    current = new Flattened(last);
                    subpaths.Add(current);
                }
                if (op.cmd == 'C') {
                    Dot p1 = At(m, op.x1, op.y1);
                    Dot p2 = At(m, op.x2, op.y2);
                    // How far the curve is from its chords, in pixels
                    double bend = Bend(0.0, last.x, p1.x, p2.x, to.x);
                    bend = Bend(bend, last.y, p1.y, p2.y, to.y);
                    if (!(bend <= MAX_COORDINATE)) {    // Not finite too: it is left out, in Coverage
                        bend = 0.0;
                    }
                    int steps = (int) Math.Max(1.0, Math.Min(64.0, Math.Ceiling(Math.Sqrt(bend*scale*8.0))));
                    for (int i = 1; i < steps; i++) {
                        double t = (double) i / (double) steps;
                        double change;
                        double px = SVGCurve.CubicAt(last.x, p1.x, p2.x, to.x, t, out change);
                        double py = SVGCurve.CubicAt(last.y, p1.y, p2.y, to.y, t, out change);
                        if (Spend(1)) {
                            current.Add(new Dot(px, py), false);
                        }
                    }
                }
                if (Spend(1)) {
                    current.Add(to, true);
                }
                last = to;
            } else if (op.cmd == 'Z') {
                if (current != null) {
                    current.closed = true;
                    last = current.points[0];
                    current = null;
                }
            }
        }
        return subpaths;
    }

    // Returns the polygons that a fill of the operations is, in pixels.
    private List<Dot[]> Polygons(List<PathOp> operations, double[] m) {
        List<Dot[]> polygons = new List<Dot[]>();
        foreach (Flattened subpath in Flatten(operations, m)) {
            polygons.Add(ToPixels(subpath.points.ToArray()));
        }
        return polygons;
    }

    // Takes the points from the space of the image to the pixels.
    private Dot[] ToPixels(Dot[] points) {
        double[] m = matrix;
        for (int i = 0; i < points.Length; i++) {
            Dot p = points[i];
            points[i] = new Dot(m[0]*p.x + m[2]*p.y + m[4], m[1]*p.x + m[3]*p.y + m[5]);
        }
        return points;
    }

    // What a path is stroked with, in the space of the image.
    private sealed class Pen {
        internal double width = 0.0;
        internal CapStyle lineCap = CapStyle.BUTT;
        internal JoinStyle lineJoin = JoinStyle.MITER;
        internal double miterLimit = 0.0;
        internal double[] dashes = null;
        internal double phase = 0.0;
    }

    // Adds the polygon, the same way round as the others.
    private void AddPolygon(List<Dot[]> polygons, params Dot[] points) {
        if (!Spend(64L*points.Length)) {    // For its edges too
            return;
        }
        ToPixels(points);
        double area = 0.0;
        for (int i = 0; i < points.Length; i++) {
            Dot p = points[i];
            Dot q = points[(i + 1) % points.Length];
            area += p.x*q.y - q.x*p.y;
        }
        if (area < 0.0) {
            Array.Reverse(points);
        }
        polygons.Add(points);
    }

    // Adds a circle of the radius around the point.
    private void AddRound(List<Dot[]> polygons, Dot p, double radius) {
        SVGImage.Builder b = new SVGImage.Builder();
        b.Ellipse(p.x, p.y, radius, radius);
        foreach (Flattened subpath in Flatten(b.operations, SVGState.IDENTITY)) {
            AddPolygon(polygons, subpath.points.ToArray());
        }
    }

    // Returns the unit vector from one point to the next.
    private static Dot Direction(Dot p, Dot q) {
        double length = SVGCurve.Distance(q.x - p.x, q.y - p.y);
        return new Dot((q.x - p.x)/length, (q.y - p.y)/length);
    }

    // Returns the point that far along the direction and to the side of it.
    private static Dot From(Dot p, Dot d, double along, double side) {
        return new Dot(p.x + d.x*along - d.y*side, p.y + d.y*along + d.x*side);
    }

    // Adds the join at the point of a line of the direction a and one of the
    // direction b.
    private void AddJoin(List<Dot[]> polygons, Pen pen, Dot p, Dot a, Dot b, bool corner) {
        double half = pen.width/2.0;
        double turn = a.x*b.y - a.y*b.x;
        double cos = a.x*b.x + a.y*b.y;
        if (turn == 0.0 && cos > 0.0) {
            return;
        }
        if (corner && pen.lineJoin == JoinStyle.ROUND) {
            AddRound(polygons, p, half);
            return;
        }
        double side = half;
        if (turn > 0.0) {
            side = -half;   // The outside of the turn
        }
        Dot first = From(p, a, 0.0, side);
        Dot second = From(p, b, 0.0, side);
        // The length of the miter to the width is 1 / sin(angle / 2)
        double square = (1.0 + cos)/2.0;
        if (corner && pen.lineJoin == JoinStyle.MITER && square > 0.0
                && 1.0/square <= pen.miterLimit*pen.miterLimit) {
            double reach = half*Math.Abs(turn)/(1.0 + cos);
            AddPolygon(polygons, p, first, From(first, a, reach, 0.0), second);
            return;
        }
        AddPolygon(polygons, p, first, second);
    }

    // Returns the polygons that a stroke of the operations is, all of them the
    // same way round: a rectangle for each line, and its joins and its caps.
    private List<Dot[]> Strokes(List<PathOp> operations, double[] m, Pen pen) {
        List<Dot[]> polygons = new List<Dot[]>();
        double half = pen.width/2.0;
        if (!(half > 0.0) || double.IsInfinity(half)) {
            return polygons;
        }
        foreach (Flattened subpath in Flatten(operations, m)) {
            foreach (Flattened line in Dashed(pen, subpath)) {
                if (!Spend(16L*line.points.Count)) {
                    return polygons;
                }
                AddLine(polygons, pen, line);
            }
        }
        return polygons;
    }

    // Adds the stroke of a line.
    private void AddLine(List<Dot[]> polygons, Pen pen, Flattened line) {
        double half = pen.width/2.0;
        // The points that are not where the one before is
        Dot[] points = new Dot[line.points.Count];
        bool[] corner = new bool[points.Length];
        int size = 0;
        for (int i = 0; i < points.Length; i++) {
            if (i == 0 || !line.points[i].Is(points[size - 1])) {
                points[size] = line.points[i];
                corner[size] = line.corner[i];
                size++;
            }
        }
        if (line.closed && size > 1 && points[size - 1].Is(points[0])) {
            size--;
        }
        if (size < 2) {
            if (pen.lineCap == CapStyle.ROUND) {
                AddRound(polygons, points[0], half);
            } else if (pen.lineCap == CapStyle.PROJECTING_SQUARE) {
                Dot along = new Dot(1.0, 0.0);
                AddPolygon(polygons, From(points[0], along, -half, -half), From(points[0], along, half, -half),
                        From(points[0], along, half, half), From(points[0], along, -half, half));
            }
            return;
        }
        int count = line.closed ? size : size - 1;
        Dot first = new Dot(0.0, 0.0);
        Dot before = new Dot(0.0, 0.0);
        for (int i = 0; i < count; i++) {
            Dot p = points[i];
            Dot q = points[(i + 1) % size];
            Dot d = Direction(p, q);
            double start = 0.0;
            double end = 0.0;
            if (!line.closed && pen.lineCap == CapStyle.PROJECTING_SQUARE) {
                if (i == 0) {
                    start = -half;
                }
                if (i == count - 1) {
                    end = half;
                }
            }
            AddPolygon(polygons, From(p, d, start, -half), From(q, d, end, -half),
                    From(q, d, end, half), From(p, d, start, half));
            if (i == 0) {
                first = d;
            } else {
                AddJoin(polygons, pen, p, before, d, corner[i]);
            }
            before = d;
        }
        if (line.closed) {
            AddJoin(polygons, pen, points[0], before, first, true);
        } else if (pen.lineCap == CapStyle.ROUND) {
            AddRound(polygons, points[0], half);
            AddRound(polygons, points[size - 1], half);
        }
    }

    // Where the dashes of a subpath are: the dash or the gap, and how much of
    // it is left.
    private sealed class DashState {
        internal double[] dashes;
        internal double sum;
        internal int index = 0;
        internal double left = 0.0;

        internal bool IsDash() {
            return index % 2 == 0;
        }

        internal void Next() {
            index = (index + 1) % dashes.Length;
            left = dashes[index];
        }
    }

    // Goes that far along a line without its dashes.
    private void Skip(DashState dash, double distance) {
        distance -= Math.Floor(distance/dash.sum)*dash.sum;
        while (distance > dash.left && Spend(1)) {
            distance -= dash.left;
            dash.Next();
        }
        dash.left -= distance;
    }

    private static Dot Between(Dot p, Dot q, double t) {
        return new Dot(p.x + t*(q.x - p.x), p.y + t*(q.y - p.y));
    }

    // Returns the dashes of the subpath, or the subpath itself without dashes,
    // or with ones too short to be seen.
    private List<Flattened> Dashed(Pen pen, Flattened subpath) {
        double sum = 0.0;
        if (pen.dashes != null) {
            foreach (double length in pen.dashes) {
                sum += length;
            }
        }
        if (pen.dashes == null || !(sum*scale >= 0.5)) {
            return new List<Flattened> {subpath};
        }
        List<Dot> points = subpath.points;
        if (subpath.closed) {
            subpath.Add(points[0], true);
        }
        DashState dash = new DashState();
        dash.dashes = pen.dashes;
        dash.sum = sum;
        double left = pen.phase - Math.Floor(pen.phase/sum)*sum;
        while (left >= pen.dashes[dash.index]) {
            left -= pen.dashes[dash.index];
            dash.index = (dash.index + 1) % pen.dashes.Length;
        }
        dash.left = pen.dashes[dash.index] - left;  // Of the dash or the gap
        List<Flattened> dashes = new List<Flattened>();
        if (dash.IsDash()) {
            dashes.Add(new Flattened(points[0]));
        }
        SVGBox near = new SVGBox(0.0, 0.0, (double) width, (double) height);
        double[] inverse = FiniteInverse(matrix);
        if (inverse != null) {
            double reach = pen.width*Math.Max(1.0, pen.miterLimit);
            near = near.Around(inverse).Wider(reach, reach);
        }
        for (int i = 1; i < points.Count; i++) {
            Dot p = points[i - 1];
            Dot q = points[i];
            double length = SVGCurve.Distance(q.x - p.x, q.y - p.y);
            // The part of the line that is near the pixels
            double t0;
            double t1;
            near.Along(p, q, out t0, out t1);
            if (!(t0 < t1)) {
                Skip(dash, length);
                if (dash.IsDash()) {
                    dashes.Add(new Flattened(q));
                }
                continue;
            }
            double at = t0*length;
            if (t0 > 0.0) {
                Skip(dash, at);
                if (dash.IsDash()) {
                    dashes.Add(new Flattened(Between(p, q, t0)));
                }
            }
            double end = t1*length;
            while (end - at > dash.left && Spend(256)) {
                at += dash.left;
                Dot cut = Between(p, q, at/length);
                if (dash.IsDash()) {
                    dashes[dashes.Count - 1].Add(cut, true);
                }
                dash.Next();
                if (dash.IsDash()) {
                    dashes.Add(new Flattened(cut));
                }
            }
            dash.left -= end - at;
            if (t1 < 1.0) {
                if (dash.IsDash()) {
                    dashes[dashes.Count - 1].Add(Between(p, q, t1), true);
                }
                Skip(dash, length - end);
                if (dash.IsDash()) {
                    dashes.Add(new Flattened(q));
                }
            } else if (dash.IsDash()) {
                dashes[dashes.Count - 1].Add(q, subpath.corner[i]);
            }
        }
        return dashes;
    }

    // How many rows of a pixel its coverage is measured in.
    private const int ROWS = 4;

    // The farthest point of what is drawn here, in pixels.
    private const double MAX_COORDINATE = 1e9;

    // A side of a polygon, from its top to its bottom.
    private struct Edge {
        internal int from;      // The rows it crosses, the last not
        internal int to;
        internal double x;
        internal double step;
        internal int winding;
    }

    // Returns how much of each pixel the polygons cover, of the box of pixels
    // they are in, whose left, top, width and height it sets, or null for none.
    private ushort[] Coverage(List<Dot[]> polygons, bool evenOdd, int[] box) {
        if (spent) {
            return null;
        }
        List<Edge> list = new List<Edge>();
        double left = double.PositiveInfinity;
        double right = double.NegativeInfinity;
        int top = height*ROWS;
        int bottom = 0;
        long work = 0;
        foreach (Dot[] polygon in polygons) {
            for (int i = 0; i < polygon.Length; i++) {
                Dot p = polygon[i];
                if (!(Math.Abs(p.x) <= MAX_COORDINATE && Math.Abs(p.y) <= MAX_COORDINATE)) {
                    return null;    // As a path that a PDF cannot hold is not drawn
                }
                Dot q = polygon[(i + 1 == polygon.Length) ? 0 : i + 1];
                Edge edge = new Edge();
                edge.winding = 1;
                if (p.y > q.y) {
                    Dot swap = p;
                    p = q;
                    q = swap;
                    edge.winding = -1;
                }
                left = Math.Min(left, Math.Min(p.x, q.x));
                right = Math.Max(right, Math.Max(p.x, q.x));
                // The rows whose middle it crosses
                edge.from = RowOf(p.y);
                edge.to = RowOf(q.y);
                if (edge.from >= edge.to) {
                    continue;
                }
                double step = (q.x - p.x)/(q.y - p.y);
                edge.x = p.x + (((double) edge.from + 0.5)/(double) ROWS - p.y)*step;
                edge.step = step/(double) ROWS;
                list.Add(edge);
                top = Math.Min(top, edge.from);
                bottom = Math.Max(bottom, edge.to);
                work += edge.to - edge.from;
            }
        }
        if (list.Count == 0) {
            return null;
        }
        int x0 = (int) Math.Max(0.0, Math.Min((double) width, Math.Floor(left)));
        int x1 = (int) Math.Max(0.0, Math.Min((double) width, Math.Ceiling(right)));
        int y0 = top/ROWS;
        int y1 = (bottom + ROWS - 1)/ROWS;
        box[0] = x0;
        box[1] = y0;
        box[2] = x1 - x0;
        box[3] = y1 - y0;
        if (x0 >= x1 || !Spend(work + (long) box[2]*box[3])) {
            return null;
        }
        // By their first rows, those of one row in their order
        int[] starts = new int[bottom - top + 1];
        foreach (Edge edge in list) {
            starts[edge.from - top + 1]++;
        }
        for (int i = 1; i < starts.Length; i++) {
            starts[i] += starts[i - 1];
        }
        Edge[] edges = new Edge[list.Count];
        foreach (Edge edge in list) {
            edges[starts[edge.from - top]++] = edge;
        }
        int[] sums = new int[box[2]*box[3]];
        Edge[] active = new Edge[16];
        int count = 0;
        int next = 0;
        for (int row = top; row < bottom; row++) {
            int kept = 0;
            for (int i = 0; i < count; i++) {
                if (active[i].to > row) {
                    active[kept] = active[i];
                    active[kept].x += active[kept].step;
                    kept++;
                }
            }
            count = kept;
            while (next < edges.Length && edges[next].from == row) {
                if (count == active.Length) {
                    Array.Resize(ref active, 2*count);
                }
                active[count++] = edges[next++];
            }
            // Nearly in order already, or else sorted, which comes to the same order
            long moves = 0;
            for (int i = 1; i < count && moves <= 8L*count; i++) {
                for (int k = i; k > 0 && active[k].x < active[k - 1].x; k--) {
                    Edge swap = active[k];
                    active[k] = active[k - 1];
                    active[k - 1] = swap;
                    moves++;
                }
            }
            if (moves > 8L*count) {
                if (!Spend(32L*count)) {
                    return null;
                }
                SortByX(active, count);
            }
            int line = (row/ROWS - y0)*box[2];
            int winding = 0;
            for (int i = 0; i + 1 < count; i++) {
                winding += active[i].winding;
                if (winding != 0 && (!evenOdd || (winding & 1) != 0)) {
                    Cover(sums, line, box[2], active[i].x - (double) x0, active[i + 1].x - (double) x0);
                }
            }
        }
        ushort[] cover = new ushort[sums.Length];
        for (int i = 0; i < sums.Length; i++) {
            cover[i] = (ushort) Math.Min(ONE, sums[i]);
        }
        return cover;
    }

    // Sorts the first count of the edges by their x, those of the same x in the
    // order they are in, which Array.Sort alone does not keep.
    private static void SortByX(Edge[] edges, int count) {
        Edge[] before = new Edge[count];
        Array.Copy(edges, before, count);
        int[] order = new int[count];
        for (int i = 0; i < count; i++) {
            order[i] = i;
        }
        Array.Sort(order, delegate(int i, int k) {
            int compared = before[i].x.CompareTo(before[k].x);
            return (compared != 0) ? compared : i.CompareTo(k);
        });
        for (int i = 0; i < count; i++) {
            edges[i] = before[order[i]];
        }
    }

    // Returns the first row whose middle is at y or below it.
    private int RowOf(double y) {
        return (int) Math.Max(0.0, Math.Min((double) (height*ROWS), Math.Ceiling(y*(double) ROWS - 0.5)));
    }

    // Adds what a row of pixels, a line of so many of them, has from one x to
    // another, in 256ths of a pixel, each a part of the ROWS rows that are
    // together one.
    private static void Cover(int[] sums, int line, int length, double from, double to) {
        const int part = (ONE + 1)/ROWS/256;
        double limit = (double) length;
        int a = (int) Math.Floor(Math.Max(0.0, Math.Min(limit, from))*256.0 + 0.5);
        int b = (int) Math.Floor(Math.Max(0.0, Math.Min(limit, to))*256.0 + 0.5);
        if (a >= b) {
            return;
        }
        int first = a >> 8;
        int last = b >> 8;
        if (first == last) {
            sums[line + first] += (b - a)*part;
            return;
        }
        sums[line + first] += (256 - (a & 0xFF))*part;
        for (int i = first + 1; i < last; i++) {
            sums[line + i] += 256*part;
        }
        if ((b & 0xFF) != 0) {
            sums[line + last] += (b & 0xFF)*part;
        }
    }

    // Fills the polygons with the paint, inside the clip paths, but for the
    // first of them, as many as outer.
    private void Fill(ushort[][] plane, List<Dot[]> polygons, bool evenOdd, List<SVGPath> clips, int outer,
            PaintAt paint) {
        int[] box = new int[4];
        ushort[] cover = Coverage(polygons, evenOdd, box);
        if (cover == null) {
            return;
        }
        for (int n = outer; clips != null && n < clips.Count; n++) {
            ushort[] inside = ClipCover(clips[n]);
            if (!Spend((long) box[2]*box[3])) {
                return;
            }
            for (int y = 0; y < box[3]; y++) {
                int row = (box[1] + y)*width + box[0];
                int to = y*box[2];
                for (int x = 0; x < box[2]; x++) {
                    cover[to + x] = (ushort) Times(cover[to + x], inside[row + x]);
                }
            }
        }
        ushort[] alphas = plane[0];
        for (int y = 0; y < box[3]; y++) {
            for (int x = 0; x < box[2]; x++) {
                int value = cover[y*box[2] + x];
                if (value == 0) {
                    continue;
                }
                int rgb;
                int alpha = Times(paint(box[0] + x, box[1] + y, out rgb), value);
                int at = (box[1] + y)*width + box[0] + x;
                int rest = ONE - alpha;
                alphas[at] = (ushort) (Times(alphas[at], rest) + alpha);
                for (int k = 1; k < plane.Length; k++) {
                    ushort[] channel = plane[k];
                    int own = ((rgb >> (24 - 8*k)) & 0xFF)*257;
                    channel[at] = (ushort) Math.Min(ONE, Times(channel[at], rest) + Times(own, alpha));
                }
            }
        }
    }

    // Returns how much of each pixel is inside the clip path, read once.
    private ushort[] ClipCover(SVGPath clip) {
        ushort[] inside;
        if (clips.TryGetValue(clip, out inside)) {
            return inside;
        }
        ushort[][] plane = NewPlane(false);
        PaintAt paint = Solid(Color.black, 1.0);
        if (clip.parts == null || clip.parts.Count == 0) {
            Fill(plane, Polygons(clip.operations, SVGState.IDENTITY), clip.evenOdd, null, 0, paint);
        } else {
            foreach (SVGPath part in clip.parts) {
                foreach (SVGText.Run run in part.text.runs) {
                    if (run.Clips()) {
                        FillGlyphs(plane, part.text, run, null, null, 0, paint);
                    }
                }
            }
        }
        clips[clip] = plane[0];
        return plane[0];
    }

    // Returns the pixels of the plane, drawn once.
    internal ushort[][] DrawnPlane(SVGPlane plane, List<SVGPath> paths, bool colored) {
        Dictionary<SVGPlane, ushort[][]> planes = colored ? drawnInColors : drawn;
        ushort[][] result;
        if (planes.TryGetValue(plane, out result)) {
            return result;
        }
        result = NewPlane(colored);
        planes[plane] = result;
        ushort[][] a = (plane.a != null) ? DrawnPlane(plane.a, paths, colored) : null;
        ushort[][] b = (plane.b != null) ? DrawnPlane(plane.b, paths, false) : null;
        if (spent) {
            return result;
        }
        // How far, in pixels: the pixels are upright in the space of the filter
        double dx = plane.x*unit[0];
        double dy = plane.y*unit[1];
        double[] f = plane.k;
        ushort[] alphas = result[0];
        switch (plane.kind) {
            case SVGPlane.SOURCE:
                Draw(result, paths);
                break;
            case SVGPlane.FLOOD:
                for (int i = 0; i < alphas.Length; i++) {
                    alphas[i] = ONE;
                }
                break;
            case SVGPlane.OFFSET:
                Shift(result, a, dx, dy);
                break;
            case SVGPlane.BLUR:
                for (int k = 0; k < a.Length; k++) {
                    Array.Copy(a[k], result[k], a[k].Length);
                }
                if (colored && plane.linear) {
                    Convert(result, true);
                }
                foreach (ushort[] channel in result) {
                    Blur(channel, dx, dy);
                }
                if (colored && plane.linear) {
                    Convert(result, false);
                }
                break;
            case SVGPlane.SPREAD:
                for (int k = 0; k < a.Length; k++) {
                    Array.Copy(a[k], result[k], a[k].Length);
                    Spread(result[k], dx, dy, f[0] != 0.0);
                }
                break;
            case SVGPlane.SCALE:
                double c = f[1]*(double) ONE;
                for (int i = 0; i < alphas.Length; i++) {
                    double scaled = Math.Floor((double) a[0][i]*f[0] + c + 0.5);
                    alphas[i] = (ushort) Math.Max(0.0, Math.Min((double) ONE, scaled));
                }
                for (int k = 1; k < a.Length; k++) {    // The color, times the new alpha
                    for (int i = 0; i < alphas.Length; i++) {
                        int alpha = a[0][i];
                        if (alpha > 0) {
                            result[k][i] = (ushort) Math.Min((long) ONE,
                                    ((long) a[k][i]*(long) alphas[i] + (long) (alpha/2)) / (long) alpha);
                        }
                    }
                }
                break;
            case SVGPlane.IN:
            case SVGPlane.OUT:
                for (int k = 0; k < a.Length; k++) {
                    for (int i = 0; i < a[k].Length; i++) {
                        int by = b[0][i];
                        if (plane.kind == SVGPlane.OUT) {
                            by = ONE - by;
                        }
                        result[k][i] = (ushort) Times(a[k][i], by);
                    }
                }
                break;
            case SVGPlane.ARITHMETIC:
                for (int i = 0; i < alphas.Length; i++) {
                    double va = (double) a[0][i]/(double) ONE;
                    double vb = (double) b[0][i]/(double) ONE;
                    alphas[i] = (ushort) Fixed(f[0]*va*vb + f[1]*va + f[2]*vb + f[3]);
                }
                break;
        }
        return result;
    }

    // Copies the plane moved by whole pixels.
    private void Shift(ushort[][] to, ushort[][] from, double dx, double dy) {
        int moveX = (int) Math.Floor(Math.Max(-1e6, Math.Min(1e6, dx)) + 0.5);
        int moveY = (int) Math.Floor(Math.Max(-1e6, Math.Min(1e6, dy)) + 0.5);
        int first = Math.Max(0, moveX);
        int last = Math.Min(width, width + moveX);
        if (first >= last) {
            return;
        }
        for (int k = 0; k < from.Length; k++) {
            for (int y = Math.Max(0, moveY); y < Math.Min(height, height + moveY); y++) {
                Array.Copy(from[k], (y - moveY)*width + first - moveX, to[k], y*width + first, last - first);
            }
        }
    }

    // Takes the colors of the plane from sRGB to linear RGB, or back.
    private static void Convert(ushort[][] plane, bool linear) {
        ushort[] alphas = plane[0];
        for (int i = 0; i < alphas.Length; i++) {
            long a = alphas[i];
            if (a == 0) {
                continue;
            }
            for (int k = 1; k < plane.Length; k++) {
                long value = Math.Min((long) ONE, ((long) plane[k][i]*ONE + a/2)/a);    // Not times the alpha
                if (linear) {
                    value = SVGFilter.LINEARIZED[(int) ((value + 128)/257)];
                } else {
                    value = (long) SVGFilter.FromLinear((int) value)*257;
                }
                plane[k][i] = (ushort) ((value*a + ONE/2)/ONE);
            }
        }
    }

    // Blurs the channel by a standard deviation of so many pixels across and
    // down: the mean of a box of pixels around each, three times, as SVG says a
    // blur is near enough (Filter Effects, 9.12).
    private void Blur(ushort[] channel, double across, double down) {
        ushort[] line = new ushort[Math.Max(width, height)];
        foreach (int[] box in Boxes(across, width)) {
            if (!Spend(channel.Length)) {
                return;
            }
            for (int y = 0; y < height; y++) {
                BoxBlur(line, width, channel, y*width, 1, box[0], box[1]);
                Array.Copy(line, 0, channel, y*width, width);
            }
        }
        foreach (int[] box in Boxes(down, height)) {
            if (!Spend(channel.Length)) {
                return;
            }
            for (int x = 0; x < width; x++) {
                BoxBlur(line, height, channel, x, width, box[0], box[1]);
                for (int y = 0; y < height; y++) {
                    channel[y*width + x] = line[y];
                }
            }
        }
    }

    // Returns the three boxes of a blur, how many pixels before each and after
    // it, or none for a blur of nothing.
    private static int[][] Boxes(double deviation, int size) {
        // 3 * sqrt(2 * pi) / 4
        int d = (int) Math.Floor(Math.Min(deviation*1.8799712059732503 + 0.5, (double) (2*size + 1)));
        if (d < 2) {
            return new int[0][];
        }
        int half = d/2;
        if (d % 2 == 1) {
            return new int[][] {new int[] {half, half}, new int[] {half, half}, new int[] {half, half}};
        }
        return new int[][] {new int[] {half, half - 1}, new int[] {half - 1, half}, new int[] {half, half}};
    }

    // Sets each of the pixels to the mean of those in the box around it, those
    // past the ends being none.
    private static void BoxBlur(ushort[] to, int length, ushort[] from, int offset, int stride, int before, int after) {
        long size = before + after + 1;
        long sum = 0;
        for (int i = 0; i < Math.Min(after, length); i++) {
            sum += from[offset + i*stride];
        }
        for (int i = 0; i < length; i++) {
            if (i + after < length) {
                sum += from[offset + (i + after)*stride];
            }
            if (i - before - 1 >= 0) {
                sum -= from[offset + (i - before - 1)*stride];
            }
            to[i] = (ushort) ((sum + size/2)/size);
        }
    }

    // Sets each pixel to the most of those so many pixels around it, or, to
    // shrink what is drawn, to the least.
    private void Spread(ushort[] channel, double across, double down, bool shrink) {
        if (!Spend(4L*channel.Length)) {
            return;
        }
        ushort[] line = new ushort[Math.Max(width, height)];
        int reach = ReachOf(across, width);
        if (reach > 0) {
            int[] queue = new int[width + 2*reach];
            for (int y = 0; y < height; y++) {
                Extreme(line, width, channel, y*width, 1, reach, shrink, queue);
                Array.Copy(line, 0, channel, y*width, width);
            }
        }
        reach = ReachOf(down, height);
        if (reach > 0) {
            int[] queue = new int[height + 2*reach];
            for (int x = 0; x < width; x++) {
                Extreme(line, height, channel, x, width, reach, shrink, queue);
                for (int y = 0; y < height; y++) {
                    channel[y*width + x] = line[y];
                }
            }
        }
    }

    private static int ReachOf(double radius, int size) {
        return (int) Math.Floor(Math.Min(radius, (double) size) + 0.5);
    }

    // Returns the pixel at the index, or, for the least, how far it is from
    // ONE. Past the ends there is nothing.
    private static int ValueAt(ushort[] from, int offset, int stride, int length, int i, bool least) {
        int v = (i >= 0 && i < length) ? from[offset + i*stride] : 0;
        return least ? ONE - v : v;
    }

    // Sets each of the pixels to the most, or the least, of those within reach
    // of it. Those that can still be it are kept in order in the queue.
    private static void Extreme(ushort[] to, int length, ushort[] from, int offset, int stride, int reach,
            bool least, int[] queue) {
        int count = 0;
        int head = 0;
        for (int i = -reach; i < length + reach; i++) {
            int value = ValueAt(from, offset, stride, length, i, least);
            while (count > head && ValueAt(from, offset, stride, length, queue[count - 1], least) <= value) {
                count--;
            }
            queue[count++] = i;
            if (queue[head] < i - 2*reach) {
                head++;
            }
            int at = i - reach;
            if (at >= 0) {
                int extreme = ValueAt(from, offset, stride, length, queue[head], least);
                to[at] = (ushort) (least ? ONE - extreme : extreme);
            }
        }
    }

    // Returns the plane as a picture: its alpha the soft mask of one color or of
    // its own, or null when there is nothing in it.
    internal ImageData Picture(ushort[][] plane, int c) {
        byte[] alpha = new byte[plane[0].Length];
        bool any = false;
        for (int i = 0; i < alpha.Length; i++) {
            alpha[i] = (byte) ((plane[0][i] + 128)/257);
            any = any || alpha[i] != 0;
        }
        if (!any) {
            return null;
        }
        if (plane.Length == 1) {
            // A palette of the color alone
            byte[] palette = {(byte) (c >> 16), (byte) (c >> 8), (byte) c};
            return new ImageData(width, height, Deflated(new byte[(width + 7)/8*height]), Deflated(alpha), palette);
        }
        byte[] pixels = new byte[3*alpha.Length];
        for (int i = 0; i < alpha.Length; i++) {
            if (alpha[i] == 0) {
                continue;
            }
            long a = plane[0][i];
            for (int k = 0; k < 3; k++) {
                pixels[3*i + k] = (byte) Math.Min(255L, ((long) plane[k + 1][i]*255 + a/2)/a);
            }
        }
        return new ImageData(width, height, Deflated(pixels), Deflated(alpha), null);
    }

    // Returns the bytes compressed, as those of a PNG are.
    internal static byte[] Deflated(byte[] data) {
        using (Compressor.ImageWriter writer = new Compressor.ImageWriter()) {
            writer.Write(data);
            return writer.ToArray();
        }
    }
}
}   // End of PDFjet.NET namespace
