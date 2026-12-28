// svgimage.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

// Floating point: every float multiplication in this file is wrapped in
// float32(...) or float64(...) on purpose, so that Go's arm64 compiler does
// not fuse it with an addition and round otherwise than amd64 and the other
// ports. Keep the wrapping; see "Floating point on ARM" in README.md.
// check-no-fma.sh fails if one is removed.

import (
	"fmt"
	"io"
	"math"
	"os"
	"slices"
	"strings"
	"unicode/utf8"

	"github.com/edragoev1/pdfjet/v9/src/capstyle"
	"github.com/edragoev1/pdfjet/v9/src/color"
	"github.com/edragoev1/pdfjet/v9/src/internal/fastfloat"
	"github.com/edragoev1/pdfjet/v9/src/joinstyle"
	"github.com/edragoev1/pdfjet/v9/src/structelem"
	"github.com/edragoev1/pdfjet/v9/src/xmlparser"
)

// SVGImage is used to draw svgParser images on a page.
type SVGImage struct {
	x, y, w, h          float32
	viewBox             string
	preserveAspectRatio string
	paths               []*svgPath
	uri                 string
	key                 string
	language            string
	altDescription      string
	actualText          string
	font                *Font
	boldFont            *Font
	// The italic, bold italic and monospace fonts Markdown gives the image,
	// with its regular and bold ones, so that its text keeps the style the
	// SVG asks for in the fonts of the document (setMarkdownFonts)
	italicFont     *Font
	boldItalicFont *Font
	monoFont       *Font
	clipShapes     []*svgPath // The clip paths of the image
	inUnits        bool       // A size in a unit such as mm, and no viewBox
	switches       []*svgSwitch
	shadingPieces  int                          // The pieces of the shadings of its gradients, svgMaxImagePieces at most
	drawnPieces    int                          // The same, with those of its texts, as it is drawn
	tiles          []*svgTile                   // What its patterns draw, whose paths are among the clip paths
	drawnTiles     map[*svgTile]*pageForm       // Those drawn since DrawOn
	filtered       map[*svgPath][]svgFilterPart // What the filters draw, once it is drawn
	filterPictures map[string]*ImageData        // The pictures of them
	recolorings    *svgRecoloring               // The new colors that filters give what is drawn
	recoloredTexts []*svgPath                   // The texts in them, placed as the others are
	filterWork     int64                        // What svgMaxFilterWork limits
	inTile         bool                         // A tile is being drawn, which can be outside the image
}

// maxSVGReused is the most elements drawn again, by use elements and as
// markers: a use of a group of uses, and so on, draws ten to the power of the
// number of groups, as an XML of entities in entities does.
const maxSVGReused = 1000000

// maxSVGOperations is the most path operations drawn again, by use elements
// and as markers, and written for the clip paths of what is drawn: a use of a
// path of N operations was N operations for each element maxSVGReused counts,
// 506 MB for a file of 200 KB, and a clip path of N operations is read for
// every element it clips and written for every path in it, 800 MB of page for
// 320 KB (review of 30 October 2026). The operations of a file drawn once are
// not counted: they grow with the file.
const maxSVGOperations = 4000000

// maxSVGAttributeText is the most characters of attributes read again: those
// of the elements drawn again, by use elements and as markers, and of the
// clipPath elements, their shapes and the tspans of their texts, read for each
// element they clip. Each reading sets the properties, classes, styles and
// transforms again: a use of an element of N attributes cost N for each
// element maxSVGReused counts, and no operation, 24 s for 249 KB (review of 16
// November 2026). An attribute counts as it is written, its name, its value,
// the = and the quotes, and a space; the limit is the most a file holds. The
// attributes of a file read once are not counted: they grow with the file.
// Path data, the d of a path and the points of a polyline or a polygon, counts
// a quarter of its characters, about 4 for each operation maxSVGOperations
// counts: counted whole, a path of 1,000 operations used 1,700 times, 73 KB
// drawn in 2 s, was refused, and a quarter still refuses path data padded with
// spaces or long numbers, few operations and many characters, at 80,000,000
// characters read again (review of 16 November 2026).
const maxSVGAttributeText = 20000000

// maxSVGDepth is how deep the elements being drawn may nest, by groups, use
// elements and markers, a state on the stack for each: a chain of use elements
// is flat in the file, so the limit of the XML parser does not see it, and
// each level is a call. The number is the same in the four ports and leaves
// every one of them room on a stack of 512 KB, where a level takes 7.8 KB of a debug
// build of Swift (review of 30 October 2026).
const maxSVGDepth = 48

// svgReader holds what is needed while an SVG file is read: the elements by
// their ids, the states of the elements being drawn, and the elements drawn
// again by a use element or as a marker, which are not drawn inside
// themselves.
type svgReader struct {
	image     *SVGImage
	colorMap  map[string]int32
	rules     *svgStyleSheet
	stack     []svgState
	root      bool
	ids       map[string]*xmlparser.XMLNode
	reusing   map[*xmlparser.XMLNode]bool
	blended   bool                        // Whether something in the element being read is blended with what is outside it
	drawing   map[*xmlparser.XMLNode]bool // The element being drawn and those it is in
	reused    int64
	useSize   [2]string // The width and the height of the use element of the element drawn next
	counted   int64     // The operations maxSVGOperations limits
	attrText  int64     // The characters of attributes maxSVGAttributeText limits
	marker    []float64 // The viewport of the marker drawn next, in its user space, or nil
	switches  map[*xmlparser.XMLNode]*svgSwitch
	tests     map[*xmlparser.XMLNode]*svgSwitch // Those of the systemLanguage of an element
	tiles     map[svgTileKey]*svgTile           // What the patterns draw
	pictures  map[string]*ImageData             // By their href, nil for one that is not drawn
	pixels    int64                             // Those maxSVGPixels limits
	pictureOf map[*xmlparser.XMLNode]*ImageData // The same by their elements
	filters   map[string]*svgFilter             // By their ids, nil for one that is not drawn
	functions map[svgFunctionsKey]*svgFilter    // The filters of the filter properties
	curves    map[svgCurveKey]*svgCurve         // The paths of the textPath elements, nil for none
	tspans    int                               // How deep the tspan is whose pattern is read
	clipping  bool                              // A text of a clip path is read, for each element it clips
}

// NewSVGImageFromFile reads and parses an svgParser image from a file.
// The file is read up to the 20 MB a document may be, and closed before it
// returns: a larger file, or one that does not end, is not read into memory
// to the end.
func NewSVGImageFromFile(filePath string) (*SVGImage, error) {
	file, err := os.Open(filePath)
	if err != nil {
		return nil, fmt.Errorf("reading SVG %q: %w", filePath, err)
	}
	defer file.Close()
	return NewSVGImage(file)
}

// svgTemplates are the elements whose content is not drawn where it is, but
// used by other elements, which PDFjet does not draw.
var svgTemplates = map[string]bool{
	"defs": true, "clipPath": true, "mask": true, "pattern": true, "symbol": true,
	"marker": true, "linearGradient": true, "radialGradient": true,
}

// NewSVGImage parses an svgParser image from a reader, for embedding in a PDF document.
// It draws the <path>, <rect>, <circle>, <ellipse>, <line>, <polyline> and
// <polygon> elements, in groups or not, with their transforms, and the fill,
// stroke, stroke-width, stroke-dasharray, stroke-dashoffset, fill-rule,
// stroke-linecap, stroke-linejoin, stroke-miterlimit, opacity, fill-opacity,
// stroke-opacity, visibility, paint-order, clip-path, mask and markers they
// have or inherit, as attributes, in a style attribute or in the rules of a
// <style> element, wherever it is, for the names of elements, ids, classes and
// *, one or several together, in others or, with >, directly in them; an
// @media and the like are left out, and so is a value of a property of more than
// 4096 bytes. It draws the elements a <use> element names, a <symbol>
// at the size of the <use>, a nested <svg> at its x, y and viewBox, the first
// child of a <switch> that it can draw and whose systemLanguage has the language
// of the PDF, which is known when the image is drawn, and, of any element, one
// whose systemLanguage has that language or that has none, and <text>
// and <tspan> elements with their x, y, dx, dy, font-size, font-weight,
// text-anchor and dominant-baseline, in the font set with SetFont and
// SetBoldFont, or else in the fonts PDFjet carries, embedded: IBM Plex Sans
// for sans-serif, Helvetica, Arial and the like, IBM Plex Serif for serif,
// Times and the like, Cascadia Mono for monospace, Courier and the like, in
// the face of the weight CSS matches to the font-weight, upright or italic, as
// the font-family, font-weight and font-style of the text ask. A
// linearGradient or radialGradient fill or stroke is drawn as a gradient of the PDF, a
// shading, with its stops, gradientUnits, gradientTransform, spreadMethod and
// the attributes and stops it takes by href; stops of different opacities
// fade it, through a soft mask (opaque in PDF/A-1, which has no
// transparency). The stroke of a text is drawn as a gradient in a soft mask, and
// in PDF/A-1 in the mean color of the stops. The width, height, viewBox and
// preserveAspectRatio of the <svg> element give the size of the image, and
// what is drawn outside it is cut off, as a browser does, and so is what a
// <symbol>, a <marker> or a nested <svg> draws outside its viewport, unless its
// overflow is visible or auto.
// A width or height in px, or with no unit, is that many points, where a
// browser draws a px as three quarters of a point: a 24 px icon is 24
// points wide, as in earlier releases. A size in in, mm, cm, pt or pc is
// exact, so use one of those when the printed size matters.
// A <clipPath> clips with its shapes or, when it has none, with
// its <text> elements, in those fonts, by the text rendering mode 7 of a PDF.
// A text cannot be in one path with other shapes, as a text object holds no
// path and clip paths do not add up, so the texts of a <clipPath> that has
// shapes too are left out, and the glyphs of a text clip by the nonzero rule,
// whatever its clip-rule. The shapes of a <clipPath> of several are one path,
// their union, by the nonzero rule, so a clip-rule of evenodd is drawn only in a
// <clipPath> of one shape: clip paths in a PDF only intersect and a path has one
// rule, so even-odd shapes in one union would have to be cut where they cross,
// and a soft mask, which PDF/A-1 forbids, is not used for it. A <mask> fades
// what its element draws, as one group, by the luminosity or, with a mask-type
// of alpha, the alpha of what is in it, in its maskUnits and maskContentUnits;
// PDF/A-1 has no transparency, so there the element is drawn whole. A
// <pattern> fills or strokes as a tiling pattern of the PDF, with its units,
// transform, viewBox and what it takes by href; the stroke of a text is drawn
// in the mean color of the pattern in PDF/A-1, and tiles of less than a tenth of
// a point are not drawn. An <image> draws the PNG, JPEG or BMP picture that is
// in the file itself, a data URL in base64: PDFjet does not open the files and
// addresses an SVG names. A picture with transparency is refused in PDF/A-1, as
// an Image is. An opacity
// fades what an element draws as one group too, but for the fill and the stroke
// of one shape, each faded by itself. A
// <textPath> places the letters of its text along the path its href names, or
// that of its path attribute, by its startOffset and its side, and those past
// the ends of the path are not drawn. A <filter> draws shadows, blurs and
// changes of color: its feGaussianBlur, feDropShadow, feOffset, feFlood,
// feComposite, feMerge, feMorphology, feBlend, feColorMatrix and
// feComponentTransfer; and so do all the functions of a filter property, such
// as drop-shadow, blur, grayscale and sepia. A change of color changes the
// colors of the shapes, the texts and the pictures, and none becomes a picture
// for it: a JPEG stays in the PDF as it is, drawn through a function, but for a
// CMYK one, whose colors do not change. An alpha made of the colors, as by
// luminanceToAlpha, is not drawn. What is blurred is a picture
// under the element or over it, of 72 to 360 pixels to the inch, and the
// element itself is drawn as it is without one. The steps of other kinds are
// left out, an element that would not be drawn without them is drawn as it is,
// and so is a picture blurred in its own colors. PDF/A-1 has no transparency, so
// there only the element is drawn. An image with more shadows and blurs than can
// be drawn in some seconds has coarser ones, and then the PDF is not completed.
// The mix-blend-mode of an element mixes it with what is under it in the image,
// not with what is on the page under the image, and up to the element it is in
// that has an opacity, a clip-path, a mask, a filter, a blend mode or the
// isolation isolate, as in a browser; plus-lighter, and the blend mode of a
// tspan, are not drawn, what a filter blurs in its own colors is blurred without
// blend modes, and PDF/A-1 has none. It returns an error
// for a file that nests what it draws more than 48 deep, or that draws more
// than 4,000,000 path operations again, by use elements, markers, clip paths and
// masks, or reads more than 20,000,000 characters of attributes again for them,
// or whose PNG and BMP pictures have more than 50,000,000 pixels.
func NewSVGImage(reader io.Reader) (*SVGImage, error) {
	image := new(SVGImage)
	image.paths = make([]*svgPath, 0)

	document, err := xmlparser.ParseReaderSkippingDoctype(reader)
	if err != nil {
		return nil, fmt.Errorf("parsing SVG: %w", err)
	}
	r := &svgReader{
		image:     image,
		colorMap:  svgColorMap,
		rules:     newSVGStyleSheet(document),
		root:      true,
		ids:       make(map[string]*xmlparser.XMLNode),
		reusing:   make(map[*xmlparser.XMLNode]bool),
		drawing:   make(map[*xmlparser.XMLNode]bool),
		switches:  make(map[*xmlparser.XMLNode]*svgSwitch),
		tests:     make(map[*xmlparser.XMLNode]*svgSwitch),
		tiles:     make(map[svgTileKey]*svgTile),
		pictures:  make(map[string]*ImageData),
		pictureOf: make(map[*xmlparser.XMLNode]*ImageData),
		filters:   make(map[string]*svgFilter),
		functions: make(map[svgFunctionsKey]*svgFilter),
		curves:    make(map[svgCurveKey]*svgCurve),
	}
	// The first element of an id, in the order of the document, is the one
	// it names, as getElementById finds it: an element in a group before
	// another of its id, not the one less deep. A stack, not recursion.
	elements := []*xmlparser.XMLNode{document}
	for len(elements) > 0 {
		element := elements[len(elements)-1]
		elements = elements[:len(elements)-1]
		if id, ok := element.Attribute("id"); ok && id != "" {
			if _, found := r.ids[id]; !found {
				r.ids[id] = element
			}
		}
		if element.LocalName() == "style" {
			r.rules.add(parseSVGStyleSheet(element.Text()))
		}
		children := element.Children()
		for i := len(children) - 1; i >= 0; i-- {
			elements = append(elements, children[i])
		}
	}
	svg := newSVGState()
	svg.paints, err = r.gradientColors()
	if err != nil {
		return nil, err
	}
	svg.gradients, err = r.readGradients()
	if err != nil {
		return nil, err
	}
	svg.patterns = r.readPatterns()
	r.stack = []svgState{svg}
	if err := r.draw(document, false); err != nil {
		return nil, err
	}
	if r.blended { // With what is in the image, not with the page under it
		image.isolate(0)
	}

	if err := image.processPaths(image.paths); err != nil {
		return nil, err
	}
	return image, nil
}

// gradientColors returns the colors the gradients are drawn in, by their ids:
// the mean of the colors of their stops, or of the stops of the gradient they
// name with href when they have none. A gradient without stops is none, and
// is left out.
func (r *svgReader) gradientColors() (map[string]int32, error) {
	colors := make(map[string]int32)
	read := make(map[*xmlparser.XMLNode]*svgStops)
	for id, gradient := range r.ids {
		// Up to ten gradients along the hrefs, which may go round in a circle.
		for i := 0; i < 10 && gradient != nil && isSVGGradient(gradient); i++ {
			stops := read[gradient]
			if stops == nil {
				var err error
				stops, err = r.gradientStops(gradient)
				if err != nil {
					return nil, err
				}
				read[gradient] = stops
			}
			if stops.found {
				colors[id] = stops.color
				break
			}
			gradient = stops.next
		}
	}
	return colors, nil
}

// svgStops is what a gradient itself says of its color: the mean of its stops,
// if it has any, and the gradient its href names.
type svgStops struct {
	color int32
	found bool
	next  *xmlparser.XMLNode
}

// gradientStops reads the gradient, once however many gradients name it: N
// gradients that name one of N stops were N x N stops read, 50 s for 3.4 MB
// (review of 30 October 2026).
func (r *svgReader) gradientStops(gradient *xmlparser.XMLNode) (*svgStops, error) {
	var red, green, blue int64
	count := int64(0)
	for _, stop := range gradient.Children() {
		if stop.LocalName() != "stop" {
			continue
		}
		state := newSVGState()
		state.fill = color.Black // stop-color is black unless given
		if c, ok := stop.Attribute("stop-color"); ok {
			if err := state.setProperty(r.colorMap, "fill", c); err != nil {
				return nil, err
			}
		}
		declarations, err := r.stopDeclarations(stop)
		if err != nil {
			return nil, err
		}
		for _, declaration := range declarations {
			if declaration[0] == "stop-color" {
				if err := state.setProperty(r.colorMap, "fill", declaration[1]); err != nil {
					return nil, err
				}
			}
		}
		c := int64(state.fill)
		if state.fill == color.Transparent {
			c = int64(color.Black)
		}
		red += (c >> 16) & 0xFF
		green += (c >> 8) & 0xFF
		blue += c & 0xFF
		count++
	}
	stops := new(svgStops)
	if count > 0 {
		stops.color = int32((red+count/2)/count<<16 | (green+count/2)/count<<8 | (blue+count/2)/count)
		stops.found = true
	}
	stops.next = r.ids[svgHref(gradient)]
	return stops, nil
}

// stopDeclarations returns the declarations for a stop: those of the rules for
// it, and then those of its style.
func (r *svgReader) stopDeclarations(stop *xmlparser.XMLNode) ([][2]string, error) {
	rules, err := r.rules.forElement(stop)
	if err != nil {
		return nil, err
	}
	declarations := make([][2]string, 0)
	for _, rule := range rules {
		declarations = append(declarations, rule.declarations...)
	}
	style, _ := stop.Attribute("style")
	return append(declarations, parseSVGDeclarations(style)...), nil
}

// isSVGGradient reports whether the element is a gradient.
func isSVGGradient(node *xmlparser.XMLNode) bool {
	name := node.LocalName()
	return name == "linearGradient" || name == "radialGradient"
}

// svgHref returns the id that the href of an element names, #id, or "".
func svgHref(node *xmlparser.XMLNode) string {
	href := svgHrefValue(node)
	if len(href) > 1 && href[0] == '#' {
		return href[1:]
	}
	return ""
}

// svgHrefValue returns the href of an element, with or without the xlink
// prefix, or "".
func svgHrefValue(node *xmlparser.XMLNode) string {
	href := ""
	found := false
	for _, attr := range node.Attributes() {
		name := attr.Name
		if name == "href" || !found && strings.HasSuffix(name, ":href") {
			href = attr.Value
			found = true
		}
	}
	return strings.TrimSpace(href)
}

// svgAttributes returns the attributes of no namespace of the element, and
// their order: xlink:href, xml:space and the namespaces' own declarations,
// xmlns:..., are not read.
func svgAttributes(node *xmlparser.XMLNode) (map[string]string, []string) {
	attributes := make(map[string]string)
	order := make([]string, 0)
	for _, attr := range node.Attributes() {
		if !strings.Contains(attr.Name, ":") {
			attributes[attr.Name] = attr.Value
			order = append(order, attr.Name)
		}
	}
	return attributes, order
}

// svgAttribute returns the value of the attribute of the element, or "".
func svgAttribute(node *xmlparser.XMLNode, name string) string {
	value, _ := node.Attribute(name)
	return value
}

// countReused counts an element drawn again, and fails when there are too
// many.
func (r *svgReader) countReused() error {
	r.reused++
	if r.reused > maxSVGReused {
		return fmt.Errorf("The SVG draws more than %d elements again, with use elements or markers.", maxSVGReused)
	}
	return nil
}

// countOperations counts operations drawn again or written again, and fails
// when there are too many.
func (r *svgReader) countOperations(count int) error {
	r.counted += int64(count)
	if r.counted > maxSVGOperations {
		return fmt.Errorf("The SVG draws more than %d path operations again, with use elements, "+
			"markers, clip paths or masks.", maxSVGOperations)
	}
	return nil
}

// countAttributes counts the characters of the attributes of an element read
// again, and fails when there are too many.
func (r *svgReader) countAttributes(node *xmlparser.XMLNode) error {
	for _, attr := range node.Attributes() {
		if attr.Name == "d" || attr.Name == "points" {
			// Path data: a quarter of its characters
			r.attrText += int64(utf8.RuneCountInString(attr.Value) / 4)
			continue
		}
		if node.LocalName() == "image" && strings.HasSuffix(attr.Name, "href") {
			continue // The data of a picture, which is read once
		}
		r.attrText += int64(4 + utf8.RuneCountInString(attr.Name) + utf8.RuneCountInString(attr.Value))
	}
	if r.attrText > maxSVGAttributeText {
		return fmt.Errorf("The SVG reads more than %d characters of attributes again, with use elements, "+
			"markers, clip paths or masks.", maxSVGAttributeText)
	}
	return nil
}

// svgClipOperations returns the operations written for the clip paths of one
// path, and of a run of a text.
func svgClipOperations(clips []*svgPath) int {
	count := 0
	for _, clip := range clips {
		count += len(clip.operations) + clip.glyphs
	}
	return count
}

// errSVGDepth is the error of elements nested too deep.
func errSVGDepth() error {
	return fmt.Errorf("The SVG nests elements, use elements and markers more than %d deep.", maxSVGDepth)
}

// draw draws the element, then the ones in it, in the order of the document.
// An element that is used, by a use element or as a marker, is drawn even where it is a template, as a
// symbol or a marker is.
func (r *svgReader) draw(node *xmlparser.XMLNode, used bool) error {
	before := len(r.image.paths)
	outer := r.blended
	r.blended = false
	masked := new(svgState)
	own := svgCompositing{opacity: 1.0}
	if err := r.drawElement(node, used, masked, &own); err != nil {
		return err
	}
	if masked.filter != "" && len(r.image.paths) > before {
		if err := r.addFilter(masked, before); err != nil {
			return err
		}
	}
	if masked.mask != "" && len(r.image.paths) > before {
		if err := r.mask(masked, before); err != nil {
			return err
		}
	}
	if own.isolates && r.blended {
		r.image.isolate(before)
		r.blended = false
	}
	if own.opacity != 1.0 {
		r.image.fade(own.opacity, before)
	}
	if own.blend != "" && r.image.blend(own.blend, before) {
		r.blended = true
	}
	r.blended = r.blended || outer
	return nil
}

// fade fades what an element drew, the paths since before, by its opacity: more
// than one as one group, so that shapes that overlap fade as one, and one by its
// own. A shape with a fill and a stroke is one here, and its stroke shows half
// of the fill under it: a group for each would make a chart of thousands of
// circles several times larger.
func (image *SVGImage) fade(opacity float32, before int) {
	if painted, _ := image.paintedSince(before); painted > 1 {
		image.groupSince(before)
	}
	for _, path := range image.paths[before:] {
		path.opacity = float32(path.opacity * opacity)
		path.fillAlpha = float32(path.fillAlpha * opacity)
		path.strokeAlpha = float32(path.strokeAlpha * opacity)
		if path.fillAlpha == 0.0 {
			path.fill = color.Transparent
		}
		if path.strokeAlpha == 0.0 {
			path.stroke = color.Transparent
		}
		if path.text != nil {
			for _, run := range path.text.runs {
				run.fillAlpha = float32(run.fillAlpha * opacity)
				run.strokeAlpha = float32(run.strokeAlpha * opacity)
			}
		}
	}
}

// newSVGGroup returns the path of an element that is drawn as one group.
func newSVGGroup(group []*svgPath) *svgPath {
	path := new(svgPath)
	path.fill = color.Transparent
	path.stroke = color.Transparent
	path.group = group
	path.opacity = 1.0
	return path
}

// drawElement draws the element for draw, and sets masked to its state when it
// has a mask or a filter, and own to how what it draws is composited.
func (r *svgReader) drawElement(node *xmlparser.XMLNode, used bool, masked *svgState, own *svgCompositing) error {
	if len(r.stack)+r.tspans > maxSVGDepth {
		return errSVGDepth()
	}
	r.drawing[node] = true
	defer delete(r.drawing, node)
	image := r.image
	name := node.LocalName()
	if len(r.reusing) > 0 {
		if err := r.countReused(); err != nil {
			return err
		}
		if err := r.countAttributes(node); err != nil {
			return err
		}
	}
	attributes, order := svgAttributes(node)
	state, err := elementState(r.stack[len(r.stack)-1], r.colorMap, r.rules, node, attributes, order)
	if err != nil {
		return err
	}
	if svgTemplates[name] && !used {
		state.hidden = true
	}
	state.choices = r.withLanguage(node, state.choices)
	own.opacity = state.opacity
	own.isolates = state.opacity != 1.0 || state.clipPath != "" || state.mask != "" || state.filter != "" ||
		state.isolation == "isolate"
	if name != "marker" { // It is not blended, as in a browser
		own.blend = svgBlendModes[state.blend]
		own.isolates = own.isolates || own.blend != ""
	}
	state.opacity = 1.0
	if state.clipPath != "" && !state.hidden {
		if err := r.clip(&state); err != nil {
			return err
		}
	}
	if state.mask != "" || state.filter != "" {
		*masked = state
	}
	size := r.useSize
	r.useSize = [2]string{}
	marker := r.marker
	r.marker = nil
	if name == "svg" && r.root {
		r.root = false
		image.w = parseLength(attributes["width"])
		image.h = parseLength(attributes["height"])
		// viewbox in lower case when there is no viewBox, as an HTML
		// page's parser reads an inline svg, whose files keep it
		if viewBox, ok := attributes["viewBox"]; ok {
			image.viewBox = viewBox
		} else {
			image.viewBox = attributes["viewbox"]
		}
		image.preserveAspectRatio = attributes["preserveAspectRatio"]
		image.inUnits = image.viewBox == "" && image.w > 0.0 && image.h > 0.0 &&
			(svgHasUnit(attributes["width"]) || svgHasUnit(attributes["height"]))
		state.viewport = [2]float64{float64(image.w), float64(image.h)}
		if image.inUnits {
			state.viewport = [2]float64{float64(image.w / svgPixel), float64(image.h / svgPixel)}
		}
		if box, err := parseSVGNumbers(image.viewBox); err == nil && len(box) == 4 {
			state.viewport = [2]float64{box[2], box[3]}
		}
	} else if name == "svg" || name == "symbol" && used {
		if err := r.enterViewport(&state, attributes, size); err != nil {
			return err
		}
	} else if marker != nil {
		if state.overflow == "" {
			state.overflow = "hidden"
		}
		if !state.hidden && state.clipsOverflow() {
			if err := r.clipToViewport(&state, marker[0], marker[1], marker[2], marker[3]); err != nil {
				return err
			}
		}
	}
	r.stack = append(r.stack, state)
	defer func() { r.stack = r.stack[:len(r.stack)-1] }()

	if name == "text" {
		if !state.hidden {
			return r.addText(node, state, attributes)
		}
		return nil
	}
	if name == "use" {
		target := r.ids[svgHref(node)]
		// A use of an element being drawn, one the use is in, is a circular
		// reference, which SVG 1.1 section 5.6 makes an error, and is not
		// drawn.
		if target != nil && !state.hidden && !r.reusing[target] && !r.drawing[target] {
			// The element is drawn as a child of the use element, moved by
			// its x and y.
			parent := state
			parent.matrix = svgMultiply(state.matrix, [6]float64{
				1, 0, 0, 1, parseSVGCoordinate(attributes["x"]), parseSVGCoordinate(attributes["y"])})
			r.stack = append(r.stack, parent)
			r.reusing[target] = true
			r.useSize = [2]string{attributes["width"], attributes["height"]}
			err := r.draw(target, true)
			delete(r.reusing, target)
			r.stack = r.stack[:len(r.stack)-1]
			if err != nil {
				return err
			}
		}
		return nil
	}
	operations, err := shapeOperations(name, attributes)
	if err != nil {
		return err
	}
	count := 0
	if len(r.reusing) > 0 {
		count = len(operations)
	}
	if !state.hidden && len(operations) > 0 {
		count += svgClipOperations(state.clips) + len(state.dashArray)
	}
	if err := r.countOperations(count); err != nil {
		return err
	}
	if name == "line" {
		state.fill = color.Transparent // A line has no inside to fill
		state.fillCurrent = false
		state.fillPattern = nil
	}
	var vertices [][3]float64
	if !state.hidden && !state.invisible && len(operations) > 0 &&
		(state.markerStart != "" || state.markerMid != "" || state.markerEnd != "") &&
		(name == "path" || name == "line" || name == "polyline" || name == "polygon") {
		vertices = svgVertices(operations) // Before addPath moves the points
	}
	if name == "image" {
		if err := r.addPicture(&state, attributes, node); err != nil {
			return err
		}
	}
	if err := r.addPath(&state, operations); err != nil {
		return err
	}
	if vertices != nil {
		if err := r.drawMarkers(&state, vertices); err != nil {
			return err
		}
	}

	if name == "switch" {
		return r.drawSwitch(node)
	}
	for _, child := range node.Children() {
		if err := r.draw(child, false); err != nil {
			return err
		}
	}
	return nil
}

// svgDrawn are the elements PDFjet draws, and a switch can choose.
var svgDrawn = map[string]bool{
	"a": true, "circle": true, "ellipse": true, "g": true, "image": true, "line": true, "path": true, "polygon": true,
	"polyline": true, "rect": true, "svg": true, "switch": true, "text": true, "use": true,
}

// isSVGSwitchable reports whether a switch can draw the element: one PDFjet
// draws, which asks for no extension, as PDFjet has none.
func isSVGSwitchable(node *xmlparser.XMLNode) bool {
	_, extensions := node.Attribute("requiredExtensions")
	return svgDrawn[node.LocalName()] && !extensions
}

// svgSwitch is a switch element: the children it can draw, up to the first
// with no systemLanguage, which is drawn when none before it is, and the
// languages of each, nil for no systemLanguage. A PDF has no reader's language,
// so the language is that of the PDF, and an image is read before it is known:
// each child is read, and the one that is drawn is chosen in DrawOn.
type svgSwitch struct {
	children  []*xmlparser.XMLNode
	languages [][]string
	chosen    int // The child drawn in the language of the PDF, or -1
}

// svgChoice is the child of a switch that an element is in.
type svgChoice struct {
	of    *svgSwitch
	child int
}

// newSVGSwitch returns the switch of the element.
func newSVGSwitch(node *xmlparser.XMLNode) *svgSwitch {
	choice := new(svgSwitch)
	for _, child := range node.Children() {
		if !isSVGSwitchable(child) {
			continue
		}
		choice.children = append(choice.children, child)
		value, ok := child.Attribute("systemLanguage")
		if !ok {
			choice.languages = append(choice.languages, nil)
			break // Nothing after it can be drawn
		}
		choice.languages = append(choice.languages, svgLanguages(value))
	}
	return choice
}

// svgLanguages returns the primary subtags of the languages of a
// systemLanguage, a list split by commas. That of an empty one is not nil, and
// has none: it matches no language, as SVG says.
func svgLanguages(value string) []string {
	languages := make([]string, 0)
	for _, language := range strings.Split(value, ",") {
		if strings.TrimSpace(language) != "" {
			languages = append(languages, svgPrimaryLanguage(language))
		}
	}
	return languages
}

// svgPrimaryLanguage returns the primary subtag of a language, en-US's en, in
// lower case, and en for no language.
func svgPrimaryLanguage(language string) string {
	language = strings.TrimSpace(language)
	if dash := strings.IndexByte(language, '-'); dash != -1 {
		language = language[:dash]
	}
	if language == "" {
		return "en"
	}
	return strings.ToLower(language)
}

// withLanguage returns the choices of an element with the test of its
// systemLanguage, by the rule of a switch: a switch of the one child. It is the
// same test each time the element is drawn, so the number of them is that of
// the file.
func (r *svgReader) withLanguage(node *xmlparser.XMLNode, choices []svgChoice) []svgChoice {
	value, ok := node.Attribute("systemLanguage")
	if !ok {
		return choices
	}
	test := r.tests[node]
	if test == nil {
		test = &svgSwitch{languages: [][]string{svgLanguages(value)}}
		r.tests[node] = test
		r.image.switches = append(r.image.switches, test)
	}
	return svgWithChoice(choices, svgChoice{test, 0})
}

// svgWithChoice returns the choices with one more, in a new slice, as a state
// never changes them in place.
func svgWithChoice(choices []svgChoice, choice svgChoice) []svgChoice {
	with := make([]svgChoice, 0, len(choices)+1)
	with = append(with, choices...)
	return append(with, choice)
}

// choose chooses the first child that has the language, or no systemLanguage.
func (choice *svgSwitch) choose(language string) {
	choice.chosen = -1
	for i, languages := range choice.languages {
		if languages == nil || slices.Contains(languages, language) {
			choice.chosen = i
			return
		}
	}
}

// drawSwitch reads the children of the switch that may be drawn. A switch that
// is drawn again by a use element is the same switch, so the number of switches
// is that of the file.
func (r *svgReader) drawSwitch(node *xmlparser.XMLNode) error {
	choice := r.switches[node]
	if choice == nil {
		choice = newSVGSwitch(node)
		r.switches[node] = choice
		r.image.switches = append(r.image.switches, choice)
	}
	top := len(r.stack) - 1
	choices := r.stack[top].choices
	for i, child := range choice.children {
		r.stack[top].choices = svgWithChoice(choices, svgChoice{choice, i})
		if err := r.draw(child, false); err != nil {
			return err
		}
	}
	return nil
}

// chosenPaths returns the paths drawn in the language of the PDF, those in a
// child of a switch that is not chosen left out.
func (image *SVGImage) chosenPaths(language string) []*svgPath {
	if len(image.switches) == 0 {
		return image.paths
	}
	primary := svgPrimaryLanguage(language)
	for _, choice := range image.switches {
		choice.choose(primary)
	}
	return svgChosen(image.paths)
}

// svgChosen returns the paths that are chosen, and those of the elements with a
// mask and of their masks.
func svgChosen(paths []*svgPath) []*svgPath {
	chosen := make([]*svgPath, 0, len(paths))
	for _, path := range paths {
		if !path.isChosen() {
			continue
		}
		if path.group != nil {
			masked := *path
			masked.group = svgChosen(path.group)
			if path.mask != nil { // None is not an empty one, which hides the group
				masked.mask = svgChosen(path.mask)
			}
			path = &masked
		}
		chosen = append(chosen, path)
	}
	return chosen
}

// elementState returns the state of an element whose parent has the given
// one: its presentation attributes, in their order, then the rules of the
// style sheet for it, the least specific first, then its style attribute, and
// its transform.
func elementState(parent svgState, colorMap map[string]int32, rules *svgStyleSheet, node *xmlparser.XMLNode,
	attributes map[string]string, order []string) (svgState, error) {
	state := parent
	state.parentFontSize = parent.fontSize
	state.parentFontWeight = parent.fontWeight
	state.ownOpacity = 1.0
	state.clipPath = ""
	state.mask = ""
	state.filter = ""
	state.maskAlpha = false
	state.overflow = ""
	state.blend = ""
	state.isolation = ""
	for _, name := range order {
		if name == "mix-blend-mode" || name == "isolation" {
			continue // Properties of CSS, which are no attributes
		}
		if err := state.setProperty(colorMap, name, attributes[name]); err != nil {
			return state, err
		}
	}
	ofElement, err := rules.forElement(node)
	if err != nil {
		return state, err
	}
	for _, rule := range ofElement {
		for _, declaration := range rule.declarations {
			if err := state.setProperty(colorMap, declaration[0], declaration[1]); err != nil {
				return state, err
			}
		}
	}
	for _, declaration := range parseSVGDeclarations(attributes["style"]) {
		if err := state.setProperty(colorMap, declaration[0], declaration[1]); err != nil {
			return state, err
		}
	}
	if state.overflow == "inherit" {
		state.overflow = parent.overflow
		if state.overflow == "" {
			state.overflow = "visible" // What an element has unless given
		}
	}
	if state.blend == "inherit" {
		state.blend = parent.blend
	}
	if state.isolation == "inherit" {
		state.isolation = parent.isolation
	}
	state.opacity = float32(state.opacity * state.ownOpacity)
	if transform, ok := attributes["transform"]; ok {
		if matrix, ok := parseSVGTransform(transform); ok {
			state.matrix = svgMultiply(parent.matrix, matrix)
		}
	}
	return state, nil
}

// svgKappa is how far the control points of the cubic curve that draws a
// quarter of a circle are from its ends, for a radius of 1.
const svgKappa = 0.5522847498307936

// svgBuilder builds the PDF path operations of a shape.
type svgBuilder struct {
	operations []*svgPathOp
	x0, y0     float64 // The start of the subpath
}

func (b *svgBuilder) moveTo(x, y float64) {
	b.x0 = x
	b.y0 = y
	b.operations = append(b.operations, newSVGPathOpXY('M', float32(x), float32(y)))
}

func (b *svgBuilder) lineTo(x, y float64) {
	b.operations = append(b.operations, newSVGPathOpXY('L', float32(x), float32(y)))
}

func (b *svgBuilder) curveTo(x1, y1, x2, y2, x, y float64) {
	op := newSVGPathOp('C')
	op.setCubicPoints(float32(x1), float32(y1), float32(x2), float32(y2), float32(x), float32(y))
	b.operations = append(b.operations, op)
}

func (b *svgBuilder) closePath() {
	b.operations = append(b.operations, newSVGPathOpXY('Z', float32(b.x0), float32(b.y0)))
}

// ellipse adds the ellipse as four cubic curves, from its right end.
func (b *svgBuilder) ellipse(cx, cy, rx, ry float64) {
	kx := float64(svgKappa * rx)
	ky := float64(svgKappa * ry)
	b.moveTo(cx+rx, cy)
	b.curveTo(cx+rx, cy+ky, cx+kx, cy+ry, cx, cy+ry)
	b.curveTo(cx-kx, cy+ry, cx-rx, cy+ky, cx-rx, cy)
	b.curveTo(cx-rx, cy-ky, cx-kx, cy-ry, cx, cy-ry)
	b.curveTo(cx+kx, cy-ry, cx+rx, cy-ky, cx+rx, cy)
	b.closePath()
}

// shapeOperations returns the PDF path operations of an element that draws a
// path or a basic shape, in its user space, and none for another element or
// a shape of no size. It returns an error for path data that is not numbers.
func shapeOperations(name string, attributes map[string]string) ([]*svgPathOp, error) {
	number := func(name string) float64 {
		return parseSVGCoordinate(attributes[name])
	}
	b := new(svgBuilder)
	switch name {
	case "path":
		data := attributes["d"]
		operations, err := toPDF(newSVGParser().getOperations(data))
		if err != nil {
			return nil, fmt.Errorf("invalid path data %q: %w", data, err)
		}
		// Path data starts with a moveto; data that does not is in error
		// from its start, and SVG 1.1 section 8.3.2 draws it up to there.
		if len(operations) > 0 && operations[0].cmd != 'M' {
			return nil, nil
		}
		return operations, nil
	case "rect":
		x, y, w, h := number("x"), number("y"), number("width"), number("height")
		if w <= 0.0 || h <= 0.0 {
			return nil, nil
		}
		// A radius that is not given is the other one, and neither is more
		// than half the side.
		rx, rxSet := radius(attributes["rx"])
		ry, rySet := radius(attributes["ry"])
		if !rxSet {
			rx = ry
		}
		if !rySet {
			ry = rx
		}
		rx = math.Min(rx, float64(w/2.0))
		ry = math.Min(ry, float64(h/2.0))
		if rx <= 0.0 || ry <= 0.0 {
			b.moveTo(x, y)
			b.lineTo(x+w, y)
			b.lineTo(x+w, y+h)
			b.lineTo(x, y+h)
			b.closePath()
			return b.operations, nil
		}
		kx := float64(svgKappa * rx)
		ky := float64(svgKappa * ry)
		b.moveTo(x+rx, y)
		b.lineTo(x+w-rx, y)
		b.curveTo(x+w-rx+kx, y, x+w, y+ry-ky, x+w, y+ry)
		b.lineTo(x+w, y+h-ry)
		b.curveTo(x+w, y+h-ry+ky, x+w-rx+kx, y+h, x+w-rx, y+h)
		b.lineTo(x+rx, y+h)
		b.curveTo(x+rx-kx, y+h, x, y+h-ry+ky, x, y+h-ry)
		b.lineTo(x, y+ry)
		b.curveTo(x, y+ry-ky, x+rx-kx, y, x+rx, y)
		b.closePath()
	case "circle":
		r := number("r")
		if r <= 0.0 {
			return nil, nil
		}
		b.ellipse(number("cx"), number("cy"), r, r)
	case "ellipse":
		rx, ry := number("rx"), number("ry")
		if rx <= 0.0 || ry <= 0.0 {
			return nil, nil
		}
		b.ellipse(number("cx"), number("cy"), rx, ry)
	case "line":
		b.moveTo(number("x1"), number("y1"))
		b.lineTo(number("x2"), number("y2"))
	case "polyline", "polygon":
		points, err := parseSVGNumbers(attributes["points"])
		if err != nil || len(points) < 4 {
			return nil, nil // Drawn as far as it can be read, which is not a line
		}
		b.moveTo(points[0], points[1])
		for i := 2; i+1 < len(points); i += 2 {
			b.lineTo(points[i], points[i+1])
		}
		if name == "polygon" {
			b.closePath()
		}
	}
	return b.operations, nil
}

// radius reads the rx or the ry of a rectangle; ok is false when it is not
// given, is auto or is not a length of zero or more.
func radius(value string) (float64, bool) {
	value = strings.TrimSpace(value)
	if value == "" || value == "auto" {
		return 0.0, false
	}
	length, err := parseSVGLength(value)
	if err != nil || length < 0.0 || strings.HasSuffix(value, "%") {
		return 0.0, false
	}
	return float64(length), true
}

// addPath adds the operations of a path or a shape to the image, in the space
// of the svg element, with what the state draws them with, unless they draw
// nothing: a shape in <defs> or of no size, or with neither a fill nor a stroke.
func (r *svgReader) addPath(state *svgState, operations []*svgPathOp) error {
	image := r.image
	m := state.matrix
	det := float64(m[0]*m[3]) - float64(m[1]*m[2])
	if state.hidden || state.invisible || len(operations) == 0 || det == 0.0 {
		return nil
	}
	path := new(svgPath)
	path.operations = operations
	path.fill = state.fill
	if state.fillCurrent {
		path.fill = state.color
	}
	path.stroke = state.stroke
	if state.strokeCurrent {
		path.stroke = state.color
	}
	path.fillAlpha = state.drawnFillAlpha()
	path.strokeAlpha = state.drawnStrokeAlpha()
	// A fill of a gradient: its shading, or its one color, at the opacity of
	// its stops, in the space of the shape as it is before it is moved
	if state.fillGradient != nil && !state.fillCurrent && path.fill != color.Transparent {
		if f, ok := state.fillGradient.fill(state, operations, 0.0, &image.shadingPieces); ok {
			if f.solid {
				path.fill = f.color
			} else {
				path.gradient = f
			}
			path.fillAlpha = float32(float64(path.fillAlpha) * f.alpha)
		}
	}
	if state.strokeGradient != nil && !state.strokeCurrent && path.stroke != color.Transparent &&
		state.strokeWidth > 0.0 {
		reach := svgStrokeReach(state.strokeWidth, state.miterLimit)
		if f, ok := state.strokeGradient.fill(state, operations, reach, &image.shadingPieces); ok {
			if f.solid {
				path.stroke = f.color
			} else {
				path.strokeGradient = f
			}
			path.strokeAlpha = float32(float64(path.strokeAlpha) * f.alpha)
		}
	}
	if state.fillPattern != nil {
		f, err := r.patternFill(state.fillPattern, state, operations)
		if err != nil {
			return err
		}
		if f != nil {
			path.pattern = f
			path.fill = color.Black // Not drawn: the pattern is
			path.fillAlpha = float32(state.fillOpacity * state.opacity)
		}
	}
	if state.strokePattern != nil && state.strokeWidth > 0.0 {
		f, err := r.patternFill(state.strokePattern, state, operations)
		if err != nil {
			return err
		}
		if f != nil {
			path.strokePattern = f
			path.stroke = color.Black
			path.strokeAlpha = float32(state.strokeOpacity * state.opacity)
		}
	}
	if path.fillAlpha == 0.0 {
		path.fill = color.Transparent
	}
	if path.strokeAlpha == 0.0 || state.strokeWidth == 0.0 {
		path.stroke = color.Transparent
	}
	if path.fill == color.Transparent && path.stroke == color.Transparent {
		return nil
	}
	scale := math.Sqrt(math.Abs(det))
	path.strokeWidth = float32(float64(float64(state.strokeWidth) * scale))
	path.evenOdd = state.evenOdd
	path.lineCap = state.lineCap
	path.lineJoin = state.lineJoin
	path.miterLimit = state.miterLimit
	path.strokeFirst = state.strokeFirst
	if state.dashArray != nil {
		path.dashArray = make([]float32, len(state.dashArray))
		for i, length := range state.dashArray {
			path.dashArray[i] = float32(float64(float64(length) * scale))
		}
		path.dashOffset = float32(float64(float64(state.dashOffset) * scale))
	}
	path.clips = state.clips
	path.choices = state.choices
	svgTransformAll(m, operations)
	image.paths = append(image.paths, path)
	return nil
}

// svgTransformAll moves the points of the operations by the matrix.
func svgTransformAll(m [6]float64, operations []*svgPathOp) {
	if m == svgIdentity {
		return
	}
	for _, op := range operations {
		op.x, op.y = svgTransform(m, op.x, op.y)
		if op.cmd == 'C' {
			op.x1, op.y1 = svgTransform(m, op.x1, op.y1)
			op.x2, op.y2 = svgTransform(m, op.x2, op.y2)
		}
	}
}

// clip sets the clip paths of the element: those of its ancestors and the one
// its clip-path names, the shapes of the clipPath element in the user space
// of the element. A use in it names a shape, moved by its x and y. A clip path
// of one shape keeps the clip-rule of the shape; several are one path whose
// nonzero rule draws their union, each turned the same way round, as opposite
// ways would cancel out where they overlap. A clip path with no shape clips
// with its texts, which are read again, as their matrices are, for each element
// it clips. A clip path that is not there, or one in objectBoundingBox units,
// which PDFjet does not draw, is left out; one with neither a shape nor a glyph
// hides the element, as SVG clips all of it away.
func (r *svgReader) clip(state *svgState) error {
	clipPath := r.ids[state.clipPath]
	if clipPath == nil || clipPath.LocalName() != "clipPath" ||
		strings.TrimSpace(svgAttribute(clipPath, "clipPathUnits")) == "objectBoundingBox" {
		return nil
	}
	if err := r.countAttributes(clipPath); err != nil {
		return err
	}
	base := newSVGState()
	base.matrix = state.matrix
	attributes, order := svgAttributes(clipPath)
	base, err := elementState(base, r.colorMap, r.rules, clipPath, attributes, order)
	if err != nil {
		return err
	}
	base.hidden = false // A clipPath element is not displayed anyway
	clip := new(svgPath)
	clip.operations = make([]*svgPathOp, 0)
	shapes := make([][]*svgPathOp, 0)
	texts := make([]*svgPath, 0)
	read := 0 // What is read of the texts
	for _, child := range clipPath.Children() {
		if err := r.countAttributes(child); err != nil {
			return err
		}
		attributes, order := svgAttributes(child)
		shape, err := elementState(base, r.colorMap, r.rules, child, attributes, order)
		if err != nil {
			return err
		}
		node := child
		name := child.LocalName()
		if name == "use" {
			target := r.ids[svgHref(child)]
			if target == nil {
				continue
			}
			if err := r.countAttributes(target); err != nil {
				return err
			}
			shape.matrix = svgMultiply(shape.matrix, [6]float64{
				1, 0, 0, 1, parseSVGCoordinate(attributes["x"]), parseSVGCoordinate(attributes["y"])})
			attributes, order = svgAttributes(target)
			shape, err = elementState(shape, r.colorMap, r.rules, target, attributes, order)
			if err != nil {
				return err
			}
			node = target
			name = target.LocalName()
		}
		if shape.hidden || shape.invisible {
			continue
		}
		if name == "text" {
			r.clipping = true
			text, err := r.readText(node, shape, attributes)
			r.clipping = false
			if err != nil {
				return err
			}
			read += text.operations()
			m := shape.matrix
			if text.clips() && float64(m[0]*m[3])-float64(m[1]*m[2]) != 0.0 {
				part := new(svgPath)
				part.text = text
				texts = append(texts, part)
			}
			continue
		}
		operations, err := shapeOperations(name, attributes)
		if err != nil {
			return err
		}
		if len(operations) == 0 {
			continue
		}
		svgTransformAll(shape.matrix, operations)
		shapes = append(shapes, operations)
		clip.evenOdd = shape.clipEvenOdd
	}
	for _, operations := range shapes {
		if len(shapes) > 1 {
			clip.evenOdd = false
			if svgArea(operations) < 0.0 {
				operations = svgReversed(operations)
			}
		}
		clip.operations = append(clip.operations, operations...)
	}
	if err := r.countOperations(len(clipPath.Children()) + len(clip.operations) + read); err != nil {
		return err
	}
	if len(shapes) == 0 {
		clip.parts = texts
		clip.glyphs = read
		r.image.clipShapes = append(r.image.clipShapes, texts...)
	}
	if len(clip.operations) == 0 && len(clip.parts) == 0 {
		state.hidden = true
		return nil
	}
	r.addClip(state, clip)
	return nil
}

// mask makes what an element drew, the paths since before, a group that its
// mask fades: what the mask element draws, in the user space of the element,
// inside its x, y, width and height, by its luminosity, or by its alpha for a
// mask-type of alpha. A mask that is not there, or that is being drawn, is left
// out; one that draws nothing hides the element. The mask is read again for
// each element it masks, and counted as an element drawn again is. The bounding
// box of an element with text is not known until its fonts are: a mask in
// objectBoundingBox units is then not cut to its x, y, width and height, and
// one whose content is in those units is left out.
func (r *svgReader) mask(state *svgState, before int) error {
	image := r.image
	node := r.ids[state.mask]
	if node == nil || node.LocalName() != "mask" || r.reusing[node] || r.drawing[node] {
		return nil
	}
	group := slices.Clone(image.paths[before:])
	base, attributes, err := r.stateOf(node, state)
	if err != nil {
		return err
	}
	maskAlpha := base.maskAlpha
	userSpace := strings.TrimSpace(attributes["maskUnits"]) == "userSpaceOnUse"
	inBox := strings.TrimSpace(attributes["maskContentUnits"]) == "objectBoundingBox"
	var box [4]float64 // The x, y, width and height of the bounding box
	known := false
	if !userSpace || inBox {
		var operations []*svgPathOp
		operations, known = svgOperations(group, nil)
		if err := r.countOperations(len(operations)); err != nil {
			return err
		}
		if known {
			box, known = svgBoundingBox(operations, state.matrix)
		}
	}
	if inBox && !known {
		return nil
	}
	var x, y, w, h float64
	if userSpace {
		x = svgViewportLength(attributes["x"], state.viewport[0], float64(-0.1*state.viewport[0]))
		y = svgViewportLength(attributes["y"], state.viewport[1], float64(-0.1*state.viewport[1]))
		w = svgViewportLength(attributes["width"], state.viewport[0], float64(1.2*state.viewport[0]))
		h = svgViewportLength(attributes["height"], state.viewport[1], float64(1.2*state.viewport[1]))
		known = state.viewport[0] > 0.0 && state.viewport[1] > 0.0 || w > 0.0 && h > 0.0
	} else {
		x = box[0] + float64(svgFraction(attributes["x"], -0.1)*box[2])
		y = box[1] + float64(svgFraction(attributes["y"], -0.1)*box[3])
		w = float64(svgFraction(attributes["width"], 1.2) * box[2])
		h = float64(svgFraction(attributes["height"], 1.2) * box[3])
	}
	image.paths = image.paths[:before]
	if known {
		if !(w > 0.0 && h > 0.0) {
			return nil // Nothing is inside the mask
		}
		if err := r.clipToViewport(&base, x, y, w, h); err != nil {
			return err
		}
	}
	if inBox {
		base.matrix = svgMultiply(base.matrix, [6]float64{box[2], 0, 0, box[3], box[0], box[1]})
		base.viewport = [2]float64{1.0, 1.0}
	}
	mask, err := r.drawApart(node, base)
	if err != nil {
		return err
	}
	if len(mask) == 0 {
		return nil
	}
	image.clipShapes = append(append(image.clipShapes, group...), mask...)
	path := newSVGGroup(group)
	path.choices = state.choices
	path.mask = mask
	path.maskAlpha = maskAlpha
	path.isolated = r.blended
	image.paths = append(image.paths, path)
	return nil
}

// svgBoundingBox takes the operations back to the user space of the matrix, and
// returns their bounding box there, its x, y, width and height, or false for one
// of no width or height.
func svgBoundingBox(operations []*svgPathOp, matrix [6]float64) (box [4]float64, ok bool) {
	inverse, ok := svgInverse(matrix)
	if !ok {
		return box, false
	}
	svgTransformAll(inverse, operations)
	x0, y0, x1, y1, ok := svgBounds(operations)
	return [4]float64{x0, y0, x1 - x0, y1 - y0}, ok && x1 > x0 && y1 > y0
}

// svgOperations adds copies of the operations of the paths, and of those in the
// elements with a mask among them, or returns false when there is a text, whose
// size is not known before its font is.
func svgOperations(paths []*svgPath, operations []*svgPathOp) ([]*svgPathOp, bool) {
	for _, path := range paths {
		if path.text != nil {
			return nil, false
		}
		for _, op := range path.operations {
			moved := *op
			operations = append(operations, &moved)
		}
		ok := true
		if operations, ok = svgOperations(path.group, operations); !ok {
			return nil, false
		}
	}
	return operations, true
}

// addClip adds the clip path to those of the element.
func (r *svgReader) addClip(state *svgState, clip *svgPath) {
	r.image.clipShapes = append(r.image.clipShapes, clip)
	clips := make([]*svgPath, 0, len(state.clips)+1)
	clips = append(clips, state.clips...)
	state.clips = append(clips, clip)
}

// svgArea returns twice the area of the path, its sign the way it goes round,
// by the points of its lines and curves, and closed.
func svgArea(operations []*svgPathOp) float64 {
	area := 0.0
	var x0, y0, x, y float64
	line := func(px, py float64) {
		area += float64(x*py) - float64(px*y)
		x = px
		y = py
	}
	for _, op := range operations {
		if op.cmd == 'M' {
			line(x0, y0)
			x0 = float64(op.x)
			y0 = float64(op.y)
			x = x0
			y = y0
			continue
		}
		if op.cmd == 'C' {
			line(float64(op.x1), float64(op.y1))
			line(float64(op.x2), float64(op.y2))
		}
		line(float64(op.x), float64(op.y))
	}
	line(x0, y0)
	return area
}

// svgReversed returns the path going the other way round, each subpath from
// its end. Only a clip path needs this, whose subpaths close of themselves.
func svgReversed(operations []*svgPathOp) []*svgPathOp {
	reversed := make([]*svgPathOp, 0, len(operations))
	start := 0
	for end := 1; end <= len(operations); end++ {
		if end < len(operations) && operations[end].cmd != 'M' {
			continue
		}
		last := operations[end-1]
		reversed = append(reversed, newSVGPathOpXY('M', last.x, last.y))
		for i := end - 1; i > start; i-- {
			op := operations[i]
			before := operations[i-1]
			if op.cmd == 'C' {
				curve := newSVGPathOp('C')
				curve.setCubicPoints(op.x2, op.y2, op.x1, op.y1, before.x, before.y)
				reversed = append(reversed, curve)
			} else {
				reversed = append(reversed, newSVGPathOpXY('L', before.x, before.y))
			}
		}
		start = end
	}
	return reversed
}

// enterViewport sets the user space of a nested svg element, or of a symbol a use
// element draws: moved by its x and y, and its viewBox fitted to its width
// and height, which the use element may give, and which are those of the
// viewport it is in unless given; a percentage is of that viewport. A
// viewBox or a size of nothing draws nothing. What is drawn is clipped to the
// viewport, as hidden is the overflow of these elements unless given or
// inherit, the value of the parent; a viewport of no known size clips nothing.
func (r *svgReader) enterViewport(state *svgState, attributes map[string]string, size [2]string) error {
	if state.overflow == "" {
		state.overflow = "hidden"
	}
	width := attributes["width"]
	if size[0] != "" {
		width = size[0]
	}
	height := attributes["height"]
	if size[1] != "" {
		height = size[1]
	}
	w := svgViewportLength(width, state.viewport[0], state.viewport[0])
	h := svgViewportLength(height, state.viewport[1], state.viewport[1])
	x := svgViewportLength(attributes["x"], state.viewport[0], 0.0)
	y := svgViewportLength(attributes["y"], state.viewport[1], 0.0)
	m := [6]float64{1, 0, 0, 1, x, y}
	box, err := parseSVGNumbers(attributes["viewBox"])
	fitted := err == nil && len(box) == 4
	// A viewport of no known size, of an svg element with neither a size nor
	// a viewBox, leaves the viewBox as it is.
	if fitted && w == 0.0 && width == "" {
		w = box[2]
	}
	if fitted && h == 0.0 && height == "" {
		h = box[3]
	}
	if fitted && (box[2] <= 0.0 || box[3] <= 0.0) || width != "" && w <= 0.0 || height != "" && h <= 0.0 {
		state.hidden = true
		return nil
	}
	if !state.hidden && w > 0.0 && h > 0.0 && state.clipsOverflow() {
		if err := r.clipToViewport(state, x, y, w, h); err != nil {
			return err
		}
	}
	if !fitted {
		state.viewport = [2]float64{w, h}
		state.matrix = svgMultiply(state.matrix, m)
		return nil
	}
	sx, sy, tx, ty := svgFit(box, w, h, attributes["preserveAspectRatio"])
	m = svgMultiply(m, [6]float64{sx, 0, 0, sy, tx, ty})
	m = svgMultiply(m, [6]float64{1, 0, 0, 1, -box[0], -box[1]})
	state.viewport = [2]float64{box[2], box[3]}
	state.matrix = svgMultiply(state.matrix, m)
	return nil
}

// svgFit returns the scales and the move that fit a viewBox of a size to a
// viewport of the width and the height, as its preserveAspectRatio says.
func svgFit(box []float64, w, h float64, aspect string) (sx, sy, tx, ty float64) {
	sx = w / box[2]
	sy = h / box[3]
	fields := strings.Fields(aspect)
	if len(fields) > 0 && fields[0] == "defer" {
		fields = fields[1:]
	}
	align := "xMidYMid"
	if len(fields) > 0 {
		align = fields[0]
	}
	if align != "none" {
		sx = math.Min(sx, sy)
		if len(fields) > 1 && fields[1] == "slice" {
			sx = math.Max(w/box[2], h/box[3])
		}
		sy = sx
		if len(align) != 8 {
			align = "xMidYMid"
		}
		tx = float64(float64(alignOffset(align[1:4], 1.0)) * (w - float64(box[2]*sx)))
		ty = float64(float64(alignOffset(align[5:8], 1.0)) * (h - float64(box[3]*sy)))
	}
	return sx, sy, tx, ty
}

// clipToViewport clips the element to the rectangle, in the user space it is
// in before it enters its viewport.
func (r *svgReader) clipToViewport(state *svgState, x, y, w, h float64) error {
	b := new(svgBuilder)
	b.moveTo(x, y)
	b.lineTo(x+w, y)
	b.lineTo(x+w, y+h)
	b.lineTo(x, y+h)
	b.closePath()
	svgTransformAll(state.matrix, b.operations)
	clip := new(svgPath)
	clip.operations = b.operations
	r.addClip(state, clip)
	return r.countOperations(len(clip.operations))
}

// svgViewportLength reads an x, a y, a width or a height of a viewport, which
// may be a percentage of the size of the one it is in, the given one if it has
// none.
func svgViewportLength(value string, whole, given float64) float64 {
	value = strings.TrimSpace(value)
	if value == "" {
		return given
	}
	if strings.HasSuffix(value, "%") {
		number, err := parseSVGFloat(strings.TrimSuffix(value, "%"), 64)
		if err != nil || math.IsNaN(number) || math.IsInf(number, 0) {
			return given
		}
		return float64(number*whole) / 100.0
	}
	return parseSVGCoordinate(value)
}

// svgVertices returns the vertices of the path, where its markers are drawn,
// in its user space: x, y and the angle of the path there, in degrees, which
// is halfway between the directions in and out of a vertex in the middle.
func svgVertices(operations []*svgPathOp) [][3]float64 {
	vertices := make([][6]float64, 0) // x, y, in x, in y, out x, out y
	x := 0.0
	y := 0.0
	start := 0 // The vertex where the subpath starts
	for _, op := range operations {
		var in, out [2]float64
		if op.cmd == 'M' && op.inner {
			// The moveto after Z: the next subpath starts at the vertex the
			// Z ends at, which goes on as the command after it does.
			if len(vertices) > 0 {
				start = len(vertices) - 1
				vertices[start][4] = 0
				vertices[start][5] = 0
			}
			x = float64(op.x)
			y = float64(op.y)
			continue
		} else if op.cmd == 'M' {
			start = len(vertices)
			vertices = append(vertices, [6]float64{float64(op.x), float64(op.y), 0, 0, 0, 0})
			x = float64(op.x)
			y = float64(op.y)
			continue
		} else if op.cmd == 'C' {
			out = svgDirection(x, y, float64(op.x1), float64(op.y1), float64(op.x2), float64(op.y2),
				float64(op.x), float64(op.y))
			in = svgDirection(float64(op.x), float64(op.y), float64(op.x2), float64(op.y2),
				float64(op.x1), float64(op.y1), x, y)
			in = [2]float64{-in[0], -in[1]}
		} else {
			// A line, or Z, the line back to the start of the subpath.
			out = [2]float64{float64(op.x) - x, float64(op.y) - y}
			in = out
		}
		if len(vertices) == 0 {
			continue
		}
		last := &vertices[len(vertices)-1]
		if last[4] == 0.0 && last[5] == 0.0 {
			last[4] = out[0]
			last[5] = out[1]
		}
		if op.inner {
			// A point inside an elliptical arc, which is one segment of the
			// path data, as SVG 1.1 section 11.6.2 has the vertices.
			x = float64(op.x)
			y = float64(op.y)
			continue
		}
		vertices = append(vertices, [6]float64{float64(op.x), float64(op.y), in[0], in[1], 0, 0})
		if op.cmd == 'Z' {
			// The vertex that closes the subpath goes on as its start does.
			closing := &vertices[len(vertices)-1]
			closing[4] = vertices[start][4]
			closing[5] = vertices[start][5]
		}
		x = float64(op.x)
		y = float64(op.y)
	}
	result := make([][3]float64, 0, len(vertices))
	for _, v := range vertices {
		inLength := math.Hypot(v[2], v[3])
		outLength := math.Hypot(v[4], v[5])
		dx := 0.0
		dy := 0.0
		if inLength > 0.0 {
			dx += v[2] / inLength
			dy += v[3] / inLength
		}
		if outLength > 0.0 {
			dx += v[4] / outLength
			dy += v[5] / outLength
		}
		if dx == 0.0 && dy == 0.0 && inLength > 0.0 {
			dx = v[2] // A path that turns back: the direction in
			dy = v[3]
		}
		result = append(result, [3]float64{v[0], v[1], svgDegrees(math.Atan2(dy, dx))})
	}
	return result
}

// svgDegrees and svgRadians convert an angle as Java's Math.toDegrees and
// Math.toRadians do, by one multiplication.
func svgDegrees(radians float64) float64 {
	return float64(radians * 57.29577951308232)
}

func svgRadians(degrees float64) float64 {
	return float64(degrees * 0.017453292519943295)
}

// svgDirection returns the direction from x, y to the first of the points
// that is not there, as a curve leaves its start.
func svgDirection(x, y float64, points ...float64) [2]float64 {
	for i := 0; i+1 < len(points); i += 2 {
		if points[i] != x || points[i+1] != y {
			return [2]float64{points[i] - x, points[i+1] - y}
		}
	}
	return [2]float64{0, 0}
}

// drawMarkers draws the markers of a path at its vertices: the start marker
// at the first, the end marker at the last and the mid marker at the others.
func (r *svgReader) drawMarkers(state *svgState, vertices [][3]float64) error {
	last := len(vertices) - 1
	for i := 0; i <= last; i++ {
		if i == 0 {
			if err := r.drawMarker(state.markerStart, state, vertices[i], true); err != nil {
				return err
			}
		}
		if i > 0 && i < last {
			if err := r.drawMarker(state.markerMid, state, vertices[i], false); err != nil {
				return err
			}
		}
		if i == last {
			if err := r.drawMarker(state.markerEnd, state, vertices[i], false); err != nil {
				return err
			}
		}
	}
	return nil
}

// drawMarker draws the marker at the vertex: its refX, refY there, turned as
// its orient says, and its viewBox fitted to its markerWidth and
// markerHeight, which are in units of the stroke width unless its
// markerUnits are userSpaceOnUse. A size of nothing draws nothing. What is
// drawn is clipped to that viewport, as hidden is the overflow of a marker
// unless given, and the viewport is where the viewBox fitted to it leaves it.
func (r *svgReader) drawMarker(id string, state *svgState, vertex [3]float64, start bool) error {
	if id == "" {
		return nil
	}
	marker := r.ids[id]
	if marker == nil || marker.LocalName() != "marker" || r.reusing[marker] {
		return nil
	}
	orient := strings.TrimSpace(svgAttribute(marker, "orient"))
	angle := 0.0
	if orient == "auto" {
		angle = vertex[2]
	} else if orient == "auto-start-reverse" {
		angle = vertex[2]
		if start {
			angle = vertex[2] + 180.0
		}
	} else {
		orient = strings.TrimSuffix(orient, "deg")
		number, err := parseSVGFloat(strings.TrimSpace(orient), 64)
		if err == nil && !math.IsNaN(number) && !math.IsInf(number, 0) {
			angle = number
		}
	}
	units := 1.0
	if strings.TrimSpace(svgAttribute(marker, "markerUnits")) != "userSpaceOnUse" {
		units = float64(state.strokeWidth)
	}
	width := svgMarkerSize(svgAttribute(marker, "markerWidth"))
	height := svgMarkerSize(svgAttribute(marker, "markerHeight"))
	if width == 0.0 || height == 0.0 {
		return nil
	}
	sx := 1.0
	sy := 1.0
	viewport := []float64{0, 0, width, height}
	if box, err := parseSVGNumbers(svgAttribute(marker, "viewBox")); err == nil && len(box) == 4 {
		if box[2] <= 0.0 || box[3] <= 0.0 {
			return nil // A viewBox of no size draws nothing
		}
		var tx, ty float64
		sx, sy, tx, ty = svgFit(box, width, height, svgAttribute(marker, "preserveAspectRatio"))
		viewport = []float64{box[0] - tx/sx, box[1] - ty/sy, width / sx, height / sy}
	}
	radians := svgRadians(angle)
	cos := math.Cos(radians)
	sin := math.Sin(radians)
	m := svgMultiply(state.matrix, [6]float64{cos, sin, -sin, cos, vertex[0], vertex[1]})
	m = svgMultiply(m, [6]float64{float64(units * sx), 0, 0, float64(units * sy), 0, 0})
	m = svgMultiply(m, [6]float64{
		1, 0, 0, 1, -parseSVGCoordinate(svgAttribute(marker, "refX")),
		-parseSVGCoordinate(svgAttribute(marker, "refY"))})
	// The marker inherits from the svg element, not from the path.
	base := newSVGState()
	base.paints = state.paints
	base.gradients = state.gradients
	base.patterns = state.patterns
	base.clips = state.clips
	base.choices = state.choices
	base.matrix = m
	r.stack = append(r.stack, base)
	r.reusing[marker] = true
	r.marker = viewport
	err := r.draw(marker, true)
	delete(r.reusing, marker)
	r.stack = r.stack[:len(r.stack)-1]
	return err
}

// svgMarkerSize reads the markerWidth or the markerHeight: 3 unless given.
func svgMarkerSize(value string) float64 {
	if strings.TrimSpace(value) == "" {
		return 3.0
	}
	size := parseSVGCoordinate(value)
	if size > 0.0 {
		return size
	}
	return 0.0
}

// addText adds a text element, with its tspan elements, as the runs of its
// characters.
func (r *svgReader) addText(node *xmlparser.XMLNode, state svgState, attributes map[string]string) error {
	text, err := r.readText(node, state, attributes)
	if err != nil {
		return err
	}
	empty := true
	count := 0
	for _, run := range text.runs {
		if run.text != "" {
			empty = false
		}
		count += svgClipOperations(state.clips)
		if len(r.reusing) > 0 {
			count += 1 + utf8.RuneCountInString(run.text)
		}
	}
	if err := r.countOperations(count); err != nil {
		return err
	}
	m := state.matrix
	if empty || float64(m[0]*m[3])-float64(m[1]*m[2]) == 0.0 {
		return nil
	}
	path := new(svgPath)
	path.operations = make([]*svgPathOp, 0)
	path.text = text
	path.clips = state.clips
	path.choices = state.choices
	r.image.paths = append(r.image.paths, path)
	return nil
}

// readText returns the text of a text element, as its runs.
func (r *svgReader) readText(node *xmlparser.XMLNode, state svgState, attributes map[string]string) (*svgText, error) {
	text := new(svgText)
	text.matrix = state.matrix
	text.viewport = state.viewport
	pending := newSVGPending()
	if err := r.addRuns(text, node, state, attributes, &pending, len(r.stack)+r.tspans); err != nil {
		return nil, err
	}
	if text.languages {
		text.keepRuns()
	}
	text.collapseSpaces()
	return text, nil
}

// addRuns adds the runs of a text or a tspan element. Its x, y, dx and dy
// apply to its first character, which may be in a tspan in it; they are kept
// in pending until then. A tspan counts as a level of the depth of the elements.
func (r *svgReader) addRuns(text *svgText, node *xmlparser.XMLNode, state svgState,
	attributes map[string]string, pending *[4]float64, depth int) error {
	if depth > maxSVGDepth {
		return errSVGDepth()
	}
	if r.clipping {
		if err := r.countOperations(1); err != nil {
			return err
		}
	}
	move := svgTextMove{choices: state.choices, at: [4]float64{
		svgTextLength(attributes["x"], state.fontSize),
		svgTextLength(attributes["y"], state.fontSize),
		svgTextLength(attributes["dx"], state.fontSize),
		svgTextLength(attributes["dy"], state.fontSize),
	}}
	move.applyTo(pending)
	text.moves = append(text.moves, move)
	for _, item := range node.Content() {
		switch item := item.(type) {
		case string:
			run := &svgTextRun{
				text:           item,
				x:              pending[0],
				y:              pending[1],
				dx:             pending[2],
				dy:             pending[3],
				fontSize:       state.fontSize,
				weight:         state.fontWeight,
				italic:         state.italic,
				family:         state.fontFamily,
				anchor:         state.textAnchor,
				baseline:       state.baseline,
				fill:           state.fill,
				stroke:         state.stroke,
				fillAlpha:      state.drawnFillAlpha(),
				strokeAlpha:    state.drawnStrokeAlpha(),
				strokeWidth:    state.strokeWidth,
				strokeFirst:    state.strokeFirst,
				fillGradient:   state.fillGradient,
				strokeGradient: state.strokeGradient,
				lineJoin:       state.lineJoin,
				miterLimit:     state.miterLimit,
				choices:        state.choices,
				curve:          text.curve,
				moves:          text.moves,
			}
			text.moves = nil
			if state.fillCurrent {
				run.fill = state.color
			}
			if state.strokeCurrent {
				run.stroke = state.color
				run.strokeGradient = nil
			}
			if !state.invisible && !r.clipping {
				// The size of the text is known once its font is: until then, a
				// box of about it is for how large the tile is read
				b := new(svgBuilder)
				b.moveTo(0.0, 0.0)
				b.lineTo(float64(float64(float64(state.fontSize)*0.5)*float64(1+utf8.RuneCountInString(item))),
					float64(state.fontSize))
				read := func(p *svgPattern) (*svgPatternFill, error) {
					// The pattern is as deep as the tspan
					tspans := r.tspans
					r.tspans = depth - len(r.stack)
					f, err := r.patternFill(p, &state, b.operations)
					r.tspans = tspans
					return f, err
				}
				if state.fillPattern != nil {
					f, err := read(state.fillPattern)
					if err != nil {
						return err
					}
					if f != nil {
						run.fillPattern = f
						run.fill = color.Black // Not drawn: the pattern is
						run.fillAlpha = float32(state.fillOpacity * state.opacity)
					}
				}
				if state.strokePattern != nil && state.strokeWidth > 0.0 {
					f, err := read(state.strokePattern)
					if err != nil {
						return err
					}
					if f != nil {
						run.strokePattern = f
						if run.stroke == color.Transparent { // Or the color after the pattern
							run.stroke = color.Black
						}
						run.strokeAlpha = float32(state.strokeOpacity * state.opacity)
					}
				}
			}
			if state.invisible {
				// It keeps its place in the text
				run.fill = color.Transparent
				run.stroke = color.Transparent
				run.invisible = true
			}
			*pending = newSVGPending()
			text.runs = append(text.runs, run)
		case *xmlparser.XMLNode:
			name := item.LocalName()
			if name != "tspan" && name != "a" && (name != "textPath" || text.curve != nil) {
				continue // A title or a desc is not drawn
			}
			if len(r.reusing) > 0 || r.clipping {
				if err := r.countAttributes(item); err != nil {
					return err
				}
			}
			childAttributes, childOrder := svgAttributes(item)
			childState, err := elementState(state, r.colorMap, r.rules, item, childAttributes, childOrder)
			if err != nil {
				return err
			}
			childState.matrix = state.matrix // A tspan has no transform
			if !r.clipping {
				_, language := item.Attribute("systemLanguage")
				text.languages = text.languages || language
				childState.choices = r.withLanguage(item, childState.choices)
			}
			if childState.hidden {
				continue
			}
			curve := text.curve
			if name == "textPath" {
				if text.curve, err = r.textCurve(item, childState.fontSize); err != nil {
					return err
				}
				if text.curve == nil {
					continue
				}
				childAttributes = nil // It has no x, y, dx and dy
			}
			err = r.addRuns(text, item, childState, childAttributes, pending, depth+1)
			text.curve = curve
			if err != nil {
				return err
			}
		}
	}
	return nil
}

// svgTextLength reads the first length of an x, y, dx or dy of a text, which
// may be in em of its font size, and returns NaN for none.
func svgTextLength(value string, fontSize float32) float64 {
	fields := strings.Fields(strings.ReplaceAll(value, ",", " "))
	if len(fields) == 0 {
		return math.NaN()
	}
	first := fields[0]
	var length float64
	if strings.HasSuffix(first, "em") {
		number, err := parseSVGFloat(first[:len(first)-2], 64)
		if err != nil {
			return math.NaN()
		}
		length = float64(number * float64(fontSize))
	} else if strings.HasSuffix(first, "%") {
		return math.NaN()
	} else {
		points, err := parseSVGLength(first)
		if err != nil {
			return math.NaN()
		}
		length = float64(points)
	}
	if math.IsInf(length, 0) {
		return math.NaN()
	}
	return length
}

// svgTransform returns the point that the matrix takes the point to.
func svgTransform(m [6]float64, x, y float32) (float32, float32) {
	return float32(float64(m[0]*float64(x)) + float64(m[2]*float64(y)) + m[4]),
		float32(float64(m[1]*float64(x)) + float64(m[3]*float64(y)) + m[5])
}

// svgUnits are the units of a length of an SVG file, in points. A number
// without a unit is in the user unit of the file, which PDFjet draws as a
// point, and so is a number in px.
var svgUnits = []struct {
	suffix string
	points float32
}{
	{"px", 1.0},
	{"pt", 1.0},
	{"pc", 12.0},
	{"in", 72.0},
	{"mm", 72.0 / 25.4},
	{"cm", 72.0 / 2.54},
}

// svgUnitOf returns the number of the length, its unit taken off, and the
// points of its unit, 1 for a length without one.
func svgUnitOf(value string) (string, float32) {
	value = strings.TrimSpace(value)
	for _, unit := range svgUnits {
		if strings.HasSuffix(value, unit.suffix) {
			return strings.TrimSpace(strings.TrimSuffix(value, unit.suffix)), unit.points
		}
	}
	return value, 1.0
}

// svgPixel is a user unit of an svg element whose size is in a unit such as mm
// and that has no viewBox, in points. Such a size is the size of its pixels, 96
// in an inch, and what is in it is drawn in those.
const svgPixel = 0.75

// svgHasUnit reports whether the length has a unit that is not a pixel.
func svgHasUnit(value string) bool {
	value = strings.TrimSpace(value)
	for _, unit := range svgUnits {
		if unit.suffix != "px" && strings.HasSuffix(value, unit.suffix) {
			return true
		}
	}
	return false
}

// parseLength returns the width or the height of the svg element in points,
// and 0 for a length that PDFjet cannot read, a percentage among them, which
// leaves the size to the viewBox.
func parseLength(value string) float32 {
	value, scale := svgUnitOf(value)
	number, err := parseSVGFloat(value, 32)
	if err != nil || math.IsInf(number, 0) || math.IsNaN(number) {
		return 0.0
	}
	return float32(float32(number) * scale)
}

// parseFloatLenient parses a numeric attribute value, treating an empty
// value as 0 — consistent with how an omitted attribute is handled.
func parseFloatLenient(value string) (float32, error) {
	value = strings.TrimSpace(value)
	if value == "" {
		return 0.0, nil
	}
	v, err := parseSVGFloat(value, 32)
	if err != nil {
		return 0.0, fmt.Errorf("%q: %w", value, err)
	}
	return float32(v), nil
}

func (image *SVGImage) processPaths(paths []*svgPath) error {
	if image.viewBox == "" && !image.inUnits {
		return nil
	}
	var box [4]float32
	if image.inUnits {
		box[2] = image.w / svgPixel
		box[3] = image.h / svgPixel
	} else {
		list, err := parseSVGNumbers(image.viewBox)
		if err != nil || len(list) != 4 {
			return fmt.Errorf("Invalid SVG viewBox %q: four numbers are needed.", image.viewBox)
		}
		for i := range box {
			box[i] = float32(list[i])
		}
		if box[2] <= 0 || box[3] <= 0 {
			return fmt.Errorf("Invalid SVG viewBox %q: its width and height have to be above zero.", image.viewBox)
		}
	}
	// A size the file does not give, or one in a unit PDFjet cannot read, is
	// the other one in the proportions of the viewBox, or the size of the
	// viewBox when both are missing, where scaling it by a width of zero would
	// draw every path at the origin.
	if image.w == 0.0 && image.h == 0.0 {
		image.w = box[2]
		image.h = box[3]
	} else if image.w == 0.0 {
		image.w = float32(image.h*box[2]) / box[3]
	} else if image.h == 0.0 {
		image.h = float32(image.w*box[3]) / box[2]
	}

	// The viewBox is scaled to the size, and, unless preserveAspectRatio is
	// none, by the same factor across and down, as large as it fits (meet) or
	// as small as it covers (slice), and placed as it says, in the middle by
	// default.
	sx := image.w / box[2]
	sy := image.h / box[3]
	var tx, ty float32
	fields := strings.Fields(image.preserveAspectRatio)
	if len(fields) > 0 && fields[0] == "defer" {
		fields = fields[1:]
	}
	align := "xMidYMid"
	if len(fields) > 0 {
		align = fields[0]
	}
	uniform := align != "none" && sx != sy
	if uniform {
		scale := float32(math.Min(float64(sx), float64(sy)))
		if len(fields) > 1 && fields[1] == "slice" {
			scale = float32(math.Max(float64(sx), float64(sy)))
		}
		sx = scale
		sy = scale
		if len(align) != 8 {
			align = "xMidYMid"
		}
		tx = alignOffset(align[1:4], image.w-float32(box[2]*scale))
		ty = alignOffset(align[5:8], image.h-float32(box[3]*scale))
	}
	strokeScale := float32(math.Sqrt(float64(float64(sx) * float64(sy))))
	fitted := [6]float64{float64(image.w / box[2]), 0, 0, float64(image.h / box[3]),
		-float64(box[0] * (image.w / box[2])), -float64(box[1] * (image.h / box[3]))}
	if uniform {
		fitted = [6]float64{float64(sx), 0, 0, float64(sy),
			float64(-box[0]*sx) + float64(tx), float64(-box[1]*sy) + float64(ty)}
	}
	for _, tile := range image.tiles {
		tile.matrix = svgMultiply(fitted, tile.matrix)
	}
	all := append(append(make([]*svgPath, 0, len(paths)+len(image.clipShapes)), paths...), image.clipShapes...)
	for _, path := range all {
		path.strokeWidth = float32(path.strokeWidth * strokeScale)
		if path.dashArray != nil {
			for i := range path.dashArray {
				path.dashArray[i] = float32(path.dashArray[i] * strokeScale)
			}
			path.dashOffset = float32(path.dashOffset * strokeScale)
		}
		if path.text != nil {
			m := path.text.matrix
			ax := float64(image.w / box[2])
			ay := float64(image.h / box[3])
			ox := 0.0
			oy := 0.0
			if uniform {
				ax = float64(sx)
				ay = float64(sy)
				ox = float64(tx)
				oy = float64(ty)
			}
			path.text.matrix = [6]float64{
				float64(m[0] * ax), float64(m[1] * ay), float64(m[2] * ax), float64(m[3] * ay),
				float64((m[4]-float64(box[0]))*ax) + ox, float64((m[5]-float64(box[1]))*ay) + oy}
		}
		for _, gradient := range []*svgGradientFill{path.gradient, path.strokeGradient} {
			if gradient != nil {
				gradient.matrix = svgMultiply(fitted, gradient.matrix)
			}
		}
		path.transformPaints(fitted)
		for _, op := range path.operations {
			if uniform {
				op.x = float32((op.x-box[0])*sx) + tx
				op.y = float32((op.y-box[1])*sy) + ty
				op.x1 = float32((op.x1-box[0])*sx) + tx
				op.y1 = float32((op.y1-box[1])*sy) + ty
				op.x2 = float32((op.x2-box[0])*sx) + tx
				op.y2 = float32((op.y2-box[1])*sy) + ty
			} else {
				op.x = float32((op.x-box[0])*image.w) / box[2]
				op.y = float32((op.y-box[1])*image.h) / box[3]
				op.x1 = float32((op.x1-box[0])*image.w) / box[2]
				op.y1 = float32((op.y1-box[1])*image.h) / box[3]
				op.x2 = float32((op.x2-box[0])*image.w) / box[2]
				op.y2 = float32((op.y2-box[1])*image.h) / box[3]
			}
		}
	}
	return nil
}

// alignOffset returns how far the viewBox is moved across or down in the
// space left over by it: none for Min, half for Mid and all for Max.
func alignOffset(align string, space float32) float32 {
	switch align {
	case "Min":
		return 0.0
	case "Max":
		return space
	}
	return float32(space / 2.0)
}

// forgetFilters has what the filters draw made again when it is drawn next.
func (image *SVGImage) forgetFilters() {
	image.filtered = nil
	image.recolorings = nil
	image.recoloredTexts = nil
}

// ScaleBy scales this svgParser image by the specified factor.
func (image *SVGImage) ScaleBy(factor float32) *SVGImage {
	image.forgetFilters()
	all := append(append(make([]*svgPath, 0, len(image.paths)+len(image.clipShapes)), image.paths...),
		image.clipShapes...)
	for _, tile := range image.tiles {
		tile.matrix = svgMultiply([6]float64{float64(factor), 0, 0, float64(factor), 0, 0}, tile.matrix)
	}
	for _, path := range all {
		path.strokeWidth = float32(path.strokeWidth * factor)
		if path.dashArray != nil {
			for i := range path.dashArray {
				path.dashArray[i] = float32(path.dashArray[i] * factor)
			}
			path.dashOffset = float32(path.dashOffset * factor)
		}
		if path.text != nil {
			m := path.text.matrix
			f := float64(factor)
			path.text.matrix = [6]float64{
				float64(m[0] * f), float64(m[1] * f), float64(m[2] * f),
				float64(m[3] * f), float64(m[4] * f), float64(m[5] * f)}
		}
		for _, gradient := range []*svgGradientFill{path.gradient, path.strokeGradient} {
			if gradient != nil {
				f := float64(factor)
				gradient.matrix = svgMultiply([6]float64{f, 0, 0, f, 0, 0}, gradient.matrix)
			}
		}
		path.transformPaints([6]float64{float64(factor), 0, 0, float64(factor), 0, 0})
		for _, op := range path.operations {
			op.x1 = float32(op.x1 * factor)
			op.y1 = float32(op.y1 * factor)
			op.x2 = float32(op.x2 * factor)
			op.y2 = float32(op.y2 * factor)
			op.x = float32(op.x * factor)
			op.y = float32(op.y * factor)
		}
	}
	image.w = float32(image.w * factor)
	image.h = float32(image.h * factor)
	return image
}

// SetLocation sets the location of the top left corner of this image on the page.
func (image *SVGImage) SetLocation(x, y float32) Drawable {
	image.x = x
	image.y = y
	return image
}

// SetURIAction sets the URI for the "click box" action.
func (image *SVGImage) SetURIAction(uri string) *SVGImage {
	image.uri = uri
	return image
}

// SetGoToAction sets the destination key for the action.
func (image *SVGImage) SetGoToAction(key string) *SVGImage {
	image.key = key
	return image
}

// SetAltDescription sets the alternate description of this image.
func (image *SVGImage) SetAltDescription(altDescription string) *SVGImage {
	image.altDescription = altDescription
	return image
}

// SetActualText sets the actual text of this image.
func (image *SVGImage) SetActualText(actualText string) *SVGImage {
	image.actualText = actualText
	return image
}

// SetLanguage sets the language of this image, for example "en-US".
func (image *SVGImage) SetLanguage(language string) *SVGImage {
	image.language = language
	return image
}

// SetFont sets the font of the text of the image, in place of the fonts
// PDFjet carries: for the text of a language they do not have, such as
// Chinese, or for a font of one's own.
func (image *SVGImage) SetFont(font *Font) *SVGImage {
	image.forgetFilters()
	image.font = font
	return image
}

// SetBoldFont sets the font of the bold text of the image, whose font-weight
// is bold or 600 or more, when a font is set with SetFont; unless set, that
// font draws the bold text too.
func (image *SVGImage) SetBoldFont(font *Font) *SVGImage {
	image.forgetFilters()
	image.boldFont = font
	return image
}

// setMarkdownFonts gives the image the italic, bold italic and monospace
// fonts of a Markdown document, with the regular and bold ones of SetFont
// and SetBoldFont: its text in the document's fonts keeps the style the SVG
// asks for, italic italic and monospace in the code font, where the regular
// and bold ones alone drew all of it upright (code review, 23 November 2026).
func (image *SVGImage) setMarkdownFonts(italic, boldItalic, mono *Font) {
	image.forgetFilters()
	image.italicFont = italic
	image.boldItalicFont = boldItalic
	image.monoFont = mono
}

// fontOf returns the font of a run: of the fonts set, the monospace one for
// a monospace family, the bold italic or italic one for italic text, the
// bold one for a weight of 600 or more, each when it is set, or else the one
// of SetFont; with none set, the face of the fonts PDFjet carries of its
// family, weight and style, which the Go port has embedded in it, but in a
// program built with the tag pdfjet_nofonts.
func (image *SVGImage) fontOf(run *svgTextRun, pdf *PDF) *Font {
	if image.font != nil {
		switch {
		case run.family == bundledMono && image.monoFont != nil:
			return image.monoFont
		case run.italic && run.weight >= 600 && image.boldItalicFont != nil:
			return image.boldItalicFont
		case run.italic && image.italicFont != nil:
			return image.italicFont
		case run.weight >= 600 && image.boldFont != nil:
			return image.boldFont
		}
		return image.font
	}
	return bundledFont(pdf, run.family, run.weight, run.italic)
}

// GetWidth returns the width of this svgParser image.
func (image *SVGImage) GetWidth() float32 {
	return image.w
}

// GetHeight returns the height of this svgParser image.
func (image *SVGImage) GetHeight() float32 {
	return image.h
}

// drawPath draws a path, filled and then stroked, or stroked first when its
// paint-order says. An opacity, a line cap and a line join are set in a
// graphics state of the path's own.
func (image *SVGImage) drawPath(path *svgPath, page *Page) {
	fill := path.fill != color.Transparent
	stroke := path.stroke != color.Transparent
	if len(path.operations) == 0 || !fill && !stroke || !image.isWritable(path, page) {
		return
	}
	// PDF/A-1 has no transparency, so there the path is drawn opaque, as an
	// annotation is (review of 12 October 2026, R9).
	alpha := !page.pdf.isPDFA1() && (fill && path.fillAlpha < 1.0 || stroke && path.strokeAlpha < 1.0)
	lineCap := stroke && path.lineCap != capstyle.Butt
	lineJoin := stroke && path.lineJoin != joinstyle.Miter
	// A limit of 4 is set around the whole image, in DrawOn
	miter := stroke && path.lineJoin == joinstyle.Miter && path.miterLimit != svgMiterLimit
	dash := stroke && path.dashArray != nil
	state := alpha || lineCap || lineJoin || miter || dash || path.clips != nil
	if state {
		page.SaveGraphicsState()
		image.clip(path.clips, page)
		if dash {
			appendSVGDash(path, page)
		}
		if alpha {
			gs := NewGraphicsState()
			gs.SetAlphaNonStroking(path.fillAlpha)
			gs.SetAlphaStroking(path.strokeAlpha)
			page.SetGraphicsState(gs)
		}
		if lineCap {
			page.SetLineCapStyle(path.lineCap)
		}
		if lineJoin {
			page.SetLineJoinStyle(path.lineJoin)
		}
		if miter {
			page.appendFloat32(path.miterLimit)
			page.appendString(" M\n")
		}
	}

	for pass := 0; pass < 2; pass++ {
		strokePass := (pass == 0) == path.strokeFirst
		if !strokePass && fill && path.pattern != nil {
			image.paintPattern(path.pattern, page, false, func() {
				image.appendPath(page, path.operations, false)
				if path.evenOdd {
					page.appendString("f*\n")
				} else {
					page.FillPath()
				}
			})
		} else if !strokePass && fill && path.gradient != nil {
			image.fillGradient(path, page)
		} else if !strokePass && fill {
			page.SetBrushColor(path.fill)
			image.appendPath(page, path.operations, false)
			if path.evenOdd {
				page.appendString("f*\n")
			} else {
				page.FillPath()
			}
		}

		if strokePass && stroke && (path.strokeGradient != nil || path.strokePattern != nil) {
			paint := func() {
				if dash {
					appendSVGDash(path, page)
				}
				if lineCap {
					page.SetLineCapStyle(path.lineCap)
				}
				if lineJoin {
					page.SetLineJoinStyle(path.lineJoin)
				}
				if miter {
					page.appendFloat32(path.miterLimit)
					page.appendString(" M\n")
				}
				page.SetPenWidth(path.strokeWidth)
				image.appendPath(page, path.operations, true)
				page.StrokePath()
			}
			if path.strokePattern != nil {
				image.paintPattern(path.strokePattern, page, true, paint)
			} else {
				image.paintGradient(path.strokeGradient, page, true, paint)
			}
		} else if strokePass && stroke {
			page.SetPenColor(path.stroke)
			page.SetPenWidth(path.strokeWidth)
			// Z closes a subpath, and the path is stroked once, all of its
			// subpaths together, as SVG strokes it.
			image.appendPath(page, path.operations, true)
			page.StrokePath()
		}
	}

	if state {
		page.RestoreGraphicsState()
	}
}

// appendSVGDash sets the dashes of the stroke of the path.
func appendSVGDash(path *svgPath, page *Page) {
	page.appendByte('[')
	for i, length := range path.dashArray {
		if i > 0 {
			page.appendByte(' ')
		}
		page.appendFloat32(length)
	}
	page.appendString("] ")
	page.appendFloat32(svgDashPhase(path))
	page.appendString(" d\n")
}

// drawPaths draws the paths, the texts and the elements with a mask, in turn.
func (image *SVGImage) drawPaths(paths []*svgPath, page *Page) {
	for _, path := range paths {
		blend := path.blend != "" && !page.pdf.isPDFA1() // Which has no transparency
		if blend {
			page.SaveGraphicsState()
			page.SetGraphicsState(NewGraphicsState().SetBlendMode(path.blend))
		}
		if path.group != nil {
			image.drawGroup(path, page)
		} else if path.text != nil {
			image.drawText(path.text, path.clips, page)
		} else if path.picture != nil {
			image.drawPicture(path, page)
		} else {
			image.drawPath(path, page)
		}
		if blend {
			page.RestoreGraphicsState()
		}
	}
}

// drawGroup draws an element with a mask, an opacity or a blend mode: what it draws is one
// transparency group, so that shapes in it that overlap fade as one, and what
// its mask draws is the group of the soft mask that fades it. PDF/A-1 has no
// transparency, so there the element is drawn whole.
func (image *SVGImage) drawGroup(path *svgPath, page *Page) {
	if path.opacity == 0.0 {
		return
	}
	draw := func() {
		if path.filter != nil {
			image.drawFilter(path, page)
		} else {
			image.drawPaths(path.group, page)
		}
	}
	if page.pdf.isPDFA1() || path.filter != nil && path.mask == nil && path.opacity == 1.0 &&
		path.blend == "" && !path.filter.filter.blends {
		draw()
		return
	}
	box, ok := image.formBox(page)
	if !ok {
		return
	}
	var mask *pageForm
	if path.mask != nil {
		page.beginForm()
		image.drawPaths(path.mask, page)
		mask = page.endForm(box, "/DeviceRGB")
	}
	page.beginForm()
	draw()
	group := page.endForm(box, svgGroupSpace(path.isolated || path.filter != nil && path.filter.filter.blends))
	page.SaveGraphicsState()
	if mask != nil {
		page.setFormMask(mask, path.maskAlpha)
	}
	if path.opacity < 1.0 {
		gs := NewGraphicsState()
		gs.SetAlphaNonStroking(path.opacity)
		gs.SetAlphaStroking(path.opacity)
		page.SetGraphicsState(gs)
	}
	page.drawForm(group)
	page.RestoreGraphicsState()
}

// formBox returns the bounding box of the forms of the image on the page: the
// image, outside which nothing is drawn, or, of an image of no known size or of
// what a pattern draws, which its tiling puts in the image, more
// than a page. It returns false for one a PDF cannot hold.
func (image *SVGImage) formBox(page *Page) ([4]float32, bool) {
	if image.inTile || image.w <= 0.0 || image.h <= 0.0 {
		return [4]float32{-14400.0, -14400.0, 14400.0, 14400.0}, true
	}
	top := float64(page.height) - float64(image.y)
	box := [4]float32{
		float32(math.Floor(float64(image.x))),
		float32(math.Floor(top - float64(image.h))),
		float32(math.Ceil(float64(image.x) + float64(image.w))),
		float32(math.Ceil(top)),
	}
	for _, v := range box {
		if !fastfloat.IsWritable(v) {
			return box, false
		}
	}
	return box, true
}

// svgStrokeReach returns how far a stroke is outside its path: its miter joins
// reach as far as their limit, and square caps by their corner; a limit far
// above the usual ones counts as 10.
func svgStrokeReach(width, miterLimit float32) float64 {
	return float64(float64(width) / 2.0 * math.Max(1.5, math.Min(float64(miterLimit), 10.0)))
}

// strokeText draws the stroke of a text in a gradient or a pattern, which fill
// draws what it is given in: all over, in a soft mask whose shape is the stroke,
// which paint draws. A stroke whose color is a pattern, as that of a path, is
// drawn in black, or not at all, by some viewers when it is that of a text.
// PDF/A-1 has no soft masks, so there it is drawn in the mean color.
func (image *SVGImage) strokeText(fill func(paint func()), alpha float32, page *Page, paint func()) {
	box, ok := image.formBox(page)
	if !ok {
		return
	}
	page.beginForm()
	page.SetPenColor(color.Black)
	paint()
	mask := page.endForm(box, "/DeviceRGB")
	page.beginForm()
	fill(func() { appendSVGBox(page, box) })
	form := page.endForm(box, "/DeviceRGB")
	page.SaveGraphicsState()
	page.setFormMask(mask, true)
	if alpha < 1.0 {
		page.SetGraphicsState(NewGraphicsState().SetAlphaNonStroking(alpha).SetAlphaStroking(alpha))
	}
	page.drawForm(form)
	page.RestoreGraphicsState()
}

// paintGradient draws a stroke, or the fill of a text, in the gradient: what
// paint draws, in a form whose color is a pattern of the shading. A fade is the
// same, in the opacities of the stops, as a soft mask, but in PDF/A-1, which
// has no transparency.
func (image *SVGImage) paintGradient(f *svgGradientFill, page *Page, stroke bool, paint func()) {
	matrix, ok := image.gradientMatrix(f, page)
	if !ok {
		page.pdf.fail(notWritable)
		return
	}
	box, ok := image.formBox(page)
	if !ok {
		return
	}
	form := func(shading, group string) *pageForm {
		page.beginForm()
		page.setPattern(shading, matrix, stroke)
		paint()
		return page.endForm(box, group)
	}
	page.SaveGraphicsState()
	if f.mask != "" && !page.pdf.isPDFA1() {
		page.setFormMask(form(f.mask, "/DeviceGray"), false)
	}
	page.drawForm(form(f.shading, ""))
	page.RestoreGraphicsState()
}

// gradientMatrix returns the matrix from the space of the gradient's
// coordinates to the page, its six numbers written, or false for one that a PDF
// cannot hold.
func (image *SVGImage) gradientMatrix(f *svgGradientFill, page *Page) (string, bool) {
	m := f.matrix
	values := []float32{
		float32(m[0]), float32(-m[1]), float32(m[2]), float32(-m[3]),
		float32(m[4] + float64(image.x)), float32(float64(page.height) - float64(image.y) - m[5]),
	}
	cm := make([]byte, 0, 96)
	for i, v := range values {
		if !fastfloat.IsWritable(v) {
			return "", false
		}
		if i < 4 {
			cm = fastfloat.AppendPrecise(cm, v)
		} else {
			cm = fastfloat.Append(cm, v)
		}
		if i < 5 {
			cm = append(cm, ' ')
		}
	}
	return string(cm), true
}

// fillGradient fills the path with its gradient: the shading painted inside
// the path as a clip, in the space of the gradient's coordinates, which the
// matrix takes to the image's and cm to the page's.
func (image *SVGImage) fillGradient(path *svgPath, page *Page) {
	cm, ok := image.gradientMatrix(path.gradient, page)
	if !ok {
		page.pdf.fail(notWritable)
		return
	}
	cm += " cm\n"
	page.SaveGraphicsState()
	// A fade: the shading of the opacities of the stops, painted the same,
	// is the soft mask of the fill. PDF/A-1 has no transparency, so there the
	// fill is drawn opaque, as the other paths are.
	if path.gradient.mask != "" && !page.pdf.isPDFA1() {
		x0, y0, x1, y1, ok := svgBounds(path.operations)
		if ok {
			box := [4]float32{
				float32(math.Floor(x0 + float64(image.x))),
				float32(math.Floor(float64(page.height) - float64(image.y) - y1)),
				float32(math.Ceil(x1 + float64(image.x))),
				float32(math.Ceil(float64(page.height) - float64(image.y) - y0)),
			}
			page.appendString(page.softMaskName(path.gradient.mask, cm+"/Sh1 sh\n", box))
			page.appendString(" gs\n")
		}
	}
	image.appendPath(page, path.operations, false)
	if path.evenOdd {
		page.appendString("W*\nn\n")
	} else {
		page.ClipPath()
	}
	page.appendString(cm)
	page.appendString(page.shadingName(path.gradient.shading))
	page.appendString(" sh\n")
	page.RestoreGraphicsState()
}

// appendPath appends the path operations, moved to where the image is, to the
// page: its moves, lines and curves, and, when closes, the Z that closes a
// subpath, which a stroke and a clip close and a fill needs not.
func (image *SVGImage) appendPath(page *Page, operations []*svgPathOp, closes bool) {
	for _, op := range operations {
		if op.cmd == 'M' {
			page.MoveTo(op.x+image.x, op.y+image.y)
		} else if op.cmd == 'L' {
			page.LineTo(op.x+image.x, op.y+image.y)
		} else if op.cmd == 'C' {
			page.CurveTo(
				op.x1+image.x, op.y1+image.y,
				op.x2+image.x, op.y2+image.y,
				op.x+image.x, op.y+image.y)
		} else if op.cmd == 'Z' && closes {
			page.appendString("h\n")
		}
	}
}

// clip clips what is drawn next to the clip paths, each in turn.
func (image *SVGImage) clip(clips []*svgPath, page *Page) {
	for _, clip := range clips {
		if len(clip.parts) > 0 {
			image.clipToText(clip, page)
			continue
		}
		image.appendPath(page, clip.operations, true)
		if clip.evenOdd {
			page.appendString("W*\nn\n")
		} else {
			page.ClipPath()
		}
	}
}

// clipToText clips what is drawn next to the glyphs of the texts of the clip
// path, their union, as they are in one text object.
func (image *SVGImage) clipToText(clip *svgPath, page *Page) {
	page.beginSVGClipText()
	for _, part := range clip.parts {
		for _, run := range part.text.runs {
			if run.clips() {
				page.addSVGClipText(run.font, run.fontSize, image.textPieces(part.text, run, page))
			}
		}
	}
	page.endText()
}

// textMatrix returns the text matrix that takes glyphs, whose y goes up, from
// the user space of the text, where they start at the point, to the page.
func (image *SVGImage) textMatrix(m [6]float64, px, py float64, page *Page) [6]float32 {
	return [6]float32{
		float32(m[0]),
		float32(-m[1]),
		float32(-m[2]),
		float32(m[3]),
		float32(float64(m[0]*px)+float64(m[2]*py)+m[4]) + image.x,
		page.height - (float32(float64(m[1]*px)+float64(m[3]*py)+m[5]) + image.y)}
}

// drawText draws a text: each run filled and then stroked, or stroked first
// when its paint-order says.
func (image *SVGImage) drawText(text *svgText, clips []*svgPath, page *Page) {
	m := text.matrix
	scale := math.Sqrt(math.Abs(float64(m[0]*m[3]) - float64(m[1]*m[2])))
	for _, run := range text.runs {
		if run.drawn() == "" || !(run.fontSize > 0.0) {
			continue
		}
		pieces := image.textPieces(text, run, page)
		// The font size too, which a run that a PDF cannot hold is not
		// drawn for, as a path is not.
		writable := image.clipsAreWritable(clips, page) && fastfloat.IsWritable(run.fontSize)
		writable = writable && len(pieces) > 0 && svgPiecesAreWritable(pieces)
		strokeWidth := float32(float64(float64(run.strokeWidth) * scale))
		fill := run.fill != color.Transparent && run.fillAlpha > 0.0
		stroke := run.stroke != color.Transparent && run.strokeAlpha > 0.0 &&
			strokeWidth > 0.0 && fastfloat.IsWritable(strokeWidth)
		if !writable || !fill && !stroke {
			continue
		}
		fillColor, fillAlpha, fillGradient := run.fill, run.fillAlpha, (*svgGradientFill)(nil)
		if fill && run.fillGradient != nil {
			fillColor, fillAlpha, fillGradient = text.gradient(
				run.fillGradient, fillColor, fillAlpha, 0.0, &image.drawnPieces)
		}
		strokeColor, strokeAlpha, strokeGradient := run.stroke, run.strokeAlpha, (*svgGradientFill)(nil)
		if stroke && run.strokeGradient != nil && !page.pdf.isPDFA1() {
			strokeColor, strokeAlpha, strokeGradient = text.gradient(run.strokeGradient, strokeColor, strokeAlpha,
				svgStrokeReach(run.strokeWidth, run.miterLimit), &image.drawnPieces)
		}
		var strokePattern *svgPatternFill
		if stroke && run.strokePattern != nil {
			if page.pdf.isPDFA1() {
				strokeColor, stroke = image.meanOf(run.strokePattern, strokeColor, page)
			} else {
				strokePattern = text.pattern(run.strokePattern)
				stroke = strokePattern != nil
			}
			if !stroke && !fill {
				continue
			}
		}
		var fillPattern *svgPatternFill
		if fill && run.fillPattern != nil {
			if fillPattern = text.pattern(run.fillPattern); fillPattern == nil && !stroke {
				continue
			}
			fill = fillPattern != nil
		}
		alpha := !page.pdf.isPDFA1() && (fill && fillAlpha < 1.0 || stroke && strokeAlpha < 1.0)
		lineJoin := stroke && run.lineJoin != joinstyle.Miter
		miter := stroke && run.lineJoin == joinstyle.Miter && run.miterLimit != svgMiterLimit
		state := alpha || lineJoin || miter || clips != nil
		if state {
			page.SaveGraphicsState()
			image.clip(clips, page)
			if alpha {
				gs := NewGraphicsState()
				gs.SetAlphaNonStroking(fillAlpha)
				gs.SetAlphaStroking(strokeAlpha)
				page.SetGraphicsState(gs)
			}
			if lineJoin {
				page.SetLineJoinStyle(run.lineJoin)
			}
			if miter {
				page.appendFloat32(run.miterLimit)
				page.appendString(" M\n")
			}
		}
		for pass := 0; pass < 2; pass++ {
			strokePass := (pass == 0) == run.strokeFirst
			if strokePass && stroke && (strokeGradient != nil || strokePattern != nil) {
				if !fill { // Found and read, though not drawn as text
					page.drawSVGText(run.font, run.fontSize, pieces, 3)
				}
				image.strokeText(func(paint func()) {
					if strokePattern != nil {
						image.paintPattern(strokePattern, page, false, paint)
					} else {
						image.paintGradient(strokeGradient, page, false, paint)
					}
				}, strokeAlpha, page, func() {
					if lineJoin {
						page.SetLineJoinStyle(run.lineJoin)
					}
					if miter {
						page.appendFloat32(run.miterLimit)
						page.appendString(" M\n")
					}
					page.SetPenWidth(strokeWidth)
					page.drawSVGText(run.font, run.fontSize, pieces, 1)
				})
			} else if strokePass && stroke {
				page.SetPenColor(strokeColor)
				page.SetPenWidth(strokeWidth)
				page.drawSVGText(run.font, run.fontSize, pieces, 1)
			} else if !strokePass && fill && fillPattern != nil {
				image.paintPattern(fillPattern, page, false, func() {
					page.drawSVGText(run.font, run.fontSize, pieces, 0)
				})
			} else if !strokePass && fill && fillGradient != nil {
				image.paintGradient(fillGradient, page, false, func() {
					page.drawSVGText(run.font, run.fontSize, pieces, 0)
				})
			} else if !strokePass && fill {
				page.SetBrushColor(fillColor)
				page.drawSVGText(run.font, run.fontSize, pieces, 0)
			}
		}
		if state {
			page.RestoreGraphicsState()
		}
	}
}

// strokesMiters reports whether a path or a run of a text is stroked with
// miter joins and the limit of SVG unless given. What is in a form is drawn
// with that limit already, so that of an element with a mask is looked at in
// PDF/A-1 alone, where it is drawn on the page.
func (image *SVGImage) strokesMiters(paths []*svgPath, page *Page) bool {
	for _, path := range paths {
		if path.group != nil && (page.pdf.isPDFA1() || path.filter != nil) && image.strokesMiters(path.group, page) {
			return true
		}
		if path.text != nil {
			for _, run := range path.text.runs {
				if run.stroke != color.Transparent && run.lineJoin == joinstyle.Miter &&
					run.miterLimit == svgMiterLimit {
					return true
				}
			}
		} else if path.stroke != color.Transparent && path.lineJoin == joinstyle.Miter &&
			path.miterLimit == svgMiterLimit {
			return true
		}
	}
	return false
}

// overflows reports whether something of the image is drawn outside its
// size, which is cut off then: a point of a path, wider by half its stroke,
// or the box of a run of a text, from its ascent to its descent.
func (image *SVGImage) overflows(paths []*svgPath, page *Page) bool {
	if image.w <= 0.0 || image.h <= 0.0 {
		return false
	}
	for _, path := range paths {
		if path.filter != nil || image.overflows(path.group, page) {
			return true
		}
		if path.text != nil {
			m := path.text.matrix
			for _, run := range path.text.runs {
				for _, corner := range run.corners(run.fontSize, float32(0.3*run.fontSize)) {
					x, y := svgTransform(m, corner[0], corner[1])
					if image.outside(x, y, 0.0) {
						return true
					}
				}
			}
			continue
		}
		if !image.isWritable(path, page) {
			continue // Not drawn
		}
		margin := float32(0.0)
		if path.stroke != color.Transparent {
			margin = float32(path.strokeWidth / 2.0)
		}
		for _, op := range path.operations {
			if image.outside(op.x, op.y, margin) || op.cmd == 'C' &&
				(image.outside(op.x1, op.y1, margin) || image.outside(op.x2, op.y2, margin)) {
				return true
			}
		}
	}
	return false
}

// outside reports whether a point is outside the size of the image, by more
// than a hundredth of a point and the margin.
func (image *SVGImage) outside(px, py, margin float32) bool {
	e := 0.01 + margin
	return px < -e || py < -e || px > image.w+e || py > image.h+e
}

// svgDashPhase returns the dash offset as a PDF writes it, which is not below
// zero: an offset below zero starts as far before the pattern, the same place
// as that far from the end of the pattern (review of 30 October 2026).
func svgDashPhase(path *svgPath) float32 {
	if path.dashOffset >= 0.0 {
		return path.dashOffset
	}
	sum := 0.0
	for _, length := range path.dashArray {
		sum += float64(length)
	}
	phase := math.Mod(float64(path.dashOffset), sum)
	if phase < 0.0 {
		phase += sum
	}
	return float32(math.Abs(phase))
}

// isWritable reports whether a PDF can hold the points, the stroke width, the
// dashes and the clip paths of the path where it is drawn: a transform or a
// scale such as scale(1e30) can take them out of its range, and such a path is
// not drawn.
func (image *SVGImage) isWritable(path *svgPath, page *Page) bool {
	if !fastfloat.IsWritable(path.strokeWidth) {
		return false
	}
	if path.stroke != color.Transparent && path.dashArray != nil {
		for _, length := range path.dashArray {
			if !fastfloat.IsWritable(length) {
				return false
			}
		}
		if !fastfloat.IsWritable(svgDashPhase(path)) {
			return false
		}
	}
	return image.areWritable(path.operations, page) && image.clipsAreWritable(path.clips, page)
}

// clipsAreWritable reports whether a PDF can hold the clip paths.
func (image *SVGImage) clipsAreWritable(clips []*svgPath, page *Page) bool {
	for _, clip := range clips {
		if !image.areWritable(clip.operations, page) {
			return false
		}
		for _, part := range clip.parts {
			for _, run := range part.text.runs {
				if run.clips() && !fastfloat.IsWritable(run.fontSize) {
					return false
				}
				if run.clips() && !svgPiecesAreWritable(image.textPieces(part.text, run, page)) {
					return false
				}
			}
		}
	}
	return true
}

// svgPiecesAreWritable reports whether a PDF can hold the matrices of the text.
func svgPiecesAreWritable(pieces []svgTextPiece) bool {
	for _, piece := range pieces {
		for _, value := range piece.matrix {
			if !fastfloat.IsWritable(value) {
				return false
			}
		}
	}
	return true
}

// areWritable reports whether a PDF can hold the points of the operations.
func (image *SVGImage) areWritable(operations []*svgPathOp, page *Page) bool {
	point := func(x, y float32) bool {
		x += image.x
		y += image.y
		return fastfloat.IsWritable(x) && fastfloat.IsWritable(y) && fastfloat.IsWritable(page.height-y)
	}
	for _, op := range operations {
		if !point(op.x, op.y) || op.cmd == 'C' && (!point(op.x1, op.y1) || !point(op.x2, op.y2)) {
			return false
		}
	}
	return true
}

// DrawOn draws this svgParser image on the specified page.
func (image *SVGImage) DrawOn(page *Page) [2]float32 {
	if page == nil {
		return [2]float32{image.x + image.w, image.y + image.h} // Measured, not drawn
	}
	// A linked image is a Figure in the Link its annotation joins
	var link *structElement
	if image.uri != "" || image.key != "" {
		link = page.beginLink()
	}
	page.AddBDC(structelem.Figure, image.language, image.actualText, image.altDescription)
	paths := image.chosenPaths(page.pdf.language)
	if len(image.switches) > 0 { // What is chosen can be other than before
		image.forgetFilters()
	}
	for _, drawn := range [][]*svgPath{paths, image.clipShapes, image.recoloredTexts} {
		for _, path := range drawn {
			if path.text != nil {
				// A font PDFjet carries would not reach the resources of a page
				// that was read: the text was lost, or the PDF did not open.
				if image.font == nil && page.pageObj != nil {
					page.pdf.fail("The text of an SVG on a page read from a PDF needs a font: " +
						"set one with SetFont, and add it to the page with AddFontResource.")
					page.AddEMC()
					page.endLink(link)
					return [2]float32{image.x + image.w, image.y + image.h}
				}
				path.text.choose()
				for _, run := range path.text.runs {
					run.font = image.fontOf(run, page.pdf)
				}
				path.text.place()
			}
		}
	}
	// A path that sets no dash, cap or join has the ones of SVG, not the caller's,
	// which dashed its lines. Written only when the page has others.
	reset := page.strokeDashPattern != "[] 0" || page.lineCapStyle != capstyle.Butt ||
		page.lineJoinStyle != joinstyle.Miter
	if reset {
		page.SaveGraphicsState()
		page.SetDefaultStrokeDashPattern()
		page.SetLineCapStyle(capstyle.Butt)
		page.SetLineJoinStyle(joinstyle.Miter)
	}
	// The miter limit, set once: a stroked map has as many paths as a PDF
	// would hold, and the few with another limit set their own.
	miter := image.strokesMiters(paths, page)
	if miter {
		page.SaveGraphicsState()
		page.appendFloat32(svgMiterLimit)
		page.appendString(" M\n")
	}
	clip := image.overflows(paths, page)
	if clip {
		page.SaveGraphicsState()
		page.ClipRect(image.x, image.y, image.w, image.h)
	}
	image.drawnPieces = image.shadingPieces
	image.drawnTiles = make(map[*svgTile]*pageForm)
	image.filterWork = 0
	if image.filtered == nil {
		image.filtered = make(map[*svgPath][]svgFilterPart)
		image.filterPictures = make(map[string]*ImageData)
	}
	image.drawPaths(paths, page)
	if clip {
		page.RestoreGraphicsState()
	}
	if miter {
		page.RestoreGraphicsState()
	}
	if reset {
		page.RestoreGraphicsState()
	}
	page.SetFigureBoundingBox(image.x, image.y, image.w, image.h)
	page.AddEMC()
	page.endLink(link)
	if image.uri != "" || image.key != "" {
		page.addAnnotation(newLinkAnnotation(image.x, image.y, image.x+image.w, image.y+image.h,
			image.uri, image.key, image.language, image.actualText, image.altDescription, link))
	}
	return [2]float32{image.x + image.w, image.y + image.h}
}
