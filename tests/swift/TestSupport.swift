/**
 * TestSupport.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

/// Helpers shared by the unit tests. The tests read the PngSuite images and
/// the fonts from the repository root, found by walking up from this file.
enum TestSupport {
    /// The tolerance for coordinates and widths, a hundredth of a point.
    static let delta: Float = 0.01

    static let root: URL = {
        var url = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        while url.path != "/" {
            if FileManager.default.fileExists(atPath: url.appendingPathComponent("tests/data/PngSuite").path) {
                return url
            }
            url = url.deletingLastPathComponent()
        }
        return URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
    }()

    static func path(_ relative: String) -> String {
        return root.appendingPathComponent(relative).path
    }

    static func exists(_ relative: String) -> Bool {
        return FileManager.default.fileExists(atPath: path(relative))
    }

    /// A file of the repository, or a font PDFjet carries, as the Font
    /// initializer that takes a path reads it.
    static func open(_ relative: String) -> InputStream {
        if !exists(relative) && relative.hasPrefix("fonts/"), let url = BundledFonts.url(relative) {
            return InputStream(url: url)!
        }
        return InputStream(fileAtPath: path(relative))!
    }

    /// The bytes of a file of the repository, or of a font PDFjet carries, as
    /// open reads them: for the tests that read or patch a font file itself.
    static func fontBytes(_ relative: String) throws -> [UInt8] {
        if !exists(relative) && relative.hasPrefix("fonts/") {
            return try Font.open(relative)
        }
        return [UInt8](try Data(contentsOf: URL(fileURLWithPath: path(relative))))
    }

    /// Returns the font with its character map rewritten so that the second
    /// character of each pair is drawn with the glyph of the first, as Noto
    /// Sans Arabic draws ١ and ۱, and ل and its isolated form ﻝ, with one
    /// glyph, which no font PDFjet carries does in Arabic. The map is a format
    /// 12 subtable of the Windows platform, of every character of the font to
    /// its glyph, put at the end of the font in place of its cmap table, which
    /// PDFjet reads as it reads any font's.
    static func withSharedGlyphs(_ font: [UInt8], _ pairs: [[Int]]) throws -> [UInt8] {
        var map = [Int: Int]()
        try OTF(font).unicodeToGID.forEach { c, gid in map[c] = gid }
        for pair in pairs {
            guard let gid = map[pair[0]] else {
                throw PDFjetError(message: String(format: "the font has no U+%04X", pair[0]))
            }
            map[pair[1]] = gid
        }
        var cmap = [UInt8]()
        func u16(_ v: Int) { cmap += [UInt8((v >> 8) & 0xFF), UInt8(v & 0xFF)] }
        func u32(_ v: Int) { u16((v >> 16) & 0xFFFF); u16(v & 0xFFFF) }
        u16(0); u16(1)                  // The version, one record
        u16(3); u16(10); u32(12)        // Windows, Unicode full
        u16(12); u16(0); u32(16 + 12 * map.count); u32(0); u32(map.count)
        for c in map.keys.sorted() {
            u32(c); u32(c); u32(map[c]!)
        }
        var patched = font + cmap
        let tables = Int(font[4]) << 8 | Int(font[5])
        for i in 0..<tables {
            let entry = 12 + 16 * i
            if font[entry..<(entry + 4)].elementsEqual("cmap".utf8) {
                for (k, v) in [font.count, cmap.count].enumerated() {
                    for b in 0..<4 {
                        patched[entry + 8 + 4 * k + b] = UInt8((v >> (24 - 8 * b)) & 0xFF)
                    }
                }
                return patched
            }
        }
        throw PDFjetError(message: "the font has no cmap table")
    }

    static func newPDF() -> PDF {
        return PDF(OutputStream(toMemory: ()))
    }

    // The documents of the pages newPage returns, kept for the rest of the run.
    private final class KeptDocuments: @unchecked Sendable {
        private let lock = NSLock()
        private var documents = [PDF]()

        func keep(_ pdf: PDF) {
            lock.lock()
            documents.append(pdf)
            lock.unlock()
        }
    }
    private static let kept = KeptDocuments()

    /// Returns a page of a new document in memory, for a test that needs only
    /// the page. A page holds its PDF weakly, as the PDF holds its pages, and a
    /// page whose PDF was freed cannot be drawn on: the document is kept here.
    static func newPage(_ pageSize: PageSize = Letter.PORTRAIT,
            _ compliance: Compliance = Compliance.PDF_1_7) -> Page {
        let pdf = PDF(OutputStream(toMemory: ()), compliance)
        kept.keep(pdf)
        return Page(pdf, pageSize)
    }

    static func helvetica(_ pdf: PDF) -> Font {
        return try! Font(pdf, CoreFont.HELVETICA) // The number is valid.
    }

    /// Returns IBM Plex Sans, a font that is embedded, as a document of PDF/A
    /// or PDF/UA needs.
    static func plexSans(_ pdf: PDF) throws -> Font {
        return try Font(pdf, open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"))
    }

    static func latin1(_ bytes: [UInt8]) -> String {
        var scalars = String.UnicodeScalarView()
        for byte in bytes {
            scalars.append(Unicode.Scalar(byte))
        }
        return String(scalars)
    }

    static func bytes(_ text: String) -> [UInt8] {
        return Array(text.utf8)
    }

    /// Returns the content stream of the page, which is not compressed yet.
    static func content(_ page: Page) -> String {
        return latin1(page.getContent())
    }

    /// A word of soft hyphens, and softHyphenWidth a width that fits its start
    /// up to the first of them that a line can break at past "Donau", with the
    /// hyphen, and no more.
    static let softHyphenWord = "Donau\u{00AD}dampf\u{00AD}schiff\u{00AD}fahrt"

    static func softHyphenWidth(_ font: Font) -> Float {
        return font.stringWidth(font.size, "Donaudampf-") + 1
    }

    /// The structure elements of the raw PDF, by their object numbers: the
    /// S, the P and the K of each.
    static func structElements(_ raw: String) throws -> [String: [String]] {
        let regex = try NSRegularExpression(pattern:
            "(\\d+) 0 obj\\n<</S /(\\w+)\\n/P (\\d+) 0 R /Pg \\d+ 0 R\\n(?:/K (\\[[^\\n]*\\]|<<[^\\n]*>>|\\d+)\\n)?")
        let string = raw as NSString
        var found = [String: [String]]()
        for match in regex.matches(in: raw, range: NSRange(location: 0, length: string.length)) {
            let group = { (i: Int) -> String in
                match.range(at: i).location == NSNotFound ? "" : string.substring(with: match.range(at: i))
            }
            found[group(1)] = [group(2), group(3), group(4)]
        }
        return found
    }

    /// The text as PDF writes a text string: UTF-16 with its byte order mark,
    /// in lower case hexadecimal.
    static func textString(_ text: String) -> String {
        var hex = "<feff"
        for unit in text.utf16 {
            hex += String(format: "%04x", unit)
        }
        return hex + ">"
    }

    /// Returns ASCII text as Helvetica, Times or Courier draws it: the numbers
    /// of its glyphs in Arimo, Tinos or Cousine, upper case hexadecimal, which
    /// are 29 less than the characters in all but the italics of Arimo.
    static func hex(_ text: String) -> String {
        return text.unicodeScalars.map { glyph(Int($0.value) - 29) }.joined()
    }

    /// hex for letters and spaces in the italics of Helvetica: the glyphs of
    /// the italics of Arimo are the space, 1, then A to Z and a to z.
    static func hexItalic(_ text: String) -> String {
        return text.unicodeScalars.map { scalar in
            let c = Int(scalar.value)
            return glyph(c >= 0x61 ? c - 0x61 + 28 : c >= 0x41 ? c - 0x41 + 2 : 1)
        }.joined()
    }

    // The number of a glyph as Page writes it, four digits; a character that
    // is not ASCII can have none, and is drawn nowhere.
    private static func glyph(_ gid: Int) -> String {
        return String(format: "%04X", gid & 0xFFFF)
    }

    /// Returns the text of the glyphs that hex gives, and of the ellipsis, the
    /// glyph 170.
    static func unhex(_ glyphs: String) -> String {
        let digits = Array(glyphs)
        var text = String.UnicodeScalarView()
        for i in stride(from: 0, to: digits.count - 3, by: 4) {
            let gid = UInt32(String(digits[i..<(i + 4)]), radix: 16)!
            text.append(gid == 170 ? "\u{2026}" : Unicode.Scalar(gid + 29)!)
        }
        return String(text)
    }

    /// Returns the x and the y of the Td before the first text, drawn in
    /// Helvetica, that starts with the text.
    static func positionOf(_ content: String, _ text: String,
            sourceLocation: SourceLocation = #_sourceLocation) -> [Float] {
        guard let textRange = content.range(of: "<" + hex(text)) else {
            Issue.record("\"\(text)\" is not drawn:\n\(content)", sourceLocation: sourceLocation)
            return [Float.nan, Float.nan]
        }
        guard let td = content.range(of: " Td\n", options: .backwards,
                range: content.startIndex..<textRange.lowerBound) else {
            Issue.record("no Td before \"\(text)\"", sourceLocation: sourceLocation)
            return [Float.nan, Float.nan]
        }
        let start = content[..<td.lowerBound].lastIndex(of: "\n").map { content.index(after: $0) }
                ?? content.startIndex
        let parts = content[start..<td.lowerBound].components(separatedBy: " ")
        return [Float(parts[0])!, Float(parts[1])!]
    }

    /// Returns the fill color set last before the text, drawn in Helvetica, as
    /// its operator, for example "1 1 1 rg".
    static func fillColorBefore(_ content: String, _ text: String) -> String {
        guard let textRange = content.range(of: "<" + hex(text) + ">"),
              let rg = content.range(of: " rg\n", options: .backwards,
                      range: content.startIndex..<textRange.lowerBound) else {
            return ""
        }
        let start = content[..<rg.lowerBound].lastIndex(of: "\n").map { content.index(after: $0) }
                ?? content.startIndex
        return String(content[start..<content.index(rg.lowerBound, offsetBy: 3)])
    }

    /// Decodes a PDF text string written as a hexadecimal string with a UTF-16BE byte order mark.
    static func utf16Hex(_ value: String) -> String {
        let digits = value.unicodeScalars.filter { !"<> \n\r\t".unicodeScalars.contains($0) }.map { Character($0) }
        var units = [UInt16]()
        var i = 0
        while i + 3 < digits.count {
            units.append(UInt16(String(digits[i..<i + 4]), radix: 16)!)
            i += 4
        }
        if units.first == 0xFEFF {
            units.removeFirst()
        }
        return String(decoding: units, as: UTF16.self)
    }

    // A PDF of the objects, numbered from 1, with its cross-reference table.
    static func pdfWithObjects(_ objects: [String]) -> [UInt8] {
        var body = "%PDF-1.4\n"
        var offsets = [Int]()
        for (i, object) in objects.enumerated() {
            offsets.append(body.utf8.count)
            body += "\(i + 1) 0 obj\n" + object + "\nendobj\n"
        }
        let xref = body.utf8.count
        body += "xref\n0 \(objects.count + 1)\n0000000000 65535 f \n"
        for offset in offsets {
            body += String(format: "%010d 00000 n \n", offset)
        }
        body += "trailer\n<< /Size \(objects.count + 1) /Root 1 0 R >>\nstartxref\n\(xref)\n%%EOF\n"
        return TestSupport.bytes(body)
    }

    static func read(_ pdf: [UInt8]) throws -> [PDFobj] {
        return try PDF().read(from: InputStream(data: Data(pdf)))
    }

    static func read(_ pdf: [UInt8], _ password: String) throws -> [PDFobj] {
        return try PDF().read(from: InputStream(data: Data(pdf)), password: password)
    }

    static func pageObjects(_ objects: [PDFobj]) -> [PDFobj] {
        return PDF().getPageObjects(from: objects)
    }

    /// Returns the first /ID of the trailer.
    static func trailerID(_ pdf: [UInt8]) -> String {
        let raw = latin1(pdf)
        let start = raw.range(of: "/ID[<", options: .backwards)!.upperBound
        let end = raw[start...].firstIndex(of: ">")!
        return String(raw[start..<end])
    }

    /// Returns the object that holds the key, or nil.
    static func findObject(_ objects: [PDFobj], _ key: String) -> PDFobj? {
        return objects.first { !$0.getValue(key).isEmpty }
    }

    static func inflate(_ data: [UInt8]) throws -> [UInt8] {
        var output = [UInt8]()
        var input = data
        _ = try Puff(output: &output, input: &input)
        return output
    }

    static func deflate(_ data: [UInt8]) -> [UInt8] {
        var output = [UInt8]()
        FlateEncode(&output, data)
        return output
    }

    static func crc32(_ data: [UInt8]) -> String {
        var crc: UInt32 = 0xFFFFFFFF
        for byte in data {
            crc ^= UInt32(byte)
            for _ in 0..<8 {
                crc = (crc & 1) != 0 ? (crc >> 1) ^ 0xEDB88320 : crc >> 1
            }
        }
        let value = String(crc ^ 0xFFFFFFFF, radix: 16)
        return String(repeating: "0", count: 8 - value.count) + value
    }

    /// Deterministic pseudo-random bytes.
    static func randomBytes(_ count: Int, _ seed: UInt64) -> [UInt8] {
        var state = seed
        var result = [UInt8](repeating: 0, count: count)
        for i in 0..<count {
            state = state &* 6364136223846793005 &+ 1442695040888963407
            result[i] = UInt8(truncatingIfNeeded: state >> 33)
        }
        return result
    }

    static func expectNear(_ expected: Float, _ actual: Float, _ tolerance: Float = delta,
            _ comment: Comment? = nil, sourceLocation: SourceLocation = #_sourceLocation) {
        #expect(abs(expected - actual) <= tolerance,
                "expected \(expected), got \(actual) \(comment?.description ?? "")",
                sourceLocation: sourceLocation)
    }

    static func expectXY(_ x: Float, _ y: Float, _ xy: [Float]?, sourceLocation: SourceLocation = #_sourceLocation) {
        guard let xy = xy, xy.count >= 2 else {
            Issue.record("no corner", sourceLocation: sourceLocation)
            return
        }
        expectNear(x, xy[0], delta, "x", sourceLocation: sourceLocation)
        expectNear(y, xy[1], delta, "y", sourceLocation: sourceLocation)
    }

    static func expectRGB(_ r: Float, _ g: Float, _ b: Float, _ rgb: [Float]?,
            sourceLocation: SourceLocation = #_sourceLocation) {
        guard let rgb = rgb, rgb.count == 3 else {
            Issue.record("not an RGB color: \(String(describing: rgb))", sourceLocation: sourceLocation)
            return
        }
        expectNear(r, rgb[0], 0.0001, "red", sourceLocation: sourceLocation)
        expectNear(g, rgb[1], 0.0001, "green", sourceLocation: sourceLocation)
        expectNear(b, rgb[2], 0.0001, "blue", sourceLocation: sourceLocation)
    }

    static func message(_ error: (any Error)?) -> String {
        if let error = error as? PDFjetError {
            return error.message
        }
        return error.map { String(describing: $0) } ?? ""
    }
}

/// A PDF that writes to memory, with the bytes available after complete().
// The time the work takes, the shortest of up to three runs, each on what
// prepare makes for it, which is not timed: a run over the limit is run
// again, as a machine under load can make a linear run slow once, where a
// quadratic one is slow every time (review of 12 October 2026, C6).
func shortestTime<T>(_ limit: Duration, prepare: () throws -> T, _ work: (T) throws -> Void) rethrows -> Duration {
    var shortest = Duration.seconds(Int64.max / 2)
    var run = 0
    while run < 3 && shortest >= limit {
        let input = try prepare()
        shortest = min(shortest, try ContinuousClock().measure { try work(input) })
        run += 1
    }
    return shortest
}

func shortestTime(_ limit: Duration, _ work: () throws -> Void) rethrows -> Duration {
    return try shortestTime(limit, prepare: {}, { _ in try work() })
}

// Expects that the work of size 2n takes less than 3.8 times
// the work of size n, each the shortest of three runs: the time of a linear
// algorithm doubles, and that of a quadratic one, whose time dominates at n,
// comes near four times. A ratio holds on a busy computer, where limits in
// seconds failed (CI, 30 October 2026); the sizes are timed in turns, and all
// again up to three times, as load can fall on one of them only, where a
// quadratic algorithm fails every time.
func expectLinearTime(_ n: Int, sourceLocation: SourceLocation = #_sourceLocation,
        _ work: (Int) throws -> Void) rethrows {
    let clock = ContinuousClock()
    var small = Duration.zero
    var large = Duration.zero
    for _ in 0..<3 {
        small = Duration.seconds(Int64.max / 2)
        large = small
        for _ in 0..<3 {
            small = min(small, try clock.measure { try work(n) })
            large = min(large, try clock.measure { try work(2 * n) })
        }
        if large * 5 < small * 19 {
            return
        }
    }
    Issue.record("size \(2 * n) took \(large), and size \(n) \(small)", sourceLocation: sourceLocation)
}

final class MemoryPDF {
    let stream: OutputStream
    let pdf: PDF

    init(_ compliance: Compliance = Compliance.PDF_1_7) {
        stream = OutputStream(toMemory: ())
        pdf = PDF(stream, compliance)
        // Its elements as plain objects, which the tests read in its bytes;
        // ObjectStreamsTests checks them packed.
        pdf.objectStreamsOff = true
    }

    var bytes: [UInt8] {
        let data = stream.property(forKey: .dataWrittenToMemoryStreamKey) as? Data
        return data.map { [UInt8]($0) } ?? []
    }
}

extension TestSupport {
    /// A font of the CJK constructor, for the tests of it.
    static func cjkFont(_ pdf: PDF, _ font: CJKFont) -> Font {
        Font(pdf, font)
    }
}
