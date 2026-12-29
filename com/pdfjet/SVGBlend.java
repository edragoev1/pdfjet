/*
 * SVGBlend.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.HashMap;
import java.util.Map;

/**
 * The blend modes of an SVG image, and how what an element draws is put on what
 * is under it.
 */
class SVGBlend {
    // The blend modes of the PDF by their names in SVG, null for the normal one,
    // which needs none.
    static final Map<String, BlendMode> MODES = modes();

    float opacity = 1f;
    BlendMode mode = null;
    boolean isolates = false;   // What is blended in it is mixed with what is in it alone
    boolean clips = false;      // Its clip path waits until it is drawn, and is that of a mask or null
    SVGReader.Clip clip = null;

    private static Map<String, BlendMode> modes() {
        Map<String, BlendMode> modes = new HashMap<String, BlendMode>();
        modes.put("normal", null);
        modes.put("initial", null);
        modes.put("unset", null);
        modes.put("multiply", BlendMode.MULTIPLY);
        modes.put("screen", BlendMode.SCREEN);
        modes.put("overlay", BlendMode.OVERLAY);
        modes.put("darken", BlendMode.DARKEN);
        modes.put("lighten", BlendMode.LIGHTEN);
        modes.put("color-dodge", BlendMode.COLOR_DODGE);
        modes.put("color-burn", BlendMode.COLOR_BURN);
        modes.put("hard-light", BlendMode.HARD_LIGHT);
        modes.put("soft-light", BlendMode.SOFT_LIGHT);
        modes.put("difference", BlendMode.DIFFERENCE);
        modes.put("exclusion", BlendMode.EXCLUSION);
        modes.put("hue", BlendMode.HUE);
        modes.put("saturation", BlendMode.SATURATION);
        modes.put("color", BlendMode.COLOR);
        modes.put("luminosity", BlendMode.LUMINOSITY);
        return modes;
    }

    // Returns the color space of a transparency group, and whether what is in it
    // is blended with what is in it alone.
    static String groupSpace(boolean isolated) {
        return isolated ? "/DeviceRGB /I true" : "/DeviceRGB";
    }
}
