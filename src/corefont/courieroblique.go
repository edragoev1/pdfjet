// courieroblique.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package corefont

// CourierOblique returns the core font.
func CourierOblique() *CoreFont {
	font := new(CoreFont)
	font.Name = "Courier-Oblique"
	font.Notice = "Copyright (c) 1989, 1990, 1991, 1992, 1993, 1997 Adobe Systems Incorporated. All Rights Reserved."
	font.BBoxLLx = -27
	font.BBoxLLy = -250
	font.BBoxURx = 849
	font.BBoxURy = 805
	font.UnderlinePosition = -100
	font.UnderlineThickness = 50
	return font
}
