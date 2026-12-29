// fontwriter.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

// Floating point: every float multiplication in this file is wrapped in
// float32(...) or float64(...) on purpose, so that Go's arm64 compiler does
// not fuse it with an addition and round otherwise than amd64 and the other
// ports. Keep the wrapping; see "Floating point on ARM" in README.md.
// check-no-fma.sh fails if one is removed.

// The objects of an embedded font that every font writes, whatever its
// outlines: its descriptor, its CID font with the widths of its glyphs, and
// its ToUnicode map.

import (
	"encoding/hex"
	"math"
	"slices"
	"strconv"
	"strings"
	"unicode/utf16"

	"github.com/edragoev1/pdfjet/v9/src/internal/token"
)

// addFontDescriptorObject writes the font descriptor with the name given,
// which is the font's own, or that of a subset.
func addFontDescriptorObject(pdf *PDF, font *Font, fontName string) {
	for _, f := range pdf.fonts {
		if f.fontDescriptorObjNumber != 0 && f.name == font.name && f.checksum == font.checksum {
			font.fontDescriptorObjNumber = f.fontDescriptorObjNumber
			return
		}
	}

	pdf.newObj()
	pdf.appendString("<<\n")
	pdf.appendString("/Type /FontDescriptor\n")
	pdf.appendString("/FontName /")
	pdf.appendString(fontName)
	pdf.appendString("\n")
	if font.cff {
		pdf.appendString("/FontFile3 ")
	} else {
		pdf.appendString("/FontFile2 ")
	}
	pdf.appendInteger(font.fileObjNumber)
	pdf.appendString(" 0 R\n")
	pdf.appendString("/Flags ")
	pdf.appendInteger(flagsOf(font.italicAngle))
	pdf.appendString("\n")
	pdf.appendString("/FontBBox [")
	pdf.appendInteger(toGlyphSpace(font.bBoxLLx, font.unitsPerEm))
	pdf.appendString(" ")
	pdf.appendInteger(toGlyphSpace(font.bBoxLLy, font.unitsPerEm))
	pdf.appendString(" ")
	pdf.appendInteger(toGlyphSpace(font.bBoxURx, font.unitsPerEm))
	pdf.appendString(" ")
	pdf.appendInteger(toGlyphSpace(font.bBoxURy, font.unitsPerEm))
	pdf.appendString("]\n")
	pdf.appendString("/Ascent ")
	pdf.appendInteger(toGlyphSpace(font.fontAscent, font.verticalUnits))
	pdf.appendString("\n")
	pdf.appendString("/Descent ")
	pdf.appendInteger(toGlyphSpace(font.fontDescent, font.verticalUnits))
	pdf.appendString("\n")
	pdf.appendString("/ItalicAngle ")
	pdf.appendString(italicAngleOf(font.italicAngle))
	pdf.appendString("\n")
	pdf.appendString("/CapHeight ")
	pdf.appendInteger(toGlyphSpace(font.capHeight, font.unitsPerEm))
	pdf.appendString("\n")
	pdf.appendString("/StemV 79\n")
	if font.cidSetObjNumber != 0 {
		pdf.appendString("/CIDSet ")
		pdf.appendInteger(font.cidSetObjNumber)
		pdf.appendString(" 0 R\n")
	}
	pdf.appendString(">>\n")
	pdf.endObj()

	font.fontDescriptorObjNumber = pdf.getObjNumber()
}

// addToUnicodeCMapObject writes the ToUnicode map of the font: of every glyph
// that has a character, or only of the glyphs kept, for a subset.
func addToUnicodeCMapObject(pdf *PDF, font *Font, kept []bool) {
	for _, f := range pdf.fonts {
		if f.toUnicodeCMapObjNumber != 0 && f.name == font.name && f.checksum == font.checksum {
			font.toUnicodeCMapObjNumber = f.toUnicodeCMapObjNumber
			return
		}
	}

	pdf.addCompressedStream([]byte(toUnicodeCMap(font, kept)))
	font.toUnicodeCMapObjNumber = pdf.getObjNumber()
}

// addCompressedStream writes a stream object of the data, compressed.
func (pdf *PDF) addCompressedStream(data []byte) {
	compressed := deflateFontProgram(data)
	if pdf.encryption != nil {
		compressed = pdf.encryption.encrypt(compressed)
	}
	pdf.newObj()
	pdf.appendString("<<\n")
	pdf.appendString("/Filter /FlateDecode\n")
	pdf.appendStreamBody(compressed)
}

// appendStreamBody writes the tail of a stream object from its /Length on:
// the length of the data, the end of the dictionary, and the data as a
// stream, which the caller has encrypted when the document is.
func (pdf *PDF) appendStreamBody(data []byte) {
	pdf.appendString("/Length ")
	pdf.appendInteger(len(data))
	pdf.appendString("\n")
	pdf.appendString(">>\n")
	pdf.appendString("stream\n")
	pdf.appendByteArray(data)
	pdf.appendString("\nendstream\n")
	pdf.endObj()
}

// cidToGIDMap returns the CIDToGIDMap of a TrueType subset (ISO 32000-1,
// 9.7.4.2): for each CID, the number of the glyph in the font, two bytes,
// high byte first, the number of the glyph in the subset, in which the glyphs
// kept are numbered in their order, from 0; 0 for a glyph not kept.
func cidToGIDMap(kept []bool) []byte {
	m := make([]byte, 2*len(kept))
	gid := 0
	for cid, keep := range kept {
		if keep {
			m[2*cid], m[2*cid+1] = byte(gid>>8), byte(gid)
			gid++
		}
	}
	return m
}

// addCIDToGIDMapObject writes the CIDToGIDMap of the glyphs kept as a
// compressed stream, and returns its object number.
func addCIDToGIDMapObject(pdf *PDF, kept []bool) int {
	pdf.addCompressedStream(cidToGIDMap(kept))
	return pdf.getObjNumber()
}

// addCIDFontDictionaryObject writes the CID font with the name given,
// which is the font's own, or that of a subset, whose widths are those of the
// glyphs it keeps.
func addCIDFontDictionaryObject(pdf *PDF, font *Font, baseFont string, kept []bool) {
	for _, f := range pdf.fonts {
		if f.cidFontDictObjNumber != 0 && f.name == font.name && f.checksum == font.checksum {
			font.cidFontDictObjNumber = f.cidFontDictObjNumber
			return
		}
	}

	// The map of a TrueType subset, whose glyphs are numbered again, from
	// the CIDs, their numbers in the whole font, to their numbers in the
	// subset; a whole font is mapped by /Identity
	mapObjNumber := 0
	if !font.cff && kept != nil {
		mapObjNumber = addCIDToGIDMapObject(pdf, kept)
	}

	pdf.newObj()
	pdf.appendByteArray(token.BeginDictionary)
	pdf.appendString("/Type /Font\n")
	if font.cff {
		pdf.appendString("/Subtype /CIDFontType0\n")
	} else {
		pdf.appendString("/Subtype /CIDFontType2\n")
	}
	pdf.appendString("/BaseFont /")
	pdf.appendString(baseFont)
	pdf.appendByte(token.Newline)

	registry := []byte("Adobe")
	ordering := []byte("Identity")
	if pdf.encryption != nil {
		registry = pdf.encryption.encrypt(registry)
		ordering = pdf.encryption.encrypt(ordering)
	}
	pdf.appendString("/CIDSystemInfo <</Registry <")
	pdf.appendString(hex.EncodeToString(registry))
	pdf.appendString("> /Ordering <")
	pdf.appendString(hex.EncodeToString(ordering))
	pdf.appendString("> /Supplement 0>>\n")

	pdf.appendString("/FontDescriptor ")
	pdf.appendInteger(font.fontDescriptorObjNumber)
	pdf.appendByteArray(token.ObjRef)

	k := float32(1000.0) / float32(font.unitsPerEm)

	// The width of the glyphs past the /W array: those past the advance
	// widths, which have the width of the last one.
	pdf.appendString("/DW ")
	pdf.appendInteger(int(math.Round(float64(float32(k * float32(font.advanceWidth[len(font.advanceWidth)-1]))))))
	pdf.appendString("\n")

	pdf.appendString("/W ")
	pdf.appendString(widthsArray(font, kept))
	pdf.appendString("\n")

	if mapObjNumber != 0 {
		pdf.appendString("/CIDToGIDMap ")
		pdf.appendInteger(mapObjNumber)
		pdf.appendString(" 0 R\n")
	} else {
		pdf.appendString("/CIDToGIDMap /Identity\n")
	}
	pdf.appendByteArray(token.EndDictionary)
	pdf.endObj()

	font.cidFontDictObjNumber = pdf.getObjNumber()
}

// unicodeHex returns the character as the ToUnicode map writes it, in UTF-16:
// four hexadecimal digits, or eight, the two halves of a surrogate pair, for
// a character past U+FFFF.
func unicodeHex(c rune) string {
	if c <= 0xFFFF {
		return toHexString(int(c))
	}
	high, low := utf16.EncodeRune(c)
	return toHexString(int(high)) + toHexString(int(low))
}

// toUnicodeCMap returns the ToUnicode map of the font: of every glyph that has
// a character, or only of the glyphs kept, for a subset.
func toUnicodeCMap(font *Font, kept []bool) string {
	var sb strings.Builder
	sb.WriteString("/CIDInit /ProcSet findresource begin\n")
	sb.WriteString("12 dict begin\n")
	sb.WriteString("begincmap\n")
	sb.WriteString("/CIDSystemInfo <</Registry (Adobe) /Ordering (Identity) /Supplement 0>> def\n")
	sb.WriteString("/CMapName /Adobe-Identity def\n")
	sb.WriteString("/CMapType 2 def\n")

	sb.WriteString("1 begincodespacerange\n")
	sb.WriteString("<0000> <FFFF>\n")
	sb.WriteString("endcodespacerange\n")

	list := make([]string, 0)
	// A character the font does not contain is drawn with the .notdef glyph.
	// PDF/UA requires every glyph to map to Unicode, so map it to the
	// replacement character.
	list = append(list, "<0000> <FFFD>\n")
	// The glyphs of the map, those of the subset or all of them, each with
	// its character, the one drawn with it where the document drew one of
	// several, in the order of the characters, as the map was written when it
	// walked them
	type entry struct {
		c    int
		gid  int
		text string // The text of a ligature's glyph, or ""
	}
	var entries []entry
	// The glyphs of characters, and those of ligatures, which a font often
	// puts after all of them
	glyphs := len(font.unicodeOf)
	if font.program != nil {
		for gid := range font.program.ligatureTexts {
			glyphs = max(glyphs, gid+1)
		}
	}
	for gid := 1; gid < glyphs; gid++ {
		if kept != nil && (gid >= len(kept) || !kept[gid]) {
			continue
		}
		c := -1
		if gid < len(font.unicodeOf) {
			c = int(font.unicodeOf[gid])
		}
		if font.program != nil {
			if drawn := font.program.firstChar(gid); drawn >= 0 {
				c = int(drawn)
			} else if text, ok := font.program.ligatureTexts[gid]; ok {
				// The glyph of a ligature, drawn for its letters: with no
				// character of its own, or one not drawn, as U+FB01 of fi
				entries = append(entries, entry{int([]rune(text)[0]), gid, text})
				continue
			}
		}
		if c >= 0 {
			entries = append(entries, entry{c, gid, ""})
		}
	}
	// By the character, and by the glyph of the same one: the glyphs of the
	// ligatures that begin with f sort with that of f, in glyph order
	slices.SortFunc(entries, func(a, b entry) int {
		if a.c != b.c {
			return a.c - b.c
		}
		return a.gid - b.gid
	})
	var buf strings.Builder
	for _, e := range entries {
		buf.WriteString("<")
		buf.WriteString(toHexString(e.gid))
		buf.WriteString("> <")
		// A presentation form that the Bidi class puts in maps to the letters it stands for.
		if e.text != "" {
			for _, letter := range e.text {
				buf.WriteString(unicodeHex(letter))
			}
		} else if letters := lettersOf(rune(e.c)); letters != nil {
			for _, letter := range letters {
				buf.WriteString(unicodeHex(letter))
			}
		} else {
			buf.WriteString(unicodeHex(rune(e.c)))
		}
		buf.WriteString(">\n")
		list = append(list, buf.String())
		buf.Reset()
		if len(list) == 100 {
			writeListTo(&sb, list)
			list = nil
		}
	}
	if len(list) > 0 {
		writeListTo(&sb, list)
		list = nil
	}

	sb.WriteString("endcmap\n")
	sb.WriteString("CMapName currentdict /CMap defineresource pop\n")
	sb.WriteString("end\nend")

	return sb.String()
}

// widthsArray returns the /W array of the font: the widths of all its glyphs,
// or of each run of the glyphs kept, for a subset, its first glyph and its
// widths.
func widthsArray(font *Font, kept []bool) string {
	k := float32(1000.0) / float32(font.unitsPerEm)
	var sb strings.Builder
	if kept == nil {
		sb.WriteString("[0[\n")
		for _, width := range font.advanceWidth {
			sb.WriteString(strconv.Itoa(int(math.Round(float64(float32(k * float32(width)))))))
			sb.WriteString(" ")
		}
		sb.WriteString("]]")
		return sb.String()
	}
	sb.WriteString("[")
	for gid := 0; gid < len(kept) && gid < len(font.advanceWidth); gid++ {
		if !kept[gid] {
			continue
		}
		sb.WriteString("\n")
		sb.WriteString(strconv.Itoa(gid))
		sb.WriteString("[")
		for ; gid < len(kept) && gid < len(font.advanceWidth) && kept[gid]; gid++ {
			sb.WriteString(strconv.Itoa(int(math.Round(float64(float32(k * float32(font.advanceWidth[gid])))))))
			sb.WriteString(" ")
		}
		sb.WriteString("]")
	}
	sb.WriteString("]")
	return sb.String()
}

// isSeldomText returns true for the soft hyphen, the micro sign, the spacing
// modifier letters, the combining marks, the figure dash, the ohm, kelvin and
// angstrom signs, the deprecated angle brackets, the CJK and Kangxi radicals,
// which CJK fonts draw with the glyphs of the ideographs, and the private use
// characters. The micro sign and the three signs are the letters Unicode
// makes them, mu, omega, K and A with a ring, which a font often draws them
// with: such a glyph is copied as the letter, as Greek text needs it.
func isSeldomText(ch int) bool {
	return ch == 0x00AD ||
		ch == 0x00B5 ||
		(ch >= 0x02B0 && ch <= 0x036F) ||
		(ch >= 0x1AB0 && ch <= 0x1AFF) ||
		(ch >= 0x1DC0 && ch <= 0x1DFF) ||
		ch == 0x2012 ||
		(ch >= 0x20D0 && ch <= 0x20FF) ||
		ch == 0x2126 || ch == 0x212A || ch == 0x212B ||
		(ch >= 0x2329 && ch <= 0x232A) ||
		(ch >= 0x2E80 && ch <= 0x2FDF) ||
		(ch >= 0xE000 && ch <= 0xF8FF) ||
		(ch >= 0xFE20 && ch <= 0xFE2F)
}

func writeListTo(sb *strings.Builder, list []string) {
	sb.WriteString(strconv.Itoa(len(list)))
	sb.WriteString(" beginbfchar\n")
	for _, s := range list {
		sb.WriteString(s)
	}
	sb.WriteString("endbfchar\n")
}

// isFontName returns true if the name can be written as a PDF name as it is:
// printable ASCII, and none of the characters that end a name or start an
// escape.
func isFontName(name []byte) bool {
	if len(name) == 0 {
		return false
	}
	for _, b := range name {
		if b < 0x21 || b > 0x7E || strings.IndexByte("()<>[]{}/%#", b) != -1 {
			return false
		}
	}
	return true
}
