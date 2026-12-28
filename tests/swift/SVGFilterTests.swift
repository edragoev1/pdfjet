/**
 * SVGFilterTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

// The filters of the SVG images: their shadows and their blurs.
@Suite struct SVGFilterTests {
    private static let shadow = ##"<filter id="f" x="-1" y="-1" width="3" height="3"><feDropShadow dx="10" dy="20" "##
            + ##"stdDeviation="4" flood-color="#0000ff" flood-opacity="0.5"/></filter>"##

    // A PNG of 2 by 1 pixels.
    private static let pictureData = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGP4"
            + "z8DAwPAfAAcAAf9+CLHQAAAAAElFTkSuQmCC"

    // Returns the image of 300 by 300 with the content.
    private func image(_ svg: String) throws -> SVGImage {
        let svg = "<svg width=\"300\" height=\"300\">" + svg + "</svg>"
        return try SVGImage(stream: InputStream(data: Data(svg.utf8)))
    }

    // Returns what the filters of the SVG image draw, the parts of each after those
    // of the one before.
    private func parts(_ svg: String) throws -> [SVGFilterPart] {
        let svgImage = try image(svg)
        let memory = MemoryPDF()
        svgImage.drawOn(Page(memory.pdf, Letter.PORTRAIT))
        try memory.pdf.complete()
        return svgImage.paths.flatMap { svgImage.filtered?[$0] ?? [] }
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

    // Returns the alpha, 0 to 255, of the picture at the point of the image, and
    // its color there.
    private func at(_ picture: SVGPicture, _ x: Double, _ y: Double) throws -> (alpha: Int, color: [Int]) {
        let m = try #require(SVGGradient.inverse(picture.matrix))
        let data = picture.data.image
        let column = Int(((m[0]*x + m[2]*y + m[4])*Double(data.pixelWidth)).rounded(.down))
        let row = Int(((m[1]*x + m[3]*y + m[5])*Double(data.pixelHeight)).rounded(.down))
        if column < 0 || row < 0 || column >= data.pixelWidth || row >= data.pixelHeight {
            return (0, [0, 0, 0])
        }
        let alpha = try TestSupport.inflate(data.alpha)
        try #require(alpha.count == data.pixelWidth*data.pixelHeight)
        let i = row*data.pixelWidth + column
        if let palette = data.palette {
            return (Int(alpha[i]), palette.map { Int($0) })
        }
        let pixels = try TestSupport.inflate(data.data)
        try #require(pixels.count == 3*alpha.count)
        return (Int(alpha[i]), pixels[(3*i)..<(3*i + 3)].map { Int($0) })
    }

    private func expectAlpha(_ picture: SVGPicture?, _ x: Double, _ y: Double, _ alpha: Int,
            sourceLocation: SourceLocation = #_sourceLocation) throws {
        let picture = try #require(picture, sourceLocation: sourceLocation)
        let found = try at(picture, x, y).alpha
        #expect(abs(found - alpha) <= 5, "\(found), not \(alpha)", sourceLocation: sourceLocation)
    }

    @Test func aShadowIsAPictureUnderTheElement() throws {
        let svg = SVGFilterTests.shadow
                + ##"<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>"##
        let parts = try self.parts(svg)
        try #require(parts.count == 2 && parts[1].graphic)
        let picture = try #require(parts[0].picture)
        // The rectangle moved by 10, 20: half of it at its edge, a quarter at a corner
        try expectAlpha(picture, 90, 90, 127)
        try expectAlpha(picture, 60, 90, 64)
        try expectAlpha(picture, 60, 70, 32)
        try expectAlpha(picture, 56, 90, 20)    // A deviation out
        try expectAlpha(picture, 46, 90, 0)
        let color = try at(picture, 90, 90).color
        #expect(color == [0, 0, 255])
        let (content, pdf) = try draw(svg)
        let drawn = try #require(content.range(of: " Do\n"))
        let element = try #require(content.range(of: "1 0 0 rg\n50 742 m\n"))
        #expect(drawn.lowerBound < element.lowerBound && count(pdf, "/Subtype /Image") == 2, "\(content)")
    }

    @Test func aShadowWithNoBlurIsNoPicture() throws {
        let (content, pdf) = try draw(##"<filter id="f"><feDropShadow dx="1" dy="2" stdDeviation="0" "##
                + ##"flood-color="blue" flood-opacity=".5"/></filter>"##
                + ##"<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>"##)
        #expect(!pdf.contains("/Subtype /Image") && content.contains("1 0 0 1 1 -2 cm\n")
                && content.contains("0 0 1 rg\n") && pdf.contains("/S /Alpha"), "\(content)")
    }

    @Test func aBlurIsInTheColorsOfTheElement() throws {
        func blur(_ space: String) -> String {
            return ##"<filter id="f" x="-1" y="-1" width="3" height="3""## + space
                    + ##"><feGaussianBlur stdDeviation="4"/></filter>"##
        }
        var parts = try self.parts(blur("") + ##"<rect x="50" y="50" width="60" height="40" fill="#c80" "##
                + ##"opacity="0.4" filter="url(#f)"/>"##)
        try #require(parts.count == 1 && parts[0].picture?.data.image.palette != nil)
        try expectAlpha(parts[0].picture, 80, 70, 255)      // The opacity is that of the group
        // Of two colors they mix in linear RGB, where half and half is lighter
        for (space, mixed) in [("", [188, 188, 0]), (##" color-interpolation-filters="sRGB""##, [128, 128, 0])] {
            parts = try self.parts(blur(space) + ##"<g filter="url(#f)"><rect x="50" y="50" width="30" height="60" "##
                    + ##"fill="red"/><rect x="80" y="50" width="30" height="60" fill="lime"/></g>"##)
            try #require(parts.count == 1)
            let picture = try #require(parts[0].picture)
            let left = try at(picture, 80, 80).color
            let right = try at(picture, 79.7, 80).color
            for k in 0..<3 {
                #expect(abs((left[k] + right[k])/2 - mixed[k]) <= 8, "\(left) and \(right), not \(mixed)")
            }
        }
    }

    @Test func theStepsOfAnExportedShadowAreOne() throws {
        let filter = ##"<filter id="f" x="0" y="0" width="300" height="300" filterUnits="userSpaceOnUse">"##
                + ##"<feFlood flood-opacity="0" result="bg"/><feColorMatrix in="SourceAlpha" "##
                + ##"values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 127 0" result="hard"/><feOffset dy="20"/>"##
                + ##"<feGaussianBlur stdDeviation="4"/><feComposite in2="hard" operator="out"/>"##
                + ##"<feColorMatrix values="0 0 0 0 1 0 0 0 0 0 0 0 0 0 0 0 0 0 0.5 0"/>"##
                + ##"<feBlend in2="bg" result="shadow"/><feBlend in="SourceGraphic" in2="shadow"/></filter>"##
        var parts = try self.parts(filter
                + ##"<rect x="50" y="50" width="60" height="40" fill="white" filter="url(#f)"/>"##)
        try #require(parts.count == 2 && parts[0].cut == nil && parts[1].graphic)
        let picture = try #require(parts[0].picture)
        try expectAlpha(picture, 80, 95, 125)
        let color = try at(picture, 80, 95).color
        #expect(color == [255, 0, 0])
        // Under an element that is see-through the shadow is cut out by its shape
        parts = try self.parts(filter
                + ##"<rect x="50" y="50" width="60" height="40" fill-opacity=".5" filter="url(#f)"/>"##)
        try #require(parts.count == 2)
        try expectAlpha(parts[0].picture, 80, 80, 0)
    }

    @Test func aShadowDoesNotShowThroughAnElementFadedWithIt() throws {
        let parts = try self.parts(##"<filter id="f"><feDropShadow dx="0" dy="9" stdDeviation="2"/>"##
                + ##"<feComponentTransfer><feFuncA type="linear" slope="0.5"/></feComponentTransfer></filter>"##
                + ##"<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>"##)
        try #require(parts.count == 2 && parts[0].cut == .outside && parts[1].alpha == 0.5)
        try expectAlpha(parts[0].picture, 80, 93, 125)
    }

    @Test func anInnerShadowIsCutByTheElement() throws {
        let svg = ##"<filter id="f"><feOffset in="SourceAlpha" dx="8"/><feGaussianBlur stdDeviation="3"/>"##
                + ##"<feComposite in2="SourceAlpha" operator="arithmetic" k2="-1" k3="1"/>"##
                + ##"<feColorMatrix values="0 0 0 0 0 0 0 0 0 1 0 0 0 0 0 0 0 0 1 0"/>"##
                + ##"<feBlend in2="SourceGraphic"/></filter>"##
                + ##"<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>"##
        let parts = try self.parts(svg)
        try #require(parts.count == 2 && parts[0].graphic && parts[1].cut == .inside)
        try expectAlpha(parts[1].picture, 51, 70, 250)
        try expectAlpha(parts[1].picture, 80, 70, 0)
        let (_, pdf) = try draw(svg)
        #expect(count(pdf, "/S /Alpha") == 1)
    }

    @Test func theFunctionsOfAFilterProperty() throws {
        let rect = ##"<rect x="50" y="50" width="60" height="40" color="lime" style="filter:"##
        var parts = try self.parts(rect + ##"drop-shadow(rgba(0, 0, 255, 0.5) 10px 20px 4px)"/>"##)
        try #require(parts.count == 2)
        try expectAlpha(parts[0].picture, 60, 90, 64)
        parts = try self.parts(rect + ##"grayscale(1) blur(4px) opacity(50%)"/>"##)
        try #require(parts.count == 1)
        try expectAlpha(parts[0].picture, 50, 70, 64)
        parts = try self.parts(rect + ##"drop-shadow(1px 2px)"/>"##)
        try #require(parts.count == 2)
        #expect(parts[0].picture == nil && parts[0].color == 0x00FF00 && parts[0].dx == 1.0 && parts[0].dy == 2.0)
    }

    @Test func aFilterThatIsNotDrawnLeavesTheElementAsItIs() throws {
        let rect = ##"<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>"##
        let plain = try draw(rect).0
        for filter in [
            "", ##"<filter id="f"/>"##, ##"<filter id="f"><feTurbulence/></filter>"##,
            ##"<filter id="f"><feTurbulence/><feDisplacementMap in="SourceGraphic" in2="t"/></filter>"##,
            ##"<filter id="f"><feColorMatrix type="luminanceToAlpha" values="0"/></filter>"##,
            ##"<filter id="f"><feOffset/><feGaussianBlur stdDeviation="0"/></filter>"##,
            ##"<filter id="f" width="0"><feGaussianBlur stdDeviation="3"/></filter>"##,
            ##"<filter id="f">"## + String(repeating: ##"<feGaussianBlur stdDeviation="3"/>"##, count: 65)
                    + "</filter>",
        ] {
            // An image with a filter is cut off at its edge
            let content = try draw(filter + rect).0.replacingOccurrences(
                    of: "q\n0 792 m\n300 792 l\n300 492 l\n0 492 l\nh\nW\nn\n", with: "")
            #expect(content.contains("1 0 0 rg\n50 742 m\n110 742 l\n110 702 l\n50 702 l\nf\n")
                    && !content.contains(" Do\n") && content.count <= plain.count + 100,
                    "\(filter.prefix(80)): \(content)")
        }
    }

    @Test func aFilterOfATextAndUnderAClipPath() throws {
        var parts = try self.parts(SVGFilterTests.shadow
                + ##"<text x="50" y="90" font-size="80" filter="url(#f)">l</text>"##)
        try #require(parts.count == 2)
        let picture = try #require(parts[0].picture)
        var most = 0
        for x in 60..<90 {
            most = max(most, try at(picture, Double(x), 80).alpha)
        }
        #expect(most >= 60 && most <= 120, "\(most)")
        // The clip path of the element clips its shadow, but not what is blurred
        let svg = SVGFilterTests.shadow
                + ##"<clipPath id="c"><rect x="50" y="50" width="70" height="70"/></clipPath>"##
                + ##"<rect x="50" y="50" width="90" height="40" clip-path="url(#c)" filter="url(#f)"/>"##
        let content = try draw(svg).0
        #expect(count(content, "120 672 l\n") == 2, "\(content)")
        parts = try self.parts(svg)
        try expectAlpha(parts[0].picture, 135, 90, 127)
    }

    @Test func aFilterOfAStrokeAGradientAndAPicture() throws {
        let filter = ##"<filter id="f" x="-1" y="-1" width="3" height="3">"##
                + ##"<feDropShadow dx="0" dy="0" stdDeviation="2"/></filter>"##
        var parts = try self.parts(filter + ##"<path d="M40 60 H140" stroke="red" stroke-width="20" "##
                + ##"stroke-dasharray="40 20" filter="url(#f)"/>"##)
        #expect(parts.count == 1)   // A box of no height, so the filter is not drawn
        parts = try self.parts(filter + ##"<path d="M40 60 H140 V100" stroke="red" fill="none" "##
                + ##"stroke-width="20" stroke-dasharray="40 20" filter="url(#f)"/>"##)
        try expectAlpha(parts[0].picture, 60, 60, 255)
        try expectAlpha(parts[0].picture, 90, 60, 0)
        try expectAlpha(parts[0].picture, 80, 60, 124)      // The end of a dash
        parts = try self.parts(filter + ##"<linearGradient id="g"><stop/><stop offset="1" stop-opacity="0"/>"##
                + ##"</linearGradient><rect x="50" y="50" width="100" height="40" fill="url(#g)" filter="url(#f)"/>"##)
        try expectAlpha(parts[0].picture, 75, 70, 191)
        try expectAlpha(parts[0].picture, 125, 70, 64)
        parts = try self.parts(filter + ##"<image x="50" y="50" width="100" height="100" href="data:;base64,"##
                + SVGFilterTests.pictureData + ##"" filter="url(#f)"/>"##)
        try #require(parts.count == 2)
        try expectAlpha(parts[0].picture, 100, 100, 255)
    }

    @Test func aFilterIsScaledWithTheImageAndDrawnOnce() throws {
        let svgImage = try image(SVGFilterTests.shadow
                + ##"<rect x="50" y="50" width="60" height="40" filter="url(#f)"/>"##
                + ##"<rect x="150" y="50" width="60" height="40" filter="url(#f)"/>"##)
        svgImage.scaleBy(0.5)
        let memory = MemoryPDF()
        for _ in 0..<3 {
            svgImage.drawOn(Page(memory.pdf, Letter.PORTRAIT))
        }
        try memory.pdf.complete()
        // A picture and its soft mask
        #expect(count(TestSupport.latin1(memory.bytes), "/Subtype /Image") == 2)
        try expectAlpha(svgImage.filtered?[svgImage.paths[0]]?[0].picture, 45, 45, 127)
        try expectAlpha(svgImage.filtered?[svgImage.paths[1]]?[0].picture, 95, 45, 127)
    }

    @Test func aFilterIsLeftOutInPDFA1() throws {
        let (content, pdf) = try draw(SVGFilterTests.shadow
                + ##"<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>"##, Compliance.PDF_A_1B)
        #expect(!pdf.contains("/SMask") && !content.contains(" Do\n") && content.contains("1 0 0 rg\n"), "\(content)")
    }

    @Test func filtersAreLimited() throws {
        let page = ##"<rect width="300" height="300" filter="url(#f)"/>"##
        let wide = ##"<filter id="f"><feGaussianBlur stdDeviation="1"/>"##
        for (name, svg) in [
            ("many", wide + "</filter>" + String(repeating: page, count: 1000)),
            ("doubled", wide + String(repeating: ##"<feComposite operator="arithmetic" k1=".5" k2=".3" k3=".3"/>"##,
                    count: 60) + ##"<feColorMatrix values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0"/>"##
                    + "</filter>" + page),
            ("merged", wide + String(repeating: "<feMerge><feMergeNode/><feMergeNode/></feMerge>", count: 60)
                    + "</filter>" + page),
            ("far", wide + ##"</filter><path d="M0 0L1e8 1e8" stroke="red" stroke-dasharray="1 1" "##
                    + ##"filter="url(#f)"/>"##),
            ("huge", ##"<filter id="f"><feDropShadow dx="1e30" dy="1e5" stdDeviation="1e30"/></filter>"## + page
                    + ##"<rect x="1e30" width="1e35" height="1e38" stroke="red" stroke-width="1e20" "##
                    + ##"filter="url(#f)"/>"##),
        ] {
            let start = Date()
            _ = try parts(svg)
            #expect(-start.timeIntervalSinceNow < 60.0, "\(name)")   // In a debug build, beside other tests
        }
        let svgImage = try image(wide + ##"</filter><path filter="url(#f)" d="M0 0"##
                + String(repeating: "L300 300L1 0", count: 400000) + ##""/>"##)
        let memory = MemoryPDF()
        svgImage.drawOn(Page(memory.pdf, Letter.PORTRAIT))
        let error = #expect(throws: (any Error).self) {
            try memory.pdf.complete()
        }
        #expect(TestSupport.message(error).contains("too many to draw"))
    }

    @Test func aFilterOnAPageThatWasRead() throws {
        var objects = try TestSupport.read(TestSupport.pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>", "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"]))
        let memory = MemoryPDF()
        let page = Page(memory.pdf, TestSupport.pageObjects(objects)[0])
        try image(SVGFilterTests.shadow + ##"<rect x="50" y="50" width="60" height="40" filter="url(#f)"/>"##)
                .drawOn(page)
        page.complete(&objects)
        try memory.pdf.addObjects(objects)
        try memory.pdf.complete()
        #expect(count(TestSupport.latin1(memory.bytes), "/Subtype /Image") == 2)
    }

    @Test func aShadowTooFarAwayLeavesTheElement() throws {
        let content = try draw(##"<filter id="f" filterUnits="userSpaceOnUse" x="-1e6" y="0" width="2e6" "##
                + ##"height="300"><feDropShadow dx="1e6" dy="0" stdDeviation="0"/></filter><g transform="scale(1e5)">"##
                + ##"<rect width="9e-5" height="9e-5" fill="red" filter="url(#f)"/></g>"##).0
        #expect(content.contains("1 0 0 rg\n0 792 m\n"), "\(content)")
    }

    // The SVG of a rectangle in as many elements with the filter.
    private func nested(_ filter: String, _ levels: Int) -> String {
        return filter + String(repeating: ##"<g filter="url(#f)">"##, count: levels)
                + ##"<rect width="9" height="9"/>"## + String(repeating: "</g>", count: levels)
    }

    private static let hard = ##"<filter id="f" x="-9" y="-9" width="19" height="19">"##
            + ##"<feDropShadow dx="1" dy="1" stdDeviation="0"/></filter>"##

    @Test func filtersInFiltersDrawWhatTheyHoldOnce() throws {
        let (_, pdf) = try draw(nested(SVGFilterTests.hard, 40))
        #expect(count(pdf, "/Subtype /Form") == 40)
        // Nor twice in PDF/A-1
        let twice = ##"<filter id="f"><feMerge><feMergeNode in="SourceGraphic"/>"##
                + ##"<feMergeNode in="SourceGraphic"/></feMerge></filter>"##
        let content = try draw(nested(twice, 40), Compliance.PDF_A_1B).0
        #expect(count(content, "0 792 m\n9 792 l\n") == 1)
    }

    // A filter of hundreds of planes, each made of the one before, in as many
    // elements as an SVG can nest.
    @Test func filtersAreDrawnOnASmallStack() throws {
        let finished = DispatchSemaphore(value: 0)
        nonisolated(unsafe) var failures = [String]()
        let shadows = String(repeating: ##"<feDropShadow dx="1" dy="1" stdDeviation=".5"/>"##, count: 15)
                + ##"<feComposite in2="SourceAlpha" operator="arithmetic" k2="1"/>"##
        let deep = ##"<filter id="f" x="-9" y="-9" width="19" height="19">"## + String(repeating: shadows, count: 3)
                + shadows + ##"<feColorMatrix values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0"/></filter>"##
        let cut = ##"<filter id="f" x="-9" y="-9" width="19" height="19"><feOffset in="SourceAlpha" dx="1"/>"##
                + ##"<feComposite in2="SourceAlpha" operator="arithmetic" k2="-1" k3="1"/>"##
                + ##"<feColorMatrix values="0 0 0 0 0 0 0 0 0 1 0 0 0 0 0 0 0 0 1 0"/>"##
                + ##"<feBlend in2="SourceGraphic"/></filter>"##
        let svgs = [nested(SVGFilterTests.hard, 45), nested(cut, 45), nested(deep, 1),
                nested(deep + ##"<filter id="g"><feOffset/></filter>"##, 45)]
        let thread = Thread {
            for svg in svgs {
                do {
                    _ = try self.parts(svg)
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

    @Test func aFilterOfAGradientThatHasNoInverse() throws {
        for attributes in [
            ##"gradientTransform="matrix(1e160 1e160 1e160 1e160 0 0)""##,
            ##"gradientTransform="matrix(1e-160 0 0 1e-160 0 0)""##,
            ##"gradientTransform="scale(1e-120)" x2="1e200""##, ##"x1="1e300" x2="-1e300""##, ##"x1="5" x2="5""##,
        ] {
            for source in ["", ##" in="SourceAlpha""##] {
                _ = try parts(##"<filter id="f"><feGaussianBlur"## + source + ##" stdDeviation="2"/></filter>"##
                        + ##"<linearGradient id="g" gradientUnits="userSpaceOnUse" "## + attributes
                        + ##"><stop/><stop offset="1" stop-color="red" stop-opacity=".5"/></linearGradient>"##
                        + ##"<rect width="50" height="50" fill="url(#g)" filter="url(#f)"/>"##)
            }
        }
    }

    @Test func aFilterOfAMaskHasTheClipsOfTheMask() throws {
        let svg = ##"<filter id="f" filterUnits="userSpaceOnUse" x="0" y="0" width="300" height="300">"##
                + ##"<feDropShadow dx="0" dy="120" stdDeviation="2"/></filter><clipPath id="c">"##
                + ##"<rect width="300" height="300"/></clipPath><mask id="m" maskUnits="userSpaceOnUse" x="0" "##
                + ##"y="0" width="50" height="100"><rect width="300" height="300" fill="white"/></mask>"##
        for clip in ["", ##" clip-path="url(#c)""##] {
            let parts = try self.parts(svg + ##"<g filter="url(#f)""## + clip
                    + ##"><g mask="url(#m)"><rect width="200" height="80"/></g></g>"##)
            try expectAlpha(parts[0].picture, 25, 160, 255)
            try expectAlpha(parts[0].picture, 90, 160, 0)
        }
    }

    @Test func aFilterOfManyLinesInNoOrder() throws {
        var path = "M0 0"
        var x = 1
        for i in 0..<40000 {
            x = x*7919 % 299993
            path += "L\(x/1000).\(x%1000) \(1 - i%2)"
        }
        let blur = ##"<filter id="f" x="-1" width="3" y="-9" height="19"><feGaussianBlur stdDeviation="2"/></filter>"##
        let rule = String(repeating: "a() ", count: 250000)
        for (name, svg) in [
            ("dashes", blur + ##"<path filter="url(#f)" fill="none" stroke="red" stroke-width="9" "##
                    + ##"stroke-dasharray="1 1" stroke-linejoin="round" stroke-linecap="round" d="M0 0"##
                    + String(repeating: "L300 300L0 299", count: 2000) + ##""/>"##),
            ("functions", "<style>rect{filter:" + rule + "blur(1px)}g{filter:" + rule.prefix(1800)
                    + "blur(1px)}</style>" + String(repeating: "<g/><rect/>", count: 20000)),
            ("sorted", blur + ##"<path filter="url(#f)" d=""## + path + ##""/>"##),
            ("clips", blur + ##"<clipPath id="c"><rect width="300" height="300"/></clipPath><g filter="url(#f)">"##
                    + String(repeating: ##"<g clip-path="url(#c)">"##, count: 40)
                    + String(repeating: ##"<rect width="300" height="300"/>"##, count: 100)
                    + String(repeating: "</g>", count: 41)),
        ] {
            let start = Date()
            let memory = MemoryPDF()
            try image(svg).drawOn(Page(memory.pdf, Letter.PORTRAIT))
            var refused = false
            do {
                try memory.pdf.complete()
            } catch {
                refused = TestSupport.message(error).contains("too many to draw")
            }
            #expect(refused == (name == "clips" || name == "dashes"), "\(name)")
            #expect(-start.timeIntervalSinceNow < 60.0, "\(name)")
        }
    }

    @Test func theBlurredStrokeOfATextIsClosed() throws {
        // The left side of the E, which closes its contour, is as dark as its other upright
        let parts = try self.parts(##"<filter id="f" x="-1" y="-1" width="3" height="3">"##
                + ##"<feGaussianBlur stdDeviation="1"/></filter><text x="50" y="200" font-size="200" "##
                + ##"font-family="IBM Plex Sans" fill="none" stroke="#f00" stroke-width="6" "##
                + ##"filter="url(#f)">BDEH</text>"##)
        try #require(parts.count == 1)
        let picture = try #require(parts[0].picture)
        // Across the middle of the lower half of each letter there are the edges of its contours, in pairs
        let m = try #require(SVGGradient.inverse(picture.matrix))
        let data = picture.data.image
        let alpha = try TestSupport.inflate(data.alpha)
        var edges = 0
        var inside = false
        for i in 80..<1200 {
            let (x, y) = (Double(i)/2.0, 165.0)
            let column = Int(((m[0]*x + m[2]*y + m[4])*Double(data.pixelWidth)).rounded(.down))
            let row = Int(((m[1]*x + m[3]*y + m[5])*Double(data.pixelHeight)).rounded(.down))
            let within = column >= 0 && row >= 0 && column < data.pixelWidth && row < data.pixelHeight
            if (within && alpha[row*data.pixelWidth + column] > 100) != inside {
                inside.toggle()
                edges += 1
            }
        }
        #expect(edges == 2*(4 + 4 + 2 + 4))
    }
}
