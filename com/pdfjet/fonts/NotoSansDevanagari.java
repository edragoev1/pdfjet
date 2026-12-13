/*
 * NotoSansDevanagari.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet.fonts;

/**
 * The Noto Sans Devanagari fonts. Each constant is the path of a font file,
 * embedded as a subset of the glyphs a document draws; pass it to the Font
 * constructor that takes a font path. These fonts are not in the jar
 * com.pdfjet:pdfjet: they are in the package com.pdfjet:pdfjet-fonts-world,
 * with PDFjet's fonts for Chinese, Japanese, Korean, Arabic, Hebrew, Thai and others,
 * which a program that draws in them adds next to it, with Maven
 * {@code
 * <dependency><groupId>com.pdfjet</groupId><artifactId>pdfjet-fonts-world</artifactId>
 *     <version>9.2.7</version></dependency>},
 * or with Gradle {@code implementation("com.pdfjet:pdfjet-fonts-world:9.2.7")},
 * the version of its fonts, not PDFjet's. The path is read from the file of that path,
 * else from the folder resources/fonts/world, as in the release packages on
 * GitHub, else from that jar, and a font found in none says what to add.
 * <p>
 * PDFjet does not shape Devanagari: these fonts are for TextBlock and TextLine,
 * which draw the text as the platform's text engine shapes it with the same font
 * file, for Hindi, Marathi, Nepali and Sanskrit. Regular and Bold, from Noto's release, unmodified.
 */
public class NotoSansDevanagari {
    private NotoSansDevanagari() {
    }

    /** Noto Sans Devanagari Bold */
    public static final String Bold       = "fonts/NotoSansDevanagari/NotoSansDevanagari-Bold.otf";

    /** Noto Sans Devanagari Regular */
    public static final String Regular    = "fonts/NotoSansDevanagari/NotoSansDevanagari-Regular.otf";
}
