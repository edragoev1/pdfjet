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

    // The objects of a PDF of one page, with a note drawn on the page and the
    // page completed.
    private func completedNote() throws -> [PDFobj] {
        var read = try TestSupport.read(TestSupport.pdfWithObjects([catalog, pages,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"]))
        let memory = MemoryPDF()
        let page = Page(memory.pdf, memory.pdf.getPageObjects(from: read)[0])
        let note = TextAnnotation()
        _ = note.setLocation(70, 100)
        _ = note.setSize(24, 24)
        _ = note.setContents("Check this date.")
        _ = note.drawOn(page)
        page.complete(&read)
        return read
    }

    // For every page of the PDF that has annotations, the number of its one
    // annotation, which has to be a note that the PDF has.
    private func pageNotes(_ pdf: [UInt8]) throws -> [Int] {
        let objects = try TestSupport.read(pdf)
        var notes = [Int]()
        for (i, page) in PDF().getPageObjects(from: objects).enumerated() {
            let value = page.valueTokens("/Annots")
            if value.isEmpty {
                continue
            }
            try #require(value.count == 5, "page \(i + 1): /Annots \(value)")
            let number = Int(value[1])!
            #expect(object(objects, number)?.getValue("/Subtype") == "/Text",
                    "page \(i + 1): annotation \(number) is not a note the PDF has")
            notes.append(number)
        }
        return notes
    }

    // The objects of a page that has a note, merged twice to repeat the page,
    // gave both pages the second number: the first page's annotation was never
    // written (review of 11 December 2026, A). A note is an annotation of one
    // page, so each page has its own.
    @Test func aPageMergedTwiceHasANoteOfItsOwnEachTime() throws {
        let read = try completedNote()
        let memory = MemoryPDF()
        try memory.pdf.merge(read)
        try memory.pdf.merge(read)
        try memory.pdf.complete()
        let notes = try pageNotes(memory.bytes)
        #expect(notes.count == 2)
        #expect(notes.count == 2 && notes[0] != notes[1], "the notes of the pages are \(notes)")
    }

    // Merged into two PDFs, the note was written in the first under the number
    // the second gave it (review of 11 December 2026, A).
    @Test func aPageMergedIntoTwoPDFsHasItsNoteInEach() throws {
        let read = try completedNote()
        let memory1 = MemoryPDF()
        let memory2 = MemoryPDF()
        // The second PDF has a page of its own first, so that the numbers differ.
        _ = Page(memory2.pdf, Letter.PORTRAIT)
        try memory1.pdf.merge(read)
        try memory2.pdf.merge(read)
        try memory1.pdf.complete()
        try memory2.pdf.complete()
        #expect(try pageNotes(memory1.bytes).count == 1)
        #expect(try pageNotes(memory2.bytes).count == 1)
    }

    // A link on a page read from a PDF to a destination on that page: complete
    // refused the document, as the destinations of a read page were never
    // known (review of 11 December 2026, B).
    @Test func aLinkGoesToADestinationOnAReadPage() throws {
        for merge in [false, true] {
            var read = try TestSupport.read(TestSupport.pdfWithObjects([catalog, pages,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 100 612 892] /Resources << >> >>"]))
            let memory = MemoryPDF()
            let page = Page(memory.pdf, memory.pdf.getPageObjects(from: read)[0])
            page.addDestination("top", 10)
            let rect = Rect(70, 100, 100, 20)
            _ = rect.setGoToAction("top")
            _ = rect.drawOn(page)
            page.complete(&read)
            if merge {
                try memory.pdf.merge(read)
            } else {
                try memory.pdf.addObjects(read)
            }
            try memory.pdf.complete()
            let objects = try TestSupport.read(memory.bytes)
            let pageObj = PDF().getPageObjects(from: objects)[0]
            var dest = ""
            for number in annots(objects) {
                if let obj = object(objects, number), obj.getValue("/Subtype") == "/Link" {
                    dest = obj.getValue("/Dest")
                }
            }
            // The top of the page is at 892, and the destination 10 points below it.
            #expect(dest == "[ \(pageObj.number) 0 R /XYZ 0 882 0 ]", "merge \(merge)")
        }
    }
}
