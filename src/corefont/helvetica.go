// helvetica.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package corefont

// Helvetica returns the core font.
func Helvetica() *CoreFont {
	font := new(CoreFont)
	font.Name = "Helvetica"
	font.Notice = "Copyright (c) 1985, 1987, 1989, 1990, 1997 Adobe Systems Incorporated. All Rights Reserved. Helvetica is a trademark of Linotype-Hell AG and/or its subsidiaries."
	font.BBoxLLx = -166
	font.BBoxLLy = -225
	font.BBoxURx = 1000
	font.BBoxURy = 931
	font.UnderlinePosition = -100
	font.UnderlineThickness = 50
	return font
}
