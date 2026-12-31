/*
 * CoreFont.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Globalization;

namespace PDFjet.NET {
/// <summary>The 14 standard PDF fonts: their names, and the measures up and down of the
/// fonts they are drawn in.</summary>
public class CoreFont {
    /// <summary>Courier.</summary>
    public static readonly int COURIER = 1;
    /// <summary>Courier Bold.</summary>
    public static readonly int COURIER_BOLD = 2;
    /// <summary>Courier Oblique.</summary>
    public static readonly int COURIER_OBLIQUE = 3;
    /// <summary>Courier Bold Oblique.</summary>
    public static readonly int COURIER_BOLD_OBLIQUE = 4;
    /// <summary>Helvetica.</summary>
    public static readonly int HELVETICA = 5;
    /// <summary>Helvetica Bold.</summary>
    public static readonly int HELVETICA_BOLD = 6;
    /// <summary>Helvetica Oblique.</summary>
    public static readonly int HELVETICA_OBLIQUE = 7;
    /// <summary>Helvetica Bold Oblique.</summary>
    public static readonly int HELVETICA_BOLD_OBLIQUE = 8;
    /// <summary>Times Roman.</summary>
    public static readonly int TIMES_ROMAN = 9;
    /// <summary>Times Bold.</summary>
    public static readonly int TIMES_BOLD = 10;
    /// <summary>Times Italic.</summary>
    public static readonly int TIMES_ITALIC = 11;
    /// <summary>Times Bold Italic.</summary>
    public static readonly int TIMES_BOLD_ITALIC = 12;
    /// <summary>Symbol.</summary>
    public static readonly int SYMBOL = 13;
    /// <summary>Zapf Dingbats.</summary>
    public static readonly int ZAPF_DINGBATS = 14;

    // The measures of each font, in thousandths of the font size: the bounding
    // box, left, bottom, right and top, and the underline, position and thickness.
    // The numbers of the fonts, from 1, are their places in the two tables.
    private static readonly string[] NAMES = {
        "Courier",
        "Courier-Bold",
        "Courier-Oblique",
        "Courier-BoldOblique",
        "Helvetica",
        "Helvetica-Bold",
        "Helvetica-Oblique",
        "Helvetica-BoldOblique",
        "Times-Roman",
        "Times-Bold",
        "Times-Italic",
        "Times-BoldItalic",
        "Symbol",
        "ZapfDingbats",
    };
    private static readonly int[][] MEASURES = {
        new int[] {-23, -250, 715, 805, -100, 50},     // Courier
        new int[] {-113, -250, 749, 801, -100, 50},    // Courier-Bold
        new int[] {-27, -250, 849, 805, -100, 50},     // Courier-Oblique
        new int[] {-57, -250, 869, 801, -100, 50},     // Courier-BoldOblique
        new int[] {-166, -225, 1000, 931, -100, 50},   // Helvetica
        new int[] {-170, -228, 1003, 962, -100, 50},   // Helvetica-Bold
        new int[] {-170, -225, 1116, 931, -100, 50},   // Helvetica-Oblique
        new int[] {-174, -228, 1114, 962, -100, 50},   // Helvetica-BoldOblique
        new int[] {-168, -218, 1000, 898, -100, 50},   // Times-Roman
        new int[] {-168, -218, 1000, 935, -100, 50},   // Times-Bold
        new int[] {-169, -217, 1010, 883, -100, 50},   // Times-Italic
        new int[] {-200, -218, 996, 921, -100, 50},    // Times-BoldItalic
        new int[] {-180, -293, 1090, 1010, -100, 50},  // Symbol
        new int[] {-1, -143, 981, 820, -100, 50},      // ZapfDingbats
    };

    internal string name;
    internal int bBoxLLx;
    internal int bBoxLLy;
    internal int bBoxURx;
    internal int bBoxURy;
    internal int underlinePosition;
    internal int underlineThickness;

    /// <summary>Loads the metrics of the specified standard font, for example CoreFont.HELVETICA.</summary>
    public CoreFont(int coreFont) {
        if (coreFont < 1 || coreFont > NAMES.Length) {
            throw new ArgumentException(
                    "Invalid core font number: " + coreFont.ToString(CultureInfo.InvariantCulture)
                    + ". Use a constant of the CoreFont class.");
        }
        int[] measures = MEASURES[coreFont - 1];
        this.name = NAMES[coreFont - 1];
        this.bBoxLLx = measures[0];
        this.bBoxLLy = measures[1];
        this.bBoxURx = measures[2];
        this.bBoxURy = measures[3];
        this.underlinePosition = measures[4];
        this.underlineThickness = measures[5];
    }
}
}   // End of namespace PDFjet.NET
