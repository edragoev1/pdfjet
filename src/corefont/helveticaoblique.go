// helveticaoblique.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package corefont

// HelveticaOblique returns the core font.
func HelveticaOblique() *CoreFont {
	font := new(CoreFont)
	font.Name = "Helvetica-Oblique"
	font.Notice = "Copyright (c) 1985, 1987, 1989, 1990, 1997 Adobe Systems Incorporated. All Rights Reserved. Helvetica is a trademark of Linotype-Hell AG and/or its subsidiaries."
	font.BBoxLLx = -170
	font.BBoxLLy = -225
	font.BBoxURx = 1116
	font.BBoxURy = 931
	font.UnderlinePosition = -100
	font.UnderlineThickness = 50
	return font
}
