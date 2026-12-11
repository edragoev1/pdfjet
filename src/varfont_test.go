// varfont_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bytes"
	"os"
	"strings"
	"testing"

	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// The variable font of the tests: IBM Plex Sans from Google Fonts, of the
// axes wght 100..700 and wdth 75..100, with avar, MVAR and GPOS variations.
const testVariableFont = "../tests/fonts/IBMPlexSans-Variable.ttf"

func testReadVariableFont(t testing.TB) []byte {
	buf, err := os.ReadFile(testVariableFont)
	if err != nil {
		t.Fatal(err)
	}
	return buf
}

func testInstance(t testing.TB, axes map[string]float32) []byte {
	instance, err := InstanceFont(testReadVariableFont(t), axes)
	if err != nil {
		t.Fatal(err)
	}
	return instance
}

// testOutlineHash returns a hash of the advance width of every glyph and
// the points of its outline, or the glyph and the offset of each of its
// components: the FNV-1a hash of these numbers in the order of the glyphs.
func testOutlineHash(t *testing.T, font []byte) uint64 {
	in := &fontInstancer{font: sfntData(font)}
	in.readTables()
	in.readGlyphs()
	hash := uint64(0xcbf29ce484222325)
	for gid, glyph := range in.glyphs {
		hash = foldChecksum(hash, in.advance[gid])
		for _, c := range glyph.components {
			hash = foldChecksum(foldChecksum(foldChecksum(hash, c.gid), c.arg1), c.arg2)
		}
		for i := range glyph.x {
			hash = foldChecksum(foldChecksum(hash, glyph.x[i]), glyph.y[i])
		}
	}
	return hash
}

// The hashes are those of the instances fontTools 4.46 makes of the font,
// written to a file and read again (fonttools varLib.instancer).
func TestInstanceFontOutlinesAndWidthsAreThoseOfFontTools(t *testing.T) {
	for _, c := range []struct {
		axes map[string]float32
		hash uint64
	}{
		{map[string]float32{"wght": 350}, 0xe75fcc1d7d611363},
		{map[string]float32{"wght": 550, "wdth": 87.5}, 0xdb00cc815c96ad42},
		{map[string]float32{"wght": 100}, 0xa9a87637a4f63c82},
		{nil, 0xbacd279e2c265277}, // The default instance, the outlines of the font
	} {
		if got := testOutlineHash(t, testInstance(t, c.axes)); got != c.hash {
			t.Errorf("%v: hash %#x, fontTools %#x", c.axes, got, c.hash)
		}
	}
	if got := testOutlineHash(t, testReadVariableFont(t)); got != 0xbacd279e2c265277 {
		t.Errorf("the font itself: hash %#x", got)
	}
}

func TestInstanceFontValueOutsideTheAxisIsItsNearestEnd(t *testing.T) {
	if testOutlineHash(t, testInstance(t, map[string]float32{"wght": 50})) != 0xa9a87637a4f63c82 {
		t.Error("wght 50 is not the instance at 100")
	}
}

func TestInstanceFontKerningIsThatOfTheInstance(t *testing.T) {
	// T and o, glyphs 49 and 18, kern -65 at the default and -61 at wght
	// 550 and wdth 87.5, as fontTools reads the instance's GPOS table
	for _, c := range []struct {
		axes map[string]float32
		kern int
	}{
		{nil, -65},
		{map[string]float32{"wght": 550, "wdth": 87.5}, -61},
	} {
		font := NewFontFromBytes(testNewPDF(), testInstance(t, c.axes))
		if got := font.glyphKerning(49, 18); got != c.kern {
			t.Errorf("%v: T o kern %d, want %d", c.axes, got, c.kern)
		}
	}
}

func TestInstanceFontMetricsOfMVARAndTheClasses(t *testing.T) {
	os2 := testTable(t, testInstance(t, map[string]float32{"wght": 350}), "OS/2")
	if weight := os2.u16(4); weight != 350 {
		t.Errorf("usWeightClass %d", weight)
	}
	if xHeight := os2.i16(86); xHeight != 514 { // 516 at the default
		t.Errorf("sxHeight %d", xHeight)
	}
	os2 = testTable(t, testInstance(t, map[string]float32{"wdth": 87.5}), "OS/2")
	if width := os2.u16(6); width != 4 {
		t.Errorf("usWidthClass %d", width)
	}
}

func testTable(t *testing.T, font []byte, tag string) sfntData {
	in := &fontInstancer{font: sfntData(font)}
	in.readTables()
	table := in.tables[tag]
	if table == nil {
		t.Fatalf("no %s table", tag)
	}
	return table
}

func TestInstanceFontLeavesOutTheVariationsAndTheHinting(t *testing.T) {
	in := &fontInstancer{font: sfntData(testInstance(t, map[string]float32{"wght": 350}))}
	in.readTables()
	for tag := range dropFromInstance {
		if in.tables[tag] != nil {
			t.Errorf("the instance has a %s table", tag)
		}
	}
}

func TestInstanceFontPostScriptName(t *testing.T) {
	for _, c := range []struct {
		axes map[string]float32
		name string
	}{
		{map[string]float32{"wght": 350}, "IBMPlexSansRoman_350wght"},
		{map[string]float32{"wght": 550, "wdth": 87.5}, "IBMPlexSansRoman_550wght_87.5wdth"},
		{map[string]float32{"wght": 700}, "IBMPlexSans-Bold"}, // A named instance
		{nil, "IBMPlexSans-Regular"},
	} {
		if got := NewFontFromBytes(testNewPDF(), testInstance(t, c.axes)).GetName(); got != c.name {
			t.Errorf("%v: name %q, want %q", c.axes, got, c.name)
		}
	}
}

func TestInstanceFontDrawsTextInAPDF(t *testing.T) {
	doc := testNewDoc()
	page := NewPage(doc.pdf, letter.Portrait())
	light := NewFontFromBytes(doc.pdf, testInstance(t, map[string]float32{"wght": 350}))
	regular := NewFontFromBytes(doc.pdf, testInstance(t, nil))
	NewTextLine(light, "Weight 350, a little lighter").SetLocation(50, 50).DrawOn(page)
	NewTextLine(regular, "Weight 400, the default").SetLocation(50, 80).DrawOn(page)
	pdf := doc.complete()
	for _, name := range []string{"+IBMPlexSansRoman_350wght", "+IBMPlexSans-Regular"} {
		if !bytes.Contains(pdf, []byte(name)) {
			t.Errorf("no font %s in the PDF", name)
		}
	}
	if light.StringWidth(12, "Hamburg") >= regular.StringWidth(12, "Hamburg") {
		t.Error("the light instance is not narrower than the regular one")
	}
}

func TestInstanceFontRefusals(t *testing.T) {
	_, err := InstanceFont(testReadVariableFont(t), map[string]float32{"wdht": 90})
	if err == nil || !strings.Contains(err.Error(), "no axis wdht: its axes are wght, wdth") {
		t.Errorf("an unknown axis: %v", err)
	}
	static, err := os.ReadFile("../tests/fonts/IBMPlexSans-Regular.ttf")
	if err != nil {
		t.Fatal(err)
	}
	_, err = InstanceFont(static, map[string]float32{"wght": 350})
	if err == nil || !strings.Contains(err.Error(), "not a variable font: it has no fvar table") {
		t.Errorf("a static font: %v", err)
	}
	_, err = InstanceFont([]byte("not a font"), nil)
	if err == nil {
		t.Error("no error for bytes that are not a font")
	}
	_, err = InstanceFont(testReadVariableFont(t)[:30000], nil)
	if err == nil || !strings.Contains(err.Error(), "Invalid variable font") {
		t.Errorf("a font cut short: %v", err)
	}
}

func TestInstanceFontRefusesACompositeGlyphInItself(t *testing.T) {
	font := testReadVariableFont(t) // A copy of its own, to change
	in := &fontInstancer{font: sfntData(font)}
	in.readTables()
	loca, glyf := in.tables["loca"], in.tables["glyf"]
	gid := 0
	for ; ; gid++ {
		start := 2 * loca.u16(2*gid)
		if 2*loca.u16(2*gid+2) > start && glyf.i16(start) < 0 {
			putU16(glyf, start+12, gid) // Its first component is itself
			break
		}
	}
	_, err := InstanceFont(font, nil)
	if err == nil || !strings.Contains(err.Error(), "nested too deep, or in a loop") {
		t.Errorf("glyph %d in itself: %v", gid, err)
	}
}

// FuzzInstanceFont: any input makes an instance or returns an error; an
// index out of range, a nil pointer or a hang is a bug.
//
//	go test ./src -run '^$' -fuzz '^FuzzInstanceFont$' -fuzztime 5m
func FuzzInstanceFont(f *testing.F) {
	font := testReadVariableFont(f)
	f.Add(font, float32(350), float32(87.5))
	f.Fuzz(func(t *testing.T, data []byte, weight, width float32) {
		if len(data) > 2<<20 {
			return
		}
		instance, err := InstanceFont(data, map[string]float32{"wght": weight, "wdth": width})
		if err == nil && len(instance) == 0 {
			t.Error("no error and no font")
		}
	})
}

func BenchmarkInstanceFont(b *testing.B) {
	font := testReadVariableFont(b)
	axes := map[string]float32{"wght": 350}
	for b.Loop() {
		if _, err := InstanceFont(font, axes); err != nil {
			b.Fatal(err)
		}
	}
}
