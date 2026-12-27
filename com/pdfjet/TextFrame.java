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
    // The space between paragraphs that setParagraphGap sets, in points, and
    // whether it was set: the rows are then off the grid
    private float paragraphGap;
    private boolean hasParagraphGap;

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
     * font's own: 1 as the font has it, 1.5 half again as much. The empty
     * line between paragraphs is one line of the same spacing, unless
     * setParagraphGap sets the gap.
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

    /**
     * Sets the space between paragraphs: from the bottom of the text of a
     * paragraph to the top of the text of the next, so paragraphs never
     * overlap. The rows are then off the grid: a row of larger text goes
     * lower by as much as it needs, not by whole lines, and the lines of
     * frames side by side may not line up. Without it, one empty line of the
     * grid separates the paragraphs.
     *
     * @param paragraphGap the gap in points, 0 or more; a negative gap or NaN
     *     is taken as 0.
     * @return this TextFrame.
     */
    public TextFrame setParagraphGap(float paragraphGap) {
        this.paragraphGap = paragraphGap > 0f ? paragraphGap : 0f;
        this.hasParagraphGap = true;
        return this;
    }

    /**
     * Sets whether the paragraphs are laid out as a word processor does, the
     * rows after the first on the grid, so the lines of frames side by side
     * line up:
     * <ul>
     * <li>A paragraph goes on the next line, as a wrapped line does, and an
     * empty paragraph is the empty line.</li>
     * <li>The first row hangs just under the top of the frame, as low as its
     * tallest text needs, off the grid; the next is on the first line of the
     * grid with room under it.</li>
     * <li>A heading (structure type H1 to H6) has one empty line above it,
     * none at the top of the frame, after an empty paragraph, or when it is
     * all smaller than the frame's main text; and it goes on in the next
     * frame with the first line of its text, never last in a frame.</li>
     * <li>Larger text lowers its row only for what it needs past the room its
     * line has spare: what the line spacing adds, and 0.15 of the size of the
     * grid's text, of the room fonts keep for accents. Smaller text under
     * larger leaves it the room it does not need.</li>
     * <li>A word longer than a row fills each row, also when it is of text
     * lines joined with no space between (another language or style).</li>
     * <li>A list's item is its indent (Paragraph.setListLabel) in from the
     * left of the frame, every row of it, its label at the left of the frame
     * and not outside it; at most half the width. The list is tagged as
     * numbered (/ListNumbering) when its labels start with a digit; a
     * bulleted and a numbered one in a row are two lists, and so is a
     * numbered one from "1." after another.</li>
     * </ul>
     * With setParagraphGap, whose rows are off the grid, only the headings
     * kept with their text, the long words and the lists are so.
     *
     * @param wordProcessorLayout true for the layout of a word processor;
     *     false unless set.
     * @return this TextFrame.
     */
    public TextFrame setWordProcessorLayout(boolean wordProcessorLayout) {
        this.wordProcessor = wordProcessorLayout;
        return this;
    }

    /**
     * Sets how far under the top of the frame the baseline of a first row that
     * hangs (setWordProcessorLayout) is at least, lower than its text needs,
     * and the grid of the rows after it as much lower, so that the rows of
     * frames side by side are level from the first: each frame given the most
     * that getFirstRowAscent tells of them.
     *
     * @param ascent the distance in points; 0, or NaN, for as low as the text
     *     of the row needs.
     * @return this TextFrame.
     */
    public TextFrame setFirstRowAscent(float ascent) {
        this.firstRowAscent = ascent > 0f ? ascent : 0f;
        return this;
    }

    /**
     * Returns how far under the top of the frame the baseline of the first row
     * had to be for its own text, whatever setFirstRowAscent says, when the
     * frame was last drawn, measured or skipped.
     *
     * @return the distance in points; 0 when the frame had no row, or one that
     *     does not hang.
     */
    public float getFirstRowAscent() {
        return firstRowNeeds;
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

    // setWordProcessorLayout: the paragraphs laid out as in a word processor
    private boolean wordProcessor = false;
    // setFirstRowAscent: how far under the frame's top the baseline of a first
    // row that hangs is at least; and how far the last one drawn needed to be
    // for its own text
    private float firstRowAscent = 0f;
    private float firstRowNeeds = 0f;
    // Whether the token is the rest of a word longer than a row, of text lines
    // joined with no space between, begun on a row before
    private boolean inLongWord = false;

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
    private boolean gridInHeading = false;  // Whether it is a heading's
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
    // True while the open row is the first of the frame, just under its top.
    private boolean rowHangs;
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
    private float rowBelow;             // The extra below the row before the open one
    private float belowExtra;           // The extra below the row drawn last
    private int rowEmpty;               // The empty lines of the grid above the open row
    // With setParagraphGap, how far the rows are below their lines of the
    // grid, in points: of the rows from here on, and of the open row
    private float shift;
    private float rowShift;
    private float rowAbove;             // The extra above of the text lines on the open row
    private float rowDescent;           // The deepest descent of the text lines on the open row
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
    // The index of the paragraph that has text drawn, and so its label, by this
    // drawOn or one before (setWordProcessorLayout): a first row of spaces
    // only, justified, draws nothing, and the label goes with the next
    private int begunParagraph = -1;
    // Whether a list, and an item of it, are open: a run of paragraphs that
    // have a label is one list.
    private boolean inList;
    // Whether the open list is a numbered one (setWordProcessorLayout)
    private boolean listNumbered;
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
     * the one before, and one empty line separates the paragraphs. A line in a
     * larger size, a heading, takes up to half of the empty line above it and
     * below it, and as many whole lines more as it needs. So the lines of
     * frames side by side line up, as the columns of a page. setParagraphGap
     * sets a gap of its own between the paragraphs, off the grid.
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

    // Returns the text line of the grid, found the first time: the frame's
    // main text, whose ascent below the top of the frame is the baseline of
    // the grid's first line, and whose line advance the distance between its
    // lines.
    private TextLine grid() {
        if (!gridFound) {
            gridLine = gridText(paragraphs);
            gridFound = true;
            for (Paragraph paragraph : paragraphs) {
                if (TextFlow.isHeading(paragraph) && paragraph.lines.contains(gridLine)) {
                    gridInHeading = true;
                }
            }
        }
        return gridLine;
    }

    // Returns the baseline of the line of the grid at the index. Found from
    // the index each time, and not by adding a line to the baseline before,
    // so that the baselines of a long text do not drift.
    private float baselineAt(int index) {
        float origin = y + gridAscent();
        return origin + (float) index * lineAdvance(grid());
    }

    // Returns how far under the frame's top the first line of the grid is: the
    // ascent of the grid's text, or lower (setFirstRowAscent).
    private float gridAscent() {
        TextLine line = grid();
        float ascent = line.font.getAscent(line.fontSize);
        return (wordProcessor && !hasParagraphGap) ? Math.max(ascent, firstRowAscent) : ascent;
    }

    // The line of the grid of the open row, and how far below it the row
    // goes, for text on it that rises the extra above the grid's text. On the
    // grid, the empty lines above the row take up to half of each of them of
    // the extra of the row before and of this row, and whole lines more the
    // rest; with setParagraphGap, the row goes lower by the extra.
    private int placeIndex;
    private float placeShift;

    private void placeFor(float above) {
        float extra = rowBelow + above;
        if (hasParagraphGap) {
            placeIndex = rowBase;
            placeShift = rowShift + extra;
            return;
        }
        if (rowHangs) {
            TextLine g = grid();
            float lowered = gridAscent() - g.font.getAscent(g.fontSize);
            placeIndex = rowBase;
            placeShift = rowShift + Math.max(0f, extra - lowered);
            return;
        }
        float room = (float) rowEmpty * lineAdvance(grid()) / 2f;
        placeIndex = rowBase + linesFor(extra - room);
        placeShift = rowShift;
    }

    // Returns how many lines of the grid the extra height takes: none for
    // none, and a whole line for a part of one. An extra within a thousandth
    // of a line of whole lines takes those lines. With setWordProcessorLayout,
    // the room a line has spare is taken first.
    private int linesFor(float extra) {
        TextLine g = grid();
        float step = lineAdvance(g);
        if (wordProcessor) {
            float spare = Math.max(0f, step - g.getHeight());
            extra -= spare + 0.15f * g.fontSize;
        }
        if (!(extra > 0f) || !(step > 0f)) {
            return 0;
        }
        return (int) Math.ceil(extra / step - 0.001f);
    }

    // Returns how far the text line rises above the ascent of the grid's text,
    // when it is larger than that text: what it needs above its row besides a
    // line of the grid. Text of the grid's size or smaller, inline code or a
    // word in another font, never moves a row. With setParagraphGap, whose
    // rows are off the grid, it is the difference of the two ascents for any
    // text, less than 0 for text that rises less: the gap is from the text
    // itself, in any font and size, not from the grid's. With
    // setWordProcessorLayout, it is less than 0 for smaller text, what that
    // rises less, which the larger text of the row before may take.
    private float extraAbove(TextLine textLine) {
        TextLine g = grid();
        float extra = textLine.font.getAscent(textLine.fontSize) - g.font.getAscent(g.fontSize);
        if (hasParagraphGap) {
            return extra;
        }
        if (wordProcessor && textLine.fontSize < g.fontSize) {
            return Math.min(0f, extra);
        }
        if (textLine.fontSize <= g.fontSize) {
            return 0f;
        }
        return Math.max(0f, extra);
    }

    // Returns how far the text line reaches below the descent of the grid's
    // text, when it is larger than that text; with setParagraphGap, the
    // difference of the two descents for any text, as extraAbove.
    private float extraBelow(TextLine textLine) {
        TextLine g = grid();
        if (hasParagraphGap) {
            return textLine.font.getDescent(textLine.fontSize) - g.font.getDescent(g.fontSize);
        }
        if (textLine.fontSize <= g.fontSize) {
            return 0f;
        }
        return Math.max(0f, textLine.font.getDescent(textLine.fontSize) - g.font.getDescent(g.fontSize));
    }

    // Returns the frame's main text: the first of its text lines in the font and
    // the size that most of its characters are in, or null for a frame of no
    // text. The characters of smaller text in a paragraph, inline code at 0.9
    // of the size, count for the text around it: for the text of the next
    // larger size in the paragraph, when they are at least 0.8 of that size. A
    // paragraph of mostly code then has the grid of its text, and the rows of
    // that text, taller than the code's, one line apart.
    private static TextLine gridText(List<Paragraph> paragraphs) {
        List<TextLine> first = new ArrayList<TextLine>();
        List<Integer> counts = new ArrayList<Integer>();
        List<TextLine> styles = new ArrayList<TextLine>();  // Those of the paragraph, in the order they come
        List<Integer> counted = new ArrayList<Integer>();   // The characters of each in the paragraph
        for (Paragraph paragraph : paragraphs) {
            styles.clear();
            counted.clear();
            for (TextLine line : paragraph.lines) {
                if (indexOfStyle(first, line) == first.size()) {
                    first.add(line);
                    counts.add(0);
                }
                int i = indexOfStyle(styles, line);
                if (i == styles.size()) {
                    styles.add(line);
                    counted.add(0);
                }
                counted.set(i, counted.get(i) + line.text.codePointCount(0, line.text.length()));
            }
            for (int i = 0; i < styles.size(); i++) {
                TextLine key = styles.get(i);
                TextLine target = key;
                for (TextLine other : styles) {
                    if (other.fontSize > key.fontSize && other.fontSize * 0.8f <= key.fontSize
                            && (target == key || other.fontSize < target.fontSize)) {
                        target = other;
                    }
                }
                int t = indexOfStyle(first, target);
                counts.set(t, counts.get(t) + counted.get(i));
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

    // Returns the index of the first text line of the list in the font and the
    // size of the text line, or the size of the list when it has none.
    private static int indexOfStyle(List<TextLine> lines, TextLine line) {
        int i = 0;
        while (i < lines.size() && (lines.get(i).font != line.font || lines.get(i).fontSize != line.fontSize)) {
            i++;
        }
        return i;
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
        int startBegun = begunParagraph;
        boolean startInLongWord = inLongWord;

        elementParagraph = null;
        element = null;
        continuedParagraph = null;
        if (continued) {
            continuedParagraph = paragraphs.get(startParagraph);
        }
        float frameX = x;
        float frameW = w;
        float bottom;
        try {
            bottom = drawParagraphs(page);
        } finally {
            // Back from the last paragraph's, a list's item (inset)
            x = frameX;
            w = frameW;
        }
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
            begunParagraph = startBegun;
            inLongWord = startInLongWord;
        }
        return new float[] {x + w, bottom};
    }

    // Returns how far in from the left of the frame of the width the rows of
    // the paragraph are: a list's item's, with setWordProcessorLayout.
    private float inset(Paragraph paragraph, float width) {
        if (!wordProcessor || paragraph.listLabel == null || !(paragraph.listLabelIndent > 0f)) {
            return 0f;
        }
        return Math.max(0f, Math.min(paragraph.listLabelIndent, width / 2f));
    }

    // Whether the paragraph is an item of a numbered list: its label starts
    // with a digit
    private static boolean isNumbered(Paragraph paragraph) {
        String label = paragraph.listLabel.text;
        return !label.isEmpty() && label.charAt(0) >= '0' && label.charAt(0) <= '9';
    }

    // A paragraph with no text but white space, as an empty line is (a word
    // processor's may hold a no-break space, to keep its line's height)
    private static boolean isEmptyParagraph(Paragraph paragraph) {
        for (TextLine line : paragraph.lines) {
            for (int i = 0; i < line.text.length(); i++) {
                char ch = line.text.charAt(i);
                if (!Character.isSpaceChar(ch) && !(ch >= '\t' && ch <= '\r') && ch != '\u0085') {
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
    private boolean isSmallerHeading(Paragraph heading) {
        TextLine g = grid();
        for (TextLine line : heading.lines) {
            if (line.fontSize >= g.fontSize) {
                return false;
            }
        }
        return !gridInHeading;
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
        rowHangs = false;
        firstRowNeeds = 0f;
        rowIndex = 0;
        nextIndex = 0;
        belowExtra = 0f;
        shift = 0f;
        joinReserved = false;
        leadingSpace = false;
        rowEndSpace = false;
        row.clear();
        rowBottom = y;
        float bottom = y;
        float frameX = x;
        float frameW = w;
        while (paragraphIndex < paragraphs.size()) {
            Paragraph paragraph = paragraphs.get(paragraphIndex);
            float inset = inset(paragraph, frameW);
            x = frameX + inset;
            w = frameW - inset;
            xText = x;
            while (lineIndex < paragraph.lines.size()) {
                TextLine textLine = paragraph.lines.get(lineIndex);
                if (!rowOpen && !openRow(textLine)) {
                    drawRow(page, false);
                    return Math.max(bottom, rowBottom);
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
                    // An empty row, a line of the grid, for each more break
                    nextIndex = rowIndex + textLine.lineBreaks;
                }
            }
            drawRow(page, true);
            xText = x;
            rowOpen = false;
            if (!paragraph.lines.isEmpty()) {
                // The next paragraph after an empty line of the grid, on the
                // next line without it, or after the gap: from the bottom of
                // the grid's text to its top
                nextIndex = rowIndex + (wordProcessor ? 1 : 2);
                // A heading after an empty line of its own, unless the
                // paragraph before is empty, an empty line already
                if (wordProcessor && paragraphIndex + 1 < paragraphs.size()
                        && TextFlow.isHeading(paragraphs.get(paragraphIndex + 1)) && !isEmptyParagraph(paragraph)
                        && !isSmallerHeading(paragraphs.get(paragraphIndex + 1))) {
                    nextIndex++;
                }
                if (hasParagraphGap) {
                    TextLine g = grid();
                    nextIndex = rowIndex + 1;
                    shift += g.font.getDescent(g.fontSize) + paragraphGap + g.font.getAscent(g.fontSize)
                            - lineAdvance(g);
                }
            }
            paragraphIndex++;
            lineIndex = 0;
        }
        return Math.max(bottom, rowBottom);
    }

    // Starts a row of text for the text line, on the next line of the grid, or
    // lower for a text line larger than the grid's text, or at the top of the
    // frame. Returns false when the row does not fit in the height of the
    // frame. The first row of a frame always fits, so the text keeps flowing.
    private boolean openRow(TextLine textLine) {
        boolean first = !rowPlaced;
        rowHangs = first && wordProcessor && !hasParagraphGap;
        rowBase = first ? 0 : nextIndex;
        rowBelow = first ? 0f : belowExtra;
        rowShift = first ? 0f : shift;
        rowEmpty = first ? 0 : nextIndex - rowIndex - 1;
        if (!first && !fits(extraAbove(textLine), textLine.font.getDescent(textLine.fontSize))) {
            return false;
        }
        // A heading kept with the first line of the text it heads: one that
        // would be the last of the frame goes on in the next with it
        if (!first && wordProcessor && lineIndex == 0 && tokens == null && !fitsWithNext(extraAbove(textLine))) {
            return false;
        }
        rowAbove = extraAbove(textLine);
        rowDescent = textLine.font.getDescent(textLine.fontSize);
        placeFor(0f);
        rowIndex = placeIndex;
        xText = x;
        yText = baselineAt(placeIndex) + placeShift;
        rowOpen = true;
        firstRow = first;
        rowPlaced = true;
        return true;
    }

    // Whether the heading of the paragraph, on the row about to open, and the
    // first line of the paragraph after it, as on the next row, both fit in the
    // frame; true for any other paragraph, and for a heading with no text
    // after it.
    private boolean fitsWithNext(float above) {
        if (h <= 0f || paragraphIndex + 1 >= paragraphs.size()) {
            return true;
        }
        Paragraph heading = paragraphs.get(paragraphIndex);
        Paragraph next = paragraphs.get(paragraphIndex + 1);
        if (!TextFlow.isHeading(heading) || isEmptyParagraph(next)) {
            return true;
        }
        TextLine nextLine = next.lines.get(0);
        placeFor(above);
        float extra = extraBelow(heading.lines.get(0)) + extraAbove(nextLine);
        int nextRow = placeIndex + 1 + linesFor(extra);
        float bottom = baselineAt(nextRow) + placeShift + nextLine.font.getDescent(nextLine.fontSize);
        return bottom <= y + h;
    }

    // Whether the open row, or the row about to open, fits in the height of the
    // frame with text that rises the extra above the grid's text and reaches
    // the descent below its baseline, and the text it has: the line of the
    // grid it goes on for them, and the bottom of its deepest text.
    private boolean fits(float above, float descent) {
        if (h <= 0f) {
            return true;
        }
        if (rowOpen) {
            above = Math.max(above, rowAbove);
            descent = Math.max(descent, rowDescent);
        }
        placeFor(above);
        return baselineAt(placeIndex) + placeShift + descent <= y + h;
    }

    // Draws the tokens of the text line that are left, wrapping them at the width
    // of the frame. Returns false when a row does not fit in the height of the
    // frame; the tokens that are left stay for the next frame.
    private boolean drawTokens(Page page, Paragraph paragraph, TextLine textLine) throws Exception {
        // A text line of no words, of spaces only, draws nothing and does not
        // move the row
        boolean words = tokenIndex < tokens.size();
        if (words && rowOpen && !firstRow
                && !fits(extraAbove(textLine), textLine.font.getDescent(textLine.fontSize))) {
            // The text line would lower the open row past the bottom of the
            // frame, so it stays for the next one
            return false;
        }
        if (words && rowOpen) {
            rowAbove = Math.max(rowAbove, extraAbove(textLine));
            rowDescent = Math.max(rowDescent, textLine.font.getDescent(textLine.fontSize));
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
            // A word no row holds, of text lines joined: each piece where
            // there is room, the next on after it, the row's end broken
            // between characters (setWordProcessorLayout); and the rest of
            // such a word begun on a row before, its last piece too
            boolean neverFits = wordProcessor && !leading && !reserved
                    && (inLongWord || (joinsNext && longerThanRow(paragraph, textLine, token)));
            inLongWord = neverFits;
            if (neverFits) {
                if (runLength + tokenWidth <= available) {
                    String text = withSpace ? token + Single.space : token;
                    buf.append(text);
                    runLength += width(textLine, text);
                    tokenIndex++;
                    start = 0;
                    inLongWord = joinsNext;
                    leadingSpace = spaceToNext;
                    continue;
                }
                String head = headWithin(textLine, token, available - runLength);
                if (!head.isEmpty() && head.length() < token.length()) {
                    buf.append(head);
                    start += head.length();
                    addToRow(paragraph, textLine, buf.toString(), false);
                    drawRow(page, false);
                    buf.setLength(0);
                    runLength = 0f;
                    xText = x;
                    rowOpen = false;
                    nextIndex = rowIndex + 1;
                    continue;
                }
            }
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
            nextIndex = rowIndex + 1;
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

    // Whether the token, the last of the text line, and the words joined to it
    // are wider than a row of the frame.
    private boolean longerThanRow(Paragraph paragraph, TextLine textLine, String token) {
        float width = widthWithin(textLine, token, w);
        return width + joinedWidth(paragraph, lineIndex, width, w) > w;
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
        return headThatFits(textLine, token, w);
    }

    // The longest start of the token that fits in the width; empty when its
    // first character is wider.
    private static String headWithin(TextLine textLine, String token, float limit) {
        String first = token.substring(0, TextBlock.nextCharacterBreak(token, 0));
        return width(textLine, first) > limit ? "" : headThatFits(textLine, token, limit);
    }

    private static String headThatFits(TextLine textLine, String token, float limit) {
        int end = TextBlock.nextCharacterBreak(token, 0);
        while (end < token.length()) {
            int next = TextBlock.nextCharacterBreak(token, end);
            if (textLine.widthOf(token.substring(0, next)) > limit) {
                break;
            }
            end = next;
        }
        return token.substring(0, end);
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
                boolean numbered = wordProcessor && isNumbered(paragraph);
                // One from 1 right after an item is another list's first
                boolean starts = numbered && !continued && paragraph.listLabel.text.equals("1.");
                if (inList && (listNumbered != numbered || starts)) {
                    closeList(page);
                }
                if (!inList) {
                    page.beginStructElement(StructElem.L,
                            numbered ? "<</O /List /ListNumbering /Decimal>>" : null);
                    inList = true;
                    listNumbered = numbered;
                }
                page.beginStructElement(StructElem.LI);
                boolean labeled = wordProcessor ? begunParagraph == paragraphIndex : continued;
                if (!labeled) {
                    // Of a narrow frame, no farther than its rows are in
                    float indent = paragraph.listLabelIndent;
                    if (wordProcessor && !(indent <= w)) {
                        indent = w;
                    }
                    paragraph.listLabel.setStructureType(StructElem.LBL);
                    paragraph.listLabel.setLocation(x - indent, y);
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

    // Returns the height of the first row of the paragraphs in a frame of the
    // width, from the top of the frame to the bottom of the row: what has to
    // fit for the frame to start, with the lines of the grid its larger text
    // goes down by. 0 when the paragraphs have no text lines.
    static float firstRowHeight(List<Paragraph> paragraphs, float width) throws Exception {
        TextFrame frame = new TextFrame(paragraphs).setWidth(width);
        frame.setLocation(0f, 0f);
        frame.setHeight(0.001f);    // No row after the first fits
        frame.drawOn(null);         // With no page the text is measured and kept
        return frame.getTextBottom();
    }

    // How far the baseline of the next row is below the text line's: its height
    // and its font's line gap.
    private float lineAdvance(TextLine textLine) {
        return (textLine.getHeight() + textLine.font.getLineGap(textLine.fontSize)) * lineSpacing;
    }

    // Puts the row on its line of the grid, once its text is known: lower than
    // the line it opened on by whole lines when its larger text needs them,
    // with the extra of the row before. Sets the coordinates of the paragraphs
    // that start or end a text line in it, and what the next row needs below
    // this one.
    private void placeRow() {
        // The extras of the row's text: of its first text line, then the
        // largest. With setParagraphGap they can be less than 0, and a row of
        // smaller text rises less
        float above = 0f;
        float below = 0f;
        float ascent = 0f;
        int texts = 0;
        for (RowPart part : row) {
            if (!part.text.isEmpty()) {
                TextLine line = part.textLine;
                float a = extraAbove(line);
                float b = extraBelow(line);
                if (texts == 0) {
                    above = a;
                    below = b;
                }
                above = Math.max(above, a);
                below = Math.max(below, b);
                ascent = Math.max(ascent, line.font.getAscent(line.fontSize));
                texts++;
            }
        }
        placeFor(above);
        rowIndex = placeIndex;
        shift = placeShift;
        belowExtra = below;
        yText = baselineAt(placeIndex) + placeShift;
        if (rowHangs) {
            // The rows after the hanging one back on the grid: what it hangs
            // below its line counted as extra below it, which the next row
            // takes whole lines of the grid for
            belowExtra = below + placeShift;
            shift = 0f;
            TextLine g = grid();
            firstRowNeeds = g.font.getAscent(g.fontSize) + Math.max(0f, above);
        }
        for (RowPart part : row) {
            TextLine line = part.textLine;
            if (!part.text.isEmpty()) {
                rowBottom = Math.max(rowBottom, yText + line.font.getDescent(line.fontSize));
            }
            if (part.startsParagraph) {
                // The top of the paragraph is the top of its first row, of the
                // tallest text in it
                part.paragraph.yText = yText;
                part.paragraph.y1 = yText - Math.max(ascent, line.font.getAscent(line.fontSize));
            }
            if (part.endsTextLine) {
                part.paragraph.y2 = yText + line.font.getDescent(line.fontSize);
            }
        }
    }

    private void drawRow(Page page, boolean lastRowOfParagraph) throws Exception {
        joinReserved = false;
        leadingSpace = false;
        boolean endSpace = rowEndSpace;
        rowEndSpace = false;
        if (!rowOpen) {
            return;
        }
        placeRow();
        if (row.isEmpty()) {
            return;
        }
        Paragraph paragraph = row.get(0).paragraph;
        Alignment alignment = paragraph.explicitAlignment ? paragraph.alignment : Alignment.LEFT;
        RowPart last = row.get(row.size() - 1);
        float rowWidth = last.x + width(last.textLine, trimTrailingSpaces(last.text)) - x;

        if (alignment == Alignment.JUSTIFY && !lastRowOfParagraph) {
            boolean begins = hasWordAfter(0, 0);
            drawJustifiedRow(page, endSpace);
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
            begunParagraph = paragraphIndex;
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
        // The spaces at the end are left out, as splitOnWhitespace leaves them
        // out of other text: each token is drawn with a space after it, and the
        // spaces in the last one were drawn as well, two or more of them on a
        // row of their own (the fuzz of 11 December 2026)
        String text = trimEnd(textLine.text);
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
                // The spaces where the row breaks are left out, at the end of
                // the token and at the start of the next: each token is drawn
                // with a space after it, the next row started with the spaces
                // after the first, and a token of spaces only took a row of
                // its own
                String token = trimEnd(full.substring(0, end));
                if (!token.isEmpty()) {
                    list.add(token);
                }
                buf.setLength(0);
                buf.append(trimStart(full.substring(end) + str));
            }
        }
        if (!trimEnd(buf.toString()).isEmpty()) {
            list.add(buf.toString());
        }
        return list;
    }

    // The text without the ASCII whitespace at its end.
    private static String trimEnd(String text) {
        int end = text.length();
        while (end > 0 && Util.isASCIIWhitespace(text.charAt(end - 1))) {
            end--;
        }
        return text.substring(0, end);
    }

    // The text without the ASCII whitespace at its start.
    private static String trimStart(String text) {
        int start = 0;
        while (start < text.length() && Util.isASCIIWhitespace(text.charAt(start))) {
            start++;
        }
        return text.substring(start);
    }

    static boolean finite(float value) {
        return !Float.isNaN(value) && !Float.isInfinite(value);
    }
}   // End of TextFrame.java
