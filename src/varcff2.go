// varcff2.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

// The instances of variable fonts of CFF2 outlines, variable .otf files such
// as Adobe's Source Serif 4 and Source Sans 3: the CFF2 table, as the
// OpenType specification, version 1.9, describes it, its charstrings run at
// the coordinates of the instance, their blends resolved and their
// subroutines called, and written again as the charstrings of a CFF table of
// version 1 (Technical Notes #5176 and #5177), which a static .otf has. The
// advance widths are those of the HVAR table at the coordinates.
//
// The instance is a CIDFont of the ordering Adobe-Identity-0, each glyph its
// own CID, of one Font DICT and no subroutines, as subsetCFF writes a font.
// Its charstrings draw the outlines and no hints, as viewers draw a PDF's
// text at any size, which the instances of TrueType fonts leave out too:
// each point is rounded to the unit of the font, as the points of a glyf
// table are, and the path written with rmoveto, rlineto and rrcurveto alone.
//
// Floating point: every float multiplication in this file is wrapped in
// float64(...) on purpose, so that Go's arm64 compiler does not fuse it with
// an addition and round otherwise than amd64 and the other ports. Keep the
// wrapping; see "Floating point on ARM" in README.md. check-no-fma.sh fails
// if one is removed.

import (
	"math"
	"strconv"
)

// The operators of the DICTs of a CFF2 table that the instance reads.
const (
	cff2CharStrings = 17
	cff2Private     = 18
	cff2Subrs       = 19
	cff2VSIndex     = 22
	cff2Blend       = 23
	cff2VStore      = 24
	cff2FontMatrix  = 12<<8 | 7
	cff2FDArray     = 12<<8 | 36
	cff2FDSelect    = 12<<8 | 37
)

// cff2MaxStack is the most operands a charstring of CFF2 may have on its
// stack, and cff2MaxDepth how deep its subroutines may call each other.
const (
	cff2MaxStack = 513
	cff2MaxDepth = 10
)

// cff2MaxOps is the most operators a glyph's charstring may run, its
// subroutines included: a font of subroutines that call each other ten deep,
// each calling many, would run billions.
const cff2MaxOps = 1 << 16

// cff2WorkPerByte is how much work the charstrings of a CFF2 table may do in
// all, an operator run or a point made each costing 1, for each byte of the
// table, and for each of 65,536 more: the fonts tried, Source Sans 3 the
// most, do 1.23 for each byte. The limit of a glyph alone would let an
// invalid font of 65,535 glyphs, each calling one long subroutine, make
// billions of points.
const cff2WorkPerByte = 16

// cff2Font is the CFF2 table of a variable font, read once for its instances.
type cff2Font struct {
	t           sfntData
	charStrings cffSlices
	globalSubrs cffSlices
	fds         []cff2FD
	fdOf        []int     // The Font DICT of each glyph
	vstore      int       // The offset of the item variation store, or -1
	fontMatrix  []float64 // The Top DICT's FontMatrix, or nil
}

// cff2FD is a Font DICT of a CFF2 table: the local subroutines of its Private
// DICT and the vsindex its charstrings start with.
type cff2FD struct {
	subrs   cffSlices
	vsindex int
}

// cffSlices are the objects of an INDEX, as offsets in the table.
type cffSlices [][2]int

// readCFF2 reads the CFF2 table of the font, and of numGlyphs glyphs.
func readCFF2(t sfntData, numGlyphs int) *cff2Font {
	if t.u8(0) != 2 {
		badVarFont("a CFF2 table of the major version " + strconv.Itoa(t.u8(0)))
	}
	headerSize := t.u8(2)
	topSize := t.u16(3)
	font := &cff2Font{t: t, vstore: -1}
	top := t.slice(headerSize, headerSize+topSize)
	charStrings, fdArray, fdSelect := -1, -1, -1
	readCFF2Dict(top, func(op int, operands []float64) {
		switch op {
		case cff2CharStrings:
			charStrings = cff2Offset(operands)
		case cff2FDArray:
			fdArray = cff2Offset(operands)
		case cff2FDSelect:
			fdSelect = cff2Offset(operands)
		case cff2VStore:
			font.vstore = cff2Offset(operands)
		case cff2FontMatrix:
			if len(operands) == 6 {
				font.fontMatrix = append([]float64(nil), operands...)
			}
		}
	})
	if charStrings < 0 || fdArray < 0 {
		badVarFont("a CFF2 table of no CharStrings or no FDArray")
	}
	font.globalSubrs, _ = readCFF2Index(t, headerSize+topSize)
	font.charStrings, _ = readCFF2Index(t, charStrings)
	if len(font.charStrings) != numGlyphs {
		badVarFont("a CFF2 table not of the glyphs of the maxp table")
	}
	fds, _ := readCFF2Index(t, fdArray)
	if len(fds) == 0 {
		badVarFont("a CFF2 table of no Font DICTs")
	}
	for _, fd := range fds {
		var private [2]int
		readCFF2Dict(t.slice(fd[0], fd[1]), func(op int, operands []float64) {
			if op == cff2Private && len(operands) == 2 {
				private = [2]int{int(operands[0]), int(operands[1])}
			}
		})
		font.fds = append(font.fds, font.readPrivate(private[0], private[1]))
	}
	font.fdOf = make([]int, numGlyphs)
	if fdSelect >= 0 {
		font.readFDSelect(fdSelect, numGlyphs)
	} else if len(font.fds) > 1 {
		badVarFont("a CFF2 table of many Font DICTs and no FDSelect")
	}
	return font
}

// readPrivate reads the Private DICT of the size at the offset: its local
// subroutines and its vsindex.
func (font *cff2Font) readPrivate(size, offset int) cff2FD {
	var fd cff2FD
	if size < 0 || offset < 0 || size > len(font.t)-offset {
		badVarFont("a Private DICT outside the CFF2 table")
	}
	subrs := -1
	readCFF2Dict(font.t.slice(offset, offset+size), func(op int, operands []float64) {
		switch op {
		case cff2Subrs:
			subrs = cff2Offset(operands)
		case cff2VSIndex:
			fd.vsindex = cff2Offset(operands)
		}
	})
	if subrs >= 0 {
		fd.subrs, _ = readCFF2Index(font.t, offset+subrs)
	}
	return fd
}

// readFDSelect reads the Font DICT of each glyph from the FDSelect at the
// offset, of the format 0, 3 or 4.
func (font *cff2Font) readFDSelect(at, numGlyphs int) {
	t := font.t
	ranges := func(count, first, fdSize, step int, read func(int) int, sentinel func(int) int) {
		for i := 0; i < count; i++ {
			record := first + i*step
			start, fd := read(record), 0
			if fdSize == 1 {
				fd = t.u8(record + step - 1)
			} else {
				fd = t.u16(record + step - 2)
			}
			end := sentinel(first + count*step)
			if i+1 < count {
				end = read(record + step)
			}
			if start > end || end > numGlyphs || fd >= len(font.fds) {
				badVarFont("an FDSelect of ranges out of order")
			}
			for gid := start; gid < end; gid++ {
				font.fdOf[gid] = fd
			}
		}
	}
	switch t.u8(at) {
	case 0:
		for gid := 0; gid < numGlyphs; gid++ {
			font.fdOf[gid] = t.u8(at + 1 + gid)
			if font.fdOf[gid] >= len(font.fds) {
				badVarFont("an FDSelect of a Font DICT it has not")
			}
		}
	case 3:
		ranges(t.u16(at+1), at+3, 1, 3, t.u16, t.u16)
	case 4:
		ranges(t.u32(at+1), at+5, 2, 6, t.u32, t.u32)
	default:
		badVarFont("an FDSelect of an unknown format")
	}
}

// cff2Offset returns the one operand of an offset, or -1 for operands that are
// not one offset.
func cff2Offset(operands []float64) int {
	if len(operands) != 1 || operands[0] < 0 || operands[0] > math.MaxInt32 {
		return -1
	}
	return int(operands[0])
}

// readCFF2Index reads the INDEX at the offset, whose count is a Card32 in a
// CFF2 table, and returns its objects and where it ends.
func readCFF2Index(t sfntData, at int) (cffSlices, int) {
	count := t.u32(at)
	if count == 0 {
		return nil, at + 4
	}
	offSize := t.u8(at + 4)
	if offSize < 1 || offSize > 4 || count > (len(t)-at)/offSize {
		badVarFont("an INDEX of the CFF2 table that cannot be read")
	}
	offsets := at + 5
	data := offsets + (count+1)*offSize - 1
	offset := func(i int) int {
		v := 0
		for k := 0; k < offSize; k++ {
			v = v<<8 | t.u8(offsets+i*offSize+k)
		}
		return data + v
	}
	objects := make(cffSlices, count)
	previous := offset(0)
	for i := 0; i < count; i++ {
		next := offset(i + 1)
		if next < previous || next > len(t) {
			badVarFont("an INDEX of the CFF2 table of offsets out of order")
		}
		objects[i] = [2]int{previous, next}
		previous = next
	}
	return objects, previous
}

// readCFF2Dict reads the operators of a DICT and gives each its operands. The
// operands a blend makes are those of its default values: the Top DICT and
// the Font DICTs have none, and of a Private DICT the instance keeps only the
// local subroutines and the vsindex, which do not vary.
func readCFF2Dict(d sfntData, operator func(op int, operands []float64)) {
	var operands []float64
	for at := 0; at < len(d); {
		b0 := d.u8(at)
		switch {
		case b0 <= 21:
			op := b0
			at++
			if b0 == 12 {
				op = 12<<8 | d.u8(at)
				at++
			}
			operator(op, operands)
			operands = operands[:0]
		case b0 == cff2Blend:
			// The values blended are those of a hint of the Private DICT,
			// which the instance does not keep: they are let go
			at++
			operands = operands[:0]
		case b0 == cff2VSIndex || b0 == cff2VStore:
			operator(b0, operands)
			operands = operands[:0]
			at++
		case b0 == 28:
			operands = append(operands, float64(d.i16(at+1)))
			at += 3
		case b0 == 29:
			operands = append(operands, float64(d.i32(at+1)))
			at += 5
		case b0 == 30:
			v, next := readCFFReal(d, at+1)
			operands = append(operands, v)
			at = next
		case b0 >= 32 && b0 <= 246:
			operands = append(operands, float64(b0-139))
			at++
		case b0 >= 247 && b0 <= 250:
			operands = append(operands, float64((b0-247)*256+d.u8(at+1)+108))
			at += 2
		case b0 >= 251 && b0 <= 254:
			operands = append(operands, float64(-(b0-251)*256-d.u8(at+1)-108))
			at += 2
		default:
			badVarFont("a DICT of the CFF2 table that cannot be read")
		}
		if len(operands) > cff2MaxStack {
			badVarFont("a DICT of too many operands")
		}
	}
}

// readCFFReal reads the real number of a DICT, its nibbles after the byte 30,
// and returns it and where it ends.
func readCFFReal(d sfntData, at int) (float64, int) {
	var text []byte
	for {
		b := d.u8(at)
		at++
		for _, nibble := range [2]int{b >> 4, b & 15} {
			switch {
			case nibble <= 9:
				text = append(text, byte('0'+nibble))
			case nibble == 0xa:
				text = append(text, '.')
			case nibble == 0xb:
				text = append(text, 'E')
			case nibble == 0xc:
				text = append(text, 'E', '-')
			case nibble == 0xe:
				text = append(text, '-')
			case nibble == 0xf:
				return parseCFFReal(text), at
			}
		}
		if len(text) > 64 {
			badVarFont("a real number of a DICT too long")
		}
	}
}

// parseCFFReal parses the text of a real number of a DICT, 0 for one that is
// not a number.
func parseCFFReal(text []byte) float64 {
	mantissa, exponent, scale := 0.0, 0, 0
	negative, inExponent, negativeExponent, point := false, false, false, false
	for i, c := range text {
		switch {
		case c == '-' && i == 0:
			negative = true
		case c == '-' && inExponent:
			negativeExponent = true
		case c == 'E':
			inExponent = true
		case c == '.':
			point = true
		case inExponent:
			exponent = exponent*10 + int(c-'0')
			if exponent > 400 {
				return 0
			}
		default:
			mantissa = float64(mantissa*10) + float64(c-'0')
			if point {
				scale++
			}
		}
	}
	if negativeExponent {
		exponent = -exponent
	}
	v := mantissa * math.Pow(10, float64(exponent-scale))
	if negative {
		v = -v
	}
	if math.IsNaN(v) || math.IsInf(v, 0) {
		return 0
	}
	return v
}

// cff2Glyph is the outline of a glyph of the instance: its points, rounded,
// each of a moveto, a lineto or the three of a curveto, and its bounds.
type cff2Glyph struct {
	ops    []byte // 'M', 'L' and 'C', one for each point or each three
	points []int  // x and y of each point
	bounds [4]float64
	empty  bool
}

// cff2Runner runs the charstrings of a glyph at the coordinates of an
// instance.
type cff2Runner struct {
	font    *cff2Font
	store   *itemVarStore
	fd      *cff2FD
	stack   []float64
	scalars []float64 // Those of the regions of the current vsindex
	vsindex int
	ops     int
	work    int // The work left in the whole font: each operator and each point costs 1
	// The scalars of the regions of each vsindex, worked out once
	scalarsOfIndex map[int][]float64
	// The buffers of the points of the glyphs, used again for each
	opsBuffer    []byte
	pointsBuffer []int
	stems        int
	x, y         float64
	open         bool
	glyph        *cff2Glyph
	current      cff2Glyph // The glyph of the outline run
}

// regionScalars returns the scalars of the regions of the item variation data
// of the index, at the coordinates.
func (s *itemVarStore) regionScalars(outer int) []float64 {
	if outer < 0 || outer >= len(s.data) {
		badVarFont("a vsindex of item variation data the store has not")
	}
	d := s.data[outer]
	count := s.t.u16(d + 4)
	scalars := make([]float64, count)
	for k := range scalars {
		region := s.t.u16(d + 6 + 2*k)
		if region >= len(s.scalars) {
			badVarFont("an item variation of a region that is not in the list")
		}
		scalars[k] = s.scalars[region]
	}
	return scalars
}

// outline runs the charstring of the glyph and returns its outline, whose
// points are those of the runner's own buffers until the next outline.
func (r *cff2Runner) outline(gid int) cff2Glyph {
	r.current = cff2Glyph{ops: r.opsBuffer[:0], points: r.pointsBuffer[:0]}
	r.glyph = &r.current
	r.fd = &r.font.fds[r.font.fdOf[gid]]
	r.stack = r.stack[:0]
	r.vsindex, r.scalars = r.fd.vsindex, nil
	r.ops, r.stems = 0, 0
	r.x, r.y, r.open = 0, 0, false
	cs := r.font.charStrings[gid]
	r.run(r.font.t.slice(cs[0], cs[1]), 0)
	glyph := r.current
	r.opsBuffer, r.pointsBuffer = glyph.ops, glyph.points
	glyph.empty = len(glyph.ops) == 0
	if !glyph.empty {
		glyph.bounds = cff2Bounds(&glyph)
	}
	return glyph
}

// scalarsOf returns the scalars of the regions of the current vsindex.
func (r *cff2Runner) scalarsOf() []float64 {
	if r.scalars == nil {
		if r.store == nil {
			badVarFont("a blend in a CFF2 table of no item variation store")
		}
		if r.scalarsOfIndex == nil {
			r.scalarsOfIndex = make(map[int][]float64)
		}
		r.scalars = r.scalarsOfIndex[r.vsindex]
		if r.scalars == nil {
			r.scalars = r.store.regionScalars(r.vsindex)
			r.scalarsOfIndex[r.vsindex] = r.scalars
		}
	}
	return r.scalars
}

// subrBias is the bias of the numbers of the subroutines of an INDEX.
func subrBias(count int) int {
	switch {
	case count < 1240:
		return 107
	case count < 33900:
		return 1131
	}
	return 32768
}

// run runs a charstring, or a subroutine at the depth.
func (r *cff2Runner) run(cs sfntData, depth int) {
	if depth > cff2MaxDepth {
		badVarFont("subroutines that call each other too deep")
	}
	for at := 0; at < len(cs); {
		b0 := cs.u8(at)
		if b0 >= 32 || b0 == 28 {
			var v float64
			switch {
			case b0 == 28:
				v = float64(cs.i16(at + 1))
				at += 3
			case b0 <= 246:
				v = float64(b0 - 139)
				at++
			case b0 <= 250:
				v = float64((b0-247)*256 + cs.u8(at+1) + 108)
				at += 2
			case b0 <= 254:
				v = float64(-(b0-251)*256 - cs.u8(at+1) - 108)
				at += 2
			default:
				v = float64(cs.i32(at+1)) / 65536
				at += 5
			}
			if len(r.stack) >= cff2MaxStack {
				badVarFont("a charstring of too many operands")
			}
			r.stack = append(r.stack, v)
			continue
		}
		at++
		op := b0
		if b0 == 12 {
			op = 12<<8 | cs.u8(at)
			at++
		}
		r.ops++
		r.spend()
		if r.ops > cff2MaxOps {
			badVarFont("a charstring that runs too long")
		}
		switch op {
		case 10, 29: // callsubr, callgsubr
			subrs := r.fd.subrs
			if op == 29 {
				subrs = r.font.globalSubrs
			}
			n := r.pop1() + subrBias(len(subrs))
			if n < 0 || n >= len(subrs) {
				badVarFont("a call of a subroutine the font has not")
			}
			r.run(r.font.t.slice(subrs[n][0], subrs[n][1]), depth+1)
		case 15: // vsindex
			r.vsindex, r.scalars = r.pop1(), nil
		case 16: // blend
			r.blend()
		case 19, 20: // hintmask, cntrmask: their stems first, then their bytes
			r.stems += len(r.stack) / 2
			r.stack = r.stack[:0]
			at += (r.stems + 7) / 8
		case 1, 3, 18, 23: // hstem, vstem, hstemhm, vstemhm
			r.stems += len(r.stack) / 2
			r.stack = r.stack[:0]
		default:
			r.draw(op)
			r.stack = r.stack[:0]
		}
	}
}

// pop1 pops the operand of a call or a vsindex.
func (r *cff2Runner) pop1() int {
	if len(r.stack) == 0 {
		badVarFont("an operator of no operand")
	}
	v := r.stack[len(r.stack)-1]
	r.stack = r.stack[:len(r.stack)-1]
	if v < -(1<<30) || v > 1<<30 {
		badVarFont("an operand out of range")
	}
	return int(v)
}

// blend replaces its operands with the values they blend: n default values,
// then the deltas of each, one for each region of the vsindex, then n.
func (r *cff2Runner) blend() {
	n := r.pop1()
	scalars := r.scalarsOf()
	k := len(scalars)
	if n < 0 || n > len(r.stack) || n*(k+1) > len(r.stack) {
		badVarFont("a blend of more values than its operands")
	}
	base := len(r.stack) - n*(k+1)
	values, deltas := r.stack[base:base+n], r.stack[base+n:]
	for i := 0; i < n; i++ {
		v := values[i]
		for j := 0; j < k; j++ {
			v += float64(deltas[i*k+j] * scalars[j])
		}
		values[i] = v
	}
	r.stack = r.stack[:base+n]
}

// draw runs an operator of the path, with the operands on the stack.
func (r *cff2Runner) draw(op int) {
	s := r.stack
	line := func(dx, dy float64) {
		r.x, r.y = r.x+dx, r.y+dy
		r.point('L', r.x, r.y)
	}
	curve := func(dx1, dy1, dx2, dy2, dx3, dy3 float64) {
		x1, y1 := r.x+dx1, r.y+dy1
		x2, y2 := x1+dx2, y1+dy2
		r.x, r.y = x2+dx3, y2+dy3
		r.point('C', x1, y1)
		r.point(0, x2, y2)
		r.point(0, r.x, r.y)
	}
	need := func(ok bool) {
		if !ok {
			badVarFont("a path operator of the wrong number of operands")
		}
	}
	switch op {
	case 21: // rmoveto
		need(len(s) == 2)
		r.move(s[0], s[1])
	case 22: // hmoveto
		need(len(s) == 1)
		r.move(s[0], 0)
	case 4: // vmoveto
		need(len(s) == 1)
		r.move(0, s[0])
	case 5: // rlineto
		need(len(s) >= 2 && len(s)%2 == 0)
		for i := 0; i < len(s); i += 2 {
			line(s[i], s[i+1])
		}
	case 6, 7: // hlineto, vlineto
		need(len(s) >= 1)
		horizontal := op == 6
		for _, d := range s {
			if horizontal {
				line(d, 0)
			} else {
				line(0, d)
			}
			horizontal = !horizontal
		}
	case 8: // rrcurveto
		need(len(s) >= 6 && len(s)%6 == 0)
		for i := 0; i < len(s); i += 6 {
			curve(s[i], s[i+1], s[i+2], s[i+3], s[i+4], s[i+5])
		}
	case 24: // rcurveline
		need(len(s) >= 8 && (len(s)-2)%6 == 0)
		i := 0
		for ; i+6 < len(s); i += 6 {
			curve(s[i], s[i+1], s[i+2], s[i+3], s[i+4], s[i+5])
		}
		line(s[i], s[i+1])
	case 25: // rlinecurve
		need(len(s) >= 8 && (len(s)-6)%2 == 0)
		i := 0
		for ; i+6 < len(s); i += 2 {
			line(s[i], s[i+1])
		}
		curve(s[i], s[i+1], s[i+2], s[i+3], s[i+4], s[i+5])
	case 26, 27: // vvcurveto, hhcurveto
		need(len(s) >= 4 && len(s)%4 <= 1)
		i, first := 0, 0.0
		if len(s)%4 == 1 {
			first, i = s[0], 1
		}
		for ; i < len(s); i += 4 {
			if op == 26 {
				curve(first, s[i], s[i+1], s[i+2], 0, s[i+3])
			} else {
				curve(s[i], first, s[i+1], s[i+2], s[i+3], 0)
			}
			first = 0
		}
	case 30, 31: // vhcurveto, hvcurveto
		need(len(s) >= 4 && len(s)%4 <= 1)
		horizontal := op == 31
		for i := 0; i+4 <= len(s); i += 4 {
			last := 0.0
			if i+5 == len(s) {
				last = s[i+4]
			}
			if horizontal {
				curve(s[i], 0, s[i+1], s[i+2], last, s[i+3])
			} else {
				curve(0, s[i], s[i+1], s[i+2], s[i+3], last)
			}
			horizontal = !horizontal
		}
	case 12<<8 | 35: // flex
		need(len(s) == 13)
		curve(s[0], s[1], s[2], s[3], s[4], s[5])
		curve(s[6], s[7], s[8], s[9], s[10], s[11])
	case 12<<8 | 34: // hflex
		need(len(s) == 7)
		y := r.y
		curve(s[0], 0, s[1], s[2], s[3], 0)
		curve(s[4], 0, s[5], y-r.y, s[6], 0)
	case 12<<8 | 36: // hflex1
		need(len(s) == 9)
		y := r.y
		curve(s[0], s[1], s[2], s[3], s[4], 0)
		curve(s[5], 0, s[6], s[7], s[8], y-(r.y+s[7]))
	case 12<<8 | 37: // flex1
		need(len(s) == 11)
		dx := s[0] + s[2] + s[4] + s[6] + s[8]
		dy := s[1] + s[3] + s[5] + s[7] + s[9]
		curve(s[0], s[1], s[2], s[3], s[4], s[5])
		if math.Abs(dx) > math.Abs(dy) {
			curve(s[6], s[7], s[8], s[9], s[10], -dy)
		} else {
			curve(s[6], s[7], s[8], s[9], -dx, s[10])
		}
	default:
		badVarFont("a charstring of an operator CFF2 has not")
	}
}

// move starts a contour at the point moved to.
func (r *cff2Runner) move(dx, dy float64) {
	r.x, r.y = r.x+dx, r.y+dy
	r.point('M', r.x, r.y)
}

// point adds a point of the outline, rounded, under its operator, or 0 for
// the second and third points of a curve.
func (r *cff2Runner) point(op byte, x, y float64) {
	g := r.glyph
	if (op == 'L' || op == 'C') && len(g.ops) == 0 {
		// A path that does not start with a moveto starts at 0, 0
		g.ops = append(g.ops, 'M')
		g.points = append(g.points, 0, 0)
	}
	if op != 0 {
		g.ops = append(g.ops, op)
	}
	if len(g.points) >= 2*cff2MaxOps {
		badVarFont("a glyph of too many points")
	}
	g.points = append(g.points, otRound(x), otRound(y))
	r.spend()
}

// spend spends a unit of the work left in the font.
func (r *cff2Runner) spend() {
	r.work--
	if r.work < 0 {
		badVarFont("a CFF2 table of more work than its size can hold")
	}
}

// cff2Bounds returns the bounds of the outline: those of its points and of
// the farthest reach of its curves, not of their control points.
func cff2Bounds(g *cff2Glyph) [4]float64 {
	b := [4]float64{math.Inf(1), math.Inf(1), math.Inf(-1), math.Inf(-1)}
	add := func(x0, x1, y0, y1 float64) {
		b = [4]float64{min(b[0], x0), min(b[1], y0), max(b[2], x1), max(b[3], y1)}
	}
	p := g.points
	at := 0
	for _, op := range g.ops {
		if op == 'C' {
			px, py := float64(p[at-2]), float64(p[at-1])
			x0, x1 := svgCubicReach(px, float64(p[at]), float64(p[at+2]), float64(p[at+4]))
			y0, y1 := svgCubicReach(py, float64(p[at+1]), float64(p[at+3]), float64(p[at+5]))
			add(x0, x1, y0, y1)
			at += 6
		} else {
			x, y := float64(p[at]), float64(p[at+1])
			add(x, x, y, y)
			at += 2
		}
	}
	return b
}

// appendCFFInt appends an integer operand of a charstring or a DICT, in the
// fewest bytes, -32768 to 32767.
func appendCFFInt(b []byte, v int) []byte {
	switch {
	case v >= -107 && v <= 107:
		return append(b, byte(v+139))
	case v >= 108 && v <= 1131:
		v -= 108
		return append(b, byte(v>>8+247), byte(v))
	case v >= -1131 && v <= -108:
		v = -v - 108
		return append(b, byte(v>>8+251), byte(v))
	}
	v = max(-32768, min(v, 32767))
	return append(b, 28, byte(v>>8), byte(v))
}

// appendCharString appends the Type 2 charstring of the outline and the
// advance width: the width, then each contour's moveto and its lines and
// curves, at most 48 operands to an operator, and endchar.
func (g *cff2Glyph) appendCharString(cs []byte, advance int) []byte {
	cs = appendCFFInt(cs, advance)
	p := g.points
	x, y, at, args := 0, 0, 0, 0
	var pending byte // The operator of the operands written, not yet written itself
	for _, op := range g.ops {
		count, operator := 2, byte(21)
		switch op {
		case 'L':
			operator = 5
		case 'C':
			count, operator = 6, 8
		}
		if pending != 0 && (operator != pending || operator == 21 || args+count > 48) {
			cs = append(cs, pending)
			pending, args = 0, 0
		}
		for k := 0; k < count; k += 2 {
			cs = appendCFFInt(cs, p[at]-x)
			cs = appendCFFInt(cs, p[at+1]-y)
			x, y = p[at], p[at+1]
			at += 2
		}
		pending = operator
		args += count
	}
	if pending != 0 {
		cs = append(cs, pending)
	}
	return append(cs, 14)
}

// cffIndexSize returns the size of the INDEX of the objects, as
// appendCFFIndex writes it.
func cffIndexSize(objects [][]byte) int {
	if len(objects) == 0 {
		return 2
	}
	size := 1
	for _, object := range objects {
		size += len(object)
	}
	offSize := 1
	for size >= 1<<(8*offSize) {
		offSize++
	}
	return 3 + (len(objects)+1)*offSize + size - 1
}

// writeCFF returns the CFF table of the instance, a CIDFont of the name, of
// the charstrings, and of the bounds of all its glyphs.
func writeCFF(name string, charStrings [][]byte, bbox [4]int, fontMatrix []float64) []byte {
	numGlyphs := len(charStrings)
	// The strings of the ROS, Adobe and Identity, are the first two SIDs past
	// the standard strings
	strings := [][]byte{[]byte("Adobe"), []byte("Identity")}
	private := []byte{139, 20, 139, 21} // defaultWidthX 0, nominalWidthX 0
	fdDict := func(privateOffset int) []byte {
		d := append([]byte(nil), cffIdentityMatrix...)
		d = appendCFFInt(d, len(private))
		d = appendCFFOffset(d, privateOffset)
		return append(d, 18)
	}
	topDict := func(charset, fdSelect, charStringsAt, fdArray int) []byte {
		d := appendCFFInt(appendCFFInt(appendCFFInt(nil, 391), 392), 0)
		d = append(d, 12, 30) // ROS
		// FontBBox between the ROS and the FontMatrix, as fonts have it: a
		// reader, veraPDF 1.30, took the operands of the ROS for those of a
		// FontMatrix right after it
		for _, v := range bbox {
			d = appendCFFInt(d, v)
		}
		d = append(d, 5) // FontBBox
		if fontMatrix != nil {
			for _, v := range fontMatrix {
				d = appendCFFReal(d, v)
			}
			d = append(d, 12, 7)
		} else {
			d = append(d, cffThousandthMatrix...)
		}
		// CIDCount, in the five-byte form past 32767: a font may have 65,535
		// glyphs, as Noto Sans CJK has
		if numGlyphs > 32767 {
			d = appendCFFOffset(d, numGlyphs)
		} else {
			d = appendCFFInt(d, numGlyphs)
		}
		d = append(d, 12, 34)
		d = append(appendCFFOffset(d, charset), 15)
		d = append(appendCFFOffset(d, fdSelect), 12, 37)
		d = append(appendCFFOffset(d, charStringsAt), 17)
		return append(appendCFFOffset(d, fdArray), 12, 36)
	}
	// The charset: the CIDs 1 to numGlyphs-1, of the glyphs 1 and on
	charset := []byte{2}
	if numGlyphs > 1 {
		charset = append(charset, 0, 1, byte((numGlyphs-2)>>8), byte(numGlyphs-2))
	}
	fdSelect := []byte{3, 0, 1, 0, 0, 0, byte(numGlyphs >> 8), byte(numGlyphs)}
	header := []byte{1, 0, 4, 4}
	names := appendCFFIndex(nil, [][]byte{[]byte(name)})
	stringIndex := appendCFFIndex(nil, strings)
	globalSubrs := appendCFFIndex(nil, nil)
	topSize := cffIndexSize([][]byte{topDict(0, 0, 0, 0)})
	charsetAt := len(header) + len(names) + topSize + len(stringIndex) + len(globalSubrs)
	fdSelectAt := charsetAt + len(charset)
	charStringsAt := fdSelectAt + len(fdSelect)
	fdArrayAt := charStringsAt + cffIndexSize(charStrings)
	fdArraySize := cffIndexSize([][]byte{fdDict(0)})
	privateAt := fdArrayAt + fdArraySize
	cff := make([]byte, 0, privateAt+len(private))
	cff = append(cff, header...)
	cff = append(cff, names...)
	cff = appendCFFIndex(cff, [][]byte{topDict(charsetAt, fdSelectAt, charStringsAt, fdArrayAt)})
	cff = append(cff, stringIndex...)
	cff = append(cff, globalSubrs...)
	cff = append(cff, charset...)
	cff = append(cff, fdSelect...)
	cff = appendCFFIndex(cff, charStrings)
	cff = appendCFFIndex(cff, [][]byte{fdDict(privateAt)})
	return append(cff, private...)
}

// appendCFFReal appends a real operand of a DICT, its nibbles after the byte
// 30, of the number written with up to 8 significant digits.
func appendCFFReal(b []byte, v float64) []byte {
	text := []byte(strconv.FormatFloat(v, 'g', 8, 64))
	var nibbles []byte
	for i := 0; i < len(text); i++ {
		switch c := text[i]; {
		case c >= '0' && c <= '9':
			nibbles = append(nibbles, c-'0')
		case c == '.':
			nibbles = append(nibbles, 0xa)
		case c == '-':
			nibbles = append(nibbles, 0xe)
		case c == 'e' && i+1 < len(text) && text[i+1] == '-':
			nibbles = append(nibbles, 0xc)
			i++
		case c == 'e':
			nibbles = append(nibbles, 0xb)
			if i+1 < len(text) && text[i+1] == '+' {
				i++
			}
		}
	}
	nibbles = append(nibbles, 0xf)
	if len(nibbles)%2 == 1 {
		nibbles = append(nibbles, 0xf)
	}
	b = append(b, 30)
	for i := 0; i < len(nibbles); i += 2 {
		b = append(b, nibbles[i]<<4|nibbles[i+1])
	}
	return b
}

// readCFF2Metrics reads the advance widths of the hmtx table of a font of
// CFF2 outlines, whose side bearings are those of the outlines of each
// instance.
func (in *fontInstancer) readCFF2Metrics() {
	maxp, hhea, hmtx := in.tables["maxp"], in.tables["hhea"], in.tables["hmtx"]
	numGlyphs := maxp.u16(4)
	numMetrics := hhea.u16(34)
	if numMetrics == 0 || numMetrics > numGlyphs {
		badVarFont("no horizontal metrics")
	}
	in.advance = make([]int, numGlyphs)
	in.lsb = make([]int, numGlyphs)
	for gid := 0; gid < numGlyphs; gid++ {
		in.advance[gid] = hmtx.u16(4 * min(gid, numMetrics-1))
	}
	in.cff2 = readCFF2(in.tables["CFF2"], numGlyphs)
}

// applyHVAR adds to each advance width its delta at the coordinates, of the
// HVAR table, by its delta-set index map or by the glyph's own index.
func (in *fontInstancer) applyHVAR() {
	hvar := in.tables["HVAR"]
	if hvar == nil {
		return
	}
	if hvar.u16(0) != 1 {
		badVarFont("an HVAR table of an unknown version")
	}
	store := newItemVarStore(hvar, hvar.u32(4), in.coords)
	mapAt := hvar.u32(8)
	for gid := range in.advance {
		outer, inner := 0, gid
		if mapAt != 0 {
			outer, inner = deltaSetIndex(hvar, mapAt, gid)
		}
		in.advance[gid] = max(otRound(float64(in.advance[gid])+store.delta(outer, inner)), 0)
	}
}

// deltaSetIndex returns the outer and inner index of the item of the glyph
// in the delta-set index map at the offset; the last one for a glyph past
// them.
func deltaSetIndex(t sfntData, at, gid int) (outer, inner int) {
	format := t.u8(at)
	entryFormat := t.u8(at + 1)
	var count, data int
	switch format {
	case 0:
		count, data = t.u16(at+2), at+4
	case 1:
		count, data = t.u32(at+2), at+6
	default:
		badVarFont("a delta-set index map of an unknown format")
	}
	if count == 0 {
		return 0, gid
	}
	size := (entryFormat>>4)&3 + 1
	innerBits := entryFormat&15 + 1
	entry := 0
	record := data + size*min(gid, count-1)
	for k := 0; k < size; k++ {
		entry = entry<<8 | t.u8(record+k)
	}
	return entry >> innerBits, entry & (1<<innerBits - 1)
}

// cff2Instance returns the font of the instance of a font of CFF2 outlines:
// its CFF table, and its metrics of its outlines and of the HVAR table.
func (in *fontInstancer) cff2Instance() []byte {
	font := in.cff2
	in.applyHVAR()
	runner := &cff2Runner{font: font, work: cff2WorkPerByte*len(font.t) + cff2WorkPerByte<<16}
	if font.vstore >= 0 {
		runner.store = newItemVarStore(font.t, font.vstore+2, in.coords)
	}
	numGlyphs := len(font.charStrings)
	in.glyphs = make([]varGlyph, numGlyphs)
	in.bounds = make([][4]int, numGlyphs)
	charStrings := make([][]byte, numGlyphs)
	// The charstrings written one after another in one buffer, each ending
	// where ends has it
	buffer := make([]byte, 0, len(font.t))
	ends := make([]int, numGlyphs)
	first := true
	var bbox [4]int
	for gid := range charStrings {
		glyph := runner.outline(gid)
		in.lsb[gid] = 0
		if !glyph.empty {
			b := glyph.bounds
			g := [4]int{int(math.Floor(b[0])), int(math.Floor(b[1])), int(math.Ceil(b[2])), int(math.Ceil(b[3]))}
			in.glyphs[gid].contours = 1
			in.bounds[gid] = g
			in.lsb[gid] = g[0]
			if first {
				bbox, first = g, false
			} else {
				bbox = [4]int{min(bbox[0], g[0]), min(bbox[1], g[1]), max(bbox[2], g[2]), max(bbox[3], g[3])}
			}
		}
		buffer = glyph.appendCharString(buffer, in.advance[gid])
		ends[gid] = len(buffer)
	}
	start := 0
	for gid, end := range ends {
		charStrings[gid] = buffer[start:end:end]
		start = end
	}
	tables := make(map[string][]byte)
	for tag, table := range in.tables {
		if !dropFromInstance[tag] && tag != "CFF2" && tag != "BASE" {
			tables[tag] = table
		}
	}
	psName := "Instance"
	if name := in.tables["name"]; name != nil {
		psName = in.postScriptName(name)
		tables["name"] = in.writeName(name)
	}
	tables["CFF "] = writeCFF(psName, charStrings, bbox, font.fontMatrix)
	tables["hmtx"] = in.writeHmtx()
	head := in.writeHead()
	putU16(head, 50, 0) // indexToLocFormat, of no loca table
	tables["head"] = head
	tables["hhea"] = in.writeHhea()
	in.patchMetrics(tables)
	if gpos := in.tables["GPOS"]; gpos != nil {
		tables["GPOS"] = in.patchGpos(gpos)
	}
	if cmap := in.rvrnCmap(); cmap != nil {
		tables["cmap"] = cmap
	}
	return writeSfnt(tables)
}
