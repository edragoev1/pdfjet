// svgimage_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"math"
	"os"
	"runtime"
	"sort"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/edragoev1/pdfjet/v9/src/capstyle"
	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/corefont"
	"github.com/edragoev1/pdfjet/v9/src/joinstyle"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

func testNewSVG(t *testing.T, svg string) *SVGImage {
	t.Helper()
	image, err := NewSVGImage(strings.NewReader(svg))
	if err != nil {
		t.Fatal(err)
	}
	return image
}

// testDrawSVG returns what the image draws, without the miter limit that is
// set around an image that strokes, which
// TestSVGImageTheMiterLimitOfAStrokeIsWritten checks.
func testDrawSVG(t *testing.T, svg string) string {
	t.Helper()
	content := testDrawSVGUncut(t, svg)
	if strings.HasPrefix(content, "q\n4 M\n") {
		return content[len("q\n4 M\n") : len(content)-len("Q\n")]
	}
	return content
}

// testDrawSVGUncut returns the content without the clip to the size of the image.
func testDrawSVGUncut(t *testing.T, svg string) string {
	t.Helper()
	content := testDrawSVGAsItIs(t, svg)
	start := strings.Index(content, "q\n0 792 m\n")
	if start != 0 && start != len("q\n4 M\n") {
		return content
	}
	end := strings.Index(content, "W\nn\n")
	if end < 0 || strings.Count(content[start:end], "\n") != 5 { // With h it is a viewport in the image
		return content
	}
	last := strings.LastIndex(content, "Q\n")
	if start != 0 {
		last = strings.LastIndex(content[:last], "Q\n")
	}
	return content[:start] + content[end+len("W\nn\n"):last] + content[last+2:]
}

func testDrawSVGAsItIs(t *testing.T, svg string) string {
	t.Helper()
	page := testNewPage()
	image := testNewSVG(t, svg)
	image.SetLocation(0, 0)
	testAssertXY(t, image.GetWidth(), image.GetHeight(), image.DrawOn(page))
	return testContent(page)
}

func TestSVGImageReadsTheSizeFromTheAttributes(t *testing.T) {
	image := testNewSVG(t, `<svg width="100" height="50"><path d="M10 10 L90 40"/></svg>`)
	if image.GetWidth() != 100 || image.GetHeight() != 50 {
		t.Errorf("size %v x %v", image.GetWidth(), image.GetHeight())
	}
}

func TestSVGImageScalingScalesTheSizeWithThePaths(t *testing.T) {
	image := testNewSVG(t, `<svg width="100" height="50"><path d="M10 10 L90 40"/></svg>`)
	image.ScaleBy(0.5)
	if image.GetWidth() != 50 || image.GetHeight() != 25 {
		t.Errorf("size %v x %v", image.GetWidth(), image.GetHeight())
	}
	page := testNewPage()
	image.SetLocation(0, 0)
	testAssertXY(t, 50, 25, image.DrawOn(page))
	if content := testContent(page); !strings.Contains(content, "5 787 m\n45 772 l\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageKeepsTheLastNumberOfAPathThatIsNotClosed(t *testing.T) {
	content := testDrawSVG(t, `<svg width="100" height="50"><path d="M10 10 L90 40"/></svg>`)
	if !strings.Contains(content, "10 782 m\n90 752 l\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageSingleQuotesAndLineBreaksBetweenAttributesParseLikeDoubleQuotes(t *testing.T) {
	doubleQuotes := testDrawSVG(t, `<svg width="100" height="50"><path d="M10 10 L90 40 L10 40 Z" fill="red"/></svg>`)
	singleQuotes := testDrawSVG(t,
		"<svg width='100' height='50'><path\n fill='red'\n d='M10 10 L90 40 L10 40 Z'/></svg>")
	if doubleQuotes != singleQuotes {
		t.Errorf("%q != %q", doubleQuotes, singleQuotes)
	}
	if !strings.HasPrefix(doubleQuotes, "1 0 0 rg\n") {
		t.Errorf("content %q", doubleQuotes)
	}
}

func TestSVGImageEllipticalArcsBecomeCubicCurves(t *testing.T) {
	content := testDrawSVG(t, `<svg width="100" height="50"><path d="M10 10 A 20 20 0 0 1 50 10"/></svg>`)
	// A half circle over the top, from (10, 10) to (50, 10) in svgParser coordinates.
	if !strings.Contains(content, "10 793.05 18.95 802 30 802 c\n41.05 802 50 793.05 50 782 c\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageAStrokeOnlyPathIsStroked(t *testing.T) {
	content := testDrawSVG(t,
		`<svg width="100" height="50"><path d="M10 10 L90 40 L10 40 Z" fill="none" stroke="red"/></svg>`)
	if !strings.Contains(content, "1 0 0 RG\n") || !strings.HasSuffix(content, "h\nS\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageAnOpenPathWithAStrokeIsStroked(t *testing.T) {
	content := testDrawSVG(t, `<svg width="100" height="50"><path d="M10 10 L90 40" fill="none" stroke="red"/></svg>`)
	if !strings.HasSuffix(content, "10 782 m\n90 752 l\nS\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageAClosedSubpathIsClosedAndThePathStrokedOnceAtTheEnd(t *testing.T) {
	content := testDrawSVG(t,
		`<svg width="100" height="50"><path d="M10 10 L90 40 Z M20 20 L30 30" fill="none" stroke="red"/></svg>`)
	if !strings.HasSuffix(content, "10 782 m\n90 752 l\nh\n20 772 m\n30 762 l\nS\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageFillNoneWithoutAStrokeDrawsNothing(t *testing.T) {
	for _, svg := range []string{
		`<svg width="100" height="50"><path d="M10 10 L90 40 L10 40 Z" fill="none"/></svg>`,
		`<svg width="100" height="50" fill="none"><path d="M10 10 L90 40 L10 40 Z"/></svg>`,
	} {
		if content := testDrawSVG(t, svg); content != "" {
			t.Errorf("content %q", content)
		}
	}
}

func TestSVGImageNoneOnThePathWinsOverTheColorsOfTheSvgElement(t *testing.T) {
	content := testDrawSVG(t, `<svg width="100" height="50" fill="red" stroke="green">`+
		`<path d="M10 10 L90 40 L10 40 Z" fill="none" stroke="blue"/>`+
		`<path d="M20 20 L80 30 L20 30 Z" stroke="none"/></svg>`)
	if !strings.Contains(content, "0 0 1 RG\n") || strings.Contains(content, "0 0.5 0 RG") {
		t.Errorf("stroke colors in %q", content)
	}
	// The second path takes the red fill of the svg element and has no stroke.
	if !strings.Contains(content, "1 0 0 rg\n") {
		t.Errorf("fill color in %q", content)
	}
	if strings.Count(content, "\nf\n") != 1 || strings.Count(content, "\nh\nS\n") != 1 {
		t.Errorf("paint operators in %q", content)
	}
}

func TestSVGImageAPathWithoutColorsIsFilledBlackAndOneOfAnUnknownURLIsNotFilled(t *testing.T) {
	unset := testDrawSVG(t, `<svg width="100" height="50"><path d="M10 10 L90 40 L10 40 Z"/></svg>`)
	if !strings.HasPrefix(unset, "0 0 0 rg\n") || !strings.HasSuffix(unset, "\nf\n") {
		t.Errorf("content %q", unset)
	}
	// A url of an element that is not there is none, as a browser draws it.
	unknown := testDrawSVG(t, `<svg width="100" height="50"><path d="M10 10 L90 40 L10 40 Z" fill="url(#g)"/></svg>`)
	if unknown != "" {
		t.Errorf("content %q", unknown)
	}
}

func TestSVGImageAGradientFillIsAShadingAndAGradientStrokeAForm(t *testing.T) {
	stops := `<stop offset="0" stop-color="#ff0000"/><stop offset="1" style="stop-color: blue"/>`
	content := testDrawSVG(t, `<svg width="100" height="50"><defs><linearGradient id="g">`+stops+
		`</linearGradient><radialGradient id="h" href="#g"/></defs>`+
		`<path d="M10 10 L90 40 L10 40 Z" fill="url(#g)"/><path d="M10 10 L90 40" fill="none" stroke="url('#h')"/></svg>`)
	// The fill: the shading inside the triangle, its bounding box the space of
	// the gradient. The stroke: a form, whose pattern is the second gradient.
	fill := "q\n10 782 m\n90 752 l\n10 752 l\nW\nn\n80 0 0 -30 10 782 cm\n/Sh1 sh\nQ\n"
	if !strings.HasPrefix(content, fill+"q\n/Fm") || !strings.HasSuffix(content, " Do\nQ\n") {
		t.Errorf("content %q", content)
	}
}

// The numbers of path data are written as SVG 1.1 section 8.3.9 gives them:
// a sign, digits, a point and an exponent, and a sign or a point starts the
// next number where no space or comma separates them.

func TestSVGImageReadsTheNumbersOfPathDataAsSVGWritesThem(t *testing.T) {
	// Every path draws the line from 10, 10 to 90, 40, written another way.
	for _, data := range []string{
		"M10 10 L90 40",
		"M10,10L90,40",
		"M 1e1 1e1 L 9e1 4e1",
		"M 1000e-2 1000e-2 L 9000e-2 4000e-2",
		"M 1000E-2 1000E-2 L 9000E-2 4000E-2",
		"M+10+10L+90+40",
		"M 10.0 10.0 L 90.0 40.0",
		"M 10 10 L 9e+1 4e+1",
		"M10 10\nL90 40", // Path data is often written over several lines
		"M10\t10\tL90\t40",
		"M10 10\r\nL90 40",
	} {
		svg := `<svg width="100" height="50"><path d="` + data + `"/></svg>`
		image, err := NewSVGImage(strings.NewReader(svg))
		if err != nil {
			t.Errorf("%q: %v", data, err)
			continue
		}
		page := testNewPage()
		image.SetLocation(0, 0)
		image.DrawOn(page)
		if content := testContent(page); !strings.Contains(content, "10 782 m\n90 752 l\n") {
			t.Errorf("%q draws %q", data, content)
		}
	}
}

func TestSVGImagePathDataThatStartsWithANumberDrawsNothing(t *testing.T) {
	// Path data starts with a moveto; the numbers before the first command
	// belong to no operation, and are left out rather than read as one.
	for _, data := range []string{"10 10 L90 40", ".5.5L90 40", "-10L90 40"} {
		image, err := NewSVGImage(strings.NewReader(
			`<svg width="100" height="50"><path d="` + data + `"/></svg>`))
		if err != nil {
			t.Errorf("%q: %v", data, err)
			continue
		}
		page := testNewPage()
		image.SetLocation(0, 0)
		image.DrawOn(page)
		if content := testContent(page); strings.Contains(content, " m\n") {
			t.Errorf("%q draws %q", data, content)
		}
	}
}

func TestSVGImageAPathWithoutDataDrawsNothing(t *testing.T) {
	// A path element without a d attribute is one the other ports threw on.
	content := testDrawSVG(t, `<svg width="100" height="50"><path/><path d="M10 10 L90 40"/></svg>`)
	if !strings.Contains(content, "10 782 m\n90 752 l\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImagePathDataThatDoesNotStartWithAMovetoDrawsNothing(t *testing.T) {
	// The first command of the path data needs a current point, which the
	// other ports left unset: they threw, or trapped in Swift. Path data
	// starts with a moveto, and SVG 1.1 section 8.3.2 draws data in error up
	// to where it is in error, which here is nothing; a PDF has no current
	// point to draw a line from either.
	for _, data := range []string{
		"L90 40", "H90", "V40", "Q10 10 90 40", "T90 40",
		"C1 1 2 2 90 40", "S1 1 90 40", "A5 5 0 0 1 90 40", "l90 40", "Z L90 40",
	} {
		content := testDrawSVG(t,
			`<svg width="100" height="50"><path d="`+data+`"/><path d="M1 1 L2 2" fill="none" stroke="red"/></svg>`)
		if content != "1 0 0 RG\n1 w\n1 791 m\n2 790 l\nS\n" {
			t.Errorf("%q draws %q", data, content)
		}
	}
}

func TestSVGImageTheFlagsOfAnArcAreOneCharacterAndNeedNoSeparator(t *testing.T) {
	// SVG 1.1 section 8.3.9 writes each flag of an elliptical arc as a single
	// character, so that nothing has to separate it from what follows. Every
	// path here draws the two half circles of the separated one.
	separated := testDrawSVG(t, `<svg width="100" height="50">`+
		`<path d="M10 10 A 20 20 0 0 1 50 10 A 20 20 0 1 0 90 10"/></svg>`)
	for _, data := range []string{
		"M10 10 A20 20 0 01 50 10 A20 20 0 10 90 10",
		"M10 10 A20 20 0 0150 10 A20 20 0 1090 10",
		"M10 10A20 20 0 0150,10A20 20 0 1090,10",
		"M10 10 a20 20 0 0140 0 a20 20 0 1040 0",
		"M10 10 A20,20,0,0,1,50,10 A20,20,0,1,0,90,10",
	} {
		content := testDrawSVG(t, `<svg width="100" height="50"><path d="`+data+`"/></svg>`)
		if content != separated {
			t.Errorf("%q draws %q, not %q", data, content, separated)
		}
	}
}

func TestSVGImageOnlyTheFlagsOfAnArcAreReadOneCharacterAtATime(t *testing.T) {
	// The radii, the rotation and the end point of an arc are numbers like any
	// other, and the digits of every other command are too.
	content := testDrawSVG(t, `<svg width="100" height="50">`+
		`<path d="M10 10 A10 10 0 0 1 10 40 L10 10 A10 10 0 0 0 10 40"/></svg>`)
	other := testDrawSVG(t, `<svg width="100" height="50">`+
		`<path d="M10 10 A10 10 0 01 10 40 L10 10 A10 10 0 00 10 40"/></svg>`)
	if content != other {
		t.Errorf("%q != %q", content, other)
	}
	if !strings.Contains(content, "10 782 m\n") || !strings.Contains(content, " c\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageArcRadiiTooSmallForTheEndPointsAreScaledToFitThem(t *testing.T) {
	// SVG 1.1 section F.6.6 scales up radii too small to reach the end points
	// until the ellipse just does: the arc is then half of it, whichever way
	// the large arc flag points, and the same as the arc of the fitting radii.
	fitted := testDrawSVG(t, `<svg width="200" height="200"><path d="M0 0 A50 50 0 0 1 100 0"/></svg>`)
	if strings.Count(fitted, " c\n") != 2 {
		t.Fatalf("half an ellipse is %q", fitted)
	}
	for _, data := range []string{
		"M0 0 A10 10 0 0 1 100 0",
		"M0 0 A1 1 0 0 1 100 0",
		"M0 0 A10 10 0 1 1 100 0",
	} {
		content := testDrawSVG(t, `<svg width="200" height="200"><path d="`+data+`"/></svg>`)
		if content != fitted {
			t.Errorf("%q draws %q, not %q", data, content, fitted)
		}
	}
}

func TestSVGImageAnArcOfWholeQuarterTurnsIsDrawnInThatManyCurves(t *testing.T) {
	// An arc is drawn in pieces of at most a quarter turn. One of exactly a
	// quarter, a half or a whole turn is not split once more for the last bit
	// of the sweep, which the four ports do not compute alike.
	for _, arc := range []struct {
		data   string
		curves int
	}{
		{"M0 0 A 120 120 120 0 0 120 120", 1}, // A quarter turn, of the fuzz corpus
		{"M10 10 A 20 20 0 0 1 50 10", 2},
		{"M0 0 A50 50 0 0 1 100 0", 2},
	} {
		content := testDrawSVG(t, `<svg width="200" height="200"><path d="`+arc.data+`"/></svg>`)
		if curves := strings.Count(content, " c\n"); curves != arc.curves {
			t.Errorf("%q is %d curves, not %d: %q", arc.data, curves, arc.curves, content)
		}
	}
}

func TestSVGImageASizeWithAUnitIsReadInPoints(t *testing.T) {
	// A number is in the user unit of the file, which PDFjet draws as a
	// point, and so is a number in px; the units of length are converted.
	for svg, want := range map[string][2]float32{
		`<svg width="48" height="24"/>`:       {48, 24},
		`<svg width="48px" height="24px"/>`:   {48, 24},
		`<svg width="48pt" height="24pt"/>`:   {48, 24},
		`<svg width="1in" height="2in"/>`:     {72, 144},
		`<svg width="1pc" height="2pc"/>`:     {12, 24},
		`<svg width="210mm" height="297mm"/>`: {595.2756, 841.8898},
		`<svg width="21cm" height="29.7cm"/>`: {595.2756, 841.8898},
		`<svg width=" 48 " height=" 24 "/>`:   {48, 24},
	} {
		image := testNewSVG(t, svg)
		testNear(t, svg+" width", want[0], image.GetWidth(), 0.001)
		testNear(t, svg+" height", want[1], image.GetHeight(), 0.001)
	}
}

func TestSVGImageReadsAViewBoxInLowerCase(t *testing.T) {
	// A file saved from a web page may write viewbox, which an HTML page's
	// parser reads as viewBox; viewBox wins when a file has both.
	for _, svg := range []string{
		`<svg width="50" height="25" viewbox="10 10 100 50"><path d="M20 20 L110 60"/></svg>`,
		`<svg width="50" height="25" viewBox="10 10 100 50" viewbox="0 0 200 100"><path d="M20 20 L110 60"/></svg>`,
	} {
		image := testNewSVG(t, svg)
		page := testNewPage()
		image.SetLocation(0, 0)
		image.DrawOn(page)
		if content := testContent(page); !strings.Contains(content, "5 787 m\n50 767 l\n") {
			t.Errorf("%s: content %q", svg, content)
		}
	}
}

func TestSVGImageASizeThatCannotBeReadIsTheSizeOfTheViewBox(t *testing.T) {
	// Scaling the paths by a width of zero would draw every one of them at
	// the origin, so a size in a unit PDFjet cannot read, a percentage among
	// them, and a size the file does not give, leave the drawing 1:1 with its
	// viewBox.
	for _, svg := range []string{
		`<svg viewBox="0 0 100 50"><path d="M10 10 L90 40"/></svg>`,
		`<svg width="100%" height="100%" viewBox="0 0 100 50"><path d="M10 10 L90 40"/></svg>`,
		`<svg width="10em" height="5em" viewBox="0 0 100 50"><path d="M10 10 L90 40"/></svg>`,
	} {
		image := testNewSVG(t, svg)
		if image.GetWidth() != 100 || image.GetHeight() != 50 {
			t.Errorf("%s: size %v x %v", svg, image.GetWidth(), image.GetHeight())
		}
		page := testNewPage()
		image.SetLocation(0, 0)
		image.DrawOn(page)
		if content := testContent(page); !strings.Contains(content, "10 782 m\n90 752 l\n") {
			t.Errorf("%s: content %q", svg, content)
		}
	}
}

func TestSVGImageAViewBoxThatIsNotFourNumbersOrHasNoSizeFails(t *testing.T) {
	for svg, want := range map[string]string{
		`<svg width="10" height="10" viewBox="0 0"/>`:          `Invalid SVG viewBox "0 0": four numbers are needed.`,
		`<svg width="10" height="10" viewBox="0 0 10 10 10"/>`: `Invalid SVG viewBox "0 0 10 10 10": four numbers are needed.`,
		`<svg width="10" height="10" viewBox="0 0 ten 10"/>`:   `Invalid SVG viewBox "0 0 ten 10": four numbers are needed.`,
		`<svg width="10" height="10" viewBox="0 0 0 10"/>`:     `Invalid SVG viewBox "0 0 0 10": its width and height have to be above zero.`,
		`<svg width="10" height="10" viewBox="0 0 10 0"/>`:     `Invalid SVG viewBox "0 0 10 0": its width and height have to be above zero.`,
	} {
		_, err := NewSVGImage(strings.NewReader(svg))
		if err == nil || err.Error() != want {
			t.Errorf("%s: %v", svg, err)
		}
	}
}

// What SVGImage draws of the SVG files of drawing programs: groups and what
// they give their paths, transforms, the basic shapes, style attributes and
// classes, fill rules, opacity, line caps and joins.

func TestSVGImageAGroupGivesItsPathsItsColorsAndWidthUnlessTheyHaveTheirOwn(t *testing.T) {
	content := testDrawSVG(t, `<svg width="100" height="100"><g fill="red" stroke="blue" stroke-width="2">`+
		`<path d="M10 10 H90 V90 Z"/><path d="M10 10 H50 V50 Z" fill="green" stroke-width="4"/></g></svg>`)
	want := "1 0 0 rg\n0 0 1 RG\n2 w\n10 782 m\n90 782 l\n90 702 l\nh\nB\n" +
		"0 0.5 0 rg\n4 w\n10 782 m\n50 782 l\n50 742 l\nh\nB\n"
	if content != want {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageAPathIsFilledBlackUnlessItsFillIsNoneAndStrokedOneUnitWide(t *testing.T) {
	// As SVG draws them: a stroke does not take the fill away, and a stroke
	// width of 0 draws no stroke, where a PDF would draw the thinnest line.
	content := testDrawSVG(t, `<svg width="100" height="50"><path d="M10 10 L90 40 L10 40 Z" stroke="red"/></svg>`)
	if !strings.HasPrefix(content, "0 0 0 rg\n") || !strings.Contains(content, "1 0 0 RG\n1 w\n") {
		t.Errorf("content %q", content)
	}
	content = testDrawSVG(t,
		`<svg width="100" height="50"><path d="M10 10 L90 40 L10 40 Z" stroke="red" stroke-width="0"/></svg>`)
	if strings.Contains(content, "RG") || !strings.HasSuffix(content, "\nf\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageTransformsOfGroupsAndPathsAreAppliedInTurn(t *testing.T) {
	// The path is scaled, then moved by the group; its stroke is scaled too.
	content := testDrawSVG(t, `<svg width="100" height="100"><g transform="translate(10 20)">`+
		`<path d="M0 0 L10 0" transform="scale(2)" stroke="red" fill="none"/></g></svg>`)
	if content != "1 0 0 RG\n2 w\n10 772 m\n30 772 l\nS\n" {
		t.Errorf("content %q", content)
	}
	for transform, want := range map[string]string{
		"rotate(90)":                  "0 792 m\n0 782 l\n",
		"rotate(90 10 10)":            "20 792 m\n20 782 l\n",
		"matrix(1 0 0 1 5 6)":         "5 786 m\n15 786 l\n",
		"translate(5,6)":              "5 786 m\n15 786 l\n",
		"translate(5)":                "5 792 m\n15 792 l\n",
		"scale(2 3)":                  "0 792 m\n20 792 l\n",
		"skewY(45)":                   "0 792 m\n10 782 l\n",
		"translate(10) scale(2)":      "10 792 m\n30 792 l\n",
		"scale(2) translate(10)":      "20 792 m\n40 792 l\n",
		"translate(10)\n,rotate(90)":  "10 792 m\n10 782 l\n",
		"translate(10) rotate":        "0 792 m\n10 792 l\n", // Cannot be read: none
		"translate(10) unknown(1 2)":  "0 792 m\n10 792 l\n",
		"translate(10) scale(1 2 3)":  "0 792 m\n10 792 l\n",
		"translate(1e1) scale(.5.5)":  "10 792 m\n15 792 l\n",
		"translate(-5-5) scale(+1+1)": "-5 797 m\n5 797 l\n",
	} {
		content := testDrawSVG(t,
			`<svg width="100" height="100"><path d="M0 0 L10 0" transform="`+transform+`"/></svg>`)
		if !strings.Contains(content, want) {
			t.Errorf("%q draws %q, not %q", transform, content, want)
		}
	}
	// skewX leaves the line along the x axis as it is, and moves the point below.
	content = testDrawSVG(t, `<svg width="100" height="100"><path d="M0 0 L0 10" transform="skewX(45)"/></svg>`)
	if !strings.Contains(content, "0 792 m\n10 782 l\n") {
		t.Errorf("skewX draws %q", content)
	}
}

func TestSVGImageAShapeWithATransformThatFlattensItIsNotDrawn(t *testing.T) {
	content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" transform="scale(0)"/></svg>`)
	if content != "" {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageDrawsTheBasicShapes(t *testing.T) {
	for shape, want := range map[string]string{
		`<rect x="10" y="20" width="30" height="40"/>`: "0 0 0 rg\n10 772 m\n40 772 l\n40 732 l\n10 732 l\nf\n",
		`<rect x="10" y="20" width="30" height="40" rx="5"/>`: "0 0 0 rg\n15 772 m\n35 772 l\n" +
			"37.76 772 40 769.76 40 767 c\n40 737 l\n40 734.24 37.76 732 35 732 c\n15 732 l\n" +
			"12.24 732 10 734.24 10 737 c\n10 767 l\n10 769.76 12.24 772 15 772 c\nf\n",
		// A radius larger than half the side is half the side, and one that
		// is not given is the other one.
		`<rect width="10" height="10" ry="20"/>`: "0 0 0 rg\n5 792 m\n5 792 l\n" +
			"7.76 792 10 789.76 10 787 c\n10 787 l\n10 784.24 7.76 782 5 782 c\n5 782 l\n" +
			"2.24 782 0 784.24 0 787 c\n0 787 l\n0 789.76 2.24 792 5 792 c\nf\n",
		`<circle cx="50" cy="50" r="10"/>`: "0 0 0 rg\n60 742 m\n60 736.48 55.52 732 50 732 c\n" +
			"44.48 732 40 736.48 40 742 c\n40 747.52 44.48 752 50 752 c\n55.52 752 60 747.52 60 742 c\nf\n",
		`<ellipse cx="50" cy="50" rx="20" ry="10"/>`: "0 0 0 rg\n70 742 m\n70 736.48 61.05 732 50 732 c\n" +
			"38.95 732 30 736.48 30 742 c\n30 747.52 38.95 752 50 752 c\n61.05 752 70 747.52 70 742 c\nf\n",
		`<line x1="10" y1="20" x2="30" y2="40" stroke="red"/>`: "1 0 0 RG\n1 w\n10 772 m\n30 752 l\nS\n",
		`<polyline points="10,10 20,20 10,20" fill="none" stroke="red"/>`: "1 0 0 RG\n1 w\n" +
			"10 782 m\n20 772 l\n10 772 l\nS\n",
		`<polygon points="10 10 20 20 10 20 5" fill="none" stroke="red"/>`: "1 0 0 RG\n1 w\n" +
			"10 782 m\n20 772 l\n10 772 l\nh\nS\n",
		// Shapes of no size draw nothing.
		`<rect width="0" height="10"/><circle r="0"/><ellipse rx="5" ry="0"/><polygon points="1 2"/><line/>`: "",
	} {
		content := testDrawSVG(t, `<svg width="100" height="100">`+shape+`</svg>`)
		if content != want {
			t.Errorf("%s draws %q, not %q", shape, content, want)
		}
	}
}

func TestSVGImageStyleAttributesWinOverClassesWhichWinOverAttributes(t *testing.T) {
	svg := `<svg width="100" height="100"><defs><style>` +
		`/* the {colors} */ .red{fill:#ff0000} .blue, .other { fill: blue !important; stroke: red }` +
		`g .green{fill:green} .green:hover{fill:green}</style></defs>` +
		`<path d="M0 0 L10 0 L10 10 Z" fill="yellow" class="red"/>` +
		`<path d="M0 0 L10 0 L10 10 Z" class="blue red" style="stroke: none"/>` +
		`<path d="M0 0 L10 0 L10 10 Z" class="red blue" style="fill:yellow;stroke-width:3"/>` +
		`<path d="M0 0 L10 0 L10 10 Z" class="green"/></svg>`
	content := testDrawSVG(t, svg)
	fills := []string{}
	for _, line := range strings.Split(content, "\n") {
		if strings.HasSuffix(line, " rg") || strings.HasSuffix(line, " RG") || strings.HasSuffix(line, " w") {
			fills = append(fills, line)
		}
	}
	// The rules are applied in the order of the style sheet, whatever the
	// order of the classes, and one that is !important wins over the style;
	// .green is in no g, and a :hover is left out.
	want := "1 0 0 rg|0 0 1 rg|1 0 0 RG|3 w|0 0 0 rg"
	if got := strings.Join(fills, "|"); got != want {
		t.Errorf("colors %q, not %q, of %q", got, want, content)
	}
}

func TestSVGImageColorsAreHexadecimalRGBNamesOrTheCurrentColor(t *testing.T) {
	for fill, want := range map[string]string{
		`fill="#F00"`:                                "1 0 0 rg",
		`fill="rgb(255, 0, 0)"`:                      "1 0 0 rg",
		`fill="rgb(100%,0%,0%)"`:                     "1 0 0 rg",
		`fill="RGBA(255 0 0 / 1)"`:                   "1 0 0 rg",
		`fill="Red"`:                                 "1 0 0 rg",
		`fill="currentColor" color="red"`:            "1 0 0 rg",
		`fill="currentColor"`:                        "0 0 0 rg",
		`fill="url(#gradient) red"`:                  "1 0 0 rg",
		`fill="unknown"`:                             "0 0 0 rg",
		`fill="#zzzzzz"`:                             "0 0 0 rg",
		`fill="var(--none, var(--none, red))"`:       "1 0 0 rg",
		`fill="rgb(nan, 0, 0)"`:                      "0 0 0 rg", // Not a number: as if not given
		`fill="rgb(inf, 0, 0)"`:                      "0 0 0 rg",
		`style="fill: currentColor; color: #0000ff"`: "0 0 1 rg",
	} {
		content := testDrawSVG(t, `<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" `+fill+`/></svg>`)
		if !strings.HasPrefix(content, want+"\n") {
			t.Errorf("%s draws %q", fill, content)
		}
	}
	// The current color is the color where the fill is used, not where it is set.
	content := testDrawSVG(t, `<svg width="100" height="100" fill="currentColor"><g color="red">`+
		`<path d="M0 0 L10 0 L10 10 Z"/></g></svg>`)
	if !strings.HasPrefix(content, "1 0 0 rg\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageTheEvenOddRuleFillsWithFStar(t *testing.T) {
	content := testDrawSVG(t, `<svg width="100" height="100" style="fill-rule:evenodd">`+
		`<path d="M0 0 H30 V30 H0 Z M10 10 H20 V20 H10 Z"/><path d="M0 0 H30 V30 Z" fill-rule="nonzero"/></svg>`)
	if strings.Count(content, "\nf*\n") != 1 || !strings.HasSuffix(content, "\nf\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageOpacityIsSetInAGraphicsStateOfThePathsOwn(t *testing.T) {
	content := testDrawSVG(t, `<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" opacity="0.5"/>`+
		`<path d="M0 0 L10 0 L10 10 Z"/></svg>`)
	if content != "q\n/GS1 gs\n0 0 0 rg\n0 792 m\n10 792 l\n10 782 l\nf\nQ\n0 0 0 rg\n0 792 m\n10 792 l\n10 782 l\nf\n" {
		t.Errorf("content %q", content)
	}
	// The opacity of a group multiplies those of its paths, and a fill or a
	// stroke of no opacity is not drawn.
	image := testNewSVG(t, `<svg width="100" height="100"><g opacity="0.5"><g style="opacity:50%">`+
		`<path d="M0 0 L10 0 L10 10 Z" fill-opacity="0.5" stroke="red" stroke-opacity="0"/></g></g></svg>`)
	path := image.paths[0]
	if path.fillAlpha != 0.125 || path.strokeAlpha != 0.0 || path.stroke != -1 {
		t.Errorf("fill alpha %v, stroke alpha %v, stroke %v", path.fillAlpha, path.strokeAlpha, path.stroke)
	}
}

func TestSVGImageLineCapsAndJoinsAreSetInAGraphicsStateOfThePathsOwn(t *testing.T) {
	content := testDrawSVG(t, `<svg width="100" height="100" stroke-linecap="round" stroke-linejoin="bevel">`+
		`<path d="M0 0 L10 0" stroke="red" fill="none"/><path d="M0 0 L10 0 L10 10 Z"/></svg>`)
	if content != "q\n1 J\n2 j\n1 0 0 RG\n1 w\n0 792 m\n10 792 l\nS\nQ\n0 0 0 rg\n0 792 m\n10 792 l\n10 782 l\nf\n" {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageTheContentOfDefsAndOfWhatIsNotDisplayedIsNotDrawn(t *testing.T) {
	content := testDrawSVG(t, `<svg width="100" height="100">`+
		`<defs><path d="M0 0 L10 0 L10 10 Z"/></defs>`+
		`<clipPath><rect width="10" height="10"/></clipPath>`+
		`<symbol><circle r="5"/></symbol>`+
		`<g display="none"><path d="M0 0 L10 0 L10 10 Z"/></g>`+
		`<g style="display:none"><path d="M0 0 L10 0 L10 10 Z" display="inline"/></g>`+
		`<path d="M20 20 L30 20 L30 30 Z"/></svg>`)
	if content != "0 0 0 rg\n20 772 m\n30 772 l\n30 762 l\nf\n" {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageAttributesOfOtherNamespacesAreLeftOut(t *testing.T) {
	content := testDrawSVG(t, `<svg xmlns="http://www.w3.org/2000/svg" xmlns:x="urn:x" width="100" height="100">`+
		`<path d="M0 0 L10 0 L10 10 Z" x:fill="red" x:transform="scale(2)"/></svg>`)
	if content != "0 0 0 rg\n0 792 m\n10 792 l\n10 782 l\nf\n" {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageTheViewBoxScalesTheStrokesAndKeepsItsProportions(t *testing.T) {
	// The viewBox is scaled by 10 to fit the height, and centered across.
	content := testDrawSVG(t, `<svg width="200" height="100" viewBox="0 0 10 10">`+
		`<path d="M0 0 L10 10" stroke="red" fill="none"/></svg>`)
	if content != "1 0 0 RG\n10 w\n50 792 m\n150 692 l\nS\n" {
		t.Errorf("content %q", content)
	}
	for aspect, want := range map[string]string{
		"xMinYMin":       "0 792 m\n100 692 l\n",
		"xMaxYMax meet":  "100 792 m\n200 692 l\n",
		"defer xMidYMid": "50 792 m\n150 692 l\n",
		"xMidYMin slice": "20 w\n0 792 m\n200 592 l\n", // Covers it, from the top
		// The pen of the stroke is as much wider than it is high as the image
		"none": "14.14 w\nq\n1.41421 0 0 0.70711 0 231.97 cm\n0 792 m\n141.42 650.58 l\nS\nQ\n",
	} {
		content := testDrawSVG(t, `<svg width="200" height="100" viewBox="0 0 10 10" preserveAspectRatio="`+
			aspect+`"><path d="M0 0 L10 10" stroke="red" fill="none"/></svg>`)
		if !strings.Contains(content, want) {
			t.Errorf("%s draws %q, not %q", aspect, content, want)
		}
	}
}

func TestSVGImageASizeThatIsNotGivenIsInTheProportionsOfTheViewBox(t *testing.T) {
	for svg, want := range map[string][2]float32{
		`<svg width="48" viewBox="0 0 960 480"/>`:              {48, 24},
		`<svg height="24" viewBox="0 0 960 480"/>`:             {48, 24},
		`<svg width="10%" viewBox="0 0 960 480"/>`:             {960, 480},
		`<svg width="100" height="50" viewBox="0 0 960 480"/>`: {100, 50},
	} {
		image := testNewSVG(t, svg)
		if image.GetWidth() != want[0] || image.GetHeight() != want[1] {
			t.Errorf("%s: size %v x %v", svg, image.GetWidth(), image.GetHeight())
		}
	}
}

func TestSVGImageScalingScalesTheStrokes(t *testing.T) {
	image := testNewSVG(t, `<svg width="100" height="50"><path d="M10 10 L90 40" stroke="red" stroke-width="4"/></svg>`)
	image.ScaleBy(0.5)
	page := testNewPage()
	image.SetLocation(0, 0)
	image.DrawOn(page)
	if content := testContent(page); !strings.Contains(content, "1 0 0 RG\n2 w\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageValuesThatCannotBeReadAreLeftOut(t *testing.T) {
	content := testDrawSVG(t, `<svg width="100" height="100" viewBox="0,0,100,100" stroke-width="3">`+
		`<path d="M0 0 L10 0" fill="none" stroke="red" stroke-width="calc(1px + 1px)" opacity="half"/>`+
		`<rect width="Inf" height="10" stroke-width="NaN"/><polygon points="0 0 1e999 1 2 2"/></svg>`)
	if content != "1 0 0 RG\n3 w\n0 792 m\n10 792 l\nS\n" {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageDrawsTheSeedOfTheFuzzTestOfGroupsTransformsShapesAndStyles(t *testing.T) {
	// The seed of FuzzSVGImage for what drawing programs write.
	content := testDrawSVGAsItIs(t,
		`<svg width="100" height="50" viewBox="0 0 200 100" preserveAspectRatio="xMinYMax slice">`+
			`<style>.a{fill:rgb(10%,20,30);stroke:currentColor;stroke-width:2px} .b{opacity:.5}</style>`+
			`<g transform="translate(10,5) rotate(30 5 5) skewX(10)" color="blue" class="a" fill-rule="evenodd">`+
			`<rect x="1" y="2" width="30" height="20" rx="4" class="b"/><circle cx="50" cy="20" r="8"/>`+
			`<ellipse cx="80" cy="20" rx="10" ry="5" style="fill-opacity:0.3;stroke-linecap:round"/>`+
			`<line x1="0" y1="40" x2="90" y2="45" stroke-linejoin="bevel"/>`+
			`<polyline points="0,50 10,60 20,50"/><polygon points="30 50 40 60 50 50"/></g>`+
			`<defs><path d="M0 0 L5 5"/></defs><g display="none"><rect width="5" height="5"/></g></svg>`)
	// Every shape but the line, which has no inside, is filled with the
	// even-odd rule; the first is in a group, for its opacity.
	if n := strings.Count(content, "\nf*\n") + strings.Count(content, "\nB*\n"); n != 4 {
		t.Errorf("%d shapes filled in %q", n, content)
	}
	// The slice draws past the size of the image, which cuts it off.
	if !strings.Contains(content, "q\n0 792 m\n100 792 l\n100 742 l\n0 742 l\nW\nn\n"+
		"q\n/GS1 gs\n/Fm") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageASizeOrATransformTooLargeForAFloatDrawsNothing(t *testing.T) {
	// A PDF holds numbers below 2^31 and no infinity: a size of inf is no
	// size, and a path a transform takes out of that range is not drawn.
	image := testNewSVG(t, `<svg width="inf" height="nan" viewBox="0 0 100 50"/>`)
	if image.GetWidth() != 100 || image.GetHeight() != 50 {
		t.Errorf("size %v x %v", image.GetWidth(), image.GetHeight())
	}
	content := testDrawSVG(t, `<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" transform="scale(1e30)"/>`+
		`<path d="M0 0 L10 0" stroke="red" transform="scale(1e20 1)"/><path d="M0 0 L10 0 L10 10 Z"/></svg>`)
	if content != "0 0 0 rg\n0 792 m\n10 792 l\n10 782 l\nf\n" {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageASkewOfNinetyDegreesIsNotRead(t *testing.T) {
	for _, transform := range []string{"skewX(90)", "skewY(-270)"} {
		content := testDrawSVG(t,
			`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" transform="`+transform+`"/></svg>`)
		if content != "0 0 0 rg\n0 792 m\n10 792 l\n10 782 l\nf\n" {
			t.Errorf("%s draws %q", transform, content)
		}
	}
}

func TestSVGImageReadsTheNumbersOfSVG(t *testing.T) {
	for _, number := range []string{"5.", ".5", "-.5", "+5", "-0.5e+2", "5E-1", "007"} {
		if _, err := NewSVGImage(strings.NewReader(
			`<svg width="100" height="100"><path d="M 0 0 L ` + number + ` 5"/></svg>`)); err != nil {
			t.Errorf("%q: %v", number, err)
		}
	}
}

func TestSVGImageDrawsPathDataUpToANumberThatIsNotOne(t *testing.T) {
	// The numbers the fuzzers made of path data: drawn up to them, in the
	// four ports, where Java and C# failed with a NumberFormatException and
	// a FormatException (found by the fuzz replay, 8 October 2026).
	// And the numbers one language reads and the others do not, left out by
	// SVG's grammar in the four (the review of 9 October 2026).
	for _, number := range []string{"-.", ".", "2.@5", "1d775", "1e40", "-1e40", "0x1p3", "1_0", "1f", "1e"} {
		content := testDrawSVG(t, `<svg width="100" height="100"><path d="M 0 0 L 9 0 9 9 `+number+` 5"/></svg>`)
		if content != "0 0 0 rg\n0 792 m\n9 792 l\n9 783 l\nf\n" {
			t.Errorf("%q draws %q", number, content)
		}
	}
}

// The style sheet applies maxSVGApplied declarations at most: N copies of a
// rule for a class and N elements of it took seconds; and an element of many
// classes is linear (review of 17 October 2026).
func TestASVGStyleSheetAppliesALimitedNumberOfDeclarations(t *testing.T) {
	var svg strings.Builder
	svg.WriteString(`<svg viewBox="0 0 10 10"><style>`)
	for i := 0; i < 2300; i++ {
		svg.WriteString(".a{fill:red}")
	}
	svg.WriteString("</style>")
	for i := 0; i < 2300; i++ {
		svg.WriteString(`<g class="a"/>`)
	}
	svg.WriteString("</svg>")
	if _, err := NewSVGImage(strings.NewReader(svg.String())); err == nil ||
		!strings.Contains(err.Error(), "applies more than 5000000 declarations") {
		t.Errorf("refused: %v", err)
	}
	var classes strings.Builder
	classes.WriteString(`<svg viewBox="0 0 10 10"><style>.c1{fill:red}</style><path class="`)
	for i := 0; i < 50000; i++ {
		classes.WriteString("c" + strconv.Itoa(i) + " ")
	}
	classes.WriteString(`" d="M0 0L5 5"/></svg>`)
	start := time.Now()
	if _, err := NewSVGImage(strings.NewReader(classes.String())); err != nil {
		t.Fatal(err)
	}
	if time.Since(start) > 5*time.Second {
		t.Errorf("50,000 classes took %v", time.Since(start))
	}
}

// A number of an attribute is written in decimal: a hexadecimal one, as
// 0x1p3, or one with underscores, as 1_000, is none of SVG's, and is not read
// in any port (review of 17 October 2026).
func TestANumberOfAnAttributeIsWrittenInDecimal(t *testing.T) {
	for _, text := range []string{"0x1p3", "1_000", "0x10", "1f"} {
		if _, err := parseSVGFloat(text, 64); err == nil {
			t.Errorf("%q is read", text)
		}
	}
	if n, err := parseSVGFloat("1e3", 64); err != nil || n != 1000 {
		t.Errorf("1e3: %v %v", n, err)
	}
	if n, err := parseSVGFloat("-inf", 64); err != nil || !math.IsInf(n, -1) {
		t.Errorf("-inf: %v %v", n, err)
	}
}

// The text of a chart: text and tspan elements, placed as a browser places
// them, in the fonts PDFjet carries unless a font is set.

func TestSVGImageDrawsATextAtItsXAndY(t *testing.T) {
	content := testDrawSVG(t, `<svg width="200" height="100"><text x="10" y="20" font-size="12">Hi</text></svg>`)
	if !strings.Contains(content, " 12 Tf\n1 0 0 1 10 772 Tm\n<") {
		t.Errorf("content %q", content)
	}
	if !strings.Contains(content, "> Tj\nET\n") { // IBM Plex Sans, embedded
		t.Errorf("content %q", content)
	}
	if strings.Contains(content, "W\n") { // Inside the image: nothing is cut off
		t.Errorf("content %q", content)
	}
}

func TestSVGImageAnAnchorMovesTheTextByItsWidthAndDyIsInEm(t *testing.T) {
	// Hi is 957 thousandths of an em wide in IBM Plex Sans: 11.484 at 12.
	content := testDrawSVG(t, `<svg width="200" height="100"><text x="100" y="20" dy="0.5em" `+
		`font-size="12" text-anchor="end">Hi</text></svg>`)
	if !strings.Contains(content, "1 0 0 1 88.52 766 Tm\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageTheTextAndTheTspansAreDrawnInTheOrderOfTheDocument(t *testing.T) {
	content := testDrawSVG(t, `<svg width="200" height="100"><text x="0" y="20">`+
		` A <tspan font-weight="bold">B</tspan>C<title>not drawn</title></text></svg>`)
	// Three runs: "A " (the space at the start left out), the bold B in IBM
	// Plex Sans Bold, and C; the title is not drawn
	if strings.Count(content, " Tj\n") != 3 {
		t.Errorf("content %q", content)
	}
	fonts := strings.Split(content, " 16 Tf\n")
	if len(fonts) != 4 {
		t.Fatalf("content %q", content)
	}
	regular := fonts[0][strings.LastIndex(fonts[0], "/"):]
	if strings.HasSuffix(fonts[1], regular) || !strings.HasSuffix(fonts[2], regular) {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageATspanWithAnXOrAYStartsAChunkAnchoredOnItsOwn(t *testing.T) {
	content := testDrawSVG(t, `<svg width="200" height="100"><text text-anchor="middle" `+
		`transform="translate(100,50)" font-size="10"><tspan y="-0.4em">Go</tspan>`+
		`<tspan x="0" y="0.7em">12%</tspan></text></svg>`)
	// Go is 1255 thousandths of an em, and 12% 2127.
	if !strings.Contains(content, "1 0 0 1 93.72 746 Tm\n") || !strings.Contains(content, "1 0 0 1 89.36 735 Tm\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageTheFontShorthandSetsTheSizeAndTheWeight(t *testing.T) {
	content := testDrawSVG(t, `<svg width="200" height="100" style="font: bold 10px sans-serif">`+
		`<text y="20">A</text><text y="40" font-weight="400">B</text></svg>`)
	if strings.Count(content, " 10 Tf\n") != 2 {
		t.Errorf("content %q", content)
	}
	if strings.Index(content, "/F") == strings.LastIndex(content, "/F") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageACoreFontDrawsTheMinusSignAsAHyphenMinus(t *testing.T) {
	pdf := testNewPDF()
	page := NewPage(pdf, letter.Portrait())
	testNewSVG(t, "<svg width=\"200\" height=\"100\"><text y=\"20\">−5</text></svg>").
		SetFont(testHelvetica(pdf)).DrawOn(page)
	if content := testContent(page); !strings.Contains(content, "[<2D35>] TJ") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageTheFamilyTheWeightAndTheStyleChooseTheFontPDFjetCarries(t *testing.T) {
	pdf := testNewPDF()
	page := NewPage(pdf, letter.Portrait())
	testNewSVG(t, `<svg width="200" height="100">`+
		`<text y="10" font-family="'Times New Roman', serif" font-weight="600" font-style="italic">a</text>`+
		`<text y="20" style="font: bold 10px Courier, monospace">b</text>`+
		`<text y="30" font-family="Unknown, Arial">c</text>`+
		`<text y="40" font-family="Unknown" font-weight="bolder">d</text></svg>`).DrawOn(page)
	// Another image draws in the same fonts of the document, not new ones
	testNewSVG(t, `<svg width="200" height="100"><text y="10" font-family="Georgia" `+
		`font-weight="600" font-style="oblique">e</text></svg>`).DrawOn(page)
	names := make([]string, 0)
	for name := range pdf.bundledFonts {
		names = append(names, name)
	}
	sort.Strings(names)
	want := []string{"CascadiaMono/CascadiaMono-Bold.otf", "IBMPlexSans/IBMPlexSans-Bold.otf",
		"IBMPlexSans/IBMPlexSans-Regular.otf", "IBMPlexSerif/IBMPlexSerif-SemiBoldItalic.otf"}
	if strings.Join(names, " ") != strings.Join(want, " ") {
		t.Errorf("the fonts %v", names)
	}
}

func TestSVGImageAStrokeBeforeTheFillDrawsAHaloUnderTheText(t *testing.T) {
	content := testDrawSVG(t, `<svg width="200" height="100"><text y="20" stroke="white" stroke-width="3" `+
		`stroke-linejoin="round" paint-order="stroke">A</text></svg>`)
	stroke := strings.Index(content, "1 Tr\n")
	fill := strings.Index(content, "0 Tr\n")
	if !(stroke > 0 && fill > stroke) || !strings.Contains(content, "1 1 1 RG\n3 w\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageASetFontDrawsTheText(t *testing.T) {
	pdf := testNewPDF()
	font := testPlexSans(pdf)
	page := NewPage(pdf, letter.Portrait())
	image := testNewSVG(t, `<svg width="200" height="100"><text y="20" font-weight="bold">Hi</text></svg>`)
	image.SetFont(font) // The bold text too, as no bold font is set
	image.DrawOn(page)
	content := testContent(page)
	if !strings.Contains(content, "> Tj\n") || strings.Contains(content, "TJ") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageTheTextOfADocumentOfPDFAOrPDFUAIsInEmbeddedFonts(t *testing.T) {
	// The fonts PDFjet carries are embedded, so the text needs no font set
	svg := `<svg width="200" height="100"><text y="20">A</text></svg>`
	for _, c := range []compliance.Compliance{compliance.PDF_A_3B, compliance.PDF_UA_1} {
		pdf := testNewPDF()
		pdf.SetCompliance(c)
		pdf.SetTitle("SVG")
		page := NewPage(pdf, letter.Portrait())
		testNewSVG(t, svg).SetAltDescription("A").DrawOn(page)
		if err := pdf.Complete(); err != nil {
			t.Errorf("%v: %v", c, err)
		}
	}
}

func TestSVGImageADashArrayOfAnOddNumberOfLengthsIsRepeated(t *testing.T) {
	content := testDrawSVG(t, `<svg width="200" height="100"><path d="M0 10 L100 10" stroke="red" `+
		`stroke-dasharray="4, 2 1" stroke-dashoffset="1"/>`+
		`<path d="M0 20 L100 20" stroke="red" stroke-dasharray="0 0"/>`+
		`<path d="M0 30 L100 30" stroke="red" stroke-dasharray="4 -2"/></svg>`)
	if !strings.Contains(content, "q\n[4 2 1 4 2 1] 1 d\n") {
		t.Errorf("content %q", content)
	}
	if strings.Count(content, " d\n") != 1 { // The others are solid
		t.Errorf("content %q", content)
	}
}

func TestSVGImageAUseDrawsTheElementItNamesMovedByItsXAndY(t *testing.T) {
	content := testDrawSVG(t, `<svg xmlns:xlink="http://www.w3.org/1999/xlink" width="200" height="100">`+
		`<defs><rect id="r" width="10" height="10"/><symbol id="s"><circle r="2"/></symbol></defs>`+
		`<use href="#r" x="20" y="30" fill="red"/><use xlink:href="#s" x="50" y="50"/>`+
		`<g id="loop"><use href="#loop"/></g></svg>`)
	if !strings.HasPrefix(content, "1 0 0 rg\n20 762 m\n30 762 l\n") || !strings.Contains(content, "\n52 742 m\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageUsesOfUsesThatDrawTooManyElementsFail(t *testing.T) {
	var svg strings.Builder
	svg.WriteString(`<svg width="10" height="10"><rect id="g0" width="1" height="1"/>`)
	for level := 1; level <= 7; level++ {
		svg.WriteString(`<g id="g` + strconv.Itoa(level) + `">`)
		for i := 0; i < 10; i++ {
			svg.WriteString(`<use href="#g` + strconv.Itoa(level-1) + `"/>`)
		}
		svg.WriteString("</g>")
	}
	svg.WriteString("</svg>")
	if _, err := NewSVGImage(strings.NewReader(svg.String())); err == nil {
		t.Error("ten million elements drawn again were read")
	}
}

func TestSVGImageAMarkerIsDrawnAtTheEndTurnedWithThePath(t *testing.T) {
	content := testDrawSVG(t, `<svg width="200" height="100"><defs><marker id="m" markerWidth="4" `+
		`markerHeight="4" orient="auto" refX="1"><rect width="2" height="1"/></marker></defs>`+
		`<path d="M10 10 L10 50" stroke="black" stroke-width="2" marker-end="url(#m)"/></svg>`)
	// Turned 90 degrees down the path and twice the size, for the stroke
	// width: from 10, 48 to 8, 52.
	if !strings.Contains(content,
		"B\nq\n10 744 m\n10 736 l\n2 736 l\n2 744 l\nh\nW\nn\n10 744 m\n10 740 l\n8 740 l\n8 744 l\nf\nQ\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageAClipPathCutsOffWhatIsOutsideIt(t *testing.T) {
	content := testDrawSVG(t, `<svg width="200" height="100"><clipPath id="c"><rect width="50" height="50"/>`+
		`</clipPath><g clip-path="url(#c)" transform="translate(10,0)"><rect x="10" y="10" width="80" `+
		`height="20"/></g><clipPath id="none"/><rect width="5" height="5" clip-path="url(#none)"/></svg>`)
	// The clip path is in the user space of the group, moved with it.
	if content != "q\n10 792 m\n60 792 l\n60 742 l\n10 742 l\nh\nW\nn\n"+
		"0 0 0 rg\n20 782 m\n100 782 l\n100 762 l\n20 762 l\nf\nQ\n" {
		t.Errorf("content %q", content)
	}
}

// testSVGUseChain returns an SVG of a chain of use elements, flat in the file.
func testSVGUseChain(links int) string {
	var svg strings.Builder
	svg.WriteString(`<svg width="10" height="10"><defs><rect id="u0" width="1" height="1"/>`)
	for i := 1; i <= links; i++ {
		svg.WriteString(`<use id="u` + strconv.Itoa(i) + `" href="#u` + strconv.Itoa(i-1) + `"/>`)
	}
	svg.WriteString(`</defs><use href="#u` + strconv.Itoa(links) + `"/></svg>`)
	return svg.String()
}

// testSVGNested returns an SVG of elements nested levels deep in the svg
// element, each the open tag, around the content.
func testSVGNested(open, end, content string, levels int) string {
	return `<svg width="10" height="10">` + strings.Repeat(open, levels) + content +
		strings.Repeat(end, levels) + `</svg>`
}

// testSVGMarkerChain returns an SVG of markers each drawn by a path in the one
// before it.
func testSVGMarkerChain(links int) string {
	var svg strings.Builder
	svg.WriteString(`<svg width="10" height="10">`)
	for i := 0; i < links; i++ {
		svg.WriteString(`<marker id="m` + strconv.Itoa(i) + `"><path d="M0 0 L1 1" stroke="red" marker-end="url(#m` +
			strconv.Itoa(i+1) + `)"/></marker>`)
	}
	svg.WriteString(`<marker id="m` + strconv.Itoa(links) + `"><rect width="1" height="1"/></marker>`)
	svg.WriteString(`<path d="M0 0 L1 1" stroke="red" marker-end="url(#m0)"/></svg>`)
	return svg.String()
}

func TestSVGImageTheDepthOfWhatIsDrawnIsLimited(t *testing.T) {
	testNewSVG(t, testSVGUseChain(22))
	testNewSVG(t, testSVGMarkerChain(14))
	testNewSVG(t, testSVGNested(`<g>`, `</g>`, `<rect width="1" height="1"/>`, 46))
	testNewSVG(t, testSVGNested(`<g>`, `</g>`, `<text>a`+strings.Repeat(`<tspan>b`, 43)+
		strings.Repeat(`</tspan>`, 43)+`</text>`, 2))
	for name, svg := range map[string]string{
		"a chain of use elements": testSVGUseChain(23),
		"a long chain":            testSVGUseChain(600000),
		"a chain of markers":      testSVGMarkerChain(15),
		"nested groups":           testSVGNested(`<g>`, `</g>`, `<rect width="1" height="1"/>`, 47),
		"more nested groups":      testSVGNested(`<g>`, `</g>`, ``, 250),
		"tspans": testSVGNested(`<g>`, `</g>`, `<text>a`+strings.Repeat(`<tspan>b`, 44)+
			strings.Repeat(`</tspan>`, 44)+`</text>`, 2),
	} {
		_, err := NewSVGImage(strings.NewReader(svg))
		if err == nil || !strings.Contains(err.Error(), "deep") {
			t.Errorf("%s: %v", name, err)
		}
	}
}

func TestSVGImageManyGradientsOfOneGradientOfManyStopsAreReadOnce(t *testing.T) {
	svg := func(n int) string {
		var svg strings.Builder
		svg.WriteString(`<svg width="10" height="10"><linearGradient id="s">`)
		svg.WriteString(strings.Repeat(`<stop stop-color="red"/>`, n))
		svg.WriteString(`</linearGradient>`)
		for i := 0; i < n; i++ {
			svg.WriteString(`<linearGradient id="g` + strconv.Itoa(i) + `" href="#s"/>`)
		}
		svg.WriteString(`<rect width="5" height="5" fill="url(#g7)"/></svg>`)
		return svg.String()
	}
	const count = 5000
	svgs := map[int]string{count: svg(count), 2 * count: svg(2 * count)}
	content := ""
	testLinearTime(t, count, func(n int) { content = testDrawSVG(t, svgs[n]) })
	if !strings.HasPrefix(content, "1 0 0 rg\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageTheOperationsDrawnAgainAreLimited(t *testing.T) {
	polygon := func(points int) string {
		return `<polygon id="p" points="` + strings.Repeat("0,0 1,1 ", points/2) + `"/>`
	}
	clipped := `<svg width="10" height="10"><clipPath id="c">` + polygon(10000) + `</clipPath>`
	for name, svg := range map[string]string{
		"uses of a path": `<svg width="10" height="10"><defs>` + polygon(10000) + `</defs>` +
			strings.Repeat(`<use href="#p"/>`, 1000) + `</svg>`,
		"elements clipped": clipped + strings.Repeat(`<g clip-path="url(#c)"/>`, 1000) + `</svg>`,
		"paths in a clip": clipped + `<g clip-path="url(#c)">` +
			strings.Repeat(`<rect width="1" height="1"/>`, 1000) + `</g></svg>`,
		"runs in a clip": clipped + `<g clip-path="url(#c)"><text>` +
			strings.Repeat(`<tspan>a</tspan>`, 1000) + `</text></g></svg>`,
		"uses of a text": `<svg width="10" height="10"><defs><text id="p">` + strings.Repeat("a", 10000) +
			`</text></defs>` + strings.Repeat(`<use href="#p"/>`, 1000) + `</svg>`,
		"paths in a text clip": `<svg width="10" height="10"><clipPath id="c"><text>` + strings.Repeat("a", 1000) +
			`</text></clipPath><g clip-path="url(#c)">` + strings.Repeat(`<rect width="1" height="1"/>`, 5000) +
			`</g></svg>`,
		"tspans in a text clip": `<svg width="10" height="10"><clipPath id="c"><text>a` +
			strings.Repeat(`<tspan/>`, 100000) +
			`</text></clipPath>` + strings.Repeat(`<g clip-path="url(#c)"/>`, 100) + `</svg>`,
		"clips of viewports": testSVGNested(`<svg width="1" height="1">`, `</svg>`,
			strings.Repeat(`<rect width="1" height="1"/>`, 20000), 45),
	} {
		_, err := NewSVGImage(strings.NewReader(svg))
		if err == nil || !strings.Contains(err.Error(), "path operations") {
			t.Errorf("%s: %v", name, err)
		}
	}
	// A file drawn once is not counted, however large
	testNewSVG(t, `<svg width="10" height="10">`+strings.Repeat(polygon(10000), 500)+`</svg>`)
	testNewSVG(t, `<svg width="10" height="10"><defs>`+polygon(1000)+`</defs>`+
		strings.Repeat(`<use href="#p"/>`, 1000)+`</svg>`)
}

func TestSVGImageAUseInAClipPathDrawsTheShapeItNames(t *testing.T) {
	if content := testDrawSVG(t,
		`<svg width="200" height="100"><defs><rect id="r" width="50" height="50"/></defs><clipPath id="c">`+
			`<use href="#r" x="5" y="5" transform="translate(10,0)"/></clipPath><g clip-path="url(#c)">`+
			`<rect x="10" y="10" width="80" height="20"/></g>`+
			`</svg>`); content != "q\n15 787 m\n65 787 l\n65 737 l\n15 737 l\nh\nW\nn\n0 0 0 rg\n10 782 m\n90 782 l\n90 762 l\n10 762 l\nf\nQ\n" {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="200" height="100"><clipPath id="c"><use href="#missing"/></clipPath>`+
			`<rect width="5" height="5" clip-path="url(#c)"/></svg>`); content != "" {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageTheClipRuleOfAClipPathIsDrawn(t *testing.T) {
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><clipPath id="c"><path clip-rule="evenodd" d="M0 0 H50 V50 H0 Z"/></clipPath>`+
			`<rect width="5" height="5" clip-path="url(#c)"/></svg>`); !strings.Contains(content, "h\nW*\nn\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><clipPath id="c" style="clip-rule:evenodd"><rect width="50" height="50"/>`+
			`</clipPath><rect width="5" height="5" clip-path="url(#c)"/></svg>`); !strings.Contains(content,
		"h\nW*\nn\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><clipPath id="c"><rect width="50" height="50"/></clipPath>`+
			`<rect width="5" height="5" clip-path="url(#c)"/></svg>`); !strings.Contains(content, "h\nW\nn\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageATextInAClipPathClips(t *testing.T) {
	const svg, clipped = `<svg width="100" height="100"><clipPath id="c">`,
		`</clipPath><rect width="50" height="50" clip-path="url(#c)"/></svg>`
	content := testDrawSVG(t, svg+`<text x="10" y="20" font-size="12">Hi</text>`+clipped)
	if !strings.HasPrefix(content, "q\nBT\n7 Tr\n/") || !strings.Contains(content, " 12 Tf\n1 0 0 1 10 772 Tm\n<") ||
		!strings.Contains(content, "> Tj\nET\n0 0 0 rg\n0 792 m\n") || !strings.HasSuffix(content, "f\nQ\n") ||
		strings.Contains(content, "W\n") {
		t.Errorf("content %q", content)
	}
	// A text drawn in it is drawn in the mode of its own.
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><clipPath id="c"><text y="20">Hi</text></clipPath>`+
			`<text y="20" clip-path="url(#c)">Hi</text></svg>`); !strings.Contains(content,
		"0 Tr\n1 0 0 1 0 772 Tm\n") {
		t.Errorf("content %q", content)
	}
	// All the texts are in one text object, each with its transform.
	content = testDrawSVG(t,
		`<svg width="100" height="100"><clipPath id="c" transform="translate(5,0)">`+
			`<text x="1" y="20">a<tspan x="1" y="40" font-weight="bold">b</tspan></text>`+
			`<text x="1" y="60" transform="scale(2)">c</text>`+clipped)
	if strings.Count(content, "BT\n") != 1 || strings.Count(content, "> Tj\n") != 3 ||
		strings.Count(content, " Tf\n") != 3 ||
		!strings.Contains(content, "1 0 0 1 6 772 Tm\n") || !strings.Contains(content, "1 0 0 1 6 752 Tm\n") ||
		!strings.Contains(content, "2 0 0 2 7 672 Tm\n") {
		t.Errorf("content %q", content)
	}
	// A use names a text.
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><defs><text id="t" y="20">Hi</text></defs><clipPath id="c">`+
			`<use href="#t" x="5"/>`+clipped); !strings.Contains(content, "1 0 0 1 5 772 Tm\n") {
		t.Errorf("content %q", content)
	}
	// Shapes and texts: a PDF cannot have them in one path, and a mask draws them.
	both := strings.TrimPrefix(svg, `<svg width="100" height="100">`) +
		`<text y="20">Hi</text><rect width="5" height="5"/>` + clipped
	content, pdf := testMaskPDF(t, strings.TrimSuffix(both, "</svg>"), compliance.PDF_1_7)
	if mask := testMaskForms(pdf); strings.Contains(content, "W\n") || !strings.Contains(content, "/SM") ||
		len(mask) != 2 || !strings.Contains(mask[0], "BT\n") || !strings.Contains(mask[0], "787 l\nf\n") {
		t.Errorf("content %q, forms %q", content, testMaskForms(pdf))
	}
	// PDF/A-1 has none, and there the shapes stay
	content, _ = testMaskPDF(t, strings.TrimSuffix(both, "</svg>"), compliance.PDF_A_1A)
	if strings.Contains(content, " Tr\n") || !strings.Contains(content, "h\nW\nn\n") {
		t.Errorf("content %q", content)
	}
	// With no glyph it clips all away; out of the range of a PDF nothing is drawn.
	for _, text := range []string{`<text y="20"> </text>`, `<text y="20" font-size="0">Hi</text>`,
		`<text y="20" display="none">Hi</text>`,
		`<text y="20" visibility="hidden">Hi</text>`, `<text y="20"><tspan visibility="hidden">Hi</tspan></text>`,
		`<text y="20" transform="scale(0)">Hi</text>`, `<text y="20" transform="scale(1e30)">Hi</text>`} {
		if content := testDrawSVG(t, svg+text+clipped); content != "" {
			t.Errorf("%s content %q", text, content)
		}
	}
	// In the fill of no color, too: a clip path takes the shape of the glyphs.
	if content := testDrawSVG(t, svg+`<text y="20" fill="none">Hi</text>`+clipped); !strings.Contains(content,
		"7 Tr\n") {
		t.Errorf("content %q", content)
	}
	// In the space of the image, and of its scale.
	image := testNewSVG(t,
		`<svg width="200" height="200" viewBox="0 0 100 100"><clipPath id="c">`+
			`<text x="10" y="20" font-size="12">Hi</text>`+clipped)
	page := testNewPage()
	image.SetLocation(0, 0)
	image.DrawOn(page)
	if content := testContent(page); !strings.Contains(content, " 12 Tf\n2 0 0 2 20 752 Tm\n") {
		t.Errorf("content %q", content)
	}
	image.ScaleBy(0.5)
	image.SetLocation(10, 0)
	page = testNewPage()
	image.DrawOn(page)
	if content := testContent(page); !strings.Contains(content, " 12 Tf\n1 0 0 1 20 772 Tm\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageTheShapesOfAClipPathGoTheSameWayRound(t *testing.T) {
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><clipPath id="c"><polygon points="0,0 20,0 20,20 0,20"/>`+
			`<polygon clip-rule="evenodd" points="10,10 10,30 30,30 30,10"/></clipPath>`+
			`<rect width="5" height="5" clip-path="url(#c)"/></svg>`); !strings.Contains(content,
		"0 792 m\n20 792 l\n20 772 l\n0 772 l\nh\n10 782 m\n30 782 l\n30 762 l\n10 762 l\n10 782 l\nW\nn\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><clipPath id="c"><rect width="20" height="20"/>`+
			`<path d="M50 0 C50 10 60 20 70 20 L70 0 Z"/></clipPath><rect width="5" height="5" clip-path="url(#c)"/>`+
			`</svg>`); !strings.Contains(content, "50 792 m\n70 792 l\n70 772 l\n60 772 50 782 50 792 c\nW\nn\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageTheAlphaOfAColorIsDrawn(t *testing.T) {
	if alpha := testNewSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="rgba(255,0,0,0.5)"/></svg>`).
		paths[0].fillAlpha; alpha != 0.5 {
		t.Errorf("alpha %v", alpha)
	}
	if alpha := testNewSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="rgb(255 0 0 / 25%)"/></svg>`).
		paths[0].fillAlpha; alpha != 0.25 {
		t.Errorf("alpha %v", alpha)
	}
	if alpha := testNewSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="rgba(255,0,0,0.5)" fill-opacity="0.5"/>`+
			`</svg>`).paths[0].fillAlpha; alpha != 0.25 {
		t.Errorf("alpha %v", alpha)
	}
	if alpha := testNewSVG(t, `<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="#ff000040"/></svg>`).
		paths[0].fillAlpha; alpha != 0.2509804 {
		t.Errorf("alpha %v", alpha)
	}
	if alpha := testNewSVG(t, `<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="#f004"/></svg>`).
		paths[0].fillAlpha; alpha != 0.26666668 {
		t.Errorf("alpha %v", alpha)
	}
	if alpha := testNewSVG(t, `<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" stroke="#00ff0080"/></svg>`).
		paths[0].strokeAlpha; alpha != 0.5019608 {
		t.Errorf("alpha %v", alpha)
	}
	if alpha := testNewSVG(t, `<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="red"/></svg>`).
		paths[0].fillAlpha; alpha != 1.0 {
		t.Errorf("alpha %v", alpha)
	}
	if alpha := testNewSVG(t,
		`<svg width="100" height="100"><g fill="rgba(0,0,0,0.5)"><path d="M0 0 L10 0 L10 10 Z"/></g></svg>`).
		paths[0].fillAlpha; alpha != 0.5 {
		t.Errorf("alpha %v", alpha)
	}
	if alpha := testNewSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" color="rgba(0,0,255,0.5)" fill="currentColor"/>`+
			`</svg>`).paths[0].fillAlpha; alpha != 0.5 {
		t.Errorf("alpha %v", alpha)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="rgba(0,0,0,0.5)"/>`+
			`</svg>`); !strings.HasPrefix(content, "q\n/GS1 gs\n0 0 0 rg\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="#ff000040"/></svg>`); !strings.HasPrefix(
		content, "q\n/GS1 gs\n1 0 0 rg\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="#f004"/></svg>`); !strings.HasPrefix(content,
		"q\n/GS1 gs\n1 0 0 rg\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="#ff000000"/></svg>`); content != "" {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageHslColorsAreDrawn(t *testing.T) {
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="hsl(120, 100%, 50%)"/>`+
			`</svg>`); !strings.HasPrefix(content, "0 1 0 rg\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="hsl(240deg 100% 50%)"/>`+
			`</svg>`); !strings.HasPrefix(content, "0 0 1 rg\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="HSL(-120, 100%, 50%)"/>`+
			`</svg>`); !strings.HasPrefix(content, "0 0 1 rg\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="hsl(0.5turn 100% 50%)"/>`+
			`</svg>`); !strings.HasPrefix(content, "0 1 1 rg\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="hsl(0, 0%, 100%)"/>`+
			`</svg>`); !strings.HasPrefix(content, "1 1 1 rg\n") {
		t.Errorf("content %q", content)
	}
	if alpha := testNewSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="hsla(0, 100%, 50%, 0.5)"/></svg>`).
		paths[0].fillAlpha; alpha != 0.5 {
		t.Errorf("alpha %v", alpha)
	}
	if alpha := testNewSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="hsl(0 100% 50% / 25%)"/></svg>`).
		paths[0].fillAlpha; alpha != 0.25 {
		t.Errorf("alpha %v", alpha)
	}
}

func TestSVGImageTheKeywordsOfAPaintAreInAnyCase(t *testing.T) {
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" color="red" fill="currentcolor"/>`+
			`</svg>`); !strings.HasPrefix(content, "1 0 0 rg\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" color="red" fill="CURRENTCOLOR"/>`+
			`</svg>`); !strings.HasPrefix(content, "1 0 0 rg\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="NONE"/></svg>`); content != "" {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="None"/></svg>`); content != "" {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageWhatIsNotVisibleIsNotDrawn(t *testing.T) {
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><g visibility="hidden"><rect width="5" height="5"/></g></svg>`); content != "" {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><rect width="5" height="5" style="visibility:collapse"/></svg>`); content != "" {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><g visibility="hidden"><rect width="5" height="5" fill="red"/>`+
			`<rect width="5" height="5" fill="blue" visibility="visible"/></g></svg>`); !strings.HasPrefix(content,
		"0 0 1 rg\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><text visibility="hidden" x="1" y="50">a</text></svg>`); content != "" {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><text x="1" y="9">a<tspan visibility="hidden">b</tspan>c</text>`+
			`</svg>`); strings.Count(content, "BT\n") != 2 {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><defs><rect id="r" width="5" height="5"/></defs>`+
			`<use href="#r" visibility="hidden"/></svg>`); content != "" {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><clipPath id="c"><rect width="5" height="5" visibility="hidden"/></clipPath>`+
			`<rect width="5" height="5" clip-path="url(#c)"/></svg>`); content != "" {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><marker id="m"><rect width="5" height="5"/></marker>`+
			`<path d="M0 0 L1 1" stroke="red" visibility="hidden" marker-end="url(#m)"/></svg>`); content != "" {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageASwitchDrawsTheFirstChildItCan(t *testing.T) {
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><switch><rect width="5" height="5" fill="red"/>`+
			`<rect width="5" height="5" fill="blue"/></switch>`+
			`</svg>`); content != "1 0 0 rg\n0 792 m\n5 792 l\n5 787 l\n0 787 l\nf\n" {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><switch><title>a</title><foreignObject width="5" height="5">`+
			`<rect width="5" height="5" fill="blue"/></foreignObject><g><rect width="5" height="5" fill="red"/></g>`+
			`<rect width="5" height="5" fill="blue"/></switch></svg>`); !strings.HasPrefix(content, "1 0 0 rg\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><switch><rect width="5" height="5" requiredExtensions="http://a" fill="blue"/>`+
			`<rect width="5" height="5" fill="red"/><rect width="5" height="5" fill="blue"/></switch>`+
			`</svg>`); strings.Count(content, "0 0 1 rg") != 0 {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><switch><rect width="5" height="5" requiredExtensions="http://a" fill="blue"/>`+
			`<rect width="5" height="5" fill="red"/><rect width="5" height="5" fill="blue"/></switch>`+
			`</svg>`); strings.Count(content, "1 0 0 rg") != 1 {
		t.Errorf("content %q", content)
	}
}

// testDrawSVGInLanguage returns what the image draws on a page of a PDF of the
// language, or of no language set for "".
func testDrawSVGInLanguage(t *testing.T, svg, language string) string {
	t.Helper()
	pdf := testNewPDF()
	if language != "" {
		pdf.SetLanguage(language)
	}
	page := NewPage(pdf, letter.Portrait())
	image := testNewSVG(t, svg)
	image.SetLocation(0, 0)
	image.DrawOn(page)
	return testContent(page)
}

func TestSVGImageASwitchHonorsTheSystemLanguage(t *testing.T) {
	svg := `<svg width="100" height="100"><switch>` +
		`<rect width="5" height="5" systemLanguage="de, fr-CA" fill="red"/>` +
		`<rect width="5" height="5" systemLanguage="" fill="lime"/>` +
		`<g systemLanguage="EN-gb"><rect width="5" height="5" fill="blue"/></g>` +
		`<rect width="5" height="5" fill="black"/></switch></svg>`
	const red, blue, black = "1 0 0 rg", "0 0 1 rg", "0 0 0 rg"
	for _, test := range []struct{ language, color string }{
		{"", blue}, {"en-US", blue}, {"en", blue}, {"de", red}, {"de-AT", red}, {"FR", red},
		{"bg", black}, {"fra", black},
	} {
		content := testDrawSVGInLanguage(t, svg, test.language)
		if !strings.Contains(content, test.color) || strings.Count(content, " rg\n") != 1 {
			t.Errorf("language %q content %q", test.language, content)
		}
	}
	// No child of the language, and none without a systemLanguage: nothing.
	if content := testDrawSVGInLanguage(t,
		`<svg width="100" height="100"><switch><rect width="5" height="5" systemLanguage="de"/></switch></svg>`,
		""); content != "" {
		t.Errorf("content %q", content)
	}
	// One image, drawn in the language of each PDF.
	image := testNewSVG(t, svg)
	for _, test := range []struct{ language, color string }{{"de", red}, {"en", blue}} {
		pdf := testNewPDF()
		pdf.SetLanguage(test.language)
		page := NewPage(pdf, letter.Portrait())
		image.DrawOn(page)
		if !strings.Contains(testContent(page), test.color) {
			t.Errorf("language %q content %q", test.language, testContent(page))
		}
	}
	// Texts, in a switch in a used group, nested, and a marker in a child.
	if content := testDrawSVGInLanguage(t,
		`<svg width="100" height="100"><defs><g id="g"><switch><text systemLanguage="de" y="10" fill="red">a</text>`+
			`<switch><text systemLanguage="en" y="10" fill="blue">b</text></switch></switch></g></defs>`+
			`<use href="#g"/></svg>`, "en"); !strings.Contains(content, "0 0 1 rg") ||
		strings.Contains(content, "1 0 0 rg") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVGInLanguage(t,
		`<svg width="100" height="100"><marker id="m"><rect width="5" height="5" fill="red"/></marker><switch>`+
			`<path systemLanguage="de" d="M0 0 L9 9" stroke="blue" marker-end="url(#m)"/></switch></svg>`,
		"en"); content != "" {
		t.Errorf("content %q", content)
	}
	// What is not drawn leaves no cut, and no miter limit, for itself.
	if content := testDrawSVGInLanguage(t,
		`<svg width="100" height="100"><switch><path systemLanguage="de" d="M0 0 L900 900" stroke="blue"/>`+
			`<rect width="5" height="5"/></switch></svg>`, "en"); strings.Contains(content, "W\n") ||
		strings.Contains(content, " M\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageAUseGivesASymbolItsSize(t *testing.T) {
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><symbol id="s" viewBox="0 0 10 10"><rect width="10" height="10"/></symbol>`+
			`<use href="#s" x="5" y="5" width="20" height="20"/></svg>`); !strings.Contains(content,
		"5 787 m\n25 787 l\n25 767 l\n5 767 l\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><symbol id="s" viewBox="0 0 10 10"><rect width="10" height="10"/></symbol>`+
			`<use href="#s" width="20" height="40"/></svg>`); !strings.Contains(content,
		"0 782 m\n20 782 l\n20 762 l\n0 762 l\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><symbol id="s" viewBox="0 0 10 10" preserveAspectRatio="xMinYMin">`+
			`<rect width="10" height="10"/></symbol><use href="#s" width="20" height="40"/></svg>`); !strings.Contains(
		content, "0 792 m\n20 792 l\n20 772 l\n0 772 l\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><symbol id="s" viewBox="0 0 10 10" preserveAspectRatio="none">`+
			`<rect width="10" height="10"/></symbol><use href="#s" width="20" height="40"/></svg>`); !strings.Contains(
		content, "0 792 m\n20 792 l\n20 752 l\n0 752 l\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><symbol id="s" viewBox="0 0 10 10" preserveAspectRatio="xMaxYMax slice">`+
			`<rect width="10" height="10"/></symbol><use href="#s" width="20" height="40"/></svg>`); !strings.Contains(
		content, "-20 792 m\n20 792 l\n20 752 l\n-20 752 l\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><symbol id="s" viewBox="0 0 10 10"><rect width="10" height="10"/></symbol>`+
			`<use href="#s"/></svg>`); !strings.Contains(content, "0 792 m\n100 792 l\n100 692 l\n0 692 l\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><symbol id="s" viewBox="0 0 10 10"><rect width="10" height="10"/></symbol>`+
			`<use href="#s" width="0" height="20"/></svg>`); content != "" {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageANestedSvgIsAViewport(t *testing.T) {
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><svg x="10" y="20" width="20" height="20" viewBox="0 0 10 10">`+
			`<rect width="10" height="10"/></svg></svg>`); !strings.Contains(content,
		"10 772 m\n30 772 l\n30 752 l\n10 752 l\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><svg x="10" y="20"><rect width="10" height="10"/></svg>`+
			`</svg>`); !strings.Contains(content, "10 772 m\n20 772 l\n20 762 l\n10 762 l\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><svg x="50%" y="10%" width="20" height="20" viewBox="5 5 10 10">`+
			`<rect x="5" y="5" width="10" height="10"/></svg></svg>`); !strings.Contains(content,
		"50 782 m\n70 782 l\n70 762 l\n50 762 l\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100" viewBox="0 0 200 200"><svg width="50%" height="50%" viewBox="0 0 10 10">`+
			`<rect width="10" height="10"/></svg></svg>`); !strings.Contains(content,
		"0 792 m\n50 792 l\n50 742 l\n0 742 l\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg><svg viewBox="0 0 10 10"><rect width="10" height="10"/></svg></svg>`); !strings.Contains(content,
		"0 792 m\n10 792 l\n10 782 l\n0 782 l\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><svg width="0" viewBox="0 0 10 10"><rect width="10" height="10"/></svg>`+
			`</svg>`); content != "" {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><svg viewBox="0 0 -10 10"><rect width="10" height="10"/></svg>`+
			`</svg>`); content != "" {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageASymbolAndANestedSvgClipToTheirViewports(t *testing.T) {
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><symbol id="s" viewBox="0 0 10 10"><rect width="20" height="20"/></symbol>`+
			`<use href="#s" x="5" y="5" width="20" height="20"/>`+
			`</svg>`); content != "q\n5 787 m\n25 787 l\n25 767 l\n5 767 l\nh\nW\nn\n0 0 0 rg\n5 787 m\n45 787 l\n45 747 l\n5 747 l\nf\nQ\n" {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><svg x="10" y="20" width="20" height="20"><rect width="50" height="50"/></svg>`+
			`</svg>`); !strings.HasPrefix(content, "q\n10 772 m\n30 772 l\n30 752 l\n10 752 l\nh\nW\nn\n") {
		t.Errorf("content %q", content)
	}
	// The viewport, not the viewBox, and in the space of the image.
	if content := testDrawSVG(t,
		`<svg width="100" height="100">`+
			`<svg width="20" height="40" viewBox="0 0 10 10" preserveAspectRatio="xMaxYMax slice">`+
			`<rect width="10" height="10"/></svg></svg>`); !strings.Contains(content,
		"q\n0 792 m\n20 792 l\n20 752 l\n0 752 l\nh\nW\nn\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="200" height="200" viewBox="0 0 100 100"><svg width="10" height="10"><rect width="5" height="5"/>`+
			`</svg></svg>`); !strings.HasPrefix(content, "q\n0 792 m\n20 792 l\n20 772 l\n0 772 l\nh\nW\nn\n") {
		t.Errorf("content %q", content)
	}
	// Moved and scaled by the scale of the image, too.
	image := testNewSVG(t,
		`<svg width="100" height="100"><svg width="10" height="10"><rect width="5" height="5"/></svg></svg>`)
	image.ScaleBy(2)
	image.SetLocation(10, 0)
	page := testNewPage()
	image.DrawOn(page)
	if content := testContent(page); !strings.HasPrefix(content,
		"q\n10 792 m\n30 792 l\n30 772 l\n10 772 l\nh\nW\nn\n") {
		t.Errorf("content %q", content)
	}
	// Each viewport clips, and an overflow is not inherited.
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><svg width="50" height="50"><svg width="20" height="20">`+
			`<rect width="5" height="5"/></svg></svg></svg>`); strings.Count(content, "h\nW\nn\n") != 2 {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><svg width="50" height="50" overflow="visible"><svg width="20" height="20">`+
			`<rect width="5" height="5"/></svg></svg></svg>`); strings.Count(content, "h\nW\nn\n") != 1 {
		t.Errorf("content %q", content)
	}
	// Overflow, as an attribute, in a style and in rules; hidden and scroll clip.
	for _, overflow := range []string{`overflow="visible"`, `overflow="auto"`, `overflow="VISIBLE"`,
		`style="overflow: visible"`, `class="o"`} {
		if content := testDrawSVG(t,
			`<svg width="100" height="100"><style>.o { overflow: visible }</style>`+
				`<symbol id="s" `+overflow+`><rect width="500" height="5"/></symbol><use href="#s"/>`+
				`</svg>`); strings.Contains(content, "h\nW\nn\n") {
			t.Errorf("%s content %q", overflow, content)
		}
	}
	for _, overflow := range []string{`overflow="hidden"`, `overflow="scroll"`} {
		if content := testDrawSVG(t,
			`<svg width="100" height="100">`+
				`<svg width="5" height="5" `+overflow+`><rect width="5" height="5"/></svg>`+
				`</svg>`); !strings.Contains(content, "h\nW\nn\n") {
			t.Errorf("%s content %q", overflow, content)
		}
	}
	// A viewport of no known size clips nothing, and one of no size hides.
	if content := testDrawSVG(t, `<svg><svg x="1"><rect width="5" height="5"/></svg></svg>`); strings.Contains(content,
		"W\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><svg width="0"><rect width="5" height="5"/></svg></svg>`); content != "" {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageThePaintOrderOfAShapeIsDrawn(t *testing.T) {
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="red" stroke="blue" paint-order="stroke"/>`+
			`</svg>`); !strings.Contains(content, "S\n1 0 0 rg\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100">`+
			`<path d="M0 0 L10 0 L10 10 Z" fill="red" stroke="blue" style="paint-order: stroke fill markers"/>`+
			`</svg>`); !strings.Contains(content, "S\n1 0 0 rg\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="red" stroke="blue" />`+
			`</svg>`); !strings.HasSuffix(content, "h\nB\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100">`+
			`<path d="M0 0 L10 0 L10 10 Z" fill="red" stroke="blue" paint-order="fill stroke"/>`+
			`</svg>`); !strings.HasSuffix(content, "h\nB\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="red" stroke="blue" paint-order="normal"/>`+
			`</svg>`); !strings.HasSuffix(content, "h\nB\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageTheMiterLimitOfAStrokeIsWritten(t *testing.T) {
	if content := testDrawSVGUncut(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="none" stroke="red" />`+
			`</svg>`); !strings.HasPrefix(content, "q\n4 M\n1 0 0 RG\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVGUncut(t,
		`<svg width="100" height="100">`+
			`<path d="M0 0 L10 0 L10 10 Z" fill="none" stroke="red" stroke-miterlimit="2.5"/>`+
			`</svg>`); !strings.HasPrefix(content, "q\n2.5 M\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVGUncut(t,
		`<svg width="100" height="100">`+
			`<path d="M0 0 L10 0 L10 10 Z" fill="none" stroke="red" style="stroke-miterlimit:1"/>`+
			`</svg>`); !strings.HasPrefix(content, "q\n1 M\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVGUncut(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="none" stroke="red" stroke-miterlimit="10"/>`+
			`</svg>`); !strings.HasPrefix(content, "q\n10 M\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVGUncut(t,
		`<svg width="100" height="100">`+
			`<path d="M0 0 L10 0 L10 10 Z" fill="none" stroke="red" stroke-miterlimit="0.5"/>`+
			`</svg>`); !strings.HasPrefix(content, "q\n4 M\n1 0 0 RG\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVGUncut(t,
		`<svg width="100" height="100">`+
			`<path d="M0 0 L10 0 L10 10 Z" fill="none" stroke="red" stroke-miterlimit="1e30"/>`+
			`</svg>`); !strings.HasPrefix(content, "q\n4 M\n1 0 0 RG\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVGUncut(t,
		`<svg width="100" height="100"><g fill="none" stroke="red"><path d="M0 0 L10 0 L10 10 Z"/>`+
			`<path d="M0 0 L9 0 L9 9 Z"/></g></svg>`); strings.Count(content, " M\n") != 1 {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVGUncut(t,
		`<svg width="100" height="100">`+
			`<path d="M0 0 L10 0 L10 10 Z" fill="none" stroke="red" stroke-linejoin="round"/>`+
			`</svg>`); strings.Contains(content, " M\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVGUncut(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z"/></svg>`); strings.Contains(content, " M\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVGUncut(t,
		`<svg width="100" height="100"><text x="1" y="50" stroke="red">a</text></svg>`); !strings.HasPrefix(content,
		"q\n4 M\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVGUncut(t,
		`<svg width="100" height="100"><text x="1" y="50" stroke="red" stroke-miterlimit="3">a</text>`+
			`</svg>`); !strings.Contains(content, "3 M\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVGUncut(t,
		`<svg width="100" height="100"><text x="1" y="50">a</text></svg>`); strings.Contains(content, " M\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageADashOffsetBelowZeroIsWrittenInsideThePattern(t *testing.T) {
	if content := testDrawSVG(t,
		`<svg width="100" height="100">`+
			`<path d="M0 10 L100 10" stroke="red" stroke-dasharray="4 2" stroke-dashoffset="-1"/>`+
			`</svg>`); !strings.Contains(content, "[4 2] 5 d\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100">`+
			`<path d="M0 10 L100 10" stroke="red" stroke-dasharray="4 2" stroke-dashoffset="-7"/>`+
			`</svg>`); !strings.Contains(content, "[4 2] 5 d\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100">`+
			`<path d="M0 10 L100 10" stroke="red" stroke-dasharray="4 2" stroke-dashoffset="-6"/>`+
			`</svg>`); !strings.Contains(content, "[4 2] 0 d\n") {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100">`+
			`<path d="M0 10 L100 10" stroke="red" stroke-dasharray="4 2" stroke-dashoffset="7"/>`+
			`</svg>`); !strings.Contains(content, "[4 2] 7 d\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageHugeDashesAndClipPathsSkipThePath(t *testing.T) {
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 10 L100 10" stroke="red" stroke-dasharray="1e30 1"/>`+
			`</svg>`); content != "" {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100">`+
			`<path d="M0 10 L100 10" stroke="red" stroke-dasharray="4 2" stroke-dashoffset="1e30"/>`+
			`</svg>`); content != "" {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100">`+
			`<path d="M0 10 L100 10" stroke="red" stroke-dasharray="1e30 1e30" stroke-dashoffset="-1"/>`+
			`</svg>`); content != "" {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><clipPath id="c"><rect width="1e30" height="5"/></clipPath>`+
			`<rect width="5" height="5" clip-path="url(#c)"/></svg>`); content != "" {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><clipPath id="c"><rect width="1e30" height="5"/></clipPath>`+
			`<text x="1" y="50" clip-path="url(#c)">a</text></svg>`); content != "" {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 10 L100 10 L0 20" stroke-dasharray="1e30 1"/>`+
			`</svg>`); !strings.HasPrefix(content, "0 0 0 rg\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageASizeInAUnitWithoutAViewBoxIsInPixels(t *testing.T) {
	if content := testDrawSVG(t,
		`<svg width="75pt" height="75pt"><rect width="100" height="100"/>`+
			`</svg>`); content != "0 0 0 rg\n0 792 m\n75 792 l\n75 717 l\n0 717 l\nf\n" {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="1in" height="1in"><rect width="96" height="96"/>`+
			`</svg>`); content != "0 0 0 rg\n0 792 m\n72 792 l\n72 720 l\n0 720 l\nf\n" {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="10mm" height="10mm"><rect width="37.79" height="37.79"/></svg>`); strings.Contains(content,
		"W\n") {
		t.Errorf("content %q", content)
	}
	if image := testNewSVG(t,
		`<svg width="75pt" height="75pt"><rect width="100" height="100"/></svg>`); image.GetWidth() != 75 ||
		image.GetHeight() != 75 {
		t.Errorf("size %v x %v", image.GetWidth(), image.GetHeight())
	}
	if content := testDrawSVG(t,
		`<svg width="100px" height="100"><rect width="100" height="100"/>`+
			`</svg>`); content != "0 0 0 rg\n0 792 m\n100 792 l\n100 692 l\n0 692 l\nf\n" {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="75pt" height="75pt" viewBox="0 0 10 10"><rect width="10" height="10"/>`+
			`</svg>`); content != "0 0 0 rg\n0 792 m\n75 792 l\n75 717 l\n0 717 l\nf\n" {
		t.Errorf("content %q", content)
	}
	if content := testDrawSVG(t,
		`<svg width="75pt" height="75pt"><rect width="10" height="10" fill="none" stroke="red" stroke-width="4"/>`+
			`</svg>`); !strings.Contains(content, "3 w\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageAViewBoxOfNegativeSizeIsRefused(t *testing.T) {
	if _, err := NewSVGImage(strings.NewReader(`<svg width="10" height="10" viewBox="0 0 -10 10"/>`)); err == nil ||
		!strings.Contains(err.Error(), "have to be above zero") {
		t.Errorf("error %v", err)
	}
	if _, err := NewSVGImage(strings.NewReader(`<svg width="10" height="10" viewBox="0 0 10 -10"/>`)); err == nil ||
		!strings.Contains(err.Error(), "have to be above zero") {
		t.Errorf("error %v", err)
	}
}

func TestSVGImageAHueTooLargeForItsUnitIsNotAColor(t *testing.T) {
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><path d="M0 0 L10 0 L10 10 Z" fill="hsl(1e308turn, 100%, 50%)"/>`+
			`</svg>`); !strings.HasPrefix(content, "0 0 0 rg\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGImageAMarkerClipsToItsViewport(t *testing.T) {
	const head = `<svg width="100" height="100"><style>.o { overflow: visible }</style><marker id="m" `
	const tail = `><rect width="20" height="20"/></marker><path d="M10 10 L20 20" fill="none" marker-end="url(#m)"/>` +
		`</svg>`
	clip := func(x0, y0, x1, y1 string) string {
		return "q\n" + x0 + " " + y0 + " m\n" + x1 + " " + y0 + " l\n" + x1 + " " + y1 + " l\n" + x0 + " " + y1 +
			" l\nh\nW\nn\n"
	}
	for _, test := range []struct{ attributes, clip string }{
		{`markerWidth="4" markerHeight="4" markerUnits="userSpaceOnUse"`, clip("20", "772", "24", "768")},
		// Its size is 3 unless given, in units of the stroke width.
		{``, clip("20", "772", "23", "769")},
		// The reference point goes to the vertex, and the viewport with it.
		{`markerWidth="4" markerHeight="4" refX="1" refY="2"`, clip("19", "774", "23", "770")},
		// A viewBox, which may start anywhere, fitted to the viewport.
		{`markerWidth="5" markerHeight="5" viewBox="0 0 10 10"`, clip("20", "772", "25", "767")},
		{`markerWidth="6" markerHeight="6" viewBox="0 -5 10 10" refX="5"`, clip("17", "775", "23", "769")},
		// The viewport, not the viewBox: the aspect moves one in the other.
		{`markerWidth="20" markerHeight="10" viewBox="0 0 10 10"`, clip("15", "772", "35", "762")},
		{`markerWidth="20" markerHeight="10" viewBox="0 0 10 10" preserveAspectRatio="xMinYMin"`,
			clip("20", "772", "40", "762")},
		{`markerWidth="20" markerHeight="10" viewBox="0 0 10 10" preserveAspectRatio="xMaxYMax"`,
			clip("10", "772", "30", "762")},
		{`markerWidth="20" markerHeight="10" viewBox="0 0 10 10" preserveAspectRatio="none"`,
			clip("20", "772", "40", "762")},
		{`markerWidth="20" markerHeight="10" viewBox="0 0 10 10" preserveAspectRatio="xMidYMid slice"`,
			clip("20", "767", "40", "757")},
		// Hidden and scroll clip, in an attribute and a style.
		{`markerWidth="4" markerHeight="4" overflow="hidden"`, clip("20", "772", "24", "768")},
		{`markerWidth="4" markerHeight="4" style="overflow: scroll"`, clip("20", "772", "24", "768")},
	} {
		if content := testDrawSVG(t, head+test.attributes+tail); !strings.HasPrefix(content, test.clip) {
			t.Errorf("%s content %q", test.attributes, content)
		}
	}
	for _, attributes := range []string{`overflow="visible"`, `overflow="auto"`, `style="overflow: visible"`,
		`class="o"`} {
		if content := testDrawSVG(t, head+attributes+tail); strings.Contains(content, "W\n") ||
			!strings.Contains(content, "f\n") {
			t.Errorf("%s content %q", attributes, content)
		}
	}
	// Turned with the path, and the rectangle with it.
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><marker id="m" markerWidth="4" markerHeight="2" orient="auto">`+
			`<rect width="20" height="20"/></marker><path d="M20 10 L20 20" fill="none" marker-end="url(#m)"/>`+
			`</svg>`); !strings.HasPrefix(content, "q\n20 772 m\n20 768 l\n18 768 l\n18 772 l\nh\nW\nn\n") {
		t.Errorf("content %q", content)
	}
	// The clip is on the marker, what is in it stays in it, and each is clipped.
	if content := testDrawSVG(t,
		`<svg width="100" height="100"><marker id="m" markerWidth="4" markerHeight="4"><rect width="20" height="20"/>`+
			`<rect width="30" height="30"/></marker>`+
			`<path d="M10 10 L20 20 L30 20" fill="none" marker-mid="url(#m)" marker-end="url(#m)"/>`+
			`</svg>`); strings.Count(content, "h\nW\nn\n") != 4 {
		t.Errorf("content %q", content)
	}
	// A size of nothing draws nothing, with a viewBox or without.
	for _, attributes := range []string{`markerWidth="0"`, `markerHeight="0"`, `markerWidth="0" overflow="visible"`,
		`markerHeight="0" viewBox="0 0 10 10"`} {
		if content := testDrawSVG(t, head+attributes+tail); content != "" {
			t.Errorf("%s content %q", attributes, content)
		}
	}
}

func TestSVGImageAnOverflowOfInheritTakesThatOfTheParent(t *testing.T) {
	const clips = "h\nW\nn\n"
	const inner = `<svg width="20" height="20" overflow="inherit"><rect width="50" height="50"/></svg>`
	for _, test := range []struct {
		svg   string
		clips int
	}{
		{`<g overflow="visible">` + inner + `</g>`, 0},
		{`<g overflow="auto">` + inner + `</g>`, 0},
		{`<g overflow="hidden">` + inner + `</g>`, 1},
		{`<g overflow="scroll">` + inner + `</g>`, 1},
		// A group's own overflow is visible, unless given.
		{`<g>` + inner + `</g>`, 0},
		{inner, 0},
		// That of a nested svg is hidden, which clips it too, unless given.
		{`<svg width="50" height="50">` + inner + `</svg>`, 2},
		{`<svg width="50" height="50" overflow="visible">` + inner + `</svg>`, 0},
		{`<svg width="50" height="50" overflow="auto">` + inner + `</svg>`, 0},
		// Up the chain, which inherit passes on.
		{`<g overflow="visible"><g overflow="inherit">` + inner + `</g></g>`, 0},
		{`<g overflow="hidden"><g overflow="inherit">` + inner + `</g></g>`, 1},
		{`<g overflow="visible"><g>` + inner + `</g></g>`, 0},
		{`<g overflow="hidden"><g>` + inner + `</g></g>`, 0},
		// In a style and in rules; the last of them counts.
		{`<g overflow="visible"><svg width="20" height="20" style="overflow: inherit"><rect width="50" height="50"/>` +
			`</svg></g>`, 0},
		{`<style>.o { overflow: inherit }</style><g overflow="visible"><svg width="20" height="20" class="o">` +
			`<rect width="50" height="50"/></svg></g>`, 0},
		{`<g overflow="visible"><svg width="20" height="20" overflow="INHERIT"><rect width="50" height="50"/></svg>` +
			`</g>`, 0},
		{`<g overflow="visible"><svg width="20" height="20" overflow="inherit" style="overflow: hidden">` +
			`<rect width="50" height="50"/></svg></g>`, 1},
		{`<g overflow="visible"><svg width="20" height="20" overflow="hidden" style="overflow: inherit">` +
			`<rect width="50" height="50"/></svg></g>`, 0},
		// A symbol takes it from the use element.
		{`<symbol id="s" overflow="inherit"><rect width="500" height="5"/></symbol><use href="#s" overflow="visible"/>`,
			0},
		{`<symbol id="s" overflow="inherit"><rect width="500" height="5"/></symbol><use href="#s" overflow="hidden"/>`,
			1},
		{`<symbol id="s" overflow="inherit"><rect width="500" height="5"/></symbol><use href="#s"/>`, 0},
		// A marker takes it from the base it is drawn on: visible.
		{`<marker id="m" overflow="inherit"><rect width="20" height="20"/></marker>` +
			`<path d="M0 0 L9 9" fill="none" marker-end="url(#m)"/>`, 0},
	} {
		content := testDrawSVG(t, `<svg width="100" height="100">`+test.svg+`</svg>`)
		if strings.Count(content, clips) != test.clips || !strings.Contains(content, "f\n") {
			t.Errorf("%s content %q", test.svg, content)
		}
	}
}

func TestSVGImageAnyElementHonorsTheSystemLanguage(t *testing.T) {
	const svg, end = `<svg width="100" height="100">`, `</svg>`
	const rect = `<rect width="5" height="5"/>`
	const de, en = `systemLanguage="de"`, `systemLanguage="en"`
	drawn := func(body, language string) string {
		return testDrawSVGInLanguage(t, svg+body+end, language)
	}
	// The rule of a switch: the primary subtag of the language of the PDF, en
	// when it has none, and an empty systemLanguage matches none.
	for _, test := range []struct {
		value, language string
		want            bool
	}{
		{"de", "de", true}, {"de", "de-AT", true}, {"de-CH", "de", true}, {"DE", "de", true},
		{"fr, de", "de", true}, {"de", "", false}, {"en", "", true}, {"en-GB", "en-US", true},
		{"de", "en", false}, {"", "en", false}, {"", "", false}, {" , ", "de", false},
	} {
		content := drawn(`<rect width="5" height="5" systemLanguage="`+test.value+`"/>`, test.language)
		if (content != "") != test.want {
			t.Errorf("%q in %q: content %q", test.value, test.language, content)
		}
	}
	// The element and what is in it, in every kind of element that draws, and
	// through what is around it.
	for _, body := range []string{
		`<g ` + de + `>` + rect + `</g>`,
		`<g ` + de + `><g><g>` + rect + `</g></g></g>`,
		`<a ` + de + ` href="https://example.com">` + rect + `</a>`,
		`<svg ` + de + ` width="50" height="50">` + rect + `</svg>`,
		`<circle ` + de + ` r="5"/>`,
		`<ellipse ` + de + ` rx="5" ry="5"/>`,
		`<line ` + de + ` x2="5" y2="5" stroke="black"/>`,
		`<path ` + de + ` d="M0 0 L5 5 L0 5 Z"/>`,
		`<polygon ` + de + ` points="0,0 5,5 0,5"/>`,
		`<polyline ` + de + ` points="0,0 5,5 0,5"/>`,
		`<text ` + de + ` y="10">a</text>`,
		`<rect id="r" ` + de + ` width="5" height="5"/><use href="#r"/>`,
		`<defs><rect id="r" width="5" height="5"/></defs><use ` + de + ` href="#r"/>`,
		`<defs><rect id="r" ` + de + ` width="5" height="5"/></defs><use href="#r"/>`,
		`<symbol id="s" ` + de + ` viewBox="0 0 5 5">` + rect + `</symbol><use href="#s"/>`,
		`<symbol id="s" viewBox="0 0 5 5"><g ` + de + `>` + rect + `</g></symbol><use href="#s"/>`,
		`<marker id="m" ` + de + `>` + rect + `</marker><path d="M0 0 L9 9" fill="none" marker-end="url(#m)"/>`,
		`<marker id="m"><rect ` + de +
			` width="5" height="5"/></marker><path d="M0 0 L9 9" fill="none" marker-end="url(#m)"/>`,
		`<marker id="m">` + rect + `</marker><path ` + de + ` d="M0 0 L9 9" fill="none" marker-end="url(#m)"/>`,
		`<switch ` + de + `>` + rect + `</switch>`,
		`<switch ` + de + `><rect ` + en + ` width="5" height="5"/>` + rect + `</switch>`,
		`<switch><g ` + en + `><rect ` + de + ` width="5" height="5"/></g></switch>`,
	} {
		if content := drawn(body, "en"); content != "" {
			t.Errorf("%s: content %q", body, content)
		}
		if content := drawn(body, "de"); content == "" && !strings.Contains(body, en) {
			t.Errorf("%s: nothing in de", body)
		}
	}
	// A template is not drawn for matching, and what matches beside it is.
	if content := drawn(`<defs `+en+`>`+rect+`</defs>`, "en"); content != "" {
		t.Errorf("content %q", content)
	}
	if content := drawn(`<rect `+de+` width="5" height="5" fill="red"/><rect `+en+` width="5" height="5" fill="lime"/>`,
		"en"); strings.Contains(content, "1 0 0 rg") || strings.Count(content, " rg\n") != 1 {
		t.Errorf("content %q", content)
	}
	// One image, drawn in the language of each PDF.
	image := testNewSVG(t,
		svg+`<g `+de+`><rect width="5" height="5" fill="red"/></g>`+
			`<g `+en+`><rect width="5" height="5" fill="blue"/></g>`+end)
	for _, test := range []struct{ language, color string }{{"de", "1 0 0 rg"}, {"en", "0 0 1 rg"},
		{"de", "1 0 0 rg"}} {
		pdf := testNewPDF()
		pdf.SetLanguage(test.language)
		page := NewPage(pdf, letter.Portrait())
		image.DrawOn(page)
		if content := testContent(page); !strings.Contains(content, test.color) ||
			strings.Count(content, " rg\n") != 1 {
			t.Errorf("language %q content %q", test.language, content)
		}
	}
	// What is not drawn leaves no cut for itself.
	if content := drawn(`<path `+de+` d="M0 0 L900 900" stroke="blue"/>`+rect, "en"); strings.Contains(content, "W\n") {
		t.Errorf("content %q", content)
	}
	// The limits count what is read: the language is known when it is drawn.
	nested := strings.Repeat(`<g `+de+`>`, maxSVGDepth+1) + strings.Repeat(`</g>`, maxSVGDepth+1)
	if _, err := NewSVGImage(strings.NewReader(svg + nested + end)); err == nil {
		t.Error("no error for elements nested too deep")
	}
}

func TestSVGImageATextWithALanguageFades(t *testing.T) {
	for _, svg := range []string{
		`<text y="20" opacity="0.5">a<tspan systemLanguage="en">b</tspan></text>`,
		`<g opacity="0.5"><text y="20">a<tspan systemLanguage="en">b</tspan></text></g>`,
	} {
		content := testDrawSVGInLanguage(t, `<svg width="100" height="50">`+svg+`</svg>`, "en")
		if !strings.Contains(content, " gs\n") {
			t.Errorf("%s: %q", svg, content)
		}
	}
}

func TestSVGImageATspanHonorsTheSystemLanguage(t *testing.T) {
	const de, en = `systemLanguage="de"`, `systemLanguage="en"`
	text := func(body string) string {
		return `<svg width="200" height="100">` + body + `</svg>`
	}
	for _, test := range []struct{ svg, same string }{
		// What it would have started at goes to the next that is drawn.
		{`<text x="10" y="20"><tspan ` + de + `>Hallo</tspan><tspan ` + en + `>Hello</tspan></text>`,
			`<text x="10" y="20">Hello</text>`},
		// Its own place goes with it.
		{`<text x="10" y="20"><tspan ` + de + ` x="50" y="60" dx="3" dy="4">Hallo</tspan><tspan ` + en +
			`>Hello</tspan></text>`, `<text x="10" y="20">Hello</text>`},
		{`<text x="10" y="20"><tspan ` + de + ` x="50">Hallo</tspan>Hello</text>`, `<text x="10" y="20">Hello</text>`},
		// A place of its own in the run after it stays.
		{`<text y="20"><tspan ` + de + ` x="50">Hallo</tspan><tspan x="70">Hello</tspan></text>`,
			`<text y="20" x="70">Hello</text>`},
		{`<text x="10" y="20" dx="2"><tspan ` + de + `>Hallo</tspan><tspan dx="3">Hello</tspan></text>`,
			`<text x="10" y="20" dx="3">Hello</text>`},
		// Spaces collapse among what is drawn.
		{`<text x="10" y="20"> <tspan ` + de + `>Hallo</tspan> <tspan ` + en + `>Hello</tspan> </text>`,
			`<text x="10" y="20">Hello</text>`},
		{`<text x="10" y="20">Hello <tspan ` + de + `>Welt</tspan> <tspan ` + de + `>x</tspan></text>`,
			`<text x="10" y="20">Hello</text>`},
		{`<text x="10" y="20">a<tspan ` + de + `> b</tspan> c</text>`, `<text x="10" y="20">a<tspan> c</tspan></text>`},
		// In a tspan, and what is in it.
		{`<text x="10" y="20"><tspan ` + de + ` x="50"><tspan x="60">Hallo</tspan></tspan><tspan>Hello</tspan></text>`,
			`<text x="10" y="20">Hello</text>`},
		{`<text x="10" y="20"><tspan ` + en + `>He<tspan ` + de + `>xx</tspan>llo</tspan></text>`,
			`<text x="10" y="20">He<tspan>llo</tspan></text>`},
		// In an a, as a text has them, and of a used text.
		{`<text x="10" y="20"><a ` + de + `>Hallo</a>Hello</text>`, `<text x="10" y="20">Hello</text>`},
		{`<defs><text id="t" x="10" y="20"><tspan ` + de +
			`>Hallo</tspan><tspan>Hello</tspan></text></defs><use href="#t"/>`, `<text x="10" y="20">Hello</text>`},
		// A text-anchor, of the runs drawn.
		{`<text x="100" y="20" text-anchor="end"><tspan ` + de + `>Hallo</tspan><tspan>Hello</tspan></text>`,
			`<text x="100" y="20" text-anchor="end">Hello</text>`},
	} {
		content := testDrawSVGInLanguage(t, text(test.svg), "en")
		if want := testDrawSVGInLanguage(t, text(test.same), "en"); content != want || content == "" {
			t.Errorf("%s: content %q, not %q", test.svg, content, want)
		}
	}
	// All of it left out: nothing.
	if content := testDrawSVGInLanguage(t, text(`<text x="10" y="20"><tspan `+de+`>Hallo</tspan></text>`),
		"en"); content != "" {
		t.Errorf("content %q", content)
	}
	// One image, in the language of each PDF, each drawing it as read.
	image := testNewSVG(t, text(
		`<text x="10" y="20"> <tspan `+de+` dx="7">Hallo</tspan> <tspan `+en+`>Hello</tspan> </text>`))
	for _, test := range []struct{ language, same string }{
		{"en", `<text x="10" y="20">Hello</text>`}, {"de", `<text x="17" y="20">Hallo</text>`},
		{"en", `<text x="10" y="20">Hello</text>`},
	} {
		pdf := testNewPDF()
		pdf.SetLanguage(test.language)
		page := NewPage(pdf, letter.Portrait())
		image.SetLocation(0, 0)
		image.DrawOn(page)
		if content, want := testContent(page), testDrawSVGInLanguage(t, text(test.same),
			test.language); content != want {
			t.Errorf("language %q content %q, not %q", test.language, content, want)
		}
	}
	// A clipPath reads its shapes and texts with no language.
	if content := testDrawSVGInLanguage(t, text(
		`<clipPath id="c"><text y="20"><tspan `+de+`>Hallo</tspan></text></clipPath>`+
			`<rect width="50" height="50" clip-path="url(#c)"/>`), "en"); content == "" {
		t.Errorf("content %q", content)
	}
}

// A relative size is of the parent, whichever declarations came first: they
// compounded, to 128 for 2em three times.
func TestSVGAFontSizeRepeatedOnAnElementIsNotCompounded(t *testing.T) {
	state, err := elementState(newSVGState(), nil, newSVGStyleSheet(nil), nil,
		map[string]string{"font-size": "2em", "style": "font-size:2em;font-weight:bolder", "font-weight": "bolder"},
		[]string{"font-size", "font-weight"})
	if err != nil {
		t.Fatal(err)
	}
	if state.fontSize != 32 || state.fontWeight != 700 {
		t.Errorf("the size is %v and the weight %d", state.fontSize, state.fontWeight)
	}
}

// The dash, cap and join of the page are not those of an SVG, and are back after it.
func TestSVGImageDrawsWithTheStrokeOfSVGNotThatOfThePage(t *testing.T) {
	svg := `<svg viewBox="0 0 10 10" width="10" height="10"><path stroke="red" d="M0 0L5 5"/></svg>`
	pdf := testNewPDF()
	page := NewPage(pdf, testLetterPortrait())
	testNewSVG(t, svg).DrawOn(page)
	if strings.Contains(string(page.buf), "[] 0 d") {
		t.Error("a page with the defaults has them written again")
	}
	page = NewPage(pdf, testLetterPortrait())
	page.SetStrokeDashPattern("[3 3] 0")
	page.SetLineCapStyle(capstyle.Round)
	page.SetLineJoinStyle(joinstyle.Round)
	testNewSVG(t, svg).DrawOn(page)
	if !strings.Contains(string(page.buf), "q\n[] 0 d\n0 J\n0 j\n") {
		t.Errorf("the page has %q", page.buf)
	}
	if page.strokeDashPattern != "[3 3] 0" || page.lineCapStyle != capstyle.Round ||
		page.lineJoinStyle != joinstyle.Round {
		t.Error("the state of the page is not back")
	}
}

// The first run of a chunk, spaces that collapsed to nothing, does not choose
// the anchor: the tspan after it does.
func TestSVGTheAnchorOfAChunkIsThatOfItsFirstText(t *testing.T) {
	text := &svgText{runs: []*svgTextRun{{anchor: 0}, {text: "y", anchor: 2, width: 10, px: 100}}}
	text.anchor(0, 2)
	if text.runs[1].px != 90 {
		t.Errorf("the run is at %v", text.runs[1].px)
	}
	// A run with text but no width, of a font-size of 0, is the first text
	text = &svgText{runs: []*svgTextRun{{text: "x", anchor: 0}, {text: "y", anchor: 1, width: 10, px: 100}}}
	text.anchor(0, 2)
	if text.runs[1].px != 100 {
		t.Errorf("the run is at %v", text.runs[1].px)
	}
}

// inherit is the parent's size and weight, not what the element gave before it:
// 40, a weight of 700.
func TestSVGInheritIsOfTheParent(t *testing.T) {
	parent := newSVGState()
	parent.fontSize = 16
	state, err := elementState(parent, nil, newSVGStyleSheet(nil), nil,
		map[string]string{"font-size": "40", "font-weight": "bold", "style": "font-size:inherit;font-weight:inherit"},
		[]string{"font-size", "font-weight"})
	if err != nil {
		t.Fatal(err)
	}
	if state.fontSize != 16 || state.fontWeight != 400 {
		t.Errorf("the size is %v and the weight %d", state.fontSize, state.fontWeight)
	}
}

// SVG text in a font and a size of text drawn before, rounded, writes its size
// whole: the Tf of 0.13 was kept for it.
func TestSVGTextInTheFontOfTextBeforeHasItsOwnSize(t *testing.T) {
	pdf := testNewPDF()
	page := NewPage(pdf, testLetterPortrait())
	font := NewCoreFont(pdf, corefont.Helvetica())
	page.setTextFont(font, 0.125)
	page.setPreciseTextFont(font, 0.125)
	page.setPreciseTextFont(font, 0.125)
	if got := strings.Count(string(page.buf), " Tf\n"); got != 2 || !strings.Contains(string(page.buf), " 0.125 Tf\n") {
		t.Errorf("the page has %q", page.buf)
	}
}

// The review of 16 November 2026

func TestSVGEachSetOfASmoothCurveReflectsTheControlPointOfTheOneBefore(t *testing.T) {
	// Each set of numbers of an S or a T is another S or T (SVG 1.1 sections
	// 8.3.6 and 8.3.7): written once or twice, they draw the same curves.
	for _, pair := range [][2]string{
		{"M0 0 C 0 10 10 10 10 0 S 20 -10 20 0 30 10 30 0", "M0 0 C 0 10 10 10 10 0 S 20 -10 20 0 S 30 10 30 0"},
		{"M0 0 Q 5 10 10 0 T 20 0 30 0", "M0 0 Q 5 10 10 0 T 20 0 T 30 0"},
		{"M2 12 s4.48 10 10 10 10-4.48 10-10", "M2 12 s4.48 10 10 10 s10-4.48 10-10"},
	} {
		once, err := toPDF(newSVGParser().getOperations(pair[0]))
		if err != nil {
			t.Fatal(err)
		}
		twice, err := toPDF(newSVGParser().getOperations(pair[1]))
		if err != nil {
			t.Fatal(err)
		}
		if len(once) != len(twice) {
			t.Fatalf("%s: %d and %d operations", pair[0], len(once), len(twice))
		}
		for i := range once {
			a, b := *once[i], *twice[i]
			if a.x1 != b.x1 || a.y1 != b.y1 || a.x2 != b.x2 || a.y2 != b.y2 || a.x != b.x || a.y != b.y {
				t.Errorf("%s: operation %d is %v and %v", pair[0], i, a, b)
			}
		}
	}
	operations, err := toPDF(newSVGParser().getOperations("M0 0 C 0 10 10 10 10 0 S 20 -10 20 0 30 10 30 0"))
	if err != nil {
		t.Fatal(err)
	}
	last := operations[len(operations)-1]
	if last.x1 != 20 || last.y1 != 10 { // The reflection of 20,-10 through 20,0
		t.Errorf("first control point %v,%v", last.x1, last.y1)
	}
	// The Material circle icon: the third curve starts out of the reflection
	// of the second control point of the one before, 6.48,22 through 12,22.
	operations, err = toPDF(newSVGParser().getOperations(
		"M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2z"))
	if err != nil {
		t.Fatal(err)
	}
	if third := operations[3]; third.x1 != 17.52 || third.y1 != 22 {
		t.Errorf("third curve %v", *third)
	}
}

func TestSVGTheAttributesReadAgainAreLimited(t *testing.T) {
	// 10,000 characters, read again for each of 2,500 elements
	attributes := ""
	for i := 0; i < 20; i++ {
		attributes += ` a` + strconv.Itoa(i) + `="` + strings.Repeat("x", 494) + `"`
	}
	for name, svg := range map[string]string{
		"uses of a group": `<svg width="10" height="10"><defs><g id="t"` + attributes + `/></defs>` +
			strings.Repeat(`<use href="#t"/>`, 2500) + `</svg>`,
		"uses of a text": `<svg width="10" height="10"><defs><text id="t">a<tspan` + attributes + `/></text></defs>` +
			strings.Repeat(`<use href="#t"/>`, 2500) + `</svg>`,
		"elements clipped": `<svg width="10" height="10"><clipPath id="c"><rect width="1" height="1"` + attributes +
			`/></clipPath>` + strings.Repeat(`<g clip-path="url(#c)"/>`, 2500) + `</svg>`,
		"markers": `<svg width="10" height="10"><marker id="m"` + attributes + `/>` +
			`<path d="M0 0` + strings.Repeat(" L1 1", 2500) + `" stroke="red" marker-mid="url(#m)"/></svg>`,
	} {
		_, err := NewSVGImage(strings.NewReader(svg))
		if err == nil || !strings.Contains(err.Error(), "characters of attributes") {
			t.Errorf("%s: %v", name, err)
		}
	}
	testNewSVG(t, `<svg width="10" height="10"><defs><g id="t"`+attributes+`/></defs>`+
		strings.Repeat(`<use href="#t"/>`, 100)+`</svg>`)
}

func TestSVGATextOfAFontSizeAPDFCannotHoldIsNotDrawn(t *testing.T) {
	for _, svg := range []string{
		`<svg width="200" height="200" viewBox="0 0 100 100"><text y="10" font-size="3e38">x</text>` +
			`<rect width="5" height="5"/></svg>`,
		`<svg width="200" height="200" viewBox="0 0 100 100"><clipPath id="c"><text y="10" font-size="3e38">x</text>` +
			`</clipPath><text y="10" clip-path="url(#c)">x</text><rect width="5" height="5"/></svg>`,
	} {
		page := testNewPage()
		image := testNewSVG(t, svg)
		image.DrawOn(page)
		content := testContent(page)
		if page.pdf.err != nil {
			t.Errorf("%v", page.pdf.err)
		}
		if strings.Contains(content, "Tf") || !strings.Contains(content, "\nf\n") { // The rect is drawn
			t.Errorf("content %q", content)
		}
	}
}

func TestSVGMarkersAreAtTheVerticesOfThePathData(t *testing.T) {
	vertices := func(d string) [][3]float64 {
		state := newSVGState()
		return svgVertices(shapeOperations("path", map[string]string{"d": d}, &state))
	}
	// An arc is one segment, however many curves draw it.
	if v := vertices("M10 50 A40 40 0 0 1 90 50 L 90 90"); len(v) != 3 || v[1][0] != 90 || v[1][1] != 50 {
		t.Errorf("vertices %v", v)
	}
	// A command after Z goes on from the vertex Z ends at, once, which is
	// turned halfway between the Z and the command.
	v := vertices("M0 0 L10 0 L10 10 Z L0 20")
	if len(v) != 5 || v[3][0] != 0 || v[3][1] != 0 || math.Abs(v[3][2]-157.5) > 1e-9 {
		t.Errorf("vertices %v", v)
	}
	content := testDrawSVG(t, `<svg width="100" height="100" viewBox="0 0 100 100"><marker id="m" markerWidth="2" `+
		`markerHeight="2" refX="1" refY="1" markerUnits="userSpaceOnUse"><rect width="2" height="2" fill="red"/>`+
		`</marker><path fill="none" stroke="black" d="M10 50 A40 40 0 0 1 90 50 L 90 90" marker-mid="url(#m)"/></svg>`)
	if strings.Count(content, "\nf\n") != 1 || strings.Contains(content, "\n49 783 m\n") {
		t.Errorf("content %q", content)
	}
}

func TestSVGAnIdNamesTheFirstElementInTheOrderOfTheDocument(t *testing.T) {
	content := testDrawSVG(t,
		`<svg width="100" height="100"><defs><g><rect id="a" width="10" height="10" fill="red"/></g>`+
			`<rect id="a" width="10" height="10" fill="blue"/></defs><use href="#a"/></svg>`)
	if !strings.Contains(content, "1 0 0 rg") || strings.Contains(content, "0 0 1 rg") {
		t.Errorf("content %q", content)
	}
}

func TestSVGAUseOfAnElementItIsInIsNotDrawn(t *testing.T) {
	for _, svg := range []string{
		`<svg width="100" height="100"><g id="a"><rect width="5" height="5"/><use href="#a" x="10"/></g></svg>`,
		`<svg width="100" height="100"><g id="a"><rect width="5" height="5"/><use href="#b" x="10"/></g>` +
			`<defs><g id="b"><use href="#a" x="10"/></g></defs></svg>`,
	} {
		if content := testDrawSVG(t, svg); strings.Count(content, "\nf\n") != 1 {
			t.Errorf("content %q", content)
		}
	}
}

func TestSVGImageFromFileReadsNoMoreThanTheLimit(t *testing.T) {
	path := t.TempDir() + "/big.svg"
	file, err := os.Create(path)
	if err != nil {
		t.Fatal(err)
	}
	if err := file.Truncate(300 << 20); err != nil {
		t.Fatal(err)
	}
	file.Close()
	var before, after runtime.MemStats
	runtime.ReadMemStats(&before)
	_, err = NewSVGImageFromFile(path)
	runtime.ReadMemStats(&after)
	if err == nil || !strings.Contains(err.Error(), "20 MB") {
		t.Errorf("%v", err)
	}
	if read := after.TotalAlloc - before.TotalAlloc; read > 100<<20 {
		t.Errorf("%d MB allocated", read>>20)
	}
}

func TestSVGPathDataIsReadOneOperationAtATime(t *testing.T) {
	// toPDF converts each operation before the next is read, so that the
	// operations read are not all kept.
	read := 0
	for op := range newSVGParser().getOperations("M0 0 L1 1 L2 2 L3 3") {
		read++
		if op.cmd != 'M' || len(op.args) != 2 {
			t.Errorf("%c %v", op.cmd, op.args)
		}
		break
	}
	if read != 1 {
		t.Errorf("%d read", read)
	}
}

// The review of 16 November 2026, after its fixes

func TestSVGPathDataUsedAgainCountsAQuarterOfItsCharacters(t *testing.T) {
	// A symbol and a clip path of 1,000 curves, 62,000 characters, used 350
	// times: 350,000 operations, which maxSVGOperations holds, and 21,700,000
	// characters, which counted whole were more than maxSVGAttributeText.
	var d strings.Builder
	d.WriteString("M0.123456 0.123456")
	for i := 0; i < 1000; i++ {
		for j := 0; j < 6; j++ {
			if j == 0 {
				d.WriteString(" C")
			} else {
				d.WriteString(" ")
			}
			d.WriteString(strconv.Itoa(10+(i*7+j)%90) + ".123456")
		}
	}
	testNewSVG(t, `<svg width="100" height="100"><defs><path id="c" d="`+d.String()+`"/></defs>`+
		strings.Repeat(`<use href="#c" x="1" y="2"/>`, 350)+`</svg>`)
	testNewSVG(t, `<svg width="100" height="100"><clipPath id="c"><path d="`+d.String()+`"/></clipPath>`+
		strings.Repeat(`<rect width="10" height="10" clip-path="url(#c)"/>`, 350)+`</svg>`)
	// Path data of few operations and many characters is counted.
	_, err := NewSVGImage(strings.NewReader(`<svg width="10" height="10"><defs><path id="p" d="M0 0` +
		strings.Repeat(" ", 1000000) + `L1 1"/></defs>` + strings.Repeat(`<use href="#p"/>`, 100) + `</svg>`))
	if err == nil || !strings.Contains(err.Error(), "characters of attributes") {
		t.Errorf("%v", err)
	}
}

func TestSVGTextEachOfXAndDxIsOfTheElementClosestToTheCharacter(t *testing.T) {
	text := func(body string) string {
		return `<svg width="200" height="100">` + body + `</svg>`
	}
	for _, test := range []struct{ svg, same string }{
		// The x of a tspan keeps the dx of the text, as a browser draws it.
		{`<text x="10" y="50" dx="5"><tspan x="20">A</tspan></text>`, `<text x="25" y="50">A</text>`},
		{`<text x="10" y="50" dy="5"><tspan y="20">A</tspan></text>`, `<text x="10" y="25">A</text>`},
		// The dx of a tspan replaces that of the text.
		{`<text x="10" y="50" dx="5"><tspan dx="3">B</tspan></text>`, `<text x="13" y="50">B</text>`},
		{`<text x="10" y="50" dy="5"><tspan dy="3">B</tspan></text>`, `<text x="10" y="53">B</text>`},
		{`<text x="10" y="50"><tspan dx="5">C</tspan></text>`, `<text x="15" y="50">C</text>`},
	} {
		if content, want := testDrawSVG(t, text(test.svg)), testDrawSVG(t, text(test.same)); content != want ||
			content == "" {
			t.Errorf("%s: content %q, not %q", test.svg, content, want)
		}
	}
}
