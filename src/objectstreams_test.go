// objectstreams_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bytes"
	"encoding/hex"
	"fmt"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/encryption"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// The structure elements of a compressed document packed in object streams,
// and its cross-reference table a stream (objectstreams.go): read back, the
// same elements as the same document written plain; more than one object
// stream for a long table; plain in PDF/A-1 and uncompressed; and in an
// encrypted document, the strings of the packed elements readable once it is
// opened, the object stream encrypted, not each string in it.

// testPackedDoc writes a tagged document of a line in French and a table of
// 150 rows, more than 400 elements, with its elements packed or not.
func testPackedDoc(t *testing.T, level compliance.Compliance, packed, compressed bool) []byte {
	t.Helper()
	doc := testNewDoc()
	doc.pdf.objectStreamsOff = !packed
	doc.pdf.SetCompliance(level)
	doc.pdf.SetTitle("Packed")
	doc.pdf.SetCompression(compressed)
	font := testPlexSans(doc.pdf)
	page := NewPage(doc.pdf, letter.Portrait())
	NewTextLine(font, "Une ligne").SetLanguage("fr-CA").SetLocation(50, 40).DrawOn(page)
	data := [][]*Cell{{NewCell(font, "Name"), NewCell(font, "Value")}}
	for i := range 150 {
		data = append(data, []*Cell{NewCell(font, fmt.Sprintf("Row %d", i)), NewCell(font, strconv.Itoa(7*i))})
	}
	table := NewTable().SetTableData(data, 1)
	table.SetLocation(50, 60)
	for {
		table.DrawOn(page)
		if !table.hasMoreData() {
			break
		}
		page = NewPage(doc.pdf, letter.Portrait())
	}
	return doc.complete()
}

// testElementsRead returns the structure elements of a PDF read, each its
// tokens after "N 0 obj", with each reference written as what it is to: the
// element's structure type, or the page's place among the pages; sorted.
// The numbers of the objects are not the same packed and plain: an object
// stream takes a number.
func testElementsRead(t *testing.T, pdf []byte, password string) [][]string {
	t.Helper()
	objects, err := testNewPDF().ReadWithPassword(pdf, password)
	if err != nil {
		t.Fatal(err)
	}
	dicts := map[int][]string{}
	pages := []int{}
	for _, obj := range objects {
		d := obj.GetDict()
		if len(d) < 4 || obj.stream != nil {
			continue
		}
		tokens := slices.DeleteFunc(slices.Clone(d[3:]), func(s string) bool { return s == "endobj" })
		dicts[obj.GetNumber()] = tokens
		if obj.GetValue("/Type") == "/Page" {
			pages = append(pages, obj.GetNumber())
		}
	}
	slices.Sort(pages)
	what := func(n int) string {
		if i := slices.Index(pages, n); i >= 0 {
			return "page " + strconv.Itoa(i)
		}
		if d, ok := dicts[n]; ok && len(d) > 2 && d[1] == "/S" {
			return d[2]
		}
		return "object"
	}
	var all [][]string
	for _, d := range dicts {
		if len(d) < 3 || d[1] != "/S" {
			continue
		}
		var out []string
		for i := 0; i < len(d); i++ {
			if n, err := strconv.Atoi(d[i]); err == nil && i+2 < len(d) && d[i+1] == "0" && d[i+2] == "R" {
				out = append(out, what(n))
				i += 2
				continue
			}
			out = append(out, d[i])
		}
		all = append(all, out)
	}
	slices.SortFunc(all, func(a, b []string) int { return slices.Compare(a, b) })
	return all
}

func TestObjectStreamsHoldTheElementsWrittenPlain(t *testing.T) {
	packed := testPackedDoc(t, compliance.PDF_A_3A_UA_1, true, true)
	plain := testPackedDoc(t, compliance.PDF_A_3A_UA_1, false, true)
	if n := bytes.Count(packed, []byte("/Type /ObjStm")); n < 2 {
		t.Errorf("%d object streams: more than 200 elements are more than one", n)
	}
	if bytes.Count(packed, []byte("/Type /XRef")) != 1 || bytes.Contains(packed, []byte("\nxref\n")) {
		t.Error("not a cross-reference stream and no table")
	}
	if bytes.Contains(plain, []byte("/Type /ObjStm")) || bytes.Contains(plain, []byte("/Type /XRef")) {
		t.Error("the plain document has an object stream")
	}
	if 2*len(packed) > len(plain) {
		t.Errorf("%d bytes packed, %d plain", len(packed), len(plain))
	}
	a, b := testElementsRead(t, packed, ""), testElementsRead(t, plain, "")
	if len(b) < 400 || len(a) != len(b) {
		t.Fatalf("%d elements packed, %d plain", len(a), len(b))
	}
	for i := range a {
		if !slices.Equal(a[i], b[i]) {
			t.Fatalf("element %d:\n%v\n%v", i, a[i], b[i])
		}
	}
}

func TestObjectStreamsNoneInPDFA1NorUncompressed(t *testing.T) {
	testAllowCoreFonts(t)
	for _, pdf := range [][]byte{
		testPackedDoc(t, compliance.PDF_A_1A, true, true),
		testPackedDoc(t, compliance.PDF_UA_1, true, false),
	} {
		if bytes.Contains(pdf, []byte("/Type /ObjStm")) || !bytes.Contains(pdf, []byte("\nxref\n")) {
			t.Error("PDF/A-1 or an uncompressed document has an object stream")
		}
	}
}

func TestObjectStreamsAnEncryptedPDFEncryptsTheStreamNotItsStrings(t *testing.T) {
	doc := testNewDoc()
	doc.pdf.objectStreamsOff = false
	doc.pdf.SetCompliance(compliance.PDF_UA_1)
	doc.pdf.SetTitle("Encrypted and packed")
	enc, err := NewEncryption(doc.pdf, encryption.NewPasswords().SetUserPassword("user").SetOwnerPassword("owner"),
		encryption.NewPermissions().Grant(encryption.Print))
	if err != nil {
		t.Fatal(err)
	}
	doc.pdf.SetEncryption(enc)
	page := NewPage(doc.pdf, letter.Portrait())
	NewTextLine(testPlexSans(doc.pdf), "Bonjour").SetLanguage("fr-CA").SetAltDescription("A greeting").
		SetLocation(50, 50).DrawOn(page)
	pdf := doc.complete()
	if n := bytes.Count(pdf, []byte("/Type /ObjStm")); n != 1 {
		t.Fatalf("%d object streams", n)
	}
	objects, err := testNewPDF().ReadWithPassword(pdf, "user")
	if err != nil {
		t.Fatal(err)
	}
	alt := strings.ToLower(hex.EncodeToString(append([]byte{0xfe, 0xff}, 0, 'A', 0, ' ', 0, 'g', 0, 'r', 0, 'e', 0, 'e',
		0, 't', 0, 'i', 0, 'n', 0, 'g')))
	found := false
	for _, obj := range objects {
		if obj.GetValue("/Alt") == "" {
			continue
		}
		found = true
		if got := strings.ToLower(obj.GetValue("/Alt")); got != "<"+alt+">" {
			t.Errorf("the Alt read back: %s", got)
		}
		if got := strings.ToLower(obj.GetValue("/Lang")); got != "<"+hex.EncodeToString([]byte("fr-CA"))+">" {
			t.Errorf("the Lang read back: %s", got)
		}
	}
	if !found {
		t.Error("no element with an Alt")
	}
}
