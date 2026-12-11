/**
 * Ligature.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

// The standard ligatures of the font, fi, fl, ffi and the others its designer
// drew: the LigatureSubst lookups (type 4, and type 4 in an extension lookup,
// type 7) of the liga feature of its GSUB table. Font.setLigatures(true) turns
// them on; off, which they are unless asked for, nothing is read and nothing
// is slower. Contextual and discretionary ligatures (calt, clig, dlig) are not
// read.
//
// The table is read when the ligatures are turned on, once, under a lock, so
// that text is measured with them from any number of threads, and within the
// same limit of work as the GPOS table, read with the same reader: GSUB has
// the script, feature and lookup lists of GPOS.
final class Ligatures {
    private let gsubTable: GPOS     // The GSUB table, read with the reader of GPOS
    private var read = false        // Set last, once the table is read
    private let readLock = NSLock()
    // The liga feature's lookups, in their order
    private(set) var lookups = [Lookup]()
    // A bit for each glyph that begins a ligature of any lookup, so that text
    // with none of them is drawn as it is without ligatures
    private var firsts = [UInt64]()
    // A bit for each glyph a ligature is drawn with
    private var glyphs = [UInt64]()
    // A bit for each glyph after the first of a ligature, so that a text can
    // be measured a word at a time when no ligature takes in the space; not
    // private, so that a test can mark the space
    var parts = [UInt64]()

    // A LigatureSubst lookup: by the first glyph of a ligature, the ligatures
    // it begins, in the order of the font, which puts the one to prefer
    // first, ffi before ff.
    typealias Lookup = [Int: [Ligature]]

    // A ligature glyph and the glyphs after the first it stands for.
    struct Ligature {
        let glyph: Int
        let components: [Int]
    }

    // The most glyphs a ligature is read with: the ligatures of the fonts
    // PDFjet ships are of 2 to 4, and a component count of the table past it
    // is of no font.
    static let maxLigatureComponents = 16

    private init(_ gsubTable: GPOS) {
        self.gsubTable = gsubTable
    }

    // Returns the ligatures of the font, from its GSUB table; nil when the
    // font has none.
    static func of(_ gsub: GPOS?) -> Ligatures? {
        guard let gsub = gsub else {
            return nil
        }
        return Ligatures(gsub)
    }

    // Reads the table, the first time it is called, and returns the
    // ligatures.
    @discardableResult
    func readTables() -> Ligatures {
        readLock.lock()
        defer { readLock.unlock() }
        if !read {
            let table = gsubTable
            var reader = Reader(gsub: GPOS.Reader(
                    buf: table.buf, start: table.start, end: table.end, numGlyphs: table.numGlyphs))
            reader.readLigaFeature()
            lookups = reader.lookups
            firsts = reader.firsts
            glyphs = reader.glyphs
            parts = reader.parts
            read = true
        }
        return self
    }

    // Returns true if a ligature begins with the glyph.
    func begins(_ gid: Int) -> Bool {
        return Kerning.hasBit(firsts, gid)
    }

    // Returns true if a ligature is drawn of the glyph: it begins one, or is
    // one of the glyphs after the first.
    func takesIn(_ gid: Int) -> Bool {
        return begins(gid) || Kerning.hasBit(parts, gid)
    }

    // Returns true if the glyph is drawn for a ligature.
    func isLigature(_ gid: Int) -> Bool {
        return Kerning.hasBit(glyphs, gid)
    }

    // Reads the table: a struct, as GPOS.Reader is, whose values Swift reads
    // and changes directly.
    private struct Reader {
        var gsub: GPOS.Reader
        var lookups = [Lookup]()
        var firsts = [UInt64]()
        var glyphs = [UInt64]()
        var parts = [UInt64]()

        // Reads the lookups of the liga feature of every script's default
        // language, as the kerning reads those of kern.
        mutating func readLigaFeature() {
            if gsub.end - gsub.start < 10 {
                return
            }
            let featureList = gsub.start + gsub.uint16(at: gsub.start + 6)
            let lookupList = gsub.start + gsub.uint16(at: gsub.start + 8)
            let featureCount = gsub.uint16(at: featureList)
            let lookupCount = gsub.uint16(at: lookupList)
            let defaults = gsub.defaultFeatures(featureCount)
            var liga = [Bool](repeating: false, count: lookupCount)
            var i = 0
            while i < featureCount && gsub.gposWork > 0 {
                gsub.gposWork -= 1
                let record = featureList + 2 + 6*i
                i += 1
                if !defaults[i - 1] {
                    continue
                }
                if gsub.uint16(at: record) != 0x6C69 || gsub.uint16(at: record + 2) != 0x6761 {   // "liga"
                    continue
                }
                let feature = featureList + gsub.uint16(at: record + 4)
                let indexCount = min(gsub.uint16(at: feature + 2), gsub.gposWork)
                gsub.gposWork -= indexCount
                for j in 0..<indexCount {
                    let index = gsub.uint16(at: feature + 4 + 2*j)
                    if index < lookupCount {
                        liga[index] = true
                    }
                }
            }
            i = 0
            while i < lookupCount && gsub.gposWork > 0 {
                defer { i += 1 }
                if !liga[i] {
                    continue
                }
                let lookup = lookupList + gsub.uint16(at: lookupList + 2 + 2*i)
                let lookupType = gsub.uint16(at: lookup)
                let subTableCount = gsub.uint16(at: lookup + 4)
                var ligatures = Lookup()
                // A subtable the lookup names again is read once: the second
                // time it has no ligature the first did not.
                var offsetsRead = Set<Int>()
                var j = 0
                while j < subTableCount && gsub.gposWork > 0 {
                    gsub.gposWork -= 1
                    var subTable = lookup + gsub.uint16(at: lookup + 6 + 2*j)
                    j += 1
                    var subTableType = lookupType
                    if subTableType == 7 {
                        // An extension lookup holds the subtable at an offset of
                        // 32 bits, read unsigned, as GPOS's extension lookups
                        // are read.
                        subTableType = gsub.uint16(at: subTable + 2)
                        let offset32 = Int64(gsub.uint16(at: subTable + 4)) << 16 |
                                Int64(gsub.uint16(at: subTable + 6))
                        if offset32 >= Int64(gsub.end - subTable) {
                            continue
                        }
                        subTable += Int(offset32)
                    }
                    if subTableType != 4 || offsetsRead.contains(subTable) || gsub.uint16(at: subTable) != 1 {
                        continue
                    }
                    offsetsRead.insert(subTable)
                    readLigatureSubst(subTable, &ligatures)
                }
                if !ligatures.isEmpty {
                    lookups.append(ligatures)
                }
            }
        }

        // Reads a LigatureSubst subtable, format 1, into the lookup's
        // ligatures: of each glyph of its coverage table, its ligature set,
        // after those of the earlier subtables of the lookup that cover the
        // glyph, as a lookup tries its subtables in their order until one
        // applies: fi in one and ffi in the next, both are drawn.
        mutating func readLigatureSubst(_ subTable: Int, _ lookup: inout Lookup) {
            let firstGlyphs = gsub.coverage(subTable + gsub.uint16(at: subTable + 2))
            let setCount = gsub.uint16(at: subTable + 4)
            for (i, first) in firstGlyphs.enumerated() {
                if i >= setCount || gsub.gposWork <= 0 {
                    return
                }
                if !gsub.isGlyph(first) {
                    continue
                }
                let set = subTable + gsub.uint16(at: subTable + 6 + 2*i)
                let count = min(gsub.uint16(at: set), gsub.gposWork)
                gsub.gposWork -= count
                var list = [Ligature]()
                for j in 0..<count {
                    let at = set + gsub.uint16(at: set + 2 + 2*j)
                    let glyph = gsub.uint16(at: at)
                    let componentCount = gsub.uint16(at: at + 2)
                    if componentCount < 2 || componentCount > Ligatures.maxLigatureComponents ||
                            !gsub.isGlyph(glyph) {
                        continue
                    }
                    gsub.gposWork -= componentCount
                    var components = [Int](repeating: 0, count: componentCount - 1)
                    var valid = true
                    for k in 0..<components.count {
                        components[k] = gsub.uint16(at: at + 4 + 2*k)
                        valid = valid && gsub.isGlyph(components[k]) && gsub.mark(&parts, components[k])
                    }
                    if !valid || !gsub.mark(&glyphs, glyph) {
                        continue
                    }
                    list.append(Ligature(glyph: glyph, components: components))
                }
                if !list.isEmpty && gsub.mark(&firsts, first) {
                    lookup[first, default: []] += list
                }
            }
        }
    }
}

extension GPOS.Reader {
    // Sets the bit of the glyph, and returns false, with nothing set, when
    // there is not the work left for the words it adds to the bits.
    mutating func mark(_ bits: inout [UInt64], _ gid: Int) -> Bool {
        if gid >> 6 >= bits.count {
            if !grow(bits.count, (gid >> 6) + 1, 1) {
                return false
            }
            bits += [UInt64](repeating: 0, count: (gid >> 6) + 1 - bits.count)
        }
        bits[gid >> 6] |= 1 << UInt64(gid & 63)
        return true
    }
}

// A glyph drawn and the characters it is drawn for, those of the text from
// start to end, more than one for a ligature.
struct LigatedGlyph {
    var gid: Int
    var start: Int
    var end: Int
}

extension Font {
    // Returns true if a ligature can be drawn for the character: a Latin,
    // Greek, Cyrillic or Armenian letter, a digit or a sign of left to right
    // text, below the Hebrew block or among the Latin and Greek ones after it.
    // The letters of the other scripts are drawn as shaping places them, and a
    // mark is placed by the GPOS table, so neither is drawn in a ligature.
    static func isLigatable(_ c: Int) -> Bool {
        return c < 0x0590 || (c >= 0x1E00 && c <= 0x1FFF)
    }

    // Returns the glyphs the text is drawn with, its ligatures drawn; or nil
    // when no ligature is drawn in it. A character that is not drawn, as a
    // soft hyphen, and one that is not isLigatable, ends the run of glyphs a
    // ligature is drawn of.
    func ligated(_ scalars: [Unicode.Scalar]) -> [LigatedGlyph]? {
        let l = ligatureTables!.readTables()
        var found = false
        for scalar in scalars {
            let c = Int(scalar.value)
            let gid = drawnGlyph(c)
            if gid >= 0 && Font.isLigatable(c) && l.begins(gid) {
                found = true
                break
            }
        }
        if !found {
            return nil
        }
        var glyphs = [LigatedGlyph]()
        glyphs.reserveCapacity(scalars.count)
        // A glyph that ends the run of glyphs a ligature is drawn of before
        // it: one after a character not drawn, and one of a character, or
        // after one, that is not isLigatable
        var breaks = [Bool]()
        breaks.reserveCapacity(scalars.count)
        var broken = false
        for (i, scalar) in scalars.enumerated() {
            let c = Int(scalar.value)
            let gid = drawnGlyph(c)
            if gid < 0 {
                broken = true
                continue
            }
            glyphs.append(LigatedGlyph(gid: gid, start: i, end: i + 1))
            breaks.append(broken || !Font.isLigatable(c))
            broken = !Font.isLigatable(c)
        }
        var ligated = false
        // Each lookup in one pass over the glyphs, a ligature written in place
        // of the glyphs it is drawn of: the glyphs taken out of the array for
        // each ligature made the text's time the square of its length, 79 s
        // for 700,000 characters in Go (11 December 2026)
        for lookup in l.lookups {
            var w = 0
            var i = 0
            while i < glyphs.count {
                let g = glyphs[i]
                // Most glyphs begin no ligature: the bit of the glyph, before
                // the lookup's dictionary is looked in
                if l.begins(g.gid) && Font.isLigatable(Int(scalars[g.start].value)),
                        let lig = Font.ligatureAt(lookup[g.gid], glyphs, breaks, i) {
                    let n = lig.components.count
                    glyphs[w] = LigatedGlyph(gid: lig.glyph, start: g.start, end: glyphs[i + n].end)
                    breaks[w] = breaks[i]
                    w += 1
                    i += n + 1
                    ligated = true
                    continue
                }
                glyphs[w] = g
                breaks[w] = breaks[i]
                w += 1
                i += 1
            }
            glyphs.removeLast(glyphs.count - w)
            breaks.removeLast(breaks.count - w)
        }
        return ligated ? glyphs : nil
    }

    // Returns the first of the ligatures that the glyphs from i are drawn of:
    // its glyphs after the first, with no break before any of them.
    static func ligatureAt(_ ligatures: [Ligatures.Ligature]?, _ glyphs: [LigatedGlyph], _ breaks: [Bool],
            _ i: Int) -> Ligatures.Ligature? {
        guard let ligatures = ligatures else {
            return nil
        }
        for lig in ligatures {
            let n = lig.components.count
            if i + n >= glyphs.count {
                continue
            }
            var match = true
            for (k, component) in lig.components.enumerated()
                    where breaks[i + 1 + k] || glyphs[i + 1 + k].gid != component {
                match = false
                break
            }
            if match {
                return lig
            }
        }
        return nil
    }

    // ligated of the text drawn by Page with the font, when the font's
    // ligatures are on and the text needs no shaping, which places its glyphs
    // as they are.
    func ligatedText(_ text: String) -> [LigatedGlyph]? {
        if !ligates() {
            return nil
        }
        return ligatedScalars(Array(text.unicodeScalars))
    }

    // ligatedText of the characters of the text.
    func ligatedScalars(_ scalars: [Unicode.Scalar]) -> [LigatedGlyph]? {
        if !ligates() || Page.needsShaping(self, scalars) {
            return nil
        }
        return ligated(scalars)
    }

    // Returns the advance of the glyphs, with their kerning, in font units, as
    // stringWidth measures text drawn with ligatures.
    func ligatedAdvance(_ glyphs: [LigatedGlyph]) -> Int {
        var advance = 0
        let kerned = kerns()
        for (i, g) in glyphs.enumerated() {
            advance += glyphAdvance(g.gid)
            if kerned && i > 0 {
                advance += glyphKerning(glyphs[i - 1].gid, g.gid)
            }
        }
        return advance
    }
}
