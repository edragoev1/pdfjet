/*
 * CoreFontFiles.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.io.BufferedInputStream;
import java.io.InputStream;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * The fonts the 14 standard fonts are drawn in. PDF 2.0 deprecates the
 * standard fonts that are named and not embedded, and PDF/A and PDF/UA refuse
 * them. Arimo, Tinos and Cousine have the widths of the three for the letters,
 * the digits and nearly all signs of Western European text, so that the lines
 * of a program that names a standard font break where they did. The two fonts of
 * PDFjetSymbols are made of the glyphs of Noto fonts, by
 * util/make-symbol-fonts.py, and have the characters of Symbol and ZapfDingbats
 * with their widths.
 */
final class CoreFontFiles {
    private CoreFontFiles() {
    }

    // The files of the fonts PDFjet carries, Family/File, that the standard
    // fonts are drawn in, by the names of the standard fonts.
    private static final Map<String, String> FILES = files();

    private static Map<String, String> files() {
        Map<String, String> files = new HashMap<String, String>();
        files.put("Helvetica", "Arimo/Arimo-Regular.otf");
        files.put("Helvetica-Bold", "Arimo/Arimo-Bold.otf");
        files.put("Helvetica-Oblique", "Arimo/Arimo-Italic.otf");
        files.put("Helvetica-BoldOblique", "Arimo/Arimo-BoldItalic.otf");
        files.put("Times-Roman", "Tinos/Tinos-Regular.otf");
        files.put("Times-Bold", "Tinos/Tinos-Bold.otf");
        files.put("Times-Italic", "Tinos/Tinos-Italic.otf");
        files.put("Times-BoldItalic", "Tinos/Tinos-BoldItalic.otf");
        files.put("Courier", "Cousine/Cousine-Regular.otf");
        files.put("Courier-Bold", "Cousine/Cousine-Bold.otf");
        files.put("Courier-Oblique", "Cousine/Cousine-Italic.otf");
        files.put("Courier-BoldOblique", "Cousine/Cousine-BoldItalic.otf");
        files.put("Symbol", "PDFjetSymbols/PDFjetSymbols-Regular.otf");
        files.put("ZapfDingbats", "PDFjetSymbols/PDFjetSymbols-Dingbats.otf");
        return files;
    }

    // The characters of the codes 32 to 255 of Symbol and ZapfDingbats (ISO
    // 32000-1, D.5 and D.6), a space for a code that has none. Symbol has the
    // straight phi, U+03D5, at "f" and the curly one at "j", and the signs of
    // copyright, registration and trademark twice, with serifs and without,
    // which are one glyph here.
    static final String SYMBOL_CODES = ""
            + " !∀#∃%&∋()∗+,−./0123456789:;<=>?"
            + "≅ΑΒΧΔΕΦΓΗΙϑΚΛΜΝΟΠΘΡΣΤΥςΩΞΨΖ[∴]⊥_"
            + "‾αβχδεϕγηιφκλμνοπθρστυϖωξψζ{|}∼ "
            + "                                "
            + "€ϒ′≤⁄∞ƒ♣♦♥♠↔←↑→↓°±″≥×∝∂•÷≠≡≈…⏐⎯↵"
            + "ℵℑℜ℘⊗⊕∅∩∪⊃⊇⊄⊂⊆∈∉∠∇®©™∏√⋅¬∧∨⇔⇐⇑⇒⇓"
            + "◊⟨®©™∑⎛⎜⎝⎡⎢⎣⎧⎨⎩⎪ ⟩∫⌠⎮⌡⎞⎟⎠⎤⎥⎦⎫⎬⎭ ";

    static final String DINGBAT_CODES = ""
            + " ✁✂✃✄☎✆✇✈✉☛☞✌✍✎✏✐✑✒✓✔✕✖✗✘✙✚✛✜✝✞✟"
            + "✠✡✢✣✤✥✦✧★✩✪✫✬✭✮✯✰✱✲✳✴✵✶✷✸✹✺✻✼✽✾✿"
            + "❀❁❂❃❄❅❆❇❈❉❊❋●❍■❏❐❑❒▲▼◆❖◗❘❙❚❛❜❝❞ "
            + "❨❩❪❫❬❭❮❯❰❱❲❳❴❵                  "
            + " ❡❢❣❤❥❦❧♣♦♥♠①②③④⑤⑥⑦⑧⑨⑩❶❷❸❹❺❻❼❽❾❿"
            + "➀➁➂➃➄➅➆➇➈➉➊➋➌➍➎➏➐➑➒➓➔→↔↕➘➙➚➛➜➝➞➟"
            + "➠➡➢➣➤➥➦➧➨➩➪➫➬➭➮➯ ➱➲➳➴➵➶➷➸➹➺➻➼➽➾ ";

    // Returns the characters of the codes of the standard font, or null for a
    // font whose text is written in characters.
    static String codesOf(CoreFont coreFont) {
        if (coreFont.name.equals("Symbol")) {
            return SYMBOL_CODES;
        }
        return coreFont.name.equals("ZapfDingbats") ? DINGBAT_CODES : null;
    }

    // Returns the file of the font the standard font is drawn in.
    static String of(CoreFont coreFont) {
        return FILES.get(coreFont.name);
    }

    // Returns a font of the PDF that is of the standard font, or null.
    static Font find(List<Font> fonts, CoreFont coreFont) {
        for (Font font : fonts) {
            if (coreFont.name.equals(font.coreName) && font.program != null) {
                return font;
            }
        }
        return null;
    }

    // Returns the font of the standard font added to the objects of an
    // existing PDF, or null.
    static Font findInObjects(List<PDFobj> objects, CoreFont coreFont) {
        for (PDFobj obj : objects) {
            if (obj.font != null && coreFont.name.equals(obj.font.coreName)) {
                return obj.font;
            }
        }
        return null;
    }

    // Opens the font the standard font is drawn in.
    static InputStream open(CoreFont coreFont, String file) {
        InputStream stream = BundledFonts.open(file);
        if (stream == null) {
            throw new IllegalStateException(coreFont.name + " is drawn in the font " + file
                    + ", which is not in resources/fonts nor on the classpath: keep the folder resources/fonts of "
                    + "PDFjet's package next to the program, or use the jar com.pdfjet:pdfjet, which carries it.");
        }
        return new BufferedInputStream(stream);
    }
}   // End of CoreFontFiles.java
