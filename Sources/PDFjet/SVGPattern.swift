/**
 * SVGPattern.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// A pattern as its element and the patterns its href names give it: the
/// element whose children are drawn, and where its tiles are.
final class SVGPattern {
    /// The least width and height of a tile that is drawn, in points: a page of
    /// smaller ones would have a viewer draw hundreds of millions.
    static let MIN_TILE = 0.0999999999      // Not 0.1, which the last bit of a sine would decide on

    var node: PDFjetXMLNode?    // While the file is read
    var userSpace = false       // patternUnits="userSpaceOnUse"
    var fontSize: Float = 0.0   // Of the pattern element, when its x, y, width or height is in its units
    var contentInBox = false    // patternContentUnits="objectBoundingBox"
    var x = ""
    var y = ""
    var width = ""
    var height = ""
    var transform = SVGState.identity
    var origin = ""             // Its transform-origin, or ""
    var viewBox: [Double]?
    var aspect = ""

    /// Returns how the shape of the operations, in the user space of the matrix,
    /// is filled with the pattern, without its tile, or nil when it is not: for
    /// tiles of no size, a shape of no width or height for tiles in its bounding
    /// box, or a transform that flattens it.
    @inline(never)
    func fill(_ matrix: [Double], _ viewport: [Double], _ operations: [PathOp]) -> SVGPatternFill? {
        var bx = 0.0
        var by = 0.0
        var bw = 0.0
        var bh = 0.0
        if !userSpace || contentInBox && viewBox == nil {
            guard let (x0, y0, x1, y1) = SVGGradient.bounds(operations), x1 - x0 > 0.0, y1 - y0 > 0.0 else {
                return nil
            }
            bx = x0
            by = y0
            bw = x1 - x0
            bh = y1 - y0
        }
        var x: Double
        var y: Double
        var w: Double
        var h: Double
        if userSpace {
            x = SVGReader.viewportLength(self.x, viewport[0], 0.0, fontSize)
            y = SVGReader.viewportLength(self.y, viewport[1], 0.0, fontSize)
            w = SVGReader.viewportLength(width, viewport[0], 0.0, fontSize)
            h = SVGReader.viewportLength(height, viewport[1], 0.0, fontSize)
        } else {
            x = SVGGradient.fraction(self.x, 0.0)*bw
            x = bx + x
            y = SVGGradient.fraction(self.y, 0.0)*bh
            y = by + y
            w = SVGGradient.fraction(width, 0.0)*bw
            h = SVGGradient.fraction(height, 0.0)*bh
        }
        if !(w > 0.0 && h > 0.0) {
            return nil
        }
        // The content starts at the corner of the tile, whatever its x and y
        var transform = self.transform
        if !origin.isEmpty {
            let moved = SVGState()
            moved.viewport = viewport
            moved.transform = transform
            moved.origin = origin
            transform = moved.transformed()
        }
        var m = SVGState.multiply(SVGState.multiply(matrix, transform), [1.0, 0.0, 0.0, 1.0, x, y])
        var cell = [0.0, 0.0, w, h]
        if let box = viewBox {
            if !(box[2] > 0.0 && box[3] > 0.0) {
                return nil
            }
            let fit = SVGReader.fit(box, w, h, aspect)
            let sx = fit[0]
            let sy = fit[1]
            m = SVGState.multiply(m, [sx, 0.0, 0.0, sy, fit[2] - box[0]*sx, fit[3] - box[1]*sy])
            cell = [box[0] - fit[2]/sx, box[1] - fit[3]/sy, w / sx, h / sy]
        } else if contentInBox {
            m = SVGState.multiply(m, [bw, 0.0, 0.0, bh, 0.0, 0.0])
            cell = [0.0, 0.0, w / bw, h / bh]
        }
        let f = SVGPatternFill(self, cell, m)
        let scale = f.scale()
        return (scale > 1e-9 && scale < 1e9) ? f : nil
    }
}

/// What a pattern draws in a tile, read once for all the shapes it fills at
/// about the same scale, and the matrix from its user space to that of the
/// paths, which only scales and moves.
final class SVGTile {
    /// What the paths of a tile depend on.
    struct Key: Hashable {
        let node: ObjectIdentifier
        let scale: Double
        let viewport: [Double]
    }

    let paths: [SVGPath]
    var matrix: [Double]

    init(_ paths: [SVGPath], _ matrix: [Double]) {
        self.paths = paths
        self.matrix = matrix
    }
}

/// What a shape is filled or stroked with by a pattern: the tile, where it is in
/// the user space of its content, its x, y, width and height, and the matrix
/// from that space to the image.
final class SVGPatternFill {
    let pattern: SVGPattern
    var tile: SVGTile?
    let cell: [Double]
    var matrix: [Double]
    var mean: (color: Int32, alpha: Double)?    // Of what a tile draws, once a filter needs it
    var unread = false      // There is a picture in it, whose colors are not read

    init(_ pattern: SVGPattern, _ cell: [Double], _ matrix: [Double]) {
        self.pattern = pattern
        self.cell = cell
        self.matrix = matrix
    }

    /// Returns how much larger the content is in the image than in its user
    /// space.
    func scale() -> Double {
        return abs(matrix[0]*matrix[3] - matrix[1]*matrix[2]).squareRoot()
    }
}

extension SVGReader {
    /// Reads the patterns of the file, by the bytes of their ids: each with the
    /// attributes it does not have, and the children when it has none, of the
    /// patterns its href names, up to ten of them, which may go round in a
    /// circle. A pattern of no children is none, and is left out.
    func readPatterns() throws -> [[UInt8]: SVGPattern] {
        var patterns = [[UInt8]: SVGPattern]()
        var transforms = [ObjectIdentifier: [Double]?]()
        var boxes = [ObjectIdentifier: [Double]?]()
        var links = SVGLinks()
        for (id, node) in ids where node.getLocalName() == "pattern" {
            let p = SVGPattern()
            var given = [String: String]()
            var haveTransform = false
            var haveBox = false
            var chain: PDFjetXMLNode? = node
            var i = 0
            while i < 10, let element = chain, element.getLocalName() == "pattern" {
                let link = links.of(element, ids)
                for name in ["x", "y", "width", "height", "patternUnits", "patternContentUnits",
                        "preserveAspectRatio"] where given[name] == nil {
                    given[name] = link.values[name].map(SVGReader.short)
                }
                if !haveTransform, let value = link.values["patternTransform"],
                        let transform = SVGReader.transform(of: element, value, &transforms) {
                    p.transform = transform
                    haveTransform = true
                }
                if !haveBox, let value = link.values["viewBox"] {
                    if boxes[ObjectIdentifier(element)] == nil {
                        let numbers = SVGState.parseNumbers(value)
                        boxes[ObjectIdentifier(element)] = .some((numbers?.count == 4) ? numbers : nil)
                    }
                    p.viewBox = boxes[ObjectIdentifier(element)]!
                    haveBox = true
                }
                if p.node == nil && !element.getChildren().isEmpty {
                    p.node = element
                }
                chain = link.next
                i += 1
            }
            if p.node == nil {
                continue
            }
            p.x = given["x"] ?? ""
            p.y = given["y"] ?? ""
            p.width = given["width"] ?? ""
            p.height = given["height"] ?? ""
            p.fontSize = try fontSizeOf(node, [p.x, p.y, p.width, p.height])
            p.userSpace = SVGState.trimSpace(given["patternUnits"] ?? "") == "userSpaceOnUse"
            p.contentInBox = SVGState.trimSpace(given["patternContentUnits"] ?? "") == "objectBoundingBox"
            p.aspect = given["preserveAspectRatio"] ?? ""
            if p.transform != SVGState.identity {
                p.origin = SVGReader.short(try properties(node, "transform-origin")["transform-origin"] ?? "")
            }
            patterns[id] = p
        }
        return patterns
    }

    /// Returns the transform of a gradient or a pattern element, or nil for none or
    /// for one that is an error, which leaves it to the one it names, read once
    /// however many of them take it by href: N of them that name one of N transforms
    /// were N x N read, 20 s for 416 KB.
    static func transform(of node: PDFjetXMLNode, _ value: String,
            _ read: inout [ObjectIdentifier: [Double]?]) -> [Double]? {
        if let matrix = read[ObjectIdentifier(node)] {
            return matrix
        }
        let matrix = SVGState.trimSpace(value).isEmpty ? nil : SVGState.parseTransform(value, nil)
        read[ObjectIdentifier(node)] = .some(matrix)
        return matrix
    }

    /// Returns the value of an attribute that is a number or a word or two, or ""
    /// for one that is too long to be, which is read for each shape.
    static func short(_ value: String) -> String {
        return (value.utf8.count > 100) ? "" : value
    }

    /// Returns how a shape is filled with the pattern, or nil when it is not
    /// drawn with it, as one that is being drawn is not in itself. What the
    /// pattern draws in a tile is read as large as it is in the image or up to
    /// twice as large: its points are written in hundredths, and one tile is
    /// then that of shapes of about the same size.
    @inline(never)
    func patternFill(_ p: SVGPattern, _ state: SVGState, _ context: SVGContext?,
            _ operations: [PathOp]) throws -> SVGPatternFill? {
        var state = state
        var operations = operations
        if let context = context, let box = context.box {
            state = context.state
            operations = box
        }
        let node = p.node!
        if reusing.contains(ObjectIdentifier(node)) || drawing.contains(ObjectIdentifier(node)) {
            return nil
        }
        guard let f = p.fill(state.matrix, state.viewport, operations) else {
            return nil
        }
        let key = SVGPatternFill.tileKey(f, node, state.viewport)
        if let tile = tileOf[key] {
            f.tile = tile
            return f
        }
        try enterTile(node, state, key)
        let tile = SVGTile(try drawApart(node), [key.scale, 0.0, 0.0, key.scale, 0.0, 0.0])
        image.clipShapes += tile.paths
        image.tiles.append(tile)
        tileOf[key] = tile
        f.tile = tile
        return f
    }

    // Puts the state that the children of the pattern are drawn with on the
    // stack. It is apart from patternFill, which draw calls within itself, for
    // the size of its frame.
    @inline(never)
    private func enterTile(_ node: PDFjetXMLNode, _ state: SVGState, _ key: SVGTile.Key) throws {
        let (base, _) = try stateOf(node, state)
        base.matrix = [key.scale, 0.0, 0.0, key.scale, 0.0, 0.0]
        base.viewport = key.viewport
        base.choices = nil
        stack.append(base)
    }

    /// Returns the state of a mask or a pattern element, which inherits from the
    /// elements it is in, not from the one it is used by, and its attributes.
    /// Such an element is not displayed, and is itself neither moved, faded,
    /// clipped nor masked, as a browser has it.
    @inline(never)
    func stateOf(_ node: PDFjetXMLNode, _ state: SVGState) throws -> (SVGState, [String: String]) {
        let before = rules.setCopied(nil)
        defer { _ = rules.setCopied(before) }
        var base = SVGState()
        base.paints = state.paints
        base.gradients = state.gradients
        base.patterns = state.patterns
        base.choices = state.choices
        base.viewport = state.viewport
        let elements = rules.withAncestors(node)
        try countOperations(elements.count)
        var attributes = [String: String]()
        for element in elements {
            try countAttributes(element)
            var order = [String]()
            attributes = SVGReader.attributes(element, &order)
            base = try elementState(base, element, &attributes, order)
        }
        base.hidden = false
        base.opacity = 1.0
        base.matrix = state.matrix
        return (base, attributes)
    }

    /// Returns what the children of the element draw in the state that is last on
    /// the stack, which it takes off. It is not added to the image.
    func drawApart(_ node: PDFjetXMLNode) throws -> [SVGPath] {
        let copied = rules.setCopied(nil)
        defer { _ = rules.setCopied(copied) }
        let before = image.paths.count
        let outer = blended
        blended = false
        reusing.insert(ObjectIdentifier(node))
        for child in node.getChildren() {
            try draw(child, false)
        }
        reusing.remove(ObjectIdentifier(node))
        stack.removeLast()
        if blended {    // With what is in it alone
            image.isolate(before)
        }
        blended = outer
        let drawn = Array(image.paths[before...])
        image.paths.removeSubrange(before...)
        return drawn
    }
}

extension SVGImage {

    /// Draws a fill or a stroke in the pattern: what paint draws, in a form whose
    /// color is a tiling pattern. What a tile draws is a form too, drawn once
    /// however many shapes have the pattern, each with a tiling of its own.
    func paintPattern(_ f: SVGPatternFill, _ page: Page, _ stroke: Bool, _ paint: () -> Void) {
        guard let place = TilePlace(f, x, y, page), let box = formBox(page) else {
            return
        }
        let content = drawTile(f.tile!, page)
        page.beginForm()
        place.clip(page)
        page.drawForm(content)
        let tiling = page.endTiling(place.bbox, place.steps, place.matrix)
        page.beginForm()
        page.setTiling(tiling, stroke)
        paint()
        page.drawForm(page.endForm(box, ""))
    }

    /// Returns the mean color of what a tile of the pattern draws, or nil when it
    /// draws nothing, or the given color for a tile with a picture, whose colors are
    /// not read.
    @inline(never)
    func meanOf(_ f: SVGPatternFill, _ given: Int32, _ page: Page) -> Int32? {
        let raster = SVGRaster(self, 0, 0, SVGState.identity, scale: 0.0, unit: (0.0, 0.0), outerClips: 0,
                glyphs: SVGRaster.Glyphs())
        let mean = raster.meanOf(f)
        if raster.spent {
            page.pdf.fail(SVGImage.TOO_MANY_FILTERS)
            return nil
        }
        if raster.unread {
            return given
        }
        return mean.alpha > 0.0 ? mean.color : nil
    }

    // Returns the form of what is in the tile.
    private func drawTile(_ tile: SVGTile, _ page: Page) -> PageForm {
        if let content = drawnTiles[ObjectIdentifier(tile)] {
            return content
        }
        let within = inTile
        let outer = outerClips
        inTile = true
        outerClips = 0
        let box = formBox(page)!
        page.beginForm()
        if !page.pdf.isPDFA1() {
            // The opacity of the shape is that of the tiling, not of the tile too
            page.setGraphicsState(GraphicsState())
        }
        drawPaths(switches.isEmpty ? tile.paths : SVGImage.chosen(tile.paths), page)
        let content = page.endForm(box, "")
        inTile = within
        outerClips = outer
        drawnTiles[ObjectIdentifier(tile)] = content
        return content
    }

    // Where the tiles of a pattern are on the page: the bounding box of one, how
    // far it is from the next, and the matrix from its space to the page.
    private struct TilePlace {
        let x: Double
        let y: Double
        let w: Double
        let h: Double
        let bbox: [Float]
        let steps: [Float]
        let matrix: [Float]

        // Returns nil for tiles that are not drawn: of nothing, too small, or of
        // numbers a PDF cannot hold.
        @inline(never)
        init?(_ f: SVGPatternFill, _ imageX: Float, _ imageY: Float, _ page: Page) {
            guard let tile = f.tile, !tile.paths.isEmpty,
                  f.cell[2]*SVGGradient.hypot(f.matrix[0], f.matrix[1]) >= SVGPattern.MIN_TILE,
                  f.cell[3]*SVGGradient.hypot(f.matrix[2], f.matrix[3]) >= SVGPattern.MIN_TILE,
                  let inverse = SVGGradient.inverse(tile.matrix) else {
                return nil
            }
            let m = SVGState.multiply(f.matrix, inverse)
            // The tile is drawn as if it were the image, so its matrix goes from
            // where the image is on the page to there again
            let left = Double(imageX)
            let top = Double(page.height) - Double(imageY)
            let across = left - m[0]*left
            let up = top + m[1]*left
            matrix = [
                Float(m[0]), Float(-m[1]), Float(-m[2]), Float(m[3]),
                Float(across + m[2]*top + m[4]), Float(up - m[3]*top - m[5]),
            ]
            let t = tile.matrix
            x = left + t[0]*f.cell[0] + t[4]
            y = top - (t[3]*(f.cell[1] + f.cell[3]) + t[5])
            w = t[0]*f.cell[2]
            h = t[3]*f.cell[3]
            bbox = [Float(x), Float(y), Float(x + w), Float(y + h)]
            steps = [Float(w), Float(h)]
            if !(matrix + bbox + steps).allSatisfy({ page.canHold($0) }) {
                return nil
            }
        }

        // The bounding box clips a tile, but not every viewer clips one that is
        // turned: what is outside it by more than an edge covered the next tiles.
        func clip(_ page: Page) {
            if matrix[1] == 0.0 && matrix[2] == 0.0 {
                return
            }
            let edge = 0.25
            let left = Float(x - edge)
            let right = Float(x + w + edge)
            let top = Float(Double(page.height) - (y + h + edge))
            let bottom = Float(Double(page.height) - (y - edge))
            page.moveTo(left, top)
            page.lineTo(right, top)
            page.lineTo(right, bottom)
            page.lineTo(left, bottom)
            page.clipPath()
        }
    }
}

extension SVGPatternFill {
    // Returns the key of the tile: what is in it is read at the power of two its
    // scale is under, in the viewport of its content.
    fileprivate static func tileKey(_ f: SVGPatternFill, _ node: PDFjetXMLNode, _ viewport: [Double]) -> SVGTile.Key {
        let size = f.scale()
        var scale = 1.0
        // The last bits of a size differ by the machine, as those of a sine do
        while scale*1.000001 < size {
            scale *= 2.0
        }
        while scale/2.0*1.000001 >= size {
            scale /= 2.0
        }
        var viewport = viewport
        if let box = f.pattern.viewBox {
            viewport = [box[2], box[3]]
        } else if f.pattern.contentInBox {
            viewport = [1.0, 1.0]
        }
        return SVGTile.Key(node: ObjectIdentifier(node), scale: scale, viewport: viewport)
    }
}   // End of SVGPattern.swift
