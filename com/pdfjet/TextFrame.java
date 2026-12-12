/*
 * TextFrame.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.*;

/**
 * Paragraphs of text lines, wrapped at the width of the frame, with an optional
 * border. A frame with a height draws as much of the text as fits and keeps the
 * rest for the next frame, so text flows from frame to frame. A frame without a
 * height draws all of the text. Drawing consumes the text: a second drawOn draws
 * what is left, so build a new frame to draw the same text again.
 * <p>
 * Use a TextFrame for text that continues from one frame to the next: the
 * columns of an article, or the pages of a long text. Use a TextColumn to
 * draw paragraphs in one place, with justified text or a rotation, and a
 * TextBlock for one run of text in one font. Please see Example_14 and
 * Example_15.
 */
public class TextFrame implements Drawable {
    /** Told of each line of text as the frame draws it, at its place on the page. */
    public interface Listener {
        /**
         * A line drawn: its text, font, size and color, at x, the left of
         * its first letter, and y, its baseline; and the text line of the
         * paragraph it is a piece of, so that a program can tell which of its
         * text a point on the page is (hit testing). The pieces of a source
         * are drawn in the order of its text, whole words, or a word cut at
         * a soft hyphen (ending with a hyphen) or where it does not fit.
         * <p>
         * Two things to know when matching the pieces with their sources: a
         * space at the start of a text line (before a bold word, say) is
         * drawn at the end of the piece before it, so it comes with the
         * source before; and a word's soft hyphens (U+00AD) where it is not
         * broken stay in the text of its piece, drawn as nothing.
         *
         * @param line the text line, as drawn.
         * @param x the left of its first letter.
         * @param y its baseline.
         * @param source the text line of the paragraph the line is a piece
         *     of, or null for a list's label.
         */
        void drawn(TextLine line, float x, float y, TextLine source);
    }

    private Listener listener;
    private float lineSpacing = 1f;

    /**
     * Sets the listener told of each line of text as it is drawn: not of
     * the lines drawOn(null) only measures.
     *
     * @param listener the listener, or null for none.
     * @return this TextFrame.
     */
    public TextFrame setListener(Listener listener) {
        this.listener = listener;
        return this;
    }

    /**
     * Sets the space between the lines of a paragraph, as a factor of the
     * font's own: 1 as the font has it, 1.5 half again as much. The gap
     * between paragraphs is setParagraphGap's, and stays as it is.
     *
     * @param lineSpacing the factor, from 0.8 to 3; NaN is taken as 1.
     * @return this TextFrame.
     */
    public TextFrame setLineSpacing(float lineSpacing) {
        if (Float.isNaN(lineSpacing)) {
            lineSpacing = 1f;
        }
        this.lineSpacing = Math.max(0.8f, Math.min(3f, lineSpacing));
        return this;
    }

    // Draws a line of text, a piece of the source, and tells the listener;
    // not when the frame only measures (no page), as nothing is drawn then,
    // and not of an empty piece, which draws nothing: the part a text line
    // leaves at the end of a row when its first word goes on the next
    private void draw(TextLine line, TextLine source, Page page) throws Exception {
        if (listener != null && page != null && !line.text.isEmpty()) {
            listener.drawn(line, line.x + line.xOffset, line.y, source);
        }
        line.drawOn(page);
    }

    private final List<Paragraph> paragraphs;
    private float x;
    private float y;
    private float w;
    private float h;
    private float textBottom = 0f;      // The bottom of the text drawn by the last drawOn
    // The text line that sets the grid of the lines, found the first time the
    // frame places a row, and whether it was looked for
    private TextLine gridLine = null;
    private boolean gridFound = false;
    // The main text of the paragraph a row was last opened in, found once for
    // each paragraph: counting the characters of a long text line for each
    // frame it flows into made the time grow with its square
    private Paragraph leadOf = null;
    private TextLine leadMain = null;
    private boolean border = false;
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
    private boolean rowOpen;
    private boolean rowPlaced;
    // True while the open row is the first of the frame.
    private boolean firstRow;
    // The text line the row has room for: the row's first text line in the
    // first row of a frame or of a paragraph, whose ascent placed it; in the
    // rows after, the tallest text line of the row before, whose height set
    // the row's baseline. lowerRow and risesOutOfFrame measure a larger text
    // against it, so that rows of text with smaller inline code in it, at 0.9
    // of the size, are evenly apart wherever the code falls, and a larger word
    // still has its room.
    private TextLine rowLine;
    private TextLine spacingLine;   // The text line that set nextBaseline, for rowLine
    private TextLine rowTallest;    // The tallest text line of the row drawn last
    private TextLine baseLine;      // The paragraph's main text: its text line of the most characters
    private Paragraph baseOf;       // The paragraph of baseLine
    private float nextBaseline;
    private boolean startsParagraph;    // The next row starts a paragraph
    private float rowBottom;            // The bottom of the last row drawn
    // True when the row has room for the first word of the next text line,
    // which goes on from the last word of this one: see Paragraph.addJoined.
    private boolean joinReserved;
    // True when the next text line starts with the space after the last word
    // of this one: see Paragraph.spaceMovesToNext.
    private boolean leadingSpace;
    // True when the row ends where a space moved to the next text line, and
    // the word that has it goes on the next row: the space is drawn after the
    // last word of the row, so that the word break is in the text.
    private boolean rowEndSpace;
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
    private boolean inList;
    private boolean inItem;

    // The text of the row being drawn, drawn when the row is complete, so that it
    // can be aligned: each part is a text line with some of its text.
    private final List<RowPart> row = new ArrayList<RowPart>();

    private static final class RowPart {
        final TextLine textLine;
        final String text;
        final float x;
        final Paragraph paragraph;
        final boolean startsParagraph;  // The first text of the paragraph
        final boolean endsTextLine;     // The last text of the text line

        RowPart(TextLine textLine, String text, float x, Paragraph paragraph,
                boolean startsParagraph, boolean endsTextLine) {
            this.textLine = textLine;
            this.text = text;
            this.x = x;
            this.paragraph = paragraph;
            this.startsParagraph = startsParagraph;
            this.endsTextLine = endsTextLine;
        }
    }

    /**
     * Creates a text frame from paragraphs of text lines. The lines of the frame
     * are on a grid: each is one line of the main text of the frame lower than
     * the one before, a line in a larger size, a heading, takes as many whole
     * lines as it needs, and one empty line separates the paragraphs. So the
     * lines of frames side by side line up, as the columns of a page.
     *
     * @param paragraphs the paragraphs.
     */
    public TextFrame(List<Paragraph> paragraphs) {
        this.paragraphs = paragraphs;
    }

    /**
     * Creates a text frame from strings, one paragraph each, in the font at its
     * size. An empty line separates the paragraphs.
     *
     * @param f1 the font.
     * @param inputList the paragraphs.
     */
    public TextFrame(Font f1, List<String> inputList) {
        this.paragraphs = new ArrayList<Paragraph>();
        for (String text : inputList) {
            this.paragraphs.add(new Paragraph(new TextLine(f1, text)));
        }
    }

    /**
     * Sets the location of the top left corner of this text frame.
     *
     * @param x the x coordinate.
     * @param y the y coordinate.
     * @return this TextFrame object.
     */
    public TextFrame setLocation(float x, float y) {
        this.x = x;
        this.y = y;
        return this;
    }

    /**
     * Sets the width at which the lines wrap.
     *
     * @param w the width.
     * @return this TextFrame object.
     */
    public TextFrame setWidth(float w) {
        this.w = w;
        return this;
    }

    /**
     * Sets the height of this text frame. With a height of 0, the default, the
     * frame draws all of its text.
     *
     * @param h the height.
     * @return this TextFrame object.
     */
    public TextFrame setHeight(float h) {
        this.h = h;
        return this;
    }

    /**
     * Returns the width of this text frame.
     *
     * @return the width.
     */
    public float getWidth() {
        return this.w;
    }

    /**
     * Returns the height of this text frame.
     *
     * @return the height.
     */
    public float getHeight() {
        return this.h;
    }

    /**
     * Does nothing: one empty line separates the paragraphs, as the lines of a
     * frame are on a grid of lines of its main text.
     *
     * @param paragraphGap not used.
     * @return this TextFrame object.
     * @deprecated the gap between paragraphs is one line, so that the lines of
     *     frames side by side line up.
     */
    @Deprecated
    public TextFrame setParagraphGap(float paragraphGap) {
        return this;
    }

    // Returns the baseline of the first line of the grid at or below the
    // baseline: the grid of the frame's main text, whose first baseline is its
    // ascent below the top of the frame, and the next ones its line advance
    // apart. A baseline within a thousandth of a line below a line of the grid
    // is on it.
    private float onGrid(float baseline) {
        TextLine line = grid(null);
        if (line == null) {
            return baseline;
        }
        float step = lineAdvance(line);
        if (!(step > 0f)) {
            return baseline;
        }
        float origin = y + line.font.getAscent(line.fontSize);
        float lines = (float) Math.ceil((baseline - origin) / step - 0.001f);
        if (!(lines > 0f)) {
            return origin;
        }
        return origin + lines * step;
    }

    // Returns the text line of the grid, found the first time, or the text line
    // given when the frame has no text.
    private TextLine grid(TextLine textLine) {
        if (!gridFound) {
            gridLine = gridText(paragraphs);
            gridFound = true;
        }
        return gridLine == null ? textLine : gridLine;
    }

    // Returns the frame's main text: the first of its text lines in the font and
    // the size that most of its characters are in, or null for a frame of no
    // text.
    private static TextLine gridText(List<Paragraph> paragraphs) {
        List<TextLine> first = new ArrayList<TextLine>();
        List<Integer> counts = new ArrayList<Integer>();
        for (Paragraph paragraph : paragraphs) {
            for (TextLine line : paragraph.lines) {
                int i = 0;
                while (i < first.size() && (first.get(i).font != line.font
                        || first.get(i).fontSize != line.fontSize)) {
                    i++;
                }
                if (i == first.size()) {
                    first.add(line);
                    counts.add(0);
                }
                counts.set(i, counts.get(i) + line.text.codePointCount(0, line.text.length()));
            }
        }
        TextLine best = null;
        int most = -1;
        for (int i = 0; i < first.size(); i++) {
            if (counts.get(i) > most) {
                best = first.get(i);
                most = counts.get(i);
            }
        }
        return best;
    }

    /**
     * Sets whether a border is drawn around this text frame.
     *
     * @param border true to draw a border.
     * @return this TextFrame object.
     */
    public TextFrame setBorders(boolean border) {
        this.border = border;
        return this;
    }

    /**
     * Sets the border color and draws a border around this text frame.
     * Color.transparent removes the border.
     *
     * @param color the color as a 0xRRGGBB value, for example Color.blue.
     * @return this TextFrame object.
     */
    public TextFrame setBorderColor(int color) {
        if (color == Color.transparent) {
            this.border = false;
            return this;
        }
        return setBorderColor(Util.toRGB(color));
    }

    /**
     * Sets the border color and draws a border around this text frame.
     *
     * @param rgbColor the red, green and blue components, from 0.0 to 1.0.
     * @return this TextFrame object.
     */
    public TextFrame setBorderColor(float[] rgbColor) {
        this.borderColor = Util.copyOf(rgbColor);
        this.border = true;
        return this;
    }

    /**
     * Sets the border width.
     *
     * @param borderWidth the border width.
     * @return this TextFrame object.
     */
    public TextFrame setBorderWidth(float borderWidth) {
        this.borderWidth = borderWidth;
        return this;
    }

    /**
     * Sets the dash pattern of the border.
     *
     * @param borderPattern the dash pattern, for example "[3] 0".
     * @return this TextFrame object.
     */
    public TextFrame setBorderDashPattern(String borderPattern) {
        this.borderPattern = borderPattern;
        return this;
    }

    /**
     * Returns the y coordinate of the bottom of the text drawn by the last
     * drawOn, or measured by it with no page: where what comes under the text
     * goes. drawOn returns the bottom of the frame when the frame has a height,
     * and this the bottom of the text in it. It is 0 before the first drawOn.
     *
     * @return the y coordinate of the bottom of the text.
     */
    public float getTextBottom() {
        return textBottom;
    }

    /**
     * Returns true if some of the text has not been drawn yet.
     *
     * @return true if there is more text to draw.
     */
    public boolean hasMoreText() {
        return paragraphIndex < paragraphs.size();
    }

    /**
     * Draws the text on the page: all of it when this frame has no height, or as
     * much as fits in the height, keeping the rest for the next frame. The first
     * line of a frame is drawn even when it does not fit, so the text always
     * flows, and a word wider than the frame is broken. With no page nothing is
     * drawn, the paragraphs get their coordinates and the text is kept.
     *
     * @param page the page to draw on.
     * @return the x and y coordinates of the bottom right corner of this frame,
     *     or of the text when the frame has no height; {@link #getTextBottom()}
     *     gives the bottom of the text in either case.
     * @throws Exception if an input or output exception occurred.
     */
    public float[] drawOn(Page page) throws Exception {
        return draw(page, page == null);
    }

    /**
     * Skips the text that fits in this frame: goes past it as drawOn(page)
     * does, drawing nothing, so that the next drawOn or skip goes on after
     * it. With setHeight and hasMoreText it tells how much of the text a
     * column of a height takes: for columns of one height, the text shared
     * out evenly among them, the shortest height at which none is left.
     *
     * @return the x and y coordinates of the bottom right corner of this frame,
     *     or of the text when the frame has no height, as drawOn's.
     * @throws Exception if an input or output exception occurred.
     */
    public float[] skip() throws Exception {
        return draw(null, false);
    }

    // The text drawn on the page, or with none only placed; kept, where the
    // frame started, when measured
    private float[] draw(Page page, boolean measured) throws Exception {
        if (!finite(x) || !finite(y) || !finite(w) || !finite(h)) {
            // No word is placed at NaN, and the frame hung (the review of 30
            // October 2026)
            if (!measured) {
                paragraphIndex = paragraphs.size(); // No more text to ask for
            }
            if (page != null) {
                page.pdf.fail(new IllegalArgumentException(
                        "The text frame's location and size must be numbers, not NaN or infinite."));
            }
            return new float[] {x + w, y};
        }
        int startParagraph = paragraphIndex;
        int startLine = lineIndex;
        boolean continued = startLine > 0 || tokens != null;
        // Measured, not drawn, so the text is kept: copied only then, as for
        // every frame it made the time grow with the square of the words
        List<String> startTokens = (!measured || tokens == null) ? null : new ArrayList<String>(tokens);
        int startToken = tokenIndex;

        elementParagraph = null;
        element = null;
        continuedParagraph = null;
        if (continued) {
            continuedParagraph = paragraphs.get(startParagraph);
        }
        float bottom = drawParagraphs(page);
        closeList(page);
        textBottom = bottom;
        if (h > 0f) {
            bottom = y + h;
        }
        if (border) {
            Rect rect = new Rect(x, y, w, bottom - y);
            rect.setBorderColor(borderColor);
            rect.setBorderWidth(borderWidth);
            rect.setBorderDashPattern(borderPattern);
            rect.drawOn(page);
        }

        if (measured) {
            paragraphIndex = startParagraph;
            lineIndex = startLine;
            tokens = startTokens;
            tokenIndex = startToken;
        }
        return new float[] {x + w, bottom};
    }

    /**
     * Draws the text on as many new pages as it needs, at the location and
     * the width of this frame on each: a whole book, page after page. The
     * height of the frame is the height of the text on each page; a frame
     * without one reaches down to the margin its location leaves at the top,
     * so text at 72, 72 keeps 72 points free at the bottom too. The pages are
     * created detached and added to the list, so that a footer or a page
     * number can be drawn on each before they are added to the PDF. A frame
     * with no text left needs no page.
     *
     * @param pdf the PDF document.
     * @param pages the list that receives the new pages.
     * @param pageSize the page size, for example Letter.PORTRAIT.
     * @return the x and y coordinates of the bottom right corner of this frame
     *     on the last page.
     * @throws Exception if an input or output exception occurred.
     */
    public float[] drawOn(PDF pdf, List<Page> pages, PageSize pageSize) throws Exception {
        float[] xy = new float[] {x + w, y};
        float height = h;
        if (!finite(x) || !finite(y) || !finite(w) || !finite(h)) {
            // No word is placed at NaN, and pages were made until the memory
            // ran out (review of 12 October 2026, F4)
            pdf.fail(new IllegalArgumentException(
                    "The text frame's location and size must be numbers, not NaN or infinite."));
            return xy;
        }
        if (height <= 0f && pageSize.getHeight() - 2f * y <= 0f) {
            // A frame in the bottom half of the page leaves no height above the
            // margin, and a frame with no height would draw all of the text on
            // the first page, past its bottom edge.
            pdf.fail(new IllegalStateException(
                    "The text frame has no height and is in the bottom half of the page: "
                    + "set its height, or put it higher on the page."));
        }
        try {
            while (hasMoreText()) {
                Page page = new Page(pdf, pageSize, Page.DETACHED);
                pages.add(page);
                if (height <= 0f) {
                    h = page.height - 2f * y;
                }
                // Each frame draws at least a line, so the text always flows.
                xy = drawOn(page);
            }
        } finally {
            h = height;
        }
        return xy;
    }

    // Draws the text that is left, as much of it as fits in the height of the
    // frame, and returns the bottom of the text drawn: of the last row, also
    // when the frame breaks inside a text line, whose rows drawn are below the
    // last whole text line (the review of 28 October 2026).
    private float drawParagraphs(Page page) throws Exception {
        xText = x;
        rowOpen = false;
        rowPlaced = false;
        firstRow = false;
        startsParagraph = false;
        joinReserved = false;
        leadingSpace = false;
        rowEndSpace = false;
        row.clear();
        rowBottom = y;
        float bottom = y;
        while (paragraphIndex < paragraphs.size()) {
            Paragraph paragraph = paragraphs.get(paragraphIndex);
            while (lineIndex < paragraph.lines.size()) {
                TextLine textLine = paragraph.lines.get(lineIndex);
                if (!rowOpen && !openRow(textLine)) {
                    drawRow(page, false);
                    return Math.max(bottom, rowBottom);
                }
                if (lineIndex == 0 && baseOf != paragraph) {
                    baseLine = mainText(paragraph);
                    baseOf = paragraph;
                }
                if (tokens == null) {
                    if (lineIndex == 0) {
                        paragraph.x1 = x;
                        paragraph.y1 = yText - textLine.font.getAscent(textLine.fontSize);
                        paragraph.xText = xText;
                        paragraph.yText = yText;
                    }
                    tokens = tokenize(textLine);
                    tokenIndex = 0;
                }
                if (!drawTokens(page, paragraph, textLine)) {
                    drawRow(page, false);
                    return Math.max(bottom, rowBottom);
                }
                paragraph.x2 = xText;
                paragraph.y2 = yText + textLine.font.getDescent(textLine.fontSize);
                bottom = paragraph.y2;
                tokens = null;
                tokenIndex = 0;
                lineIndex++;
                if (textLine.lineBreaks > 0 && lineIndex < paragraph.lines.size()) {
                    // A hard line break: the row ends here, as the last row
                    // of a paragraph does, not justified, and the next text
                    // line starts the next row, or a row lower for each more
                    // break, as <br><br> leaves an empty row
                    drawRow(page, true);
                    xText = x;
                    rowOpen = false;
                    spaceAfterRow(textLine);
                    if (textLine.lineBreaks > 1) {
                        // Each empty row as far apart as the rows of text,
                        // with the line spacing: without it an empty row was
                        // a row at spacing 1, half the others' at spacing 2
                        nextBaseline += (textLine.lineBreaks - 1) * lineAdvance(textLine);
                    }
                }
            }
            drawRow(page, true);
            xText = x;
            rowOpen = false;
            if (!paragraph.lines.isEmpty()) {
                // The next paragraph starts below the descent of this one, after the gap.
                TextLine lastLine = paragraph.lines.get(paragraph.lines.size() - 1);
                float descent = lastLine.font.getDescent(lastLine.fontSize);
                // A larger text in the last row: the next paragraph under its
                // descent, the deeper
                TextLine tallest = tallerThanBase();
                if (tallest != null) {
                    descent = Math.max(descent, tallest.font.getDescent(tallest.fontSize));
                }
                nextBaseline = yText + descent;
                startsParagraph = true;
            }
            paragraphIndex++;
            lineIndex = 0;
        }
        return Math.max(bottom, rowBottom);
    }

    // Starts a row of text for the text line, below the previous row or at the
    // top of the frame. Returns false when the row does not fit in the height of
    // the frame. The first row of a frame always fits, so the text keeps flowing.
    private boolean openRow(TextLine textLine) {
        // The first row of a paragraph, or of the frame, is placed for the
        // paragraph's main text when it is larger than the text the row starts
        // with, inline code: placed for the code, the row was lowered for the
        // text after it, by a whole line of the grid.
        TextLine lead = textLine;
        if ((!rowPlaced || startsParagraph) && paragraphIndex < paragraphs.size()) {
            Paragraph paragraph = paragraphs.get(paragraphIndex);
            if (leadOf != paragraph) {
                leadOf = paragraph;
                leadMain = mainText(paragraph);
            }
            TextLine main = leadMain;
            if (main != null && main.fontSize > textLine.fontSize) {
                lead = main;
            }
        }
        float baseline = y + lead.font.getAscent(lead.fontSize);
        if (rowPlaced) {
            baseline = nextBaseline;
            if (startsParagraph) {
                // The empty line, one line of the grid, then the ascent.
                baseline += lineAdvance(grid(textLine)) + lead.font.getAscent(lead.fontSize);
            }
        }
        baseline = onGrid(baseline);
        if (h > 0f && rowPlaced &&
                (baseline + lead.font.getDescent(lead.fontSize)) > (y + h)) {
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
    private boolean drawTokens(Page page, Paragraph paragraph, TextLine textLine) throws Exception {
        if (risesOutOfFrame(textLine)) {
            return false;
        }
        StringBuilder buf = new StringBuilder();
        float runLength = 0f;
        // Where the rest of the token starts, in a token broken into rows: the
        // rest is not copied for each row, which made the time grow with the
        // square of a word of thousands of rows (800,000 characters took 0.8
        // seconds where 200,000 took 0.08); it is copied once, when the frame
        // is full.
        int start = 0;
        // Found once: each looks through the text of the text lines, and a
        // word broken into rows comes here for every row
        boolean joinsNextLine = paragraph.joinsPrevious(lineIndex + 1);
        boolean spaceMoves = !joinsNextLine && paragraph.spaceMovesToNext(lineIndex);
        while (tokenIndex < tokens.size()) {
            if (!rowOpen && !openRow(textLine)) {
                if (start > 0) {
                    tokens.set(tokenIndex, tokens.get(tokenIndex).substring(start));
                }
                return false;
            }
            float available = (x + w) - xText;
            String token = window(textLine, tokens.get(tokenIndex), start, available);
            // The last word of a text line that the next text line goes on
            // from has no space after it, and it is measured with the words
            // joined to it, so that the row does not break between them.
            boolean last = (tokenIndex == tokens.size() - 1);
            boolean joinsNext = last && joinsNextLine;
            // The space after the last word goes at the start of the next text
            // line when that one's space is narrower.
            boolean spaceToNext = last && spaceMoves;
            // Whether the token is drawn with the space after it; the text is made
            // only when the token is drawn whole: made for each row of a word
            // broken into thousands of rows, it copied the rest of the word each time
            boolean withSpace = !(joinsNext || spaceToNext);
            // The first word of a text line starts with the space the text line
            // before left to it, unless the word starts a row: when it does not
            // fit, the row is drawn and the word starts the next one, without it.
            boolean leading = leadingSpace && tokenIndex == 0 && xText > x;
            leadingSpace = false;
            if (leading) {
                token = Single.space + token;
            }
            // The first word of a text line joined to the word before it is
            // in the row already when that word made room for it.
            boolean reserved = joinReserved && tokenIndex == 0;
            joinReserved = false;
            // The token is measured without the space that follows it, as in
            // TextColumn: a row is as wide as the text it shows.
            float tokenWidth = widthWithin(textLine, token, available - runLength);
            float joined = joinsNext
                    ? joinedWidth(paragraph, lineIndex, runLength + tokenWidth, available) : 0f;
            if (reserved || (runLength + tokenWidth + joined) <= available) {
                String text = withSpace ? token + Single.space : token;
                buf.append(text);
                runLength += width(textLine, text);
                tokenIndex++;
                start = 0;
                joinReserved = joinsNext;
                leadingSpace = spaceToNext;
                continue;
            }
            if (joinsNext && buf.length() == 0 && xText == x
                    && (runLength + tokenWidth) <= available) {
                // With the words joined to it the word is wider than the frame,
                // so they go on the next row.
                String text = withSpace ? token + Single.space : token;
                buf.append(text);
                runLength += width(textLine, text);
                tokenIndex++;
                start = 0;
                continue;
            }
            String[] parts = TextBlock.softHyphenBreak(token, available - runLength,
                    head -> width(textLine, head));
            if (parts != null) {
                // The token is broken at a soft hyphen, the row ending with a
                // hyphen, as far along as fits (review of 11 October 2026, #21)
                buf.append(parts[0]);
                start += token.length() - parts[1].length() - (leading ? 1 : 0);
            } else if (buf.length() == 0 && xText == x) {
                // The token does not fit in an empty row, so the row takes as much of it as fits.
                String head = headThatFits(textLine, token);
                if (head.length() == token.length()
                        && start + token.length() == tokens.get(tokenIndex).length()) {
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
                    buf.append(text);
                    runLength += width(textLine, text);
                    tokenIndex++;
                    start = 0;
                    leadingSpace = spaceToNext;
                    continue;
                }
                buf.append(head);
                start += head.length();
            }
            if (leading && buf.length() == 0) {
                // The word starts the next row without the space before it,
                // which this row then ends with.
                rowEndSpace = true;
            }
            addToRow(paragraph, textLine, buf.toString(), false);
            drawRow(page, false);
            buf.setLength(0);
            runLength = 0f;
            xText = x;
            rowOpen = false;
            spaceAfterRow(textLine);
        }
        addToRow(paragraph, textLine, buf.toString(), true);
        xText += textLine.widthOf(buf.toString());
        return true;
    }

    // Returns the rest of the token from the start, or as much of its start as
    // is wider than the width available, at least 256 characters and up to twice
    // as many as a row needs: a row is drawn from the start of the rest, and a
    // start that does not fit is broken as the whole rest would be. It ends
    // between characters, as headThatFits cuts them, never inside a letter
    // with its marks: a letter with more marks than the window was cut.
    private static String window(TextLine textLine, String token, int start, float available) {
        for (int size = 256; ; size *= 2) {
            int end = start + size;
            if (end < token.length() && Character.isLowSurrogate(token.charAt(end))) {
                end++;
            }
            while (end < token.length() && TextBlock.isLeadingVowel(token.codePointBefore(end))) {
                end += Character.charCount(token.codePointAt(end));
            }
            while (end < token.length() && TextBlock.staysWithPrevious(token.codePointAt(end))) {
                end += Character.charCount(token.codePointAt(end));
            }
            if (end >= token.length()) {
                return (start == 0) ? token : token.substring(start);
            }
            String head = token.substring(start, end);
            if (width(textLine, head) > available) {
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
    private float joinedWidth(Paragraph paragraph, int index, float before, float available) {
        float width = 0f;
        // The caller knows the first one is joined: the test looks through
        // the text of the text line, and a word broken into rows comes here
        // for each
        for (int i = index + 1; i < paragraph.lines.size() && (i == index + 1 || paragraph.joinsPrevious(i)); i++) {
            TextLine textLine = paragraph.lines.get(i);
            String[] words = Util.splitOnWhitespace(textLine.text);
            width += width(textLine, words[0]);
            if (words.length > 1 || before + width > available) {
                break;
            }
        }
        return width;
    }

    // Returns the width of the text when it is no more than the limit, and
    // otherwise a width that is more than the limit: that of as much of the
    // start of the text as shows that it does not fit, measured in runs that
    // double in length. A word wider than the frame is then measured a row's
    // worth at a time and not whole for every row it is broken into, which
    // made the time grow with the square of the word: 75 seconds for 100,000
    // characters.
    private static float widthWithin(TextLine textLine, String text, float limit) {
        int end = 0;
        int characters = 0;
        for (int count = 64; ; count *= 2) {
            while (characters < count && end < text.length()) {
                end += Character.charCount(text.codePointAt(end));
                characters++;
            }
            float width = width(textLine, text.substring(0, end));
            if (end == text.length() || width > limit) {
                return width;
            }
        }
    }

    // Returns the longest start of the token that fits in the width of the frame,
    // and at least its first character. The token is cut between its characters
    // as TextBlock cuts a word, never before a combining mark or a Thai vowel
    // that stays with the letter before it (review of 11 October 2026, #14).
    String headThatFits(TextLine textLine, String token) {
        int end = TextBlock.nextCharacterBreak(token, 0);
        while (end < token.length()) {
            int next = TextBlock.nextCharacterBreak(token, end);
            if (textLine.widthOf(token.substring(0, next)) > w) {
                break;
            }
            end = next;
        }
        return token.substring(0, end);
    }

    // Returns true when the text line, which goes on the open row, is larger
    // than the row was placed for, and lowerRow would then move the row past the
    // height of the frame, where nothing would hold it back. The text line stays
    // for the next frame. The first row of a frame always fits, as openRow says.
    private boolean risesOutOfFrame(TextLine textLine) {
        if (h <= 0f || firstRow || !rowOpen || textLine.fontSize <= rowLine.fontSize) {
            return false;
        }
        float rise = textLine.font.getAscent(textLine.fontSize) - rowLine.font.getAscent(rowLine.fontSize);
        return onGrid(yText + rise) + textLine.font.getDescent(textLine.fontSize) > y + h;
    }

    // Adds the string to the row, at the current text position.
    private void addToRow(Paragraph paragraph, TextLine textLine, String str, boolean endsTextLine) {
        boolean first = row.isEmpty() && lineIndex == 0 && xText == paragraph.xText
                && yText == paragraph.yText;
        row.add(new RowPart(textLine, str, xText, paragraph, first, endsTextLine));
    }

    // Draws the parts of the row, with every setting of their text lines, including
    // the vertical offset and the link, as TextColumn does. A paragraph aligned to
    // the right or to the center moves the row, and a justified one widens the
    // spaces of every row but its last.
    // Makes the text that is drawn next belong to the structure element of the
    // paragraph. A paragraph is one element, however many rows and words it is
    // drawn in.
    private StructElement savedParent;
    private StructElement savedMcidParent;

    private void beginParagraphElement(Page page, Paragraph paragraph, float x, float y)
            throws Exception {
        if (page == null || paragraph == null) {
            return;
        }
        if (paragraph != elementParagraph) {
            elementParagraph = paragraph;
            closeItem(page);
            // A paragraph that an earlier frame began goes on here: its label
            // was drawn where it began, and its heading noted there.
            boolean continued = (paragraph == continuedParagraph);
            if (paragraph.listLabel != null) {
                // The label of the item is drawn where the item begins, so
                // that a reader reads it before the text of the item.
                if (!inList) {
                    page.beginStructElement(StructElem.L);
                    inList = true;
                }
                page.beginStructElement(StructElem.LI);
                if (!continued) {
                    paragraph.listLabel.setStructureType(StructElem.LBL);
                    paragraph.listLabel.setLocation(x - paragraph.listLabelIndent, y);
                    draw(paragraph.listLabel, null, page);
                }
                page.beginStructElement(StructElem.LBODY);
                inItem = true;
            } else {
                closeList(page);
            }
            element = page.addStructElement(page.structParent, paragraph.structureType, null);
            if (element != null && !paragraph.lines.isEmpty() && !continued) {
                page.noteHeading(paragraph.structureType, paragraph.text(), x, y - paragraph.lines.get(0).fontSize);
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

    private void endParagraphElement(Page page) {
        if (page == null || element == null) {
            return;
        }
        page.structParent = savedParent;
        page.mcidParent = savedMcidParent;
    }

    // Ends the item of the list that is open, if there is one.
    private void closeItem(Page page) {
        if (inItem) {
            page.endStructElement();    // The LBody
            page.endStructElement();    // The LI
            inItem = false;
        }
    }

    // Ends the list that is open, if there is one.
    private void closeList(Page page) {
        if (page == null) {
            return;
        }
        closeItem(page);
        if (inList) {
            page.endStructElement();    // The L
            inList = false;
        }
    }

    // Sets the baseline of the next row in the paragraph: below the row drawn
    // last by its tallest text, as a row is as tall as its tallest text, or by
    // the text line when the row had no text. When the tallest text is larger
    // than the paragraph's main text, only the part of its advance under the
    // baseline counts, and then the main text's ascent: a large word makes
    // its own row taller, not the rows after it.
    private void spaceAfterRow(TextLine textLine) {
        TextLine taller = tallerThanBase();
        if (taller != null) {
            // Never less than the main text's own: a word a little taller
            // in a font of less descent does not bring the next row closer
            float below = Math.max(
                    lineAdvance(taller) - taller.font.getAscent(taller.fontSize),
                    lineAdvance(baseLine) - baseLine.font.getAscent(baseLine.fontSize));
            nextBaseline = yText + (below + baseLine.font.getAscent(baseLine.fontSize));
            spacingLine = baseLine;
            return;
        }
        TextLine tallest = (rowTallest != null) ? rowTallest : textLine;
        nextBaseline = yText + lineAdvance(tallest);
        spacingLine = tallest;
    }

    // The row's tallest text line when its ascent is above that of the
    // paragraph's main text, or null.
    private TextLine tallerThanBase() {
        if (rowTallest == null || baseLine == null || !baseOf.lines.contains(rowTallest)) {
            return null;
        }
        return rowTallest.font.getAscent(rowTallest.fontSize) > baseLine.font.getAscent(baseLine.fontSize)
                ? rowTallest : null;
    }

    // The paragraph's text line of the most characters, the first of them.
    private static TextLine mainText(Paragraph paragraph) {
        TextLine best = null;
        int most = 0;
        for (TextLine line : paragraph.lines) {
            int n = line.text.codePointCount(0, line.text.length());
            if (best == null || n > most) {
                best = line;
                most = n;
            }
        }
        return best;
    }

    // How far the baseline of the next row is below the text line's: its height
    // and its font's line gap.
    private float lineAdvance(TextLine textLine) {
        return (textLine.getHeight() + textLine.font.getLineGap(textLine.fontSize)) * lineSpacing;
    }

    // Moves the row down so that its tallest text is below the row before it,
    // or the top of the frame: the row was placed for its first text line, and
    // a larger word after that one rose out of it. Fonts of one size stay on
    // the baseline they have, or the rows of a paragraph with a word in another
    // font would not be evenly apart.
    private void lowerRow() {
        float ascent = rowLine.font.getAscent(rowLine.fontSize);
        float rise = 0f;
        for (RowPart part : row) {
            if (!part.text.isEmpty() && part.textLine.fontSize > rowLine.fontSize) {
                rise = Math.max(rise, part.textLine.font.getAscent(part.textLine.fontSize) - ascent);
            }
        }
        if (rise == 0f) {
            return;
        }
        // Lowered to the next line of the grid that leaves it room
        rise = onGrid(yText + rise) - yText;
        yText += rise;
        for (RowPart part : row) {
            if (part.startsParagraph) {
                part.paragraph.yText += rise;
            }
            if (part.endsTextLine) {
                part.paragraph.y2 = yText + part.textLine.font.getDescent(part.textLine.fontSize);
            }
        }
    }

    private void drawRow(Page page, boolean lastRowOfParagraph) throws Exception {
        joinReserved = false;
        leadingSpace = false;
        boolean endSpace = rowEndSpace;
        rowEndSpace = false;
        if (row.isEmpty()) {
            return;
        }
        lowerRow();
        rowTallest = null;
        for (RowPart part : row) {
            if (!part.text.isEmpty() && (rowTallest == null
                    || lineAdvance(part.textLine) > lineAdvance(rowTallest))) {
                rowTallest = part.textLine;
            }
        }
        for (RowPart part : row) {
            if (!part.text.isEmpty()) {
                rowBottom = Math.max(rowBottom, yText + part.textLine.font.getDescent(part.textLine.fontSize));
            }
        }
        Paragraph paragraph = row.get(0).paragraph;
        Alignment alignment = paragraph.explicitAlignment ? paragraph.alignment : Alignment.LEFT;
        RowPart last = row.get(row.size() - 1);
        float rowWidth = last.x + width(last.textLine, trimTrailingSpaces(last.text)) - x;

        if (alignment == Alignment.JUSTIFY && !lastRowOfParagraph) {
            drawJustifiedRow(page, endSpace);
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
            shift = Math.max(0f, shift);
            RowPart lastWithText = lastWithText();
            for (RowPart part : row) {
                beginParagraphElement(page, part.paragraph, part.x + shift, yText);
                if (endSpace && part == lastWithText && !part.text.endsWith(Single.space)) {
                    // The space of the word break, drawn after the last word of
                    // the row, and left out of its underline
                    TextLine withSpace = part.textLine.copyWithText(part.text + Single.space);
                    withSpace.isLastToken = true;
                    draw(withSpace.setLocation(part.x + shift, yText), part.textLine, page);
                } else if (lastRowOfParagraph && part == lastWithText && part.text.endsWith(Single.space)) {
                    // The last word of the paragraph, with the space that every
                    // word has after it, left out of its underline too: a link
                    // that ended a paragraph was underlined one space too far
                    // (14 October 2026)
                    TextLine withSpace = part.textLine.copyWithText(part.text);
                    withSpace.isLastToken = true;
                    draw(withSpace.setLocation(part.x + shift, yText), part.textLine, page);
                } else {
                    draw(part.textLine.copyWithText(part.text).setLocation(part.x + shift, yText), part.textLine, page);
                }
                endParagraphElement(page);
                if (part.startsParagraph) {
                    part.paragraph.xText += shift;
                }
                if (part.endsTextLine) {
                    part.paragraph.x2 = part.x + width(part.textLine, part.text) + shift;
                }
            }
        }
        row.clear();
    }

    // Draws the words of the row one by one, with the width left in the row shared
    // out among the spaces between them. The width of the row is measured as its
    // words are placed, a word and a space at a time: measured whole, it has the
    // kerning between a space and the letters beside it, which the words placed
    // one by one do not, and a row in a font that kerns them ran past the right
    // edge (the review of 28 October 2026).
    private void drawJustifiedRow(Page page, boolean endSpace) throws Exception {
        int spaces = 0;
        for (int i = 0; i < row.size(); i++) {
            String text = row.get(i).text;
            for (int j = 0; j < text.length(); j++) {
                if (text.charAt(j) == ' ' && hasWordAfter(i, j + 1)) {
                    spaces++;
                }
            }
        }
        float dx = (spaces > 0) ? ((x + w) - placeWords(page, 0f, endSpace, false)) / spaces : 0f;
        placeWords(page, dx, endSpace, true);
    }

    // Places the words of the row from the left edge of the frame, dx further
    // apart at each space with a word after it, and draws them when draw is
    // true. Returns where the last word ends.
    private float placeWords(Page page, float dx, boolean endSpace, boolean draw) throws Exception {
        float xWord = x;
        float wordEnd = x;
        for (int i = 0; i < row.size(); i++) {
            RowPart part = row.get(i);
            String text = part.text;
            int start = 0;
            while (start < text.length()) {
                int end = text.indexOf(' ', start);
                if (end == -1) {
                    end = text.length();
                }
                if (end > start && !draw) {
                    xWord += width(part.textLine, text.substring(start, end));
                    wordEnd = xWord;
                } else if (end > start) {
                    String word = text.substring(start, end);
                    beginParagraphElement(page, part.paragraph, xWord, yText);
                    // The space after the word may be the first character of
                    // the next part, where Paragraph.spaceMovesToNext put it,
                    // or have gone with the word to the next row.
                    String next = (end < text.length()) ? null : textAfter(i);
                    boolean spaceAfter = end < text.length()
                            || (next != null ? next.startsWith(Single.space) : endSpace);
                    if (spaceAfter) {
                        // The word with the space after it, so that a screen
                        // reader and a text extractor see the word break; the
                        // stretch of the row places the next word, so nothing
                        // moves, and the underline stops at the word, as the
                        // last token of a line in a TextColumn does.
                        TextLine withSpace = part.textLine.copyWithText(word + Single.space);
                        withSpace.isLastToken = true;
                        draw(withSpace.setLocation(xWord, yText), part.textLine, page);
                    } else {
                        draw(part.textLine.copyWithText(word).setLocation(xWord, yText), part.textLine, page);
                    }
                    endParagraphElement(page);
                    xWord += width(part.textLine, word);
                    wordEnd = xWord;
                }
                if (end < text.length()) {
                    xWord += width(part.textLine, Single.space);
                    if (hasWordAfter(i, end + 1)) {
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
    private RowPart lastWithText() {
        for (int i = row.size() - 1; i >= 0; i--) {
            if (!row.get(i).text.isEmpty()) {
                return row.get(i);
            }
        }
        return null;
    }

    // Returns the text of the first part after this one in the row that has
    // text, or null when there is none.
    private String textAfter(int partIndex) {
        for (int i = partIndex + 1; i < row.size(); i++) {
            if (!row.get(i).text.isEmpty()) {
                return row.get(i).text;
            }
        }
        return null;
    }

    // Returns true when a word follows this position of the row.
    private boolean hasWordAfter(int partIndex, int charIndex) {
        for (int i = partIndex; i < row.size(); i++) {
            String text = row.get(i).text;
            for (int j = (i == partIndex) ? charIndex : 0; j < text.length(); j++) {
                if (text.charAt(j) != ' ') {
                    return true;
                }
            }
        }
        return false;
    }

    private static String trimTrailingSpaces(String text) {
        int end = text.length();
        while (end > 0 && text.charAt(end - 1) == ' ') {
            end--;
        }
        return text.substring(0, end);
    }

    // The width of the text in the text line's style: of its glyphs, for text
    // such as Hindi, as the TextLine draws it
    private static float width(TextLine textLine, String text) {
        return textLine.widthOf(text);
    }

    // Splits the text of the text line into words, or, for CJK text, which has no
    // spaces between its words, into runs of characters that fit in the width.
    // Splits the text of code into words at the last space of each run, which
    // the frame draws after a word, as it does the space between two words. The
    // other spaces of the run stay with the word before them, or the word after
    // them at the start of the text: `a  b` is "a " and "b".
    static List<String> splitKeepingSpaces(String text) {
        List<String> list = new ArrayList<String>();
        int start = 0;
        for (int i = 0; i < text.length(); i++) {
            if (text.charAt(i) == ' ' && i > start && (i + 1 == text.length() || text.charAt(i + 1) != ' ')) {
                list.add(text.substring(start, i));
                start = i + 1;
            }
        }
        if (start < text.length()) {
            list.add(text.substring(start));
        }
        return list;
    }

    private List<String> tokenize(TextLine textLine) {
        List<String> list = new ArrayList<String>();
        if (!Util.isCJK(textLine.text)) {
            if (textLine.keepSpaces && textLine.text.contains("  ")) {
                return splitKeepingSpaces(textLine.text);
            }
            list.addAll(Arrays.asList(Util.splitOnWhitespace(textLine.text)));
            return list;
        }
        StringBuilder buf = new StringBuilder();
        String text = textLine.text;
        int i = 0;
        while (i < text.length()) {
            int ch = text.codePointAt(i);
            i += Character.charCount(ch);
            String str = new String(Character.toChars(ch));
            if (textLine.font.stringWidth(textLine.fallbackFont, textLine.fontSize, buf.toString() + str) <= w) {
                buf.appendCodePoint(ch);
            } else {
                String full = buf.toString();
                int end = Util.cjkLineEnd(full, ch);
                if (end > 0) {
                    list.add(full.substring(0, end));
                }
                buf.setLength(0);
                buf.append(full, end, full.length());
                buf.appendCodePoint(ch);
            }
        }
        if (buf.length() > 0) {
            list.add(buf.toString());
        }
        return list;
    }

    static boolean finite(float value) {
        return !Float.isNaN(value) && !Float.isInfinite(value);
    }
}   // End of TextFrame.java
