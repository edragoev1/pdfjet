/**
 * SVGFeatureTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

/// The parts of SVG 1.1 and SVG 2 beyond the shapes, the gradients, the filters
/// and the texts of the other tests, each as a browser draws it.
@Suite struct SVGFeatureTests {
    private let testRed = "1 0 0 rg\n"
    private let testLime = "0 1 0 rg\n"
    private let testBlue = "0 0 1 rg\n"
    private let stops = ##"<stop stop-color="red"/><stop offset="1" stop-color="blue"/>"##

    private func svg(_ svg: String) throws -> SVGImage {
        return try SVGImage(stream: InputStream(data: Data(svg.utf8)))
    }

    // Returns the image of 100 by 100 with the content.
    private func image(_ content: String, _ attributes: String = "") throws -> SVGImage {
        return try svg(##"<svg width="100" height="100""## + attributes + ">" + content + "</svg>")
    }

    // Draws it at 0, 0 on a Letter page and returns the content of the page.
    private func draw(_ image: SVGImage) -> String {
        let page = TestSupport.newPage()
        image.setLocation(0, 0)
        image.drawOn(page)
        return TestSupport.content(page)
    }

    // The same and the PDF, uncompressed.
    private func pdf(_ image: SVGImage, _ compliance: Compliance) throws -> (String, String) {
        let memory = MemoryPDF(compliance)
        memory.pdf.setCompression(false)
        memory.pdf.setTitle("Features")
        let page = Page(memory.pdf, Letter.PORTRAIT)
        image.setAltDescription("Features")
        image.setLocation(0, 0)
        image.drawOn(page)
        let content = TestSupport.content(page)
        try memory.pdf.complete()
        return (content, TestSupport.latin1(memory.bytes))
    }

    private func forms(_ pdf: String) -> [String] {
        return SVGMaskTests().forms(pdf)
    }

    private func count(_ text: String, _ of: String) -> Int {
        return text.components(separatedBy: of).count - 1
    }

    private func index(_ text: String, _ of: String, _ options: String.CompareOptions = []) -> Int {
        return text.range(of: of, options: options).map { text.utf8.distance(from: text.startIndex, to: $0.lowerBound) }
                ?? -1
    }

    // Fails unless the image of 100 by 100 draws each of the parts.
    private func drawsAll(_ svg: String, _ parts: String..., sourceLocation: SourceLocation = #_sourceLocation) throws {
        let content = draw(try image(svg))
        for part in parts {
            #expect(content.contains(part), "\(svg): no \(part) in \(content)", sourceLocation: sourceLocation)
        }
    }

    // Fails if it draws one of them.
    private func drawsNone(_ svg: String, _ parts: String...,
            sourceLocation: SourceLocation = #_sourceLocation) throws {
        let content = draw(try image(svg))
        for part in parts {
            #expect(!content.contains(part), "\(svg): \(part) in \(content)", sourceLocation: sourceLocation)
        }
    }

    @Test func displayAndUnknownElements() throws {
        let rect = ##"<rect width="9" height="9" fill="red" display="inline"/>"##
        try drawsNone(##"<g display="none">"## + rect + ##"</g>"##, testRed)
        try drawsNone(##"<nothing>"## + rect + ##"</nothing>"##, testRed)
        try drawsNone(##"<g xmlns:x="http://example.org/x"><x:g>"## + rect + ##"</x:g></g>"##, testRed)
        try drawsAll(##"<a>"## + rect + ##"</a>"##, testRed)
    }

    @Test func geometryInCSS() throws {
        try drawsAll(##"<rect width="9" height="9" style="width:20px;x:5px" fill="red"/>"##,
                "5 792 m\n25 792 l\n25 783 l\n")
        try drawsAll(##"<style>path{d:path("M1 2L3 4")}</style><path d="M9 9L8 8" stroke="red"/>"##,
                "1 790 m\n3 788 l\n")
    }

    @Test func colorsThatAreErrors() throws {
        try drawsAll(##"<g fill="lime"><rect width="9" height="9" fill="rgb(0, 50%, 0)"/></g>"##, testLime)
        try drawsAll(##"<g fill="lime"><rect width="9" height="9" fill="nothing"/></g>"##, testLime)
    }

    @Test func aStyleOfAnotherTypeIsNone() throws {
        try drawsNone(##"<style type="text/other">rect{fill:red}</style><rect width="9" height="9"/>"##, testRed)
        try drawsAll(##"<style type="text/css">rect{fill:red}</style><rect width="9" height="9"/>"##, testRed)
    }

    @Test func markersInheritAndHaveTheColorsOfTheirPath() throws {
        try drawsAll(##"<g fill="red"><marker id="m"><rect width="2" height="2"/></marker></g>"##
            + ##"<path d="M10 10H50" stroke="blue" marker-end="url(#m)"/>"##, testRed)
        try drawsAll(##"<marker id="m"><rect width="2" height="2" fill="context-stroke"/></marker>"##
            + ##"<path d="M10 10H50" stroke="blue" marker-end="url(#m)"/>"##, testBlue)
        try drawsAll(##"<defs><rect id="r" width="2" height="2" fill="context-fill"/></defs>"##
                + ##"<use href="#r" fill="lime"/>"##, testLime)
        // The shorthand is a property, and no attribute
        try drawsNone(##"<marker id="m"><rect width="2" height="2" fill="red"/></marker>"##
            + ##"<path d="M10 10H50" stroke="blue" marker="url(#m)"/>"##, testRed)
    }

    @Test func dashesOfAPathLength() throws {
        try drawsAll(##"<path d="M0 10H100" stroke="red" stroke-dasharray="1" pathLength="10"/>"##, "[10 10] 0 d\n")
        try drawsNone(##"<path d="M0 10H100" stroke="red" stroke-dasharray="1" pathLength="0"/>"##, "[1 1] 0 d\n")
    }

    @Test func strokesOfAnUnevenPen() throws {
        try drawsAll(##"<path d="M0 10H10" transform="scale(4 1)" stroke="red" stroke-width="2"/>"##,
                "4 w\n", "2 0 0 0.5 ")
        try drawsAll(##"<path d="M0 10H10" transform="scale(4 1)" stroke="red" stroke-width="2" "##
            + ##"vector-effect="non-scaling-stroke"/>"##, "2 w\n")
    }

    @Test func squareCapsOfADot() throws {
        try drawsAll(##"<path d="M10 10L10 10" stroke="red" stroke-linecap="square"/>"##, "10 782 m\n10.02 782 l\n")
        try drawsAll(##"<path d="M10 10L10 10" stroke="red" stroke-linecap="round"/>"##, "10 782 m\n10 782 l\n")
    }

    @Test func theFlagsOfAnArc() throws {
        try drawsAll(##"<path d="M10 10H20A5 5 0 2 0 30 30H90" stroke="red"/>"##, "10 782 m\n20 782 l\n")
        try drawsNone(##"<path d="M10 10H20A5 5 0 2 0 30 30H90" stroke="red"/>"##, " c\n", "90 762 l\n")
    }

    @Test func aUseOfAMarkerDrawsNothing() throws {
        try drawsNone(##"<marker id="m"><rect width="9" height="9" fill="red"/></marker><use href="#m"/>"##, testRed)
    }

    @Test func viewportsInUnitsOfTheFontSize() throws {
        let rect = ##"<rect width="5" height="5" fill="red"/>"##
        try drawsAll(##"<g font-size="10"><svg x="1em" y="2ex">"## + rect + ##"</svg></g>"##, "10 782 m\n15 782 l\n")
        try drawsAll(##"<defs><g id="r">"## + rect + ##"</g></defs><use href="#r" x="2em" y="1rem"/>"##,
                "32 776 m\n37 776 l\n")
    }

    @Test func theTransformOriginInTheBoxOfAShape() throws {
        let box = "transform-box:fill-box;transform-origin:center"
        try drawsAll(##"<rect x="20" y="20" width="40" height="20" transform="scale(2)" style=""## + box + ##""/>"##,
            "0 782 m\n80 782 l\n80 742 l\n0 742 l\n")
        try drawsAll(##"<rect x="20" y="20" width="40" height="20" transform="scale(2)" transform-box="fill-box"/>"##,
            "40 752 m\n120 752 l\n120 712 l\n40 712 l\n") // It is no attribute
    }

    @Test func theSelectorsForTheCopyOfAUse() throws {
        let use = ##"<use href="#r"/>"##
        try drawsNone(##"<style>g rect{fill:red}</style><defs><g><rect id="r" width="9" height="9"/></g></defs>"##
                + use, testRed)
        try drawsAll(##"<style>g rect{fill:red}</style><defs><g id="r"><rect width="9" height="9"/></g></defs>"##
                + use, testRed)
        // What it names is where it is in the file
        try drawsAll(##"<style>.d circle{fill:red}</style><defs class="d"><g id="r">"##
                + ##"<marker id="m" overflow="visible">"##
            + ##"<circle r="5"/></marker><path d="M20 20H40" stroke="blue" marker-end="url(#m)"/></g></defs>"## + use,
                    testRed)
    }

    @Test func backgroundOfTheFile() throws {
        var image = try svg(##"<svg width="100" height="50" viewBox="10 10 10 10" style="background-color:red"/>"##)
        try #require(image.paths.count == 1)
        #expect(image.paths[0].fill == Color.red)
        let (x0, y0, x1, y1) = try #require(SVGGradient.bounds(image.paths[0].operations))
        #expect(x0 == 0.0 && y0 == 0.0 && x1 == 100.0 && y1 == 50.0)
        image = try svg(##"<svg width="100" height="50" background-color="red"/>"##)
        #expect(image.paths.isEmpty)
    }

    @Test func transformOfTheFile() throws {
        // Around the middle of the image, after the viewBox is fitted to it
        let image = try self.image(##"<rect width="2" height="1"/>"##,
                ##" viewBox="0 0 10 10" transform="rotate(180)""##)
        let (x0, y0, x1, y1) = try #require(SVGGradient.bounds(image.paths[0].operations))
        for (got, want) in [(x0, 80.0), (y0, 90.0), (x1, 100.0), (y1, 100.0)] {
            #expect(abs(got - want) <= 1e-3)
        }
    }

    @Test func paintOrderOfMarkers() throws {
        for (order, want) in [("markers", "gfs"), ("stroke markers", "sgf"), ("fill", "fsg"), ("markers stroke", "gsf"),
                ("stroke stroke", "fsg"), ("stroke other", "fsg"), ("normal", "fsg")] {
            let content = draw(try image(
                    ##"<marker id="m" markerUnits="userSpaceOnUse"><rect width="2" height="2" fill="lime"/></marker>"##
                    + ##"<path d="M10 10H50V50" fill="red" stroke="blue" marker-start="url(#m)" paint-order=""##
                    + order + ##""/>"##))
            let at: [Character: Int] = [
                "g": index(content, testLime), "f": index(content, testRed), "s": index(content, "0 0 1 RG\n")]
            let places = want.map { at[$0]! }
            #expect(places[0] < places[1] && places[1] < places[2], "\(order): \(content)")
        }
    }

    @Test func aContextGradientIsThatOfTheWholeUse() throws {
        let image = try self.image(##"<linearGradient id="g">"## + stops + "</linearGradient><defs>"
                + ##"<g id="r"><rect width="10" height="10" fill="context-fill"/>"##
                + ##"<rect x="90" width="10" height="10" fill="context-fill"/></g></defs>"##
                + ##"<use href="#r" fill="url(#g)"/>"##)
        #expect(image.paths.count == 2)
        for path in image.paths {
            #expect(path.gradient?.matrix[0] == 100.0)
        }
    }

    @Test func gradientAttributes() throws {
        func matrix(_ svg: String) throws -> [Double] {
            let image = try self.image(svg + ##"<rect width="10" height="10" fill="url(#g)"/>"##)
            try #require(image.paths.count == 1)
            return try #require(image.paths[0].gradient, "\(svg)").matrix
        }
        // An error leaves the transform to the gradient it names
        var got = try matrix(##"<linearGradient id="a" gradientTransform="scale(2)">"## + stops
                + ##"</linearGradient><linearGradient id="g" href="#a" gradientTransform="none"/>"##)
        #expect(got[0] == 20.0)
        got = try matrix(##"<linearGradient id="g" gradientTransform="scale(2)" transform-origin="1 1">"## + stops
                + "</linearGradient>")
        #expect(got[0] == 20.0 && got[4] == -10.0)
        // The colors of linear RGB are in more pieces
        let rect = ##"</linearGradient><rect width="5" height="5" fill="url(#g)"/>"##
        var (_, pdf) = try self.pdf(try svg(##"<svg width="10" height="10" color-interpolation="linearRGB">"##
                + ##"<linearGradient id="g">"## + stops + rect + "</svg>"), .PDF_1_7)
        #expect(count(pdf, "/FunctionType 2") == SVGReader.linearSteps)
        // A hard edge at an end is drawn
        (_, pdf) = try self.pdf(try svg(##"<svg width="10" height="10"><linearGradient id="g">"##
                + ##"<stop stop-color="lime"/>"##
                + stops + rect + "</svg>"), .PDF_1_7)
        #expect(pdf.contains("/Domain [ -1 1 ]") && pdf.contains("/C0 [ 0 1 0 ] /C1 [ 0 1 0 ]"))
        // Nothing is drawn with the box of a line, and the last color with a radius of 0
        try drawsNone(##"<linearGradient id="g">"##
                + stops + ##"</linearGradient><path d="M0 9H9" stroke="url(#g)"/>"##,
                "RG\n", "Do\n")
        try drawsAll(##"<radialGradient id="g" r="0">"## + stops
                + ##"</radialGradient><rect width="9" height="9" fill="url(#g)"/>"##, testBlue)
    }

    @Test func masks() throws {
        func rect(_ style: String) -> String {
            return ##"<rect width="9" height="9" fill="red" mask="url(#m)" style=""## + style + ##""/>"##
        }
        for (mask, style, alpha) in [
            (##"<mask id="m">"##, "", false), (##"<mask id="m">"##, "mask-mode:alpha", true),
            (##"<mask id="m">"##, "mask-mode:other", false), (##"<mask id="m" mask-type="alpha">"##, "", true),
            (##"<mask id="m" mask-type="alpha">"##, "mask-mode:luminance", false),
        ] {
            let image = try self.image(mask + ##"<rect width="9" height="9"/></mask>"## + rect(style))
            #expect(image.paths.count == 1 && image.paths[0].mask != nil && image.paths[0].maskAlpha == alpha,
                    "\(mask) \(style)")
        }
        let (content, pdf) = try self.pdf(try image(##"<mask id="m" color-interpolation="linearRGB">"##
                + ##"<rect width="9" height="9" fill="#808080"/></mask>"## + rect("")), .PDF_1_7)
        #expect(forms(pdf).joined().contains("0.22 0.22 0.22 rg"), "\(content) \(forms(pdf))")
        // The box of a line has no height, so nothing of it is in the mask
        try drawsNone(##"<mask id="m"><rect width="9" height="9" fill="white"/></mask>"##
                + ##"<path d="M0 5H9" stroke="red" mask="url(#m)"/>"##, "RG\n", "Do\n")
    }

    @Test func clipPaths() throws {
        let rect = ##"<rect width="50" height="50" fill="red" clip-path="url(#c)"/>"##
        // In the bounding box, and clipped itself
        try drawsAll(##"<clipPath id="c" clipPathUnits="objectBoundingBox"><rect width=".5" height=".5"/></clipPath>"##
                + rect, "0 792 m\n25 792 l\n25 767 l\n0 767 l\nh\nW\n")
        try drawsAll(##"<clipPath id="d"><rect width="7" height="7"/></clipPath>"##
                + ##"<clipPath id="c" clip-path="url(#d)"><rect width="9" height="9"/></clipPath>"## + rect,
                "7 785 l\n", "9 783 l\n")
        // A union of even-odd shapes is a mask
        let (content, pdf) = try self.pdf(try image(
                ##"<clipPath id="c"><path clip-rule="evenodd" d="M0 0H30V30H0ZM5 5H20V20H5Z"/>"##
                + ##"<rect x="10" y="10" width="5" height="5"/></clipPath>"## + rect), .PDF_1_7)
        #expect(pdf.contains("/S /Alpha"), "\(content)")
        // That of a use is moved with it
        try drawsAll(##"<clipPath id="c"><rect width="5" height="5"/></clipPath><defs>"##
                + ##"<rect id="r" width="50" height="50"/></defs><use href="#r" x="20" clip-path="url(#c)"/>"##,
                "20 792 m\n25 792 l\n")
    }

    @Test func aFadedShapeIsOne() throws {
        // The fill does not show under the stroke
        let rect = ##"<rect width="50" height="50" fill="red" stroke="blue" opacity=".5""##
        let (content, pdf) = try self.pdf(try image(rect + "/>"), .PDF_1_7)
        #expect(content.contains("\nB\n") && forms(pdf).isEmpty, "\(content)")
        #expect(forms(try self.pdf(try image(rect + ##" stroke-opacity=".5"/>"##), .PDF_1_7).1).count == 1)
    }

    private func lettersAt(_ svg: String, _ want: [String: (Double, Double)],
            sourceLocation: SourceLocation = #_sourceLocation) throws {
        let letters = try SVGTextPathTests().letters(svg)
        for (name, at) in want {
            let letter = try #require(letters[name], "\(svg): \(name)", sourceLocation: sourceLocation)
            #expect(abs(letter.x - at.0) <= 0.02 && abs(letter.y - at.1) <= 0.02, "\(svg): \(name) at \(letter)",
                    sourceLocation: sourceLocation)
        }
    }

    @Test func listsOfPlacesOfLetters() throws {
        try lettersAt(##"<text x="10 30 50" y="20 25">abc</text>"##, ["a": (10, 20), "b": (30, 25), "c": (50, 25)])
        try lettersAt(##"<text x="10" y="20">a<tspan x="40" dy="5">b</tspan></text>"##, ["b": (40, 25)])
        let letters = try SVGTextPathTests().letters(##"<text x="10 30" y="20" rotate="0 90">ab</text>"##)
        #expect(abs(try #require(letters["b2"]).sin - 1.0) <= 1e-6, "\(letters)")
    }

    @Test func textLengthAndSpacing() throws {
        func width(_ attributes: String) throws -> Double {
            let image = try svg(##"<svg width="300" height="100"><text y="50" font-size="20" "## + attributes
                    + ##">iii<tspan id="end" fill="red">x</tspan></text></svg>"##)
            image.drawOn(TestSupport.newPage())
            let run = try #require(image.paths[0].text?.runs.first { $0.text.hasPrefix("x") })
            return run.letters?.first?.x ?? Double(run.px)
        }
        let plain = try width("")
        #expect(abs(try width(##"letter-spacing="5""##) - plain - 15.0) <= 0.02)
        #expect(try width(##"textLength="200""##) >= 100.0)
    }

    @Test func decorationsAndShifts() throws {
        func lines(_ attributes: String) throws -> Int {
            return count(draw(try self.image(##"<text x="10" y="50" font-size="20" fill="red" "## + attributes
                    + ">ab</text>")), "h\n")
        }
        #expect(try lines("") == 0)
        #expect(try lines(##"text-decoration="underline""##) == 1)
        #expect(try lines(##"style="text-decoration:underline line-through""##) == 2)
        // A line through the letters in another color is over them, and one under them is not
        let content = draw(try self.image(##"<text y="50" fill="red" text-decoration="underline line-through">"##
                + ##"<tspan fill="blue">a</tspan></text>"##))
        let letters = index(content, "Tj")
        #expect(index(content, testRed) < letters && letters < index(content, testRed, .backwards), "\(content)")
        let image = try self.image(##"<text y="50" font-size="20">a<tspan baseline-shift="5">b</tspan></text>"##)
        image.drawOn(TestSupport.newPage())
        let runs = try #require(image.paths[0].text).runs
        #expect(abs(runs[0].py - runs[1].py - 5.0) <= 0.02)
    }

    @Test func spacesThatAreKept() throws {
        let image = try self.image(##"<text xml:space="preserve">a  b</text><text>a  b</text>"##)
        #expect(image.paths.map { $0.text!.runs[0].text } == ["a  b", "a b"])
    }

    @Test func anSVGInAnImage() throws {
        func href(_ size: String) -> String {
            let inner = ##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10""## + size
                    + ##"><rect width="10" height="10" fill="red"/></svg>"##
            return ##"href="data:image/svg+xml;base64,"## + Data(inner.utf8).base64EncodedString() + ##""/>"##
        }
        try drawsAll(##"<g fill="blue"><image x="20" y="20" width="30" height="40" "## + href("") + "</g>", testRed,
                "20 767 m\n50 767 l\n50 737 l\n20 737 l\nf\n")
        try drawsAll(##"<image x="20" y="20" width="30" height="40" preserveAspectRatio="none" "## + href(""),
                "20 772 m\n50 772 l\n50 732 l\n20 732 l\nf\n")
        try drawsAll(##"<image x="20" y="20" "## + href(##" width="5" height="5""##),
                "20 772 m\n25 772 l\n25 767 l\n20 767 l\nf\n")
        try drawsAll(##"<image width="10" height="10" href="data:image/svg+xml,%3Csvg "##
                + ##"xmlns='http://www.w3.org/2000/svg'%3E%3Cpath fill='lime' d='M0 0H9V9'/%3E%3C/svg%3E"/>"##,
                        testLime)
        // One that is not an SVG is left out
        try drawsNone(##"<image width="10" height="10" href="data:image/svg+xml,nothing"/>"##, " Do\n", "f\n")
    }

    @Test func aSmoothPicture() throws {
        // A PNG of 2 by 1 pixels
        let picture = ##"width="50" height="50" href="data:image/png;base64,"##
                + "iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGP4"
                + ##"z8DAwPAfAAcAAf9+CLHQAAAAAElFTkSuQmCC"/>"##
        for (attributes, compliance, smooth) in [
            ("", Compliance.PDF_1_7, true), (##"style="image-rendering:pixelated" "##,
                    .PDF_1_7, false), ("", .PDF_A_2B, false),
        ] {
            let (_, pdf) = try self.pdf(try image("<image " + attributes + picture), compliance)
            #expect(pdf.contains("/Subtype /Image") && pdf.contains("/Interpolate true") == smooth, "\(attributes)")
        }
    }

    @Test func numbersAPDFCannotHold() throws {
        try drawsAll(##"<linearGradient id="g" gradientTransform="scale(1e30)">"## + stops + "</linearGradient>"
                + ##"<rect width="5" height="5" fill="url(#g)"/><rect width="5" height="5" fill="lime"/>"##, testLime)
        // Coordinates that are too large are smaller ones in a larger matrix
        let (_, pdf) = try self.pdf(try svg(##"<svg width="10" height="10"><linearGradient id="g" "##
                + ##"gradientUnits="userSpaceOnUse" x2="1e10">"## + stops
                + ##"</linearGradient><rect width="5" height="5" fill="url(#g)"/></svg>"##), .PDF_1_7)
        #expect(pdf.contains("/Coords [ 0 0 1000 0 ]"))
        #expect(throws: (any Error).self) { try svg(##"<svg viewBox="0 0 200 1e300"/>"##) }
        let (content, _) = try self.pdf(try image(
                ##"<rect x="-99999" y="-99999" width="199999" height="199999" fill="red"/>"##), .PDF_A_1B)
        #expect(content.contains("32000 ") && !content.contains("99999"), "\(content)")
    }

    @Test func limitsOfWork() throws {
        func times(_ text: String, _ n: Int) -> String {
            return String(repeating: text, count: n)
        }
        let blur = ##"<filter id="f">"## + times(##"<feOffset in="SourceAlpha" dx="9999"/>"##, 60)
                + ##"<feGaussianBlur stdDeviation="2"/></filter>"##
        for (name, svg) in [
            ("a text of many colors", ##"<linearGradient id="g"><stop stop-color="red"/><stop offset="1"/>"##
                    + ##"</linearGradient><text fill="url(#g)">"## + times("<tspan>a</tspan>", 20000) + "</text>"),
            ("long selectors", "<style>" + times("g " + times("g ", 200) + "rect{fill:red}", 500) + "</style>"
                    + times("<g>", 40) + times("<rect/>", 200) + times("</g>", 40)),
            ("layers that draw nothing", blur + times(##"<rect width="5" height="5" filter="url(#f)"/>"##, 5000)),
        ] {
            let start = Date()
            if let image = try? self.image(svg) {
                image.drawOn(TestSupport.newPage())
            }
            #expect(Date().timeIntervalSince(start) <= 60.0, "\(name)")     // Of a debug build
        }
        let attributes = (0...SVGReader.MAX_ATTRIBUTES).map { "a\($0)=\"\" " }.joined()
        #expect(throws: (any Error).self) { try svg("<svg " + attributes + "/>") }
    }

    @Test func aFilterListThatIsNotOneIsNone() throws {
        for list in ["url(#f", "url(#f) url(#f", "blur(url(#f))", "url(#(f))", "url()", "url(#f))", ") url(#f)",
                "url() url()", "URL(#f", "blur(1px) url(", "none url(#f)", "url(#a) url(#b)"] {
            try drawsAll(##"<filter id="f"><feOffset dx="3"/></filter>"##
                    + ##"<rect width="9" height="9" fill="red" filter=""## + list + ##""/>"##, testRed)
        }
    }

    @Test func aPathEndsAtItsFirstError() throws {
        for (data, want) in [
            ("M5 5L60 60 70 L90 9", "M5 5L60 60"),
            ("M5 5L60 60x L90 9", "M5 5L60 60"),
            ("M5 5L50 1in L90 90", "M5 5L50 1"),
            ("M5 5L2em 40L90 90", "M5 5"),
            ("M5 5L60,,60 L9 90", "M5 5"),
            ("M5 M 5 5L60 60", ""),
            ("M5 5h50h h v50", "M5 5L55 5"),
            ("M5 5L60 60 , L9 90", "M5 5L60 60L9 90"),
            ("M5 5L6e1 60-1.5.5", "M5 5L60 60L-1.5 0.5"),
            ("M5 5L60 60Z 5 L9 90", "M5 5L60 60Z"),
            ("M5 5A9 9 0 1130 5 L9 90", "arc"),
        ] {
            var got = ""
            var curves = 0
            for op in try SVG.toPDF(SVG.getOperations(data)) {
                if op.cmd == "C" {
                    curves += 1
                } else {
                    got += (op.cmd == "Z") ? "Z" : "\(op.cmd)\(op.x) \(op.y)".replacingOccurrences(of: ".0", with: "")
                }
            }
            if want == "arc" {
                #expect(curves > 0 && got.hasSuffix("L9 90"), "\(data): \(got)")
            } else {
                #expect(got == want, "\(data)")
            }
        }
        for (text, count) in [("5,5 60,60 9", 5), ("5 5,,60 60", 2), ("5 60% 9", 2), ("5,5,", 2), ("", 0)] {
            #expect(SVG.points(text).numbers.count == count, "\(text)")
        }
    }

    @Test func aTransformAttributeHasNumbersAlone() throws {
        for (value, moved) in [
            ("translate(20 20)", true), (" translate(20,20) , scale(1)", true), ("translate(20 20)scale(1)", true),
            ("translate(20px,20px)", false), ("translate(20,,20)", false), ("translate(20,20),", false),
            ("rotate(10deg)", false), ("translateX(9)", false), ("scale(50%)", false),
            ("translate(20 20),,scale(1)", false), ("translate(20,20,)", false),
        ] {
            let image = try self.image(##"<rect width="9" height="9" transform=""## + value + ##""/>"##)
            #expect((image.paths[0].operations[0].x != 0.0) == moved, "\(value)")
        }
        let image = try self.image(##"<rect width="9" height="9" style="transform:translateX(20px)"/>"##)
        #expect(image.paths[0].operations[0].x == 20.0)
    }

    @Test func aClipPathWithAHoleInAClipPath() throws {
        let clip = ##"<clipPath id="in"><path d="M10 10H90V90H10zM30 30H70V70H30z" clip-rule="evenodd"/>"##
                + ##"<circle cx="50" cy="50" r="9"/></clipPath>"##
        func path(_ outer: String) throws -> SVGPath {
            return try svg(##"<svg width="200" height="200" viewBox="0 0 100 100">"## + clip + outer
                    + ##"</clipPath><rect width="100" height="100" clip-path="url(#o)"/></svg>"##).paths[0]
        }
        // A mask of the two shapes, and a clip path in it
        var drawn = try path(##"<clipPath id="o" clip-path="url(#in)"><rect width="60" height="100"/>"##)
        #expect(drawn.mask?.count == 2 && drawn.group?.count == 1 && drawn.group?[0].clips?.count == 1)
        #expect(drawn.mask?[0].operations[0].x == 20.0)
        // A mask of a masked shape and another
        drawn = try path(##"<clipPath id="o"><rect width="60" height="100" clip-path="url(#in)"/>"##
                + ##"<rect x="80" width="20" height="99"/>"##)
        #expect(drawn.mask?.count == 2 && drawn.mask?[0].mask?.count == 2)
        #expect(drawn.mask?[0].mask?[0].operations[0].x == 20.0)
    }

    @Test func theStrokeAtTheEdgeIsCutOff() throws {
        for (shape, cut) in [
            (##"<path d="M50 5V95" stroke-width="9"/>"##, false),
            (##"<path d="M50 5V95" stroke-width="12"/>"##, true),
            (##"<path d="M35 60L50 8L65 60" fill="none" stroke-width="7"/>"##, true),   // Its miter
            (##"<path d="M35 60L50 8L65 60" fill="none" stroke-width="7" stroke-linejoin="round"/>"##, false),
            (##"<path d="M50 50L95 95" stroke-width="8"/>"##, false),
            (##"<path d="M50 50L95 95" stroke-width="8" stroke-linecap="square"/>"##, true),
            (##"<g transform="scale(10 1)"><path d="M9 20V80" stroke-width="4"/></g>"##, true),     // Its pen
            (##"<text x="20" y="30" font-size="12" stroke-width="2">a</text>"##, false),
            (##"<text x="20" y="30" font-size="12" stroke-width="30" stroke-linejoin="round">a</text>"##, true),
        ] {
            let content = draw(try image(shape, ##" stroke="red""##))
            #expect(content.contains("0 792 m\n100 792 l\n100 692 l\n0 692 l\nW\n") == cut, "\(shape): \(content)")
        }
    }

    @Test func theFontSizeIsReadBeforeWhatIsOfIt() throws {
        for attributes in [##"stroke-width="1em" font-size="20""##, ##"font-size="20" stroke-width="1em""##,
                ##"style="stroke-width:1em;font-size:20px""##, ##"style="stroke-width:1em;font:20px a""##] {
            let image = try self.image(##"<path d="M0 0H9" stroke="red" "## + attributes + "/>")
            #expect(image.paths[0].strokeWidth == 20.0, "\(attributes)")
        }
        let sizes: [(String, Float)] = [("2rem", 32), ("3ex", 15), ("larger", 12), ("smaller", 10 / 1.2),
                ("xxx-large", 48), ("2em", 20)]
        for (value, want) in sizes {
            #expect(SVGState.parseFontSize(value, 10) == want, "\(value)")
        }
    }

    @Test func theLinesOfATextFadeWithIt() throws {
        let image = try self.image(##"<g opacity="0.5"><text y="20" opacity="0.5" text-decoration="underline">"##
                + "a<tspan>b</tspan></text></g>")
        var path = image.paths[0]
        var alpha = path.opacity
        while let group = path.group {
            path = group[0]
            if path.group != nil {
                alpha *= path.opacity
            }
        }
        let runs = try #require(path.text).runs
        #expect(!runs.isEmpty)
        for run in runs {
            #expect(alpha*run.lines[0].alpha == 0.25 && run.lines[0].alpha == run.fillAlpha)
        }
    }

    @Test func theMarkerAtTheStartOfAClosedPath() throws {
        let vertices = SVGReader.vertices(try image(##"<path d="M10 10H50V50H10Z"/>"##).paths[0].operations)
        #expect(vertices[0][2] == -45.0 && vertices[4][2] == -45.0, "\(vertices)")
    }

    @Test func theNumbersOfPDFA1() throws {
        for shape in [
            ##"<path d="M0 0H9" stroke="red" stroke-width="40000.5"/>"##,
            ##"<path d="M0 0H9" stroke="red" stroke-dasharray="40000.5 3"/>"##,
            ##"<text x="-40000.5">a</text>"##,
            ##"<pattern id="p" width="50000.5" height="50000.5" patternUnits="userSpaceOnUse">"##
                    + ##"<rect width="9" height="9"/></pattern><rect width="9" height="9" fill="url(#p)"/>"##,
            ##"<linearGradient id="g" gradientUnits="userSpaceOnUse" x1="-40000.5" x2="40000.5"><stop "##
                    + ##"stop-color="red"/><stop offset="1"/></linearGradient>"##
                    + ##"<rect width="9" height="9" fill="url(#g)"/>"##,
        ] {
            let (_, pdf) = try self.pdf(try image(shape), .PDF_A_1B)
            #expect(!pdf.contains("40000.5") && !pdf.contains("50000.5"), "\(shape)")
        }
    }

    @Test func aGradientThatIsMovedFarIsDrawnInPDFA1() throws {
        // As drawing programs write it: moved far, and its coordinates back
        let (content, pdf) = try self.pdf(try image(##"<radialGradient id="g" gradientUnits="userSpaceOnUse" "##
                + ##"cx="1000" cy="1010" fx="1000" fy="1010" r="1" "##
                + ##"gradientTransform="matrix(50 0 0 50 -49950 -50450)">"##
                + ##"<stop/><stop offset="1" stop-color="red"/></radialGradient>"##
                + ##"<rect width="100" height="100" fill="url(#g)"/>"##), .PDF_A_1B)
        #expect(content.contains("50 0 0 -50 0 792 cm\n/Sh1 sh\n") && pdf.contains("/Coords [ 1 1 0 1 1 1 ]"),
                "\(content)")
    }
}
