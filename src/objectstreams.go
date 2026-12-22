// objectstreams.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

// The structure elements of a compressed document, packed in object streams
// (ISO 32000-1, 7.5.7), and the cross-reference table then a stream too
// (7.5.8): a tagged table of 3,000 cells wrote as many objects of its own,
// uncompressed, with a line of the table each, 340 KB of a 407 KB document
// (22 December 2026). Uncompressed (SetCompression(false)), and in PDF/A-1,
// which is PDF 1.4 and has no object streams, the document is written as
// before.

import (
	"bufio"
	"bytes"
	"encoding/binary"
	"strconv"

	"github.com/edragoev1/pdfjet/v9/src/internal/compressor"
)

// packedPerStream is the most objects an object stream holds: as many as
// other writers put in one, so that a reader decompresses little to find one
// object.
const packedPerStream = 200

// objectPack is the object stream being filled: the objects written so far,
// each its number and where it starts, and, while one is written, the
// writer, the count and the encryption of the document, which it stands in
// for.
type objectPack struct {
	buf        bytes.Buffer
	writer     *bufio.Writer
	objects    [][2]int
	size       int64
	inObject   bool
	saved      *bufio.Writer
	savedCount int64
	encryption *Encryption
}

// packedPlace is where an object packed is: the number of its object stream
// and its index there.
type packedPlace struct {
	stream int
	index  int
}

// packsObjects reports whether the structure elements are packed in object
// streams: in a compressed document that is not of PDF/A-1.
func (pdf *PDF) packsObjects() bool {
	return pdf.contentStreamsCompression && !pdf.isPDFA1() && !pdf.objectStreamsOff
}

// beginPackedObj begins an object with no stream, under the number it was
// given, in the object stream being filled, or as any other object when the
// document packs none; endPackedObj ends it. What is written until then
// goes into the object stream, its strings not encrypted on their own: the
// object stream is (7.6.1).
func (pdf *PDF) beginPackedObj(number int) {
	if !pdf.packsObjects() {
		pdf.setObjOffset(number, pdf.byteCount)
		pdf.appendInteger(number)
		pdf.appendString(" 0 obj\n")
		return
	}
	p := &pdf.pack
	if p.writer == nil {
		p.writer = bufio.NewWriter(&p.buf)
	}
	for len(pdf.objOffsets) < number {
		pdf.objOffsets = append(pdf.objOffsets, 0)
	}
	p.saved, p.savedCount, p.encryption = pdf.writer, pdf.byteCount, pdf.encryption
	pdf.writer, pdf.byteCount, pdf.encryption = p.writer, p.size, nil
	p.objects = append(p.objects, [2]int{number, int(p.size)})
	p.inObject = true
}

// endPackedObj ends an object begun with beginPackedObj, and writes the
// object stream when it is full.
func (pdf *PDF) endPackedObj() {
	p := &pdf.pack
	if !p.inObject {
		pdf.endObj()
		return
	}
	pdf.appendString("\n")
	p.size = pdf.byteCount
	pdf.writer, pdf.byteCount, pdf.encryption = p.saved, p.savedCount, p.encryption
	p.saved, p.encryption = nil, nil
	p.inObject = false
	if len(p.objects) >= packedPerStream {
		pdf.writeObjectStream()
	}
}

// writeObjectStream writes the object stream being filled: the numbers of
// its objects and where each starts, then the objects, compressed, and
// encrypted when the document is.
func (pdf *PDF) writeObjectStream() {
	p := &pdf.pack
	if len(p.objects) == 0 {
		return
	}
	if err := p.writer.Flush(); err != nil && pdf.err == nil {
		pdf.err = err
	}
	header := make([]byte, 0, 12*len(p.objects))
	for _, o := range p.objects {
		header = strconv.AppendInt(header, int64(o[0]), 10)
		header = append(header, ' ')
		header = strconv.AppendInt(header, int64(o[1]), 10)
		header = append(header, ' ')
	}
	all := make([]byte, 0, len(header)+p.buf.Len())
	all = append(all, header...)
	all = append(all, p.buf.Bytes()...)
	data := compressor.Deflate(all)
	if pdf.encryption != nil {
		data = pdf.encryption.encrypt(data)
	}
	pdf.newObj()
	stream := pdf.getObjNumber()
	for len(pdf.packed) < len(pdf.objOffsets) {
		pdf.packed = append(pdf.packed, packedPlace{})
	}
	for i, o := range p.objects {
		pdf.packed[o[0]-1] = packedPlace{stream, i}
	}
	pdf.appendString("<<\n/Type /ObjStm\n/N ")
	pdf.appendInteger(len(p.objects))
	pdf.appendString("\n/First ")
	pdf.appendInteger(len(header))
	pdf.appendString("\n/Filter /FlateDecode\n")
	pdf.appendStreamBody(data)
	p.buf.Reset()
	p.objects = p.objects[:0]
	p.size = 0
}

// hasPackedObjects reports whether an object is in an object stream: then
// the cross-reference table is a stream.
func (pdf *PDF) hasPackedObjects() bool {
	for _, place := range pdf.packed {
		if place.stream > 0 {
			return true
		}
	}
	return false
}

// addXRefStream writes the cross-reference stream, last: of each object
// where it starts, or its object stream and its index there, in as few
// bytes as the largest of them needs, each row after a byte of PNG's Up
// predictor; the trailer's entries in its dictionary. It is not encrypted
// (7.6.1).
func (pdf *PDF) addXRefStream(infoObjNumber, rootObjNumber int) {
	pdf.newObj()
	number := pdf.getObjNumber()
	start := pdf.objOffsets[number-1]
	largest := int64(0)
	for _, offset := range pdf.objOffsets {
		largest = max(largest, offset)
	}
	for _, place := range pdf.packed {
		largest = max(largest, int64(place.stream))
	}
	width := 1
	for largest >= int64(1)<<(8*width) {
		width++
	}
	columns := width + 3
	rows := make([]byte, 0, (len(pdf.objOffsets)+1)*(columns+1))
	above := make([]byte, columns)
	row := make([]byte, columns)
	var field [8]byte
	add := func(kind byte, value int64, last int) {
		row[0] = kind
		binary.BigEndian.PutUint64(field[:], uint64(value))
		copy(row[1:1+width], field[8-width:])
		row[1+width] = byte(last >> 8)
		row[2+width] = byte(last)
		rows = append(rows, 2)
		for i := range columns {
			rows = append(rows, row[i]-above[i])
		}
		copy(above, row)
	}
	add(0, 0, 65535)
	for i, offset := range pdf.objOffsets {
		switch {
		case i < len(pdf.packed) && pdf.packed[i].stream > 0:
			add(2, int64(pdf.packed[i].stream), pdf.packed[i].index)
		case offset == 0: // A number that no object was written for.
			add(0, 0, 65535)
		default:
			add(1, offset, 0)
		}
	}
	data := compressor.Deflate(rows)
	pdf.appendString("<<\n/Type /XRef\n/Size ")
	pdf.appendInteger(number + 1)
	pdf.appendString("\n/W [1 ")
	pdf.appendInteger(width)
	pdf.appendString(" 2]\n/ID[<")
	pdf.appendString(pdf.uuid)
	pdf.appendString("><")
	pdf.appendString(pdf.uuid)
	pdf.appendString(">]\n")
	if pdf.encryption != nil {
		pdf.appendString("/Encrypt ")
		pdf.appendInteger(pdf.encryption.getObjNumber())
		pdf.appendString(" 0 R\n")
	}
	pdf.appendString("/Info ")
	pdf.appendInteger(infoObjNumber)
	pdf.appendString(" 0 R\n/Root ")
	pdf.appendInteger(rootObjNumber)
	pdf.appendString(" 0 R\n/Filter /FlateDecode\n/DecodeParms <</Columns ")
	pdf.appendInteger(columns)
	pdf.appendString(" /Predictor 12>>\n")
	pdf.appendStreamBody(data)
	pdf.appendString("startxref\n")
	pdf.appendString(strconv.FormatInt(start, 10))
	pdf.appendString("\n%%EOF\n")
}
