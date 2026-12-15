/*
 * FontInstancerRvrn.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */

// The rvrn feature of a variable font, its required variation alternates:
// glyphs that the font swaps for others at some values of its axes, with the
// FeatureVariations of its GSUB table, where the outlines alone cannot make
// the change. Fraunces draws its "wonky" h, m, n and s by default and swaps
// them for upright ones when WONK is off, and at its smallest optical sizes.
// A shaper applies rvrn at the font's coordinates before any other feature;
// an instance, which has no coordinates, has it applied once: its cmap maps
// each character to the glyph rvrn swaps in, so that PDFjet draws, kerns and
// joins in ligatures the glyph a browser draws. OpenType 1.9, GSUB:
// FeatureVariations, ConditionSet, FeatureTableSubstitution; rvrn in the
// feature registry. As src/varrvrn.go. Offsets are reckoned in Int64, so
// that none overflows where Int is 32 bits.
extension VFInstancer {
    // The cmap of the instance, when the font's rvrn feature swaps glyphs at
    // its coordinates; nil when it swaps none and the font's cmap stays as it
    // is. A font whose GSUB or cmap cannot be read keeps its cmap too: rvrn
    // is a refinement, never a reason to refuse the font.
    func rvrnCmap() -> [UInt8]? {
        guard let gsub = table("GSUB"), let cmap = table("cmap"), let maxp = table("maxp") else {
            return nil
        }
        do {
            let swap = try rvrnSubstitutions(gsub, coords, Int(try maxp.u16(4)))
            if swap.isEmpty {
                return nil
            }
            var mapped = try readUnicodeCmap(cmap)
            var changed = false
            for i in mapped.indices {
                if let to = swap[mapped[i].1] {
                    mapped[i].1 = to
                    changed = true
                }
            }
            return changed ? writeUnicodeCmap(mapped) : nil
        } catch {
            return nil
        }
    }
}

// The work the rvrn feature may take, per byte of the GSUB table, past a
// floor: the conditions checked, the glyphs looked up and the glyphs of the
// coverages read. Fraunces takes a few thousand; a GSUB made to take more, as
// one with thousands of lookups that each pass over every glyph, has its rvrn
// left out, and the font is kept as it is. As Go.
let rvrnWorkPerByte: Int64 = 16
let rvrnWorkFloor: Int64 = 1 << 20

// The work left to the rvrn feature
final class RvrnWork {
    private var left: Int64

    init(_ left: Int64) {
        self.left = left
    }

    func spend(_ n: Int64) throws {
        left -= n
        if left < 0 {
            throw badVarFont("a GSUB table whose rvrn takes more work than its size allows")
        }
    }
}

// The glyphs the rvrn feature swaps at the coordinates, normalized after avar
// in the order of the fvar axes. The first FeatureVariation record whose
// conditions the coordinates meet replaces the lookups of the features it
// names; the lookups of each rvrn feature then apply in the order of the
// lookup list, each to the glyphs the ones before it left. Only single
// substitutions are applied, which are what rvrn holds.
func rvrnSubstitutions(_ gsub: VFData, _ coords: [Double], _ numGlyphs: Int) throws -> [Int: Int] {
    var swap: [Int: Int] = [:]
    if try gsub.u16(0) != 1 {
        return swap
    }
    let work = RvrnWork(rvrnWorkPerByte * gsub.len + rvrnWorkFloor)
    let featureList = try gsub.u16(6)
    let lookupList = try gsub.u16(8)
    // The rvrn features, by their index in the feature list, with the offsets
    // of their feature tables
    var features: [Int: Int64] = [:]
    let count = try gsub.u16(featureList)
    var i: Int64 = 0
    while i < count {
        let record = featureList + 2 + 6 * i
        if try gsub.u8(record) == 0x72 && gsub.u8(record + 1) == 0x76
            && gsub.u8(record + 2) == 0x72 && gsub.u8(record + 3) == 0x6E {
            features[Int(i)] = featureList + (try gsub.u16(record + 4))
        }
        i += 1
    }
    if features.isEmpty {
        return swap
    }
    if try gsub.u16(2) >= 1 {
        let variations = try gsub.u32(10)
        if variations != 0 {
            for (index, at) in try rvrnMatchedFeatureTables(gsub, variations, coords, work)
                where features[index] != nil {
                features[index] = at
            }
        }
    }
    var lookups = Set<Int>()
    for at in features.values {
        let n = try gsub.u16(at + 2)
        var j: Int64 = 0
        while j < n {
            lookups.insert(Int(try gsub.u16(at + 4 + 2 * j)))
            j += 1
        }
    }
    for index in lookups.sorted() {
        if Int64(index) >= (try gsub.u16(lookupList)) {
            throw badVarFont("a lookup index past the GSUB lookup list")
        }
        let lookup = lookupList + (try gsub.u16(lookupList + 2 + 2 * Int64(index)))
        try rvrnApplySingleLookup(gsub, lookup, numGlyphs, &swap, work)
    }
    for (from, to) in swap where from == to {
        swap[from] = nil
    }
    return swap
}

// Of the first FeatureVariation record whose condition set the coordinates
// meet, the offsets in GSUB of the feature tables that replace the features
// of the feature list, by their index; none when no record matches.
func rvrnMatchedFeatureTables(_ gsub: VFData, _ variations: Int64, _ coords: [Double],
                              _ work: RvrnWork) throws -> [Int: Int64] {
    var tables: [Int: Int64] = [:]
    if try gsub.u16(variations) != 1 {
        return tables
    }
    let records = try gsub.u32(variations + 4)
    var i: Int64 = 0
    while i < records {
        let record = variations + 8 + 8 * i
        i += 1
        let conditionSet = try gsub.u32(record)
        if try conditionSet != 0 && !rvrnConditionsMet(gsub, variations + conditionSet, coords, work) {
            continue
        }
        let substitution = try gsub.u32(record + 4)
        if substitution != 0 {
            let at = variations + substitution
            let n = try gsub.u16(at + 4)
            var j: Int64 = 0
            while j < n {
                tables[Int(try gsub.u16(at + 6 + 6 * j))] = at + (try gsub.u32(at + 8 + 6 * j))
                j += 1
            }
        }
        return tables
    }
    return tables
}

// Whether the coordinates meet each condition of the set: a value of its axis
// in its range, bounds included. A condition of a format other than 1, the
// only one OpenType defines, or of an axis the font has not, is not met, as
// the specification asks.
func rvrnConditionsMet(_ gsub: VFData, _ set: Int64, _ coords: [Double], _ work: RvrnWork) throws -> Bool {
    let n = try gsub.u16(set)
    var i: Int64 = 0
    while i < n {
        try work.spend(1)
        let at = set + (try gsub.u32(set + 2 + 4 * i))
        i += 1
        if try gsub.u16(at) != 1 {
            return false
        }
        let axis = try gsub.u16(at + 2)
        if axis >= Int64(coords.count) {
            return false
        }
        let v = coords[Int(axis)]
        if try v < gsub.f2dot14(at + 4) || v > gsub.f2dot14(at + 6) {
            return false
        }
    }
    return true
}

// Applies a lookup of single substitutions, of type 1 or of type 7 that
// extends one, to the glyphs: a glyph already swapped is looked up as the
// glyph it became, and the first subtable that covers it swaps it. A subtable
// of another type is passed over, and a substitute past the glyphs of the
// font is not taken.
func rvrnApplySingleLookup(_ gsub: VFData, _ lookup: Int64, _ numGlyphs: Int, _ swap: inout [Int: Int],
                           _ work: RvrnWork) throws {
    let lookupType = try gsub.u16(lookup)
    var subtables: [[Int: Int]] = []
    let n = try gsub.u16(lookup + 4)
    var i: Int64 = 0
    while i < n {
        var at = lookup + (try gsub.u16(lookup + 6 + 2 * i))
        i += 1
        var kind = lookupType
        if kind == 7 {
            if try gsub.u16(at) != 1 {
                continue
            }
            kind = try gsub.u16(at + 2)
            at += try gsub.u32(at + 4)
        }
        if kind == 1 {
            subtables.append(try rvrnSingleSubstitutions(gsub, at, work))
        }
    }
    if subtables.isEmpty {
        return
    }
    try work.spend(Int64(numGlyphs) * Int64(subtables.count)) // each glyph is looked up in each subtable
    for from in 0..<numGlyphs {
        let now = swap[from] ?? from
        for subst in subtables {
            if let to = subst[now] {
                if to < numGlyphs {
                    swap[from] = to
                }
                break
            }
        }
    }
}

// The glyphs a single substitution subtable, of format 1 or 2, swaps
func rvrnSingleSubstitutions(_ gsub: VFData, _ at: Int64, _ work: RvrnWork) throws -> [Int: Int] {
    let format = try gsub.u16(at)
    let covered = try rvrnCoverageGlyphs(gsub, at + (try gsub.u16(at + 2)))
    try work.spend(Int64(covered.count) + 1)
    var subst: [Int: Int] = [:]
    if format == 1 {
        let delta = try gsub.i16(at + 4)
        for gid in covered {
            subst[gid] = Int((Int64(gid) + delta) & 0xFFFF)
        }
    } else if format == 2 {
        let n = try gsub.u16(at + 4)
        for (i, gid) in covered.enumerated() where Int64(i) < n {
            subst[gid] = Int(try gsub.u16(at + 6 + 2 * Int64(i)))
        }
    }
    return subst
}

// The glyphs of a coverage table, in the order of their coverage indexes
func rvrnCoverageGlyphs(_ gsub: VFData, _ at: Int64) throws -> [Int] {
    var glyphs: [Int] = []
    let n = try gsub.u16(at + 2)
    let format = try gsub.u16(at)
    var i: Int64 = 0
    if format == 1 {
        while i < n {
            glyphs.append(Int(try gsub.u16(at + 4 + 2 * i)))
            i += 1
        }
    } else if format == 2 {
        while i < n {
            let record = at + 4 + 6 * i
            i += 1
            let start = Int(try gsub.u16(record))
            let end = Int(try gsub.u16(record + 2))
            if end < start || glyphs.count + end - start + 1 > 0x10000 {
                throw badVarFont("a coverage range out of order")
            }
            glyphs.append(contentsOf: start...end)
        }
    }
    return glyphs
}

// The characters the font maps and their glyphs, by character, from its
// Unicode subtable of format 12 (platform 3, encoding 10, or platform 0,
// encoding 4 or 6), else of format 4 (platform 3, encoding 1, or platform 0,
// encoding 3): the ones PDFjet reads. As PDFjet's font reader, a group or a
// segment maps only the characters past those of the ones before it: the
// first wins, and no font is read for longer than its characters take, as one
// whose groups each cover all of Unicode would be.
func readUnicodeCmap(_ cmap: VFData) throws -> [(Int, Int)] {
    let n = try cmap.u16(2)
    var format12: Int64 = -1
    var format4: Int64 = -1
    var i: Int64 = 0
    while i < n {
        let record = 4 + 8 * i
        i += 1
        let platform = try cmap.u16(record)
        let encoding = try cmap.u16(record + 2)
        let offset = try cmap.u32(record + 4)
        let full = (platform == 3 && encoding == 10) || (platform == 0 && (encoding == 4 || encoding == 6))
        let bmp = (platform == 3 && encoding == 1) || (platform == 0 && encoding == 3)
        if try full && format12 == -1 && cmap.u16(offset) == 12 {
            format12 = offset
        } else if try bmp && format4 == -1 && cmap.u16(offset) == 4 {
            format4 = offset
        }
    }
    var mapped: [Int: Int] = [:]
    if format12 != -1 {
        let groups = try cmap.u32(format12 + 12)
        var next: Int64 = 0
        var g: Int64 = 0
        while g < groups {
            let record = format12 + 16 + 12 * g
            g += 1
            let start = try cmap.u32(record)
            let end = try cmap.u32(record + 4)
            let gid = try cmap.u32(record + 8)
            if end < start || end > 0x10FFFF {
                throw badVarFont("a cmap group out of order")
            }
            var c = Swift.max(start, next)
            while c <= end {
                mapped[Int(c)] = Int(gid + c - start)
                c += 1
            }
            next = Swift.max(next, end + 1)
        }
    } else if format4 != -1 {
        let segCount = try cmap.u16(format4 + 6) / 2
        let ends = format4 + 14
        let starts = ends + 2 * segCount + 2
        let deltas = starts + 2 * segCount
        let ranges = deltas + 2 * segCount
        var next: Int64 = 0
        var s: Int64 = 0
        while s < segCount {
            let start = try cmap.u16(starts + 2 * s)
            let end = try cmap.u16(ends + 2 * s)
            let delta = try cmap.u16(deltas + 2 * s)
            let rangeOffset = try cmap.u16(ranges + 2 * s)
            var c = Swift.max(start, next)
            while c <= end && c != 0xFFFF {
                var gid: Int64 = 0
                if rangeOffset == 0 {
                    gid = (c + delta) & 0xFFFF
                } else {
                    let g = try cmap.u16(ranges + 2 * s + rangeOffset + 2 * (c - start))
                    if g != 0 {
                        gid = (g + delta) & 0xFFFF
                    }
                }
                if gid != 0 {
                    mapped[Int(c)] = Int(gid)
                }
                c += 1
            }
            next = Swift.max(next, end + 1)
            s += 1
        }
    } else {
        throw badVarFont("no Unicode cmap subtable")
    }
    return mapped.keys.sorted().map { ($0, mapped[$0]!) }
}

// A cmap table of the characters, in order, and their glyphs: a format 4
// subtable of the characters of the Basic Multilingual Plane (platform 3,
// encoding 1) and a format 12 subtable of all (platform 3, encoding 10). A
// format 4 subtable larger than its 16-bit length allows is left out; PDFjet
// reads the format 12 one alone too.
func writeUnicodeCmap(_ mapped: [(Int, Int)]) -> [UInt8] {
    // The runs of characters whose glyphs follow one another: start, end, glyph
    var runs: [(Int, Int, Int)] = []
    for (c, gid) in mapped {
        if let last = runs.last, last.1 == c - 1, last.2 + c - last.0 == gid {
            runs[runs.count - 1].1 = c
        } else {
            runs.append((c, c, gid))
        }
    }
    var bmp: [(Int, Int, Int)] = []
    for r in runs {
        if r.0 > 0xFFFE {
            break
        }
        bmp.append((r.0, Swift.min(r.1, 0xFFFE), r.2))
    }
    bmp.append((0xFFFF, 0xFFFF, 0)) // The segment that ends the subtable
    let segCount = bmp.count
    var format4: [UInt8]?
    let length = 16 + 8 * segCount
    if length <= 0xFFFF {
        var t: [UInt8] = []
        var entrySelector = 0
        while 1 << (entrySelector + 1) <= segCount {
            entrySelector += 1
        }
        let searchRange = 2 << entrySelector
        cmapU16(&t, 4)
        cmapU16(&t, length)
        cmapU16(&t, 0) // language
        cmapU16(&t, 2 * segCount)
        cmapU16(&t, searchRange)
        cmapU16(&t, entrySelector)
        cmapU16(&t, 2 * segCount - searchRange)
        for r in bmp {
            cmapU16(&t, r.1)
        }
        cmapU16(&t, 0) // reservedPad
        for r in bmp {
            cmapU16(&t, r.0)
        }
        for r in bmp {
            cmapU16(&t, r.0 == 0xFFFF ? 1 : (r.2 - r.0) & 0xFFFF) // 0xFFFF maps to glyph 0
        }
        for _ in 0..<segCount {
            cmapU16(&t, 0) // idRangeOffset
        }
        format4 = t
    }
    var format12: [UInt8] = []
    cmapU16(&format12, 12)
    cmapU16(&format12, 0)
    cmapU32(&format12, 16 + 12 * runs.count)
    cmapU32(&format12, 0) // language
    cmapU32(&format12, runs.count)
    for r in runs {
        cmapU32(&format12, r.0)
        cmapU32(&format12, r.1)
        cmapU32(&format12, r.2)
    }
    let subtables = format4 != nil ? 2 : 1
    var cmap: [UInt8] = []
    cmapU16(&cmap, 0)
    cmapU16(&cmap, subtables)
    var offset = 4 + 8 * subtables
    if let f = format4 {
        cmapU16(&cmap, 3)
        cmapU16(&cmap, 1)
        cmapU32(&cmap, offset)
        offset += f.count
    }
    cmapU16(&cmap, 3)
    cmapU16(&cmap, 10)
    cmapU32(&cmap, offset)
    if let f = format4 {
        cmap += f
    }
    cmap += format12
    return cmap
}

private func cmapU16(_ b: inout [UInt8], _ v: Int) {
    b.append(UInt8(truncatingIfNeeded: v >> 8))
    b.append(UInt8(truncatingIfNeeded: v))
}

// Where Int is 32 bits, a value of 2^31 or more would not fit it: none of
// a cmap is as large, as the characters end at 0x10FFFF.
private func cmapU32(_ b: inout [UInt8], _ v: Int) {
    cmapU16(&b, v >> 16 & 0xFFFF)
    cmapU16(&b, v & 0xFFFF)
}
