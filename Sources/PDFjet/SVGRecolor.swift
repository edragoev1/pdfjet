/**
 * SVGRecolor.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// What a step of a filter does to the colors: the first three rows of its
/// matrix, or, of functions that are not straight lines, a table of each channel.
final class SVGColorStep: Sendable {
    let matrix: [Double]
    let tables: [[UInt8]]?      // Of the red, the green and the blue, or nil
    let linear: Bool

    // Returns nil for a step that changes no color.
    init?(_ matrix: [Double], _ tables: [[UInt8]]?, _ linear: Bool) {
        if tables == nil {
            var same = true
            for row in 0..<3 {
                for column in 0..<5 {
                    same = same && matrix[5*row + column] == ((row == column) ? 1.0 : 0.0)
                }
            }
            if same {
                return nil
            }
        }
        self.matrix = matrix
        self.tables = tables
        self.linear = linear
    }

    // One of tables alone.
    private init(tables: [[UInt8]]) {
        self.matrix = SVGFilter.alphaMatrix(1.0)
        self.tables = tables
        self.linear = false
    }

    // One that makes all colors the one.
    init(flat color: Int32) {
        var matrix = [Double](repeating: 0.0, count: 20)
        matrix[4] = Double(color >> 16 & 0xFF) / 255.0
        matrix[9] = Double(color >> 8 & 0xFF) / 255.0
        matrix[14] = Double(color & 0xFF) / 255.0
        matrix[18] = 1.0
        self.matrix = matrix
        self.tables = nil
        self.linear = false
    }

    // The step that takes the colors of sRGB to linear RGB.
    static let toLinear: [SVGColorStep] = {
        let table = SVGFilter.linearized.map { UInt8(($0 + 128) / 257) }
        return [SVGColorStep(tables: [table, table, table])]
    }()

    // Returns the channel of sRGB, 0 to 255, from 0 to 1, in linear RGB or as it
    // is.
    static func channel(_ value: Int, _ linear: Bool) -> Double {
        if linear {
            return Double(SVGFilter.linearized[value]) / 65535.0
        }
        return Double(value) / 255.0
    }

    // The other way around.
    static func channel(of value: Double, _ linear: Bool) -> Int {
        let value = SVGState.goMax(0.0, SVGState.goMin(1.0, value))
        if linear {
            let whole = UInt32((value*65535.0 + 0.5).rounded(.down))
            return SVGFilter.linearized.withUnsafeBufferPointer {
                Int(SVGFilter.fromLinear(whole, $0.baseAddress!))
            }
        }
        return Int((value*255.0 + 0.5).rounded(.down))
    }

    // Returns the color, opaque, after the step.
    func of(_ color: Int32) -> Int32 {
        let r = Int(color >> 16 & 0xFF)
        let g = Int(color >> 8 & 0xFF)
        let b = Int(color & 0xFF)
        if let tables = tables {
            return Int32(tables[0][r]) << 16 | Int32(tables[1][g]) << 8 | Int32(tables[2][b])
        }
        let m = matrix
        let red = SVGColorStep.channel(r, linear)
        let green = SVGColorStep.channel(g, linear)
        let blue = SVGColorStep.channel(b, linear)
        var result: Int32 = 0
        for i in stride(from: 0, to: 15, by: 5) {
            let mixed = m[i]*red + m[i + 1]*green + m[i + 2]*blue
            result = result << 8 | Int32(SVGColorStep.channel(of: mixed + m[i + 3] + m[i + 4], linear))
        }
        return result
    }

    // Returns the color after all the steps.
    static func recolored(_ steps: [SVGColorStep], _ color: Int32) -> Int32 {
        var color = color
        for step in steps {
            color = step.of(color)
        }
        return color
    }

    // Returns the matrix of a saturation, 0 for gray and 1 for the colors as they
    // are, of the weights of the red and the blue in the gray.
    static func saturation(_ s: Double, _ red: Double, _ blue: Double) -> [Double] {
        let green = 1.0 - red - blue
        let rest = 1.0 - s
        let r = red*rest
        let g = green*rest
        let b = blue*rest
        return [
            r + s, g, b, 0, 0,
            r, g + s, b, 0, 0,
            r, g, b + s, 0, 0,
            0, 0, 0, 1, 0]
    }

    // Returns the matrix that turns the hues, by degrees.
    static func hueRotation(_ degrees: Double) -> [Double] {
        let angle = degrees.truncatingRemainder(dividingBy: 360.0) * SVGReader.radiansPerDegree
        let c = cos(angle)
        let s = sin(angle)
        func at(_ base: Double, _ cosine: Double, _ sine: Double) -> Double {
            return base + c*cosine + s*sine
        }
        var m = [Double]()
        m += [at(0.213, 0.787, -0.213), at(0.715, -0.715, -0.715), at(0.072, -0.072, 0.928), 0, 0]
        m += [at(0.213, -0.213, 0.143), at(0.715, 0.285, 0.140), at(0.072, -0.072, -0.283), 0, 0]
        m += [at(0.213, -0.213, -0.787), at(0.715, -0.715, 0.715), at(0.072, 0.928, 0.072), 0, 0]
        m += [0, 0, 0, 1, 0]
        return m
    }

    // Returns the matrix that takes each color times the slope, plus the
    // intercept.
    static func line(_ slope: Double, _ intercept: Double) -> [Double] {
        return [
            slope, 0, 0, 0, intercept,
            0, slope, 0, 0, intercept,
            0, 0, slope, 0, intercept,
            0, 0, 0, 1, 0]
    }

    // Returns the matrix of a function of a filter property, such as
    // grayscale(50%), or nil for another, or for one with a value it cannot have.
    static func function(_ name: String, _ value: String) -> [Double]? {
        if name == "hue-rotate" {
            return angle(value).map(hueRotation)
        }
        var amount = 1.0
        if !value.isEmpty {
            var text = value
            var scale = 1.0
            if SVGState.hasSuffix(value, "%") {
                text = SVGState.string(value.unicodeScalars.dropLast())
                scale = 0.01
            }
            guard let number = SVGState.parseDouble(SVGState.trimSpace(text)), number >= 0.0 && number <= 1e6 else {
                return nil
            }
            amount = number*scale
        }
        let part = SVGState.goMin(1.0, amount)
        switch name {
        case "grayscale":
            return saturation(1.0 - part, 0.2126, 0.0722)
        case "sepia":
            let rest = 1.0 - part
            func at(_ tone: Double, _ own: Double) -> Double {
                return tone*part + own*rest
            }
            var m = [Double]()
            m += [at(0.393, 1), at(0.769, 0), at(0.189, 0), 0, 0]
            m += [at(0.349, 0), at(0.686, 1), at(0.168, 0), 0, 0]
            m += [at(0.272, 0), at(0.534, 0), at(0.131, 1), 0, 0]
            m += [0, 0, 0, 1, 0]
            return m
        case "saturate":
            return saturation(amount, 0.213, 0.072)
        case "invert":
            return line(1.0 - 2.0*part, part)
        case "brightness":
            return line(amount, 0.0)
        case "contrast":
            return line(amount, 0.5 - 0.5*amount)
        default:
            return nil
        }
    }

    // Reads an angle of CSS, in degrees.
    private static func angle(_ value: String) -> Double? {
        var text = value
        var scale = 0.0     // Of no unit only 0 is one
        for (unit, degrees) in [("deg", 1.0), ("grad", 0.9), ("rad", 180.0 / Double.pi), ("turn", 360.0)]
                where SVGState.hasSuffix(value, unit) {
            text = SVGState.string(value.unicodeScalars.dropLast(unit.unicodeScalars.count))
            scale = degrees
            break
        }
        if text.isEmpty && scale == 0.0 {
            return 0.0
        }
        guard let number = SVGState.parseDouble(text), abs(number) <= 1e6, scale != 0.0 || number == 0.0 else {
            return nil
        }
        return number*scale
    }

    // Returns what a function of an feComponentTransfer that is not a straight
    // line makes of each value of a channel, or nil for another.
    private static func transferTable(_ node: PDFjetXMLNode, _ linear: Bool) -> [UInt8]? {
        func number(_ name: String, _ given: Double) -> Double {
            guard let value = SVGState.parseDouble(SVGState.trimSpace(SVGReader.short(node.getAttribute(name) ?? ""))),
                    abs(value) <= 1e6 else {
                return given
            }
            return value
        }
        let function: (Double) -> Double
        let kind = SVGState.trimSpace(node.getAttribute("type") ?? "")
        switch kind {
        case "gamma":
            let amplitude = number("amplitude", 1.0)
            let exponent = number("exponent", 1.0)
            let offset = number("offset", 0.0)
            function = { amplitude*pow($0, exponent) + offset }
        case "table", "discrete":
            guard let v = SVGState.parseNumbers(SVGReader.short(node.getAttribute("tableValues") ?? "")),
                    !v.isEmpty, kind != "table" || v.count != 2 else {
                return nil
            }
            let last = v.count - 1
            if kind == "discrete" {
                function = { v[min(Int($0*Double(v.count)), last)] }
            } else {
                function = {
                    let at = $0*Double(last)
                    let k = min(Int(at), last)
                    return v[k] + (at - Double(k))*(v[min(k + 1, last)] - v[k])
                }
            }
        default:
            return nil
        }
        return (0..<256).map { i in
            let value = function(channel(i, linear))
            return UInt8(channel(of: value.isNaN ? 0.0 : value, linear))
        }
    }

    // Returns the tables of the red, the green and the blue of an
    // feComponentTransfer whose matrix it is, or nil when it does all of them.
    static func transferTables(_ node: PDFjetXMLNode, _ matrix: [Double], _ linear: Bool) -> [[UInt8]]? {
        var tables = [[UInt8]?](repeating: nil, count: 3)
        for child in node.getChildren() {
            if let row = ["feFuncR", "feFuncG", "feFuncB"].firstIndex(of: child.getLocalName()) {
                tables[row] = transferTable(child, linear)      // The last one of a channel counts
            }
        }
        if tables.allSatisfy({ $0 == nil }) {
            return nil
        }
        return tables.enumerated().map { (row, table) in
            table ?? (0..<256).map { i in
                UInt8(channel(of: matrix[6*row]*channel(i, linear) + matrix[5*row + 4], linear))
            }
        }
    }
}

/// What the steps made of what an image draws, each made once.
final class SVGRecoloring {
    // The work, of SVGRaster.MAX_WORK, of an operation or a stop that is recolored.
    static let COST: Int64 = 500

    // The same of an element with a filter, which is drawn again in each of its
    // colors: filters in filters would draw it without end.
    static let FILTER_COST: Int64 = 100000

    // The same of a byte of a JPEG, or of a pixel of another picture, which is in
    // the PDF again in each of its colors: 50 million at most. The bytes of another
    // depend on how each port compresses them.
    static let PICTURE_COST: Int64 = 20

    // The colors along each side of the function that recolors a JPEG.
    static let GRID = 17

    // How many parts the colors between two stops are in, where they are not on a
    // line between the new colors of the two.
    static let STOPS_BETWEEN = 8

    // The image keeps its recolorings, and these do not keep it.
    private unowned let image: SVGImage
    private let steps: [SVGColorStep]
    // The groups by the first of their paths, which is in one group alone. The key
    // keeps the path, as those chosen of a switch are not kept by the image; the
    // gradients, the tiles and the steps are.
    private var groups = [SVGPath: [SVGPath]]()
    private var gradients = [ObjectIdentifier: SVGGradient]()
    private var tiles = [ObjectIdentifier: SVGTile]()
    private var pictures = [SVGPictureData: SVGPictureData]()
    private(set) var next = [ObjectIdentifier: SVGRecoloring]()     // Of these steps and one more

    init(_ image: SVGImage, _ steps: [SVGColorStep]) {
        self.image = image
        self.steps = steps
    }

    // Returns the recoloring of these steps and the one more.
    fileprivate func after(_ step: SVGColorStep) -> SVGRecoloring {
        if let made = next[ObjectIdentifier(step)] {
            return made
        }
        let made = SVGRecoloring(image, steps + [step])
        next[ObjectIdentifier(step)] = made
        return made
    }

    // Counts the work of so many things, of the cost each.
    private func spend(_ count: Int, _ cost: Int64) {
        image.filterWork += Int64(count)*cost
    }

    // Returns the paths in the new colors. The shapes, the clip paths and the masks
    // are those of the paths.
    @inline(never)
    func paths(_ paths: [SVGPath]) -> [SVGPath] {
        guard let first = paths.first else {
            return paths
        }
        if let made = groups[first] {
            return made
        }
        var recolored = [SVGPath]()
        recolored.reserveCapacity(paths.count)
        for path in paths {
            spend(1 + path.operations.count, SVGRecoloring.COST)
            spend(steps.count, 8)
            if image.filterWork > SVGRaster.MAX_WORK {
                return paths    // Too much to draw, which drawFilter fails on
            }
            recolored.append(self.path(path))
        }
        groups[first] = recolored
        return recolored
    }

    @inline(never)
    private func path(_ path: SVGPath) -> SVGPath {
        let copied = path.copy()
        if let filter = path.filter {
            // What its filter draws is recolored, its shadows too
            image.filterWork += SVGRecoloring.FILTER_COST
            copied.filter = filter.recolored(steps)
        } else if let group = path.group {
            copied.group = paths(group)
        } else if let text = path.text {
            copied.text = self.text(text)
            image.recoloredTexts.append(copied)
        } else if let picture = path.picture {
            copied.picture = SVGPicture(self.picture(picture.data), picture.matrix)
        } else {
            copied.fill = color(path.fill)
            copied.stroke = color(path.stroke)
            copied.gradient = gradientFill(path.gradient)
            copied.strokeGradient = gradientFill(path.strokeGradient)
            copied.pattern = pattern(path.pattern)
            copied.strokePattern = pattern(path.strokePattern)
        }
        return copied
    }

    private func color(_ color: Int32) -> Int32 {
        return (color == Color.transparent) ? color : SVGColorStep.recolored(steps, color)
    }

    @inline(never)
    private func text(_ text: SVGText) -> SVGText {
        var made = [ObjectIdentifier: SVGText.Run]()
        func recolored(_ run: SVGText.Run) -> SVGText.Run {
            if let one = made[ObjectIdentifier(run)] {
                return one
            }
            spend(1 + run.text.utf8.count, SVGRecoloring.COST)
            let one = run.copy()
            one.fill = color(run.fill)
            one.stroke = color(run.stroke)
            one.fillGradient = run.fillGradient.map(gradient)
            one.strokeGradient = run.strokeGradient.map(gradient)
            one.fillPattern = pattern(run.fillPattern)
            one.strokePattern = pattern(run.strokePattern)
            for i in one.lines.indices {
                one.lines[i].fill = color(one.lines[i].fill)
            }
            made[ObjectIdentifier(run)] = one
            return one
        }
        let runs = text.runs.map(recolored)
        return text.copy(runs, text.all?.map(recolored))
    }

    @inline(never)
    func gradient(_ g: SVGGradient) -> SVGGradient {
        if let made = gradients[ObjectIdentifier(g)] {
            return made
        }
        let copied = g.copy()
        copied.stops = []
        for (i, stop) in g.stops.enumerated() {
            if i > 0 && stop.offset > g.stops[i - 1].offset && stop.color != g.stops[i - 1].color {
                copied.stops += between(g.stops[i - 1], stop)
            }
            copied.stops.append(SVGStop(offset: stop.offset, color: color(stop.color), opacity: stop.opacity))
        }
        spend(copied.stops.count, SVGRecoloring.COST)
        gradients[ObjectIdentifier(g)] = copied
        return copied
    }

    // Returns the stops between the two, or none when the new colors there are on a
    // line between those of the two.
    private func between(_ from: SVGStop, _ to: SVGStop) -> [SVGStop] {
        let first = color(from.color)
        let last = color(to.color)
        var stops = [SVGStop]()
        var bent = false
        for k in 1..<SVGRecoloring.STOPS_BETWEEN {
            let part = Double(k) / Double(SVGRecoloring.STOPS_BETWEEN)
            let c = color(SVGRecoloring.between(from.color, to.color, part))
            let line = SVGRecoloring.between(first, last, part)
            for shift in [Int32(0), 8, 16] {
                bent = bent || abs((c >> shift & 0xFF) - (line >> shift & 0xFF)) > 2
            }
            stops.append(SVGStop(offset: from.offset + part*(to.offset - from.offset), color: c,
                    opacity: from.opacity + part*(to.opacity - from.opacity)))
        }
        return bent ? stops : []
    }

    // Returns the color that part of the way from one to the other.
    private static func between(_ from: Int32, _ to: Int32, _ part: Double) -> Int32 {
        var result: Int32 = 0
        for shift in [Int32(16), 8, 0] {
            let a = Double(from >> shift & 0xFF)
            let b = Double(to >> shift & 0xFF)
            result = result << 8 | Int32((a + part*(b - a) + 0.5).rounded(.down))
        }
        return result
    }

    @inline(never)
    private func gradientFill(_ f: SVGGradientFill?) -> SVGGradientFill? {
        guard let f = f else {
            return nil
        }
        let copied = f.copy()
        copied.color = color(f.color)
        if let g = f.gradient {
            let recolored = gradient(g)
            copied.gradient = recolored
            let pieces = (f.span.1 - f.span.0)*Double(recolored.stops.count + 1)
            image.filterWork += Int64(pieces*Double(SVGRecoloring.COST))
            if image.filterWork <= SVGRaster.MAX_WORK {
                copied.shading = recolored.shadingDictionary(f.spanCoords, f.span.0, f.span.1, false)
            }
        }
        return copied
    }

    @inline(never)
    private func pattern(_ f: SVGPatternFill?) -> SVGPatternFill? {
        guard let f = f else {
            return nil
        }
        let copied = SVGPatternFill(f.pattern, f.cell, f.matrix)
        if let tile = f.tile {
            copied.tile = tiles[ObjectIdentifier(tile)]
            if copied.tile == nil {
                copied.tile = SVGTile(paths(tile.paths), tile.matrix)
                tiles[ObjectIdentifier(tile)] = copied.tile
            }
        }
        return copied
    }

    // Returns the picture in the new colors: a JPEG through a function, and another
    // with its pixels, or the colors of its palette, changed. A CMYK JPEG, and data
    // that cannot be read, stay as they are.
    @inline(never)
    func picture(_ data: SVGPictureData) -> SVGPictureData {
        if let made = pictures[data] {
            return made
        }
        let source = data.image
        spend((source.imageType == ImageType.JPG) ? source.data.count : source.pixelWidth*source.pixelHeight,
                SVGRecoloring.PICTURE_COST)
        if image.filterWork > SVGRaster.MAX_WORK {
            return data
        }
        let made = recolored(data.image).map { SVGPictureData($0) } ?? data
        pictures[data] = made
        return made
    }

    private func recolored(_ data: ImageData) -> ImageData? {
        var copied = data
        if data.colorSpace == "DeviceCMYK" {
            return nil
        }
        if let palette = data.palette {
            var colors = [UInt8]()
            for i in stride(from: 0, to: palette.count - 2, by: 3) {
                append(Int32(palette[i]) << 16 | Int32(palette[i + 1]) << 8 | Int32(palette[i + 2]), &colors)
            }
            copied.palette = colors
        } else if data.colorSpace == "DeviceGray" && data.bitsPerComponent <= 8 {
            let levels = 1 << data.bitsPerComponent
            var colors = [UInt8]()
            for i in 0..<levels {
                append(Int32(i*255 / (levels - 1)) * 0x010101, &colors)
            }
            copied.palette = colors
            copied.colorSpace = "DeviceRGB"
        } else if data.imageType == ImageType.JPG {
            copied.recolor = samples()
        } else {
            guard let pixels = pixels(data, &copied) else {
                return nil
            }
            copied.data = SVGRaster.deflated(pixels)
            copied.colorSpace = "DeviceRGB"
            copied.bitsPerComponent = 8
            copied.colorKeyMask = nil
            copied.decodeColors = 0
        }
        return copied
    }

    // Appends the red, the green and the blue of the color in the new colors.
    private func append(_ color: Int32, _ to: inout [UInt8]) {
        let c = self.color(color)
        to.append(UInt8(truncatingIfNeeded: c >> 16))
        to.append(UInt8(truncatingIfNeeded: c >> 8))
        to.append(UInt8(truncatingIfNeeded: c))
    }

    // Returns the samples of the function that recolors a JPEG, compressed.
    private func samples() -> [UInt8] {
        let grid = SVGRecoloring.GRID
        spend(grid*grid*grid*steps.count, 8)
        var samples = [UInt8]()
        samples.reserveCapacity(3*grid*grid*grid)
        let last = grid - 1
        let levels = (0..<grid).map { (i: Int) -> Int32 in
            let level: Int = (i*255 + last/2) / last
            return Int32(level)
        }
        for blue in levels {        // The red varies the fastest
            for green in levels {
                for red in levels {
                    append(red << 16 | green << 8 | blue, &samples)
                }
            }
        }
        return SVGRaster.deflated(samples)
    }

    // Returns the pixels of a PNG of 16 bits, or of red, green and blue, of a
    // BMP or of a WebP, in the new colors, and gives the copy the alpha of its transparent color,
    // or returns nil for data that cannot be read.
    func pixels(_ data: ImageData, _ copied: inout ImageData) -> [UInt8]? {
        let w = data.pixelWidth
        let h = data.pixelHeight
        image.filterWork += Int64(w)*Int64(h)*8*Int64(steps.count)
        if image.filterWork > SVGRaster.MAX_WORK {
            return nil
        }
        let colors = (data.colorSpace == "DeviceGray") ? 1 : 3
        let size = data.bitsPerComponent / 8
        let row = w*colors*size
        let filtered = (data.decodeColors != 0) ? 1 : 0     // The filter type of each row of a PNG
        guard var samples = try? inflateExact(data.data, h*(row + filtered)).0,
                samples.count == h*(row + filtered) else {
            return nil
        }
        if filtered != 0 {
            samples = applyPredictor(samples, 15, colors, data.bitsPerComponent, w)
            if samples.count != h*row {
                return nil
            }
        }
        if let mask = data.colorKeyMask {
            copied.alpha = SVGRaster.deflated(SVGRecoloring.alpha(samples, w*h, colors, size, mask))
        }
        var pixels = [UInt8](repeating: 0, count: 3*w*h)
        // The colors made last, as most pixels are of a color of one near them
        var known = [Int32](repeating: -1, count: 4096)
        var made = [Int32](repeating: 0, count: 4096)
        var at = 0
        for i in 0..<w*h {
            var c = Int32(samples[at])
            if colors == 3 {
                c = c << 16 | Int32(samples[at + size]) << 8 | Int32(samples[at + 2*size])
            } else {
                c *= 0x010101
            }
            at += colors*size
            let slot = Int((c ^ c >> 9) & 4095)
            if known[slot] != c {
                known[slot] = c
                made[slot] = color(c)
            }
            let to = made[slot]
            pixels[3*i] = UInt8(truncatingIfNeeded: to >> 16)
            pixels[3*i + 1] = UInt8(truncatingIfNeeded: to >> 8)
            pixels[3*i + 2] = UInt8(truncatingIfNeeded: to)
        }
        return pixels
    }

    // Returns the alpha of the pixels: none where all the samples are those of the
    // transparent color.
    private static func alpha(_ samples: [UInt8], _ count: Int, _ colors: Int, _ size: Int,
            _ mask: [Int]) -> [UInt8] {
        var alpha = [UInt8](repeating: 0, count: count)
        var at = 0
        for i in 0..<count {
            for k in 0..<colors {
                var sample = Int(samples[at])
                if size == 2 {
                    sample = sample << 8 | Int(samples[at + 1])
                }
                if sample != mask[2*k] {
                    alpha[i] = 255
                }
                at += size
            }
        }
        return alpha
    }
}

extension SVGImage {
    // Returns the recoloring of the steps, the same for the same ones, or nil for
    // none.
    func recoloring(_ steps: [SVGColorStep]) -> SVGRecoloring? {
        if steps.isEmpty {
            return nil
        }
        // Of no steps, and from there a step at a time
        var made = recolorings ?? SVGRecoloring(self, [])
        recolorings = made
        for step in steps {
            made = made.after(step)
        }
        return made
    }
}   // End of SVGRecolor.swift
