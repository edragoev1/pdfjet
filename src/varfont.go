// varfont.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

// Floating point: every float multiplication in this file is wrapped in
// float64(...) on purpose, so that Go's arm64 compiler does not fuse it with
// an addition and round otherwise than amd64 and the other ports. Keep the
// wrapping; see "Floating point on ARM" in README.md. check-no-fma.sh fails
// if one is removed.

import (
	"math"
	"slices"
	"sort"
	"strconv"
	"strings"
	"unicode/utf16"
)

// InstanceFont returns a static font made from a variable font at the axis
// values given by their tags, such as {"wght": 350} for a weight between
// Light and Regular, or {"wght": 350, "wdth": 87.5}: a static .ttf from a
// variable TrueType font, a .ttf with an fvar and a gvar table, and a static
// .otf from a variable font of CFF2 outlines, a variable .otf, such as
// Source Serif 4. An axis not given keeps its default value, and a value
// outside an axis's range is taken as the nearest end of it, as in CSS. The
// result is an ordinary font file for NewFontFromBytes:
//
//	file, _ := os.ReadFile("IBMPlexSans[wdth,wght].ttf")
//	instance, err := pdfjet.InstanceFont(file, map[string]float32{"wght": 350})
//	font := pdfjet.NewFontFromBytes(pdf, instance)
//
// The outlines, the advance widths, the GPOS kerning and mark positions and
// the metrics of the MVAR table are those of the instance, and its
// characters map to the glyphs the font's rvrn feature swaps in at the
// values, as Fraunces' upright h, m, n and s with WONK 0; the PostScript
// name names it, as IBMPlexSansRoman_350wght, so two instances of one font
// are two fonts in the PDF. Hinting is left out, as viewers draw a PDF's
// text at any size. Making an instance takes a millisecond or two, 1.5 for
// IBM Plex Sans: a program that uses one many times keeps the bytes. An
// avar table of version 2 is refused.
func InstanceFont(fontFile []byte, axes map[string]float32) (instance []byte, err error) {
	defer func() {
		if r := recover(); r != nil {
			instance, err = nil, panicError(r)
		}
	}()
	font := parseVariableFont(fontFile)
	in := font.at(axes)
	// Used once: the instance moves the font's own glyphs
	in.glyphs, in.advance, in.lsb = font.glyphs, font.advance, font.lsb
	return in.instance(), nil
}

// varFontError is the error of a variable font that cannot be read.
type varFontError string

func (e varFontError) Error() string { return string(e) }

// badVarFont panics with the error of a variable font that is not valid.
func badVarFont(what string) {
	panic(varFontError("Invalid variable font: " + what + "."))
}

// sfntData is a table of a font, or the whole font, read with every offset
// checked: one outside it is an invalid font, never an index out of range.
type sfntData []byte

func (b sfntData) u8(at int) int {
	if at < 0 || at >= len(b) {
		badVarFont("an offset outside its table")
	}
	return int(b[at])
}

func (b sfntData) i8(at int) int { return int(int8(b.u8(at))) }

func (b sfntData) u16(at int) int {
	if at < 0 || at > len(b)-2 {
		badVarFont("an offset outside its table")
	}
	return int(b[at])<<8 | int(b[at+1])
}

func (b sfntData) i16(at int) int { return int(int16(b.u16(at))) }

// u32 returns the unsigned 32-bit number at the offset; one over 2^31, more
// than any font has bytes, is an invalid font, so that it fits an int of 32
// bits too.
func (b sfntData) u32(at int) int {
	v := uint32(b.u16(at))<<16 | uint32(b.u16(at+2))
	if v > math.MaxInt32 {
		badVarFont("an offset or a count too large")
	}
	return int(v)
}

func (b sfntData) i32(at int) int { return int(int32(uint32(b.u16(at))<<16 | uint32(b.u16(at+2)))) }

// f2dot14 returns the 2.14 fixed-point number at the offset. The compiler
// makes the division a multiplication, by 2^-14, which the conversion keeps
// from being fused with an addition.
func (b sfntData) f2dot14(at int) float64 { return float64(float64(b.i16(at)) / 16384) }

// fixed returns the 16.16 fixed-point number at the offset.
func (b sfntData) fixed(at int) float64 { return float64(float64(b.i32(at)) / 65536) }

// slice returns the bytes from start to end, which must be inside.
func (b sfntData) slice(start, end int) sfntData {
	if start < 0 || end < start || end > len(b) {
		badVarFont("a table or a record outside the font")
	}
	return b[start:end]
}

// otRound rounds to the nearest integer, halves up, as OpenType rounds the
// values of an instance.
func otRound(v float64) int {
	return int(math.Floor(v + 0.5))
}

// varAxis is an axis of the fvar table.
type varAxis struct {
	tag                string
	min, defValue, max float64
	value              float64 // The user's value, in the axis's range
	normalized         float64 // In -1..1, after avar
}

// varGlyph is a glyph of the glyf table: its outline as read, then moved to
// the instance.
type varGlyph struct {
	contours               int // -1 for a composite glyph, 0 for a glyph of no outline
	endPts                 []int
	onCurve                []bool
	x, y                   []int
	components             []varComponent
	xMin, yMin, xMax, yMax int
	// The left and right phantom points, which give the advance width
	pp1x, pp2x int
}

// varComponent is a component of a composite glyph.
type varComponent struct {
	flags      int
	gid        int
	arg1, arg2 int    // The offset, or the numbers of the points matched
	transform  []byte // The scale or the 2x2 matrix, as read
	a, b, c, d float64
}

// Flags of a component of a composite glyph.
const (
	argsAreWords          = 0x0001
	argsAreXYValues       = 0x0002
	weHaveAScale          = 0x0008
	moreComponents        = 0x0020
	weHaveAnXAndYScale    = 0x0040
	weHaveATwoByTwo       = 0x0080
	weHaveInstructions    = 0x0100
	overlapCompound       = 0x0400
	scaledComponentOffset = 0x0800
)

// fontInstancer makes the static instance of a variable font.
type fontInstancer struct {
	font    sfntData
	tables  map[string]sfntData
	axes    []varAxis
	coords  []float64 // The normalized coordinates, by the order of the fvar axes
	glyphs  []varGlyph
	advance []int
	lsb     []int
	// The bounds of each glyph's outline in the instance, composites
	// resolved, and the points of the outlines, nil for a glyph not yet
	// done; and how many points the composites have had
	bounds           [][4]int
	outlined         []bool
	boundsDone       []bool
	pointsX, pointsY [][]float64
	compositePoints  int
	cff2             *cff2Font // The CFF2 table of a variable .otf, nil for a .ttf
}

// parseVariableFont reads the tables and the glyphs of a variable font, which
// the instances at its coordinates (at) share.
func parseVariableFont(fontFile []byte) *fontInstancer {
	in := &fontInstancer{font: sfntData(fontFile)}
	in.readTables()
	if in.tables["CFF2"] != nil {
		if in.tables["fvar"] == nil {
			panic(varFontError("The font is not a variable font: it has no fvar table."))
		}
		for _, tag := range []string{"head", "hhea", "hmtx", "maxp"} {
			if in.tables[tag] == nil {
				badVarFont("no " + tag + " table")
			}
		}
		in.readAxes(nil) // Checks the axes
		in.axes = nil
		in.readCFF2Metrics()
		return in
	}
	if in.tables["fvar"] == nil || in.tables["gvar"] == nil {
		panic(varFontError("The font is not a variable font: it has no fvar table, or neither a gvar nor a CFF2 table."))
	}
	for _, tag := range []string{"head", "hhea", "hmtx", "maxp", "loca", "glyf"} {
		if in.tables[tag] == nil {
			badVarFont("no " + tag + " table")
		}
	}
	in.readAxes(nil) // Checks the axes
	in.axes = nil
	in.readGlyphs()
	return in
}

// at returns the instancer of the font at the axis values, with the font's
// tables and no glyphs: they are given it, its own copy (copyGlyphs) or the
// font's, which it moves.
func (font *fontInstancer) at(values map[string]float32) *fontInstancer {
	in := &fontInstancer{font: font.font, tables: font.tables, cff2: font.cff2}
	in.readAxes(values)
	in.applyAvar()
	in.coords = make([]float64, len(in.axes))
	for i := range in.axes {
		in.coords[i] = in.axes[i].normalized
	}
	return in
}

// copyGlyphs gives the instancer a copy of the font's glyphs and metrics,
// which the instance moves: their points and components in blocks of their
// own; the contours and the flags, which it does not change, shared.
func (in *fontInstancer) copyGlyphs(font *fontInstancer) {
	points, components := 0, 0
	for i := range font.glyphs {
		points += len(font.glyphs[i].x)
		components += len(font.glyphs[i].components)
	}
	ints := make([]int, 0, 2*points)
	parts := make([]varComponent, 0, components)
	in.glyphs = make([]varGlyph, len(font.glyphs))
	for i := range font.glyphs {
		g := font.glyphs[i]
		if len(g.x) > 0 {
			start := len(ints)
			ints = append(ints, g.x...)
			g.x = ints[start:len(ints):len(ints)]
			ints = append(ints, g.y...)
			g.y = ints[start+len(g.x) : len(ints) : len(ints)]
		}
		if len(g.components) > 0 {
			start := len(parts)
			parts = append(parts, g.components...)
			g.components = parts[start:len(parts):len(parts)]
		}
		in.glyphs[i] = g
	}
	in.advance = append([]int(nil), font.advance...)
	in.lsb = append([]int(nil), font.lsb...)
}

// readTables reads the table directory.
func (in *fontInstancer) readTables() {
	f := in.font
	version := f.u32(0)
	if version != 0x00010000 && version != 0x74727565 && version != 0x4F54544F {
		panic(varFontError("Not a TrueType or OpenType font."))
	}
	count := f.u16(4)
	in.tables = make(map[string]sfntData, count)
	for i := 0; i < count; i++ {
		record := 12 + 16*i
		tag := string(f.slice(record, record+4))
		offset := f.u32(record + 8)
		length := f.u32(record + 12)
		if length > len(f)-offset {
			badVarFont("the " + tag + " table outside the font")
		}
		in.tables[tag] = f.slice(offset, offset+length)
	}
}

// readAxes reads the axes of the fvar table and normalizes the values given,
// to -1 at the minimum, 0 at the default and 1 at the maximum of each axis.
func (in *fontInstancer) readAxes(values map[string]float32) {
	fvar := in.tables["fvar"]
	axesOffset := fvar.u16(4)
	count := fvar.u16(8)
	size := fvar.u16(10)
	if size < 20 || count == 0 {
		badVarFont("an fvar table with no axes")
	}
	used := 0
	for i := 0; i < count; i++ {
		record := axesOffset + i*size
		axis := varAxis{
			tag:      string(fvar.slice(record, record+4)),
			min:      fvar.fixed(record + 4),
			defValue: fvar.fixed(record + 8),
			max:      fvar.fixed(record + 12),
		}
		if axis.min > axis.defValue || axis.defValue > axis.max {
			badVarFont("the axis " + axis.tag + " has its default outside its range")
		}
		axis.value = axis.defValue
		if v, ok := values[strings.TrimRight(axis.tag, " ")]; ok {
			used++
			if math.IsNaN(float64(v)) {
				panic(varFontError("The value of the axis " + axis.tag + " is not a number."))
			}
			axis.value = min(max(float64(v), axis.min), axis.max)
		}
		switch {
		case axis.value < axis.defValue:
			axis.normalized = (axis.value - axis.defValue) / (axis.defValue - axis.min)
		case axis.value > axis.defValue:
			axis.normalized = (axis.value - axis.defValue) / (axis.max - axis.defValue)
		}
		in.axes = append(in.axes, axis)
	}
	if used < len(values) {
		var tags []string
		for _, axis := range in.axes {
			tags = append(tags, strings.TrimRight(axis.tag, " "))
		}
		var unknown []string
		for tag := range values {
			if !slices.Contains(tags, tag) {
				unknown = append(unknown, tag)
			}
		}
		sort.Strings(unknown)
		panic(varFontError("The font has no axis " + strings.Join(unknown, ", ") + ": its axes are " +
			strings.Join(tags, ", ") + "."))
	}
}

// applyAvar maps the normalized values through the segments of the avar
// table, then rounds them to 2.14 fixed point, as the coordinates of the
// variation tables are.
func (in *fontInstancer) applyAvar() {
	avar := in.tables["avar"]
	if avar != nil {
		if avar.u16(0) != 1 {
			panic(varFontError("The font's avar table is of version " + strconv.Itoa(avar.u16(0)) +
				": PDFjet reads version 1."))
		}
		if avar.u16(6) != len(in.axes) {
			badVarFont("an avar table not of the axes of the fvar table")
		}
		at := 8
		for i := range in.axes {
			count := avar.u16(at)
			v := in.axes[i].normalized
			mapped := v
			for j := 0; j < count; j++ {
				from := avar.f2dot14(at + 2 + 4*j)
				to := avar.f2dot14(at + 4 + 4*j)
				if v == from {
					mapped = to
					break
				}
				if v < from {
					if j > 0 {
						fromBefore := avar.f2dot14(at + 4*j - 2)
						toBefore := avar.f2dot14(at + 4*j)
						if from > fromBefore {
							mapped = toBefore + float64((v-fromBefore)*(to-toBefore))/(from-fromBefore)
						}
					}
					break
				}
			}
			in.axes[i].normalized = mapped
			at += 2 + 4*count
		}
	}
	for i := range in.axes {
		in.axes[i].normalized = float64(otRound(float64(in.axes[i].normalized*16384))) / 16384
	}
}

// instance returns the font of the instance.
func (in *fontInstancer) instance() []byte {
	if in.cff2 != nil {
		return in.cff2Instance()
	}
	in.moveGlyphs()
	tables := make(map[string][]byte)
	for tag, table := range in.tables {
		if !dropFromInstance[tag] {
			tables[tag] = table
		}
	}
	glyf, loca := in.writeGlyphs()
	tables["glyf"] = glyf
	tables["loca"] = loca
	tables["hmtx"] = in.writeHmtx()
	tables["head"] = in.writeHead()
	tables["hhea"] = in.writeHhea()
	tables["maxp"] = in.writeMaxp()
	in.patchMetrics(tables)
	if gpos := in.tables["GPOS"]; gpos != nil {
		tables["GPOS"] = in.patchGpos(gpos)
	}
	if name := in.tables["name"]; name != nil {
		tables["name"] = in.writeName(name)
	}
	if cmap := in.rvrnCmap(); cmap != nil {
		tables["cmap"] = cmap
	}
	return writeSfnt(tables)
}

// dropFromInstance are the tables an instance leaves out: those of the
// variations, those of the hinting, and those of metrics for devices or
// vertical text that the instance would not keep true.
var dropFromInstance = map[string]bool{
	"fvar": true, "gvar": true, "avar": true, "HVAR": true, "VVAR": true, "MVAR": true, "STAT": true,
	"cvar": true, "fpgm": true, "prep": true, "cvt ": true, "gasp": true,
	"hdmx": true, "LTSH": true, "VDMX": true, "vhea": true, "vmtx": true, "VORG": true, "DSIG": true,
}

// readGlyphs reads the glyphs of the glyf table and their metrics.
func (in *fontInstancer) readGlyphs() {
	head, maxp, hhea, hmtx := in.tables["head"], in.tables["maxp"], in.tables["hhea"], in.tables["hmtx"]
	loca, glyf := in.tables["loca"], in.tables["glyf"]
	numGlyphs := maxp.u16(4)
	longLoca := head.i16(50) == 1
	in.glyphs = make([]varGlyph, numGlyphs)
	in.advance = make([]int, numGlyphs)
	in.lsb = make([]int, numGlyphs)
	numMetrics := hhea.u16(34)
	if numMetrics == 0 {
		badVarFont("no horizontal metrics")
	}
	var arena glyphArena
	for gid := 0; gid < numGlyphs; gid++ {
		if gid < numMetrics {
			in.advance[gid] = hmtx.u16(4 * gid)
			in.lsb[gid] = hmtx.i16(4*gid + 2)
		} else {
			in.advance[gid] = in.advance[numMetrics-1]
			in.lsb[gid] = hmtx.i16(4*numMetrics + 2*(gid-numMetrics))
		}
		var start, end int
		if longLoca {
			start, end = loca.u32(4*gid), loca.u32(4*gid+4)
		} else {
			start, end = 2*loca.u16(2*gid), 2*loca.u16(2*gid+2)
		}
		if start == end {
			continue
		}
		in.glyphs[gid] = arena.readVarGlyph(glyf.slice(start, end))
	}
}

// glyphArena gives the glyphs their contours, points and flags from blocks
// shared by many glyphs, a few allocations for a font rather than five for
// each glyph.
type glyphArena struct {
	ints  []int
	bools []bool
	flags []byte // The flags of the glyph being read
}

const glyphArenaBlock = 1 << 14

func (a *glyphArena) takeInts(n int) []int {
	if len(a.ints) < n {
		a.ints = make([]int, max(n, glyphArenaBlock))
	}
	s := a.ints[:n:n]
	a.ints = a.ints[n:]
	return s
}

func (a *glyphArena) takeBools(n int) []bool {
	if len(a.bools) < n {
		a.bools = make([]bool, max(n, glyphArenaBlock))
	}
	s := a.bools[:n:n]
	a.bools = a.bools[n:]
	return s
}

// readVarGlyph reads the outline of a glyph.
func (a *glyphArena) readVarGlyph(g sfntData) varGlyph {
	glyph := varGlyph{contours: g.i16(0), xMin: g.i16(2), yMin: g.i16(4), xMax: g.i16(6), yMax: g.i16(8)}
	if glyph.contours < 0 {
		glyph.contours = -1
		at := 10
		for {
			c := varComponent{flags: g.u16(at), gid: g.u16(at + 2), a: 1, d: 1}
			at += 4
			switch {
			case c.flags&argsAreWords != 0 && c.flags&argsAreXYValues != 0:
				c.arg1, c.arg2 = g.i16(at), g.i16(at+2)
				at += 4
			case c.flags&argsAreWords != 0:
				c.arg1, c.arg2 = g.u16(at), g.u16(at+2)
				at += 4
			case c.flags&argsAreXYValues != 0:
				c.arg1, c.arg2 = g.i8(at), g.i8(at+1)
				at += 2
			default:
				c.arg1, c.arg2 = g.u8(at), g.u8(at+1)
				at += 2
			}
			size := 0
			switch {
			case c.flags&weHaveAScale != 0:
				size = 2
				c.a = g.f2dot14(at)
				c.d = c.a
			case c.flags&weHaveAnXAndYScale != 0:
				size = 4
				c.a, c.d = g.f2dot14(at), g.f2dot14(at+2)
			case c.flags&weHaveATwoByTwo != 0:
				size = 8
				c.a, c.b, c.c, c.d = g.f2dot14(at), g.f2dot14(at+2), g.f2dot14(at+4), g.f2dot14(at+6)
			}
			c.transform = g.slice(at, at+size)
			at += size
			glyph.components = append(glyph.components, c)
			if c.flags&moreComponents == 0 {
				break
			}
		}
		return glyph
	}
	n := 0
	glyph.endPts = a.takeInts(glyph.contours)
	for i := range glyph.endPts {
		glyph.endPts[i] = g.u16(10 + 2*i)
		if i > 0 && glyph.endPts[i] <= glyph.endPts[i-1] {
			badVarFont("a glyph whose contours end out of order")
		}
		n = glyph.endPts[i] + 1
	}
	at := 12 + 2*glyph.contours
	at += g.u16(at - 2) // The instructions, left out
	flags := a.flags[:0]
	defer func() { a.flags = flags }()
	for len(flags) < n {
		f := byte(g.u8(at))
		at++
		flags = append(flags, f)
		if f&0x08 != 0 {
			repeat := g.u8(at)
			at++
			for r := 0; r < repeat && len(flags) < n; r++ {
				flags = append(flags, f)
			}
		}
	}
	glyph.onCurve = a.takeBools(n)
	glyph.x = a.takeInts(n)
	glyph.y = a.takeInts(n)
	v := 0
	for i, f := range flags {
		glyph.onCurve[i] = f&0x01 != 0
		switch {
		case f&0x02 != 0 && f&0x10 != 0:
			v += g.u8(at)
			at++
		case f&0x02 != 0:
			v -= g.u8(at)
			at++
		case f&0x10 == 0:
			v += g.i16(at)
			at += 2
		}
		glyph.x[i] = v
	}
	v = 0
	for i, f := range flags {
		switch {
		case f&0x04 != 0 && f&0x20 != 0:
			v += g.u8(at)
			at++
		case f&0x04 != 0:
			v -= g.u8(at)
			at++
		case f&0x20 == 0:
			v += g.i16(at)
			at += 2
		}
		glyph.y[i] = v
	}
	return glyph
}

// moveGlyphs moves the points of every glyph, the offsets of the components
// of the composites and the phantom points by the deltas of the gvar table,
// then takes the advance widths from the phantom points and the bounds from
// the outlines.
func (in *fontInstancer) moveGlyphs() {
	gvar := newGvarReader(in.tables["gvar"], len(in.axes), len(in.glyphs))
	for gid := range in.glyphs {
		glyph := &in.glyphs[gid]
		n := len(glyph.x)
		if glyph.contours < 0 {
			n = len(glyph.components)
		}
		// The phantom points: the origin and the advance, then the
		// vertical ones, whose deltas are read and not used
		pp1x := glyph.xMin - in.lsb[gid]
		pp2x := pp1x + in.advance[gid]
		dx, dy := gvar.deltas(gid, in.coords, glyph, n+4)
		if dx == nil {
			glyph.pp1x, glyph.pp2x = pp1x, pp2x
			continue
		}
		if glyph.contours < 0 {
			for i := range glyph.components {
				c := &glyph.components[i]
				if c.flags&argsAreXYValues != 0 {
					c.arg1 = otRound(float64(c.arg1) + dx[i])
					c.arg2 = otRound(float64(c.arg2) + dy[i])
				}
			}
		} else {
			for i := range glyph.x {
				glyph.x[i] = otRound(float64(glyph.x[i]) + dx[i])
				glyph.y[i] = otRound(float64(glyph.y[i]) + dy[i])
			}
		}
		glyph.pp1x = otRound(float64(pp1x) + dx[n])
		glyph.pp2x = otRound(float64(pp2x) + dx[n+1])
	}
	in.bounds = make([][4]int, len(in.glyphs))
	in.outlined = make([]bool, len(in.glyphs))
	in.boundsDone = make([]bool, len(in.glyphs))
	in.pointsX = make([][]float64, len(in.glyphs))
	in.pointsY = make([][]float64, len(in.glyphs))
	for gid := range in.glyphs {
		in.glyphBounds(gid, 0)
	}
	for gid := range in.glyphs {
		glyph := &in.glyphs[gid]
		in.advance[gid] = max(glyph.pp2x-glyph.pp1x, 0)
		in.lsb[gid] = in.bounds[gid][0] - glyph.pp1x
		if glyph.contours == 0 {
			in.lsb[gid] = -glyph.pp1x
		}
	}
}

// maxComponentDepth is how deep composite glyphs may nest, far more than
// fonts do; deeper is a loop in an invalid font.
const maxComponentDepth = 16

// maxCompositePoints is how many points the composite glyphs of a font may
// have in all, their components placed: 2^21, where those of Alegreya, the
// most of the fonts tried, have 105,386, and those of Cascadia Mono 68,916.
// A component is read once and placed many times, so an invalid font of
// composites of composites would have billions.
const maxCompositePoints = 1 << 21

// glyphBounds sets the bounds of the glyph in the instance, and returns
// false for a glyph of no outline, whose bounds are 0. Those of a simple
// glyph are those of its points; those of a composite whose components are
// moved and not transformed, nearly all of them, are those of its components
// moved; the points of any other composite are placed, then measured.
func (in *fontInstancer) glyphBounds(gid, depth int) ([4]int, bool) {
	if in.boundsDone[gid] {
		return in.bounds[gid], in.outlined[gid]
	}
	if depth > maxComponentDepth {
		badVarFont("composite glyphs nested too deep, or in a loop")
	}
	glyph := &in.glyphs[gid]
	var b [4]int
	outlined := false
	switch {
	case glyph.contours > 0:
		b = [4]int{glyph.x[0], glyph.y[0], glyph.x[0], glyph.y[0]}
		for i := range glyph.x {
			b[0], b[2] = min(b[0], glyph.x[i]), max(b[2], glyph.x[i])
			b[1], b[3] = min(b[1], glyph.y[i]), max(b[3], glyph.y[i])
		}
		outlined = true
	case glyph.contours < 0 && movedOnly(glyph):
		for _, c := range glyph.components {
			if c.gid >= len(in.glyphs) {
				badVarFont("a component that is not a glyph of the font")
			}
			cb, ok := in.glyphBounds(c.gid, depth+1)
			if !ok {
				continue
			}
			cb = [4]int{cb[0] + c.arg1, cb[1] + c.arg2, cb[2] + c.arg1, cb[3] + c.arg2}
			if !outlined {
				b, outlined = cb, true
				continue
			}
			b = [4]int{min(b[0], cb[0]), min(b[1], cb[1]), max(b[2], cb[2]), max(b[3], cb[3])}
		}
	case glyph.contours < 0:
		xs, ys := in.glyphPoints(gid, depth)
		if len(xs) > 0 {
			xMin, yMin, xMax, yMax := xs[0], ys[0], xs[0], ys[0]
			for i := range xs {
				xMin, xMax = min(xMin, xs[i]), max(xMax, xs[i])
				yMin, yMax = min(yMin, ys[i]), max(yMax, ys[i])
			}
			b = [4]int{otRound(xMin), otRound(yMin), otRound(xMax), otRound(yMax)}
			outlined = true
		}
	}
	in.bounds[gid], in.outlined[gid], in.boundsDone[gid] = b, outlined, true
	return b, outlined
}

// movedOnly returns true for a composite glyph whose components are all
// moved by an offset, not scaled nor matched by their points.
func movedOnly(glyph *varGlyph) bool {
	for _, c := range glyph.components {
		if c.flags&argsAreXYValues == 0 || c.flags&(weHaveAScale|weHaveAnXAndYScale|weHaveATwoByTwo) != 0 {
			return false
		}
	}
	return true
}

// glyphPoints returns the points of the glyph's outline in the instance,
// those of its components placed and transformed. They are kept, for each
// composite that uses the glyph, and must not be changed.
func (in *fontInstancer) glyphPoints(gid, depth int) (xs, ys []float64) {
	if in.pointsX[gid] != nil {
		return in.pointsX[gid], in.pointsY[gid]
	}
	if depth > maxComponentDepth {
		badVarFont("composite glyphs nested too deep, or in a loop")
	}
	glyph := &in.glyphs[gid]
	if glyph.contours >= 0 {
		xs = make([]float64, len(glyph.x))
		ys = make([]float64, len(glyph.y))
		for i := range glyph.x {
			xs[i], ys[i] = float64(glyph.x[i]), float64(glyph.y[i])
		}
	} else {
		xs, ys = []float64{}, []float64{}
	}
	for _, c := range glyph.components {
		if c.gid >= len(in.glyphs) {
			badVarFont("a component that is not a glyph of the font")
		}
		cx, cy := in.glyphPoints(c.gid, depth+1)
		in.compositePoints += len(cx)
		if in.compositePoints > maxCompositePoints {
			badVarFont("composite glyphs of too many points")
		}
		var dx, dy float64
		if c.flags&argsAreXYValues != 0 {
			dx, dy = float64(c.arg1), float64(c.arg2)
			if c.flags&scaledComponentOffset != 0 {
				dx, dy = float64(c.a*dx)+float64(c.c*dy), float64(c.b*dx)+float64(c.d*dy)
			}
		} else {
			if c.arg1 >= len(xs) || c.arg2 >= len(cx) {
				badVarFont("a component that matches a point it has not")
			}
			x, y := cx[c.arg2], cy[c.arg2]
			dx = xs[c.arg1] - (float64(c.a*x) + float64(c.c*y))
			dy = ys[c.arg1] - (float64(c.b*x) + float64(c.d*y))
		}
		for i := range cx {
			x, y := cx[i], cy[i]
			xs = append(xs, float64(c.a*x)+float64(c.c*y)+dx)
			ys = append(ys, float64(c.b*x)+float64(c.d*y)+dy)
		}
	}
	in.pointsX[gid], in.pointsY[gid] = xs, ys
	return xs, ys
}

// gvarWorkPerByte is how many points the tuples of a gvar table may move in
// all for each of its bytes, and for each of 65,536 more: the fonts tried,
// Alegreya the most, move fewer than half a point for each byte. A tuple of
// a few bytes can give a delta to every point of its glyph, and an invalid
// font of thousands of such tuples for glyphs of thousands of points would
// take minutes.
const gvarWorkPerByte = 16

// gvarReader reads the deltas of the glyphs from the gvar table.
type gvarReader struct {
	t            sfntData
	axisCount    int
	sharedTuples int // Offset of the shared tuples
	sharedCount  int
	glyphCount   int
	long         bool
	dataStart    int
	// The work left: each tuple applied costs the points of its glyph
	work int
	// Buffers, used again for each glyph and each tuple
	dx, dy, tx, ty         []float64
	touched                []bool
	xs, ys, shared, points []int
	peak, start, end       []float64
}

// floats returns the buffer, n zeros long.
func floats(buf *[]float64, n int) []float64 {
	if cap(*buf) < n {
		*buf = make([]float64, n)
	}
	*buf = (*buf)[:n]
	clear(*buf)
	return *buf
}

func newGvarReader(t sfntData, axisCount, numGlyphs int) *gvarReader {
	if t.u16(0) != 1 {
		badVarFont("a gvar table of an unknown version")
	}
	g := &gvarReader{
		t: t, axisCount: t.u16(4), sharedCount: t.u16(6), sharedTuples: t.u32(8),
		glyphCount: t.u16(12), long: t.u16(14)&1 != 0, dataStart: t.u32(16),
		work: gvarWorkPerByte*len(t) + gvarWorkPerByte<<16,
	}
	if g.axisCount != axisCount {
		badVarFont("a gvar table not of the axes of the fvar table")
	}
	if g.glyphCount != numGlyphs {
		badVarFont("a gvar table not of the glyphs of the font")
	}
	g.peak = make([]float64, g.axisCount)
	g.start = make([]float64, g.axisCount)
	g.end = make([]float64, g.axisCount)
	return g
}

// glyphData returns the glyph's variation data, empty for a glyph of none.
func (g *gvarReader) glyphData(gid int) sfntData {
	var start, end int
	if g.long {
		start, end = g.t.u32(20+4*gid), g.t.u32(24+4*gid)
	} else {
		start, end = 2*g.t.u16(20+2*gid), 2*g.t.u16(22+2*gid)
	}
	if start >= end {
		return nil
	}
	return g.t.slice(g.dataStart+start, g.dataStart+end)
}

// deltas returns the deltas of the n points of the glyph, its phantom points
// last, at the coordinates; nil for a glyph that does not vary. They are in
// buffers of the reader, which the next glyph uses again.
func (g *gvarReader) deltas(gid int, coords []float64, glyph *varGlyph, n int) (dx, dy []float64) {
	data := g.glyphData(gid)
	if len(data) == 0 {
		return nil, nil
	}
	count := data.u16(0)
	sharedPointNumbers := count&0x8000 != 0
	count &= 0x0FFF
	at := data.u16(2) // The serialized data
	var sharedPoints []int
	sharedAll := false
	if sharedPointNumbers {
		sharedPoints, sharedAll, at = readPackedPoints(data, at, g.shared[:0])
		g.shared = sharedPoints
	}
	dx, dy = floats(&g.dx, n), floats(&g.dy, n)
	header := 4
	peak, start, end := g.peak, g.start, g.end
	for i := 0; i < count; i++ {
		size := data.u16(header)
		index := data.u16(header + 2)
		header += 4
		if index&0x8000 != 0 {
			for a := range peak {
				peak[a] = data.f2dot14(header + 2*a)
			}
			header += 2 * g.axisCount
		} else {
			shared := index & 0x0FFF
			if shared >= g.sharedCount {
				badVarFont("a tuple that is not one of the shared tuples")
			}
			for a := range peak {
				peak[a] = g.t.f2dot14(g.sharedTuples + 2*(shared*g.axisCount+a))
			}
		}
		intermediate := index&0x4000 != 0
		if intermediate {
			for a := range start {
				start[a] = data.f2dot14(header + 2*a)
				end[a] = data.f2dot14(header + 2*(g.axisCount+a))
			}
			header += 4 * g.axisCount
		}
		tuple := data.slice(at, at+size)
		at += size
		scalar := tupleScalar(coords, peak, start, end, intermediate)
		if scalar == 0 {
			continue
		}
		g.work -= n
		if g.work < 0 {
			badVarFont("a gvar table of more deltas than its size can hold")
		}
		points, all := sharedPoints, sharedAll
		p := 0
		if index&0x2000 != 0 {
			points, all, p = readPackedPoints(tuple, p, g.points[:0])
			g.points = points
		}
		deltaCount := len(points)
		if all {
			deltaCount = n
		}
		xs, p := readPackedDeltas(tuple, p, deltaCount, g.xs[:0])
		ys, _ := readPackedDeltas(tuple, p, deltaCount, g.ys[:0])
		g.xs, g.ys = xs, ys
		if all {
			for j := 0; j < n; j++ {
				dx[j] += float64(scalar * float64(xs[j]))
				dy[j] += float64(scalar * float64(ys[j]))
			}
			continue
		}
		tx, ty := floats(&g.tx, n), floats(&g.ty, n)
		if cap(g.touched) < n {
			g.touched = make([]bool, n)
		}
		touched := g.touched[:n]
		clear(touched)
		for j, point := range points {
			if point < n {
				tx[point], ty[point] = float64(xs[j]), float64(ys[j])
				touched[point] = true
			}
		}
		if glyph.contours > 0 {
			inferDeltas(tx, ty, touched, glyph)
		}
		for j := 0; j < n; j++ {
			dx[j] += float64(scalar * tx[j])
			dy[j] += float64(scalar * ty[j])
		}
	}
	return dx, dy
}

// tupleScalar returns how much of a tuple's deltas apply at the coordinates:
// 1 at its peak, down to 0 at the ends of its region, the product of that of
// each axis.
func tupleScalar(coords, peak, start, end []float64, intermediate bool) float64 {
	scalar := 1.0
	for a, v := range coords {
		p := peak[a]
		if p == 0 || v == p {
			continue
		}
		lower, upper := min(0, p), max(0, p)
		if intermediate {
			lower, upper = start[a], end[a]
			if lower > p || p > upper || (lower < 0 && upper > 0) {
				continue // An invalid region: the axis does not limit it
			}
		}
		if v <= lower || v >= upper {
			return 0
		}
		if v < p {
			scalar = float64(scalar * (v - lower) / (p - lower))
		} else {
			scalar = float64(scalar * (upper - v) / (upper - p))
		}
	}
	return scalar
}

// readPackedPoints reads packed point numbers at the offset, appended to
// points; all is true for the count 0, all the points of the glyph.
func readPackedPoints(b sfntData, at int, points []int) (_ []int, all bool, next int) {
	count := b.u8(at)
	at++
	if count == 0 {
		return nil, true, at
	}
	if count&0x80 != 0 {
		count = (count&0x7F)<<8 | b.u8(at)
		at++
	}
	point := 0
	start := len(points)
	for len(points)-start < count {
		control := b.u8(at)
		at++
		run := control&0x7F + 1
		for j := 0; j < run && len(points)-start < count; j++ {
			if control&0x80 != 0 {
				point += b.u16(at)
				at += 2
			} else {
				point += b.u8(at)
				at++
			}
			points = append(points, point)
		}
	}
	return points, false, at
}

// readPackedDeltas reads count packed deltas at the offset into deltas,
// which it empties first.
func readPackedDeltas(b sfntData, at, count int, deltas []int) (_ []int, next int) {
	deltas = deltas[:0]
	for len(deltas) < count {
		control := b.u8(at)
		at++
		run := control&0x3F + 1
		for j := 0; j < run && len(deltas) < count; j++ {
			switch control & 0xC0 {
			case 0x80:
				deltas = append(deltas, 0)
			case 0x40:
				deltas = append(deltas, b.i16(at))
				at += 2
			case 0xC0:
				deltas = append(deltas, b.i32(at))
				at += 4
			default:
				deltas = append(deltas, b.i8(at))
				at++
			}
		}
	}
	return deltas, at
}

// inferDeltas gives the points of each contour that a tuple's deltas leave
// out deltas of their own, interpolated from the points on either side of
// them that have one (IUP in the gvar table of the OpenType specification).
// A contour of no point given keeps its points still.
func inferDeltas(tx, ty []float64, touched []bool, glyph *varGlyph) {
	start := 0
	for _, end := range glyph.endPts {
		var refs []int
		for i := start; i <= end; i++ {
			if touched[i] {
				refs = append(refs, i)
			}
		}
		if len(refs) > 0 && len(refs) <= end-start {
			for r, ref := range refs {
				next := refs[(r+1)%len(refs)]
				// The points after ref up to next, round the contour
				for i := ref + 1; ; i++ {
					if i > end {
						i = start
					}
					if i == next {
						break
					}
					tx[i] = inferDelta(glyph.x[i], glyph.x[ref], glyph.x[next], tx[ref], tx[next])
					ty[i] = inferDelta(glyph.y[i], glyph.y[ref], glyph.y[next], ty[ref], ty[next])
				}
			}
		}
		start = end + 1
	}
}

// inferDelta returns the delta of a point at v between two points at v1 and
// v2 whose deltas are d1 and d2: theirs when it is outside them, else in
// proportion.
func inferDelta(v, v1, v2 int, d1, d2 float64) float64 {
	if v1 == v2 {
		if d1 == d2 {
			return d1
		}
		return 0
	}
	if v1 > v2 {
		v1, v2, d1, d2 = v2, v1, d2, d1
	}
	if v <= v1 {
		return d1
	}
	if v >= v2 {
		return d2
	}
	return d1 + float64(float64(v-v1)*(d2-d1))/float64(v2-v1)
}

// writeGlyphs returns the glyf and the loca table of the instance: long
// offsets, no instructions, and the overlap flag of each glyph set, as an
// instance's contours may overlap.
func (in *fontInstancer) writeGlyphs() (glyf, loca []byte) {
	loca = make([]byte, 0, 4*(len(in.glyphs)+1))
	glyf = make([]byte, 0, len(in.tables["glyf"]))
	var buffers glyphBuffers
	for gid := range in.glyphs {
		loca = appendU32(loca, len(glyf))
		glyph := &in.glyphs[gid]
		if glyph.contours == 0 {
			continue
		}
		b := in.bounds[gid]
		glyf = appendU16(glyf, glyph.contours&0xFFFF)
		for _, v := range b {
			glyf = appendU16(glyf, clampInt16(v))
		}
		if glyph.contours < 0 {
			for i, c := range glyph.components {
				flags := c.flags &^ weHaveInstructions
				if i == 0 {
					flags |= overlapCompound
				}
				if c.flags&argsAreXYValues != 0 {
					flags |= argsAreWords
				}
				glyf = appendU16(glyf, flags)
				glyf = appendU16(glyf, c.gid)
				switch {
				case c.flags&argsAreXYValues != 0:
					glyf = appendU16(glyf, clampInt16(c.arg1))
					glyf = appendU16(glyf, clampInt16(c.arg2))
				case c.flags&argsAreWords != 0:
					glyf = appendU16(glyf, c.arg1)
					glyf = appendU16(glyf, c.arg2)
				default:
					glyf = append(glyf, byte(c.arg1), byte(c.arg2))
				}
				glyf = append(glyf, c.transform...)
			}
		} else {
			glyf = buffers.appendSimpleGlyph(glyf, glyph)
		}
		for len(glyf)%4 != 0 {
			glyf = append(glyf, 0)
		}
	}
	loca = appendU32(loca, len(glyf))
	return glyf, loca
}

// appendSimpleGlyph appends the contours, the flags and the coordinates of a
// simple glyph, after its header.
// glyphBuffers are the flags and the coordinates of a simple glyph, used
// again for each.
type glyphBuffers struct {
	flags, xs, ys []byte
}

func (buffers *glyphBuffers) appendSimpleGlyph(glyf []byte, glyph *varGlyph) []byte {
	for _, end := range glyph.endPts {
		glyf = appendU16(glyf, end)
	}
	glyf = appendU16(glyf, 0) // No instructions
	n := len(glyph.x)
	if cap(buffers.flags) < n {
		buffers.flags = make([]byte, n)
	}
	flags := buffers.flags[:n]
	xs, ys := buffers.xs[:0], buffers.ys[:0]
	defer func() { buffers.xs, buffers.ys = xs, ys }()
	lastX, lastY := 0, 0
	for i := 0; i < n; i++ {
		var f byte
		if glyph.onCurve[i] {
			f = 0x01
		}
		if i == 0 {
			f |= 0x40 // OVERLAP_SIMPLE
		}
		dx, dy := glyph.x[i]-lastX, glyph.y[i]-lastY
		lastX, lastY = glyph.x[i], glyph.y[i]
		switch {
		case dx == 0:
			f |= 0x10
		case dx > -256 && dx < 256:
			f |= 0x02
			if dx > 0 {
				f |= 0x10
				xs = append(xs, byte(dx))
			} else {
				xs = append(xs, byte(-dx))
			}
		default:
			xs = appendU16(xs, clampInt16(dx))
		}
		switch {
		case dy == 0:
			f |= 0x20
		case dy > -256 && dy < 256:
			f |= 0x04
			if dy > 0 {
				f |= 0x20
				ys = append(ys, byte(dy))
			} else {
				ys = append(ys, byte(-dy))
			}
		default:
			ys = appendU16(ys, clampInt16(dy))
		}
		flags[i] = f
	}
	for i := 0; i < n; {
		repeat := 0
		for i+repeat+1 < n && flags[i+repeat+1] == flags[i] && repeat < 255 {
			repeat++
		}
		if repeat > 0 {
			glyf = append(glyf, flags[i]|0x08, byte(repeat))
		} else {
			glyf = append(glyf, flags[i])
		}
		i += repeat + 1
	}
	glyf = append(glyf, xs...)
	return append(glyf, ys...)
}

// clampInt16 returns the value as the 16 bits of an int16, the nearest end
// of its range for one outside it.
func clampInt16(v int) int {
	return min(max(v, math.MinInt16), math.MaxInt16) & 0xFFFF
}

func appendU16(b []byte, v int) []byte { return append(b, byte(v>>8), byte(v)) }

func appendU32(b []byte, v int) []byte {
	return append(b, byte(v>>24), byte(v>>16), byte(v>>8), byte(v))
}

func putU16(b []byte, at, v int) {
	b[at], b[at+1] = byte(v>>8), byte(v)
}

// writeHmtx returns the hmtx table of the instance, a metric for each glyph.
func (in *fontInstancer) writeHmtx() []byte {
	hmtx := make([]byte, 0, 4*len(in.glyphs))
	for gid := range in.glyphs {
		hmtx = appendU16(hmtx, min(in.advance[gid], 0xFFFF))
		hmtx = appendU16(hmtx, clampInt16(in.lsb[gid]))
	}
	return hmtx
}

// writeHead returns the head table of the instance: the bounds of all its
// glyphs, long loca offsets, and its checksum adjustment 0 until the font is
// written.
func (in *fontInstancer) writeHead() []byte {
	head := append([]byte(nil), in.tables["head"]...)
	if len(head) < 54 {
		badVarFont("a head table too short")
	}
	first := true
	var b [4]int
	for gid, glyph := range in.glyphs {
		if glyph.contours == 0 {
			continue
		}
		g := in.bounds[gid]
		if first {
			b, first = g, false
			continue
		}
		b = [4]int{min(b[0], g[0]), min(b[1], g[1]), max(b[2], g[2]), max(b[3], g[3])}
	}
	for i, v := range b {
		putU16(head, 36+2*i, clampInt16(v))
	}
	putU16(head, 50, 1)
	head[8], head[9], head[10], head[11] = 0, 0, 0, 0
	return head
}

// writeHhea returns the hhea table of the instance, with the extents of its
// metrics.
func (in *fontInstancer) writeHhea() []byte {
	hhea := append([]byte(nil), in.tables["hhea"]...)
	if len(hhea) < 36 {
		badVarFont("an hhea table too short")
	}
	advanceMax, minLsb, minRsb, maxExtent := 0, math.MaxInt32, math.MaxInt32, math.MinInt32
	for gid, glyph := range in.glyphs {
		advanceMax = max(advanceMax, in.advance[gid])
		if glyph.contours == 0 {
			continue
		}
		width := in.bounds[gid][2] - in.bounds[gid][0]
		minLsb = min(minLsb, in.lsb[gid])
		minRsb = min(minRsb, in.advance[gid]-in.lsb[gid]-width)
		maxExtent = max(maxExtent, in.lsb[gid]+width)
	}
	if minLsb == math.MaxInt32 {
		minLsb, minRsb, maxExtent = 0, 0, 0
	}
	putU16(hhea, 10, min(advanceMax, 0xFFFF))
	putU16(hhea, 12, clampInt16(minLsb))
	putU16(hhea, 14, clampInt16(minRsb))
	putU16(hhea, 16, clampInt16(maxExtent))
	putU16(hhea, 34, len(in.glyphs))
	return hhea
}

// writeMaxp returns the maxp table of the instance, of no instructions.
func (in *fontInstancer) writeMaxp() []byte {
	maxp := append([]byte(nil), in.tables["maxp"]...)
	if len(maxp) >= 32 {
		putU16(maxp, 26, 0) // maxSizeOfInstructions
	}
	return maxp
}

// mvarFields are the tables and the offsets of the values the MVAR table
// varies, by their tags. Those in the hhea table and the post table are the
// caret and the underline; those in the OS/2 table that only its version 2
// has are marked by an offset of 86 and over.
var mvarFields = map[string]struct {
	table  string
	offset int
}{
	"hasc": {"OS/2", 68}, "hdsc": {"OS/2", 70}, "hlgp": {"OS/2", 72},
	"hcla": {"OS/2", 74}, "hcld": {"OS/2", 76},
	"xhgt": {"OS/2", 86}, "cpht": {"OS/2", 88},
	"sbxs": {"OS/2", 10}, "sbys": {"OS/2", 12}, "sbxo": {"OS/2", 14}, "sbyo": {"OS/2", 16},
	"spxs": {"OS/2", 18}, "spys": {"OS/2", 20}, "spxo": {"OS/2", 22}, "spyo": {"OS/2", 24},
	"strs": {"OS/2", 26}, "stro": {"OS/2", 28},
	"hcrs": {"hhea", 18}, "hcrn": {"hhea", 20}, "hcof": {"hhea", 22},
	"undo": {"post", 8}, "unds": {"post", 10},
}

// patchMetrics sets the metrics of the OS/2, hhea and post tables that the
// MVAR table varies, the weight and width classes, and the italic angle of
// the slant axis.
func (in *fontInstancer) patchMetrics(tables map[string][]byte) {
	copied := map[string][]byte{}
	table := func(tag string) []byte {
		if t, ok := copied[tag]; ok {
			return t
		}
		t := tables[tag]
		if t != nil {
			t = append([]byte(nil), t...)
			tables[tag] = t
		}
		copied[tag] = t
		return t
	}
	if mvar := in.tables["MVAR"]; mvar != nil && len(mvar) >= 12 {
		recordSize := mvar.u16(6)
		count := mvar.u16(8)
		storeOffset := mvar.u16(10)
		if recordSize >= 8 && storeOffset != 0 {
			store := newItemVarStore(mvar, storeOffset, in.coords)
			for i := 0; i < count; i++ {
				record := 12 + i*recordSize
				field, ok := mvarFields[string(mvar.slice(record, record+4))]
				if !ok {
					continue
				}
				t := table(field.table)
				if t == nil || field.offset+2 > len(t) {
					continue
				}
				delta := store.delta(mvar.u16(record+4), mvar.u16(record+6))
				value := sfntData(t).i16(field.offset)
				if field.table == "OS/2" && (field.offset == 74 || field.offset == 76) {
					value = sfntData(t).u16(field.offset) // The win ascent and descent are unsigned
				}
				putU16(t, field.offset, clampInt16(otRound(float64(value)+delta)))
			}
		}
	}
	for _, axis := range in.axes {
		switch axis.tag {
		case "wght":
			if os2 := table("OS/2"); len(os2) >= 6 {
				putU16(os2, 4, min(max(otRound(axis.value), 1), 1000))
			}
		case "wdth":
			if os2 := table("OS/2"); len(os2) >= 8 {
				putU16(os2, 6, widthClass(axis.value))
			}
		case "slnt":
			if post := table("post"); len(post) >= 8 {
				angle := otRound(float64(axis.value * 65536))
				putU16(post, 4, angle>>16&0xFFFF)
				putU16(post, 6, angle&0xFFFF)
			}
		}
	}
}

// widthClass returns the usWidthClass of a width in percent, 1 for 50 up to
// 9 for 200, the nearest.
func widthClass(percent float64) int {
	widths := []float64{50, 62.5, 75, 87.5, 100, 112.5, 125, 150, 200}
	class := 1
	for i, w := range widths {
		if math.Abs(percent-w) < math.Abs(percent-widths[class-1]) {
			class = i + 1
		}
	}
	return class
}

// itemVarStore is an item variation store, of the MVAR or the GDEF table,
// with the scalar of each of its regions at the coordinates.
type itemVarStore struct {
	t       sfntData
	data    []int // The offsets of the item variation data
	scalars []float64
	// The delta of each item read, by its outer and inner index, NaN for
	// one not yet read: kerning classes use one item for many pairs
	deltas [][]float64
}

func newItemVarStore(t sfntData, at int, coords []float64) *itemVarStore {
	if t.u16(at) != 1 {
		badVarFont("an item variation store of an unknown format")
	}
	s := &itemVarStore{t: t}
	regions := at + t.u32(at+2)
	count := t.u16(at + 6)
	for i := 0; i < count; i++ {
		s.data = append(s.data, at+t.u32(at+8+4*i))
	}
	axisCount := t.u16(regions)
	if axisCount != len(coords) {
		badVarFont("a variation region list not of the axes of the fvar table")
	}
	regionCount := t.u16(regions + 2)
	start := make([]float64, axisCount)
	peak := make([]float64, axisCount)
	end := make([]float64, axisCount)
	for r := 0; r < regionCount; r++ {
		for a := 0; a < axisCount; a++ {
			record := regions + 4 + 6*(r*axisCount+a)
			start[a], peak[a], end[a] = t.f2dot14(record), t.f2dot14(record+2), t.f2dot14(record+4)
		}
		s.scalars = append(s.scalars, tupleScalar(coords, peak, start, end, true))
	}
	return s
}

// delta returns the delta of an item at the coordinates; 0 for the index
// 0xFFFF/0xFFFF, which means no variation, and for an index the store has
// not.
func (s *itemVarStore) delta(outer, inner int) float64 {
	if outer >= len(s.data) {
		return 0
	}
	if s.deltas == nil {
		s.deltas = make([][]float64, len(s.data))
	}
	if s.deltas[outer] == nil {
		s.deltas[outer] = make([]float64, s.t.u16(s.data[outer]))
		for i := range s.deltas[outer] {
			s.deltas[outer][i] = math.NaN()
		}
	}
	if inner >= len(s.deltas[outer]) {
		return 0
	}
	if d := s.deltas[outer][inner]; !math.IsNaN(d) {
		return d
	}
	d := s.readDelta(outer, inner)
	s.deltas[outer][inner] = d
	return d
}

// readDelta reads the delta of an item at the coordinates.
func (s *itemVarStore) readDelta(outer, inner int) float64 {
	t, d := s.t, s.data[outer]
	itemCount := t.u16(d)
	wordCount := t.u16(d + 2)
	long := wordCount&0x8000 != 0
	wordCount &= 0x7FFF
	regionCount := t.u16(d + 4)
	if inner >= itemCount || wordCount > regionCount {
		return 0
	}
	wordSize, smallSize := 2, 1
	if long {
		wordSize, smallSize = 4, 2
	}
	rowSize := wordCount*wordSize + (regionCount-wordCount)*smallSize
	row := d + 6 + 2*regionCount + inner*rowSize
	sum := 0.0
	at := row
	for k := 0; k < regionCount; k++ {
		var v int
		switch {
		case k < wordCount && long:
			v = t.i32(at)
		case k < wordCount || long:
			v = t.i16(at)
		default:
			v = t.i8(at)
		}
		if k < wordCount {
			at += wordSize
		} else {
			at += smallSize
		}
		region := t.u16(d + 6 + 2*k)
		if region >= len(s.scalars) {
			badVarFont("an item variation of a region that is not in the list")
		}
		sum += float64(s.scalars[region] * float64(v))
	}
	return sum
}

// patchGpos returns the GPOS table of the instance: each value and anchor
// that a variation index varies is set to its value at the coordinates, and
// the offset of its variation index to 0, in a copy of the table, which keeps
// its size. The variations of features (FeatureVariations), which change
// the lookups at some coordinates, are not applied.
func (in *fontInstancer) patchGpos(gpos sfntData) []byte {
	gdef := in.tables["GDEF"]
	if gdef == nil || len(gdef) < 18 || gdef.u16(0) != 1 || gdef.u16(2) < 3 || gdef.u32(14) == 0 {
		return gpos
	}
	p := &gposPatcher{
		t:     append(sfntData(nil), gpos...),
		store: newItemVarStore(gdef, gdef.u32(14), in.coords),
		done:  make(map[int]bool),
	}
	lookups := p.t.u16(8)
	count := p.t.u16(lookups)
	for i := 0; i < count; i++ {
		lookup := lookups + p.t.u16(lookups+2+2*i)
		lookupType := p.t.u16(lookup)
		subtables := p.t.u16(lookup + 4)
		for j := 0; j < subtables; j++ {
			p.subtable(lookupType, lookup+p.t.u16(lookup+6+2*j))
		}
	}
	return p.t
}

// gposPatcher sets the varied values of a GPOS table, each table once.
type gposPatcher struct {
	t     sfntData
	store *itemVarStore
	done  map[int]bool
}

// once returns true the first time it is given an offset.
func (p *gposPatcher) once(at int) bool {
	if p.done[at] {
		return false
	}
	p.done[at] = true
	return true
}

func (p *gposPatcher) subtable(lookupType, at int) {
	if !p.once(at) {
		return
	}
	t := p.t
	switch lookupType {
	case 9:
		if extType := t.u16(at + 2); extType != 9 {
			p.subtable(extType, at+t.u32(at+4))
		}
	case 1:
		format, valueFormat := t.u16(at), t.u16(at+4)
		layout := newValueLayout(valueFormat)
		if layout.count == 0 {
			return
		}
		if format == 1 {
			p.value(at+6, &layout, at)
		} else if format == 2 {
			size := valueRecordSize(valueFormat)
			for i := 0; i < t.u16(at+6); i++ {
				p.value(at+8+i*size, &layout, at)
			}
		}
	case 2:
		p.pairs(at)
	case 3:
		for i := 0; i < t.u16(at+4); i++ {
			for _, anchor := range []int{t.u16(at + 6 + 4*i), t.u16(at + 8 + 4*i)} {
				if anchor != 0 {
					p.anchor(at + anchor)
				}
			}
		}
	case 4, 6:
		classCount := t.u16(at + 6)
		p.markArray(at + t.u16(at+8))
		bases := at + t.u16(at+10)
		for i := 0; i < t.u16(bases)*classCount; i++ {
			if anchor := t.u16(bases + 2 + 2*i); anchor != 0 {
				p.anchor(bases + anchor)
			}
		}
	case 5:
		classCount := t.u16(at + 6)
		p.markArray(at + t.u16(at+8))
		ligatures := at + t.u16(at+10)
		for i := 0; i < t.u16(ligatures); i++ {
			attach := ligatures + t.u16(ligatures+2+2*i)
			if !p.once(attach) {
				continue
			}
			for k := 0; k < t.u16(attach)*classCount; k++ {
				if anchor := t.u16(attach + 2 + 2*k); anchor != 0 {
					p.anchor(attach + anchor)
				}
			}
		}
	}
}

// pairs sets the values of a pair adjustment subtable, the kerning.
func (p *gposPatcher) pairs(at int) {
	t := p.t
	format, format1, format2 := t.u16(at), t.u16(at+4), t.u16(at+6)
	size1, size2 := valueRecordSize(format1), valueRecordSize(format2)
	layout1, layout2 := newValueLayout(format1), newValueLayout(format2)
	if layout1.count == 0 && layout2.count == 0 {
		return
	}
	if format == 1 {
		for i := 0; i < t.u16(at+8); i++ {
			set := at + t.u16(at+10+2*i)
			if !p.once(set) {
				continue
			}
			for j := 0; j < t.u16(set); j++ {
				record := set + 2 + j*(2+size1+size2)
				p.value(record+2, &layout1, set)
				p.value(record+2+size1, &layout2, set)
			}
		}
	} else if format == 2 {
		records := t.u16(at+12) * t.u16(at+14)
		for i := 0; i < records; i++ {
			record := at + 16 + i*(size1+size2)
			p.value(record, &layout1, at)
			p.value(record+size1, &layout2, at)
		}
	}
}

func (p *gposPatcher) markArray(at int) {
	if !p.once(at) {
		return
	}
	for i := 0; i < p.t.u16(at); i++ {
		if anchor := p.t.u16(at + 4 + 4*i); anchor != 0 {
			p.anchor(at + anchor)
		}
	}
}

// anchor sets the coordinates of an anchor of format 3 that vary.
func (p *gposPatcher) anchor(at int) {
	if !p.once(at) || p.t.u16(at) != 3 {
		return
	}
	for i := 0; i < 2; i++ {
		if device := p.t.u16(at + 6 + 2*i); device != 0 {
			p.patch(at+2+2*i, at+6+2*i, at+device)
		}
	}
}

// valueRecordSize returns the size of a value record of the format.
func valueRecordSize(format int) int {
	size := 0
	for bit := 0; bit < 8; bit++ {
		if format&(1<<bit) != 0 {
			size += 2
		}
	}
	return size
}

// valueLayout is where, in a value record of a format, each value that a
// device offset can vary is, and its device offset: a placement or an
// advance with its device. A device offset without its value, which no font
// compiler writes, is left.
type valueLayout struct {
	count   int
	value   [4]int
	devices [4]int
}

func newValueLayout(format int) valueLayout {
	var fields [8]int
	offset := 0
	for bit := 0; bit < 8; bit++ {
		if format&(1<<bit) != 0 {
			fields[bit] = offset
			offset += 2
		}
	}
	var layout valueLayout
	for bit := 4; bit < 8; bit++ {
		if format&(1<<bit) != 0 && format&(1<<(bit-4)) != 0 {
			layout.value[layout.count] = fields[bit-4]
			layout.devices[layout.count] = fields[bit]
			layout.count++
		}
	}
	return layout
}

// value sets the values of the value record at the offset that vary, its
// device offsets from the table at base.
func (p *gposPatcher) value(at int, layout *valueLayout, base int) {
	for i := 0; i < layout.count; i++ {
		if device := p.t.u16(at + layout.devices[i]); device != 0 {
			p.patch(at+layout.value[i], at+layout.devices[i], base+device)
		}
	}
}

// patch sets the value at the offset to its value at the coordinates, when
// the device table is a variation index, and its device offset to 0.
func (p *gposPatcher) patch(value, deviceOffset, device int) {
	t := p.t
	if device < 0 || device > len(t)-6 || value > len(t)-2 || deviceOffset > len(t)-2 {
		badVarFont("a device table outside the GPOS table")
	}
	if t[device+4] != 0x80 || t[device+5] != 0 {
		return // A device table of the hinting
	}
	outer := int(t[device])<<8 | int(t[device+1])
	inner := int(t[device+2])<<8 | int(t[device+3])
	v := int(int16(uint16(t[value])<<8 | uint16(t[value+1])))
	putU16(t, value, clampInt16(otRound(float64(v)+p.store.delta(outer, inner))))
	putU16(t, deviceOffset, 0)
}

// writeName returns the name table of the instance: that of the font, its
// PostScript name that of the instance, and in format 0.
func (in *fontInstancer) writeName(name sfntData) []byte {
	psName := in.postScriptName(name)
	type record struct {
		platform, encoding, language, nameID int
		text                                 []byte
	}
	var records []record
	count := name.u16(2)
	storage := name.u16(4)
	for i := 0; i < count; i++ {
		r := 6 + 12*i
		rec := record{name.u16(r), name.u16(r + 2), name.u16(r + 4), name.u16(r + 6), nil}
		if rec.nameID == 6 || rec.language >= 0x8000 {
			continue
		}
		length, offset := name.u16(r+8), name.u16(r+10)
		if storage+offset+length > len(name) {
			continue // A name outside the table is left out
		}
		rec.text = name.slice(storage+offset, storage+offset+length)
		records = append(records, rec)
	}
	records = append(records, record{1, 0, 0, 6, []byte(psName)})
	var utf16Name []byte
	for _, c := range psName {
		utf16Name = appendU16(utf16Name, int(c))
	}
	records = append(records, record{3, 1, 0x409, 6, utf16Name})
	sort.SliceStable(records, func(i, j int) bool {
		a, b := records[i], records[j]
		if a.platform != b.platform {
			return a.platform < b.platform
		}
		if a.encoding != b.encoding {
			return a.encoding < b.encoding
		}
		if a.language != b.language {
			return a.language < b.language
		}
		return a.nameID < b.nameID
	})
	out := appendU16(nil, 0)
	out = appendU16(out, len(records))
	out = appendU16(out, 6+12*len(records))
	var texts []byte
	for _, rec := range records {
		out = appendU16(out, rec.platform)
		out = appendU16(out, rec.encoding)
		out = appendU16(out, rec.language)
		out = appendU16(out, rec.nameID)
		out = appendU16(out, len(rec.text))
		out = appendU16(out, len(texts))
		texts = append(texts, rec.text...)
	}
	return append(out, texts...)
}

// nameString returns the name of the ID from the name table, the Windows
// English one first, else the Macintosh one; "" for none.
func nameString(name sfntData, nameID int) string {
	count := name.u16(2)
	storage := name.u16(4)
	mac := ""
	for i := 0; i < count; i++ {
		r := 6 + 12*i
		if name.u16(r+6) != nameID {
			continue
		}
		platform, encoding, language := name.u16(r), name.u16(r+2), name.u16(r+4)
		length, offset := name.u16(r+8), name.u16(r+10)
		if storage+offset+length > len(name) {
			continue
		}
		text := name.slice(storage+offset, storage+offset+length)
		if platform == 3 && (encoding == 1 || encoding == 10) && language == 0x409 {
			units := make([]uint16, len(text)/2)
			for k := range units {
				units[k] = uint16(text[2*k])<<8 | uint16(text[2*k+1])
			}
			return string(utf16.Decode(units))
		}
		if platform == 1 && encoding == 0 && language == 0 && mac == "" {
			mac = string(text)
		}
	}
	return mac
}

// postScriptName returns the PostScript name of the instance: that of the
// named instance of the fvar table at its coordinates, else the prefix of
// the font's variations, else its own PostScript name, followed by the value
// and the tag of each axis not at its default, as IBMPlexSansRoman_350wght
// (Adobe Technical Note #5902). The font's own name is kept for its default
// instance.
func (in *fontInstancer) postScriptName(name sfntData) string {
	fvar := in.tables["fvar"]
	axisCount := len(in.axes)
	instances := fvar.u16(12)
	size := fvar.u16(14)
	at := fvar.u16(4) + fvar.u16(8)*fvar.u16(10)
	if size >= 6+4*axisCount {
		for i := 0; i < instances; i++ {
			record := at + i*size
			match := true
			for a := range in.axes {
				if fvar.fixed(record+4+4*a) != in.axes[a].value {
					match = false
					break
				}
			}
			if match {
				if ps := nameString(name, fvar.u16(record+4+4*axisCount)); ps != "" {
					return ps
				}
			}
		}
	}
	var suffix strings.Builder
	for _, axis := range in.axes {
		if axis.value == axis.defValue {
			continue
		}
		suffix.WriteString("_")
		suffix.WriteString(strconv.FormatFloat(math.Round(float64(axis.value*100000))/100000, 'f', -1, 64))
		suffix.WriteString(strings.TrimRight(axis.tag, " "))
	}
	if suffix.Len() == 0 {
		if ps := nameString(name, 6); ps != "" {
			return ps
		}
	}
	prefix := nameString(name, 25)
	if prefix == "" {
		// The font's own name, not its family, as the note says: the
		// italic of a family is a font of its own, and the instances of
		// the two would have one name
		prefix = strings.TrimSuffix(nameString(name, 6), "-Regular")
	}
	if prefix == "" {
		prefix = nameString(name, 1)
	}
	var ps strings.Builder
	for _, c := range prefix + suffix.String() {
		if c > ' ' && c < 0x7F && !strings.ContainsRune("[](){}<>/%", c) {
			ps.WriteRune(c)
		}
	}
	return ps.String()
}

// writeSfnt returns the font of the tables, in the order of their tags,
// with their checksums and the checksum adjustment of the head table.
func writeSfnt(tables map[string][]byte) []byte {
	tags := make([]string, 0, len(tables))
	for tag := range tables {
		tags = append(tags, tag)
	}
	sort.Strings(tags)
	n := len(tags)
	entrySelector := 0
	for 1<<(entrySelector+1) <= n {
		entrySelector++
	}
	searchRange := 16 << entrySelector
	size := 12 + 16*n
	for _, table := range tables {
		size += (len(table) + 3) &^ 3
	}
	font := make([]byte, 0, size)
	version := 0x00010000
	if tables["CFF "] != nil {
		version = 0x4F54544F // 'OTTO', of CFF outlines
	}
	font = appendU32(font, version)
	font = appendU16(font, n)
	font = appendU16(font, searchRange)
	font = appendU16(font, entrySelector)
	font = appendU16(font, 16*n-searchRange)
	offset := 12 + 16*n
	// The checksum of the font is that of its directory and those of its
	// tables, which start on 4 bytes and are padded with zeros
	var fontSum uint32
	for _, tag := range tags {
		table := tables[tag]
		sum := sfntChecksum(table)
		fontSum += sum
		font = append(font, tag...)
		font = appendU32(font, int(sum))
		font = appendU32(font, offset)
		font = appendU32(font, len(table))
		offset += (len(table) + 3) &^ 3
	}
	fontSum += sfntChecksum(font)
	headAt := 0
	for _, tag := range tags {
		if tag == "head" {
			headAt = len(font)
		}
		font = append(font, tables[tag]...)
		for len(font)%4 != 0 {
			font = append(font, 0)
		}
	}
	if _, ok := tables["head"]; ok {
		adjustment := 0xB1B0AFBA - fontSum
		font[headAt+8] = byte(adjustment >> 24)
		font[headAt+9] = byte(adjustment >> 16)
		font[headAt+10] = byte(adjustment >> 8)
		font[headAt+11] = byte(adjustment)
	}
	return font
}

// sfntChecksum returns the sum of the table as 32-bit numbers, its end
// padded with zeros.
func sfntChecksum(b []byte) uint32 {
	var sum uint32
	words := len(b) &^ 3
	for i := 0; i < words; i += 4 {
		sum += uint32(b[i])<<24 | uint32(b[i+1])<<16 | uint32(b[i+2])<<8 | uint32(b[i+3])
	}
	var last [4]byte
	copy(last[:], b[words:])
	return sum + (uint32(last[0])<<24 | uint32(last[1])<<16 | uint32(last[2])<<8 | uint32(last[3]))
}
