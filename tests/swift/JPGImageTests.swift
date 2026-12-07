/**
 * JPGImageTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

/// A CMYK JPEG that Adobe software wrote, as resources/images/cmyk.jpg is, has
/// an APP14 marker and stores its inks inverted, so the image is written with a
/// Decode array that inverts them back; one without the marker is written as
/// it is.
@Suite struct JPGImageTests {
    private static let cmyk = "resources/images/cmyk.jpg"

    // Returns the JPEG without its APP14 segment.
    private func withoutAPP14(_ jpeg: [UInt8]) -> [UInt8] {
        var i = 2
        while i + 3 < jpeg.count {
            if jpeg[i] == 0xFF && jpeg[i + 1] == 0xEE {
                let end = i + 2 + (Int(jpeg[i + 2]) << 8 | Int(jpeg[i + 3]))
                return Array(jpeg[0..<i]) + Array(jpeg[end...])
            }
            i += 1
        }
        return jpeg
    }

    private func pdfWith(_ jpeg: [UInt8]) throws -> String {
        let memory = MemoryPDF()
        let image = try Image(memory.pdf, InputStream(data: Data(jpeg)))
        image.drawOn(Page(memory.pdf, Letter.PORTRAIT))
        try memory.pdf.complete()
        return TestSupport.latin1(memory.bytes)
    }

    @Test(.enabled(if: TestSupport.exists(cmyk), "the images directory is not here"))
    func theInksOfACmykJpegAreInvertedBackOnlyWhenAdobeSoftwareWroteIt() throws {
        let jpeg = [UInt8](try Data(contentsOf: URL(fileURLWithPath: TestSupport.path(JPGImageTests.cmyk))))
        #expect(try JPGImage(InputStream(data: Data(jpeg))).isAdobe())
        #expect(try pdfWith(jpeg).contains("/Decode [1.0 0.0 1.0 0.0 1.0 0.0 1.0 0.0]"))

        let plain = withoutAPP14(jpeg)
        #expect(try !JPGImage(InputStream(data: Data(plain))).isAdobe())
        let raw = try pdfWith(plain)
        #expect(raw.contains("/DeviceCMYK"))
        #expect(!raw.contains("/Decode ["))
    }

    // A CMYK JPEG of Adobe software copied from a PDF that was read keeps the
    // /Decode array that inverts its inks back: without it, the copy would be
    // drawn as a negative (the review of 28 October 2026).
    @Test(.enabled(if: TestSupport.exists(cmyk), "the images directory is not here"))
    func aCmykJpegCopiedFromAPDFThatWasReadKeepsItsDecodeArray() throws {
        let jpeg = [UInt8](try Data(contentsOf: URL(fileURLWithPath: TestSupport.path(JPGImageTests.cmyk))))
        let want = "[ 1.0 0.0 1.0 0.0 1.0 0.0 1.0 0.0 ]"
        let memory = MemoryPDF()
        _ = try Image(memory.pdf, jpeg).drawOn(Page(memory.pdf, Letter.PORTRAIT))
        try memory.pdf.complete()
        let read = imageObjects(try TestSupport.read(memory.bytes))
        try #require(read.count == 1)
        #expect(read[0].getValue("/Decode") == want)
        let copied = MemoryPDF()
        _ = try Image(copied.pdf, read[0]).drawOn(Page(copied.pdf, Letter.PORTRAIT))
        try copied.pdf.complete()
        let copies = imageObjects(try TestSupport.read(copied.bytes))
        try #require(copies.count == 1)
        #expect(copies[0].getValue("/Decode") == want)
        #expect(copies[0].getValue("/ColorSpace") == "/DeviceCMYK")
        #expect(copies[0].stream == jpeg)
    }

    /// The image objects, in the order of their numbers.
    private func imageObjects(_ objects: [PDFobj]) -> [PDFobj] {
        return objects.filter { $0.getValue("/Subtype") == "/Image" }
    }

    // The frame header of the JPEG is what PDFjet reads it for, so a marker
    // before it that is read as one more segment hides it.

    // Returns a JPEG of 8 by 8 pixels: the SOI marker, the bytes given, and a
    // frame header of the number of color components.
    private func jpegOf(_ before: [UInt8], _ components: Int) -> [UInt8] {
        var jpeg: [UInt8] = [0xFF, 0xD8]
        jpeg.append(contentsOf: before)
        let length = 8 + 3*components
        jpeg.append(contentsOf: [0xFF, 0xC0, UInt8(length >> 8), UInt8(length & 0xFF),
                8, 0, 8, 0, 8, UInt8(components)])
        for i in 0..<components {
            jpeg.append(contentsOf: [UInt8(i + 1), 0x11, 0])
        }
        return jpeg + scanOf(components)
    }

    // A scan of the color components, its header and two bytes of data, and
    // the EOI marker, which a JPEG cut short has not.
    private func scanOf(_ components: Int) -> [UInt8] {
        let length = 6 + 2*components
        var scan: [UInt8] = [0xFF, 0xDA, UInt8(length >> 8), UInt8(length & 0xFF), UInt8(components)]
        for i in 0..<components {
            scan.append(contentsOf: [UInt8(i + 1), 0])
        }
        return scan + [0, 63, 0, 0x12, 0x34, 0xFF, 0xD9]
    }

    // The JPEG without its scan: the header alone.
    private func headerOf(_ jpeg: [UInt8], _ components: Int) -> [UInt8] {
        return Array(jpeg[..<(jpeg.count - scanOf(components).count)])
    }

    // Returns an APP14 segment of the bytes.
    private func app14(_ payload: [UInt8]) -> [UInt8] {
        return [0xFF, 0xEE, UInt8((payload.count + 2) >> 8), UInt8((payload.count + 2) & 0xFF)] + payload
    }

    // The segment Adobe software writes: "Adobe", the version, two flags and
    // the color transform.
    private var adobeAPP14: [UInt8] {
        return app14(Array("Adobe".utf8) + [0, 100, 0, 0, 0, 0, 2])
    }

    @Test func theMarkersWithoutAParameterSegmentAreNotReadAsSegments() throws {
        let markers: [[UInt8]] = [
            [0xFF, 0x00, 0x30],     // A stuffed 0xFF byte
            [0xFF, 0xD3],           // A restart marker
            [0xFF, 0x01],           // A TEM marker
            [0xFF, 0xD8],           // A nested SOI marker
            [0xFF, 0xFF],           // A fill byte
        ]
        for before in markers {
            let image = try JPGImage(InputStream(data: Data(jpegOf(before, 3))))
            #expect(image.getWidth() == 8)
            #expect(image.getHeight() == 8)
            #expect(image.getColorComponents() == 3)
        }
    }

    @Test func aJPEGThatEndsBeforeItsFrameHeaderFails() throws {
        #expect(throws: JPGImageError.endsBeforeTheFrameHeader) {
            try JPGImage(InputStream(data: Data([0xFF, 0xD8, 0xFF, 0xD9] as [UInt8])))
        }
    }

    @Test func aJPEGOfOtherThanEightBitsPerComponentFails() throws {
        // A PDF image stream of DCTDecode data delivers eight bit samples, and
        // PDFjet writes 8 as the bits per component, so a 12-bit JPEG would be
        // drawn as noise rather than refused.
        for precision: UInt8 in [0, 12, 16] {
            var jpeg = jpegOf([], 3)
            jpeg[6] = precision     // After the SOI marker, the SOF0 marker and the length
            #expect(throws: JPGImageError.unsupportedSamplePrecision(Int(precision))) {
                try JPGImage(InputStream(data: Data(jpeg)))
            }
        }
        _ = try JPGImage(InputStream(data: Data(jpegOf([], 3))))
    }

    @Test func aFrameHeaderOfTheWrongLengthFails() throws {
        // The frame header holds three bytes for each component after its
        // eight, which libjpeg checks; a reader a PDF is drawn with refuses an
        // image of another length, where MuPDF draws nothing and says "Bogus
        // marker length", so PDFjet does not embed one.
        for wrong: UInt8 in [17 - 3, 17 + 3] {
            var jpeg = jpegOf([], 3)
            jpeg[5] = wrong     // The low byte of the length of the frame header
            #expect(throws: JPGImageError.bogusFrameHeaderLength(Int(wrong), 17, 3)) {
                try JPGImage(InputStream(data: Data(jpeg)))
            }
        }
        _ = try JPGImage(InputStream(data: Data(jpegOf([], 3))))
    }

    @Test func onlyTheWholeAdobeAPP14SegmentMarksTheImage() throws {
        #expect(try JPGImage(InputStream(data: Data(jpegOf(adobeAPP14, 4)))).isAdobe())

        // Adobe's segment is twelve bytes; a shorter one is another APP14.
        let short = app14(Array("Adobe".utf8))
        #expect(try !JPGImage(InputStream(data: Data(jpegOf(short, 4)))).isAdobe())
    }

    @Test func theAdobeAPP14SegmentIsFoundAfterTheFrameHeader() throws {
        // libjpeg reads the markers of a header to the scan, so an APP14 segment
        // between the frame header and the scan marks the image too; one after
        // the scan, which no header reads, does not.
        let header = headerOf(jpegOf([], 4), 4)
        let after = header + adobeAPP14 + scanOf(4)
        #expect(try JPGImage(InputStream(data: Data(after))).isAdobe())

        let afterTheScan = header + [0xFF, 0xDA, 0x00, 0x02] + adobeAPP14 + [0xFF, 0xD9]
        #expect(try !JPGImage(InputStream(data: Data(afterTheScan))).isAdobe())
    }

    @Test func theComponentsOfTheFrameHeaderAreNotReadAsMarkers() throws {
        // The component specifications fill the rest of the frame header and can
        // hold any bytes, the 0xFF of a marker among them; here they are the
        // bytes of an Adobe APP14 segment, which is none.
        var jpeg = jpegOf([], 4)
        let components: [UInt8] = [0xFF, 0xEE, 0x00, 0x0E] + Array("Adobe".utf8) + [0x00, 0x64, 0x00]
        let at = jpeg.count - scanOf(4).count - 12
        jpeg.replaceSubrange(at..<(at + 12), with: components)
        #expect(try !JPGImage(InputStream(data: Data(jpeg))).isAdobe())
    }

    @Test func aJPEGCutShortIsRefused() throws {
        // As in an upload or a copy: one that ends in its image data, or
        // before it, is refused; not one whose thumbnail, in an APP1 segment
        // before the scan, ends with its own EOI marker, nor one with data
        // after its end, which cameras append (5 October 2026).
        let whole = jpegOf([], 3)
        for cut in [Array(whole[..<(whole.count - 2)]), headerOf(whole, 3), Array(whole[..<10])] {
            #expect(throws: (any Error).self) {
                _ = try JPGImage(InputStream(data: Data(cut)))
            }
        }
        let cutShort = "Error: The JPEG is cut short: its image data has no end."
        var error = #expect(throws: (any Error).self) {
            _ = try JPGImage(InputStream(data: Data(whole[..<(whole.count - 2)])))
        }
        #expect(TestSupport.message(error) == cutShort)

        let thumbnail: [UInt8] = [0xFF, 0xE1, 0x00, 0x08] + Array("Exif".utf8) + [0xFF, 0xD9]
        let withThumbnail = jpegOf(thumbnail, 3)
        error = #expect(throws: (any Error).self) {
            _ = try JPGImage(InputStream(data: Data(withThumbnail[..<(withThumbnail.count - 2)])))
        }
        #expect(TestSupport.message(error) == cutShort)
        _ = try JPGImage(InputStream(data: Data(withThumbnail)))

        _ = try JPGImage(InputStream(data: Data(whole + Array("trailer".utf8))))
    }

    // A JPEG whose only fault is a missing end-of-image marker, its scans
    // whole, is drawn, the marker added; one that stops in its scan is still
    // refused.
    @Test(arguments: ["restart.jpg", "orientation-1.jpg"])
    func aJPEGWithoutItsEndMarkerIsDrawnWhenItsScanIsWhole(_ name: String) throws {
        let data = [UInt8](try Data(contentsOf: URL(fileURLWithPath: TestSupport.path("tests/data/jpeg/" + name))))
        #expect(data.suffix(2) == [0xFF, 0xD9])
        let without = Array(data[..<(data.count - 2)])
        #expect(try JPGImage(without).getData() == data)
        #expect(try pdfWith(without).contains("/Subtype /Image"))
        let cutShort = "Error: The JPEG is cut short: its image data has no end."
        for cut in [data.count/2, data.count - 40] {
            let error = #expect(throws: (any Error).self) {
                _ = try JPGImage(Array(data[..<cut]))
            }
            #expect(TestSupport.message(error) == cutShort, "cut at \(cut)")
        }
    }

    @Test func anotherAPP14SegmentDoesNotUnmarkAnAdobeImage() throws {
        let before = adobeAPP14 + app14(Array("Not Adobe".utf8) + [0, 0, 0])
        #expect(try JPGImage(InputStream(data: Data(jpegOf(before, 4)))).isAdobe())
    }
    @Test func theJfifDensityGivesTheSizeTheImageIsDrawnAt() throws {
        // The JFIF segment of a JPEG holds the pixel density and the unit it
        // is in, and says how large the image is meant to be. cmyk.jpg is
        // 1200 by 800 pixels at 300 dots per inch, which is 288 by 192 points.
        let jpg = try JPGImage(TestSupport.open("resources/images/cmyk.jpg"))
        #expect(jpg.getWidth() == 1200)
        #expect(jpg.getHeight() == 800)
        #expect(abs(jpg.getPhysicalWidth() - 288.0) < 0.01)
        #expect(abs(jpg.getPhysicalHeight() - 192.0) < 0.01)

        let image = try Image(TestSupport.newPDF(), TestSupport.open("resources/images/cmyk.jpg"))
        #expect(abs(image.getWidth() - 288.0) < 0.01, "the image is not drawn at the size it asks for")
        #expect(abs(image.getHeight() - 192.0) < 0.01, "the image is not drawn at the size it asks for")
    }

    @Test func aJfifDensityThatGivesNoSizeIsPassedOver() throws {
        // Unit 0 of the JFIF segment is the ratio of the two axes and says
        // nothing about how large the image is, and a JPEG with no JFIF
        // segment at all gives no size either.
        for (what, name) in [("a ratio is not a size", "resources/images/italy-admin.jpg"),
                             ("there is no JFIF segment", "resources/images/gr-map.jpg")] {
            let jpg = try JPGImage(TestSupport.open(name))
            #expect(jpg.getPhysicalWidth() == 0.0, "\(what)")
            #expect(jpg.getPhysicalHeight() == 0.0, "\(what)")
        }
        let jpg = try JPGImage(TestSupport.open("resources/images/italy-admin.jpg"))
        let image = try Image(TestSupport.newPDF(), TestSupport.open("resources/images/italy-admin.jpg"))
        #expect(abs(image.getWidth() - Float(jpg.getWidth())) < 0.01)
        #expect(abs(image.getHeight() - Float(jpg.getHeight())) < 0.01)
    }

    @Test func theJfifDensityLeavesThePixelsOfTheImageObjectAlone() throws {
        // The size the image is drawn at is not the size of its samples: the
        // image object of the PDF holds the pixels, whatever the segment says.
        let memory = MemoryPDF()
        let image = try Image(memory.pdf, TestSupport.open("resources/images/cmyk.jpg"))
        image.setLocation(0.0, 0.0)
        image.drawOn(Page(memory.pdf, Letter.PORTRAIT))
        try memory.pdf.complete()
        let raw = TestSupport.latin1(memory.bytes)
        #expect(raw.contains("/Width 1200\n"), "the image object lost the pixels of the image")
        #expect(raw.contains("/Height 800\n"), "the image object lost the pixels of the image")
    }
    // The PDF of one image drawn on a page, the image made from a copy of the
    // bytes of its file, which are overwritten after the image is made, before
    // it is drawn and the PDF completed, when asked.
    private func imagePDF(_ file: [UInt8], _ overwrite: Bool) throws -> [UInt8] {
        let memory = MemoryPDF()
        var buf = file
        let image = try Image(memory.pdf, buf)
        if overwrite {
            for i in buf.indices {
                buf[i] = 0xA5
            }
        }
        image.drawOn(Page(memory.pdf, Letter.PORTRAIT))
        try memory.pdf.complete()
        return memory.bytes
    }

    // The PDF of imagePDF without its ID, a new one for each document, and the
    // time it was made.
    private func pdfOf(_ file: [UInt8], _ overwrite: Bool) throws -> String {
        let bytes = try imagePDF(file, overwrite)
        let raw = TestSupport.latin1(bytes).replacingOccurrences(of: TestSupport.trailerID(bytes), with: "")
        return raw.replacingOccurrences(of: #"\d{4}-?\d\d-?\d\dT?\d\d:?\d\d:?\d\dZ|/CreationDate <[0-9a-f]*>"#,
                with: "", options: .regularExpression)
    }

    // The bytes given to the initializer are the caller's to reuse after it:
    // overwritten then, the PDF is the one of bytes left as they were, and its
    // image is the image of the file, a JPEG as it is and the indexes of the
    // palette of a PNG, f147fd07 their CRC-32 as Go's image/png decodes them.
    // This test compared the PDF of the bytes with the one of a stream of
    // them, which the initializer of a stream makes with the one of bytes, so
    // it compared a code path with itself (the review of 28 October 2026).
    @Test(.enabled(if: TestSupport.exists("resources/images/italy-admin.jpg"), "the images directory is not here"),
          arguments: ["resources/images/italy-admin.jpg", "resources/images/cmyk.jpg", "resources/images/ee-map.png",
          "tests/data/jpeg/restart.jpg"])
    func theBytesOfAnImageFileCanBeReusedAfterTheImageIsMade(_ name: String) throws {
        let file = [UInt8](try Data(contentsOf: URL(fileURLWithPath: TestSupport.path(name))))
        #expect(try pdfOf(file, false) == pdfOf(file, true))
        let images = imageObjects(try TestSupport.read(try imagePDF(file, true)))
        try #require(images.count == 1)
        if name.hasSuffix(".jpg") {
            #expect(images[0].getValue("/Filter") == "/DCTDecode")
            #expect(images[0].stream == file)
        } else {
            #expect(TestSupport.crc32(images[0].getData()) == "f147fd07")
        }
    }

    @Test func aJPEGWithBytesAfterItsEndMarkerIsReadPastTheLastTwoBytes() throws {
        let data = [UInt8](try Data(contentsOf: URL(fileURLWithPath: TestSupport.path("tests/data/jpeg/restart.jpg"))))
        let trailing = data + [0, 0, 0]
        #expect(try JPGImage(trailing).getData() == trailing)
    }
}
