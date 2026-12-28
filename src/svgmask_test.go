// svgmask_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bytes"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/corefont"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// The masks of the SVG images, and the gradients of strokes and texts, which
// are drawn in forms of their own.

// testMaskPDF is testGradientPDF for an image of 100 by 100 with the content.
func testMaskPDF(t *testing.T, svg string, comply compliance.Compliance) (string, string) {
	t.Helper()
	return testGradientPDF(t, `<svg width="100" height="100">`+svg+`</svg>`, comply)
}

// testMaskForms returns the streams of the forms of an uncompressed PDF, in turn.
func testMaskForms(pdf string) []string {
	forms := make([]string, 0)
	for _, part := range strings.Split(pdf, "/Subtype /Form")[1:] {
		_, stream, _ := strings.Cut(part, "stream\n")
		stream, _, _ = strings.Cut(stream, "\nendstream")
		forms = append(forms, stream)
	}
	return forms
}

const testMasked = `<g mask="url(#m)"><rect width="50" height="50" fill="red"/>` +
	`<rect x="40" width="50" height="50" fill="blue"/></g>`

func TestSVGMaskAMaskFadesItsElementAsOneGroup(t *testing.T) {
	content, pdf := testMaskPDF(t, `<mask id="m"><rect width="60" height="60" fill="white"/></mask>`+testMasked,
		compliance.PDF_1_7)
	forms := testMaskForms(pdf)
	if len(forms) != 2 || !strings.Contains(forms[0], "1 1 1 rg\n0 792 m\n60 792 l\n") ||
		!strings.Contains(forms[1], "1 0 0 rg\n") || !strings.Contains(forms[1], "0 0 1 rg\n") {
		t.Fatalf("forms %q", forms)
	}
	if strings.Contains(content, " rg\n") || strings.Count(content, " gs\n") != 1 || strings.Count(content,
		" Do\n") != 1 ||
		!strings.HasPrefix(content, "q\n/SM") {
		t.Errorf("content %q", content)
	}
	if strings.Count(pdf, "/SMask << /Type /Mask /S /Luminosity /G ") != 1 ||
		strings.Count(pdf, "/BBox [ 0 692 100 792 ] /Group << /S /Transparency /CS /DeviceRGB >>") != 2 {
		t.Error("no soft mask, or no groups")
	}
	// 10 percent around the bounding box, 90 by 50, is where the mask is
	if !strings.Contains(forms[0], "-9 797 m\n99 797 l\n99 737 l\n-9 737 l\n") {
		t.Errorf("the mask is not cut to its region: %q", forms[0])
	}
}

func TestSVGMaskAMaskOfTypeAlphaFadesByItsAlpha(t *testing.T) {
	for _, mask := range []string{`<mask id="m" mask-type="alpha">`, `<mask id="m" style="mask-type:alpha">`} {
		_, pdf := testMaskPDF(t, mask+`<rect width="60" height="60" fill-opacity="0.5"/></mask>`+testMasked,
			compliance.PDF_1_7)
		if !strings.Contains(pdf, "/SMask << /Type /Mask /S /Alpha /G ") || !strings.Contains(pdf, "/ca 0.5") {
			t.Errorf("%s: no mask of alpha", mask)
		}
	}
}

func TestSVGMaskTheUnitsOfAMaskPlaceItsContentAndItsRegion(t *testing.T) {
	_, pdf := testMaskPDF(t,
		`<mask id="m" maskContentUnits="objectBoundingBox" maskUnits="userSpaceOnUse" x="20" y="20"`+
			` width="30" height="30"><rect width="0.5" height="1" fill="white"/></mask>`+
			`<rect x="10" y="10" width="40" height="20" mask="url(#m)"/>`, compliance.PDF_1_7)
	forms := testMaskForms(pdf)
	if len(forms) != 2 || !strings.Contains(forms[0], "20 772 m\n50 772 l\n50 742 l\n20 742 l\n") ||
		!strings.Contains(forms[0], "10 782 m\n30 782 l\n30 762 l\n10 762 l\n") {
		t.Errorf("forms %q", forms)
	}
}

func TestSVGMaskAMaskInheritsFromTheElementsItIsInAndNotFromTheOneItMasks(t *testing.T) {
	_, pdf := testMaskPDF(t, `<g fill="lime"><mask id="m" opacity="0.5" display="none" transform="scale(2)">`+
		`<rect width="60" height="60"/></mask></g><g fill="red" mask="url(#m)"><rect width="50" height="50"/></g>`,
		compliance.PDF_1_7)
	forms := testMaskForms(pdf)
	if len(forms) != 2 || !strings.Contains(forms[0], "0 1 0 rg\n0 792 m\n60 792 l\n") || strings.Contains(pdf,
		"/ca 0.5") {
		t.Errorf("forms %q", forms)
	}
}

func TestSVGMaskAMaskThatIsNotThereIsLeftOutAndAnEmptyOneHidesTheElement(t *testing.T) {
	for _, mask := range []string{"", `<g id="m"/>`} {
		content, pdf := testMaskPDF(t, mask+testMasked, compliance.PDF_1_7)
		if !strings.Contains(content, "1 0 0 rg\n") || strings.Contains(pdf, "/SMask") {
			t.Errorf("%q: content %q", mask, content)
		}
	}
	for _, mask := range []string{`<mask id="m"/>`, `<mask id="m" width="0"><rect width="9" height="9"/></mask>`} {
		content, _ := testMaskPDF(t, mask+testMasked, compliance.PDF_1_7)
		if content != "" {
			t.Errorf("%q: content %q", mask, content)
		}
	}
	// A mask that masks what it draws with itself is drawn without
	content, _ := testMaskPDF(t,
		`<mask id="m"><rect width="60" height="60" fill="white" mask="url(#m)"/></mask>`+testMasked,
		compliance.PDF_1_7)
	if strings.Count(content, " Do\n") != 1 {
		t.Errorf("content %q", content)
	}
}

func TestSVGMaskMasksAreNested(t *testing.T) {
	content, pdf := testMaskPDF(t, `<mask id="n"><rect width="30" height="30" fill="white"/></mask>`+
		`<mask id="m"><rect width="60" height="60" fill="white" mask="url(#n)"/></mask>`+
		`<g mask="url(#m)"><rect width="50" height="50" fill="red" mask="url(#n)"/></g>`, compliance.PDF_1_7)
	forms := testMaskForms(pdf)
	// The mask n is one form in the region of the rect of 60 and one in that of 50
	if len(forms) != 6 || strings.Count(strings.Join(forms, ""), " gs\n") != 2 || strings.Count(content, " gs\n") != 1 {
		t.Errorf("%d forms, content %q", len(forms), content)
	}
}

func TestSVGMaskAnImageDrawnTwiceWritesItsFormsOnce(t *testing.T) {
	doc := testNewDoc()
	doc.pdf.SetCompression(false)
	image := testNewSVG(t,
		`<svg width="100" height="100"><mask id="m"><rect width="60" height="60" fill="white"/></mask>`+
			testMasked+`</svg>`)
	for range 2 {
		image.DrawOn(NewPage(doc.pdf, letter.Portrait()))
	}
	pdf := string(doc.complete())
	if len(testMaskForms(pdf)) != 2 || strings.Count(pdf, "/SMask") != 1 {
		t.Errorf("%d forms", len(testMaskForms(pdf)))
	}
}

func TestSVGMaskPDFA1DrawsTheElementWhole(t *testing.T) {
	content, pdf := testMaskPDF(t, `<mask id="m"><rect width="60" height="60" fill="white"/></mask>`+testMasked,
		compliance.PDF_A_1B)
	if strings.Contains(pdf, "/SMask") || strings.Contains(pdf, "/Transparency") || !strings.Contains(content,
		"1 0 0 rg\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGMaskAGradientStrokeIsAPatternInAForm(t *testing.T) {
	content, pdf := testMaskPDF(t, `<linearGradient id="g">`+testStops+`</linearGradient>`+
		`<path d="M10 10 L90 40" stroke="url(#g)" stroke-width="4" stroke-dasharray="6 2" stroke-linecap="round"/>`,
		compliance.PDF_1_7)
	forms := testMaskForms(pdf)
	if len(forms) != 1 || !strings.Contains(forms[0],
		"/Pattern CS\n/P1 SCN\n[6 2] 0 d\n1 J\n4 w\n10 782 m\n90 752 l\nS\n") {
		t.Fatalf("forms %q", forms)
	}
	if !strings.Contains(content, "/Fm") || strings.Contains(pdf, "/SMask") || !strings.Contains(pdf,
		"/Pattern << /P1 << /Type /Pattern /PatternType 2 /Matrix [ 80 0 0 -30 10 782 ] /Shading << /ShadingType 2") {
		t.Errorf("content %q", content)
	}
}

func TestSVGMaskAGradientStrokeFadesThroughASoftMaskButNotInPDFA1(t *testing.T) {
	svg := `<linearGradient id="g">` + testFade + `</linearGradient><path d="M10 10 L90 40" stroke="url(#g)"/>`
	_, pdf := testMaskPDF(t, svg, compliance.PDF_1_7)
	if len(testMaskForms(pdf)) != 2 || !strings.Contains(pdf, "/Group << /S /Transparency /CS /DeviceGray >>") ||
		strings.Count(pdf, "/SMask") != 1 {
		t.Error("no fade")
	}
	_, pdf = testMaskPDF(t, svg, compliance.PDF_A_1B)
	if len(testMaskForms(pdf)) != 1 || strings.Contains(pdf, "/SMask") || strings.Contains(pdf, "/Transparency") {
		t.Error("a fade in PDF/A-1")
	}
}

func TestSVGMaskAStrokeOfARepeatedGradientIsPaintedToItsMiters(t *testing.T) {
	// 100 wide, and the stroke 2 times 4 past it on both sides: 2 copies more
	_, pdf := testMaskPDF(t,
		`<linearGradient id="g" gradientUnits="userSpaceOnUse" x1="0" x2="50" spreadMethod="repeat">`+
			testStops+`</linearGradient><rect width="100" height="50" stroke="url(#g)" stroke-width="4"/>`,
		compliance.PDF_1_7)
	if !strings.Contains(pdf, "/Coords [ -50 0 150 0 ]") {
		t.Error("the gradient ends inside the stroke")
	}
}

func TestSVGMaskATextOfAGradientIsTextInAForm(t *testing.T) {
	content, pdf := testMaskPDF(t, `<linearGradient id="g">`+testStops+`</linearGradient>`+
		`<text x="10" y="50" font-size="20" fill="url(#g)">Text</text>`, compliance.PDF_A_3A_UA_1)
	forms := testMaskForms(pdf)
	if len(forms) != 1 || !strings.Contains(forms[0], "/Pattern cs\n/P1 scn\n") || !strings.Contains(forms[0],
		"BT\n") ||
		strings.Contains(content, "BT\n") || !strings.Contains(pdf, "/Resources << /Font << /F") {
		t.Errorf("forms %q", forms)
	}
}

func TestSVGMaskAGradientOnTheStrokeOfATextIsDrawnInItsShape(t *testing.T) {
	const gradient = `<linearGradient id="g">` + testStops + `</linearGradient>`
	for _, test := range []struct {
		attributes, invisible string
		visible               int
	}{
		{`fill="none"`, "BT\n", 1},                   // Invisible, so that it is found and read
		{`fill="red"`, "", 1},                        // Its fill is read
		{`fill="red" paint-order="stroke"`, "", 1},   // The stroke first
		{`fill="none" stroke-opacity="0.5"`, "x", 1}, // Faded as one
	} {
		content, pdf := testMaskPDF(t, gradient+`<text x="10" y="50" font-size="20" stroke="url(#g)" stroke-width="2" `+
			test.attributes+`>Text</text>`, compliance.PDF_A_3A_UA_1)
		forms := testMaskForms(pdf)
		if len(forms) != 3 {
			t.Fatalf("%s: forms %q", test.attributes, forms)
		}
		// The shape, the gradient, which is a form of its own, and the group of it
		if !strings.Contains(forms[0], "0 0 0 RG\n2 w\nBT\n") || !strings.Contains(forms[0], "\n1 Tr\n") ||
			!strings.Contains(forms[1], "/Pattern cs\n/P1 scn\n0 692 100 100 re\nf\n") ||
			strings.Contains(strings.Join(forms, ""), "/Pattern CS") {
			t.Errorf("%s: forms %q", test.attributes, forms)
		}
		if strings.Contains(content, " RG\n") || strings.Count(content, "BT\n") != test.visible ||
			strings.Contains(content, "3 Tr\n") != (test.invisible != "") ||
			strings.Contains(content, "/GS1 gs\n") != (test.invisible == "x") || !strings.Contains(pdf, "/S /Alpha") {
			t.Errorf("%s: content %q", test.attributes, content)
		}
		if first := strings.Index(content, "/SM") < strings.Index(content, "BT\n"); first !=
			strings.Contains(test.attributes, "paint-order") {
			t.Errorf("%s: order %q", test.attributes, content)
		}
	}
	// PDF/A-1 has no soft masks: the mean color of the stops; and so is a gradient of one color
	content, pdf := testMaskPDF(t, gradient+`<text x="10" y="50" font-size="20" fill="none" stroke="url(#g)">Text</text>`,
		compliance.PDF_A_1A)
	if !strings.Contains(content, "0.5 0 0.5 RG\n") || strings.Contains(pdf, "/SMask") {
		t.Errorf("content %q", content)
	}
	content, pdf = testMaskPDF(t, `<linearGradient id="g"><stop stop-color="#0f0"/></linearGradient>`+
		`<text x="10" y="50" font-size="20" fill="none" stroke="url(#g)">Text</text>`, compliance.PDF_1_7)
	if !strings.Contains(content, "0 1 0 RG\n") || len(testMaskForms(pdf)) != 0 {
		t.Errorf("content %q", content)
	}
}

func TestSVGMaskAFadingGradientOnTheStrokeOfATextHasAMaskOfItsOwn(t *testing.T) {
	_, pdf := testMaskPDF(t, `<linearGradient id="g">`+testFade+`</linearGradient>`+
		`<text x="10" y="50" font-size="20" fill="none" stroke="url(#g)">Text</text>`, compliance.PDF_1_7)
	if forms := testMaskForms(pdf); len(forms) != 4 || strings.Count(pdf, "/S /Alpha") != 1 ||
		strings.Count(pdf, "/S /Luminosity") != 1 {
		t.Errorf("forms %q", forms)
	}
}

func TestSVGMaskAPageThatWasReadGetsTheFormsAndWhatTheyDrawWith(t *testing.T) {
	svg := `<svg width="100" height="100"><linearGradient id="g">` + testFade + `</linearGradient>` +
		`<mask id="m"><text x="5" y="50" font-size="30" fill="url(#g)">Mask</text></mask>` +
		`<g mask="url(#m)"><rect width="100" height="100" fill="url(#g)"/>` +
		`<path d="M10 10 L90 40" stroke="url(#g)"/></g></svg>`
	for _, merge := range []bool{false, true} {
		objects := testRead(t, testPDFWithObjects("<< /Type /Catalog /Pages 2 0 R >>",
			"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
			"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /XObject << /Fm7 5 0 R >> >> >>",
			"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
			"<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Length 0 >>\nstream\n\nendstream"))
		doc := testNewDoc()
		image := testNewSVG(t, svg)
		for i, pageObj := range doc.pdf.GetPageObjects(objects) {
			page := NewPageFromObject(doc.pdf, pageObj)
			if i == 0 {
				font := NewFontForObjects(&objects, bytes.NewReader(testFontBytes(t,
					"tests/fonts/IBMPlexSans-Regular.ttf")))
				page.AddFontResource(font, &objects)
				image.SetFont(font)
			} else {
				image.SetFont(pageObj.AddCoreFontResource(corefont.Helvetica(), &objects))
			}
			image.DrawOn(page)
			image.DrawOn(page)
			page.Complete(&objects)
		}
		var err error
		if merge {
			err = doc.pdf.Merge(objects)
		} else {
			err = doc.pdf.AddObjects(objects)
		}
		if err != nil {
			t.Fatal(err)
		}
		objects = testRead(t, doc.complete())
		// Every reference of a form is to an object that is there, and every
		// name its content uses is in its resources
		forms := 0
		for _, obj := range objects {
			if !slices.Contains(obj.dict, "/Form") {
				continue
			}
			forms++
			for i, token := range obj.dict {
				if token == "R" {
					if n, _ := strconv.Atoi(obj.dict[i-2]); n < 1 || n > len(objects) || len(objects[n-1].dict) == 0 {
						t.Errorf("merge %v: %d is not an object", merge, n)
					}
				}
			}
			for _, name := range strings.Fields(string(obj.GetData())) {
				if strings.HasPrefix(name, "/") && name != "/Pattern" && !slices.Contains(obj.dict, name) {
					t.Errorf("merge %v: no %s in %v", merge, name, obj.dict)
				}
			}
		}
		if forms < 10 {
			t.Errorf("merge %v: %d forms", merge, forms)
		}
	}
}

func TestSVGMaskMasksWithinMasksAreLimited(t *testing.T) {
	// Each mask draws the next one ten times
	svg := `<svg width="10" height="10">`
	for i := range 12 {
		svg += `<mask id="m` + strconv.Itoa(i) + `">` + strings.Repeat(
			`<rect width="9" height="9" fill="white" mask="url(#m`+strconv.Itoa(i+1)+`)"/>`, 10) + `</mask>`
	}
	_, err := NewSVGImage(strings.NewReader(svg + `<rect width="9" height="9" mask="url(#m0)"/></svg>`))
	if err == nil {
		t.Error("no error")
	}
}

func TestSVGMaskTheMiterLimitOfAMaskedStrokeIsWritten(t *testing.T) {
	svg := `<mask id="m"><rect width="60" height="60" fill="white"/></mask>` +
		`<path d="M10 10 L40 10 L10 20" fill="none" stroke="red" mask="url(#m)"/>`
	content, _ := testMaskPDF(t, svg, compliance.PDF_A_1B)
	if !strings.Contains(content, "q\n4 M\n") {
		t.Errorf("PDF/A-1: content %q", content)
	}
	content, pdf := testMaskPDF(t, svg, compliance.PDF_1_7)
	if strings.Contains(content, " M\n") || !strings.Contains(testMaskForms(pdf)[1], "4 M\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGMaskTheTextsOfAnImageShareTheBudgetOfItsGradients(t *testing.T) {
	// About 430 copies a text, 60 texts: 26,000 with no budget
	var svg strings.Builder
	svg.WriteString(`<svg width="500" height="100"><linearGradient id="g" gradientUnits="userSpaceOnUse" x2="1"` +
		` spreadMethod="reflect">` + testStops + `</linearGradient>`)
	for i := range 60 {
		svg.WriteString(`<text x="` + strconv.Itoa(400+i) + `" y="50" fill="url(#g)">a</text>`)
	}
	svg.WriteString(`</svg>`)
	_, pdf := testGradientPDF(t, svg.String(), compliance.PDF_1_7)
	if pieces := strings.Count(pdf, "/FunctionType 2 "); pieces < 5000 || pieces > 12000 {
		t.Errorf("%d pieces", pieces)
	}
}
