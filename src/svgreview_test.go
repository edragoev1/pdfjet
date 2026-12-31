package pdfjet

/**
 * svgreview_test.go
 *
 * Copyright 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */

import (
	"math"
	"slices"
	"strings"
	"testing"

	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

const testHalf = `<g id="h" style="transform-box:fill-box;transform-origin:center;transform:rotate(45deg)">` +
	`<rect width="50%" height="10"/></g>`

// Each pair is drawn the same: what a browser draws for the first is plain in
// the second.
func TestSVGTheSameIsDrawnForTheSame(t *testing.T) {
	const rect = `<rect width="40" height="30"/>`
	const stops = `<stop stop-color="red"/><stop offset="1" stop-color="blue"/>`
	for _, pair := range [][3]string{
		// A font is before the font-size that is after it
		{"font", `<text y="50" style="font:10px serif;font-size:30px">a</text>`,
			`<text y="50" font-family="serif" font-size="30">a</text>`},
		{"font last", `<text y="50" style="font-size:30px;font:10px serif">a</text>`,
			`<text y="50" font-family="serif" font-size="10">a</text>`},
		// A size that is no length leaves the attribute
		{"calc", `<rect width="40" height="30" style="width:calc(1px + 2px);height:none"/>`, rect},
		{"negative", `<rect width="40" height="30" style="width:-4px"/>`, rect},
		{"auto", `<rect width="40" height="30" rx="5" style="rx:auto"/>`, rect},
		{"auto width", rect + `<rect width="40" height="30" style="width:auto"/>`, rect},
		{"em", `<rect width="4" height="30" font-size="10" style="width:4em"/>`, rect},
		{"negative x", `<rect x="4" width="40" height="30" style="x:-9px"/>`, `<rect x="-9" width="40" height="30"/>`},
		// An svg element in another has those of its attributes
		{"nested", `<svg x="5" width="40" height="30" style="x:20px;width:9px">` + rect + `</svg>`,
			`<svg x="5" width="40" height="30">` + rect + `</svg>`},
		// What is not inherited is not taken from the element around it
		{"unset", `<g opacity=".5"><rect width="40" height="30" style="opacity:unset"/>` +
			`</g>`, `<g opacity=".5">` + rect + `</g>`},
		{"no variable", `<g opacity=".5"><rect width="40" height="30" style="opacity:var(--none)"/></g>`,
			`<g opacity=".5">` + rect + `</g>`},
		{"inherit", `<g opacity=".5"><rect width="40" height="30" style="opacity:inherit"/></g>`,
			`<g opacity=".5"><rect width="40" height="30" opacity=".5"/></g>`},
		{"unset fill", `<g fill="red"><rect width="40" height="30" fill="lime" style="fill:unset"/></g>`,
			`<g fill="red">` + rect + `</g>`},
		// Lengths in the font size
		{"pattern", `<pattern id="p" font-size="10" width="2em" height="4ex" patternUnits="userSpaceOnUse">` +
			`<circle r="9"/></pattern><rect width="40" height="30" fill="url(#p)"/>`,
			`<pattern id="p" width="20" height="20" patternUnits="userSpaceOnUse">` +
				`<circle r="9"/></pattern><rect width="40" height="30" fill="url(#p)"/>`},
		{"gradient", `<linearGradient id="g" font-size="10" x2="3em" gradientUnits="userSpaceOnUse">` + stops +
			`</linearGradient><rect width="40" height="30" fill="url(#g)"/>`,
			`<linearGradient id="g" x2="30" gradientUnits="userSpaceOnUse">` + stops +
				`</linearGradient><rect width="40" height="30" fill="url(#g)"/>`},
		{"marker", `<marker id="m" font-size="10" markerWidth="2em" markerHeight="1em" refX=".5em">` + rect +
			`</marker><path d="M20 20H50" marker-end="url(#m)"/>`,
			`<marker id="m" markerWidth="20" markerHeight="10" refX="5">` + rect +
				`</marker><path d="M20 20H50" marker-end="url(#m)"/>`},
		// The variables of a stop
		{"stop-opacity", `<g style="--o:.2"><linearGradient id="g"><stop stop-color="red" style="stop-opacity:var(--o)"/>` +
			`</linearGradient></g><rect width="40" height="30" fill="url(#g)"/>`,
			`<linearGradient id="g"><stop stop-color="red" stop-opacity=".2"/></linearGradient>` +
				`<rect width="40" height="30" fill="url(#g)"/>`},
		// The fill-box of a group and a use is that of what is in it
		{"fill-box", `<g style="transform-box:fill-box;transform-origin:center;transform:scale(2)">` +
			`<rect x="20" y="20" width="10" height="10"/><g transform="translate(20 20)">` +
			`<rect x="20" y="20" width="10" height="10"/>` +
			`</g></g>`, `<g transform="translate(35 35) scale(2) translate(-35 -35)">` +
			`<rect x="20" y="20" width="10" height="10"/>` +
			`<g transform="translate(20 20)"><rect x="20" y="20" width="10" height="10"/></g></g>`},
		{"fill-box use", `<defs><rect id="r" x="20" y="20" width="10" height="10"/></defs><use href="#r" x="10" ` +
			`style="transform-box:fill-box;transform-origin:0 0;transform:scale(2)"/>`,
			`<g transform="translate(30 20) scale(2)"><rect width="10" height="10"/></g>`},
		{"fill-box symbol", `<symbol id="s" style="transform-box:fill-box;transform-origin:0 0;transform:scale(2)">` +
			`<rect x="20" y="20" width="10" height="10"/></symbol><use href="#s" width="50" height="50"/>`,
			`<defs><symbol id="s" style="transform-box:fill-box;transform-origin:0 0;transform:scale(2)">` +
				`<rect x="20" y="20" width="10" height="10"/></symbol></defs><use href="#s" width="50" height="50"/>`},
		{"fill-box in two viewports", testHalf + `<svg width="40" height="40"><use href="#h"/></svg>`,
			testHalf + `<svg width="40" height="40"><g style="transform-box:fill-box;transform-origin:center;` +
				`transform:rotate(45deg)"><rect width="50%" height="10"/></g></svg>`},
		{"fill-box around", `<g style="transform-box:fill-box;transform-origin:0 0;transform:scale(2)">` +
			`<g style="transform-box:fill-box;transform-origin:0 0;transform:scale(3)">` +
			`<rect x="20" y="20" width="10" height="10"/>` +
			`</g></g>`, `<g transform="translate(20 20) scale(6)"><rect width="10" height="10"/></g>`},
	} {
		got := testDrawSVGAsItIs(t, `<svg width="100" height="100">`+pair[1]+`</svg>`)
		want := testDrawSVGAsItIs(t, `<svg width="100" height="100">`+pair[2]+`</svg>`)
		if got != want || !strings.Contains(got, "\n") {
			t.Errorf("%s: %q\nnot %q", pair[0], got, want)
		}
	}
}

func TestSVGTheSizeOfTheRootInItsStyle(t *testing.T) {
	for _, test := range []struct {
		attributes string
		w, h       float32
	}{
		{`width="80" height="40" style="width:100%;height:auto"`, 80, 40},
		{`width="80" height="40" style="width:calc(1px);height:9vh"`, 80, 40},
		{`width="80" height="40" style="width:20px;height:2em;font-size:10px"`, 20, 20},
		{`width="2em" height="1ex"`, 32, 8},
	} {
		image := testNewSVG(t, `<svg `+test.attributes+`><rect width="9" height="9"/></svg>`)
		if image.GetWidth() != test.w || image.GetHeight() != test.h {
			t.Errorf("%s: %v x %v", test.attributes, image.GetWidth(), image.GetHeight())
		}
	}
}

func TestSVGTheRegionOfAFilterInTheFontSize(t *testing.T) {
	const rect = `<rect x="50" y="50" width="60" height="40" filter="url(#f)"/>`
	const flood = `color-interpolation-filters="sRGB"><feFlood flood-color="blue" `
	for _, filter := range []string{
		`<filter id="f" font-size="10" ` + flood + `x="6em" y="6em" width="2em" height="1em"/></filter>`,
		`<filter id="f" font-size="10" filterUnits="userSpaceOnUse" x="6em" y="6em" ` +
			`width="2em" height="1em" ` + flood + `/>` +
			`<feTile/></filter>`,
	} {
		at := testFilterPixels(t, filter+rect)
		testPixelIs(t, filter, at(75, 65), [4]int{0, 0, 255, 255})
		testPixelIs(t, filter, at(85, 65), [4]int{})
		testPixelIs(t, filter, at(75, 75), [4]int{})
	}
}

func TestSVGTheVariablesOfAFlood(t *testing.T) {
	at := testFilterPixels(t, `<g style="--o:.2"><filter id="f" color-interpolation-filters="sRGB">`+
		`<feFlood flood-color="blue" style="flood-opacity:var(--o)"/><feTile/></filter></g>`+
		`<rect x="50" y="50" width="60" height="40" filter="url(#f)"/>`)
	testPixelIs(t, "flood", at(75, 65), [4]int{0, 0, 255, 51})
}

func TestSVGTheBiasOfAConvolution(t *testing.T) {
	// The bias is of what is there: none is added around the shape
	at := testFilterPixels(t, `<filter id="f" color-interpolation-filters="sRGB">`+
		`<feConvolveMatrix order="1" kernelMatrix="0" `+
		`divisor="1" bias=".5"/></filter><rect x="50" y="50" width="60" height="40" fill-opacity=".4" filter="url(#f)"/>`)
	if _, alpha := 0, at(75, 65)[3]; alpha < 48 || alpha > 54 {
		t.Error(alpha)
	}
	testPixelIs(t, "around", at(47, 47), [4]int{})
}

func TestSVGATextLengthAroundAnother(t *testing.T) {
	end := func(content, attributes string) float64 {
		image := testNewSVG(t, `<svg width="300" height="100"><text y="50" font-size="20"><tspan `+attributes+`>`+content+
			`</tspan><tspan>|</tspan></text></svg>`)
		image.DrawOn(testNewPage())
		runs := image.paths[0].text.runs
		last := runs[len(runs)-1]
		if len(last.letters) > 0 {
			return last.letters[0].x
		}
		return float64(last.px)
	}
	for _, adjust := range []string{"", ` lengthAdjust="spacingAndGlyphs"`} {
		for _, content := range []string{
			`AV<tspan textLength="30">At</tspan>o`,
			`<tspan textLength="30">At</tspan>o`,
			`AV<tspan textLength="30">At</tspan>`,
			`<tspan textLength="30">At</tspan>`,
			`A<tspan textLength="60">V<tspan textLength="30">At</tspan>o</tspan>x`,
			`A<tspan>V</tspan>t`,
		} {
			want := 120.0
			if adjust == "" && content == `<tspan textLength="30">At</tspan>` {
				want = 30.0 // One thing has no space to spread
			}
			if got := end(content, `textLength="120"`+adjust); math.Abs(got-want) > 0.02 {
				t.Errorf("%s%s: %v", content, adjust, got)
			}
		}
	}
}

func TestSVGTheClipOfAFilteredGroupInPDFA1(t *testing.T) {
	content, _ := testMaskPDF(t, `<clipPath id="c"><rect x="7" y="7" width="20" height="20"/></clipPath>`+
		`<filter id="f"><feOffset dx="3"/></filter><g clip-path="url(#c)" filter="url(#f)"><rect width="50" height="50"/>`+
		`<rect x="9" width="50" height="50" fill="red"/></g>`, compliance.PDF_A_1B)
	if !strings.Contains(content, "7 785 m\n27 785 l\n") {
		t.Error(content)
	}
}

func TestSVGTheRootOfAFileInAnImage(t *testing.T) {
	const file = `<image width="50" height="50" href="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' ` +
		`width='100' height='100' style='background:red;transform:scale(.5)'%3E%3Crect width='100' height='100' ` +
		`fill='blue'/%3E%3C/svg%3E"/>`
	content := testDrawSVGAsItIs(t, `<svg width="100" height="100">`+file+`</svg>`)
	background, shape := strings.Index(content, "1 0 0 rg\n"), strings.Index(content, "0 0 1 rg\n")
	if background < 0 || shape < background || !strings.Contains(content[shape:], "12.5 779.5 m\n37.5 779.5 l\n") {
		t.Errorf("%q", content)
	}
}

func TestSVGAPictureAddedToAFileIsNotInterpolated(t *testing.T) {
	// The file may be a PDF/A, which does not allow it
	objects := testRead(t, testPDFWithObjects("<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"))
	doc := testNewDoc()
	page := NewPageFromObject(doc.pdf, doc.pdf.GetPageObjects(objects)[0])
	testNewSVG(t, `<svg width="100" height="100">`+testPicture(`width="50" height="50"`)+`</svg>`).DrawOn(page)
	page.Complete(&objects)
	pictures := 0
	for _, obj := range objects {
		if slices.Contains(obj.dict, "/Image") {
			pictures++
		}
		if slices.Contains(obj.dict, "/Interpolate") {
			t.Error(obj.dict)
		}
	}
	if pictures == 0 {
		t.Error("no picture")
	}
}

func TestSVGFillBoxesInEachOtherAreMeasuredOnce(t *testing.T) {
	const group = `<g style="transform-box:fill-box;transform-origin:center;transform:scale(.99)">`
	testNewSVG(t, `<svg width="100" height="100">`+strings.Repeat(group, 40)+`<rect width="50" height="50"/>`+
		strings.Repeat(`</g>`, 40)+`</svg>`)
}

func TestSVGSinesAreSteady(t *testing.T) {
	turned, ok := parseSVGTransform("rotate(90)", nil)
	if !ok || turned != [6]float64{0, 1, -1, 0, 0, 0} {
		t.Error(turned)
	}
	flat, ok := parseSVGTransform("matrix(1 1.8 0 0 0 0) rotate(10)", nil)
	if !ok || flat[0] != 0.98480775301221 || flat[2] != -0.17364817766693 {
		t.Error(flat)
	}
}

// The tile of a pattern is drawn once for all the runs of a text.
func TestSVGTheTileOfTheRunsOfATextIsDrawnOnce(t *testing.T) {
	work := func(text string) int64 {
		image := testNewSVG(t, `<svg width="300" height="300"><pattern id="p" width="90" height="90" `+
			`patternUnits="userSpaceOnUse"><rect width="50" height="90"/></pattern>`+
			`<filter id="f"><feGaussianBlur stdDeviation="1"/></filter>`+
			`<g filter="url(#f)"><text y="50" fill="url(#p)" font-size="20">`+text+`</text></g></svg>`)
		image.DrawOn(NewPage(testNewPDF(), letter.Portrait()))
		return image.filterWork
	}
	one, four := work("abcd"), work("a<tspan>b</tspan><tspan>c</tspan><tspan>d</tspan>")
	if one == 0 || four > one+one/10 {
		t.Errorf("work of %d for four runs, and %d for one", four, one)
	}
}
