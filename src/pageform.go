// pageform.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"slices"
	"strconv"
	"strings"

	"github.com/edragoev1/pdfjet/v9/src/internal/compressor"
	"github.com/edragoev1/pdfjet/v9/src/internal/fastfloat"
)

// pageForm is a form XObject of what an SVG image draws apart from its page: a
// group a mask fades, the mask of it, and a stroke or a text of a gradient. It
// is drawn in the coordinates of the page, and names its own resources, as
// PDF/A asks. On a page that was read it is added to the objects at Complete.
type pageForm struct {
	n         int // The number of its object, or on a page that was read of its name
	bbox      string
	group     string // The color space of its transparency group, or "" for a form that is none
	tiling    string // Of a tiling pattern, which is no form: its steps and its matrix
	content   []byte
	resources []readResource
	object    *PDFobj // On a page that was read, once it is added to the objects
}

// formDrawing is a form being drawn, and what its page has meanwhile.
type formDrawing struct {
	outer            *formDrawing
	buf              []byte
	renderingModeSet bool
	resources        []readResource
	names            map[string]bool // Those of the resources
}

// beginForm draws what follows in a form, until endForm. The form sets all it
// draws with: the graphics state the group of a soft mask starts with is not
// one a reader can be relied on for.
func (page *Page) beginForm() {
	page.form = &formDrawing{outer: page.form, buf: page.buf, renderingModeSet: page.renderingModeSet}
	page.buf = nil
	page.renderingModeSet = true
	page.SaveGraphicsState()
	page.brushColorWritten = false
	page.penColorWritten = false
	page.penWidthWritten = false
	page.writtenFont = nil
	page.appendString("[] 0 d\n0 J\n0 j\n4 M\n")
}

// endForm returns the form drawn since beginForm, one for each content however
// often it is drawn: its bounding box on the page, and the color space of its
// transparency group, or "" for none.
func (page *Page) endForm(box [4]float32, group string) *pageForm {
	return page.endFormOf(&pageForm{bbox: string(appendNumbers(nil, box[:])), group: group})
}

// endTiling returns the tiling pattern whose tile was drawn since beginForm: its
// bounding box, how far one tile is from the next, across and up, and the
// matrix from its space to that of the form it is the color in.
func (page *Page) endTiling(bbox, steps, matrix []float32) *pageForm {
	tiling := "/XStep " + string(fastfloat.AppendPrecise(nil, steps[0])) +
		" /YStep " + string(fastfloat.AppendPrecise(nil, steps[1])) +
		" /Matrix [ " + string(appendMatrixOf(nil, matrix)) + " ]"
	box := make([]byte, 0, 64)
	for i, v := range bbox {
		if i > 0 {
			box = append(box, ' ')
		}
		box = fastfloat.AppendPrecise(box, v)
	}
	return page.endFormOf(&pageForm{bbox: string(box), tiling: tiling})
}

// appendNumbers appends the numbers, a space between them.
func appendNumbers(buf []byte, numbers []float32) []byte {
	for i, v := range numbers {
		if i > 0 {
			buf = append(buf, ' ')
		}
		buf = fastfloat.Append(buf, v)
	}
	return buf
}

// appendMatrixOf appends the six numbers of a matrix: what it scales and turns
// by in more decimals than what it moves by.
func appendMatrixOf(buf []byte, matrix []float32) []byte {
	for _, v := range matrix[:4] {
		buf = append(fastfloat.AppendPrecise(buf, v), ' ')
	}
	return appendNumbers(buf, matrix[4:])
}

// endFormOf ends the form being drawn.
func (page *Page) endFormOf(form *pageForm) *pageForm {
	page.RestoreGraphicsState()
	form.content = page.buf
	form.resources = page.form.resources
	page.buf = page.form.buf
	page.renderingModeSet = page.form.renderingModeSet
	page.form = page.form.outer
	pdf := page.pdf
	// The names of a page that was read are raised by a number of its own
	base := -1
	if page.pageObj != nil {
		base = page.resourceBase
	}
	key := strconv.Itoa(base) + "\n" + form.bbox + "\n" + form.group + form.tiling + "\n" + string(form.content)
	if made, ok := pdf.forms[key]; ok {
		return made
	}
	if page.pageObj != nil {
		pdf.readStamps++ // Named among the stamps
		form.n = pdf.readStamps
	} else {
		form.write(pdf)
		if form.tiling == "" {
			pdf.formNumbers = append(pdf.formNumbers, form.n)
		}
	}
	pdf.forms[key] = form
	return form
}

// write writes the form to the document.
func (form *pageForm) write(pdf *PDF) {
	stream := form.content
	if pdf.contentStreamsCompression {
		stream = compressor.Deflate(stream)
	}
	if pdf.encryption != nil {
		stream = pdf.encryption.encrypt(stream)
	}
	pdf.newObj()
	pdf.appendString(strings.Join(form.entries(func(resource readResource) []string {
		if resource.font != nil {
			return []string{strconv.Itoa(resource.font.objNumber), "0", "R"}
		}
		if resource.number != 0 {
			return []string{strconv.Itoa(resource.number), "0", "R"}
		}
		return resource.value
	}), " "))
	if pdf.contentStreamsCompression {
		pdf.appendString(" /Filter /FlateDecode")
	}
	pdf.appendString(" /Length ")
	pdf.appendInteger(len(stream))
	pdf.appendString(" >>\nstream\n")
	pdf.appendByteArray(stream)
	pdf.appendString("\nendstream\n")
	pdf.endObj()
	form.n = pdf.getObjNumber()
	form.content = nil // Written: it is the key of the form still
}

// entries returns the dictionary of the form up to its filter and its length,
// each of its resources the value given for it.
func (form *pageForm) entries(value func(resource readResource) []string) []string {
	dict := []string{"<<", "/Type", "/XObject", "/Subtype", "/Form"}
	if form.tiling != "" {
		dict = append([]string{"<<", "/Type", "/Pattern", "/PatternType", "1", "/PaintType", "1", "/TilingType", "1"},
			strings.Split(form.tiling, " ")...)
	}
	dict = append(append(append(dict, "/BBox", "["), strings.Split(form.bbox, " ")...), "]")
	if form.group != "" {
		dict = append(dict, "/Group", "<<", "/S", "/Transparency", "/CS")
		dict = append(append(dict, strings.Split(form.group, " ")...), ">>")
	}
	dict = append(dict, "/Resources", "<<")
	for _, category := range []string{"/ExtGState", "/Font", "/Pattern", "/Shading", "/XObject"} {
		found := false
		for _, resource := range form.resources {
			if resource.category == category {
				if !found {
					dict = append(dict, category, "<<")
					found = true
				}
				dict = append(append(dict, resource.name), value(resource)...)
			}
		}
		if found {
			dict = append(dict, ">>")
		}
	}
	return append(dict, ">>")
}

// addToObjects adds the form, and what it draws with, to the objects of a PDF
// that was read, once for all the pages of the same objects, and returns a
// reference to it.
func (form *pageForm) addToObjects(page *Page, objects *[]*PDFobj) []string {
	if !inObjects(form.object, *objects) {
		dict := form.entries(func(resource readResource) []string {
			return page.addReadResource(resource, objects)
		})
		stream := form.content
		if page.pdf.contentStreamsCompression {
			stream = compressor.Deflate(stream)
			dict = append(dict, "/Filter", "/FlateDecode")
		}
		form.object = newPDFobj().setNumber(len(*objects) + 1).setStream(stream)
		form.object.dict = append(dict, "/Length", strconv.Itoa(len(stream)), ">>")
		*objects = append(*objects, form.object)
	}
	return []string{strconv.Itoa(form.object.number), "0", "R"}
}

// maskEntries returns the graphics state whose soft mask is the form of the
// number: its luminosity, or its alpha.
func maskEntries(number int, alpha bool) []string {
	kind := "/Luminosity"
	if alpha {
		kind = "/Alpha"
	}
	return []string{"<<", "/Type", "/ExtGState", "/SMask", "<<", "/Type", "/Mask", "/S", kind,
		"/G", strconv.Itoa(number), "0", "R", ">>", ">>"}
}

// drawForm draws the form on the page, or in the form being drawn.
func (page *Page) drawForm(form *pageForm) {
	resource := readResource{category: "/XObject", number: form.n}
	if page.pageObj != nil {
		resource.form = form
	}
	page.appendString(page.readResourceName(resource, "/Fm", form.n))
	page.appendString(" Do\n")
}

// setFormMask fades what is drawn next by the form: by its luminosity, or by
// its alpha.
func (page *Page) setFormMask(form *pageForm, alpha bool) {
	pdf := page.pdf
	key := strings.Join(maskEntries(form.n, alpha), " ")
	if page.pageObj != nil {
		mask, ok := pdf.readSoftMasks[key]
		if !ok {
			mask = &readSoftMask{n: len(pdf.readSoftMasks) + 1, form: form, alpha: alpha}
			pdf.readSoftMasks[key] = mask
		}
		page.appendString(page.readResourceName(readResource{category: "/ExtGState", mask: mask}, "/SM", mask.n))
	} else {
		n, ok := pdf.softMasks[key]
		if !ok {
			pdf.newObj()
			pdf.appendString(key)
			pdf.appendString("\n")
			pdf.endObj()
			n = pdf.getObjNumber()
			pdf.softMasks[key] = n
		}
		page.appendString(page.resourceName("/ExtGState", "/SM", n, nil, n))
	}
	page.appendString(" gs\n")
}

// setTiling sets the color of the fill, or of the stroke, in the form being
// drawn to the tiling pattern.
func (page *Page) setTiling(tiling *pageForm, stroke bool) {
	resource := readResource{category: "/Pattern", number: tiling.n}
	if page.pageObj != nil {
		resource.form = tiling
	}
	page.appendPattern(page.readResourceName(resource, "/T", tiling.n), stroke)
}

// setPattern sets the color of the fill, or of the stroke, in the form being
// drawn to the shading of the entries, by the matrix to the coordinates of the
// page, its six numbers written. A pattern is in the coordinates of the form it
// is a resource of, those of the page transformed or not, where a pattern on
// the page would not move with the page.
func (page *Page) setPattern(shading, matrix string, stroke bool) {
	entries := "/Type /Pattern /PatternType 2 /Matrix [ " + matrix + " ] /Shading << " + shading + " >>"
	n, ok := page.pdf.patterns[entries]
	if !ok {
		n = len(page.pdf.patterns) + 1
		page.pdf.patterns[entries] = n
	}
	value := slices.Concat([]string{"<<"}, strings.Split(entries, " "), []string{">>"})
	name := page.resourceName("/Pattern", "/P", n, value, 0)
	page.appendPattern(name, stroke)
}

// appendPattern sets the color of the fill, or of the stroke, to the pattern of
// the name.
func (page *Page) appendPattern(name string, stroke bool) {
	if stroke {
		page.appendString("/Pattern CS\n" + name + " SCN\n")
		page.penColorWritten = false
	} else {
		page.appendString("/Pattern cs\n" + name + " scn\n")
		page.brushColorWritten = false
	}
}
