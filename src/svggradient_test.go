// svggradient_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// testGradientPDF draws the SVG at 0, 0 on a Letter page and returns the
// page's content and the PDF, uncompressed.
func testGradientPDF(t *testing.T, svg string, comply compliance.Compliance) (string, string) {
	t.Helper()
	doc := testNewDoc()
	doc.pdf.SetCompression(false)
	doc.pdf.SetCompliance(comply)
	doc.pdf.SetTitle("Gradients")
	page := NewPage(doc.pdf, letter.Portrait())
	image := testNewSVG(t, svg)
	image.SetAltDescription("A gradient")
	image.SetLocation(0, 0)
	image.DrawOn(page)
	content := testContent(page)
	return content, string(doc.complete())
}

const testStops = `<stop offset="0" stop-color="#ff0000"/><stop offset="1" stop-color="#0000ff"/>`

func TestSVGGradientALinearGradientIsAnAxialShadingInTheBoundingBox(t *testing.T) {
	content, pdf := testGradientPDF(t, `<svg width="200" height="100"><linearGradient id="g">`+testStops+
		`</linearGradient><rect x="20" y="10" width="100" height="50" fill="url(#g)"/></svg>`, compliance.PDF_1_7)
	if !strings.Contains(content, "W\nn\n100 0 0 -50 20 782 cm\n/Sh1 sh\nQ\n") {
		t.Errorf("content %q", content)
	}
	want := "/Shading <<\n/Sh1 << /ShadingType 2 /ColorSpace /DeviceRGB /Coords [ 0 0 1 0 ] /Domain [ 0 1 ] " +
		"/Function << /FunctionType 3 /Domain [ 0 1 ] /Functions [ << /FunctionType 2 /Domain [ 0 1 ] " +
		"/C0 [ 1 0 0 ] /C1 [ 0 0 1 ] /N 1 >> ] /Bounds [ ] /Encode [ 0 1 ] >> /Extend [ true true ] >>\n>>"
	if !strings.Contains(pdf, want) {
		t.Errorf("no shading %q", want)
	}
}

func TestSVGGradientARadialGradientIsARadialShadingFromItsFocalPoint(t *testing.T) {
	_, pdf := testGradientPDF(t, `<svg width="200" height="200"><radialGradient id="g" fx="0.25">`+testStops+
		`</radialGradient><circle cx="100" cy="100" r="80" fill="url(#g)"/></svg>`, compliance.PDF_1_7)
	if !strings.Contains(pdf, "/ShadingType 3 /ColorSpace /DeviceRGB /Coords [ 0.25 0.5 0 0.5 0.5 0.5 ]") {
		t.Errorf("no radial shading")
	}
}

func TestSVGGradientStopsOfOneOffsetMakeAHardEdgeAndOffsetsDoNotGoBack(t *testing.T) {
	_, pdf := testGradientPDF(t, `<svg width="100" height="100"><linearGradient id="g">`+
		`<stop offset="20%" stop-color="#ff0000"/><stop offset="0.5" stop-color="#00ff00"/>`+
		`<stop offset="0.3" stop-color="#0000ff"/><stop offset="1" stop-color="#000000"/>`+
		`</linearGradient><rect width="100" height="100" fill="url(#g)"/></svg>`, compliance.PDF_1_7)
	// Red to 0.2, red to green, then blue from 0.5 (its 0.3 is the 0.5 before
	// it) to black: four stops, a fifth at 0, and the empty piece left out
	want := "/Bounds [ 0.2 0.5 ] /Encode [ 0 1 0 1 0 1 ]"
	if !strings.Contains(pdf, want) || !strings.Contains(pdf, "/C0 [ 0 0 1 ] /C1 [ 0 0 0 ]") {
		t.Errorf("no %q", want)
	}
}

func TestSVGGradientUserSpaceUnitsAndTheGradientTransformArePlaced(t *testing.T) {
	content, pdf := testGradientPDF(t, `<svg width="200" height="200"><linearGradient id="g"`+
		` gradientUnits="userSpaceOnUse" x1="50" x2="150" gradientTransform="translate(0 10)">`+testStops+
		`</linearGradient><g transform="scale(2)"><rect width="50" height="50" fill="url(#g)"/></g></svg>`,
		compliance.PDF_1_7)
	if !strings.Contains(content, "2 0 0 -2 0 772 cm\n") || !strings.Contains(pdf, "/Coords [ 50 0 150 0 ]") {
		t.Errorf("content %q", content)
	}
}

func TestSVGGradientAReflectedGradientRunsBackAndForthOverTheShape(t *testing.T) {
	_, pdf := testGradientPDF(t, `<svg width="100" height="100"><linearGradient id="g" x1="0" x2="0.5"`+
		` spreadMethod="reflect">`+testStops+`</linearGradient><rect width="100" height="100" fill="url(#g)"/></svg>`,
		compliance.PDF_1_7)
	// Two copies over the shape, the second backwards: blue to red
	if !strings.Contains(pdf, "/Coords [ 0 0 1 0 ] /Domain [ 0 2 ]") ||
		!strings.Contains(pdf, "/C0 [ 1 0 0 ] /C1 [ 0 0 1 ] /N 1 >> << /FunctionType 2 /Domain [ 0 1 ] "+
			"/C0 [ 0 0 1 ] /C1 [ 1 0 0 ]") || !strings.Contains(pdf, "/Bounds [ 1 ]") {
		t.Errorf("no reflected shading")
	}
}

func TestSVGGradientAGradientThatWouldRepeatTooOftenIsPadded(t *testing.T) {
	_, pdf := testGradientPDF(t, `<svg width="100" height="100"><linearGradient id="g" x2="0.0001"`+
		` spreadMethod="repeat">`+testStops+`</linearGradient><rect width="100" height="100" fill="url(#g)"/></svg>`,
		compliance.PDF_1_7)
	if !strings.Contains(pdf, "/Domain [ 0 1 ] /Function") {
		t.Errorf("not padded")
	}
}

func TestSVGGradientAGradientOfOneColorIsAFillOfThatColor(t *testing.T) {
	content, _ := testGradientPDF(t, `<svg width="100" height="100"><linearGradient id="g">`+
		`<stop offset="0" stop-color="#00ff00"/><stop offset="1" stop-color="lime"/>`+
		`</linearGradient><rect width="10" height="10" fill="url(#g)"/></svg>`, compliance.PDF_1_7)
	if strings.Contains(content, " sh\n") || !strings.HasPrefix(content, "0 1 0 rg\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGGradientStopsOfOneOpacityDrawTheFillAtIt(t *testing.T) {
	content, pdf := testGradientPDF(t, `<svg width="100" height="100"><linearGradient id="g">`+
		`<stop offset="0" stop-color="red" stop-opacity="0.5"/><stop offset="1" stop-color="rgba(0,0,255,0.5)"/>`+
		`</linearGradient><rect width="10" height="10" fill="url(#g)"/></svg>`, compliance.PDF_1_7)
	if !strings.Contains(content, " gs\n") || !strings.Contains(pdf, "/ca 0.5") {
		t.Errorf("content %q", content)
	}
}

func TestSVGGradientOneShadingIsWrittenForTheShapesItFillsAlike(t *testing.T) {
	content, pdf := testGradientPDF(t, `<svg width="100" height="100"><linearGradient id="g">`+testStops+
		`</linearGradient><rect width="10" height="10" fill="url(#g)"/>`+
		`<rect x="50" width="30" height="20" fill="url(#g)"/></svg>`, compliance.PDF_1_7)
	if strings.Count(content, "/Sh1 sh\n") != 2 || strings.Count(pdf, "/ShadingType") != 1 {
		t.Errorf("content %q", content)
	}
}

func TestSVGGradientTheShadingIsTheSameInPDFA1(t *testing.T) {
	_, pdf := testGradientPDF(t, `<svg width="100" height="100"><linearGradient id="g">`+testStops+
		`</linearGradient><rect width="10" height="10" fill="url(#g)"/></svg>`, compliance.PDF_A_1B)
	if !strings.Contains(pdf, "/ShadingType 2") {
		t.Error("no shading")
	}
}

func TestSVGGradientAPageThatWasReadGetsTheShadingInItsOwnResources(t *testing.T) {
	objects := testRead(t, testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"))
	doc := testNewDoc()
	page := NewPageFromObject(doc.pdf, doc.pdf.GetPageObjects(objects)[0])
	image := testNewSVG(t, `<svg width="100" height="100"><linearGradient id="g">`+testStops+
		`</linearGradient><rect width="10" height="10" fill="url(#g)"/></svg>`)
	image.SetLocation(0, 0)
	image.DrawOn(page)
	page.Complete(&objects)
	dict := strings.Join(doc.pdf.GetPageObjects(objects)[0].dict, " ")
	if !strings.Contains(dict, "/Shading << /Sh1 << /ShadingType 2") {
		t.Errorf("page %s", dict)
	}
}

func TestSVGGradientTheBoundingBoxOfACurveIsItsReachNotItsControlPoints(t *testing.T) {
	x0, y0, x1, y1, ok := svgBounds([]*svgPathOp{
		{cmd: 'M', x: 0, y: 0}, {cmd: 'C', x1: 0, y1: 100, x2: 100, y2: 100, x: 100, y: 0}})
	if !ok || x0 != 0 || y0 != 0 || x1 != 100 || y1 != 75 {
		t.Errorf("box %v %v %v %v", x0, y0, x1, y1)
	}
}

const testFade = `<stop offset="0" stop-color="#ff0000"/><stop offset="1" stop-color="#0000ff" stop-opacity="0"/>`

func TestSVGGradientStopsOfDifferentOpacitiesFadeTheFillThroughASoftMask(t *testing.T) {
	content, pdf := testGradientPDF(t, `<svg width="200" height="100"><linearGradient id="g">`+testFade+
		`</linearGradient><rect x="20" y="10" width="100" height="50" fill="url(#g)"/></svg>`, compliance.PDF_1_7)
	if !strings.HasPrefix(content, "q\n/SM") || !strings.Contains(content, " gs\n20 782 m\n") ||
		!strings.Contains(content, "W\nn\n100 0 0 -50 20 782 cm\n/Sh1 sh\nQ\n") || strings.Contains(pdf, "/ca") {
		t.Errorf("content %q", content)
	}
	for _, want := range []string{
		"/BBox [20 732 120 782]\n/Group << /S /Transparency /CS /DeviceGray >>\n" +
			"/Resources << /Shading << /Sh1 << /ShadingType 2 /ColorSpace /DeviceGray /Coords [ 0 0 1 0 ] ",
		"/C0 [ 1 ] /C1 [ 0 ] /N 1 >> ] /Bounds [ ] /Encode [ 0 1 ] >> /Extend [ true true ] >> >> >>\n" +
			"/Length 30\n>>\nstream\n100 0 0 -50 20 782 cm\n/Sh1 sh\n\nendstream\n",
		"<< /Type /ExtGState /SMask << /Type /Mask /S /Luminosity /G ",
		"/C0 [ 1 0 0 ] /C1 [ 0 0 1 ] /N 1",
	} {
		if !strings.Contains(pdf, want) {
			t.Errorf("no %q", want)
		}
	}
}

func TestSVGGradientOneColorOfDifferentOpacitiesIsAFade(t *testing.T) {
	content, pdf := testGradientPDF(t, `<svg width="100" height="100"><linearGradient id="g">`+
		`<stop offset="0" stop-color="#fff" stop-opacity="0.8"/><stop offset="0.6" stop-color="#fff" stop-opacity="0"/>`+
		`</linearGradient><rect width="10" height="10" fill="url(#g)"/></svg>`, compliance.PDF_1_7)
	if !strings.Contains(content, "/Sh1 sh\n") || !strings.Contains(pdf, "/C0 [ 0.8 ] /C1 [ 0 ]") {
		t.Errorf("content %q", content)
	}
}

func TestSVGGradientOneSoftMaskIsWrittenForTheShapesItFadesAlike(t *testing.T) {
	content, pdf := testGradientPDF(t, `<svg width="100" height="100"><linearGradient id="g">`+testFade+
		`</linearGradient><rect width="10" height="10" fill="url(#g)"/><rect width="10" height="10" fill="url(#g)"/>`+
		`<rect x="50" width="30" height="20" fill="url(#g)"/></svg>`, compliance.PDF_1_7)
	if strings.Count(content, "/SM") != 3 || strings.Count(pdf, "/Subtype /Form") != 2 ||
		strings.Count(pdf, "/SMask") != 2 {
		t.Errorf("content %q", content)
	}
}

func TestSVGGradientAFadeIsOpaqueInPDFA1(t *testing.T) {
	content, pdf := testGradientPDF(t, `<svg width="100" height="100"><linearGradient id="g">`+testFade+
		`</linearGradient><rect width="10" height="10" fill="url(#g)"/></svg>`, compliance.PDF_A_1B)
	if strings.Contains(content, " gs\n") || strings.Contains(pdf, "/SMask") || !strings.Contains(pdf, "/ShadingType 2") {
		t.Errorf("content %q", content)
	}
}

func TestSVGGradientAPageThatWasReadGetsTheSoftMaskInItsOwnResources(t *testing.T) {
	objects := testRead(t, testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"))
	doc := testNewDoc()
	page := NewPageFromObject(doc.pdf, doc.pdf.GetPageObjects(objects)[0])
	image := testNewSVG(t, `<svg width="100" height="100"><linearGradient id="g">`+testFade+
		`</linearGradient><rect width="10" height="10" fill="url(#g)"/></svg>`)
	image.SetLocation(0, 0)
	image.DrawOn(page)
	page.Complete(&objects)
	dict := strings.Join(doc.pdf.GetPageObjects(objects)[0].dict, " ")
	if !strings.Contains(dict, "/ExtGState << /SM") || !strings.Contains(dict, "/Shading << /Sh1 << /ShadingType 2") {
		t.Errorf("page %s", dict)
	}
}

// testFadeOnAReadPage draws two shapes of a fade on the page of the PDF with
// the entries, and adds the objects to a new PDF, merged or as they are: it
// returns the PDF written and the content drawn.
func testFadeOnAReadPage(t *testing.T, entries string, merge bool) ([]byte, string) {
	t.Helper()
	objects := testRead(t, testOnePagePDF(entries))
	doc := testNewDoc()
	page := NewPageFromObject(doc.pdf, doc.pdf.GetPageObjects(objects)[0])
	image := testNewSVG(t, `<svg width="100" height="100"><linearGradient id="g">`+testFade+
		`</linearGradient><rect width="10" height="10" fill="url(#g)"/><rect width="10" height="10" fill="url(#g)"/>`+
		`</svg>`)
	image.SetLocation(0, 0)
	image.DrawOn(page)
	content := string(page.getContent())
	page.Complete(&objects)
	var err error
	if merge {
		err = doc.pdf.Merge(objects)
	} else {
		err = doc.pdf.AddObjects(objects)
	}
	if err != nil {
		t.Fatalf("merge %v: %v", merge, err)
	}
	return doc.complete(), content
}

func TestSVGGradientAFadeOnAPageThatWasReadIsWrittenAfterTheObjectsOfThePDF(t *testing.T) {
	// The mask was written when it was drawn, so the objects of the PDF that
	// was read, which keep their numbers, could no longer be added: "object 1
	// is already taken".
	for _, merge := range []bool{false, true} {
		buf, content := testFadeOnAReadPage(t, "/Resources << >>", merge)
		if strings.Count(content, "/SM1 gs\n") != 2 {
			t.Errorf("merge %v: content %q", merge, content)
		}
		state := testResource(t, buf, "/ExtGState", "/SM1")
		i := slices.Index(state, "/G")
		if i == -1 || !slices.Contains(state, "/Luminosity") {
			t.Fatalf("merge %v: /SM1 is %v", merge, state)
		}
		objects := testRead(t, buf)
		number, _ := strconv.Atoi(state[i+1])
		group := strings.Join(objects[number-1].dict, " ")
		if !strings.Contains(group, "/Subtype /Form") || !strings.Contains(group, "/S /Transparency") ||
			string(objects[number-1].GetData()) != "10 0 0 -10 0 792 cm\n/Sh1 sh\n" {
			t.Errorf("merge %v: the group is %s", merge, group)
		}
		masks := 0
		for _, obj := range objects {
			if slices.Contains(obj.dict, "/SMask") {
				masks++
			}
		}
		if masks != 1 {
			t.Errorf("merge %v: %d masks", merge, masks)
		}
	}
}

func TestSVGGradientAFadeOnPagesThatWereReadIsAddedOnceForTheirObjects(t *testing.T) {
	read := testPDFWithObjects("<< /Type /Catalog /Pages 2 0 R >>", "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>")
	doc := testNewDoc()
	// The second objects, read again, get objects of their own.
	for _, objects := range [][]*PDFobj{testRead(t, read), testRead(t, read)} {
		for _, pageObj := range doc.pdf.GetPageObjects(objects) {
			page := NewPageFromObject(doc.pdf, pageObj)
			image := testNewSVG(t, `<svg width="100" height="100"><linearGradient id="g">`+testFade+
				`</linearGradient><rect width="10" height="10" fill="url(#g)"/></svg>`)
			image.DrawOn(page)
			page.Complete(&objects)
		}
		masks := 0
		for _, obj := range objects {
			if slices.Contains(obj.dict, "/SMask") {
				masks++
			}
		}
		pages := doc.pdf.GetPageObjects(objects)
		i, j := slices.Index(pages[0].dict, "/SM1"), slices.Index(pages[1].dict, "/SM1")
		if masks != 1 || i == -1 || j == -1 || pages[0].dict[i+1] != pages[1].dict[j+1] {
			t.Errorf("%d masks, pages %v and %v", masks, pages[0].dict, pages[1].dict)
		}
	}
}

func TestSVGGradientTheShadingAndMaskOfAReadPageAreNotThoseItHas(t *testing.T) {
	// A page that had /Sh1 and /SM1, as one that PDFjet drew a fade on, had
	// the new names taken: the fade drew the page's own shading.
	for _, merge := range []bool{false, true} {
		buf, content := testFadeOnAReadPage(t, "/Resources << /Shading << /Sh1 << /ShadingType 2 /ColorSpace "+
			"/DeviceRGB /Coords [ 0 0 1 0 ] /Function << /FunctionType 2 /Domain [ 0 1 ] /C0 [ 0 0 0 ] "+
			"/C1 [ 1 1 1 ] /N 1 >> >> >> /ExtGState << /SM2 << /ca 0.5 >> >> >>", merge)
		if !strings.Contains(content, "/SM3 gs\n") || !strings.Contains(content, "/Sh3 sh\n") {
			t.Errorf("merge %v: content %q", merge, content)
		}
		if value := testResource(t, buf, "/Shading", "/Sh1"); !slices.Contains(value, "/Function") {
			t.Errorf("merge %v: /Sh1 is %v", merge, value)
		}
		if value := testResource(t, buf, "/Shading", "/Sh3"); !slices.Contains(value, "/Extend") {
			t.Errorf("merge %v: /Sh3 is %v", merge, value)
		}
		if value := testResource(t, buf, "/ExtGState", "/SM2"); !slices.Contains(value, "/ca") {
			t.Errorf("merge %v: /SM2 is %v", merge, value)
		}
		if value := testResource(t, buf, "/ExtGState", "/SM3"); !slices.Contains(value, "/SMask") {
			t.Errorf("merge %v: /SM3 is %v", merge, value)
		}
	}
}

func TestSVGGradientAnImageOfManyCopiesDrawsTheGradientsPastItsBudgetPadded(t *testing.T) {
	// 7 stops reflected 511 times, 4088 pieces a rect: 8 rects spend 32704
	var svg strings.Builder
	svg.WriteString(`<svg width="200" height="100"><linearGradient id="g" gradientUnits="userSpaceOnUse" x2="0.2"` +
		` spreadMethod="reflect">`)
	for i := 0; i < 7; i++ {
		svg.WriteString(`<stop offset="` + strconv.Itoa(i) + `e-1" stop-color="#` + strconv.Itoa(100000+i*11111) + `"/>`)
	}
	svg.WriteString(`</linearGradient>`)
	for i := 0; i < 10; i++ {
		svg.WriteString(`<rect y="` + strconv.Itoa(i) + `" width="102.2" height="1" fill="url(#g)"/>`)
	}
	svg.WriteString(`</svg>`)
	_, pdf := testGradientPDF(t, svg.String(), compliance.PDF_1_7)
	if strings.Count(pdf, "/Domain [ 0 511 ]") != 2 || strings.Count(pdf, "/ShadingType 2") != 2 {
		t.Errorf("%d reflected, %d shadings", strings.Count(pdf, "/Domain [ 0 511 ]"), strings.Count(pdf, "/ShadingType"))
	}
}

func TestSVGGradientAFillPastTheBudgetOfTheImageIsTheMeanColorOfItsStops(t *testing.T) {
	// 256 stops, 257 pieces a fill: 255 fills spend 65535, and the rest are a color
	var svg strings.Builder
	svg.WriteString(`<svg width="100" height="100"><linearGradient id="g">`)
	for i := 0; i < 256; i++ {
		if i%2 == 0 {
			svg.WriteString(`<stop offset="` + strconv.Itoa(i) + `e-3" stop-color="#ffffff"/>`)
		} else {
			svg.WriteString(`<stop offset="` + strconv.Itoa(i) + `e-3" stop-color="#000000"/>`)
		}
	}
	svg.WriteString(`</linearGradient>`)
	for i := 0; i < 260; i++ {
		svg.WriteString(`<rect width="10" height="10" fill="url(#g)"/>`)
	}
	svg.WriteString(`</svg>`)
	content, _ := testGradientPDF(t, svg.String(), compliance.PDF_1_7)
	if strings.Count(content, "/Sh1 sh\n") != 255 || strings.Count(content, " re\n")+strings.Count(content, "f\n") == 0 {
		t.Errorf("%d shadings drawn", strings.Count(content, "/Sh1 sh\n"))
	}
}

func TestSVGGradientAGradientOfPiecesThatAreNotANumberIsPadded(t *testing.T) {
	// The inverse of the transform reaches -Inf, and the t of the corners is NaN
	content, pdf := testGradientPDF(t, `<svg width="100" height="100"><linearGradient id="g"`+
		` gradientUnits="userSpaceOnUse" x2="0" y2="1" gradientTransform="matrix(1e-300 0 0 1 1e9 0)"`+
		` spreadMethod="reflect">`+testStops+`</linearGradient><rect width="10" height="10" fill="url(#g)"/></svg>`,
		compliance.PDF_1_7)
	if !strings.Contains(content, "0 0 0 -1 1000000000 792 cm\n/Sh1 sh\n") ||
		!strings.Contains(pdf, "/Coords [ 0 0 0 1 ] /Domain [ 0 1 ]") ||
		!strings.Contains(pdf, "/C0 [ 1 0 0 ] /C1 [ 0 0 1 ]") {
		t.Errorf("content %q", content)
	}
}
