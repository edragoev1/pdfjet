package pdfjet

import (
	"bufio"
	"fmt"
	"io"
	"math"
	"strings"
	"testing"
	"time"

	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// testFilterPixels returns the pixels of the picture that the filter of the
// element draws, their red, green, blue and alpha, or fails when it draws none.
func testFilterPixels(t *testing.T, svg string) func(x, y float64) [4]int {
	t.Helper()
	parts := testFilterParts(t, svg)
	if len(parts) != 1 || parts[0].picture == nil {
		t.Fatalf("%.200s: parts %+v", svg, parts)
	}
	return func(x, y float64) [4]int {
		alpha, c := testAlphaAt(t, parts[0].picture, x, y)
		return [4]int{c[0], c[1], c[2], alpha}
	}
}

func testPixelIs(t *testing.T, name string, got, want [4]int) {
	t.Helper()
	for k := range got {
		if got[3] == 0 && want[3] == 0 {
			return
		}
		if got[k] < want[k]-3 || got[k] > want[k]+3 {
			t.Errorf("%s: %v, not %v", name, got, want)
			return
		}
	}
}

func TestSVGPixelsOfTheStepsOfAFilter(t *testing.T) {
	const rect = `<rect x="50" y="50" width="60" height="40" fill="#ff8000" filter="url(#f)"/>`
	for _, test := range []struct {
		steps string
		x, y  float64
		want  [4]int
	}{
		// A flood in its subregion, given in the units of the filter
		{`<feFlood flood-color="blue" x="60" y="60" width="10" height="10"/>`, 65, 65, [4]int{0, 0, 255, 255}},
		{`<feFlood flood-color="blue" x="60" y="60" width="10" height="10"/>`, 75, 65, [4]int{}},
		{`<feFlood flood-color="blue" x="60" y="60" width="0" height="10"/><feMerge><feMergeNode/>` +
			`<feMergeNode in="SourceGraphic"/></feMerge>`, 65, 65, [4]int{255, 128, 0, 255}},
		// The tile repeats what is in the subregion of its input
		{`<feFlood flood-color="blue" x="60" y="60" width="4" height="4"/><feOffset x="60" y="60" width="10" height="10"/>` +
			`<feTile/>`, 82, 82, [4]int{0, 0, 255, 255}},
		{`<feFlood flood-color="blue" x="60" y="60" width="4" height="4"/><feOffset x="60" y="60" width="10" height="10"/>` +
			`<feTile/>`, 87, 87, [4]int{}},
		// The luminance of the color becomes the alpha
		{`<feColorMatrix type="luminanceToAlpha"/>`, 80, 70, [4]int{0, 0, 0, 146}},
		{`<feComponentTransfer><feFuncA type="table" tableValues="1 0.5"/></feComponentTransfer>`, 80, 70,
			[4]int{255, 128, 0, 128}},
		{`<feComponentTransfer><feFuncA type="table" tableValues="1 0.5"/></feComponentTransfer>`, 47, 70,
			[4]int{0, 0, 0, 255}},
		// The light of a flat surface is that of its angle
		{`<feDiffuseLighting lighting-color="white"><feDistantLight elevation="30"/></feDiffuseLighting>`, 80, 70,
			[4]int{128, 128, 128, 255}},
		{`<feSpecularLighting lighting-color="lime"><feDistantLight elevation="90"/></feSpecularLighting>`, 80, 70,
			[4]int{0, 255, 0, 255}},
		{`<feDiffuseLighting><feSpotLight x="80" y="70" z="50" pointsAtX="80" pointsAtY="70" limitingConeAngle="10"/>` +
			`</feDiffuseLighting>`, 80, 70, [4]int{255, 255, 255, 255}},
		{`<feDiffuseLighting><feSpotLight x="80" y="70" z="50" pointsAtX="80" pointsAtY="70" limitingConeAngle="10"/>` +
			`</feDiffuseLighting>`, 100, 70, [4]int{0, 0, 0, 255}},
		// The kernel moves the element by its one number
		{`<feConvolveMatrix order="3" kernelMatrix="0 0 0 0 0 1 0 0 0"/>`, 110.4, 70, [4]int{255, 128, 0, 255}},
		{`<feConvolveMatrix order="1" kernelMatrix="1" divisor="2" preserveAlpha="true"/>`, 80, 70, [4]int{128, 64, 0, 255}},
		// A displacement by a color that is the same everywhere is an offset
		{`<feFlood flood-color="red" result="a"/><feDisplacementMap in="SourceGraphic" in2="a" scale="20" ` +
			`xChannelSelector="R" yChannelSelector="A"/>`, 47, 47, [4]int{255, 128, 0, 255}},
		{`<feFlood flood-color="red" result="a"/><feDisplacementMap in="SourceGraphic" in2="a" scale="20" ` +
			`xChannelSelector="R" yChannelSelector="A"/>`, 105, 85, [4]int{}},
		{`<feFlood flood-color="blue" result="a"/><feComposite in="SourceGraphic" in2="a" operator="lighter"/>`,
			80, 70, [4]int{255, 128, 255, 255}},
	} {
		svg := `<filter id="f" color-interpolation-filters="sRGB">` + test.steps + `</filter>` + rect
		testPixelIs(t, test.steps, testFilterPixels(t, svg)(test.x, test.y), test.want)
	}
}

func TestSVGPixelsOfAFilterInLinearRGB(t *testing.T) {
	at := testFilterPixels(t, `<filter id="f"><feFlood flood-color="white" flood-opacity=".5"/><feBlend in2="SourceGraphic"/>`+
		`</filter><rect x="50" y="50" width="60" height="40" fill="black" filter="url(#f)"/>`)
	testPixelIs(t, "white over black", at(80, 70), [4]int{188, 188, 188, 255})
}

func TestSVGPixelsOfAnFeImage(t *testing.T) {
	const rect = `<rect x="50" y="50" width="60" height="40" filter="url(#f)"/>`
	at := testFilterPixels(t, `<defs><circle id="c" cx="10" cy="10" r="5" fill="red"/></defs><filter id="f">`+
		`<feImage href="#c" x="60" y="60"/></filter>`+rect)
	testPixelIs(t, "element", at(70, 70), [4]int{255, 0, 0, 255})
	testPixelIs(t, "beside", at(63, 63), [4]int{})
	// One that names the element that has the filter does not end in a circle
	testFilterPDF(t, `<filter id="f"><feImage href="#r"/></filter><g id="r">`+rect+`</g>`, compliance.PDF_1_7)
}

func TestSVGPixelsOfTurbulence(t *testing.T) {
	noise := func(attributes string) func(x, y float64) [4]int {
		return testFilterPixels(t, `<filter id="f" x="0" y="0" width="1" height="1" color-interpolation-filters="sRGB">`+
			`<feTurbulence `+attributes+`/></filter><rect x="50" y="50" width="60" height="40" filter="url(#f)"/>`)
	}
	at, again := noise(`baseFrequency=".05" type="fractalNoise"`), noise(`baseFrequency=".05" type="fractalNoise"`)
	other := noise(`baseFrequency=".05" type="fractalNoise" seed="4"`)
	same := true
	for x := 52.0; x < 108.0; x += 7.0 {
		if at(x, 63) != again(x, 63) {
			t.Error("not the same noise each time")
		}
		same = same && at(x, 63) == other(x, 63)
	}
	if same {
		t.Error("the seed changes nothing")
	}
	// The points of the lattice are 0, which a fractalNoise takes to the middle
	testPixelIs(t, "lattice", at(60.0, 60.0), [4]int{128, 128, 128, 128})
}

func TestSVGTurbulenceIsStitched(t *testing.T) {
	if got := svgFittedFrequency(0.03, 100.0); got != 0.03 {
		t.Error(got)
	}
	if got := svgFittedFrequency(0.034, 100.0); math.Abs(got-0.03) > 1e-12 {
		t.Error(got)
	}
	if got := svgFittedFrequency(0.001, 100.0); math.Abs(got-0.01) > 1e-12 {
		t.Error(got)
	}
}

func TestSVGPixelsOfAPatternAndAPicture(t *testing.T) {
	at := testFilterPixels(t, `<pattern id="p" width="20" height="20" patternUnits="userSpaceOnUse"><rect width="10" height="20" `+
		`fill="red"/></pattern><filter id="f"><feConvolveMatrix order="1" kernelMatrix="1"/></filter>`+
		`<rect x="40" y="40" width="80" height="40" fill="url(#p)" filter="url(#f)"/>`)
	testPixelIs(t, "stripe", at(65, 60), [4]int{255, 0, 0, 255})
	testPixelIs(t, "between", at(75, 60), [4]int{})
}

func TestSVGFiltersInAList(t *testing.T) {
	const filters = `<filter id="a" x="0" y="0" width="1" height="1"><feFlood flood-color="red"/></filter>` +
		`<filter id="b" x="0" y="0" width=".5" height="1"><feOffset/></filter>`
	at := testFilterPixels(t, filters+`<rect x="50" y="50" width="60" height="40" filter="url(#a) url(#none) url(#b) opacity(.5)"/>`)
	testPixelIs(t, "in both", at(60, 70), [4]int{255, 0, 0, 128})
	testPixelIs(t, "in one", at(100, 70), [4]int{})
	// A function that is an error undoes all of them
	content, _ := testFilterPDF(t, `<rect x="50" y="50" width="60" height="40" fill="red" filter="opacity(.5) none(1)"/>`,
		compliance.PDF_1_7)
	if !strings.Contains(content, "1 0 0 rg\n") || strings.Contains(content, " gs\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGFilterThatDrawsNothingHidesTheElement(t *testing.T) {
	for _, filter := range []string{
		`<filter id="f"/>`, `<filter id="f" width="0"><feOffset/></filter>`,
		`<filter id="f"><feOffset/><feTurbulence numOctaves="0"/></filter>`, `<filter id="f"><feDiffuseLighting/></filter>`,
		`<filter id="f"><feConvolveMatrix order="3" kernelMatrix="1 1 1 1 1 1 1 1"/></filter>`,
	} {
		content, _ := testFilterPDF(t, filter+`<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>`,
			compliance.PDF_1_7)
		if strings.Contains(content, " rg\n") || strings.Contains(content, " Do\n") {
			t.Errorf("%s: %q", filter, content)
		}
	}
}

func TestSVGFilterFillsARegionWithNothingInIt(t *testing.T) {
	for _, element := range []string{
		`<g filter="url(#f)"/>`, `<rect x="5" y="5" width="9" height="9" fill="none" filter="url(#f)"/>`,
	} {
		at := testFilterPixels(t, `<filter id="f" filterUnits="userSpaceOnUse" x="20" y="20" width="30" height="30">`+
			`<feFlood flood-color="lime"/></filter>`+element)
		testPixelIs(t, element, at(30, 30), [4]int{0, 255, 0, 255})
	}
}

func TestSVGFilterInPDFA1DrawsWhatIsSharp(t *testing.T) {
	const rect = `<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>`
	for filter, want := range map[string]string{
		`<filter id="f"><feOffset dx="10"/></filter>`:                     "1 0 0 rg\n",
		`<filter id="f"><feOffset dx="10" in="SourceAlpha"/></filter>`:    "0 0 0 rg\n",
		`<filter id="f"><feGaussianBlur stdDeviation="3"/></filter>`:      "1 0 0 rg\n",
		`<filter id="f"><feTurbulence baseFrequency=".1"/></filter>`:      "1 0 0 rg\n",
		`<filter id="f"><feDropShadow stdDeviation="3" dx="9"/></filter>`: "1 0 0 rg\n",
	} {
		content, _ := testFilterPDF(t, filter+rect, compliance.PDF_A_1B)
		if !strings.Contains(content, want) && !strings.Contains(content, strings.Replace(want, "0 0 0", "0.0 0.0 0.0", 1)) ||
			strings.Contains(content, " Do\n") {
			t.Errorf("%s: %q", filter, content)
		}
	}
}

func TestSVGPixelsOfWhatAFilterDraws(t *testing.T) {
	const srgb = ` color-interpolation-filters="sRGB"`
	// Steps that change nothing, and are drawn as pixels
	const same = `<feConvolveMatrix kernelMatrix="0 0 0 0 1 0 0 0 0"/>`
	const pixels = `<filter id="f"` + srgb + `>` + same + `</filter>`
	type at struct {
		x, y float64
		want [4]int
	}
	red, green, blue, lime := [4]int{255, 0, 0, 255}, [4]int{0, 128, 0, 255}, [4]int{0, 0, 255, 255}, [4]int{0, 255, 0, 255}
	none := [4]int{}
	for name, test := range map[string]struct {
		svg    string
		pixels []at
	}{
		"a blend mode": {pixels + `<g filter="url(#f)"><rect x="50" y="50" width="60" height="40" fill="red"/>` +
			`<rect x="50" y="50" width="30" height="40" fill="blue" style="mix-blend-mode:screen"/></g>`,
			[]at{{60, 70, [4]int{255, 0, 255, 255}}, {100, 70, red}}},
		"an uneven pen": {pixels + `<g filter="url(#f)"><path transform="scale(4 1)" d="M10 80H30V20" fill="none" stroke="red" ` +
			`stroke-width="4"/></g>`, []at{{113, 60, red}, {127, 60, red}, {60, 81, red}, {60, 84, none}}},
		"two stops at the start": {pixels + `<linearGradient id="g" x1=".5"><stop stop-color="blue"/><stop stop-color="red"/>` +
			`<stop offset="1" stop-color="red"/></linearGradient><rect x="50" y="50" width="60" height="40" fill="url(#g)" ` +
			`filter="url(#f)"/>`, []at{{60, 70, blue}, {100, 70, red}}},
		"a dash of no length": {pixels + `<path d="M60 70H140V71" fill="none" stroke="red" stroke-width="10" stroke-linecap="round" ` +
			`stroke-dasharray="0 20" filter="url(#f)"/>`, []at{{60, 70, red}, {70, 70, none}, {80, 70, red}}},
		"a large cell of a pattern": {pixels + `<pattern id="p" width="9000" height="9000" patternUnits="userSpaceOnUse">` +
			`<rect x="60" y="60" width="1" height="20" fill="red"/></pattern><rect x="50" y="50" width="60" height="40" ` +
			`fill="url(#p)" filter="url(#f)"/>`, []at{{60.5, 70, red}, {61.5, 70, none}, {59.5, 70, none}}},
		"more than 16 inputs": {`<filter id="f"` + srgb + `><feFlood flood-color="lime" result="g"/><feMerge>` +
			strings.Repeat(`<feMergeNode in="SourceGraphic"/>`, 18) + `<feMergeNode in="g"/></feMerge></filter>` +
			`<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>`, []at{{70, 70, lime}}},
		"BackgroundImage after a step": {`<filter id="f"` + srgb + `><feFlood flood-color="lime"/><feOffset dx="0" ` +
			`in="BackgroundImage"/>` + same + `</filter><rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>`,
			[]at{{70, 70, lime}}},
		"the box of a step without a width": {`<filter id="f"` + srgb + `><feFlood x="60" y="60" width="20" height="10" ` +
			`flood-color="lime"/><feOffset dx="0" x="65"/></filter><rect x="50" y="50" width="60" height="40" filter="url(#f)"/>`,
			[]at{{70, 65, lime}, {62, 65, none}, {70, 75, none}}},
		"an SVG file": {`<filter id="f" primitiveUnits="userSpaceOnUse" x="0" y="0" width="1" height="1"` + srgb + `><feImage ` +
			`preserveAspectRatio="none" href="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='10' height='10'%3E` +
			`%3Crect width='5' height='10' fill='lime'/%3E%3C/svg%3E"/></filter>` +
			`<rect x="50" y="50" width="60" height="40" filter="url(#f)"/>`, []at{{60, 70, lime}, {100, 70, none}}},
		"a filter in a filter that draws outside its shapes": {pixels + `<filter id="i" x="-1" y="-1" width="3" height="3"` + srgb +
			`><feOffset dx="50"/></filter><g filter="url(#f)"><g filter="url(#f)"><rect x="50" y="50" width="40" height="40" ` +
			`fill="red" filter="url(#i)"/></g></g>`, nil},
		"the parts of a region outside it": {`<filter id="f" filterUnits="userSpaceOnUse" x="70" y="60" width="40" height="20"` +
			srgb + `><feGaussianBlur stdDeviation="4"/>` + same + `</filter><rect x="40" y="30" width="100" height="80" fill="green" ` +
			`filter="url(#f)"/>`, []at{{71, 61, green}, {109, 79, green}}},
		"a filter in a turned group": {`<filter id="f" x="-3" y="-3" width="7" height="7"` + srgb + `>` + same +
			`</filter><filter id="i" x="-1" y="-1" width="3" height="3"` + srgb + `><feMorphology ` +
			`operator="dilate" radius="20 0"/></filter><g filter="url(#f)"><rect x="90" y="-100" width="20" height="20" fill="red" ` +
			`transform="rotate(90)" filter="url(#i)"/></g>`, []at{{90, 75, red}, {90, 125, red}, {75, 100, none}}},
		"no units of a filter in a list": {`<filter id="f" x="0" y="0" width="1" height="1" primitiveUnits="objectBoundingBox"` +
			srgb + `><feFlood flood-color="lime" x="0" y="0" width=".5" height="1"/></filter><rect x="50" y="50" width="60" ` +
			`height="40" filter="url(#f)"/>`, []at{{60, 70, lime}, {100, 70, none}}},
	} {
		if test.pixels == nil {
			testFilterParts(t, test.svg)
			continue
		}
		pixel := testFilterPixels(t, test.svg)
		for _, p := range test.pixels {
			testPixelIs(t, name, pixel(p.x, p.y), p.want)
		}
	}
}

func TestSVGDashesTooShortToBeSeenAreALineInEachSubpath(t *testing.T) {
	raster := &svgRaster{width: 100, height: 100, scale: 1.0, matrix: [6]float64{1.0, 0.0, 0.0, 1.0, 0.0, 0.0}}
	pen := &svgPen{width: 1.0, dashes: []float64{0.1, 0.1}}
	for i := range 5 {
		line := svgFlattened{points: [][2]float64{{0.0, 5.0}, {50.0, 5.0}}, corner: []bool{true, true}}
		if dashes := raster.dashed(pen, line); len(dashes) != 1 {
			t.Errorf("subpath %d: %d dashes", i, len(dashes))
		}
	}
}

func TestSVGPixelsOfLayersAreMixedAsOne(t *testing.T) {
	for name, svg := range map[string]string{
		"blurred layers": `<filter id="f" color-interpolation-filters="sRGB"><feMerge><feMergeNode in="SourceGraphic"/><feMergeNode ` +
			`in="SourceGraphic"/></feMerge><feGaussianBlur stdDeviation="5"/></filter><rect x="50" y="50" width="60" height="40" ` +
			`filter="url(#f)"/>`,
		"a see-through element over its shadow": `<filter id="f"><feDropShadow stdDeviation="0"/></filter>` +
			`<rect x="50" y="50" width="60" height="40" fill-opacity=".5" filter="url(#f)"/>`,
	} {
		if parts := testFilterParts(t, svg); len(parts) != 1 || parts[0].picture == nil {
			t.Errorf("%s: %+v", name, parts)
		}
	}
	parts := testFilterParts(t, `<filter id="f"><feDropShadow stdDeviation="0"/></filter>`+
		`<rect x="50" y="50" width="60" height="40" filter="url(#f)"/>`)
	if len(parts) != 2 || parts[0].picture != nil {
		t.Errorf("an opaque one: %+v", parts)
	}
}

func TestSVGPixelsOfFiltersThatAreTooMuch(t *testing.T) {
	const same = `<feConvolveMatrix kernelMatrix="0 0 0 0 1 0 0 0 0"/>`
	clips, open := "", ""
	for i := range 15 {
		clips += fmt.Sprintf(`<clipPath id="c%d"><path d="M0 0h200v%dH0z"/></clipPath>`, i, 140+i)
		open += fmt.Sprintf(`<g clip-path="url(#c%d)">`, i)
	}
	for name, svg := range map[string]string{
		"clip paths": `<filter id="o">` + same + `</filter><filter id="i">` + same + `</filter>` + clips + `<g filter="url(#o)">` + open +
			strings.Repeat(`<rect width="200" height="150" filter="url(#i)"/>`, 60) + strings.Repeat(`</g>`, 16),
		"gammas": `<filter id="f">` + strings.Repeat(`<feComponentTransfer><feFuncR type="gamma" exponent="2.1"/>`+
			`</feComponentTransfer>`, 60) + `</filter>` + strings.Repeat(`<rect width="9" height="9" filter="url(#f)"/>`, 100),
		"numbers that are none": `<filter id="f"><feConvolveMatrix kernelMatrix="1 1 1 1 1 1 1 1 1" divisor="1e-310"/></filter>` +
			`<filter id="g"><feSpecularLighting specularExponent="-1e6"><feDistantLight/></feSpecularLighting></filter>` +
			`<filter id="h"><feTurbulence baseFrequency="1e6" numOctaves="9"/></filter><rect width="9" height="9" ` +
			`filter="url(#f)"/><rect width="9" height="9" filter="url(#g)"/><rect width="9" height="9" filter="url(#h)"/>`,
	} {
		image := testNewSVG(t, `<svg width="200" height="150">`+svg+`</svg>`)
		pdf := NewPDF(bufio.NewWriter(io.Discard))
		start := time.Now()
		image.DrawOn(NewPage(pdf, letter.Portrait()))
		if err := pdf.Complete(); err != nil && !strings.Contains(err.Error(), "too many to draw") {
			t.Errorf("%s: %v", name, err)
		}
		if took := time.Since(start); took > fuzzRaceTime*10*time.Second {
			t.Errorf("%s took %v", name, took)
		}
	}
}
