/*
 * SVGBlend.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;

namespace PDFjet.NET {
/// <summary>
/// The blend modes of the elements and the filters of an SVG file.
/// </summary>
internal static class SVGBlend {
    // The blend modes of the PDF by their names in SVG, null for the normal
    // one, which needs none.
    internal static readonly Dictionary<String, BlendMode?> MODES = new Dictionary<String, BlendMode?> {
        {"normal", null},
        {"initial", null},
        {"unset", null},
        {"multiply", BlendMode.MULTIPLY},
        {"screen", BlendMode.SCREEN},
        {"overlay", BlendMode.OVERLAY},
        {"darken", BlendMode.DARKEN},
        {"lighten", BlendMode.LIGHTEN},
        {"color-dodge", BlendMode.COLOR_DODGE},
        {"color-burn", BlendMode.COLOR_BURN},
        {"hard-light", BlendMode.HARD_LIGHT},
        {"soft-light", BlendMode.SOFT_LIGHT},
        {"difference", BlendMode.DIFFERENCE},
        {"exclusion", BlendMode.EXCLUSION},
        {"hue", BlendMode.HUE},
        {"saturation", BlendMode.SATURATION},
        {"color", BlendMode.COLOR},
        {"luminosity", BlendMode.LUMINOSITY},
    };

    // Returns the blend mode of the name, or null for the normal one and for a
    // name, or null, that is none.
    internal static BlendMode? ModeOf(String name) {
        BlendMode? mode = null;
        if (name != null) {
            MODES.TryGetValue(name, out mode);
        }
        return mode;
    }

    // Returns the color space of a transparency group, and whether what is in
    // it is blended with what is in it alone.
    internal static String GroupSpace(bool isolated) {
        return isolated ? "/DeviceRGB /I true" : "/DeviceRGB";
    }
}

/// <summary>
/// How what an element draws is put on what is under it.
/// </summary>
internal sealed class SVGCompositing {
    internal float opacity = 1f;
    internal BlendMode? blend = null;
    internal bool isolates = false;     // What is blended in it is mixed with what is in it alone
    internal bool clips = false;        // Its clip path waits until it is drawn, and is that of a mask or null
    internal SVGClip clip = null;
}

public partial class SVGImage {
    // Returns how many of the paths since before paint something, and the last
    // one that does, or null.
    private int PaintedSince(int before, out SVGPath last) {
        int painted = 0;
        last = null;
        for (int i = before; i < paths.Count; i++) {
            SVGPath path = paths[i];
            if (path.group != null || path.text != null || path.picture != null
                    || path.fill != Color.transparent || path.stroke != Color.transparent) {
                painted++;
                last = path;
            }
        }
        return painted;
    }

    // Makes the paths since before one group, and returns it.
    private SVGPath GroupSince(int before) {
        List<SVGPath> group = paths.GetRange(before, paths.Count - before);
        clipShapes.AddRange(group);
        SVGPath path = NewGroup(group);
        paths.RemoveRange(before, paths.Count - before);
        paths.Add(path);
        return path;
    }

    // Makes the paths since before, some of which are blended, a group in which
    // they are blended with one another alone, unless they are one already:
    // that of a filter or a mask.
    internal void Isolate(int before) {
        if (paths.Count == before) {
            return;
        }
        if (paths.Count == before + 1 && paths[before].isolated && paths[before].blend == null) {
            return;
        }
        GroupSince(before).isolated = true;
    }

    // Blends what an element drew, the paths since before, as one: a shape of
    // only a fill or only a stroke by itself, and anything else as a group.
    // Returns false when nothing was drawn.
    internal bool Blend(BlendMode mode, int before) {
        SVGPath path;
        int painted = PaintedSince(before, out path);
        if (painted == 0) {
            return false;
        }
        bool one = painted == 1 && path.blend == null && path.text == null;
        if (one && path.group == null && path.picture == null) {
            one = (path.fill == Color.transparent || path.stroke == Color.transparent)
                    && path.pattern == null && path.strokePattern == null;
        }
        if (!one) {
            path = GroupSince(before);
            path.isolated = true;
        }
        path.blend = mode;
        return true;
    }
}
}   // End of namespace PDFjet.NET
