/*
 * Ligatures.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;

namespace PDFjet.NET {
// The standard ligatures of the font, fi, fl, ffi and the others its designer
// drew: the LigatureSubst lookups (type 4, and type 4 in an extension lookup,
// type 7) of the liga feature of its GSUB table. Font.SetLigatures(true)
// turns them on; off, which they are unless asked for, nothing is read and
// nothing is slower. Contextual and discretionary ligatures (calt, clig,
// dlig) are not read.
//
// The table is read when the ligatures are turned on, once, under a lock, so
// that text is measured with them from any number of threads, and within the
// same limit of work as the GPOS table, read with the same reader: GSUB has
// the script, feature and lookup lists of GPOS.
internal class Ligatures {
    // The most glyphs a ligature is read with: the ligatures of the fonts
    // PDFjet ships are of 2 to 4, and a component count of the table past it
    // is of no font.
    internal const int MAX_LIGATURE_COMPONENTS = 16;

    private readonly GPOS gsub;     // The GSUB table, read with the reader of GPOS
    private volatile bool read;     // Set last, once the table is read
    private readonly object readLock = new object();
    // The liga feature's lookups, in their order: each by the first glyph of
    // a ligature, the ligatures it begins, in the order of the font, which
    // puts the one to prefer first, ffi before ff.
    internal readonly List<Dictionary<int, Ligature[]>> lookups = new List<Dictionary<int, Ligature[]>>();
    // A bit for each glyph that begins a ligature of any lookup, so that text
    // with none of them is drawn as it is without ligatures
    private ulong[] firsts = new ulong[0];
    // A bit for each glyph a ligature is drawn with
    private ulong[] glyphs = new ulong[0];
    // A bit for each glyph after the first of a ligature, so that a text can
    // be measured a word at a time when no ligature takes in the space
    internal ulong[] parts = new ulong[0];

    // A ligature glyph and the glyphs after the first it stands for.
    internal sealed class Ligature {
        internal int glyph;
        internal int[] components;
    }

    private Ligatures(GPOS gsub) {
        this.gsub = gsub;
    }

    // Returns the ligatures of the font data, from its GSUB table, at its
    // offset and of its length, a copy of the table when the font keeps only
    // a part of its data, as a CFF font keeps its CFF table; null when the
    // font has none.
    internal static Ligatures Of(byte[] buf, FontTable gsubTable, int numGlyphs, bool copy) {
        if (gsubTable == null) {
            return null;
        }
        return new Ligatures(GPOS.Of(buf, gsubTable.offset, gsubTable.length, numGlyphs, copy));
    }

    // Reads the table, the first time it is called, and returns this.
    internal Ligatures Read() {
        if (read) {
            return this;
        }
        lock (readLock) {
            if (!read) {
                gsub.gposWork = GPOS.MAX_GPOS_WORK;
                ReadLigaFeature();
                read = true;
            }
        }
        return this;
    }

    private static bool HasBit(ulong[] bits, int i) {
        return i >= 0 && (i >> 6) < bits.Length && (bits[i >> 6] & (1UL << (i & 63))) != 0;
    }

    // Returns true if a ligature begins with the glyph.
    internal bool Begins(int gid) {
        return HasBit(firsts, gid);
    }

    // Returns true if a ligature is drawn of the glyph: it begins one, or is
    // one of the glyphs after the first.
    internal bool TakesIn(int gid) {
        return Begins(gid) || HasBit(parts, gid);
    }

    // Returns true if the glyph is drawn for a ligature.
    internal bool IsLigature(int gid) {
        return HasBit(glyphs, gid);
    }

    // Sets the bit of the glyph, and returns false, with nothing set, when
    // there is not the work left for the words it adds to the bits.
    internal bool Mark(ref ulong[] bits, int gid) {
        if ((gid >> 6) >= bits.Length) {
            if (!gsub.Grow(bits.Length, (gid >> 6) + 1, 1)) {
                return false;
            }
            Array.Resize(ref bits, (gid >> 6) + 1);
        }
        bits[gid >> 6] |= 1UL << (gid & 63);
        return true;
    }

    // Reads the lookups of the liga feature of every script's default
    // language, as the kerning reads those of kern.
    private void ReadLigaFeature() {
        GPOS g = gsub;
        if (g.end - g.start < 10) {
            return;
        }
        int featureList = g.start + g.GetUInt16(g.start + 6);
        int lookupList = g.start + g.GetUInt16(g.start + 8);
        int featureCount = g.GetUInt16(featureList);
        int lookupCount = g.GetUInt16(lookupList);
        bool[] defaults = Kerning.DefaultFeatures(g, featureCount);
        bool[] liga = new bool[lookupCount];
        for (int i = 0; i < featureCount && g.gposWork > 0; i++) {
            g.gposWork--;
            if (!defaults[i]) {
                continue;
            }
            int record = featureList + 2 + 6*i;
            if (g.GetUInt16(record) != 0x6C69 || g.GetUInt16(record + 2) != 0x6761) {    // "liga"
                continue;
            }
            int feature = featureList + g.GetUInt16(record + 4);
            int indexCount = Math.Min(g.GetUInt16(feature + 2), g.gposWork);
            g.gposWork -= indexCount;
            for (int j = 0; j < indexCount; j++) {
                int index = g.GetUInt16(feature + 4 + 2*j);
                if (index < lookupCount) {
                    liga[index] = true;
                }
            }
        }
        for (int i = 0; i < lookupCount && g.gposWork > 0; i++) {
            if (!liga[i]) {
                continue;
            }
            int lookup = lookupList + g.GetUInt16(lookupList + 2 + 2*i);
            int lookupType = g.GetUInt16(lookup);
            int subTableCount = g.GetUInt16(lookup + 4);
            Dictionary<int, Ligature[]> ligatures = new Dictionary<int, Ligature[]>();
            // A subtable the lookup names again is read once: the second time
            // it has no ligature the first did not.
            HashSet<int> offsetsRead = new HashSet<int>();
            for (int j = 0; j < subTableCount && g.gposWork > 0; j++) {
                g.gposWork--;
                int subTable = lookup + g.GetUInt16(lookup + 6 + 2*j);
                int subTableType = lookupType;
                if (subTableType == 7) {
                    // An extension lookup holds the subtable at an offset of
                    // 32 bits, read unsigned, as GPOS's extension lookups are
                    // read.
                    subTableType = g.GetUInt16(subTable + 2);
                    long extension = g.GetUInt32(subTable + 4);
                    if (extension >= g.end - subTable) {
                        continue;
                    }
                    subTable += (int) extension;
                }
                if (subTableType != 4 || offsetsRead.Contains(subTable) || g.GetUInt16(subTable) != 1) {
                    continue;
                }
                offsetsRead.Add(subTable);
                ReadLigatureSubst(subTable, ligatures);
            }
            if (ligatures.Count > 0) {
                lookups.Add(ligatures);
            }
        }
    }

    // Reads a LigatureSubst subtable, format 1, into the lookup's ligatures:
    // of each glyph of its coverage table, its ligature set, after those of
    // the earlier subtables of the lookup that cover the glyph, as a lookup
    // tries its subtables in their order until one applies: fi in one and ffi
    // in the next, both are drawn.
    private void ReadLigatureSubst(int subTable, Dictionary<int, Ligature[]> lookup) {
        GPOS g = gsub;
        int[] firstGlyphs = g.Coverage(subTable + g.GetUInt16(subTable + 2));
        int setCount = g.GetUInt16(subTable + 4);
        for (int i = 0; i < firstGlyphs.Length; i++) {
            if (i >= setCount || g.gposWork <= 0) {
                return;
            }
            int first = firstGlyphs[i];
            if (!g.IsGlyph(first)) {
                continue;
            }
            int set = subTable + g.GetUInt16(subTable + 6 + 2*i);
            int count = Math.Min(g.GetUInt16(set), g.gposWork);
            g.gposWork -= count;
            List<Ligature> list = new List<Ligature>();
            for (int j = 0; j < count; j++) {
                int at = set + g.GetUInt16(set + 2 + 2*j);
                int glyph = g.GetUInt16(at);
                int componentCount = g.GetUInt16(at + 2);
                if (componentCount < 2 || componentCount > MAX_LIGATURE_COMPONENTS || !g.IsGlyph(glyph)) {
                    continue;
                }
                g.gposWork -= componentCount;
                int[] components = new int[componentCount - 1];
                bool valid = true;
                for (int k = 0; k < components.Length; k++) {
                    components[k] = g.GetUInt16(at + 4 + 2*k);
                    valid = valid && g.IsGlyph(components[k]) && Mark(ref parts, components[k]);
                }
                if (!valid || !Mark(ref glyphs, glyph)) {
                    continue;
                }
                list.Add(new Ligature { glyph = glyph, components = components });
            }
            if (list.Count > 0 && Mark(ref firsts, first)) {
                if (lookup.TryGetValue(first, out Ligature[] earlier)) {
                    list.InsertRange(0, earlier);
                }
                lookup[first] = list.ToArray();
            }
        }
    }
}

// A glyph drawn and the characters it is drawn for, those of the text from
// start to end, in UTF-16 chars; more than one character for a ligature.
internal struct LigatedGlyph {
    internal int gid;
    internal int start;
    internal int end;
    internal bool ligature;     // Drawn for more than one character
}
}   // End of namespace PDFjet.NET
