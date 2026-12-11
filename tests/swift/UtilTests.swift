/**
 * UtilTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

/// Content and Util: reading text and binary files and streams.
@Suite struct UtilTests {
    private let tempDir: URL

    init() throws {
        tempDir = FileManager.default.temporaryDirectory.appendingPathComponent("pdfjet-tests-" + UUID().uuidString)
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
    }

    private func write(_ name: String, _ bytes: [UInt8]) throws -> String {
        let url = tempDir.appendingPathComponent(name)
        try Data(bytes).write(to: url)
        return url.path
    }

    /// An input stream that returns at most three bytes per read.
    private final class SlowStream: InputStream {
        private let data: [UInt8]
        private var position = 0

        init(_ data: [UInt8]) {
            self.data = data
            super.init(data: Data())
        }

        override var hasBytesAvailable: Bool { position < data.count }
        override var streamStatus: Stream.Status { .open }
        override func open() {}
        override func close() {}

        override func read(_ buffer: UnsafeMutablePointer<UInt8>, maxLength len: Int) -> Int {
            let count = min(3, len, data.count - position)
            for i in 0..<count {
                buffer[i] = data[position + i]
            }
            position += count
            return count
        }
    }

    @Test func ofTextFileReadsUtf8AndDropsAByteOrderMark() throws {
        let path = try write("bom.txt", Array("\u{FEFF}hello\nwörld".utf8))
        #expect(try Content.ofTextFile(path) == "hello\nwörld")
    }

    @Test func readLinesDropsAByteOrderMarkAndKeepsEmptyLines() throws {
        let path = try write("lines.txt", Array("\u{FEFF}a\n\nb".utf8))
        #expect(try Content.linesOfTextFile(path) == ["a", "", "b"])
    }

    @Test func readingAMissingFileThrows() {
        let missing = tempDir.appendingPathComponent("missing.txt").path
        #expect(throws: (any Error).self) { _ = try Content.ofTextFile(missing) }
        #expect(throws: (any Error).self) { _ = try Content.ofBinaryFile(missing) }
    }

    @Test func getFromStreamReadsAStreamThatReturnsFewBytesAtATime() throws {
        let data = TestSupport.randomBytes(10000, 7)
        #expect(try Content.getFromStream(SlowStream(data)) == data)
        #expect(try Content.getFromStream(InputStream(data: Data(data)), 17) == data)
    }

    // Read in pieces of the buffer's size, joined once: none, one, an exact
    // number of them and one byte more.
    @Test func getFromStreamJoinsThePiecesInOrder() throws {
        for count in [0, 1, 16, 48, 49] {
            let data = TestSupport.randomBytes(count, 11)
            #expect(try Content.getFromStream(InputStream(data: Data(data)), 16) == data)
        }
        for count in [65536, 65537, 200000] {
            let data = TestSupport.randomBytes(count, 11)
            #expect(try Content.getFromStream(InputStream(data: Data(data))) == data)
        }
    }

    @Test func ofBinaryFileReadsTheBytes() throws {
        let data: [UInt8] = [0, 1, 2, 0xFF]
        #expect(try Content.ofBinaryFile(try write("data.bin", data)) == data)
    }

    @Test func splitCutsTheLineAtTheDelimiterAndKeepsTheEmptyFields() throws {
        #expect(try Util.split("a,b,c", ",") == ["a", "b", "c"])
        #expect(try Util.split(",a,", ",") == ["", "a", ""])
        #expect(try Util.split("", ",") == [""])
        #expect(try Util.split("a||b", "||") == ["a", "b"])
        #expect(try Util.split("a,b", "") == ["a,b"])
    }

    @Test func splitReadsAQuotedFieldAsRfc4180Does() throws {
        #expect(try Util.split("\"Smith, John\",42", ",") == ["Smith, John", "42"])
        #expect(try Util.split("\"a\"\"b\"", ",") == ["a\"b"])
        #expect(try Util.split("\"\",x,\"\"", ",") == ["", "x", ""])
        #expect(try Util.split("\"one\ttwo\"\tthree", "\t") == ["one\ttwo", "three"])
    }

    @Test func splitLeavesTheQuotesOfAFieldThatDoesNotStartWithOne() throws {
        #expect(try Util.split("5\" pipe,b", ",") == ["5\" pipe", "b"])
        #expect(try Util.split("a\"b\"c", ",") == ["a\"b\"c"])
    }

    /// Returns the message of what the body throws, or "" when it throws nothing.
    private func errorOf(_ body: () throws -> Any) -> String {
        do {
            _ = try body()
            return ""
        } catch {
            return TestSupport.message(error)
        }
    }

    // A line that cannot be read throws, where it stopped the program with
    // fatalError.
    @Test func splitRefusesALineItCannotRead() {
        #expect(errorOf { try Util.split("a,\"b,c", ",") }
                == "A quoted field is not closed on this line of the data file: a,\"b,c")
        #expect(errorOf { try Util.split("\"a\"b,c", ",") }
                == "A quoted field is followed by text on this line of the data file: \"a\"b,c")
    }

    /// Reads the first record of the text, as the data file readers do.
    private func firstRecord(_ text: String) throws -> [String] {
        let lines = text.components(separatedBy: "\n")
        var i = 1
        return try Util.readRecord(lines[0], ",") {
            guard i < lines.count else {
                return nil
            }
            i += 1
            return lines[i - 1]
        }
    }

    @Test func aQuotedFieldGoesOnOverItsLineBreaksAsSpaces() throws {
        #expect(try firstRecord("a,\"12 Main St\nApt 4\",b\nnext,line") == ["a", "12 Main St Apt 4", "b"])
        #expect(try firstRecord("\"x\"\"\ny\"") == ["x\" y"])
        #expect(try firstRecord("\"a\nb\",\"c\nd\"") == ["a b", "c d"])
        #expect(try firstRecord(",\"\n\",\nnext") == ["", " ", ""])
        #expect(try firstRecord("a,b\n\"c\nd\"") == ["a", "b"])
    }

    @Test func aQuotedFieldThatIsNeverClosedIsRefused() {
        #expect(errorOf { try firstRecord("a,\"b\nc\nd") }
                == "A quoted field is not closed by the end of the data file: a,\"b\nc\nd")
        let text = "\"a" + String(repeating: "\nb", count: Util.maxLinesInRecord)
        #expect(errorOf { try firstRecord(text) }
                == "A quoted field is not closed within 10000 lines of the data file: "
                + String(text.prefix(60)) + "...")
    }

    @Test func lineBreaksAreDrawnAsSpaces() {
        #expect(Util.lineBreaksToSpaces("a\r\nb\rc\nd") == "a b c d")
        #expect(Util.lineBreaksToSpaces("no breaks") == "no breaks")
    }

    @Test func aLatinWordInALineOfChineseIsNotCut() {
        #expect(cjkLineEnd(Array("電郵或 W".unicodeScalars), "h") == 4)
        #expect(cjkLineEnd(Array("電郵或 What".unicodeScalars), "s") == 4)
        #expect(cjkLineEnd(Array("電郵或 What".unicodeScalars), "交") == 8)
        #expect(cjkLineEnd(Array("WhatsApp".unicodeScalars), "x") == 8)
        #expect(cjkLineEnd(Array("電郵或 What ".unicodeScalars), "s") == 9)
        #expect(cjkLineEnd(Array("電郵或 12".unicodeScalars), "3") == 4)
        for text in ["\u{9FFF}\u{9FFE}", "\u{3400}\u{3401}", "\u{282E2}\u{282E3}", "\u{F900}\u{F901}"] {
            #expect(text.isCJK(), "\(text)")
        }
    }

    @Test func noLineOfChineseOrJapaneseTextStartsWithAClosingMarkOrEndsWithAnOpeningOne() {
        func end(_ line: String, _ next: Unicode.Scalar) -> Int {
            cjkLineEnd(Array(line.unicodeScalars), next)
        }
        #expect(end("あいう", "え") == 3)
        #expect(end("あいか", "\u{3099}") == 2)   // か moves down with its dakuten
        #expect(end("あか\u{3099}", "う") == 3)
        #expect(end("あか\u{3099}", "。") == 1)   // か and its dakuten move down with 。
        #expect(end("あいう", "。") == 2)  // う moves down with 。
        #expect(end("あい」", "。") == 1)  // and so does 」
        #expect(end("あい「", "う") == 2)  // 「 moves down
        #expect(end("中文", ",") == 1)
        #expect(end("」", "。") == 1)      // no other place to break
    }

    @Test func ofTextFileReplacesWhatIsNotUtf8() throws {
        // The bytes and the text they read as: the four ports replace the maximal
        // subparts of an ill formed UTF-8 sequence with U+FFFD, the substitution
        // the Unicode Standard recommends in section 3.9. The same table is in
        // the tests of the other three ports.
        let cases = [
            ("68656C6C6F", "hello"),                                  // Hello
            ("77C3B6726C64", "w\u{00F6}rld"),                         // Wörld
            ("E697A5E69CAC", "\u{65E5}\u{672C}"),                     // 日本, Japanese
            ("F09F9880", "\u{1F600}"),                                // A code point outside the plane
            ("EFBFBD", "\u{FFFD}"),                                   // The replacement character itself
            ("EFBFBE", "\u{FFFE}"),                                   // A noncharacter is well formed
            ("E28282", "\u{2082}"),                                   // Well formed, subscript two
            ("EDA080", "\u{FFFD}\u{FFFD}\u{FFFD}"),                   // An encoded surrogate, U+D800
            ("EDBFBF", "\u{FFFD}\u{FFFD}\u{FFFD}"),                   // U+DFFF
            ("EDA080EDB080", "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}"),// An encoded surrogate pair
            ("EDA0", "\u{FFFD}\u{FFFD}"),                             // Two bytes of an encoded surrogate
            ("ED", "\u{FFFD}"),
            ("C080", "\u{FFFD}\u{FFFD}"),                             // The overlong encodings
            ("E08080", "\u{FFFD}\u{FFFD}\u{FFFD}"),
            ("F0828282", "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}"),
            ("F4908080", "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}"),         // Past U+10FFFF
            ("F5808080", "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}"),
            ("FE", "\u{FFFD}"),
            ("FF", "\u{FFFD}"),
            ("80", "\u{FFFD}"),                                       // A byte of a sequence, alone
            ("BF", "\u{FFFD}"),
            ("C2", "\u{FFFD}"),                                       // A sequence cut short is one replacement,
            ("C2C2", "\u{FFFD}\u{FFFD}"),                             // However many of its bytes are there
            ("E282", "\u{FFFD}"),
            ("E0A0", "\u{FFFD}"),
            ("F09080", "\u{FFFD}"),
            ("41C2", "A\u{FFFD}"),
            ("61EDA08062", "a\u{FFFD}\u{FFFD}\u{FFFD}b"),             // Between well formed text
        ]
        for (bytes, want) in cases {
            let file = try write("utf8.txt", hexBytes(bytes))
            #expect(try Content.ofTextFile(file) == want, "\(bytes)")
        }
    }

    private func hexBytes(_ hex: String) -> [UInt8] {
        var bytes = [UInt8]()
        var i = hex.startIndex
        while i < hex.endIndex {
            let j = hex.index(i, offsetBy: 2)
            bytes.append(UInt8(hex[i..<j], radix: 16)!)
            i = j
        }
        return bytes
    }

    // A short color fails the document when it is drawn, as on a page; it
    // stopped the process in the setter of a cell (the review of 30 October 2026).
    @Test func aShortColorIsAnArgumentError() throws {
        #expect(Util.toPackedRGB([0.5]) == Util.shortColor)
        #expect(Util.toRGB(Util.shortColor).isEmpty)
        for set in [{ (cell: Cell) in cell.setTextColor([Float]([0.5])) },
                { (cell: Cell) in cell.setBackgroundColor([0.5]) },
                { (cell: Cell) in cell.setBorderColor([0.5, 0.5]) }] {
            let memory = MemoryPDF()
            let cell = Cell(TestSupport.helvetica(memory.pdf), "text")
            _ = set(cell)
            cell.drawOn(Page(memory.pdf, Letter.PORTRAIT), 10, 50, 100, 24)
            #expect(throws: (any Error).self) {
                try memory.pdf.complete()
            }
        }
    }

    // Int.min has no negative: the angle was negated before it was a Double.
    @Test func anyRotationOfATextLineIsDrawn() {
        let page = TestSupport.newPage()
        let font = TestSupport.helvetica(page.pdf)
        for degrees in [Int.min, Int.max, Int(Int32.min)] {
            let line = TextLine(font, "text").setTextRotation(degrees).setUnderline(true)
            line.setLocation(100, 100)
            line.drawOn(page)
            _ = line.getWidth()
        }
    }

    // Literally: Foundation's search does not find a \r\n, a \n, a quote or a
    // {page} before a combining mark.
    @Test func aLineEndingBeforeACombiningMarkIsALineEnding() throws {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        #expect(TextBlock(font, "a\r\n\u{0301}b").getTextLines().count == 2)
        #expect(TextBlock(font, "a\n\u{0301}b").getTextLines().count == 2)
        #expect(try Util.split("\"a\"\"\u{0301}b\",c", ",") == ["a\"\u{0301}b", "c"])
    }

    // Korean written with U+3000 between its words splits there as at its
    // spaces; Japanese keeps U+3000 in its words, as in a name.
    @Test func koreanSplitsAtIdeographicSpaces() {
        let korean = "모든 국민은 인간으로서의 존엄과 가치를 가지며, 행복을 추구할 권리를 가진다."
        let wide = korean.replacingOccurrences(of: " ", with: "\u{3000}")
        #expect(wide.splitOnWhitespace() == korean.splitOnWhitespace())
        #expect("山田\u{3000}太郎".splitOnWhitespace() == ["山田\u{3000}太郎"])
    }

    // A Chinese or Japanese name in text that is mostly Latin keeps the U+3000
    // between its two parts, which is drawn as wide as a character; Korean in
    // such text still splits at it, as at a space.
    @Test func aJapaneseNameInLatinTextKeepsItsIdeographicSpace() {
        #expect("Mr. 山田\u{3000}太郎 and 김\u{3000}민준 met at\u{3000}noon.".splitOnWhitespace()
                == ["Mr.", "山田\u{3000}太郎", "and", "김", "민준", "met", "at", "noon."])
        // Two of them between the parts of the name stay too; one at the end
        // of the name, with no character after it, is a space.
        #expect("Mr. 山田\u{3000}\u{3000}太郎\u{3000} called.".splitOnWhitespace()
                == ["Mr.", "山田\u{3000}\u{3000}太郎", "called."])
    }
}
