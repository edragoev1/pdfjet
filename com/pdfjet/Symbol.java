/*
 * Symbol.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

/**
 * The metrics of Symbol, one of the 14 standard PDF fonts.
 * The values are in thousandths of the font size.
 * Its text is drawn in a font as wide, see CoreFontFiles, so it has no widths here.
 */
final class Symbol {
    private Symbol() {
    }

    /** The PostScript name of the font */
    public static final String name = "Symbol";
    /** The x coordinate of the lower left corner of the font bounding box */
    public static final int bBoxLLx = -180;
    /** The y coordinate of the lower left corner of the font bounding box */
    public static final int bBoxLLy = -293;
    /** The x coordinate of the upper right corner of the font bounding box */
    public static final int bBoxURx = 1090;
    /** The y coordinate of the upper right corner of the font bounding box */
    public static final int bBoxURy = 1010;
    /** The position of the underline relative to the baseline */
    public static final int underlinePosition = -100;
    /** The thickness of the underline */
    public static final int underlineThickness = 50;
    /** The copyright notice of the font */
    public static final String notice = "Copyright (c) 1985, 1987, 1989, 1990, 1997 Adobe Systems Incorporated. All rights reserved.";
}
