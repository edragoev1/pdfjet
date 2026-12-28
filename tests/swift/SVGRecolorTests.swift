/**
 * SVGRecolorTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

// The filters of the SVG images that change colors.
@Suite struct SVGRecolorTests {
    // A white JPEG of 16 by 16 pixels.
    private static let jpeg = "/9j/2wCEAAgGBgcGBQgHBwcJCQgKDBQNDAsLDBkSEw8UHRofHh0aHBwgJC4nICIsIxwcKDcpLDAxNDQ0Hyc5"
            + "PTgyPC4zNDIBCQkJDAsMGA0NGDIhHCEyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIy"
            + "MjIyMjIyMjIyMv/AABEIABAAEAMBIgACEQEDEQH/xAGiAAABBQEBAQEBAQAAAAAAAAAAAQIDBAUGBwgJCgsQ"
            + "AAIBAwMCBAMFBQQEAAABfQECAwAEEQUSITFBBhNRYQcicRQygZGhCCNCscEVUtHwJDNicoIJChYXGBkaJSYn"
            + "KCkqNDU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6g4SFhoeIiYqSk5SVlpeYmZqio6Sl"
            + "pqeoqaqys7S1tre4ubrCw8TFxsfIycrS09TV1tfY2drh4uPk5ebn6Onq8fLz9PX29/j5+gEAAwEBAQEBAQEB"
            + "AQAAAAAAAAECAwQFBgcICQoLEQACAQIEBAMEBwUEBAABAncAAQIDEQQFITEGEkFRB2FxEyIygQgUQpGhscEJ"
            + "IzNS8BVictEKFiQ04SXxFxgZGiYnKCkqNTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqC"
            + "g4SFhoeIiYqSk5SVlpeYmZqio6Slpqeoqaqys7S1tre4ubrCw8TFxsfIycrS09TV1tfY2dri4+Tl5ufo6ery"
            + "8/T19vf4+fr/2gAMAwEAAhEDEQA/APf6KKKAP//Z"

    private static let photo = ##"<image x="10" y="10" width="50" height="50" style="filter:sepia(1)" "##
            + ##"href="data:image/jpeg;base64,"## + jpeg + ##""/>"##

    private static func step(_ function: String, _ value: String) throws -> SVGColorStep? {
        return SVGColorStep(try #require(SVGColorStep.function(function, value)), nil, false)
    }

    // Returns the image of 300 by 300 with the content.
    private func image(_ svg: String) throws -> SVGImage {
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"300\" height=\"300\">" + svg + "</svg>"
        return try SVGImage(stream: InputStream(data: Data(svg.utf8)))
    }

    // Draws the image at 0, 0 on a Letter page and returns the page's content and
    // the PDF, uncompressed.
    private func draw(_ svg: String, _ compliance: Compliance = Compliance.PDF_1_7) throws -> (String, String) {
        let memory = MemoryPDF(compliance)
        memory.pdf.setCompression(false)
        memory.pdf.setTitle("Filters")
        let page = Page(memory.pdf, Letter.PORTRAIT)
        let svgImage = try image(svg)
        svgImage.setAltDescription("Filters")
        svgImage.setLocation(0, 0)
        svgImage.drawOn(page)
        let content = TestSupport.content(page)
        try memory.pdf.complete()
        return (content, TestSupport.latin1(memory.bytes))
    }

    private func count(_ text: String, _ of: String) -> Int {
        return text.components(separatedBy: of).count - 1
    }

    @Test func theFunctionsOfTheFilterProperty() throws {
        let c: Int32 = 0x336699
        for (function, value, want) in [
            ("grayscale", "", 0x5f5f5f), ("grayscale", "100%", 0x5f5f5f), ("grayscale", "7", 0x5f5f5f),
            ("grayscale", "50%", 0x49627c), ("sepia", "1", 0x7f7158), ("saturate", "0", 0x5f5f5f),
            ("saturate", "2", 0x076dd3), ("invert", "1", 0xcc9966), ("invert", "50%", 0x808080),
            ("brightness", "2", 0x66ccff), ("brightness", "0", 0x000000), ("contrast", "0", 0x808080),
            ("contrast", "200%", 0x004db3), ("hue-rotate", "360deg", c), ("hue-rotate", "180deg", 0x8b5825),
            ("hue-rotate", "0.5turn", 0x8b5825), ("hue-rotate", "200grad", 0x8b5825), ("hue-rotate", "", c),
        ] as [(String, String, Int32)] {
            let got = try SVGRecolorTests.step(function, value)?.of(c) ?? c
            #expect(got == want, "\(function)(\(value)): \(String(got, radix: 16))")
        }
        for (function, value) in [("grayscale", "-1"), ("grayscale", "x"), ("hue-rotate", "90"), ("hue-rotate", "1px"),
                ("brightness", "NaN"), ("contrast", "1e9"), ("glow", "1"), ("grayscale", "1 1")] {
            #expect(SVGColorStep.function(function, value) == nil, "\(function)(\(value)) is read")
        }
        for (function, value) in [("grayscale", "0"), ("saturate", "1"), ("brightness", "100%"), ("contrast", "1"),
                ("invert", "0"), ("sepia", "0"), ("hue-rotate", "0")] {
            let step = try SVGRecolorTests.step(function, value)
            #expect(step == nil, "\(function)(\(value)) changes a color")
        }
    }

    private func recolored(_ step: String, _ fill: String) throws -> String {
        let content = try draw("<filter id=\"f\">" + step + "</filter>"
                + "<rect x=\"50\" y=\"50\" width=\"60\" height=\"40\" fill=\"" + fill + "\" filter=\"url(#f)\"/>").0
        #expect(!content.contains(" Do\n"), "\(step): \(content)")
        let end = try #require(content.range(of: " rg\n50 742 m\n"), "\(step): \(content)").lowerBound
        return String(content[..<end].split(separator: "\n").last!)
    }

    @Test func theStepsOfAFilterKeepAShapeAShape() throws {
        let sRGB = ##" color-interpolation-filters="sRGB""##
        for (step, fill, want) in [
            (##"<feColorMatrix type="saturate" values="0""## + sRGB + "/>", "red", "0.21 0.21 0.21"),
            (##"<feColorMatrix type="saturate" values="0"/>"##, "red", "0.5 0.5 0.5"),      // In linear RGB
            (##"<feColorMatrix type="saturate"/>"##, "red", "1 0 0"),
            (##"<feColorMatrix type="hueRotate" values="0"/>"##, "red", "1 0 0"),
            (##"<feColorMatrix type="luminanceToAlpha"/>"##, "red", "1 0 0"),       // Not drawn
            (##"<feColorMatrix values="0 0 1 0 0 1 0 0 0 0 0 1 0 0 0 0 0 0 1 0"/>"##, "red", "0 1 0"),
            ("<feComponentTransfer" + sRGB + ##"><feFuncR type="gamma" exponent="2"/></feComponentTransfer>"##,
                "#800000", "0.25 0 0"),
            ("<feComponentTransfer" + sRGB + ##"><feFuncG type="table" tableValues="1 0 1"/></feComponentTransfer>"##,
                "red", "1 1 0"),
            ("<feComponentTransfer" + sRGB + ##"><feFuncB type="discrete" tableValues=".2 1"/>"##
                + ##"<feFuncR type="linear" slope=".4"/></feComponentTransfer>"##, "red", "0.4 0 0.2"),
            (##"<feComponentTransfer><feFuncB type="discrete" tableValues=""/></feComponentTransfer>"##, "red",
                "1 0 0"),
        ] {
            let got = try recolored(step, fill)
            #expect(got == want, "\(step)")
        }
    }

    @Test func whatAnInnerFilterDrawsIsRecoloredToo() throws {
        let content = try draw(##"<g style="filter:grayscale(1)">"##
                + ##"<rect x="50" y="50" width="60" height="40" fill="red" "##
                + ##"style="filter:drop-shadow(3px 3px 0 blue)"/></g>"##).0
        #expect(content.contains("0.07 0.07 0.07 rg\n") && !content.contains("0 0 1 rg"), "\(content)")
    }

    @Test func theStopsOfAGradient() throws {
        let image = try self.image("")
        let gradient = SVGGradient()
        gradient.stops = [SVGStop(offset: 0.0, color: 0xff0000, opacity: 1.0),
                SVGStop(offset: 1.0, color: 0x0000ff, opacity: 0.5)]
        let gray = try #require(try SVGRecolorTests.step("grayscale", "1"))
        let line = try #require(image.recoloring([gray])).gradient(gradient)
        #expect(line.stops.map { $0.color } == [0x363636, 0x121212] && line.stops[1].opacity == 0.5)
        let linear = try #require(SVGColorStep(SVGColorStep.saturation(0.0, 0.213, 0.072), nil, true))
        let bent = try #require(image.recoloring([linear])).gradient(gradient)
        try #require(bent.stops.count == 9)
        #expect(bent.stops[4].offset == 0.5 && bent.stops[4].opacity == 0.75)
        // The gradient itself is as it was, and the recoloring is made once
        #expect(gradient.stops.count == 2 && gradient.stops[0].color == 0xff0000)
        let next = try #require(image.recolorings).next
        #expect(next.count == 2 && image.recoloring([linear]) === next[ObjectIdentifier(linear)])
    }

    // Returns the PNG of 7 by 40 pixels, of the bytes of each, whose rows have each
    // of the filter types.
    private func png(_ colorType: UInt8, _ bits: UInt8, _ pixel: (Int, Int) -> [UInt8]) throws -> ImageData {
        func chunk(_ name: String, _ data: [UInt8]) -> [UInt8] {
            let body = Array(name.utf8) + data
            let crc = UInt32(TestSupport.crc32(body), radix: 16)!
            return number(UInt32(data.count)) + body + number(crc)
        }
        func number(_ n: UInt32) -> [UInt8] {
            return [UInt8(n >> 24), UInt8(n >> 16 & 0xFF), UInt8(n >> 8 & 0xFF), UInt8(n & 0xFF)]
        }
        func paeth(_ a: Int, _ b: Int, _ c: Int) -> Int {
            let p = a + b - c
            if abs(p - a) <= abs(p - b) && abs(p - a) <= abs(p - c) {
                return a
            }
            return (abs(p - b) <= abs(p - c)) ? b : c
        }
        let size = pixel(0, 0).count
        var above = [UInt8](repeating: 0, count: 7*size)
        var rows = [UInt8]()
        for y in 0..<40 {
            let row = (0..<7).flatMap { pixel($0, y) }
            rows.append(UInt8(y % 5))
            for i in 0..<row.count {
                let left = (i < size) ? 0 : Int(row[i - size])
                let corner = (i < size) ? 0 : Int(above[i - size])
                let up = Int(above[i])
                let guess = [0, left, up, (left + up) / 2, paeth(left, up, corner)][y % 5]
                rows.append(row[i] &- UInt8(guess))
            }
            above = row
        }
        return try ImageData([0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]
                + chunk("IHDR", number(7) + number(40) + [bits, colorType, 0, 0, 0])
                + chunk("IDAT", TestSupport.deflate(rows)) + chunk("IEND", []))
    }

    private static func color(_ x: Int, _ y: Int) -> [UInt8] {
        return [UInt8(x*30), UInt8(y*6), UInt8(truncatingIfNeeded: x*y + 1)]
    }

    @Test func thePictures() throws {
        let image = try self.image("")      // The recolorings do not keep it
        let invert = try #require(try SVGRecolorTests.step("invert", "1"))
        let r = try #require(image.recoloring([invert]))
        let rgb = try png(2, 8, SVGRecolorTests.color)
        let deep = try png(2, 16) { (x, y) in SVGRecolorTests.color(x, y).flatMap { [$0, $0] } }
        for data in [rgb, deep] {
            let before = SVGPictureData(data)
            let made = r.picture(before)
            #expect(made !== before && r.picture(before) === made)
            #expect(made.image.bitsPerComponent == 8 && made.image.decodeColors == 0)
            let pixels = try TestSupport.inflate(made.image.data)
            let want = (0..<7*40).flatMap { SVGRecolorTests.color($0 % 7, $0 / 7).map { 255 - $0 } }
            #expect(pixels == want, "\(data.bitsPerComponent) bits")
        }
        let gray = try png(0, 8) { (x, y) in [UInt8(truncatingIfNeeded: x*y)] }
        var made = r.picture(SVGPictureData(gray)).image
        let palette = try #require(made.palette)
        #expect(palette.count == 768 && palette[0] == 255 && palette[767] == 0 && made.data == gray.data
                && made.decodeColors == gray.decodeColors && gray.palette == nil)
        // The transparent color of a PNG is that of its pixels before
        var keyed = rgb
        keyed.colorKeyMask = [30, 30, 6, 6, 2, 2]
        made = r.picture(SVGPictureData(keyed)).image
        let alpha = try TestSupport.inflate(made.alpha)
        #expect(made.colorKeyMask == nil && alpha.count == 280 && alpha.indices.filter { alpha[$0] == 0 } == [8])
        let photo = try ImageData([UInt8](Data(base64Encoded: SVGRecolorTests.jpeg)!))
        made = r.picture(SVGPictureData(photo)).image
        let samples = try TestSupport.inflate(try #require(made.recolor))
        #expect(samples.count == 3*17*17*17 && samples[0] == 255 && samples[3*16] == 0 && samples[3*16 + 1] == 255)
        var inks = photo
        inks.colorSpace = "DeviceCMYK"
        var broken = rgb
        broken.data = Array(broken.data[..<(broken.data.count/2)])
        for data in [SVGPictureData(inks), SVGPictureData(broken)] {
            #expect(r.picture(data) === data)
        }
    }

    @Test func thePicturesInManyColorsAreLimited() throws {
        let photo = try ImageData([UInt8](Data(base64Encoded: SVGRecolorTests.jpeg)!))
        let svg = try image("")
        let invert = try #require(try SVGRecolorTests.step("invert", "1"))
        let r = try #require(svg.recoloring([invert]))
        let data = SVGPictureData(photo)
        _ = r.picture(data)
        _ = r.picture(data)     // Made once
        #expect(svg.filterWork == Int64(20*photo.data.count + 8*17*17*17))
        let work = svg.filterWork
        _ = r.picture(SVGPictureData(try png(0, 8) { (_, _) in [0] }))
        #expect(svg.filterWork == work + 20*7*40)
        var large = photo
        large.data = [UInt8](repeating: 0, count: Int(SVGRaster.MAX_WORK / 20))
        let before = SVGPictureData(large)
        #expect(r.picture(before) === before && svg.filterWork > SVGRaster.MAX_WORK)
    }

    @Test func aJPEGIsInTheFileAsItWas() throws {
        let photo = TestSupport.latin1([UInt8](Data(base64Encoded: SVGRecolorTests.jpeg)!))
        for level in [Compliance.PDF_1_7, Compliance.PDF_A_3A_UA_1, Compliance.PDF_A_1A] {
            let pdf = try draw(SVGRecolorTests.photo, level).1
            #expect(count(pdf, photo) == 1 && count(pdf, "/ColorSpace [/DeviceN [/R /G /B] /DeviceRGB ") == 1
                    && count(pdf, "/FunctionType 0") == 1, "\(level)")
        }
    }

    @Test func aPictureOnAPageThatWasRead() throws {
        var objects = try TestSupport.read(TestSupport.pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>", "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << >> >>"]))
        let memory = MemoryPDF()
        let page = Page(memory.pdf, TestSupport.pageObjects(objects)[0])
        try image(SVGRecolorTests.photo).drawOn(page)
        page.complete(&objects)
        try memory.pdf.addObjects(objects)
        try memory.pdf.complete()
        let pdf = TestSupport.latin1(memory.bytes)
        #expect(pdf.contains("/NChannel") && count(pdf, "/FunctionType 0") == 1)
    }

    @Test func oneImageInTwoPDFsHasTheFontsOfEach() throws {
        let shared = try image(##"<g style="filter:grayscale(1)"><text x="10" y="50" fill="red">Text</text></g>"##)
        var sizes = [Int]()
        for _ in 0..<2 {
            let memory = MemoryPDF()
            for _ in 0..<2 {
                shared.drawOn(Page(memory.pdf, PageSize(300, 300)))
            }
            try memory.pdf.complete()
            #expect(TestSupport.latin1(memory.bytes).contains("/FontFile3"))
            sizes.append(memory.bytes.count)
        }
        #expect(sizes[0] == sizes[1], "\(sizes)")
    }

    @Test func filtersInFiltersAreNotDrawnWithoutEnd() throws {
        // Each filter draws what is in it in 16 colors
        var filter = "<filter id=\"f\">"
        var merge = ""
        for i in 0..<16 {
            filter += "<feColorMatrix in=\"SourceGraphic\" type=\"hueRotate\" values=\"\(1 + i % 9)"
                    + String(repeating: "0", count: i / 9) + "\" result=\"s\(i)\"/>"
            merge += "<feMergeNode in=\"s\(i)\"/>"
        }
        filter += "<feMerge>" + merge + "</feMerge></filter>"
        let svg = try image(filter + String(repeating: ##"<g filter="url(#f)">"##, count: 8)
                + ##"<rect width="50" height="50" fill="red"/>"## + String(repeating: "</g>", count: 8))
        let memory = MemoryPDF()
        svg.drawOn(Page(memory.pdf, PageSize(300, 300)))
        let error = #expect(throws: (any Error).self) {
            try memory.pdf.complete()
        }
        #expect(TestSupport.message(error).contains("too many to draw"))
    }

    // Groups, some with filters, in as many elements as an SVG can nest.
    @Test func colorsAreChangedOnASmallStack() throws {
        let shape = ##"<pattern id="p" width="9" height="9" patternUnits="userSpaceOnUse"><circle r="9"/></pattern>"##
                + ##"<rect width="50" height="50" fill="url(#p)"/><text y="9" fill="url(#p)">A</text>"##
        func nested(_ outer: String, _ inner: String) -> String {
            return outer + String(repeating: inner, count: 42) + shape + String(repeating: "</g>", count: 43)
        }
        let gray = ##"<g style="filter:grayscale(1)">"##
        let shadow = ##"<g style="filter:drop-shadow(1px 1px 1px red) sepia(1)">"##
        let svgs = [nested(gray, gray), nested(gray, ##"<g opacity="0.9">"##), nested(shadow, ##"<g opacity="0.9">"##)]
        let finished = DispatchSemaphore(value: 0)
        nonisolated(unsafe) var failures = [String]()
        let thread = Thread {
            for svg in svgs {
                do {
                    _ = try self.draw(svg)
                } catch {
                    failures.append("\(error)")
                }
            }
            finished.signal()
        }
        thread.stackSize = 512*1024
        thread.start()
        finished.wait()
        #expect(failures.isEmpty, "\(failures)")
    }
}
