/**
 * SVGText.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// A text element of an SVG file, with its tspan elements: the runs of its
/// characters, each with where it starts, if it says, and what it is drawn
/// with. The runs are placed when the text is drawn, as their widths are
/// those of the font it is drawn with.
class SVGText {
    // The transform from the user space of the text element to the space of
    // the svg element, and after the svg element is drawn at its size, to the
    // space of the image.
    var matrix = SVGState.identity
    var viewport = [0.0, 0.0]   // Of the svg element it is in, in user units, for its gradients
    var runs = [Run]()

    // A tspan with a systemLanguage: an image is read before the language is
    // known, so all the runs are kept as they were read, and the ones drawn are
    // chosen, placed and collapsed when it is drawn.
    var languages = false
    var all: [Run]?
    var box = [PathOp]()        // Two corners of its bounding box, once it is placed
    var curve: SVGTextCurve?    // The textPath being read, or nil
    var places = [Places]()     // Of the elements being read
    var fit: Fit?               // The textLength being read, or nil

    // The lines of a text-decoration.
    static let UNDERLINE = 1
    static let OVERLINE = 2
    static let LINE_THROUGH = 4

    // The baselines of a text, by the font but for the middle ones and the hanging
    // one, which are about where they are in the fonts of a browser.
    static let BASELINE_ALPHABETIC = 0
    static let BASELINE_CENTRAL = 1
    static let BASELINE_HANGING = 2
    static let BASELINE_MIDDLE = 3          // Half of the height of an x
    static let BASELINE_MATHEMATICAL = 4
    static let BASELINE_BOTTOM = 5
    static let BASELINE_TOP = 6

    // What a run counts for as operations, as it is as large as some.
    private static let RUN_COST = 8

    // What a gradient or a pattern of a run counts for: each run has its own.
    private static let PAINT_COST = 50

    // Where a text or a tspan element puts its characters, those in the elements in
    // it among them: its x, y, dx, dy and rotate, one value for each character (SVG
    // 1.1 section 10.5). The last rotate is that of the rest.
    final class Places {
        let at: [[Double]]
        var rotate = [Double]()
        var count = 0           // The characters placed so far

        init(_ at: [[Double]]) {
            self.at = at
        }
    }

    // The textLength of an element, which its characters are spread or stretched to.
    final class Fit {
        let length: Double
        let glyphs: Bool        // The lengthAdjust: the glyphs are stretched too
        let outer: Fit?         // That of an element around it, or nil

        init(_ length: Double, _ glyphs: Bool, _ outer: Fit?) {
            self.length = length
            self.glyphs = glyphs
            self.outer = outer
        }
    }

    // The runs that a textLength is of, and whether they are fitted to it.
    private final class Fitted {
        let fit: Fit
        let first: Int
        var end: Int
        var depth = 0
        var fitted = false

        init(_ fit: Fit, _ first: Int) {
            self.fit = fit
            self.first = first
            end = first
            var around = fit.outer
            while let next = around {
                depth += 1
                around = next.outer
            }
        }
    }

    // A text-decoration of a run: its lines, in the paint of the run, or in the
    // color of the element around it that has them.
    struct Line {
        var kinds: Int          // SVGText.UNDERLINE and the like
        var own = false
        var fill: Int32
        var alpha: Float

        init(kinds: Int, fill: Int32, alpha: Float) {
            self.kinds = kinds
            self.fill = fill
            self.alpha = alpha
        }
    }

    // The characters of a text or a tspan element between the elements in it.
    final class Run {
        var text = ""
        var x = Double.nan          // Where the run starts, if it says: a new chunk
        var y = Double.nan
        var dx = 0.0                // How far it moves from where the run before it ends
        var dy = 0.0
        var fontSize: Float = 0.0
        var weight = 400            // The font-weight, 400 normal and 700 bold
        var italic = false
        var family = BundledFonts.SANS  // BundledFonts.SANS, SERIF or MONO
        var anchor = 0              // 0 start, 1 middle, 2 end
        var baseline = SVGText.BASELINE_ALPHABETIC
        var shift = 0.0             // The baseline-shift, upwards
        var letterSpacing = 0.0
        var wordSpacing = 0.0
        var turn = 0.0              // The rotate of its characters, in degrees
        var keepsSpaces = false     // Its white space is not collapsed
        var places = [Places]()     // Of its element and those around it, the closest last
        var fit: Fit?               // The textLength of the closest of them that has one, or nil
        var lines = [Line]()        // Its text-decoration
        var fill: Int32 = 0
        var stroke: Int32 = 0
        var fillAlpha: Float = 0.0
        var strokeAlpha: Float = 0.0
        var strokeWidth: Float = 0.0    // In the user space of the text element
        var fillGradient: SVGGradient?      // The gradient the fill is, or nil
        var strokeGradient: SVGGradient?    // The gradient the stroke is, or nil
        var fillPattern: SVGPatternFill?    // The same of a pattern, without where its tiles are
        var strokePattern: SVGPatternFill?
        var strokeFirst = false
        var lineJoin = JoinStyle.MITER
        var miterLimit: Float = 4.0
        var invisible = false           // It keeps its place in the text, and a clip path leaves it out
        var choices: [Choice]?          // Those of its element, and of the text
        var read = ""                   // The text as read, of a text with languages

        // Where the run is placed: its start, on its baseline, and its width.
        var px: Float = 0.0
        var py: Float = 0.0
        var width: Float = 0.0
        var font: Font?

        // How far apart its characters are, besides their widths, and how much
        // wider than they are, as its spacing and its textLength ask
        var spacing = 0.0
        var stretch = 1.0

        // Of the characters in a textPath: its path, where px and py are along it
        // and off it
        var curve: SVGTextCurve?
        // The characters placed one by one, on a path, turned or spaced, once they
        // are placed, or nil
        var letters: [SVGLetter]?

        // Returns a copy of the run, placed as it is.
        func copy() -> Run {
            let copy = Run()
            copy.text = text
            copy.x = x
            copy.y = y
            copy.dx = dx
            copy.dy = dy
            copy.fontSize = fontSize
            copy.weight = weight
            copy.italic = italic
            copy.family = family
            copy.anchor = anchor
            copy.baseline = baseline
            copy.shift = shift
            copy.letterSpacing = letterSpacing
            copy.wordSpacing = wordSpacing
            copy.turn = turn
            copy.keepsSpaces = keepsSpaces
            copy.places = places
            copy.fit = fit
            copy.lines = lines
            copy.fill = fill
            copy.stroke = stroke
            copy.fillAlpha = fillAlpha
            copy.strokeAlpha = strokeAlpha
            copy.strokeWidth = strokeWidth
            copy.fillGradient = fillGradient
            copy.strokeGradient = strokeGradient
            copy.fillPattern = fillPattern
            copy.strokePattern = strokePattern
            copy.strokeFirst = strokeFirst
            copy.lineJoin = lineJoin
            copy.miterLimit = miterLimit
            copy.invisible = invisible
            copy.choices = choices
            copy.read = read
            copy.px = px
            copy.py = py
            copy.width = width
            copy.font = font
            copy.spacing = spacing
            copy.stretch = stretch
            copy.curve = curve
            copy.letters = letters
            return copy
        }

        // Returns true when the run has glyphs for a clip path to clip with.
        func clips() -> Bool {
            return !text.isEmpty && fontSize > 0.0 && !invisible
        }
    }

    // Returns a copy of the text of other runs, those drawn and all of them.
    func copy(_ runs: [Run], _ all: [Run]?) -> SVGText {
        let copy = SVGText()
        copy.matrix = matrix
        copy.viewport = viewport
        copy.runs = runs
        copy.languages = languages
        copy.all = all
        copy.box = box
        return copy
    }

    // Returns true when the text has glyphs for a clip path to clip with.
    func clips() -> Bool {
        return runs.contains { $0.clips() }
    }

    // Returns what a clip path writes for the text, as operations.
    func operations() -> Int {
        return runs.reduce(0) { $0 + 1 + $1.text.unicodeScalars.count }
    }

    // Keeps the runs as they were read, for choose.
    func keepRuns() {
        all = runs
        for run in runs {
            run.read = run.text
        }
    }

    // Makes the runs those of the language chosen, each where the moves of the
    // elements chosen put it, and white space collapsed among them alone.
    func choose() {
        guard let all = all else {
            return
        }
        runs = all.filter { SVGPath.areChosen($0.choices) }
        for run in runs {
            run.text = run.read
        }
        collapseSpaces()
        _ = spread()
    }

    // Gives the characters the places of the elements they are in: a run is
    // divided where a character has one, or a rotate, of its own. A character takes
    // each of x, y, dx and dy from the element closest to it that has it, and a mark
    // stays with its letter. Returns about how much it made, as operations.
    func spread() -> Int {
        for run in runs {
            for places in run.places {
                places.count = 0
            }
        }
        var made = 0
        var parts = [Run]()
        parts.reserveCapacity(runs.count)
        for run in runs {
            var part = run.copy()
            part.x = Double.nan
            part.y = Double.nan
            part.dx = 0.0
            part.dy = 0.0
            part.turn = 0.0
            parts.append(part)
            var cost = SVGText.RUN_COST * (1 + run.lines.count)
            if run.fillGradient != nil || run.fillPattern != nil {
                cost += SVGText.PAINT_COST
            }
            if run.strokeGradient != nil || run.strokePattern != nil {
                cost += SVGText.PAINT_COST
            }
            let scalars = run.text.unicodeScalars
            if run.curve != nil {       // Whose letters have their lines each
                made += SVGText.RUN_COST * run.lines.count * scalars.count
            }
            var start = scalars.startIndex
            for i in scalars.indices {
                let c = scalars[i]
                var at = [Double.nan, Double.nan, 0.0, 0.0]
                var turn = 0.0
                var more = false
                for places in run.places {
                    for k in 0..<4 where places.count < places.at[k].count {
                        more = true
                        let value = places.at[k][places.count]
                        if !value.isNaN {
                            at[k] = value
                        }
                    }
                    if !places.rotate.isEmpty {
                        more = true
                        turn = places.rotate[min(places.count, places.rotate.count - 1)]
                    }
                    places.count += 1
                }
                if !more && part.turn == 0.0 {
                    break       // None of the characters after it has either
                }
                if i > start && SVGText.isAttached(c) {
                    continue
                }
                if i > scalars.startIndex {
                    if at[0].isNaN && at[1].isNaN && at[2] == 0.0 && at[3] == 0.0
                            && turn == 0.0 && part.turn == 0.0 {
                        continue
                    }
                    part.text = String(scalars[start..<i])
                    part = run.copy()
                    start = i
                    parts.append(part)
                    made += cost
                }
                part.x = at[0]
                part.y = at[1]
                part.dx = at[2]
                part.dy = at[3]
                part.turn = turn
            }
            part.text = String(scalars[start...])
        }
        runs = parts
        return made
    }

    // Returns true when parts of the text are over each other: a fill and a
    // stroke, or a line and the letters.
    func overlaps() -> Bool {
        return runs.contains { run in
            return !run.lines.isEmpty || run.letterSpacing < 0.0
                    || run.fill != Color.transparent && run.stroke != Color.transparent
        }
    }

    // Returns the text with its white space as spaces.
    private static func withSpaces(_ text: String) -> String {
        var buf = String.UnicodeScalarView()
        var before: Unicode.Scalar = " "
        for ch in text.unicodeScalars {
            if ch == "\n" && before == "\r" {
                // A line ends in both: they are one space
            } else if ch == "\n" || ch == "\r" || ch == "\t" {
                buf.append(" ")
            } else {
                buf.append(ch)
            }
            before = ch
        }
        return String(buf)
    }

    // Collapses the white space of the runs as a browser does: a newline or a
    // tab is a space, spaces one after the other are one, and the text has
    // none at its start and at its end.
    func collapseSpaces() {
        var space = true    // A space before the text: one at its start is left out
        for run in runs {
            if run.keepsSpaces {        // As xml:space="preserve" asks
                run.text = SVGText.withSpaces(run.text)
                if !run.text.isEmpty {
                    space = SVGState.hasSuffix(run.text, " ")
                }
                continue
            }
            var buf = String.UnicodeScalarView()
            for ch in run.text.unicodeScalars {
                if ch == "\n" || ch == "\r" || ch == "\t" || ch == " " {
                    if !space {
                        buf.append(" ")
                    }
                    space = true
                } else {
                    buf.append(ch)
                    space = false
                }
            }
            run.text = String(buf)
        }
        for run in runs.reversed() {
            if SVGState.hasSuffix(run.text, " ") && !run.keepsSpaces {
                run.text = SVGState.string(run.text.unicodeScalars.dropLast())
                break
            }
            if !run.text.isEmpty {
                break
            }
        }
    }

    // Places the runs, in the user space of the text element, in the fonts
    // they are given: each where it says or after the run before it, and each
    // chunk, the runs from one that says where it starts to the next, moved
    // by its width as its text-anchor asks. A textPath is a chunk too, whose x is
    // along its path, whose dy is off it, and whose y is none; the text after it
    // goes on from the end of the path.
    func place() {
        measure()
        var x = 0.0
        var y = 0.0
        var chunk = 0       // The first run of the chunk
        var drawn = false   // A run before has characters
        var down = 0.0      // How far dy moved the text before the first of them
        var curve: SVGTextCurve?
        for (i, run) in runs.enumerated() {
            if i == 0 || !run.x.isNaN || !run.y.isNaN && run.curve == nil || run.curve !== curve {
                anchor(chunk, i)
                chunk = i
            }
            if run.curve !== curve {
                if let next = run.curve {
                    y = down
                    if drawn {
                        x = 0.0
                        y = 0.0
                    }
                    x += next.start
                } else {
                    x = curve!.curve.endX
                    y = curve!.curve.endY
                }
                curve = run.curve
            }
            if !run.x.isNaN {
                x = run.x
                if let curve = curve {
                    x += curve.start
                }
            }
            if !run.y.isNaN && curve == nil {
                y = run.y
            }
            down += run.dy
            drawn = drawn || !run.text.isEmpty
            x += run.dx
            y += run.dy
            run.px = Float(x)
            run.py = Float(y) + run.baselineOffset() - Float(run.shift)
            x += Double(run.width)
        }
        anchor(chunk, runs.count)
        for run in runs {
            if run.curve != nil || run.turn != 0.0 || run.isSpaced() {
                run.placeLetters()
            }
        }
        box = bounds()
    }

    // Measures the runs in their fonts, with the spacing of their characters, and
    // spreads or stretches those of an element with a textLength to it, those of an
    // element in another first.
    private func measure() {
        var fits = [Fitted]()
        var all = [ObjectIdentifier: Fitted]()
        for (i, run) in runs.enumerated() {
            run.letters = nil
            run.spacing = run.letterSpacing
            run.stretch = 1.0
            run.width = run.measured()
            var next = run.fit
            while let fit = next {
                let id = ObjectIdentifier(fit)
                if all[id] == nil {
                    let of = Fitted(fit, i)
                    all[id] = of
                    fits.append(of)
                }
                all[id]!.end = i + 1
                next = fit.outer
            }
        }
        // The deepest first, those as deep in their order
        let order = fits.indices.sorted { (fits[$1].depth, $0) < (fits[$0].depth, $1) }
        for i in order {
            fitRuns(fits[i], all)
        }
    }

    // Fits the runs of an element with a textLength to it: n characters have n - 1
    // spaces between them, those of an element in it that are fitted to a length of
    // their own being one. One whose characters start again at an x of their own is
    // left as it is.
    private func fitRuns(_ of: Fitted, _ all: [ObjectIdentifier: Fitted]) {
        let fit = of.fit
        // The end of the runs from k that are one, and whether they are fitted
        func unit(_ k: Int) -> (Int, Bool) {
            var end = k + 1
            var fitted = false
            var next = runs[k].fit
            while let inner = next, inner !== fit {
                if let within = all[ObjectIdentifier(inner)], within.fitted {
                    end = within.end
                    fitted = true
                }
                next = inner.outer
            }
            return (end, fitted)
        }
        var length = 0.0
        var count = 0
        var last = -1       // The last run with a text
        var k = of.first
        while k < of.end {
            let (end, fitted) = unit(k)
            var drawn = false
            while k < end {
                let run = runs[k]
                k += 1
                if run.text.isEmpty {
                    continue
                }
                if last >= 0 {
                    if !run.x.isNaN || !run.y.isNaN {
                        return
                    }
                    length += run.dx
                }
                length += Double(run.width)
                if !fitted {
                    count += SVGText.clusters(run.drawn()).count
                }
                drawn = true
                last = k - 1
            }
            if fitted && drawn {
                count += 1
            }
        }
        if count == 0 || !(length > 0.0) || !fit.glyphs && count == 1 {
            return
        }
        of.fitted = true
        let stretch = fit.length / length
        let extra = (fit.length - length) / Double(count - 1)
        k = of.first
        while k <= last {
            let (end, fitted) = unit(k)
            if fitted {     // It keeps its length, and what is after it is moved
                var width = 0.0
                var final = -1
                while k < end {
                    if !runs[k].text.isEmpty {
                        width += Double(runs[k].width)
                        final = k
                    }
                    k += 1
                }
                if final >= 0 && fit.glyphs {
                    runs[final].width += Float(width * (stretch - 1.0))
                } else if final >= 0 && final != last {
                    runs[final].width += Float(extra)
                }
                continue
            }
            let run = runs[k]
            if fit.glyphs {
                run.stretch = stretch
                run.width = Float(Double(run.width) * stretch)
            } else {
                run.spacing += extra
                run.width = run.measured()
                if k == last {
                    run.width -= Float(extra)
                }
            }
            k += 1
        }
    }

    // Moves the runs of a chunk by its width as the text-anchor of its first
    // run with text asks: the spaces before a tspan collapse to nothing.
    func anchor(_ from: Int, _ to: Int) {
        if from >= to {
            return
        }
        // Of a width or not, as of a font-size of 0
        let anchor = runs[from..<to].first { !$0.text.isEmpty }?.anchor ?? runs[from].anchor
        var moved = false       // With a dx after the first characters
        var first = true
        var start = 0.0
        var left = 0.0
        var right = 0.0
        for run in runs[from..<to] where !run.text.isEmpty {
            let x = Double(run.px)
            if first {
                start = x
                left = x
                right = x
            } else if run.dx != 0.0 {
                moved = true
            }
            first = false
            left = SVGState.goMin(left, x)
            right = SVGState.goMax(right, x + Double(run.width))
        }
        if moved {
            var shift = start - left
            if anchor == 1 {
                shift = start - (left + right)/2.0
            } else if anchor == 2 {
                shift = start - right
            }
            for run in runs[from..<to] {
                run.px += Float(shift)
            }
            return
        }
        if anchor == 0 {
            return
        }
        var width: Float = 0.0
        for run in runs[from..<to] {
            width += run.width
        }
        let shift = (anchor == 1) ? -width / 2.0 : -width
        for run in runs[from..<to] {
            run.px += shift
        }
    }

    // Returns how a run of the text is drawn in the gradient: the color and the
    // alpha, those given unless the gradient is one color, and the gradient
    // itself, or nil when it is one color or cannot be drawn. The bounding box
    // of a gradient in objectBoundingBox units is that of the whole text
    // element, from the ascent to the descent of its fonts, once its runs are
    // placed. spent is as in fill.
    func gradient(_ g: SVGGradient, _ color: Int32, _ alpha: Float, _ reach: Double,
            _ spent: inout Int) -> (Int32, Float, SVGGradientFill?) {
        let state = SVGState()
        state.matrix = matrix
        state.viewport = viewport
        guard let f = g.fill(state, nil, box, reach, &spent) else {
            return (color, alpha, nil)
        }
        let faded = Float(Double(alpha) * f.alpha)
        if f.solid {
            return (f.color, faded, nil)
        }
        return (color, faded, f)
    }

    // Returns how a run of the text is drawn in the pattern of it, or nil when it
    // cannot be. The bounding box is as for a gradient.
    func pattern(_ f: SVGPatternFill) -> SVGPatternFill? {
        guard let fill = f.pattern.fill(matrix, viewport, box) else {
            return nil
        }
        fill.tile = f.tile
        return fill
    }

    // Returns two corners of the bounding box of the text, once its runs are
    // placed.
    private func bounds() -> [PathOp] {
        var first = true
        var x0: Float = 0.0
        var y0: Float = 0.0
        var x1: Float = 0.0
        var y1: Float = 0.0
        for run in runs {
            if run.text.isEmpty || !(run.fontSize > 0.0) {
                continue
            }
            for (x, y) in run.corners(run.font!.getAscent(run.fontSize), run.font!.getDescent(run.fontSize)) {
                if first || x < x0 {
                    x0 = x
                }
                if first || y < y0 {
                    y0 = y
                }
                if first || x > x1 {
                    x1 = x
                }
                if first || y > y1 {
                    y1 = y
                }
                first = false
            }
        }
        return [PathOp("M", x0, y0), PathOp("L", x1, y1)]
    }
}

extension SVGText.Run {
    // Returns true when the characters are not as far apart as in the font.
    func isSpaced() -> Bool {
        return spacing != 0.0 || wordSpacing != 0.0 || stretch != 1.0
    }

    // Returns the width of the run, with the spacing of its characters.
    func measured() -> Float {
        if !isSpaced() {
            return font!.stringWidth(fontSize, drawn())
        }
        var width = 0.0
        let clusters = SVGText.clusters(drawn())
        for i in clusters.indices {
            width += spaced(clusters, i)
        }
        return Float(width)
    }

    // Returns how far the next of the characters is from one of them, with the
    // spacing.
    func spaced(_ clusters: [String], _ i: Int) -> Double {
        var distance = Double(advance(clusters, i)) + spacing
        if SVGState.equal(clusters[i], " ") || SVGState.equal(clusters[i], "\u{00A0}") {
            distance += wordSpacing
        }
        return distance * stretch
    }

    // Returns how far below its baseline the run is drawn.
    func baselineOffset() -> Float {
        switch baseline {
        case SVGText.BASELINE_CENTRAL:
            return 0.35 * fontSize
        case SVGText.BASELINE_HANGING:
            return 0.8 * fontSize
        case SVGText.BASELINE_MIDDLE:
            return 0.26 * fontSize
        case SVGText.BASELINE_MATHEMATICAL:
            return 0.5 * fontSize
        case SVGText.BASELINE_BOTTOM:
            return -font!.getDescent(fontSize)
        case SVGText.BASELINE_TOP:
            return font!.getAscent(fontSize)
        default:
            return 0.0
        }
    }

    // Returns a line of the text-decoration of the run, one of the kinds, as a path
    // in the space of the text, along the run or under each of its letters on a
    // path. It is where a browser has it, and as thick.
    private func decoration(_ kind: Int) -> [PathOp] {
        let thickness = fontSize / 10.0
        var middle = thickness      // Below the baseline by half of the line
        if kind == SVGText.OVERLINE {
            middle = thickness / -2.0 - font!.getAscent(fontSize)
        } else if kind == SVGText.LINE_THROUGH {
            middle = font!.getAscent(fontSize) / -3.0
        }
        let above = thickness/2.0 - middle
        let below = thickness/2.0 + middle
        var b = SVGBuilder()
        func quad(_ m: [Double], _ width: Float) {
            let corners = [(0.0, -above), (width, -above), (width, below), (0.0, below)]
            for (i, corner) in corners.enumerated() {
                let (x, y) = SVGReader.transform(m, corner.0, corner.1)
                if i == 0 {
                    b.moveTo(Double(x), Double(y))
                } else {
                    b.lineTo(Double(x), Double(y))
                }
            }
            b.closePath()
        }
        if curve == nil {
            quad([1.0, 0.0, 0.0, 1.0, Double(px), Double(py)], width)
            return b.operations
        }
        for letter in letters ?? [] {
            quad(letter.matrix, letter.width)
        }
        return b.operations
    }

    // Returns the lines of the text-decoration that are of the kinds, in the space
    // of the text.
    func linesOf(_ line: SVGText.Line, _ kinds: Int) -> [PathOp] {
        var operations = [PathOp]()
        for kind in [SVGText.UNDERLINE, SVGText.OVERLINE, SVGText.LINE_THROUGH] {
            if line.kinds & kinds & kind != 0 {
                operations.append(contentsOf: decoration(kind))
            }
        }
        return operations
    }

    // Returns the lines that are in the paint of the run.
    func ownLines() -> [PathOp] {
        var operations = [PathOp]()
        for line in lines where line.own {
            operations.append(contentsOf: linesOf(line, line.kinds))
        }
        return operations
    }

    // Returns the characters of the run as its font draws them: a core font, which
    // has no minus sign, draws the hyphen-minus for it, as the numbers of a chart
    // are written with it.
    func drawn() -> String {
        if !font!.isCoreFont {
            return text
        }
        return SVGState.string(text.unicodeScalars.map { $0 == "\u{2212}" ? "-" : $0 })
    }
}   // End of SVGText.swift
