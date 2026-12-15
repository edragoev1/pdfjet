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
}
