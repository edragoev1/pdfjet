/**
 * VariableFontTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

/// The instances of variable fonts: the same bytes as Go's InstanceFont, whose instances match fontTools'; the
/// kerning, metrics, names and tables of an instance; a PDF drawn with two; what is refused; and the instances a
/// VariableFont keeps.
@Suite struct VariableFontTests {
    // IBM Plex Sans, Google Fonts' variable .ttf, wght 100 to 700, wdth 75 to 100, with avar, MVAR and GPOS
    // variations (SIL Open Font License 1.1)
    static let font = "tests/fonts/IBMPlexSans-Variable.ttf"

    private func variableFont() throws -> [UInt8] {
        return Array(try Data(contentsOf: URL(fileURLWithPath: TestSupport.path(VariableFontTests.font))))
    }

    private func instance(_ axes: [String: Float]) throws -> [UInt8] {
        return try VariableFont.instanceFont(try variableFont(), axes: axes)
    }

    private func fnv(_ bytes: [UInt8]) -> UInt64 {
        var hash: UInt64 = 0xcbf29ce484222325
        for b in bytes {
            hash = (hash ^ UInt64(b)) &* 0x100000001b3
        }
        return hash
    }

    // The table of the tag in a font
    private func table(_ font: [UInt8], _ tag: String) throws -> VFData? {
        return try VFShape.readTables(font)[vfTag(tag)].map { VFData(font, $0.0, $0.1 - $0.0) }
    }

    private func message(_ error: Error) -> String {
        return (error as? PDFjetError)?.message ?? "\(error)"
    }

    @Test
    func theBytesOfGo() throws {
        // FNV-1a of Go's instances, of the same font and values; at wght 100 the font's rvrn swaps the
        // fraction slash and the naira and won signs
        let cases: [([String: Float], UInt64, Int)] = [
            (["wght": 350], 0x2c0b8f855c019283, 320492),
            (["wght": 550, "wdth": 87.5], 0x2d1d3dec195f5b08, 320396),
            (["wght": 100], 0x109469223de26d02, 331780),
            ([:], 0x6a6f289795f7ae43, 320484),
        ]
        for (axes, hash, size) in cases {
            let font = try instance(axes)
            #expect(fnv(font) == hash, "\(axes)")
            #expect(font.count == size, "\(axes)")
        }
    }

    @Test
    func aValueOutsideTheAxisIsItsNearestEnd() throws {
        #expect(try instance(["wght": 50]) == instance(["wght": 100]))
    }

    @Test
    func theKerningIsThatOfTheInstance() throws {
        // T and o, glyphs 49 and 18: -65 at the default, -61 at wght 550 and wdth 87.5
        let cases: [([String: Float], Int)] = [([:], -65), (["wght": 550, "wdth": 87.5], -61)]
        for (axes, kern) in cases {
            let font = try Font(MemoryPDF().pdf, try instance(axes))
            // The pairs read first, as Go's glyphKerning reads them
            #expect(font.kernTables?.readTables(font).glyphPair(49, 18) == kern, "\(axes)")
        }
    }

    @Test
    func theMetricsOfMVARAndTheClasses() throws {
        let os2 = try #require(try table(try instance(["wght": 350]), "OS/2"))
        #expect(try os2.u16(4) == 350, "usWeightClass")
        #expect(try os2.i16(86) == 514, "sxHeight, 516 at the default")
        let narrow = try #require(try table(try instance(["wdth": 87.5]), "OS/2"))
        #expect(try narrow.u16(6) == 4, "usWidthClass")
    }

    @Test
    func theVariationsAndTheHintingLeftOut() throws {
        let font = try instance(["wght": 350])
        for tag in vfDropFromInstance {
            #expect(try table(font, vfTagString(tag)) == nil, "\(vfTagString(tag))")
        }
    }

    @Test
    func thePostScriptName() throws {
        let cases: [([String: Float], String)] = [
            (["wght": 350], "IBMPlexSansRoman_350wght"),
            (["wght": 550, "wdth": 87.5], "IBMPlexSansRoman_550wght_87.5wdth"),
            (["wght": 700], "IBMPlexSans-Bold"), // A named instance
            ([:], "IBMPlexSans-Regular"),
        ]
        for (axes, name) in cases {
            #expect(try Font(MemoryPDF().pdf, try instance(axes)).getName() == name)
        }
    }

    @Test
    func numbersAsGoWritesThem() {
        #expect(vfShortest(350) == "350")
        #expect(vfShortest(87.5) == "87.5")
        #expect(vfShortest(0.00001) == "0.00001")
        #expect(vfShortest(-12.25) == "-12.25")
        #expect(vfShortest(1e21) == "1000000000000000000000")
        #expect(vfShortest(0) == "0")
    }

    @Test
    func aFontOfTheKeptInstanceLeavesItAsItWas() throws {
        // newFont gives Font the kept bytes: a PDF drawn with it must not
        // change them for the next
        let vf = try VariableFont(try variableFont())
        let memory = MemoryPDF()
        let page = Page(memory.pdf, Letter.PORTRAIT)
        let light = try vf.newFont(memory.pdf, axes: ["wght": 350])
        TextLine(light, "Weight 350, Hamburg").setLocation(50, 50).drawOn(page)
        try memory.pdf.complete()
        #expect(try vf.instance(["wght": 350]) == (try instance(["wght": 350])))
    }

    @Test
    func twoInstancesDrawTextInAPDF() throws {
        let memory = MemoryPDF()
        let page = Page(memory.pdf, Letter.PORTRAIT)
        let light = try Font(memory.pdf, try instance(["wght": 350]))
        let regular = try Font(memory.pdf, try instance([:]))
        TextLine(light, "Weight 350, a little lighter").setLocation(50, 50).drawOn(page)
        TextLine(regular, "Weight 400, the default").setLocation(50, 80).drawOn(page)
        try memory.pdf.complete()
        let pdf = String(decoding: memory.bytes, as: UTF8.self)
        for name in ["+IBMPlexSansRoman_350wght", "+IBMPlexSans-Regular"] {
            #expect(pdf.contains(name), "no font \(name) in the PDF")
        }
        #expect(light.stringWidth(12, "Hamburg") < regular.stringWidth(12, "Hamburg"))
    }

    @Test
    func refusals() throws {
        let font = try variableFont()
        #expect(throws: (any Error).self) { try VariableFont.instanceFont(font, axes: ["wdht": 90]) }
        do {
            _ = try VariableFont.instanceFont(font, axes: ["wdht": 90])
        } catch {
            #expect(message(error).contains("no axis wdht: its axes are wght, wdth"), "\(error)")
        }
        do {
            _ = try VariableFont.instanceFont(font, axes: ["wght": .nan])
            Issue.record("NaN made an instance")
        } catch {
            #expect(message(error).contains("not a number"), "\(error)")
        }
        let staticFont = try TestSupport.fontBytes("tests/fonts/IBMPlexSans-Regular.ttf")
        do {
            _ = try VariableFont.instanceFont(staticFont, axes: ["wght": 350])
            Issue.record("a static font made an instance")
        } catch {
            #expect(message(error).contains("not a variable font: it has no fvar table"), "\(error)")
        }
        #expect(throws: (any Error).self) { try VariableFont.instanceFont(Array("not a font".utf8), axes: [:]) }
        do {
            _ = try VariableFont.instanceFont(Array(font[0..<30000]), axes: [:])
            Issue.record("a font cut short made an instance")
        } catch {
            #expect(message(error).contains("Invalid variable font"), "\(error)")
        }
    }

    @Test
    func aCompositeGlyphInItselfRefused() throws {
        var font = try variableFont()
        let tables = try VFShape.readTables(font)
        let loca = try #require(tables[vfTag("loca")]).0
        let glyf = try #require(tables[vfTag("glyf")]).0
        let u16 = { (at: Int) -> Int in Int(font[at]) << 8 | Int(font[at + 1]) }
        var gid = 0
        while true {
            let start = glyf + 2 * u16(loca + 2 * gid)
            let end = glyf + 2 * u16(loca + 2 * gid + 2)
            if end > start && Int16(bitPattern: UInt16(u16(start))) < 0 {
                font[start + 12] = UInt8(gid >> 8) // Its first component: itself
                font[start + 13] = UInt8(gid & 0xFF)
                break
            }
            gid += 1
        }
        do {
            _ = try VariableFont.instanceFont(font, axes: [:])
            Issue.record("glyph \(gid) in itself made an instance")
        } catch {
            #expect(message(error).contains("nested too deep, or in a loop"), "\(error)")
        }
    }

    @Test
    func anyBytesRefusedOrMadeNeverATrap() throws {
        // Bytes of the font changed here and there, as a fuzzer would: each an instance or an error
        let font = try variableFont()
        var seed: UInt64 = 0x9e3779b97f4a7c15
        for _ in 0..<200 {
            var bad = font
            for _ in 0..<8 {
                seed ^= seed << 13
                seed ^= seed >> 7
                seed ^= seed << 17
                bad[Int(seed % UInt64(bad.count))] = UInt8(truncatingIfNeeded: seed >> 32)
            }
            _ = try? VariableFont.instanceFont(bad, axes: ["wght": 350])
        }
    }

    @Test
    func aVariableFontMakesTheSameInstances() throws {
        let vf = try VariableFont(try variableFont())
        let cases: [[String: Float]] = [["wght": 350], ["wght": 550, "wdth": 87.5], [:]]
        for axes in cases {
            #expect(try vf.instance(axes) == instance(axes), "\(axes)")
        }
        #expect(try vf.newFont(MemoryPDF().pdf, axes: ["wght": 350]).getName() == "IBMPlexSansRoman_350wght")
    }

    @Test
    func anInstanceKeptForRepeatedUse() throws {
        let vf = try VariableFont(try variableFont())
        let first = try vf.instance(["wght": 350])
        #expect(vf.cached == first.count)
        #expect(try vf.instance(["wght": 350]) == first)
        #expect(vf.cached == first.count, "made once")
        // By the value in the axis's range: 50 is 100
        let thin = try vf.instance(["wght": 100])
        let cached = vf.cached
        #expect(try vf.instance(["wght": 50]) == thin)
        #expect(vf.cached == cached, "50 kept as 100")
    }

    @Test
    func fourMegabytesKeptTheOnesUsedLast() throws {
        let vf = try VariableFont(try variableFont())
        _ = try vf.instance(["wght": 100])
        for i in 0..<20 {
            _ = try vf.instance(["wght": 130 + 30 * Float(i)])
            _ = try vf.instance(["wght": 100]) // Used, so kept
        }
        #expect(vf.cached <= 4 << 20 && vf.cached >= 10 * 320_000, "\(vf.cached)")
        let cached = vf.cached
        _ = try vf.instance(["wght": 100])
        #expect(vf.cached == cached, "the one used last let go")
        let w130 = try vf.instance(["wght": 130]) // Let go long ago: made again, and kept
        #expect(vf.cached <= 4 << 20)
        #expect(w130 == (try instance(["wght": 130])))
    }

    // setCacheSize: 0 keeps none, a smaller size lets go of the ones used least recently, and a size larger than
    // 4 MB keeps more than 4 MB
    @Test
    func theSizeOfTheCacheSet() throws {
        let vf = try VariableFont(try variableFont())
        _ = try vf.instance(["wght": 120])
        _ = try vf.instance(["wght": 140])
        let last = try vf.instance(["wght": 160])
        #expect(vf.setCacheSize(last.count) === vf)
        #expect(vf.cachedCount == 1 && vf.cached == last.count)
        _ = try vf.instance(["wght": 160])
        #expect(vf.cached == last.count, "the one used last kept")
        vf.setCacheSize(0)
        _ = try vf.instance(["wght": 200])
        #expect(vf.cachedCount == 0 && vf.cached == 0)
        vf.setCacheSize(-5)
        _ = try vf.instance(["wght": 200])
        #expect(vf.cachedCount == 0)
        vf.setCacheSize(64 << 20)
        for w in stride(from: Float(100), through: 700, by: 25) {
            _ = try vf.instance(["wght": w])
        }
        #expect(vf.cachedCount == 25 && vf.cached > VariableFont.cacheBytes, "\(vf.cached)")
    }

    @Test
    func manyThreadsOneVariableFont() async throws {
        let vf = try VariableFont(try variableFont())
        let made = try await withThrowingTaskGroup(of: (Int, [UInt8]).self) { group in
            for i in 0..<8 {
                group.addTask { (i, try vf.instance(["wght": 300 + 50 * Float(i % 3)])) }
            }
            var made: [(Int, [UInt8])] = []
            for try await result in group {
                made.append(result)
            }
            return made
        }
        for (i, bytes) in made {
            #expect(bytes == (try instance(["wght": 300 + 50 * Float(i % 3)])))
        }
    }

    @Test
    func theAxes() throws {
        let vf = try VariableFont(try variableFont())
        #expect(vf.axes() == [FontAxis(tag: "wght", min: 100, defaultValue: 400, max: 700),
                              FontAxis(tag: "wdth", min: 75, defaultValue: 100, max: 100)])
        #expect(throws: (any Error).self) { try VariableFont(Array("not a font".utf8)) }
        do {
            _ = try vf.instance(["opsz": 12])
            Issue.record("an axis the font has not")
        } catch {
            #expect(message(error).contains("no axis opsz"), "\(error)")
        }
    }
}
