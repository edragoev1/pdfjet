/**
 * FontInstancerCFF2.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

// The instances of variable fonts of CFF2 outlines, variable .otf files such
// as Adobe's Source Serif 4 and Source Sans 3: the CFF2 table, as the
// OpenType specification, version 1.9, describes it, its charstrings run at
// the coordinates of the instance, their blends resolved and their
// subroutines called, and written again as the charstrings of a CFF table of
// version 1 (Technical Notes #5176 and #5177), which a static .otf has. The
// advance widths are those of the HVAR table at the coordinates.
//
// The instance is a CIDFont of the ordering Adobe-Identity-0, each glyph its
// own CID, of one Font DICT and no subroutines, as CFFSubset writes a font.
// Its charstrings draw the outlines and no hints, as viewers draw a PDF's
// text at any size, which the instances of TrueType fonts leave out too:
// each point is rounded to the unit of the font, as the points of a glyf
// table are, and the path written with rmoveto, rlineto and rrcurveto alone.
//
// The same bytes as Go's: the operations on Doubles are Go's, in its order,
// and Swift fuses no multiplication with an addition.

// The operators of the DICTs of a CFF2 table that the instance reads
let cff2CharStrings = 17
let cff2Private = 18
let cff2Subrs = 19
let cff2VSIndex = 22
let cff2Blend = 23
let cff2VStore = 24
let cff2FontMatrix = 12 << 8 | 7
let cff2FDArray = 12 << 8 | 36
let cff2FDSelect = 12 << 8 | 37

// The most operands a charstring of CFF2 may have on its stack, and how deep
// its subroutines may call each other
let cff2MaxStack = 513
let cff2MaxDepth = 10

// The most operators a glyph's charstring may run, its subroutines included:
// a font of subroutines that call each other ten deep, each calling many,
// would run billions
let cff2MaxOps = 1 << 16

// How much work the charstrings of a CFF2 table may do in all, an operator
// run or a point made each costing 1, for each byte of the table, and for
// each of 65,536 more: the fonts tried, Source Sans 3 the most, do 1.23 for
// each byte. The limit of a glyph alone would let an invalid font of 65,535
// glyphs, each calling one long subroutine, make billions of points. Int64:
// a table near 128 MB, times 16, is past an Int of 32 bits
let cff2WorkPerByte: Int64 = 16

// A Font DICT of a CFF2 table: the local subroutines of its Private DICT and
// the vsindex its charstrings start with
struct CFF2FD {
    var subrs: [(Int64, Int64)] = []
    var vsindex: Int64 = 0
}

// The CFF2 table of a variable font, read once for its instances
struct CFF2Font {
    let t: VFData
    var charStrings: [(Int64, Int64)] = []  // The objects of an INDEX, as offsets in the table
    var globalSubrs: [(Int64, Int64)] = []
    var fds: [CFF2FD] = []
    var fdOf: [Int] = []                    // The Font DICT of each glyph
    var vstore: Int64 = -1                  // The offset of the item variation store, or -1
    var fontMatrix: [Double]? = nil         // The Top DICT's FontMatrix, or nil

    // The CFF2 table of the font, and of numGlyphs glyphs
    static func read(_ t: VFData, _ numGlyphs: Int) throws -> CFF2Font {
        if try t.u8(0) != 2 {
            throw badVarFont("a CFF2 table of the major version \(try t.u8(0))")
        }
        let headerSize = try t.u8(2)
        let topSize = try t.u16(3)
        var font = CFF2Font(t: t)
        let top = try t.slice(headerSize, headerSize + topSize)
        var charStrings: Int64 = -1
        var fdArray: Int64 = -1
        var fdSelect: Int64 = -1
        try cff2ReadDict(top) { op, operands in
            switch op {
            case cff2CharStrings:
                charStrings = cff2Offset(operands)
            case cff2FDArray:
                fdArray = cff2Offset(operands)
            case cff2FDSelect:
                fdSelect = cff2Offset(operands)
            case cff2VStore:
                font.vstore = cff2Offset(operands)
            case cff2FontMatrix:
                if operands.count == 6 {
                    font.fontMatrix = operands
                }
            default:
                break
            }
        }
        if charStrings < 0 || fdArray < 0 {
            throw badVarFont("a CFF2 table of no CharStrings or no FDArray")
        }
        font.globalSubrs = try cff2ReadIndex(t, headerSize + topSize).0
        font.charStrings = try cff2ReadIndex(t, charStrings).0
        if font.charStrings.count != numGlyphs {
            throw badVarFont("a CFF2 table not of the glyphs of the maxp table")
        }
        let fds = try cff2ReadIndex(t, fdArray).0
        if fds.isEmpty {
            throw badVarFont("a CFF2 table of no Font DICTs")
        }
        for fd in fds {
            var size: Int64 = 0
            var offset: Int64 = 0
            try cff2ReadDict(try t.slice(fd.0, fd.1)) { op, operands in
                if op == cff2Private && operands.count == 2 {
                    // Truncated, as Go's int(): an operand out of range is a
                    // size or an offset outside the table, as there
                    (size, offset) = (vfInt64(operands[0]), vfInt64(operands[1]))
                }
            }
            font.fds.append(try font.readPrivate(size, offset))
        }
        font.fdOf = [Int](repeating: 0, count: numGlyphs)
        if fdSelect >= 0 {
            try font.readFDSelect(fdSelect, numGlyphs)
        } else if font.fds.count > 1 {
            throw badVarFont("a CFF2 table of many Font DICTs and no FDSelect")
        }
        return font
    }

    // The Private DICT of the size at the offset: its local subroutines and
    // its vsindex
    func readPrivate(_ size: Int64, _ offset: Int64) throws -> CFF2FD {
        var fd = CFF2FD()
        if size < 0 || offset < 0 || size > t.len - offset {
            throw badVarFont("a Private DICT outside the CFF2 table")
        }
        var subrs: Int64 = -1
        try cff2ReadDict(try t.slice(offset, offset + size)) { op, operands in
            switch op {
            case cff2Subrs:
                subrs = cff2Offset(operands)
            case cff2VSIndex:
                fd.vsindex = cff2Offset(operands)
            default:
                break
            }
        }
        if subrs >= 0 {
            fd.subrs = try cff2ReadIndex(t, offset + subrs).0
        }
        return fd
    }

    // The Font DICT of each glyph from the FDSelect at the offset, of the
    // format 0, 3 or 4
    mutating func readFDSelect(_ at: Int64, _ numGlyphs: Int) throws {
        let t = self.t
        let glyphs = Int64(numGlyphs)
        func ranges(_ count: Int64, _ first: Int64, _ fdSize: Int, _ step: Int64,
                    _ read: (Int64) throws -> Int64) throws {
            var i: Int64 = 0
            while i < count {
                let record = first + i * step
                let start = try read(record)
                let fd = fdSize == 1 ? try t.u8(record + step - 1) : try t.u16(record + step - 2)
                var end = try read(first + count * step)
                if i + 1 < count {
                    end = try read(record + step)
                }
                if start > end || end > glyphs || fd >= Int64(fds.count) {
                    throw badVarFont("an FDSelect of ranges out of order")
                }
                var gid = start
                while gid < end {
                    fdOf[Int(gid)] = Int(fd)
                    gid += 1
                }
                i += 1
            }
        }
        switch try t.u8(at) {
        case 0:
            for gid in 0..<numGlyphs {
                let fd = try t.u8(at + 1 + Int64(gid))
                if fd >= Int64(fds.count) {
                    throw badVarFont("an FDSelect of a Font DICT it has not")
                }
                fdOf[gid] = Int(fd)
            }
        case 3:
            try ranges(try t.u16(at + 1), at + 3, 1, 3, t.u16)
        case 4:
            try ranges(try t.u32(at + 1), at + 5, 2, 6, t.u32)
        default:
            throw badVarFont("an FDSelect of an unknown format")
        }
    }
}

// The one operand of an offset, or -1 for operands that are not one offset
func cff2Offset(_ operands: [Double]) -> Int64 {
    if operands.count != 1 || operands[0] < 0 || operands[0] > Double(Int32.max) {
        return -1
    }
    return Int64(operands[0])
}

// The INDEX at the offset, whose count is a Card32 in a CFF2 table: its
// objects and where it ends
func cff2ReadIndex(_ t: VFData, _ at: Int64) throws -> ([(Int64, Int64)], Int64) {
    let count = try t.u32(at)
    if count == 0 {
        return ([], at + 4)
    }
    let offSize = try t.u8(at + 4)
    if offSize < 1 || offSize > 4 || count > (t.len - at) / offSize {
        throw badVarFont("an INDEX of the CFF2 table that cannot be read")
    }
    let offsets = at + 5
    let data = offsets + (count + 1) * offSize - 1
    func offset(_ i: Int64) throws -> Int64 {
        var v: Int64 = 0
        for k in 0..<offSize {
            v = v << 8 | (try t.u8(offsets + i * offSize + k))
        }
        return data + v
    }
    var objects: [(Int64, Int64)] = []
    objects.reserveCapacity(Int(count))
    var previous = try offset(0)
    for i in 0..<count {
        let next = try offset(i + 1)
        if next < previous || next > t.len {
            throw badVarFont("an INDEX of the CFF2 table of offsets out of order")
        }
        objects.append((previous, next))
        previous = next
    }
    return (objects, previous)
}

// Reads the operators of a DICT and gives each its operands. The operands a
// blend makes are those of its default values: the Top DICT and the Font
// DICTs have none, and of a Private DICT the instance keeps only the local
// subroutines and the vsindex, which do not vary.
func cff2ReadDict(_ d: VFData, _ op: (Int, [Double]) throws -> Void) throws {
    var operands: [Double] = []
    var at: Int64 = 0
    while at < d.len {
        let b0 = try d.u8(at)
        switch b0 {
        case 0...21:
            var code = Int(b0)
            at += 1
            if b0 == 12 {
                code = 12 << 8 | Int(try d.u8(at))
                at += 1
            }
            try op(code, operands)
            operands.removeAll(keepingCapacity: true)
        case Int64(cff2Blend):
            // The values blended are those of a hint of the Private DICT,
            // which the instance does not keep: they are let go
            at += 1
            operands.removeAll(keepingCapacity: true)
        case Int64(cff2VSIndex), Int64(cff2VStore):
            try op(Int(b0), operands)
            operands.removeAll(keepingCapacity: true)
            at += 1
        case 28:
            operands.append(Double(try d.i16(at + 1)))
            at += 3
        case 29:
            operands.append(Double(try d.i32(at + 1)))
            at += 5
        case 30:
            let (v, next) = try cff2ReadReal(d, at + 1)
            operands.append(v)
            at = next
        case 32...246:
            operands.append(Double(b0 - 139))
            at += 1
        case 247...250:
            operands.append(Double((b0 - 247) * 256 + (try d.u8(at + 1)) + 108))
            at += 2
        case 251...254:
            operands.append(Double(-(b0 - 251) * 256 - (try d.u8(at + 1)) - 108))
            at += 2
        default:
            throw badVarFont("a DICT of the CFF2 table that cannot be read")
        }
        if operands.count > cff2MaxStack {
            throw badVarFont("a DICT of too many operands")
        }
    }
}

// The real number of a DICT, its nibbles after the byte 30, and where it ends
func cff2ReadReal(_ d: VFData, _ from: Int64) throws -> (Double, Int64) {
    var text: [UInt8] = []
    var at = from
    while true {
        let b = try d.u8(at)
        at += 1
        for nibble in [b >> 4, b & 15] {
            switch nibble {
            case 0...9:
                text.append(UInt8(48 + nibble))
            case 0xa:
                text.append(UInt8(ascii: "."))
            case 0xb:
                text.append(UInt8(ascii: "E"))
            case 0xc:
                text.append(UInt8(ascii: "E"))
                text.append(UInt8(ascii: "-"))
            case 0xe:
                text.append(UInt8(ascii: "-"))
            case 0xf:
                return (cff2ParseReal(text), at)
            default:
                break
            }
        }
        if text.count > 64 {
            throw badVarFont("a real number of a DICT too long")
        }
    }
}

// The text of a real number of a DICT parsed, 0 for one that is not a number.
// A character out of place counts as Go counts it, its byte less that of '0',
// wrapped.
func cff2ParseReal(_ text: [UInt8]) -> Double {
    var mantissa = 0.0
    var exponent = 0
    var scale = 0
    var negative = false
    var inExponent = false
    var negativeExponent = false
    var point = false
    for (i, c) in text.enumerated() {
        if c == UInt8(ascii: "-") && i == 0 {
            negative = true
        } else if c == UInt8(ascii: "-") && inExponent {
            negativeExponent = true
        } else if c == UInt8(ascii: "E") {
            inExponent = true
        } else if c == UInt8(ascii: ".") {
            point = true
        } else if inExponent {
            exponent = exponent * 10 + Int(c &- 48)
            if exponent > 400 {
                return 0
            }
        } else {
            mantissa = mantissa * 10 + Double(c &- 48)
            if point {
                scale += 1
            }
        }
    }
    if negativeExponent {
        exponent = -exponent
    }
    var v = mantissa * goPow10(exponent - scale)
    if negative {
        v = -v
    }
    if v.isNaN || v.isInfinite {
        return 0
    }
    return v
}

// 10 to the power of n as Go's math.Pow(10, n) reckons it: the bits of n
// multiplied by repeated squaring of 10's fraction and exponent, the
// reciprocal for an n below 0, and the exponent applied at the end
func goPow10(_ n: Int) -> Double {
    if n == 0 {
        return 1
    }
    if n == 1 {
        return 10
    }
    var a1 = 1.0
    var ae = 0
    var x1 = 0.625 // 10 = 0.625 * 2^4
    var xe = 4
    var i = n.magnitude
    while i != 0 {
        if xe < -(1 << 12) || 1 << 12 < xe {
            ae += xe
            break
        }
        if i & 1 == 1 {
            a1 *= x1
            ae += xe
        }
        x1 *= x1
        xe <<= 1
        if x1 < 0.5 {
            x1 += x1
            xe -= 1
        }
        i >>= 1
    }
    if n < 0 {
        a1 = 1 / a1
        ae = -ae
    }
    return goLdexp(a1, ae)
}

// frac * 2^exp as Go's math.Ldexp makes it: rounded once, by a
// multiplication, for a result below the least normal number
func goLdexp(_ frac: Double, _ exp: Int) -> Double {
    if frac == 0 || !frac.isFinite {
        return frac
    }
    var f = frac
    var e = exp
    if abs(f) < Double.leastNormalMagnitude {
        f *= 4503599627370496 // 2^52
        e -= 52
    }
    var x = f.bitPattern
    e += Int((x >> 52) & 0x7FF) - 1023
    if e < -1075 {
        return f < 0 ? -0.0 : 0.0
    }
    if e > 1023 {
        return f < 0 ? -Double.infinity : Double.infinity
    }
    var m = 1.0
    if e < -1022 {
        e += 53
        m = 1.0 / 9007199254740992 // 2^-53
    }
    x &= ~(UInt64(0x7FF) << 52)
    x |= UInt64(e + 1023) << 52
    return m * Double(bitPattern: x)
}

// The outline of a glyph of the instance: its points, rounded, each of a
// moveto, a lineto or the three of a curveto, and its bounds
struct CFF2Glyph {
    var ops: [UInt8] = []       // "M", "L" and "C", one for each point or each three
    var points: [Int64] = []    // x and y of each point
    var bounds: [Double] = [0, 0, 0, 0]
    var empty = false

    // Appends the Type 2 charstring of the outline and the advance width: the
    // width, then each contour's moveto and its lines and curves, at most 48
    // operands to an operator, and endchar
    func appendCharString(_ cs: inout [UInt8], _ advance: Int64) {
        cffAppendInt(&cs, advance)
        let p = points
        var x: Int64 = 0
        var y: Int64 = 0
        var at = 0
        var args = 0
        var pending: UInt8 = 0 // The operator of the operands written, not yet written itself
        for op in ops {
            var count = 2
            var code: UInt8 = 21
            if op == UInt8(ascii: "L") {
                code = 5
            } else if op == UInt8(ascii: "C") {
                (count, code) = (6, 8)
            }
            if pending != 0 && (code != pending || code == 21 || args + count > 48) {
                cs.append(pending)
                (pending, args) = (0, 0)
            }
            var k = 0
            while k < count {
                cffAppendInt(&cs, p[at] &- x)
                cffAppendInt(&cs, p[at + 1] &- y)
                (x, y) = (p[at], p[at + 1])
                at += 2
                k += 2
            }
            pending = code
            args += count
        }
        if pending != 0 {
            cs.append(pending)
        }
        cs.append(14)
    }
}

extension VFItemVarStore {
    // The scalars of the regions of the item variation data of the index, at
    // the coordinates
    func regionScalars(_ outer: Int) throws -> [Double] {
        if outer < 0 || outer >= data.count {
            throw badVarFont("a vsindex of item variation data the store has not")
        }
        let d = data[outer]
        let count = Int(try t.u16(d + 4))
        var regionScalars = [Double](repeating: 0, count: count)
        for k in 0..<count {
            let region = try t.u16(d + 6 + 2 * Int64(k))
            if region >= Int64(scalars.count) {
                throw badVarFont("an item variation of a region that is not in the list")
            }
            regionScalars[k] = scalars[Int(region)]
        }
        return regionScalars
    }
}

// The bias of the numbers of the subroutines of an INDEX
func cff2SubrBias(_ count: Int) -> Int {
    if count < 1240 {
        return 107
    }
    if count < 33900 {
        return 1131
    }
    return 32768
}

// Runs the charstrings of a glyph at the coordinates of an instance: a
// struct: Swift checks the properties of a class for exclusive access at run
// time, and those checks took half the time of an instance
struct CFF2Runner {
    let font: CFF2Font
    var store: VFItemVarStore? = nil
    var fd = 0
    var stack: [Double] = []
    var scalars: [Double]? = nil // Those of the regions of the current vsindex
    var vsindex = 0
    var ops = 0
    var work: Int64 // The work left in the whole font: each operator and each point costs 1
    var scalarsOfIndex: [Int: [Double]] = [:] // The scalars of the regions of each vsindex, worked out once
    var stems = 0
    var x = 0.0
    var y = 0.0
    var glyph = CFF2Glyph() // The outline run, its buffers used again for each glyph

    init(_ font: CFF2Font, work: Int64) {
        self.font = font
        self.work = work
    }

    // Runs the charstring of the glyph and returns its outline, whose buffers
    // the runner uses again for the next outline once the caller lets it go
    mutating func outline(_ gid: Int) throws -> CFF2Glyph {
        glyph.ops.removeAll(keepingCapacity: true)
        glyph.points.removeAll(keepingCapacity: true)
        fd = font.fdOf[gid]
        stack.removeAll(keepingCapacity: true)
        vsindex = Int(font.fds[fd].vsindex) // -1 to 2^31-1, an Int of 32 bits too
        scalars = nil
        (ops, stems) = (0, 0)
        (x, y) = (0, 0)
        let cs = font.charStrings[gid]
        try run(try font.t.slice(cs.0, cs.1), 0)
        glyph.empty = glyph.ops.isEmpty
        glyph.bounds = glyph.empty ? [0, 0, 0, 0] : cff2Bounds(glyph)
        return glyph
    }

    // The scalars of the regions of the current vsindex
    mutating func scalarsOf() throws -> [Double] {
        if let scalars = scalars {
            return scalars
        }
        guard let store = store else {
            throw badVarFont("a blend in a CFF2 table of no item variation store")
        }
        if let regionScalars = scalarsOfIndex[vsindex] {
            scalars = regionScalars
            return regionScalars
        }
        let regionScalars = try store.regionScalars(vsindex)
        scalarsOfIndex[vsindex] = regionScalars
        scalars = regionScalars
        return regionScalars
    }

    // Runs a charstring, or a subroutine at the depth
    mutating func run(_ cs: VFData, _ depth: Int) throws {
        if depth > cff2MaxDepth {
            throw badVarFont("subroutines that call each other too deep")
        }
        var at: Int64 = 0
        while at < cs.len {
            let b0 = try cs.u8(at)
            if b0 >= 32 || b0 == 28 {
                var v: Double
                if b0 == 28 {
                    v = Double(try cs.i16(at + 1))
                    at += 3
                } else if b0 <= 246 {
                    v = Double(b0 - 139)
                    at += 1
                } else if b0 <= 250 {
                    v = Double((b0 - 247) * 256 + (try cs.u8(at + 1)) + 108)
                    at += 2
                } else if b0 <= 254 {
                    v = Double(-(b0 - 251) * 256 - (try cs.u8(at + 1)) - 108)
                    at += 2
                } else {
                    v = Double(try cs.i32(at + 1)) / 65536
                    at += 5
                }
                if stack.count >= cff2MaxStack {
                    throw badVarFont("a charstring of too many operands")
                }
                stack.append(v)
                continue
            }
            at += 1
            var op = Int(b0)
            if b0 == 12 {
                op = 12 << 8 | Int(try cs.u8(at))
                at += 1
            }
            ops += 1
            try spend()
            if ops > cff2MaxOps {
                throw badVarFont("a charstring that runs too long")
            }
            switch op {
            case 10, 29: // callsubr, callgsubr
                let subrs = op == 29 ? font.globalSubrs : font.fds[fd].subrs
                let n = try pop1() + cff2SubrBias(subrs.count)
                if n < 0 || n >= subrs.count {
                    throw badVarFont("a call of a subroutine the font has not")
                }
                try run(try font.t.slice(subrs[n].0, subrs[n].1), depth + 1)
            case 15: // vsindex
                vsindex = try pop1()
                scalars = nil
            case 16: // blend
                try blend()
            case 19, 20: // hintmask, cntrmask: their stems first, then their bytes
                stems += stack.count / 2
                stack.removeAll(keepingCapacity: true)
                at += Int64((stems + 7) / 8)
            case 1, 3, 18, 23: // hstem, vstem, hstemhm, vstemhm
                stems += stack.count / 2
                stack.removeAll(keepingCapacity: true)
            default:
                try draw(op)
                stack.removeAll(keepingCapacity: true)
            }
        }
    }

    // Pops the operand of a call or a vsindex
    mutating func pop1() throws -> Int {
        guard let v = stack.popLast() else {
            throw badVarFont("an operator of no operand")
        }
        if v < -Double(1 << 30) || v > Double(1 << 30) {
            throw badVarFont("an operand out of range")
        }
        // NaN, which no charstring makes, as Go's int() makes it on amd64:
        // the least Int, out of every range
        return v.isNaN ? Int.min : Int(v)
    }

    // Replaces its operands with the values they blend: n default values,
    // then the deltas of each, one for each region of the vsindex, then n
    mutating func blend() throws {
        let n = try pop1()
        let scalars = try scalarsOf()
        let k = scalars.count
        if n < 0 || n > stack.count || n * (k + 1) > stack.count {
            throw badVarFont("a blend of more values than its operands")
        }
        let base = stack.count - n * (k + 1)
        let deltas = base + n
        for i in 0..<n {
            var v = stack[base + i]
            for j in 0..<k {
                v += stack[deltas + i * k + j] * scalars[j]
            }
            stack[base + i] = v
        }
        stack.removeLast(stack.count - (base + n))
    }

    // Runs an operator of the path, with the operands on the stack
    mutating func draw(_ op: Int) throws {
        let s = stack
        func line(_ dx: Double, _ dy: Double) throws {
            (x, y) = (x + dx, y + dy)
            try point(UInt8(ascii: "L"), x, y)
        }
        func curve(_ dx1: Double, _ dy1: Double, _ dx2: Double, _ dy2: Double, _ dx3: Double,
                   _ dy3: Double) throws {
            let (x1, y1) = (x + dx1, y + dy1)
            let (x2, y2) = (x1 + dx2, y1 + dy2)
            (x, y) = (x2 + dx3, y2 + dy3)
            try point(UInt8(ascii: "C"), x1, y1)
            try point(0, x2, y2)
            try point(0, x, y)
        }
        func need(_ ok: Bool) throws {
            if !ok {
                throw badVarFont("a path operator of the wrong number of operands")
            }
        }
        switch op {
        case 21: // rmoveto
            try need(s.count == 2)
            try move(s[0], s[1])
        case 22: // hmoveto
            try need(s.count == 1)
            try move(s[0], 0)
        case 4: // vmoveto
            try need(s.count == 1)
            try move(0, s[0])
        case 5: // rlineto
            try need(s.count >= 2 && s.count % 2 == 0)
            for i in stride(from: 0, to: s.count, by: 2) {
                try line(s[i], s[i + 1])
            }
        case 6, 7: // hlineto, vlineto
            try need(s.count >= 1)
            var horizontal = op == 6
            for d in s {
                if horizontal {
                    try line(d, 0)
                } else {
                    try line(0, d)
                }
                horizontal = !horizontal
            }
        case 8: // rrcurveto
            try need(s.count >= 6 && s.count % 6 == 0)
            for i in stride(from: 0, to: s.count, by: 6) {
                try curve(s[i], s[i + 1], s[i + 2], s[i + 3], s[i + 4], s[i + 5])
            }
        case 24: // rcurveline
            try need(s.count >= 8 && (s.count - 2) % 6 == 0)
            var i = 0
            while i + 6 < s.count {
                try curve(s[i], s[i + 1], s[i + 2], s[i + 3], s[i + 4], s[i + 5])
                i += 6
            }
            try line(s[i], s[i + 1])
        case 25: // rlinecurve
            try need(s.count >= 8 && (s.count - 6) % 2 == 0)
            var i = 0
            while i + 6 < s.count {
                try line(s[i], s[i + 1])
                i += 2
            }
            try curve(s[i], s[i + 1], s[i + 2], s[i + 3], s[i + 4], s[i + 5])
        case 26, 27: // vvcurveto, hhcurveto
            try need(s.count >= 4 && s.count % 4 <= 1)
            var i = 0
            var first = 0.0
            if s.count % 4 == 1 {
                (first, i) = (s[0], 1)
            }
            while i < s.count {
                if op == 26 {
                    try curve(first, s[i], s[i + 1], s[i + 2], 0, s[i + 3])
                } else {
                    try curve(s[i], first, s[i + 1], s[i + 2], s[i + 3], 0)
                }
                first = 0
                i += 4
            }
        case 30, 31: // vhcurveto, hvcurveto
            try need(s.count >= 4 && s.count % 4 <= 1)
            var horizontal = op == 31
            var i = 0
            while i + 4 <= s.count {
                let last = i + 5 == s.count ? s[i + 4] : 0.0
                if horizontal {
                    try curve(s[i], 0, s[i + 1], s[i + 2], last, s[i + 3])
                } else {
                    try curve(0, s[i], s[i + 1], s[i + 2], s[i + 3], last)
                }
                horizontal = !horizontal
                i += 4
            }
        case 12 << 8 | 35: // flex
            try need(s.count == 13)
            try curve(s[0], s[1], s[2], s[3], s[4], s[5])
            try curve(s[6], s[7], s[8], s[9], s[10], s[11])
        case 12 << 8 | 34: // hflex
            try need(s.count == 7)
            let y0 = y
            try curve(s[0], 0, s[1], s[2], s[3], 0)
            try curve(s[4], 0, s[5], y0 - y, s[6], 0)
        case 12 << 8 | 36: // hflex1
            try need(s.count == 9)
            let y0 = y
            try curve(s[0], s[1], s[2], s[3], s[4], 0)
            try curve(s[5], 0, s[6], s[7], s[8], y0 - (y + s[7]))
        case 12 << 8 | 37: // flex1
            try need(s.count == 11)
            let dx = s[0] + s[2] + s[4] + s[6] + s[8]
            let dy = s[1] + s[3] + s[5] + s[7] + s[9]
            try curve(s[0], s[1], s[2], s[3], s[4], s[5])
            if abs(dx) > abs(dy) {
                try curve(s[6], s[7], s[8], s[9], s[10], -dy)
            } else {
                try curve(s[6], s[7], s[8], s[9], -dx, s[10])
            }
        default:
            throw badVarFont("a charstring of an operator CFF2 has not")
        }
    }

    // Starts a contour at the point moved to
    mutating func move(_ dx: Double, _ dy: Double) throws {
        (x, y) = (x + dx, y + dy)
        try point(UInt8(ascii: "M"), x, y)
    }

    // Adds a point of the outline, rounded, under its operator, or 0 for the
    // second and third points of a curve
    mutating func point(_ op: UInt8, _ x: Double, _ y: Double) throws {
        if (op == UInt8(ascii: "L") || op == UInt8(ascii: "C")) && glyph.ops.isEmpty {
            // A path that does not start with a moveto starts at 0, 0
            glyph.ops.append(UInt8(ascii: "M"))
            glyph.points.append(0)
            glyph.points.append(0)
        }
        if op != 0 {
            glyph.ops.append(op)
        }
        if glyph.points.count >= 2 * cff2MaxOps {
            throw badVarFont("a glyph of too many points")
        }
        glyph.points.append(otRound(x))
        glyph.points.append(otRound(y))
        try spend()
    }

    // Spends a unit of the work left in the font
    mutating func spend() throws {
        work -= 1
        if work < 0 {
            throw badVarFont("a CFF2 table of more work than its size can hold")
        }
    }
}

// The bounds of the outline: those of its points and of the farthest reach of
// its curves, not of their control points
func cff2Bounds(_ g: CFF2Glyph) -> [Double] {
    var (left, bottom) = (Double.infinity, Double.infinity)
    var (right, top) = (-Double.infinity, -Double.infinity)
    func add(_ x0: Double, _ x1: Double, _ y0: Double, _ y1: Double) {
        (left, bottom) = (SVGState.goMin(left, x0), SVGState.goMin(bottom, y0))
        (right, top) = (SVGState.goMax(right, x1), SVGState.goMax(top, y1))
    }
    let p = g.points
    var at = 0
    for op in g.ops {
        if op == UInt8(ascii: "C") {
            let (px, py) = (Double(p[at - 2]), Double(p[at - 1]))
            let (x0, x1) = SVGGradient.cubicReach(px, Double(p[at]), Double(p[at + 2]), Double(p[at + 4]))
            let (y0, y1) = SVGGradient.cubicReach(py, Double(p[at + 1]), Double(p[at + 3]), Double(p[at + 5]))
            add(x0, x1, y0, y1)
            at += 6
        } else {
            let (x, y) = (Double(p[at]), Double(p[at + 1]))
            add(x, x, y, y)
            at += 2
        }
    }
    return [left, bottom, right, top]
}

// Appends an integer operand of a charstring or a DICT, in the fewest bytes,
// -32768 to 32767
func cffAppendInt(_ b: inout [UInt8], _ value: Int64) {
    var v = value
    if v >= -107 && v <= 107 {
        b.append(UInt8(v + 139))
        return
    }
    if v >= 108 && v <= 1131 {
        v -= 108
        b.append(UInt8(v >> 8 + 247))
        b.append(UInt8(truncatingIfNeeded: v))
        return
    }
    if v >= -1131 && v <= -108 {
        v = -v - 108
        b.append(UInt8(v >> 8 + 251))
        b.append(UInt8(truncatingIfNeeded: v))
        return
    }
    v = Swift.max(-32768, Swift.min(v, 32767))
    b.append(28)
    b.append(UInt8(truncatingIfNeeded: v >> 8))
    b.append(UInt8(truncatingIfNeeded: v))
}

// The size of the offsets of an INDEX of objects of the size in all, as
// CFFSubset.appendIndex writes it
func cffOffSize(_ size: Int) -> Int {
    var offSize = 1
    while offSize < 4 && size + 1 >= 1 << (8 * offSize) {
        offSize += 1
    }
    return offSize
}

// The size of the INDEX of the count of objects of the size in all, as
// CFFSubset.appendIndex writes it
func cffIndexSize(_ count: Int, _ size: Int) -> Int {
    if count == 0 {
        return 2
    }
    return 3 + (count + 1) * cffOffSize(size) + size
}

// Appends the INDEX of the objects written one after another in the buffer,
// each ending where ends has it, as CFFSubset.appendIndex writes it
func cffAppendIndex(_ out: inout [UInt8], _ buffer: [UInt8], _ ends: [Int]) {
    out.append(UInt8(truncatingIfNeeded: ends.count >> 8))
    out.append(UInt8(truncatingIfNeeded: ends.count))
    if ends.isEmpty {
        return
    }
    let offSize = cffOffSize(buffer.count)
    out.append(UInt8(offSize))
    func appendOffset(_ offset: Int) {
        for j in stride(from: offSize - 1, through: 0, by: -1) {
            out.append(UInt8(truncatingIfNeeded: offset >> (8 * j)))
        }
    }
    appendOffset(1)
    for end in ends {
        appendOffset(1 + end)
    }
    out.append(contentsOf: buffer)
}

// The CFF table of the instance, a CIDFont of the name, of the charstrings,
// written one after another in a buffer, each ending where ends has it, and
// of the bounds of all its glyphs
func cff2WriteCFF(_ name: String, _ charStrings: [UInt8], _ ends: [Int], _ bbox: [Int64],
                  _ fontMatrix: [Double]?) -> [UInt8] {
    let numGlyphs = ends.count
    // The strings of the ROS, Adobe and Identity, are the first two SIDs past
    // the standard strings
    let strings: [[UInt8]] = [Array("Adobe".utf8), Array("Identity".utf8)]
    let privateDict: [UInt8] = [139, 20, 139, 21] // defaultWidthX 0, nominalWidthX 0
    func fdDict(_ privateOffset: Int) -> [UInt8] {
        var d = CFFSubset.identityMatrix
        cffAppendInt(&d, Int64(privateDict.count))
        CFFSubset.appendOffset(&d, privateOffset)
        d.append(18)
        return d
    }
    func topDict(_ charset: Int, _ fdSelect: Int, _ charStringsAt: Int, _ fdArray: Int) -> [UInt8] {
        var d: [UInt8] = []
        cffAppendInt(&d, 391)
        cffAppendInt(&d, 392)
        cffAppendInt(&d, 0)
        d.append(contentsOf: [12, 30]) // ROS
        // FontBBox between the ROS and the FontMatrix, as fonts have it: a
        // reader, veraPDF 1.30, took the operands of the ROS for those of a
        // FontMatrix right after it
        for v in bbox {
            cffAppendInt(&d, v)
        }
        d.append(5) // FontBBox
        if let matrix = fontMatrix {
            for v in matrix {
                cffAppendReal(&d, v)
            }
            d.append(contentsOf: [12, 7])
        } else {
            d.append(contentsOf: CFFSubset.thousandthMatrix)
        }
        // CIDCount, in the five-byte form past 32767: a font may have 65,535
        // glyphs, as Noto Sans CJK has
        if numGlyphs > 32767 {
            CFFSubset.appendOffset(&d, numGlyphs)
        } else {
            cffAppendInt(&d, Int64(numGlyphs))
        }
        d.append(contentsOf: [12, 34])
        CFFSubset.appendOffset(&d, charset)
        d.append(15)
        CFFSubset.appendOffset(&d, fdSelect)
        d.append(contentsOf: [12, 37])
        CFFSubset.appendOffset(&d, charStringsAt)
        d.append(17)
        CFFSubset.appendOffset(&d, fdArray)
        d.append(contentsOf: [12, 36])
        return d
    }
    // The charset: the CIDs 1 to numGlyphs-1, of the glyphs 1 and on
    var charset: [UInt8] = [2]
    if numGlyphs > 1 {
        charset += [0, 1, UInt8(truncatingIfNeeded: (numGlyphs - 2) >> 8), UInt8(truncatingIfNeeded: numGlyphs - 2)]
    }
    let fdSelect: [UInt8] = [3, 0, 1, 0, 0, 0, UInt8(truncatingIfNeeded: numGlyphs >> 8),
                             UInt8(truncatingIfNeeded: numGlyphs)]
    let header: [UInt8] = [1, 0, 4, 4]
    let names = CFFSubset.index([Array(name.utf8)])
    let stringIndex = CFFSubset.index(strings)
    let globalSubrs = CFFSubset.index([])
    let topSize = CFFSubset.index([topDict(0, 0, 0, 0)]).count
    let charsetAt = header.count + names.count + topSize + stringIndex.count + globalSubrs.count
    let fdSelectAt = charsetAt + charset.count
    let charStringsAt = fdSelectAt + fdSelect.count
    let fdArrayAt = charStringsAt + cffIndexSize(numGlyphs, charStrings.count)
    let fdArraySize = CFFSubset.index([fdDict(0)]).count
    let privateAt = fdArrayAt + fdArraySize
    var cff: [UInt8] = []
    cff.reserveCapacity(privateAt + privateDict.count)
    cff += header
    cff += names
    CFFSubset.appendIndex(&cff, [topDict(charsetAt, fdSelectAt, charStringsAt, fdArrayAt)])
    cff += stringIndex
    cff += globalSubrs
    cff += charset
    cff += fdSelect
    cffAppendIndex(&cff, charStrings, ends)
    CFFSubset.appendIndex(&cff, [fdDict(privateAt)])
    cff += privateDict
    return cff
}

// Appends a real operand of a DICT, its nibbles after the byte 30, of the
// number written with up to 8 significant digits
func cffAppendReal(_ b: inout [UInt8], _ v: Double) {
    let text = Array(goFormatG8(v).utf8)
    var nibbles: [UInt8] = []
    var i = 0
    while i < text.count {
        let c = text[i]
        if c >= UInt8(ascii: "0") && c <= UInt8(ascii: "9") {
            nibbles.append(c - UInt8(ascii: "0"))
        } else if c == UInt8(ascii: ".") {
            nibbles.append(0xa)
        } else if c == UInt8(ascii: "-") {
            nibbles.append(0xe)
        } else if c == UInt8(ascii: "e") && i + 1 < text.count && text[i + 1] == UInt8(ascii: "-") {
            nibbles.append(0xc)
            i += 1
        } else if c == UInt8(ascii: "e") {
            nibbles.append(0xb)
            if i + 1 < text.count && text[i + 1] == UInt8(ascii: "+") {
                i += 1
            }
        }
        i += 1
    }
    nibbles.append(0xf)
    if nibbles.count % 2 == 1 {
        nibbles.append(0xf)
    }
    b.append(30)
    for k in stride(from: 0, to: nibbles.count, by: 2) {
        b.append(nibbles[k] << 4 | nibbles[k + 1])
    }
}

// The number as Go's strconv.FormatFloat(v, 'g', 8, 64) writes it: its
// digits rounded to 8 significant ones, the nearest, a tie to the even one,
// as C's printf rounds them, the zeros after the last left out; an exponent
// for one under 1e-4 or of 1e8 and over
func goFormatG8(_ v: Double) -> String {
    if v.isNaN {
        return "NaN"
    }
    if v.isInfinite {
        return v < 0 ? "-Inf" : "+Inf"
    }
    let negative = v.sign == .minus
    var digits: [UInt8] = []
    var dp = 0 // Where the decimal point is, after that many digits
    if v != 0 {
        let s = Array(String(format: "%.7e", abs(v)).utf8) // d.dddddddde±xx
        guard let e = s.firstIndex(of: UInt8(ascii: "e")) else {
            return "NaN"
        }
        for c in s[..<e] where c != UInt8(ascii: ".") {
            digits.append(c)
        }
        dp = (Int(String(decoding: s[(e + 1)...], as: UTF8.self)) ?? 0) + 1
        while let last = digits.last, last == UInt8(ascii: "0") {
            digits.removeLast()
        }
    }
    let nd = digits.count
    var out = negative ? "-" : ""
    var eprec = 8
    if eprec > nd && nd >= dp {
        eprec = nd
    }
    let exp = dp - 1
    if exp < -4 || exp >= eprec {
        let prec = Swift.min(8, nd) - 1
        out.unicodeScalars.append(Unicode.Scalar(nd == 0 ? UInt8(ascii: "0") : digits[0]))
        if prec > 0 {
            out += "."
            var i = 1
            let m = Swift.min(nd, prec + 1)
            while i < m {
                out.unicodeScalars.append(Unicode.Scalar(digits[i]))
                i += 1
            }
            while i <= prec {
                out += "0"
                i += 1
            }
        }
        var e = nd == 0 ? 0 : exp
        out += e < 0 ? "e-" : "e+"
        e = abs(e)
        out += e < 10 ? "0\(e)" : "\(e)"
        return out
    }
    let prec = 8 > dp ? nd : 8
    let decimals = Swift.max(prec - dp, 0)
    if dp > 0 {
        let m = Swift.min(nd, dp)
        out += String(decoding: digits[..<m], as: UTF8.self)
        if m < dp {
            out += String(repeating: "0", count: dp - m)
        }
    } else {
        out += "0"
    }
    if decimals > 0 {
        out += "."
        for i in 1...decimals {
            let j = dp + i - 1
            out.unicodeScalars.append(Unicode.Scalar(j >= 0 && j < nd ? digits[j] : UInt8(ascii: "0")))
        }
    }
    return out
}

// The delta-set index map's outer and inner index of the item of the glyph,
// at the offset; the last one for a glyph past them
func cff2DeltaSetIndex(_ t: VFData, _ at: Int64, _ gid: Int64) throws -> (Int64, Int64) {
    let format = try t.u8(at)
    let entryFormat = try t.u8(at + 1)
    var count: Int64
    var data: Int64
    switch format {
    case 0:
        (count, data) = (try t.u16(at + 2), at + 4)
    case 1:
        (count, data) = (try t.u32(at + 2), at + 6)
    default:
        throw badVarFont("a delta-set index map of an unknown format")
    }
    if count == 0 {
        return (0, gid)
    }
    let size = (entryFormat >> 4) & 3 + 1
    let innerBits = entryFormat & 15 + 1
    var entry: Int64 = 0
    let record = data + size * Swift.min(gid, count - 1)
    for k in 0..<size {
        entry = entry << 8 | (try t.u8(record + k))
    }
    return (entry >> innerBits, entry & (1 << innerBits - 1))
}

extension VFShape {
    // The advance widths of the hmtx table of a font of CFF2 outlines, whose
    // side bearings are those of the outlines of each instance, and its CFF2
    // table
    mutating func readCFF2Metrics(_ font: [UInt8]) throws -> VFPoints {
        let maxp = try needed(font, "maxp")
        let hhea = try needed(font, "hhea")
        let hmtx = try needed(font, "hmtx")
        let numGlyphs = try maxp.u16(4)
        let numMetrics = try hhea.u16(34)
        if numMetrics == 0 || numMetrics > numGlyphs {
            throw badVarFont("no horizontal metrics")
        }
        var points = VFPoints()
        points.advance = [Int64](repeating: 0, count: Int(numGlyphs))
        points.lsb = [Int64](repeating: 0, count: Int(numGlyphs))
        for gid in 0..<numGlyphs {
            points.advance[Int(gid)] = try hmtx.u16(4 * Swift.min(gid, numMetrics - 1))
        }
        cff2 = try CFF2Font.read(try needed(font, "CFF2"), Int(numGlyphs))
        return points
    }
}

extension VFInstancer {
    // Adds to each advance width its delta at the coordinates, of the HVAR
    // table, by its delta-set index map or by the glyph's own index
    mutating func applyHVAR() throws {
        guard let hvar = table("HVAR") else {
            return
        }
        if try hvar.u16(0) != 1 {
            throw badVarFont("an HVAR table of an unknown version")
        }
        var store = try VFItemVarStore(hvar, try hvar.u32(4), coords)
        let mapAt = try hvar.u32(8)
        for gid in p.advance.indices {
            var (outer, inner) = (Int64(0), Int64(gid))
            if mapAt != 0 {
                (outer, inner) = try cff2DeltaSetIndex(hvar, mapAt, Int64(gid))
            }
            p.advance[gid] = Swift.max(otRound(Double(p.advance[gid]) + (try store.delta(outer, inner))), 0)
        }
    }

    // The font of the instance of a font of CFF2 outlines: its CFF table, and
    // its metrics of its outlines and of the HVAR table
    mutating func cff2Instance(_ cff2: CFF2Font) throws -> [UInt8] {
        try applyHVAR()
        var runner = CFF2Runner(cff2, work: cff2WorkPerByte * cff2.t.len + cff2WorkPerByte << 16)
        if cff2.vstore >= 0 {
            runner.store = try VFItemVarStore(cff2.t, cff2.vstore + 2, coords)
        }
        let numGlyphs = cff2.charStrings.count
        shape.glyphs = [VFGlyph](repeating: VFGlyph(), count: numGlyphs)
        bounds = [[Int64]](repeating: [0, 0, 0, 0], count: numGlyphs)
        // The charstrings written one after another in one buffer, each
        // ending where ends has it
        var charStrings: [UInt8] = []
        charStrings.reserveCapacity(cff2.t.count)
        var ends = [Int](repeating: 0, count: numGlyphs)
        var bbox: [Int64]? = nil
        for gid in 0..<numGlyphs {
            let glyph = try runner.outline(gid)
            p.lsb[gid] = 0
            if !glyph.empty {
                let b = glyph.bounds
                let g = [vfInt64(b[0].rounded(.down)), vfInt64(b[1].rounded(.down)),
                         vfInt64(b[2].rounded(.up)), vfInt64(b[3].rounded(.up))]
                shape.glyphs[gid].contours = 1
                bounds[gid] = g
                p.lsb[gid] = g[0]
                if let c = bbox {
                    bbox = [Swift.min(c[0], g[0]), Swift.min(c[1], g[1]), Swift.max(c[2], g[2]),
                            Swift.max(c[3], g[3])]
                } else {
                    bbox = g
                }
            }
            glyph.appendCharString(&charStrings, p.advance[gid])
            ends[gid] = charStrings.count
        }
        var tables: [UInt32: ArraySlice<UInt8>] = [:]
        for (tag, (start, end)) in shape.tables where !vfDropFromInstance.contains(tag) &&
            tag != vfTag("CFF2") && tag != vfTag("BASE") {
            tables[tag] = font[start..<end]
        }
        var psName = "Instance"
        if let name = table("name") {
            psName = try postScriptName(name)
            tables[vfTag("name")] = try writeName(name)[...]
        }
        tables[vfTag("CFF ")] = cff2WriteCFF(psName, charStrings, ends, bbox ?? [0, 0, 0, 0],
                                              cff2.fontMatrix)[...]
        tables[vfTag("hmtx")] = writeHmtx()[...]
        var head = try writeHead()
        vfSet16(&head, 50, 0) // indexToLocFormat, of no loca table
        tables[vfTag("head")] = head[...]
        tables[vfTag("hhea")] = try writeHhea()[...]
        try patchMetrics(&tables)
        if let gpos = table("GPOS") {
            tables[vfTag("GPOS")] = try patchGpos(gpos)[...]
        }
        if let cmap = rvrnCmap() {
            tables[vfTag("cmap")] = cmap[...]
        }
        return writeSfnt(tables)
    }
}
