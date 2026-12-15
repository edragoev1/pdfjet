/**
 * VariableFont.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

///
/// A variable font, a .ttf or a .otf, read once, and the static fonts made of it at the values of its axes: its
/// instances. An instance is made the first time it is asked for and kept, up to 4 MB of them, the one used least
/// recently let go first; one larger than 4 MB alone is made and not kept; `setCacheSize` sets another size. An
/// instance is kept by the values of the axes in their ranges, so that one kept is the same, byte for byte, as
/// `VariableFont.instanceFont` makes. A VariableFont can be used by many threads: its instances are behind a lock,
/// and one is made outside it.
///
///     let plex = try VariableFont(Array(try Data(contentsOf: URL(fileURLWithPath: "IBMPlexSans[wdth,wght].ttf"))))
///     let light = try plex.newFont(pdf, axes: ["wght": 350])
///
public final class VariableFont: @unchecked Sendable {
    /// The most bytes of instances kept unless `setCacheSize` sets another size: a dozen of IBM Plex Sans, of about
    /// 320 KB each.
    static let cacheBytes = 4 << 20

    private let font: [UInt8]
    private let shape: VFShape
    private let points: VFPoints
    private let lock = NSLock()
    // The instances kept, used least recently first, and their bytes
    private var cache: [(key: [UInt64], instance: [UInt8])] = []
    private(set) var cached = 0
    private(set) var cachedCount = 0
    private var limit = VariableFont.cacheBytes // The most bytes kept

    ///
    /// Reads the variable font.
    ///
    /// - Parameter fontFile: the bytes of the font, a .ttf with an fvar and a gvar table or a .otf with an fvar and
    ///   a CFF2 table.
    /// - Throws: an error if the font is not a variable font, or not valid.
    ///
    public init(_ fontFile: [UInt8]) throws {
        let (shape, points) = try VFShape.parse(fontFile)
        self.font = fontFile
        self.shape = shape
        self.points = points
    }

    ///
    /// Returns the axes of the font, in the order of its fvar table.
    ///
    public func axes() -> [FontAxis] {
        let axes = (try? VFShape.readAxes(font, shape, [:])) ?? []
        return axes.map {
            FontAxis(tag: $0.name, min: Float($0.min), defaultValue: Float($0.defaultValue), max: Float($0.max))
        }
    }

    ///
    /// Returns the instance at the values of the axes, by their tags, such as ["wght": 350]: the one kept, or made
    /// and kept. An axis not given keeps its default value, and a value outside an axis's range is taken as the
    /// nearest end of it.
    ///
    /// - Throws: an error if the font has no axis of a tag given, or is not valid.
    ///
    public func instance(_ axes: [String: Float]) throws -> [UInt8] {
        let values = try VFInstancer.values(font, shape, axes)
        let key = values.axes.map { $0.value.bitPattern }
        if let kept = lookup(key) {
            return kept
        }
        var instancer = VFInstancer(font, shape, points, values)
        let instance = try instancer.instance()
        keep(key, instance)
        return instance
    }

    ///
    /// Returns a font of the instance at the values of the axes, added to the PDF, as `Font(pdf, fontFile)`.
    ///
    public func newFont(_ pdf: PDF, axes: [String: Float]) throws -> Font {
        return try Font(pdf, try instance(axes))
    }

    ///
    /// Returns a static font made from a variable font at the values of its axes, by their tags, such as
    /// ["wght": 350] for a weight between Light and Regular, or ["wght": 350, "wdth": 87.5]: a static .ttf from a
    /// variable TrueType font, a .ttf with an fvar and a gvar table, and a static .otf from a variable font of CFF2
    /// outlines, a variable .otf, such as Source Serif 4. An axis not given keeps its default value, and a value
    /// outside an axis's range is taken as the nearest end of it, as in CSS. The result is an ordinary font file
    /// for `Font(pdf, fontFile)`.
    ///
    /// The outlines, the advance widths, the GPOS kerning and mark positions and the metrics of the MVAR table
    /// are those of the instance, and its characters map to the glyphs the font's rvrn feature swaps in at the
    /// values, as Fraunces' upright h, m, n and s with WONK 0; the PostScript name names it, as IBMPlexSansRoman_350wght, so that two
    /// instances of one font are two fonts in the PDF. Hinting is left out. Making an instance takes a
    /// millisecond or two: a program that uses one many times keeps it, or uses a VariableFont. An avar table of
    /// version 2 is refused.
    ///
    public static func instanceFont(_ fontFile: [UInt8], axes: [String: Float]) throws -> [UInt8] {
        let (shape, points) = try VFShape.parse(fontFile)
        var instancer = VFInstancer(fontFile, shape, points, try VFInstancer.values(fontFile, shape, axes))
        return try instancer.instance()
    }

    ///
    /// Sets how many bytes of instances the font keeps, 4 MB unless set: more for a font whose instances are large,
    /// such as Noto Sans CJK, of 18 MB each, or 0 to keep none. The instances used least recently are let go until
    /// those kept fit; a negative size is 0.
    ///
    /// - Parameter bytes: the most bytes of instances kept.
    /// - Returns: this font.
    ///
    @discardableResult
    public func setCacheSize(_ bytes: Int) -> VariableFont {
        lock.lock()
        defer { lock.unlock() }
        limit = max(bytes, 0)
        trim(0)
        return self
    }

    // Lets go of the instances used least recently until those kept and the bytes more fit in the size; the lock
    // is held
    private func trim(_ more: Int) {
        while !cache.isEmpty && cached + more > limit {
            cached -= cache.removeFirst().instance.count
        }
        cachedCount = cache.count
    }

    private func lookup(_ key: [UInt64]) -> [UInt8]? {
        lock.lock()
        defer { lock.unlock() }
        guard let i = cache.firstIndex(where: { $0.key == key }) else {
            return nil
        }
        let entry = cache.remove(at: i)
        cache.append(entry) // Used last
        return entry.instance
    }

    private func keep(_ key: [UInt64], _ instance: [UInt8]) {
        lock.lock()
        defer { lock.unlock() }
        if instance.count > limit {
            return
        }
        if cache.contains(where: { $0.key == key }) {
            return // Made meanwhile by another thread
        }
        trim(instance.count)
        cached += instance.count
        cache.append((key, instance))
        cachedCount = cache.count
    }
}

///
/// An axis of a variable font: its tag, such as "wght", and its range.
///
public struct FontAxis: Equatable, Sendable {
    /// The tag of the axis, such as "wght" or "wdth".
    public let tag: String
    /// The least value of the axis.
    public let min: Float
    /// The default value of the axis.
    public let defaultValue: Float
    /// The greatest value of the axis.
    public let max: Float
}

func badVarFont(_ what: String) -> PDFjetError {
    return PDFjetError(message: "Invalid variable font: \(what).")
}

// A table of a font, or the whole font, read with every offset checked: one
// outside it is an invalid font, never an index out of range. Offsets are
// reckoned in Int64, so that none overflows where Int is 32 bits.
struct VFData {
    let bytes: [UInt8]
    let start: Int
    let count: Int

    init(_ bytes: [UInt8]) {
        self.init(bytes, 0, bytes.count)
    }

    init(_ bytes: [UInt8], _ start: Int, _ count: Int) {
        self.bytes = bytes
        self.start = start
        self.count = count
    }

    var len: Int64 { return Int64(count) }

    func u8(_ at: Int64) throws -> Int64 {
        guard at >= 0 && at < len else {
            throw badVarFont("an offset outside its table")
        }
        return Int64(bytes[start + Int(at)])
    }

    func i8(_ at: Int64) throws -> Int64 {
        return Int64(Int8(truncatingIfNeeded: try u8(at)))
    }

    func u16(_ at: Int64) throws -> Int64 {
        guard at >= 0 && at <= len - 2 else {
            throw badVarFont("an offset outside its table")
        }
        let i = start + Int(at)
        return Int64(bytes[i]) << 8 | Int64(bytes[i + 1])
    }

    func i16(_ at: Int64) throws -> Int64 {
        return Int64(Int16(truncatingIfNeeded: try u16(at)))
    }

    // The unsigned 32-bit number at the offset; one over 2^31, more than any
    // font has bytes, is an invalid font, as in Go
    func u32(_ at: Int64) throws -> Int64 {
        let v = try u16(at) << 16 | u16(at + 2)
        if v > Int64(Int32.max) {
            throw badVarFont("an offset or a count too large")
        }
        return v
    }

    func i32(_ at: Int64) throws -> Int64 {
        return Int64(Int32(truncatingIfNeeded: try u16(at) << 16 | u16(at + 2)))
    }

    func f2dot14(_ at: Int64) throws -> Double {
        return Double(try i16(at)) / 16384
    }

    func fixed(_ at: Int64) throws -> Double {
        return Double(try i32(at)) / 65536
    }

    func slice(_ from: Int64, _ to: Int64) throws -> VFData {
        guard from >= 0 && to >= from && to <= len else {
            throw badVarFont("a table or a record outside the font")
        }
        return VFData(bytes, start + Int(from), Int(to - from))
    }

    var array: [UInt8] { return Array(bytes[start..<(start + count)]) }
}

// The Int64 of a Double, saturated, and 0 for NaN, as Rust's `as` has it
func vfInt64(_ v: Double) -> Int64 {
    if v.isNaN {
        return 0
    }
    if v >= 9.2e18 {
        return Int64.max
    }
    if v <= -9.2e18 {
        return Int64.min
    }
    return Int64(v)
}

func otRound(_ v: Double) -> Int64 {
    return vfInt64((v + 0.5).rounded(.down))
}

func vfTag(_ s: String) -> UInt32 {
    var tag: UInt32 = 0
    for b in s.utf8.prefix(4) {
        tag = tag << 8 | UInt32(b)
    }
    return tag
}

func vfTagString(_ tag: UInt32) -> String {
    let bytes = [UInt8(tag >> 24), UInt8(tag >> 16 & 0xFF), UInt8(tag >> 8 & 0xFF), UInt8(tag & 0xFF)]
    return String(decoding: bytes, as: UTF8.self)
}

struct VFAxis {
    var tag: UInt32
    var min: Double
    var defaultValue: Double
    var max: Double
    var value: Double       // The user's value, in the axis's range
    var normalized = 0.0    // In -1..1, after avar

    // The tag without the spaces that pad it to four letters
    var name: String {
        var s = vfTagString(tag)
        while s.hasSuffix(" ") {
            s.removeLast()
        }
        return s
    }
}

let vfArgsAreWords = 0x0001
let vfArgsAreXYValues = 0x0002
let vfWeHaveAScale = 0x0008
let vfMoreComponents = 0x0020
let vfWeHaveAnXAndYScale = 0x0040
let vfWeHaveATwoByTwo = 0x0080
let vfWeHaveInstructions = 0x0100
let vfOverlapCompound = 0x0400
let vfScaledComponentOffset = 0x0800

// A glyph of the font: its points, contours and components are ranges of
// the font's arrays of them
struct VFGlyph {
    var contours = 0        // -1 for a composite glyph, 0 for a glyph of no outline
    var endsStart = 0
    var endsCount = 0
    var pointsStart = 0
    var pointsCount = 0
    var componentsStart = 0
    var componentsCount = 0
    var xMin: Int64 = 0
}

struct VFComponent {
    var flags = 0
    var gid = 0
    var arg1: Int64 = 0     // The offset, or the numbers of the points matched
    var arg2: Int64 = 0
    var transform: [UInt8] = []  // The scale or the 2x2 matrix, as read
    var a = 1.0
    var b = 0.0
    var c = 0.0
    var d = 1.0
}

// What each instance moves: a copy of the font's points, components and metrics
struct VFPoints {
    var x: [Int32] = []
    var y: [Int32] = []
    var components: [VFComponent] = []
    var advance: [Int64] = []
    var lsb: [Int64] = []
}

// What the instances of a font share: its tables, and the contours of its
// glyphs and their flags, which no instance changes; or its CFF2 table
struct VFShape {
    var tables: [UInt32: (Int, Int)] = [:]
    var glyphs: [VFGlyph] = []
    var endPts: [Int] = []
    var onCurve: [Bool] = []
    var cff2: CFF2Font? = nil // The CFF2 table of a variable .otf, nil for a .ttf

    func table(_ font: [UInt8], _ tag: String) -> VFData? {
        guard let (start, end) = tables[vfTag(tag)] else {
            return nil
        }
        return VFData(font, start, end - start)
    }

    func needed(_ font: [UInt8], _ tag: String) throws -> VFData {
        guard let t = table(font, tag) else {
            throw badVarFont("no \(tag) table")
        }
        return t
    }

    // The font read: its tables, axes checked, and glyphs
    static func parse(_ font: [UInt8]) throws -> (VFShape, VFPoints) {
        var shape = VFShape()
        shape.tables = try readTables(font)
        if shape.tables[vfTag("CFF2")] != nil {
            if shape.tables[vfTag("fvar")] == nil {
                throw PDFjetError(message: "The font is not a variable font: it has no fvar table.")
            }
            for tag in ["head", "hhea", "hmtx", "maxp"] {
                _ = try shape.needed(font, tag)
            }
            _ = try readAxes(font, shape, [:]) // Checks the axes
            let points = try shape.readCFF2Metrics(font)
            return (shape, points)
        }
        if shape.tables[vfTag("fvar")] == nil || shape.tables[vfTag("gvar")] == nil {
            throw PDFjetError(
                message: "The font is not a variable font: it has no fvar table, or neither a gvar nor a CFF2 table.")
        }
        for tag in ["head", "hhea", "hmtx", "maxp", "loca", "glyf"] {
            _ = try shape.needed(font, tag)
        }
        _ = try readAxes(font, shape, [:]) // Checks the axes
        let points = try shape.readGlyphs(font)
        return (shape, points)
    }

    static func readTables(_ font: [UInt8]) throws -> [UInt32: (Int, Int)] {
        let f = VFData(font)
        let version = (try? f.u32(0)) ?? 0
        if version != 0x00010000 && version != 0x74727565 && version != 0x4F54544F {
            throw PDFjetError(message: "Not a TrueType or OpenType font.")
        }
        let count = try f.u16(4)
        var tables: [UInt32: (Int, Int)] = [:]
        for i in 0..<count {
            let record = 12 + 16 * i
            let tag = UInt32(try f.u16(record) << 16 | f.u16(record + 2))
            let offset = try f.u32(record + 8)
            let length = try f.u32(record + 12)
            if length > f.len - offset {
                throw badVarFont("the \(vfTagString(tag)) table outside the font")
            }
            _ = try f.slice(offset, offset + length)
            tables[tag] = (Int(offset), Int(offset + length))
        }
        return tables
    }

    // The axes of the fvar table at the values given: each in its range, an
    // axis not given at its default, and normalized (before avar)
    static func readAxes(_ font: [UInt8], _ shape: VFShape, _ values: [String: Float]) throws -> [VFAxis] {
        let fvar = try shape.needed(font, "fvar")
        let axesOffset = try fvar.u16(4)
        let count = try fvar.u16(8)
        let size = try fvar.u16(10)
        if size < 20 || count == 0 {
            throw badVarFont("an fvar table with no axes")
        }
        var axes: [VFAxis] = []
        var used = 0
        for i in 0..<count {
            let record = axesOffset + i * size
            let tag = UInt32(try fvar.u16(record) << 16 | fvar.u16(record + 2))
            var axis = VFAxis(tag: tag, min: try fvar.fixed(record + 4), defaultValue: try fvar.fixed(record + 8),
                              max: try fvar.fixed(record + 12), value: 0)
            if axis.min > axis.defaultValue || axis.defaultValue > axis.max {
                throw badVarFont("the axis \(vfTagString(tag)) has its default outside its range")
            }
            axis.value = axis.defaultValue
            if let v = values[axis.name] {
                used += 1
                if v.isNaN {
                    throw PDFjetError(message: "The value of the axis \(vfTagString(tag)) is not a number.")
                }
                axis.value = Swift.min(Swift.max(Double(v), axis.min), axis.max)
            }
            if axis.value < axis.defaultValue {
                axis.normalized = (axis.value - axis.defaultValue) / (axis.defaultValue - axis.min)
            } else if axis.value > axis.defaultValue {
                axis.normalized = (axis.value - axis.defaultValue) / (axis.max - axis.defaultValue)
            }
            axes.append(axis)
        }
        if used < values.count {
            let names = axes.map { $0.name }
            let unknown = values.keys.filter { !names.contains($0) }
                .sorted { Array($0.utf8).lexicographicallyPrecedes(Array($1.utf8)) }
            throw PDFjetError(message: "The font has no axis \(unknown.joined(separator: ", ")): its axes are " +
                "\(names.joined(separator: ", ")).")
        }
        return axes
    }

    mutating func readGlyphs(_ font: [UInt8]) throws -> VFPoints {
        let head = try needed(font, "head")
        let maxp = try needed(font, "maxp")
        let hhea = try needed(font, "hhea")
        let hmtx = try needed(font, "hmtx")
        let loca = try needed(font, "loca")
        let glyf = try needed(font, "glyf")
        let numGlyphs = try maxp.u16(4)
        let longLoca = try head.i16(50) == 1
        let numMetrics = try hhea.u16(34)
        if numMetrics == 0 {
            throw badVarFont("no horizontal metrics")
        }
        let n = Int(numGlyphs)
        var points = VFPoints()
        points.advance = [Int64](repeating: 0, count: n)
        points.lsb = [Int64](repeating: 0, count: n)
        glyphs = [VFGlyph](repeating: VFGlyph(), count: n)
        var flags: [UInt8] = []
        for gid in 0..<numGlyphs {
            let g = Int(gid)
            if gid < numMetrics {
                points.advance[g] = try hmtx.u16(4 * gid)
                points.lsb[g] = try hmtx.i16(4 * gid + 2)
            } else {
                points.advance[g] = points.advance[Int(numMetrics) - 1]
                points.lsb[g] = try hmtx.i16(4 * numMetrics + 2 * (gid - numMetrics))
            }
            let start: Int64
            let end: Int64
            if longLoca {
                (start, end) = (try loca.u32(4 * gid), try loca.u32(4 * gid + 4))
            } else {
                (start, end) = (2 * (try loca.u16(2 * gid)), 2 * (try loca.u16(2 * gid + 2)))
            }
            if start == end {
                continue
            }
            glyphs[g] = try readGlyph(try glyf.slice(start, end), &points, &flags)
        }
        return points
    }

    mutating func readGlyph(_ g: VFData, _ points: inout VFPoints, _ flags: inout [UInt8]) throws -> VFGlyph {
        var glyph = VFGlyph(contours: Int(try g.i16(0)), xMin: try g.i16(2))
        if glyph.contours < 0 {
            glyph.contours = -1
            glyph.componentsStart = points.components.count
            var at: Int64 = 10
            while true {
                var c = VFComponent(flags: Int(try g.u16(at)), gid: Int(try g.u16(at + 2)))
                at += 4
                if c.flags & vfArgsAreWords != 0 && c.flags & vfArgsAreXYValues != 0 {
                    (c.arg1, c.arg2) = (try g.i16(at), try g.i16(at + 2))
                    at += 4
                } else if c.flags & vfArgsAreWords != 0 {
                    (c.arg1, c.arg2) = (try g.u16(at), try g.u16(at + 2))
                    at += 4
                } else if c.flags & vfArgsAreXYValues != 0 {
                    (c.arg1, c.arg2) = (try g.i8(at), try g.i8(at + 1))
                    at += 2
                } else {
                    (c.arg1, c.arg2) = (try g.u8(at), try g.u8(at + 1))
                    at += 2
                }
                var size: Int64 = 0
                if c.flags & vfWeHaveAScale != 0 {
                    size = 2
                    c.a = try g.f2dot14(at)
                    c.d = c.a
                } else if c.flags & vfWeHaveAnXAndYScale != 0 {
                    size = 4
                    (c.a, c.d) = (try g.f2dot14(at), try g.f2dot14(at + 2))
                } else if c.flags & vfWeHaveATwoByTwo != 0 {
                    size = 8
                    (c.a, c.b) = (try g.f2dot14(at), try g.f2dot14(at + 2))
                    (c.c, c.d) = (try g.f2dot14(at + 4), try g.f2dot14(at + 6))
                }
                c.transform = try g.slice(at, at + size).array
                at += size
                points.components.append(c)
                if c.flags & vfMoreComponents == 0 {
                    break
                }
            }
            glyph.componentsCount = points.components.count - glyph.componentsStart
            return glyph
        }
        var n: Int64 = 0
        glyph.endsStart = endPts.count
        for i in 0..<Int64(glyph.contours) {
            let end = try g.u16(10 + 2 * i)
            if i > 0 && end < n {
                throw badVarFont("a glyph whose contours end out of order")
            }
            endPts.append(Int(end))
            n = end + 1
        }
        glyph.endsCount = glyph.contours
        var at = 12 + 2 * Int64(glyph.contours)
        at += try g.u16(at - 2) // The instructions, left out
        flags.removeAll(keepingCapacity: true)
        while Int64(flags.count) < n {
            let f = UInt8(try g.u8(at))
            at += 1
            flags.append(f)
            if f & 0x08 != 0 {
                let repeatCount = try g.u8(at)
                at += 1
                var r: Int64 = 0
                while r < repeatCount && Int64(flags.count) < n {
                    flags.append(f)
                    r += 1
                }
            }
        }
        glyph.pointsStart = points.x.count
        glyph.pointsCount = Int(n)
        for f in flags {
            onCurve.append(f & 0x01 != 0)
        }
        var v: Int64 = 0
        for f in flags {
            if f & 0x02 != 0 && f & 0x10 != 0 {
                v += try g.u8(at)
                at += 1
            } else if f & 0x02 != 0 {
                v -= try g.u8(at)
                at += 1
            } else if f & 0x10 == 0 {
                v += try g.i16(at)
                at += 2
            }
            points.x.append(Int32(clamping: v))
        }
        v = 0
        for f in flags {
            if f & 0x04 != 0 && f & 0x20 != 0 {
                v += try g.u8(at)
                at += 1
            } else if f & 0x04 != 0 {
                v -= try g.u8(at)
                at += 1
            } else if f & 0x20 == 0 {
                v += try g.i16(at)
                at += 2
            }
            points.y.append(Int32(clamping: v))
        }
        return glyph
    }
}

// Nested components deeper than this are refused: a glyph in a loop of
// components, or a font made up to exhaust the stack
let vfMaxComponentDepth = 16

// The points of all composite glyphs, gathered from their components, at
// most: 105,386 in Alegreya, the most of the fonts it was checked with
let vfMaxCompositePoints = 1 << 21

// The deltas a gvar table may apply, per byte of it: 0.43 points a byte in
// the fonts it was checked with
let vfGvarWorkPerByte: Int64 = 16

// The tables an instance leaves out: those of the variations, and those of
// hinting, which an instance has not
let vfDropFromInstance: Set<UInt32> = Set([
    "fvar", "gvar", "avar", "HVAR", "VVAR", "MVAR", "STAT", "cvar", "fpgm", "prep", "cvt ", "gasp",
    "hdmx", "LTSH", "VDMX", "vhea", "vmtx", "VORG", "DSIG",
].map(vfTag))

// The fields of the MVAR tags: their table and offset
let vfMVARFields: [UInt32: (UInt32, Int)] = {
    let os2 = vfTag("OS/2")
    let hhea = vfTag("hhea")
    let post = vfTag("post")
    let fields: [(String, UInt32, Int)] = [
        ("hasc", os2, 68), ("hdsc", os2, 70), ("hlgp", os2, 72), ("hcla", os2, 74), ("hcld", os2, 76),
        ("xhgt", os2, 86), ("cpht", os2, 88),
        ("sbxs", os2, 10), ("sbys", os2, 12), ("sbxo", os2, 14), ("sbyo", os2, 16),
        ("spxs", os2, 18), ("spys", os2, 20), ("spxo", os2, 22), ("spyo", os2, 24),
        ("strs", os2, 26), ("stro", os2, 28),
        ("hcrs", hhea, 18), ("hcrn", hhea, 20), ("hcof", hhea, 22),
        ("undo", post, 8), ("unds", post, 10),
    ]
    var map: [UInt32: (UInt32, Int)] = [:]
    for (tag, table, offset) in fields {
        map[vfTag(tag)] = (table, offset)
    }
    return map
}()

// An instance being made: the font's shape, and its points moved
struct VFInstancer {
    struct Values {
        var axes: [VFAxis]
        var coords: [Double]
    }

    let font: [UInt8]
    var shape: VFShape // Its glyphs those of the outlines of the instance, for a font of CFF2 outlines
    let axes: [VFAxis]
    let coords: [Double]
    var p: VFPoints
    var pp1x: [Int64] = []
    var pp2x: [Int64] = []
    var bounds: [[Int64]] = []
    var outlined: [Bool] = []
    var boundsDone: [Bool] = []
    var compositeX: [[Double]?] = []
    var compositeY: [[Double]?] = []
    var compositePoints = 0

    // The axes at the values, mapped by avar, and the normalized coordinates
    static func values(_ font: [UInt8], _ shape: VFShape, _ values: [String: Float]) throws -> Values {
        var axes = try VFShape.readAxes(font, shape, values)
        try applyAvar(font, shape, &axes)
        return Values(axes: axes, coords: axes.map { $0.normalized })
    }

    init(_ font: [UInt8], _ shape: VFShape, _ points: VFPoints, _ values: Values) {
        self.font = font
        self.shape = shape
        self.p = points
        self.axes = values.axes
        self.coords = values.coords
    }

    func table(_ tag: String) -> VFData? {
        return shape.table(font, tag)
    }

    // The normalized values mapped by the avar table, then rounded to 2.14, as
    // the deltas are reckoned with them
    static func applyAvar(_ font: [UInt8], _ shape: VFShape, _ axes: inout [VFAxis]) throws {
        if let avar = shape.table(font, "avar") {
            if try avar.u16(0) != 1 {
                throw PDFjetError(message: "The font's avar table is of version \(try avar.u16(0)): " +
                    "PDFjet reads version 1.")
            }
            if try avar.u16(6) != Int64(axes.count) {
                throw badVarFont("an avar table not of the axes of the fvar table")
            }
            var at: Int64 = 8
            for i in axes.indices {
                let count = try avar.u16(at)
                let v = axes[i].normalized
                var mapped = v
                for j in 0..<count {
                    let from = try avar.f2dot14(at + 2 + 4 * j)
                    let to = try avar.f2dot14(at + 4 + 4 * j)
                    if v == from {
                        mapped = to
                        break
                    }
                    if v < from {
                        if j > 0 {
                            let fromBefore = try avar.f2dot14(at + 4 * j - 2)
                            let toBefore = try avar.f2dot14(at + 4 * j)
                            if from > fromBefore {
                                mapped = toBefore + (v - fromBefore) * (to - toBefore) / (from - fromBefore)
                            }
                        }
                        break
                    }
                }
                axes[i].normalized = mapped
                at += 2 + 4 * count
            }
        }
        for i in axes.indices {
            axes[i].normalized = Double(otRound(axes[i].normalized * 16384)) / 16384
        }
    }

    mutating func instance() throws -> [UInt8] {
        if let cff2 = shape.cff2 {
            return try cff2Instance(cff2)
        }
        try moveGlyphs()
        var tables: [UInt32: ArraySlice<UInt8>] = [:]
        for (tag, (start, end)) in shape.tables where !vfDropFromInstance.contains(tag) {
            tables[tag] = font[start..<end]
        }
        let (glyf, loca) = writeGlyphs()
        tables[vfTag("glyf")] = glyf[...]
        tables[vfTag("loca")] = loca[...]
        tables[vfTag("hmtx")] = writeHmtx()[...]
        tables[vfTag("head")] = try writeHead()[...]
        tables[vfTag("hhea")] = try writeHhea()[...]
        tables[vfTag("maxp")] = writeMaxp()[...]
        try patchMetrics(&tables)
        if let gpos = table("GPOS") {
            tables[vfTag("GPOS")] = try patchGpos(gpos)[...]
        }
        if let name = table("name") {
            tables[vfTag("name")] = try writeName(name)[...]
        }
        if let cmap = rvrnCmap() {
            tables[vfTag("cmap")] = cmap[...]
        }
        return writeSfnt(tables)
    }

    mutating func moveGlyphs() throws {
        let count = shape.glyphs.count
        var gvar = try VFGvarReader(try shape.needed(font, "gvar"), axes.count, count)
        pp1x = [Int64](repeating: 0, count: count)
        pp2x = [Int64](repeating: 0, count: count)
        for gid in 0..<count {
            let glyph = shape.glyphs[gid]
            let n = glyph.contours < 0 ? glyph.componentsCount : glyph.pointsCount
            let pp1 = glyph.xMin - p.lsb[gid]
            let pp2 = pp1 + p.advance[gid]
            if !(try gvar.deltas(Int64(gid), coords, shape, glyph, p, n + 4)) {
                (pp1x[gid], pp2x[gid]) = (pp1, pp2)
                continue
            }
            if glyph.contours < 0 {
                for i in 0..<glyph.componentsCount {
                    let k = glyph.componentsStart + i
                    if p.components[k].flags & vfArgsAreXYValues != 0 {
                        p.components[k].arg1 = otRound(Double(p.components[k].arg1) + gvar.dx[i])
                        p.components[k].arg2 = otRound(Double(p.components[k].arg2) + gvar.dy[i])
                    }
                }
            } else {
                for i in 0..<glyph.pointsCount {
                    let k = glyph.pointsStart + i
                    p.x[k] = Int32(clamping: otRound(Double(p.x[k]) + gvar.dx[i]))
                    p.y[k] = Int32(clamping: otRound(Double(p.y[k]) + gvar.dy[i]))
                }
            }
            pp1x[gid] = otRound(Double(pp1) + gvar.dx[n])
            pp2x[gid] = otRound(Double(pp2) + gvar.dx[n + 1])
        }
        bounds = [[Int64]](repeating: [0, 0, 0, 0], count: count)
        outlined = [Bool](repeating: false, count: count)
        boundsDone = [Bool](repeating: false, count: count)
        compositeX = [[Double]?](repeating: nil, count: count)
        compositeY = [[Double]?](repeating: nil, count: count)
        for gid in 0..<count {
            _ = try glyphBounds(gid, 0)
        }
        for gid in 0..<count {
            p.advance[gid] = Swift.max(pp2x[gid] - pp1x[gid], 0)
            p.lsb[gid] = bounds[gid][0] - pp1x[gid]
            if shape.glyphs[gid].contours == 0 {
                p.lsb[gid] = -pp1x[gid]
            }
        }
    }

    // The bounding box of the glyph as written, and whether it has one: of its
    // points, or of its components' points moved and transformed
    mutating func glyphBounds(_ gid: Int, _ depth: Int) throws -> ([Int64], Bool) {
        if boundsDone[gid] {
            return (bounds[gid], outlined[gid])
        }
        if depth > vfMaxComponentDepth {
            throw badVarFont("composite glyphs nested too deep, or in a loop")
        }
        let glyph = shape.glyphs[gid]
        var b: [Int64] = [0, 0, 0, 0]
        var isOutlined = false
        if glyph.contours > 0 {
            let first = glyph.pointsStart
            b = [Int64(p.x[first]), Int64(p.y[first]), Int64(p.x[first]), Int64(p.y[first])]
            for k in first..<(first + glyph.pointsCount) {
                let (x, y) = (Int64(p.x[k]), Int64(p.y[k]))
                (b[0], b[2]) = (Swift.min(b[0], x), Swift.max(b[2], x))
                (b[1], b[3]) = (Swift.min(b[1], y), Swift.max(b[3], y))
            }
            isOutlined = true
        } else if glyph.contours < 0 && movedOnly(glyph) {
            for k in glyph.componentsStart..<(glyph.componentsStart + glyph.componentsCount) {
                let c = p.components[k]
                if c.gid >= shape.glyphs.count {
                    throw badVarFont("a component that is not a glyph of the font")
                }
                let (cb, ok) = try glyphBounds(c.gid, depth + 1)
                if !ok {
                    continue
                }
                let moved = [cb[0] + c.arg1, cb[1] + c.arg2, cb[2] + c.arg1, cb[3] + c.arg2]
                if !isOutlined {
                    (b, isOutlined) = (moved, true)
                    continue
                }
                b = [Swift.min(b[0], moved[0]), Swift.min(b[1], moved[1]),
                     Swift.max(b[2], moved[2]), Swift.max(b[3], moved[3])]
            }
        } else if glyph.contours < 0 {
            let (xs, ys) = try glyphPoints(gid, depth)
            if !xs.isEmpty {
                var (xMin, yMin, xMax, yMax) = (xs[0], ys[0], xs[0], ys[0])
                for i in xs.indices {
                    (xMin, xMax) = (Swift.min(xMin, xs[i]), Swift.max(xMax, xs[i]))
                    (yMin, yMax) = (Swift.min(yMin, ys[i]), Swift.max(yMax, ys[i]))
                }
                b = [otRound(xMin), otRound(yMin), otRound(xMax), otRound(yMax)]
                isOutlined = true
            }
        }
        (bounds[gid], outlined[gid], boundsDone[gid]) = (b, isOutlined, true)
        return (b, isOutlined)
    }

    // Whether each component of the composite glyph is only moved, by an
    // offset: its box is then its component's, moved
    func movedOnly(_ glyph: VFGlyph) -> Bool {
        for k in glyph.componentsStart..<(glyph.componentsStart + glyph.componentsCount) {
            let flags = p.components[k].flags
            if flags & vfArgsAreXYValues == 0 ||
                flags & (vfWeHaveAScale | vfWeHaveAnXAndYScale | vfWeHaveATwoByTwo) != 0 {
                return false
            }
        }
        return true
    }

    // The points of the glyph, its components' transformed and moved
    mutating func glyphPoints(_ gid: Int, _ depth: Int) throws -> ([Double], [Double]) {
        if let xs = compositeX[gid], let ys = compositeY[gid] {
            return (xs, ys)
        }
        if depth > vfMaxComponentDepth {
            throw badVarFont("composite glyphs nested too deep, or in a loop")
        }
        let glyph = shape.glyphs[gid]
        var xs: [Double] = []
        var ys: [Double] = []
        if glyph.contours >= 0 {
            for k in glyph.pointsStart..<(glyph.pointsStart + glyph.pointsCount) {
                xs.append(Double(p.x[k]))
                ys.append(Double(p.y[k]))
            }
        } else {
            for k in glyph.componentsStart..<(glyph.componentsStart + glyph.componentsCount) {
                let c = p.components[k]
                if c.gid >= shape.glyphs.count {
                    throw badVarFont("a component that is not a glyph of the font")
                }
                let (cx, cy) = try glyphPoints(c.gid, depth + 1)
                compositePoints += cx.count
                if compositePoints > vfMaxCompositePoints {
                    throw badVarFont("composite glyphs of too many points")
                }
                var dx: Double
                var dy: Double
                if c.flags & vfArgsAreXYValues != 0 {
                    (dx, dy) = (Double(c.arg1), Double(c.arg2))
                    if c.flags & vfScaledComponentOffset != 0 {
                        (dx, dy) = (c.a * dx + c.c * dy, c.b * dx + c.d * dy)
                    }
                } else {
                    if c.arg1 >= Int64(xs.count) || c.arg2 >= Int64(cx.count) {
                        throw badVarFont("a component that matches a point it has not")
                    }
                    let (x, y) = (cx[Int(c.arg2)], cy[Int(c.arg2)])
                    dx = xs[Int(c.arg1)] - (c.a * x + c.c * y)
                    dy = ys[Int(c.arg1)] - (c.b * x + c.d * y)
                }
                for i in cx.indices {
                    let (x, y) = (cx[i], cy[i])
                    xs.append(c.a * x + c.c * y + dx)
                    ys.append(c.b * x + c.d * y + dy)
                }
            }
        }
        (compositeX[gid], compositeY[gid]) = (xs, ys)
        return (xs, ys)
    }

    func writeGlyphs() -> ([UInt8], [UInt8]) {
        var loca: [UInt8] = []
        loca.reserveCapacity(4 * (shape.glyphs.count + 1))
        var glyf: [UInt8] = []
        glyf.reserveCapacity(table("glyf")?.count ?? 0)
        var flags: [UInt8] = []
        var xs: [UInt8] = []
        var ys: [UInt8] = []
        for gid in shape.glyphs.indices {
            vfPut32(&loca, Int64(glyf.count))
            let glyph = shape.glyphs[gid]
            if glyph.contours == 0 {
                continue
            }
            vfPut16(&glyf, Int64(glyph.contours))
            for v in bounds[gid] {
                vfPut16(&glyf, vfClampInt16(v))
            }
            if glyph.contours < 0 {
                for i in 0..<glyph.componentsCount {
                    let c = p.components[glyph.componentsStart + i]
                    var f = c.flags & ~vfWeHaveInstructions
                    if i == 0 {
                        f |= vfOverlapCompound
                    }
                    if c.flags & vfArgsAreXYValues != 0 {
                        f |= vfArgsAreWords
                    }
                    vfPut16(&glyf, Int64(f))
                    vfPut16(&glyf, Int64(c.gid))
                    if c.flags & vfArgsAreXYValues != 0 {
                        vfPut16(&glyf, vfClampInt16(c.arg1))
                        vfPut16(&glyf, vfClampInt16(c.arg2))
                    } else if c.flags & vfArgsAreWords != 0 {
                        vfPut16(&glyf, c.arg1)
                        vfPut16(&glyf, c.arg2)
                    } else {
                        glyf.append(UInt8(truncatingIfNeeded: c.arg1))
                        glyf.append(UInt8(truncatingIfNeeded: c.arg2))
                    }
                    glyf.append(contentsOf: c.transform)
                }
            } else {
                appendSimpleGlyph(&glyf, glyph, &flags, &xs, &ys)
            }
            while glyf.count % 4 != 0 {
                glyf.append(0)
            }
        }
        vfPut32(&loca, Int64(glyf.count))
        return (glyf, loca)
    }

    // The simple glyph's contours, flags and coordinates, packed
    func appendSimpleGlyph(_ glyf: inout [UInt8], _ glyph: VFGlyph, _ flags: inout [UInt8], _ xs: inout [UInt8],
                           _ ys: inout [UInt8]) {
        for k in glyph.endsStart..<(glyph.endsStart + glyph.endsCount) {
            vfPut16(&glyf, Int64(shape.endPts[k]))
        }
        vfPut16(&glyf, 0) // No instructions
        let n = glyph.pointsCount
        flags.removeAll(keepingCapacity: true)
        xs.removeAll(keepingCapacity: true)
        ys.removeAll(keepingCapacity: true)
        var lastX: Int64 = 0
        var lastY: Int64 = 0
        for i in 0..<n {
            let k = glyph.pointsStart + i
            var f: UInt8 = shape.onCurve[k] ? 0x01 : 0
            if i == 0 {
                f |= 0x40 // OVERLAP_SIMPLE
            }
            let (x, y) = (Int64(p.x[k]), Int64(p.y[k]))
            let (dx, dy) = (x - lastX, y - lastY)
            (lastX, lastY) = (x, y)
            f |= vfPackCoordinate(dx, 0x02, 0x10, &xs)
            f |= vfPackCoordinate(dy, 0x04, 0x20, &ys)
            flags.append(f)
        }
        var i = 0
        while i < n {
            var repeatCount = 0
            while i + repeatCount + 1 < n && flags[i + repeatCount + 1] == flags[i] && repeatCount < 255 {
                repeatCount += 1
            }
            if repeatCount > 0 {
                glyf.append(flags[i] | 0x08)
                glyf.append(UInt8(repeatCount))
            } else {
                glyf.append(flags[i])
            }
            i += repeatCount + 1
        }
        glyf.append(contentsOf: xs)
        glyf.append(contentsOf: ys)
    }

    func writeHmtx() -> [UInt8] {
        var hmtx: [UInt8] = []
        hmtx.reserveCapacity(4 * p.advance.count)
        for gid in p.advance.indices {
            vfPut16(&hmtx, Swift.min(p.advance[gid], 0xFFFF))
            vfPut16(&hmtx, vfClampInt16(p.lsb[gid]))
        }
        return hmtx
    }

    func writeHead() throws -> [UInt8] {
        var head = try shape.needed(font, "head").array
        if head.count < 54 {
            throw badVarFont("a head table too short")
        }
        var b: [Int64]? = nil
        for gid in shape.glyphs.indices where shape.glyphs[gid].contours != 0 {
            let g = bounds[gid]
            if let c = b {
                b = [Swift.min(c[0], g[0]), Swift.min(c[1], g[1]), Swift.max(c[2], g[2]), Swift.max(c[3], g[3])]
            } else {
                b = g
            }
        }
        for (i, v) in (b ?? [0, 0, 0, 0]).enumerated() {
            vfSet16(&head, 36 + 2 * i, vfClampInt16(v))
        }
        vfSet16(&head, 50, 1) // Long offsets in loca
        head[8] = 0 // checkSumAdjustment, set by writeSfnt
        head[9] = 0
        head[10] = 0
        head[11] = 0
        return head
    }

    func writeHhea() throws -> [UInt8] {
        var hhea = try shape.needed(font, "hhea").array
        if hhea.count < 36 {
            throw badVarFont("an hhea table too short")
        }
        var advanceMax: Int64 = 0
        var minLsb = Int64.max
        var minRsb = Int64.max
        var maxExtent = Int64.min
        for gid in shape.glyphs.indices {
            advanceMax = Swift.max(advanceMax, p.advance[gid])
            if shape.glyphs[gid].contours == 0 {
                continue
            }
            let width = bounds[gid][2] - bounds[gid][0]
            minLsb = Swift.min(minLsb, p.lsb[gid])
            minRsb = Swift.min(minRsb, p.advance[gid] - p.lsb[gid] - width)
            maxExtent = Swift.max(maxExtent, p.lsb[gid] + width)
        }
        if minLsb == Int64.max {
            (minLsb, minRsb, maxExtent) = (0, 0, 0)
        }
        vfSet16(&hhea, 10, Swift.min(advanceMax, 0xFFFF))
        vfSet16(&hhea, 12, vfClampInt16(minLsb))
        vfSet16(&hhea, 14, vfClampInt16(minRsb))
        vfSet16(&hhea, 16, vfClampInt16(maxExtent))
        vfSet16(&hhea, 34, Int64(shape.glyphs.count))
        return hhea
    }

    func writeMaxp() -> [UInt8] {
        var maxp = table("maxp")?.array ?? []
        if maxp.count >= 32 {
            vfSet16(&maxp, 26, 0) // maxSizeOfInstructions
        }
        return maxp
    }

    // The metrics of the MVAR table, the weight and width classes of OS/2 and
    // the italic angle of post, of the instance
    func patchMetrics(_ tables: inout [UInt32: ArraySlice<UInt8>]) throws {
        if let mvar = table("MVAR"), mvar.count >= 12 {
            let recordSize = try mvar.u16(6)
            let count = try mvar.u16(8)
            let storeOffset = try mvar.u16(10)
            if recordSize >= 8 && storeOffset != 0 {
                var store = try VFItemVarStore(mvar, storeOffset, coords)
                for i in 0..<count {
                    let record = 12 + i * recordSize
                    let tag = UInt32(try mvar.u16(record) << 16 | mvar.u16(record + 2))
                    guard let (tableTag, offset) = vfMVARFields[tag], var t = tables[tableTag].map(Array.init),
                          offset + 2 <= t.count else {
                        continue
                    }
                    let delta = try store.delta(try mvar.u16(record + 4), try mvar.u16(record + 6))
                    let s = VFData(t)
                    // The win ascent and descent are unsigned
                    let unsigned = tableTag == vfTag("OS/2") && (offset == 74 || offset == 76)
                    let value = unsigned ? try s.u16(Int64(offset)) : try s.i16(Int64(offset))
                    vfSet16(&t, offset, vfClampInt16(otRound(Double(value) + delta)))
                    tables[tableTag] = t[...]
                }
            }
        }
        for axis in axes {
            switch vfTagString(axis.tag) {
            case "wght":
                if var os2 = tables[vfTag("OS/2")].map(Array.init), os2.count >= 6 {
                    vfSet16(&os2, 4, Swift.min(Swift.max(otRound(axis.value), 1), 1000))
                    tables[vfTag("OS/2")] = os2[...]
                }
            case "wdth":
                if var os2 = tables[vfTag("OS/2")].map(Array.init), os2.count >= 8 {
                    vfSet16(&os2, 6, vfWidthClass(axis.value))
                    tables[vfTag("OS/2")] = os2[...]
                }
            case "slnt":
                if var post = tables[vfTag("post")].map(Array.init), post.count >= 8 {
                    let angle = otRound(axis.value * 65536)
                    vfSet16(&post, 4, angle >> 16 & 0xFFFF)
                    vfSet16(&post, 6, angle & 0xFFFF)
                    tables[vfTag("post")] = post[...]
                }
            default:
                break
            }
        }
    }

    // The GPOS table with each value and anchor of a VariationIndex device
    // table moved by its delta, and the device let go
    func patchGpos(_ gpos: VFData) throws -> [UInt8] {
        guard let gdef = table("GDEF"), gdef.count >= 18, try gdef.u16(0) == 1, try gdef.u16(2) >= 3,
              try gdef.u32(14) != 0 else {
            return gpos.array
        }
        var patcher = VFGposPatcher(gpos.array, try VFItemVarStore(gdef, try gdef.u32(14), coords))
        let lookups = try patcher.u16(8)
        let count = try patcher.u16(lookups)
        for i in 0..<count {
            let lookup = lookups + (try patcher.u16(lookups + 2 + 2 * i))
            let lookupType = try patcher.u16(lookup)
            let subtables = try patcher.u16(lookup + 4)
            for j in 0..<subtables {
                try patcher.subtable(lookupType, lookup + (try patcher.u16(lookup + 6 + 2 * j)))
            }
        }
        return patcher.t
    }

    // The name table with the PostScript name of the instance, and without the
    // names of languages given by a language tag
    func writeName(_ name: VFData) throws -> [UInt8] {
        let psName = try postScriptName(name)
        var records: [(key: [Int64], index: Int, text: [UInt8])] = []
        let count = try name.u16(2)
        let storage = try name.u16(4)
        for i in 0..<count {
            let r = 6 + 12 * i
            let key = [try name.u16(r), try name.u16(r + 2), try name.u16(r + 4), try name.u16(r + 6)]
            if key[3] == 6 || key[2] >= 0x8000 {
                continue
            }
            let (length, offset) = (try name.u16(r + 8), try name.u16(r + 10))
            if storage + offset + length > name.len {
                continue // A name outside the table is left out
            }
            records.append((key, records.count, try name.slice(storage + offset, storage + offset + length).array))
        }
        records.append(([1, 0, 0, 6], records.count, Array(psName.utf8)))
        var utf16: [UInt8] = []
        for unit in psName.utf16 {
            vfPut16(&utf16, Int64(unit))
        }
        records.append(([3, 1, 0x409, 6], records.count, utf16))
        records.sort { a, b in
            a.key == b.key ? a.index < b.index : a.key.lexicographicallyPrecedes(b.key)
        }
        var out: [UInt8] = []
        vfPut16(&out, 0)
        vfPut16(&out, Int64(records.count))
        vfPut16(&out, 6 + 12 * Int64(records.count))
        var texts: [UInt8] = []
        for record in records {
            for v in record.key {
                vfPut16(&out, v)
            }
            vfPut16(&out, Int64(record.text.count))
            vfPut16(&out, Int64(texts.count))
            texts.append(contentsOf: record.text)
        }
        out.append(contentsOf: texts)
        return out
    }

    // The PostScript name of the instance, as Adobe's Technical Note #5902
    // makes it: a named instance's own, else the font's prefix (name 25) and
    // the value and tag of each axis not at its default
    func postScriptName(_ name: VFData) throws -> String {
        let fvar = try shape.needed(font, "fvar")
        let axisCount = Int64(axes.count)
        let instances = try fvar.u16(12)
        let size = try fvar.u16(14)
        let at = try fvar.u16(4) + fvar.u16(8) * fvar.u16(10)
        if size >= 6 + 4 * axisCount {
            for i in 0..<instances {
                let record = at + i * size
                var matched = true
                for (a, axis) in axes.enumerated() where try fvar.fixed(record + 4 + 4 * Int64(a)) != axis.value {
                    matched = false
                    break
                }
                if matched {
                    let ps = try vfNameString(name, try fvar.u16(record + 4 + 4 * axisCount))
                    if !ps.isEmpty {
                        return ps
                    }
                }
            }
        }
        var suffix = ""
        for axis in axes where axis.value != axis.defaultValue {
            suffix += "_" + vfShortest((axis.value * 100000).rounded(.toNearestOrAwayFromZero) / 100000) + axis.name
        }
        if suffix.isEmpty {
            let ps = try vfNameString(name, 6)
            if !ps.isEmpty {
                return ps
            }
        }
        var prefix = try vfNameString(name, 25)
        if prefix.isEmpty {
            prefix = try vfNameString(name, 6)
            if prefix.hasSuffix("-Regular") {
                prefix.removeLast("-Regular".count)
            }
        }
        if prefix.isEmpty {
            prefix = try vfNameString(name, 1)
        }
        var ps = ""
        for c in (prefix + suffix).unicodeScalars where c.value > 0x20 && c.value < 0x7F &&
            !"[](){}<>/%".unicodeScalars.contains(c) {
            ps.unicodeScalars.append(c)
        }
        return ps
    }
}

// The number as Go's strconv.FormatFloat(v, 'f', -1, 64) writes it: the
// fewest digits that read back as it, never an exponent, "350" and "87.5"
func vfShortest(_ v: Double) -> String {
    var s = "\(v)" // The shortest digits, Swift's description; "1e-05" or "1.5e+20" past its range
    var negative = false
    if s.hasPrefix("-") {
        negative = true
        s.removeFirst()
    }
    var exponent = 0
    if let e = s.firstIndex(where: { $0 == "e" || $0 == "E" }) {
        exponent = Int(s[s.index(after: e)...]) ?? 0
        s = String(s[..<e])
    }
    var digits = s.replacingOccurrences(of: ".", with: "")
    var point = (s.firstIndex(of: ".").map { s.distance(from: s.startIndex, to: $0) } ?? s.count) + exponent
    while digits.count > 1 && digits.hasPrefix("0") && point > 1 {
        digits.removeFirst()
        point -= 1
    }
    if point <= 0 {
        digits = String(repeating: "0", count: 1 - point) + digits
        point = 1
    } else if point > digits.count {
        digits += String(repeating: "0", count: point - digits.count)
    }
    var whole = String(digits.prefix(point))
    var fraction = String(digits.dropFirst(point))
    while fraction.hasSuffix("0") {
        fraction.removeLast()
    }
    while whole.count > 1 && whole.hasPrefix("0") {
        whole.removeFirst()
    }
    return (negative ? "-" : "") + whole + (fraction.isEmpty ? "" : "." + fraction)
}

// The usWidthClass nearest the width, in percent of the normal one
func vfWidthClass(_ percent: Double) -> Int64 {
    let widths: [Double] = [50, 62.5, 75, 87.5, 100, 112.5, 125, 150, 200]
    var widthClass = 1
    for (i, w) in widths.enumerated() where abs(percent - w) < abs(percent - widths[widthClass - 1]) {
        widthClass = i + 1
    }
    return Int64(widthClass)
}

func vfClampInt16(_ v: Int64) -> Int64 {
    return Swift.min(Swift.max(v, Int64(Int16.min)), Int64(Int16.max)) & 0xFFFF
}

func vfPut16(_ b: inout [UInt8], _ v: Int64) {
    b.append(UInt8(truncatingIfNeeded: v >> 8))
    b.append(UInt8(truncatingIfNeeded: v))
}

func vfPut32(_ b: inout [UInt8], _ v: Int64) {
    b.append(UInt8(truncatingIfNeeded: v >> 24))
    b.append(UInt8(truncatingIfNeeded: v >> 16))
    b.append(UInt8(truncatingIfNeeded: v >> 8))
    b.append(UInt8(truncatingIfNeeded: v))
}

func vfSet16(_ b: inout [UInt8], _ at: Int, _ v: Int64) {
    b[at] = UInt8(truncatingIfNeeded: v >> 8)
    b[at + 1] = UInt8(truncatingIfNeeded: v)
}

// The coordinate's delta packed, a byte or two, and its flags
func vfPackCoordinate(_ d: Int64, _ short: UInt8, _ sameOrPositive: UInt8, _ out: inout [UInt8]) -> UInt8 {
    if d == 0 {
        return sameOrPositive
    }
    if d > -256 && d < 256 {
        out.append(UInt8(d.magnitude))
        return d > 0 ? short | sameOrPositive : short
    }
    vfPut16(&out, vfClampInt16(d))
    return 0
}

// The deltas of the gvar table for one glyph at a time, in buffers used again
// for each
struct VFGvarReader {
    let t: VFData
    let axisCount: Int
    let sharedTuples: Int64
    let sharedCount: Int64
    let long: Bool
    let dataStart: Int64
    // What is left of the deltas the table may apply: a table made up to apply
    // many tuples to many points is refused, not worked through
    var work: Int64
    var dx: [Double] = []
    var dy: [Double] = []
    var tx: [Double] = []
    var ty: [Double] = []
    var touched: [Bool] = []
    var xs: [Int64] = []
    var ys: [Int64] = []
    var shared: [Int64] = []
    var points: [Int64] = []
    var refs: [Int] = []
    var peak: [Double]
    var start: [Double]
    var end: [Double]

    init(_ t: VFData, _ axisCount: Int, _ numGlyphs: Int) throws {
        if try t.u16(0) != 1 {
            throw badVarFont("a gvar table of an unknown version")
        }
        if try t.u16(4) != Int64(axisCount) {
            throw badVarFont("a gvar table not of the axes of the fvar table")
        }
        if try t.u16(12) != Int64(numGlyphs) {
            throw badVarFont("a gvar table not of the glyphs of the font")
        }
        self.t = t
        self.axisCount = axisCount
        self.sharedCount = try t.u16(6)
        self.sharedTuples = try t.u32(8)
        self.long = try t.u16(14) & 1 != 0
        self.dataStart = try t.u32(16)
        self.work = vfGvarWorkPerByte * t.len + vfGvarWorkPerByte << 16
        self.peak = [Double](repeating: 0, count: axisCount)
        self.start = [Double](repeating: 0, count: axisCount)
        self.end = [Double](repeating: 0, count: axisCount)
    }

    func glyphData(_ gid: Int64) throws -> VFData? {
        let from: Int64
        let to: Int64
        if long {
            (from, to) = (try t.u32(20 + 4 * gid), try t.u32(24 + 4 * gid))
        } else {
            (from, to) = (2 * (try t.u16(20 + 2 * gid)), 2 * (try t.u16(22 + 2 * gid)))
        }
        if from >= to {
            return nil
        }
        return try t.slice(dataStart + from, dataStart + to)
    }

    // The deltas of the glyph's n points (its points or components, then the
    // four phantom points) at the coordinates, in dx and dy: false if the
    // glyph has none
    mutating func deltas(_ gid: Int64, _ coords: [Double], _ shape: VFShape, _ glyph: VFGlyph, _ p: VFPoints,
                _ n: Int) throws -> Bool {
        guard let data = try glyphData(gid) else {
            return false
        }
        var count = try data.u16(0)
        let sharedPointNumbers = count & 0x8000 != 0
        count &= 0x0FFF
        var at = try data.u16(2) // The serialized data
        var sharedAll = false
        shared.removeAll(keepingCapacity: true)
        if sharedPointNumbers {
            (sharedAll, at) = try vfReadPackedPoints(data, at, &shared)
        }
        vfReset(&dx, n)
        vfReset(&dy, n)
        var header: Int64 = 4
        for _ in 0..<count {
            let size = try data.u16(header)
            let index = try data.u16(header + 2)
            header += 4
            if index & 0x8000 != 0 {
                for a in 0..<axisCount {
                    peak[a] = try data.f2dot14(header + 2 * Int64(a))
                }
                header += 2 * Int64(axisCount)
            } else {
                let sharedIndex = index & 0x0FFF
                if sharedIndex >= sharedCount {
                    throw badVarFont("a tuple that is not one of the shared tuples")
                }
                for a in 0..<axisCount {
                    peak[a] = try t.f2dot14(sharedTuples + 2 * (sharedIndex * Int64(axisCount) + Int64(a)))
                }
            }
            let intermediate = index & 0x4000 != 0
            if intermediate {
                for a in 0..<axisCount {
                    start[a] = try data.f2dot14(header + 2 * Int64(a))
                    end[a] = try data.f2dot14(header + 2 * Int64(axisCount + a))
                }
                header += 4 * Int64(axisCount)
            }
            let tuple = try data.slice(at, at + size)
            at += size
            let scalar = vfTupleScalar(coords, peak, start, end, intermediate)
            if scalar == 0 {
                continue
            }
            work -= Int64(n)
            if work < 0 {
                throw badVarFont("a gvar table of more deltas than its size can hold")
            }
            var q: Int64 = 0
            var all = sharedAll
            let isPrivate = index & 0x2000 != 0
            if isPrivate {
                points.removeAll(keepingCapacity: true)
                (all, q) = try vfReadPackedPoints(tuple, q, &points)
            }
            let tuplePoints = isPrivate ? points : shared
            let deltaCount = all ? n : tuplePoints.count
            q = try vfReadPackedDeltas(tuple, q, deltaCount, &xs)
            _ = try vfReadPackedDeltas(tuple, q, deltaCount, &ys)
            if all {
                for j in 0..<n {
                    dx[j] += scalar * Double(xs[j])
                    dy[j] += scalar * Double(ys[j])
                }
                continue
            }
            vfReset(&tx, n)
            vfReset(&ty, n)
            touched.removeAll(keepingCapacity: true)
            touched.append(contentsOf: repeatElement(false, count: n))
            for (j, point) in tuplePoints.enumerated() where point < Int64(n) {
                let k = Int(point)
                (tx[k], ty[k]) = (Double(xs[j]), Double(ys[j]))
                touched[k] = true
            }
            if glyph.contours > 0 {
                vfInferDeltas(&tx, &ty, touched, shape, glyph, p, &refs)
            }
            for j in 0..<n {
                dx[j] += scalar * tx[j]
                dy[j] += scalar * ty[j]
            }
        }
        return true
    }
}

func vfReset(_ buffer: inout [Double], _ n: Int) {
    buffer.removeAll(keepingCapacity: true)
    buffer.append(contentsOf: repeatElement(0, count: n))
}

// The scalar of a tuple's deltas at the coordinates: 1 at its peak, 0 outside
// its region
func vfTupleScalar(_ coords: [Double], _ peak: [Double], _ start: [Double], _ end: [Double],
                   _ intermediate: Bool) -> Double {
    var scalar = 1.0
    for (a, v) in coords.enumerated() {
        let p = peak[a]
        if p == 0 || v == p {
            continue
        }
        var lower = Swift.min(0, p)
        var upper = Swift.max(0, p)
        if intermediate {
            (lower, upper) = (start[a], end[a])
            if lower > p || p > upper || (lower < 0 && upper > 0) {
                continue // An invalid region: the axis does not limit it
            }
        }
        if v <= lower || v >= upper {
            return 0
        }
        if v < p {
            scalar = scalar * (v - lower) / (p - lower)
        } else {
            scalar = scalar * (upper - v) / (upper - p)
        }
    }
    return scalar
}

// The packed point numbers at the offset, appended to points: whether they are
// all the points (and none appended), and the offset after them
func vfReadPackedPoints(_ b: VFData, _ from: Int64, _ points: inout [Int64]) throws -> (Bool, Int64) {
    var at = from
    var count = try b.u8(at)
    at += 1
    if count == 0 {
        return (true, at)
    }
    if count & 0x80 != 0 {
        count = (count & 0x7F) << 8 | (try b.u8(at))
        at += 1
    }
    var point: Int64 = 0
    let first = points.count
    while Int64(points.count - first) < count {
        let control = try b.u8(at)
        at += 1
        let run = (control & 0x7F) + 1
        var j: Int64 = 0
        while j < run && Int64(points.count - first) < count {
            if control & 0x80 != 0 {
                point += try b.u16(at)
                at += 2
            } else {
                point += try b.u8(at)
                at += 1
            }
            points.append(point)
            j += 1
        }
    }
    return (false, at)
}

// The count packed deltas at the offset, in deltas: the offset after them
func vfReadPackedDeltas(_ b: VFData, _ from: Int64, _ count: Int, _ deltas: inout [Int64]) throws -> Int64 {
    var at = from
    deltas.removeAll(keepingCapacity: true)
    while deltas.count < count {
        let control = try b.u8(at)
        at += 1
        let run = (control & 0x3F) + 1
        var j: Int64 = 0
        while j < run && deltas.count < count {
            switch control & 0xC0 {
            case 0x80:
                deltas.append(0)
            case 0x40:
                deltas.append(try b.i16(at))
                at += 2
            case 0xC0:
                deltas.append(try b.i32(at))
                at += 4
            default:
                deltas.append(try b.i8(at))
                at += 1
            }
            j += 1
        }
    }
    return at
}

// The deltas of the points a tuple leaves out, inferred from those of the
// points before and after them on their contour (IUP)
func vfInferDeltas(_ tx: inout [Double], _ ty: inout [Double], _ touched: [Bool], _ shape: VFShape,
                   _ glyph: VFGlyph, _ p: VFPoints, _ refs: inout [Int]) {
    let base = glyph.pointsStart
    var start = 0
    for k in glyph.endsStart..<(glyph.endsStart + glyph.endsCount) {
        let end = shape.endPts[k]
        refs.removeAll(keepingCapacity: true)
        for i in start...end where touched[i] {
            refs.append(i)
        }
        if !refs.isEmpty && refs.count <= end - start {
            for (r, ref) in refs.enumerated() {
                let next = refs[(r + 1) % refs.count]
                var i = ref + 1
                while true {
                    if i > end {
                        i = start
                    }
                    if i == next {
                        break
                    }
                    tx[i] = vfInferDelta(p.x[base + i], p.x[base + ref], p.x[base + next], tx[ref], tx[next])
                    ty[i] = vfInferDelta(p.y[base + i], p.y[base + ref], p.y[base + next], ty[ref], ty[next])
                    i += 1
                }
            }
        }
        start = end + 1
    }
}

func vfInferDelta(_ v: Int32, _ a: Int32, _ b: Int32, _ da: Double, _ db: Double) -> Double {
    var (v1, v2, d1, d2) = (Int64(a), Int64(b), da, db)
    if v1 == v2 {
        return d1 == d2 ? d1 : 0
    }
    if v1 > v2 {
        (v1, v2, d1, d2) = (v2, v1, d2, d1)
    }
    let v = Int64(v)
    if v <= v1 {
        return d1
    }
    if v >= v2 {
        return d2
    }
    return d1 + Double(v - v1) * (d2 - d1) / Double(v2 - v1)
}

// An item variation store, its deltas read once each
struct VFItemVarStore {
    let t: VFData
    var data: [Int64] = []    // The offsets of the item variation data
    var scalars: [Double] = []
    var deltas: [[Double]]

    init(_ t: VFData, _ at: Int64, _ coords: [Double]) throws {
        self.t = t
        if try t.u16(at) != 1 {
            throw badVarFont("an item variation store of an unknown format")
        }
        let regions = at + (try t.u32(at + 2))
        let count = try t.u16(at + 6)
        for i in 0..<count {
            data.append(at + (try t.u32(at + 8 + 4 * i)))
        }
        let axisCount = Int(try t.u16(regions))
        if axisCount != coords.count {
            throw badVarFont("a variation region list not of the axes of the fvar table")
        }
        let regionCount = try t.u16(regions + 2)
        var start = [Double](repeating: 0, count: axisCount)
        var peak = [Double](repeating: 0, count: axisCount)
        var end = [Double](repeating: 0, count: axisCount)
        for r in 0..<regionCount {
            for a in 0..<axisCount {
                let record = regions + 4 + 6 * (r * Int64(axisCount) + Int64(a))
                (start[a], peak[a], end[a]) = (try t.f2dot14(record), try t.f2dot14(record + 2),
                                               try t.f2dot14(record + 4))
            }
            scalars.append(vfTupleScalar(coords, peak, start, end, true))
        }
        deltas = [[Double]](repeating: [], count: data.count)
    }

    mutating func delta(_ outer: Int64, _ inner: Int64) throws -> Double {
        if outer >= Int64(data.count) {
            return 0
        }
        let o = Int(outer)
        if deltas[o].isEmpty {
            deltas[o] = [Double](repeating: .nan, count: Int(try t.u16(data[o])))
        }
        if inner >= Int64(deltas[o].count) {
            return 0
        }
        let i = Int(inner)
        if !deltas[o][i].isNaN {
            return deltas[o][i]
        }
        let d = try readDelta(o, inner)
        deltas[o][i] = d
        return d
    }

    func readDelta(_ outer: Int, _ inner: Int64) throws -> Double {
        let d = data[outer]
        let itemCount = try t.u16(d)
        var wordCount = try t.u16(d + 2)
        let long = wordCount & 0x8000 != 0
        wordCount &= 0x7FFF
        let regionCount = try t.u16(d + 4)
        if inner >= itemCount || wordCount > regionCount {
            return 0
        }
        let (wordSize, smallSize): (Int64, Int64) = long ? (4, 2) : (2, 1)
        let rowSize = wordCount * wordSize + (regionCount - wordCount) * smallSize
        var at = d + 6 + 2 * regionCount + inner * rowSize
        var sum = 0.0
        for k in 0..<regionCount {
            let v: Int64
            if k < wordCount && long {
                v = try t.i32(at)
            } else if k < wordCount || long {
                v = try t.i16(at)
            } else {
                v = try t.i8(at)
            }
            at += k < wordCount ? wordSize : smallSize
            let region = try t.u16(d + 6 + 2 * k)
            if region >= Int64(scalars.count) {
                throw badVarFont("an item variation of a region that is not in the list")
            }
            sum += scalars[Int(region)] * Double(v)
        }
        return sum
    }
}

// The offsets in a value record of the values that have a device table, and
// of their devices
struct VFValueLayout {
    var count = 0
    var value: [Int64] = [0, 0, 0, 0]
    var devices: [Int64] = [0, 0, 0, 0]

    init(_ format: Int64) {
        var fields = [Int64](repeating: 0, count: 8)
        var offset: Int64 = 0
        for bit in 0..<8 where format & (1 << bit) != 0 {
            fields[bit] = offset
            offset += 2
        }
        for bit in 4..<8 where format & (1 << bit) != 0 && format & (1 << (bit - 4)) != 0 {
            value[count] = fields[bit - 4]
            devices[count] = fields[bit]
            count += 1
        }
    }
}

func vfValueRecordSize(_ format: Int64) -> Int64 {
    return 2 * Int64((format & 0xFF).nonzeroBitCount)
}

// The GPOS table copied and its device tables applied, each subtable, pair
// set and anchor once
struct VFGposPatcher {
    var t: [UInt8]
    var store: VFItemVarStore
    var done = Set<Int64>()

    init(_ t: [UInt8], _ store: VFItemVarStore) {
        self.t = t
        self.store = store
    }

    func u16(_ at: Int64) throws -> Int64 {
        guard at >= 0 && at <= Int64(t.count) - 2 else {
            throw badVarFont("an offset outside its table")
        }
        return Int64(t[Int(at)]) << 8 | Int64(t[Int(at) + 1])
    }

    mutating func once(_ at: Int64) -> Bool {
        return done.insert(at).inserted
    }

    mutating func subtable(_ lookupType: Int64, _ at: Int64) throws {
        if !once(at) {
            return
        }
        switch lookupType {
        case 9:
            let extType = try u16(at + 2)
            if extType != 9 {
                let offset = try VFData(t).u32(at + 4)
                try subtable(extType, at + offset)
            }
        case 1:
            let (format, valueFormat) = (try u16(at), try u16(at + 4))
            let layout = VFValueLayout(valueFormat)
            if layout.count == 0 {
                return
            }
            if format == 1 {
                try value(at + 6, layout, at)
            } else if format == 2 {
                let size = vfValueRecordSize(valueFormat)
                for i in 0..<(try u16(at + 6)) {
                    try value(at + 8 + i * size, layout, at)
                }
            }
        case 2:
            try pairs(at)
        case 3:
            for i in 0..<(try u16(at + 4)) {
                for anchor in [try u16(at + 6 + 4 * i), try u16(at + 8 + 4 * i)] where anchor != 0 {
                    try self.anchor(at + anchor)
                }
            }
        case 4, 6:
            let classCount = try u16(at + 6)
            try markArray(at + (try u16(at + 8)))
            let bases = at + (try u16(at + 10))
            for i in 0..<(try u16(bases) * classCount) {
                let anchor = try u16(bases + 2 + 2 * i)
                if anchor != 0 {
                    try self.anchor(bases + anchor)
                }
            }
        case 5:
            let classCount = try u16(at + 6)
            try markArray(at + (try u16(at + 8)))
            let ligatures = at + (try u16(at + 10))
            for i in 0..<(try u16(ligatures)) {
                let attach = ligatures + (try u16(ligatures + 2 + 2 * i))
                if !once(attach) {
                    continue
                }
                for k in 0..<(try u16(attach) * classCount) {
                    let anchor = try u16(attach + 2 + 2 * k)
                    if anchor != 0 {
                        try self.anchor(attach + anchor)
                    }
                }
            }
        default:
            break
        }
    }

    mutating func pairs(_ at: Int64) throws {
        let (format, format1, format2) = (try u16(at), try u16(at + 4), try u16(at + 6))
        let (size1, size2) = (vfValueRecordSize(format1), vfValueRecordSize(format2))
        let (layout1, layout2) = (VFValueLayout(format1), VFValueLayout(format2))
        if layout1.count == 0 && layout2.count == 0 {
            return
        }
        if format == 1 {
            for i in 0..<(try u16(at + 8)) {
                // The device offsets of a pair set's records are from the set
                let set = at + (try u16(at + 10 + 2 * i))
                if !once(set) {
                    continue
                }
                for j in 0..<(try u16(set)) {
                    let record = set + 2 + j * (2 + size1 + size2)
                    try value(record + 2, layout1, set)
                    try value(record + 2 + size1, layout2, set)
                }
            }
        } else if format == 2 {
            let records = try u16(at + 12) * u16(at + 14)
            for i in 0..<records {
                let record = at + 16 + i * (size1 + size2)
                try value(record, layout1, at)
                try value(record + size1, layout2, at)
            }
        }
    }

    mutating func markArray(_ at: Int64) throws {
        if !once(at) {
            return
        }
        for i in 0..<(try u16(at)) {
            let anchor = try u16(at + 4 + 4 * i)
            if anchor != 0 {
                try self.anchor(at + anchor)
            }
        }
    }

    mutating func anchor(_ at: Int64) throws {
        if !once(at) {
            return
        }
        if try u16(at) != 3 {
            return
        }
        for i: Int64 in 0..<2 {
            let device = try u16(at + 6 + 2 * i)
            if device != 0 {
                try patch(at + 2 + 2 * i, at + 6 + 2 * i, at + device)
            }
        }
    }

    mutating func value(_ at: Int64, _ layout: VFValueLayout, _ base: Int64) throws {
        for i in 0..<layout.count {
            let device = try u16(at + layout.devices[i])
            if device != 0 {
                try patch(at + layout.value[i], at + layout.devices[i], base + device)
            }
        }
    }

    // The value moved by the delta of its VariationIndex table, and the device
    // offset made null; a device table of hinting is left as it is
    mutating func patch(_ value: Int64, _ deviceOffset: Int64, _ device: Int64) throws {
        let len = Int64(t.count)
        if device < 0 || device > len - 6 || value > len - 2 || deviceOffset > len - 2 {
            throw badVarFont("a device table outside the GPOS table")
        }
        let (v, o, d) = (Int(value), Int(deviceOffset), Int(device))
        if t[d + 4] != 0x80 || t[d + 5] != 0 {
            return // A device table of the hinting
        }
        let outer = Int64(t[d]) << 8 | Int64(t[d + 1])
        let inner = Int64(t[d + 2]) << 8 | Int64(t[d + 3])
        let current = Int64(Int16(bitPattern: UInt16(t[v]) << 8 | UInt16(t[v + 1])))
        let delta = try store.delta(outer, inner)
        vfSet16(&t, v, vfClampInt16(otRound(Double(current) + delta)))
        vfSet16(&t, o, 0)
    }
}

// The name of the ID in the name table: of Windows in English, else of the Mac
func vfNameString(_ name: VFData, _ nameID: Int64) throws -> String {
    let count = try name.u16(2)
    let storage = try name.u16(4)
    var mac = ""
    for i in 0..<count {
        let r = 6 + 12 * i
        if try name.u16(r + 6) != nameID {
            continue
        }
        let (platform, encoding, language) = (try name.u16(r), try name.u16(r + 2), try name.u16(r + 4))
        let (length, offset) = (try name.u16(r + 8), try name.u16(r + 10))
        if storage + offset + length > name.len {
            continue
        }
        let text = try name.slice(storage + offset, storage + offset + length).array
        if platform == 3 && (encoding == 1 || encoding == 10) && language == 0x409 {
            var units: [UInt16] = []
            var k = 0
            while k + 1 < text.count {
                units.append(UInt16(text[k]) << 8 | UInt16(text[k + 1]))
                k += 2
            }
            return String(decoding: units, as: UTF16.self)
        }
        if platform == 1 && encoding == 0 && language == 0 && mac.isEmpty {
            mac = String(decoding: text, as: UTF8.self)
        }
    }
    return mac
}

// The font file of the tables, in the order of their tags, with their
// checksums and head's checkSumAdjustment
func writeSfnt(_ tables: [UInt32: ArraySlice<UInt8>]) -> [UInt8] {
    let tags = tables.keys.sorted()
    let n = tags.count
    var entrySelector = 0
    while 1 << (entrySelector + 1) <= n {
        entrySelector += 1
    }
    let searchRange = 16 << entrySelector
    var size = 12 + 16 * n
    for table in tables.values {
        size += (table.count + 3) & ~3
    }
    var font: [UInt8] = []
    font.reserveCapacity(size)
    // 'OTTO' for CFF outlines
    vfPut32(&font, tables[vfTag("CFF ")] != nil ? 0x4F54544F : 0x00010000)
    vfPut16(&font, Int64(n))
    vfPut16(&font, Int64(searchRange))
    vfPut16(&font, Int64(entrySelector))
    vfPut16(&font, Int64(16 * n - searchRange))
    var offset = 12 + 16 * n
    var fontSum: UInt32 = 0
    for tag in tags {
        let table = tables[tag]!
        let sum = vfChecksum(table)
        fontSum = fontSum &+ sum
        vfPut32(&font, Int64(tag))
        vfPut32(&font, Int64(sum))
        vfPut32(&font, Int64(offset))
        vfPut32(&font, Int64(table.count))
        offset += (table.count + 3) & ~3
    }
    fontSum = fontSum &+ vfChecksum(font[...])
    var headAt: Int? = nil
    for tag in tags {
        if tag == vfTag("head") {
            headAt = font.count
        }
        font.append(contentsOf: tables[tag]!)
        while font.count % 4 != 0 {
            font.append(0)
        }
    }
    if let at = headAt {
        let adjustment = UInt32(0xB1B0AFBA) &- fontSum
        font[at + 8] = UInt8(adjustment >> 24)
        font[at + 9] = UInt8(adjustment >> 16 & 0xFF)
        font[at + 10] = UInt8(adjustment >> 8 & 0xFF)
        font[at + 11] = UInt8(adjustment & 0xFF)
    }
    return font
}

func vfChecksum(_ b: ArraySlice<UInt8>) -> UInt32 {
    var sum: UInt32 = 0
    var i = b.startIndex
    while i + 3 < b.endIndex {
        sum = sum &+ (UInt32(b[i]) << 24 | UInt32(b[i + 1]) << 16 | UInt32(b[i + 2]) << 8 | UInt32(b[i + 3]))
        i += 4
    }
    var last: UInt32 = 0
    var shift: UInt32 = 24
    while i < b.endIndex {
        last |= UInt32(b[i]) << shift
        shift -= 8
        i += 1
    }
    return sum &+ last
}
