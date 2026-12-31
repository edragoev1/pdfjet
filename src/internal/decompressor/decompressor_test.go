// decompressor_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package decompressor

import (
	"bytes"
	"compress/flate"
	"compress/zlib"
	"encoding/hex"
	"math/rand"
	"testing"

	"github.com/edragoev1/pdfjet/v9/src/internal/compressor"
)

// The stream filters and predictors that reading a PDF needs, and the compressor.

func testEqual(t *testing.T, name string, want, got []byte) {
	t.Helper()
	if !bytes.Equal(want, got) {
		t.Errorf("%s: want %v, got %v", name, want, got)
	}
}

func TestDecompressorLzwDecodesTheExampleOfTheStandard(t *testing.T) {
	// ISO 32000-1, 7.4.4.2: the encoding of "-----A---B".
	encoded := []byte{0x80, 0x0B, 0x60, 0x50, 0x22, 0x0C, 0x0C, 0x85, 0x01}
	decoded, err := LZWDecode(encoded)
	if err != nil {
		t.Fatal(err)
	}
	testEqual(t, "lzw", []byte("-----A---B"), decoded)
}

func TestDecompressorAsciiHexDecodeSkipsWhitespaceAndStopsAtTheEndMarker(t *testing.T) {
	testEqual(t, "hex", []byte("Hello"), ASCIIHexDecode([]byte("48 65 6C6C6F>")))
}

func TestDecompressorAsciiHexDecodeReadsAMissingLastDigitAsZero(t *testing.T) {
	testEqual(t, "hex", []byte{0x70}, ASCIIHexDecode([]byte("7>")))
}

func TestDecompressorAscii85DecodesWithAndWithoutThePrefix(t *testing.T) {
	// base64.a85encode(b"Hello world") in Python.
	testEqual(t, "without prefix", []byte("Hello world"), ASCII85Decode([]byte("87cURD]j7BEbo7~>")))
	testEqual(t, "with prefix", []byte("Hello world"), ASCII85Decode([]byte("<~87cURD]j7BEbo7~>")))
}

func TestDecompressorAscii85DecodesZAsFourZeroBytesAndAPartialLastGroup(t *testing.T) {
	testEqual(t, "z", []byte{0, 0, 0, 0}, ASCII85Decode([]byte("z~>")))
	testEqual(t, "z and partial", []byte{0, 0, 0, 0, 'a', 'b'}, ASCII85Decode([]byte("z@:B~>")))
}

// ASCII85 stops as soon as it decodes to more than its limit, as the other
// filters do (review of 12 October 2026, R7).
func TestDecompressorASCII85StopsAtItsLimit(t *testing.T) {
	zs := bytes.Repeat([]byte("z"), 1<<20)
	if _, err := ASCII85DecodeWithMaxLength(zs, 100); err == nil ||
		err.Error() != "ASCII85 data decodes to more than 100 bytes" {
		t.Errorf("%v", err)
	}
	if decoded, err := ASCII85DecodeWithMaxLength(zs[:25], 100); err != nil || len(decoded) != 100 {
		t.Errorf("%d bytes, %v", len(decoded), err)
	}
}

func TestDecompressorRunLengthDecodeCopiesLiteralsAndRepeatsRuns(t *testing.T) {
	decoded, err := RunLengthDecode([]byte{2, 'a', 'b', 'c', 254, 'x', 128})
	if err != nil {
		t.Fatal(err)
	}
	testEqual(t, "run length", []byte("abcxxx"), decoded)
}

func TestDecompressorPngPredictorsUndoEachRowFilter(t *testing.T) {
	// Each row is the filter type and three one byte samples.
	testEqual(t, "sub", []byte{1, 2, 3}, ApplyPredictor([]byte{1, 1, 1, 1}, 11, 1, 8, 3))
	testEqual(t, "up", []byte{1, 2, 3, 2, 3, 4}, ApplyPredictor([]byte{0, 1, 2, 3, 2, 1, 1, 1}, 12, 1, 8, 3))
	testEqual(t, "average", []byte{2, 5, 8}, ApplyPredictor([]byte{3, 2, 4, 6}, 13, 1, 8, 3))
	testEqual(t, "paeth", []byte{1, 2, 3}, ApplyPredictor([]byte{4, 1, 1, 1}, 14, 1, 8, 3))
}

func TestDecompressorTiffPredictorAddsTheSampleToTheLeft(t *testing.T) {
	testEqual(t, "tiff", []byte{1, 2, 3, 5, 5, 5}, ApplyPredictor([]byte{1, 1, 1, 5, 0, 0}, 2, 1, 8, 3))
}

func TestDecompressorPredictorOneAndInvalidParametersLeaveTheDataAsItIs(t *testing.T) {
	data := []byte{9, 8, 7}
	testEqual(t, "predictor 1", data, ApplyPredictor(data, 1, 1, 8, 3))
	testEqual(t, "no colors", data, ApplyPredictor(data, 12, 0, 8, 3))
}

func TestDecompressorInflateUndoesDeflate(t *testing.T) {
	data := make([]byte, 100000)
	rand.New(rand.NewSource(42)).Read(data)
	for i := 50000; i < 90000; i++ {
		data[i] = 'x'
	}
	inflated, err := Inflate(compressor.Deflate(data))
	if err != nil {
		t.Fatal(err)
	}
	testEqual(t, "round trip", data, inflated)
}

func TestDecompressorInflateRejectsATruncatedStream(t *testing.T) {
	deflated := compressor.Deflate([]byte("hello hello hello hello"))
	if _, err := Inflate(deflated[:6]); err == nil {
		t.Error("no error")
	}
}

func TestDecompressorInflateIgnoresBytesAfterTheEndOfAStream(t *testing.T) {
	data := []byte("hello hello hello hello")
	padded := append(compressor.Deflate(data), '\r', '\n', 0x42)
	inflated, err := Inflate(padded)
	if err != nil || !bytes.Equal(data, inflated) {
		t.Errorf("inflated %q, error %v", inflated, err)
	}
}

func TestDecompressorInflateRejectsEveryTruncationOfAStream(t *testing.T) {
	data := make([]byte, 2000)
	rand.New(rand.NewSource(3)).Read(data[:1000])
	for i := 1000; i < 2000; i++ {
		data[i] = 'a'
	}
	deflated := compressor.Deflate(data)
	inflated, err := Inflate(deflated)
	if err != nil || !bytes.Equal(data, inflated) {
		t.Fatalf("round trip: %v", err)
	}
	// The last 4 bytes are the Adler-32 checksum, which is checked too.
	for length := 0; length < len(deflated); length++ {
		if _, err := Inflate(deflated[:length]); err == nil {
			t.Errorf("length %d: no error", length)
		}
	}
}

func TestDecompressorInflateStreamTakesACutChecksumAndNoOtherCut(t *testing.T) {
	data := bytes.Repeat([]byte("Some text of a page. "), 40)
	deflated := compressor.Deflate(data)
	for cut := 1; cut <= 4; cut++ {
		inflated, err := InflateStream(deflated[:len(deflated)-cut], MaxDecodedLength)
		if err != nil || !bytes.Equal(data, inflated) {
			t.Errorf("cut %d: %v", cut, err)
		}
	}
	if _, err := InflateStream(deflated[:len(deflated)-5], MaxDecodedLength); err == nil {
		t.Error("cut in the Deflate data: no error")
	}
	wrongChecksum := append([]byte(nil), deflated[:len(deflated)-2]...)
	wrongChecksum[len(wrongChecksum)-1] ^= 1
	if _, err := InflateStream(wrongChecksum, MaxDecodedLength); err == nil {
		t.Error("a wrong part of the checksum: no error")
	}
	if _, err := InflateStream(deflated[:len(deflated)-4], len(data)-1); err == nil {
		t.Error("over the limit: no error")
	}
}

func TestDecompressorInflateRejectsAWrongChecksumOrHeader(t *testing.T) {
	deflated := compressor.Deflate([]byte("PDFjet PDFjet PDFjet"))
	wrongChecksum := append([]byte(nil), deflated...)
	wrongChecksum[len(wrongChecksum)-1] ^= 1
	wrongMethod := append([]byte(nil), deflated...)
	wrongMethod[0] = 0x77 // Method 7, and the check no longer fits
	wrongCheck := append([]byte(nil), deflated...)
	wrongCheck[1] ^= 1
	for _, data := range [][]byte{wrongChecksum, wrongMethod, wrongCheck} {
		if _, err := Inflate(data); err == nil {
			t.Errorf("% x: no error", data[:2])
		}
	}
}

func TestDecompressorInflatePrefixWithItsBytesNeedsNoChecksum(t *testing.T) {
	data := []byte("PDFjet PDFjet PDFjet")
	deflated := compressor.Deflate(data)
	deflated[len(deflated)-1] ^= 1
	if prefix, err := InflatePrefix(deflated, 5); err != nil || !bytes.Equal(prefix, data[:5]) {
		t.Errorf("prefix %q, error %v", prefix, err)
	}
	// All the bytes, and the checksum wrong or cut off.
	for _, stream := range [][]byte{deflated, deflated[:len(deflated)-4]} {
		if prefix, err := InflatePrefix(stream, len(data)); err != nil || !bytes.Equal(prefix, data) {
			t.Errorf("prefix %q, error %v", prefix, err)
		}
	}
	if _, err := InflatePrefix(deflated, 100); err == nil {
		t.Error("the whole stream with a wrong checksum: no error")
	}
}

func TestDecompressorTheDecodedLengthLimitIs256MiB(t *testing.T) {
	if MaxDecodedLength != 256*1024*1024 {
		t.Errorf("MaxDecodedLength %d", MaxDecodedLength)
	}
}

func TestDecompressorInflateRejectsDataThatDecodesToMoreThanTheLimit(t *testing.T) {
	deflated := compressor.Deflate(make([]byte, 1000))
	if data, err := inflateWithMaxLength(deflated, 1000); err != nil || len(data) != 1000 {
		t.Errorf("decoded %d bytes, error %v", len(data), err)
	}
	_, err := inflateWithMaxLength(deflated, 999)
	if err == nil || err.Error() != "Flate data decodes to more than 999 bytes" {
		t.Errorf("error %v", err)
	}
}

func TestDecompressorInflatePrefixReadsNoSymbolPastTheBytesItNeeds(t *testing.T) {
	// A zlib stream of one block of fixed codes that is cut short: it gives
	// 80 bytes and then ends in the middle of the symbol after them. The
	// prefix of those 80 bytes is there, and one of 81 bytes is not.
	data := append([]byte{0x78, 0x9C, 0x32}, bytes.Repeat([]byte{0x30}, 80)...)
	decoded, err := InflatePrefix(data, 80)
	if err != nil {
		t.Fatal(err)
	}
	testEqual(t, "prefix", bytes.Repeat([]byte("0"), 80), decoded)
	if _, err := InflatePrefix(data, 81); err == nil {
		t.Error("a prefix of more bytes than the stream gives does not fail")
	}
	if _, err := Inflate(data); err == nil {
		t.Error("a stream that is cut short does not fail")
	}
}

func TestDecompressorInflatePrefixReturnsTheFirstBytesAndIgnoresTheRest(t *testing.T) {
	data := []byte("hello hello hello hello")
	deflated := compressor.Deflate(data)
	prefix, err := InflatePrefix(deflated, 5)
	if err != nil {
		t.Fatal(err)
	}
	testEqual(t, "prefix", data[:5], prefix)
	all, err := InflatePrefix(deflated, 100)
	if err != nil {
		t.Fatal(err)
	}
	testEqual(t, "all", data, all)
	if _, err := InflatePrefix(deflated[:6], 20); err == nil {
		t.Error("no error for a truncated stream")
	}
}

func TestDecompressorLzwDecodeRejectsDataThatDecodesToMoreThanTheLimit(t *testing.T) {
	encoded := []byte{0x80, 0x0B, 0x60, 0x50, 0x22, 0x0C, 0x0C, 0x85, 0x01}
	if data, err := lzwDecodeWithMaxLength(encoded, 10); err != nil || len(data) != 10 {
		t.Errorf("decoded %d bytes, error %v", len(data), err)
	}
	_, err := lzwDecodeWithMaxLength(encoded, 9)
	if err == nil || err.Error() != "LZW data decodes to more than 9 bytes" {
		t.Errorf("error %v", err)
	}
}

func TestDecompressorRunLengthDecodeRejectsDataThatDecodesToMoreThanTheLimit(t *testing.T) {
	encoded := []byte{2, 'a', 'b', 'c', 254, 'x', 128}
	if data, err := RunLengthDecodeWithMaxLength(encoded, 6); err != nil || len(data) != 6 {
		t.Errorf("decoded %d bytes, error %v", len(data), err)
	}
	_, err := RunLengthDecodeWithMaxLength(encoded, 5)
	if err == nil || err.Error() != "RunLength data decodes to more than 5 bytes" {
		t.Errorf("error %v", err)
	}
}

// A zlib stream that inflates to no bytes, of whatever length: Go 1.27
// writes it in 8 bytes, as Java does, and Go 1.26 in 11, with an empty
// stored block.
func TestDecompressorDeflateOfNoBytesIsAnEmptyZlibStream(t *testing.T) {
	deflated := compressor.Deflate([]byte{})
	if len(deflated) < 8 || deflated[0] != 0x78 {
		t.Errorf("deflated %v", deflated)
	}
	if inflated, err := Inflate(deflated); err != nil || len(inflated) != 0 {
		t.Errorf("inflated %v, error %v", inflated, err)
	}
}

func TestDecompressorInflateAcceptsAnEmptyStream(t *testing.T) {
	inflated, err := Inflate(compressor.Deflate([]byte{}))
	if err != nil || len(inflated) != 0 {
		t.Errorf("inflated %v, error %v", inflated, err)
	}
}

func TestDecompressorInflateExactIsAStreamOfTheBytesAndNothingMore(t *testing.T) {
	data := []byte("PDFjet PDFjet PDFjet")
	deflated := compressor.Deflate(data)
	wrongChecksum := append([]byte(nil), deflated...)
	wrongChecksum[len(wrongChecksum)-1] ^= 1
	cases := []struct {
		name   string
		stream []byte
		length int
		exact  bool
	}{
		{"the whole stream", deflated, len(data), true},
		{"fewer bytes than it decodes to", deflated, len(data) - 1, false},
		{"a byte after its end", append(append([]byte(nil), deflated...), 0), len(data), false},
		{"a wrong checksum", wrongChecksum, len(data), false},
		{"no checksum", deflated[:len(deflated)-4], len(data), false},
		{"part of the checksum", deflated[:len(deflated)-1], len(data), false},
	}
	for _, c := range cases {
		prefix, exact, err := InflateExact(c.stream, c.length)
		if err != nil || !bytes.Equal(prefix, data[:c.length]) || exact != c.exact {
			t.Errorf("%s: prefix %q, exact %v, error %v", c.name, prefix, exact, err)
		}
	}
}

func TestInflatePrefixRefusesDeflateDataZlibRefusesBeforeTheBytes(t *testing.T) {
	// The image data of two PNGs of the fuzz corpus, which Go drew and the
	// JDK, .NET and Swift refused (8 October 2026): a dynamic block whose
	// code has no end of block, and a stored block whose length is not the
	// complement of its check. compress/flate reads the bytes of the image
	// before it needs the end of the block; puff, as zlib, refuses the block.
	for _, c := range []struct {
		data   string
		length int
	}{
		{"789cedd0310ac0300c43512a3021f7bfa06fa221ced42e4b41cb1f3478307ae87924423231303130373030303030303030303030303030303030303030303030303030303030303030303030303030303030303030", 3 * (1 + 144*4)},
		{"789c62306130002030303030", 2 * 2},
	} {
		data, _ := hex.DecodeString(c.data)
		if _, err := InflatePrefix(data, c.length); err == nil {
			t.Errorf("%s...: no error", c.data[:16])
		}
		if _, _, err := InflateExact(data, c.length); err == nil {
			t.Errorf("%s...: no error from InflateExact", c.data[:16])
		}
	}
	// Valid data, of every kind of block, still gives its bytes.
	for _, level := range []int{0, 1, 9} {
		want := bytes.Repeat([]byte("PDFjet makes PDFs. "), 400)
		var b bytes.Buffer
		w, _ := zlib.NewWriterLevel(&b, level)
		w.Write(want)
		w.Close()
		got, err := InflatePrefix(b.Bytes(), 1000)
		if err != nil || !bytes.Equal(got, want[:1000]) {
			t.Errorf("level %d: %v", level, err)
		}
	}
}

func TestDecompressorInflatePrefixChecksAfterTheBytesWhatZlibChecks(t *testing.T) {
	// zlib, and so the JDK and .NET, decodes on after the bytes it was asked
	// for as far as it can without writing another byte: it refuses an
	// invalid block type or symbol there, and stops at a length/distance
	// pair, whose distance it checks only as it copies (review of 16
	// November 2026). Each stream is a block of fixed codes with "ABCD".
	stored := append([]byte{0x78, 0x01, 0x00, 0x64, 0x00, 0x9B, 0xFF}, bytes.Repeat([]byte("A"), 50)...)
	for _, c := range []struct {
		name   string
		data   []byte
		length int
		want   []byte
	}{
		{"an invalid block type after it", []byte{0x78, 0x01, 0x72, 0x74, 0x72, 0x76, 0x01, 0x1C}, 4, nil},
		{"an invalid symbol after it", []byte{0x78, 0x01, 0x73, 0x74, 0x72, 0x76, 0x19, 0x03, 0x00}, 4, nil},
		{"a distance too far back after it", []byte{0x78, 0x01, 0x73, 0x74, 0x72, 0x76, 0x01, 0xDA, 0x01, 0x00}, 4,
			[]byte("ABCD")},
		{"a stored block of 100 bytes cut at 50", stored, 10, bytes.Repeat([]byte("A"), 10)},
	} {
		prefix, err := InflatePrefix(c.data, c.length)
		if (err == nil) != (c.want != nil) || !bytes.Equal(prefix, c.want) {
			t.Errorf("%s: prefix %q, error %v", c.name, prefix, err)
		}
		prefix, exact, err := InflateExact(c.data, c.length)
		if (err == nil) != (c.want != nil) || !bytes.Equal(prefix, c.want) || exact {
			t.Errorf("%s: InflateExact %q, exact %v, error %v", c.name, prefix, exact, err)
		}
	}
}

// A dynamic block whose literal/length code is incomplete may have one code
// only if it is one bit long (puff.c, zlib); the end of block alone, two bits
// long, was taken by puffCheck, which zlib refuses ("invalid literal/lengths
// set"), as Swift does.
func TestPuffCheckRefusesAnIncompleteCodeOfOneSymbolLongerThanOneBit(t *testing.T) {
	raw := []byte{0x05, 0x80, 0x81, 0x08, 0x00, 0x00, 0x00, 0x80, 0xfc, 0xad, 0x0f}
	if err := puffCheck(raw, 1); err != errPuffInvalid {
		t.Errorf("%v, not errPuffInvalid", err)
	}
}

// The check reads ahead of the bits it takes: a stored block after a
// compressed one starts at the next whole byte, and codes longer than the
// table are found bit by bit.
func TestPuffCheckReadsStoredBlocksAfterOthersAndLongCodes(t *testing.T) {
	// The counts of the 20 bytes are Fibonacci numbers, so the longest codes
	// are of 15 bits
	var data []byte
	for i, a, b := 0, 1, 1; i < 20; i, a, b = i+1, b, a+b {
		data = append(data, bytes.Repeat([]byte{byte(i * 11)}, a)...)
	}
	rand.New(rand.NewSource(1)).Shuffle(len(data), func(i, j int) { data[i], data[j] = data[j], data[i] })
	var raw bytes.Buffer
	for range 3 {
		w, err := flate.NewWriter(&raw, flate.HuffmanOnly)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := w.Write(data); err != nil {
			t.Fatal(err)
		}
		// Flush ends with an empty stored block
		if err := w.Flush(); err != nil {
			t.Fatal(err)
		}
	}
	whole := raw.Bytes()
	length := 3 * len(data)
	if err := puffCheck(whole, length); err != nil {
		t.Error(err)
	}
	// The complement of the length of the last stored block is wrong
	whole[len(whole)-1] ^= 1
	if err := puffCheck(whole, length); err != errPuffInvalid {
		t.Errorf("a wrong stored block: %v", err)
	}
	if err := puffCheck(whole, length-1); err != nil {
		t.Errorf("a wrong stored block after the bytes: %v", err)
	}
}
