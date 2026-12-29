// cousine.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

// Package Cousine has the paths to the Cousine fonts, whose letters are as wide as
// those of Courier and Courier New. Each constant is the path of a font
// file, embedded as a subset of the glyphs a document draws; pass it to
// NewFontFromFile. PDFjet carries these fonts in itself: the path is read from
// the folder resources/fonts when there is no such file, else from the
// library.
package Cousine

// The paths of the font files.
const (
	// BoldItalic is Cousine BoldItalic.
	BoldItalic = "fonts/Cousine/Cousine-BoldItalic.otf"
	// Bold is Cousine Bold.
	Bold = "fonts/Cousine/Cousine-Bold.otf"
	// Italic is Cousine Italic.
	Italic = "fonts/Cousine/Cousine-Italic.otf"
	// Regular is Cousine Regular.
	Regular = "fonts/Cousine/Cousine-Regular.otf"
)
