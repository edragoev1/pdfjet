/*
 * WebPImage.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// A WebP image: lossy, lossless, with alpha or without. Of an animation it is
/// the first frame, where it is on the canvas. A color profile and the metadata
/// are passed over.
///
/// The WebP reader is written from RFC 9649, the WebP image format with its
/// lossless bitstream, and from the text of RFC 6386, the VP8 data format of the
/// lossy one. It computes in integers alone, so the ports give the same pixels.
final class WebPImage {
    // The most bytes the header of a WebP takes: the RIFF header, the header of
    // the first chunk and the size of the image in it.
    static let headerLength = 30

    // The most pixels of an image, 8192 by 6144. The file of one can be of a few
    // bytes, and its pixels are in memory whole, 4 or 5 bytes each, as each is made
    // from others, and then its colors beside them.
    private static let maxPixels = 3 << 24

    static let end = PDFjetError(message: "Unexpected end of the WebP stream.")

    private let buf: [UInt8]
    private var w = 0                       // Image width in pixels
    private var h = 0                       // Image height in pixels
    // The first frame of an animation on its canvas, or the image
    private var (frameX, frameY, frameWidth, frameHeight) = (0, 0, 0, 0)
    private var pixels = [UInt32]()         // Of a lossless one, each its alpha, red, green and blue
    private var planes: WebPLossy?          // Of a lossy one
    private var alpha: [UInt8]?             // Of a lossy one, or nil
    private var deflated = [UInt8]()
    private var deflatedAlpha = [UInt8]()   // Or empty when all of the pixels are opaque

    // Reads the image from the bytes of a WebP file, or throws the error of one it
    // cannot read. With headerOnly it reads the size alone, for which
    // headerLength bytes are enough.
    init(_ buf: [UInt8], headerOnly: Bool = false) throws {
        self.buf = buf
        try readSize()
        if headerOnly {
            return
        }
        try decode()
        // The alpha is let go of before the colors are made
        deflateAlpha()
        FlateEncode(&deflated, takeColors())
    }

    func getWidth() -> Int {
        return w
    }

    func getHeight() -> Int {
        return h
    }

    // Returns the deflated red, green and blue of the pixels.
    func getData() -> [UInt8] {
        return deflated
    }

    // Returns the deflated alpha of the pixels, one byte a pixel, or an empty array
    // when the image is opaque.
    func getAlpha() -> [UInt8] {
        return deflatedAlpha
    }

    // Returns whether the bytes are the start of a WebP file.
    static func isWebP(_ buf: [UInt8]) -> Bool {
        return buf.count >= 12 && isKind(buf, 0, "RIFF") && isKind(buf, 8, "WEBP")
    }

    private static func isKind(_ buf: [UInt8], _ at: Int, _ kind: StaticString) -> Bool {
        return kind.withUTF8Buffer { kind in
            for i in 0..<4 where buf[at + i] != kind[i] {
                return false
            }
            return true
        }
    }

    private func isKind(_ at: Int, _ kind: StaticString) -> Bool {
        return WebPImage.isKind(buf, at, kind)
    }

    // Returns the 24 bit little endian number at the offset.
    static func uint24(_ buf: [UInt8], _ at: Int) -> Int {
        return Int(buf[at]) | (Int(buf[at + 1]) << 8) | (Int(buf[at + 2]) << 16)
    }

    // Returns the 32 bit little endian number at the offset.
    static func uint32(_ buf: [UInt8], _ at: Int) -> Int64 {
        return Int64(uint24(buf, at)) | (Int64(buf[at + 3]) << 24)
    }

    // Reads the size of the image: that of the canvas of an extended file, or
    // that of the lossy or the lossless image.
    private func readSize() throws {
        if !WebPImage.isWebP(buf) || buf.count < 20 {
            throw WebPImage.end
        }
        let end = Int(min(Int64(buf.count), 20 + WebPImage.uint32(buf, 16)))
        if isKind(12, "VP8X") {
            if end < 30 {
                throw WebPImage.end
            }
            (w, h) = (WebPImage.uint24(buf, 24) + 1, WebPImage.uint24(buf, 27) + 1)
        } else if isKind(12, "VP8L") {
            (w, h) = try WebPLossless.sizeOf(buf, 20, end)
        } else if isKind(12, "VP8 ") {
            (w, h) = try WebPLossy.sizeOf(buf, 20, end)
        } else {
            throw PDFjetError(message: "The WebP file does not start with its image.")
        }
        if w*h > WebPImage.maxPixels {
            throw PDFjetError(message: "The WebP image is larger than \(WebPImage.maxPixels) pixels.")
        }
    }

    // Returns where the chunk at the offset ends, without the byte of padding
    // after one of an odd length, which some files leave out at their end.
    private func endOf(_ at: Int, _ end: Int) throws -> Int {
        if end - at < 8 {
            throw WebPImage.end
        }
        let length = WebPImage.uint32(buf, at + 4)
        if length > Int64(end - at - 8) {
            throw WebPImage.end
        }
        return at + 8 + Int(length)
    }

    private func nextOf(_ at: Int, _ chunkEnd: Int, _ end: Int) -> Int {
        return min(chunkEnd + ((chunkEnd - at) & 1), end)
    }

    private func decode() throws {
        // The length of the RIFF header ends the file, and what is after it is
        // not of the image. A length past the end is that of a file cut short,
        // whose chunks tell whether the image is whole.
        let end = Int(min(Int64(buf.count), max(12, WebPImage.uint32(buf, 4) + 8)))
        var chunkEnd = try endOf(12, end)
        if !isKind(12, "VP8X") {
            try decodeFrame(12, end, w, h)
            return
        }
        var at = nextOf(12, chunkEnd, end)
        if buf[20] & 0x02 == 0 {    // Not an animation
            try decodeFrame(at, end, w, h)
            return
        }
        while true {
            if at == end {
                throw PDFjetError(message: "The WebP animation has no frame.")
            }
            chunkEnd = try endOf(at, end)
            if isKind(at, "ANMF") {
                try decodeFirstFrame(at + 8, chunkEnd)
                return
            }
            at = nextOf(at, chunkEnd, end)
        }
    }

    // Decodes the first frame of the animation.
    private func decodeFirstFrame(_ at: Int, _ end: Int) throws {
        if end - at < 16 {
            throw WebPImage.end
        }
        let x = 2*WebPImage.uint24(buf, at)
        let y = 2*WebPImage.uint24(buf, at + 3)
        let width = WebPImage.uint24(buf, at + 6) + 1
        let height = WebPImage.uint24(buf, at + 9) + 1
        if x + width > w || y + height > h {
            throw PDFjetError(message: "The frame of the WebP animation is not in its canvas.")
        }
        (frameX, frameY) = (x, y)
        try decodeFrame(at + 16, end, width, height)
    }

    // Deflates the alpha of the canvas, which is transparent where the frame is
    // not, unless all of it is opaque.
    private func deflateAlpha() {
        let isWhole = frameWidth == w && frameHeight == h
        if isWhole && planes != nil && alpha == nil {
            return
        }
        var canvas = [UInt8](repeating: 0, count: w*h)
        canvas.withUnsafeMutableBufferPointer { canvas in
            for y in 0..<frameHeight {
                let from = y*frameWidth
                let to = (frameY + y)*w + frameX
                if planes == nil {
                    for x in 0..<frameWidth {
                        canvas[to + x] = UInt8(truncatingIfNeeded: pixels[from + x] >> 24)
                    }
                } else if let alpha = alpha {
                    for x in 0..<frameWidth {
                        canvas[to + x] = alpha[from + x]
                    }
                } else {
                    for x in 0..<frameWidth {
                        canvas[to + x] = 255
                    }
                }
            }
        }
        alpha = nil
        if !BMPImage.allBytesAre(canvas, 255) {
            FlateEncode(&deflatedAlpha, canvas)
        }
    }

    // Returns the red, green and blue of the pixels of the canvas, and lets go of
    // those of the frame.
    private func takeColors() -> [UInt8] {
        var canvas = [UInt8](repeating: 0, count: 3*w*h)
        canvas.withUnsafeMutableBufferPointer { canvas in
            for y in 0..<frameHeight {
                var j = 3*((frameY + y)*w + frameX)
                if let planes = planes {
                    planes.colors(y, canvas, j)
                    continue
                }
                for i in (y*frameWidth)..<((y + 1)*frameWidth) {
                    let pixel = pixels[i]
                    canvas[j] = UInt8(truncatingIfNeeded: pixel >> 16)
                    canvas[j + 1] = UInt8(truncatingIfNeeded: pixel >> 8)
                    canvas[j + 2] = UInt8(truncatingIfNeeded: pixel)
                    j += 3
                }
            }
        }
        pixels = []
        planes = nil
        return canvas
    }

    // Decodes the lossy or the lossless image of the chunks, of the size given,
    // with the alpha of the ALPH chunk before a lossy one.
    private func decodeFrame(_ from: Int, _ end: Int, _ width: Int, _ height: Int) throws {
        var at = from
        (frameWidth, frameHeight) = (width, height)
        var alphaChunk: (Int, Int)?
        while true {
            if at == end {
                throw PDFjetError(message: "The WebP file has no image.")
            }
            let chunkEnd = try endOf(at, end)
            let data = at + 8
            if isKind(at, "ALPH") {
                alphaChunk = alphaChunk ?? (data, chunkEnd)
            } else if isKind(at, "VP8L") {
                try checkSize(WebPLossless.sizeOf(buf, data, chunkEnd), width, height)
                pixels = try WebPLossless.decode(buf, data + 5, chunkEnd, width, height)
                return
            } else if isKind(at, "VP8 ") {
                try checkSize(WebPLossy.sizeOf(buf, data, chunkEnd), width, height)
                // The alpha first, which takes the more memory while it is decoded
                if let (alphaAt, alphaEnd) = alphaChunk {
                    alpha = try decodeAlpha(alphaAt, alphaEnd, width, height)
                }
                planes = try WebPLossy(buf, data, chunkEnd, width, height)
                return
            }
            at = nextOf(at, chunkEnd, end)
        }
    }

    private func checkSize(_ size: (Int, Int), _ width: Int, _ height: Int) throws {
        if size != (width, height) {
            throw PDFjetError(message: "The WebP image is not of the size of its header.")
        }
    }

    // Returns the alpha of a lossy image from its ALPH chunk: as it is or as the
    // green of a lossless image, each less a prediction of it from the pixels
    // before it.
    private func decodeAlpha(_ at: Int, _ end: Int, _ width: Int, _ height: Int) throws -> [UInt8] {
        if at == end {
            throw WebPImage.end
        }
        var a: [UInt8]
        let method = buf[at] & 3
        let filter = (buf[at] >> 2) & 3
        if method == 0 {
            if end - at - 1 < width*height {
                throw WebPImage.end
            }
            a = Array(buf[(at + 1)..<(at + 1 + width*height)])
        } else if method == 1 {
            a = try WebPLossless.decode(buf, at + 1, end, width, height).map {
                UInt8(truncatingIfNeeded: $0 >> 8)
            }
        } else {
            throw PDFjetError(message: "Unknown compression of the alpha of the WebP image.")
        }
        if filter == 0 {
            return a
        }
        for x in 1..<max(1, width) {    // The top row, from the left
            a[x] &+= a[x - 1]
        }
        for y in 1..<max(1, height) {
            let row = y*width
            a[row] &+= a[row - width]   // The left column, from above
            for i in (row + 1)..<(row + width) {
                if filter == 1 {
                    a[i] &+= a[i - 1]
                } else if filter == 2 {
                    a[i] &+= a[i - width]
                } else {
                    a[i] &+= WebPImage.clamp(Int(a[i - 1]) + Int(a[i - width]) - Int(a[i - width - 1]))
                }
            }
        }
        return a
    }

    // Returns the value, or 0 when it is less and 255 when it is more.
    @inline(__always)
    static func clamp(_ value: Int) -> UInt8 {
        return UInt8(truncatingIfNeeded: max(0, min(255, value)))
    }
}
