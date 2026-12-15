/*
 * FontInstancerRvrn.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.IO;

namespace PDFjet.NET {
/// <summary>
/// The rvrn feature of a variable font, its required variation alternates:
/// glyphs that the font swaps for others at some values of its axes, with
/// the FeatureVariations of its GSUB table, where the outlines alone cannot
/// make the change. Fraunces draws its "wonky" h, m, n and s by default and
/// swaps them for upright ones when WONK is off, and at its smallest
/// optical sizes. A shaper applies rvrn at the font's coordinates before
/// any other feature; an instance, which has no coordinates, has it applied
/// once: its cmap maps each character to the glyph rvrn swaps in, so that
/// PDFjet draws, kerns and joins in ligatures the glyph a browser draws.
/// OpenType 1.9, GSUB: FeatureVariations, ConditionSet,
/// FeatureTableSubstitution; rvrn in the feature registry. As
/// src/varrvrn.go.
/// </summary>
internal sealed partial class FontInstancer {

    // The cmap of the instance, when the font's rvrn feature swaps glyphs at
    // its coordinates; null when it swaps none and the font's cmap stays as
    // it is. A font whose GSUB or cmap cannot be read keeps its cmap too:
    // rvrn is a refinement, never a reason to refuse the font.
    private byte[] RvrnCmap() {
        Sfnt gsub = shape.Table("GSUB");
        Sfnt table = shape.Table("cmap");
        Sfnt maxp = shape.Table("maxp");
        if (gsub.IsNull() || table.IsNull() || maxp.IsNull()) {
            return null;
        }
        try {
            SortedDictionary<int, int> swap = RvrnSubstitutions(gsub, coords, (int) maxp.U16(4));
            if (swap.Count == 0) {
                return null;
            }
            List<int[]> mapped = ReadUnicodeCmap(table);
            bool changed = false;
            foreach (int[] m in mapped) {
                int to;
                if (swap.TryGetValue(m[1], out to)) {
                    m[1] = to;
                    changed = true;
                }
            }
            return changed ? WriteUnicodeCmap(mapped) : null;
        } catch (InvalidDataException) {
            return null;
        }
    }

    // The work the rvrn feature may take, per byte of the GSUB table, past a
    // floor: the conditions checked, the glyphs looked up and the glyphs of
    // the coverages read. Fraunces takes a few thousand; a GSUB made to take
    // more, as one with thousands of lookups that each pass over every
    // glyph, has its rvrn left out, and the font is kept as it is. As Go.
    private const long RVRN_WORK_PER_BYTE = 16;
    private const long RVRN_WORK_FLOOR = 1 << 20;

    // The work left to the rvrn feature
    internal sealed class RvrnWork {
        private long left;

        internal RvrnWork(long left) {
            this.left = left;
        }

        internal void Spend(long n) {
            left -= n;
            if (left < 0) {
                throw Bad("a GSUB table whose rvrn takes more work than its size allows");
            }
        }
    }

    // The glyphs the rvrn feature swaps at the coordinates, normalized after
    // avar in the order of the fvar axes. The first FeatureVariation record
    // whose conditions the coordinates meet replaces the lookups of the
    // features it names; the lookups of each rvrn feature then apply in the
    // order of the lookup list, each to the glyphs the ones before it left.
    // Only single substitutions are applied, which are what rvrn holds.
    internal static SortedDictionary<int, int> RvrnSubstitutions(Sfnt gsub, double[] coords, int numGlyphs) {
        SortedDictionary<int, int> swap = new SortedDictionary<int, int>();
        if (gsub.U16(0) != 1) {
            return swap;
        }
        RvrnWork work = new RvrnWork(RVRN_WORK_PER_BYTE*gsub.length + RVRN_WORK_FLOOR);
        long featureList = gsub.U16(6);
        long lookupList = gsub.U16(8);
        // The rvrn features, by their index in the feature list, with the
        // offsets of their feature tables
        SortedDictionary<int, long> features = new SortedDictionary<int, long>();
        long count = gsub.U16(featureList);
        for (int i = 0; i < count; i++) {
            long record = featureList + 2 + 6*i;
            if (gsub.Tag(record) == "rvrn") {
                features[i] = featureList + gsub.U16(record + 4);
            }
        }
        if (features.Count == 0) {
            return swap;
        }
        if (gsub.U16(2) >= 1) {
            long variations = gsub.U32(10);
            if (variations != 0) {
                foreach (KeyValuePair<int, long> e in MatchedFeatureTables(gsub, variations, coords, work)) {
                    if (features.ContainsKey(e.Key)) {
                        features[e.Key] = e.Value;
                    }
                }
            }
        }
        SortedSet<int> lookups = new SortedSet<int>();
        foreach (long at in features.Values) {
            long n = gsub.U16(at + 2);
            for (int j = 0; j < n; j++) {
                lookups.Add((int) gsub.U16(at + 4 + 2*j));
            }
        }
        foreach (int index in lookups) {
            if (index >= gsub.U16(lookupList)) {
                throw Bad("a lookup index past the GSUB lookup list");
            }
            ApplySingleLookup(gsub, lookupList + gsub.U16(lookupList + 2 + 2*index), numGlyphs, swap, work);
        }
        List<int> same = new List<int>();
        foreach (KeyValuePair<int, int> e in swap) {
            if (e.Key == e.Value) {
                same.Add(e.Key);
            }
        }
        foreach (int gid in same) {
            swap.Remove(gid);
        }
        return swap;
    }

    // Of the first FeatureVariation record whose condition set the
    // coordinates meet, the offsets in GSUB of the feature tables that
    // replace the features of the feature list, by their index; none when no
    // record matches.
    private static SortedDictionary<int, long> MatchedFeatureTables(Sfnt gsub, long variations, double[] coords,
            RvrnWork work) {
        SortedDictionary<int, long> tables = new SortedDictionary<int, long>();
        if (gsub.U16(variations) != 1) {
            return tables;
        }
        long records = gsub.U32(variations + 4);
        for (long i = 0; i < records; i++) {
            long record = variations + 8 + 8*i;
            long conditionSet = gsub.U32(record);
            if (conditionSet != 0 && !ConditionsMet(gsub, variations + conditionSet, coords, work)) {
                continue;
            }
            long substitution = gsub.U32(record + 4);
            if (substitution != 0) {
                long at = variations + substitution;
                long n = gsub.U16(at + 4);
                for (int j = 0; j < n; j++) {
                    tables[(int) gsub.U16(at + 6 + 6*j)] = at + gsub.U32(at + 8 + 6*j);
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
    private static bool ConditionsMet(Sfnt gsub, long set, double[] coords, RvrnWork work) {
        long n = gsub.U16(set);
        for (int i = 0; i < n; i++) {
            work.Spend(1);
            long at = set + gsub.U32(set + 2 + 4*i);
            if (gsub.U16(at) != 1) {
                return false;
            }
            long axis = gsub.U16(at + 2);
            if (axis >= coords.Length) {
                return false;
            }
            double v = coords[axis];
            if (v < gsub.F2Dot14(at + 4) || v > gsub.F2Dot14(at + 6)) {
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
    private static void ApplySingleLookup(Sfnt gsub, long lookup, int numGlyphs, SortedDictionary<int, int> swap,
            RvrnWork work) {
        long lookupType = gsub.U16(lookup);
        List<Dictionary<int, int>> subtables = new List<Dictionary<int, int>>();
        long n = gsub.U16(lookup + 4);
        for (int i = 0; i < n; i++) {
            long at = lookup + gsub.U16(lookup + 6 + 2*i);
            long kind = lookupType;
            if (kind == 7) {
                if (gsub.U16(at) != 1) {
                    continue;
                }
                kind = gsub.U16(at + 2);
                at += gsub.U32(at + 4);
            }
            if (kind == 1) {
                subtables.Add(SingleSubstitutions(gsub, at, work));
            }
        }
        if (subtables.Count == 0) {
            return;
        }
        work.Spend((long) numGlyphs * subtables.Count); // each glyph is looked up in each subtable
        for (int from = 0; from < numGlyphs; from++) {
            int now;
            if (!swap.TryGetValue(from, out now)) {
                now = from;
            }
            foreach (Dictionary<int, int> subst in subtables) {
                int to;
                if (subst.TryGetValue(now, out to)) {
                    if (to < numGlyphs) {
                        swap[from] = to;
                    }
                    break;
                }
            }
        }
    }

    // The glyphs a single substitution subtable, of format 1 or 2, swaps
    private static Dictionary<int, int> SingleSubstitutions(Sfnt gsub, long at, RvrnWork work) {
        long format = gsub.U16(at);
        List<int> covered = CoverageGlyphs(gsub, at + gsub.U16(at + 2));
        work.Spend(covered.Count + 1);
        Dictionary<int, int> subst = new Dictionary<int, int>();
        if (format == 1) {
            long delta = gsub.I16(at + 4);
            foreach (int gid in covered) {
                subst[gid] = (int) ((gid + delta) & 0xFFFF);
            }
        } else if (format == 2) {
            long n = gsub.U16(at + 4);
            for (int i = 0; i < covered.Count && i < n; i++) {
                subst[covered[i]] = (int) gsub.U16(at + 6 + 2*i);
            }
        }
        return subst;
    }

    // The glyphs of a coverage table, in the order of their coverage indexes
    private static List<int> CoverageGlyphs(Sfnt gsub, long at) {
        List<int> glyphs = new List<int>();
        long n = gsub.U16(at + 2);
        long format = gsub.U16(at);
        if (format == 1) {
            for (int i = 0; i < n; i++) {
                glyphs.Add((int) gsub.U16(at + 4 + 2*i));
            }
        } else if (format == 2) {
            for (int i = 0; i < n; i++) {
                long record = at + 4 + 6*i;
                int start = (int) gsub.U16(record);
                int end = (int) gsub.U16(record + 2);
                if (end < start || glyphs.Count + end - start + 1 > 0x10000) {
                    throw Bad("a coverage range out of order");
                }
                for (int gid = start; gid <= end; gid++) {
                    glyphs.Add(gid);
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
    internal static List<int[]> ReadUnicodeCmap(Sfnt cmap) {
        long n = cmap.U16(2);
        long format12 = -1;
        long format4 = -1;
        for (int i = 0; i < n; i++) {
            long record = 4 + 8*i;
            long platform = cmap.U16(record);
            long encoding = cmap.U16(record + 2);
            long offset = cmap.U32(record + 4);
            bool full = (platform == 3 && encoding == 10) || (platform == 0 && (encoding == 4 || encoding == 6));
            bool bmp = (platform == 3 && encoding == 1) || (platform == 0 && encoding == 3);
            if (full && format12 == -1 && cmap.U16(offset) == 12) {
                format12 = offset;
            } else if (bmp && format4 == -1 && cmap.U16(offset) == 4) {
                format4 = offset;
            }
        }
        // A hash map, sorted once at the end, as a tree of a million
        // characters, all of Unicode, is slow to fill
        Dictionary<int, int> mapped = new Dictionary<int, int>();
        if (format12 != -1) {
            long groups = cmap.U32(format12 + 12);
            long next = 0;
            for (long i = 0; i < groups; i++) {
                long record = format12 + 16 + 12*i;
                long start = cmap.U32(record);
                long end = cmap.U32(record + 4);
                long gid = cmap.U32(record + 8);
                if (end < start || end > 0x10FFFF) {
                    throw Bad("a cmap group out of order");
                }
                for (long c = Math.Max(start, next); c <= end; c++) {
                    mapped[(int) c] = (int) (gid + c - start);
                }
                next = Math.Max(next, end + 1);
            }
        } else if (format4 != -1) {
            int segCount = (int) cmap.U16(format4 + 6) / 2;
            long ends = format4 + 14;
            long starts = ends + 2*segCount + 2;
            long deltas = starts + 2*segCount;
            long ranges = deltas + 2*segCount;
            int next = 0;
            for (int i = 0; i < segCount; i++) {
                int start = (int) cmap.U16(starts + 2*i);
                int end = (int) cmap.U16(ends + 2*i);
                long delta = cmap.U16(deltas + 2*i);
                long rangeOffset = cmap.U16(ranges + 2*i);
                for (int c = Math.Max(start, next); c <= end && c != 0xFFFF; c++) {
                    long gid = 0;
                    if (rangeOffset == 0) {
                        gid = (c + delta) & 0xFFFF;
                    } else {
                        long g = cmap.U16(ranges + 2*i + rangeOffset + 2*(c - start));
                        if (g != 0) {
                            gid = (g + delta) & 0xFFFF;
                        }
                    }
                    if (gid != 0) {
                        mapped[c] = (int) gid;
                    }
                }
                next = Math.Max(next, end + 1);
            }
        } else {
            throw Bad("no Unicode cmap subtable");
        }
        List<int[]> list = new List<int[]>(mapped.Count);
        foreach (KeyValuePair<int, int> e in mapped) {
            list.Add(new int[] {e.Key, e.Value});
        }
        list.Sort((a, b) => a[0].CompareTo(b[0]));
        return list;
    }

    // A cmap table of the characters, in order, and their glyphs: a format 4
    // subtable of the characters of the Basic Multilingual Plane (platform
    // 3, encoding 1) and a format 12 subtable of all (platform 3, encoding
    // 10). A format 4 subtable larger than its 16-bit length allows is left
    // out; PDFjet reads the format 12 one alone too.
    private static byte[] WriteUnicodeCmap(List<int[]> mapped) {
        // The runs of characters whose glyphs follow one another: start, end, glyph
        List<int[]> runs = new List<int[]>();
        foreach (int[] m in mapped) {
            int[] last = runs.Count == 0 ? null : runs[runs.Count - 1];
            if (last != null && last[1] == m[0] - 1 && last[2] + m[0] - last[0] == m[1]) {
                last[1] = m[0];
            } else {
                runs.Add(new int[] {m[0], m[0], m[1]});
            }
        }
        List<int[]> bmp = new List<int[]>();
        foreach (int[] r in runs) {
            if (r[0] > 0xFFFE) {
                break;
            }
            bmp.Add(new int[] {r[0], Math.Min(r[1], 0xFFFE), r[2]});
        }
        bmp.Add(new int[] {0xFFFF, 0xFFFF, 0}); // The segment that ends the subtable
        int segCount = bmp.Count;
        MemoryStream format4 = null;
        int length = 16 + 8*segCount;
        if (length <= 0xFFFF) {
            format4 = new MemoryStream();
            int entrySelector = 0;
            while (1 << (entrySelector + 1) <= segCount) {
                entrySelector++;
            }
            int searchRange = 2 << entrySelector;
            CmapU16(format4, 4);
            CmapU16(format4, length);
            CmapU16(format4, 0); // language
            CmapU16(format4, 2*segCount);
            CmapU16(format4, searchRange);
            CmapU16(format4, entrySelector);
            CmapU16(format4, 2*segCount - searchRange);
            foreach (int[] r in bmp) {
                CmapU16(format4, r[1]);
            }
            CmapU16(format4, 0); // reservedPad
            foreach (int[] r in bmp) {
                CmapU16(format4, r[0]);
            }
            foreach (int[] r in bmp) {
                CmapU16(format4, r[0] == 0xFFFF ? 1 : (r[2] - r[0]) & 0xFFFF); // 0xFFFF maps to glyph 0
            }
            for (int i = 0; i < segCount; i++) {
                CmapU16(format4, 0); // idRangeOffset
            }
        }
        MemoryStream format12 = new MemoryStream();
        CmapU16(format12, 12);
        CmapU16(format12, 0);
        CmapU32(format12, 16 + 12*runs.Count);
        CmapU32(format12, 0); // language
        CmapU32(format12, runs.Count);
        foreach (int[] r in runs) {
            CmapU32(format12, r[0]);
            CmapU32(format12, r[1]);
            CmapU32(format12, r[2]);
        }
        int subtables = format4 != null ? 2 : 1;
        MemoryStream cmap = new MemoryStream();
        CmapU16(cmap, 0);
        CmapU16(cmap, subtables);
        int offset = 4 + 8*subtables;
        if (format4 != null) {
            CmapU16(cmap, 3);
            CmapU16(cmap, 1);
            CmapU32(cmap, offset);
            offset += (int) format4.Length;
        }
        CmapU16(cmap, 3);
        CmapU16(cmap, 10);
        CmapU32(cmap, offset);
        if (format4 != null) {
            format4.WriteTo(cmap);
        }
        format12.WriteTo(cmap);
        return cmap.ToArray();
    }

    private static void CmapU16(MemoryStream s, int v) {
        s.WriteByte((byte) (v >> 8));
        s.WriteByte((byte) v);
    }

    private static void CmapU32(MemoryStream s, int v) {
        CmapU16(s, (int) ((uint) v >> 16));
        CmapU16(s, v & 0xFFFF);
    }
}
}
