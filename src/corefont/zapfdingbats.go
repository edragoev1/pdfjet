// zapfdingbats.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package corefont

// ZapfDingbats returns the core font.
func ZapfDingbats() *CoreFont {
	font := new(CoreFont)
	font.Name = "ZapfDingbats"
	font.Notice = "Copyright (c) 1985, 1987, 1988, 1989, 1997 Adobe Systems Incorporated. All Rights Reserved. ITC Zapf Dingbats is a registered trademark of International Typeface Corporation."
	font.BBoxLLx = -1
	font.BBoxLLy = -143
	font.BBoxURx = 981
	font.BBoxURy = 820
	font.UnderlinePosition = -100
	font.UnderlineThickness = 50
	return font
}
