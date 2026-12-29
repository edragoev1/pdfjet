package pdfjet

import (
	"encoding/base64"
	"fmt"
	"math"
	"strings"
	"testing"
	"time"

	"github.com/edragoev1/pdfjet/v9/src/color"
	"github.com/edragoev1/pdfjet/v9/src/compliance"
)

// The parts of SVG 1.1 and SVG 2 beyond the shapes, the gradients, the filters
// and the texts of the other tests, each as a browser draws it.

// testDrawsAll fails unless the SVG of the size 100 draws each of the parts.
func testDrawsAll(t *testing.T, svg string, parts ...string) {
	t.Helper()
	content := testDrawSVGAsItIs(t, `<svg width="100" height="100">`+svg+`</svg>`)
	for _, part := range parts {
		if !strings.Contains(content, part) {
			t.Errorf("%s: no %q in %q", svg, part, content)
		}
	}
}

// testDrawsNone fails if it draws one of them.
func testDrawsNone(t *testing.T, svg string, parts ...string) {
	t.Helper()
	content := testDrawSVGAsItIs(t, `<svg width="100" height="100">`+svg+`</svg>`)
	for _, part := range parts {
		if strings.Contains(content, part) {
			t.Errorf("%s: %q in %q", svg, part, content)
		}
	}
}

const (
	testRed  = "1 0 0 rg\n"
	testLime = "0 1 0 rg\n"
	testBlue = "0 0 1 rg\n"
)

func TestSVGFeatureDisplayAndUnknownElements(t *testing.T) {
	rect := `<rect width="9" height="9" fill="red" display="inline"/>`
	testDrawsNone(t, `<g display="none">`+rect+`</g>`, testRed)
	testDrawsNone(t, `<nothing>`+rect+`</nothing>`, testRed)
	testDrawsNone(t, `<g xmlns:x="http://example.org/x"><x:g>`+rect+`</x:g></g>`, testRed)
	testDrawsAll(t, `<a>`+rect+`</a>`, testRed)
}

func TestSVGFeatureGeometryInCSS(t *testing.T) {
	testDrawsAll(t, `<rect width="9" height="9" style="width:20px;x:5px" fill="red"/>`, "5 792 m\n25 792 l\n25 783 l\n")
	testDrawsAll(t, `<style>path{d:path("M1 2L3 4")}</style><path d="M9 9L8 8" stroke="red"/>`, "1 790 m\n3 788 l\n")
}

func TestSVGFeatureColorsThatAreErrors(t *testing.T) {
	testDrawsAll(t, `<g fill="lime"><rect width="9" height="9" fill="rgb(0, 50%, 0)"/></g>`, testLime)
	testDrawsAll(t, `<g fill="lime"><rect width="9" height="9" fill="nothing"/></g>`, testLime)
}

func TestSVGFeatureAStyleOfAnotherTypeIsNone(t *testing.T) {
	testDrawsNone(t, `<style type="text/other">rect{fill:red}</style><rect width="9" height="9"/>`, testRed)
	testDrawsAll(t, `<style type="text/css">rect{fill:red}</style><rect width="9" height="9"/>`, testRed)
}

func TestSVGFeatureBackgroundOfTheFile(t *testing.T) {
	image := testNewSVG(t, `<svg width="100" height="50" viewBox="10 10 10 10" style="background-color:red"/>`)
	if len(image.paths) != 1 || image.paths[0].fill != color.Red {
		t.Fatalf("paths %v", image.paths)
	}
	x0, y0, x1, y1, _ := svgBounds(image.paths[0].operations)
	if x0 != 0 || y0 != 0 || x1 != 100 || y1 != 50 {
		t.Error(x0, y0, x1, y1)
	}
	if image = testNewSVG(t, `<svg width="100" height="50" background-color="red"/>`); len(image.paths) != 0 {
		t.Error("an attribute")
	}
}

func TestSVGFeatureTransformOfTheFile(t *testing.T) {
	// Around the middle of the image, after the viewBox is fitted to it
	image := testNewSVG(t, `<svg width="100" height="100" viewBox="0 0 10 10" transform="rotate(180)">`+
		`<rect width="2" height="1"/></svg>`)
	x0, y0, x1, y1, _ := svgBounds(image.paths[0].operations)
	for i, v := range [4][2]float64{{x0, 80}, {y0, 90}, {x1, 100}, {y1, 100}} {
		if math.Abs(v[0]-v[1]) > 1e-3 {
			t.Error(i, v)
		}
	}
}

func TestSVGFeaturePaintOrderOfMarkers(t *testing.T) {
	path := `<marker id="m" markerUnits="userSpaceOnUse"><rect width="2" height="2" fill="lime"/></marker>` +
		`<path d="M10 10H50V50" fill="red" stroke="blue" marker-start="url(#m)" paint-order="%s"/>`
	for order, want := range map[string]string{"markers": "gfs", "stroke markers": "sgf", "fill": "fsg", "markers stroke": "gsf",
		"stroke stroke": "fsg", "stroke other": "fsg", "normal": "fsg"} {
		content := testDrawSVGAsItIs(t, `<svg width="100" height="100">`+fmt.Sprintf(path, order)+`</svg>`)
		at := map[byte]int{'g': strings.Index(content, testLime), 'f': strings.Index(content, testRed),
			's': strings.Index(content, "0 0 1 RG\n")}
		if !(at[want[0]] < at[want[1]] && at[want[1]] < at[want[2]]) {
			t.Errorf("%s: %q", order, content)
		}
	}
}

func TestSVGFeatureMarkersInheritAndHaveTheColorsOfTheirPath(t *testing.T) {
	testDrawsAll(t, `<g fill="red"><marker id="m"><rect width="2" height="2"/></marker></g>`+
		`<path d="M10 10H50" stroke="blue" marker-end="url(#m)"/>`, testRed)
	testDrawsAll(t, `<marker id="m"><rect width="2" height="2" fill="context-stroke"/></marker>`+
		`<path d="M10 10H50" stroke="blue" marker-end="url(#m)"/>`, testBlue)
	testDrawsAll(t, `<defs><rect id="r" width="2" height="2" fill="context-fill"/></defs><use href="#r" fill="lime"/>`, testLime)
	// The shorthand is a property, and no attribute
	testDrawsNone(t, `<marker id="m"><rect width="2" height="2" fill="red"/></marker>`+
		`<path d="M10 10H50" stroke="blue" marker="url(#m)"/>`, testRed)
}

func TestSVGFeatureAContextGradientIsThatOfTheWholeUse(t *testing.T) {
	image := testNewSVG(t, `<svg width="100" height="100"><linearGradient id="g"><stop stop-color="red"/>`+
		`<stop offset="1" stop-color="blue"/></linearGradient><defs><g id="r"><rect width="10" height="10" fill="context-fill"/>`+
		`<rect x="90" width="10" height="10" fill="context-fill"/></g></defs><use href="#r" fill="url(#g)"/></svg>`)
	for _, path := range image.paths {
		if path.gradient == nil || path.gradient.matrix[0] != 100.0 {
			t.Errorf("%+v", path.gradient)
		}
	}
}

func TestSVGFeatureDashesOfAPathLength(t *testing.T) {
	testDrawsAll(t, `<path d="M0 10H100" stroke="red" stroke-dasharray="1" pathLength="10"/>`, "[10 10] 0 d\n")
	testDrawsNone(t, `<path d="M0 10H100" stroke="red" stroke-dasharray="1" pathLength="0"/>`, "[1 1] 0 d\n")
}

func TestSVGFeatureStrokesOfAnUnevenPen(t *testing.T) {
	testDrawsAll(t, `<path d="M0 10H10" transform="scale(4 1)" stroke="red" stroke-width="2"/>`, "4 w\n", "2 0 0 0.5 ")
	testDrawsAll(t, `<path d="M0 10H10" transform="scale(4 1)" stroke="red" stroke-width="2" `+
		`vector-effect="non-scaling-stroke"/>`, "2 w\n")
}

func TestSVGFeatureSquareCapsOfADot(t *testing.T) {
	testDrawsAll(t, `<path d="M10 10L10 10" stroke="red" stroke-linecap="square"/>`, "10 782 m\n10.02 782 l\n")
	testDrawsAll(t, `<path d="M10 10L10 10" stroke="red" stroke-linecap="round"/>`, "10 782 m\n10 782 l\n")
}

func TestSVGFeatureTheFlagsOfAnArc(t *testing.T) {
	testDrawsAll(t, `<path d="M10 10H20A5 5 0 2 0 30 30H90" stroke="red"/>`, "10 782 m\n20 782 l\n")
	testDrawsNone(t, `<path d="M10 10H20A5 5 0 2 0 30 30H90" stroke="red"/>`, " c\n", "90 762 l\n")
}

func TestSVGFeatureGradientAttributes(t *testing.T) {
	const stops = `<stop stop-color="red"/><stop offset="1" stop-color="blue"/>`
	matrix := func(svg string) [6]float64 {
		image := testNewSVG(t, `<svg width="100" height="100">`+svg+`<rect width="10" height="10" fill="url(#g)"/></svg>`)
		if len(image.paths) != 1 || image.paths[0].gradient == nil {
			t.Fatalf("%s: no gradient", svg)
		}
		return image.paths[0].gradient.matrix
	}
	// An error leaves the transform to the gradient it names
	got := matrix(`<linearGradient id="a" gradientTransform="scale(2)">` + stops + `</linearGradient>` +
		`<linearGradient id="g" href="#a" gradientTransform="none"/>`)
	if got[0] != 20.0 {
		t.Error(got)
	}
	got = matrix(`<linearGradient id="g" gradientTransform="scale(2)" transform-origin="1 1">` + stops + `</linearGradient>`)
	if got[0] != 20.0 || got[4] != -10.0 {
		t.Error(got)
	}
	// The colors of linear RGB are in more pieces
	_, pdf := testGradientPDF(t, `<svg width="10" height="10"><g color-interpolation="linearRGB"><linearGradient id="g">`+stops+
		`</linearGradient></g><rect width="5" height="5" fill="url(#g)"/></svg>`, compliance.PDF_1_7)
	if n := strings.Count(pdf, "/FunctionType 2"); n != svgLinearSteps {
		t.Errorf("%d pieces", n)
	}
	// A hard edge at an end is drawn
	_, pdf = testGradientPDF(t, `<svg width="10" height="10"><linearGradient id="g"><stop stop-color="lime"/>`+stops+
		`</linearGradient><rect width="5" height="5" fill="url(#g)"/></svg>`, compliance.PDF_1_7)
	if !strings.Contains(pdf, "/Domain [ -1 1 ]") || !strings.Contains(pdf, "/C0 [ 0 1 0 ] /C1 [ 0 1 0 ]") {
		t.Error("no first color")
	}
	// Nothing is drawn with the box of a line, and the last color with a radius of 0
	testDrawsNone(t, `<linearGradient id="g">`+stops+`</linearGradient><path d="M0 9H9" stroke="url(#g)"/>`, "RG\n", "Do\n")
	testDrawsAll(t, `<radialGradient id="g" r="0">`+stops+`</radialGradient><rect width="9" height="9" fill="url(#g)"/>`, testBlue)
}

func TestSVGFeatureMasks(t *testing.T) {
	const rect = `<rect width="9" height="9" fill="red" mask="url(#m)" style="%s"/>`
	for _, test := range []struct {
		mask, style string
		alpha       bool
	}{
		{`<mask id="m">`, "", false}, {`<mask id="m">`, "mask-mode:alpha", true}, {`<mask id="m">`, "mask-mode:other", false},
		{`<mask id="m" mask-type="alpha">`, "", true}, {`<mask id="m" mask-type="alpha">`, "mask-mode:luminance", false},
	} {
		image := testNewSVG(t, `<svg width="100" height="100">`+test.mask+`<rect width="9" height="9"/></mask>`+
			fmt.Sprintf(rect, test.style)+`</svg>`)
		if len(image.paths) != 1 || image.paths[0].mask == nil || image.paths[0].maskAlpha != test.alpha {
			t.Errorf("%v: %+v", test, image.paths)
		}
	}
	content, pdf := testMaskPDF(t, `<mask id="m" color-interpolation="linearRGB"><rect width="9" height="9" fill="#808080"/></mask>`+
		fmt.Sprintf(rect, ""), compliance.PDF_1_7)
	if !strings.Contains(strings.Join(testMaskForms(pdf), ""), "0.22 0.22 0.22 rg") {
		t.Errorf("%q %q", content, testMaskForms(pdf))
	}
	// The box of a line has no height, so nothing of it is in the mask
	testDrawsNone(t, `<mask id="m"><rect width="9" height="9" fill="white"/></mask>`+
		`<path d="M0 5H9" stroke="red" mask="url(#m)"/>`, "RG\n", "Do\n")
}

func TestSVGFeatureClipPaths(t *testing.T) {
	const rect = `<rect width="50" height="50" fill="red" clip-path="url(#c)"/>`
	// In the bounding box, and clipped itself
	testDrawsAll(t, `<clipPath id="c" clipPathUnits="objectBoundingBox"><rect width=".5" height=".5"/></clipPath>`+rect,
		"0 792 m\n25 792 l\n25 767 l\n0 767 l\nh\nW\n")
	testDrawsAll(t, `<clipPath id="d"><rect width="7" height="7"/></clipPath><clipPath id="c" clip-path="url(#d)">`+
		`<rect width="9" height="9"/></clipPath>`+rect, "7 785 l\n", "9 783 l\n")
	// A union of even-odd shapes is a mask
	content, pdf := testMaskPDF(t, `<clipPath id="c"><path clip-rule="evenodd" d="M0 0H30V30H0ZM5 5H20V20H5Z"/>`+
		`<rect x="10" y="10" width="5" height="5"/></clipPath>`+rect, compliance.PDF_1_7)
	if !strings.Contains(pdf, "/S /Alpha") {
		t.Errorf("content %q", content)
	}
	// That of a use is moved with it
	testDrawsAll(t, `<clipPath id="c"><rect width="5" height="5"/></clipPath><defs><rect id="r" width="50" height="50"/></defs>`+
		`<use href="#r" x="20" clip-path="url(#c)"/>`, "20 792 m\n25 792 l\n")
}

func TestSVGFeatureAFadedShapeIsOne(t *testing.T) {
	// The fill does not show under the stroke
	content, pdf := testMaskPDF(t, `<rect width="50" height="50" fill="red" stroke="blue" opacity=".5"/>`, compliance.PDF_1_7)
	if !strings.Contains(content, "\nB\n") || len(testMaskForms(pdf)) != 0 {
		t.Errorf("content %q", content)
	}
	_, pdf = testMaskPDF(t, `<rect width="50" height="50" fill="red" stroke="blue" stroke-opacity=".5" opacity=".5"/>`,
		compliance.PDF_1_7)
	if len(testMaskForms(pdf)) != 1 {
		t.Error("no group")
	}
}

func testLettersAt(t *testing.T, svg string, want map[string][2]float64) {
	t.Helper()
	letters := testLetters(t, svg)
	for name, at := range want {
		letter, found := letters[name]
		if !found || math.Abs(letter.x-at[0]) > 0.02 || math.Abs(letter.y-at[1]) > 0.02 {
			t.Errorf("%s: %s at %v %v, not %v", svg, name, letter.x, letter.y, at)
		}
	}
}

func TestSVGFeatureListsOfPlacesOfLetters(t *testing.T) {
	testLettersAt(t, `<text x="10 30 50" y="20 25">abc</text>`, map[string][2]float64{"a": {10, 20}, "b": {30, 25}, "c": {50, 25}})
	testLettersAt(t, `<text x="10" y="20">a<tspan x="40" dy="5">b</tspan></text>`, map[string][2]float64{"b": {40, 25}})
	if letter := testLetters(t, `<text x="10 30" y="20" rotate="0 90">ab</text>`)["b2"]; math.Abs(letter.sin-1.0) > 1e-6 {
		t.Errorf("%+v", letter)
	}
}

func TestSVGFeatureTextLengthAndSpacing(t *testing.T) {
	width := func(attributes string) float64 {
		image := testNewSVG(t, `<svg width="300" height="100"><text y="50" font-size="20" `+attributes+
			`>iii<tspan id="end" fill="red">x</tspan></text></svg>`)
		image.DrawOn(testNewPage())
		for _, run := range image.paths[0].text.runs {
			if strings.HasPrefix(run.text, "x") {
				if len(run.letters) > 0 {
					return run.letters[0].x
				}
				return float64(run.px)
			}
		}
		return -1.0
	}
	plain := width("")
	if spaced := width(`letter-spacing="5"`); math.Abs(spaced-plain-15.0) > 0.02 {
		t.Error(plain, spaced)
	}
	if long := width(`textLength="200"`); long < 100.0 {
		t.Error(plain, long)
	}
}

func TestSVGFeatureDecorationsAndShifts(t *testing.T) {
	line := `<text x="10" y="50" font-size="20" fill="red" %s>ab</text>`
	count := func(attributes string) int {
		content := testDrawSVGAsItIs(t, `<svg width="100" height="100">`+fmt.Sprintf(line, attributes)+`</svg>`)
		return strings.Count(content, "h\n")
	}
	if a, b, c := count(""), count(`text-decoration="underline"`), count(`style="text-decoration:underline line-through"`); a != 0 ||
		b != 1 || c != 2 {
		t.Error(a, b, c)
	}
	// A line through the letters in another color is over them, and one under them is not
	content := testDrawSVGAsItIs(t, `<svg width="100" height="100"><text y="50" fill="red" `+
		`text-decoration="underline line-through"><tspan fill="blue">a</tspan></text></svg>`)
	under, letters, over := strings.Index(content, testRed), strings.Index(content, "Tj"), strings.LastIndex(content, testRed)
	if !(under < letters && letters < over) {
		t.Errorf("%q", content)
	}
	image := testNewSVG(t, `<svg width="100" height="100"><text y="50" font-size="20">a<tspan baseline-shift="5">b</tspan></text></svg>`)
	image.DrawOn(testNewPage())
	runs := image.paths[0].text.runs
	if math.Abs(float64(runs[0].py-runs[1].py)-5.0) > 0.02 {
		t.Error(runs[0].py, runs[1].py)
	}
}

func TestSVGFeatureSpacesThatAreKept(t *testing.T) {
	image := testNewSVG(t, `<svg width="100" height="100"><text xml:space="preserve">a  b</text><text>a  b</text></svg>`)
	if a, b := image.paths[0].text.runs[0].text, image.paths[1].text.runs[0].text; a != "a  b" || b != "a b" {
		t.Errorf("%q %q", a, b)
	}
}

func TestSVGFeatureAnSVGInAnImage(t *testing.T) {
	const inner = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"%s><rect width="10" height="10" fill="red"/></svg>`
	href := func(size string) string {
		return "data:image/svg+xml;base64," + base64.StdEncoding.EncodeToString([]byte(fmt.Sprintf(inner, size)))
	}
	testDrawsAll(t, `<g fill="blue"><image x="20" y="20" width="30" height="40" href="`+href("")+`"/></g>`, testRed,
		"20 767 m\n50 767 l\n50 737 l\n20 737 l\nf\n")
	testDrawsAll(t, `<image x="20" y="20" width="30" height="40" preserveAspectRatio="none" href="`+href("")+`"/>`,
		"20 772 m\n50 772 l\n50 732 l\n20 732 l\nf\n")
	testDrawsAll(t, `<image x="20" y="20" href="`+href(` width="5" height="5"`)+`"/>`, "20 772 m\n25 772 l\n25 767 l\n20 767 l\nf\n")
	testDrawsAll(t, `<image width="10" height="10" href="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg'%3E`+
		`%3Cpath fill='lime' d='M0 0H9V9'/%3E%3C/svg%3E"/>`, testLime)
	// One that is not an SVG is left out
	testDrawsNone(t, `<image width="10" height="10" href="data:image/svg+xml,nothing"/>`, " Do\n", "f\n")
}

func TestSVGFeatureASmoothPicture(t *testing.T) {
	for _, test := range []struct {
		attributes string
		comply     compliance.Compliance
		count      int
	}{{"", compliance.PDF_1_7, 1}, {`style="image-rendering:pixelated"`, compliance.PDF_1_7, 0}, {"", compliance.PDF_A_2B, 0}} {
		_, pdf := testMaskPDF(t, strings.Replace(testPicture(`width="50" height="50"`), "<image", "<image "+test.attributes, 1), test.comply)
		if n := strings.Count(pdf, "/Interpolate true"); (n > 0) != (test.count > 0) {
			t.Errorf("%+v: %d", test, n)
		}
	}
}

func TestSVGFeatureNumbersAPDFCannotHold(t *testing.T) {
	const stops = `<stop stop-color="red"/><stop offset="1" stop-color="blue"/>`
	testDrawsAll(t, `<linearGradient id="g" gradientTransform="scale(1e30)">`+stops+`</linearGradient>`+
		`<rect width="5" height="5" fill="url(#g)"/><rect width="5" height="5" fill="lime"/>`, testLime)
	// Coordinates that are too large are smaller ones in a larger matrix
	_, pdf := testGradientPDF(t, `<svg width="10" height="10"><linearGradient id="g" gradientUnits="userSpaceOnUse" x2="1e10">`+
		stops+`</linearGradient><rect width="5" height="5" fill="url(#g)"/></svg>`, compliance.PDF_1_7)
	if !strings.Contains(pdf, "/Coords [ 0 0 1000 0 ]") {
		t.Error("no coordinates of the gradient")
	}
	if _, err := NewSVGImage(strings.NewReader(`<svg viewBox="0 0 200 1e300"/>`)); err == nil {
		t.Error("an image too large for a PDF")
	}
	content, _ := testMaskPDF(t, `<rect x="-99999" y="-99999" width="199999" height="199999" fill="red"/>`, compliance.PDF_A_1B)
	if !strings.Contains(content, "32000 ") || strings.Contains(content, "99999") {
		t.Errorf("%q", content)
	}
}

func TestSVGFeatureLimitsOfWork(t *testing.T) {
	for name, svg := range map[string]string{
		"a text of many colors": `<linearGradient id="g"><stop stop-color="red"/><stop offset="1"/></linearGradient>` +
			`<text fill="url(#g)">` + strings.Repeat("<tspan>a</tspan>", 20000) + `</text>`,
		"long selectors": `<style>` + strings.Repeat("g "+strings.Repeat("g ", 200)+"rect{fill:red}", 500) + `</style>` +
			strings.Repeat("<g>", 40) + strings.Repeat("<rect/>", 200) + strings.Repeat("</g>", 40),
		"layers that draw nothing": `<filter id="f">` + strings.Repeat(`<feOffset in="SourceAlpha" dx="9999"/>`, 60) +
			`<feGaussianBlur stdDeviation="2"/></filter>` + strings.Repeat(`<rect width="5" height="5" filter="url(#f)"/>`, 5000),
	} {
		start := time.Now()
		if image, err := NewSVGImage(strings.NewReader(`<svg width="100" height="100">` + svg + `</svg>`)); err == nil {
			image.DrawOn(testNewPage())
		}
		if took := time.Since(start); took > 20*fuzzRaceTime*time.Second {
			t.Errorf("%s: %v", name, took)
		}
	}
	if _, err := NewSVGImage(strings.NewReader(`<svg ` + func() string {
		var all strings.Builder
		for i := range maxSVGAttributes + 1 {
			fmt.Fprintf(&all, `a%d="" `, i)
		}
		return all.String()
	}() + `/>`)); err == nil {
		t.Error("too many attributes")
	}
}

func TestSVGFeatureAFilterListThatIsNotOneIsNone(t *testing.T) {
	for _, list := range []string{"url(#f", "url(#f) url(#f", "blur(url(#f))", "url(#(f))", "url()", "url(#f))", ") url(#f)",
		"url() url()", "URL(#f", "blur(1px) url(", "none url(#f)", "url(#a) url(#b)"} {
		testDrawsAll(t, `<filter id="f"><feOffset dx="3"/></filter><rect width="9" height="9" fill="red" filter="`+list+`"/>`,
			testRed)
	}
}

func TestSVGFeatureAPathEndsAtItsFirstError(t *testing.T) {
	for data, want := range map[string]string{
		"M5 5L60 60 70 L90 9":     "M5 5L60 60",
		"M5 5L60 60x L90 9":       "M5 5L60 60",
		"M5 5L50 1in L90 90":      "M5 5L50 1",
		"M5 5L2em 40L90 90":       "M5 5",
		"M5 5L60,,60 L9 90":       "M5 5",
		"M5 M 5 5L60 60":          "",
		"M5 5h50h h v50":          "M5 5L55 5",
		"M5 5L60 60 , L9 90":      "M5 5L60 60L9 90",
		"M5 5L6e1 60-1.5.5":       "M5 5L60 60L-1.5 0.5",
		"M5 5L60 60Z 5 L9 90":     "M5 5L60 60Z",
		"M5 5A9 9 0 1130 5 L9 90": "arc",
	} {
		operations, err := toPDF(newSVGParser().getOperations(data))
		if err != nil {
			t.Errorf("%s: %v", data, err)
		}
		var got strings.Builder
		curves := 0
		for _, op := range operations {
			switch op.cmd {
			case 'C':
				curves++
			case 'Z':
				got.WriteString("Z")
			default:
				fmt.Fprintf(&got, "%c%v %v", op.cmd, op.x, op.y)
			}
		}
		if want == "arc" {
			if curves == 0 || !strings.HasSuffix(got.String(), "L9 90") {
				t.Errorf("%s: %s, %d curves", data, got.String(), curves)
			}
		} else if got.String() != want {
			t.Errorf("%s: %s, not %s", data, got.String(), want)
		}
	}
	for text, count := range map[string]int{"5,5 60,60 9": 5, "5 5,,60 60": 2, "5 60%% 9": 2, "5,5,": 2, "": 0} {
		if numbers, _ := svgPoints(text); len(numbers) != count {
			t.Errorf("%q: %v", text, numbers)
		}
	}
}

func TestSVGFeatureATransformAttributeHasNumbersAlone(t *testing.T) {
	for value, moved := range map[string]bool{"translate(20 20)": true, " translate(20,20) , scale(1)": true, "translate(20 20)scale(1)": true,
		"translate(20px,20px)": false, "translate(20,,20)": false, "translate(20,20),": false, "rotate(10deg)": false,
		"translateX(9)": false, "scale(50%)": false, "translate(20 20),,scale(1)": false, "translate(20,20,)": false} {
		image := testNewSVG(t, `<svg width="100" height="100"><rect width="9" height="9" transform="`+value+`"/></svg>`)
		if x := image.paths[0].operations[0].x; (x != 0) != moved {
			t.Errorf("%s: %v", value, x)
		}
	}
	image := testNewSVG(t, `<svg width="100" height="100"><rect width="9" height="9" style="transform:translateX(20px)"/></svg>`)
	if x := image.paths[0].operations[0].x; x != 20 {
		t.Error(x)
	}
}

func TestSVGFeatureAUseOfAMarkerDrawsNothing(t *testing.T) {
	testDrawsNone(t, `<marker id="m"><rect width="9" height="9" fill="red"/></marker><use href="#m"/>`, testRed)
}

func TestSVGFeatureViewportsInUnitsOfTheFontSize(t *testing.T) {
	const rect = `<rect width="5" height="5" fill="red"/>`
	testDrawsAll(t, `<g font-size="10"><svg x="1em" y="2ex">`+rect+`</svg></g>`, "10 782 m\n15 782 l\n")
	testDrawsAll(t, `<defs><g id="r">`+rect+`</g></defs><use href="#r" x="2em" y="1rem"/>`, "32 776 m\n37 776 l\n")
}

func TestSVGFeatureAClipPathWithAHoleInAClipPath(t *testing.T) {
	const clip = `<clipPath id="in"><path d="M10 10H90V90H10zM30 30H70V70H30z" clip-rule="evenodd"/>` +
		`<circle cx="50" cy="50" r="9"/></clipPath>`
	image := testNewSVG(t, `<svg width="200" height="200" viewBox="0 0 100 100">`+clip+
		`<clipPath id="o" clip-path="url(#in)"><rect width="60" height="100"/></clipPath>`+
		`<rect width="100" height="100" clip-path="url(#o)"/></svg>`)
	path := image.paths[0]
	if len(path.mask) != 2 || len(path.group) != 1 || len(path.group[0].clips) != 1 || path.mask[0].operations[0].x != 20 {
		t.Error("a mask of the two shapes, and a clip path in it")
	}
	image = testNewSVG(t, `<svg width="200" height="200" viewBox="0 0 100 100">`+clip+
		`<clipPath id="o"><rect width="60" height="100" clip-path="url(#in)"/><rect x="80" width="20" height="99"/>`+
		`</clipPath><rect width="100" height="100" clip-path="url(#o)"/></svg>`)
	path = image.paths[0]
	if len(path.mask) != 2 || len(path.mask[0].mask) != 2 || path.mask[0].mask[0].operations[0].x != 20 {
		t.Error("a mask of a masked shape and another")
	}
}

func TestSVGFeatureTheStrokeAtTheEdgeIsCutOff(t *testing.T) {
	for shape, cut := range map[string]bool{
		`<path d="M50 5V95" stroke-width="9"/>`:                                                 false,
		`<path d="M50 5V95" stroke-width="12"/>`:                                                true,
		`<path d="M35 60L50 8L65 60" fill="none" stroke-width="7"/>`:                            true, // Its miter
		`<path d="M35 60L50 8L65 60" fill="none" stroke-width="7" stroke-linejoin="round"/>`:    false,
		`<path d="M50 50L95 95" stroke-width="8"/>`:                                             false,
		`<path d="M50 50L95 95" stroke-width="8" stroke-linecap="square"/>`:                     true,
		`<g transform="scale(10 1)"><path d="M9 20V80" stroke-width="4"/></g>`:                  true, // Its pen
		`<text x="20" y="30" font-size="12" stroke-width="2">a</text>`:                          false,
		`<text x="20" y="30" font-size="12" stroke-width="30" stroke-linejoin="round">a</text>`: true,
	} {
		content := testDrawSVGAsItIs(t, `<svg width="100" height="100" stroke="red">`+shape+`</svg>`)
		if strings.Contains(content, "0 792 m\n100 792 l\n100 692 l\n0 692 l\nW\n") != cut {
			t.Errorf("%s: %s", shape, content)
		}
	}
}

func TestSVGFeatureTheFontSizeIsReadBeforeWhatIsOfIt(t *testing.T) {
	for _, attributes := range []string{`stroke-width="1em" font-size="20"`, `font-size="20" stroke-width="1em"`,
		`style="stroke-width:1em;font-size:20px"`, `style="stroke-width:1em;font:20px a"`} {
		image := testNewSVG(t, `<svg width="100" height="100"><path d="M0 0H9" stroke="red" `+attributes+`/></svg>`)
		if width := image.paths[0].strokeWidth; width != 20 {
			t.Errorf("%s: %v", attributes, width)
		}
	}
	for value, want := range map[string]float32{"2rem": 32, "3ex": 15, "larger": 12, "smaller": 10 / 1.2,
		"xxx-large": 48, "2em": 20} {
		if size, ok := parseSVGFontSize(value, 10); !ok || size != want {
			t.Errorf("%s: %v", value, size)
		}
	}
}

func TestSVGFeatureTheTransformOriginInTheBoxOfAShape(t *testing.T) {
	const box = "transform-box:fill-box;transform-origin:center"
	testDrawsAll(t, `<rect x="20" y="20" width="40" height="20" transform="scale(2)" style="`+box+`"/>`,
		"0 782 m\n80 782 l\n80 742 l\n0 742 l\n")
	testDrawsAll(t, `<rect x="20" y="20" width="40" height="20" transform="scale(2)" transform-box="fill-box"/>`,
		"40 752 m\n120 752 l\n120 712 l\n40 712 l\n") // It is no attribute
}

func TestSVGFeatureTheSelectorsForTheCopyOfAUse(t *testing.T) {
	const use = `<use href="#r"/>`
	testDrawsNone(t, `<style>g rect{fill:red}</style><defs><g><rect id="r" width="9" height="9"/></g></defs>`+use, testRed)
	testDrawsAll(t, `<style>g rect{fill:red}</style><defs><g id="r"><rect width="9" height="9"/></g></defs>`+use, testRed)
	// What it names is where it is in the file
	testDrawsAll(t, `<style>.d circle{fill:red}</style><defs class="d"><g id="r"><marker id="m" overflow="visible">`+
		`<circle r="5"/></marker><path d="M20 20H40" stroke="blue" marker-end="url(#m)"/></g></defs>`+use, testRed)
}

func TestSVGFeatureTheLinesOfATextFadeWithIt(t *testing.T) {
	image := testNewSVG(t, `<svg width="100" height="100"><g opacity="0.5"><text y="20" opacity="0.5" `+
		`text-decoration="underline">a<tspan>b</tspan></text></g></svg>`)
	path := image.paths[0]
	alpha := path.opacity
	for path.group != nil {
		path = path.group[0]
		if path.group != nil {
			alpha *= path.opacity
		}
	}
	for _, run := range path.text.runs {
		if line := float32(alpha * run.lines[0].alpha); line != 0.25 || run.lines[0].alpha != run.fillAlpha {
			t.Errorf("the line %v, the letters %v, the group %v", run.lines[0].alpha, run.fillAlpha, alpha)
		}
	}
}

func TestSVGFeatureTheMarkerAtTheStartOfAClosedPath(t *testing.T) {
	vertices := svgVertices(testNewSVG(t, `<svg width="99" height="99"><path d="M10 10H50V50H10Z"/></svg>`).paths[0].operations)
	if vertices[0][2] != -45 || vertices[4][2] != -45 {
		t.Error(vertices)
	}
}

func TestSVGFeatureTheNumbersOfPDFA1(t *testing.T) {
	for _, shape := range []string{
		`<path d="M0 0H9" stroke="red" stroke-width="40000.5"/>`,
		`<path d="M0 0H9" stroke="red" stroke-dasharray="40000.5 3"/>`,
		`<text x="-40000.5">a</text>`,
		`<pattern id="p" width="50000.5" height="50000.5" patternUnits="userSpaceOnUse"><rect width="9" height="9"/>` +
			`</pattern><rect width="9" height="9" fill="url(#p)"/>`,
		`<linearGradient id="g" gradientUnits="userSpaceOnUse" x1="-40000.5" x2="40000.5"><stop stop-color="red"/>` +
			`<stop offset="1"/></linearGradient><rect width="9" height="9" fill="url(#g)"/>`,
	} {
		_, pdf := testGradientPDF(t, `<svg width="100" height="100">`+shape+`</svg>`, compliance.PDF_A_1B)
		if strings.Contains(pdf, "40000.5") || strings.Contains(pdf, "50000.5") {
			t.Error(shape)
		}
	}
}

func TestSVGFeatureAGradientThatIsMovedFarIsDrawnInPDFA1(t *testing.T) {
	// As drawing programs write it: moved far, and its coordinates back
	content, pdf := testGradientPDF(t, `<svg width="100" height="100"><radialGradient id="g" gradientUnits="userSpaceOnUse" `+
		`cx="1000" cy="1010" fx="1000" fy="1010" r="1" gradientTransform="matrix(50 0 0 50 -49950 -50450)"><stop/><stop offset="1" `+
		`stop-color="red"/></radialGradient><rect width="100" height="100" fill="url(#g)"/></svg>`, compliance.PDF_A_1B)
	if !strings.Contains(content, "50 0 0 -50 0 792 cm\n/Sh1 sh\n") || !strings.Contains(pdf, "/Coords [ 1 1 0 1 1 1 ]") {
		t.Error(content)
	}
}
