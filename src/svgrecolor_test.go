// svgrecolor_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bufio"
	"bytes"
	"encoding/base64"
	"image"
	imagecolor "image/color"
	"image/jpeg"
	"image/png"
	"strings"
	"testing"

	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/internal/decompressor"
	"github.com/edragoev1/pdfjet/v9/src/internal/device"
	"github.com/edragoev1/pdfjet/v9/src/pagesize"
)

func testRecolorStep(function, value string) *svgColorStep {
	return newSVGColorStep(svgColorFunction(function, value), nil, false)
}

func TestSVGRecolorTheFunctionsOfTheFilterProperty(t *testing.T) {
	const c = 0x336699
	for _, test := range []struct {
		function, value string
		want            int32
	}{
		{"grayscale", "", 0x5f5f5f}, {"grayscale", "100%", 0x5f5f5f}, {"grayscale", "7", 0x5f5f5f},
		{"grayscale", "50%", 0x49627c}, {"sepia", "1", 0x7f7158}, {"saturate", "0", 0x5f5f5f},
		{"saturate", "2", 0x076dd3}, {"invert", "1", 0xcc9966}, {"invert", "50%", 0x808080},
		{"brightness", "2", 0x66ccff}, {"brightness", "0", 0x000000}, {"contrast", "0", 0x808080},
		{"contrast", "200%", 0x004db3}, {"hue-rotate", "360deg", c}, {"hue-rotate", "180deg", 0x8b5825},
		{"hue-rotate", "0.5turn", 0x8b5825}, {"hue-rotate", "200grad", 0x8b5825}, {"hue-rotate", "", c},
	} {
		got := int32(c)
		if step := testRecolorStep(test.function, test.value); step != nil {
			got = step.of(c)
		}
		if got != test.want {
			t.Errorf("%s(%s): %06x, not %06x", test.function, test.value, got, test.want)
		}
	}
	for _, test := range [][2]string{{"grayscale", "-1"}, {"grayscale", "x"}, {"hue-rotate", "90"}, {"hue-rotate", "1px"},
		{"brightness", "NaN"}, {"contrast", "1e9"}, {"glow", "1"}, {"grayscale", "1 1"}} {
		if svgColorFunction(test[0], test[1]) != nil {
			t.Errorf("%s(%s) is read", test[0], test[1])
		}
	}
	for _, test := range [][2]string{{"grayscale", "0"}, {"saturate", "1"}, {"brightness", "100%"}, {"contrast", "1"},
		{"invert", "0"}, {"sepia", "0"}, {"hue-rotate", "0"}} {
		if testRecolorStep(test[0], test[1]) != nil {
			t.Errorf("%s(%s) changes a color", test[0], test[1])
		}
	}
}

func testRecolored(t *testing.T, step, fill string) string {
	t.Helper()
	content, _ := testFilterPDF(t, `<filter id="f">`+step+`</filter>`+
		`<rect x="50" y="50" width="60" height="40" fill="`+fill+`" filter="url(#f)"/>`, compliance.PDF_1_7)
	end := strings.Index(content, " rg\n50 742 m\n")
	if end < 0 || strings.Contains(content, " Do\n") {
		t.Fatalf("%s: %q", step, content)
	}
	return content[strings.LastIndex(content[:end], "\n")+1 : end]
}

func TestSVGRecolorTheStepsOfAFilterKeepAShapeAShape(t *testing.T) {
	const sRGB = ` color-interpolation-filters="sRGB"`
	for _, test := range [][3]string{
		{`<feColorMatrix type="saturate" values="0"` + sRGB + `/>`, "red", "0.21 0.21 0.21"},
		{`<feColorMatrix type="saturate" values="0"/>`, "red", "0.5 0.5 0.5"}, // In linear RGB
		{`<feColorMatrix type="saturate"/>`, "red", "1 0 0"},
		{`<feColorMatrix type="hueRotate" values="0"/>`, "red", "1 0 0"},
		{`<feColorMatrix type="luminanceToAlpha"/>`, "red", "1 0 0"}, // Not drawn
		{`<feColorMatrix values="0 0 1 0 0 1 0 0 0 0 0 1 0 0 0 0 0 0 1 0"/>`, "red", "0 1 0"},
		{`<feComponentTransfer` + sRGB + `><feFuncR type="gamma" exponent="2"/></feComponentTransfer>`,
			"#800000", "0.25 0 0"},
		{`<feComponentTransfer` + sRGB + `><feFuncG type="table" tableValues="1 0 1"/></feComponentTransfer>`,
			"red", "1 1 0"},
		{`<feComponentTransfer` + sRGB + `><feFuncB type="discrete" tableValues=".2 1"/><feFuncR type="linear" slope=".4"/>` +
			`</feComponentTransfer>`, "red", "0.4 0 0.2"},
		{`<feComponentTransfer><feFuncB type="discrete" tableValues=""/></feComponentTransfer>`, "red", "1 0 0"},
	} {
		if got := testRecolored(t, test[0], test[1]); got != test[2] {
			t.Errorf("%s: %s, not %s", test[0], got, test[2])
		}
	}
}

func TestSVGRecolorWhatAnInnerFilterDrawsToo(t *testing.T) {
	content, _ := testFilterPDF(t, `<g style="filter:grayscale(1)"><rect x="50" y="50" width="60" height="40" fill="red" `+
		`style="filter:drop-shadow(3px 3px 0 blue)"/></g>`, compliance.PDF_1_7)
	if !strings.Contains(content, "0.07 0.07 0.07 rg\n") || strings.Contains(content, "0 0 1 rg") {
		t.Errorf("the shadow: %q", content)
	}
}

func TestSVGRecolorTheStopsOfAGradient(t *testing.T) {
	image := &SVGImage{}
	stops := []svgStop{{offset: 0.0, color: 0xff0000, opacity: 1.0}, {offset: 1.0, color: 0x0000ff, opacity: 0.5}}
	line := image.recoloring([]*svgColorStep{testRecolorStep("grayscale", "1")}).gradient(&svgGradient{stops: stops})
	if len(line.stops) != 2 || line.stops[0].color != 0x363636 || line.stops[1].color != 0x121212 ||
		line.stops[1].opacity != 0.5 {
		t.Errorf("%+v", line.stops)
	}
	linear := newSVGColorStep(svgSaturation(0.0, 0.213, 0.072), nil, true)
	bent := image.recoloring([]*svgColorStep{linear}).gradient(&svgGradient{stops: stops})
	if len(bent.stops) != 9 || bent.stops[4].offset != 0.5 || bent.stops[4].opacity != 0.75 {
		t.Errorf("%+v", bent.stops)
	}
	if stops[0].color != 0xff0000 || len(image.recolorings.next) != 2 ||
		image.recoloring([]*svgColorStep{linear}) != image.recolorings.next[linear] {
		t.Error("the stops of the gradient itself changed, or the recoloring was made again")
	}
}

func testRecolorPNG(t *testing.T, picture image.Image) *ImageData {
	t.Helper()
	var buf bytes.Buffer
	if err := png.Encode(&buf, picture); err != nil {
		t.Fatal(err)
	}
	data, err := NewImageDataFromBytes(buf.Bytes())
	if err != nil {
		t.Fatal(err)
	}
	return data
}

func testRecolorJPEG(t *testing.T) []byte {
	t.Helper()
	picture := image.NewRGBA(image.Rect(0, 0, 16, 16))
	for i := range picture.Pix {
		picture.Pix[i] = 255
	}
	var buf bytes.Buffer
	if err := jpeg.Encode(&buf, picture, nil); err != nil {
		t.Fatal(err)
	}
	return buf.Bytes()
}

func TestSVGRecolorThePictures(t *testing.T) {
	r := (&SVGImage{}).recoloring([]*svgColorStep{testRecolorStep("invert", "1")})
	// 40 different rows have all the filter types of a PNG tried
	rgb, deep := image.NewNRGBA(image.Rect(0, 0, 7, 40)), image.NewNRGBA64(image.Rect(0, 0, 7, 40))
	gray := image.NewGray(image.Rect(0, 0, 7, 40))
	for y := 0; y < 40; y++ {
		for x := 0; x < 7; x++ {
			c := imagecolor.NRGBA{byte(x * 30), byte(y * 6), byte(x*y + 1), 255}
			rgb.SetNRGBA(x, y, c)
			deep.Set(x, y, c)
			gray.SetGray(x, y, imagecolor.Gray{Y: byte(x * y)})
		}
	}
	for name, picture := range map[string]image.Image{"8 bits": rgb, "16 bits": deep} {
		data := testRecolorPNG(t, picture)
		made := r.picture(data)
		pixels, err := decompressor.Inflate(made.data)
		if err != nil || len(pixels) != 3*7*40 || made.bitsPerComponent != 8 || made.decodeColors != 0 || made == data {
			t.Fatalf("%s: %d bytes, %v", name, len(pixels), err)
		}
		for i := 0; i < 7*40; i++ {
			c := rgb.NRGBAAt(i%7, i/7)
			if pixels[3*i] != 255-c.R || pixels[3*i+1] != 255-c.G || pixels[3*i+2] != 255-c.B {
				t.Fatalf("%s: pixel %d is %v of %v", name, i, pixels[3*i:3*i+3], c)
			}
		}
		if r.picture(data) != made {
			t.Errorf("%s: made again", name)
		}
	}
	data := testRecolorPNG(t, gray)
	made := r.picture(data)
	if len(made.palette) != 768 || made.palette[0] != 255 || made.palette[767] != 0 || &made.data[0] != &data.data[0] ||
		made.decodeColors != data.decodeColors || data.palette != nil {
		t.Errorf("gray: %d", len(made.palette))
	}
	// The transparent color of a PNG is that of its pixels before
	keyed := *testRecolorPNG(t, rgb)
	keyed.colorKeyMask = []int{30, 30, 6, 6, 2, 2}
	made = r.picture(&keyed)
	alpha, err := decompressor.Inflate(made.alpha)
	if err != nil || made.colorKeyMask != nil || len(alpha) != 280 || alpha[8] != 0 || bytes.Count(alpha, []byte{0}) != 1 {
		t.Errorf("transparent color: %d bytes, %v", len(alpha), err)
	}
	photo, err := NewImageDataFromBytes(testRecolorJPEG(t))
	if err != nil {
		t.Fatal(err)
	}
	made = r.picture(photo)
	samples, err := decompressor.Inflate(made.recolor)
	if err != nil || len(samples) != 3*17*17*17 || samples[0] != 255 || samples[3*16] != 0 || samples[3*16+1] != 255 ||
		photo.recolor != nil {
		t.Errorf("JPEG: %d samples, %v", len(samples), err)
	}
	inks := *photo
	inks.colorSpace = device.CMYK
	broken := *testRecolorPNG(t, rgb)
	broken.data = broken.data[:len(broken.data)/2]
	if r.picture(&inks) != &inks || r.picture(&broken) != &broken {
		t.Error("a CMYK JPEG, or data that cannot be read, is not left as it is")
	}
}

func testRecolorPhoto(t *testing.T) string {
	t.Helper()
	return `<image x="10" y="10" width="50" height="50" style="filter:sepia(1)" href="data:image/jpeg;base64,` +
		base64.StdEncoding.EncodeToString(testRecolorJPEG(t)) + `"/>`
}

func TestSVGRecolorAJPEGIsInTheFileAsItWas(t *testing.T) {
	photo := testRecolorJPEG(t)
	for _, level := range []compliance.Compliance{compliance.PDF_1_7, compliance.PDF_A_3A_UA_1, compliance.PDF_A_1A} {
		_, pdf := testFilterPDF(t, testRecolorPhoto(t), level)
		if !strings.Contains(pdf, string(photo)) || strings.Count(pdf, "/ColorSpace [/DeviceN [/R /G /B] /DeviceRGB ") != 1 ||
			strings.Count(pdf, "/FunctionType 0") != 1 {
			t.Errorf("%v: the JPEG or its function is not in the PDF once", level)
		}
	}
}

func TestSVGRecolorAPictureOnAPageThatWasRead(t *testing.T) {
	var first bytes.Buffer
	pdf := NewPDF(bufio.NewWriter(&first))
	NewPage(pdf, pagesize.NewPageSize(300, 300))
	if err := pdf.Complete(); err != nil {
		t.Fatal(err)
	}
	var second bytes.Buffer
	pdf = NewPDF(bufio.NewWriter(&second))
	objects, err := pdf.Read(first.Bytes())
	if err != nil {
		t.Fatal(err)
	}
	pages := pdf.GetPageObjects(objects)
	page := NewPageFromObject(pdf, pages[0])
	svg, err := NewSVGImage(strings.NewReader(`<svg xmlns="http://www.w3.org/2000/svg" width="300" height="300">` +
		testRecolorPhoto(t) + `</svg>`))
	if err != nil {
		t.Fatal(err)
	}
	svg.DrawOn(page)
	page.Complete(&objects)
	pdf.AddObjects(objects)
	if err := pdf.Complete(); err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(second.String(), "/NChannel") || strings.Count(second.String(), "/FunctionType 0") != 1 {
		t.Error("the picture is not in its new colors")
	}
}

func TestSVGRecolorOneImageInTwoPDFsHasTheFontsOfEach(t *testing.T) {
	source := `<svg xmlns="http://www.w3.org/2000/svg" width="300" height="300"><g style="filter:grayscale(1)">` +
		`<text x="10" y="50" fill="red">Text</text></g></svg>`
	shared, err := NewSVGImage(strings.NewReader(source))
	if err != nil {
		t.Fatal(err)
	}
	draw := func(svg *SVGImage) int {
		var buf bytes.Buffer
		pdf := NewPDF(bufio.NewWriter(&buf))
		svg.DrawOn(NewPage(pdf, pagesize.NewPageSize(300, 300)))
		svg.DrawOn(NewPage(pdf, pagesize.NewPageSize(300, 300)))
		if err := pdf.Complete(); err != nil {
			t.Fatal(err)
		}
		if strings.Count(buf.String(), "/FontFile3") == 0 {
			t.Error("the PDF has no font")
		}
		return buf.Len()
	}
	if first, second := draw(shared), draw(shared); first != second {
		t.Errorf("PDFs of %d and %d bytes", first, second)
	}
}

func TestSVGRecolorFiltersInFiltersAreNotDrawnWithoutEnd(t *testing.T) {
	// Each filter draws what is in it in 16 colors
	var filter, open strings.Builder
	filter.WriteString(`<filter id="f">`)
	merge := ""
	for i := 0; i < 16; i++ {
		name := "s" + string(rune('a'+i))
		filter.WriteString(`<feColorMatrix in="SourceGraphic" type="hueRotate" values="` + string(rune('1'+i%9)) +
			strings.Repeat("0", i/9) + `" result="` + name + `"/>`)
		merge += `<feMergeNode in="` + name + `"/>`
	}
	filter.WriteString(`<feMerge>` + merge + `</feMerge></filter>`)
	for i := 0; i < 8; i++ {
		open.WriteString(`<g filter="url(#f)">`)
	}
	svg, err := NewSVGImage(strings.NewReader(`<svg xmlns="http://www.w3.org/2000/svg" width="300" height="300">` +
		filter.String() + open.String() + `<rect width="50" height="50" fill="red"/>` + strings.Repeat(`</g>`, 8) + `</svg>`))
	if err != nil {
		t.Fatal(err)
	}
	pdf := NewPDF(bufio.NewWriter(new(bytes.Buffer)))
	svg.DrawOn(NewPage(pdf, pagesize.NewPageSize(300, 300)))
	if err := pdf.Complete(); err == nil || !strings.Contains(err.Error(), "too many to draw") {
		t.Errorf("the error is %v", err)
	}
}

func TestSVGRecolorThePicturesInManyColorsAreLimited(t *testing.T) {
	photo, err := NewImageDataFromBytes(testRecolorJPEG(t))
	if err != nil {
		t.Fatal(err)
	}
	svg := &SVGImage{}
	r := svg.recoloring([]*svgColorStep{testRecolorStep("invert", "1")})
	r.picture(photo)
	r.picture(photo) // Made once
	if want := int64(20*len(photo.data) + 8*17*17*17); svg.filterWork != want {
		t.Errorf("work of %d, not %d", svg.filterWork, want)
	}
	gray := testRecolorPNG(t, image.NewGray(image.Rect(0, 0, 7, 40)))
	before := svg.filterWork
	if r.picture(gray); svg.filterWork != before+20*7*40 {
		t.Errorf("work of %d for 280 pixels", svg.filterWork-before)
	}
	large := *photo
	large.data = make([]byte, svgMaxFilterWork/20)
	if r.picture(&large) != &large || svg.filterWork <= svgMaxFilterWork {
		t.Errorf("a picture of %d bytes is recolored", len(large.data))
	}
}
