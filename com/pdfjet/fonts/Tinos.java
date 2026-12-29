/*
 * Tinos.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet.fonts;

/**
 * The Tinos fonts, whose letters are as wide as those of Times Roman and Times New Roman.
 * Each constant is the path of a font file, embedded as a subset of the glyphs
 * a document draws; pass it to the Font constructor that takes a font path.
 * PDFjet carries these fonts in itself: the path is read from the folder
 * resources/fonts when there is no such file, else from the library.
 */
public class Tinos {
    private Tinos() {
    }

    /** Tinos BoldItalic */
    public static final String BoldItalic = "fonts/Tinos/Tinos-BoldItalic.otf";
    /** Tinos Bold */
    public static final String Bold       = "fonts/Tinos/Tinos-Bold.otf";
    /** Tinos Italic */
    public static final String Italic     = "fonts/Tinos/Tinos-Italic.otf";
    /** Tinos Regular */
    public static final String Regular    = "fonts/Tinos/Tinos-Regular.otf";
}
