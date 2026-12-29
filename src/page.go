//
// page.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.
//

package pdfjet

// Floating point: every float multiplication in this file is wrapped in
// float32(...) or float64(...) on purpose, so that Go's arm64 compiler does
// not fuse it with an addition and round otherwise than amd64 and the other
// ports. Keep the wrapping; see "Floating point on ARM" in README.md.
// check-no-fma.sh fails if one is removed.

import (
	"encoding/hex"
	"fmt"
	"log"
	"math"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"unicode"
	"unicode/utf16"
	"unicode/utf8"

	"github.com/edragoev1/pdfjet/v9/src/blendmode"
	"github.com/edragoev1/pdfjet/v9/src/capstyle"
	"github.com/edragoev1/pdfjet/v9/src/color"
	"github.com/edragoev1/pdfjet/v9/src/corefont"
	"github.com/edragoev1/pdfjet/v9/src/internal/compressor"
	"github.com/edragoev1/pdfjet/v9/src/internal/fastfloat"
	"github.com/edragoev1/pdfjet/v9/src/internal/single"
	"github.com/edragoev1/pdfjet/v9/src/internal/token"
	"github.com/edragoev1/pdfjet/v9/src/joinstyle"
	"github.com/edragoev1/pdfjet/v9/src/pagesize"
	"github.com/edragoev1/pdfjet/v9/src/pathoperator"
	"github.com/edragoev1/pdfjet/v9/src/shape"
	"github.com/edragoev1/pdfjet/v9/src/structelem"
)

// Page is used to create PDF page objects.
//
// Please note:
//   - The coordinate (0.0, 0.0) is the top left corner of the page.
//   - Page sizes are in points; 1 point is 1/72 inch.
type Page struct {
	pdf           *PDF
	buf           []byte
	rotateDegrees float32
	pageObj       *PDFobj
	objNumber     int
	renderingMode int
	// On a page that was read: what the names of the resources of the PDF are
	// raised by, past the names it holds, and the resources drawn with
	resourceBase  int
	readResources []readResource
	readNames     map[string]bool // Those of the readResources
	form          *formDrawing    // The form being drawn, or nil
	// Whether a text rendering mode other than 0 was written
	renderingModeSet bool
	width            float32
	height           float32

	cropBox  []float32
	bleedBox []float32
	trimBox  []float32
	artBox   []float32

	penColor   [3]float32
	brushColor [3]float32
	// True when the content has set the brush or the pen to the RGB color above,
	// so setting it again writes nothing. False on a new page, whose colors are
	// not written yet, and after a CMYK color. The pen width and the font of the
	// text are kept the same way, and q and Q save and restore all of them, as
	// they save and restore the graphics state of the PDF.
	brushColorWritten bool
	penColorWritten   bool
	penWidthWritten   bool
	writtenFont       *Font // The font of the last Tf, or nil
	writtenFontSize   float32
	// The size was written as it is, for SVG text, not rounded to two places
	writtenFontPrecise bool

	tmx [4]float32
	// The bytes of the text matrix, written for every string while the page
	// has a text rotation. SetTextRotation fills them, and DrawString reads
	// them only where tmx is not the identity, which is only after it ran.
	tm0 []byte
	tm1 []byte
	tm2 []byte
	tm3 []byte

	textFontSize float32 // The font size of the text drawn last
	textRise     float32
	// The font of the string of glyphs being drawn when it kerns, and the
	// glyph drawn last, or -1: appendGlyph puts the kerning of each pair
	// between the two glyphs. For a core font, the code of the character
	// drawn last.
	kernFont     *Font
	kernPrevious int
	// kernChain is true while colored text is drawn, word by word: the
	// kerning goes on from the last glyph of a word to the first of the next,
	// as StringWidth measures the whole text.
	kernChain bool

	penWidth          float32
	lineCapStyle      capstyle.CapStyle
	lineJoinStyle     joinstyle.JoinStyle
	strokeDashPattern string
	savedStates       []*savedState // The states that SaveGraphicsState saved
	// The borders of the cells of the table being drawn on the page, which
	// the table writes as continuous lines, or nil.
	tableLines *tableLines
	// penChanges counts the calls that set the pen, so that the table can
	// tell whether the pen was set after the borders of the last cell it kept.
	penChanges int

	contents     []int
	annots       []*annotationObject
	destinations []*Destination
	structures   []*structElement
	mcidNumbers  []int // The number of the element of each marked content

	mcid int

	// The markedContentDepth of the outermost artifact or figure, whose
	// content is marked no further, or 0 outside of both.
	// Content inside an artifact is not tagged, so an AddBDC there writes
	// nothing, and neither does its AddEMC.
	artifactDepth int

	// The structure element that the elements of AddBDC and addAnnotation
	// become the kids of, like a table cell, or nil for the Document element.
	structParent *structElement
	// The elements that BeginStructElement was called for and EndStructElement
	// has not been called for yet, innermost last.
	structElementStack []*structElement
	// While this is set, the marked content of what is drawn belongs to it
	// rather than to an element of its own: a paragraph is one element,
	// however many words it is drawn one at a time.
	mcidParent *structElement
	// The element of the text line with an alternate description that is
	// being drawn among the words of mcidParent; see describedWords.
	words *structElement
	// The figure AddBDC began last, whose bounding box SetFigureBoundingBox
	// sets, or nil.
	figure *structElement
	// The text line that the text line being drawn is a piece of, or nil; and
	// the text line of the Figure that AddBDC made last, with the Figure. See
	// figurePiece.
	pieceOf      *TextLine
	pieces       *TextLine
	piecesFigure *structElement

	// The transform of the containers that what is drawn is in, which moves,
	// turns and scales it with its cm operators, or nil outside of one: a
	// point x, y of the drawing is at t[0]*x + t[2]*y + t[4], t[1]*x +
	// t[3]*y + t[5] on the page, from its top left corner. The rectangles of
	// the links and the bounding boxes of the figures drawn in a container
	// are moved with it, as the content stream does not move them.
	transform *[6]float32

	markedContentDepth int      // The AddBDC and AddArtifactBMC calls that AddEMC has not ended yet
	added              bool     // True once the page is added to its PDF
	written            bool     // True once the page content is written to the PDF
	mergedDict         []string // The dictionary of a page merged from a document that was read, or nil
}

// pathEndsOnControlPoint is the message of a path whose last curve has no end.
const pathEndsOnControlPoint = "A path cannot end on a control point: a curve needs a point to end at after its control points."

// maxPDFAStringGlyphs is the most glyphs of a string of PDF/A, of two bytes
// each, and pdfaStringTooLong the message of a text of more.
const (
	maxPDFAStringGlyphs = 16383
	pdfaStringTooLong   = "A text of more than 16383 characters is a string longer than PDF/A allows, " +
		"32767 bytes: draw it as several lines."
)

// curveControlPoints is the message of a curve of the wrong control points.
const curveControlPoints = "A curve of a path has two \"c\" control points, or one \"v\" or \"y\" control point, before the point it ends at."

// pathError returns the error of the control points of the path, or "": a
// curve has two "c" control points, or one "v" or "y" one, and a point to
// end at. A "c" curve of one control point wrote "c" with four numbers, not
// six, which readers refused (review of 12 October 2026, F11).
func pathError(path []*Point) string {
	run := 0
	var operator byte
	for _, point := range path[1:] {
		if point.controlPoint != 0 {
			if run > 0 && point.controlPoint != operator {
				return curveControlPoints
			}
			operator = point.controlPoint
			run++
		} else if run > 0 {
			if (operator == 'c') != (run == 2) || run > 2 {
				return curveControlPoints
			}
			run = 0
		}
	}
	if run > 0 {
		return pathEndsOnControlPoint
	}
	return ""
}

// transformCount is the message of a transform of fewer than six values.
const transformCount = "A transform needs six values: the scale, the skew and the translation of x and y."

// notWritable is the message of a number a PDF cannot hold.
const notWritable = "A coordinate, size or width is NaN, infinite or too large for a PDF."

// Indices in an Android Matrix value array, for Transform.
const (
	MScaleX = iota // Index of the horizontal scale.
	MSkewX         // Index of the horizontal skew.
	MTransX        // Index of the horizontal translation.
	MSkewY         // Index of the vertical skew.
	MScaleY        // Index of the vertical scale.
	MTransY        // Index of the vertical translation.
)

// NewPage creates a page of the specified size and adds it to the PDF.
func NewPage(pdf *PDF, pageSize pagesize.PageSize) *Page {
	return newPage(pdf, pageSize, true)
}

// NewPageDetached creates a page of the specified size without adding it to the PDF.
func NewPageDetached(pdf *PDF, pageSize pagesize.PageSize) *Page {
	return newPage(pdf, pageSize, false)
}

// readResource is a resource of the PDF that a page that was read draws with.
// It goes in the category of the resources of the page, like /ExtGState, under
// the name: the value, or a reference to the object of the PDF with the number.
type readResource struct {
	category string
	name     string
	value    []string
	number   int
	// A fade, a stamp or a group, whose objects Complete adds to the objects
	mask    *readSoftMask
	stamp   *Stamp
	group   *OptionalContentGroup
	form    *pageForm    // A form of an SVG image
	font    *Font        // A font a form draws text in
	picture *readPicture // A picture in an SVG image
}

// inObjects returns true for an object that is among the objects.
func inObjects(obj *PDFobj, objects []*PDFobj) bool {
	return obj != nil && obj.number <= len(objects) && objects[obj.number-1] == obj
}

// readSoftMask is the fade of a gradient of an SVG image drawn on pages that
// were read. Its transparency group and its graphics state are added to the
// objects at Complete, after those of the PDF that was read, which keep their
// numbers: written when it was drawn, the objects could no longer be added.
type readSoftMask struct {
	n       int // The number of its name, past those the page holds
	bbox    string
	content string
	shading string
	state   *PDFobj // The graphics state, once it is added to the objects
	// The group of a mask of an SVG image, in place of the content and the
	// shading, whose alpha is the mask or else its luminosity
	form  *pageForm
	alpha bool
}

// NewPage constructs page object and adds it to the PDF document.
//
// Please note:
//
//   - The coordinate (0.0, 0.0) is the top left corner of the page.
//
//   - Page sizes are in points; 1 point is 1/72 inch.
//
//   - pdf: the pdf object.
//
//   - pageSize: the page size of this page.
//
//   - addPageToPDF: boolean flag.
func newPage(pdf *PDF, pageSize pagesize.PageSize, addToPDF bool) *Page {
	page := new(Page)
	page.pdf = pdf
	page.contents = []int{}
	page.width = pageSize.GetWidth()
	page.height = pageSize.GetHeight()
	page.strokeDashPattern = "[] 0"
	page.penWidth = 1.0 // The PDF default, as no w is written first
	page.tmx = [4]float32{1.0, 0.0, 0.0, 1.0}
	if pdf.completed {
		pdf.fail("The PDF was already completed.")
		return page
	}
	// The page size limits of the PDF specification, in Annex C.
	if !(page.width >= 3 && page.width <= 14400 && page.height >= 3 && page.height <= 14400) {
		pdf.fail("A page must be from 3 to 14400 points wide and high.")
	}
	pdf.pagesCreated++
	if addToPDF {
		pdf.AddPage(page)
	}
	return page
}

// NewPageFromObject creates page object from PDFobj.
func NewPageFromObject(pdf *PDF, pageObj *PDFobj) *Page {
	page := new(Page)
	page.pdf = pdf
	page.pageObj = page.removeComments(pageObj)
	pageSize := pageObj.GetPageSize()
	page.width = pageSize.GetWidth()
	page.height = pageSize.GetHeight()
	page.strokeDashPattern = "[] 0"
	page.penWidth = 1.0 // The PDF default, as no w is written first
	page.tmx = [4]float32{1.0, 0.0, 0.0, 1.0}
	page.resourceBase = pageObj.maxResourceNumber()
	page.SaveGraphicsState()
	if x0, y0 := pageObj.mediaBoxOrigin(); x0 != 0 || y0 != 0 {
		// The page starts at the corner of its /MediaBox: at 0, 0 of a box
		// of [100 100 712 892] the drawing was outside the page (review of
		// 12 October 2026, F2)
		page.appendTranslation(x0, y0)
	}
	if pageObj.gsNumber != -1 {
		page.appendString("/GS")
		page.appendInteger(pageObj.gsNumber + 1)
		page.appendString(" gs\n")
	}
	return page
}

// Complete completes adding content to the existing PDF. The content of the
// page is drawn first, in a q and a Q of its own, so that what it leaves set,
// a scale or a text rendering mode, does not change what is drawn after it;
// and a page with no content gets this one (review of 12 October 2026, F2).
// The stamps, groups of optional content and fades drawn on it are added to
// the objects, once for the pages of the same objects.
func (page *Page) Complete(objects *[]*PDFobj) {
	page.RestoreGraphicsState()
	page.checkBalanced()
	var categories []string // In their order, each of them added to the page once
	entries := make(map[string][]resourceEntry)
	for _, resource := range page.readResources {
		if _, found := entries[resource.category]; !found {
			categories = append(categories, resource.category)
		}
		entries[resource.category] = append(entries[resource.category],
			resourceEntry{resource.name, page.addReadResource(resource, objects)})
	}
	for _, category := range categories {
		page.pageObj.addResourceEntries(category, entries[category], objects)
	}
	if !page.pageObj.wrapContents([]byte("q\n"), append([]byte("Q\n"), page.getContent()...), objects) {
		page.pdf.fail("The /Contents of the page is not a stream or an array of streams: nothing can be drawn on it.")
	}
	// The annotations join the page's own, each under a number of the
	// objects that is written with the PDF, at the corner of the /MediaBox as
	// the content is. They were lost without a word (9.2.4).
	x, y := page.pageObj.mediaBoxOrigin()
	for _, annotation := range page.annots {
		annotation.x1 += x
		annotation.x2 += x
		annotation.y1 += y
		annotation.y2 += y
		placeholder := newPDFobj().setNumber(len(*objects) + 1)
		placeholder.annotation = annotation
		*objects = append(*objects, placeholder)
		if !page.pageObj.addAnnotReference(placeholder.number, *objects) {
			page.pdf.fail("The /Annots of the page is not an array: no annotation can be added to it.")
		}
	}
	page.annots = nil
	// The destinations of the page are known to the PDF the objects are added
	// to or merged into, under the number of the page there: a link to one
	// failed Complete (review of 11 December 2026, B).
	for _, destination := range page.destinations {
		destination.xPosition += x
		destination.yPosition += y
		page.pageObj.destinations = append(page.pageObj.destinations, destination)
	}
	page.destinations = nil
}

// addReadResource returns the value of the resource in the dictionary of its
// category, and adds what it refers to to the objects.
func (page *Page) addReadResource(resource readResource, objects *[]*PDFobj) []string {
	number := resource.number
	if resource.mask != nil {
		return page.addSoftMaskObjects(resource.mask, objects)
	} else if resource.stamp != nil {
		return resource.stamp.addToObjects(objects)
	} else if resource.group != nil {
		return resource.group.addToObjects(objects)
	} else if resource.form != nil {
		return resource.form.addToObjects(page, objects)
	} else if resource.picture != nil {
		return resource.picture.addToObjects(objects)
	} else if resource.font != nil {
		number = resource.font.objNumber
		if resource.font.pdf == nil {
			return []string{strconv.Itoa(number), "0", "R"} // A font of the objects
		}
	}
	if number == 0 {
		return resource.value
	}
	written := newPDFobj().setNumber(len(*objects) + 1)
	written.writtenNumber = number
	*objects = append(*objects, written)
	return []string{strconv.Itoa(written.number), "0", "R"}
}

// resourceName returns the name for a resource of the PDF on this page, and
// keeps it for Complete on a page that was read: the resources of the PDF do
// not reach that page, whose own resources have to name it, and its own names
// stay as they are. The graphics states, stamps and optional content drawn on
// such a page had no resource: the alpha was lost, and a stamp did not draw
// (review of 30 October 2026, B2).
func (page *Page) resourceName(category, prefix string, n int, value []string, number int) string {
	return page.readResourceName(readResource{category: category, value: value, number: number}, prefix, n)
}

// readResourceName returns the name of the resource, the prefix and the
// number, and keeps the resource under it on a page that was read, and in a
// form, which names its own.
func (page *Page) readResourceName(resource readResource, prefix string, n int) string {
	if page.pageObj != nil {
		n += page.resourceBase
	}
	resource.name = prefix + strconv.Itoa(n)
	page.keepResource(resource)
	return resource.name
}

// keepResource keeps the resource under its name, once, for the form being
// drawn, or else for the page that was read.
func (page *Page) keepResource(resource readResource) {
	resources, names := &page.readResources, &page.readNames
	if page.form != nil {
		resources, names = &page.form.resources, &page.form.names
	} else if page.pageObj == nil {
		return
	}
	if (*names)[resource.name] {
		return
	}
	if *names == nil {
		*names = make(map[string]bool)
	}
	(*names)[resource.name] = true
	*resources = append(*resources, resource)
}

// checkBalanced records a SaveGraphicsState without its RestoreGraphicsState,
// or an AddBDC or AddArtifactBMC without its AddEMC, before the page content
// is written.
func (page *Page) checkBalanced() {
	if len(page.savedStates) != 0 {
		page.pdf.fail("A page ends with a SaveGraphicsState that has no RestoreGraphicsState.")
	}
	if page.markedContentDepth != 0 {
		page.pdf.fail("A page ends with an AddBDC or AddArtifactBMC that has no AddEMC.")
	}
}

// open returns true if the page content can still be written; drawing on a
// page that was written to the PDF would be lost.
func (page *Page) open() bool {
	if page.written {
		page.pdf.fail("The page was already written to the PDF: " +
			"draw on a page before creating the next page or completing the PDF.")
		return false
	}
	return true
}

// newMergedPage returns a page merged from a document that was read. Its
// dictionary is written when the PDF is completed, under the object number
// reserved for it, and nothing can be drawn on it.
func newMergedPage(pdf *PDF, objNumber int, mergedDict []string) *Page {
	page := new(Page)
	page.pdf = pdf
	page.objNumber = objNumber
	page.mergedDict = mergedDict
	page.added = true
	page.written = true
	return page
}

// removeComments removes object dictionary comments.
func (page *Page) removeComments(obj *PDFobj) *PDFobj {
	list := make([]string, 0)
	comment := false
	for _, str := range obj.dict {
		if str == "%" {
			comment = true
		} else {
			if strings.HasPrefix(str, "/") {
				comment = false
				list = append(list, str)
			} else {
				if !comment {
					list = append(list, str)
				}
			}
		}
	}
	obj.dict = list
	return obj
}

// AddCoreFontResource adds core font to the PDF objects.
func (page *Page) AddCoreFontResource(coreFont *corefont.CoreFont, objects *[]*PDFobj) *Font {
	return page.pageObj.AddCoreFontResource(coreFont, objects)
}

// AddImageResource adds an image to the PDF objects.
func (page *Page) AddImageResource(image *Image, objects *[]*PDFobj) {
	page.pageObj.AddImageResource(image, objects)
}

// AddFontResource adds font to the PDF objects.
func (page *Page) AddFontResource(font *Font, objects *[]*PDFobj) {
	page.pageObj.AddFontResource(font, objects)
}

func (page *Page) getContent() []byte {
	return page.buf
}

// AddDestination adds destination to this page.
//   - name: The destination name.
//   - yPosition: The vertical position of the destination on this page.
func (page *Page) AddDestination(name string, yPosition float32) *Destination {
	return page.AddDestinationAt(name, 0.0, yPosition)
}

// AddDestinationAt adds destination to this page.
//   - name: The destination name.
//   - xPosition: The horizontal position of the destination on this page.
//   - yPosition: The vertical position of the destination on this page.
func (page *Page) AddDestinationAt(name string, xPosition, yPosition float32) *Destination {
	// Moved and turned with the containers it is drawn in, as a link is
	xPosition, yPosition = page.transformed(xPosition, yPosition)
	dest := newDestination(name, xPosition, page.height-yPosition)
	page.destinations = append(page.destinations, dest)
	return dest
}

// GetWidth returns the width of this page.
func (page *Page) GetWidth() float32 {
	return page.width
}

// GetHeight returns the height of this page.
func (page *Page) GetHeight() float32 {
	return page.height
}

// DrawLine draws a line on the page, using the current color, between the points (x1, y1) and (x2, y2).
func (page *Page) DrawLine(x1, y1, x2, y2 float32) {
	page.MoveTo(x1, y1)
	page.LineTo(x2, y2)
	page.StrokePath()
}

// DrawString draws the string in black at the x, y location. The fallback font
// is used for the characters the main font does not have.
func (page *Page) DrawString(font, fallbackFont *Font, fontSize float32, text string, x, y float32) {
	page.drawStringUsingHighlightColors(font, fallbackFont, fontSize, text, x, y, [3]float32{0.0, 0.0, 0.0}, nil)
}

// DrawStringUsingFontSize draws a string using the specified font and font size
// at the x, y location. The baseline of the leftmost character is at (x, y).
func (page *Page) DrawStringUsingFontSize(
	font *Font, fontSize float32, text string, x, y float32) {
	page.drawString(font, fontSize, text, x, y, [3]float32{0.0, 0.0, 0.0}, nil)
}

// drawStringUsingHighlightColors draws the text given by the specified string,
// using the specified main font and the current brush color.
// If the main font is missing some glyphs - the fallback font is used.
// The baseline of the leftmost character is at position (x, y) on the page.
func (page *Page) drawStringUsingHighlightColors(
	font, fallbackFont *Font, fontSize float32, text string, x, y float32, brush [3]float32, colors map[string]int32) {
	// A fallback font that is the font itself, as a TextLine has by default,
	// draws every character with the font: one run, drawn as with no fallback
	// font, without asking each character which font has it (9 October 2026)
	if font.isCJK || fallbackFont == nil || fallbackFont.isCJK || fallbackFont == font {
		page.drawString(font, fontSize, text, x, y, brush, colors)
	} else {
		// Each run of the characters drawn with one font is drawn after the run before it.
		activeFont := font
		start := 0
		for i := 0; i < len(text); {
			_, size := utf8.DecodeRuneInString(text[i:])
			if charFont := fontOf(font, fallbackFont, activeFont, text, i); charFont != activeFont {
				run := text[start:i]
				page.drawString(activeFont, fontSize, run, x, y, brush, colors)
				x += activeFont.StringWidth(fontSize, run)
				start = i
				activeFont = charFont
			}
			i += size
		}
		page.drawString(activeFont, fontSize, text[start:], x, y, brush, colors)
	}
}

// drawString draws the text given by the specified string,
// using the specified font and the current brush color.
// The baseline of the leftmost character is at position (x, y) on the page.
//
//   - font: the font to use.
//   - str: the string to be drawn.
//   - x: the x coordinate.
//   - y: the y coordinate.
func (page *Page) drawString(
	font *Font, fontSize float32, str string, x, y float32, brush [3]float32, colors map[string]int32) {
	if str == "" {
		return
	}
	page.appendString("BT\n")
	page.setTextFont(font, fontSize)

	// Tr is graphics state and lasts past ET, so once a mode other than 0 is
	// written, every text after it writes its mode, 0 too (review of 12
	// October 2026, F1).
	if page.renderingMode != 0 || page.renderingModeSet {
		page.renderingModeSet = page.renderingModeSet || page.renderingMode != 0
		page.appendInteger(page.renderingMode)
		page.appendString(" Tr\n")
	}

	if font.skew15 &&
		page.tmx[0] == 1.0 &&
		page.tmx[1] == 0.0 &&
		page.tmx[2] == 0.0 &&
		page.tmx[3] == 1.0 {
		var skew float32 = 0.26
		page.appendFloat32(page.tmx[0])
		page.appendString(" ")
		page.appendFloat32(page.tmx[1])
		page.appendString(" ")
		page.appendFloat32(page.tmx[2] + skew)
		page.appendString(" ")
		page.appendFloat32(page.tmx[3])
		page.appendString(" ")
		page.appendFloat32(x)
		page.appendString(" ")
		page.appendFloat32(page.height - y)
		page.appendString(" Tm\n")
	} else if page.tmx[0] == 1.0 && page.tmx[1] == 0.0 &&
		page.tmx[2] == 0.0 && page.tmx[3] == 1.0 {
		// BT sets the line matrix to the identity, which is the text matrix
		// here, so Td puts the text where Tm would, in fewer bytes.
		page.setTextLocation(x, y)
	} else {
		page.appendByteArray(page.tm0)
		page.appendString(" ")
		page.appendByteArray(page.tm1)
		page.appendString(" ")
		page.appendByteArray(page.tm2)
		page.appendString(" ")
		page.appendByteArray(page.tm3)
		page.appendString(" ")
		page.appendFloat32(x)
		page.appendString(" ")
		page.appendFloat32(page.height - y)
		page.appendString(" Tm\n")
	}

	if colors == nil {
		page.SetBrushColorRGB(brush)
		page.showString(font, str)
	} else {
		page.drawColoredString(font, str, brush, colors)
	}
	page.appendString("ET\n")
}

// drawSVGText draws the string of an SVG image with the text matrix, in the
// brush color, or stroked in the pen color and width for the rendering mode 1.
func (page *Page) drawSVGText(font *Font, fontSize float32, pieces []svgTextPiece, mode int) {
	page.appendString("BT\n")
	page.setPreciseTextFont(font, fontSize)
	if mode != 0 || page.renderingModeSet {
		page.renderingModeSet = true
		page.appendInteger(mode)
		page.appendString(" Tr\n")
	}
	for _, piece := range pieces {
		page.showSVGText(font, piece.text, piece.matrix)
	}
	page.appendString("ET\n")
}

// showSVGText shows the string of an SVG image with the text matrix.
func (page *Page) showSVGText(font *Font, str string, tm [6]float32) {
	// The scale and the rotation need more than hundredths, as in appendPrecise.
	for i, value := range tm {
		if i < 4 {
			page.appendPrecise(value)
		} else {
			page.appendFloat32(value)
		}
		page.appendString(" ")
	}
	page.appendString("Tm\n")
	page.showString(font, str)
}

// beginSVGClipText begins a text object whose glyphs clip what is drawn after
// it, by the rendering mode 7 of ISO 32000-1, 9.3.6: at its ET they are one
// path, filled by the nonzero rule, which the clip path is intersected with.
// The graphics state saved around it brings the mode back.
func (page *Page) beginSVGClipText() {
	page.appendString("BT\n")
	page.renderingModeSet = true
	page.appendString("7 Tr\n")
}

// addSVGClipText adds the string of an SVG image to the text object begun by
// beginSVGClipText.
func (page *Page) addSVGClipText(font *Font, fontSize float32, pieces []svgTextPiece) {
	page.setPreciseTextFont(font, fontSize)
	for _, piece := range pieces {
		page.showSVGText(font, piece.text, piece.matrix)
	}
}

// The hooks that a build with the texttrace tag sets, in texttrace.go, to
// record the text the examples draw: .github/scripts/check-example-text.py
// compares it with the text extracted from the PDFs. They are nil otherwise.
var (
	traceText     func(owner any, font *Font, text string) // The owner is a *Page or a *Stamp.
	traceStamp    func(stamp *Stamp, page *Page)
	traceComplete func(pdf *PDF)
)

func (page *Page) drawASCIIString(font *Font, text string) {
	if traceText != nil {
		traceText(page, font, text)
	}
	runes := font.withoutIgnorables([]rune(text))
	if len(runes) == 0 {
		return
	}
	// The code of each character is looked up once, as the next one of the
	// kerning pair before it is the first one of the pair after it.
	c1 := font.coreFontCode(runes[0])
	for i := range runes {
		page.appendByteAsHex(byte(c1))
		if i == len(runes)-1 {
			break
		}
		c2 := font.coreFontCode(runes[i+1])
		if font.kernPairs {
			kerning := font.kerning(c1, c2)
			if kerning != 0 {
				page.appendString(">")
				page.appendInteger(-kerning)
				page.appendString("<")
			}
		}
		c1 = c2
	}
}

func (page *Page) drawUnicodeString(font *Font, text string) {
	if traceText != nil {
		traceText(page, font, text)
	}
	if !page.ownsFont(font) {
		// Refused, and not drawn: drawing reads what the font recorded for
		// its own PDF, which another goroutine may be changing (review of
		// 12 October 2026, S1).
		page.pdf.fail("The font belongs to another PDF.")
		return
	}
	runes := []rune(text)
	if font.kerns() {
		if !page.kernChain || page.kernFont != font {
			page.kernPrevious = -1
		}
		page.kernFont = font
		if !page.kernChain {
			defer func() { page.kernFont = nil }()
		}
	}
	if page.pdf.isPDFA() && len(runes) > maxPDFAStringGlyphs {
		// A string of PDF/A is 32767 bytes at most, and a glyph two of them:
		// a TextLine of 16384 characters failed veraPDF (review of
		// 12 October 2026, W1)
		page.pdf.fail(pdfaStringTooLong)
	}
	if font.isCJK {
		// A CJK font that is not embedded is drawn by the characters
		// themselves, through a UCS-2 CMap, with the glyphs of the reader's
		// font. PDFjet does not know which characters that font has, and so
		// has no .notdef to draw: a character past its range is a space.
		// What it does not draw, see isNotDrawn, is left out.
		for _, c1 := range runes {
			if !isNotDrawn(c1) {
				if c1 < font.firstChar || c1 > font.lastChar {
					page.appendCodePointAsHex(0x0020)
				} else {
					page.appendCodePointAsHex(int(c1))
				}
			}
		}
	} else if glyphs, ok := font.ligatedRunes(runes); ok {
		page.appendLigatedGlyphs(font, runes, glyphs)
	} else if needsShaping(font, runes) || !page.appendPlainGlyphs(font, runes) {
		// The marks are moved to where the GPOS table of the font puts them, the
		// characters Bidi mirrored, each after an RLM, are given the characters
		// they stand for as actual text, and a zero width non-joiner or joiner
		// that the font has no glyph for is put in the actual text of the glyph
		// before it. A font that has a glyph for it draws the glyph, which has
		// no width.
		codePoints := make([]rune, 0, len(runes))
		gids := make([]int, 0, len(runes))
		var mirroredAt []bool
		var joiners []rune
		var runEdge []bool // An LRM before the glyph at the index
		hasMarks := false
		hasNotdef := false
		afterRLM := false
		for _, c1 := range runes {
			if c1 == 0x200F { // RLM
				afterRLM = true
			} else if c1 == 0x200E { // LRM
				// Bidi puts an LRM on each side of the brackets of a right to
				// left pair around left to right text; the glyphs between the
				// two are drawn in one span, see appendRun.
				if runEdge == nil {
					runEdge = make([]bool, len(runes)+1)
				}
				runEdge[len(codePoints)] = true
			} else if (c1 == 0x200C || c1 == 0x200D) && font.unicodeToGID.get(c1) == 0 {
				// A ZWNJ or ZWJ the font has no glyph for goes with the glyph
				// before it. One with nothing before it is left out.
				if len(codePoints) > 0 {
					if joiners == nil {
						joiners = make([]rune, len(runes))
					}
					joiners[len(codePoints)-1] = c1
				}
			} else if gid, drawn := font.drawnGlyph(c1); drawn {
				if _, ok := mirrored(c1); afterRLM && ok {
					if mirroredAt == nil {
						mirroredAt = make([]bool, len(runes))
					}
					mirroredAt[len(codePoints)] = true
				}
				afterRLM = false
				codePoints = append(codePoints, c1)
				gids = append(gids, gid)
				if page.ownsFont(font) {
					font.useChar(c1, gids[len(gids)-1])
				}
				hasMarks = hasMarks || isMark(c1)
				hasNotdef = hasNotdef || isMissing(font, codePoints, len(gids)-1)
			}
		}
		var offsets []int
		if hasMarks && font.gpos != nil {
			offsets = markOffsets(font, codePoints, gids)
		} else if mirroredAt == nil && joiners == nil && runEdge == nil && !hasNotdef {
			for _, gid := range gids {
				page.appendGlyph(font, gid)
			}
			return
		}
		n := len(gids)
		i := 0
		for i < n {
			if runEdge != nil && runEdge[i] {
				j := i + 1
				for j < n && !runEdge[j] {
					j++
				}
				page.appendRun(font, codePoints, gids, offsets, joiners, i, j)
				runEdge[j] = false
				i = j
				continue
			}
			end := i + 1
			if codePoints[i] != 0x20 {
				for end < n && codePoints[end] != 0x20 && (runEdge == nil || !runEdge[end]) {
					end++
				}
			}
			// A glyph with a joiner after it is drawn in a span of its own, and
			// so are the mirrored characters at the ends of a word with moved
			// marks, like its brackets: MuPDF leaves out or repeats text when
			// the glyphs of a span do not match its actual text one by one.
			k := i
			for k < end {
				j := k
				for j < end && (joiners == nil || joiners[j] == 0) {
					j++
				}
				page.appendWord(font, codePoints, gids, mirroredAt, offsets, k, j)
				if j < end {
					page.appendGlyphWithActualText(font, codePoints, gids, offsets, mirroredAt, joiners, j)
				}
				k = j + 1
			}
			i = end
		}
	}
}

// appendLigatedGlyphs draws the glyphs of text that needs no shaping, with its
// ligatures. A glyph copied as another text, a ligature's or a character's,
// is drawn in a span with its own text as its actual text.
func (page *Page) appendLigatedGlyphs(font *Font, runes []rune, glyphs []ligatedGlyph) {
	owns := page.ownsFont(font)
	for _, g := range glyphs {
		var another bool
		var text string
		if g.end-g.start == 1 {
			c := runes[g.start]
			if owns {
				another = font.useCharDrawnAsAnother(c, g.gid)
			} else {
				another = font.drawnAsAnother(c)
			}
			if another {
				text = textOf(font, c)
			}
		} else {
			text = string(runes[g.start:g.end])
			if font.program != nil {
				if owns {
					another = font.program.useLigature(g.gid, text)
				} else {
					another = font.program.ligatureDrawnAsAnother(g.gid, text)
				}
			}
		}
		if !another {
			page.appendGlyph(font, g.gid)
			continue
		}
		page.appendString("> Tj\n/Span <</ActualText <")
		page.appendString(toUTF16Hex(text))
		page.appendString(">>> BDC\n<")
		page.appendGlyph(font, g.gid)
		page.appendString("> Tj\nEMC\n<")
	}
}

// appendPlainGlyphs draws the glyphs of text that needs no shaping, and
// returns true. It draws nothing and returns false when a glyph is drawn for
// another character too, which is drawn in a span of its own.
func (page *Page) appendPlainGlyphs(font *Font, runes []rune) bool {
	start := len(page.buf)
	// The glyph kerned with before the text, which the shaping path kerns
	// with again: the last of the word before it, in colored text
	kernPrevious := page.kernPrevious
	owns := page.ownsFont(font)
	for _, c1 := range runes {
		ascii := c1 >= 0x20 && c1 < 0x7F && font.asciiGID[c1-0x20] != 0
		if ascii && owns && font.asciiPlain[c1-0x20] {
			page.appendGlyph(font, int(font.asciiGID[c1-0x20]))
			continue
		}
		if gid, drawn := font.drawnGlyph(c1); drawn {
			var another bool
			if owns {
				another = font.useCharDrawnAsAnother(c1, gid)
			} else {
				another = font.drawnAsAnother(c1)
			}
			if another {
				page.buf = page.buf[:start]
				page.kernPrevious = kernPrevious
				return false
			}
			if ascii && owns {
				font.asciiPlain[c1-0x20] = true
			}
			page.appendGlyph(font, gid)
		}
	}
	return true
}

// appendRun draws the glyphs of a left to right run in brackets, nested in
// right to left text, in a marked content span with the text of the run
// between two left-to-right marks as its actual text. Poppler and MuPDF then
// keep the brackets with the run when the text is copied; with the brackets
// in spans of their own, or mirrored back like the other brackets, they come
// out the wrong way round. No glyph stands in for the marks: MuPDF moves the
// first bracket to the right to left text when one does. A zero width
// non-joiner or joiner the font has no glyph for is in the actual text after
// the glyph before it, as in a word: it was left out (review of 12 October
// 2026, T7).
func (page *Page) appendRun(font *Font, codePoints []rune, gids, offsets []int, joiners []rune, start, end int) {
	var text strings.Builder
	text.WriteRune(0x200E)
	for k := start; k < end; k++ {
		text.WriteString(textOf(font, codePoints[k]))
		if joiners != nil && joiners[k] != 0 {
			text.WriteRune(joiners[k])
		}
	}
	text.WriteRune(0x200E)
	page.appendString("> Tj\n/Span <</ActualText <")
	page.appendString(toUTF16Hex(text.String()))
	page.appendString(">>> BDC\n<")
	for k := start; k < end; k++ {
		if offsets == nil || (offsets[2*k] == 0 && offsets[2*k+1] == 0) {
			page.appendGlyph(font, gids[k])
		} else {
			page.appendMovedGlyph(font, gids[k], offsets[2*k], offsets[2*k+1])
		}
	}
	page.appendString("> Tj\nEMC\n<")
}

// appendWord draws the glyphs of a word, or of the part of a word before a
// joiner, in a marked content span with the text of the word when it has moved
// marks, with the mirrored characters and the .notdef glyphs at its ends in
// spans of their own. A glyph drawn for another character stays in the
// word's span, whose actual text gives its character: in a span of its own,
// the word's span began with a moved mark, after a space that stands for
// it, and the word was copied with a space inside it (review of 12 October
// 2026, T1).
func (page *Page) appendWord(
	font *Font, codePoints []rune, gids []int, mirroredAt []bool, offsets []int, i, end int) {
	atEnd := func(k int) bool {
		return (mirroredAt != nil && mirroredAt[k]) || font.lacks(codePoints[k])
	}
	wordStart, wordEnd := i, end
	for wordStart < wordEnd && atEnd(wordStart) {
		wordStart++
	}
	for wordEnd > wordStart && atEnd(wordEnd-1) {
		wordEnd--
	}
	if offsets != nil && isMoved(offsets, wordStart, wordEnd) {
		page.appendGlyphs(font, codePoints, gids, mirroredAt, i, wordStart)
		page.appendWordWithMovedMarks(font, codePoints, gids, offsets, wordStart, wordEnd)
		page.appendGlyphs(font, codePoints, gids, mirroredAt, wordEnd, end)
	} else {
		page.appendGlyphs(font, codePoints, gids, mirroredAt, i, end)
	}
}

// appendGlyphs draws the glyphs from start to end, each character Bidi mirrored
// and each .notdef glyph in a span of its own.
func (page *Page) appendGlyphs(font *Font, codePoints []rune, gids []int, mirroredAt []bool, start, end int) {
	for k := start; k < end; k++ {
		if inOwnSpan(font, codePoints, mirroredAt, k) {
			page.appendGlyphWithActualText(font, codePoints, gids, nil, mirroredAt, nil, k)
		} else {
			page.appendGlyph(font, gids[k])
		}
	}
}

// appendGlyphWithActualText draws a glyph in a marked content span that has the
// text it stands for as its actual text: the character Bidi mirrored, since
// text extraction reverses right to left text but does not mirror the brackets
// back, or the text of the glyph followed by the zero width non-joiner or
// joiner after it, which the font has no glyph for. A space glyph that takes no
// room stands in for the joiner, so that the span has a glyph for each
// character of its actual text but the last: MuPDF pairs the characters with
// the glyphs, and repeats text when a glyph matches its character after one
// that does not. Poppler takes the actual text as it is.
func (page *Page) appendGlyphWithActualText(
	font *Font, codePoints []rune, gids []int, offsets []int, mirroredAt []bool, joiners []rune, k int) {
	c := codePoints[k]
	var joiner rune
	if joiners != nil {
		joiner = joiners[k]
	}
	var text strings.Builder
	if mirroredAt != nil && mirroredAt[k] {
		m, _ := mirrored(c)
		text.WriteRune(m)
	} else {
		text.WriteString(textOf(font, c))
	}
	if joiner != 0 {
		text.WriteRune(joiner)
	}
	page.appendString("> Tj\n/Span <</ActualText <")
	page.appendString(toUTF16Hex(text.String()))
	page.appendString(">>> BDC\n")
	if offsets != nil && (offsets[2*k] != 0 || offsets[2*k+1] != 0) {
		page.appendString("<")
		page.appendMovedGlyph(font, gids[k], offsets[2*k], offsets[2*k+1])
		page.appendString("> Tj\n")
	} else {
		page.appendString("<")
		page.appendGlyph(font, gids[k])
		page.appendString("> Tj\n")
	}
	if joiner != 0 {
		space := font.unicodeToGID.get(0x0020)
		page.appendString("[<")
		page.appendGlyphUnkerned(font, space)
		page.appendString("> ")
		page.appendFloat32(float32(1000.0*float32(font.glyphAdvance(space))) / float32(font.unitsPerEm))
		page.appendString("] TJ\n")
	}
	page.appendString("EMC\n<")
}

// textOf returns the text the glyph of the character maps to: a control
// character is a space, as it is drawn, and an Arabic letter form is its
// letter. A character the font does not have is itself, though it is drawn
// with .notdef, so that a copy of the text is the text that was written.
func textOf(font *Font, c rune) string {
	if isControl(c) {
		return " "
	} else if letters := lettersOf(c); letters != nil {
		return string(letters)
	}
	return string(c)
}

// glyphOf returns the glyph ID the character is drawn with: that of a space
// for a control character, which has no glyph to draw, and for a character
// the font does not have the glyph missingGlyph gives, .notdef in a document
// of no compliance, so that a reader sees a box where the character is
// missing and not a space, as other PDF writers draw it.
func glyphOf(font *Font, c rune) int {
	if isControl(c) {
		return font.unicodeToGID.get(0x0020)
	}
	if font.lacks(c) {
		return font.missingGlyph()
	}
	return font.unicodeToGID.get(c)
}

// isMissing returns true if the character at k is one the font does not have,
// which is drawn with the glyph missingGlyph gives. The ToUnicode map of the
// font maps that glyph to U+FFFD or to the character it is, so it is drawn in
// a span whose actual text is the character that is missing. A character whose
// glyph the ToUnicode map gives another character is drawn in such a span too.
func isMissing(font *Font, codePoints []rune, k int) bool {
	return font.lacks(codePoints[k]) || font.drawnAsAnother(codePoints[k])
}

// inOwnSpan returns true if the glyph at k is drawn in a marked content span
// of its own, with the text it stands for as its actual text: a character Bidi
// mirrored, and a character the font does not have.
func inOwnSpan(font *Font, codePoints []rune, mirroredAt []bool, k int) bool {
	return (mirroredAt != nil && mirroredAt[k]) || isMissing(font, codePoints, k)
}

// markOffsets returns the offsets that move the marks to where the GPOS table
// of the font puts them, dx and dy in font units for each glyph. A mark goes on
// the letter or ligature before it. Right to left text is drawn in visual order,
// with the marks before their letter, so a Hebrew or Arabic mark goes on the
// letter after it. A mark that attaches to the mark before it, like a Thai tone
// mark above an upper vowel, goes on that mark instead. The marks of a letter
// are taken in logical order, sorted as HarfBuzz sorts them, so a fatha goes
// above a shadda whichever was typed first.
func markOffsets(font *Font, codePoints []rune, gids []int) []int {
	n := len(gids)
	// Where each glyph is drawn before it is moved, in font units.
	x := make([]int, n)
	for i := 1; i < n; i++ {
		x[i] = x[i-1] + font.glyphAdvance(gids[i-1])
	}
	offsets := make([]int, 2*n)
	// The letter before a mark, and the letter after it, each found once for
	// all the marks beside it: looked for again for each mark, a letter of
	// thousands of marks took seconds.
	before, after := -1, -1
	for i := 0; i < n; i++ {
		if !isMark(codePoints[i]) {
			before = i
			continue
		}
		base := before
		if isRightToLeft(codePoints[i]) {
			if after <= i {
				after = i + 1
				for after < n && isMark(codePoints[after]) {
					after++
				}
			}
			base = after
		}
		if base >= 0 && base < n {
			if offset := markToBaseOffset(font, codePoints[base], gids[base], gids[i]); offset != nil {
				offsets[2*i] = x[base] + offset[0] - x[i]
				offsets[2*i+1] = offset[1]
			}
		}
	}
	order := make([]int, n)
	start := 0
	for start < n {
		if !isMark(codePoints[start]) {
			start++
			continue
		}
		// The marks from start to end - 1 go on the same letter.
		rightToLeft := isRightToLeft(codePoints[start])
		end := start + 1
		for end < n && isMark(codePoints[end]) && isRightToLeft(codePoints[end]) == rightToLeft {
			end++
		}
		count := end - start
		for k := 0; k < count; k++ {
			order[k] = start + k
			if rightToLeft {
				order[k] = end - 1 - k
			}
		}
		// The marks sorted by their order, those of the same order as they
		// were typed. A mark of order 0 is never moved, and no mark moves
		// past it: each run of the marks between them is sorted by itself.
		for a := 0; a < count; {
			if markOrder(codePoints[order[a]]) == 0 {
				a++
				continue
			}
			b := a + 1
			for b < count && markOrder(codePoints[order[b]]) != 0 {
				b++
			}
			slices.SortStableFunc(order[a:b], func(p, q int) int {
				return markOrder(codePoints[p]) - markOrder(codePoints[q])
			})
			a = b
		}
		for k := 1; k < count; k++ {
			placeOnMark(font, gids, x, offsets, order[k], order[k-1])
		}
		start = end
	}
	return offsets
}

// markToBaseOffset returns the offset of the mark from the letter or ligature it
// goes on, in font units, or nil. A font can have the anchors of an isolated
// Arabic letter form only for its letter, which looks the same.
func markToBaseOffset(font *Font, baseCodePoint rune, baseGID, markGID int) []int {
	offset := anchorOffset(font, baseGID, markGID)
	if offset == nil {
		if letter := letterOfIsolatedForm(baseCodePoint); letter != 0 {
			offset = anchorOffset(font, font.unicodeToGID.get(letter), markGID)
		}
	}
	return offset
}

// anchorOffset returns the offset of the mark from the glyph it goes on, from
// the first MarkToBase or MarkToLigature subtable that has an anchor for both,
// or nil.
func anchorOffset(font *Font, baseGID, markGID int) []int {
	g := font.gpos.read()
	for i, marks := range g.markAnchors {
		mark, ok := marks[markGID]
		if !ok {
			continue
		}
		anchors, ok := g.baseAnchors[i][baseGID]
		c := 3 * mark[0]
		if ok && c+2 < len(anchors) && anchors[c] == 1 {
			return []int{anchors[c+1] - mark[1], anchors[c+2] - mark[2]}
		}
	}
	return nil
}

// placeOnMark moves the mark onto the other mark, if the font has an offset for
// the two.
func placeOnMark(font *Font, gids, x, offsets []int, mark, other int) {
	if offset, ok := font.gpos.read().markToMarkOffsets[(gids[other]<<16)|gids[mark]]; ok {
		offsets[2*mark] = offsets[2*other] + x[other] + offset[0] - x[mark]
		offsets[2*mark+1] = offsets[2*other+1] + offset[1]
	}
}

// needsShaping returns true if the text has a character that is more than a
// glyph: an RLM, LRM, ZWNJ or ZWJ, a mark that the GPOS table of the font puts
// in place, or a character the font does not have, whose glyph is drawn with
// the character as its actual text. Marks start at U+0300, so most
// text is looked at once, with no more than two comparisons and the lookup of
// its glyph for each character.
func needsShaping(font *Font, runes []rune) bool {
	for _, c := range runes {
		if c >= 0x20 && c < 0x7F && font.asciiGID[c-0x20] != 0 {
			continue
		}
		if c >= 0x0300 {
			if c >= 0x200C && c <= 0x200F {
				return true
			}
			if font.gpos != nil && isMark(c) {
				return true
			}
		}
		if c != 0xFEFF && !isIgnorable(c) && font.lacks(c) {
			return true
		}
	}
	return false
}

// markChunks is true for each 64 characters of the Basic Multilingual Plane
// that have a mark among them, so that isMark looks a character up in the
// tables of the unicode package only when it can be a mark. Greek and most of
// Cyrillic, like the Latin letters before U+0300, have none.
var markChunks = func() (chunks [1024]bool) {
	for _, table := range []*unicode.RangeTable{unicode.Mn, unicode.Me} {
		for _, r := range table.R16 {
			for c := int(r.Lo); c <= int(r.Hi); c += int(r.Stride) {
				chunks[c>>6] = true
			}
		}
	}
	return
}()

func isMark(c rune) bool {
	if c < 0x10000 && !markChunks[c>>6] {
		return false
	}
	return unicode.In(c, unicode.Mn, unicode.Me)
}

// isRightToLeft returns true if the character is in the blocks of the right to
// left scripts.
func isRightToLeft(c rune) bool {
	return (c >= 0x0590 && c <= 0x08FF) ||
		(c >= 0xFB1D && c <= 0xFDFF) ||
		(c >= 0xFE70 && c <= 0xFEFF) ||
		(c >= 0x10800 && c <= 0x10FFF) ||
		(c >= 0x1E800 && c <= 0x1EFFF)
}

// markOrder returns the order of a mark among the marks of its letter, or 0 for
// a mark that stays where it is: the canonical combining class of the mark,
// changed as in HarfBuzz to put the Hebrew points in the order of the SBL Hebrew
// manual, and the Arabic shadda before the other Arabic vowel marks.
func markOrder(c rune) int {
	if c >= 0x05B0 && c <= 0x05C7 { // Hebrew points
		return hebrewMarkOrder[c-0x05B0]
	}
	if c >= 0x064B && c <= 0x0652 { // Arabic fathatan to sukun
		return arabicMarkOrder[c-0x064B]
	}
	switch c {
	case 0x0670: // ARABIC LETTER SUPERSCRIPT ALEF
		return 35
	case 0x0E38, 0x0E39: // THAI SARA U, SARA UU
		return 103
	case 0x0E3A: // THAI PHINTHU
		return 9
	case 0x0E48, 0x0E49, 0x0E4A, 0x0E4B: // THAI tone marks
		return 107
	case 0x0EB8, 0x0EB9: // LAO VOWEL SIGN U, UU
		return 118
	case 0x0EC8, 0x0EC9, 0x0ECA, 0x0ECB: // LAO tone marks
		return 122
	}
	return 0
}

var hebrewMarkOrder = [...]int{
	22, 15, 16, 17, 23, 18, 19, 20, // U+05B0 sheva to U+05B7 patah
	21, 14, 14, 24, 12, 25, 0, 13, // U+05B8 qamats to U+05BF rafe
	0, 10, 11, 0, 230, 220, 0, 21, // U+05C0 to U+05C7 qamats qatan
}

var arabicMarkOrder = [...]int{
	28, 29, 30, 31, 32, 33, 27, 34, // U+064B fathatan to U+0652 sukun
}

func isMoved(offsets []int, start, end int) bool {
	for k := start; k < end; k++ {
		if offsets[2*k] != 0 || offsets[2*k+1] != 0 {
			return true
		}
	}
	return false
}

// appendWordWithMovedMarks draws a word with moved marks in a marked content
// span that has the text of the word as its actual text. Text extraction would
// otherwise take a moved mark for text above or below the line, and break the
// word there. Poppler puts the actual text where the first glyph of the span is
// drawn, so a word that starts with a moved mark, like a Hebrew or Arabic word
// drawn in visual order, starts with a space drawn back over the space before
// it, and its actual text starts with a space. MuPDF takes the glyphs that match
// the actual text as they are, and leaves out a space drawn over a space.
func (page *Page) appendWordWithMovedMarks(font *Font, codePoints []rune, gids, offsets []int, start, end int) {
	leadingSpace := isMoved(offsets, start, start+1)
	var text strings.Builder
	if leadingSpace {
		text.WriteRune(' ')
	}
	for k := start; k < end; k++ {
		text.WriteString(textOf(font, codePoints[k])) // The text the glyphs map to
	}
	page.appendString("> Tj\n/Span <</ActualText <")
	page.appendString(toUTF16Hex(text.String()))
	page.appendString(">>> BDC\n")
	if leadingSpace {
		space := font.unicodeToGID.get(0x0020)
		page.appendString("[")
		page.appendFloat32(float32(1000*float32(font.glyphAdvance(space))) / float32(font.unitsPerEm))
		page.appendString(" <")
		page.appendGlyphUnkerned(font, space)
		page.appendString(">] TJ\n")
	}
	page.appendString("<")
	for k := start; k < end; k++ {
		if offsets[2*k] == 0 && offsets[2*k+1] == 0 {
			page.appendGlyph(font, gids[k])
		} else {
			page.appendMovedGlyph(font, gids[k], offsets[2*k], offsets[2*k+1])
		}
	}
	page.appendString("> Tj\nEMC\n<")
}

// appendMovedGlyph ends the string of glyphs, draws the glyph moved by dx and dy
// font units, and starts the string again.
func (page *Page) appendMovedGlyph(font *Font, gid, dx, dy int) {
	// A mark, which kerns with neither glyph beside it, drawn in a string or
	// TJ array of its own
	if page.kernFont == font {
		page.kernPrevious = gid
	}
	fontSize := font.size
	if page.textFontSize != 0 {
		fontSize = page.textFontSize
	}
	page.appendString("> Tj\n")
	page.appendFloat32(page.textRise + float32(float32(dy)*fontSize)/float32(font.unitsPerEm))
	page.appendString(" Ts\n")
	if dx == 0 {
		page.appendString("<")
		page.appendGlyphUnkerned(font, gid)
		page.appendString("> Tj\n")
	} else {
		adjustment := float32(1000*float32(dx)) / float32(font.unitsPerEm)
		page.appendString("[")
		page.appendFloat32(-adjustment)
		page.appendString(" <")
		page.appendGlyphUnkerned(font, gid)
		page.appendString("> ")
		page.appendFloat32(adjustment)
		page.appendString("] TJ\n")
	}
	page.appendFloat32(page.textRise)
	page.appendString(" Ts\n<")
}

// Pre-allocated hex digits
var hexDigits = [16]byte{
	'0', '1', '2', '3', '4', '5', '6', '7', '8', '9',
	'A', 'B', 'C', 'D', 'E', 'F',
}

func (page *Page) appendByteAsHex(b byte) {
	if !page.open() {
		return
	}
	page.grow(2)
	page.buf = append(page.buf, hexDigits[(b>>4)&0xF], hexDigits[b&0xF])
}

// appendGlyph appends the glyph number as hexadecimal and records that the
// font draws it, so that a subset of the font keeps it.
func (page *Page) appendGlyph(font *Font, gid int) {
	if page.kernFont != nil {
		page.appendKernedGlyph(font, gid)
		return
	}
	if page.ownsFont(font) {
		font.useGlyph(gid)
	}
	page.appendCodePointAsHex(gid)
}

// appendKernedGlyph appends the glyph of a kerned string, with the kerning of
// the pair it ends before it. Apart from appendGlyph, which stays small, as
// almost every glyph drawn is not kerned.
func (page *Page) appendKernedGlyph(font *Font, gid int) {
	if page.kernFont == font {
		if page.kernPrevious >= 0 {
			if kerning := font.glyphKerning(page.kernPrevious, gid); kerning != 0 {
				page.appendKerning(font, kerning)
			}
		}
		page.kernPrevious = gid
	}
	page.appendGlyphUnkerned(font, gid)
}

// appendGlyphUnkerned appends the glyph as appendGlyph does, with no kerning
// before it: a space that stands in for a joiner or for a moved mark, and a
// moved mark, each drawn in a TJ array of its own.
func (page *Page) appendGlyphUnkerned(font *Font, gid int) {
	if page.ownsFont(font) {
		font.useGlyph(gid)
	}
	page.appendCodePointAsHex(gid)
}

// appendKerning ends the string of glyphs, moves the next glyph by the
// kerning, in font units, and starts the string again: a TJ of the move alone
// is valid wherever a string of glyphs is, in a span of actual text too.
func (page *Page) appendKerning(font *Font, kerning int) {
	page.appendString("> Tj\n[")
	page.appendFloat32(-float32(1000*float32(kerning)) / float32(font.unitsPerEm))
	page.appendString("] TJ\n<")
}

// ownsFont says whether the font is of the page's PDF, or of none. A font of
// another PDF is refused, and is not changed: what it records it records for
// its own PDF, which another goroutine may be drawing on, and with 4 PDFs
// drawing one font the race detector found 9 data races (review of
// 12 October 2026, R23).
func (page *Page) ownsFont(font *Font) bool {
	return font.pdf == nil || font.pdf == page.pdf
}

func (page *Page) appendCodePointAsHex(codePoint int) {
	if !page.open() {
		return
	}
	page.grow(6)
	if codePoint <= 0xFFFF {
		page.buf = append(page.buf,
			hexDigits[(codePoint>>12)&0xF],
			hexDigits[(codePoint>>8)&0xF],
			hexDigits[(codePoint>>4)&0xF],
			hexDigits[codePoint&0xF],
		)
	} else {
		page.buf = append(page.buf,
			hexDigits[(codePoint>>20)&0xF],
			hexDigits[(codePoint>>16)&0xF],
			hexDigits[(codePoint>>12)&0xF],
			hexDigits[(codePoint>>8)&0xF],
			hexDigits[(codePoint>>4)&0xF],
			hexDigits[codePoint&0xF],
		)
	}
}

// SaveGraphicsState saves the current graphics state. Please see Example_30.
func (page *Page) SaveGraphicsState() {
	page.savedStates = append(page.savedStates, newSavedState(
		page.brushColor, page.brushColorWritten, page.penColor, page.penColorWritten,
		page.penWidth, page.penWidthWritten, page.writtenFont, page.writtenFontSize,
		page.writtenFontPrecise, page.lineCapStyle, page.lineJoinStyle, page.strokeDashPattern, page.height))
	page.appendString("q\n")
}

// SetGraphicsState sets the graphics state. Please see Example_30.
//   - gs: the graphics state to use.
func (page *Page) SetGraphicsState(gs *GraphicsState) *Page {
	// PDF/A-1 has no transparency, and veraPDF refused the document (review
	// of 12 October 2026, R9).
	if page.pdf.isPDFA1() && (gs.GetAlphaStroking() < 1 || gs.GetAlphaNonStroking() < 1) {
		page.pdf.fail("A document of " + page.pdf.compliance.String() +
			" cannot draw with an opacity below 1: PDF/A-1 has no transparency.")
		return page
	}
	if page.pdf.isPDFA1() && gs.GetBlendMode() != "" && gs.GetBlendMode() != blendmode.Normal {
		page.pdf.fail("A document of " + page.pdf.compliance.String() +
			" cannot draw with the blend mode " + string(gs.GetBlendMode()) +
			": PDF/A-1 has no transparency.")
		return page
	}
	state := gs.entries()
	n, ok := page.pdf.states[state]
	if !ok {
		n = len(page.pdf.states) + 1
		page.pdf.states[state] = n
	}
	value := slices.Concat([]string{"<<"}, strings.Split(state, " "), []string{">>"})
	page.appendString(page.resourceName("/ExtGState", "/GS", n, value, 0))
	page.appendString(" gs\n")
	return page
}

// shadingName returns the name of the shading of the entries in the
// resources, /Sh1 and on, one name for each shading however often it is
// drawn: the gradients of SVG images.
func (page *Page) shadingName(shading string) string {
	n, ok := page.pdf.shadings[shading]
	if !ok {
		n = len(page.pdf.shadings) + 1
		page.pdf.shadings[shading] = n
	}
	value := slices.Concat([]string{"<<"}, strings.Split(shading, " "), []string{">>"})
	return page.resourceName("/Shading", "/Sh", n, value, 0)
}

// softMaskName returns the name in the resources of the graphics state whose
// soft mask is the luminosity of the shading of the entries, painted with the
// content in the box: the fade of a gradient of an SVG image, whose opacity
// changes from stop to stop. The mask is a transparency group, a form XObject
// of its own, and the graphics state another object, which refers to it; one
// of each for each mask however often it is drawn, /SM and the number of the
// graphics state. On a page that was read they are added to the objects at
// Complete, and the name is past those the page holds.
func (page *Page) softMaskName(shading, content string, box [4]float32) string {
	buf := make([]byte, 0, 64)
	for i, v := range box {
		if i > 0 {
			buf = append(buf, ' ')
		}
		buf = fastfloat.Append(buf, v)
	}
	bbox := string(buf)
	key := bbox + "\n" + content + "\n" + shading
	if page.pageObj != nil {
		mask, ok := page.pdf.readSoftMasks[key]
		if !ok {
			mask = &readSoftMask{n: len(page.pdf.readSoftMasks) + 1, bbox: bbox, content: content, shading: shading}
			page.pdf.readSoftMasks[key] = mask
		}
		return page.readResourceName(readResource{category: "/ExtGState", mask: mask}, "/SM", mask.n)
	}
	n, ok := page.pdf.softMasks[key]
	if !ok {
		pdf := page.pdf
		stream := []byte(content)
		if pdf.contentStreamsCompression {
			stream = compressor.Deflate(stream)
		}
		if pdf.encryption != nil {
			stream = pdf.encryption.encrypt(stream)
		}
		pdf.newObj()
		pdf.appendString("<<\n/Type /XObject\n/Subtype /Form\n/BBox [")
		pdf.appendString(bbox)
		pdf.appendString("]\n/Group << /S /Transparency /CS /DeviceGray >>\n/Resources << /Shading << /Sh1 << ")
		pdf.appendString(shading)
		pdf.appendString(" >> >> >>\n")
		if pdf.contentStreamsCompression {
			pdf.appendString("/Filter /FlateDecode\n")
		}
		pdf.appendString("/Length ")
		pdf.appendInteger(len(stream))
		pdf.appendString("\n>>\nstream\n")
		pdf.appendByteArray(stream)
		pdf.appendString("\nendstream\n")
		pdf.endObj()
		group := pdf.getObjNumber()
		pdf.newObj()
		pdf.appendString("<< /Type /ExtGState /SMask << /Type /Mask /S /Luminosity /G ")
		pdf.appendInteger(group)
		pdf.appendString(" 0 R >> >>\n")
		pdf.endObj()
		n = pdf.getObjNumber()
		pdf.softMasks[key] = n
	}
	return page.resourceName("/ExtGState", "/SM", n, nil, n)
}

// addSoftMaskObjects adds the transparency group and the graphics state of the
// fade to the objects, once for all the pages drawn on of the same objects, and
// returns a reference to the graphics state.
func (page *Page) addSoftMaskObjects(mask *readSoftMask, objects *[]*PDFobj) []string {
	state := mask.state
	if !inObjects(state, *objects) && mask.form != nil {
		mask.form.addToObjects(page, objects)
		state = newPDFobj().setNumber(len(*objects) + 1)
		state.dict = maskEntries(mask.form.object.number, mask.alpha)
		*objects = append(*objects, state)
		mask.state = state
	} else if !inObjects(state, *objects) {
		stream := []byte(mask.content)
		filter := []string(nil)
		if page.pdf.contentStreamsCompression {
			stream = compressor.Deflate(stream)
			filter = []string{"/Filter", "/FlateDecode"}
		}
		group := newPDFobj().setNumber(len(*objects) + 1).setStream(stream)
		group.dict = slices.Concat([]string{"<<", "/Type", "/XObject", "/Subtype", "/Form", "/BBox", "["},
			strings.Split(mask.bbox, " "), []string{"]", "/Group", "<<", "/S", "/Transparency", "/CS",
				"/DeviceGray", ">>", "/Resources", "<<", "/Shading", "<<", "/Sh1", "<<"},
			strings.Split(mask.shading, " "), []string{">>", ">>", ">>"}, filter,
			[]string{"/Length", strconv.Itoa(len(stream)), ">>"})
		*objects = append(*objects, group)
		state = newPDFobj().setNumber(len(*objects) + 1)
		state.dict = []string{"<<", "/Type", "/ExtGState", "/SMask", "<<", "/Type", "/Mask", "/S", "/Luminosity",
			"/G", strconv.Itoa(group.number), "0", "R", ">>", ">>"}
		*objects = append(*objects, state)
		mask.state = state
	}
	return []string{strconv.Itoa(state.number), "0", "R"}
}

// RestoreGraphicsState restores the last saved graphics state. Please see Example_30.
func (page *Page) RestoreGraphicsState() {
	if len(page.savedStates) == 0 {
		page.pdf.fail("RestoreGraphicsState was called without a matching SaveGraphicsState.")
		return
	}
	if n := len(page.savedStates); n > 0 {
		state := page.savedStates[n-1]
		page.savedStates = page.savedStates[:n-1]
		page.penChanges++
		page.penColor = state.pen
		page.penColorWritten = state.penWritten
		page.brushColor = state.brush
		page.brushColorWritten = state.brushWritten
		page.penWidth = state.penWidth
		page.penWidthWritten = state.penWidthWritten
		page.writtenFont = state.writtenFont
		page.writtenFontSize = state.writtenFontSize
		page.writtenFontPrecise = state.writtenFontPrecise
		page.lineCapStyle = state.lineCapStyle
		page.lineJoinStyle = state.lineJoinStyle
		page.strokeDashPattern = state.strokeDashPattern
		// Transform divides the height of the page by the vertical scale, so
		// the y coordinates that follow are measured in the space it made;
		// the state the transformation was saved before has the height back.
		page.height = state.height
	}
	page.appendString("Q\n")
}

// SetPenColor sets the pen color using a packed RGB color integer.
// The color should be provided in the 0x00RRGGBB format (hexadecimal),
// where RR, GG, and BB represent the red, green, and blue components
// of the color, respectively, each in the range 00 to FF (0-255).
//
// Parameters:
//
//	color: A 32-bit integer representing the color in the format 0x00RRGGBB.
//	       The method converts this integer into RGB float values between 0.0 and 1.0,
//	       and sets the pen color accordingly.
//
// Notes:
//   - The color components are extracted by bit-shifting and masking the integer
//     to separate the red, green, and blue channels. Each component is then scaled
//     to a float value between 0.0 and 1.0 (by dividing by 255).
//   - The method calls SetPenColorRGB internally to apply the color using float32 values.
//
// color.Transparent leaves it unchanged.
func (page *Page) SetPenColor(c int32) *Page {
	if c == color.Transparent {
		return page
	}
	page.penChanges++
	r := float32(float32((c>>16)&0xff) / 255.0)
	g := float32(float32((c>>8)&0xff) / 255.0)
	b := float32(float32((c)&0xff) / 255.0)
	page.SetPenColorRGB([3]float32{r, g, b})
	return page
}

// SetPenColorRGB sets the pen color using an RGB color array.
// Each element in the array represents the red, green, and blue components
// of the color as floating-point values between 0.0 and 1.0.
//
// Parameters:
//
//	rgbColor: A fixed-size array of 3 float32 values representing the
//	red, green, and blue color components respectively. Each value should
//	be between 0.0 (no intensity) and 1.0 (full intensity).
//
// Notes:
//   - The method performs a range check to ensure that each color component
//     is within the valid range [0.0, 1.0]. If any component is out of range,
//     the method prints a warning and exits early without modifying the color.
//   - The method then sets the penColor and appends the color values to the
//     appropriate output stream (e.g., for a PDF or graphics context).
func (page *Page) SetPenColorRGB(rgbColor [3]float32) *Page {
	page.penChanges++
	if rgbColor[0] < 0.0 || rgbColor[0] > 1.0 ||
		rgbColor[1] < 0.0 || rgbColor[1] > 1.0 ||
		rgbColor[2] < 0.0 || rgbColor[2] > 1.0 {
		log.Println("Warning: RGB color values must be between 0f and 1f. Ignoring request.")
		return page // Early exit if out of range
	}

	if page.penColorWritten && page.penColor == rgbColor {
		return page // The content is drawn with this color already
	}
	page.penColor = rgbColor
	page.penColorWritten = true

	page.appendFloat32(rgbColor[0])
	page.appendString(" ")
	page.appendFloat32(rgbColor[1])
	page.appendString(" ")
	page.appendFloat32(rgbColor[2])
	page.appendString(" RG\n")
	return page
}

// GetPenColor returns the current pen color as an RGB float32 array.
// The returned array contains three float32 values representing the
// red, green, and blue components of the pen color, each in the range
// [0.0, 1.0].
//
// Returns a [3]float32 array with the pen color in RGB format.
//
//	The array contains values in the range [0.0, 1.0] corresponding to
//	the red, green, and blue color components.
func (page *Page) GetPenColor() [3]float32 {
	return page.penColor
}

// SetBrushColor sets the brush color using a packed RGB color integer.
// The color should be provided in the 0x00RRGGBB format (hexadecimal),
// where RR, GG, and BB represent the red, green, and blue components
// of the color, respectively, each in the range 00 to FF (0-255).
//
// Parameters:
//
//	color: A 32-bit integer representing the color in the format 0x00RRGGBB.
//	       The method converts this integer into RGB float values between 0.0 and 1.0,
//	       and sets the brush color accordingly.
//
// Notes:
//   - The color components are extracted by bit-shifting and masking the integer
//     to separate the red, green, and blue channels. Each component is then scaled
//     to a float value between 0.0 and 1.0 (by dividing by 255).
//   - The method calls SetBrushColorRGB internally to apply the color using float32 values.
//
// color.Transparent leaves it unchanged.
func (page *Page) SetBrushColor(c int32) *Page {
	if c == color.Transparent {
		return page
	}
	r := float32(float32((c>>16)&0xff) / 255.0)
	g := float32(float32((c>>8)&0xff) / 255.0)
	b := float32(float32((c)&0xff) / 255.0)
	page.SetBrushColorRGB([3]float32{r, g, b})
	return page
}

// SetBrushColorRGB sets the brush color using an RGB color array.
// Each element in the array represents the red, green, and blue components
// of the color as floating-point values between 0.0 and 1.0.
//
// Parameters:
//
//	rgbColor: A fixed-size array of 3 float32 values representing the
//	red, green, and blue color components respectively. Each value should
//	be between 0.0 (no intensity) and 1.0 (full intensity).
//
// Notes:
//   - The method performs a range check to ensure that each color component
//     is within the valid range [0.0, 1.0]. If any component is out of range,
//     the method prints a warning and exits early without modifying the color.
//   - The method then sets the brushColor and appends the color values to the
//     appropriate output stream (e.g., for a PDF or graphics context).
func (page *Page) SetBrushColorRGB(rgbColor [3]float32) *Page {
	if rgbColor[0] < 0.0 || rgbColor[0] > 1.0 ||
		rgbColor[1] < 0.0 || rgbColor[1] > 1.0 ||
		rgbColor[2] < 0.0 || rgbColor[2] > 1.0 {
		log.Println("Warning: RGB color values must be between 0f and 1f. Ignoring request.")
		return page // Early exit if out of range
	}

	if page.brushColorWritten && page.brushColor == rgbColor {
		return page // The content is drawn with this color already
	}
	page.brushColor = rgbColor
	page.brushColorWritten = true

	page.appendFloat32(rgbColor[0])
	page.appendString(" ")
	page.appendFloat32(rgbColor[1])
	page.appendString(" ")
	page.appendFloat32(rgbColor[2])
	page.appendString(" rg\n")
	return page
}

// GetBrushColor returns the current brush color as an RGB float32 array.
// The returned array contains three float32 values representing the
// red, green, and blue components of the brush color, each in the range
// [0.0, 1.0].
//
// Returns a [3]float32 array with the brush color in RGB format.
//
//	The array contains values in the range [0.0, 1.0] corresponding to
//	the red, green, and blue color components.
func (page *Page) GetBrushColor() [3]float32 {
	return page.brushColor
}

// SetPenColorCMYK sets the color for stroking operations using CMYK.
// The pen color is used when drawing lines and splines.
//
//   - c: the cyan component is float value from 0.0 to 1.0.
//   - m: the magenta component is float value from 0.0 to 1.0.
//   - y: the yellow component is float value from 0.0 to 1.0.
//   - k: the black component is float value from 0.0 to 1.0.
func (page *Page) SetPenColorCMYK(c, m, y, k float32) *Page {
	page.penChanges++
	if !page.canUseCMYK() {
		return page
	}
	page.appendCMYK(c, m, y, k, " K\n")
	page.penColor = cmykToRGB(c, m, y, k)
	page.penColorWritten = false
	return page
}

// SetBrushColorCMYK sets the color for brush operations using CMYK.
// This is the color used when drawing regular text and filling shapes.
//   - c: the cyan component is float value from 0.0 to 1.0.
//   - m: the magenta component is float value from 0.0 to 1.0.
//   - y: the yellow component is float value from 0.0 to 1.0.
//   - k: the black component is float value from 0.0 to 1.0.
func (page *Page) SetBrushColorCMYK(c, m, y, k float32) *Page {
	if !page.canUseCMYK() {
		return page
	}
	page.appendCMYK(c, m, y, k, " k\n")
	page.brushColor = cmykToRGB(c, m, y, k)
	page.brushColorWritten = false
	return page
}

// appendCMYK appends the color, its cyan, magenta, yellow and black, and the
// operator that sets it, K for the pen or k for the brush.
func (page *Page) appendCMYK(c, m, y, k float32, operator string) {
	page.appendFloat32(c)
	page.appendString(" ")
	page.appendFloat32(m)
	page.appendString(" ")
	page.appendFloat32(y)
	page.appendString(" ")
	page.appendFloat32(k)
	page.appendString(operator)
}

// canUseCMYK reports whether the document can use a CMYK color, and fails
// the document when it cannot. The output intent of a PDF/A document is sRGB,
// an RGB profile, so its colors are gray or RGB and not CMYK, as ISO 19005
// asks of a device color space, as its images are.
func (page *Page) canUseCMYK() bool {
	if page.pdf.isPDFA() {
		page.pdf.fail("A document of " + page.pdf.compliance.String() + " cannot use a CMYK color: " +
			"its output intent is sRGB, so its colors are gray or RGB.")
		return false
	}
	return true
}

// cmykToRGB returns a CMYK color converted to RGB the way the PDF
// specification converts DeviceCMYK to DeviceRGB, for GetPenColor and
// GetBrushColor.
func cmykToRGB(c, m, y, k float32) [3]float32 {
	return [3]float32{
		1.0 - min(1.0, c+k),
		1.0 - min(1.0, m+k),
		1.0 - min(1.0, y+k)}
}

// SetDefaultPenWidth sets the line width to the default, 0.5 points, as
// every line PDFjet draws by default (9.1.9). SetPenWidth(0) is the thinnest
// line of the device, a pixel on a screen, faint or gone in print.
func (page *Page) SetDefaultPenWidth() *Page {
	return page.SetPenWidth(0.5)
}

// SetStrokeDashPattern the stroke dash pattern controls the pattern of dashes and gaps used to stroke paths.
// It is specified by a dash array and a dash phase.
// The elements of the dash array are positive numbers that specify the lengths of
// alternating dashes and gaps.
// The dash phase specifies the distance into the dash pattern at which to start the dash.
// The elements of both the dash array and the dash phase are expressed in user space units.
//
// Examples of line dash patterns:
//
//		"[Array] Phase"     Appearance          Description
//		 _______________     _________________   ____________________________________
//
//		 "[] 0"              -----------------   Solid line
//		 "[3] 0"             ---   ---   ---     3 units on, 3 units off, ...
//		 "[2] 1"             -  --  --  --  --   1 on, 2 off, 2 on, 2 off, ...
//		 "[2 1] 0"           -- -- -- -- -- --   2 on, 1 off, 2 on, 1 off, ...
//		 "[3 5] 6"             ---     ---       2 off, 3 on, 5 off, 3 on, 5 off, ...
//		 "[2 3] 11"          -   --   --   --    1 on, 3 off, 2 on, 3 off, 2 on, ...
//
//	  - strokeDashPattern: the line dash pattern.
func (page *Page) SetStrokeDashPattern(strokeDashPattern string) *Page {
	if !isDashPattern(strokeDashPattern) {
		page.pdf.fail("The dash pattern \"" + strokeDashPattern +
			"\" is not an array of non-negative numbers, not all zero, followed by a phase, such as \"[3 3] 0\".")
		return page
	}
	page.strokeDashPattern = strokeDashPattern
	page.appendString(page.strokeDashPattern)
	page.appendString(" d\n")
	return page
}

const dashNumber = `[+-]?(?:\d+(?:\.\d*)?|\.\d+)`

var dashPattern = regexp.MustCompile(`^\s*\[\s*(` + dashNumber + `(?:\s+` + dashNumber + `)*)?\s*\]\s*` + dashNumber +
	`\s*$`)

// isDashPattern returns true for a dash array of non-negative numbers, not all
// zero, and a phase, like "[3 3] 0"; "[] 0" is a solid line.
func isDashPattern(pattern string) bool {
	m := dashPattern.FindStringSubmatch(pattern)
	if m == nil {
		return false
	}
	lengths := strings.Fields(m[1])
	if len(lengths) == 0 {
		return true
	}
	notAllZero := false
	for _, length := range lengths {
		if strings.HasPrefix(length, "-") {
			return false
		}
		if value, err := strconv.ParseFloat(length, 64); err != nil {
			return false
		} else if value != 0 {
			notAllZero = true
		}
	}
	return notAllZero
}

// SetDefaultStrokeDashPattern sets the default line dash pattern - solid line.
func (page *Page) SetDefaultStrokeDashPattern() *Page {
	page.strokeDashPattern = "[] 0"
	page.appendString(page.strokeDashPattern)
	page.appendString(" d\n")
	return page
}

// SetPenWidth sets the pen width that will be used to draw lines and splines on this page.
func (page *Page) SetPenWidth(width float32) *Page {
	page.penChanges++
	if width < 0 {
		page.pdf.fail("The pen width cannot be negative.")
		return page
	}
	if page.penWidthWritten && width == page.penWidth {
		return page // The content is drawn with this width already
	}
	page.penWidth = width
	page.penWidthWritten = true
	page.appendFloat32(width)
	page.appendString(" w\n")
	return page
}

// GetPenWidth returns the current pen width.
func (page *Page) GetPenWidth() float32 {
	return page.penWidth
}

// SetLineCapStyle sets the current line cap style.
// Supported values: capstyle.Butt, capstyle.Round and capstyle.ProjectingSquare
func (page *Page) SetLineCapStyle(style capstyle.CapStyle) *Page {
	if style < capstyle.Butt || style > capstyle.ProjectingSquare {
		// Any number was written: CapStyle(7) wrote "7 J" (review of
		// 12 October 2026, F18)
		page.pdf.fail("The cap style " + strconv.Itoa(int(style)) +
			" is not one: use capstyle.Butt, capstyle.Round or capstyle.ProjectingSquare.")
		return page
	}
	page.lineCapStyle = style
	page.appendInteger(int(page.lineCapStyle))
	page.appendString(" J\n")
	return page
}

// SetLineJoinStyle sets the line join style.
// Supported values: joinstyle.Miter, joinstyle.Round and joinstyle.Bevel
func (page *Page) SetLineJoinStyle(style joinstyle.JoinStyle) *Page {
	if style < joinstyle.Miter || style > joinstyle.Bevel {
		page.pdf.fail("The join style " + strconv.Itoa(int(style)) +
			" is not one: use joinstyle.Miter, joinstyle.Round or joinstyle.Bevel.")
		return page
	}
	page.lineJoinStyle = style
	page.appendInteger(int(page.lineJoinStyle))
	page.appendString(" j\n")
	return page
}

// MoveTo moves the pen to the point with coordinates (x, y) on the page.
//
//   - x: the x coordinate of new pen position.
//   - y: the y coordinate of new pen position.
func (page *Page) MoveTo(x, y float32) {
	page.appendFloat32(x)
	page.appendString(" ")
	page.appendFloat32(page.height - y)
	page.appendString(" m\n")
}

// LineTo draws a line from the current pen position to the point with coordinates (x, y),
// using the current pen width and stroke color.
// Make sure you call strokePath(), closePath() or fillPath() after the last call to this method.
func (page *Page) LineTo(x, y float32) {
	page.appendFloat32(x)
	page.appendString(" ")
	page.appendFloat32(page.height - y)
	page.appendString(" l\n")
}

// StrokePath draws the path using the current pen color.
func (page *Page) StrokePath() {
	page.appendString("S\n")
}

// ClosePath closes the path and draws it using the current pen color.
func (page *Page) ClosePath() {
	page.appendString("s\n")
}

// FillPath closes and fills the path with the current brush color.
func (page *Page) FillPath() {
	page.appendString("f\n")
}

// DrawRect draws the outline of the specified rectangle on the page.
// The left and right edges of the rectangle are at x and x + w.
// The top and bottom edges are at y and y + h.
// The rectangle is drawn using the current pen color.
//   - x: the x coordinate of the rectangle to be drawn.
//   - y: the y coordinate of the rectangle to be drawn.
//   - w: the width of the rectangle to be drawn.
//   - h: the height of the rectangle to be drawn.
func (page *Page) DrawRect(x, y, w, h float32) {
	page.MoveTo(x, y)
	page.LineTo(x+w, y)
	page.LineTo(x+w, y+h)
	page.LineTo(x, y+h)
	page.ClosePath()
}

// FillRect fills the specified rectangle on the page.
// The left and right edges of the rectangle are at x and x + w.
// The top and bottom edges are at y and y + h.
// The rectangle is drawn using the current brush color.
//   - x: the x coordinate of the rectangle to be drawn.
//   - y: the y coordinate of the rectangle to be drawn.
//   - w: the width of the rectangle to be drawn.
//   - h: the height of the rectangle to be drawn.
func (page *Page) FillRect(x, y, w, h float32) {
	page.fillRectBetween(x, y, x+w, y+h)
}

// fillRectBetween fills the rectangle between the corners (x1, y1) and
// (x2, y2), for a caller that has the corners, so its edges are not rounded
// from a width and a height.
func (page *Page) fillRectBetween(x1, y1, x2, y2 float32) {
	left := x1
	right := x2
	top := page.height - y1
	bottom := page.height - y2
	if abs32(left) < 100000 && abs32(right) < 100000 && abs32(top) < 100000 && abs32(bottom) < 100000 {
		// One re operator, where four path operators drew the rectangle. The
		// corners are rounded as the path wrote them, and the width and the
		// height are their differences, so the edges stay where the path put
		// them; below 100000 a float holds hundredths closely enough to be
		// written back as the same hundredths.
		xLeft := fastfloat.ToHundredths(left)
		yBottom := fastfloat.ToHundredths(bottom)
		page.appendFloat32(float32(float32(xLeft) / 100))
		page.appendByte(' ')
		page.appendFloat32(float32(float32(yBottom) / 100))
		page.appendByte(' ')
		page.appendFloat32(float32(float32(fastfloat.ToHundredths(right)-xLeft) / 100))
		page.appendByte(' ')
		page.appendFloat32(float32(float32(fastfloat.ToHundredths(top)-yBottom) / 100))
		page.appendString(" re\nf\n")
		return
	}
	// Outside the page by far, or NaN, which MoveTo refuses.
	page.MoveTo(x1, y1)
	page.LineTo(x2, y1)
	page.LineTo(x2, y2)
	page.LineTo(x1, y2)
	page.FillPath()
}

// DrawPath draws a path consisting of multiple points using the specified path operator.
// The path can include both straight lines and Bézier curves defined by control points.
//
// path: A slice of Points that defines the path. Fewer than two points paint nothing.
// pathOperator: The PDF path painting operator to apply, for example pathoperator.Stroke or pathoperator.Fill.
//
// The method starts at the first point and processes subsequent points as either
// line segments or curve control points based on their controlPoint field. A
// path that ends on a control point, whose curve has no end, is refused and
// nothing of it is drawn.
func (page *Page) DrawPath(path []*Point, pathOperator pathoperator.PathOperator) {
	if len(path) < 2 {
		return // A path needs two points to paint anything.
	}
	if message := pathError(path); message != "" {
		page.pdf.fail(message)
		return
	}
	point := path[0]
	page.MoveTo(point.x, point.y)
	var controlPoint byte = 0
	for i := 1; i < len(path); i++ {
		point = path[i]
		if point.controlPoint != 0 {
			controlPoint = point.controlPoint
			page.appendPoint(point)
		} else {
			if controlPoint != 0 {
				page.appendPoint(point)
				page.appendByte(controlPoint)
				page.appendString("\n")
				controlPoint = 0
			} else {
				page.LineTo(point.x, point.y)
			}
		}
	}
	page.appendString(string(pathOperator))
	page.appendString("\n")
}

// DrawCircle draws a circle on the page.
//
// The outline of the circle is drawn using the current pen color.
//
//   - x: the x coordinate of the center of the circle to be drawn.
//   - y: the y coordinate of the center of the circle to be drawn.
//   - r: the radius of the circle to be drawn.
func (page *Page) DrawCircle(x, y, r float32) {
	page.drawEllipse(x, y, r, r, pathoperator.Stroke)
}

// FillCircle fills a circle on the page using the current brush color.
//
//   - x: the x coordinate of the center of the circle to be filled.
//   - y: the y coordinate of the center of the circle to be filled.
//   - r: the radius of the circle to be filled.
func (page *Page) FillCircle(x, y, r float32) {
	page.drawEllipse(x, y, r, r, pathoperator.Fill)
}

// DrawEllipse draws an ellipse on the page using the current pen color.
//   - x: the x coordinate of the center of the ellipse to be drawn.
//   - y: the y coordinate of the center of the ellipse to be drawn.
//   - r1: the horizontal radius of the ellipse to be drawn.
//   - r2: the vertical radius of the ellipse to be drawn.
func (page *Page) DrawEllipse(x, y, r1, r2 float32) {
	page.drawEllipse(x, y, r1, r2, pathoperator.Stroke)
}

// FillEllipse fills an ellipse on the page using the current brush color.
//   - x: the x coordinate of the center of the ellipse to be drawn.
//   - y: the y coordinate of the center of the ellipse to be drawn.
//   - r1: the horizontal radius of the ellipse to be drawn.
//   - r2: the vertical radius of the ellipse to be drawn.
func (page *Page) FillEllipse(x, y, r1, r2 float32) {
	page.drawEllipse(x, y, r1, r2, pathoperator.Fill)
}

// drawEllipse draws an ellipse on the page and fills it using the current brush color.
//   - x: the x coordinate of the center of the ellipse to be drawn.
//   - y: the y coordinate of the center of the ellipse to be drawn.
//   - r1: the horizontal radius of the ellipse to be drawn.
//   - r2: the vertical radius of the ellipse to be drawn.
//   - pathOperator: the path operator.
func (page *Page) drawEllipse(x, y, r1, r2 float32, pathOperator pathoperator.PathOperator) {
	// The best 4-spline magic number
	var m4 float32 = 0.55228

	// Starting point
	page.MoveTo(x, y-r2)

	page.appendPointXY(x+float32(m4*r1), y-r2)
	page.appendPointXY(x+r1, y-float32(m4*r2))
	page.appendPointXY(x+r1, y)
	page.appendString("c\n")

	page.appendPointXY(x+r1, y+float32(m4*r2))
	page.appendPointXY(x+float32(m4*r1), y+r2)
	page.appendPointXY(x, y+r2)
	page.appendString("c\n")

	page.appendPointXY(x-float32(m4*r1), y+r2)
	page.appendPointXY(x-r1, y+float32(m4*r2))
	page.appendPointXY(x-r1, y)
	page.appendString("c\n")

	page.appendPointXY(x-r1, y-float32(m4*r2))
	page.appendPointXY(x-float32(m4*r1), y-r2)
	page.appendPointXY(x, y-r2)
	page.appendString("c\n")

	page.appendString(string(pathOperator))
	page.appendString("\n")
}

// DrawPoint draws a point on the page using the current pen color.
//   - p: the point.
func (page *Page) DrawPoint(p *Point) {
	if p.shape != shape.Invisible {
		var list []*Point
		switch p.shape {
		case shape.Circle:
			page.drawEllipse(p.x, p.y, p.r, p.r, p.pathOperator)
		case shape.Diamond:
			list = append(list, NewPoint(p.x, p.y-float32(p.r*1.2)))
			list = append(list, NewPoint(p.x+float32(p.r*1.2), p.y))
			list = append(list, NewPoint(p.x, p.y+float32(p.r*1.2)))
			list = append(list, NewPoint(p.x-float32(p.r*1.2), p.y))
			page.DrawPath(list, p.pathOperator)
		case shape.Box:
			list = append(list, NewPoint(p.x-float32(p.r*0.886), p.y-float32(p.r*0.886)))
			list = append(list, NewPoint(p.x+float32(p.r*0.886), p.y-float32(p.r*0.886)))
			list = append(list, NewPoint(p.x+float32(p.r*0.886), p.y+float32(p.r*0.886)))
			list = append(list, NewPoint(p.x-float32(p.r*0.886), p.y+float32(p.r*0.886)))
			page.DrawPath(list, p.pathOperator)
		case shape.Plus:
			page.DrawLine(p.x-p.r, p.y, p.x+p.r, p.y)
			page.DrawLine(p.x, p.y-p.r, p.x, p.y+p.r)
		case shape.UpArrow:
			list = append(list, NewPoint(p.x, p.y-p.r))
			list = append(list, NewPoint(p.x+p.r, p.y+p.r))
			list = append(list, NewPoint(p.x-p.r, p.y+p.r))
			list = append(list, NewPoint(p.x, p.y-p.r))
			page.DrawPath(list, p.pathOperator)
		case shape.DownArrow:
			list = append(list, NewPoint(p.x-p.r, p.y-p.r))
			list = append(list, NewPoint(p.x+p.r, p.y-p.r))
			list = append(list, NewPoint(p.x, p.y+p.r))
			list = append(list, NewPoint(p.x-p.r, p.y-p.r))
			page.DrawPath(list, p.pathOperator)
		case shape.LeftArrow:
			list = append(list, NewPoint(p.x+p.r, p.y+p.r))
			list = append(list, NewPoint(p.x-p.r, p.y))
			list = append(list, NewPoint(p.x+p.r, p.y-p.r))
			list = append(list, NewPoint(p.x+p.r, p.y+p.r))
			page.DrawPath(list, p.pathOperator)
		case shape.RightArrow:
			list = append(list, NewPoint(p.x-p.r, p.y-p.r))
			list = append(list, NewPoint(p.x+p.r, p.y))
			list = append(list, NewPoint(p.x-p.r, p.y+p.r))
			list = append(list, NewPoint(p.x-p.r, p.y-p.r))
			page.DrawPath(list, p.pathOperator)
		case shape.HorizontalDash:
			page.DrawLine(p.x-p.r, p.y, p.x+p.r, p.y)
		case shape.VerticalDash:
			page.DrawLine(p.x, p.y-p.r, p.x, p.y+p.r)
		case shape.XMark:
			page.DrawLine(p.x-p.r, p.y-p.r, p.x+p.r, p.y+p.r)
			page.DrawLine(p.x-p.r, p.y+p.r, p.x+p.r, p.y-p.r)
		case shape.Multiply:
			page.DrawLine(p.x-p.r, p.y-p.r, p.x+p.r, p.y+p.r)
			page.DrawLine(p.x-p.r, p.y+p.r, p.x+p.r, p.y-p.r)
			page.DrawLine(p.x-p.r, p.y, p.x+p.r, p.y)
			page.DrawLine(p.x, p.y-p.r, p.x, p.y+p.r)
		case shape.Star:
			for i := 0; i < 10; i++ {
				theta := float64(float64(float64(i)*36.0) * (math.Pi / 180.0))
				radius := float64(float64(p.r) * 1.147)
				if i%2 != 0 {
					radius = float64(float64(float64(p.r)*0.38196) * 1.147)
				}
				x := float64(p.x) + float64(radius*math.Sin(theta))
				y := float64(p.y) - float64(radius*math.Cos(theta)) // minus because y grows down
				list = append(list, NewPoint(float32(x), float32(y)))
			}
			page.DrawPath(list, p.pathOperator)
		}
	}
}

// SetTextRenderingMode sets the text rendering mode for the page.
// The mode determines how text is rendered, and must be an integer value between 0 and 7 (inclusive).
//
// Parameters:
//
//	mode (int): the text rendering mode to set (0 to 7)
//
// Example usage:
//
//	page.SetTextRenderingMode(3)
//
// It returns an error when the mode is not 0 to 7.
func (page *Page) SetTextRenderingMode(mode int) (*Page, error) {
	if mode < 0 || mode > 7 {
		return page, fmt.Errorf("invalid text rendering mode: %d", mode)
	}
	page.renderingMode = mode
	return page, nil
}

// SetTextRotation sets the rotation, in degrees, of the text that is drawn next.
// A positive angle turns clockwise, as every rotation in PDFjet turns, and a
// negative angle counterclockwise.
//
// Parameters:
//
//	degrees (int): the angle (in degrees) to set the text direction
//
// Example usage:
//
//	page.SetTextRotation(90)
func (page *Page) SetTextRotation(degrees int) *Page {
	// The text matrix turns counterclockwise, as PDF does.
	degrees = -degrees
	if degrees > 360 {
		degrees %= 360
	}
	if degrees < 0 {
		degrees = degrees%360 + 360
	}
	switch degrees {
	case 0:
		page.tmx = [4]float32{1.0, 0.0, 0.0, 1.0}
	case 90:
		page.tmx = [4]float32{0.0, 1.0, -1.0, 0.0}
	case 180:
		page.tmx = [4]float32{-1.0, 0.0, 0.0, -1.0}
	case 270:
		page.tmx = [4]float32{0.0, -1.0, 1.0, 0.0}
	case 360:
		page.tmx = [4]float32{1.0, 0.0, 0.0, 1.0}
	default:
		sinOfAngle := float32(math.Sin(float64(float64(degrees) * (math.Pi / 180))))
		cosOfAngle := float32(math.Cos(float64(float64(degrees) * (math.Pi / 180))))
		page.tmx = [4]float32{cosOfAngle, sinOfAngle, -sinOfAngle, cosOfAngle}
	}
	// The sine and the cosine are written with five decimals: hundredths
	// would turn the text by another angle, by 1.15 degrees for 1.
	page.tm0 = fastfloat.AppendPrecise(nil, page.tmx[0])
	page.tm1 = fastfloat.AppendPrecise(nil, page.tmx[1])
	page.tm2 = fastfloat.AppendPrecise(nil, page.tmx[2])
	page.tm3 = fastfloat.AppendPrecise(nil, page.tmx[3])
	return page
}

// plainText sets the text rotation and the text rendering mode of the page
// to none and to fill, the ones a chart draws its text with, and returns the
// function that puts back the ones the page had. The charts drew their text
// in the rotation and the mode the program had left on the page, and
// BarChart then set the rotation to none.
func (page *Page) plainText() func() {
	tmx, tm0, tm1, tm2, tm3 := page.tmx, page.tm0, page.tm1, page.tm2, page.tm3
	mode := page.renderingMode
	page.SetTextRotation(0)
	page.renderingMode = 0
	return func() {
		page.tmx, page.tm0, page.tm1, page.tm2, page.tm3 = tmx, tm0, tm1, tm2, tm3
		page.renderingMode = mode
	}
}

// CurveTo adds a cubic Bézier curve command to the page’s content stream.
// The coordinates (x1,y1) and (x2,y2) are the two control points,
// and (x3,y3) is the end point of the curve.
func (page *Page) CurveTo(x1, y1, x2, y2, x3, y3 float32) {
	page.appendFloat32(x1)
	page.appendString(" ")
	page.appendFloat32(page.height - y1)
	page.appendString(" ")
	page.appendFloat32(x2)
	page.appendString(" ")
	page.appendFloat32(page.height - y2)
	page.appendString(" ")
	page.appendFloat32(x3)
	page.appendString(" ")
	page.appendFloat32(page.height - y3)
	page.appendString(" c\n")
}

// AddCircularArcToPath adds a circular arc to the current path.
// It returns the control points and the end point of the last curve segment.
func (page *Page) AddCircularArcToPath(
	x, y, r, startAngle, sweepDegrees float32) []float32 {
	return page.AddArcToPath(x, y, r, r, startAngle, sweepDegrees)
}

// AddArcToPath adds an elliptical arc to the current path.
// It returns the control points and the end point of the last curve segment.
// A sweep of 0 adds nothing, one of more than a full turn is one full turn, and
// one that is not a number, or infinite, is refused.
func (page *Page) AddArcToPath(
	x, y, rx, ry, startAngle, sweepDegrees float32) []float32 {
	var x1, y1, x2, y2, x3, y3 float32

	sweepDegrees, ok := page.arcSweep(sweepDegrees)
	if !ok {
		return []float32{x1, y1, x2, y2, x3, y3}
	}
	numSegments := int(math.Ceil(float64(math.Abs(float64(sweepDegrees)) / 90.0)))
	angleRad := float64(float64(float64(startAngle)*math.Pi) / 180.0)
	deltaPerSeg := float64(float64(float64(sweepDegrees/float32(numSegments))*math.Pi) / 180.0)

	for i := 0; i < numSegments; i++ {
		segStart := angleRad
		segEnd := angleRad + deltaPerSeg
		deltaRad := segEnd - segStart // guaranteed ≤ ±π/2

		// Calculate safe κ
		k := float32(float64(4.0 / 3.0 * math.Tan(float64(deltaRad/4.0))))

		cosStart := float32(math.Cos(segStart))
		sinStart := float32(math.Sin(segStart))
		cosEnd := float32(math.Cos(segEnd))
		sinEnd := float32(math.Sin(segEnd))

		// End points
		x0 := x + float32(rx*cosStart)
		y0 := y + float32(ry*sinStart)
		x3 = x + float32(rx*cosEnd)
		y3 = y + float32(ry*sinEnd)

		// Control points
		x1 = x0 - (float32(float32(k*rx) * sinStart))
		y1 = y0 + (float32(float32(k*ry) * cosStart))
		x2 = x3 + (float32(float32(k*rx) * sinEnd))
		y2 = y3 - (float32(float32(k*ry) * cosEnd))

		if i == 0 {
			page.MoveTo(x0, y0)
		}
		page.CurveTo(x1, y1, x2, y2, x3, y3)

		angleRad = segEnd
	}

	return []float32{x1, y1, x2, y2, x3, y3}
}

// arcSweep returns the sweep of an arc, at most a full turn either way, and
// false for a sweep that draws nothing: 0, or one that is not a number or is
// infinite, which is refused, as it would take a curve for every quarter turn
// of it.
func (page *Page) arcSweep(sweepDegrees float32) (float32, bool) {
	if math.IsNaN(float64(sweepDegrees)) || math.IsInf(float64(sweepDegrees), 0) {
		page.pdf.fail("The sweep of an arc must be a finite number of degrees.")
		return 0, false
	}
	if sweepDegrees == 0 {
		return 0, false
	}
	return max(-360, min(360, sweepDegrees)), true
}

// BezierCurveTo draw a Bézier curve starting from the current point.
// Please note: You must call the fillPath, closePath or strokePath method after the last bezierCurveTo call.
//
// Author: Pieter Libin, pieter@emweb.be
//
//   - p1: first control point
//   - p2: second control point
//   - p3: end point
func (page *Page) BezierCurveTo(p1, p2, p3 *Point) {
	page.appendPoint(p1)
	page.appendPoint(p2)
	page.appendPoint(p3)
	page.appendString("c\n")
}

// setTextFont sets the text font.
func (page *Page) setTextFont(font *Font, fontSize float32) *Page {
	return page.writeTextFont(font, fontSize, false)
}

// setPreciseTextFont sets the text font of SVG text, whose size is in the units
// of the image: with a scale in the text matrix, 0.125 written as 0.13 is 4% too
// large, and 0.004 written as 0 draws nothing.
func (page *Page) setPreciseTextFont(font *Font, fontSize float32) *Page {
	return page.writeTextFont(font, fontSize, true)
}

func (page *Page) writeTextFont(font *Font, fontSize float32, precise bool) *Page {
	if font.pdf != nil && font.pdf != page.pdf {
		page.pdf.fail("The font belongs to another PDF.")
	}
	page.textFontSize = fontSize
	// The size as it was written counts too: 0.125 written as 0.13 for text
	// drawn before is not the 0.125 of SVG text in the same font.
	if page.writtenFont == font && page.writtenFontSize == fontSize &&
		page.writtenFontPrecise == precise {
		return page // The text is drawn in this font already
	}
	page.writtenFont = font
	page.writtenFontSize = fontSize
	page.writtenFontPrecise = precise
	if font.pdf == nil || font.pdf == page.pdf {
		font.referenced = true // Never a write to the font of another PDF
	}
	if page.form != nil {
		name := font.fontID
		if name == "" {
			name = "F" + strconv.Itoa(font.objNumber)
		}
		page.keepResource(readResource{category: "/Font", name: "/" + name, font: font})
	}
	if font.fontID != "" {
		page.appendByte('/')
		page.appendString(font.fontID)
	} else {
		page.appendString("/F")
		page.appendInteger(font.objNumber)
	}
	page.appendByte(token.Space)
	if precise {
		page.appendPrecise(fontSize)
	} else {
		page.appendFloat32(fontSize)
	}
	page.appendString(" Tf\n")
	return page
}

// DrawRoundedRect draws the outline of a rectangle with rounded corners using the
// current pen color.
//   - x: the x coordinate of the top left corner.
//   - y: the y coordinate of the top left corner.
//   - w: the width.
//   - h: the height.
//   - r1: the horizontal radius of the corners.
//   - r2: the vertical radius of the corners.
func (page *Page) DrawRoundedRect(x, y, w, h, r1, r2 float32) {
	page.drawRoundedRect(x, y, w, h, r1, r2, pathoperator.Stroke)
}

// FillRoundedRect fills a rectangle with rounded corners using the current brush
// color.
//   - x: the x coordinate of the top left corner.
//   - y: the y coordinate of the top left corner.
//   - w: the width.
//   - h: the height.
//   - r1: the horizontal radius of the corners.
//   - r2: the vertical radius of the corners.
func (page *Page) FillRoundedRect(x, y, w, h, r1, r2 float32) {
	page.drawRoundedRect(x, y, w, h, r1, r2, pathoperator.Fill)
}

// drawRoundedRect draws a rectangle with rounded corners with the path operator.
// Code provided by:
// Dominique Andre Gunia <contact@dgunia.de>
func (page *Page) drawRoundedRect(x, y, w, h, r1, r2 float32, pathOperator pathoperator.PathOperator) {
	// The best 4-spline magic number
	var m4 float32 = 0.55228

	list := []*Point{}

	// Starting point
	list = append(list, NewPoint(x+w-r1, y))
	list = append(list, NewControlPointC(x+w-r1+float32(m4*r1), y))
	list = append(list, NewControlPointC(x+w, y+r2-float32(m4*r2)))
	list = append(list, NewPoint(x+w, y+r2))

	list = append(list, NewPoint(x+w, y+h-r2))
	list = append(list, NewControlPointC(x+w, y+h-r2+float32(m4*r2)))
	list = append(list, NewControlPointC(x+w-float32(m4*r1), y+h))
	list = append(list, NewPoint(x+w-r1, y+h))

	list = append(list, NewPoint(x+r1, y+h))
	list = append(list, NewControlPointC(x+r1-float32(m4*r1), y+h))
	list = append(list, NewControlPointC(x, y+h-float32(m4*r2)))
	list = append(list, NewPoint(x, y+h-r2))

	list = append(list, NewPoint(x, y+r2))
	list = append(list, NewControlPointC(x, y+r2-float32(m4*r2)))
	list = append(list, NewControlPointC(x+float32(m4*r1), y))
	list = append(list, NewPoint(x+r1, y))
	list = append(list, NewPoint(x+w-r1, y))

	page.DrawPath(list, pathOperator)
}

// ClipPath clips the path.
func (page *Page) ClipPath() {
	page.appendString("W\n")
	page.appendString("n\n") // Close the path without painting it.
}

// ClipRect sets the clipping path to the specified rectangle.
func (page *Page) ClipRect(x, y, w, h float32) {
	page.MoveTo(x, y)
	page.LineTo(x+w, y)
	page.LineTo(x+w, y+h)
	page.LineTo(x, y+h)
	page.ClipPath()
}

// SetCropBox sets the page CropBox.
// See page 77 of the PDF32000_2008.pdf specification.
//   - upperLeftX: the top left X coordinate of the CropBox.
//   - upperLeftY: the top left Y coordinate of the CropBox.
//   - lowerRightX: the bottom right X coordinate of the CropBox.
//   - lowerRightY: the bottom right Y coordinate of the CropBox.
func (page *Page) SetCropBox(upperLeftX, upperLeftY, lowerRightX, lowerRightY float32) *Page {
	page.cropBox = []float32{upperLeftX, upperLeftY, lowerRightX, lowerRightY}
	return page
}

// SetBleedBox sets the page BleedBox.
// See page 77 of the PDF32000_2008.pdf specification.
//   - upperLeftX: the top left X coordinate of the BleedBox.
//   - upperLeftY: the top left Y coordinate of the BleedBox.
//   - lowerRightX: the bottom right X coordinate of the BleedBox.
//   - lowerRightY: the bottom right Y coordinate of the BleedBox.
func (page *Page) SetBleedBox(upperLeftX, upperLeftY, lowerRightX, lowerRightY float32) *Page {
	page.bleedBox = []float32{upperLeftX, upperLeftY, lowerRightX, lowerRightY}
	return page
}

// SetTrimBox sets the page TrimBox.
// See page 77 of the PDF32000_2008.pdf specification.
//   - upperLeftX: the top left X coordinate of the TrimBox.
//   - upperLeftY: the top left Y coordinate of the TrimBox.
//   - lowerRightX: the bottom right X coordinate of the TrimBox.
//   - lowerRightY: the bottom right Y coordinate of the TrimBox.
func (page *Page) SetTrimBox(upperLeftX, upperLeftY, lowerRightX, lowerRightY float32) *Page {
	page.trimBox = []float32{upperLeftX, upperLeftY, lowerRightX, lowerRightY}
	return page
}

// SetArtBox sets the page ArtBox.
// See page 77 of the PDF32000_2008.pdf specification.
//   - upperLeftX: the top left X coordinate of the ArtBox.
//   - upperLeftY: the top left Y coordinate of the ArtBox.
//   - lowerRightX: the bottom right X coordinate of the ArtBox.
//   - lowerRightY: the bottom right Y coordinate of the ArtBox.
func (page *Page) SetArtBox(upperLeftX, upperLeftY, lowerRightX, lowerRightY float32) *Page {
	page.artBox = []float32{upperLeftX, upperLeftY, lowerRightX, lowerRightY}
	return page
}

func (page *Page) appendPointXY(x, y float32) {
	page.appendFloat32(x)
	page.appendString(" ")
	page.appendFloat32(page.height - y)
	page.appendString(" ")
}

func (page *Page) appendPoint(point *Point) {
	page.appendFloat32(point.x)
	page.appendString(" ")
	page.appendFloat32(page.height - point.y)
	page.appendString(" ")
}

func (page *Page) drawWord(font *Font, buf *strings.Builder, brush [3]float32, colors map[string]int32) {
	if buf.Len() > 0 {
		// A keyword is matched as written, or ignoring case when the map
		// holds it in lower case, as TextBlock.SetHighlightColors does
		brushColor, ok := colors[buf.String()]
		if !ok {
			brushColor, ok = colors[lowerAsJava(buf.String())]
		}
		if ok {
			page.SetBrushColor(brushColor)
		} else {
			page.SetBrushColorRGB(brush)
		}

		if font.isCoreFont {
			page.drawASCIIWord(font, buf.String())
		} else {
			page.appendString("<")
			page.drawUnicodeString(font, buf.String())
			page.appendString("> Tj\n")
		}

		buf.Reset()
	}
}

// drawASCIIWord draws a word of colored text in a core font in a TJ array of
// its own, moved first by the kerning of the pair it starts with the last
// character of the word before it: StringWidth measures the whole text, and
// "Y." with a colored "Y" was drawn wider than it measured, as each word was
// kerned on its own (the review of 28 October 2026).
func (page *Page) drawASCIIWord(font *Font, text string) {
	page.appendString("[")
	if font.kernPairs {
		runes := font.withoutIgnorables([]rune(text))
		if len(runes) > 0 {
			c1 := font.coreFontCode(runes[0])
			if page.kernFont == font && page.kernPrevious >= 0 {
				if kerning := font.kerning(page.kernPrevious, c1); kerning != 0 {
					page.appendInteger(-kerning)
				}
			}
			page.kernFont = font
			page.kernPrevious = font.coreFontCode(runes[len(runes)-1])
		}
	}
	page.appendString("<")
	page.drawASCIIString(font, text)
	page.appendString(">] TJ\n")
}

func (page *Page) drawColoredString(font *Font, str string, brush [3]float32, colors map[string]int32) {
	page.kernChain = true
	defer func() {
		page.kernChain = false
		page.kernFont = nil
	}()
	var buf1 strings.Builder
	var buf2 strings.Builder
	inWord := false
	for _, ch := range str {
		// A combining mark belongs to the character before it, so that a word
		// keeps its accents, which are placed on their letters and matched
		// with the word.
		if !unicode.IsMark(ch) {
			inWord = unicode.IsLetter(ch) || unicode.IsDigit(ch)
		}
		if inWord {
			page.drawWord(font, &buf2, brush, colors)
			buf1.WriteRune(ch)
		} else {
			page.drawWord(font, &buf1, brush, colors)
			buf2.WriteRune(ch)
		}
	}
	page.drawWord(font, &buf1, brush, colors)
	page.drawWord(font, &buf2, brush, colors)
}

func (page *Page) setStructElementsPageObjNumber(pageObjNumber int) {
	for _, element := range page.structures {
		element.pageObjNumber = pageObjNumber
	}
}

// knownStructure returns the structure type when it is one of structelem's,
// and P after recording the mistake when it is not: StructElem is a string,
// and any one was written raw, "P /Bogus (x" as the type of an element and
// in the content (review of 17 October 2026). Java's is an enum.
func (page *Page) knownStructure(structure structelem.StructElem) structelem.StructElem {
	switch structure {
	case structelem.Document, structelem.Part, structelem.Div, structelem.Sect,
		structelem.H1, structelem.H2, structelem.H3, structelem.H4, structelem.H5, structelem.H6,
		structelem.P, structelem.Title, structelem.Lbl, structelem.BlockQuote,
		structelem.Span, structelem.Em, structelem.Strong, structelem.Code,
		structelem.Link, structelem.Annot, structelem.L, structelem.LI, structelem.LBody,
		structelem.Table, structelem.TR, structelem.TH, structelem.TD,
		structelem.THead, structelem.TBody, structelem.TFoot, structelem.Caption,
		structelem.Figure, structelem.Artifact:
		return structure
	}
	page.pdf.fail("The structure type " + strconv.Quote(string(structure)) +
		" is not one: use one of structelem's.")
	return structelem.P
}

// AddBDC begins marked content for a structure element with BDC, when the
// document is tagged: PDF/UA, or a PDF/A of level A.
func (page *Page) AddBDC(structure structelem.StructElem, language, actualText, altDescription string) {
	page.addBDC(structure, language, actualText, altDescription, "")
}

// addBDC begins the marked content of a structure element that has attributes
// of its own, like a table cell that holds its text and nothing else and so
// needs no paragraph under it.
func (page *Page) addBDC(
	structure structelem.StructElem, language, actualText, altDescription, attributes string) {
	structure = page.knownStructure(structure)
	// An artifact is not an element of the structure: what is drawn as one,
	// like a text line of the structure type Artifact, is marked as one.
	if structure == structelem.Artifact {
		page.AddArtifactBMC()
		return
	}
	page.markedContentDepth++
	if structure == structelem.Figure {
		page.figure = nil // Until it is made below, if it is tagged
	}
	if page.pdf.isTagged() && page.artifactDepth == 0 {
		// A figure stands for what it draws, which only the one who draws it
		// can say, so PDF/UA asks for a description of every one.
		if structure == structelem.Figure && strings.TrimSpace(altDescription) == "" {
			page.pdf.fail(
				"A figure of a tagged document, PDF/UA or PDF/A of level A, needs an alternative description.")
		}
		// The marked content of a paragraph that is drawn word by word
		// belongs to the one element of the paragraph; a figure in it, as the
		// linked marker of a wrapped table cell, is an element of its own,
		// with its description (the review of 9 October 2026: it was lost).
		if parent := page.mcidParent; parent != nil && structure != structelem.Figure {
			if altDescription != "" {
				parent = page.describedWords(parent, altDescription)
			} else {
				page.words = nil
			}
			parent.mcids = append(parent.mcids, page.mcid)
			page.appendString("/")
			page.appendString(parent.structure)
			page.appendString(" <</MCID ")
			page.appendInteger(page.mcid)
			page.mcid++
			// A word of another language than its paragraph says so in its
			// marked content, as the paragraph is one element for all of them.
			if language != "" {
				page.appendString(" /Lang <")
				page.appendString(hex.EncodeToString([]byte(language)))
				page.appendString(">")
			}
			page.appendString(">>\n")
			page.appendString("BDC\n")
			return
		}
		if structure == structelem.Figure && page.figurePiece() {
			return
		}
		element := newStructElement()
		element.structure = string(structure)
		element.mcid = page.mcid
		element.language = language
		element.actualText = actualText
		element.altDescription = altDescription
		element.attributes = attributes
		page.addStructure(element, page.structParent)
		page.amongTheWords(element)

		page.appendString("/")
		page.appendString(string(structure))
		page.appendString(" <</MCID ")
		page.appendInteger(page.mcid)
		page.mcid++
		page.appendString(">>\n")
		page.appendString("BDC\n")
		// The content of a figure is the figure: what it draws inside, such as the
		// bars and the digits of a barcode, is neither tagged again nor marked as
		// an artifact, as it would be inside an artifact, since its description
		// stands for it.
		if structure == structelem.Figure {
			page.artifactDepth = page.markedContentDepth
			page.figure = element
			page.pieces, page.piecesFigure = page.pieceOf, element
		}
	}
}

// figurePiece begins the marked content of a piece of a Figure text line that
// a TextFrame or TextColumn draws in rows, or word by word, as one more of
// the Figure of the piece drawn just before it in the paragraph, and returns
// true; or false when it is the first piece. A figure is one element whose
// description a screen reader reads once: each piece was a Figure of its own,
// with the description of the whole line again.
func (page *Page) figurePiece() bool {
	figure := page.piecesFigure
	parent := page.mcidParent
	if page.pieceOf == nil || page.pieces != page.pieceOf || figure == nil ||
		parent == nil || parent != page.structParent || figure.parent != parent ||
		len(parent.mcids) == 0 || parent.mcids[len(parent.mcids)-1] != -figure.objNumber {
		return false
	}
	if figure.mcid >= 0 {
		figure.mcids = append(figure.mcids, figure.mcid)
		figure.mcid = -1
	}
	figure.mcids = append(figure.mcids, page.mcid)
	page.appendString("/Figure <</MCID ")
	page.appendInteger(page.mcid)
	page.mcid++
	page.appendString(">>\n")
	page.appendString("BDC\n")
	page.artifactDepth = page.markedContentDepth
	page.figure = figure
	return true
}

// amongTheWords puts the element, a kid of a paragraph drawn word by word,
// like the Figure of an image in a composite text line, among the words of the
// paragraph, whose /K lists its marked contents and its kids in the order
// they are drawn: it was left out, and read by no screen reader.
func (page *Page) amongTheWords(element *structElement) {
	if parent := page.mcidParent; parent != nil && parent == page.structParent {
		parent.mcids = append(parent.mcids, -element.objNumber)
	}
}

// describedWords returns the Span of a text line with an alternate description
// that is drawn in a paragraph word by word or row by row: the description is
// of the whole text line, so its words are the marked content of one element,
// which takes its place among the words of the paragraph and is read once.
func (page *Page) describedWords(parent *structElement, altDescription string) *structElement {
	if page.words == nil || page.words.parent != parent || page.words.altDescription != altDescription {
		page.words = newStructElement()
		page.words.structure = string(structelem.Span)
		page.words.mcid = -1
		page.words.altDescription = altDescription
		page.addStructure(page.words, parent)
		parent.mcids = append(parent.mcids, -page.words.objNumber)
	}
	return page.words
}

// SetFigureBoundingBox sets the bounding box of the figure that AddBDC began
// last: the box it is drawn in, x and y its top left corner, w wide and h
// tall. PDF/UA asks for the bounding box of every figure, which a screen
// reader or a program that reflows the page uses to find it. The figures of
// the library, images, SVG images, charts, barcodes and QR codes, set it
// themselves; a figure drawn with AddBDC and AddEMC around other drawing
// needs it set before AddEMC. It does nothing in a document that is not
// tagged.
func (page *Page) SetFigureBoundingBox(x, y, w, h float32) {
	if page.figure == nil {
		return
	}
	// Moved and turned with the containers it is drawn in
	x1, y1, x2, y2 := page.transformedBox(x, y, x+w, y+h)
	// In the coordinates of PDF, from the bottom left of the page
	page.figure.attributes = "<</O /Layout /BBox [" +
		string(fastfloat.ToByteArray(x1)) + " " +
		string(fastfloat.ToByteArray(page.height-y2)) + " " +
		string(fastfloat.ToByteArray(x2)) + " " +
		string(fastfloat.ToByteArray(page.height-y1)) + "]>>"
}

// AddArtifactBMC begins marked content for an artifact when the document is tagged: PDF/UA, or a PDF/A of level A.
func (page *Page) AddArtifactBMC() {
	page.markedContentDepth++
	if page.artifactDepth == 0 {
		page.artifactDepth = page.markedContentDepth
		if page.pdf.isTagged() {
			page.appendString("/Artifact BMC\n")
		}
	}
}

// addArtifactBDC begins marked content for an artifact of the type that the
// properties give, like "/Type /Pagination /Subtype /Footer" for a running
// footer, when the document is tagged, as AddArtifactBMC does.
func (page *Page) addArtifactBDC(properties string) {
	page.markedContentDepth++
	if page.artifactDepth == 0 {
		page.artifactDepth = page.markedContentDepth
		if page.pdf.isTagged() {
			page.appendString("/Artifact <<")
			page.appendString(properties)
			page.appendString(">> BDC\n")
		}
	}
}

// DrawGlyphs draws glyphs that another text engine shaped -- HarfBuzz
// (go-text/typesetting), Java's java.awt.font, Android's TextShaper, Apple's
// Core Text -- by their numbers in the font, at their places, as outlines:
// each glyph is drawn as the shape the font file gives it, filled in the
// page's brush color. This is how text PDFjet does not shape itself, such as
// Hindi or Khmer, is drawn: the engine finds the glyphs and their places, and
// PDFjet draws them. positions holds the x and the baseline y of each glyph,
// in points from the top left corner of the page: x0, y0, x1, y1 and so on;
// text is the text the glyphs stand for, as it is read, and language its
// language, such as "hi" or "km", or "" for none.
//
// What the outlines give: the text looks as the engine shaped it, on any
// screen and in print, with no font in the document, as the font is only read
// for its outlines. The text they stand for is their actual text, in the
// language given, in any document. In a tagged document, PDF/UA or a PDF/A of
// level A, the glyphs are part of the content they are drawn in, such as a
// paragraph begun with AddBDC, or, drawn outside any, a paragraph of their
// own, and screen readers read their actual text. What they do not give: the text cannot be selected, copied or
// searched, as it is not text. A document that needs its exact text along can
// carry it with PDF.AttachText.
//
// Each glyph is drawn once, as a form XObject of its outline, and placed
// wherever it is drawn: a page of Hindi or Khmer draws some 150 glyphs some
// 2,000 times. The glyph numbers must be those of the font file the engine
// shaped with, loaded as this font: a TrueType font, or an OpenType font of
// CFF outlines; not a core font or a CJK font.
func (page *Page) DrawGlyphs(font *Font, glyphs []int, positions []float32, text, language string) {
	pdf := page.pdf
	if !page.glyphsDrawable(font, glyphs, positions) {
		return
	}
	tagged := pdf.isTagged() && page.artifactDepth == 0
	if tagged && len(glyphs) > 0 && text == "" {
		pdf.fail("DrawGlyphs in a tagged document needs the text the glyphs stand for, which screen readers read.")
		return
	}
	if len(glyphs) == 0 {
		return
	}
	// A paragraph of their own, in a tagged document, drawn outside any
	own := tagged && !page.insideTaggedContent()
	if own {
		page.AddBDC(structelem.P, language, "", "")
	}
	page.beginActualText(text, language)
	page.placeGlyphs(font, font.size, glyphs, positions)
	page.endActualText()
	if own {
		page.AddEMC()
	}
}

// glyphsDrawable checks the font, the glyphs and their positions for
// DrawGlyphs, and reads the font's outlines the first time; false, the
// document failed, when they cannot be drawn.
func (page *Page) glyphsDrawable(font *Font, glyphs []int, positions []float32) bool {
	pdf := page.pdf
	if font == nil {
		pdf.fail("DrawGlyphs needs a font, glyphs and their positions.")
		return false
	}
	if font.pdf != nil && font.pdf != pdf {
		pdf.fail("The font belongs to another PDF.")
		return false
	}
	if font.isCoreFont || font.isCJK || font.program == nil {
		pdf.fail("DrawGlyphs needs a font loaded from the font file the glyphs were shaped with.")
		return false
	}
	if len(positions) != 2*len(glyphs) {
		pdf.fail("DrawGlyphs needs an x and a y for each glyph.")
		return false
	}
	for _, v := range positions {
		if !(math.Abs(float64(v)) <= 1e6) { // NaN too
			pdf.fail("DrawGlyphs needs positions between -1,000,000 and 1,000,000 points.")
			return false
		}
	}
	// The size times the glyphs' matrix is written with 7 decimals
	if !(font.size > 0 && font.size <= 10000) { // NaN too
		pdf.fail("DrawGlyphs needs a font size of more than 0 and at most 10,000 points.")
		return false
	}
	program := font.program
	if _, err := program.outlines(); err != nil {
		pdf.fail(err.Error())
		return false
	}
	for _, gid := range glyphs {
		if gid < 0 || gid >= program.outline.count() {
			pdf.fail(fmt.Sprintf("The font has no glyph number %d.", gid))
			return false
		}
	}
	return true
}

// beginActualText begins, in any document but inside an artifact, the
// marked content of glyphs drawn as outlines, with the text they stand for, and its language,
// as its actual text (ISO 32000-1, 14.9.4); endActualText ends it.
func (page *Page) beginActualText(text, language string) {
	// In any document, tagged or not: marked content of its own needs no
	// structure, and gives the outlines their text
	if page.artifactDepth != 0 {
		return
	}
	page.appendString("/Span <<")
	if language != "" {
		page.appendString("/Lang <")
		page.appendString(hex.EncodeToString([]byte(language)))
		page.appendString("> ")
	}
	page.appendString("/ActualText <")
	page.appendString(toUTF16Hex(text))
	page.appendString(">>> BDC\n")
}

func (page *Page) endActualText() {
	if page.artifactDepth == 0 {
		page.appendString("EMC\n")
	}
}

// placeGlyphs draws the glyphs, checked by glyphsDrawable, at the size, each
// as the stamp of its outline, made the first time the glyph is drawn.
func (page *Page) placeGlyphs(font *Font, size float32, glyphs []int, positions []float32) {
	pdf := page.pdf
	font.drawnAsOutlines = true
	program := font.program
	outline := program.outline
	for k, gid := range glyphs {
		// The glyph's stamp, made the first time it is drawn; nil for a
		// glyph of no outline, as the space
		stamp, ok := program.glyphStamps[gid]
		if !ok {
			path, err := outline.outline(gid)
			if err != nil {
				pdf.fail(err.Error())
				return
			}
			if path.operators != "" {
				stamp = newGlyphStamp(pdf, path)
			}
			program.glyphStamps[gid] = stamp
		}
		if stamp != nil {
			stamp.placeGlyph(page, glyphMatrix(outline.matrixOf(gid), size,
				positions[2*k], page.height-positions[2*k+1]))
		}
	}
}

// glyphMatrix returns the matrix that draws the units of a glyph at its
// place: its matrix to the em, times the size, moved to x and y, in the
// coordinates of PDF.
func glyphMatrix(m [6]float64, size, x, y float32) string {
	s := float64(size)
	return glyphDecimals(float64(m[0]*s), 7) + " " +
		glyphDecimals(float64(m[1]*s), 7) + " " +
		glyphDecimals(float64(m[2]*s), 7) + " " +
		glyphDecimals(float64(m[3]*s), 7) + " " +
		glyphDecimals(float64(m[4]*s)+float64(x), 2) + " " +
		glyphDecimals(float64(m[5]*s)+float64(y), 2)
}

// insideTaggedContent reports whether what is drawn now is inside real
// content of a tagged document: marked content an AddBDC began and AddEMC has
// not ended, with no artifact around it, like a paragraph whose letters are
// drawn as stamps.
func (page *Page) insideTaggedContent() bool {
	return page.pdf.isTagged() && page.markedContentDepth > 0 && page.artifactDepth == 0
}

// addShapeBDC begins the marked content of a shape, like a line or an arc: a
// paragraph when it is given an alternate description or an actual text, which
// a screen reader reads, and otherwise an artifact, the decoration it is.
func (page *Page) addShapeBDC(language, actualText, altDescription string) {
	if altDescription == "" && actualText == "" {
		page.AddArtifactBMC()
	} else {
		page.AddBDC(structelem.P, language, actualText, altDescription)
	}
}

// AddEMC adds EMC to the page.
func (page *Page) AddEMC() {
	if page.markedContentDepth == 0 {
		page.pdf.fail("AddEMC was called without a matching AddBDC or AddArtifactBMC.")
		return
	}
	if page.artifactDepth == 0 || page.artifactDepth == page.markedContentDepth {
		page.artifactDepth = 0
		// The figure ends here, and a bounding box set after it is not its own
		page.figure = nil
		if page.pdf.isTagged() {
			page.appendString("EMC\n")
		}
	}
	page.markedContentDepth--
}

// noteHeading notes a heading of a tagged document, H1 to H6, with its text
// and the top of its text at x, for the bookmarks that the document has when
// it has none of its own. The top is moved with the containers the heading is
// drawn in. A heading inside an artifact, like a running header, is not noted,
// nor anything that is not a heading.
func (page *Page) noteHeading(structure structelem.StructElem, text string, x, top float32) {
	level := headingLevel(structure)
	if level == 0 || !page.pdf.isTagged() || page.artifactDepth != 0 {
		return
	}
	title := strings.Join(strings.Fields(text), " ")
	if title == "" {
		return
	}
	_, top = page.transformed(x, top)
	page.pdf.headings = append(page.pdf.headings, heading{level: level, title: title, page: page, top: top})
}

// addLinkBDC begins the marked content of a text that is a link, and returns
// the Link element its annotation joins, as PDF/UA asks: the Link holds the
// text and the annotation both, so that a screen reader reads the text as the
// link. The Link is a kid of the element of the text, structure, which it
// makes, like the P of a text line, or it is among the words of a paragraph
// drawn word by word. It returns nil, and begins the marked content as
// AddBDC does, in a document that is not tagged or inside an artifact or a
// figure, where the link stays an element of its own.
func (page *Page) addLinkBDC(
	structure structelem.StructElem, language, actualText, altDescription string) *structElement {
	if !page.pdf.isTagged() || page.artifactDepth != 0 || structure == structelem.Artifact {
		page.addBDC(structure, language, actualText, altDescription, "")
		return nil
	}
	page.markedContentDepth++
	link := newStructElement()
	link.structure = string(structelem.Link)
	link.mcid = page.mcid
	link.language = language
	if parent := page.mcidParent; parent != nil {
		// A word of a paragraph: the Link takes its place among the words
		link.altDescription = altDescription
		page.addStructure(link, parent)
		parent.mcids = append(parent.mcids, -link.objNumber)
	} else if structure == structelem.Link {
		link.actualText = actualText
		link.altDescription = altDescription
		page.addStructure(link, page.structParent)
	} else {
		element := page.addStructElement(page.structParent, structure, "")
		element.language = language
		element.actualText = actualText
		element.altDescription = altDescription
		page.addStructure(link, element)
	}
	page.appendString("/Link <</MCID ")
	page.appendInteger(page.mcid)
	page.mcid++
	page.appendString(">>\n")
	page.appendString("BDC\n")
	return link
}

// beginLink begins the Link element of content that is a link and is drawn
// as elements of its own, like the Figure of an image, which become its kids;
// endLink ends it. It returns the Link, which the annotation of the link
// joins, or nil in a document that is not tagged or inside an artifact or a
// figure.
func (page *Page) beginLink() *structElement {
	link := page.addStructElement(page.structParent, structelem.Link, "")
	if link != nil {
		page.amongTheWords(link)
		page.structElementStack = append(page.structElementStack, page.structParent)
		page.structParent = link
	}
	return link
}

// endLink ends the Link that beginLink began, if it began one.
func (page *Page) endLink(link *structElement) {
	if link != nil {
		page.EndStructElement()
	}
}

// addStructElement adds a structure element that groups the elements added
// after it, like a table row, as a kid of the parent, or of the Document
// element when the parent is nil. It returns nil when the document is not
// tagged or the content drawn is an artifact.
func (page *Page) addStructElement(parent *structElement, structure structelem.StructElem,
	attributes string) *structElement {
	return page.addStructElementOpen(parent, structure, attributes, false)
}

// BeginStructElement begins a structure element of a tagged document, PDF/UA or a PDF/A of level A, that
// what is drawn until EndStructElement becomes the kids of, like the L of a
// list whose items are drawn one at a time. The calls nest, and every one
// needs its EndStructElement. In a document that is not tagged both do
// nothing.
//
// A list of two items is:
//
//	page.BeginStructElement(structelem.L)
//	for i, item := range items {
//		page.BeginStructElement(structelem.LI)
//		pdfjet.NewTextLine(font, strconv.Itoa(i+1)+".").
//			SetStructureType(structelem.Lbl).SetLocation(70, y).DrawOn(page)
//		pdfjet.NewTextLine(font, item).
//			SetStructureType(structelem.LBody).SetLocation(90, y).DrawOn(page)
//		page.EndStructElement()
//	}
//	page.EndStructElement()
func (page *Page) BeginStructElement(structure structelem.StructElem) {
	page.beginStructElement(structure, "")
}

// beginStructElement is BeginStructElement, the element with attributes, as a
// list's /ListNumbering.
func (page *Page) beginStructElement(structure structelem.StructElem, attributes string) {
	element := page.addStructElement(page.structParent, structure, attributes)
	page.structElementStack = append(page.structElementStack, page.structParent)
	if element != nil {
		page.structParent = element
	}
}

// EndStructElement ends the structure element that BeginStructElement began.
func (page *Page) EndStructElement() {
	if len(page.structElementStack) == 0 {
		page.pdf.fail("EndStructElement was called without a matching BeginStructElement.")
		return
	}
	last := len(page.structElementStack) - 1
	page.structParent = page.structElementStack[last]
	page.structElementStack = page.structElementStack[:last]
}

// addStructElementOpen adds a structure element that groups its kids. An open
// element is one a drawable goes on adding to after the page it was made on is
// written, like the Table of a table that runs over pages.
func (page *Page) addStructElementOpen(
	parent *structElement, structure structelem.StructElem, attributes string, open bool) *structElement {
	structure = page.knownStructure(structure)
	if !page.pdf.isTagged() || page.artifactDepth != 0 {
		return nil
	}
	element := newStructElement()
	element.structure = string(structure)
	element.mcid = -1
	element.attributes = attributes
	element.open = open
	page.addStructure(element, parent)
	return element
}

// addStructure gives the element its object number, which its parent and its
// kids refer to before it is written, and adds it to its parent and to the
// page. A parent keeps the numbers of its kids and not the kids, so that a
// page can write its elements and let go of them.
func (page *Page) addStructure(element, parent *structElement) {
	// An artifact is marked content outside the structure, which PDF/UA
	// does not allow an element of the structure to be.
	if element.structure == string(structelem.Artifact) {
		page.pdf.fail("An artifact is not a structure element: " +
			"draw it between AddArtifactBMC and AddEMC.")
	}
	page.pdf.reserveStructTreeNumbers()
	element.objNumber = page.pdf.reserveObjNumber()
	element.pageObjNumber = page.objNumber
	element.parent = parent
	if parent != nil {
		parent.kids = append(parent.kids, element.objNumber)
	}
	page.structures = append(page.structures, element)
}

// addAnnotation adds annotation to the page.
func (page *Page) addAnnotation(annotation *annotationObject) {
	// The element of an annotation of a tagged document is written with its
	// page, and a page that was written has no place for it.
	if page.pdf.isTagged() && !page.open() {
		return
	}
	// PDF/A-1 has the annotations of PDF 1.4 alone, and the polygon came with
	// PDF 1.5 (ISO 19005-1, 6.5.2): veraPDF refused the document.
	if annotation.annotationType == annotationPolygon && page.pdf.isPDFA1() {
		page.pdf.fail("A document of " + page.pdf.compliance.String() +
			" cannot have a polygon annotation: PDF/A-1 has none; PDF/A-2 and PDF/A-3 have it.")
		return
	}
	page.transformAnnotation(annotation)
	if annotation.hitSize > 0 {
		annotation.x1, annotation.x2 = hitSpan(annotation.x1, annotation.x2, annotation.hitSize, page.width)
		annotation.y1, annotation.y2 = hitSpan(annotation.y1, annotation.y2, annotation.hitSize, page.height)
	}
	annotation.setDescriptionFallback()
	annotation.y1 = page.height - annotation.y1
	annotation.y2 = page.height - annotation.y2
	page.annots = append(page.annots, annotation)
	if page.pdf.isTagged() {
		// A link joins the Link element of the content it is drawn on, which
		// its text stands for; its own description stays in its Contents
		if link := annotation.linkElement; link != nil {
			link.annotation = annotation
			return
		}
		element := newStructElement()
		element.mcid = -1 // It stands for the annotation, not for marked content
		// PDF/UA puts a link in a Link element, and any other annotation in an Annot element.
		element.structure = string(structelem.Annot)
		if annotation.annotationType == annotationLink {
			element.structure = string(structelem.Link)
		}
		element.language = annotation.language
		element.actualText = annotation.actualText
		element.altDescription = annotation.altDescription
		// An annotation that is not a link, a note, a shape or a file, is
		// described by what it says, or by its title, as a viewer shows them:
		// its element has no text of its own, which PAC would read as text of
		// only whitespace
		contents, title := annotation.contents, annotation.title
		if file := annotation.fileAttachment; file != nil {
			contents, title = file.contents, file.title
		}
		if element.altDescription == "" {
			element.altDescription = contents
		}
		if element.altDescription == "" {
			element.altDescription = title
		}
		// An annotation stands for what it says, which only the one who
		// draws it can say, as a figure does.
		if strings.TrimSpace(element.altDescription) == "" {
			page.pdf.fail("An annotation of a tagged document, PDF/UA or PDF/A of level A, " +
				"needs contents, a title or an alternative description.")
		}
		element.annotation = annotation
		page.addStructure(element, page.structParent)
	}
}

// hitSpan returns the span lo to hi of an annotation at least size long around
// its center, and moved inside 0 to limit, not cut, as long as it fits.
func hitSpan(lo, hi, size, limit float32) (float32, float32) {
	if hi-lo < size {
		center := float32((lo + hi) / 2.0)
		lo = center - float32(size/2.0)
		hi = lo + size
	}
	if hi > limit {
		lo -= hi - limit
		hi = limit
	}
	if lo < 0 {
		hi = min(hi-lo, limit)
		lo = 0
	}
	return lo, hi
}

// transformed returns where the point x, y of what is drawn is on the page,
// after the transform of the containers it is drawn in.
func (page *Page) transformed(x, y float32) (float32, float32) {
	t := page.transform
	if t == nil {
		return x, y
	}
	return float32(t[0]*x) + float32(t[2]*y) + t[4], float32(t[1]*x) + float32(t[3]*y) + t[5]
}

// transformedBox returns the box, left, top, right and bottom, that holds the
// rectangle between the corners x1, y1 and x2, y2 after the transform of the
// containers it is drawn in, which can turn it.
func (page *Page) transformedBox(x1, y1, x2, y2 float32) (float32, float32, float32, float32) {
	if page.transform == nil {
		return min(x1, x2), min(y1, y2), max(x1, x2), max(y1, y2)
	}
	ax, ay := page.transformed(x1, y1)
	bx, by := page.transformed(x2, y1)
	cx, cy := page.transformed(x2, y2)
	dx, dy := page.transformed(x1, y2)
	return min(ax, bx, cx, dx), min(ay, by, cy, dy), max(ax, bx, cx, dx), max(ay, by, cy, dy)
}

// pushTransform concatenates the transform of a container, in the order of
// transformed, to that of the containers it is in, and returns the transform
// that popTransform puts back after the container is drawn.
func (page *Page) pushTransform(m [6]float32) *[6]float32 {
	saved := page.transform
	if t := saved; t != nil {
		m = [6]float32{
			float32(t[0]*m[0]) + float32(t[2]*m[1]),
			float32(t[1]*m[0]) + float32(t[3]*m[1]),
			float32(t[0]*m[2]) + float32(t[2]*m[3]),
			float32(t[1]*m[2]) + float32(t[3]*m[3]),
			float32(t[0]*m[4]) + float32(t[2]*m[5]) + t[4],
			float32(t[1]*m[4]) + float32(t[3]*m[5]) + t[5],
		}
	}
	page.transform = &m
	return saved
}

// popTransform puts back the transform that pushTransform returned.
func (page *Page) popTransform(saved *[6]float32) {
	page.transform = saved
}

// transformAnnotation moves the rectangle of an annotation drawn in a
// container, and the vertices of a polygon, with the container, as its drawing
// is moved. The rectangle of a turned annotation is the box that holds it.
func (page *Page) transformAnnotation(annotation *annotationObject) {
	if page.transform == nil {
		return
	}
	if annotation.annotationType == annotationPolygon && len(annotation.vertices) >= 2 {
		// The vertices are relative to the first corner, and each is turned with it
		x0, y0 := page.transformed(annotation.x1, annotation.y1)
		vertices := make([]float32, len(annotation.vertices)&^1)
		for i := 0; i+1 < len(annotation.vertices); i += 2 {
			x, y := page.transformed(annotation.x1+annotation.vertices[i], annotation.y1+annotation.vertices[i+1])
			vertices[i], vertices[i+1] = x-x0, y-y0
		}
		annotation.vertices = vertices
		annotation.x2, annotation.y2 = page.transformed(annotation.x2, annotation.y2)
		annotation.x1, annotation.y1 = x0, y0
		return
	}
	annotation.x1, annotation.y1, annotation.x2, annotation.y2 = page.transformedBox(
		annotation.x1, annotation.y1, annotation.x2, annotation.y2)
}

func (page *Page) beginTransform(x, y, xScale, yScale float32) {
	page.SaveGraphicsState()

	page.appendPrecise(xScale)
	page.appendString(" 0 0 ")
	page.appendPrecise(yScale)
	page.appendString(" ")
	page.appendFloat32(x)
	page.appendString(" ")
	page.appendFloat32(y)
	page.appendString(" cm\n")
}

func (page *Page) endTransform() {
	page.RestoreGraphicsState()
}

// DrawContents draws the contents on the page.
func (page *Page) DrawContents(
	content []byte,
	h float32, // The height of the graphics object in points.
	x float32,
	y float32,
	xScale float32,
	yScale float32) {
	page.beginTransform(x, (page.height-float32(yScale*h))-y, xScale, yScale)
	page.appendByteArray(content)
	page.appendString("\n") // The content can end with an operator, like ET.
	page.endTransform()
}

// DrawStringUsingSpacing draws the characters of the string dx apart, the
// first one at (x, y).
func (page *Page) DrawStringUsingSpacing(font *Font, fontSize float32, text string, x, y, dx float32) {
	x1 := x
	for _, ch := range text {
		page.DrawStringUsingFontSize(font, fontSize, string(ch), x1, y)
		x1 += dx
	}
}

// AddWatermark add watermark to the page.
func (page *Page) AddWatermark(font *Font, text string) {
	hypotenuse := float32(math.Sqrt(
		float64(float32(page.height*page.height) + float32(page.width*page.width))))
	stringWidth := font.StringWidth(font.size, text)
	offset := float32((hypotenuse - stringWidth) / 2.0)
	angle := math.Atan(float64(page.height / page.width))
	watermark := NewTextLine(font, "")
	watermark.SetTextColor(color.LightGray)
	watermark.SetText(text)
	watermark.SetLocation(
		float32(float64(float64(offset)*math.Cos(angle))),
		page.height-float32(float64(float64(offset)*math.Sin(angle))))
	watermark.SetTextRotation(-(int)(float64(angle * (180.0 / math.Pi))))
	// A watermark is no part of the content, which a screen reader skips.
	page.addArtifactBDC("/Type /Pagination /Subtype /Watermark")
	watermark.DrawOn(page)
	page.AddEMC()
}

// GetContent returns a copy of the content stream of this page.
func (page *Page) GetContent() []byte {
	return slices.Clone(page.buf)
}

// SetRotation rotates this page clockwise when it is displayed, by 0, 90, 180 or
// 270 degrees, as every rotation in PDFjet turns and as /Rotate does. Other
// angles are ignored.
func (page *Page) SetRotation(degrees int) *Page {
	if degrees == 0 || degrees == 90 || degrees == 180 || degrees == 270 {
		page.rotateDegrees = float32(degrees)
	}
	return page
}

// InvertYAxis inverts the Y axis.
func (page *Page) InvertYAxis() {
	page.appendString("1 0 0 -1 0 ")
	page.appendFloat32(page.height)
	page.appendString(" cm\n")
}

// Transform concatenates a transformation matrix to the current one. Save the
// graphics state before and restore it after. The values are the scale x, skew
// x, translate x, skew y, scale y and translate y at the MScaleX to MTransY
// indices, the first six values of an Android Matrix.getValues() array. The
// page height is divided by the vertical scale.
func (page *Page) Transform(values []float32) {
	if len(values) < 6 {
		page.pdf.fail(transformCount)
		return
	}
	scalex := values[MScaleX]
	scaley := values[MScaleY]
	transx := values[MTransX]
	transy := values[MTransY]

	page.appendPrecise(scalex)
	page.appendString(" ")
	page.appendPrecise(values[MSkewX])
	page.appendString(" ")
	page.appendPrecise(values[MSkewY])
	page.appendString(" ")
	page.appendPrecise(scaley)
	page.appendString(" ")

	if math.Asin(float64(values[MSkewY])) != 0.0 {
		transx -= float32(values[MSkewY]*page.height) / scaley
	}

	page.appendFloat32(transx)
	page.appendString(" ")
	page.appendFloat32(-transy)
	page.appendString(" cm\n")

	page.height = page.height / scaley
}

// AddHeader adds header to this page.
func (page *Page) AddHeader(textLine *TextLine) [2]float32 {
	return page.AddHeaderOffsetBy(textLine, float32(1.5*textLine.font.GetAscent(textLine.fontSize)))
}

// AddHeaderOffsetBy adds header to this page offset by the specified value.
func (page *Page) AddHeaderOffsetBy(textLine *TextLine, offset float32) [2]float32 {
	textLine.SetLocation(float32((page.GetWidth()-textLine.GetWidth())/2), offset)
	// A running header is no part of the content, which a screen reader skips.
	page.addArtifactBDC("/Type /Pagination /Subtype /Header")
	xy := textLine.DrawOn(page)
	page.AddEMC()
	xy[1] += textLine.font.GetDescent(textLine.fontSize)
	return xy
}

// AddFooter adds footer to this page.
func (page *Page) AddFooter(textLine *TextLine) [2]float32 {
	if textLine == nil {
		return page.AddFooterOffsetBy(nil, 0)
	}
	return page.AddFooterOffsetBy(textLine, textLine.font.GetAscent(textLine.fontSize))
}

// AddFooterOffsetBy adds footer to this page offset by the specified value.
func (page *Page) AddFooterOffsetBy(textLine *TextLine, offset float32) [2]float32 {
	if textLine == nil {
		page.pdf.fail("AddFooter needs a TextLine, such as NewTextLine(font, \"Page 1 of 3\"): to have no footer, " +
			"do not call it.")
		return [2]float32{}
	}
	textLine.SetLocation(float32((page.GetWidth()-textLine.GetWidth())/2), page.GetHeight()-offset)
	// A running footer, like a page number, is no part of the content, which a
	// screen reader skips.
	page.addArtifactBDC("/Type /Pagination /Subtype /Footer")
	xy := textLine.DrawOn(page)
	page.AddEMC()
	return xy
}

// beginText begins text block.
func (page *Page) beginText() {
	page.appendString("BT\n")
}

// endText ends text block.
func (page *Page) endText() {
	page.appendString("ET\n")
}

// setTextLocation moves the text position to the specified location.
func (page *Page) setTextLocation(x, y float32) *Page {
	page.appendFloat32(x)
	page.appendByte(token.Space)
	page.appendFloat32(page.height - y)
	page.appendString(" Td\n")
	return page
}

// drawTextLine draws a string at the specified location using the current font size.
func (page *Page) drawTextLine(font *Font, str string, x float32, y float32) {
	page.beginText()
	page.setTextLocation(x, y)
	page.setTextFont(font, font.size)
	page.showString(font, str)
	page.endText()
}

// grow makes room in the page content for n more bytes, doubling the buffer as
// Java's ContentBuffer does. Go's append grows a buffer this size by a quarter,
// which copies the content of a page about five times over as it fills.
func (page *Page) grow(n int) {
	if cap(page.buf)-len(page.buf) >= n {
		return
	}
	size := 2 * cap(page.buf)
	if size < 2048 {
		size = 2048
	}
	for size-len(page.buf) < n {
		size *= 2
	}
	buf := make([]byte, len(page.buf), size)
	copy(buf, page.buf)
	page.buf = buf
}

func (page *Page) appendInteger(value int) {
	if page.open() {
		page.grow(20) // The digits of an int64 and its sign
		page.buf = strconv.AppendInt(page.buf, int64(value), 10)
	}
}

func (page *Page) appendFloat32(value float32) {
	if page.open() {
		if !fastfloat.IsWritable(value) {
			page.pdf.fail(notWritable)
		}
		page.grow(24) // The digits of a float and its sign and point
		page.buf = fastfloat.Append(page.buf, value)
	}
}

// appendPrecise appends a number of a scale, written with five decimals, as
// hundredths would change the size: 0.125 was written as 0.13, 4% too large,
// and 0.004 as 0, which drew nothing (review of 30 October 2026, B6).
func (page *Page) appendPrecise(value float32) {
	if page.open() {
		if !fastfloat.IsWritable(value) {
			page.pdf.fail(notWritable)
		}
		page.grow(fastfloat.MaxLength)
		page.buf = fastfloat.AppendPrecise(page.buf, value)
	}
}

func (page *Page) appendString(s1 string) {
	if page.open() {
		page.grow(len(s1))
		page.buf = append(page.buf, s1...)
	}
}

func (page *Page) appendByte(b byte) {
	if page.open() {
		page.grow(1)
		page.buf = append(page.buf, b)
	}
}

func (page *Page) appendByteArray(a []byte) {
	if page.open() {
		page.grow(len(a))
		page.buf = append(page.buf, a...)
	}
}

// rotateAroundCenter rotates the coordinate system around the specified center.
func (page *Page) rotateAroundCenter(centerX, centerY, degrees float32) {
	page.appendTranslation(centerX, centerY)

	radians := float64(float64(float64(degrees)*math.Pi) / 180)
	page.appendRotation(float32(math.Cos(radians)), float32(math.Sin(radians)))

	page.appendTranslation(-centerX, -centerY)
}

// appendTranslation appends the cm operator that moves the origin by x and y.
func (page *Page) appendTranslation(x, y float32) {
	page.appendString("1 0 0 1 ")
	page.appendFloat32(x)
	page.appendString(" ")
	page.appendFloat32(y)
	page.appendString(" cm\n")
}

// appendMatrix appends the cm operator of the matrix a b c d e f.
func (page *Page) appendMatrix(a, b, c, d, e, f float32) {
	for _, value := range [5]float32{a, b, c, d, e} {
		page.appendFloat32(value)
		page.appendString(" ")
	}
	page.appendFloat32(f)
	page.appendString(" cm\n")
}

// appendRotation appends the cm operator of the rotation with the cosine and
// the sine, written with five decimals, as hundredths would turn it by another
// angle, by 1.15 degrees for 1.
func (page *Page) appendRotation(cos, sin float32) {
	// A NaN or infinite angle fails the document, as a NaN coordinate does: it
	// wrote 0 0 0 0 0 0 cm, and the content vanished (review of 12 October
	// 2026, F12).
	if !fastfloat.IsWritable(cos) || !fastfloat.IsWritable(sin) {
		page.pdf.fail(notWritable)
	}
	if page.open() {
		page.grow(4 * fastfloat.MaxLength)
		page.buf = fastfloat.AppendPrecise(page.buf, cos)
		page.buf = append(page.buf, ' ')
		page.buf = fastfloat.AppendPrecise(page.buf, sin)
		page.buf = append(page.buf, ' ')
		page.buf = fastfloat.AppendPrecise(page.buf, -sin)
		page.buf = append(page.buf, ' ')
		page.buf = fastfloat.AppendPrecise(page.buf, cos)
		page.buf = append(page.buf, " 0 0 cm\n"...)
	}
}

// toUTF16Hex returns the string as a PDF text string, in UTF-16BE with a byte
// order mark, written in hexadecimal.
func toUTF16Hex(str string) string {
	const digits = "0123456789ABCDEF"
	units := utf16.Encode([]rune(str))
	buf := make([]byte, 4, 4+4*len(units))
	copy(buf, "FEFF")
	for _, unit := range units {
		buf = append(buf, digits[unit>>12], digits[unit>>8&0xF], digits[unit>>4&0xF], digits[unit&0xF])
	}
	return string(buf)
}

func (page *Page) drawTextBlock(
	font *Font,
	fallbackFont *Font,
	fontSize float32,
	fallbackFontSize float32,
	textLines []*TextLine,
	x float32,
	y float32,
	leading float32,
	textColor [3]float32,
	highlightColors map[string]int32,
	language string) {

	if len(textLines) == 0 {
		return
	}
	// The fallback font is used as drawStringUsingHighlightColors uses it.
	hasFallbackFont := fallbackFont != nil && fallbackFont != font &&
		!font.isCJK && !fallbackFont.isCJK

	// A span gives the language of the text, for screen readers and text extraction.
	hasLanguage := language != ""
	if hasLanguage {
		page.appendString("/Span <</Lang <")
		page.appendString(toUTF16Hex(language))
		page.appendString(">>> BDC\n")
	}
	page.appendString("BT\n")
	page.SetBrushColorRGB(textColor)
	page.setTextFont(font, fontSize)
	yText := y
	for _, textLine := range textLines {
		if textLine.shaped != nil {
			// Glyphs a shaper found, drawn as outlines, out of the text object
			page.appendString("ET\n")
			page.drawShapedLine(textLine.shaped, x+textLine.xOffset, yText+font.GetAscent(fontSize), language)
			page.appendString("BT\n")
			yText += leading
			continue
		}
		page.appendString("1 0 0 1 ")
		page.appendFloat32(x + textLine.xOffset)
		page.appendString(" ")
		page.appendFloat32(page.height - (yText + font.GetAscent(fontSize)))
		page.appendString(" Tm\n")
		if hasFallbackFont {
			page.drawTextBlockLine(font, fallbackFont, fontSize, fallbackFontSize, textLine.text, textColor,
				highlightColors)
		} else if highlightColors == nil {
			page.showString(font, textLine.text)
		} else {
			page.drawColoredString(font, textLine.text, textColor, highlightColors)
		}
		if textLine.trailingSpace {
			// The space the line was wrapped at, drawn after it: no ink, and
			// the next line is placed with its own matrix, so nothing moves.
			page.showString(font, single.Space)
		}
		yText += leading
	}
	page.appendString("ET\n")
	if hasLanguage {
		page.appendString("EMC\n")
	}

	yLine := y + font.GetBodyHeight(fontSize)
	yStrike := y + font.GetAscent(fontSize) - float32(font.GetBodyHeight(fontSize)/4.0)
	decorated := false
	for _, textLine := range textLines {
		if textLine.underline || textLine.strikeout {
			decorated = true
			break
		}
	}
	if decorated {
		// The lines are drawn in the color of the text and as thick as the
		// font says they are, as TextLine draws them.
		page.SetPenWidth(font.GetUnderlineThickness(fontSize))
		page.SetPenColorRGB(textColor)
	}
	for _, textLine := range textLines {
		if textLine.underline || textLine.strikeout {
			width := font.StringWidth(fontSize, textLine.text)
			if textLine.shaped != nil {
				width = textLine.shaped.line.Width
			} else if hasFallbackFont {
				width = font.stringWidthFBSizes(fallbackFont, fontSize, fallbackFontSize, textLine.text)
			}
			if textLine.underline {
				page.MoveTo(x+textLine.xOffset, yLine)
				page.LineTo(x+textLine.xOffset+width, yLine)
				page.StrokePath()
			}
			if textLine.strikeout {
				page.MoveTo(x+textLine.xOffset, yStrike)
				page.LineTo(x+textLine.xOffset+width, yStrike)
				page.StrokePath()
			}
		}
		yLine += leading
		yStrike += leading
	}
}

// drawTextBlockLine draws a line of a text block at the text position, with the
// characters the font has no glyph for in the fallback font, as
// drawStringUsingHighlightColors draws them.
func (page *Page) drawTextBlockLine(
	font, fallbackFont *Font, fontSize, fallbackFontSize float32,
	text string, textColor [3]float32, highlightColors map[string]int32) {
	activeFont := font
	start := 0
	for i := 0; i < len(text); {
		_, size := utf8.DecodeRuneInString(text[i:])
		if charFont := fontOf(font, fallbackFont, activeFont, text, i); charFont != activeFont {
			page.drawTextBlockRun(activeFont, text[start:i], textColor, highlightColors)
			start = i
			activeFont = charFont
			if activeFont == font {
				page.setTextFont(activeFont, fontSize)
			} else {
				page.setTextFont(activeFont, fallbackFontSize)
			}
		}
		i += size
	}
	page.drawTextBlockRun(activeFont, text[start:], textColor, highlightColors)
	if activeFont != font {
		page.setTextFont(font, fontSize) // The next line starts in the font
	}
}

// showString shows the string at the text position in the font: in a TJ
// array of its character codes for a core font, or a Tj of its glyphs.
func (page *Page) showString(font *Font, str string) {
	if font.isCoreFont {
		page.appendString("[<")
		page.drawASCIIString(font, str)
		page.appendString(">] TJ\n")
	} else {
		page.appendString("<")
		page.drawUnicodeString(font, str)
		page.appendString("> Tj\n")
	}
}

// drawTextBlockRun draws the text at the text position in the font set last.
func (page *Page) drawTextBlockRun(
	font *Font, text string, textColor [3]float32, highlightColors map[string]int32) {
	if text == "" {
		return
	}
	if highlightColors != nil {
		page.drawColoredString(font, text, textColor, highlightColors)
	} else {
		page.showString(font, text)
	}
}
