/**
 * ReviewReaderTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

/// Reading PDFs that are made to be slow to read, or to break what is made of
/// them. The time limits are generous: each of these took from five seconds to
/// more than a minute, or overflowed the stack, and takes a time in proportion
/// to its size now.
@Suite struct ReviewReaderTests {
    private let earlier = "The PDF was not completed because of an earlier error: "

    /// Reads the PDF, which must take less than twenty seconds, and returns its
    /// objects, or nil when it cannot be read. The limit is four times that of
    /// the other ports, as the tests run in a debug build, and in parallel.
    private func readQuickly(_ pdf: [UInt8], sourceLocation: SourceLocation = #_sourceLocation) -> [PDFobj]? {
        let start = Date()
        let objects = try? TestSupport.read(pdf)
        let elapsed = Date().timeIntervalSince(start)
        #expect(elapsed < 20.0, "reading \(pdf.count) bytes took \(elapsed) s", sourceLocation: sourceLocation)
        return objects
    }

    /// Expects the PDF of size 2n to take less than three times the PDF of size
    /// n to read, and returns the objects of the PDF of size n, or nil when it
    /// cannot be read.
    private func readLinearly(_ n: Int, sourceLocation: SourceLocation = #_sourceLocation,
            _ pdf: (Int) -> [UInt8]) -> [PDFobj]? {
        let small = pdf(n)
        let large = pdf(2 * n)
        expectLinearTime(n, sourceLocation: sourceLocation) { k in
            _ = try? TestSupport.read(k == n ? small : large)
        }
        return try? TestSupport.read(small)
    }

    private func pdfWithObjects(_ objects: [String]) -> [UInt8] {
        return TestSupport.pdfWithObjects(objects)
    }

    // The message that reading the PDF fails with, or "(no error)" when it is
    // read.
    private func readError(_ raw: String) -> String {
        do {
            _ = try TestSupport.read(TestSupport.bytes(raw))
            return "(no error)"
        } catch {
            return TestSupport.message(error)
        }
    }

    // Returns the message that complete() throws, or "" when it completes the PDF.
    private func completeMessage(_ pdf: PDF) -> String {
        do {
            try pdf.complete()
            return ""
        } catch {
            return TestSupport.message(error)
        }
    }

    // Returns the message that the body throws, or "" when it throws none.
    private func thrown(_ body: () throws -> Void) -> String {
        do {
            try body()
            return ""
        } catch {
            return TestSupport.message(error)
        }
    }

    // Returns the objects of a small PDF of one page, as read returns them.
    private func existingObjects() throws -> [PDFobj] {
        let doc = MemoryPDF()
        let font = TestSupport.helvetica(doc.pdf)
        TextLine(font, "Existing").setLocation(50, 50).drawOn(Page(doc.pdf, Letter.PORTRAIT))
        try doc.pdf.complete()
        return try TestSupport.read(doc.bytes)
    }

    // Returns a PDF with no cross-reference table, of a catalog, a page tree
    // of one page and then count objects "<< /A i >>", with or without their
    // endobj.
    private func numberedObjects(_ count: Int, _ endobj: Bool) -> [UInt8] {
        var objects = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
        ]
        for i in 0..<count {
            objects.append("<< /A \(i) >>")
        }
        var body = "%PDF-1.7\n"
        for (i, object) in objects.enumerated() {
            body += "\(i + 1) 0 obj\n" + object + "\n"
            if endobj {
                body += "endobj\n"
            }
        }
        body += "trailer\n<< /Size \(objects.count + 1) /Root 1 0 R >>\n"
        return TestSupport.bytes(body)
    }

    @Test func aRunOfWhiteSpaceIsScannedOnce() {
        // Every space looked at all the spaces after it for a number.
        _ = readQuickly(TestSupport.bytes("%PDF-1.7\n" + String(repeating: " ", count: 400000)))
        _ = readQuickly(TestSupport.bytes("%PDF-1.7\n1" + String(repeating: "\n", count: 400000)))
    }

    @Test func objectsWithNoEndobjAreReadOnce() throws {
        // Every object was read to the end of the PDF.
        _ = readQuickly(TestSupport.bytes(String(repeating: "1 0 obj\n", count: 31000)))

        // Each object ends where the next one starts.
        let objects = try #require(readQuickly(numberedObjects(20000, false)))
        #expect(objects.count == 20003)
        #expect(objects[10].getValue("/A") == "7")
        #expect(objects[1].getValue("/Kids") == "[ 3 0 R ]")
        #expect(TestSupport.pageObjects(objects).count == 1)
    }

    @Test func objectsWithNoEndobjThatTheTableListsAreReadOnce() throws {
        // Every object that the cross-reference table lists was read to the
        // end of the PDF.
        var objects = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
        ]
        for i in 0..<20000 {
            objects.append("<< /A \(i) >>")
        }
        var body = "%PDF-1.7\n"
        var offsets = [Int]()
        for (i, object) in objects.enumerated() {
            offsets.append(body.utf8.count)
            body += "\(i + 1) 0 obj\n" + object + "\n"
        }
        let xref = body.utf8.count
        body += "xref\n0 \(objects.count + 1)\n0000000000 65535 f \n"
        for offset in offsets {
            body += String(format: "%010d 00000 n \n", offset)
        }
        body += "trailer\n<< /Size \(objects.count + 1) /Root 1 0 R >>\nstartxref\n\(xref)\n%%EOF\n"
        let read = try #require(readQuickly(TestSupport.bytes(body)))
        #expect(read.count == 20003)
        #expect(read[10].getValue("/A") == "7")
        // The object is "11 0 obj << /A 7 >>", without the objects after it.
        #expect(read[10].dict.joined(separator: " ") == "11 0 obj << /A 7 >>")
    }

    @Test func aCrossReferenceSectionThatIsItsOwnPrevIsReadOnce() throws {
        // The section of a big table was read a thousand times: its /Prev is
        // itself. The PDF is then read by looking for its objects.
        let pdf = TestSupport.latin1(pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
        ]))
        let xref = pdf.utf8.count - pdf[pdf.range(of: "xref")!.lowerBound...].utf8.count
        var body = String(pdf.prefix(xref))
        body += "xref\n0 4\n0000000000 65535 f \n"
        for i in 1...3 {
            let offset = pdf.utf8.count - pdf[pdf.range(of: "\(i) 0 obj")!.lowerBound...].utf8.count
            body += String(format: "%010d 00000 n \n", offset)
        }
        // Free entries, which make the table big.
        body += String(repeating: "0000000000 65535 f \n", count: 100000)
        body += "trailer\n<< /Size 4 /Root 1 0 R /Prev \(xref) >>\nstartxref\n\(xref)\n%%EOF\n"
        let objects = try #require(readQuickly(TestSupport.bytes(body)))
        #expect(TestSupport.pageObjects(objects).count == 1)
    }

    // Returns a PDF of count streams whose /Length is 1 and that have no
    // endstream, each followed by 1,000 bytes and its endobj, which the
    // cross-reference table lists.
    private func streamsWithNoEndstream(_ count: Int) -> [UInt8] {
        var body = TestSupport.bytes("%PDF-1.7\n")
        let filler = [UInt8](repeating: 0x78, count: 1000)    // "x"
        var offsets = [Int]()
        for i in 1...count {
            offsets.append(body.count)
            body += TestSupport.bytes("\(i) 0 obj\n<< /Length 1 >>\nstream\n")
            body += filler
            body += TestSupport.bytes("\nendobj\n")
        }
        let xref = body.count
        body += TestSupport.bytes("xref\n0 \(count + 1)\n0000000000 65535 f \n")
        for offset in offsets {
            body += TestSupport.bytes(String(format: "%010d 00000 n \n", offset))
        }
        body += TestSupport.bytes("trailer\n<< /Size \(count + 1) /Root 1 0 R >>\nstartxref\n\(xref)\n%%EOF\n")
        return body
    }

    @Test func streamsWithAWrongLengthAndNoEndstreamAreSearchedOnce() throws {
        // The endstream of every stream was looked for to the end of the PDF:
        // 8,000 streams, 8.5 MB, took 25 seconds. It is looked for in the
        // object.
        let objects = try #require(readQuickly(streamsWithNoEndstream(8000)))
        #expect(objects.count == 8000)
        #expect(objects[7999].getValue("/Length") == "1")
        #expect(objects[7999].stream == TestSupport.bytes("x"))
    }

    @Test func aStreamThatTheTableListsManyTimesIsSearchedWithinABudget() throws {
        // Each entry of the stream is an object of its own, which ends at the
        // end of the PDF, and its endstream was looked for there 10,000 times.
        // What the reader may read in all is eight times the length of the
        // PDF: the streams past it keep their /Length.
        let objects = try #require(readLinearly(2000) { entries in
            var body = TestSupport.bytes("%PDF-1.7\n1 0 obj\n<< /Length 1 >>\nstream\n")
            body += [UInt8](repeating: 0x78, count: 100 * entries)  // "x"
            let xref = body.count
            body += TestSupport.bytes("\nxref\n" + String(repeating: "1 1\n0000000009 00000 n \n", count: entries))
            body += TestSupport.bytes("trailer\n<< /Size 2 >>\nstartxref\n\(xref + 1)\n%%EOF\n")
            return body
        })
        #expect(objects.count == 1)
        #expect(objects[0].getValue("/Length") == "1")
    }

    @Test func sectionsWithNoStartxrefAreReadWithinABudget() {
        // A thousand sections chained by /Prev, with no startxref after them,
        // were each read to the end of the PDF. The sections past the budget
        // are not read, and the PDF is read by looking for its objects.
        var body = TestSupport.bytes("%PDF-1.7\n")
        var prev = -1
        for _ in 0..<1000 {
            let offset = body.count
            if prev == -1 {
                body += TestSupport.bytes("xref\n0 0\ntrailer\n<< /Size 1 >>\n")
            } else {
                body += TestSupport.bytes("xref\n0 0\ntrailer\n<< /Size 1 /Prev \(prev) >>\n")
            }
            prev = offset
        }
        body += TestSupport.bytes(String(repeating: "a ", count: 500000))
        body += TestSupport.bytes("\nstartxref\n\(prev)\n%%EOF\n")
        _ = readQuickly(body)
    }

    @Test func anObjectThatTheTableListsManyTimesIsReadWithinABudget() throws {
        // The object with no endobj was read to the end of the PDF for each of
        // its 1,000 entries.
        let objects = try #require(readLinearly(100) { entries in
            var body = TestSupport.bytes("%PDF-1.7\n1 0 obj\n<< /A [")
            body += TestSupport.bytes(String(repeating: "1 ", count: 500 * entries))
            body += TestSupport.bytes("] >>\n")
            let xref = body.count
            body += TestSupport.bytes("xref\n" + String(repeating: "1 1\n0000000009 00000 n \n", count: entries))
            body += TestSupport.bytes("trailer\n<< /Size 2 >>\nstartxref\n\(xref)\n%%EOF\n")
            return body
        })
        #expect(objects.count == 1)
        #expect(objects[0].dict.prefix(7).joined(separator: " ") == "1 0 obj << /A [ 1")
    }

    @Test func anObjectThatAnObjectStreamListsManyTimesIsReadWithinABudget() throws {
        // The objects of an object stream at offsets 0 and 1,000,000 by turns
        // were each read from 0 to 1,000,000, the next offset. Its objects are
        // read in no more than its length in all, and those past it have no
        // tokens.
        var header = ""
        for i in 0..<1000 {
            header += "\(i + 2) \((i % 2) * 1000000) "
        }
        let data = header + String(repeating: "1 ", count: 500000) + "<< >>"
        let objects = try #require(readQuickly(pdfWithObjects([
            "<< /Type /ObjStm /N 1000 /First \(header.utf8.count) /Length \(data.utf8.count) >>\nstream\n"
                + data + "\nendstream",
        ])))
        #expect(objects.count == 1001)
        #expect(objects[1].dict.prefix(5).joined(separator: " ") == "2 0 obj 1 1")
        #expect(objects[1000].dict.joined(separator: " ") == "1001 0 obj")
    }

    @Test func theEndstreamOfAStreamIsLookedForInItsObject() throws {
        // A stream with a wrong /Length ends at the endstream in its object,
        // and one with none keeps its /Length: the endstream of the next
        // object, which the search found, made it the bytes up to there.
        var objects = try TestSupport.read(pdfWithObjects([
            "<< /Length 3 >>\nstream\nBT (Hello) Tj ET\nendstream",
            "<< /Length 5 >>\nstream\nhello world",
            "<< /Length 3 >>\nstream\nabc\nendstream",
        ]))
        #expect(TestSupport.latin1(objects[0].getData()) == "BT (Hello) Tj ET")
        #expect(objects[0].getValue("/Length") == "16")
        #expect(TestSupport.latin1(objects[1].getData()) == "hello")
        #expect(objects[1].getValue("/Length") == "5")
        #expect(TestSupport.latin1(objects[2].getData()) == "abc")

        // A stream whose /Length is right goes on past where its object ends
        // at the latest, which is the next "number generation obj" in a PDF
        // with no cross-reference table, and past an endstream in it, and the
        // object in it is not read.
        let data = "x\n2 0 obj\nendstream y"
        objects = try TestSupport.read(TestSupport.bytes(
            "%PDF-1.4\n1 0 obj\n<< /Length \(data.utf8.count) >>\nstream\n\(data)\nendstream\nendobj\n"))
        #expect(objects.count == 1)
        #expect(TestSupport.latin1(objects[0].getData()) == data)
    }

    @Test func theLengthOfAStreamIsFoundByItsNumber() throws {
        // Every stream looked for its /Length among all the objects.
        let read = try #require(readLinearly(10000) { count in
            var objects = [
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
            ]
            for _ in 0..<count {
                objects.append("<< /Length \(objects.count + 2) 0 R >>\nstream\nq Q\nendstream")
                objects.append("3")
            }
            return pdfWithObjects(objects)
        })
        #expect(read.count == 20003)
        #expect(TestSupport.latin1(read[19999].getData()) == "q Q")
    }

    @Test func theLengthOfAStreamIsItsNewestVersion() throws {
        // The /Length of the stream is updated from 2 to 15 at the end of the
        // PDF, and the stream holds the keyword that the first length ends at.
        let pdf = TestSupport.latin1(pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
            "<< /Length 5 0 R >>\nstream\nAB endstream CD\nendstream",
            "2",
        ]))
        let prev = pdf.utf8.count - pdf[pdf.range(of: "xref")!.lowerBound...].utf8.count
        var body = pdf
        let offset = body.utf8.count
        body += "5 0 obj\n15\nendobj\n"
        let xref = body.utf8.count
        body += String(format: "xref\n0 1\n0000000000 65535 f \n5 1\n%010d 00000 n \n", offset)
        body += "trailer\n<< /Size 6 /Root 1 0 R /Prev \(prev) >>\nstartxref\n\(xref)\n%%EOF\n"
        let objects = try TestSupport.read(TestSupport.bytes(body))
        #expect(TestSupport.latin1(objects[3].getData()) == "AB endstream CD")
    }

    // Returns a PDF whose page uses a form XObject that refers to the next
    // object, which refers to the next, count times, and whose page tree has
    // count nodes, one under the other.
    private func chainOfObjects(_ count: Int) -> [UInt8] {
        var objects = [
            "",     // The catalog, below
            "<< /Type /Page /MediaBox [0 0 612 792] /Resources << /XObject << /X0 3 0 R >> >> >>",
        ]
        for _ in 0..<count {    // Objects 3 and on
            objects.append("<< /Next \(objects.count + 2) 0 R >>")
        }
        objects.append("<< >>")
        let first = objects.count + 1
        for i in 0..<count {
            let kid = (i == count - 1) ? 2 : objects.count + 2     // The last is the page.
            objects.append("<< /Type /Pages /Kids [\(kid) 0 R] /Count 1 >>")
        }
        objects[0] = "<< /Type /Catalog /Pages \(first) 0 R >>"
        return pdfWithObjects(objects)
    }

    @Test func longChainsOfObjectsAreFollowedWithoutRecursion() throws {
        // They overflowed the stack.
        let count = 100000
        let objects = try TestSupport.read(chainOfObjects(count))
        let doc = MemoryPDF()
        #expect(doc.pdf.getPageObjects(from: objects).count == 1)
        doc.pdf.addResourceObjects(from: objects)
        _ = Page(doc.pdf, Letter.PORTRAIT)
        try doc.pdf.complete()
        let written = try TestSupport.read(doc.bytes)
        #expect(PDF.valueOf(written[count + 2]) == ["<<", ">>"])
    }

    @Test func addObjectsIsRefusedWhereItWouldLosePages() throws {
        let objects = try existingObjects()
        let pdf = TestSupport.newPDF()
        _ = Page(pdf, Letter.PORTRAIT)
        #expect(thrown { try pdf.addObjects(objects) }
                == "The objects of an existing PDF cannot be added to a PDF that has pages of its own.")

        // A page after the objects is not in their page tree.
        let pdf2 = TestSupport.newPDF()
        try pdf2.addObjects(try existingObjects())
        _ = Page(pdf2, Letter.PORTRAIT)
        #expect(completeMessage(pdf2) == earlier
                + "A page cannot be added to a PDF that addObjects added the objects of an existing PDF to.")

        // The pages were not made for the compliance of the document.
        let pdf3 = MemoryPDF(Compliance.PDF_UA_1).pdf
        #expect(thrown { try pdf3.addObjects(objects) }
                == "The objects of an existing PDF cannot be added to a PDF/UA or PDF/A document.")
    }

    @Test func aNumberWithNoObjectIsAFreeEntry() throws {
        // Object 4 is not in the PDF, and was written as "4 0 obj endobj".
        var objects = try TestSupport.read(pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
            "<< /Removed true >>",
            "<< /Kept true >>",
        ]))
        let empty = PDFobj()    // As read gives a number with no object
        empty.number = 4
        objects[3] = empty
        let doc = MemoryPDF()
        try doc.pdf.addObjects(objects)
        try doc.pdf.complete()
        let raw = TestSupport.latin1(doc.bytes)
        #expect(!raw.contains("\n4 0 obj"), "an empty object is written")
        let entries = raw[raw.range(of: "\nxref\n", options: .backwards)!.lowerBound...]
                .split(separator: "\n", omittingEmptySubsequences: false)
        #expect(entries[7] == "0000000000 65535 f ")   // Object 4
        #expect(try TestSupport.read(doc.bytes)[4].getValue("/Kept") == "true")
    }

    @Test func twoPagesThatNameDifferentResourcesAlikeAreRefused() throws {
        let objects = try TestSupport.read(pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /Resources << /XObject << /X0 5 0 R >> >> >>",
            "<< /Type /Page /Parent 2 0 R /Resources << /XObject << /X0 6 0 R >> >> >>",
            "<< /Subtype /Form /BBox [0 0 10 10] /Length 0 >>\nstream\n\nendstream",
            "<< /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\nstream\n\nendstream",
        ]))
        let pdf = TestSupport.newPDF()
        pdf.addResourceObjects(from: objects)
        #expect(completeMessage(pdf) == earlier + "The pages of the PDF use the name /X0 for different resources, "
                + "and the pages of this document share one resources dictionary.")

        // Pages that use the same resource under the same name share it.
        let shared = try TestSupport.read(pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /Resources << /XObject << /X0 5 0 R >> >> >>",
            "<< /Type /Page /Parent 2 0 R /Resources << /XObject << /X0 5 0 R >> >> >>",
            "<< /Subtype /Form /BBox [0 0 10 10] /Length 0 >>\nstream\n\nendstream",
        ]))
        let pdf2 = TestSupport.newPDF()
        pdf2.addResourceObjects(from: shared)
        _ = Page(pdf2, Letter.PORTRAIT)
        try pdf2.complete()
    }

    @Test func theTypeOfAnObjectIsAnEntryOfItsOwn() throws {
        // The /Type of the /Group was taken for the type of the page, which a
        // form refers to, and the page was copied with the form.
        let objects = try TestSupport.read(pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Group << /Type /Group /S /Transparency >> /Type /Page /Parent 2 0 R"
                    + " /Resources << /XObject << /X0 4 0 R >> >> >>",
            "<< /Subtype /Form /BBox [0 0 10 10] /Page 3 0 R /Length 0 >>\nstream\n\nendstream",
        ]))
        #expect(objects[2].getValue("/Type") == "/Page")
        #expect(objects[2].getValue("/S") == "")
        let doc = MemoryPDF()
        doc.pdf.addResourceObjects(from: objects)
        _ = Page(doc.pdf, Letter.PORTRAIT)
        try doc.pdf.complete()
        #expect(!TestSupport.latin1(doc.bytes).contains("/Transparency"), "the page is copied with the form")
    }

    @Test func aNumberThatIsNotAnObjectNumberIsSkipped() throws {
        let objects = try TestSupport.read(pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /Resources << /XObject <<"
                    + " /Im1 abc 0 R /Im2 99999999999 0 R /Im3 4 0 R >> >> >>",
            "<< /Subtype /Form /BBox [0 0 10 10] /Ref 2147483648 0 R /Length 0 >>\nstream\n\nendstream",
        ]))
        let pdf = TestSupport.newPDF()
        pdf.addResourceObjects(from: objects)
        _ = Page(pdf, Letter.PORTRAIT)
        try pdf.complete()
    }

    @Test func theNumbersOfAnObjectStreamAreDigits() {
        #expect(readError("1 0 obj<</Type/ObjStm/N 1/First 5/Length 9>>stream\n+5 0 <<>>\nendstream endobj")
                == "The object stream of the PDF is malformed: \"+5\" is not a number.")
        #expect(readError("1 0 obj<</Type/ObjStm/N 1/First 2147483648/Length 9>>stream\n5 0 <<>>\nendstream endobj")
                == "The object stream of the PDF is malformed: \"2147483648\" is not a number.")
        // An offset past the end of the stream, which overflowed an int of 32 bits.
        #expect(readError(
                "1 0 obj<</Type/ObjStm/N 2/First 2147483000/Length 13>>stream\n5 1000 6 1001\nendstream endobj")
                == "(no error)")
    }

    // Returns the bytes as LZW data with a code for each, in codes that get one
    // bit longer as the /EarlyChange says.
    private func lzw(_ data: [UInt8], _ earlyChange: Int) -> [UInt8] {
        var output = [UInt8]()
        var bits = 0
        var bitCount = 0
        func write(_ code: Int, _ length: Int) {
            bits = (bits << length) | code
            bitCount += length
            while bitCount >= 8 {
                bitCount -= 8
                output.append(UInt8((bits >> bitCount) & 0xFF))
            }
            bits &= (1 << bitCount) - 1
        }
        var next = 258
        var length = 9
        write(256, length)
        for byte in data {
            write(Int(byte), length)
            next += 1
            if next + earlyChange - 1 >= (1 << length) {
                length += 1
            }
        }
        write(257, length)
        output.append(UInt8((bits << (8 - bitCount)) & 0xFF))
        return output
    }

    private func hex(_ bytes: [UInt8]) -> String {
        return bytes.map { String(format: "%02x", $0) }.joined()
    }

    // Returns the data of a stream, of hexadecimal digits, with the entries of
    // its dictionary, in a PDF.
    private func streamData(_ entries: String, _ hex: String) throws -> [UInt8] {
        let objects = try TestSupport.read(pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
            "<< /Length \(hex.utf8.count) \(entries) >>\nstream\n\(hex)\nendstream"]))
        return objects[3].getData()
    }

    @Test func anLZWStreamHasItsEarlyChange() throws {
        // /EarlyChange 0 was ignored, and the stream decoded to wrong bytes with
        // no error (review of 30 October 2026, B7).
        let data = (0..<600).map { UInt8($0 * $0 % 251) }
        for earlyChange in [1, 0] {
            let entries = "/Filter [/ASCIIHexDecode /LZWDecode] /DecodeParms [null << /EarlyChange \(earlyChange) >>]"
            #expect(try streamData(entries, hex(lzw(data, earlyChange)) + ">") == data)
        }
    }

    @Test func aFlateStreamCanLackItsChecksum() throws {
        // It was refused, and in an object stream that failed the PDF (review of
        // 30 October 2026, B8).
        let data = Array("0 0 1 rg 10 10 50 50 re f\n".utf8)
        let deflated = TestSupport.deflate(data)
        #expect(try streamData("/Filter [/ASCIIHexDecode /FlateDecode]", hex(Array(deflated.dropLast(4)))
                + ">") == data)
    }

    @Test func aFilterThatIsAnObjectAndACryptFilterAreDecoded() throws {
        // The data was the raw bytes (review of 30 October 2026, B10).
        for filter in ["/ASCIIHexDecode", "[/ASCIIHexDecode]"] {
            let objects = try TestSupport.read(pdfWithObjects([
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
                "<< /Length 5 /Filter 5 0 R >>\nstream\n4142>\nendstream",
                filter]))
            #expect(TestSupport.latin1(objects[3].getData()) == "AB", "\(filter)")
        }
        #expect(TestSupport.latin1(try streamData(
                "/Filter [/Crypt /ASCIIHexDecode] /DecodeParms [<< /Name /Identity >> null]", "4142>")) == "AB")
    }

    @Test func anIdentityCryptFilterSaysTheStreamIsNotEncrypted() throws {
        for (entries, wanted) in [
                ("/Filter /Crypt", true),
                ("/Filter [/Crypt /FlateDecode] /DecodeParms [<< /Name /Identity >> null]", true),
                ("/Filter /Crypt /DecodeParms << /Name /StdCF >>", false),
                ("/Filter /FlateDecode", false),
                ("/Filter /Crypt /DecodeParms 5 0 R", false),
                ("/Filter [/Crypt /FlateDecode] /DecodeParms [5 0 R null]", false)] {
            let objects = try TestSupport.read(pdfWithObjects([
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
                "<< /Length 1 \(entries) >>\nstream\nx\nendstream"]))
            #expect(objects[3].hasIdentityCrypt() == wanted, "\(entries)")
        }
    }

    @Test func aLengthThatIsARealOrNullIsRead() throws {
        // The PDF was refused (review of 30 October 2026, B11).
        for length in ["5.0", "null", "5 0 R"] {
            let objects = try TestSupport.read(pdfWithObjects([
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
                "<< /Length \(length) >>\nstream\n0 0 m\nendstream",
                "5.0"]))
            #expect(TestSupport.latin1(objects[3].getData()) == "0 0 m", "\(length)")
        }
    }

    @Test func decodeParmsInAnObjectOfTheirOwnAreRead() throws {
        for (parms, wanted) in [("<< /Name /Identity >>", true), ("<< /Name /StdCF >>", false)] {
            let objects = try TestSupport.read(pdfWithObjects([
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
                "<< /Length 1 /Filter /Crypt /DecodeParms 5 0 R >>\nstream\nx\nendstream",
                parms]))
            #expect(objects[3].hasIdentityCrypt() == wanted)
        }
    }

    @Test func aResourceInAnInlineResourceIsNotTakenForThePages() throws {
        var objects = try TestSupport.read(pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Pattern << /P0 << /ExtGState << /G0 << /CA 1 >> >> >> >> >> >>"]))
        let page = objects[2]
        page.setGraphicsState(GraphicsState().setAlphaStroking(0.5), &objects)
        #expect(page.dict.firstIndex(of: "/ExtGState")! < page.dict.firstIndex(of: "/Pattern")!)
    }

    @Test func theFiltersOfACopiedImageAreNames() throws {
        #expect(Image.filterValue(["/FlateDecode"]) == "/FlateDecode")
        #expect(Image.filterValue(["/ASCII85Decode", "/FlateDecode"]) == "[/ASCII85Decode /FlateDecode]")
        #expect(Image.filterValue([]) == "")
        let objects = try TestSupport.read(pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
            "<< /Length 1 /Filter 5 0 R >>\nstream\nx\nendstream",
            "/DCTDecode"]))
        #expect(Image.filterValue(objects[3].getFilters()) == "/DCTDecode")
    }

    // The array was taken for the parameters of the first filter, and those of
    // the second were not read.
    @Test func decodeParmsThatAreAnArrayOfTheirOwnAreRead() throws {
        let objects = try TestSupport.read(pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
            "<< /Length 1 /Filter [/ASCII85Decode /FlateDecode] /DecodeParms 5 0 R >>\nstream\nx\nendstream",
            "[null << /Predictor 12 /Columns 5 >>]"]))
        #expect(objects[3].getDecodeParm(objects[3].getDecodeParms(0), "/Predictor", 1) == 1)
        #expect(objects[3].getDecodeParm(objects[3].getDecodeParms(1), "/Predictor", 1) == 12)
        #expect(objects[3].copiedDecodeParms().joined(separator: " ") == "[ null << /Predictor 12 /Columns 5 >> ]")
    }

    // A copy refused /DecodeParms in an object of its own, which a read PDF
    // has with /Filter in one too.
    @Test func aCopiedImageHasItsDecodeParmsWritten() throws {
        let objects = try TestSupport.read(pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
            "<< /Length 1 /Filter [/FlateDecode /DCTDecode] /DecodeParms [6 0 R null] >>\nstream\nx\nendstream",
            "<< /Type /XObject >>",
            "<< /Predictor 12 /Columns 5 >>"]))
        #expect(objects[3].copiedDecodeParms().joined(separator: " ") == "[ << /Predictor 12 /Columns 5 >> null ]")
    }

    // It was written with no /Filter, its compressed samples taken for its own.
    @Test func aCopiedImageWithAFilterNotReadIsRefused() throws {
        let objects = try TestSupport.read(pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
            "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 "
                + "/ColorSpace /DeviceGray /Length 1 /Filter 9 0 R >>\nstream\nx\nendstream"]))
        let message = thrown { _ = try Image(TestSupport.newPDF(), objects[3]) }
        #expect(message.contains("9 0 R"), "\(message)")
    }

    // A null for /Crypt in an array that is read is the Identity filter: it was
    // taken for a name not known, and the stream decrypted.
    @Test func aNullCryptInAnArrayThatIsReadIsIdentity() throws {
        var objects = try TestSupport.read(pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
            "<< /Length 1 /Filter [/FlateDecode /Crypt] /DecodeParms 5 0 R >>\nstream\nx\nendstream",
            "[<< >> null]"]))
        #expect(objects[3].hasIdentityCrypt())
        objects = try TestSupport.read(pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
            "<< /Length 1 /Filter /Crypt /DecodeParms 9 0 R >>\nstream\nx\nendstream"]))
        #expect(!objects[3].hasIdentityCrypt())
    }

    // Returns a PDF whose page content has its /Length in object 5, an object
    // of an object stream, as pdfTeX and Ghostscript write them, and a
    // cross-reference stream.
    private func pdfWithLengthInObjectStream(_ content: String) -> [UInt8] {
        return pdfWithObjectStream(content, false)
    }

    // The encryption dictionary of a PDF that opens with no password, AES-256.
    private static let encryptedEntries = "/Encrypt << /Filter /Standard /V 5 /R 6 /Length 256 "
            + "/CF << /StdCF << /CFM /AESV3 /Length 32 /AuthEvent /DocOpen >> >> /StmF /StdCF /StrF /StdCF "
            + "/U <aa295faff5c95a3f43f8a01dae63229d9cced7deec8d0bb3038589a154b2669252f5acd56ab399ff404fec4510cbe895> "
            + "/O <20d537fd0d0757be555c12d78adf3ccfcf9959f4974ed36d474aefe901d6718289f09bc6472911bf81ef6436c9f41759> "
            + "/UE <4205fd1547f1c377fa3f1e207be798e10ddbc7ce76891fb32384fa908c12133a> "
            + "/OE <4080e0ded9493f23689e2c837123c9ba12fe95e88ddc9af5c4329c3989fae720> "
            + "/P -3900 /Perms <b885019ae5ffa53c2a399d8ccc2cfc54> >> "
            + "/ID [<c45a96583887485cf030e89bbe46f89b> <c45a96583887485cf030e89bbe46f89b>] "

    // Returns the PDF of pdfWithLengthInObjectStream, or one encrypted whose
    // page content and object stream are not, with the Identity /Crypt
    // filter, the content's filter in object 8 of the object stream.
    private func pdfWithObjectStream(_ content: String, _ encrypted: Bool) -> [UInt8] {
        let inStream = [
            1: "<< /Type /Catalog /Pages 2 0 R >>",
            2: "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>",
            3: "<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>",
            5: String(content.utf8.count),
            8: "/Crypt",
        ]
        var numbers = [1, 2, 3, 5]
        var index = [-1, 0, 1, 2, -1, 3, -1, -1]   // Of each object in the object stream, or -1
        var contentEntries = ""
        var streamEntries = ""
        var trailerEntries = ""
        if encrypted {
            numbers.append(8)
            index.append(4)
            contentEntries = "/Filter 8 0 R "
            streamEntries = "/Filter /Crypt "
            trailerEntries = Self.encryptedEntries
        }
        var out = TestSupport.bytes("%PDF-1.7\n")
        let offset4 = out.count
        out += TestSupport.bytes(
                "4 0 obj\n<< /Length 5 0 R \(contentEntries)>>\nstream\n\(content)\nendstream\nendobj\n")
        var header = ""
        var body = ""
        for number in numbers {
            header += "\(number) \(body.utf8.count) "
            body += inStream[number]! + "\n"
        }
        let offset6 = out.count
        out += TestSupport.bytes("6 0 obj\n<< /Type /ObjStm /N \(numbers.count) /First \(header.utf8.count) "
                + streamEntries + "/Length \(header.utf8.count + body.utf8.count) >>\nstream\n"
                + header + body + "\nendstream\nendobj\n")
        let offset7 = out.count
        let offsets = [0, 0, 0, 0, offset4, 0, offset6, offset7, 0]
        var rows = [UInt8]()
        for number in 0..<index.count {
            if number == 0 {
                rows += [0, 0, 0, 0, 0, 0xff, 0xff]
            } else if index[number] == -1 {
                let offset = offsets[number]
                rows += [1, UInt8(truncatingIfNeeded: offset >> 24), UInt8(truncatingIfNeeded: offset >> 16),
                        UInt8(truncatingIfNeeded: offset >> 8), UInt8(truncatingIfNeeded: offset), 0, 0]
            } else {
                rows += [2, 0, 0, 0, 6, 0, UInt8(index[number])]
            }
        }
        out += TestSupport.bytes("7 0 obj\n<< /Type /XRef /Size \(index.count) /W [1 4 2] /Root 1 0 R "
                + trailerEntries + "/Length \(rows.count) >>\nstream\n")
        out += rows
        out += TestSupport.bytes("\nendstream\nendobj\nstartxref\n\(offset7)\n%%EOF\n")
        return out
    }

    @Test func aLengthInAnObjectStreamIsTheLengthOfTheStream() throws {
        // It was not found, as the objects of the object streams were not
        // read yet, and the stream ended at the first endstream, the one in
        // its text, or lost the carriage return its data ends with.
        for content in [
            "BT /F1 12 Tf 72 700 Td (a endstream b) Tj ET\nBT 72 680 Td (second line) Tj ET\n",
            "q Q\r",
        ] {
            let objects = try TestSupport.read(pdfWithLengthInObjectStream(content))
            #expect(TestSupport.latin1(objects[3].getData()) == content)
        }
    }

    @Test func theFilterOfAStreamWithItsLengthInAnObjectStreamIsFound() throws {
        // Swift looked for the /Filter in the objects read before the object
        // streams, did not find the Identity /Crypt filter in one, and
        // decrypted the stream, which is not encrypted.
        let content = "BT /F1 12 Tf 72 700 Td (a endstream b) Tj ET\n"
        let objects = try TestSupport.read(pdfWithObjectStream(content, true))
        #expect(TestSupport.latin1(objects[3].getData()) == content)
    }

    @Test func theEmptyObjectsUpToAHighNumberAreTakenFromTheBudget() throws {
        // A PDF of 2 MB that numbers its one object 2,000,000 made two million
        // empty objects, hundreds of bytes for each byte of the PDF.
        do {
            _ = try TestSupport.read(pdfWithObjectNumbered(2000000, 2000000))
            Issue.record("the PDF was read")
        } catch let error as PDFjetError {
            #expect(error.message == "The PDF of 2000000 bytes cannot hold an object numbered 2000000.")
        }
        // One of 1 MB numbered 300,000 is read, its empty objects within
        // those a PDF of its length may have.
        #expect(try TestSupport.read(pdfWithObjectNumbered(1000000, 300000)).count == 300000)
    }

    // Returns a PDF of size bytes of three objects and one more of the number.
    private func pdfWithObjectNumbered(_ size: Int, _ number: Int) -> [UInt8] {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
        ]
        var out = TestSupport.bytes("%PDF-1.4\n")
        var offsets = [Int]()
        for (i, object) in objects.enumerated() {
            offsets.append(out.count)
            out += TestSupport.bytes("\(i + 1) 0 obj\n\(object)\nendobj\n")
        }
        let tail = TestSupport.bytes("\(number) 0 obj\nnull\nendobj\n")
        let xref = TestSupport.bytes(String(format: "xref\n0 4\n0000000000 65535 f \n%010d 00000 n \n"
                + "%010d 00000 n \n%010d 00000 n \n%d 1\n", offsets[0], offsets[1], offsets[2], number))
        let trailer = TestSupport.bytes("trailer\n<< /Size \(number + 1) /Root 1 0 R >>\nstartxref\n")
        // The padding is a comment, and the offsets are written in 10 digits.
        let fixed = out.count + tail.count + xref.count + "0000000000 00000 n \n".utf8.count
                + trailer.count + "0000000000\n%%EOF\n".utf8.count
        out += TestSupport.bytes("%")
        out += [UInt8](repeating: UInt8(ascii: "x"), count: size - fixed - 2)
        out += TestSupport.bytes("\n")
        let objOffset = out.count
        out += tail
        let xrefOffset = out.count
        out += xref
        out += TestSupport.bytes(String(format: "%010d 00000 n \n", objOffset))
        out += trailer
        out += TestSupport.bytes(String(format: "%010d\n%%%%EOF\n", xrefOffset))
        return out
    }
}
