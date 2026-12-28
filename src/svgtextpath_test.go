// svgtextpath_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"math"
	"strings"
	"testing"
	"time"

	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// The texts of the SVG images on a path, a textPath element.

const testLinePath = `<defs><path id="l" d="M20 50 H220"/></defs>`

// testLetters returns the letters of the texts of the SVG image drawn, in
// Helvetica, by their characters, "a", or "a2" for the second a.
func testLetters(t *testing.T, svg string) map[string]svgLetter {
	t.Helper()
	image, err := NewSVGImage(strings.NewReader(`<svg width="300" height="300">` + svg + `</svg>`))
	if err != nil {
		t.Fatal(err)
	}
	pdf := testNewPDF()
	image.SetFont(testHelvetica(pdf))
	image.DrawOn(NewPage(pdf, letter.Portrait()))
	letters := make(map[string]svgLetter)
	for _, path := range image.paths {
		for _, run := range path.text.runs {
			if run.curve == nil && run.text != "" {
				letters[run.text] = svgLetter{x: float64(run.px), y: float64(run.py), cos: 1.0}
			}
			for _, letter := range run.letters {
				name := letter.text
				if _, found := letters[name]; found {
					name += "2"
				}
				letters[name] = letter
			}
		}
	}
	return letters
}

func testAt(t *testing.T, name string, letter svgLetter, x, y, degrees float64) {
	t.Helper()
	angle := math.Atan2(letter.sin, letter.cos) * 180.0 / math.Pi
	if letter.width == 0.0 && letter.text != "" || math.Abs(letter.x-x) > 0.02 || math.Abs(letter.y-y) > 0.02 ||
		math.Abs(angle-degrees) > 0.5 {
		t.Errorf("%s: %q at %.2f %.2f, turned %.1f, not %.2f %.2f, %.1f", name, letter.text, letter.x, letter.y, angle,
			x, y, degrees)
	}
}

func TestSVGTextPathPlacesTheLettersAlongThePath(t *testing.T) {
	// A letter of Helvetica of 10 points: a and b are 5.56 wide, c is 5
	for _, test := range []struct {
		name, svg string
		at        map[string][3]float64
	}{
		{"line", `<textPath href="#l">abc</textPath>`,
			map[string][3]float64{"a": {20, 50, 0}, "b": {25.56, 50, 0}, "c": {31.12, 50, 0}}},
		{"startOffset", `<textPath href="#l" startOffset="30">a</textPath>`, map[string][3]float64{"a": {50, 50, 0}}},
		{"percent", `<textPath href="#l" startOffset="25%">a</textPath>`, map[string][3]float64{"a": {70, 50, 0}}},
		{"anchor", `<textPath href="#l" startOffset="50%" text-anchor="middle">ab</textPath>`,
			map[string][3]float64{"a": {114.44, 50, 0}, "b": {120, 50, 0}}},
		{"end", `<textPath href="#l">a</textPath>b`, map[string][3]float64{"b": {220, 50, 0}}},
		{"tspans", `<textPath href="#l">a<tspan x="100" y="7">b</tspan><tspan dx="4" dy="-6">c</tspan></textPath>`,
			map[string][3]float64{"a": {20, 50, 0}, "b": {120, 50, 0}, "c": {129.56, 44, 0}}},
		{"side", `<textPath href="#l" side="right">a</textPath>`, map[string][3]float64{"a": {220, 50, 180}}},
		{"path", `<textPath path="M9 9 V99" href="#l">a</textPath>`, map[string][3]float64{"a": {9, 9, 90}}},
		{"past the ends", `<textPath href="#l" startOffset="-4">ab</textPath><textPath href="#l" startOffset="196">cd` +
			`</textPath>`, map[string][3]float64{"b": {21.56, 50, 0}, "c": {216, 50, 0}}},
		{"marks", `<textPath href="#l">é b</textPath>`,
			map[string][3]float64{"é": {20, 50, 0}, "b": {28.34, 50, 0}}},
	} {
		letters := testLetters(t, testLinePath+`<text font-size="10">`+test.svg+`</text>`)
		for name, at := range test.at {
			testAt(t, test.name, letters[name], at[0], at[1], at[2])
		}
		if test.name != "end" && len(letters) != len(test.at) {
			t.Errorf("%s: %d letters", test.name, len(letters))
		}
	}
	// The x, dx and dy of the text move the text on the path, and its y does not
	letters := testLetters(t, testLinePath+`<text font-size="10" x="40" y="9" dx="3" dy="5">
		<textPath href="#l">a</textPath></text>`)
	testAt(t, "text", letters["a"], 63, 55, 0)
	// The transform of the path, its pathLength, and a shape
	letters = testLetters(t, `<rect id="r" x="10" y="10" width="50" height="100" pathLength="30" `+
		`transform="translate(5 0)" fill="none"/><text font-size="10"><textPath href="#r" startOffset="6">a</textPath></text>`)
	testAt(t, "shape", letters["a"], 65, 20, 90)
}

func TestSVGTextPathTurnsTheLettersOnACurve(t *testing.T) {
	// A half circle of a radius of 100, from its left to its right
	arc := `<path id="c" fill="none" d="M50 150 A100 100 0 0 1 250 150"/>`
	letters := testLetters(t, arc+`<text font-size="10"><textPath href="#c" startOffset="50%" `+
		`text-anchor="middle">a</textPath></text>`)
	testAt(t, "top", letters["a"], 147.22, 50, 0)
	letters = testLetters(t, arc+`<text font-size="10"><textPath href="#c" startOffset="78.54" `+
		`text-anchor="middle">a</textPath></text>`)
	x := 150.0 - 100.0*math.Sqrt2/2.0
	testAt(t, "eighth", letters["a"], x-2.78*math.Sqrt2/2.0, 150.0-100.0*math.Sqrt2/2.0+2.78*math.Sqrt2/2.0, -45)
}

func TestSVGTextPathOfNoPathIsNotDrawn(t *testing.T) {
	for _, svg := range []string{
		`<textPath href="#none">a</textPath>`, `<textPath>a</textPath>`, `<textPath path="M9 9">a</textPath>`,
		`<textPath href="#l"><textPath href="#l">a</textPath></textPath>`, `<textPath href="#t">a</textPath>`,
	} {
		if letters := testLetters(t, testLinePath+`<text id="t" font-size="10">`+svg+`</text>`); len(letters) != 0 {
			t.Errorf("%s: %v", svg, letters)
		}
	}
}

func TestSVGTextPathIsTextInOneTextObject(t *testing.T) {
	content, _ := testMaskPDF(t, `<text font-size="10" fill="red"><textPath path="M20 50 V200">ab</textPath></text>`,
		compliance.PDF_1_7)
	if strings.Count(content, "BT\n") != 1 || strings.Count(content, "0 -1 1 0 20 742 Tm\n") != 1 ||
		strings.Count(content, " Tm\n") != 2 {
		t.Errorf("content %q", content)
	}
	// A gradient is across all of it, and a clip path clips with it
	_, pdf := testMaskPDF(t, `<linearGradient id="g"><stop stop-color="red"/><stop offset="1" stop-color="blue"/>`+
		`</linearGradient><clipPath id="c"><text font-size="10"><textPath path="M0 90 H90">abc</textPath></text></clipPath>`+
		`<text font-size="10" fill="url(#g)"><textPath path="M20 50 V200">ab</textPath></text>`+
		`<rect width="99" height="99" clip-path="url(#c)"/>`, compliance.PDF_1_7)
	if forms := testMaskForms(pdf); len(forms) != 1 || strings.Count(forms[0], " Tm\n") != 2 {
		t.Errorf("forms %q", forms)
	}
	if strings.Count(pdf, "7 Tr\n") != 1 || strings.Count(pdf, " Tm\n") != 5 {
		t.Errorf("%d matrices", strings.Count(pdf, " Tm\n"))
	}
}

func TestSVGTextPathsReadAPathOnce(t *testing.T) {
	path := `<path id="p" fill="none" d="M0 0` + strings.Repeat(` c1 1 2 2 3 0`, 50000) + `"/>`
	start := time.Now()
	testLetters(t, path+strings.Repeat(`<text font-size="3"><textPath href="#p" startOffset="50%">ab</textPath></text>`,
		20000))
	if took := time.Since(start); took > fuzzRaceTime*2*time.Second {
		t.Errorf("took %v", took)
	}
}
