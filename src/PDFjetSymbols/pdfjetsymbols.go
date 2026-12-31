// pdfjetsymbols.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

// Package PDFjetSymbols has the paths to the PDFjetSymbols fonts, which have the
// characters of the standard fonts Symbol and ZapfDingbats, as wide, in the
// glyphs of Noto fonts. Each constant is the path of a font
// file, embedded as a subset of the glyphs a document draws; pass it to
// NewFontFromFile. PDFjet carries these fonts in itself: the path is read from
// the folder resources/fonts when there is no such file, else from the
// library.
package PDFjetSymbols

// The paths of the font files.
const (
	// Dingbats has check marks, stars, arrows and numbers in circles.
	Dingbats = "fonts/PDFjetSymbols/PDFjetSymbols-Dingbats.otf"
	// Regular has the signs of mathematics and the Greek letters.
	Regular = "fonts/PDFjetSymbols/PDFjetSymbols-Regular.otf"
)
