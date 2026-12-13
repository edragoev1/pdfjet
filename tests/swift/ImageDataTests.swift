/**
 * ImageDataTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

// An image read once as ImageData and written into many PDFs: each PDF is the
// one the bytes of the file make, and the data does not change.
@Suite struct ImageDataTests {
    private static let files = [
        "resources/images/rgba-8bit-chunks.png", "resources/images/qrcode.png", "resources/images/cmyk.jpg",
        "resources/images/palette.bmp", "resources/images/up-arrow.png"]

    // The PDF of a page with the image of make
    private func pdf(_ encrypted: Bool, _ make: (PDF) throws -> Image) throws -> [UInt8] {
        let memory = MemoryPDF()
        if encrypted {
            memory.pdf.setEncryption(Encryption(memory.pdf, Passwords(), Permissions()))
        }
        let page = Page(memory.pdf, Letter.PORTRAIT)
        let image = try make(memory.pdf)
        image.setLocation(50.0, 50.0)
        image.drawOn(page)
        try memory.pdf.complete()
        return memory.bytes
    }

    // The PDF without its ID, a new one for each document, and the time it
    // was made
    private func text(_ bytes: [UInt8]) -> String {
        let raw = TestSupport.latin1(bytes).replacingOccurrences(of: TestSupport.trailerID(bytes), with: "")
        return raw.replacingOccurrences(of: #"\d{4}-?\d\d-?\d\dT?\d\d:?\d\d:?\d\dZ|/CreationDate <[0-9a-f]*>"#,
                with: "", options: .regularExpression)
    }

    private func read(_ file: String) throws -> [UInt8] {
        [UInt8](try Data(contentsOf: URL(fileURLWithPath: TestSupport.path(file))))
    }

    @Test func aPDFOfImageDataIsThePDFOfTheBytes() throws {
        for file in ImageDataTests.files {
            let bytes = try read(file)
            let data = try ImageData(bytes)
            let fromBytes = text(try pdf(false) { try Image($0, bytes) })
            #expect(fromBytes == text(try pdf(false) { Image($0, data) }), "\(file)")
            let fromFile = try ImageData(TestSupport.path(file))
            #expect(fromBytes == text(try pdf(false) { Image($0, fromFile) }), "\(file)")
        }
    }

    @Test func oneImageDataMakesManyPDFsAnEncryptedOneAmongThem() throws {
        for file in ImageDataTests.files {
            let bytes = try read(file)
            let data = try ImageData(bytes)
            let first = text(try pdf(false) { Image($0, data) })
            let encrypted = try pdf(true) { Image($0, data) }
            #expect(first != text(encrypted), "\(file)")
            // The encrypted PDF encrypted its own copy: the data is as it was
            #expect(first == text(try pdf(false) { Image($0, data) }), "\(file)")
            #expect(try pdf(true) { try Image($0, bytes) }.count == encrypted.count, "\(file)")
        }
    }

    @Test func theBytesOfAJPEGCanChangeAfterItIsRead() throws {
        var bytes = try read("resources/images/cmyk.jpg")
        let before = text(try pdf(false) { try Image($0, bytes) })
        let data = try ImageData(bytes)
        for i in 100..<bytes.count {
            bytes[i] = 0
        }
        #expect(before == text(try pdf(false) { Image($0, data) }))
    }

    @Test func theSizeIsThePixelsOfTheFileAndABadFileIsAnError() throws {
        let data = try ImageData(TestSupport.path("resources/images/qrcode.png"))
        let png = try PNGImage(InputStream(data: Data(try read("resources/images/qrcode.png"))))
        #expect(data.getPixelWidth() == png.getWidth())
        #expect(data.getPixelHeight() == png.getHeight())
        #expect(throws: (any Error).self) { try ImageData(Array("not an image".utf8)) }
        #expect(throws: (any Error).self) { try ImageData("no such file.png") }
    }
}
