/**
 * ObjectStreamsTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

/// The structure elements of a compressed document packed in object streams,
/// and its cross-reference table a stream: read back, the same elements as
/// the same document written plain; more than one object stream for a long
/// table; plain in PDF/A-1 and uncompressed; and in an encrypted document,
/// the strings of the packed elements readable once it is opened, the object
/// stream encrypted, not each string in it. As Go's objectstreams_test.go.
@Suite struct ObjectStreamsTests {
    // A tagged document of a line in French and a table of 150 rows, more
    // than 400 elements, with its elements packed or not.
    private func document(_ compliance: Compliance, _ packed: Bool, _ compressed: Bool,
            coreFonts: Bool = false) throws -> [UInt8] {
        let memory = MemoryPDF(compliance)
        let pdf = memory.pdf
        pdf.objectStreamsOff = !packed
        pdf.coreFontsInCompliance = coreFonts
        _ = pdf.setTitle("Packed")
        _ = pdf.setCompression(compressed)
        let font = coreFonts ? try Font(pdf, CoreFont.HELVETICA) : try TestSupport.plexSans(pdf)
        let page = Page(pdf, Letter.PORTRAIT)
        TextLine(font, "Une ligne").setLanguage("fr-CA").setLocation(50, 40).drawOn(page)
        var data = [[Cell(font, "Name"), Cell(font, "Value")]]
        for i in 0..<150 {
            data.append([Cell(font, "Row \(i)"), Cell(font, String(7 * i))])
        }
        let table = Table().setTableData(data, 1).setLocation(50, 60)
        var pages = [Page]()
        _ = table.drawOn(pdf, page, &pages, Letter.PORTRAIT)
        for p in pages {
            pdf.addPage(p)
        }
        try pdf.complete()
        return memory.bytes
    }

    // The structure elements of a PDF read, each its tokens after "N 0 obj",
    // with each reference written as what it is to: the element's structure
    // type, or the page's place among the pages; sorted. The numbers of the
    // objects are not the same packed and plain: an object stream takes one.
    private func elements(_ pdf: [UInt8]) throws -> [String] {
        var dicts = [Int: [String]]()
        var pages = [Int]()
        for obj in try TestSupport.read(pdf) {
            let d = obj.getDict()
            if d.count < 4 || obj.stream != nil {
                continue
            }
            var tokens = Array(d[3...])
            if let end = tokens.firstIndex(of: "endobj") {
                tokens.remove(at: end)
            }
            dicts[obj.getNumber()] = tokens
            if obj.getValue("/Type") == "/Page" {
                pages.append(obj.getNumber())
            }
        }
        pages.sort()
        var all = [String]()
        for d in dicts.values {
            if d.count < 3 || d[1] != "/S" {
                continue
            }
            var output = [String]()
            var i = 0
            while i < d.count {
                if i + 2 < d.count && d[i + 1] == "0" && d[i + 2] == "R", let n = Int(d[i]) {
                    if let place = pages.firstIndex(of: n) {
                        output.append("page \(place)")
                    } else if let target = dicts[n], target.count > 2, target[1] == "/S" {
                        output.append(target[2])
                    } else {
                        output.append("object")
                    }
                    i += 3
                    continue
                }
                output.append(d[i])
                i += 1
            }
            all.append(output.joined(separator: " "))
        }
        return all.sorted()
    }

    private func count(_ pdf: [UInt8], _ text: String) -> Int {
        let s = String(decoding: pdf.map { $0 < 0x80 ? $0 : 0x3F }, as: UTF8.self)
        return s.components(separatedBy: text).count - 1
    }

    @Test func holdTheElementsWrittenPlain() throws {
        let packed = try document(Compliance.PDF_A_3A_UA_1, true, true)
        let plain = try document(Compliance.PDF_A_3A_UA_1, false, true)
        #expect(count(packed, "/Type /ObjStm") >= 2, "more than 200 elements, more than one object stream")
        #expect(count(packed, "/Type /XRef") == 1)
        #expect(count(packed, "\nxref\n") == 0)
        #expect(count(plain, "/Type /ObjStm") + count(plain, "/Type /XRef") == 0)
        #expect(2 * packed.count < plain.count, "\(packed.count) bytes packed, \(plain.count) plain")
        let a = try elements(packed)
        let b = try elements(plain)
        #expect(b.count > 400, "\(b.count) elements")
        #expect(a == b)
    }

    @Test func noneInPDFA1NorUncompressed() throws {
        for pdf in [try document(Compliance.PDF_A_1A, true, true, coreFonts: true),
                try document(Compliance.PDF_UA_1, true, false, coreFonts: true)] {
            #expect(count(pdf, "/Type /ObjStm") == 0)
            #expect(count(pdf, "\nxref\n") == 1)
        }
    }

    @Test func anEncryptedPDFEncryptsTheStreamNotItsStrings() throws {
        let memory = MemoryPDF(Compliance.PDF_UA_1)
        let pdf = memory.pdf
        pdf.objectStreamsOff = false
        _ = pdf.setTitle("Encrypted and packed")
        _ = pdf.setEncryption(Encryption(pdf, Passwords().setUserPassword("user").setOwnerPassword("owner"),
                Permissions().grant(UserAccess.PRINT)))
        let page = Page(pdf, Letter.PORTRAIT)
        TextLine(try TestSupport.plexSans(pdf), "Bonjour").setLanguage("fr-CA").setAltDescription("A greeting")
                .setLocation(50, 50).drawOn(page)
        try pdf.complete()
        let bytes = memory.bytes
        #expect(count(bytes, "/Type /ObjStm") == 1)
        #expect(count(bytes, "A greeting") == 0)
        var found = false
        for obj in try TestSupport.read(bytes, "user") where !obj.getValue("/Alt").isEmpty {
            found = true
            var alt: [UInt8] = [0xFE, 0xFF]
            for unit in "A greeting".utf16 {
                alt.append(UInt8(unit >> 8))
                alt.append(UInt8(unit & 0xFF))
            }
            let hex = { (bytes: [UInt8]) in "<" + bytes.map { String(format: "%02x", $0) }.joined() + ">" }
            #expect(obj.getValue("/Alt").lowercased() == hex(alt))
            #expect(obj.getValue("/Lang").lowercased() == hex(Array("fr-CA".utf8)))
        }
        #expect(found, "no element with an Alt")
    }
}
