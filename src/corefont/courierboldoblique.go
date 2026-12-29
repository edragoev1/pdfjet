// courierboldoblique.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package corefont

// CourierBoldOblique returns the core font.
func CourierBoldOblique() *CoreFont {
	font := new(CoreFont)
	font.Name = "Courier-BoldOblique"
	font.Notice = "Copyright (c) 1989, 1990, 1991, 1993, 1997 Adobe Systems Incorporated. All Rights Reserved."
	font.BBoxLLx = -57
	font.BBoxLLy = -250
	font.BBoxURx = 869
	font.BBoxURy = 801
	font.UnderlinePosition = -100
	font.UnderlineThickness = 50
	return font
}
