// merge_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bytes"
	"fmt"
	"os"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/corefont"
	"github.com/edragoev1/pdfjet/v9/src/encryption"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// Merging the pages of documents that were read.

// testMergeDocument returns a document with one page for each text, drawn with Helvetica.
func testMergeDocument(texts ...string) []byte {
	doc := testNewDoc()
	font := testHelvetica(doc.pdf)
	for _, text := range texts {
		page := NewPage(doc.pdf, letter.Portrait())
		NewTextLine(font, text).SetLocation(50, 50).DrawOn(page)
	}
	return doc.complete()
}

// testPageContents returns the decoded content of each page, in the order of the pages.
func testPageContents(objects []*PDFobj) []string {
	contents := make([]string, 0)
	for _, page := range testNewPDF().GetPageObjects(objects) {
		contents = append(contents, string(page.GetContentObject(objects).GetData()))
	}
	return contents
}

// testReferencesResolve checks that every reference of the document is to an object it has.
func testReferencesResolve(t *testing.T, objects []*PDFobj) {
	t.Helper()
	for _, obj := range objects {
		for i := 0; i+2 < len(obj.dict); i++ {
			if obj.dict[i+2] == "R" && isObjectNumberToken(obj.dict[i]) && isObjectNumberToken(obj.dict[i+1]) {
				number, _ := strconv.Atoi(obj.dict[i])
				if number < 1 || number > len(objects) || len(objects[number-1].dict) == 0 {
					t.Errorf("object %d refers to the missing object %d", obj.number, number)
				}
			}
		}
	}
}

// testMergeError checks the error that Merge or AddObjects returned.
func testMergeError(t *testing.T, err error, message string) {
	t.Helper()
	if err == nil || err.Error() != message {
		t.Errorf("want %q, got %v", message, err)
	}
}

func testContainsAll(t *testing.T, contents []string, texts ...string) {
	t.Helper()
	if len(contents) != len(texts) {
		t.Fatalf("pages: want %d, got %d", len(texts), len(contents))
	}
	for i, text := range texts {
		if !strings.Contains(contents[i], testHex(text)) {
			t.Errorf("page %d has no %s: %q", i+1, text, contents[i])
		}
	}
}

func TestMergeMergesDocumentsInTheirOrder(t *testing.T) {
	doc := testNewDoc()
	if err := doc.pdf.Merge(testRead(t, testMergeDocument("A1", "A2"))); err != nil {
		t.Fatal(err)
	}
	if err := doc.pdf.Merge(testRead(t, testMergeDocument("B1"))); err != nil {
		t.Fatal(err)
	}
	objects := testRead(t, doc.complete())
	testContainsAll(t, testPageContents(objects), "A1", "A2", "B1")
	testReferencesResolve(t, objects)
}

func TestMergeDrawnPagesKeepTheirPlace(t *testing.T) {
	doc := testNewDoc()
	font := testHelvetica(doc.pdf)
	NewTextLine(font, "G1").SetLocation(50, 50).DrawOn(NewPage(doc.pdf, letter.Portrait()))
	if err := doc.pdf.Merge(testRead(t, testMergeDocument("B1"))); err != nil {
		t.Fatal(err)
	}
	NewTextLine(font, "G2").SetLocation(50, 50).DrawOn(NewPage(doc.pdf, letter.Portrait()))
	objects := testRead(t, doc.complete())
	testContainsAll(t, testPageContents(objects), "G1", "B1", "G2")
	testReferencesResolve(t, objects)
}

func TestMergeAMergedPageInheritsFromThePageTree(t *testing.T) {
	content := "BT /F1 24 Tf 20 300 Td (Inherited) Tj ET"
	source := "%PDF-1.4\n" +
		"1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n" +
		"2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] /Rotate 90" +
		" /Resources << /Font << /F1 4 0 R >> >> >> endobj\n" +
		"3 0 obj << /Type /Page /Parent 2 0 R /Contents 5 0 R >> endobj\n" +
		"4 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj\n" +
		"5 0 obj << /Length " + strconv.Itoa(len(content)) + " >>\nstream\n" + content + "\nendstream\nendobj\n" +
		"trailer << /Root 1 0 R >>\n%%EOF\n"
	doc := testNewDoc()
	if err := doc.pdf.Merge(testRead(t, []byte(source))); err != nil {
		t.Fatal(err)
	}
	objects := testRead(t, doc.complete())
	page := testNewPDF().GetPageObjects(objects)[0]
	testNear(t, "width", 300, page.GetPageSize().GetWidth(), 0)
	testNear(t, "height", 400, page.GetPageSize().GetHeight(), 0)
	if rotate := page.GetValue("/Rotate"); rotate != "90" {
		t.Errorf("rotate %q", rotate)
	}
	if !strings.Contains(strings.Join(page.dict, " "), "/F1") {
		t.Errorf("no /F1 in %v", page.dict)
	}
	parent := page.getObjectNumbers("/Parent")[0]
	if objType := objects[parent-1].GetValue("/Type"); objType != "/Pages" {
		t.Errorf("parent type %q", objType)
	}
	if !strings.Contains(testPageContents(objects)[0], "(Inherited) Tj") {
		t.Error("the content was not merged")
	}
	testReferencesResolve(t, objects)
}

func TestMergeAPageOfSeveralContentStreamsHasAllOfThem(t *testing.T) {
	first := "BT /F1 24 Tf 20 300 Td (First) Tj ET"
	second := "BT /F1 24 Tf 20 200 Td (Second) Tj ET"
	source := "%PDF-1.4\n" +
		"1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n" +
		"2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] >> endobj\n" +
		"3 0 obj << /Type /Page /Parent 2 0 R /Contents [5 0 R 6 0 R]" +
		" /Resources << /Font << /F1 4 0 R >> >> >> endobj\n" +
		"4 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj\n" +
		"5 0 obj << /Length " + strconv.Itoa(len(first)) + " >>\nstream\n" + first + "\nendstream\nendobj\n" +
		"6 0 obj << /Length " + strconv.Itoa(len(second)) + " >>\nstream\n" + second + "\nendstream\nendobj\n" +
		"trailer << /Root 1 0 R >>\n%%EOF\n"
	objects := testRead(t, []byte(source))
	hasBoth := func(what string, contents []string) {
		t.Helper()
		if len(contents) != 1 || !strings.Contains(contents[0], "(First) Tj") ||
			!strings.Contains(contents[0], "(Second) Tj") {
			t.Errorf("%s: the page has not both streams: %q", what, contents)
		}
	}
	hasBoth("read", testPageContents(objects))
	doc := testNewDoc()
	if err := doc.pdf.Merge(objects); err != nil {
		t.Fatal(err)
	}
	hasBoth("merged", testPageContents(testRead(t, doc.complete())))
}

func TestMergeAReferenceWhoseNumberHasLeadingZerosIsMerged(t *testing.T) {
	// "0000000003 0 R", as pdf.js tests it in issue10491: a number of ten
	// digits was not a reference, so the /Parent of the page left "0 R"
	// behind, which MuPDF cannot read, and the page lost its contents.
	content := "BT /F1 24 Tf 20 300 Td (Zeros) Tj ET"
	source := "%PDF-1.4\n" +
		"0000000001 0 obj << /Type /Catalog /Pages 0000000002 0 R >> endobj\n" +
		"0000000002 0 obj << /Type /Pages /Kids [0000000003 0 R] /Count 1 >> endobj\n" +
		"0000000003 0 obj << /Type /Page /Parent 0000000002 0 R /MediaBox [0 0 300 400]" +
		" /Resources << /Font << /F1 0000000004 0 R >> >> /Contents 0000000005 0 R >> endobj\n" +
		"0000000004 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj\n" +
		"0000000005 0 obj << /Length " + strconv.Itoa(len(content)) + " >>\nstream\n" + content +
		"\nendstream\nendobj\n" +
		"trailer << /Root 0000000001 0 R >>\n%%EOF\n"
	doc := testNewDoc()
	if err := doc.pdf.Merge(testRead(t, []byte(source))); err != nil {
		t.Fatal(err)
	}
	objects := testRead(t, doc.complete())
	page := testNewPDF().GetPageObjects(objects)[0]
	testWant(t, "/Type /Page /MediaBox", strings.Join(objectValue(page)[1:4], " "))
	testNear(t, "width", 300, page.GetPageSize().GetWidth(), 0)
	if !strings.Contains(testPageContents(objects)[0], "(Zeros) Tj") {
		t.Error("the content was not merged")
	}
	testReferencesResolve(t, objects)
}

func TestMergeLinksPointAtTheMergedPages(t *testing.T) {
	source := testNewDoc()
	font1 := testHelvetica(source.pdf)
	page1 := NewPage(source.pdf, letter.Portrait())
	NewTextLine(font1, "Go").SetGoToAction("there").SetLocation(50, 50).DrawOn(page1)
	page2 := NewPage(source.pdf, letter.Portrait())
	page2.AddDestinationAt("there", 30, 100)
	sourceBytes := source.complete()

	doc := testNewDoc()
	NewTextLine(testHelvetica(doc.pdf), "Cover").SetLocation(50, 50).DrawOn(NewPage(doc.pdf, letter.Portrait()))
	if err := doc.pdf.Merge(testRead(t, sourceBytes)); err != nil {
		t.Fatal(err)
	}
	objects := testRead(t, doc.complete())
	pages := testNewPDF().GetPageObjects(objects)
	if len(pages) != 3 {
		t.Fatalf("pages %d", len(pages))
	}
	var link *PDFobj
	for _, obj := range objects {
		if obj.GetValue("/Subtype") == "/Link" {
			link = obj
		}
	}
	if link == nil {
		t.Fatal("no link annotation")
	}
	// The link on the second page points at the third page and is listed by the second.
	dest := -1
	for i, token := range link.dict {
		if token == "/Dest" {
			dest = i
			break
		}
	}
	if dest == -1 || dest+4 >= len(link.dict) || link.dict[dest+1] != "[" ||
		link.dict[dest+2] != strconv.Itoa(pages[2].number) || link.dict[dest+4] != "R" {
		t.Errorf("the /Dest of %v is not page %d", link.dict, pages[2].number)
	}
	listed := false
	for _, number := range pages[1].getObjectNumbers("/Annots") {
		if number == link.number {
			listed = true
		}
	}
	if !listed {
		t.Error("the second page does not list the link")
	}
	testReferencesResolve(t, objects)
}

func TestMergeMergesTheListedPagesInTheirOrder(t *testing.T) {
	doc := testNewDoc()
	if err := doc.pdf.MergePages(testRead(t, testMergeDocument("A1", "A2", "A3")), 3, 1); err != nil {
		t.Fatal(err)
	}
	objects := testRead(t, doc.complete())
	testContainsAll(t, testPageContents(objects), "A3", "A1")
	testReferencesResolve(t, objects)
}

func TestMergeSplitsADocumentIntoOnePDFPerPage(t *testing.T) {
	source := testRead(t, testMergeDocument("A1", "A2", "A3"))
	for i := 1; i <= 3; i++ {
		part := testNewDoc()
		if err := part.pdf.MergePages(source, i); err != nil {
			t.Fatal(err)
		}
		objects := testRead(t, part.complete())
		testContainsAll(t, testPageContents(objects), "A"+strconv.Itoa(i))
		testReferencesResolve(t, objects)
	}
}

func TestMergeALinkToAPageThatIsNotMergedLeadsNowhere(t *testing.T) {
	source := testNewDoc()
	page1 := NewPage(source.pdf, letter.Portrait())
	NewTextLine(testHelvetica(source.pdf), "Go").SetGoToAction("there").SetLocation(50, 50).DrawOn(page1)
	page2 := NewPage(source.pdf, letter.Portrait())
	page2.AddDestinationAt("there", 30, 100)
	sourceBytes := source.complete()

	doc := testNewDoc()
	if err := doc.pdf.MergePages(testRead(t, sourceBytes), 1); err != nil {
		t.Fatal(err)
	}
	objects := testRead(t, doc.complete())
	if pages := testNewPDF().GetPageObjects(objects); len(pages) != 1 {
		t.Fatalf("pages %d", len(pages))
	}
	var link *PDFobj
	for _, obj := range objects {
		if obj.GetValue("/Subtype") == "/Link" {
			link = obj
		}
	}
	if link == nil {
		t.Fatal("no link annotation")
	}
	dest := -1
	for i, token := range link.dict {
		if token == "/Dest" {
			dest = i
			break
		}
	}
	if dest == -1 || dest+2 >= len(link.dict) || link.dict[dest+1] != "[" || link.dict[dest+2] != "null" {
		t.Errorf("the /Dest of %v does not lead nowhere", link.dict)
	}
	testReferencesResolve(t, objects)
}

func TestMergeAnEncryptedDocumentMergesThePagesEncrypted(t *testing.T) {
	doc := testNewDoc()
	enc, err := NewEncryption(doc.pdf, encryption.NewPasswords(), encryption.NewPermissions())
	if err != nil {
		t.Fatal(err)
	}
	doc.pdf.SetEncryption(enc)
	if err := doc.pdf.Merge(testRead(t, testMergeDocument("Secret A", "Secret B"))); err != nil {
		t.Fatal(err)
	}
	bytes := doc.complete()
	if !strings.Contains(string(bytes), "/Encrypt ") {
		t.Error("the merged document is not encrypted")
	}
	objects, err := testNewPDF().ReadWithPassword(bytes, "")
	if err != nil {
		t.Fatal(err)
	}
	testContainsAll(t, testPageContents(objects), "Secret A", "Secret B")
	testReferencesResolve(t, objects)
}

func TestMergeAnEncryptedDocumentIsMergedDecrypted(t *testing.T) {
	source := testNewDoc()
	enc, err := NewEncryption(source.pdf, encryption.NewPasswords(), encryption.NewPermissions())
	if err != nil {
		t.Fatal(err)
	}
	source.pdf.SetEncryption(enc)
	NewTextLine(testHelvetica(source.pdf), "Plain").SetLocation(50, 50).DrawOn(NewPage(source.pdf, letter.Portrait()))
	sourceObjects, err := testNewPDF().ReadWithPassword(source.complete(), "")
	if err != nil {
		t.Fatal(err)
	}

	doc := testNewDoc()
	if err := doc.pdf.Merge(sourceObjects); err != nil {
		t.Fatal(err)
	}
	bytes := doc.complete()
	if strings.Contains(string(bytes), "/Encrypt ") {
		t.Error("the merged document is encrypted")
	}
	objects := testRead(t, bytes)
	testContainsAll(t, testPageContents(objects), "Plain")
	testReferencesResolve(t, objects)
}

func TestMergeMergesTheTestDocuments(t *testing.T) {
	doc := testNewDoc()
	for _, name := range []string{"scanned-linearized.pdf", "sample-document.pdf", "PDFjetLogo.pdf"} {
		buf, err := os.ReadFile(testRepoPath(t, "resources/data/testPDFs/"+name))
		if err != nil {
			t.Fatal(err)
		}
		if err := doc.pdf.Merge(testRead(t, buf)); err != nil {
			t.Fatal(err)
		}
	}
	objects := testRead(t, doc.complete())
	pages := testNewPDF().GetPageObjects(objects)
	if len(pages) != 8 {
		t.Fatalf("pages %d", len(pages))
	}
	for i, page := range pages {
		content := page.GetContentObject(objects)
		if content == nil || content.GetData() == nil {
			t.Errorf("page %d has no content", i+1)
		}
	}
	testReferencesResolve(t, objects)
}

func TestMergeMergeIsRefusedWhereItWouldBreakTheDocument(t *testing.T) {
	objects := testRead(t, testMergeDocument("A"))

	ua := testNewDoc()
	ua.pdf.SetCompliance(compliance.PDF_UA_1).SetTitle("Test")
	testMergeError(t, ua.pdf.Merge(objects),
		"Pages of an existing PDF cannot be merged into a PDF/UA or PDF/A document.")

	completed := testNewDoc()
	NewPage(completed.pdf, letter.Portrait())
	completed.complete()
	testMergeError(t, completed.pdf.Merge(objects), "The PDF was already completed.")

	rewritten := testNewDoc()
	if err := rewritten.pdf.AddObjects(testRead(t, testMergeDocument("B"))); err != nil {
		t.Fatal(err)
	}
	testMergeError(t, rewritten.pdf.Merge(objects), "Merge and AddObjects cannot be used on the same PDF.")

	merged := testNewDoc()
	if err := merged.pdf.Merge(objects); err != nil {
		t.Fatal(err)
	}
	testMergeError(t, merged.pdf.AddObjects(testRead(t, testMergeDocument("C"))),
		"Merge and AddObjects cannot be used on the same PDF.")

	empty := testNewDoc()
	testMergeError(t, empty.pdf.Merge([]*PDFobj{}), "The objects have no root /Pages object.")

	split := testNewDoc()
	testMergeError(t, split.pdf.MergePages(objects, 0), "The document has no page 0.")
	testMergeError(t, split.pdf.MergePages(objects, 2), "The document has no page 2.")
	testMergeError(t, split.pdf.MergePages(objects, 1, 1), "Page 1 is listed twice.")
}

func TestMergeAFontAddedToTheObjectsIsWritten(t *testing.T) {
	// A font added to the objects of a PDF, and drawn on one of their pages,
	// was left empty when the objects were merged rather than added (the
	// review of 9 October 2026), and its text was lost.
	objects := testRead(t, testMergeDocument("Existing"))
	font := NewFontForObjects(&objects, bytes.NewReader(testFontBytes(t, "tests/fonts/IBMPlexSans-Regular.ttf")))
	doc := testNewDoc()
	page := NewPageFromObject(doc.pdf, doc.pdf.GetPageObjects(objects)[0])
	page.AddFontResource(font, &objects)
	page.DrawString(font, nil, 12, "Hello", 72, 72)
	page.Complete(&objects)
	if err := doc.pdf.Merge(objects); err != nil {
		t.Fatal(err)
	}
	merged := testRead(t, doc.complete())
	if testFindObject(merged, "/Length1") == nil {
		t.Error("no font program")
	}
	found := false
	for _, obj := range merged {
		if obj.GetValue("/Subtype") == "/Type0" && strings.HasSuffix(obj.GetValue("/BaseFont"), "+IBMPlexSans") {
			found = true
		}
	}
	if !found {
		t.Error("no Type0 font of a subset of IBM Plex Sans")
	}
}

func TestMergeWhatWasDrawnOnAPageThatWasReadIsMerged(t *testing.T) {
	// The content streams that Page.Complete adds have no dictionary, and
	// Merge took them for missing: /Contents [ null 3 0 R null ], and both
	// the drawing and the text of the page were lost (review of 30 October
	// 2026, B1).
	objects := testRead(t, testMergeDocument("Existing"))
	font := NewFontForObjects(&objects, bytes.NewReader(testFontBytes(t, "tests/fonts/IBMPlexSans-Regular.ttf")))
	doc := testNewDoc()
	page := NewPageFromObject(doc.pdf, doc.pdf.GetPageObjects(objects)[0])
	page.AddFontResource(font, &objects)
	page.DrawString(font, nil, 12, "Hello", 72, 72)
	page.Complete(&objects)
	if err := doc.pdf.Merge(objects); err != nil {
		t.Fatal(err)
	}
	merged := testRead(t, doc.complete())
	pageObj := doc.pdf.GetPageObjects(merged)[0]
	numbers := pageObj.getObjectNumbers("/Contents")
	if len(numbers) != 3 {
		t.Fatalf("content streams: want 3, got %v in %v", numbers, pageObj.dict)
	}
	text := ""
	for _, number := range numbers {
		text += string(merged[number-1].GetData())
	}
	if !strings.Contains(text, testHex("Existing")) {
		t.Errorf("the text of the page is lost: %q", text)
	}
	if !strings.Contains(text, "72 720 Td") {
		t.Errorf("the drawing is lost: %q", text)
	}
}

// testOnePagePDF returns a PDF of one page with the entries, a content stream
// as its object 4, and the other objects after it.
func testOnePagePDF(entries string, others ...string) []byte {
	return testPDFWithObjects(append([]string{
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R " + entries + " >>",
		"<< /Length 25 >>\nstream\n0 0 1 rg 10 10 50 50 re f\nendstream"}, others...)...)
}

// testResource returns the value of the name in the dictionary of the
// resources of the first page of the PDF, the value of a reference when it is
// one: the tokens of the object it refers to.
func testResource(t *testing.T, buf []byte, category, name string) []string {
	t.Helper()
	objects := testRead(t, buf)
	page := testNewPDF().GetPageObjects(objects)[0]
	dict := page.GetResourcesObject(objects).dict
	i := slices.Index(dict, category)
	if i == -1 {
		t.Fatalf("no %s in %v", category, dict)
	}
	if isObjectReference(dict, i+1) {
		number, _ := strconv.Atoi(dict[i+1])
		dict = objects[number-1].dict
	} else {
		dict = dict[i:]
	}
	i = slices.Index(dict, name)
	if i == -1 {
		t.Fatalf("no %s in %v", name, dict)
	}
	if isObjectReference(dict, i+1) {
		number, _ := strconv.Atoi(dict[i+1])
		return objects[number-1].dict
	}
	return dict[i+1:]
}

func TestMergeAGraphicsStateOnAPageThatWasReadIsInItsResources(t *testing.T) {
	// The content named a /GS that the resources of the page did not have,
	// so the alpha was lost; the name has to be one the page does not use
	// (review of 30 October 2026, B2).
	for _, merge := range []bool{false, true} {
		objects := testRead(t, testOnePagePDF("/Resources << /ExtGState << /GS1 << /ca 0.1 >> >> >>"))
		doc := testNewDoc()
		page := NewPageFromObject(doc.pdf, doc.pdf.GetPageObjects(objects)[0])
		page.SetGraphicsState(NewGraphicsState().SetAlphaNonStroking(0.5))
		page.FillRect(300, 300, 100, 100)
		page.Complete(&objects)
		var err error
		if merge {
			err = doc.pdf.Merge(objects)
		} else {
			err = doc.pdf.AddObjects(objects)
		}
		if err != nil {
			t.Fatal(err)
		}
		buf := doc.complete()
		if value := testResource(t, buf, "/ExtGState", "/GS2"); value[0] != "<<" || value[3] != "/ca" ||
			value[4] != "0.5" {
			t.Errorf("merge %v: /GS2 is %v", merge, value)
		}
		if value := testResource(t, buf, "/ExtGState", "/GS1"); value[2] != "0.1" {
			t.Errorf("merge %v: /GS1 is %v", merge, value)
		}
		merged := testRead(t, buf)
		found := false
		for _, obj := range merged {
			found = found || strings.Contains(string(obj.GetData()), "/GS2 gs\n")
		}
		if !found {
			t.Errorf("merge %v: the content does not use /GS2", merge)
		}
	}
}

func TestMergeAStampAndOptionalContentOnAPageThatWasReadAreInItsResources(t *testing.T) {
	// The page has to name them past the names it holds (review of
	// 30 October 2026, B2); they are added to its objects, numbered first.
	objects := testRead(t, testOnePagePDF("/Resources << /XObject 5 0 R >>", "<< /Fm9 4 0 R >>"))
	doc := testNewDoc()
	page := NewPageFromObject(doc.pdf, doc.pdf.GetPageObjects(objects)[0])
	stamp := NewStamp(doc.pdf).SetSize(100, 100)
	stamp.Complete()
	stamp.SetLocation(200, 200)
	stamp.DrawOn(page)
	group := NewOptionalContentGroup(doc.pdf, "Layer")
	group.Add(NewRect(300, 300, 100, 100))
	group.DrawOn(page)
	page.Complete(&objects)
	if err := doc.pdf.Merge(objects); err != nil {
		t.Fatal(err)
	}
	buf := doc.complete()
	if value := testResource(t, buf, "/XObject", "/Fm10"); !slices.Contains(value, "/Form") {
		t.Errorf("the stamp is %v", value)
	}
	if value := testResource(t, buf, "/XObject", "/Fm9"); !slices.Contains(value, "/Length") {
		t.Errorf("/Fm9 is %v", value)
	}
	if value := testResource(t, buf, "/Properties", "/OC10"); !slices.Contains(value, "/OCG") {
		t.Errorf("the group is %v", value)
	}
}

// testTwoPagePDF returns a PDF of two pages with no content and no resources
// of their own.
func testTwoPagePDF() []byte {
	return testPDFWithObjects("<< /Type /Catalog /Pages 2 0 R >>", "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>")
}

// testSquareStamp returns a completed stamp of a filled square.
func testSquareStamp(pdf *PDF) *Stamp {
	stamp := NewStamp(pdf).SetSize(50, 50)
	stamp.FillRect(0, 0, 50, 50)
	stamp.Complete()
	stamp.SetLocation(100, 100)
	return stamp
}

// testAddRead adds the objects to the PDF, merged or as they are, completes
// it, checks that every reference of what it wrote resolves, and returns it.
func testAddRead(t *testing.T, doc *testDoc, objects []*PDFobj, merge bool) ([]byte, []*PDFobj) {
	t.Helper()
	var err error
	if merge {
		err = doc.pdf.Merge(objects)
	} else {
		err = doc.pdf.AddObjects(objects)
	}
	if err != nil {
		t.Fatalf("merge %v: %v", merge, err)
	}
	buf := doc.complete()
	written := testRead(t, buf)
	testReferencesResolve(t, written)
	return buf, written
}

// testPageResource returns the object number that the name of the category
// of the resources of the page refers to, or 0.
func testPageResource(page *PDFobj, objects []*PDFobj, category, name string) int {
	dict := page.GetResourcesObject(objects).dict
	i := slices.Index(dict, category)
	if i == -1 {
		return 0
	}
	if isObjectReference(dict, i+1) {
		number, _ := strconv.Atoi(dict[i+1])
		dict = objects[number-1].dict
	}
	j := slices.Index(dict, name)
	if j == -1 || !isObjectReference(dict, j+1) {
		return 0
	}
	number, _ := strconv.Atoi(dict[j+1])
	return number
}

// testCountType returns how many of the objects are of the subtype or type.
func testCountType(objects []*PDFobj, key, value string) int {
	n := 0
	for _, obj := range objects {
		if obj.GetValue(key) == value {
			n++
		}
	}
	return n
}

func TestMergeAStampOnPagesThatWereReadIsWrittenOnceAfterTheirObjects(t *testing.T) {
	// The stamp was written when it was completed, so the objects of the PDF
	// that was read, which keep their numbers, could no longer be added:
	// "object 1 is already taken".
	for _, merge := range []bool{false, true} {
		doc := testNewDoc()
		stamp := testSquareStamp(doc.pdf)
		objects := testRead(t, testTwoPagePDF())
		for _, pageObj := range doc.pdf.GetPageObjects(objects) {
			page := NewPageFromObject(doc.pdf, pageObj)
			stamp.DrawOn(page)
			if content := string(page.getContent()); !strings.Contains(content, "/Fm1 Do\n") {
				t.Errorf("merge %v: content %q", merge, content)
			}
			page.Complete(&objects)
		}
		if n := testCountType(objects, "/Subtype", "/Form"); n != 1 {
			t.Errorf("merge %v: %d stamps in the objects", merge, n)
		}
		// The objects of a second Read get a stamp of their own.
		again := testRead(t, testTwoPagePDF())
		page := NewPageFromObject(doc.pdf, doc.pdf.GetPageObjects(again)[0])
		stamp.DrawOn(page)
		page.Complete(&again)
		if n := testCountType(again, "/Subtype", "/Form"); n != 1 {
			t.Errorf("merge %v: %d stamps in the objects read again", merge, n)
		}
		_, written := testAddRead(t, doc, objects, merge)
		pages := testNewPDF().GetPageObjects(written)
		first := testPageResource(pages[0], written, "/XObject", "/Fm1")
		if first == 0 || first != testPageResource(pages[1], written, "/XObject", "/Fm1") ||
			written[first-1].GetValue("/Subtype") != "/Form" {
			t.Errorf("merge %v: the pages draw %d and %d", merge, first,
				testPageResource(pages[1], written, "/XObject", "/Fm1"))
		}
		if n := testCountType(written, "/Subtype", "/Form"); n != 1 {
			t.Errorf("merge %v: %d stamps written", merge, n)
		}
	}
}

func TestMergeAStampOnANewPageAndAPageThatWasReadIsDrawnOnBoth(t *testing.T) {
	// The objects of an existing PDF can be merged after pages of this
	// document; AddObjects takes no pages of its own.
	for _, newFirst := range []bool{false, true} {
		doc := testNewDoc()
		stamp := testSquareStamp(doc.pdf)
		objects := testRead(t, testOnePagePDF("/Resources << >>"))
		newPage := func() {
			page := NewPage(doc.pdf, letter.Portrait())
			stamp.DrawOn(page)
		}
		if newFirst {
			newPage()
		}
		page := NewPageFromObject(doc.pdf, doc.pdf.GetPageObjects(objects)[0])
		stamp.DrawOn(page)
		page.Complete(&objects)
		if !newFirst {
			newPage()
		}
		_, written := testAddRead(t, doc, objects, true)
		pages := testNewPDF().GetPageObjects(written)
		if len(pages) != 2 {
			t.Fatalf("new first %v: %d pages", newFirst, len(pages))
		}
		for i, page := range pages {
			content := ""
			// The /Contents, a reference or an array of them
			for j := slices.Index(page.dict, "/Contents") + 1; j < len(page.dict); j += 3 {
				if page.dict[j] == "[" {
					j -= 2
					continue
				}
				if !isObjectReference(page.dict, j) {
					break
				}
				number, _ := strconv.Atoi(page.dict[j])
				content += string(written[number-1].GetData())
			}
			names := regexp.MustCompile(`/Fm\d+`).FindAllString(content, -1)
			if len(names) != 1 {
				t.Errorf("new first %v, page %d: content %q", newFirst, i, content)
				continue
			}
			number := testPageResource(page, written, "/XObject", names[0])
			if number == 0 || written[number-1].GetValue("/Subtype") != "/Form" {
				t.Errorf("new first %v, page %d: %s is %d", newFirst, i, names[0], number)
			}
		}
	}
}

func TestMergeALayerOnAPageThatWasReadIsInItsObjectsAndTheOCProperties(t *testing.T) {
	// The group was written when it was first drawn, so the objects of the
	// PDF that was read could no longer be added.
	for _, merge := range []bool{false, true} {
		doc := testNewDoc()
		group := NewOptionalContentGroup(doc.pdf, "Layer")
		group.Add(NewRect(300, 300, 100, 100))
		objects := testRead(t, testTwoPagePDF())
		for _, pageObj := range doc.pdf.GetPageObjects(objects) {
			page := NewPageFromObject(doc.pdf, pageObj)
			group.DrawOn(page)
			if content := string(page.getContent()); !strings.Contains(content, "/OC /OC1 BDC\n") {
				t.Errorf("merge %v: content %q", merge, content)
			}
			page.Complete(&objects)
		}
		_, written := testAddRead(t, doc, objects, merge)
		testOneLayer(t, written, merge)
	}
}

// testOneLayer checks that the pages of the objects draw the one group that
// the /OCProperties of the catalog lists.
func testOneLayer(t *testing.T, written []*PDFobj, merge bool) {
	t.Helper()
	if n := testCountType(written, "/Type", "/OCG"); n != 1 {
		t.Errorf("merge %v: %d groups", merge, n)
	}
	var catalog *PDFobj
	for _, obj := range written {
		if obj.GetValue("/Type") == "/Catalog" {
			catalog = obj
		}
	}
	dict := strings.Join(catalog.dict, " ")
	for _, page := range testNewPDF().GetPageObjects(written) {
		names := []string{}
		dictionary := page.GetResourcesObject(written).dict
		if i := slices.Index(dictionary, "/Properties"); i != -1 {
			names = append(names, dictionary[i+2])
		}
		if len(names) != 1 {
			t.Errorf("merge %v: no /Properties in %v", merge, dictionary)
			continue
		}
		number := testPageResource(page, written, "/Properties", names[0])
		ref := " " + strconv.Itoa(number) + " 0 R"
		if number == 0 || written[number-1].GetValue("/Type") != "/OCG" ||
			!strings.Contains(dict, "/OCGs ["+ref+" ]") || !strings.Contains(dict, "/Order ["+ref) {
			t.Errorf("merge %v: %s is %d, catalog %s", merge, names[0], number, dict)
		}
	}
}

func TestMergeALayerOnANewPageAndAPageThatWasReadIsOneLayer(t *testing.T) {
	for _, newFirst := range []bool{false, true} {
		doc := testNewDoc()
		group := NewOptionalContentGroup(doc.pdf, "Layer")
		group.Add(NewRect(300, 300, 100, 100))
		objects := testRead(t, testOnePagePDF("/Resources << >>"))
		if newFirst {
			group.DrawOn(NewPage(doc.pdf, letter.Portrait()))
		}
		page := NewPageFromObject(doc.pdf, doc.pdf.GetPageObjects(objects)[0])
		group.DrawOn(page)
		page.Complete(&objects)
		if !newFirst {
			group.DrawOn(NewPage(doc.pdf, letter.Portrait()))
		}
		_, written := testAddRead(t, doc, objects, true)
		if n := testCountType(written, "/Type", "/OCG"); n != 1 {
			t.Errorf("new first %v: %d groups", newFirst, n)
		}
		var catalog string
		for _, obj := range written {
			if obj.GetValue("/Type") == "/Catalog" {
				catalog = strings.Join(obj.dict, " ")
			}
		}
		merged := testNewPDF().GetPageObjects(written)[1]
		number := testPageResource(merged, written, "/Properties", "/OC1")
		if number == 0 || !strings.Contains(catalog, "/OCGs [ "+strconv.Itoa(number)+" 0 R ]") {
			t.Errorf("new first %v: /OC1 is %d, catalog %s", newFirst, number, catalog)
		}
	}
}

func TestMergeAPageWithNoResourcesGetsThem(t *testing.T) {
	// A font added to it did nothing, and the text was lost with no error
	// (review of 30 October 2026, B5).
	objects := testRead(t, testOnePagePDF(""))
	font := NewFontForObjects(&objects, bytes.NewReader(testFontBytes(t, "tests/fonts/IBMPlexSans-Regular.ttf")))
	doc := testNewDoc()
	pageObj := doc.pdf.GetPageObjects(objects)[0]
	page := NewPageFromObject(doc.pdf, pageObj)
	page.AddFontResource(font, &objects)
	page.DrawString(font, nil, 12, "Hello", 72, 72)
	page.Complete(&objects)
	if err := doc.pdf.AddObjects(objects); err != nil {
		t.Fatal(err)
	}
	value := testResource(t, doc.complete(), "/Font", "/F"+strconv.Itoa(font.objNumber))
	if !slices.Contains(value, "/Type0") {
		t.Errorf("the font is %v", value)
	}

	objects = testRead(t, testOnePagePDF(""))
	pageObj = testNewPDF().GetPageObjects(objects)[0]
	pageObj.SetGraphicsState(NewGraphicsState().SetAlphaNonStroking(0.5), &objects)
	if resources := pageObj.GetResourcesObject(objects); resources == nil || !slices.Contains(resources.dict, "/GS1") {
		t.Errorf("no graphics state in %v", pageObj.dict)
	}
}

func TestMergeAnImageOnAPageThatWasReadIsInItsResources(t *testing.T) {
	png, err := os.ReadFile(testRepoPath(t, "tests/data/PngSuite/TBRN2C08.PNG"))
	if err != nil {
		t.Fatal(err)
	}
	objects := testRead(t, testOnePagePDF(""))
	image := NewImageForObjects(&objects, bytes.NewReader(png))
	doc := testNewDoc()
	page := NewPageFromObject(doc.pdf, doc.pdf.GetPageObjects(objects)[0])
	page.AddImageResource(image, &objects)
	image.SetLocation(72, 72)
	image.DrawOn(page)
	page.Complete(&objects)
	if err := doc.pdf.AddObjects(objects); err != nil {
		t.Fatal(err)
	}
	buf := doc.complete()
	name := "/Im" + strconv.Itoa(image.objNumber)
	if value := testResource(t, buf, "/XObject", name); !slices.Contains(value, "/Image") {
		t.Errorf("the image is %v", value)
	}
	if contents := testPageContents(testRead(t, buf))[0]; !strings.Contains(contents, name+" Do") {
		t.Errorf("the page does not draw %s:\n%s", name, contents)
	}
}

func TestMergeAPageWithAnEmptyContentsArrayIsDrawnOn(t *testing.T) {
	// An empty array is valid, and it failed the document (review of
	// 30 October 2026, B4).
	objects := testRead(t, testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents [] >>"))
	doc := testNewDoc()
	page := NewPageFromObject(doc.pdf, doc.pdf.GetPageObjects(objects)[0])
	page.DrawLine(10, 10, 100, 100)
	page.Complete(&objects)
	if err := doc.pdf.AddObjects(objects); err != nil {
		t.Fatal(err)
	}
	merged := testRead(t, doc.complete())
	if numbers := testNewPDF().GetPageObjects(merged)[0].getObjectNumbers("/Contents"); len(numbers) != 2 {
		t.Errorf("content streams: want 2, got %v", numbers)
	}
}

func TestMergeThePagesOfAnArrayOfKidsThatIsAnObjectAndOfALeafWithNoType(t *testing.T) {
	// Both gave a PDF of no pages, and no error (review of 30 October 2026,
	// B3). The two are read and merged as the pages they are.
	for _, pdf := range [][]byte{
		testPDFWithObjects(
			"<< /Type /Catalog /Pages 2 0 R >>",
			"<< /Type /Pages /Kids 5 0 R /Count 2 >>",
			"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] >>",
			"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 500] >>",
			"[3 0 R 4 0 R]"),
		testPDFWithObjects(
			"<< /Type /Catalog /Pages 2 0 R >>",
			"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
			"<< /Parent 2 0 R /MediaBox [0 0 200 300] >>",
			"<< /Parent 2 0 R /MediaBox [0 0 400 500] >>"),
	} {
		objects := testRead(t, pdf)
		pages := testNewPDF().GetPageObjects(objects)
		if len(pages) != 2 {
			t.Fatalf("pages: want 2, got %d", len(pages))
		}
		if size := pages[1].GetPageSize(); size.GetWidth() != 400 || size.GetHeight() != 500 {
			t.Errorf("the second page is %v by %v", size.GetWidth(), size.GetHeight())
		}
		doc := testNewDoc()
		if err := doc.pdf.Merge(objects); err != nil {
			t.Fatal(err)
		}
		if merged := testNewPDF().GetPageObjects(testRead(t, doc.complete())); len(merged) != 2 {
			t.Errorf("merged pages: want 2, got %d", len(merged))
		}
	}
}

// testInheritedResources returns a PDF of pages under one node that holds an
// inline /Resources of the fonts, which the pages inherit.
func testInheritedResources(pages, fonts int) []byte {
	resources := []string{"/Resources << /Font <<"}
	for i := 1; i <= fonts; i++ {
		resources = append(resources, fmt.Sprintf("/F%d 3 0 R", i))
	}
	resources = append(resources, ">> >>")
	kids := []string{}
	for i := 0; i < pages; i++ {
		kids = append(kids, fmt.Sprintf("%d 0 R", i+4))
	}
	objects := []string{
		"<< /Type /Catalog /Pages 2 0 R >>",
		fmt.Sprintf("<< /Type /Pages /Kids [%s] /Count %d /MediaBox [0 0 612 792] %s >>",
			strings.Join(kids, " "), pages, strings.Join(resources, " ")),
		"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
	}
	for range pages {
		objects = append(objects, "<< /Type /Page /Parent 2 0 R >>")
	}
	return testPDFWithObjects(objects...)
}

// A large /Resources that pages inherit is shared by them, not copied into
// each, and Merge writes it once, an object that each page refers to: 1,000
// pages under a node of 20,000 fonts took 2.9 GB, and Merge wrote 189 MB
// (review of 11 October 2026, #34).
func TestMergeALargeInheritedResourcesIsWrittenOnce(t *testing.T) {
	source := testInheritedResources(1000, 20000)
	// Reading, the pages and the merge are timed on objects read again for
	// each run, as GetPageObjects changes the objects it reads
	var merged []byte
	elapsed := testShortest(5*time.Second, func() {
		read := testRead(t, source)
		testNewPDF().GetPageObjects(read)
		doc := testNewDoc()
		if err := doc.pdf.Merge(read); err != nil {
			t.Fatal(err)
		}
		merged = doc.complete()
	})
	if elapsed > 5*time.Second {
		t.Errorf("reading, pages and merge took %v", elapsed)
	}
	objects := testRead(t, source)
	pages := testNewPDF().GetPageObjects(objects)
	if len(pages) != 1000 {
		t.Fatalf("%d pages", len(pages))
	}
	first, last := pages[0].inheritedResources, pages[999].inheritedResources
	if len(first) < 80000 || &first[0] != &last[0] {
		t.Errorf("the pages do not share their resources: %d tokens", len(first))
	}
	resources := pages[0].GetResourcesObject(objects)
	if resources == nil || !slices.Contains(resources.GetDict(), "/F20000") {
		t.Error("the resources of a page are not read")
	}
	if len(merged) > 2*len(source) {
		t.Errorf("the merged PDF is %d bytes, of a source of %d", len(merged), len(source))
	}
	written := testNewPDF().GetPageObjects(testRead(t, merged))
	if len(written) != 1000 {
		t.Fatalf("%d pages merged", len(written))
	}
	if r := written[999].GetResourcesObject(testRead(t, merged)); r == nil || !slices.Contains(r.GetDict(), "/F20000") {
		t.Error("a merged page has lost its resources")
	}
}

// A small /Resources that pages inherit is copied into each, as before, and
// a resource added to a page that shares a large one is the page's alone.
func TestMergeASmallInheritedResourcesIsCopiedAndASharedOneIsCopiedWhenChanged(t *testing.T) {
	objects := testRead(t, testInheritedResources(2, 3))
	pages := testNewPDF().GetPageObjects(objects)
	if pages[0].inheritedResources != nil || !slices.Contains(pages[0].GetDict(), "/F3") {
		t.Error("a small /Resources is not copied into the page")
	}
	objects = testRead(t, testInheritedResources(2, 100))
	pages = testNewPDF().GetPageObjects(objects)
	pages[0].AddCoreFontResource(corefont.Helvetica(), &objects)
	if pages[0].inheritedResources != nil || !slices.Contains(pages[0].GetDict(), "/F100") {
		t.Error("the page that a font was added to has no resources of its own")
	}
	if pages[1].inheritedResources == nil || slices.Contains(pages[1].inheritedResources, "/HELVETICA") {
		t.Error("the font added to one page is in the resources of the other")
	}
}

func TestSVGTextOnAPageThatWasReadNeedsAFont(t *testing.T) {
	objects := testRead(t, testMergeDocument("Existing"))
	doc := testNewDoc()
	page := NewPageFromObject(doc.pdf, doc.pdf.GetPageObjects(objects)[0])
	image, err := NewSVGImage(strings.NewReader(`<svg viewBox="0 0 10 10"><text x="1" y="5">Hi</text></svg>`))
	if err != nil {
		t.Fatal(err)
	}
	image.DrawOn(page)
	if doc.pdf.err == nil || !strings.Contains(doc.pdf.err.Error(), "read from a PDF needs a font") {
		t.Errorf("the error is %v", doc.pdf.err)
	}
}

// testInfo returns the information dictionary of the objects, the one the
// trailer names.
func testInfo(objects []*PDFobj) *PDFobj {
	for _, obj := range objects {
		if obj.info {
			return obj
		}
	}
	return nil
}

func TestMergeExceptLeavesTheListedPagesOut(t *testing.T) {
	doc := testNewDoc()
	if err := doc.pdf.MergeExcept(testRead(t, testMergeDocument("A1", "A2", "A3", "A4")), 2, 4); err != nil {
		t.Fatal(err)
	}
	objects := testRead(t, doc.complete())
	testContainsAll(t, testPageContents(objects), "A1", "A3")
	testReferencesResolve(t, objects)
}

func TestMergeExceptRefusesAPageTheDocumentDoesNotHave(t *testing.T) {
	doc := testNewDoc()
	err := doc.pdf.MergeExcept(testRead(t, testMergeDocument("A1", "A2")), 3)
	testMergeError(t, err, "The document has no page 3.")
}

func TestMergeAPageReadIsTurnedBySetRotation(t *testing.T) {
	doc := testNewDoc()
	objects := testRead(t, testMergeDocument("A1", "A2"))
	pages := doc.pdf.GetPageObjects(objects)
	if pages[0].GetRotation() != 0 {
		t.Errorf("rotation: want 0, got %d", pages[0].GetRotation())
	}
	pages[0].SetRotation(-90)
	pages[1].SetRotation(pages[1].GetRotation() + 90)
	pages[1].SetRotation(45) // Ignored
	if err := doc.pdf.Merge(objects); err != nil {
		t.Fatal(err)
	}
	merged := testNewPDF().GetPageObjects(testRead(t, doc.complete()))
	if merged[0].GetRotation() != 270 || merged[1].GetRotation() != 90 {
		t.Errorf("rotations: want 270 and 90, got %d and %d", merged[0].GetRotation(), merged[1].GetRotation())
	}
}

func TestMergeAddedObjectsKeepTheInfoThatIsNotSet(t *testing.T) {
	original := testNewDoc()
	original.pdf.SetTitle("Quarterly report")
	original.pdf.SetAuthor("Writer")
	NewPage(original.pdf, letter.Portrait())
	source := original.complete()
	read := testInfo(testRead(t, source))

	doc := testNewDoc()
	doc.pdf.SetAuthor("Reviewer")
	if err := doc.pdf.AddObjects(testRead(t, source)); err != nil {
		t.Fatal(err)
	}
	info := testInfo(testRead(t, doc.complete()))
	if info == nil {
		t.Fatal("no /Info")
	}
	if info.GetValue("/Title") != read.GetValue("/Title") {
		t.Errorf("title: want %s, got %s", read.GetValue("/Title"), info.GetValue("/Title"))
	}
	if info.GetValue("/Author") == read.GetValue("/Author") || info.GetValue("/Author") == "" {
		t.Errorf("author: got %s", info.GetValue("/Author"))
	}
}
