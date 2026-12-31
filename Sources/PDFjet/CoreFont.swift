/**
 * CoreFont.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// The 14 standard PDF fonts: their names, and the measures up and down of the
/// fonts they are drawn in.
public class CoreFont {
    /// Courier.
    public static let COURIER = 1
    /// Courier Bold.
    public static let COURIER_BOLD = 2
    /// Courier Oblique.
    public static let COURIER_OBLIQUE = 3
    /// Courier Bold Oblique.
    public static let COURIER_BOLD_OBLIQUE = 4
    /// Helvetica.
    public static let HELVETICA = 5
    /// Helvetica Bold.
    public static let HELVETICA_BOLD = 6
    /// Helvetica Oblique.
    public static let HELVETICA_OBLIQUE = 7
    /// Helvetica Bold Oblique.
    public static let HELVETICA_BOLD_OBLIQUE = 8
    /// Times Roman.
    public static let TIMES_ROMAN = 9
    /// Times Bold.
    public static let TIMES_BOLD = 10
    /// Times Italic.
    public static let TIMES_ITALIC = 11
    /// Times Bold Italic.
    public static let TIMES_BOLD_ITALIC = 12
    /// Symbol.
    public static let SYMBOL = 13
    /// Zapf Dingbats.
    public static let ZAPF_DINGBATS = 14

    // The measures of each font, in thousandths of the font size: the bounding
    // box, left, bottom, right and top, and the underline, position and thickness.
    // The numbers of the fonts, from 1, are their places in the table.
    private static let fonts: [(name: String, measures: [Int16])] = [
        ("Courier", [-23, -250, 715, 805, -100, 50]),
        ("Courier-Bold", [-113, -250, 749, 801, -100, 50]),
        ("Courier-Oblique", [-27, -250, 849, 805, -100, 50]),
        ("Courier-BoldOblique", [-57, -250, 869, 801, -100, 50]),
        ("Helvetica", [-166, -225, 1000, 931, -100, 50]),
        ("Helvetica-Bold", [-170, -228, 1003, 962, -100, 50]),
        ("Helvetica-Oblique", [-170, -225, 1116, 931, -100, 50]),
        ("Helvetica-BoldOblique", [-174, -228, 1114, 962, -100, 50]),
        ("Times-Roman", [-168, -218, 1000, 898, -100, 50]),
        ("Times-Bold", [-168, -218, 1000, 935, -100, 50]),
        ("Times-Italic", [-169, -217, 1010, 883, -100, 50]),
        ("Times-BoldItalic", [-200, -218, 996, 921, -100, 50]),
        ("Symbol", [-180, -293, 1090, 1010, -100, 50]),
        ("ZapfDingbats", [-1, -143, 981, 820, -100, 50]),
    ]

    var name: String?
    var bBoxLLx: Int16?
    var bBoxLLy: Int16?
    var bBoxURx: Int16?
    var bBoxURy: Int16?
    var underlinePosition: Int16?
    var underlineThickness: Int16?

    /// Loads the metrics of the specified standard font, for example CoreFont.HELVETICA.
    /// - Throws: PDFjetError when the number is not one of the fourteen core fonts.
    public init(_ coreFont: Int) throws {
        guard coreFont >= 1 && coreFont <= CoreFont.fonts.count else {
            throw PDFjetError(message:
                    "Invalid core font number: \(coreFont). Use a constant of the CoreFont class.")
        }
        let font = CoreFont.fonts[coreFont - 1]
        self.name = font.name
        self.bBoxLLx = font.measures[0]
        self.bBoxLLy = font.measures[1]
        self.bBoxURx = font.measures[2]
        self.bBoxURy = font.measures[3]
        self.underlinePosition = font.measures[4]
        self.underlineThickness = font.measures[5]
    }
}
