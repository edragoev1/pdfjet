/**
 * Tinos.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

///
/// The Tinos fonts, whose letters are as wide as those of Times Roman and Times New Roman.
/// Each constant is the path of a font file, embedded as a subset of
/// the glyphs a document draws; pass it to the Font constructor that takes a
/// font path. PDFjet carries these fonts in itself: the path is read from the
/// library when there is no such file.
///
public struct Tinos {
    /// Tinos Bold
    public static let Bold       = "fonts/Tinos/Tinos-Bold.otf"
    /// Tinos BoldItalic
    public static let BoldItalic = "fonts/Tinos/Tinos-BoldItalic.otf"
    /// Tinos Italic
    public static let Italic     = "fonts/Tinos/Tinos-Italic.otf"
    /// Tinos Regular
    public static let Regular    = "fonts/Tinos/Tinos-Regular.otf"
}
