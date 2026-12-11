// font_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bytes"
	"errors"
	"fmt"
	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"io/fs"
	"math"
	"regexp"
	"strings"
	"testing"

	"github.com/edragoev1/pdfjet/v9/src/cjkfont"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

func TestFontCoreFontWidthsComeFromTheAfmMetrics(t *testing.T) {
	font := testHelvetica(testNewPDF())
	if font.GetName() != "Helvetica" {
		t.Errorf("name %q", font.GetName())
	}
	testNear(t, "size", 12, font.GetSize(), 0)
	// H 722, e 556, l 222, l 222, o 556 in 1/1000 em.
	testNear(t, "Hello at 12", 27.336, font.StringWidth(12, "Hello"), 0.001)
	font.SetSize(24)
	testNear(t, "Hello at 24", 54.672, font.StringWidth(font.GetSize(), "Hello"), 0.001)
}

func TestFontTheWidthOfNoTextIsZero(t *testing.T) {
	// A Go string cannot be nil; the empty string is no text.
	testNear(t, "width", 0, testHelvetica(testNewPDF()).StringWidth(12, ""), 0)
}

func TestFontKerningPairsNarrowTheText(t *testing.T) {
	font := testHelvetica(testNewPDF())
	testNear(t, "without kerning", 16.008, font.StringWidth(12, "AV"), 0.001)
	font.SetKernPairs(true)
	// KPX A V -70
	testNear(t, "with kerning", 15.168, font.StringWidth(12, "AV"), 0.001)
}

func TestFontCoreFontVerticalMetrics(t *testing.T) {
	font := testHelvetica(testNewPDF())
	testNear(t, "ascent", 11.172, font.GetAscent(12), 0.001)
	testNear(t, "descent", 2.7, font.GetDescent(12), 0.001)
	testNear(t, "body height", 13.872, font.GetBodyHeight(12), 0.001)
}

// The text StringWidth measures fits whole in its width, and not in the width
// one float below it: GetFitChars scaled the width into font units, where it
// was rounded below their sum at times, and the last character did not fit,
// one string in a hundred (the ligature fuzzing of 11 December 2026). Each of
// these did not, in a font of each kind.
func TestFontTheTextFitsWholeInTheWidthStringWidthMeasures(t *testing.T) {
	pdf := testNewPDF()
	serif := NewFont(pdf, bytes.NewReader(testFontBytes(t, testSerifFont))).SetLigatures(true)
	serif.SetSize(9.5)
	plex := NewFont(pdf, bytes.NewReader(testFontBytes(t, testPlexFont)))
	plex.SetSize(9.5)
	helvetica := testHelvetica(pdf)
	helvetica.SetSize(10.3)
	cjk := NewCJKFont(pdf, cjkfont.AdobeMingStdLight)
	cjk.SetSize(1.11)
	fonts := []*Font{serif, serif, plex, plex, helvetica, cjk}
	texts := []string{"aj", "TAt", "Vi", "Tl", " AA", "一一一一一一一一一一一一一一一"}
	for i, text := range texts {
		n := len([]rune(text))
		width := fonts[i].StringWidth(fonts[i].size, text)
		if got := fonts[i].GetFitChars(text, width); got != n {
			t.Errorf("%q at its width %v: %d fit, not %d", text, width, got, n)
		}
		less := math.Nextafter32(width, float32(math.Inf(-1)))
		if got := fonts[i].GetFitChars(text, less); got != n-1 {
			t.Errorf("%q at %v: %d fit, not %d", text, less, got, n-1)
		}
	}
}

func TestFontGetFitCharsCountsTheCharactersThatFit(t *testing.T) {
	if got := testHelvetica(testNewPDF()).GetFitChars("Hello world", 30); got != 5 {
		t.Errorf("got %d", got)
	}
}

func TestFontEveryCjkCharacterIsOneEmWideAndSurrogatePairsCountOnce(t *testing.T) {
	font := NewCJKFont(testNewPDF(), cjkfont.AdobeMingStdLight)
	testNear(t, "two characters", 20, font.StringWidth(10, "日本"), 0)
	testNear(t, "one supplementary character", 10, font.StringWidth(10, "𠀋"), 0)
}

// A CJK font does not draw or measure the soft hyphen and the other
// characters not drawn: each was drawn, and measured, 1 em wide (review of
// 12 October 2026, R20).
func TestFontACjkFontDrawsNoIgnorableCharacter(t *testing.T) {
	pdf := testNewPDF()
	font := NewCJKFont(pdf, cjkfont.AdobeMingStdLight)
	font.SetSize(10)
	marked := "日\u00AD本\uFE0F\u200B\u200D\uFEFF"
	testNear(t, "two characters with marks", 20, font.StringWidth(10, marked), 0)
	if n := font.GetFitChars(marked, 15); n != 2 {
		t.Errorf("%d characters fit in 1.5 em, not 2", n)
	}
	if n := font.GetFitChars(marked, 20); n != len([]rune(marked)) {
		t.Errorf("%d characters fit in 2 em, not all", n)
	}
	draw := func(text string) string {
		page := NewPage(pdf, letter.Portrait())
		NewTextLine(font, text).SetLocation(10, 10).DrawOn(page)
		return testContent(page)
	}
	if a, b := draw("日本"), draw(marked); a != b {
		t.Errorf("the marks draw something:\n%q\n%q", b, a)
	}
}

func TestFontReadsATrueTypeFont(t *testing.T) {
	font := NewFont(testNewPDF(), bytes.NewReader(testFontBytes(t, "tests/fonts/IBMPlexSans-Regular.ttf")))
	if font.GetName() != "IBMPlexSans" {
		t.Errorf("name %q", font.GetName())
	}
	testNear(t, "Hello at 12", 28.32, font.StringWidth(12, "Hello"), 0.001)
}

func TestFontTheLineGapOfAFontSpacesTheLinesOfATextBlock(t *testing.T) {
	pdf := testNewPDF()
	open := func(path string) *Font {
		return NewFont(pdf, bytes.NewReader(testFontBytes(t, path)))
	}
	// IBM Plex Sans SC has a line gap of one em, its ascent 880 and its
	// descent 120, in its .otf, which PDFjet carries, as in its .ttf.
	sc := open("fonts/IBMPlexSansSC/IBMPlexSansSC-Regular.otf")
	testNear(t, "the line gap of IBM Plex Sans SC", 10, sc.GetLineGap(10), 0.001)
	testNear(t, "the line gap of IBM Plex Sans", 0, open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf").GetLineGap(10), 0)
	// The ascent, 8.8, the descent, 1.2, and the line gap, 10, for each line.
	sc.SetSize(10)
	block := NewTextBlock(sc, "日本\n日本")
	block.SetLocation(0, 0)
	testAssertXY(t, 500, 40, block.DrawOn(nil))
}

func TestFontAStreamFontPathIsAPathLikeAnyOther(t *testing.T) {
	// The .otf.stream and .ttf.stream files of PDFjet before 9.0.5 are not
	// read as the font of the same name: such a path, not a file, fails as
	// any missing file does.
	for _, path := range []string{"fonts/IBMPlexSans/IBMPlexSans-Regular.otf.stream",
		"fonts/IBMPlexSerif/IBMPlexSerif-Regular.ttf.stream",
		"fonts/IBMPlexSansJP/IBMPlexSansJP-Regular.otf.stream"} {
		_, err := ReadFontFromFile(testNewPDF(), path)
		if !errors.Is(err, fs.ErrNotExist) || !strings.Contains(err.Error(), "nor one of the fonts PDFjet carries") {
			t.Errorf("%s: %v", path, err)
		}
	}
	// Any other font is refused in PDFjet's words.
	message := testPanicMessage(func() {
		NewFont(testNewPDF(), strings.NewReader("\x0ePlexSans-Bold\x00\x00\x00"))
	})
	if message != "Invalid font file: not an OpenType or TrueType font: PDFjet reads .otf and .ttf fonts." {
		t.Errorf("message %q", message)
	}
}

func TestFontACoreFontDrawsTheWinAnsiCharactersFrom128To159(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	// ’ is 146 in WinAnsi and 222 units wide, where a space is 278.
	testNear(t, "the width of ’", 2.22, font.StringWidth(10, "\u2019"), 0.001)
	page := NewPage(pdf, letter.Portrait())
	NewTextLine(font, "Don\u2019t \u20ac5 \u2014 \u201cHi\u201d").SetLocation(10, 20).DrawOn(page)
	if content := strings.ToLower(testContent(page)); !strings.Contains(content, "<446f6e927420803520972093486994>") {
		t.Errorf("the text is not in WinAnsi: %q", content)
	}
}

func TestFontACoreFontDrawsDeleteAsASpace(t *testing.T) {
	// WinAnsi draws a bullet at 127, where the widths of the core fonts have
	// a space: U+007F is a control, drawn as a space as the C1 controls are.
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	testNear(t, "the width of U+007F", font.StringWidth(10, " "), font.StringWidth(10, "\u007f"), 0)
	page := NewPage(pdf, letter.Portrait())
	NewTextLine(font, "a\u007fb\u0085c").SetLocation(10, 20).DrawOn(page)
	if content := testContent(page); !strings.Contains(content, "<6120622063>") {
		t.Errorf("U+007F and U+0085 are not spaces: %q", content)
	}
}

// testIBMPlexSans returns IBM Plex Sans, read from its .ttf file. Its space
// is 236 units wide and its .notdef 472, of 1000 units to the em; it has the
// characters from U+0020 to U+FFFD, and no Thai.
func testIBMPlexSans(t *testing.T, pdf *PDF) *Font {
	t.Helper()
	return NewFont(pdf, bytes.NewReader(testFontBytes(t, "fonts/IBMPlexSans/IBMPlexSans-Regular.otf")))
}

func TestFontACharacterTheFontDoesNotHaveIsDrawnWithNotdef(t *testing.T) {
	pdf := testNewPDF()
	font := testIBMPlexSans(t, pdf)
	// ก, U+0E01, is in the range of the font and not in the font, and 😀,
	// U+1F600, is past its range: both are drawn with .notdef, as wide as
	// it is. A control character is drawn as a space.
	testNear(t, "a character in the range", 4.72, font.StringWidth(10, "ก"), 0.001)
	testNear(t, "a character past the range", 4.72, font.StringWidth(10, "\U0001F600"), 0.001)
	for _, c := range []string{"\t", "\u007f", "\u0085"} {
		testNear(t, fmt.Sprintf("the control %U", []rune(c)[0]), 2.36, font.StringWidth(10, c), 0.001)
	}
	// The width of the text that fits is that of the glyphs drawn.
	if got := font.SetSize(10).GetFitChars("กก", 9.5); got != 2 {
		t.Errorf("%d characters fit in 9.5 points", got)
	}
	// The glyph of a missing character is .notdef, in a span whose actual
	// text is the character, so that a copy of the text has it and not the
	// U+FFFD the ToUnicode map gives .notdef. A control is the space glyph.
	page := NewPage(pdf, letter.Portrait())
	NewTextLine(font, "ก\t\U0001F600").SetLocation(10, 20).DrawOn(page)
	content := testContent(page)
	space := fmt.Sprintf("%04X", font.unicodeToGID.get(0x20))
	for _, want := range []string{
		"/Span <</ActualText <FEFF0E01>>> BDC\n<0000> Tj\nEMC\n<" + space + ">",
		"/Span <</ActualText <FEFFD83DDE00>>> BDC\n<0000> Tj\nEMC\n",
	} {
		if !strings.Contains(content, want) {
			t.Errorf("%q is not in %q", want, content)
		}
	}
	// The text a glyph maps to is the character, and a space for a control.
	testWant(t, "ก", textOf(font, 0x0E01))
	testWant(t, " ", textOf(font, 0x0085))
}

func TestFontAStampDrawsACharacterTheFontDoesNotHaveWithNotdef(t *testing.T) {
	pdf := testNewPDF()
	font := testIBMPlexSans(t, pdf)
	stamp := NewStamp(pdf).SetSize(100, 50)
	stamp.DrawText(font, 10, 5, 20, "aก\t")
	want := fmt.Sprintf("<%04X> Tj\n/Span <</ActualText <FEFF0E01>>> BDC\n<0000> Tj\nEMC\n<%04X> Tj\n",
		font.unicodeToGID.get('a'), font.unicodeToGID.get(0x20))
	if content := stamp.buf.String(); !strings.Contains(content, want) {
		t.Errorf("%q is not in %q", want, content)
	}
}

func TestFontACompliantDocumentDrawsACharacterTheFontDoesNotHaveWithoutNotdef(t *testing.T) {
	// PDF/UA and PDF/A forbid .notdef, so a PDF/UA document draws the
	// replacement character of the font, as wide as it is, with the missing
	// character as its actual text, and never glyph 0.
	pdf := testNewPDF()
	pdf.SetCompliance(compliance.PDF_UA_1).SetTitle("Test")
	font := testIBMPlexSans(t, pdf)
	replacement := font.unicodeToGID.get(0xFFFD)
	if replacement == 0 {
		t.Fatal("IBM Plex Sans has no U+FFFD")
	}
	width := float32(font.glyphAdvance(replacement)) * 10 / float32(font.unitsPerEm)
	testNear(t, "a character in the range", width, font.StringWidth(10, "ก"), 0.001)
	testNear(t, "a character past the range", width, font.StringWidth(10, "\U0001F600"), 0.001)
	page := NewPage(pdf, letter.Portrait())
	NewTextLine(font, "ก\U0001F600").SetLocation(10, 20).DrawOn(page)
	content := testContent(page)
	glyph := fmt.Sprintf("<%04X> Tj\nEMC\n", replacement)
	for _, want := range []string{
		"/Span <</ActualText <FEFF0E01>>> BDC\n" + glyph,
		"/Span <</ActualText <FEFFD83DDE00>>> BDC\n" + glyph,
	} {
		if !strings.Contains(content, want) {
			t.Errorf("%q is not in %q", want, content)
		}
	}
	if strings.Contains(content, "<0000>") {
		t.Errorf(".notdef is drawn: %q", content)
	}
	// The stamp draws it so too.
	stamp := NewStamp(pdf).SetSize(100, 50)
	stamp.DrawText(font, 10, 5, 20, "ก")
	if want := "/Span <</ActualText <FEFF0E01>>> BDC\n" + glyph; !strings.Contains(stamp.buf.String(), want) {
		t.Errorf("%q is not in %q", want, stamp.buf.String())
	}
	// The character still has no glyph, so a fallback font draws it.
	if font.hasGlyph(0x0E01) {
		t.Error("a missing character has a glyph")
	}
}

func TestFontAControlCharacterStaysInTheFontOfItsText(t *testing.T) {
	// A control character is drawn as a space by the font, not by the
	// fallback font: the fallback font would draw it as a space too.
	pdf := testNewPDF()
	latin := testIBMPlexSans(t, pdf)
	helvetica := testHelvetica(pdf)
	for _, font := range []*Font{latin, helvetica} {
		for _, c := range []rune{'\t', 0x7F, 0x85} {
			if !font.hasGlyph(c) {
				t.Errorf("%s has no glyph for %U", font.name, c)
			}
		}
	}
	if latin.hasGlyph(0x0E01) || latin.hasGlyph(0x1F600) {
		t.Error("a character drawn with .notdef has a glyph")
	}
}

// A soft hyphen takes no width, as it is drawn only where a line breaks at
// it, as a hyphen (review of 11 October 2026, #21); the kerning of the
// characters on either side of it is kept.
func TestFontASoftHyphenHasNoWidthAndANoBreakSpaceIsASpace(t *testing.T) {
	font := testHelvetica(testNewPDF())
	font.SetKernPairs(true)
	testNear(t, "a soft hyphen", font.StringWidth(10, "AV"), font.StringWidth(10, "A\u00adV"), 0)
	plex := testPlexSans(testNewPDF())
	testNear(t, "a soft hyphen in Plex", plex.StringWidth(10, "T"), plex.StringWidth(10, "T\u00ad"), 0)
	testNear(t, "a no-break space", font.StringWidth(10, ". "), font.StringWidth(10, ".\u00a0"), 0)
	// KPX period space -60
	testNear(t, "a kerned no-break space", 4.96, font.StringWidth(10, ".\u00a0"), 0.001)
}

func TestFontAFallbackFontDrawsOnlyTheCharactersTheFontHasNoGlyphFor(t *testing.T) {
	// IBM Plex Sans JP, the .otf PDFjet carries: it has 日本東京, and no Thai,
	// as its .ttf, which this test read before 9.1.7.
	pdf := testNewPDF()
	open := func(path string) *Font {
		return NewFont(pdf, bytes.NewReader(testFontBytes(t, path)))
	}
	latin := open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf")
	jp := open("fonts/IBMPlexSansJP/IBMPlexSansJP-Regular.otf")
	helvetica := testHelvetica(pdf)
	// The Latin letters after the Japanese ones are in the font again.
	testNear(t, "Latin after Japanese", latin.StringWidth(10, "abc")+jp.StringWidth(10,
		"\u65e5\u672c")+latin.StringWidth(10, "def"),
		latin.StringWidthUsingFallbackFont(jp, 10, "abc\u65e5\u672cdef"), 0.001)
	// A core font has a fallback font too.
	testNear(t, "a core font", helvetica.StringWidth(10, "Tokyo ")+jp.StringWidth(10, "\u6771\u4eac"),
		helvetica.StringWidthUsingFallbackFont(jp, 10, "Tokyo \u6771\u4eac"), 0.001)
	// A character that neither font has stays in the font.
	testNear(t, "a character neither font has", latin.StringWidth(10, "x\u0e01y"),
		latin.StringWidthUsingFallbackFont(jp, 10, "x\u0e01y"), 0)
	// A combining mark stays with the character before it, in one run of one font.
	page := NewPage(pdf, letter.Portrait())
	NewTextLine(latin, "\u65e5\u0301").SetFallbackFont(jp).SetLocation(10, 20).DrawOn(page)
	if n := strings.Count(testContent(page), " Tf\n"); n != 1 {
		t.Errorf("%d fonts: %q", n, testContent(page))
	}
}

// testEmbeddedFonts returns the number of font programs the PDF embeds.
func testEmbeddedFonts(pdf []byte) int {
	return strings.Count(string(pdf), "/FontFile")
}

// testDocumentWithFonts draws a character with each font of a PDF made from
// the font files, and returns its bytes.
func testDocumentWithFonts(t *testing.T, paths ...string) []byte {
	t.Helper()
	doc := testNewDoc()
	page := NewPage(doc.pdf, letter.Portrait())
	y := float32(50)
	for _, path := range paths {
		font := NewFont(doc.pdf, bytes.NewReader(testFontBytes(t, path)))
		font.SetSize(12)
		NewTextLine(font, "中").SetLocation(50, y).DrawOn(page)
		y += 20
	}
	return doc.complete()
}

func TestFontTwoFontsOfOneNameWithOtherGlyphsAreBothEmbedded(t *testing.T) {
	// A font and another of its name with other glyphs, as a font and a subset
	// of it made by a font tool are, are two font programs. A PDF embedded the
	// font file of the first of two fonts of one name for both, so the text
	// drawn with the second came out in the glyphs of the first: 中文字 read
	// as Ι㈜♡. The other is IBM Plex Sans (Noto Sans before 9.1.7) with a
	// wider .notdef.
	ttf := testOpenTypeFontBytes(t, "tests/fonts/IBMPlexSans-Regular.ttf")
	hmtx := testOpenTypeTable(t, ttf, "hmtx")
	other := testOpenTypeWith(ttf, hmtx, int(ttf[hmtx])<<8|int(ttf[hmtx+1])+1)
	doc := testNewDoc()
	page := NewPage(doc.pdf, letter.Portrait())
	for i, font := range [][]byte{ttf, other} {
		NewTextLine(NewFont(doc.pdf, bytes.NewReader(font)), "A").SetLocation(50, float32(50+20*i)).DrawOn(page)
	}
	if n := testEmbeddedFonts(doc.complete()); n != 2 {
		t.Errorf("%d font programs embedded", n)
	}
}

func TestFontOneFontProgramIsEmbeddedOnce(t *testing.T) {
	// The same font added twice is one font program.
	for _, pair := range [][]string{
		{"tests/fonts/IBMPlexSans-Regular.otf", "tests/fonts/IBMPlexSans-Regular.otf"},
		// A TrueType font, IBM's .ttf of IBM Plex Sans (IBM Plex Sans Thai's
		// .ttf before PDFjet carried its .otf, Noto Sans Thai before 9.1.7)
		{"tests/fonts/IBMPlexSans-Regular.ttf", "tests/fonts/IBMPlexSans-Regular.ttf"},
	} {
		if n := testEmbeddedFonts(testDocumentWithFonts(t, pair...)); n != 1 {
			t.Errorf("%s: %d font programs embedded", pair[1], n)
		}
	}
}

func TestFontTheFontDescriptorHasTheItalicAngleAndFlagOfThePostTable(t *testing.T) {
	// IBM's .ttf files of IBM Plex round the angle of their .otf files to a
	// whole degree; PDFjet carries the .otf.
	for _, font := range [][2]string{
		{"tests/fonts/IBMPlexSans-Italic.otf", "-11.31"},
		{"fonts/IBMPlexSans/IBMPlexSans-Italic.otf", "-11.31"},
		{"fonts/IBMPlexSerif/IBMPlexSerif-Italic.otf", "-14.04"},
		// Cascadia Mono (IBM Plex Mono and JetBrains Mono, -9, before
		// 9.1.7), its italic angle -10 in its post table
		{"fonts/CascadiaMono/CascadiaMono-Italic.otf", "-10"},
		{"fonts/CascadiaMono/CascadiaMono-SemiBoldItalic.otf", "-10"},
		{"fonts/IBMPlexSans/IBMPlexSans-Regular.otf", "0"},
	} {
		pdf := string(testDocumentWithFonts(t, font[0]))
		if !strings.Contains(pdf, "/ItalicAngle "+font[1]+"\n") {
			t.Errorf("%s: no /ItalicAngle %s", font[0], font[1])
		}
		// Nonsymbolic, and Italic for an italic font.
		flags := "/Flags 96\n"
		if font[1] == "0" {
			flags = "/Flags 32\n"
		}
		if !strings.Contains(pdf, flags) {
			t.Errorf("%s: no %q", font[0], flags)
		}
	}
	testWant(t, "0.05", italicAngleOf(3277))
	testWant(t, "0", italicAngleOf(-1))
	testWant(t, "-90", italicAngleOf(-90*65536))
}

func TestFontAGlyphOfALetterAndASignOfItIsCopiedAsTheLetter(t *testing.T) {
	// A font may draw the micro sign with the glyph of mu, as Source Serif 4
	// does, and the ohm, kelvin and angstrom signs with those of omega, K and
	// A with a ring: the glyph is copied as the letter, which Greek text needs,
	// and which Unicode makes the signs. The space still wins over the
	// no-break space, and the right single quotation mark over the modifier
	// letter apostrophe.
	unicodeToGID := new(glyphMap)
	for gid, chars := range map[int][]int{
		1: {0x00B5, 0x03BC}, 2: {0x03A9, 0x2126}, 3: {0x004B, 0x212A}, 4: {0x00C5, 0x212B},
		5: {0x0020, 0x00A0}, 6: {0x02BC, 0x2019},
	} {
		for _, c := range chars {
			unicodeToGID.set(rune(c), gid)
		}
	}
	unicodeOf := unicodeOfGlyphs(unicodeToGID)
	for gid, want := range map[int]int{1: 0x03BC, 2: 0x03A9, 3: 0x004B, 4: 0x00C5, 5: 0x0020, 6: 0x2019} {
		if int(unicodeOf[gid]) != want {
			t.Errorf("glyph %d is copied as %U, not %U", gid, unicodeOf[gid], want)
		}
	}
}

// testToUnicodeValues returns the characters the ToUnicode maps of the
// objects give their glyphs, each in hexadecimal, as 06F1.
func testToUnicodeValues(objects []*PDFobj) map[string]bool {
	values := make(map[string]bool)
	entry := regexp.MustCompile(`<[0-9A-Fa-f]{4}> <([0-9A-Fa-f]+)>`)
	for _, obj := range objects {
		if cmap := string(obj.GetData()); strings.HasPrefix(cmap, "/CIDInit") {
			for _, match := range entry.FindAllStringSubmatch(cmap, -1) {
				values[strings.ToUpper(match[1])] = true
			}
		}
	}
	return values
}

// A glyph a font draws for several characters maps to the character the
// document drew with it, not to the lowest of them: a Persian ۱۳۹۸ was
// copied as the Arabic ١٣٩٨, and the full-width slash of km／h as a division
// slash (review of 11 October 2026, #8). Noto Sans Arabic, which this test
// read before 9.1.7, draws ۱, ۳, ۹ and ۸ with the glyphs of ١, ٣, ٩ and ٨;
// IBM Plex Sans Arabic draws each with its own, so its character map is made
// to draw them as Noto Sans Arabic's does. IBM Plex Sans TC draws ／ with the
// glyph of ∕.
func TestFontAGlyphOfSeveralCharactersMapsToTheCharacterDrawn(t *testing.T) {
	doc := testNewDoc()
	page := NewPage(doc.pdf, letter.Portrait())
	arabic := NewFont(doc.pdf, bytes.NewReader(testWithSharedGlyphs(t,
		testFontBytes(t, "fonts/IBMPlexSansArabic/IBMPlexSansArabic-Regular.otf"),
		[][2]rune{{0x0661, 0x06F1}, {0x0663, 0x06F3}, {0x0669, 0x06F9}, {0x0668, 0x06F8}})))
	tc := NewFontFromFile(doc.pdf, testRepoPath(t, "fonts/IBMPlexSansTC/IBMPlexSansTC-Regular.otf"))
	NewTextLine(arabic, "\u06F1\u06F3\u06F9\u06F8").SetLocation(50, 50).DrawOn(page)
	NewTextLine(tc, "60km\uFF0Fh").SetLocation(50, 100).DrawOn(page)
	values := testToUnicodeValues(testRead(t, doc.complete()))
	for _, want := range []string{"06F1", "06F3", "06F9", "06F8", "FF0F"} {
		if !values[want] {
			t.Errorf("no glyph maps to U+%s", want)
		}
	}
	for _, other := range []string{"0661", "0663", "0669", "2215"} {
		if values[other] {
			t.Errorf("a glyph maps to U+%s, which the document did not draw", other)
		}
	}
}

// A document that draws two characters of one glyph gives the second its own
// as actual text, as the ToUnicode map gives the glyph the first: "١٢٣" and
// then "۱۲۳" copied the second as "١۲٣", and "∕" then "／" in a stamp gave
// "∕" twice (review of 12 October 2026, R15). Noto Sans Arabic, which this
// test read before 9.1.7, draws ۱ and ۳ with the glyphs of ١ and ٣, and ۲
// with its own; IBM Plex Sans Arabic's character map is made to draw them so.
// IBM Plex Sans TC draws ／ with the glyph of ∕.
func TestFontTheSecondCharacterOfAGlyphHasItsActualText(t *testing.T) {
	pdf := testNewPDF()
	arabic := NewFont(pdf, bytes.NewReader(testWithSharedGlyphs(t,
		testFontBytes(t, "fonts/IBMPlexSansArabic/IBMPlexSansArabic-Regular.otf"),
		[][2]rune{{0x0661, 0x06F1}, {0x0663, 0x06F3}})))
	if arabic.unicodeToGID.get(0x0661) != arabic.unicodeToGID.get(0x06F1) {
		t.Fatal("the font draws ١ and ۱ with two glyphs")
	}
	page := NewPage(pdf, letter.Portrait())
	NewTextLine(arabic, "١٢٣").SetLocation(50, 50).DrawOn(page)
	if content := testContent(page); strings.Contains(content, "/ActualText") {
		t.Errorf("the first characters drawn have an actual text: %q", content)
	}
	NewTextLine(arabic, "۱۲۳").SetLocation(50, 100).DrawOn(page)
	content := testContent(page)
	for _, c := range "۱۳" {
		if !strings.Contains(content, "/ActualText <"+toUTF16Hex(string(c))+">") {
			t.Errorf("U+%04X has no actual text: %q", c, content)
		}
	}

	tc := NewFontFromFile(pdf, testRepoPath(t, "fonts/IBMPlexSansTC/IBMPlexSansTC-Regular.otf"))
	if tc.unicodeToGID.get(0x2215) != tc.unicodeToGID.get(0xFF0F) {
		t.Fatal("the font draws ∕ and ／ with two glyphs")
	}
	stamp := NewStamp(pdf).SetSize(100, 50)
	stamp.DrawText(tc, 12, 0, 12, "1∕2")
	stamp.DrawText(tc, 12, 0, 24, "1／2")
	if content := stamp.buf.String(); !strings.Contains(content, "/ActualText <"+toUTF16Hex("／")+">") ||
		strings.Contains(content, "/ActualText <"+toUTF16Hex("∕")+">") {
		t.Errorf("the stamp's ／ has no actual text, or its ∕ has one: %q", content)
	}
}

// A stamp gives a zero width non-joiner or joiner its font has no glyph for
// to the actual text of the glyph before it, as a page does: it was left out
// (review of 12 October 2026, R34).
func TestFontAStampKeepsAJoinerInTheActualText(t *testing.T) {
	pdf := testNewPDF()
	font := NewFontFromFile(pdf, testRepoPath(t, "fonts/IBMPlexSansArabic/IBMPlexSansArabic-Regular.otf"))
	if font.unicodeToGID.get(0x200C) != 0 {
		t.Fatal("the font has a glyph for the ZWNJ")
	}
	stamp := NewStamp(pdf).SetSize(100, 50)
	stamp.DrawText(font, 12, 0, 12, "a\u200C\u200Eb")
	if content := stamp.buf.String(); !strings.Contains(content, "/ActualText <"+toUTF16Hex("a\u200C")+">") {
		t.Errorf("the ZWNJ is not in the actual text: %q", content)
	}
	page := NewPage(pdf, letter.Portrait())
	NewTextLine(font, "a\u200C\u200Eb").SetLocation(50, 50).DrawOn(page)
	if content := testContent(page); !strings.Contains(content, "/ActualText <"+toUTF16Hex("a\u200C")+">") {
		t.Errorf("the page does not do the same: %q", content)
	}
}

func TestFontTheASCIIGlyphsAreThoseOfTheLongWay(t *testing.T) {
	// setASCIIGlyphs keeps the glyph and the width of each printable ASCII
	// character, which StringWidth and Page then use without glyphOf and
	// advanceWidthOf: they must give what those give.
	font := testPlexSans(testNewPDF())
	var all []rune
	for c := rune(0x20); c < 0x7F; c++ {
		all = append(all, c)
		if font.asciiGID[c-0x20] == 0 {
			t.Errorf("%q: IBM Plex Sans has it, and it has no glyph", c)
			continue
		}
		if gid := int(font.asciiGID[c-0x20]); gid != glyphOf(font, c) {
			t.Errorf("%q: glyph %d, glyphOf %d", c, gid, glyphOf(font, c))
		}
		if width := int(font.asciiAdvance[c-0x20]); width != font.advanceWidthOf(c) {
			t.Errorf("%q: width %d, advanceWidthOf %d", c, width, font.advanceWidthOf(c))
		}
	}
	var sum float32
	for _, c := range all {
		sum += float32(font.advanceWidthOf(c))
	}
	want := float32(sum*12) / float32(font.unitsPerEm)
	if got := font.StringWidth(12, string(all)); got != want {
		t.Errorf("StringWidth %v, the long way %v", got, want)
	}
}
