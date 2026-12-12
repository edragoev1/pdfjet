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
    // The main text of the paragraph a row was last opened in, found once for
    // each paragraph: counting the characters of a long text line for each
    // frame it flows into made the time grow with its square
    private Paragraph leadOf = null;
    private TextLine leadMain = null;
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
    // The text line the row has room for: the row's first text line in the
    // first row of a frame or of a paragraph, whose ascent placed it; in the
    // rows after, the tallest text line of the row before, whose height set
    // the row's baseline. LowerRow and RisesOutOfFrame measure a larger text
    // against it, so that rows of text with smaller inline code in it, at 0.9
    // of the size, are evenly apart wherever the code falls, and a larger word
    // still has its room.
    private TextLine rowLine;
    private TextLine spacingLine;   // The text line that set nextBaseline, for rowLine
    private TextLine rowTallest;    // The tallest text line of the row drawn last
    private TextLine baseLine;      // The paragraph's main text: its text line of the most characters
    private Paragraph baseOf;       // The paragraph of baseLine
    private float nextBaseline;
    private bool startsParagraph;   // The next row starts a paragraph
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
    // Whether a list, and an item of it, are open: a run of paragraphs that
    // have a label is one list.
    private bool inList;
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
    /// the one before, a line in a larger size, a heading, takes as many whole
    /// lines as it needs, and one empty line separates the paragraphs. So the
    /// lines of frames side by side line up, as the columns of a page.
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
    /// NaN is taken as 1. The gap between paragraphs is SetParagraphGap's, and
    /// stays as it is.
    /// </summary>
    public TextFrame SetLineSpacing(float lineSpacing) {
        if (float.IsNaN(lineSpacing)) {
            lineSpacing = 1f;
        }
        this.lineSpacing = Math.Max(0.8f, Math.Min(3f, lineSpacing));
        return this;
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

    /// <summary>
    /// Does nothing: one empty line separates the paragraphs, as the lines of a
    /// frame are on a grid of lines of its main text.
    /// </summary>
    [Obsolete("The gap between paragraphs is one line, so that the lines of frames side by side line up.")]
    public TextFrame SetParagraphGap(float paragraphGap) {
        return this;
    }

    // Returns the baseline of the first line of the grid at or below the
    // baseline: the grid of the frame's main text, whose first baseline is its
    // ascent below the top of the frame, and the next ones its line advance
    // apart. A baseline within a thousandth of a line below a line of the grid
    // is on it.
    private float OnGrid(float baseline) {
        TextLine line = Grid(null);
        if (line == null) {
            return baseline;
        }
        float step = LineAdvance(line);
        if (!(step > 0f)) {
            return baseline;
        }
        float origin = y + line.font.GetAscent(line.fontSize);
        float q = (float) ((float) (baseline - origin) / step) - 0.001f;
        float lines = (float) Math.Ceiling(q);
        if (!(lines > 0f)) {
            return origin;
        }
        return origin + (float) (lines * step);
    }

    // Returns the text line of the grid, found the first time, or the text line
    // given when the frame has no text.
    private TextLine Grid(TextLine textLine) {
        if (!gridFound) {
            gridLine = GridText(paragraphs);
            gridFound = true;
        }
        return gridLine ?? textLine;
    }

    // Returns the frame's main text: the first of its text lines in the font and
    // the size that most of its characters (code points) are in, or null for a
    // frame of no text.
    private static TextLine GridText(List<Paragraph> paragraphs) {
        List<TextLine> first = new List<TextLine>();
        List<int> counts = new List<int>();
        foreach (Paragraph paragraph in paragraphs) {
            foreach (TextLine line in paragraph.lines) {
                int i = 0;
                while (i < first.Count && (first[i].font != line.font || first[i].fontSize != line.fontSize)) {
                    i++;
                }
                if (i == first.Count) {
                    first.Add(line);
                    counts.Add(0);
                }
                int n = 0;
                foreach (char c in line.text) {
                    if (!char.IsLowSurrogate(c)) {
                        n++;
                    }
                }
                counts[i] += n;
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

        elementParagraph = null;
        element = null;
        continuedParagraph = continued ? paragraphs[startParagraph] : null;
        float bottom = DrawParagraphs(page);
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
        }
        return new float[] {x + w, bottom};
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
        startsParagraph = false;
        joinReserved = false;
        leadingSpace = false;
        rowEndSpace = false;
        row.Clear();
        rowBottom = y;
        float bottom = y;
        while (paragraphIndex < paragraphs.Count) {
            Paragraph paragraph = paragraphs[paragraphIndex];
            while (lineIndex < paragraph.lines.Count) {
                TextLine textLine = paragraph.lines[lineIndex];
                if (!rowOpen && !OpenRow(textLine)) {
                    DrawRow(page, false);
                    return Math.Max(bottom, rowBottom);
                }
                if (lineIndex == 0 && baseOf != paragraph) {
                    baseLine = MainText(paragraph);
                    baseOf = paragraph;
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
                    SpaceAfterRow(textLine);
                    if (textLine.lineBreaks > 1) {
                        // Each empty row as far apart as the rows of text,
                        // with the line spacing: without it an empty row was
                        // a row at spacing 1, half the others' at spacing 2
                        nextBaseline += (textLine.lineBreaks - 1) * LineAdvance(textLine);
                    }
                }
            }
            DrawRow(page, true);
            xText = x;
            rowOpen = false;
            if (paragraph.lines.Count > 0) {
                // The next paragraph starts below the descent of this one, after the gap.
                TextLine lastLine = paragraph.lines[paragraph.lines.Count - 1];
                float descent = lastLine.font.GetDescent(lastLine.fontSize);
                // A larger text in the last row: the next paragraph under its
                // descent, the deeper
                TextLine tallest = TallerThanBase();
                if (tallest != null) {
                    descent = Math.Max(descent, tallest.font.GetDescent(tallest.fontSize));
                }
                nextBaseline = yText + descent;
                startsParagraph = true;
            }
            paragraphIndex++;
            lineIndex = 0;
        }
        return Math.Max(bottom, rowBottom);
    }

    // Starts a row of text for the text line, below the previous row or at the
    // top of the frame. Returns false when the row does not fit in the height of
    // the frame. The first row of a frame always fits, so the text keeps flowing.
    private bool OpenRow(TextLine textLine) {
        // The first row of a paragraph, or of the frame, is placed for the
        // paragraph's main text when it is larger than the text the row starts
        // with, inline code: placed for the code, the row was lowered for the
        // text after it, by a whole line of the grid.
        TextLine lead = textLine;
        if ((!rowPlaced || startsParagraph) && paragraphIndex < paragraphs.Count) {
            Paragraph paragraph = paragraphs[paragraphIndex];
            if (leadOf != paragraph) {
                leadOf = paragraph;
                leadMain = MainText(paragraph);
            }
            TextLine main = leadMain;
            if (main != null && main.fontSize > textLine.fontSize) {
                lead = main;
            }
        }
        float baseline = y + lead.font.GetAscent(lead.fontSize);
        if (rowPlaced) {
            baseline = nextBaseline;
            if (startsParagraph) {
                // The empty line, one line of the grid, then the ascent.
                baseline += LineAdvance(Grid(textLine)) + lead.font.GetAscent(lead.fontSize);
            }
        }
        baseline = OnGrid(baseline);
        if (h > 0f && rowPlaced &&
                (baseline + lead.font.GetDescent(lead.fontSize)) > (y + h)) {
            return false;
        }
        xText = x;
        yText = baseline;
        rowOpen = true;
        rowLine = lead;
        if (rowPlaced && !startsParagraph && spacingLine != null) {
            rowLine = spacingLine;
        }
        firstRow = !rowPlaced;
        rowPlaced = true;
        startsParagraph = false;
        return true;
    }

    // Draws the tokens of the text line that are left, wrapping them at the width
    // of the frame. Returns false when a row does not fit in the height of the
    // frame; the tokens that are left stay for the next frame.
    private bool DrawTokens(Page page, Paragraph paragraph, TextLine textLine) {
        if (RisesOutOfFrame(textLine)) {
            return false;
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
            SpaceAfterRow(textLine);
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
        int end = TextBlock.NextCharacterBreak(token, 0);
        while (end < token.Length) {
            int next = TextBlock.NextCharacterBreak(token, end);
            if (textLine.WidthOf(token.Substring(0, next)) > w) {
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
                if (!inList) {
                    page.BeginStructElement(StructElem.L);
                    inList = true;
                }
                page.BeginStructElement(StructElem.LI);
                if (!continued) {
                    paragraph.listLabel.SetStructureType(StructElem.LBL);
                    paragraph.listLabel.SetLocation(x - paragraph.listLabelIndent, y);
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

    // Returns true when the text line, which goes on the open row, is larger
    // than the row was placed for, and LowerRow would then move the row past
    // the height of the frame, where nothing would hold it back. The text line
    // stays for the next frame. The first row of a frame always fits, as
    // OpenRow says.
    private bool RisesOutOfFrame(TextLine textLine) {
        if (h <= 0f || firstRow || !rowOpen || textLine.fontSize <= rowLine.fontSize) {
            return false;
        }
        float rise = textLine.font.GetAscent(textLine.fontSize) - rowLine.font.GetAscent(rowLine.fontSize);
        return OnGrid(yText + rise) + textLine.font.GetDescent(textLine.fontSize) > y + h;
    }

    // Sets the baseline of the next row in the paragraph: below the row drawn
    // last by its tallest text, as a row is as tall as its tallest text, or by
    // the text line when the row had no text. When the tallest text is larger
    // than the paragraph's main text, only the part of its advance under the
    // baseline counts, and then the main text's ascent: a large word makes
    // its own row taller, not the rows after it.
    private void SpaceAfterRow(TextLine textLine) {
        TextLine taller = TallerThanBase();
        if (taller != null) {
            // Never less than the main text's own: a word a little taller
            // in a font of less descent does not bring the next row closer
            float below = Math.Max(
                    LineAdvance(taller) - taller.font.GetAscent(taller.fontSize),
                    LineAdvance(baseLine) - baseLine.font.GetAscent(baseLine.fontSize));
            nextBaseline = yText + (below + baseLine.font.GetAscent(baseLine.fontSize));
            spacingLine = baseLine;
            return;
        }
        TextLine tallest = rowTallest ?? textLine;
        nextBaseline = yText + LineAdvance(tallest);
        spacingLine = tallest;
    }

    // The row's tallest text line when its ascent is above that of the
    // paragraph's main text, or null.
    private TextLine TallerThanBase() {
        TextLine t = rowTallest;
        if (t == null || baseLine == null || !baseOf.lines.Exists(l => ReferenceEquals(l, t))) {
            return null;
        }
        return t.font.GetAscent(t.fontSize) > baseLine.font.GetAscent(baseLine.fontSize) ? t : null;
    }

    // The paragraph's text line of the most characters (code points), the
    // first of them.
    private static TextLine MainText(Paragraph paragraph) {
        TextLine best = null;
        int most = 0;
        foreach (TextLine line in paragraph.lines) {
            int n = 0;
            foreach (char c in line.text) {
                if (!char.IsLowSurrogate(c)) {
                    n++;
                }
            }
            if (best == null || n > most) {
                best = line;
                most = n;
            }
        }
        return best;
    }

    // How far the baseline of the next row is below the text line's: its height
    // and its font's line gap, times the line spacing.
    private float LineAdvance(TextLine textLine) {
        return (textLine.GetHeight() + textLine.font.GetLineGap(textLine.fontSize)) * lineSpacing;
    }

    // Moves the row down so that its tallest text is below the row before it,
    // or the top of the frame: the row was placed for its first text line, and
    // a larger word after that one rose out of it. Fonts of one size stay on
    // the baseline they have, or the rows of a paragraph with a word in another
    // font would not be evenly apart.
    private void LowerRow() {
        float ascent = rowLine.font.GetAscent(rowLine.fontSize);
        float rise = 0f;
        foreach (RowPart part in row) {
            if (part.text.Length > 0 && part.textLine.fontSize > rowLine.fontSize) {
                rise = Math.Max(rise, part.textLine.font.GetAscent(part.textLine.fontSize) - ascent);
            }
        }
        if (rise == 0f) {
            return;
        }
        // Lowered to the next line of the grid that leaves it room
        rise = OnGrid(yText + rise) - yText;
        yText += rise;
        foreach (RowPart part in row) {
            if (part.startsParagraph) {
                part.paragraph.yText += rise;
            }
            if (part.endsTextLine) {
                part.paragraph.y2 = yText + part.textLine.font.GetDescent(part.textLine.fontSize);
            }
        }
    }

    private void DrawRow(Page page, bool lastRowOfParagraph) {
        joinReserved = false;
        leadingSpace = false;
        bool endSpace = rowEndSpace;
        rowEndSpace = false;
        if (row.Count == 0) {
            return;
        }
        LowerRow();
        rowTallest = null;
        foreach (RowPart part in row) {
            if (part.text.Length > 0 && (rowTallest == null
                    || LineAdvance(part.textLine) > LineAdvance(rowTallest))) {
                rowTallest = part.textLine;
            }
        }
        foreach (RowPart part in row) {
            if (part.text.Length > 0) {
                rowBottom = Math.Max(rowBottom, yText + part.textLine.font.GetDescent(part.textLine.fontSize));
            }
        }
        Paragraph paragraph = row[0].paragraph;
        Alignment alignment = paragraph.explicitAlignment ? paragraph.alignment : Alignment.LEFT;
        RowPart last = row[row.Count - 1];
        float rowWidth = last.x + Width(last.textLine, Util.TrimTrailingSpaces(last.text)) - x;

        if (alignment == Alignment.JUSTIFY && !lastRowOfParagraph) {
            DrawJustifiedRow(page, endSpace);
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
        String text = textLine.text;
        for (int i = 0; i < text.Length; i += Util.CharCount(text, i)) {
            String ch = text.Substring(i, Util.CharCount(text, i));
            if (textLine.font.StringWidth(textLine.fallbackFont, textLine.fontSize, buf.ToString() + ch) <= w) {
                buf.Append(ch);
            } else {
                String full = buf.ToString();
                int end = Util.CjkLineEnd(full, ch);
                if (end > 0) {
                    list.Add(full.Substring(0, end));
                }
                buf.Length = 0;
                buf.Append(full, end, full.Length - end);
                buf.Append(ch);
            }
        }
        if (buf.Length > 0) {
            list.Add(buf.ToString());
        }
        return list;
    }

    internal static bool Finite(float value) {
        return !float.IsNaN(value) && !float.IsInfinity(value);
    }
}   // End of TextFrame.cs
}   // End of namespace PDFjet.NET
