/*
 * Times_Italic.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

/**
 * The metrics of Times-Italic, one of the 14 standard PDF fonts.
 * The values are in thousandths of the font size.
 * Its text is drawn in a font as wide, see CoreFontFiles, so it has no widths here.
 */
final class Times_Italic {
    private Times_Italic() {
    }

    /** The PostScript name of the font */
    public static final String name = "Times-Italic";
    /** The x coordinate of the lower left corner of the font bounding box */
    public static final int bBoxLLx = -169;
    /** The y coordinate of the lower left corner of the font bounding box */
    public static final int bBoxLLy = -217;
    /** The x coordinate of the upper right corner of the font bounding box */
    public static final int bBoxURx = 1010;
    /** The y coordinate of the upper right corner of the font bounding box */
    public static final int bBoxURy = 883;
    /** The position of the underline relative to the baseline */
    public static final int underlinePosition = -100;
    /** The thickness of the underline */
    public static final int underlineThickness = 50;
    /** The copyright notice of the font */
    public static final String notice = "Copyright (c) 1985, 1987, 1989, 1990, 1993, 1997 Adobe Systems Incorporated. All Rights Reserved. Times is a trademark of Linotype-Hell AG and/or its subsidiaries.";
}
