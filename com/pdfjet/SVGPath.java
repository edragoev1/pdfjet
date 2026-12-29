/*
 * SVGPath.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.List;

/**
 * A path or a shape of an SVG file, as PDF path operations in the space of
 * the svg element, and what it is drawn with.
 */
class SVGPath implements Cloneable {
    /** The default constructor */
    SVGPath() {
    }

    List<PathOp> operations;        // The PDF path operations
    int fill = Color.transparent;   // The fill color, or transparent for none
    int stroke = Color.transparent; // The stroke color, or transparent for none
    float strokeWidth = 0f;         // The stroke width, in the space of the svg element
    boolean evenOdd = false;        // Filled, or clipped to, with the even-odd rule
    CapStyle lineCap = CapStyle.BUTT;
    JoinStyle lineJoin = JoinStyle.MITER;
    float miterLimit = 4f;
    float fillAlpha = 1f;
    float strokeAlpha = 1f;
    float[] dashArray = null;       // The dashes and the gaps, in the space of the svg element; null is solid
    float dashOffset = 0f;
    boolean nonScaling = false;     // The stroke width is that of the image, whatever the viewBox
    double[] pen = null;            // The pen of the stroke, or null for a round one: see SVGImage.strokePen
    boolean outside = false;        // In a marker, and not in the bounding box of its element
    boolean knocks = false;         // Faded with its stroke over its fill, as one
    boolean maskLinear = false;     // The luminance of its mask is that of linear RGB
    boolean strokeFirst = false;    // paint-order: the stroke drawn before the fill
    List<SVGPath> clips = null;     // The clip paths it is drawn inside, all of them
    List<SVGReader.Choice> choices = null;   // The children of the switches it is in
    SVGText text = null;            // A text, drawn instead of the operations
    List<SVGPath> parts = null;     // Of a clip path that clips with texts: one for each, with its text
    int glyphs = 0;                 // Of such a clip path: what is written for its texts, as operations
    SVGGradient.Fill gradient = null;   // The gradient the fill is, or null for its color
    SVGGradient.Fill strokeGradient = null;     // The gradient the stroke is, or null for its color
    SVGPattern.Fill pattern = null;     // The pattern the fill is, or null
    SVGPattern.Fill strokePattern = null;       // The pattern the stroke is, or null
    SVGPicture picture = null;      // Of an image element, whose operations are its bounding box
    // Of an element with a mask or an opacity, which has no operations: what it
    // draws, its opacity, and what its mask draws, or null, whose alpha fades it,
    // or else its luminosity
    List<SVGPath> group = null;
    float opacity = 1f;
    List<SVGPath> mask = null;
    boolean maskAlpha = false;
    SVGPath flat = null;            // Of a mask that is a clip path, the union of its shapes, for PDF/A-1
    BlendMode blend = null;         // How it is mixed with what is under it, or null for painted over it
    boolean isolated = false;       // A group in which something is blended, with what is in the group alone
    // The filter of the element, or null, and the clip paths are those of the element
    SVGFilterDraw.ElementFilter filter = null;

    // Returns a copy, of the same parts.
    @Override
    protected SVGPath clone() {
        try {
            return (SVGPath) super.clone();
        } catch (CloneNotSupportedException e) {
            throw new IllegalStateException(e);
        }
    }

    // Moves the patterns and the picture of the path by the matrix.
    void transformPaints(double[] m) {
        if (pattern != null) {
            pattern.matrix = SVGState.multiply(m, pattern.matrix);
        }
        if (strokePattern != null) {
            strokePattern.matrix = SVGState.multiply(m, strokePattern.matrix);
        }
        if (filter != null) {
            filter.matrix = SVGState.multiply(m, filter.matrix);
        }
        if (picture != null) {
            picture.matrix = SVGState.multiply(m, picture.matrix);
        }
    }

    // Returns true when it is in the children chosen of the switches it is in.
    boolean isChosen() {
        return areChosen(choices);
    }

    // Returns true when each of the choices is the child chosen.
    static boolean areChosen(List<SVGReader.Choice> choices) {
        if (choices != null) {
            for (SVGReader.Choice choice : choices) {
                if (!choice.isChosen()) {
                    return false;
                }
            }
        }
        return true;
    }
}
