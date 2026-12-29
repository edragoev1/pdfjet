/*
 * FontWriter.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.io.IOException;
import java.util.*;

/**
 * The objects of an embedded font that every font writes, whatever its
 * outlines: its descriptor, its CID font with the widths of its glyphs, and
 * its ToUnicode map.
 */
class FontWriter {
    // Writes the font descriptor with the name given, which is the font's own,
    // or that of a subset.
    static void addFontDescriptorObject(PDF pdf, Font font, String fontName) throws IOException {
        for (Font f : pdf.fonts) {
            if (f.fontDescriptorObjNumber != 0 && f.name.equals(font.name) && f.checksum == font.checksum) {
                font.fontDescriptorObjNumber = f.fontDescriptorObjNumber;
                return;
            }
        }

        pdf.newObj();
        pdf.append("<<\n");
        pdf.append("/Type /FontDescriptor\n");
        pdf.append("/FontName /");
        pdf.append(fontName);
        pdf.append('\n');
        if (font.cff) {
            pdf.append("/FontFile3 ");
        } else {
            pdf.append("/FontFile2 ");
        }
        pdf.append(font.fileObjNumber);
        pdf.append(" 0 R\n");
        pdf.append("/Flags ");
        pdf.append(OpenTypeFont.flagsOf(font.italicAngle));
        pdf.append('\n');
        pdf.append("/FontBBox [");
        pdf.append(OpenTypeFont.toGlyphSpace(font.bBoxLLx, font.unitsPerEm));
        pdf.append(' ');
        pdf.append(OpenTypeFont.toGlyphSpace(font.bBoxLLy, font.unitsPerEm));
        pdf.append(' ');
        pdf.append(OpenTypeFont.toGlyphSpace(font.bBoxURx, font.unitsPerEm));
        pdf.append(' ');
        pdf.append(OpenTypeFont.toGlyphSpace(font.bBoxURy, font.unitsPerEm));
        pdf.append("]\n");
        pdf.append("/Ascent ");
        pdf.append(OpenTypeFont.toGlyphSpace(font.fontAscent, font.verticalUnits));
        pdf.append('\n');
        pdf.append("/Descent ");
        pdf.append(OpenTypeFont.toGlyphSpace(font.fontDescent, font.verticalUnits));
        pdf.append('\n');
        pdf.append("/ItalicAngle ");
        pdf.append(OpenTypeFont.italicAngleOf(font.italicAngle));
        pdf.append('\n');
        pdf.append("/CapHeight ");
        pdf.append(OpenTypeFont.toGlyphSpace(font.capHeight, font.unitsPerEm));
        pdf.append('\n');
        pdf.append("/StemV 79\n");
        if (font.cidSetObjNumber != 0) {
            pdf.append("/CIDSet ");
            pdf.append(font.cidSetObjNumber);
            pdf.append(" 0 R\n");
        }
        pdf.append(">>\n");
        pdf.endObj();

        font.fontDescriptorObjNumber = pdf.getObjNumber();
    }

    // Writes the ToUnicode map of the font: of every glyph that has a
    // character, or only of the glyphs kept, for a subset.
    static void addToUnicodeCMapObject(PDF pdf, Font font, boolean[] kept) throws IOException {
        for (Font f : pdf.fonts) {
            if (f.toUnicodeCMapObjNumber != 0 && f.name.equals(font.name) && f.checksum == font.checksum) {
                font.toUnicodeCMapObjNumber = f.toUnicodeCMapObjNumber;
                return;
            }
        }

        addCompressedStream(pdf, Util.utf8(toUnicodeCMap(font, kept)));
        font.toUnicodeCMapObjNumber = pdf.getObjNumber();
    }

    // Writes a stream object of the data, compressed.
    static void addCompressedStream(PDF pdf, byte[] data) throws IOException {
        byte[] compressed = Compressor.deflate(data);
        if (pdf.encryption != null) {
            compressed = AES256.encrypt(compressed, pdf.encryption.getKey());
        }
        pdf.newObj();
        pdf.append("<<\n");
        pdf.append("/Filter /FlateDecode\n");
        pdf.appendStreamBody(compressed);
    }

    // The CIDToGIDMap of a TrueType subset (ISO 32000-1, 9.7.4.2): for each
    // CID, the number of the glyph in the font, two bytes, high byte first,
    // the number of the glyph in the subset, in which the glyphs kept are
    // numbered in their order, from 0; 0 for a glyph not kept.
    static byte[] cidToGIDMap(boolean[] kept) {
        byte[] map = new byte[2 * kept.length];
        int gid = 0;
        for (int cid = 0; cid < kept.length; cid++) {
            if (kept[cid]) {
                map[2 * cid] = (byte) (gid >> 8);
                map[2 * cid + 1] = (byte) gid;
                gid++;
            }
        }
        return map;
    }

    // Writes the CID font with the name given, which is the font's own, or
    // that of a subset, whose widths are those of the glyphs it keeps.
    static void addCIDFontDictionaryObject(PDF pdf, Font font, String baseFont, boolean[] kept) throws IOException {
        for (Font f : pdf.fonts) {
            if (f.cidFontDictObjNumber != 0 && f.name.equals(font.name) && f.checksum == font.checksum) {
                font.cidFontDictObjNumber = f.cidFontDictObjNumber;
                return;
            }
        }

        // The map of a TrueType subset, whose glyphs are numbered again,
        // from the CIDs, their numbers in the whole font, to their numbers in
        // the subset; a whole font is mapped by /Identity
        int cidToGIDMap = 0;
        if (!font.cff && kept != null) {
            addCompressedStream(pdf, cidToGIDMap(kept));
            cidToGIDMap = pdf.getObjNumber();
        }

        pdf.newObj();
        pdf.append("<<\n");
        pdf.append("/Type /Font\n");
        if (font.cff) {
            pdf.append("/Subtype /CIDFontType0\n");
        } else {
            pdf.append("/Subtype /CIDFontType2\n");
        }
        pdf.append("/BaseFont /");
        pdf.append(baseFont);
        pdf.append('\n');

        byte[] registry = "Adobe".getBytes(java.nio.charset.StandardCharsets.UTF_8);
        byte[] ordering = "Identity".getBytes(java.nio.charset.StandardCharsets.UTF_8);
        if (pdf.encryption != null) {
            registry = AES256.encrypt(registry, pdf.encryption.getKey());
            ordering = AES256.encrypt(ordering, pdf.encryption.getKey());
        }
        pdf.append("/CIDSystemInfo <</Registry <");
        pdf.append(Util.toHexString(registry));
        pdf.append("> /Ordering <");
        pdf.append(Util.toHexString(ordering));
        pdf.append("> /Supplement 0>>\n");

        pdf.append("/FontDescriptor ");
        pdf.append(font.fontDescriptorObjNumber);
        pdf.append(" 0 R\n");

        final float k = 1000.0f / (float) font.unitsPerEm;
        // The width of the glyphs past the /W array: those past the advance
        // widths, which have the width of the last one.
        pdf.append("/DW ");
        pdf.append(Math.round(k * (float) font.advanceWidth[font.advanceWidth.length - 1]));
        pdf.append('\n');

        pdf.append("/W ");
        pdf.append(widthsArray(font, kept));
        pdf.append('\n');

        if (cidToGIDMap != 0) {
            pdf.append("/CIDToGIDMap ");
            pdf.append(cidToGIDMap);
            pdf.append(" 0 R\n");
        } else {
            pdf.append("/CIDToGIDMap /Identity\n");
        }
        pdf.append(">>\n");
        pdf.endObj();

        font.cidFontDictObjNumber = pdf.getObjNumber();
    }

    // Returns the ToUnicode map of the font: of every glyph that has a
    // character, or only of the glyphs kept, for a subset.
    static String toUnicodeCMap(Font font, boolean[] kept) {
        StringBuilder sb = new StringBuilder();
        sb.append("/CIDInit /ProcSet findresource begin\n");
        sb.append("12 dict begin\n");
        sb.append("begincmap\n");
        sb.append("/CIDSystemInfo <</Registry (Adobe) /Ordering (Identity) /Supplement 0>> def\n");
        sb.append("/CMapName /Adobe-Identity def\n");
        sb.append("/CMapType 2 def\n");

        sb.append("1 begincodespacerange\n");
        sb.append("<0000> <FFFF>\n");
        sb.append("endcodespacerange\n");

        List<String> list = new ArrayList<String>();
        // A character the font does not contain is drawn with the .notdef
        // glyph. PDF/UA requires every glyph to map to Unicode, so map it to
        // the replacement character.
        list.add("<0000> <FFFD>\n");
        // The glyphs of the map, those of the subset or all of them, each with
        // its character, the one drawn with it where the document drew one of
        // several, in the order of the characters, as the map was written when
        // it walked them. An entry is the character in the high 32 bits and
        // the glyph in the low ones, so that the entries sort by character.
        int[] unicodeOf = font.unicodeOf;
        // The glyphs of characters, and those of ligatures, which a font
        // often puts after all of them
        int glyphs = unicodeOf.length;
        if (font.program != null && font.program.ligatureTexts != null) {
            for (int gid : font.program.ligatureTexts.keySet()) {
                glyphs = Math.max(glyphs, gid + 1);
            }
        }
        long[] entries = new long[glyphs];
        int count = 0;
        for (int gid = 1; gid < glyphs; gid++) {
            if (kept != null && (gid >= kept.length || !kept[gid])) {
                continue;
            }
            int c = gid < unicodeOf.length ? unicodeOf[gid] : -1;
            if (font.program != null) {
                int drawn = font.program.firstChar(gid);
                String text = ligatureText(font, gid);
                if (drawn >= 0) {
                    c = drawn;
                } else if (text != null) {
                    // The glyph of a ligature, drawn for its letters: with no
                    // character of its own, or one not drawn, as U+FB01 of fi
                    c = text.codePointAt(0);
                }
            }
            if (c >= 0) {
                entries[count++] = ((long) c << 32) | gid;
            }
        }
        Arrays.sort(entries, 0, count);
        StringBuilder buf = new StringBuilder();
        for (int i = 0; i < count; i++) {
            int cid = (int) (entries[i] >>> 32);
            int gid = (int) entries[i];
            buf.append('<');
            buf.append(toHexString(gid));
            buf.append("> <");
            // A presentation form that the Bidi class puts in maps to the letters it stands for.
            String letters = Bidi.lettersOf(cid);
            String text = ligatureText(font, gid);
            if (text != null) {
                for (int j = 0; j < text.length(); ) {
                    int letter = text.codePointAt(j);
                    j += Character.charCount(letter);
                    buf.append(unicodeHex(letter));
                }
            } else if (letters == null) {
                buf.append(unicodeHex(cid));
            } else {
                for (int j = 0; j < letters.length(); j++) {
                    buf.append(toHexString(letters.charAt(j)));
                }
            }
            buf.append(">\n");
            list.add(buf.toString());
            buf.setLength(0);
            if (list.size() == 100) {
                writeListToBuffer(sb, list);
            }
        }
        if (list.size() > 0) {
            writeListToBuffer(sb, list);
        }

        sb.append("endcmap\n");
        sb.append("CMapName currentdict /CMap defineresource pop\n");
        sb.append("end\nend");

        return sb.toString();
    }

    // Returns the /W array of the font: the widths of all its glyphs, or of
    // each run of the glyphs kept, for a subset, its first glyph and its
    // widths.
    static String widthsArray(Font font, boolean[] kept) {
        final float k = 1000.0f / (float) font.unitsPerEm;
        StringBuilder sb = new StringBuilder();
        if (kept == null) {
            sb.append("[0[\n");
            for (int width : font.advanceWidth) {
                sb.append(Math.round(k * (float) width));
                sb.append(' ');
            }
            sb.append("]]");
            return sb.toString();
        }
        sb.append('[');
        int count = Math.min(kept.length, font.advanceWidth.length);
        for (int gid = 0; gid < count; gid++) {
            if (!kept[gid]) {
                continue;
            }
            sb.append('\n');
            sb.append(gid);
            sb.append('[');
            for (; gid < count && kept[gid]; gid++) {
                sb.append(Math.round(k * (float) font.advanceWidth[gid]));
                sb.append(' ');
            }
            sb.append(']');
        }
        sb.append(']');
        return sb.toString();
    }

    // The soft hyphen, the micro sign, the spacing modifier letters, the
    // combining marks, the figure dash, the ohm, kelvin and angstrom signs, the
    // deprecated angle brackets, the CJK and Kangxi radicals, which CJK fonts
    // draw with the glyphs of the ideographs, and the private use characters.
    // The micro sign and the three signs are the letters Unicode makes them,
    // mu, omega, K and A with a ring, which a font often draws them with: such
    // a glyph is copied as the letter, as Greek text needs it.
    static boolean isSeldomText(int ch) {
        return ch == 0x00AD ||
                ch == 0x00B5 ||
                (ch >= 0x02B0 && ch <= 0x036F) ||
                (ch >= 0x1AB0 && ch <= 0x1AFF) ||
                (ch >= 0x1DC0 && ch <= 0x1DFF) ||
                ch == 0x2012 ||
                (ch >= 0x20D0 && ch <= 0x20FF) ||
                ch == 0x2126 || ch == 0x212A || ch == 0x212B ||
                (ch >= 0x2329 && ch <= 0x232A) ||
                (ch >= 0x2E80 && ch <= 0x2FDF) ||
                (ch >= 0xE000 && ch <= 0xF8FF) ||
                (ch >= 0xFE20 && ch <= 0xFE2F);
    }

    // Returns the character as the ToUnicode map writes it, in UTF-16: four
    // hexadecimal digits, or eight, the two halves of a surrogate pair, for a
    // character past U+FFFF.
    // Returns the text of the ligature the glyph was drawn for, or null: the
    // text first drawn with a glyph that no character was drawn with.
    private static String ligatureText(Font font, int gid) {
        Subset.Program program = font.program;
        if (program == null || program.ligatureTexts == null || program.firstChar(gid) >= 0) {
            return null;
        }
        return program.ligatureTexts.get(gid);
    }

    static String unicodeHex(int c) {
        if (c <= 0xFFFF) {
            return toHexString(c);
        }
        return toHexString(Character.highSurrogate(c)) + toHexString(Character.lowSurrogate(c));
    }

    protected static String toHexString(int code) {
        String str = Integer.toHexString(code);
        if (str.length() == 1) {
            return "000" + str;
        } else if (str.length() == 2) {
            return "00" + str;
        } else if (str.length() == 3) {
            return "0" + str;
        }
        return str;
    }

    protected static void writeListToBuffer(StringBuilder sb, List<String> list) {
        sb.append(list.size());
        sb.append(" beginbfchar\n");
        for (String str : list) {
            sb.append(str);
        }
        sb.append("endbfchar\n");
        list.clear();
    }

    // Returns true if the name can be written as a PDF name as it is:
    // printable ASCII, and none of the characters that end a name or start an
    // escape.
    static boolean isFontName(byte[] name) {
        if (name.length == 0) {
            return false;
        }
        for (byte b : name) {
            if (b < 0x21 || b > 0x7E || "()<>[]{}/%#".indexOf(b) != -1) {
                return false;
            }
        }
        return true;
    }
}
