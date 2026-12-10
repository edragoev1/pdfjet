/**
 * ReadPageAnnotationTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

/// An annotation drawn on a page read from a PDF joins the page's own
/// annotations: they were lost without a word until 9.2.4.
@Suite struct ReadPageAnnotationTests {
    private let catalog = "<< /Type /Catalog /Pages 2 0 R >>"
    private let pages = "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"

    // Draws a note at 70, 100 on the first page of the PDF, adds or merges its
    // objects, and returns the objects of the PDF written.
    private func annotated(_ objects: [String], merge: Bool) throws -> [PDFobj] {
        var read = try TestSupport.read(TestSupport.pdfWithObjects(objects))
        let memory = MemoryPDF()
        let page = Page(memory.pdf, memory.pdf.getPageObjects(from: read)[0])
        let note = TextAnnotation()
        _ = note.setLocation(70, 100)
        _ = note.setSize(24, 24)
        _ = note.setTitle("Reviewer")
        _ = note.setContents("Check this date.")
        _ = note.drawOn(page)
        page.complete(&read)
        if merge {
            try memory.pdf.merge(read)
        } else {
            try memory.pdf.addObjects(read)
        }
        try memory.pdf.complete()
        return try TestSupport.read(memory.bytes)
    }

    // The object of the number, or nil.
    private func object(_ objects: [PDFobj], _ number: Int) -> PDFobj? {
        return number >= 1 && number <= objects.count ? objects[number - 1] : nil
    }

    // The numbers of the annotations of the first page, of its array or of the
    // array that is an object of its own.
    private func annots(_ objects: [PDFobj]) -> [Int] {
        let page = PDF().getPageObjects(from: objects)[0]
        var value = page.valueTokens("/Annots")
        if value.count == 3 && value[2] == "R", let array = object(objects, Int(value[0])!) {
            let open = array.dict.firstIndex(of: "[")!
            let end = array.dict.lastIndex(of: "]")!
            value = Array(array.dict[open...end])
        }
        var numbers = [Int]()
        var i = 0
        while i + 2 < value.count {
            if value[i + 2] == "R", let n = Int(value[i]) {
                numbers.append(n)
                i += 3
            } else {
                i += 1
            }
        }
        return numbers
    }

    // The rectangle of the note among the annotations, or "".
    private func noteRect(_ objects: [PDFobj]) -> String {
        for number in annots(objects) {
            if let obj = object(objects, number), obj.getValue("/Subtype") == "/Text" {
                return obj.getValue("/Rect")
            }
        }
        return ""
    }

    @Test func aPageWithNoAnnotationsGetsTheNote() throws {
        for merge in [false, true] {
            let objects = try annotated([catalog, pages,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"], merge: merge)
            #expect(annots(objects).count == 1)
            #expect(noteRect(objects) == "[ 70 668 94 692 ]")
        }
    }

    @Test func aPageKeepsItsAnnotationsAndGetsTheNote() throws {
        for merge in [false, true] {
            let objects = try annotated([catalog, pages,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> /Annots [4 0 R] >>",
                "<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] >>"], merge: merge)
            #expect(annots(objects).count == 2)
            #expect(noteRect(objects) == "[ 70 668 94 692 ]")
        }
    }

    @Test func anArrayThatIsAnObjectOfItsOwnGetsTheNote() throws {
        for merge in [false, true] {
            let objects = try annotated([catalog, pages,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> /Annots 4 0 R >>",
                "[5 0 R]",
                "<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] >>"], merge: merge)
            #expect(annots(objects).count == 2)
            #expect(noteRect(objects) == "[ 70 668 94 692 ]")
        }
    }

    @Test func anAnnotationThatIsADictionaryInTheArrayStays() throws {
        let objects = try annotated([catalog, pages,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> "
                    + "/Annots [<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] >>] >>"], merge: false)
        let value = PDF().getPageObjects(from: objects)[0].valueTokens("/Annots").joined(separator: " ")
        #expect(value.contains("/Square"))
        #expect(noteRect(objects) == "[ 70 668 94 692 ]")
    }

    @Test func theNoteIsPlacedFromTheCornerOfTheMediaBox() throws {
        // The content is drawn from the corner of the /MediaBox; the note was
        // not, and sat 100 points off it.
        let objects = try annotated([catalog, pages,
            "<< /Type /Page /Parent 2 0 R /MediaBox [100 100 712 892] /Resources << >> >>"], merge: false)
        #expect(noteRect(objects) == "[ 170 768 194 792 ]")
    }
}
