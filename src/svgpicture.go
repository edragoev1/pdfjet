// svgpicture.go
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
	"encoding/binary"
	"fmt"
	"strings"

	"github.com/edragoev1/pdfjet/v9/src/color"
	"github.com/edragoev1/pdfjet/v9/src/internal/imagetype"
	"github.com/edragoev1/pdfjet/v9/src/xmlparser"
)

// svgPicture is the picture of an image element: a PNG, JPEG, BMP or WebP file in the
// SVG itself, and the matrix from the unit square, its corner the upper left
// one, to where it is in the image.
type svgPicture struct {
	data   *ImageData
	matrix [6]float64
}

// maxSVGPixels is the most pixels of the PNG, BMP and WebP pictures of an SVG file,
// each counted once: a few kilobytes of a PNG can hold millions of one color.
// A JPEG is not decoded.
const maxSVGPixels = 50000000

// svgPictureKey is the href of a picture, and whether it is smooth when it is
// larger than its pixels, as it is unless its image-rendering says otherwise.
type svgPictureKey struct {
	href   string
	smooth bool
}

// readPicture returns the picture of the href of an image element, read once
// however many elements have it, or nil for one that is not drawn: a file or an
// address outside the SVG, which PDFjet does not open, or data that is not a
// PNG, JPEG, BMP or WebP file it can read.
func (r *svgReader) readPicture(href string, smooth bool) (*ImageData, error) {
	key := svgPictureKey{href, smooth}
	if data, ok := r.pictures[key]; ok {
		return data, nil
	}
	var data *ImageData
	if buf := svgDataOf(href); buf != nil {
		pixels, ok := svgPixelsOf(buf)
		if !ok {
			buf = nil
		} else if r.pixels += pixels; r.pixels > maxSVGPixels {
			return nil, fmt.Errorf("The pictures of the SVG have more than %d pixels.", maxSVGPixels)
		}
		if buf != nil {
			data, _ = NewImageDataFromBytes(buf) // One that cannot be read is left out
		}
	}
	if data != nil {
		data.interpolated = smooth
	}
	r.pictures[key] = data
	return data, nil
}

// svgPixelsOf returns the pixels a PNG, a BMP or a WebP says it has, 0 for a JPEG, or
// false for another file.
func svgPixelsOf(buf []byte) (int64, bool) {
	if len(buf) < 26 {
		return 0, false
	}
	if buf[0] == 0x89 && buf[1] == 'P' && buf[2] == 'N' && buf[3] == 'G' {
		return svgPixels(int64(binary.BigEndian.Uint32(buf[16:])), int64(binary.BigEndian.Uint32(buf[20:]))), true
	}
	if buf[0] == 'B' && buf[1] == 'M' {
		if binary.LittleEndian.Uint32(buf[14:]) == 12 {
			return 0, false // The older header, with its size elsewhere, is not read
		}
		width := int64(int32(binary.LittleEndian.Uint32(buf[18:])))
		height := int64(int32(binary.LittleEndian.Uint32(buf[22:]))) // Below 0 from the top down
		return svgPixels(max(width, -width), max(height, -height)), true
	}
	if isWebP(buf) {
		size, err := readWebPSize(buf)
		if err != nil {
			return 0, false
		}
		return svgPixels(int64(size.pixelWidth), int64(size.pixelHeight)), true
	}
	return 0, buf[0] == 0xFF && buf[1] == 0xD8
}

// svgPixels returns the product, or one past the most when it is more.
func svgPixels(width, height int64) int64 {
	if width > maxSVGPixels || height > maxSVGPixels {
		return maxSVGPixels + 1
	}
	return min(width*height, maxSVGPixels+1)
}

// svgDataOf returns the bytes of a data URL in base64, or nil for another URL.
// White space in it is passed over, and so is what is missing at its end.
func svgDataOf(href string) []byte {
	if len(href) < 5 || !strings.EqualFold(href[:5], "data:") {
		return nil
	}
	comma := strings.IndexByte(href, ',')
	if comma < 0 {
		return nil
	}
	kind := href[:comma]
	if strings.ToLower(strings.TrimSpace(kind[strings.LastIndexByte(kind, ';')+1:])) != "base64" {
		return nil
	}
	buf := make([]byte, 0, (len(href)-comma)/4*3+3)
	bits, count := 0, 0
	for i := comma + 1; i < len(href); i++ {
		ch := href[i]
		if ch == '%' && i+2 < len(href) { // %2B is a +
			high, low := svgHexDigit(href[i+1]), svgHexDigit(href[i+2])
			if high < 0 || low < 0 {
				return nil
			}
			ch = byte(high<<4 | low)
			i += 2
		}
		value := 0
		switch {
		case ch >= 'A' && ch <= 'Z':
			value = int(ch - 'A')
		case ch >= 'a' && ch <= 'z':
			value = int(ch-'a') + 26
		case ch >= '0' && ch <= '9':
			value = int(ch-'0') + 52
		case ch == '+':
			value = 62
		case ch == '/':
			value = 63
		case ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r' || ch == '\f':
			continue
		case ch == '=':
			return buf
		default:
			return nil
		}
		bits = (bits<<6 | value) & 0xFFFF
		count += 6
		if count >= 8 {
			count -= 8
			buf = append(buf, byte(bits>>count))
		}
	}
	return buf
}

// svgHexDigit returns the value of a hexadecimal digit, or -1.
func svgHexDigit(ch byte) int {
	switch {
	case ch >= '0' && ch <= '9':
		return int(ch - '0')
	case ch >= 'A' && ch <= 'F':
		return int(ch-'A') + 10
	case ch >= 'a' && ch <= 'f':
		return int(ch-'a') + 10
	}
	return -1
}

// addPicture adds the picture of an image element: in its x, y, width and
// height, one of which is in proportion to the other when it is not given, or
// its pixels when neither is, as its preserveAspectRatio fits it there. A JPEG
// is turned as its Exif orientation says.
func (r *svgReader) addPicture(state *svgState, attributes map[string]string, node *xmlparser.XMLNode) error {
	m := state.matrix
	if state.hidden || state.invisible || float64(m[0]*m[3])-float64(m[1]*m[2]) == 0.0 {
		return nil
	}
	file, known := r.files[node] // By the element: an href can be megabytes
	if !known {
		if href := svgHrefValue(node); svgIsSVG(href) {
			file = r.fileOf(node, href)
		}
		r.files[node] = file
	}
	if file != nil {
		return r.addEmbedded(state, attributes, file)
	}
	data, read := r.pictureOf[node]
	if !read {
		var err error
		if data, err = r.readPicture(svgHrefValue(node), !state.pixelated); err != nil {
			return err
		}
		r.pictureOf[node] = data
	}
	if data == nil {
		return nil
	}
	across, down := float64(data.pixelWidth), float64(data.pixelHeight)
	if data.orientation >= 5 {
		across, down = down, across
	}
	x := state.viewportLength(attributes["x"], state.viewport[0], 0.0)
	y := state.viewportLength(attributes["y"], state.viewport[1], 0.0)
	w, h, ok := svgPictureSize(state, attributes, &[2]float64{across, down})
	if !ok {
		return nil
	}
	sx, sy, tx, ty := svgFit([]float64{0, 0, across, down}, w, h, attributes["preserveAspectRatio"])
	across = float64(across * sx)
	down = float64(down * sy)
	drawn := *state
	// Sliced, by more than rounding, and cut off whatever its overflow, as in a browser
	if across > float64(w*1.000001) || down > float64(h*1.000001) {
		if err := r.clipToViewport(&drawn, x, y, w, h); err != nil {
			return err
		}
	}
	b := new(svgBuilder)
	b.moveTo(x+tx, y+ty)
	b.lineTo(x+tx+across, y+ty)
	b.lineTo(x+tx+across, y+ty+down)
	b.lineTo(x+tx, y+ty+down)
	b.closePath()
	if err := r.countOperations(len(b.operations) + svgClipOperations(drawn.clips)); err != nil {
		return err
	}
	svgTransformAll(m, b.operations)
	path := new(svgPath)
	path.operations = b.operations // Its bounding box
	path.fill = color.Transparent
	path.stroke = color.Transparent
	path.fillAlpha = state.opacity
	path.clips = drawn.clips
	path.choices = state.choices
	path.picture = &svgPicture{data, svgMultiply(m, [6]float64{across, 0, 0, down, x + tx, y + ty})}
	r.image.paths = append(r.image.paths, path)
	return nil
}

// svgIsSVG reports whether the href is an SVG file in a data URL.
func svgIsSVG(href string) bool {
	const kind = "data:image/svg+xml"
	return len(href) > len(kind) && strings.ToLower(href[:len(kind)]) == kind
}

// embeddedOf returns the reader of the SVG file in the href, read once, or nil for
// one that cannot be.
func (r *svgReader) embeddedOf(href string) *svgReader {
	if reader, read := r.embedded[href]; read {
		return reader
	}
	r.embedded[href] = nil
	buf := svgDataOf(href)
	if comma := strings.IndexByte(href, ','); buf == nil && comma >= 0 {
		buf = svgUnescaped(href[comma+1:])
	}
	document, err := xmlparser.ParseReaderSkippingDoctype(bytes.NewReader(buf))
	if err != nil || document.LocalName() != "svg" {
		return nil
	}
	reader, err := newSVGReader(document, r.image)
	if err != nil {
		return nil
	}
	reader.root = false
	r.embedded[href] = reader
	return reader
}

// svgFile is an SVG file in an image element.
type svgFile struct {
	reader  *svgReader // Or nil for one that cannot be read
	natural [2]float64 // Its size, or that of its viewBox
	sized   bool       // It has a size of its own
}

// fileOf returns the SVG file of an element, by its href, read once.
func (r *svgReader) fileOf(node *xmlparser.XMLNode, href string) *svgFile {
	file := r.files[node]
	if file == nil {
		file = &svgFile{reader: r.embeddedOf(href)}
		file.measure()
		r.files[node] = file
	}
	return file
}

// measure reads the size of the file, once however often it is drawn.
func (file *svgFile) measure() {
	if file.reader == nil {
		return
	}
	given, order := svgAttributes(file.reader.document)
	state, err := elementState(newSVGState(), file.reader.colorMap, file.reader.rules, file.reader.document, given, order)
	if err != nil {
		return // Drawing it says so
	}
	file.sized = svgGivenLength(given["width"]) != "" || svgGivenLength(given["height"]) != ""
	natural := [2]float64{state.viewportLength(given["width"], 0.0, 0.0), state.viewportLength(given["height"], 0.0, 0.0)}
	if box, err := parseSVGNumbers(given["viewBox"]); err == nil && len(box) == 4 && box[2] > 0.0 && box[3] > 0.0 {
		switch {
		case !(natural[0] > 0.0) && !(natural[1] > 0.0):
			natural = [2]float64{box[2], box[3]}
		case !(natural[0] > 0.0):
			natural[0] = float64(natural[1]*box[2]) / box[3]
		case !(natural[1] > 0.0):
			natural[1] = float64(natural[0]*box[3]) / box[2]
		}
	}
	file.natural = natural
}

// svgUnescaped returns the text with its %XX read.
func svgUnescaped(text string) []byte {
	buf := make([]byte, 0, len(text))
	for i := 0; i < len(text); i++ {
		if text[i] == '%' && i+2 < len(text) {
			if high, low := svgHexDigit(text[i+1]), svgHexDigit(text[i+2]); high >= 0 && low >= 0 {
				buf = append(buf, byte(high<<4|low))
				i += 2
				continue
			}
		}
		buf = append(buf, text[i])
	}
	return buf
}

// addEmbedded draws the SVG file of an image element, as large as it is, or its
// viewBox, fitted as a picture is. It inherits nothing, as a file of its own.
func (r *svgReader) addEmbedded(state *svgState, attributes map[string]string, file *svgFile) error {
	inner := file.reader
	if inner == nil || r.drawing[inner.document] {
		return nil
	}
	if err := r.countReused(); err != nil {
		return err
	}
	natural := file.natural
	x := state.viewportLength(attributes["x"], state.viewport[0], 0.0)
	y := state.viewportLength(attributes["y"], state.viewport[1], 0.0)
	w, h, ok := svgPictureSize(state, attributes, &natural)
	if !ok {
		return nil
	}
	if !file.sized && !strings.HasPrefix(strings.TrimSpace(attributes["preserveAspectRatio"]), "none") {
		natural = [2]float64{w, h} // It fits its viewBox to that itself
	}
	sx, sy, tx, ty := svgFit([]float64{0, 0, natural[0], natural[1]}, w, h, attributes["preserveAspectRatio"])
	drawn := *state
	if err := r.clipToViewport(&drawn, x, y, w, h); err != nil {
		return err
	}
	if err := r.addUnpainted(svgBox{x, y, x + w, y + h}.operations(svgIdentity), state.matrix); err != nil {
		return err
	}
	first := inner.stack[0]
	first.matrix = svgMultiply(state.matrix, [6]float64{sx, 0, 0, sy, x + tx, y + ty})
	first.viewport = natural
	first.clips, first.choices = drawn.clips, state.choices
	image := r.image
	before := len(image.paths)
	// What it draws counts for the limits of the file it is in
	inner.stack = []svgState{first}
	inner.tspans = len(r.stack) + r.tspans
	inner.counted, inner.attrText, inner.reused, inner.pixels = r.counted, r.attrText, r.reused, r.pixels
	inner.reusing[nil] = true
	inner.blended = false
	inner.embeddedRoot = true
	err := inner.draw(inner.document, false)
	inner.tspans = 0
	r.counted, r.attrText, r.reused, r.pixels = inner.counted, inner.attrText, inner.reused, inner.pixels
	if err != nil {
		return err
	}
	if inner.blended {
		image.isolate(before)
	}
	for _, path := range image.paths[before:] {
		path.outside = true // The bounding box of the element is that of its width and height
	}
	return nil
}

// svgPictureSize returns the width and the height of an image element: as given,
// one of them in proportion to the other when it is not, or those of the picture,
// or false for none. A picture of no size has that of the element.
func svgPictureSize(state *svgState, attributes map[string]string, natural *[2]float64) (w, h float64, ok bool) {
	width, height := svgGivenLength(attributes["width"]), svgGivenLength(attributes["height"])
	w = state.viewportLength(width, state.viewport[0], -1.0)
	h = state.viewportLength(height, state.viewport[1], -1.0)
	if !(natural[0] > 0.0 && natural[1] > 0.0) {
		*natural = [2]float64{300.0, 150.0}
		if w > 0.0 && h > 0.0 {
			*natural = [2]float64{w, h}
		}
	}
	if width == "" {
		w = natural[0]
		if height != "" {
			w = float64(h*natural[0]) / natural[1]
		}
	}
	if height == "" {
		h = float64(w*natural[1]) / natural[0]
	}
	return w, h, w > 0.0 && h > 0.0
}

// svgGivenLength returns the length, or "" for auto, as for none.
func svgGivenLength(value string) string {
	value = strings.TrimSpace(value)
	if value == "auto" {
		return ""
	}
	return value
}

// drawPicture draws the picture of an image element. A PDF/A-1 file cannot
// hold one with transparency, as it cannot an Image.
func (image *SVGImage) drawPicture(path *svgPath, page *Page) {
	m := path.picture.matrix
	matrix := []float32{
		float32(m[0]), float32(-m[1]), float32(-m[2]), float32(m[3]),
		float32(m[2] + m[4] + float64(image.x)),
		float32(float64(page.height) - float64(image.y) - m[3] - m[5]),
	}
	for _, v := range matrix {
		if !page.canHold(v) {
			return
		}
	}
	if path.fillAlpha == 0.0 || !image.isWritable(path, page) {
		return
	}
	name := page.pictureName(path.picture.data)
	if name == "" {
		return
	}
	page.SaveGraphicsState()
	image.clip(path.clips, page)
	if path.fillAlpha < 1.0 && !page.pdf.isPDFA1() {
		gs := NewGraphicsState()
		gs.SetAlphaNonStroking(path.fillAlpha)
		gs.SetAlphaStroking(path.fillAlpha)
		page.SetGraphicsState(gs)
	}
	page.appendString(string(appendMatrixOf(nil, matrix)))
	page.appendString(" cm\n")
	page.appendString(orientationMatrices[svgOrientation(path.picture.data)])
	page.appendString(name)
	page.appendString(" Do\n")
	page.RestoreGraphicsState()
}

// svgOrientation returns the Exif orientation of the picture, 2 to 8, or 0.
func svgOrientation(data *ImageData) int {
	if data.orientation < 2 || data.orientation > 8 {
		return 0
	}
	return data.orientation
}

// readPicture is a picture of an SVG image drawn on pages that were read, whose
// object Complete adds to the objects.
type readPicture struct {
	n      int // The number of its name
	data   *ImageData
	object *PDFobj // Once it is added to the objects
}

// pictureName returns the name of the picture on the page, or in the form being
// drawn, and adds it to the PDF the first time, or returns "" when the PDF
// cannot hold it.
func (page *Page) pictureName(data *ImageData) string {
	pdf := page.pdf
	if page.pageObj != nil {
		picture := pdf.readPictures[data]
		if picture == nil {
			pdf.readStamps++
			picture = &readPicture{n: pdf.readStamps, data: data}
			pdf.readPictures[data] = picture
		}
		return page.readResourceName(readResource{category: "/XObject", picture: picture}, "/Pic", picture.n)
	}
	image := pdf.pictures[data]
	if image == nil {
		image = NewImageFromData(pdf, data)
		pdf.pictures[data] = image
	}
	if image.objNumber == 0 {
		return ""
	}
	return page.resourceName("/XObject", "/Im", image.objNumber, nil, image.objNumber)
}

// addToObjects adds the picture to the objects of a PDF that was read, once for
// all the pages of the same objects, and returns a reference to it.
func (picture *readPicture) addToObjects(objects *[]*PDFobj) []string {
	if !inObjects(picture.object, *objects) {
		image := new(Image)
		image.use(picture.data, func(data, alpha []byte, imageType imagetype.ImageType, colorSpace string,
			bitsPerComponent int) {
			image.addImageToObjects(objects, data, alpha, imageType, colorSpace, bitsPerComponent)
		})
		picture.object = (*objects)[image.objNumber-1]
	}
	return []string{fmt.Sprint(picture.object.number), "0", "R"}
}
