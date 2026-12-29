// svgnoise.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

// Floating point: every float multiplication in this file is wrapped in
// float64(...) on purpose; see svgtext.go.

import (
	"math"
	"strings"

	"github.com/edragoev1/pdfjet/v9/src/xmlparser"
)

// svgTurbulence is the noise of an feTurbulence: the function that the Filter
// Effects Module, 9.21, defines by its numbers, so that all draw the same one.
type svgTurbulence struct {
	across, down float64 // The baseFrequency
	octaves      int
	fractal      bool // type="fractalNoise"
	stitched     bool
	lattice      [2*svgLatticeSize + 2]int
	gradients    [4][2*svgLatticeSize + 2][2]float64
}

const svgLatticeSize = 256

// svgMaxOctaves is the most octaves: more do not change a channel of 8 bits.
const svgMaxOctaves = 9

// newSVGTurbulence reads an feTurbulence, or returns nil for one that is an
// error.
func newSVGTurbulence(node *xmlparser.XMLNode) *svgTurbulence {
	t := &svgTurbulence{fractal: strings.TrimSpace(svgAttribute(node, "type")) == "fractalNoise",
		stitched: strings.TrimSpace(svgAttribute(node, "stitchTiles")) == "stitch"}
	t.across, t.down = svgPairOf(svgShort(svgAttribute(node, "baseFrequency")), 0.0)
	octaves := svgNumberOf(node, "numOctaves", 1.0)
	if !(octaves >= 1.0) || t.across > 1e6 || t.down > 1e6 {
		return nil
	}
	t.octaves = int(math.Min(octaves, svgMaxOctaves))
	// The generator of Park and Miller
	const most, times = 2147483647, 16807
	seed := int64(math.Trunc(svgNumberOf(node, "seed", 0.0)))
	if seed <= 0 {
		seed = -(seed % (most - 1)) + 1
	}
	seed = min(seed, most-1)
	random := func() int64 {
		seed = seed * times % most
		return seed
	}
	for k := range t.gradients {
		for i := 0; i < svgLatticeSize; i++ {
			t.lattice[i] = i
			x := float64(random()%(2*svgLatticeSize)-svgLatticeSize) / svgLatticeSize
			y := float64(random()%(2*svgLatticeSize)-svgLatticeSize) / svgLatticeSize
			if length := svgDistance(x, y); length > 0.0 {
				x, y = x/length, y/length
			}
			t.gradients[k][i] = [2]float64{x, y}
		}
	}
	for i := svgLatticeSize - 1; i > 0; i-- {
		k := random() % svgLatticeSize
		t.lattice[i], t.lattice[k] = t.lattice[k], t.lattice[i]
	}
	for i := 0; i < svgLatticeSize+2; i++ {
		t.lattice[svgLatticeSize+i] = t.lattice[i%svgLatticeSize]
		for k := range t.gradients {
			t.gradients[k][svgLatticeSize+i] = t.gradients[k][i%svgLatticeSize]
		}
	}
	return t
}

// svgStitch is where the lattice goes round, for tiles that fit together.
type svgStitch struct {
	width, height, wrapX, wrapY int
}

// svgNoiseOffset keeps the points of the lattice above zero.
const svgNoiseOffset = 4096

// noise returns the noise of a channel at the point, from -1 to 1.
func (t *svgTurbulence) noise(channel int, x, y float64, stitch *svgStitch) float64 {
	x += svgNoiseOffset
	y += svgNoiseOffset
	x0, y0 := math.Floor(x), math.Floor(y)
	dx, dy := x-x0, y-y0
	if stitch == nil { // The lattice goes round anyway, and a frequency may be large
		x0 -= float64(math.Floor(x0/svgLatticeSize) * svgLatticeSize)
		y0 -= float64(math.Floor(y0/svgLatticeSize) * svgLatticeSize)
	}
	left, top := int(math.Max(-1e9, math.Min(1e9, x0))), int(math.Max(-1e9, math.Min(1e9, y0)))
	right, bottom := left+1, top+1
	if stitch != nil {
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
	const mask = svgLatticeSize - 1
	i, k := t.lattice[left&mask], t.lattice[right&mask]
	at := func(corner, row int, x, y float64) float64 {
		g := &t.gradients[channel][t.lattice[corner+row&mask]]
		return float64(x*g[0]) + float64(y*g[1])
	}
	curve := func(v float64) float64 { return float64(float64(v*v) * (3.0 - float64(2.0*v))) }
	mix := func(part, a, b float64) float64 { return a + float64(part*(b-a)) }
	sx, sy := curve(dx), curve(dy)
	above := mix(sx, at(i, top, dx, dy), at(k, top, dx-1.0, dy))
	below := mix(sx, at(i, bottom, dx, dy-1.0), at(k, bottom, dx-1.0, dy-1.0))
	return mix(sy, above, below)
}

// fitted returns the frequency with which a whole number of waves is in the size.
func svgFittedFrequency(frequency, size float64) float64 {
	if frequency == 0.0 {
		return 0.0
	}
	low := math.Floor(float64(size*frequency)) / size
	high := math.Ceil(float64(size*frequency)) / size
	if low > 0.0 && frequency/low < high/frequency {
		return low
	}
	return high
}

// turbulence draws the noise.
func (f *svgPixelFilter) turbulence(out *svgDrawnPlane, t *svgTurbulence, box svgBox) {
	r := f.raster
	if t == nil || box.isEmpty() || !r.spend(80*int64(t.octaves)*int64(r.width*r.height)) {
		return
	}
	across, down := t.across, t.down
	var first svgStitch
	if t.stitched {
		w, h := box[2]-box[0], box[3]-box[1]
		across, down = svgFittedFrequency(across, w), svgFittedFrequency(down, h)
		first.width = int(math.Min(1e6, math.Floor(float64(w*across)+0.5)))
		first.height = int(math.Min(1e6, math.Floor(float64(h*down)+0.5)))
		first.wrapX = int(math.Floor(math.Max(-1e6, math.Min(1e6, float64(box[0]*across))))) + svgNoiseOffset + first.width
		first.wrapY = int(math.Floor(math.Max(-1e6, math.Min(1e6, float64(box[1]*down))))) + svgNoiseOffset + first.height
	}
	for i := range out.channels[0] {
		x, y := f.pointOf(i%r.width, i/r.width)
		if x < box[0] || y < box[1] || x > box[2] || y > box[3] {
			continue
		}
		var values [4]int // The red, the green, the blue and the alpha
		for channel := range values {
			sum := 0.0
			px, py := float64(x*across), float64(y*down)
			ratio := 1.0
			stitch := first
			for octave := 0; octave < t.octaves; octave++ {
				var at *svgStitch
				if t.stitched {
					at = &stitch
				}
				value := t.noise(channel, px, py, at)
				if !t.fractal {
					value = math.Abs(value)
				}
				sum += value / ratio
				px, py, ratio = float64(px*2.0), float64(py*2.0), float64(ratio*2.0)
				stitch.width *= 2
				stitch.height *= 2
				stitch.wrapX = 2*stitch.wrapX - svgNoiseOffset
				stitch.wrapY = 2*stitch.wrapY - svgNoiseOffset
			}
			if t.fractal {
				sum = (sum + 1.0) / 2.0
			}
			values[channel] = svgFixed(sum)
		}
		out.channels[0][i] = uint16(values[3])
		for k := 0; k < 3; k++ {
			out.channels[k+1][i] = uint16(svgTimes(values[k], values[3]))
		}
	}
}

// svgLight is the light of an feDiffuseLighting or an feSpecularLighting, whose
// surface is the alpha of its input.
type svgLight struct {
	kind         byte // 'd' for a distant light, 'p' for a point and 's' for a spot
	at, points   [3]float64
	azimuth      float64
	elevation    float64
	focus        float64 // The specularExponent of an feSpotLight
	cone         float64 // The cosine of its limitingConeAngle, or -1 for none
	color        int32
	surfaceScale float64
	constant     float64 // The diffuseConstant or the specularConstant
	exponent     float64
}

// readLight reads the lighting of a step, or returns nil for one without a light.
func (r *svgReader) readLight(node *xmlparser.XMLNode) (*svgLight, error) {
	properties, err := r.properties(node, "lighting-color")
	if err != nil {
		return nil, err
	}
	light := &svgLight{color: 0xFFFFFF, surfaceScale: svgNumberOf(node, "surfaceScale", 1.0),
		exponent: math.Max(1.0, math.Min(128.0, svgNumberOf(node, "specularExponent", 1.0))), cone: -1.0}
	light.constant = svgNumberOf(node, "specularConstant", 1.0)
	if node.LocalName() == "feDiffuseLighting" {
		light.constant = svgNumberOf(node, "diffuseConstant", 1.0)
	}
	if value := properties["lighting-color"]; value != "" {
		if value, err = r.colorOf(node, value); err != nil {
			return nil, err
		}
		if c, _, ok := parseSVGColor(r.colorMap, value); ok && c >= 0 {
			light.color = c
		}
	}
	for _, child := range node.Children() {
		light.at = [3]float64{svgNumberOf(child, "x", 0.0), svgNumberOf(child, "y", 0.0), svgNumberOf(child, "z", 0.0)}
		switch child.LocalName() {
		case "feDistantLight":
			light.kind = 'd'
			light.azimuth = svgRadians(svgNumberOf(child, "azimuth", 0.0))
			light.elevation = svgRadians(svgNumberOf(child, "elevation", 0.0))
		case "fePointLight":
			light.kind = 'p'
		case "feSpotLight":
			light.kind = 's'
			light.points = [3]float64{svgNumberOf(child, "pointsAtX", 0.0), svgNumberOf(child, "pointsAtY", 0.0),
				svgNumberOf(child, "pointsAtZ", 0.0)}
			light.focus = svgNumberOf(child, "specularExponent", 1.0)
			if angle := svgNumberOf(child, "limitingConeAngle", math.NaN()); !math.IsNaN(angle) {
				light.cone = math.Cos(svgRadians(math.Min(90.0, math.Abs(angle))))
			}
		default:
			continue
		}
		return light, nil
	}
	return nil, nil
}

func svgUnitVector(v [3]float64) [3]float64 {
	length := math.Sqrt(svgDot(v, v))
	if !(length > 0.0) {
		return v
	}
	return [3]float64{v[0] / length, v[1] / length, v[2] / length}
}

func svgDot(a, b [3]float64) float64 {
	return float64(a[0]*b[0]) + float64(a[1]*b[1]) + float64(a[2]*b[2])
}

// normal returns the direction of the surface at the pixel, by how its height
// changes over a unit of the user space, or a pixel when that is more.
func (f *svgPixelFilter) normal(alpha []uint16, x, y int, scale float64, reach [2]int) [3]float64 {
	r := f.raster
	slope := func(across bool) float64 {
		dx, dy, limit, size, at := reach[0], reach[1], r.width, r.height, x
		if !across {
			limit, size, at = r.height, r.width, y
			dx, dy = dy, dx
		}
		other := y
		if !across {
			other = x
		}
		from, to := max(0, at-dx), min(limit-1, at+dx)
		if from == to {
			return 0.0
		}
		sum, weights := 0.0, 0.0
		for row := -1; row <= 1; row++ {
			line := other + row*dy
			if line < 0 || line >= size {
				continue
			}
			weight := float64(2 - row*row)
			a, b := line*r.width+from, line*r.width+to
			if !across {
				a, b = from*r.width+line, to*r.width+line
			}
			sum += float64(weight * float64(int(alpha[b])-int(alpha[a])))
			weights += weight
		}
		units := float64(to-from) / f.across[0]
		if !across {
			units = float64(to-from) / f.across[1]
		}
		return float64(2.0*sum) / svgOne / weights / units
	}
	return svgUnitVector([3]float64{float64(-scale * slope(true)), float64(-scale * slope(false)), 1.0})
}

// lighting draws the surface of the input in the light.
func (f *svgPixelFilter) lighting(out, in *svgDrawnPlane, step *svgFilterStep) {
	r := f.raster
	light := step.pixels.light
	if light == nil || !r.spend(60*int64(r.width*r.height)) {
		return
	}
	at, points := light.at, light.points
	if f.element.filter.inBox || step.pixels.region != nil && step.pixels.region.inBox {
		w, h := f.bounds[2]-f.bounds[0], f.bounds[3]-f.bounds[1]
		mean := math.Sqrt(math.Abs(float64(w * h)))
		for _, p := range []*[3]float64{&at, &points} {
			*p = [3]float64{f.bounds[0] + float64(p[0]*w), f.bounds[1] + float64(p[1]*h), float64(p[2] * mean)}
		}
	}
	var channels [3]float64
	for k := range channels {
		channels[k] = svgChannel(int(light.color>>(16-8*k)&0xFF), step.linear)
	}
	reach := [2]int{
		max(1, int(math.Floor(math.Min(1e6, f.across[0])+0.5))),
		max(1, int(math.Floor(math.Min(1e6, f.across[1])+0.5)))}
	flat := math.Cos(light.elevation)
	toLight := [3]float64{float64(math.Cos(light.azimuth) * flat), float64(math.Sin(light.azimuth) * flat),
		math.Sin(light.elevation)}
	spot := svgUnitVector([3]float64{points[0] - at[0], points[1] - at[1], points[2] - at[2]})
	specular := step.name == "feSpecularLighting"
	alpha := in.channels[0]
	for i := range alpha {
		x, y := i%r.width, i/r.width
		normal := f.normal(alpha, x, y, light.surfaceScale, reach)
		strength := 1.0
		if light.kind != 'd' {
			px, py := f.pointOf(x, y)
			height := float64(float64(light.surfaceScale*float64(alpha[i])) / svgOne)
			toLight = svgUnitVector([3]float64{at[0] - px, at[1] - py, at[2] - height})
			if light.kind == 's' {
				along := -svgDot(toLight, spot)
				if along <= 0.0 || along < light.cone {
					strength = 0.0
				} else {
					strength = math.Pow(along, light.focus)
				}
			}
		}
		var amount float64
		if specular {
			half := svgUnitVector([3]float64{toLight[0], toLight[1], toLight[2] + 1.0})
			amount = float64(light.constant * math.Pow(math.Max(0.0, svgDot(normal, half)), light.exponent))
		} else {
			amount = float64(light.constant * svgDot(normal, toLight))
		}
		amount = float64(amount * strength)
		most := 0
		for k := range channels {
			value := svgFixed(float64(amount * channels[k]))
			out.channels[k+1][i] = uint16(value)
			most = max(most, value)
		}
		if !specular {
			most = svgOne
		}
		out.channels[0][i] = uint16(most)
	}
}
