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
	if len(lines) != 21 {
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
				// One made large is not decoded, as that of a few bytes can be of 256 MB
				size, err := ReadImageSize(bytes.NewReader(damaged))
				if err != nil || size.GetPixelWidth()*size.GetPixelHeight() < 1<<20 {
					testWebPLine(t, name, damaged)
				}
			}
		}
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
		{canvas(16384, 16384), "The WebP image is larger than 268435456 bytes."},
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
		err.Error() != "The WebP image is larger than 268435456 bytes." {
		t.Errorf("the size: %v", err)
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
// A small file can be of an image of 256 MB, as that of a PNG can, so the
// large ones are left out.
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
			NewImage(pdf, bytes.NewReader(data)).DrawOn(NewPage(pdf, letter.Portrait()))
			if err := pdf.Complete(); err != nil {
				t.Fatal(err)
			}
		})
	})
}
