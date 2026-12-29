/**
 * Times_Italic.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */

///
/// The metrics of Times-Italic, one of the 14 standard PDF fonts.
/// The values are in thousandths of the font size.
///
enum Times_Italic {
    /// The PostScript name of the font
    public static let name = "Times-Italic"
    /// The x coordinate of the lower left corner of the font bounding box
    public static let bBoxLLx: Int16 = -169
    /// The y coordinate of the lower left corner of the font bounding box
    public static let bBoxLLy: Int16 = -217
    /// The x coordinate of the upper right corner of the font bounding box
    public static let bBoxURx: Int16 = 1010
    /// The y coordinate of the upper right corner of the font bounding box
    public static let bBoxURy: Int16 = 883
    /// The position of the underline relative to the baseline
    public static let underlinePosition: Int16 = -100
    /// The thickness of the underline
    public static let underlineThickness: Int16 = 50
    /// The copyright notice of the font
    public static let notice = "Copyright (c) 1985, 1987, 1989, 1990, 1993, 1997 Adobe Systems Incorporated. All Rights Reserved. Times is a trademark of Linotype-Hell AG and/or its subsidiaries."
}
