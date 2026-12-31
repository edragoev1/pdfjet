/*
 * ZapfDingbats.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

/**
 * The metrics of ZapfDingbats, one of the 14 standard PDF fonts.
 * The values are in thousandths of the font size.
 * Its text is drawn in a font as wide, see CoreFontFiles, so it has no widths here.
 */
final class ZapfDingbats {
    private ZapfDingbats() {
    }

    /** The PostScript name of the font */
    public static final String name = "ZapfDingbats";
    /** The x coordinate of the lower left corner of the font bounding box */
    public static final int bBoxLLx = -1;
    /** The y coordinate of the lower left corner of the font bounding box */
    public static final int bBoxLLy = -143;
    /** The x coordinate of the upper right corner of the font bounding box */
    public static final int bBoxURx = 981;
    /** The y coordinate of the upper right corner of the font bounding box */
    public static final int bBoxURy = 820;
    /** The position of the underline relative to the baseline */
    public static final int underlinePosition = -100;
    /** The thickness of the underline */
    public static final int underlineThickness = 50;
    /** The copyright notice of the font */
    public static final String notice = "Copyright (c) 1985, 1987, 1988, 1989, 1997 Adobe Systems Incorporated. All Rights Reserved. ITC Zapf Dingbats is a registered trademark of International Typeface Corporation.";
}
