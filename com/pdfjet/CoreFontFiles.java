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
 * The fonts Helvetica, Times and Courier are drawn in. PDF 2.0 deprecates the
 * standard fonts that are named and not embedded, and PDF/A and PDF/UA refuse
 * them. Arimo, Tinos and Cousine have the widths of the three for the letters,
 * the digits and nearly all signs of Western European text, so that the lines
 * of a program that names a standard font break where they did.
 */
final class CoreFontFiles {
    private CoreFontFiles() {
    }

    // The files of the fonts PDFjet carries, Family/File, that the standard
    // fonts are drawn in, by the names of the standard fonts. Symbol and
    // ZapfDingbats have none.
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
        return files;
    }

    // Returns the file of the font the standard font is drawn in, or null for
    // Symbol and ZapfDingbats.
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
