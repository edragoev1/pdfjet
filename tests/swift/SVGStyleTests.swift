/**
 * SVGStyleTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

// The rules of the style sheets of the SVG images, and the opacity of groups.
@Suite struct SVGStyleTests {
    private static let overlap = "<rect width=\"50\" height=\"50\"/>"
            + "<rect x=\"25\" width=\"50\" height=\"50\" fill=\"red\"/>"

    // Draws the SVG at 0, 0 on a Letter page and returns the page's content and
    // the PDF, uncompressed.
    private func pdf(_ svg: String, _ compliance: Compliance = Compliance.PDF_1_7) throws -> (String, String) {
        let memory = MemoryPDF(compliance)
        memory.pdf.setCompression(false)
        memory.pdf.setTitle("Styles")
        let page = Page(memory.pdf, Letter.PORTRAIT)
        let svgImage = try SVGImage(stream: InputStream(data: Data(svg.utf8)))
        _ = svgImage.setAltDescription("Styles")
        _ = svgImage.setLocation(0, 0)
        _ = svgImage.drawOn(page)
        let content = TestSupport.content(page)
        try memory.pdf.complete()
        return (content, TestSupport.latin1(memory.bytes))
    }

    // pdf for an image of 100 by 100 with the content.
    private func opacityPDF(_ svg: String, _ compliance: Compliance = Compliance.PDF_1_7) throws -> (String, String) {
        return try pdf("<svg width=\"100\" height=\"100\">" + svg + "</svg>", compliance)
    }

    private func draw(_ svg: String) throws -> String {
        return try pdf(svg).0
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

    // Returns the fill of the rect of class b and id i, in a g of class a, in an
    // svg, after the style.
    private func styledFill(_ style: String) throws -> String {
        let content = try draw("<svg width=\"10\" height=\"10\"><style>" + style + "</style><g class=\"a\"><g>"
                + "<rect id=\"i\" class=\"b c\" width=\"5\" height=\"5\" fill=\"blue\"/></g></g></svg>")
        return content.components(separatedBy: " rg\n")[0]
    }

    @Test func selectorsOfNamesIdsAndClasses() throws {
        for selector in ["rect", "*", "#i", ".b", "rect.b", "rect#i.c.b", "*.c", "g rect", ".a .b",
                ".a>g>.b", ".a > g > rect", "svg g>rect", "svg > .a rect", "g > g rect", "g g .b", "\n svg\t#i ",
                "circle, .b", ":is(.x, .y), rect", "/* a */rect", ".a > * > .b"] {
            #expect(try styledFill(selector + "{fill:red}") == "1 0 0", "\(selector)")
        }
        for selector in ["circle", ".a", "#b", ".a > .b", "svg > rect", "g > g > g > rect", "rect g",
                ".b.a", "rect#x", "Rect", "", ">", "g >", "> rect", "g > > rect", "rect:hover", "rect::before", "[id]",
                "g + rect", "g ~ rect", ".", "#", ":is(.a, .b, .c)", "rect.", "..b", "rect*", "svg > svg g rect"] {
            #expect(try styledFill(selector + "{fill:red}") == "0 0 1", "\(selector)")
        }
    }

    @Test func theMostSpecificRuleWins() throws {
        let red = "{fill:red}"
        let lime = "{fill:lime}"
        for (first, second) in [("#i", ".b.c"), (".b", "svg g g rect"), (".b", "rect"), ("rect.b", ".b"),
                (".a .b", ".b"), ("g rect", "rect"), ("rect", "*"), ("#i.b", "#i")] {
            for style in [first + red + second + lime, second + lime + first + red] {
                #expect(try styledFill(style) == "1 0 0", "\(style)")
            }
        }
        // The last of two as specific as each other
        #expect(try styledFill(".c" + lime + ".b" + red) == "1 0 0")
    }

    @Test func atRulesAreLeftOut() throws {
        for style in [
                "@media (prefers-color-scheme: dark) { .b{fill:lime} rect{fill:lime} #i{fill:lime} } rect{fill:red}",
                "@import url(a.css); rect{fill:red}",
                "@charset 'utf-8';@namespace svg url(x);rect{fill:red}",
                "@font-face { font-family: a; src: url(b) } rect{fill:red}",
                "rect{fill:red} @media print { rect{fill:lime}",
                "rect{fill:red"] {
            #expect(try styledFill(style) == "1 0 0", "\(style)")
        }
    }

    @Test func aRuleIsForTheElementsBeforeItAndForStops() throws {
        var content = try draw("<svg width=\"10\" height=\"10\"><rect width=\"5\" height=\"5\"/>"
                + "<style>rect{fill:red}</style></svg>")
        #expect(content.hasPrefix("1 0 0 rg\n"), "\(content)")
        let (_, gradient) = try pdf("<svg width=\"10\" height=\"10\">"
                + "<style>.x{stop-color:red} #g > .y{stop-color:lime}</style><linearGradient id=\"g\">"
                + "<stop class=\"x\"/><stop offset=\"1\" class=\"y\" stop-color=\"blue\"/></linearGradient>"
                + "<rect width=\"5\" height=\"5\" fill=\"url(#g)\"/></svg>")
        #expect(gradient.contains("/C0 [ 1 0 0 ] /C1 [ 0 1 0 ]"), "the rules are not for the stops")
        // An element drawn again is in the elements of the file, not in the use
        content = try draw("<svg width=\"10\" height=\"10\"><style>.u rect{fill:red} .d rect{stroke:blue}</style>"
                + "<g class=\"d\"><rect id=\"r\" width=\"5\" height=\"5\"/></g>"
                + "<g class=\"u\"><use href=\"#r\"/></g></svg>")
        #expect(!content.contains("1 0 0 rg") && count(content, "h\nS\n") == 2, "\(content)")
    }

    @Test func aValueOfMoreThan4096BytesIsLeftOut() throws {
        for (id, inRule, inAttribute) in [
                (String(repeating: "x", count: 4086), "1 0 0", "1 0 0"),
                (String(repeating: "x", count: 4087), "0 0 1", "0 0 0"),
                (String(repeating: "\u{e9}", count: 2043), "1 0 0", "1 0 0"),
                (String(repeating: "\u{e9}", count: 2043) + "x", "0 0 1", "0 0 0")] {
            let value = "url(#" + id + ") red"
            #expect(try styledFill("rect{fill:" + value + "}") == inRule)
            for attribute in ["fill=\"" + value + "\"", "style=\"fill:" + value + "\""] {
                let content = try draw("<svg width=\"10\" height=\"10\"><rect width=\"5\" height=\"5\" "
                        + attribute + "/></svg>")
                #expect(content.components(separatedBy: " rg\n")[0] == inAttribute)
            }
        }
    }

    @Test func longValuesAreReadInLittleTime() throws {
        let rects = String(repeating: "<rect/>", count: 20000)
        let limit = Duration.seconds(30)    // A debug build, with other tests at the same time
        let time = try shortestTime(limit) {
            for declaration in ["fill:" + String(repeating: "a() ", count: 250000),
                    "stroke-dasharray:" + String(repeating: "1 ", count: 500000),
                    "font:" + String(repeating: "1 ", count: 500000)] {
                let svg = "<svg><style>rect{" + declaration + "}</style>" + rects + "</svg>"
                _ = try SVGImage(stream: InputStream(data: Data(svg.utf8)))
            }
        }
        #expect(time < limit, "it took \(time)")
        // Many that are not too long count as more declarations
        let rule = "rect{fill:" + String(repeating: "a() ", count: 1000) + "}"
        let svg = "<svg><style>" + String(repeating: rule, count: 40) + "</style>" + rects + "</svg>"
        let error = #expect(throws: PDFjetError.self) {
            _ = try SVGImage(stream: InputStream(data: Data(svg.utf8)))
        }
        #expect(error?.message.contains("applies more than 5000000 declarations") == true, "\(error?.message ?? "")")
    }

    @Test func theComparisonsAreLimited() throws {
        let svg = "<svg><style>" + String(repeating: "g g g g g g g g g g rect,", count: 3000) + "x{fill:red}</style>"
                + String(repeating: "<g>", count: 40) + String(repeating: "<rect/>", count: 3000)
                + String(repeating: "</g>", count: 40) + "</svg>"
        let limit = Duration.seconds(30)    // A debug build, with other tests at the same time, takes 9
        let time = shortestTime(limit) {
            let error = #expect(throws: PDFjetError.self) {
                _ = try SVGImage(stream: InputStream(data: Data(svg.utf8)))
            }
            #expect(error?.message.contains("compared with its elements more than 50000000 times") == true,
                    "\(error?.message ?? "")")
        }
        #expect(time < limit, "it took \(time)")
    }

    @Test func theDeclarationsAreLimited() throws {
        let svg = "<svg viewBox=\"0 0 10 10\"><style>" + String(repeating: ".a{fill:red}", count: 2300) + "</style>"
                + String(repeating: "<g class=\"a\"/>", count: 2300) + "</svg>"
        let error = #expect(throws: PDFjetError.self) {
            _ = try SVGImage(stream: InputStream(data: Data(svg.utf8)))
        }
        #expect(error?.message.contains("applies more than 5000000 declarations") == true, "\(error?.message ?? "")")
    }

    // An element of many classes is read in linear time.
    @Test func anElementOfManyClassesIsRead() throws {
        let classes = (0..<50000).map { "c\($0)" }.joined(separator: " ")
        let svg = "<svg viewBox=\"0 0 10 10\"><style>.c1{fill:red}</style><path class=\"" + classes
                + "\" d=\"M0 0L5 5\"/></svg>"
        let limit = Duration.seconds(5)
        let time = try shortestTime(limit) {
            _ = try SVGImage(stream: InputStream(data: Data(svg.utf8)))
        }
        #expect(time < limit, "it took \(time)")
    }

    @Test func opacityOfAGroupFadesItAsOne() throws {
        let (content, pdf) = try opacityPDF("<g opacity=\"0.5\">" + SVGStyleTests.overlap + "</g>")
        let forms = self.forms(pdf)
        try #require(forms.count == 1)
        #expect(!forms[0].contains(" gs\n") && forms[0].contains("1 0 0 rg\n"), "\(forms)")
        #expect(count(content, " gs\n") == 1 && count(content, " Do\n") == 1 && !content.contains(" rg\n")
                && !pdf.contains("/SMask") && pdf.contains("/ca 0.5"), "\(content)")
    }

    @Test func opacityOfOneShapeIsItsOwn() throws {
        let (content, pdf) = try opacityPDF("<g opacity=\"0.5\"><g opacity=\"0.5\">"
                + "<rect width=\"50\" height=\"50\" stroke=\"red\"/><path d=\"M0 0\" fill=\"none\"/></g></g>")
        #expect(forms(pdf).isEmpty && pdf.contains("/ca 0.25") && count(content, " gs\n") == 1, "\(content)")
    }

    @Test func opacityAndMaskAreOneGroup() throws {
        let (content, pdf) = try opacityPDF("<mask id=\"m\"><rect width=\"60\" height=\"60\" fill=\"white\"/></mask>"
                + "<g opacity=\"0.5\"><g mask=\"url(#m)\" opacity=\"0.5\">" + SVGStyleTests.overlap + "</g></g>")
        #expect(forms(pdf).count == 2 && count(content, " gs\n") == 2 && pdf.contains("/ca 0.25"), "\(content)")
    }

    @Test func opacityOfGroupsInGroupsAndOfNone() throws {
        let (_, pdf) = try opacityPDF("<g opacity=\"0.5\"><g opacity=\"0.8\">" + SVGStyleTests.overlap
                + "</g><circle r=\"9\"/></g>")
        let forms = self.forms(pdf)
        #expect(forms.count == 2 && count(forms[1], " Do\n") == 1 && count(forms[1], " gs\n") == 1, "\(forms)")
        for opacity in ["0", "0%"] {
            let (content, _) = try opacityPDF("<g opacity=\"" + opacity + "\">" + SVGStyleTests.overlap + "</g>")
            #expect(content == "")
        }
    }

    @Test func opacityFadesTheMarkersOfAPathWithIt() throws {
        let (_, pdf) = try opacityPDF("<marker id=\"k\"><rect width=\"3\" height=\"3\" fill=\"red\"/></marker>"
                + "<path d=\"M10 10L50 50\" stroke=\"blue\" marker-end=\"url(#k)\" opacity=\"0.5\"/>")
        let forms = self.forms(pdf)
        #expect(forms.count == 1 && forms[0].contains("1 0 0 rg\n") && pdf.contains("/ca 0.5"), "\(forms)")
    }

    @Test func opacityOfAGroupIsNotDrawnInPDFA1() throws {
        let (content, pdf) = try opacityPDF("<g opacity=\"0.5\">" + SVGStyleTests.overlap + "</g>",
                Compliance.PDF_A_1B)
        #expect(forms(pdf).isEmpty && !content.contains(" gs\n") && content.contains("1 0 0 rg\n"), "\(content)")
    }

    @Test func opacityOfATextAndOfItsSpans() throws {
        let (_, pdf) = try opacityPDF("<text y=\"20\" opacity=\"0.5\">a<tspan opacity=\"0.5\">b</tspan></text>",
                Compliance.PDF_A_3A_UA_1)
        #expect(pdf.contains("/ca 0.5") && pdf.contains("/ca 0.25") && forms(pdf).isEmpty,
                "the opacities are not those of the text and of its span")
    }

    // The mask it has not is not an empty one, once the languages are chosen,
    // which would hide the group.
    @Test func opacityOfAGroupInALanguageHasNoMask() throws {
        let (_, pdf) = try opacityPDF("<g systemLanguage=\"en\" opacity=\"0.5\">" + SVGStyleTests.overlap + "</g>")
        #expect(forms(pdf).count == 1 && !pdf.contains("/SMask"), "\(forms(pdf).count) forms")
    }

    // The parts of a selector after one that is for no element are not gone
    // through for each element, as they are not counted.
    @Test func aSelectorIsReadUpToThePartThatIsForNoElement() throws {
        let svg = "<svg><style>.x " + String(repeating: "g ", count: 50000) + "rect{fill:red}</style>"
                + String(repeating: "<rect/>", count: 5000) + "</svg>"
        let limit = Duration.seconds(2)
        let time = try shortestTime(limit) {
            _ = try SVGImage(stream: InputStream(data: Data(svg.utf8)))
        }
        #expect(time < limit, "it took \(time)")
    }
}
