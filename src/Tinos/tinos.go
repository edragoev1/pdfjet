// tinos.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

// Package Tinos has the paths to the Tinos fonts, whose letters are as wide as
// those of Times Roman and Times New Roman. Each constant is the path of a font
// file, embedded as a subset of the glyphs a document draws; pass it to
// NewFontFromFile. PDFjet carries these fonts in itself: the path is read from
// the folder resources/fonts when there is no such file, else from the
// library.
package Tinos

// The paths of the font files.
const (
	// BoldItalic is Tinos BoldItalic.
	BoldItalic = "fonts/Tinos/Tinos-BoldItalic.otf"
	// Bold is Tinos Bold.
	Bold = "fonts/Tinos/Tinos-Bold.otf"
	// Italic is Tinos Italic.
	Italic = "fonts/Tinos/Tinos-Italic.otf"
	// Regular is Tinos Regular.
	Regular = "fonts/Tinos/Tinos-Regular.otf"
)
