/**
 * Courier_Oblique.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */

///
/// The metrics of Courier-Oblique, one of the 14 standard PDF fonts.
/// The values are in thousandths of the font size.
///
enum Courier_Oblique {
    /// The PostScript name of the font
    public static let name = "Courier-Oblique"
    /// The x coordinate of the lower left corner of the font bounding box
    public static let bBoxLLx: Int16 = -27
    /// The y coordinate of the lower left corner of the font bounding box
    public static let bBoxLLy: Int16 = -250
    /// The x coordinate of the upper right corner of the font bounding box
    public static let bBoxURx: Int16 = 849
    /// The y coordinate of the upper right corner of the font bounding box
    public static let bBoxURy: Int16 = 805
    /// The position of the underline relative to the baseline
    public static let underlinePosition: Int16 = -100
    /// The thickness of the underline
    public static let underlineThickness: Int16 = 50
    /// The copyright notice of the font
    public static let notice = "Copyright (c) 1989, 1990, 1991, 1992, 1993, 1997 Adobe Systems Incorporated. All Rights Reserved."
}
