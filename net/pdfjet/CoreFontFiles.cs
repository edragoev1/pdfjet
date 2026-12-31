/*
 * CoreFontFiles.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.IO;

namespace PDFjet.NET {
/// <summary>
/// The fonts the 14 standard fonts are drawn in. PDF 2.0 deprecates the
/// standard fonts that are named and not embedded, and PDF/A and PDF/UA refuse
/// them. Arimo, Tinos and Cousine have the widths of the three for the letters,
/// the digits and nearly all signs of Western European text, so that the lines
/// of a program that names a standard font break where they did. The
/// two fonts of PDFjetSymbols are made of the glyphs of Noto fonts, by
/// util/make-symbol-fonts.py, and have the characters of Symbol and
/// ZapfDingbats with their widths. Every
/// PDFjet.dll carries them, the small one of the releases on GitHub too.
/// </summary>
internal static class CoreFontFiles {
    // The files of the fonts PDFjet carries, Family/File, that the standard
    // fonts are drawn in, by the names of the standard fonts.
    private static readonly Dictionary<String, String> FILES = new Dictionary<String, String> {
        {"Helvetica", "Arimo/Arimo-Regular.otf"},
        {"Helvetica-Bold", "Arimo/Arimo-Bold.otf"},
        {"Helvetica-Oblique", "Arimo/Arimo-Italic.otf"},
        {"Helvetica-BoldOblique", "Arimo/Arimo-BoldItalic.otf"},
        {"Times-Roman", "Tinos/Tinos-Regular.otf"},
        {"Times-Bold", "Tinos/Tinos-Bold.otf"},
        {"Times-Italic", "Tinos/Tinos-Italic.otf"},
        {"Times-BoldItalic", "Tinos/Tinos-BoldItalic.otf"},
        {"Courier", "Cousine/Cousine-Regular.otf"},
        {"Courier-Bold", "Cousine/Cousine-Bold.otf"},
        {"Courier-Oblique", "Cousine/Cousine-Italic.otf"},
        {"Courier-BoldOblique", "Cousine/Cousine-BoldItalic.otf"},
        {"Symbol", "PDFjetSymbols/PDFjetSymbols-Regular.otf"},
        {"ZapfDingbats", "PDFjetSymbols/PDFjetSymbols-Dingbats.otf"},
    };

    // The characters of the codes 32 to 255 of Symbol and ZapfDingbats (ISO
    // 32000-1, D.5 and D.6), a space for a code that has none. Symbol has the
    // straight phi, U+03D5, at "f" and the curly one at "j", and the signs of
    // copyright, registration and trademark twice, with serifs and without,
    // which are one glyph here.
    internal const String SYMBOL_CODES = ""
            + " !∀#∃%&∋()∗+,−./0123456789:;<=>?"
            + "≅ΑΒΧΔΕΦΓΗΙϑΚΛΜΝΟΠΘΡΣΤΥςΩΞΨΖ[∴]⊥_"
            + "‾αβχδεϕγηιφκλμνοπθρστυϖωξψζ{|}∼ "
            + "                                "
            + "€ϒ′≤⁄∞ƒ♣♦♥♠↔←↑→↓°±″≥×∝∂•÷≠≡≈…⏐⎯↵"
            + "ℵℑℜ℘⊗⊕∅∩∪⊃⊇⊄⊂⊆∈∉∠∇®©™∏√⋅¬∧∨⇔⇐⇑⇒⇓"
            + "◊⟨®©™∑⎛⎜⎝⎡⎢⎣⎧⎨⎩⎪ ⟩∫⌠⎮⌡⎞⎟⎠⎤⎥⎦⎫⎬⎭ ";

    internal const String DINGBAT_CODES = ""
            + " ✁✂✃✄☎✆✇✈✉☛☞✌✍✎✏✐✑✒✓✔✕✖✗✘✙✚✛✜✝✞✟"
            + "✠✡✢✣✤✥✦✧★✩✪✫✬✭✮✯✰✱✲✳✴✵✶✷✸✹✺✻✼✽✾✿"
            + "❀❁❂❃❄❅❆❇❈❉❊❋●❍■❏❐❑❒▲▼◆❖◗❘❙❚❛❜❝❞ "
            + "❨❩❪❫❬❭❮❯❰❱❲❳❴❵                  "
            + " ❡❢❣❤❥❦❧♣♦♥♠①②③④⑤⑥⑦⑧⑨⑩❶❷❸❹❺❻❼❽❾❿"
            + "➀➁➂➃➄➅➆➇➈➉➊➋➌➍➎➏➐➑➒➓➔→↔↕➘➙➚➛➜➝➞➟"
            + "➠➡➢➣➤➥➦➧➨➩➪➫➬➭➮➯ ➱➲➳➴➵➶➷➸➹➺➻➼➽➾ ";

    // Returns the characters of the codes of the standard font, or null for a
    // font whose text is written in characters.
    internal static String CodesOf(String coreName) {
        if (coreName == "Symbol") {
            return SYMBOL_CODES;
        }
        return (coreName == "ZapfDingbats") ? DINGBAT_CODES : null;
    }

    // Returns the file of the font that the standard font is drawn in.
    internal static String FileOf(String coreName) {
        return FILES[coreName];
    }

    // Opens the font that the standard font is drawn in.
    internal static Stream Open(String coreName) {
        String file = FileOf(coreName);
        Stream stream = BundledFonts.Open(file);
        if (stream == null) {
            throw new FileNotFoundException(coreName + " is drawn in the font " + file
                    + ", which is not in resources/fonts nor in PDFjet.dll: use a font file of your own.", file);
        }
        return stream;
    }
}   // End of CoreFontFiles.cs
}   // End of namespace PDFjet.NET
