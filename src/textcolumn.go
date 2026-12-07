// textcolumn.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

// Floating point: every float multiplication in this file is wrapped in
// float32(...) or float64(...) on purpose, so that Go's arm64 compiler does
// not fuse it with an addition and round otherwise than amd64 and the other
// ports. Keep the wrapping; see "Floating point on ARM" in README.md.
// check-no-fma.sh fails if one is removed.

import (
	"strings"

	"github.com/edragoev1/pdfjet/v9/src/alignment"
	"github.com/edragoev1/pdfjet/v9/src/internal/single"
	"github.com/edragoev1/pdfjet/v9/src/structelem"
)

// TextColumn is a column of paragraphs, each a list of TextLine objects that
// can differ in font, size and color, aligned left, right, center or
// justified, with a line spacing, a paragraph spacing and an optional line
// between the paragraphs. It draws all of its paragraphs where it is placed,
// top down; to rotate a column, add it to a Container and rotate that.
//
// Use a TextColumn for an article or a page of mixed text: bold or colored
// words in a paragraph, justified paragraphs, CJK paragraphs. Use a TextBlock
// for one run of text in one font, and a TextFrame when the text must
// continue from one frame to the next, across columns or pages. Please see
// Example_12, Example_13 and Example_16.
type TextColumn struct {
	alignment             alignment.Alignment
	x                     float32 // This variable is set in the beginning and only reset after the DrawOn
	y                     float32 // This variable is set in the beginning and only reset after the DrawOn
	w                     float32
	h                     float32
	x1                    float32
	y1                    float32
	lineSpacing           float32
	paragraphSpacing      float32
	paragraphs            []*Paragraph
	lineBetweenParagraphs bool
	inList                bool // A run of paragraphs that have a label is being drawn
}

// NewTextColumn creates a text column object.
func NewTextColumn() *TextColumn {
	textColumn := new(TextColumn)
	textColumn.alignment = alignment.Left
	textColumn.lineSpacing = 1.0
	textColumn.paragraphSpacing = 1.0
	textColumn.lineBetweenParagraphs = false
	textColumn.paragraphs = make([]*Paragraph, 0)
	return textColumn
}

// SetLineBetweenParagraphs sets whether an empty line is inserted between the
// current and next paragraphs.
func (textColumn *TextColumn) SetLineBetweenParagraphs(lineBetweenParagraphs bool) *TextColumn {
	textColumn.lineBetweenParagraphs = lineBetweenParagraphs
	return textColumn
}

// SetLineSpacing sets the space between the lines.
func (textColumn *TextColumn) SetLineSpacing(lineSpacing float32) *TextColumn {
	textColumn.lineSpacing = lineSpacing
	return textColumn
}

// SetParagraphSpacing sets the space between paragraphs.
func (textColumn *TextColumn) SetParagraphSpacing(paragraphSpacing float32) *TextColumn {
	textColumn.paragraphSpacing = paragraphSpacing
	return textColumn
}

// SetLocation sets the location of the top left corner of this text column on the page.
func (textColumn *TextColumn) SetLocation(x, y float32) Drawable {
	textColumn.x = x
	textColumn.y = y
	textColumn.x1 = x
	textColumn.y1 = y
	return textColumn
}

// SetWidth sets the desired width of this text column.
func (textColumn *TextColumn) SetWidth(w float32) *TextColumn {
	textColumn.w = w
	return textColumn
}

// SetHeight sets the height of this text column.
func (textColumn *TextColumn) SetHeight(h float32) *TextColumn {
	textColumn.h = h
	return textColumn
}

// GetWidth returns the width of this text column.
func (textColumn *TextColumn) GetWidth() float32 {
	return textColumn.w
}

// GetHeight returns the height of this text column.
func (textColumn *TextColumn) GetHeight() float32 {
	return textColumn.h
}

// SetTextAlignment sets the text alignment:
// alignment.Left, alignment.Right, alignment.Center or alignment.Justify.
func (textColumn *TextColumn) SetTextAlignment(textAlignment alignment.Alignment) *TextColumn {
	textColumn.alignment = textAlignment
	return textColumn
}

// AddParagraph adds a new paragraph to this text column.
func (textColumn *TextColumn) AddParagraph(paragraph *Paragraph) *TextColumn {
	textColumn.paragraphs = append(textColumn.paragraphs, paragraph)
	return textColumn
}

// RemoveLastParagraph removes the last paragraph added to this text column.
func (textColumn *TextColumn) RemoveLastParagraph() *TextColumn {
	if len(textColumn.paragraphs) >= 1 {
		textColumn.paragraphs = textColumn.paragraphs[0 : len(textColumn.paragraphs)-1]
	}
	return textColumn
}

// GetSize returns dimension object containing the width and height of this component.
func (textColumn *TextColumn) GetSize() *Dimension {
	xy := textColumn.DrawOn(nil)
	return NewDimension(textColumn.w, xy[1]-textColumn.y)
}

// DrawOn draws this text column on the specified page and returns the x and y
// coordinates of its bottom right corner. With no page nothing is drawn and the
// corner is computed.
func (textColumn *TextColumn) DrawOn(page *Page) [2]float32 {
	xy := [2]float32{textColumn.x, textColumn.y}
	for i, paragraph := range textColumn.paragraphs {
		xy = textColumn.drawParagraphOn(page, paragraph, i == (len(textColumn.paragraphs)-1))
	}
	textColumn.closeList(page)
	// Restore the original location
	textColumn.SetLocation(textColumn.x, textColumn.y)
	// A column with a height reaches at least that far down from its location
	if textColumn.y+textColumn.h > xy[1] {
		xy[1] = textColumn.y + textColumn.h
	}
	return [2]float32{textColumn.x + textColumn.w, xy[1]}
}

// closeList ends the list that is open, if there is one.
func (textColumn *TextColumn) closeList(page *Page) {
	if textColumn.inList {
		page.EndStructElement() // The L
		textColumn.inList = false
	}
}

// drawLabel draws the label of a paragraph that is an item of a list, to the
// left of the column and on the baseline of the first line, as TextFrame
// draws it. In a PDF/UA document a run of such paragraphs is an L, and each an
// LI of the Lbl of its label and the LBody of its text. It returns what ends
// the item.
func (textColumn *TextColumn) drawLabel(page *Page, paragraph *Paragraph) func() {
	if paragraph.listLabel == nil {
		textColumn.closeList(page)
		return func() {}
	}
	if !textColumn.inList {
		page.BeginStructElement(structelem.L)
		textColumn.inList = true
	}
	page.BeginStructElement(structelem.LI)
	var ascent float32
	for _, line := range paragraph.lines {
		ascent = max(ascent, line.font.GetAscent(line.fontSize))
	}
	label := paragraph.listLabel
	label.SetStructureType(structelem.Lbl)
	label.SetLocation(textColumn.x-paragraph.listLabelIndent, textColumn.y1+ascent)
	label.DrawOn(page)
	page.BeginStructElement(structelem.LBody)
	return func() {
		page.EndStructElement() // The LBody
		page.EndStructElement() // The LI
	}
}

func (textColumn *TextColumn) drawParagraphOn(
	page *Page, paragraph *Paragraph, lastParagraph bool) [2]float32 {
	endItem := func() {}
	if page != nil {
		endItem = textColumn.drawLabel(page, paragraph)
	}
	defer endItem()
	// In a PDF/UA document the paragraph is one structure element, which the
	// words it is drawn one at a time all belong to.
	if page != nil {
		if element := page.addStructElement(
			page.structParent, paragraph.structureType, ""); element != nil {
			page.noteHeading(paragraph.structureType, paragraph.text(), textColumn.x1, textColumn.y1)
			parent, mcidParent := page.structParent, page.mcidParent
			page.structParent, page.mcidParent = element, element
			defer func() { page.structParent, page.mcidParent = parent, mcidParent }()
		}
	}
	textAlignment := textColumn.alignment
	if paragraph.explicitAlignment {
		textAlignment = paragraph.alignment
	}
	list := make([]*TextLine, 0)
	var lineHeight = float32(0.0)
	var maxAscent = float32(0.0)
	var maxDescent = float32(0.0)
	for _, line := range paragraph.lines {
		height := float32((line.GetHeight() + line.font.GetLineGap(line.fontSize)) * textColumn.lineSpacing)
		if height > lineHeight {
			lineHeight = height
		}
		if line.font.GetAscent(line.fontSize) > maxAscent {
			maxAscent = line.font.GetAscent(line.fontSize)
		}
		if line.font.GetDescent(line.fontSize) > maxDescent {
			maxDescent = line.font.GetDescent(line.fontSize)
		}
	}
	textColumn.y1 += maxAscent
	// The paragraph has its coordinates, as TextFrame gives them: they stayed
	// 0 (review of 12 October 2026, F17).
	paragraph.x1, paragraph.y1 = textColumn.x, textColumn.y1-maxAscent
	paragraph.xText, paragraph.yText = textColumn.x, textColumn.y1

	var runLength float32
	wordStart := 0 // Where the word being set starts in the list
	// True when the next text line starts with the space after the last word
	// of this one: see Paragraph.spaceMovesToNext.
	leadingSpace := false
	for i, line := range paragraph.lines {
		tokens := splitOnWhitespace(line.text)
		for j, token := range tokens {
			// The space after the last word goes at the start of the next
			// text line when that one's space is narrower, and the first word
			// of a text line starts with the space the text line before left
			// to it, unless the word starts a line.
			spaceToNext := (j == len(tokens)-1) && paragraph.spaceMovesToNext(i)
			after := single.Space
			if spaceToNext {
				after = ""
			}
			leading := leadingSpace && j == 0 && len(list) > 0
			leadingSpace = spaceToNext
			space := ""
			if leading {
				space = single.Space
			}
			text := line.copyWithText(space + token + after)
			if j == 0 && len(list) > 0 && paragraph.joinsPrevious(i) {
				// The text line goes on from the word before it, with no space
				// between them, and the line of text does not break inside the
				// word unless the word is wider than the column.
				before := list[len(list)-1]
				list = list[:len(list)-1]
				runLength -= before.GetWidth()
				before = before.copyWithText(trimTrailingSpaces(before.text))
				list = append(list, before)
				runLength += before.GetWidth()
				if (runLength + textLineWidth(text, token)) <= textColumn.w {
					list = append(list, text)
					runLength += text.GetWidth()
					continue
				}
				if wordStart > 0 {
					word := make([]*TextLine, len(list)-wordStart)
					copy(word, list[wordStart:])
					list = list[:wordStart]
					// The word starts the next line, without a space before it.
					first := word[0]
					if strings.HasPrefix(first.text, single.Space) {
						word[0] = first.copyWithText(first.text[1:])
					}
					textColumn.drawLineOfText(page, list, textAlignment)
					textColumn.moveToNextLine(lineHeight)
					list = make([]*TextLine, 0)
					list = append(list, word...)
					list = append(list, text)
					wordStart = 0
					runLength = 0
					for _, piece := range list {
						runLength += piece.GetWidth()
					}
					continue
				}
			}
			// The token is measured without the space that follows it: a line
			// is as wide as the text it shows. A token wider than the column
			// goes on a line of its own rather than after an empty one, which
			// would leave the line above it blank.
			measured := space + token
			if (runLength + textLineWidth(text, measured)) <= textColumn.w {
				wordStart = len(list)
				list = append(list, text)
				runLength += text.GetWidth()
				continue
			}
			// A word that does not fit breaks at a soft hyphen, the line
			// ending with a hyphen, as far along as fits, as TextBlock and
			// TextFrame break it; and again on the next lines while the rest
			// does not fit one: TextColumn never broke at one (review of
			// 12 October 2026)
			broken := false
			for {
				head, rest, ok := softHyphenBreak(space+token, textColumn.w-runLength, func(head string) float32 {
					return textLineWidth(text, head)
				})
				if !ok {
					// Its first piece does not fit the rest of the line: a
					// word wider than the column breaks on the next line,
					// where it was put whole (the review of 12 October 2026)
					if broken || len(list) == 0 || textLineWidth(line.copyWithText(token+after),
						token) <= textColumn.w {
						break
					}
					textColumn.drawLineOfText(page, list, textAlignment)
					textColumn.moveToNextLine(lineHeight)
					list = make([]*TextLine, 0)
					wordStart, runLength, space = 0, 0, ""
					text = line.copyWithText(token + after)
					continue
				}
				list = append(list, line.copyWithText(head))
				textColumn.drawLineOfText(page, list, textAlignment)
				textColumn.moveToNextLine(lineHeight)
				list = make([]*TextLine, 0)
				wordStart, runLength, space, broken = 0, 0, "", true
				token = rest
				text = line.copyWithText(token + after)
				if textLineWidth(text, token) <= textColumn.w {
					break
				}
			}
			if !broken && len(list) > 0 {
				textColumn.drawLineOfText(page, list, textAlignment)
				textColumn.moveToNextLine(lineHeight)
				list = make([]*TextLine, 0)
				wordStart = 0
				if leading {
					text = line.copyWithText(token + after)
				}
			}
			list = append(list, text)
			runLength = text.GetWidth()
		}
	}
	// The last line of a paragraph is not justified.
	textColumn.drawNonJustifiedLine(page, list, textAlignment)
	paragraph.x2, paragraph.y2 = textColumn.x1, textColumn.y1+maxDescent

	// The paragraph reaches down to the descent of its last line. The spacing
	// and the blank line go between the paragraphs, not after the last one.
	if lastParagraph {
		return textColumn.moveToNextParagraph(maxDescent)
	}
	if textColumn.lineBetweenParagraphs {
		textColumn.moveToNextLine(lineHeight)
	}

	return textColumn.moveToNextParagraph(float32(lineHeight * textColumn.paragraphSpacing))
}

// markLastToken marks the last token of a line drawn on the page as the one
// that ends it: its underline and its strikeout stop at its text, not after
// the space that follows it.
func markLastToken(textLines []*TextLine) {
	if len(textLines) > 0 {
		textLines[len(textLines)-1].isLastToken = true
	}
}

// visibleWidth returns the width of the text the line shows: every token with
// the space after it, and the last token without it.
func visibleWidth(textLines []*TextLine) float32 {
	var runLength float32
	for i, textLine := range textLines {
		if i == (len(textLines) - 1) {
			runLength += textLineWidth(textLine, strings.TrimRight(textLine.text, " "))
		} else {
			runLength += textLine.GetWidth()
		}
	}
	return runLength
}

// textLineWidth is the width of the text in the text line's style: of its
// glyphs, for text such as Hindi, as the TextLine draws it
func textLineWidth(textLine *TextLine, text string) float32 {
	return textLine.widthOf(text)
}

func (textColumn *TextColumn) moveToNextLine(lineHeight float32) [2]float32 {
	textColumn.x1 = textColumn.x
	textColumn.y1 += lineHeight
	return [2]float32{textColumn.x1, textColumn.y1}
}

func (textColumn *TextColumn) moveToNextParagraph(paragraphSpacing float32) [2]float32 {
	textColumn.x1 = textColumn.x
	textColumn.y1 += paragraphSpacing
	return [2]float32{textColumn.x1, textColumn.y1}
}

func (textColumn *TextColumn) drawLineOfText(page *Page, textLines []*TextLine, textAlignment alignment.Alignment) {
	if textAlignment == alignment.Justify {
		markLastToken(textLines)
		// The spaces are widened so that the text of the line reaches both
		// edges. A line of one word has no space to widen, and the parts of a
		// word joined with Paragraph.AddJoined have none between them. A
		// space is after a word, or before one, when it goes with the text
		// line after it.
		spaces := 0
		for i := 0; i < len(textLines); i++ {
			if i < len(textLines)-1 && strings.HasSuffix(textLines[i].text, single.Space) {
				spaces++
			}
			if i > 0 && strings.HasPrefix(textLines[i].text, single.Space) {
				spaces++
			}
		}
		var dx float32
		if spaces > 0 {
			dx = (textColumn.w - visibleWidth(textLines)) / float32(spaces)
		}
		// Each token draws its own link annotation when the line has a URI or GoTo action.
		for i, textLine := range textLines {
			if i > 0 && strings.HasPrefix(textLine.text, single.Space) {
				textColumn.x1 += dx
			}
			// The line is at y1: drawing it adds its vertical offset, which
			// was added here too, so a superscript rose twice as far (review
			// of 12 October 2026, F6)
			textLine.SetLocation(textColumn.x1, textColumn.y1)
			textLine.DrawOn(page)
			textColumn.x1 += textLine.GetWidth()
			if strings.HasSuffix(textLine.text, single.Space) {
				textColumn.x1 += dx
			}
		}
	} else {
		textColumn.drawNonJustifiedLine(page, textLines, textAlignment)
	}
}

func (textColumn *TextColumn) drawNonJustifiedLine(page *Page, textLines []*TextLine,
	textAlignment alignment.Alignment) {
	markLastToken(textLines)
	runLength := visibleWidth(textLines)

	if textAlignment == alignment.Center {
		textColumn.x1 = textColumn.x + (float32((textColumn.w - runLength) / 2))
	} else if textAlignment == alignment.Right {
		textColumn.x1 = textColumn.x + (textColumn.w - runLength)
	}

	// Each token draws its own link annotation when the line has a URI or GoTo action.
	for _, textLine := range textLines {
		textLine.SetLocation(textColumn.x1, textColumn.y1)
		textLine.DrawOn(page)
		textColumn.x1 += textLine.GetWidth()
	}
}

// AddCJKParagraph adds a paragraph of Chinese, Japanese or Korean text, in the
// specified font, to this text column. The text is wrapped at any character to
// the width of the column.
func (textColumn *TextColumn) AddCJKParagraph(font *Font, text string) *TextColumn {
	return textColumn.AddCJKParagraphWithLanguage(font, text, "")
}

// AddCJKParagraphWithLanguage adds a paragraph of Chinese, Japanese or Korean
// text, as AddCJKParagraph does, in the language given, for example "zh-Hans",
// "ja" or "ko", which a screen reader reads it in.
func (textColumn *TextColumn) AddCJKParagraphWithLanguage(font *Font, text, language string) *TextColumn {
	// The lines, each as wide as the column, are the text lines of one
	// paragraph: one P for a screen reader, and the space between paragraphs
	// after the last of them only (the review of 9 October 2026: each line
	// was a paragraph of its own). A CJK text line is never joined to the
	// one before it, so each starts a line of its own.
	paragraph := NewParagraph()
	var buf strings.Builder
	for _, ch := range text {
		if font.StringWidth(font.size, buf.String()+string(ch)) > textColumn.w {
			paragraph.Add(NewTextLine(font, buf.String()).SetLanguage(language))
			buf.Reset()
		}
		buf.WriteRune(ch)
	}
	paragraph.Add(NewTextLine(font, buf.String()).SetLanguage(language))
	return textColumn.AddParagraph(paragraph)
}
