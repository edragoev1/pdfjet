// webplossy.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import "math/bits"

// webpLossySize returns the size in the header of a lossy image, 10 bytes.
func webpLossySize(data []byte) (width, height int) {
	if len(data) < 10 {
		panic(errWebPEnd)
	}
	// The first bit is 0 for a key frame, one drawn without another before it;
	// the version and the bit of a frame that is shown follow
	if data[0]&1 != 0 || data[0]>>1&7 > 3 || data[0]&0x10 == 0 ||
		data[3] != 0x9D || data[4] != 0x01 || data[5] != 0x2A {
		panic("Invalid header of the lossy WebP image.")
	}
	width = (int(data[6]) | int(data[7])<<8) & 0x3FFF
	height = (int(data[8]) | int(data[9])<<8) & 0x3FFF
	if width == 0 || height == 0 {
		panic("Invalid size of the lossy WebP image.")
	}
	return width, height
}

// webpBools reads the bits of a lossy image, each coded with the probability
// that it is 0, of 256.
type webpBools struct {
	data  []byte
	at    int    // The next byte
	value uint64 // The bits read, less the start of the interval
	count int    // How many of them are past the first 8
	width uint32 // The width of the interval, 128 to 255
	past  int    // The bytes of zeros read past the end
}

// newWebPBools returns the reader of the bits in the data.
func newWebPBools(data []byte) *webpBools {
	return &webpBools{data: data, count: -8, width: 255}
}

// bit reads a bit that is 0 with the probability, of 256.
func (r *webpBools) bit(probability uint8) int {
	for r.count < 0 {
		if r.at < len(r.data) {
			r.value = r.value<<8 | uint64(r.data[r.at])
			r.at++
		} else {
			r.value <<= 8
			r.past++
		}
		r.count += 8
	}
	split := 1 + ((r.width-1)*uint32(probability))>>8
	bit := 0
	if at := uint64(split) << r.count; r.value >= at {
		r.value -= at
		r.width -= split
		bit = 1
	} else {
		r.width = split
	}
	shift := bits.LeadingZeros8(uint8(r.width))
	r.width <<= shift
	r.count -= shift
	return bit
}

// number reads a number of n bits, the first the largest.
func (r *webpBools) number(n int) int {
	value := 0
	for ; n > 0; n-- {
		value = value<<1 | r.bit(128)
	}
	return value
}

// signed reads a number of n bits and its sign.
func (r *webpBools) signed(n int) int {
	value := r.number(n)
	if r.bit(128) == 1 {
		return -value
	}
	return value
}

// optional reads a bit and, when it is 1, a number of n bits and its sign, or
// returns 0.
func (r *webpBools) optional(n int) int {
	if r.bit(128) == 1 {
		return r.signed(n)
	}
	return 0
}

// check panics when the reader went past the end of its data. A writer may leave
// out the last bytes when they are 0. It panics too when the first byte is 255:
// the number the data is starts below the interval's width, which is 255.
func (r *webpBools) check() {
	if len(r.data) > 0 && r.data[0] == 255 {
		panic("Invalid data of the lossy WebP image.")
	}
	if r.past > 8 {
		panic(errWebPEnd)
	}
}

// The predictions of a macroblock and of its blocks of 4 by 4 pixels. The first
// four are of both.
const (
	webpDC         = iota // The average of the pixels above and to the left
	webpTrueMotion        // The pixel above and that to the left, less the one between
	webpVertical          // The pixels above
	webpHorizontal        // The pixels to the left
	webpLeftDown
	webpRightDown
	webpVerticalRight
	webpVerticalLeft
	webpHorizontalDown
	webpHorizontalUp
	webpBlocks4 // A macroblock whose 16 blocks have each their own
)

// webpQuantizer has the factors of the first coefficient of a block and of the
// others, for the blocks of the luma, of its averages, and of the chroma.
type webpQuantizer struct {
	luma, averages, chroma [2]int
}

// webpFilter is how the edges of a macroblock are smoothed.
type webpFilter struct {
	level int
	inner bool // If the edges of the blocks in it are too
}

// webpLossy is the state of the decoder of a lossy image.
type webpLossy struct {
	columns, rows int // Of macroblocks, 16 by 16 pixels

	header *webpBools   // The header and the predictions
	parts  []*webpBools // The coefficients, of a row of macroblocks each in turn

	segmented       bool // If a macroblock has one of four levels
	readsSegments   bool
	segmentAbsolute bool
	segmentQuantity [4]int
	segmentLevel    [4]int
	segmentChances  [3]uint8

	simpleFilter bool
	filterLevel  int
	sharpness    int
	filterDeltas bool
	intraDelta   int // The change of the level of a macroblock, all of a key frame
	blocks4Delta int // and of one whose blocks have each a prediction

	quantizers [4]webpQuantizer
	skips      bool
	skipChance uint8
	chances    [1056]uint8 // By the kind of the block, the band, the context and the node

	// The planes, with a column to the left and a row above of the pixels
	// outside the image, and four pixels to the right in the rows
	y, u, v           []byte
	yStride, uvStride int
	aboveModes        []uint8 // The predictions of the blocks above, four a macroblock
	leftModes         [4]uint8
	aboveFull         []uint8 // If the blocks above had coefficients: 4 Y, 2 U, 2 V and 1 of the averages
	leftFull          [9]uint8
	filters           []webpFilter
	coefficients      [400]int16 // Of the 16 blocks of Y, the 4 of U, the 4 of V and the averages
	modes             [16]uint8  // The predictions of the blocks of the macroblock
	hasBlock          [25]bool   // The blocks with coefficients other than 0
}

// webpDecodeLossy returns the red, green and blue of the pixels of a lossy image.
func webpDecodeLossy(data []byte, width, height int) []byte {
	d := new(webpLossy)
	d.columns, d.rows = (width+15)>>4, (height+15)>>4
	d.readHeader(data)
	d.allocate()
	for row := 0; row < d.rows; row++ {
		d.leftModes = [4]uint8{}
		d.leftFull = [9]uint8{}
		part := d.parts[row%len(d.parts)]
		for column := 0; column < d.columns; column++ {
			d.readMacroblock(row, column, part)
		}
		d.header.check()
		part.check()
	}
	if d.filterLevel > 0 {
		d.smooth()
	}
	return d.colors(width, height)
}

// readHeader reads the header of the frame.
func (d *webpLossy) readHeader(data []byte) {
	size := webpUint24(data, 0) >> 5
	data = data[10:]
	if size > len(data) {
		panic(errWebPEnd)
	}
	r := newWebPBools(data[:size])
	d.header = r
	data = data[size:]
	r.check()
	r.number(2) // The color space, of which there is one, and if values can be past 255
	d.segmentChances = [3]uint8{255, 255, 255}
	if d.segmented = r.bit(128) == 1; d.segmented {
		d.readsSegments = r.bit(128) == 1
		if r.bit(128) == 1 {
			d.segmentAbsolute = r.bit(128) == 1
			for i := range d.segmentQuantity {
				d.segmentQuantity[i] = r.optional(7)
			}
			for i := range d.segmentLevel {
				d.segmentLevel[i] = r.optional(6)
			}
		}
		if d.readsSegments {
			for i := range d.segmentChances {
				if r.bit(128) == 1 {
					d.segmentChances[i] = uint8(r.number(8))
				}
			}
		}
	}
	d.simpleFilter = r.bit(128) == 1
	d.filterLevel = r.number(6)
	d.sharpness = r.number(3)
	if d.filterDeltas = r.bit(128) == 1; d.filterDeltas && r.bit(128) == 1 {
		// Four of the frame a macroblock is predicted from, the first this one,
		// and four of its prediction, the first that of 16 blocks
		var deltas [8]int
		for i := range deltas {
			deltas[i] = r.optional(6)
		}
		d.intraDelta, d.blocks4Delta = deltas[0], deltas[4]
	}
	d.readParts(data, 1<<r.number(2))
	d.readQuantizers()
	r.number(1) // If the probabilities are kept for the next frame
	for i := range d.chances {
		d.chances[i] = webpChances[i]
		if r.bit(webpChanceUpdates[i]) == 1 {
			d.chances[i] = uint8(r.number(8))
		}
	}
	if d.skips = r.bit(128) == 1; d.skips {
		d.skipChance = uint8(r.number(8))
	}
	r.check()
}

// readParts finds the parts of the coefficients, whose lengths, but for the
// last, come before them.
func (d *webpLossy) readParts(data []byte, count int) {
	at := 3 * (count - 1)
	if at > len(data) {
		panic(errWebPEnd)
	}
	for i := 0; i < count; i++ {
		end := len(data)
		if i < count-1 {
			end = at + webpUint24(data, 3*i)
			if end > len(data) {
				panic(errWebPEnd)
			}
		}
		d.parts = append(d.parts, newWebPBools(data[at:end]))
		at = end
	}
}

// readQuantizers reads the factors of the coefficients, one set or one for each
// of the four segments.
func (d *webpLossy) readQuantizers() {
	r := d.header
	base := r.number(7)
	var deltas [5]int
	for i := range deltas {
		deltas[i] = r.optional(4)
	}
	for i := range d.quantizers {
		index := base
		if d.segmented {
			index = d.segmentQuantity[i]
			if !d.segmentAbsolute {
				index += base
			}
		}
		first := func(delta int) int { return int(webpFirstFactors[min(127, max(0, index+delta))]) }
		other := func(delta int) int { return int(webpOtherFactors[min(127, max(0, index+delta))]) }
		q := &d.quantizers[i]
		q.luma = [2]int{first(deltas[0]), other(0)}
		q.averages = [2]int{2 * first(deltas[1]), max(8, other(deltas[2])*155/100)}
		q.chroma = [2]int{min(132, first(deltas[3])), other(deltas[4])}
	}
}

// allocate makes the planes, with 127 above the image and 129 to its left.
func (d *webpLossy) allocate() {
	d.yStride, d.uvStride = 16*d.columns+5, 8*d.columns+1
	plane := func(stride, rows int) []byte {
		pixels := make([]byte, stride*(rows+1))
		for i := 0; i < stride; i++ {
			pixels[i] = 127
		}
		for i := stride; i < len(pixels); i += stride {
			pixels[i] = 129
		}
		return pixels
	}
	d.y = plane(d.yStride, 16*d.rows)
	d.u = plane(d.uvStride, 8*d.rows)
	d.v = plane(d.uvStride, 8*d.rows)
	d.aboveModes = make([]uint8, 4*d.columns)
	d.aboveFull = make([]uint8, 9*d.columns)
	d.filters = make([]webpFilter, d.columns*d.rows)
}

// readMacroblock reads a macroblock, its predictions and its coefficients, and
// draws it.
func (d *webpLossy) readMacroblock(row, column int, part *webpBools) {
	r := d.header
	segment := 0
	if d.readsSegments {
		if r.bit(d.segmentChances[0]) == 0 {
			segment = r.bit(d.segmentChances[1])
		} else {
			segment = 2 + r.bit(d.segmentChances[2])
		}
	}
	skipped := d.skips && r.bit(d.skipChance) == 1
	mode := d.readLumaMode(column)
	chromaMode := webpDC
	if r.bit(142) == 1 {
		if r.bit(114) == 0 {
			chromaMode = webpVertical
		} else if r.bit(183) == 0 {
			chromaMode = webpHorizontal
		} else {
			chromaMode = webpTrueMotion
		}
	}

	above := d.aboveFull[9*column : 9*column+9]
	coded := false
	d.hasBlock = [25]bool{}
	if skipped {
		// The averages of a macroblock without them are those of the last
		// one that has them
		last := 9
		if mode == webpBlocks4 {
			last = 8
		}
		for i := 0; i < last; i++ {
			above[i], d.leftFull[i] = 0, 0
		}
	} else {
		d.coefficients = [400]int16{}
		coded = d.readCoefficients(part, mode, above, &d.quantizers[segment])
	}
	d.filters[row*d.columns+column] = d.filterOf(segment, mode, coded)

	y := (16*row+1)*d.yStride + 16*column + 1
	if mode == webpBlocks4 {
		d.drawBlocks(y, row, column)
	} else {
		webpPredict(d.y, y, d.yStride, 16, mode, row > 0, column > 0)
		for i := 0; i < 16; i++ {
			if d.hasBlock[i] {
				webpAddBlock(d.y, y+4*(i>>2)*d.yStride+4*(i&3), d.yStride, d.coefficients[16*i:])
			}
		}
	}
	at := (8*row+1)*d.uvStride + 8*column + 1
	for i, plane := range [2][]byte{d.u, d.v} {
		webpPredict(plane, at, d.uvStride, 8, chromaMode, row > 0, column > 0)
		for j := 0; j < 4; j++ {
			if block := 16 + 4*i + j; d.hasBlock[block] {
				webpAddBlock(plane, at+4*(j>>1)*d.uvStride+4*(j&1), d.uvStride, d.coefficients[16*block:])
			}
		}
	}
}

// readLumaMode reads the prediction of the luma of a macroblock, and those of
// its blocks, each by those above and to the left of it.
func (d *webpLossy) readLumaMode(column int) int {
	r := d.header
	above := d.aboveModes[4*column : 4*column+4]
	if r.bit(145) == 0 {
		for i := range d.modes {
			x, y := i&3, i>>2
			at := 9 * (10*int(above[x]) + int(d.leftModes[y]))
			mode := r.readBlockMode(webpModeChances[at : at+9])
			d.modes[i], above[x], d.leftModes[y] = mode, mode, mode
		}
		return webpBlocks4
	}
	mode := webpDC
	if r.bit(156) == 0 {
		if r.bit(163) == 1 {
			mode = webpVertical
		}
	} else if r.bit(128) == 0 {
		mode = webpHorizontal
	} else {
		mode = webpTrueMotion
	}
	for i := range above {
		above[i], d.leftModes[i] = uint8(mode), uint8(mode)
	}
	return mode
}

// readBlockMode reads the prediction of a block of 4 by 4 pixels.
func (r *webpBools) readBlockMode(chances []uint8) uint8 {
	switch {
	case r.bit(chances[0]) == 0:
		return webpDC
	case r.bit(chances[1]) == 0:
		return webpTrueMotion
	case r.bit(chances[2]) == 0:
		return webpVertical
	case r.bit(chances[3]) == 0:
		if r.bit(chances[4]) == 0 {
			return webpHorizontal
		}
		if r.bit(chances[5]) == 0 {
			return webpRightDown
		}
		return webpVerticalRight
	case r.bit(chances[6]) == 0:
		return webpLeftDown
	case r.bit(chances[7]) == 0:
		return webpVerticalLeft
	case r.bit(chances[8]) == 0:
		return webpHorizontalDown
	}
	return webpHorizontalUp
}

// readCoefficients reads the coefficients of the blocks of a macroblock, and
// reports whether it has any.
func (d *webpLossy) readCoefficients(r *webpBools, mode int, above []uint8, q *webpQuantizer) bool {
	left := &d.leftFull
	coded := false
	kind, first := 3, 0 // Of the blocks of the luma: whole, or without their averages
	if mode != webpBlocks4 {
		kind, first = 0, 1
		averages := d.coefficients[384:]
		full := d.readBlock(r, 1, int(above[8]+left[8]), 0, q.averages, averages)
		above[8], left[8] = full, full
		if full == 1 {
			coded = true
			webpUndoAverages(averages, d.coefficients[:])
			for i := 0; i < 16; i++ {
				d.hasBlock[i] = d.coefficients[16*i] != 0
			}
		}
	}
	for i := 0; i < 16; i++ {
		x, y := i&3, i>>2
		full := d.readBlock(r, kind, int(above[x]+left[y]), first, q.luma, d.coefficients[16*i:])
		above[x], left[y] = full, full
		if full == 1 {
			coded, d.hasBlock[i] = true, true
		}
	}
	for i := 16; i < 24; i++ {
		// Two across and two down of U, and then of V
		x, y := 4+(i-16)>>2*2+i&1, 4+(i-16)>>2*2+i>>1&1
		full := d.readBlock(r, 2, int(above[x]+left[y]), 0, q.chroma, d.coefficients[16*i:])
		above[x], left[y] = full, full
		if full == 1 {
			coded, d.hasBlock[i] = true, true
		}
	}
	return coded
}

// readBlock reads the coefficients of a block, times their factors, from the
// first given, and returns 1, or 0 for a block that ends before the first.
func (d *webpLossy) readBlock(r *webpBools, kind, context, first int, factors [2]int, block []int16) uint8 {
	kindAt := 264 * kind
	at := kindAt + 33*int(webpBands[first]) + 11*context
	if r.bit(d.chances[at]) == 0 {
		return 0
	}
	for i := first; ; {
		// A coefficient of 0 is not the last, so the end is not asked after it
		if r.bit(d.chances[at+1]) == 0 {
			if i++; i == 16 {
				return 1
			}
			at = kindAt + 33*int(webpBands[i])
			continue
		}
		value := 1
		if r.bit(d.chances[at+2]) == 1 {
			value = r.readValue(d.chances[at : at+11])
		}
		next := 11
		if value > 1 {
			next = 22
		}
		if r.bit(128) == 1 {
			value = -value
		}
		// In 16 bits, as the specification has it
		block[webpZigzag[i]] = int16(value * factors[min(i, 1)])
		if i++; i == 16 {
			return 1
		}
		at = kindAt + 33*int(webpBands[i]) + next
		if r.bit(d.chances[at]) == 0 {
			return 1
		}
	}
}

// readValue reads a coefficient of 2 or more, without its sign.
func (r *webpBools) readValue(chances []uint8) int {
	if r.bit(chances[3]) == 0 {
		if r.bit(chances[4]) == 0 {
			return 2
		}
		return 3 + r.bit(chances[5])
	}
	// The ranges of the values, each with the probabilities of its bits
	kind := 0
	if r.bit(chances[6]) == 0 {
		kind = r.bit(chances[7])
	} else if r.bit(chances[8]) == 0 {
		kind = 2 + r.bit(chances[9])
	} else {
		kind = 4 + r.bit(chances[10])
	}
	value := 0
	for _, chance := range webpExtraChances[kind] {
		value = value<<1 | r.bit(chance)
	}
	return int(webpExtraBases[kind]) + value
}

// webpUndoAverages undoes the Walsh-Hadamard transform of the averages of the
// 16 blocks of the luma, and makes each the first coefficient of its block.
func webpUndoAverages(in, out []int16) {
	var t [16]int
	for i := 0; i < 4; i++ {
		a, b := int(in[i])+int(in[12+i]), int(in[4+i])+int(in[8+i])
		c, d := int(in[4+i])-int(in[8+i]), int(in[i])-int(in[12+i])
		t[i] = int(int16(a + b))
		t[4+i] = int(int16(c + d))
		t[8+i] = int(int16(a - b))
		t[12+i] = int(int16(d - c))
	}
	for i := 0; i < 16; i += 4 {
		a, b := t[i]+t[i+3]+3, t[i+1]+t[i+2]
		c, d := t[i+1]-t[i+2], t[i]-t[i+3]+3
		out[16*i] = int16((a + b) >> 3)
		out[16*i+16] = int16((c + d) >> 3)
		out[16*i+32] = int16((a - b) >> 3)
		out[16*i+48] = int16((d - c) >> 3)
	}
}

// webpAddBlock undoes the cosine transform of a block of 4 by 4 pixels and adds
// it to the prediction in the plane.
func webpAddBlock(plane []byte, at, stride int, in []int16) {
	const (
		cosine = 20091 // sqrt(2)*cos(pi/8) - 1, of 65,536
		sine   = 35468 // sqrt(2)*sin(pi/8), of 65,536
	)
	var t [16]int
	for i := 0; i < 4; i++ {
		i0, i1, i2, i3 := int(in[i]), int(in[4+i]), int(in[8+i]), int(in[12+i])
		a, b := i0+i2, i0-i2
		c := (i1*sine)>>16 - i3 - (i3*cosine)>>16
		d := i1 + (i1*cosine)>>16 + (i3*sine)>>16
		t[i] = int(int16(a + d))
		t[4+i] = int(int16(b + c))
		t[8+i] = int(int16(b - c))
		t[12+i] = int(int16(a - d))
	}
	for i := 0; i < 16; i += 4 {
		i0, i1, i2, i3 := t[i]+4, t[i+1], t[i+2], t[i+3]
		a, b := i0+i2, i0-i2
		c := (i1*sine)>>16 - i3 - (i3*cosine)>>16
		d := i1 + (i1*cosine)>>16 + (i3*sine)>>16
		row := plane[at : at+4]
		row[0] = webpClamp(int(row[0]) + (a+d)>>3)
		row[1] = webpClamp(int(row[1]) + (b+c)>>3)
		row[2] = webpClamp(int(row[2]) + (b-c)>>3)
		row[3] = webpClamp(int(row[3]) + (a-d)>>3)
		at += stride
	}
}

// webpPredict draws the prediction of a square of the plane, 16 pixels of the
// luma or 8 of the chroma, from the row above it and the column to its left.
func webpPredict(plane []byte, at, stride, size, mode int, hasAbove, hasLeft bool) {
	above := plane[at-stride : at-stride+size]
	switch mode {
	case webpVertical:
		for y := 0; y < size; y++ {
			copy(plane[at+y*stride:], above)
		}
	case webpHorizontal:
		for y := 0; y < size; y++ {
			webpFill(plane[at+y*stride:at+y*stride+size], plane[at+y*stride-1])
		}
	case webpTrueMotion:
		webpPredictTrueMotion(plane, at, stride, size)
	default:
		// The average of the pixels that are in the image
		sum, count := 0, 0
		if hasAbove {
			for _, pixel := range above {
				sum += int(pixel)
			}
			count += size
		}
		if hasLeft {
			for y := 0; y < size; y++ {
				sum += int(plane[at+y*stride-1])
			}
			count += size
		}
		average := 128
		if count > 0 {
			average = (sum + count/2) / count
		}
		for y := 0; y < size; y++ {
			webpFill(plane[at+y*stride:at+y*stride+size], byte(average))
		}
	}
}

// webpFill sets the pixels to the value.
func webpFill(pixels []byte, value byte) {
	for i := range pixels {
		pixels[i] = value
	}
}

// webpPredictTrueMotion draws a square of the plane, each pixel the one above the
// square and the one to its left, less the one at the corner.
func webpPredictTrueMotion(plane []byte, at, stride, size int) {
	above := plane[at-stride : at-stride+size]
	corner := int(plane[at-stride-1])
	for y := 0; y < size; y++ {
		row := plane[at+y*stride : at+y*stride+size]
		change := int(plane[at+y*stride-1]) - corner
		for x := range row {
			row[x] = webpClamp(int(above[x]) + change)
		}
	}
}

// drawBlocks draws the luma of a macroblock whose blocks have each a prediction.
func (d *webpLossy) drawBlocks(at, row, column int) {
	stride := d.yStride
	// The four pixels above and to the right of the macroblock are those of its
	// blocks at the right that are lower too, as the macroblock there is not drawn
	var corner [4]byte
	copy(corner[:], d.y[at-stride+16:])
	if row > 0 && column == d.columns-1 {
		webpFill(corner[:], d.y[at-stride+15])
	}
	var edge [13]int // The pixels to the left, from below, the corner and those above
	for i := 0; i < 16; i++ {
		block := at + 4*(i>>2)*stride + 4*(i&3)
		for j := 0; j < 4; j++ {
			edge[3-j] = int(d.y[block+j*stride-1])
		}
		for j := 0; j < 9; j++ {
			if j > 4 && i&3 == 3 {
				edge[4+j] = int(corner[j-5])
			} else {
				edge[4+j] = int(d.y[block-stride-1+j])
			}
		}
		webpPredictBlock(d.y, block, stride, int(d.modes[i]), &edge)
		if d.hasBlock[i] {
			webpAddBlock(d.y, block, stride, d.coefficients[16*i:])
		}
	}
}

// webpPredictBlock draws the prediction of a block of 4 by 4 pixels from its
// edge: the four pixels to its left from below, the corner, and eight above.
func webpPredictBlock(plane []byte, at, stride, mode int, edge *[13]int) {
	// The average of three pixels of the edge, the one in the middle twice, and
	// the average of two
	three := func(i int) byte { return byte((edge[i-1] + 2*edge[i] + edge[i+1] + 2) >> 2) }
	two := func(i int) byte { return byte((edge[i] + edge[i+1] + 1) >> 1) }
	set := func(x, y int, value byte) { plane[at+y*stride+x] = value }
	switch mode {
	case webpDC:
		sum := 4
		for i := 0; i < 4; i++ {
			sum += edge[i] + edge[5+i]
		}
		for y := 0; y < 4; y++ {
			webpFill(plane[at+y*stride:at+y*stride+4], byte(sum>>3))
		}
	case webpTrueMotion:
		webpPredictTrueMotion(plane, at, stride, 4)
	case webpVertical:
		for x := 0; x < 4; x++ {
			value := three(5 + x)
			for y := 0; y < 4; y++ {
				set(x, y, value)
			}
		}
	case webpHorizontal:
		for y := 0; y < 4; y++ {
			value := byte((edge[1] + 3*edge[0] + 2) >> 2) // The last has none below
			if y < 3 {
				value = three(3 - y)
			}
			webpFill(plane[at+y*stride:at+y*stride+4], value)
		}
	case webpLeftDown:
		for y := 0; y < 4; y++ {
			for x := 0; x < 4; x++ {
				if x+y == 6 {
					set(x, y, byte((edge[11]+3*edge[12]+2)>>2))
				} else {
					set(x, y, three(6+x+y))
				}
			}
		}
	case webpRightDown:
		for y := 0; y < 4; y++ {
			for x := 0; x < 4; x++ {
				set(x, y, three(4+x-y))
			}
		}
	case webpVerticalRight:
		// Two pixels down for one across: along the row above, between its
		// pixels in the even rows, and then down the column to the left
		for y := 0; y < 4; y++ {
			for x := 0; x < 4; x++ {
				switch place := 2*x - y; {
				case place < 0:
					set(x, y, three(5+place))
				case place&1 == 0:
					set(x, y, two(4+place/2))
				default:
					set(x, y, three(5+place/2))
				}
			}
		}
	case webpHorizontalDown:
		// The same, across for down
		for y := 0; y < 4; y++ {
			for x := 0; x < 4; x++ {
				switch place := 2*y - x; {
				case place < 0:
					set(x, y, three(3-place))
				case place&1 == 0:
					set(x, y, two(3-place/2))
				default:
					set(x, y, three(3-place/2))
				}
			}
		}
	case webpVerticalLeft:
		for y := 0; y < 4; y++ {
			for x := 0; x < 4; x++ {
				if y&1 == 0 {
					set(x, y, two(5+x+y/2))
				} else {
					set(x, y, three(6+x+y/2))
				}
			}
		}
		// The last two do not follow the others
		set(3, 2, three(10))
		set(3, 3, three(11))
	default: // webpHorizontalUp
		for y := 0; y < 4; y++ {
			for x := 0; x < 4; x++ {
				switch place := 2*y + x; {
				case place > 5:
					set(x, y, byte(edge[0]))
				case place == 5:
					set(x, y, byte((edge[1]+3*edge[0]+2)>>2))
				case place&1 == 0:
					set(x, y, two(2-place/2))
				default:
					set(x, y, three(2-place/2))
				}
			}
		}
	}
}

// filterOf returns how the edges of a macroblock are smoothed.
func (d *webpLossy) filterOf(segment, mode int, coded bool) webpFilter {
	level := d.filterLevel
	if d.segmented {
		if d.segmentAbsolute {
			level = d.segmentLevel[segment]
		} else {
			level += d.segmentLevel[segment]
		}
		level = min(63, max(0, level))
	}
	if d.filterDeltas {
		level += d.intraDelta
		if mode == webpBlocks4 {
			level += d.blocks4Delta
		}
		level = min(63, max(0, level))
	}
	return webpFilter{level, coded || mode == webpBlocks4}
}

// smooth smooths the edges of the macroblocks and of the blocks in them, once
// all of them are drawn: for each the edge to its left, those down it, the edge
// above it and those across it.
func (d *webpLossy) smooth() {
	for row := 0; row < d.rows; row++ {
		for column := 0; column < d.columns; column++ {
			filter := d.filters[row*d.columns+column]
			level := filter.level
			if level == 0 {
				continue
			}
			inside := level // The most two pixels on a side of the edge differ
			if d.sharpness > 0 {
				if d.sharpness > 4 {
					inside >>= 2
				} else {
					inside >>= 1
				}
				inside = min(inside, 9-d.sharpness)
			}
			inside = max(inside, 1)
			inner := 2*level + inside // The most the pixels across it do
			outer := inner + 4
			steep := 0
			if level >= 40 {
				steep = 2
			} else if level >= 15 {
				steep = 1
			}
			ys, uvs := d.yStride, d.uvStride
			y := (16*row+1)*ys + 16*column + 1
			uv := (8*row+1)*uvs + 8*column + 1
			for _, down := range [2]bool{true, false} {
				// The pixels across the edge are a step from one another, and
				// those along it another step
				across, along, acrossUV, alongUV := 1, ys, 1, uvs
				first := column == 0
				if !down {
					across, along, acrossUV, alongUV = ys, 1, uvs, 1
					first = row == 0
				}
				if d.simpleFilter {
					if !first {
						webpSmoothSimple(d.y, y, across, along, outer)
					}
					for i := 4; i < 16 && filter.inner; i += 4 {
						webpSmoothSimple(d.y, y+i*across, across, along, inner)
					}
					continue
				}
				if !first {
					webpSmoothOuter(d.y, y, across, along, 16, outer, inside, steep)
					webpSmoothOuter(d.u, uv, acrossUV, alongUV, 8, outer, inside, steep)
					webpSmoothOuter(d.v, uv, acrossUV, alongUV, 8, outer, inside, steep)
				}
				if filter.inner {
					for i := 4; i < 16; i += 4 {
						webpSmoothInner(d.y, y+i*across, across, along, 16, inner, inside, steep)
					}
					webpSmoothInner(d.u, uv+4*acrossUV, acrossUV, alongUV, 8, inner, inside, steep)
					webpSmoothInner(d.v, uv+4*acrossUV, acrossUV, alongUV, 8, inner, inside, steep)
				}
			}
		}
	}
}

// webpSigned returns the value kept to a signed byte.
func webpSigned(value int) int {
	return min(127, max(-128, value))
}

// webpMove adds the change to a pixel, kept to a byte.
func webpMove(plane []byte, at, change int) {
	plane[at] = webpClamp(int(plane[at]) + change)
}

// webpEdgeDiffers reports whether the two pixels on each side of the edge differ
// by more than the limit.
func webpEdgeDiffers(plane []byte, at, across, limit int) bool {
	p1, p0 := int(plane[at-2*across]), int(plane[at-across])
	q0, q1 := int(plane[at]), int(plane[at+across])
	return 2*webpAbs(p0-q0)+webpAbs(p1-q1)>>1 > limit
}

// webpSmoothPair brings the two pixels at the edge closer, by the pixels past
// them too when wide is true, and returns the change.
func webpSmoothPair(plane []byte, at, across int, wide bool) int {
	change := 3 * (int(plane[at]) - int(plane[at-across]))
	if wide {
		change += webpSigned(int(plane[at-2*across]) - int(plane[at+across]))
	}
	change = webpSigned(change)
	after := webpSigned(change+4) >> 3
	webpMove(plane, at-across, webpSigned(change+3)>>3)
	webpMove(plane, at, -after)
	return after
}

// webpSmoothSimple smooths an edge of the luma with the simple filter.
func webpSmoothSimple(plane []byte, at, across, along, limit int) {
	for i := 0; i < 16; i++ {
		if !webpEdgeDiffers(plane, at, across, limit) {
			webpSmoothPair(plane, at, across, true)
		}
		at += along
	}
}

// webpIsSmooth reports whether the four pixels on each side of the edge differ
// little enough from the next for the edge to be smoothed.
func webpIsSmooth(plane []byte, at, across, limit, inside int) bool {
	if webpEdgeDiffers(plane, at, across, limit) {
		return false
	}
	p3, p2 := int(plane[at-4*across]), int(plane[at-3*across])
	p1, p0 := int(plane[at-2*across]), int(plane[at-across])
	q0, q1 := int(plane[at]), int(plane[at+across])
	q2, q3 := int(plane[at+2*across]), int(plane[at+3*across])
	return webpAbs(p3-p2) <= inside && webpAbs(p2-p1) <= inside && webpAbs(p1-p0) <= inside &&
		webpAbs(q3-q2) <= inside && webpAbs(q2-q1) <= inside && webpAbs(q1-q0) <= inside
}

// webpIsSteep reports whether the two pixels on a side of the edge differ by
// more than the limit.
func webpIsSteep(plane []byte, at, across, limit int) bool {
	return webpAbs(int(plane[at-2*across])-int(plane[at-across])) > limit ||
		webpAbs(int(plane[at+across])-int(plane[at])) > limit
}

// webpSmoothOuter smooths an edge between two macroblocks.
func webpSmoothOuter(plane []byte, at, across, along, length, limit, inside, steep int) {
	for ; length > 0; length-- {
		if webpIsSmooth(plane, at, across, limit, inside) {
			if webpIsSteep(plane, at, across, steep) {
				webpSmoothPair(plane, at, across, true)
			} else {
				w := webpSigned(webpSigned(int(plane[at-2*across])-int(plane[at+across])) +
					3*(int(plane[at])-int(plane[at-across])))
				for i, part := range [3]int{27, 18, 9} {
					change := (part*w + 63) >> 7
					webpMove(plane, at-(i+1)*across, change)
					webpMove(plane, at+i*across, -change)
				}
			}
		}
		at += along
	}
}

// webpSmoothInner smooths an edge between two blocks of a macroblock.
func webpSmoothInner(plane []byte, at, across, along, length, limit, inside, steep int) {
	for ; length > 0; length-- {
		if webpIsSmooth(plane, at, across, limit, inside) {
			wide := webpIsSteep(plane, at, across, steep)
			change := (webpSmoothPair(plane, at, across, wide) + 1) >> 1
			if !wide {
				webpMove(plane, at-2*across, change)
				webpMove(plane, at+across, -change)
			}
		}
		at += along
	}
}

// colors returns the red, green and blue of the pixels. The chroma, a pixel for
// two by two of the luma, is weighed by its distance: 9 parts of the nearest, 3 of
// each of the two beside it and 1 of the one across.
func (d *webpLossy) colors(width, height int) []byte {
	rgb := make([]byte, 3*width*height)
	lastX, lastY := (width+1)/2-1, (height+1)/2-1
	j := 0
	for y := 0; y < height; y++ {
		luma := d.y[(y+1)*d.yStride+1:]
		near := y / 2
		far := max(0, near-1)
		if y&1 == 1 {
			far = min(lastY, near+1)
		}
		near, far = (near+1)*d.uvStride+1, (far+1)*d.uvStride+1
		u0, u1 := d.u[near:], d.u[far:]
		v0, v1 := d.v[near:], d.v[far:]
		for x := 0; x < width; x++ {
			a := x / 2
			b := max(0, a-1)
			if x&1 == 1 {
				b = min(lastX, a+1)
			}
			u := (9*int(u0[a])+3*int(u0[b])+3*int(u1[a])+int(u1[b])+8)>>4 - 128
			v := (9*int(v0[a])+3*int(v0[b])+3*int(v1[a])+int(v1[b])+8)>>4 - 128
			// ITU-R BT.601, whose luma is 16 to 235, in parts of 65,536
			c := 76309*(int(luma[x])-16) + 32768
			rgb[j] = webpClamp((c + 104597*v) >> 16)
			rgb[j+1] = webpClamp((c - 25675*u - 53279*v) >> 16)
			rgb[j+2] = webpClamp((c + 132201*u) >> 16)
			j += 3
		}
	}
	return rgb
}
