/**
 * CoreFontFiles.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// The fonts Helvetica, Times and Courier are drawn in. PDF 2.0 deprecates the
/// standard fonts that are named and not embedded, and PDF/A and PDF/UA refuse
/// them. Arimo, Tinos and Cousine have the widths of the three for the letters,
/// the digits and nearly all signs of Western European text, so that the lines
/// of a program that names a standard font break where they did.
enum CoreFontFiles {
    /// The files of the fonts PDFjet carries, Family/File, that the standard
    /// fonts are drawn in, by the names of the standard fonts. Symbol and
    /// ZapfDingbats have none.
    static let files = [
        "Helvetica": "Arimo/Arimo-Regular.otf",
        "Helvetica-Bold": "Arimo/Arimo-Bold.otf",
        "Helvetica-Oblique": "Arimo/Arimo-Italic.otf",
        "Helvetica-BoldOblique": "Arimo/Arimo-BoldItalic.otf",
        "Times-Roman": "Tinos/Tinos-Regular.otf",
        "Times-Bold": "Tinos/Tinos-Bold.otf",
        "Times-Italic": "Tinos/Tinos-Italic.otf",
        "Times-BoldItalic": "Tinos/Tinos-BoldItalic.otf",
        "Courier": "Cousine/Cousine-Regular.otf",
        "Courier-Bold": "Cousine/Cousine-Bold.otf",
        "Courier-Oblique": "Cousine/Cousine-Italic.otf",
        "Courier-BoldOblique": "Cousine/Cousine-BoldItalic.otf",
    ]

    /// Reads the font the standard font is drawn in.
    static func data(_ coreFont: CoreFont, _ file: String) throws -> [UInt8] {
        guard let url = BundledFonts.url(file), let data = try? Data(contentsOf: url) else {
            throw PDFjetError(message: coreFont.name! + " is drawn in the font " + file
                    + ", which is not in resources/fonts nor in the bundle of PDFjetFonts")
        }
        return [UInt8](data)
    }
}
