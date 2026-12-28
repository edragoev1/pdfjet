/**
 * SVGPatternTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

// The patterns of the SVG images, and the pictures in them.
@Suite struct SVGPatternTests {
    private static let dots = "<pattern id=\"p\" width=\"10\" height=\"5\" patternUnits=\"userSpaceOnUse\">"
            + "<rect width=\"4\" height=\"4\" fill=\"red\"/></pattern>"

    // A PNG of 2 by 1 pixels.
    private static let pictureData = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGP4"
            + "z8DAwPAfAAcAAf9+CLHQAAAAAElFTkSuQmCC"

    private func image(_ svg: String) throws -> SVGImage {
        return try SVGImage(stream: InputStream(data: Data(svg.utf8)))
    }

    // Draws an image of 100 by 100 with the content at 0, 0 on a Letter page and
    // returns the page's content and the PDF, uncompressed.
    private func draw(_ svg: String, _ compliance: Compliance = Compliance.PDF_1_7) throws -> (String, String) {
        let memory = MemoryPDF(compliance)
        memory.pdf.setCompression(false)
        memory.pdf.setTitle("Patterns")
        let page = Page(memory.pdf, Letter.PORTRAIT)
        let svgImage = try image("<svg width=\"100\" height=\"100\">" + svg + "</svg>")
        _ = svgImage.setAltDescription("Patterns")
        _ = svgImage.setLocation(0, 0)
        _ = svgImage.drawOn(page)
        let content = TestSupport.content(page)
        try memory.pdf.complete()
        return (content, TestSupport.latin1(memory.bytes))
    }

    // Returns the streams of the forms of an uncompressed PDF, in turn.
    private func forms(_ pdf: String) -> [String] {
        return pdf.components(separatedBy: "/Subtype /Form").dropFirst().map { part in
            let stream = part.components(separatedBy: "stream\n").dropFirst().joined(separator: "stream\n")
            return stream.components(separatedBy: "\nendstream")[0]
        }
    }

    // Returns the dictionaries of the tiling patterns of the PDF.
    private func tilings(_ pdf: String) -> [String] {
        return pdf.components(separatedBy: "/PatternType 1 ").dropFirst().map {
            $0.components(separatedBy: " /Resources")[0]
        }
    }

    private func count(_ text: String, _ of: String) -> Int {
        return text.components(separatedBy: of).count - 1
    }

    private func picture(_ attributes: String) -> String {
        return "<image " + attributes + " href=\"data:image/png;base64," + SVGPatternTests.pictureData + "\"/>"
    }

    @Test func aFillIsATilingPatternInAForm() throws {
        let (content, pdf) = try draw(SVGPatternTests.dots
                + "<rect x=\"20\" y=\"10\" width=\"50\" height=\"50\" fill=\"url(#p)\"/>")
        #expect(tilings(pdf) == ["/PaintType 1 /TilingType 1 /XStep 10 /YStep 5 "
                + "/Matrix [ 1 0 0 1 0 0 ] /BBox [ 0 787 10 792 ]"])
        let forms = self.forms(pdf)
        try #require(forms.count == 2)
        #expect(forms[0].contains("1 0 0 rg\n0 792 m\n4 792 l\n4 788 l\n0 788 l\nf\n")
                && forms[1].contains("/Pattern cs\n/T") && forms[1].contains(" scn\n20 782 m\n"), "\(forms)")
        #expect(count(content, " Do\n") == 1 && !content.contains(" rg\n"), "\(content)")
    }

    @Test func whatATileDrawsIsWrittenOnce() throws {
        // The tiles of a bounding box are as many as the shapes, and what is in them one
        let (_, pdf) = try draw("<pattern id=\"p\" width=\"0.5\" height=\"0.5\"><circle r=\"3\"/></pattern>"
                + "<rect width=\"40\" height=\"20\" fill=\"url(#p)\"/>"
                + "<rect y=\"50\" width=\"20\" height=\"30\" fill=\"url(#p)\"/>")
        let tilings = self.tilings(pdf)
        #expect(tilings.count == 2 && tilings[0].contains("/XStep 20 /YStep 10 ")
                && tilings[1].contains("/XStep 10 /YStep 15 /Matrix [ 1 0 0 1 0 -50 ]"), "\(tilings)")
        #expect(forms(pdf).count == 3)
    }

    @Test func theUnitsTheViewBoxAndTheTransform() throws {
        for (attributes, want) in [
                ("width=\".5\" height=\".5\" patternContentUnits=\"objectBoundingBox\"",
                    "/XStep 32 /YStep 32 /Matrix [ 0.625 0 0 0.625 "),
                ("width=\"20\" height=\"10\" patternUnits=\"userSpaceOnUse\" viewBox=\"0 0 10 10\"",
                    "/XStep 20 /YStep 10 /Matrix [ 1 0 0 1 "),
                ("width=\"20\" height=\"10\" patternUnits=\"userSpaceOnUse\" viewBox=\"0 0 10 10\" "
                    + "preserveAspectRatio=\"none\"", "/XStep 20 /YStep 20 /Matrix [ 1 0 0 0.5 "),
                ("width=\"20%\" height=\"10%\" patternUnits=\"userSpaceOnUse\" patternTransform=\"rotate(90)\"",
                    "/XStep 20 /YStep 10 /Matrix [ 0 -1 1 0 ")] {
            let (_, pdf) = try draw("<pattern id=\"p\" " + attributes + "><rect width=\"4\" height=\"4\"/></pattern>"
                    + "<rect width=\"40\" height=\"40\" fill=\"url(#p)\"/>")
            let tilings = self.tilings(pdf)
            #expect(tilings.count == 1 && tilings[0].contains(want), "\(attributes): \(tilings)")
        }
    }

    @Test func aPatternTakesWhatItHasNotFromThatOfItsHref() throws {
        let (_, pdf) = try draw(SVGPatternTests.dots + "<pattern id=\"q\" href=\"#p\" width=\"25\"/>"
                + "<pattern id=\"r\" xlink:href=\"#q\" x=\"3\"/><rect width=\"40\" height=\"40\" fill=\"url(#r)\"/>")
        let tilings = self.tilings(pdf)
        #expect(tilings.count == 1 && tilings[0].contains("/XStep 25 /YStep 5 /Matrix [ 1 0 0 1 3 0 ]"), "\(tilings)")
    }

    @Test func aPatternThatCannotBeDrawnIsTheColorAfterIt() throws {
        for pattern in ["<pattern id=\"p\" width=\"0\" height=\"5\"><rect width=\"5\" height=\"5\"/></pattern>",
                "<pattern id=\"p\" width=\"5\" height=\"5\"/>", "<pattern id=\"p\" href=\"#p\"/>",
                "<pattern id=\"p\" height=\"5\"><rect width=\"5\" height=\"5\"/></pattern>",
                "<pattern id=\"p\" width=\"1\" height=\"1\" viewBox=\"0 0 0 1\">"
                    + "<rect width=\"5\" height=\"5\"/></pattern>"] {
            let (content, pdf) = try draw(pattern + "<rect width=\"40\" height=\"40\" fill=\"url(#p) red\"/>"
                    + "<rect width=\"40\" height=\"40\" fill=\"url(#p)\"/>")
            #expect(tilings(pdf).isEmpty && count(content, "f\n") == 1 && content.contains("1 0 0 rg\n"),
                    "\(pattern): \(content)")
        }
        // In itself, and a tile of less than a tenth of a point
        let (_, pdf) = try draw("<pattern id=\"p\" width=\"10\" height=\"10\" patternUnits=\"userSpaceOnUse\">"
                + "<rect width=\"5\" height=\"5\" fill=\"url(#p) red\"/></pattern>"
                + "<rect width=\"40\" height=\"40\" fill=\"url(#p)\"/>")
        #expect(tilings(pdf).count == 1 && pdf.contains("1 0 0 rg\n"))
        let (content, _) = try draw("<pattern id=\"p\" width=\"0.05\" height=\"9\" patternUnits=\"userSpaceOnUse\">"
                + "<rect width=\"5\" height=\"5\"/></pattern><rect width=\"40\" height=\"40\" fill=\"url(#p)\"/>")
        #expect(content == "")
    }

    @Test func aPatternOfAStrokeAndItsOpacity() throws {
        let (content, pdf) = try draw(SVGPatternTests.dots + "<rect x=\"9\" y=\"9\" width=\"40\" height=\"40\" "
                + "fill=\"none\" stroke=\"url(#p)\" stroke-width=\"4\" stroke-opacity=\"0.5\"/>",
                Compliance.PDF_A_3A_UA_1)
        let forms = self.forms(pdf)
        try #require(forms.count == 2)
        #expect(forms[1].contains("/Pattern CS\n/T") && forms[1].contains(" SCN\n") && forms[1].contains("S\n"),
                "\(forms)")
        #expect(content.contains(" gs\n") && pdf.contains("/CA 0.5"), "\(content)")
    }

    @Test func aPatternOfATextIsInItsBoundingBox() throws {
        let (_, pdf) = try draw(SVGPatternTests.dots
                + "<pattern id=\"q\" width=\"1\" height=\"1\"><rect width=\"9\" height=\"9\"/></pattern>"
                + "<text y=\"20\" fill=\"url(#p)\">a</text><text y=\"50\" fill=\"url(#q)\">b</text>")
        let tilings = self.tilings(pdf)
        #expect(tilings.count == 2 && tilings[0].contains("/XStep 10 /YStep 5 ")
                && !tilings[1].contains("/XStep 16 "), "\(tilings)")
    }

    @Test func aPatternIsScaledWithTheImage() throws {
        let memory = MemoryPDF()
        memory.pdf.setCompression(false)
        let page = Page(memory.pdf, Letter.PORTRAIT)
        let svgImage = try image("<svg width=\"100\" height=\"100\" viewBox=\"0 0 200 200\">" + SVGPatternTests.dots
                + "<rect width=\"40\" height=\"40\" fill=\"url(#p)\"/></svg>")
        svgImage.scaleBy(4).setLocation(50, 60)
        svgImage.drawOn(page)
        try memory.pdf.complete()
        let tilings = self.tilings(TestSupport.latin1(memory.bytes))
        #expect(tilings.count == 1 && tilings[0].contains(
                "/XStep 20 /YStep 10 /Matrix [ 1 0 0 1 0 0 ] /BBox [ 50 722 70 732 ]"), "\(tilings)")
    }

    // Ten patterns, each of ten shapes in the next, are ten tiles.
    @Test func patternsInPatternsAreDrawnOnce() throws {
        var svg = ""
        for i in 0..<10 {
            svg += "<pattern id=\"p\(i)\" width=\"9\" height=\"9\" patternUnits=\"userSpaceOnUse\">"
                    + String(repeating: "<rect width=\"9\" height=\"9\" fill=\"url(#p\(i + 1)) red\"/>", count: 10)
                    + "</pattern>"
        }
        let limit = Duration.seconds(2)
        let time = try shortestTime(limit) {
            let (_, pdf) = try draw(svg + "<rect width=\"50\" height=\"50\" fill=\"url(#p0)\"/>")
            #expect(tilings(pdf).count == 10)
        }
        #expect(time < limit, "it took \(time)")
    }

    @Test func aPictureIsFittedToItsWidthAndHeight() throws {
        for (attributes, want) in [
                ("x=\"10\" y=\"20\" width=\"40\" height=\"40\"", "q\n40 0 0 20 10 742 cm\n/Im"),
                ("x=\"10\" y=\"20\" width=\"40\" height=\"40\" preserveAspectRatio=\"xMinYMin\"",
                    "q\n40 0 0 20 10 752 cm\n/Im"),
                ("x=\"10\" y=\"20\" width=\"40\" height=\"40\" preserveAspectRatio=\"none\"",
                    "q\n40 0 0 40 10 732 cm\n/Im"),
                ("width=\"40\" height=\"40\" preserveAspectRatio=\"xMidYMid slice\"",
                    "q\n0 792 m\n40 792 l\n40 752 l\n0 752 l\nh\nW\nn\n80 0 0 40 -20 752 cm\n/Im"),
                ("width=\"40\"", "q\n40 0 0 20 0 772 cm\n/Im"),
                ("height=\"40\" width=\"auto\"", "q\n80 0 0 40 0 752 cm\n/Im"),
                ("", "q\n2 0 0 1 0 791 cm\n/Im"),
                ("width=\"50%\" height=\"10%\"", "q\n20 0 0 10 15 782 cm\n/Im"),
                ("width=\"40\" transform=\"rotate(90 0 0) translate(0 -20)\"", "q\n0 -40 20 0 0 792 cm\n/Im")] {
            let (content, _) = try draw(picture(attributes))
            #expect(content.contains(want), "\(attributes): \(content)")
        }
        for attributes in ["width=\"0\"", "width=\"40\" height=\"-1\"", "width=\"9\" visibility=\"hidden\""] {
            #expect(try draw(picture(attributes)).0 == "", "\(attributes)")
        }
    }

    @Test func aPictureIsReadFromTheFileItselfAlone() throws {
        let base64 = SVGPatternTests.pictureData
        let data = [UInt8](Data(base64Encoded: base64)!)
        let escaped = base64.replacingOccurrences(of: "/", with: "%2f").replacingOccurrences(of: "+", with: "%2B")
        for href in ["data:image/png;base64," + base64.prefix(20) + "\n \t" + base64.dropFirst(20),
                "DATA:;Base64," + base64.replacingOccurrences(of: "=", with: ""),
                " data:image/jpeg;x=y; base64 ," + escaped] {
            #expect(SVGPicture.dataOf(SVGState.trimSpace(href)) == data, "\(href)")
            #expect(try draw("<image href=\"" + href + "\"/>").0.contains("/Im"), "\(href)")
        }
        let svg = Data("<svg width='9' height='9'></svg>".utf8).base64EncodedString()
        for href in ["", "#a", "../images/logo.png", "file:///etc/passwd", "https://example.com/a.png",
                "data:image/png," + base64, "data:image/png;base64", "data:;base64,", "data:;base64,AAAA",
                "data:;base64,!" + base64, "data:;base64,%zz" + base64, "data:;base64," + base64.prefix(60),
                "data:image/svg+xml;base64," + svg] {
            #expect(try draw("<image width=\"9\" height=\"9\" href=\"" + href + "\"/>").0 == "", "\(href)")
        }
    }

    @Test func aPictureIsAddedToThePDFOnce() throws {
        let (content, pdf) = try draw("<defs>" + picture("id=\"i\" width=\"9\"") + "</defs><use href=\"#i\"/>"
                + "<use href=\"#i\" x=\"20\" opacity=\"0.5\"/>" + picture("width=\"20\""), Compliance.PDF_A_3A_UA_1)
        #expect(count(content, " Do\n") == 3 && count(pdf, "/Subtype /Image") == 1 && count(content, " gs\n") == 1
                && pdf.contains("/ca 0.5"), "\(content)")
    }

    // The data of a picture is gone through once, not for each use of it.
    @Test func aLargePictureIsUsedManyTimes() throws {
        let svg = "<svg><defs><image id=\"i\" href=\"data:;base64," + SVGPatternTests.pictureData
                + String(repeating: "A", count: 4000000) + "\"/></defs>"
                + String(repeating: "<use href=\"#i\"/>", count: 5000) + "</svg>"
        let limit = Duration.seconds(10)
        let time = try shortestTime(limit) {
            let paths = try image(svg).paths.count
            #expect(paths == 5000)
        }
        #expect(time < limit, "it took \(time)")
    }

    // What many patterns, gradients or uses share is read once.
    @Test func patternsGradientsAndUsesReadWhatTheyShareOnce() throws {
        func named(_ element: String, _ count: Int = 4000) -> String {
            return (0..<count).map { "<\(element) id=\"q\($0)\" href=\"#p\"/>" }.joined()
        }
        let long = String(repeating: "translate(0 0) ", count: 14000)
        for svg in [
                "<pattern id=\"p\" patternTransform=\"" + long + "\" viewBox=\"" + String(repeating: " ", count: 200000)
                    + "0 0 9 9\"><g/></pattern>" + named("pattern"),
                "<linearGradient id=\"p\" gradientTransform=\"" + long + "\"><stop/></linearGradient>"
                    + named("linearGradient"),
                "<linearGradient id=\"p\" gradientUnits=\"" + String(repeating: " ", count: 1000000)
                    + "\"><stop/></linearGradient>" + named("linearGradient", 20000),
                "<linearGradient id=\"p\" href=\"" + String(repeating: "a", count: 1000000)
                    + "\"><stop/></linearGradient>" + named("linearGradient", 20000),
                "<pattern id=\"p\" href=\"" + String(repeating: "a", count: 1000000) + "\"><g/></pattern>"
                    + named("pattern", 20000),
                "<image id=\"p\" href=\"data:;base64," + String(repeating: "A", count: 1000000) + "\"/>"
                    + "<image href=\"data:;base64," + String(repeating: "A", count: 1000001) + "\"/>"
                    + String(repeating: "<use href=\"#p\"/>", count: 50000)] {
            let limit = Duration.seconds(10)
            let time = try shortestTime(limit) {
                _ = try image("<svg>" + svg + "</svg>")
            }
            #expect(time < limit, "\(svg.prefix(20)) took \(time)")
        }
    }

    // A pattern in a tspan is as deep as the tspan.
    @Test func patternsInTspansNestToALimit() throws {
        func nested(_ patterns: Int) -> String {
            return "<svg>" + (0..<patterns).map {
                "<pattern id=\"p\($0)\" width=\"9\" height=\"9\" patternUnits=\"userSpaceOnUse\"><text>"
                        + String(repeating: "<tspan>", count: 8) + "<tspan fill=\"url(#p\($0 + 1))\">a</tspan>"
                        + String(repeating: "</tspan>", count: 8) + "</text></pattern>"
            }.joined() + "<rect width=\"9\" height=\"9\" fill=\"url(#p0)\"/></svg>"
        }
        _ = try image(nested(3))
        let error = #expect(throws: (any Error).self) {
            _ = try image(nested(6))
        }
        #expect(TestSupport.message(error).contains("48 deep"))
    }

    @Test func aPictureInAPatternAndUnderAMask() throws {
        let (_, pdf) = try draw("<pattern id=\"p\" width=\"4\" height=\"4\" patternUnits=\"userSpaceOnUse\">"
                + picture("width=\"4\"") + "</pattern><mask id=\"m\">" + picture("width=\"50\"") + "</mask>"
                + "<rect width=\"50\" height=\"50\" fill=\"url(#p)\" mask=\"url(#m)\"/>")
        #expect(count(pdf, "/XObject << /Im") == 2 && count(pdf, "/Subtype /Image") == 1,
                "the forms do not name the picture")
    }

    @Test func aPictureWithTransparencyIsRefusedInPDFA1() throws {
        let data = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DQAAAEgQGALFXOsAAAAABJRU5ErkJggg=="
        let error = #expect(throws: (any Error).self) {
            _ = try draw("<image href=\"data:;base64," + data + "\"/>", Compliance.PDF_A_1B)
        }
        #expect(TestSupport.message(error).contains("cannot hold an image with transparency"))
        let (_, pdf) = try draw("<image href=\"data:;base64," + data + "\"/>")
        #expect(pdf.contains("/SMask"))
    }

    @Test func thePicturesHaveALimitedNumberOfPixels() throws {
        func picture(_ width: UInt32, _ height: UInt32) -> String {
            var large = Data(base64Encoded: SVGPatternTests.pictureData)!
            for i in 0..<4 {
                large[16 + i] = UInt8(truncatingIfNeeded: width >> UInt32(24 - 8*i))
                large[20 + i] = UInt8(truncatingIfNeeded: height >> UInt32(24 - 8*i))
            }
            return "<image href=\"data:;base64," + large.base64EncodedString() + "\"/>"
        }
        for svg in [picture(10000, 5001), picture(4000000000, 4000000000),
                picture(10000, 3000) + picture(10000, 2001)] {
            let error = #expect(throws: (any Error).self) {
                _ = try image("<svg>" + svg + "</svg>")
            }
            #expect(TestSupport.message(error) == "The pictures of the SVG have more than 50000000 pixels.")
        }
        // The same one twice is read once, and one that is not displayed is not read
        _ = try image("<svg>" + picture(10000, 3000) + picture(10000, 3000)
                + "<defs>" + picture(10000, 5001) + "</defs></svg>")
        // A BMP of the older header, which is not read, is left out
        let old = try image("<svg><image href=\"data:;base64,"
                + "Qk0AAAAAAAAAAAAAAAAMAAAAZABkAAEAGAAAAAAA\"/></svg>")
        #expect(old.paths.isEmpty)
        // Those of a BMP, whose height is below 0 from the top down
        var bmp = [UInt8](repeating: 0, count: 26)
        bmp.replaceSubrange(0..<2, with: Array("BM".utf8))
        bmp.replaceSubrange(18..<26, with: [3, 1, 0, 0, 0xFE, 0xFF, 0xFF, 0xFF])
        #expect(SVGPicture.pixels(bmp) == 518)
        bmp.replaceSubrange(18..<26, with: [0, 0, 0, 0x80, 0, 0, 0, 0x80])
        #expect(SVGPicture.pixels(bmp) == 50000001)
    }

    @Test func patternsAndPicturesOnPagesThatWereRead() throws {
        let memory = MemoryPDF()
        memory.pdf.setCompression(false)
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"
        var input = "%PDF-1.4\n"
        var offsets = [Int]()
        for object in ["<< /Type /Catalog /Pages 2 0 R >>", "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
                page, page] {
            offsets.append(input.utf8.count)
            input += "\(offsets.count) 0 obj\n" + object + "\nendobj\n"
        }
        let xref = input.utf8.count
        input += "xref\n0 5\n0000000000 65535 f \n"
        for offset in offsets {
            input += String(repeating: "0", count: 10 - "\(offset)".count) + "\(offset) 00000 n \n"
        }
        input += "trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n\(xref)\n%%EOF\n"
        var objects = try memory.pdf.read(from: InputStream(data: Data(input.utf8)))
        let svgImage = try image("<svg width=\"100\" height=\"100\">" + SVGPatternTests.dots
                + "<rect width=\"50\" height=\"50\" fill=\"url(#p)\"/>" + picture("y=\"50\" width=\"50\"") + "</svg>")
        for object in memory.pdf.getPageObjects(from: objects) {
            let page = Page(memory.pdf, object)
            svgImage.drawOn(page)
            page.complete(&objects)
        }
        try memory.pdf.addObjects(objects)
        try memory.pdf.complete()
        let pdf = TestSupport.latin1(memory.bytes)
        #expect(tilings(pdf).count == 1 && count(pdf, "/Subtype /Image") == 1 && count(pdf, "/Pic") >= 4,
                "\(tilings(pdf).count) tilings, \(count(pdf, "/Subtype /Image")) pictures")
    }

    private static let textStroke = "<text x=\"10\" y=\"50\" font-size=\"20\" stroke=\"url(#p) red\" "
            + "stroke-width=\"2\" "

    @Test func aPatternOnTheStrokeOfATextIsDrawnInItsShape() throws {
        for (attributes, invisible) in [
                ("fill=\"none\"", true),    // Invisible, so that it is found and read
                ("fill=\"blue\"", false),
                ("fill=\"blue\" paint-order=\"stroke\"", false),
                ("fill=\"none\" stroke-opacity=\"0.5\"", true)] {
            let (content, pdf) = try draw(SVGPatternTests.dots + SVGPatternTests.textStroke + attributes
                    + ">Text</text>", Compliance.PDF_A_3A_UA_1)
            let all = forms(pdf).joined(separator: "\0")
            #expect(all.contains("0 0 0 RG\n2 w\nBT\n") && all.contains("\n1 Tr\n")
                    && all.contains(" scn\n0 692 100 100 re\nf\n") && !all.contains("/Pattern CS")
                    && tilings(pdf).count == 1 && count(pdf, "/S /Alpha") == 1, "\(attributes): forms \(all)")
            #expect(!content.contains(" RG\n") && count(content, "BT\n") == 1
                    && content.contains("3 Tr\n") == invisible
                    && content.contains("/GS1 gs\n") == attributes.contains("opacity"),
                    "\(attributes): content \(content)")
            let mask = try #require(content.range(of: "/SM"))
            let text = try #require(content.range(of: "BT\n"))
            #expect((mask.lowerBound < text.lowerBound) == attributes.contains("paint-order"),
                    "\(attributes): order \(content)")
        }
        let (_, pdf) = try draw(SVGPatternTests.dots + SVGPatternTests.textStroke + "fill=\"url(#p)\">Text</text>")
        #expect(tilings(pdf).count == 1)    // One for both
    }

    @Test func aPatternOnTheStrokeOfATextInPDFA1IsItsMeanColor() throws {
        let pattern = "<pattern id=\"p\" width=\"4\" height=\"4\" patternUnits=\"userSpaceOnUse\">"
        let text = SVGPatternTests.textStroke + "fill=\"none\">Text</text>"
        var (content, pdf) = try draw(pattern + "<rect width=\"2\" height=\"4\" fill=\"red\"/>"
                + "<rect x=\"2\" width=\"2\" height=\"4\" fill=\"blue\"/></pattern>" + text, Compliance.PDF_A_1A)
        #expect(content.contains("0.5 0 0.5 RG\n2 w\n") && !pdf.contains("/SMask"), "\(content)")
        // Tiles that draw nothing
        (content, pdf) = try draw(pattern + "<g/></pattern>" + text, Compliance.PDF_A_1A)
        #expect(!content.contains("BT\n"), "\(content)")
    }

    @Test func aPatternOfAPictureOnTheStrokeOfATextInPDFA1IsTheColorAfterIt() throws {
        let pattern = "<pattern id=\"p\" width=\"4\" height=\"4\" patternUnits=\"userSpaceOnUse\">"
                + "<image width=\"4\" height=\"4\" href=\"data:image/jpeg;base64," + SVGRecolorTests.jpeg
                + "\"/></pattern>"
        for (stroke, color) in [("url(#p) red", "1 0 0 RG\n"), ("url(#p)", "0 0 0 RG\n")] {
            let text = "<text y=\"40\" font-size=\"20\" fill=\"none\" stroke=\"" + stroke + "\">Text</text>"
            // Twice, as the mean is taken once
            let (content, _) = try draw(pattern + text + text, Compliance.PDF_A_1A)
            #expect(count(content, "\n1 Tr\n") == 2 && count(content, color) == 1, "\(stroke): \(content)")
        }
    }

    @Test func aPatternOnTheStrokeOfATextThatIsNotDrawnIsTheColorAfterIt() throws {
        let (content, _) = try draw("<pattern id=\"p\" width=\"0\" height=\"4\"><rect width=\"9\" height=\"9\"/>"
                + "</pattern>" + SVGPatternTests.textStroke + "fill=\"none\">Text</text>")
        #expect(content.contains("1 0 0 RG\n2 w\n"), "\(content)")
    }
}
