// varrvrn_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bufio"
	"bytes"
	"encoding/binary"
	"os"
	"slices"
	"testing"
	"time"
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

// testFrauncesWithCmap returns Fraunces with its cmap table pointed at the
// table given, appended at the end of the file.
func testFrauncesWithCmap(t *testing.T, cmap []byte) []byte {
	font, err := os.ReadFile(testFrauncesFont)
	if err != nil {
		t.Fatal(err)
	}
	n := int(binary.BigEndian.Uint16(font[4:]))
	for i := 0; i < n; i++ {
		record := 12 + 16*i
		if string(font[record:record+4]) == "cmap" {
			for len(font)%4 != 0 {
				font = append(font, 0)
			}
			binary.BigEndian.PutUint32(font[record+8:], uint32(len(font)))
			binary.BigEndian.PutUint32(font[record+12:], uint32(len(cmap)))
			return append(font, cmap...)
		}
	}
	t.Fatal("no cmap")
	return nil
}

// A cmap of format 12 whose 20,000 groups each map U+0020 to U+10FFFF, a
// font made to be read for hours, is read once: each group maps only the
// characters past those of the groups before it, as PDFjet's font reader
// reads it. The first group wins, so n is the glyph of its place in it.
func TestInstanceFontRvrnCmapOfRepeatedGroupsReadOnce(t *testing.T) {
	const groups = 20000
	cmap := binary.BigEndian.AppendUint16(nil, 0)
	cmap = binary.BigEndian.AppendUint16(cmap, 1)
	cmap = binary.BigEndian.AppendUint16(cmap, 3)
	cmap = binary.BigEndian.AppendUint16(cmap, 10)
	cmap = binary.BigEndian.AppendUint32(cmap, 12)
	cmap = binary.BigEndian.AppendUint16(cmap, 12)
	cmap = binary.BigEndian.AppendUint16(cmap, 0)
	cmap = binary.BigEndian.AppendUint32(cmap, 16+12*groups)
	cmap = binary.BigEndian.AppendUint32(cmap, 0)
	cmap = binary.BigEndian.AppendUint32(cmap, groups)
	for i := 0; i < groups; i++ {
		cmap = binary.BigEndian.AppendUint32(cmap, 0x20)
		cmap = binary.BigEndian.AppendUint32(cmap, 0x10FFFF)
		cmap = binary.BigEndian.AppendUint32(cmap, 0)
	}
	font := testFrauncesWithCmap(t, cmap)
	start := time.Now()
	if _, err := InstanceFont(font, map[string]float32{"WONK": 0}); err != nil {
		t.Fatal(err)
	}
	if took := time.Since(start); took > 10*time.Second {
		t.Errorf("the instance took %v", took)
	}
}

// A GSUB whose rvrn feature names 32,000 lookups, each of a subtable that
// covers every glyph, which would pass over 65,535 glyphs 32,000 times, has
// its rvrn left out: more work than its size allows, and the font's cmap is
// kept.
func TestRvrnSubstitutionsOfTooManyLookupsLeftOut(t *testing.T) {
	const lookups = 32000 // as many as the 16-bit offsets of the lookup list reach
	u16 := binary.BigEndian.AppendUint16
	// The header, version 1.0: the script list, unused, at 10, the feature
	// list after it, then the lookup list
	featureList := 10 + 2
	feature := featureList + 2 + 6
	lookupList := feature + 4 + 2*lookups
	lookup := lookupList + 2 + 2*lookups
	subtable := lookup + 8
	coverage := subtable + 6
	gsub := u16(nil, 1)
	gsub = u16(gsub, 0)
	gsub = u16(gsub, 10)
	gsub = u16(gsub, uint16(featureList))
	gsub = u16(gsub, uint16(lookupList))
	gsub = u16(gsub, 0) // the script list: no scripts
	gsub = u16(gsub, 1)
	gsub = append(gsub, "rvrn"...)
	gsub = u16(gsub, uint16(feature-featureList))
	gsub = u16(gsub, 0)
	gsub = u16(gsub, lookups)
	for i := 0; i < lookups; i++ {
		gsub = u16(gsub, uint16(i))
	}
	gsub = u16(gsub, lookups)
	for i := 0; i < lookups; i++ {
		gsub = u16(gsub, uint16(lookup-lookupList)) // every lookup the same
	}
	gsub = u16(gsub, 1) // single substitution
	gsub = u16(gsub, 0)
	gsub = u16(gsub, 1)
	gsub = u16(gsub, uint16(subtable-lookup))
	gsub = u16(gsub, 1) // format 1: a delta of 1
	gsub = u16(gsub, uint16(coverage-subtable))
	gsub = u16(gsub, 1)
	gsub = u16(gsub, 2) // coverage format 2: one range, 0 to 65,535
	gsub = u16(gsub, 1)
	gsub = u16(gsub, 0)
	gsub = u16(gsub, 0xFFFF)
	gsub = u16(gsub, 0)
	start := time.Now()
	defer func() {
		r := recover()
		if _, ok := r.(varFontError); !ok {
			t.Errorf("rvrn of %d lookups: %v, not left out", lookups, r)
		}
		if took := time.Since(start); took > 10*time.Second {
			t.Errorf("rvrn of %d lookups took %v", lookups, took)
		}
	}()
	rvrnSubstitutions(sfntData(gsub), nil, 0xFFFF)
}

// testRvrnSeedTables returns the tables of the tag of Fraunces, Fraunces
// Italic and IBM Plex Sans Variable, the fuzzers' seeds.
func testRvrnSeedTables(f *testing.F, tag string) [][]byte {
	var tables [][]byte
	for _, path := range []string{testFrauncesFont, "../tests/fonts/Fraunces-Italic-Variable.ttf",
		"../tests/fonts/IBMPlexSans-Variable.ttf"} {
		font, err := os.ReadFile(path)
		if err != nil {
			f.Fatal(err)
		}
		in := &fontInstancer{font: sfntData(font)}
		in.readTables()
		tables = append(tables, append([]byte(nil), in.tables[tag]...))
	}
	return tables
}

// testRvrnRecover lets a varFontError pass, the error of a table that
// cannot be read, and fails on any other panic.
func testRvrnRecover(t *testing.T) {
	if r := recover(); r != nil {
		if _, ok := r.(varFontError); !ok {
			t.Fatalf("a panic that is not a varFontError: %v", r)
		}
	}
}

// Any GSUB table and coordinates: the glyphs rvrn swaps, or a varFontError,
// never another panic, and each swap a glyph of the font.
func FuzzRvrnSubstitutions(f *testing.F) {
	for _, gsub := range testRvrnSeedTables(f, "GSUB") {
		f.Add(gsub, 0.0, 0.0, 0.0, -1.0, 3000)
		f.Add(gsub, 1.0, -1.0, 0.5, 0.0, 3000)
	}
	f.Fuzz(func(t *testing.T, gsub []byte, a, b, c, d float64, numGlyphs int) {
		numGlyphs &= 0xFFFF
		defer testRvrnRecover(t)
		for from, to := range rvrnSubstitutions(sfntData(gsub), []float64{a, b, c, d}, numGlyphs) {
			if from < 0 || from >= numGlyphs || to < 0 || to >= numGlyphs || from == to {
				t.Fatalf("a swap of %d to %d, of %d glyphs", from, to, numGlyphs)
			}
		}
	})
}

// Any cmap table: its characters and glyphs, or a varFontError, never
// another panic; and the cmap written of them is read as the same.
func FuzzUnicodeCmap(f *testing.F) {
	for _, cmap := range testRvrnSeedTables(f, "cmap") {
		f.Add(cmap)
	}
	f.Fuzz(func(t *testing.T, cmap []byte) {
		defer testRvrnRecover(t)
		chars, gids := readUnicodeCmap(sfntData(cmap))
		again, againGids := readUnicodeCmap(sfntData(writeUnicodeCmap(chars, gids)))
		if !slices.Equal(chars, again) || !slices.Equal(gids, againGids) {
			t.Fatalf("%d characters read, %d read again", len(chars), len(again))
		}
	})
}

// A GSUB whose rvrn lookup has 32,000 subtables, the same one each time,
// which covers one glyph, so that each of 65,535 glyphs would be looked up
// in all of them, has its rvrn left out: the work of a lookup is its glyphs
// times its subtables. It took 16 s when only the glyphs were counted.
func TestRvrnSubstitutionsOfTooManySubtablesLeftOut(t *testing.T) {
	const subtables = 32000 // as many as the 16-bit offsets of the lookup reach
	u16 := func(b []byte, v int) []byte { return binary.BigEndian.AppendUint16(b, uint16(v)) }
	featureList := 12
	feature := featureList + 8
	lookupList := feature + 6
	lookup := lookupList + 4
	subtable := lookup + 6 + 2*subtables
	coverage := subtable + 6
	var gsub []byte
	for _, v := range []int{1, 0, 10, featureList, lookupList, 0, 1} {
		gsub = u16(gsub, v)
	}
	gsub = append(gsub, "rvrn"...)
	for _, v := range []int{feature - featureList, 0, 1, 0, 1, lookup - lookupList, 1, 0, subtables} {
		gsub = u16(gsub, v)
	}
	for i := 0; i < subtables; i++ {
		gsub = u16(gsub, subtable-lookup) // every subtable the same
	}
	for _, v := range []int{1, coverage - subtable, 1, 1, 1, 0} { // a delta of 1, of glyph 0 only
		gsub = u16(gsub, v)
	}
	start := time.Now()
	defer func() {
		r := recover()
		if _, ok := r.(varFontError); !ok {
			t.Errorf("rvrn of %d subtables: %v, not left out", subtables, r)
		}
		if took := time.Since(start); took > 10*time.Second {
			t.Errorf("rvrn of %d subtables took %v", subtables, took)
		}
	}()
	rvrnSubstitutions(sfntData(gsub), nil, 0xFFFF)
}
