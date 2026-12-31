/*
 * Paragraph.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Text;
using System.Collections.Generic;

namespace PDFjet.NET {
/// <summary>
/// Used to create paragraph objects.
/// See the TextColumn class for more information.
/// </summary>
public class Paragraph {
    internal float xText;
    internal float yText;
    internal float x1;
    internal float y1;
    internal float x2;
    internal float y2;
    internal List<TextLine> lines = null;
    internal Alignment alignment = Alignment.LEFT;
    // True after SetTextAlignment. Otherwise the alignment of the text column applies.
    internal bool explicitAlignment = false;
    // The structure element of the paragraph in a PDF/UA document, which is a
    // paragraph unless it is set to a heading; see SetStructureType.
    internal StructElem structureType = StructElem.P;
    // The label of a paragraph that is an item of a list, and how far to the
    // left of the text it is drawn; see SetListLabel.
    internal TextLine listLabel = null;
    internal float listLabelIndent = 0f;
    // Whether each text line was added with AddJoined, by its index. A text
    // line added to the lines another way is not joined.
    private readonly List<bool> joined = new List<bool>();

    /// <summary>
    /// Makes this paragraph an item of a list, labelled by the text line, which is
    /// drawn indent points to the left of the text of the paragraph and on the
    /// baseline of its first line. A run of paragraphs that have a label is a list:
    /// in a PDF/UA document it is an L of an LI for each paragraph, each holding the
    /// Lbl of its label and the LBody of its text, so that a reader reads the label
    /// of an item before the item, however the two are drawn.
    /// </summary>
    public Paragraph SetListLabel(TextLine label, float indent) {
        this.listLabel = label;
        this.listLabelIndent = indent;
        return this;
    }

    /// <summary>
    /// Sets the structure element type of this paragraph, for a PDF/UA document:
    /// StructElem.H1 to StructElem.H6 for a heading, and StructElem.P, which it is,
    /// for a paragraph. The paragraph is one element however many lines and words it
    /// is drawn in.
    /// </summary>
    public Paragraph SetStructureType(StructElem structureType) {
        this.structureType = structureType;
        return this;
    }

    /// <summary>
    /// Constructor for creating paragraph objects.
    /// </summary>
    public Paragraph() {
        this.lines = new List<TextLine>();
    }

    /// <summary>Creates a paragraph with the specified text line.</summary>
    public Paragraph(TextLine text) {
        this.lines = new List<TextLine>();
        this.lines.Add(text);
        joined.Add(false);
    }

    /// <summary>
    /// Adds a text line to this paragraph.
    /// </summary>
    /// <param name="text">the text line to add to this paragraph.</param>
    /// <returns>this paragraph.</returns>
    public Paragraph Add(TextLine text) {
        lines.Add(text);
        SetJoined(lines.Count - 1, false);
        return this;
    }

    /// <summary>
    /// Adds a text line that goes on from the text before it with no space
    /// between them, so that a word can change its font or its color partway
    /// through: a word in bold followed by a comma in the regular font, or a
    /// link that ends before the period after it. A row of text does not
    /// break between the two. When the text line starts with a space, or the
    /// text before it ends with one, the two are apart as they are with Add.
    /// Text in Chinese, Japanese or Korean is not joined.
    /// </summary>
    /// <param name="text">the text line to add to this paragraph.</param>
    /// <returns>this paragraph.</returns>
    public Paragraph AddJoined(TextLine text) {
        lines.Add(text);
        SetJoined(lines.Count - 1, true);
        return this;
    }

    /// <summary>
    /// Makes a link of each web and email address in the text of this paragraph,
    /// blue and underlined: https://pdfjet.com, www.pdfjet.com, which opens as
    /// https, and support@pdfjet.com, which opens as an email to it. An address
    /// is a word of its own, without the punctuation around it, as the period of
    /// a sentence. In a PDF/UA document each is tagged as a link.
    ///
    /// Call it after the text is added and its fonts and colors are set. A text
    /// line with an address is replaced with text lines for the address and the
    /// text around it. One that is a link already, that has an alternate
    /// description of its own, or that is code of Markup, is left as it is.
    /// </summary>
    /// <returns>this paragraph.</returns>
    public Paragraph LinkAddresses() {
        List<TextLine> before = new List<TextLine>(lines);
        List<bool> joinedBefore = new List<bool>(joined);
        lines.Clear();
        joined.Clear();
        for (int i = 0; i < before.Count; i++) {
            TextLine line = before[i];
            bool isJoined = i < joinedBefore.Count && joinedBefore[i];
            List<Addresses.Address> addresses = line.CanHaveLinks()
                    ? Addresses.In(line.GetText()) : new List<Addresses.Address>();
            if (addresses.Count == 0) {
                AddPart(line, isJoined);
                continue;
            }
            String text = line.GetText();
            int from = 0;
            foreach (Addresses.Address address in addresses) {
                if (address.start > from) {
                    AddPart(line.Part(text.Substring(from, address.start - from), from == 0), isJoined || from > 0);
                }
                TextLine link = line.Part(text.Substring(address.start, address.end - address.start), address.start == 0);
                link.SetURIAction(address.uri);
                link.SetTextColor(Color.blue);
                link.SetDecorationColor(Color.blue);
                link.SetUnderline(true);
                AddPart(link, isJoined || address.start > 0);
                from = address.end;
            }
            if (from < text.Length) {
                AddPart(line.Part(text.Substring(from), false), true);
            }
            lines[lines.Count - 1].lineBreaks = line.lineBreaks;
        }
        return this;
    }

    private void AddPart(TextLine line, bool isJoined) {
        lines.Add(line);
        SetJoined(lines.Count - 1, isJoined);
    }

    private void SetJoined(int index, bool value) {
        while (joined.Count <= index) {
            joined.Add(false);
        }
        joined[index] = value;
    }

    // Returns true when the text line at the index goes on from the one before
    // it with no space between them: it was added with AddJoined, and there is
    // no space where the two meet.
    internal bool JoinsPrevious(int index) {
        if (index <= 0 || index >= lines.Count || index >= joined.Count || !joined[index]) {
            return false;
        }
        String text = lines[index].text;
        String before = lines[index - 1].text;
        if (String.IsNullOrEmpty(text) || String.IsNullOrEmpty(before)) {
            return false;
        }
        // A space, or a U+3000 IDEOGRAPHIC SPACE, at which the words of text
        // that is not Chinese or Japanese split, keeps them apart, as 9.2.3
        // kept them apart when the U+3000 was still in the word before.
        return !Util.IsWordBreak(text[0])
                && !Util.IsWordBreak(before[before.Length - 1])
                && !Util.IsCJK(text) && !Util.IsCJK(before);
    }

    // Returns true when the space after the text line at the index goes at the
    // start of the next text line instead, in its font: the space between two
    // text lines is the narrower of their two spaces, so that the space after
    // a word in a monospaced font, which is wide, is the space of the text
    // after it; and when the two are as wide, it is the next one's when this
    // one has an underline, a strikeout or a link, which would go on under the
    // space. The next text line has a word, is not joined to this one, and has
    // no underline, strikeout or link, which would start at the space.
    internal bool SpaceMovesToNext(int index) {
        if (index + 1 >= lines.Count || JoinsPrevious(index + 1)) {
            return false;
        }
        TextLine line = lines[index];
        TextLine next = lines[index + 1];
        // A next text line of only spaces and U+3000 has no word: it splits
        // into none, as U+3000 alone is not Chinese or Japanese text.
        if (line.text == null || next.text == null
                || Util.Trim(next.text.Replace(Util.IDEOGRAPHIC_SPACE, ' ')).Length == 0
                || Util.IsCJK(line.text) || Util.IsCJK(next.text)
                || next.underline || next.strikeout
                || next.GetURIAction() != null || next.GetGoToAction() != null) {
            return false;
        }
        float nextSpace = next.font.StringWidth(next.fallbackFont, next.fontSize, Single.space);
        float space = line.font.StringWidth(line.fallbackFont, line.fontSize, Single.space);
        bool decorated = line.underline || line.strikeout
                || line.GetURIAction() != null || line.GetGoToAction() != null;
        return nextSpace < space || (decorated && nextSpace <= space);
    }

    /// <summary>
    /// Sets the alignment of the text in this paragraph. A paragraph with no
    /// alignment set takes the alignment of the text column it is drawn in.
    /// </summary>
    /// <param name="alignment">the alignment code: Alignment.LEFT, Alignment.RIGHT, Alignment.CENTER or
    /// Alignment.JUSTIFY.</param>
    /// <returns>this paragraph.</returns>
    public Paragraph SetTextAlignment(Alignment alignment) {
        this.alignment = alignment;
        this.explicitAlignment = true;
        return this;
    }

    /// <summary>Returns the text lines of this paragraph.</summary>
    public List<TextLine> GetTextLines() {
        return lines;
    }

    /// <summary>Returns true if the first line of this paragraph starts with the specified token.</summary>
    public bool StartsWith(string token) {
        return lines.Count > 0 && lines[0].GetText().StartsWith(token, StringComparison.Ordinal);
    }

    /// <summary>Sets the text color of all lines in this paragraph as a 0xRRGGBB value. Color.transparent leaves it
    /// unchanged.</summary>
    public Paragraph SetTextColor(int color) {
        if (color == Color.transparent) {
            return this;
        }
        foreach (TextLine line in lines) {
            line.SetTextColor(color);
        }
        return this;
    }

    /// <summary>Sets the text color of all lines in this paragraph.</summary>
    /// <param name="rgbColor">the color as red, green and blue components from 0.0 to 1.0.</param>
    /// <returns>this Paragraph object.</returns>
    public Paragraph SetTextColor(float[] rgbColor) {
        foreach (TextLine line in lines) {
            line.SetTextColor(rgbColor);
        }
        return this;
    }

    /// <summary>Sets the word highlight colors of all lines in this paragraph.</summary>
    public Paragraph SetHighlightColors(Dictionary<string, int> colorMap) {
        foreach (TextLine line in lines) {
            line.SetHighlightColors(colorMap);
        }
        return this;
    }

    /// <summary>Reads a text file and returns its paragraphs. An empty line separates the paragraphs.</summary>
    public static List<Paragraph> ParagraphsFromFile(Font f1, String filePath) {
        List<Paragraph> paragraphs = new List<Paragraph>();
        String contents = Content.OfTextFile(filePath);
        Paragraph paragraph = new Paragraph();
        TextLine textLine = new TextLine(f1);
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < contents.Length; i++) {
            char ch = contents[i];
            // We need at least one character after the \n\n to begin new paragraph!
            if (i < (contents.Length - 2) &&
                    ch == '\n' && contents[i + 1] == '\n') {
                textLine.SetText(sb.ToString());
                paragraph.Add(textLine);
                paragraphs.Add(paragraph);
                paragraph = new Paragraph();
                textLine = new TextLine(f1);
                sb.Length = 0;
                i += 1;
            } else {
                sb.Append(ch);
            }
        }
        if (sb.Length > 0) {
            textLine.SetText(sb.ToString());
            paragraph.Add(textLine);
            paragraphs.Add(paragraph);
        }
        return paragraphs;
    }

    /// <summary>Returns the x coordinate where the text of this paragraph starts, once a TextFrame or TextColumn has
    /// drawn it.</summary>
    public float GetTextX() {
        return xText;
    }

    /// <summary>Returns the baseline y coordinate of the first line of this paragraph, once a TextFrame or TextColumn
    /// has drawn it.</summary>
    public float GetTextY() {
        return yText;
    }

    /// <summary>Returns the x coordinate of the top left corner of this paragraph, once a TextFrame or TextColumn has
    /// drawn it.</summary>
    public float GetX1() {
        return x1;
    }

    /// <summary>Returns the y coordinate of the top left corner of this paragraph, once a TextFrame or TextColumn has
    /// drawn it.</summary>
    public float GetY1() {
        return y1;
    }

    /// <summary>Returns the x coordinate where the last line of this paragraph ends, once a TextFrame or TextColumn has
    /// drawn it.</summary>
    public float GetX2() {
        return x2;
    }

    /// <summary>Returns the y coordinate of the bottom of the last line of this paragraph, once a TextFrame or
    /// TextColumn has drawn it.</summary>
    public float GetY2() {
        return y2;
    }

    // Returns the text of the paragraph, its lines one after another, as the
    // title of its bookmark when it is a heading.
    internal String Text() {
        StringBuilder buf = new StringBuilder();
        for (int i = 0; i < lines.Count; i++) {
            // A space between the text lines, but not where one is joined to
            // the one before it: "Version **9.1.5**:" was "Version 9.1.5 :"
            if (i > 0 && (lines[i - 1].lineBreaks > 0 || !JoinsPrevious(i))) {
                buf.Append(' ');
            }
            buf.Append(lines[i].text);
        }
        return buf.ToString();
    }
}   // End of Paragraph.cs
}   // End of namespace PDFjet.NET
