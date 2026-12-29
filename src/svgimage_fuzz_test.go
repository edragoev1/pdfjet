// svgimage_fuzz_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bufio"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// The fuzz targets of the SVG images. Any input either makes an image that is
// drawn and written, or fails with a message; see fuzzRun. FuzzSVGImage
// fuzzes whole documents, and FuzzSVGPath the path data, which it writes out
// of numbers no larger than a page, so that a path of them must draw. The
// seeds are the icons of resources/images/svg; go test runs them, and
//
//	go test ./src -run '^$' -fuzz '^FuzzSVGPath$' -fuzztime 5m -fuzzminimizetime 5s
//
// fuzzes. An input that fails is kept in testdata/fuzz, and go test runs it
// from then on.

// fuzzSVGMaxAlloc is more memory than the filters of an SVG take in all: one plane of
// pixels after another, of which few are kept at a time, up to svgMaxFilterWork.
const fuzzSVGMaxAlloc = 2 * 1024 * 1024 * 1024

// FuzzSVGImage fuzzes whole SVG documents.
func FuzzSVGImage(f *testing.F) {
	paths, err := filepath.Glob("../resources/images/svg/*.svg")
	if err != nil || len(paths) == 0 {
		f.Fatal("no SVG icons")
	}
	for _, path := range paths {
		svg, err := os.ReadFile(path)
		if err != nil {
			f.Fatal(err)
		}
		f.Add(string(svg))
	}
	// The commands of a path, the colors and the stroke width, which the
	// icons do not use.
	f.Add(`<svg width="100" height="50" viewBox="0 0 100 50" fill="none" stroke="#ff0000" stroke-width="2">` +
		`<path d="M10 10 H40 V40 L20 30 Z" fill="red"/>` +
		`<path d="m10 10 c5 5 10 10 15 15 s5 5 10 10 q5 5 10 10 t5 5" stroke="none"/>` +
		`<path d="M10 10 A5 5 0 0 1 20 20 a5 5 0 1 0 10 10" fill="#0f0" stroke-width="1.5"/></svg>`)
	// Groups, transforms, the basic shapes, style sheets and style attributes.
	f.Add(`<svg width="100" height="50" viewBox="0 0 200 100" preserveAspectRatio="xMinYMax slice">` +
		`<style>.a{fill:rgb(10%,20,30);stroke:currentColor;stroke-width:2px} .b{opacity:.5}</style>` +
		`<g transform="translate(10,5) rotate(30 5 5) skewX(10)" color="blue" class="a" fill-rule="evenodd">` +
		`<rect x="1" y="2" width="30" height="20" rx="4" class="b"/><circle cx="50" cy="20" r="8"/>` +
		`<ellipse cx="80" cy="20" rx="10" ry="5" style="fill-opacity:0.3;stroke-linecap:round"/>` +
		`<line x1="0" y1="40" x2="90" y2="45" stroke-linejoin="bevel"/>` +
		`<polyline points="0,50 10,60 20,50"/><polygon points="30 50 40 60 50 50"/></g>` +
		`<defs><path d="M0 0 L5 5"/></defs><g display="none"><rect width="5" height="5"/></g></svg>`)
	// Gradients: linear and radial, their units, transforms, spreads, stops
	// and hrefs, and a fill that inherits one.
	f.Add(`<svg width="100" height="100" viewBox="0 0 50 50"><defs>` +
		`<linearGradient id="a" x1="0.2" x2="0.4" y2="0.3" spreadMethod="reflect">` +
		`<stop offset="0" stop-color="red"/><stop offset="50%" stop-color="#0f0" stop-opacity="0.5"/>` +
		`<stop offset="0.5" stop-color="blue"/><stop offset="1" style="stop-color:navy"/></linearGradient>` +
		`<radialGradient id="b" href="#a" cx="20" cy="20" r="15" fx="10" fr="2" gradientUnits="userSpaceOnUse"` +
		` gradientTransform="rotate(20) scale(1 0.5)" spreadMethod="repeat"/></defs>` +
		`<rect x="5" y="5" width="20" height="10" fill="url(#a)"/>` +
		`<g fill="url(#b)" transform="skewX(15)"><circle cx="30" cy="30" r="12"/>` +
		`<path d="M0 40 C10 50 20 30 30 45 Z" fill-rule="evenodd"/></g></svg>`)
	// Masks, of luminosity and of alpha, one in another, their units and their
	// regions, and gradients on a stroke and on a text.
	f.Add(`<svg width="100" height="100" viewBox="0 0 50 50"><linearGradient id="g"><stop stop-color="red"/>` +
		`<stop offset="1" stop-color="blue" stop-opacity="0.2"/></linearGradient>` +
		`<mask id="m" maskUnits="userSpaceOnUse" x="1" y="10%" width="40" height="40"><g mask="url(#n)">` +
		`<rect width="50" height="50" fill="url(#g)"/></g></mask>` +
		`<mask id="n" mask-type="alpha" maskContentUnits="objectBoundingBox"><circle cx=".5" cy=".5" r=".4"/></mask>` +
		`<g mask="url(#m)" stroke="url(#g)" stroke-dasharray="3 1"><path d="M5 5 L40 9 L9 40 Z" mask="url(#n)"/>` +
		`<text x="5" y="30" fill="url(#g)">Text</text></g></svg>`)
	// The selectors of a style sheet, and groups of an opacity.
	f.Add(`<svg width="50" height="50"><style>@media print{g{fill:red}} g > .a, #b rect.a, *{fill:red;opacity:.5}` +
		`stop{stop-color:red}</style><g class="a b" id="b" opacity="0.5"><rect class="a" width="9" height="9"/>` +
		`<g><circle r="9" stroke="blue"/><text y="9">a</text></g></g></svg>`)
	// Patterns, in each other and of a text, and a picture.
	f.Add(`<svg width="50" height="50"><pattern id="p" width=".2" height="9" viewBox="0 0 9 9" ` +
		`patternTransform="rotate(9)"><circle r="4" fill="url(#q) red"/></pattern><pattern id="q" href="#p" x="1" ` +
		`patternUnits="userSpaceOnUse" patternContentUnits="objectBoundingBox"/><rect width="40" height="40" ` +
		`fill="url(#p)" stroke="url(#q)"/><text y="20" fill="url(#p)">a</text><image width="9" height="50%" ` +
		`preserveAspectRatio="xMidYMax slice" href="data:;base64,` + testPictureData + `"/></svg>`)
	// Filters, of steps and of functions, and texts on a path.
	f.Add(`<svg width="50" height="50" color="red"><filter id="f" x="-1" width="3" height="200%"><feDropShadow ` +
		`dx="2" stdDeviation="2 1" flood-color="red" flood-opacity=".5"/><feMorphology in="SourceAlpha" radius="1" ` +
		`operator="dilate"/><feGaussianBlur stdDeviation="1" result="b"/><feComposite in2="SourceAlpha" ` +
		`operator="arithmetic" k2="-1" k3="1"/><feColorMatrix values="0 0 0 0 1 0 0 0 0 0 0 0 0 0 0 0 0 0 9 -.1"/>` +
		`<feMerge><feMergeNode in="b"/><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter>` +
		`<g filter="url(#f)"><circle r="9" cx="20" cy="20" stroke="blue" stroke-dasharray="3 1"/><text y="40" ` +
		`style="filter:blur(1px) drop-shadow(1px 1px)">a</text></g><path id="p" d="M5 5 Q20 40 45 5" fill="none"/>` +
		`<text font-size="9"><textPath href="#p" startOffset="10%" side="right">ab<tspan dy="2">c</tspan></textPath>d` +
		`</text></svg>`)
	// Blend modes, in each other, in a mask, in a pattern and in a filter.
	f.Add(`<svg width="50" height="50"><style>.m{mix-blend-mode:multiply}.i{isolation:isolate}</style><filter id="f">` +
		`<feFlood flood-color="red" result="a"/><feBlend in="SourceGraphic" in2="a" mode="screen"/></filter>` +
		`<pattern id="p" width=".5" height=".5"><circle r="9" class="m"/></pattern><mask id="k"><rect width="40" ` +
		`height="40" fill="#fff" class="m"/></mask><g class="m" filter="url(#f)" mask="url(#k)"><circle r="20" ` +
		`fill="url(#p)" class="m"/><g class="i" opacity=".5"><text y="20" class="m">a</text></g></g></svg>`)
	// The steps of a filter that make a picture.
	f.Add(`<svg width="50" height="50"><filter id="f" primitiveUnits="objectBoundingBox"><feTurbulence ` +
		`baseFrequency=".1 .2" numOctaves="3" seed="2" stitchTiles="stitch" type="fractalNoise" result="n"/>` +
		`<feDisplacementMap in="SourceGraphic" in2="n" scale=".2" xChannelSelector="R"/><feConvolveMatrix order="3 2" ` +
		`kernelMatrix="1 0 1 0 -1 2" divisor="2" bias=".1" edgeMode="wrap" preserveAlpha="true"/><feTile result="t"/>` +
		`<feSpecularLighting surfaceScale="3" specularExponent="9" lighting-color="lime"><feSpotLight x="9" y="9" z="9" ` +
		`pointsAtX="1" limitingConeAngle="30"/></feSpecularLighting><feDiffuseLighting in="t"><feDistantLight ` +
		`azimuth="9" elevation="40"/></feDiffuseLighting><feComposite in2="t" operator="lighter"/><feImage href="#c"/>` +
		`</filter><circle id="c" r="9" cx="20" cy="20" fill="red" filter="url(#f) blur(1px) url(#f)"/></svg>`)
	// The places, the lengths and the lines of texts, and the styles of CSS.
	f.Add(`<!DOCTYPE svg [<!ENTITY e "fill:red">]><svg width="50" height="50" style="background:lime" transform="rotate(9)">` +
		`<style>:root{--a:blue}[id^="t"] tspan{fill:var(--a,red)!important}#r{width:2em;transform:rotate(9deg);` +
		`transform-origin:50% 1px}</style><text id="t" style="&e;" x="1 9 20" dy="9,1" rotate="9 20" textLength="40" ` +
		`lengthAdjust="spacingAndGlyphs" letter-spacing="1" text-decoration="underline">ab <tspan baseline-shift="super" ` +
		`xml:space="preserve" text-decoration="line-through"> cd</tspan></text><rect id="r" height="9"/></svg>`)
	// Clip paths, markers, uneven pens and an SVG in another.
	f.Add(`<svg width="50" height="50"><clipPath id="d"><text y="9">a</text></clipPath><clipPath id="c" clip-path="url(#d)" ` +
		`clipPathUnits="objectBoundingBox"><path clip-rule="evenodd" d="M0 0H1V1H0ZM.2 .2H.8V.8H.2Z"/><circle r=".3"/>` +
		`</clipPath><marker id="m" orient="auto-start-reverse" viewBox="0 0 9 9" refX="50%"><path d="M0 0L9 5" ` +
		`fill="context-stroke"/></marker><g clip-path="url(#c)" transform="scale(3 1)"><path d="M1 9H9L4 20Z" ` +
		`stroke="red" stroke-dasharray="1 2" pathLength="9" marker-mid="url(#m)" marker-start="url(#m)" ` +
		`paint-order="markers stroke"/><path d="M5 5L5 5" stroke-linecap="square" stroke="lime" ` +
		`vector-effect="non-scaling-stroke"/></g><image width="9" height="9" ` +
		`href="data:image/svg+xml,&lt;svg viewBox='0 0 9 9'>&lt;circle r='9'/>&lt;/svg>"/></svg>`)
	f.Fuzz(func(t *testing.T, svg string) {
		fuzzRun(t, len(svg), func() {
			fuzzDrawSVGDocument(t, svg, false)
		})
	})
}

// FuzzSVGPath fuzzes the path data, which it writes from the commands and the
// numbers of the input: every number is a whole number of at most 128, so the
// image is one a page holds and the document must be written. The numbers are
// written twice, plainly and as the formats of the input give them, and the
// two must draw the same picture: a number of path data is the same number
// written 12, 12.0, 1200e-2 or +12, with a comma, a space or nothing before
// it where its sign, its point or the flag of an arc separates it from the
// one before.
func FuzzSVGPath(f *testing.F) {
	f.Add("MLHVQTCSAZ", []byte{1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16}, []byte{0})
	f.Add("mlhvqtcsaz", []byte{0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15}, []byte{1, 2, 3})
	f.Add("MAAAA", []byte{1, 1, 0, 0, 1, 2, 2, 0, 1, 0, 3, 3}, []byte{2})
	f.Add("MLCQ", []byte{5, 6, 7, 8, 9, 10, 11, 12, 13, 14}, []byte{2, 4, 5, 3})
	// The flags of these arcs are written with no separator after them.
	f.Add("MAAA", []byte{1, 1, 4, 4, 0, 0, 1, 20, 20, 4, 4, 0, 1, 0, 30, 30}, []byte{1, 3, 5})
	f.Fuzz(func(t *testing.T, commands string, numbers, formats []byte) {
		plain := fuzzSVGPathData(commands, numbers, nil)
		written := fuzzSVGPathData(commands, numbers, formats)
		fuzzRun(t, len(plain)+len(written), func() {
			content := fuzzDrawSVG(t, plain, true)
			if other := fuzzDrawSVG(t, written, true); other != content {
				t.Fatalf("%q draws %q, and the same numbers written %q draw %q",
					plain, content, written, other)
			}
		})
	})
}

// fuzzSVGPathData returns the path data of the commands, with the arguments
// each one takes read from the numbers. A number is a whole number from -128
// to 127, and the flags of an arc are 0 or 1, so that the path data is always
// one PDFjet parses and every coordinate it makes fits on a page. The formats
// say how each number is written; without them every number is written
// plainly, separated by a space.
func fuzzSVGPathData(commands string, numbers, formats []byte) string {
	args := map[byte]int{
		'M': 2, 'L': 2, 'H': 1, 'V': 1, 'Q': 4, 'T': 2, 'C': 6, 'S': 4, 'A': 7, 'Z': 0,
	}
	var data strings.Builder
	next := 0
	afterFlag := false
	number := func(flag bool) (int, byte) {
		value, format := 0, byte(0)
		if next < len(numbers) {
			value = int(int8(numbers[next]))
		}
		if len(formats) > 0 {
			format = formats[next%len(formats)]
		}
		next++
		if flag {
			return value & 1, format
		}
		return value, format
	}
	for i := 0; i < len(commands); i++ {
		command := commands[i]
		count, ok := args[command&^0x20] // The lower case commands are relative
		if !ok {
			continue
		}
		data.WriteByte(command)
		afterFlag = false
		for j := 0; j < count; j++ {
			// The large arc and the sweep of an arc are flags, not numbers:
			// one character, 0 or 1, which no format of a number applies to.
			flag := command&^0x20 == 'A' && (j == 3 || j == 4)
			value, format := number(flag)
			if flag {
				// A flag is one character, so nothing has to separate it from
				// what follows: SVG 1.1 section 8.3.9 needs a separator before
				// the first flag, and none after either of them, which is why
				// minifiers write "0 0120 20" for "0 0 1 20 20".
				if j == 3 || format%2 == 0 {
					data.WriteByte(' ')
				}
				fmt.Fprintf(&data, "%d", value)
				afterFlag = j == 4 && format%2 == 1
				continue
			}
			text := fuzzSVGNumber(value, format)
			if !strings.HasPrefix(text, "-") && !strings.HasPrefix(text, "+") && !afterFlag {
				// A number that does not begin with its sign needs a space or
				// a comma before it; the first one follows the command.
				if j == 0 || format%2 == 0 {
					data.WriteByte(' ')
				} else {
					data.WriteByte(',')
				}
			}
			afterFlag = false
			data.WriteString(text)
		}
		data.WriteByte(' ')
	}
	return data.String()
}

// fuzzSVGNumber returns the whole number written as the format says: the same
// number every way SVG 1.1 section 8.3.9 allows, so that every way must draw
// the same picture.
func fuzzSVGNumber(value int, format byte) string {
	switch format % 6 {
	case 1:
		return fmt.Sprintf("%d.0", value)
	case 2:
		return fmt.Sprintf("%d00e-2", value)
	case 3:
		if value >= 0 {
			return fmt.Sprintf("+%d", value)
		}
		return fmt.Sprintf("%d", value)
	case 4:
		return fmt.Sprintf("%de0", value)
	case 5:
		return fmt.Sprintf("%de+0", value)
	}
	return fmt.Sprintf("%d", value)
}

// fuzzDrawSVG draws the path data on a page and returns what it drew.
func fuzzDrawSVG(t *testing.T, data string, mustDraw bool) string {
	return fuzzDrawSVGDocument(t,
		`<svg width="1000" height="1000" viewBox="0 0 1000 1000"><path d="`+data+`"/></svg>`,
		mustDraw)
}

// fuzzDrawSVGDocument draws the SVG on a page and writes the document, and
// returns what it drew. When the image is one of numbers a page holds, both
// must work: an image PDFjet cannot draw is one where it makes a coordinate
// of its own that a PDF cannot hold out of numbers that it can.
func fuzzDrawSVGDocument(t *testing.T, svg string, mustDraw bool) string {
	image, err := NewSVGImage(strings.NewReader(svg))
	if err != nil {
		if mustDraw {
			t.Fatalf("the path of numbers of a page is not read: %v", err)
		}
		return ""
	}
	pdf := NewPDF(bufio.NewWriter(io.Discard))
	page := NewPage(pdf, letter.Portrait())
	image.SetLocation(10, 10)
	image.DrawOn(page)
	content := string(page.GetContent())
	if err := pdf.Complete(); err != nil && mustDraw {
		t.Fatalf("the path of numbers of a page is not drawn: %v", err)
	}
	return content
}
