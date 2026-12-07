/**
 * main.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import PDFjet

/**
 * Example_31.swift
 */
public class Example_31 {
    public init() throws {
        let pdf = PDF(OutputStream(toFileAtPath: "Example_31.pdf", append: false)!)
        pdf.setCompliance(Compliance.PDF_A_3A_UA_1)
        pdf.setTitle("Containers and Stamps")

        let page = Page(pdf, Letter.PORTRAIT)

        let f1 = try Font(pdf, IBMPlexSans.Regular)
        f1.setSize(14.0)

        let f2 = try Font(pdf, IBMPlexSans.Bold)
        f2.setSize(14.0)

        // The heading, above the drawings, which are 40 points lower for it
        TextLine(f2, "Containers and Stamps")
                .setStructureType(StructElem.H1)
                .setFontSize(18.0)
                .setLocation(50.0, 30.0)
                .drawOn(page)

        // Base container
        let container = Container(400.0, 400.0)
        container.setLocation(100.0, 140.0)

        // Add a rectangle to container
        let rect = Rect(0.0, 0.0, 400.0, 400.0)
        rect.setFillColor(Color.gray)
        container.add(rect)

        let stamp = Stamp(pdf).setSize(400.0, 400.0).addFont(f1).addFont(f2)

        // Draw path ...
        stamp.setFillColor(Color.lightblue)
            .setStrokeColor(Color.red)
            .setStrokeWidth(4.0)
            .moveTo(0.0, 0.0)
            .lineTo(400.0, 0.0)
            .lineTo(400.0, 400.0)
            .lineTo(0.0, 400.0)
            .closeFillAndStrokePath()

        // Draw Rectangle
        stamp.setStrokeColor(Color.blue)
            .setStrokeWidth(1.0)
            .drawRect(10.0, 10.0, 380.0, 380.0)

        // Fill Rectangle
        stamp.setFillColor(Color.darkgreen).fillRect(10.0, 10.0, 20.0, 20.0)

        // Draw some text
        let parameters = TextParameters()
            .setFont(f1)
            .setFontSize(14.0)
            .setLocation(40.0, 25.0)   // Clear of the square, which the text would run over
            .setText("Hello, World!")
        stamp.drawText(parameters)

        // Change some parameters and draw the text again
        parameters.setFont(f2).setLocation(40.0, 50.0)
        stamp.setFillColor(Color.darkgreen).drawText(parameters)

        try stamp.complete()    // The stamp is complete!

        stamp.setLocation(50.0, 90.0).drawOn(page)

        // Rotate the stamp counter clockwise and draw it again
        stamp.setRotation(-15).drawOn(page)

        // Rotate the stamp clockwise and draw it again
        stamp.setRotation(15).drawOn(page)

        // Draw the stamp again at a quarter of its size
        stamp.setRotation(0).scaleBy(0.25).setLocation(360.0, 520.0).drawOn(page)

        // Add a text line to container
        let title = TextLine(f1, "Container")
        title.setLocation(150.0, 20.0)
        container.add(title)

        // Nested container #1
        let nested1 = Container(200.0, 200.0)
        nested1.setLocation(0.0, 0.0)
        nested1.setRotation(-30)
        nested1.scaleBy(0.8)

        let innerRect = Rect(0.0, 0.0, 200.0, 200.0)
        innerRect.setFillColor(Color.blue)
        nested1.add(innerRect)

        let innerText = TextLine(f1, "Nested 1")
        innerText.setLocation(50.0, 100.0)
        innerText.setTextColor(Color.white)   // On the blue of the rectangle
        nested1.add(innerText)

        container.add(nested1)

        // Nested container #2
        let nested2 = Container(100.0, 100.0)
        nested2.setLocation(250.0, 250.0)
        nested2.setRotation(-45)

        let smallRect = Rect(0.0, 0.0, 100.0, 100.0)
        smallRect.setFillColor(Color.red)
        nested2.add(smallRect)

        let smallText = TextLine(f1, "Nested 2")
        smallText.setLocation(10.0, 50.0)
        nested2.add(smallText)

        container.add(nested2)

        container.setRotation(45)
        // Draw the entire hierarchy on the page
        _ = container.drawOn(page)

        let container5 = Container(200.0, 20.0)
        let rect5 = Rect(0.0, 0.0, 200.0, 20.0)
        container5.add(rect5)

        let rect6 = Rect(0.0, 0.0, 10.0, 10.0)
        rect6.setFillColor(Color.blue)
        container5.add(rect6)

        let rect7 = Rect(190.0, 10.0, 10.0, 10.0)
        rect7.setBorderColor(Color.red)
        rect7.setBorderWidth(2.0)
        container5.add(rect7)

        container5.setLocation(50.0, 640.0)
        _ = container5.drawOn(page)

        container5.setRotation(90)
        _ = container5.drawOn(page)

        try pdf.complete()
    }
}   // End of Example_31.swift

let time0 = Int64(Date().timeIntervalSince1970 * 1000)
_ = try Example_31()
let time1 = Int64(Date().timeIntervalSince1970 * 1000)
print("Example_31 => \(String(format: "%4lld", time1 - time0)) ms")
