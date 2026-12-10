// misuse_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"fmt"
	"math"
	"slices"
	"strings"
	"sync"
	"testing"

	"github.com/edragoev1/pdfjet/v9/src/cjkfont"
	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/encryption"
	"github.com/edragoev1/pdfjet/v9/src/letter"
	"github.com/edragoev1/pdfjet/v9/src/pagesize"
	"github.com/edragoev1/pdfjet/v9/src/relationship"
	"github.com/edragoev1/pdfjet/v9/src/structelem"
)

// A program that uses the API the wrong way gets the misuse recorded on the
// PDF, and Complete then refuses to finish the document, so no broken PDF is
// written. Where Java throws at the call, Go records the same message.

const testEarlier = "The PDF was not completed because of an earlier error: "

// testRecorded checks the first misuse recorded on the PDF.
func testRecorded(t *testing.T, pdf *PDF, message string) {
	t.Helper()
	if pdf.err == nil || pdf.err.Error() != message {
		t.Errorf("recorded: want %q, got %v", message, pdf.err)
	}
}

// testRefused checks that Complete refuses the document because of the recorded misuse.
func testRefused(t *testing.T, pdf *PDF, message string) {
	t.Helper()
	testCompleteFails(t, pdf, testEarlier+message)
}

// testCompleteFails checks the error that Complete returns.
func testCompleteFails(t *testing.T, pdf *PDF, message string) {
	t.Helper()
	if err := pdf.Complete(); err == nil || err.Error() != message {
		t.Errorf("Complete: want %q, got %v", message, err)
	}
}

func TestMisuseANumberThatIsNotFiniteOrTooLargeIsRefused(t *testing.T) {
	for _, bad := range []float32{float32(math.NaN()), float32(math.Inf(1)), -1e30, 2147483648} {
		pdf := testNewPDF()
		page := NewPage(pdf, letter.Portrait())
		page.DrawLine(10, 10, bad, 200)
		testRecorded(t, pdf, "A coordinate, size or width is NaN, infinite or too large for a PDF.")
		// The number is written 0, so that the operator keeps its operands
		// and the content stream is valid syntax whatever the reader does
		// with it.
		if content := testContent(page); content != "10 782 m\n0 592 l\nS\n" {
			t.Errorf("content %q", content)
		}
		testRefused(t, pdf, "A coordinate, size or width is NaN, infinite or too large for a PDF.")
	}
	page := testNewPage()
	page.DrawLine(0, 0, 100000000, 0)
	if content := testContent(page); !strings.Contains(content, "100000000 792 l\n") {
		t.Errorf("content %q", content)
	}
	if page.pdf.err != nil {
		t.Error(page.pdf.err)
	}
}

func TestMisuseANaNFontSizeIsRefused(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	page := NewPage(pdf, letter.Portrait())
	font.SetSize(float32(math.NaN()))
	NewTextLine(font, "Hello").SetLocation(50, 50).DrawOn(page)
	testRecorded(t, pdf, "A coordinate, size or width is NaN, infinite or too large for a PDF.")
}

func TestMisuseADashPatternIsAnArrayAndAPhase(t *testing.T) {
	page := testNewPage()
	page.SetStrokeDashPattern("[] 0")
	page.SetStrokeDashPattern("[3 3] 0")
	page.SetStrokeDashPattern(" [2.5 .5 1]  0.5 ")
	if content := testContent(page); !strings.HasSuffix(content, " [2.5 .5 1]  0.5  d\n") || page.pdf.err != nil {
		t.Errorf("content %q, error %v", content, page.pdf.err)
	}
	for _, bad := range []string{"3 3", "[3 3]", "[a] 0", "[0 0] 0", "[-1 2] 0", "[3-3] 0", "[1.5.5] 0", "[3 3] 0 ET",
		""} {
		pdf := testNewPDF()
		page2 := NewPage(pdf, letter.Portrait())
		page2.SetStrokeDashPattern(bad)
		testRecorded(t, pdf, "The dash pattern \""+bad+"\" is not an array of non-negative numbers, "+
			"not all zero, followed by a phase, such as \"[3 3] 0\".")
		if content := testContent(page2); content != "" {
			t.Errorf("%q wrote %q", bad, content)
		}
	}
}

func TestMisuseANegativePenWidthIsRefused(t *testing.T) {
	page := testNewPage()
	page.SetPenWidth(-2)
	testRecorded(t, page.pdf, "The pen width cannot be negative.")
	if content := testContent(page); content != "" {
		t.Errorf("content %q", content)
	}
	page2 := testNewPage()
	page2.SetPenWidth(0)
	if page2.pdf.err != nil {
		t.Error(page2.pdf.err)
	}
}

func TestMisuseTheGraphicsStatesMustBePaired(t *testing.T) {
	page := testNewPage()
	page.RestoreGraphicsState()
	testRecorded(t, page.pdf, "RestoreGraphicsState was called without a matching SaveGraphicsState.")
	if content := testContent(page); content != "" {
		t.Errorf("content %q", content)
	}

	pdf2 := testNewPDF()
	NewPage(pdf2, letter.Portrait()).SaveGraphicsState()
	NewPage(pdf2, letter.Portrait())
	testRecorded(t, pdf2, "A page ends with a SaveGraphicsState that has no RestoreGraphicsState.")

	pdf3 := testNewPDF()
	NewPage(pdf3, letter.Portrait()).SaveGraphicsState()
	testCompleteFails(t, pdf3, "A page ends with a SaveGraphicsState that has no RestoreGraphicsState.")
}

func TestMisuseTheMarkedContentMustBePaired(t *testing.T) {
	for _, level := range []compliance.Compliance{compliance.PDF_1_7, compliance.PDF_UA_1} {
		pdf := testNewPDF()
		pdf.SetCompliance(level).SetTitle("Test")
		NewPage(pdf, letter.Portrait()).AddEMC()
		testRecorded(t, pdf, "AddEMC was called without a matching AddBDC or AddArtifactBMC.")

		pdf2 := testNewPDF()
		pdf2.SetCompliance(level).SetTitle("Test")
		NewPage(pdf2, letter.Portrait()).AddBDC(structelem.P, "", "x", "x")
		testCompleteFails(t, pdf2, "A page ends with an AddBDC or AddArtifactBMC that has no AddEMC.")

		doc3 := testNewDoc()
		doc3.pdf.SetCompliance(level).SetTitle("Test")
		page3 := NewPage(doc3.pdf, letter.Portrait())
		page3.AddArtifactBMC()
		page3.AddEMC()
		if err := doc3.pdf.Complete(); err != nil {
			t.Error(err)
		}
	}
}

func TestMisuseAWrittenPageCannotBeDrawnOn(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	page1 := NewPage(pdf, letter.Portrait())
	NewPage(pdf, letter.Portrait())
	NewTextLine(font, "Late").SetLocation(50, 50).DrawOn(page1)
	message := "The page was already written to the PDF: draw on a page before " +
		"creating the next page or completing the PDF."
	testRecorded(t, pdf, message)
	testRefused(t, pdf, message)
}

func TestMisuseCompleteFinishesADocumentOnce(t *testing.T) {
	doc := testNewDoc()
	NewPage(doc.pdf, letter.Portrait())
	if err := doc.pdf.Complete(); err != nil {
		t.Fatal(err)
	}
	NewPage(doc.pdf, letter.Portrait())
	testRecorded(t, doc.pdf, "The PDF was already completed.")
	testCompleteFails(t, doc.pdf, "Complete was already called.")
}

func TestMisuseADocumentNeedsAPage(t *testing.T) {
	testCompleteFails(t, testNewPDF(), "A PDF needs at least one page.")
}

func TestMisuseAPageIsAddedOnceAndToItsOwnDocument(t *testing.T) {
	pdf := testNewPDF()
	page := NewPageDetached(pdf, letter.Portrait())
	pdf.AddPage(page)
	pdf.AddPage(page)
	testRecorded(t, pdf, "The page was already added to the PDF.")
	if len(pdf.pages) != 1 {
		t.Errorf("pages %d", len(pdf.pages))
	}

	pdf2 := testNewPDF()
	pdf2.AddPage(NewPageDetached(testNewPDF(), letter.Portrait()))
	testRecorded(t, pdf2, "The page belongs to another PDF.")
}

// A font of another PDF is refused and not changed: drawing it records no
// glyph and no character in it, as the race detector found 9 data races
// when one font was drawn on 4 PDFs at once (review of 12 October 2026,
// R23).
func TestMisuseAFontOfAnotherPDFIsNotChanged(t *testing.T) {
	other := testNewPDF()
	font := testTrueTypeFont(t, other)
	used := slices.Clone(font.program.used.words)
	var wg sync.WaitGroup
	for range 4 {
		wg.Add(1)
		go func() {
			defer wg.Done()
			page := testNewPage()
			NewTextLine(font, "Hello, world").SetLocation(50, 50).DrawOn(page)
			NewTextLine(font, "שלום عالم").SetLocation(50, 80).DrawOn(page)
			testRecorded(t, page.pdf, "The font belongs to another PDF.")
		}()
	}
	wg.Wait()
	if !slices.Equal(used, font.program.used.words) || font.program.chars != [256]*[256]rune{} {
		t.Errorf("the font of another PDF was changed: characters recorded")
	}
}

func TestMisuseFontsImagesStampsAndGroupsBelongToOneDocument(t *testing.T) {
	other := testNewPDF()
	font := testHelvetica(other)

	page := testNewPage()
	NewTextLine(font, "Hello").SetLocation(50, 50).DrawOn(page)
	testRecorded(t, page.pdf, "The font belongs to another PDF.")

	image := NewImageFromFile(other, testRepoPath(t, "tests/data/PngSuite/BASN2C08.PNG"))
	page = testNewPage()
	image.SetLocation(50, 50).DrawOn(page)
	testRecorded(t, page.pdf, "The image belongs to another PDF.")

	stamp := NewStamp(other).SetSize(50, 50)
	stamp.Complete()
	page = testNewPage()
	stamp.DrawOn(page)
	testRecorded(t, page.pdf, "The stamp belongs to another PDF.")

	pdf := testNewPDF()
	NewStamp(pdf).SetSize(50, 50).AddFont(font)
	testRecorded(t, pdf, "The font belongs to another PDF.")

	group := NewOptionalContentGroup(other, "Layer")
	group.Add(NewRect(0, 0, 1, 1))
	page = testNewPage()
	group.DrawOn(page)
	testRecorded(t, page.pdf, "The optional content group belongs to another PDF.")
}

func TestMisuseAStampIsCompletedOnceBeforeItIsDrawn(t *testing.T) {
	page := testNewPage()
	NewStamp(page.pdf).SetSize(50, 50).DrawOn(page)
	testRecorded(t, page.pdf, "Call Complete on the stamp before drawing it.")

	pdf2 := testNewPDF()
	stamp2 := NewStamp(pdf2).SetSize(50, 50)
	stamp2.Complete()
	stamp2.Complete()
	testRecorded(t, pdf2, "Complete was already called on the stamp.")

	pdf3 := testNewPDF()
	stamp3 := NewStamp(pdf3).SetSize(50, 50)
	stamp3.Complete()
	stamp3.DrawRect(0, 0, 10, 10)
	testRecorded(t, pdf3, "The stamp was already completed.")
}

func TestMisuseStampTextAddsItsFont(t *testing.T) {
	doc := testNewDoc()
	font := NewFontFromFile(doc.pdf, testRepoPath(t, "fonts/IBMPlexSans/IBMPlexSans-Regular.otf"))
	core := testHelvetica(doc.pdf)
	stamp := NewStamp(doc.pdf).SetSize(100, 50)
	stamp.DrawText(core, 12, 5, 20, "Paid")
	testRecorded(t, doc.pdf, "A stamp draws text with an embedded font, not a core or CJK font.")
	stamp.DrawText(font, 12, 5, 20, "Paid")
	stamp.Complete()
	if err := doc.writer.Flush(); err != nil {
		t.Fatal(err)
	}
	want := fmt.Sprintf("/Font <<\n/F%d %d 0 R\n", font.objNumber, font.objNumber)
	if raw := doc.buf.String(); !strings.Contains(raw, want) {
		t.Errorf("no %q", want)
	}
}

func TestMisuseEncryptionAndComplianceComeBeforeTheContent(t *testing.T) {
	pdf := testNewPDF()
	testHelvetica(pdf)
	enc, err := NewEncryption(pdf, encryption.NewPasswords(), encryption.NewPermissions())
	if enc != nil || err == nil ||
		err.Error() != "Set the encryption before adding fonts, images or pages to the PDF." {
		t.Errorf("NewEncryption: %v %v", enc, err)
	}
	testRecorded(t, pdf, "Set the encryption before adding fonts, images or pages to the PDF.")

	pdfB := testNewPDF()
	testHelvetica(pdfB)
	pdfB.SetCompliance(compliance.PDF_1_7) // No change.
	if pdfB.err != nil {
		t.Error(pdfB.err)
	}
	pdfB.SetCompliance(compliance.PDF_UA_1).SetTitle("Test")
	testRecorded(t, pdfB, "Set the compliance before adding fonts, images or pages to the PDF.")
	if pdfB.GetCompliance() != compliance.PDF_1_7 {
		t.Error("the compliance changed")
	}

	pdf2 := testNewPDF()
	NewPageDetached(pdf2, letter.Portrait())
	pdf2.SetCompliance(compliance.PDF_UA_1).SetTitle("Test")
	testRecorded(t, pdf2, "Set the compliance before adding fonts, images or pages to the PDF.")

	pdf3 := testNewPDF()
	enc3, err := NewEncryption(pdf3, encryption.NewPasswords(), encryption.NewPermissions())
	if err != nil {
		t.Fatal(err)
	}
	testHelvetica(pdf3)
	pdf3.SetEncryption(enc3)
	testRecorded(t, pdf3, "Set the encryption before adding fonts, images or pages to the PDF.")
}

func TestMisuseAPageIsFromThreeTo14400PointsWideAndHigh(t *testing.T) {
	for _, good := range []pagesize.PageSize{pagesize.NewPageSize(3, 3), pagesize.NewPageSize(14400, 14400)} {
		pdf := testNewPDF()
		NewPage(pdf, good)
		if pdf.err != nil {
			t.Error(pdf.err)
		}
	}
	for _, bad := range []pagesize.PageSize{
		pagesize.NewPageSize(0, 0), pagesize.NewPageSize(612, 2),
		pagesize.NewPageSize(14401, 792), pagesize.NewPageSize(float32(math.NaN()), 792)} {
		pdf := testNewPDF()
		NewPage(pdf, bad)
		testRecorded(t, pdf, "A page must be from 3 to 14400 points wide and high.")
	}
}

func TestMisuseTheXmpMetadataLeavesOutControlCharacters(t *testing.T) {
	doc := testNewDoc()
	doc.pdf.SetCompliance(compliance.PDF_UA_1).SetTitle("Test")
	doc.pdf.SetTitle("Report\x01 2026\uFFFF \xff")
	NewPage(doc.pdf, letter.Portrait())
	raw := string(doc.complete())
	if !strings.Contains(raw, "<rdf:li xml:lang=\"x-default\">Report 2026 </rdf:li>") {
		t.Error("the title in the XMP metadata keeps characters XML does not allow")
	}
}

func TestMisuseAZeroSizeImageStampOrContainerDrawsNothing(t *testing.T) {
	page := testNewPage()
	image := NewImageFromFile(page.pdf, testRepoPath(t, "tests/data/PngSuite/BASN2C08.PNG"))
	image.ScaleBy(0)
	image.SetLocation(50, 50).DrawOn(page)
	stamp := NewStamp(page.pdf).SetSize(50, 50)
	stamp.Complete()
	stamp.ScaleBy(0).SetLocation(50, 50).DrawOn(page)
	container := NewContainer(100, 100)
	container.Add(NewRect(0, 0, 10, 10))
	container.ScaleBy(0).SetLocation(50, 50).DrawOn(page)
	if content := testContent(page); strings.Contains(content, " cm\n") {
		t.Errorf("content %q", content)
	}
	if page.pdf.err != nil {
		t.Error(page.pdf.err)
	}
}

func TestMisuseStampTextNeedsAFont(t *testing.T) {
	pdf := testNewPDF()
	NewStamp(pdf).SetSize(100, 50).DrawTextUsingParams(NewTextParameters().SetText("Paid"))
	testRecorded(t, pdf, "Stamp text needs a font and a text.")

	pdf2 := testNewPDF()
	NewStamp(pdf2).SetSize(100, 50).DrawTextUsingParams(nil)
	testRecorded(t, pdf2, "Stamp text needs a font and a text.")
}

// testExistingObjects returns the objects of a small PDF, as Read returns them.
func testExistingObjects(t *testing.T) []*PDFobj {
	t.Helper()
	return testRead(t, testMergeDocument("Existing"))
}

func TestMisuseTheObjectsOfAnExistingPdfComeBeforeTheContent(t *testing.T) {
	objects := testExistingObjects(t)
	message := "Add the objects of an existing PDF before fonts, images or pages " +
		"are added to the PDF: object 1 is already taken."

	pdf := testNewPDF()
	testHelvetica(pdf) // Object 1, which the objects would replace.
	pdf.AddResourceObjects(objects)
	testRefused(t, pdf, message)

	pdf2 := testNewPDF()
	testHelvetica(pdf2)
	if err := pdf2.AddObjects(objects); err == nil || err.Error() != message {
		t.Errorf("AddObjects: %v", err)
	}

	// An embedded font only reserves its number, written at Complete: the
	// objects could take it too (the review of 9 October 2026).
	pdf3 := testNewPDF()
	NewFontFromFile(pdf3, testRepoPath(t, "fonts/IBMPlexSans/IBMPlexSans-Regular.otf"))
	if err := pdf3.AddObjects(objects); err == nil || err.Error() != message {
		t.Errorf("AddObjects after an embedded font: %v", err)
	}

	// The objects first, and the font after them.
	doc := testNewDoc()
	doc.pdf.AddResourceObjects(objects)
	testHelvetica(doc.pdf)
	NewPage(doc.pdf, letter.Portrait())
	doc.complete()
}

func TestMisuseTheObjectsOfAnExistingPdfCannotBeAddedToAnEncryptedPdf(t *testing.T) {
	objects := testExistingObjects(t)
	pdf := testNewPDF()
	enc, err := NewEncryption(pdf, encryption.NewPasswords(), encryption.NewPermissions())
	if err != nil {
		t.Fatal(err)
	}
	pdf.SetEncryption(enc)
	pdf.AddResourceObjects(objects)
	testRefused(t, pdf, "The objects of an existing PDF cannot be added to an encrypted PDF.")
}

func TestMisuseAPdfACannotBeEncrypted(t *testing.T) {
	pdf := testNewPDF()
	pdf.SetCompliance(compliance.PDF_A_2B)
	enc, err := NewEncryption(pdf, encryption.NewPasswords(), encryption.NewPermissions())
	if err != nil {
		t.Fatal(err)
	}
	pdf.SetEncryption(enc)
	testRefused(t, pdf, "A PDF/A document cannot be encrypted.")

	// Nor one that is PDF/UA too
	pdf2 := testNewPDF()
	pdf2.SetCompliance(compliance.PDF_A_3A_UA_1).SetTitle("Test")
	enc2, err := NewEncryption(pdf2, encryption.NewPasswords(), encryption.NewPermissions())
	if err != nil {
		t.Fatal(err)
	}
	pdf2.SetEncryption(enc2)
	testRefused(t, pdf2, "A PDF/A document cannot be encrypted.")

	// A PDF/UA document can be.
	doc := testNewDoc()
	doc.pdf.SetCompliance(compliance.PDF_UA_1).SetTitle("Test")
	enc, err = NewEncryption(doc.pdf, encryption.NewPasswords(), encryption.NewPermissions())
	if err != nil {
		t.Fatal(err)
	}
	doc.pdf.SetEncryption(enc)
	doc.pdf.SetTitle("Title")
	NewPage(doc.pdf, letter.Portrait())
	doc.complete()
}

// Set after the encryption, a PDF/A compliance is refused for what it is, and
// another compliance for the order, since the encryption is written for it.
func TestMisuseTheComplianceIsSetBeforeTheEncryption(t *testing.T) {
	pdf := testNewPDF()
	enc, err := NewEncryption(pdf, encryption.NewPasswords(), encryption.NewPermissions())
	if err != nil {
		t.Fatal(err)
	}
	pdf.SetEncryption(enc)
	pdf.SetCompliance(compliance.PDF_A_2B)
	testRefused(t, pdf, "A PDF/A document cannot be encrypted.")

	ua := testNewPDF()
	enc, err = NewEncryption(ua, encryption.NewPasswords(), encryption.NewPermissions())
	if err != nil {
		t.Fatal(err)
	}
	ua.SetEncryption(enc)
	ua.SetCompliance(compliance.PDF_UA_1).SetTitle("Test")
	testRefused(t, ua, "Set the compliance before the encryption, which is written for it.")
}

// A structure type or a relationship that is not one of theirs is refused:
// both are strings, and any one was written raw, "P /Bogus (x" as the type of
// an element and in the content (review of 17 October 2026).
func TestAStructureTypeOrRelationshipThatIsNotOneIsRefused(t *testing.T) {
	pdf := testNewPDF()
	pdf.SetCompliance(compliance.PDF_UA_1).SetTitle("Test")
	page := NewPage(pdf, letter.Portrait())
	page.AddBDC(structelem.StructElem("P /Bogus (x"), "en-US", "", "")
	page.AddEMC()
	testRecorded(t, pdf, `The structure type "P /Bogus (x" is not one: use one of structelem's.`)
	if content := testContent(page); strings.Contains(content, "Bogus") {
		t.Errorf("the structure type was written: %q", content)
	}

	pdf = testNewPDF()
	NewEmbeddedFileWithRelationship(pdf, "a.xml", strings.NewReader("<a/>"), false,
		"text/xml", relationship.Relationship("/Data /Bogus"), "")
	testRecorded(t, pdf,
		`The relationship "/Data /Bogus" is not one: use relationship.Source, Data, Alternative, Supplement or Unspecified.`)
}

type testFailingReader struct{}

func (testFailingReader) Read([]byte) (int, error) { return 0, fmt.Errorf("the disk failed") }

// An embedded file whose stream cannot be read is not the PDF's: it was left
// in the list, with no object (review of 17 October 2026).
func TestAnEmbeddedFileThatCannotBeReadIsNotThePDFs(t *testing.T) {
	pdf := testNewPDF()
	func() {
		defer func() { _ = recover() }()
		NewEmbeddedFileWithRelationship(pdf, "a.xml", testFailingReader{}, false, "text/xml", relationship.Data, "")
	}()
	if len(pdf.embeddedFiles) != 0 {
		t.Errorf("the file that could not be read is the PDF's")
	}
}

// The first page of a big table is a page of its PDF: one of another PDF was
// drawn on, its mistakes recorded on the other (review of 17 October 2026).
func TestABigTableStartsOnlyOnAPageOfItsPDF(t *testing.T) {
	pdf := testNewPDF()
	font := testHelvetica(pdf)
	foreign := NewPage(testNewPDF(), letter.Portrait())
	NewBigTable(pdf, font, font, letter.Portrait()).SetFirstPage(foreign, 100)
	testRecorded(t, pdf, "The page belongs to another PDF.")
}

// A compliance or a CJK font that is not one is refused: the compliance any
// number, the font after half its objects were written (review of 17
// October 2026).
func TestAComplianceOrCJKFontThatIsNotOneIsRefused(t *testing.T) {
	pdf := testNewPDF()
	pdf.SetCompliance(compliance.Compliance(42))
	testRecorded(t, pdf, "The compliance 42 is not one: use one of the compliance package's.")

	pdf = testNewPDF()
	func() {
		defer func() {
			if recover() == nil {
				t.Errorf("an unknown CJK font is taken")
			}
		}()
		NewCJKFont(pdf, cjkfont.Font(9))
	}()
	if pdf.getObjNumber() != 0 {
		t.Errorf("the unknown CJK font wrote %d objects", pdf.getObjNumber())
	}
}

// The numbers of a /MediaBox are in decimal, as in the four ports: Java read
// 595f and hex, and Go and Swift hex (review of 17 October 2026).
func TestTheNumbersOfAMediaBoxAreInDecimal(t *testing.T) {
	for _, width := range []string{"595f", "0x253p0", "595d"} {
		page := newPDFobj()
		page.dict = []string{"<<", "/Type", "/Page", "/MediaBox", "[", "0", "0", width, "842", "]", ">>"}
		if got := page.GetPageSize(); got != letter.Portrait() {
			t.Errorf("%s: %v", width, got)
		}
	}
}

// A number in decimal, as the four ports read one of an image object or of a
// /MediaBox (review of 17 October 2026).
func TestADecimalNumber(t *testing.T) {
	for _, text := range []string{"1", "-1.5", ".5", "5.", "1e3", "1E-3", "+.5e+2", "0012"} {
		if !isDecimalNumber(text) {
			t.Errorf("%q is not taken", text)
		}
	}
	for _, text := range []string{"", "+", ".", "-.", "e3", "1e", "1e+", "0x10", "1f", " 1", "1 ", "1_0", "inf", "NaN",
		"1.2.3"} {
		if isDecimalNumber(text) {
			t.Errorf("%q is taken", text)
		}
	}
}

// NaN and absurd sizes are the port's error, not a hang or a crash (the review
// of 30 October 2026, G6 to G8).
func TestMisuseNaNAndAbsurdSizesAreRefused(t *testing.T) {
	pdf := testNewPDF()
	frame := NewTextFrame(testHelvetica(pdf), []string{"Hello frame text"}).SetWidth(120).SetHeight(200)
	frame.SetLocation(float32(math.NaN()), float32(math.NaN()))
	for frame.HasMoreText() {
		frame.DrawOn(NewPage(pdf, testLetterPortrait()))
	}
	testRefused(t, pdf, "The text frame's location and size must be numbers, not NaN or infinite.")

	pdf = testNewPDF()
	font := testHelvetica(pdf)
	NewBarChart(font, font).SetCategories("a").AddSeries("one", []float32{1}).SetFractionDigits(1 << 30).
		DrawOn(NewPage(pdf, testLetterPortrait()))
	testRefused(t, pdf, "The fraction digits of a chart are at most 100.")

	pdf = testNewPDF()
	font = testHelvetica(pdf)
	NewSimpleBarChart(font, font).Add("a", 1).SetFractionDigits(1 << 30).DrawOn(NewPage(pdf, testLetterPortrait()))
	testRefused(t, pdf, "The fraction digits of a chart are at most 100.")

	for _, size := range []float32{float32(math.NaN()), float32(math.Inf(1)), 1e30} {
		pdf = testNewPDF()
		font = testHelvetica(pdf)
		NewSimpleLineChart(font, font).SetSize(size, size).SetCategories("a", "b").
			AddLine("one", []float32{1, 2}).DrawOn(NewPage(pdf, testLetterPortrait()))
		testRefused(t, pdf, "A coordinate, size or width is NaN, infinite or too large for a PDF.")
	}
}

// An annotation drawn on a page read from a PDF was lost without a word, as
// the page keeps its own /Annots (9.2.4).
func TestAnAnnotationOnAPageReadFromAPDFIsRefused(t *testing.T) {
	objects := testRead(t, testPDFWithObjects(
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"))
	pdf := testNewPDF()
	page := NewPageFromObject(pdf, pdf.GetPageObjects(objects)[0])
	note := NewTextAnnotation()
	note.SetLocation(70, 70)
	note.SetSize(24, 24)
	note.SetContents("A note")
	note.DrawOn(page)
	message := "A page read from a PDF cannot take annotations, links or attached files: " +
		"PDFjet draws on such a page, and keeps the annotations it has."
	testRecorded(t, pdf, message)
	testRefused(t, pdf, message)
}
