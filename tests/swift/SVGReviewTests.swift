/**
 * SVGReviewTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

/// What the review of the SVG code of 29 December 2026 found.
@Suite struct SVGReviewTests {
    private func image(_ svg: String) throws -> SVGImage {
        return try SVGImage(stream: InputStream(data: Data(svg.utf8)))
    }

    private func draw(_ svg: String) throws -> String {
        let page = TestSupport.newPage()
        let svgImage = try image(##"<svg width="100" height="100">"## + svg + "</svg>")
        svgImage.setLocation(0, 0)
        TestSupport.expectXY(100, 100, svgImage.drawOn(page))
        return TestSupport.content(page)
    }

    // Fails unless the filter of the SVG draws one picture, of the red, green, blue and
    // alpha at each of the points.
    private func expectPixels(_ svg: String, _ pixels: [(Double, Double, [Int])],
            sourceLocation: SourceLocation = #_sourceLocation) throws {
        let parts = try SVGFilterTests().parts(svg)
        #expect(parts.count == 1, "\(svg)", sourceLocation: sourceLocation)
        let picture = try #require(parts.first?.picture, "\(svg)", sourceLocation: sourceLocation)
        for (x, y, want) in pixels {
            let (alpha, color) = try SVGFilterTests().at(picture, x, y)
            let got = color + [alpha]
            #expect(alpha == 0 && want[3] == 0 || zip(got, want).allSatisfy { abs($0 - $1) <= 3 },
                    "\(svg) at \(x), \(y): \(got), not \(want)", sourceLocation: sourceLocation)
        }
    }

    private static let filtered = ##"<rect x="50" y="50" width="60" height="40" filter="url(#f)"/>"##

    // Each pair is drawn the same: what a browser draws for the first is plain in the
    // second.
    @Test func theSameIsDrawnForTheSame() throws {
        let rect = ##"<rect width="40" height="30"/>"##
        let square = ##"<rect x="20" y="20" width="10" height="10"/>"##
        let stops = ##"<stop stop-color="red"/><stop offset="1" stop-color="blue"/>"##
        let half = ##"style="transform-box:fill-box;transform-origin:center;transform:rotate(45deg)">"##
                + ##"<rect width="50%" height="10"/></g>"##
        let symbol = ##"<symbol id="s" style="transform-box:fill-box;transform-origin:0 0;transform:scale(2)">"##
                + square + "</symbol>"
        let pairs: [(String, String, String)] = [
            // A font is before the font-size that is after it
            ("font", ##"<text y="50" style="font:10px serif;font-size:30px">a</text>"##,
                ##"<text y="50" font-family="serif" font-size="30">a</text>"##),
            ("font last", ##"<text y="50" style="font-size:30px;font:10px serif">a</text>"##,
                ##"<text y="50" font-family="serif" font-size="10">a</text>"##),
            // A size that is no length leaves the attribute
            ("calc", ##"<rect width="40" height="30" style="width:calc(1px + 2px);height:none"/>"##, rect),
            ("negative", ##"<rect width="40" height="30" style="width:-4px"/>"##, rect),
            ("auto", ##"<rect width="40" height="30" rx="5" style="rx:auto"/>"##, rect),
            ("auto width", rect + ##"<rect width="40" height="30" style="width:auto"/>"##, rect),
            ("em", ##"<rect width="4" height="30" font-size="10" style="width:4em"/>"##, rect),
            ("negative x", ##"<rect x="4" width="40" height="30" style="x:-9px"/>"##,
                ##"<rect x="-9" width="40" height="30"/>"##),
            // An svg element in another has those of its attributes
            ("nested", ##"<svg x="5" width="40" height="30" style="x:20px;width:9px">"## + rect + ##"</svg>"##,
                ##"<svg x="5" width="40" height="30">"## + rect + ##"</svg>"##),
            // What is not inherited is not taken from the element around it
            ("unset", ##"<g opacity=".5"><rect width="40" height="30" style="opacity:unset"/></g>"##,
                ##"<g opacity=".5">"## + rect + ##"</g>"##),
            ("no variable", ##"<g opacity=".5"><rect width="40" height="30" style="opacity:var(--none)"/></g>"##,
                ##"<g opacity=".5">"## + rect + ##"</g>"##),
            ("inherit", ##"<g opacity=".5"><rect width="40" height="30" style="opacity:inherit"/></g>"##,
                ##"<g opacity=".5"><rect width="40" height="30" opacity=".5"/></g>"##),
            ("unset fill", ##"<g fill="red"><rect width="40" height="30" fill="lime" style="fill:unset"/></g>"##,
                ##"<g fill="red">"## + rect + ##"</g>"##),
            // Lengths in the font size
            ("pattern", ##"<pattern id="p" font-size="10" width="2em" height="4ex" patternUnits="userSpaceOnUse">"##
                + ##"<circle r="9"/></pattern><rect width="40" height="30" fill="url(#p)"/>"##,
                ##"<pattern id="p" width="20" height="20" patternUnits="userSpaceOnUse">"##
                + ##"<circle r="9"/></pattern><rect width="40" height="30" fill="url(#p)"/>"##),
            ("gradient", ##"<linearGradient id="g" font-size="10" x2="3em" gradientUnits="userSpaceOnUse">"## + stops
                + ##"</linearGradient><rect width="40" height="30" fill="url(#g)"/>"##,
                ##"<linearGradient id="g" x2="30" gradientUnits="userSpaceOnUse">"## + stops
                + ##"</linearGradient><rect width="40" height="30" fill="url(#g)"/>"##),
            ("marker", ##"<marker id="m" font-size="10" markerWidth="2em" markerHeight="1em" refX=".5em">"## + rect
                + ##"</marker><path d="M20 20H50" marker-end="url(#m)"/>"##,
                ##"<marker id="m" markerWidth="20" markerHeight="10" refX="5">"## + rect
                + ##"</marker><path d="M20 20H50" marker-end="url(#m)"/>"##),
            // The variables of a stop
            ("stop-opacity", ##"<g style="--o:.2"><linearGradient id="g">"##
                + ##"<stop stop-color="red" style="stop-opacity:var(--o)"/>"##
                + ##"</linearGradient></g><rect width="40" height="30" fill="url(#g)"/>"##,
                ##"<linearGradient id="g"><stop stop-color="red" stop-opacity=".2"/></linearGradient>"##
                + ##"<rect width="40" height="30" fill="url(#g)"/>"##),
            // The fill-box of a group and a use is that of what is in it
            ("fill-box", ##"<g style="transform-box:fill-box;transform-origin:center;transform:scale(2)">"##
                + square + ##"<g transform="translate(20 20)">"## + square
                + ##"</g></g>"##, ##"<g transform="translate(35 35) scale(2) translate(-35 -35)">"## + square
                + ##"<g transform="translate(20 20)">"## + square + ##"</g></g>"##),
            ("fill-box use", ##"<defs><rect id="r" x="20" y="20" width="10" height="10"/></defs><use href="#r" "##
                + ##"x="10" style="transform-box:fill-box;transform-origin:0 0;transform:scale(2)"/>"##,
                ##"<g transform="translate(30 20) scale(2)"><rect width="10" height="10"/></g>"##),
            ("fill-box symbol", symbol + ##"<use href="#s" width="50" height="50"/>"##,
                "<defs>" + symbol + ##"</defs><use href="#s" width="50" height="50"/>"##),
            ("fill-box in two viewports",
                ##"<g id="h" "## + half + ##"<svg width="40" height="40"><use href="#h"/></svg>"##,
                ##"<g id="h" "## + half + ##"<svg width="40" height="40"><g "## + half + "</svg>"),
            ("fill-box around", ##"<g style="transform-box:fill-box;transform-origin:0 0;transform:scale(2)">"##
                + ##"<g style="transform-box:fill-box;transform-origin:0 0;transform:scale(3)">"## + square
                + ##"</g></g>"##,
                ##"<g transform="translate(20 20) scale(6)"><rect width="10" height="10"/></g>"##)
        ]
        for (name, one, other) in pairs {
            let got = try draw(one)
            let want = try draw(other)
            #expect(got == want && got.contains("\n"), "\(name): \(got)\nnot \(want)")
        }
    }

    @Test func theSizeOfTheRootInItsStyle() throws {
        let tests: [(String, Float, Float)] = [
            (##"width="80" height="40" style="width:100%;height:auto""##, 80, 40),
            (##"width="80" height="40" style="width:calc(1px);height:9vh""##, 80, 40),
            (##"width="80" height="40" style="width:20px;height:2em;font-size:10px""##, 20, 20),
            (##"width="2em" height="1ex""##, 32, 8),
        ]
        for (attributes, w, h) in tests {
            let svgImage = try image("<svg " + attributes + ##"><rect width="9" height="9"/></svg>"##)
            #expect(svgImage.getWidth() == w && svgImage.getHeight() == h,
                    "\(attributes): \(svgImage.getWidth()) x \(svgImage.getHeight())")
        }
    }

    @Test func theRegionOfAFilterInTheFontSize() throws {
        let flood = ##"color-interpolation-filters="sRGB"><feFlood flood-color="blue" "##
        let region = ##"x="6em" y="6em" width="2em" height="1em" "##
        for filter in [
            ##"<filter id="f" font-size="10" "## + flood + region + "/></filter>",
            ##"<filter id="f" font-size="10" filterUnits="userSpaceOnUse" "## + region + flood + "/><feTile/></filter>",
        ] {
            try expectPixels(filter + SVGReviewTests.filtered,
                    [(75, 65, [0, 0, 255, 255]), (85, 65, [0, 0, 0, 0]), (75, 75, [0, 0, 0, 0])])
        }
    }

    @Test func theVariablesOfAFlood() throws {
        try expectPixels(##"<g style="--o:.2"><filter id="f" color-interpolation-filters="sRGB">"##
                + ##"<feFlood flood-color="blue" style="flood-opacity:var(--o)"/><feTile/></filter></g>"##
                + SVGReviewTests.filtered, [(75, 65, [0, 0, 255, 51])])
    }

    @Test func theBiasOfAConvolution() throws {
        // The bias is of what is there: none is added around the shape
        let parts = try SVGFilterTests().parts(##"<filter id="f" color-interpolation-filters="sRGB">"##
                + ##"<feConvolveMatrix order="1" kernelMatrix="0" divisor="1" bias=".5"/></filter>"##
                + ##"<rect x="50" y="50" width="60" height="40" fill-opacity=".4" filter="url(#f)"/>"##)
        #expect(parts.count == 1)
        let picture = try #require(parts.first?.picture)
        let alpha = try SVGFilterTests().at(picture, 75, 65).alpha
        #expect(alpha >= 48 && alpha <= 54, "\(alpha)")
        #expect(try SVGFilterTests().at(picture, 47, 47).alpha == 0)
    }

    @Test func aTextLengthAroundAnother() throws {
        func end(_ content: String, _ attributes: String) throws -> Double {
            let svgImage = try image(##"<svg width="300" height="100"><text y="50" font-size="20"><tspan "##
                    + attributes + ">" + content + "</tspan><tspan>|</tspan></text></svg>")
            svgImage.drawOn(TestSupport.newPage())
            let last = try #require(svgImage.paths[0].text?.runs.last)
            return last.letters?.first?.x ?? Double(last.px)
        }
        let one = ##"<tspan textLength="30">At</tspan>"##
        for adjust in ["", ##" lengthAdjust="spacingAndGlyphs""##] {
            for content in [
                "AV" + one + "o", one + "o", "AV" + one, one,
                ##"A<tspan textLength="60">V"## + one + "o</tspan>x",
                "A<tspan>V</tspan>t",
            ] {
                // One thing has no space to spread
                let want = (adjust.isEmpty && content == one) ? 30.0 : 120.0
                let got = try end(content, ##"textLength="120""## + adjust)
                #expect(abs(got - want) <= 0.02, "\(content)\(adjust): \(got)")
            }
        }
    }

    @Test func theClipOfAFilteredGroupInPDFA1() throws {
        let (content, _) = try SVGMaskTests().maskPDF(
                ##"<clipPath id="c"><rect x="7" y="7" width="20" height="20"/></clipPath>"##
                + ##"<filter id="f"><feOffset dx="3"/></filter><g clip-path="url(#c)" filter="url(#f)">"##
                + ##"<rect width="50" height="50"/><rect x="9" width="50" height="50" fill="red"/></g>"##,
                Compliance.PDF_A_1B)
        #expect(content.contains("7 785 m\n27 785 l\n"), "\(content)")
    }

    @Test func theRootOfAFileInAnImage() throws {
        let content = try draw(##"<image width="50" height="50" href="data:image/svg+xml,%3Csvg "##
                + ##"xmlns='http://www.w3.org/2000/svg' width='100' height='100' "##
                + ##"style='background:red;transform:scale(.5)'%3E%3Crect width='100' height='100' "##
                + ##"fill='blue'/%3E%3C/svg%3E"/>"##)
        let background = try #require(content.range(of: "1 0 0 rg\n"), "\(content)")
        let shape = try #require(content.range(of: "0 0 1 rg\n"), "\(content)")
        #expect(background.lowerBound < shape.lowerBound, "\(content)")
        #expect(content[shape.lowerBound...].contains("12.5 779.5 m\n37.5 779.5 l\n"), "\(content)")
    }

    @Test func aPictureAddedToAFileIsNotInterpolated() throws {
        // The file may be a PDF/A, which does not allow it
        var objects = try TestSupport.read(TestSupport.pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>", "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"]))
        let memory = MemoryPDF()
        let page = Page(memory.pdf, TestSupport.pageObjects(objects)[0])
        try image(##"<svg width="100" height="100">"##
                + SVGPatternTests().picture(##"width="50" height="50""##) + "</svg>").drawOn(page)
        page.complete(&objects)
        try memory.pdf.addObjects(objects)
        try memory.pdf.complete()
        #expect(objects.contains { $0.dict.contains("/Image") })
        #expect(!objects.contains { $0.dict.contains("/Interpolate") })
    }

    @Test func fillBoxesInEachOtherAreMeasuredOnce() throws {
        let group = ##"<g style="transform-box:fill-box;transform-origin:center;transform:scale(.99)">"##
        _ = try image(##"<svg width="100" height="100">"## + String(repeating: group, count: 40)
                + ##"<rect width="50" height="50"/>"## + String(repeating: "</g>", count: 40) + "</svg>")
    }

    @Test func sinesAreSteady() {
        #expect(SVGState.parseTransform("rotate(90)", nil) == [0.0, 1.0, -1.0, 0.0, 0.0, 0.0])
        let flat = SVGState.parseTransform("matrix(1 1.8 0 0 0 0) rotate(10)", nil)
        #expect(flat?[0] == 0.98480775301221 && flat?[2] == -0.17364817766693, "\(String(describing: flat))")
    }
}
