// imagedata.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bytes"
	"io"
	"os"
	"slices"

	"github.com/edragoev1/pdfjet/v9/src/content"
	"github.com/edragoev1/pdfjet/v9/src/internal/device"
	"github.com/edragoev1/pdfjet/v9/src/internal/imagetype"
)

// ImageData is a PNG, JPEG, BMP or WebP file read once, for the images of many
// PDFs: its pixels decoded and compressed as a PDF holds them, its alpha, and
// its size. An Image made of it with NewImageFromData writes it into its PDF
// without reading the file again, so a batch of documents with the same logo
// reads the logo once.
//
// It does not change once made, so goroutines that make PDFs at the same time
// can share it.
type ImageData struct {
	imageType imagetype.ImageType
	// The pixels of the image across and down
	pixelWidth  int
	pixelHeight int
	// The size the file asks for the image to be drawn at, or 0 by 0
	physicalWidth  float32
	physicalHeight float32
	// The Exif orientation of a JPEG, 2 to 8, or 0
	orientation int
	// The stream of the image object: a JPEG's bytes, or the pixels compressed
	data []byte
	// The alpha of a PNG, a BMP or a WebP, compressed, or nil
	alpha            []byte
	colorSpace       string
	bitsPerComponent int
	// The /Mask of the transparent color of a grayscale or truecolor PNG, or
	// nil
	colorKeyMask []int
	// The colors of a pixel of a PNG whose stream is its IDAT data, for the
	// /DecodeParms that undo the PNG filters of its rows, or 0
	decodeColors int
	// The colors of the /Indexed color space of a palette PNG, or nil
	palette []byte
	// True for a CMYK JPEG that Adobe software wrote, with its inks inverted
	invertedInks bool
	interpolated bool // The picture of an SVG, which is smooth however large it is drawn
	// The samples, compressed, of the function that gives an RGB JPEG of an SVG
	// other colors, svgRecolorGrid of each of its three, or nil
	recolor []byte
}

// NewImageDataFromBytes reads the image from the bytes of a PNG, JPEG, BMP or WebP
// file, or returns the error of bytes that are not one of them or are cut
// short. The bytes are not kept: they can be changed after it.
func NewImageDataFromBytes(buf []byte) (data *ImageData, err error) {
	defer func() {
		if r := recover(); r != nil {
			data, err = nil, panicError(r)
		}
	}()
	return readImageData(buf, true), nil
}

// NewImageData reads the image from a reader of a PNG, JPEG, BMP or WebP file, or
// returns the error of a file that is not one of them or cannot be read.
func NewImageData(reader io.Reader) (data *ImageData, err error) {
	defer func() {
		if r := recover(); r != nil {
			data, err = nil, panicError(r)
		}
	}()
	return readImageData(content.GetFromStream(reader), false), nil
}

// NewImageDataFromFile reads the image from the PNG, JPEG, BMP or WebP file at the
// path, or returns the error of a file that is not one of them or cannot be
// read.
func NewImageDataFromFile(filePath string) (*ImageData, error) {
	buf, err := os.ReadFile(filePath)
	if err != nil {
		return nil, err
	}
	return NewImageData(bytes.NewReader(buf))
}

// GetPixelWidth returns the width of the image in pixels.
func (d *ImageData) GetPixelWidth() int {
	return d.pixelWidth
}

// GetPixelHeight returns the height of the image in pixels.
func (d *ImageData) GetPixelHeight() int {
	return d.pixelHeight
}

// readImageData reads the PNG, JPEG, BMP or WebP file of the bytes, and panics with
// the error of one it cannot read. copy: whether a JPEG's bytes, which are
// its stream, are copied, as bytes the caller keeps can change; bytes read
// here, or written into a PDF at once, are taken as they are.
func readImageData(buf []byte, copy bool) *ImageData {
	d := &ImageData{imageType: imageTypeOf(buf), colorSpace: device.RGB, bitsPerComponent: 8}
	switch d.imageType {
	case imagetype.JPG:
		jpg, err := newJPGImageFromBytes(buf)
		if err != nil {
			panic(err)
		}
		d.data = jpg.getData()
		if copy {
			d.data = slices.Clone(d.data)
		}
		d.pixelWidth, d.pixelHeight = int(jpg.width), int(jpg.height)
		// readJPGImage refuses a JPEG of other than 1, 3 or 4 color components.
		if jpg.getColorComponents() == 1 {
			d.colorSpace = device.Gray
		} else if jpg.getColorComponents() == 4 {
			d.colorSpace = device.CMYK
			d.invertedInks = jpg.isAdobe()
		}
		d.physicalWidth, d.physicalHeight = jpg.GetPhysicalWidth(), jpg.GetPhysicalHeight()
		d.orientation = int(jpg.orientation)
	case imagetype.PNG:
		png := newPNGImage(bytes.NewReader(buf))
		d.data = png.stream
		d.pixelWidth, d.pixelHeight = png.w, png.h
		d.colorKeyMask = png.GetColorKeyMask()
		d.decodeColors = png.decodeColors
		d.palette = png.palette
		d.alpha = png.GetAlpha()
		d.colorSpace, d.bitsPerComponent = png.colorSpace()
		d.physicalWidth, d.physicalHeight = png.physicalWidth, png.physicalHeight
	case imagetype.BMP:
		bmp := newBMPImage(bytes.NewReader(buf))
		d.data = bmp.getData()
		d.pixelWidth, d.pixelHeight = bmp.w, bmp.h
		d.alpha = bmp.getAlpha()
		d.physicalWidth, d.physicalHeight = bmp.physicalWidth, bmp.physicalHeight
	case imagetype.WEBP:
		webp := newWebPImage(buf)
		d.data = webp.deflated
		d.pixelWidth, d.pixelHeight = webp.w, webp.h
		d.alpha = webp.deflatedAlpha
	}
	return d
}
