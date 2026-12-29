/*
 * SVGText.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.ArrayList;
import java.util.Collections;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;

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
    List<PathOp> box = null;        // Two corners of its bounding box, once it is placed
    SVGCurve.Text curve = null;     // The textPath being read, or null
    List<Places> places = new ArrayList<Places>();      // Of the elements being read; never changed in place
    Fit fit = null;                 // The textLength being read, or null

    // The baselines of a text, by the font but for the middle ones and the
    // hanging one, which are about where they are in the fonts of a browser.
    static final int BASELINE_ALPHABETIC = 0;
    static final int BASELINE_CENTRAL = 1;
    static final int BASELINE_HANGING = 2;
    static final int BASELINE_MIDDLE = 3;           // Half of the height of an x
    static final int BASELINE_MATHEMATICAL = 4;
    static final int BASELINE_BOTTOM = 5;
    static final int BASELINE_TOP = 6;

    // The lines of a text-decoration.
    static final int UNDERLINE = 1;
    static final int OVERLINE = 2;
    static final int LINE_THROUGH = 4;

    // Returns a copy, of the same parts.
    @Override
    protected SVGText clone() {
        try {
            return (SVGText) super.clone();
        } catch (CloneNotSupportedException e) {
            throw new IllegalStateException(e);
        }
    }

    /**
     * Where a text or a tspan element puts its characters, those in the elements
     * in it among them: its x, y, dx, dy and rotate, one value for each character
     * (SVG 1.1 section 10.5). The last rotate is that of the rest.
     */
    static final class Places {
        final double[][] at;
        final double[] rotate;
        int count = 0;      // The characters placed so far

        Places(double[][] at, double[] rotate) {
            this.at = at;
            this.rotate = rotate;
        }
    }

    /**
     * The textLength of an element, which its characters are spread or stretched
     * to.
     */
    static final class Fit {
        final double length;
        final boolean glyphs;   // The lengthAdjust: the glyphs are stretched too

        final Fit outer;        // That of an element around it, or null

        Fit(double length, boolean glyphs, Fit outer) {
            this.length = length;
            this.glyphs = glyphs;
            this.outer = outer;
        }
    }

    /**
     * The runs that a textLength is of, and whether they are fitted to it.
     */
    private static final class Fitted {
        final Fit fit;
        final int first;
        int end = 0;
        int depth = 0;
        boolean fitted = false;

        Fitted(Fit fit, int first) {
            this.fit = fit;
            this.first = first;
            for (Fit around = fit.outer; around != null; around = around.outer) {
                depth++;
            }
        }
    }

    /**
     * A text-decoration of a run: its lines, in the paint of the run, or in the
     * color of the element around it that has them.
     */
    static final class Line {
        int kinds;              // UNDERLINE and the like
        boolean own = false;
        int fill;
        float alpha;

        Line(int kinds, int fill, float alpha) {
            this.kinds = kinds;
            this.fill = fill;
            this.alpha = alpha;
        }

        // Returns copies of the lines, or an empty list for none.
        static List<Line> copyOf(List<Line> lines) {
            List<Line> copies = new ArrayList<Line>();
            if (lines != null) {
                for (Line line : lines) {
                    Line copy = new Line(line.kinds, line.fill, line.alpha);
                    copy.own = line.own;
                    copies.add(copy);
                }
            }
            return copies;
        }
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
        int baseline;               // BASELINE_MIDDLE and the like
        double shift = 0.0;         // The baseline-shift, upwards
        double letterSpacing = 0.0;
        double wordSpacing = 0.0;
        double turn = 0.0;          // The rotate of its characters, in degrees
        boolean keepsSpaces = false;    // Its white space is not collapsed
        // Of its element and those around it, the closest last
        List<Places> places = Collections.emptyList();
        Fit fit = null;             // The textLength of the closest of them that has one, or null
        List<Line> lines = new ArrayList<Line>(0);      // Its text-decoration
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
        List<SVGReader.Choice> choices;  // Those of its element, and of the text
        String read;                // The text as read, of a text with languages

        // Where the run is placed: its start, on its baseline, and its width.
        float px;
        float py;
        float width;
        Font font;

        // How far apart its characters are, besides their widths, and how much
        // wider than they are, as its spacing and its textLength ask
        double spacing = 0.0;
        double stretch = 1.0;

        // Of the characters in a textPath: its path, where px and py are along it
        // and off it
        SVGCurve.Text curve = null;
        // The characters placed one by one, on a path, turned or spaced, once they
        // are placed, or null
        List<SVGCurve.Letter> letters = null;

        // Returns a copy, of the same parts.
        @Override
        protected Run clone() {
            try {
                return (Run) super.clone();
            } catch (CloneNotSupportedException e) {
                throw new IllegalStateException(e);
            }
        }

        // Places the letters of the run, once the run is placed: on its path, as if
        // that were a line, each with the middle of its width on the path and
        // turned the way the path goes there, or in a line. One whose middle is
        // before the start of the path or past its end is not drawn.
        private void placeLetters() {
            letters = new ArrayList<SVGCurve.Letter>();
            List<String> clusters = SVGCurve.clusters(drawn());
            double along = (double) px;
            double turnCos = 1.0;
            double turnSin = 0.0;
            if (turn != 0.0) {
                double radians = turn*Math.PI/180.0;
                turnSin = SVGState.steady(Math.sin(radians));
                turnCos = SVGState.steady(Math.cos(radians));
            }
            for (int i = 0; i < clusters.size(); i++) {
                SVGCurve.Letter letter = new SVGCurve.Letter();
                letter.text = clusters.get(i);
                letter.width = font.stringWidth(fontSize, letter.text);
                letter.x = along;
                letter.y = (double) py;
                letter.stretch = stretch;
                double half = ((double) letter.width)*stretch/2.0;
                double middle = along + half;
                along += spaced(clusters, i);
                if (curve != null) {
                    double[] at = curve.curve.at(middle);
                    if (at == null || letter.text.equals(" ")) {
                        continue;
                    }
                    double cos = at[2];
                    double sin = at[3];
                    double down = (double) py;
                    letter.cos = cos;
                    letter.sin = sin;
                    letter.x = at[0] - cos*half - sin*down;
                    letter.y = at[1] - sin*half + cos*down;
                }
                if (turn != 0.0) {
                    double cos = letter.cos;
                    double sin = letter.sin;
                    letter.cos = cos*turnCos - sin*turnSin;
                    letter.sin = sin*turnCos + cos*turnSin;
                }
                letters.add(letter);
            }
        }

        // Returns true when the characters are not as far apart as in the font.
        private boolean isSpaced() {
            return spacing != 0.0 || wordSpacing != 0.0 || stretch != 1.0;
        }

        // Returns the width of the run, with the spacing of its characters.
        private float measured() {
            if (!isSpaced()) {
                return font.stringWidth(fontSize, drawn());
            }
            double width = 0.0;
            List<String> clusters = SVGCurve.clusters(drawn());
            for (int i = 0; i < clusters.size(); i++) {
                width += spaced(clusters, i);
            }
            return (float) width;
        }

        // Returns how far the next of the characters is from one of them, with the
        // spacing.
        private double spaced(List<String> clusters, int i) {
            double advance = (double) advance(clusters, i) + spacing;
            if (clusters.get(i).equals(" ") || clusters.get(i).equals("\u00A0")) {
                advance += wordSpacing;
            }
            return advance*stretch;
        }

        // Returns how far below its baseline the run is drawn.
        private float baselineOffset() {
            switch (baseline) {
            case BASELINE_CENTRAL:
                return 0.35f*fontSize;
            case BASELINE_HANGING:
                return 0.8f*fontSize;
            case BASELINE_MIDDLE:
                return 0.26f*fontSize;
            case BASELINE_MATHEMATICAL:
                return 0.5f*fontSize;
            case BASELINE_BOTTOM:
                return -font.getDescent(fontSize);
            case BASELINE_TOP:
                return font.getAscent(fontSize);
            default:
                return 0f;
            }
        }

        // Returns the characters of the run as its font draws them: a core font,
        // which has no minus sign, draws the hyphen-minus for it, as the numbers of
        // a chart are written with it.
        String drawn() {
            return font.isCoreFont ? text.replace('\u2212', '-') : text;
        }

        // Returns a line of the text-decoration of the run, one of the kinds, as a
        // path in the space of the text, along the run or under each of its letters
        // on a path. It is where a browser has it, and as thick.
        private List<PathOp> decoration(int kind) {
            float thickness = fontSize/10f;
            float middle = thickness;       // Below the baseline by half of the line
            if (kind == OVERLINE) {
                middle = thickness/-2f - font.getAscent(fontSize);
            } else if (kind == LINE_THROUGH) {
                middle = font.getAscent(fontSize)/-3f;
            }
            float above = thickness/2f - middle;
            float below = thickness/2f + middle;
            SVGImage.ShapeBuilder b = new SVGImage.ShapeBuilder();
            if (curve == null) {
                addLine(b, new double[] {1, 0, 0, 1, (double) px, (double) py}, width, above, below);
                return b.operations;
            }
            for (SVGCurve.Letter letter : letters) {
                addLine(b, letter.matrix(), letter.width, above, below);
            }
            return b.operations;
        }

        private static void addLine(SVGImage.ShapeBuilder b, double[] m, float width, float above, float below) {
            float[][] corners = {{0f, -above}, {width, -above}, {width, below}, {0f, below}};
            for (int i = 0; i < corners.length; i++) {
                float[] point = SVGImage.transform(m, corners[i][0], corners[i][1]);
                if (i == 0) {
                    b.moveTo((double) point[0], (double) point[1]);
                } else {
                    b.lineTo((double) point[0], (double) point[1]);
                }
            }
            b.closePath();
        }

        // Returns the lines of the text-decoration that are of the kinds, in the
        // space of the text.
        List<PathOp> linesOf(Line line, int kinds) {
            List<PathOp> operations = new ArrayList<PathOp>();
            for (int kind : new int[] {UNDERLINE, OVERLINE, LINE_THROUGH}) {
                if ((line.kinds & kinds & kind) != 0) {
                    operations.addAll(decoration(kind));
                }
            }
            return operations;
        }

        // Returns the lines that are in the paint of the run.
        List<PathOp> ownLines() {
            List<PathOp> operations = new ArrayList<PathOp>();
            for (Line line : lines) {
                if (line.own) {
                    operations.addAll(linesOf(line, line.kinds));
                }
            }
            return operations;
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
        // those of each of its letters placed one by one, in the user space of the text.
        List<float[]> corners(float above, float below) {
            List<float[]> corners = new ArrayList<float[]>();
            if (letters == null) {
                corners.add(new float[] {px, py - above});
                corners.add(new float[] {px + width, py - above});
                corners.add(new float[] {px, py + below});
                corners.add(new float[] {px + width, py + below});
                return corners;
            }
            for (SVGCurve.Letter letter : letters) {
                double[] m = letter.matrix();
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
            count += 1 + run.text.codePointCount(0, run.text.length());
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

    // Makes the runs those of the language chosen, each where the elements chosen
    // put it, and white space collapsed among them alone.
    void choose() {
        if (all == null) {
            return;
        }
        runs = new ArrayList<Run>(all.size());
        for (Run run : all) {
            if (SVGPath.areChosen(run.choices)) {
                run.text = run.read;
                runs.add(run);
            }
        }
        collapseSpaces();
        spread();
    }

    // What a run counts for as operations, as it is as large as some.
    private static final int RUN_COST = 8;
    // What a gradient or a pattern of a run counts for: each run has its own.
    private static final int PAINT_COST = 50;

    // Gives the characters the places of the elements they are in: a run is
    // divided where a character has one, or a rotate, of its own. A character
    // takes each of x, y, dx and dy from the element closest to it that has it,
    // and a mark stays with its letter. It returns about how much it made, as
    // operations.
    long spread() {
        for (Run run : runs) {
            for (Places places : run.places) {
                places.count = 0;
            }
        }
        long made = 0;
        List<Run> spread = new ArrayList<Run>(runs.size());
        for (Run run : runs) {
            Run part = run.clone();
            part.x = Double.NaN;
            part.y = Double.NaN;
            part.dx = 0.0;
            part.dy = 0.0;
            part.turn = 0.0;
            int start = 0;
            spread.add(part);
            long cost = RUN_COST*(1 + run.lines.size());
            if (run.fillGradient != null || run.fillPattern != null) {
                cost += PAINT_COST;
            }
            if (run.strokeGradient != null || run.strokePattern != null) {
                cost += PAINT_COST;
            }
            if (run.curve != null) {    // Whose letters have their lines each
                made += ((long) RUN_COST)*run.lines.size()*run.text.codePointCount(0, run.text.length());
            }
            int length = 0;
            for (int i = 0; i < run.text.length(); i += length) {
                int c = run.text.codePointAt(i);
                length = Character.charCount(c);
                double[] at = {Double.NaN, Double.NaN, 0.0, 0.0};
                double turn = 0.0;
                boolean more = false;
                for (Places places : run.places) {
                    for (int k = 0; k < 4; k++) {
                        double[] values = places.at[k];
                        if (places.count < values.length) {
                            more = true;
                            if (!Double.isNaN(values[places.count])) {
                                at[k] = values[places.count];
                            }
                        }
                    }
                    if (places.rotate.length > 0) {
                        more = true;
                        turn = places.rotate[Math.min(places.count, places.rotate.length - 1)];
                    }
                    places.count++;
                }
                if (!more && part.turn == 0.0) {
                    break;      // None of the characters after it has either
                }
                if (i > start && (Page.isMark(c) || Font.isJoinerOrRLM(c) || Font.isIgnorable(c))) {
                    continue;
                }
                if (i > 0) {
                    if (Double.isNaN(at[0]) && Double.isNaN(at[1]) && at[2] == 0.0 && at[3] == 0.0
                            && turn == 0.0 && part.turn == 0.0) {
                        continue;
                    }
                    part.text = run.text.substring(start, i);
                    part = run.clone();
                    start = i;
                    spread.add(part);
                    made += cost;
                }
                part.x = at[0];
                part.y = at[1];
                part.dx = at[2];
                part.dy = at[3];
                part.turn = turn;
            }
            part.text = run.text.substring(start);
        }
        runs = spread;
        return made;
    }

    // Returns true when parts of the text are over each other: a fill and a
    // stroke, or a line and the letters.
    boolean overlaps() {
        for (Run run : runs) {
            if (!run.lines.isEmpty() || run.letterSpacing < 0.0
                    || run.fill != Color.transparent && run.stroke != Color.transparent) {
                return true;
            }
        }
        return false;
    }

    // Collapses the white space of the runs as a browser does: a newline or a
    // tab is a space, spaces one after the other are one, and the text has
    // none at its start and at its end.
    void collapseSpaces() {
        boolean space = true;   // A space before the text: one at its start is left out
        for (Run run : runs) {
            if (run.keepsSpaces) {      // As xml:space="preserve" asks
                run.text = run.text.replace("\r\n", " ").replace('\n', ' ').replace('\r', ' ').replace('\t', ' ');
                if (!run.text.isEmpty()) {
                    space = run.text.endsWith(" ");
                }
                continue;
            }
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
            if (run.text.endsWith(" ") && !run.keepsSpaces) {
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
        measure();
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
            run.px = (float) x;
            run.py = (float) y + run.baselineOffset() - (float) run.shift;
            x += (double) run.width;
        }
        anchor(chunk, runs.size());
        for (Run run : runs) {
            if (run.curve != null || run.turn != 0.0 || run.isSpaced()) {
                run.placeLetters();
            }
        }
        box = bounds();
    }

    // Measures the runs in their fonts, with the spacing of their characters, and
    // spreads or stretches those of an element with a textLength to it, those of an
    // element in another first.
    private void measure() {
        List<Fitted> fits = new ArrayList<Fitted>();
        Map<Fit, Fitted> all = new IdentityHashMap<Fit, Fitted>();
        for (int i = 0; i < runs.size(); i++) {
            Run run = runs.get(i);
            run.letters = null;
            run.spacing = run.letterSpacing;
            run.stretch = 1.0;
            run.width = run.measured();
            for (Fit fit = run.fit; fit != null; fit = fit.outer) {
                Fitted of = all.get(fit);
                if (of == null) {
                    of = new Fitted(fit, i);
                    all.put(fit, of);
                    fits.add(of);
                }
                of.end = i + 1;
            }
        }
        Collections.sort(fits, (a, b) -> Integer.compare(b.depth, a.depth));
        for (Fitted of : fits) {
            fitRuns(of, all);
        }
    }

    // Returns the end of the runs from k that are one in the element: those of an
    // element in it that are fitted to a length of their own, or 0 for a run that is
    // in none.
    private int endOfFitted(int k, Fit fit, Map<Fit, Fitted> all) {
        int end = 0;
        for (Fit inner = runs.get(k).fit; inner != fit; inner = inner.outer) {
            Fitted of = all.get(inner);
            if (of.fitted) {
                end = of.end;
            }
        }
        return end;
    }

    // Fits the runs of an element with a textLength to it: n characters have n - 1
    // spaces between them, those of an element in it that are fitted to a length of
    // their own being one. One whose characters start again at an x of their own is
    // left as it is.
    private void fitRuns(Fitted of, Map<Fit, Fitted> all) {
        Fit fit = of.fit;
        double length = 0.0;
        int count = 0;
        int last = -1;      // The last run with a text
        for (int k = of.first; k < of.end;) {
            int end = endOfFitted(k, fit, all);
            boolean fitted = end > 0;
            boolean drawn = false;
            for (end = Math.max(end, k + 1); k < end; k++) {
                Run run = runs.get(k);
                if (run.text.isEmpty()) {
                    continue;
                }
                if (last >= 0) {
                    if (!Double.isNaN(run.x) || !Double.isNaN(run.y)) {
                        return;
                    }
                    length += run.dx;
                }
                length += (double) run.width;
                if (!fitted) {
                    count += SVGCurve.clusters(run.drawn()).size();
                }
                drawn = true;
                last = k;
            }
            if (fitted && drawn) {
                count++;
            }
        }
        if (count == 0 || !(length > 0.0) || !fit.glyphs && count == 1) {
            return;
        }
        of.fitted = true;
        double stretch = fit.length/length;
        double extra = (fit.length - length)/((double) (count - 1));
        for (int k = of.first; k <= last;) {
            int end = endOfFitted(k, fit, all);
            if (end > 0) {      // It keeps its length, and what is after it is moved
                double width = 0.0;
                int latest = -1;
                for (; k < end; k++) {
                    if (!runs.get(k).text.isEmpty()) {
                        width += (double) runs.get(k).width;
                        latest = k;
                    }
                }
                if (latest >= 0 && fit.glyphs) {
                    runs.get(latest).width += (float) (width*(stretch - 1.0));
                } else if (latest >= 0 && latest != last) {
                    runs.get(latest).width += (float) extra;
                }
                continue;
            }
            Run run = runs.get(k);
            if (fit.glyphs) {
                run.stretch = stretch;
                run.width = (float) (((double) run.width)*stretch);
            } else {
                run.spacing += extra;
                run.width = run.measured();
                if (k == last) {
                    run.width -= (float) extra;
                }
            }
            k++;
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
            if (!runs.get(i).text.isEmpty()) {      // Of a width or not, as of a font-size of 0
                anchor = runs.get(i).anchor;
                break;
            }
        }
        boolean moved = false;      // With a dx after the first characters
        boolean first = true;
        double start = 0.0;
        double left = 0.0;
        double right = 0.0;
        for (int i = from; i < to; i++) {
            Run run = runs.get(i);
            if (run.text.isEmpty()) {
                continue;
            }
            double x = (double) run.px;
            if (first) {
                start = x;
                left = x;
                right = x;
            } else if (run.dx != 0.0) {
                moved = true;
            }
            first = false;
            left = Math.min(left, x);
            right = Math.max(right, x + (double) run.width);
        }
        if (moved) {
            double shift = start - left;
            if (anchor == 1) {
                shift = start - (left + right)/2.0;
            } else if (anchor == 2) {
                shift = start - right;
            }
            for (int i = from; i < to; i++) {
                runs.get(i).px += (float) shift;
            }
            return;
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
        SVGGradient.Fill f = g.fill(state, null, box, reach, spent);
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
        SVGPattern.Fill fill = f.pattern.fill(matrix, viewport, box);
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
            if (run.drawn().isEmpty() || !(run.fontSize > 0f)) {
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
