// ligature.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import "sync"

// ligatures are the standard ligatures of the font, fi, fl, ffi and the
// others its designer drew: the LigatureSubst lookups (type 4, and type 4 in
// an extension lookup, type 7) of the liga feature of its GSUB table.
// Font.SetLigatures(true) turns them on; off, which they are unless asked
// for, nothing is read and nothing is slower. Contextual and discretionary
// ligatures (calt, clig, dlig) are not read.
//
// The table is read when the ligatures are turned on, once, under a
// sync.Once, so that text is measured with them from any number of
// goroutines, and within the same limit of work as the GPOS table, read with
// the same reader: GSUB has the script, feature and lookup lists of GPOS.
type ligatures struct {
	gsub    gpos // The GSUB table, read with the reader of GPOS
	once    sync.Once
	lookups []ligatureLookup // The liga feature's lookups, in their order
	// A bit for each glyph that begins a ligature of any lookup, so that
	// text with none of them is drawn as it is without ligatures
	firsts []uint64
	// A bit for each glyph a ligature is drawn with
	glyphs []uint64
	// A bit for each glyph after the first of a ligature, so that a text
	// can be measured a word at a time when no ligature takes in the space
	parts []uint64
}

// ligatureLookup is a LigatureSubst lookup: by the first glyph of a
// ligature, the ligatures it begins, in the order of the font, which puts
// the one to prefer first, ffi before ff.
type ligatureLookup map[int][]ligature

// ligature is a ligature glyph and the glyphs after the first it stands for.
type ligature struct {
	glyph      int
	components []int
}

// maxLigatureComponents is the most glyphs a ligature is read with: the
// ligatures of the fonts PDFjet ships are of 2 to 4, and a component count
// of the table past it is of no font.
const maxLigatureComponents = 16

// newLigatures returns the ligatures of the font data, from its GSUB table,
// at its offset and of its length; nil when the font has none.
func newLigatures(buf []byte, gsubTable *fontTable, numGlyphs int) *ligatures {
	if gsubTable == nil {
		return nil
	}
	return &ligatures{gsub: *newGpos(buf, gsubTable.offset, gsubTable.length, numGlyphs)}
}

// read reads the table, the first time it is called, and returns the
// ligatures.
func (l *ligatures) read() *ligatures {
	l.once.Do(func() {
		l.gsub.gposWork = maxGposWork
		l.readLigaFeature()
	})
	return l
}

// begins returns true if a ligature begins with the glyph.
func (l *ligatures) begins(gid int) bool {
	return gid >= 0 && gid>>6 < len(l.firsts) && l.firsts[gid>>6]&(1<<(gid&63)) != 0
}

// takesIn returns true if a ligature is drawn of the glyph: it begins one,
// or is one of the glyphs after the first.
func (l *ligatures) takesIn(gid int) bool {
	return l.begins(gid) || (gid >= 0 && gid>>6 < len(l.parts) && l.parts[gid>>6]&(1<<(gid&63)) != 0)
}

// isLigature returns true if the glyph is drawn for a ligature.
func (l *ligatures) isLigature(gid int) bool {
	return gid >= 0 && gid>>6 < len(l.glyphs) && l.glyphs[gid>>6]&(1<<(gid&63)) != 0
}

// mark sets the bit of the glyph, and returns false, with nothing set, when
// there is not the work left for the words it adds to the bits.
func (l *ligatures) mark(bits *[]uint64, gid int) bool {
	if gid>>6 >= len(*bits) {
		if !l.gsub.grow(len(*bits), gid>>6+1, 1) {
			return false
		}
		*bits = append(*bits, make([]uint64, gid>>6+1-len(*bits))...)
	}
	(*bits)[gid>>6] |= 1 << (gid & 63)
	return true
}

// readLigaFeature reads the lookups of the liga feature of every script's
// default language, as the kerning reads those of kern.
func (l *ligatures) readLigaFeature() {
	g := &l.gsub
	if g.end-g.start < 10 {
		return
	}
	featureList := g.start + g.uint16At(g.start+6)
	lookupList := g.start + g.uint16At(g.start+8)
	featureCount := g.uint16At(featureList)
	lookupCount := g.uint16At(lookupList)
	defaults := defaultFeatures(g, featureCount)
	liga := make([]bool, lookupCount)
	for i := 0; i < featureCount && g.gposWork > 0; i++ {
		g.gposWork--
		if !defaults[i] {
			continue
		}
		record := featureList + 2 + 6*i
		if g.uint16At(record) != 0x6C69 || g.uint16At(record+2) != 0x6761 { // "liga"
			continue
		}
		feature := featureList + g.uint16At(record+4)
		indexCount := min(g.uint16At(feature+2), g.gposWork)
		g.gposWork -= indexCount
		for j := 0; j < indexCount; j++ {
			if index := g.uint16At(feature + 4 + 2*j); index < lookupCount {
				liga[index] = true
			}
		}
	}
	for i := 0; i < lookupCount && g.gposWork > 0; i++ {
		if !liga[i] {
			continue
		}
		lookup := lookupList + g.uint16At(lookupList+2+2*i)
		lookupType := g.uint16At(lookup)
		subTableCount := g.uint16At(lookup + 4)
		ligatures := make(ligatureLookup)
		// A subtable the lookup names again is read once: the second time it
		// has no ligature the first did not.
		offsetsRead := make(map[int]bool)
		for j := 0; j < subTableCount && g.gposWork > 0; j++ {
			g.gposWork--
			subTable := lookup + g.uint16At(lookup+6+2*j)
			subTableType := lookupType
			if subTableType == 7 {
				// An extension lookup holds the subtable at an offset of 32
				// bits, read unsigned, as GPOS's extension lookups are read.
				subTableType = g.uint16At(subTable + 2)
				extension := int64(g.uint16At(subTable+4))<<16 | int64(g.uint16At(subTable+6))
				if extension >= int64(g.end-subTable) {
					continue
				}
				subTable += int(extension)
			}
			if subTableType != 4 || offsetsRead[subTable] || g.uint16At(subTable) != 1 {
				continue
			}
			offsetsRead[subTable] = true
			l.readLigatureSubst(subTable, ligatures)
		}
		if len(ligatures) > 0 {
			l.lookups = append(l.lookups, ligatures)
		}
	}
}

// readLigatureSubst reads a LigatureSubst subtable, format 1, into the
// lookup's ligatures: of each glyph of its coverage table, its ligature set,
// after those of the earlier subtables of the lookup that cover the glyph, as
// a lookup tries its subtables in their order until one applies: fi in one
// and ffi in the next, both are drawn.
func (l *ligatures) readLigatureSubst(subTable int, lookup ligatureLookup) {
	g := &l.gsub
	firsts := g.coverageGlyphs(subTable + g.uint16At(subTable+2))
	setCount := g.uint16At(subTable + 4)
	for i, first := range firsts {
		if i >= setCount || g.gposWork <= 0 {
			return
		}
		if !g.isGlyph(first) {
			continue
		}
		set := subTable + g.uint16At(subTable+6+2*i)
		count := min(g.uint16At(set), g.gposWork)
		g.gposWork -= count
		var list []ligature
		for j := 0; j < count; j++ {
			at := set + g.uint16At(set+2+2*j)
			glyph := g.uint16At(at)
			componentCount := g.uint16At(at + 2)
			if componentCount < 2 || componentCount > maxLigatureComponents || !g.isGlyph(glyph) {
				continue
			}
			g.gposWork -= componentCount
			components := make([]int, componentCount-1)
			valid := true
			for k := range components {
				components[k] = g.uint16At(at + 4 + 2*k)
				valid = valid && g.isGlyph(components[k]) && l.mark(&l.parts, components[k])
			}
			if !valid || !l.mark(&l.glyphs, glyph) {
				continue
			}
			list = append(list, ligature{glyph: glyph, components: components})
		}
		if len(list) > 0 && l.mark(&l.firsts, first) {
			lookup[first] = append(lookup[first], list...)
		}
	}
}

// ligatedGlyph is a glyph drawn and the characters it is drawn for, those of
// the text from start to end, more than one for a ligature.
type ligatedGlyph struct {
	gid, start, end int
}

// isLigatable returns true if a ligature can be drawn for the character: a
// Latin, Greek, Cyrillic or Armenian letter, a digit or a sign of left to
// right text, below the Hebrew block or among the Latin and Greek ones after
// it. The
// letters of the other scripts are drawn as shaping places them, and a mark
// is placed by the GPOS table, so neither is drawn in a ligature.
func isLigatable(c rune) bool {
	return c < 0x0590 || (c >= 0x1E00 && c <= 0x1FFF)
}

// ligated returns the glyphs the text is drawn with, its ligatures drawn,
// and true; or nil and false when no ligature is drawn in it. A character
// that is not drawn, as a soft hyphen, and one that is not isLigatable, ends
// the run of glyphs a ligature is drawn of.
func (font *Font) ligated(runes []rune) ([]ligatedGlyph, bool) {
	l := font.ligatureTables.read()
	found := false
	for _, c := range runes {
		gid, drawn := font.drawnGlyph(c)
		if drawn && isLigatable(c) && l.begins(gid) {
			found = true
			break
		}
	}
	if !found {
		return nil, false
	}
	glyphs := make([]ligatedGlyph, 0, len(runes))
	// A glyph that ends the run of glyphs a ligature is drawn of before it:
	// one after a character not drawn, and one of a character, or after one,
	// that is not isLigatable
	breaks := make([]bool, 0, len(runes))
	broken := false
	for i, c := range runes {
		gid, drawn := font.drawnGlyph(c)
		if !drawn {
			broken = true
			continue
		}
		glyphs = append(glyphs, ligatedGlyph{gid: gid, start: i, end: i + 1})
		breaks = append(breaks, broken || !isLigatable(c))
		broken = !isLigatable(c)
	}
	ligated := false
	// Each lookup in one pass over the glyphs, a ligature written in place
	// of the glyphs it is drawn of: the glyphs taken out of the slice for
	// each ligature made the text's time the square of its length, 79 s for
	// 700,000 characters (11 December 2026)
	for _, lookup := range l.lookups {
		w := 0
		for i := 0; i < len(glyphs); {
			g := glyphs[i]
			// Most glyphs begin no ligature: the bit of the glyph, before
			// the lookup's map is looked in
			if l.begins(g.gid) && isLigatable(runes[g.start]) {
				if lig, ok := ligatureAt(lookup[g.gid], glyphs, breaks, i); ok {
					n := len(lig.components)
					glyphs[w] = ligatedGlyph{gid: lig.glyph, start: g.start, end: glyphs[i+n].end}
					breaks[w] = breaks[i]
					w++
					i += n + 1
					ligated = true
					continue
				}
			}
			glyphs[w] = g
			breaks[w] = breaks[i]
			w++
			i++
		}
		glyphs = glyphs[:w]
		breaks = breaks[:w]
	}
	if !ligated {
		return nil, false
	}
	return glyphs, true
}

// ligatureAt returns the first of the ligatures that the glyphs from i are
// drawn of: its glyphs after the first, with no break before any of them.
func ligatureAt(ligatures []ligature, glyphs []ligatedGlyph, breaks []bool, i int) (ligature, bool) {
	for _, lig := range ligatures {
		n := len(lig.components)
		if i+n >= len(glyphs) {
			continue
		}
		match := true
		for k, component := range lig.components {
			if breaks[i+1+k] || glyphs[i+1+k].gid != component {
				match = false
				break
			}
		}
		if match {
			return lig, true
		}
	}
	return ligature{}, false
}

// ligatedText is ligated of the text drawn by Page with the font, when the
// font's ligatures are on and the text needs no shaping, which places its
// glyphs as they are.
func (font *Font) ligatedText(text string) ([]ligatedGlyph, bool) {
	if !font.ligates() {
		return nil, false
	}
	return font.ligatedRunes([]rune(text))
}

// ligatedRunes is ligatedText of the characters of the text.
func (font *Font) ligatedRunes(runes []rune) ([]ligatedGlyph, bool) {
	if !font.ligates() || needsShaping(font, runes) {
		return nil, false
	}
	return font.ligated(runes)
}

// ligatedAdvance returns the advance of the glyphs, with their kerning, in
// font units, as StringWidth measures text drawn with ligatures.
func (font *Font) ligatedAdvance(glyphs []ligatedGlyph) int {
	advance := 0
	kerns := font.kerns()
	for i, g := range glyphs {
		advance += font.glyphAdvance(g.gid)
		if kerns && i > 0 {
			advance += font.glyphKerning(glyphs[i-1].gid, g.gid)
		}
	}
	return advance
}
