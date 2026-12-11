/**
 * VariableFontCFF2Tests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

/// The instances of variable fonts of CFF2 outlines: the same bytes as Go's InstanceFont, whose instances match
/// fontTools'; the tables of an instance; a PDF drawn with two; what is refused; each operator of a charstring,
/// the charstring written again, blends, subroutines, bounds and real numbers.
@Suite struct VariableFontCFF2Tests {
    // Source Sans 3 Italic, Adobe's variable .otf, of the axis wght 200..900, with avar, HVAR, MVAR and GPOS
    // variations (SIL Open Font License 1.1)
    static let font = "tests/fonts/SourceSans3VF-Italic.otf"

    private func variableFont() throws -> [UInt8] {
        return try TestSupport.fontBytes(VariableFontCFF2Tests.font)
    }

    private func table(_ font: [UInt8], _ tag: String) throws -> VFData? {
        return try VFShape.readTables(font)[vfTag(tag)].map { VFData(font, $0.0, $0.1 - $0.0) }
    }

    private func message(_ error: Error) -> String {
        return (error as? PDFjetError)?.message ?? "\(error)"
    }

    private func hex(_ bytes: [UInt8]) -> String {
        return bytes.map { String(format: "%02x", $0) }.joined()
    }

    private func contains(_ bytes: [UInt8], _ text: String) -> Bool {
        let needle = Array(text.utf8)
        if needle.count > bytes.count {
            return false
        }
        for i in 0...(bytes.count - needle.count) where bytes[i] == needle[0] {
            if Array(bytes[i..<(i + needle.count)]) == needle {
                return true
            }
        }
        return false
    }

    // The SHA-256 of the instances, Go's: whose every outline has the operators of fontTools 4.69's at the same
    // coordinates and points no more than 0.5 from its, and whose every advance width is its
    @Test
    func theBytesOfGo() throws {
        let font = try variableFont()
        let cases: [(Float, String)] = [
            (200, "2edbf06af5aeb46ae2ff465b8955be4d4c69175e4e0bea46599b1a16d7f29b40"),
            (250, "9624e0a2c1fd90a300292ed89cddce1a4b6f5ee5dd0838e8307f68c3440bfdbb"),
            (650, "a18aaef67f4fb45aaaebf136aaa9f06f1c38dcc7da46f1dacb0f53fcf1e185e7"),
            (900, "82662e09073b6ebb337eb48d6777cf04bfc2f8af85a1f2501a7f6d6316491d27"),
        ]
        for (weight, sha256) in cases {
            let instance = try VariableFont.instanceFont(font, axes: ["wght": weight])
            #expect(hex(Cryptography.sha256(instance)) == sha256, "wght \(weight)")
        }
    }

    @Test
    func theTables() throws {
        let instance = try VariableFont.instanceFont(try variableFont(), axes: ["wght": 650])
        for tag in ["CFF ", "head", "hhea", "hmtx", "maxp", "cmap", "name", "OS/2", "post", "GPOS"] {
            #expect(try table(instance, tag) != nil, "no \(tag) table")
        }
        for tag in ["CFF2", "fvar", "avar", "HVAR", "MVAR", "STAT", "BASE"] {
            #expect(try table(instance, tag) == nil, "a \(tag) table")
        }
        #expect(contains(instance, "SourceSans3Italic_650wght"), "no PostScript name of the instance")
        // A CID-keyed CFF, the PostScript name in its Name INDEX
        let cff = try #require(try table(instance, "CFF ")).array
        #expect(Array(cff[0..<4]) == [1, 0, 4, 4], "the header of the CFF table")
        #expect(contains(Array(cff[0..<64]), "SourceSans3Italic_650wght"))
        #expect(Array(instance[0..<4]) == Array("OTTO".utf8), "the sfnt version")
        #expect(try #require(try table(instance, "head")).u16(50) == 0, "indexToLocFormat is not 0")
    }

    @Test
    func twoInstancesDrawTextInAPDF() throws {
        let vf = try VariableFont(try variableFont())
        #expect(vf.axes() == [FontAxis(tag: "wght", min: 200, defaultValue: 200, max: 900)])
        let memory = MemoryPDF()
        let page = Page(memory.pdf, Letter.PORTRAIT)
        let light = try vf.newFont(memory.pdf, axes: ["wght": 300])
        let bold = try vf.newFont(memory.pdf, axes: ["wght": 650])
        for (i, font) in [light, bold].enumerated() {
            font.setSize(12)
            TextLine(font, "Hamburgefonstiv").setLocation(50, Float(50 + 20 * i)).drawOn(page)
        }
        try memory.pdf.complete()
        let pdf = memory.bytes
        // 300 is the named instance Light, of the name the font gives it
        for name in ["+SourceSans3VF-LightItalic", "+SourceSans3Italic_650wght", "/FontFile3"] {
            #expect(contains(pdf, name), "no \(name) in the PDF")
        }
        #expect(light.stringWidth(12, "Hamburg") < bold.stringWidth(12, "Hamburg"))
    }

    @Test
    func refusals() throws {
        let font = try variableFont()
        do {
            _ = try VariableFont.instanceFont(font, axes: ["wdth": 90])
            Issue.record("an unknown axis made an instance")
        } catch {
            #expect(message(error).contains("no axis wdth: its axes are wght"), "\(error)")
        }
        // The table cut short: its tables are where they were, the CFF2 table's
        // length in the directory is the bytes it still has
        let cff2 = try #require(try table(font, "CFF2"))
        let cut = Array(font[0..<(font.count - cff2.count / 2)])
        do {
            _ = try VariableFont.instanceFont(cut, axes: [:])
            Issue.record("a font cut short made an instance")
        } catch {
            #expect(message(error).contains("Invalid variable font"), "\(error)")
        }
    }

    @Test
    func anyBytesRefusedOrMadeNeverATrap() throws {
        // Bytes of the CFF2 table changed here and there, as a fuzzer would: each an instance or an error
        let font = try variableFont()
        let tables = try VFShape.readTables(font)
        let (start, end) = try #require(tables[vfTag("CFF2")])
        var seed: UInt64 = 0x9e3779b97f4a7c15
        for round in 0..<100 {
            var bad = font
            for _ in 0..<4 {
                seed ^= seed << 13
                seed ^= seed >> 7
                seed ^= seed << 17
                // Most changes in the first bytes, of the DICTs and the INDEXes
                let span = round % 2 == 0 ? Swift.min(4096, end - start) : end - start
                bad[start + Int(seed % UInt64(span))] = UInt8(truncatingIfNeeded: seed >> 32)
            }
            _ = try? VariableFont.instanceFont(bad, axes: ["wght": 450])
        }
    }

    // A charstring run as the glyph of a CFF2 table of no subroutines, with no blends
    private func outline(_ cs: [UInt8]) throws -> CFF2Glyph {
        let font = CFF2Font(t: VFData(cs), charStrings: [(0, Int64(cs.count))], fds: [CFF2FD()], fdOf: [0])
        return try runOutline(font, 1 << 20)
    }

    // The outline of the glyph 0 of the font, run with the work given
    private func runOutline(_ font: CFF2Font, _ work: Int64) throws -> CFF2Glyph {
        var runner = CFF2Runner(font, work: work)
        return try runner.outline(0)
    }

    // The operands of a charstring
    private func ints(_ values: Int...) -> [UInt8] {
        var b: [UInt8] = []
        for v in values {
            cffAppendInt(&b, Int64(v))
        }
        return b
    }

    // Each operator of the path, its points as the Type 2 charstring format (Technical Note #5177) describes them
    @Test
    func theOperatorsOfACharString() throws {
        let cases: [(String, [UInt8], String, [Int64])] = [
            ("rmoveto rlineto", ints(10, 20) + [21] + ints(5, 0, 0, 5) + [5],
             "MLL", [10, 20, 15, 20, 15, 25]),
            ("hmoveto hlineto", ints(10) + [22] + ints(5, 6, 7) + [6],
             "MLLL", [10, 0, 15, 0, 15, 6, 22, 6]),
            ("vmoveto vlineto", ints(10) + [4] + ints(5, 6) + [7],
             "MLL", [0, 10, 0, 15, 6, 15]),
            ("rrcurveto", ints(0, 0) + [21] + ints(1, 2, 3, 4, 5, 6) + [8],
             "MC", [0, 0, 1, 2, 4, 6, 9, 12]),
            ("hhcurveto of dy1", ints(0, 0) + [21] + ints(7, 1, 2, 3, 4) + [27],
             "MC", [0, 0, 1, 7, 3, 10, 7, 10]),
            ("vvcurveto of dx1", ints(0, 0) + [21] + ints(7, 1, 2, 3, 4) + [26],
             "MC", [0, 0, 7, 1, 9, 4, 9, 8]),
            ("hvcurveto, the last of dyf", ints(0, 0) + [21] + ints(1, 2, 3, 4, 5, 6, 7, 8, 9) + [31],
             "MCC", [0, 0, 1, 0, 3, 3, 3, 7, 3, 12, 9, 19, 17, 28]),
            ("vhcurveto", ints(0, 0) + [21] + ints(1, 2, 3, 4) + [30],
             "MC", [0, 0, 0, 1, 2, 4, 6, 4]),
            ("rcurveline", ints(0, 0) + [21] + ints(1, 2, 3, 4, 5, 6, 7, 8) + [24],
             "MCL", [0, 0, 1, 2, 4, 6, 9, 12, 16, 20]),
            ("rlinecurve", ints(0, 0) + [21] + ints(7, 8, 1, 2, 3, 4, 5, 6) + [25],
             "MLC", [0, 0, 7, 8, 8, 10, 11, 14, 16, 20]),
            ("flex", ints(0, 0) + [21] + ints(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 50) + [12, 35],
             "MCC", [0, 0, 1, 2, 4, 6, 9, 12, 16, 20, 25, 30, 36, 42]),
            ("hflex", ints(0, 0) + [21] + ints(1, 2, 3, 4, 5, 6, 7) + [12, 34],
             "MCC", [0, 0, 1, 0, 3, 3, 7, 3, 12, 3, 18, 0, 25, 0]),
            ("hflex1", ints(0, 0) + [21] + ints(1, 2, 3, 4, 5, 6, 7, 8, 9) + [12, 36],
             "MCC", [0, 0, 1, 2, 4, 6, 9, 6, 15, 6, 22, 14, 31, 0]),
            ("flex1, dx the larger", ints(0, 0) + [21] + ints(10, 1, 10, 1, 10, 1, 10, -1, 10, -1, 10) + [12, 37],
             "MCC", [0, 0, 10, 1, 20, 2, 30, 3, 40, 2, 50, 1, 60, 0]),
            ("flex1, dy the larger", ints(0, 0) + [21] + ints(1, 10, 1, 10, 1, 10, -1, 10, -1, 10, 10) + [12, 37],
             "MCC", [0, 0, 1, 10, 2, 20, 3, 30, 2, 40, 1, 50, 0, 60]),
            ("a line with no moveto starts at 0, 0", ints(5, 5) + [5], "ML", [0, 0, 5, 5]),
            ("stems and a hintmask of their bytes", ints(1, 2, 3, 4) + [1] + ints(5, 6) + [19, 0xff] +
             ints(10, 20) + [21], "M", [10, 20]),
            ("a fixed number, 16.16", [255, 0, 2, 0x80, 0] + ints(0) + [21], "M", [3, 0]),
        ]
        for (name, cs, ops, points) in cases {
            let g = try outline(cs)
            #expect(String(decoding: g.ops, as: UTF8.self) == ops && g.points == points,
                    "\(name): \(String(decoding: g.ops, as: UTF8.self)) \(g.points)")
        }
    }

    // The charstring written again: the width, each moveto, and its lines and curves under one operator, at most
    // 48 operands to it
    @Test
    func theCharStringWritten() {
        let g = CFF2Glyph(ops: Array("MLLCM".utf8), points: [10, 20, 15, 20, 15, 25, 16, 26, 17, 27, 18, 28, 0, 0])
        let want = ints(500, 10, 20) + [21] + ints(5, 0, 0, 5) + [5] + ints(1, 1, 1, 1, 1, 1) + [8] +
            ints(-18, -28) + [21, 14]
        var got: [UInt8] = []
        g.appendCharString(&got, 500)
        #expect(got == want)
        var long = CFF2Glyph(ops: Array("M".utf8), points: [0, 0])
        for i in 0..<30 {
            long.ops.append(UInt8(ascii: "L"))
            long.points += [Int64(i + 1), 0]
        }
        var cs: [UInt8] = []
        long.appendCharString(&cs, 0)
        #expect(cs.filter { $0 == 5 }.count == 2, "30 lines in two rlinetos, of 24 and 6")
    }

    @Test
    func theBlend() throws {
        var runner = CFF2Runner(CFF2Font(t: VFData([])), work: 1 << 20)
        runner.scalars = [0.5, 0.25]
        // Two values, 100 and 200, the deltas of 100 (10, 40) and of 200 (-20, 8)
        runner.stack = [7, 100, 200, 10, 40, -20, 8, 2]
        try runner.blend()
        #expect(runner.stack == [7, 115, 192])
    }

    @Test
    func subroutinesAndTheirLimits() throws {
        // A global subroutine 0, number -107 with the bias of 107, that moves
        let subr = ints(10, 20) + [21]
        let cs = ints(-107) + [29]
        let data = cs + subr
        var font = CFF2Font(t: VFData(data), charStrings: [(0, Int64(cs.count))],
                            globalSubrs: [(Int64(cs.count), Int64(data.count))], fds: [CFF2FD()], fdOf: [0])
        let g = try runOutline(font, 1 << 20)
        #expect(String(decoding: g.ops, as: UTF8.self) == "M" && g.points == [10, 20], "a global subroutine")
        // A subroutine that calls itself
        let loop = ints(-107) + [29]
        font = CFF2Font(t: VFData(loop), charStrings: [(0, Int64(loop.count))],
                        globalSubrs: [(0, Int64(loop.count))], fds: [CFF2FD()], fdOf: [0])
        do {
            _ = try runOutline(font, 1 << 20)
            Issue.record("a subroutine in a loop made an outline")
        } catch {
            #expect(message(error).contains("too deep"), "\(error)")
        }
        for (count, bias) in [(0, 107), (1239, 107), (1240, 1131), (33899, 1131), (33900, 32768)] {
            #expect(cff2SubrBias(count) == bias, "the bias of \(count) subroutines")
        }
    }

    // The work of a whole font is limited, not only that of each glyph: a glyph of a moveto and 30 lines, 31
    // operators and 31 points, needs 62 units
    @Test
    func theWorkOfTheFont() throws {
        var cs = ints(0, 0) + [21]
        for _ in 0..<30 {
            cs += ints(1, 1) + [5]
        }
        let font = CFF2Font(t: VFData(cs), charStrings: [(0, Int64(cs.count))], fds: [CFF2FD()], fdOf: [0])
        let g = try runOutline(font, 63)
        #expect(g.ops.count == 31, "63 units of work: \(g.ops.count) operators, want 31")
        do {
            _ = try runOutline(font, 50)
            Issue.record("50 units of work made an outline")
        } catch {
            #expect(message(error).contains("more work than its size"), "\(error)")
        }
    }

    @Test
    func theBounds() {
        // A curve from 0,0 to 100,0 whose control points are at 0,100 and 100,100 reaches 75 at its middle, not
        // 100
        let g = CFF2Glyph(ops: Array("MC".utf8), points: [0, 0, 0, 100, 100, 100, 100, 0])
        #expect(cff2Bounds(g) == [0, 0, 100, 75])
    }

    @Test
    func realNumbers() throws {
        for v in [0.001, -0.5, 1, 0, 1e-5, 123456.75, -2.25e10] {
            var d: [UInt8] = []
            cffAppendReal(&d, v)
            let (got, next) = try cff2ReadReal(VFData(d), 1)
            #expect(got == v && next == Int64(d.count), "\(v): read \(got), \(next) of \(d.count) bytes")
        }
        // As Go's strconv.FormatFloat(v, 'g', 8, 64) writes them
        let cases: [(Double, String)] = [
            (0, "0"), (-0.0, "-0"), (0.001, "0.001"), (1e-5, "1e-05"), (123456.75, "123456.75"),
            (-2.25e10, "-2.25e+10"), (12345678.5, "12345678"), (12345677.5, "12345678"), (99999999.5, "1e+08"),
            (0.00001234, "1.234e-05"), (Double.leastNonzeroMagnitude, "4.9406565e-324"),
            (Double.greatestFiniteMagnitude, "1.7976931e+308"),
            (1.0 / 3, "0.33333333"), (99999999, "99999999"), (1e300, "1e+300"), (-1e-300, "-1e-300"),
        ]
        for (v, text) in cases {
            #expect(goFormatG8(v) == text, "\(v)")
        }
    }
}
