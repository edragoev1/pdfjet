/*
 * PDFjetSymbols.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */

namespace PDFjet.NET {
    /// <summary>
    /// The PDFjetSymbols fonts, which have the characters of the standard fonts
    /// Symbol and ZapfDingbats, as wide, in the glyphs of Noto fonts.
    /// Each constant is the path of a font file, embedded as a
    /// subset of the glyphs a document draws; pass it to the Font constructor
    /// that takes a font path. PDFjet carries these fonts in itself: the path
    /// is read from the library when there is no such file.
    /// </summary>
    public static class PDFjetSymbols {
        /// <summary>PDFjetSymbols Dingbats: check marks, stars, arrows and numbers in circles</summary>
        public const string Dingbats = "fonts/PDFjetSymbols/PDFjetSymbols-Dingbats.otf";
        /// <summary>PDFjetSymbols Regular: the signs of mathematics and the Greek letters</summary>
        public const string Regular  = "fonts/PDFjetSymbols/PDFjetSymbols-Regular.otf";
    }
}
