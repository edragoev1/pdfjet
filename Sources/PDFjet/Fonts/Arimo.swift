/**
 * Arimo.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

///
/// The Arimo fonts, whose letters are as wide as those of Helvetica and Arial.
/// Each constant is the path of a font file, embedded as a subset of
/// the glyphs a document draws; pass it to the Font constructor that takes a
/// font path. PDFjet carries these fonts in itself: the path is read from the
/// library when there is no such file.
///
public struct Arimo {
    /// Arimo Bold
    public static let Bold       = "fonts/Arimo/Arimo-Bold.otf"
    /// Arimo BoldItalic
    public static let BoldItalic = "fonts/Arimo/Arimo-BoldItalic.otf"
    /// Arimo Italic
    public static let Italic     = "fonts/Arimo/Arimo-Italic.otf"
    /// Arimo Regular
    public static let Regular    = "fonts/Arimo/Arimo-Regular.otf"
}
