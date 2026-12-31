// webplossless.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import "math/bits"

// webpLosslessSize returns the size in the header of a lossless image, 5 bytes.
func webpLosslessSize(data []byte) (width, height int) {
	if len(data) < 5 {
		panic(errWebPEnd)
	}
	if data[0] != 0x2F {
		panic("Invalid header of the lossless WebP image.")
	}
	header := webpUint32(data, 1)
	if header>>29 != 0 {
		panic("Unknown version of the lossless WebP image.")
	}
	return int(header&0x3FFF) + 1, int(header>>14&0x3FFF) + 1
}

// webpBits reads the bits of a lossless image, the least of a byte first.
type webpBits struct {
	data  []byte
	at    int    // The next byte
	value uint64 // The bits read from the bytes and not yet taken
	count int    // How many they are; past the end of the data they are zeros
	past  int    // The zeros added past the end
}

// fill makes at least 32 bits ready.
func (r *webpBits) fill() {
	for r.count < 32 {
		if r.at < len(r.data) {
			r.value |= uint64(r.data[r.at]) << r.count
			r.at++
		} else {
			r.past += 8
		}
		r.count += 8
	}
}

// read returns the number in the next n bits, at most 24.
func (r *webpBits) read(n int) int {
	r.fill()
	value := int(r.value & (1<<n - 1))
	r.value >>= n
	r.count -= n
	return value
}

// check panics when bits past the end of the data were taken.
func (r *webpBits) check() {
	if r.past > r.count {
		panic(errWebPEnd)
	}
}

// webpCode is a prefix code: a table of the symbols of the codes of up to 8
// bits, by the next bits, and the symbols of the longer ones in the order of
// their codes.
type webpCode struct {
	bits  int      // Of the table
	table []uint16 // A symbol, shifted by 4, and the length of its code, or 0 for a longer one
	// Of the longer codes: how many have each length, and the symbols
	counts  []uint16
	symbols []uint16
	first   int // The first code of a bit more than the table
}

const webpTableBits = 8

// newWebPCode returns the prefix code whose symbols have codes of the lengths,
// 0 for a symbol without one. The code has to be complete, but for that of one
// symbol, which takes no bits.
func newWebPCode(lengths []uint8) *webpCode {
	var counts [16]int
	last := 0
	for symbol, length := range lengths {
		if length > 0 {
			counts[length]++
			last = symbol
		}
	}
	used, longest, space := 0, 0, 0
	for length := 1; length < 16; length++ {
		used += counts[length]
		space += counts[length] << (15 - length)
		if counts[length] > 0 {
			longest = length
		}
	}
	if used == 1 {
		return &webpCode{table: []uint16{uint16(last << 4)}}
	}
	if space != 1<<15 {
		panic("Invalid prefix code in the WebP image.")
	}
	var next, offsets [16]int // The next code of each length, and the place of its symbol
	code, longer := 0, 0
	c := &webpCode{bits: min(longest, webpTableBits)}
	for length := 1; length < 16; length++ {
		code <<= 1
		next[length] = code
		code += counts[length]
		if length > c.bits {
			offsets[length] = longer
			longer += counts[length]
		}
	}
	c.table = make([]uint16, 1<<c.bits)
	if longer > 0 {
		c.first = next[c.bits+1]
		c.symbols = make([]uint16, longer)
		c.counts = make([]uint16, longest-c.bits)
		for i := range c.counts {
			c.counts[i] = uint16(counts[c.bits+1+i])
		}
	}
	for symbol, l := range lengths {
		length := int(l)
		if length == 0 {
			continue
		}
		if length > c.bits {
			c.symbols[offsets[length]] = uint16(symbol)
			offsets[length]++
			continue
		}
		// A code is read from its first bit, the least of the table's index
		reversed := int(bits.Reverse16(uint16(next[length])) >> (16 - length))
		next[length]++
		for i := reversed; i < len(c.table); i += 1 << length {
			c.table[i] = uint16(symbol<<4 | length)
		}
	}
	return c
}

// symbol reads a symbol of the prefix code.
func (r *webpBits) symbol(c *webpCode) int {
	if r.count < 32 {
		r.fill()
	}
	index := int(r.value & uint64(len(c.table)-1))
	if entry := int(c.table[index]); entry&15 != 0 || c.bits == 0 {
		r.value >>= entry & 15
		r.count -= entry & 15
		return entry >> 4
	}
	// The codes of a length follow one another, and those of the next length
	// follow the last of them with a bit more
	code := int(bits.Reverse16(uint16(index))) >> (16 - c.bits)
	value := r.value >> c.bits
	first, at := c.first, 0
	for i, count := range c.counts {
		code = code<<1 | int(value&1)
		value >>= 1
		if code-first < int(count) {
			r.value = value
			r.count -= c.bits + i + 1
			return int(c.symbols[at+code-first])
		}
		at += int(count)
		first = (first + int(count)) << 1
	}
	panic("Invalid prefix code in the WebP image.")
}

// webpGroup is the five prefix codes of a part of the image: of the green, the
// lengths and the color cache; of the red; the blue; the alpha; the distances.
type webpGroup [5]*webpCode

const (
	webpLiterals = 256 // The values of a color, before the lengths in the first code
	webpLengths  = 24
)

// readCode reads a prefix code of the number of symbols.
func (r *webpBits) readCode(size int) *webpCode {
	lengths := make([]uint8, size)
	if r.read(1) == 1 { // One or two symbols
		two := r.read(1) == 1
		symbol := r.read(1 + 7*r.read(1))
		// A distance has 40 symbols, and the numbers here can be larger
		if symbol >= size {
			panic("Invalid prefix code in the WebP image.")
		}
		lengths[symbol] = 1
		if two {
			if symbol = r.read(8); symbol >= size {
				panic("Invalid prefix code in the WebP image.")
			}
			lengths[symbol] = 1
		}
		return newWebPCode(lengths)
	}
	var codeLengths [19]uint8
	count := 4 + r.read(4)
	for i := 0; i < count; i++ {
		codeLengths[webpCodeLengthOrder[i]] = uint8(r.read(3))
	}
	left := size // The lengths and the repeats to read
	if r.read(1) == 1 {
		left = 2 + r.read(2+2*r.read(3))
		if left > size {
			panic("Invalid prefix code in the WebP image.")
		}
	}
	code := newWebPCode(codeLengths[:])
	previous := uint8(8)
	for at := 0; at < size && left > 0; left-- {
		symbol := r.symbol(code)
		if symbol < 16 {
			lengths[at] = uint8(symbol)
			at++
			if symbol != 0 {
				previous = uint8(symbol)
			}
			continue
		}
		value, repeat := uint8(0), 0
		switch symbol {
		case 16:
			value, repeat = previous, 3+r.read(2)
		case 17:
			repeat = 3 + r.read(3)
		default:
			repeat = 11 + r.read(7)
		}
		if at+repeat > size {
			panic("Invalid prefix code in the WebP image.")
		}
		for ; repeat > 0; repeat-- {
			lengths[at] = value
			at++
		}
	}
	return newWebPCode(lengths)
}

// readGroup reads the five prefix codes of a group.
func (r *webpBits) readGroup(cacheSize int) *webpGroup {
	group := new(webpGroup)
	for i := range group {
		size := webpLiterals
		if i == 0 {
			size += webpLengths + cacheSize
		} else if i == 4 {
			size = 40
		}
		group[i] = r.readCode(size)
		r.check()
	}
	return group
}

// readLZ77 returns the length or the distance of the prefix, with its bits.
func (r *webpBits) readLZ77(prefix int) int {
	if prefix < 4 {
		return prefix + 1
	}
	extra := (prefix - 2) >> 1
	return (2+prefix&1)<<extra + r.read(extra) + 1
}

// webpBlocks returns how many blocks of 1<<bits pixels the size takes.
func webpBlocks(size, bits int) int {
	return (size + 1<<bits - 1) >> bits
}

// readPixels reads the pixels of an image, or of one of the small images of its
// transforms and its groups of codes, which has a single group. The slice has
// room for the pixels of the capacity.
func (r *webpBits) readPixels(width, height int, main bool, capacity int) []uint32 {
	cacheBits := 0
	var cache []uint32
	if r.read(1) == 1 {
		cacheBits = r.read(4)
		if cacheBits < 1 || cacheBits > 11 {
			panic("Invalid color cache in the WebP image.")
		}
		cache = make([]uint32, 1<<cacheBits)
	}
	// The groups by their number, and which of them each block has
	groups := make([]*webpGroup, 1)
	var blocks []uint32
	blockBits, blockColumns := 0, 0
	if main && r.read(1) == 1 {
		blockBits = r.read(3) + 2
		blockColumns = webpBlocks(width, blockBits)
		blocks = r.readPixels(blockColumns, webpBlocks(height, blockBits), false, 0)
		last := 0
		for i, pixel := range blocks {
			blocks[i] = pixel >> 8 & 0xFFFF
			last = max(last, int(blocks[i]))
		}
		used := make([]bool, last+1)
		for _, group := range blocks {
			used[group] = true
		}
		// A group no block has is read and not kept: the number of a block
		// can be 65,535 in an image of a few pixels
		groups = make([]*webpGroup, last+1)
		for i := range groups {
			group := r.readGroup(len(cache))
			if used[i] {
				groups[i] = group
			}
		}
	} else {
		groups[0] = r.readGroup(len(cache))
	}

	pixels := make([]uint32, width*height, max(capacity, width*height))
	group := groups[0]
	cached := 0 // The pixels in the color cache
	for at, x, y := 0, 0, 0; at < len(pixels); {
		if blocks != nil {
			group = groups[blocks[(y>>blockBits)*blockColumns+x>>blockBits]]
		}
		symbol := r.symbol(group[0])
		switch {
		case symbol < webpLiterals:
			red := r.symbol(group[1])
			blue := r.symbol(group[2])
			alpha := r.symbol(group[3])
			pixels[at] = uint32(alpha)<<24 | uint32(red)<<16 | uint32(symbol)<<8 | uint32(blue)
			at++
			x++
		case symbol < webpLiterals+webpLengths:
			length := r.readLZ77(symbol - webpLiterals)
			distance := r.readLZ77(r.symbol(group[4]))
			if distance > 120 {
				distance -= 120
			} else {
				distance = max(1, webpDistances[2*distance-2]+webpDistances[2*distance-1]*width)
			}
			if distance > at || length > len(pixels)-at {
				r.check()
				panic("Invalid distance in the WebP image.")
			}
			for end := at + length; at < end; at++ {
				pixels[at] = pixels[at-distance]
			}
			x += length
		default:
			for ; cached < at; cached++ {
				cache[pixels[cached]*0x1E35A7BD>>(32-cacheBits)] = pixels[cached]
			}
			pixels[at] = cache[symbol-webpLiterals-webpLengths]
			at++
			x++
		}
		if x >= width {
			// A stream that ended is not read as zeros for all of the rows
			r.check()
			y += x / width
			x %= width
		}
	}
	return pixels
}

// webpTransform is what is undone after the pixels are read: a prediction of
// each from those before it, a prediction of its red and blue from its green, a
// subtraction of its green, or its color as a number in a table.
type webpTransform struct {
	kind   int
	bits   int      // Of the size of a block, or of the pixels in one for a table
	width  int      // The width of the image it gives
	pixels []uint32 // Of the blocks, or the colors of the table
}

const (
	webpPredictor = iota
	webpColor
	webpSubtractGreen
	webpColorTable
)

// webpDecodeLossless returns the pixels of a lossless image, each its alpha,
// red, green and blue, from the bytes after its size.
func webpDecodeLossless(data []byte, width, height int) []uint32 {
	r := &webpBits{data: data}
	var transforms []webpTransform
	seen := 0
	columns := width // Fewer when a table has several pixels in one
	for r.read(1) == 1 {
		t := webpTransform{kind: r.read(2), width: columns}
		if seen&(1<<t.kind) != 0 {
			panic("Repeated transform in the WebP image.")
		}
		seen |= 1 << t.kind
		switch t.kind {
		case webpPredictor, webpColor:
			t.bits = r.read(3) + 2
			t.pixels = r.readPixels(webpBlocks(columns, t.bits), webpBlocks(height, t.bits), false, 0)
		case webpColorTable:
			size := r.read(8) + 1
			colors := r.readPixels(size, 1, false, 0)
			for i := 1; i < size; i++ {
				colors[i] = webpAdd(colors[i], colors[i-1])
			}
			t.pixels = make([]uint32, 256) // Transparent black past the colors
			copy(t.pixels, colors)
			switch {
			case size <= 2:
				t.bits = 3
			case size <= 4:
				t.bits = 2
			case size <= 16:
				t.bits = 1
			}
			columns = webpBlocks(columns, t.bits)
		}
		transforms = append(transforms, t)
	}
	pixels := r.readPixels(columns, height, true, width*height)
	r.check()
	for i := len(transforms) - 1; i >= 0; i-- {
		t := &transforms[i]
		switch t.kind {
		case webpPredictor:
			t.undoPredictor(pixels, height)
		case webpColor:
			t.undoColor(pixels, height)
		case webpSubtractGreen:
			for i, pixel := range pixels {
				green := pixel >> 8 & 0xFF
				pixels[i] = pixel&0xFF00FF00 | (pixel&0x00FF00FF+green<<16+green)&0x00FF00FF
			}
		case webpColorTable:
			pixels = t.undoColorTable(pixels, height)
		}
	}
	return pixels
}

// webpAdd adds two pixels, each of the four values on its own.
func webpAdd(a, b uint32) uint32 {
	return (a&0xFF00FF00+b&0xFF00FF00)&0xFF00FF00 | (a&0x00FF00FF+b&0x00FF00FF)&0x00FF00FF
}

// webpAverage returns the average of two pixels, each of the four values on its
// own and rounded down.
func webpAverage(a, b uint32) uint32 {
	return a&b + (a^b)&0xFEFEFEFE>>1
}

// undoPredictor adds to each pixel its prediction from those before it.
func (t *webpTransform) undoPredictor(pixels []uint32, height int) {
	width := t.width
	pixels[0] = webpAdd(pixels[0], 0xFF000000)
	for i := 1; i < width; i++ { // The top row, from the left
		pixels[i] = webpAdd(pixels[i], pixels[i-1])
	}
	blockColumns := webpBlocks(width, t.bits)
	for y := 1; y < height; y++ {
		row := y * width
		pixels[row] = webpAdd(pixels[row], pixels[row-width]) // The left column, from above
		modes := t.pixels[(y>>t.bits)*blockColumns:]
		for x := 1; x < width; {
			mode := modes[x>>t.bits] >> 8 & 0x0F
			end := min(width, (x>>t.bits+1)<<t.bits)
			for i := row + x; i < row+end; i++ {
				// The pixel after the one above the last of a row is the
				// first of the row, as the specification has it
				left, above, before, after := pixels[i-1], pixels[i-width], pixels[i-width-1], pixels[i-width+1]
				var prediction uint32
				switch mode {
				case 1:
					prediction = left
				case 2:
					prediction = above
				case 3:
					prediction = after
				case 4:
					prediction = before
				case 5:
					prediction = webpAverage(webpAverage(left, after), above)
				case 6:
					prediction = webpAverage(left, before)
				case 7:
					prediction = webpAverage(left, above)
				case 8:
					prediction = webpAverage(before, above)
				case 9:
					prediction = webpAverage(above, after)
				case 10:
					prediction = webpAverage(webpAverage(left, before), webpAverage(above, after))
				case 11:
					prediction = webpSelect(left, above, before)
				case 12:
					prediction = webpClampFull(left, above, before)
				case 13:
					prediction = webpClampHalf(webpAverage(left, above), before)
				default:
					prediction = 0xFF000000
				}
				pixels[i] = webpAdd(pixels[i], prediction)
			}
			x = end
		}
	}
}

// webpSelect returns the left pixel or the one above, that closer to the sum of
// the two less the one before.
func webpSelect(left, above, before uint32) uint32 {
	toLeft, toAbove := 0, 0
	for shift := 0; shift < 32; shift += 8 {
		b := int(before >> shift & 0xFF)
		toLeft += webpAbs(int(above>>shift&0xFF) - b)
		toAbove += webpAbs(int(left>>shift&0xFF) - b)
	}
	if toLeft < toAbove {
		return left
	}
	return above
}

// webpAbs returns the value without its sign.
func webpAbs(value int) int {
	if value < 0 {
		return -value
	}
	return value
}

// webpClampFull returns a + b - c, each of the four values on its own.
func webpClampFull(a, b, c uint32) uint32 {
	var pixel uint32
	for shift := 0; shift < 32; shift += 8 {
		value := int(a>>shift&0xFF) + int(b>>shift&0xFF) - int(c>>shift&0xFF)
		pixel |= uint32(webpClamp(value)) << shift
	}
	return pixel
}

// webpClampHalf returns a + (a - b)/2, each of the four values on its own.
func webpClampHalf(a, b uint32) uint32 {
	var pixel uint32
	for shift := 0; shift < 32; shift += 8 {
		value := int(a >> shift & 0xFF)
		value += (value - int(b>>shift&0xFF)) / 2 // Rounded toward 0
		pixel |= uint32(webpClamp(value)) << shift
	}
	return pixel
}

// undoColor adds to the red and the blue of each pixel their predictions, of
// the red from the green and of the blue from the green and the red.
func (t *webpTransform) undoColor(pixels []uint32, height int) {
	blockColumns := webpBlocks(t.width, t.bits)
	i := 0
	for y := 0; y < height; y++ {
		blocks := t.pixels[(y>>t.bits)*blockColumns:]
		for x := 0; x < t.width; x++ {
			block := blocks[x>>t.bits]
			pixel := pixels[i]
			green := int(int8(pixel >> 8))
			red := int(pixel>>16) + int(int8(block))*green>>5
			blue := int(pixel) + int(int8(block>>8))*green>>5 + int(int8(block>>16))*int(int8(red))>>5
			pixels[i] = pixel&0xFF00FF00 | uint32(red&0xFF)<<16 | uint32(blue&0xFF)
			i++
		}
	}
}

// undoColorTable returns the pixels whose colors are those of the table at
// their green, which has 1, 2, 4 or 8 of them. They are written over the others,
// from the last to the first, as none is before the one it is made of.
func (t *webpTransform) undoColorTable(pixels []uint32, height int) []uint32 {
	columns := webpBlocks(t.width, t.bits)
	each := 8 >> t.bits // The bits of a pixel
	pixels = pixels[:t.width*height]
	i := len(pixels) - 1
	for y := height - 1; y >= 0; y-- {
		row := y * columns
		for x := t.width - 1; x >= 0; x-- {
			green := pixels[row+x>>t.bits] >> 8 & 0xFF
			shift := (x & (1<<t.bits - 1)) * each
			pixels[i] = t.pixels[green>>shift&(1<<each-1)]
			i--
		}
	}
	return pixels
}
