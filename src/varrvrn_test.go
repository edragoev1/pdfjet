// varrvrn_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bufio"
	"bytes"
	"os"
	"testing"
)

// Fraunces, from Google Fonts, of the axes opsz 9..144, wght 100..900,
// SOFT 0..100 and WONK 0..1: its h, m, n, s and & are "wonky" (glyphs 37, 43,
// 45, 51 and 60) and its rvrn feature swaps them for upright ones (38, 44,
// 46, 52 and 61) when WONK is under 0.5, and at its smallest optical sizes
// whatever WONK is (the condition on wght, -1 to 0 normalized, is every
// weight up to the default, 900, which is the heaviest). The glyph numbers are those
// HarfBuzz 11 shapes at each value, which a check of the whole grid of
// opsz 9, 10, 18, 72, 144, wght 100, 300, 500, 900, SOFT 0, 100 and WONK 0,
// 0.4, 0.6, 1 matched for every character of the font and of its italic.
const testFrauncesFont = "../tests/fonts/Fraunces-Variable.ttf"

// testCmapGlyph returns the glyph the cmap of a font maps the character to.
func testCmapGlyph(t *testing.T, font []byte, c rune) int {
	in := &fontInstancer{font: sfntData(font)}
	in.readTables()
	chars, gids := readUnicodeCmap(in.tables["cmap"])
	for i, char := range chars {
		if char == int(c) {
			return gids[i]
		}
	}
	t.Fatalf("the font does not map %q", c)
	return 0
}

func testFraunces(t *testing.T, axes map[string]float32) []byte {
	buf, err := os.ReadFile(testFrauncesFont)
	if err != nil {
		t.Fatal(err)
	}
	instance, err := InstanceFont(buf, axes)
	if err != nil {
		t.Fatal(err)
	}
	return instance
}

func TestInstanceFontRvrnSwapsTheGlyphsOfTheAxes(t *testing.T) {
	wonky := map[rune]int{'h': 37, 'm': 43, 'n': 45, 's': 51, '&': 60, 'a': 29}
	upright := map[rune]int{'h': 38, 'm': 44, 'n': 46, 's': 52, '&': 61, 'a': 29}
	for _, test := range []struct {
		axes map[string]float32
		want map[rune]int
	}{
		{map[string]float32{"opsz": 72, "wght": 400, "WONK": 0}, upright},
		{map[string]float32{"opsz": 72, "wght": 400, "WONK": 0.4}, upright},
		{map[string]float32{"opsz": 72, "wght": 400, "WONK": 0.6}, wonky},
		{map[string]float32{"opsz": 72, "wght": 400, "WONK": 1}, wonky},
		{map[string]float32{"opsz": 72, "wght": 400}, wonky},  // WONK 1, its default
		{map[string]float32{"opsz": 9, "wght": 400}, upright}, // Small
		{map[string]float32{"opsz": 9, "wght": 900}, upright}, // Small, at any weight
		{map[string]float32{"opsz": 144, "wght": 100}, wonky}, // Large
		{map[string]float32{"opsz": 144, "WONK": 0}, upright},
	} {
		instance := testFraunces(t, test.axes)
		for c, gid := range test.want {
			if got := testCmapGlyph(t, instance, c); got != gid {
				t.Errorf("%v: %q is glyph %d, not %d", test.axes, c, got, gid)
			}
		}
	}
}

// An accented letter is swapped as its letter is: ñ, glyph 577, for its
// upright form, 583.
func TestInstanceFontRvrnSwapsTheAccentedLetters(t *testing.T) {
	if got := testCmapGlyph(t, testFraunces(t, map[string]float32{"WONK": 0}), 'ñ'); got != 583 {
		t.Errorf("ñ is glyph %d, not 583", got)
	}
}

// A font without rvrn, and Fraunces where its rvrn swaps nothing, keep the
// cmap of the font, byte for byte.
func TestInstanceFontKeepsTheCmapWhereRvrnSwapsNothing(t *testing.T) {
	for _, test := range []struct {
		font, instance []byte
	}{
		{testReadVariableFont(t), testInstance(t, map[string]float32{"wght": 350})},
		{nil, testFraunces(t, map[string]float32{"opsz": 72, "wght": 400, "WONK": 1})},
	} {
		font := test.font
		if font == nil {
			var err error
			if font, err = os.ReadFile(testFrauncesFont); err != nil {
				t.Fatal(err)
			}
		}
		a := &fontInstancer{font: sfntData(font)}
		a.readTables()
		b := &fontInstancer{font: sfntData(test.instance)}
		b.readTables()
		if !bytes.Equal(a.tables["cmap"], b.tables["cmap"]) {
			t.Error("the instance's cmap is not the font's")
		}
	}
}

// The cmap written maps each character the font maps, to the glyph of the
// font or the one rvrn swaps in, in its format 4 and in its format 12
// subtable; and PDFjet's font reader reads it.
func TestInstanceFontRvrnCmapIsComplete(t *testing.T) {
	buf, err := os.ReadFile(testFrauncesFont)
	if err != nil {
		t.Fatal(err)
	}
	f := &fontInstancer{font: sfntData(buf)}
	f.readTables()
	chars, gids := readUnicodeCmap(f.tables["cmap"])
	instance := testFraunces(t, map[string]float32{"WONK": 0})
	in := &fontInstancer{font: sfntData(instance)}
	in.readTables()
	cmap := in.tables["cmap"]
	if cmap.u16(2) != 2 || cmap.u16(4) != 3 || cmap.u16(6) != 1 || cmap.u16(12) != 3 || cmap.u16(14) != 10 {
		t.Fatal("the cmap is not of a format 4 (3, 1) and a format 12 (3, 10) subtable")
	}
	// The 22 glyphs rvrn swaps when WONK is off, by fontTools
	swapped := map[int]int{37: 38, 43: 44, 45: 46, 51: 52, 60: 61, 545: 548, 546: 549, 547: 550,
		573: 574, 575: 581, 576: 582, 577: 583, 578: 584, 579: 585, 580: 586, 625: 632, 626: 633,
		627: 634, 628: 635, 629: 636, 630: 637, 631: 638}
	for _, format4 := range []bool{true, false} {
		// The subtable read alone: the other one's record left out
		alone := append(sfntData{}, cmap...)
		putU16(alone, 2, 1)
		if !format4 {
			copy(alone[4:12], cmap[12:20])
		}
		got, glyphs := readUnicodeCmap(alone)
		want := 0
		for i, c := range chars {
			if format4 && c > 0xFFFF {
				continue
			}
			want++
			gid := gids[i]
			if to, ok := swapped[gid]; ok {
				gid = to
			}
			j := 0
			for j < len(got) && got[j] != c {
				j++
			}
			if j == len(got) || glyphs[j] != gid {
				t.Errorf("format 4 %v: U+%04X maps to the wrong glyph", format4, c)
			}
		}
		if len(got) != want {
			t.Errorf("format 4 %v: %d characters, not %d", format4, len(got), want)
		}
	}
	// PDFjet's font reader maps n to the upright n
	font := NewFontFromBytes(NewPDF(bufio.NewWriter(new(bytes.Buffer))), instance)
	if gid := font.unicodeToGID.get('n'); gid != 46 {
		t.Errorf("the font of the instance maps n to glyph %d, not 46", gid)
	}
}

// The FNV-1a hashes and sizes of instances, which the other ports' tests
// expect of theirs too. IBM Plex Sans has rvrn as well: at wght 100 it swaps
// the fraction slash and the naira and won signs, 90 characters over its
// axes, as HarfBuzz does.
func TestInstanceFontRvrnBytes(t *testing.T) {
	for _, test := range []struct {
		path string
		axes map[string]float32
		hash uint64
		size int
	}{
		{testFrauncesFont, map[string]float32{"opsz": 72, "wght": 400, "WONK": 0}, 0x1ed1a6718b7a53c6, 89668},
		{testFrauncesFont, map[string]float32{"opsz": 72, "wght": 400, "WONK": 1}, 0x4d971d4beba6dec0, 80556},
		{"../tests/fonts/Fraunces-Italic-Variable.ttf", map[string]float32{"opsz": 9, "wght": 300}, 0xee402c7bf3b3e49d, 113844},
		{testVariableFont, map[string]float32{"wght": 100}, 0x109469223de26d02, 331780},
	} {
		buf, err := os.ReadFile(test.path)
		if err != nil {
			t.Fatal(err)
		}
		instance, err := InstanceFont(buf, test.axes)
		if err != nil {
			t.Fatal(err)
		}
		hash := uint64(0xcbf29ce484222325)
		for _, b := range instance {
			hash = (hash ^ uint64(b)) * 0x100000001b3
		}
		if hash != test.hash || len(instance) != test.size {
			t.Errorf("%s %v: %#x, %d bytes", test.path, test.axes, hash, len(instance))
		}
	}
}
