/*
 * Arimo.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */

namespace PDFjet.NET {
    /// <summary>
    /// The Arimo fonts, whose letters are as wide as those of Helvetica and Arial.
    /// Each constant is the path of a font file, embedded as a
    /// subset of the glyphs a document draws; pass it to the Font constructor
    /// that takes a font path. PDFjet carries these fonts in itself: the path
    /// is read from the library when there is no such file.
    /// </summary>
    public static class Arimo {
        /// <summary>Arimo Bold</summary>
        public const string Bold       = "fonts/Arimo/Arimo-Bold.otf";
        /// <summary>Arimo BoldItalic</summary>
        public const string BoldItalic = "fonts/Arimo/Arimo-BoldItalic.otf";
        /// <summary>Arimo Italic</summary>
        public const string Italic     = "fonts/Arimo/Arimo-Italic.otf";
        /// <summary>Arimo Regular</summary>
        public const string Regular    = "fonts/Arimo/Arimo-Regular.otf";
    }
}
