/**
 * main.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import PDFjet

/**
 * Example_17.swift
 * A whole novel, "The Idiot" by Fyodor Dostoyevsky, set on landscape Letter
 * pages of two columns that a TextFrame flows into: a title page, each part
 * on a new page and each chapter at the top of a column, with the words in
 * italics and a number on every page. The fonts are made from two variable
 * fonts, Source Serif 4 Roman and Italic, at weight 350, a little lighter
 * than Regular, and at the optical size of the 16 points they are set at,
 * with the font's ligatures and kerning. The time it prints is the time
 * PDFjet takes to set the 241,527 words of resources/data/the-idiot.txt.
 */
public class Example_17 {
    public init() throws {
        let pdf = PDF(OutputStream(toFileAtPath: "Example_17.pdf", append: false)!)
        pdf.setCompliance(Compliance.PDF_A_3A_UA_1)
        pdf.setTitle("The Idiot")
        pdf.setAuthor("Fyodor Dostoyevsky")

        // A PDF holds static fonts only: each VariableFont makes the instances
        // asked for, static fonts, from one file of CFF2 outlines.
        let roman = try Example_17.variableFont("examples/fonts/SourceSerif4/SourceSerif4Variable-Roman.otf")
        let italics = try Example_17.variableFont("examples/fonts/SourceSerif4/SourceSerif4Variable-Italic.otf")
        let regular = try Example_17.newFont(pdf, roman, 350.0, 16.0)
        let italic = try Example_17.newFont(pdf, italics, 350.0, 16.0)
        let semiBold = try Example_17.newFont(pdf, roman, 600.0, 24.0)
        regular.setSize(16.0)
        italic.setSize(16.0)

        var pages = [Page]()

        // The title page.
        let title = [
            Example_17.centered(TextLine(semiBold, "The Idiot").setFontSize(48.0), StructElem.H1),
            Example_17.centered(TextLine(regular, "Fyodor Dostoyevsky").setFontSize(24.0), StructElem.P),
            Example_17.centered(TextLine(italic, "Translated by Eva Martin"), StructElem.P),
        ]
        TextFrame(title).setLocation(54.0, 200.0).setWidth(684.0).setParagraphGap(24.0)
                .drawOn(pdf, &pages, Letter.LANDSCAPE)
        let titlePages = pages.count

        // The novel: parts begin with "PART I" and chapters with their number,
        // "I.", and the paragraphs are separated by an empty line.
        var blocks = [String]()
        var lines = [Substring]()
        for line in try Content.ofTextFile("resources/data/the-idiot.txt").split(separator: "\n",
                omittingEmptySubsequences: false) {
            if line.trimmingCharacters(in: .whitespaces).isEmpty {
                if !lines.isEmpty {
                    blocks.append(lines.joined(separator: " "))
                    lines.removeAll()
                }
            } else {
                lines.append(line)
            }
        }
        if !lines.isEmpty {
            blocks.append(lines.joined(separator: " "))
        }
        let columns = Columns(pdf)
        var chapter: [Paragraph]? = nil
        var part = false
        for block in blocks {
            let text = block.split(whereSeparator: { $0.isWhitespace }).joined(separator: " ")
            if Example_17.isPart(text) {
                columns.draw(&pages, chapter, part)
                chapter = [Example_17.centered(TextLine(semiBold, text).setFontSize(24.0), StructElem.H1)]
                part = true
            } else if Example_17.isChapter(text) {
                if let current = chapter, current.count > 1 {
                    columns.draw(&pages, current, part)
                    chapter = []
                    part = false
                }
                chapter!.append(Example_17.centered(TextLine(semiBold, text).setFontSize(20.0), StructElem.H2))
            } else if !text.isEmpty {
                chapter!.append(Example_17.paragraph(text, regular, italic))
            }
        }
        columns.draw(&pages, chapter, part)

        // A number at the foot of every page but the title page.
        for i in titlePages..<pages.count {
            let number = TextLine(regular, String(i - titlePages + 1))
            number.setFontSize(12.0)
            _ = pages[i].addFooter(number, 30.0)
        }
        pdf.addPages(pages)
        try pdf.complete()
    }

    private static let romanDigits = Set("IVXL")

    // "PART I" to "PART IV".
    private static func isPart(_ text: String) -> Bool {
        guard text.hasPrefix("PART ") else { return false }
        let number = text.dropFirst(5)
        return !number.isEmpty && number.allSatisfy { romanDigits.contains($0) }
    }

    // A chapter number, "I." to "L.".
    private static func isChapter(_ text: String) -> Bool {
        guard text.hasSuffix(".") else { return false }
        let number = text.dropLast()
        return !number.isEmpty && number.allSatisfy { romanDigits.contains($0) }
    }

    private static func variableFont(_ path: String) throws -> VariableFont {
        return try VariableFont(Array(try Data(contentsOf: URL(fileURLWithPath: path))))
    }

    // The instance of the variable font at the weight and the optical size,
    // with its ligatures, fi, fl, ffi and the others, and kerning, pairs such
    // as "Te", "Yo" and "r." drawn closer, as the designer spaced them.
    private static func newFont(_ pdf: PDF, _ vf: VariableFont, _ weight: Float, _ opticalSize: Float) throws
            -> Font {
        let font = try vf.newFont(pdf, axes: ["wght": weight, "opsz": opticalSize])
        font.setLigatures(true)
        font.setKernPairs(true)
        return font
    }

    // The two columns of the pages of the novel, which a chapter is drawn into
    // from the top of the next column, and a part from the top of a new page.
    private final class Columns {
        private let pdf: PDF
        private var page: Page? = nil
        private var column = 0

        init(_ pdf: PDF) {
            self.pdf = pdf
        }

        func draw(_ pages: inout [Page], _ chapter: [Paragraph]?, _ newPage: Bool) {
            guard let chapter = chapter else {
                return
            }
            if newPage {
                page = nil
            }
            let frame = TextFrame(chapter).setWidth(324.0).setHeight(506.0).setParagraphGap(8.0)
            while frame.hasMoreText() {
                column += 1
                if page == nil || column == 2 {
                    page = Page(pdf, Letter.LANDSCAPE, false)
                    pages.append(page!)
                    column = 0
                }
                frame.setLocation(54.0 + 360.0 * Float(column), 54.0)
                frame.drawOn(page!)
            }
        }
    }

    private static func centered(_ textLine: TextLine, _ structureType: StructElem) -> Paragraph {
        return Paragraph(textLine).setTextAlignment(Alignment.CENTER).setStructureType(structureType)
    }

    // A left-aligned paragraph of the text, in which _underscores_ mark the
    // words in italics. A word in italics is set in italics whole, with the
    // punctuation around it, since a paragraph puts a space between its text
    // lines.
    private static func paragraph(_ text: String, _ regular: Font, _ italic: Font) -> Paragraph {
        let paragraph = Paragraph().setTextAlignment(Alignment.LEFT)
        var run = ""
        var runItalic = false
        var inItalic = false
        for word in text.split(separator: " ") {
            let wordItalic = inItalic || word.contains("_")
            for ch in word where ch == "_" {
                inItalic = !inItalic
            }
            if !run.isEmpty && wordItalic != runItalic {
                paragraph.add(TextLine(runItalic ? italic : regular, run))
                run = ""
            }
            if !run.isEmpty {
                run += " "
            }
            run += word.replacingOccurrences(of: "_", with: "")
            runItalic = wordItalic
        }
        if !run.isEmpty {
            paragraph.add(TextLine(runItalic ? italic : regular, run))
        }
        return paragraph
    }
}   // End of Example_17.swift

let time0 = Int64(Date().timeIntervalSince1970 * 1000)
_ = try Example_17()
let time1 = Int64(Date().timeIntervalSince1970 * 1000)
print("Example_17 => \(String(format: "%4lld", time1 - time0)) ms")
