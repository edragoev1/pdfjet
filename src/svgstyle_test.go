// svgstyle_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/edragoev1/pdfjet/v9/src/compliance"
)

// The rules of the style sheets of the SVG images, and the opacity of groups.

// testStyledFill returns the fill of the rect of class b and id i, in a g of
// class a, in an svg, after the style.
func testStyledFill(t *testing.T, style string) string {
	t.Helper()
	content := testDrawSVG(t, `<svg width="10" height="10"><style>`+style+`</style><g class="a"><g>`+
		`<rect id="i" class="b c" width="5" height="5" fill="blue"/></g></g></svg>`)
	fill, _, _ := strings.Cut(content, " rg\n")
	return fill
}

func TestSVGStyleSelectorsOfNamesIdsAndClasses(t *testing.T) {
	for _, selector := range []string{"rect", "*", "#i", ".b", "rect.b", "rect#i.c.b", "*.c", "g rect", ".a .b",
		".a>g>.b", ".a > g > rect", "svg g>rect", "svg > .a rect", "g > g rect", "g g .b", "\n svg\t#i ",
		"circle, .b", ":is(.x, .y), rect", "/* a */rect", ".a > * > .b", ":root rect", "svg:root g > .b", "[id]",
		"rect[id=i][width='5'].b", `[class~="c"]`, "[class^=b]", "[class$=c]", "[class*=c]", "[id|=i]"} {
		if fill := testStyledFill(t, selector+"{fill:red}"); fill != "1 0 0" {
			t.Errorf("%q fills %q", selector, fill)
		}
	}
	for _, selector := range []string{"circle", ".a", "#b", ".a > .b", "svg > rect", "g > g > g > rect", "rect g",
		".b.a", "rect#x", "Rect", "", ">", "g >", "> rect", "g > > rect", "rect:hover", "rect::before", "[x]",
		"rect:root", ":root", "[id=j]", "[id", "[]", "[=i]", "[class=b]", "[class~='']", "[id='i]", "[id^='']",
		"g + rect", "g ~ rect", ".", "#", ":is(.a, .b, .c)", "rect.", "..b", "rect*", "svg > svg g rect"} {
		if fill := testStyledFill(t, selector+"{fill:red}"); fill != "0 0 1" {
			t.Errorf("%q fills %q", selector, fill)
		}
	}
}

func TestSVGStyleTheMostSpecificRuleWins(t *testing.T) {
	red := "{fill:red}"
	lime := "{fill:lime}"
	for _, pair := range [][2]string{{"#i", ".b.c"}, {".b", "svg g g rect"}, {".b", "rect"}, {"rect.b", ".b"},
		{".a .b", ".b"}, {"g rect", "rect"}, {"rect", "*"}, {"#i.b", "#i"}} {
		for _, style := range []string{pair[0] + red + pair[1] + lime, pair[1] + lime + pair[0] + red} {
			if fill := testStyledFill(t, style); fill != "1 0 0" {
				t.Errorf("%q fills %q", style, fill)
			}
		}
	}
	// The last of two as specific as each other
	if fill := testStyledFill(t, ".c"+lime+".b"+red); fill != "1 0 0" {
		t.Errorf("fills %q", fill)
	}
}

func TestSVGStyleAtRulesAreLeftOut(t *testing.T) {
	for _, style := range []string{
		"@media (prefers-color-scheme: dark) { .b{fill:lime} rect{fill:lime} #i{fill:lime} } rect{fill:red}",
		"@import url(a.css); rect{fill:red}",
		"@charset 'utf-8';@namespace svg url(x);rect{fill:red}",
		"@font-face { font-family: a; src: url(b) } rect{fill:red}",
		"rect{fill:red} @media print { rect{fill:lime}",
		"rect{fill:red",
	} {
		if fill := testStyledFill(t, style); fill != "1 0 0" {
			t.Errorf("%q fills %q", style, fill)
		}
	}
}

func TestSVGStyleARuleIsForTheElementsBeforeItAndForStops(t *testing.T) {
	content := testDrawSVG(t,
		`<svg width="10" height="10"><rect width="5" height="5"/><style>rect{fill:red}</style></svg>`)
	if !strings.HasPrefix(content, "1 0 0 rg\n") {
		t.Errorf("content %q", content)
	}
	_, pdf := testGradientPDF(t,
		`<svg width="10" height="10"><style>.x{stop-color:red} #g > .y{stop-color:lime}</style>`+
			`<linearGradient id="g"><stop class="x"/><stop offset="1" class="y" stop-color="blue"/></linearGradient>`+
			`<rect width="5" height="5" fill="url(#g)"/></svg>`, compliance.PDF_1_7)
	if !strings.Contains(pdf, "/C0 [ 1 0 0 ] /C1 [ 0 1 0 ]") {
		t.Error("the rules are not for the stops")
	}
	// An element drawn again is in no element of the file: neither in those around it nor in
	// those around the use, as in a browser
	content = testDrawSVG(t, `<svg width="10" height="10"><style>.u rect{fill:red} .d rect{stroke:blue}</style>`+
		`<g class="d"><rect id="r" width="5" height="5"/></g><g class="u"><use href="#r"/></g></svg>`)
	if strings.Contains(content, "1 0 0 rg") || strings.Count(content, "h\nB\n") != 1 {
		t.Errorf("content %q", content)
	}
}

func TestSVGStyleAValueOfMoreThan4096BytesIsLeftOut(t *testing.T) {
	for _, test := range []struct{ id, fill, attribute string }{
		{strings.Repeat("x", 4086), "1 0 0", "1 0 0"},
		{strings.Repeat("x", 4087), "0 0 1", "0 0 0"},
		{strings.Repeat("é", 2043), "1 0 0", "1 0 0"},
		{strings.Repeat("é", 2043) + "x", "0 0 1", "0 0 0"},
	} {
		value := "url(#" + test.id + ") red"
		if fill := testStyledFill(t, "rect{fill:"+value+"}"); fill != test.fill {
			t.Errorf("%d bytes in a rule: %q", len(value), fill)
		}
		for _, attribute := range []string{`fill="` + value + `"`, `style="fill:` + value + `"`} {
			content := testDrawSVG(t, `<svg width="10" height="10"><rect width="5" height="5" `+attribute+`/></svg>`)
			if fill, _, _ := strings.Cut(content, " rg\n"); fill != test.attribute {
				t.Errorf("%d bytes in %.5s: %q", len(value), attribute, fill)
			}
		}
	}
}

func TestSVGStyleLongValuesAreReadInLittleTime(t *testing.T) {
	start := time.Now()
	for _, declaration := range []string{"fill:" + strings.Repeat("a() ", 250000),
		"stroke-dasharray:" + strings.Repeat("1 ", 500000), "font:" + strings.Repeat("1 ", 500000)} {
		testNewSVG(t, `<svg><style>rect{`+declaration+`}</style>`+strings.Repeat("<rect/>", 20000)+`</svg>`)
	}
	// Many that are not too long count as more declarations
	svg := `<svg><style>` + strings.Repeat("rect{fill:"+strings.Repeat("a() ", 1000)+"}", 40) + `</style>` +
		strings.Repeat("<rect/>", 20000) + `</svg>`
	if _, err := NewSVGImage(strings.NewReader(svg)); err == nil ||
		!strings.Contains(err.Error(), "applies more than 5000000 declarations") {
		t.Errorf("%v", err)
	}
	if time.Since(start) > fuzzRaceTime*10*time.Second {
		t.Errorf("it took %v", time.Since(start))
	}
}

func TestSVGStyleTheComparisonsAreLimited(t *testing.T) {
	start := time.Now()
	svg := `<svg><style>` + strings.Repeat("g g g g g g g g g g rect,", 3000) + `x{fill:red}</style>` +
		strings.Repeat("<g>", 40) + strings.Repeat("<rect/>", 3000) + strings.Repeat("</g>", 40) + `</svg>`
	_, err := NewSVGImage(strings.NewReader(svg))
	if err == nil || !strings.Contains(err.Error(), "compared with its elements more than 50000000 times") {
		t.Errorf("%v", err)
	}
	if time.Since(start) > fuzzRaceTime*10*time.Second {
		t.Errorf("it took %v", time.Since(start))
	}
}

const testOverlap = `<rect width="50" height="50"/><rect x="25" width="50" height="50" fill="red"/>`

func TestSVGOpacityOfAGroupFadesItAsOne(t *testing.T) {
	content, pdf := testMaskPDF(t, `<g opacity="0.5">`+testOverlap+`</g>`, compliance.PDF_1_7)
	forms := testMaskForms(pdf)
	if len(forms) != 1 || strings.Contains(forms[0], " gs\n") || !strings.Contains(forms[0], "1 0 0 rg\n") {
		t.Fatalf("forms %q", forms)
	}
	if strings.Count(content, " gs\n") != 1 || strings.Count(content, " Do\n") != 1 ||
		strings.Contains(content, " rg\n") ||
		strings.Contains(pdf, "/SMask") || !strings.Contains(pdf, "/ca 0.5") {
		t.Errorf("content %q", content)
	}
}

func TestSVGOpacityOfOneShapeIsItsOwn(t *testing.T) {
	content, pdf := testMaskPDF(t, `<g opacity="0.5"><g opacity="0.5"><rect width="50" height="50" stroke="red"/>`+
		`<path d="M0 0" fill="none"/></g></g>`, compliance.PDF_1_7)
	if len(testMaskForms(pdf)) != 0 || !strings.Contains(pdf, "/ca 0.25") || strings.Count(content, " gs\n") != 1 {
		t.Errorf("content %q", content)
	}
}

func TestSVGOpacityAndMaskAreOneGroup(t *testing.T) {
	content, pdf := testMaskPDF(t, `<mask id="m"><rect width="60" height="60" fill="white"/></mask>`+
		`<g opacity="0.5"><g mask="url(#m)" opacity="0.5">`+testOverlap+`</g></g>`, compliance.PDF_1_7)
	if len(testMaskForms(pdf)) != 2 || strings.Count(content, " gs\n") != 2 || !strings.Contains(pdf, "/ca 0.25") {
		t.Errorf("content %q", content)
	}
}

func TestSVGOpacityOfGroupsInGroupsAndOfNone(t *testing.T) {
	_, pdf := testMaskPDF(t, `<g opacity="0.5"><g opacity="0.8">`+testOverlap+`</g><circle r="9"/></g>`,
		compliance.PDF_1_7)
	forms := testMaskForms(pdf)
	if len(forms) != 2 || strings.Count(forms[1], " Do\n") != 1 || strings.Count(forms[1], " gs\n") != 1 {
		t.Errorf("forms %q", forms)
	}
	for _, opacity := range []string{"0", "0%"} {
		content, _ := testMaskPDF(t, `<g opacity="`+opacity+`">`+testOverlap+`</g>`, compliance.PDF_1_7)
		if content != "" {
			t.Errorf("content %q", content)
		}
	}
}

func TestSVGOpacityFadesTheMarkersOfAPathWithIt(t *testing.T) {
	_, pdf := testMaskPDF(t, `<marker id="k"><rect width="3" height="3" fill="red"/></marker>`+
		`<path d="M10 10L50 50" stroke="blue" marker-end="url(#k)" opacity="0.5"/>`, compliance.PDF_1_7)
	forms := testMaskForms(pdf)
	if len(forms) != 1 || !strings.Contains(forms[0], "1 0 0 rg\n") || !strings.Contains(pdf, "/ca 0.5") {
		t.Errorf("forms %q", forms)
	}
}

func TestSVGOpacityOfAGroupIsNotDrawnInPDFA1(t *testing.T) {
	content, pdf := testMaskPDF(t, `<g opacity="0.5">`+testOverlap+`</g>`, compliance.PDF_A_1B)
	if len(testMaskForms(pdf)) != 0 || strings.Contains(content, " gs\n") || !strings.Contains(content, "1 0 0 rg\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGOpacityOfATextAndOfItsSpans(t *testing.T) {
	_, pdf := testMaskPDF(t, `<text y="20" opacity="0.5">a<tspan opacity="0.5">b</tspan></text>`,
		compliance.PDF_A_3A_UA_1)
	if !strings.Contains(pdf, "/ca 0.5") || !strings.Contains(pdf, "/ca 0.25") || len(testMaskForms(pdf)) != 0 {
		t.Error("the opacities are not those of the text and of its span")
	}
}

func TestSVGOpacityOfAGroupInALanguageHasNoMask(t *testing.T) {
	// The mask it has not was an empty one, once the languages were chosen, and
	// hid the group
	_, pdf := testMaskPDF(t, `<g systemLanguage="en" opacity="0.5">`+testOverlap+`</g>`, compliance.PDF_1_7)
	if len(testMaskForms(pdf)) != 1 || strings.Contains(pdf, "/SMask") {
		t.Errorf("%d forms", len(testMaskForms(pdf)))
	}
}

func TestSVGStyleASelectorIsReadUpToThePartThatIsForNoElement(t *testing.T) {
	// The parts after it were gone through for each element, and not counted
	svg := `<svg><style>.x ` + strings.Repeat("g ", 50000) + `rect{fill:red}</style>` +
		strings.Repeat("<rect/>", 5000) + `</svg>`
	start := time.Now()
	if _, err := NewSVGImage(strings.NewReader(svg)); err != nil {
		t.Fatal(err)
	}
	if time.Since(start) > fuzzRaceTime*2*time.Second {
		t.Errorf("it took %v", time.Since(start))
	}
}

func TestSVGStyleTheVariablesOfCSSAreRead(t *testing.T) {
	for style, want := range map[string]string{
		":root{--a:red}.b{fill:var(--a)}":                                               "1 0 0",
		"svg{--a:lime}.a{--a:red}g{--a:blue}g>g{--b:0}.a>g{--a:red}.b{fill:var( --a )}": "1 0 0", // The class wins, and is inherited
		".b{fill:var(--A, red);--a:lime}":                                               "1 0 0", // In the case they are written
		".b{fill:rgb(var(--a),0,0);--a:var(--b);--b:255}":                               "1 0 0",
		".b{fill:var(--x, rgb(255, 0, 0))}":                                             "1 0 0",
		".b{fill:red}.c{fill:var(--x)}":                                                 "0 0 0", // Of none: as if not given
		".b{fill:var(--a)}.a{--a:var(--b);--b:red}.b{--b:lime}":                         "1 0 0", // Where it is declared
		".b{fill:red}#i{fill:var(--a);--a:var(--b);--b:var(--a)}":                       "0 0 0", // Of each other
		".b{fill:red!important}#i{fill:lime}":                                           "1 0 0",
		".b{FILL:Red ! IMPORTANT}":                                                      "1 0 0",
	} {
		if fill := testStyledFill(t, style); fill != want {
			t.Errorf("%q fills %q", style, fill)
		}
	}
	// Variables that name each other many times do not take long
	style := ".b{--a0:x"
	for i := 1; i < 12; i++ {
		style += fmt.Sprintf(";--a%d:%s", i, strings.Repeat(fmt.Sprintf("var(--a%d,)", i-1), 300))
	}
	start := time.Now()
	if _, err := NewSVGImage(strings.NewReader("<svg><style>" + style + ";fill:var(--a11)}</style>" +
		`<rect class="b"/></svg>`)); err == nil {
		t.Error("the variables were read")
	}
	if time.Since(start) > fuzzRaceTime*2*time.Second {
		t.Errorf("took %v", time.Since(start))
	}
}

func TestSVGColorsOfStopsAndFloodsMayBeTheCurrentColorOrAVariable(t *testing.T) {
	for _, stop := range []string{`stop-color="currentColor"`, `style="stop-color:var(--a)"`,
		`style="color:red;stop-color:currentcolor"`} {
		content := testDrawSVG(t, `<svg width="10" height="10" color="red" style="--a:red"><g><linearGradient id="g">`+
			`<stop `+stop+`/></linearGradient></g><rect width="5" height="5" fill="url(#g)"/></svg>`)
		if !strings.HasPrefix(content, "1 0 0 rg\n") {
			t.Errorf("%s draws %q", stop, content)
		}
	}
}

func TestSVGLengthsHaveUnitsAndPercentages(t *testing.T) {
	for shape, same := range map[string]string{
		`<rect x="10%" y="10%" width="50%" height="1in"/>`:                  `<rect x="20" y="10" width="100" height="96"/>`,
		`<g font-size="10"><rect x="1em" width="2ex" height="1rem"/></g>`:   `<rect x="10" width="10" height="16"/>`,
		`<circle cx="3pc" cy="9pt" r="25.4mm"/>`:                            `<circle cx="48" cy="12" r="96"/>`,
		`<ellipse cx="9" cy="9" rx="5"/>`:                                   `<circle cx="9" cy="9" r="5"/>`,
		`<ellipse cx="9" cy="9" rx="-1" ry="5"/>`:                           `<circle cx="9" cy="9" r="5"/>`,
		`<path d="M0 0H9" stroke="red" style="stroke-width:3pt"/>`:          `<path d="M0 0H9" stroke="red" stroke-width="4"/>`,
		`<rect width="9" height="9" style="transform:translate(5px,10%)"/>`: `<rect x="5" y="10" width="9" height="9"/>`,
		`<rect width="9" height="9" transform="rotate(90)" transform-origin="4.5 4.5"/>`: `<rect width="9" height="9" ` +
			`transform="rotate(90 4.5 4.5)"/>`,
		`<rect width="9" height="9" style="transform:rotate(.25turn);transform-origin:right 50%"/>`: `<rect width="9" ` +
			`height="9" transform="rotate(90 200 50)"/>`,
		`<rect width="9" height="9"><rect width="99" height="9"/></rect>`: `<rect width="9" height="9"/>`,
	} {
		content := testDrawSVG(t, `<svg width="200" height="100">`+shape+`</svg>`)
		if want := testDrawSVG(t, `<svg width="200" height="100">`+same+`</svg>`); content != want || want == "" {
			t.Errorf("%s draws %q, not %q", shape, content, want)
		}
	}
}
