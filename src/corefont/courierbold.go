// courierbold.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package corefont

// CourierBold returns the core font.
func CourierBold() *CoreFont {
	font := new(CoreFont)
	font.Name = "Courier-Bold"
	font.Notice = "Copyright (c) 1989, 1990, 1991, 1993, 1997 Adobe Systems Incorporated. All Rights Reserved."
	font.BBoxLLx = -113
	font.BBoxLLy = -250
	font.BBoxURx = 749
	font.BBoxURy = 801
	font.UnderlinePosition = -100
	font.UnderlineThickness = 50
	return font
}
