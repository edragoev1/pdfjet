/*
 * Helvetica_Oblique.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;

namespace PDFjet.NET.CoreFonts {
/// <summary>
/// The metrics of Helvetica-Oblique, one of the 14 standard PDF fonts.
/// The values are in thousandths of the font size.
/// </summary>
internal static class Helvetica_Oblique {
    /// <summary>The PostScript name of the font</summary>
    public static readonly String name = "Helvetica-Oblique";
    /// <summary>The x coordinate of the lower left corner of the font bounding box</summary>
    public static readonly int bBoxLLx = -170;
    /// <summary>The y coordinate of the lower left corner of the font bounding box</summary>
    public static readonly int bBoxLLy = -225;
    /// <summary>The x coordinate of the upper right corner of the font bounding box</summary>
    public static readonly int bBoxURx = 1116;
    /// <summary>The y coordinate of the upper right corner of the font bounding box</summary>
    public static readonly int bBoxURy = 931;
    /// <summary>The position of the underline relative to the baseline</summary>
    public static readonly int underlinePosition = -100;
    /// <summary>The thickness of the underline</summary>
    public static readonly int underlineThickness = 50;
    /// <summary>The copyright notice of the font</summary>
    public static readonly string notice = "Copyright (c) 1985, 1987, 1989, 1990, 1997 Adobe Systems Incorporated. All Rights Reserved. Helvetica is a trademark of Linotype-Hell AG and/or its subsidiaries.";
}
}   // End of namespace PDFjet.NET
