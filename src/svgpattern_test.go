// svgpattern_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bytes"
	"encoding/base64"
	"encoding/binary"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// The patterns of the SVG images, and the pictures in them.

const testDots = `<pattern id="p" width="10" height="5" patternUnits="userSpaceOnUse">` +
	`<rect width="4" height="4" fill="red"/></pattern>`

// testTilings returns the dictionaries of the tiling patterns of the PDF.
func testTilings(pdf string) []string {
	tilings := make([]string, 0)
	for _, part := range strings.Split(pdf, "/PatternType 1 ")[1:] {
		dict, _, _ := strings.Cut(part, " /Resources")
		tilings = append(tilings, dict)
	}
	return tilings
}

func TestSVGPatternAFillIsATilingPatternInAForm(t *testing.T) {
	content, pdf := testMaskPDF(t, testDots+`<rect x="20" y="10" width="50" height="50" fill="url(#p)"/>`,
		compliance.PDF_1_7)
	tilings := testTilings(pdf)
	if len(tilings) != 1 || tilings[0] != "/PaintType 1 /TilingType 1 /XStep 10 /YStep 5 "+
		"/Matrix [ 1 0 0 1 0 0 ] /BBox [ 0 787 10 792 ]" {
		t.Fatalf("tilings %q", tilings)
	}
	forms := testMaskForms(pdf)
	if len(forms) != 2 || !strings.Contains(forms[0], "1 0 0 rg\n0 792 m\n4 792 l\n4 788 l\n0 788 l\nf\n") ||
		!strings.Contains(forms[1], "/Pattern cs\n/T") || !strings.Contains(forms[1], " scn\n20 782 m\n") {
		t.Errorf("forms %q", forms)
	}
	if strings.Count(content, " Do\n") != 1 || strings.Contains(content, " rg\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGPatternWhatATileDrawsIsWrittenOnce(t *testing.T) {
	// The tiles of a bounding box are as many as the shapes, and what is in them one
	_, pdf := testMaskPDF(t, `<pattern id="p" width="0.5" height="0.5"><circle r="3"/></pattern>`+
		`<rect width="40" height="20" fill="url(#p)"/><rect y="50" width="20" height="30" fill="url(#p)"/>`,
		compliance.PDF_1_7)
	tilings := testTilings(pdf)
	if len(tilings) != 2 || !strings.Contains(tilings[0], "/XStep 20 /YStep 10 ") ||
		!strings.Contains(tilings[1], "/XStep 10 /YStep 15 /Matrix [ 1 0 0 1 0 -50 ]") {
		t.Errorf("tilings %q", tilings)
	}
	if forms := testMaskForms(pdf); len(forms) != 3 {
		t.Errorf("%d forms", len(forms))
	}
}

func TestSVGPatternTheUnitsTheViewBoxAndTheTransform(t *testing.T) {
	for _, test := range [][2]string{
		{`width=".5" height=".5" patternContentUnits="objectBoundingBox"`,
			"/XStep 32 /YStep 32 /Matrix [ 0.625 0 0 0.625 "},
		{`width="20" height="10" patternUnits="userSpaceOnUse" viewBox="0 0 10 10"`,
			"/XStep 20 /YStep 10 /Matrix [ 1 0 0 1 "},
		{`width="20" height="10" patternUnits="userSpaceOnUse" viewBox="0 0 10 10" preserveAspectRatio="none"`,
			"/XStep 20 /YStep 20 /Matrix [ 1 0 0 0.5 "},
		{`width="20%" height="10%" patternUnits="userSpaceOnUse" patternTransform="rotate(90)"`,
			"/XStep 20 /YStep 10 /Matrix [ 0 -1 1 0 "},
	} {
		_, pdf := testMaskPDF(t, `<pattern id="p" `+test[0]+`><rect width="4" height="4"/></pattern>`+
			`<rect width="40" height="40" fill="url(#p)"/>`, compliance.PDF_1_7)
		if tilings := testTilings(pdf); len(tilings) != 1 || !strings.Contains(tilings[0], test[1]) {
			t.Errorf("%s: %q", test[0], tilings)
		}
	}
}

func TestSVGPatternTakesWhatItHasNotFromThatOfItsHref(t *testing.T) {
	_, pdf := testMaskPDF(t, testDots+`<pattern id="q" href="#p" width="25"/><pattern id="r" xlink:href="#q" x="3"/>`+
		`<rect width="40" height="40" fill="url(#r)"/>`, compliance.PDF_1_7)
	if tilings := testTilings(pdf); len(tilings) != 1 ||
		!strings.Contains(tilings[0], "/XStep 25 /YStep 5 /Matrix [ 1 0 0 1 3 0 ]") {
		t.Errorf("tilings %q", tilings)
	}
}

func TestSVGPatternThatCannotBeDrawnIsTheColorAfterIt(t *testing.T) {
	for _, pattern := range []string{`<pattern id="p" width="0" height="5"><rect width="5" height="5"/></pattern>`,
		`<pattern id="p" width="5" height="5"/>`, `<pattern id="p" href="#p"/>`,
		`<pattern id="p" height="5"><rect width="5" height="5"/></pattern>`,
		`<pattern id="p" width="1" height="1" viewBox="0 0 0 1"><rect width="5" height="5"/></pattern>`} {
		content, pdf := testMaskPDF(t, pattern+`<rect width="40" height="40" fill="url(#p) red"/>`+
			`<rect width="40" height="40" fill="url(#p)"/>`, compliance.PDF_1_7)
		if len(testTilings(pdf)) != 0 || strings.Count(content, "f\n") != 1 ||
			!strings.Contains(content, "1 0 0 rg\n") {
			t.Errorf("%s: %q", pattern, content)
		}
	}
	// In itself, and a tile of less than a tenth of a point
	_, pdf := testMaskPDF(t, `<pattern id="p" width="10" height="10" patternUnits="userSpaceOnUse">`+
		`<rect width="5" height="5" fill="url(#p) red"/></pattern><rect width="40" height="40" fill="url(#p)"/>`,
		compliance.PDF_1_7)
	if len(testTilings(pdf)) != 1 || !strings.Contains(pdf, "1 0 0 rg\n") {
		t.Error("a pattern in itself")
	}
	content, _ := testMaskPDF(t, `<pattern id="p" width="0.05" height="9" patternUnits="userSpaceOnUse">`+
		`<rect width="5" height="5"/></pattern><rect width="40" height="40" fill="url(#p)"/>`, compliance.PDF_1_7)
	if content != "" {
		t.Errorf("content %q", content)
	}
}

func TestSVGPatternOfAStrokeAndItsOpacity(t *testing.T) {
	content, pdf := testMaskPDF(t, testDots+`<rect x="9" y="9" width="40" height="40" fill="none" stroke="url(#p)" `+
		`stroke-width="4" stroke-opacity="0.5"/>`, compliance.PDF_A_3A_UA_1)
	forms := testMaskForms(pdf)
	if len(forms) != 2 || !strings.Contains(forms[1], "/Pattern CS\n/T") || !strings.Contains(forms[1], " SCN\n") ||
		!strings.Contains(forms[1], "S\n") {
		t.Errorf("forms %q", forms)
	}
	if !strings.Contains(content, " gs\n") || !strings.Contains(pdf, "/CA 0.5") {
		t.Errorf("content %q", content)
	}
}

func TestSVGPatternOfATextIsInItsBoundingBox(t *testing.T) {
	_, pdf := testMaskPDF(t, testDots+`<pattern id="q" width="1" height="1"><rect width="9" height="9"/></pattern>`+
		`<text y="20" fill="url(#p)">a</text><text y="50" fill="url(#q)">b</text>`, compliance.PDF_1_7)
	tilings := testTilings(pdf)
	if len(tilings) != 2 || !strings.Contains(tilings[0], "/XStep 10 /YStep 5 ") ||
		strings.Contains(tilings[1], "/XStep 16 ") {
		t.Errorf("tilings %q", tilings)
	}
}

func TestSVGPatternIsScaledWithTheImage(t *testing.T) {
	doc := testNewDoc()
	doc.pdf.SetCompression(false)
	page := NewPage(doc.pdf, letter.Portrait())
	image := testNewSVG(t, `<svg width="100" height="100" viewBox="0 0 200 200">`+testDots+
		`<rect width="40" height="40" fill="url(#p)"/></svg>`)
	image.ScaleBy(4).SetLocation(50, 60)
	image.DrawOn(page)
	if tilings := testTilings(string(doc.complete())); len(tilings) != 1 || !strings.Contains(tilings[0],
		"/XStep 20 /YStep 10 /Matrix [ 1 0 0 1 0 0 ] /BBox [ 50 722 70 732 ]") {
		t.Errorf("tilings %q", tilings)
	}
}

// Ten patterns, each of ten shapes in the next, are ten tiles.
func TestSVGPatternsInPatternsAreDrawnOnce(t *testing.T) {
	var svg strings.Builder
	for i := range 10 {
		svg.WriteString(`<pattern id="p` + string(rune('0'+i)) +
			`" width="9" height="9" patternUnits="userSpaceOnUse">` +
			strings.Repeat(`<rect width="9" height="9" fill="url(#p`+string(rune('1'+i))+`) red"/>`, 10) + `</pattern>`)
	}
	start := time.Now()
	_, pdf := testMaskPDF(t, svg.String()+`<rect width="50" height="50" fill="url(#p0)"/>`, compliance.PDF_1_7)
	if len(testTilings(pdf)) != 10 || time.Since(start) > fuzzRaceTime*2*time.Second {
		t.Errorf("%d tilings in %v", len(testTilings(pdf)), time.Since(start))
	}
}

// testPictureData is a PNG of 2 by 1 pixels.
const testPictureData = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGP4" +
	"z8DAwPAfAAcAAf9+CLHQAAAAAElFTkSuQmCC"

func testPicture(attributes string) string {
	return `<image ` + attributes + ` href="data:image/png;base64,` + testPictureData + `"/>`
}

func TestSVGPictureIsFittedToItsWidthAndHeight(t *testing.T) {
	for _, test := range [][2]string{
		{`x="10" y="20" width="40" height="40"`, "q\n40 0 0 20 10 742 cm\n/Im"},
		{`x="10" y="20" width="40" height="40" preserveAspectRatio="xMinYMin"`, "q\n40 0 0 20 10 752 cm\n/Im"},
		{`x="10" y="20" width="40" height="40" preserveAspectRatio="none"`, "q\n40 0 0 40 10 732 cm\n/Im"},
		{`width="40" height="40" preserveAspectRatio="xMidYMid slice"`,
			"q\n0 792 m\n40 792 l\n40 752 l\n0 752 l\nh\nW\nn\n80 0 0 40 -20 752 cm\n/Im"},
		{`width="40"`, "q\n40 0 0 20 0 772 cm\n/Im"}, {`height="40" width="auto"`, "q\n80 0 0 40 0 752 cm\n/Im"},
		{``, "q\n2 0 0 1 0 791 cm\n/Im"}, {`width="50%" height="10%"`, "q\n20 0 0 10 15 782 cm\n/Im"},
		{`width="40" transform="rotate(90 0 0) translate(0 -20)"`, "q\n0 -40 20 0 0 792 cm\n/Im"},
	} {
		content, _ := testMaskPDF(t, testPicture(test[0]), compliance.PDF_1_7)
		if !strings.Contains(content, test[1]) {
			t.Errorf("%s: %q", test[0], content)
		}
	}
	for _, attributes := range []string{`width="0"`, `width="40" height="-1"`, `width="9" visibility="hidden"`} {
		if content, _ := testMaskPDF(t, testPicture(attributes), compliance.PDF_1_7); content != "" {
			t.Errorf("%s: %q", attributes, content)
		}
	}
}

func TestSVGPictureIsReadFromTheFileItselfAlone(t *testing.T) {
	data, _ := base64.StdEncoding.DecodeString(testPictureData)
	spaced := testPictureData[:20] + "\n \t" + testPictureData[20:]
	for _, href := range []string{"data:image/png;base64," + spaced,
		"DATA:;Base64," + strings.TrimRight(testPictureData, "="),
		" data:image/jpeg;x=y; base64 ," +
			strings.ReplaceAll(strings.ReplaceAll(testPictureData, "/", "%2f"), "+", "%2B")} {
		if buf := svgDataOf(strings.TrimSpace(href)); !bytes.Equal(buf, data) {
			t.Errorf("%q is %d bytes", href, len(buf))
		}
		content, _ := testMaskPDF(t, `<image href="`+href+`"/>`, compliance.PDF_1_7)
		if !strings.Contains(content, "/Im") {
			t.Errorf("%q is not drawn", href)
		}
	}
	for _, href := range []string{"", "#a", "../images/logo.png", "file:///etc/passwd", "https://example.com/a.png",
		"data:image/png," + testPictureData, "data:image/png;base64", "data:;base64,", "data:;base64,AAAA",
		"data:;base64,!" + testPictureData,
		"data:;base64,%zz" + testPictureData, "data:;base64," + testPictureData[:60],
		"data:image/svg+xml;base64," + base64.StdEncoding.EncodeToString([]byte("<svg width='9' height='9'></svg>"))} {
		content, _ := testMaskPDF(t, `<image width="9" height="9" href="`+href+`"/>`, compliance.PDF_1_7)
		if content != "" {
			t.Errorf("%q: %q", href, content)
		}
	}
}

func TestSVGPictureIsAddedToThePDFOnce(t *testing.T) {
	content, pdf := testMaskPDF(t, `<defs>`+strings.Replace(testPicture(`width="9"`), "<image", `<image id="i"`, 1)+
		`</defs><use href="#i"/><use href="#i" x="20" opacity="0.5"/>`+testPicture(`width="20"`),
		compliance.PDF_A_3A_UA_1)
	if strings.Count(content, " Do\n") != 3 || strings.Count(pdf, "/Subtype /Image") != 1 ||
		strings.Count(content, " gs\n") != 1 || !strings.Contains(pdf, "/ca 0.5") {
		t.Errorf("content %q", content)
	}
}

func TestSVGPictureInAPatternAndUnderAMask(t *testing.T) {
	_, pdf := testMaskPDF(t, `<pattern id="p" width="4" height="4" patternUnits="userSpaceOnUse">`+
		testPicture(`width="4"`)+`</pattern><mask id="m">`+testPicture(`width="50"`)+`</mask>`+
		`<rect width="50" height="50" fill="url(#p)" mask="url(#m)"/>`, compliance.PDF_1_7)
	if strings.Count(pdf, "/XObject << /Im") != 2 || strings.Count(pdf, "/Subtype /Image") != 1 {
		t.Error("the forms do not name the picture")
	}
}

func TestSVGPictureWithTransparencyIsRefusedInPDFA1(t *testing.T) {
	var data ImageData
	data.pixelWidth, data.pixelHeight, data.alpha, data.bitsPerComponent = 1, 1, []byte{0}, 8
	doc := testNewDoc()
	doc.pdf.SetCompliance(compliance.PDF_A_1B)
	page := NewPage(doc.pdf, letter.Portrait())
	if name := page.pictureName(&data); name != "" {
		t.Errorf("name %q", name)
	}
	if err := doc.pdf.Complete(); err == nil ||
		!strings.Contains(err.Error(), "cannot hold an image with transparency") {
		t.Errorf("%v", err)
	}
}

func TestSVGPicturesHaveALimitedNumberOfPixels(t *testing.T) {
	data, _ := base64.StdEncoding.DecodeString(testPictureData)
	picture := func(width, height uint32) string {
		large := bytes.Clone(data)
		binary.BigEndian.PutUint32(large[16:], width)
		binary.BigEndian.PutUint32(large[20:], height)
		return `<image href="data:;base64,` + base64.StdEncoding.EncodeToString(large) + `"/>`
	}
	for _, svg := range []string{picture(10000, 5001), picture(4000000000, 4000000000),
		picture(10000, 3000) + picture(10000, 2001)} {
		_, err := NewSVGImage(strings.NewReader("<svg>" + svg + "</svg>"))
		if err == nil || !strings.Contains(err.Error(), "have more than 50000000 pixels") {
			t.Errorf("%v", err)
		}
	}
	// A BMP of the older header, which is not read, is left out
	if _, err := NewSVGImage(strings.NewReader(`<svg><image href="data:;base64,Qk0AAAAAAAAAAAAAAAAMAAAAZABkAAEAGAAAAAAA"/></svg>`)); err != nil {
		t.Error(err)
	}
	// The same one twice is read once, and one that is not displayed is not read
	if _, err := NewSVGImage(strings.NewReader("<svg>" + picture(10000, 3000) + picture(10000, 3000) +
		"<defs>" + picture(10000, 5001) + "</defs></svg>")); err != nil {
		t.Error(err)
	}
}

func TestSVGPatternsAndPicturesOnPagesThatWereRead(t *testing.T) {
	objects := testRead(t, testPDFWithObjects("<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"))
	doc := testNewDoc()
	doc.pdf.SetCompression(false)
	image := testNewSVG(t, `<svg width="100" height="100">`+testDots+`<rect width="50" height="50" fill="url(#p)"/>`+
		testPicture(`y="50" width="50"`)+`</svg>`)
	for _, pageObj := range doc.pdf.GetPageObjects(objects) {
		page := NewPageFromObject(doc.pdf, pageObj)
		image.DrawOn(page)
		page.Complete(&objects)
	}
	if err := doc.pdf.AddObjects(objects); err != nil {
		t.Fatal(err)
	}
	pdf := string(doc.complete())
	if len(testTilings(pdf)) != 1 || strings.Count(pdf, "/Subtype /Image") != 1 || strings.Count(pdf, "/Pic") < 4 {
		t.Errorf("%d tilings, %d pictures", len(testTilings(pdf)), strings.Count(pdf, "/Subtype /Image"))
	}
}

// What many patterns, gradients or uses share is read once.
func TestSVGPatternsGradientsAndUsesReadWhatTheyShareOnce(t *testing.T) {
	long := strings.Repeat("translate(0 0) ", 14000)
	for _, svg := range []string{
		`<pattern id="p" patternTransform="` + long + `" viewBox="` + strings.Repeat(" ", 200000) +
			`0 0 9 9"><g/></pattern>` +
			strings.Repeat(`<pattern id="ID" href="#p"/>`, 4000),
		`<linearGradient id="p" gradientUnits="` + strings.Repeat(" ", 1000000) + `"><stop/></linearGradient>` +
			strings.Repeat(`<linearGradient id="ID" href="#p"/>`, 20000),
		`<linearGradient id="p" gradientTransform="` + long + `"><stop/></linearGradient>` +
			strings.Repeat(`<linearGradient id="ID" href="#p"/>`, 4000),
		`<image id="p" href="data:;base64,` + strings.Repeat("A", 1000000) + `"/>` +
			`<image href="data:;base64,` + strings.Repeat("A", 1000001) + `"/>` +
			strings.Repeat(`<use href="#p"/>`, 50000),
	} {
		parts := strings.Split(svg, "ID")
		var numbered strings.Builder
		for i, part := range parts {
			if i > 0 {
				numbered.WriteString("q" + strconv.Itoa(i))
			}
			numbered.WriteString(part)
		}
		start := time.Now()
		if _, err := NewSVGImage(strings.NewReader("<svg>" + numbered.String() + "</svg>")); err != nil {
			t.Fatal(err)
		}
		if time.Since(start) > fuzzRaceTime*2*time.Second {
			t.Errorf("%q took %v", svg[:20], time.Since(start))
		}
	}
}

// A pattern in a tspan is as deep as the tspan.
func TestSVGPatternsInTspansNestToALimit(t *testing.T) {
	nested := func(patterns int) string {
		var svg strings.Builder
		for i := range patterns {
			svg.WriteString(`<pattern id="p` + strconv.Itoa(i) +
				`" width="9" height="9" patternUnits="userSpaceOnUse">` +
				`<text>` + strings.Repeat("<tspan>", 8) + `<tspan fill="url(#p` + strconv.Itoa(i+1) + `)">a</tspan>` +
				strings.Repeat("</tspan>", 8) + `</text></pattern>`)
		}
		return "<svg>" + svg.String() + `<rect width="9" height="9" fill="url(#p0)"/></svg>`
	}
	if _, err := NewSVGImage(strings.NewReader(nested(3))); err != nil {
		t.Error(err)
	}
	if _, err := NewSVGImage(strings.NewReader(nested(6))); err == nil || !strings.Contains(err.Error(), "48 deep") {
		t.Errorf("%v", err)
	}
}

const testTextStroke = `<text x="10" y="50" font-size="20" stroke="url(#p) red" stroke-width="2" `

func TestSVGPatternOnTheStrokeOfATextIsDrawnInItsShape(t *testing.T) {
	for _, test := range []struct {
		attributes, invisible string
		visible               int
	}{
		{`fill="none"`, "3 Tr\n", 1}, // Invisible, so that it is found and read
		{`fill="blue"`, "", 1},
		{`fill="blue" paint-order="stroke"`, "", 1},
		{`fill="none" stroke-opacity="0.5"`, "3 Tr\n", 1},
	} {
		content, pdf := testMaskPDF(t, testDots+testTextStroke+test.attributes+`>Text</text>`, compliance.PDF_A_3A_UA_1)
		all := strings.Join(testMaskForms(pdf), "\x00")
		if !strings.Contains(all, "0 0 0 RG\n2 w\nBT\n") || !strings.Contains(all, "\n1 Tr\n") ||
			!strings.Contains(all, " scn\n0 692 100 100 re\nf\n") || strings.Contains(all, "/Pattern CS") ||
			len(testTilings(pdf)) != 1 || strings.Count(pdf, "/S /Alpha") != 1 {
			t.Errorf("%s: forms %q", test.attributes, all)
		}
		if strings.Contains(content, " RG\n") || strings.Count(content, "BT\n") != test.visible ||
			strings.Contains(content, "3 Tr\n") != (test.invisible != "") ||
			strings.Contains(content, "/GS1 gs\n") != strings.Contains(test.attributes, "opacity") {
			t.Errorf("%s: content %q", test.attributes, content)
		}
		if first := strings.Index(content, "/SM") < strings.Index(content, "BT\n"); first !=
			strings.Contains(test.attributes, "paint-order") {
			t.Errorf("%s: order %q", test.attributes, content)
		}
	}
	_, pdf := testMaskPDF(t, testDots+testTextStroke+`fill="url(#p)">Text</text>`, compliance.PDF_1_7)
	if tilings := testTilings(pdf); len(tilings) != 1 { // One for both
		t.Errorf("tilings %q", tilings)
	}
}

func TestSVGPatternOnTheStrokeOfATextInPDFA1IsItsMeanColor(t *testing.T) {
	const pattern = `<pattern id="p" width="4" height="4" patternUnits="userSpaceOnUse">`
	content, pdf := testMaskPDF(t, pattern+`<rect width="2" height="4" fill="red"/><rect x="2" width="2" height="4" `+
		`fill="blue"/></pattern>`+testTextStroke+`fill="none">Text</text>`, compliance.PDF_A_1A)
	if !strings.Contains(content, "0.5 0 0.5 RG\n2 w\n") || strings.Contains(pdf, "/SMask") {
		t.Errorf("content %q", content)
	}
	// Tiles that draw nothing
	content, _ = testMaskPDF(t, pattern+`<g/></pattern>`+testTextStroke+`fill="none">Text</text>`, compliance.PDF_A_1A)
	if strings.Contains(content, "BT\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGPatternOfAPictureOnTheStrokeOfATextInPDFA1IsTheColorAfterIt(t *testing.T) {
	picture := `<image width="4" height="4" href="data:image/jpeg;base64,` +
		base64.StdEncoding.EncodeToString(testRecolorJPEG(t)) + `"/></pattern>`
	for _, stroke := range [][2]string{{"url(#p) red", "1 0 0 RG\n"}, {"url(#p)", "0 0 0 RG\n"}} {
		text := `<text y="40" font-size="20" fill="none" stroke="` + stroke[0] + `">Text</text>`
		// Twice, as the mean is taken once
		content, _ := testMaskPDF(t, `<pattern id="p" width="4" height="4" patternUnits="userSpaceOnUse">`+picture+
			text+text, compliance.PDF_A_1A)
		if strings.Count(content, "\n1 Tr\n") != 2 || strings.Count(content, stroke[1]) != 1 {
			t.Errorf("%s: %q", stroke[0], content)
		}
	}
}

func TestSVGPatternOnTheStrokeOfATextThatIsNotDrawnIsTheColorAfterIt(t *testing.T) {
	content, _ := testMaskPDF(t, `<pattern id="p" width="0" height="4"><rect width="9" height="9"/></pattern>`+
		testTextStroke+`fill="none">Text</text>`, compliance.PDF_1_7)
	if !strings.Contains(content, "1 0 0 RG\n2 w\n") {
		t.Errorf("content %q", content)
	}
}
