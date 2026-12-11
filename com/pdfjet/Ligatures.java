/*
 * Ligatures.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * The standard ligatures of the font, fi, fl, ffi and the others its
 * designer drew: the LigatureSubst lookups (type 4, and type 4 in an
 * extension lookup, type 7) of the liga feature of its GSUB table.
 * Font.setLigatures(true) turns them on; off, which they are unless asked
 * for, nothing is read and nothing is slower. Contextual and discretionary
 * ligatures (calt, clig, dlig) are not read.
 *
 * The table is read when the ligatures are turned on, once, under a lock, so
 * that text is measured with them from any number of threads, and within the
 * same limit of work as the GPOS table, read with the same reader: GSUB has
 * the script, feature and lookup lists of GPOS.
 */
class Ligatures {
    // The most glyphs a ligature is read with: the ligatures of the fonts
    // PDFjet ships are of 2 to 4, and a component count of the table past it
    // is of no font.
    static final int MAX_LIGATURE_COMPONENTS = 16;

    private final GPOS gsub;        // The GSUB table, read with the reader of GPOS
    private volatile boolean read;  // Set last, once the table is read
    // The liga feature's lookups, in their order: by the first glyph of a
    // ligature, the ligatures it begins, in the order of the font, which puts
    // the one to prefer first, ffi before ff.
    final List<Map<Integer, Ligature[]>> lookups = new ArrayList<Map<Integer, Ligature[]>>();
    // A bit for each glyph that begins a ligature of any lookup, so that text
    // with none of them is drawn as it is without ligatures
    private long[] firsts = new long[0];
    // A bit for each glyph a ligature is drawn with
    private long[] glyphs = new long[0];
    // A bit for each glyph after the first of a ligature, so that a text
    // can be measured a word at a time when no ligature takes in the space
    long[] parts = new long[0];

    // A ligature glyph and the glyphs after the first it stands for.
    static final class Ligature {
        final int glyph;
        final int[] components;

        Ligature(int glyph, int[] components) {
            this.glyph = glyph;
            this.components = components;
        }
    }

    // A glyph drawn and the characters it is drawn for, those of the text
    // from start to end, in chars, more than one character for a ligature.
    static final class Glyph {
        final int gid;
        final int start;
        final int end;

        Glyph(int gid, int start, int end) {
            this.gid = gid;
            this.start = start;
            this.end = end;
        }
    }

    private Ligatures(GPOS gsub) {
        this.gsub = gsub;
    }

    /**
     * Returns the ligatures of the font data, from its GSUB table, at its
     * offset and of its length, copied when the font keeps only a part of
     * its data, as a CFF font keeps its CFF table.
     */
    static Ligatures of(byte[] buf, int offset, int length, int numGlyphs, boolean copy) {
        return new Ligatures(GPOS.of(buf, offset, length, numGlyphs, copy));
    }

    // Reads the table, the first time it is called, and returns this.
    Ligatures read() {
        if (read) {
            return this;
        }
        synchronized (this) {
            if (!read) {
                gsub.gposWork = GPOS.MAX_GPOS_WORK;
                readLigaFeature();
                read = true;
            }
        }
        return this;
    }

    // Returns true if a ligature begins with the glyph.
    boolean begins(int gid) {
        return gid >= 0 && (gid >> 6) < firsts.length && (firsts[gid >> 6] & (1L << (gid & 63))) != 0;
    }

    // Returns true if a ligature is drawn of the glyph: it begins one, or is
    // one of the glyphs after the first.
    boolean takesIn(int gid) {
        return begins(gid) || (gid >= 0 && (gid >> 6) < parts.length && (parts[gid >> 6] & (1L << (gid & 63))) != 0);
    }

    // Returns true if the glyph is drawn for a ligature.
    boolean isLigature(int gid) {
        return gid >= 0 && (gid >> 6) < glyphs.length && (glyphs[gid >> 6] & (1L << (gid & 63))) != 0;
    }

    // Sets the bit of the glyph, and returns the bits, or null, with nothing
    // set, when there is not the work left for the words it adds to them.
    long[] mark(long[] bits, int gid) {
        if ((gid >> 6) >= bits.length) {
            if (!gsub.grow(bits.length, (gid >> 6) + 1, 1)) {
                return null;
            }
            bits = Arrays.copyOf(bits, (gid >> 6) + 1);
        }
        bits[gid >> 6] |= 1L << (gid & 63);
        return bits;
    }

    // Reads the lookups of the liga feature of every script's default
    // language, as the kerning reads those of kern.
    private void readLigaFeature() {
        GPOS g = gsub;
        if (g.end - g.start < 10) {
            return;
        }
        int featureList = g.start + g.getUInt16(g.start + 6);
        int lookupList = g.start + g.getUInt16(g.start + 8);
        int featureCount = g.getUInt16(featureList);
        int lookupCount = g.getUInt16(lookupList);
        boolean[] defaults = Kerning.defaultFeatures(g, featureCount);
        boolean[] liga = new boolean[lookupCount];
        for (int i = 0; i < featureCount && g.gposWork > 0; i++) {
            g.gposWork--;
            if (!defaults[i]) {
                continue;
            }
            int record = featureList + 2 + 6*i;
            if (g.getUInt16(record) != 0x6C69 || g.getUInt16(record + 2) != 0x6761) {   // "liga"
                continue;
            }
            int feature = featureList + g.getUInt16(record + 4);
            int indexCount = Math.min(g.getUInt16(feature + 2), g.gposWork);
            g.gposWork -= indexCount;
            for (int j = 0; j < indexCount; j++) {
                int index = g.getUInt16(feature + 4 + 2*j);
                if (index < lookupCount) {
                    liga[index] = true;
                }
            }
        }
        for (int i = 0; i < lookupCount && g.gposWork > 0; i++) {
            if (!liga[i]) {
                continue;
            }
            int lookup = lookupList + g.getUInt16(lookupList + 2 + 2*i);
            int lookupType = g.getUInt16(lookup);
            int subTableCount = g.getUInt16(lookup + 4);
            Map<Integer, Ligature[]> ligatures = new HashMap<Integer, Ligature[]>();
            // A subtable the lookup names again is read once: the second time
            // it has no ligature the first did not.
            Set<Integer> offsetsRead = new HashSet<Integer>();
            for (int j = 0; j < subTableCount && g.gposWork > 0; j++) {
                g.gposWork--;
                int subTable = lookup + g.getUInt16(lookup + 6 + 2*j);
                int subTableType = lookupType;
                if (subTableType == 7) {
                    // An extension lookup holds the subtable at an offset of
                    // 32 bits, read unsigned, as GPOS's extension lookups are
                    // read.
                    subTableType = g.getUInt16(subTable + 2);
                    long extension = g.getUInt32(subTable + 4);
                    if (extension >= g.end - subTable) {
                        continue;
                    }
                    subTable += (int) extension;
                }
                if (subTableType != 4 || offsetsRead.contains(subTable) || g.getUInt16(subTable) != 1) {
                    continue;
                }
                offsetsRead.add(subTable);
                readLigatureSubst(subTable, ligatures);
            }
            if (!ligatures.isEmpty()) {
                lookups.add(ligatures);
            }
        }
    }

    // Reads a LigatureSubst subtable, format 1, into the lookup's ligatures:
    // of each glyph of its coverage table, its ligature set, after those of
    // the earlier subtables of the lookup that cover the glyph, as a lookup
    // tries its subtables in their order until one applies: fi in one and ffi
    // in the next, both are drawn.
    private void readLigatureSubst(int subTable, Map<Integer, Ligature[]> lookup) {
        GPOS g = gsub;
        int[] firstGlyphs = g.coverage(subTable + g.getUInt16(subTable + 2));
        int setCount = g.getUInt16(subTable + 4);
        for (int i = 0; i < firstGlyphs.length; i++) {
            if (i >= setCount || g.gposWork <= 0) {
                return;
            }
            int first = firstGlyphs[i];
            if (!g.isGlyph(first)) {
                continue;
            }
            int set = subTable + g.getUInt16(subTable + 6 + 2*i);
            int count = Math.min(g.getUInt16(set), g.gposWork);
            g.gposWork -= count;
            List<Ligature> list = new ArrayList<Ligature>();
            for (int j = 0; j < count; j++) {
                int at = set + g.getUInt16(set + 2 + 2*j);
                int glyph = g.getUInt16(at);
                int componentCount = g.getUInt16(at + 2);
                if (componentCount < 2 || componentCount > MAX_LIGATURE_COMPONENTS || !g.isGlyph(glyph)) {
                    continue;
                }
                g.gposWork -= componentCount;
                int[] components = new int[componentCount - 1];
                boolean valid = true;
                for (int k = 0; k < components.length; k++) {
                    components[k] = g.getUInt16(at + 4 + 2*k);
                    if (valid && g.isGlyph(components[k])) {
                        long[] marked = mark(parts, components[k]);
                        if (marked != null) {
                            parts = marked;
                        }
                        valid = marked != null;
                    } else {
                        valid = false;
                    }
                }
                if (!valid) {
                    continue;
                }
                long[] marked = mark(glyphs, glyph);
                if (marked == null) {
                    continue;
                }
                glyphs = marked;
                list.add(new Ligature(glyph, components));
            }
            if (!list.isEmpty()) {
                long[] marked = mark(firsts, first);
                if (marked != null) {
                    firsts = marked;
                    Ligature[] earlier = lookup.get(first);
                    if (earlier != null) {
                        list.addAll(0, Arrays.asList(earlier));
                    }
                    lookup.put(first, list.toArray(new Ligature[list.size()]));
                }
            }
        }
    }

    /**
     * Returns true if a ligature can be drawn for the character: a Latin,
     * Greek, Cyrillic or Armenian letter, a digit or a sign of left to right
     * text, below the Hebrew block or among the Latin and Greek ones after
     * it.
     * The letters of the other scripts are drawn as shaping places them, and
     * a mark is placed by the GPOS table, so neither is drawn in a ligature.
     */
    static boolean isLigatable(int c) {
        return c < 0x0590 || (c >= 0x1E00 && c <= 0x1FFF);
    }

    /**
     * Returns the glyphs the text is drawn with by the font, its ligatures
     * drawn, or null when no ligature is drawn in it. A character that is
     * not drawn, as a soft hyphen, and one that is not isLigatable, ends the
     * run of glyphs a ligature is drawn of.
     */
    List<Glyph> ligated(Font font, String text) {
        boolean found = false;
        for (int i = 0; i < text.length(); ) {
            int c = text.codePointAt(i);
            i += Character.charCount(c);
            int gid = font.drawnGlyph(c);
            if (gid >= 0 && isLigatable(c) && begins(gid)) {
                found = true;
                break;
            }
        }
        if (!found) {
            return null;
        }
        Glyph[] drawn = new Glyph[text.length()];
        // A glyph that ends the run of glyphs a ligature is drawn of before
        // it: one after a character not drawn, and one of a character, or
        // after one, that is not isLigatable
        boolean[] breaks = new boolean[text.length()];
        int count = 0;
        boolean broken = false;
        for (int i = 0; i < text.length(); ) {
            int c = text.codePointAt(i);
            int start = i;
            i += Character.charCount(c);
            int gid = font.drawnGlyph(c);
            if (gid < 0) {
                broken = true;
                continue;
            }
            drawn[count] = new Glyph(gid, start, i);
            breaks[count] = broken || !isLigatable(c);
            count++;
            broken = !isLigatable(c);
        }
        boolean ligated = false;
        // Each lookup in one pass over the glyphs, a ligature written in place
        // of the glyphs it is drawn of: the glyphs taken out of the list for
        // each ligature made the text's time the square of its length, 4.6 s
        // for 700,000 characters (11 December 2026)
        for (Map<Integer, Ligature[]> lookup : lookups) {
            int w = 0;
            for (int i = 0; i < count; ) {
                Glyph g = drawn[i];
                // Most glyphs begin no ligature: the bit of the glyph, before
                // the lookup's map is looked in
                if (begins(g.gid) && isLigatable(text.codePointAt(g.start))) {
                    Ligature lig = ligatureAt(lookup.get(g.gid), drawn, breaks, count, i);
                    if (lig != null) {
                        int n = lig.components.length;
                        drawn[w] = new Glyph(lig.glyph, g.start, drawn[i + n].end);
                        breaks[w] = breaks[i];
                        w++;
                        i += n + 1;
                        ligated = true;
                        continue;
                    }
                }
                drawn[w] = g;
                breaks[w] = breaks[i];
                w++;
                i++;
            }
            count = w;
        }
        return ligated ? Arrays.asList(drawn).subList(0, count) : null;
    }

    // Returns the first of the ligatures that the glyphs from i, of the first
    // count, are drawn of: its glyphs after the first, with no break before
    // any of them; null when there is none, or no ligatures.
    private static Ligature ligatureAt(Ligature[] ligatures, Glyph[] glyphs, boolean[] breaks, int count, int i) {
        if (ligatures == null) {
            return null;
        }
        for (Ligature lig : ligatures) {
            int n = lig.components.length;
            if (i + n >= count) {
                continue;
            }
            boolean match = true;
            for (int k = 0; k < n; k++) {
                if (breaks[i + 1 + k] || glyphs[i + 1 + k].gid != lig.components[k]) {
                    match = false;
                    break;
                }
            }
            if (match) {
                return lig;
            }
        }
        return null;
    }
}   // End of Ligatures.java
