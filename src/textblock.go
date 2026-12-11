// textblock.go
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
	"math"
	"sort"
	"strings"
	"unicode"
	"unicode/utf8"

	"github.com/edragoev1/pdfjet/v9/src/alignment"
	"github.com/edragoev1/pdfjet/v9/src/color"
	"github.com/edragoev1/pdfjet/v9/src/structelem"
)

// TextBlock is a block of text that wraps at its width, with an optional
// border, background and padding. Without a height the block is as tall as its
// text; with one the text that does not fit is cut, and the lines are aligned
// to the top, the center or the bottom of the block.
//
// Use a TextBlock for one run of text in one font: a label, a note, a table
// cell or a paragraph in a box. It breaks words that do not fit on a line,
// wraps right to left and Thai text, highlights keywords and can be cut to a
// height. Use a TextColumn for paragraphs of TextLine objects that differ in
// font or color, for justified text or for a rotated column, and a TextFrame
// for text that flows from one frame to the next. See Example_01, 10 and 11.
type TextBlock struct {
	x            float32
	y            float32
	width        float32
	height       float32
	font         *Font
	fallbackFont *Font
	fontSize     float32
	// The size of the characters in the fallback font; 0 is the font size.
	fallbackFontSize float32
	textContent      string
	lineSpacing      float32
	textPadding      float32

	fillColor          [3]float32
	hasFillColor       bool
	textColor          [3]float32
	borderColor        [3]float32
	hasBorderColor     bool
	borderWidth        float32
	borderCornerRadius float32

	language               string
	uri                    string
	textAlignment          alignment.Alignment
	verticalAlignment      alignment.Alignment
	underline              bool
	strikeout              bool
	keywordHighlightColors map[string]int32
	rightToLeft            bool
	rightToLeftSet         bool // True after SetRightToLeft: else each paragraph's own direction
	structureType          structelem.StructElem

	// The shaper of text such as Hindi or Khmer, else the default one
	shaper Shaper
	// The lines a shaper found, by paragraph, width and size, so that a
	// paragraph is shaped once however often the block is measured
	shapedLines map[shapedKey][]ShapedLine
	// The font, fallback font and language the lines were shaped in: in
	// another, they are shaped again
	shapedStyle shapingStyle
	// Why a paragraph could not be shaped, which DrawOn fails the document with
	shapeErr error
}

type shapedKey struct {
	text        string
	width, size float32
}

// colorToRGB returns the red, green and blue components, from 0.0 to 1.0, of
// a 0xRRGGBB color.
func colorToRGB(c int32) [3]float32 {
	r := float32(float32((c>>16)&0xff) / 255.0)
	g := float32(float32((c>>8)&0xff) / 255.0)
	b := float32(float32((c)&0xff) / 255.0)
	return [3]float32{r, g, b}
}

// rgbToColor returns red, green and blue components, from 0.0 to 1.0, as a
// 0xRRGGBB color, each component rounded to the nearest of 256 steps.
func rgbToColor(rgbColor [3]float32) int32 {
	return (toByte(rgbColor[0]) << 16) | (toByte(rgbColor[1]) << 8) | toByte(rgbColor[2])
}

// toByte returns a color component, from 0.0 to 1.0, as one of 256 steps.
// Half a step rounds up, as Java's Math.round does.
func toByte(component float32) int32 {
	value := min(max(component, 0.0), 1.0)
	return int32(float32(value*255.0) + 0.5)
}

// NewTextBlock creates a text block and sets the font and the text.
// The font is the fallback font too.
func NewTextBlock(font *Font, textContent string) *TextBlock {
	textBlock := new(TextBlock)
	textBlock.x = 0.0
	textBlock.y = 0.0
	textBlock.width = 500.0
	textBlock.height = 0.0
	textBlock.font = font
	textBlock.fallbackFont = font
	textBlock.fontSize = font.size

	textBlock.textContent = textContent
	textBlock.structureType = structelem.P
	textBlock.lineSpacing = 1.0
	textBlock.textColor = [3]float32{0.0, 0.0, 0.0}
	textBlock.textPadding = 0.0
	textBlock.textAlignment = alignment.Left
	textBlock.verticalAlignment = alignment.Top

	textBlock.borderWidth = 0.5
	textBlock.borderCornerRadius = 0.0

	return textBlock
}

// SetFont sets the font of the text. The fallback font changes with it, unless
// a different fallback font was set.
func (textBlock *TextBlock) SetFont(font *Font) *TextBlock {
	if textBlock.fallbackFont == textBlock.font {
		textBlock.fallbackFont = font
	}
	textBlock.font = font
	return textBlock
}

// SetFallbackFont sets the fallback font.
func (textBlock *TextBlock) SetFallbackFont(fallbackFont *Font) *TextBlock {
	textBlock.fallbackFont = fallbackFont
	return textBlock
}

// SetFontSize sets the font size of the text.
func (textBlock *TextBlock) SetFontSize(size float32) *TextBlock {
	textBlock.fontSize = size
	return textBlock
}

// SetFallbackFontSize sets the size of the characters drawn in the fallback
// font. By default they are drawn at the font size.
func (textBlock *TextBlock) SetFallbackFontSize(size float32) *TextBlock {
	textBlock.fallbackFontSize = size
	return textBlock
}

// SetText sets the text of this text block.
func (textBlock *TextBlock) SetText(text string) *TextBlock {
	textBlock.textContent = text
	textBlock.shapedLines = nil // The lines of another text are not needed again
	return textBlock
}

// GetFont returns the font of the text.
func (textBlock *TextBlock) GetFont() *Font {
	return textBlock.font
}

// GetText returns the text of this text block.
func (textBlock *TextBlock) GetText() string {
	return textBlock.textContent
}

// SetLocation sets the location of the top left corner of this text block on the page.
func (textBlock *TextBlock) SetLocation(x, y float32) Drawable {
	textBlock.x = x
	textBlock.y = y
	return textBlock
}

// GetLocation returns the x and y coordinates of the top left corner of this text block.
func (textBlock *TextBlock) GetLocation() [2]float32 {
	return [2]float32{textBlock.x, textBlock.y}
}

// SetSize sets the width and height of this text block. With a height above 0
// the block is that tall: the lines that do not fit are cut, the last line that
// fits ends with "...", and the lines are aligned by the vertical alignment. A
// height of 0 is the height of the text.
func (textBlock *TextBlock) SetSize(w, h float32) *TextBlock {
	textBlock.width = w
	textBlock.height = h
	return textBlock
}

// SetWidth sets the width of this text block.
// The height is adjusted automatically to fit the text.
func (textBlock *TextBlock) SetWidth(w float32) *TextBlock {
	textBlock.width = w
	textBlock.height = 0.0
	return textBlock
}

// SetHeight sets the height of this text block. With a height above 0 the
// block is that tall: the lines that do not fit are cut, the last line that
// fits ends with "...", and the lines are aligned by the vertical alignment. A
// height of 0 is the height of the text.
func (textBlock *TextBlock) SetHeight(h float32) *TextBlock {
	textBlock.height = h
	return textBlock
}

// GetWidth returns the width of this text block.
func (textBlock *TextBlock) GetWidth() float32 {
	return textBlock.width
}

// GetHeight returns the height of this text block as it is drawn: the height
// set with SetHeight or SetSize, or the height of the text and padding without
// one.
func (textBlock *TextBlock) GetHeight() float32 {
	if textBlock.height > 0.0 {
		return textBlock.height
	}
	ascent := textBlock.font.GetAscent(textBlock.fontSize)
	descent := textBlock.font.GetDescent(textBlock.fontSize)
	leading := float32((ascent + descent + textBlock.font.GetLineGap(textBlock.fontSize)) * textBlock.lineSpacing)
	return float32(float32(len(textBlock.getTextLines()))*leading) + float32(2*textBlock.textPadding)
}

// SetCornerRadius sets the border corner radius.
func (textBlock *TextBlock) SetCornerRadius(borderCornerRadius float32) *TextBlock {
	textBlock.borderCornerRadius = borderCornerRadius
	return textBlock
}

// SetPadding sets the padding between the text and the border.
func (textBlock *TextBlock) SetPadding(padding float32) *TextBlock {
	textBlock.textPadding = padding
	return textBlock
}

// GetPadding returns the padding between the text and the border.
func (textBlock *TextBlock) GetPadding() float32 {
	return textBlock.textPadding
}

// SetBorderWidth sets the border width.
func (textBlock *TextBlock) SetBorderWidth(borderWidth float32) *TextBlock {
	textBlock.borderWidth = borderWidth
	return textBlock
}

// GetBorderWidth returns the border width.
func (textBlock *TextBlock) GetBorderWidth() float32 {
	return textBlock.borderWidth
}

// SetBorderColor sets the border color as a 0xRRGGBB value. color.Transparent removes the border.
func (textBlock *TextBlock) SetBorderColor(c int32) *TextBlock {
	if c == color.Transparent {
		textBlock.borderColor = [3]float32{}
		textBlock.hasBorderColor = false
		return textBlock
	}
	return textBlock.SetBorderColorRGB(colorToRGB(c))
}

// SetBorderColorRGB sets the border color from the red, green and blue components, from 0.0 to 1.0.
func (textBlock *TextBlock) SetBorderColorRGB(borderColor [3]float32) *TextBlock {
	textBlock.borderColor = borderColor
	textBlock.hasBorderColor = true
	return textBlock
}

// GetBorderColor returns a copy of the border color, or nil if none was set.
func (textBlock *TextBlock) GetBorderColor() *[3]float32 {
	if !textBlock.hasBorderColor {
		return nil
	}
	borderColor := textBlock.borderColor
	return &borderColor
}

// SetLineSpacing sets the line spacing as a multiple of the font's body height.
func (textBlock *TextBlock) SetLineSpacing(lineSpacing float32) *TextBlock {
	textBlock.lineSpacing = lineSpacing
	return textBlock
}

// SetTextColorRGB sets the text color from the red, green and blue components, from 0.0 to 1.0.
func (textBlock *TextBlock) SetTextColorRGB(textColor [3]float32) *TextBlock {
	textBlock.textColor = textColor
	return textBlock
}

// SetTextColor sets the text color as a 0xRRGGBB value. color.Transparent leaves the text color unchanged.
func (textBlock *TextBlock) SetTextColor(c int32) *TextBlock {
	if c == color.Transparent {
		return textBlock
	}
	return textBlock.SetTextColorRGB(colorToRGB(c))
}

// GetTextColor returns the text color as red, green and blue components, from 0.0 to 1.0.
func (textBlock *TextBlock) GetTextColor() [3]float32 {
	return textBlock.textColor
}

// SetBackgroundColor sets the background color as a 0xRRGGBB value. color.Transparent removes the background.
func (textBlock *TextBlock) SetBackgroundColor(c int32) *TextBlock {
	if c == color.Transparent {
		textBlock.fillColor = [3]float32{}
		textBlock.hasFillColor = false
		return textBlock
	}
	return textBlock.SetBackgroundColorRGB(colorToRGB(c))
}

// SetBackgroundColorRGB sets the background color from the red, green and blue components, from 0.0 to 1.0.
func (textBlock *TextBlock) SetBackgroundColorRGB(fillColor [3]float32) *TextBlock {
	textBlock.fillColor = fillColor
	textBlock.hasFillColor = true
	return textBlock
}

// GetBackgroundColor returns a copy of the background color, or nil if none was set.
func (textBlock *TextBlock) GetBackgroundColor() *[3]float32 {
	if !textBlock.hasFillColor {
		return nil
	}
	fillColor := textBlock.fillColor
	return &fillColor
}

// SetTextAlignment sets the horizontal alignment of the text.
func (textBlock *TextBlock) SetTextAlignment(textAlignment alignment.Alignment) *TextBlock {
	textBlock.textAlignment = textAlignment
	return textBlock
}

// GetTextAlignment returns the horizontal alignment of the text.
func (textBlock *TextBlock) GetTextAlignment() alignment.Alignment {
	return textBlock.textAlignment
}

// SetVerticalAlignment sets the vertical alignment of the text in a block with
// a height: alignment.Top, the default, alignment.Center or alignment.Bottom.
func (textBlock *TextBlock) SetVerticalAlignment(verticalAlignment alignment.Alignment) *TextBlock {
	textBlock.verticalAlignment = verticalAlignment
	return textBlock
}

// GetVerticalAlignment returns the vertical alignment of the text.
func (textBlock *TextBlock) GetVerticalAlignment() alignment.Alignment {
	return textBlock.verticalAlignment
}

// SetStructureType sets the structure element type of this text block, for
// example structelem.P, the default, or structelem.H1 for a heading, as a
// tagged document, PDF/UA or a PDF/A of level A, tags it.
func (textBlock *TextBlock) SetStructureType(structureType structelem.StructElem) *TextBlock {
	textBlock.structureType = structureType
	return textBlock
}

// SetLanguage sets the language of the text, for example "he", "ar" or "fa",
// as a BCP 47 language tag. The text is marked with it, for screen readers and
// text extraction.
func (textBlock *TextBlock) SetLanguage(language string) *TextBlock {
	textBlock.language = language
	return textBlock
}

// SetRightToLeft sets whether the text is right to left, like Arabic and
// Hebrew text. Each paragraph is wrapped at the width in logical order, and
// each line is then reordered with Bidi reordering, which also shapes the
// Arabic letters, and aligned to the right, unless the text alignment is
// alignment.Center. Without it, each paragraph is right to left when its
// first letter is Arabic or Hebrew, and left to right otherwise.
func (textBlock *TextBlock) SetRightToLeft(rightToLeft bool) *TextBlock {
	textBlock.rightToLeft = rightToLeft
	textBlock.rightToLeftSet = true
	return textBlock
}

// SetShaper sets the text engine that shapes text such as Hindi or Khmer,
// which TextBlock draws as outlines: without it, the one of
// SetDefaultShaper, such as PDFjet's HarfBuzz module's.
func (textBlock *TextBlock) SetShaper(shaper Shaper) *TextBlock {
	textBlock.shaper = shaper
	textBlock.shapedLines = nil
	return textBlock
}

// paragraphRightToLeft tells whether the paragraph is right to left: as set
// with SetRightToLeft, else by its first letter, Arabic or Hebrew.
func (textBlock *TextBlock) paragraphRightToLeft(paragraph string) bool {
	if textBlock.rightToLeftSet {
		return textBlock.rightToLeft
	}
	for _, r := range paragraph {
		if isRightToLeftBlock(r) || isArabicBlock(r) {
			return true
		}
		if unicode.IsLetter(r) {
			return false
		}
	}
	return false
}

// appendShapedLines shapes the paragraph, as Hindi or Khmer, wrapped at the
// width, and appends its lines, drawn as outlines: the block's font for the
// text, its fallback font for the characters the font has not.
func (textBlock *TextBlock) appendShapedLines(
	textLines []*TextLine, paragraph string, textAreaWidth float32) []*TextLine {
	fonts := shapingFonts(textBlock.font, textBlock.fallbackFont)
	style := shapingStyle{textBlock.font, textBlock.fallbackFont, 0, textBlock.language}
	if textBlock.shapedStyle != style {
		textBlock.shapedLines = nil
		textBlock.shapedStyle = style
	}
	key := shapedKey{paragraph, textAreaWidth, textBlock.fontSize}
	lines, ok := textBlock.shapedLines[key]
	if !ok {
		var err error
		lines, err = shapeText(textBlock.shaper, fonts, textBlock.fontSize, textBlock.language, paragraph,
			textAreaWidth)
		if err != nil {
			if textBlock.shapeErr == nil {
				textBlock.shapeErr = err
			}
			return textLines
		}
		if textBlock.shapedLines == nil {
			textBlock.shapedLines = map[shapedKey][]ShapedLine{}
		}
		textBlock.shapedLines[key] = lines
	}
	for _, line := range lines {
		text := paragraph[line.Start:line.End]
		textLine := NewTextLine(textBlock.font, strings.TrimSpace(text))
		textLine.shaped = &shapedLine{line: line, text: text, fonts: fonts, size: textBlock.fontSize}
		textLines = append(textLines, textLine)
	}
	return textLines
}

// SetURIAction sets the URI opened when this text block is clicked.
func (textBlock *TextBlock) SetURIAction(uri string) *TextBlock {
	textBlock.uri = uri
	return textBlock
}

// SetHighlightColors sets the colors used to highlight keywords, matched ignoring case.
func (textBlock *TextBlock) SetHighlightColors(keywordHighlightColors map[string]int32) *TextBlock {
	textBlock.keywordHighlightColors = make(map[string]int32)
	for key, value := range keywordHighlightColors {
		textBlock.keywordHighlightColors[lowerAsJava(key)] = value
	}
	return textBlock
}

func (textBlock *TextBlock) getTextLines() []*TextLine {
	var textLines []*TextLine

	// The padding can be wider than the block, and a text area narrower than
	// nothing would break a word past its last character.
	var textAreaWidth = textBlock.textAreaWidth()
	// Like String.split in Java: the trailing empty lines are dropped, but an
	// empty text is one empty line.
	lines := strings.Split(strings.ReplaceAll(textBlock.textContent, "\r\n", "\n"), "\n")
	for len(lines) > 1 && lines[len(lines)-1] == "" {
		lines = lines[:len(lines)-1]
	}
	textBlock.shapeErr = nil
	// The direction of each paragraph, as wrapped: rightToLeft, the block's
	// as set, is the paragraph's while its lines are made
	blockRightToLeft := textBlock.rightToLeft
	defer func() { textBlock.rightToLeft = blockRightToLeft }()
	for _, line := range lines {
		if needsShaper(line) {
			textLines = textBlock.appendShapedLines(textLines, line, textAreaWidth)
			continue
		}
		textBlock.rightToLeft = textBlock.paragraphRightToLeft(line)
		if textBlock.rightToLeft {
			first := len(textLines)
			textLines = textBlock.appendRightToLeftLines(textLines, line, textAreaWidth)
			for _, textLine := range textLines[first:] {
				textLine.rightToLeft = true
			}
			continue
		}
		// A zero width space marks a place where the line may break in text
		// without spaces between its words, like Thai text. It is not drawn.
		text := strings.ReplaceAll(line, "\u200B", "")
		if textBlock.stringWidth(text) <= textAreaWidth {
			textLines = append(
				textLines,
				NewTextLine(textBlock.font, text))
		} else {
			// Thai text that has none is given one at each end of a word,
			// as ICU's dictionary of Thai finds them, when the line is to be
			// broken alone (ultra review, 22 November 2026)
			line = thaiWordBreaks(line)
			if isCJK(text) {
				var sb strings.Builder
				for _, ch := range text {
					if textBlock.stringWidth(sb.String()+string(ch)) <= textAreaWidth {
						sb.WriteRune(ch)
					} else {
						if sb.Len() > 0 { // Don't emit an empty line
							full := []rune(sb.String())
							end := cjkLineEnd(full, ch)
							textLines = append(
								textLines,
								NewTextLine(textBlock.font, string(full[:end])))
							sb.Reset()
							sb.WriteString(string(full[end:]))
						}
						sb.WriteRune(ch)
					}
				}
				if last := trimSpace(sb.String()); last != "" {
					textLines = append(textLines, NewTextLine(textBlock.font, last))
				}
			} else {
				var sb strings.Builder
				// The line is measured as it grows, a word at a time, by the
				// runs of the font, when it is drawn in the font alone: the
				// same width as the whole line measured again for each word,
				// which took most of the time of a text block (13 November
				// 2026).
				byRuns := textBlock.measuresByRuns(line)
				font := textBlock.font
				var sbRun, space textRun
				if byRuns {
					sbRun = font.run("")
					space = font.run(" ")
				}
				for _, token := range splitOnWhitespace(line) {
					// The words between the zero width spaces of a token are
					// joined with no space.
					words := strings.Split(token, "\u200B")
					for i, word := range words {
						separator := " "
						if i < len(words)-1 {
							separator = ""
						}
						for {
							var joined textRun
							width := float32(-1)
							if byRuns {
								joined = font.joinRuns(sbRun, font.run(word))
								width = font.runWidth(joined, textBlock.fontSize)
							}
							measured := width >= 0
							if !measured {
								width = textBlock.stringWidth(sb.String() + word)
							}
							if width <= textAreaWidth {
								sb.WriteString(word + separator)
								if byRuns {
									switch {
									case !measured:
										sbRun = font.run(sb.String())
									case separator != "":
										sbRun = font.joinRuns(joined, space)
									default:
										sbRun = joined
									}
								}
								break
							}
							// The word is broken at a soft hyphen, the line
							// ending with a hyphen, as far along as fits
							line := sb.String()
							if head, rest, ok := softHyphenBreak(word, textAreaWidth, func(head string) float32 {
								return textBlock.stringWidth(line + head)
							}); ok {
								textLines = append(textLines, NewTextLine(textBlock.font, line+head))
								sb.Reset()
								if byRuns {
									sbRun = font.run("")
								}
								word = rest
								continue
							}
							if sb.Len() > 0 {
								// Wrapped at a space, the line keeps it, drawn
								// but not measured; at a zero width space it
								// has none to keep.
								textLine := NewTextLine(textBlock.font, trimSpace(line))
								textLine.trailingSpace = strings.HasSuffix(line, " ")
								textLines = append(textLines, textLine)
								sb.Reset()
								if byRuns {
									sbRun = font.run("")
								}
								continue
							}
							// A word too wide for a line by itself is broken.
							var rest int
							textLines, rest = textBlock.appendBrokenWordLines(textLines, word, textAreaWidth)
							if rest < len(word) {
								sb.WriteString(word[rest:] + separator)
								if byRuns {
									sbRun = font.run(sb.String())
								}
							}
							break
						}
					}
				}
				if last := trimSpace(sb.String()); last != "" {
					textLines = append(textLines, NewTextLine(textBlock.font, last))
				}
			}
		}
	}

	return textLines
}

// appendBrokenWordLines appends the lines of a word too wide for a line by
// itself, broken between its characters, and returns the byte index of the
// rest of the word, which fits on a line. No line starts with a combining
// mark, or with a Thai or Lao vowel or sign written after its consonant, and
// none ends with a Thai or Lao vowel written before its consonant.
//
// Each line is found by measuring the word from the line's start to each
// character break until one does not fit, so a word of n characters is
// measured about n times a line's worth of characters, not n times itself:
// a word of 100,000 characters took 39 seconds when the rest of the word was
// measured before each line, and the prefix of the word copied to measure it.
// A right to left word is reordered and shaped once, whole (see shapedWord),
// so that each measurement is a subtraction: reordering the word up to each
// break took time that grew with the square of the word, 27 seconds for
// 16,000 Arabic letters.
func (textBlock *TextBlock) appendBrokenWordLines(
	textLines []*TextLine, word string, textAreaWidth float32) ([]*TextLine, int) {
	runes := []rune(word)
	// The byte index of each rune, and of the end of the word, so that the
	// word up to a rune is a slice of it, not a copy.
	offsets := make([]int, 0, len(runes)+1)
	for i := range word {
		offsets = append(offsets, i)
	}
	offsets = append(offsets, len(word))
	var shaped *shapedWord
	if textBlock.rightToLeft {
		shaped = textBlock.shapeWord(word)
	}
	// The width of the part of the word between two byte indexes, and a line
	// of it: a slice of a left to right word, a part of the shaped word of a
	// right to left one.
	width := func(from, to int) float32 {
		if shaped != nil {
			return shaped.width(from, to)
		}
		return textBlock.stringWidth(word[from:to])
	}
	line := func(from, to int) *TextLine {
		if shaped != nil {
			return NewTextLine(textBlock.font, shaped.text(from, to))
		}
		return NewTextLine(textBlock.font, word[from:to])
	}
	start := 0 // The rune index where the rest of the word starts
	for start < len(runes) {
		// Each line gets at least one character, however narrow the block.
		end := nextCharacterBreak(runes, start)
		next := end
		for next < len(runes) && width(offsets[start], offsets[next]) <= textAreaWidth {
			end = next
			next = nextCharacterBreak(runes, end)
		}
		if next == len(runes) && width(offsets[start], len(word)) <= textAreaWidth {
			break // The rest of the word fits on a line.
		}
		// A soft hyphen before the first break that does not fit is a better
		// place to break: the line ends there, with a hyphen, as far along as
		// fits, as TextFrame breaks each row. The rest of a word broken
		// between characters, and a right to left word, were never broken at
		// one (review of 12 October 2026, R17 and R18).
		if k := softHyphenLineEnd(runes, word, offsets, start, next, func(k int) float32 {
			if shaped != nil {
				return shaped.width(offsets[start], offsets[k]) + textBlock.stringWidth("-")
			}
			return textBlock.stringWidth(word[offsets[start]:offsets[k]] + "-")
		}, textAreaWidth); k != -1 {
			if shaped != nil {
				// The end of a right to left line is on its left.
				textLines = append(textLines, NewTextLine(textBlock.font, "-"+shaped.text(offsets[start], offsets[k])))
			} else {
				textLines = append(textLines, NewTextLine(textBlock.font, word[offsets[start]:offsets[k]]+"-"))
			}
			start = k + 1
			continue
		}
		textLines = append(textLines, line(offsets[start], offsets[end]))
		start = end
	}
	return textLines, offsets[start]
}

// softHyphenLineEnd returns the rune index of the last soft hyphen of the word
// between the start and the first break that does not fit, where a line from
// the start ends with a hyphen that fits, or -1 if there is none. As in
// softHyphenBreak, a soft hyphen with nothing but spaces before it, or with
// nothing after it, is no place to break.
func softHyphenLineEnd(
	runes []rune, word string, offsets []int, start, next int, hyphenated func(k int) float32, width float32) int {
	for k := min(next, len(runes)-2); k > start; k-- {
		if runes[k] != 0x00AD {
			continue
		}
		if trimSpace(strings.ReplaceAll(word[offsets[start]:offsets[k]], "\u00AD", "")) == "" {
			continue
		}
		if hyphenated(k) <= width {
			return k
		}
	}
	return -1
}

// shapedWord is a right to left word too wide for a line, reordered and
// shaped once, whole, so that a part of it is measured in constant time and
// made into a line in the time of its length. Its parts are parts of one
// word, shaped as one: the letter a line ends on keeps the form it has in the
// word. The width of a part is the sum of the widths of its characters, so it
// leaves out the kerning of a core font.
type shapedWord struct {
	chars  []rune    // The word in visual order, shaped
	order  []int     // The indexes of chars, in the order of the byte index each came from
	first  []int     // For each byte index of the word, where the chars from it start in order
	widths []float32 // The width of the chars before each position of order, summed
}

// shapeWord returns the word reordered and shaped once, whole.
func (textBlock *TextBlock) shapeWord(word string) *shapedWord {
	chars, origins := reorderVisuallyOrigins(word)
	// first[i] is how many chars came from before byte index i, so that the
	// chars from the bytes from one index to another are the positions of
	// order between the two.
	first := make([]int, len(word)+2)
	for _, origin := range origins {
		first[origin+1]++
	}
	for i := 1; i < len(first); i++ {
		first[i] += first[i-1]
	}
	order := make([]int, len(chars))
	next := append([]int(nil), first...)
	for k, origin := range origins {
		order[next[origin]] = k
		next[origin]++
	}
	widths := make([]float32, len(order)+1)
	for j, k := range order {
		widths[j+1] = widths[j] + textBlock.stringWidth(string(chars[k]))
	}
	return &shapedWord{chars: chars, order: order, first: first[:len(word)+1], widths: widths}
}

// width returns the width of the part of the word from one byte index to
// another.
func (shaped *shapedWord) width(from, to int) float32 {
	return shaped.widths[shaped.first[to]] - shaped.widths[shaped.first[from]]
}

// text returns the part of the word from one byte index to another, in
// visual order.
func (shaped *shapedWord) text(from, to int) string {
	positions := append([]int(nil), shaped.order[shaped.first[from]:shaped.first[to]]...)
	sort.Ints(positions)
	var result strings.Builder
	for _, k := range positions {
		result.WriteRune(shaped.chars[k])
	}
	return result.String()
}

// part returns the part of the text from the byte index on, reordered and
// shaped in the context of the whole text if the text is right to left.
func (textBlock *TextBlock) part(text string, from, to int) string {
	if textBlock.rightToLeft {
		return ReorderVisuallyPart(text, from, to)
	}
	return text[from:to]
}

// lineWidth returns the width of a line of text, measured after the line is
// reordered if the text is right to left.
func (textBlock *TextBlock) lineWidth(text string, from int) float32 {
	return textBlock.stringWidth(textBlock.part(text, from, len(text)))
}

// getFallbackFontSize returns the size the characters in the fallback font are
// drawn at.
func (textBlock *TextBlock) getFallbackFontSize() float32 {
	if textBlock.fallbackFontSize > 0.0 {
		return textBlock.fallbackFontSize
	}
	return textBlock.fontSize
}

// stringWidth returns the width of the text as it is drawn, with the characters
// the font has no glyph for in the fallback font.
func (textBlock *TextBlock) stringWidth(text string) float32 {
	return textBlock.font.stringWidthFBSizes(
		textBlock.fallbackFont, textBlock.fontSize, textBlock.getFallbackFontSize(), text)
}

// measuresByRuns returns true if the line is measured by the runs of the
// font: a font of whole font units, and every character of the line, and the
// space, drawn in the font, as stringWidth measures it then, in the font
// alone.
func (textBlock *TextBlock) measuresByRuns(line string) bool {
	font, fallback := textBlock.font, textBlock.fallbackFont
	if !font.measuresByRuns() {
		return false
	}
	// Words joined at a zero width space, with no space between them, may
	// make a ligature of the end of one and the start of the next
	if font.ligates() && strings.ContainsRune(line, '\u200B') {
		return false
	}
	// A line that needs shaping, a mark or a joiner anywhere in it, is drawn
	// with no ligatures, though a word of it alone would have them
	if font.ligates() && needsShaping(font, []rune(line)) {
		return false
	}
	if fallback == nil || fallback.isCJK || fallback == font {
		return true
	}
	// fontOf gives the font, not the fallback font, for the character,
	// wherever it is
	inFont := func(c rune) bool { return font.hasGlyph(c) || !fallback.hasGlyph(c) }
	if !inFont(' ') {
		return false
	}
	for _, c := range line {
		if !inFont(c) {
			return false
		}
	}
	return true
}

// newTextLine returns a line of text, reordered if the text is right to left.
func (textBlock *TextBlock) newTextLine(text string, from int) *TextLine {
	to := len(strings.TrimRightFunc(text, isJavaWhitespace))
	if to < from {
		to = from
	}
	return NewTextLine(textBlock.font, textBlock.part(text, from, to))
}

// softHyphenBreak returns the start of the word up to its last soft hyphen
// whose start, with a hyphen in place of the soft hyphen, is no wider than the
// width as measure measures it, that hyphen at its end, and the rest of the
// word after the soft hyphen: a line may break there, and only there is a
// soft hyphen drawn, as a hyphen (review of 11 October 2026, #21). A soft
// hyphen at the start or the end of the word is no place to break.
func softHyphenBreak(word string, width float32, measure func(string) float32) (head, rest string, ok bool) {
	const softHyphen = "\u00AD"
	// A soft hyphen past the start of the word that is wider than the width
	// has a start wider too: the word is looked at no further than that
	// start, found by doubling, so that a word broken into thousands of rows
	// is not searched, and measured, whole for each (16 times the time for
	// 4 times the word, in each port, review of 12 October 2026)
	end := len(word)
	for n := 64; n < len(word); n *= 2 {
		cut := n
		for cut < len(word) && !utf8.RuneStart(word[cut]) {
			cut++
		}
		if measure(word[:cut]) > width {
			end = cut
			break
		}
	}
	for i := strings.LastIndex(word[:end], softHyphen); i != -1; i = strings.LastIndex(word[:i], softHyphen) {
		if trimSpace(strings.ReplaceAll(word[:i], softHyphen, "")) == "" || i+len(softHyphen) == len(word) {
			continue
		}
		if head := word[:i] + "-"; measure(head) <= width {
			return head, word[i+len(softHyphen):], true
		}
	}
	return "", "", false
}

func nextCharacterBreak(runes []rune, i int) int {
	ch := runes[i]
	i++
	for isLeadingVowel(ch) && i < len(runes) {
		ch = runes[i]
		i++
	}
	for i < len(runes) && staysWithPrevious(runes[i]) {
		i++
	}
	return i
}

// isLeadingVowel returns true for the Thai and Lao vowels written before the
// consonant they follow in speech.
func isLeadingVowel(ch rune) bool {
	return (ch >= 0x0E40 && ch <= 0x0E44) || (ch >= 0x0EC0 && ch <= 0x0EC4)
}

// staysWithPrevious returns true for the combining marks, and the Thai and Lao
// vowels and signs written after a consonant, like SARA AA and MAI YAMOK, which
// do not start a line.
func staysWithPrevious(ch rune) bool {
	if ch == 0x200C || ch == 0x200D { // ZWNJ, ZWJ
		return true
	}
	return unicode.In(ch, unicode.Mn, unicode.Mc, unicode.Me) ||
		(ch >= 0x0E2F && ch <= 0x0E3A) || (ch >= 0x0E45 && ch <= 0x0E4E) ||
		(ch >= 0x0EAF && ch <= 0x0EBC) || (ch >= 0x0EC6 && ch <= 0x0ECE)
}

// appendRightToLeftLines wraps a paragraph of right to left text at the
// spaces between words and at its zero width spaces, and appends its lines in
// visual order. The paragraph is wrapped in logical order, so its first words
// go on the first line, and each line is measured after it is reordered, since
// the shaped Arabic letters differ in width from the letters they replace. A
// word too wide for a line by itself is broken between its characters.
func (textBlock *TextBlock) appendRightToLeftLines(
	textLines []*TextLine, paragraph string, textAreaWidth float32) []*TextLine {
	// sb holds the words of the line in logical order. When the line starts
	// with the rest of a word broken over the lines, sb holds the whole word
	// and from is the byte index where the rest starts: the part before it is
	// not drawn, but it is the context that gives the first letter of the
	// rest its joined form.
	var sb strings.Builder
	from := 0
	for _, token := range splitOnWhitespace(paragraph) {
		// The words between the zero width spaces of a token are joined with no
		// space.
		words := strings.Split(token, "\u200B")
		for i, word := range words {
			separator := " "
			if i < len(words)-1 {
				separator = ""
			}
			for {
				if textBlock.lineWidth(sb.String()+word, from) <= textAreaWidth {
					sb.WriteString(word + separator)
					break
				}
				// The word is broken at a soft hyphen, the line ending with a
				// hyphen, as far along as fits, as in left to right text: it
				// was cut between two characters (review of 12 October 2026,
				// R17)
				line := sb.String()
				if head, rest, ok := softHyphenBreak(word, textAreaWidth, func(head string) float32 {
					return textBlock.lineWidth(line+head, from)
				}); ok {
					textLines = append(textLines, textBlock.newTextLine(line+head, from))
					sb.Reset()
					from = 0
					word = rest
					continue
				}
				if sb.Len() > from {
					textLines = append(textLines, textBlock.newTextLine(line, from))
					sb.Reset()
					from = 0
					continue
				}
				// A word too wide for a line by itself is broken.
				var rest int
				textLines, rest = textBlock.appendBrokenWordLines(textLines, word, textAreaWidth)
				if rest < len(word) {
					sb.WriteString(word + separator)
					from = rest
				}
				break
			}
		}
	}
	// The last line, unless a word broken between its characters ended it,
	// as it does in a block with no room for text (a padding of half its
	// width or more), which drew an empty line under the text
	if sb.Len() > from {
		textLines = append(textLines, textBlock.newTextLine(sb.String(), from))
	}
	return textLines
}

// SetUnderline underlines the text of this text block.
func (textBlock *TextBlock) SetUnderline(underline bool) *TextBlock {
	textBlock.underline = underline
	return textBlock
}

// GetUnderline returns whether the text is underlined.
func (textBlock *TextBlock) GetUnderline() bool {
	return textBlock.underline
}

// SetStrikeout strikes out the text of this text block.
func (textBlock *TextBlock) SetStrikeout(strikeout bool) *TextBlock {
	textBlock.strikeout = strikeout
	return textBlock
}

// GetStrikeout returns whether the text is struck out.
func (textBlock *TextBlock) GetStrikeout() bool {
	return textBlock.strikeout
}

// textAreaWidth returns the width the text is laid out in, never narrower than nothing.
func (textBlock *TextBlock) textAreaWidth() float32 {
	textAreaWidth := textBlock.width - float32(2*textBlock.textPadding)
	if textAreaWidth < 0.0 {
		return 0.0
	}
	return textAreaWidth
}

func (textBlock *TextBlock) underlineText(textLines []*TextLine) {
	for _, textLine := range textLines {
		textLine.underline = true
	}
}

func (textBlock *TextBlock) strikeoutText(textLines []*TextLine) {
	for _, textLine := range textLines {
		textLine.strikeout = true
	}
}

// linesThatFit returns the lines that fit in the height: all of them when the
// block has no height, else the first lines, with the last of them ending in
// "...".
func (textBlock *TextBlock) linesThatFit(textLines []*TextLine, leading float32) []*TextLine {
	if leading <= 0 {
		return textLines // Lines that take no height all fit
	}
	fit := saturatingInt((textBlock.height - float32(2*textBlock.textPadding)) / leading)
	if fit < 1 {
		fit = 1 // At least one line is drawn
	}
	if fit >= len(textLines) {
		return textLines
	}
	lines := make([]*TextLine, fit)
	copy(lines, textLines)
	if lines[fit-1].shaped != nil {
		return lines // Glyphs drawn as outlines, cut where the height ends
	}
	last := []rune(lines[fit-1].text)
	// A line of right to left text is kept in the order it is drawn, so its
	// end, where it is cut and the "..." goes, is at its left: cut at its
	// right, the start of the line was lost and the "..." came first in the
	// reading (review of 11 October 2026, #7)
	if lines[fit-1].rightToLeft {
		if len(last) > 3 {
			last = last[3:]
		}
		lines[fit-1] = NewTextLine(textBlock.font, "..."+string(last))
		lines[fit-1].rightToLeft = true
		return lines
	}
	if len(last) > 3 {
		last = last[:len(last)-3]
	}
	lines[fit-1] = NewTextLine(textBlock.font, string(last)+"...")
	return lines
}

// rightAlignText sets the offsets from the left edge of the text, inside the
// padding.
func (textBlock *TextBlock) rightAlignText(textLines []*TextLine) {
	textAreaWidth := textBlock.textAreaWidth()
	for _, textLine := range textLines {
		// A line wider than the block, as a word a shaper cannot break,
		// starts at its left side, as with Left, and overflows to the right
		textLine.xOffset = max(0, textAreaWidth-textBlock.widthOf(textLine))
	}
}

// widthOf returns the width of a line of the block: of its glyphs, for one a
// shaper shaped, else of its text.
func (textBlock *TextBlock) widthOf(textLine *TextLine) float32 {
	if textLine.shaped != nil {
		return textLine.shaped.line.Width
	}
	return textBlock.stringWidth(textLine.text)
}

// centerText sets the offsets from the left edge of the text, inside the
// padding.
func (textBlock *TextBlock) centerText(textLines []*TextLine) {
	textAreaWidth := textBlock.textAreaWidth()
	for _, textLine := range textLines {
		textLine.xOffset = max(0, float32((textAreaWidth-textBlock.widthOf(textLine))/2.0))
	}
}

// layout returns the lines of this text block as DrawOn draws them, aligned
// and decorated, the top of the first line, the leading and the height of the
// block. The layout of the TypeScript preview in pdfjet-forms follows it, and
// is checked against it: textblock_layout_test.go writes it for that check.
func (textBlock *TextBlock) layout() (textLines []*TextLine, yText, leading, blockHeight float32) {
	ascent := textBlock.font.GetAscent(textBlock.fontSize)
	descent := textBlock.font.GetDescent(textBlock.fontSize)
	leading = float32((ascent + descent + textBlock.font.GetLineGap(textBlock.fontSize)) * textBlock.lineSpacing)
	textLines = textBlock.getTextLines()
	blockHeight = float32(float32(len(textLines))*leading) + float32(2*textBlock.textPadding)
	yText = textBlock.y + textBlock.textPadding
	if textBlock.height > 0.0 {
		// The block is as tall as set; the lines that do not fit are cut
		textLines = textBlock.linesThatFit(textLines, leading)
		blockHeight = textBlock.height
		textHeight := float32(float32(len(textLines)) * leading)
		if textBlock.verticalAlignment == alignment.Center {
			yText = textBlock.y + float32((textBlock.height-textHeight)/2.0)
		} else if textBlock.verticalAlignment == alignment.Bottom {
			yText = textBlock.y + textBlock.height - textBlock.textPadding - textHeight
		}
	}

	switch {
	case textBlock.textAlignment == alignment.Center:
		textBlock.centerText(textLines)
	case textBlock.textAlignment == alignment.Right:
		textBlock.rightAlignText(textLines)
	default:
		// The lines of right to left paragraphs, aligned to the right
		var rightToLeft []*TextLine
		for _, textLine := range textLines {
			if textLine.rightToLeft {
				rightToLeft = append(rightToLeft, textLine)
			}
		}
		textBlock.rightAlignText(rightToLeft)
	}
	if textBlock.underline {
		textBlock.underlineText(textLines)
	}
	if textBlock.strikeout {
		textBlock.strikeoutText(textLines)
	}
	return textLines, yText, leading, blockHeight
}

// textBlockValignMessage is the message of a vertical alignment that is not
// one, the same in the four ports.
const textBlockValignMessage = "The vertical alignment of a text block is top, center or bottom."

// DrawOn draws this text block on the specified page and returns the x and y
// coordinates of its bottom right corner.
func (textBlock *TextBlock) DrawOn(page *Page) [2]float32 {
	textLines, yText, leading, blockHeight := textBlock.layout()
	if page == nil {
		return [2]float32{textBlock.x + textBlock.width, textBlock.y + blockHeight}
	}
	// A vertical alignment that is not one, as alignment.Right, was taken as
	// Top without a word: refused, as a cell's is, Complete failing with the
	// message (GitHub Discussion #5)
	switch textBlock.verticalAlignment {
	case alignment.Top, alignment.Center, alignment.Bottom:
	default:
		page.pdf.fail(textBlockValignMessage)
		return [2]float32{textBlock.x + textBlock.width, textBlock.y + blockHeight}
	}
	// A width of NaN drew a character on each line, and gave NaN as the
	// corner (review of 17 October 2026)
	if w := float64(textBlock.width); math.IsNaN(w) || math.IsInf(w, 0) {
		page.pdf.fail("The width of a text block is a finite number.")
		return [2]float32{textBlock.x + textBlock.width, textBlock.y + blockHeight}
	}

	// Text such as Hindi that could not be shaped, as with no shaper, fails
	// the document, saying why
	if textBlock.shapeErr != nil {
		page.pdf.fail(textBlock.shapeErr.Error())
		return [2]float32{textBlock.x + textBlock.width, textBlock.y + blockHeight}
	}

	page.SaveGraphicsState()

	if textBlock.hasBorderColor || textBlock.hasFillColor {
		rect := NewRect(textBlock.x, textBlock.y, textBlock.width, blockHeight)
		rect.SetCornerRadius(textBlock.borderCornerRadius)
		if textBlock.hasBorderColor {
			rect.SetBorderColorRGB(textBlock.borderColor)
			rect.SetBorderWidth(textBlock.borderWidth)
		}
		if textBlock.hasFillColor {
			rect.SetFillColorRGB(textBlock.fillColor)
		}
		rect.DrawOn(page)
	}

	page.noteHeading(textBlock.structureType, textBlock.textContent, textBlock.x, textBlock.y)
	page.AddBDC(textBlock.structureType, textBlock.language, textBlock.textContent, "")
	page.drawTextBlock(
		textBlock.font,
		textBlock.fallbackFont,
		textBlock.fontSize,
		textBlock.getFallbackFontSize(),
		textLines,
		textBlock.x+textBlock.textPadding,
		yText,
		leading,
		textBlock.textColor,
		textBlock.keywordHighlightColors,
		textBlock.language)
	page.AddEMC()

	page.RestoreGraphicsState()

	if textBlock.uri != "" {
		page.addAnnotation(newLinkAnnotation(textBlock.x, textBlock.y, textBlock.x+textBlock.width,
			textBlock.y+blockHeight,
			textBlock.uri, "", "", "", "", nil))
	}

	return [2]float32{textBlock.x + textBlock.width, textBlock.y + blockHeight}
}
