/**
 * CoreFontFiles.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// The fonts the 14 standard fonts are drawn in. PDF 2.0 deprecates the
/// standard fonts that are named and not embedded, and PDF/A and PDF/UA refuse
/// them. Arimo, Tinos and Cousine have the widths of the three for the letters,
/// the digits and nearly all signs of Western European text, so that the lines
/// of a program that names a standard font break where they did. The
/// two fonts of PDFjetSymbols are made of the glyphs of Noto fonts, by
/// util/make-symbol-fonts.py, and have the characters of Symbol and
/// ZapfDingbats with their widths.
enum CoreFontFiles {
    /// The files of the fonts PDFjet carries, Family/File, that the standard
    /// fonts are drawn in, by the names of the standard fonts.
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
        "Symbol": "PDFjetSymbols/PDFjetSymbols-Regular.otf",
        "ZapfDingbats": "PDFjetSymbols/PDFjetSymbols-Dingbats.otf",
    ]

    /// The characters of the codes 32 to 255 of Symbol and ZapfDingbats (ISO
    /// 32000-1, D.5 and D.6), a space for a code that has none, by the names of
    /// the two. Symbol has the straight phi, U+03D5, at "f" and the curly one at
    /// "j", and the signs of copyright, registration and trademark twice, with
    /// serifs and without, which are one glyph here.
    static let codes: [String: [Unicode.Scalar]] = [
        "Symbol": scalars([
            " !∀#∃%&∋()∗+,−./0123456789:;<=>?",
            "≅ΑΒΧΔΕΦΓΗΙϑΚΛΜΝΟΠΘΡΣΤΥςΩΞΨΖ[∴]⊥_",
            "‾αβχδεϕγηιφκλμνοπθρστυϖωξψζ{|}∼ ",
            "                                ",
            "€ϒ′≤⁄∞ƒ♣♦♥♠↔←↑→↓°±″≥×∝∂•÷≠≡≈…⏐⎯↵",
            "ℵℑℜ℘⊗⊕∅∩∪⊃⊇⊄⊂⊆∈∉∠∇®©™∏√⋅¬∧∨⇔⇐⇑⇒⇓",
            "◊⟨®©™∑⎛⎜⎝⎡⎢⎣⎧⎨⎩⎪ ⟩∫⌠⎮⌡⎞⎟⎠⎤⎥⎦⎫⎬⎭ ",
        ]),
        "ZapfDingbats": scalars([
            " ✁✂✃✄☎✆✇✈✉☛☞✌✍✎✏✐✑✒✓✔✕✖✗✘✙✚✛✜✝✞✟",
            "✠✡✢✣✤✥✦✧★✩✪✫✬✭✮✯✰✱✲✳✴✵✶✷✸✹✺✻✼✽✾✿",
            "❀❁❂❃❄❅❆❇❈❉❊❋●❍■❏❐❑❒▲▼◆❖◗❘❙❚❛❜❝❞ ",
            "❨❩❪❫❬❭❮❯❰❱❲❳❴❵                  ",
            " ❡❢❣❤❥❦❧♣♦♥♠①②③④⑤⑥⑦⑧⑨⑩❶❷❸❹❺❻❼❽❾❿",
            "➀➁➂➃➄➅➆➇➈➉➊➋➌➍➎➏➐➑➒➓➔→↔↕➘➙➚➛➜➝➞➟",
            "➠➡➢➣➤➥➦➧➨➩➪➫➬➭➮➯ ➱➲➳➴➵➶➷➸➹➺➻➼➽➾ ",
        ]),
    ]

    private static func scalars(_ rows: [String]) -> [Unicode.Scalar] {
        return rows.flatMap { Array($0.unicodeScalars) }
    }

    /// Reads the font the standard font is drawn in.
    static func data(_ coreFont: CoreFont, _ file: String) throws -> [UInt8] {
        guard let url = BundledFonts.url(file), let data = try? Data(contentsOf: url) else {
            throw PDFjetError(message: coreFont.name! + " is drawn in the font " + file
                    + ", which is not in resources/fonts nor in the bundle of PDFjetFonts")
        }
        return [UInt8](data)
    }
}
