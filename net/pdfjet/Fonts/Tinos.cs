/*
 * Tinos.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */

namespace PDFjet.NET {
    /// <summary>
    /// The Tinos fonts, whose letters are as wide as those of Times Roman and Times New Roman.
    /// Each constant is the path of a font file, embedded as a
    /// subset of the glyphs a document draws; pass it to the Font constructor
    /// that takes a font path. PDFjet carries these fonts in itself: the path
    /// is read from the library when there is no such file.
    /// </summary>
    public static class Tinos {
        /// <summary>Tinos Bold</summary>
        public const string Bold       = "fonts/Tinos/Tinos-Bold.otf";
        /// <summary>Tinos BoldItalic</summary>
        public const string BoldItalic = "fonts/Tinos/Tinos-BoldItalic.otf";
        /// <summary>Tinos Italic</summary>
        public const string Italic     = "fonts/Tinos/Tinos-Italic.otf";
        /// <summary>Tinos Regular</summary>
        public const string Regular    = "fonts/Tinos/Tinos-Regular.otf";
    }
}
