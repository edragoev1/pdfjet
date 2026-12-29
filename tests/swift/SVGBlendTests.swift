/**
 * SVGBlendTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

// The blend modes of the SVG images.
@Suite struct SVGBlendTests {
    // A PNG of 2 by 1 pixels.
    private static let picture = ##"<image width="9" height="9" style="mix-blend-mode:hue" "##
            + "href=\"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGP4"
            + "z8DAwPAfAAcAAf9+CLHQAAAAAElFTkSuQmCC\"/>"

    private func image(_ svg: String, _ size: Int = 100) throws -> SVGImage {
        let svg = "<svg width=\"\(size)\" height=\"\(size)\">" + svg + "</svg>"
        return try SVGImage(stream: InputStream(data: Data(svg.utf8)))
    }

    // Writes what is drawn: a shape is s, a text t, a picture i, and a group what is
    // in it in parentheses, after ! when it is isolated, each after its blend mode.
    private func tree(_ paths: [SVGPath]) -> String {
        var tree = ""
        for path in paths {
            if path.blend != .NORMAL {
                tree += path.blend.rawValue + ":"
            }
            if let group = path.group {
                tree += (path.isolated ? "!" : "") + "(" + self.tree(group) + ")"
            } else {
                tree += (path.text != nil) ? "t" : (path.picture != nil) ? "i" : "s"
            }
        }
        return tree
    }

    // Draws the image at 0, 0 on a Letter page and returns the page's content and
    // the PDF, uncompressed.
    private func draw(_ image: SVGImage, _ compliance: Compliance = Compliance.PDF_1_7) throws -> (String, String) {
        let memory = MemoryPDF(compliance)
        memory.pdf.setCompression(false)
        memory.pdf.setTitle("Blend modes")
        let page = Page(memory.pdf, Letter.PORTRAIT)
        image.setAltDescription("Blend modes")
        image.setLocation(0, 0)
        image.drawOn(page)
        let content = TestSupport.content(page)
        try memory.pdf.complete()
        return (content, TestSupport.latin1(memory.bytes))
    }

    // Returns what the filters of the SVG image draw.
    private func parts(_ svg: String) throws -> [SVGFilterPart] {
        let svgImage = try image(svg, 300)
        _ = try draw(svgImage)
        return svgImage.paths.flatMap { svgImage.filtered?[$0] ?? [] }
    }

    private func count(_ text: String, _ of: String) -> Int {
        return text.components(separatedBy: of).count - 1
    }

    @Test func anElementIsBlendedUpToTheOneThatIsolatesIt() throws {
        let under = ##"<rect width="50" height="50" fill="#e08020"/>"##
        let blended = ##"<rect x="20" width="50" height="50" fill="#3080c0" style="mix-blend-mode:multiply"/>"##
        let defs = ##"<defs><clipPath id="c"><rect width="50" height="50"/></clipPath><mask id="m">"##
                + ##"<rect width="50" height="50" fill="#fff"/></mask><filter id="f"><feDropShadow/></filter>"##
                + ##"<rect id="r" width="50" height="50" style="mix-blend-mode:multiply"/></defs>"##
        let tests: [(String, String)] = [
            ("", "s"),
            (blended, "!(sMultiply:s)"),
            ("<g>" + blended + "</g>", "!(sMultiply:s)"),
            (##"<g transform="rotate(5)">"## + blended + "</g>", "!(sMultiply:s)"),
            (##"<svg width="50" height="50">"## + blended + "</svg>", "!(sMultiply:s)"),
            (##"<use href="#r"/>"##, "!(sMultiply:s)"),
            (##"<g opacity=".5">"## + blended + "</g>", "s!(Multiply:s)"),
            (##"<g clip-path="url(#c)">"## + blended + "</g>", "s!(Multiply:s)"),
            (##"<g clip-path="url(#none)">"## + blended + "</g>", "s!(Multiply:s)"),
            (##"<g mask="url(#m)">"## + blended + "</g>", "s!(Multiply:s)"),
            (##"<g filter="url(#f)">"## + blended + "</g>", "s!(Multiply:s)"),
            (##"<g filter="url(#f)" mask="url(#m)" opacity=".5">"## + blended + "</g>", "s!(!(Multiply:s))"),
            (##"<g style="isolation:isolate">"## + blended + "</g>", "s!(Multiply:s)"),
            (##"<g isolation="isolate">"## + blended + "</g>", "!(sMultiply:s)"),
            (##"<g style="isolation:isolate"><circle r="9"/></g>"##, "ss"),
            (##"<g style="mix-blend-mode:screen">"## + blended + "</g>", "!(sScreen:!(Multiply:s))"),
            (##"<g style="mix-blend-mode:normal">"## + blended + "</g>", "!(sMultiply:s)"),
            (##"<g style="isolation:isolate"><g opacity=".5" style="mix-blend-mode:screen">"## + blended + "</g></g>",
                    "s!(Screen:!(Multiply:s))"),
            // Nothing drawn is not blended
            (##"<g style="mix-blend-mode:multiply"/>"##, "s"),
            (##"<rect width="9" height="9" fill="none" style="mix-blend-mode:multiply"/>"##, "s"),
            // A shape of a fill and a stroke, two shapes and a text are blended as one
            (##"<rect width="9" height="9" stroke="red" style="mix-blend-mode:multiply"/>"##, "!(sMultiply:!(s))"),
            (##"<g style="mix-blend-mode:darken"><circle r="9"/><circle r="8"/></g>"##, "!(sDarken:!(ss))"),
            (##"<text y="9" style="mix-blend-mode:darken">a</text>"##, "!(sDarken:!(t))"),
            (##"<g opacity=".5" style="mix-blend-mode:darken"><circle r="9"/><circle r="8"/></g>"##,
                    "!(sDarken:(ss))"),
            (SVGBlendTests.picture, "!(sHue:i)"),
            // A property of CSS, no attribute, in any case, the last one that is one, and not inherited
            (##"<circle r="9" mix-blend-mode="multiply"/>"##, "ss"),
            (##"<circle r="9" style="mix-blend-mode:MULTIPLY"/>"##, "!(sMultiply:s)"),
            (##"<circle r="9" style="mix-blend-mode:multiply;mix-blend-mode:plus-lighter"/>"##, "!(sMultiply:s)"),
            (##"<circle r="9" style="mix-blend-mode:plus-lighter"/>"##, "ss"),
            (##"<style>.a{mix-blend-mode:color-dodge}</style><circle r="9" class="a"/>"##, "!(sColorDodge:s)"),
            (##"<g style="mix-blend-mode:screen"><circle r="9" style="mix-blend-mode:inherit"/></g>"##,
                    "!(sScreen:!(Screen:s))"),
        ]
        for (svg, want) in tests {
            let tree = self.tree(try image(defs + under + svg).paths)
            #expect(tree == want, "\(svg)")
        }
    }

    @Test func theModesAreThoseOfThePDF() throws {
        var modes = Set<String>()
        for (name, mode) in SVGBlend.modes where mode != "Normal" {
            modes.insert(mode)
            let (content, pdf) = try draw(try image(##"<rect width="50" height="50" fill="red"/>"##
                    + ##"<circle r="30" style="mix-blend-mode:"## + name + ##""/>"##))
            // The image is one isolated group, so nothing is blended with the page
            #expect(!content.contains(" gs\n") && count(pdf, "/BM /" + mode + " ") == 1
                    && count(pdf, "/Group << /S /Transparency /CS /DeviceRGB /I true >>") == 1, "\(name): \(content)")
            #expect(name.replacingOccurrences(of: "-", with: "") == mode.lowercased())
        }
        #expect(modes.count == 15)
    }

    @Test func anImageWithoutBlendModesHasNoGroup() throws {
        let (_, pdf) = try draw(try image(
                ##"<g style="isolation:isolate;mix-blend-mode:normal"><circle r="30"/></g>"##))
        #expect(!pdf.contains("/Group") && !pdf.contains("/BM"))
    }

    @Test func whatATileOrAMaskBlendsIsInAGroupOfItsOwn() throws {
        let blended = ##"<rect width="9" height="9" fill="red"/><circle r="5" style="mix-blend-mode:screen"/>"##
        let paths = try image(##"<pattern id="p" width="10" height="10" patternUnits="userSpaceOnUse">"## + blended
                + ##"</pattern><mask id="m">"## + blended + ##"</mask><rect width="50" height="50" fill="url(#p)"/>"##
                + ##"<rect width="50" height="50" mask="url(#m)"/>"##).paths
        try #require(tree(paths) == "s(s)")
        #expect(tree(paths[0].pattern?.tile?.paths ?? []) == "!(sScreen:s)")
        #expect(tree(paths[1].mask ?? []) == "!(sScreen:s)")
    }

    @Test func aMarkerIsNotBlendedButWhatIsInItIs() throws {
        for (marker, want) in [
                (##"<marker id="k" style="mix-blend-mode:screen"><circle r="5"/></marker>"##, "ss"),
                (##"<marker id="k"><circle r="5" style="mix-blend-mode:screen"/></marker>"##, "!(sScreen:s)")] {
            let paths = try image(marker + ##"<path d="M5 5L50 50" stroke="red" marker-end="url(#k)"/>"##).paths
            #expect(tree(paths) == want, "\(marker)")
        }
    }

    // The copies of the groups that are made for a language keep how they are blended.
    @Test func theGroupsChosenForALanguageAreBlended() throws {
        let (_, pdf) = try draw(try image(##"<rect width="50" height="50" fill="red"/>"##
                + ##"<g style="mix-blend-mode:screen"><circle r="9"/><circle r="8" systemLanguage="en"/></g>"##))
        #expect(count(pdf, "/CS /DeviceRGB /I true >>") == 2 && count(pdf, "/BM /Screen ") == 1)
    }

    @Test func aStepOfAFilterBlendsItsLayers() throws {
        let flood = ##"<feFlood flood-color="#e08020" result="a"/>"##
        let shape = ##"<rect x="20" y="20" width="60" height="60" fill="#3080c0" filter="url(#f)"/>"##
        let multiply = ##"<feBlend in="SourceGraphic" in2="a" mode="multiply"/>"##
        let tests: [(String, [BlendMode])] = [
            (flood + multiply, [.NORMAL, .MULTIPLY]),
            (flood + ##"<feBlend in="SourceGraphic" in2="a"/>"##, [.NORMAL, .NORMAL]),
            (flood + ##"<feBlend in="a" in2="SourceGraphic" mode="soft-light"/>"##, [.NORMAL, .SOFT_LIGHT]),
            // Nothing is under it
            (##"<feFlood flood-opacity="0" result="a"/><feBlend in="SourceGraphic" in2="a" mode="overlay"/>"##,
                    [.NORMAL]),
            // In one color, whatever was blended
            (flood + multiply + ##"<feColorMatrix values="0 0 0 0 1 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0"/>"##,
                    [.NORMAL, .NORMAL]),
        ]
        for (steps, want) in tests {
            let modes = try parts(##"<filter id="f" color-interpolation-filters="sRGB">"## + steps
                    + "</filter>" + shape).map { $0.blend }
            #expect(modes == want, "\(steps)")
        }
        // With what the filter draws, not with what is under the element
        let (_, pdf) = try draw(try image(##"<filter id="f" color-interpolation-filters="sRGB">"## + flood + multiply
                + "</filter>" + shape, 300))
        #expect(count(pdf, "/CS /DeviceRGB /I true >>") == 1 && count(pdf, "/BM /Multiply ") == 1)
    }

    @Test func aShadowUnderABlendedElementIsNotCutByIt() throws {
        // The shadow shows through the element that is multiplied with it
        let parts = try self.parts(##"<filter id="f" color-interpolation-filters="sRGB">"##
                + ##"<feFlood flood-color="red" result="a"/><feComposite in="a" "##
                + ##"in2="SourceAlpha" operator="out" result="b"/><feBlend in="SourceGraphic" in2="b" "##
                + ##"mode="multiply"/></filter><rect x="20" y="20" width="60" height="60" filter="url(#f)"/>"##)
        try #require(parts.count == 2)
        #expect(parts[0].cut == .outside && parts[1].blend == .MULTIPLY)
    }

    @Test func pdfA1HasNoBlendModes() throws {
        let (_, pdf) = try draw(try image(##"<rect width="50" height="50" fill="red"/>"##
                + ##"<circle r="30" style="mix-blend-mode:screen"/>"##
                + ##"<g style="mix-blend-mode:hue"><circle r="9"/><circle r="8"/></g>"##), Compliance.PDF_A_1A)
        #expect(!pdf.contains("/BM") && !pdf.contains("/Transparency"))
    }

    // The content in as many elements that are blended.
    private func nested(_ open: String, _ content: String, _ levels: Int) -> String {
        return String(repeating: open, count: levels) + content + String(repeating: "</g>", count: levels)
    }

    @Test func deepAndManyBlendModesAreReadInTime() throws {
        let g = ##"<g style="mix-blend-mode:multiply;isolation:isolate" opacity=".9">"##
        let clock = ContinuousClock()
        let start = clock.now
        for svg in [
                nested(g, String(repeating: ##"<path d="M0 0L9 9 9 0" style="mix-blend-mode:screen"/>"##,
                        count: 20000), 40),
                String(repeating: g + ##"<path d="M0 0L9 9 9 0"/><path d="M0 0L9 9"/></g>"##, count: 20000)] {
            let memory = MemoryPDF()
            try image(svg, 10).drawOn(Page(memory.pdf, Letter.PORTRAIT))
            try memory.pdf.complete()
        }
        #expect(clock.now - start < .seconds(60))
    }

    // A secondary thread of Apple's has a stack of 512 KB, and an overflow kills the
    // process.
    @Test func blendModesInBlendModesAreDrawnOnASmallStack() throws {
        let finished = DispatchSemaphore(value: 0)
        nonisolated(unsafe) var failures = [String]()
        let shapes = ##"<rect width="9" height="9"/><circle r="5" style="mix-blend-mode:screen"/>"##
        let filter = ##"<filter id="f"><feFlood flood-color="red" result="a"/>"##
                + ##"<feBlend in="SourceGraphic" in2="a" mode="multiply"/></filter>"##
        let mask = ##"<mask id="m"><rect width="9" height="9" fill="#fff"/></mask>"##
        let svgs = [
            nested(##"<g style="mix-blend-mode:multiply">"##, shapes, 45),
            nested(##"<g style="mix-blend-mode:multiply" opacity=".9">"##, shapes, 45),
            filter + nested(##"<g style="mix-blend-mode:multiply" filter="url(#f)">"##, shapes, 45),
            filter + mask + nested(##"<g style="mix-blend-mode:multiply" filter="url(#f)" mask="url(#m)">"##,
                    shapes, 45),
        ]
        let thread = Thread {
            for svg in svgs {
                do {
                    _ = try self.draw(try self.image(svg))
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
}   // End of SVGBlendTests.swift
