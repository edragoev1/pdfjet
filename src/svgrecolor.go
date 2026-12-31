// svgrecolor.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

// Floating point: every float multiplication in this file is wrapped in
// float64(...) on purpose; see svgtext.go.

import (
	"math"
	"slices"
	"strings"

	"github.com/edragoev1/pdfjet/v9/src/color"
	"github.com/edragoev1/pdfjet/v9/src/internal/decompressor"
	"github.com/edragoev1/pdfjet/v9/src/internal/device"
	"github.com/edragoev1/pdfjet/v9/src/internal/imagetype"
	"github.com/edragoev1/pdfjet/v9/src/xmlparser"
)

// svgColorStep is what a step of a filter does to the colors: the first three
// rows of its matrix, or, of functions that are not straight lines, a table of
// each channel.
type svgColorStep struct {
	matrix *[20]float64
	tables *[3][256]byte // Or nil
	linear bool
}

// The work, of svgMaxFilterWork, of an operation or a stop that is recolored.
const svgRecolorCost = 500

// The same of an element with a filter, which is drawn again in each of its
// colors: filters in filters would draw it without end.
const svgRecolorFilterCost = 100000

// The same of a byte of a JPEG, or of a pixel of another picture, which is in
// the PDF again in each of its colors: 50 million at most. The bytes of
// another depend on how each port compresses them.
const svgRecolorPictureCost = 20

// The colors along each side of the function that recolors a JPEG.
const svgRecolorGrid = 17

// newSVGColorStep returns the step, or nil for one that changes no color.
func newSVGColorStep(matrix *[20]float64, tables *[3][256]byte, linear bool) *svgColorStep {
	if tables == nil {
		same := true
		for row := 0; row < 3; row++ {
			for column := 0; column < 5; column++ {
				one := 0.0
				if row == column {
					one = 1.0
				}
				same = same && matrix[5*row+column] == one
			}
		}
		if same {
			return nil
		}
	}
	return &svgColorStep{matrix, tables, linear}
}

// svgChannel returns the channel of sRGB, 0 to 255, from 0 to 1, in linear RGB
// or as it is.
func svgChannel(value int, linear bool) float64 {
	if linear {
		return float64(svgLinearized[value]) / 65535.0
	}
	return float64(value) / 255.0
}

// svgChannelOf is the other way around.
func svgChannelOf(value float64, linear bool) int {
	value = math.Max(0.0, math.Min(1.0, value))
	if linear {
		return svgFromLinear(int(math.Floor(float64(value*65535.0) + 0.5)))
	}
	return int(math.Floor(float64(value*255.0) + 0.5))
}

// of returns the color, opaque, after the step.
func (step *svgColorStep) of(c int32) int32 {
	from := [3]int{int(c >> 16 & 0xFF), int(c >> 8 & 0xFF), int(c & 0xFF)}
	if step.tables != nil {
		return int32(step.tables[0][from[0]])<<16 | int32(step.tables[1][from[1]])<<8 | int32(step.tables[2][from[2]])
	}
	m := step.matrix
	red, green := svgChannel(from[0], step.linear), svgChannel(from[1], step.linear)
	blue := svgChannel(from[2], step.linear)
	result := int32(0)
	for row := 0; row < 3; row++ {
		value := float64(m[5*row]*red) + float64(m[5*row+1]*green) + float64(m[5*row+2]*blue) + m[5*row+3] + m[5*row+4]
		result = result<<8 | int32(svgChannelOf(value, step.linear))
	}
	return result
}

// svgRecolored returns the color after all the steps.
func svgRecolored(steps []*svgColorStep, c int32) int32 {
	for _, step := range steps {
		c = step.of(c)
	}
	return c
}

// svgSaturation returns the matrix of a saturation, 0 for gray and 1 for the
// colors as they are, of the weights of the red and the blue in the gray.
func svgSaturation(s, red, blue float64) *[20]float64 {
	green := 1.0 - red - blue
	rest := 1.0 - s
	r, g, b := float64(red*rest), float64(green*rest), float64(blue*rest)
	return &[20]float64{
		r + s, g, b, 0, 0,
		r, g + s, b, 0, 0,
		r, g, b + s, 0, 0,
		0, 0, 0, 1, 0}
}

// svgHueRotation returns the matrix that turns the hues, by degrees.
func svgHueRotation(degrees float64) *[20]float64 {
	angle := svgRadians(math.Mod(degrees, 360.0))
	c, s := math.Cos(angle), math.Sin(angle)
	at := func(base, cosine, sine float64) float64 {
		return base + float64(c*cosine) + float64(s*sine)
	}
	return &[20]float64{
		at(0.213, 0.787, -0.213), at(0.715, -0.715, -0.715), at(0.072, -0.072, 0.928), 0, 0,
		at(0.213, -0.213, 0.143), at(0.715, 0.285, 0.140), at(0.072, -0.072, -0.283), 0, 0,
		at(0.213, -0.213, -0.787), at(0.715, -0.715, 0.715), at(0.072, 0.928, 0.072), 0, 0,
		0, 0, 0, 1, 0}
}

// svgLine returns the matrix that takes each color times the slope, plus the
// intercept.
func svgLine(slope, intercept float64) *[20]float64 {
	return &[20]float64{
		slope, 0, 0, 0, intercept,
		0, slope, 0, 0, intercept,
		0, 0, slope, 0, intercept,
		0, 0, 0, 1, 0}
}

// svgColorFunction returns the matrix of a function of a filter property, such
// as grayscale(50%), or nil for another, or for one with a value it cannot have.
func svgColorFunction(name, value string) *[20]float64 {
	if name == "hue-rotate" {
		if degrees, ok := svgAngle(value); ok {
			return svgHueRotation(degrees)
		}
		return nil
	}
	amount := 1.0
	if value != "" {
		scale := 1.0
		if strings.HasSuffix(value, "%") {
			value, scale = value[:len(value)-1], 0.01
		}
		number, err := parseSVGFloat(strings.TrimSpace(value), 64)
		if err != nil || !(number >= 0.0 && number <= 1e6) {
			return nil
		}
		amount = float64(number * scale)
	}
	part := math.Min(1.0, amount)
	switch name {
	case "grayscale":
		return svgSaturation(1.0-part, 0.2126, 0.0722)
	case "sepia":
		rest := 1.0 - part
		at := func(tone, own float64) float64 { return float64(tone*part) + float64(own*rest) }
		return &[20]float64{
			at(0.393, 1), at(0.769, 0), at(0.189, 0), 0, 0,
			at(0.349, 0), at(0.686, 1), at(0.168, 0), 0, 0,
			at(0.272, 0), at(0.534, 0), at(0.131, 1), 0, 0,
			0, 0, 0, 1, 0}
	case "saturate":
		return svgSaturation(amount, 0.213, 0.072)
	case "invert":
		return svgLine(1.0-float64(2.0*part), part)
	case "brightness":
		return svgLine(amount, 0.0)
	case "contrast":
		return svgLine(amount, 0.5-float64(0.5*amount))
	}
	return nil
}

// svgAngle reads an angle of CSS, in degrees.
func svgAngle(value string) (float64, bool) {
	scale := 0.0 // Of no unit only 0 is one
	for _, unit := range []struct {
		name  string
		scale float64
	}{{"deg", 1.0}, {"grad", 0.9}, {"rad", 180.0 / math.Pi}, {"turn", 360.0}} {
		if strings.HasSuffix(value, unit.name) {
			value, scale = value[:len(value)-len(unit.name)], unit.scale
			break
		}
	}
	if value == "" && scale == 0.0 {
		return 0.0, true
	}
	number, err := parseSVGFloat(value, 64)
	if err != nil || !(math.Abs(number) <= 1e6) || scale == 0.0 && number != 0.0 {
		return 0.0, false
	}
	return float64(number * scale), true
}

// svgTransferTable returns what a function of an feComponentTransfer that is
// not a straight line makes of each value of a channel, or nil for another.
func svgTransferTable(node *xmlparser.XMLNode, linear bool) *[256]byte {
	number := func(name string, given float64) float64 {
		value, err := parseSVGFloat(strings.TrimSpace(svgShort(svgAttribute(node, name))), 64)
		if err != nil || !(math.Abs(value) <= 1e6) {
			return given
		}
		return value
	}
	var function func(c float64) float64
	switch kind := strings.TrimSpace(svgAttribute(node, "type")); kind {
	case "gamma":
		amplitude, exponent, offset := number("amplitude", 1.0), number("exponent", 1.0), number("offset", 0.0)
		function = func(c float64) float64 { return float64(amplitude*math.Pow(c, exponent)) + offset }
	case "table", "discrete":
		v, err := parseSVGNumbers(svgShort(svgAttribute(node, "tableValues")))
		if err != nil || len(v) == 0 || kind == "table" && len(v) == 2 {
			return nil
		}
		function = func(c float64) float64 {
			if kind == "discrete" {
				return v[min(int(float64(c*float64(len(v)))), len(v)-1)]
			}
			at := float64(c * float64(len(v)-1))
			k := min(int(at), len(v)-1)
			next := min(k+1, len(v)-1)
			return v[k] + float64((at-float64(k))*(v[next]-v[k]))
		}
	default:
		return nil
	}
	table := new([256]byte)
	for i := range table {
		value := function(svgChannel(i, linear))
		if math.IsNaN(value) {
			value = 0.0
		}
		table[i] = byte(svgChannelOf(value, linear))
	}
	return table
}

// svgTransferTables returns the tables of the red, the green and the blue of
// an feComponentTransfer whose matrix it is, or nil when it does all of them.
func svgTransferTables(node *xmlparser.XMLNode, matrix *[20]float64, linear bool) *[3][256]byte {
	var tables [3]*[256]byte
	for _, child := range node.Children() {
		row := strings.Index("RGB", strings.TrimPrefix(child.LocalName(), "feFunc"))
		if row >= 0 && len(child.LocalName()) == 7 {
			tables[row] = svgTransferTable(child, linear) // The last one of a channel counts
		}
	}
	if tables == [3]*[256]byte{} {
		return nil
	}
	result := new([3][256]byte)
	for row, table := range tables {
		for i := range result[row] {
			if table != nil {
				result[row][i] = table[i]
			} else {
				value := float64(matrix[6*row]*svgChannel(i, linear)) + matrix[5*row+4]
				result[row][i] = byte(svgChannelOf(value, linear))
			}
		}
	}
	return result
}

// svgRecoloring is what the steps made of what an image draws, each made once.
type svgRecoloring struct {
	image     *SVGImage
	steps     []*svgColorStep
	groups    map[*svgPath][]*svgPath // By the first of the paths, which is in one group alone
	gradients map[*svgGradient]*svgGradient
	tiles     map[*svgTile]*svgTile
	pictures  map[*ImageData]*ImageData
	next      map[*svgColorStep]*svgRecoloring // Of these steps and one more
}

// recoloring returns the recoloring of the steps, the same for the same ones,
// or nil for none.
func (image *SVGImage) recoloring(steps []*svgColorStep) *svgRecoloring {
	if len(steps) == 0 {
		return nil
	}
	if image.recolorings == nil {
		image.recolorings = &svgRecoloring{next: make(map[*svgColorStep]*svgRecoloring)}
	}
	made := image.recolorings // Of no steps, and from there a step at a time
	for i, step := range steps {
		next := made.next[step]
		if next == nil {
			next = &svgRecoloring{image: image, steps: steps[:i+1], groups: make(map[*svgPath][]*svgPath),
				gradients: make(map[*svgGradient]*svgGradient), tiles: make(map[*svgTile]*svgTile),
				pictures: make(map[*ImageData]*ImageData), next: make(map[*svgColorStep]*svgRecoloring)}
			made.next[step] = next
		}
		made = next
	}
	return made
}

// paths returns the paths in the new colors, themselves for no recoloring. The
// shapes, the clip paths and the masks are those of the paths.
func (r *svgRecoloring) paths(paths []*svgPath) []*svgPath {
	if r == nil || len(paths) == 0 {
		return paths
	}
	if made := r.groups[paths[0]]; made != nil {
		return made
	}
	recolored := make([]*svgPath, len(paths))
	for i, path := range paths {
		r.image.filterWork += int64(svgRecolorCost*(1+len(path.operations)) + 8*len(r.steps))
		if r.image.filterWork > svgMaxFilterWork {
			return paths // Too much to draw, which drawFilter fails on
		}
		copied := *path
		switch {
		case path.filter != nil:
			// What its filter draws is recolored, its shadows too
			r.image.filterWork += svgRecolorFilterCost
			element := *path.filter
			element.recolor = slices.Concat(element.recolor, r.steps)
			copied.filter = &element
		case path.group != nil:
			copied.group = r.paths(path.group)
		case path.text != nil:
			copied.text = r.text(path.text)
			r.image.recoloredTexts = append(r.image.recoloredTexts, &copied)
		case path.picture != nil:
			copied.picture = &svgPicture{r.picture(path.picture.data), path.picture.matrix}
		default:
			copied.fill, copied.stroke = r.color(path.fill), r.color(path.stroke)
			copied.gradient, copied.strokeGradient = r.gradientFill(path.gradient), r.gradientFill(path.strokeGradient)
			copied.pattern, copied.strokePattern = r.pattern(path.pattern), r.pattern(path.strokePattern)
		}
		recolored[i] = &copied
	}
	r.groups[paths[0]] = recolored
	return recolored
}

func (r *svgRecoloring) color(c int32) int32 {
	if c == color.Transparent {
		return c
	}
	return svgRecolored(r.steps, c)
}

func (r *svgRecoloring) text(text *svgText) *svgText {
	copied := *text
	made := make(map[*svgTextRun]*svgTextRun)
	runs := func(runs []*svgTextRun) []*svgTextRun {
		if runs == nil {
			return nil
		}
		result := make([]*svgTextRun, len(runs))
		for i, run := range runs {
			if made[run] == nil {
				r.image.filterWork += int64(svgRecolorCost * (1 + len(run.text)))
				one := *run
				one.fill, one.stroke = r.color(run.fill), r.color(run.stroke)
				one.fillGradient, one.strokeGradient = r.gradient(run.fillGradient), r.gradient(run.strokeGradient)
				one.fillPattern, one.strokePattern = r.pattern(run.fillPattern), r.pattern(run.strokePattern)
				one.lines = slices.Clone(run.lines)
				for i := range one.lines {
					one.lines[i].fill = r.color(one.lines[i].fill)
				}
				made[run] = &one
			}
			result[i] = made[run]
		}
		return result
	}
	copied.runs, copied.all = runs(text.runs), runs(text.all)
	return &copied
}

// svgStopsBetween is how many parts the colors between two stops are in, where
// they are not on a line between the new colors of the two.
const svgStopsBetween = 8

func (r *svgRecoloring) gradient(g *svgGradient) *svgGradient {
	if g == nil {
		return nil
	}
	if made := r.gradients[g]; made != nil {
		return made
	}
	copied := *g
	copied.stops = make([]svgStop, 0, len(g.stops))
	for i, stop := range g.stops {
		if i > 0 && stop.offset > g.stops[i-1].offset && stop.color != g.stops[i-1].color {
			from := g.stops[i-1]
			first, last := r.color(from.color), r.color(stop.color)
			between := make([]svgStop, 0, svgStopsBetween-1)
			bent := false
			for k := 1; k < svgStopsBetween; k++ {
				part := float64(k) / svgStopsBetween
				c := r.color(svgBetween(from.color, stop.color, part))
				line := svgBetween(first, last, part)
				for shift := 0; shift <= 16; shift += 8 {
					apart := (c >> shift & 0xFF) - (line >> shift & 0xFF)
					bent = bent || apart > 2 || apart < -2
				}
				between = append(between, svgStop{offset: from.offset + float64(part*(stop.offset-from.offset)),
					color: c, opacity: from.opacity + float64(part*(stop.opacity-from.opacity))})
			}
			if bent {
				copied.stops = append(copied.stops, between...)
			}
		}
		stop.color = r.color(stop.color)
		copied.stops = append(copied.stops, stop)
	}
	r.image.filterWork += int64(svgRecolorCost * len(copied.stops))
	r.gradients[g] = &copied
	return &copied
}

// svgBetween returns the color that part of the way from one to the other.
func svgBetween(from, to int32, part float64) int32 {
	result := int32(0)
	for shift := 16; shift >= 0; shift -= 8 {
		a, b := float64(from>>shift&0xFF), float64(to>>shift&0xFF)
		result = result<<8 | int32(math.Floor(a+float64(part*(b-a))+0.5))
	}
	return result
}

func (r *svgRecoloring) gradientFill(f *svgGradientFill) *svgGradientFill {
	if f == nil {
		return nil
	}
	copied := *f
	copied.color = r.color(f.color)
	if copied.gradient = r.gradient(f.gradient); copied.gradient != nil {
		pieces := float64((f.span[1] - f.span[0]) * float64(len(copied.gradient.stops)+1))
		r.image.filterWork += int64(float64(pieces * svgRecolorCost))
		if r.image.filterWork <= svgMaxFilterWork {
			copied.shading = copied.gradient.shadingDictionary(f.spanCoords, f.span[0], f.span[1], false)
		}
	}
	return &copied
}

func (r *svgRecoloring) pattern(f *svgPatternFill) *svgPatternFill {
	if f == nil {
		return nil
	}
	copied := *f
	copied.averaged, copied.unread, copied.mean, copied.meanAlpha = false, false, 0, 0.0
	if f.tile != nil {
		tile := r.tiles[f.tile]
		if tile == nil {
			tile = &svgTile{paths: r.paths(f.tile.paths), matrix: f.tile.matrix}
			r.tiles[f.tile] = tile
		}
		copied.tile = tile
	}
	return &copied
}

// picture returns the picture in the new colors: a JPEG through a function,
// and another with its pixels, or the colors of its palette, changed. A CMYK
// JPEG, and data that cannot be read, stay as they are.
func (r *svgRecoloring) picture(data *ImageData) *ImageData {
	if made := r.pictures[data]; made != nil {
		return made
	}
	size := int64(data.pixelWidth) * int64(data.pixelHeight)
	if data.imageType == imagetype.JPG {
		size = int64(len(data.data))
	}
	r.image.filterWork += svgRecolorPictureCost * size
	if r.image.filterWork > svgMaxFilterWork {
		return data
	}
	made := data
	copied := *data
	switch {
	case data.colorSpace == device.CMYK:
	case data.palette != nil:
		copied.palette = make([]byte, len(data.palette))
		for i := 0; i+2 < len(data.palette); i += 3 {
			c := r.color(int32(data.palette[i])<<16 | int32(data.palette[i+1])<<8 | int32(data.palette[i+2]))
			copied.palette[i], copied.palette[i+1], copied.palette[i+2] = byte(c>>16), byte(c>>8), byte(c)
		}
		made = &copied
	case data.colorSpace == device.Gray && data.bitsPerComponent <= 8:
		levels := 1 << data.bitsPerComponent
		for i := 0; i < levels; i++ {
			gray := int32(i * 255 / (levels - 1))
			c := r.color(gray<<16 | gray<<8 | gray)
			copied.palette = append(copied.palette, byte(c>>16), byte(c>>8), byte(c))
		}
		copied.colorSpace = device.RGB
		made = &copied
	case data.imageType == imagetype.JPG:
		r.image.filterWork += int64(8 * svgRecolorGrid * svgRecolorGrid * svgRecolorGrid * len(r.steps))
		samples := make([]byte, 0, 3*svgRecolorGrid*svgRecolorGrid*svgRecolorGrid)
		level := func(i int) int32 { return int32((i*255 + (svgRecolorGrid-1)/2) / (svgRecolorGrid - 1)) }
		for b := 0; b < svgRecolorGrid; b++ { // The red varies the fastest
			for g := 0; g < svgRecolorGrid; g++ {
				for red := 0; red < svgRecolorGrid; red++ {
					c := r.color(level(red)<<16 | level(g)<<8 | level(b))
					samples = append(samples, byte(c>>16), byte(c>>8), byte(c))
				}
			}
		}
		copied.recolor = svgDeflated(samples)
		made = &copied
	default:
		if pixels := r.pixels(data, &copied); pixels != nil {
			copied.data = svgDeflated(pixels)
			copied.colorSpace, copied.bitsPerComponent = device.RGB, 8
			copied.colorKeyMask, copied.decodeColors = nil, 0
			made = &copied
		}
	}
	r.pictures[data] = made
	return made
}

// pixels returns the pixels of a PNG of 16 bits, or of red, green and blue, a
// BMP or a WebP, in the new colors, and gives the copy the alpha of its transparent
// color, or returns nil for data that cannot be read.
func (r *svgRecoloring) pixels(data, copied *ImageData) []byte {
	w, h := data.pixelWidth, data.pixelHeight
	r.image.filterWork += int64(w) * int64(h) * 8 * int64(len(r.steps))
	if r.image.filterWork > svgMaxFilterWork {
		return nil
	}
	colors, size := 3, data.bitsPerComponent/8
	if data.colorSpace == device.Gray {
		colors = 1
	}
	row := w * colors * size
	filtered := 0 // The filter type of each row of a PNG
	if data.decodeColors != 0 {
		filtered = 1
	}
	samples, _, err := decompressor.InflateExact(data.data, h*(row+filtered))
	if err != nil || len(samples) != h*(row+filtered) {
		return nil
	}
	if filtered != 0 {
		samples = decompressor.ApplyPredictor(samples, 15, colors, data.bitsPerComponent, w)
		if len(samples) != h*row {
			return nil
		}
	}
	var alpha []byte
	if data.colorKeyMask != nil {
		alpha = make([]byte, w*h)
	}
	pixels := make([]byte, 3*w*h)
	// The colors made last, as most pixels are of a color of one near them
	var known [4096]int32
	var made [4096]int32
	for i := range known {
		known[i] = -1
	}
	for i := 0; i < w*h; i++ {
		at := i * colors * size
		c := int32(samples[at])
		if colors == 3 {
			c = c<<16 | int32(samples[at+size])<<8 | int32(samples[at+2*size])
		} else {
			c = c<<16 | c<<8 | c
		}
		slot := (c ^ c>>9) & 4095
		if known[slot] != c {
			known[slot], made[slot] = c, r.color(c)
		}
		to := made[slot]
		pixels[3*i], pixels[3*i+1], pixels[3*i+2] = byte(to>>16), byte(to>>8), byte(to)
		if alpha != nil {
			for k := 0; k < colors; k++ {
				sample := int(samples[at+k*size])
				if size == 2 {
					sample = sample<<8 | int(samples[at+k*size+1])
				}
				if sample != data.colorKeyMask[2*k] {
					alpha[i] = 255
				}
			}
		}
	}
	if alpha != nil {
		copied.alpha = svgDeflated(alpha)
	}
	return pixels
}
