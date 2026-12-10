/**
 * main.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import PDFjet

/**
 * Example_86.swift
 * This example draws one line at 25 weights and three widths of one variable
 * font, IBM Plex Sans as a single .ttf with a weight axis from 100 to 700
 * and a width axis from 75 to 100, in examples/fonts. A PDF holds static
 * fonts only: a VariableFont reads the variable font once and makes each
 * weight the page asks for, a static font, the first time, and keeps it for
 * the next document. Each weight is a font of its own in the PDF, embedded
 * as a subset of the glyphs it draws.
 */
public class Example_86 {
    // The named weights of IBM Plex Sans, by their values
    private static let named: [Int: String] = [
        100: "Thin", 200: "ExtraLight", 300: "Light", 400: "Regular",
        500: "Medium", 600: "SemiBold", 700: "Bold",
    ]

    public init() throws {
        let pdf = PDF(OutputStream(toFileAtPath: "Example_86.pdf", append: false)!)
        pdf.setCompliance(Compliance.PDF_A_3A_UA_1)
        pdf.setTitle("One Variable Font, Any Weight")

        let f1 = try Font(pdf, IBMPlexSans.Regular)
        let f2 = try Font(pdf, IBMPlexSans.SemiBold)

        let file = try Data(contentsOf: URL(fileURLWithPath: "examples/fonts/IBMPlexSans/IBMPlexSans-Variable.ttf"))
        let plex = try VariableFont(Array(file))

        let page = Page(pdf, Letter.PORTRAIT)

        var text = TextLine(f2, "One Variable Font, Any Weight")
        text.setStructureType(StructElem.H1)
        text.setFontSize(22.0)
        text.setLocation(50.0, 80.0)
        text.drawOn(page)

        let textBlock = TextBlock(f1,
                "IBM Plex Sans as one variable font: a single .ttf file of 537 KB, with a weight "
                + "axis from 100 to 700 and a width axis from 75 to 100. A PDF holds static fonts "
                + "only, so a VariableFont makes each weight the page asks for, the first time, and "
                + "keeps it for the next document. Below, the same line at 25 weights, in steps of "
                + "25, and at three widths: the named weights of the font and every weight between "
                + "them. Each is a font of its own in this PDF, embedded as a subset.")
        textBlock.setFontSize(11.0)
        textBlock.setLineSpacing(1.5)
        textBlock.setLocation(50.0, 95.0)
        textBlock.setWidth(512.0)
        let xy = textBlock.drawOn(page)

        let sample = "Hamburg, Αθήνα, София: the quick brown fox"
        var y: Float = xy[1] + 30.0
        for weight in stride(from: 100, through: 700, by: 25) {
            let name = Example_86.named[weight]
            text = TextLine(f1, name == nil ? String(weight) : "\(weight) \(name!)")
            text.setFontSize(9.0)
            text.setTextColor(name == nil ? Color.dimgray : Color.black)
            text.setLocation(50.0, y)
            text.drawOn(page)

            text = TextLine(try plex.newFont(pdf, axes: ["wght": Float(weight)]), sample)
            text.setFontSize(14.0)
            text.setLocation(160.0, y)
            text.drawOn(page)
            y += 18.0
        }

        y += 14.0
        text = TextLine(f2, "Widths, at the weight 400")
        text.setStructureType(StructElem.H2)
        text.setFontSize(14.0)
        text.setLocation(50.0, y)
        text.drawOn(page)
        y += 24.0

        let widths: [Float] = [75.0, 87.5, 100.0]
        let names = ["75 Condensed", "87.5 SemiCondensed", "100 Normal"]
        for i in 0..<widths.count {
            text = TextLine(f1, names[i])
            text.setFontSize(9.0)
            text.setLocation(50.0, y)
            text.drawOn(page)

            text = TextLine(try plex.newFont(pdf, axes: ["wght": 400.0, "wdth": widths[i]]), sample)
            text.setFontSize(14.0)
            text.setLocation(160.0, y)
            text.drawOn(page)
            y += 18.0
        }

        try pdf.complete()
    }
}   // End of Example_86.swift

let time0 = Int64(Date().timeIntervalSince1970 * 1000)
_ = try Example_86()
let time1 = Int64(Date().timeIntervalSince1970 * 1000)
print("Example_86 => \(String(format: "%4lld", time1 - time0)) ms")
