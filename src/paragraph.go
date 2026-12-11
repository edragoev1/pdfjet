// paragraph.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"github.com/edragoev1/pdfjet/v9/src/color"
	"strings"
	"unicode/utf8"

	"github.com/edragoev1/pdfjet/v9/src/alignment"
	"github.com/edragoev1/pdfjet/v9/src/content"
	"github.com/edragoev1/pdfjet/v9/src/internal/single"
	"github.com/edragoev1/pdfjet/v9/src/structelem"
)

// Paragraph is used to create paragraph objects.
// See the TextColumn class for more information.
type Paragraph struct {
	xText, yText, x1, y1, x2, y2 float32
	lines                        []*TextLine
	alignment                    alignment.Alignment
	// True after SetTextAlignment. Otherwise the alignment of the text column applies.
	explicitAlignment bool
	// The structure element of the paragraph in a PDF/UA document, which is
	// a paragraph unless it is set to a heading; see SetStructureType.
	structureType structelem.StructElem
	// The label of a paragraph that is an item of a list, and how far to the
	// left of the text it is drawn; see SetListLabel.
	listLabel       *TextLine
	listLabelIndent float32
	// Whether each text line was added with AddJoined, by its index. A text
	// line added to the lines another way is not joined.
	joined []bool
}

// NewParagraph creates a paragraph.
func NewParagraph() *Paragraph {
	paragraph := new(Paragraph)
	paragraph.lines = make([]*TextLine, 0)
	paragraph.alignment = alignment.Left
	paragraph.structureType = structelem.P
	return paragraph
}

// SetListLabel makes this paragraph an item of a list, labelled by the text
// line, which is drawn indent points to the left of the text of the paragraph
// and on the baseline of its first line. A run of paragraphs that have a label
// is a list: in a PDF/UA document it is an L of an LI for each paragraph, each
// holding the Lbl of its label and the LBody of its text, so that a reader
// reads the label of an item before the item, however the two are drawn.
func (paragraph *Paragraph) SetListLabel(label *TextLine, indent float32) *Paragraph {
	paragraph.listLabel = label
	paragraph.listLabelIndent = indent
	return paragraph
}

// SetStructureType sets the structure element type of this paragraph, for a
// PDF/UA document: structelem.H1 to structelem.H6 for a heading, and
// structelem.P, which it is, for a paragraph. The paragraph is one element
// however many lines and words it is drawn in.
func (paragraph *Paragraph) SetStructureType(
	structureType structelem.StructElem) *Paragraph {
	paragraph.structureType = structureType
	return paragraph
}

// GetTextX returns the x coordinate where the text of this paragraph starts.
func (paragraph *Paragraph) GetTextX() float32 {
	return paragraph.xText
}

// GetTextY returns the baseline y coordinate of the first line of this paragraph.
func (paragraph *Paragraph) GetTextY() float32 {
	return paragraph.yText
}

// GetX1 returns the x coordinate of the top left corner of this paragraph.
func (paragraph *Paragraph) GetX1() float32 {
	return paragraph.x1
}

// GetY1 returns the y coordinate of the top left corner of this paragraph.
func (paragraph *Paragraph) GetY1() float32 {
	return paragraph.y1
}

// GetX2 returns the x coordinate where the last line of this paragraph ends.
func (paragraph *Paragraph) GetX2() float32 {
	return paragraph.x2
}

// GetY2 returns the y coordinate of the bottom of the last line of this paragraph.
func (paragraph *Paragraph) GetY2() float32 {
	return paragraph.y2
}

// Add adds a text line to this paragraph.
func (paragraph *Paragraph) Add(text *TextLine) *Paragraph {
	paragraph.lines = append(paragraph.lines, text)
	paragraph.setJoined(len(paragraph.lines)-1, false)
	return paragraph
}

// AddJoined adds a text line that goes on from the text before it with no
// space between them, so that a word can change its font or its color partway
// through: a word in bold followed by a comma in the regular font, or a link
// that ends before the period after it. A row of text does not break between
// the two. When the text line starts with a space, or the text before it ends
// with one, the two are apart as they are with Add. Text in Chinese, Japanese
// or Korean is not joined.
func (paragraph *Paragraph) AddJoined(text *TextLine) *Paragraph {
	paragraph.lines = append(paragraph.lines, text)
	paragraph.setJoined(len(paragraph.lines)-1, true)
	return paragraph
}

func (paragraph *Paragraph) setJoined(index int, value bool) {
	for len(paragraph.joined) <= index {
		paragraph.joined = append(paragraph.joined, false)
	}
	paragraph.joined[index] = value
}

// joinsPrevious returns true when the text line at the index goes on from the
// one before it with no space between them: it was added with AddJoined, and
// there is no space where the two meet.
func (paragraph *Paragraph) joinsPrevious(index int) bool {
	if index <= 0 || index >= len(paragraph.lines) || index >= len(paragraph.joined) ||
		!paragraph.joined[index] {
		return false
	}
	text := paragraph.lines[index].text
	before := paragraph.lines[index-1].text
	if text == "" || before == "" {
		return false
	}
	// A space, or a U+3000 IDEOGRAPHIC SPACE, at which the words of text that
	// is not Chinese or Japanese split, keeps them apart, as 9.2.3 kept them
	// apart when the U+3000 was still in the word before.
	first, _ := utf8.DecodeRuneInString(text)
	last, _ := utf8.DecodeLastRuneInString(before)
	return !isWordBreak(first) && !isWordBreak(last) && !isCJK(text) && !isCJK(before)
}

// spaceMovesToNext returns true when the space after the text line at the
// index goes at the start of the next text line instead, in its font: the
// space between two text lines is the narrower of their two spaces, so that
// the space after a word in a monospaced font, which is wide, is the space of
// the text after it; and when the two are as wide, it is the next one's when
// this one has an underline, a strikeout or a link, which would go on under
// the space. The next text line has a word, is not joined to this one, and has
// no underline, strikeout or link, which would start at the space.
func (paragraph *Paragraph) spaceMovesToNext(index int) bool {
	if index+1 >= len(paragraph.lines) || paragraph.joinsPrevious(index+1) {
		return false
	}
	line := paragraph.lines[index]
	next := paragraph.lines[index+1]
	// A next text line of only spaces and U+3000 has no word: it splits into
	// none, as U+3000 alone is not Chinese or Japanese text.
	noWord := strings.TrimFunc(next.text, func(r rune) bool { return r <= ' ' || r == ideographicSpace }) == ""
	if line.text == "" || noWord ||
		isCJK(line.text) || isCJK(next.text) ||
		next.underline || next.strikeout ||
		next.GetURIAction() != "" || next.GetGoToAction() != "" {
		return false
	}
	nextSpace := next.font.StringWidthUsingFallbackFont(next.fallbackFont, next.fontSize, single.Space)
	space := line.font.StringWidthUsingFallbackFont(line.fallbackFont, line.fontSize, single.Space)
	decorated := line.underline || line.strikeout ||
		line.GetURIAction() != "" || line.GetGoToAction() != ""
	return nextSpace < space || (decorated && nextSpace <= space)
}

// SetTextAlignment sets the alignment of the text in this paragraph:
// alignment.Left, alignment.Right, alignment.Center or alignment.Justify.
// A paragraph with no alignment set takes the alignment of the text column it
// is drawn in.
func (paragraph *Paragraph) SetTextAlignment(textAlignment alignment.Alignment) *Paragraph {
	paragraph.alignment = textAlignment
	paragraph.explicitAlignment = true
	return paragraph
}

// GetTextLines returns the text lines of this paragraph.
func (paragraph *Paragraph) GetTextLines() []*TextLine {
	return paragraph.lines
}

// StartsWith returns true if the first line of this paragraph starts with the specified token.
func (paragraph *Paragraph) StartsWith(token string) bool {
	return len(paragraph.lines) > 0 && strings.HasPrefix(paragraph.lines[0].GetText(), token)
}

// SetTextColor sets the text color of all lines in this paragraph.
// color.Transparent leaves it unchanged.
func (paragraph *Paragraph) SetTextColor(c int32) *Paragraph {
	if c == color.Transparent {
		return paragraph
	}
	for _, line := range paragraph.lines {
		line.SetTextColor(c)
	}
	return paragraph
}

// SetTextColorRGB sets the text color of all lines in this paragraph from
// red, green and blue values.
func (paragraph *Paragraph) SetTextColorRGB(rgbColor [3]float32) *Paragraph {
	for _, line := range paragraph.lines {
		line.SetTextColorRGB(rgbColor)
	}
	return paragraph
}

// SetHighlightColors sets the word highlight colors of all lines in this paragraph.
func (paragraph *Paragraph) SetHighlightColors(colorMap map[string]int32) *Paragraph {
	for _, line := range paragraph.lines {
		line.SetHighlightColors(colorMap)
	}
	return paragraph
}

// ParagraphsFromFile reads a text file and returns its paragraphs. An empty
// line separates the paragraphs. It panics if the file cannot be read.
func ParagraphsFromFile(f1 *Font, filePath string) []*Paragraph {
	paragraphs := make([]*Paragraph, 0)
	paragraph := NewParagraph()
	textLine := NewEmptyTextLine(f1)
	sb := make([]rune, 0)
	runes := []rune(content.OfTextFile(filePath))
	for i := 0; i < len(runes); i++ {
		ch := runes[i]
		// We need at least one character after the \n\n to begin new paragraph!
		if i < (len(runes)-2) &&
			ch == '\n' && runes[i+1] == '\n' {
			textLine.SetText(string(sb))
			paragraph.Add(textLine)
			paragraphs = append(paragraphs, paragraph)
			paragraph = NewParagraph()
			textLine = NewEmptyTextLine(f1)
			sb = nil
			i += 1
		} else {
			sb = append(sb, ch)
		}
	}
	if len(sb) != 0 {
		textLine.SetText(string(sb))
		paragraph.Add(textLine)
		paragraphs = append(paragraphs, paragraph)
	}
	return paragraphs
}

// text returns the text of the paragraph, its lines one after another, as the
// title of its bookmark when it is a heading.
func (paragraph *Paragraph) text() string {
	var buf strings.Builder
	for i, line := range paragraph.lines {
		// A space between the text lines, but not where one is joined to the
		// one before it: "Version **9.1.5**:" was "Version 9.1.5 :"
		if i > 0 && (paragraph.lines[i-1].lineBreaks > 0 || !paragraph.joinsPrevious(i)) {
			buf.WriteByte(' ')
		}
		buf.WriteString(line.text)
	}
	return buf.String()
}
