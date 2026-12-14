/**
 * TableTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

@Suite struct TableTests {
    private func rows(_ font: Font, _ count: Int, _ columns: Int) -> [[Cell]] {
        var data = [[Cell]]()
        for r in 0..<count {
            var row = [Cell]()
            for c in 0..<columns {
                row.append(Cell(font, columns == 1 ? "row\(r)" : "r\(r)c\(c)"))
            }
            data.append(row)
        }
        return data
    }

    // A cell drawn whole, as a TextBlock is, that is taller than a page ran off
    // the page with no error, and what did not fit was lost (issue #4, 15 October
    // 2026): it fails, and the same text in a text cell goes on over the pages.
    private func completeThreeRows(_ y: Float, _ bodySize: Float) throws {
        let memory = MemoryPDF()
        let font = TestSupport.helvetica(memory.pdf)
        let data = [[Cell(font, "header")], [Cell(font, "x").setFontSize(bodySize)], [Cell(font, "footer")]]
        let table = Table().setTableData(data, 1).setNumberOfFooterRows(1)
        table.setLocation(50, y)
        table.setBottomMargin(20)
        var pages = [Page]()
        table.drawOn(memory.pdf, &pages, Letter.PORTRAIT)
        memory.pdf.addPages(pages)
        try memory.pdf.complete()
    }

    // Header and footer rows that run off the page were lost with no error: a
    // page total was drawn at 781.9 to 799.7 of 792 (the review of 30 October
    // 2026, E3). They fail as a row of the body does, and rows that only reach
    // into the bottom margin are drawn, as those of the body are.
    @Test func headerAndFooterRowsThatRunOffThePageFail() throws {
        var error = #expect(throws: PDFjetError.self) { try completeThreeRows(780, 12) }
        var message = TestSupport.message(error)
        #expect(message.contains("The header rows of the table"), "got \(message)")
        error = #expect(throws: PDFjetError.self) { try completeThreeRows(50, 610) }
        message = TestSupport.message(error)
        #expect(message.contains("The footer rows of the table"), "got \(message)")
        try completeThreeRows(30, 610)
    }

    @Test func aCellTallerThanAPageThatCannotBeSplitFails() throws {
        var words = ""
        for i in 0..<200 {
            words += "word\(i) "
        }
        func draw(_ textBlock: Bool) throws -> (MemoryPDF, [Page]) {
            let memory = MemoryPDF()
            let font = try TestSupport.plexSans(memory.pdf)
            var cell = Cell(font, words)
            if textBlock {
                cell = Cell(font, "")
                cell.setTextBlock(TextBlock(font, words))
            }
            cell.setWidth(70.0)
            let table = Table().setTableData([[Cell(font, "header")], [cell]], 1)
            table.setLocation(50.0, 50.0)
            table.setBottomMargin(20.0)
            var pages = [Page]()
            table.drawOn(memory.pdf, &pages, Letter.PORTRAIT)
            memory.pdf.addPages(pages)
            return (memory, pages)
        }

        var (memory, pages) = try draw(true)
        #expect(pages.count == 1, "\(pages.count) pages, want the one the row would have been drawn on")
        let error = #expect(throws: PDFjetError.self) { try memory.pdf.complete() }
        let message = TestSupport.message(error)
        #expect(message.contains("cannot be split across pages"), "got \(message)")
        #expect(message.contains("The row at index 1 of the table"), "got \(message)")

        (memory, pages) = try draw(false)
        #expect(pages.count == 6, "the text cell takes \(pages.count) pages, want 6")
        try memory.pdf.complete()
    }

    @Test func setTextAlignmentIsBigTablesNameForSetTextAlignmentInColumn() {
        let pdf = TestSupport.newPDF()
        let table = Table().setTableData(rows(TestSupport.helvetica(pdf), 4, 3), 1)
        table.setTextAlignment(1, Alignment.RIGHT)
        for r in 0..<4 {
            #expect(table.getRow(r)[0].getTextAlignment() == Alignment.LEFT)
            #expect(table.getRow(r)[1].getTextAlignment() == Alignment.RIGHT)
        }
    }

    @Test func measuringAndDrawingReturnTheSameCorner() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let table = Table().setTableData(rows(font, 5, 3), 1).setLocation(20, 20)
        TestSupport.expectXY(245, 109.36, table.drawOn(nil))
        TestSupport.expectXY(245, 109.36, table.drawOn(Page(pdf, Letter.PORTRAIT)))
    }

    @Test func measuringFirstStillDrawsEveryRowOnThePage() {
        let pdf = TestSupport.newPDF()
        let table = Table().setTableData(rows(TestSupport.helvetica(pdf), 60, 1), 1).setLocation(20, 20)
        _ = table.drawOn(nil)
        let page = Page(pdf, Letter.PORTRAIT)
        _ = table.drawOn(page)
        let content = TestSupport.content(page)
        #expect(content.contains(TestSupport.hex("row0")))
        #expect(content.contains(TestSupport.hex("row1")))
        #expect(table.getRowsRendered() == 42)
    }

    @Test func headerRowsRepeatOnEveryPage() {
        let pdf = TestSupport.newPDF()
        let table = Table().setTableData(rows(TestSupport.helvetica(pdf), 60, 1), 1).setLocation(20, 20)
        var pages = [Page]()
        TestSupport.expectXY(95, 341.696, table.drawOn(pdf, &pages, Letter.PORTRAIT))
        #expect(pages.count == 2)
        guard pages.count == 2 else { return }
        let first = TestSupport.content(pages[0])
        let second = TestSupport.content(pages[1])
        #expect(first.contains(TestSupport.hex("row0")) && second.contains(TestSupport.hex("row0")))
        #expect(first.contains(TestSupport.hex("row1")) && !second.contains(TestSupport.hex("row1")))
        #expect(!first.contains(TestSupport.hex("row59")) && second.contains(TestSupport.hex("row59")))
    }

    @Test func theFileConstructorReadsLineBreaksInQuotedFieldsAsSpaces() throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("breaks-\(UUID().uuidString).csv")
        let data = "Name,Address\r\n"
                + "\"Smith, John\",\"12 Main St\r\nApt 4\"\r\n"
                + "Plain,\"one\n\ntwo\"\n"
        try Data(data.utf8).write(to: url)
        defer { try? FileManager.default.removeItem(at: url) }
        let font = TestSupport.helvetica(TestSupport.newPDF())
        let table = try Table(font, font, url.path)
        #expect(table.getCellAt(1, 1).getText() == "12 Main St Apt 4")
        #expect(table.getCellAt(2, 0).getText() == "Plain")
        #expect(table.getCellAt(2, 1).getText() == "one  two")
        #expect(table.getColumn(0).count == 3)
    }

    @Test func theFileConstructorReadsQuotedFields() throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("quoted-\(UUID().uuidString).csv")
        let data = "\"Name\",\"Note\",\"Amount\"\n"
                + "\"Smith, John\",\"said \"\"hi\"\"\",\"1,200\"\n"
                + "Plain,,7\n"
        try Data(data.utf8).write(to: url)
        defer { try? FileManager.default.removeItem(at: url) }
        let font = TestSupport.helvetica(TestSupport.newPDF())
        let table = try Table(font, font, url.path)
        #expect(table.getRow(0).count == 3)
        #expect(table.getCellAt(0, 0).getText() == "Name")
        #expect(table.getCellAt(1, 0).getText() == "Smith, John")
        #expect(table.getCellAt(1, 1).getText() == "said \"hi\"")
        #expect(table.getCellAt(1, 2).getText() == "1,200")
        #expect(table.getRow(2).count == 3)
        #expect(table.getCellAt(2, 0).getText() == "Plain")
        #expect(table.getCellAt(2, 1).getText() == "")
        #expect(table.getCellAt(2, 2).getText() == "7")
    }

    // A row taller than the page is refused, rather than asked a new page for
    // forever, and no longer drawn off the page (issue #4).
    @Test func aRowTallerThanThePageIsRefusedRatherThanAskedForForever() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        var text = ""
        for i in 0..<200 {
            text += "word\(i) "
        }
        let header = [Cell(font, "header")]
        let tall = Cell(font)
        tall.setTextBlock(TextBlock(font, text)).setWidth(70.0)
        let table = Table().setTableData([header, [tall]], 1)
        table.setLocation(50.0, 50.0)
        table.setBottomMargin(20.0)
        #expect(tall.getHeight(66.0) > 792.0)       // taller than a Letter page
        var pages = [Page]()
        // Asked for pages forever before.
        _ = table.drawOn(pdf, &pages, Letter.PORTRAIT)
        #expect(pages.count == 1)
        #expect(table.getRowsRendered() == -1)
        let error = #expect(throws: PDFjetError.self) { try pdf.complete() }
        #expect(TestSupport.message(error).contains("cannot be split across pages"))
    }

    @Test func aHeaderTallerThanHalfThePageIsDrawnOnTheFirstPageAlone() {
        // Repeated, a header that fills most of a page leaves a line or two of
        // the body to each page: a Markdown table of 20 rows ran to 553 pages
        // (found by fuzzing, 8 October 2026). It is drawn once, as TH cells,
        // and the body has the whole of the next pages.
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        var text = ""
        for i in 0..<30 {
            text += "word\(i) "
        }
        let header = Cell(font)
        header.setTextBlock(TextBlock(font, text)).setWidth(70.0)
        let table = Table().setTableData([[header]] + rows(font, 60, 1), 1)
        table.setLocation(50.0, 50.0)
        table.setBottomMargin(20.0)
        let h = header.getHeight(66.0)
        #expect(h > (792.0 - 20.0 - 50.0) / 2.0 && h < 792.0 - 20.0 - 50.0, "header height \(h)")
        var pages = [Page]()
        _ = table.drawOn(pdf, &pages, Letter.PORTRAIT)
        #expect(table.getRowsRendered() == -1)
        // About 17 rows under the header, 42 on the next page and the last one
        // on the third; repeated, the header left 17 to every page, 4 pages.
        #expect(pages.count == 3)
        for (i, page) in pages.enumerated() {
            #expect(TestSupport.content(page).contains(TestSupport.hex("word0")) == (i == 0), "page \(i + 1)")
        }
        #expect(TestSupport.content(pages[pages.count - 1]).contains(TestSupport.hex("row59")))
    }

    @Test func theFileConstructorDropsAByteOrderMarkAndPadsShortRows() throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("table-\(UUID().uuidString).txt")
        try Data("\u{FEFF}a|b|c\n1||\n2\n".utf8).write(to: url)
        defer { try? FileManager.default.removeItem(at: url) }
        let font = TestSupport.helvetica(TestSupport.newPDF())
        let table = try Table(font, font, url.path)
        #expect(table.getCellAt(0, 0).getText() == "a")
        #expect(table.getCellAt(0, 2).getText() == "c")
        #expect(table.getRow(1).count == 3)
        #expect(table.getCellAt(1, 0).getText() == "1")
        #expect(table.getCellAt(1, 2).getText() == "")
        #expect(table.getRow(2).count == 3)
        #expect(table.getCellAt(2, 2).getText() == "")
        #expect(table.getColumn(0).count == 3)
    }

    @Test func getCellAtGetRowAndGetColumnAgree() {
        let table = Table().setTableData(rows(TestSupport.helvetica(TestSupport.newPDF()), 4, 3), 1)
        #expect(table.getCellAt(2, 1) === table.getRow(2)[1])
        #expect(table.getCellAt(2, 1) === table.getColumn(1)[2])
        #expect(table.getCellAt(2, 1).getText() == "r2c1")
    }

    @Test func rightAlignNumbersRightAlignsOnlyNumbers() {
        let font = TestSupport.helvetica(TestSupport.newPDF())
        var data = [[Cell]]()
        for text in ["header", "-1.5e3", "12a", "+7", "3."] {
            data.append([Cell(font, text)])
        }
        let table = Table().setTableData(data, 1).rightAlignNumbers()
        #expect(table.getCellAt(1, 0).getTextAlignment() == Alignment.RIGHT)
        #expect(table.getCellAt(2, 0).getTextAlignment() == Alignment.LEFT)
        #expect(table.getCellAt(3, 0).getTextAlignment() == Alignment.RIGHT)
        #expect(table.getCellAt(4, 0).getTextAlignment() == Alignment.RIGHT)
        #expect(table.getCellAt(0, 0).getTextAlignment() != Alignment.RIGHT)
    }

    @Test func anEmptyTableHasNoWidth() {
        #expect(Table().getWidth() == 0)
    }

    @Test func anEmptyTableDrawsNothing() {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        TestSupport.expectXY(20, 30, Table().setLocation(20, 30).drawOn(page))
        TestSupport.expectXY(20, 30, Table().setLocation(20, 30).drawOn(nil))
        var pages = [Page]()
        TestSupport.expectXY(20, 30, Table().setLocation(20, 30).drawOn(pdf, &pages, Letter.PORTRAIT))
        #expect(pages.isEmpty)
        let empty = Table().setTableData([[Cell]](), 1)
        empty.autoAdjustColumnWidths().rightAlignNumbers()
        TestSupport.expectXY(0, 0, empty.drawOn(page))
        #expect(TestSupport.content(page) == "")
    }

    @Test func moreHeaderRowsThanRowsDrawsTheRows() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let expected = Table().setTableData(rows(font, 2, 1), 1).setLocation(20, 20).drawOn(nil)
        let xy = Table().setTableData(rows(font, 2, 1), 5).setLocation(20, 20).drawOn(Page(pdf, Letter.PORTRAIT))
        TestSupport.expectXY(expected[0], expected[1], xy)
    }

    // The number of times the text is in the string.
    private func count(_ str: String, _ text: String) -> Int {
        return str.components(separatedBy: text).count - 1
    }

    @Test func aTableInAPDFUADocumentIsTaggedAsATable() throws {
        let memory = MemoryPDF(Compliance.PDF_UA_1)
        memory.pdf.coreFontsInCompliance = true    // Draws in a core font
        memory.pdf.setTitle("Test")
        _ = memory.pdf.setTitle("Title")
        let font = TestSupport.helvetica(memory.pdf)
        let underlined = Cell(font, "b").setUnderline(true)
        let data: [[Cell]] = [
            [Cell(font, "Name"), Cell(font, "Notes")],
            [Cell(font, "a"), Cell(font, "a note long enough to wrap to four lines")],
            [Cell(font, "spanned").setColSpan(2), Cell(font, "")],
            [underlined, Cell(font, "c")]]
        _ = Table().setTableData(data, 1).setLocation(20, 20).drawOn(Page(memory.pdf, Letter.PORTRAIT))
        try memory.pdf.complete()
        let raw = TestSupport.latin1(memory.bytes)
        #expect(count(raw, "/S /Table\n") == 1)
        // The lines of the wrapped note are one row and one cell.
        #expect(count(raw, "/S /TR\n") == 4)
        #expect(count(raw, "/S /TH\n") == 2)
        #expect(count(raw, "/S /TD\n") == 5)
        #expect(count(raw, "/A <</O /Table /Scope /Column>>") == 2)
        #expect(count(raw, "/A <</O /Table /ColSpan 2>>") == 1)
        // The note is one cell of four lines, as a screen reader reads it,
        // not four paragraphs (the review of PDFjet Forms, 5 October 2026)
        let fourLines = try NSRegularExpression(
                pattern: "/S /TD\n[^\n]*\n/K \\[\\d+ \\d+ \\d+ \\d+\\]")
        #expect(fourLines.numberOfMatches(in: raw, range: NSRange(raw.startIndex..., in: raw)) == 1)
        // The text of a cell, and not the underline, is the marked content of the
        // cell itself, as in a BigTable: no P in a cell (7 December 2026).
        #expect(count(raw, "/S /P\n") == 0)
    }

    @Test func theLinkedMarkerOfAWrappedCellIsAFigure() throws {
        // The lines of a wrapped cell are one paragraph, and a figure drawn in
        // it, as its linked marker, was made part of the paragraph, losing its
        // element and its description (the review of 9 October 2026).
        for text in ["short", "a note long enough to wrap to four lines"] {
            let memory = MemoryPDF(Compliance.PDF_UA_1)
            memory.pdf.coreFontsInCompliance = true    // Draws in a core font
            memory.pdf.setTitle("Test")
            let font = TestSupport.helvetica(memory.pdf)
            let marked = Cell(font, text).setMarker(
                    Point(0, 0).setURIAction("https://pdfjet.com").setAltDescription("PDFjet"), Alignment.LEFT)
            let data: [[Cell]] = [
                [Cell(font, "Name"), Cell(font, "Notes")],
                [Cell(font, "a"), marked],
                [Cell(font, "b"), Cell(font, "a note long enough to wrap to four lines")]]
            _ = Table().setTableData(data, 1).setLocation(20, 20).drawOn(Page(memory.pdf, Letter.PORTRAIT))
            try memory.pdf.complete()
            let raw = TestSupport.latin1(memory.bytes)
            for item in ["/S /Figure\n", "/S /Link\n"] {
                #expect(count(raw, item) == 1, "\(text): \(item) is in the PDF \(count(raw, item)) times")
            }
        }
    }

    @Test func theHeaderRowsOnTheNextPagesAreArtifacts() throws {
        let memory = MemoryPDF(Compliance.PDF_UA_1)
        memory.pdf.coreFontsInCompliance = true    // Draws in a core font
        memory.pdf.setTitle("Test")
        _ = memory.pdf.setTitle("Title")
        let table = Table().setTableData(rows(TestSupport.helvetica(memory.pdf), 60, 2), 1).setLocation(20, 20)
        var pages = [Page]()
        _ = table.drawOn(memory.pdf, &pages, Letter.PORTRAIT)
        #expect(pages.count == 2)
        guard pages.count == 2 else { return }
        let content = TestSupport.content(pages[1])
        #expect(content.hasPrefix("/Artifact BMC\n"))
        let end = content.range(of: "EMC\n")!.lowerBound
        #expect(content.range(of: TestSupport.hex("r0c1"))!.lowerBound < end)
        #expect(content.range(of: "BDC")!.lowerBound > end)
        memory.pdf.addPages(pages)
        try memory.pdf.complete()
        let raw = TestSupport.latin1(memory.bytes)
        #expect(count(raw, "/S /Table\n") == 1)
        #expect(count(raw, "/S /TR\n") == 60)
        #expect(count(raw, "/S /TH\n") == 2)
        #expect(count(raw, "/S /TD\n") == 118)
    }

    @Test func aTableIsNotTaggedInADocumentThatIsNotPDFUA() {
        let pdf = TestSupport.newPDF()
        let table = Table().setTableData(rows(TestSupport.helvetica(pdf), 60, 2), 1).setLocation(20, 20)
        var pages = [Page]()
        _ = table.drawOn(pdf, &pages, Letter.PORTRAIT)
        guard pages.count == 2 else { return }
        let content = TestSupport.content(pages[1])
        #expect(!content.contains("BMC") && !content.contains("BDC") && !content.contains("EMC"))
    }

    @Test func aTableWithAPageLeftOutOfTheDocumentStillHasAStructureTree() throws {
        let memory = MemoryPDF(Compliance.PDF_UA_1)
        memory.pdf.coreFontsInCompliance = true    // Draws in a core font
        memory.pdf.setTitle("Test")
        _ = memory.pdf.setTitle("Title")
        let table = Table().setTableData(rows(TestSupport.helvetica(memory.pdf), 60, 2), 1).setLocation(20, 20)
        var pages = [Page]()
        _ = table.drawOn(memory.pdf, &pages, Letter.PORTRAIT)
        guard pages.count == 2 else { return }
        memory.pdf.addPage(pages[1])    // The page with the Table element is left out.
        try memory.pdf.complete()
        let raw = TestSupport.latin1(memory.bytes)
        #expect(!raw.contains("/P 0 0 R"))
        #expect(!raw.contains("/K [0 0 R") && !raw.contains(" 0 0 R ]"))
    }
    // The y coordinates of the horizontal rules the page draws, top to bottom.
    private func rules(_ page: Page) -> [Float] {
        let content = TestSupport.content(page)
        let regex = try! NSRegularExpression(pattern: "([-0-9.]+) ([-0-9.]+) m\n([-0-9.]+) ([-0-9.]+) l")
        var ys = Set<Float>()
        for m in regex.matches(in: content, range: NSRange(content.startIndex..., in: content)) {
            let y1 = Float((content as NSString).substring(with: m.range(at: 2)))!
            let y2 = Float((content as NSString).substring(with: m.range(at: 4)))!
            if abs(y1 - y2) < 0.01 {
                ys.insert(y1)
            }
        }
        return ys.sorted(by: >)
    }

    // The lines of the page at the rule at y, each as "x1 x2".
    private func linesAt(_ page: Page, _ y: Float) -> [String] {
        let content = TestSupport.content(page)
        let regex = try! NSRegularExpression(pattern: "([-0-9.]+) ([-0-9.]+) m\n([-0-9.]+) ([-0-9.]+) l")
        var lines = [String]()
        for m in regex.matches(in: content, range: NSRange(content.startIndex..., in: content)) {
            let y1 = Float((content as NSString).substring(with: m.range(at: 2)))!
            let y2 = Float((content as NSString).substring(with: m.range(at: 4)))!
            if y1 == y && y2 == y {
                lines.append((content as NSString).substring(with: m.range(at: 1)) + " "
                        + (content as NSString).substring(with: m.range(at: 3)))
            }
        }
        return lines
    }

    // A table that goes on to the next page left the rows of each page but
    // the last open at the bottom, as the line under a row is the top border
    // of the row under it, which is on the next page: each page is closed
    // with that line now, as the end of the table is.
    @Test func eachPageOfATableThatGoesOnIsClosedWithALine() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let table = Table().setTableData(rows(font, 200, 2), 1)
        table.setLocation(50, 50)
        table.setBottomMargin(50)
        var pages = [Page]()
        table.drawOn(pdf, &pages, Letter.PORTRAIT)
        #expect(pages.count > 2)
        for (i, page) in pages.enumerated() {
            let content = TestSupport.content(page)
            var rowsOnPage = 0
            for r in 0..<200 where content.contains(TestSupport.hex("r\(r)c0")) {
                rowsOnPage += 1
            }
            // A rule over each row, and one under the last.
            let ys = rules(page)
            #expect(ys.count == rowsOnPage + 1, "page \(i + 1)")
            guard ys.count >= 2 else { continue }
            // The line under the last row is the line the top of a row draws.
            let bottom = ys[ys.count - 1]
            let above = ys[ys.count - 2]
            #expect(linesAt(page, above) == linesAt(page, bottom), "page \(i + 1)")
        }
        // The cells keep their borders: the line was drawn for the page alone.
        // The header row has a line under it, and the last row of the table.
        for r in 1..<199 {
            #expect(!table.getCellAt(r, 0).getBorder(Border.BOTTOM), "row \(r)")
        }
    }

    // A table without lines is not closed with one.
    @Test func aTableWithoutLinesIsNotClosedWithALine() {
        let pdf = TestSupport.newPDF()
        let table = Table().setTableData(rows(TestSupport.helvetica(pdf), 200, 2), 1)
        table.setCellBorders(false)
        table.setLocation(50, 50)
        table.setBottomMargin(50)
        var pages = [Page]()
        table.drawOn(pdf, &pages, Letter.PORTRAIT)
        #expect(pages.count > 2)
        for page in pages {
            #expect(rules(page).isEmpty)
        }
    }

    // A table that fits on its page has the lines it had: a rule over each
    // row, and the one under the last, the bottoms of its two cells joined
    // into one line across the table.
    @Test func aTableOnOnePageHasTheLinesItHad() {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        let table = Table().setTableData(rows(TestSupport.helvetica(pdf), 10, 2), 1)
        table.setLocation(50, 50)
        table.drawOn(page)
        let ys = rules(page)
        #expect(ys.count == 11)
        guard ys.count == 11 else { return }
        let under = linesAt(page, ys[10])
        #expect(under.count == 1, "\(under)")
        guard under.count == 1 else { return }
        let ends = under[0].split(separator: " ").map { Float(String($0))! }
        #expect(ends[0] <= 50, "\(under)")
        #expect(abs(ends[1] - (50 + table.getWidth())) < 0.01, "\(under)")
    }

    // With setJoinedBorders(false) each cell strokes its own borders, as
    // before the table joined them: two lines under a row of two cells.
    @Test func separateBordersAreEachCellsOwn() {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        let table = Table().setTableData(rows(TestSupport.helvetica(pdf), 10, 2), 1)
        table.setJoinedBorders(false).setLocation(50, 50)
        table.drawOn(page)
        let ys = rules(page)
        #expect(ys.count == 11)
        guard ys.count == 11 else { return }
        #expect(linesAt(page, ys[10]).count == 2)
    }

    // A table of rows by columns of cells with every border, the cell at 0,0
    // spanning the rows.
    private func spanning(_ font: Font, _ rows: Int, _ columns: Int, _ rowspan: Int) -> [[Cell]] {
        var data = [[Cell]]()
        for r in 0..<rows {
            var row = [Cell]()
            for c in 0..<columns {
                let text = (r == 0 && c == 0) ? "spans" : (r < rowspan && c == 0) ? "" : "r\(r)c\(c)"
                let cell = Cell(font, text)
                cell.setWidth(60)
                cell.setBorder(Border.TOP, true)
                cell.setBorder(Border.BOTTOM, true)
                cell.setBorder(Border.LEFT, true)
                cell.setBorder(Border.RIGHT, true)
                row.append(cell)
            }
            data.append(row)
        }
        data[0][0].setRowSpan(rowspan)
        return data
    }

    @Test func aCellThatSpansRowsIsDrawnOnceOverAllOfThem() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let page = Page(pdf, Letter.PORTRAIT)
        // At a border width of 0, so that a border is the edge of its cell
        // exactly; a wider one runs half its width past each end, to close the
        // corners
        _ = Table().setTableData(spanning(font, 3, 2, 2)).setCellBorderWidth(0).setLocation(50, 50).drawOn(page)
        let content = TestSupport.content(page)
        // The spanning cell is drawn once, and the cell it covers not at all.
        #expect(count(content, TestSupport.hex("spans")) == 1)
        #expect(count(content, TestSupport.hex("r1c0")) == 0)
        #expect(count(content, TestSupport.hex("r1c1")) == 1)
        // It runs from the top of its row to the bottom of the row under it:
        // of the four rules the table draws, the one between its two rows
        // does not cross it, and the one under them does.
        let ys = rules(page)
        #expect(ys.count == 4)
        guard ys.count == 4 else { return }
        let across = rulesAcrossTheFirstColumn(page)
        #expect(!across.contains(ys[1]), "a rule through the spanning cell: \(across)")
        #expect(across.contains(ys[0]) && across.contains(ys[2]) && across.contains(ys[3]), "\(across)")
    }

    @Test func aPageBreakKeepsTheRowsOfASpanTogether() {
        // The rows a cell spans go to the next page with it, so that a span is
        // never cut in two.
        for rowspan in [1, 2, 3, 4] {
            let pdf = TestSupport.newPDF()
            let font = TestSupport.helvetica(pdf)
            let data = spanning(font, 60, 2, rowspan)
            // The span sits where the first page ends.
            data[0][0].setRowSpan(1)
            data[48][0].setRowSpan(rowspan)
            data[48][0].setText("spans")
            for r in 49..<(48 + rowspan) {
                data[r][0].setText("")
            }
            let table = Table().setTableData(data).setLocation(50, 50)
            table.setBottomMargin(20)
            var pages = [Page]()
            _ = table.drawOn(pdf, &pages, Letter.PORTRAIT)
            let contents = pages.map { TestSupport.content($0) }
            var spanPage = -1
            for i in 0..<contents.count where count(contents[i], TestSupport.hex("spans")) > 0 {
                spanPage = i
            }
            #expect(spanPage >= 0, "the spanning cell was not drawn")
            guard spanPage >= 0 else { return }
            for r in 48..<(48 + rowspan) {
                #expect(count(contents[spanPage], TestSupport.hex("r\(r)c1")) == 1,
                        "row \(r) is not on the page of the span it belongs to")
            }
        }
    }

    @Test func aCellThatSpansRowsSaysSoInAPDFUADocument() throws {
        let memory = MemoryPDF(Compliance.PDF_UA_1)
        memory.pdf.coreFontsInCompliance = true    // Draws in a core font
        memory.pdf.setTitle("Test")
        _ = memory.pdf.setTitle("Title")
        let font = TestSupport.helvetica(memory.pdf)
        let data = spanning(font, 3, 2, 2)
        data[0][0].setColSpan(2)
        data[0][1].setText("")
        data[1][1].setText("")      // The second row is covered whole.
        _ = Table().setTableData(data, 1).setLocation(50, 50).drawOn(Page(memory.pdf, Letter.PORTRAIT))
        try memory.pdf.complete()
        let raw = TestSupport.latin1(memory.bytes)
        // The span covers the second row whole, which is then no row of the
        // table, so it spans one row of the table: it has no RowSpan.
        #expect(count(raw, "/A <</O /Table /Scope /Column /ColSpan 2>>") == 1)
        // A row that a span covers whole holds no cell of its own.
        #expect(count(raw, "/S /TR\n") == 2)
        #expect(count(raw, "/S /TH\n") == 1)
        #expect(count(raw, "/S /TD\n") == 2)
    }
    private let longText = "one two three four five six seven eight nine ten eleven twelve"

    // A one row table of a cell that wraps and a cell that does not, each with
    // every border.
    private func wrapping(_ font: Font) -> [[Cell]] {
        var row = [Cell]()
        for text in [longText, "one"] {
            let cell = Cell(font, text)
            cell.setWidth(60)
            cell.setBorders(true)
            row.append(cell)
        }
        return [row]
    }

    @Test func aCellWhoseTextWrapsDrawsOneBorderUnderIt() {
        // The rows a table wraps the text of a cell into are one cell, so the
        // border under it is drawn once, under the last of its lines. Each of
        // those rows kept the borders of the cell, so a cell of seven lines
        // drew seven rules across itself.
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let page = Page(pdf, Letter.PORTRAIT)
        let table = Table().setTableData(wrapping(font)).setLocation(50, 50)
        let xy = table.drawOn(page)
        #expect(table.getRow(0)[0].getText() != longText, "the text did not wrap")
        // The table draws two rules: the one over the row and the one under it.
        let ys = rules(page)
        #expect(ys.count == 2)
        guard ys.count == 2 else { return }
        #expect(abs(ys[0] - (page.height - 50)) < 0.01, "the rule over the row")
        #expect(abs(ys[1] - (page.height - xy[1])) < 0.01, "the rule under the row")
    }

    @Test func theRowsACellWrapsIntoAreOneCellOfEveryBorderButTheirOwn() {
        // The left and the right borders are drawn down every row of the wrap,
        // which is what makes the rows one cell; only the top and the bottom
        // of the cell are drawn once.
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let page = Page(pdf, Letter.PORTRAIT)
        // The borders the cells' edges exactly, as above
        let table = Table().setTableData(wrapping(font)).setCellBorderWidth(0).setLocation(50, 50)
        let xy = table.drawOn(page)
        // A vertical rule of each row of the wrap, down each of the three
        // edges the two cells have between and beside them.
        let content = TestSupport.content(page)
        let regex = try! NSRegularExpression(pattern: "([-0-9.]+) ([-0-9.]+) m\n([-0-9.]+) ([-0-9.]+) l")
        var down = [String: Float]()
        for m in regex.matches(in: content, range: NSRange(content.startIndex..., in: content)) {
            let x1 = (content as NSString).substring(with: m.range(at: 1))
            let x2 = (content as NSString).substring(with: m.range(at: 3))
            if x1 == x2 {
                let y1 = Float((content as NSString).substring(with: m.range(at: 2)))!
                let y2 = Float((content as NSString).substring(with: m.range(at: 4)))!
                down[x1, default: 0] += abs(y1 - y2)
            }
        }
        #expect(down.keys.sorted() == ["110", "170", "50"])
        let height = xy[1] - 50
        // The edge between the two cells is the right border of the one and
        // the left border of the other, so it is drawn twice.
        #expect(abs((down["50"] ?? 0) - height) < 0.01, "the left edge of the row")
        #expect(abs((down["110"] ?? 0) - 2 * height) < 0.01, "the edge between the cells")
        #expect(abs((down["170"] ?? 0) - height) < 0.01, "the right edge of the row")
    }
    // The y of every rule the page draws across the first column, from x = 50
    // to x = 110 or past it, top to bottom and with none of them left out: a
    // line drawn twice is there twice.
    private func rulesAcrossTheFirstColumn(_ page: Page) -> [Float] {
        let content = TestSupport.content(page)
        let regex = try! NSRegularExpression(pattern: "([-0-9.]+) ([-0-9.]+) m\n([-0-9.]+) ([-0-9.]+) l")
        var ys = [Float]()
        for m in regex.matches(in: content, range: NSRange(content.startIndex..., in: content)) {
            let group = { (i: Int) in (content as NSString).substring(with: m.range(at: i)) }
            if group(2) == group(4) && Float(group(1))! <= 50 && Float(group(3))! >= 110 {
                ys.append(Float(group(2))!)
            }
        }
        return ys.sorted(by: >)
    }

    // The lines the page strokes, each as x1, y1, x2, y2 and the pen it is
    // stroked with, red, green, blue and width.
    private func strokes(_ page: Page) -> [[Float]] {
        var strokes = [[Float]]()
        var pen: [Float] = [0, 0, 0, 1]
        var from: [Float]? = nil
        for line in TestSupport.content(page).split(separator: "\n") {
            let t = line.split(separator: " ").map { String($0) }
            if line.hasSuffix(" RG") && t.count == 4 {
                pen = [Float(t[0])!, Float(t[1])!, Float(t[2])!, pen[3]]
            } else if line.hasSuffix(" w") && t.count == 2 {
                pen[3] = Float(t[0])!
            } else if line.hasSuffix(" m") && t.count == 3 {
                from = [Float(t[0])!, Float(t[1])!]
            } else if line.hasSuffix(" l") && t.count == 3, let start = from {
                strokes.append([start[0], start[1], Float(t[0])!, Float(t[1])!, pen[0], pen[1], pen[2], pen[3]])
                from = nil
            }
        }
        return strokes
    }

    // The borders of the cells next to each other are joined: a rule across
    // the table is one line from its left edge to its right, not a line for
    // each cell, and a line down the table one line from its top to its
    // bottom.
    @Test func theBordersOfTheCellsAreJoinedIntoLines() {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        let table = Table().setTableData(rows(TestSupport.helvetica(pdf), 10, 4), 1)
        table.setLocation(50, 50)
        let xy = table.drawOn(page)
        let left: Float = 50
        let right: Float = 50 + table.getWidth()
        let top: Float = page.height - 50
        let bottom: Float = page.height - xy[1]
        var across = 0
        var down = 0
        for s in strokes(page) {
            if s[1] == s[3] {
                across += 1
                #expect(s[0] <= left && s[2] >= right - 0.01, "\(s)")
            } else {
                down += 1
                #expect(max(s[1], s[3]) >= top - 0.01 && min(s[1], s[3]) <= bottom + 0.01, "\(s)")
            }
        }
        let count = rules(page).count
        #expect(across >= count && across <= 2 * count, "\(across)")
        #expect(down >= 5 && down <= 10, "\(down)")
    }

    // Each cell keeps its own borders: a cell of another color and width
    // draws its own four lines with its pen, which the lines of the cells
    // beside it do not join, and a side that a cell leaves out is left out.
    @Test func eachCellKeepsItsOwnBorders() {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        let data = rows(TestSupport.helvetica(pdf), 3, 3)
        for row in data {
            for cell in row {
                cell.setWidth(60)
            }
        }
        data[1][1].setBorders(true).setBorderColor(Color.red).setBorderWidth(2)
        data[2][0].setBorder(Border.LEFT, false)
        Table().setTableData(data, 0).setLocation(50, 50).drawOn(page)
        let ys = rules(page)
        guard ys.count == 4 else {
            Issue.record("\(ys)")
            return
        }
        let middle = (ys[2] + ys[3]) / 2
        var red = 0
        for s in strokes(page) {
            if s[4] == 1 && s[5] == 0 && s[6] == 0 {
                red += 1
                #expect(s[7] == 2)
                let x0 = min(s[0], s[2])
                let x1 = max(s[0], s[2])
                let y0 = min(s[1], s[3])
                let y1 = max(s[1], s[3])
                #expect(x0 >= 109 && x1 <= 171 && y0 >= ys[2] - 1 && y1 <= ys[1] + 1,
                        "a red line outside the red cell: \(s)")
            } else {
                #expect(s[7] == 0.5)
            }
            // The middle of the left side of the last row is not drawn.
            #expect(!(s[0] == 50 && s[2] == 50 && min(s[1], s[3]) < middle && max(s[1], s[3]) > middle),
                    "the left border the last row leaves out: \(s)")
        }
        #expect(red == 4)
    }

    // Drawing the table leaves the page with the pen of the last cell's
    // borders, as when each cell stroked its own.
    @Test func thePageIsLeftWithThePenOfTheLastCell() {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        let data = rows(TestSupport.helvetica(pdf), 3, 2)
        data[2][1].setBorderColor(Color.blue).setBorderWidth(1.5)
        Table().setTableData(data, 0).setLocation(50, 50).drawOn(page)
        #expect(page.getPenColor() == [0, 0, 1])
        #expect(page.getPenWidth() == 1.5)
    }

    @Test func aCellThatWrapsAndSpansRowsDrawsItsBorderUnderTheWholeSpan() {
        // A cell that spans rows is drawn over all of them at once, so its
        // bottom border is drawn under the whole span and not at the end of
        // the rows its own text wraps into, which is where a cell that spans
        // no rows draws it.
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let data = spanning(font, 3, 2, 2)
        data[0][0].setText(longText)
        let page = Page(pdf, Letter.PORTRAIT)
        // The borders the cells' edges exactly, as above
        let table = Table().setTableData(data).setCellBorderWidth(0).setLocation(50, 50)
        let xy = table.drawOn(page)
        #expect(table.getRow(0)[0].getText() != longText, "the text did not wrap")
        // The rule over the span, the one under it, the one over the row below
        // it, which is the same line drawn by that row, and the one under the
        // table. The rows the text wrapped into draw none of their own.
        let ys = rulesAcrossTheFirstColumn(page)
        #expect(ys.count == 4)
        guard ys.count == 4 else { return }
        #expect(abs(ys[0] - (page.height - 50)) < 0.01, "the rule over the span")
        #expect(abs(ys[1] - ys[2]) < 0.01, "the span and the row under it do not meet")
        #expect(ys[1] < ys[0] && ys[1] > ys[3],
                "the rule under the span is not between the top and the bottom of the table")
        #expect(abs(ys[3] - (page.height - xy[1])) < 0.01, "the rule under the table")
    }

    @Test func aPageBreakKeepsTheWrappedLinesOfARowTogether() {
        // The lines a cell's text wraps into are rows of their own, which a
        // page break moves to the next page together, with the other cells of
        // the row. The row is put at each place near the end of the first page.
        var moved = false
        for at in 30..<50 {
            let pdf = TestSupport.newPDF()
            let font = TestSupport.helvetica(pdf)
            var data = [[Cell]]()
            for r in 0..<60 {
                let texts = (r == at) ? [longText, "beside"] : ["r\(r)", "x"]
                data.append(texts.map { text in
                    let cell = Cell(font, text)
                    cell.setWidth(60)
                    return cell
                })
            }
            let table = Table().setTableData(data, 1).setLocation(50, 50)
            table.setBottomMargin(20)
            var pages = [Page]()
            _ = table.drawOn(pdf, &pages, Letter.PORTRAIT)
            #expect(table.getRow(at)[0].getText() != longText, "the text did not wrap")
            var first = -1
            var last = -1
            var beside = -1
            for (i, page) in pages.enumerated() {
                let content = TestSupport.content(page)
                if content.contains(TestSupport.hex("one")) {
                    first = i
                }
                if content.contains(TestSupport.hex("twelve")) {
                    last = i
                }
                if content.contains(TestSupport.hex("beside")) {
                    beside = i
                }
            }
            #expect(first >= 0, "the wrapped text was not drawn")
            #expect(first == last, "row \(at): the page break cut the wrapped text")
            #expect(first == beside, "row \(at): the other cell of the row is not with its lines")
            if first == 1 && TestSupport.content(pages[0]).contains(TestSupport.hex("r\(at - 1)")) {
                moved = true
            }
        }
        #expect(moved, "no row was moved to the next page whole")
    }

    @Test func theWrappedLinesOfARowThatFitNoPageAreCutWhereThePageEnds() {
        // Moved to the next page, lines taller than a page would go past its
        // end there too, so they are drawn from where the row starts and go
        // on over the next pages.
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let text = (0..<200).map { "word\($0)" }.joined(separator: " ")
        let data = [["header", "h"], ["r1", "x"], [text, "beside"]].map { texts in
            texts.map { t in
                let cell = Cell(font, t)
                cell.setWidth(60)
                return cell
            }
        }
        let table = Table().setTableData(data, 1).setLocation(50, 50)
        table.setBottomMargin(20)
        var pages = [Page]()
        _ = table.drawOn(pdf, &pages, Letter.PORTRAIT)
        #expect(pages.count >= 3, "\(pages.count) pages")
        guard pages.count >= 3 else { return }
        #expect(table.getRowsRendered() == -1)
        let firstPage = TestSupport.content(pages[0])
        #expect(firstPage.contains(TestSupport.hex("r1")) && firstPage.contains(TestSupport.hex("word0")),
                "the row does not start on the first page, after the row above it")
        #expect(TestSupport.content(pages[pages.count - 1]).contains(TestSupport.hex("word199")))
    }

    @Test func aCellTallerThanAPageHoldsItsTextAndAPOfItOnEachPageAfter() throws {
        // A cell's text is the marked content of the cell, its TD, which is an
        // element of the page it starts on: the lines on the next pages are a P
        // of the cell there, one on each page, as an element is of one page, and
        // the TD lists them after its text, or a screen reader would not find them.
        let memory = MemoryPDF(Compliance.PDF_UA_1)
        memory.pdf.coreFontsInCompliance = true    // Draws in a core font
        memory.pdf.setTitle("Test")
        let font = TestSupport.helvetica(memory.pdf)
        let text = (0..<200).map { "word\($0)" }.joined(separator: " ")
        let data = [["header", "h"], ["r1", "x"], [text, "beside"]].map { texts in
            texts.map { t in
                let cell = Cell(font, t)
                cell.setWidth(60)
                return cell
            }
        }
        let table = Table().setTableData(data, 1).setLocation(50, 50)
        table.setBottomMargin(20)
        var pages = [Page]()
        _ = table.drawOn(memory.pdf, &pages, Letter.PORTRAIT)
        memory.pdf.addPages(pages)
        try memory.pdf.complete()
        let raw = TestSupport.latin1(memory.bytes)
        let range = NSRange(raw.startIndex..., in: raw)
        let p = try NSRegularExpression(pattern: "(\\d+) 0 obj\n<</S /P\n/P (\\d+) 0 R /Pg (\\d+) 0 R")
        var parent: String?
        var kids = ""
        var onPages = Set<String>()
        for match in p.matches(in: raw, range: range) {
            let group = { (n: Int) in String(raw[Range(match.range(at: n), in: raw)!]) }
            if parent == nil {
                parent = group(2)
            }
            #expect(group(2) == parent, "the P elements of the cell have two parents")
            kids += " " + group(1) + " 0 R"
            onPages.insert(group(3))
        }
        #expect(onPages.count == pages.count - 1, "P elements on \(onPages.count) pages")
        let cell = try NSRegularExpression(pattern: "\n" + (parent ?? "-")
                + " 0 obj\n<</S /TD\n[^\n]*\n/K \\[\\d+[ \\d]*"
                + NSRegularExpression.escapedPattern(for: kids) + "\\]")
        #expect(cell.numberOfMatches(in: raw, range: range) == 1,
                "the TD does not hold the text of its page and then the P elements of the pages after it")
    }

    // A table of 60 rows of two cells, "r0" to "r59" and "x", whose row at
    // index has the texts given instead.
    private func rowsWith(_ font: Font, _ index: Int, _ texts: [String] = []) -> [[Cell]] {
        return (0..<60).map { r in
            ((r == index) ? texts : ["r\(r)", "x"]).map { text in
                let cell = Cell(font, text)
                cell.setWidth(60)
                return cell
            }
        }
    }

    // The index of the last page that draws the text, or -1.
    private func pageOf(_ pages: [Page], _ text: String) -> Int {
        var page = -1
        for (i, p) in pages.enumerated() where TestSupport.content(p).contains(TestSupport.hex(text)) {
            page = i
        }
        return page
    }

    @Test func aRowKeptWithTheNextOneGoesToThePageOfTheNextOne() {
        // A heading row, whose text wraps, is kept with the row under it: a
        // page break does not fall between them, and moves both to the next
        // page. The rows are put at each place near the end of the first page.
        var moved = false
        for at in 30..<50 {
            let pdf = TestSupport.newPDF()
            let data = rowsWith(TestSupport.helvetica(pdf), at, [longText, "heading"])
            data[at + 1][0].setText("follows")
            let table = Table().setTableData(data, 1).setLocation(50, 50)
            table.setBottomMargin(20)
            table.keepRowWithNext(at)
            var pages = [Page]()
            _ = table.drawOn(pdf, &pages, Letter.PORTRAIT)
            let heading = pageOf(pages, "one")
            #expect(heading >= 0, "the heading was not drawn")
            #expect(heading == pageOf(pages, "twelve"), "row \(at): the page break cut the heading")
            #expect(heading == pageOf(pages, "follows"), "row \(at): the heading is not with the next row")
            if heading == 1 && pageOf(pages, "r\(at - 1)") == 0 {
                moved = true
            }
        }
        #expect(moved, "no heading was moved to the next page with the next row")
    }

    @Test func rowsKeptWithTheNextOneOneAfterAnotherAreKeptTogether() {
        for at in 30..<50 {
            let pdf = TestSupport.newPDF()
            let table = Table().setTableData(rowsWith(TestSupport.helvetica(pdf), -1), 1).setLocation(50, 50)
            table.setBottomMargin(20)
            table.keepRowWithNext(at).keepRowWithNext(at + 1).keepRowWithNext(at + 2)
            var pages = [Page]()
            _ = table.drawOn(pdf, &pages, Letter.PORTRAIT)
            let page = pageOf(pages, "r\(at)")
            for r in (at + 1)...(at + 3) {
                #expect(page == pageOf(pages, "r\(r)"), "row \(r) is not with row \(at)")
            }
        }
    }

    @Test func rowsKeptTogetherThatFitNoPageAreDrawnEachOnItsOwn() {
        // Moved to the next page, rows taller than a page would go past its
        // end there too, so they are drawn from where they start as if they
        // were not kept together: the pages hold the rows they hold without
        // the marks.
        var drawn = [[Page]]()
        for kept in [false, true] {
            let pdf = TestSupport.newPDF()
            let table = Table().setTableData(rowsWith(TestSupport.helvetica(pdf), -1), 1).setLocation(50, 50)
            table.setBottomMargin(20)
            if kept {
                for r in 1..<59 {
                    table.keepRowWithNext(r)
                }
            }
            var pages = [Page]()
            _ = table.drawOn(pdf, &pages, Letter.PORTRAIT)
            #expect(table.getRowsRendered() == -1)
            drawn.append(pages)
        }
        #expect(drawn[1].count == 2)
        for r in 1..<60 {
            #expect(pageOf(drawn[0], "r\(r)") == pageOf(drawn[1], "r\(r)"), "row \(r)")
        }
    }

    // The y of the baseline of the text on the page, or NaN.
    private func yOf(_ page: Page, _ text: String) -> Float {
        let content = TestSupport.content(page)
        let pattern = "[-0-9.]+ ([-0-9.]+) Td\\n(?:/F\\d+ [0-9.]+ Tf\\n)?\\[<" + TestSupport.hex(text) + ">\\] TJ"
        let regex = try! NSRegularExpression(pattern: pattern)
        guard let m = regex.firstMatch(in: content, range: NSRange(content.startIndex..., in: content)),
                let range = Range(m.range(at: 1), in: content) else {
            return Float.nan
        }
        return Float(content[range])!
    }

    // A table of 60 rows, a header row, the rows "r1" to "r58", and a footer
    // row with the texts given, drawn on as many pages as it needs.
    private func withFooter(_ pdf: PDF, _ footer: [String]) -> [Page] {
        let data = rowsWith(TestSupport.helvetica(pdf), 59, footer)
        let table = Table().setTableData(data, 1).setNumberOfFooterRows(1).setLocation(50, 50)
        table.setBottomMargin(20)
        var pages = [Page]()
        _ = table.drawOn(pdf, &pages, Letter.PORTRAIT)
        #expect(table.getRowsRendered() == -1)
        return pages
    }

    @Test func theFooterRowsAreDrawnUnderTheLastRowOfEveryPage() {
        let pages = withFooter(TestSupport.newPDF(), ["total", "sum"])
        #expect(pages.count == 2)
        guard pages.count == 2 else { return }
        for r in 1..<59 {
            let n = pages.reduce(0) { $0 + count(TestSupport.content($1), "<" + TestSupport.hex("r\(r)") + ">") }
            #expect(n == 1, "row \(r) is drawn \(n) times")
        }
        let rowHeight = yOf(pages[0], "r1") - yOf(pages[0], "r2")
        for (i, page) in pages.enumerated() {
            var last = 0
            for r in 1..<59 where !yOf(page, "r\(r)").isNaN {
                last = r
            }
            TestSupport.expectNear(rowHeight, yOf(page, "r\(last)") - yOf(page, "total"), 0.02)
            // The bottom of the footer, 4.7 under the baseline, is over the
            // bottom margin.
            #expect(yOf(page, "total") - 4.7 >= 20 - 0.01, "page \(i): the footer is in the margin")
        }
    }

    @Test func aFooterRowThatWrapsIsDrawnWholeOnEveryPage() {
        let pages = withFooter(TestSupport.newPDF(), [longText, "sum"])
        #expect(pages.count == 2)
        for page in pages {
            let content = TestSupport.content(page)
            #expect(content.contains(TestSupport.hex("one")) && content.contains(TestSupport.hex("twelve")))
            #expect(count(content, TestSupport.hex("sum")) == 1)
        }
    }

    @Test func theFooterRowsBeforeTheEndOfTheTableAreArtifacts() throws {
        let memory = MemoryPDF(Compliance.PDF_UA_1)
        memory.pdf.coreFontsInCompliance = true    // Draws in a core font
        memory.pdf.setTitle("Test")
        _ = memory.pdf.setTitle("Title")
        let pages = withFooter(memory.pdf, ["total", "sum"])
        #expect(pages.count == 2)
        guard pages.count == 2 else { return }
        for (i, page) in pages.enumerated() {
            let content = TestSupport.content(page)
            let before = String(content[..<content.range(of: TestSupport.hex("total"))!.lowerBound])
            let artifact = before.range(of: "/Artifact BMC", options: .backwards).map { a in
                before.range(of: "EMC", options: .backwards).map { a.lowerBound > $0.lowerBound } ?? true
            } ?? false
            #expect(artifact == (i < pages.count - 1), "page \(i)")
        }
        memory.pdf.addPages(pages)
        try memory.pdf.complete()
        let raw = TestSupport.latin1(memory.bytes)
        #expect(count(raw, "/S /Table\n") == 1)
        #expect(count(raw, "/S /TR\n") == 60)
        #expect(count(raw, "/S /TH\n") == 2)
        #expect(count(raw, "/S /TD\n") == 118)
    }

    @Test func measuringATableWithFooterRowsReturnsTheCornerDrawingDoes() {
        let pdf = TestSupport.newPDF()
        let data = rows(TestSupport.helvetica(pdf), 5, 3)
        data[4][0].setText("total")
        let table = Table().setTableData(data, 1).setNumberOfFooterRows(1).setLocation(20, 20)
        let measured = table.drawOn(nil)
        let page = Page(pdf, Letter.PORTRAIT)
        TestSupport.expectXY(measured[0], measured[1], table.drawOn(page))
        TestSupport.expectXY(245, 109.36, measured)
        #expect(count(TestSupport.content(page), TestSupport.hex("total")) == 1)
    }

    @Test func theFooterSumsAreTheTotalsOfThePageAndOfThePagesUpToIt() {
        // Rows r1 to r57 hold r + 0.25 in their second cell, but for row 10,
        // which holds no number, and the two footer rows the page total and
        // the total carried forward.
        let pdf = TestSupport.newPDF()
        let data = rowsWith(TestSupport.helvetica(pdf), -1)
        for r in 1..<59 {
            data[r][1].setText(r == 10 ? "n/a" : "\(r).25")
        }
        data[58][0].setText("page")
        data[59][0].setText("carried")
        let table = Table().setTableData(data, 1).setNumberOfFooterRows(2)
                .setPageSum(58, 1, 2).setRunningSum(59, 1, 2).setLocation(50, 50)
        table.setBottomMargin(20)
        // Until it is drawn, a cell has the sum of all the rows.
        #expect(table.getCellAt(58, 1).getText() == "1,657.00")
        var pages = [Page]()
        _ = table.drawOn(pdf, &pages, Letter.PORTRAIT)
        #expect(pages.count == 2)
        var carried: Int64 = 0
        for page in pages {
            var total: Int64 = 0
            for r in 1..<58 where r != 10 && !yOf(page, "r\(r)").isNaN {
                total += Int64(100 * r + 25)
            }
            carried += total
            let content = TestSupport.content(page)
            #expect(content.contains("<" + TestSupport.hex(Table.formatSum(total, 2)) + ">"),
                    "no page total \(Table.formatSum(total, 2))")
            #expect(content.contains("<" + TestSupport.hex(Table.formatSum(carried, 2)) + ">"),
                    "no total carried \(Table.formatSum(carried, 2))")
        }
        // Rows 1 to 57 but row 10: 1,643 and 56 quarters.
        #expect(carried == 164300 + 1400)
    }

    // A sum reads each cell once, its whole text: the lines of a number wrapped
    // in a narrow column were read as numbers, and 1,234,567.89 and
    // 1,000,000.00 came to 686.89; the lines "12" and "30" of "boxes 12" and
    // "pallets 30" came to 42 (the review of 30 October 2026, E2).
    @Test func aSumReadsTheWholeTextOfACell() {
        for c in [["1,234,567.89", "1,000,000.00", "2,234,567.89", "686.89"],
                  ["boxes 12", "pallets 30", "0.00", "42.00"]] {
            let pdf = TestSupport.newPDF()
            let font = TestSupport.helvetica(pdf)
            let data = ["Sum", c[0], c[1], ""].map { [Cell(font, $0)] }
            let table = Table().setTableData(data, 1).setNumberOfFooterRows(1).setRunningSum(3, 0, 2)
            table.setColumnWidth(0, 30)
            table.setLocation(50, 50)
            let page = Page(pdf, Letter.PORTRAIT)
            table.drawOn(page)
            let content = TestSupport.content(page)
            #expect(content.contains("<" + TestSupport.hex(c[2]) + ">"), "\(content)")
            #expect(!content.contains("<" + TestSupport.hex(c[3]) + ">"), "\(content)")
        }
    }

    @Test func aSumReadsTheNumbersAsRightAlignNumbersDoes() {
        #expect(Table.numberOf("1,234.50", 2) == 123450)
        #expect(Table.numberOf("(1,234.50)", 2) == -123450)
        #expect(Table.numberOf(" -5 ", 0) == -5)
        #expect(Table.numberOf("1.5E+3", 0) == 1500)
        #expect(Table.numberOf("1.5e1", 0) == 15)
        #expect(Table.numberOf("1'234", 0) == 1234)
        #expect(Table.numberOf(".5", 2) == 50)
        // Halves away from zero.
        #expect(Table.numberOf("0.125", 2) == 13)
        #expect(Table.numberOf("-0.125", 2) == -13)
        #expect(Table.numberOf("0.004", 2) == 0)
        #expect(Table.numberOf("0.5", 0) == 1)
        #expect(Table.numberOf("1.234.567", 0) == nil)
        #expect(Table.numberOf("n/a", 0) == nil)
        #expect(Table.numberOf("", 0) == nil)
        #expect(Table.numberOf("1234567890123456789", 0) == nil)
        #expect(Table.numberOf("1E99999", 0) == nil)
        // A space inside is not in a number (review of 11 October 2026, #15).
        #expect(Table.numberOf(". 5", 0) == nil)
        #expect(Table.numberOf("5 .", 0) == nil)
        #expect(Table.numberOf("(. 5)", 2) == nil)
        #expect(Table.formatSum(123450, 2) == "1,234.50")
        #expect(Table.formatSum(-1234567, 0) == "-1,234,567")
        #expect(Table.formatSum(5, 2) == "0.05")
        #expect(Table.formatSum(-5, 2) == "-0.05")
        #expect(Table.formatSum(0, 2) == "0.00")
        #expect(Table.formatSum(999, 0) == "999")
        #expect(Table.formatSum(1000, 0) == "1,000")
    }

    @Test func theTotalBroughtForwardIsTheTotalCarriedFromThePageBefore() {
        // A header row, a header row that brings the total forward, the rows
        // r2 to r58 with r + 0.25 in their second cell, and a footer row that
        // carries the total forward.
        let pdf = TestSupport.newPDF()
        let data = rowsWith(TestSupport.helvetica(pdf), -1)
        for r in 2..<59 {
            data[r][1].setText("\(r).25")
        }
        data[1][0].setText("brought")
        data[59][0].setText("carried")
        let table = Table().setTableData(data, 2).setNumberOfFooterRows(1)
                .setBroughtForwardSum(1, 1, 2).setRunningSum(59, 1, 2).setLocation(50, 50)
        table.setBottomMargin(20)
        var pages = [Page]()
        _ = table.drawOn(pdf, &pages, Letter.PORTRAIT)
        #expect(pages.count == 2)
        guard pages.count == 2 else { return }
        #expect(yOf(pages[0], "brought").isNaN, "the first page brings a total forward")
        var carried: Int64 = 0
        for r in 2..<59 where !yOf(pages[0], "r\(r)").isNaN {
            carried += Int64(100 * r + 25)
        }
        let next = TestSupport.content(pages[1])
        let text = "<" + TestSupport.hex(Table.formatSum(carried, 2)) + ">"
        #expect(TestSupport.content(pages[0]).contains(text), "the first page does not carry \(text)")
        #expect(next.contains(text), "the second page does not bring \(text) forward")
        // Under the header row, and over the rows of the page.
        let rowHeight = yOf(pages[0], "r2") - yOf(pages[0], "r3")
        TestSupport.expectNear(rowHeight, yOf(pages[1], "r0") - yOf(pages[1], "brought"), 0.02)
        var firstRow = 2
        while yOf(pages[1], "r\(firstRow)").isNaN {
            firstRow += 1
        }
        TestSupport.expectNear(rowHeight, yOf(pages[1], "brought") - yOf(pages[1], "r\(firstRow)"), 0.02)
        // The rows are each drawn once, and the total is that of all of them.
        for r in 2..<59 {
            let n = pages.reduce(0) { $0 + count(TestSupport.content($1), "<" + TestSupport.hex("r\(r)") + ">") }
            #expect(n == 1, "row \(r)")
        }
        // Rows 2 to 58: 1,710 and 57 quarters.
        #expect(next.contains("<" + TestSupport.hex(Table.formatSum(171000 + 1425, 2)) + ">"), "no total")
    }

    // The operator that sets the fill color, as a page writes it.
    private func fillOperator(_ pdf: PDF, _ color: Int32) -> String {
        let page = Page(pdf, Letter.PORTRAIT)
        page.setBrushColor(color)
        return TestSupport.content(page).trimmingCharacters(in: .whitespacesAndNewlines)
    }

    @Test func everyOtherRowOfTheBodyIsStriped() {
        // A header row, the rows r1 to r6 of the body, of which r4 wraps, and
        // a cell of r2 with a background of its own.
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let data = Array(rowsWith(font, 4, [longText, "x"])[0..<7])
        data[2][1].setBackgroundColor(0xFF0000)
        let table = Table().setTableData(data, 1).setAlternateRowColor(0x336699).setLocation(50, 50)
        let page = Page(pdf, Letter.PORTRAIT)
        _ = table.drawOn(page)
        var r4Lines = 0
        for r in 5..<table.getColumn(0).count where (table.getRow(r)[0].properties & Cell.CONTINUED) != 0 {
            r4Lines += 1
        }
        #expect(r4Lines > 0, "the text did not wrap")
        // r2, the lines of r4 and r6, two cells each, but the cell of r2 that
        // has a background of its own.
        let content = TestSupport.content(page)
        #expect(count(content, fillOperator(pdf, 0x336699)) == 2 * (1 + 1 + r4Lines + 1) - 1)
        #expect(count(content, fillOperator(pdf, 0xFF0000)) == 1)
        // The cells are as they were.
        #expect(table.getCellAt(2, 0).getBackgroundColor() == nil)
    }

    @Test func theHeaderAndTheFooterRowsHaveTheirStyle() throws {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let bold = try Font(pdf, CoreFont.HELVETICA_BOLD).setSize(9)
        let table = Table().setTableData(rowsWith(font, -1), 1).setNumberOfFooterRows(1)
                .setHeaderRowStyle(bold, Color.white, Color.darkblue)
                .setFooterRowStyle(nil, Color.transparent, Color.lightgray)
        let header = table.getCellAt(0, 1)
        #expect(header.getFont() === bold)
        #expect(header.fontSize == 9)
        TestSupport.expectRGB(1, 1, 1, header.getTextColor())
        #expect(header.backgroundColor == Color.darkblue)
        // The footer keeps its font and its text color, and the body is as it was.
        let footer = table.getCellAt(59, 0)
        #expect(footer.getFont() === font)
        TestSupport.expectRGB(0, 0, 0, footer.getTextColor())
        #expect(footer.backgroundColor == Color.lightgray)
        #expect(table.getCellAt(1, 0).getBackgroundColor() == nil)
        #expect(table.getCellAt(1, 0).getFont() === font)
    }

    @Test func theColumnsShareTheWidthOfTheTable() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        // Two of four columns have percentages, and the other two share what
        // is left of 100; in either order of the calls.
        expectWidths(Table().setTableData(rows(font, 3, 4), 1)
                .setColumnWidthsInPercent(10, 40).setWidth(500), [50, 200, 125, 125])
        expectWidths(Table().setTableData(rows(font, 3, 4), 1)
                .setWidth(500).setColumnWidthsInPercent(10, 40), [50, 200, 125, 125])
        // Percentages that do not add up to 100 are shares.
        expectWidths(Table().setTableData(rows(font, 3, 2), 1)
                .setColumnWidthsInPercent(30, 90).setWidth(400), [100, 300])
        // fitToWidth, and setWidth with no percentages, share it by the widths.
        let table = Table().setTableData(rows(font, 3, 2), 1).setColumnWidth(0, 60).setColumnWidth(1, 120)
        expectWidths(table.fitToWidth(360), [120, 240])
        expectWidths(table.setWidth(90), [30, 60])
        TestSupport.expectNear(90, table.getWidth(), 0.001)
    }

    private func expectWidths(_ table: Table, _ widths: [Float]) {
        for (i, w) in widths.enumerated() {
            TestSupport.expectNear(w, table.getColumnWidth(i), 0.001)
            for r in 0..<3 {
                TestSupport.expectNear(w, table.getCellAt(r, i).getWidth(), 0.001)
            }
        }
    }

    @Test func aColumnAsWideAsItsTextDoesNotWrapIt() throws {
        // In IBM Plex Sans Bold at 11 points, the width that
        // autoAdjustColumnWidths gives the column of "a", less the padding,
        // comes out a little less than the width of "a" in floating point.
        let pdf = TestSupport.newPDF()
        let font = try Font(pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Bold.otf")).setSize(11)
        let rows = [[Cell(font, "a"), Cell(font, "b")], [Cell(font, "1"), Cell(font, "2")]]
        let table = Table().setTableData(rows, 1)
        table.autoAdjustColumnWidths()
        #expect(table.getNumVerCells(table.getRow(0), 0) == 1)
        var pages = [Page]()
        _ = table.drawOn(pdf, &pages, Letter.PORTRAIT)
        #expect(pages.count == 1)
    }

    @Test func aWordWiderThanItsColumnHasNoEmptyLine() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let cell = Cell(font, "ab")
        cell.setWidth(cell.getLeftPadding() + cell.getRightPadding() + 1)
        let table = Table().setTableData([[cell]], 0)
        // A line for each letter, and none before them.
        #expect(table.getNumVerCells(table.getRow(0), 0) == 2)
        var pages = [Page]()
        _ = table.drawOn(pdf, &pages, Letter.PORTRAIT)
        #expect(pages.count == 1)
    }

    @Test func aWordBrokenToFitAColumnKeepsItsCharactersWhole() throws {
        // A character outside the basic plane is more than one byte of the
        // text, and the bytes are not drawn on more than one line.
        let pdf = TestSupport.newPDF()
        let font = try Font(pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf")).setSize(11)
        let cell = Cell(font, "a\u{1F600}b")
        // A column narrower than any of the characters.
        cell.setWidth(6)
        let table = Table().setTableData([[cell]], 0)
        table.wrapAroundCellText()
        var lines = [String]()
        for i in 0..<3 {
            lines.append(table.getRow(i)[0].getText()!)
        }
        #expect(lines == ["a", "\u{1F600}", "b"])
    }

    @Test func aWordWiderThanItsColumnStartsALineOfItsOwn() {
        // It is broken between its characters on lines of its own, not after
        // the words before it, nor after the end of another such word, which
        // made "listic e" a line (5 October 2026).
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let cell = Cell(font, "Hi Supercalifragilistic expialidocious ok")
        cell.setWidth(cell.getLeftPadding() + cell.getRightPadding() + 50)
        let table = Table().setTableData([[cell]], 0)
        table.wrapAroundCellText()
        var lines = [String]()
        for i in 0..<5 {
            lines.append(table.getRow(i)[0].getText()!)
        }
        #expect(lines == ["Hi", "Supercal", "ifragilistic", "expialido", "cious ok"])
    }

    @Test func aLineBrokenBeforeAWordWiderThanItsColumnEndsWithoutTheSpace() throws {
        // The second word does not fit the column, and its first character does
        // not fit after the first word, so the first line is the first word.
        let pdf = TestSupport.newPDF()
        let font = try Font(pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf")).setSize(10)
        let cell = Cell(font, "abcd Wxyzwxyzw")
        cell.setWidth(30)
        let table = Table().setTableData([[cell]], 0)
        table.wrapAroundCellText()
        #expect(table.getRow(0)[0].getText() == "abcd")
    }

    @Test func theLinesOfTheCellsAreBlackWhateverPenColorThePageHas() throws {
        let page = TestSupport.newPage()
        page.setPenColor(Color.blue)
        let table = Table().setTableData(rows(TestSupport.helvetica(page.pdf), 2, 2), 0)
        table.setLocation(50, 50)
        table.drawOn(page)
        let content = TestSupport.content(page)
        let lines = try #require(content.range(of: " l\n"))
        let before = String(content[..<lines.lowerBound])
        let black = try #require(before.range(of: "0 0 0 RG\n", options: .backwards))
        let color = try #require(before.range(of: " RG\n", options: .backwards))
        #expect(before.index(black.lowerBound, offsetBy: 5) == color.lowerBound)
    }

    @Test func columnPercentagesThatAreAll0ShareTheWidthEqually() {
        let pdf = TestSupport.newPDF()
        let table = Table().setTableData(rows(TestSupport.helvetica(pdf), 1, 2), 0)
        table.setColumnWidthsInPercent(0, 0)
        table.setWidth(300)
        #expect(abs(table.getColumnWidth(0) - 150) < 0.01)
        #expect(abs(table.getColumnWidth(1) - 150) < 0.01)
    }

    @Test func aTableWithoutLinesHasNoneUnderItsHeader() {
        let page = TestSupport.newPage()
        let table = Table().setTableData(rows(TestSupport.helvetica(page.pdf), 3, 2), 1)
        table.setCellBorders(false)
        table.setLocation(50, 50)
        table.drawOn(page)
        #expect(!TestSupport.content(page).contains(" l\n"))
    }

    @Test func drawnFromAPageStartsOnItUnderItsContent() {
        // The table starts on the page given, under the top margin of the first
        // page, and goes on to new pages, which are added to the list.
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let first = Page(pdf, Letter.PORTRAIT, false)
        TextLine(font, "Heading").setLocation(20, 40).drawOn(first)
        let table = Table().setTableData(rows(font, 60, 1), 1).setLocation(20, 20)
        table.setFirstPageTopMargin(500)
        var pages = [first]
        table.drawOn(pdf, first, &pages, Letter.PORTRAIT)
        #expect(pages.count == 3 && pages[0] === first)
        guard pages.count == 3 else { return }
        let content = TestSupport.content(first)
        let heading = content.range(of: TestSupport.hex("Heading"))
        let row0 = content.range(of: TestSupport.hex("row0"))
        #expect(heading != nil && row0 != nil && heading!.lowerBound < row0!.lowerBound,
                "the table is not drawn on the first page after its heading")
        #expect(TestSupport.content(pages[2]).contains(TestSupport.hex("row59")),
                "the last row is not on the last page")
    }

    private func paddingRows(_ font: Font) -> [[Cell]] {
        return [
            [Cell(font, "Name"), Cell(font, "Notes")],
            [Cell(font, "a"), Cell(font, "a note long enough to wrap to more than one line of its column")],
        ]
    }

    @Test func setCellPaddingIsThePaddingOfEveryCell() throws {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        // The table's padding, and the same set cell by cell, are the same table
        let cells = paddingRows(font)
        for row in cells {
            for cell in row {
                cell.setLeftPadding(4).setRightPadding(4).setTopPadding(3).setBottomPadding(3)
            }
        }
        let byTable = Table().setTableData(paddingRows(font), 1).setCellPadding(4, 3)
        let byCell = Table().setTableData(cells, 1)
        let plain = Table().setTableData(paddingRows(font), 1)
        for table in [byTable, byCell, plain] {
            table.setColumnWidth(0, 60).setColumnWidth(1, 90)
            table.setLocation(20, 20)
        }
        let a = byTable.drawOn(Page(pdf, Letter.PORTRAIT))
        let b = byCell.drawOn(Page(pdf, Letter.PORTRAIT))
        let c = plain.drawOn(Page(pdf, Letter.PORTRAIT))
        #expect(a == b)
        #expect(a[1] > c[1])
        // Where the four ports end it, the same in each
        #expect(a == [170, 123.23201])
    }

    @Test func theLinesOfAWrappedCellAreEvenlyApartWithItsPadding() {
        // With 8 points over and under the text, the 8 under it were between
        // the first two lines of a wrapped cell, and its last line had Cell's
        // 2 (the review of 9 October 2026). The lines are 2 apart, as the rows
        // of a wrap are, and the 8 are over the first and under the last.
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let data = [
            [Cell(font, "a"), Cell(font, "a note long enough to wrap to four lines or more of text")],
        ]
        let table = Table().setTableData(data, 0)
        table.setColumnWidth(0, 50)
        table.setColumnWidth(1, 60)
        table.setCellPadding(4, 8)
        table.setLocation(20, 20)
        table.drawOn(Page(pdf, Letter.PORTRAIT))
        let heights = table.heights
        #expect(heights.count >= 4, "\(heights.count) rows")
        guard heights.count >= 4 else { return }
        let line = heights[1] - 2   // A middle line: none over it, 2 under it
        TestSupport.expectNear(line + 8 + 2, heights[0], 0.001, "the first line")
        for r in 1..<(heights.count - 1) {
            TestSupport.expectNear(line + 2, heights[r], 0.001, "a middle line")
        }
        TestSupport.expectNear(line + 8, heights[heights.count - 1], 0.001, "the last line")
    }

    // Drawing a table leaves the caller's cells as they were: a long text was
    // cut to its first line in the cell, and a table made again of the cells
    // lost the rest (review of 11 October 2026, #12).
    @Test func drawingLeavesTheCellsAsTheyWere() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let long = String(repeating: "a long text that wraps over several lines ", count: 4)
        let data = [[Cell(font, "Header")], [Cell(font, long)]]
        let table = Table().setTableData(data, 1)
        table.setColumnWidth(0, 80)
        table.setLocation(20, 20)
        table.drawOn(Page(pdf, Letter.PORTRAIT))
        #expect(data[1][0].getText() == long, "the cell's text is \(data[1][0].getText() ?? "nil") after drawing")
    }

    // Drawing a table leaves the text block and the marker of a cell where the
    // caller put them: it moved them to where the cell drew them (review of
    // 12 October 2026, R22).
    @Test func drawingLeavesTheTextBlockAndTheMarkerWhereTheyWere() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let textBlock = TextBlock(font, "a text block in a cell")
        textBlock.setLocation(50, 60)
        let point = Point(5, 5)
        let data = [[Cell(font, "Header")], [Cell(font, "").setTextBlock(textBlock)],
                    [Cell(font, "marked").setMarker(point, Alignment.LEFT)]]
        let table = Table().setTableData(data, 1)
        table.setColumnWidth(0, 120)
        table.setLocation(200, 300)
        table.drawOn(Page(pdf, Letter.PORTRAIT))
        #expect(textBlock.x == 50 && textBlock.y == 60, "the text block is at \(textBlock.x), \(textBlock.y)")
        #expect(point.getX() == 5 && point.getY() == 5, "the point is at \(point.getX()), \(point.getY())")
    }

    // AutoAdjustColumnWidths measures the cells of a row longer than the first:
    // it sized the widths from the first row and indexed past them (review of
    // 11 October 2026, #17).
    @Test func autoAdjustColumnWidthsMeasuresARowLongerThanTheFirst() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let data = [
            [Cell(font, "a"), Cell(font, "b")],
            [Cell(font, "a"), Cell(font, "b"), Cell(font, "a wide third cell")],
        ]
        Table().setTableData(data, 1).autoAdjustColumnWidths()
        #expect(data[1][2].getWidth() > data[1][0].getWidth(),
                "the third cell is \(data[1][2].getWidth()) wide, the first \(data[1][0].getWidth())")
    }

    // A table whose first row is empty is drawn: its rows are completed from
    // the first row that has cells, and the empty row was drawn from its first
    // cell; rows of no cells draw nothing, as no rows do (review of 11 October
    // 2026, #18).
    @Test func anEmptyFirstRowIsDrawn() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        for data in [[[], [Cell(font, "a")]], [[]], [[], []]] as [[[Cell]]] {
            let table = Table().setTableData(data, 1)
            table.setLocation(20, 20)
            table.drawOn(Page(pdf, Letter.PORTRAIT))
            table.autoAdjustColumnWidths()
        }
    }

    // A cell's word too wide for its column breaks at a soft hyphen, the line
    // ending with a hyphen (review of 11 October 2026, #21).
    @Test func aCellBreaksAWordAtASoftHyphen() {
        let font = TestSupport.helvetica(TestSupport.newPDF())
        let cell = Cell(font, TestSupport.softHyphenWord)
        cell.setWidth(TestSupport.softHyphenWidth(font))
        cell.setLeftPadding(0)
        cell.setRightPadding(0)
        let lines = Table().wrapCellText([cell], 0).map { $0.replacingOccurrences(of: "\u{00AD}", with: "") }
        guard lines.count >= 2 && lines[0] == "Donaudampf-" else {
            Issue.record("the lines \(lines)")
            return
        }
        #expect(lines.joined().replacingOccurrences(of: "-", with: "") == "Donaudampfschifffahrt", "\(lines)")
    }

    // A row drawn whole that fits a page from its top, but not under the
    // first-page top margin, goes on the next page: it was refused, though the
    // next page had room for it (review of 17 October 2026).
    @Test func aRowDrawnWholeGoesOnTheNextPageWhenTheFirstHasNoRoom() {
        func drawsWhole(_ words: Int, _ firstPageTopMargin: Float) -> Bool {
            let memory = MemoryPDF()
            let font = TestSupport.helvetica(memory.pdf)
            var text = ""
            for i in 0..<words {
                text += "word\(i) "
            }
            let cell = Cell(font, "")
            cell.setTextBlock(TextBlock(font, text))
            cell.setWidth(70.0)
            let table = Table().setTableData([[cell]], 0)
            table.setLocation(50.0, 50.0)
            table.setBottomMargin(30.0)
            if firstPageTopMargin > 0 {
                _ = table.setFirstPageTopMargin(firstPageTopMargin)
            }
            var pages = [Page]()
            table.drawOn(memory.pdf, &pages, Letter.PORTRAIT)
            memory.pdf.addPages(pages)
            do {
                try memory.pdf.complete()
                return true
            } catch {
                return false
            }
        }
        var moved = 0
        for words in 40...70 where drawsWhole(words, 0) {
            #expect(drawsWhole(words, 400), "the row of \(words) words is refused under the margin")
            moved += 1
        }
        #expect(moved > 0 && moved < 31, "the rows tried are of every height: \(moved)")
    }

    // A row or column that is not there is the port's error, not a panic: a
    // SetVisibleColumns past the last column left rows of no cells, which panicked
    // when they were drawn (the review of 30 October 2026, E7 and G9).
    @Test func aWrongIndexFailsTheDocument() throws {
        let misuses: [(Table, Font) -> Void] = [
            { table, _ in table.setVisibleColumns(5) },
            { table, _ in table.setVisibleColumns(-1) },
            { table, _ in table.setVisibleColumns() },
            { table, _ in table.setTextAlignmentInColumn(-1, Alignment.LEFT) },
            { table, _ in table.setTextColorInColumn(-1, 0) },
            { table, font in table.setFontInColumn(-1, font) },
            { table, _ in table.setColumnWidth(-1, 10) },
            { table, _ in table.setTextColorInRow(-1, 0) },
            { table, font in table.setFontInRow(-1, font) },
            { table, _ in table.removeLineBetweenRows(-1, 0) },
            { table, _ in table.removeLineBetweenRows(0, 5) },
            { table, _ in table.getCellAt(5, 0).setText("x") },
            { table, _ in table.getCellAt(-5, 0).setText("x") },
            { table, _ in table.getCellAt(0, 5).setText("x") },
            { table, _ in _ = table.getRow(5) },
            { table, _ in _ = table.getRow(-1) },
            { table, _ in _ = table.getColumn(-1) },
            { table, _ in _ = table.getColumnWidth(5) },
        ]
        #expect(Table().getCellAt(0, 0).getText() == nil)
        for misuse in misuses {
            let memory = MemoryPDF()
            let font = TestSupport.helvetica(memory.pdf)
            let table = Table().setTableData([[Cell(font, "a")], [Cell(font, "b")]], 1)
            misuse(table, font)
            table.drawOn(Page(memory.pdf, Letter.PORTRAIT))
            let error = #expect(throws: PDFjetError.self) { try memory.pdf.complete() }
            let message = TestSupport.message(error)
            #expect(message.contains("The table has no"), "got \(message)")
        }
    }

    // The width and the percentages take effect whichever comes first, the data
    // or they: given before the data, they were lost (the review of 30 October
    // 2026, E8).
    @Test func aWidthSetBeforeTheDataIsKept() {
        let font = TestSupport.helvetica(TestSupport.newPDF())
        let table = Table().setColumnWidthsInPercent(25, 75).setWidth(400)
                .setTableData([[Cell(font, "a"), Cell(font, "b")]], 0)
        #expect(abs(table.getColumnWidth(0) - 100) < 1e-3)
        #expect(abs(table.getColumnWidth(1) - 300) < 1e-3)
    }

    // An index that was wrong before setTableData does not fail the data that
    // came after it.
    @Test func aWrongIndexDoesNotOutliveTheDataItWasWrongFor() throws {
        let memory = MemoryPDF()
        let font = TestSupport.helvetica(memory.pdf)
        let table = Table()
        _ = table.getRow(3)
        _ = table.setTableData([[Cell(font, "x")]], 0)
        _ = table.drawOn(Page(memory.pdf, Letter.PORTRAIT))
        try memory.pdf.complete()
    }

    // A negative number of header rows is refused: -1 was the value of a table
    // drawn whole, and the table drew nothing, with no error.
    @Test func aNegativeNumberOfHeaderRowsIsRefused() {
        let memory = MemoryPDF()
        let font = TestSupport.helvetica(memory.pdf)
        _ = Table().setTableData(rows(font, 5, 2), -1).drawOn(Page(memory.pdf, Letter.PORTRAIT))
        let error = #expect(throws: PDFjetError.self) { try memory.pdf.complete() }
        #expect(TestSupport.message(error) ==
                "The PDF was not completed because of an earlier error: The number of header rows cannot be negative.")
    }

    // A token broken into thousands of lines takes time in proportion to its
    // length: the whole of the rest of it was measured for each line.
    @Test func aLongTokenTakesLinearTime() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        expectLinearTime(5000) { n in
            let table = Table().setTableData([[Cell(font, "a"), Cell(font, String(repeating: "x", count: n))]], 0)
            table.setColumnWidth(0, 100).setColumnWidth(1, 100)
            var pages = [Page]()
            _ = table.drawOn(pdf, &pages, Letter.PORTRAIT)
        }
    }
}

