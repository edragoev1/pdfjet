/**
 * Cousine.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

///
/// The Cousine fonts, whose letters are as wide as those of Courier and Courier New.
/// Each constant is the path of a font file, embedded as a subset of
/// the glyphs a document draws; pass it to the Font constructor that takes a
/// font path. PDFjet carries these fonts in itself: the path is read from the
/// library when there is no such file.
///
public struct Cousine {
    /// Cousine Bold
    public static let Bold       = "fonts/Cousine/Cousine-Bold.otf"
    /// Cousine BoldItalic
    public static let BoldItalic = "fonts/Cousine/Cousine-BoldItalic.otf"
    /// Cousine Italic
    public static let Italic     = "fonts/Cousine/Cousine-Italic.otf"
    /// Cousine Regular
    public static let Regular    = "fonts/Cousine/Cousine-Regular.otf"
}
