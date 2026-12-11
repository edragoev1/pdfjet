// ligature_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bytes"
	"compress/zlib"
	"io"
	"regexp"
	"strings"
	"testing"
)

const (
	testSerifFont = "tests/fonts/SourceSerif4-Regular.ttf"
	testPlexFont  = "tests/fonts/IBMPlexSans-Regular.otf"
)

// testLigatedGIDs returns the glyphs the text is drawn with, its ligatures
// drawn, or the glyphs of its characters when it has none.
func testLigatedGIDs(font *Font, text string) []int {
	var gids []int
	if glyphs, ok := font.ligatedText(text); ok {
		for _, g := range glyphs {
			gids = append(gids, g.gid)
		}
		return gids
	}
	for _, c := range text {
		if gid, drawn := font.drawnGlyph(c); drawn {
			gids = append(gids, gid)
		}
	}
	return gids
}

// The glyphs of hb-shape --features=-kern,-calt,-clig,-ccmp,-locl,-mark,-mkmk,
// -rlig,-dlig,-rclt: HarfBuzz with the liga feature alone
func TestLigaturesAsHarfBuzzDrawsThem(t *testing.T) {
	pdf := testNewPDF()
	serif := NewFont(pdf, bytes.NewReader(testFontBytes(t, testSerifFont))).SetLigatures(true)
	plex := NewFont(pdf, bytes.NewReader(testFontBytes(t, testPlexFont))).SetLigatures(true)
	cases := []struct {
		font *Font
		text string
		want []int
	}{
		{serif, "office affluent fjord", []int{42, 422, 30, 32, 1, 28, 424, 48, 32, 41, 47, 1, 418, 42, 45, 31}},
		{serif, "fifty-fifth flight", []int{417, 420, 52, 502, 417, 420, 35, 1, 419, 36, 34, 35, 47}},
		{serif, "Afterward", []int{2, 420, 32, 45, 50, 28, 45, 31}},
		{serif, "ffl ffi ff fi fl ft fj", []int{424, 1, 422, 1, 421, 1, 417, 1, 419, 1, 420, 1, 418}},
		{plex, "office fifty", []int{18, 7, 194, 4, 6, 993, 194, 7, 23, 28}},
	}
	for _, c := range cases {
		if got := testLigatedGIDs(c.font, c.text); !slicesEqual(got, c.want) {
			t.Errorf("%q: %v, want %v", c.text, got, c.want)
		}
	}
}

// Off unless turned on, and off again: the text drawn with the glyphs of its
// characters
func TestLigaturesOffByDefault(t *testing.T) {
	pdf := testNewPDF()
	font := NewFont(pdf, bytes.NewReader(testFontBytes(t, testSerifFont)))
	if _, ok := font.ligatedText("office"); ok {
		t.Error("ligatures drawn without SetLigatures(true)")
	}
	font.SetLigatures(true)
	if _, ok := font.ligatedText("office"); !ok {
		t.Error("no ligature with SetLigatures(true)")
	}
	font.SetLigatures(false)
	if _, ok := font.ligatedText("office"); ok {
		t.Error("ligatures drawn after SetLigatures(false)")
	}
}

// A character not drawn, as a soft hyphen, ends the run of a ligature, and so
// do the letters of other scripts; marks are drawn as shaping places them
func TestLigaturesWhereTheyAreNot(t *testing.T) {
	pdf := testNewPDF()
	font := NewFont(pdf, bytes.NewReader(testFontBytes(t, testSerifFont))).SetLigatures(true)
	for _, text := range []string{"of­fice", "f‌i", "fí", "abc", ""} {
		if glyphs, ok := font.ligatedText(text); ok {
			for _, g := range glyphs {
				if g.end-g.start > 1 && strings.ContainsAny(string([]rune(text)[g.start:g.end]), "­‌́") {
					t.Errorf("%q: a ligature over %q", text, string([]rune(text)[g.start:g.end]))
				}
			}
		}
	}
	// The soft hyphen: f, then fi
	if got, want := testLigatedGIDs(font, "of­fice"), []int{42, 33, 417, 30, 32}; !slicesEqual(got, want) {
		t.Errorf("of-fice: %v, want %v", got, want)
	}
}

// StringWidth and GetFitChars measure the text as it is drawn: the
// ligature's advance, not its letters'
func TestLigaturesMeasured(t *testing.T) {
	pdf := testNewPDF()
	font := NewFont(pdf, bytes.NewReader(testFontBytes(t, testSerifFont)))
	font.SetSize(10)
	without := font.StringWidth(10, "office")
	font.SetLigatures(true)
	with := font.StringWidth(10, "office")
	glyphs, _ := font.ligatedText("office")
	units := 0
	for _, g := range glyphs {
		units += font.glyphAdvance(g.gid)
	}
	if want := float32(float32(units)*10) / float32(font.unitsPerEm); with != want {
		t.Errorf("width %v, want %v", with, want)
	}
	if with == without {
		t.Errorf("the same width with ligatures as without: %v", with)
	}
	// "office" fits whole in its width; without the room of its last
	// letter, "offic"; in the room of "o" and part of the ffi, only "o"
	if n := font.GetFitChars("office", with); n != 6 {
		t.Errorf("fit %d in its width, want 6", n)
	}
	o := font.StringWidth(10, "o")
	if n := font.GetFitChars("office", o+0.5); n != 1 {
		t.Errorf("fit %d in o and a little, want 1: the ffi fits whole or not", n)
	}
	// In no room nothing fits, a soft hyphen before a ligature either, as
	// without ligatures
	if n := font.GetFitChars("\u00ADoffice", -1); n != 0 {
		t.Errorf("fit %d in no room, want 0", n)
	}
	ffi := font.StringWidth(10, "offi")
	if n := font.GetFitChars("office", ffi); n != 4 {
		t.Errorf("fit %d in offi, want 4", n)
	}
}

// Kerned with the letters around it as the font kerns its glyph
func TestLigaturesKerned(t *testing.T) {
	pdf := testNewPDF()
	font := NewFont(pdf, bytes.NewReader(testFontBytes(t, testSerifFont))).SetLigatures(true).SetKernPairs(true)
	font.SetSize(10)
	glyphs, _ := font.ligatedText("Toffi")
	want := float32(float32(font.ligatedAdvance(glyphs))*10) / float32(font.unitsPerEm)
	if got := font.StringWidth(10, "Toffi"); got != want {
		t.Errorf("kerned width %v, want %v", got, want)
	}
	k := font.kernTables.read(font)
	if font.glyphKerning(glyphs[0].gid, glyphs[1].gid) != k.pair(glyphs[0].gid, glyphs[1].gid) {
		t.Error("the ligature's glyph not kerned as the font kerns it")
	}
}

// testInflated returns the streams of the PDF, inflated, one after the other.
func testInflated(pdfBytes []byte) string {
	var maps strings.Builder
	streams := regexp.MustCompile(`(?s)stream\r?\n(.*?)\r?\nendstream`).FindAllSubmatch(pdfBytes, -1)
	for _, s := range streams {
		r, err := zlib.NewReader(bytes.NewReader(s[1]))
		if err != nil {
			continue
		}
		if data, err := io.ReadAll(r); err == nil {
			maps.Write(data)
		}
	}
	return maps.String()
}

// The glyph of a ligature is copied as its letters, through the ToUnicode
// map, and one drawn for other text than its first is in a span of its own
// text
func TestLigaturesCopiedAsTheirLetters(t *testing.T) {
	doc := testNewDoc()
	font := NewFont(doc.pdf, bytes.NewReader(testFontBytes(t, testSerifFont))).SetLigatures(true)
	font.SetSize(12)
	page := NewPage(doc.pdf, testLetterPortrait())
	line := NewTextLine(font, "office affluent ﬁ fifty")
	line.SetLocation(50, 50)
	line.DrawOn(page)
	streams := strings.ToLower(testInflated(doc.complete()))
	for _, want := range []string{"<01a6> <006600660069>", "<01a8> <00660066006c>", "<01a1> <fb01>"} {
		if !strings.Contains(streams, want) {
			t.Errorf("no %s in the ToUnicode map", want)
		}
	}
	// The glyphs of the ligatures that begin with f, in glyph order, so that
	// the map is the same each time: ft, ffi, ffl
	ft, ffi, ffl := strings.Index(streams, "<01a4>"), strings.Index(streams, "<01a6>"), strings.Index(streams, "<01a8>")
	if ft < 0 || ffi < ft || ffl < ffi {
		t.Error("the map not in the order of the characters, then of the glyphs")
	}
	// U+FB01 was drawn first with the glyph of fi, which is copied as it: the
	// fi of fifty is in a span of its own text
	if !strings.Contains(streams, "/actualtext <feff00660069>") {
		t.Error("no span of fi")
	}
}

// testGSUB returns a GSUB table of one liga lookup of LigatureSubst
// subtables, each of a ligature of its first glyph and its components.
func testGSUB(subtables ...[]int) []byte {
	u16 := func(b []byte, v int) []byte { return append(b, byte(v>>8), byte(v)) }
	var b []byte
	b = u16(u16(u16(u16(u16(b, 1), 0), 10), 30), 44) // Version, ScriptList, FeatureList, LookupList
	b = append(u16(b, 1), "DFLT"...)                 // ScriptList at 10
	b = u16(u16(u16(b, 8), 4), 0)                    // Its Script at 18, its default LangSys at 22
	b = u16(u16(u16(u16(b, 0), 0xFFFF), 1), 0)       // LangSys: feature 0
	b = append(u16(b, 1), "liga"...)                 // FeatureList at 30
	b = u16(u16(u16(u16(b, 8), 0), 1), 0)            // Its Feature at 38: lookup 0
	b = u16(u16(b, 1), 4)                            // LookupList at 44, its Lookup at 48
	b = u16(u16(u16(b, 4), 0), len(subtables))       // Type 4
	at := 6 + 2*len(subtables)
	for _, s := range subtables {
		b = u16(b, at)
		at += 22 + 2*(len(s)-2)
	}
	for _, s := range subtables { // First glyph, ligature glyph, components after the first
		b = u16(u16(u16(u16(b, 1), 8), 1), 14) // Format 1, coverage at 8, one set at 14
		b = u16(u16(u16(b, 1), 1), s[0])       // Coverage: the first glyph
		b = u16(u16(b, 1), 4)                  // The set: one ligature, at 4
		b = u16(u16(b, s[1]), len(s)-1)        // The ligature glyph, its components
		for _, c := range s[2:] {
			b = u16(b, c)
		}
	}
	return b
}

// A lookup tries its subtables in their order until one applies: fi in the
// first and ffi in the second, both are read, fi first
func TestLigaturesOfTwoSubtables(t *testing.T) {
	gsub := testGSUB([]int{1, 10, 2}, []int{1, 11, 1, 2}) // f=1, i=2: fi=10, ffi=11
	l := newLigatures(gsub, &fontTable{offset: 0, length: len(gsub)}, 20).read()
	if len(l.lookups) != 1 {
		t.Fatalf("%d lookups, want 1", len(l.lookups))
	}
	got := l.lookups[0][1]
	if len(got) != 2 || got[0].glyph != 10 || got[1].glyph != 11 || !slicesEqual(got[1].components, []int{1, 2}) {
		t.Errorf("the ligatures of f: %+v", got)
	}
}

// The glyph of a ligature past the glyphs of the character map, where fonts
// often put them, is copied as its letters too
func TestLigaturesPastTheCharacterMap(t *testing.T) {
	doc := testNewDoc()
	font := NewFont(doc.pdf, bytes.NewReader(testFontBytes(t, testSerifFont))).SetLigatures(true)
	font.SetSize(12)
	font.unicodeOf = font.unicodeOf[:400] // The ligatures are glyphs 417 to 425
	NewTextLine(font, "office").SetLocation(50, 50).DrawOn(NewPage(doc.pdf, testLetterPortrait()))
	if streams := strings.ToLower(testInflated(doc.complete())); !strings.Contains(streams, "<01a6> <006600660069>") {
		t.Error("the ffi past the character map not in the ToUnicode map")
	}
}
