/**
 * Helvetica_Oblique.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */

///
/// The metrics of Helvetica-Oblique, one of the 14 standard PDF fonts.
/// The values are in thousandths of the font size.
///
enum Helvetica_Oblique {
    /// The PostScript name of the font
    public static let name = "Helvetica-Oblique"
    /// The x coordinate of the lower left corner of the font bounding box
    public static let bBoxLLx: Int16 = -170
    /// The y coordinate of the lower left corner of the font bounding box
    public static let bBoxLLy: Int16 = -225
    /// The x coordinate of the upper right corner of the font bounding box
    public static let bBoxURx: Int16 = 1116
    /// The y coordinate of the upper right corner of the font bounding box
    public static let bBoxURy: Int16 = 931
    /// The position of the underline relative to the baseline
    public static let underlinePosition: Int16 = -100
    /// The thickness of the underline
    public static let underlineThickness: Int16 = 50
    /// The copyright notice of the font
    public static let notice = "Copyright (c) 1985, 1987, 1989, 1990, 1997 Adobe Systems Incorporated. All Rights Reserved. Helvetica is a trademark of Linotype-Hell AG and/or its subsidiaries."
}
