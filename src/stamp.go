// stamp.go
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
	"bytes"
	"github.com/edragoev1/pdfjet/v9/src/color"
	"math"
	"slices"
	"strconv"
	"strings"

	"github.com/edragoev1/pdfjet/v9/src/internal/compressor"
	"github.com/edragoev1/pdfjet/v9/src/internal/fastfloat"
	"github.com/edragoev1/pdfjet/v9/src/internal/token"
	"github.com/edragoev1/pdfjet/v9/src/pathoperator"
)

// Stamp is content that is drawn once with the path and text methods of this
// type, written to the document as a PDF form XObject by Complete, and
// placed on pages with DrawOn, at a location, a rotation and a scale, as a
// Container is. On a page read from an existing PDF it is added to the
// objects of that PDF by Page.Complete, once for the pages of the same
// objects, so that AddObjects can still add them.
//
// What a stamp is good at: the content is in the file once, and each
// placement is the q, the transform and the Do that name it -- 83 bytes for a
// 200 by 50 point box with two lines of text, against the 367 a Container
// writes into every page for the same drawing. From the fourth page on the
// stamp is the smaller of the two: over 100 pages it saves 12,855 bytes of a
// 104,530 byte file, and over 500 pages 66,052 of 275,553. The whole stamp is
// one structure element in a PDF/UA document, with the alternate description,
// the language and the actual text it is given, which is what a logo or a
// watermark wants. A stamp given neither is an artifact, decoration; but
// drawn between the AddBDC and the AddEMC of real content, such as a
// paragraph whose letters are stamps, each drawn once and placed wherever it
// appears, it is part of that content, read as its actual text.
//
// What it costs: a stamp draws with the methods of this type -- MoveTo,
// LineTo, CurveTo, DrawRect, FillRect and DrawText -- and holds no
// drawable of its own, so it has no images, no annotations, no tables and no
// barcodes. Its text needs a font that is embedded in the document: a core
// font and a CJK font are refused, since a stamp has no map from their
// characters to their glyphs. It has to be completed before it is drawn, and
// completed once. On fewer than four pages it is the larger of the two, since
// its XObject costs about 300 bytes of its own.
//
// Use a Container instead to group drawable elements -- Rect, TextLine,
// Image, Table, a chart, a barcode, an annotation -- that are moved, rotated
// and scaled together, and to lay a group out once for one page. A container
// can hold a stamp, so a header written once can be placed inside a group
// that is rotated with the rest of it.
//
// Please see Example_31.
type Stamp struct {
	objNumber      int
	pdf            *PDF
	x              float32
	y              float32
	width          float32
	height         float32
	drawn          bool // Whether its content is drawn, at the height it had
	rotateDegrees  float32
	scaleX         float32
	scaleY         float32
	buf            *bytes.Buffer
	fonts          []*Font
	language       string
	actualText     string
	altDescription string
	completed      bool
	// A glyph's stamp: its box and its content, compressed
	glyphBBox    string
	glyphContent []byte
	// On pages that were read: the number of its name, past those a page
	// holds, and its copy in the objects of the last of them it was added to
	readNumber int
	readCopy   *PDFobj
}

// NewStamp creates a stamp for the specified document.
func NewStamp(pdf *PDF) *Stamp {
	return &Stamp{
		pdf:    pdf,
		buf:    &bytes.Buffer{},
		scaleX: 1.0,
		scaleY: 1.0,
	}
}

// SetSize sets the size of this stamp, before anything is drawn on it: its y
// runs down from its top.
func (s *Stamp) SetSize(width, height float32) *Stamp {
	if s.drawn && height != s.height {
		s.pdf.fail(stampSizeFirst)
	}
	s.width = width
	s.height = height
	return s
}

// stampSizeFirst is the message of a stamp drawn on before its size is set.
const stampSizeFirst = "Set the size of the stamp before drawing on it: its y runs down from its top."

// stampY returns the y of the stamp's content of the y from its top. Drawn
// before the stamp had a size, the content was below it, and was not seen
// (review of 12 October 2026, F13).
func (s *Stamp) stampY(y float32) float32 {
	if s.height == 0 {
		s.pdf.fail(stampSizeFirst)
	}
	s.drawn = true
	return s.height - y
}

// AddFont adds a font used by the text on this stamp.
func (s *Stamp) AddFont(font *Font) *Stamp {
	if font.pdf != nil && font.pdf != s.pdf {
		s.pdf.fail("The font belongs to another PDF.")
		return s
	}
	font.referenced = true
	// Fonts of one face share one object, named once
	for _, f := range s.fonts {
		if f.objNumber == font.objNumber {
			return s
		}
	}
	s.fonts = append(s.fonts, font)
	return s
}

// SetLocation sets the location of the top left corner of this stamp on the page.
// It returns the stamp as a Drawable, so in a chain of setter calls
// SetLocation goes last, right before DrawOn.
func (s *Stamp) SetLocation(x, y float32) Drawable {
	s.x = x
	s.y = y
	return s
}

// SetLanguage sets the language of this stamp, used for accessibility, for example "en-US".
func (s *Stamp) SetLanguage(language string) *Stamp {
	s.language = language
	return s
}

// SetAltDescription sets the alternate description of this stamp.
func (s *Stamp) SetAltDescription(altDescription string) *Stamp {
	s.altDescription = altDescription
	return s
}

// SetActualText sets the actual text for this stamp.
func (s *Stamp) SetActualText(actualText string) *Stamp {
	s.actualText = actualText
	return s
}

func (s *Stamp) appendFloat(value float32) {
	if !s.open() {
		return
	}
	if !fastfloat.IsWritable(value) {
		s.pdf.fail(notWritable)
	}
	s.buf.Write(fastfloat.ToByteArray(value))
}

func (s *Stamp) appendInt(value int) {
	if s.open() {
		s.buf.WriteString(strconv.Itoa(value))
	}
}

func (s *Stamp) appendString(str string) {
	if s.open() {
		s.buf.WriteString(str)
	}
}

// open returns true until Complete: the content drawn after it would be lost.
func (s *Stamp) open() bool {
	if s.completed {
		s.pdf.fail("The stamp was already completed.")
		return false
	}
	return true
}

// SetFillColorRGB sets the fill color for the content drawn after it,
// from the red, green and blue components, from 0.0 to 1.0.
func (s *Stamp) SetFillColorRGB(rgbColor [3]float32) *Stamp {
	s.appendFloat(rgbColor[0])
	s.appendString(" ")
	s.appendFloat(rgbColor[1])
	s.appendString(" ")
	s.appendFloat(rgbColor[2])
	s.appendString(" rg\n")
	return s
}

// SetFillColor sets the fill color for the content drawn after it,
// as a 0xRRGGBB value, for example color.Blue.
// color.Transparent leaves it unchanged.
func (s *Stamp) SetFillColor(c int32) *Stamp {
	if c == color.Transparent {
		return s
	}
	return s.SetFillColorRGB(colorToRGB(c))
}

// SetStrokeColorRGB sets the stroke color for the content drawn after it,
// from the red, green and blue components, from 0.0 to 1.0.
func (s *Stamp) SetStrokeColorRGB(rgbColor [3]float32) *Stamp {
	s.appendFloat(rgbColor[0])
	s.appendString(" ")
	s.appendFloat(rgbColor[1])
	s.appendString(" ")
	s.appendFloat(rgbColor[2])
	s.appendString(" RG\n")
	return s
}

// SetStrokeColor sets the stroke color for the content drawn after it,
// as a 0xRRGGBB value, for example color.Blue.
// color.Transparent leaves it unchanged.
func (s *Stamp) SetStrokeColor(c int32) *Stamp {
	if c == color.Transparent {
		return s
	}
	return s.SetStrokeColorRGB(colorToRGB(c))
}

// SetStrokeWidth sets the stroke width for the content drawn after it.
func (s *Stamp) SetStrokeWidth(width float32) *Stamp {
	if width < 0 {
		s.pdf.fail("The stroke width cannot be negative.")
		return s
	}
	s.appendFloat(width)
	s.appendString(" w\n")
	return s
}

// MoveTo begins a new path at the specified point.
func (s *Stamp) MoveTo(x, y float32) *Stamp {
	s.appendFloat(x)
	s.appendString(" ")
	s.appendFloat(s.stampY(y))
	s.appendString(" m\n")
	return s
}

// LineTo adds a straight line from the current point to the specified point.
func (s *Stamp) LineTo(x, y float32) *Stamp {
	s.appendFloat(x)
	s.appendString(" ")
	s.appendFloat(s.stampY(y))
	s.appendString(" l\n")
	return s
}

// CurveTo adds a cubic Bézier curve from the current point to x3, y3,
// using x1, y1 and x2, y2 as control points.
func (s *Stamp) CurveTo(x1, y1, x2, y2, x3, y3 float32) *Stamp {
	s.appendFloat(x1)
	s.appendString(" ")
	s.appendFloat(s.stampY(y1))
	s.appendString(" ")
	s.appendFloat(x2)
	s.appendString(" ")
	s.appendFloat(s.stampY(y2))
	s.appendString(" ")
	s.appendFloat(x3)
	s.appendString(" ")
	s.appendFloat(s.stampY(y3))
	s.appendString(" c\n")
	return s
}

// StrokePath strokes the current path.
func (s *Stamp) StrokePath() *Stamp {
	s.appendString("S\n")
	return s
}

// ClosePath closes and strokes the current path.
func (s *Stamp) ClosePath() *Stamp {
	s.appendString("s\n")
	return s
}

// FillPath fills the current path.
func (s *Stamp) FillPath() *Stamp {
	s.appendString("f\n")
	return s
}

// CloseFillAndStrokePath closes, fills and strokes the current path.
func (s *Stamp) CloseFillAndStrokePath() *Stamp {
	s.appendString("b\n")
	return s
}

// DrawRect draws the outline of a rectangle with its top left corner at x, y.
func (s *Stamp) DrawRect(x, y, w, h float32) *Stamp {
	s.MoveTo(x, y)
	s.LineTo(x+w, y)
	s.LineTo(x+w, y+h)
	s.LineTo(x, y+h)
	s.ClosePath()
	return s
}

// FillRect draws a filled rectangle with its top left corner at x, y.
func (s *Stamp) FillRect(x, y, w, h float32) *Stamp {
	s.MoveTo(x, y)
	s.LineTo(x+w, y)
	s.LineTo(x+w, y+h)
	s.LineTo(x, y+h)
	s.FillPath()
	return s
}

// DrawTextUsingParams draws text using the font, font size, location and text in the parameters.
func (s *Stamp) DrawTextUsingParams(params *TextParameters) *Stamp {
	if params == nil {
		s.pdf.fail("Stamp text needs a font and a text.")
		return s
	}
	return s.DrawText(params.font, params.fontSize, params.x, params.y, params.text)
}

// DrawText draws text on this stamp with an embedded font, which the stamp
// adds to its fonts.
func (s *Stamp) DrawText(font *Font, fontSize, x, y float32, text string) *Stamp {
	if font == nil {
		s.pdf.fail("Stamp text needs a font and a text.")
		return s
	}
	if font.isCoreFont || font.isCJK {
		s.pdf.fail("A stamp draws text with an embedded font, not a core or CJK font.")
		return s
	}
	if font.pdf != nil && font.pdf != s.pdf {
		// Refused, and not drawn, which would change the font of another
		// PDF (review of 12 October 2026, C3)
		s.pdf.fail("The font belongs to another PDF.")
		return s
	}
	s.AddFont(font)
	s.appendString("BT\n")
	s.appendString("/F")
	s.appendInt(font.objNumber)
	s.appendString(" ")
	s.appendFloat(fontSize)
	s.appendString(" Tf\n")
	s.appendFloat(x)
	s.appendString(" ")
	s.appendFloat(s.stampY(y))
	s.appendString(" Td\n")
	s.appendString("<")
	s.drawEncodedText(font, text)
	s.appendString("> Tj\n")
	s.appendString("ET\n")
	return s
}

// SetRotation rotates this stamp around its center: clockwise for a positive
// angle, as every rotation in PDFjet turns, and counterclockwise for a negative
// angle.
func (s *Stamp) SetRotation(degrees float64) *Stamp {
	// The rotation of the page turns counterclockwise.
	s.rotateDegrees = float32(-degrees)
	return s
}

// ScaleBy scales this stamp around its center when it is placed on a page;
// 1 is its size.
func (s *Stamp) ScaleBy(factor float32) *Stamp {
	return s.ScaleByWidthAndHeight(factor, factor)
}

// ScaleByWidthAndHeight scales this stamp around its center when it is placed
// on a page.
func (s *Stamp) ScaleByWidthAndHeight(sx, sy float32) *Stamp {
	s.scaleX = sx
	s.scaleY = sy
	return s
}

// Complete writes this stamp to the document as a form XObject. Call it
// once, after drawing the content and before DrawOn. A stamp completed before
// anything else is written to the document is written when it is first drawn
// on a page of the document, as the objects of an existing PDF can still be
// added then; on a page read from an existing PDF it is added to the objects
// of that PDF by Page.Complete, once for the pages of the same objects.
func (s *Stamp) Complete() {
	if s.completed {
		s.pdf.fail("Complete was already called on the stamp.")
		return
	}
	s.completed = true
	if len(s.pdf.objOffsets) > 0 {
		s.write()
	}
}

// write writes this stamp to the document as a form XObject.
func (s *Stamp) write() {
	if s.glyphContent != nil {
		s.writeGlyph()
		return
	}
	s.pdf.newObj()
	s.pdf.appendByteArray(token.BeginDictionary)
	s.pdf.appendString("/Type /XObject\n")
	s.pdf.appendString("/Subtype /Form\n")

	s.pdf.appendString("/BBox [0 0 ")
	s.pdf.appendFloat32(s.width)
	s.pdf.appendString(" ")
	s.pdf.appendFloat32(s.height)
	s.pdf.appendString("]\n")

	s.pdf.appendString("/Resources <<\n")
	if len(s.fonts) > 0 {
		s.pdf.appendString("/Font <<\n")
		for _, font := range s.fonts {
			s.pdf.appendString("/F")
			s.pdf.appendInteger(font.objNumber)
			s.pdf.appendString(" ")
			s.pdf.appendInteger(font.objNumber)
			s.pdf.appendString(" 0 R\n")
		}
		s.pdf.appendString(">>\n")
	}
	s.pdf.appendString(">>\n")
	// Encrypted as every other stream of an encrypted document, which the
	// stamp's was not: a reader decrypted its plain bytes, and the stamp was
	// lost (review of 11 October 2026, #1)
	content := s.buf.Bytes()
	if s.pdf.encryption != nil {
		content = s.pdf.encryption.encrypt(content)
	}
	s.pdf.appendStreamBody(content)
	s.pdf.stamps = append(s.pdf.stamps, s)
	s.objNumber = s.pdf.getObjNumber()
}

// newGlyphStamp returns a stamp of the outline of a glyph, which
// Page.DrawGlyphs draws once and places wherever the glyph is drawn: the path
// in the units of the font, y up, filled in the color of the page it is
// placed on, the box of its points its bounding box, its content compressed.
// The placement scales the units to the size of the font.
func newGlyphStamp(pdf *PDF, path glyphPath) *Stamp {
	stamp := NewStamp(pdf)
	stamp.completed = true
	stamp.width = float32(path.xMax - path.xMin)
	stamp.height = float32(path.yMax - path.yMin)
	stamp.glyphBBox = glyphDecimals(math.Floor(path.xMin), 0) + " " + glyphDecimals(math.Floor(path.yMin), 0) +
		" " + glyphDecimals(math.Ceil(path.xMax), 0) + " " + glyphDecimals(math.Ceil(path.yMax), 0)
	stamp.glyphContent = compressor.Deflate([]byte(path.operators + "f\n"))
	return stamp
}

// writeGlyph writes the stamp of a glyph to the document, when it is first
// placed on a page of the document.
func (s *Stamp) writeGlyph() {
	pdf := s.pdf
	content := s.glyphContent
	if pdf.encryption != nil {
		content = pdf.encryption.encrypt(content)
	}
	pdf.newObj()
	pdf.appendString("<<\n/Subtype /Form\n/BBox [")
	pdf.appendString(s.glyphBBox)
	pdf.appendString("]\n/Filter /FlateDecode\n/Length ")
	pdf.appendInteger(len(content))
	pdf.appendString("\n>>\nstream\n")
	pdf.appendByteArray(content)
	pdf.appendString("\nendstream\n")
	pdf.endObj()
	pdf.stamps = append(pdf.stamps, s)
	s.objNumber = pdf.getObjNumber()
}

// nameOn returns the name of this stamp in the resources of the page: on a
// page of the document the stamp, written the first time, and on a page that
// was read its copy in the objects, which Page.Complete adds.
func (s *Stamp) nameOn(page *Page) string {
	if page.pageObj != nil {
		if s.readNumber == 0 {
			page.pdf.readStamps++
			s.readNumber = page.pdf.readStamps
		}
		return page.readResourceName(readResource{category: "/XObject", stamp: s}, "/Fm", s.readNumber)
	}
	if s.objNumber == 0 {
		s.write()
	}
	return page.resourceName("/XObject", "/Fm", s.objNumber, nil, s.objNumber)
}

// addToObjects adds this stamp to the objects of a PDF that was read, once
// for all the pages of the same objects, and returns a reference to it. A
// font of the objects is named by its number there; a font of the document,
// which only Merge can take, by a placeholder of its number.
func (s *Stamp) addToObjects(objects *[]*PDFobj) []string {
	if !inObjects(s.readCopy, *objects) {
		var dict []string
		var stream []byte
		if s.glyphContent != nil {
			dict = slices.Concat([]string{"<<", "/Subtype", "/Form", "/BBox", "["},
				strings.Split(s.glyphBBox, " "), []string{"]", "/Filter", "/FlateDecode"})
			stream = s.glyphContent
		} else {
			dict = []string{"<<", "/Type", "/XObject", "/Subtype", "/Form", "/BBox", "[", "0", "0",
				string(fastfloat.Append(nil, s.width)), string(fastfloat.Append(nil, s.height)), "]",
				"/Resources", "<<"}
			if len(s.fonts) > 0 {
				dict = append(dict, "/Font", "<<")
				for _, font := range s.fonts {
					number := font.objNumber
					if font.pdf != nil {
						written := newPDFobj().setNumber(len(*objects) + 1)
						written.writtenNumber = font.objNumber
						*objects = append(*objects, written)
						number = written.number
					}
					dict = append(dict, "/F"+strconv.Itoa(font.objNumber), strconv.Itoa(number), "0", "R")
				}
				dict = append(dict, ">>")
			}
			dict = append(dict, ">>")
			stream = s.buf.Bytes()
		}
		obj := newPDFobj().setNumber(len(*objects) + 1).setStream(stream)
		obj.dict = append(dict, "/Length", strconv.Itoa(len(stream)), ">>")
		*objects = append(*objects, obj)
		s.readCopy = obj
	}
	return []string{strconv.Itoa(s.readCopy.number), "0", "R"}
}

// placeGlyph places the stamp of a glyph on the page, by the matrix of the
// placement, its six numbers written: q, the matrix, Do and Q.
func (s *Stamp) placeGlyph(page *Page, matrix string) {
	page.appendString("q ")
	page.appendString(matrix)
	page.appendString(" cm ")
	page.appendString(s.nameOn(page))
	page.appendString(" Do Q\n")
}

// drawEncodedText appends the glyph IDs of the text as hexadecimal, the glyphs
// Page draws. The .notdef glyph of a character the font does not have is drawn
// in a marked content span with the character as its actual text, as on a
// page, and so is a glyph the ToUnicode map gives another character, and one
// with a joiner after it that the font has no glyph for, whose actual text has
// the joiner too: it was left out (review of 12 October 2026, R34).
func (s *Stamp) drawEncodedText(font *Font, str string) {
	if traceText != nil {
		traceText(s, font, str)
	}
	runes := []rune(str)
	for i, codePoint := range runes {
		if notDrawnByStamp(font, codePoint) {
			continue
		}
		gid := glyphOf(font, codePoint)
		font.useGlyph(gid)
		font.useChar(codePoint, gid)
		joiner := joinerAfter(font, runes, i)
		if font.lacks(codePoint) || font.drawnAsAnother(codePoint) || joiner != 0 {
			text := textOf(font, codePoint)
			if joiner != 0 {
				text += string(joiner)
			}
			s.appendString("> Tj\n/Span <</ActualText <")
			s.appendString(toUTF16Hex(text))
			s.appendString(">>> BDC\n<")
			s.appendCodePointAsHex(gid)
			s.appendString("> Tj\n")
			if joiner != 0 {
				// A space that takes no room stands in for the joiner, as on
				// a page, see appendGlyphWithActualText.
				space := font.unicodeToGID.get(0x0020)
				font.useGlyph(space)
				s.appendString("[<")
				s.appendCodePointAsHex(space)
				s.appendString("> ")
				s.appendFloat(float32(1000.0*float32(font.glyphAdvance(space))) / float32(font.unitsPerEm))
				s.appendString("] TJ\n")
			}
			s.appendString("EMC\n<")
		} else {
			s.appendCodePointAsHex(gid)
		}
	}
}

// notDrawnByStamp returns true for what Page leaves out, which a Stamp
// leaves out too: the byte order mark, the marks of direction, a joiner the
// font has no glyph for, and what Unicode does not draw; each was drawn as a
// box, wider than StringWidth measured the text (review of 11 October 2026,
// #10).
func notDrawnByStamp(font *Font, c rune) bool {
	return c == 0xFEFF || c == 0x200E || c == 0x200F || isIgnorable(c) ||
		((c == 0x200C || c == 0x200D) && font.unicodeToGID.get(c) == 0)
}

// joinerAfter returns the zero width non-joiner or joiner the font has no
// glyph for that goes with the glyph at i, the last of them before the next
// character drawn, as on a page, or 0 if there is none.
func joinerAfter(font *Font, runes []rune, i int) rune {
	var joiner rune
	for _, c := range runes[i+1:] {
		if !notDrawnByStamp(font, c) {
			break
		}
		if c == 0x200C || c == 0x200D {
			joiner = c
		}
	}
	return joiner
}

func (s *Stamp) appendPoint(point *Point) {
	s.appendFloat(point.x)
	s.appendString(" ")
	s.appendFloat(s.stampY(point.y))
	s.appendString(" ")
}

// DrawPath draws a path through the points. Control points define Bézier curves.
// Fewer than two points paint nothing. A path that ends on a control point,
// whose curve has no end, is refused and nothing of it is drawn.
func (s *Stamp) DrawPath(path []*Point, pathOperator pathoperator.PathOperator) {
	if len(path) < 2 {
		return // A path needs two points to paint anything.
	}
	if message := pathError(path); message != "" {
		s.pdf.fail(message)
		return
	}
	point := path[0]
	s.MoveTo(point.x, point.y)
	var controlPoint byte = 0
	for i := 1; i < len(path); i++ {
		point = path[i]
		if point.controlPoint != 0 {
			controlPoint = point.controlPoint
			s.appendPoint(point)
		} else {
			if controlPoint != 0 {
				s.appendPoint(point)
				s.buf.WriteByte(controlPoint)
				s.buf.WriteByte('\n')
				controlPoint = 0
			} else {
				s.LineTo(point.x, point.y)
			}
		}
	}
	s.appendString(string(pathOperator))
	s.buf.WriteByte('\n')
}

func (s *Stamp) appendCodePointAsHex(codePoint int) {
	s.buf.WriteByte(hexDigits[(codePoint>>12)&0xF])
	s.buf.WriteByte(hexDigits[(codePoint>>8)&0xF])
	s.buf.WriteByte(hexDigits[(codePoint>>4)&0xF])
	s.buf.WriteByte(hexDigits[codePoint&0xF])
}

// DrawOn draws this stamp on the specified page and returns the x and y
// coordinates of its bottom right corner.
func (s *Stamp) DrawOn(page *Page) [2]float32 {
	if page == nil {
		return [2]float32{s.x + s.width, s.y + s.height} // Measured, not drawn
	}
	if page.pdf != s.pdf {
		page.pdf.fail("The stamp belongs to another PDF.")
		return [2]float32{s.x + s.width, s.y + s.height}
	}
	if !s.completed {
		page.pdf.fail("Call Complete on the stamp before drawing it.")
		return [2]float32{s.x + s.width, s.y + s.height}
	}
	if s.width == 0 || s.height == 0 || s.scaleX == 0 || s.scaleY == 0 {
		return [2]float32{s.x + s.width, s.y + s.height} // Nothing to paint.
	}
	if traceStamp != nil {
		traceStamp(s, page)
	}
	// Described, the stamp is read; otherwise it is decoration. Undescribed
	// inside the real content of a tagged page, such as a paragraph whose
	// letters are stamps, it is part of that content: marked as an artifact
	// there it would break PDF/UA (ISO 14289-1, 7.1).
	partOfContent := s.altDescription == "" && s.actualText == "" && page.insideTaggedContent()
	if !partOfContent {
		page.addShapeBDC(s.language, s.actualText, s.altDescription)
	}
	page.SaveGraphicsState()

	drawX := s.x
	drawY := (page.height - s.height) - s.y

	// 5. POSITION: move to desired location on page
	page.appendTranslation(drawX, drawY)

	// 4. MOVE BACK: after rotation
	page.appendTranslation(float32(s.width/2), float32(s.height/2))

	// 3. ROTATE: rotate around origin
	radians := float64(float64(s.rotateDegrees) * (math.Pi / 180))
	page.appendRotation(float32(math.Cos(radians)), float32(math.Sin(radians)))

	// SCALE: around the center, like a Container
	if s.scaleX != 1.0 || s.scaleY != 1.0 {
		page.appendPrecise(s.scaleX)
		page.appendString(" 0 0 ")
		page.appendPrecise(s.scaleY)
		page.appendString(" 0 0 cm\n")
	}

	// 2. MOVE: move the center of the object to origin
	page.appendTranslation(float32(-s.width/2), float32(-s.height/2))

	// 1. DRAW: draw the object
	page.appendString(s.nameOn(page))
	page.appendString(" Do\n")

	page.RestoreGraphicsState()
	if !partOfContent {
		page.AddEMC()
	}

	return [2]float32{s.x + s.width, s.y + s.height}
}
