/*
 * FontAxis.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;

namespace PDFjet.NET {
/// <summary>
/// An axis of a variable font: its tag, such as wght, and the smallest, the
/// default and the largest of its values.
/// </summary>
public sealed class FontAxis {
    /// <summary>The tag of the axis, such as wght or wdth.</summary>
    public String Tag { get; }
    /// <summary>The smallest value of the axis.</summary>
    public float Min { get; }
    /// <summary>The value of the axis where the font is not varied.</summary>
    public float Default { get; }
    /// <summary>The largest value of the axis.</summary>
    public float Max { get; }

    internal FontAxis(String tag, float min, float defaultValue, float max) {
        Tag = tag;
        Min = min;
        Default = defaultValue;
        Max = max;
    }
}
}   // End of namespace PDFjet.NET
