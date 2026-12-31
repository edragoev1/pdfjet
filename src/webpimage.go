// webpimage.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

// The WebP reader is written from RFC 9649, the WebP image format with its
// lossless bitstream, and from the text of RFC 6386, the VP8 data format of the
// lossy one. It computes in integers alone, so the ports give the same pixels.

import (
	"errors"
	"fmt"

	"github.com/edragoev1/pdfjet/v9/src/internal/compressor"
)

// webpImage is a WebP image: lossy, lossless, with alpha or without. Of an
// animation it is the first frame, where it is on the canvas. A color profile
// and the metadata are passed over.
type webpImage struct {
	w             int    // Image width in pixels
	h             int    // Image height in pixels
	deflated      []byte // The deflated red, green and blue of the pixels
	deflatedAlpha []byte // The deflated alpha of the pixels, or nil when all are opaque
}

// webpMaxPixels is the most pixels of an image, 8192 by 6144. The file of one
// can be of a few bytes, and its pixels are in memory whole, 4 or 5 bytes each,
// as each is made from others: these take less than 256 MB.
const webpMaxPixels = 3 << 24

const errWebPEnd = "Unexpected end of the WebP stream."

// webpHeaderLength is the most bytes the header of a WebP takes: the RIFF
// header, the header of the first chunk and the size of the image in it.
const webpHeaderLength = 30

// isWebP reports whether the bytes are the start of a WebP file.
func isWebP(buf []byte) bool {
	return len(buf) >= 12 && string(buf[:4]) == "RIFF" && string(buf[8:12]) == "WEBP"
}

// webpChunk is a chunk of the RIFF file: its four characters and its bytes.
type webpChunk struct {
	kind string
	data []byte
}

// webpUint24 returns the 24 bit little endian number at the offset.
func webpUint24(buf []byte, at int) int {
	return int(buf[at]) | int(buf[at+1])<<8 | int(buf[at+2])<<16
}

// webpUint32 returns the 32 bit little endian number at the offset.
func webpUint32(buf []byte, at int) int64 {
	return int64(webpUint24(buf, at)) | int64(buf[at+3])<<24
}

// webpNextChunk returns the chunk at the start of the bytes, and the bytes
// after it. A chunk of an odd length has a byte of padding after it, which some
// files leave out at their end.
func webpNextChunk(buf []byte) (webpChunk, []byte) {
	if len(buf) < 8 {
		panic(errWebPEnd)
	}
	length := webpUint32(buf, 4)
	if length > int64(len(buf)-8) {
		panic(errWebPEnd)
	}
	end := 8 + int(length)
	next := min(end+int(length&1), len(buf))
	return webpChunk{string(buf[:4]), buf[8:end]}, buf[next:]
}

// webpSize returns the size of the image in the first bytes of the file, at
// least webpHeaderLength of them unless the file is shorter: that of the canvas
// of an extended file, or that of the lossy or the lossless image. It panics
// for a size PDFjet does not read.
func webpSize(buf []byte) (width, height int) {
	if !isWebP(buf) || len(buf) < 20 {
		panic(errWebPEnd)
	}
	data := buf[20:]
	if length := webpUint32(buf, 16); length < int64(len(data)) {
		data = data[:length]
	}
	switch string(buf[12:16]) {
	case "VP8X":
		if len(data) < 10 {
			panic(errWebPEnd)
		}
		width, height = webpUint24(data, 4)+1, webpUint24(data, 7)+1
	case "VP8L":
		width, height = webpLosslessSize(data)
	case "VP8 ":
		width, height = webpLossySize(data)
	default:
		panic("The WebP file does not start with its image.")
	}
	webpCheckSize(width, height)
	return width, height
}

// webpCheckSize panics when the pixels are more than an image may have.
func webpCheckSize(width, height int) {
	if int64(width)*int64(height) > webpMaxPixels {
		panic(fmt.Sprintf("The WebP image is larger than %d pixels.", webpMaxPixels))
	}
}

// readWebPSize returns the size of the WebP whose first bytes these are, or why
// it is not read.
func readWebPSize(head []byte) (size *ImageSize, err error) {
	defer func() {
		if e := recover(); e != nil {
			size, err = nil, errors.New(fmt.Sprint(e))
		}
	}()
	width, height := webpSize(head)
	return newImageSize(width, height, 0.0, 0.0), nil
}

// newWebPImage reads the image from the bytes of a WebP file, and panics with
// the error of one it cannot read.
func newWebPImage(buf []byte) *webpImage {
	image := new(webpImage)
	image.w, image.h = webpSize(buf)
	// The length of the RIFF header ends the file, and what is after it is not
	// of the image. A length past the end is that of a file cut short, whose
	// chunks tell whether the image is whole.
	if end := webpUint32(buf, 4) + 8; end < int64(len(buf)) {
		buf = buf[:max(end, 12)]
	}
	image.deflate(image.decode(buf[12:]))
	return image
}

// webpFrame is the pixels of the image, or of the first frame of an animation
// and where it is on its canvas.
type webpFrame struct {
	x, y          int
	width, height int
	pixels        []uint32   // Of a lossless one, each its alpha, red, green and blue
	planes        *webpLossy // Of a lossy one
	alpha         []byte     // Of a lossy one, or nil
}

// row writes the colors and the alpha of a row.
func (frame *webpFrame) row(y int, rgb, alpha []byte) {
	if frame.planes != nil {
		frame.planes.colors(y, rgb)
		if frame.alpha != nil {
			copy(alpha, frame.alpha[y*frame.width:])
			return
		}
		for i := range alpha {
			alpha[i] = 255
		}
		return
	}
	for i, pixel := range frame.pixels[y*frame.width : (y+1)*frame.width] {
		rgb[3*i] = byte(pixel >> 16)
		rgb[3*i+1] = byte(pixel >> 8)
		rgb[3*i+2] = byte(pixel)
		alpha[i] = byte(pixel >> 24)
	}
}

// deflate deflates the colors and the alpha of the canvas a row at a time. The
// canvas is transparent where the frame is not.
func (image *webpImage) deflate(frame *webpFrame) {
	color, mask := compressor.NewImageWriter(), compressor.NewImageWriter()
	rgb, alpha := make([]byte, 3*image.w), make([]byte, image.w)
	right := frame.x + frame.width
	for y := 0; y < image.h; y++ {
		if y >= frame.y && y < frame.y+frame.height {
			frame.row(y-frame.y, rgb[3*frame.x:3*right], alpha[frame.x:right])
		} else {
			clear(rgb)
			clear(alpha)
		}
		color.Write(rgb)
		mask.Write(alpha)
	}
	image.deflated = color.Bytes()
	if mask.AllAre(255) {
		mask.Discard()
	} else {
		image.deflatedAlpha = mask.Bytes()
	}
}

// decode returns the pixels of the image, or of the first frame of an animation.
func (image *webpImage) decode(buf []byte) *webpFrame {
	chunk, rest := webpNextChunk(buf)
	if chunk.kind != "VP8X" {
		return webpDecodeFrame(buf, image.w, image.h)
	}
	if chunk.data[0]&0x02 == 0 { // Not an animation
		return webpDecodeFrame(rest, image.w, image.h)
	}
	for {
		if len(rest) == 0 {
			panic("The WebP animation has no frame.")
		}
		chunk, rest = webpNextChunk(rest)
		if chunk.kind == "ANMF" {
			return image.decodeFirstFrame(chunk.data)
		}
	}
}

// decodeFirstFrame returns the first frame of the animation.
func (image *webpImage) decodeFirstFrame(data []byte) *webpFrame {
	if len(data) < 16 {
		panic(errWebPEnd)
	}
	x, y := 2*webpUint24(data, 0), 2*webpUint24(data, 3)
	w, h := webpUint24(data, 6)+1, webpUint24(data, 9)+1
	if x+w > image.w || y+h > image.h {
		panic("The frame of the WebP animation is not in its canvas.")
	}
	frame := webpDecodeFrame(data[16:], w, h)
	frame.x, frame.y = x, y
	return frame
}

// webpDecodeFrame returns the pixels of the lossy or the lossless image of the
// chunks, of the size given, with the alpha of the ALPH chunk before a lossy one.
func webpDecodeFrame(buf []byte, width, height int) *webpFrame {
	frame := &webpFrame{width: width, height: height}
	var alphaData []byte
	hasAlpha := false
	for {
		if len(buf) == 0 {
			panic("The WebP file has no image.")
		}
		var chunk webpChunk
		chunk, buf = webpNextChunk(buf)
		switch chunk.kind {
		case "ALPH":
			if !hasAlpha {
				hasAlpha, alphaData = true, chunk.data
			}
		case "VP8L":
			w, h := webpLosslessSize(chunk.data)
			if w != width || h != height {
				panic("The WebP image is not of the size of its header.")
			}
			frame.pixels = webpDecodeLossless(chunk.data[5:], w, h)
			return frame
		case "VP8 ":
			w, h := webpLossySize(chunk.data)
			if w != width || h != height {
				panic("The WebP image is not of the size of its header.")
			}
			// The alpha first, which takes the more memory while it is decoded
			if hasAlpha {
				frame.alpha = webpDecodeAlpha(alphaData, w, h)
			}
			frame.planes = webpDecodeLossy(chunk.data, w, h)
			return frame
		}
	}
}

// webpDecodeAlpha returns the alpha of a lossy image from its ALPH chunk: as it
// is or as the green of a lossless image, each less a prediction of it from the
// pixels before it.
func webpDecodeAlpha(data []byte, width, height int) []byte {
	if len(data) < 1 {
		panic(errWebPEnd)
	}
	alpha := make([]byte, width*height)
	switch data[0] & 3 {
	case 0:
		if len(data)-1 < len(alpha) {
			panic(errWebPEnd)
		}
		copy(alpha, data[1:])
	case 1:
		for i, pixel := range webpDecodeLossless(data[1:], width, height) {
			alpha[i] = byte(pixel >> 8)
		}
	default:
		panic("Unknown compression of the alpha of the WebP image.")
	}
	filter := data[0] >> 2 & 3
	if filter == 0 {
		return alpha
	}
	for x := 1; x < width; x++ { // The top row, from the left
		alpha[x] += alpha[x-1]
	}
	for y := 1; y < height; y++ {
		at := y * width
		alpha[at] += alpha[at-width] // The left column, from above
		switch filter {
		case 1:
			for i := at + 1; i < at+width; i++ {
				alpha[i] += alpha[i-1]
			}
		case 2:
			for i := at + 1; i < at+width; i++ {
				alpha[i] += alpha[i-width]
			}
		case 3:
			for i := at + 1; i < at+width; i++ {
				alpha[i] += webpClamp(int(alpha[i-1]) + int(alpha[i-width]) - int(alpha[i-width-1]))
			}
		}
	}
	return alpha
}

// webpClamp returns the value, or 0 when it is less and 255 when it is more.
func webpClamp(value int) byte {
	if value < 0 {
		return 0
	}
	if value > 255 {
		return 255
	}
	return byte(value)
}
