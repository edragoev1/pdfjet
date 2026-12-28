/*
 * Subset.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.io.IOException;
import java.util.*;

/**
 * The subsets of the embedded fonts, .ttf and .otf files, embedded at
 * complete() with the glyphs the document drew alone. The PDF names each
 * glyph by its number in the whole font, its CID, so the widths, the
 * character map and the ToUnicode map are those of the whole font: a .ttf
 * subset numbers its glyphs again, and its CIDFont maps the CIDs to them
 * with a CIDToGIDMap; an .otf subset gives each glyph its number in the font
 * as its CID in its charset.
 */
class Subset {
    /**
     * The font program of a TrueType font, or the CFF table of an OpenType
     * font with CFF outlines, kept until complete(). Fonts read from one file
     * share one program, and the glyphs any of them drew.
     */
    static final class Program {
        byte[] font;        // The TrueType font, or the CFF table
        boolean cff;
        boolean forbidden;  // The fsType of a CFF font's OS/2 table forbids subsetting
        // The glyphs drawn, by glyph number, written in four hexadecimal digits.
        final GlyphSet used;
        // The character first drawn with each glyph, by glyph number, for the
        // ToUnicode map of a glyph of several characters, as U+3000 and U+2003:
        // in blocks of 256 glyphs, each made when one of its glyphs is first
        // drawn, the character plus one, 0 for none. A map of boxed numbers
        // made each character drawn allocate (12 October 2026).
        private final int[][] chars = new int[256][];
        boolean whole;      // Set by setSubset(false): the font is embedded whole
        // The outlines of the glyphs, read when drawGlyphs first draws one,
        // and the stamp of each glyph it drew, a form XObject of its outline
        // drawn once and placed wherever the glyph is; null for a glyph of no
        // outline, as the space.
        GlyphOutline outline;
        Map<Integer, Stamp> glyphStamps;
        // The text first drawn with each ligature's glyph, for the ToUnicode
        // map: "fi" of the glyph of the fi ligature
        Map<Integer, String> ligatureTexts;

        // Returns the outlines of the glyphs, read the first time.
        GlyphOutline outlines() {
            if (outline == null) {
                outline = new GlyphOutline(font, cff);
                glyphStamps = new HashMap<Integer, Stamp>();
            }
            return outline;
        }

        // Records the text as the one drawn with the ligature's glyph, unless
        // one was, and returns true if the glyph is copied as another text:
        // one drawn with it first, or a character, as U+FB01 of the glyph of
        // fi, which the glyph is then copied as.
        boolean useLigature(int gid, String text) {
            if (ligatureTexts != null) {
                String first = ligatureTexts.get(gid);
                if (first != null) {
                    return !first.equals(text);
                }
            }
            if (firstChar(gid) >= 0) {
                return true;
            }
            if (ligatureTexts == null) {
                ligatureTexts = new HashMap<Integer, String>();
            }
            ligatureTexts.put(gid, text);
            return false;
        }

        // Returns the character first drawn with the glyph, or -1.
        int firstChar(int gid) {
            int[] block = chars[gid >> 8];
            return block == null ? -1 : block[gid & 0xFF] - 1;
        }

        // Records the character as the one drawn with the glyph, unless one
        // was, and returns the one drawn first, or -1 when it is this one.
        int firstChar(int gid, int c) {
            int[] block = chars[gid >> 8];
            if (block == null) {
                block = new int[256];
                chars[gid >> 8] = block;
            }
            int first = block[gid & 0xFF] - 1;
            if (first < 0) {
                block[gid & 0xFF] = c + 1;
            }
            return first;
        }

        // The program of a font of the number of glyphs given, the count of its
        // maxp table, or 0 when it has none.
        Program(int glyphs) {
            used = new GlyphSet(glyphs);
            used.add(0);    // .notdef, drawn for a character the font lacks
        }
    }

    // The set of the glyphs drawn with a font, a bit for each glyph number:
    // 128 bytes for the 1,019 glyphs of IBM Plex Sans, where a boolean for each
    // of the 65,536 glyph numbers was 64 KB for every font of every document
    // (the owner's idea, 10 October 2026). It grows for a glyph past the font's
    // count, up to the 65,536 a glyph number can be, so that it keeps what the
    // array kept.
    static final class GlyphSet {
        private long[] words;

        GlyphSet(int glyphs) {
            if (glyphs <= 0 || glyphs > 0x10000) {
                glyphs = 0x10000;   // A glyph number is written in four hexadecimal digits
            }
            words = new long[(glyphs + 63) / 64];
        }

        // Adds the glyph number to the set.
        void add(int gid) {
            if (gid < 0 || gid >= 0x10000) {
                return;
            }
            int i = gid >> 6;
            if (i >= words.length) {
                words = Arrays.copyOf(words, i + 1);
            }
            words[i] |= 1L << (gid & 63);
        }

        // The set as a boolean for each glyph number up to the end of its last
        // word, for the subsetters, which read a glyph number's boolean.
        boolean[] booleans() {
            boolean[] used = new boolean[words.length * 64];
            for (int gid = 0; gid < used.length; gid++) {
                used[gid] = (words[gid >> 6] & (1L << (gid & 63))) != 0;
            }
            return used;
        }
    }

    /** The font cannot be subset, and is embedded whole. */
    static final class NotSubset extends Exception {
        private static final long serialVersionUID = 1L;

        NotSubset() {
            super("the font cannot be subset", null, false, false);
        }
    }

    // The tables a subset keeps: those a PDF reader draws a TrueType font with
    // (ISO 32000-1, 9.9), and the OS/2 and post tables, which some readers and
    // checkers look at. The cmap and name tables are left out: a subset is
    // embedded as a CIDFontType2 with an Identity CIDToGIDMap, whose glyphs
    // the PDF names by their numbers, and the two were nearly a third of a subset of
    // IBM Plex Sans, more to compress for every document (26 October 2026).
    // The tables of shaping and of vertical text, which PDFjet reads from the
    // font and the PDF does not need, are left out, and so is the DSIG table,
    // the signature of the whole font.
    private static final Set<String> SUBSET_TABLES = new HashSet<String>(Arrays.asList(
            "head", "hhea", "hmtx", "maxp", "loca", "glyf",
            "cvt ", "fpgm", "prep", "gasp",
            "OS/2", "post"));

    /**
     * Gives the font the program of a font the PDF already has from the same
     * file, if any, or else a new one of the font given.
     */
    static void share(PDF pdf, Font font, byte[] program, boolean cff, boolean forbidden,
            int glyphs) {
        for (Font f : pdf.fonts) {
            if (f.program != null && f.name.equals(font.name) && f.checksum == font.checksum) {
                font.program = f.program;
                return;
            }
        }
        font.program = new Program(glyphs);
        font.program.font = program;
        font.program.cff = cff;
        font.program.forbidden = forbidden;
    }

    /**
     * Writes the TrueType fonts at complete(), when every glyph they draw is
     * known: each font program, its descriptor, its CID font and its ToUnicode
     * map once, and the Type0 font of each Font under the number its pages
     * refer to.
     */
    static void addTrueTypeFonts(PDF pdf) throws IOException {
        Set<Integer> written = new HashSet<Integer>();
        for (Font font : pdf.fonts) {
            if (font.program == null || font.outlinesOnly()) {
                continue;   // A font drawGlyphs alone drew with, as outlines
            }
            if (!written.add(font.objNumber)) {
                continue;   // A font of a face before it, that font's object
            }
            boolean[] kept = embedProgram(pdf, font);
            addCIDSetObject(pdf, font, kept);
            FontWriter.addFontDescriptorObject(pdf, font, font.baseFont);
            FontWriter.addCIDFontDictionaryObject(pdf, font, font.baseFont, kept);
            FontWriter.addToUnicodeCMapObject(pdf, font, kept);

            pdf.newObj(font.objNumber);
            pdf.append("<<\n");
            pdf.append("/Type /Font\n");
            pdf.append("/Subtype /Type0\n");
            pdf.append("/BaseFont /");
            pdf.append(font.baseFont);
            pdf.append('\n');
            pdf.append("/Encoding /Identity-H\n");
            pdf.append("/DescendantFonts [");
            pdf.append(font.cidFontDictObjNumber);
            pdf.append(" 0 R]\n");
            pdf.append("/ToUnicode ");
            pdf.append(font.toUnicodeCMapObjNumber);
            pdf.append(" 0 R\n");
            pdf.append(">>\n");
            pdf.endObj();
        }
        // The programs are no longer needed.
        for (Font font : pdf.fonts) {
            font.program = null;
        }
    }

    /**
     * Writes the font program, a subset unless it is to be whole, sets the
     * name of the font, with the tag of a subset, and returns the glyphs the
     * subset keeps, or null for a whole font. A font of the same program
     * embedded before is not written again: its name and object numbers are
     * used.
     */
    private static boolean[] embedProgram(PDF pdf, Font font) throws IOException {
        for (Font f : pdf.fonts) {
            if (f == font) {
                break;
            }
            if (f.fileObjNumber != 0 && f.name.equals(font.name) && f.checksum == font.checksum) {
                font.fileObjNumber = f.fileObjNumber;
                font.cidSetObjNumber = f.cidSetObjNumber;
                font.baseFont = f.baseFont;
                return f.kept;
            }
        }

        Program program = font.program;
        byte[] data = embeddedProgram(font);
        byte[] compressed = Compressor.deflate(data);
        int length = data.length;

        int metadataObjNumber = pdf.addMetadataObject(font.info, true);
        if (pdf.encryption != null) {
            compressed = AES256.encrypt(compressed, pdf.encryption.getKey());
        }
        pdf.newObj();
        pdf.append("<<\n");
        if (program.cff) {
            pdf.append("/Subtype /CIDFontType0C\n");
        }
        pdf.append("/Filter /FlateDecode\n");
        if (!program.cff) {
            pdf.append("/Length1 ");
            pdf.append(length);
            pdf.append('\n');
        }
        if (metadataObjNumber != -1) {
            pdf.append("/Metadata ");
            pdf.append(metadataObjNumber);
            pdf.append(" 0 R\n");
        }
        pdf.appendStreamBody(compressed);
        font.fileObjNumber = pdf.getObjNumber();
        return font.kept;
    }

    /**
     * Returns the font program to embed, a subset unless it is to be whole,
     * and sets the name of the font, with the tag of a subset, and the glyphs
     * the subset keeps, null for a whole font.
     */
    static byte[] embeddedProgram(Font font) throws IOException {
        Program program = font.program;
        byte[] data = program.font;
        if (!program.whole && !program.forbidden) {
            try {
                boolean[][] kept = new boolean[1][];
                byte[] subset = program.cff ?
                        CFFSubset.subset(data, program.used.booleans(), kept)
                        : subsetTrueType(data, program.used.booleans(), kept);
                font.kept = kept[0];
                font.baseFont = subsetTag(font.checksum, kept[0]) + "+" + font.name;
                return subset;
            } catch (NotSubset | RuntimeException e) {
                // Embedded whole; a fault of the subsetters on a font they
                // misread, past their checks, too (the review of 9 October 2026)
            }
        }
        if (program.cff) {
            // Whole, written again for the identity charset of a CID-keyed
            // font, or as it is when it cannot be.
            try {
                data = CFFSubset.subset(data, null, new boolean[1][]);
            } catch (NotSubset | RuntimeException e) {
                // As it is
            }
        }
        font.kept = null;
        font.baseFont = font.name;
        return data;
    }

    /**
     * Writes, for PDF/A-1, which asks it of a subset, the CIDSet of the glyphs
     * the subset keeps: a bit for each glyph number, the first in the high bit
     * of the first byte.
     */
    private static void addCIDSetObject(PDF pdf, Font font, boolean[] kept) throws IOException {
        if (kept == null || font.cidSetObjNumber != 0 ||
                (pdf.compliance != Compliance.PDF_A_1A && pdf.compliance != Compliance.PDF_A_1B)) {
            return;
        }
        byte[] bits = new byte[(kept.length + 7) / 8];
        for (int gid = 0; gid < kept.length; gid++) {
            if (kept[gid]) {
                bits[gid / 8] |= (byte) (0x80 >> (gid % 8));
            }
        }
        FontWriter.addCompressedStream(pdf, bits);
        font.cidSetObjNumber = pdf.getObjNumber();
    }

    /**
     * Returns the six capitals that begin the name of a subset, from the font
     * and the glyphs it keeps, so that another subset of the font has another
     * tag, and the same document the same one, in the four ports.
     */
    static String subsetTag(long checksum, boolean[] kept) {
        long hash = checksum;
        for (int gid = 0; gid < kept.length; gid++) {
            if (kept[gid]) {
                hash = Font.fold(hash, gid);
            }
        }
        StringBuilder tag = new StringBuilder(6);
        for (int i = 0; i < 6; i++) {
            tag.append((char) ('A' + Long.remainderUnsigned(hash, 26)));
            hash = Long.divideUnsigned(hash, 26);
        }
        return tag.toString();
    }

    private static int u16(byte[] ttf, int at) throws NotSubset {
        if (at < 0 || at > ttf.length - 2) {
            throw new NotSubset();
        }
        return (ttf[at] & 0xFF) << 8 | (ttf[at + 1] & 0xFF);
    }

    private static int u32(byte[] ttf, int at) throws NotSubset {
        if (at < 0 || at > ttf.length - 4) {
            throw new NotSubset();
        }
        long value = (ttf[at] & 0xFFL) << 24 | (ttf[at + 1] & 0xFF) << 16 |
                (ttf[at + 2] & 0xFF) << 8 | (ttf[at + 3] & 0xFF);
        if (value > Integer.MAX_VALUE) {
            throw new NotSubset();
        }
        return (int) value;
    }

    /** A table of the font: its tag, offset and length. */
    private static final class Table {
        final String tag;
        final int offset;
        final int length;

        Table(String tag, int offset, int length) {
            this.tag = tag;
            this.offset = offset;
            this.length = length;
        }
    }

    /**
     * Returns the TrueType font of the glyphs used alone, and gives in kept[0]
     * the glyphs kept: those used, glyph 0 and the parts of the composite
     * glyphs kept. The tables kept, SUBSET_TABLES, are copied as they are, but
     * for the glyf, loca and hmtx tables made again, the counts of the maxp
     * and hhea tables, the head table's checksum adjustment, and the post
     * table without the names of the glyphs. The glyphs kept are
     * numbered again, from 0, in the order of their numbers in the font, and
     * the maxp, hhea and hmtx tables made for them, so that a subset of a
     * font of thousands of glyphs carries no entry for each of them (Noto
     * Sans's 4,503 glyphs were 36 KB of loca and hmtx for a page that drew
     * 38); kept[0] is of the numbers in the font, which the CIDToGIDMap maps
     * to the new ones. A font that forbids
     * subsetting in the fsType of its OS/2 table, or whose tables cannot be
     * read, throws NotSubset, and is embedded whole.
     */
    static byte[] subsetTrueType(byte[] ttf, boolean[] used, boolean[][] kept) throws NotSubset {
        int numTables = u16(ttf, 4);
        List<Table> tables = new ArrayList<Table>(numTables);
        Table head = null, loca = null, glyf = null, maxp = null, os2 = null, hhea = null, hmtx = null;
        Set<String> seen = new HashSet<String>();
        for (int i = 0; i < numTables; i++) {
            int entry = 12 + 16 * i;
            int offset = u32(ttf, entry + 8);
            int length = u32(ttf, entry + 12);
            if ((long) offset + length > ttf.length) {
                throw new NotSubset();
            }
            // A tag twice, as two head tables, one of them too short to copy,
            // is not a font to subset (the review of 9 October 2026)
            String tag = new String(ttf, entry, 4, java.nio.charset.StandardCharsets.ISO_8859_1);
            if (!seen.add(tag)) {
                throw new NotSubset();
            }
            Table table = new Table(tag, offset, length);
            tables.add(table);
            switch (table.tag) {
                case "head": head = table; break;
                case "loca": loca = table; break;
                case "glyf": glyf = table; break;
                case "maxp": maxp = table; break;
                case "OS/2": os2 = table; break;
                case "hhea": hhea = table; break;
                case "hmtx": hmtx = table; break;
                default: break;
            }
        }
        if (head == null || maxp == null || loca == null || glyf == null ||
                head.length < 54 || maxp.length < 6 || loca.length == 0 || glyf.length == 0) {
            throw new NotSubset();
        }
        if (os2 != null && os2.length >= 10 && (u16(ttf, os2.offset + 8) & 0x0100) != 0) {
            throw new NotSubset(); // No subsetting
        }
        int numGlyphs = u16(ttf, maxp.offset + 4);
        int longOffsets = u16(ttf, head.offset + 50);
        if (numGlyphs == 0 || longOffsets > 1 || loca.length < (numGlyphs + 1) * (2 + 2 * longOffsets)) {
            throw new NotSubset();
        }
        int[] starts = new int[numGlyphs];
        int[] ends = new int[numGlyphs];
        for (int gid = 0; gid < numGlyphs; gid++) {
            int start, end;
            if (longOffsets == 1) {
                // An offset past 2^31 - 1 makes the glyph unreadable, refused
                // only if it is kept (the review of 9 October 2026)
                try {
                    start = u32(ttf, loca.offset + 4 * gid);
                    end = u32(ttf, loca.offset + 4 * gid + 4);
                } catch (NotSubset e) {
                    starts[gid] = -1;
                    continue;
                }
            } else {
                start = 2 * u16(ttf, loca.offset + 2 * gid);
                end = 2 * u16(ttf, loca.offset + 2 * gid + 2);
            }
            starts[gid] = glyf.offset + start;
            ends[gid] = glyf.offset + end;
            if (start > end || end > glyf.length) {
                starts[gid] = -1; // Read only if kept
            }
        }

        // The glyphs kept, with the parts of the composite glyphs.
        boolean[] keep = new boolean[numGlyphs];
        int[] stack = new int[numGlyphs];
        int top = 0;
        for (int gid = 0; gid < numGlyphs && gid < used.length; gid++) {
            if (used[gid] || gid == 0) {
                keep[gid] = true;
                stack[top++] = gid;
            }
        }
        while (top > 0) {
            int gid = stack[--top];
            int start = starts[gid];
            int end = ends[gid];
            if (start < 0) {
                throw new NotSubset();
            }
            if (end - start < 10) {
                continue; // No outline
            }
            if (u16(ttf, start) < 0x8000) {
                continue; // A simple glyph
            }
            int at = start + 10;
            while (true) {
                int flags = u16(ttf, at);
                int component = u16(ttf, at + 2);
                if (at + 4 > end || component >= numGlyphs) {
                    throw new NotSubset();
                }
                if (!keep[component]) {
                    keep[component] = true;
                    stack[top++] = component;
                }
                at = nextComponent(at, flags);
                if ((flags & 0x0020) == 0) {            // MORE_COMPONENTS
                    break;
                }
            }
        }

        // The glyphs of the subset, numbered again: the glyphs kept in the
        // order of their numbers in the font, glyph 0 first, each the next
        // number, so that a subset of a font of thousands of glyphs has an
        // entry in its loca and hmtx tables for each glyph it keeps alone.
        // The PDF names a glyph by its number in the font, its CID, which the
        // CIDToGIDMap of the CIDFont maps to its number here (FontWriter).
        // A font whose metrics cannot be read is not subset.
        int numberOfHMetrics = 0;
        if (hhea != null && hhea.length >= 36 && hmtx != null) {
            numberOfHMetrics = u16(ttf, hhea.offset + 34);
        }
        if (numberOfHMetrics == 0 || numberOfHMetrics > numGlyphs ||
                hmtx.length < 4 * numberOfHMetrics + 2 * (numGlyphs - numberOfHMetrics)) {
            throw new NotSubset();
        }
        int last = numGlyphs - 1;
        while (last > 0 && !keep[last]) {
            last--;
        }
        int[] newGid = new int[last + 1];
        int glyphs = 0;
        for (int gid = 0; gid <= last; gid++) {
            newGid[gid] = keep[gid] ? glyphs++ : -1;
        }

        // The glyf, loca and hmtx tables of the glyphs kept, each glyph
        // padded to a multiple of four bytes, a composite glyph's parts named
        // by their new numbers, and a long metric for each glyph.
        long glyfLength = 0;
        for (int gid = 0; gid <= last; gid++) {
            if (keep[gid]) {
                glyfLength += (ends[gid] - starts[gid] + 3L) & ~3L;
                // Glyphs whose outlines overlap, each copied again, could make
                // the subset larger than the whole font many times over (the
                // review of 9 October 2026: 112 KB into 384 MB); a subset is never
                // larger than the glyf table and the padding of each glyph.
                if (glyfLength > glyf.length + 3L * glyphs) {
                    throw new NotSubset();
                }
            }
        }
        if ((longOffsets == 0 && glyfLength > 0x1FFFE) || glyfLength > Integer.MAX_VALUE - 8) {
            throw new NotSubset();
        }
        byte[] newGlyf = new byte[(int) glyfLength];
        byte[] newLoca = new byte[(glyphs + 1) * (2 + 2 * longOffsets)];
        byte[] newHmtx = new byte[4 * glyphs];
        int offset = 0;
        int n = 0;
        for (int gid = 0; gid <= last; gid++) {
            if (!keep[gid]) {
                continue;
            }
            putLoca(newLoca, longOffsets, n, offset);
            int length = ends[gid] - starts[gid];
            System.arraycopy(ttf, starts[gid], newGlyf, offset, length);
            if (length >= 10 && u16(ttf, starts[gid]) >= 0x8000) {
                renumberComponents(newGlyf, offset, length, newGid);
            }
            // The advance of a glyph past numberOfHMetrics is the last one's,
            // and its left side bearing follows the long metrics.
            int advance = u16(ttf, hmtx.offset + 4 * Math.min(gid, numberOfHMetrics - 1));
            int lsb = (gid < numberOfHMetrics)
                    ? u16(ttf, hmtx.offset + 4 * gid + 2)
                    : u16(ttf, hmtx.offset + 4 * numberOfHMetrics + 2 * (gid - numberOfHMetrics));
            putShort(newHmtx, 4 * n, advance);
            putShort(newHmtx, 4 * n + 2, lsb);
            offset += (length + 3) & ~3;
            n++;
        }
        putLoca(newLoca, longOffsets, glyphs, offset);

        // The font again, its tables in the order of their tags.
        Collections.sort(tables, new Comparator<Table>() {
            public int compare(Table a, Table b) {
                return a.tag.compareTo(b.tag);
            }
        });
        List<String> tags = new ArrayList<String>();
        List<byte[]> data = new ArrayList<byte[]>();
        for (Table t : tables) {
            if (t.tag.equals("glyf")) {
                data.add(newGlyf);
            } else if (t.tag.equals("loca")) {
                data.add(newLoca);
            } else if (t.tag.equals("head")) {
                byte[] h = Arrays.copyOfRange(ttf, t.offset, t.offset + t.length);
                h[8] = h[9] = h[10] = h[11] = 0; // checkSumAdjustment, set below
                data.add(h);
            } else if (t.tag.equals("maxp")) {
                byte[] m = Arrays.copyOfRange(ttf, t.offset, t.offset + t.length);
                putShort(m, 4, glyphs);
                data.add(m);
            } else if (t.tag.equals("hhea")) {
                byte[] h = Arrays.copyOfRange(ttf, t.offset, t.offset + t.length);
                putShort(h, 34, glyphs);    // numberOfHMetrics: one for each glyph
                data.add(h);
            } else if (t.tag.equals("hmtx")) {
                data.add(newHmtx);
            } else if (t.tag.equals("post")) {
                if (t.length < 32) {
                    continue;
                }
                // Version 3, without the names of the glyphs.
                byte[] p = Arrays.copyOfRange(ttf, t.offset, t.offset + 32);
                p[0] = 0;
                p[1] = 3;
                p[2] = 0;
                p[3] = 0;
                data.add(p);
            } else if (SUBSET_TABLES.contains(t.tag)) {
                data.add(Arrays.copyOfRange(ttf, t.offset, t.offset + t.length));
            } else {
                continue;
            }
            tags.add(t.tag);
        }
        int count = data.size();
        int searchRange = 1;
        int entrySelector = 0;
        while (searchRange * 2 <= count) {
            searchRange *= 2;
            entrySelector++;
        }
        long total = 12 + 16 * count;
        for (byte[] d : data) {
            total += (d.length + 3L) & ~3L;
        }
        if (total > Integer.MAX_VALUE - 8) {
            throw new NotSubset();
        }
        byte[] out = new byte[(int) total];
        System.arraycopy(ttf, 0, out, 0, 4);
        putShort(out, 4, count);
        putShort(out, 6, 16 * searchRange);
        putShort(out, 8, entrySelector);
        putShort(out, 10, 16 * count - 16 * searchRange);
        offset = 12 + 16 * count;
        int headAt = 0;
        for (int i = 0; i < count; i++) {
            byte[] d = data.get(i);
            int entry = 12 + 16 * i;
            for (int j = 0; j < 4; j++) {
                out[entry + j] = (byte) tags.get(i).charAt(j);
            }
            putInt(out, entry + 4, (int) tableChecksum(d));
            putInt(out, entry + 8, offset);
            putInt(out, entry + 12, d.length);
            if (tags.get(i).equals("head")) {
                headAt = offset;
            }
            System.arraycopy(d, 0, out, offset, d.length);
            offset += (d.length + 3) & ~3;
        }
        putInt(out, headAt + 8, (int) ((0xB1B0AFBAL - tableChecksum(out)) & 0xFFFFFFFFL));
        kept[0] = Arrays.copyOf(keep, last + 1);
        return out;
    }

    // Writes the offset of the glyph in the glyf table into its entry of the
    // loca table, of four bytes or of two, the offset halved.
    private static void putLoca(byte[] loca, int longOffsets, int gid, int offset) {
        if (longOffsets == 1) {
            putInt(loca, 4 * gid, offset);
        } else {
            loca[2 * gid] = (byte) (offset >> 9);
            loca[2 * gid + 1] = (byte) (offset >> 1);
        }
    }

    // Names the parts of the composite glyph at start in the glyf table by
    // their new numbers, as each was kept with it.
    private static void renumberComponents(byte[] glyf, int start, int length, int[] newGid) throws NotSubset {
        int end = start + length;
        int at = start + 10;
        while (true) {
            int flags = u16(glyf, at);
            int component = u16(glyf, at + 2);
            if (at + 4 > end || component >= newGid.length || newGid[component] < 0) {
                throw new NotSubset();
            }
            putShort(glyf, at + 2, newGid[component]);
            at = nextComponent(at, flags);
            if ((flags & 0x0020) == 0) {            // MORE_COMPONENTS
                break;
            }
        }
    }

    // Returns where the next component of a composite glyph starts, after
    // the one at, with the flags: its flags and glyph index, its two
    // arguments, words or bytes, and its scale or matrix, if any.
    private static int nextComponent(int at, int flags) {
        at += 4;
        at += (flags & 0x0001) != 0 ? 4 : 2;     // ARG_1_AND_2_ARE_WORDS
        if ((flags & 0x0008) != 0) {            // WE_HAVE_A_SCALE
            at += 2;
        } else if ((flags & 0x0040) != 0) {     // WE_HAVE_AN_X_AND_Y_SCALE
            at += 4;
        } else if ((flags & 0x0080) != 0) {     // WE_HAVE_A_TWO_BY_TWO
            at += 8;
        }
        return at;
    }

    private static void putShort(byte[] buf, int at, int value) {
        buf[at] = (byte) (value >> 8);
        buf[at + 1] = (byte) value;
    }

    private static void putInt(byte[] buf, int at, int value) {
        buf[at] = (byte) (value >> 24);
        buf[at + 1] = (byte) (value >> 16);
        buf[at + 2] = (byte) (value >> 8);
        buf[at + 3] = (byte) value;
    }

    /**
     * Returns the sum of the big-endian 32-bit words of the data, the last one
     * padded with zeros, as an unsigned 32-bit number.
     */
    static long tableChecksum(byte[] data) {
        long sum = 0;
        for (int i = 0; i < data.length; i += 4) {
            long word = 0;
            for (int j = 0; j < 4; j++) {
                word <<= 8;
                if (i + j < data.length) {
                    word |= data[i + j] & 0xFF;
                }
            }
            sum = (sum + word) & 0xFFFFFFFFL;
        }
        return sum;
    }
}
