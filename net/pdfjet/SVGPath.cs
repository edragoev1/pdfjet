/*
 * SVGPath.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System.Collections.Generic;

namespace PDFjet.NET {
/// <summary>
/// A path or a shape of an SVG file, as PDF path operations in the space of
/// the svg element, and what it is drawn with.
/// </summary>
internal class SVGPath {
    /// <summary>The PDF path operations.</summary>
    internal List<PathOp> operations;         // The PDF path operations
    /// <summary>The fill color, or Color.transparent for none.</summary>
    internal int fill = Color.transparent;
    /// <summary>The stroke color, or Color.transparent for none.</summary>
    internal int stroke = Color.transparent;
    /// <summary>The stroke width, in the space of the svg element.</summary>
    internal float strokeWidth = 0f;
    /// <summary>True to fill the path, or to clip to it, with the even-odd rule.</summary>
    internal bool evenOdd = false;
    /// <summary>The line cap style.</summary>
    internal CapStyle lineCap = CapStyle.BUTT;
    /// <summary>The line join style.</summary>
    internal JoinStyle lineJoin = JoinStyle.MITER;
    /// <summary>The miter limit.</summary>
    internal float miterLimit = 4f;
    /// <summary>The alpha of the fill.</summary>
    internal float fillAlpha = 1f;
    /// <summary>The alpha of the stroke.</summary>
    internal float strokeAlpha = 1f;
    /// <summary>The dashes and the gaps, in the space of the svg element; null is solid.</summary>
    internal float[] dashArray = null;
    /// <summary>The dash offset, in the space of the svg element.</summary>
    internal float dashOffset = 0f;
    /// <summary>True when the stroke width is that of the image, whatever the viewBox.</summary>
    internal bool nonScaling = false;
    /// <summary>The pen of the stroke, or null for a round one: see SVGImage.StrokePen.</summary>
    internal double[] pen = null;
    /// <summary>True in a marker, and not in the bounding box of its element.</summary>
    internal bool outside = false;
    /// <summary>True when it is faded with its stroke over its fill, as one.</summary>
    internal bool knocks = false;
    /// <summary>True when the luminance of its mask is that of linear RGB.</summary>
    internal bool maskLinear = false;
    /// <summary>True to draw the stroke before the fill.</summary>
    internal bool strokeFirst = false;
    /// <summary>The clip paths it is drawn inside, all of them, or null.</summary>
    internal List<SVGPath> clips = null;
    /// <summary>The children of the switches it is in, or null.</summary>
    internal List<SVGImage.Choice> choices = null;
    /// <summary>A text, drawn instead of the operations, or null.</summary>
    internal SVGText text = null;
    /// <summary>Of a clip path that clips with texts: one for each, with its text, or null.</summary>
    internal List<SVGPath> parts = null;
    /// <summary>Of such a clip path: what is written for its texts, as operations.</summary>
    internal int glyphs = 0;
    /// <summary>The gradient the fill is, or null for its color.</summary>
    internal SVGGradientFill gradient = null;
    /// <summary>The gradient the stroke is, or null for its color.</summary>
    internal SVGGradientFill strokeGradient = null;
    /// <summary>The pattern the fill is, or null.</summary>
    internal SVGPatternFill pattern = null;
    /// <summary>The pattern the stroke is, or null.</summary>
    internal SVGPatternFill strokePattern = null;
    /// <summary>The picture of an image element, whose operations are its bounding box, or null.</summary>
    internal SVGPicture picture = null;
    /// <summary>Of an element with a mask, an opacity or a blend mode, which has no operations: what it draws, or
    /// null.</summary>
    internal List<SVGPath> group = null;
    /// <summary>Of such an element: its opacity.</summary>
    internal float opacity = 1f;
    /// <summary>Of such an element: what its mask draws, or null.</summary>
    internal List<SVGPath> mask = null;
    /// <summary>True when the alpha of the mask fades it, or else its luminosity.</summary>
    internal bool maskAlpha = false;
    /// <summary>Of a mask that is a clip path: the union of its shapes, for PDF/A-1, or null.</summary>
    internal SVGPath flat = null;
    /// <summary>How it is mixed with what is under it, or null for painted over it.</summary>
    internal BlendMode? blend = null;
    /// <summary>True for a group in which something is blended, with what is in the group alone.</summary>
    internal bool isolated = false;
    /// <summary>The filter of the element, whose clip paths are then those of the path, or null.</summary>
    internal SVGElementFilter filter = null;

    /// <summary>True when it is in the children chosen of the switches it is in.</summary>
    internal bool IsChosen() {
        return AreChosen(choices);
    }

    /// <summary>True when one operator can fill and stroke the path.</summary>
    internal bool PaintsAtOnce() {
        return !strokeFirst && pen == null && gradient == null && strokeGradient == null
                && pattern == null && strokePattern == null && !nonScaling;
    }

    /// <summary>Returns a copy of this path, for other paths of a mask to be chosen in, or for other colors.</summary>
    internal SVGPath Copy() {
        return (SVGPath) MemberwiseClone();
    }

    /// <summary>Moves the patterns, the filter and the picture of the path by the matrix.</summary>
    internal void TransformPaints(double[] m) {
        if (pattern != null) {
            pattern.matrix = SVGState.Multiply(m, pattern.matrix);
        }
        if (strokePattern != null) {
            strokePattern.matrix = SVGState.Multiply(m, strokePattern.matrix);
        }
        if (filter != null) {
            filter.matrix = SVGState.Multiply(m, filter.matrix);
        }
        if (picture != null) {
            picture.matrix = SVGState.Multiply(m, picture.matrix);
        }
    }

    // Returns true when each of the choices is the child chosen.
    internal static bool AreChosen(List<SVGImage.Choice> choices) {
        if (choices != null) {
            foreach (SVGImage.Choice choice in choices) {
                if (!choice.IsChosen()) {
                    return false;
                }
            }
        }
        return true;
    }
}
}
