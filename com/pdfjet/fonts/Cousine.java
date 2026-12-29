/*
 * Cousine.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet.fonts;

/**
 * The Cousine fonts, whose letters are as wide as those of Courier and Courier New.
 * Each constant is the path of a font file, embedded as a subset of the glyphs
 * a document draws; pass it to the Font constructor that takes a font path.
 * PDFjet carries these fonts in itself: the path is read from the folder
 * resources/fonts when there is no such file, else from the library.
 */
public class Cousine {
    private Cousine() {
    }

    /** Cousine BoldItalic */
    public static final String BoldItalic = "fonts/Cousine/Cousine-BoldItalic.otf";
    /** Cousine Bold */
    public static final String Bold       = "fonts/Cousine/Cousine-Bold.otf";
    /** Cousine Italic */
    public static final String Italic     = "fonts/Cousine/Cousine-Italic.otf";
    /** Cousine Regular */
    public static final String Regular    = "fonts/Cousine/Cousine-Regular.otf";
}
