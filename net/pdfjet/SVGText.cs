/*
 * SVGText.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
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
    internal List<Move> moves = new List<Move>();   // Of the elements read since the last run

    internal SVGTextCurve curve = null;     // The textPath being read, or null

    // Returns a copy, for other colors, of the same runs until it has its own.
    internal SVGText Copy() {
        return (SVGText) MemberwiseClone();
    }

    // The x, y, dx and dy of an element of a text, NaN where it has none, in the
    // choices of the element: one that is not chosen does not move the first
    // character after it, whose place stays with the elements around it.
    internal sealed class Move {
        internal readonly List<SVGImage.Choice> choices;
        private readonly double[] at;

        internal Move(List<SVGImage.Choice> choices, double[] at) {
            this.choices = choices;
            this.at = at;
        }

        // Sets the x, y, dx and dy the move has on those kept for the first
        // character. A character takes each of them from the element closest
        // to it that has it (SVG 1.1 section 10.5): the move of an element
        // inside replaces what it has, and keeps the others.
        internal void ApplyTo(double[] pending) {
            for (int i = 0; i < 4; i++) {
                if (!double.IsNaN(at[i])) {
                    pending[i] = at[i];
                }
            }
        }
    }

    // Returns the x, y, dx and dy of no element, kept until the first character.
    internal static double[] NoMove() {
        return new double[] {double.NaN, double.NaN, 0.0, 0.0};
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
        internal int baseline;              // 0 alphabetic, 1 middle, 2 hanging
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
        internal List<Move> moves;      // Of the elements that start at the run
        internal String read;           // The text as read, of a text with languages

        // Where the run is placed: its start, on its baseline, and its width.
        internal float px;
        internal float py;
        internal float width;
        internal Font font;

        // Of the characters in a textPath: its path, where px and py are along
        // it and off it, and the letters on it, once they are placed
        internal SVGTextCurve curve = null;
        internal List<SVGLetter> letters = null;

        // Returns a copy, for other colors, which is placed by itself.
        internal Run Copy() {
            return (Run) MemberwiseClone();
        }

        // Places the letters of the run on its path, once the run is placed as
        // if the path were a line: each has the middle of its width on the
        // path, and is turned the way the path goes there. One whose middle is
        // before the start of the path or past its end is not drawn.
        internal void PlaceOnCurve() {
            letters = new List<SVGLetter>();
            List<String> clusters = Clusters(Text(this));
            double along = (double) px;
            for (int i = 0; i < clusters.Count; i++) {
                String cluster = clusters[i];
                float clusterWidth = font.StringWidth(fontSize, cluster);
                float advance = Advance(clusters, i);
                double half = (double) clusterWidth/2.0;
                double cx;
                double cy;
                double cos;
                double sin;
                bool ok = curve.curve.At(along + half, out cx, out cy, out cos, out sin);
                along += (double) advance;
                if (!ok || cluster.Equals(" ")) {
                    continue;
                }
                double down = (double) py;
                SVGLetter letter = new SVGLetter();
                letter.text = cluster;
                letter.cos = cos;
                letter.sin = sin;
                letter.width = clusterWidth;
                letter.x = cx - cos*half - sin*down;
                letter.y = cy - sin*half + cos*down;
                letters.Add(letter);
            }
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
        // or those of each of its letters on a path, in the user space of the
        // text.
        internal List<float[]> Corners(float above, float below) {
            if (curve == null) {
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
            count += 1 + run.text.Length;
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

    // Makes the runs those of the language chosen, each where the moves of the
    // elements chosen put it, and white space collapsed among them alone.
    internal void Choose() {
        if (all == null) {
            return;
        }
        runs = new List<Run>(all.Count);
        double[] pending = NoMove();
        foreach (Run run in all) {
            foreach (Move move in run.moves) {
                if (SVGPath.AreChosen(move.choices)) {
                    move.ApplyTo(pending);
                }
            }
            if (!SVGPath.AreChosen(run.choices)) {
                continue;
            }
            run.text = run.read;
            run.x = pending[0];
            run.y = pending[1];
            run.dx = pending[2];
            run.dy = pending[3];
            pending = NoMove();
            runs.Add(run);
        }
        CollapseSpaces();
    }

    // Collapses the white space of the runs as a browser does: a newline or a
    // tab is a space, spaces one after the other are one, and the text has
    // none at its start and at its end.
    internal void CollapseSpaces() {
        bool space = true;  // A space before the text: one at its start is left out
        foreach (Run run in runs) {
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
            if (run.text.EndsWith(" ", StringComparison.Ordinal)) {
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
            run.width = run.font.StringWidth(run.fontSize, Text(run));
            run.px = (float) x;
            run.py = (float) y;
            if (run.baseline == 1) {
                run.py += 0.35f*run.fontSize;
            } else if (run.baseline == 2) {
                run.py += 0.8f*run.fontSize;
            }
            x += run.width;
        }
        Anchor(chunk, runs.Count);
        foreach (Run run in runs) {
            if (run.curve != null) {
                run.PlaceOnCurve();
            }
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
        SVGGradientFill f = g.Fill(state, Bounds(), reach, ref spent);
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
        SVGPatternFill fill = f.pattern.Fill(matrix, viewport, Bounds());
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
}   // End of SVGText.cs
}   // End of PDFjet.NET namespace
