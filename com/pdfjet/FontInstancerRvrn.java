/*
 * FontInstancerRvrn.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.TreeSet;

/**
 * The rvrn feature of a variable font, its required variation alternates:
 * glyphs that the font swaps for others at some values of its axes, with the
 * FeatureVariations of its GSUB table, where the outlines alone cannot make
 * the change. Fraunces draws its "wonky" h, m, n and s by default and swaps
 * them for upright ones when WONK is off, and at its smallest optical sizes.
 * A shaper applies rvrn at the font's coordinates before any other feature;
 * an instance, which has no coordinates, has it applied once: its cmap maps
 * each character to the glyph rvrn swaps in, so that PDFjet draws, kerns and
 * joins in ligatures the glyph a browser draws. OpenType 1.9, GSUB:
 * FeatureVariations, ConditionSet, FeatureTableSubstitution; rvrn in the
 * feature registry. As src/varrvrn.go.
 */
final class FontInstancerRvrn {
    private FontInstancerRvrn() {
    }

    // The cmap of the instance, when the font's rvrn feature swaps glyphs at
    // the coordinates, normalized after avar in the order of the fvar axes;
    // null when it swaps none and the font's cmap stays as it is. A font
    // whose GSUB or cmap cannot be read keeps its cmap too: rvrn is a
    // refinement, never a reason to refuse the font.
    static byte[] cmap(FontInstancer.Shape shape, double[] coords) {
        FontInstancer.Sfnt gsub = shape.table("GSUB");
        FontInstancer.Sfnt table = shape.table("cmap");
        FontInstancer.Sfnt maxp = shape.table("maxp");
        if (gsub == null || table == null || maxp == null) {
            return null;
        }
        try {
            Map<Integer, Integer> swap = substitutions(gsub, coords, (int) maxp.u16(4));
            if (swap.isEmpty()) {
                return null;
            }
            List<int[]> mapped = readUnicodeCmap(table);
            boolean changed = false;
            for (int[] m : mapped) {
                Integer to = swap.get(m[1]);
                if (to != null) {
                    m[1] = to;
                    changed = true;
                }
            }
            return changed ? writeUnicodeCmap(mapped) : null;
        } catch (IOException e) {
            return null;
        }
    }

    // The work the rvrn feature may take, per byte of the GSUB table, past a
    // floor: the conditions checked, the glyphs looked up and the glyphs of
    // the coverages read. Fraunces takes a few thousand; a GSUB made to take
    // more, as one with thousands of lookups that each pass over every
    // glyph, has its rvrn left out, and the font is kept as it is. As Go.
    private static final long WORK_PER_BYTE = 16;
    private static final long WORK_FLOOR = 1 << 20;

    // The work left to the rvrn feature
    static final class Work {
        private long left;

        Work(long left) {
            this.left = left;
        }

        void spend(long n) throws IOException {
            left -= n;
            if (left < 0) {
                throw FontInstancer.bad("a GSUB table whose rvrn takes more work than its size allows");
            }
        }
    }

    // The glyphs the rvrn feature swaps at the coordinates. The first
    // FeatureVariation record whose conditions the coordinates meet replaces
    // the lookups of the features it names; the lookups of each rvrn feature
    // then apply in the order of the lookup list, each to the glyphs the ones
    // before it left. Only single substitutions are applied, which are what
    // rvrn holds.
    static Map<Integer, Integer> substitutions(FontInstancer.Sfnt gsub, double[] coords, int numGlyphs)
            throws IOException {
        Map<Integer, Integer> swap = new TreeMap<>();
        if (gsub.u16(0) != 1) {
            return swap;
        }
        Work work = new Work(WORK_PER_BYTE*gsub.length + WORK_FLOOR);
        long featureList = gsub.u16(6);
        long lookupList = gsub.u16(8);
        // The rvrn features, by their index in the feature list, with the
        // offsets of their feature tables
        Map<Integer, Long> features = new TreeMap<>();
        long count = gsub.u16(featureList);
        for (int i = 0; i < count; i++) {
            long record = featureList + 2 + 6*i;
            if (gsub.u8(record) == 'r' && gsub.u8(record + 1) == 'v'
                    && gsub.u8(record + 2) == 'r' && gsub.u8(record + 3) == 'n') {
                features.put(i, featureList + gsub.u16(record + 4));
            }
        }
        if (features.isEmpty()) {
            return swap;
        }
        if (gsub.u16(2) >= 1) {
            long variations = gsub.u32(10);
            if (variations != 0) {
                for (Map.Entry<Integer, Long> e : matchedFeatureTables(gsub, variations, coords, work).entrySet()) {
                    if (features.containsKey(e.getKey())) {
                        features.put(e.getKey(), e.getValue());
                    }
                }
            }
        }
        TreeSet<Integer> lookups = new TreeSet<>();
        for (long at : features.values()) {
            long n = gsub.u16(at + 2);
            for (int j = 0; j < n; j++) {
                lookups.add((int) gsub.u16(at + 4 + 2*j));
            }
        }
        for (int index : lookups) {
            if (index >= gsub.u16(lookupList)) {
                throw FontInstancer.bad("a lookup index past the GSUB lookup list");
            }
            applySingleLookup(gsub, lookupList + gsub.u16(lookupList + 2 + 2*index), numGlyphs, swap, work);
        }
        swap.entrySet().removeIf(e -> e.getKey().equals(e.getValue()));
        return swap;
    }

    // Of the first FeatureVariation record whose condition set the
    // coordinates meet, the offsets in GSUB of the feature tables that
    // replace the features of the feature list, by their index; none when no
    // record matches.
    static Map<Integer, Long> matchedFeatureTables(FontInstancer.Sfnt gsub, long variations, double[] coords,
            Work work) throws IOException {
        Map<Integer, Long> tables = new TreeMap<>();
        if (gsub.u16(variations) != 1) {
            return tables;
        }
        long records = gsub.u32(variations + 4);
        for (long i = 0; i < records; i++) {
            long record = variations + 8 + 8*i;
            long conditionSet = gsub.u32(record);
            if (conditionSet != 0 && !conditionsMet(gsub, variations + conditionSet, coords, work)) {
                continue;
            }
            long substitution = gsub.u32(record + 4);
            if (substitution != 0) {
                long at = variations + substitution;
                long n = gsub.u16(at + 4);
                for (int j = 0; j < n; j++) {
                    tables.put((int) gsub.u16(at + 6 + 6*j), at + gsub.u32(at + 8 + 6*j));
                }
            }
            return tables;
        }
        return tables;
    }

    // Whether the coordinates meet each condition of the set: a value of its
    // axis in its range, bounds included. A condition of a format other than
    // 1, the only one OpenType defines, or of an axis the font has not, is
    // not met, as the specification asks.
    static boolean conditionsMet(FontInstancer.Sfnt gsub, long set, double[] coords, Work work)
            throws IOException {
        long n = gsub.u16(set);
        for (int i = 0; i < n; i++) {
            work.spend(1);
            long at = set + gsub.u32(set + 2 + 4*i);
            if (gsub.u16(at) != 1) {
                return false;
            }
            long axis = gsub.u16(at + 2);
            if (axis >= coords.length) {
                return false;
            }
            double v = coords[(int) axis];
            if (v < gsub.f2dot14(at + 4) || v > gsub.f2dot14(at + 6)) {
                return false;
            }
        }
        return true;
    }

    // Applies a lookup of single substitutions, of type 1 or of type 7 that
    // extends one, to the glyphs: a glyph already swapped is looked up as the
    // glyph it became, and the first subtable that covers it swaps it. A
    // subtable of another type is passed over, and a substitute past the
    // glyphs of the font is not taken.
    static void applySingleLookup(FontInstancer.Sfnt gsub, long lookup, int numGlyphs,
            Map<Integer, Integer> swap, Work work) throws IOException {
        long lookupType = gsub.u16(lookup);
        List<Map<Integer, Integer>> subtables = new ArrayList<>();
        long n = gsub.u16(lookup + 4);
        for (int i = 0; i < n; i++) {
            long at = lookup + gsub.u16(lookup + 6 + 2*i);
            long kind = lookupType;
            if (kind == 7) {
                if (gsub.u16(at) != 1) {
                    continue;
                }
                kind = gsub.u16(at + 2);
                at += gsub.u32(at + 4);
            }
            if (kind == 1) {
                subtables.add(singleSubstitutions(gsub, at, work));
            }
        }
        if (subtables.isEmpty()) {
            return;
        }
        work.spend((long) numGlyphs * subtables.size()); // each glyph is looked up in each subtable
        for (int from = 0; from < numGlyphs; from++) {
            int now = swap.getOrDefault(from, from);
            for (Map<Integer, Integer> subst : subtables) {
                Integer to = subst.get(now);
                if (to != null) {
                    if (to < numGlyphs) {
                        swap.put(from, to);
                    }
                    break;
                }
            }
        }
    }

    // The glyphs a single substitution subtable, of format 1 or 2, swaps
    static Map<Integer, Integer> singleSubstitutions(FontInstancer.Sfnt gsub, long at, Work work)
            throws IOException {
        long format = gsub.u16(at);
        List<Integer> covered = coverageGlyphs(gsub, at + gsub.u16(at + 2));
        work.spend(covered.size() + 1);
        Map<Integer, Integer> subst = new HashMap<>();
        if (format == 1) {
            long delta = gsub.i16(at + 4);
            for (int gid : covered) {
                subst.put(gid, (int) ((gid + delta) & 0xFFFF));
            }
        } else if (format == 2) {
            long n = gsub.u16(at + 4);
            for (int i = 0; i < covered.size() && i < n; i++) {
                subst.put(covered.get(i), (int) gsub.u16(at + 6 + 2*i));
            }
        }
        return subst;
    }

    // The glyphs of a coverage table, in the order of their coverage indexes
    static List<Integer> coverageGlyphs(FontInstancer.Sfnt gsub, long at) throws IOException {
        List<Integer> glyphs = new ArrayList<>();
        long n = gsub.u16(at + 2);
        long format = gsub.u16(at);
        if (format == 1) {
            for (int i = 0; i < n; i++) {
                glyphs.add((int) gsub.u16(at + 4 + 2*i));
            }
        } else if (format == 2) {
            for (int i = 0; i < n; i++) {
                long record = at + 4 + 6*i;
                int start = (int) gsub.u16(record);
                int end = (int) gsub.u16(record + 2);
                if (end < start || glyphs.size() + end - start + 1 > 0x10000) {
                    throw FontInstancer.bad("a coverage range out of order");
                }
                for (int gid = start; gid <= end; gid++) {
                    glyphs.add(gid);
                }
            }
        }
        return glyphs;
    }

    // The characters the font maps and their glyphs, by character, from its
    // Unicode subtable of format 12 (platform 3, encoding 10, or platform 0,
    // encoding 4 or 6), else of format 4 (platform 3, encoding 1, or
    // platform 0, encoding 3): the ones PDFjet reads. Each is {char, glyph}.
    // As PDFjet's font reader, a group or a segment maps only the characters
    // past those of the ones before it: the first wins, and no font is read
    // for longer than its characters take, as one whose groups each cover
    // all of Unicode would be.
    static List<int[]> readUnicodeCmap(FontInstancer.Sfnt cmap) throws IOException {
        long n = cmap.u16(2);
        long format12 = -1;
        long format4 = -1;
        for (int i = 0; i < n; i++) {
            long record = 4 + 8*i;
            long platform = cmap.u16(record);
            long encoding = cmap.u16(record + 2);
            long offset = cmap.u32(record + 4);
            boolean full = (platform == 3 && encoding == 10) || (platform == 0 && (encoding == 4 || encoding == 6));
            boolean bmp = (platform == 3 && encoding == 1) || (platform == 0 && encoding == 3);
            if (full && format12 == -1 && cmap.u16(offset) == 12) {
                format12 = offset;
            } else if (bmp && format4 == -1 && cmap.u16(offset) == 4) {
                format4 = offset;
            }
        }
        TreeMap<Integer, Integer> mapped = new TreeMap<>();
        if (format12 != -1) {
            long groups = cmap.u32(format12 + 12);
            long next = 0;
            for (long i = 0; i < groups; i++) {
                long record = format12 + 16 + 12*i;
                long start = cmap.u32(record);
                long end = cmap.u32(record + 4);
                long gid = cmap.u32(record + 8);
                if (end < start || end > 0x10FFFF) {
                    throw FontInstancer.bad("a cmap group out of order");
                }
                for (long c = Math.max(start, next); c <= end; c++) {
                    mapped.put((int) c, (int) (gid + c - start));
                }
                next = Math.max(next, end + 1);
            }
        } else if (format4 != -1) {
            int segCount = (int) cmap.u16(format4 + 6) / 2;
            long ends = format4 + 14;
            long starts = ends + 2*segCount + 2;
            long deltas = starts + 2*segCount;
            long ranges = deltas + 2*segCount;
            int next = 0;
            for (int i = 0; i < segCount; i++) {
                int start = (int) cmap.u16(starts + 2*i);
                int end = (int) cmap.u16(ends + 2*i);
                long delta = cmap.u16(deltas + 2*i);
                long rangeOffset = cmap.u16(ranges + 2*i);
                for (int c = Math.max(start, next); c <= end && c != 0xFFFF; c++) {
                    long gid = 0;
                    if (rangeOffset == 0) {
                        gid = (c + delta) & 0xFFFF;
                    } else {
                        long g = cmap.u16(ranges + 2*i + rangeOffset + 2*(c - start));
                        if (g != 0) {
                            gid = (g + delta) & 0xFFFF;
                        }
                    }
                    if (gid != 0) {
                        mapped.put(c, (int) gid);
                    }
                }
                next = Math.max(next, end + 1);
            }
        } else {
            throw FontInstancer.bad("no Unicode cmap subtable");
        }
        List<int[]> list = new ArrayList<>(mapped.size());
        for (Map.Entry<Integer, Integer> e : mapped.entrySet()) {
            list.add(new int[] {e.getKey(), e.getValue()});
        }
        return list;
    }

    // A cmap table of the characters, in order, and their glyphs: a format 4
    // subtable of the characters of the Basic Multilingual Plane (platform 3,
    // encoding 1) and a format 12 subtable of all (platform 3, encoding 10).
    // A format 4 subtable larger than its 16-bit length allows is left out;
    // PDFjet reads the format 12 one alone too.
    static byte[] writeUnicodeCmap(List<int[]> mapped) {
        // The runs of characters whose glyphs follow one another: start, end, glyph
        List<int[]> runs = new ArrayList<>();
        for (int[] m : mapped) {
            int[] last = runs.isEmpty() ? null : runs.get(runs.size() - 1);
            if (last != null && last[1] == m[0] - 1 && last[2] + m[0] - last[0] == m[1]) {
                last[1] = m[0];
            } else {
                runs.add(new int[] {m[0], m[0], m[1]});
            }
        }
        List<int[]> bmp = new ArrayList<>();
        for (int[] r : runs) {
            if (r[0] > 0xFFFE) {
                break;
            }
            bmp.add(new int[] {r[0], Math.min(r[1], 0xFFFE), r[2]});
        }
        bmp.add(new int[] {0xFFFF, 0xFFFF, 0}); // The segment that ends the subtable
        int segCount = bmp.size();
        ByteArrayOutputStream format4 = null;
        int length = 16 + 8*segCount;
        if (length <= 0xFFFF) {
            format4 = new ByteArrayOutputStream();
            int entrySelector = 0;
            while (1 << (entrySelector + 1) <= segCount) {
                entrySelector++;
            }
            int searchRange = 2 << entrySelector;
            u16(format4, 4);
            u16(format4, length);
            u16(format4, 0); // language
            u16(format4, 2*segCount);
            u16(format4, searchRange);
            u16(format4, entrySelector);
            u16(format4, 2*segCount - searchRange);
            for (int[] r : bmp) {
                u16(format4, r[1]);
            }
            u16(format4, 0); // reservedPad
            for (int[] r : bmp) {
                u16(format4, r[0]);
            }
            for (int[] r : bmp) {
                u16(format4, r[0] == 0xFFFF ? 1 : (r[2] - r[0]) & 0xFFFF); // 0xFFFF maps to glyph 0
            }
            for (int i = 0; i < segCount; i++) {
                u16(format4, 0); // idRangeOffset
            }
        }
        ByteArrayOutputStream format12 = new ByteArrayOutputStream();
        u16(format12, 12);
        u16(format12, 0);
        u32(format12, 16 + 12*runs.size());
        u32(format12, 0); // language
        u32(format12, runs.size());
        for (int[] r : runs) {
            u32(format12, r[0]);
            u32(format12, r[1]);
            u32(format12, r[2]);
        }
        int subtables = format4 != null ? 2 : 1;
        ByteArrayOutputStream cmap = new ByteArrayOutputStream();
        u16(cmap, 0);
        u16(cmap, subtables);
        int offset = 4 + 8*subtables;
        if (format4 != null) {
            u16(cmap, 3);
            u16(cmap, 1);
            u32(cmap, offset);
            offset += format4.size();
        }
        u16(cmap, 3);
        u16(cmap, 10);
        u32(cmap, offset);
        if (format4 != null) {
            cmap.write(format4.toByteArray(), 0, format4.size());
        }
        cmap.write(format12.toByteArray(), 0, format12.size());
        return cmap.toByteArray();
    }

    private static void u16(ByteArrayOutputStream out, int v) {
        out.write(v >> 8);
        out.write(v);
    }

    private static void u32(ByteArrayOutputStream out, int v) {
        u16(out, v >>> 16);
        u16(out, v & 0xFFFF);
    }
}
