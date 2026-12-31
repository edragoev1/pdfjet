/**
 * CoreFontFilesTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

/// The standard fonts, drawn in Arimo, Tinos, Cousine and PDFjetSymbols, embedded.
@Suite struct CoreFontFilesTests {
    // The twelve standard fonts of text, with the font each is drawn in and the
    // sum of the widths of the characters U+0020 to U+007E in the standard
    // font, from its Adobe Font Metrics file.
    private let coreFonts: [(font: Int, name: String, width: Float)] = [
        (CoreFont.HELVETICA, "Arimo-Regular", 50058),
        (CoreFont.HELVETICA_BOLD, "Arimo-Bold", 52367),
        (CoreFont.HELVETICA_OBLIQUE, "Arimo-Italic", 50058),
        (CoreFont.HELVETICA_BOLD_OBLIQUE, "Arimo-BoldItalic", 52367),
        (CoreFont.TIMES_ROMAN, "Tinos-Regular", 48458),
        (CoreFont.TIMES_BOLD, "Tinos-Bold", 50845),
        (CoreFont.TIMES_ITALIC, "Tinos-Italic", 47816),
        (CoreFont.TIMES_BOLD_ITALIC, "Tinos-BoldItalic", 48863),
        (CoreFont.COURIER, "Cousine-Regular", 57000),
        (CoreFont.COURIER_BOLD, "Cousine-Bold", 57000),
        (CoreFont.COURIER_OBLIQUE, "Cousine-Italic", 57000),
        (CoreFont.COURIER_BOLD_OBLIQUE, "Cousine-BoldItalic", 57000),
    ]

    private func count(_ text: String, _ part: String) -> Int {
        return text.components(separatedBy: part).count - 1
    }

    @Test func coreFontsAreDrawnInEmbeddedFontsAsWide() throws {
        let memory = MemoryPDF(Compliance.PDF_A_3A_UA_1)
        memory.pdf.setTitle("Test")
        let page = Page(memory.pdf, Letter.PORTRAIT)
        let ascii = String(String.UnicodeScalarView((0x20...0x7E).map { Unicode.Scalar(UInt8($0)) }))
        for (i, c) in coreFonts.enumerated() {
            let core = try CoreFont(c.font)
            let name = core.name!
            let font = try Font(memory.pdf, c.font)
            #expect(font.getName() == c.name, "\(name) is drawn in \(font.getName())")
            // Each width is rounded to its own units per em, 1000 and 2048
            TestSupport.expectNear(c.width, font.stringWidth(1000, ascii), 10, "\(name): the width")
            // The measures up and down are those of the standard font exactly
            #expect(font.getAscent(1000) == Float(core.bBoxURy!), "\(name): the ascent")
            #expect(font.getDescent(1000) == -Float(core.bBoxLLy!), "\(name): the descent")
            #expect(font.getLineGap(1000) == 0, "\(name): the line gap")
            #expect(font.getUnderlineThickness(1000) == Float(core.underlineThickness!), "\(name): the underline")
            TextLine(font, "Hamburg").setLocation(50, Float(50 + 20 * i)).drawOn(page)
        }
        try memory.pdf.complete()
        let raw = TestSupport.latin1(memory.bytes)
        #expect(count(raw, "/Subtype /CIDFontType0C") == 12)
        #expect(!raw.contains("/Type1\n"), "a font is not embedded")
    }

    // A program that makes a font for each text has one font in its PDF, and
    // each of the fonts keeps its own size, kerning and ligatures.
    @Test func coreFontsOfOneNameAreOneFontOfThePDF() throws {
        let memory = MemoryPDF()
        let page = Page(memory.pdf, Letter.PORTRAIT)
        let first = TestSupport.helvetica(memory.pdf).setSize(20).setKernPairs(true)
        first.setLigatures(true)
        for i in 0..<30 {
            let font = TestSupport.helvetica(memory.pdf)
            try #require(font.getSize() == 12 && !font.kernPairs && !font.ligaturesOn
                    && font.objNumber == first.objNumber, "a new font is not as a new font is")
            TextLine(font, String(Unicode.Scalar(UInt8(0x41 + i % 26))))
                    .setLocation(50, Float(50 + 20 * i)).drawOn(page)
        }
        #expect(first.getSize() == 20 && first.kernPairs, "the first font was changed")
        try memory.pdf.complete()
        #expect(count(TestSupport.latin1(memory.bytes), "/Subtype /CIDFontType0C") == 1)
    }

    // Each page of an existing PDF that Helvetica is added to has it, embedded
    // once, with the glyphs of the text of all the pages.
    @Test func aCoreFontAddedToThePagesOfAnExistingPDFIsEmbeddedOnce() throws {
        let old = MemoryPDF()
        for _ in 0..<3 {
            let page = Page(old.pdf, Letter.PORTRAIT)
            TextLine(try TestSupport.plexSans(old.pdf), "Old").setLocation(50, 50).drawOn(page)
        }
        try old.pdf.complete()
        let memory = MemoryPDF()
        var objects = try TestSupport.read(old.bytes)
        for (i, obj) in memory.pdf.getPageObjects(from: objects).enumerated() {
            let page = Page(memory.pdf, obj)
            let font = try page.addResource(CoreFont.HELVETICA, &objects)
            TextLine(font, "New \(i + 1)").setLocation(50, 90).drawOn(page)
            page.complete(&objects)
        }
        try memory.pdf.addObjects(objects)
        try memory.pdf.complete()
        let fonts = try TestSupport.read(memory.bytes).filter {
            $0.getValue("/Type") == "/Font" && $0.getValue("/Subtype") == "/Type0"
                    && $0.getValue("/BaseFont").hasSuffix("+Arimo-Regular")
        }
        #expect(fonts.count == 1, "\(fonts.count) fonts of Helvetica, not 1")
    }

    // The page's own font of the name stays, and the font added is drawn with a
    // name of its own, whether the page's fonts are in it or in an object.
    @Test func aStandardFontIsAddedToAPageThatHasOneOfItsName() throws {
        for (coreFont, id) in [(CoreFont.HELVETICA, "HELVETICA"), (CoreFont.SYMBOL, "SYMBOL")] {
            for fonts in ["<< /" + id + " 4 0 R >>", "5 0 R"] {
                var objects = try TestSupport.read(TestSupport.pdfWithObjects([
                    "<< /Type /Catalog /Pages 2 0 R >>",
                    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font " + fonts + " >> >>",
                    "<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>",
                    "<< /" + id + " 4 0 R >>",
                ]))
                let memory = MemoryPDF()
                let pageObj = memory.pdf.getPageObjects(from: objects)[0]
                let page = Page(memory.pdf, pageObj)
                let font = try page.addResource(coreFont, &objects)
                page.addResource(font, &objects)
                TextLine(font, "abc").setLocation(50, 50).drawOn(page)
                let content = TestSupport.content(page)
                #expect(content.contains("/" + id + "_2 12 Tf"), "\(id) \(fonts): \(content)")
                let dict = (fonts == "5 0 R" ? objects[4] : pageObj).dict.joined(separator: " ")
                #expect(count(dict, "/\(id)_2 \(font.objNumber) 0 R") == 1, "\(dict)")
                #expect(count(dict, "/\(id) 4 0 R") == 1, "\(dict)")
                // The font again is the same font, with the same name
                let again = try page.addResource(coreFont, &objects)
                #expect(again.fontID == font.fontID && again.objNumber == font.objNumber)
            }
        }
    }

    // Symbol and ZapfDingbats are drawn in the fonts of PDFjetSymbols: the codes a
    // text of them is written in give the glyphs of the characters, as wide as in
    // the Adobe Font Metrics files, and so do the characters, and both copy as them.
    @Test func symbolAndZapfDingbatsAreDrawnInEmbeddedFonts() throws {
        let symbolWidth = [631, 549, 549, 250, 549, 549, 250, 713, 603, 713].reduce(0, +)
        let dingbatsWidth = [755, 846, 278, 390, 788, 788, 918].reduce(0, +)
        let texts: [(font: Int, name: String, text: String, characters: String, width: Int)] = [
            (CoreFont.SYMBOL, "PDFjetSymbols-Regular", "abc \u{b4}\u{b8}\u{d7}\u{d8}\u{ad}\u{e5}", "αβχ ×÷⋅¬↑∑", symbolWidth),
            // × ÷ ¬ are codes of other characters
            (CoreFont.SYMBOL, "PDFjetSymbols-Regular", "αβχ ⋅↑∑", "αβχ ⋅↑∑", symbolWidth - 549 - 549 - 713),
            (CoreFont.ZAPF_DINGBATS, "PDFjetSymbols-Dingbats", "34 \u{80}\u{ad}\u{ac}\u{fe}", "✓✔ ❨②①➾", dingbatsWidth),
            (CoreFont.ZAPF_DINGBATS, "PDFjetSymbols-Dingbats", "✓✔ ❨②①➾", "✓✔ ❨②①➾", dingbatsWidth),
        ]
        for c in texts {
            let core = try CoreFont(c.font)
            let memory = MemoryPDF(Compliance.PDF_A_3A_UA_1)
            memory.pdf.setTitle("Test")
            let font = try Font(memory.pdf, c.font)
            #expect(font.getName() == c.name)
            TestSupport.expectNear(Float(c.width), font.stringWidth(1000, c.text), 0.01, "\(c.text)")
            #expect(font.getAscent(1000) == Float(core.bBoxURy!))
            #expect(font.getDescent(1000) == -Float(core.bBoxLLy!))
            #expect(font.getFitChars(c.text, font.stringWidth(c.text)) == c.text.unicodeScalars.count)
            let page = Page(memory.pdf, Letter.PORTRAIT)
            TextLine(font, c.text).setLocation(50, 50).drawOn(page)
            try Stamp(memory.pdf).setSize(100, 50).drawText(font, 12, 5, 20, c.text).complete()
            let content = TestSupport.content(page)
            #expect(!content.contains("/ActualText") && !content.contains("<0000"), "\(content)")
            try memory.pdf.complete()
            let values = try FontTests().toUnicodeValues(TestSupport.read(memory.bytes))
            for scalar in c.characters.unicodeScalars {
                #expect(values.contains(String(format: "%04X", scalar.value)), "\(c.text) does not copy as \(scalar)")
            }
            #expect(!TestSupport.latin1(memory.bytes).contains("/Type1\n"), "a font is not embedded")
        }
    }

    // Every code of the two fonts has a character that the font has.
    @Test func everyCodeOfSymbolAndZapfDingbatsHasAGlyph() throws {
        for coreFont in [CoreFont.SYMBOL, CoreFont.ZAPF_DINGBATS] {
            let font = try Font(MemoryPDF().pdf, coreFont)
            let codes = try #require(CoreFontFiles.codes[CoreFont(coreFont).name!])
            #expect(codes.count == 224)
            for (i, scalar) in codes.enumerated() {
                #expect(!font.lacks(Int(scalar.value)) && font.hasGlyph(32 + i), "the code \(32 + i)")
            }
        }
    }
}
