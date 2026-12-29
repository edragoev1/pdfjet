/**
 * SVGPixelTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

/// The steps of the filters of SVG that make a picture, by its pixels.
@Suite struct SVGPixelTests {
    private static let sRGB = ##" color-interpolation-filters="sRGB""##
    // Steps that change nothing, and are drawn as pixels
    private static let same = ##"<feConvolveMatrix kernelMatrix="0 0 0 0 1 0 0 0 0"/>"##
    private static let rect = ##"<rect x="50" y="50" width="60" height="40" filter="url(#f)"/>"##
    private static let redRect = ##"<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>"##

    // Returns the pixels of the picture that the filter of the element draws, or
    // fails when it draws none.
    private func pixels(_ svg: String, sourceLocation: SourceLocation = #_sourceLocation) throws -> SVGPicture {
        let parts = try SVGFilterTests().parts(svg)
        #expect(parts.count == 1, "\(svg.prefix(200))", sourceLocation: sourceLocation)
        return try #require(parts.first?.picture, "\(svg.prefix(200))", sourceLocation: sourceLocation)
    }

    // Fails unless the red, green, blue and alpha there are these.
    private func expect(_ name: String, _ picture: SVGPicture, _ x: Double, _ y: Double, _ want: [Int],
            sourceLocation: SourceLocation = #_sourceLocation) throws {
        let (alpha, color) = try SVGFilterTests().at(picture, x, y)
        let got = color + [alpha]
        if alpha == 0 && want[3] == 0 {
            return
        }
        #expect(zip(got, want).allSatisfy { abs($0 - $1) <= 3 }, "\(name): \(got), not \(want)",
                sourceLocation: sourceLocation)
    }

    private let none = [0, 0, 0, 0]
    private let red = [255, 0, 0, 255]
    private let lime = [0, 255, 0, 255]
    private let blue = [0, 0, 255, 255]

    @Test func theStepsOfAFilter() throws {
        let orange = [255, 128, 0, 255]
        let tile = ##"<feFlood flood-color="blue" x="60" y="60" width="4" height="4"/>"##
                + ##"<feOffset x="60" y="60" width="10" height="10"/><feTile/>"##
        let table = ##"<feComponentTransfer><feFuncA type="table" tableValues="1 0.5"/></feComponentTransfer>"##
        let spot = ##"<feDiffuseLighting><feSpotLight x="80" y="70" z="50" pointsAtX="80" pointsAtY="70" "##
                + ##"limitingConeAngle="10"/></feDiffuseLighting>"##
        let moved = ##"<feFlood flood-color="red" result="a"/><feDisplacementMap in="SourceGraphic" in2="a" "##
                + ##"scale="20" xChannelSelector="R" yChannelSelector="A"/>"##
        let tests: [(String, Double, Double, [Int])] = [
            // A flood in its subregion, given in the units of the filter
            (##"<feFlood flood-color="blue" x="60" y="60" width="10" height="10"/>"##, 65, 65, blue),
            (##"<feFlood flood-color="blue" x="60" y="60" width="10" height="10"/>"##, 75, 65, none),
            (##"<feFlood flood-color="blue" x="60" y="60" width="0" height="10"/><feMerge><feMergeNode/>"##
                + ##"<feMergeNode in="SourceGraphic"/></feMerge>"##, 65, 65, orange),
            // The tile repeats what is in the subregion of its input
            (tile, 82, 82, blue),
            (tile, 87, 87, none),
            // The luminance of the color becomes the alpha
            (##"<feColorMatrix type="luminanceToAlpha"/>"##, 80, 70, [0, 0, 0, 146]),
            (table, 80, 70, [255, 128, 0, 128]),
            (table, 47, 70, [0, 0, 0, 255]),
            // The light of a flat surface is that of its angle
            (##"<feDiffuseLighting lighting-color="white"><feDistantLight elevation="30"/></feDiffuseLighting>"##,
                80, 70, [128, 128, 128, 255]),
            (##"<feSpecularLighting lighting-color="lime"><feDistantLight elevation="90"/></feSpecularLighting>"##,
                80, 70, lime),
            (spot, 80, 70, [255, 255, 255, 255]),
            (spot, 100, 70, [0, 0, 0, 255]),
            // The kernel moves the element by its one number
            (##"<feConvolveMatrix order="3" kernelMatrix="0 0 0 0 0 1 0 0 0"/>"##, 110.4, 70, orange),
            (##"<feConvolveMatrix order="1" kernelMatrix="1" divisor="2" preserveAlpha="true"/>"##, 80, 70,
                [128, 64, 0, 255]),
            // A displacement by a color that is the same everywhere is an offset
            (moved, 47, 47, orange),
            (moved, 105, 85, none),
            (##"<feFlood flood-color="blue" result="a"/><feComposite in="SourceGraphic" in2="a" operator="lighter"/>"##,
                80, 70, [255, 128, 255, 255]),
        ]
        for (steps, x, y, want) in tests {
            let picture = try pixels(##"<filter id="f""## + SVGPixelTests.sRGB + ">" + steps + "</filter>"
                    + ##"<rect x="50" y="50" width="60" height="40" fill="#ff8000" filter="url(#f)"/>"##)
            try expect(steps, picture, x, y, want)
        }
    }

    @Test func aFilterInLinearRGB() throws {
        let picture = try pixels(##"<filter id="f"><feFlood flood-color="white" flood-opacity=".5"/>"##
                + ##"<feBlend in2="SourceGraphic"/></filter>"## + SVGPixelTests.rect)
        try expect("white over black", picture, 80, 70, [188, 188, 188, 255])
    }

    @Test func anFeImage() throws {
        let picture = try pixels(##"<defs><circle id="c" cx="10" cy="10" r="5" fill="red"/></defs><filter id="f">"##
                + ##"<feImage href="#c" x="60" y="60"/></filter>"## + SVGPixelTests.rect)
        try expect("element", picture, 70, 70, red)
        try expect("beside", picture, 63, 63, none)
        // One that names the element that has the filter does not end in a circle
        _ = try SVGFilterTests().draw(##"<filter id="f"><feImage href="#r"/></filter><g id="r">"##
                + SVGPixelTests.rect + "</g>")
    }

    @Test func turbulence() throws {
        func noise(_ attributes: String) throws -> SVGPicture {
            return try pixels(##"<filter id="f" x="0" y="0" width="1" height="1""## + SVGPixelTests.sRGB
                    + ##"><feTurbulence baseFrequency=".05" type="fractalNoise""## + attributes + "/></filter>"
                    + SVGPixelTests.rect)
        }
        let pictures = [try noise(""), try noise(""), try noise(##" seed="4""##)]
        let rows = try pictures.map { picture in
            try stride(from: 52.0, to: 108.0, by: 7.0).map { x in
                let (alpha, color) = try SVGFilterTests().at(picture, x, 63)
                return color + [alpha]
            }
        }
        #expect(rows[0] == rows[1], "not the same noise each time")
        #expect(rows[0] != rows[2], "the seed changes nothing")
        // The points of the lattice are 0, which a fractalNoise takes to the middle
        try expect("lattice", pictures[0], 60, 60, [128, 128, 128, 128])
    }

    @Test func turbulenceIsStitched() {
        #expect(SVGTurbulence.fitted(0.03, 100.0) == 0.03)
        #expect(abs(SVGTurbulence.fitted(0.034, 100.0) - 0.03) <= 1e-12)
        #expect(abs(SVGTurbulence.fitted(0.001, 100.0) - 0.01) <= 1e-12)
    }

    @Test func aPatternAndAPicture() throws {
        let picture = try pixels(##"<pattern id="p" width="20" height="20" patternUnits="userSpaceOnUse">"##
                + ##"<rect width="10" height="20" fill="red"/></pattern><filter id="f">"##
                + ##"<feConvolveMatrix order="1" kernelMatrix="1"/></filter>"##
                + ##"<rect x="40" y="40" width="80" height="40" fill="url(#p)" filter="url(#f)"/>"##)
        try expect("stripe", picture, 65, 60, red)
        try expect("between", picture, 75, 60, none)
    }

    @Test func filtersInAList() throws {
        let picture = try pixels(##"<filter id="a" x="0" y="0" width="1" height="1">"##
                + ##"<feFlood flood-color="red"/></filter>"##
                + ##"<filter id="b" x="0" y="0" width=".5" height="1"><feOffset/></filter>"##
                + ##"<rect x="50" y="50" width="60" height="40" filter="url(#a) url(#none) url(#b) opacity(.5)"/>"##)
        try expect("in both", picture, 60, 70, [255, 0, 0, 128])
        try expect("in one", picture, 100, 70, none)
        // A function that is an error undoes all of them
        let content = try SVGFilterTests().draw(
                ##"<rect x="50" y="50" width="60" height="40" fill="red" filter="opacity(.5) none(1)"/>"##).0
        #expect(content.contains("1 0 0 rg\n") && !content.contains(" gs\n"), "\(content)")
    }

    @Test func aFilterThatDrawsNothingHidesTheElement() throws {
        for filter in [
            ##"<filter id="f"/>"##, ##"<filter id="f" width="0"><feOffset/></filter>"##,
            ##"<filter id="f"><feOffset/><feTurbulence numOctaves="0"/></filter>"##,
            ##"<filter id="f"><feDiffuseLighting/></filter>"##,
            ##"<filter id="f"><feConvolveMatrix order="3" kernelMatrix="1 1 1 1 1 1 1 1"/></filter>"##,
        ] {
            let content = try SVGFilterTests().draw(filter + SVGPixelTests.redRect).0
            #expect(!content.contains(" rg\n") && !content.contains(" Do\n"), "\(filter): \(content)")
        }
    }

    @Test func aFilterFillsARegionWithNothingInIt() throws {
        for element in [##"<g filter="url(#f)"/>"##,
                ##"<rect x="5" y="5" width="9" height="9" fill="none" filter="url(#f)"/>"##] {
            let picture = try pixels(##"<filter id="f" filterUnits="userSpaceOnUse" x="20" y="20" width="30" "##
                    + ##"height="30"><feFlood flood-color="lime"/></filter>"## + element)
            try expect(element, picture, 30, 30, lime)
        }
    }

    @Test func pdfA1DrawsWhatIsSharp() throws {
        for (step, want) in [
            (##"<feOffset dx="10"/>"##, "1 0 0 rg\n"),
            (##"<feOffset dx="10" in="SourceAlpha"/>"##, "0 0 0 rg\n"),
            (##"<feGaussianBlur stdDeviation="3"/>"##, "1 0 0 rg\n"),
            (##"<feTurbulence baseFrequency=".1"/>"##, "1 0 0 rg\n"),
            (##"<feDropShadow stdDeviation="3" dx="9"/>"##, "1 0 0 rg\n"),
        ] {
            let content = try SVGFilterTests().draw(##"<filter id="f">"## + step + "</filter>" + SVGPixelTests.redRect,
                    Compliance.PDF_A_1B).0
            #expect(content.contains(want) && !content.contains(" Do\n"), "\(step): \(content)")
        }
    }

    @Test func whatAFilterDraws() throws {
        let srgb = SVGPixelTests.sRGB
        let same = SVGPixelTests.same
        let rect = SVGPixelTests.rect
        let filter = ##"<filter id="f""## + srgb + ">" + same + "</filter>"
        let green = [0, 128, 0, 255]
        let tests: [(String, String, [(Double, Double, [Int])])] = [
            ("a blend mode", filter + ##"<g filter="url(#f)"><rect x="50" y="50" width="60" height="40" fill="red"/>"##
                + ##"<rect x="50" y="50" width="30" height="40" fill="blue" style="mix-blend-mode:screen"/></g>"##,
                [(60, 70, [255, 0, 255, 255]), (100, 70, red)]),
            ("an uneven pen", filter + ##"<g filter="url(#f)"><path transform="scale(4 1)" d="M10 80H30V20" "##
                + ##"fill="none" stroke="red" stroke-width="4"/></g>"##,
                [(113, 60, red), (127, 60, red), (60, 81, red), (60, 84, none)]),
            ("two stops at the start", filter + ##"<linearGradient id="g" x1=".5"><stop stop-color="blue"/>"##
                + ##"<stop stop-color="red"/><stop offset="1" stop-color="red"/></linearGradient>"##
                + ##"<rect x="50" y="50" width="60" height="40" fill="url(#g)" filter="url(#f)"/>"##,
                [(60, 70, blue), (100, 70, red)]),
            ("a dash of no length", filter + ##"<path d="M60 70H140V71" fill="none" stroke="red" stroke-width="10" "##
                + ##"stroke-linecap="round" stroke-dasharray="0 20" filter="url(#f)"/>"##,
                [(60, 70, red), (70, 70, none), (80, 70, red)]),
            ("a large cell of a pattern", filter + ##"<pattern id="p" width="9000" height="9000" "##
                + ##"patternUnits="userSpaceOnUse"><rect x="60" y="60" width="1" height="20" fill="red"/></pattern>"##
                + ##"<rect x="50" y="50" width="60" height="40" fill="url(#p)" filter="url(#f)"/>"##,
                [(60.5, 70, red), (61.5, 70, none), (59.5, 70, none)]),
            ("more than 16 inputs", ##"<filter id="f""## + srgb + ##"><feFlood flood-color="lime" result="g"/>"##
                + "<feMerge>" + String(repeating: ##"<feMergeNode in="SourceGraphic"/>"##, count: 18)
                + ##"<feMergeNode in="g"/></feMerge></filter>"## + SVGPixelTests.redRect, [(70, 70, lime)]),
            ("BackgroundImage after a step", ##"<filter id="f""## + srgb + ##"><feFlood flood-color="lime"/>"##
                + ##"<feOffset dx="0" in="BackgroundImage"/>"## + same + "</filter>" + SVGPixelTests.redRect,
                [(70, 70, lime)]),
            ("the box of a step without a width", ##"<filter id="f""## + srgb + ##"><feFlood x="60" y="60" "##
                + ##"width="20" height="10" flood-color="lime"/><feOffset dx="0" x="65"/></filter>"## + rect,
                [(70, 65, lime), (62, 65, none), (70, 75, none)]),
            ("an SVG file", ##"<filter id="f" primitiveUnits="userSpaceOnUse" x="0" y="0" width="1" height="1""## + srgb
                + ##"><feImage preserveAspectRatio="none" href="data:image/svg+xml,%3Csvg "##
                + ##"xmlns='http://www.w3.org/2000/svg' width='10' height='10'%3E%3Crect width='5' height='10' "##
                + ##"fill='lime'/%3E%3C/svg%3E"/></filter>"## + rect, [(60, 70, lime), (100, 70, none)]),
            ("the parts of a region outside it", ##"<filter id="f" filterUnits="userSpaceOnUse" x="70" y="60" "##
                + ##"width="40" height="20""## + srgb + ##"><feGaussianBlur stdDeviation="4"/>"## + same + "</filter>"
                + ##"<rect x="40" y="30" width="100" height="80" fill="green" filter="url(#f)"/>"##,
                [(71, 61, green), (109, 79, green)]),
            ("a filter in a turned group", ##"<filter id="f" x="-3" y="-3" width="7" height="7""## + srgb + ">" + same
                + ##"</filter><filter id="i" x="-1" y="-1" width="3" height="3""## + srgb + ##"><feMorphology "##
                + ##"operator="dilate" radius="20 0"/></filter><g filter="url(#f)"><rect x="90" y="-100" width="20" "##
                + ##"height="20" fill="red" transform="rotate(90)" filter="url(#i)"/></g>"##,
                [(90, 75, red), (90, 125, red), (75, 100, none)]),
            ("no units of a filter in a list", ##"<filter id="f" x="0" y="0" width="1" height="1" "##
                + ##"primitiveUnits="objectBoundingBox""## + srgb + ##"><feFlood flood-color="lime" x="0" y="0" "##
                + ##"width=".5" height="1"/></filter>"## + rect, [(60, 70, lime), (100, 70, none)]),
        ]
        for (name, svg, points) in tests {
            let picture = try pixels(svg)
            for (x, y, want) in points {
                try expect(name, picture, x, y, want)
            }
        }
        // A filter in a filter that draws outside its shapes
        _ = try SVGFilterTests().parts(filter + ##"<filter id="i" x="-1" y="-1" width="3" height="3""## + srgb
                + ##"><feOffset dx="50"/></filter><g filter="url(#f)"><g filter="url(#f)">"##
                + ##"<rect x="50" y="50" width="40" height="40" fill="red" filter="url(#i)"/></g></g>"##)
    }

    @Test func dashesTooShortToBeSeenAreALineInEachSubpath() throws {
        let image = try SVGImage(stream: InputStream(data: Data(##"<svg width="9" height="9"/>"##.utf8)))
        let raster = SVGRaster(image, 100, 100, SVGState.identity, scale: 1.0, unit: (1.0, 1.0), outerClips: 0,
                glyphs: SVGRaster.Glyphs())
        var pen = SVGRaster.Pen(width: 1.0, lineCap: .BUTT, lineJoin: .MITER, miterLimit: 4.0, dashes: [0.1, 0.1])
        for i in 0..<5 {
            var line = SVGRaster.Flattened(SVGPoint(x: 0.0, y: 5.0))
            line.add(SVGPoint(x: 50.0, y: 5.0), true)
            #expect(raster.dashed(&pen, line).count == 1, "subpath \(i)")
        }
    }

    @Test func layersAreMixedAsOne() throws {
        let shadow = ##"<filter id="f"><feDropShadow stdDeviation="0"/></filter>"##
        // Blurred layers, and a see-through element over its shadow
        _ = try pixels(##"<filter id="f""## + SVGPixelTests.sRGB + ##"><feMerge><feMergeNode in="SourceGraphic"/>"##
                + ##"<feMergeNode in="SourceGraphic"/></feMerge><feGaussianBlur stdDeviation="5"/></filter>"##
                + SVGPixelTests.rect)
        _ = try pixels(shadow + ##"<rect x="50" y="50" width="60" height="40" fill-opacity=".5" filter="url(#f)"/>"##)
        let parts = try SVGFilterTests().parts(shadow + SVGPixelTests.rect)
        #expect(parts.count == 2 && parts[0].picture == nil)    // An opaque one
    }

    @Test func filtersThatAreTooMuch() throws {
        func times(_ text: String, _ n: Int) -> String {
            return String(repeating: text, count: n)
        }
        let same = SVGPixelTests.same
        var clips = ""
        var open = ""
        for i in 0..<15 {
            clips += ##"<clipPath id="c"## + "\(i)" + ##""><path d="M0 0h200v"## + "\(140 + i)"
                    + ##"H0z"/></clipPath>"##
            open += ##"<g clip-path="url(#c"## + "\(i)" + ##")">"##
        }
        let nested = ##"<filter id="o">"## + same + ##"</filter><filter id="i">"## + same + "</filter>" + clips
                + ##"<g filter="url(#o)">"## + open
        for (name, svg) in [
            ("clip paths", nested + times(##"<rect width="200" height="150" filter="url(#i)"/>"##, 60)
                + times("</g>", 16)),
            ("gammas", ##"<filter id="f">"## + times(##"<feComponentTransfer><feFuncR type="gamma" exponent="2.1"/>"##
                + "</feComponentTransfer>", 60) + "</filter>"
                + times(##"<rect width="9" height="9" filter="url(#f)"/>"##, 100)),
            ("numbers that are none", ##"<filter id="f"><feConvolveMatrix kernelMatrix="1 1 1 1 1 1 1 1 1" "##
                + ##"divisor="1e-310"/></filter><filter id="g"><feSpecularLighting specularExponent="-1e6">"##
                + ##"<feDistantLight/></feSpecularLighting></filter><filter id="h"><feTurbulence baseFrequency="1e6" "##
                + ##"numOctaves="9"/></filter><rect width="9" height="9" filter="url(#f)"/>"##
                + ##"<rect width="9" height="9" filter="url(#g)"/><rect width="9" height="9" filter="url(#h)"/>"##),
        ] {
            let image = try SVGImage(stream: InputStream(data: Data(
                    (##"<svg width="200" height="150">"## + svg + "</svg>").utf8)))
            let memory = MemoryPDF()
            let start = Date()
            image.drawOn(Page(memory.pdf, Letter.PORTRAIT))
            do {
                try memory.pdf.complete()
            } catch {
                #expect(TestSupport.message(error).contains("too many to draw"), "\(name)")
            }
            #expect(Date().timeIntervalSince(start) <= 120.0, "\(name)")    // Of a debug build
        }
    }
}
