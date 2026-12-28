/*
 * SVGText.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.ArrayList;
import java.util.List;

/**
 * A text element of an SVG file, with its tspan elements: the runs of its
 * characters, each with where it starts, if it says, and what it is drawn
 * with. The runs are placed when the text is drawn, as their widths are
 * those of the font it is drawn with.
 */
class SVGText implements Cloneable {
    // The transform from the user space of the text element to the space of
    // the svg element, and after the svg element is drawn at its size, to the
    // space of the image.
    double[] matrix;
    double[] viewport;      // Of the svg element it is in, in user units, for its gradients
    List<Run> runs = new ArrayList<Run>();

    // A tspan with a systemLanguage: an image is read before the language is
    // known, so all the runs are kept as they were read, and the ones drawn are
    // chosen, placed and collapsed when it is drawn.
    boolean languages = false;
    List<Run> all = null;
    List<Move> moves = new ArrayList<Move>();   // Of the elements read since the last run
    SVGCurve.Text curve = null;     // The textPath being read, or null

    // Returns a copy, of the same parts.
    @Override
    protected SVGText clone() {
        try {
            return (SVGText) super.clone();
        } catch (CloneNotSupportedException e) {
            throw new IllegalStateException(e);
        }
    }

    // The x, y, dx and dy of an element of a text, NaN where it has none, in the
    // choices of the element: one that is not chosen does not move the first
    // character after it, whose place stays with the elements around it.
    static final class Move {
        private final List<SVGImage.Choice> choices;
        private final double[] at;

        Move(List<SVGImage.Choice> choices, double[] at) {
            this.choices = choices;
            this.at = at;
        }

        // Sets the x, y, dx and dy the move has on those kept for the first
        // character. A character takes each of them from the element closest
        // to it that has it (SVG 1.1 section 10.5): the move of an element
        // inside replaces what it has, and keeps the others.
        void applyTo(double[] pending) {
            for (int i = 0; i < 4; i++) {
                if (!Double.isNaN(at[i])) {
                    pending[i] = at[i];
                }
            }
        }
    }

    // Returns the x, y, dx and dy of no element, kept until the first character.
    static double[] noMove() {
        return new double[] {Double.NaN, Double.NaN, 0.0, 0.0};
    }

    // The characters of a text or a tspan element between the elements in it.
    static final class Run implements Cloneable {
        String text;
        double x = Double.NaN;      // Where the run starts, if it says: a new chunk
        double y = Double.NaN;
        double dx = 0.0;            // How far it moves from where the run before it ends
        double dy = 0.0;
        float fontSize;
        int weight;                 // The font-weight, 400 normal and 700 bold
        boolean italic;
        int family;                 // BundledFonts.SANS, SERIF or MONO
        int anchor;                 // 0 start, 1 middle, 2 end
        int baseline;               // 0 alphabetic, 1 middle, 2 hanging
        int fill;
        int stroke;
        float fillAlpha;
        float strokeAlpha;
        float strokeWidth;          // In the user space of the text element
        SVGGradient fillGradient;   // The gradient the fill is, or null
        SVGGradient strokeGradient; // The gradient the stroke is, or null
        SVGPattern.Fill fillPattern;    // The same of a pattern, without where its tiles are
        SVGPattern.Fill strokePattern;
        boolean strokeFirst;
        JoinStyle lineJoin;
        float miterLimit;
        boolean invisible;          // It keeps its place in the text, and a clip path leaves it out
        List<SVGImage.Choice> choices;  // Those of its element, and of the text
        List<Move> moves;           // Of the elements that start at the run
        String read;                // The text as read, of a text with languages

        // Where the run is placed: its start, on its baseline, and its width.
        float px;
        float py;
        float width;
        Font font;

        // Of the characters in a textPath: its path, where px and py are along it
        // and off it, and the letters on it, once they are placed.
        SVGCurve.Text curve = null;
        List<SVGCurve.Letter> letters;

        // Returns a copy, of the same parts.
        @Override
        protected Run clone() {
            try {
                return (Run) super.clone();
            } catch (CloneNotSupportedException e) {
                throw new IllegalStateException(e);
            }
        }

        // Places the letters of the run on its path, once the run is placed as if
        // the path were a line: each has the middle of its width on the path, and
        // is turned the way the path goes there. One whose middle is before the
        // start of the path or past its end is not drawn.
        private void placeOnCurve() {
            letters = new ArrayList<SVGCurve.Letter>();
            List<String> clusters = SVGCurve.clusters(text(this));
            double along = (double) px;
            for (int i = 0; i < clusters.size(); i++) {
                String cluster = clusters.get(i);
                float width = font.stringWidth(fontSize, cluster);
                float advance = advance(clusters, i);
                double half = ((double) width)/2.0;
                double[] at = curve.curve.at(along + half);
                along += (double) advance;
                if (at == null || cluster.equals(" ")) {
                    continue;
                }
                double cos = at[2];
                double sin = at[3];
                double down = (double) py;
                letters.add(new SVGCurve.Letter(cluster,
                        at[0] - cos*half - sin*down, at[1] - sin*half + cos*down, cos, sin, width));
            }
        }

        // Returns how far the next of the characters is from one of them, the
        // kerning between them in it.
        float advance(List<String> clusters, int i) {
            String cluster = clusters.get(i);
            if (i + 1 == clusters.size()) {
                return font.stringWidth(fontSize, cluster);
            }
            String next = clusters.get(i + 1);
            return font.stringWidth(fontSize, cluster + next) - font.stringWidth(fontSize, next);
        }

        // Returns the corners of the run, from above its baseline to below it, or
        // those of each of its letters on a path, in the user space of the text.
        List<float[]> corners(float above, float below) {
            List<float[]> corners = new ArrayList<float[]>();
            if (curve == null) {
                corners.add(new float[] {px, py - above});
                corners.add(new float[] {px + width, py - above});
                corners.add(new float[] {px, py + below});
                corners.add(new float[] {px + width, py + below});
                return corners;
            }
            for (SVGCurve.Letter letter : letters) {
                double[] m = {letter.cos, letter.sin, -letter.sin, letter.cos, letter.x, letter.y};
                corners.add(SVGImage.transform(m, 0f, -above));
                corners.add(SVGImage.transform(m, letter.width, -above));
                corners.add(SVGImage.transform(m, 0f, below));
                corners.add(SVGImage.transform(m, letter.width, below));
            }
            return corners;
        }

        // Returns true when the run has glyphs for a clip path to clip with.
        boolean clips() {
            return !text.isEmpty() && fontSize > 0f && !invisible;
        }
    }

    // A string of a text and the text matrix it is drawn with.
    static final class Piece {
        final String text;
        final float[] matrix;

        Piece(String text, float[] matrix) {
            this.text = text;
            this.matrix = matrix;
        }
    }

    // Returns true when the text has glyphs for a clip path to clip with.
    boolean clips() {
        for (Run run : runs) {
            if (run.clips()) {
                return true;
            }
        }
        return false;
    }

    // Returns what a clip path writes for the text, as operations.
    int operations() {
        int count = 0;
        for (Run run : runs) {
            count += 1 + run.text.length();
        }
        return count;
    }

    // Keeps the runs as they were read, for choose.
    void keepRuns() {
        all = new ArrayList<Run>(runs);
        for (Run run : all) {
            run.read = run.text;
        }
    }

    // Makes the runs those of the language chosen, each where the moves of the
    // elements chosen put it, and white space collapsed among them alone.
    void choose() {
        if (all == null) {
            return;
        }
        runs = new ArrayList<Run>(all.size());
        double[] pending = noMove();
        for (Run run : all) {
            for (Move move : run.moves) {
                if (SVGPath.areChosen(move.choices)) {
                    move.applyTo(pending);
                }
            }
            if (!SVGPath.areChosen(run.choices)) {
                continue;
            }
            run.text = run.read;
            run.x = pending[0];
            run.y = pending[1];
            run.dx = pending[2];
            run.dy = pending[3];
            pending = noMove();
            runs.add(run);
        }
        collapseSpaces();
    }

    // Collapses the white space of the runs as a browser does: a newline or a
    // tab is a space, spaces one after the other are one, and the text has
    // none at its start and at its end.
    void collapseSpaces() {
        boolean space = true;   // A space before the text: one at its start is left out
        for (Run run : runs) {
            StringBuilder buf = new StringBuilder(run.text.length());
            for (int i = 0; i < run.text.length(); i++) {
                char ch = run.text.charAt(i);
                if (ch == '\n' || ch == '\r' || ch == '\t' || ch == ' ') {
                    if (!space) {
                        buf.append(' ');
                    }
                    space = true;
                } else {
                    buf.append(ch);
                    space = false;
                }
            }
            run.text = buf.toString();
        }
        for (int i = runs.size() - 1; i >= 0; i--) {
            Run run = runs.get(i);
            if (run.text.endsWith(" ")) {
                run.text = run.text.substring(0, run.text.length() - 1);
                break;
            }
            if (!run.text.isEmpty()) {
                break;
            }
        }
    }

    // Places the runs, in the user space of the text element, in the fonts
    // they are given: each where it says or after the run before it, and each
    // chunk, the runs from one that says where it starts to the next, moved
    // by its width as its text-anchor asks. A textPath is a chunk too, whose x is
    // along its path, whose dy is off it, and whose y is none; the text after it
    // goes on from the end of the path.
    void place() {
        double x = 0.0;
        double y = 0.0;
        int chunk = 0;              // The first run of the chunk
        boolean drawn = false;      // A run before has characters
        double down = 0.0;          // How far dy moved the text before the first of them
        SVGCurve.Text curve = null;
        for (int i = 0; i < runs.size(); i++) {
            Run run = runs.get(i);
            if (i == 0 || !Double.isNaN(run.x) || !Double.isNaN(run.y) && run.curve == null || run.curve != curve) {
                anchor(chunk, i);
                chunk = i;
            }
            if (run.curve != curve) {
                if (run.curve == null) {
                    x = curve.curve.endX;
                    y = curve.curve.endY;
                } else {
                    y = down;
                    if (drawn) {
                        x = 0.0;
                        y = 0.0;
                    }
                    x += run.curve.start;
                }
                curve = run.curve;
            }
            if (!Double.isNaN(run.x)) {
                x = run.x;
                if (curve != null) {
                    x += curve.start;
                }
            }
            if (!Double.isNaN(run.y) && curve == null) {
                y = run.y;
            }
            down += run.dy;
            drawn = drawn || !run.text.isEmpty();
            x += run.dx;
            y += run.dy;
            run.width = run.font.stringWidth(run.fontSize, text(run));
            run.px = (float) x;
            run.py = (float) y;
            if (run.baseline == 1) {
                run.py += 0.35f*run.fontSize;
            } else if (run.baseline == 2) {
                run.py += 0.8f*run.fontSize;
            }
            x += run.width;
        }
        anchor(chunk, runs.size());
        for (Run run : runs) {
            if (run.curve != null) {
                run.placeOnCurve();
            }
        }
    }

    // Moves the runs of a chunk by its width as the text-anchor of its first
    // run asks.
    private void anchor(int from, int to) {
        if (from >= to) {
            return;
        }
        // Of its first run with text: the spaces before a tspan collapse to nothing.
        int anchor = runs.get(from).anchor;
        for (int i = from; i < to; i++) {
            String text = runs.get(i).text;
            if (text != null && !text.isEmpty()) {    // Of a width or not, as of a font-size of 0
                anchor = runs.get(i).anchor;
                break;
            }
        }
        if (anchor == 0) {
            return;
        }
        float width = 0f;
        for (int i = from; i < to; i++) {
            width += runs.get(i).width;
        }
        float shift = (anchor == 1) ? -width/2f : -width;
        for (int i = from; i < to; i++) {
            runs.get(i).px += shift;
        }
    }

    // The characters of the run as its font draws them: a core font, which
    // has no minus sign, draws the hyphen-minus for it, as the numbers of a
    // chart are written with it.
    static String text(Run run) {
        return run.font.isCoreFont ? run.text.replace('−', '-') : run.text;
    }

    // How a run is drawn in a gradient: the color and the alpha, and the
    // gradient, or null for the color.
    static final class Paint {
        final int color;
        final float alpha;
        final SVGGradient.Fill gradient;

        Paint(int color, float alpha, SVGGradient.Fill gradient) {
            this.color = color;
            this.alpha = alpha;
            this.gradient = gradient;
        }
    }

    // Returns how a run of the text is drawn in the gradient: the color and the
    // alpha, those given unless the gradient is one color, and the gradient
    // itself, or null when it is one color or cannot be drawn. The bounding box
    // of a gradient in objectBoundingBox units is that of the whole text
    // element, from the ascent to the descent of its fonts, once its runs are
    // placed. reach and spent are as in SVGGradient.fill.
    Paint gradient(SVGGradient g, int color, float alpha, double reach, int[] spent) {
        SVGState state = new SVGState();
        state.matrix = matrix;
        state.viewport = viewport;
        SVGGradient.Fill f = g.fill(state, bounds(), reach, spent);
        if (f == null) {
            return new Paint(color, alpha, null);
        }
        alpha = (float) (((double) alpha)*f.alpha);
        if (f.solid) {
            return new Paint(f.color, alpha, null);
        }
        return new Paint(color, alpha, f);
    }

    // Returns how a run of the text is drawn in the pattern of it, or null when it
    // cannot be. The bounding box is as for a gradient.
    SVGPattern.Fill pattern(SVGPattern.Fill f) {
        SVGPattern.Fill fill = f.pattern.fill(matrix, viewport, bounds());
        if (fill != null) {
            fill.tile = f.tile;
        }
        return fill;
    }

    // Returns two corners of the bounding box of the text, once its runs are
    // placed.
    private List<PathOp> bounds() {
        boolean first = true;
        float x0 = 0f;
        float y0 = 0f;
        float x1 = 0f;
        float y1 = 0f;
        for (Run run : runs) {
            if (text(run).isEmpty() || !(run.fontSize > 0f)) {
                continue;
            }
            for (float[] corner : run.corners(run.font.getAscent(run.fontSize), run.font.getDescent(run.fontSize))) {
                if (first || corner[0] < x0) {
                    x0 = corner[0];
                }
                if (first || corner[1] < y0) {
                    y0 = corner[1];
                }
                if (first || corner[0] > x1) {
                    x1 = corner[0];
                }
                if (first || corner[1] > y1) {
                    y1 = corner[1];
                }
                first = false;
            }
        }
        SVGImage.ShapeBuilder b = new SVGImage.ShapeBuilder();
        b.moveTo((double) x0, (double) y0);
        b.lineTo((double) x1, (double) y1);
        return b.operations;
    }
}   // End of SVGText.java
