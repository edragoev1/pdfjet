/**
 * LigatureTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

@Suite struct LigatureTests {
    private let serifFont = "tests/fonts/SourceSerif4-Regular.ttf"
    private let plexFont = "tests/fonts/IBMPlexSans-Regular.otf"

    // Returns the glyphs the text is drawn with, its ligatures drawn, or the
    // glyphs of its characters when it has none.
    private func ligatedGIDs(_ font: Font, _ text: String) -> [Int] {
        if let glyphs = font.ligatedText(text) {
            return glyphs.map { $0.gid }
        }
        return text.unicodeScalars.map { font.drawnGlyph(Int($0.value)) }.filter { $0 >= 0 }
    }

    // The glyphs of hb-shape --features=-kern,-calt,-clig,-ccmp,-locl,-mark,
    // -mkmk,-rlig,-dlig,-rclt: HarfBuzz with the liga feature alone
    @Test func ligaturesAsHarfBuzzDrawsThem() throws {
        let pdf = TestSupport.newPDF()
        let serif = try Font(pdf, TestSupport.open(serifFont)).setLigatures(true)
        let plex = try Font(pdf, TestSupport.open(plexFont)).setLigatures(true)
        let cases: [(Font, String, [Int])] = [
            (serif, "office affluent fjord", [42, 422, 30, 32, 1, 28, 424, 48, 32, 41, 47, 1, 418, 42, 45, 31]),
            (serif, "fifty-fifth flight", [417, 420, 52, 502, 417, 420, 35, 1, 419, 36, 34, 35, 47]),
            (serif, "Afterward", [2, 420, 32, 45, 50, 28, 45, 31]),
            (serif, "ffl ffi ff fi fl ft fj", [424, 1, 422, 1, 421, 1, 417, 1, 419, 1, 420, 1, 418]),
            (plex, "office fifty", [18, 7, 194, 4, 6, 993, 194, 7, 23, 28]),
        ]
        for (font, text, want) in cases {
            #expect(ligatedGIDs(font, text) == want, "\(text)")
        }
    }

    // Off unless turned on, and off again: the text drawn with the glyphs of
    // its characters
    @Test func ligaturesOffByDefault() throws {
        let pdf = TestSupport.newPDF()
        let font = try Font(pdf, TestSupport.open(serifFont))
        #expect(font.ligatedText("office") == nil, "ligatures drawn without setLigatures(true)")
        font.setLigatures(true)
        #expect(font.ligatedText("office") != nil, "no ligature with setLigatures(true)")
        font.setLigatures(false)
        #expect(font.ligatedText("office") == nil, "ligatures drawn after setLigatures(false)")
    }

    // A character not drawn, as a soft hyphen, ends the run of a ligature, and
    // so do the letters of other scripts; marks are drawn as shaping places
    // them
    @Test func ligaturesWhereTheyAreNot() throws {
        let pdf = TestSupport.newPDF()
        let font = try Font(pdf, TestSupport.open(serifFont)).setLigatures(true)
        let breakers: Set<UInt32> = [0x00AD, 0x200C, 0x0301]
        for text in ["of\u{00AD}fice", "f\u{200C}i", "fi\u{0301}", "abc", ""] {
            let scalars = Array(text.unicodeScalars)
            for g in font.ligatedText(text) ?? [] where g.end - g.start > 1 {
                let inside = scalars[g.start..<g.end]
                #expect(!inside.contains { breakers.contains($0.value) }, "\(text): a ligature over a breaker")
            }
        }
        // The soft hyphen: f, then fi
        #expect(ligatedGIDs(font, "of\u{00AD}fice") == [42, 33, 417, 30, 32])
    }

    // stringWidth and getFitChars measure the text as it is drawn: the
    // ligature's advance, not its letters'
    @Test func ligaturesMeasured() throws {
        let pdf = TestSupport.newPDF()
        let font = try Font(pdf, TestSupport.open(serifFont))
        font.setSize(10)
        let without = font.stringWidth(10, "office")
        font.setLigatures(true)
        let with = font.stringWidth(10, "office")
        let glyphs = try #require(font.ligatedText("office"))
        let units = glyphs.reduce(0) { $0 + font.glyphAdvance($1.gid) }
        #expect(with == Float(units) * 10 / Float(font.unitsPerEm))
        #expect(with != without, "the same width with ligatures as without")
        // "office" fits whole in its width; in the room of "o" and part of the
        // ffi, only "o"
        #expect(font.getFitChars("office", with) == 6)
        let o = font.stringWidth(10, "o")
        #expect(font.getFitChars("office", o + 0.5) == 1, "the ffi fits whole or not")
        // In no room nothing fits, a soft hyphen before a ligature either, as
        // without ligatures
        #expect(font.getFitChars("\u{00AD}office", -1) == 0, "fit in no room")
        let ffi = font.stringWidth(10, "offi")
        #expect(font.getFitChars("office", ffi) == 4)
    }

    // Kerned with the letters around it as the font kerns its glyph
    @Test func ligaturesKerned() throws {
        let pdf = TestSupport.newPDF()
        let font = try Font(pdf, TestSupport.open(serifFont)).setLigatures(true).setKernPairs(true)
        font.setSize(10)
        let glyphs = try #require(font.ligatedText("Toffi"))
        let want = Float(font.ligatedAdvance(glyphs)) * 10 / Float(font.unitsPerEm)
        #expect(font.stringWidth(10, "Toffi") == want)
        let k = try #require(font.kernTables).readTables(font)
        #expect(font.glyphKerning(glyphs[0].gid, glyphs[1].gid) == k.pair(glyphs[0].gid, glyphs[1].gid),
                "the ligature's glyph not kerned as the font kerns it")
    }

    // The glyph of a ligature is copied as its letters, through the ToUnicode
    // map, and one drawn for other text than its first is in a span of its
    // own text
    @Test func ligaturesCopiedAsTheirLetters() throws {
        let memory = MemoryPDF()
        let font = try Font(memory.pdf, TestSupport.open(serifFont)).setLigatures(true)
        font.setSize(12)
        let page = Page(memory.pdf, Letter.PORTRAIT)
        TextLine(font, "office affluent \u{FB01} fifty").setLocation(50, 50).drawOn(page)
        try memory.pdf.complete()
        var streams = ""
        for obj in try TestSupport.read(memory.bytes) {
            streams += TestSupport.latin1(obj.getData())
        }
        streams = streams.lowercased()
        for want in ["<01a6> <006600660069>", "<01a8> <00660066006c>", "<01a1> <fb01>"] {
            #expect(streams.contains(want), "no \(want) in the ToUnicode map")
        }
        // The glyphs of the ligatures that begin with f, in glyph order, so
        // that the map is the same each time: ft, ffi, ffl
        let ft = streams.range(of: "<01a4>")?.lowerBound
        let ffi = streams.range(of: "<01a6>")?.lowerBound
        let ffl = streams.range(of: "<01a8>")?.lowerBound
        #expect(ft != nil && ffi != nil && ffl != nil && ft! < ffi! && ffi! < ffl!,
                "the map not in the order of the characters, then of the glyphs")
        // U+FB01 was drawn first with the glyph of fi, which is copied as it:
        // the fi of fifty is in a span of its own text
        #expect(streams.contains("/actualtext <feff00660069>"), "no span of fi")
    }

    // Returns a GSUB table of one liga lookup of LigatureSubst subtables, each
    // of a ligature of its first glyph and its components.
    private func gsubTable(_ subtables: [[Int]]) -> [UInt8] {
        var b = [UInt8]()
        func u16(_ v: Int) {
            b.append(UInt8((v >> 8) & 0xFF))
            b.append(UInt8(v & 0xFF))
        }
        func tag(_ t: String) {
            b += Array(t.utf8)
        }
        u16(1); u16(0); u16(10); u16(30); u16(44)  // Version, ScriptList, FeatureList, LookupList
        u16(1); tag("DFLT")                         // ScriptList at 10
        u16(8); u16(4); u16(0)                      // Its Script at 18, its default LangSys at 22
        u16(0); u16(0xFFFF); u16(1); u16(0)         // LangSys: feature 0
        u16(1); tag("liga")                         // FeatureList at 30
        u16(8); u16(0); u16(1); u16(0)              // Its Feature at 38: lookup 0
        u16(1); u16(4)                              // LookupList at 44, its Lookup at 48
        u16(4); u16(0); u16(subtables.count)        // Type 4
        var at = 6 + 2*subtables.count
        for s in subtables {
            u16(at)
            at += 22 + 2*(s.count - 2)
        }
        for s in subtables {    // First glyph, ligature glyph, components after the first
            u16(1); u16(8); u16(1); u16(14)         // Format 1, coverage at 8, one set at 14
            u16(1); u16(1); u16(s[0])               // Coverage: the first glyph
            u16(1); u16(4)                          // The set: one ligature, at 4
            u16(s[1]); u16(s.count - 1)             // The ligature glyph, its components
            for c in s[2...] {
                u16(c)
            }
        }
        return b
    }

    // A lookup tries its subtables in their order until one applies: fi in
    // the first and ffi in the second, both are read, fi first
    @Test func ligaturesOfTwoSubtables() throws {
        let gsub = gsubTable([[1, 10, 2], [1, 11, 1, 2]])   // f=1, i=2: fi=10, ffi=11
        let l = try #require(Ligatures.of(GPOS.of(gsub, 0, gsub.count, 20, false))).readTables()
        try #require(l.lookups.count == 1)
        let got = l.lookups[0][1] ?? []
        #expect(got.count == 2 && got[0].glyph == 10 && got[1].glyph == 11 && got[1].components == [1, 2],
                "the ligatures of f: \(got)")
    }

    // The glyph of a ligature past the glyphs of the character map, where
    // fonts often put them, is copied as its letters too
    @Test func ligaturesPastTheCharacterMap() throws {
        let memory = MemoryPDF()
        let font = try Font(memory.pdf, TestSupport.open(serifFont)).setLigatures(true)
        font.setSize(12)
        font.unicodeOf = Array(font.unicodeOf.prefix(400))  // The ligatures are glyphs 417 to 425
        TextLine(font, "office").setLocation(50, 50).drawOn(Page(memory.pdf, Letter.PORTRAIT))
        try memory.pdf.complete()
        var streams = ""
        for obj in try TestSupport.read(memory.bytes) {
            streams += TestSupport.latin1(obj.getData())
        }
        #expect(streams.lowercased().contains("<01a6> <006600660069>"),
                "the ffi past the character map not in the ToUnicode map")
    }

    // U+FB01 drawn after "fi" was drawn as the ligature's glyph is drawn in a
    // span of its own: the glyph copies as the letters it was first drawn
    // for, and every "fi" before is not copied as U+FB01 (review of 11
    // December 2026)
    @Test func ligaturesTheirFormDrawnAfterThem() throws {
        let memory = MemoryPDF()
        let font = try Font(memory.pdf, TestSupport.open(plexFont)).setLigatures(true)
        let page = Page(memory.pdf, Letter.PORTRAIT)
        TextLine(font, "final figure").setLocation(50, 100).drawOn(page)
        TextLine(font, "\u{FB01}").setLocation(50, 200).drawOn(page)
        try memory.pdf.complete()
        var text = ""
        for obj in try TestSupport.read(memory.bytes) {
            text += TestSupport.latin1(obj.getData())
        }
        #expect(text.contains("<00c2> <00660069>"), "the glyph of fi not copied as f, i")
        #expect(text.contains("/Span <</ActualText <FEFFFB01>>> BDC"), "U+FB01 not drawn in a span of its own")
    }

    // A generator of the same numbers on every run, SplitMix64
    private struct Numbers {
        var state: UInt64

        mutating func next(_ below: Int) -> Int {
            state &+= 0x9E37_79B9_7F4A_7C15
            var z = state
            z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
            z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
            z ^= z >> 31
            return Int(z % UInt64(below))
        }
    }

    // With ligatures on, TextBlock and BigTable measure a line a word at a
    // time, by runs, when no ligature takes in the space: the same lines, to
    // the bit, as the line measured whole again for each word, which the space
    // taken in makes them do. Random paragraphs of words with and without
    // ligatures, kerned and not, at widths where a word decides by a hair.
    @Test func ligaturesMeasuredByRunsAsWhole() throws {
        let pieces = ["office", "ff", "fi", "fl", "ffi", "ffl", "ft", "fj", "AV", "To", "Wa", "y.", "f", "i",
                "word", "Ünïcödé", "Ж", "€12.50", "a", "W", "—", "\u{AD}fi", "f\u{AD}f", "supercalifragilistic", "",
                "e\u{301}", "f\u{200C}i", "f\u{200B}i"]
        var numbers = Numbers(state: 925)
        for file in [serifFont, plexFont] {
            for kern in [true, false] {
                let pdf = TestSupport.newPDF()
                let font = try Font(pdf, TestSupport.open(file)).setKernPairs(kern).setLigatures(true)
                font.setSize(9.5)
                try #require(font.measuresByRuns(), "\(file): not measured by runs with ligatures")
                var samples = [(text: String, width: Float)]()
                for _ in 0..<1500 {
                    var words = [String]()
                    for _ in 0..<(1 + numbers.next(30)) {
                        words.append(pieces[numbers.next(pieces.count)] + pieces[numbers.next(pieces.count)])
                    }
                    let text = words.joined(separator: " ")
                    var width: Float = 0
                    let scalars = Array(text.unicodeScalars)
                    if !scalars.isEmpty {
                        var start = String.UnicodeScalarView()
                        start.append(contentsOf: scalars[..<(1 + numbers.next(scalars.count))])
                        width = font.stringWidth(9.5, String(start))
                    }
                    if numbers.next(3) == 0 {
                        width = Float(20 + numbers.next(300))
                    }
                    samples.append((text, width))
                }
                let lines = { () -> [String] in
                    var all = [String]()
                    for s in samples {
                        let block = TextBlock(font, s.text).setFontSize(9.5).setWidth(s.width)
                        for line in block.getTextLines() {
                            all.append(line.getText() ?? "")
                        }
                        let measure = BigTable.TextMeasure(font: font, fallback: nil)
                        let wrapped = BigTable.wrapText(s.text, measure, s.width)
                        all.append("|")
                        all.append("\(wrapped)")
                    }
                    return all
                }
                let byRuns = lines()
                // The space taken in by a ligature, though none is drawn of it
                let space = font.drawnGlyph(0x20)
                let l = try #require(font.ligatureTables).readTables()
                if space >> 6 >= l.parts.count {
                    l.parts += [UInt64](repeating: 0, count: (space >> 6) + 1 - l.parts.count)
                }
                l.parts[space >> 6] |= 1 << UInt64(space & 63)
                try #require(!font.measuresByRuns(), "measured by runs with the space taken in")
                let whole = lines()
                try #require(byRuns.count == whole.count,
                        "\(file) kern \(kern): \(byRuns.count) lines by runs, \(whole.count) whole")
                for i in 0..<whole.count where byRuns[i] != whole[i] {
                    Issue.record("\(file) kern \(kern) line \(i):\n by runs \(byRuns[i])\n whole   \(whole[i])")
                    return
                }
            }
        }
    }
}
