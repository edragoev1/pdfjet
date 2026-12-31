/**
 * SVGPicture.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// The picture of an image element, but for an SVG file, which is drawn: a PNG, JPEG, BMP or WebP file in the SVG itself,
/// and the matrix from the unit square, its corner the upper left one, to where
/// it is in the image.
final class SVGPicture {
    let data: SVGPictureData
    var matrix: [Double]

    init(_ data: SVGPictureData, _ matrix: [Double]) {
        self.data = data
        self.matrix = matrix
    }

    // The most pixels of the PNG, BMP and WebP pictures of an SVG file, each counted
    // once: a few kilobytes of a PNG can hold millions of one color. A JPEG is
    // not decoded.
    static let MAX_PIXELS: Int64 = 50000000

    // Returns the pixels a PNG, a BMP or a WebP says it has, 0 for a JPEG, or nil for
    // another file, as a BMP of OS/2, whose header of 12 bytes has its size
    // elsewhere and which PDFjet does not read. They are 64 bits wide, as a PNG can say it is 4,000,000,000
    // by 4,000,000,000.
    static func pixels(_ buf: [UInt8]) -> Int64? {
        if buf.count < 26 {
            return nil
        }
        func number(_ i: Int, _ step: Int) -> UInt32 {
            return UInt32(buf[i]) << 24 | UInt32(buf[i + step]) << 16
                    | UInt32(buf[i + 2*step]) << 8 | UInt32(buf[i + 3*step])
        }
        if buf[0] == 0x89 && buf[1] == UInt8(ascii: "P") && buf[2] == UInt8(ascii: "N")
                && buf[3] == UInt8(ascii: "G") {
            return product(Int64(number(16, 1)), Int64(number(20, 1)))
        }
        if buf[0] == UInt8(ascii: "B") && buf[1] == UInt8(ascii: "M") {
            if number(17, -1) == 12 {
                return nil
            }
            // The height is below 0 from the top down
            return product(abs(Int64(Int32(bitPattern: number(21, -1)))), abs(Int64(Int32(bitPattern: number(25, -1)))))
        }
        if WebPImage.isWebP(buf) {
            guard let webp = try? WebPImage(buf, headerOnly: true) else {
                return nil
            }
            return product(Int64(webp.getWidth()), Int64(webp.getHeight()))
        }
        return (buf[0] == 0xFF && buf[1] == 0xD8) ? 0 : nil
    }

    // Returns the product, or one past the most when it is more.
    private static func product(_ width: Int64, _ height: Int64) -> Int64 {
        if width > MAX_PIXELS || height > MAX_PIXELS {
            return MAX_PIXELS + 1
        }
        return min(width * height, MAX_PIXELS + 1)
    }

    // Returns the bytes of a data URL in base64, or nil for another URL. White
    // space in it is passed over, and so is what is missing at its end.
    static func dataOf(_ href: String) -> [UInt8]? {
        let text = Array(href.utf8)
        guard lowercased(text.prefix(5)).elementsEqual("data:".utf8),
              let comma = text.firstIndex(of: UInt8(ascii: ",")) else {
            return nil
        }
        let start = (text[..<comma].lastIndex(of: UInt8(ascii: ";")) ?? -1) + 1
        let kind = SVGState.trimSpace(String(decoding: text[start..<comma], as: UTF8.self))
        guard lowercased(Array(kind.utf8)[...]).elementsEqual("base64".utf8) else {
            return nil
        }
        var buf = [UInt8]()
        buf.reserveCapacity((text.count - comma)/4*3 + 3)
        var bits = 0
        var count = 0
        var i = comma + 1
        while i < text.count {
            var ch = text[i]
            if ch == UInt8(ascii: "%") && i + 2 < text.count {      // %2B is a +
                guard let high = hexDigit(text[i + 1]), let low = hexDigit(text[i + 2]) else {
                    return nil
                }
                ch = high << 4 | low
                i += 2
            }
            i += 1
            var value = 0
            switch ch {
            case UInt8(ascii: "A")...UInt8(ascii: "Z"):
                value = Int(ch) - 65
            case UInt8(ascii: "a")...UInt8(ascii: "z"):
                value = Int(ch) - 97 + 26
            case UInt8(ascii: "0")...UInt8(ascii: "9"):
                value = Int(ch) - 48 + 52
            case UInt8(ascii: "+"):
                value = 62
            case UInt8(ascii: "/"):
                value = 63
            case 0x20, 0x09, 0x0A, 0x0D, 0x0C:
                continue
            case UInt8(ascii: "="):
                return buf
            default:
                return nil
            }
            bits = (bits << 6 | value) & 0xFFFF
            count += 6
            if count >= 8 {
                count -= 8
                buf.append(UInt8(truncatingIfNeeded: bits >> count))
            }
        }
        return buf
    }

    // Returns the ASCII letters in lower case.
    private static func lowercased(_ text: ArraySlice<UInt8>) -> [UInt8] {
        return text.map { ($0 >= 0x41 && $0 <= 0x5A) ? $0 + 0x20 : $0 }
    }

    // Returns the value of a hexadecimal digit, or nil.
    private static func hexDigit(_ ch: UInt8) -> UInt8? {
        switch ch {
        case UInt8(ascii: "0")...UInt8(ascii: "9"):
            return ch - 48
        case UInt8(ascii: "A")...UInt8(ascii: "F"):
            return ch - 65 + 10
        case UInt8(ascii: "a")...UInt8(ascii: "f"):
            return ch - 97 + 10
        default:
            return nil
        }
    }

    // Reports whether the href is an SVG file in a data URL.
    static func isSVG(_ href: String) -> Bool {
        let kind = "data:image/svg+xml".utf8
        return href.utf8.count > kind.count
                && lowercased(Array(href.utf8.prefix(kind.count))[...]).elementsEqual(kind)
    }

    // Returns the text with its %XX read.
    static func unescaped(_ text: ArraySlice<UInt8>) -> [UInt8] {
        var buf = [UInt8]()
        buf.reserveCapacity(text.count)
        var i = text.startIndex
        while i < text.endIndex {
            if text[i] == UInt8(ascii: "%") && i + 2 < text.endIndex,
                    let high = hexDigit(text[i + 1]), let low = hexDigit(text[i + 2]) {
                buf.append(high << 4 | low)
                i += 3
                continue
            }
            buf.append(text[i])
            i += 1
        }
        return buf
    }

    // Returns the length, or "" for auto, as for none.
    fileprivate static func givenLength(_ value: String?) -> String {
        let value = SVGState.trimSpace(value ?? "")
        return (value == "auto") ? "" : value
    }
}

/// The data of a picture, one for all the elements that have it: a PDF holds one
/// image for each.
final class SVGPictureData: Hashable {
    let image: ImageData

    init(_ image: ImageData) {
        self.image = image
    }

    static func == (a: SVGPictureData, b: SVGPictureData) -> Bool {
        return a === b
    }

    func hash(into hasher: inout Hasher) {
        hasher.combine(ObjectIdentifier(self))
    }
}

/// A picture of an SVG image drawn on pages that were read, whose object
/// complete adds to the objects.
final class ReadPicture {
    let n: Int      // The number of its name
    private let data: SVGPictureData
    private var object: PDFobj?     // Once it is added to the objects

    init(_ n: Int, _ data: SVGPictureData) {
        self.n = n
        self.data = data
    }

    // Adds the picture to the objects of a PDF that was read, once for all the
    // pages of the same objects, and returns a reference to it.
    func addToObjects(_ objects: inout [PDFobj]) -> [String] {
        if !Page.inObjects(object, objects) {
            let image = Image(&objects, data.image)
            object = objects[image.objNumber! - 1]
        }
        return [String(object!.number), "0", "R"]
    }
}

/// The href of a picture, as its bytes, and whether it is smooth when it is larger
/// than its pixels, as it is unless its image-rendering says otherwise.
struct SVGPictureKey: Hashable {
    let href: [UInt8]
    let smooth: Bool
}

/// An SVG file in an image element.
final class SVGFile {
    let reader: SVGReader?      // Or nil for one that cannot be read
    var natural = [0.0, 0.0]    // Its size, or that of its viewBox
    var sized = false           // It has a size of its own

    // Reads the size of the file, once however often it is drawn.
    init(_ reader: SVGReader?) {
        self.reader = reader
        guard let reader = reader else {
            return
        }
        var order = [String]()
        var given = SVGReader.attributes(reader.document, &order)
        guard let state = try? reader.elementState(SVGState(), reader.document, &given, order) else {
            return      // Drawing it says so
        }
        let width = given["width"] ?? ""
        let height = given["height"] ?? ""
        sized = !SVGPicture.givenLength(width).isEmpty || !SVGPicture.givenLength(height).isEmpty
        natural = [state.viewportLength(width, 0.0, 0.0), state.viewportLength(height, 0.0, 0.0)]
        if let box = SVGState.parseNumbers(given["viewBox"] ?? ""), box.count == 4, box[2] > 0.0, box[3] > 0.0 {
            if !(natural[0] > 0.0) && !(natural[1] > 0.0) {
                natural = [box[2], box[3]]
            } else if !(natural[0] > 0.0) {
                natural[0] = natural[1]*box[2] / box[3]
            } else if !(natural[1] > 0.0) {
                natural[1] = natural[0]*box[3] / box[2]
            }
        }
    }
}

extension SVGReader {
    // Returns the picture of the image element, or nil for one that is not drawn.
    // The href, which may be megabytes, is looked at once for each element,
    // however many times the element is drawn.
    private func picture(_ node: PDFjetXMLNode, _ smooth: Bool) throws -> SVGPictureData? {
        if let picture = pictureOf[ObjectIdentifier(node)] {
            return picture
        }
        let picture = try readPicture(SVGReader.hrefValue(node), smooth)
        pictureOf[ObjectIdentifier(node)] = .some(picture)
        return picture
    }

    // Returns the picture of the href of an image element, read once however many
    // elements have it, or nil for one that is not drawn: a file or an address
    // outside the SVG, which PDFjet does not open, or data that is not a PNG,
    // JPEG, BMP or WebP file it can read.
    func readPicture(_ href: String, _ smooth: Bool) throws -> SVGPictureData? {
        let key = SVGPictureKey(href: Array(href.utf8), smooth: smooth)
        if let picture = pictures[key] {
            return picture
        }
        var picture: SVGPictureData?
        if let buf = SVGPicture.dataOf(href), let count = SVGPicture.pixels(buf) {
            pixels += count
            if pixels > SVGPicture.MAX_PIXELS {
                throw PDFjetError(message:
                    "The pictures of the SVG have more than \(SVGPicture.MAX_PIXELS) pixels.")
            }
            // One that cannot be read is left out
            if var image = try? ImageData(buf), image.colorSpace != nil {
                image.interpolated = smooth
                picture = SVGPictureData(image)
            }
        }
        pictures[key] = .some(picture)
        return picture
    }

    /// Adds the picture of an image element: in its x, y, width and height, one
    /// of which is in proportion to the other when it is not given, or its pixels
    /// when neither is, as its preserveAspectRatio fits it there. A JPEG is
    /// turned as its Exif orientation says.
    @inline(never)
    func addPicture(_ state: SVGState, _ node: PDFjetXMLNode, _ attributes: [String: String]) throws {
        let m = state.matrix
        if state.hidden || state.invisible || m[0]*m[3] - m[1]*m[2] == 0.0 {
            return
        }
        if let file = file(of: node) {
            try addEmbedded(state, attributes, file)
            return
        }
        guard let data = try picture(node, !state.pixelated) else {
            return
        }
        var across = Double(data.image.pixelWidth)
        var down = Double(data.image.pixelHeight)
        if data.image.orientation >= 5 {
            swap(&across, &down)
        }
        let x = state.viewportLength(attributes["x"], state.viewport[0], 0.0)
        let y = state.viewportLength(attributes["y"], state.viewport[1], 0.0)
        var natural = [across, down]
        guard let (w, h) = SVGReader.pictureSize(state, attributes, &natural) else {
            return
        }
        let fit = SVGReader.fit([0.0, 0.0, across, down], w, h, attributes["preserveAspectRatio"] ?? "")
        across = across*fit[0]
        down = down*fit[1]
        let left = x + fit[2]
        let top = y + fit[3]
        var clips = state.clips
        // Sliced, by more than rounding, and cut off whatever its overflow, as in a
        // browser
        if across > w*1.000001 || down > h*1.000001 {
            clips = try clipToViewport(state, x, y, w, h)
        }
        var b = SVGBuilder()
        b.moveTo(left, top)
        b.lineTo(left + across, top)
        b.lineTo(left + across, top + down)
        b.lineTo(left, top + down)
        b.closePath()
        try countOperations(b.operations.count + SVGReader.clipOperations(clips))
        SVGReader.transform(m, b.operations)
        let path = SVGPath()
        path.operations = b.operations      // Its bounding box
        path.fillAlpha = state.opacity
        path.clips = clips
        path.choices = state.choices
        path.picture = SVGPicture(data, SVGState.multiply(m, [across, 0.0, 0.0, down, left, top]))
        image.paths.append(path)
    }

    // Returns the SVG file of an image element, by its href, read once, or nil for
    // another picture: an href can be megabytes.
    func file(of node: PDFjetXMLNode) -> SVGFile? {
        if let file = files[ObjectIdentifier(node)] {
            return file
        }
        let href = SVGReader.hrefValue(node)
        let file = SVGPicture.isSVG(href) ? SVGFile(embedded(href)) : nil
        files[ObjectIdentifier(node)] = .some(file)
        return file
    }

    // Returns the reader of the SVG file in the href, read once, or nil for one that
    // cannot be.
    private func embedded(_ href: String) -> SVGReader? {
        let text = Array(href.utf8)
        if let reader = embedded[text] {
            return reader
        }
        embedded[text] = .some(nil)
        var buf = SVGPicture.dataOf(href)
        if buf == nil, let comma = text.firstIndex(of: UInt8(ascii: ",")) {
            buf = SVGPicture.unescaped(text[(comma + 1)...])
        }
        guard let document = try? PDFjetXMLParser.parseSkippingDoctype(buf ?? []), document.getLocalName() == "svg",
                let reader = try? SVGReader(document, image) else {
            return nil
        }
        reader.root = false
        embedded[text] = .some(reader)
        return reader
    }

    // Draws the SVG file of an image element, as large as it is, or its viewBox,
    // fitted as a picture is. It inherits nothing, as a file of its own.
    @inline(never)
    func addEmbedded(_ state: SVGState, _ attributes: [String: String], _ file: SVGFile) throws {
        guard let inner = file.reader, !drawing.contains(ObjectIdentifier(inner.document)) else {
            return
        }
        guard let first = try enterEmbedded(state, attributes, file, inner) else {
            return
        }
        let before = image.paths.count
        // What it draws counts for the limits of the file it is in
        inner.stack = [first]
        inner.tspans = stack.count + tspans
        inner.takeCounts(self)
        inner.reusing.insert(ObjectIdentifier(inner))
        inner.blended = false
        inner.embeddedRoot = true
        defer {
            inner.tspans = 0
            takeCounts(inner)
        }
        try inner.draw(inner.document, false)
        if inner.blended {
            image.isolate(before)
        }
        for path in image.paths[before...] {
            path.outside = true     // The bounding box of the element is that of its width and height
        }
    }

    // Returns the first state of the SVG file, or nil for one of no size.
    @inline(never)
    private func enterEmbedded(_ state: SVGState, _ attributes: [String: String], _ file: SVGFile,
            _ inner: SVGReader) throws -> SVGState? {
        try countReused()
        var natural = file.natural
        let x = state.viewportLength(attributes["x"], state.viewport[0], 0.0)
        let y = state.viewportLength(attributes["y"], state.viewport[1], 0.0)
        guard let (w, h) = SVGReader.pictureSize(state, attributes, &natural) else {
            return nil
        }
        let aspect = attributes["preserveAspectRatio"] ?? ""
        if !file.sized && !SVGState.hasPrefix(SVGState.trimSpace(aspect), "none") {
            natural = [w, h]    // It fits its viewBox to that itself
        }
        let fit = SVGReader.fit([0.0, 0.0, natural[0], natural[1]], w, h, aspect)
        let clips = try clipToViewport(state, x, y, w, h)
        try addUnpainted(SVGBox(x, y, x + w, y + h).operations(SVGState.identity), state.matrix)
        let first = inner.stack[0].copy()
        first.matrix = SVGState.multiply(state.matrix, [fit[0], 0.0, 0.0, fit[1], x + fit[2], y + fit[3]])
        first.viewport = natural
        first.clips = clips
        first.choices = state.choices
        return first
    }

    // Takes what another reader counted, for the limits of one file.
    private func takeCounts(_ from: SVGReader) {
        counted = from.counted
        attributeText = from.attributeText
        reused = from.reused
        pixels = from.pixels
    }

    // Returns the width and the height of an image element: as given, one of them in
    // proportion to the other when it is not, or those of the picture, or nil for
    // none. A picture of no size has that of the element.
    private static func pictureSize(_ state: SVGState, _ attributes: [String: String],
            _ natural: inout [Double]) -> (Double, Double)? {
        let width = SVGPicture.givenLength(attributes["width"])
        let height = SVGPicture.givenLength(attributes["height"])
        var w = state.viewportLength(width, state.viewport[0], -1.0)
        var h = state.viewportLength(height, state.viewport[1], -1.0)
        if !(natural[0] > 0.0 && natural[1] > 0.0) {
            natural = (w > 0.0 && h > 0.0) ? [w, h] : [300.0, 150.0]
        }
        if width.isEmpty {
            w = height.isEmpty ? natural[0] : h*natural[0] / natural[1]
        }
        if height.isEmpty {
            h = w*natural[1] / natural[0]
        }
        return (w > 0.0 && h > 0.0) ? (w, h) : nil
    }
}

extension SVGImage {
    /// Draws the picture of an image element. A PDF/A-1 file cannot hold one with
    /// transparency, as it cannot an Image.
    func drawPicture(_ path: SVGPath, _ page: Page) {
        let picture = path.picture!
        let m = picture.matrix
        let matrix = [
            Float(m[0]), Float(-m[1]), Float(-m[2]), Float(m[3]),
            Float(m[2] + m[4] + Double(x)), Float(Double(page.height) - Double(y) - m[3] - m[5]),
        ]
        if !matrix.allSatisfy({ page.canHold($0) }) || path.fillAlpha == 0.0 || !isWritable(path, page) {
            return
        }
        guard let name = page.pictureName(picture.data) else {
            return
        }
        page.saveGraphicsState()
        clip(path.clips, page)
        if path.fillAlpha < 1.0 && !page.pdf.isPDFA1() {
            let gs = GraphicsState()
            gs.setAlphaNonStroking(path.fillAlpha)
            gs.setAlphaStroking(path.fillAlpha)
            page.setGraphicsState(gs)
        }
        var cm = [UInt8]()
        Page.appendMatrix(matrix, &cm)
        page.append(cm)
        page.append(" cm\n")
        let orientation = picture.data.image.orientation
        page.append((orientation >= 2 && orientation <= 8) ? Image.orientationMatrices[orientation] : "")
        page.append(name)
        page.append(" Do\n")
        page.restoreGraphicsState()
    }
}

extension Page {
    // Returns the name of the picture on the page, or in the form being drawn,
    // and adds it to the PDF the first time, or returns nil when the PDF cannot
    // hold it.
    final func pictureName(_ data: SVGPictureData) -> String? {
        let pdf = self.pdf
        if pageObj != nil {
            var picture = pdf.readPictures[data]
            if picture == nil {
                pdf.readStamps += 1     // Named among the stamps
                picture = ReadPicture(pdf.readStamps, data)
                pdf.readPictures[data] = picture
            }
            return readResourceName("/XObject", "/Pic", picture!.n, picture!)
        }
        var image = pdf.pictures[data]
        if image == nil {
            image = Image(pdf, data.image)
            pdf.pictures[data] = image
        }
        guard let number = image!.objNumber else {
            return nil
        }
        return resourceName("/XObject", "/Im", number, [], number)
    }
}   // End of SVGPicture.swift
