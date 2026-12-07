// pngimage_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bytes"
	"encoding/binary"
	"fmt"
	"hash/crc32"
	"math"
	"os"
	"runtime"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/encryption"
	"github.com/edragoev1/pdfjet/v9/src/internal/compressor"
	"github.com/edragoev1/pdfjet/v9/src/internal/decompressor"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// PNG decoding against the PngSuite images. The samples are compared as the
// CRC-32 of the decompressed data, with the values of the Java tests. MuPDF and
// Pillow decode the 8-bit, filtered, palette and gray with alpha images to the
// same samples.

var testPngSuite = []struct {
	name                         string
	width, height                float32
	colorType, bitDepth, samples int
	samplesCRC                   string
	alpha                        int
	alphaCRC                     string
}{
	{"BASN0G01", 32, 32, 0, 1, 128, "b71a0667", 0, ""},
	{"BASN0G02", 32, 32, 0, 2, 256, "c429db1d", 0, ""},
	{"BASN0G04", 32, 32, 0, 4, 512, "8089a6e9", 0, ""},
	{"BASN0G08", 32, 32, 0, 8, 1024, "784b4a4e", 0, ""},
	{"BASN0G16", 32, 32, 0, 16, 2048, "9362f0f0", 0, ""},
	{"BASN2C08", 32, 32, 2, 8, 3072, "7855b9bf", 0, ""},
	{"BASN2C16", 32, 32, 2, 16, 6144, "c278125a", 0, ""},
	{"BASN4A16", 32, 32, 4, 16, 2048, "992bd988", 1024, "8ce873a2"},
	{"BASN6A16", 32, 32, 6, 16, 6144, "cd7d40ad", 1024, "8ce873a2"},
	{"BGAN6A16", 32, 32, 6, 16, 6144, "cd7d40ad", 1024, "8ce873a2"},
	{"BGGN4A16", 32, 32, 4, 16, 2048, "992bd988", 1024, "8ce873a2"},
	{"BGYN6A16", 32, 32, 6, 16, 6144, "cd7d40ad", 1024, "8ce873a2"},
	{"BASN3P01", 32, 32, 3, 1, 3072, "31ec284b", 0, ""},
	{"BASN3P02", 32, 32, 3, 2, 3072, "279a463a", 0, ""},
	{"BASN3P04", 32, 32, 3, 4, 3072, "3a9e038e", 0, ""},
	{"BASN3P08", 32, 32, 3, 8, 3072, "ff6e2940", 0, ""},
	{"BASN6A08", 32, 32, 6, 8, 3072, "a9b0c6b5", 1024, "fa6029ad"},
	{"TP1N3P08", 32, 32, 3, 8, 3072, "8b0a6c2c", 1024, "f83b2838"},
	{"F00N2C08", 32, 32, 2, 8, 3072, "3f1d66ad", 0, ""},
	{"F01N2C08", 32, 32, 2, 8, 3072, "11c1b27e", 0, ""},
	{"F02N2C08", 32, 32, 2, 8, 3072, "7f1ca785", 0, ""},
	{"F03N2C08", 32, 32, 2, 8, 3072, "31645d89", 0, ""},
	{"F04N2C08", 32, 32, 2, 8, 3072, "77056a6f", 0, ""},
	{"F00N0G08", 32, 32, 0, 8, 1024, "1f18265f", 0, ""},
	{"F04N0G08", 32, 32, 0, 8, 1024, "b8006228", 0, ""},
	{"S01N3P01", 1, 1, 3, 1, 3, "d243369f", 0, ""},
	{"S05N3P02", 5, 5, 3, 2, 75, "1242b6fb", 0, ""},
	{"BGAN6A08", 32, 32, 6, 8, 3072, "a9b0c6b5", 1024, "fa6029ad"},
	{"F01N0G08", 32, 32, 0, 8, 1024, "1868217f", 0, ""},
	{"F02N0G08", 32, 32, 0, 8, 1024, "79b9c9de", 0, ""},
	{"F03N0G08", 32, 32, 0, 8, 1024, "a373c644", 0, ""},
	{"OI1N0G16", 32, 32, 0, 16, 2048, "9362f0f0", 0, ""},
	{"OI1N2C16", 32, 32, 2, 16, 6144, "c278125a", 0, ""},
	{"OI2N0G16", 32, 32, 0, 16, 2048, "9362f0f0", 0, ""},
	{"OI2N2C16", 32, 32, 2, 16, 6144, "c278125a", 0, ""},
	{"OI4N0G16", 32, 32, 0, 16, 2048, "9362f0f0", 0, ""},
	{"OI4N2C16", 32, 32, 2, 16, 6144, "c278125a", 0, ""},
	{"OI9N0G16", 32, 32, 0, 16, 2048, "9362f0f0", 0, ""},
	{"OI9N2C16", 32, 32, 2, 16, 6144, "c278125a", 0, ""},
	{"S02N3P01", 2, 2, 3, 1, 12, "9e931d85", 0, ""},
	{"S03N3P01", 3, 3, 3, 1, 27, "6916380e", 0, ""},
	{"S04N3P01", 4, 4, 3, 1, 48, "c2e0d49b", 0, ""},
	{"S06N3P02", 6, 6, 3, 2, 108, "d7589540", 0, ""},
	{"S07N3P02", 7, 7, 3, 2, 147, "d2ccf489", 0, ""},
	{"S08N3P02", 8, 8, 3, 2, 192, "2ba1b03e", 0, ""},
	{"S09N3P02", 9, 9, 3, 2, 243, "9762d2ed", 0, ""},
	{"S32N3P04", 32, 32, 3, 4, 3072, "ad01f44d", 0, ""},
	{"S33N3P04", 33, 33, 3, 4, 3267, "d2f4ae68", 0, ""},
	{"S34N3P04", 34, 34, 3, 4, 3468, "bbeda3f7", 0, ""},
	{"S35N3P04", 35, 35, 3, 4, 3675, "99293acf", 0, ""},
	{"S36N3P04", 36, 36, 3, 4, 3888, "f51a96e0", 0, ""},
	{"S37N3P04", 37, 37, 3, 4, 4107, "920758a4", 0, ""},
	{"S38N3P04", 38, 38, 3, 4, 4332, "eb3bf324", 0, ""},
	{"S39N3P04", 39, 39, 3, 4, 4563, "c06d7da1", 0, ""},
	{"S40N3P04", 40, 40, 3, 4, 4800, "0d4658a0", 0, ""},
	{"TBBN3P08", 32, 32, 3, 8, 3072, "8b0a6c2c", 1024, "f83b2838"},
	{"TBGN3P08", 32, 32, 3, 8, 3072, "8b0a6c2c", 1024, "f83b2838"},
	{"TBWN3P08", 32, 32, 3, 8, 3072, "8b0a6c2c", 1024, "f83b2838"},
	{"TBYN3P08", 32, 32, 3, 8, 3072, "8b0a6c2c", 1024, "f83b2838"},
	{"Z00N2C08", 32, 32, 2, 8, 3072, "f8f7d651", 0, ""},
	{"Z03N2C08", 32, 32, 2, 8, 3072, "f8f7d651", 0, ""},
	{"Z06N2C08", 32, 32, 2, 8, 3072, "f8f7d651", 0, ""},
	{"Z09N2C08", 32, 32, 2, 8, 3072, "f8f7d651", 0, ""},
}

func testCRC(data []byte) string {
	return fmt.Sprintf("%08x", crc32.ChecksumIEEE(data))
}

func testInflate(t *testing.T, data []byte) []byte {
	t.Helper()
	inflated, err := decompressor.Inflate(data)
	if err != nil {
		t.Fatal(err)
	}
	return inflated
}

func testDecodePNG(t *testing.T, name string) *pngImage {
	t.Helper()
	file, err := os.Open(testRepoPath(t, "tests/data/PngSuite/"+name+".PNG"))
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	return newPNGImage(file)
}

func TestPNGImageDecodesThePngSuiteImages(t *testing.T) {
	for _, row := range testPngSuite {
		png := testDecodePNG(t, row.name)
		if png.GetWidth() != row.width || png.GetHeight() != row.height {
			t.Errorf("%s: size %v x %v", row.name, png.GetWidth(), png.GetHeight())
		}
		if png.GetColorType() != row.colorType || png.GetBitDepth() != row.bitDepth {
			t.Errorf("%s: color type %d, bit depth %d", row.name, png.GetColorType(), png.GetBitDepth())
		}
		samples := testInflate(t, png.GetData())
		if len(samples) != row.samples || testCRC(samples) != row.samplesCRC {
			t.Errorf("%s: samples %d:%s", row.name, len(samples), testCRC(samples))
		}
		if row.alpha == 0 {
			if png.GetAlpha() != nil {
				t.Errorf("%s: has alpha", row.name)
			}
		} else {
			alpha := testInflate(t, png.GetAlpha())
			if len(alpha) != row.alpha || testCRC(alpha) != row.alphaCRC {
				t.Errorf("%s: alpha %d:%s", row.name, len(alpha), testCRC(alpha))
			}
		}
	}
}

func TestPNGImageTheTransparentColorOfAGrayscaleOrTruecolorPngIsItsColorKeyMask(t *testing.T) {
	// The samples are as they were, with no soft mask: TBRN2C08 has the
	// samples of TP1N3P08.
	png := testDecodePNG(t, "TBRN2C08")
	if got := testCRC(testInflate(t, png.GetData())); got != "8b0a6c2c" {
		t.Errorf("samples %s", got)
	}
	if png.GetAlpha() != nil {
		t.Error("has alpha")
	}
	// In the bits of the samples: 4 and 16 bits of gray, 16 bits of RGB.
	for name, want := range map[string]string{
		"TBRN2C08": "[127 127 127 127 127 127]",
		"TBBN1G04": "[7 7]",
		"TBWN1G16": "[32639 32639]",
		"TBBN2C16": "[32639 32639 32639 32639 32639 32639]",
		"BASN2C08": "[]",
	} {
		testWant(t, want, fmt.Sprint(testDecodePNG(t, name).GetColorKeyMask()))
	}
}

// testPNGWithTRNS returns a PNG of one pixel, a sample of the bit depth, of the
// color type, with the tRNS chunk.
func testPNGWithTRNS(bitDepth, colorType byte, trns []byte) []byte {
	samples := 1
	if colorType == 2 {
		samples = 3 * int(bitDepth) / 8
	}
	var buf bytes.Buffer
	buf.Write([]byte{0x89, 'P', 'N', 'G', '\r', '\n', 0x1A, '\n'})
	ihdr := make([]byte, 13)
	binary.BigEndian.PutUint32(ihdr[0:], 1)
	binary.BigEndian.PutUint32(ihdr[4:], 1)
	ihdr[8] = bitDepth
	ihdr[9] = colorType
	testPNGChunk(&buf, "IHDR", ihdr)
	testPNGChunk(&buf, "tRNS", trns)
	testPNGChunk(&buf, "IDAT", compressor.Deflate(make([]byte, 1+samples)))
	testPNGChunk(&buf, "IEND", []byte{})
	return buf.Bytes()
}

func TestPNGImageTheBitsOfTheImageAreReadOfATrnsSampleAndAChunkOfAnotherLengthIsIgnored(t *testing.T) {
	for want, file := range map[string][]byte{
		"[200 200]": testPNGWithTRNS(8, 0, []byte{0, 200}),
		// The bits of the image, as libpng reads them: 255 in 1 bit is white.
		"[1 1]": testPNGWithTRNS(1, 0, []byte{0, 255}),
		"[0 0]": testPNGWithTRNS(4, 0, []byte{0, 16}),
	} {
		testWant(t, want, fmt.Sprint(newPNGImage(bytes.NewReader(file)).GetColorKeyMask()))
	}
	// Chunks of another length than the samples of a pixel.
	for i, file := range [][]byte{
		testPNGWithTRNS(8, 0, []byte{0, 1, 0, 2, 0, 3}),
		testPNGWithTRNS(8, 2, []byte{0, 1, 0, 2}),
	} {
		if mask := newPNGImage(bytes.NewReader(file)).GetColorKeyMask(); mask != nil {
			t.Errorf("file %d: %v", i, mask)
		}
	}
}

func TestPNGImageTheImageOfAPngWithATransparentColorHasItsMask(t *testing.T) {
	doc := testNewDoc()
	for _, name := range []string{"TBRN2C08", "TBWN1G16"} {
		file, err := os.Open(testRepoPath(t, "tests/data/PngSuite/"+name+".PNG"))
		if err != nil {
			t.Fatal(err)
		}
		NewImage(doc.pdf, file)
		file.Close()
	}
	NewPage(doc.pdf, letter.Portrait())
	raw := string(doc.complete())
	for _, want := range []string{"/Mask [127 127 127 127 127 127]\n", "/Mask [32639 32639]\n"} {
		if !strings.Contains(raw, want) {
			t.Errorf("no %q", want)
		}
	}
	if strings.Contains(raw, "/SMask") {
		t.Error("a soft mask")
	}
	// And an image added to the objects of a PDF that was read.
	file, err := os.Open(testRepoPath(t, "tests/data/PngSuite/TBRN2C08.PNG"))
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	objects := make([]*PDFobj, 0)
	NewImageForObjects(&objects, file)
	if dict := strings.Join(objects[len(objects)-1].dict, " "); !strings.Contains(dict,
		"/Mask [ 127 127 127 127 127 127 ]") {
		t.Errorf("the dictionary is %q", dict)
	}
}

func TestPNGImageRejectsDataThatIsNotAPng(t *testing.T) {
	if _, panicked := testPanic(func() { newPNGImage(strings.NewReader("not a png file")) }); !panicked {
		t.Error("did not panic")
	}
}

func TestPNGImageAnImageFromAPngHasItsSize(t *testing.T) {
	file, err := os.Open(testRepoPath(t, "tests/data/PngSuite/BASN2C08.PNG"))
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	image := NewImage(testNewPDF(), file)
	if image.GetWidth() != 32 || image.GetHeight() != 32 {
		t.Errorf("size %v x %v", image.GetWidth(), image.GetHeight())
	}
}

func TestPNGImageDecodesGrayscaleWithAlpha(t *testing.T) {
	png := testDecodePNG(t, "BASN4A08")
	if png.GetWidth() != 32 || png.GetHeight() != 32 || png.GetColorType() != 4 || png.GetBitDepth() != 8 {
		t.Errorf("size %v x %v, color type %d, bit depth %d",
			png.GetWidth(), png.GetHeight(), png.GetColorType(), png.GetBitDepth())
	}
	gray := testInflate(t, png.GetData())
	if len(gray) != 1024 || testCRC(gray) != "bfc7e22b" {
		t.Errorf("gray %d:%s", len(gray), testCRC(gray))
	}
	alpha := testInflate(t, png.GetAlpha())
	if len(alpha) != 1024 || testCRC(alpha) != "fa6029ad" {
		t.Errorf("alpha %d:%s", len(alpha), testCRC(alpha))
	}
}

func TestPNGImageAnImageFromAGrayscalePngWithAlphaIsGrayWithASoftMask(t *testing.T) {
	file, err := os.Open(testRepoPath(t, "tests/data/PngSuite/BASN4A08.PNG"))
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	doc := testNewDoc()
	image := NewImage(doc.pdf, file)
	image.DrawOn(NewPage(doc.pdf, testLetterPortrait()))
	raw := string(doc.complete())
	if !strings.Contains(raw, "DeviceGray") || !strings.Contains(raw, "/SMask") || strings.Contains(raw, "DeviceRGB") {
		t.Error("the image is not gray with a soft mask")
	}
}

func TestPNGImageAnImageFromA16BitPngWithAlphaKeeps16BitsWithASoftMask(t *testing.T) {
	for _, name := range []string{"BASN4A16", "BASN6A16"} {
		file, err := os.Open(testRepoPath(t, "tests/data/PngSuite/"+name+".PNG"))
		if err != nil {
			t.Fatal(err)
		}
		defer file.Close()
		doc := testNewDoc()
		image := NewImage(doc.pdf, file)
		image.DrawOn(NewPage(doc.pdf, testLetterPortrait()))
		raw := string(doc.complete())
		if !strings.Contains(raw, "/BitsPerComponent 16") || !strings.Contains(raw, "/SMask") {
			t.Errorf("%s: not 16 bits with a soft mask", name)
		}
	}
}

func TestPNGImageRejectsInterlacedImagesWithAClearError(t *testing.T) {
	message, panicked := testPanic(func() { testDecodePNG(t, "BASI0G08") })
	want := "Interlaced PNG images are not supported.\n" +
		"Convert the image using OptiPNG:\noptipng -i0 -o7 myimage.png"
	if !panicked || message != want {
		t.Errorf("panicked %v with %q", panicked, message)
	}
}

// testPNG returns a PNG file with the IHDR of the size, bit depth and color
// type, a PLTE chunk when there is a palette, and one IDAT chunk when there is
// image data.
func testPNG(width, height int32, bitDepth, colorType byte, palette, idat []byte) []byte {
	return testPNGOf(width, height, bitDepth, colorType, 0, 0, palette, idat)
}

// testPNGOf returns the same file with the compression and the filter method
// of its IHDR chunk, which are 0 in every PNG file that is defined.
func testPNGOf(width, height int32, bitDepth, colorType, compression, filter byte,
	palette, idat []byte) []byte {
	var buf bytes.Buffer
	buf.Write([]byte{0x89, 'P', 'N', 'G', '\r', '\n', 0x1A, '\n'})
	ihdr := make([]byte, 13)
	binary.BigEndian.PutUint32(ihdr[0:], uint32(width))
	binary.BigEndian.PutUint32(ihdr[4:], uint32(height))
	ihdr[8] = bitDepth
	ihdr[9] = colorType
	ihdr[10] = compression
	ihdr[11] = filter
	testPNGChunk(&buf, "IHDR", ihdr)
	if palette != nil {
		testPNGChunk(&buf, "PLTE", palette)
	}
	if idat != nil {
		testPNGChunk(&buf, "IDAT", idat)
	}
	testPNGChunk(&buf, "IEND", []byte{})
	return buf.Bytes()
}

func testPNGChunk(buf *bytes.Buffer, name string, data []byte) {
	crc := crc32.NewIEEE()
	crc.Write([]byte(name))
	crc.Write(data)
	_ = binary.Write(buf, binary.BigEndian, uint32(len(data)))
	buf.WriteString(name)
	buf.Write(data)
	_ = binary.Write(buf, binary.BigEndian, crc.Sum32())
}

// testPanicMessage returns the message that the function panics with.
func testPanicMessage(fn func()) string {
	message, panicked := testPanic(fn)
	if !panicked {
		return "(no panic)"
	}
	return message
}

func testPNGError(png []byte) string {
	return testPanicMessage(func() { newPNGImage(bytes.NewReader(png)) })
}

func testWant(t *testing.T, want, got string) {
	t.Helper()
	if got != want {
		t.Errorf("want %q, got %q", want, got)
	}
}

func TestPNGImageDecodesTheRowsOfTheImageAndIgnoresDataAfterThem(t *testing.T) {
	rgb := []byte{1, 2, 3, 4, 5, 6}
	for _, rows := range [][]byte{{0, 1, 2, 3, 4, 5, 6}, {0, 1, 2, 3, 4, 5, 6, 9, 9, 9}} {
		png := newPNGImage(bytes.NewReader(testPNG(2, 1, 8, 2, nil, compressor.Deflate(rows))))
		if got := testInflate(t, png.GetData()); !bytes.Equal(got, rgb) {
			t.Errorf("samples %v", got)
		}
	}
}

func TestPNGImageRejectsImageDataShorterThanTheImage(t *testing.T) {
	testWant(t, "The PNG image data is shorter than the image.",
		testPNGError(testPNG(2, 1, 8, 2, nil, compressor.Deflate([]byte{0, 1, 2, 3}))))
}

func TestPNGImageRejectsAnImageLargerThanTheLimitBeforeDecodingIt(t *testing.T) {
	// 20000 x 20000 RGB samples are 1.2 GB.
	testWant(t, "The PNG image is larger than 268435456 bytes.",
		testPNGError(testPNG(20000, 20000, 8, 2, nil, compressor.Deflate([]byte{0}))))
	// 10000 x 10000 palette indexes of 1 bit are 12.5 MB, but 400 MB of RGB and alpha.
	testWant(t, "The PNG image is larger than 268435456 bytes.",
		testPNGError(testPNG(10000, 10000, 1, 3, make([]byte, 6), compressor.Deflate([]byte{0}))))
	// The largest size, where the sizes multiplied overflow an int64.
	const max = math.MaxInt32
	testWant(t, "The PNG image is larger than 268435456 bytes.",
		testPNGError(testPNG(max, max, 16, 6, nil, compressor.Deflate([]byte{0}))))
	testWant(t, "The PNG image is larger than 268435456 bytes.",
		testPNGError(testPNG(max, max, 1, 3, make([]byte, 6), compressor.Deflate([]byte{0}))))
	testWant(t, "The PNG image is larger than 268435456 bytes.",
		testPNGError(testPNG(max, 1, 16, 6, nil, compressor.Deflate([]byte{0}))))
}

func TestPNGImageRejectsAnInvalidSizeBitDepthColorTypeOrPalette(t *testing.T) {
	idat := compressor.Deflate([]byte{0, 0, 0, 0})
	testWant(t, "Invalid PNG image size.", testPNGError(testPNG(0, 1, 8, 2, nil, idat)))
	testWant(t, "Invalid PNG image size.", testPNGError(testPNG(-1, 1, 8, 2, nil, idat)))
	testWant(t, "Invalid PNG bit depth 4 for color type 2.", testPNGError(testPNG(1, 1, 4, 2, nil, idat)))
	testWant(t, "Invalid PNG color type 5.", testPNGError(testPNG(1, 1, 8, 5, nil, idat)))
	testWant(t, "Invalid PNG color type 200.", testPNGError(testPNG(1, 1, 8, 200, nil, idat)))
	testWant(t, "Invalid PNG bit depth 200 for color type 2.", testPNGError(testPNG(1, 1, 200, 2, nil, idat)))
	testWant(t, "The PNG palette image has no PLTE chunk.", testPNGError(testPNG(1, 1, 8, 3, nil, idat)))
	testWant(t, "The PNG image has no image data.", testPNGError(testPNG(1, 1, 8, 2, nil, nil)))
}

func TestPNGImageRejectsAnUnknownCompressionOrFilterMethod(t *testing.T) {
	// Only the deflate compression method and the adaptive filter method are
	// defined. libpng refuses a file of another one, and so does Pillow for
	// the filter method, where the rows of this one would be read as if it
	// were 0.
	idat := compressor.Deflate([]byte{0, 0})
	testWant(t, "Unknown PNG compression method.",
		testPNGError(testPNGOf(1, 1, 8, 0, 1, 0, nil, idat)))
	testWant(t, "Unknown PNG filter method.",
		testPNGError(testPNGOf(1, 1, 8, 0, 0, 1, nil, idat)))
	if _, panicked := testPanic(func() {
		newPNGImage(bytes.NewReader(testPNGOf(1, 1, 8, 0, 0, 0, nil, idat)))
	}); panicked {
		t.Error("a file of the methods that are defined is refused")
	}
}

// testPNGWithChunk returns a 1 x 1 gray PNG of the interlace method, with a
// chunk of the type and data after its IHDR chunk when the type is not "".
func testPNGWithChunk(interlace byte, chunkType string, data []byte) []byte {
	var buf bytes.Buffer
	buf.Write([]byte{0x89, 'P', 'N', 'G', '\r', '\n', 0x1A, '\n'})
	testPNGChunk(&buf, "IHDR", []byte{0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, interlace})
	if chunkType != "" {
		testPNGChunk(&buf, chunkType, data)
	}
	testPNGChunk(&buf, "IDAT", compressor.Deflate([]byte{0, 0}))
	testPNGChunk(&buf, "IEND", []byte{})
	return buf.Bytes()
}

func TestPNGImageRejectsAnUnknownInterlaceMethodOrCriticalChunk(t *testing.T) {
	// Only the interlace methods 0 and 1 are defined, and a critical chunk
	// that is not known cannot be passed over (ISO/IEC 15948, 11.2.2 and
	// 5.4). The rows of the image were read as if the method were 0, and the
	// chunk was passed over.
	for _, interlace := range []byte{2, 255} {
		png := testPNGWithChunk(interlace, "", nil)
		testWant(t, "Unknown PNG interlace method.", testPNGError(png))
		if _, err := ReadImageSize(bytes.NewReader(png)); err == nil || err.Error() != "Unknown PNG interlace method." {
			t.Errorf("interlace method %d: ReadImageSize: %v", interlace, err)
		}
	}
	png := testPNGWithChunk(0, "CgBI", []byte{0, 0, 0, 0})
	testWant(t, "Unknown critical PNG chunk CgBI.", testPNGError(png))
	if _, err := ReadImageSize(bytes.NewReader(png)); err == nil || err.Error() != "Unknown critical PNG chunk CgBI." {
		t.Errorf("critical chunk: ReadImageSize: %v", err)
	}
	// An unknown ancillary chunk, of a lowercase first letter, is passed over.
	png = testPNGWithChunk(0, "cgBI", []byte{0, 0, 0, 0})
	if _, panicked := testPanic(func() { newPNGImage(bytes.NewReader(png)) }); panicked {
		t.Error("an unknown ancillary chunk is refused")
	}
	if _, err := ReadImageSize(bytes.NewReader(png)); err != nil {
		t.Errorf("an unknown ancillary chunk: ReadImageSize: %v", err)
	}
}

func TestPNGImageRejectsAChunkLengthThatTheFileDoesNotHave(t *testing.T) {
	valid := testPNG(1, 1, 8, 2, nil, compressor.Deflate([]byte{0, 0, 0, 0}))
	// The IDAT chunk starts after the signature and the 25 bytes of the IHDR chunk.
	lying := append([]byte{}, valid[:33+18]...)
	lying[33], lying[34], lying[35], lying[36] = 0x7F, 0xFF, 0xFF, 0xF0
	testWant(t, "Unexpected end of the PNG stream.", testPNGError(lying))
}

func TestPNGImageReadsAStreamThatReturnsFewBytesAtATime(t *testing.T) {
	file, err := os.Open(testRepoPath(t, "tests/data/PngSuite/BASN2C08.PNG"))
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	png := newPNGImage(testSlowReader{file})
	if got := testCRC(testInflate(t, png.GetData())); got != "7855b9bf" {
		t.Errorf("samples %s", got)
	}
}

func TestPNGImageATruecolorImageWithASuggestedPaletteIsDecodedAsTruecolor(t *testing.T) {
	png := testDecodePNG(t, "PS1N2C16")
	if png.GetColorType() != 2 {
		t.Errorf("color type %d", png.GetColorType())
	}
	if got := len(testInflate(t, png.GetData())); got != 6144 {
		t.Errorf("samples %d", got)
	}
}

func TestPNGImageAPaletteIndexPastThePaletteIsBlack(t *testing.T) {
	// A palette of 2 colors, and the indexes 1, 2 and 255.
	palette := []byte{10, 20, 30, 40, 50, 60}
	png := newPNGImage(bytes.NewReader(testPNG(3, 1, 8, 3, palette, compressor.Deflate([]byte{0, 1, 2, 255}))))
	if got := testInflate(t, png.GetData()); !bytes.Equal(got, []byte{40, 50, 60, 0, 0, 0, 0, 0, 0}) {
		t.Errorf("samples %v", got)
	}
}

func TestPNGImageRejectsAPaletteOfNoColorsOrMoreThan256(t *testing.T) {
	idat := compressor.Deflate([]byte{0, 0})
	testWant(t, "Incorrect palette length.", testPNGError(testPNG(1, 1, 8, 3, []byte{}, idat)))
	testWant(t, "Incorrect palette length.", testPNGError(testPNG(1, 1, 8, 3, make([]byte, 3*257), idat)))
	testWant(t, "Incorrect palette length.", testPNGError(testPNG(1, 1, 8, 3, make([]byte, 4), idat)))
}

// testPNGWithPhys returns a truecolor PNG with a pHYs chunk of the given
// pixels per unit and unit: 1 is the metre and 0 is a ratio of the axes with
// no size.
func testPNGWithPhys(width, height int32, x, y uint32, unit byte) []byte {
	var buf bytes.Buffer
	buf.Write([]byte{0x89, 'P', 'N', 'G', '\r', '\n', 0x1A, '\n'})
	ihdr := make([]byte, 13)
	binary.BigEndian.PutUint32(ihdr[0:], uint32(width))
	binary.BigEndian.PutUint32(ihdr[4:], uint32(height))
	ihdr[8] = 8
	ihdr[9] = 2
	testPNGChunk(&buf, "IHDR", ihdr)
	phys := make([]byte, 9)
	binary.BigEndian.PutUint32(phys[0:], x)
	binary.BigEndian.PutUint32(phys[4:], y)
	phys[8] = unit
	testPNGChunk(&buf, "pHYs", phys)
	testPNGChunk(&buf, "IDAT", compressor.Deflate(make([]byte, int(height)*(1+3*int(width)))))
	testPNGChunk(&buf, "IEND", []byte{})
	return buf.Bytes()
}

func TestPNGImageThePhysicalSizeChunkGivesTheSizeTheImageIsDrawnAt(t *testing.T) {
	// A pHYs chunk whose unit is the metre says how large the image is meant
	// to be, so it is drawn that size rather than one point for each of its
	// pixels. 11811 pixels per metre is 300 dots per inch, and 1520 by 400 of
	// them are 364.8 by 96 points.
	path := testRepoPath(t, "resources/images/rgba-8bit-chunks.png")
	file, err := os.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	png := newPNGImage(file)
	file.Close()
	if png.GetWidth() != 1520 || png.GetHeight() != 400 {
		t.Fatalf("pixels %v x %v", png.GetWidth(), png.GetHeight())
	}
	if math.Abs(float64(png.physicalWidth)-364.8) > 0.01 ||
		math.Abs(float64(png.physicalHeight)-96.0) > 0.01 {
		t.Errorf("physical size %v x %v", png.physicalWidth, png.physicalHeight)
	}
	file, err = os.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	image := NewImage(testNewPDF(), file)
	if math.Abs(float64(image.GetWidth())-364.8) > 0.01 ||
		math.Abs(float64(image.GetHeight())-96.0) > 0.01 {
		t.Errorf("the image is drawn %v x %v, not the size it asks for",
			image.GetWidth(), image.GetHeight())
	}
}

func TestPNGImageAnImageWithNoPhysicalSizeIsDrawnAtOnePointForEachPixel(t *testing.T) {
	// Most PNG files carry no pHYs chunk, and are drawn as they were.
	png := testDecodePNG(t, "BASN2C08")
	if png.physicalWidth != 0.0 || png.physicalHeight != 0.0 {
		t.Errorf("physical size %v x %v", png.physicalWidth, png.physicalHeight)
	}
}

func TestPNGImageAPhysicalSizeChunkThatGivesNoSizeIsPassedOver(t *testing.T) {
	// Unit 0 is the ratio of the two axes and says nothing about how large the
	// image is, and a count of zero pixels gives no size either.
	for _, c := range []struct {
		what string
		x, y uint32
		unit byte
	}{
		{"a ratio is not a size", 1, 4, 0},
		{"no pixels per metre across", 0, 4724, 1},
		{"no pixels per metre down", 4724, 0, 1},
	} {
		png := newPNGImage(bytes.NewReader(testPNGWithPhys(8, 8, c.x, c.y, c.unit)))
		if png.physicalWidth != 0.0 || png.physicalHeight != 0.0 {
			t.Errorf("%s: physical size %v x %v", c.what, png.physicalWidth, png.physicalHeight)
		}
	}
}

func TestPNGImageAnImageOfPixelsThatAreNotSquareIsDrawnWithEachAxisOfItsOwnSize(t *testing.T) {
	// The chunk gives the pixels per metre of each axis on its own, so an
	// image of 4724 across and 2362 down is twice as tall as it is wide for
	// the same count of pixels.
	png := newPNGImage(bytes.NewReader(testPNGWithPhys(20, 20, 4724, 2362, 1)))
	if math.Abs(float64(png.physicalWidth)-12.0) > 0.01 ||
		math.Abs(float64(png.physicalHeight)-24.0) > 0.01 {
		t.Errorf("physical size %v x %v", png.physicalWidth, png.physicalHeight)
	}
}

// testPNGSame names the files whose samples must be those of the first of the
// group, and why: the PngSuite images of these groups are one image written in
// several ways, so a decoder that reads them all gets the same pixels.
var testPNGSame = [][]string{
	{"BASN0G16", "OI1N0G16", "OI2N0G16", "OI4N0G16", "OI9N0G16"},
	{"BASN2C16", "OI1N2C16", "OI2N2C16", "OI4N2C16", "OI9N2C16"},
	{"Z00N2C08", "Z03N2C08", "Z06N2C08", "Z09N2C08"},
	{"TP1N3P08", "TBBN3P08", "TBGN3P08", "TBWN3P08", "TBYN3P08"},
	{"BASN6A08", "BGAN6A08"},
}

func TestPNGImageTheImagesThatAreOneImageWrittenSeveralWaysDecodeAlike(t *testing.T) {
	// The IDAT chunks of an image may be split any way the writer likes, its
	// data deflated at any level, and a background color or a background with
	// alpha carried beside it; none of that is the image. These are the groups
	// of PngSuite that say so, and each of them is one image: a decoder that
	// reads the four OI files differently, or the four Z files, has read the
	// chunks and not the image.
	for _, group := range testPNGSame {
		first := testCRC(testInflate(t, testDecodePNG(t, group[0]).GetData()))
		for _, name := range group[1:] {
			got := testCRC(testInflate(t, testDecodePNG(t, name).GetData()))
			if got != first {
				t.Errorf("%s does not have the samples of %s", name, group[0])
			}
		}
	}
}

func TestPNGImageAnImageOfEverySizeFromOneToFortyPixelsIsDecodedWhole(t *testing.T) {
	// The rows of a palette image of 1, 2 or 4 bits end in the bits that pad
	// them to a byte, and a width that is not a whole number of bytes is where
	// a decoder reads the padding as pixels or loses the last ones. PngSuite
	// has a file of every such width.
	names := []string{"S01N3P01", "S02N3P01", "S03N3P01", "S04N3P01",
		"S05N3P02", "S06N3P02", "S07N3P02", "S08N3P02", "S09N3P02",
		"S32N3P04", "S33N3P04", "S34N3P04", "S35N3P04", "S36N3P04",
		"S37N3P04", "S38N3P04", "S39N3P04", "S40N3P04"}
	for _, name := range names {
		png := testDecodePNG(t, name)
		// The number in the name is the width and the height of the file.
		size, err := strconv.Atoi(name[1:3])
		if err != nil {
			t.Fatal(err)
		}
		if int(png.GetWidth()) != size || int(png.GetHeight()) != size {
			t.Errorf("%s is %v x %v, not %d square", name, png.GetWidth(), png.GetHeight(), size)
		}
		// A palette image is three bytes a pixel, whatever its bit depth.
		if got := len(testInflate(t, png.GetData())); got != 3*size*size {
			t.Errorf("%s decodes to %d bytes, not %d", name, got, 3*size*size)
		}
	}
}

// testPalettePNG returns a PNG of the palette with the alpha of its colors.
func testPalettePNG(width, height int32, bitDepth byte, palette, alpha, idat []byte) []byte {
	png := testPNG(width, height, bitDepth, 3, palette, idat)
	// The tRNS chunk goes after the signature, the IHDR and the PLTE chunks.
	at := 8 + 25 + 12 + len(palette)
	var buf bytes.Buffer
	buf.Write(png[:at])
	testPNGChunk(&buf, "tRNS", alpha)
	buf.Write(png[at:])
	return buf.Bytes()
}

// testPNGDictionaries returns the PDF of a page with the image of the PNG,
// and the dictionary of the image added to the objects of a PDF that was read.
func testPNGDictionaries(t *testing.T, png []byte) (string, string) {
	t.Helper()
	doc := testNewDoc()
	NewImage(doc.pdf, bytes.NewReader(png))
	NewPage(doc.pdf, letter.Portrait())
	objects := make([]*PDFobj, 0)
	NewImageForObjects(&objects, bytes.NewReader(png))
	return string(doc.complete()), strings.Join(objects[len(objects)-1].dict, " ")
}

func TestPNGImageTheIDATDataOfAGrayscaleTruecolorOrPaletteImageIsEmbeddedAsItIs(t *testing.T) {
	gray := compressor.Deflate([]byte{0, 0xA5, 0x80, 2, 0xFF, 0x00})
	rgb := compressor.Deflate([]byte{1, 1, 2, 3, 4, 5, 6, 4, 1, 2, 3, 4, 5, 6})
	rgb16 := compressor.Deflate(append(append([]byte{3}, bytes.Repeat([]byte{7}, 12)...),
		append([]byte{2}, bytes.Repeat([]byte{9}, 12)...)...))
	indexes := compressor.Deflate([]byte{0, 0x1B, 1, 0xE4})
	for _, c := range []struct {
		name  string
		png   []byte
		idat  []byte
		dict  string // Of the image object of the PDF
		dict2 string // Of the image added to the objects
	}{
		{"gray of 1 bit", testPNG(9, 2, 1, 0, nil, gray), gray,
			"/ColorSpace /DeviceGray\n/BitsPerComponent 1\n" +
				"/DecodeParms <</Predictor 15 /Colors 1 /BitsPerComponent 1 /Columns 9>>\n",
			"/ColorSpace /DeviceGray /BitsPerComponent 1 " +
				"/DecodeParms << /Predictor 15 /Colors 1 /BitsPerComponent 1 /Columns 9 >>"},
		{"RGB of 8 bits", testPNG(2, 2, 8, 2, nil, rgb), rgb,
			"/ColorSpace /DeviceRGB\n/BitsPerComponent 8\n" +
				"/DecodeParms <</Predictor 15 /Colors 3 /BitsPerComponent 8 /Columns 2>>\n",
			"/ColorSpace /DeviceRGB /BitsPerComponent 8 " +
				"/DecodeParms << /Predictor 15 /Colors 3 /BitsPerComponent 8 /Columns 2 >>"},
		{"RGB of 16 bits", testPNG(2, 2, 16, 2, nil, rgb16), rgb16,
			"/ColorSpace /DeviceRGB\n/BitsPerComponent 16\n" +
				"/DecodeParms <</Predictor 15 /Colors 3 /BitsPerComponent 16 /Columns 2>>\n",
			"/ColorSpace /DeviceRGB /BitsPerComponent 16 " +
				"/DecodeParms << /Predictor 15 /Colors 3 /BitsPerComponent 16 /Columns 2 >>"},
		// Two colors, and the four indexes of 2 bits: the ones past the
		// palette are black.
		{"palette of 2 bits", testPNG(4, 2, 2, 3, []byte{10, 20, 30, 40, 50, 60}, indexes), indexes,
			"/ColorSpace [/Indexed /DeviceRGB 3 <0a141e28323c000000000000>]\n/BitsPerComponent 2\n" +
				"/DecodeParms <</Predictor 15 /Colors 1 /BitsPerComponent 2 /Columns 4>>\n",
			"/ColorSpace [ /Indexed /DeviceRGB 3 <0a141e28323c000000000000> ] /BitsPerComponent 2 " +
				"/DecodeParms << /Predictor 15 /Colors 1 /BitsPerComponent 2 /Columns 4 >>"},
	} {
		raw, dict := testPNGDictionaries(t, c.png)
		if !strings.Contains(raw, c.dict+"/Length "+strconv.Itoa(len(c.idat))+"\n>>\nstream\n"+string(c.idat)) {
			t.Errorf("%s: no %q and the IDAT data in %q", c.name, c.dict, raw)
		}
		if strings.Contains(raw, "/SMask") {
			t.Errorf("%s: a soft mask", c.name)
		}
		if !strings.Contains(dict, c.dict2) {
			t.Errorf("%s: the dictionary is %q", c.name, dict)
		}
	}
}

func TestPNGImageThePaletteImageWithAlphaHasTheSoftMaskOfItsIndexes(t *testing.T) {
	// Two rows of 4 indexes of 2 bits, the second one filtered with Up, and
	// the alpha of the first two colors.
	idat := compressor.Deflate([]byte{0, 0x1B, 2, 0xC9})
	png := testPalettePNG(4, 2, 2, []byte{10, 20, 30, 40, 50, 60}, []byte{0, 128}, idat)
	raw, dict := testPNGDictionaries(t, png)
	for _, want := range []string{
		"/ColorSpace /DeviceGray\n/BitsPerComponent 8\n",
		"/SMask ",
		"/ColorSpace [/Indexed /DeviceRGB 3 <0a141e28323c000000000000>]\n/BitsPerComponent 2\n" +
			"/DecodeParms <</Predictor 15 /Colors 1 /BitsPerComponent 2 /Columns 4>>\n" +
			"/Length " + strconv.Itoa(len(idat)) + "\n>>\nstream\n" + string(idat),
	} {
		if !strings.Contains(raw, want) {
			t.Errorf("no %q", want)
		}
	}
	if !strings.Contains(dict, "/SMask") || !strings.Contains(dict, "/Indexed") {
		t.Errorf("the dictionary is %q", dict)
	}
	// The indexes 0 1 2 3 and, with the row above added, 3 2 1 0.
	image := newPNGImage(bytes.NewReader(png))
	if got := testInflate(t, image.GetAlpha()); !bytes.Equal(got, []byte{0, 128, 255, 255, 255, 255, 128, 0}) {
		t.Errorf("alpha %v", got)
	}
	want := []byte{10, 20, 30, 40, 50, 60, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 40, 50, 60, 10, 20, 30}
	if got := testInflate(t, image.GetData()); !bytes.Equal(got, want) {
		t.Errorf("samples %v", got)
	}
}

func TestPNGImageIDATDataThatIsMoreThanTheRowsIsDecodedAndCompressedAgain(t *testing.T) {
	rows := []byte{0, 1, 2, 3, 4, 5, 6}
	palette := []byte{10, 20, 30, 40, 50, 60}
	for _, c := range []struct {
		name string
		png  []byte
		dict string
	}{
		{"data after the rows", testPNG(2, 1, 8, 2, nil, compressor.Deflate(append(rows, 9, 9, 9))),
			"/ColorSpace /DeviceRGB\n/BitsPerComponent 8\n/Length "},
		{"bytes after the stream", testPNG(2, 1, 8, 2, nil, append(compressor.Deflate(rows), 0)),
			"/ColorSpace /DeviceRGB\n/BitsPerComponent 8\n/Length "},
		{"no checksum", testPNG(2, 1, 8, 2, nil, testDropChecksum(compressor.Deflate(rows))),
			"/ColorSpace /DeviceRGB\n/BitsPerComponent 8\n/Length "},
		{"a palette image", testPNG(2, 1, 8, 3, palette, compressor.Deflate([]byte{0, 1, 0, 0})),
			"/ColorSpace /DeviceRGB\n/BitsPerComponent 8\n/Length "},
	} {
		raw, dict := testPNGDictionaries(t, c.png)
		if !strings.Contains(raw, c.dict) || strings.Contains(raw, "/DecodeParms") ||
			strings.Contains(dict, "/DecodeParms") {
			t.Errorf("%s: %q", c.name, raw)
		}
	}
	png := newPNGImage(bytes.NewReader(testPNG(2, 1, 8, 2, nil, compressor.Deflate(append(rows, 9)))))
	if !bytes.Equal(png.stream, png.GetData()) || png.decodeColors != 0 {
		t.Error("the stream is not the samples")
	}
}

// testDropChecksum returns the zlib stream without its Adler-32 checksum.
func testDropChecksum(stream []byte) []byte {
	return stream[:len(stream)-4]
}

func TestPNGImageAnUnknownFilterTypeOfARowOfIDATDataEmbeddedAsItIsIsRefused(t *testing.T) {
	palette := []byte{10, 20, 30}
	testWant(t, "Invalid PNG filter type 5.",
		testPNGError(testPNG(8, 2, 1, 0, nil, compressor.Deflate([]byte{0, 0xFF, 5, 0x00}))))
	testWant(t, "Invalid PNG filter type 7.",
		testPNGError(testPNG(2, 2, 8, 2, nil, compressor.Deflate([]byte{1, 1, 2, 3, 4, 5, 6, 7, 1, 2, 3, 4, 5, 6}))))
	testWant(t, "Invalid PNG filter type 255.",
		testPNGError(testPNG(4, 1, 2, 3, palette, compressor.Deflate([]byte{255, 0}))))
	testWant(t, "Invalid PNG filter type 5.",
		testPNGError(testPalettePNG(4, 1, 2, palette, []byte{0}, compressor.Deflate([]byte{5, 0}))))
}

func TestPNGImageAnImageWhoseAlphaIsOpaqueInEveryPixelHasNoSoftMask(t *testing.T) {
	// The second row of each image is filtered with Up, so that its alpha is
	// only 255 once the filter is undone.
	rgba := compressor.Deflate([]byte{0, 1, 2, 3, 255, 4, 5, 6, 255, 2, 1, 1, 1, 0, 1, 1, 1, 0})
	grayAlpha := compressor.Deflate([]byte{0, 7, 255, 8, 255, 2, 1, 0, 1, 0})
	palette := []byte{10, 20, 30, 40, 50, 60}
	// Three indexes 0 of 2 bits, and the index 1 in the bits after them.
	indexes := compressor.Deflate([]byte{0, 0x01, 0, 0x01})
	for _, c := range []struct {
		name    string
		png     []byte
		samples []byte
	}{
		{"RGBA", testPNG(2, 2, 8, 6, nil, rgba), []byte{1, 2, 3, 4, 5, 6, 2, 3, 4, 5, 6, 7}},
		{"gray with alpha", testPNG(2, 2, 8, 4, nil, grayAlpha), []byte{7, 8, 8, 9}},
		{"a palette of opaque colors", testPalettePNG(3, 2, 2, palette, []byte{255, 255}, indexes),
			[]byte{10, 20, 30, 10, 20, 30, 10, 20, 30, 10, 20, 30, 10, 20, 30, 10, 20, 30}},
		{"a transparent color that no pixel is", testPalettePNG(3, 2, 2, palette, []byte{255, 0}, indexes),
			[]byte{10, 20, 30, 10, 20, 30, 10, 20, 30, 10, 20, 30, 10, 20, 30, 10, 20, 30}},
	} {
		raw, dict := testPNGDictionaries(t, c.png)
		if strings.Contains(raw, "/SMask") || strings.Contains(dict, "/SMask") {
			t.Errorf("%s: a soft mask", c.name)
		}
		image := newPNGImage(bytes.NewReader(c.png))
		if image.GetAlpha() != nil {
			t.Errorf("%s: alpha", c.name)
		}
		if got := testInflate(t, image.GetData()); !bytes.Equal(got, c.samples) {
			t.Errorf("%s: samples %v", c.name, got)
		}
	}
	// One pixel that is not quite opaque keeps the alpha of all four.
	rgba = compressor.Deflate([]byte{0, 1, 2, 3, 255, 4, 5, 6, 255, 2, 1, 1, 1, 0, 1, 1, 1, 255})
	image := newPNGImage(bytes.NewReader(testPNG(2, 2, 8, 6, nil, rgba)))
	if got := testInflate(t, image.GetAlpha()); !bytes.Equal(got, []byte{255, 255, 255, 254}) {
		t.Errorf("alpha %v", got)
	}
	// An image of alpha 0 in every pixel is transparent, and keeps its alpha.
	grayAlpha = compressor.Deflate([]byte{0, 7, 0, 8, 0})
	image = newPNGImage(bytes.NewReader(testPNG(2, 1, 8, 4, nil, grayAlpha)))
	if got := testInflate(t, image.GetAlpha()); !bytes.Equal(got, []byte{0, 0}) {
		t.Errorf("alpha %v", got)
	}
}

func TestPNGImageAPDFA1DocumentHoldsAPngWithAlphaWhenEveryPixelIsOpaque(t *testing.T) {
	// PDF/A-1 has no soft masks, and an image whose pixels are all opaque
	// needs none; one pixel that is not refuses the image.
	opaque := compressor.Deflate([]byte{0, 1, 2, 3, 255, 4, 5, 6, 255})
	testWant(t, "", testPDFAImageError(t, compliance.PDF_A_1B, testPNG(2, 1, 8, 6, nil, opaque)))
	translucent := compressor.Deflate([]byte{0, 1, 2, 3, 255, 4, 5, 6, 128})
	testWant(t, "The PDF was not completed because of an earlier error: "+
		"A document of PDF_A_1B cannot hold an image with transparency: "+
		"PDF/A-1 has no soft masks, so its images are opaque.",
		testPDFAImageError(t, compliance.PDF_A_1B, testPNG(2, 1, 8, 6, nil, translucent)))
}

// testPNGSampleCases are PNG files whose IDAT data is embedded as it is, each
// with the samples of its rows, the filters of the rows undone.
var testPNGSampleCases = []struct {
	name    string
	png     []byte
	samples []byte
}{
	// Two rows of 9 pixels of 1 bit, the second filtered with Up.
	{"gray of 1 bit", testPNG(9, 2, 1, 0, nil, compressor.Deflate([]byte{0, 0xA5, 0x80, 2, 0xFF, 0x00})),
		[]byte{0xA5, 0x80, 0xA4, 0x80}},
	// Sub, then Paeth.
	{"RGB of 8 bits", testPNG(2, 2, 8, 2, nil, compressor.Deflate([]byte{1, 1, 2, 3, 4, 5, 6, 4, 1, 2, 3, 4, 5, 6})),
		[]byte{1, 2, 3, 5, 7, 9, 2, 4, 6, 9, 12, 15}},
	// The indexes of 2 bits, not the colors, as the stream is /Indexed; Up.
	{"palette of 2 bits", testPNG(4, 2, 2, 3, []byte{10, 20, 30, 40, 50, 60},
		compressor.Deflate([]byte{0, 0x1B, 2, 0xE4})), []byte{0x1B, 0xFF}},
}

// testImageObjects returns the image objects, in the order of their numbers.
func testImageObjects(objects []*PDFobj) []*PDFobj {
	images := make([]*PDFobj, 0)
	for _, obj := range objects {
		if obj.GetValue("/Subtype") == "/Image" {
			images = append(images, obj)
		}
	}
	return images
}

// testPNGSamplesDocument returns a PDF with a page that draws each PNG.
func testPNGSamplesDocument() []byte {
	doc := testNewDoc()
	page := NewPage(doc.pdf, letter.Portrait())
	for _, c := range testPNGSampleCases {
		NewImage(doc.pdf, bytes.NewReader(c.png)).DrawOn(page)
	}
	return doc.complete()
}

func TestPNGImageTheDataOfAnImageEmbeddedAsItIsIsItsSamplesWhenRead(t *testing.T) {
	images := testImageObjects(testRead(t, testPNGSamplesDocument()))
	if len(images) != len(testPNGSampleCases) {
		t.Fatalf("%d images", len(images))
	}
	for i, c := range testPNGSampleCases {
		if images[i].GetValue("/DecodeParms") == "" {
			t.Errorf("%s: no /DecodeParms", c.name)
		}
		if got := images[i].GetData(); !bytes.Equal(got, c.samples) {
			t.Errorf("%s: data %v", c.name, got)
		}
	}
}

func TestPNGImageAnImageCopiedFromAPDFThatWasReadKeepsItsStream(t *testing.T) {
	read := testImageObjects(testRead(t, testPNGSamplesDocument()))
	// An image made from the object, and the page merged whole.
	doc := testNewDoc()
	page := NewPage(doc.pdf, letter.Portrait())
	for _, obj := range read {
		NewImageFromPDFobj(doc.pdf, obj).DrawOn(page)
	}
	merged := testNewDoc()
	if err := merged.pdf.Merge(testRead(t, testPNGSamplesDocument())); err != nil {
		t.Fatal(err)
	}
	for _, pdf := range [][]byte{doc.complete(), merged.complete()} {
		copies := testImageObjects(testRead(t, pdf))
		if len(copies) != len(read) {
			t.Fatalf("%d images", len(copies))
		}
		for i, c := range testPNGSampleCases {
			if !bytes.Equal(copies[i].stream, read[i].stream) ||
				copies[i].GetValue("/DecodeParms") != read[i].GetValue("/DecodeParms") ||
				copies[i].GetValue("/ColorSpace") != read[i].GetValue("/ColorSpace") {
				t.Errorf("%s: the copy is %q", c.name, strings.Join(copies[i].dict, " "))
			}
			if got := copies[i].GetData(); !bytes.Equal(got, c.samples) {
				t.Errorf("%s: data %v", c.name, got)
			}
		}
	}
}

func TestPNGImageTheDataOfEveryPngSuiteImageEmbeddedAsItIsHasNoFilterTypes(t *testing.T) {
	embedded := 0
	for _, row := range testPngSuite {
		name := row.name
		png, err := os.ReadFile(testRepoPath(t, "tests/data/PngSuite/"+name+".PNG"))
		if err != nil {
			t.Fatal(err)
		}
		doc := testNewDoc()
		NewImage(doc.pdf, bytes.NewReader(png)).DrawOn(NewPage(doc.pdf, letter.Portrait()))
		for _, obj := range testImageObjects(testRead(t, doc.complete())) {
			if obj.GetValue("/DecodeParms") == "" {
				continue
			}
			embedded++
			colors := 1
			if row.colorType == 2 {
				colors = 3
			}
			rowLength := (int(row.width)*colors*row.bitDepth + 7) / 8
			if got, want := len(obj.GetData()), int(row.height)*rowLength; got != want {
				t.Errorf("%s: %d bytes of data, want %d", name, got, want)
			}
		}
	}
	if embedded == 0 {
		t.Error("no image embedded as it is")
	}
}

// An image copied from a PDF into an encrypted one is encrypted with it, its
// stream and the palette of its color space, which a reader decrypts back to
// what they were: they were copied as they were, and a viewer found no image
// (review of 11 October 2026, #11).
func TestPNGImageAnImageCopiedIntoAnEncryptedPDFIsEncrypted(t *testing.T) {
	read := testImageObjects(testRead(t, testPNGSamplesDocument()))
	doc := testNewDoc()
	enc, err := NewEncryption(doc.pdf, encryption.NewPasswords(), encryption.NewPermissions())
	if err != nil {
		t.Fatal(err)
	}
	doc.pdf.SetEncryption(enc)
	page := NewPage(doc.pdf, letter.Portrait())
	for _, obj := range read {
		NewImageFromPDFobj(doc.pdf, obj).DrawOn(page)
	}
	pdf := doc.complete()
	objects, err := testNewPDF().ReadWithPassword(pdf, "")
	if err != nil {
		t.Fatal(err)
	}
	copies := testImageObjects(objects)
	if len(copies) != len(read) {
		t.Fatalf("%d images", len(copies))
	}
	palettes := 0
	for i, c := range testPNGSampleCases {
		if !bytes.Equal(copies[i].stream, read[i].stream) {
			t.Errorf("%s: the stream is not the one copied", c.name)
		}
		colorSpace := read[i].GetValue("/ColorSpace")
		if got := copies[i].GetValue("/ColorSpace"); got != colorSpace {
			t.Errorf("%s: /ColorSpace %s, not %s", c.name, got, colorSpace)
		}
		if strings.Contains(colorSpace, "/Indexed") {
			palettes++
			palette := colorSpace[strings.Index(colorSpace, "<")+1 : strings.Index(colorSpace, ">")]
			if strings.Contains(string(pdf), palette) {
				t.Errorf("%s: the palette is in the PDF as it was", c.name)
			}
		}
	}
	if palettes == 0 {
		t.Error("no image of a palette was copied")
	}
}

// An image whose color space refers to another object of the PDF it was read
// from is refused, as the object is not copied with it.
func TestPNGImageAnImageThatRefersToAnotherObjectIsRefused(t *testing.T) {
	obj := newPDFobj()
	obj.dict = []string{"<<", "/Type", "/XObject", "/Subtype", "/Image", "/Width", "1", "/Height", "1",
		"/ColorSpace", "[", "/ICCBased", "5", "0", "R", "]", "/BitsPerComponent", "8", ">>"}
	message, panicked := testPanic(func() { NewImageFromPDFobj(testNewPDF(), obj) })
	if !panicked || !strings.Contains(message, "/ICCBased 5 0 R") {
		t.Errorf("%v: %q", panicked, message)
	}
	obj.dict = []string{"<<", "/Width", "1", "/Height", "1", "/ColorSpace", "5", "0", "R", ">>"}
	if _, panicked := testPanic(func() { NewImageFromPDFobj(testNewPDF(), obj) }); !panicked {
		t.Error("a color space of a reference is copied")
	}
}

// IHDR is the first chunk, and the only IHDR: a tRNS before it was read for a
// gray image, and an RGB image was written with the /Mask of a gray one
// (review of 11 October 2026, #38).
func TestPNGImageTheIHDRChunkIsFirstAndOnce(t *testing.T) {
	ihdr := make([]byte, 13)
	binary.BigEndian.PutUint32(ihdr[0:], 1)
	binary.BigEndian.PutUint32(ihdr[4:], 1)
	ihdr[8] = 8 // RGB of 8 bits
	ihdr[9] = 2
	idat := compressor.Deflate([]byte{0, 7, 7, 7})
	png := func(chunks ...[2]any) []byte {
		var buf bytes.Buffer
		buf.Write([]byte{0x89, 'P', 'N', 'G', '\r', '\n', 0x1A, '\n'})
		for _, chunk := range chunks {
			testPNGChunk(&buf, chunk[0].(string), chunk[1].([]byte))
		}
		return buf.Bytes()
	}
	want := "Invalid PNG: the IHDR chunk must be the first chunk, and only the first."
	trns := [2]any{"tRNS", []byte{0, 7}}
	for name, file := range map[string][]byte{
		"tRNS first": png(trns, [2]any{"IHDR", ihdr}, [2]any{"IDAT", idat}, [2]any{"IEND", []byte{}}),
		"two IHDR": png([2]any{"IHDR", ihdr}, [2]any{"IHDR", ihdr}, [2]any{"IDAT", idat},
			[2]any{"IEND", []byte{}}),
	} {
		if got := testPanicMessage(func() { NewImage(testNewPDF(), bytes.NewReader(file)) }); got != want {
			t.Errorf("%s: %q", name, got)
		}
		// And ImageSize refuses what NewImage refuses (review of 12 October
		// 2026, R28)
		if _, err := ReadImageSize(bytes.NewReader(file)); err == nil || err.Error() != want {
			t.Errorf("%s, ImageSize: %v", name, err)
		}
	}
	// In its place, the tRNS of an RGB image is its three samples.
	file := png([2]any{"IHDR", ihdr}, [2]any{"tRNS", []byte{0, 7, 0, 7, 0, 7}}, [2]any{"IDAT", idat},
		[2]any{"IEND", []byte{}})
	if message, panicked := testPanic(func() { NewImage(testNewPDF(), bytes.NewReader(file)) }); panicked {
		t.Error(message)
	}
}

// An image copied from a PDF that was read keeps its soft mask, the alpha of
// a PNG, an image of its own copied with it, and its color key mask: both were
// left out, and a logo on a transparent background was drawn on a solid box
// (22 October 2026).
func TestPNGImageAnImageCopiedFromAPDFThatWasReadKeepsItsMasks(t *testing.T) {
	doc := testNewDoc()
	page := NewPage(doc.pdf, letter.Portrait())
	for _, name := range []string{"BASN6A08", "TBRN2C08"} {
		png, err := os.ReadFile(testRepoPath(t, "tests/data/PngSuite/"+name+".PNG"))
		if err != nil {
			t.Fatal(err)
		}
		NewImage(doc.pdf, bytes.NewReader(png)).DrawOn(page)
	}
	read := testRead(t, doc.complete())
	// The images drawn, not their soft masks
	var drawn []*PDFobj
	for _, obj := range testImageObjects(read) {
		if obj.GetValue("/ColorSpace") != "/DeviceGray" {
			drawn = append(drawn, obj)
		}
	}
	if len(drawn) != 2 || drawn[0].GetValue("/SMask") == "" || drawn[1].GetValue("/Mask") == "" {
		t.Fatalf("the PNGs are not drawn with an /SMask and a /Mask: %d images", len(drawn))
	}
	numbered := make(map[int]*PDFobj)
	for _, obj := range read {
		numbered[obj.number] = obj
	}

	for _, encrypted := range []bool{false, true} {
		copied := testNewDoc()
		if encrypted {
			enc, err := NewEncryption(copied.pdf, encryption.NewPasswords(), encryption.NewPermissions())
			if err != nil {
				t.Fatal(err)
			}
			copied.pdf.SetEncryption(enc)
		}
		page = NewPage(copied.pdf, letter.Portrait())
		for _, obj := range drawn {
			NewImageFromPDFobj(copied.pdf, obj).DrawOn(page)
		}
		objects, err := testNewPDF().ReadWithPassword(copied.complete(), "")
		if err != nil {
			t.Fatal(err)
		}
		copies := make(map[int]*PDFobj)
		for _, obj := range objects {
			copies[obj.number] = obj
		}
		var images []*PDFobj
		for _, obj := range testImageObjects(objects) {
			if obj.GetValue("/ColorSpace") != "/DeviceGray" {
				images = append(images, obj)
			}
		}
		if len(images) != 2 {
			t.Fatalf("encrypted %v: %d images", encrypted, len(images))
		}
		softMask := copies[images[0].getObjectNumbers("/SMask")[0]]
		alpha := numbered[drawn[0].getObjectNumbers("/SMask")[0]]
		if softMask == nil || !bytes.Equal(softMask.GetData(), alpha.GetData()) {
			t.Errorf("encrypted %v: the soft mask is not the one copied", encrypted)
		}
		if got, want := images[1].GetValue("/Mask"), drawn[1].GetValue("/Mask"); got != want {
			t.Errorf("encrypted %v: /Mask %s, not %s", encrypted, got, want)
		}
	}
}

// The mask of an image that was not read from a PDF, which has no other
// objects to copy it from, is refused, as a color space that refers to one is.
func TestPNGImageAMaskThatCannotBeCopiedIsRefused(t *testing.T) {
	obj := newPDFobj()
	obj.dict = []string{"<<", "/Width", "1", "/Height", "1", "/SMask", "5", "0", "R", ">>"}
	message, panicked := testPanic(func() { NewImageFromPDFobj(testNewPDF(), obj) })
	if !panicked || !strings.Contains(message, "/SMask 5 0 R") {
		t.Errorf("%v: %q", panicked, message)
	}
}

// An image copied from a PDF that was read keeps its stencil mask, a /Mask
// that refers to an image of one bit with /ImageMask true, copied with it as
// its soft mask is: only the soft mask and the color key mask were tested
// (the review of 28 October 2026). PDFjet draws no image with a stencil
// mask, so the PDF read is one of two PNGs of 32 by 32 pixels, its objects
// edited after they were read: the gray image of one bit made the stencil
// mask of the color one.
func TestPNGImageAnImageCopiedFromAPDFThatWasReadKeepsItsStencilMask(t *testing.T) {
	doc := testNewDoc()
	page := NewPage(doc.pdf, letter.Portrait())
	for _, name := range []string{"BASN2C08", "BASN0G01"} {
		png, err := os.ReadFile(testRepoPath(t, "tests/data/PngSuite/"+name+".PNG"))
		if err != nil {
			t.Fatal(err)
		}
		NewImage(doc.pdf, bytes.NewReader(png)).DrawOn(page)
	}
	read := testImageObjects(testRead(t, doc.complete()))
	if len(read) != 2 {
		t.Fatalf("%d images", len(read))
	}
	drawn, stencil := read[0], read[1]
	i := slices.Index(stencil.dict, "/ColorSpace")
	if i == -1 || stencil.dict[i+1] != "/DeviceGray" || stencil.GetValue("/BitsPerComponent") != "1" {
		t.Fatalf("the second image is not gray of one bit: %q", strings.Join(stencil.dict, " "))
	}
	stencil.dict[i], stencil.dict[i+1] = "/ImageMask", "true"
	open := slices.Index(drawn.dict, "<<")
	drawn.dict = slices.Insert(drawn.dict, open+1, "/Mask", strconv.Itoa(stencil.number), "0", "R")

	for _, encrypted := range []bool{false, true} {
		copied := testNewDoc()
		if encrypted {
			enc, err := NewEncryption(copied.pdf, encryption.NewPasswords(), encryption.NewPermissions())
			if err != nil {
				t.Fatal(err)
			}
			copied.pdf.SetEncryption(enc)
		}
		NewImageFromPDFobj(copied.pdf, drawn).DrawOn(NewPage(copied.pdf, letter.Portrait()))
		objects, err := testNewPDF().ReadWithPassword(copied.complete(), "")
		if err != nil {
			t.Fatal(err)
		}
		copies := make(map[int]*PDFobj)
		for _, obj := range objects {
			copies[obj.number] = obj
		}
		var image *PDFobj
		for _, obj := range testImageObjects(objects) {
			if obj.GetValue("/ImageMask") == "" {
				image = obj
			}
		}
		if image == nil {
			t.Fatalf("encrypted %v: the image is not copied", encrypted)
		}
		tokens := image.valueTokens("/Mask")
		if len(tokens) != 3 || tokens[2] != "R" {
			t.Fatalf("encrypted %v: /Mask %q", encrypted, strings.Join(tokens, " "))
		}
		mask := copies[image.getObjectNumbers("/Mask")[0]]
		if mask == nil || mask.GetValue("/Subtype") != "/Image" || mask.GetValue("/ImageMask") != "true" ||
			mask.GetValue("/ColorSpace") != "" || mask.GetValue("/Width") != "32" {
			t.Fatalf("encrypted %v: the stencil mask is not the one copied", encrypted)
		}
		if !bytes.Equal(mask.stream, stencil.stream) {
			t.Errorf("encrypted %v: the stream of the stencil mask is not the one copied", encrypted)
		}
		if got, want := mask.GetValue("/DecodeParms"), stencil.GetValue("/DecodeParms"); got != want {
			t.Errorf("encrypted %v: /DecodeParms %s, not %s", encrypted, got, want)
		}
	}
}

// The soft mask of an image copied from a PDF that was read keeps its /Matte,
// the color the image was blended with (the review of 28 October 2026).
// PDFjet writes no /Matte, so the soft mask of a PNG with alpha has one
// added after it was read.
func TestPNGImageTheSoftMaskOfACopiedImageKeepsItsMatte(t *testing.T) {
	png, err := os.ReadFile(testRepoPath(t, "tests/data/PngSuite/BASN6A08.PNG"))
	if err != nil {
		t.Fatal(err)
	}
	doc := testNewDoc()
	NewImage(doc.pdf, bytes.NewReader(png)).DrawOn(NewPage(doc.pdf, letter.Portrait()))
	var drawn *PDFobj
	for _, obj := range testImageObjects(testRead(t, doc.complete())) {
		if obj.GetValue("/SMask") != "" {
			drawn = obj
		}
	}
	if drawn == nil {
		t.Fatal("the PNG is not drawn with an /SMask")
	}
	softMask := drawn.readObjects[drawn.getObjectNumbers("/SMask")[0]]
	open := slices.Index(softMask.dict, "<<")
	softMask.dict = slices.Insert(softMask.dict, open+1, "/Matte", "[", "1", "1", "1", "]")

	copied := testNewDoc()
	NewImageFromPDFobj(copied.pdf, drawn).DrawOn(NewPage(copied.pdf, letter.Portrait()))
	objects := testRead(t, copied.complete())
	copies := make(map[int]*PDFobj)
	for _, obj := range objects {
		copies[obj.number] = obj
	}
	var image *PDFobj
	for _, obj := range testImageObjects(objects) {
		if obj.GetValue("/SMask") != "" {
			image = obj
		}
	}
	if image == nil {
		t.Fatal("the copy has no /SMask")
	}
	mask := copies[image.getObjectNumbers("/SMask")[0]]
	if got := mask.GetValue("/Matte"); got != "[ 1 1 1 ]" {
		t.Errorf("/Matte %q", got)
	}
	if !bytes.Equal(mask.stream, softMask.stream) {
		t.Error("the stream of the soft mask is not the one copied")
	}
}

// A PNG whose header claims rows of tens of millions of pixels over a few
// bytes of image data fails as data shorter than the image, and takes memory
// for the data it has, not for the rows it claims: fuzzing found 88 bytes that
// took 1.2 GB.
func TestPNGImageAWideHeaderOverLittleDataTakesLittleMemory(t *testing.T) {
	idat := compressor.Deflate([]byte{0})
	for _, png := range [][]byte{
		testPNG(60_000_000, 1, 8, 0, nil, idat),             // Gray, its IDAT embedded
		testPNG(20_000_000, 2, 8, 6, nil, idat),             // RGB and alpha, decoded
		testPNG(50_000_000, 1, 8, 3, make([]byte, 6), idat), // Palette, decoded
	} {
		var before, after runtime.MemStats
		runtime.ReadMemStats(&before)
		testWant(t, "The PNG image data is shorter than the image.", testPNGError(png))
		runtime.ReadMemStats(&after)
		if allocated := after.TotalAlloc - before.TotalAlloc; allocated > 16<<20 {
			t.Errorf("%d bytes allocated", allocated)
		}
	}
}
