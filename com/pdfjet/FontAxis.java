/*
 * FontAxis.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

/**
 * An axis of a variable font: its tag, such as wght, and the smallest, the
 * default and the largest of its values.
 */
public final class FontAxis {
    private final String tag;
    private final float min;
    private final float defaultValue;
    private final float max;

    FontAxis(String tag, float min, float defaultValue, float max) {
        this.tag = tag;
        this.min = min;
        this.defaultValue = defaultValue;
        this.max = max;
    }

    /**
     * Returns the tag of the axis, such as wght or wdth.
     *
     * @return the tag.
     */
    public String getTag() {
        return tag;
    }

    /**
     * Returns the smallest value of the axis.
     *
     * @return the smallest value.
     */
    public float getMin() {
        return min;
    }

    /**
     * Returns the default value of the axis, that of the font's default instance.
     *
     * @return the default value.
     */
    public float getDefault() {
        return defaultValue;
    }

    /**
     * Returns the largest value of the axis.
     *
     * @return the largest value.
     */
    public float getMax() {
        return max;
    }

    @Override
    public String toString() {
        return tag + " " + min + ".." + max + " (" + defaultValue + ")";
    }
}
