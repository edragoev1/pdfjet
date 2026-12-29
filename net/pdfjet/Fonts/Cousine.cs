/*
 * Cousine.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */

namespace PDFjet.NET {
    /// <summary>
    /// The Cousine fonts, whose letters are as wide as those of Courier and Courier New.
    /// Each constant is the path of a font file, embedded as a
    /// subset of the glyphs a document draws; pass it to the Font constructor
    /// that takes a font path. PDFjet carries these fonts in itself: the path
    /// is read from the library when there is no such file.
    /// </summary>
    public static class Cousine {
        /// <summary>Cousine Bold</summary>
        public const string Bold       = "fonts/Cousine/Cousine-Bold.otf";
        /// <summary>Cousine BoldItalic</summary>
        public const string BoldItalic = "fonts/Cousine/Cousine-BoldItalic.otf";
        /// <summary>Cousine Italic</summary>
        public const string Italic     = "fonts/Cousine/Cousine-Italic.otf";
        /// <summary>Cousine Regular</summary>
        public const string Regular    = "fonts/Cousine/Cousine-Regular.otf";
    }
}
