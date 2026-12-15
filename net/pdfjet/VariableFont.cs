/*
 * VariableFont.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.IO;

namespace PDFjet.NET {
/// <summary>
/// A variable font, a .ttf or a .otf, read once, whose instances are made for
/// the axis values asked and kept, up to 4 MB of them, so that a program that makes
/// many documents makes each weight once:
/// <code>
/// VariableFont plex = new VariableFont(File.ReadAllBytes("IBMPlexSans[wdth,wght].ttf"));
/// Font font = plex.NewFont(pdf, new Dictionary&lt;string, float&gt; {{"wght", 350f}});
/// </code>
/// An instance is the same as InstanceFont makes: see it for the axis values
/// and for what an instance is. The instance used least recently is let go
/// when keeping a new one would pass 4 MB, and one larger than 4 MB alone is
/// made and not kept; SetCacheSize sets another size. A VariableFont can be
/// used by many threads at once.
/// </summary>
public sealed class VariableFont {
    // How many bytes of instances a VariableFont keeps unless SetCacheSize
    // sets another size: 4 MB, a dozen instances of IBM Plex Sans, of about
    // 320 KB each
    internal const int CACHE_BYTES = 4 << 20;

    private readonly FontInstancer.Shape shape;     // The tables and the glyphs, read once
    private readonly FontInstancer.Points points;
    private readonly object cacheLock = new object();
    // The instances kept, by the values of the font's axes, in the order of
    // its fvar table, each in its range: the one used most recently last
    private readonly List<KeyValuePair<string, byte[]>> cache = new List<KeyValuePair<string, byte[]>>();
    private int cached;     // Their bytes
    private int limit = CACHE_BYTES;    // The most bytes kept

    /// <summary>
    /// Returns a static font made from a variable font at the axis values given
    /// by their tags, such as {"wght", 350} for a weight between Light and
    /// Regular, or {"wght", 350} and {"wdth", 87.5}: a static .ttf from a
    /// variable TrueType font, a .ttf with an fvar and a gvar table, and a
    /// static .otf from a variable font of CFF2 outlines, a variable .otf, such
    /// as Source Serif 4. An axis not given keeps its default value, and a
    /// value outside an axis's range is taken as the nearest end of it, as in
    /// CSS. The result is an ordinary font file for new Font(pdf, instance).
    /// The outlines, the advance widths, the GPOS kerning and mark positions
    /// and the metrics of the MVAR table are those of the instance, and its
    /// characters map to the glyphs the font's rvrn feature swaps in at the
    /// values, as Fraunces' upright h, m, n and s with WONK 0; the
    /// PostScript name names it, as IBMPlexSansRoman_350wght, so two instances
    /// of one font are two fonts in the PDF. Hinting is left out, as viewers
    /// draw a PDF's text at any size. Making an instance takes a millisecond
    /// or two: a program that uses one many times keeps the bytes, or uses a
    /// VariableFont.
    /// </summary>
    /// <param name="fontFile">the bytes of the variable font file.</param>
    /// <param name="axes">the values of the axes by their tags; null for the defaults.</param>
    /// <returns>the bytes of the static font.</returns>
    /// <exception cref="InvalidDataException">the font is not a variable font, or not valid.</exception>
    /// <exception cref="NotSupportedException">the font has an avar table of version 2.</exception>
    /// <exception cref="ArgumentException">the font has no axis of a tag given, or a value is not a number.</exception>
    public static byte[] InstanceFont(byte[] fontFile, IDictionary<string, float> axes) {
        FontInstancer.Points points;
        FontInstancer.Shape shape = FontInstancer.Parse(fontFile, out points);
        // Used once: the instance moves the font's own points
        return new FontInstancer(shape, axes).Instance(points);
    }

    /// <summary>
    /// Reads a variable font, a .ttf with an fvar and a gvar table or a .otf
    /// with an fvar and a CFF2 table, from the bytes of its file, which it
    /// copies. It throws for a font that
    /// is not one, or not valid, as InstanceFont does.
    /// </summary>
    /// <param name="fontFile">the bytes of the variable font file.</param>
    public VariableFont(byte[] fontFile) {
        shape = FontInstancer.Parse((byte[]) fontFile.Clone(), out points);
    }

    /// <summary>Returns the axes of the font, in the order of its fvar table.</summary>
    public List<FontAxis> GetAxes() {
        List<FontAxis> axes = new List<FontAxis>();
        foreach (FontInstancer.Axis axis in FontInstancer.ReadAxes(shape, null)) {
            axes.Add(new FontAxis(axis.Name(), (float) axis.min, (float) axis.defValue, (float) axis.max));
        }
        return axes;
    }

    /// <summary>
    /// Returns the static font of the instance at the axis values, as
    /// InstanceFont makes it: a copy of the one kept, for the caller to change
    /// if it wants, or one made and kept.
    /// </summary>
    /// <param name="axes">the values of the axes by their tags; null for the defaults.</param>
    public byte[] Instance(IDictionary<string, float> axes) {
        return (byte[]) KeptInstance(axes).Clone();
    }

    /// <summary>
    /// Returns a font of the instance at the axis values, added to the PDF, as
    /// new Font(pdf, instance) would; the instance is made the first time and
    /// kept.
    /// </summary>
    /// <param name="pdf">the PDF the font is added to.</param>
    /// <param name="axes">the values of the axes by their tags; null for the defaults.</param>
    public Font NewFont(PDF pdf, IDictionary<string, float> axes) {
        return new Font(pdf, KeptInstance(axes));
    }

    // The instance at the axis values, the one kept or one made and kept; it
    // is shared, and must not be changed
    private byte[] KeptInstance(IDictionary<string, float> axes) {
        FontInstancer instancer = new FontInstancer(shape, axes);   // Refuses an axis the font has not
        char[] key = new char[4 * instancer.axes.Count];
        for (int i = 0; i < instancer.axes.Count; i++) {
            long bits = BitConverter.DoubleToInt64Bits(instancer.axes[i].value);
            for (int k = 0; k < 4; k++) {
                key[4 * i + k] = (char) (bits >> (16 * k));
            }
        }
        string keyString = new string(key);
        byte[] instance = Lookup(keyString);
        if (instance != null) {
            return instance;
        }
        // Made outside the lock: two threads asking for one new instance at
        // once both make it, and the second keeps its own
        instance = instancer.Instance(points.Copy());
        Keep(keyString, instance);
        return instance;
    }

    /// <summary>
    /// Sets how many bytes of instances the font keeps, 4 MB unless set: more
    /// for a font whose instances are large, such as Noto Sans CJK, of 18 MB
    /// each, or 0 to keep none. The instances used least recently are let go
    /// until those kept fit; a negative size is 0.
    /// </summary>
    /// <param name="bytes">the most bytes of instances kept.</param>
    /// <returns>this font.</returns>
    public VariableFont SetCacheSize(int bytes) {
        lock (cacheLock) {
            limit = Math.Max(bytes, 0);
            Trim(0);
        }
        return this;
    }

    // Lets go of the instances used least recently until those kept and the
    // bytes more fit in the size; the lock is held
    private void Trim(int more) {
        while (cache.Count > 0 && cached + more > limit) {
            cached -= cache[0].Value.Length;
            cache.RemoveAt(0);
        }
    }

    // The instance kept for the key, now the one used most recently, or null
    private byte[] Lookup(string key) {
        lock (cacheLock) {
            for (int i = 0; i < cache.Count; i++) {
                if (cache[i].Key == key) {
                    KeyValuePair<string, byte[]> entry = cache[i];
                    cache.RemoveAt(i);
                    cache.Add(entry);
                    return entry.Value;
                }
            }
            return null;
        }
    }

    // Keeps the instance, letting go of those used least recently until it
    // fits in the size of the cache; one larger alone is not kept
    private void Keep(string key, byte[] instance) {
        lock (cacheLock) {
            if (instance.Length > limit) {
                return;
            }
            foreach (KeyValuePair<string, byte[]> entry in cache) {
                if (entry.Key == key) {
                    return;     // Made by another thread meanwhile
                }
            }
            Trim(instance.Length);
            cache.Add(new KeyValuePair<string, byte[]>(key, instance));
            cached += instance.Length;
        }
    }

    // How many instances are kept, for the tests
    internal int CachedCount() {
        lock (cacheLock) {
            return cache.Count;
        }
    }

    // The bytes of the instances kept, for the tests
    internal int CachedBytes() {
        lock (cacheLock) {
            return cached;
        }
    }
}
}   // End of namespace PDFjet.NET
