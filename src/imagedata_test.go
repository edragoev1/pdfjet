// imagedata_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bytes"
	"os"
	"testing"

	"github.com/edragoev1/pdfjet/v9/src/encryption"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// An image read once as ImageData and written into many PDFs: each PDF is the
// one the bytes of the file make, and the data does not change.

var testImageDataFiles = []string{
	"resources/images/rgba-8bit-chunks.png", "resources/images/qrcode.png", "resources/images/cmyk.jpg",
	"resources/images/palette.bmp", "resources/images/up-arrow.png",
}

// testImageDataPDF is the PDF of a page with the image of make, with the date
// and the ID of every PDF made here.
func testImageDataPDF(t *testing.T, make func(pdf *PDF) *Image, encrypted bool) []byte {
	t.Helper()
	doc := testNewDoc()
	doc.pdf.createDate = "2026-12-12T17:00:00Z"
	doc.pdf.uuid = "00000000000000000000000000000000"
	if encrypted {
		enc, err := NewEncryption(doc.pdf, encryption.NewPasswords(), encryption.NewPermissions())
		if err != nil {
			t.Fatal(err)
		}
		doc.pdf.SetEncryption(enc)
	}
	page := NewPage(doc.pdf, letter.Portrait())
	image := make(doc.pdf)
	image.SetLocation(50, 50)
	image.DrawOn(page)
	return bytes.Clone(doc.complete())
}

func testImageDataRead(t *testing.T, file string) []byte {
	t.Helper()
	buf, err := os.ReadFile(testRepoPath(t, file))
	if err != nil {
		t.Fatal(err)
	}
	return buf
}

func TestImageDataAPDFOfImageDataIsThePDFOfTheBytes(t *testing.T) {
	for _, file := range testImageDataFiles {
		buf := testImageDataRead(t, file)
		data, err := NewImageDataFromBytes(buf)
		if err != nil {
			t.Fatal(file, err)
		}
		fromFile, err := NewImageDataFromFile(testRepoPath(t, file))
		if err != nil {
			t.Fatal(file, err)
		}
		fromBytes := testImageDataPDF(t, func(pdf *PDF) *Image { return NewImageFromBytes(pdf, buf) }, false)
		if !bytes.Equal(fromBytes, testImageDataPDF(t, func(pdf *PDF) *Image { return NewImageFromData(pdf, data) },
			false)) {
			t.Errorf("%s: the PDF of the data is not the PDF of the bytes", file)
		}
		if !bytes.Equal(fromBytes, testImageDataPDF(t, func(pdf *PDF) *Image {
			return NewImageFromData(pdf, fromFile)
		}, false)) {
			t.Errorf("%s: the PDF of the file's data is not the PDF of the bytes", file)
		}
	}
}

func TestImageDataOneImageDataMakesManyPDFsAnEncryptedOneAmongThem(t *testing.T) {
	for _, file := range testImageDataFiles {
		buf := testImageDataRead(t, file)
		data, err := NewImageData(bytes.NewReader(buf))
		if err != nil {
			t.Fatal(file, err)
		}
		fromData := func(pdf *PDF) *Image { return NewImageFromData(pdf, data) }
		first := testImageDataPDF(t, fromData, false)
		encrypted := testImageDataPDF(t, fromData, true)
		if bytes.Equal(first, encrypted) {
			t.Errorf("%s: the encrypted PDF is the plain one", file)
		}
		// The encrypted PDF encrypted its own copy: the data is as it was
		if !bytes.Equal(first, testImageDataPDF(t, fromData, false)) {
			t.Errorf("%s: the data changed", file)
		}
		fromBytes := testImageDataPDF(t, func(pdf *PDF) *Image { return NewImageFromBytes(pdf, buf) }, true)
		if len(fromBytes) != len(encrypted) {
			t.Errorf("%s: %d bytes encrypted, %d from the bytes", file, len(encrypted), len(fromBytes))
		}
	}
}

func TestImageDataTheBytesOfAJPEGCanChangeAfterItIsRead(t *testing.T) {
	buf := testImageDataRead(t, "resources/images/cmyk.jpg")
	before := testImageDataPDF(t, func(pdf *PDF) *Image { return NewImageFromBytes(pdf, bytes.Clone(buf)) }, false)
	data, err := NewImageDataFromBytes(buf)
	if err != nil {
		t.Fatal(err)
	}
	clear(buf[100:])
	if !bytes.Equal(before, testImageDataPDF(t, func(pdf *PDF) *Image { return NewImageFromData(pdf, data) }, false)) {
		t.Error("the data changed with the bytes")
	}
}

func TestImageDataTheSizeIsThePixelsOfTheFileAndABadFileIsAnError(t *testing.T) {
	data, err := NewImageDataFromFile(testRepoPath(t, "resources/images/qrcode.png"))
	if err != nil {
		t.Fatal(err)
	}
	png := newPNGImage(bytes.NewReader(testImageDataRead(t, "resources/images/qrcode.png")))
	if data.GetPixelWidth() != png.w || data.GetPixelHeight() != png.h {
		t.Errorf("%d by %d, not %d by %d", data.GetPixelWidth(), data.GetPixelHeight(), png.w, png.h)
	}
	if _, err := NewImageDataFromBytes([]byte("not an image")); err == nil {
		t.Error("bytes that are not an image were read")
	}
	if _, err := NewImageDataFromFile("no such file.png"); err == nil {
		t.Error("a file that is not there was read")
	}
}
