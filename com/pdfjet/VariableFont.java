/*
 * VariableFont.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.io.IOException;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Map;

/**
 * A variable font, a .ttf or a .otf, read once, whose instances are made for
 * the axis values asked and kept, up to 4 MB of them, so that a program that
 * makes many documents makes each weight once:
 *
 * <pre>
 * VariableFont plex = new VariableFont(Files.readAllBytes(Paths.get("IBMPlexSans[wdth,wght].ttf")));
 * Map&lt;String, Float&gt; axes = new HashMap&lt;&gt;();
 * axes.put("wght", 350f);
 * Font font = plex.newFont(pdf, axes);
 * </pre>
 *
 * An instance is the same as instanceFont makes: see it for the axis values
 * and for what an instance is. The instance used least recently is let go
 * when keeping a new one would pass 4 MB, and one larger than 4 MB alone is
 * made and not kept; setCacheSize sets another size. A VariableFont can be
 * used by many threads at once.
 */
public final class VariableFont {
    // How many bytes of instances a VariableFont keeps unless setCacheSize
    // sets another size: 4 MB, a dozen instances of IBM Plex Sans, of about
    // 320 KB each
    static final int CACHE_BYTES = 4 << 20;

    private final FontInstancer.Shape shape;    // The tables and the glyphs, read once
    private final FontInstancer.Points points;

    private final Object lock = new Object();
    private final List<Entry> cache = new ArrayList<>(); // The one used most recently last
    private int cached;                                  // Their bytes
    private int limit = CACHE_BYTES;                     // The most bytes kept

    // An instance kept, by the values of the font's axes, in the order of its
    // fvar table, each in its range
    private static final class Entry {
        final String key;
        final byte[] instance;

        Entry(String key, byte[] instance) {
            this.key = key;
            this.instance = instance;
        }
    }

    /**
     * Reads a variable font, a .ttf with an fvar and a gvar table or a .otf
     * with an fvar and a CFF2 table, from the bytes of its file, which it
     * copies.
     *
     * @param fontFile the bytes of the font file.
     * @throws IOException if the font is not a variable font, or not valid,
     *     as instanceFont says.
     */
    public VariableFont(byte[] fontFile) throws IOException {
        FontInstancer.Points[] read = new FontInstancer.Points[1];
        shape = FontInstancer.parse(fontFile.clone(), read);
        points = read[0];
    }

    /**
     * Returns a static font made from a variable font at the axis values
     * given by their tags, such as wght 350 for a weight between Light and
     * Regular, or wght 350 and wdth 87.5: a static .ttf from a variable
     * TrueType font, a .ttf with an fvar and a gvar table, and a static .otf
     * from a variable font of CFF2 outlines, a variable .otf, such as Source
     * Serif 4. An axis not given keeps its default value, and a value outside
     * an axis's range is taken as the nearest end of it, as in CSS. The
     * result is an ordinary font file for the Font constructor:
     *
     * <pre>
     * byte[] file = Files.readAllBytes(Paths.get("IBMPlexSans[wdth,wght].ttf"));
     * Map&lt;String, Float&gt; axes = new HashMap&lt;&gt;();
     * axes.put("wght", 350f);
     * Font font = new Font(pdf, VariableFont.instanceFont(file, axes));
     * </pre>
     *
     * The outlines, the advance widths, the GPOS kerning and mark positions
     * and the metrics of the MVAR table are those of the instance, and its
     * characters map to the glyphs the font's rvrn feature swaps in at the
     * values, as Fraunces' upright h, m, n and s with WONK 0; the
     * PostScript name names it, as IBMPlexSansRoman_350wght, so two instances
     * of one font are two fonts in the PDF. Hinting is left out, as viewers
     * draw a PDF's text at any size. Making an instance takes a millisecond
     * or two: a program that uses one many times keeps the bytes, or uses a
     * VariableFont. An avar table of version 2 is refused.
     *
     * @param fontFile the bytes of the variable font's file.
     * @param axes the values of the axes, by their tags; null or empty for
     *     the default instance.
     * @return the bytes of the instance, a static font.
     * @throws IOException if the font is not a variable font, or not valid.
     * @throws IllegalArgumentException if the font has no axis of a tag
     *     given, or a value is not a number.
     */
    public static byte[] instanceFont(byte[] fontFile, Map<String, Float> axes) throws IOException {
        FontInstancer.Points[] read = new FontInstancer.Points[1];
        FontInstancer.Shape shape = FontInstancer.parse(fontFile, read);
        FontInstancer.Instancer in = new FontInstancer.Instancer(shape, axes);
        in.p = read[0]; // Used once: the instance moves the font's own points
        return in.instance();
    }

    /**
     * Returns the axes of the font, in the order of its fvar table.
     *
     * @return the axes.
     */
    public List<FontAxis> getAxes() {
        FontInstancer.Axis[] axes;
        try {
            axes = FontInstancer.readAxes(shape, null);
        } catch (IOException e) {
            throw new IllegalStateException(e); // Read when the font was
        }
        List<FontAxis> list = new ArrayList<>();
        for (FontInstancer.Axis axis : axes) {
            list.add(new FontAxis(axis.name(), (float) axis.min, (float) axis.defValue, (float) axis.max));
        }
        return Collections.unmodifiableList(list);
    }

    /**
     * Returns the static font of the instance at the axis values, as
     * instanceFont makes it: a copy of the one kept, for the caller to change
     * if it wants, or one made and kept.
     *
     * @param axes the values of the axes, by their tags.
     * @return the bytes of the instance.
     * @throws IOException if the font is not valid.
     * @throws IllegalArgumentException if the font has no axis of a tag
     *     given, or a value is not a number.
     */
    public byte[] instance(Map<String, Float> axes) throws IOException {
        return kept(axes).clone();
    }

    /**
     * Returns a font of the instance at the axis values, added to the PDF, as
     * new Font(pdf, instance) would; the instance is made the first time and
     * kept.
     *
     * @param pdf the PDF the font is for.
     * @param axes the values of the axes, by their tags.
     * @return the font.
     * @throws Exception if the font is not valid, or has no axis of a tag
     *     given.
     */
    public Font newFont(PDF pdf, Map<String, Float> axes) throws Exception {
        return new Font(pdf, kept(axes));
    }

    // The instance at the axis values, the one kept or one made and kept; it
    // is shared, and must not be changed
    byte[] kept(Map<String, Float> axes) throws IOException {
        FontInstancer.Instancer in = new FontInstancer.Instancer(shape, axes); // Refuses an axis the font has not
        StringBuilder key = new StringBuilder();
        for (FontInstancer.Axis axis : in.axes) {
            key.append(Long.toHexString(Double.doubleToRawLongBits(axis.value))).append(' ');
        }
        byte[] instance = lookup(key.toString());
        if (instance != null) {
            return instance;
        }
        // Made outside the lock: two threads asking for one new instance at
        // once both make it, and the second keeps the first's
        in.p = points.copy();
        instance = in.instance();
        return keep(key.toString(), instance);
    }

    /**
     * Sets how many bytes of instances the font keeps, 4 MB unless set: more
     * for a font whose instances are large, such as Noto Sans CJK, of 18 MB
     * each, or 0 to keep none. The instances used least recently are let go
     * until those kept fit; a negative size is 0.
     *
     * @param bytes the most bytes of instances kept.
     * @return this font.
     */
    public VariableFont setCacheSize(int bytes) {
        synchronized (lock) {
            limit = Math.max(bytes, 0);
            trim(0);
        }
        return this;
    }

    // Lets go of the instances used least recently until those kept and the
    // bytes more fit in the size; the lock is held
    private void trim(int more) {
        while (!cache.isEmpty() && cached + more > limit) {
            cached -= cache.remove(0).instance.length;
        }
    }

    // The instance kept for the key, now the one used most recently, or null
    private byte[] lookup(String key) {
        synchronized (lock) {
            for (int i = 0; i < cache.size(); i++) {
                Entry entry = cache.get(i);
                if (entry.key.equals(key)) {
                    cache.remove(i);
                    cache.add(entry);
                    return entry.instance;
                }
            }
            return null;
        }
    }

    // Keeps the instance, letting go of those used least recently until it
    // fits in the size of the cache; one larger alone is not kept. Returns
    // the one kept for the key
    private byte[] keep(String key, byte[] instance) {
        synchronized (lock) {
            if (instance.length > limit) {
                return instance;
            }
            for (Entry entry : cache) {
                if (entry.key.equals(key)) {
                    return entry.instance; // Made by another thread meanwhile
                }
            }
            trim(instance.length);
            cache.add(new Entry(key, instance));
            cached += instance.length;
            return instance;
        }
    }

    // How many instances are kept
    int cachedCount() {
        synchronized (lock) {
            return cache.size();
        }
    }

    // The bytes of the instances kept
    int cachedBytes() {
        synchronized (lock) {
            return cached;
        }
    }
}
