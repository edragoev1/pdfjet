// corefontfiles_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"strconv"
	"strings"
	"testing"

	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/corefont"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// The twelve standard fonts of text, with the font each is drawn in and the sum
// of the widths of the characters U+0020 to U+007E in the standard font, from
// its Adobe Font Metrics file.
var testCoreFonts = []struct {
	font  *corefont.CoreFont
	name  string
	width float32
}{
	{corefont.Helvetica(), "Arimo-Regular", 50058},
	{corefont.HelveticaBold(), "Arimo-Bold", 52367},
	{corefont.HelveticaOblique(), "Arimo-Italic", 50058},
	{corefont.HelveticaBoldOblique(), "Arimo-BoldItalic", 52367},
	{corefont.TimesRoman(), "Tinos-Regular", 48458},
	{corefont.TimesBold(), "Tinos-Bold", 50845},
	{corefont.TimesItalic(), "Tinos-Italic", 47816},
	{corefont.TimesBoldItalic(), "Tinos-BoldItalic", 48863},
	{corefont.Courier(), "Cousine-Regular", 57000},
	{corefont.CourierBold(), "Cousine-Bold", 57000},
	{corefont.CourierOblique(), "Cousine-Italic", 57000},
	{corefont.CourierBoldOblique(), "Cousine-BoldItalic", 57000},
}

func TestCoreFontsAreDrawnInEmbeddedFontsAsWide(t *testing.T) {
	doc := testNewDoc()
	doc.pdf.SetCompliance(compliance.PDF_A_3A_UA_1).SetTitle("Test")
	page := NewPage(doc.pdf, letter.Portrait())
	ascii := ""
	for c := ' '; c <= '~'; c++ {
		ascii += string(c)
	}
	for i, c := range testCoreFonts {
		font := NewCoreFont(doc.pdf, c.font)
		if font.GetName() != c.name {
			t.Errorf("%s is drawn in %s, not %s", c.font.Name, font.GetName(), c.name)
		}
		// Each width is rounded to its own units per em, 1000 and 2048
		testNear(t, c.font.Name+": the width", c.width, font.StringWidth(1000, ascii), 10)
		// The measures up and down are those of the standard font exactly
		testNear(t, c.font.Name+": the ascent", float32(c.font.BBoxURy), font.GetAscent(1000), 0)
		testNear(t, c.font.Name+": the descent", float32(-c.font.BBoxLLy), font.GetDescent(1000), 0)
		testNear(t, c.font.Name+": the line gap", 0, font.GetLineGap(1000), 0)
		testNear(t, c.font.Name+": the underline", float32(c.font.UnderlineThickness),
			font.GetUnderlineThickness(1000), 0)
		NewTextLine(font, "Hamburg").SetLocation(50, float32(50+20*i)).DrawOn(page)
	}
	raw := string(doc.complete())
	if n := strings.Count(raw, "/Subtype /CIDFontType0C"); n != 12 {
		t.Errorf("%d fonts embedded, not 12", n)
	}
	if strings.Contains(raw, "/Type1\n") {
		t.Error("a font is not embedded")
	}
}

// A program that makes a font for each text has one font in its PDF, and each
// of the fonts keeps its own size, kerning and ligatures.
func TestCoreFontsOfOneNameAreOneFontOfThePDF(t *testing.T) {
	doc := testNewDoc()
	page := NewPage(doc.pdf, letter.Portrait())
	first := testHelvetica(doc.pdf).SetSize(20).SetKernPairs(true)
	first.SetLigatures(true)
	for i := 0; i < 30; i++ {
		font := testHelvetica(doc.pdf)
		if font.GetSize() != 12 || font.kernPairs || font.ligaturesOn || font.objNumber != first.objNumber {
			t.Fatal("a new font is not as a new font is")
		}
		NewTextLine(font, string(rune('A'+i%26))).SetLocation(50, float32(50+20*i)).DrawOn(page)
	}
	if first.GetSize() != 20 || !first.kernPairs {
		t.Error("the first font was changed")
	}
	if n := strings.Count(string(doc.complete()), "/Subtype /CIDFontType0C"); n != 1 {
		t.Errorf("%d fonts embedded, not 1", n)
	}
}

// Each page of an existing PDF that Helvetica is added to has it, embedded
// once, with the glyphs of the text of all the pages.
func TestCoreFontAddedToThePagesOfAnExistingPDFIsEmbeddedOnce(t *testing.T) {
	old := testNewDoc()
	for i := 0; i < 3; i++ {
		page := NewPage(old.pdf, letter.Portrait())
		NewTextLine(testPlexSans(old.pdf), "Old").SetLocation(50, 50).DrawOn(page)
	}
	doc := testNewDoc()
	objects, err := doc.pdf.Read(old.complete())
	if err != nil {
		t.Fatal(err)
	}
	for i, obj := range doc.pdf.GetPageObjects(objects) {
		page := NewPageFromObject(doc.pdf, obj)
		font := page.AddCoreFontResource(corefont.Helvetica(), &objects)
		NewTextLine(font, "New "+string(rune('1'+i))).SetLocation(50, 90).DrawOn(page)
		page.Complete(&objects)
	}
	doc.pdf.AddObjects(objects)
	again := testNewDoc()
	read, err := again.pdf.Read(doc.complete())
	if err != nil {
		t.Fatal(err)
	}
	fonts := 0
	for _, obj := range read {
		if obj.GetValue("/Type") == "/Font" && obj.GetValue("/Subtype") == "/Type0" &&
			strings.HasSuffix(obj.GetValue("/BaseFont"), "+Arimo-Regular") {
			fonts++
		}
	}
	if fonts != 1 {
		t.Errorf("%d fonts of Helvetica, not 1", fonts)
	}
}

func TestAStandardFontIsAddedToAPageThatHasOneOfItsName(t *testing.T) {
	for _, coreFont := range []*corefont.CoreFont{corefont.Helvetica(), corefont.Symbol()} {
		id := strings.ToUpper(coreFont.Name)
		for _, fonts := range []string{"<< /" + id + " 4 0 R >>", "5 0 R"} {
			objects := testRead(t, testPDFWithObjects("<< /Type /Catalog /Pages 2 0 R >>",
				"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
				"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font "+fonts+" >> >>",
				"<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>",
				"<< /"+id+" 4 0 R >>"))
			doc := testNewDoc()
			pageObj := doc.pdf.GetPageObjects(objects)[0]
			page := NewPageFromObject(doc.pdf, pageObj)
			font := page.AddCoreFontResource(coreFont, &objects)
			page.AddFontResource(font, &objects)
			NewTextLine(font, "abc").SetLocation(50, 50).DrawOn(page)
			if content := testContent(page); !strings.Contains(content, "/"+id+"_2 12 Tf") {
				t.Errorf("%s %s: content %q", id, fonts, content)
			}
			dict := strings.Join(pageObj.dict, " ")
			if fonts == "5 0 R" {
				dict = strings.Join(objects[4].dict, " ")
			}
			if strings.Count(dict, "/"+id+"_2 "+strconv.Itoa(font.objNumber)+" 0 R") != 1 ||
				strings.Count(dict, "/"+id+" 4 0 R") != 1 {
				t.Errorf("%s: %q", id, dict)
			}
			// The font again is the same font, with the same name
			again := page.AddCoreFontResource(coreFont, &objects)
			if again.fontID != font.fontID || again.objNumber != font.objNumber {
				t.Errorf("%s: again %s", id, again.fontID)
			}
		}
	}
}

// Symbol and ZapfDingbats are drawn in the fonts of PDFjetSymbols: the codes a
// text of them is written in give the glyphs of the characters, as wide as in the
// Adobe Font Metrics files, and so do the characters, and both copy as them.
func TestSymbolAndZapfDingbatsAreDrawnInEmbeddedFonts(t *testing.T) {
	for _, c := range []struct {
		font       *corefont.CoreFont
		name       string
		codes      string // As a program writes them
		characters string // What they are
		width      float32
	}{
		{corefont.Symbol(), "PDFjetSymbols-Regular", "abc \u00b4\u00b8\u00d7\u00d8\u00ad\u00e5", "αβχ ×÷⋅¬↑∑",
			631 + 549 + 549 + 250 + 549 + 549 + 250 + 713 + 603 + 713},
		{corefont.ZapfDingbats(), "PDFjetSymbols-Dingbats", "34 \u0080\u00ad\u00ac\u00fe", "✓✔ ❨②①➾",
			755 + 846 + 278 + 390 + 788 + 788 + 918},
	} {
		for _, text := range []string{c.codes, c.characters} {
			if text == c.characters && c.font.Name == "Symbol" {
				// × ÷ ¬ are codes of other characters
				text = "αβχ ⋅↑∑"
				c.width -= 549 + 549 + 713
				c.characters = text
			}
			doc := testNewDoc()
			doc.pdf.SetCompliance(compliance.PDF_A_3A_UA_1).SetTitle("Test")
			font := NewCoreFont(doc.pdf, c.font)
			if font.GetName() != c.name {
				t.Errorf("%s is drawn in %s", c.font.Name, font.GetName())
			}
			testNear(t, c.font.Name+": the width", c.width, font.StringWidth(1000, text), 0.01)
			testNear(t, c.font.Name+": the ascent", float32(c.font.BBoxURy), font.GetAscent(1000), 0)
			testNear(t, c.font.Name+": the descent", float32(-c.font.BBoxLLy), font.GetDescent(1000), 0)
			count := len([]rune(text))
			if n := font.GetFitChars(text, font.StringWidth(font.size, text)); n != count {
				t.Errorf("%s: %d of %d characters fit", c.font.Name, n, count)
			}
			page := NewPage(doc.pdf, letter.Portrait())
			NewTextLine(font, text).SetLocation(50, 50).DrawOn(page)
			NewStamp(doc.pdf).SetSize(100, 50).DrawText(font, 12, 5, 20, text).Complete()
			if content := testContent(page); strings.Contains(content, "/ActualText") || strings.Contains(content, "<0000") {
				t.Errorf("%s: content %q", c.font.Name, content)
			}
			raw := doc.complete()
			values := testToUnicodeValues(testRead(t, raw))
			for _, char := range c.characters {
				if !values[strings.ToUpper(unicodeHex(char))] {
					t.Errorf("%s: %q does not copy as %q", c.font.Name, text, char)
				}
			}
			if strings.Contains(string(raw), "/Type1\n") {
				t.Errorf("%s is not embedded", c.font.Name)
			}
		}
	}
}

// Every code of the two fonts has a character that the font has.
func TestEveryCodeOfSymbolAndZapfDingbatsHasAGlyph(t *testing.T) {
	for _, coreFont := range []*corefont.CoreFont{corefont.Symbol(), corefont.ZapfDingbats()} {
		font := NewCoreFont(testNewDoc().pdf, coreFont)
		if len(font.codes) != 224 {
			t.Fatalf("%s: %d codes, not 224", coreFont.Name, len(font.codes))
		}
		for i, c := range font.codes {
			if font.lacks(c) || !font.hasGlyph(rune(32+i)) {
				t.Errorf("%s: no glyph for the code %d", coreFont.Name, 32+i)
			}
		}
	}
}
