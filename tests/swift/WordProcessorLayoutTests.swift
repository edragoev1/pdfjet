/**
 * WordProcessorLayoutTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

/// TextFrame's setWordProcessorLayout; the same tests are in every port.
@Suite struct WordProcessorLayoutTests {
    // The rows a frame draws: the text and the baseline of each, the x of each
    // label and of each piece of text
    private final class Rows {
        var texts = [String]()
        var ys = [Float]()
        var labels = [Float]()
        var xs = [Float]()

        // The lines of the grid of the font at 12 points the rows are on
        func lines(_ font: Font) -> [Int] {
            let step = font.getBodyHeight(12) + font.getLineGap(12)
            return ys.map { y in
                let line = (y - 50 - font.getAscent(12)) / step
                #expect(abs(line - line.rounded()) < 0.001, "off the grid")
                return Int(line.rounded())
            }
        }
    }

    private func text(_ font: Font, _ size: Float, _ text: String) -> Paragraph {
        let line = TextLine(font, text)
        line.setFontSize(size)
        return Paragraph(line)
    }

    private func heading(_ font: Font, _ size: Float, _ string: String) -> Paragraph {
        return text(font, size, string).setStructureType(StructElem.H2)
    }

    // A frame at 40, 50 in the layout, which tells of its rows
    private func frame(_ rows: Rows, _ width: Float, _ paragraphs: [Paragraph]) -> TextFrame {
        let frame = TextFrame(paragraphs).setLocation(40, 50).setWidth(width)
        frame.setListener { line, x, y, source in
            if source == nil {
                rows.labels.append(x)
                return
            }
            rows.xs.append(x)
            if rows.ys.last == y {
                rows.texts[rows.texts.count - 1] += line.getText() ?? ""
            } else {
                rows.texts.append(line.getText() ?? "")
                rows.ys.append(y)
            }
        }
        return frame.setWordProcessorLayout(true)
    }

    @Test func paragraphsAreOnTheNextLineAndHeadingsAfterAnEmptyOne() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let rows = Rows()
        frame(rows, 300, [text(font, 12, "one"), text(font, 12, "two"), text(font, 12, "\u{A0}"),
                text(font, 12, "after the empty line"), heading(font, 12, "A heading"),
                text(font, 12, "its text"), heading(font, 8, "Smaller than the text"),
                text(font, 12, "more of the text")]).drawOn(Page(pdf, Letter.PORTRAIT))
        // The no-break space of the third, an empty line, is told of or not
        // by its row; the rows after it are where they are either way
        #expect(Array(rows.lines(font).prefix(2)) == [0, 1])
        #expect(Array(rows.lines(font).suffix(5)) == [3, 5, 6, 7, 8])
    }

    @Test func aHeadingIsNeverTheLastOfAFrame() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let rows = Rows()
        let frame = self.frame(rows, 300, [text(font, 12, "one"), heading(font, 12, "A heading"),
                text(font, 12, "its text")])
        // Room for the heading on line 2, not for its text on line 3
        let step = font.getBodyHeight(12) + font.getLineGap(12)
        frame.setHeight(font.getAscent(12) + 2.5 * step + font.getDescent(12))
        let page = Page(pdf, Letter.PORTRAIT)
        frame.drawOn(page)
        #expect(rows.texts == ["one "])
        frame.setLocation(40, 300).drawOn(page)
        #expect(rows.texts == ["one ", "A heading ", "its text "])
    }

    @Test func theFirstRowsOfFramesSideBySideAreLevel() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let page = Page(pdf, Letter.PORTRAIT)
        let left = Rows()
        let large = frame(left, 300, [text(font, 30, "Large"), text(font, 12, "a longer text under it")])
        large.drawOn(page)
        TestSupport.expectNear(50 + font.getAscent(30), left.ys[0])
        let needs = large.getFirstRowAscent()
        TestSupport.expectNear(font.getAscent(30), needs)
        let right = Rows()
        let small = frame(right, 300, [text(font, 12, "Small"), text(font, 12, "the text under it")])
        small.setFirstRowAscent(needs).drawOn(page)
        TestSupport.expectNear(left.ys[0], right.ys[0])
        TestSupport.expectNear(font.getBodyHeight(12) + font.getLineGap(12), right.ys[1] - right.ys[0])
        // What its own text needs is told still
        TestSupport.expectNear(font.getAscent(12), small.getFirstRowAscent())
    }

    @Test func listsHangAndTheNumberedAreTaggedSo() throws {
        let memory = MemoryPDF(Compliance.PDF_UA_1)
        memory.pdf.coreFontsInCompliance = true     // Draws in a core font
        memory.pdf.setTitle("Test")
        let font = TestSupport.helvetica(memory.pdf)
        let items = ["1.", "2.", "-", "1.", "1."].map { mark in
            text(font, 12, "an item of two rows").setListLabel(TextLine(font, mark), 20)
        }
        let rows = Rows()
        let frame = self.frame(rows, 90, items)
        // The label of an item over two frames is drawn once
        let step = font.getBodyHeight(12) + font.getLineGap(12)
        frame.setHeight(font.getAscent(12) + 2.5 * step)
        let page = Page(memory.pdf, Letter.PORTRAIT)
        while frame.hasMoreText() {
            frame.drawOn(nil)
            frame.drawOn(page)
        }
        #expect(rows.labels == [40, 40, 40, 40, 40])
        #expect(rows.xs.count == 10)
        for x in rows.xs {
            TestSupport.expectNear(60, x)
        }
        try memory.pdf.complete()
        let raw = TestSupport.latin1(memory.bytes)
        let count = { (part: String) in raw.components(separatedBy: part).count - 1 }
        #expect(count("/S /Lbl\n") == 5)
        // Every list but the one of the dash is numbered
        #expect(count("/ListNumbering /Decimal") == count("/S /L\n") - 1)
    }

    @Test func aLongWordOfJoinedTextLinesFillsItsRows() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        // 100 i are narrower than the frame, and more than the room after "wwwwwwwwwwwwwwwwwwww"
        let run = String(repeating: "i", count: 100)
        let width = font.stringWidth(12, run + "wwwww")
        let paragraph = text(font, 12, "wwwwwwwwwwwwwwwwwwww " + run)
        let second = TextLine(font, "wwwwwwwwww end")
        second.setFontSize(12)
        let rows = Rows()
        frame(rows, width, [paragraph.addJoined(second)]).drawOn(Page(pdf, Letter.PORTRAIT))
        #expect(rows.texts.count == 2)
        #expect(rows.texts[0].hasPrefix("wwwwwwwwwwwwwwwwwwww iiiiiiiiii"))
        #expect(rows.texts.joined() == "wwwwwwwwwwwwwwwwwwww " + run + "wwwwwwwwww end ")
    }

    // A frame measured in the middle of a long word draws as one not measured.
    @Test func measuringInsideALongWordChangesNothing() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        var drawn = [[String]]()
        for measured in [false, true] {
            let paragraph = Paragraph(TextLine(font, "wwwwwwwwwwwwwwwwwwwwwwwww"))
                    .addJoined(TextLine(font, "wwwww")).addJoined(TextLine(font, "wwwwwww and more words"))
            let rows = Rows()
            let frame = self.frame(rows, 100, [paragraph])
            let page = Page(pdf, Letter.PORTRAIT)
            var i = 0
            while i < 20 && frame.hasMoreText() {
                if measured {
                    frame.setHeight(500).drawOn(nil)
                }
                frame.setHeight(1).setLocation(40, 50 + 20 * Float(i)).drawOn(page)
                i += 1
            }
            drawn.append(rows.texts)
        }
        #expect(drawn[0] == drawn[1])
    }
}
