// readpageannotation_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"strconv"
	"strings"
	"testing"
)

// An annotation drawn on a page read from a PDF joins the page's own
// annotations: they were lost without a word until 9.2.4.

const (
	testReadCatalog = "<< /Type /Catalog /Pages 2 0 R >>"
	testReadPages   = "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"
)

// testAnnotated draws a note at 70, 100 on the first page of the PDF, adds
// or merges its objects, and returns the objects of the PDF written.
func testAnnotated(t *testing.T, merge bool, objects ...string) []*PDFobj {
	t.Helper()
	read := testRead(t, testPDFWithObjects(objects...))
	doc := testNewDoc()
	page := NewPageFromObject(doc.pdf, doc.pdf.GetPageObjects(read)[0])
	note := NewTextAnnotation()
	note.SetLocation(70, 100)
	note.SetSize(24, 24)
	note.SetTitle("Reviewer")
	note.SetContents("Check this date.")
	note.DrawOn(page)
	page.Complete(&read)
	var err error
	if merge {
		err = doc.pdf.Merge(read)
	} else {
		err = doc.pdf.AddObjects(read)
	}
	if err != nil {
		t.Fatal(err)
	}
	return testRead(t, doc.complete())
}

// testAnnots returns the numbers of the annotations of the first page, of its
// array or of the array that is an object of its own.
func testAnnots(objects []*PDFobj) []int {
	page := testNewPDF().GetPageObjects(objects)[0]
	value := page.valueTokens("/Annots")
	if len(value) == 3 && value[2] == "R" {
		array := objectAt(objects, value[0])
		open := -1
		end := -1
		for i, token := range array.dict {
			if token == "[" && open == -1 {
				open = i
			}
			if token == "]" {
				end = i
			}
		}
		value = array.dict[open : end+1]
	}
	var numbers []int
	for i := 0; i+2 < len(value); i++ {
		if value[i+2] == "R" {
			n, _ := strconv.Atoi(value[i])
			numbers = append(numbers, n)
			i += 2
		}
	}
	return numbers
}

// testNoteRect returns the rectangle of the note among the annotations, or "".
func testNoteRect(objects []*PDFobj) string {
	for _, number := range testAnnots(objects) {
		if obj := objectNumbered(objects, number); obj != nil && obj.GetValue("/Subtype") == "/Text" {
			return obj.GetValue("/Rect")
		}
	}
	return ""
}

func TestReadPageAnnotationAPageWithNoAnnotationsGetsTheNote(t *testing.T) {
	for _, merge := range []bool{false, true} {
		objects := testAnnotated(t, merge, testReadCatalog, testReadPages,
			"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>")
		if n := len(testAnnots(objects)); n != 1 {
			t.Errorf("merge %v: %d annotations", merge, n)
		}
		if rect := testNoteRect(objects); rect != "[ 70 668 94 692 ]" {
			t.Errorf("merge %v: the note's /Rect is %q", merge, rect)
		}
	}
}

func TestReadPageAnnotationAPageKeepsItsAnnotationsAndGetsTheNote(t *testing.T) {
	for _, merge := range []bool{false, true} {
		objects := testAnnotated(t, merge, testReadCatalog, testReadPages,
			"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> /Annots [4 0 R] >>",
			"<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] >>")
		if n := len(testAnnots(objects)); n != 2 {
			t.Errorf("merge %v: %d annotations", merge, n)
		}
		if rect := testNoteRect(objects); rect != "[ 70 668 94 692 ]" {
			t.Errorf("merge %v: the note's /Rect is %q", merge, rect)
		}
	}
}

func TestReadPageAnnotationAnArrayThatIsAnObjectOfItsOwnGetsTheNote(t *testing.T) {
	for _, merge := range []bool{false, true} {
		objects := testAnnotated(t, merge, testReadCatalog, testReadPages,
			"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> /Annots 4 0 R >>",
			"[5 0 R]",
			"<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] >>")
		if n := len(testAnnots(objects)); n != 2 {
			t.Errorf("merge %v: %d annotations", merge, n)
		}
		if rect := testNoteRect(objects); rect != "[ 70 668 94 692 ]" {
			t.Errorf("merge %v: the note's /Rect is %q", merge, rect)
		}
	}
}

func TestReadPageAnnotationAnAnnotationThatIsADictionaryInTheArrayStays(t *testing.T) {
	objects := testAnnotated(t, false, testReadCatalog, testReadPages,
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> "+
			"/Annots [<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] >>] >>")
	annots := strings.Join(testNewPDF().GetPageObjects(objects)[0].valueTokens("/Annots"), " ")
	if !strings.Contains(annots, "/Square") {
		t.Errorf("the square is gone: %s", annots)
	}
	if rect := testNoteRect(objects); rect != "[ 70 668 94 692 ]" {
		t.Errorf("the note's /Rect is %q", rect)
	}
}

func TestReadPageAnnotationTheNoteIsPlacedFromTheCornerOfTheMediaBox(t *testing.T) {
	// The content is drawn from the corner of the /MediaBox; the note was
	// not, and sat 100 points off it.
	objects := testAnnotated(t, false, testReadCatalog, testReadPages,
		"<< /Type /Page /Parent 2 0 R /MediaBox [100 100 712 892] /Resources << >> >>")
	if rect := testNoteRect(objects); rect != "[ 170 768 194 792 ]" {
		t.Errorf("the note's /Rect is %q", rect)
	}
}
