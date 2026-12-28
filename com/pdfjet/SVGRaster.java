/*
 * SVGRaster.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.StringTokenizer;
import java.util.function.Consumer;

/**
 * Draws what an element draws as pixels, for the filter that blurs it. A PDF has
 * no blur, so what is blurred is a picture; what is not is drawn as it always is.
 *
 * <p>The pixels are planes of channels, each from 0 to ONE: the alpha, or the
 * alpha, and the red, the green and the blue times it.
 */
class SVGRaster {
    // The whole of a channel or of a coverage.
    private static final int ONE = 65535;

    // The most that is done for the filters of an image, about the pixels of all
    // their planes and the edges that cross the rows of these.
    static final long MAX_WORK = 1000000000;

    // How many pixels across and down the mean of a tile is taken of.
    private static final int MEAN_SIZE = 32;

    // How many colors a gradient is drawn in here.
    private static final int GRADIENT_STEPS = 1024;

    // How many rows of a pixel its coverage is measured in.
    private static final int ROWS = 4;

    // The farthest point of what is drawn here, in pixels.
    private static final double MAX_COORDINATE = 1e9;

    private final SVGImage image;
    final int width;
    final int height;
    private final double[] matrix;      // From the space of the image to the pixels
    private final double scale;         // Of a length by it, on average
    private final double[] unit;        // Pixels in a unit of the space of the filter
    private int outerClips;             // The clip paths the element is in, which clip what the filter draws
    private final Map<SVGPath, char[]> clips = new IdentityHashMap<SVGPath, char[]>();
    private final Map<Font, Map<Integer, List<PathOp>>> glyphs;
    // The planes drawn, of their alpha and in colors
    private final Map<SVGFilter.Plane, char[][]> drawn = new IdentityHashMap<SVGFilter.Plane, char[][]>();
    private final Map<SVGFilter.Plane, char[][]> drawnColored = new IdentityHashMap<SVGFilter.Plane, char[][]>();
    boolean unread = false;     // A picture is drawn in colors, which are not read
    boolean spent = false;      // The image has more to draw than MAX_WORK

    SVGRaster(SVGImage image, int width, int height, double[] matrix, double scale, double[] unit, int outerClips) {
        this(image, width, height, matrix, scale, unit, outerClips,
                new IdentityHashMap<Font, Map<Integer, List<PathOp>>>());
    }

    private SVGRaster(SVGImage image, int width, int height, double[] matrix, double scale, double[] unit,
            int outerClips, Map<Font, Map<Integer, List<PathOp>>> glyphs) {
        this.image = image;
        this.width = width;
        this.height = height;
        this.matrix = matrix;
        this.scale = scale;
        this.unit = unit;
        this.outerClips = outerClips;
        this.glyphs = glyphs;
    }

    // Counts the work, and returns true when it can be done.
    private boolean spend(long work) {
        image.filterWork += work;
        if (image.filterWork > MAX_WORK) {
            spent = true;
        }
        return !spent;
    }

    // Returns an empty plane, of its alpha or in colors.
    private char[][] newPlane(boolean colored) {
        char[][] plane = new char[colored ? 4 : 1][];
        int size = width*height;
        if (!spend((long) size * plane.length)) {
            size = 0;
        }
        for (int i = 0; i < plane.length; i++) {
            plane[i] = new char[size];
        }
        return plane;
    }

    // Returns the product of two fractions of ONE.
    private static int times(int a, int b) {
        return (int) (((long) a * (long) b + ONE/2) / ONE);
    }

    // The alpha, times 2 to the power of 32, and the color, not times the alpha,
    // of a pixel.
    private interface PaintAt {
        long at(int x, int y);
    }

    private static long pixel(int alpha, int rgb) {
        return (long) alpha << 32 | (rgb & 0xFFFFFFFFL);
    }

    // Returns the paint of one color.
    private static PaintAt solid(int color, double alpha) {
        long pixel = pixel(fixed(alpha), color);
        return (x, y) -> pixel;
    }

    // Returns the fraction, from 0 to 1, as one of ONE.
    private static int fixed(double value) {
        return (int) Math.floor(Math.max(0.0, Math.min(1.0, value))*ONE + 0.5);
    }

    // Draws the paths in the plane, over what is in it.
    private void draw(char[][] plane, List<SVGPath> paths) {
        for (SVGPath path : paths) {
            if (spent) {
                return;
            }
            if (path.group != null) {
                drawGroup(plane, path);
            } else if (path.text != null) {
                drawText(plane, path);
            } else if (path.picture != null) {
                drawPicture(plane, path);
            } else {
                drawPath(plane, path);
            }
        }
    }

    // Draws a group, faded by its opacity and its mask. A filter in what a filter
    // blurs is left out.
    private void drawGroup(char[][] plane, SVGPath path) {
        char[][] group = newPlane(plane.length > 1);
        List<SVGPath> paths = path.group;
        if (path.filter != null) {
            paths = SVGRecolor.paths(image.recoloring(path.filter.recolor), paths);
        }
        draw(group, paths);
        char[][] mask = null;
        if (path.mask != null) {
            mask = newPlane(!path.maskAlpha);
            int outer = outerClips;
            outerClips = 0;     // The paths of a mask have its clip paths alone
            draw(mask, path.mask);
            outerClips = outer;
        }
        if (spent) {
            return;
        }
        int opacity = fixed((double) path.opacity);
        for (int i = 0; i < group[0].length; i++) {
            int alpha = group[0][i];
            if (alpha == 0) {
                continue;
            }
            int fade = opacity;
            if (mask != null) {
                int m = mask[0][i];
                if (!path.maskAlpha) {  // The luminosity, on black
                    m = (30*mask[1][i] + 59*mask[2][i] + 11*mask[3][i] + 50) / 100;
                }
                fade = times(fade, m);
            }
            int rest = ONE - times(alpha, fade);
            for (int k = 0; k < plane.length; k++) {
                plane[k][i] = (char) Math.min(ONE, times(plane[k][i], rest) + times(group[k][i], fade));
            }
        }
    }

    // Draws the fill and the stroke of a path.
    private void drawPath(char[][] plane, SVGPath path) {
        for (int pass = 0; pass < 2; pass++) {
            if ((pass == 0) != path.strokeFirst) {
                if (path.fill == Color.transparent) {
                    continue;
                }
                PaintAt paint = paintOf(path.fill, path.fillAlpha, path.gradient, path.pattern);
                fill(plane, polygons(path.operations, SVGState.IDENTITY), path.evenOdd, path.clips, paint);
            } else if (path.stroke != Color.transparent) {
                PaintAt paint = paintOf(path.stroke, path.strokeAlpha, path.strokeGradient, path.strokePattern);
                Pen pen = new Pen((double) path.strokeWidth, path.lineCap, path.lineJoin, (double) path.miterLimit);
                if (path.dashArray != null && path.dashArray.length > 0) {
                    pen.dashes = new double[path.dashArray.length];
                    for (int i = 0; i < pen.dashes.length; i++) {
                        pen.dashes[i] = (double) path.dashArray[i];
                    }
                    pen.phase = (double) SVGImage.dashPhase(path);
                }
                fill(plane, strokes(path.operations, SVGState.IDENTITY, pen), false, path.clips, paint);
            }
        }
    }

    // Returns the paint of a fill or a stroke: its color, its gradient, or the
    // mean of what its pattern draws.
    private PaintAt paintOf(int color, float alpha, SVGGradient.Fill gradient, SVGPattern.Fill pattern) {
        if (pattern != null) {
            findMean(pattern);
            return solid(pattern.mean, ((double) alpha)*pattern.meanAlpha);
        }
        if (gradient != null) {
            return gradientPaint(gradient, (double) alpha);
        }
        return solid(color, (double) alpha);
    }

    // Finds the mean color of what a tile draws, and its alpha.
    void findMean(SVGPattern.Fill f) {
        if (f.averaged) {
            unread = unread || f.unread;
            return;
        }
        f.averaged = true;
        double[] cell = f.cell;
        double[] t = f.tile.matrix;
        double across = t[0]*cell[2]/MEAN_SIZE;
        double down = t[3]*cell[3]/MEAN_SIZE;
        if (!(across > 0.0 && down > 0.0)) {
            return;
        }
        double[] m = {1.0/across, 0, 0, 1.0/down,
                -(t[0]*cell[0] + t[4])/across, -(t[3]*cell[1] + t[5])/down};
        SVGRaster part = new SVGRaster(image, MEAN_SIZE, MEAN_SIZE, m, Math.sqrt(m[0]*m[3]),
                new double[] {0.0, 0.0}, 0, glyphs);
        char[][] plane = part.newPlane(true);
        part.draw(plane, SVGImage.chosen(f.tile.paths));
        spent = spent || part.spent;
        f.unread = part.unread;
        unread = unread || f.unread;
        if (part.spent) {
            return;
        }
        long[] sums = new long[4];
        for (int k = 0; k < 4; k++) {
            for (char value : plane[k]) {
                sums[k] += value;
            }
        }
        if (sums[0] > 0) {
            for (int k = 1; k < 4; k++) {
                f.mean = f.mean << 8 | (int) ((sums[k]*255 + sums[0]/2)/sums[0]);
            }
            f.meanAlpha = ((double) sums[0]) / (double) (MEAN_SIZE*MEAN_SIZE*ONE);
        }
    }

    // Returns the paint of a gradient.
    private PaintAt gradientPaint(SVGGradient.Fill f, double alpha) {
        SVGGradient g = f.gradient;
        double[] inverse = inverse(SVGState.multiply(matrix, f.matrix));
        if (inverse == null || g == null) {
            return solid(Color.black, 0.0);
        }
        long[] pixels = new long[GRADIENT_STEPS + 1];
        int next = 0;   // The first stop after the step
        for (int i = 0; i < pixels.length; i++) {
            double t = ((double) i)/GRADIENT_STEPS;
            while (next < g.stops.size() && g.stops.get(next).offset <= t) {
                next++;
            }
            SVGGradient.Stop a = g.stops.get(Math.max(next - 1, 0));
            SVGGradient.Stop b = g.stops.get(Math.min(next, g.stops.size() - 1));
            double part = 0.0;
            if (b.offset > a.offset) {
                part = (t - a.offset) / (b.offset - a.offset);
            }
            int rgb = 0;
            for (int shift = 16; shift >= 0; shift -= 8) {
                double value = mix(part, (double) (a.color >> shift & 0xFF), (double) (b.color >> shift & 0xFF));
                rgb = rgb << 8 | (int) Math.floor(value + 0.5);
            }
            pixels[i] = pixel(fixed(alpha*mix(part, a.opacity, b.opacity)), rgb);
        }
        // The gradient from 0 to 1, without its copies
        double[] c = f.coords;
        return (px, py) -> {
            double dx = ((double) px) + 0.5;
            double dy = ((double) py) + 0.5;
            double x = inverse[0]*dx + inverse[2]*dy + inverse[4];
            double y = inverse[1]*dx + inverse[3]*dy + inverse[5];
            double t;
            if (g.radial) {
                t = radialAt(c, x, y);
                if (Double.isNaN(t)) {
                    return 0L;
                }
            } else {
                dx = c[2] - c[0];
                dy = c[3] - c[1];
                t = ((x - c[0])*dx + (y - c[1])*dy) / (dx*dx + dy*dy);
            }
            if (Double.isNaN(t) || Double.isInfinite(t)) {
                return 0L;
            }
            if (g.spread != SVGGradient.SPREAD_PAD) {
                t -= Math.floor(t/2.0)*2.0;
                if (t > 1.0) {
                    if (g.spread == SVGGradient.SPREAD_REFLECT) {
                        t = 2.0 - t;
                    } else {
                        t -= 1.0;
                    }
                }
            }
            return pixels[(int) Math.floor(Math.max(0.0, Math.min(1.0, t))*GRADIENT_STEPS + 0.5)];
        };
    }

    private static double mix(double part, double from, double to) {
        return from + part*(to - from);
    }

    // Returns where the point is in a radial gradient, from the first of its
    // circles, 0, to the last, 1: the farthest circle it is on, or NaN for none.
    private static double radialAt(double[] c, double x, double y) {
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
        if (qa == 0.0) {
            if (qb == 0.0) {
                return Double.NaN;
            }
            double t = qc / (2.0*qb);
            return (r + t*dr >= 0.0) ? t : Double.NaN;
        }
        double root = qb*qb - qa*qc;
        if (root < 0.0) {
            return Double.NaN;
        }
        root = Math.sqrt(root);
        double low = (qb - root)/qa;
        double high = (qb + root)/qa;
        if (low > high) {
            double swapped = low;
            low = high;
            high = swapped;
        }
        if (r + high*dr >= 0.0) {
            return high;
        }
        return (r + low*dr >= 0.0) ? low : Double.NaN;
    }

    // Returns the inverse of the matrix, or null for one that is flat, or whose
    // inverse has no numbers that can be calculated with.
    static double[] inverse(double[] m) {
        if (m[0]*m[3] - m[1]*m[2] == 0.0) {
            return null;
        }
        double[] inverse = SVGGradient.inverse(m);
        for (double v : inverse) {
            if (!(Math.abs(v) <= 1e100)) {
                return null;
            }
        }
        return inverse;
    }

    // Draws the picture of an image element. Its colors are not read, only its
    // alpha.
    private void drawPicture(char[][] plane, SVGPath path) {
        if (plane.length > 1) {
            unread = true;
            return;
        }
        int alpha = fixed((double) path.fillAlpha);
        PaintAt paint = (x, y) -> pixel(alpha, 0);
        ImageData data = path.picture.data;
        if (data.alpha != null) {
            int across = data.pixelWidth;
            int down = data.pixelHeight;
            if (!spend((long) across*down)) {
                return;
            }
            Decompressor.Inflated inflated;
            try {
                inflated = Decompressor.inflateExact(data.alpha, across*down);
            } catch (Exception e) {
                return;
            }
            double[] inverse = inverse(SVGState.multiply(matrix, path.picture.matrix));
            if (!inflated.exact || inverse == null) {
                return;
            }
            byte[] samples = inflated.data;
            paint = (px, py) -> {
                double dx = ((double) px) + 0.5;
                double dy = ((double) py) + 0.5;
                double x = (inverse[0]*dx + inverse[2]*dy + inverse[4])*((double) across);
                double y = (inverse[1]*dx + inverse[3]*dy + inverse[5])*((double) down);
                int column = (int) Math.max(0.0, Math.min((double) (across - 1), Math.floor(x)));
                int row = (int) Math.max(0.0, Math.min((double) (down - 1), Math.floor(y)));
                return pixel(times(alpha, (samples[row*across + column] & 0xFF)*257), 0);
            };
        }
        fill(plane, polygons(path.operations, SVGState.IDENTITY), false, path.clips, paint);
    }

    // Draws the glyphs of a text, as their outlines. A font with no outlines, as
    // Helvetica, draws nothing here.
    private void drawText(char[][] plane, SVGPath path) {
        SVGText text = path.text;
        double[] m = text.matrix;
        double scale = Math.sqrt(Math.abs(m[0]*m[3] - m[1]*m[2]));
        for (SVGText.Run run : text.runs) {
            if (SVGText.text(run).isEmpty() || !(run.fontSize > 0f) || run.invisible) {
                continue;
            }
            for (int pass = 0; pass < 2; pass++) {
                if ((pass == 0) != run.strokeFirst) {
                    if (run.fill == Color.transparent) {
                        continue;
                    }
                    SVGText.Paint fill = (run.fillGradient != null)
                            ? text.gradient(run.fillGradient, run.fill, run.fillAlpha, 0.0, new int[1])
                            : new SVGText.Paint(run.fill, run.fillAlpha, null);
                    fillGlyphs(plane, text, run, null, path.clips,
                            paintOf(fill.color, fill.alpha, fill.gradient, run.fillPattern));
                } else if (run.stroke != Color.transparent) {
                    Pen pen = new Pen(((double) run.strokeWidth)*scale, CapStyle.BUTT, run.lineJoin,
                            (double) run.miterLimit);
                    SVGText.Paint stroke = (run.strokeGradient != null)
                            ? text.gradient(run.strokeGradient, run.stroke, run.strokeAlpha,
                                    SVGImage.strokeReach(run.strokeWidth, run.miterLimit), new int[1])
                            : new SVGText.Paint(run.stroke, run.strokeAlpha, null);
                    fillGlyphs(plane, text, run, pen, path.clips,
                            paintOf(stroke.color, stroke.alpha, stroke.gradient, run.strokePattern));
                }
            }
        }
    }

    // Fills the glyphs of a run, or strokes them with the pen: the outline of
    // each, by the matrix from it to the space of the image.
    private void fillGlyphs(char[][] plane, SVGText text, SVGText.Run run, Pen pen, List<SVGPath> clips,
            PaintAt paint) {
        Font font = run.font;
        if (font.isCoreFont || font.isCJK || font.program == null) {
            return;
        }
        GlyphOutline outline;
        try {
            outline = font.program.outlines();
        } catch (IllegalArgumentException e) {
            return;
        }
        List<SVGCurve.Letter> letters = run.letters;
        if (run.curve == null) {
            float x = run.px;
            List<String> clusters = SVGCurve.clusters(SVGText.text(run));
            letters = new ArrayList<SVGCurve.Letter>(clusters.size());
            for (int i = 0; i < clusters.size(); i++) {
                letters.add(new SVGCurve.Letter(clusters.get(i), (double) x, (double) run.py, 1.0, 0.0, 0f));
                x += run.advance(clusters, i);
            }
        }
        double size = (double) run.fontSize;
        for (SVGCurve.Letter letter : letters) {
            double[] at = SVGState.multiply(text.matrix, new double[] {
                    letter.cos, letter.sin, -letter.sin, letter.cos, letter.x, letter.y});
            double along = 0.0;
            for (int i = 0; i < letter.text.length(); ) {
                int c = letter.text.codePointAt(i);
                i += Character.charCount(c);
                if (Font.isJoinerOrRLM(c) || c == 0xFEFF || Font.isIgnorable(c)) {
                    continue;
                }
                int gid = Page.glyphOf(font, c);
                List<PathOp> operations = glyph(font, outline, gid);
                if (!operations.isEmpty()) {
                    double[] m = SVGState.multiply(at, SVGState.multiply(
                            new double[] {size, 0, 0, -size, along, 0}, outline.matrixOf(gid)));
                    fill(plane, (pen != null) ? strokes(operations, m, pen) : polygons(operations, m),
                            false, clips, paint);
                }
                along += ((double) font.advanceWidthOf(c))*size / (double) font.unitsPerEm;
            }
        }
    }

    // Returns the outline of the glyph, in the units of its font.
    private List<PathOp> glyph(Font font, GlyphOutline outline, int gid) {
        Map<Integer, List<PathOp>> read = glyphs.get(font);
        if (read == null) {
            read = new HashMap<Integer, List<PathOp>>();
            glyphs.put(font, read);
        }
        List<PathOp> operations = read.get(gid);
        if (operations != null) {
            return operations;
        }
        SVGImage.ShapeBuilder b = new SVGImage.ShapeBuilder();
        String path;
        try {
            path = outline.outline(gid).operators;
        } catch (IllegalArgumentException e) {
            path = "";      // Damaged
        }
        double[] n = new double[6];
        int count = 0;
        // The contours are written to be filled, which closes them. A stroke has
        // their last line only when they are closed here.
        StringTokenizer tokens = new StringTokenizer(path);
        while (tokens.hasMoreTokens()) {
            String token = tokens.nextToken();
            if (token.equals("m")) {
                if (!b.operations.isEmpty()) {
                    b.closePath();
                }
                b.moveTo(n[0], n[1]);
            } else if (token.equals("l")) {
                b.lineTo(n[0], n[1]);
            } else if (token.equals("c")) {
                b.curveTo(n[0], n[1], n[2], n[3], n[4], n[5]);
            } else {
                n[count++] = Double.parseDouble(token);
                continue;
            }
            count = 0;
        }
        if (!b.operations.isEmpty()) {
            b.closePath();
        }
        read.put(gid, b.operations);
        return b.operations;
    }

    // A subpath as points: x, y, x, y and so on.
    private static final class Points {
        double[] xy = new double[16];
        boolean[] corner = new boolean[8];  // The point is one of the path, not one between those of a curve
        int count = 0;
        boolean closed = false;

        void add(double x, double y, boolean corner) {
            if (count == this.corner.length) {
                xy = Arrays.copyOf(xy, 4*count);
                this.corner = Arrays.copyOf(this.corner, 2*count);
            }
            xy[2*count] = x;
            xy[2*count + 1] = y;
            this.corner[count++] = corner;
        }
    }

    // Polygons in pixels, one after the other in one array.
    private static final class Polygons {
        double[] xy = new double[64];
        int[] ends = new int[8];    // The end of each in the array
        int length = 0;
        int count = 0;

        void add(double[] points, int length) {
            if (this.length + length > xy.length) {
                xy = Arrays.copyOf(xy, Math.max(2*xy.length, this.length + length));
            }
            System.arraycopy(points, 0, xy, this.length, length);
            this.length += length;
            if (count == ends.length) {
                ends = Arrays.copyOf(ends, 2*count);
            }
            ends[count++] = this.length;
        }
    }

    // Adds the point to the subpath, which starts at the last point when there is
    // none, and returns the subpath.
    private Points add(Points current, double[] last, double x, double y, boolean corner) {
        if (current == null) {
            current = new Points();
            current.add(last[0], last[1], true);
        }
        if (spend(1)) {
            current.add(x, y, corner);
        }
        return current;
    }

    private static double[] at(double[] m, float x, float y) {
        return new double[] {
            m[0]*((double) x) + m[2]*((double) y) + m[4],
            m[1]*((double) x) + m[3]*((double) y) + m[5]};
    }

    // Hands each subpath of the operations as points, the matrix taking them to
    // the space of the image.
    private void flatten(List<PathOp> operations, double[] m, Consumer<Points> each) {
        Points current = null;
        double[] last = {0.0, 0.0};
        for (PathOp op : operations) {
            double[] to = at(m, op.x, op.y);
            if (op.cmd == 'M') {
                if (current != null) {
                    each.accept(current);
                    current = null;
                }
                last = to;
            } else if (op.cmd == 'L') {
                current = add(current, last, to[0], to[1], true);
                last = to;
            } else if (op.cmd == 'C') {
                double[] p1 = at(m, op.x1, op.y1);
                double[] p2 = at(m, op.x2, op.y2);
                // How far the curve is from its chords, in pixels
                double bend = 0.0;
                for (int k = 0; k < 2; k++) {
                    bend = Math.max(bend, Math.abs(last[k] - 2.0*p1[k] + p2[k]));
                    bend = Math.max(bend, Math.abs(p1[k] - 2.0*p2[k] + to[k]));
                }
                if (!(bend <= MAX_COORDINATE)) {    // Not finite too: it is left out, in coverage
                    bend = 0.0;
                }
                int steps = (int) Math.max(1.0, Math.min(64.0, Math.ceil(Math.sqrt(bend*scale*8.0))));
                for (int i = 1; i < steps; i++) {
                    double t = ((double) i)/((double) steps);
                    double px = SVGCurve.cubicAt(last[0], p1[0], p2[0], to[0], t)[0];
                    double py = SVGCurve.cubicAt(last[1], p1[1], p2[1], to[1], t)[0];
                    current = add(current, last, px, py, false);
                }
                current = add(current, last, to[0], to[1], true);
                last = to;
            } else if (op.cmd == 'Z' && current != null) {
                current.closed = true;
                last = new double[] {current.xy[0], current.xy[1]};
                each.accept(current);
                current = null;
            }
        }
        if (current != null) {
            each.accept(current);
        }
    }

    // Returns the polygons that a fill of the operations is, in pixels.
    private Polygons polygons(List<PathOp> operations, double[] m) {
        Polygons polygons = new Polygons();
        flatten(operations, m, subpath -> {
            toPixels(subpath.xy, 2*subpath.count);
            polygons.add(subpath.xy, 2*subpath.count);
        });
        return polygons;
    }

    // Takes the points from the space of the image to the pixels.
    private void toPixels(double[] points, int length) {
        double[] m = matrix;
        for (int i = 0; i < length; i += 2) {
            double x = points[i];
            double y = points[i + 1];
            points[i] = m[0]*x + m[2]*y + m[4];
            points[i + 1] = m[1]*x + m[3]*y + m[5];
        }
    }

    // What a path is stroked with, in the space of the image.
    private static final class Pen {
        final double width;
        final CapStyle lineCap;
        final JoinStyle lineJoin;
        final double miterLimit;
        double[] dashes = null;
        double phase = 0.0;

        Pen(double width, CapStyle lineCap, JoinStyle lineJoin, double miterLimit) {
            this.width = width;
            this.lineCap = lineCap;
            this.lineJoin = lineJoin;
            this.miterLimit = miterLimit;
        }
    }

    // Returns the polygons that a stroke of the operations is, all of them the
    // same way round: a rectangle for each line, and its joins and its caps.
    private Polygons strokes(List<PathOp> operations, double[] m, Pen pen) {
        Polygons polygons = new Polygons();
        double half = pen.width / 2.0;
        if (!(half > 0.0) || Double.isInfinite(half)) {
            return polygons;
        }
        flatten(operations, m, subpath -> dashed(pen, subpath, line -> strokeLine(polygons, pen, half, line)));
        return polygons;
    }

    // Adds the polygon of the points, in the space of the image.
    private void addPolygon(Polygons polygons, int length, double... points) {
        if (!spend(32L*length)) {   // 64 for each point, for its edges too
            return;
        }
        toPixels(points, length);
        double area = 0.0;
        for (int i = 0; i < length; i += 2) {
            int next = (i + 2) % length;
            area += points[i]*points[next + 1] - points[next]*points[i + 1];
        }
        if (area < 0.0) {
            for (int i = 0, k = length - 2; i < k; i += 2, k -= 2) {
                double x = points[i];
                double y = points[i + 1];
                points[i] = points[k];
                points[i + 1] = points[k + 1];
                points[k] = x;
                points[k + 1] = y;
            }
        }
        polygons.add(points, length);
    }

    private void addRound(Polygons polygons, double half, double x, double y) {
        SVGImage.ShapeBuilder b = new SVGImage.ShapeBuilder();
        b.ellipse(x, y, half, half);
        flatten(b.operations, SVGState.IDENTITY, subpath -> addPolygon(polygons, 2*subpath.count, subpath.xy));
    }

    private void strokeLine(Polygons polygons, Pen pen, double half, Points line) {
        if (spent || !spend(16L*line.count)) {
            return;
        }
        // The points that are not where the one before is
        double[] xy = line.xy;
        boolean[] corner = line.corner;
        int points = 1;
        for (int i = 1; i < line.count; i++) {
            if (xy[2*i] != xy[2*points - 2] || xy[2*i + 1] != xy[2*points - 1]) {
                xy[2*points] = xy[2*i];
                xy[2*points + 1] = xy[2*i + 1];
                corner[points++] = corner[i];
            }
        }
        if (line.closed && points > 1 && xy[2*points - 2] == xy[0] && xy[2*points - 1] == xy[1]) {
            points--;
        }
        if (points < 2) {
            double x = xy[0];
            double y = xy[1];
            if (pen.lineCap == CapStyle.ROUND) {
                addRound(polygons, half, x, y);
            } else if (pen.lineCap == CapStyle.PROJECTING_SQUARE) {
                addPolygon(polygons, 8, x - half, y - half, x + half, y - half,
                        x + half, y + half, x - half, y + half);
            }
            return;
        }
        int count = line.closed ? points : points - 1;
        double firstX = 0.0;
        double firstY = 0.0;
        double beforeX = 0.0;
        double beforeY = 0.0;
        for (int i = 0; i < count; i++) {
            int k = (i + 1) % points;
            double px = xy[2*i];
            double py = xy[2*i + 1];
            double qx = xy[2*k];
            double qy = xy[2*k + 1];
            // The unit vector from one point to the next
            double length = SVGCurve.distance(qx - px, qy - py);
            double dx = (qx - px)/length;
            double dy = (qy - py)/length;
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
            // Each that far along the direction and to the side of it
            addPolygon(polygons, 8,
                    px + dx*start - dy*-half, py + dy*start + dx*-half,
                    qx + dx*end - dy*-half, qy + dy*end + dx*-half,
                    qx + dx*end - dy*half, qy + dy*end + dx*half,
                    px + dx*start - dy*half, py + dy*start + dx*half);
            if (i == 0) {
                firstX = dx;
                firstY = dy;
            } else {
                join(polygons, pen, half, px, py, beforeX, beforeY, dx, dy, corner[i]);
            }
            beforeX = dx;
            beforeY = dy;
        }
        if (line.closed) {
            join(polygons, pen, half, xy[0], xy[1], beforeX, beforeY, firstX, firstY, true);
        } else if (pen.lineCap == CapStyle.ROUND) {
            addRound(polygons, half, xy[0], xy[1]);
            addRound(polygons, half, xy[2*points - 2], xy[2*points - 1]);
        }
    }

    // Adds the join at the point of the lines in the directions a and b.
    private void join(Polygons polygons, Pen pen, double half, double x, double y,
            double ax, double ay, double bx, double by, boolean corner) {
        double turn = ax*by - ay*bx;
        double cos = ax*bx + ay*by;
        if (turn == 0.0 && cos > 0.0) {
            return;
        }
        if (corner && pen.lineJoin == JoinStyle.ROUND) {
            addRound(polygons, half, x, y);
            return;
        }
        double side = (turn > 0.0) ? -half : half;      // The outside of the turn
        double x1 = x + ax*0.0 - ay*side;
        double y1 = y + ay*0.0 + ax*side;
        double x2 = x + bx*0.0 - by*side;
        double y2 = y + by*0.0 + bx*side;
        // The length of the miter to the width is 1 / sin(angle / 2)
        double square = (1.0 + cos)/2.0;
        if (corner && pen.lineJoin == JoinStyle.MITER && square > 0.0
                && 1.0/square <= pen.miterLimit*pen.miterLimit) {
            double reach = half*Math.abs(turn) / (1.0 + cos);
            addPolygon(polygons, 8, x, y, x1, y1, x1 + ax*reach - ay*0.0, y1 + ay*reach + ax*0.0, x2, y2);
            return;
        }
        addPolygon(polygons, 6, x, y, x1, y1, x2, y2);
    }

    // Hands each of the dashes of a subpath in turn, so that they are not all
    // kept.
    private final class Dashes {
        final double[] dashes;
        final double sum;
        final Consumer<Points> each;
        int index = 0;
        double left;        // Of the dash or the gap
        Points dash = null;

        Dashes(double[] dashes, double sum, double phase, Consumer<Points> each) {
            this.dashes = dashes;
            this.sum = sum;
            this.each = each;
            left = phase - Math.floor(phase/sum)*sum;
            while (left >= dashes[index]) {
                left -= dashes[index];
                index = (index + 1) % dashes.length;
            }
            left = dashes[index] - left;
        }

        boolean isDrawn() {
            return index % 2 == 0;
        }

        void next() {
            index = (index + 1) % dashes.length;
            left = dashes[index];
        }

        void begin(double x, double y) {
            end();
            dash = new Points();
            dash.add(x, y, true);
        }

        void end() {
            if (dash != null) {
                each.accept(dash);
                dash = null;
            }
        }

        // Goes that far along a line without its dashes.
        void skip(double distance) {
            distance -= Math.floor(distance/sum)*sum;
            while (distance > left && spend(1)) {
                distance -= left;
                next();
            }
            left -= distance;
        }
    }

    // Hands each of the dashes of the subpath, or the subpath itself without
    // dashes, or with ones too short to be seen.
    private void dashed(Pen pen, Points subpath, Consumer<Points> each) {
        double sum = 0.0;
        if (pen.dashes != null) {
            for (double length : pen.dashes) {
                sum += length;
            }
        }
        if (pen.dashes == null || !(sum*scale >= 0.5)) {
            each.accept(subpath);
            return;
        }
        if (subpath.closed) {
            subpath.add(subpath.xy[0], subpath.xy[1], true);
        }
        double[] xy = subpath.xy;
        Dashes d = new Dashes(pen.dashes, sum, pen.phase, each);
        if (d.isDrawn()) {
            d.begin(xy[0], xy[1]);
        }
        SVGBox near = new SVGBox(0.0, 0.0, (double) width, (double) height);
        double[] inverse = inverse(matrix);
        if (inverse != null) {
            double reach = pen.width*Math.max(1.0, pen.miterLimit);
            near = near.around(inverse).wider(reach, reach);
        }
        for (int i = 1; i < subpath.count; i++) {
            double px = xy[2*i - 2];
            double py = xy[2*i - 1];
            double qx = xy[2*i];
            double qy = xy[2*i + 1];
            double length = SVGCurve.distance(qx - px, qy - py);
            // The part of the line that is near the pixels
            double[] part = near.along(px, py, qx, qy);
            double t0 = part[0];
            double t1 = part[1];
            if (!(t0 < t1)) {
                d.skip(length);
                if (d.isDrawn()) {
                    d.begin(qx, qy);
                }
                continue;
            }
            double at = t0*length;
            if (t0 > 0.0) {
                d.skip(at);
                if (d.isDrawn()) {
                    d.begin(px + t0*(qx - px), py + t0*(qy - py));
                }
            }
            double end = t1*length;
            while (end - at > d.left && spend(256)) {
                at += d.left;
                double t = at/length;
                double x = px + t*(qx - px);
                double y = py + t*(qy - py);
                if (d.isDrawn()) {
                    d.dash.add(x, y, true);
                }
                d.next();
                if (d.isDrawn()) {
                    d.begin(x, y);
                }
            }
            d.left -= end - at;
            if (t1 < 1.0) {
                if (d.isDrawn()) {
                    d.dash.add(px + t1*(qx - px), py + t1*(qy - py), true);
                }
                d.skip(length - end);
                if (d.isDrawn()) {
                    d.begin(qx, qy);
                }
            } else if (d.isDrawn()) {
                d.dash.add(qx, qy, subpath.corner[i]);
            }
        }
        d.end();
    }

    // How much of each pixel polygons cover, of the box of pixels they are in.
    private static final class Cover {
        char[] values;
        int x;
        int y;
        int width;
        int height;
    }

    // Returns how much of each pixel the polygons cover, or null for none.
    private Cover coverage(Polygons polygons, boolean evenOdd) {
        if (spent) {
            return null;    // Nothing is drawn, and the polygons can be many
        }
        // The sides of the polygons, from their tops to their bottoms: the rows
        // each crosses, the last not, its x in the row, and how far that moves
        int most = polygons.length/2;
        int[] froms = new int[most];
        int[] tos = new int[most];
        double[] xs = new double[most];
        double[] steps = new double[most];
        boolean[] ups = new boolean[most];
        int count = 0;
        double left = Double.POSITIVE_INFINITY;
        double right = Double.NEGATIVE_INFINITY;
        int top = height*ROWS;
        int bottom = 0;
        long work = 0;
        double[] xy = polygons.xy;
        int first = 0;
        for (int n = 0; n < polygons.count; n++) {
            int end = polygons.ends[n];
            for (int i = first; i < end; i += 2) {
                double px = xy[i];
                double py = xy[i + 1];
                if (!(Math.abs(px) <= MAX_COORDINATE && Math.abs(py) <= MAX_COORDINATE)) {
                    return null;    // As a path that a PDF cannot hold is not drawn
                }
                int k = (i + 2 == end) ? first : i + 2;
                double qx = xy[k];
                double qy = xy[k + 1];
                boolean up = py > qy;
                if (up) {
                    double x = px;
                    double y = py;
                    px = qx;
                    py = qy;
                    qx = x;
                    qy = y;
                }
                left = Math.min(left, Math.min(px, qx));
                right = Math.max(right, Math.max(px, qx));
                // The rows whose middle it crosses
                int from = rowOf(py);
                int to = rowOf(qy);
                if (from >= to) {
                    continue;
                }
                double step = (qx - px)/(qy - py);
                froms[count] = from;
                tos[count] = to;
                xs[count] = px + ((((double) from) + 0.5)/ROWS - py)*step;
                steps[count] = step/ROWS;
                ups[count++] = up;
                top = Math.min(top, from);
                bottom = Math.max(bottom, to);
                work += to - from;
            }
            first = end;
        }
        if (count == 0) {
            return null;
        }
        int x0 = (int) Math.max(0.0, Math.min((double) width, Math.floor(left)));
        int x1 = (int) Math.max(0.0, Math.min((double) width, Math.ceil(right)));
        Cover cover = new Cover();
        cover.x = x0;
        cover.y = top/ROWS;
        cover.width = x1 - x0;
        cover.height = (bottom + ROWS - 1)/ROWS - cover.y;
        if (x0 >= x1 || !spend(work + (long) cover.width*cover.height)) {
            return null;
        }
        // The sides by the rows they start in, in their order
        int[] starts = new int[bottom - top + 1];
        for (int i = 0; i < count; i++) {
            starts[froms[i] - top + 1]++;
        }
        for (int i = 1; i < starts.length; i++) {
            starts[i] += starts[i - 1];
        }
        int[] order = new int[count];
        for (int i = 0; i < count; i++) {
            order[starts[froms[i] - top]++] = i;
        }
        int[] sums = new int[cover.width*cover.height];
        int[] active = new int[Math.min(count, 16)];
        int crossing = 0;
        int next = 0;
        for (int row = top; row < bottom; row++) {
            int kept = 0;
            for (int i = 0; i < crossing; i++) {
                int edge = active[i];
                if (tos[edge] > row) {
                    xs[edge] += steps[edge];
                    active[kept++] = edge;
                }
            }
            crossing = kept;
            while (next < count && froms[order[next]] == row) {
                if (crossing == active.length) {
                    active = Arrays.copyOf(active, 2*crossing);
                }
                active[crossing++] = order[next++];
            }
            // Nearly in order already, or else sorted, which comes to the same order
            long moves = 0;
            for (int i = 1; i < crossing && moves <= 8L*crossing; i++) {
                int edge = active[i];
                double x = xs[edge];
                int k = i;
                while (k > 0 && x < xs[active[k - 1]]) {
                    active[k] = active[k - 1];
                    k--;
                }
                active[k] = edge;
                moves += i - k;
            }
            if (moves > 8L*crossing) {
                if (!spend(32L*crossing)) {
                    return null;
                }
                active = sorted(active, crossing, xs);
            }
            int line = (row/ROWS - cover.y)*cover.width;
            int winding = 0;
            for (int i = 0; i + 1 < crossing; i++) {
                winding += ups[active[i]] ? -1 : 1;
                if (winding != 0 && (!evenOdd || (winding & 1) != 0)) {
                    addRow(sums, line, cover.width, xs[active[i]] - (double) x0, xs[active[i + 1]] - (double) x0);
                }
            }
        }
        cover.values = new char[sums.length];
        for (int i = 0; i < sums.length; i++) {
            cover.values[i] = (char) Math.min(ONE, sums[i]);
        }
        return cover;
    }

    // Returns the sides in the order of their x, those of the same x in the order
    // they are in.
    private static int[] sorted(int[] active, int count, double[] xs) {
        int[] from = active;
        int[] to = new int[active.length];
        for (int size = 1; size < count; size *= 2) {
            for (int start = 0; start < count; start += 2*size) {
                int middle = Math.min(start + size, count);
                int end = Math.min(start + 2*size, count);
                int a = start;
                int b = middle;
                for (int i = start; i < end; i++) {
                    to[i] = (b == end || a < middle && xs[from[a]] <= xs[from[b]]) ? from[a++] : from[b++];
                }
            }
            int[] merged = to;
            to = from;
            from = merged;
        }
        return from;
    }

    // Returns the first row whose middle is at y or below it.
    private int rowOf(double y) {
        return (int) Math.max(0.0, Math.min((double) (height*ROWS), Math.ceil(y*ROWS - 0.5)));
    }

    // Adds what a row of pixels has from one x to another, in 256ths of a pixel,
    // each a part of the ROWS rows that are together one.
    private static void addRow(int[] sums, int line, int width, double from, double to) {
        final int part = (ONE + 1)/ROWS/256;
        double limit = (double) width;
        int a = (int) Math.floor(Math.max(0.0, Math.min(limit, from))*256.0 + 0.5);
        int b = (int) Math.floor(Math.max(0.0, Math.min(limit, to))*256.0 + 0.5);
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

    // Fills the polygons with the paint, inside the clip paths.
    private void fill(char[][] plane, Polygons polygons, boolean evenOdd, List<SVGPath> clips, PaintAt paint) {
        Cover cover = coverage(polygons, evenOdd);
        if (cover == null) {
            return;
        }
        int count = (clips == null) ? 0 : clips.size();
        for (int n = Math.min(outerClips, count); n < count; n++) {
            char[] inside = clipCover(clips.get(n));
            if (!spend((long) cover.width*cover.height)) {
                return;
            }
            for (int y = 0; y < cover.height; y++) {
                int row = (cover.y + y)*width + cover.x;
                int own = y*cover.width;
                for (int x = 0; x < cover.width; x++) {
                    cover.values[own + x] = (char) times(cover.values[own + x], inside[row + x]);
                }
            }
        }
        char[] alphas = plane[0];
        for (int i = 0; i < cover.values.length; i++) {
            int value = cover.values[i];
            if (value == 0) {
                continue;
            }
            int x = cover.x + i % cover.width;
            int y = cover.y + i / cover.width;
            long pixel = paint.at(x, y);
            int alpha = times((int) (pixel >>> 32), value);
            int rgb = (int) pixel;
            int at = y*width + x;
            int rest = ONE - alpha;
            alphas[at] = (char) (times(alphas[at], rest) + alpha);
            for (int k = 1; k < plane.length; k++) {
                int part = (rgb >> (24 - 8*k) & 0xFF)*257;
                plane[k][at] = (char) Math.min(ONE, times(plane[k][at], rest) + times(part, alpha));
            }
        }
    }

    // Returns how much of each pixel is inside the clip path, read once.
    private char[] clipCover(SVGPath clip) {
        char[] inside = clips.get(clip);
        if (inside != null) {
            return inside;
        }
        char[][] plane = newPlane(false);
        PaintAt paint = solid(Color.black, 1.0);
        if (clip.parts == null || clip.parts.isEmpty()) {
            fill(plane, polygons(clip.operations, SVGState.IDENTITY), clip.evenOdd, null, paint);
        } else {
            for (SVGPath part : clip.parts) {
                for (SVGText.Run run : part.text.runs) {
                    if (run.clips()) {
                        fillGlyphs(plane, part.text, run, null, null, paint);
                    }
                }
            }
        }
        clips.put(clip, plane[0]);
        return plane[0];
    }

    // Returns the pixels of the plane, drawn once.
    char[][] drawnPlane(SVGFilter.Plane plane, List<SVGPath> paths, boolean colored) {
        Map<SVGFilter.Plane, char[][]> planes = colored ? drawnColored : drawn;
        char[][] result = planes.get(plane);
        if (result != null) {
            return result;
        }
        result = newPlane(colored);
        planes.put(plane, result);
        char[][] a = (plane.a != null) ? drawnPlane(plane.a, paths, colored) : null;
        char[][] b = (plane.b != null) ? drawnPlane(plane.b, paths, false) : null;
        if (spent) {
            return result;
        }
        // How far, in pixels: the pixels are upright in the space of the filter
        double dx = plane.x*unit[0];
        double dy = plane.y*unit[1];
        int size = width*height;
        switch (plane.kind) {
        case SVGFilter.Plane.SOURCE:
            draw(result, paths);
            break;
        case SVGFilter.Plane.FLOOD:
            Arrays.fill(result[0], (char) ONE);
            break;
        case SVGFilter.Plane.OFFSET:
            shift(result, a, dx, dy);
            break;
        case SVGFilter.Plane.BLUR:
            for (int k = 0; k < a.length; k++) {
                System.arraycopy(a[k], 0, result[k], 0, size);
            }
            if (colored && plane.linear) {
                convert(result, true);
            }
            for (char[] channel : result) {
                blur(channel, dx, dy);
            }
            if (colored && plane.linear) {
                convert(result, false);
            }
            break;
        case SVGFilter.Plane.SPREAD:
            for (int k = 0; k < a.length; k++) {
                System.arraycopy(a[k], 0, result[k], 0, size);
                spread(result[k], dx, dy, plane.k[0] != 0.0);
            }
            break;
        case SVGFilter.Plane.SCALE:
            scalePlane(result, a, plane.k[0], plane.k[1]*ONE);
            break;
        case SVGFilter.Plane.IN:
        case SVGFilter.Plane.OUT:
            for (int k = 0; k < a.length; k++) {
                for (int i = 0; i < size; i++) {
                    int by = b[0][i];
                    if (plane.kind == SVGFilter.Plane.OUT) {
                        by = ONE - by;
                    }
                    result[k][i] = (char) times(a[k][i], by);
                }
            }
            break;
        case SVGFilter.Plane.ARITHMETIC:
            double[] k = plane.k;
            for (int i = 0; i < size; i++) {
                double va = ((double) a[0][i])/ONE;
                double vb = ((double) b[0][i])/ONE;
                result[0][i] = (char) fixed(k[0]*va*vb + k[1]*va + k[2]*vb + k[3]);
            }
            break;
        default:
            break;
        }
        return result;
    }

    // Sets the alpha to k times that of the plane plus c, and the colors, which
    // are times the alpha, to match.
    private static void scalePlane(char[][] to, char[][] from, double k, double c) {
        for (int i = 0; i < from[0].length; i++) {
            double scaled = Math.floor(((double) from[0][i])*k + c + 0.5);
            to[0][i] = (char) (int) Math.max(0.0, Math.min((double) ONE, scaled));
        }
        for (int n = 1; n < from.length; n++) {
            for (int i = 0; i < from[n].length; i++) {
                int alpha = from[0][i];
                if (alpha > 0) {
                    to[n][i] = (char) Math.min(ONE, ((long) from[n][i]*(long) to[0][i] + alpha/2)/alpha);
                }
            }
        }
    }

    // Copies the plane moved by whole pixels.
    private void shift(char[][] to, char[][] from, double dx, double dy) {
        int moveX = (int) Math.floor(Math.max(-1e6, Math.min(1e6, dx)) + 0.5);
        int moveY = (int) Math.floor(Math.max(-1e6, Math.min(1e6, dy)) + 0.5);
        int first = Math.max(0, moveX);
        int last = Math.min(width, width + moveX);
        if (first >= last) {
            return;
        }
        for (int k = 0; k < from.length; k++) {
            for (int y = Math.max(0, moveY); y < Math.min(height, height + moveY); y++) {
                System.arraycopy(from[k], (y - moveY)*width + first - moveX, to[k], y*width + first, last - first);
            }
        }
    }

    // Takes the colors of the plane from sRGB to linear RGB, or back.
    private static void convert(char[][] plane, boolean linear) {
        for (int i = 0; i < plane[0].length; i++) {
            long a = plane[0][i];
            if (a == 0) {
                continue;
            }
            for (int k = 1; k < plane.length; k++) {
                long value = Math.min(ONE, (((long) plane[k][i])*ONE + a/2)/a);     // Not times the alpha
                if (linear) {
                    value = SVGFilter.LINEARIZED[(int) ((value + 128)/257)];
                } else {
                    value = SVGFilter.fromLinear((int) value)*257;
                }
                plane[k][i] = (char) ((value*a + ONE/2)/ONE);
            }
        }
    }

    // Blurs the channel by a standard deviation of so many pixels across and
    // down: the mean of a box of pixels around each, three times, as SVG says a
    // blur is near enough (Filter Effects, 9.12).
    private void blur(char[] channel, double across, double down) {
        char[] line = new char[Math.max(width, height)];
        for (int[] box : boxes(across, width)) {
            if (!spend(channel.length)) {
                return;
            }
            for (int y = 0; y < height; y++) {
                boxBlur(line, width, channel, y*width, 1, box[0], box[1]);
                System.arraycopy(line, 0, channel, y*width, width);
            }
        }
        for (int[] box : boxes(down, height)) {
            if (!spend(channel.length)) {
                return;
            }
            for (int x = 0; x < width; x++) {
                boxBlur(line, height, channel, x, width, box[0], box[1]);
                for (int y = 0; y < height; y++) {
                    channel[y*width + x] = line[y];
                }
            }
        }
    }

    // Returns the three boxes of a blur, how many pixels before each and after
    // it, or none for a blur of nothing.
    private static int[][] boxes(double deviation, int size) {
        // 3 * sqrt(2 * pi) / 4
        int d = (int) Math.floor(Math.min(deviation*1.8799712059732503 + 0.5, (double) (2*size + 1)));
        if (d < 2) {
            return new int[0][];
        }
        int half = d/2;
        if (d % 2 == 1) {
            return new int[][] {{half, half}, {half, half}, {half, half}};
        }
        return new int[][] {{half, half - 1}, {half - 1, half}, {half, half}};
    }

    // Sets each pixel to the mean of those in the box around it, those past the
    // ends being none.
    private static void boxBlur(char[] to, int length, char[] from, int offset, int stride, int before, int after) {
        long size = before + after + 1;
        long sum = 0;
        for (int i = 0; i < Math.min(after, length); i++) {
            sum += from[offset + i*stride];
        }
        for (int i = 0; i < length; i++) {
            if (i + after < length) {
                sum += from[offset + (i + after)*stride];
            }
            if (i - before - 1 >= 0) {
                sum -= from[offset + (i - before - 1)*stride];
            }
            to[i] = (char) ((sum + size/2)/size);
        }
    }

    // Sets each pixel to the most of those so many pixels around it, or, to
    // shrink what is drawn, to the least.
    private void spread(char[] channel, double across, double down, boolean shrink) {
        if (!spend(4L*channel.length)) {
            return;
        }
        char[] line = new char[Math.max(width, height)];
        for (int y = 0; y < height; y++) {
            spreadLine(line, channel, y*width, 1, width, across, shrink);
        }
        for (int x = 0; x < width; x++) {
            spreadLine(line, channel, x, width, height, down, shrink);
        }
    }

    private static void spreadLine(char[] line, char[] channel, int offset, int stride, int size, double radius,
            boolean shrink) {
        int reach = (int) Math.floor(Math.min(radius, (double) size) + 0.5);
        if (reach > 0) {
            extreme(line, size, channel, offset, stride, reach, shrink);
            for (int i = 0; i < size; i++) {
                channel[offset + i*stride] = line[i];
            }
        }
    }

    // Sets each pixel to the most, or the least, of those within reach of it.
    // Those that can still be it are kept in order in a queue.
    private static void extreme(char[] to, int length, char[] from, int offset, int stride, int reach,
            boolean least) {
        int[] queue = new int[length + 2*reach];
        int[] values = new int[length + 2*reach];
        int head = 0;
        int tail = 0;
        for (int i = -reach; i < length + reach; i++) {
            int value = (i >= 0 && i < length) ? from[offset + i*stride] : 0;   // Past the ends there is nothing
            if (least) {
                value = ONE - value;
            }
            while (tail > head && values[tail - 1] <= value) {
                tail--;
            }
            queue[tail] = i;
            values[tail++] = value;
            if (queue[head] < i - 2*reach) {
                head++;
            }
            int at = i - reach;
            if (at >= 0) {
                to[at] = (char) (least ? ONE - values[head] : values[head]);
            }
        }
    }

    // Returns the plane as a picture: its alpha the soft mask of one color or of
    // its own, or null when there is nothing in it.
    ImageData picture(char[][] plane, int color) {
        byte[] alpha = new byte[plane[0].length];
        boolean drawn = false;
        for (int i = 0; i < alpha.length; i++) {
            alpha[i] = (byte) ((plane[0][i] + 128)/257);
            drawn = drawn || alpha[i] != 0;
        }
        if (!drawn) {
            return null;
        }
        if (plane.length == 1) {
            // A palette of the color alone
            byte[] palette = {(byte) (color >> 16), (byte) (color >> 8), (byte) color};
            return new ImageData(width, height, deflated(new byte[(width + 7)/8*height]), deflated(alpha), palette, 1);
        }
        byte[] pixels = new byte[3*alpha.length];
        for (int i = 0; i < alpha.length; i++) {
            if (alpha[i] == 0) {
                continue;
            }
            long a = plane[0][i];
            for (int k = 0; k < 3; k++) {
                pixels[3*i + k] = (byte) Math.min(255, (((long) plane[k + 1][i])*255 + a/2)/a);
            }
        }
        return new ImageData(width, height, deflated(pixels), deflated(alpha), null, 8);
    }

    // Returns the bytes compressed, as those of a PNG are.
    static byte[] deflated(byte[] data) {
        Compressor.ImageWriter writer = new Compressor.ImageWriter();
        writer.write(data);
        return writer.toByteArray();
    }
}   // End of SVGRaster.java
