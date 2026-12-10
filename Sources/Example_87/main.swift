/**
 * main.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import PDFjet

/**
 * Example_87.swift
 * This example draws an SVG image whose shapes are filled with gradients:
 * linear and radial ones, a radial one lit from off its center, and one that
 * is reflected over and over. PDFjet draws each gradient as a gradient of the
 * PDF, a shading, so it stays smooth at any zoom and in print.
 */
public class Example_87 {
    public init() throws {
        let pdf = PDF(OutputStream(toFileAtPath: "Example_87.pdf", append: false)!)
        pdf.setCompliance(Compliance.PDF_A_3A_UA_1)
        pdf.setTitle("SVG Images with Gradients")

        let f1 = try Font(pdf, IBMPlexSans.Regular)
        let f2 = try Font(pdf, IBMPlexSans.SemiBold)

        let page = Page(pdf, Letter.PORTRAIT)

        let text = TextLine(f2, "SVG Images with Gradients")
        text.setStructureType(StructElem.H1)
        text.setFontSize(22.0)
        text.setLocation(50.0, 80.0)
        text.drawOn(page)

        let textBlock = TextBlock(f1,
                "The image below is an SVG file of four shapes filled with gradients: a linear "
                + "one from top to bottom, a radial one lit from above and to the left of its "
                + "center, a linear one reflected back and forth across the shape, and one in the "
                + "units of the image itself, its top lit by a white sheen that fades out. PDFjet "
                + "draws each as a gradient of the PDF, so it stays smooth at any zoom and in "
                + "print, and the text on the button stays text.")
        textBlock.setFontSize(11.0)
        textBlock.setLineSpacing(1.5)
        textBlock.setLocation(50.0, 95.0)
        textBlock.setWidth(512.0)
        let xy = textBlock.drawOn(page)

        guard let image = try SVGImage(fileAtPath: "resources/images/svg-test/gradients.svg") else {
            fatalError("Cannot open resources/images/svg-test/gradients.svg")
        }
        image.setFont(f2)
        image.setAltDescription("Four shapes filled with gradients: a rounded rectangle from deep blue "
                + "through purple to orange, a light blue sphere lit from the upper left, a rectangle "
                + "of diagonal yellow and brown stripes, and a dark green button with a fading "
                + "white sheen on top that reads Download.")
        image.setLocation(50.0, xy[1] + 20.0)
        image.drawOn(page)

        try pdf.complete()
    }
}   // End of Example_87.swift

let time0 = Int64(Date().timeIntervalSince1970 * 1000)
_ = try Example_87()
let time1 = Int64(Date().timeIntervalSince1970 * 1000)
print("Example_87 => \(String(format: "%4lld", time1 - time0)) ms")
