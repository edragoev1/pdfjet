/**
 * PageTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Testing
@testable import PDFjet

@Suite struct PageTests {
    @Test func aNewPageTracksTheDefaultGraphicsState() {
        let page = TestSupport.newPage()
        #expect(page.getPenWidth() == 1)
        TestSupport.expectRGB(0, 0, 0, page.getPenColor())
        TestSupport.expectRGB(0, 0, 0, page.getBrushColor())
    }

    @Test func cmykSettersWriteCmykAndTrackTheRgbOfTheStandard() {
        let page = TestSupport.newPage()
        page.setPenColorCMYK(0, 1, 1, 0)
        page.setBrushColorCMYK(0, 0, 0, 1)
        #expect(TestSupport.content(page) == "0 1 1 0 K\n0 0 0 1 k\n")
        TestSupport.expectRGB(1, 0, 0, page.getPenColor())
        TestSupport.expectRGB(0, 0, 0, page.getBrushColor())
    }

    @Test func restoreGraphicsStateRestoresTheTrackedState() {
        let page = TestSupport.newPage()
        page.setPenColor(Int32(0xFF0000))
        page.saveGraphicsState()
        page.setPenWidth(3)
        page.setPenColor(Int32(0x00FF00))
        page.restoreGraphicsState()
        #expect(page.getPenWidth() == 1)
        TestSupport.expectRGB(1, 0, 0, page.getPenColor())
        #expect(TestSupport.content(page).hasSuffix("q\n3 w\n0 1 0 RG\nQ\n"), "\(TestSupport.content(page))")
    }

    @Test func aColorOrPenWidthThatIsSetAlreadyIsNotWrittenAgain() {
        let page = TestSupport.newPage()
        page.setBrushColor(Color.black)     // Written, as a new page has written no color
        page.setBrushColor(Color.black)
        page.setPenColor(Color.red)
        page.setPenColor([Float(1), 0, 0])
        page.setPenWidth(0.5)
        page.setDefaultPenWidth()           // 0.5, set already
        #expect(TestSupport.content(page) == "0 0 0 rg\n1 0 0 RG\n0.5 w\n")
    }

    @Test func qAndQKeepWhatTheContentHasWritten() {
        let page = TestSupport.newPage()
        page.setBrushColor(Color.black)
        page.saveGraphicsState()
        page.setBrushColor(Color.blue)
        page.setBrushColor(Color.blue)
        page.restoreGraphicsState()
        page.setBrushColor(Color.black)     // Q restored black
        page.setBrushColor(Color.blue)
        #expect(TestSupport.content(page) == "0 0 0 rg\nq\n0 0 1 rg\nQ\n0 0 1 rg\n")
    }

    @Test func transformScalesTheHeightUntilTheStateIsRestored() {
        // transform divides the height of the page by the vertical scale, so
        // the y coordinates that follow are measured in the space it made. A
        // restore has the height back, where every coordinate after it was
        // measured from the scaled height.
        let page = TestSupport.newPage()
        var values = [Float](repeating: 0.0, count: 9)
        values[Page.MSCALE_X] = 2.0
        values[Page.MSCALE_Y] = 2.0
        page.moveTo(10, 100)
        page.saveGraphicsState()
        page.transform(values)
        page.moveTo(10, 100)
        page.restoreGraphicsState()
        page.moveTo(10, 100)
        #expect(TestSupport.content(page) == "10 692 m\nq\n2 0 0 2 0 0 cm\n10 296 m\nQ\n10 692 m\n")
    }

    @Test func anRgbColorAfterACmykColorIsWritten() {
        let page = TestSupport.newPage()
        page.setBrushColor(Color.black)
        page.setBrushColorCMYK(0, 0, 0, 1)
        page.setBrushColor(Color.black)
        #expect(TestSupport.content(page) == "0 0 0 rg\n0 0 0 1 k\n0 0 0 rg\n")
    }

    @Test func theFontOfTheTextIsWrittenWhenItChanges() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let page = Page(pdf, Letter.PORTRAIT)
        TextLine(font, "a").setLocation(10, 20).drawOn(page)
        TextLine(font, "b").setLocation(10, 40).drawOn(page)
        TextLine(font, "c").setFontSize(14).setLocation(10, 60).drawOn(page)
        page.saveGraphicsState()
        TextLine(font, "d").setLocation(10, 80).drawOn(page)
        page.restoreGraphicsState()
        TextLine(font, "e").setFontSize(14).setLocation(10, 100).drawOn(page)
        let content = TestSupport.content(page)
        let fonts = content.split(separator: "\n").filter { $0.hasSuffix(" Tf") }.map { String($0.split(separator: " ",
                maxSplits: 1)[1]) }
        #expect(fonts == ["12 Tf", "14 Tf", "12 Tf"], "\(content)")
    }

    @Test func fillRectWritesOneRectangleWithTheEdgesOfThePath() {
        var page = TestSupport.newPage()
        page.fillRect(10, 20, 30, 40)
        #expect(TestSupport.content(page) == "10 732 30 40 re\nf\n")

        // A path wrote the top edge at 792 and the bottom one at 791.99, where
        // rounding the height alone would make it 0.
        page = TestSupport.newPage()
        page.fillRect(0, 0.004, 1, 0.004)
        #expect(TestSupport.content(page) == "0 791.99 1 0.01 re\nf\n")

        // Far outside the page the rectangle is still a path.
        page = TestSupport.newPage()
        page.fillRect(200000, 0, 10, 10)
        #expect(TestSupport.content(page) == "200000 792 m\n200010 792 l\n200010 782 l\n200000 782 l\nf\n")
    }

    @Test func gettersReturnCopies() {
        let page = TestSupport.newPage()
        var pen = page.getPenColor()
        pen[0] = 1
        var brush = page.getBrushColor()
        brush[0] = 1
        TestSupport.expectRGB(0, 0, 0, page.getPenColor())
        TestSupport.expectRGB(0, 0, 0, page.getBrushColor())
        page.drawLine(0, 0, 10, 10)
        var content = page.getContent()
        content[0] = UInt8(ascii: "X")
        #expect(page.getContent()[0] != UInt8(ascii: "X"))
    }

    @Test func appendWritesStringsInUtf8AndIntegersAndNumbersInDecimal() {
        let euros = String(repeating: "\u{20AC}", count: 256)
        let digits = String(repeating: "0123456789", count: 1000) + "\u{E9}"
        let page = TestSupport.newPage()
        page.append("BT \u{E9}\u{2260}\u{1F600} ")
        page.append(-2147483648 as Int)
        page.append(UInt8(ascii: " "))
        page.append(2147483647 as Int)
        page.append(UInt8(ascii: " "))
        page.append(Float(-8388607.5))
        page.append(UInt8(ascii: " "))
        page.append(Float(0.125))
        page.append(UInt8(ascii: " "))
        page.append(euros)
        page.append(UInt8(ascii: " "))
        page.append(digits)
        let expected = "BT \u{E9}\u{2260}\u{1F600} -2147483648 2147483647 -8388607.5 0.13 " + euros + " " + digits
        #expect(page.getContent() == Array(expected.utf8))
    }

    @Test func drawLineWritesAStrokedPathWithTheYFlipped() {
        let page = TestSupport.newPage()
        page.drawLine(10, 20, 30, 40)
        let content = TestSupport.content(page)
        #expect(content.contains("10 772 m\n30 752 l\nS\n"), "\(content)")
    }

    @Test func aGoToLinkPointsAtItsDestinationOnAnotherPage() throws {
        let memory = MemoryPDF()
        let font = TestSupport.helvetica(memory.pdf)
        let page1 = Page(memory.pdf, Letter.PORTRAIT)
        TextLine(font, "Go").setGoToAction("there").setLocation(50, 50).drawOn(page1)
        Rect(10, 10, 20, 20).setGoToAction("there").drawOn(page1)
        let page2 = Page(memory.pdf, Letter.PORTRAIT)
        page2.addDestination("there", 30, 100)
        try memory.pdf.complete()
        let file = TestSupport.latin1(memory.bytes)
        // The text and the rect link to the destination, 100 points down page 2
        #expect(file.components(separatedBy: "/Dest [").count - 1 == 2, "\(file)")
        #expect(file.components(separatedBy: "/XYZ 30 692 0]").count - 1 == 2, "\(file)")
        #expect(file.components(separatedBy: "/Subtype /Link").count - 1 == 2, "\(file)")
    }

    @Test func aTextLineAddsItsDestinationWhenItIsDrawn() throws {
        let memory = MemoryPDF()
        let font = TestSupport.helvetica(memory.pdf)
        let page1 = Page(memory.pdf, Letter.PORTRAIT)
        TextLine(font, "Go").setGoToAction("there").setLocation(50, 50).drawOn(page1)
        let page2 = Page(memory.pdf, Letter.PORTRAIT)
        let target = TextLine(font, "There").setDestination("there")
        target.setLocation(30, 100 + font.getSize())
        target.drawOn(page2)
        try memory.pdf.complete()
        let file = TestSupport.latin1(memory.bytes)
        // The destination is at the left edge of page 2, a font size above the baseline.
        #expect(target.getDestination() == "there")
        #expect(file.components(separatedBy: "/Dest [").count - 1 == 1, "\(file)")
        #expect(file.components(separatedBy: "/XYZ 0 692 0]").count - 1 == 1, "\(file)")
    }

    @Test func positiveAnglesTurnClockwise() throws {
        let memory = MemoryPDF()
        let font = TestSupport.helvetica(memory.pdf)
        let page = Page(memory.pdf, Letter.PORTRAIT)
        // y grows downward, so text turned a quarter clockwise runs down the page
        // and text turned a quarter counterclockwise runs up from its location.
        let down = TextLine(font, "Down").setTextRotation(90).setLocation(100, 100).drawOn(page)
        let up = TextLine(font, "Up").setTextRotation(-90).setLocation(300, 100).drawOn(page)
        #expect(down[1] > 100 + font.stringWidth("Down") / 2, "down \(down[1])")
        #expect(abs(up[1] - 100) < 0.01, "up \(up[1])")
        page.setRotation(90)
        try memory.pdf.complete()
        let file = TestSupport.latin1(memory.bytes)
        #expect(file.contains("/Rotate 90"), "no /Rotate 90")
    }

    @Test func aPathWithFewerThanTwoPointsPaintsNothing() {
        let page = TestSupport.newPage()
        var path = [Point]()
        page.drawPath(path, PathOperator.STROKE)
        path.append(Point(10, 10))
        page.drawPath(path, PathOperator.STROKE)
        #expect(TestSupport.content(page) == "")
    }

    @Test func theShapesAreDrawnOrFilled() {
        let page = TestSupport.newPage()
        page.drawCircle(50, 50, 10)
        page.fillCircle(50, 50, 10)
        page.drawRoundedRect(10, 10, 100, 50, 5, 5)
        page.fillRoundedRect(10, 10, 100, 50, 5, 5)
        // A drawn shape is stroked with S, and a filled one filled with f.
        let painted = TestSupport.content(page)
                .split(whereSeparator: { $0 == " " || $0 == "\n" })
                .map(String.init)
                .filter { $0 == "S" || $0 == "f" }
        #expect(painted == ["S", "f", "S", "f"])
    }

    @Test func aRadioButtonFontSizeLeavesTheFontAlone() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let page = Page(pdf, Letter.PORTRAIT)
        RadioButton(font, "Yes").setLocation(50, 50).setFontSize(20).drawOn(page)
        #expect(font.getSize() == 12)
        #expect(TestSupport.content(page).contains(" 20 Tf\n"), "\(TestSupport.content(page))")
    }

    @Test func importedContentIsSeparatedFromTheOperatorAfterIt() {
        let page = TestSupport.newPage()
        page.drawContents(TestSupport.bytes("BT ET"), 100, 0, 0, 1, 1)
        #expect(TestSupport.content(page).contains("BT ET\nQ\n"), "\(TestSupport.content(page))")
    }
    @Test func beginStructElementGroupsWhatIsDrawnIntoAList() throws {
        // The items of a list are drawn one at a time, so nothing but the page
        // can hold them together: L for the list, LI for each item, and Lbl
        // and LBody for the label and the body of the item.
        let memory = MemoryPDF(Compliance.PDF_UA_1)
        memory.pdf.coreFontsInCompliance = true    // Draws in a core font
        memory.pdf.setTitle("Test")
        _ = memory.pdf.setTitle("Title")
        let font = TestSupport.helvetica(memory.pdf)
        let page = Page(memory.pdf, Letter.PORTRAIT)
        page.beginStructElement(StructElem.L)
        for (i, item) in ["one", "two"].enumerated() {
            page.beginStructElement(StructElem.LI)
            TextLine(font, "\(i + 1).").setStructureType(StructElem.LBL)
                    .setLocation(50.0, 50.0 + 20.0*Float(i)).drawOn(page)
            page.beginStructElement(StructElem.LBODY)
            TextLine(font, item).setLocation(70.0, 50.0 + 20.0*Float(i)).drawOn(page)
            page.endStructElement()
            page.endStructElement()
        }
        page.endStructElement()
        try memory.pdf.complete()
        let raw = TestSupport.latin1(memory.bytes)
        #expect(raw.components(separatedBy: "/S /L\n").count - 1 == 1)
        #expect(raw.components(separatedBy: "/S /LI\n").count - 1 == 2)
        #expect(raw.components(separatedBy: "/S /Lbl\n").count - 1 == 2)
        #expect(raw.components(separatedBy: "/S /LBody\n").count - 1 == 2)
    }

    @Test func endStructElementWithoutABeginIsRefused() throws {
        let memory = MemoryPDF(Compliance.PDF_UA_1)
        memory.pdf.setTitle("Test")
        _ = memory.pdf.setTitle("Title")
        Page(memory.pdf, Letter.PORTRAIT).endStructElement()
        #expect(throws: (any Error).self) { try memory.pdf.complete() }
    }

    @Test func drawStringWithDxPlacesEachCharacterOnItsOwn() {
        // It writes no Tc: each character is a text of its own, dx after the last.
        let pdf = MemoryPDF().pdf
        let page = Page(pdf, Letter.PORTRAIT)
        page.drawString(TestSupport.helvetica(pdf), 12, "ABC", 100, 200, 30)
        let content = TestSupport.content(page)
        #expect(TestSupport.positionOf(content, "A") == [100, 592])
        #expect(TestSupport.positionOf(content, "B") == [130, 592])
        #expect(TestSupport.positionOf(content, "C") == [160, 592])
        #expect(!content.contains(" Tc\n"), "\(content)")
    }

    @Test func drawXMarkStrokesTwoCrossingLines() {
        let page = TestSupport.newPage()
        CheckBox.drawXMark(page, 10, 20, 5)
        #expect(TestSupport.content(page) == "0 0 1 RG\n1 w\n10 772 m\n15 767 l\n10 767 m\n15 772 l\nS\n")
    }

}
