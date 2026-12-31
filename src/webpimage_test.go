// webpimage_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bufio"
	"bytes"
	"encoding/base64"
	"encoding/binary"
	"fmt"
	"hash/crc32"
	"io"
	"os"
	"strings"
	"testing"

	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/internal/decompressor"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// The WebP files of tests/data/webp, which the tests of every port read, and
// expected.txt there: the name, the width and the height of each, and the
// CRC-32 of its colors and of its alpha, or - for an opaque one.

func testWebP(t testing.TB, name string) []byte {
	t.Helper()
	data, err := os.ReadFile("../tests/data/webp/" + name + ".webp")
	if err != nil {
		t.Fatal(err)
	}
	return data
}

// testWebPLine returns the line of expected.txt for the image, or the error.
func testWebPLine(t testing.TB, name string, data []byte) (line string) {
	defer func() {
		if r := recover(); r != nil {
			message, ok := r.(string)
			if !ok {
				t.Fatalf("%s: %v", name, r)
			}
			line = message
		}
	}()
	crc := func(deflated []byte) string {
		inflated, err := decompressor.Inflate(deflated)
		if err != nil {
			t.Fatal(err)
		}
		return fmt.Sprintf("%x", crc32.ChecksumIEEE(inflated))
	}
	webp := newWebPImage(data)
	alpha := "-"
	if webp.deflatedAlpha != nil {
		alpha = crc(webp.deflatedAlpha)
	}
	return fmt.Sprintf("%s.webp %d %d %s %s", name, webp.w, webp.h, crc(webp.deflated), alpha)
}

func TestWebPPixels(t *testing.T) {
	expected, err := os.ReadFile("../tests/data/webp/expected.txt")
	if err != nil {
		t.Fatal(err)
	}
	lines := strings.Split(strings.TrimSpace(string(expected)), "\n")
	if len(lines) != 28 {
		t.Errorf("%d files", len(lines))
	}
	for _, line := range lines {
		name, _, _ := strings.Cut(line, ".")
		data := testWebP(t, name)
		if got := testWebPLine(t, name, data); got != line {
			t.Errorf("%s, not %s", got, line)
		}
		if !testImageSizeAgrees(t, name, data) {
			t.Errorf("%s: not drawn", name)
		}
	}
}

// The small files, of which every start and every change of a byte is read
var testSmallWebPs = []string{"animation-lossless", "animation-lossy", "lossless-four", "lossless-ten",
	"lossless-two", "lossy-low", "lossy-sharp", "metadata"}

func TestWebPCutShortIsRefused(t *testing.T) {
	for _, name := range testSmallWebPs {
		data := testWebP(t, name)
		whole := testWebPLine(t, name, data)
		for length := range data {
			got := testWebPLine(t, name, data[:length])
			// Whole without what comes after the image; one cut between two chunks has no image
			if got != whole && got != errWebPEnd && !strings.HasSuffix(got, "has no image.") &&
				!strings.HasSuffix(got, "has no frame.") {
				t.Errorf("%d bytes of %s: %s", length, name, got)
			}
		}
		if got := testWebPLine(t, name, data[:len(data)/2]); got == whole {
			t.Errorf("half of %s is read", name)
		}
	}
}

func TestWebPDamagedIsReadOrRefused(t *testing.T) {
	for _, name := range testSmallWebPs {
		data := testWebP(t, name)
		for i := 12; i < len(data); i++ {
			for _, change := range []byte{0xFF, 0x10, 0x01} {
				damaged := bytes.Clone(data)
				damaged[i] ^= change
				// One made large is not decoded, as that of a few bytes can be of 50 million pixels
				size, err := ReadImageSize(bytes.NewReader(damaged))
				if err != nil || size.GetPixelWidth()*size.GetPixelHeight() < 1<<20 {
					testWebPLine(t, name, damaged)
				}
			}
		}
	}
}

// Files damaged at random, the same ones in every port, are read alike in them:
// the sum is of the lines of all of them.
func TestWebPDamagedAtRandomIsReadAsInTheOtherPorts(t *testing.T) {
	random := int64(1)
	next := func(n int) int {
		random = (random*1103515245 + 12345) & 0x7FFFFFFF
		return int(random>>8) % n
	}
	sum := uint32(0)
	for i := 0; i < 2000; i++ {
		name := testSmallWebPs[i%len(testSmallWebPs)]
		data := testWebP(t, name)
		for changes := 1 + next(6); changes > 0; changes-- {
			at := 12 + next(len(data)-12)
			if next(4) == 0 {
				data[at] = 255
			} else {
				data[at] = byte(next(256))
			}
		}
		if next(8) == 0 {
			data = data[:30+next(len(data)-30)]
		}
		line := "large"
		size, err := ReadImageSize(bytes.NewReader(data))
		if err != nil || size.GetPixelWidth()*size.GetPixelHeight() < 1<<20 {
			line = testWebPLine(t, name, data)
		}
		for _, ch := range []byte(line) {
			sum = sum*31 + uint32(ch)
		}
	}
	if sum != 451930813 {
		t.Errorf("the sum is %d", sum)
	}
}

// No writer makes data of a lossy image that starts with the byte 255.
func TestWebPLossyDataOf255IsRefused(t *testing.T) {
	data := testWebP(t, "lossy-low")
	// The coefficients come after the header of the frame, whose length is in
	// its first three bytes
	at := 30 + (int(data[20])>>5 | int(data[21])<<3 | int(data[22])<<11)
	data[at] = 255
	if got := testWebPLine(t, "", data); got != "Invalid data of the lossy WebP image." {
		t.Error(got)
	}
}

func TestWebPRefused(t *testing.T) {
	canvas := func(width, height uint32) []byte {
		data := testWebP(t, "metadata")
		binary.LittleEndian.PutUint32(data[24:], width-1|(height-1)<<24)
		binary.LittleEndian.PutUint16(data[28:], uint16((height-1)>>8))
		return data
	}
	for _, test := range []struct {
		data    []byte
		message string
	}{
		{canvas(16384, 16384), "The WebP image is larger than 50331648 pixels."},
		{canvas(8193, 6144), "The WebP image is larger than 50331648 pixels."},
		{canvas(38, 21), "The WebP image is not of the size of its header."},
		{append(testWebP(t, "lossless-two")[:12], "ABCD\x04\x00\x00\x00abcd"...),
			"The WebP file does not start with its image."},
		{[]byte("GIF89a and the rest of it, which is not read"), "The image is not a PNG, JPEG, BMP or WebP file."},
	} {
		if _, err := ReadImage(NewPDF(bufio.NewWriter(io.Discard)), bytes.NewReader(test.data)); err == nil ||
			err.Error() != test.message {
			t.Errorf("%v, not %s", err, test.message)
		}
	}
	if _, err := ReadImageSize(bytes.NewReader(canvas(16384, 16384))); err == nil ||
		err.Error() != "The WebP image is larger than 50331648 pixels." {
		t.Errorf("the size: %v", err)
	}
}

// The largest images, each a file of less than 100 bytes: every code has one
// symbol, which takes no bits, and the transforms are undone all the same.
func TestWebPOfAFewBytesTakesLessThan256MB(t *testing.T) {
	const predictor, color, green, table = 0, 1, 2, 3
	for _, transforms := range [][]int{{}, {predictor, color, green}, {table, predictor, color, green}} {
		var bits []byte
		put := func(value, n int) {
			for ; n > 0; n-- {
				bits = append(bits, byte(value&1))
				value >>= 1
			}
		}
		codes := func() { // Of one symbol, 0
			for i := 0; i < 5; i++ {
				put(1, 4)
			}
		}
		put(8192-1, 14)
		put(6144-1, 14)
		put(0, 4)
		for _, kind := range transforms {
			put(1, 1)
			put(kind, 2)
			switch kind {
			case predictor, color:
				put(0, 3)
			case table:
				put(2-1, 8)
			}
			if kind != green {
				put(0, 1)
				codes()
			}
		}
		put(0, 3)
		codes()
		data := make([]byte, (len(bits)+7)/8)
		for i, bit := range bits {
			data[i/8] |= bit << (i % 8)
		}
		length := binary.LittleEndian.AppendUint32(nil, uint32(1+len(data)))
		data = append(append([]byte("RIFF\xFF\xFF\x00\x00WEBPVP8L"), length...), append([]byte{0x2F}, data...)...)
		fuzzRun(t, len(data), func() {
			if webp := newWebPImage(data); webp.w != 8192 || webp.h != 6144 {
				t.Errorf("%d by %d", webp.w, webp.h)
			}
		})
	}
}

func TestWebPInAnSVG(t *testing.T) {
	picture := `<image width="37" href="data:image/webp;base64,` +
		base64.StdEncoding.EncodeToString(testWebP(t, "lossless-ten")) + `"/>`
	content, pdf := testMaskPDF(t, picture, compliance.PDF_1_7)
	if !strings.Contains(content, "37 0 0 21 0 771 cm\n/Im") || !strings.Contains(pdf, "/Width 37\n/Height 21\n") {
		t.Errorf("content %q", content)
	}
}

// The fuzz target of the WebP images, as FuzzBMPImage is that of the BMPs:
//
//	go test ./src -run '^$' -fuzz '^FuzzWebPImage$' -fuzztime 5m -fuzzminimizetime 5s
//
// An image of a few bytes can be of 50 million pixels, which take a second, so
// the large ones are left out: TestWebPOfAFewBytesTakesLessThan256MB reads some.
func FuzzWebPImage(f *testing.F) {
	for _, name := range append([]string{"lossy-simple-filter", "lossy-partitions", "lossless-alpha",
		"lossless-many", "lossy-alpha-best", "lossy-alpha-raw"}, testSmallWebPs...) {
		f.Add(testWebP(f, name))
	}
	f.Fuzz(func(t *testing.T, data []byte) {
		size, err := ReadImageSize(bytes.NewReader(data))
		if err == nil && size.GetPixelWidth()*size.GetPixelHeight() > 1<<20 {
			return
		}
		fuzzRun(t, len(data), func() {
			pdf := NewPDF(bufio.NewWriter(io.Discard))
			image := NewImage(pdf, bytes.NewReader(data))
			if err != nil || image.GetWidth() != float32(size.GetPixelWidth()) ||
				image.GetHeight() != float32(size.GetPixelHeight()) {
				t.Fatalf("the size is read otherwise: %v", err)
			}
			objects := make([]*PDFobj, 0)
			NewImageForObjects(&objects, bytes.NewReader(data))
			image.DrawOn(NewPage(pdf, letter.Portrait()))
			if err := pdf.Complete(); err != nil {
				t.Fatal(err)
			}
		})
	})
}
