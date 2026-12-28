/**
 * SVGTextPathTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

// The texts of the SVG images on a path, a textPath element.
@Suite struct SVGTextPathTests {
    private static let line = ##"<defs><path id="l" d="M20 50 H220"/></defs>"##

    // Returns the letters of the texts of the SVG image drawn, in Helvetica, by
    // their characters, "a", or "a2" for the second a.
    private func letters(_ svg: String) throws -> [String: SVGLetter] {
        let svg = "<svg width=\"300\" height=\"300\">" + svg + "</svg>"
        let svgImage = try SVGImage(stream: InputStream(data: Data(svg.utf8)))
        let memory = MemoryPDF()
        svgImage.setFont(TestSupport.helvetica(memory.pdf))
        svgImage.drawOn(Page(memory.pdf, Letter.PORTRAIT))
        try memory.pdf.complete()
        var letters = [String: SVGLetter]()
        for run in svgImage.paths.flatMap({ $0.text?.runs ?? [] }) {
            if run.curve == nil && !run.text.isEmpty {
                letters[run.text] = SVGLetter(x: Double(run.px), y: Double(run.py))
            }
            for letter in run.letters {
                letters[letters[letter.text] == nil ? letter.text : letter.text + "2"] = letter
            }
        }
        return letters
    }

    private func expectAt(_ name: String, _ letter: SVGLetter?, _ x: Double, _ y: Double, _ degrees: Double,
            sourceLocation: SourceLocation = #_sourceLocation) throws {
        let letter = try #require(letter, "\(name)", sourceLocation: sourceLocation)
        let angle = atan2(letter.sin, letter.cos)*180.0 / Double.pi
        #expect(letter.width > 0.0 || letter.text.isEmpty, "\(name)", sourceLocation: sourceLocation)
        #expect(abs(letter.x - x) <= 0.02 && abs(letter.y - y) <= 0.02 && abs(angle - degrees) <= 0.5,
                "\(name): \(letter), \(angle)", sourceLocation: sourceLocation)
    }

    @Test func aTextPathPlacesTheLettersAlongThePath() throws {
        // A letter of Helvetica of 10 points: a and b are 5.56 wide, c is 5
        let tests: [(String, String, [String: [Double]])] = [
            ("line", ##"<textPath href="#l">abc</textPath>"##,
                    ["a": [20, 50, 0], "b": [25.56, 50, 0], "c": [31.12, 50, 0]]),
            ("startOffset", ##"<textPath href="#l" startOffset="30">a</textPath>"##, ["a": [50, 50, 0]]),
            ("percent", ##"<textPath href="#l" startOffset="25%">a</textPath>"##, ["a": [70, 50, 0]]),
            ("anchor", ##"<textPath href="#l" startOffset="50%" text-anchor="middle">ab</textPath>"##,
                    ["a": [114.44, 50, 0], "b": [120, 50, 0]]),
            ("end", ##"<textPath href="#l">a</textPath>b"##, ["b": [220, 50, 0]]),
            ("tspans", ##"<textPath href="#l">a<tspan x="100" y="7">b</tspan>"##
                    + ##"<tspan dx="4" dy="-6">c</tspan></textPath>"##,
                    ["a": [20, 50, 0], "b": [120, 50, 0], "c": [129.56, 44, 0]]),
            ("side", ##"<textPath href="#l" side="right">a</textPath>"##, ["a": [220, 50, 180]]),
            ("path", ##"<textPath path="M9 9 V99" href="#l">a</textPath>"##, ["a": [9, 9, 90]]),
            ("past the ends", ##"<textPath href="#l" startOffset="-4">ab</textPath>"##
                    + ##"<textPath href="#l" startOffset="196">cd</textPath>"##,
                    ["b": [21.56, 50, 0], "c": [216, 50, 0]]),
            ("marks", "<textPath href=\"#l\">\u{E9} b</textPath>",
                    ["\u{E9}": [20, 50, 0], "b": [28.34, 50, 0]]),
        ]
        for (name, svg, places) in tests {
            let letters = try self.letters(SVGTextPathTests.line + "<text font-size=\"10\">" + svg + "</text>")
            for (letter, at) in places {
                try expectAt(name, letters[letter], at[0], at[1], at[2])
            }
            #expect(name == "end" || letters.count == places.count, "\(name): \(letters)")
        }
        // The x, dx and dy of the text move the text on the path, and its y does not
        var letters = try self.letters(SVGTextPathTests.line + ##"<text font-size="10" x="40" y="9" dx="3" dy="5">"##
                + "\n\t\t" + ##"<textPath href="#l">a</textPath></text>"##)
        try expectAt("text", letters["a"], 63, 55, 0)
        // The transform of the path, its pathLength, and a shape
        letters = try self.letters(##"<rect id="r" x="10" y="10" width="50" height="100" pathLength="30" "##
                + ##"transform="translate(5 0)" fill="none"/><text font-size="10">"##
                + ##"<textPath href="#r" startOffset="6">a</textPath></text>"##)
        try expectAt("shape", letters["a"], 65, 20, 90)
    }

    @Test func aTextPathTurnsTheLettersOnACurve() throws {
        // A half circle of a radius of 100, from its left to its right
        let arc = ##"<path id="c" fill="none" d="M50 150 A100 100 0 0 1 250 150"/><text font-size="10">"##
        var letters = try self.letters(arc
                + ##"<textPath href="#c" startOffset="50%" text-anchor="middle">a</textPath></text>"##)
        try expectAt("top", letters["a"], 147.22, 50, 0)
        letters = try self.letters(arc
                + ##"<textPath href="#c" startOffset="78.54" text-anchor="middle">a</textPath></text>"##)
        let half = 2.0.squareRoot() / 2.0
        try expectAt("eighth", letters["a"], 150.0 - 100.0*half - 2.78*half, 150.0 - 100.0*half + 2.78*half, -45)
    }

    @Test func aTextPathOfNoPathIsNotDrawn() throws {
        for svg in [
            ##"<textPath href="#none">a</textPath>"##, "<textPath>a</textPath>",
            ##"<textPath path="M9 9">a</textPath>"##, ##"<textPath href="#t">a</textPath>"##,
            ##"<textPath href="#l"><textPath href="#l">a</textPath></textPath>"##,
        ] {
            let letters = try self.letters(SVGTextPathTests.line + ##"<text id="t" font-size="10">"## + svg + "</text>")
            #expect(letters.isEmpty, "\(svg): \(letters)")
        }
    }

    // Draws an image of 100 by 100 with the content and returns the page's content
    // and the PDF, uncompressed.
    private func draw(_ svg: String) throws -> (String, String) {
        let memory = MemoryPDF()
        memory.pdf.setCompression(false)
        let page = Page(memory.pdf, Letter.PORTRAIT)
        let svg = "<svg width=\"100\" height=\"100\">" + svg + "</svg>"
        try SVGImage(stream: InputStream(data: Data(svg.utf8))).drawOn(page)
        let content = TestSupport.content(page)
        try memory.pdf.complete()
        return (content, TestSupport.latin1(memory.bytes))
    }

    @Test func aTextPathIsTextInOneTextObject() throws {
        func count(_ text: String, _ of: String) -> Int {
            return text.components(separatedBy: of).count - 1
        }
        let (content, _) = try draw(
                ##"<text font-size="10" fill="red"><textPath path="M20 50 V200">ab</textPath></text>"##)
        #expect(count(content, "BT\n") == 1 && count(content, "0 -1 1 0 20 742 Tm\n") == 1
                && count(content, " Tm\n") == 2, "\(content)")
        // A gradient is across all of it, and a clip path clips with it
        let (_, pdf) = try draw(##"<linearGradient id="g"><stop stop-color="red"/><stop offset="1" "##
                + ##"stop-color="blue"/></linearGradient><clipPath id="c"><text font-size="10">"##
                + ##"<textPath path="M0 90 H90">abc</textPath></text></clipPath>"##
                + ##"<text font-size="10" fill="url(#g)"><textPath path="M20 50 V200">ab</textPath></text>"##
                + ##"<rect width="99" height="99" clip-path="url(#c)"/>"##)
        let forms = pdf.components(separatedBy: "/Subtype /Form").dropFirst()
                .map { $0.components(separatedBy: "\nendstream")[0] }
        #expect(forms.count == 1 && count(forms.first ?? "", " Tm\n") == 2, "\(forms)")
        #expect(count(pdf, "7 Tr\n") == 1 && count(pdf, " Tm\n") == 5)
    }

    @Test func textPathsReadAPathOnce() throws {
        let path = ##"<path id="p" fill="none" d="M0 0"## + String(repeating: " c1 1 2 2 3 0", count: 50000) + ##""/>"##
        let start = Date()
        _ = try letters(path + String(repeating:
                ##"<text font-size="3"><textPath href="#p" startOffset="50%">ab</textPath></text>"##, count: 20000))
        #expect(-start.timeIntervalSinceNow < 60.0)     // In a debug build, beside other tests
    }
}
