/**
 * SVGMaskTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

// The masks of the SVG images, and the gradients of strokes and texts, which
// are drawn in forms of their own.
@Suite struct SVGMaskTests {
    private static let stops = "<stop offset=\"0\" stop-color=\"#ff0000\"/><stop offset=\"1\" stop-color=\"#0000ff\"/>"
    private static let fade = "<stop offset=\"0\" stop-color=\"#ff0000\"/>"
            + "<stop offset=\"1\" stop-color=\"#0000ff\" stop-opacity=\"0\"/>"
    private static let masked = "<g mask=\"url(#m)\"><rect width=\"50\" height=\"50\" fill=\"red\"/>"
            + "<rect x=\"40\" width=\"50\" height=\"50\" fill=\"blue\"/></g>"
    private static let square = "<mask id=\"m\"><rect width=\"60\" height=\"60\" fill=\"white\"/></mask>"

    private func image(_ svg: String) throws -> SVGImage {
        return try SVGImage(stream: InputStream(data: Data(svg.utf8)))
    }

    // Draws an image of 100 by 100 with the content at 0, 0 on a Letter page and
    // returns the page's content and the PDF, uncompressed.
    private func maskPDF(_ svg: String, _ compliance: Compliance = Compliance.PDF_1_7) throws -> (String, String) {
        let memory = MemoryPDF(compliance)
        memory.pdf.setCompression(false)
        memory.pdf.setTitle("Masks")
        let page = Page(memory.pdf, Letter.PORTRAIT)
        let svgImage = try image("<svg width=\"100\" height=\"100\">" + svg + "</svg>")
        _ = svgImage.setAltDescription("A mask")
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

    private func count(_ text: String, _ of: String) -> Int {
        return text.components(separatedBy: of).count - 1
    }

    @Test func aMaskFadesItsElementAsOneGroup() throws {
        let (content, pdf) = try maskPDF(SVGMaskTests.square + SVGMaskTests.masked)
        let forms = self.forms(pdf)
        try #require(forms.count == 2, "\(forms)")
        #expect(forms[0].contains("1 1 1 rg\n0 792 m\n60 792 l\n"), "\(forms)")
        #expect(forms[1].contains("1 0 0 rg\n") && forms[1].contains("0 0 1 rg\n"), "\(forms)")
        #expect(!content.contains(" rg\n") && count(content, " gs\n") == 1 && count(content, " Do\n") == 1
                && content.hasPrefix("q\n/SM"), "\(content)")
        #expect(count(pdf, "/SMask << /Type /Mask /S /Luminosity /G ") == 1
                && count(pdf, "/BBox [ 0 692 100 792 ] /Group << /S /Transparency /CS /DeviceRGB >>") == 2,
                "no soft mask, or no groups")
        // 10 percent around the bounding box, 90 by 50, is where the mask is
        #expect(forms[0].contains("-9 797 m\n99 797 l\n99 737 l\n-9 737 l\n"),
                "the mask is not cut to its region: \(forms[0])")
    }

    @Test func aMaskOfTypeAlphaFadesByItsAlpha() throws {
        for mask in ["<mask id=\"m\" mask-type=\"alpha\">", "<mask id=\"m\" style=\"mask-type:alpha\">"] {
            let (_, pdf) = try maskPDF(mask + "<rect width=\"60\" height=\"60\" fill-opacity=\"0.5\"/></mask>"
                    + SVGMaskTests.masked)
            #expect(pdf.contains("/SMask << /Type /Mask /S /Alpha /G ") && pdf.contains("/ca 0.5"),
                    "\(mask): no mask of alpha")
        }
    }

    @Test func theUnitsOfAMaskPlaceItsContentAndItsRegion() throws {
        let (_, pdf) = try maskPDF("<mask id=\"m\" maskContentUnits=\"objectBoundingBox\" maskUnits=\"userSpaceOnUse\""
                + " x=\"20\" y=\"20\" width=\"30\" height=\"30\">"
                + "<rect width=\"0.5\" height=\"1\" fill=\"white\"/></mask>"
                + "<rect x=\"10\" y=\"10\" width=\"40\" height=\"20\" mask=\"url(#m)\"/>")
        let forms = self.forms(pdf)
        #expect(forms.count == 2 && forms[0].contains("20 772 m\n50 772 l\n50 742 l\n20 742 l\n")
                && forms[0].contains("10 782 m\n30 782 l\n30 762 l\n10 762 l\n"), "\(forms)")
    }

    @Test func aMaskInheritsFromTheElementsItIsInAndNotFromTheOneItMasks() throws {
        let (_, pdf) = try maskPDF("<g fill=\"lime\"><mask id=\"m\" opacity=\"0.5\" display=\"none\""
                + " transform=\"scale(2)\"><rect width=\"60\" height=\"60\"/></mask></g>"
                + "<g fill=\"red\" mask=\"url(#m)\"><rect width=\"50\" height=\"50\"/></g>")
        let forms = self.forms(pdf)
        #expect(forms.count == 2 && forms[0].contains("0 1 0 rg\n0 792 m\n60 792 l\n") && !pdf.contains("/ca 0.5"),
                "\(forms)")
    }

    @Test func aMaskThatIsNotThereIsLeftOutAndAnEmptyOneHidesTheElement() throws {
        for mask in ["", "<g id=\"m\"/>"] {
            let (content, pdf) = try maskPDF(mask + SVGMaskTests.masked)
            #expect(content.contains("1 0 0 rg\n") && !pdf.contains("/SMask"), "\(mask): \(content)")
        }
        for mask in ["<mask id=\"m\"/>", "<mask id=\"m\" width=\"0\"><rect width=\"9\" height=\"9\"/></mask>"] {
            let (content, _) = try maskPDF(mask + SVGMaskTests.masked)
            #expect(content == "", "\(mask)")
        }
        // A mask that masks what it draws with itself is drawn without
        let (content, _) = try maskPDF("<mask id=\"m\"><rect width=\"60\" height=\"60\" fill=\"white\""
                + " mask=\"url(#m)\"/></mask>" + SVGMaskTests.masked)
        #expect(count(content, " Do\n") == 1, "\(content)")
    }

    @Test func masksAreNested() throws {
        let (content, pdf) = try maskPDF("<mask id=\"n\"><rect width=\"30\" height=\"30\" fill=\"white\"/></mask>"
                + "<mask id=\"m\"><rect width=\"60\" height=\"60\" fill=\"white\" mask=\"url(#n)\"/></mask>"
                + "<g mask=\"url(#m)\"><rect width=\"50\" height=\"50\" fill=\"red\" mask=\"url(#n)\"/></g>")
        let forms = self.forms(pdf)
        // The mask n is one form in the region of the rect of 60 and one in that of 50
        #expect(forms.count == 6 && count(forms.joined(), " gs\n") == 2 && count(content, " gs\n") == 1,
                "\(forms.count) forms, content \(content)")
    }

    @Test func anImageDrawnTwiceWritesItsFormsOnce() throws {
        let memory = MemoryPDF()
        memory.pdf.setCompression(false)
        let svgImage = try image("<svg width=\"100\" height=\"100\">" + SVGMaskTests.square + SVGMaskTests.masked
                + "</svg>")
        for _ in 0..<2 {
            _ = svgImage.drawOn(Page(memory.pdf, Letter.PORTRAIT))
        }
        try memory.pdf.complete()
        let pdf = TestSupport.latin1(memory.bytes)
        #expect(forms(pdf).count == 2 && count(pdf, "/SMask") == 1, "\(forms(pdf).count) forms")
    }

    @Test func pdfA1DrawsTheElementWhole() throws {
        let (content, pdf) = try maskPDF(SVGMaskTests.square + SVGMaskTests.masked, Compliance.PDF_A_1B)
        #expect(!pdf.contains("/SMask") && !pdf.contains("/Transparency") && content.contains("1 0 0 rg\n"),
                "\(content)")
    }

    @Test func aGradientStrokeIsAPatternInAForm() throws {
        let (content, pdf) = try maskPDF("<linearGradient id=\"g\">" + SVGMaskTests.stops + "</linearGradient>"
                + "<path d=\"M10 10 L90 40\" stroke=\"url(#g)\" stroke-width=\"4\" stroke-dasharray=\"6 2\""
                + " stroke-linecap=\"round\"/>")
        let forms = self.forms(pdf)
        #expect(forms.count == 1 && forms[0].contains(
                "/Pattern CS\n/P1 SCN\n[6 2] 0 d\n1 J\n4 w\n10 782 m\n90 752 l\nS\n"), "\(forms)")
        #expect(content.contains("/Fm") && !pdf.contains("/SMask") && pdf.contains("/Pattern << /P1 << /Type /Pattern "
                + "/PatternType 2 /Matrix [ 80 0 0 -30 10 782 ] /Shading << /ShadingType 2"), "\(content)")
    }

    @Test func aGradientStrokeFadesThroughASoftMaskButNotInPDFA1() throws {
        let svg = "<linearGradient id=\"g\">" + SVGMaskTests.fade
                + "</linearGradient><path d=\"M10 10 L90 40\" stroke=\"url(#g)\"/>"
        var (_, pdf) = try maskPDF(svg)
        #expect(forms(pdf).count == 2 && pdf.contains("/Group << /S /Transparency /CS /DeviceGray >>")
                && count(pdf, "/SMask") == 1, "no fade")
        (_, pdf) = try maskPDF(svg, Compliance.PDF_A_1B)
        #expect(forms(pdf).count == 1 && !pdf.contains("/SMask") && !pdf.contains("/Transparency"),
                "a fade in PDF/A-1")
    }

    @Test func aStrokeOfARepeatedGradientIsPaintedToItsMiters() throws {
        // 100 wide, and the stroke 2 times 4 past it on both sides: 2 copies more
        let (_, pdf) = try maskPDF("<linearGradient id=\"g\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" x2=\"50\""
                + " spreadMethod=\"repeat\">" + SVGMaskTests.stops
                + "</linearGradient><rect width=\"100\" height=\"50\" stroke=\"url(#g)\" stroke-width=\"4\"/>")
        #expect(pdf.contains("/Coords [ -50 0 150 0 ]"), "the gradient ends inside the stroke")
    }

    @Test func aTextOfAGradientIsTextInAForm() throws {
        let gradient = "<linearGradient id=\"g\">" + SVGMaskTests.stops + "</linearGradient>"
        let (content, pdf) = try maskPDF(gradient
                + "<text x=\"10\" y=\"50\" font-size=\"20\" fill=\"url(#g)\">Text</text>", Compliance.PDF_A_3A_UA_1)
        let forms = self.forms(pdf)
        #expect(forms.count == 1 && forms[0].contains("/Pattern cs\n/P1 scn\n") && forms[0].contains("BT\n")
                && !content.contains("BT\n") && pdf.contains("/Resources << /Font << /F"), "\(forms)")
    }

    @Test func aGradientOnTheStrokeOfATextIsDrawnInItsShape() throws {
        let gradient = "<linearGradient id=\"g\">" + SVGMaskTests.stops + "</linearGradient>"
        for (attributes, invisible, faded) in [
            (##"fill="none""##, true, false),                       // Invisible, so that it is found and read
            (##"fill="red""##, false, false),                       // Its fill is read
            (##"fill="red" paint-order="stroke""##, false, false),  // The stroke first
            (##"fill="none" stroke-opacity="0.5""##, true, true),   // Faded as one
        ] {
            let (content, pdf) = try maskPDF(gradient
                    + ##"<text x="10" y="50" font-size="20" stroke="url(#g)" stroke-width="2" "##
                    + attributes + ">Text</text>", Compliance.PDF_A_3A_UA_1)
            let forms = self.forms(pdf)
            try #require(forms.count == 3, "\(attributes): \(forms)")
            // The shape, the gradient, which is a form of its own, and the group of it
            #expect(forms[0].contains("0 0 0 RG\n2 w\nBT\n") && forms[0].contains("\n1 Tr\n")
                    && forms[1].contains("/Pattern cs\n/P1 scn\n0 692 100 100 re\nf\n")
                    && !forms.joined().contains("/Pattern CS"), "\(attributes): \(forms)")
            #expect(!content.contains(" RG\n") && count(content, "BT\n") == 1
                    && content.contains("3 Tr\n") == invisible && content.contains("/GS1 gs\n") == faded
                    && pdf.contains("/S /Alpha"), "\(attributes): \(content)")
            let mask = try #require(content.range(of: "/SM"))
            let text = try #require(content.range(of: "BT\n"))
            #expect((mask.lowerBound < text.lowerBound) == attributes.contains("paint-order"),
                    "\(attributes): \(content)")
        }
        // PDF/A-1 has no soft masks: the mean color of the stops; and so is a gradient of one color
        let text = ##"<text x="10" y="50" font-size="20" fill="none" stroke="url(#g)">Text</text>"##
        var (content, pdf) = try maskPDF(gradient + text, Compliance.PDF_A_1A)
        #expect(content.contains("0.5 0 0.5 RG\n") && !pdf.contains("/SMask"), "\(content)")
        (content, pdf) = try maskPDF(
                ##"<linearGradient id="g"><stop stop-color="#0f0"/></linearGradient>"## + text)
        #expect(content.contains("0 1 0 RG\n") && forms(pdf).isEmpty, "\(content)")
    }

    @Test func aFadingGradientOnTheStrokeOfATextHasAMaskOfItsOwn() throws {
        let (_, pdf) = try maskPDF("<linearGradient id=\"g\">" + SVGMaskTests.fade + "</linearGradient>"
                + ##"<text x="10" y="50" font-size="20" fill="none" stroke="url(#g)">Text</text>"##)
        #expect(forms(pdf).count == 4 && count(pdf, "/S /Alpha") == 1 && count(pdf, "/S /Luminosity") == 1,
                "\(forms(pdf))")
    }

    @Test func aPageThatWasReadGetsTheFormsAndWhatTheyDrawWith() throws {
        let svg = "<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + SVGMaskTests.fade
                + "</linearGradient><mask id=\"m\"><text x=\"5\" y=\"50\" font-size=\"30\" fill=\"url(#g)\">Mask</text>"
                + "</mask><g mask=\"url(#m)\"><rect width=\"100\" height=\"100\" fill=\"url(#g)\"/>"
                + "<path d=\"M10 10 L90 40\" stroke=\"url(#g)\"/></g></svg>"
        for merge in [false, true] {
            var objects = try TestSupport.read(TestSupport.pdfWithObjects([
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /XObject << /Fm7 5 0 R >> >> >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
                "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Length 0 >>\nstream\n\nendstream"]))
            let memory = MemoryPDF()
            let svgImage = try image(svg)
            for (i, pageObj) in memory.pdf.getPageObjects(from: objects).enumerated() {
                let page = Page(memory.pdf, pageObj)
                if i == 0 {
                    let font = try Font(&objects, TestSupport.open("tests/fonts/IBMPlexSans-Regular.ttf"))
                    page.addResource(font, &objects)
                    svgImage.setFont(font)
                } else {
                    svgImage.setFont(try page.addResource(CoreFont.HELVETICA, &objects))
                }
                _ = svgImage.drawOn(page)
                _ = svgImage.drawOn(page)
                page.complete(&objects)
            }
            if merge {
                try memory.pdf.merge(objects)
            } else {
                try memory.pdf.addObjects(objects)
            }
            try memory.pdf.complete()
            objects = try TestSupport.read(memory.bytes)
            // Every reference of a form is to an object that is there, and every
            // name its content uses is in its resources
            var forms = 0
            for obj in objects where obj.dict.contains("/Form") {
                forms += 1
                for (i, token) in obj.dict.enumerated() where token == "R" {
                    let n = Int(obj.dict[i - 2]) ?? 0
                    #expect(n >= 1 && n <= objects.count && !objects[n - 1].dict.isEmpty,
                            "merge \(merge): \(n) is not an object")
                }
                let content = TestSupport.latin1(obj.getData())
                for name in content.split(whereSeparator: { $0 == " " || $0 == "\n" }).map(String.init)
                        where name.hasPrefix("/") && name != "/Pattern" {
                    #expect(obj.dict.contains(name), "merge \(merge): no \(name) in \(obj.dict)")
                }
            }
            #expect(forms >= 10, "merge \(merge): \(forms) forms")
        }
    }

    @Test func masksWithinMasksAreLimited() {
        // Each mask draws the next one ten times
        var svg = "<svg width=\"10\" height=\"10\">"
        for i in 0..<12 {
            svg += "<mask id=\"m\(i)\">" + String(repeating:
                    "<rect width=\"9\" height=\"9\" fill=\"white\" mask=\"url(#m\(i + 1))\"/>", count: 10) + "</mask>"
        }
        #expect(throws: PDFjetError.self) {
            _ = try image(svg + "<rect width=\"9\" height=\"9\" mask=\"url(#m0)\"/></svg>")
        }
    }

    @Test func theMiterLimitOfAMaskedStrokeIsWritten() throws {
        let svg = SVGMaskTests.square
                + "<path d=\"M10 10 L40 10 L10 20\" fill=\"none\" stroke=\"red\" mask=\"url(#m)\"/>"
        var (content, pdf) = try maskPDF(svg, Compliance.PDF_A_1B)
        #expect(content.contains("q\n4 M\n"), "PDF/A-1: \(content)")
        (content, pdf) = try maskPDF(svg)
        let forms = self.forms(pdf)
        #expect(!content.contains(" M\n") && forms.count == 2 && forms[1].contains("4 M\n"), "\(content)")
    }

    @Test func theTextsOfAnImageShareTheBudgetOfItsGradients() throws {
        // About 430 copies a text, 60 texts: 26,000 with no budget
        var svg = "<svg width=\"500\" height=\"100\"><linearGradient id=\"g\" gradientUnits=\"userSpaceOnUse\" x2=\"1\""
                + " spreadMethod=\"reflect\">" + SVGMaskTests.stops + "</linearGradient>"
        for i in 0..<60 {
            svg += "<text x=\"\(400 + i)\" y=\"50\" fill=\"url(#g)\">a</text>"
        }
        let memory = MemoryPDF()
        memory.pdf.setCompression(false)
        _ = try image(svg + "</svg>").drawOn(Page(memory.pdf, Letter.PORTRAIT))
        try memory.pdf.complete()
        let pieces = count(TestSupport.latin1(memory.bytes), "/FunctionType 2 ")
        #expect(pieces >= 5000 && pieces <= 12000, "\(pieces) pieces")
    }

    // Swift counts references: neither the forms nor the closures that paint
    // them hold on to the document.
    @Test func aDocumentWithMasksIsFreed() throws {
        weak var freed: PDF?
        do {
            let pdf = PDF(OutputStream(toMemory: ()))
            freed = pdf
            let svgImage = try image("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">" + SVGMaskTests.fade
                    + "</linearGradient>" + SVGMaskTests.square + "<g mask=\"url(#m)\"><text y=\"50\" fill=\"url(#g)\">"
                    + "Text</text><path d=\"M10 10 L90 40\" stroke=\"url(#g)\"/></g></svg>")
            _ = svgImage.drawOn(Page(pdf, Letter.PORTRAIT))
            #expect(pdf.formNumbers.count == 6)
            try pdf.complete()
        }
        #expect(freed == nil, "the document is not freed")
    }
}
