/**
 * WebPImageTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

/// The WebP files of tests/data/webp, which the tests of every port read, and
/// expected.txt there: the name, the width and the height of each, and the CRC-32
/// of its colors and of its alpha, or - for an opaque one.
@Suite struct WebPImageTests {
    private static let end = "Unexpected end of the WebP stream."
    private static let tooLarge = "The WebP image is larger than 50331648 pixels."

    // The small files, of which every start and every change of a byte is read
    private static let small = [
        "animation-lossless", "animation-lossy", "lossless-four", "lossless-ten",
        "lossless-two", "lossy-low", "lossy-sharp", "metadata"]

    private static func webp(_ name: String) throws -> [UInt8] {
        let url = URL(fileURLWithPath: TestSupport.path("tests/data/webp/" + name + ".webp"))
        return [UInt8](try Data(contentsOf: url))
    }

    private static func crc(_ deflated: [UInt8]) throws -> String {
        let hex = TestSupport.crc32(try TestSupport.inflate(deflated))
        return String(UInt32(hex, radix: 16)!, radix: 16)
    }

    // Returns the line of expected.txt for the image, or the message of its error.
    private static func line(_ name: String, _ data: [UInt8]) throws -> String {
        do {
            let image = try WebPImage(data)
            let alpha = image.getAlpha().isEmpty ? "-" : try crc(image.getAlpha())
            return "\(name).webp \(image.getWidth()) \(image.getHeight()) \(try crc(image.getData())) \(alpha)"
        } catch let error as PDFjetError {
            return error.message
        }
    }

    @Test func thePixelsAreThoseExpected() throws {
        let path = TestSupport.path("tests/data/webp/expected.txt")
        let lines = try String(contentsOfFile: path, encoding: .utf8).split(separator: "\n").map { String($0) }
        #expect(lines.count == 28)
        for expected in lines {
            let name = String(expected.prefix { $0 != "." })
            let data = try WebPImageTests.webp(name)
            #expect(try WebPImageTests.line(name, data) == expected)
            let size = try ImageSize.read(InputStream(data: Data(data)))
            let image = try Image(TestSupport.newPDF(), InputStream(data: Data(data)))
            #expect(size.getWidth() == image.getWidth() && size.getHeight() == image.getHeight(), "\(name)")
        }
    }

    @Test(arguments: small) func oneCutShortIsRefused(_ name: String) throws {
        let data = try WebPImageTests.webp(name)
        let whole = try WebPImageTests.line(name, data)
        for length in 0..<data.count {
            let got = try WebPImageTests.line(name, Array(data[..<length]))
            // Whole without what comes after the image; one cut between two chunks has no image
            if got != whole && got != WebPImageTests.end && !got.hasSuffix("has no image.")
                    && !got.hasSuffix("has no frame.") {
                Issue.record("\(length) bytes of \(name): \(got)")
            }
        }
        #expect(try WebPImageTests.line(name, Array(data[..<(data.count/2)])) != whole)
    }

    @Test(arguments: small) func oneDamagedIsReadOrRefused(_ name: String) throws {
        let data = try WebPImageTests.webp(name)
        for i in 12..<data.count {
            for change: UInt8 in [0xFF, 0x10, 0x01] {
                var damaged = data
                damaged[i] ^= change
                // One made large is not decoded, as that of a few bytes can be of 50 million pixels
                let size = try? WebPImage(damaged, headerOnly: true)
                if size.map({ $0.getWidth()*$0.getHeight() < 1 << 20 }) ?? true {
                    _ = try WebPImageTests.line(name, damaged)
                }
            }
        }
    }

    // Files damaged at random, the same ones in every port, are read alike in
    // them: the sum is of the lines of all of them.
    @Test func oneDamagedAtRandomIsReadAsInTheOtherPorts() throws {
        var random = 1
        func next(_ n: Int) -> Int {
            random = (random*1103515245 + 12345) & 0x7FFFFFFF
            return (random >> 8) % n
        }
        let files = try WebPImageTests.small.map { try WebPImageTests.webp($0) }
        var sum: UInt32 = 0
        for i in 0..<2000 {
            var data = files[i % files.count]
            for _ in 0..<(1 + next(6)) {
                let at = 12 + next(data.count - 12)
                data[at] = next(4) == 0 ? 255 : UInt8(next(256))
            }
            if next(8) == 0 {
                data = Array(data[..<(30 + next(data.count - 30))])
            }
            let size = try? WebPImage(data, headerOnly: true)
            let isSmall = size.map({ $0.getWidth()*$0.getHeight() < 1 << 20 }) ?? true
            let line = isSmall ? try WebPImageTests.line(WebPImageTests.small[i % files.count], data) : "large"
            for byte in line.utf8 {
                sum = sum &* 31 &+ UInt32(byte)
            }
        }
        #expect(sum == 451930813)
    }

    // No writer makes data of a lossy image that starts with the byte 255.
    @Test func lossyDataOf255IsRefused() throws {
        var data = try WebPImageTests.webp("lossy-low")
        // The coefficients come after the header of the frame, whose length is
        // in its first three bytes
        data[30 + (Int(data[20]) >> 5 | Int(data[21]) << 3 | Int(data[22]) << 11)] = 255
        #expect(try WebPImageTests.line("", data) == "Invalid data of the lossy WebP image.")
    }

    private static func canvas(_ width: Int, _ height: Int) throws -> [UInt8] {
        var data = try webp("metadata")
        for i in 0..<3 {
            data[24 + i] = UInt8(((width - 1) >> (8*i)) & 0xFF)
            data[27 + i] = UInt8(((height - 1) >> (8*i)) & 0xFF)
        }
        return data
    }

    private func refuses(_ data: [UInt8], _ message: String) {
        do {
            _ = try Image(TestSupport.newPDF(), InputStream(data: Data(data)))
            Issue.record("read, not refused: \(message)")
        } catch {
            #expect("\(error)".contains(message), "\(error)")
        }
    }

    @Test func whatIsNotReadIsRefusedWithAMessage() throws {
        let large = try WebPImageTests.canvas(16384, 16384)
        refuses(large, WebPImageTests.tooLarge)
        refuses(try WebPImageTests.canvas(8193, 6144), WebPImageTests.tooLarge)
        do {
            _ = try ImageSize.read(InputStream(data: Data(large)))
            Issue.record("the size of a large one is read")
        } catch {
            #expect("\(error)".contains(WebPImageTests.tooLarge), "\(error)")
        }
        refuses(try WebPImageTests.canvas(38, 21), "The WebP image is not of the size of its header.")
        refuses([UInt8]("RIFF    WEBPABCD\u{4}\0\0\0abcd".utf8), "The WebP file does not start with its image.")
        refuses([UInt8]("GIF89a and the rest of it, which is not read".utf8),
                "The image is not a PNG, JPEG, BMP or WebP file.")
    }

    @Test func oneIsDrawnInAnSVG() throws {
        let picture = Data(try WebPImageTests.webp("lossless-ten")).base64EncodedString()
        let svg = "<svg width=\"100\" height=\"100\"><image width=\"37\" href=\"data:image/webp;base64,"
                + picture + "\"/></svg>"
        let memory = MemoryPDF(Compliance.PDF_1_7)
        memory.pdf.setCompression(false)
        let page = Page(memory.pdf, Letter.PORTRAIT)
        _ = try SVGImage(stream: InputStream(data: Data(svg.utf8))).setLocation(0, 0).drawOn(page)
        #expect(TestSupport.content(page).contains("37 0 0 21 0 771 cm\n/Im"))
        try memory.pdf.complete()
        #expect(TestSupport.latin1(memory.bytes).contains("/Width 37\n/Height 21\n"))
    }
}
