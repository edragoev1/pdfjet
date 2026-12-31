/*
 * WebPLossy.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// The decoder of a lossy WebP image, a key frame of VP8.
final class WebPLossy {
    /// The predictions of a macroblock and of its blocks of 4 by 4 pixels, in the
    /// order of their numbers in the tables. The first four are of both.
    private enum Mode: Int {
        case dc                 // The average of the pixels above and to the left
        case trueMotion         // The pixel above and that to the left, less the one between
        case vertical           // The pixels above
        case horizontal         // The pixels to the left
        case leftDown
        case rightDown
        case verticalRight
        case verticalLeft
        case horizontalDown
        case horizontalUp
        case blocks4            // A macroblock whose 16 blocks have each their own
    }

    /// Reads the bits of a lossy image, each coded with the probability that it is
    /// 0, of 256.
    private final class Bools {
        private let data: [UInt8]
        private let end: Int
        private let invalid: Bool
        private var next: Int           // The next byte
        private var value: UInt64 = 0   // The bits read, less the start of the interval
        private var count = -8          // How many of them are past the first 8
        private var width: UInt32 = 255 // The width of the interval, 128 to 255
        private var past = 0            // The bytes of zeros read past the end

        init(_ data: [UInt8], _ at: Int, _ end: Int) {
            self.data = data
            self.next = at
            self.end = end
            // The number the data is starts below the interval's width, which is 255
            self.invalid = at < end && data[at] == 255
        }

        // Reads a bit that is 0 with the probability, of 256.
        @inline(__always)
        func bit(_ probability: UInt8) -> Bool {
            if count < 0 {
                fill()
            }
            let split = 1 + (((width - 1)*UInt32(probability)) >> 8)
            let at = UInt64(split) &<< UInt64(count)
            let bit = value >= at
            if bit {
                value -= at
                width -= split
            } else {
                width = split
            }
            let shift = width.leadingZeroBitCount - 24
            width = width &<< UInt32(shift)
            count -= shift
            return bit
        }

        private func fill() {
            while count < 0 {
                value <<= 8
                if next < end {
                    value |= UInt64(data[next])
                    next += 1
                } else {
                    past += 1
                }
                count += 8
            }
        }

        func flag() -> Bool {
            return bit(128)
        }

        // Reads a number of n bits, the first the largest.
        func number(_ n: Int) -> Int {
            var number = 0
            for _ in 0..<n {
                number = (number << 1) | (flag() ? 1 : 0)
            }
            return number
        }

        // Reads a bit and, when it is 1, a number of n bits and its sign, or
        // returns 0.
        func optional(_ n: Int) -> Int {
            if !flag() {
                return 0
            }
            let number = self.number(n)
            return flag() ? -number : number
        }

        // Throws when the reader went past the end of its data. A writer may leave
        // out the last bytes when they are 0. Throws too when no writer makes the data.
        func check() throws {
            if invalid {
                throw PDFjetError(message: "Invalid data of the lossy WebP image.")
            }
            if past > 8 {
                throw WebPImage.end
            }
        }
    }

    /// The factors of the first coefficient of a block and of the others, for the
    /// blocks of the luma, of its averages, and of the chroma.
    private struct Factors {
        var luma = (0, 0)
        var averages = (0, 0)
        var chroma = (0, 0)
    }

    /// A plane of the image, with a column to the left and a row above of the
    /// pixels outside it, and four pixels to the right in the rows of the luma.
    private final class Plane {
        let pixels: UnsafeMutableBufferPointer<UInt8>
        let stride: Int

        // Makes the pixels above the image 127, and those to its left 129.
        init(_ stride: Int, _ rows: Int) {
            self.stride = stride
            pixels = UnsafeMutableBufferPointer<UInt8>.allocate(capacity: stride*(rows + 1))
            pixels.initialize(repeating: 0)
            for i in 0..<stride {
                pixels[i] = 127
            }
            for row in 1..<(rows + 1) {
                pixels[row*stride] = 129
            }
        }

        deinit {
            pixels.deallocate()
        }

        // Returns where the pixel is.
        func at(_ x: Int, _ y: Int) -> Int {
            return (y + 1)*stride + x + 1
        }
    }

    private let columns: Int            // Of macroblocks, 16 by 16 pixels
    private let rows: Int

    private let header: Bools           // The header and the predictions
    private var parts = [Bools]()       // The coefficients, of a row of macroblocks each in turn

    private var segmented = false       // If a macroblock has one of four levels
    private var readsSegments = false
    private var segmentAbsolute = false
    private var segmentQuantity = [0, 0, 0, 0]
    private var segmentLevel = [0, 0, 0, 0]
    private var segmentChances: [UInt8] = [255, 255, 255]

    private var simpleFilter = false
    private var filterLevel = 0
    private var sharpness = 0
    private var filterDeltas = false
    private var intraDelta = 0          // The change of the level of a macroblock, all of a key frame
    private var blocks4Delta = 0        // and of one whose blocks have each a prediction

    private var factors = [Factors](repeating: Factors(), count: 4)     // By the segment
    private var skipChance: UInt8?
    private var chances = WebPTables.chances    // By the kind of the block, the band, the context and the node

    private let yPlane: Plane
    private let uPlane: Plane
    private let vPlane: Plane
    private var aboveModes: [Mode]      // The predictions of the blocks above, four a macroblock
    private var leftModes = [Mode](repeating: .dc, count: 4)
    private var aboveFull: [Int]        // If the blocks above had coefficients: 4 Y, 2 U, 2 V and 1 of the averages
    private var leftFull = [Int](repeating: 0, count: 9)
    private var filterLevels = [Int]()  // Of the macroblocks
    private var filterInner = [Bool]()  // If the edges of the blocks in it are smoothed too
    // Of the 16 blocks of Y, the 4 of U, the 4 of V and the averages
    private var coefficients = [Int16](repeating: 0, count: 400)
    private var modes = [Mode](repeating: .dc, count: 16)       // Of the blocks of the macroblock
    private var hasBlock = [Bool](repeating: false, count: 25)  // The blocks with coefficients other than 0
    private var edge = [Int](repeating: 0, count: 13)

    // Returns the size in the header of a lossy image, 10 bytes.
    static func sizeOf(_ buf: [UInt8], _ at: Int, _ end: Int) throws -> (Int, Int) {
        if end - at < 10 {
            throw WebPImage.end
        }
        // The first bit is 0 for a key frame, one drawn without another before it;
        // the version and the bit of a frame that is shown follow
        if buf[at] & 1 != 0 || (buf[at] >> 1) & 7 > 3 || buf[at] & 0x10 == 0 ||
                buf[at + 3] != 0x9D || buf[at + 4] != 0x01 || buf[at + 5] != 0x2A {
            throw PDFjetError(message: "Invalid header of the lossy WebP image.")
        }
        let width = (Int(buf[at + 6]) | (Int(buf[at + 7]) << 8)) & 0x3FFF
        let height = (Int(buf[at + 8]) | (Int(buf[at + 9]) << 8)) & 0x3FFF
        if width == 0 || height == 0 {
            throw PDFjetError(message: "Invalid size of the lossy WebP image.")
        }
        return (width, height)
    }

    // Decodes the image into its planes.
    init(_ buf: [UInt8], _ at: Int, _ end: Int, _ width: Int, _ height: Int) throws {
        let size = WebPImage.uint24(buf, at) >> 5
        let headerAt = at + 10
        if size > end - headerAt {
            throw WebPImage.end
        }
        columns = (width + 15) >> 4
        rows = (height + 15) >> 4
        header = Bools(buf, headerAt, headerAt + size)
        yPlane = Plane(16*columns + 5, 16*rows)
        uPlane = Plane(8*columns + 1, 8*rows)
        vPlane = Plane(8*columns + 1, 8*rows)
        aboveModes = [Mode](repeating: .dc, count: 4*columns)
        aboveFull = [Int](repeating: 0, count: 9*columns)
        try readHeader(buf, headerAt + size, end)
        for row in 0..<rows {
            for i in 0..<4 {
                leftModes[i] = .dc
            }
            for i in 0..<9 {
                leftFull[i] = 0
            }
            let part = parts[row % parts.count]
            for column in 0..<columns {
                readMacroblock(row, column, part)
            }
            try header.check()
            try part.check()
        }
        if filterLevel > 0 {
            smooth()
        }
    }

    // Reads the header of the frame, whose parts of coefficients are at the offset.
    private func readHeader(_ buf: [UInt8], _ at: Int, _ end: Int) throws {
        let r = header
        try r.check()
        _ = r.number(2)     // The color space, of which there is one, and if values can be past 255
        segmented = r.flag()
        if segmented {
            readsSegments = r.flag()
            if r.flag() {
                segmentAbsolute = r.flag()
                for i in 0..<4 {
                    segmentQuantity[i] = r.optional(7)
                }
                for i in 0..<4 {
                    segmentLevel[i] = r.optional(6)
                }
            }
            if readsSegments {
                for i in 0..<3 where r.flag() {
                    segmentChances[i] = UInt8(r.number(8))
                }
            }
        }
        simpleFilter = r.flag()
        filterLevel = r.number(6)
        sharpness = r.number(3)
        filterDeltas = r.flag()
        if filterDeltas && r.flag() {
            // Four of the frame a macroblock is predicted from, the first this one,
            // and four of its prediction, the first that of 16 blocks
            for i in 0..<8 {
                let delta = r.optional(6)
                if i == 0 {
                    intraDelta = delta
                } else if i == 4 {
                    blocks4Delta = delta
                }
            }
        }
        try readParts(buf, at, end, 1 << r.number(2))
        readFactors()
        _ = r.number(1)     // If the probabilities are kept for the next frame
        for i in 0..<chances.count where r.bit(WebPTables.chanceUpdates[i]) {
            chances[i] = UInt8(r.number(8))
        }
        if r.flag() {
            skipChance = UInt8(r.number(8))
        }
        try r.check()
    }

    // Finds the parts of the coefficients, whose lengths, but for the last, come
    // before them.
    private func readParts(_ buf: [UInt8], _ lengths: Int, _ end: Int, _ number: Int) throws {
        if 3*(number - 1) > end - lengths {
            throw WebPImage.end
        }
        var at = lengths + 3*(number - 1)
        for i in 0..<number {
            var partEnd = end
            if i < number - 1 {
                let length = WebPImage.uint24(buf, lengths + 3*i)
                if length > end - at {
                    throw WebPImage.end
                }
                partEnd = at + length
            }
            parts.append(Bools(buf, at, partEnd))
            at = partEnd
        }
    }

    // Reads the factors of the coefficients, one set or one for each of the four
    // segments.
    private func readFactors() {
        let common = header.number(7)
        var deltas = [0, 0, 0, 0, 0]
        for i in 0..<5 {
            deltas[i] = header.optional(4)
        }
        for i in 0..<4 {
            var index = common
            if segmented {
                index = segmentQuantity[i] + (segmentAbsolute ? 0 : common)
            }
            func first(_ delta: Int) -> Int {
                return Int(WebPTables.firstFactors[min(127, max(0, index + delta))])
            }
            func other(_ delta: Int) -> Int {
                return Int(WebPTables.otherFactors[min(127, max(0, index + delta))])
            }
            factors[i].luma = (first(deltas[0]), other(0))
            factors[i].averages = (2*first(deltas[1]), max(8, other(deltas[2])*155/100))
            factors[i].chroma = (min(132, first(deltas[3])), other(deltas[4]))
        }
    }

    // Reads a macroblock, its predictions and its coefficients, and draws it.
    private func readMacroblock(_ row: Int, _ column: Int, _ part: Bools) {
        let r = header
        var segment = 0
        if readsSegments {
            if r.bit(segmentChances[0]) {
                segment = r.bit(segmentChances[2]) ? 3 : 2
            } else {
                segment = r.bit(segmentChances[1]) ? 1 : 0
            }
        }
        let skipped = skipChance.map { r.bit($0) } ?? false
        let mode = readLumaMode(4*column)
        var chromaMode = Mode.dc
        if r.bit(142) {
            if !r.bit(114) {
                chromaMode = .vertical
            } else {
                chromaMode = r.bit(183) ? .trueMotion : .horizontal
            }
        }

        let above = 9*column
        var coded = false
        for i in 0..<25 {
            hasBlock[i] = false
        }
        if skipped {
            // The averages of a macroblock without them are those of the last one
            // that has them
            for i in 0..<((mode == .blocks4) ? 8 : 9) {
                aboveFull[above + i] = 0
                leftFull[i] = 0
            }
        } else {
            for i in 0..<400 {
                coefficients[i] = 0
            }
            coded = readCoefficients(part, mode, above, factors[segment])
        }
        filterLevels.append(levelOf(segment, mode))
        filterInner.append(coded || mode == .blocks4)

        let y = yPlane.at(16*column, 16*row)
        if mode == .blocks4 {
            drawBlocks(y, row, column)
        } else {
            WebPLossy.predict(yPlane, y, 16, mode, row > 0, column > 0)
            for i in 0..<16 where hasBlock[i] {
                addBlock(yPlane, y + 4*(i >> 2)*yPlane.stride + 4*(i & 3), 16*i)
            }
        }
        let at = uPlane.at(8*column, 8*row)
        for i in 0..<2 {
            let plane = (i == 0) ? uPlane : vPlane
            WebPLossy.predict(plane, at, 8, chromaMode, row > 0, column > 0)
            for j in 0..<4 {
                let block = 16 + 4*i + j
                if hasBlock[block] {
                    addBlock(plane, at + 4*(j >> 1)*plane.stride + 4*(j & 1), 16*block)
                }
            }
        }
    }

    // Reads the prediction of the luma of a macroblock, and those of its blocks,
    // each by those above and to the left of it.
    private func readLumaMode(_ above: Int) -> Mode {
        let r = header
        if !r.bit(145) {
            for i in 0..<16 {
                let x = above + (i & 3)
                let y = i >> 2
                let mode = readBlockMode(r, 9*(10*aboveModes[x].rawValue + leftModes[y].rawValue))
                modes[i] = mode
                aboveModes[x] = mode
                leftModes[y] = mode
            }
            return .blocks4
        }
        let all: Mode
        if !r.bit(156) {
            all = r.bit(163) ? .vertical : .dc
        } else {
            all = r.bit(128) ? .trueMotion : .horizontal
        }
        for i in 0..<4 {
            aboveModes[above + i] = all
            leftModes[i] = all
        }
        return all
    }

    // Reads the prediction of a block of 4 by 4 pixels, with the probabilities at
    // the offset.
    private func readBlockMode(_ r: Bools, _ at: Int) -> Mode {
        func bit(_ i: Int) -> Bool {
            return r.bit(WebPTables.modeChances[at + i])
        }
        if !bit(0) {
            return .dc
        }
        if !bit(1) {
            return .trueMotion
        }
        if !bit(2) {
            return .vertical
        }
        if !bit(3) {
            if !bit(4) {
                return .horizontal
            }
            return bit(5) ? .verticalRight : .rightDown
        }
        if !bit(6) {
            return .leftDown
        }
        if !bit(7) {
            return .verticalLeft
        }
        return bit(8) ? .horizontalUp : .horizontalDown
    }

    // Reads the coefficients of the blocks of a macroblock, and returns whether it
    // has any.
    private func readCoefficients(_ r: Bools, _ mode: Mode, _ above: Int, _ factors: Factors) -> Bool {
        var coded = false
        var kind = 3        // Of the blocks of the luma: whole, or without their averages
        var first = 0
        if mode != .blocks4 {
            kind = 0
            first = 1
            if readBlock(r, 1, above + 8, 8, 0, factors.averages, 384) {
                coded = true
                undoAverages()
                for i in 0..<16 {
                    hasBlock[i] = coefficients[16*i] != 0
                }
            }
        }
        for i in 0..<16 where readBlock(r, kind, above + (i & 3), i >> 2, first, factors.luma, 16*i) {
            coded = true
            hasBlock[i] = true
        }
        for i in 16..<24 {
            // Two across and two down of U, and then of V
            let plane = 4 + 2*((i - 16) >> 2)
            if readBlock(r, 2, above + plane + (i & 1), plane + ((i >> 1) & 1), 0, factors.chroma, 16*i) {
                coded = true
                hasBlock[i] = true
            }
        }
        return coded
    }

    // Reads the coefficients of a block, times their factors, from the first given,
    // and returns false for a block that ends before the first. The context is how
    // many of the blocks above and to the left had any.
    private func readBlock(
            _ r: Bools, _ kind: Int, _ above: Int, _ left: Int, _ first: Int,
            _ factors: (Int, Int), _ block: Int) -> Bool {
        let context = aboveFull[above] + leftFull[left]
        let full = coefficients.withUnsafeMutableBufferPointer { out in
            chances.withUnsafeBufferPointer { chances in
                WebPLossy.readBlock(r, chances, 264*kind, context, first, factors, out, block)
            }
        }
        aboveFull[above] = full ? 1 : 0
        leftFull[left] = aboveFull[above]
        return full
    }

    private static func readBlock(
            _ r: Bools, _ chances: UnsafeBufferPointer<UInt8>, _ kindAt: Int, _ context: Int, _ first: Int,
            _ factors: (Int, Int), _ out: UnsafeMutableBufferPointer<Int16>, _ block: Int) -> Bool {
        var at = kindAt + 33*Int(WebPTables.bands[first]) + 11*context
        if !r.bit(chances[at]) {
            return false
        }
        var i = first
        while true {
            // A coefficient of 0 is not the last, so the end is not asked after it
            if !r.bit(chances[at + 1]) {
                i += 1
                if i == 16 {
                    return true
                }
                at = kindAt + 33*Int(WebPTables.bands[i])
                continue
            }
            var value = 1
            if r.bit(chances[at + 2]) {
                value = readValue(r, chances, at)
            }
            let next = (value > 1) ? 22 : 11
            if r.flag() {
                value = -value
            }
            // In 16 bits, as the specification has it
            out[block + Int(WebPTables.zigzag[i])] = Int16(
                    truncatingIfNeeded: value*((i == 0) ? factors.0 : factors.1))
            i += 1
            if i == 16 {
                return true
            }
            at = kindAt + 33*Int(WebPTables.bands[i]) + next
            if !r.bit(chances[at]) {
                return true
            }
        }
    }

    // Reads a coefficient of 2 or more, without its sign.
    private static func readValue(_ r: Bools, _ chances: UnsafeBufferPointer<UInt8>, _ at: Int) -> Int {
        if !r.bit(chances[at + 3]) {
            if !r.bit(chances[at + 4]) {
                return 2
            }
            return r.bit(chances[at + 5]) ? 4 : 3
        }
        // The ranges of the values, each with the probabilities of its bits
        let kind: Int
        if !r.bit(chances[at + 6]) {
            kind = r.bit(chances[at + 7]) ? 1 : 0
        } else if !r.bit(chances[at + 8]) {
            kind = r.bit(chances[at + 9]) ? 3 : 2
        } else {
            kind = r.bit(chances[at + 10]) ? 5 : 4
        }
        var value = 0
        for chance in WebPTables.extraChances[kind] {
            value = (value << 1) | (r.bit(chance) ? 1 : 0)
        }
        return Int(WebPTables.extraBases[kind]) + value
    }

    // Returns the value in 16 bits, as the specification has it.
    @inline(__always)
    private static func short(_ value: Int) -> Int {
        return Int(Int16(truncatingIfNeeded: value))
    }

    // Undoes the Walsh-Hadamard transform of the averages of the 16 blocks of the
    // luma, and makes each the first coefficient of its block.
    private func undoAverages() {
        var t = [Int](repeating: 0, count: 16)
        for i in 0..<4 {
            let i0 = Int(coefficients[384 + i])
            let i1 = Int(coefficients[388 + i])
            let i2 = Int(coefficients[392 + i])
            let i3 = Int(coefficients[396 + i])
            t[i] = WebPLossy.short(i0 + i3 + i1 + i2)
            t[4 + i] = WebPLossy.short(i1 - i2 + i0 - i3)
            t[8 + i] = WebPLossy.short(i0 + i3 - i1 - i2)
            t[12 + i] = WebPLossy.short(i0 - i3 - i1 + i2)
        }
        for i in stride(from: 0, to: 16, by: 4) {
            let a = t[i] + t[i + 3] + 3
            let b = t[i + 1] + t[i + 2]
            let c = t[i + 1] - t[i + 2]
            let d = t[i] - t[i + 3] + 3
            coefficients[16*i] = Int16(truncatingIfNeeded: (a + b) >> 3)
            coefficients[16*i + 16] = Int16(truncatingIfNeeded: (c + d) >> 3)
            coefficients[16*i + 32] = Int16(truncatingIfNeeded: (a - b) >> 3)
            coefficients[16*i + 48] = Int16(truncatingIfNeeded: (d - c) >> 3)
        }
    }

    // Undoes the cosine transform of four values.
    @inline(__always)
    private static func undoCosine(_ i0: Int, _ i1: Int, _ i2: Int, _ i3: Int) -> (Int, Int, Int, Int) {
        let cosine = 20091      // sqrt(2)*cos(pi/8) - 1, of 65,536
        let sine = 35468        // sqrt(2)*sin(pi/8), of 65,536
        let a = i0 + i2
        let b = i0 - i2
        let c = ((i1*sine) >> 16) - i3 - ((i3*cosine) >> 16)
        let d = i1 + ((i1*cosine) >> 16) + ((i3*sine) >> 16)
        return (a + d, b + c, b - c, a - d)
    }

    // Undoes the cosine transform of the block of 4 by 4 pixels whose coefficients
    // are at the offset, and adds it to the prediction in the plane.
    private func addBlock(_ plane: Plane, _ at: Int, _ block: Int) {
        let pixels = plane.pixels
        coefficients.withUnsafeBufferPointer { c in
            withUnsafeTemporaryAllocation(of: Int.self, capacity: 16) { t in
                for i in 0..<4 {
                    let column = WebPLossy.undoCosine(
                            Int(c[block + i]), Int(c[block + 4 + i]), Int(c[block + 8 + i]), Int(c[block + 12 + i]))
                    t[i] = WebPLossy.short(column.0)
                    t[4 + i] = WebPLossy.short(column.1)
                    t[8 + i] = WebPLossy.short(column.2)
                    t[12 + i] = WebPLossy.short(column.3)
                }
                for y in 0..<4 {
                    let row = WebPLossy.undoCosine(t[4*y] + 4, t[4*y + 1], t[4*y + 2], t[4*y + 3])
                    let to = at + y*plane.stride
                    WebPLossy.move(pixels, to, row.0 >> 3)
                    WebPLossy.move(pixels, to + 1, row.1 >> 3)
                    WebPLossy.move(pixels, to + 2, row.2 >> 3)
                    WebPLossy.move(pixels, to + 3, row.3 >> 3)
                }
            }
        }
    }

    // Draws the prediction of a square of the plane, 16 pixels of the luma or 8 of
    // the chroma, from the row above it and the column to its left.
    private static func predict(
            _ plane: Plane, _ at: Int, _ size: Int, _ mode: Mode, _ hasAbove: Bool, _ hasLeft: Bool) {
        let pixels = plane.pixels
        let above = at - plane.stride
        if mode == .trueMotion {
            predictTrueMotion(plane, at, size)
            return
        }
        var average = 128
        if mode == .dc {
            // The average of the pixels that are in the image
            var sum = 0
            var number = 0
            if hasAbove {
                for x in 0..<size {
                    sum += Int(pixels[above + x])
                }
                number += size
            }
            if hasLeft {
                for y in 0..<size {
                    sum += Int(pixels[at + y*plane.stride - 1])
                }
                number += size
            }
            if number > 0 {
                average = (sum + number/2)/number
            }
        }
        for y in 0..<size {
            let row = at + y*plane.stride
            let value = (mode == .horizontal) ? pixels[row - 1] : UInt8(average)
            for x in 0..<size {
                pixels[row + x] = (mode == .vertical) ? pixels[above + x] : value
            }
        }
    }

    // Draws a square of the plane, each pixel the one above the square and the one to
    // its left, less the one at the corner.
    private static func predictTrueMotion(_ plane: Plane, _ at: Int, _ size: Int) {
        let pixels = plane.pixels
        let above = at - plane.stride
        let corner = Int(pixels[above - 1])
        for y in 0..<size {
            let row = at + y*plane.stride
            let change = Int(pixels[row - 1]) - corner
            for x in 0..<size {
                pixels[row + x] = WebPImage.clamp(Int(pixels[above + x]) + change)
            }
        }
    }

    // Draws the luma of a macroblock whose blocks have each a prediction.
    private func drawBlocks(_ at: Int, _ row: Int, _ column: Int) {
        let pixels = yPlane.pixels
        let stride = yPlane.stride
        // The four pixels above and to the right of the macroblock are those of its
        // blocks at the right that are lower too, as the macroblock there is not
        // drawn. There are none for the last of a row but the first
        let corner = at - stride + 16
        let last = row > 0 && column == columns - 1
        for i in 0..<16 {
            let block = at + 4*(i >> 2)*stride + 4*(i & 3)
            // The pixels to the left, from below, the corner and those above
            for j in 0..<4 {
                edge[3 - j] = Int(pixels[block + j*stride - 1])
            }
            for j in 0..<9 {
                var pixel = block - stride - 1 + j
                if j > 4 && i & 3 == 3 {
                    pixel = last ? corner - 1 : corner + j - 5
                }
                edge[4 + j] = Int(pixels[pixel])
            }
            predictBlock(block, modes[i])
            if hasBlock[i] {
                addBlock(yPlane, block, 16*i)
            }
        }
    }

    // Draws the prediction of a block of 4 by 4 pixels of the luma from its edge: the
    // four pixels to its left from below, the corner, and eight above.
    private func predictBlock(_ at: Int, _ mode: Mode) {
        if mode == .trueMotion {
            WebPLossy.predictTrueMotion(yPlane, at, 4)
            return
        }
        let pixels = yPlane.pixels
        let stride = yPlane.stride
        edge.withUnsafeBufferPointer { edge in
            // The average of three pixels of the edge, the one in the middle twice,
            // that of two, and that of the last two to the left
            func three(_ i: Int) -> Int {
                return (edge[i - 1] + 2*edge[i] + edge[i + 1] + 2) >> 2
            }
            func two(_ i: Int) -> Int {
                return (edge[i] + edge[i + 1] + 1) >> 1
            }
            let lastLeft = (edge[1] + 3*edge[0] + 2) >> 2
            var sum = 4
            for i in 0..<4 {
                sum += edge[i] + edge[5 + i]
            }
            for y in 0..<4 {
                for x in 0..<4 {
                    let pixel: Int
                    switch mode {
                    case .vertical:
                        pixel = three(5 + x)
                    case .horizontal:
                        pixel = (y < 3) ? three(3 - y) : lastLeft
                    case .leftDown:
                        pixel = (x + y == 6) ? (edge[11] + 3*edge[12] + 2) >> 2 : three(6 + x + y)
                    case .rightDown:
                        pixel = three(4 + x - y)
                    case .verticalRight:
                        // Two pixels down for one across: along the row above, between
                        // its pixels in the even rows, and then down the column to the
                        // left
                        let place = 2*x - y
                        if place < 0 {
                            pixel = three(5 + place)
                        } else {
                            pixel = (place & 1 == 0) ? two(4 + place/2) : three(5 + place/2)
                        }
                    case .horizontalDown:
                        // The same, across for down
                        let place = 2*y - x
                        if place < 0 {
                            pixel = three(3 - place)
                        } else {
                            pixel = (place & 1 == 0) ? two(3 - place/2) : three(3 - place/2)
                        }
                    case .verticalLeft:
                        if x == 3 && y >= 2 {       // These two do not follow the others
                            pixel = three(8 + y)
                        } else {
                            pixel = (y & 1 == 0) ? two(5 + x + y/2) : three(6 + x + y/2)
                        }
                    case .horizontalUp:
                        let place = 2*y + x
                        if place > 5 {
                            pixel = edge[0]
                        } else if place == 5 {
                            pixel = lastLeft
                        } else {
                            pixel = (place & 1 == 0) ? two(2 - place/2) : three(2 - place/2)
                        }
                    default:
                        pixel = sum >> 3
                    }
                    pixels[at + y*stride + x] = UInt8(pixel)
                }
            }
        }
    }

    // Returns the level the edges of a macroblock are smoothed at.
    private func levelOf(_ segment: Int, _ mode: Mode) -> Int {
        var level = filterLevel
        if segmented {
            level = segmentLevel[segment] + (segmentAbsolute ? 0 : level)
            level = min(63, max(0, level))
        }
        if filterDeltas {
            level += intraDelta
            if mode == .blocks4 {
                level += blocks4Delta
            }
            level = min(63, max(0, level))
        }
        return level
    }

    // Smooths the edges of the macroblocks and of the blocks in them, once all of
    // them are drawn: for each the edge to its left, those down it, the edge above it
    // and those across it.
    private func smooth() {
        for row in 0..<rows {
            for column in 0..<columns {
                let level = filterLevels[row*columns + column]
                if level == 0 {
                    continue
                }
                let hasInner = filterInner[row*columns + column]
                var inside = level      // The most two pixels on a side of the edge differ
                if sharpness > 0 {
                    inside >>= (sharpness > 4) ? 2 : 1
                    inside = min(inside, 9 - sharpness)
                }
                inside = max(inside, 1)
                let inner = 2*level + inside        // The most the pixels across it do
                let outer = inner + 4
                let steep = (level >= 40) ? 2 : ((level >= 15) ? 1 : 0)
                let y = yPlane.at(16*column, 16*row)
                let uv = uPlane.at(8*column, 8*row)
                for down in [true, false] {
                    // The pixels across the edge are a step from one another, and
                    // those along it another step
                    let across = down ? 1 : yPlane.stride
                    let along = down ? yPlane.stride : 1
                    let acrossUV = down ? 1 : uPlane.stride
                    let alongUV = down ? uPlane.stride : 1
                    let first = (down ? column : row) == 0
                    if simpleFilter {
                        if !first {
                            WebPLossy.smoothSimple(yPlane.pixels, y, across, along, outer)
                        }
                        if hasInner {
                            for i in 1..<4 {
                                WebPLossy.smoothSimple(yPlane.pixels, y + 4*i*across, across, along, inner)
                            }
                        }
                        continue
                    }
                    if !first {
                        WebPLossy.smoothOuter(yPlane.pixels, y, across, along, 16, outer, inside, steep)
                        WebPLossy.smoothOuter(uPlane.pixels, uv, acrossUV, alongUV, 8, outer, inside, steep)
                        WebPLossy.smoothOuter(vPlane.pixels, uv, acrossUV, alongUV, 8, outer, inside, steep)
                    }
                    if hasInner {
                        for i in 1..<4 {
                            WebPLossy.smoothInner(
                                    yPlane.pixels, y + 4*i*across, across, along, 16, inner, inside, steep)
                        }
                        let middle = uv + 4*acrossUV
                        WebPLossy.smoothInner(uPlane.pixels, middle, acrossUV, alongUV, 8, inner, inside, steep)
                        WebPLossy.smoothInner(vPlane.pixels, middle, acrossUV, alongUV, 8, inner, inside, steep)
                    }
                }
            }
        }
    }

    private typealias Pixels = UnsafeMutableBufferPointer<UInt8>

    // Returns the value kept to a signed byte.
    @inline(__always)
    private static func signed(_ value: Int) -> Int {
        return min(127, max(-128, value))
    }

    // Adds the change to a pixel, kept to a byte.
    @inline(__always)
    private static func move(_ pixels: Pixels, _ at: Int, _ change: Int) {
        pixels[at] = WebPImage.clamp(Int(pixels[at]) + change)
    }

    // Returns how much the pixel at an offset is more than that at another.
    @inline(__always)
    private static func difference(_ pixels: Pixels, _ a: Int, _ b: Int) -> Int {
        return Int(pixels[a]) - Int(pixels[b])
    }

    // Returns whether the two pixels on each side of the edge differ by more than
    // the limit.
    @inline(__always)
    private static func edgeDiffers(_ pixels: Pixels, _ at: Int, _ across: Int, _ limit: Int) -> Bool {
        return 2*abs(difference(pixels, at - across, at))
                + (abs(difference(pixels, at - 2*across, at + across)) >> 1) > limit
    }

    // Brings the two pixels at the edge closer, by the pixels past them too when wide
    // is true, and returns the change.
    @inline(__always)
    private static func smoothPair(_ pixels: Pixels, _ at: Int, _ across: Int, _ wide: Bool) -> Int {
        var change = 3*difference(pixels, at, at - across)
        if wide {
            change += signed(difference(pixels, at - 2*across, at + across))
        }
        change = signed(change)
        let after = signed(change + 4) >> 3
        move(pixels, at - across, signed(change + 3) >> 3)
        move(pixels, at, -after)
        return after
    }

    // Smooths an edge of the luma with the simple filter.
    private static func smoothSimple(_ pixels: Pixels, _ from: Int, _ across: Int, _ along: Int, _ limit: Int) {
        for i in 0..<16 {
            let at = from + i*along
            if !edgeDiffers(pixels, at, across, limit) {
                _ = smoothPair(pixels, at, across, true)
            }
        }
    }

    // Returns whether the four pixels on each side of the edge differ little enough
    // from the next for the edge to be smoothed.
    @inline(__always)
    private static func isSmooth(
            _ pixels: Pixels, _ at: Int, _ across: Int, _ limit: Int, _ inside: Int) -> Bool {
        return !edgeDiffers(pixels, at, across, limit) &&
                abs(difference(pixels, at - 4*across, at - 3*across)) <= inside &&
                abs(difference(pixels, at - 3*across, at - 2*across)) <= inside &&
                abs(difference(pixels, at - 2*across, at - across)) <= inside &&
                abs(difference(pixels, at + 3*across, at + 2*across)) <= inside &&
                abs(difference(pixels, at + 2*across, at + across)) <= inside &&
                abs(difference(pixels, at + across, at)) <= inside
    }

    // Returns whether the two pixels on a side of the edge differ by more than the
    // limit.
    @inline(__always)
    private static func isSteep(_ pixels: Pixels, _ at: Int, _ across: Int, _ limit: Int) -> Bool {
        return abs(difference(pixels, at - 2*across, at - across)) > limit ||
                abs(difference(pixels, at + across, at)) > limit
    }

    // Smooths an edge between two macroblocks.
    private static func smoothOuter(
            _ pixels: Pixels, _ from: Int, _ across: Int, _ along: Int, _ length: Int,
            _ limit: Int, _ inside: Int, _ steep: Int) {
        for i in 0..<length {
            let at = from + i*along
            if !isSmooth(pixels, at, across, limit, inside) {
                continue
            }
            if isSteep(pixels, at, across, steep) {
                _ = smoothPair(pixels, at, across, true)
                continue
            }
            let w = signed(signed(difference(pixels, at - 2*across, at + across))
                    + 3*difference(pixels, at, at - across))
            for j in 0..<3 {
                let change = ((27 - 9*j)*w + 63) >> 7
                move(pixels, at - (j + 1)*across, change)
                move(pixels, at + j*across, -change)
            }
        }
    }

    // Smooths an edge between two blocks of a macroblock.
    private static func smoothInner(
            _ pixels: Pixels, _ from: Int, _ across: Int, _ along: Int, _ length: Int,
            _ limit: Int, _ inside: Int, _ steep: Int) {
        for i in 0..<length {
            let at = from + i*along
            if !isSmooth(pixels, at, across, limit, inside) {
                continue
            }
            let wide = isSteep(pixels, at, across, steep)
            let change = (smoothPair(pixels, at, across, wide) + 1) >> 1
            if !wide {
                move(pixels, at - 2*across, change)
                move(pixels, at + across, -change)
            }
        }
    }

    // Returns the red, green and blue of the pixels. The chroma, a pixel for two by two
    // of the luma, is weighed by its distance: 9 parts of the nearest, 3 of each of the
    // two beside it and 1 of the one across.
    func colors(_ width: Int, _ height: Int) -> [UInt8] {
        let luma = yPlane.pixels
        let lastX = (width + 1)/2 - 1
        let lastY = (height + 1)/2 - 1
        return [UInt8](unsafeUninitializedCapacity: 3*width*height) { rgb, count in
            var j = 0
            for y in 0..<height {
                let row = yPlane.at(0, y)
                let near = uPlane.at(0, y/2)
                let far = uPlane.at(0, (y & 1 == 1) ? min(lastY, y/2 + 1) : max(0, y/2 - 1))
                for x in 0..<width {
                    let a = x/2
                    let b = (x & 1 == 1) ? min(lastX, a + 1) : max(0, a - 1)
                    let u = WebPLossy.chroma(uPlane.pixels, near, far, a, b)
                    let v = WebPLossy.chroma(vPlane.pixels, near, far, a, b)
                    // ITU-R BT.601, whose luma is 16 to 235, in parts of 65,536
                    let c = 76309*(Int(luma[row + x]) - 16) + 32768
                    rgb[j] = WebPImage.clamp((c + 104597*v) >> 16)
                    rgb[j + 1] = WebPImage.clamp((c - 25675*u - 53279*v) >> 16)
                    rgb[j + 2] = WebPImage.clamp((c + 132201*u) >> 16)
                    j += 3
                }
            }
            count = j
        }
    }

    @inline(__always)
    private static func chroma(_ pixels: Pixels, _ near: Int, _ far: Int, _ a: Int, _ b: Int) -> Int {
        let sum = 9*Int(pixels[near + a]) + 3*Int(pixels[near + b]) + 3*Int(pixels[far + a])
        return ((sum + Int(pixels[far + b]) + 8) >> 4) - 128
    }
}
