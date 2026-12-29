// svgblend_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/edragoev1/pdfjet/v9/src/blendmode"
	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// The blend modes of the SVG images.

// testBlendTree writes what is drawn: a shape is s, a text t, a picture i, and a
// group what is in it in parentheses, after ! when it is isolated, each after
// its blend mode.
func testBlendTree(paths []*svgPath) string {
	var tree strings.Builder
	for _, path := range paths {
		if path.blend != "" {
			tree.WriteString(string(path.blend) + ":")
		}
		switch {
		case path.group != nil:
			if path.isolated {
				tree.WriteString("!")
			}
			tree.WriteString("(" + testBlendTree(path.group) + ")")
		case path.text != nil:
			tree.WriteString("t")
		case path.picture != nil:
			tree.WriteString("i")
		default:
			tree.WriteString("s")
		}
	}
	return tree.String()
}

func TestSVGBlendAnElementIsBlendedUpToTheOneThatIsolatesIt(t *testing.T) {
	const under = `<rect width="50" height="50" fill="#e08020"/>`
	const blended = `<rect x="20" width="50" height="50" fill="#3080c0" style="mix-blend-mode:multiply"/>`
	const defs = `<clipPath id="c"><rect width="50" height="50"/></clipPath><mask id="m"><rect width="50" height="50" ` +
		`fill="#fff"/></mask><filter id="f"><feDropShadow/></filter><rect id="r" width="50" height="50" ` +
		`style="mix-blend-mode:multiply"/>`
	for _, test := range []struct{ svg, want string }{
		{under, "s"},
		{under + blended, "!(sMultiply:s)"},
		{under + `<g>` + blended + `</g>`, "!(sMultiply:s)"},
		{under + `<g transform="rotate(5)">` + blended + `</g>`, "!(sMultiply:s)"},
		{under + `<svg width="50" height="50">` + blended + `</svg>`, "!(sMultiply:s)"},
		{under + `<use href="#r"/>`, "!(sMultiply:s)"},
		{under + `<g opacity=".5">` + blended + `</g>`, "s!(Multiply:s)"},
		{under + `<g clip-path="url(#c)">` + blended + `</g>`, "s!(Multiply:s)"},
		{under + `<g clip-path="url(#none)">` + blended + `</g>`, "s!(Multiply:s)"},
		{under + `<g mask="url(#m)">` + blended + `</g>`, "s!(Multiply:s)"},
		{under + `<g filter="url(#f)">` + blended + `</g>`, "s!(Multiply:s)"},
		{under + `<g filter="url(#f)" mask="url(#m)" opacity=".5">` + blended + `</g>`, "s!(!(Multiply:s))"},
		{under + `<g style="isolation:isolate">` + blended + `</g>`, "s!(Multiply:s)"},
		{under + `<g isolation="isolate">` + blended + `</g>`, "!(sMultiply:s)"},
		{under + `<g style="isolation:isolate"><circle r="9"/></g>`, "ss"},
		{under + `<g style="mix-blend-mode:screen">` + blended + `</g>`, "!(sScreen:!(Multiply:s))"},
		{under + `<g style="mix-blend-mode:normal">` + blended + `</g>`, "!(sMultiply:s)"},
		{under + `<g style="isolation:isolate"><g opacity=".5" style="mix-blend-mode:screen">` + blended + `</g></g>`,
			"s!(Screen:!(Multiply:s))"},
		// Nothing drawn is not blended
		{under + `<g style="mix-blend-mode:multiply"/>`, "s"},
		{under + `<rect width="9" height="9" fill="none" style="mix-blend-mode:multiply"/>`, "s"},
		// A shape of a fill and a stroke, two shapes and a text are blended as one
		{under + `<rect width="9" height="9" stroke="red" style="mix-blend-mode:multiply"/>`, "!(sMultiply:!(s))"},
		{under + `<g style="mix-blend-mode:darken"><circle r="9"/><circle r="8"/></g>`, "!(sDarken:!(ss))"},
		{under + `<text y="9" style="mix-blend-mode:darken">a</text>`, "!(sDarken:!(t))"},
		{under + `<g opacity=".5" style="mix-blend-mode:darken"><circle r="9"/><circle r="8"/></g>`, "!(sDarken:(ss))"},
		{under + testPicture(`width="9" height="9" style="mix-blend-mode:hue"`), "!(sHue:i)"},
		// A property of CSS, no attribute, in any case, the last one that is one, and not inherited
		{under + `<circle r="9" mix-blend-mode="multiply"/>`, "ss"},
		{under + `<circle r="9" style="mix-blend-mode:MULTIPLY"/>`, "!(sMultiply:s)"},
		{under + `<circle r="9" style="mix-blend-mode:multiply;mix-blend-mode:plus-lighter"/>`, "!(sMultiply:s)"},
		{under + `<circle r="9" style="mix-blend-mode:plus-lighter"/>`, "ss"},
		{`<style>.a{mix-blend-mode:color-dodge}</style>` + under + `<circle r="9" class="a"/>`, "!(sColorDodge:s)"},
		{under + `<g style="mix-blend-mode:screen"><circle r="9" style="mix-blend-mode:inherit"/></g>`,
			"!(sScreen:!(Screen:s))"},
	} {
		image := testNewSVG(t, `<svg width="100" height="100"><defs>`+defs+`</defs>`+test.svg+`</svg>`)
		if tree := testBlendTree(image.paths); tree != test.want {
			t.Errorf("%s\n%s, want %s", test.svg, tree, test.want)
		}
	}
}

func TestSVGBlendTheModesAreThoseOfThePDF(t *testing.T) {
	names := make([]string, 0)
	for name, mode := range svgBlendModes {
		if mode == "" {
			continue
		}
		names = append(names, strings.ReplaceAll(name, "-", ""))
		content, pdf := testMaskPDF(t, `<rect width="50" height="50" fill="red"/><circle r="30" style="mix-blend-mode:`+
			name+`"/>`, compliance.PDF_1_7)
		// The image is one isolated group, so nothing is blended with the page
		if strings.Contains(content, " gs\n") || strings.Count(pdf, "/BM /"+string(mode)+" ") != 1 ||
			strings.Count(pdf, "/Group << /S /Transparency /CS /DeviceRGB /I true >>") != 1 {
			t.Errorf("%s: %q %q", name, content, testMaskForms(pdf))
		}
		if !strings.EqualFold(strings.ReplaceAll(name, "-", ""), string(mode)) {
			t.Errorf("%s is %s", name, mode)
		}
	}
	slices.Sort(names)
	if len(slices.Compact(names)) != 15 {
		t.Errorf("%d modes", len(names))
	}
}

func TestSVGBlendAnImageWithoutBlendModesHasNoGroup(t *testing.T) {
	_, pdf := testMaskPDF(t, `<g style="isolation:isolate;mix-blend-mode:normal"><circle r="30"/></g>`, compliance.PDF_1_7)
	if strings.Contains(pdf, "/Group") || strings.Contains(pdf, "/BM") {
		t.Error(pdf)
	}
}

func TestSVGBlendWhatATileOrAMaskBlendsIsInAGroupOfItsOwn(t *testing.T) {
	const blended = `<rect width="9" height="9" fill="red"/><circle r="5" style="mix-blend-mode:screen"/>`
	image := testNewSVG(t, `<svg width="100" height="100"><pattern id="p" width="10" height="10" `+
		`patternUnits="userSpaceOnUse">`+blended+`</pattern><mask id="m">`+blended+`</mask>`+
		`<rect width="50" height="50" fill="url(#p)"/><rect width="50" height="50" mask="url(#m)"/></svg>`)
	if tree := testBlendTree(image.paths); tree != "s(s)" {
		t.Error(tree)
	}
	if tree := testBlendTree(image.paths[0].pattern.tile.paths); tree != "!(sScreen:s)" {
		t.Error(tree)
	}
	if tree := testBlendTree(image.paths[1].mask); tree != "!(sScreen:s)" {
		t.Error(tree)
	}
}

func TestSVGBlendAMarkerIsNotBlendedButWhatIsInItIs(t *testing.T) {
	for _, test := range [][2]string{
		{`<marker id="k" style="mix-blend-mode:screen"><circle r="5"/></marker>`, "ss"},
		{`<marker id="k"><circle r="5" style="mix-blend-mode:screen"/></marker>`, "!(sScreen:s)"},
	} {
		image := testNewSVG(t, `<svg width="100" height="100">`+test[0]+
			`<path d="M5 5L50 50" stroke="red" marker-end="url(#k)"/></svg>`)
		if tree := testBlendTree(image.paths); tree != test[1] {
			t.Errorf("%s: %s", test[0], tree)
		}
	}
}

func TestSVGBlendAStepOfAFilterBlendsItsLayers(t *testing.T) {
	const flood = `<feFlood flood-color="#e08020" result="a"/>`
	const shape = `<rect x="20" y="20" width="60" height="60" fill="#3080c0" filter="url(#f)"/>`
	for _, test := range []struct {
		steps string
		want  []blendmode.BlendMode
	}{
		{flood + `<feBlend in="SourceGraphic" in2="a" mode="multiply"/>`, []blendmode.BlendMode{"", "Multiply"}},
		{flood + `<feBlend in="SourceGraphic" in2="a"/>`, []blendmode.BlendMode{"", ""}},
		{flood + `<feBlend in="a" in2="SourceGraphic" mode="soft-light"/>`, []blendmode.BlendMode{"", "SoftLight"}},
		// Nothing is under it
		{`<feFlood flood-opacity="0" result="a"/><feBlend in="SourceGraphic" in2="a" mode="overlay"/>`,
			[]blendmode.BlendMode{""}},
		// In one color, whatever was blended
		{flood + `<feBlend in="SourceGraphic" in2="a" mode="multiply"/>` +
			`<feColorMatrix values="0 0 0 0 1 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0"/>`, []blendmode.BlendMode{"", ""}},
	} {
		modes := make([]blendmode.BlendMode, 0)
		for _, part := range testFilterParts(t, `<filter id="f" color-interpolation-filters="sRGB">`+test.steps+`</filter>`+shape) {
			modes = append(modes, part.blend)
		}
		if !slices.Equal(modes, test.want) {
			t.Errorf("%s: %q, want %q", test.steps, modes, test.want)
		}
	}
	// With what the filter draws, not with what is under the element
	_, pdf := testFilterPDF(t, `<filter id="f" color-interpolation-filters="sRGB">`+flood+`<feBlend in="SourceGraphic" in2="a" mode="multiply"/></filter>`+
		shape, compliance.PDF_1_7)
	if a, b := strings.Count(pdf, "/CS /DeviceRGB /I true >>"), strings.Count(pdf, "/BM /Multiply "); a != 1 || b != 1 {
		t.Errorf("%d groups, %d modes, %q", a, b, testMaskForms(pdf))
	}
}

func TestSVGBlendAShadowUnderABlendedElementIsNotCutByIt(t *testing.T) {
	// The shadow shows through the element that is multiplied with it
	parts := testFilterParts(t, `<filter id="f" color-interpolation-filters="sRGB"><feFlood flood-color="red" result="a"/><feComposite in="a" `+
		`in2="SourceAlpha" operator="out" result="b"/><feBlend in="SourceGraphic" in2="b" mode="multiply"/></filter>`+
		`<rect x="20" y="20" width="60" height="60" filter="url(#f)"/>`)
	if len(parts) != 2 || parts[0].cut != svgPlaneOut || parts[1].blend != blendmode.Multiply {
		t.Errorf("%+v", parts)
	}
}

func TestSVGBlendPDFA1HasNoBlendModes(t *testing.T) {
	_, pdf := testMaskPDF(t, `<rect width="50" height="50" fill="red"/><circle r="30" style="mix-blend-mode:screen"/>`+
		`<g style="mix-blend-mode:hue"><circle r="9"/><circle r="8"/></g>`, compliance.PDF_A_1A)
	if strings.Contains(pdf, "/BM") || strings.Contains(pdf, "/Transparency") {
		t.Error("PDF/A-1 with a blend mode")
	}
}

func TestSVGBlendDeepAndManyBlendModesAreReadInTime(t *testing.T) {
	start := time.Now()
	const g = `<g style="mix-blend-mode:multiply;isolation:isolate" opacity=".9">`
	for _, svg := range []string{
		testSVGNested(g, `</g>`, strings.Repeat(`<path d="M0 0L9 9 9 0" style="mix-blend-mode:screen"/>`, 20000), 40),
		`<svg width="10" height="10">` + strings.Repeat(g+`<path d="M0 0L9 9 9 0"/><path d="M0 0L9 9"/></g>`, 20000) +
			`</svg>`,
	} {
		doc := testNewDoc()
		testNewSVG(t, svg).DrawOn(NewPage(doc.pdf, letter.Portrait()))
		doc.complete()
	}
	if elapsed := time.Since(start); elapsed > 10*fuzzRaceTime*time.Second {
		t.Errorf("%v", elapsed)
	}
}
