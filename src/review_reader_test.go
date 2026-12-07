// review_reader_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bytes"
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/internal/compressor"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// Reading PDFs that are made to be slow to read, or to break what is made of
// them. The time limits are generous: each of these took from five seconds to
// more than a minute, and takes a time in proportion to its size now.

// testReadQuickly reads the PDF, which must take less than five seconds, and
// returns its objects, or nil when it cannot be read.
func testReadQuickly(t *testing.T, pdf []byte) []*PDFobj {
	t.Helper()
	start := time.Now()
	objects, err := testNewPDF().Read(pdf)
	if elapsed := time.Since(start); elapsed > 5*time.Second {
		t.Errorf("reading %d bytes took %v", len(pdf), elapsed)
	}
	if err != nil {
		return nil
	}
	return objects
}

// testReadLinearly checks that the PDF of size 2n takes less than three times
// the PDF of size n to read, and returns the objects of the PDF of size n, or
// nil when it cannot be read.
func testReadLinearly(t *testing.T, n int, pdf func(n int) []byte) []*PDFobj {
	t.Helper()
	pdfs := map[int][]byte{n: pdf(n), 2 * n: pdf(2 * n)}
	testLinearTime(t, n, func(n int) { _, _ = testNewPDF().Read(pdfs[n]) })
	objects, err := testNewPDF().Read(pdfs[n])
	if err != nil {
		return nil
	}
	return objects
}

// testNumberedObjects returns a PDF with no cross-reference table, of a
// catalog, a page tree of one page and then count objects "<< /A i >>", with
// or without their endobj.
func testNumberedObjects(count int, endobj bool) []byte {
	var sb strings.Builder
	sb.WriteString("%PDF-1.7\n")
	objects := []string{
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
	}
	for i := 0; i < count; i++ {
		objects = append(objects, fmt.Sprintf("<< /A %d >>", i))
	}
	for i, object := range objects {
		fmt.Fprintf(&sb, "%d 0 obj\n%s\n", i+1, object)
		if endobj {
			sb.WriteString("endobj\n")
		}
	}
	fmt.Fprintf(&sb, "trailer\n<< /Size %d /Root 1 0 R >>\n", len(objects)+1)
	return []byte(sb.String())
}

func TestReviewReaderARunOfWhiteSpaceIsScannedOnce(t *testing.T) {
	// Every space looked at all the spaces after it for a number.
	testReadQuickly(t, append([]byte("%PDF-1.7\n"), bytes.Repeat([]byte(" "), 400000)...))
	testReadQuickly(t, append([]byte("%PDF-1.7\n1"), bytes.Repeat([]byte("\n"), 400000)...))
}

func TestReviewReaderObjectsWithNoEndobjAreReadOnce(t *testing.T) {
	// Every object was read to the end of the PDF.
	testReadQuickly(t, bytes.Repeat([]byte("1 0 obj\n"), 31000))

	// Each object ends where the next one starts.
	objects := testReadQuickly(t, testNumberedObjects(20000, false))
	if len(objects) != 20003 {
		t.Fatalf("objects %d", len(objects))
	}
	testWant(t, "7", objects[10].GetValue("/A"))
	testWant(t, "[ 3 0 R ]", objects[1].GetValue("/Kids"))
	if n := len(testNewPDF().GetPageObjects(objects)); n != 1 {
		t.Errorf("pages %d", n)
	}
}

func TestReviewReaderObjectsWithNoEndobjThatTheTableListsAreReadOnce(t *testing.T) {
	// Every object that the cross-reference table lists was read to the end
	// of the PDF.
	var sb strings.Builder
	sb.WriteString("%PDF-1.7\n")
	objects := []string{
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
	}
	for i := 0; i < 20000; i++ {
		objects = append(objects, fmt.Sprintf("<< /A %d >>", i))
	}
	offsets := make([]int, 0)
	for i, object := range objects {
		offsets = append(offsets, sb.Len())
		fmt.Fprintf(&sb, "%d 0 obj\n%s\n", i+1, object)
	}
	xref := sb.Len()
	fmt.Fprintf(&sb, "xref\n0 %d\n0000000000 65535 f \n", len(objects)+1)
	for _, offset := range offsets {
		fmt.Fprintf(&sb, "%010d 00000 n \n", offset)
	}
	fmt.Fprintf(&sb, "trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n", len(objects)+1, xref)
	read := testReadQuickly(t, []byte(sb.String()))
	if len(read) != 20003 {
		t.Fatalf("objects %d", len(read))
	}
	testWant(t, "7", read[10].GetValue("/A"))
	// The object is "11 0 obj << /A 7 >>", without the objects after it.
	testWant(t, "11 0 obj << /A 7 >>", strings.Join(read[10].dict, " "))
}

func TestReviewReaderACrossReferenceSectionThatIsItsOwnPrevIsReadOnce(t *testing.T) {
	// The section of a big table was read a thousand times: its /Prev is
	// itself. The PDF is then read by looking for its objects.
	pdf := string(testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>"))
	xref := strings.Index(pdf, "xref")
	var sb strings.Builder
	sb.WriteString(pdf[:xref])
	fmt.Fprintf(&sb, "xref\n0 4\n0000000000 65535 f \n")
	for i := 1; i <= 3; i++ {
		fmt.Fprintf(&sb, "%010d 00000 n \n", strings.Index(pdf, fmt.Sprintf("%d 0 obj", i)))
	}
	// Free entries, which make the table big.
	for i := 0; i < 100000; i++ {
		sb.WriteString("0000000000 65535 f \n")
	}
	fmt.Fprintf(&sb, "trailer\n<< /Size 4 /Root 1 0 R /Prev %d >>\nstartxref\n%d\n%%%%EOF\n", xref, xref)
	objects := testReadQuickly(t, []byte(sb.String()))
	if n := len(testNewPDF().GetPageObjects(objects)); n != 1 {
		t.Errorf("pages %d", n)
	}
}

// testStreamsWithNoEndstream returns a PDF of count streams whose /Length is
// 1 and that have no endstream, each followed by 1,000 bytes and its endobj,
// which the cross-reference table lists.
func testStreamsWithNoEndstream(count int) []byte {
	var sb strings.Builder
	sb.WriteString("%PDF-1.7\n")
	filler := strings.Repeat("x", 1000)
	offsets := make([]int, 0)
	for i := 1; i <= count; i++ {
		offsets = append(offsets, sb.Len())
		fmt.Fprintf(&sb, "%d 0 obj\n<< /Length 1 >>\nstream\n%s\nendobj\n", i, filler)
	}
	xref := sb.Len()
	fmt.Fprintf(&sb, "xref\n0 %d\n0000000000 65535 f \n", count+1)
	for _, offset := range offsets {
		fmt.Fprintf(&sb, "%010d 00000 n \n", offset)
	}
	fmt.Fprintf(&sb, "trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n", count+1, xref)
	return []byte(sb.String())
}

func TestReviewReaderStreamsWithAWrongLengthAndNoEndstreamAreSearchedOnce(t *testing.T) {
	// The endstream of every stream was looked for to the end of the PDF:
	// 8,000 streams, 8.5 MB, took 25 seconds. It is looked for in the object.
	objects := testReadQuickly(t, testStreamsWithNoEndstream(8000))
	if len(objects) != 8000 {
		t.Fatalf("objects %d", len(objects))
	}
	testWant(t, "1", objects[7999].GetValue("/Length"))
	testWant(t, "x", string(objects[7999].stream))
}

func TestReviewReaderAStreamThatTheTableListsManyTimesIsSearchedWithinABudget(t *testing.T) {
	// Each entry of the stream is an object of its own, which ends at the end
	// of the PDF, and its endstream was looked for there 10,000 times. What
	// the reader may read in all is eight times the length of the PDF: the
	// streams past it keep their /Length.
	pdf := func(entries int) []byte {
		var sb strings.Builder
		sb.WriteString("%PDF-1.7\n1 0 obj\n<< /Length 1 >>\nstream\n")
		sb.WriteString(strings.Repeat("x", 100*entries))
		xref := sb.Len()
		sb.WriteString("\nxref\n")
		for i := 0; i < entries; i++ {
			sb.WriteString("1 1\n0000000009 00000 n \n")
		}
		fmt.Fprintf(&sb, "trailer\n<< /Size 2 >>\nstartxref\n%d\n%%%%EOF\n", xref+1)
		return []byte(sb.String())
	}
	objects := testReadLinearly(t, 5000, pdf)
	if len(objects) != 1 {
		t.Fatalf("objects %d", len(objects))
	}
	testWant(t, "1", objects[0].GetValue("/Length"))
}

func TestReviewReaderSectionsWithNoStartxrefAreReadWithinABudget(t *testing.T) {
	// A thousand sections chained by /Prev, with no startxref after them,
	// were each read to the end of the PDF. The sections past the budget are
	// not read, and the PDF is read by looking for its objects.
	var sb strings.Builder
	sb.WriteString("%PDF-1.7\n")
	prev := -1
	for i := 0; i < 1000; i++ {
		offset := sb.Len()
		if prev == -1 {
			sb.WriteString("xref\n0 0\ntrailer\n<< /Size 1 >>\n")
		} else {
			fmt.Fprintf(&sb, "xref\n0 0\ntrailer\n<< /Size 1 /Prev %d >>\n", prev)
		}
		prev = offset
	}
	sb.WriteString(strings.Repeat("a ", 500000))
	fmt.Fprintf(&sb, "\nstartxref\n%d\n%%%%EOF\n", prev)
	testReadQuickly(t, []byte(sb.String()))
}

func TestReviewReaderAnObjectThatTheTableListsManyTimesIsReadWithinABudget(t *testing.T) {
	// The object with no endobj was read to the end of the PDF for each of
	// its 1,000 entries.
	pdf := func(entries int) []byte {
		var sb strings.Builder
		sb.WriteString("%PDF-1.7\n1 0 obj\n<< /A [")
		sb.WriteString(strings.Repeat("1 ", 500*entries))
		sb.WriteString("] >>\n")
		xref := sb.Len()
		sb.WriteString("xref\n")
		for i := 0; i < entries; i++ {
			sb.WriteString("1 1\n0000000009 00000 n \n")
		}
		fmt.Fprintf(&sb, "trailer\n<< /Size 2 >>\nstartxref\n%d\n%%%%EOF\n", xref)
		return []byte(sb.String())
	}
	objects := testReadLinearly(t, 100, pdf)
	if len(objects) != 1 {
		t.Fatalf("objects %d", len(objects))
	}
	testWant(t, "1 0 obj << /A [ 1", strings.Join(objects[0].dict[:7], " "))
}

func TestReviewReaderAnObjectThatAnObjectStreamListsManyTimesIsReadWithinABudget(t *testing.T) {
	// The objects of an object stream at offsets 0 and 1,000,000 by turns
	// were each read from 0 to 1,000,000, the next offset. Its objects are
	// read in no more than its length in all, and those past it have no
	// tokens.
	var header strings.Builder
	for i := 0; i < 1000; i++ {
		fmt.Fprintf(&header, "%d %d ", i+2, (i%2)*1000000)
	}
	data := header.String() + strings.Repeat("1 ", 500000) + "<< >>"
	objects := testReadQuickly(t, testPDFWithObjects(fmt.Sprintf(
		"<< /Type /ObjStm /N 1000 /First %d /Length %d >>\nstream\n%s\nendstream",
		header.Len(), len(data), data)))
	if len(objects) != 1001 {
		t.Fatalf("objects %d", len(objects))
	}
	testWant(t, "2 0 obj 1 1", strings.Join(objects[1].dict[:5], " "))
	testWant(t, "1001 0 obj", strings.Join(objects[1000].dict, " "))
}

func TestReviewReaderTheEndstreamOfAStreamIsLookedForInItsObject(t *testing.T) {
	// A stream with a wrong /Length ends at the endstream in its object, and
	// one with none keeps its /Length: the endstream of the next object, which
	// the search found, made it the bytes up to there.
	objects := testRead(t, testPDFWithObjects(
		"<< /Length 3 >>\nstream\nBT (Hello) Tj ET\nendstream",
		"<< /Length 5 >>\nstream\nhello world",
		"<< /Length 3 >>\nstream\nabc\nendstream"))
	testWant(t, "BT (Hello) Tj ET", string(objects[0].GetData()))
	testWant(t, "16", objects[0].GetValue("/Length"))
	testWant(t, "hello", string(objects[1].GetData()))
	testWant(t, "5", objects[1].GetValue("/Length"))
	testWant(t, "abc", string(objects[2].GetData()))

	// A stream whose /Length is right goes on past where its object ends at
	// the latest, which is the next "number generation obj" in a PDF with no
	// cross-reference table, and past an endstream in it, and the object in
	// it is not read.
	data := "x\n2 0 obj\nendstream y"
	objects = testRead(t, []byte(fmt.Sprintf(
		"%%PDF-1.4\n1 0 obj\n<< /Length %d >>\nstream\n%s\nendstream\nendobj\n", len(data), data)))
	if len(objects) != 1 {
		t.Fatalf("objects %d", len(objects))
	}
	testWant(t, data, string(objects[0].GetData()))
}

// testPDFWithStreams returns a PDF of count streams, each with its /Length in
// an object of its own.
func testPDFWithStreams(count int) []byte {
	objects := []string{
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
	}
	for i := 0; i < count; i++ {
		objects = append(objects,
			fmt.Sprintf("<< /Length %d 0 R >>\nstream\nq Q\nendstream", len(objects)+2), "3")
	}
	return testPDFWithObjects(objects...)
}

func TestReviewReaderTheLengthOfAStreamIsFoundByItsNumber(t *testing.T) {
	// Every stream looked for its /Length among all the objects.
	objects := testReadLinearly(t, 10000, testPDFWithStreams)
	if len(objects) != 20003 {
		t.Fatalf("objects %d", len(objects))
	}
	testWant(t, "q Q", string(objects[19999].GetData()))
}

func TestReviewReaderTheLengthOfAStreamIsItsNewestVersion(t *testing.T) {
	// The /Length of the stream is updated from 2 to 15 at the end of the PDF,
	// and the stream holds the keyword that the first length ends at.
	pdf := string(testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
		"<< /Length 5 0 R >>\nstream\nAB endstream CD\nendstream",
		"2"))
	prev := strings.Index(pdf, "xref")
	var sb strings.Builder
	sb.WriteString(pdf)
	offset := sb.Len()
	sb.WriteString("5 0 obj\n15\nendobj\n")
	xref := sb.Len()
	fmt.Fprintf(&sb, "xref\n0 1\n0000000000 65535 f \n5 1\n%010d 00000 n \n", offset)
	fmt.Fprintf(&sb, "trailer\n<< /Size 6 /Root 1 0 R /Prev %d >>\nstartxref\n%d\n%%%%EOF\n", prev, xref)
	objects := testRead(t, []byte(sb.String()))
	testWant(t, "AB endstream CD", string(objects[3].GetData()))
}

// testChainOfObjects returns a PDF whose page uses a form XObject that refers
// to the next object, which refers to the next, count times, and whose page
// tree has count nodes, one under the other.
func testChainOfObjects(count int) []byte {
	objects := []string{
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Page /MediaBox [0 0 612 792] /Resources << /XObject << /X0 3 0 R >> >> >>",
	}
	for i := 0; i < count; i++ { // Objects 3 and on
		objects = append(objects, fmt.Sprintf("<< /Next %d 0 R >>", len(objects)+2))
	}
	objects = append(objects, "<< >>")
	first := len(objects) + 1
	for i := 0; i < count; i++ {
		kid := len(objects) + 2
		if i == count-1 {
			kid = 2 // The page
		}
		objects = append(objects, fmt.Sprintf("<< /Type /Pages /Kids [%d 0 R] /Count 1 >>", kid))
	}
	objects[0] = fmt.Sprintf("<< /Type /Catalog /Pages %d 0 R >>", first)
	return testPDFWithObjects(objects...)
}

func TestReviewReaderLongChainsOfObjectsAreFollowedWithoutRecursion(t *testing.T) {
	// The other ports ran out of stack.
	count := 100000
	objects := testRead(t, testChainOfObjects(count))
	doc := testNewDoc()
	pages := doc.pdf.GetPageObjects(objects)
	if len(pages) != 1 {
		t.Fatalf("pages %d", len(pages))
	}
	doc.pdf.AddResourceObjects(objects)
	NewPage(doc.pdf, letter.Portrait())
	written := testRead(t, doc.complete())
	testWant(t, "<< >>", strings.Join(objectValue(written[count+2]), " "))
}

func TestReviewReaderAddObjectsIsRefusedWhereItWouldLosePages(t *testing.T) {
	message := "The objects of an existing PDF cannot be added to a PDF that has pages of its own."
	pdf := testNewPDF()
	NewPage(pdf, letter.Portrait())
	testMergeError(t, pdf.AddObjects(testExistingObjects(t)), message)

	// A page after the objects is not in their page tree.
	pdf = testNewPDF()
	if err := pdf.AddObjects(testExistingObjects(t)); err != nil {
		t.Fatal(err)
	}
	NewPage(pdf, letter.Portrait())
	testRefused(t, pdf,
		"A page cannot be added to a PDF that AddObjects added the objects of an existing PDF to.")

	// The pages were not made for the compliance of the document.
	pdf = testNewPDF()
	pdf.SetCompliance(compliance.PDF_UA_1)
	testMergeError(t, pdf.AddObjects(testExistingObjects(t)),
		"The objects of an existing PDF cannot be added to a PDF/UA or PDF/A document.")
}

func TestReviewReaderANumberWithNoObjectIsAFreeEntry(t *testing.T) {
	// Object 4 is not in the PDF, and was written as "4 0 obj endobj".
	objects := testRead(t, testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
		"<< /Removed true >>",
		"<< /Kept true >>"))
	objects[3] = newPDFobj().setNumber(4) // As Read gives a number with no object
	doc := testNewDoc()
	if err := doc.pdf.AddObjects(objects); err != nil {
		t.Fatal(err)
	}
	raw := string(doc.complete())
	if strings.Contains(raw, "\n4 0 obj") {
		t.Error("an empty object is written")
	}
	xref := raw[strings.LastIndex(raw, "\nxref\n"):]
	entries := strings.Split(xref, "\n")
	testWant(t, "0000000000 65535 f ", entries[7]) // Object 4
	testWant(t, "true", testRead(t, []byte(raw))[4].GetValue("/Kept"))
}

func TestReviewReaderTwoPagesThatNameDifferentResourcesAlikeAreRefused(t *testing.T) {
	objects := testRead(t, testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
		"<< /Type /Page /Parent 2 0 R /Resources << /XObject << /X0 5 0 R >> >> >>",
		"<< /Type /Page /Parent 2 0 R /Resources << /XObject << /X0 6 0 R >> >> >>",
		"<< /Subtype /Form /BBox [0 0 10 10] /Length 0 >>\nstream\n\nendstream",
		"<< /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\nstream\n\nendstream"))
	pdf := testNewPDF()
	pdf.AddResourceObjects(objects)
	testRefused(t, pdf, "The pages of the PDF use the name /X0 for different resources, "+
		"and the pages of this document share one resources dictionary.")

	// Pages that use the same resource under the same name share it.
	objects = testRead(t, testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
		"<< /Type /Page /Parent 2 0 R /Resources << /XObject << /X0 5 0 R >> >> >>",
		"<< /Type /Page /Parent 2 0 R /Resources << /XObject << /X0 5 0 R >> >> >>",
		"<< /Subtype /Form /BBox [0 0 10 10] /Length 0 >>\nstream\n\nendstream"))
	doc := testNewDoc()
	doc.pdf.AddResourceObjects(objects)
	NewPage(doc.pdf, letter.Portrait())
	doc.complete()
}

func TestReviewReaderTheTypeOfAnObjectIsAnEntryOfItsOwn(t *testing.T) {
	// The /Type of the /Group was taken for the type of the page, which a form
	// refers to, and the page was copied with the form.
	objects := testRead(t, testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Group << /Type /Group /S /Transparency >> /Type /Page /Parent 2 0 R"+
			" /Resources << /XObject << /X0 4 0 R >> >> >>",
		"<< /Subtype /Form /BBox [0 0 10 10] /Page 3 0 R /Length 0 >>\nstream\n\nendstream"))
	testWant(t, "/Page", objects[2].GetValue("/Type"))
	testWant(t, "", objects[2].GetValue("/S"))
	doc := testNewDoc()
	doc.pdf.AddResourceObjects(objects)
	NewPage(doc.pdf, letter.Portrait())
	if raw := string(doc.complete()); strings.Contains(raw, "/Transparency") {
		t.Error("the page is copied with the form")
	}
}

func TestReviewReaderANumberThatIsNotAnObjectNumberIsSkipped(t *testing.T) {
	objects := testRead(t, testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /Resources << /XObject <<"+
			" /Im1 abc 0 R /Im2 99999999999 0 R /Im3 4 0 R >> >> >>",
		"<< /Subtype /Form /BBox [0 0 10 10] /Ref 2147483648 0 R /Length 0 >>\nstream\n\nendstream"))
	doc := testNewDoc()
	doc.pdf.AddResourceObjects(objects)
	NewPage(doc.pdf, letter.Portrait())
	doc.complete()
}

func TestReviewReaderTheNumbersOfAnObjectStreamAreDigits(t *testing.T) {
	testWant(t, `The object stream of the PDF is malformed: "+5" is not a number.`,
		testReadError(t, "1 0 obj<</Type/ObjStm/N 1/First 5/Length 9>>stream\n+5 0 <<>>\nendstream endobj"))
	testWant(t, `The object stream of the PDF is malformed: "2147483648" is not a number.`,
		testReadError(t, "1 0 obj<</Type/ObjStm/N 1/First 2147483648/Length 9>>stream\n5 0 <<>>\nendstream endobj"))
	// An offset past the end of the stream, which overflowed an int of 32 bits.
	testWant(t, "(no error)",
		testReadError(t,
			"1 0 obj<</Type/ObjStm/N 2/First 2147483000/Length 13>>stream\n5 1000 6 1001\nendstream endobj"))
}

// testLZW returns the bytes as LZW data with a code for each, in codes that get
// one bit longer as the /EarlyChange says.
func testLZW(data []byte, earlyChange int) []byte {
	out := make([]byte, 0)
	bits, bitCount := 0, 0
	write := func(code, length int) {
		bits = bits<<length | code
		bitCount += length
		for bitCount >= 8 {
			bitCount -= 8
			out = append(out, byte(bits>>bitCount))
		}
		bits &= 1<<bitCount - 1
	}
	next, length := 258, 9
	write(256, length)
	for _, b := range data {
		write(int(b), length)
		next++
		if next+earlyChange-1 >= 1<<length {
			length++
		}
	}
	write(257, length)
	return append(out, byte(bits<<(8-bitCount)))
}

// testStreamData returns the data of a stream, of hexadecimal digits, with the
// entries of its dictionary, in a PDF.
func testStreamData(t *testing.T, entries string, hex string) []byte {
	t.Helper()
	objects := testRead(t, testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
		fmt.Sprintf("<< /Length %d %s >>\nstream\n%s\nendstream", len(hex), entries, hex)))
	return objects[3].GetData()
}

func TestReviewReaderAnLZWStreamHasItsEarlyChange(t *testing.T) {
	// /EarlyChange 0 was ignored, and the stream decoded to wrong bytes with
	// no error (review of 30 October 2026, B7).
	data := make([]byte, 600)
	for i := range data {
		data[i] = byte(i * i % 251)
	}
	for _, earlyChange := range []int{1, 0} {
		entries := fmt.Sprintf("/Filter [/ASCIIHexDecode /LZWDecode] /DecodeParms [null << /EarlyChange %d >>]",
			earlyChange)
		got := testStreamData(t, entries, fmt.Sprintf("%x>", testLZW(data, earlyChange)))
		if !bytes.Equal(got, data) {
			t.Errorf("EarlyChange %d: %d bytes", earlyChange, len(got))
		}
	}
}

func TestReviewReaderAFlateStreamCanLackItsChecksum(t *testing.T) {
	// It was refused, and in an object stream that failed the PDF (review of
	// 30 October 2026, B8).
	data := []byte("0 0 1 rg 10 10 50 50 re f\n")
	deflated := compressor.Deflate(data)
	got := testStreamData(t, "/Filter [/ASCIIHexDecode /FlateDecode]", fmt.Sprintf("%x>", deflated[:len(deflated)-4]))
	if !bytes.Equal(got, data) {
		t.Errorf("got %q", got)
	}
}

func TestReviewReaderAFilterThatIsAnObjectAndACryptFilterAreDecoded(t *testing.T) {
	// The data was the raw bytes (review of 30 October 2026, B10).
	for _, filter := range []string{"/ASCIIHexDecode", "[/ASCIIHexDecode]"} {
		objects := testRead(t, testPDFWithObjects(
			"<< /Type /Catalog /Pages 2 0 R >>",
			"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
			"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
			"<< /Length 5 /Filter 5 0 R >>\nstream\n4142>\nendstream",
			filter))
		if got := string(objects[3].GetData()); got != "AB" {
			t.Errorf("%s: got %q", filter, got)
		}
	}
	got := testStreamData(t, "/Filter [/Crypt /ASCIIHexDecode] /DecodeParms [<< /Name /Identity >> null]", "4142>")
	if string(got) != "AB" {
		t.Errorf("got %q", got)
	}
}

func TestReviewReaderAnIdentityCryptFilterSaysTheStreamIsNotEncrypted(t *testing.T) {
	for entries, want := range map[string]bool{
		"/Filter /Crypt": true,
		"/Filter [/Crypt /FlateDecode] /DecodeParms [<< /Name /Identity >> null]": true,
		"/Filter /Crypt /DecodeParms << /Name /StdCF >>":                          false,
		"/Filter /FlateDecode":                                    false,
		"/Filter /Crypt /DecodeParms 5 0 R":                       false,
		"/Filter [/Crypt /FlateDecode] /DecodeParms [5 0 R null]": false,
	} {
		objects := testRead(t, testPDFWithObjects(
			"<< /Type /Catalog /Pages 2 0 R >>",
			"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
			"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
			"<< /Length 1 "+entries+" >>\nstream\nx\nendstream"))
		if got := objects[3].hasIdentityCrypt(); got != want {
			t.Errorf("%s: %v", entries, got)
		}
	}
}

func TestReviewReaderALengthThatIsARealOrNullIsRead(t *testing.T) {
	// The PDF was refused (review of 30 October 2026, B11).
	for _, length := range []string{"5.0", "null", "5 0 R"} {
		objects := testRead(t, testPDFWithObjects(
			"<< /Type /Catalog /Pages 2 0 R >>",
			"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
			"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
			"<< /Length "+length+" >>\nstream\n0 0 m\nendstream",
			"5.0"))
		if got := string(objects[3].GetData()); got != "0 0 m" {
			t.Errorf("/Length %s: got %q", length, got)
		}
	}
}

func TestReviewReaderDecodeParmsInAnObjectOfTheirOwnAreRead(t *testing.T) {
	// The predictor was dropped, and the bytes came back still predicted.
	objects := testRead(t, testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
		"<< /Length 1 /Filter /FlateDecode /DecodeParms 5 0 R >>\nstream\nx\nendstream",
		"<< /Predictor 12 /Columns 4 >>"))
	if got := getDecodeParm(objects[3].getDecodeParms(0), "/Predictor", 1); got != 12 {
		t.Errorf("the predictor is %d", got)
	}
	for parms, want := range map[string]bool{"<< /Name /Identity >>": true, "<< /Name /StdCF >>": false} {
		objects := testRead(t, testPDFWithObjects(
			"<< /Type /Catalog /Pages 2 0 R >>",
			"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
			"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
			"<< /Length 1 /Filter /Crypt /DecodeParms 5 0 R >>\nstream\nx\nendstream",
			parms))
		if got := objects[3].hasIdentityCrypt(); got != want {
			t.Errorf("%s: %v", parms, got)
		}
	}
}

func TestReviewReaderAResourceInAnInlineResourceIsNotTakenForThePages(t *testing.T) {
	// The new entry went into the /ExtGState of the pattern, and the page's gs
	// named nothing.
	objects := testRead(t, testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "+
			"/Resources << /Pattern << /P0 << /ExtGState << /G0 << /CA 1 >> >> >> >> >> >>"))
	page := objects[2]
	holder, index := page.resourceEntries("/ExtGState", &objects)
	if holder == nil || holder != page {
		t.Fatal("no entries")
	}
	depth := 0
	for _, token := range page.dict[:index] {
		if token == "<<" {
			depth++
		} else if token == ">>" {
			depth--
		}
	}
	if depth != 3 { // The page, /Resources and its new /ExtGState
		t.Errorf("the entries are at the depth %d: %v", depth, page.dict)
	}
}

func TestReviewReaderTheFiltersOfACopiedImageAreNames(t *testing.T) {
	// /Filter 7 0 R was written as /Filter 7.
	if got := filterValue([]string{"/FlateDecode"}); got != "/FlateDecode" {
		t.Error(got)
	}
	if got := filterValue([]string{"/ASCII85Decode", "/FlateDecode"}); got != "[/ASCII85Decode /FlateDecode]" {
		t.Error(got)
	}
	if got := filterValue(nil); got != "" {
		t.Error(got)
	}
	objects := testRead(t, testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
		"<< /Length 1 /Filter 5 0 R >>\nstream\nx\nendstream",
		"/DCTDecode"))
	if got := filterValue(objects[3].getFilters()); got != "/DCTDecode" {
		t.Errorf("the filter is %s", got)
	}
}

func TestReviewReaderDecodeParmsThatAreAnArrayOfTheirOwnAreRead(t *testing.T) {
	// The array was taken for the parameters of the first filter, and those
	// of the second were not read.
	objects := testRead(t, testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
		"<< /Length 1 /Filter [/ASCII85Decode /FlateDecode] /DecodeParms 5 0 R >>\nstream\nx\nendstream",
		"[null << /Predictor 12 /Columns 5 >>]"))
	if got := getDecodeParm(objects[3].getDecodeParms(0), "/Predictor", 1); got != 1 {
		t.Errorf("the predictor of the first filter is %d", got)
	}
	if got := getDecodeParm(objects[3].getDecodeParms(1), "/Predictor", 1); got != 12 {
		t.Errorf("the predictor of the second filter is %d", got)
	}
	if got := strings.Join(objects[3].copiedDecodeParms(), " "); got != "[ null << /Predictor 12 /Columns 5 >> ]" {
		t.Errorf("the copy has %s", got)
	}
}

func TestReviewReaderACopiedImageHasItsDecodeParmsWritten(t *testing.T) {
	// A copy refused /DecodeParms in an object of its own, which a read
	// PDF has with /Filter in one too.
	objects := testRead(t, testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
		"<< /Length 1 /Filter [/FlateDecode /DCTDecode] /DecodeParms [6 0 R null] >>\nstream\nx\nendstream",
		"<< /Type /XObject >>",
		"<< /Predictor 12 /Columns 5 >>"))
	if got := strings.Join(objects[3].copiedDecodeParms(), " "); got != "[ << /Predictor 12 /Columns 5 >> null ]" {
		t.Errorf("the copy has %s", got)
	}
}

func TestReviewReaderACopiedImageWithAFilterNotReadIsRefused(t *testing.T) {
	// It was written with no /Filter, its compressed samples taken for its own.
	objects := testRead(t, testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
		"<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 "+
			"/ColorSpace /DeviceGray /Length 1 /Filter 9 0 R >>\nstream\nx\nendstream"))
	defer func() {
		if r := recover(); r == nil || !strings.Contains(fmt.Sprint(r), "9 0 R") {
			t.Errorf("recovered %v", r)
		}
	}()
	appendImageObject(testNewPDF(), objects[3], 0, 0, nil)
}

func TestReviewReaderANullCryptInAnArrayThatIsReadIsIdentity(t *testing.T) {
	// It was taken for a name not known, and the stream decrypted.
	objects := testRead(t, testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
		"<< /Length 1 /Filter [/FlateDecode /Crypt] /DecodeParms 5 0 R >>\nstream\nx\nendstream",
		"[<< >> null]"))
	if !objects[3].hasIdentityCrypt() {
		t.Error("a null is not the Identity filter")
	}
	objects = testRead(t, testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
		"<< /Length 1 /Filter /Crypt /DecodeParms 9 0 R >>\nstream\nx\nendstream"))
	if objects[3].hasIdentityCrypt() {
		t.Error("parameters that cannot be read are taken for the Identity filter")
	}
}

// testPDFWithLengthInObjectStream returns a PDF whose page content has its
// /Length in object 5, an object of an object stream, as pdfTeX and
// Ghostscript write them, and a cross-reference stream.
func testPDFWithLengthInObjectStream(content string) []byte {
	return testPDFWithObjectStream(content, false)
}

// testEncryptedEntries is the encryption dictionary of a PDF that opens with
// no password, AES-256.
const testEncryptedEntries = "/Encrypt << /Filter /Standard /V 5 /R 6 /Length 256 " +
	"/CF << /StdCF << /CFM /AESV3 /Length 32 /AuthEvent /DocOpen >> >> /StmF /StdCF /StrF /StdCF " +
	"/U <aa295faff5c95a3f43f8a01dae63229d9cced7deec8d0bb3038589a154b2669252f5acd56ab399ff404fec4510cbe895> " +
	"/O <20d537fd0d0757be555c12d78adf3ccfcf9959f4974ed36d474aefe901d6718289f09bc6472911bf81ef6436c9f41759> " +
	"/UE <4205fd1547f1c377fa3f1e207be798e10ddbc7ce76891fb32384fa908c12133a> " +
	"/OE <4080e0ded9493f23689e2c837123c9ba12fe95e88ddc9af5c4329c3989fae720> " +
	"/P -3900 /Perms <b885019ae5ffa53c2a399d8ccc2cfc54> >> " +
	"/ID [<c45a96583887485cf030e89bbe46f89b> <c45a96583887485cf030e89bbe46f89b>] "

// testPDFWithObjectStream returns the PDF of testPDFWithLengthInObjectStream,
// or one encrypted whose page content and object stream are not, with the
// Identity /Crypt filter, the content's filter in object 8 of the object
// stream.
func testPDFWithObjectStream(content string, encrypted bool) []byte {
	inStream := map[int]string{
		1: "<< /Type /Catalog /Pages 2 0 R >>",
		2: "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>",
		3: "<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>",
		5: fmt.Sprint(len(content)),
		8: "/Crypt",
	}
	numbers := []int{1, 2, 3, 5}
	indexes := []int{-1, 0, 1, 2, -1, 3, -1, -1} // Of each object in the object stream, or -1
	contentEntries, streamEntries, trailerEntries := "", "", ""
	if encrypted {
		numbers = append(numbers, 8)
		indexes = append(indexes, 4)
		contentEntries, streamEntries, trailerEntries = "/Filter 8 0 R ", "/Filter /Crypt ", testEncryptedEntries
	}
	var sb strings.Builder
	sb.WriteString("%PDF-1.7\n")
	offsets := map[int]int{4: sb.Len()}
	fmt.Fprintf(&sb, "4 0 obj\n<< /Length 5 0 R %s>>\nstream\n%s\nendstream\nendobj\n", contentEntries, content)
	var header, body strings.Builder
	for _, number := range numbers {
		fmt.Fprintf(&header, "%d %d ", number, body.Len())
		body.WriteString(inStream[number] + "\n")
	}
	offsets[6] = sb.Len()
	fmt.Fprintf(&sb, "6 0 obj\n<< /Type /ObjStm /N %d /First %d %s/Length %d >>\nstream\n%s%s\nendstream\nendobj\n",
		len(numbers), header.Len(), streamEntries, header.Len()+body.Len(), header.String(), body.String())
	offsets[7] = sb.Len()
	var rows bytes.Buffer
	for number, index := range indexes {
		switch {
		case number == 0:
			rows.Write([]byte{0, 0, 0, 0, 0, 0xff, 0xff})
		case index == -1:
			offset := offsets[number]
			rows.Write([]byte{1, byte(offset >> 24), byte(offset >> 16), byte(offset >> 8), byte(offset), 0, 0})
		default:
			rows.Write([]byte{2, 0, 0, 0, 6, 0, byte(index)})
		}
	}
	fmt.Fprintf(&sb,
		"7 0 obj\n<< /Type /XRef /Size %d /W [1 4 2] /Root 1 0 R %s/Length %d >>\nstream\n%s\nendstream\nendobj\n",
		len(indexes), trailerEntries, rows.Len(), rows.String())
	fmt.Fprintf(&sb, "startxref\n%d\n%%%%EOF\n", offsets[7])
	return []byte(sb.String())
}

func TestReviewReaderALengthInAnObjectStreamIsTheLengthOfTheStream(t *testing.T) {
	// It was not found, as the objects of the object streams were not read
	// yet, and the stream ended at the first endstream, the one in its text,
	// or lost the carriage return its data ends with.
	for _, content := range []string{
		"BT /F1 12 Tf 72 700 Td (a endstream b) Tj ET\nBT 72 680 Td (second line) Tj ET\n",
		"q Q\r",
	} {
		objects := testRead(t, testPDFWithLengthInObjectStream(content))
		testWant(t, content, string(objects[3].GetData()))
	}
}

func TestReviewReaderTheFilterOfAStreamWithItsLengthInAnObjectStreamIsFound(t *testing.T) {
	// Swift looked for the /Filter in the objects read before the object
	// streams, did not find the Identity /Crypt filter in one, and decrypted
	// the stream, which is not encrypted.
	content := "BT /F1 12 Tf 72 700 Td (a endstream b) Tj ET\n"
	objects := testRead(t, testPDFWithObjectStream(content, true))
	testWant(t, content, string(objects[3].GetData()))
}

func TestReviewReaderTheEmptyObjectsUpToAHighNumberAreTakenFromTheBudget(t *testing.T) {
	// A PDF of 2 MB that numbers its one object 2,000,000 made two million
	// empty objects, 287 bytes for each byte of the PDF.
	pdf := testPDFWithObjectNumbered(2000000, 2000000)
	testWant(t, "The PDF of 2000000 bytes cannot hold an object numbered 2000000.",
		testReadError(t, string(pdf)))
	// One of 1 MB numbered 300,000 is read, its empty objects within those
	// a PDF of its length may have.
	objects := testRead(t, testPDFWithObjectNumbered(1000000, 300000))
	testWant(t, "300000", fmt.Sprint(len(objects)))
}

// testPDFWithObjectNumbered returns a PDF of size bytes of three objects and
// one more of the number.
func testPDFWithObjectNumbered(size, number int) []byte {
	var sb strings.Builder
	sb.WriteString("%PDF-1.4\n")
	offsets := make([]int, 0)
	for i, object := range []string{
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
	} {
		offsets = append(offsets, sb.Len())
		fmt.Fprintf(&sb, "%d 0 obj\n%s\nendobj\n", i+1, object)
	}
	tail := fmt.Sprintf("%d 0 obj\nnull\nendobj\n", number)
	xref := fmt.Sprintf("xref\n0 4\n0000000000 65535 f \n%010d 00000 n \n%010d 00000 n \n%010d 00000 n \n%d 1\n",
		offsets[0], offsets[1], offsets[2], number)
	trailer := fmt.Sprintf("trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n", number+1)
	// The padding is a comment, and the offsets are written in 10 digits.
	fixed := sb.Len() + len(tail) + len(xref) + len("0000000000 00000 n \n") + len(trailer) + len("0000000000\n%%EOF\n")
	sb.WriteString("%" + strings.Repeat("x", size-fixed-2) + "\n")
	objOffset := sb.Len()
	sb.WriteString(tail)
	xrefOffset := sb.Len()
	sb.WriteString(xref)
	fmt.Fprintf(&sb, "%010d 00000 n \n", objOffset)
	sb.WriteString(trailer)
	fmt.Fprintf(&sb, "%010d\n%%%%EOF\n", xrefOffset)
	return []byte(sb.String())
}
