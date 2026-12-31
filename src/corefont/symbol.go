// symbol.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package corefont

// Symbol returns the core font.
func Symbol() *CoreFont {
	font := new(CoreFont)
	font.Name = "Symbol"
	font.Notice = "Copyright (c) 1985, 1987, 1989, 1990, 1997 Adobe Systems Incorporated. All rights reserved."
	font.BBoxLLx = -180
	font.BBoxLLy = -293
	font.BBoxURx = 1090
	font.BBoxURy = 1010
	font.UnderlinePosition = -100
	font.UnderlineThickness = 50
	return font
}
