/**
 * BarChartTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

@Suite struct BarChartTests {
    private func chart(_ pdf: PDF) -> BarChart {
        let font = TestSupport.helvetica(pdf)
        return BarChart(font, font).setLocation(50, 50).setSize(300, 200)
    }

    private func draw(_ chart: BarChart, _ page: Page) -> String {
        TestSupport.expectXY(350, 250, chart.drawOn(page))
        return TestSupport.content(page)
    }

    @Test func aChartWithoutCategoriesDrawsNothing() {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        _ = draw(chart(pdf), page)
        #expect(page.getContent().isEmpty)
    }

    @Test func theValueAxisStartsAtZeroWithWholeNumberLabels() {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        let chart = chart(pdf).setCategories("abc", "def", "ghi")
        chart.addSeries("", [20, 75, 31])
        let content = draw(chart, page)
        #expect(content.contains(TestSupport.hex("80")), "\(content)")
        #expect(!content.contains(TestSupport.hex("0.00")), "\(content)")
        #expect(!content.contains(TestSupport.hex("80.00")), "\(content)")
        #expect(content.contains(TestSupport.hex("ghi")), "\(content)")
    }

    @Test func theLegendListsTheNamedSeriesInTheirColors() {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        let chart = chart(pdf).setCategories("a")
        chart.addSeries("first", [1], Color.red)
        chart.addSeries("", [2], Color.blue)
        let content = draw(chart, page)
        #expect(content.contains(TestSupport.hex("first")), "\(content)")
        #expect(content.contains("1 0 0 rg"), "\(content)")
        #expect(content.contains("0 0 1 rg"), "\(content)")
    }

    @Test func valueLabelsAreWrittenWithTheFractionDigitsSet() {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        let chart = chart(pdf).setCategories("a", "b").setHorizontal(true)
        chart.addSeries("", [2.5, -1]).setValueLabels(true)
        chart.setFractionDigits(1)
        let content = draw(chart, page)
        #expect(content.contains(TestSupport.hex("2.5")), "\(content)")
        #expect(content.contains(TestSupport.hex("-1.0")), "\(content)")
    }

    @Test func aManualAxisRangeIsUsedAsGiven() {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        let chart = chart(pdf).setCategories("a")
        chart.addSeries("", [5]).setValueAxisRange(0, 12)     // In steps of 2
        let content = draw(chart, page)
        #expect(content.contains(TestSupport.hex("12")), "\(content)")
        #expect(content.contains("<" + TestSupport.hex("2") + ">"), "\(content)")
        #expect(!content.contains("<" + TestSupport.hex("3") + ">"), "\(content)")
        #expect(!content.contains("NaN"))
    }

    @Test func axisLabelsThatWouldMeetAreDrawnAtEverySecondLine() {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        // 8 steps of 10 across about 70 points: 9 points a step, where a label
        // of one decimal, 70.0, needs more
        let chart = chart(pdf).setCategories("a").setHorizontal(true).setSize(120, 200)
        chart.addSeries("", [72.6]).setValueAxisRange(0, 80).setFractionDigits(1)
        chart.drawOn(page)
        let content = TestSupport.content(page)
        #expect(content.contains(TestSupport.hex("80.0")), "\(content)")
        #expect(!content.contains(TestSupport.hex("70.0")), "\(content)")     // would meet 60.0 and 80.0
    }

    @Test func axisLabelStepIsTheFewestLinesALabelFits() {
        #expect(ChartScale.axisLabelStep(30, 20, 8) == 1)    // fits
        #expect(ChartScale.axisLabelStep(15, 20, 16) == 2)
        #expect(ChartScale.axisLabelStep(10, 25, 16) == 3)
        #expect(ChartScale.axisLabelStep(5, 100, 4) == 4)    // never more than the lines
    }

    @Test func stackedBarsUseTheSumsOfTheCategoriesForTheValueAxis() {
        let pdf = TestSupport.newPDF()
        var page = Page(pdf, Letter.PORTRAIT)
        let chart = chart(pdf).setCategories("a", "b")
        chart.addSeries("", [20, 75]).addSeries("", [30, 10])
        let grouped = draw(chart, page)
        #expect(!grouped.contains(TestSupport.hex("90")), "\(grouped)")

        page = Page(pdf, Letter.PORTRAIT)
        chart.setStacked(true).setValueLabels(true)
        let stacked = draw(chart, page)
        #expect(stacked.contains(TestSupport.hex("75")), "\(stacked)")
        // The total of each stack above it
        #expect(stacked.contains(TestSupport.hex("50")) && stacked.contains(TestSupport.hex("85")), "\(stacked)")
    }

    // The first series in blue, the grid lines light gray and solid, the text
    // gray or ink, and no black line or text.
    @Test func theDefaultLookIsQuiet() {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        let chart = self.chart(pdf).setCategories("a", "b").setTitle("t").setSubtitle("s")
        chart.addSeries("one", [20.0, 75.0]).addSeries("two", [30.0, 10.0])
        let content = draw(chart, page)
        #expect(content.contains("0.31 0.47 0.65 rg"))     // blue
        #expect(content.contains("0.95 0.56 0.17 rg"))     // orange
        #expect(content.contains("0.88 0.89 0.91 RG\n0.5 w\n"))     // Thin and solid
        #expect(!content.contains("0 0 0 RG") && !content.contains("0 0 0 rg"))
        #expect(TestSupport.fillColorBefore(content, "t") == "0.13 0.15 0.17 rg")
        #expect(TestSupport.fillColorBefore(content, "s") == "0.37 0.41 0.45 rg")
        // A label on a dark bar is white, on a light one ink: whichever
        // contrasts more. On sage, which a rule by brightness gave white, ink
        // contrasts more; on slate white. Where neither contrasts 4.5:1, as
        // on the old sage, ink 4.26:1, and on the red, the purple and the
        // brown of the palette, a near black does.
        #expect(BarChart.labelColorOn(0x1F3A5F) == Color.white)
        #expect(BarChart.labelColorOn(0x6F95C2) == 0x22262B)
        #expect(BarChart.labelColorOn(0x76987C) == 0x22262B)
        #expect(BarChart.labelColorOn(0x4F7A8C) == Color.white)
        #expect(BarChart.labelColorOn(0x4E79A7) == Color.white)     // blue
        #expect(BarChart.labelColorOn(0xF28E2C) == 0x22262B)        // orange
        for color: Int32 in [0x6B8F71, 0xE15759, 0xAF7AA1, 0x9C755F] {
            #expect(BarChart.labelColorOn(color) == 0x111111)
        }
    }

    @Test func barsHaveTheirOwnColorsAndLabelsInsideWithGroupedDigits() {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        let chart = chart(pdf).setCategories("a", "b").setHorizontal(true).setSubtitle("sub")
        chart.addSeries("rivers", [6650, 12], [Color.red, Color.blue])
        chart.setValueAxisRange(0, 8000).setValueLabels(true).setValueLabelsInside(true)
        chart.setGroupingUsed(true).setGridLineColor(Color.lightgray)
        let content = draw(chart, page)
        #expect(content.contains(TestSupport.hex("6,650")), "\(content)")
        #expect(content.contains(TestSupport.hex("8,000")), "\(content)")
        #expect(content.contains(TestSupport.hex("sub")), "\(content)")
        #expect(content.contains("1 0 0 rg"), "\(content)")    // the first bar
        #expect(content.contains("0 0 1 rg"), "\(content)")    // the second bar
        // inside the red bar, on which white contrasts 4:1
        #expect(TestSupport.fillColorBefore(content, "6,650") == "0.07 0.07 0.07 rg")
        #expect(TestSupport.fillColorBefore(content, "sub") == "0.37 0.41 0.45 rg")
        #expect(content.contains(TestSupport.hex("12")), "\(content)")     // too short: next to the bar
    }

    @Test func aChartIsAFigureDescribedByItsDataOrItsAlternateDescription() {
        let memory = MemoryPDF(Compliance.PDF_UA_1)
        memory.pdf.setTitle("Test")
        let page = Page(memory.pdf, Letter.PORTRAIT)
        let titled = chart(memory.pdf).setTitle("Sales").setCategories("a", "b")
        titled.addSeries("", [1, 2])
        let content = draw(titled, page)
        #expect(content.hasPrefix("/Figure <</MCID 0>>\nBDC\n"), "\(content)")
        #expect(content.hasSuffix("EMC\n"), "\(content)")
        let described = chart(memory.pdf).setTitle("Sales").setAltDescription("Sales rose from 1 to 2.")
                .setCategories("a", "b")
        described.addSeries("", [1, 2])
        _ = draw(described, page)
        #expect(page.structures[0].altDescription == "Sales: a 1, b 2.")
        #expect(page.structures[1].altDescription == "Sales rose from 1 to 2.")
    }

    // A category name wider than two fifths of a horizontal chart is
    // shortened with an ellipsis, and a chart too small for its plot draws
    // nothing: its axis ran backwards, the bars over the names (review of 26
    // October 2026).
    @Test func aLongNameIsShortenedAndAChartWithNoRoomDrawsNothing() {
        let pdf = TestSupport.newPDF()
        var page = Page(pdf, Letter.PORTRAIT)
        let name = "A very very long category name indeed, and longer"
        let chart = chart(pdf).setSize(200, 200).setHorizontal(true)
                .setCategories(name).addSeries("s", [5])
        TestSupport.expectXY(250, 250, chart.drawOn(page))
        let content = TestSupport.content(page)
        #expect(!content.contains(TestSupport.hex(name)), "\(content)")
        let font = TestSupport.helvetica(pdf)
        let shortened = ChartScale.shorten(font, font.getSize(), name, 0.4 * 200)
        // The ellipsis is 85 in WinAnsi, the encoding of a core font
        let start = String(String.UnicodeScalarView(shortened.unicodeScalars.dropLast()))
        #expect(shortened.hasSuffix("\u{2026}") && content.contains(TestSupport.hex(start) + "85>"), "\(content)")
        page = Page(pdf, Letter.PORTRAIT)
        self.chart(pdf).setSize(20, 20).setCategories("a").addSeries("s", [5]).drawOn(page)
        #expect(TestSupport.content(page) == "")
        // Too small for its plot: an error, since 4 November 2026
        #expect((pdf.error ?? "").contains("has no room for its plot"), "\(pdf.error ?? "")")
    }

    // A chart without a title has no room for one: its plot starts higher,
    // its bars taller. The legend wraps at the right edge, and a series with
    // a color per bar has the color of its first bar in it.
    @Test func theTopOfTheChartIsWhatItHas() {
        let pdf = TestSupport.newPDF()
        var page = Page(pdf, Letter.PORTRAIT)
        let titled = draw(chart(pdf).setTitle("t").setCategories("a").addSeries("", [1]), page)
        page = Page(pdf, Letter.PORTRAIT)
        let untitled = draw(chart(pdf).setCategories("a").addSeries("", [1]), page)
        #expect(barHeight(untitled) > barHeight(titled) + 10, "\(barHeight(untitled)) \(barHeight(titled))")
        page = Page(pdf, Letter.PORTRAIT)
        let wide = chart(pdf).setCategories("a").setLegend(true)
        for i in 0..<8 {
            wide.addSeries("Series number \(i)", [1])
        }
        var content = draw(wide, page)
        #expect(TestSupport.positionOf(content, "Series number 0")[1]
                != TestSupport.positionOf(content, "Series number 7")[1])
        page = Page(pdf, Letter.PORTRAIT)
        content = draw(chart(pdf).setCategories("a", "b").setLegend(true)
                .addSeries("own", [1, 2], [0x123456, 0x654321]), page)
        let swatch = content.range(of: "0.07 0.2 0.34 rg\n")
        let own = content.range(of: TestSupport.hex("own"))
        #expect(swatch != nil && own != nil && swatch!.lowerBound < own!.lowerBound, "\(content)")
    }

    // The height of the first bar the content fills in blue.
    private func barHeight(_ content: String) -> Float {
        guard let blue = content.range(of: "0.31 0.47 0.65 rg\n"),
              let re = content.range(of: " re\n", range: blue.upperBound..<content.endIndex) else {
            Issue.record("no blue bar in \(content)")
            return 0
        }
        let start = content[..<re.lowerBound].lastIndex(of: "\n").map { content.index(after: $0) }
                ?? content.startIndex
        let parts = content[start..<re.lowerBound].components(separatedBy: " ")
        return abs(Float(parts[3])!)
    }

    // Under vertical bars a category is written where it leaves the one
    // before it room, as the numbers of the axis are: twelve months in full
    // ran into each other.
    @Test func categoriesThatDoNotFitAreSkipped() {
        let pdf = TestSupport.newPDF()
        var page = Page(pdf, Letter.PORTRAIT)
        let months = ["January", "February", "March", "April", "May", "June", "July",
                "August", "September", "October", "November", "December"]
        var content = draw(chart(pdf).setCategories(months).addSeries("s", [Float](repeating: 1, count: 12)), page)
        #expect(content.contains(TestSupport.hex("January")), "\(content)")
        #expect(!content.contains(TestSupport.hex("February")), "\(content)")
        page = Page(pdf, Letter.PORTRAIT)
        content = draw(chart(pdf).setCategories(["a", "b"]).addSeries("s", [1, 2]), page)
        #expect(content.contains(TestSupport.hex("a")) && content.contains(TestSupport.hex("b")), "\(content)")
    }

    // A line series is drawn over the bars, in ink, with a dot at each value;
    // the axis reaches its values, the legend lists it and the description
    // has its values after the bars'.
    @Test func aLineSeriesIsDrawnOverTheBars() {
        let memory = MemoryPDF(Compliance.PDF_UA_1)
        memory.pdf.setTitle("Test")
        var page = Page(memory.pdf, Letter.PORTRAIT)
        let chart = chart(memory.pdf).setTitle("Sales").setCategories("a", "b").setLegend(true)
                .addSeries("Sold", [1, 2]).addLineSeries("Target", [9, Float.nan])
        var content = draw(chart, page)
        #expect(content.contains("0.13 0.15 0.17 RG\n") && content.contains("\n2 w\n"), "\(content)")   // In ink
        #expect(content.contains(TestSupport.hex("Target")), "\(content)")
        #expect(content.contains("<" + TestSupport.hex("8") + ">"), "\(content)")   // The axis reaches 9
        #expect(page.structures[0].altDescription == "Sales: Sold: a 1, b 2; Target, a line: a 9.")
        page = Page(memory.pdf, Letter.PORTRAIT)
        content = draw(self.chart(memory.pdf).setCategories("a").addSeries("", [1])
                .addLineSeries("", [2], 0x123456), page)
        #expect(content.contains("0.07 0.2 0.34 RG\n"), "\(content)")
    }

    // The review of 26 October 2026, the second: the title, a long category
    // under vertical bars and a legend name are shortened; a line series
    // longer than the categories adds no slots; the line is on a white line a
    // little wider; and a value past the rounding of the largest float is
    // drawn on the range of the values.
    // The fonts of a Swift chart are not optional, so the Java test of a chart
    // without them has no Swift form.
    @Test func theSecondReviewOfTheCharts() {
        let memory = MemoryPDF(Compliance.PDF_UA_1)
        memory.pdf.setTitle("Test")
        var page = Page(memory.pdf, Letter.PORTRAIT)
        let longName = "A category name far too long to be written under its bar"
        let title = "A title far too long for a chart of three hundred points, which ran past it"
        var content = draw(chart(memory.pdf).setTitle(title).setLegend(true).setCategories(longName, "b")
                .addSeries("Sold", [1, 2])
                .addLineSeries("Target", [2, 3, 4, 5, 6]), page)
        #expect(!(content.contains(TestSupport.hex(longName)) || content.contains(TestSupport.hex(title))),
                "\(content)")
        #expect(content.contains("1 1 1 RG\n3.5 w\n"), "\(content)")
        let description = page.structures[0].altDescription ?? ""
        #expect(description.hasSuffix("Target, a line: " + longName + " 2, b 3."), "\(description)")

        page = Page(memory.pdf, Letter.PORTRAIT)
        content = draw(chart(memory.pdf).setCategories("a", "b").setValueLabels(true)
                .addSeries("", [1e30, 3e38]), page)
        #expect(content.contains(TestSupport.hex("3e38")), "\(content)")
    }

    // The third review of 26 October 2026: a set range past the largest float
    // draws nothing, where its NaN coordinates failed the document; a line
    // series longer than the categories does not reach the axis past them; a
    // bar below 0 has room for its value between the plot and the
    // categories; the gaps are kept in their ranges; a stacked sum past the
    // largest float is not written; and a bar below a set range has no value.
    @Test func theThirdReviewOfTheCharts() {
        let pdf = TestSupport.newPDF()
        var page = Page(pdf, Letter.PORTRAIT)
        _ = draw(chart(pdf).setCategories("a").addSeries("", [1]).setValueAxisRange(-3e38, 3e38), page)
        #expect(TestSupport.content(page).isEmpty)

        page = Page(pdf, Letter.PORTRAIT)
        var content = draw(chart(pdf).setCategories("a", "b").addSeries("Sold", [1, 2])
                .addLineSeries("Target", [2, 3, 4, 5, 6]), page)
        #expect(!content.contains("<" + TestSupport.hex("6") + ">"), "\(content)")

        page = Page(pdf, Letter.PORTRAIT)
        content = draw(chart(pdf).setHorizontal(true).setValueLabels(true).setCategories("A")
                .addSeries("", [-1234567]), page)
        let label = TestSupport.positionOf(content, "-1,234,567")[0]
        let name = TestSupport.positionOf(content, "A")[0]
        let font = TestSupport.helvetica(pdf)
        #expect(name + font.stringWidth("A") <= label, "\(name) \(label)")

        page = Page(pdf, Letter.PORTRAIT)
        content = draw(chart(pdf).setCategories("a").setGroupGap(1.5).setBarGap(-2)
                .addSeries("", [1]).addSeries("", [2]), page)
        #expect(!content.contains(" -"), "\(content)")    // No negative width

        page = Page(pdf, Letter.PORTRAIT)
        content = draw(chart(pdf).setCategories("a").setStacked(true).setValueLabels(true)
                .addSeries("", [2e38]).addSeries("", [2e38]), page)
        #expect(!content.contains(TestSupport.hex("Infinity")), "\(content)")

        page = Page(pdf, Letter.PORTRAIT)
        content = draw(chart(pdf).setCategories("a", "b").setValueLabels(true).setValueAxisRange(10, 20)
                .addSeries("", [5, 15]), page)
        #expect(content.contains("<" + TestSupport.hex("15") + ">"), "\(content)")
        #expect(!content.contains("<" + TestSupport.hex("5") + ">"), "\(content)")
    }

    // The content of the chart, on a page of its own.
    private func noteContent(_ pdf: PDF, _ chart: BarChart) -> String {
        let page = Page(pdf, Letter.PORTRAIT)
        chart.drawOn(page)
        return TestSupport.content(page)
    }

    private func noteChart(_ pdf: PDF) -> BarChart {
        return chart(pdf).setCategories("a", "b", "c").addSeries("", [1, 2, 3])
    }

    // A value of a line series outside a range that is set cuts its line, and
    // the chart says so, in print and in its description, as SimpleLineChart
    // does. A value that is no number is not outside, nor is a bar, and a chart
    // with none outside adds nothing.
    @Test func itSaysHowManyValuesOfItsLinesAreOutsideTheRange() {
        let pdf = TestSupport.newPDF()
        let one = "1 value outside the range"
        let two = "2 values outside the range"
        let cases: [(BarChart, String)] = [
            (noteChart(pdf).addLineSeries("x", [1, 100, 3]), ""),
            (noteChart(pdf).addLineSeries("x", [0, 5, 10]).setValueAxisRange(0, 10), ""),
            (noteChart(pdf).addLineSeries("x", [1, Float.nan, Float.infinity]).setValueAxisRange(0, 10), ""),
            (noteChart(pdf).addLineSeries("x", [1, 2, 3, 50]).setValueAxisRange(0, 10), ""),
            (chart(pdf).setCategories("a").addSeries("", [50]).setValueAxisRange(0, 10), ""),
            (noteChart(pdf).addLineSeries("x", [1, 50, 3]).setValueAxisRange(0, 10), one),
            (noteChart(pdf).addLineSeries("x", [1, 2, -50]).setValueAxisRange(0, 10), one),
            (noteChart(pdf).addLineSeries("x", [1, 50, -50]).setValueAxisRange(0, 10), two),
            (noteChart(pdf).addLineSeries("x", [1, 50, 3]).addLineSeries("y", [50, 2, 3])
                    .setValueAxisRange(0, 10), two),
            (noteChart(pdf).setHorizontal(true).addLineSeries("x", [1, 50, 3]).setValueAxisRange(0, 10), one)
        ]
        for (chart, note) in cases {
            let content = noteContent(pdf, chart)
            let description = chart.getAltDescription(2)
            if note.isEmpty {
                #expect(!content.contains(TestSupport.hex(" outside")), "\(description)")
                #expect(!description.contains("outside"), "\(description)")
            } else {
                #expect(content.contains("<" + TestSupport.hex(note) + ">"), "\(note)")
                #expect(description.hasSuffix("; " + note + "."), "\(description)")
            }
        }
    }

    // The note is in the gray of the numbers, in the small size, on a row of
    // its own inside the chart, under the categories and the x title, the plot
    // and the title that much higher; its right end at the plot's.
    @Test func theNoteIsUnderThePlot() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let note = "1 value outside the range"
        let size = font.getSize()
        let small = 0.8 * size
        let body = font.getBodyHeight()
        for title in ["", "year"] {
            func drawn(_ middle: Float) -> String {
                return noteContent(pdf, chart(pdf).setXAxisTitle(title).setCategories("a", "b", "c")
                        .addSeries("", [1, 2, 3]).addLineSeries("", [1, middle, 3]).setValueAxisRange(0, 10))
            }
            let without = drawn(2)
            let with = drawn(50)
            let at = TestSupport.positionOf(with, note)
            let end = at[0] + font.stringWidth(small, note)
            #expect(abs(350 - body / 2 - end) <= 0.1, "the right end")
            #expect(at[0] >= 50 && end <= 350, "the note at \(at[0])")
            #expect(abs(792 - (250 - body / 2) - at[1]) <= 0.01, "the baseline")
            #expect(abs(TestSupport.positionOf(without, "0")[1] + 1.4 * small - TestSupport.positionOf(with, "0")[1])
                    <= 0.02, "the plot")
            var last = TestSupport.positionOf(with, "a")[1]
            if !title.isEmpty {
                last = TestSupport.positionOf(with, title)[1]
                #expect(abs(TestSupport.positionOf(without, title)[1] + 1.4 * small - last) <= 0.02, "the x title")
            }
            #expect(at[1] + font.getAscent(small) <= last - font.getDescent(size), "the note over the row above it")
            #expect(TestSupport.fillColorBefore(with, "0") == TestSupport.fillColorBefore(with, note))
        }
        // In a chart too narrow for it, shortened and inside
        let narrow = noteContent(pdf, chart(pdf).setSize(100, 200).setCategories("a")
                .addSeries("", [1]).addLineSeries("", [50]).setValueAxisRange(0, 10))
        #expect(TestSupport.positionOf(narrow, "1 value")[0] >= 50)
    }

    // A description that is set is followed by the note, for a screen reader
    // to have what the chart prints; with none outside it stays as it is.
    @Test func theNoteFollowsADescriptionThatIsSet() {
        let chart = chart(TestSupport.newPDF()).setCategories("a", "b")
                .addLineSeries("", [1, 2]).setAltDescription("A line")
        #expect(chart.getAltDescription(2) == "A line")
        chart.addLineSeries("", [1, 50]).setValueAxisRange(0, 10)
        #expect(chart.getAltDescription(2) == "A line. 1 value outside the range.")
    }

    // In a tagged document the note is text of the chart's figure, and its
    // description says it.
    @Test func theNoteIsInTheFigure() throws {
        let memory = MemoryPDF(Compliance.PDF_UA_1)
        memory.pdf.setTitle("Test")
        let font = try Font(memory.pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"))
        let page = Page(memory.pdf, Letter.PORTRAIT)
        BarChart(font, font).setSize(300, 200).setCategories("a", "b").setValueAxisRange(0, 10)
                .addLineSeries("", [1, 50]).drawOn(page)
        let content = TestSupport.content(page)
        #expect(content.components(separatedBy: "BDC\n").count == 2)
        let parts = content.components(separatedBy: "EMC\n")
        #expect(parts.count == 2 && !parts[1].contains("ET\n"))
        #expect(page.structures[0].altDescription?.hasSuffix("; 1 value outside the range.") == true)
    }

    // A chart barely tall enough keeps its plot, as drawn without the note,
    // and its description says the number: the note cost it the plot.
    @Test func theNoteNeverCostsThePlot() {
        let pdf = TestSupport.newPDF()
        func plotChart(_ height: Float, _ middle: Float) -> BarChart {
            return chart(pdf).setSize(300, height).setCategories("a", "b", "c").setValueAxisRange(0, 10)
                    .addLineSeries("", [1, middle, 3])
        }
        // The least height that draws, found from below
        var height: Float = 1
        while !noteContent(pdf, plotChart(height, 2)).contains(" Td\n") {
            height += 0.25
        }
        for h in [height, height + 1, height + 5] {
            let without = noteContent(pdf, plotChart(h, 2))
            let chart = plotChart(h, 50)
            let with = noteContent(pdf, chart)
            #expect(!with.contains(TestSupport.hex(" outside")), "the note left no room for the plot")
            #expect(with.contains("W\nn\n"), "the plot is not drawn")
            #expect(without.components(separatedBy: " Td\n").count == with.components(separatedBy: " Td\n").count,
                    "the plot is not drawn")
            #expect(chart.getAltDescription(2).hasSuffix("; 1 value outside the range."))
        }
        // With the room, the note
        #expect(noteContent(pdf, plotChart(height + 20, 50)).contains(TestSupport.hex(" outside")))
    }

    // The charts draw their text unturned and filled whatever text rotation and
    // rendering mode the program left on the page, and leave the page with them:
    // every label was turned with the page's rotation, drawn in its mode, and
    // BarChart then set the rotation to none.
    @Test func theChartsDrawTheirTextUnturnedAndKeepThePagesRotation() throws {
        for name in ["BarChart", "SimpleBarChart", "SimpleLineChart", "SimpleScatterChart", "DonutChart"] {
            let pdf = TestSupport.newPDF()
            let page = Page(pdf, Letter.PORTRAIT)
            let font = TestSupport.helvetica(pdf)
            page.setTextRotation(90)
            _ = try page.setTextRenderingMode(3)
            switch name {
            case "BarChart":
                _ = BarChart(font, font).setTitle("Title").setCategories("a", "b")
                        .addSeries("s", [1, 2]).setSize(300, 200).setLocation(50, 50).drawOn(page)
            case "SimpleBarChart":
                _ = SimpleBarChart(font, font).setTitle("Title").add("a", 1).add("b", 2)
                        .setLocation(50, 50).drawOn(page)
            case "SimpleLineChart":
                _ = SimpleLineChart(font, font).setTitle("Title").setCategories("a", "b")
                        .addLine("line", [1, 2]).setSize(300, 200).setLocation(50, 50).drawOn(page)
            case "SimpleScatterChart":
                _ = SimpleScatterChart(font, font).setTitle("Title").add(1, 1).add(2, 3)
                        .setSize(300, 200).setLocation(50, 50).drawOn(page)
            default:
                _ = DonutChart(font, font).setTitle("Title").add("a", 1).add("b", 2)
                        .setLocation(50, 50).drawOn(page)
            }
            let content = TestSupport.content(page)
            #expect(content.contains(" Tj\n") || content.contains(" TJ\n"), "\(name): no text drawn")
            #expect(!content.contains("0 -1 1 0 ") && !content.contains("3 Tr\n"),
                    "\(name): the text is turned or invisible")
            #expect(page.tmx == [0, -1, 1, 0] && page.renderingMode == 3,
                    "\(name): the page is left with the rotation \(page.tmx) and the mode \(page.renderingMode)")
        }
    }

    // A chart too small for its plot, of a size past the range of Int or not
    // finite, is an error as any other: Int() of the size in the message
    // stopped the program.
    @Test func aChartOfAHugeOrInfiniteSizeAndNoRoomIsAnError() {
        for w: Float in [1e20, .infinity] {
            let pdf = TestSupport.newPDF()
            let page = Page(pdf, Letter.PORTRAIT)
            let font = TestSupport.helvetica(pdf)
            _ = BarChart(font, font).setCategories("a", "b").addSeries("s", [1, 2])
                    .setSize(w, 30).setLocation(10, 10).drawOn(page)
            #expect((pdf.error ?? "").contains("has no room for its plot"), "\(pdf.error ?? "")")
        }
        #expect(ChartScale.noRoom("A BarChart", 1e20, 30.4).hasPrefix(
                "A BarChart of 100000002004087734272 by 30 points"))
        #expect(ChartScale.noRoom("A BarChart", .infinity, .nan).hasPrefix("A BarChart of +Inf by NaN points"))
    }
}
