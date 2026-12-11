/**
 * SVGGradientTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

@Suite struct SVGGradientTests {
    private static let stops = "<stop offset=\"0\" stop-color=\"#ff0000\"/><stop offset=\"1\" stop-color=\"#0000ff\"/>"
    private static let fade = "<stop offset=\"0\" stop-color=\"#ff0000\"/>"
            + "<stop offset=\"1\" stop-color=\"#0000ff\" stop-opacity=\"0\"/>"

    private func image(_ svg: String) throws -> SVGImage {
        return try SVGImage(stream: InputStream(data: Data(svg.utf8)))
    }

    // Draws the SVG at 0, 0 on a Letter page and returns the page's content
    // and the PDF, uncompressed.
    private func gradientPDF(_ svg: String, _ compliance: Compliance) throws -> (String, String) {
        let memory = MemoryPDF(compliance)
        memory.pdf.setCompression(false)
        memory.pdf.setTitle("Gradients")
        let page = Page(memory.pdf, Letter.PORTRAIT)
        let svgImage = try image(svg)
        _ = svgImage.setAltDescription("A gradient")
        _ = svgImage.setLocation(0, 0)
        _ = svgImage.drawOn(page)
        let content = TestSupport.content(page)
        try memory.pdf.complete()
        return (content, TestSupport.latin1(memory.bytes))
    }

    private func count(_ text: String, _ of: String) -> Int {
        return text.components(separatedBy: of).count - 1
    }

    @Test func aLinearGradientIsAnAxialShadingInTheBoundingBox() throws {
        let (content, pdf) = try gradientPDF("<svg width=\"200\" height=\"100\"><linearGradient id=\"g\">"
                + SVGGradientTests.stops
                + "</linearGradient><rect x=\"20\" y=\"10\" width=\"100\" height=\"50\" fill=\"url(#g)\"/></svg>",
                Compliance.PDF_1_7)
        #expect(content.contains("W\nn\n100 0 0 -50 20 782 cm\n/Sh1 sh\nQ\n"), "\(content)")
        let want = "/Shading <<\n/Sh1 << /ShadingType 2 /ColorSpace /DeviceRGB /Coords [ 0 0 1 0 ] /Domain [ 0 1 ] "
                + "/Function << /FunctionType 3 /Domain [ 0 1 ] /Functions [ << /FunctionType 2 /Domain [ 0 1 ] "
                + "/C0 [ 1 0 0 ] /C1 [ 0 0 1 ] /N 1 >> ] /Bounds [ ] /Encode [ 0 1 ] >> /Extend [ true true ] >>\n>>"
        #expect(pdf.contains(want), "no shading \(want)")
    }

    @Test func aRadialGradientIsARadialShadingFromItsFocalPoint() throws {
        let (_, pdf) = try gradientPDF("<svg width=\"200\" height=\"200\"><radialGradient id=\"g\" fx=\"0.25\">"
                + SVGGradientTests.stops
                + "</radialGradient><circle cx=\"100\" cy=\"100\" r=\"80\" fill=\"url(#g)\"/></svg>",
                Compliance.PDF_1_7)
        #expect(pdf.contains("/ShadingType 3 /ColorSpace /DeviceRGB /Coords [ 0.25 0.5 0 0.5 0.5 0.5 ]"),
                "no radial shading")
    }

    @Test func stopsOfOneOffsetMakeAHardEdgeAndOffsetsDoNotGoBack() throws {
        let (_, pdf) = try gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                + "<stop offset=\"20%\" stop-color=\"#ff0000\"/><stop offset=\"0.5\" stop-color=\"#00ff00\"/>"
                + "<stop offset=\"0.3\" stop-color=\"#0000ff\"/><stop offset=\"1\" stop-color=\"#000000\"/>"
                + "</linearGradient><rect width=\"100\" height=\"100\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7)
        // Red to 0.2, red to green, then blue from 0.5 (its 0.3 is the 0.5 before
        // it) to black: four stops, a fifth at 0, and the empty piece left out
        let want = "/Bounds [ 0.2 0.5 ] /Encode [ 0 1 0 1 0 1 ]"
        #expect(pdf.contains(want) && pdf.contains("/C0 [ 0 0 1 ] /C1 [ 0 0 0 ]"), "no \(want)")
    }

    @Test func userSpaceUnitsAndTheGradientTransformArePlaced() throws {
        let (content, pdf) = try gradientPDF("<svg width=\"200\" height=\"200\"><linearGradient id=\"g\""
                + " gradientUnits=\"userSpaceOnUse\" x1=\"50\" x2=\"150\" gradientTransform=\"translate(0 10)\">"
                + SVGGradientTests.stops + "</linearGradient><g transform=\"scale(2)\">"
                + "<rect width=\"50\" height=\"50\" fill=\"url(#g)\"/></g></svg>", Compliance.PDF_1_7)
        #expect(content.contains("2 0 0 -2 0 772 cm\n") && pdf.contains("/Coords [ 50 0 150 0 ]"), "\(content)")
    }

    @Test func aReflectedGradientRunsBackAndForthOverTheShape() throws {
        let (_, pdf) = try gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\" x1=\"0\" x2=\"0.5\""
                + " spreadMethod=\"reflect\">" + SVGGradientTests.stops
                + "</linearGradient><rect width=\"100\" height=\"100\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7)
        // Two copies over the shape, the second backwards: blue to red
        #expect(pdf.contains("/Coords [ 0 0 1 0 ] /Domain [ 0 2 ]")
                && pdf.contains("/C0 [ 1 0 0 ] /C1 [ 0 0 1 ] /N 1 >> << /FunctionType 2 /Domain [ 0 1 ] "
                        + "/C0 [ 0 0 1 ] /C1 [ 1 0 0 ]") && pdf.contains("/Bounds [ 1 ]"), "no reflected shading")
    }

    @Test func aGradientThatWouldRepeatTooOftenIsPadded() throws {
        let (_, pdf) = try gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\" x2=\"0.0001\""
                + " spreadMethod=\"repeat\">" + SVGGradientTests.stops
                + "</linearGradient><rect width=\"100\" height=\"100\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7)
        #expect(pdf.contains("/Domain [ 0 1 ] /Function"), "not padded")
    }

    @Test func aGradientOfOneColorIsAFillOfThatColor() throws {
        let (content, _) = try gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                + "<stop offset=\"0\" stop-color=\"#00ff00\"/><stop offset=\"1\" stop-color=\"lime\"/>"
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7)
        #expect(!content.contains(" sh\n") && content.hasPrefix("0 1 0 rg\n"), "\(content)")
    }

    @Test func stopsOfOneOpacityDrawTheFillAtIt() throws {
        let (content, pdf) = try gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                + "<stop offset=\"0\" stop-color=\"red\" stop-opacity=\"0.5\"/>"
                + "<stop offset=\"1\" stop-color=\"rgba(0,0,255,0.5)\"/>"
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7)
        #expect(content.contains(" gs\n") && pdf.contains("/ca 0.5"), "\(content)")
    }

    @Test func oneShadingIsWrittenForTheShapesItFillsAlike() throws {
        let (content, pdf) = try gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                + SVGGradientTests.stops + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/>"
                + "<rect x=\"50\" width=\"30\" height=\"20\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7)
        #expect(count(content, "/Sh1 sh\n") == 2 && count(pdf, "/ShadingType") == 1, "\(content)")
    }

    @Test func theShadingIsTheSameInPDFA1() throws {
        let (_, pdf) = try gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                + SVGGradientTests.stops
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>", Compliance.PDF_A_1B)
        #expect(pdf.contains("/ShadingType 2"), "no shading")
    }

    @Test func aPageThatWasReadGetsTheShadingInItsOwnResources() throws {
        var objects = try TestSupport.read(TestSupport.pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"]))
        let memory = MemoryPDF()
        let page = Page(memory.pdf, memory.pdf.getPageObjects(from: objects)[0])
        let svgImage = try image("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                + SVGGradientTests.stops
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>")
        _ = svgImage.setLocation(0, 0)
        _ = svgImage.drawOn(page)
        page.complete(&objects)
        let dict = memory.pdf.getPageObjects(from: objects)[0].dict.joined(separator: " ")
        #expect(dict.contains("/Shading << /Sh1 << /ShadingType 2"), "page \(dict)")
    }

    @Test func theBoundingBoxOfACurveIsItsReachNotItsControlPoints() throws {
        let curve = PathOp("C")
        curve.setCubicPoints(0, 100, 100, 100, 100, 0)
        let box = SVGGradient.bounds([PathOp("M", 0, 0), curve])
        #expect(box != nil)
        if let (x0, y0, x1, y1) = box {
            #expect(x0 == 0 && y0 == 0 && x1 == 100 && y1 == 75, "box \(x0) \(y0) \(x1) \(y1)")
        }
    }

    @Test func stopsOfDifferentOpacitiesFadeTheFillThroughASoftMask() throws {
        let (content, pdf) = try gradientPDF("<svg width=\"200\" height=\"100\"><linearGradient id=\"g\">"
                + SVGGradientTests.fade
                + "</linearGradient><rect x=\"20\" y=\"10\" width=\"100\" height=\"50\" fill=\"url(#g)\"/></svg>",
                Compliance.PDF_1_7)
        #expect(content.hasPrefix("q\n/SM") && content.contains(" gs\n20 782 m\n")
                && content.contains("W\nn\n100 0 0 -50 20 782 cm\n/Sh1 sh\nQ\n") && !pdf.contains("/ca"),
                "\(content)")
        for want in [
            "/BBox [20 732 120 782]\n/Group << /S /Transparency /CS /DeviceGray >>\n"
                    + "/Resources << /Shading << /Sh1 << /ShadingType 2 /ColorSpace /DeviceGray /Coords [ 0 0 1 0 ] ",
            "/C0 [ 1 ] /C1 [ 0 ] /N 1 >> ] /Bounds [ ] /Encode [ 0 1 ] >> /Extend [ true true ] >> >> >>\n"
                    + "/Length 30\n>>\nstream\n100 0 0 -50 20 782 cm\n/Sh1 sh\n\nendstream\n",
            "<< /Type /ExtGState /SMask << /Type /Mask /S /Luminosity /G ",
            "/C0 [ 1 0 0 ] /C1 [ 0 0 1 ] /N 1",
        ] {
            #expect(pdf.contains(want), "no \(want)")
        }
    }

    @Test func oneColorOfDifferentOpacitiesIsAFade() throws {
        let (content, pdf) = try gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                + "<stop offset=\"0\" stop-color=\"#fff\" stop-opacity=\"0.8\"/>"
                + "<stop offset=\"0.6\" stop-color=\"#fff\" stop-opacity=\"0\"/>"
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7)
        #expect(content.contains("/Sh1 sh\n") && pdf.contains("/C0 [ 0.8 ] /C1 [ 0 ]"), "\(content)")
    }

    @Test func oneSoftMaskIsWrittenForTheShapesItFadesAlike() throws {
        let (content, pdf) = try gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                + SVGGradientTests.fade + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/>"
                + "<rect width=\"10\" height=\"10\" fill=\"url(#g)\"/>"
                + "<rect x=\"50\" width=\"30\" height=\"20\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7)
        #expect(count(content, "/SM") == 3 && count(pdf, "/Subtype /Form") == 2 && count(pdf, "/SMask") == 2,
                "\(content)")
    }

    @Test func aFadeIsOpaqueInPDFA1() throws {
        let (content, pdf) = try gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                + SVGGradientTests.fade
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>", Compliance.PDF_A_1B)
        #expect(!content.contains(" gs\n") && !pdf.contains("/SMask") && pdf.contains("/ShadingType 2"),
                "\(content)")
    }

    @Test func aPageThatWasReadGetsTheSoftMaskInItsOwnResources() throws {
        var objects = try TestSupport.read(TestSupport.pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"]))
        let memory = MemoryPDF()
        let page = Page(memory.pdf, memory.pdf.getPageObjects(from: objects)[0])
        let svgImage = try image("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                + SVGGradientTests.fade
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>")
        _ = svgImage.setLocation(0, 0)
        _ = svgImage.drawOn(page)
        page.complete(&objects)
        let dict = memory.pdf.getPageObjects(from: objects)[0].dict.joined(separator: " ")
        #expect(dict.contains("/ExtGState << /SM") && dict.contains("/Shading << /Sh1 << /ShadingType 2"),
                "page \(dict)")
    }

    // Draws two shapes of a fade on the page of the PDF with the entries, and
    // adds the objects to a new PDF, merged or as they are: returns the PDF
    // written and the content drawn.
    private func fadeOnAReadPage(_ entries: String, _ merge: Bool) throws -> ([UInt8], String) {
        var objects = try TestSupport.read(MergeTests().onePagePDF(entries))
        let memory = MemoryPDF()
        let page = Page(memory.pdf, memory.pdf.getPageObjects(from: objects)[0])
        let svgImage = try image("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                + SVGGradientTests.fade + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/>"
                + "<rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>")
        _ = svgImage.setLocation(0, 0)
        _ = svgImage.drawOn(page)
        let content = TestSupport.content(page)
        page.complete(&objects)
        if merge {
            try memory.pdf.merge(objects)
        } else {
            try memory.pdf.addObjects(objects)
        }
        try memory.pdf.complete()
        return (memory.bytes, content)
    }

    // Returns how many of the objects have a soft mask.
    private func masks(_ objects: [PDFobj]) -> Int {
        return objects.filter { $0.dict.contains("/SMask") }.count
    }

    @Test func aFadeOnAPageThatWasReadIsWrittenAfterTheObjectsOfThePDF() throws {
        // The mask was written when it was drawn, so the objects of the PDF
        // that was read, which keep their numbers, could no longer be added:
        // "object 1 is already taken".
        for merge in [false, true] {
            let (buf, content) = try fadeOnAReadPage("/Resources << >>", merge)
            #expect(count(content, "/SM1 gs\n") == 2, "merge \(merge): \(content)")
            let state = try MergeTests().resource(buf, "/ExtGState", "/SM1")
            guard let i = state.firstIndex(of: "/G"), state.contains("/Luminosity") else {
                Issue.record("merge \(merge): /SM1 is \(state)")
                continue
            }
            let objects = try TestSupport.read(buf)
            let group = objects[Int(state[i + 1])! - 1]
            let dict = group.dict.joined(separator: " ")
            #expect(dict.contains("/Subtype /Form") && dict.contains("/S /Transparency"),
                    "merge \(merge): the group is \(dict)")
            #expect(TestSupport.latin1(group.getData()) == "10 0 0 -10 0 792 cm\n/Sh1 sh\n")
            #expect(masks(objects) == 1, "merge \(merge)")
        }
    }

    @Test func aFadeOnPagesThatWereReadIsAddedOnceForTheirObjects() throws {
        let read = TestSupport.pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"])
        let memory = MemoryPDF()
        // The second objects, read again, get objects of their own.
        for _ in 0..<2 {
            var objects = try TestSupport.read(read)
            for pageObj in memory.pdf.getPageObjects(from: objects) {
                let page = Page(memory.pdf, pageObj)
                _ = try image("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
                        + SVGGradientTests.fade
                        + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>")
                        .drawOn(page)
                page.complete(&objects)
            }
            let pages = memory.pdf.getPageObjects(from: objects)
            let i = pages[0].dict.firstIndex(of: "/SM1")
            let j = pages[1].dict.firstIndex(of: "/SM1")
            #expect(masks(objects) == 1 && i != nil && j != nil && pages[0].dict[i! + 1] == pages[1].dict[j! + 1],
                    "\(masks(objects)) masks, pages \(pages[0].dict) and \(pages[1].dict)")
        }
    }

    @Test func theShadingAndMaskOfAReadPageAreNotThoseItHas() throws {
        // A page that had /Sh1 and /SM1, as one that PDFjet drew a fade on, had
        // the new names taken: the fade drew the page's own shading.
        for merge in [false, true] {
            let (buf, content) = try fadeOnAReadPage("/Resources << /Shading << /Sh1 << /ShadingType 2 /ColorSpace "
                    + "/DeviceRGB /Coords [ 0 0 1 0 ] /Function << /FunctionType 2 /Domain [ 0 1 ] /C0 [ 0 0 0 ] "
                    + "/C1 [ 1 1 1 ] /N 1 >> >> >> /ExtGState << /SM2 << /ca 0.5 >> >> >>", merge)
            #expect(content.contains("/SM3 gs\n") && content.contains("/Sh3 sh\n"), "merge \(merge): \(content)")
            #expect(try MergeTests().resource(buf, "/Shading", "/Sh1").contains("/Function"), "merge \(merge)")
            #expect(try MergeTests().resource(buf, "/Shading", "/Sh3").contains("/Extend"), "merge \(merge)")
            #expect(try MergeTests().resource(buf, "/ExtGState", "/SM2").contains("/ca"), "merge \(merge)")
            #expect(try MergeTests().resource(buf, "/ExtGState", "/SM3").contains("/SMask"), "merge \(merge)")
        }
    }

    @Test func anImageOfManyCopiesDrawsTheGradientsPastItsBudgetPadded() throws {
        // 7 stops reflected 511 times, 4088 pieces a rect: 8 rects spend 32704
        var svg = "<svg width=\"200\" height=\"100\"><linearGradient id=\"g\" gradientUnits=\"userSpaceOnUse\""
                + " x2=\"0.2\" spreadMethod=\"reflect\">"
        for i in 0..<7 {
            svg += "<stop offset=\"\(i)e-1\" stop-color=\"#\(100000 + i*11111)\"/>"
        }
        svg += "</linearGradient>"
        for i in 0..<10 {
            svg += "<rect y=\"\(i)\" width=\"102.2\" height=\"1\" fill=\"url(#g)\"/>"
        }
        svg += "</svg>"
        let (_, pdf) = try gradientPDF(svg, Compliance.PDF_1_7)
        #expect(count(pdf, "/Domain [ 0 511 ]") == 2 && count(pdf, "/ShadingType 2") == 2,
                "\(count(pdf, "/Domain [ 0 511 ]")) reflected, \(count(pdf, "/ShadingType")) shadings")
    }

    @Test func aFillPastTheBudgetOfTheImageIsTheMeanColorOfItsStops() throws {
        // 256 stops, 257 pieces a fill: 255 fills spend 65535, and the rest are a color
        var svg = "<svg width=\"100\" height=\"100\"><linearGradient id=\"g\">"
        for i in 0..<256 {
            if i%2 == 0 {
                svg += "<stop offset=\"\(i)e-3\" stop-color=\"#ffffff\"/>"
            } else {
                svg += "<stop offset=\"\(i)e-3\" stop-color=\"#000000\"/>"
            }
        }
        svg += "</linearGradient>"
        for _ in 0..<260 {
            svg += "<rect width=\"10\" height=\"10\" fill=\"url(#g)\"/>"
        }
        svg += "</svg>"
        let (content, _) = try gradientPDF(svg, Compliance.PDF_1_7)
        #expect(count(content, "/Sh1 sh\n") == 255 && count(content, " re\n") + count(content, "f\n") != 0,
                "\(count(content, "/Sh1 sh\n")) shadings drawn")
    }

    @Test func aGradientOfPiecesThatAreNotANumberIsPadded() throws {
        // The inverse of the transform reaches -infinity, and the t of the corners is NaN
        let (content, pdf) = try gradientPDF("<svg width=\"100\" height=\"100\"><linearGradient id=\"g\""
                + " gradientUnits=\"userSpaceOnUse\" x2=\"0\" y2=\"1\" gradientTransform=\"matrix(1e-300 0 0 1 1e9 0)\""
                + " spreadMethod=\"reflect\">" + SVGGradientTests.stops
                + "</linearGradient><rect width=\"10\" height=\"10\" fill=\"url(#g)\"/></svg>",
                Compliance.PDF_1_7)
        #expect(content.contains("0 0 0 -1 1000000000 792 cm\n/Sh1 sh\n"), "\(content)")
        #expect(pdf.contains("/Coords [ 0 0 0 1 ] /Domain [ 0 1 ]"), "not padded")
        #expect(pdf.contains("/C0 [ 1 0 0 ] /C1 [ 0 0 1 ]"), "not padded")
    }
}
