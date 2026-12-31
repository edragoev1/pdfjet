// corefont.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

// Package corefont defines the 14 standard PDF fonts: their names, and the
// measures up and down of the fonts they are drawn in.
package corefont

// CoreFont structure.
type CoreFont struct {
	Name               string
	BBoxLLx            int16
	BBoxLLy            int16
	BBoxURx            int16
	BBoxURy            int16
	UnderlinePosition  int16
	UnderlineThickness int16
}

// newCoreFont returns the font of the name with its measures, in thousandths
// of the font size: the bounding box, left, bottom, right and top. The
// underline of the 14 is at the same place and as thick.
func newCoreFont(name string, llx, lly, urx, ury int16) *CoreFont {
	return &CoreFont{Name: name, BBoxLLx: llx, BBoxLLy: lly, BBoxURx: urx, BBoxURy: ury,
		UnderlinePosition: -100, UnderlineThickness: 50}
}

// Courier returns the standard font Courier.
func Courier() *CoreFont {
	return newCoreFont("Courier", -23, -250, 715, 805)
}

// CourierBold returns the standard font Courier-Bold.
func CourierBold() *CoreFont {
	return newCoreFont("Courier-Bold", -113, -250, 749, 801)
}

// CourierOblique returns the standard font Courier-Oblique.
func CourierOblique() *CoreFont {
	return newCoreFont("Courier-Oblique", -27, -250, 849, 805)
}

// CourierBoldOblique returns the standard font Courier-BoldOblique.
func CourierBoldOblique() *CoreFont {
	return newCoreFont("Courier-BoldOblique", -57, -250, 869, 801)
}

// Helvetica returns the standard font Helvetica.
func Helvetica() *CoreFont {
	return newCoreFont("Helvetica", -166, -225, 1000, 931)
}

// HelveticaBold returns the standard font Helvetica-Bold.
func HelveticaBold() *CoreFont {
	return newCoreFont("Helvetica-Bold", -170, -228, 1003, 962)
}

// HelveticaOblique returns the standard font Helvetica-Oblique.
func HelveticaOblique() *CoreFont {
	return newCoreFont("Helvetica-Oblique", -170, -225, 1116, 931)
}

// HelveticaBoldOblique returns the standard font Helvetica-BoldOblique.
func HelveticaBoldOblique() *CoreFont {
	return newCoreFont("Helvetica-BoldOblique", -174, -228, 1114, 962)
}

// TimesRoman returns the standard font Times-Roman.
func TimesRoman() *CoreFont {
	return newCoreFont("Times-Roman", -168, -218, 1000, 898)
}

// TimesBold returns the standard font Times-Bold.
func TimesBold() *CoreFont {
	return newCoreFont("Times-Bold", -168, -218, 1000, 935)
}

// TimesItalic returns the standard font Times-Italic.
func TimesItalic() *CoreFont {
	return newCoreFont("Times-Italic", -169, -217, 1010, 883)
}

// TimesBoldItalic returns the standard font Times-BoldItalic.
func TimesBoldItalic() *CoreFont {
	return newCoreFont("Times-BoldItalic", -200, -218, 996, 921)
}

// Symbol returns the standard font Symbol.
func Symbol() *CoreFont {
	return newCoreFont("Symbol", -180, -293, 1090, 1010)
}

// ZapfDingbats returns the standard font ZapfDingbats.
func ZapfDingbats() *CoreFont {
	return newCoreFont("ZapfDingbats", -1, -143, 981, 820)
}
