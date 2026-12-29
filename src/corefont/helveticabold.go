// helveticabold.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package corefont

// HelveticaBold returns the core font.
func HelveticaBold() *CoreFont {
	font := new(CoreFont)
	font.Name = "Helvetica-Bold"
	font.Notice = "Copyright (c) 1985, 1987, 1989, 1990, 1997 Adobe Systems Incorporated. All Rights Reserved. Helvetica is a trademark of Linotype-Hell AG and/or its subsidiaries."
	font.BBoxLLx = -170
	font.BBoxLLy = -228
	font.BBoxURx = 1003
	font.BBoxURy = 962
	font.UnderlinePosition = -100
	font.UnderlineThickness = 50
	return font
}
