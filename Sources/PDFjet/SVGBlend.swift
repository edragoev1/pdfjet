/**
 * SVGBlend.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// The blend modes of an SVG image. NORMAL is that of what is painted over what
/// is under it, which needs none in the PDF.
enum SVGBlend {
    // The names of the blend modes in the PDF by those in SVG.
    static let modes: [String: String] = [
        "normal": "Normal",
        "initial": "Normal",
        "unset": "Normal",
        "multiply": "Multiply",
        "screen": "Screen",
        "overlay": "Overlay",
        "darken": "Darken",
        "lighten": "Lighten",
        "color-dodge": "ColorDodge",
        "color-burn": "ColorBurn",
        "hard-light": "HardLight",
        "soft-light": "SoftLight",
        "difference": "Difference",
        "exclusion": "Exclusion",
        "hue": "Hue",
        "saturation": "Saturation",
        "color": "Color",
        "luminosity": "Luminosity",
    ]

    // Returns the blend mode of the name in SVG, or nil for a name that is none.
    static func mode(_ name: String) -> BlendMode? {
        return modes[name].flatMap { BlendMode(rawValue: $0) }
    }

    // Returns the color space of a transparency group, and whether what is in it
    // is blended with what is in it alone.
    static func groupSpace(_ isolated: Bool) -> String {
        return isolated ? "/DeviceRGB /I true" : "/DeviceRGB"
    }
}

/// How what an element draws is put on what is under it.
struct SVGCompositing {
    var opacity: Float = 1.0
    var blend = BlendMode.NORMAL
    var isolates = false        // What is blended in it is mixed with what is in it alone
}

extension SVGImage {
    // Sets whether something is blended with what is outside the element, and returns
    // what it was. This and composite are apart from draw, which calls itself, for
    // the size of its frame.
    @inline(never)
    func setBlended(_ value: Bool) -> Bool {
        let outer = blended
        blended = value
        return outer
    }

    // Puts what an element drew, the paths since before, on what is under it, and
    // sets whether something in it, or before it, as outer says, is blended with what
    // is outside the element it is in.
    @inline(never)
    func composite(_ own: SVGCompositing, _ before: Int, _ outer: Bool) {
        if own.isolates && blended {
            isolate(before)
            blended = false
        }
        if own.opacity != 1.0 {
            fade(own.opacity, before)
        }
        if own.blend != .NORMAL && blend(own.blend, before) {
            blended = true
        }
        blended = blended || outer
    }

    // Returns how many of the paths since before paint something, and the last one
    // that does.
    func paintedSince(_ before: Int) -> (Int, SVGPath?) {
        var painted = 0
        var last: SVGPath?
        for path in paths[before...] {
            if path.group != nil || path.text != nil || path.picture != nil
                    || path.fill != Color.transparent || path.stroke != Color.transparent {
                painted += 1
                last = path
            }
        }
        return (painted, last)
    }

    // Makes the paths since before one group, and returns it.
    @discardableResult
    func groupSince(_ before: Int) -> SVGPath {
        let group = Array(paths[before...])
        clipShapes += group
        let path = SVGPath()
        path.group = group
        paths.removeSubrange(before...)
        paths.append(path)
        return path
    }

    // Makes the paths since before, some of which are blended, a group in which
    // they are blended with one another alone, unless they are one already: that of
    // a filter or a mask.
    func isolate(_ before: Int) {
        if paths.count == before {
            return
        }
        if paths.count == before + 1 && paths[before].isolated && paths[before].blend == .NORMAL {
            return
        }
        groupSince(before).isolated = true
    }

    // Blends what an element drew, the paths since before, as one: a shape of only a
    // fill or only a stroke by itself, and anything else as a group. Returns false
    // when nothing was drawn.
    private func blend(_ mode: BlendMode, _ before: Int) -> Bool {
        let (painted, last) = paintedSince(before)
        guard var path = last else {
            return false
        }
        var one = painted == 1 && path.blend == .NORMAL && path.text == nil
        if one && path.group == nil && path.picture == nil {
            one = (path.fill == Color.transparent || path.stroke == Color.transparent)
                    && path.pattern == nil && path.strokePattern == nil
        }
        if !one {
            path = groupSince(before)
            path.isolated = true
        }
        path.blend = mode
        return true
    }
}

extension Page {
    // Saves the graphics state and sets one with the blend mode, and returns true;
    // or returns false for the normal one, and in PDF/A-1, which has no transparency.
    @inline(never)
    final func beginBlend(_ mode: BlendMode) -> Bool {
        if mode == .NORMAL || pdf.isPDFA1() {
            return false
        }
        saveGraphicsState()
        let gs = GraphicsState()
        gs.setBlendMode(mode)
        setGraphicsState(gs)
        return true
    }
}   // End of SVGBlend.swift
