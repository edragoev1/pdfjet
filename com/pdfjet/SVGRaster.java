/*
 * SVGRaster.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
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
    static final int ONE = 65535;

    // The most that is done for the filters of an image, about the pixels of all
    // their planes and the edges that cross the rows of these.
    static final long MAX_WORK = 1000000000;

    // How many pixels across and down the mean of a tile is taken of.
    private static final int MEAN_SIZE = 32;

    // How many colors a gradient is drawn in here.
    private static final int GRADIENT_STEPS = 1024;

    // How many tables of them are kept, and how many patterns of the texts.
    private static final int MAX_TABLES = 256;

    // The most pixels across and down of a tile drawn here, and the most cells of
    // a pattern that are drawn one by one.
    private static final int MAX_TILE = 1024;
    private static final int MAX_SHOWN_CELLS = 9;

    // How many clip paths are kept, drawn, and how many patterns.
    private static final int MAX_CLIP_PLANES = 8;

    // How many pixels of a picture that is made smaller are read for one, across
    // and down.
    private static final int PICTURE_GRID = 8;

    // The work of a glyph besides its points and pixels.
    private static final int GLYPH_COST = 2000;

    // How many rows of a pixel its coverage is measured in.
    private static final int ROWS = 4;

    // The farthest point of what is drawn here, in pixels.
    private static final double MAX_COORDINATE = 1e9;

    final SVGImage image;
    final int width;
    final int height;
    double[] matrix;            // From the space of the image to the pixels
    double scale;               // Of a length by it, on average
    final double[] unit;        // Pixels in a unit of the space of the filter
    int outerClips;             // The clip paths the element is in, which clip what the filter draws
    private Map<SVGPath, char[]> clips = new IdentityHashMap<SVGPath, char[]>();
    Map<Font, Map<Integer, List<PathOp>>> glyphs = new IdentityHashMap<Font, Map<Integer, List<PathOp>>>();
    // The planes drawn, of their alpha and in colors
    private final Map<SVGFilter.Plane, char[][]> drawn = new IdentityHashMap<SVGFilter.Plane, char[][]>();
    private final Map<SVGFilter.Plane, char[][]> drawnColored = new IdentityHashMap<SVGFilter.Plane, char[][]>();
    int maxTile = 0;            // The most pixels across and down of the tile of a pattern
    int nested = 0;             // How many filters it is in the raster of
    // The paints of the patterns, null for one so small that its mean is drawn
    private Map<List<Object>, PaintAt> tiles = new HashMap<List<Object>, PaintAt>();
    boolean unread = false;     // A picture is drawn in colors, which are not read
    boolean spent = false;      // The image has more to draw than MAX_WORK

    SVGRaster(SVGImage image, int width, int height, double[] matrix, double scale, double[] unit, int outerClips) {
        this.image = image;
        this.width = width;
        this.height = height;
        this.matrix = matrix;
        this.scale = scale;
        this.unit = unit;
        this.outerClips = outerClips;
    }

    // A raster of no pixels, for the mean of a pattern.
    SVGRaster(SVGImage image) {
        this(image, 0, 0, SVGState.IDENTITY, 1.0, new double[] {0.0, 0.0}, 0);
    }

    // Returns the raster with another matrix and another scale, and what is drawn
    // for it already.
    private SVGRaster with(double[] matrix, double scale) {
        SVGRaster copied = new SVGRaster(image, width, height, matrix, scale, unit, outerClips);
        copied.clips = clips;
        copied.glyphs = glyphs;
        copied.tiles = tiles;
        copied.maxTile = maxTile;
        copied.nested = nested;
        copied.unread = unread;
        copied.spent = spent;
        return copied;
    }

    // Returns the raster with another matrix, for what has clip paths of its own.
    SVGRaster apart(double[] matrix) {
        double scale = Math.sqrt(Math.abs(matrix[0]*matrix[3] - matrix[1]*matrix[2]));
        SVGRaster copied = with(matrix, scale);
        copied.outerClips = 0;
        copied.clips = new IdentityHashMap<SVGPath, char[]>();
        copied.tiles = new HashMap<List<Object>, PaintAt>();
        return copied;
    }

    // Counts the work, and returns true when it can be done.
    boolean spend(long work) {
        image.filterWork += work;
        if (image.filterWork > MAX_WORK) {
            spent = true;
        }
        return !spent;
    }

    // Returns an empty plane, of its alpha or in colors.
    char[][] newPlane(boolean colored) {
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
    static int times(int a, int b) {
        return (int) (((long) a * (long) b + ONE/2) / ONE);
    }

    // The alpha, times 2 to the power of 32, and the color, not times the alpha,
    // of a pixel.
    private interface PixelAt {
        long at(int x, int y);
    }

    // What is painted at each pixel, and the work of that.
    private static final class PaintAt {
        final PixelAt pixels;
        final int cost;

        PaintAt(PixelAt pixels, int cost) {
            this.pixels = pixels;
            this.cost = cost;
        }
    }

    private static long pixel(int alpha, int rgb) {
        return (long) alpha << 32 | (rgb & 0xFFFFFFFFL);
    }

    // Returns the paint of one color.
    private static PaintAt solid(int color, double alpha) {
        long pixel = pixel(fixed(alpha), color);
        return new PaintAt((x, y) -> pixel, 4);
    }

    // Returns the fraction, from 0 to 1, as one of ONE.
    static int fixed(double value) {
        if (!(value > 0.0)) {   // Or none
            return 0;
        }
        return (int) Math.floor(Math.min(1.0, value)*ONE + 0.5);
    }

    // Draws the paths in the plane, over what is in it.
    void draw(char[][] plane, List<SVGPath> paths) {
        for (SVGPath path : paths) {
            if (spent) {
                return;
            }
            if (path.blend != null && plane.length > 1) {
                drawBlended(plane, path);
            } else if (path.group != null) {
                drawGroup(plane, path);
            } else if (path.text != null) {
                drawText(plane, path);
            } else if (path.picture != null) {
                drawPicture(plane, path);
            } else if (path.knocks && path.fillAlpha < 1f) {
                // One group, of the fill and the stroke over it
                SVGPath whole = path.clone();
                whole.fillAlpha = 1f;
                whole.strokeAlpha = 1f;
                whole.knocks = false;
                SVGPath group = SVGImage.newGroup(Collections.singletonList(whole));
                group.opacity = path.fillAlpha;
                drawGroup(plane, group);
            } else {
                drawPath(plane, path);
            }
        }
    }

    // Draws the path mixed with what is in the plane by its blend mode.
    private void drawBlended(char[][] plane, SVGPath path) {
        char[][] own = newPlane(true);
        char[][] mixed = newPlane(true);
        SVGPath whole = path.clone();
        whole.blend = null;
        draw(own, Collections.singletonList(whole));
        if (spent || unread) {
            return;
        }
        SVGPixels.blend(mixed, own, plane, path.blend);
        System.arraycopy(mixed, 0, plane, 0, mixed.length);
    }

    // Draws a group, faded by its opacity and its mask, or what its filter draws of
    // it.
    private void drawGroup(char[][] plane, SVGPath path) {
        char[][] group;
        if (path.filter != null) {
            group = drawFiltered(path);
            if (group == null) {
                return;
            }
        } else {
            group = newPlane(plane.length > 1);
            draw(group, path.group);
        }
        char[][] mask = null;
        if (path.mask != null) {
            mask = newPlane(!path.maskAlpha);
            int outer = outerClips;
            outerClips = 0;     // The paths of a mask have its clip paths alone
            draw(mask, image.maskOf(path));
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

    // Returns what the filter of the path draws, or null for nothing.
    private char[][] drawFiltered(SVGPath path) {
        SVGFilterDraw.ElementFilter element = path.filter;
        SVGFilter filter = element.filter;
        double[] inverse = finiteInverse(element.matrix);
        if (inverse == null || filter.steps.isEmpty()) {
            return null;
        }
        SVGBox bounds = image.extent(path.group, inverse, false).with(image.extent(element.unpainted, inverse, false));
        if (bounds.x0 > bounds.x1) {
            if (!filter.userSpace) {
                return null;
            }
            bounds = new SVGBox(0.0, 0.0, 0.0, 0.0);
        }
        double[] m = SVGState.multiply(matrix, element.matrix);
        SVGBox region = filter.regionOf(element, bounds);
        if (filter.unbounded) {     // Farther than a filter in it can bring it back from
            SVGBox all = new SVGBox(0.0, 0.0, (double) width, (double) height);
            region = all.wider(all.x1, all.y1).around(inverseOf(m));
        }
        int count = (path.clips == null) ? 0 : path.clips.size();
        int outer = outerClips;
        outerClips = Math.max(outer, count);    // They clip what the filter draws
        char[][] group = null;
        if (region != null) {
            if (m[1] == 0.0 && m[2] == 0.0 && m[0] > 0.0 && m[3] > 0.0 && shows(region.around(m))) {
                group = new SVGPixels(this, element, path.group, bounds, region).draw();
            } else {
                group = filteredApart(path, bounds, region);
            }
        }
        outerClips = outer;
        if (group == null || spent) {
            return null;
        }
        for (int i = Math.min(outer, count); i < count; i++) {
            char[] cover = clipCover(path.clips.get(i));
            if (spent) {
                return null;
            }
            SVGPixels.keep(group, cover);
        }
        return group;
    }

    // Returns true when the box, of its pixels, is in the raster.
    private boolean shows(SVGBox box) {
        return box.x0 >= -0.01 && box.y0 >= -0.01
                && box.x1 <= ((double) width) + 0.01 && box.y1 <= ((double) height) + 0.01;
    }

    // Returns what the filter of the path draws, as drawFiltered does, of an element
    // that is turned, whose filter works along the axes of the element, or that is
    // not all in the raster, where the filter can move what is outside it: drawn in
    // a raster of its own, upright, and the pixels taken from there.
    private char[][] filteredApart(SVGPath path, SVGBox bounds, SVGBox region) {
        SVGFilterDraw.ElementFilter element = path.filter;
        SVGFilter filter = element.filter;
        double[] m = SVGState.multiply(matrix, element.matrix);
        double[] inverse = finiteInverse(m);
        double[] toImage = finiteInverse(element.matrix);
        if (inverse == null || toImage == null || !(scale > 0.0)) {
            return null;
        }
        // What is farther out than the raster is large is not seen
        SVGBox all = new SVGBox(0.0, 0.0, (double) width, (double) height);
        SVGBox box = region.within(all.wider(all.x1, all.y1).around(inverse));
        SVGBox source = image.extent(path.group, toImage, true);
        box = box.within(filter.drawnBox(element, bounds, source,
                1.0/SVGCurve.distance(m[0], m[1]), 1.0/SVGCurve.distance(m[2], m[3])));
        if (box.isEmpty()) {
            return null;
        }
        int planes = (4*(3 + filter.steps.size() + SVGFilterDraw.nesting(path.group))) << Math.min(8, nested + 1);
        SVGRaster own = new SVGFilterDraw(image).rasterOf(path, box, 1.0/scale, 64L*planes + filter.cost(), planes);
        if (own == null) {
            return null;
        }
        own.nested = nested + 1;
        own.glyphs = glyphs;
        own.maxTile = maxTile;
        char[][] drawn = new SVGPixels(own, element, path.group, bounds, filter.unbounded ? box : region).draw();
        spent = spent || own.spent;
        unread = unread || own.unread;
        if (drawn == null || spent || unread) {
            return null;
        }
        char[][] plane = newPlane(true);
        double[] to = finiteInverse(matrix);
        if (to == null || !spend(20L*width*height)) {
            return null;
        }
        to = SVGState.multiply(own.matrix, to);
        for (int i = 0; i < plane[0].length; i++) {
            double dx = ((double) (i % width)) + 0.5;
            double dy = ((double) (i / width)) + 0.5;
            double x = to[0]*dx + to[2]*dy + to[4] - 0.5;
            double y = to[1]*dx + to[3]*dy + to[5] - 0.5;
            if (!(x > -1.0 && y > -1.0 && x < (double) own.width && y < (double) own.height)) {
                continue;
            }
            double left = Math.floor(x);
            double top = Math.floor(y);
            x -= left;
            y -= top;
            for (int k = 0; k < drawn.length; k++) {
                double value = 0.0;
                for (int corner = 0; corner < 4; corner++) {
                    int column = (int) left + (corner & 1);
                    int row = (int) top + (corner >> 1);
                    if (column >= 0 && row >= 0 && column < own.width && row < own.height) {
                        double across = ((corner & 1) == 0) ? 1.0 - x : x;
                        double down = ((corner >> 1) == 0) ? 1.0 - y : y;
                        value += across*down*((double) drawn[k][row*own.width + column]);
                    }
                }
                plane[k][i] = (char) Math.floor(value + 0.5);
            }
        }
        return plane;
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
                Polygons polygons = null;
                if (path.pen != null) {
                    // The path goes through the inverse of the pen's matrix, and the stroke back
                    double[] m = {path.pen[0], path.pen[1], path.pen[2], path.pen[3], 0.0, 0.0};
                    double[] inverse = finiteInverse(m);
                    if (inverse != null) {
                        SVGRaster copied = with(SVGState.multiply(matrix, m), scale*SVGImage.largestScale(m));
                        polygons = copied.strokes(path.operations, inverse, pen);
                        spent = spent || copied.spent;
                    }
                }
                if (polygons == null) {
                    polygons = strokes(path.operations, SVGState.IDENTITY, pen);
                }
                fill(plane, polygons, false, path.clips, paint);
            }
        }
    }

    // Returns the paint of a fill or a stroke: its color, its gradient, or the
    // tile of its pattern, or the mean of what a small one draws.
    private PaintAt paintOf(int color, float alpha, SVGGradient.Fill gradient, SVGPattern.Fill pattern) {
        if (pattern != null) {
            PaintAt tile = tilePaint(pattern, (double) alpha);
            if (tile != null) {
                return tile;
            }
            meanOf(pattern);
            return solid(pattern.mean, ((double) alpha)*pattern.meanAlpha);
        }
        if (gradient != null) {
            return gradientPaint(gradient, (double) alpha);
        }
        return solid(color, (double) alpha);
    }

    // Returns the paint of a pattern: the pixels of its tile, or null for one so
    // small that its mean is drawn.
    private PaintAt tilePaint(SVGPattern.Fill f, double alpha) {
        // One tile for all that is filled with it there, as the runs of a text are
        List<Object> key = new ArrayList<Object>();
        key.add(f.tile);
        for (double number : f.cell) {
            key.add(number + 0.0);      // 0 for -0, which is another as an object
        }
        for (double number : f.matrix) {
            key.add(number + 0.0);
        }
        PaintAt paint = tiles.get(key);
        if (paint == null && !tiles.containsKey(key)) {
            if (tiles.size() == MAX_CLIP_PLANES) {
                tiles = new HashMap<List<Object>, PaintAt>();
            }
            paint = drawnTile(f);
            tiles.put(key, paint);
        }
        if (paint == null) {
            return null;
        }
        int faded = fixed(alpha);
        PixelAt pixels = paint.pixels;
        return new PaintAt((x, y) -> {
            long pixel = pixels.at(x, y);
            return pixel(times((int) (pixel >>> 32), faded), (int) pixel);
        }, paint.cost);
    }

    // Draws the tile of a pattern, and returns the paint of it.
    private PaintAt drawnTile(SVGPattern.Fill f) {
        double[] m = SVGState.multiply(matrix, f.matrix);
        double[] inverse = finiteInverse(m);
        double[] cell = f.cell;
        double[] t = f.tile.matrix;
        double across = cell[2]*SVGCurve.distance(m[0], m[1]);
        double down = cell[3]*SVGCurve.distance(m[2], m[3]);
        if (inverse == null || !(across >= 2.0 && down >= 2.0) || !(across < 1e9 && down < 1e9)) {
            return null;
        }
        double most = (double) ((maxTile == 0) ? MAX_TILE : maxTile);
        if (maxTile == 0 && (across > most || down > most)) {   // In a tile they would be kept for each level
            // Larger than its pixels here: the cells that are seen, as large as they are
            SVGBox shown = new SVGBox(0.0, 0.0, (double) width, (double) height).around(inverse);
            double x0 = Math.floor((shown.x0 - cell[0])/cell[2]);
            double y0 = Math.floor((shown.y0 - cell[1])/cell[3]);
            double x1 = Math.ceil((shown.x1 - cell[0])/cell[2]);
            double y1 = Math.ceil((shown.y1 - cell[1])/cell[3]);
            if ((x1 - x0)*(y1 - y0) <= MAX_SHOWN_CELLS) {
                return drawnCells(f, m, (int) (x1 - x0), (int) (y1 - y0), x0, y0,
                        shown.wider(cell[2]/across, cell[3]/down));
            }
        }
        int w = Math.max(1, (int) Math.ceil(Math.min(across, most)));
        int h = Math.max(1, (int) Math.ceil(Math.min(down, most)));
        double sx = ((double) w)/(t[0]*cell[2]);
        double sy = ((double) h)/(t[3]*cell[3]);
        double[] toPart = {sx, 0, 0, sy, -((t[0]*cell[0] + t[4])*sx), -((t[3]*cell[1] + t[5])*sy)};
        SVGRaster part = new SVGRaster(image, w, h, toPart, Math.sqrt(sx*sy), new double[] {0.0, 0.0}, 0);
        part.glyphs = glyphs;
        part.nested = nested;
        part.maxTile = Math.max(64, ((int) most)/2);    // Of those in it
        char[][] plane = part.newPlane(true);
        part.draw(plane, SVGImage.chosen(f.tile.paths));
        spent = spent || part.spent;
        unread = unread || part.unread;
        if (spent || unread) {
            return null;
        }
        return new PaintAt((px, py) -> {
            double dx = ((double) px) + 0.5;
            double dy = ((double) py) + 0.5;
            double x = (inverse[0]*dx + inverse[2]*dy + inverse[4] - cell[0])/cell[2];
            double y = (inverse[1]*dx + inverse[3]*dy + inverse[5] - cell[1])/cell[3];
            int column = Math.min(w - 1, (int) ((x - Math.floor(x))*((double) w)));
            int row = Math.min(h - 1, (int) ((y - Math.floor(y))*((double) h)));
            return pixelOf(plane, row*w + column);
        }, 20);
    }

    // Returns the pixel of the plane.
    private static long pixelOf(char[][] plane, int i) {
        long alpha = plane[0][i];
        if (alpha == 0) {
            return 0L;
        }
        int color = 0;
        for (int k = 1; k < 4; k++) {
            color = color << 8 | (int) Math.min(255, (((long) plane[k][i])*255 + alpha/2)/alpha);
        }
        return pixel((int) alpha, color);
    }

    // Draws the cells of the pattern, that many across and down from the one of
    // the column and the row, in the box that is shown, in the pixels of the
    // raster, and returns the paint of them.
    private PaintAt drawnCells(SVGPattern.Fill f, double[] m, int columns, int rows, double column, double row,
            SVGBox shown) {
        double[] toTile = finiteInverse(f.tile.matrix);
        if (toTile == null) {
            return null;
        }
        char[][] plane = newPlane(true);
        for (int i = 0; i < columns*rows && !spent; i++) {
            double x = (column + (double) (i % columns))*f.cell[2];
            double y = (row + (double) (i / columns))*f.cell[3];
            SVGRaster part = apart(SVGState.multiply(
                    SVGState.multiply(m, new double[] {1, 0, 0, 1, x, y}), toTile));
            part.maxTile = Math.max(64, ((part.maxTile == 0) ? MAX_TILE : part.maxTile)/2);
            char[][] drawn = part.newPlane(true);
            part.draw(drawn, SVGImage.chosen(f.tile.paths));
            spent = spent || part.spent;
            unread = unread || part.unread;
            if (spent || unread) {
                return null;
            }
            double left = f.cell[0] + x;
            double top = f.cell[1] + y;
            SVGBox box = new SVGBox(left, top, left + f.cell[2], top + f.cell[3]).within(shown);
            if (box.isEmpty()) {
                continue;
            }
            SVGPath cell = new SVGPath();
            cell.operations = box.operations(f.matrix);
            char[] cover = clipCover(cell);
            if (spent) {
                break;
            }
            SVGPixels.keep(drawn, cover);
            SVGPixels.over(plane, drawn);
        }
        if (spent) {
            return null;
        }
        return new PaintAt((px, py) -> pixelOf(plane, py*width + px), 20);
    }

    // Finds the mean color of what a tile draws, and its alpha.
    void meanOf(SVGPattern.Fill f) {
        if (f.averaged) {
            unread = unread || f.unread;
            return;
        }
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
                new double[] {0.0, 0.0}, 0);
        part.glyphs = glyphs;
        char[][] plane = part.newPlane(true);
        part.draw(plane, SVGImage.chosen(f.tile.paths));
        spent = spent || part.spent;
        f.unread = part.unread;
        unread = unread || f.unread;
        if (part.spent) {
            return;
        }
        f.averaged = true;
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

    // The alpha and the color of each step of a gradient, and those before it.
    static final class GradientTable {
        private final long[] pixels = new long[GRADIENT_STEPS + 1];
        private long before;
    }

    // A gradient, faded.
    static final class GradientKey {
        private final SVGGradient gradient;
        private final double alpha;

        GradientKey(SVGGradient gradient, double alpha) {
            this.gradient = gradient;
            this.alpha = alpha;
        }

        @Override
        public boolean equals(Object other) {
            return other instanceof GradientKey && gradient == ((GradientKey) other).gradient
                    && alpha == ((GradientKey) other).alpha;
        }

        @Override
        public int hashCode() {
            return 31*System.identityHashCode(gradient) + Double.hashCode(alpha + 0.0);
        }
    }

    // Works out the steps of a gradient.
    private GradientTable gradientTable(SVGGradient g, double alpha) {
        GradientTable table = new GradientTable();
        spend(20*GRADIENT_STEPS);
        SVGGradient.Stop first = g.stops.get(0);
        table.before = pixel(fixed(alpha*first.opacity), first.color & 0xFFFFFF);
        int next = 0;   // The first stop after the step
        for (int i = 0; i < table.pixels.length; i++) {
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
            table.pixels[i] = pixel(fixed(alpha*mix(part, a.opacity, b.opacity)), rgb);
        }
        return table;
    }

    // Returns the paint of a gradient.
    private PaintAt gradientPaint(SVGGradient.Fill f, double alpha) {
        SVGGradient g = f.gradient;
        double[] inverse = finiteInverse(SVGState.multiply(matrix, f.matrix));
        if (inverse == null || g == null) {
            return solid(Color.black, 0.0);
        }
        GradientKey key = new GradientKey(g, alpha);
        GradientTable known = (image.gradientTables == null) ? null : image.gradientTables.get(key);
        if (known == null) {
            known = gradientTable(g, alpha);
            if (image.gradientTables == null || image.gradientTables.size() >= MAX_TABLES) {
                image.gradientTables = new HashMap<GradientKey, GradientTable>();
            }
            image.gradientTables.put(key, known);
        }
        GradientTable table = known;
        // The gradient from 0 to 1, without its copies
        double[] c = f.coords;
        return new PaintAt((px, py) -> {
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
            if (t < 0.0) {  // Several stops can be at 0, the first of them for what is before it
                return table.before;
            }
            return table.pixels[(int) Math.floor(Math.min(1.0, t)*GRADIENT_STEPS + 0.5)];
        }, g.radial ? 40 : 20);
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
    static double[] finiteInverse(double[] m) {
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

    // Returns the inverse of a matrix that has one.
    static double[] inverseOf(double[] m) {
        double[] inverse = finiteInverse(m);
        return (inverse == null) ? SVGState.IDENTITY : inverse;
    }

    // Draws the picture of an image element. The colors of a JPEG are not read.
    void drawPicture(char[][] plane, SVGPath path) {
        PaintAt paint = solid(Color.black, (double) path.fillAlpha);
        ImageData data = path.picture.data;
        boolean colored = plane.length > 1;
        if (colored || data.alpha != null || data.colorKeyMask != null) {
            SVGPixels.Samples samples = SVGPixels.samplesOf(this, data);
            if (samples == null) {
                unread = unread || colored;
                return;
            }
            double[] m = SVGState.multiply(matrix, path.picture.matrix);
            double[] inverse = finiteInverse(m);
            if (inverse == null) {
                return;
            }
            double w = (double) data.pixelWidth;
            double h = (double) data.pixelHeight;
            // The pixels of the picture in one of these, across and down
            double across = Math.max(Math.abs(inverse[0]), Math.abs(inverse[2]))*w;
            double down = Math.max(Math.abs(inverse[1]), Math.abs(inverse[3]))*h;
            int columns = (int) Math.max(1.0, Math.min((double) PICTURE_GRID, Math.ceil(across - 0.001)));
            int rows = (int) Math.max(1.0, Math.min((double) PICTURE_GRID, Math.ceil(down - 0.001)));
            double area = Math.abs(m[0]*m[3] - m[1]*m[2]);
            if (!spend(8L*(columns*rows + 3)*(long) Math.min(area, (double) (width*height)))) {
                return;
            }
            int alpha = fixed((double) path.fillAlpha);
            boolean nearest = columns*rows > 1 || !data.interpolated;   // Or as it is
            paint = new PaintAt((px, py) -> {
                PictureSum sum = new PictureSum(samples, data.pixelWidth, data.pixelHeight);
                for (int row = 0; row < rows; row++) {
                    for (int column = 0; column < columns; column++) {
                        double dx = ((double) px) + (((double) column) + 0.5)/((double) columns);
                        double dy = ((double) py) + (((double) row) + 0.5)/((double) rows);
                        double x = (inverse[0]*dx + inverse[2]*dy + inverse[4])*w;
                        double y = (inverse[1]*dx + inverse[3]*dy + inverse[5])*h;
                        if (nearest) {
                            sum.add((int) Math.floor(Math.max(0.0, Math.min(w, x))),
                                    (int) Math.floor(Math.max(0.0, Math.min(h, y))), 1.0);
                            continue;
                        }
                        x = Math.max(0.0, Math.min(w, x) - 0.5);
                        y = Math.max(0.0, Math.min(h, y) - 0.5);
                        double left = Math.floor(x);
                        double top = Math.floor(y);
                        x -= left;
                        y -= top;
                        sum.add((int) left, (int) top, (1.0 - x)*(1.0 - y));
                        sum.add((int) left + 1, (int) top, x*(1.0 - y));
                        sum.add((int) left, (int) top + 1, (1.0 - x)*y);
                        sum.add((int) left + 1, (int) top + 1, x*y);
                    }
                }
                return sum.mean(alpha);
            }, 4);
        }
        fill(plane, polygons(path.operations, SVGState.IDENTITY), false, path.clips, paint);
    }

    // Adds up pixels of a picture.
    private static final class PictureSum {
        private final SVGPixels.Samples samples;
        private final int width;
        private final int height;
        private double red = 0.0;       // Times their alpha
        private double green = 0.0;
        private double blue = 0.0;
        private double alpha = 0.0;
        private double weight = 0.0;

        PictureSum(SVGPixels.Samples samples, int width, int height) {
            this.samples = samples;
            this.width = width;
            this.height = height;
        }

        void add(int x, int y, double part) {
            int at = Math.min(y, height - 1)*width + Math.min(x, width - 1);
            weight += part;
            part *= (samples.alpha != null) ? (double) (samples.alpha[at] & 0xFF) : 255.0;
            alpha += part;
            red += part*((double) (samples.colors[3*at] & 0xFF));
            green += part*((double) (samples.colors[3*at + 1] & 0xFF));
            blue += part*((double) (samples.colors[3*at + 2] & 0xFF));
        }

        // Returns the alpha, times the one given, and the color of what was added.
        long mean(int fade) {
            if (!(alpha > 0.0)) {
                return 0L;
            }
            return pixel(times(fade, fixed(alpha/weight/255.0)),
                    channelOf(red) << 16 | channelOf(green) << 8 | channelOf(blue));
        }

        private int channelOf(double sum) {
            return (int) Math.min(255.0, Math.floor(sum/alpha + 0.5));
        }
    }

    // Draws the glyphs of a text, as their outlines. A font with no outlines, as
    // Symbol, draws nothing here.
    private void drawText(char[][] plane, SVGPath path) {
        SVGText text = path.text;
        double[] m = text.matrix;
        double scale = Math.sqrt(Math.abs(m[0]*m[3] - m[1]*m[2]));
        for (SVGText.Run run : text.runs) {
            if (run.text.isEmpty() || !(run.fontSize > 0f) || run.invisible) {
                continue;
            }
            fillLines(plane, path, run, SVGText.UNDERLINE | SVGText.OVERLINE);
            for (int pass = 0; pass < 2; pass++) {
                if ((pass == 0) != run.strokeFirst) {
                    if (run.fill == Color.transparent) {
                        continue;
                    }
                    SVGText.Paint fill = (run.fillGradient != null)
                            ? text.gradient(run.fillGradient, run.fill, run.fillAlpha, 0.0, new int[1])
                            : new SVGText.Paint(run.fill, run.fillAlpha, null);
                    SVGPattern.Fill pattern = null;
                    if (run.fillPattern != null) {
                        pattern = patternOf(text, run.fillPattern);
                        if (pattern == null) {
                            continue;
                        }
                    }
                    fillGlyphs(plane, text, run, null, path.clips,
                            paintOf(fill.color, fill.alpha, fill.gradient, pattern));
                } else if (run.stroke != Color.transparent) {
                    Pen pen = new Pen(((double) run.strokeWidth)*scale, CapStyle.BUTT, run.lineJoin,
                            (double) run.miterLimit);
                    SVGText.Paint stroke = (run.strokeGradient != null)
                            ? text.gradient(run.strokeGradient, run.stroke, run.strokeAlpha,
                                    SVGImage.strokeReach(run.strokeWidth, run.miterLimit), new int[1])
                            : new SVGText.Paint(run.stroke, run.strokeAlpha, null);
                    SVGPattern.Fill pattern = null;
                    if (run.strokePattern != null) {
                        pattern = patternOf(text, run.strokePattern);
                        if (pattern == null) {
                            continue;
                        }
                    }
                    fillGlyphs(plane, text, run, pen, path.clips,
                            paintOf(stroke.color, stroke.alpha, stroke.gradient, pattern));
                }
            }
            fillLines(plane, path, run, SVGText.LINE_THROUGH);
        }
    }

    // Returns the pattern in the box of the text, made once for its runs, or null
    // for one that draws nothing.
    private SVGPattern.Fill patternOf(SVGText text, SVGPattern.Fill f) {
        List<Object> key = Arrays.<Object>asList(text, f);
        if (image.textPatterns != null && image.textPatterns.containsKey(key)) {
            return image.textPatterns.get(key);
        }
        if (image.textPatterns == null || image.textPatterns.size() >= MAX_TABLES) {
            image.textPatterns = new HashMap<List<Object>, SVGPattern.Fill>();
        }
        SVGPattern.Fill pattern = text.pattern(f);
        image.textPatterns.put(key, pattern);
        return pattern;
    }

    // Fills the lines of the kinds that are in another color than the run.
    private void fillLines(char[][] plane, SVGPath path, SVGText.Run run, int kinds) {
        for (SVGText.Line line : run.lines) {
            if (!line.own && (line.kinds & kinds) != 0 && line.fill != Color.transparent) {
                fill(plane, polygons(run.linesOf(line, kinds), path.text.matrix), false, path.clips,
                        paintOf(line.fill, line.alpha, null, null));
            }
        }
    }

    // Fills the glyphs of a run, or strokes them with the pen: the outline of
    // each, by the matrix from it to the space of the image.
    private void fillGlyphs(char[][] plane, SVGText text, SVGText.Run run, Pen pen, List<SVGPath> clips,
            PaintAt paint) {
        List<PathOp> lines = run.ownLines();
        if (!lines.isEmpty()) {
            fill(plane, (pen != null) ? strokes(lines, text.matrix, pen) : polygons(lines, text.matrix),
                    false, clips, paint);
        }
        Font font = run.font;
        if (font.isCJK || font.program == null) {
            return;
        }
        GlyphOutline outline;
        try {
            outline = font.program.outlines();
        } catch (IllegalArgumentException e) {
            return;
        }
        List<SVGCurve.Letter> letters = run.letters;
        if (letters == null) {
            float x = run.px;
            List<String> clusters = SVGCurve.clusters(run.text);
            letters = new ArrayList<SVGCurve.Letter>(clusters.size());
            for (int i = 0; i < clusters.size(); i++) {
                SVGCurve.Letter letter = new SVGCurve.Letter();
                letter.text = clusters.get(i);
                letter.x = (double) x;
                letter.y = (double) run.py;
                letters.add(letter);
                x += run.advance(clusters, i);
            }
        }
        double size = (double) run.fontSize;
        double unit = size / (double) font.unitsPerEm;
        for (SVGCurve.Letter letter : letters) {
            double[] at = SVGState.multiply(text.matrix, letter.matrix());
            double along = 0.0;
            String str = font.charsOf(letter.text);
            int[] codePoints = new int[str.length()];
            int[] gids = new int[codePoints.length];
            int count = 0;
            boolean marked = false;
            for (int i = 0; i < str.length(); ) {
                int c = str.codePointAt(i);
                i += Character.charCount(c);
                if (Font.isJoinerOrRLM(c) || c == 0xFEFF || Font.isIgnorable(c)) {
                    continue;
                }
                codePoints[count] = c;
                gids[count++] = Page.glyphOf(font, c);
                marked = marked || Page.isMark(c);
            }
            int[] offsets = (marked && font.gpos != null) ? Page.markOffsets(font, codePoints, gids, count) : null;
            for (int k = 0; k < count; k++) {
                double dx = along;
                double dy = 0.0;
                if (offsets != null) {
                    dx += ((double) offsets[2*k])*unit;
                    dy = -(((double) offsets[2*k + 1])*unit);
                }
                double[] m = SVGState.multiply(at, SVGState.multiply(
                        new double[] {size, 0, 0, -size, dx, dy}, outline.matrixOf(gids[k])));
                spend(GLYPH_COST);
                List<PathOp> operations = glyph(font, outline, gids[k]);
                if (!operations.isEmpty()) {
                    fill(plane, (pen != null) ? strokes(operations, m, pen) : polygons(operations, m),
                            false, clips, paint);
                }
                along += ((double) font.advanceWidthOf(codePoints[k]))*size / (double) font.unitsPerEm;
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
    static final class Polygons {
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
    Polygons polygons(List<PathOp> operations, double[] m) {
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
        // The sum of the dashes, the one a subpath starts in and what is left of it
        boolean started = false;
        double sum = 0.0;
        double left = 0.0;
        int first = 0;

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
        int index;
        double left;        // Of the dash or the gap
        Points dash = null;

        Dashes(Pen pen, Consumer<Points> each) {
            this.dashes = pen.dashes;
            this.sum = pen.sum;
            this.each = each;
            if (!pen.started) {     // Once, for all the subpaths
                left = pen.phase - Math.floor(pen.phase/sum)*sum;
                while (left > dashes[index] || left > 0.0 && left == dashes[index]) {
                    left -= dashes[index];
                    index = (index + 1) % dashes.length;
                }
                pen.first = index;
                pen.left = dashes[index] - left;
                pen.started = true;
            }
            index = pen.first;
            left = pen.left;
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
        if (!pen.started && pen.dashes != null) {
            pen.sum = 0.0;  // As a subpath before may have been left without dashes
            for (double length : pen.dashes) {
                pen.sum += length;
            }
        }
        if (pen.dashes == null || !(pen.sum*scale >= 0.5)) {
            each.accept(subpath);
            return;
        }
        if (subpath.closed) {
            subpath.add(subpath.xy[0], subpath.xy[1], true);
        }
        double[] xy = subpath.xy;
        Dashes d = new Dashes(pen, each);
        if (d.isDrawn()) {
            d.begin(xy[0], xy[1]);
        }
        SVGBox near = new SVGBox(0.0, 0.0, (double) width, (double) height);
        double[] inverse = finiteInverse(matrix);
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
    static final class Cover {
        char[] values;
        int x;
        int y;
        int width;
        int height;
    }

    // Returns how much of each pixel the polygons cover, or null for none.
    Cover coverage(Polygons polygons, boolean evenOdd) {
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
        if (!spend((long) paint.cost*cover.width*cover.height)) {
            return;
        }
        char[] alphas = plane[0];
        for (int i = 0; i < cover.values.length; i++) {
            int value = cover.values[i];
            if (value == 0) {
                continue;
            }
            int x = cover.x + i % cover.width;
            int y = cover.y + i / cover.width;
            long pixel = paint.pixels.at(x, y);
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
        if (clips.size() >= MAX_CLIP_PLANES) {
            clips.clear();      // A plane is as large as all that is drawn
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
    void shift(char[][] to, char[][] from, double dx, double dy) {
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
    static void convert(char[][] plane, boolean linear) {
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
    void blur(char[] channel, double across, double down) {
        if (channel.length > 0) {
            blur(channel, boxes(across, width), height, width, width, 1);
            blur(channel, boxes(down, height), width, 1, height, width);
        }
    }

    // Blurs the lines of the channel, that many of them, each a step after the one
    // before, of the size, whose pixels are a stride apart.
    private void blur(char[] channel, int[][] boxes, int count, int step, int size, int stride) {
        if (boxes.length == 0 || !spend(boxes.length*((long) channel.length + (long) count*boxes[0][0]))) {
            return;
        }
        // What a box spreads past the ends comes back in the next one
        int before = 0;
        int after = 0;
        for (int[] box : boxes) {
            before += box[1];
            after += box[0];
        }
        char[] line = new char[before + size + after];
        char[] next = new char[before + size + after];
        for (int i = 0; i < count; i++) {
            Arrays.fill(line, (char) 0);
            for (int k = 0; k < size; k++) {
                line[before + k] = channel[i*step + k*stride];
            }
            for (int[] box : boxes) {
                boxBlur(next, line, box[0], box[1]);
                char[] blurred = next;
                next = line;
                line = blurred;
            }
            for (int k = 0; k < size; k++) {
                channel[i*step + k*stride] = line[before + k];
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
    private static void boxBlur(char[] to, char[] from, int before, int after) {
        long size = before + after + 1;
        long sum = 0;
        for (int i = 0; i < Math.min(after, to.length); i++) {
            sum += from[i];
        }
        for (int i = 0; i < to.length; i++) {
            if (i + after < to.length) {
                sum += from[i + after];
            }
            if (i - before - 1 >= 0) {
                sum -= from[i - before - 1];
            }
            to[i] = (char) ((sum + size/2)/size);
        }
    }

    // Sets each pixel to the most of those so many pixels around it, or, to
    // shrink what is drawn, to the least.
    void spread(char[] channel, double across, double down, boolean shrink) {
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
