// arimo.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

// Package Arimo has the paths to the Arimo fonts, whose letters are as wide as
// those of Helvetica and Arial. Each constant is the path of a font
// file, embedded as a subset of the glyphs a document draws; pass it to
// NewFontFromFile. PDFjet carries these fonts in itself: the path is read from
// the folder resources/fonts when there is no such file, else from the
// library.
package Arimo

// The paths of the font files.
const (
	// BoldItalic is Arimo BoldItalic.
	BoldItalic = "fonts/Arimo/Arimo-BoldItalic.otf"
	// Bold is Arimo Bold.
	Bold = "fonts/Arimo/Arimo-Bold.otf"
	// Italic is Arimo Italic.
	Italic = "fonts/Arimo/Arimo-Italic.otf"
	// Regular is Arimo Regular.
	Regular = "fonts/Arimo/Arimo-Regular.otf"
)
