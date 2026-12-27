/*
 * TextFrame.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Text;

namespace PDFjet.NET {
/// <summary>
/// Paragraphs of text lines, wrapped at the width of the frame, with an optional
/// border. A frame with a height draws as much of the text as fits and keeps the
/// rest for the next frame, so text flows from frame to frame. A frame without a
/// height draws all of the text. Drawing consumes the text: a second DrawOn
/// draws what is left, so build a new frame to draw the same text again.
///
/// Use a TextFrame for text that continues from one frame to the next: the
/// columns of an article, or the pages of a long text. Use a TextColumn to
/// draw paragraphs in one place, with justified text or a rotation, and a
/// TextBlock for one run of text in one font. Please see Example_14 and
/// Example_15.
/// </summary>
public class TextFrame : IDrawable {
    /// <summary>
    /// Told of each line of text as the frame draws it: the line as drawn, its
    /// text, font, size and color, at x, the left of its first letter, and y,
    /// its baseline; and the text line of the paragraph it is a piece of, or
    /// null for a list's label, so that a program can tell which of its text a
    /// point on the page is (hit testing). The pieces of a source are drawn in
    /// the order of its text, whole words, or a word cut at a soft hyphen
    /// (ending with a hyphen) or where it does not fit.
    ///
    /// Two things to know when matching the pieces with their sources: a space
    /// at the start of a text line (before a bold word, say) is drawn at the end
    /// of the piece before it, so it comes with the source before; and a word's
    /// soft hyphens (U+00AD) where it is not broken stay in the text of its
    /// piece, drawn as nothing.
    /// </summary>
    public delegate void Listener(TextLine line, float x, float y, TextLine source);

    private Listener listener;
    private float lineSpacing = 1f;
    // The space between paragraphs that SetParagraphGap sets, in points, and
    // whether it was set: the rows are then off the grid
    private float paragraphGap;
    private bool hasParagraphGap;
    // SetWordProcessorLayout: the paragraphs laid out as in a word processor
    private bool wordProcessor = false;
    // SetFirstRowAscent: how far under the frame's top the baseline of a first
    // row that hangs is at least; and how far the last one drawn needed to be
    // for its own text
    private float firstRowAscent = 0f;
    private float firstRowNeeds = 0f;
    // Whether the token is the rest of a word longer than a row, of text lines
    // joined with no space between, begun on a row before
    private bool inLongWord = false;
    private List<Paragraph> paragraphs;
    private float x;
    private float y;
    private float w;
    private float h;
    private float textBottom = 0f;      // The bottom of the text drawn by the last DrawOn
    // The text line that sets the grid of the lines, found the first time the
    // frame places a row, and whether it was looked for
    private TextLine gridLine = null;
    private bool gridFound = false;
    private bool gridInHeading = false; // Whether it is a heading's
    private bool border = false;
    private float[] borderColor = {0f, 0f, 0f};
    private float borderWidth = 0.5f;
    private String borderPattern = "[] 0";

    // The text that is not drawn yet starts at this paragraph, at this text line
    // of the paragraph and at this token of the text line. The tokens are null
    // when the text line has not been started.
    private int paragraphIndex = 0;
    private int lineIndex = 0;
    private List<String> tokens = null;
    private int tokenIndex = 0;

    // The row of text being drawn: where the text goes next, whether the row can
    // take more text, whether the frame has a row yet, and where the next row goes.
    private float xText;
    private float yText;
    private bool rowOpen;
    private bool rowPlaced;
    // True while the open row is the first of the frame.
    private bool firstRow;
    // True while the open row is the first of the frame, just under its top.
    private bool rowHangs;
    // The rows are on the lines of the grid, counted from 0 at the top of the
    // frame. The open row, or the row drawn last, is on line rowIndex, and the
    // next row goes on line nextIndex or lower: one line under the row before,
    // two lines after a paragraph, with the empty line between. A row of text
    // larger than the grid's goes lower, by whole lines, for what its larger
    // text rises above the ascent of the grid's text (rowAbove) and what the
    // larger text of the row before reaches below its descent (belowExtra).
    // The row's base and the extra below it, which its line is counted from,
    // are kept while it is open.
    private int rowIndex;
    private int nextIndex;
    private int rowBase;
    private float rowBelow;         // The extra below the row before the open one
    private float belowExtra;       // The extra below the row drawn last
    private int rowEmpty;           // The empty lines of the grid above the open row
    // With SetParagraphGap, how far the rows are below their lines of the
    // grid, in points: of the rows from here on, and of the open row
    private float shift;
    private float rowShift;
    private float rowAbove;         // The extra above of the text lines on the open row
    private float rowDescent;       // The deepest descent of the text lines on the open row
    private float rowBottom;        // The bottom of the last row drawn
    // True when the row has room for the first word of the next text line,
    // which goes on from the last word of this one: see Paragraph.AddJoined.
    private bool joinReserved;
    // True when the next text line starts with the space after the last word
    // of this one: see Paragraph.SpaceMovesToNext.
    private bool leadingSpace;
    // True when the row ends where a space moved to the next text line, and
    // the word that has it goes on the next row: the space is drawn after the
    // last word of the row, so that the word break is in the text.
    private bool rowEndSpace;
    // The paragraph whose structure element the text of the rows belongs to,
    // and the element. A paragraph is one element however many rows it takes;
    // one that the frame draws the rest of on another page gets an element of
    // its own there, since an element belongs to the page it is drawn on.
    private Paragraph elementParagraph;
    private StructElement element;
    // The paragraph that an earlier frame drew the start of and this one goes
    // on with, or null: its label and its heading are not drawn or noted again.
    private Paragraph continuedParagraph;
    // The index of the paragraph that has text drawn, and so its label, by this
    // DrawOn or one before (SetWordProcessorLayout): a first row of spaces
    // only, justified, draws nothing, and the label goes with the next
    private int begunParagraph = -1;
    // Whether a list, and an item of it, are open: a run of paragraphs that
    // have a label is one list.
    private bool inList;
    // Whether the open list is a numbered one (SetWordProcessorLayout)
    private bool listNumbered;
    private bool inItem;
    private StructElement savedParent;
    private StructElement savedMcidParent;

    // The text of the row being drawn, drawn when the row is complete, so that it
    // can be aligned: each part is a text line with some of its text.
    private readonly List<RowPart> row = new List<RowPart>();

    private sealed class RowPart {
        internal readonly TextLine textLine;
        internal readonly String text;
        internal readonly float x;
        internal readonly Paragraph paragraph;
        internal readonly bool startsParagraph;     // The first text of the paragraph
        internal readonly bool endsTextLine;        // The last text of the text line

        internal RowPart(TextLine textLine, String text, float x, Paragraph paragraph,
                bool startsParagraph, bool endsTextLine) {
            this.textLine = textLine;
            this.text = text;
            this.x = x;
            this.paragraph = paragraph;
            this.startsParagraph = startsParagraph;
            this.endsTextLine = endsTextLine;
        }
    }

    /// <summary>
    /// Creates a text frame from paragraphs of text lines. The lines of the frame
    /// are on a grid: each is one line of the main text of the frame lower than
    /// the one before, and one empty line separates the paragraphs. A line in a
    /// larger size, a heading, takes up to half of the empty line above it and
    /// below it, and as many whole lines more as it needs. So the lines of
    /// frames side by side line up, as the columns of a page. SetParagraphGap
    /// sets a gap of its own between the paragraphs, off the grid.
    /// </summary>
    public TextFrame(List<Paragraph> paragraphs) {
        this.paragraphs = paragraphs;
    }

    /// <summary>
    /// Creates a text frame from strings, one paragraph each, in the font at its
    /// size. An empty line separates the paragraphs.
    /// </summary>
    public TextFrame(Font f1, List<String> inputList) {
        this.paragraphs = new List<Paragraph>();
        foreach (String text in inputList) {
            this.paragraphs.Add(new Paragraph(new TextLine(f1, text)));
        }
    }

    IDrawable IDrawable.SetLocation(float x, float y) {
        return SetLocation(x, y);
    }

    /// <summary>Sets the location of the top left corner of this text frame.</summary>
    public TextFrame SetLocation(float x, float y) {
        this.x = x;
        this.y = y;
        return this;
    }

    /// <summary>Sets the width at which the lines wrap.</summary>
    public TextFrame SetWidth(float w) {
        this.w = w;
        return this;
    }

    /// <summary>Sets the height of this text frame. With a height of 0, the default, the frame draws all of its
    /// text.</summary>
    public TextFrame SetHeight(float h) {
        this.h = h;
        return this;
    }

    /// <summary>Returns the width of this text frame.</summary>
    public float GetWidth() {
        return this.w;
    }

    /// <summary>Returns the height of this text frame.</summary>
    public float GetHeight() {
        return this.h;
    }

    /// <summary>
    /// Sets the listener told of each line of text as it is drawn, or null for
    /// none: not of the lines DrawOn(null) only measures.
    /// </summary>
    public TextFrame SetListener(Listener listener) {
        this.listener = listener;
        return this;
    }

    /// <summary>
    /// Sets the space between the lines of a paragraph, as a factor of the
    /// font's own: 1 as the font has it, 1.5 half again as much, from 0.8 to 3;
    /// NaN is taken as 1. The empty line between paragraphs is one line of the
    /// same spacing, unless SetParagraphGap sets the gap.
    /// </summary>
    public TextFrame SetLineSpacing(float lineSpacing) {
        if (float.IsNaN(lineSpacing)) {
            lineSpacing = 1f;
        }
        this.lineSpacing = Math.Max(0.8f, Math.Min(3f, lineSpacing));
        return this;
    }

    /// <summary>
    /// Sets the space between paragraphs, in points, 0 or more: from the bottom
    /// of the text of a paragraph to the top of the text of the next, so
    /// paragraphs never overlap; a negative gap or NaN is taken as 0. The rows
    /// are then off the grid: a row of larger text goes lower by as much as it
    /// needs, not by whole lines, and the lines of frames side by side may not
    /// line up. Without it, one empty line of the grid separates the paragraphs.
    /// </summary>
    public TextFrame SetParagraphGap(float paragraphGap) {
        this.paragraphGap = paragraphGap > 0f ? paragraphGap : 0f;
        this.hasParagraphGap = true;
        return this;
    }

    /// <summary>
    /// Sets whether the paragraphs are laid out as a word processor does, the
    /// rows after the first on the grid, so the lines of frames side by side line
    /// up; false unless set:
    /// <list type="bullet">
    /// <item><description>A paragraph goes on the next line, as a wrapped line does, and an empty
    /// paragraph is the empty line.</description></item>
    /// <item><description>The first row hangs just under the top of the frame, as low as its tallest
    /// text needs, off the grid; the next is on the first line of the grid with
    /// room under it.</description></item>
    /// <item><description>A heading (structure type H1 to H6) has one empty line above it, none at the
    /// top of the frame, after an empty paragraph, or when it is all smaller than
    /// the frame's main text; and it goes on in the next frame with the first line
    /// of its text, never last in a frame.</description></item>
    /// <item><description>Larger text lowers its row only for what it needs past the room its line has
    /// spare: what the line spacing adds, and 0.15 of the size of the grid's text,
    /// of the room fonts keep for accents. Smaller text under larger leaves it the
    /// room it does not need.</description></item>
    /// <item><description>A word longer than a row fills each row, also when it is of text lines joined
    /// with no space between (another language or style).</description></item>
    /// <item><description>A list's item is its indent (Paragraph.SetListLabel) in from the left of the
    /// frame, every row of it, its label at the left of the frame and not outside
    /// it; at most half the width. The list is tagged as numbered (/ListNumbering)
    /// when its labels start with a digit; a bulleted and a numbered one in a row
    /// are two lists, and so is a numbered one from "1." after another.</description></item>
    /// </list>
    /// With SetParagraphGap, whose rows are off the grid, only the headings kept
    /// with their text, the long words and the lists are so.
    /// </summary>
    public TextFrame SetWordProcessorLayout(bool wordProcessorLayout) {
        this.wordProcessor = wordProcessorLayout;
        return this;
    }

    /// <summary>
    /// Sets how far under the top of the frame, in points, the baseline of a
    /// first row that hangs (SetWordProcessorLayout) is at least, lower than its
    /// text needs, and the grid of the rows after it as much lower, so that the
    /// rows of frames side by side are level from the first: each frame given the
    /// most that GetFirstRowAscent tells of them. 0, or NaN, for as low as the
    /// text of the row needs.
    /// </summary>
    public TextFrame SetFirstRowAscent(float ascent) {
        this.firstRowAscent = ascent > 0f ? ascent : 0f;
        return this;
    }

    /// <summary>
    /// Returns how far under the top of the frame, in points, the baseline of the
    /// first row had to be for its own text, whatever SetFirstRowAscent says, when
    /// the frame was last drawn, measured or skipped; 0 when the frame had no row,
    /// or one that does not hang.
    /// </summary>
    public float GetFirstRowAscent() {
        return firstRowNeeds;
    }

    // Draws a line of text, a piece of the source, and tells the listener; not
    // when the frame only measures (no page), as nothing is drawn then, and
    // not of an empty piece, which draws nothing: the part a text line leaves
    // at the end of a row when its first word goes on the next
    private void Draw(TextLine line, TextLine source, Page page) {
        if (listener != null && page != null && line.text.Length > 0) {
            listener(line, line.x + line.xOffset, line.y, source);
        }
        line.DrawOn(page);
    }

    // Returns the text line of the grid, found the first time: the frame's
    // main text, whose ascent below the top of the frame is the baseline of
    // the grid's first line, and whose line advance the distance between its
    // lines.
    private TextLine Grid() {
        if (!gridFound) {
            gridLine = GridText(paragraphs);
            gridFound = true;
            foreach (Paragraph paragraph in paragraphs) {
                if (TextFlow.IsHeading(paragraph) && paragraph.lines.Contains(gridLine)) {
                    gridInHeading = true;
                }
            }
        }
        return gridLine;
    }

    // Returns the baseline of the line of the grid at the index. Found from
    // the index each time, and not by adding a line to the baseline before,
    // so that the baselines of a long text do not drift.
    private float BaselineAt(int index) {
        float origin = y + GridAscent();
        return origin + (float) ((float) index * LineAdvance(Grid()));
    }

    // Returns how far under the frame's top the first line of the grid is: the
    // ascent of the grid's text, or lower (SetFirstRowAscent).
    private float GridAscent() {
        TextLine line = Grid();
        float ascent = line.font.GetAscent(line.fontSize);
        return (wordProcessor && !hasParagraphGap) ? Math.Max(ascent, firstRowAscent) : ascent;
    }

    // The line of the grid of the open row, and how far below it the row
    // goes, for text on it that rises the extra above the grid's text. On the
    // grid, the empty lines above the row take up to half of each of them of
    // the extra of the row before and of this row, and whole lines more the
    // rest; with SetParagraphGap, the row goes lower by the extra.
    private (int index, float shift) PlaceFor(float above) {
        float extra = (float) (rowBelow + above);
        if (hasParagraphGap) {
            return (rowBase, (float) (rowShift + extra));
        }
        if (rowHangs) {
            TextLine g = Grid();
            float lowered = (float) (GridAscent() - g.font.GetAscent(g.fontSize));
            return (rowBase, (float) (rowShift + Math.Max(0f, (float) (extra - lowered))));
        }
        float room = (float) ((float) ((float) rowEmpty * LineAdvance(Grid())) / 2f);
        return (rowBase + LinesFor((float) (extra - room)), rowShift);
    }

    // Returns how many lines of the grid the extra height takes: none for
    // none, and a whole line for a part of one. An extra within a thousandth
    // of a line of whole lines takes those lines. With SetWordProcessorLayout,
    // the room a line has spare is taken first.
    private int LinesFor(float extra) {
        TextLine g = Grid();
        float step = LineAdvance(g);
        if (wordProcessor) {
            float spare = Math.Max(0f, (float) (step - g.GetHeight()));
            extra = (float) (extra - (float) (spare + (float) (0.15f * g.fontSize)));
        }
        if (!(extra > 0f) || !(step > 0f)) {
            return 0;
        }
        float q = (float) ((float) (extra / step) - 0.001f);
        return (int) Math.Ceiling(q);
    }

    // Returns how far the text line rises above the ascent of the grid's text,
    // when it is larger than that text: what it needs above its row besides a
    // line of the grid. Text of the grid's size or smaller, inline code or a
    // word in another font, never moves a row. With SetParagraphGap, whose
    // rows are off the grid, it is the difference of the two ascents for any
    // text, less than 0 for text that rises less: the gap is from the text
    // itself, in any font and size, not from the grid's. With
    // SetWordProcessorLayout, it is less than 0 for smaller text, what that
    // rises less, which the larger text of the row before may take.
    private float ExtraAbove(TextLine textLine) {
        TextLine g = Grid();
        float extra = (float) (textLine.font.GetAscent(textLine.fontSize) - g.font.GetAscent(g.fontSize));
        if (hasParagraphGap) {
            return extra;
        }
        if (wordProcessor && textLine.fontSize < g.fontSize) {
            return Math.Min(0f, extra);
        }
        if (textLine.fontSize <= g.fontSize) {
            return 0f;
        }
        return Math.Max(0f, extra);
    }

    // Returns how far the text line reaches below the descent of the grid's
    // text, when it is larger than that text; with SetParagraphGap, the
    // difference of the two descents for any text, as ExtraAbove.
    private float ExtraBelow(TextLine textLine) {
        TextLine g = Grid();
        if (hasParagraphGap) {
            return (float) (textLine.font.GetDescent(textLine.fontSize) - g.font.GetDescent(g.fontSize));
        }
        if (textLine.fontSize <= g.fontSize) {
            return 0f;
        }
        return Math.Max(0f, textLine.font.GetDescent(textLine.fontSize) - g.font.GetDescent(g.fontSize));
    }

    // Returns the frame's main text: the first of its text lines in the font and
    // the size that most of its characters (code points) are in, or null for a
    // frame of no text. The characters of smaller text in a paragraph, inline
    // code at 0.9 of the size, count for the text around it: for the text of
    // the next larger size in the paragraph, when they are at least 0.8 of that
    // size. A paragraph of mostly code then has the grid of its text, and the
    // rows of that text, taller than the code's, one line apart.
    private static TextLine GridText(List<Paragraph> paragraphs) {
        List<TextLine> first = new List<TextLine>();
        List<int> counts = new List<int>();
        List<TextLine> styles = new List<TextLine>();   // Those of the paragraph, in the order they come
        List<int> counted = new List<int>();            // The characters of each in the paragraph
        foreach (Paragraph paragraph in paragraphs) {
            styles.Clear();
            counted.Clear();
            foreach (TextLine line in paragraph.lines) {
                if (IndexOfStyle(first, line) == first.Count) {
                    first.Add(line);
                    counts.Add(0);
                }
                int i = IndexOfStyle(styles, line);
                if (i == styles.Count) {
                    styles.Add(line);
                    counted.Add(0);
                }
                int n = 0;
                foreach (char c in line.text) {
                    if (!char.IsLowSurrogate(c)) {
                        n++;
                    }
                }
                counted[i] += n;
            }
            for (int i = 0; i < styles.Count; i++) {
                TextLine key = styles[i];
                TextLine target = key;
                foreach (TextLine other in styles) {
                    if (other.fontSize > key.fontSize && (float) (other.fontSize * 0.8f) <= key.fontSize
                            && (target == key || other.fontSize < target.fontSize)) {
                        target = other;
                    }
                }
                counts[IndexOfStyle(first, target)] += counted[i];
            }
        }
        TextLine best = null;
        int most = -1;
        for (int i = 0; i < first.Count; i++) {
            if (counts[i] > most) {
                best = first[i];
                most = counts[i];
            }
        }
        return best;
    }

    // Returns the index of the first text line of the list in the font and the
    // size of the text line, or the size of the list when it has none.
    private static int IndexOfStyle(List<TextLine> lines, TextLine line) {
        int i = 0;
        while (i < lines.Count && (lines[i].font != line.font || lines[i].fontSize != line.fontSize)) {
            i++;
        }
        return i;
    }

    /// <summary>Sets whether a border is drawn around this text frame.</summary>
    public TextFrame SetBorders(bool border) {
        this.border = border;
        return this;
    }

    /// <summary>Sets the border color as a 0xRRGGBB value and draws a border around this text frame. Color.transparent
    /// removes the border.</summary>
    public TextFrame SetBorderColor(int color) {
        if (color == Color.transparent) {
            this.border = false;
            return this;
        }
        return SetBorderColor(Util.ToRGB(color));
    }

    /// <summary>Sets the border color from an array of red, green and blue values and draws a border around this text
    /// frame.</summary>
    public TextFrame SetBorderColor(float[] rgbColor) {
        this.borderColor = Util.CopyOf(rgbColor);
        this.border = true;
        return this;
    }

    /// <summary>Sets the border width.</summary>
    public TextFrame SetBorderWidth(float borderWidth) {
        this.borderWidth = borderWidth;
        return this;
    }

    /// <summary>Sets the dash pattern of the border, for example "[3] 0".</summary>
    public TextFrame SetBorderDashPattern(String borderPattern) {
        this.borderPattern = borderPattern;
        return this;
    }

    /// <summary>
    /// Returns the y coordinate of the bottom of the text drawn by the last
    /// DrawOn, or measured by it with no page: where what comes under the text
    /// goes. DrawOn returns the bottom of the frame when the frame has a height,
    /// and this the bottom of the text in it. It is 0 before the first DrawOn.
    /// </summary>
    public float GetTextBottom() {
        return textBottom;
    }

    /// <summary>Returns true if some of the text has not been drawn yet.</summary>
    public bool HasMoreText() {
        return paragraphIndex < paragraphs.Count;
    }

    /// <summary>
    /// Draws the text on as many new pages as it needs, at the location and
    /// the width of this frame on each: a whole book, page after page. The
    /// height of the frame is the height of the text on each page; a frame
    /// without one reaches down to the margin its location leaves at the top,
    /// so text at 72, 72 keeps 72 points free at the bottom too. The pages are
    /// created detached and added to the list, so that a footer or a page
    /// number can be drawn on each before they are added to the PDF. A frame
    /// with no text left needs no page.
    /// </summary>
    /// <param name="pdf">the PDF document.</param>
    /// <param name="pages">the list that receives the new pages.</param>
    /// <param name="pageSize">the page size, for example Letter.PORTRAIT.</param>
    /// <returns>the x and y coordinates of the bottom right corner of this frame on the last page.</returns>
    public float[] DrawOn(PDF pdf, List<Page> pages, PageSize pageSize) {
        float[] xy = new float[] {x + w, y};
        float height = h;
        if (!Finite(x) || !Finite(y) || !Finite(w) || !Finite(h)) {
            // No word is placed at NaN, and pages were made until the memory
            // ran out (review of 12 October 2026, F4)
            pdf.Fail(new ArgumentException("The text frame's location and size must be numbers, not NaN or infinite."));
            return xy;
        }
        if (height <= 0f && pageSize.GetHeight() - 2f * y <= 0f) {
            // A frame in the bottom half of the page leaves no height above the
            // margin, and a frame with no height would draw all of the text on
            // the first page, past its bottom edge.
            pdf.Fail(new ArgumentException("The text frame has no height and is in the bottom half of the page: "
                    + "set its height, or put it higher on the page."));
        }
        try {
            while (HasMoreText()) {
                Page page = new Page(pdf, pageSize, false);
                pages.Add(page);
                if (height <= 0f) {
                    h = page.height - 2f * y;
                }
                // Each frame draws at least a line, so the text always flows.
                xy = DrawOn(page);
            }
        } finally {
            h = height;
        }
        return xy;
    }

    /// <summary>
    /// Draws the text on the page: all of it when this frame has no height, or as
    /// much as fits in the height, keeping the rest for the next frame. The first
    /// line of a frame is drawn even when it does not fit, so the text always
    /// flows, and a word wider than the frame is broken. With no page nothing is
    /// drawn, the paragraphs get their coordinates and the text is kept.
    /// Returns the x and y coordinates of the bottom right corner of this frame,
    /// or of the text when the frame has no height; GetTextBottom gives the
    /// bottom of the text in either case.
    /// </summary>
    public float[] DrawOn(Page page) {
        return Flow(page, page == null);
    }

    /// <summary>
    /// Skips the text that fits in this frame: goes past it as DrawOn(page)
    /// does, drawing nothing, so that the next DrawOn or Skip goes on after it.
    /// With SetHeight and HasMoreText it tells how much of the text a column of
    /// a height takes: for columns of one height, the text shared out evenly
    /// among them, the shortest height at which none is left. Returns what
    /// DrawOn returns.
    /// </summary>
    public float[] Skip() {
        return Flow(null, false);
    }

    // The text drawn on the page, or with none only placed; kept, where the
    // frame started, when measured
    private float[] Flow(Page page, bool measured) {
        if (!Finite(x) || !Finite(y) || !Finite(w) || !Finite(h)) {
            // No word is placed at NaN, and the frame hung (the review of 30
            // October 2026)
            if (!measured) {
                paragraphIndex = paragraphs.Count;  // No more text to ask for
            }
            if (page != null) {
                page.pdf.Fail(new ArgumentException(
                        "The text frame's location and size must be numbers, not NaN or infinite."));
            }
            return new float[] {x + w, y};
        }
        int startParagraph = paragraphIndex;
        int startLine = lineIndex;
        bool continued = startLine > 0 || tokens != null;
        // Measured, not drawn, so the text is kept: copied only then, as for
        // every frame it made the time grow with the square of the words
        List<String> startTokens = (!measured || tokens == null) ? null : new List<String>(tokens);
        int startToken = tokenIndex;
        int startBegun = begunParagraph;
        bool startInLongWord = inLongWord;

        elementParagraph = null;
        element = null;
        continuedParagraph = continued ? paragraphs[startParagraph] : null;
        float frameX = x;
        float frameW = w;
        float bottom;
        try {
            bottom = DrawParagraphs(page);
        } finally {
            // Back from the last paragraph's, a list's item (Inset)
            x = frameX;
            w = frameW;
        }
        CloseList(page);
        textBottom = bottom;
        if (h > 0f) {
            bottom = y + h;
        }
        if (border) {
            Rect rect = new Rect(x, y, w, bottom - y);
            rect.SetBorderColor(borderColor);
            rect.SetBorderWidth(borderWidth);
            rect.SetBorderDashPattern(borderPattern);
            rect.DrawOn(page);
        }

        if (measured) {
            paragraphIndex = startParagraph;
            lineIndex = startLine;
            tokens = startTokens;
            tokenIndex = startToken;
            begunParagraph = startBegun;
            inLongWord = startInLongWord;
        }
        return new float[] {x + w, bottom};
    }

    // Returns how far in from the left of the frame of the width the rows of
    // the paragraph are: a list's item's, with SetWordProcessorLayout.
    private float Inset(Paragraph paragraph, float width) {
        if (!wordProcessor || paragraph.listLabel == null || !(paragraph.listLabelIndent > 0f)) {
            return 0f;
        }
        return Math.Max(0f, Math.Min(paragraph.listLabelIndent, width / 2f));
    }

    // Whether the paragraph is an item of a numbered list: its label starts
    // with a digit
    private static bool IsNumbered(Paragraph paragraph) {
        String label = paragraph.listLabel.text;
        return label.Length > 0 && label[0] >= '0' && label[0] <= '9';
    }

    // A paragraph with no text but white space, as an empty line is (a word
    // processor's may hold a no-break space, to keep its line's height)
    private static bool IsEmptyParagraph(Paragraph paragraph) {
        foreach (TextLine line in paragraph.lines) {
            foreach (char ch in line.text) {
                if (!char.IsWhiteSpace(ch)) {
                    return false;
                }
            }
        }
        return true;
    }

    // Whether the heading is all smaller than the text of the frame, of the
    // grid: it sets off nothing, and the empty line above it would look like a
    // line of the text left out. Not when the grid's text is itself a heading,
    // a long title over a few words.
    private bool IsSmallerHeading(Paragraph heading) {
        TextLine g = Grid();
        foreach (TextLine line in heading.lines) {
            if (line.fontSize >= g.fontSize) {
                return false;
            }
        }
        return !gridInHeading;
    }

    // Draws the text that is left, as much of it as fits in the height of the
    // frame, and returns the bottom of the text drawn: of the last row, also
    // when the frame breaks inside a text line, whose rows drawn are below the
    // last whole text line (the review of 28 October 2026).
    private float DrawParagraphs(Page page) {
        xText = x;
        rowOpen = false;
        rowPlaced = false;
        firstRow = false;
        rowHangs = false;
        firstRowNeeds = 0f;
        rowIndex = 0;
        nextIndex = 0;
        belowExtra = 0f;
        shift = 0f;
        joinReserved = false;
        leadingSpace = false;
        rowEndSpace = false;
        row.Clear();
        rowBottom = y;
        float bottom = y;
        float frameX = x;
        float frameW = w;
        while (paragraphIndex < paragraphs.Count) {
            Paragraph paragraph = paragraphs[paragraphIndex];
            float inset = Inset(paragraph, frameW);
            x = frameX + inset;
            w = frameW - inset;
            xText = x;
            while (lineIndex < paragraph.lines.Count) {
                TextLine textLine = paragraph.lines[lineIndex];
                if (!rowOpen && !OpenRow(textLine)) {
                    DrawRow(page, false);
                    return Math.Max(bottom, rowBottom);
                }
                if (tokens == null) {
                    if (lineIndex == 0) {
                        paragraph.x1 = x;
                        paragraph.y1 = yText - textLine.font.GetAscent(textLine.fontSize);
                        paragraph.xText = xText;
                        paragraph.yText = yText;
                    }
                    tokens = Tokenize(textLine);
                    tokenIndex = 0;
                }
                if (!DrawTokens(page, paragraph, textLine)) {
                    DrawRow(page, false);
                    return Math.Max(bottom, rowBottom);
                }
                paragraph.x2 = xText;
                paragraph.y2 = yText + textLine.font.GetDescent(textLine.fontSize);
                bottom = paragraph.y2;
                tokens = null;
                tokenIndex = 0;
                lineIndex++;
                if (textLine.lineBreaks > 0 && lineIndex < paragraph.lines.Count) {
                    // A hard line break: the row ends here, as the last row
                    // of a paragraph does, not justified, and the next text
                    // line starts the next row, or a row lower for each more
                    // break, as <br><br> leaves an empty row
                    DrawRow(page, true);
                    xText = x;
                    rowOpen = false;
                    // An empty row, a line of the grid, for each more break
                    nextIndex = rowIndex + textLine.lineBreaks;
                }
            }
            DrawRow(page, true);
            xText = x;
            rowOpen = false;
            if (paragraph.lines.Count > 0) {
                // The next paragraph after an empty line of the grid, on the
                // next line without it, or after the gap: from the bottom of
                // the grid's text to its top
                nextIndex = rowIndex + (wordProcessor ? 1 : 2);
                // A heading after an empty line of its own, unless the
                // paragraph before is empty, an empty line already
                if (wordProcessor && paragraphIndex + 1 < paragraphs.Count
                        && TextFlow.IsHeading(paragraphs[paragraphIndex + 1]) && !IsEmptyParagraph(paragraph)
                        && !IsSmallerHeading(paragraphs[paragraphIndex + 1])) {
                    nextIndex++;
                }
                if (hasParagraphGap) {
                    TextLine g = Grid();
                    nextIndex = rowIndex + 1;
                    float apart = (float) ((float) ((float) (g.font.GetDescent(g.fontSize) + paragraphGap)
                            + g.font.GetAscent(g.fontSize)) - LineAdvance(g));
                    shift = (float) (shift + apart);
                }
            }
            paragraphIndex++;
            lineIndex = 0;
        }
        return Math.Max(bottom, rowBottom);
    }

    // Starts a row of text for the text line, on the next line of the grid, or
    // lower for a text line larger than the grid's text, or at the top of the
    // frame. Returns false when the row does not fit in the height of the
    // frame. The first row of a frame always fits, so the text keeps flowing.
    private bool OpenRow(TextLine textLine) {
        bool first = !rowPlaced;
        rowHangs = first && wordProcessor && !hasParagraphGap;
        rowBase = first ? 0 : nextIndex;
        rowBelow = first ? 0f : belowExtra;
        rowShift = first ? 0f : shift;
        rowEmpty = first ? 0 : nextIndex - rowIndex - 1;
        if (!first && !Fits(ExtraAbove(textLine), textLine.font.GetDescent(textLine.fontSize))) {
            return false;
        }
        // A heading kept with the first line of the text it heads: one that
        // would be the last of the frame goes on in the next with it
        if (!first && wordProcessor && lineIndex == 0 && tokens == null && !FitsWithNext(ExtraAbove(textLine))) {
            return false;
        }
        rowAbove = ExtraAbove(textLine);
        rowDescent = textLine.font.GetDescent(textLine.fontSize);
        var (index, placeShift) = PlaceFor(0f);
        rowIndex = index;
        xText = x;
        yText = (float) (BaselineAt(index) + placeShift);
        rowOpen = true;
        firstRow = first;
        rowPlaced = true;
        return true;
    }

    // Whether the heading of the paragraph, on the row about to open, and the
    // first line of the paragraph after it, as on the next row, both fit in the
    // frame; true for any other paragraph, and for a heading with no text
    // after it.
    private bool FitsWithNext(float above) {
        if (h <= 0f || paragraphIndex + 1 >= paragraphs.Count) {
            return true;
        }
        Paragraph heading = paragraphs[paragraphIndex];
        Paragraph next = paragraphs[paragraphIndex + 1];
        if (!TextFlow.IsHeading(heading) || IsEmptyParagraph(next)) {
            return true;
        }
        TextLine nextLine = next.lines[0];
        var (index, placeShift) = PlaceFor(above);
        float extra = (float) (ExtraBelow(heading.lines[0]) + ExtraAbove(nextLine));
        int nextRow = index + 1 + LinesFor(extra);
        float baseline = (float) (BaselineAt(nextRow) + placeShift);
        return (float) (baseline + nextLine.font.GetDescent(nextLine.fontSize)) <= (float) (y + h);
    }

    // Whether the open row, or the row about to open, fits in the height of the
    // frame with text that rises the extra above the grid's text and reaches
    // the descent below its baseline, and the text it has: the line of the
    // grid it goes on for them, and the bottom of its deepest text.
    private bool Fits(float above, float descent) {
        if (h <= 0f) {
            return true;
        }
        if (rowOpen) {
            above = Math.Max(above, rowAbove);
            descent = Math.Max(descent, rowDescent);
        }
        var (index, placeShift) = PlaceFor(above);
        return (float) ((float) (BaselineAt(index) + placeShift) + descent) <= (float) (y + h);
    }

    // Draws the tokens of the text line that are left, wrapping them at the width
    // of the frame. Returns false when a row does not fit in the height of the
    // frame; the tokens that are left stay for the next frame.
    private bool DrawTokens(Page page, Paragraph paragraph, TextLine textLine) {
        // A text line of no words, of spaces only, draws nothing and does not
        // move the row
        bool words = tokenIndex < tokens.Count;
        if (words && rowOpen && !firstRow
                && !Fits(ExtraAbove(textLine), textLine.font.GetDescent(textLine.fontSize))) {
            // The text line would lower the open row past the bottom of the
            // frame, so it stays for the next one
            return false;
        }
        if (words && rowOpen) {
            rowAbove = Math.Max(rowAbove, ExtraAbove(textLine));
            rowDescent = Math.Max(rowDescent, textLine.font.GetDescent(textLine.fontSize));
        }
        StringBuilder buf = new StringBuilder();
        float runLength = 0f;
        // Where the rest of the token starts, in a token broken into rows: the
        // rest is not copied for each row, which made the time grow with the
        // square of a word of thousands of rows (800,000 characters took 0.8
        // seconds where 200,000 took 0.08 in Java); it is copied once, when
        // the frame is full.
        int start = 0;
        // Found once: each looks through the text of the text lines, and a
        // word broken into rows comes here for every row
        bool joinsNextLine = paragraph.JoinsPrevious(lineIndex + 1);
        bool spaceMoves = !joinsNextLine && paragraph.SpaceMovesToNext(lineIndex);
        while (tokenIndex < tokens.Count) {
            if (!rowOpen && !OpenRow(textLine)) {
                if (start > 0) {
                    tokens[tokenIndex] = tokens[tokenIndex].Substring(start);
                }
                return false;
            }
            float available = (x + w) - xText;
            String token = Window(textLine, tokens[tokenIndex], start, available);
            // The last word of a text line that the next text line goes on
            // from has no space after it, and it is measured with the words
            // joined to it, so that the row does not break between them.
            bool last = (tokenIndex == tokens.Count - 1);
            bool joinsNext = last && joinsNextLine;
            // The space after the last word goes at the start of the next text
            // line when that one's space is narrower.
            bool spaceToNext = last && spaceMoves;
            // Whether the token is drawn with the space after it; the text is made
            // only when the token is drawn whole: made for each row of a word
            // broken into thousands of rows, it copied the rest of the word each time
            bool withSpace = !(joinsNext || spaceToNext);
            // The first word of a text line starts with the space the text line
            // before left to it, unless the word starts a row: when it does not
            // fit, the row is drawn and the word starts the next one, without it.
            bool leading = leadingSpace && tokenIndex == 0 && xText > x;
            leadingSpace = false;
            if (leading) {
                token = Single.space + token;
            }
            // The first word of a text line joined to the word before it is
            // in the row already when that word made room for it.
            bool reserved = joinReserved && tokenIndex == 0;
            joinReserved = false;
            // The token is measured without the space that follows it, as in
            // TextColumn: a row is as wide as the text it shows.
            float tokenWidth = WidthWithin(textLine, token, available - runLength);
            float joined = joinsNext
                    ? JoinedWidth(paragraph, lineIndex, runLength + tokenWidth, available) : 0f;
            // A word no row holds, of text lines joined: each piece where
            // there is room, the next on after it, the row's end broken
            // between characters (SetWordProcessorLayout); and the rest of
            // such a word begun on a row before, its last piece too
            bool neverFits = wordProcessor && !leading && !reserved
                    && (inLongWord || (joinsNext && LongerThanRow(paragraph, textLine, token)));
            inLongWord = neverFits;
            if (neverFits) {
                if (runLength + tokenWidth <= available) {
                    String text = withSpace ? token + Single.space : token;
                    buf.Append(text);
                    runLength += Width(textLine, text);
                    tokenIndex++;
                    start = 0;
                    inLongWord = joinsNext;
                    leadingSpace = spaceToNext;
                    continue;
                }
                String head = HeadWithin(textLine, token, available - runLength);
                if (head.Length > 0 && head.Length < token.Length) {
                    buf.Append(head);
                    start += head.Length;
                    AddToRow(paragraph, textLine, buf.ToString(), false);
                    DrawRow(page, false);
                    buf.Length = 0;
                    runLength = 0f;
                    xText = x;
                    rowOpen = false;
                    nextIndex = rowIndex + 1;
                    continue;
                }
            }
            if (reserved || (runLength + tokenWidth + joined) <= available) {
                String text = withSpace ? token + Single.space : token;
                buf.Append(text);
                runLength += Width(textLine, text);
                tokenIndex++;
                start = 0;
                joinReserved = joinsNext;
                leadingSpace = spaceToNext;
                continue;
            }
            if (joinsNext && buf.Length == 0 && xText == x
                    && (runLength + tokenWidth) <= available) {
                // With the words joined to it the word is wider than the frame,
                // so they go on the next row.
                String text = withSpace ? token + Single.space : token;
                buf.Append(text);
                runLength += Width(textLine, text);
                tokenIndex++;
                start = 0;
                continue;
            }
            if (TextBlock.SoftHyphenBreak(token, available - runLength,
                    h => Width(textLine, h), out String softHead, out String softRest)) {
                // The token is broken at a soft hyphen, the row ending with a
                // hyphen, as far along as fits (review of 11 October 2026, #21)
                buf.Append(softHead);
                start += token.Length - softRest.Length - (leading ? 1 : 0);
            } else if (buf.Length == 0 && xText == x) {
                // The token does not fit in an empty row, so the row takes as much of it as fits.
                String head = HeadThatFits(textLine, token);
                if (head.Length == token.Length
                        && start + token.Length == tokens[tokenIndex].Length) {
                    // The whole token, as one letter wider than the frame:
                    // the row takes it as it takes a token that fits, and
                    // stays open, so that the end of the text line is in
                    // it, not in an empty row after it. The whole of it, not
                    // only the window: a letter with more marks than the
                    // window lost the rest. The words joined to it were not
                    // measured, so no room is kept for them: they go on the
                    // next row, broken there as they need, and not past the
                    // right edge of this one
                    String text = withSpace ? token + Single.space : token;
                    buf.Append(text);
                    runLength += Width(textLine, text);
                    tokenIndex++;
                    start = 0;
                    leadingSpace = spaceToNext;
                    continue;
                }
                buf.Append(head);
                start += head.Length;
            }
            if (leading && buf.Length == 0) {
                // The word starts the next row without the space before it,
                // which this row then ends with.
                rowEndSpace = true;
            }
            AddToRow(paragraph, textLine, buf.ToString(), false);
            DrawRow(page, false);
            buf.Length = 0;
            runLength = 0f;
            xText = x;
            rowOpen = false;
            nextIndex = rowIndex + 1;
        }
        AddToRow(paragraph, textLine, buf.ToString(), true);
        xText += textLine.WidthOf(buf.ToString());
        return true;
    }

    // Returns the rest of the token from the start, or as much of its start as
    // is wider than the width available, at least 256 characters and up to twice
    // as many as a row needs: a row is drawn from the start of the rest, and a
    // start that does not fit is broken as the whole rest would be. It ends
    // between characters, as HeadThatFits cuts them, never inside a letter
    // with its marks: a letter with more marks than the window was cut.
    private static String Window(TextLine textLine, String token, int start, float available) {
        for (int size = 256; ; size *= 2) {
            int end = start + size;
            if (end < token.Length && char.IsLowSurrogate(token[end])) {
                end++;
            }
            while (end < token.Length && TextBlock.IsLeadingVowel(token[end - 1])) {
                end += (Util.CodePointAt(token, end) > 0xFFFF) ? 2 : 1;
            }
            while (end < token.Length && TextBlock.StaysWithPrevious(Util.CodePointAt(token, end))) {
                end += (Util.CodePointAt(token, end) > 0xFFFF) ? 2 : 1;
            }
            if (end >= token.Length) {
                return (start == 0) ? token : token.Substring(start);
            }
            String head = token.Substring(start, end - start);
            if (Width(textLine, head) > available) {
                return head;
            }
        }
    }

    // Whether the token, the last of the text line, and the words joined to it
    // are wider than a row of the frame.
    private bool LongerThanRow(Paragraph paragraph, TextLine textLine, String token) {
        float width = WidthWithin(textLine, token, w);
        return (float) (width + JoinedWidth(paragraph, lineIndex, width, w)) > w;
    }

    // Returns the width of the text joined to the end of the text line at the
    // index: the first word of each text line that goes on from it, up to the
    // first of them that has more than one word. It stops as soon as the width
    // after the width before it is more than the width available, since the
    // words do not fit however many more there are: the sum is the same for
    // the caller's test, and a paragraph of many text lines of one word each,
    // all joined, is measured in linear time and not in quadratic time.
    private float JoinedWidth(Paragraph paragraph, int index, float before, float available) {
        float width = 0f;
        // The caller knows the first one is joined: the test looks through
        // the text of the text line, and a word broken into rows comes here
        // for each
        for (int i = index + 1; i < paragraph.lines.Count && (i == index + 1 || paragraph.JoinsPrevious(i)); i++) {
            TextLine textLine = paragraph.lines[i];
            String[] words = Util.SplitOnWhitespace(textLine.text);
            width += Width(textLine, words[0]);
            if (words.Length > 1 || before + width > available) {
                break;
            }
        }
        return width;
    }

    // Returns the width of the text when it is no more than the limit, and
    // otherwise a width that is more than the limit: that of as much of the
    // start of the text as shows that it does not fit, measured in runs that
    // double in length. A word wider than the frame is then measured a row's
    // worth at a time and not whole for every row it is broken into, which made
    // the time grow with the square of the word: 75 seconds for 100,000
    // characters.
    private static float WidthWithin(TextLine textLine, String text, float limit) {
        int end = 0;
        int count = 0;
        for (int step = 64; ; step *= 2) {
            while (count < step && end < text.Length) {
                end += Util.CharCount(text, end);
                count++;
            }
            float width = Width(textLine, (end == text.Length) ? text : text.Substring(0, end));
            if (end == text.Length || width > limit) {
                return width;
            }
        }
    }

    // Returns the longest start of the token that fits in the width of the frame,
    // and at least its first character. The token is cut between its
    // characters as TextBlock cuts a word, never before a combining mark or a
    // Thai vowel that stays with the letter before it, nor inside a surrogate
    // pair (review of 11 October 2026, #14).
    internal String HeadThatFits(TextLine textLine, String token) {
        return HeadThatFits(textLine, token, w);
    }

    // The longest start of the token that fits in the width; empty when its
    // first character is wider.
    private static String HeadWithin(TextLine textLine, String token, float limit) {
        String first = token.Substring(0, TextBlock.NextCharacterBreak(token, 0));
        return Width(textLine, first) > limit ? "" : HeadThatFits(textLine, token, limit);
    }

    private static String HeadThatFits(TextLine textLine, String token, float limit) {
        int end = TextBlock.NextCharacterBreak(token, 0);
        while (end < token.Length) {
            int next = TextBlock.NextCharacterBreak(token, end);
            if (textLine.WidthOf(token.Substring(0, next)) > limit) {
                break;
            }
            end = next;
        }
        return token.Substring(0, end);
    }

    // Adds the string to the row, at the current text position.
    private void AddToRow(Paragraph paragraph, TextLine textLine, String str, bool endsTextLine) {
        bool first = row.Count == 0 && lineIndex == 0 && xText == paragraph.xText
                && yText == paragraph.yText;
        row.Add(new RowPart(textLine, str, xText, paragraph, first, endsTextLine));
    }

    // Draws the parts of the row, with every setting of their text lines, including
    // the vertical offset and the link, as TextColumn does. A paragraph aligned to
    // the right or to the center moves the row, and a justified one widens the
    // spaces of every row but its last.
    // Makes the text that is drawn next belong to the structure element of the
    // paragraph. A paragraph is one element, however many rows and words it is
    // drawn in.
    private void BeginParagraphElement(Page page, Paragraph paragraph, float x, float y) {
        if (page == null || paragraph == null) {
            return;
        }
        if (paragraph != elementParagraph) {
            elementParagraph = paragraph;
            CloseItem(page);
            // A paragraph that an earlier frame began goes on here: its label
            // was drawn where it began, and its heading noted there.
            bool continued = (paragraph == continuedParagraph);
            if (paragraph.listLabel != null) {
                // The label of the item is drawn where the item begins, so
                // that a reader reads it before the text of the item.
                bool numbered = wordProcessor && IsNumbered(paragraph);
                // One from 1 right after an item is another list's first
                bool starts = numbered && !continued && paragraph.listLabel.text == "1.";
                if (inList && (listNumbered != numbered || starts)) {
                    CloseList(page);
                }
                if (!inList) {
                    page.BeginStructElement(StructElem.L,
                            numbered ? "<</O /List /ListNumbering /Decimal>>" : null);
                    inList = true;
                    listNumbered = numbered;
                }
                page.BeginStructElement(StructElem.LI);
                bool labeled = wordProcessor ? begunParagraph == paragraphIndex : continued;
                if (!labeled) {
                    // Of a narrow frame, no farther than its rows are in
                    float indent = paragraph.listLabelIndent;
                    if (wordProcessor && !(indent <= w)) {
                        indent = w;
                    }
                    paragraph.listLabel.SetStructureType(StructElem.LBL);
                    paragraph.listLabel.SetLocation(x - indent, y);
                    Draw(paragraph.listLabel, null, page);
                }
                page.BeginStructElement(StructElem.LBODY);
                inItem = true;
            } else {
                CloseList(page);
            }
            element = page.AddStructElement(page.structParent, paragraph.structureType, null);
            if (element != null && paragraph.lines.Count > 0 && !continued) {
                page.NoteHeading(paragraph.structureType, paragraph.Text(), x, y - paragraph.lines[0].fontSize);
            }
        }
        if (element == null) {
            return;
        }
        savedParent = page.structParent;
        savedMcidParent = page.mcidParent;
        page.structParent = element;
        page.mcidParent = element;
    }

    private void EndParagraphElement(Page page) {
        if (page == null || element == null) {
            return;
        }
        page.structParent = savedParent;
        page.mcidParent = savedMcidParent;
    }

    // Ends the item of the list that is open, if there is one.
    private void CloseItem(Page page) {
        if (inItem) {
            page.EndStructElement();    // The LBody
            page.EndStructElement();    // The LI
            inItem = false;
        }
    }

    // Ends the list that is open, if there is one.
    private void CloseList(Page page) {
        if (page == null) {
            return;
        }
        CloseItem(page);
        if (inList) {
            page.EndStructElement();    // The L
            inList = false;
        }
    }

    // Returns the height of the first row of the paragraphs in a frame of the
    // width, from the top of the frame to the bottom of the row: what has to
    // fit for the frame to start, with the lines of the grid its larger text
    // goes down by. 0 when the paragraphs have no text lines.
    internal static float FirstRowHeight(List<Paragraph> paragraphs, float width) {
        TextFrame frame = new TextFrame(paragraphs).SetWidth(width);
        frame.SetLocation(0f, 0f);
        frame.SetHeight(0.001f);    // No row after the first fits
        frame.DrawOn(null);         // With no page the text is measured and kept
        return frame.GetTextBottom();
    }

    // How far the baseline of the next row is below the text line's: its height
    // and its font's line gap, times the line spacing.
    private float LineAdvance(TextLine textLine) {
        return (textLine.GetHeight() + textLine.font.GetLineGap(textLine.fontSize)) * lineSpacing;
    }

    // Puts the row on its line of the grid, once its text is known: lower than
    // the line it opened on by whole lines when its larger text needs them,
    // with the extra of the row before. Sets the coordinates of the paragraphs
    // that start or end a text line in it, and what the next row needs below
    // this one.
    private void PlaceRow() {
        // The extras of the row's text: of its first text line, then the
        // largest. With SetParagraphGap they can be less than 0, and a row of
        // smaller text rises less
        float above = 0f;
        float below = 0f;
        float ascent = 0f;
        int texts = 0;
        foreach (RowPart part in row) {
            if (part.text.Length > 0) {
                TextLine line = part.textLine;
                float a = ExtraAbove(line);
                float b = ExtraBelow(line);
                if (texts == 0) {
                    above = a;
                    below = b;
                }
                above = Math.Max(above, a);
                below = Math.Max(below, b);
                ascent = Math.Max(ascent, line.font.GetAscent(line.fontSize));
                texts++;
            }
        }
        var (index, placeShift) = PlaceFor(above);
        rowIndex = index;
        shift = placeShift;
        belowExtra = below;
        yText = (float) (BaselineAt(index) + placeShift);
        if (rowHangs) {
            // The rows after the hanging one back on the grid: what it hangs
            // below its line counted as extra below it, which the next row
            // takes whole lines of the grid for
            belowExtra = (float) (below + placeShift);
            shift = 0f;
            TextLine g = Grid();
            firstRowNeeds = (float) (g.font.GetAscent(g.fontSize) + Math.Max(0f, above));
        }
        foreach (RowPart part in row) {
            TextLine line = part.textLine;
            if (part.text.Length > 0) {
                rowBottom = Math.Max(rowBottom, yText + line.font.GetDescent(line.fontSize));
            }
            if (part.startsParagraph) {
                // The top of the paragraph is the top of its first row, of the
                // tallest text in it
                part.paragraph.yText = yText;
                part.paragraph.y1 = yText - Math.Max(ascent, line.font.GetAscent(line.fontSize));
            }
            if (part.endsTextLine) {
                part.paragraph.y2 = yText + line.font.GetDescent(line.fontSize);
            }
        }
    }

    private void DrawRow(Page page, bool lastRowOfParagraph) {
        joinReserved = false;
        leadingSpace = false;
        bool endSpace = rowEndSpace;
        rowEndSpace = false;
        if (!rowOpen) {
            return;
        }
        PlaceRow();
        if (row.Count == 0) {
            return;
        }
        Paragraph paragraph = row[0].paragraph;
        Alignment alignment = paragraph.explicitAlignment ? paragraph.alignment : Alignment.LEFT;
        RowPart last = row[row.Count - 1];
        float rowWidth = last.x + Width(last.textLine, Util.TrimTrailingSpaces(last.text)) - x;

        if (alignment == Alignment.JUSTIFY && !lastRowOfParagraph) {
            bool begins = HasWordAfter(0, 0);
            DrawJustifiedRow(page, endSpace);
            if (begins) {
                begunParagraph = paragraphIndex;
            }
        } else {
            float shift = 0f;
            if (alignment == Alignment.RIGHT) {
                shift = w - rowWidth;
            } else if (alignment == Alignment.CENTER) {
                shift = (w - rowWidth) / 2f;
            }
            // A row wider than the frame, as one character wider than a narrow
            // column, starts at the frame's left and runs past its right, as a word
            // processor has it: centered or right-aligned it ran out to the left, past
            // the frame's edge (PDFjet Write's fuzz, 9 November 2026)
            shift = Math.Max(0f, shift);
            RowPart lastWithText = LastWithText();
            foreach (RowPart part in row) {
                BeginParagraphElement(page, part.paragraph, part.x + shift, yText);
                TextLine line = part.textLine.CopyWithText(part.text);
                if (endSpace && part == lastWithText && part.text[part.text.Length - 1] != ' ') {
                    // The space of the word break, drawn after the last word of
                    // the row, and left out of its underline
                    line = part.textLine.CopyWithText(part.text + Single.space);
                    line.isLastToken = true;
                } else if (lastRowOfParagraph && part == lastWithText && part.text[part.text.Length - 1] == ' ') {
                    // The last word of the paragraph, with the space that every
                    // word has after it, left out of its underline too: a link
                    // that ended a paragraph was underlined one space too far
                    // (14 October 2026)
                    line.isLastToken = true;
                }
                Draw(line.SetLocation(part.x + shift, yText), part.textLine, page);
                EndParagraphElement(page);
                if (part.startsParagraph) {
                    part.paragraph.xText += shift;
                }
                if (part.endsTextLine) {
                    part.paragraph.x2 = part.x + Width(part.textLine, part.text) + shift;
                }
            }
            begunParagraph = paragraphIndex;
        }
        row.Clear();
    }

    // Draws the words of the row one by one, with the width left in the row shared
    // out among the spaces between them. The width of the row is measured as its
    // words are placed, a word and a space at a time: measured whole, it has the
    // kerning between a space and the letters beside it, which the words placed
    // one by one do not, and a row in a font that kerns them ran past the right
    // edge (the review of 28 October 2026).
    private void DrawJustifiedRow(Page page, bool endSpace) {
        int spaces = 0;
        for (int i = 0; i < row.Count; i++) {
            String text = row[i].text;
            for (int j = 0; j < text.Length; j++) {
                if (text[j] == ' ' && HasWordAfter(i, j + 1)) {
                    spaces++;
                }
            }
        }
        float dx = (spaces > 0) ? ((x + w) - PlaceWords(page, 0f, endSpace, false)) / spaces : 0f;
        PlaceWords(page, dx, endSpace, true);
    }

    // Places the words of the row from the left edge of the frame, dx further
    // apart at each space with a word after it, and draws them when draw is
    // true. Returns where the last word ends.
    private float PlaceWords(Page page, float dx, bool endSpace, bool draw) {
        float xWord = x;
        float wordEnd = x;
        for (int i = 0; i < row.Count; i++) {
            RowPart part = row[i];
            String text = part.text;
            int start = 0;
            while (start < text.Length) {
                int end = text.IndexOf(' ', start);
                if (end == -1) {
                    end = text.Length;
                }
                if (end > start && !draw) {
                    xWord += Width(part.textLine, text.Substring(start, end - start));
                    wordEnd = xWord;
                } else if (end > start) {
                    String word = text.Substring(start, end - start);
                    BeginParagraphElement(page, part.paragraph, xWord, yText);
                    // The space after the word may be the first character of
                    // the next part, where Paragraph.SpaceMovesToNext put it,
                    // or have gone with the word to the next row.
                    String next = (end < text.Length) ? null : TextAfter(i);
                    bool spaceAfter = end < text.Length
                            || (next != null ? next[0] == ' ' : endSpace);
                    if (spaceAfter) {
                        // The word with the space after it, so that a screen
                        // reader and a text extractor see the word break; the
                        // stretch of the row places the next word, so nothing
                        // moves, and the underline stops at the word, as the
                        // last token of a line in a TextColumn does.
                        TextLine withSpace = part.textLine.CopyWithText(word + Single.space);
                        withSpace.isLastToken = true;
                        Draw(withSpace.SetLocation(xWord, yText), part.textLine, page);
                    } else {
                        Draw(part.textLine.CopyWithText(word).SetLocation(xWord, yText), part.textLine, page);
                    }
                    EndParagraphElement(page);
                    xWord += Width(part.textLine, word);
                    wordEnd = xWord;
                }
                if (end < text.Length) {
                    xWord += Width(part.textLine, Single.space);
                    if (HasWordAfter(i, end + 1)) {
                        xWord += dx;
                    }
                }
                start = end + 1;
            }
            if (draw && part.endsTextLine) {
                part.paragraph.x2 = xWord;
            }
        }
        return wordEnd;
    }

    // Returns the last part of the row that has text: a text line whose first
    // word goes on the next row leaves an empty part at the end of the row.
    private RowPart LastWithText() {
        for (int i = row.Count - 1; i >= 0; i--) {
            if (row[i].text.Length > 0) {
                return row[i];
            }
        }
        return null;
    }

    // Returns the text of the first part after this one in the row that has
    // text, or null when there is none.
    private String TextAfter(int partIndex) {
        for (int i = partIndex + 1; i < row.Count; i++) {
            if (row[i].text.Length > 0) {
                return row[i].text;
            }
        }
        return null;
    }

    // Returns true when a word follows this position of the row.
    private bool HasWordAfter(int partIndex, int charIndex) {
        for (int i = partIndex; i < row.Count; i++) {
            String text = row[i].text;
            for (int j = (i == partIndex) ? charIndex : 0; j < text.Length; j++) {
                if (text[j] != ' ') {
                    return true;
                }
            }
        }
        return false;
    }

    private static float Width(TextLine textLine, String text) {
        return textLine.WidthOf(text);   // Of its glyphs, for text such as Hindi
    }

    // Splits the text of the text line into words, or, for CJK text, which has no
    // spaces between its words, into runs of characters that fit in the width,
    // never between the two halves of a surrogate pair.
    // Splits the text of code into words at the last space of each run, which
    // the frame draws after a word, as it does the space between two words. The
    // other spaces of the run stay with the word before them, or the word after
    // them at the start of the text: `a  b` is "a " and "b".
    internal static List<String> SplitKeepingSpaces(String text) {
        List<String> list = new List<String>();
        int start = 0;
        for (int i = 0; i < text.Length; i++) {
            if (text[i] == ' ' && i > start && (i + 1 == text.Length || text[i + 1] != ' ')) {
                list.Add(text.Substring(start, i - start));
                start = i + 1;
            }
        }
        if (start < text.Length) {
            list.Add(text.Substring(start));
        }
        return list;
    }

    private List<String> Tokenize(TextLine textLine) {
        List<String> list = new List<String>();
        if (!Util.IsCJK(textLine.text)) {
            if (textLine.keepSpaces && textLine.text.Contains("  ")) {
                return SplitKeepingSpaces(textLine.text);
            }
            list.AddRange(Util.SplitOnWhitespace(textLine.text));
            return list;
        }
        StringBuilder buf = new StringBuilder();
        // The spaces at the end are left out, as SplitOnWhitespace leaves them
        // out of other text: each token is drawn with a space after it, and the
        // spaces in the last one were drawn as well, two or more of them on a
        // row of their own (the fuzz of 11 December 2026)
        String text = TrimEnd(textLine.text);
        for (int i = 0; i < text.Length; i += Util.CharCount(text, i)) {
            String ch = text.Substring(i, Util.CharCount(text, i));
            if (textLine.font.StringWidth(textLine.fallbackFont, textLine.fontSize, buf.ToString() + ch) <= w) {
                buf.Append(ch);
            } else {
                String full = buf.ToString();
                int end = Util.CjkLineEnd(full, ch);
                // The spaces where the row breaks are left out, at the end of
                // the token and at the start of the next: each token is drawn
                // with a space after it, the next row started with the spaces
                // after the first, and a token of spaces only took a row of
                // its own
                String token = TrimEnd(full.Substring(0, end));
                if (token.Length > 0) {
                    list.Add(token);
                }
                buf.Length = 0;
                buf.Append(TrimStart(full.Substring(end) + ch));
            }
        }
        if (TrimEnd(buf.ToString()).Length > 0) {
            list.Add(buf.ToString());
        }
        return list;
    }

    // The text without the ASCII whitespace at its end.
    private static String TrimEnd(String text) {
        int end = text.Length;
        while (end > 0 && Util.IsASCIIWhitespace(text[end - 1])) {
            end--;
        }
        return text.Substring(0, end);
    }

    // The text without the ASCII whitespace at its start.
    private static String TrimStart(String text) {
        int start = 0;
        while (start < text.Length && Util.IsASCIIWhitespace(text[start])) {
            start++;
        }
        return text.Substring(start);
    }

    internal static bool Finite(float value) {
        return !float.IsNaN(value) && !float.IsInfinity(value);
    }
}   // End of TextFrame.cs
}   // End of namespace PDFjet.NET
