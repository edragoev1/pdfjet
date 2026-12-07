/*
 * Tabloid.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */

namespace PDFjet.NET {
/// <summary>
/// Used to specify PDF page with size <strong>Tabloid</strong>.
/// For more information about the page size classes - A3, A4, A5, B5, JISB5, Executive, Letter, Legal and Tabloid - see
/// the Page class.
/// </summary>
public class Tabloid {
    /// <summary>The tabloid page size in portrait orientation.</summary>
    public static readonly PageSize PORTRAIT = new PageSize(792.0f, 1224.0f);
    /// <summary>The tabloid page size in landscape orientation.</summary>
    public static readonly PageSize LANDSCAPE = new PageSize(1224.0f, 792.0f);
}
}   // End of namespace PDFjet.NET
