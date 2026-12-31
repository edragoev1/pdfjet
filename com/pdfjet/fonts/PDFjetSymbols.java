/*
 * PDFjetSymbols.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet.fonts;

/**
 * The PDFjetSymbols fonts, which have the characters of the standard fonts Symbol
 * and ZapfDingbats, as wide, in the glyphs of Noto fonts.
 * Each constant is the path of a font file, embedded as a subset of the glyphs
 * a document draws; pass it to the Font constructor that takes a font path.
 * PDFjet carries these fonts in itself: the path is read from the folder
 * resources/fonts when there is no such file, else from the library.
 */
public class PDFjetSymbols {
    private PDFjetSymbols() {
    }

    /** PDFjetSymbols Dingbats: check marks, stars, arrows and numbers in circles */
    public static final String Dingbats = "fonts/PDFjetSymbols/PDFjetSymbols-Dingbats.otf";
    /** PDFjetSymbols Regular: the signs of mathematics and the Greek letters */
    public static final String Regular  = "fonts/PDFjetSymbols/PDFjetSymbols-Regular.otf";
}
