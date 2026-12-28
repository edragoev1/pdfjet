/**
 * TextFrameTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

@Suite struct TextFrameTests {
    // Draws two paragraphs of one line and returns how far below the first the second starts.
    private func paragraphDistance() -> Float {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let first = Paragraph(TextLine(font, "one"))
        let second = Paragraph(TextLine(font, "two"))
        let frame = TextFrame([first, second]).setLocation(10, 10).setWidth(300)
        frame.drawOn(Page(pdf, Letter.PORTRAIT))
        return second.getY1() - first.getY1()
    }

    @Test func getTextBottomIsTheBottomOfTheTextInAFrameWithAHeight() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let page = Page(pdf, Letter.PORTRAIT)
        let first = Paragraph(TextLine(font, "one"))
        let second = Paragraph(TextLine(font, "two"))
        var frame = TextFrame([first, second]).setLocation(10, 10).setWidth(300).setHeight(500)
        TestSupport.expectNear(0, frame.getTextBottom())   // before drawOn
        var xy = frame.drawOn(page)
        TestSupport.expectNear(510, xy[1])                  // the frame's bottom
        TestSupport.expectNear(second.getY2(), frame.getTextBottom())
        #expect(frame.getTextBottom() < 100)

        // With no height, drawOn returns the bottom of the text too.
        let third = Paragraph(TextLine(font, "three"))
        frame = TextFrame([third]).setLocation(10, 200).setWidth(300)
        xy = frame.drawOn(page)
        TestSupport.expectNear(xy[1], frame.getTextBottom())
        TestSupport.expectNear(third.getY2(), frame.getTextBottom())
    }

    // One empty line, one line of the grid, separates two paragraphs.
    @Test func theGapBetweenParagraphsIsOneLine() {
        let line = TestSupport.helvetica(TestSupport.newPDF()).getBodyHeight()
        TestSupport.expectNear(2 * line, paragraphDistance())
    }

    // Expects the baseline on the grid of the text of the font at its size in
    // a frame at the top.
    private func expectOnGrid(_ name: String, _ font: Font, _ top: Float, _ baseline: Float) {
        let step = Double(font.getBodyHeight(font.getSize()) + font.getLineGap(font.getSize()))
        let lines = (Double(baseline) - Double(top + font.getAscent(font.getSize()))) / step
        #expect(abs(lines - lines.rounded()) <= 0.001 && lines >= -0.001,
                "\(name): baseline \(baseline) is \(lines) lines of the grid below the first")
    }

    // The baselines of the rows of a frame, and the deepest descent of the text
    // drawn on each.
    final class Rows {
        var baselines = [Float]()
        var descents = [Float]()
    }

    // Draws the frame and returns its rows.
    private func rowsOf(_ frame: TextFrame, _ page: Page) -> Rows {
        let rows = Rows()
        frame.setListener { line, _, y, _ in
            let descent = line.font!.getDescent(line.fontSize)
            if rows.baselines.last != y {
                rows.baselines.append(y)
                rows.descents.append(descent)
            }
            rows.descents[rows.descents.count - 1] = max(rows.descents[rows.descents.count - 1], descent)
        }
        frame.drawOn(page)
        return rows
    }

    // The rows of a paragraph of mostly inline code are one line of its text
    // apart: the code, at 0.9 of the size, counts for the text, which sets the
    // grid. With the grid of the code every row of the larger text took two
    // lines (the review of 11 December 2026).
    @Test func theRowsOfMostlyCodeAreOneLineApart() throws {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let code = try Font(pdf, CoreFont.COURIER)
        let paragraph = Paragraph()
            .add(TextLine(code, "TextFrame.setLineSpacing(float) and TextFrame.setLocation(float, float)")
                .setFontSize(10.8))
            .add(TextLine(font, " are two of the setters"))
        let frame = TextFrame([paragraph]).setLocation(10, 10).setWidth(120)
        let rows = rowsOf(frame, Page(pdf, Letter.PORTRAIT)).baselines
        let step = font.getBodyHeight(12) + font.getLineGap(12)
        #expect(rows.count >= 4, "\(rows.count) rows")
        for i in 1..<rows.count {
            TestSupport.expectNear(step, rows[i] - rows[i - 1], TestSupport.delta, "rows \(i)")
        }
        TestSupport.expectNear(10 + font.getAscent(12), rows[0])
    }

    // A paragraph that starts with a long code span, longer than the text after
    // it, is one empty line below the one before (the review of 11 December
    // 2026: two).
    @Test func aParagraphThatStartsWithLongCodeIsOneLineBelow() throws {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let code = try Font(pdf, CoreFont.COURIER)
        let first = Paragraph(TextLine(font, "one"))
        let second = Paragraph().add(TextLine(code, "someLongFunctionName()").setFontSize(10.8))
            .add(TextLine(font, " is it"))
        TextFrame([first, second]).setLocation(10, 10).setWidth(300).drawOn(Page(pdf, Letter.PORTRAIT))
        let step = font.getBodyHeight(12) + font.getLineGap(12)
        TestSupport.expectNear(2 * step, second.getTextY() - first.getTextY())
        // The top of the paragraph is the top of its text, not of the code
        TestSupport.expectNear(second.getTextY() - font.getAscent(12), second.getY1())
    }

    // At a line spacing below 1 one empty line of that spacing separates two
    // paragraphs: two lines of the grid, not three (the review of 11 December
    // 2026).
    @Test func aLineSpacingBelowOneKeepsOneEmptyLine() {
        for spacing: Float in [0.8, 0.9, 0.99, 1, 1.5] {
            let pdf = TestSupport.newPDF()
            let font = TestSupport.helvetica(pdf)
            let frame = TextFrame([Paragraph(TextLine(font, "one")), Paragraph(TextLine(font, "two"))])
                .setLocation(10, 10).setWidth(300).setLineSpacing(spacing)
            let rows = rowsOf(frame, Page(pdf, Letter.PORTRAIT)).baselines
            let step = (font.getBodyHeight(12) + font.getLineGap(12)) * spacing
            TestSupport.expectNear(2 * step, rows[1] - rows[0], TestSupport.delta, "spacing \(spacing)")
        }
    }

    // A larger text that wraps takes the lines it needs on each row once: 20
    // point rows in a frame of 10 point text are two lines apart, not three
    // (the fuzz of 11 December 2026: the row was put on the grid twice).
    @Test func aLargerTextThatWrapsTakesItsLinesOnce() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let paragraph = Paragraph()
            .add(TextLine(font, String(repeating: "one two three four five ", count: 6)).setFontSize(10))
            .add(TextLine(font, "Big words wrap onto several rows here").setFontSize(20))
        let frame = TextFrame([paragraph]).setLocation(10, 10).setWidth(200)
        let rows = rowsOf(frame, Page(pdf, Letter.PORTRAIT)).baselines
        let step = font.getBodyHeight(10) + font.getLineGap(10)
        let last = rows.count - 1
        TestSupport.expectNear(2 * step, rows[last] - rows[last - 1])
    }

    // No row is drawn past the bottom of a frame of a height, also a row that a
    // larger text wraps onto, or that a joined word of a deeper descent goes
    // on (the fuzz of 11 December 2026: up to 172 points past it).
    @Test func noRowIsDrawnPastTheBottom() {
        var height: Float = 40
        while height <= 160 {
            let pdf = TestSupport.newPDF()
            let font = TestSupport.helvetica(pdf)
            let paragraph = Paragraph()
                .add(TextLine(font, String(repeating: "one two three four five ", count: 6)).setFontSize(10))
                .add(TextLine(font, "Big words wrap onto several rows here and more").setFontSize(20))
            let frame = TextFrame([paragraph]).setWidth(200).setHeight(height)
            let page = Page(pdf, Letter.PORTRAIT)
            var i = 0
            while frame.hasMoreText() && i < 20 {
                frame.setLocation(10, 10)
                let rows = rowsOf(frame, page)
                for r in 1..<max(1, rows.baselines.count) {
                    let bottom = rows.baselines[r] + rows.descents[r]
                    #expect(bottom <= 10 + height, "height \(height), row \(r) ends at \(bottom)")
                }
                i += 1
            }
            height += 7
        }
    }

    // The baselines of a long text in a frame of no height are on the grid to
    // the last: found from the number of the line, not added up row by row.
    @Test func theLinesOfALongTextAreOnTheGrid() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let paragraph = Paragraph(TextLine(font, String(repeating: "word ", count: 20000)))
        let frame = TextFrame([paragraph]).setLocation(0, 0).setWidth(30)
        let rows = rowsOf(frame, Page(pdf, Letter.PORTRAIT)).baselines
        let step = font.getBodyHeight(12) + font.getLineGap(12)
        for (i, y) in rows.enumerated() {
            let want = font.getAscent(12) + Float(i) * step
            #expect(y == want, "row \(i) at \(y), want \(want)")
            if y != want {
                break
            }
        }
    }

    // Text in Japanese that ends in spaces is drawn as it is without them: no
    // row of spaces after it (the fuzz of 11 December 2026).
    @Test func japaneseTextEndingInSpaces() throws {
        let pdf = TestSupport.newPDF()
        let font = try Font(pdf, TestSupport.path("resources/fonts/world/IBMPlexSansJP/IBMPlexSansJP-Regular.otf"))
        var drawn = [String]()
        for text in ["日本語のテキスト", "日本語のテキスト  ", "日本語の  テキスト"] {
            let frame = TextFrame([Paragraph(TextLine(font, text).setFontSize(10))]).setLocation(10, 10)
                .setWidth(22.5)
            final class Pieces {
                var text = ""
            }
            let pieces = Pieces()
            frame.setListener { line, _, _, _ in
                pieces.text += (line.text ?? "") + "|"
            }
            frame.drawOn(Page(pdf, Letter.PORTRAIT))
            drawn.append(pieces.text)
        }
        #expect(drawn[1] == drawn[0])
        #expect(drawn[2] == drawn[0])
    }

    // A paragraph that starts with smaller inline code is one empty line below
    // the one before, as any other: its row was placed for the code and
    // lowered a whole line of the grid for the text after it (11 December
    // 2026, Example_18's list).
    @Test func aParagraphThatStartsWithCodeIsOneLineBelow() throws {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let code = try Font(pdf, CoreFont.COURIER)
        let first = Paragraph(TextLine(font, "one"))
        let second = Paragraph().add(TextLine(code, "code").setFontSize(font.getSize() * 0.9))
            .add(TextLine(font, " and text"))
        TextFrame([first, second]).setLocation(10, 10).setWidth(300).drawOn(Page(pdf, Letter.PORTRAIT))
        let line = font.getBodyHeight(font.getSize()) + font.getLineGap(font.getSize())
        TestSupport.expectNear(2 * line, second.getTextY() - first.getTextY())
        expectOnGrid("the second", font, 10, second.getTextY())
    }

    // A heading in a larger size takes whole lines of the grid of the main text,
    // and so the rows of two frames side by side line up, the first starting
    // with the heading, the second going on with the text (11 December 2026:
    // the columns of Example_17 did not line up).
    @Test func theLinesOfFramesSideBySideLineUp() throws {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let text = "The rows of the text are on the grid of its lines, so that the columns line up. "
        var paragraphs = [Paragraph(TextLine(font, "Heading").setFontSize(24))]
        for i in 0..<6 {
            paragraphs.append(Paragraph(TextLine(font, String(repeating: text, count: i % 3 + 1))))
        }
        final class Rows {
            var baselines = [Float]()
        }
        let rows = Rows()
        let frame = TextFrame(paragraphs).setWidth(150).setHeight(200)
        frame.setListener { _, _, y, _ in
            if rows.baselines.last != y {
                rows.baselines.append(y)
            }
        }
        let page = Page(pdf, Letter.PORTRAIT)
        for x: Float in [10, 200] {
            frame.setLocation(x, 50)
            frame.drawOn(page)
        }
        try #require(rows.baselines.count >= 20 && frame.hasMoreText(), "\(rows.baselines.count) rows")
        for (i, y) in rows.baselines.enumerated() {
            expectOnGrid("row \(i)", font, 50, y)
        }
        // The heading lower than the first line of the grid, as it is taller
        TestSupport.expectNear(50 + font.getAscent(font.getSize()) + font.getBodyHeight(font.getSize())
                + font.getLineGap(font.getSize()), paragraphs[0].getTextY())
    }

    // Draws one paragraph with the alignment in a frame 200 wide at x 10, and returns it.
    private func drawAligned(_ alignment: Alignment, _ text: String, _ width: Float = 200) -> Paragraph {
        let pdf = TestSupport.newPDF()
        let paragraph = Paragraph(TextLine(TestSupport.helvetica(pdf), text))
        paragraph.setTextAlignment(alignment)
        TextFrame([paragraph]).setLocation(10, 10).setWidth(width).drawOn(Page(pdf, Letter.PORTRAIT))
        return paragraph
    }

    // Draws one paragraph in a frame of the width at x 0, and returns how far down its text reaches.
    private func textHeight(_ text: String, _ width: Float) -> Float {
        let pdf = TestSupport.newPDF()
        let paragraph = Paragraph(TextLine(TestSupport.helvetica(pdf), text))
        TextFrame([paragraph]).setLocation(0, 10).setWidth(width).drawOn(Page(pdf, Letter.PORTRAIT))
        return paragraph.getY2() - paragraph.getY1()
    }

    @Test func aRowTakesTheWordsThatFitWithoutTheSpaceAfterThem() {
        let font = TestSupport.helvetica(TestSupport.newPDF())
        let oneRow = textHeight("one two", 300)
        let width = font.stringWidth("one ") + font.stringWidth("two")
        TestSupport.expectNear(oneRow, textHeight("one two", width))
        #expect(textHeight("one two", width - 0.1) > oneRow, "two rows")
        // A word as wide as the frame is not broken.
        TestSupport.expectNear(oneRow, textHeight("Hello", font.stringWidth("Hello")))
    }

    @Test func aRightAlignedParagraphEndsAtTheRightEdge() {
        let font = TestSupport.helvetica(TestSupport.newPDF())
        let paragraph = drawAligned(Alignment.RIGHT, "Hello")
        // The text ends at the right edge; the space after it is past the edge.
        TestSupport.expectNear(210 - font.stringWidth("Hello"), paragraph.getTextX())
        TestSupport.expectNear(210 + font.stringWidth(" "), paragraph.getX2())
    }

    @Test func aCenteredParagraphHasTheSameSpaceOnBothSides() {
        let font = TestSupport.helvetica(TestSupport.newPDF())
        let paragraph = drawAligned(Alignment.CENTER, "Hello")
        TestSupport.expectNear(10 + (200 - font.stringWidth("Hello")) / 2, paragraph.getTextX())
    }

    @Test func aLetterWiderThanTheFrameStartsAtItsLeftWhateverItsAlignment() {
        // Centered or right-aligned, it ran out to the left of the frame
        let font = TestSupport.helvetica(TestSupport.newPDF())
        // WW, a W a row in a frame 10 wide: each W wider than the frame
        #expect(font.stringWidth("W") > 10, "the letter is wider than the frame")
        TestSupport.expectNear(10, drawAligned(Alignment.CENTER, "WW", 10).getTextX())
        TestSupport.expectNear(10, drawAligned(Alignment.RIGHT, "WW", 10).getTextX())
        // A lone W in a frame 5 wide: its row ended at once, and the end of
        // its text line went in an empty row after it, centered at 12.5
        TestSupport.expectNear(10, drawAligned(Alignment.CENTER, "W", 5).getTextX())
        TestSupport.expectNear(10, drawAligned(Alignment.RIGHT, "W", 5).getTextX())
    }

    @Test func aJustifiedParagraphLeavesItsLastRowAsItIs() {
        let text = "one two three four five six seven eight nine ten eleven twelve thirteen"
        let left = drawAligned(Alignment.LEFT, text)
        let justified = drawAligned(Alignment.JUSTIFY, text)
        #expect(left.getY2() - left.getY1() > 20, "more than one row")
        TestSupport.expectNear(left.getY2(), justified.getY2())
        TestSupport.expectNear(left.getX2(), justified.getX2())
    }
    @Test func paragraphsWithALabelAreAList() throws {
        // The label of an item is drawn where the item begins, so that it
        // reads before the text of the item and not after all of the text.
        let memory = MemoryPDF(Compliance.PDF_UA_1)
        memory.pdf.coreFontsInCompliance = true    // Draws in a core font
        memory.pdf.setTitle("Test")
        _ = memory.pdf.setTitle("Title")
        let font = TestSupport.helvetica(memory.pdf)
        var paragraphs = [Paragraph]()
        for (i, text) in ["alpha beta", "gamma delta"].enumerated() {
            paragraphs.append(Paragraph().add(TextLine(font, text))
                    .setListLabel(TextLine(font, "\(i + 1)."), 15.0))
        }
        // A paragraph with no label ends the list.
        paragraphs.append(Paragraph().add(TextLine(font, "epsilon")))
        let frame = TextFrame(paragraphs)
        frame.setLocation(70.0, 50.0)
        frame.setWidth(300.0)
        let page = Page(memory.pdf, Letter.PORTRAIT)
        _ = frame.drawOn(page)
        let content = TestSupport.content(page)
        // The label of an item is drawn before the text of the item.
        #expect(content.range(of: TestSupport.hex("1."))!.lowerBound
                < content.range(of: TestSupport.hex("alpha"))!.lowerBound)
        try memory.pdf.complete()
        let raw = TestSupport.latin1(memory.bytes)
        #expect(raw.components(separatedBy: "/S /L\n").count - 1 == 1)
        #expect(raw.components(separatedBy: "/S /LI\n").count - 1 == 2)
        #expect(raw.components(separatedBy: "/S /Lbl\n").count - 1 == 2)
        #expect(raw.components(separatedBy: "/S /LBody\n").count - 1 == 2)
    }

    // 200 paragraphs of a few lines each, the first word of each its number,
    // p000 to p199, which no other word begins with.
    private func novel(_ font: Font) -> TextFrame {
        var paragraphs = [String]()
        for i in 0..<200 {
            var text = String(format: "p%03d", i)
            for j in 0..<(30 + i % 17) {
                text += " word\(j)"
            }
            paragraphs.append(text)
        }
        return TextFrame(font, paragraphs).setLocation(72, 72).setWidth(468)
    }

    // The page each paragraph starts on, by its number.
    private func pagesOf(_ pages: [Page]) -> [Int] {
        var pageOf = [Int](repeating: -1, count: 200)
        for (p, page) in pages.enumerated() {
            let content = TestSupport.content(page)
            for i in 0..<200 where content.contains(TestSupport.hex(String(format: "p%03d", i))) {
                #expect(pageOf[i] == -1, "paragraph \(i) starts on two pages")
                pageOf[i] = p
            }
        }
        return pageOf
    }

    @Test func aFrameFlowsOntoAsManyPagesAsTheTextNeeds() throws {
        let pdf = TestSupport.newPDF()
        let frame = novel(TestSupport.helvetica(pdf))
        var pages = [Page]()
        frame.drawOn(pdf, &pages, Letter.PORTRAIT)
        #expect(pages.count > 5, "\(pages.count) pages")
        #expect(!frame.hasMoreText())
        // Every paragraph is drawn once, in order, and every page has text.
        let pageOf = pagesOf(pages)
        for i in 0..<200 {
            #expect(pageOf[i] >= 0, "paragraph \(i) is not drawn")
            #expect(i == 0 || pageOf[i] >= pageOf[i - 1], "paragraph \(i) is out of order")
        }
        #expect(pageOf[199] == pages.count - 1)
        // The text keeps the margin of its location at the bottom too: no
        // baseline under 72 points from the bottom of the page.
        let td = try NSRegularExpression(pattern: "[-0-9.]+ ([-0-9.]+) Td\\n")
        var baselines = 0
        for page in pages {
            let content = TestSupport.content(page)
            for m in td.matches(in: content, range: NSRange(content.startIndex..., in: content)) {
                let y = Float(content[Range(m.range(at: 1), in: content)!])!
                #expect(y >= 72, "a baseline at y = \(y)")
                baselines += 1
            }
        }
        #expect(baselines > 100, "\(baselines) baselines")
        // The frame has no height of its own, as before.
        #expect(frame.getHeight() == 0)
    }

    @Test func aFrameWithAHeightHasItOnEveryPage() {
        let pdf = TestSupport.newPDF()
        var tall = [Page]()
        novel(TestSupport.helvetica(pdf)).drawOn(pdf, &tall, Letter.PORTRAIT)
        let frame = novel(TestSupport.helvetica(pdf)).setHeight(300)
        var pages = [Page]()
        let xy = frame.drawOn(pdf, &pages, Letter.PORTRAIT)
        #expect(pages.count > tall.count, "\(pages.count) pages, not more than \(tall.count)")
        #expect(frame.getHeight() == 300)
        TestSupport.expectXY(540, 372, xy)
        // An empty frame needs no page.
        var none = [Page]()
        TestSupport.expectXY(10, 20, TextFrame([Paragraph]()).setLocation(10, 20).drawOn(pdf, &none, Letter.PORTRAIT))
        #expect(none.isEmpty)
    }

    // A paragraph of text lines in the font, each added with add, or with
    // addJoined when it starts with "+", which is not part of its text.
    static func joinedParagraph(_ font: Font, _ texts: [String]) -> Paragraph {
        let paragraph = Paragraph()
        for text in texts {
            if text.hasPrefix("+") {
                paragraph.addJoined(TextLine(font, String(text.dropFirst())))
            } else {
                paragraph.add(TextLine(font, text))
            }
        }
        return paragraph
    }

    private func drawJoined(_ width: Float, _ alignment: Alignment?, _ texts: String...) -> String {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let paragraph = TextFrameTests.joinedParagraph(font, texts)
        if let alignment {
            paragraph.setTextAlignment(alignment)
        }
        let page = Page(pdf, Letter.PORTRAIT)
        TextFrame([paragraph]).setLocation(10, 10).setWidth(width).drawOn(page)
        return TestSupport.content(page)
    }

    @Test func aJoinedTextLineHasNoSpaceBeforeIt() {
        let font = TestSupport.helvetica(TestSupport.newPDF())
        let content = drawJoined(300, nil, "one", "+,", "two")
        let one = TestSupport.positionOf(content, "one")
        let comma = TestSupport.positionOf(content, ",")
        let two = TestSupport.positionOf(content, "two")
        TestSupport.expectNear(one[0] + font.stringWidth("one"), comma[0])
        TestSupport.expectNear(comma[0] + font.stringWidth(", "), two[0])
        TestSupport.expectNear(one[1], two[1])
    }

    @Test func aRowDoesNotBreakInsideAJoinedWord() {
        let font = TestSupport.helvetica(TestSupport.newPDF())
        // "aaa bbb" fits in the row, and "aaa bbbccc" does not, so bbb goes on
        // the next row with the ccc joined to it.
        let width = font.stringWidth("aaa bbb") + 1
        let content = drawJoined(width, nil, "aaa bbb", "+ccc")
        let aaa = TestSupport.positionOf(content, "aaa")
        let bbb = TestSupport.positionOf(content, "bbb")
        let ccc = TestSupport.positionOf(content, "ccc")
        #expect(bbb[1] < aaa[1], "bbb is on the second row")
        TestSupport.expectNear(10, bbb[0])
        TestSupport.expectNear(bbb[1], ccc[1])
        TestSupport.expectNear(bbb[0] + font.stringWidth("bbb"), ccc[0])
    }

    @Test func aJoinedWordWiderThanTheFrameBreaksWhereItIsJoined() {
        let font = TestSupport.helvetica(TestSupport.newPDF())
        let content = drawJoined(font.stringWidth("abc") + 1, nil, "abc", "+def")
        let abc = TestSupport.positionOf(content, "abc")
        let def = TestSupport.positionOf(content, "def")
        #expect(def[1] < abc[1], "def is on the second row")
        TestSupport.expectNear(10, def[0])
    }

    @Test func aSpaceWhereTheyMeetKeepsJoinedTextLinesApart() {
        #expect(drawJoined(300, nil, "one", "two") == drawJoined(300, nil, "one", "+ two"))
        #expect(drawJoined(300, nil, "one ", "two") == drawJoined(300, nil, "one ", "+two"))
    }

    // A U+3000 IDEOGRAPHIC SPACE where two joined text lines of Korean, or of
    // Latin, meet keeps them apart, as a space does; and a joined text line of
    // only U+3000, which has no word, does not stop the frame.
    @Test func anIdeographicSpaceWhereTheyMeetKeepsJoinedTextLinesApart() {
        for words in [["안녕", "세계"], ["one", "two"]] {
            let apart = drawJoined(300, nil, words[0], words[1])
            #expect(drawJoined(300, nil, words[0] + "\u{3000}", "+" + words[1]) == apart)
            #expect(drawJoined(300, nil, words[0], "+\u{3000}" + words[1]) == apart)
        }
        _ = drawJoined(300, nil, "안녕", "+\u{3000}", "+세계")
    }

    @Test func aJustifiedRowDrawsEachWordWithTheSpaceAfterIt() {
        let content = drawJoined(200, Alignment.JUSTIFY,
                "one two three four five six seven eight nine ten eleven twelve thirteen")
        // So that a screen reader and a text extractor see the word breaks;
        // the stretch of the row still places each word.
        #expect(content.contains("<" + TestSupport.hex("one ") + ">"), "\(content)")
        #expect(content.contains("<" + TestSupport.hex("two ") + ">"), "\(content)")
        // The last row is not justified, and is drawn whole, as before
        #expect(content.contains("<" + TestSupport.hex("eight nine ten eleven twelve thirteen")), "\(content)")
    }

    // A paragraph whose link keeps no space after it: Paragraph.spaceMovesToNext
    // moves the space to the start of the text line after the link.
    private func drawLinked(_ width: Float, _ alignment: Alignment) -> String {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let paragraph = Paragraph()
        paragraph.add(TextLine(font, "Please see"))
        paragraph.add(TextLine(font, "our website").setURIAction("https://pdfjet.com"))
        paragraph.add(TextLine(font, "for more details about the library and what it does."))
        paragraph.setTextAlignment(alignment)
        let page = Page(pdf, Letter.PORTRAIT)
        TextFrame([paragraph]).setLocation(10, 10).setWidth(width).drawOn(page)
        return TestSupport.content(page)
    }

    @Test func theSpaceAfterALinkIsDrawn() {
        let font = TestSupport.helvetica(TestSupport.newPDF())
        // In a justified row the space moved to the next text line is drawn
        // after the link; and when the word after the link starts the next row,
        // the row ends with it, justified or not.
        let onOneRow = font.stringWidth("Please see our website for more details") + 5
        let rowEndsAtLink = font.stringWidth("Please see our website") + 5
        #expect(drawLinked(onOneRow, Alignment.JUSTIFY).contains(TestSupport.hex("website ")))
        #expect(drawLinked(rowEndsAtLink, Alignment.JUSTIFY).contains(TestSupport.hex("website ")))
        #expect(drawLinked(rowEndsAtLink, Alignment.LEFT).contains(TestSupport.hex("website ")))
        // A row not justified draws the space at the start of the next text line
        #expect(drawLinked(onOneRow, Alignment.LEFT).contains("<" + TestSupport.hex(" for")))
    }

    @Test func aJustifiedRowDoesNotWidenAJoin() {
        let font = TestSupport.helvetica(TestSupport.newPDF())
        let content = drawJoined(200, Alignment.JUSTIFY,
                "one two three", "+,", "four five six seven eight nine ten eleven twelve")
        let three = TestSupport.positionOf(content, "three")
        let comma = TestSupport.positionOf(content, ",")
        let four = TestSupport.positionOf(content, "four")
        TestSupport.expectNear(three[1], four[1])
        TestSupport.expectNear(three[0] + font.stringWidth("three"), comma[0])
        // The spaces are widened: four is further than one space after the comma.
        #expect(four[0] > comma[0] + font.stringWidth(", ") + 1, "the row is justified")
    }

    // Two text lines, the first in Courier, whose space is wide, and the second
    // in Helvetica, or the other way round when courierFirst is false.
    private static func drawMixed(_ width: Float, _ alignment: Alignment?, _ courierFirst: Bool,
            _ first: String, _ second: String, _ column: Bool) throws -> String {
        let pdf = TestSupport.newPDF()
        let courier = try Font(pdf, CoreFont.COURIER)
        let helvetica = TestSupport.helvetica(pdf)
        let paragraph = Paragraph()
                .add(TextLine(courierFirst ? courier : helvetica, first))
                .add(TextLine(courierFirst ? helvetica : courier, second))
        if let alignment {
            paragraph.setTextAlignment(alignment)
        }
        let page = Page(pdf, Letter.PORTRAIT)
        if column {
            let textColumn = TextColumn()
            textColumn.setWidth(width)
            textColumn.setTextAlignment(alignment ?? Alignment.LEFT)
            textColumn.addParagraph(paragraph)
            textColumn.setLocation(10.0, 10.0)
            textColumn.drawOn(page)
        } else {
            TextFrame([paragraph]).setLocation(10, 10).setWidth(width).drawOn(page)
        }
        return TestSupport.content(page)
    }

    static func checkTheNarrowerSpaceIsUsed(_ column: Bool) throws {
        let courier = try Font(TestSupport.newPDF(), CoreFont.COURIER)
        let helvetica = TestSupport.helvetica(TestSupport.newPDF())
        // Code, then text: the space is Helvetica's, at the start of the text.
        var content = try drawMixed(300, nil, true, "x", "and more", column)
        let x = TestSupport.positionOf(content, "x")
        #expect(content.contains("<" + TestSupport.hex("x") + ">"), "x has no space after it")
        TestSupport.expectNear(x[0] + courier.stringWidth("x"), TestSupport.positionOf(content, " and")[0])
        // Text, then code: the space is still Helvetica's, after the text.
        content = try drawMixed(300, nil, false, "use", "x", column)
        TestSupport.expectNear(TestSupport.positionOf(content, "use")[0] + helvetica.stringWidth("use "),
                TestSupport.positionOf(content, "x")[0])
    }

    static func checkAMovedSpaceDoesNotStartARow(_ column: Bool) throws {
        let courier = try Font(TestSupport.newPDF(), CoreFont.COURIER)
        let content = try drawMixed(courier.stringWidth("aaa") + 5, nil, true, "aaa", "bbb", column)
        let aaa = TestSupport.positionOf(content, "aaa")
        let bbb = TestSupport.positionOf(content, "bbb")
        #expect(bbb[1] < aaa[1], "bbb is on the second row")
        TestSupport.expectNear(10, bbb[0])
        #expect(!content.contains("<" + TestSupport.hex(" bbb")), "bbb has no space before it")
    }

    static func checkAJustifiedRowWidensAMovedSpace(_ column: Bool) throws {
        let courier = try Font(TestSupport.newPDF(), CoreFont.COURIER)
        let helvetica = TestSupport.helvetica(TestSupport.newPDF())
        let content = try drawMixed(150, Alignment.JUSTIFY, true, "x",
                "one two three four five six seven eight nine ten eleven twelve", column)
        let x = TestSupport.positionOf(content, "x")
        let one = TestSupport.positionOf(content, column ? " one" : "one")
        let two = TestSupport.positionOf(content, "two")
        // Where one and two start; a text column draws the space before one with it.
        let oneStart = column ? one[0] + helvetica.stringWidth(" ") : one[0]
        TestSupport.expectNear(x[1], one[1])
        // The space before one, which Courier's text line left to it, is as
        // wide as the space after it: both are widened alike.
        let before = oneStart - (x[0] + courier.stringWidth("x"))
        let after = two[0] - (oneStart + helvetica.stringWidth("one"))
        #expect(before > helvetica.stringWidth(" ") + 0.1, "the row is justified")
        TestSupport.expectNear(after, before)
    }

    @Test func theSpaceBetweenTwoTextLinesIsTheNarrowerOfTheirSpaces() throws {
        try TextFrameTests.checkTheNarrowerSpaceIsUsed(false)
    }

    @Test func aMovedSpaceDoesNotStartARow() throws {
        try TextFrameTests.checkAMovedSpaceDoesNotStartARow(false)
    }

    @Test func aJustifiedRowWidensAMovedSpace() throws {
        try TextFrameTests.checkAJustifiedRowWidensAMovedSpace(false)
    }

    static func checkALinkEndsBeforeTheSpaceAfterIt(_ column: Bool) throws {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let paragraph = Paragraph()
                .add(TextLine(font, "see the link").setURIAction("https://pdfjet.com").setUnderline(true))
                .add(TextLine(font, "after it"))
        let page = Page(pdf, Letter.PORTRAIT)
        if column {
            let textColumn = TextColumn()
            textColumn.setWidth(300)
            textColumn.addParagraph(paragraph)
            textColumn.setLocation(10.0, 10.0)
            textColumn.drawOn(page)
        } else {
            TextFrame([paragraph]).setLocation(10, 10).setWidth(300).drawOn(page)
        }
        let content = TestSupport.content(page)
        // The underlined text ends at the word, and the space is the text's after it.
        #expect(content.contains(TestSupport.hex("link") + ">"), "\(content)")
        #expect(content.contains("<" + TestSupport.hex(" after")), "\(content)")
    }

    @Test func aLinkEndsBeforeTheSpaceAfterIt() throws {
        try TextFrameTests.checkALinkEndsBeforeTheSpaceAfterIt(false)
    }

    // A link that ends a paragraph has the space that every word has after it:
    // its underline stopped one space after the word (14 October 2026).
    @Test func theUnderlineOfTheLastWordStopsAtTheWord() throws {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let paragraph = Paragraph()
                .add(TextLine(font, "Tell the"))
                .add(TextLine(font, "users").setURIAction("https://pdfjet.com").setUnderline(true))
        let page = Page(pdf, Letter.PORTRAIT)
        TextFrame([paragraph]).setLocation(10, 10).setWidth(300).drawOn(page)
        let content = TestSupport.content(page)
        let line = try #require(content.firstMatch(of: /([0-9.]+) [0-9.]+ m\n([0-9.]+) [0-9.]+ l/),
                "no underline:\n\(content)")
        let x1 = try #require(Float(String(line.1)))
        let x2 = try #require(Float(String(line.2)))
        TestSupport.expectNear(font.stringWidth(font.getSize(), "users"), x2 - x1)
    }

    // Every text line is one word joined to the word before it, so the width
    // of the words joined to a word was measured over and over. Four times as
    // many lines take about four times the time, not sixteen; the two times
    // are measured in the same run, the shortest of three each, so that a
    // busy computer slows both (a limit of 3 s failed under a fuzzer's load,
    // 9 October 2026). Half the lines of the other ports, as a debug build
    // takes about 4 seconds for 20000; without the measure in linear time
    // it took 704. At most twelve times, as in the other ports: a limit of
    // ten failed at 10.4 on a slow runner of the CI (29 October 2026), and
    // measuring over and over again would take sixteen.
    @Test func manyJoinedTextLinesAreMeasuredInLinearTime() {
        let small = joinedLinesTime(2500)
        let large = joinedLinesTime(10000)
        #expect(large <= small * 12, "10000 joined lines took \(large), and 2500 \(small)")
    }

    // The shortest of three times a paragraph of the joined lines is drawn.
    private func joinedLinesTime(_ count: Int) -> Duration {
        var shortest = Duration.seconds(1_000_000)
        for _ in 0..<3 {
            let pdf = TestSupport.newPDF()
            let font = TestSupport.helvetica(pdf)
            let paragraph = Paragraph(TextLine(font, "word"))
            for _ in 0..<count {
                paragraph.addJoined(TextLine(font, "x"))
            }
            let page = Page(pdf, Letter.PORTRAIT)
            let frame = TextFrame([paragraph]).setLocation(10, 10).setWidth(300)
            let elapsed = ContinuousClock().measure {
                frame.drawOn(page)
            }
            shortest = min(shortest, elapsed)
        }
        return shortest
    }

    // A word wider than the frame is cut between its characters as TextBlock
    // cuts one: never before a Thai vowel that stays with the letter before
    // it, nor after one written before its letter. TextFrame cut after any
    // code point and drew a row "าษาไ" (review of 11 October 2026, #14).
    @Test
    func cutsAWordWhereTextBlockDoes() throws {
        let font = try Font(TestSupport.newPDF(), TestSupport.path("fonts/IBMPlexSansThai/IBMPlexSansThai-Regular.otf"))
        font.setSize(12)
        let word = "ภาษาไทยภาษาไทยภาษาไทย"
        let textLine = TextLine(font, word)
        for w in 1...120 {
            let frame = TextFrame([Paragraph]()).setWidth(Float(w))
            var rest = word
            while !rest.isEmpty {
                let end = frame.headThatFits(textLine, rest)
                let head = String(rest.unicodeScalars[..<end])
                let tail = String(rest.unicodeScalars[end...])
                if TextBlock.isLeadingVowel(head.unicodeScalars.last!.value) && !tail.isEmpty {
                    Issue.record("width \(w): \(head) ends on a vowel written before its letter")
                    return
                }
                rest = tail
                if let first = rest.unicodeScalars.first, TextBlock.staysWithPrevious(first) {
                    Issue.record("width \(w): \(rest) starts a row on a vowel that stays with the letter before it")
                    return
                }
            }
        }
    }

    // A word too wide for the frame breaks at a soft hyphen, the row ending with
    // a hyphen, and no soft hyphen is drawn (review of 11 October 2026, #21).
    @Test func breaksAWordAtASoftHyphen() throws {
        let font = TestSupport.helvetica(TestSupport.newPDF())
        let content = drawJoined(TestSupport.softHyphenWidth(font), nil, TestSupport.softHyphenWord)
        #expect(content.contains(TestSupport.hex("Donaudampf-")), "no row of Donaudampf-: \(content)")
        let regex = try NSRegularExpression(pattern: "<([0-9A-F]+)>")
        let range = NSRange(content.startIndex..., in: content)
        for match in regex.matches(in: content, range: range) {
            let digits = Array((content as NSString).substring(with: match.range(at: 1)))
            for i in stride(from: 0, to: digits.count - 1, by: 2) where digits[i] == "A" && digits[i + 1] == "D" {
                Issue.record("a soft hyphen is drawn: \(content)")
            }
        }
    }

    // Returns the rows of text that a core font drew on the page, one text line
    // each, in the order they were drawn: the baseline of each, from the top
    // of the page, and its text.
    private func rowsOf(_ page: Page) -> [(y: Float, text: String)] {
        var rows = [(y: Float, text: String)]()
        for m in TestSupport.content(page).matches(of: /([0-9.]+) ([0-9.]+) Td\n\[<([0-9A-F]*)>\] TJ/) {
            let hex = Array(m.3)
            var text = ""
            var i = 0
            while i + 2 <= hex.count {
                text.unicodeScalars.append(Unicode.Scalar(UInt8(String(hex[i..<(i + 2)]), radix: 16)!))
                i += 2
            }
            rows.append((page.getHeight() - Float(String(m.2))!, text))
        }
        return rows
    }

    // A frame that breaks inside a text line ends below the last row it drew
    // of it: getTextBottom gave the bottom of the last whole text line, here
    // the top of the frame, as if nothing were drawn (the review of 28 October
    // 2026).
    @Test func getTextBottomIsTheBottomOfTheLastRowWhenTheFrameBreaksInsideATextLine() throws {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let words = (1...400).map { String($0) }.joined(separator: " ")
        let frame = TextFrame(font, [words]).setWidth(200).setHeight(100)
        let descent = font.getDescent(font.getSize())
        var next = 1    // The number of the word the frame draws next
        for y: Float in [100, 300] {
            let page = Page(pdf, Letter.PORTRAIT)
            frame.setLocation(10, y).drawOn(page)
            let rows = rowsOf(page)
            try #require(rows.count >= 2, "at \(y): \(rows.count) rows")
            // The frame goes on with the word after the last one it drew.
            #expect(rows[0].text.split(separator: " ").first.map(String.init) == String(next))
            let last = rows[rows.count - 1]
            TestSupport.expectNear(last.y + descent, frame.getTextBottom(), TestSupport.delta,
                    "the bottom of the last row")
            #expect(frame.getTextBottom() > y + 90 && frame.getTextBottom() <= y + 100,
                    "at \(y): the text of the frame ends at \(frame.getTextBottom())")
            next = Int(String(last.text.split(separator: " ").last!))! + 1
        }
    }

    // A font that kerns a space with the letters beside it, as Source Serif 4
    // does T, V, W and Y, made a justified row too wide: it was measured whole,
    // with the kerning, and its words placed one by one, without it, so the
    // rows ended past the right edge (the review of 28 October 2026).
    @Test func aJustifiedRowInAKernedFontEndsAtTheRightEdge() throws {
        let pdf = TestSupport.newPDF()
        let font = try Font(pdf, TestSupport.open("tests/fonts/SourceSerif4-Regular.ttf"))
        font.setKernPairs(true)
        font.setSize(14)
        let text = "A Vote Was Taken Yesterday To Vary The Way We Work, and To Try It Today: " +
                "We Vote, You Wait, They Vary It, We Try Again, Today, Tomorrow, Yesterday."
        let paragraph = Paragraph().add(TextLine(font, text)).setTextAlignment(Alignment.JUSTIFY)
        let page = Page(pdf, Letter.PORTRAIT)
        TextFrame([paragraph]).setLocation(40, 40).setWidth(300).drawOn(page)
        // Each word of a justified row is drawn at a location of its own, and
        // the last row whole, at one: the last location of a row is its last
        // word's.
        let words = text.components(separatedBy: " ")
        let locations = TestSupport.content(page).matches(of: /([0-9.]+) ([0-9.]+) Td/).map {
            (x: Float(String($0.1))!, y: String($0.2))
        }
        var rows = 0
        for i in 0..<(locations.count - 1) where locations[i + 1].y != locations[i].y {
            TestSupport.expectNear(340, locations[i].x + font.stringWidth(14, words[i]), TestSupport.delta,
                    "the end of the row of \(words[i])")
            rows += 1
        }
        #expect(rows >= 2, "\(rows) justified rows")
    }

    // A text line wrapped into rows keeps its destination, in a TextFrame and
    // a TextColumn, and the destination is where the text line starts: a link
    // to it failed the document (the review of 30 October 2026).
    @Test func aWrappedTextLineKeepsItsDestination() throws {
        for column in [false, true] {
            let memory = MemoryPDF()
            let font = TestSupport.helvetica(memory.pdf)
            let page = Page(memory.pdf, Letter.PORTRAIT)
            TextLine(font, "Go").setGoToAction("there").setLocation(50, 50).drawOn(page)
            let line = TextLine(font, "one two three four five six seven").setDestination("there")
            let paragraph = Paragraph().add(line)
            if column {
                let textColumn = TextColumn()
                textColumn.setWidth(60)
                textColumn.setLocation(100, 200)
                textColumn.addParagraph(paragraph)
                textColumn.drawOn(page)
            } else {
                TextFrame([paragraph]).setLocation(100, 200).setWidth(60).drawOn(page)
            }
            try memory.pdf.complete()
            let file = TestSupport.latin1(memory.bytes)
            #expect(file.components(separatedBy: "/Dest [").count - 1 == 1, "\(file)")
            // The first row, a font size above its baseline, and not the last
            let y = page.getHeight() - (paragraph.getTextY() - font.getSize())
            let tail = try #require(file.components(separatedBy: "/XYZ 0 ").last)
            let got = try #require(Float(tail.components(separatedBy: " ")[0]))
            #expect(abs(got - y) < 0.1)
        }
    }

    @Test func aDestinationNameUsedTwiceGoesToTheFirst() throws {
        let memory = MemoryPDF()
        let font = TestSupport.helvetica(memory.pdf)
        let page = Page(memory.pdf, Letter.PORTRAIT)
        TextLine(font, "Go").setGoToAction("x").setLocation(50, 50).drawOn(page)
        TextLine(font, "first").setDestination("x").setLocation(50, 100 + font.getSize()).drawOn(page)
        TextLine(font, "second").setDestination("x").setLocation(50, 200 + font.getSize()).drawOn(page)
        try memory.pdf.complete()
        #expect(TestSupport.latin1(memory.bytes).contains("/XYZ 0 692 0]"))
    }

    // A word broken into thousands of rows, with a text line joined to it,
    // looked through the whole word for each row: quadratic time.
    @Test func aLongWordJoinedToTheNextIsDrawnInLinearTime() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let letters = 40000
        let markup = Markup(font, font, font, font, font)
        let paragraphs = [
            letters: markup.paragraph("**" + String(repeating: "x", count: letters) + "**y"),
            2 * letters: markup.paragraph("**" + String(repeating: "x", count: 2 * letters) + "**y"),
        ]
        expectLinearTime(letters) { n in
            TextFrame([paragraphs[n]!]).setLocation(10, 10).setWidth(300).drawOn(nil)
        }
    }

    // Each frame drawn copied the words left of the text line, in the other
    // ports.
    @Test func manyFramesOfOneTextLineAreDrawnInLinearTime() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let words = 20000
        let texts = [words: String(repeating: "word ", count: words), 2 * words: String(repeating: "word ",
                count: 2 * words)]
        expectLinearTime(words) { n in
            let frame = TextFrame([Paragraph().add(TextLine(font, texts[n]!))])
                    .setLocation(10, 10).setWidth(300).setHeight(60)
            while frame.hasMoreText() {
                frame.drawOn(Page(pdf, Letter.PORTRAIT, false))
            }
        }
    }

    // Measured, the text is kept for the frame that draws it.
    @Test func measuringInsideATextLineKeepsItsWords() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let text = String(repeating: "alpha ", count: 39) + "alpha"
        let frame = TextFrame([Paragraph().add(TextLine(font, text))]).setLocation(10, 10).setWidth(100).setHeight(40)
        frame.drawOn(Page(pdf, Letter.PORTRAIT))
        frame.drawOn(nil)
        let second = Page(pdf, Letter.PORTRAIT)
        frame.drawOn(second)
        #expect(TestSupport.content(second).contains(TestSupport.hex("alpha")))
    }

    // A row is below the row before it, or the top of the frame, by its tallest
    // text: a 48 point word after 12 point text rose out of the frame. It is
    // lowered to the line of the grid that leaves it room.
    @Test func aLargerWordLowersItsRow() throws {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let paragraph = Paragraph().add(TextLine(font, "a").setFontSize(12)).add(TextLine(font, "B").setFontSize(48))
        let frame = TextFrame([paragraph]).setLocation(10, 100).setWidth(300)
        frame.drawOn(Page(pdf, Letter.PORTRAIT))
        let step = font.getBodyHeight(12) + font.getLineGap(12)
        let lines = ((font.getAscent(48) - font.getAscent(12)) / step).rounded(.up)
        let want = 100 + font.getAscent(12) + lines * step
        #expect(paragraph.getTextY() >= 100 + font.getAscent(48))
        TestSupport.expectNear(want, paragraph.getTextY())
        TestSupport.expectNear(want + font.getDescent(48), paragraph.getY2())
        TestSupport.expectNear(want + font.getDescent(48), frame.getTextBottom())
        // Words of one size in two fonts stay on the baseline of the first
        let mono = try Font(pdf, CoreFont.COURIER)
        let even = Paragraph().add(TextLine(font, "a")).add(TextLine(mono, "b"))
        TextFrame([even]).setLocation(10, 100).setWidth(300).drawOn(Page(pdf, Letter.PORTRAIT))
        #expect(even.getTextY() == 100 + font.getAscent(font.getSize()))
    }

    // Rows of text with smaller code in it are evenly apart wherever the code
    // falls: a row that started with code was lowered for the text after it,
    // and one after a row that ended in code was closer, spaced by the code's
    // height (the CHANGELOG through md2pdf, 4 November 2026). A row is spaced
    // by the tallest text of the row before it.
    @Test func rowsWithSmallerCodeAreEvenlyApart() throws {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let code = TestSupport.helvetica(pdf)
        let paragraph = Paragraph()
        for _ in 0..<8 {
            paragraph.add(TextLine(font, "words of text here").setFontSize(12))
            paragraph.add(TextLine(code, "code").setFontSize(10.8))
        }
        let td = try NSRegularExpression(pattern: "[-0-9.]+ ([-0-9.]+) Td\\n")
        for width: Float in [60, 75, 90, 120] {
            let page = Page(pdf, Letter.PORTRAIT)
            TextFrame([paragraph]).setLocation(10, 100).setWidth(width).drawOn(page)
            let content = TestSupport.content(page)
            var rows = [Double]()
            for m in td.matches(in: content, range: NSRange(content.startIndex..., in: content)) {
                let y = Double(content[Range(m.range(at: 1), in: content)!])!
                if rows.last != y {
                    rows.append(y)
                }
            }
            #expect(rows.count >= 4, "width \(width): \(rows.count) rows")
            let want = Double(font.getBodyHeight(12) + font.getLineGap(12))
            for i in 1..<max(1, rows.count) {
                let gap = rows[i - 1] - rows[i]
                #expect(abs(gap - want) <= 0.02, "width \(width): rows \(i - 1) and \(i) \(gap) apart, want \(want)")
            }
        }
    }

    // A larger word makes its own row taller, not the rows after it: its row
    // and the row after it are whole lines of the grid apart, the rows after
    // that one line (6 December 2026: a 24 pt word in 11 pt text left an empty
    // line's room under its row).
    @Test func aLargerWordMakesOnlyItsOwnRowTaller() throws {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let big = TestSupport.helvetica(pdf)
        let paragraph = Paragraph()
        paragraph.add(TextLine(font, "Some words of text before the ").setFontSize(11))
        paragraph.add(TextLine(big, "BIG").setFontSize(24))
        paragraph.add(TextLine(font, " word, and many more words after it, so that the paragraph wraps"
                + " into several rows of text in a narrow frame.").setFontSize(11))
        let page = Page(pdf, Letter.PORTRAIT)
        TextFrame([paragraph]).setLocation(10, 100).setWidth(160).drawOn(page)
        let content = TestSupport.content(page)
        let td = try NSRegularExpression(pattern: "[-0-9.]+ ([-0-9.]+) Td\\n")
        var rows = [Double]()
        for m in td.matches(in: content, range: NSRange(content.startIndex..., in: content)) {
            let y = Double(content[Range(m.range(at: 1), in: content)!])!
            if rows.last != y {
                rows.append(y)
            }
        }
        try #require(rows.count >= 5, "\(rows.count) rows")
        let advance = Double(font.getBodyHeight(11) + font.getLineGap(11))
        // The word on the second row: that row lowered for it by whole lines of
        // the grid, the third under it by whole lines, the rest one line apart
        let lowered = (rows[0] - rows[1]) / advance
        #expect(lowered > 1.99 && abs(lowered - lowered.rounded()) < 0.002, "lowered \(lowered)")
        let under = (rows[1] - rows[2]) / advance
        #expect(under > 0.99 && abs(under - under.rounded()) < 0.002, "under \(under)")
        for i in 3..<rows.count {
            let gap = rows[i - 1] - rows[i]
            #expect(abs(gap - advance) <= 0.02, "rows \(i - 1) and \(i) \(gap) apart, want \(advance)")
        }
    }

    // A word a little taller than the main text, in a font of less descent
    // (Times 11 among Courier 11): the rows after it no closer than the main
    // text's advance (6 December 2026, a word in Gentium among Domitian).
    @Test func aWordALittleTallerDoesNotBringTheNextRowCloser() throws {
        let pdf = TestSupport.newPDF()
        let font = try Font(pdf, CoreFont.COURIER)
        let word = try Font(pdf, CoreFont.TIMES_ROMAN)
        let below = { (f: Font) -> Float in f.getBodyHeight(11) + f.getLineGap(11) - f.getAscent(11) }
        try #require(word.getAscent(11) > font.getAscent(11)
                && word.getBodyHeight(11) + word.getLineGap(11) > font.getBodyHeight(11) + font.getLineGap(11)
                && below(word) < below(font), "the fonts no longer make the case")
        let paragraph = Paragraph()
        paragraph.add(TextLine(word, "Word").setFontSize(11))
        paragraph.add(TextLine(font, " and many more words after it, so that the paragraph wraps into"
                + " several rows.").setFontSize(11))
        let page = Page(pdf, Letter.PORTRAIT)
        TextFrame([paragraph]).setLocation(10, 100).setWidth(200).drawOn(page)
        let content = TestSupport.content(page)
        let td = try NSRegularExpression(pattern: "[-0-9.]+ ([-0-9.]+) Td\\n")
        var rows = [Double]()
        for m in td.matches(in: content, range: NSRange(content.startIndex..., in: content)) {
            let y = Double(content[Range(m.range(at: 1), in: content)!])!
            if rows.last != y {
                rows.append(y)
            }
        }
        try #require(rows.count >= 3, "\(rows.count) rows")
        let advance = Double(font.getBodyHeight(11) + font.getLineGap(11))
        for i in 1..<rows.count {
            let gap = rows[i - 1] - rows[i]
            #expect(abs(gap - advance) <= 0.02, "rows \(i - 1) and \(i) \(gap) apart, want \(advance)")
        }
    }

    // The alternate description of a text line in a paragraph, of a tagged
    // document, is of one Span among the words, however many rows it wraps into.
    @Test func aTextLineInATaggedParagraphKeepsItsDescription() throws {
        let memory = MemoryPDF(Compliance.PDF_UA_1)
        memory.pdf.setTitle("Test")
        let font = try TestSupport.plexSans(memory.pdf)
        let paragraph = Paragraph().add(TextLine(font, "Before"))
                .add(TextLine(font, "H2O is a very long formula").setAltDescription("Water"))
                .add(TextLine(font, "after"))
        let page = Page(memory.pdf, Letter.PORTRAIT)
        TextFrame([paragraph]).setLocation(10, 10).setWidth(60).drawOn(page)
        #expect(TestSupport.content(page).components(separatedBy: "/Span <</MCID").count - 1 >= 2)
        try memory.pdf.complete()
        let raw = TestSupport.latin1(memory.bytes)
        #expect(raw.components(separatedBy: "/S /Span").count - 1 == 1)
        #expect(raw.components(separatedBy: "/Alt ").count - 1 == 1)
    }

    // Spaces in code are as they are written: `a  b` was a b.
    @Test func codeKeepsItsSpaces() {
        #expect(TextFrame.splitKeepingSpaces("a  b") == ["a ", "b"])
        #expect(TextFrame.splitKeepingSpaces("a   b") == ["a  ", "b"])
        #expect(TextFrame.splitKeepingSpaces(" a b  ") == [" a", "b "])
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let page = Page(pdf, Letter.PORTRAIT)
        TextFrame([Markup(font, font, font, font, font).paragraph("x `a  b` y z  w")])
                .setLocation(10, 10).setWidth(300).drawOn(page)
        let content = TestSupport.content(page)
        #expect(content.contains(TestSupport.hex("a  b ")), "\(content)")
        #expect(content.contains(TestSupport.hex("y z w")), "\(content)")
    }

    @Test func anEmptyParagraphStartsWithNothing() {
        #expect(!Paragraph().startsWith("a"))
        #expect(!Paragraph().startsWith(""))
    }

    // A larger word lowers its row: when that takes the row past the height of
    // the frame, the word stays for the next frame, and the row is drawn without it.
    @Test func aLargerWordThatLowersARowOutOfTheFrameStaysForTheNextFrame() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        font.setSize(10)
        let big = TestSupport.helvetica(pdf)
        big.setSize(40)
        let page = Page(pdf, Letter.PORTRAIT)
        func paragraphs(_ words: [TextLine]) -> [Paragraph] {
            let second = Paragraph()
            for word in words {
                second.add(word)
            }
            return [Paragraph(TextLine(font, "one")), second]
        }
        let sized = paragraphs([TextLine(font, "two")])
        TextFrame(sized).setLocation(10, 10).setWidth(300).drawOn(page)
        let height = sized[1].getY2() - 10 + 1

        let frame = TextFrame(paragraphs([TextLine(font, "two"), TextLine(big, "BIG")]))
                .setLocation(10, 10).setWidth(300)
        frame.setHeight(height)
        frame.drawOn(page)
        #expect(frame.getTextBottom() <= 10 + height)
        #expect(frame.hasMoreText())
        frame.setLocation(10, 100)
        frame.setHeight(100)
        frame.drawOn(page)
        #expect(!frame.hasMoreText())
    }

    // The matrix of SVG text keeps a small scale: hundredths made 0.075 come out
    // as 0.08, and 0.004 as nothing.
    @Test func svgTextKeepsTheScaleOfItsMatrix() {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        page.showSVGText(TestSupport.helvetica(pdf), "a", [0.075, 0, 0, 0.004, 1.5, 2])
        #expect(TestSupport.latin1(page.buf).contains("0.075 0 0 0.004 1.5 2 Tm"))
    }

    // The size of SVG text keeps a small value: 0.125 came out as 0.13, and 0.004 as nothing.
    @Test func svgTextKeepsItsFontSize() {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        page.drawSVGText(TestSupport.helvetica(pdf), 0.125, [SVGTextPiece(text: "a", matrix: [1, 0, 0, 1, 0, 0])], 0)
        #expect(TestSupport.latin1(page.buf).contains(" 0.125 Tf"))
    }

    // The baselines of the rows a frame draws, as its listener is told them
    private func baselines(_ lineSpacing: Float?) -> [Float] {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let text = Paragraph(TextLine(font, "one two three four five six seven eight nine ten"))
        let frame = TextFrame([text]).setLocation(10, 10).setWidth(60)
        if let lineSpacing {
            frame.setLineSpacing(lineSpacing)
        }
        var ys = [Float]()
        frame.setListener { _, _, y, _ in
            if ys.isEmpty || ys[ys.count - 1] != y {
                ys.append(y)
            }
        }
        frame.drawOn(Page(pdf, Letter.PORTRAIT))
        return ys
    }

    @Test func lineSpacingOfOneIsTheLayoutAsItWas() {
        let before = baselines(nil)
        #expect(before.count >= 3)
        #expect(baselines(1) == before)
        #expect(baselines(Float.nan) == before)
    }

    // The line spacing spaces the rows, and the empty line between two
    // paragraphs is one line of the same spacing.
    @Test func lineSpacingSpacesTheRowsAndTheEmptyLine() {
        let one = baselines(nil)
        let two = baselines(2)
        TestSupport.expectNear(2 * (one[1] - one[0]), two[1] - two[0])
        let most = baselines(10)
        TestSupport.expectNear(3 * (one[1] - one[0]), most[1] - most[0])   // at most 3
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let first = Paragraph(TextLine(font, "one"))
        let second = Paragraph(TextLine(font, "two"))
        TextFrame([first, second]).setLocation(10, 10).setWidth(300).setLineSpacing(2)
            .drawOn(Page(pdf, Letter.PORTRAIT))
        TestSupport.expectNear(2 * (two[1] - two[0]), second.getY1() - first.getY1())
    }

    @Test func theListenerIsToldOfEachPieceDrawnWithItsSourceAndNotOfMeasuring() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let plain = TextLine(font, "Some words, ")
        let bold = TextLine(font, "then more words")
        let text = Paragraph(plain)
        text.add(bold)
        let frame = TextFrame([text]).setLocation(10, 10).setWidth(70)
        var drawn = [ObjectIdentifier: String]()
        var xs = [Float]()
        frame.setListener { line, x, _, source in
            if let source {
                drawn[ObjectIdentifier(source), default: ""] += line.getText() ?? ""
            }
            xs.append(x)
        }
        frame.drawOn(nil)
        #expect(drawn.isEmpty)
        frame.drawOn(Page(pdf, Letter.PORTRAIT))
        #expect(drawn[ObjectIdentifier(plain)]?.replacingOccurrences(of: " ", with: "") == "Somewords,")
        #expect(drawn[ObjectIdentifier(bold)]?.replacingOccurrences(of: " ", with: "") == "thenmorewords")
        TestSupport.expectNear(10, xs[0])
    }

    // The pieces a frame of the width at x 10 tells its listener of, and
    // their baselines
    private func pieces(_ pdf: PDF, _ paragraphs: [Paragraph], _ width: Float, _ lineSpacing: Float)
            -> (texts: [String], ys: [Float]) {
        let frame = TextFrame(paragraphs).setLocation(10, 10).setWidth(width).setLineSpacing(lineSpacing)
        var texts = [String]()
        var ys = [Float]()
        frame.setListener { line, _, y, _ in
            texts.append(line.getText() ?? "")
            ys.append(y)
        }
        frame.drawOn(Page(pdf, Letter.PORTRAIT))
        return (texts, ys)
    }

    // The empty rows of <br><br> are as far apart as the rows of text, with
    // the line spacing too.
    @Test func lineSpacingSpacesTheEmptyRowsOfLineBreaks() throws {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let markup = Markup(font, font, font, font, font)
        for spacing: Float in [1, 2] {
            let (texts, ys) = pieces(pdf, [markup.paragraph("one<br><br>two<br>three")], 300, spacing)
            try #require(ys.count == 3, "\(texts)")
            TestSupport.expectNear(2 * (ys[2] - ys[1]), ys[1] - ys[0], TestSupport.delta,
                    "one to two at spacing \(spacing)")
        }
    }

    // A word joined to a letter wider than the frame was drawn whole on the
    // letter's row, far past the right edge: room was kept for it, though it
    // was never measured. It goes on the next row, broken as it needs.
    @Test func aWordJoinedToALetterWiderThanTheFrameIsBrokenOnTheNextRows() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        for first in ["W", "i"] {
            let paragraph = Paragraph(TextLine(font, first)).addJoined(TextLine(font, "ords next"))
            let (texts, _) = pieces(pdf, [paragraph], 5, 1)
            for text in texts {
                #expect(text.trimmingCharacters(in: .whitespaces).unicodeScalars.count <= 1,
                        "\(first): a piece of more than one letter in a frame 5 wide: \(texts)")
            }
        }
    }

    // A text line whose first word goes on the next row leaves an empty part
    // at the end of the row, which draws nothing, and the listener is not
    // told of it.
    @Test func theListenerIsNotToldOfAnEmptyPiece() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let paragraph = Paragraph(TextLine(font, "Some words "))
        paragraph.add(TextLine(font, "boldly here"))
        let (texts, _) = pieces(pdf, [paragraph], font.stringWidth(font.getSize(), "Some words") + 1, 1)
        #expect(!texts.contains(""), "an empty piece in \(texts)")
        #expect(texts.joined().replacingOccurrences(of: " ", with: "") == "Somewordsboldlyhere")
    }

    // A letter with more combining marks than a row is measured in at once,
    // and wider than the frame, is drawn whole, with every mark, on a row of
    // its own.
    @Test func aLetterWithManyMarksWiderThanTheFrameKeepsThemAll() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let letter = "W" + String(repeating: "\u{0301}", count: 300)
        let (texts, _) = pieces(pdf, [Paragraph(TextLine(font, letter + " end"))], 5, 1)
        #expect(texts.first.map { Array($0.unicodeScalars) } == Array((letter + " ").unicodeScalars))
        #expect(Array(texts.joined().unicodeScalars) == Array((letter + " end ").unicodeScalars))
    }

    // skip goes past what fits as drawOn(page) does, drawing nothing: the
    // next drawOn goes on from the same place (5 December 2026, for columns
    // balanced).
    @Test func skipGoesOnAsDrawOnDoes() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let words = String(repeating: "Words of a column, a line of them, and more words after. ", count: 12)
        func frame(_ text: String, _ width: Float, _ height: Float) -> TextFrame {
            let frame = TextFrame([Paragraph(TextLine(font, text)), Paragraph(TextLine(font, text))])
            frame.setLocation(10, 10)
            frame.setWidth(width)
            frame.setHeight(height)
            return frame
        }
        let drawn = frame(words, 150, 80)
        let skipped = frame(words, 150, 80)
        let page = Page(pdf, Letter.PORTRAIT)
        var columns = 0
        while drawn.hasMoreText() {
            let a = drawn.drawOn(page)
            let b = skipped.skip()
            #expect(a == b)
            #expect(drawn.getTextBottom() == skipped.getTextBottom())
            #expect(drawn.hasMoreText() == skipped.hasMoreText())
            columns += 1
        }
        #expect(columns > 3, "the text in \(columns) columns")
        // Measuring keeps the place; skipping does not
        let measured = frame("one two three", 300, 100)
        measured.drawOn(nil)
        #expect(measured.hasMoreText())
        measured.skip()
        #expect(!measured.hasMoreText())
    }

    // Draws a paragraph of 10 pt text, one of the size, and one of 10 pt text
    // again, each one line, and returns their baselines.
    private func threeRows(_ size: Float, _ gap: Float? = nil) -> [Float] {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let text = "The text of the paragraph, longer than the name"
        let name = Paragraph(TextLine(font, "Name").setFontSize(size))
        let frame = TextFrame([Paragraph(TextLine(font, text).setFontSize(10)), name,
                               Paragraph(TextLine(font, text).setFontSize(10))]).setLocation(10, 10).setWidth(400)
        if let gap = gap {
            frame.setParagraphGap(gap)
        }
        let rows = rowsOf(frame, Page(pdf, Letter.PORTRAIT)).baselines
        #expect(rows.count == 3)
        return rows
    }

    // A paragraph a little larger than the text, a name of 13 points among
    // paragraphs of 10, is on the next line but one, as a paragraph of the
    // text is: the empty lines above and below it take what it rises above the
    // text and reaches below it. Each such paragraph took two lines more, so a
    // notice of eight names ran past the bottom of the page (the benchmark of
    // 12 December 2026).
    @Test func aSlightlyLargerParagraphTakesNoMoreLines() {
        let font = TestSupport.helvetica(TestSupport.newPDF())
        let step = font.getBodyHeight(10) + font.getLineGap(10)
        let rows = threeRows(13)
        TestSupport.expectNear(2 * step, rows[1] - rows[0])
        TestSupport.expectNear(2 * step, rows[2] - rows[1])
    }

    // A heading much larger than the text still goes lower by whole lines, for
    // what it rises above the text past half the empty line, the rows on the
    // grid; the text after it is on the next line but one, the empty line
    // taking the little it reaches below the text.
    @Test func aMuchLargerParagraphTakesWholeLines() {
        let font = TestSupport.helvetica(TestSupport.newPDF())
        let step = font.getBodyHeight(10) + font.getLineGap(10)
        let rows = threeRows(30)
        TestSupport.expectNear(4 * step, rows[1] - rows[0])
        TestSupport.expectNear(2 * step, rows[2] - rows[1])
    }

    // setParagraphGap sets the space from the bottom of the text of a
    // paragraph to the top of the text of the next, off the grid.
    @Test func setParagraphGapIsTheSpaceBetweenTheParagraphs() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let first = Paragraph(TextLine(font, "one"))
        let second = Paragraph(TextLine(font, "two"))
        TextFrame([first, second]).setLocation(10, 10).setWidth(300).setParagraphGap(6)
            .drawOn(Page(pdf, Letter.PORTRAIT))
        TestSupport.expectNear(6, second.getY1() - first.getY2())

        // A larger paragraph goes lower by as much as it rises above the
        // text, not by whole lines
        let rows = threeRows(13, 6)
        let rise = font.getAscent(13) - font.getAscent(10)
        let deeper = font.getDescent(13) - font.getDescent(10)
        let apart = font.getDescent(10) + 6 + font.getAscent(10)
        TestSupport.expectNear(apart + rise, rows[1] - rows[0])
        TestSupport.expectNear(apart + deeper, rows[2] - rows[1])

        // A negative gap is taken as 0
        TextFrame([first, second]).setLocation(10, 10).setWidth(300).setParagraphGap(-5)
            .drawOn(Page(pdf, Letter.PORTRAIT))
        TestSupport.expectNear(0, second.getY1() - first.getY2())
    }

    // With setParagraphGap, the gap is from the text of the paragraphs, in
    // any font and size: a paragraph in a font taller or deeper than the main
    // text's, or smaller, is as far from its neighbors as the gap. It was
    // measured from the main text's ascent and descent, so a deeper font
    // overlapped the next paragraph at a gap of 0, and smaller text was
    // further away (the review of 12 December 2026).
    @Test func setParagraphGapIsFromTheTextInAnyFontAndSize() throws {
        let pdf = TestSupport.newPDF()
        let helvetica = TestSupport.helvetica(pdf)
        let plex = try Font(pdf, TestSupport.path("resources/fonts/IBMPlexSans/IBMPlexSans-Regular.otf"))
        let mono = try Font(pdf, TestSupport.path("resources/fonts/CascadiaMono/CascadiaMono-Regular.otf"))
        let text = "The main text of the frame, in Helvetica at 10 points, the most of its characters. "
        func paragraph(_ font: Font, _ size: Float, _ text: String) -> Paragraph {
            let line = TextLine(font, text)
            line.setFontSize(size)
            return Paragraph(line)
        }
        for gap: Float in [0, 6] {
            let paragraphs = [
                paragraph(helvetica, 10, text + text + text), paragraph(plex, 10, "Plex at 10"),
                paragraph(helvetica, 8, "Helvetica at 8"), paragraph(mono, 10, "Cascadia Mono at 10"),
                paragraph(plex, 7, "Plex at 7"), paragraph(helvetica, 10, text)]
            TextFrame(paragraphs).setLocation(10, 10).setWidth(300).setParagraphGap(gap)
                .drawOn(Page(pdf, Letter.PORTRAIT))
            for i in 1..<paragraphs.count {
                TestSupport.expectNear(gap, paragraphs[i].getY1() - paragraphs[i - 1].getY2())
            }
        }
    }
}
