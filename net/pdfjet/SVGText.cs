/*
 * SVGText.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Linq;
using System.Text;

namespace PDFjet.NET {
/// <summary>
/// A text element of an SVG file, with its tspan elements: the runs of its
/// characters, each with where it starts, if it says, and what it is drawn
/// with. The runs are placed when the text is drawn, as their widths are
/// those of the font it is drawn with.
/// </summary>
internal class SVGText {
    // The transform from the user space of the text element to the space of
    // the svg element, and after the svg element is drawn at its size, to the
    // space of the image.
    internal double[] matrix;
    internal double[] viewport;     // Of the svg element it is in, in user units, for its gradients
    internal List<Run> runs = new List<Run>();

    // A tspan with a systemLanguage: an image is read before the language is
    // known, so all the runs are kept as they were read, and the ones drawn are
    // chosen, placed and collapsed when it is drawn.
    internal bool languages = false;
    internal List<Run> all = null;
    internal List<PathOp> box = null;       // Two corners of its bounding box, once its runs are placed

    // While it is read: the textPath, and the places and the textLength of the
    // characters of the element and those around it, or null
    internal SVGTextCurve curve = null;
    internal List<SVGTextPlaces> places = null;
    internal SVGTextFit fit = null;

    // The lines of a text-decoration
    internal const int UNDERLINE = 1;
    internal const int OVERLINE = 2;
    internal const int LINE_THROUGH = 4;

    // The baselines of a text, by the font but for the middle ones and the
    // hanging one, which are about where they are in the fonts of a browser.
    internal const int BASELINE_ALPHABETIC = 0;
    internal const int BASELINE_CENTRAL = 1;
    internal const int BASELINE_HANGING = 2;
    internal const int BASELINE_MIDDLE = 3;     // Half of the height of an x
    internal const int BASELINE_MATHEMATICAL = 4;
    internal const int BASELINE_BOTTOM = 5;
    internal const int BASELINE_TOP = 6;

    // What a run counts for as operations, as it is as large as some, and what a
    // gradient or a pattern of a run does: each run has its own.
    private const int RUN_COST = 8;
    private const int PAINT_COST = 50;

    // Returns a copy, for other colors, of the same runs until it has its own.
    internal SVGText Copy() {
        return (SVGText) MemberwiseClone();
    }

    // The characters of a text or a tspan element between the elements in it.
    internal sealed class Run {
        internal String text;
        internal double x = double.NaN;     // Where the run starts, if it says: a new chunk
        internal double y = double.NaN;
        internal double dx = 0.0;           // How far it moves from where the run before it ends
        internal double dy = 0.0;
        internal float fontSize;
        internal int weight;                // The font-weight, 400 normal and 700 bold
        internal bool italic;
        internal int family;                // BundledFonts.SANS, SERIF or MONO
        internal int anchor;                // 0 start, 1 middle, 2 end
        internal int baseline;              // BASELINE_MIDDLE and the like
        internal double shift = 0.0;        // The baseline-shift, upwards
        internal double letterSpacing = 0.0;
        internal double wordSpacing = 0.0;
        internal double turn = 0.0;         // The rotate of its characters, in degrees
        internal bool keepsSpaces = false;  // Its white space is not collapsed
        internal List<SVGTextPlaces> places = null;     // Of its element and those around it, the closest last
        internal SVGTextFit fit = null;     // The textLength of the closest of them that has one, or null
        internal List<SVGTextLine> lines = null;    // Its text-decoration, or null
        internal int fill;
        internal int stroke;
        internal float fillAlpha;
        internal float strokeAlpha;
        internal float strokeWidth;         // In the user space of the text element
        internal SVGGradient fillGradient;  // The gradient the fill is, or null
        internal SVGGradient strokeGradient;    // The gradient the stroke is, or null
        internal SVGPatternFill fillPattern;    // The same of a pattern, without where its tiles are
        internal SVGPatternFill strokePattern;
        internal bool strokeFirst;
        internal JoinStyle lineJoin;
        internal float miterLimit;
        internal bool invisible;        // It keeps its place in the text, and a clip path leaves it out
        internal List<SVGImage.Choice> choices;  // Those of its element, and of the text
        internal String read;           // The text as read, of a text with languages

        // Where the run is placed: its start, on its baseline, and its width.
        internal float px;
        internal float py;
        internal float width;
        internal Font font;

        // How far apart its characters are, besides their widths, and how much
        // wider than they are, as its spacing and its textLength ask
        internal double spacing = 0.0;
        internal double stretch = 1.0;

        // Of the characters in a textPath: its path, where px and py are along
        // it and off it
        internal SVGTextCurve curve = null;
        // The characters placed one by one, on a path, turned or spaced, once
        // they are placed, or null
        internal List<SVGLetter> letters = null;

        // Sets the x, y, dx and dy the run says, and its rotate.
        internal void PlaceAt(double[] at, double turn) {
            x = at[0];
            y = at[1];
            dx = at[2];
            dy = at[3];
            this.turn = turn;
        }

        // Returns a copy, for other colors, which is placed by itself.
        internal Run Copy() {
            return (Run) MemberwiseClone();
        }

        // Places the letters of the run, once the run is placed: on its path, as
        // if that were a line, each with the middle of its width on the path and
        // turned the way the path goes there, or in a line. One whose middle is
        // before the start of the path or past its end is not drawn.
        internal void PlaceLetters() {
            letters = new List<SVGLetter>();
            List<String> clusters = Clusters(Text(this));
            double along = (double) px;
            double turnCos = 1.0;
            double turnSin = 0.0;
            if (turn != 0.0) {
                turnCos = SVGState.Steady(Math.Cos(turn * Math.PI / 180.0));
                turnSin = SVGState.Steady(Math.Sin(turn * Math.PI / 180.0));
            }
            for (int i = 0; i < clusters.Count; i++) {
                String cluster = clusters[i];
                SVGLetter letter = new SVGLetter();
                letter.text = cluster;
                letter.x = along;
                letter.y = (double) py;
                letter.width = font.StringWidth(fontSize, cluster);
                letter.stretch = stretch;
                double half = ((double) letter.width)*stretch/2.0;
                double middle = along + half;
                along += Spaced(clusters, i);
                if (curve != null) {
                    double cx;
                    double cy;
                    double cos;
                    double sin;
                    if (!curve.curve.At(middle, out cx, out cy, out cos, out sin) || cluster.Equals(" ")) {
                        continue;
                    }
                    double down = (double) py;
                    letter.cos = cos;
                    letter.sin = sin;
                    letter.x = cx - cos*half - sin*down;
                    letter.y = cy - sin*half + cos*down;
                }
                if (turn != 0.0) {
                    double cos = letter.cos;
                    double sin = letter.sin;
                    letter.cos = cos*turnCos - sin*turnSin;
                    letter.sin = sin*turnCos + cos*turnSin;
                }
                letters.Add(letter);
            }
        }

        // Returns true when the characters are not as far apart as in the font.
        internal bool IsSpaced() {
            return spacing != 0.0 || wordSpacing != 0.0 || stretch != 1.0;
        }

        // Returns the width of the run, with the spacing of its characters.
        internal float Measured() {
            if (!IsSpaced()) {
                return font.StringWidth(fontSize, Text(this));
            }
            double sum = 0.0;
            List<String> clusters = Clusters(Text(this));
            for (int i = 0; i < clusters.Count; i++) {
                sum += Spaced(clusters, i);
            }
            return (float) sum;
        }

        // Returns how far the next of the characters is from one of them, with
        // the spacing.
        private double Spaced(List<String> clusters, int i) {
            double advance = (double) Advance(clusters, i) + spacing;
            if (clusters[i].Equals(" ") || clusters[i].Equals("\u00A0")) {
                advance += wordSpacing;
            }
            return advance * stretch;
        }

        // Returns how far below its baseline the run is drawn.
        internal float BaselineOffset() {
            switch (baseline) {
                case BASELINE_CENTRAL:
                    return 0.35f * fontSize;
                case BASELINE_HANGING:
                    return 0.8f * fontSize;
                case BASELINE_MIDDLE:
                    return 0.26f * fontSize;
                case BASELINE_MATHEMATICAL:
                    return 0.5f * fontSize;
                case BASELINE_BOTTOM:
                    return -font.GetDescent(fontSize);
                case BASELINE_TOP:
                    return font.GetAscent(fontSize);
                default:
                    return 0f;
            }
        }

        // Returns a line of the text-decoration of the run, one of the kinds, as
        // a path in the space of the text, along the run or under each of its
        // letters on a path. It is where a browser has it, and as thick.
        private List<PathOp> Decoration(int kind) {
            float thickness = fontSize / 10f;
            float middle = thickness;   // Below the baseline by half of the line
            if (kind == OVERLINE) {
                middle = (float) (thickness / -2f) - font.GetAscent(fontSize);
            } else if (kind == LINE_THROUGH) {
                middle = font.GetAscent(fontSize) / -3f;
            }
            float above = (float) (thickness / 2f) - middle;
            float below = (float) (thickness / 2f) + middle;
            SVGReader.Builder b = new SVGReader.Builder();
            if (curve == null) {
                AddQuad(b, new double[] {1.0, 0.0, 0.0, 1.0, (double) px, (double) py}, width, above, below);
                return b.operations;
            }
            if (letters != null) {
                foreach (SVGLetter letter in letters) {
                    AddQuad(b, letter.Matrix(), letter.width, above, below);
                }
            }
            return b.operations;
        }

        private static void AddQuad(SVGReader.Builder b, double[] m, float width, float above, float below) {
            float[] corner = SVGImage.Transform(m, 0f, -above);
            b.MoveTo((double) corner[0], (double) corner[1]);
            corner = SVGImage.Transform(m, width, -above);
            b.LineTo((double) corner[0], (double) corner[1]);
            corner = SVGImage.Transform(m, width, below);
            b.LineTo((double) corner[0], (double) corner[1]);
            corner = SVGImage.Transform(m, 0f, below);
            b.LineTo((double) corner[0], (double) corner[1]);
            b.ClosePath();
        }

        // Returns the lines of the text-decoration that are of the kinds, in the
        // space of the text.
        internal List<PathOp> LinesOf(SVGTextLine line, int kinds) {
            List<PathOp> operations = new List<PathOp>();
            foreach (int kind in new int[] {UNDERLINE, OVERLINE, LINE_THROUGH}) {
                if ((line.kinds & kinds & kind) != 0) {
                    operations.AddRange(Decoration(kind));
                }
            }
            return operations;
        }

        // Returns the lines that are in the paint of the run.
        internal List<PathOp> OwnLines() {
            List<PathOp> operations = new List<PathOp>();
            if (lines != null) {
                foreach (SVGTextLine line in lines) {
                    if (line.own) {
                        operations.AddRange(LinesOf(line, line.kinds));
                    }
                }
            }
            return operations;
        }

        // Returns how far the next of the characters is from one of them, the
        // kerning between them in it.
        internal float Advance(List<String> clusters, int i) {
            if (i + 1 == clusters.Count) {
                return font.StringWidth(fontSize, clusters[i]);
            }
            return (float) (font.StringWidth(fontSize, clusters[i] + clusters[i + 1])
                    - font.StringWidth(fontSize, clusters[i + 1]));
        }

        // Returns the characters of the string, each with the marks, the
        // joiners and what else is not drawn after it.
        internal static List<String> Clusters(String text) {
            List<String> clusters = new List<String>(text.Length);
            int start = 0;
            for (int i = 0; i < text.Length; i += Util.CharCount(text, i)) {
                int c = Util.CodePointAt(text, i);
                if (i > start && !Page.IsMark(c) && !Font.IsJoinerOrRLM(c) && !Font.IsIgnorable(c)) {
                    clusters.Add(text.Substring(start, i - start));
                    start = i;
                }
            }
            if (start < text.Length) {
                clusters.Add(text.Substring(start));
            }
            return clusters;
        }

        // Returns the corners of the run, from above its baseline to below it,
        // or those of each of its letters placed one by one, in the user space of
        // the text.
        internal List<float[]> Corners(float above, float below) {
            if (letters == null) {
                return new List<float[]> {
                    new float[] {px, (float) (py - above)}, new float[] {(float) (px + width), (float) (py - above)},
                    new float[] {px, (float) (py + below)}, new float[] {(float) (px + width), (float) (py + below)}};
            }
            List<float[]> corners = new List<float[]>(4*letters.Count);
            foreach (SVGLetter letter in letters) {
                double[] m = letter.Matrix();
                corners.Add(SVGImage.Transform(m, 0f, -above));
                corners.Add(SVGImage.Transform(m, letter.width, -above));
                corners.Add(SVGImage.Transform(m, 0f, below));
                corners.Add(SVGImage.Transform(m, letter.width, below));
            }
            return corners;
        }

        // Returns true when the run has glyphs for a clip path to clip with.
        internal bool Clips() {
            return text.Length > 0 && fontSize > 0f && !invisible;
        }
    }

    // Returns true when the text has glyphs for a clip path to clip with.
    internal bool Clips() {
        foreach (Run run in runs) {
            if (run.Clips()) {
                return true;
            }
        }
        return false;
    }

    // Returns what a clip path writes for the text, as operations.
    internal int Operations() {
        int count = 0;
        foreach (Run run in runs) {
            count += 1 + Util.CodePointCount(run.text);
        }
        return count;
    }

    // Keeps the runs as they were read, for Choose.
    internal void KeepRuns() {
        all = new List<Run>(runs);
        foreach (Run run in all) {
            run.read = run.text;
        }
    }

    // Makes the runs those of the language chosen, each where the places of its
    // characters put it, and white space collapsed among them alone.
    internal void Choose() {
        if (all == null) {
            return;
        }
        runs = new List<Run>(all.Count);
        foreach (Run run in all) {
            if (SVGPath.AreChosen(run.choices)) {
                run.text = run.read;
                runs.Add(run);
            }
        }
        CollapseSpaces();
        Spread();
    }

    // Gives the characters the places of the elements they are in: a run is
    // divided where a character has one, or a rotate, of its own. A character
    // takes each of x, y, dx and dy from the element closest to it that has it,
    // and a mark stays with its letter. It returns about how much it made, as
    // operations.
    internal long Spread() {
        foreach (Run run in runs) {
            if (run.places != null) {
                foreach (SVGTextPlaces places in run.places) {
                    places.count = 0;
                }
            }
        }
        long made = 0;
        List<Run> parts = new List<Run>(runs.Count);
        double[] at = new double[4];
        foreach (Run run in runs) {
            Run part = run.Copy();
            part.PlaceAt(NO_PLACE, 0.0);
            parts.Add(part);
            int start = 0;
            int lines = (run.lines == null) ? 0 : run.lines.Count;
            int cost = RUN_COST * (1 + lines);
            if (run.fillGradient != null || run.fillPattern != null) {
                cost += PAINT_COST;
            }
            if (run.strokeGradient != null || run.strokePattern != null) {
                cost += PAINT_COST;
            }
            if (run.curve != null) {    // Whose letters have their lines each
                made += ((long) RUN_COST) * lines * Util.CodePointCount(run.text);
            }
            for (int i = 0; i < run.text.Length; i += Util.CharCount(run.text, i)) {
                int c = Util.CodePointAt(run.text, i);
                NO_PLACE.CopyTo(at, 0);
                double turn = 0.0;
                bool more = false;
                if (run.places != null) {
                    foreach (SVGTextPlaces places in run.places) {
                        more = places.Take(at, ref turn) || more;
                    }
                }
                if (!more && part.turn == 0.0) {
                    break;      // None of the characters after it has either
                }
                if (i > start && (Page.IsMark(c) || Font.IsJoinerOrRLM(c) || Font.IsIgnorable(c))) {
                    continue;
                }
                if (i > 0) {
                    if (double.IsNaN(at[0]) && double.IsNaN(at[1]) && at[2] == 0.0 && at[3] == 0.0
                            && turn == 0.0 && part.turn == 0.0) {
                        continue;
                    }
                    part.text = run.text.Substring(start, i - start);
                    part = run.Copy();
                    start = i;
                    parts.Add(part);
                    made += cost;
                }
                part.PlaceAt(at, turn);
            }
            part.text = run.text.Substring(start);
        }
        runs = parts;
        return made;
    }

    private static readonly double[] NO_PLACE = {double.NaN, double.NaN, 0.0, 0.0};

    // Returns true when parts of the text are over each other: a fill and a
    // stroke, or a line and the letters.
    internal bool Overlaps() {
        foreach (Run run in runs) {
            if ((run.lines != null && run.lines.Count > 0) || run.letterSpacing < 0.0
                    || (run.fill != Color.transparent && run.stroke != Color.transparent)) {
                return true;
            }
        }
        return false;
    }

    // Collapses the white space of the runs as a browser does: a newline or a
    // tab is a space, spaces one after the other are one, and the text has
    // none at its start and at its end.
    internal void CollapseSpaces() {
        bool space = true;  // A space before the text: one at its start is left out
        foreach (Run run in runs) {
            if (run.keepsSpaces) {  // As xml:space="preserve" asks
                run.text = run.text.Replace("\r\n", " ").Replace('\n', ' ').Replace('\r', ' ').Replace('\t', ' ');
                if (run.text.Length > 0) {
                    space = run.text[run.text.Length - 1] == ' ';
                }
                continue;
            }
            StringBuilder buf = new StringBuilder(run.text.Length);
            foreach (char ch in run.text) {
                if (ch == '\n' || ch == '\r' || ch == '\t' || ch == ' ') {
                    if (!space) {
                        buf.Append(' ');
                    }
                    space = true;
                } else {
                    buf.Append(ch);
                    space = false;
                }
            }
            run.text = buf.ToString();
        }
        for (int i = runs.Count - 1; i >= 0; i--) {
            Run run = runs[i];
            if (run.text.EndsWith(" ", StringComparison.Ordinal) && !run.keepsSpaces) {
                run.text = run.text.Substring(0, run.text.Length - 1);
                break;
            }
            if (run.text.Length > 0) {
                break;
            }
        }
    }

    // Places the runs, in the user space of the text element, in the fonts
    // they are given: each where it says or after the run before it, and each
    // chunk, the runs from one that says where it starts to the next, moved
    // by its width as its text-anchor asks. A textPath is a chunk too, whose x
    // is along its path, whose dy is off it, and whose y is none; the text
    // after it goes on from the end of the path.
    internal void Place() {
        Measure();
        double x = 0.0;
        double y = 0.0;
        int chunk = 0;      // The first run of the chunk
        bool drawn = false; // A run before has characters
        double down = 0.0;  // How far dy moved the text before the first of them
        SVGTextCurve curve = null;
        for (int i = 0; i < runs.Count; i++) {
            Run run = runs[i];
            if (i == 0 || !double.IsNaN(run.x) || (!double.IsNaN(run.y) && run.curve == null)
                    || run.curve != curve) {
                Anchor(chunk, i);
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
            if (!double.IsNaN(run.x)) {
                x = run.x;
                if (curve != null) {
                    x += curve.start;
                }
            }
            if (!double.IsNaN(run.y) && curve == null) {
                y = run.y;
            }
            down += run.dy;
            drawn = drawn || run.text.Length > 0;
            x += run.dx;
            y += run.dy;
            run.px = (float) x;
            run.py = (float) (((float) y + run.BaselineOffset()) - (float) run.shift);
            x += run.width;
        }
        Anchor(chunk, runs.Count);
        foreach (Run run in runs) {
            if (run.curve != null || run.turn != 0.0 || run.IsSpaced()) {
                run.PlaceLetters();
            }
        }
        box = Bounds();
    }

    // Measures the runs in their fonts, with the spacing of their characters,
    // and spreads or stretches those of an element with a textLength to it,
    // those of an element in another first.
    private void Measure() {
        List<SVGTextFit> fits = new List<SVGTextFit>();
        Dictionary<SVGTextFit, SVGTextFitted> all = new Dictionary<SVGTextFit, SVGTextFitted>();
        for (int i = 0; i < runs.Count; i++) {
            Run run = runs[i];
            run.letters = null;
            run.spacing = run.letterSpacing;
            run.stretch = 1.0;
            run.width = run.Measured();
            for (SVGTextFit fit = run.fit; fit != null; fit = fit.outer) {
                SVGTextFitted of;
                if (!all.TryGetValue(fit, out of)) {
                    of = new SVGTextFitted();
                    of.first = i;
                    for (SVGTextFit around = fit.outer; around != null; around = around.outer) {
                        of.depth++;
                    }
                    all[fit] = of;
                    fits.Add(fit);
                }
                of.end = i + 1;
            }
        }
        // OrderByDescending keeps the order of those of the same depth
        foreach (SVGTextFit fit in fits.OrderByDescending(fit => all[fit].depth)) {
            FitRuns(fit, all);
        }
    }

    // Returns the end of the runs from k that are one for the textLength, and
    // whether they are fitted to a length of their own.
    private int UnitEnd(SVGTextFit fit, Dictionary<SVGTextFit, SVGTextFitted> all, int k, out bool fitted) {
        int end = k + 1;
        fitted = false;
        for (SVGTextFit inner = runs[k].fit; inner != fit; inner = inner.outer) {
            if (all[inner].fitted) {
                end = all[inner].end;
                fitted = true;
            }
        }
        return end;
    }

    // Fits the runs of an element with a textLength to it: n characters have n - 1
    // spaces between them, those of an element in it that are fitted to a length of
    // their own being one. One whose characters start again at an x of their own is
    // left as it is.
    private void FitRuns(SVGTextFit fit, Dictionary<SVGTextFit, SVGTextFitted> all) {
        SVGTextFitted of = all[fit];
        double length = 0.0;
        int count = 0;
        int last = -1;      // The last run with a text
        int k = of.first;
        while (k < of.end) {
            bool fitted;
            int end = UnitEnd(fit, all, k, out fitted);
            bool drawn = false;
            for (; k < end; k++) {
                Run run = runs[k];
                if (run.text.Length == 0) {
                    continue;
                }
                if (last >= 0) {
                    if (!double.IsNaN(run.x) || !double.IsNaN(run.y)) {
                        return;
                    }
                    length += run.dx;
                }
                length += (double) run.width;
                if (!fitted) {
                    count += Run.Clusters(Text(run)).Count;
                }
                drawn = true;
                last = k;
            }
            if (fitted && drawn) {
                count++;
            }
        }
        if (count == 0 || !(length > 0.0) || (!fit.glyphs && count == 1)) {
            return;
        }
        of.fitted = true;
        double stretch = fit.length/length;
        double extra = (fit.length - length)/(double) (count - 1);
        k = of.first;
        while (k <= last) {
            bool fitted;
            int end = UnitEnd(fit, all, k, out fitted);
            if (fitted) {   // It keeps its length, and what is after it is moved
                double width = 0.0;
                int final = -1;
                for (; k < end; k++) {
                    if (runs[k].text.Length > 0) {
                        width += (double) runs[k].width;
                        final = k;
                    }
                }
                if (final >= 0 && fit.glyphs) {
                    runs[final].width += (float) (width*(stretch - 1.0));
                } else if (final >= 0 && final != last) {
                    runs[final].width += (float) extra;
                }
                continue;
            }
            Run one = runs[k];
            if (fit.glyphs) {
                one.stretch = stretch;
                one.width = (float) (((double) one.width)*stretch);
            } else {
                one.spacing += extra;
                one.width = one.Measured();
                if (k == last) {
                    one.width -= (float) extra;
                }
            }
            k++;
        }
    }

    // Moves the runs of a chunk by its width as the text-anchor of its first
    // run asks.
    private void Anchor(int from, int to) {
        if (from >= to) {
            return;
        }
        // Of its first run with text: the spaces before a tspan collapse to nothing.
        int anchor = runs[from].anchor;
        for (int i = from; i < to; i++) {
            if (!String.IsNullOrEmpty(runs[i].text)) {  // Of a width or not, as of a font-size of 0
                anchor = runs[i].anchor;
                break;
            }
        }
        bool moved = false;     // With a dx after the first characters
        bool first = true;
        double start = 0.0;
        double left = 0.0;
        double right = 0.0;
        for (int i = from; i < to; i++) {
            Run run = runs[i];
            if (run.text.Length == 0) {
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
            left = SVGBox.Least(left, x);
            right = SVGBox.Most(right, x + (double) run.width);
        }
        if (moved) {
            double by = start - left;
            if (anchor == 1) {
                by = start - (left + right)/2.0;
            } else if (anchor == 2) {
                by = start - right;
            }
            for (int i = from; i < to; i++) {
                runs[i].px += (float) by;
            }
            return;
        }
        if (anchor == 0) {
            return;
        }
        float width = 0f;
        for (int i = from; i < to; i++) {
            width += runs[i].width;
        }
        float shift = (anchor == 1) ? -width/2f : -width;
        for (int i = from; i < to; i++) {
            runs[i].px += shift;
        }
    }

    // The characters of the run as its font draws them: a core font, which
    // has no minus sign, draws the hyphen-minus for it, as the numbers of a
    // chart are written with it.
    internal static String Text(Run run) {
        return run.font.isCoreFont ? run.text.Replace('−', '-') : run.text;
    }

    // Returns the gradient a run of the text is drawn in, or null when it is one
    // color or cannot be drawn, and sets the color and the alpha to those it is
    // drawn with: they stay as given unless the gradient is one color. The
    // bounding box of a gradient in objectBoundingBox units is that of the
    // whole text element, from the ascent to the descent of its fonts, once its
    // runs are placed. spent is as in Fill.
    internal SVGGradientFill Gradient(
            SVGGradient g, ref int color, ref float alpha, double reach, ref int spent) {
        SVGState state = new SVGState();
        state.matrix = matrix;
        state.viewport = viewport;
        SVGGradientFill f = g.Fill(state, null, box, reach, ref spent);
        if (f == null) {
            return null;
        }
        alpha = (float) (((double) alpha) * f.alpha);
        if (f.solid) {
            color = f.color;
            return null;
        }
        return f;
    }

    // Returns how a run of the text is drawn in the pattern of it, or null when
    // it cannot be. The bounding box is as for a gradient.
    internal SVGPatternFill Pattern(SVGPatternFill f) {
        SVGPatternFill fill = f.pattern.Fill(matrix, viewport, box);
        if (fill != null) {
            fill.tile = f.tile;
        }
        return fill;
    }

    // Returns two corners of the bounding box of the text, once its runs are
    // placed.
    private List<PathOp> Bounds() {
        bool first = true;
        float x0 = 0f;
        float y0 = 0f;
        float x1 = 0f;
        float y1 = 0f;
        foreach (Run run in runs) {
            if (Text(run).Length == 0 || !(run.fontSize > 0f)) {
                continue;
            }
            foreach (float[] corner in run.Corners(run.font.GetAscent(run.fontSize),
                    run.font.GetDescent(run.fontSize))) {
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
        return new List<PathOp> {new PathOp('M', x0, y0), new PathOp('L', x1, y1)};
    }
}

/// <summary>
/// What an element says of the places of its characters: the lists of its x, y,
/// dx and dy, NaN where one cannot be read, and of its rotate, and how many
/// characters have taken theirs.
/// </summary>
internal sealed class SVGTextPlaces {
    internal readonly double[][] at;
    internal readonly List<double> rotate = new List<double>();
    internal int count = 0;

    internal SVGTextPlaces(double[] x, double[] y, double[] dx, double[] dy) {
        at = new double[][] {x, y, dx, dy};
    }

    // Returns how many values there are.
    internal int Count() {
        int values = rotate.Count;
        foreach (double[] list in at) {
            values += list.Length;
        }
        return values;
    }

    // Sets the place of the next character where the element has one, and returns
    // true when it has one or a rotate.
    internal bool Take(double[] place, ref double turn) {
        bool more = false;
        for (int i = 0; i < 4; i++) {
            if (count < at[i].Length) {
                more = true;
                if (!double.IsNaN(at[i][count])) {
                    place[i] = at[i][count];
                }
            }
        }
        if (rotate.Count > 0) {
            more = true;
            turn = rotate[Math.Min(count, rotate.Count - 1)];
        }
        count++;
        return more;
    }
}

/// <summary>
/// The textLength of an element, which its characters are spread or stretched to.
/// </summary>
internal sealed class SVGTextFit {
    internal readonly double length;
    internal readonly bool glyphs;      // The lengthAdjust: the glyphs are stretched too
    internal readonly SVGTextFit outer; // That of an element around it, or null

    internal SVGTextFit(double length, bool glyphs, SVGTextFit outer) {
        this.length = length;
        this.glyphs = glyphs;
        this.outer = outer;
    }
}

/// <summary>
/// The runs that a textLength is of, and whether they are fitted to it.
/// </summary>
internal sealed class SVGTextFitted {
    internal int first = 0;
    internal int end = 0;
    internal int depth = 0;
    internal bool fitted = false;
}

/// <summary>
/// A text-decoration of a run: its lines, in the paint of the run, or in the
/// color of the element around it that has them.
/// </summary>
internal sealed class SVGTextLine {
    internal int kinds = 0;     // SVGText.UNDERLINE and the like
    internal bool own = false;
    internal int fill = Color.black;
    internal float alpha = 1f;

    internal SVGTextLine Copy() {
        return (SVGTextLine) MemberwiseClone();
    }

    // Returns a list of copies of the lines, or null for none.
    internal static List<SVGTextLine> CopyOf(List<SVGTextLine> lines) {
        if (lines == null) {
            return null;
        }
        List<SVGTextLine> copies = new List<SVGTextLine>(lines.Count);
        foreach (SVGTextLine line in lines) {
            copies.Add(line.Copy());
        }
        return copies;
    }
}
}   // End of PDFjet.NET namespace
