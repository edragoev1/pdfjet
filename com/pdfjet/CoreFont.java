/*
 * CoreFont.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

/**
 * The 14 standard PDF fonts: their names, and the measures up and down of the
 * fonts they are drawn in.
 */
public class CoreFont {
    /** Courier. */
    public static final int COURIER = 1;
    /** Courier Bold. */
    public static final int COURIER_BOLD = 2;
    /** Courier Oblique. */
    public static final int COURIER_OBLIQUE = 3;
    /** Courier Bold Oblique. */
    public static final int COURIER_BOLD_OBLIQUE = 4;
    /** Helvetica. */
    public static final int HELVETICA = 5;
    /** Helvetica Bold. */
    public static final int HELVETICA_BOLD = 6;
    /** Helvetica Oblique. */
    public static final int HELVETICA_OBLIQUE = 7;
    /** Helvetica Bold Oblique. */
    public static final int HELVETICA_BOLD_OBLIQUE = 8;
    /** Times Roman. */
    public static final int TIMES_ROMAN = 9;
    /** Times Bold. */
    public static final int TIMES_BOLD = 10;
    /** Times Italic. */
    public static final int TIMES_ITALIC = 11;
    /** Times Bold Italic. */
    public static final int TIMES_BOLD_ITALIC = 12;
    /** Symbol. */
    public static final int SYMBOL = 13;
    /** Zapf Dingbats. */
    public static final int ZAPF_DINGBATS = 14;

    // The measures of each font, in thousandths of the font size: the bounding
    // box, left, bottom, right and top, and the underline, position and thickness.
    // The numbers of the fonts, from 1, are their places in the two tables.
    private static final String[] NAMES = {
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
    private static final int[][] MEASURES = {
        {-23, -250, 715, 805, -100, 50},     // Courier
        {-113, -250, 749, 801, -100, 50},    // Courier-Bold
        {-27, -250, 849, 805, -100, 50},     // Courier-Oblique
        {-57, -250, 869, 801, -100, 50},     // Courier-BoldOblique
        {-166, -225, 1000, 931, -100, 50},   // Helvetica
        {-170, -228, 1003, 962, -100, 50},   // Helvetica-Bold
        {-170, -225, 1116, 931, -100, 50},   // Helvetica-Oblique
        {-174, -228, 1114, 962, -100, 50},   // Helvetica-BoldOblique
        {-168, -218, 1000, 898, -100, 50},   // Times-Roman
        {-168, -218, 1000, 935, -100, 50},   // Times-Bold
        {-169, -217, 1010, 883, -100, 50},   // Times-Italic
        {-200, -218, 996, 921, -100, 50},    // Times-BoldItalic
        {-180, -293, 1090, 1010, -100, 50},  // Symbol
        {-1, -143, 981, 820, -100, 50},      // ZapfDingbats
    };

    /** The PostScript name of the font. */
    protected String name;
    /** The x coordinate of the lower left corner of the font bounding box. */
    protected int bBoxLLx;
    /** The y coordinate of the lower left corner of the font bounding box. */
    protected int bBoxLLy;
    /** The x coordinate of the upper right corner of the font bounding box. */
    protected int bBoxURx;
    /** The y coordinate of the upper right corner of the font bounding box. */
    protected int bBoxURy;
    /** The position of the underline relative to the baseline. */
    protected int underlinePosition;
    /** The thickness of the underline. */
    protected int underlineThickness;

    /**
     * Loads the metrics of the specified standard font.
     *
     * @param coreFont one of the font constants in this class, for example CoreFont.HELVETICA.
     */
    public CoreFont(int coreFont) {
        if (coreFont < 1 || coreFont > NAMES.length) {
            throw new IllegalArgumentException(
                    "Invalid core font number: " + coreFont + ". Use a constant of the CoreFont class.");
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
