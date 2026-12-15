package pdfjet

/**
 * varrvrn.go
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */

import "sort"

// The rvrn feature of a variable font, its required variation alternates:
// glyphs that the font swaps for others at some values of its axes, with
// the FeatureVariations of its GSUB table, where the outlines alone cannot
// make the change. Fraunces draws its "wonky" h, m, n and s by default and
// swaps them for upright ones when WONK is off, and at small optical sizes
// in its lighter weights. A shaper applies rvrn at the font's coordinates
// before any other feature; an instance, which has no coordinates, has it
// applied once: its cmap maps each character to the glyph rvrn swaps in, so
// that PDFjet draws, kerns and joins in ligatures the glyph a browser
// draws. OpenType 1.9, GSUB: FeatureVariations, ConditionSet,
// FeatureTableSubstitution; rvrn in the feature registry.

// rvrnCmap returns the cmap of the instance, when the font's rvrn feature
// swaps glyphs at its coordinates, or nil when it swaps none and the font's
// cmap stays as it is. A font whose GSUB or cmap cannot be read keeps its
// cmap too: rvrn is a refinement, never a reason to refuse the font.
func (in *fontInstancer) rvrnCmap() (cmap []byte) {
	gsub, table, maxp := in.tables["GSUB"], in.tables["cmap"], in.tables["maxp"]
	if gsub == nil || table == nil || maxp == nil {
		return nil
	}
	defer func() {
		if r := recover(); r != nil {
			if _, ok := r.(varFontError); !ok {
				panic(r)
			}
			cmap = nil
		}
	}()
	coords := make([]float64, len(in.axes))
	for i := range in.axes {
		coords[i] = in.axes[i].normalized
	}
	swap := rvrnSubstitutions(gsub, coords, maxp.u16(4))
	if len(swap) == 0 {
		return nil
	}
	chars, gids := readUnicodeCmap(table)
	changed := false
	for i, gid := range gids {
		if to, ok := swap[gid]; ok {
			gids[i] = to
			changed = true
		}
	}
	if !changed {
		return nil
	}
	return writeUnicodeCmap(chars, gids)
}

// rvrnWorkPerByte is the work the rvrn feature may take, per byte of the
// GSUB table, past a floor of rvrnWorkFloor: the conditions checked, the
// glyphs looked up and the glyphs of the coverages read. Fraunces takes a
// few thousand; a GSUB made to take more, as one with thousands of lookups
// that each pass over every glyph, has its rvrn left out, and the font is
// kept as it is.
const (
	rvrnWorkPerByte = 16
	rvrnWorkFloor   = 1 << 20
)

// rvrnWork is the work left to the rvrn feature.
type rvrnWork struct{ left int }

func (w *rvrnWork) spend(n int) {
	w.left -= n
	if w.left < 0 {
		badVarFont("a GSUB table whose rvrn takes more work than its size allows")
	}
}

// rvrnSubstitutions returns the glyphs the rvrn feature swaps at the
// coordinates, normalized after avar, in the order of the fvar axes. The
// first FeatureVariation record whose conditions the coordinates meet
// replaces the lookups of the features it names; the lookups of each rvrn
// feature then apply in the order of the lookup list, each to the glyphs
// the ones before it left. Only single substitutions are applied, which
// are what rvrn holds.
func rvrnSubstitutions(gsub sfntData, coords []float64, numGlyphs int) map[int]int {
	if gsub.u16(0) != 1 {
		return nil
	}
	work := &rvrnWork{rvrnWorkPerByte*len(gsub) + rvrnWorkFloor}
	featureList := gsub.u16(6)
	lookupList := gsub.u16(8)
	// The rvrn features, by their index in the feature list, with the
	// offsets of their feature tables
	features := make(map[int]int)
	count := gsub.u16(featureList)
	for i := 0; i < count; i++ {
		record := featureList + 2 + 6*i
		if string(gsub.slice(record, record+4)) == "rvrn" {
			features[i] = featureList + gsub.u16(record+4)
		}
	}
	if len(features) == 0 {
		return nil
	}
	if gsub.u16(2) >= 1 {
		if variations := gsub.u32(10); variations != 0 {
			for index, at := range matchedFeatureTables(gsub, variations, coords, work) {
				if _, ok := features[index]; ok {
					features[index] = at
				}
			}
		}
	}
	var lookups []int
	for _, at := range features {
		n := gsub.u16(at + 2)
		for j := 0; j < n; j++ {
			lookups = append(lookups, gsub.u16(at+4+2*j))
		}
	}
	sort.Ints(lookups)
	swap := make(map[int]int)
	last := -1
	for _, index := range lookups {
		if index == last {
			continue
		}
		last = index
		if index >= gsub.u16(lookupList) {
			badVarFont("a lookup index past the GSUB lookup list")
		}
		applySingleLookup(gsub, lookupList+gsub.u16(lookupList+2+2*index), numGlyphs, swap, work)
	}
	for from, to := range swap {
		if from == to {
			delete(swap, from)
		}
	}
	return swap
}

// matchedFeatureTables returns, of the first FeatureVariation record whose
// condition set the coordinates meet, the offsets in GSUB of the feature
// tables that replace the features of the feature list, by their index;
// none when no record matches.
func matchedFeatureTables(gsub sfntData, variations int, coords []float64, work *rvrnWork) map[int]int {
	if gsub.u16(variations) != 1 {
		return nil
	}
	records := gsub.u32(variations + 4)
	for i := 0; i < records; i++ {
		record := variations + 8 + 8*i
		conditionSet := gsub.u32(record)
		if conditionSet != 0 && !conditionsMet(gsub, variations+conditionSet, coords, work) {
			continue
		}
		tables := make(map[int]int)
		if substitution := gsub.u32(record + 4); substitution != 0 {
			at := variations + substitution
			n := gsub.u16(at + 4)
			for j := 0; j < n; j++ {
				tables[gsub.u16(at+6+6*j)] = at + gsub.u32(at+8+6*j)
			}
		}
		return tables
	}
	return nil
}

// conditionsMet tells if the coordinates meet each condition of the set: a
// value of its axis in its range, bounds included. A condition of a format
// other than 1, the only one OpenType defines, or of an axis the font has
// not, is not met, as the specification asks.
func conditionsMet(gsub sfntData, set int, coords []float64, work *rvrnWork) bool {
	n := gsub.u16(set)
	for i := 0; i < n; i++ {
		work.spend(1)
		at := set + gsub.u32(set+2+4*i)
		if gsub.u16(at) != 1 {
			return false
		}
		axis := gsub.u16(at + 2)
		if axis >= len(coords) {
			return false
		}
		if v := coords[axis]; v < gsub.f2dot14(at+4) || v > gsub.f2dot14(at+6) {
			return false
		}
	}
	return true
}

// applySingleLookup applies a lookup of single substitutions, of type 1 or
// of type 7 that extends one, to the glyphs: a glyph already swapped is
// looked up as the glyph it became, and the first subtable that covers it
// swaps it. A subtable of another type is passed over, and a substitute
// past the glyphs of the font is not taken.
func applySingleLookup(gsub sfntData, lookup, numGlyphs int, swap map[int]int, work *rvrnWork) {
	lookupType := gsub.u16(lookup)
	var subtables []map[int]int
	n := gsub.u16(lookup + 4)
	for i := 0; i < n; i++ {
		at := lookup + gsub.u16(lookup+6+2*i)
		kind := lookupType
		if kind == 7 {
			if gsub.u16(at) != 1 {
				continue
			}
			kind = gsub.u16(at + 2)
			at += gsub.u32(at + 4)
		}
		if kind == 1 {
			subtables = append(subtables, singleSubstitutions(gsub, at, work))
		}
	}
	if len(subtables) == 0 {
		return
	}
	work.spend(numGlyphs * len(subtables)) // each glyph is looked up in each subtable
	for from := 0; from < numGlyphs; from++ {
		now, ok := swap[from]
		if !ok {
			now = from
		}
		for _, subst := range subtables {
			if to, ok := subst[now]; ok {
				if to < numGlyphs {
					swap[from] = to
				}
				break
			}
		}
	}
}

// singleSubstitutions returns the glyphs a single substitution subtable,
// of format 1 or 2, swaps.
func singleSubstitutions(gsub sfntData, at int, work *rvrnWork) map[int]int {
	format := gsub.u16(at)
	covered := coverageGlyphs(gsub, at+gsub.u16(at+2))
	work.spend(len(covered) + 1)
	subst := make(map[int]int, len(covered))
	switch format {
	case 1:
		delta := gsub.i16(at + 4)
		for _, gid := range covered {
			subst[gid] = (gid + delta) & 0xFFFF
		}
	case 2:
		n := gsub.u16(at + 4)
		for i, gid := range covered {
			if i < n {
				subst[gid] = gsub.u16(at + 6 + 2*i)
			}
		}
	}
	return subst
}

// coverageGlyphs returns the glyphs of a coverage table, in the order of
// their coverage indexes.
func coverageGlyphs(gsub sfntData, at int) []int {
	var glyphs []int
	n := gsub.u16(at + 2)
	switch gsub.u16(at) {
	case 1:
		for i := 0; i < n; i++ {
			glyphs = append(glyphs, gsub.u16(at+4+2*i))
		}
	case 2:
		for i := 0; i < n; i++ {
			record := at + 4 + 6*i
			start, end := gsub.u16(record), gsub.u16(record+2)
			if end < start || len(glyphs)+end-start+1 > 0x10000 {
				badVarFont("a coverage range out of order")
			}
			for gid := start; gid <= end; gid++ {
				glyphs = append(glyphs, gid)
			}
		}
	}
	return glyphs
}

// readUnicodeCmap returns the characters the font maps and their glyphs,
// by character, from its Unicode subtable of format 12 (platform 3,
// encoding 10, or platform 0, encoding 4 or 6), else of format 4 (platform
// 3, encoding 1, or platform 0, encoding 3): the ones PDFjet reads. As
// PDFjet's font reader (otf.go), a group or a segment maps only the
// characters past those of the ones before it: the first wins, and no font
// is read for longer than its characters take, as one whose groups each
// cover all of Unicode would be.
func readUnicodeCmap(cmap sfntData) (chars []int, gids []int) {
	n := cmap.u16(2)
	format12, format4 := -1, -1
	for i := 0; i < n; i++ {
		record := 4 + 8*i
		platform, encoding := cmap.u16(record), cmap.u16(record+2)
		offset := cmap.u32(record + 4)
		full := (platform == 3 && encoding == 10) || (platform == 0 && (encoding == 4 || encoding == 6))
		bmp := (platform == 3 && encoding == 1) || (platform == 0 && encoding == 3)
		if full && format12 == -1 && cmap.u16(offset) == 12 {
			format12 = offset
		} else if bmp && format4 == -1 && cmap.u16(offset) == 4 {
			format4 = offset
		}
	}
	mapped := make(map[int]int)
	if format12 != -1 {
		groups := cmap.u32(format12 + 12)
		next := 0
		for i := 0; i < groups; i++ {
			record := format12 + 16 + 12*i
			start, end, gid := cmap.u32(record), cmap.u32(record+4), cmap.u32(record+8)
			if end < start || end > 0x10FFFF {
				badVarFont("a cmap group out of order")
			}
			for c := max(start, next); c <= end; c++ {
				mapped[c] = gid + c - start
			}
			next = max(next, end+1)
		}
	} else if format4 != -1 {
		segCount := cmap.u16(format4+6) / 2
		ends := format4 + 14
		starts := ends + 2*segCount + 2
		deltas := starts + 2*segCount
		ranges := deltas + 2*segCount
		next := 0
		for i := 0; i < segCount; i++ {
			start, end := cmap.u16(starts+2*i), cmap.u16(ends+2*i)
			delta, rangeOffset := cmap.u16(deltas+2*i), cmap.u16(ranges+2*i)
			for c := max(start, next); c <= end && c != 0xFFFF; c++ {
				gid := 0
				if rangeOffset == 0 {
					gid = (c + delta) & 0xFFFF
				} else if g := cmap.u16(ranges + 2*i + rangeOffset + 2*(c-start)); g != 0 {
					gid = (g + delta) & 0xFFFF
				}
				if gid != 0 {
					mapped[c] = gid
				}
			}
			next = max(next, end+1)
		}
	} else {
		badVarFont("no Unicode cmap subtable")
	}
	for c := range mapped {
		chars = append(chars, c)
	}
	sort.Ints(chars)
	gids = make([]int, len(chars))
	for i, c := range chars {
		gids[i] = mapped[c]
	}
	return chars, gids
}

// writeUnicodeCmap returns a cmap table of the characters, in order, and
// their glyphs: a format 4 subtable of the characters of the Basic
// Multilingual Plane (platform 3, encoding 1) and a format 12 subtable of
// all (platform 3, encoding 10). A format 4 subtable larger than its 16-bit
// length allows is left out; PDFjet reads the format 12 one alone too.
func writeUnicodeCmap(chars, gids []int) []byte {
	// The runs of characters whose glyphs follow one another
	type run struct{ start, end, gid int }
	var runs []run
	for i, c := range chars {
		if k := len(runs) - 1; k >= 0 && runs[k].end == c-1 && runs[k].gid+c-runs[k].start == gids[i] {
			runs[k].end = c
		} else {
			runs = append(runs, run{c, c, gids[i]})
		}
	}
	var format4 []byte
	var bmp []run
	for _, r := range runs {
		if r.start > 0xFFFE {
			break
		}
		if r.end > 0xFFFE {
			r.end = 0xFFFE
		}
		bmp = append(bmp, r)
	}
	bmp = append(bmp, run{0xFFFF, 0xFFFF, 0}) // The segment that ends the subtable
	segCount := len(bmp)
	if length := 16 + 8*segCount; length <= 0xFFFF {
		entrySelector := 0
		for 1<<(entrySelector+1) <= segCount {
			entrySelector++
		}
		searchRange := 2 << entrySelector
		format4 = appendU16(format4, 4)
		format4 = appendU16(format4, length)
		format4 = appendU16(format4, 0) // language
		format4 = appendU16(format4, 2*segCount)
		format4 = appendU16(format4, searchRange)
		format4 = appendU16(format4, entrySelector)
		format4 = appendU16(format4, 2*segCount-searchRange)
		for _, r := range bmp {
			format4 = appendU16(format4, r.end)
		}
		format4 = appendU16(format4, 0) // reservedPad
		for _, r := range bmp {
			format4 = appendU16(format4, r.start)
		}
		for _, r := range bmp {
			delta := (r.gid - r.start) & 0xFFFF
			if r.start == 0xFFFF {
				delta = 1 // 0xFFFF maps to glyph 0
			}
			format4 = appendU16(format4, delta)
		}
		for range bmp {
			format4 = appendU16(format4, 0) // idRangeOffset
		}
	}
	var format12 []byte
	format12 = appendU16(format12, 12)
	format12 = appendU16(format12, 0)
	format12 = appendU32(format12, 16+12*len(runs))
	format12 = appendU32(format12, 0) // language
	format12 = appendU32(format12, len(runs))
	for _, r := range runs {
		format12 = appendU32(format12, r.start)
		format12 = appendU32(format12, r.end)
		format12 = appendU32(format12, r.gid)
	}
	subtables := 1
	if format4 != nil {
		subtables = 2
	}
	var cmap []byte
	cmap = appendU16(cmap, 0)
	cmap = appendU16(cmap, subtables)
	offset := 4 + 8*subtables
	if format4 != nil {
		cmap = appendU16(cmap, 3)
		cmap = appendU16(cmap, 1)
		cmap = appendU32(cmap, offset)
		offset += len(format4)
	}
	cmap = appendU16(cmap, 3)
	cmap = appendU16(cmap, 10)
	cmap = appendU32(cmap, offset)
	cmap = append(cmap, format4...)
	return append(cmap, format12...)
}
