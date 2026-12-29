// timesitalic.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package corefont

// TimesItalic returns the core font.
func TimesItalic() *CoreFont {
	font := new(CoreFont)
	font.Name = "Times-Italic"
	font.Notice = "Copyright (c) 1985, 1987, 1989, 1990, 1993, 1997 Adobe Systems Incorporated. All Rights Reserved. Times is a trademark of Linotype-Hell AG and/or its subsidiaries."
	font.BBoxLLx = -169
	font.BBoxLLy = -217
	font.BBoxURx = 1010
	font.BBoxURy = 883
	font.UnderlinePosition = -100
	font.UnderlineThickness = 50
	return font
}
