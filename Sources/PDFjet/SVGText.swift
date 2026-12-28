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
    var moves = [Move]()    // Of the elements read since the last run
    var curve: SVGTextCurve?    // The textPath being read, or nil

    // The x, y, dx and dy of an element of a text, NaN where it has none, in the
    // choices of the element: one that is not chosen does not move the first
    // character after it, whose place stays with the elements around it.
    struct Move {
        let choices: [Choice]?
        let at: [Double]

        // Sets the x, y, dx and dy the move has on those kept for the first
        // character. A character takes each of them from the element closest
        // to it that has it (SVG 1.1 section 10.5): the move of an element
        // inside replaces what it has, and keeps the others.
        func apply(to pending: inout [Double]) {
            for i in 0..<4 where !at[i].isNaN {
                pending[i] = at[i]
            }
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
        var baseline = 0            // 0 alphabetic, 1 middle, 2 hanging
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
        var moves = [Move]()            // Of the elements that start at the run
        var read = ""                   // The text as read, of a text with languages

        // Where the run is placed: its start, on its baseline, and its width.
        var px: Float = 0.0
        var py: Float = 0.0
        var width: Float = 0.0
        var font: Font?

        // Of the characters in a textPath: its path, where px and py are along it
        // and off it, and the letters on it, once they are placed
        var curve: SVGTextCurve?
        var letters = [SVGLetter]()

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
            copy.moves = moves
            copy.read = read
            copy.px = px
            copy.py = py
            copy.width = width
            copy.font = font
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
        copy.moves = moves
        copy.curve = curve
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
        runs = []
        var pending = [Double.nan, Double.nan, 0.0, 0.0]
        for run in all {
            for move in run.moves where SVGPath.areChosen(move.choices) {
                move.apply(to: &pending)
            }
            if !SVGPath.areChosen(run.choices) {
                continue
            }
            run.text = run.read
            run.x = pending[0]
            run.y = pending[1]
            run.dx = pending[2]
            run.dy = pending[3]
            pending = [Double.nan, Double.nan, 0.0, 0.0]
            runs.append(run)
        }
        collapseSpaces()
    }

    // Collapses the white space of the runs as a browser does: a newline or a
    // tab is a space, spaces one after the other are one, and the text has
    // none at its start and at its end.
    func collapseSpaces() {
        var space = true    // A space before the text: one at its start is left out
        for run in runs {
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
            if SVGState.hasSuffix(run.text, " ") {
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
            run.width = run.font!.stringWidth(run.fontSize, SVGText.text(run))
            run.px = Float(x)
            run.py = Float(y)
            if run.baseline == 1 {
                run.py += 0.35 * run.fontSize
            } else if run.baseline == 2 {
                run.py += 0.8 * run.fontSize
            }
            x += Double(run.width)
        }
        anchor(chunk, runs.count)
        for run in runs {
            if let curve = run.curve {
                run.placeOnCurve(curve)
            }
        }
    }

    // Moves the runs of a chunk by its width as the text-anchor of its first
    // run asks.
    func anchor(_ from: Int, _ to: Int) {
        if from >= to {
            return
        }
        // Of its first run with text: the spaces before a tspan collapse to nothing.
        // Of a width or not, as of a font-size of 0
        let anchor = runs[from..<to].first { !$0.text.isEmpty }?.anchor ?? runs[from].anchor
        if anchor == 0 {
            return
        }
        var width: Float = 0.0
        for i in from..<to {
            width += runs[i].width
        }
        let shift = (anchor == 1) ? -width / 2.0 : -width
        for i in from..<to {
            runs[i].px += shift
        }
    }

    // The characters of the run as its font draws them: a core font, which
    // has no minus sign, draws the hyphen-minus for it, as the numbers of a
    // chart are written with it.
    static func text(_ run: Run) -> String {
        if !run.font!.isCoreFont {
            return run.text
        }
        return SVGState.string(run.text.unicodeScalars.map { $0 == "\u{2212}" ? "-" : $0 })
    }

    // Returns how a run of the text is drawn in the gradient: the color and the
    // alpha, those given unless the gradient is one color, and the gradient
    // itself, or nil when it is one color or cannot be drawn. The bounding box
    // of a gradient in objectBoundingBox units is that of the whole text
    // element, from the ascent to the descent of its fonts, once its runs are
    // placed. spent is as in fill.
    func gradient(_ g: SVGGradient, _ color: Int32, _ alpha: Float, _ reach: Double,
            _ spent: inout Int) -> (Int32, Float, SVGGradientFill?) {
        var state = SVGState()
        state.matrix = matrix
        state.viewport = viewport
        guard let f = g.fill(state, bounds(), reach, &spent) else {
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
        guard let fill = f.pattern.fill(matrix, viewport, bounds()) else {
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
            if SVGText.text(run).isEmpty || !(run.fontSize > 0.0) {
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
}   // End of SVGText.swift
