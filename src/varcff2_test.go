// varcff2_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"os"
	"strings"
	"testing"

	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// The variable font of CFF2 outlines of the tests: Source Sans 3 Italic,
// Adobe's variable .otf, of the axis wght 200..900, with avar, HVAR, MVAR
// and GPOS variations.
const testCFF2Font = "../tests/fonts/SourceSans3VF-Italic.otf"

func testReadCFF2Font(t testing.TB) []byte {
	buf, err := os.ReadFile(testCFF2Font)
	if err != nil {
		t.Fatal(err)
	}
	return buf
}

// The SHA-256 of the instances, whose every outline has the operators of
// fontTools 4.69's at the same coordinates and points no more than 0.5 from
// its, and whose every advance width is its; every side bearing, and the
// bounds of the head table and of the FontBBox, are those of the outlines.
// The ports make the same bytes.
func TestInstanceCFF2FontBytes(t *testing.T) {
	font := testReadCFF2Font(t)
	for _, c := range []struct {
		weight float32
		sha256 string
	}{
		{200, "2edbf06af5aeb46ae2ff465b8955be4d4c69175e4e0bea46599b1a16d7f29b40"},
		{250, "9624e0a2c1fd90a300292ed89cddce1a4b6f5ee5dd0838e8307f68c3440bfdbb"},
		{650, "a18aaef67f4fb45aaaebf136aaa9f06f1c38dcc7da46f1dacb0f53fcf1e185e7"},
		{900, "82662e09073b6ebb337eb48d6777cf04bfc2f8af85a1f2501a7f6d6316491d27"},
	} {
		instance, err := InstanceFont(font, map[string]float32{"wght": c.weight})
		if err != nil {
			t.Fatal(err)
		}
		sum := sha256.Sum256(instance)
		if got := hex.EncodeToString(sum[:]); got != c.sha256 {
			t.Errorf("wght %g: SHA-256 %s, want %s", c.weight, got, c.sha256)
		}
	}
}

func TestInstanceCFF2FontTables(t *testing.T) {
	instance, err := InstanceFont(testReadCFF2Font(t), map[string]float32{"wght": 650})
	if err != nil {
		t.Fatal(err)
	}
	in := &fontInstancer{font: sfntData(instance)}
	in.readTables()
	for _, tag := range []string{"CFF ", "head", "hhea", "hmtx", "maxp", "cmap", "name", "OS/2", "post", "GPOS"} {
		if in.tables[tag] == nil {
			t.Errorf("no %s table", tag)
		}
	}
	for _, tag := range []string{"CFF2", "fvar", "avar", "HVAR", "MVAR", "STAT", "BASE"} {
		if in.tables[tag] != nil {
			t.Errorf("a %s table", tag)
		}
	}
	if !bytes.Contains(instance, []byte("SourceSans3Italic_650wght")) {
		t.Error("no PostScript name of the instance")
	}
	// A CID-keyed CFF, the PostScript name in its Name INDEX
	cff := in.tables["CFF "]
	if !bytes.Equal(cff[:4], []byte{1, 0, 4, 4}) || !bytes.Contains(cff[:64], []byte("SourceSans3Italic_650wght")) {
		t.Errorf("the header of the CFF table: % x", cff[:16])
	}
	if string(instance[:4]) != "OTTO" {
		t.Errorf("the sfnt version % x, not OTTO", instance[:4])
	}
	if in.tables["head"].u16(50) != 0 {
		t.Error("indexToLocFormat is not 0")
	}
}

func TestInstanceCFF2FontDrawsTextInAPDF(t *testing.T) {
	vf, err := NewVariableFont(testReadCFF2Font(t))
	if err != nil {
		t.Fatal(err)
	}
	axes := vf.Axes()
	if len(axes) != 1 || axes[0] != (FontAxis{"wght", 200, 200, 900}) {
		t.Errorf("the axes: %v", axes)
	}
	doc := testNewDoc()
	pdf := doc.pdf
	page := NewPage(pdf, letter.Portrait())
	light, err := vf.NewFont(pdf, map[string]float32{"wght": 300})
	if err != nil {
		t.Fatal(err)
	}
	bold, err := vf.NewFont(pdf, map[string]float32{"wght": 650})
	if err != nil {
		t.Fatal(err)
	}
	for i, font := range []*Font{light, bold} {
		font.SetSize(12)
		text := NewTextLine(font, "Hamburgefonstiv")
		text.SetLocation(50, float32(50+20*i))
		text.DrawOn(page)
	}
	out := doc.complete()
	// 300 is the named instance Light, of the name the font gives it
	for _, name := range []string{"+SourceSans3VF-LightItalic", "+SourceSans3Italic_650wght", "/FontFile3"} {
		if !bytes.Contains(out, []byte(name)) {
			t.Errorf("no %s in the PDF", name)
		}
	}
	if light.StringWidth(12, "Hamburg") >= bold.StringWidth(12, "Hamburg") {
		t.Error("the light instance is not narrower than the bold one")
	}
}

func TestInstanceCFF2FontRefusals(t *testing.T) {
	font := testReadCFF2Font(t)
	_, err := InstanceFont(font, map[string]float32{"wdth": 90})
	if err == nil || !strings.Contains(err.Error(), "no axis wdth: its axes are wght") {
		t.Errorf("an unknown axis: %v", err)
	}
	in := &fontInstancer{font: sfntData(font)}
	in.readTables()
	cff2 := in.tables["CFF2"]
	// The table cut short: its tables are where they were, the CFF2 table's
	// length in the directory is the bytes it still has
	cut := append([]byte(nil), font[:len(font)-len(cff2)/2]...)
	_, err = InstanceFont(cut, nil)
	if err == nil || !strings.Contains(err.Error(), "Invalid variable font") {
		t.Errorf("a font cut short: %v", err)
	}
}

// testCharString runs a charstring as the glyph of a CFF2 table of no
// subroutines, with no blends, and returns its outline.
func testCharString(t *testing.T, cs []byte) cff2Glyph {
	t.Helper()
	font := &cff2Font{t: sfntData(cs), charStrings: cffSlices{{0, len(cs)}}, fds: []cff2FD{{}}, fdOf: []int{0}}
	return (&cff2Runner{font: font, work: 1 << 20}).outline(0)
}

// testCSInts appends the operands of a charstring.
func testCSInts(values ...int) []byte {
	var b []byte
	for _, v := range values {
		b = appendCFFInt(b, v)
	}
	return b
}

// Each operator of the path, its points as the Type 2 charstring format
// (Technical Note #5177) describes them.
func TestCFF2CharStringOperators(t *testing.T) {
	cat := func(parts ...[]byte) []byte { return bytes.Join(parts, nil) }
	for _, c := range []struct {
		name   string
		cs     []byte
		ops    string
		points []int
	}{
		{"rmoveto rlineto", cat(testCSInts(10, 20), []byte{21}, testCSInts(5, 0, 0, 5), []byte{5}),
			"MLL", []int{10, 20, 15, 20, 15, 25}},
		{"hmoveto hlineto", cat(testCSInts(10), []byte{22}, testCSInts(5, 6, 7), []byte{6}),
			"MLLL", []int{10, 0, 15, 0, 15, 6, 22, 6}},
		{"vmoveto vlineto", cat(testCSInts(10), []byte{4}, testCSInts(5, 6), []byte{7}),
			"MLL", []int{0, 10, 0, 15, 6, 15}},
		{"rrcurveto", cat(testCSInts(0, 0), []byte{21}, testCSInts(1, 2, 3, 4, 5, 6), []byte{8}),
			"MC", []int{0, 0, 1, 2, 4, 6, 9, 12}},
		{"hhcurveto of dy1", cat(testCSInts(0, 0), []byte{21}, testCSInts(7, 1, 2, 3, 4), []byte{27}),
			"MC", []int{0, 0, 1, 7, 3, 10, 7, 10}},
		{"vvcurveto of dx1", cat(testCSInts(0, 0), []byte{21}, testCSInts(7, 1, 2, 3, 4), []byte{26}),
			"MC", []int{0, 0, 7, 1, 9, 4, 9, 8}},
		{"hvcurveto, the last of dyf", cat(testCSInts(0, 0), []byte{21}, testCSInts(1, 2, 3, 4, 5, 6, 7, 8, 9),
			[]byte{31}), "MCC", []int{0, 0, 1, 0, 3, 3, 3, 7, 3, 12, 9, 19, 17, 28}},
		{"vhcurveto", cat(testCSInts(0, 0), []byte{21}, testCSInts(1, 2, 3, 4), []byte{30}),
			"MC", []int{0, 0, 0, 1, 2, 4, 6, 4}},
		{"rcurveline", cat(testCSInts(0, 0), []byte{21}, testCSInts(1, 2, 3, 4, 5, 6, 7, 8), []byte{24}),
			"MCL", []int{0, 0, 1, 2, 4, 6, 9, 12, 16, 20}},
		{"rlinecurve", cat(testCSInts(0, 0), []byte{21}, testCSInts(7, 8, 1, 2, 3, 4, 5, 6), []byte{25}),
			"MLC", []int{0, 0, 7, 8, 8, 10, 11, 14, 16, 20}},
		{"flex", cat(testCSInts(0, 0), []byte{21}, testCSInts(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 50),
			[]byte{12, 35}), "MCC", []int{0, 0, 1, 2, 4, 6, 9, 12, 16, 20, 25, 30, 36, 42}},
		{"hflex", cat(testCSInts(0, 0), []byte{21}, testCSInts(1, 2, 3, 4, 5, 6, 7), []byte{12, 34}),
			"MCC", []int{0, 0, 1, 0, 3, 3, 7, 3, 12, 3, 18, 0, 25, 0}},
		{"hflex1", cat(testCSInts(0, 0), []byte{21}, testCSInts(1, 2, 3, 4, 5, 6, 7, 8, 9), []byte{12, 36}),
			"MCC", []int{0, 0, 1, 2, 4, 6, 9, 6, 15, 6, 22, 14, 31, 0}},
		{"flex1, dx the larger", cat(testCSInts(0, 0), []byte{21}, testCSInts(10, 1, 10, 1, 10, 1, 10, -1, 10, -1, 10),
			[]byte{12, 37}), "MCC", []int{0, 0, 10, 1, 20, 2, 30, 3, 40, 2, 50, 1, 60, 0}},
		{"flex1, dy the larger", cat(testCSInts(0, 0), []byte{21}, testCSInts(1, 10, 1, 10, 1, 10, -1, 10, -1, 10, 10),
			[]byte{12, 37}), "MCC", []int{0, 0, 1, 10, 2, 20, 3, 30, 2, 40, 1, 50, 0, 60}},
		{"a line with no moveto starts at 0, 0", cat(testCSInts(5, 5), []byte{5}), "ML", []int{0, 0, 5, 5}},
		{"stems and a hintmask of their bytes", cat(testCSInts(1, 2, 3, 4), []byte{1}, testCSInts(5, 6),
			[]byte{19, 0xff}, testCSInts(10, 20), []byte{21}), "M", []int{10, 20}},
		{"a fixed number, 16.16", cat([]byte{255, 0, 2, 0x80, 0}, testCSInts(0), []byte{21}), "M", []int{3, 0}},
	} {
		g := testCharString(t, c.cs)
		if string(g.ops) != c.ops || !slicesEqual(g.points, c.points) {
			t.Errorf("%s: %s %v, want %s %v", c.name, g.ops, g.points, c.ops, c.points)
		}
	}
}

func slicesEqual(a, b []int) bool {
	if len(a) != len(b) {
		return false
	}
	for i := range a {
		if a[i] != b[i] {
			return false
		}
	}
	return true
}

// The charstring written again: the width, each moveto, and its lines and
// curves under one operator, at most 48 operands to it.
func TestCFF2CharStringWritten(t *testing.T) {
	g := cff2Glyph{ops: []byte("MLLCM"), points: []int{10, 20, 15, 20, 15, 25, 16, 26, 17, 27, 18, 28, 0, 0}}
	want := testCSInts(500, 10, 20)
	want = append(want, 21)
	want = append(append(want, testCSInts(5, 0, 0, 5)...), 5)
	want = append(append(want, testCSInts(1, 1, 1, 1, 1, 1)...), 8)
	want = append(append(want, testCSInts(-18, -28)...), 21, 14)
	if got := g.appendCharString(nil, 500); !bytes.Equal(got, want) {
		t.Errorf("% x, want % x", got, want)
	}
	long := cff2Glyph{ops: []byte("M"), points: []int{0, 0}}
	for i := 0; i < 30; i++ {
		long.ops = append(long.ops, 'L')
		long.points = append(long.points, i+1, 0)
	}
	cs := long.appendCharString(nil, 0)
	if n := bytes.Count(cs, []byte{5}); n != 2 {
		t.Errorf("30 lines in %d rlinetos, want 2 (24 and 6)", n)
	}
}

func TestCFF2Blend(t *testing.T) {
	r := &cff2Runner{scalars: []float64{0.5, 0.25}, vsindex: 0}
	// Two values, 100 and 200, the deltas of 100 (10, 40) and of 200 (-20, 8)
	r.stack = []float64{7, 100, 200, 10, 40, -20, 8, 2}
	r.blend()
	if want := []float64{7, 115, 192}; len(r.stack) != 3 || r.stack[0] != want[0] || r.stack[1] != want[1] ||
		r.stack[2] != want[2] {
		t.Errorf("%v, want %v", r.stack, want)
	}
}

func TestCFF2SubroutinesAndTheirLimits(t *testing.T) {
	// A global subroutine 0, number -107 with the bias of 107, that moves
	subr := append(testCSInts(10, 20), 21)
	cs := append(testCSInts(-107), 29)
	data := append(append([]byte(nil), cs...), subr...)
	font := &cff2Font{t: sfntData(data), charStrings: cffSlices{{0, len(cs)}},
		globalSubrs: cffSlices{{len(cs), len(data)}}, fds: []cff2FD{{}}, fdOf: []int{0}}
	g := (&cff2Runner{font: font, work: 1 << 20}).outline(0)
	if string(g.ops) != "M" || !slicesEqual(g.points, []int{10, 20}) {
		t.Errorf("a global subroutine: %s %v", g.ops, g.points)
	}
	// A subroutine that calls itself
	loop := append(testCSInts(-107), 29)
	font = &cff2Font{t: sfntData(loop), charStrings: cffSlices{{0, len(loop)}},
		globalSubrs: cffSlices{{0, len(loop)}}, fds: []cff2FD{{}}, fdOf: []int{0}}
	func() {
		defer func() {
			if r := recover(); r == nil || !strings.Contains(panicError(r).Error(), "too deep") {
				t.Errorf("a subroutine in a loop: %v", r)
			}
		}()
		(&cff2Runner{font: font, work: 1 << 20}).outline(0)
	}()
	for _, c := range []struct{ count, bias int }{{0, 107}, {1239, 107}, {1240, 1131}, {33899, 1131}, {33900, 32768}} {
		if got := subrBias(c.count); got != c.bias {
			t.Errorf("the bias of %d subroutines: %d, want %d", c.count, got, c.bias)
		}
	}
}

// The work of a whole font is limited, not only that of each glyph: a glyph
// of a moveto and 30 lines, 31 operators and 31 points, needs 62 units.
func TestCFF2WorkOfTheFont(t *testing.T) {
	cs := append(testCSInts(0, 0), 21)
	for i := 0; i < 30; i++ {
		cs = append(append(cs, testCSInts(1, 1)...), 5)
	}
	font := &cff2Font{t: sfntData(cs), charStrings: cffSlices{{0, len(cs)}}, fds: []cff2FD{{}}, fdOf: []int{0}}
	if g := (&cff2Runner{font: font, work: 63}).outline(0); len(g.ops) != 31 {
		t.Errorf("63 units of work: %d operators, want 31", len(g.ops))
	}
	defer func() {
		if r := recover(); r == nil || !strings.Contains(panicError(r).Error(), "more work than its size") {
			t.Errorf("50 units of work: %v", r)
		}
	}()
	(&cff2Runner{font: font, work: 50}).outline(0)
}

func TestCFF2Bounds(t *testing.T) {
	// A curve from 0,0 to 100,0 whose control points are at 0,100 and 100,100
	// reaches 75 at its middle, not 100
	g := cff2Glyph{ops: []byte("MC"), points: []int{0, 0, 0, 100, 100, 100, 100, 0}}
	if b := cff2Bounds(&g); b != [4]float64{0, 0, 100, 75} {
		t.Errorf("%v", b)
	}
}

func TestCFF2RealNumbers(t *testing.T) {
	for _, v := range []float64{0.001, -0.5, 1, 0, 1e-5, 123456.75, -2.25e10} {
		d := appendCFFReal(nil, v)
		got, next := readCFFReal(sfntData(d), 1)
		if got != v || next != len(d) {
			t.Errorf("%g: read %g, %d of %d bytes", v, got, next, len(d))
		}
	}
}

// FuzzInstanceCFF2Font: any input makes an instance or returns an error; an
// index out of range, a nil pointer or a hang is a bug.
//
//	go test ./src -run '^$' -fuzz '^FuzzInstanceCFF2Font$' -fuzztime 5m
func FuzzInstanceCFF2Font(f *testing.F) {
	f.Add(testReadCFF2Font(f), float32(450))
	f.Fuzz(func(t *testing.T, data []byte, weight float32) {
		if len(data) > 2<<20 {
			return
		}
		instance, err := InstanceFont(data, map[string]float32{"wght": weight})
		if err == nil && len(instance) == 0 {
			t.Error("no error and no font")
		}
	})
}

func BenchmarkInstanceCFF2Font(b *testing.B) {
	font := testReadCFF2Font(b)
	axes := map[string]float32{"wght": 350}
	for b.Loop() {
		if _, err := InstanceFont(font, axes); err != nil {
			b.Fatal(err)
		}
	}
}
