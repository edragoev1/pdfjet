/*
 * Courier_Oblique.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;

namespace PDFjet.NET.CoreFonts {
/// <summary>
/// The metrics of Courier-Oblique, one of the 14 standard PDF fonts.
/// The values are in thousandths of the font size.
/// </summary>
internal static class Courier_Oblique {
    /// <summary>The PostScript name of the font</summary>
    public static readonly String name = "Courier-Oblique";
    /// <summary>The x coordinate of the lower left corner of the font bounding box</summary>
    public static readonly int bBoxLLx = -27;
    /// <summary>The y coordinate of the lower left corner of the font bounding box</summary>
    public static readonly int bBoxLLy = -250;
    /// <summary>The x coordinate of the upper right corner of the font bounding box</summary>
    public static readonly int bBoxURx = 849;
    /// <summary>The y coordinate of the upper right corner of the font bounding box</summary>
    public static readonly int bBoxURy = 805;
    /// <summary>The position of the underline relative to the baseline</summary>
    public static readonly int underlinePosition = -100;
    /// <summary>The thickness of the underline</summary>
    public static readonly int underlineThickness = 50;
    /// <summary>The copyright notice of the font</summary>
    public static readonly string notice = "Copyright (c) 1989, 1990, 1991, 1992, 1993, 1997 Adobe Systems Incorporated. All Rights Reserved.";
}
}   // End of namespace PDFjet.NET
