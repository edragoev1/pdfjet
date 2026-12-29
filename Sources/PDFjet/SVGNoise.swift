/**
 * SVGNoise.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// The noise of an feTurbulence: the function that the Filter Effects Module, 9.21,
/// defines by its numbers, so that all draw the same one.
final class SVGTurbulence {
    /// The points of the lattice along each side.
    static let SIZE = 256

    /// The most octaves: more do not change a channel of 8 bits.
    static let MAX_OCTAVES = 9.0

    /// What keeps the points of the lattice above zero.
    static let OFFSET = 4096

    /// Where the lattice goes round, for tiles that fit together.
    struct Stitch {
        var width = 0
        var height = 0
        var wrapX = 0
        var wrapY = 0

        // Makes it that of the next octave, of twice the frequency.
        @inline(__always)
        mutating func double() {
            width *= 2
            height *= 2
            wrapX = 2*wrapX - SVGTurbulence.OFFSET
            wrapY = 2*wrapY - SVGTurbulence.OFFSET
        }
    }

    let across: Double      // The baseFrequency
    let down: Double
    let octaves: Int
    let fractal: Bool       // type="fractalNoise"
    let stitched: Bool
    private var lattice = [Int](repeating: 0, count: 2*SIZE + 2)
    // The x and the y of the gradients of each point, those of a channel after those
    // of another
    private var gradients = [Double](repeating: 0.0, count: 4*2*(2*SIZE + 2))

    /// Reads an feTurbulence, or returns nil for one that is an error.
    init?(_ node: PDFjetXMLNode) {
        fractal = SVGState.trimSpace(node.getAttribute("type") ?? "") == "fractalNoise"
        stitched = SVGState.trimSpace(node.getAttribute("stitchTiles") ?? "") == "stitch"
        (across, down) = SVGFilter.pair(SVGReader.short(node.getAttribute("baseFrequency") ?? ""), 0.0)
        let count = SVGPixelStep.number(node, "numOctaves", 1.0)
        if !(count >= 1.0) || across > 1e6 || down > 1e6 {
            return nil
        }
        octaves = Int(min(count, SVGTurbulence.MAX_OCTAVES))
        fill(Int64(SVGPixelStep.number(node, "seed", 0.0).rounded(.towardZero)))
    }

    // Fills the lattice and its gradients by the generator of Park and Miller.
    private func fill(_ given: Int64) {
        let most: Int64 = 2147483647
        var seed = given
        if seed <= 0 {
            seed = -(seed % (most - 1)) + 1
        }
        seed = min(seed, most - 1)
        func random() -> Int64 {
            seed = seed*16807 % most
            return seed
        }
        let size = SVGTurbulence.SIZE
        let row = 2*size + 2
        for k in 0..<4 {
            for i in 0..<size {
                lattice[i] = i
                var x = Double(random() % Int64(2*size) - Int64(size)) / Double(size)
                var y = Double(random() % Int64(2*size) - Int64(size)) / Double(size)
                let length = SVGCurve.distance(x, y)
                if length > 0.0 {
                    x /= length
                    y /= length
                }
                gradients[2*(k*row + i)] = x
                gradients[2*(k*row + i) + 1] = y
            }
        }
        for i in stride(from: size - 1, to: 0, by: -1) {
            lattice.swapAt(i, Int(random() % Int64(size)))
        }
        for i in 0..<size + 2 {
            lattice[size + i] = lattice[i % size]
            for k in 0..<4 {
                for n in 0..<2 {
                    gradients[2*(k*row + size + i) + n] = gradients[2*(k*row + i % size) + n]
                }
            }
        }
    }

    /// Calls the function with the lattice and its gradients.
    func withLattice(_ draw: (UnsafePointer<Int>, UnsafePointer<Double>) -> Void) {
        lattice.withUnsafeBufferPointer { lattice in
            gradients.withUnsafeBufferPointer { gradients in
                draw(lattice.baseAddress!, gradients.baseAddress!)
            }
        }
    }

    /// Returns the noise at the point, from -1 to 1, by the gradients of a channel.
    @inline(__always)
    static func noise(_ lattice: UnsafePointer<Int>, _ gradients: UnsafePointer<Double>, _ x: Double, _ y: Double,
            _ stitched: Bool, _ stitch: Stitch) -> Double {
        let x = x + Double(OFFSET)
        let y = y + Double(OFFSET)
        var x0 = x.rounded(.down)
        var y0 = y.rounded(.down)
        let dx = x - x0
        let dy = y - y0
        let size = Double(SIZE)
        if !stitched {      // The lattice goes round anyway, and a frequency may be large
            x0 -= (x0/size).rounded(.down)*size
            y0 -= (y0/size).rounded(.down)*size
        }
        var left = clamped(x0, 1e9)
        var top = clamped(y0, 1e9)
        var right = left + 1
        var bottom = top + 1
        if stitched {
            if left >= stitch.wrapX {
                left -= stitch.width
            }
            if right >= stitch.wrapX {
                right -= stitch.width
            }
            if top >= stitch.wrapY {
                top -= stitch.height
            }
            if bottom >= stitch.wrapY {
                bottom -= stitch.height
            }
        }
        let mask = SIZE - 1
        let i = lattice[left & mask]
        let k = lattice[right & mask]
        let above = top & mask
        let below = bottom & mask
        let g00 = gradients + 2*lattice[i + above]
        let g10 = gradients + 2*lattice[k + above]
        let g01 = gradients + 2*lattice[i + below]
        let g11 = gradients + 2*lattice[k + below]
        let sx = dx*dx * (3.0 - 2.0*dx)
        let sy = dy*dy * (3.0 - 2.0*dy)
        let v00 = dx*g00[0] + dy*g00[1]
        let v10 = (dx - 1.0)*g10[0] + dy*g10[1]
        let v01 = dx*g01[0] + (dy - 1.0)*g01[1]
        let v11 = (dx - 1.0)*g11[0] + (dy - 1.0)*g11[1]
        let first = v00 + sx*(v10 - v00)
        let last = v01 + sx*(v11 - v01)
        return first + sy*(last - first)
    }

    /// Returns the whole number of a value that is one, within the limit, or the
    /// limit below for one that is not a number.
    @inline(__always)
    static func clamped(_ value: Double, _ limit: Double) -> Int {
        return value > -limit ? Int(value < limit ? value : limit) : -Int(limit)
    }

    /// Returns the frequency with which a whole number of waves is in the size.
    static func fitted(_ frequency: Double, _ size: Double) -> Double {
        if frequency == 0.0 {
            return 0.0
        }
        let low = (size*frequency).rounded(.down) / size
        let high = (size*frequency).rounded(.up) / size
        return (low > 0.0 && frequency/low < high/frequency) ? low : high
    }
}

/// The light of an feDiffuseLighting or an feSpecularLighting, whose surface is the
/// alpha of its input.
struct SVGLight {
    enum Kind {
        case distant, point, spot
    }

    var kind = Kind.distant
    var at = SIMD3<Double>()
    var points = SIMD3<Double>()
    var azimuth = 0.0
    var elevation = 0.0
    var focus = 0.0         // The specularExponent of an feSpotLight
    var cone = -1.0         // The cosine of its limitingConeAngle, or -1 for none
    var color: Int32 = 0xFFFFFF
    var surfaceScale = 1.0
    var constant = 1.0      // The diffuseConstant or the specularConstant
    var exponent = 1.0

    @inline(__always)
    static func dot(_ a: SIMD3<Double>, _ b: SIMD3<Double>) -> Double {
        return a.x*b.x + a.y*b.y + a.z*b.z
    }

    @inline(__always)
    static func unit(_ v: SIMD3<Double>) -> SIMD3<Double> {
        let length = dot(v, v).squareRoot()
        return (length > 0.0) ? SIMD3(v.x / length, v.y / length, v.z / length) : v
    }
}

extension SVGReader {
    /// Reads the lighting of a step, or returns nil for one without a light.
    @inline(never)
    func readLight(_ node: PDFjetXMLNode) throws -> SVGLight? {
        func number(_ node: PDFjetXMLNode, _ name: String, _ given: Double) -> Double {
            return SVGPixelStep.number(node, name, given)
        }
        let color = try properties(node, "lighting-color")["lighting-color"] ?? ""
        var light = SVGLight()
        light.surfaceScale = number(node, "surfaceScale", 1.0)
        light.exponent = max(1.0, min(128.0, number(node, "specularExponent", 1.0)))
        let diffuse = node.getLocalName() == "feDiffuseLighting"
        light.constant = number(node, diffuse ? "diffuseConstant" : "specularConstant", 1.0)
        if !color.isEmpty, let (c, _) = SVGState.parseColor(try colorOf(node, color)), c >= 0 {
            light.color = c
        }
        for child in node.getChildren() {
            light.at = SIMD3(number(child, "x", 0.0), number(child, "y", 0.0), number(child, "z", 0.0))
            switch child.getLocalName() {
            case "feDistantLight":
                light.kind = .distant
                light.azimuth = number(child, "azimuth", 0.0)*SVGReader.radiansPerDegree
                light.elevation = number(child, "elevation", 0.0)*SVGReader.radiansPerDegree
            case "fePointLight":
                light.kind = .point
            case "feSpotLight":
                light.kind = .spot
                light.points = SIMD3(number(child, "pointsAtX", 0.0), number(child, "pointsAtY", 0.0),
                        number(child, "pointsAtZ", 0.0))
                light.focus = number(child, "specularExponent", 1.0)
                let angle = number(child, "limitingConeAngle", Double.nan)
                if !angle.isNaN {
                    light.cone = cos(min(90.0, abs(angle))*SVGReader.radiansPerDegree)
                }
            default:
                continue
            }
            return light
        }
        return nil
    }
}

extension SVGPixelFilter {
    // Draws the noise.
    @inline(never)
    func turbulence(_ out: SVGDrawnPlane, _ noise: SVGTurbulence?, _ box: SVGBox) {
        let width = raster.width
        guard let t = noise, !box.isEmpty,
                raster.spend(80*Int64(t.octaves)*Int64(width*raster.height)) else {
            return
        }
        var across = t.across
        var down = t.down
        var first = SVGTurbulence.Stitch()
        if t.stitched {
            let w = box.x1 - box.x0
            let h = box.y1 - box.y0
            across = SVGTurbulence.fitted(across, w)
            down = SVGTurbulence.fitted(down, h)
            first.width = SVGTurbulence.clamped((w*across + 0.5).rounded(.down), 1e6)
            first.height = SVGTurbulence.clamped((h*down + 0.5).rounded(.down), 1e6)
            let offset = SVGTurbulence.OFFSET
            first.wrapX = Int(max(-1e6, min(1e6, box.x0*across)).rounded(.down)) + offset + first.width
            first.wrapY = Int(max(-1e6, min(1e6, box.y0*down)).rounded(.down)) + offset + first.height
        }
        let row = 2*(2*SVGTurbulence.SIZE + 2)
        let (red, green, blue) = (out.channels[1], out.channels[2], out.channels[3])
        let stitched = t.stitched
        let fractal = t.fractal
        let octaves = t.octaves
        t.withLattice { (lattice, gradients) in
            // Returns the noise of a channel, its octaves together
            func value(_ channel: Int, _ x: Double, _ y: Double) -> UInt32 {
                var sum = 0.0
                var px = x*across
                var py = y*down
                var ratio = 1.0
                var stitch = first
                var octave = 0
                while octave < octaves {
                    let value = SVGTurbulence.noise(lattice, gradients + channel*row, px, py, stitched, stitch)
                    sum += (fractal ? value : abs(value)) / ratio
                    px *= 2.0
                    py *= 2.0
                    ratio *= 2.0
                    if stitched {
                        stitch.double()
                    }
                    octave += 1
                }
                return SVGRaster.fixed(fractal ? (sum + 1.0) / 2.0 : sum)
            }
            for i in 0..<out.size {
                let (x, y) = pointOf(i % width, i / width)
                if x < box.x0 || y < box.y0 || x > box.x1 || y > box.y1 {
                    continue
                }
                let alpha = value(3, x, y)
                out.alpha[i] = UInt16(truncatingIfNeeded: alpha)
                red[i] = UInt16(truncatingIfNeeded: SVGRaster.times(value(0, x, y), alpha))
                green[i] = UInt16(truncatingIfNeeded: SVGRaster.times(value(1, x, y), alpha))
                blue[i] = UInt16(truncatingIfNeeded: SVGRaster.times(value(2, x, y), alpha))
            }
        }
    }

    // Returns how the height of a line of the surface changes at a pixel, over a
    // unit of the user space, or a pixel when that is more: by the pixel so far
    // before it and that so far after it, on its line and the one on each side.
    // at is where it is along the line, of so many pixels a step apart, and other
    // its line, of so many a lineStep apart.
    @inline(__always)
    private static func slope(_ alpha: UnsafeMutablePointer<UInt16>, _ at: Int, _ limit: Int, _ step: Int, _ dx: Int,
            _ other: Int, _ size: Int, _ lineStep: Int, _ dy: Int, _ across: Double) -> Double {
        let from = max(0, at - dx)
        let to = min(limit - 1, at + dx)
        if from == to {
            return 0.0
        }
        var sum = 0.0
        var weights = 0.0
        var row = -1
        while row <= 1 {
            let line = other + row*dy
            if line >= 0 && line < size {
                let weight = Double(2 - row*row)
                let a = Int(alpha[line*lineStep + from*step])
                let b = Int(alpha[line*lineStep + to*step])
                sum += weight*Double(b - a)
                weights += weight
            }
            row += 1
        }
        let units = Double(to - from) / across
        return 2.0*sum / 65535.0 / weights / units
    }

    // Draws the surface of the input in the light.
    @inline(never)
    func lighting(_ out: SVGDrawnPlane, _ input: SVGDrawnPlane, _ step: SVGFilter.Step) {
        let width = raster.width
        let height = raster.height
        guard let light = step.pixels.light, raster.spend(60*Int64(width*height)) else {
            return
        }
        var at = light.at
        var points = light.points
        if element.filter.inBox || step.pixels.region?.inBox ?? false {
            let w = bounds.x1 - bounds.x0
            let h = bounds.y1 - bounds.y0
            let mean = abs(w*h).squareRoot()
            let left = bounds.x0
            let top = bounds.y0
            func placed(_ p: SIMD3<Double>) -> SIMD3<Double> {
                return SIMD3(left + p.x*w, top + p.y*h, p.z*mean)
            }
            at = placed(at)
            points = placed(points)
        }
        let red = SVGColorStep.channel(Int(light.color >> 16 & 0xFF), step.linear)
        let green = SVGColorStep.channel(Int(light.color >> 8 & 0xFF), step.linear)
        let blue = SVGColorStep.channel(Int(light.color & 0xFF), step.linear)
        let reachX = max(1, Int((min(1e6, across.x) + 0.5).rounded(.down)))
        let reachY = max(1, Int((min(1e6, across.y) + 0.5).rounded(.down)))
        let flat = cos(light.elevation)
        var toLight = SIMD3(cos(light.azimuth)*flat, sin(light.azimuth)*flat, sin(light.elevation))
        let spot = SVGLight.unit(SIMD3(points.x - at.x, points.y - at.y, points.z - at.z))
        let specular = step.name == "feSpecularLighting"
        let alpha = input.alpha
        let (reds, greens, blues) = (out.channels[1], out.channels[2], out.channels[3])
        let scale = light.surfaceScale
        for i in 0..<out.size {
            let x = i % width
            let y = i / width
            let slopeX = SVGPixelFilter.slope(alpha, x, width, 1, reachX, y, height, width, reachY, across.x)
            let slopeY = SVGPixelFilter.slope(alpha, y, height, width, reachY, x, width, 1, reachX, across.y)
            let normal = SVGLight.unit(SIMD3(-scale*slopeX, -scale*slopeY, 1.0))
            var strength = 1.0
            if light.kind != .distant {
                let (px, py) = pointOf(x, y)
                let surface = scale*Double(alpha[i]) / 65535.0
                toLight = SVGLight.unit(SIMD3(at.x - px, at.y - py, at.z - surface))
                if light.kind == .spot {
                    let along = -SVGLight.dot(toLight, spot)
                    strength = (along <= 0.0 || along < light.cone) ? 0.0 : pow(along, light.focus)
                }
            }
            var amount: Double
            if specular {
                let half = SVGLight.unit(SIMD3(toLight.x, toLight.y, toLight.z + 1.0))
                amount = light.constant*pow(max(0.0, SVGLight.dot(normal, half)), light.exponent)
            } else {
                amount = light.constant*SVGLight.dot(normal, toLight)
            }
            amount *= strength
            let r = SVGRaster.fixed(amount*red)
            let g = SVGRaster.fixed(amount*green)
            let b = SVGRaster.fixed(amount*blue)
            reds[i] = UInt16(truncatingIfNeeded: r)
            greens[i] = UInt16(truncatingIfNeeded: g)
            blues[i] = UInt16(truncatingIfNeeded: b)
            out.alpha[i] = UInt16(truncatingIfNeeded: specular ? max(r, max(g, b)) : SVGRaster.ONE)
        }
    }
}   // End of SVGNoise.swift
