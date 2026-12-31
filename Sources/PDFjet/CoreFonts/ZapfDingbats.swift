/**
 * ZapfDingbats.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */

///
/// The metrics of ZapfDingbats, one of the 14 standard PDF fonts.
/// The values are in thousandths of the font size.
///
enum ZapfDingbats {
    /// The PostScript name of the font
    public static let name = "ZapfDingbats"
    /// The x coordinate of the lower left corner of the font bounding box
    public static let bBoxLLx: Int16 = -1
    /// The y coordinate of the lower left corner of the font bounding box
    public static let bBoxLLy: Int16 = -143
    /// The x coordinate of the upper right corner of the font bounding box
    public static let bBoxURx: Int16 = 981
    /// The y coordinate of the upper right corner of the font bounding box
    public static let bBoxURy: Int16 = 820
    /// The position of the underline relative to the baseline
    public static let underlinePosition: Int16 = -100
    /// The thickness of the underline
    public static let underlineThickness: Int16 = 50
    /// The copyright notice of the font
    public static let notice = "Copyright (c) 1985, 1987, 1988, 1989, 1997 Adobe Systems Incorporated. All Rights Reserved. ITC Zapf Dingbats is a registered trademark of International Typeface Corporation."
}
