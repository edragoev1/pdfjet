// corefontfiles.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"strings"

	"github.com/edragoev1/pdfjet/v9/src/corefont"
)

// The fonts the 14 standard fonts are drawn in. PDF 2.0 deprecates the
// standard fonts that are named and not embedded, and PDF/A and PDF/UA refuse
// them. Arimo, Tinos and Cousine have the widths of the three for the letters,
// the digits and nearly all signs of Western European text, so that the lines
// of a program that names a standard font break where they did. The two fonts
// of PDFjetSymbols are made of the glyphs of Noto fonts, by
// util/make-symbol-fonts.py, and have the characters of Symbol and
// ZapfDingbats with their widths.

// coreFontFiles are the files of the fonts PDFjet carries, Family/File, that
// the standard fonts are drawn in, by the names of the standard fonts.
var coreFontFiles = map[string]string{
	"Helvetica":             "Arimo/Arimo-Regular.otf",
	"Helvetica-Bold":        "Arimo/Arimo-Bold.otf",
	"Helvetica-Oblique":     "Arimo/Arimo-Italic.otf",
	"Helvetica-BoldOblique": "Arimo/Arimo-BoldItalic.otf",
	"Times-Roman":           "Tinos/Tinos-Regular.otf",
	"Times-Bold":            "Tinos/Tinos-Bold.otf",
	"Times-Italic":          "Tinos/Tinos-Italic.otf",
	"Times-BoldItalic":      "Tinos/Tinos-BoldItalic.otf",
	"Courier":               "Cousine/Cousine-Regular.otf",
	"Courier-Bold":          "Cousine/Cousine-Bold.otf",
	"Courier-Oblique":       "Cousine/Cousine-Italic.otf",
	"Courier-BoldOblique":   "Cousine/Cousine-BoldItalic.otf",
	"Symbol":                "PDFjetSymbols/PDFjetSymbols-Regular.otf",
	"ZapfDingbats":          "PDFjetSymbols/PDFjetSymbols-Dingbats.otf",
}

// symbolCodes and dingbatCodes are the characters of the codes 32 to 255 of
// Symbol and ZapfDingbats (ISO 32000-1, D.5 and D.6), a space for a code that
// has none. Symbol has the straight phi, U+03D5, at "f" and the curly one at
// "j", and the signs of copyright, registration and trademark twice, with
// serifs and without, which are one glyph here.
var symbolCodes = []rune("" +
	" !∀#∃%&∋()∗+,−./0123456789:;<=>?" +
	"≅ΑΒΧΔΕΦΓΗΙϑΚΛΜΝΟΠΘΡΣΤΥςΩΞΨΖ[∴]⊥_" +
	"‾αβχδεϕγηιφκλμνοπθρστυϖωξψζ{|}∼ " +
	"                                " +
	"€ϒ′≤⁄∞ƒ♣♦♥♠↔←↑→↓°±″≥×∝∂•÷≠≡≈…⏐⎯↵" +
	"ℵℑℜ℘⊗⊕∅∩∪⊃⊇⊄⊂⊆∈∉∠∇®©™∏√⋅¬∧∨⇔⇐⇑⇒⇓" +
	"◊⟨®©™∑⎛⎜⎝⎡⎢⎣⎧⎨⎩⎪ ⟩∫⌠⎮⌡⎞⎟⎠⎤⎥⎦⎫⎬⎭ ")

var dingbatCodes = []rune("" +
	" ✁✂✃✄☎✆✇✈✉☛☞✌✍✎✏✐✑✒✓✔✕✖✗✘✙✚✛✜✝✞✟" +
	"✠✡✢✣✤✥✦✧★✩✪✫✬✭✮✯✰✱✲✳✴✵✶✷✸✹✺✻✼✽✾✿" +
	"❀❁❂❃❄❅❆❇❈❉❊❋●❍■❏❐❑❒▲▼◆❖◗❘❙❚❛❜❝❞ " +
	"❨❩❪❫❬❭❮❯❰❱❲❳❴❵                  " +
	" ❡❢❣❤❥❦❧♣♦♥♠①②③④⑤⑥⑦⑧⑨⑩❶❷❸❹❺❻❼❽❾❿" +
	"➀➁➂➃➄➅➆➇➈➉➊➋➌➍➎➏➐➑➒➓➔→↔↕➘➙➚➛➜➝➞➟" +
	"➠➡➢➣➤➥➦➧➨➩➪➫➬➭➮➯ ➱➲➳➴➵➶➷➸➹➺➻➼➽➾ ")

// charOf returns the character the font draws for the character of a text: of
// Symbol and ZapfDingbats, whose text is written in their codes, "a" for α, that
// of the code, and any other character as it is.
func (font *Font) charOf(c rune) rune {
	if font.codes != nil && c >= 32 && c <= 255 {
		return font.codes[c-32]
	}
	return c
}

// charsOf returns the characters the font draws for the text, see charOf. A text
// is given to it once: a character it returns, as × of Symbol, can be a code too.
func (font *Font) charsOf(text string) string {
	if font.codes == nil {
		return text
	}
	return strings.Map(font.charOf, text)
}

// newEmbeddedCoreFont returns the font for the standard font, and
// adds it to the PDF.
func newEmbeddedCoreFont(pdf *PDF, coreFont *corefont.CoreFont) *Font {
	for _, f := range pdf.fonts {
		if f.coreName == coreFont.Name && f.program != nil {
			font := f.sameCoreFont(coreFont)
			pdf.fonts = append(pdf.fonts, font)
			return font
		}
	}
	file := coreFontFiles[coreFont.Name]
	font := new(Font)
	font.pdf = pdf
	registerOpenTypeFont(pdf, font, coreFontData(coreFont, file))
	font.fontPath = file
	font.setCoreFont(coreFont)
	return font
}

// newEmbeddedCoreFontForObjects returns the font for the standard font, and adds it to the objects of an existing PDF, once for all its pages.
func newEmbeddedCoreFontForObjects(objects *[]*PDFobj, coreFont *corefont.CoreFont) *Font {
	for _, obj := range *objects {
		if obj.font != nil && obj.font.coreName == coreFont.Name {
			return obj.font.sameCoreFont(coreFont)
		}
	}
	file := coreFontFiles[coreFont.Name]
	font := new(Font)
	addOpenTypeFontToObjects(objects, font, coreFontData(coreFont, file))
	font.fontPath = file
	font.setCoreFont(coreFont)
	return font
}

// coreFontData reads the font the standard font is drawn in.
func coreFontData(coreFont *corefont.CoreFont, file string) []byte {
	buf := bundledFontData(file)
	if buf == nil {
		where := "is not in resources/fonts nor in the library"
		if bundledFontsLeftOut() {
			where = "is not there: the program is built with the tag pdfjet_nofonts, without the fonts PDFjet " +
				"carries; use a font file of your own"
		}
		panic(coreFont.Name + " is drawn in the font " + file + ", which " + where)
	}
	return buf
}

// sameCoreFont returns another font of the standard font, at the default size,
// that shares what was read from the file and the font object of the PDF: a
// program that makes a font for each cell of a table reads the file once.
func (font *Font) sameCoreFont(coreFont *corefont.CoreFont) *Font {
	same := *font
	same.asciiPlain = [95]bool{}
	same.kernPairs = false
	same.ligaturesOn = false
	same.referenced = false
	same.drawnAsOutlines = false
	same.setCoreFont(coreFont)
	return &same
}

// setCoreFont gives the font the ascent, the descent, the line gap and the
// underline of the standard font, so that the lines and boxes of a program that names it stay
// where they were, and the default size.
func (font *Font) setCoreFont(coreFont *corefont.CoreFont) {
	font.coreName = coreFont.Name
	font.verticalUnits = 1000
	font.fontAscent = coreFont.BBoxURy
	font.fontDescent = coreFont.BBoxLLy
	font.fontLineGap = 0 // The standard fonts have none
	font.fontUnderlinePosition = coreFont.UnderlinePosition
	font.fontUnderlineThickness = coreFont.UnderlineThickness
	switch coreFont.Name {
	case "Symbol":
		font.codes = symbolCodes
	case "ZapfDingbats":
		font.codes = dingbatCodes
	}
	font.SetSize(defaultFontSize)
}
