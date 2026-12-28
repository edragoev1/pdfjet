// svgfilter_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"math"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/internal/decompressor"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// The filters of the SVG images: their shadows and their blurs.

const testShadow = `<filter id="f" x="-1" y="-1" width="3" height="3">` +
	`<feDropShadow dx="10" dy="20" stdDeviation="4" flood-color="#0000ff" flood-opacity="0.5"/></filter>`

// testFilterParts returns what the filters of the SVG image draw, the parts of
// each after those of the one before.
func testFilterParts(t *testing.T, svg string) []svgFilterPart {
	t.Helper()
	image, err := NewSVGImage(strings.NewReader(`<svg width="300" height="300">` + svg + `</svg>`))
	if err != nil {
		t.Fatal(err)
	}
	pdf := testNewPDF()
	image.DrawOn(NewPage(pdf, letter.Portrait()))
	if err := pdf.Complete(); err != nil {
		t.Fatal(err)
	}
	parts := make([]svgFilterPart, 0)
	for _, path := range image.paths {
		parts = append(parts, image.filtered[path]...)
	}
	return parts
}

// testFilterPDF is testGradientPDF for an image of 300 by 300 with the content.
func testFilterPDF(t *testing.T, svg string, comply compliance.Compliance) (string, string) {
	t.Helper()
	return testGradientPDF(t, `<svg width="300" height="300">`+svg+`</svg>`, comply)
}

// testAlphaAt returns the alpha, 0 to 255, of the picture at the point of the
// image, and its color there.
func testAlphaAt(t *testing.T, picture *svgPicture, x, y float64) (int, [3]int) {
	t.Helper()
	inverse, _ := svgInverse(picture.matrix)
	data := picture.data
	column := int(math.Floor((inverse[0]*x + inverse[2]*y + inverse[4]) * float64(data.pixelWidth)))
	row := int(math.Floor((inverse[1]*x + inverse[3]*y + inverse[5]) * float64(data.pixelHeight)))
	if column < 0 || row < 0 || column >= data.pixelWidth || row >= data.pixelHeight {
		return 0, [3]int{}
	}
	alpha, err := decompressor.Inflate(data.alpha)
	if err != nil || len(alpha) != data.pixelWidth*data.pixelHeight {
		t.Fatalf("%d bytes of alpha, %v", len(alpha), err)
	}
	at := row*data.pixelWidth + column
	if data.palette != nil {
		return int(alpha[at]), [3]int{int(data.palette[0]), int(data.palette[1]), int(data.palette[2])}
	}
	pixels, err := decompressor.Inflate(data.data)
	if err != nil || len(pixels) != 3*len(alpha) {
		t.Fatalf("%d bytes of pixels, %v", len(pixels), err)
	}
	return int(alpha[at]), [3]int{int(pixels[3*at]), int(pixels[3*at+1]), int(pixels[3*at+2])}
}

func testAlphaIs(t *testing.T, name string, picture *svgPicture, x, y float64, alpha int) {
	t.Helper()
	if got, _ := testAlphaAt(t, picture, x, y); got < alpha-5 || got > alpha+5 {
		t.Errorf("%s: an alpha of %d at %g %g, not %d", name, got, x, y, alpha)
	}
}

func TestSVGFilterAShadowIsAPictureUnderTheElement(t *testing.T) {
	svg := testShadow + `<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>`
	parts := testFilterParts(t, svg)
	if len(parts) != 2 || parts[0].picture == nil || !parts[1].graphic {
		t.Fatalf("parts %+v", parts)
	}
	picture := parts[0].picture
	// The rectangle moved by 10, 20: half of it at its edge, a quarter at a corner
	testAlphaIs(t, "middle", picture, 90, 90, 127)
	testAlphaIs(t, "edge", picture, 60, 90, 64)
	testAlphaIs(t, "corner", picture, 60, 70, 32)
	testAlphaIs(t, "a deviation out", picture, 56, 90, 20)
	testAlphaIs(t, "outside", picture, 46, 90, 0)
	if _, c := testAlphaAt(t, picture, 90, 90); c != [3]int{0, 0, 255} {
		t.Errorf("color %v", c)
	}
	content, pdf := testFilterPDF(t, svg, compliance.PDF_1_7)
	at := strings.Index(content, " Do\n")
	if at < 0 || at > strings.Index(content, "1 0 0 rg\n50 742 m\n") || strings.Count(pdf, "/Subtype /Image") != 2 {
		t.Errorf("content %q", content)
	}
}

func TestSVGFilterAShadowWithNoBlurIsNoPicture(t *testing.T) {
	svg := `<filter id="f"><feDropShadow dx="1" dy="2" stdDeviation="0" flood-color="blue" flood-opacity=".5"/></filter>` +
		`<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>`
	content, pdf := testFilterPDF(t, svg, compliance.PDF_1_7)
	if strings.Contains(pdf, "/Subtype /Image") || !strings.Contains(content, "1 0 0 1 1 -2 cm\n") ||
		!strings.Contains(content, "0 0 1 rg\n") || !strings.Contains(pdf, "/S /Alpha") {
		t.Errorf("content %q", content)
	}
}

func TestSVGFilterABlurIsInTheColorsOfTheElement(t *testing.T) {
	blur := `<filter id="f" x="-1" y="-1" width="3" height="3"><feGaussianBlur stdDeviation="4"/></filter>`
	parts := testFilterParts(t, blur+`<rect x="50" y="50" width="60" height="40" fill="#c80" opacity="0.4" filter="url(#f)"/>`)
	if len(parts) != 1 || parts[0].picture == nil || parts[0].picture.data.palette == nil {
		t.Fatalf("parts %+v", parts)
	}
	testAlphaIs(t, "one color", parts[0].picture, 80, 70, 255) // The opacity is that of the group
	// Of two colors they mix in linear RGB, where half and half is lighter
	for space, mixed := range map[string][3]int{"": {188, 188, 0}, "sRGB": {128, 128, 0}} {
		filter := blur
		if space != "" {
			filter = strings.Replace(blur, "<feG", `<feG`, 1)
			filter = strings.Replace(filter, `id="f"`, `id="f" color-interpolation-filters="sRGB"`, 1)
		}
		parts = testFilterParts(t, filter+`<g filter="url(#f)"><rect x="50" y="50" width="30" height="60" fill="red"/>`+
			`<rect x="80" y="50" width="30" height="60" fill="lime"/></g>`)
		if len(parts) != 1 || parts[0].picture == nil {
			t.Fatalf("parts %+v", parts)
		}
		_, left := testAlphaAt(t, parts[0].picture, 80, 80)
		_, right := testAlphaAt(t, parts[0].picture, 79.7, 80)
		for k := range mixed {
			if mean := (left[k] + right[k]) / 2; mean < mixed[k]-8 || mean > mixed[k]+8 {
				t.Errorf("%q: %v and %v, not %v", space, left, right, mixed)
				break
			}
		}
	}
}

func TestSVGFilterTheStepsOfAnExportedShadowAreOne(t *testing.T) {
	steps := `<feFlood flood-opacity="0" result="bg"/><feColorMatrix in="SourceAlpha" values="0 0 0 0 0 0 0 0 0 0 0 0 0 ` +
		`0 0 0 0 0 127 0" result="hard"/><feOffset dy="20"/><feGaussianBlur stdDeviation="4"/>` +
		`<feComposite in2="hard" operator="out"/><feColorMatrix values="0 0 0 0 1 0 0 0 0 0 0 0 0 0 0 0 0 0 0.5 0"/>` +
		`<feBlend in2="bg" result="shadow"/><feBlend in="SourceGraphic" in2="shadow"/>`
	filter := `<filter id="f" x="0" y="0" width="300" height="300" filterUnits="userSpaceOnUse">` + steps + `</filter>`
	parts := testFilterParts(t, filter+`<rect x="50" y="50" width="60" height="40" fill="white" filter="url(#f)"/>`)
	if len(parts) != 2 || parts[0].picture == nil || parts[0].cut != 0 || !parts[1].graphic {
		t.Fatalf("parts %+v", parts)
	}
	testAlphaIs(t, "shadow", parts[0].picture, 80, 95, 125)
	if _, c := testAlphaAt(t, parts[0].picture, 80, 95); c != [3]int{255, 0, 0} {
		t.Errorf("color %v", c)
	}
	// Under an element that is see-through the shadow is cut out by its shape
	parts = testFilterParts(t, filter+`<rect x="50" y="50" width="60" height="40" fill-opacity=".5" filter="url(#f)"/>`)
	if len(parts) != 2 || parts[0].picture == nil {
		t.Fatalf("parts %+v", parts)
	}
	testAlphaIs(t, "cut", parts[0].picture, 80, 80, 0)
}

func TestSVGFilterAShadowDoesNotShowThroughAnElementFadedWithIt(t *testing.T) {
	parts := testFilterParts(t, `<filter id="f"><feDropShadow dx="0" dy="9" stdDeviation="2"/><feComponentTransfer>`+
		`<feFuncA type="linear" slope="0.5"/></feComponentTransfer></filter>`+
		`<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>`)
	if len(parts) != 2 || parts[0].picture == nil || parts[0].cut != svgPlaneOut || parts[1].alpha != 0.5 {
		t.Fatalf("parts %+v", parts)
	}
	testAlphaIs(t, "beside", parts[0].picture, 80, 93, 125)
}

func TestSVGFilterAnInnerShadowIsCutByTheElement(t *testing.T) {
	svg := `<filter id="f"><feOffset in="SourceAlpha" dx="8"/><feGaussianBlur stdDeviation="3"/>` +
		`<feComposite in2="SourceAlpha" operator="arithmetic" k2="-1" k3="1"/>` +
		`<feColorMatrix values="0 0 0 0 0 0 0 0 0 1 0 0 0 0 0 0 0 0 1 0"/><feBlend in2="SourceGraphic"/></filter>` +
		`<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>`
	parts := testFilterParts(t, svg)
	if len(parts) != 2 || !parts[0].graphic || parts[1].picture == nil || parts[1].cut != svgPlaneIn {
		t.Fatalf("parts %+v", parts)
	}
	testAlphaIs(t, "left", parts[1].picture, 51, 70, 250)
	testAlphaIs(t, "middle", parts[1].picture, 80, 70, 0)
	if _, pdf := testFilterPDF(t, svg, compliance.PDF_1_7); strings.Count(pdf, "/S /Alpha") != 1 {
		t.Error("no mask of the shape")
	}
}

func TestSVGFilterTheFunctionsOfAFilterProperty(t *testing.T) {
	rect := `<rect x="50" y="50" width="60" height="40" color="lime" style="filter:`
	parts := testFilterParts(t, rect+`drop-shadow(rgba(0, 0, 255, 0.5) 10px 20px 4px)"/>`)
	if len(parts) != 2 || parts[0].picture == nil {
		t.Fatalf("parts %+v", parts)
	}
	testAlphaIs(t, "edge", parts[0].picture, 60, 90, 64)
	parts = testFilterParts(t, rect+`grayscale(1) blur(4px) opacity(50%)"/>`)
	if len(parts) != 1 || parts[0].picture == nil {
		t.Fatalf("parts %+v", parts)
	}
	testAlphaIs(t, "blur", parts[0].picture, 50, 70, 64)
	parts = testFilterParts(t, rect+`drop-shadow(1px 2px)"/>`)
	if len(parts) != 2 || parts[0].picture != nil || parts[0].color != 0x00FF00 || parts[0].dx != 1.0 || parts[0].dy != 2.0 {
		t.Fatalf("parts %+v", parts)
	}
}

func TestSVGFilterThatIsNotDrawnLeavesTheElementAsItIs(t *testing.T) {
	rect := `<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>`
	plain, _ := testFilterPDF(t, rect, compliance.PDF_1_7)
	for _, filter := range []string{
		``, `<filter id="f"/>`, `<filter id="f"><feTurbulence/></filter>`,
		`<filter id="f"><feTurbulence/><feDisplacementMap in="SourceGraphic" in2="t"/></filter>`,
		`<filter id="f"><feColorMatrix type="luminanceToAlpha" values="0"/></filter>`,
		`<filter id="f"><feOffset/><feGaussianBlur stdDeviation="0"/></filter>`,
		`<filter id="f" width="0"><feGaussianBlur stdDeviation="3"/></filter>`,
		`<filter id="f">` + strings.Repeat(`<feGaussianBlur stdDeviation="3"/>`, 65) + `</filter>`,
	} {
		content, _ := testFilterPDF(t, filter+rect, compliance.PDF_1_7)
		// An image with a filter is cut off at its edge
		content = strings.Replace(content, "q\n0 792 m\n300 792 l\n300 492 l\n0 492 l\nh\nW\nn\n", "", 1)
		if !strings.Contains(content, "1 0 0 rg\n50 742 m\n110 742 l\n110 702 l\n50 702 l\nf\n") ||
			strings.Contains(content, " Do\n") || len(content) > len(plain)+100 {
			t.Errorf("%.80s: %q", filter, content)
		}
	}
}

func TestSVGFilterOfATextAndUnderAClipPath(t *testing.T) {
	parts := testFilterParts(t, testShadow+`<text x="50" y="90" font-size="80" filter="url(#f)">l</text>`)
	if len(parts) != 2 || parts[0].picture == nil {
		t.Fatalf("parts %+v", parts)
	}
	most := 0
	for x := 60.0; x < 90.0; x++ {
		alpha, _ := testAlphaAt(t, parts[0].picture, x, 80)
		most = max(most, alpha)
	}
	if most < 60 || most > 120 {
		t.Errorf("an alpha of %d", most)
	}
	// The clip path of the element clips its shadow, but not what is blurred
	content, _ := testFilterPDF(t, testShadow+`<clipPath id="c"><rect x="50" y="50" width="70" height="70"/></clipPath>`+
		`<rect x="50" y="50" width="90" height="40" clip-path="url(#c)" filter="url(#f)"/>`, compliance.PDF_1_7)
	if strings.Count(content, "120 672 l\n") != 2 {
		t.Errorf("content %q", content)
	}
	parts = testFilterParts(t, testShadow+`<clipPath id="c"><rect x="50" y="50" width="70" height="70"/></clipPath>`+
		`<rect x="50" y="50" width="90" height="40" clip-path="url(#c)" filter="url(#f)"/>`)
	testAlphaIs(t, "past the clip", parts[0].picture, 135, 90, 127)
}

func TestSVGFilterOfAStrokeAGradientAndAPicture(t *testing.T) {
	filter := `<filter id="f" x="-1" y="-1" width="3" height="3"><feDropShadow dx="0" dy="0" stdDeviation="2"/></filter>`
	parts := testFilterParts(t, filter+`<path d="M40 60 H140" stroke="red" stroke-width="20" stroke-dasharray="40 20" `+
		`filter="url(#f)"/>`)
	if len(parts) != 1 { // A box of no height, so the filter is not drawn
		t.Fatalf("parts %+v", parts)
	}
	parts = testFilterParts(t, filter+`<path d="M40 60 H140 V100" stroke="red" fill="none" stroke-width="20" `+
		`stroke-dasharray="40 20" filter="url(#f)"/>`)
	testAlphaIs(t, "dash", parts[0].picture, 60, 60, 255)
	testAlphaIs(t, "gap", parts[0].picture, 90, 60, 0)
	testAlphaIs(t, "end of a dash", parts[0].picture, 80, 60, 124)
	parts = testFilterParts(t, filter+`<linearGradient id="g"><stop/><stop offset="1" stop-opacity="0"/></linearGradient>`+
		`<rect x="50" y="50" width="100" height="40" fill="url(#g)" filter="url(#f)"/>`)
	testAlphaIs(t, "gradient", parts[0].picture, 75, 70, 191)
	testAlphaIs(t, "gradient", parts[0].picture, 125, 70, 64)
	parts = testFilterParts(t, filter+`<image x="50" y="50" width="100" height="100" href="data:;base64,`+
		testPictureData+`" filter="url(#f)"/>`)
	if len(parts) != 2 || parts[0].picture == nil {
		t.Fatalf("parts %+v", parts)
	}
	testAlphaIs(t, "picture", parts[0].picture, 100, 100, 255)
}

func TestSVGFilterIsScaledWithTheImageAndDrawnOnce(t *testing.T) {
	image, err := NewSVGImage(strings.NewReader(`<svg width="300" height="300">` + testShadow +
		`<rect x="50" y="50" width="60" height="40" filter="url(#f)"/>` +
		`<rect x="150" y="50" width="60" height="40" filter="url(#f)"/></svg>`))
	if err != nil {
		t.Fatal(err)
	}
	image.ScaleBy(0.5)
	doc := testNewDoc()
	for i := 0; i < 3; i++ {
		image.DrawOn(NewPage(doc.pdf, letter.Portrait()))
	}
	if count := strings.Count(string(doc.complete()), "/Subtype /Image"); count != 2 {
		t.Errorf("%d images", count) // A picture and its soft mask
	}
	testAlphaIs(t, "half", image.filtered[image.paths[0]][0].picture, 45, 45, 127)
	testAlphaIs(t, "half", image.filtered[image.paths[1]][0].picture, 95, 45, 127)
}

func TestSVGFilterIsLeftOutInPDFA1(t *testing.T) {
	content, pdf := testFilterPDF(t, testShadow+`<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>`,
		compliance.PDF_A_1B)
	if strings.Contains(pdf, "/SMask") || strings.Contains(content, " Do\n") || !strings.Contains(content, "1 0 0 rg\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGFiltersAreLimited(t *testing.T) {
	const page = `<rect width="300" height="300" filter="url(#f)"/>`
	wide := `<filter id="f"><feGaussianBlur stdDeviation="1"/>`
	for name, svg := range map[string]string{
		"many": wide + `</filter>` + strings.Repeat(page, 1000),
		"doubled": wide + strings.Repeat(`<feComposite operator="arithmetic" k1=".5" k2=".3" k3=".3"/>`, 60) +
			`<feColorMatrix values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0"/></filter>` + page,
		"merged": wide + strings.Repeat(`<feMerge><feMergeNode/><feMergeNode/></feMerge>`, 60) + `</filter>` + page,
		"far":    wide + `</filter><path d="M0 0L1e8 1e8" stroke="red" stroke-dasharray="1 1" filter="url(#f)"/>`,
		"huge": `<filter id="f"><feDropShadow dx="1e30" dy="1e5" stdDeviation="1e30"/></filter>` + page +
			`<rect x="1e30" width="1e35" height="1e38" stroke="red" stroke-width="1e20" filter="url(#f)"/>`,
	} {
		start := time.Now()
		testFilterParts(t, svg)
		if took := time.Since(start); took > fuzzRaceTime*10*time.Second {
			t.Errorf("%s took %v", name, took)
		}
	}
	image, err := NewSVGImage(strings.NewReader(`<svg width="300" height="300">` + wide +
		`</filter><path filter="url(#f)" d="M0 0` + strings.Repeat(`L300 300L1 0`, 400000) + `"/></svg>`))
	if err != nil {
		t.Fatal(err)
	}
	pdf := testNewPDF()
	image.DrawOn(NewPage(pdf, letter.Portrait()))
	if err := pdf.Complete(); err == nil || !strings.Contains(err.Error(), "too many to draw") {
		t.Errorf("error %v", err)
	}
}

func TestSVGFilterOnAPageThatWasRead(t *testing.T) {
	objects := testRead(t, testPDFWithObjects("<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"))
	doc := testNewDoc()
	image := testNewSVG(t, `<svg width="300" height="300">`+testShadow+
		`<rect x="50" y="50" width="60" height="40" filter="url(#f)"/></svg>`)
	page := NewPageFromObject(doc.pdf, doc.pdf.GetPageObjects(objects)[0])
	image.DrawOn(page)
	page.Complete(&objects)
	if err := doc.pdf.AddObjects(objects); err != nil {
		t.Fatal(err)
	}
	if count := strings.Count(string(doc.complete()), "/Subtype /Image"); count != 2 {
		t.Errorf("%d images", count)
	}
}

func TestSVGFilterAShadowTooFarAwayLeavesTheElement(t *testing.T) {
	content, _ := testFilterPDF(t, `<filter id="f" filterUnits="userSpaceOnUse" x="-1e6" y="0" width="2e6" height="300">`+
		`<feDropShadow dx="1e6" dy="0" stdDeviation="0"/></filter><g transform="scale(1e5)">`+
		`<rect width="9e-5" height="9e-5" fill="red" filter="url(#f)"/></g>`,
		compliance.PDF_1_7)
	if !strings.Contains(content, "1 0 0 rg\n0 792 m\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGFiltersInFiltersDrawWhatTheyHoldOnce(t *testing.T) {
	hard := `<filter id="f" x="-9" y="-9" width="19" height="19"><feDropShadow dx="1" dy="1" stdDeviation="0"/></filter>`
	_, pdf := testFilterPDF(t, hard+strings.Repeat(`<g filter="url(#f)">`, 40)+`<rect width="9" height="9"/>`+
		strings.Repeat(`</g>`, 40), compliance.PDF_1_7)
	if forms := testMaskForms(pdf); len(forms) != 40 {
		t.Errorf("%d forms", len(forms))
	}
	// Nor twice in PDF/A-1
	twice := `<filter id="f"><feMerge><feMergeNode in="SourceGraphic"/><feMergeNode in="SourceGraphic"/></feMerge></filter>`
	content, _ := testFilterPDF(t, twice+strings.Repeat(`<g filter="url(#f)">`, 40)+`<rect width="9" height="9"/>`+
		strings.Repeat(`</g>`, 40), compliance.PDF_A_1B)
	if count := strings.Count(content, "0 792 m\n9 792 l\n"); count != 1 {
		t.Errorf("drawn %d times", count)
	}
}

func TestSVGFilterOfAGradientThatHasNoInverse(t *testing.T) {
	for _, attributes := range []string{
		`gradientTransform="matrix(1e160 1e160 1e160 1e160 0 0)"`, `gradientTransform="matrix(1e-160 0 0 1e-160 0 0)"`,
		`gradientTransform="scale(1e-120)" x2="1e200"`, `x1="1e300" x2="-1e300"`, `x1="5" x2="5"`,
	} {
		for _, blurred := range []string{``, ` in="SourceAlpha"`} {
			testFilterParts(t, `<filter id="f"><feGaussianBlur`+blurred+` stdDeviation="2"/></filter>`+
				`<linearGradient id="g" gradientUnits="userSpaceOnUse" `+attributes+`><stop/><stop offset="1" `+
				`stop-color="red" stop-opacity=".5"/></linearGradient>`+
				`<rect width="50" height="50" fill="url(#g)" filter="url(#f)"/>`)
		}
	}
}

func TestSVGFilterOfAMaskHasTheClipsOfTheMask(t *testing.T) {
	svg := `<filter id="f" filterUnits="userSpaceOnUse" x="0" y="0" width="300" height="300">` +
		`<feDropShadow dx="0" dy="120" stdDeviation="2"/></filter><clipPath id="c"><rect width="300" height="300"/>` +
		`</clipPath><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="50" height="100">` +
		`<rect width="300" height="300" fill="white"/></mask>`
	for _, clip := range []string{``, ` clip-path="url(#c)"`} {
		parts := testFilterParts(t, svg+`<g filter="url(#f)"`+clip+`><g mask="url(#m)"><rect width="200" height="80"/></g></g>`)
		testAlphaIs(t, "masked", parts[0].picture, 25, 160, 255)
		testAlphaIs(t, "masked out", parts[0].picture, 90, 160, 0)
	}
}

func TestSVGFilterOfManyLinesInNoOrder(t *testing.T) {
	var path strings.Builder
	path.WriteString("M0 0")
	x := 1
	for i := 0; i < 40000; i++ {
		x = x * 7919 % 299993
		path.WriteString("L" + strconv.Itoa(x/1000) + "." + strconv.Itoa(x%1000) + " " + strconv.Itoa(1-i%2))
	}
	clips := ``
	for i := 0; i < 40; i++ {
		clips += `<g clip-path="url(#c)">`
	}
	blur := `<filter id="f" x="-1" width="3" y="-9" height="19"><feGaussianBlur stdDeviation="2"/></filter>`
	round := `<path filter="url(#f)" fill="none" stroke="red" stroke-width="9" stroke-dasharray="1 1" ` +
		`stroke-linejoin="round" stroke-linecap="round" d="M0 0` + strings.Repeat(`L300 300L0 299`, 2000) + `"/>`
	for name, svg := range map[string]string{
		"dashes": blur + round,
		"functions": `<style>rect{filter:` + strings.Repeat(`a() `, 250000) + `blur(1px)}g{filter:` +
			strings.Repeat(`a() `, 450) + `blur(1px)}</style>` + strings.Repeat(`<g/><rect/>`, 20000),
		"sorted": blur + `<path filter="url(#f)" d="` + path.String() + `"/>`,
		"clips": blur + `<clipPath id="c"><rect width="300" height="300"/></clipPath><g filter="url(#f)">` + clips +
			strings.Repeat(`<rect width="300" height="300"/>`, 100) + strings.Repeat(`</g>`, 41),
	} {
		start := time.Now()
		image := testNewSVG(t, `<svg width="300" height="300">`+svg+`</svg>`)
		pdf := testNewPDF()
		image.DrawOn(NewPage(pdf, letter.Portrait()))
		if err := pdf.Complete(); (err != nil) != (name == "clips" || name == "dashes") { // Too many to draw
			t.Errorf("%s: %v", name, err)
		}
		if took := time.Since(start); took > fuzzRaceTime*6*time.Second {
			t.Errorf("%s took %v", name, took)
		}
	}
}

func TestSVGFilterTheBlurredStrokeOfATextIsClosed(t *testing.T) {
	// The left side of the E, which closes its contour, is as dark as its other upright
	parts := testFilterParts(t, `<filter id="f" x="-1" y="-1" width="3" height="3"><feGaussianBlur stdDeviation="1"/>`+
		`</filter><text x="50" y="200" font-size="200" font-family="IBM Plex Sans" fill="none" stroke="#f00" `+
		`stroke-width="6" filter="url(#f)">BDEH</text>`)
	if len(parts) != 1 || parts[0].picture == nil {
		t.Fatalf("%+v", parts)
	}
	// Across the middle of the lower half of each letter there are the edges of its contours, in pairs
	data := parts[0].picture.data
	inverse, _ := svgInverse(parts[0].picture.matrix)
	alphas, err := decompressor.Inflate(data.alpha)
	if err != nil {
		t.Fatal(err)
	}
	row := int(math.Floor((inverse[3]*165.0 + inverse[5]) * float64(data.pixelHeight)))
	edges, inside := 0, false
	for x := 40.0; x < 600.0; x += 0.5 {
		column := int(math.Floor((inverse[0]*x + inverse[4]) * float64(data.pixelWidth)))
		dark := column >= 0 && column < data.pixelWidth && alphas[row*data.pixelWidth+column] > 100
		if dark != inside {
			inside = !inside
			edges++
		}
	}
	if edges != 2*(4+4+2+4) {
		t.Errorf("%d edges", edges)
	}
}
