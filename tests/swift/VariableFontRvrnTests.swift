/*
 * VariableFontRvrnTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

/// The rvrn feature applied to an instance (FontInstancerRvrn.swift): the glyphs Fraunces swaps at each value of
/// its axes, as src/varrvrn_test.go has them, and the same bytes as Go's instances.
@Suite struct VariableFontRvrnTests {
    // Fraunces, Google Fonts' variable .ttf, opsz 9 to 144, wght 100 to 900, SOFT 0 to 100, WONK 0 to 1: its wonky
    // h, m, n, s and & (glyphs 37, 43, 45, 51, 60) become upright ones (38, 44, 46, 52, 61) when WONK is under 0.5,
    // and at its smallest optical sizes whatever WONK is
    static let fraunces = "tests/fonts/Fraunces-Variable.ttf"
    static let frauncesItalic = "tests/fonts/Fraunces-Italic-Variable.ttf"

    private func instance(_ path: String, _ axes: [String: Float]) throws -> [UInt8] {
        let font = Array(try Data(contentsOf: URL(fileURLWithPath: TestSupport.path(path))))
        return try VariableFont.instanceFont(font, axes: axes)
    }

    private func glyph(_ font: [UInt8], _ c: Character) throws -> Int {
        return try Font(MemoryPDF().pdf, font).unicodeToGID[Int(c.unicodeScalars.first!.value)]
    }

    private func fnv(_ bytes: [UInt8]) -> UInt64 {
        var hash: UInt64 = 0xcbf29ce484222325
        for b in bytes {
            hash = (hash ^ UInt64(b)) &* 0x100000001b3
        }
        return hash
    }

    @Test
    func theGlyphsOfTheAxes() throws {
        let wonky = [37, 43, 45, 51, 60, 29]
        let upright = [38, 44, 46, 52, 61, 29]
        let cases: [([String: Float], [Int])] = [
            (["opsz": 72, "wght": 400, "WONK": 0], upright),
            (["opsz": 72, "wght": 400, "WONK": 0.4], upright),
            (["opsz": 72, "wght": 400, "WONK": 0.6], wonky),
            (["opsz": 72, "wght": 400, "WONK": 1], wonky),
            (["opsz": 72, "wght": 400], wonky),
            (["opsz": 9, "wght": 400], upright),
            (["opsz": 9, "wght": 900], upright),
            (["opsz": 144, "wght": 100], wonky),
            (["opsz": 144, "WONK": 0], upright),
        ]
        for (axes, want) in cases {
            let font = try instance(VariableFontRvrnTests.fraunces, axes)
            for (i, c) in "hmns&a".enumerated() {
                #expect(try glyph(font, c) == want[i], "\(axes) \(c)")
            }
        }
        #expect(try glyph(try instance(VariableFontRvrnTests.fraunces, ["WONK": 0]), "ñ") == 583) // 577 when wonky
    }

    @Test
    func theBytesOfGo() throws {
        // FNV-1a of Go's instances, of the same fonts and values
        let cases: [(String, [String: Float], UInt64, Int)] = [
            (VariableFontRvrnTests.fraunces, ["opsz": 72, "wght": 400, "WONK": 0], 0x1ed1a6718b7a53c6, 89668),
            (VariableFontRvrnTests.fraunces, ["opsz": 72, "wght": 400, "WONK": 1], 0x4d971d4beba6dec0, 80556),
            (VariableFontRvrnTests.frauncesItalic, ["opsz": 9, "wght": 300], 0xee402c7bf3b3e49d, 113844),
        ]
        for (path, axes, hash, size) in cases {
            let font = try instance(path, axes)
            #expect(fnv(font) == hash, "\(path) \(axes)")
            #expect(font.count == size, "\(path) \(axes)")
        }
    }

    @Test
    func theCmapStaysWhereRvrnSwapsNothing() throws {
        let font = Array(try Data(contentsOf: URL(fileURLWithPath: TestSupport.path(VariableFontRvrnTests.fraunces))))
        let instance = try instance(VariableFontRvrnTests.fraunces, ["opsz": 72, "wght": 400, "WONK": 1])
        let a = try VFShape.readTables(font)[vfTag("cmap")].map { Array(font[$0.0..<$0.1]) }
        let b = try VFShape.readTables(instance)[vfTag("cmap")].map { Array(instance[$0.0..<$0.1]) }
        #expect(a != nil && a == b)
    }

    // A cmap of format 12 whose 20,000 groups each map U+0020 to U+10FFFF, a font made to be read for hours, is read
    // once: each group maps only the characters past those of the groups before it, as src/varrvrn_test.go
    @Test
    func aCmapOfRepeatedGroupsIsReadOnce() throws {
        let groups = 20000
        var cmap: [UInt8] = []
        for v in [0, 1, 3, 10] {
            u16(&cmap, v)
        }
        u32(&cmap, 12)
        u16(&cmap, 12)
        u16(&cmap, 0)
        u32(&cmap, 16 + 12 * groups)
        u32(&cmap, 0)
        u32(&cmap, groups)
        for _ in 0..<groups {
            u32(&cmap, 0x20)
            u32(&cmap, 0x10FFFF)
            u32(&cmap, 0)
        }
        let path = TestSupport.path(VariableFontRvrnTests.fraunces)
        let font = withCmap(Array(try Data(contentsOf: URL(fileURLWithPath: path))), cmap)
        let start = Date()
        _ = try VariableFont.instanceFont(font, axes: ["WONK": 0])
        let took = Date().timeIntervalSince(start)
        #expect(took < 10, "the instance took \(took) s")
    }

    // A GSUB whose rvrn feature names 32,000 lookups, each of a subtable that covers every glyph, which would pass
    // over 65,535 glyphs 32,000 times, has its rvrn left out: more work than its size allows
    @Test
    func anRvrnOfTooManyLookupsIsLeftOut() throws {
        let lookups = 32000 // as many as the 16-bit offsets of the lookup list reach
        let featureList = 12
        let feature = featureList + 8
        let lookupList = feature + 4 + 2 * lookups
        let lookup = lookupList + 2 + 2 * lookups
        let subtable = lookup + 8
        let coverage = subtable + 6
        var gsub: [UInt8] = []
        for v in [1, 0, 10, featureList, lookupList, 0, 1] {
            u16(&gsub, v)
        }
        gsub += Array("rvrn".utf8)
        u16(&gsub, feature - featureList)
        u16(&gsub, 0)
        u16(&gsub, lookups)
        for i in 0..<lookups {
            u16(&gsub, i)
        }
        u16(&gsub, lookups)
        for _ in 0..<lookups {
            u16(&gsub, lookup - lookupList) // every lookup the same
        }
        for v in [1, 0, 1, subtable - lookup, 1, coverage - subtable, 1, 2, 1, 0, 0xFFFF, 0] {
            u16(&gsub, v)
        }
        let start = Date()
        #expect(throws: PDFjetError.self) {
            _ = try rvrnSubstitutions(VFData(gsub), [], 0xFFFF)
        }
        let took = Date().timeIntervalSince(start)
        #expect(took < 10, "rvrn took \(took) s")
    }

    private func u16(_ b: inout [UInt8], _ v: Int) {
        b.append(UInt8(truncatingIfNeeded: v >> 8))
        b.append(UInt8(truncatingIfNeeded: v))
    }

    private func u32(_ b: inout [UInt8], _ v: Int) {
        u16(&b, v >> 16 & 0xFFFF)
        u16(&b, v & 0xFFFF)
    }

    // The font with its cmap table pointed at the table given, appended at its end
    private func withCmap(_ font: [UInt8], _ cmap: [UInt8]) -> [UInt8] {
        var b = font
        while b.count % 4 != 0 {
            b.append(0)
        }
        let at = b.count
        b += cmap
        let n = Int(b[4]) << 8 | Int(b[5])
        for i in 0..<n {
            let r = 12 + 16 * i
            if b[r..<r + 4].elementsEqual("cmap".utf8) {
                for k in 0..<4 {
                    b[r + 8 + k] = UInt8(truncatingIfNeeded: at >> (24 - 8 * k))
                    b[r + 12 + k] = UInt8(truncatingIfNeeded: cmap.count >> (24 - 8 * k))
                }
            }
        }
        return b
    }
}
