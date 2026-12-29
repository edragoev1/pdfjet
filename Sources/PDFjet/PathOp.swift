/**
 * PathOp.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// A single path operation: a command and its points.
///
/// Its fields are read millions of times to find the boxes of what filters draw, each
/// alone, and so without the checks that no other access to them is under way.
final class PathOp {
    @exclusivity(unchecked) var cmd: Character {
        didSet {
            code = cmd.asciiValue ?? 0
        }
    }
    @exclusivity(unchecked) private(set) var code: UInt8   // The command, which compares faster
    // The SVG command it was made from, in upper case, as a smooth curve needs it
    var from: Character = " "
    var x1q: Float = 0.0    // Original quadratic control
    var y1q: Float = 0.0    // point coordinates

    @exclusivity(unchecked) var x1: Float = 0.0     // Control point x1
    @exclusivity(unchecked) var y1: Float = 0.0     // Control point y1
    @exclusivity(unchecked) var x2: Float = 0.0     // Control point x2
    @exclusivity(unchecked) var y2: Float = 0.0     // Control point y2
    @exclusivity(unchecked) var x: Float = 0.0      // Initial point x
    @exclusivity(unchecked) var y: Float = 0.0      // Initial point y
    // Not a vertex of the path data, where a marker goes: a point inside an
    // elliptical arc, which is drawn in pieces, or the moveto that a command
    // after Z starts with, at the vertex the Z ends at.
    var inner = false
    var args: [String]

    init(_ cmd: Character) {
        self.cmd = cmd
        self.code = cmd.asciiValue ?? 0
        self.args = [String]()
    }

    init(_ cmd: Character, _ x: Float, _ y: Float) {
        self.cmd = cmd
        self.code = cmd.asciiValue ?? 0
        self.x = x
        self.y = y
        self.args = [String]()
    }

    func setCubicPoints(
            _ x1: Float, _ y1: Float,
            _ x2: Float, _ y2: Float,
            _ x: Float, _ y: Float) {
        self.x1 = x1
        self.y1 = y1
        self.x2 = x2
        self.y2 = y2
        self.x = x
        self.y = y
    }
}
