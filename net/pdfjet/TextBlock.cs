/*
 * TextBlock.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Text;

namespace PDFjet.NET {
/// <summary>
/// A block of text that wraps at its width, with an optional border, background
/// and padding. Without a height the block is as tall as its text; with one the
/// text that does not fit is cut, and the lines are aligned to the top, the
/// center or the bottom of the block.
///
/// Use a TextBlock for one run of text in one font: a label, a note, a table
/// cell or a paragraph in a box. It breaks words that do not fit on a line,
/// wraps right to left and Thai text, highlights keywords and can be cut to a
/// height. Use a TextColumn for paragraphs of TextLine objects that differ in
/// font or color, for justified text or for a rotated column, and a TextFrame
/// for text that flows from one frame to the next. See Example_01, 10 and 11.
/// </summary>
public class TextBlock : IDrawable {
    internal float x;
    internal float y;
    private float width;
    private float height;
    internal Font font;
    internal Font fallbackFont;
    private float fontSize = 12f;
    private float fallbackFontSize = 0f;    // 0 is the font size
    internal string textContent;
    private float lineSpacing = 1.0f;
    private Dictionary<string, int> keywordHighlightColors;
    private float textPadding = 0.0f;

    private float[] fillColor;
    private float[] textColor = new float[] {0f, 0f, 0f};
    private float[] borderColor;
    private float borderWidth = 0.5f;
    private float borderCornerRadius = 0.0f;

    private Alignment textAlignment = Alignment.LEFT;
    private Alignment verticalAlignment = Alignment.TOP;

    private string language = null;
    private StructElem structureType = StructElem.P;
    private string uri = null;
    private bool underline = false;
    private bool strikeout = false;
    private bool rightToLeft = false;
    private bool rightToLeftSet;    // True after SetRightToLeft: else each paragraph's own direction

    // The shaper of text such as Hindi or Khmer, else the default one
    private IShaper shaper;
    // The lines a shaper found, by paragraph, width and size, so that a
    // paragraph is shaped once however often the block is measured
    private Dictionary<String, List<ShapedLine>> shapedLines;
    // The font, fallback font and language the lines were shaped in: in
    // another, they are shaped again
    private ShapingStyle shapedStyle;
    // Why a paragraph could not be shaped, which DrawOn fails the document with
    private Exception shapeError;

    /// <summary>Creates a text block with the specified font and text.</summary>
    public TextBlock(Font font, string textContent) {
        this.font = font;
        this.fontSize = font.size;
        this.fallbackFont = font;
        this.x = 0.0f;
        this.y = 0.0f;
        this.width = 500.0f;
        this.height = 0.0f;
        this.textContent = textContent;
    }

    IDrawable IDrawable.SetLocation(float x, float y) {
        return SetLocation(x, y);
    }

    /// <summary>Sets the font of the text. The fallback font changes with it, unless a different fallback font was
    /// set.</summary>
    public TextBlock SetFont(Font font) {
        if (this.fallbackFont == this.font) {
            this.fallbackFont = font;
        }
        this.font = font;
        return this;
    }

    /// <summary>Sets the font used for characters the main font does not have.</summary>
    public TextBlock SetFallbackFont(Font font) {
        this.fallbackFont = font;
        return this;
    }

    /// <summary>Sets the font size.</summary>
    public TextBlock SetFontSize(float fontSize) {
        this.fontSize = fontSize;
        return this;
    }

    /// <summary>Sets the size of the characters drawn in the fallback font. By default they are drawn at the font
    /// size.</summary>
    public TextBlock SetFallbackFontSize(float fontSize) {
        this.fallbackFontSize = fontSize;
        return this;
    }

    /// <summary>Sets the text.</summary>
    public TextBlock SetText(string text) {
        this.textContent = text;
        this.shapedLines = null;    // The lines of another text are not needed again
        return this;
    }

    /// <summary>Returns the font of the text.</summary>
    public Font GetFont() {
        return this.font;
    }

    /// <summary>Returns the text.</summary>
    public string GetText() {
        return this.textContent;
    }

    /// <summary>Sets the location of the top left corner of this text block.</summary>
    public TextBlock SetLocation(float x, float y) {
        this.x = x;
        this.y = y;
        return this;
    }

    /// <summary>Returns the x and y coordinates of the top left corner of this text block.</summary>
    public float[] GetLocation() {
        return new float[] {this.x, this.y};
    }

    /// <summary>
    /// Sets the size of this text block. With a height above 0 the block is that tall: the lines
    /// that do not fit are cut, the last line that fits ends with "...", and the lines are aligned
    /// by the vertical alignment. A height of 0 is the height of the text.
    /// </summary>
    public TextBlock SetSize(float width, float height) {
        this.width = width;
        this.height = height;
        return this;
    }

    /// <summary>Sets the width of this text block and resets its height, so the height fits the text.</summary>
    public TextBlock SetWidth(float width) {
        this.width = width;
        this.height = 0.0f;
        return this;
    }

    /// <summary>Returns the width of this text block.</summary>
    public float GetWidth() {
        return this.width;
    }

    /// <summary>
    /// Sets the height of this text block. With a height above 0 the block is that tall: the lines
    /// that do not fit are cut, the last line that fits ends with "...", and the lines are aligned
    /// by the vertical alignment. A height of 0 is the height of the text.
    /// </summary>
    public TextBlock SetHeight(float height) {
        this.height = height;
        return this;
    }

    /// <summary>
    /// Returns the height of this text block as it is drawn: the height set with SetHeight or SetSize,
    /// or the height of the text and padding without one.
    /// </summary>
    public float GetHeight() {
        if (this.height > 0f) {
            return this.height;
        }
        float leading = (this.font.GetAscent(fontSize) + this.font.GetDescent(fontSize) + this.font.GetLineGap(
                fontSize)) * this.lineSpacing;
        return GetTextLines().Length * leading + 2 * this.textPadding;
    }

    /// <summary>Sets the radius of the border corners.</summary>
    public TextBlock SetCornerRadius(float borderCornerRadius) {
        this.borderCornerRadius = borderCornerRadius;
        return this;
    }

    /// <summary>Sets the space between the text and the border.</summary>
    public TextBlock SetPadding(float padding) {
        this.textPadding = padding;
        return this;
    }

    /// <summary>Returns the space between the text and the border.</summary>
    public float GetPadding() {
        return this.textPadding;
    }

    /// <summary>Sets the border width.</summary>
    public TextBlock SetBorderWidth(float borderWidth) {
        this.borderWidth = borderWidth;
        return this;
    }

    /// <summary>Returns the border width.</summary>
    public float GetBorderWidth() {
        return this.borderWidth;
    }

    /// <summary>Sets the background color as a 0xRRGGBB value. Color.transparent removes the background.</summary>
    public TextBlock SetBackgroundColor(int color) {
        if (color == Color.transparent) {
            this.fillColor = null;
            return this;
        }
        this.fillColor = Util.ToRGB(color);
        return this;
    }

    /// <summary>Sets the background color from an array of red, green and blue values.</summary>
    public TextBlock SetBackgroundColor(float[] rgbColor) {
        this.fillColor = Util.CopyOf(rgbColor);
        return this;
    }

    /// <summary>Sets the border color as a 0xRRGGBB value. Color.transparent removes the border.</summary>
    public TextBlock SetBorderColor(int color) {
        if (color == Color.transparent) {
            this.borderColor = null;
            return this;
        }
        this.borderColor = Util.ToRGB(color);
        return this;
    }

    /// <summary>Sets the border color from an array of red, green and blue values.</summary>
    public TextBlock SetBorderColor(float[] rgbColor) {
        this.borderColor = Util.CopyOf(rgbColor);
        return this;
    }

    /// <summary>Returns the border color, or null.</summary>
    public float[] GetBorderColor() {
        return Util.CopyOf(this.borderColor);
    }

    /// <summary>Sets the line spacing as a multiple of the font's body height.</summary>
    public TextBlock SetLineSpacing(float lineSpacing) {
        this.lineSpacing = lineSpacing;
        return this;
    }

    /// <summary>Sets the text color from an array of red, green and blue values. A null color leaves the text color
    /// unchanged.</summary>
    public TextBlock SetTextColor(float[] textColor) {
        if (textColor == null) {
            return this;
        }
        this.textColor = Util.CopyOf(textColor);
        return this;
    }

    /// <summary>Sets the text color as a 0xRRGGBB value. Color.transparent leaves the text color unchanged.</summary>
    public TextBlock SetTextColor(int color) {
        if (color == Color.transparent) {
            return this;
        }
        this.textColor = Util.ToRGB(color);
        return this;
    }

    /// <summary>Returns the text color.</summary>
    public float[] GetTextColor() {
        return Util.CopyOf(this.textColor);
    }

    /// <summary>Sets the horizontal alignment of the text.</summary>
    public TextBlock SetTextAlignment(Alignment textAlignment) {
        this.textAlignment = textAlignment;
        return this;
    }

    /// <summary>Returns the horizontal alignment of the text.</summary>
    public Alignment GetTextAlignment() {
        return this.textAlignment;
    }

    /// <summary>
    /// Sets the vertical alignment of the text in a block with a height: Alignment.TOP, the default,
    /// Alignment.CENTER or Alignment.BOTTOM.
    /// </summary>
    public TextBlock SetVerticalAlignment(Alignment verticalAlignment) {
        this.verticalAlignment = verticalAlignment;
        return this;
    }

    /// <summary>Returns the vertical alignment of the text.</summary>
    public Alignment GetVerticalAlignment() {
        return this.verticalAlignment;
    }

    /// <summary>Sets the URI opened when this text block is clicked.</summary>
    public TextBlock SetURIAction(string uri) {
        this.uri = uri;
        return this;
    }

    /// <summary>Returns the background color.</summary>
    public float[] GetBackgroundColor() {
        return Util.CopyOf(this.fillColor);
    }

    /// <summary>Sets the colors used to highlight keywords. The keywords are matched ignoring case.</summary>
    public TextBlock SetHighlightColors(Dictionary<string, int> map) {
        this.keywordHighlightColors = new Dictionary<string, int>();
        foreach (var key in map.Keys) {
            this.keywordHighlightColors[Util.LowerAsJava(key)] = map[key];
        }
        return this;
    }

    /// <summary>
    /// Sets the structure element type of this text block, for example
    /// StructElem.P, the default, or StructElem.H1 for a heading, as a tagged
    /// document, PDF/UA or a PDF/A of level A, tags it.
    /// </summary>
    public TextBlock SetStructureType(StructElem structureType) {
        this.structureType = structureType;
        return this;
    }

    /// <summary>
    /// Sets the language of the text, for example "he", "ar" or "fa", as a BCP 47
    /// language tag. The text is marked with it, for screen readers and text
    /// extraction.
    /// </summary>
    public TextBlock SetLanguage(string language) {
        this.language = language;
        return this;
    }

    /// <summary>
    /// Sets whether the text is right to left, like Arabic and Hebrew text.
    /// Each paragraph is wrapped at the width in logical order, and each line
    /// is then reordered with Bidi.ReorderVisually, which also shapes the
    /// Arabic letters, and aligned to the right, unless the text alignment is
    /// Alignment.CENTER. Without it, each paragraph is right to left when its
    /// first letter is Arabic or Hebrew, and left to right otherwise.
    /// </summary>
    public TextBlock SetRightToLeft(bool rightToLeft) {
        this.rightToLeft = rightToLeft;
        this.rightToLeftSet = true;
        return this;
    }

    /// <summary>
    /// Sets the text engine that shapes text such as Hindi or Khmer, which
    /// TextBlock draws as outlines: without it, the one of SetDefaultShaper,
    /// or else of the NuGet package PDFjet.HarfBuzz, added beside PDFjet.
    /// </summary>
    /// <param name="shaper">the shaper.</param>
    public TextBlock SetShaper(IShaper shaper) {
        this.shaper = shaper;
        this.shapedLines = null;
        return this;
    }

    /// <summary>
    /// Sets the shaper of every TextBlock and TextLine given none. Without it,
    /// text such as Hindi or Khmer is shaped with the NuGet package
    /// PDFjet.HarfBuzz, when the program has it, HarfBuzz with nothing to
    /// install; HBShape, HarfBuzz's program hb-shape, only when set.
    /// </summary>
    /// <param name="shaper">the shaper, or null for the one PDFjet chooses.</param>
    public static void SetDefaultShaper(IShaper shaper) {
        Shaping.defaultShaperSet = shaper;
    }

    // Whether the paragraph is right to left: as set with SetRightToLeft,
    // else by its first letter, Arabic or Hebrew.
    private bool ParagraphRightToLeft(String paragraph) {
        if (rightToLeftSet) {
            return rightToLeft;
        }
        for (int i = 0; i < paragraph.Length; i++) {
            char c = paragraph[i];
            // The right to left blocks of bidi.go, Hebrew and Arabic; not
            // U+FEFF, the byte order mark, past the Arabic forms
            if ((c >= 0x0590 && c <= 0x05FF) || (c >= 0x0600 && c <= 0x07BF) || (c >= 0x07C0 && c <= 0x085F)
                    || (c >= 0x0860 && c <= 0x08FF) || (c >= 0xFB1D && c <= 0xFB4F) || (c >= 0xFB50 && c <= 0xFD3D)
                    || (c >= 0xFD50 && c <= 0xFDCE) || (c >= 0xFDF0 && c <= 0xFDFC) || (c >= 0xFE70 && c <= 0xFEFC)) {
                return true;
            }
            if (Char.IsLetter(c)) {
                return false;
            }
        }
        return false;
    }

    // Shapes the paragraph, as Hindi or Khmer, wrapped at the width, and adds
    // its lines, drawn as outlines: the block's font for the text, its
    // fallback font for the characters the font has not.
    private void AddShapedLines(List<TextLine> textLines, String paragraph, float textAreaWidth) {
        Font[] fonts = Shaping.ShapingFonts(font, fallbackFont);
        ShapingStyle style = new ShapingStyle(font, fallbackFont, 0f, language);
        if (!style.Equals(shapedStyle)) {
            shapedLines = null;
            shapedStyle = style;
        }
        String key = textAreaWidth + "|" + fontSize + "|" + paragraph;
        if (shapedLines == null || !shapedLines.TryGetValue(key, out List<ShapedLine> lines)) {
            try {
                lines = Shaping.ShapeText(shaper, fonts, fontSize, language, paragraph, textAreaWidth);
            } catch (Exception e) {
                if (shapeError == null) {
                    shapeError = e;
                }
                return;
            }
            if (shapedLines == null) {
                shapedLines = new Dictionary<String, List<ShapedLine>>();
            }
            shapedLines[key] = lines;
        }
        foreach (ShapedLine line in lines) {
            String text = paragraph.Substring(line.Start, line.End - line.Start);
            TextLine textLine = new TextLine(font, text.Trim());
            textLine.shaped = new ShapedText {line = line, text = text, fonts = fonts, size = fontSize};
            textLines.Add(textLine);
        }
    }

    internal TextLine[] GetTextLines() {
        List<TextLine> textLines = new List<TextLine>();

        float textAreaWidth = TextAreaWidth();
        // Like String.split in Java: the trailing empty lines are dropped, but an empty text is one empty line.
        List<string> lines = new List<string>(this.textContent.Replace("\r\n", "\n").Split('\n'));
        while (lines.Count > 1 && lines[lines.Count - 1].Length == 0) {
            lines.RemoveAt(lines.Count - 1);
        }
        shapeError = null;
        // The direction of each paragraph, as wrapped: rightToLeft, the
        // block's as set, is the paragraph's while its lines are made
        bool blockRightToLeft = rightToLeft;
        try {
        foreach (String given in lines) {
            String line = given;
            if (Shaping.NeedsShaper(line)) {
                AddShapedLines(textLines, line, textAreaWidth);
                continue;
            }
            rightToLeft = ParagraphRightToLeft(line);
            if (rightToLeft) {
                int first = textLines.Count;
                AddRightToLeftLines(textLines, line, textAreaWidth);
                for (int i = first; i < textLines.Count; i++) {
                    textLines[i].rightToLeft = true;
                }
                continue;
            }

            // A zero width space marks a place where the line may break in text
            // without spaces between its words, like Thai text. It is not drawn.
            String text = line.Replace("\u200B", "");
            if (this.StringWidth(text) <= textAreaWidth) {
                textLines.Add(new TextLine(font, text));
            } else {
                // Thai text that has none is given one at each end of a word,
                // as ICU's dictionary of Thai finds them, when the line is to
                // be broken alone (ultra review, 22 November 2026)
                line = DictionaryBreaks.ThaiWordBreaks(line);
                if (Util.IsCJK(text)) {
                    StringBuilder sb = new StringBuilder();
                    for (int i = 0; i < text.Length; i += Util.CharCount(text, i)) {
                        String ch = text.Substring(i, Util.CharCount(text, i));
                        if (StringWidth(sb.ToString() + ch) <= textAreaWidth) {
                            sb.Append(ch);
                        } else {
                            if (sb.Length > 0) {    // Don't emit an empty line
                                String full = sb.ToString();
                                int end = Util.CjkLineEnd(full, ch);
                                textLines.Add(new TextLine(font, full.Substring(0, end)));
                                sb.Clear();
                                sb.Append(full, end, full.Length - end);
                            }
                            sb.Append(ch);
                        }
                    }
                    String lastLine = Util.Trim(sb.ToString());
                    if (lastLine.Length > 0) {
                        textLines.Add(new TextLine(font, lastLine));
                    }
                } else {
                    StringBuilder sb = new StringBuilder();
                    // The line is measured as it grows, a word at a time, by
                    // the runs of the font, when it is drawn in the font
                    // alone: the same width as the whole line measured again
                    // for each word, which took most of the time of a text
                    // block (13 November 2026).
                    bool byRuns = MeasuresByRuns(line);
                    Font.Run sbRun = byRuns ? font.TextRun("") : default(Font.Run);
                    Font.Run space = byRuns ? font.TextRun(" ") : default(Font.Run);
                    string[] tokens = Util.SplitOnWhitespace(line);
                    foreach (string token in tokens) {
                        // The words between the zero width spaces of a token
                        // are joined with no space.
                        string[] words = token.Split('\u200B');
                        for (int i = 0; i < words.Length; i++) {
                            String word = words[i];
                            String separator = (i == words.Length - 1) ? " " : "";
                            while (true) {
                                Font.Run joined = default(Font.Run);
                                float width = -1f;
                                if (byRuns) {
                                    joined = font.JoinRuns(sbRun, font.TextRun(word));
                                    width = font.RunWidth(joined, fontSize);
                                }
                                bool measured = width >= 0f;
                                if (!measured) {
                                    width = this.StringWidth(sb.ToString() + word);
                                }
                                if (width <= textAreaWidth) {
                                    sb.Append(word).Append(separator);
                                    if (byRuns) {
                                        sbRun = !measured ? font.TextRun(sb.ToString())
                                                : separator.Length > 0 ? font.JoinRuns(joined, space) : joined;
                                    }
                                    break;
                                }
                                // The word is broken at a soft hyphen, the line
                                // ending with a hyphen, as far along as fits
                                String pending = sb.ToString();
                                if (SoftHyphenBreak(word, textAreaWidth,
                                        h => this.StringWidth(pending + h),
                                        out String head, out String rest)) {
                                    textLines.Add(new TextLine(font, pending + head));
                                    sb.Clear();
                                    if (byRuns) {
                                        sbRun = font.TextRun("");
                                    }
                                    word = rest;
                                    continue;
                                }
                                if (sb.Length > 0) {
                                    // Wrapped at a space, the line keeps it, drawn
                                    // but not measured; at a zero width space it
                                    // has none to keep.
                                    TextLine textLine = new TextLine(font, Util.Trim(pending));
                                    textLine.trailingSpace = pending[pending.Length - 1] == ' ';
                                    textLines.Add(textLine);
                                    sb.Clear();
                                    if (byRuns) {
                                        sbRun = font.TextRun("");
                                    }
                                    continue;
                                }
                                // A word too wide for a line by itself is broken.
                                int restIndex = AddBrokenWordLines(textLines, word, textAreaWidth);
                                if (restIndex < word.Length) {
                                    sb.Append(word.Substring(restIndex)).Append(separator);
                                    if (byRuns) {
                                        sbRun = font.TextRun(sb.ToString());
                                    }
                                }
                                break;
                            }
                        }
                    }
                    String lastLine = Util.Trim(sb.ToString());
                    if (lastLine.Length > 0) {
                        textLines.Add(new TextLine(font, lastLine));
                    }
                }
            }
        }
        } finally {
            rightToLeft = blockRightToLeft;
        }

        return textLines.ToArray();
    }

    /// <summary>
    /// Adds the lines of a word too wide for a line by itself, broken between its
    /// characters, and returns the rest of the word, which fits on a line. No
    /// line starts with a combining mark, or with a Thai or Lao vowel or sign
    /// written after its consonant, and none ends with a Thai or Lao vowel
    /// written before its consonant.
    /// </summary>
    // Each line is found by measuring the word from the line's start to each
    // character break until one does not fit, so a word of n characters is
    // measured about n times a line's worth of characters, not n times
    // itself: a word of 100,000 characters took 39 seconds when the rest of
    // the word was measured before each line, and the word up to each break
    // was copied to measure it.
    // A right to left word is reordered and shaped once, whole (see
    // ShapedWord), so that each measurement is a subtraction: reordering the
    // word up to each break took time that grew with the square of the word,
    // 27 seconds for 16,000 Arabic letters.
    private int AddBrokenWordLines(List<TextLine> textLines, String word, float textAreaWidth) {
        ShapedWord shaped = rightToLeft ? new ShapedWord(this, word) : null;
        int start = 0;
        while (start < word.Length) {
            // Each line gets at least one character, however narrow the block.
            int end = NextCharacterBreak(word, start);
            int next = end;
            while (next < word.Length && PartWidth(shaped, word, start, next) <= textAreaWidth) {
                end = next;
                next = NextCharacterBreak(word, end);
            }
            if (next == word.Length && PartWidth(shaped, word, start, word.Length) <= textAreaWidth) {
                break;      // The rest of the word fits on a line.
            }
            // A soft hyphen before the first break that does not fit is a
            // better place to break: the line ends there, with a hyphen, as far
            // along as fits, as TextFrame breaks each row. The rest of a word
            // broken between characters, and a right to left word, were never
            // broken at one (review of 12 October 2026, R17 and R18).
            int k = SoftHyphenLineEnd(shaped, word, start, next, textAreaWidth);
            if (k != -1) {
                // The end of a right to left line is on its left.
                textLines.Add(new TextLine(font, shaped != null
                        ? "-" + shaped.Text(start, k) : word.Substring(start, k - start) + "-"));
                start = k + 1;
                continue;
            }
            textLines.Add(new TextLine(font, PartText(shaped, word, start, end)));
            start = end;
        }
        return start;
    }

    // Returns the index of the last soft hyphen of the word between the start
    // and the first break that does not fit, where a line from the start ends
    // with a hyphen that fits, or -1 if there is none. As in SoftHyphenBreak, a
    // soft hyphen with nothing but spaces before it, or with nothing after it,
    // is no place to break.
    private int SoftHyphenLineEnd(ShapedWord shaped, String word, int start, int next, float textAreaWidth) {
        for (int k = Math.Min(next, word.Length - 2); k > start; k--) {
            if (word[k] != '\u00AD') {
                continue;
            }
            if (Util.Trim(word.Substring(start, k - start).Replace("\u00AD", "")).Length == 0) {
                continue;
            }
            float width = shaped != null
                    ? shaped.Width(start, k) + StringWidth("-") : StringWidth(word.Substring(start, k - start) + "-");
            if (width <= textAreaWidth) {
                return k;
            }
        }
        return -1;
    }

    // Returns the width of the part of the word between two indexes: of a
    // part of the shaped word when the word is right to left, of a substring
    // when it is not.
    private float PartWidth(ShapedWord shaped, String word, int from, int to) {
        return shaped != null ? shaped.Width(from, to) : StringWidth(word.Substring(from, to - from));
    }

    // Returns the part of the word between two indexes, as it is drawn.
    private String PartText(ShapedWord shaped, String word, int from, int to) {
        return shaped != null ? shaped.Text(from, to) : word.Substring(from, to - from);
    }

    // A right to left word too wide for a line, reordered and shaped once,
    // whole, so that a part of it is measured in constant time and made into
    // a line in the time of its length. Its parts are parts of one word,
    // shaped as one: the letter a line ends on keeps the form it has in the
    // word. The width of a part is the sum of the widths of its characters,
    // so it leaves out the kerning of a core font.
    private sealed class ShapedWord {
        private readonly int[] chars;       // The word in visual order, shaped, as code points
        private readonly int[] order;       // The indexes of chars, in the order of the index each came from
        private readonly int[] first;       // For each index of the word, where the chars from it start in order
        private readonly float[] widths;    // The width of the chars before each position of order, summed

        internal ShapedWord(TextBlock block, String word) {
            (int[] chars, int[] origins, int n) = Bidi.ReorderVisuallyOrigins(word);
            this.chars = chars;
            // first[i] is how many chars came from before index i, so that
            // the chars from one index to another are the positions of order
            // between the two.
            first = new int[word.Length + 2];
            for (int k = 0; k < n; k++) {
                first[origins[k] + 1]++;
            }
            for (int i = 1; i < first.Length; i++) {
                first[i] += first[i - 1];
            }
            order = new int[n];
            int[] next = (int[]) first.Clone();
            for (int k = 0; k < n; k++) {
                order[next[origins[k]]] = k;
                next[origins[k]]++;
            }
            widths = new float[n + 1];
            StringBuilder one = new StringBuilder(2);
            for (int j = 0; j < n; j++) {
                // A lone surrogate measured as it is, as Java measures it,
                // which char.ConvertFromUtf32 refuses (the ligature fuzzing of
                // 11 December 2026: a right to left word with half of an
                // emoji, too wide for its line, failed the whole document)
                one.Clear();
                one.AppendCodePoint(chars[order[j]]);
                widths[j + 1] = widths[j] + block.StringWidth(one.ToString());
            }
        }

        // Returns the width of the part of the word from one index to another.
        internal float Width(int from, int to) {
            return widths[first[to]] - widths[first[from]];
        }

        // Returns the part of the word from one index to another, in visual order.
        internal String Text(int from, int to) {
            int[] positions = new int[first[to] - first[from]];
            Array.Copy(order, first[from], positions, 0, positions.Length);
            Array.Sort(positions);
            StringBuilder result = new StringBuilder(positions.Length);
            foreach (int k in positions) {
                result.AppendCodePoint(chars[k]);
            }
            return result.ToString();
        }
    }

    // Returns the part of the text from the index on, reordered and shaped in
    // the context of the whole text if the text is right to left.
    private String Part(String text, int from, int to) {
        return rightToLeft ? Bidi.ReorderVisually(text, from, to) : text.Substring(from, to - from);
    }

    // Returns the width of a line of text, measured after the line is
    // reordered if the text is right to left.
    private float LineWidth(String text, int from) {
        return StringWidth(Part(text, from, text.Length));
    }

    // Returns a line of text, reordered if the text is right to left.
    private TextLine NewTextLine(String text, int from) {
        int to = text.Length;
        while (to > from && Util.IsJavaWhitespace(text[to - 1])) {
            to--;
        }
        return new TextLine(font, Part(text, from, to));
    }

    // Returns the size the characters in the fallback font are drawn at.
    private float GetFallbackFontSize() {
        return (fallbackFontSize > 0f) ? fallbackFontSize : fontSize;
    }

    // Returns the width of the text as it is drawn, with the characters the
    // font has no glyph for in the fallback font.
    private float StringWidth(String text) {
        return font.StringWidth(fallbackFont, fontSize, GetFallbackFontSize(), text);
    }

    // Returns true if the line is measured by the runs of the font: a font of
    // whole font units, and every character of the line, and the space, drawn
    // in the font, as StringWidth measures it then, in the font alone.
    private bool MeasuresByRuns(String line) {
        if (!font.MeasuresByRuns()) {
            return false;
        }
        // Words joined at a zero width space, with no space between them, may
        // make a ligature of the end of one and the start of the next
        if (font.Ligates() && line.IndexOf('\u200B') >= 0) {
            return false;
        }
        // A line that needs shaping, a mark or a joiner anywhere in it, is
        // drawn with no ligatures, though a word of it alone would have them
        if (font.Ligates() && Page.NeedsShaping(font, line)) {
            return false;
        }
        if (fallbackFont == null || fallbackFont.isCJK || fallbackFont == font) {
            return true;
        }
        if (!InFont(' ')) {
            return false;
        }
        for (int i = 0; i < line.Length; ) {
            int codePoint = Util.CodePointAt(line, i);
            i += (codePoint > 0xFFFF) ? 2 : 1;
            if (!InFont(codePoint)) {
                return false;
            }
        }
        return true;
    }

    // Returns true if FontOf gives the font, not the fallback font, for the
    // character, wherever it is.
    private bool InFont(int codePoint) {
        return font.HasGlyph(codePoint) || !fallbackFont.HasGlyph(codePoint);
    }

    // Returns the start of the word up to its last soft hyphen whose start,
    // with a hyphen in place of the soft hyphen, is no wider than the width as
    // measure measures it, that hyphen at its end, and the rest of the word
    // after the soft hyphen: a line may break there, and only there is a soft
    // hyphen drawn, as a hyphen (review of 11 October 2026, #21). A soft hyphen
    // at the start or the end of the word is no place to break.
    internal static bool SoftHyphenBreak(String word, float width,
            Func<String, float> measure, out String head, out String rest) {
        // A soft hyphen past the start of the word that is wider than the width
        // has a start wider too: the word is looked at no further than that
        // start, found by doubling, so that a word broken into thousands of rows
        // is not searched, and measured, whole for each (16 times the time for 4
        // times the word, in each port, review of 12 October 2026)
        int end = word.Length;
        for (int n = 64; n < word.Length; n *= 2) {
            int cut = n;
            if (Char.IsLowSurrogate(word[cut])) {
                cut++;
            }
            if (measure(word.Substring(0, cut)) > width) {
                end = cut;
                break;
            }
        }
        for (int i = (end == 0) ? -1 : word.LastIndexOf('\u00AD', end - 1); i != -1;
                i = (i == 0) ? -1 : word.LastIndexOf('\u00AD', i - 1)) {
            if (Util.Trim(word.Substring(0, i).Replace("\u00AD", "")).Length == 0 ||
                    i + 1 == word.Length) {
                continue;
            }
            String start = word.Substring(0, i) + "-";
            if (measure(start) <= width) {
                head = start;
                rest = word.Substring(i + 1);
                return true;
            }
        }
        head = "";
        rest = "";
        return false;
    }

    internal static int NextCharacterBreak(String word, int i) {
        int ch = Util.CodePointAt(word, i);
        i += (ch > 0xFFFF) ? 2 : 1;
        while (IsLeadingVowel(ch) && i < word.Length) {
            ch = Util.CodePointAt(word, i);
            i += (ch > 0xFFFF) ? 2 : 1;
        }
        while (i < word.Length && StaysWithPrevious(Util.CodePointAt(word, i))) {
            i += (Util.CodePointAt(word, i) > 0xFFFF) ? 2 : 1;
        }
        return i;
    }

    // The Thai and Lao vowels written before the consonant they follow in speech.
    internal static bool IsLeadingVowel(int ch) {
        return (ch >= 0x0E40 && ch <= 0x0E44) || (ch >= 0x0EC0 && ch <= 0x0EC4);
    }

    // The combining marks, and the Thai and Lao vowels and signs written after
    // a consonant, like SARA AA and MAI YAMOK, which do not start a line.
    internal static bool StaysWithPrevious(int ch) {
        if (ch == 0x200C || ch == 0x200D) {         // ZWNJ, ZWJ
            return true;
        }
        UnicodeCategory cat = CharUnicodeInfo.GetUnicodeCategory(ch);
        return cat == UnicodeCategory.NonSpacingMark ||
                cat == UnicodeCategory.SpacingCombiningMark ||
                cat == UnicodeCategory.EnclosingMark ||
                (ch >= 0x0E2F && ch <= 0x0E3A) || (ch >= 0x0E45 && ch <= 0x0E4E) ||
                (ch >= 0x0EAF && ch <= 0x0EBC) || (ch >= 0x0EC6 && ch <= 0x0ECE);
    }

    /// <summary>
    /// Wraps a paragraph of right to left text at the spaces between words and
    /// at its zero width spaces, and adds its lines in visual order. The
    /// paragraph is wrapped in logical order, so its first words go on the
    /// first line, and each line is measured after it is reordered, since the
    /// shaped Arabic letters differ in width from the letters they replace. A
    /// word too wide for a line by itself is broken between its characters.
    /// </summary>
    private void AddRightToLeftLines(List<TextLine> textLines, string paragraph, float textAreaWidth) {
        // sb holds the words of the line in logical order. When the line
        // starts with the rest of a word broken over the lines, sb holds the
        // whole word and from is where the rest starts: the part before it
        // is not drawn, but it is the context that gives the first letter
        // of the rest its joined form.
        StringBuilder sb = new StringBuilder();
        int from = 0;
        foreach (string token in Util.SplitOnWhitespace(paragraph)) {
            // The words between the zero width spaces of a token are joined
            // with no space.
            string[] words = token.Split('\u200B');
            for (int i = 0; i < words.Length; i++) {
                String word = words[i];
                String separator = (i == words.Length - 1) ? " " : "";
                for (;;) {
                    if (LineWidth(sb.ToString() + word, from) <= textAreaWidth) {
                        sb.Append(word).Append(separator);
                        break;
                    }
                    // The word is broken at a soft hyphen, the line ending with
                    // a hyphen, as far along as fits, as in left to right text:
                    // it was cut between two characters (review of 12 October
                    // 2026, R17)
                    String pending = sb.ToString();
                    int lineFrom = from;
                    if (SoftHyphenBreak(word, textAreaWidth, h => LineWidth(pending + h, lineFrom),
                            out String head, out String softRest)) {
                        textLines.Add(NewTextLine(pending + head, from));
                        sb.Clear();
                        from = 0;
                        word = softRest;
                        continue;
                    }
                    if (sb.Length > from) {
                        textLines.Add(NewTextLine(pending, from));
                        sb.Clear();
                        from = 0;
                        continue;
                    }
                    // A word too wide for a line by itself is broken.
                    int rest = AddBrokenWordLines(textLines, word, textAreaWidth);
                    if (rest < word.Length) {
                        sb.Append(word).Append(separator);
                        from = rest;
                    }
                    break;
                }
            }
        }
        // The last line, unless a word broken between its characters ended it,
        // as it does in a block with no room for text (a padding of half its
        // width or more), which drew an empty line under the text
        if (sb.Length > from) {
            textLines.Add(NewTextLine(sb.ToString(), from));
        }
    }

    /// <summary>Sets whether the text is underlined.</summary>
    public TextBlock SetUnderline(bool underline) {
        this.underline = underline;
        return this;
    }

    /// <summary>Returns whether the text is underlined.</summary>
    public bool GetUnderline() {
        return this.underline;
    }

    /// <summary>Sets whether the text is struck out.</summary>
    public TextBlock SetStrikeout(bool strikeout) {
        this.strikeout = strikeout;
        return this;
    }

    /// <summary>Returns whether the text is struck out.</summary>
    public bool GetStrikeout() {
        return this.strikeout;
    }

    /// <summary>
    /// Returns the lines that fit in the height: all of them when the block has
    /// no height, else the first lines, with the last of them ending in "...".
    /// </summary>
    private TextLine[] LinesThatFit(TextLine[] textLines, float leading) {
        if (leading <= 0f) {
            return textLines;   // Lines that take no height all fit
        }
        int fit = Util.SaturatingInt((this.height - 2 * this.textPadding) / leading);
        if (fit < 1) {
            fit = 1;    // At least one line is drawn
        }
        if (fit >= textLines.Length) {
            return textLines;
        }
        TextLine[] lines = new TextLine[fit];
        Array.Copy(textLines, lines, fit);
        if (lines[fit - 1].shaped != null) {
            return lines;   // Glyphs drawn as outlines, cut where the height ends
        }
        String last = lines[fit - 1].text;
        // The offsets of the code points, to drop the last three
        List<int> offsets = new List<int>();
        for (int i = 0; i < last.Length; i += Util.CharCount(last, i)) {
            offsets.Add(i);
        }
        // A line of right to left text is kept in the order it is drawn, so its
        // end, where it is cut and the "..." goes, is at its left: cut at its
        // right, the start of the line was lost and the "..." came first in the
        // reading (review of 11 October 2026, #7)
        if (lines[fit - 1].rightToLeft) {
            if (offsets.Count > 3) {
                last = last.Substring(offsets[3]);
            }
            lines[fit - 1] = new TextLine(font, "..." + last);
            lines[fit - 1].rightToLeft = true;
            return lines;
        }
        if (offsets.Count > 3) {
            last = last.Substring(0, offsets[offsets.Count - 3]);
        }
        lines[fit - 1] = new TextLine(font, last + "...");
        return lines;
    }

    // The offsets are from the left edge of the text, inside the padding.
    private void RightAlignText(TextLine[] textLines) {
        float textAreaWidth = TextAreaWidth();
        foreach (TextLine textLine in textLines) {
            // A line wider than the block, as a word a shaper cannot break,
            // starts at its left side, as with LEFT, and overflows to the right
            textLine.xOffset = Math.Max(0f, textAreaWidth - WidthOf(textLine));
        }
    }

    // The width of a line of the block: of its glyphs, for one a shaper
    // shaped, else of its text.
    private float WidthOf(TextLine textLine) {
        return textLine.shaped != null ? textLine.shaped.line.Width : StringWidth(textLine.text);
    }

    private void CenterText(TextLine[] textLines) {
        float textAreaWidth = TextAreaWidth();
        foreach (TextLine textLine in textLines) {
            textLine.xOffset = Math.Max(0f, (textAreaWidth - WidthOf(textLine)) / 2f);
        }
    }

    // The width the text is laid out in, never narrower than nothing.
    private float TextAreaWidth() {
        float textAreaWidth = this.width - 2 * this.textPadding;
        return (textAreaWidth > 0f) ? textAreaWidth : 0f;
    }

    private void UnderlineText(TextLine[] textLines) {
        foreach (TextLine textLine in textLines) {
            textLine.underline = true;
        }
    }

    private void StrikeoutText(TextLine[] textLines) {
        foreach (TextLine textLine in textLines) {
            textLine.strikeout = true;
        }
    }

    // Lays out the lines as DrawOn draws them, aligned and decorated, and
    // returns them with the top of the first line, the leading and the height
    // of the block, as the layout method of the Go port does.
    internal (TextLine[] textLines, float yText, float leading, float blockHeight) Layout() {
        float ascent = this.font.GetAscent(fontSize);
        float descent = this.font.GetDescent(fontSize);
        float leading = (ascent + descent + this.font.GetLineGap(fontSize)) * this.lineSpacing;
        TextLine[] textLines = GetTextLines();
        float blockHeight = textLines.Length * leading + 2 * this.textPadding;
        float yText = this.y + this.textPadding;
        if (this.height > 0f) {
            // The block is as tall as set; the lines that do not fit are cut
            textLines = LinesThatFit(textLines, leading);
            blockHeight = this.height;
            float textHeight = textLines.Length * leading;
            if (verticalAlignment == Alignment.CENTER) {
                yText = this.y + (this.height - textHeight) / 2f;
            } else if (verticalAlignment == Alignment.BOTTOM) {
                yText = this.y + this.height - this.textPadding - textHeight;
            }
        }

        if (textAlignment == Alignment.CENTER) {
            CenterText(textLines);
        } else if (textAlignment == Alignment.RIGHT) {
            RightAlignText(textLines);
        } else {
            // The lines of right to left paragraphs, aligned to the right
            RightAlignText(Array.FindAll(textLines, textLine => textLine.rightToLeft));
        }
        if (underline) {
            UnderlineText(textLines);
        }
        if (strikeout) {
            StrikeoutText(textLines);
        }
        return (textLines, yText, leading, blockHeight);
    }

    /// <summary>Draws this text block on the specified page.</summary>
    public float[] DrawOn(Page page) {
        var (textLines, yText, leading, blockHeight) = Layout();
        if (page == null) {
            return new float[] {this.x + this.width, this.y + blockHeight};
        }
        // A vertical alignment that is not one, as RIGHT, was taken as TOP
        // without a word: refused, as a cell's is (GitHub Discussion #5)
        if (verticalAlignment != Alignment.TOP && verticalAlignment != Alignment.CENTER
                && verticalAlignment != Alignment.BOTTOM) {
            page.pdf.Fail(new ArgumentException(
                    "The vertical alignment of a text block is top, center or bottom."));
        }
        // A width of NaN drew a character on each line, and gave NaN as the
        // corner (review of 17 October 2026)
        if (float.IsNaN(width) || float.IsInfinity(width)) {
            page.pdf.Fail(new ArgumentException("The width of a text block is a finite number."));
        }

        // Text such as Hindi that could not be shaped, as with no shaper,
        // fails the document, saying why
        if (shapeError != null) {
            page.pdf.Fail(shapeError);
            return new float[] {this.x + this.width, this.y + blockHeight};
        }

        page.SaveGraphicsState();

        if (borderColor != null || fillColor != null) {
            Rect rect = new Rect(this.x, this.y, this.width, blockHeight);
            rect.SetCornerRadius(this.borderCornerRadius);
            if (borderColor != null) {
                rect.SetBorderColor(this.borderColor);
                rect.SetBorderWidth(this.borderWidth);
            }
            if (fillColor != null) {
                rect.SetFillColor(this.fillColor);
            }
            rect.DrawOn(page);
        }

        page.NoteHeading(structureType, this.textContent, this.x, this.y);
        page.AddBDC(structureType, this.language, this.textContent, null);
        page.DrawTextBlock(
            this.font,
            this.fallbackFont,
            this.fontSize,
            GetFallbackFontSize(),
            textLines,
            this.x + this.textPadding,
            yText,
            leading,
            this.textColor,
            this.keywordHighlightColors,
            this.language);
        page.AddEMC();
        page.RestoreGraphicsState();

        if (!String.IsNullOrEmpty(uri)) {
            page.AddAnnotation(Annotation.NewLink(
                    this.x, this.y, this.x + this.width, this.y + blockHeight,
                    uri, null, null, null, null, null));
        }

        return new float[] {this.x + this.width, this.y + blockHeight};
    }
}   // End of TextBlock.cs
}   // End of namespace PDFjet.NET
