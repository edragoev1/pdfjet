/*
 * Arimo.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet.fonts;

/**
 * The Arimo fonts, whose letters are as wide as those of Helvetica and Arial.
 * Each constant is the path of a font file, embedded as a subset of the glyphs
 * a document draws; pass it to the Font constructor that takes a font path.
 * PDFjet carries these fonts in itself: the path is read from the folder
 * resources/fonts when there is no such file, else from the library.
 */
public class Arimo {
    private Arimo() {
    }

    /** Arimo BoldItalic */
    public static final String BoldItalic = "fonts/Arimo/Arimo-BoldItalic.otf";
    /** Arimo Bold */
    public static final String Bold       = "fonts/Arimo/Arimo-Bold.otf";
    /** Arimo Italic */
    public static final String Italic     = "fonts/Arimo/Arimo-Italic.otf";
    /** Arimo Regular */
    public static final String Regular    = "fonts/Arimo/Arimo-Regular.otf";
}
