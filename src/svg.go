// svg.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

// Floating point: every float multiplication in this file is wrapped in
// float32(...) or float64(...) on purpose, so that Go's arm64 compiler does
// not fuse it with an addition and round otherwise than amd64 and the other
// ports. Keep the wrapping; see "Floating point on ARM" in README.md.
// check-no-fma.sh fails if one is removed.

import (
	"fmt"
	"iter"
	"math"
	"strconv"
	"strings"
	"unicode"
)

// svgParser converts svgParser path data to PDF path operations.
type svgParser struct {
}

// newSVGParser creates an svgParser object.
func newSVGParser() *svgParser {
	return new(svgParser)
}

func isCommand(ch rune) bool {
	// Capital letter commands use absolute coordinates
	// Small letter commands use relative coordinates
	switch ch {
	case 'M', 'm': // moveto
		return true
	case 'L', 'l': // lineto
		return true
	case 'H', 'h': // horizontal lineto
		return true
	case 'V', 'v': // vertical lineto
		return true
	case 'Q', 'q': // quadratic curveto
		return true
	case 'T', 't': // smooth quadratic curveto
		return true
	case 'C', 'c': // cubic curveto
		return true
	case 'S', 's': // smooth cubic curveto
		return true
	case 'A', 'a': // elliptical arc
		return true
	case 'Z', 'z': // close path
		return true
	}
	return false
}

// isSVGSpace reports whether the character separates the numbers of path
// data: the white space of SVG 1.1 section 8.3.9, which is the white space of
// XML. Path data is often written over several lines.
func isSVGSpace(ch rune) bool {
	return ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r'
}

// afterExponent reports whether the number so far ends with the e of an
// exponent, so that the sign of the exponent belongs to it.
func afterExponent(number string) bool {
	return strings.HasSuffix(number, "e") || strings.HasSuffix(number, "E")
}

// svgPathArguments returns how many numbers a command of path data takes, once
// or more often.
func svgPathArguments(command byte) int {
	switch command {
	case 'M', 'm', 'L', 'l', 'T', 't':
		return 2
	case 'H', 'h', 'V', 'v':
		return 1
	case 'Q', 'q', 'S', 's':
		return 4
	case 'C', 'c':
		return 6
	case 'A', 'a':
		return 7
	}
	return 0
}

// svgSkipSpaces returns where the text goes on after white space.
func svgSkipSpaces(text string, i int) int {
	for i < len(text) && isSVGSpace(rune(text[i])) {
		i++
	}
	return i
}

// svgNumberEnd returns the end of the number that starts there, as SVG 1.1
// section 8.3.9 writes it: sign, digits, point and exponent, or the start when
// none does. What follows may start another number, as in 10-3 and 1.5.5, or be
// an error, as in 5px.
func svgNumberEnd(text string, start int) int {
	digits := func(i int) int {
		for i < len(text) && text[i] >= '0' && text[i] <= '9' {
			i++
		}
		return i
	}
	first := start
	if first < len(text) && (text[first] == '-' || text[first] == '+') {
		first++
	}
	end := digits(first)
	count := end - first
	if end < len(text) && text[end] == '.' {
		point := end
		end = digits(point + 1)
		count += end - point - 1
	}
	if count == 0 {
		return start
	}
	if end < len(text) && (text[end] == 'e' || text[end] == 'E') {
		first = end + 1
		if first < len(text) && (text[first] == '-' || text[first] == '+') {
			first++
		}
		if last := digits(first); last > first {
			end = last
		}
	}
	return end
}

// GetOperations parses svgParser path data into path operations, one by one,
// each when its arguments are read, so that toPDF converts each before the
// next is read: a list of all, with a string for each number, and the list
// toPDF made were 1 GB for a path of 19 MB (review of 16 November 2026).
// It ends at the first error, after what is before it, as browsers do.
func (svg *svgParser) getOperations(path string) iter.Seq[*svgPathOp] {
	return func(yield func(*svgPathOp) bool) {
		i := svgSkipSpaces(path, 0)
		for i < len(path) && isCommand(rune(path[i])) {
			op := newSVGPathOp(rune(path[i]))
			count := svgPathArguments(path[i])
			i = svgSkipSpaces(path, i+1)
			failed := false
			for count > 0 && !failed {
				whole := len(op.args) > 0 && len(op.args)%count == 0
				if whole && (i == len(path) || isCommand(rune(path[i]))) {
					break
				}
				end := svgNumberEnd(path, i)
				if argument := len(op.args) % count; count == 7 && (argument == 3 || argument == 4) {
					// A flag of an arc is one character, which needs no
					// separator from what follows: 10 10 0 0120 20
					end = i
					if i < len(path) && (path[i] == '0' || path[i] == '1') {
						end++
					}
				}
				if end == i {
					failed = true
					op.args = op.args[:len(op.args)-len(op.args)%count]
					break
				}
				op.args = append(op.args, path[i:end])
				i = svgSkipSpaces(path, end)
				if i < len(path) && path[i] == ',' {
					i = svgSkipSpaces(path, i+1)
				}
			}
			if failed && len(op.args) == 0 || !yield(op) || failed {
				return
			}
		}
	}
}

// svgPoints returns the numbers of a list, up to the first error, and whether
// there is none.
func svgPoints(text string) ([]float64, bool) {
	numbers := make([]float64, 0)
	i := svgSkipSpaces(text, 0)
	comma := false
	for i < len(text) {
		end := svgNumberEnd(text, i)
		if end == i {
			return numbers, false
		}
		number, err := parseSVGFloat(text[i:end], 64)
		if err != nil || math.IsInf(number, 0) || math.IsNaN(number) {
			return numbers, false
		}
		numbers = append(numbers, number)
		i = svgSkipSpaces(text, end)
		if comma = i < len(text) && text[i] == ','; comma {
			i = svgSkipSpaces(text, i+1)
		}
	}
	return numbers, !comma
}

// toPDF converts svgParser path operations to PDF path operations, and returns those
// up to an argument of an operation that is not a number with an error.
func toPDF(list iter.Seq[*svgPathOp]) ([]*svgPathOp, error) {
	operations := make([]*svgPathOp, 0)
	var lastOp = newSVGPathOp(' ')
	var x0 float32 = 0.0 // Start of subpath
	var y0 float32 = 0.0
	for op := range list {
		// A command after Z other than a moveto starts the next subpath at
		// the start of the one it closed, as SVG 1.1 section 8.3.3 says.
		if lastOp.cmd == 'Z' && op.cmd != 'M' && op.cmd != 'm' && op.cmd != 'Z' && op.cmd != 'z' {
			pathOp := newSVGPathOpXY('M', x0, y0)
			pathOp.inner = true
			operations = append(operations, pathOp)
			lastOp = pathOp
		}
		first := len(operations)
		switch op.cmd {
		case 'M', 'm':
			for i := 0; i <= len(op.args)-2; i += 2 {
				var pathOp *svgPathOp
				x, err := svgNumber(op.args[i])
				if err != nil {
					return operations, err
				}
				y, err := svgNumber(op.args[i+1])
				if err != nil {
					return operations, err
				}
				if op.cmd == 'm' && lastOp != nil {
					x += float64(lastOp.x)
					y += float64(lastOp.y)
				}
				if i == 0 {
					x0 = float32(x)
					y0 = float32(y)
					pathOp = newSVGPathOpXY('M', float32(x), float32(y))
				} else {
					pathOp = newSVGPathOpXY('L', float32(x), float32(y))
				}
				operations = append(operations, pathOp)
				lastOp = pathOp
			}
		case 'L', 'l':
			for i := 0; i <= len(op.args)-2; i += 2 {
				var pathOp *svgPathOp
				x, err := svgNumber(op.args[i])
				if err != nil {
					return operations, err
				}
				y, err := svgNumber(op.args[i+1])
				if err != nil {
					return operations, err
				}
				if op.cmd == 'l' && lastOp != nil {
					x += float64(lastOp.x)
					y += float64(lastOp.y)
				}
				pathOp = newSVGPathOpXY('L', float32(x), float32(y))
				operations = append(operations, pathOp)
				lastOp = pathOp
			}
		case 'H', 'h':
			for i := 0; i < len(op.args); i++ {
				var pathOp *svgPathOp
				x, err := svgNumber(op.args[i])
				if err != nil {
					return operations, err
				}
				if op.cmd == 'h' && lastOp != nil {
					x += float64(lastOp.x)
				}
				pathOp = newSVGPathOpXY('L', float32(x), lastOp.y)
				operations = append(operations, pathOp)
				lastOp = pathOp
			}
		case 'V', 'v':
			for i := 0; i < len(op.args); i++ {
				var pathOp *svgPathOp
				y, err := svgNumber(op.args[i])
				if err != nil {
					return operations, err
				}
				if op.cmd == 'v' && lastOp != nil {
					y += float64(lastOp.y)
				}
				pathOp = newSVGPathOpXY('L', lastOp.x, float32(y))
				operations = append(operations, pathOp)
				lastOp = pathOp
			}
		case 'Q', 'q':
			for i := 0; i <= len(op.args)-4; i += 4 {
				pathOp := newSVGPathOp('C')
				x1, err := svgNumber(op.args[i])
				if err != nil {
					return operations, err
				}
				y1, err := svgNumber(op.args[i+1])
				if err != nil {
					return operations, err
				}
				x, err := svgNumber(op.args[i+2])
				if err != nil {
					return operations, err
				}
				y, err := svgNumber(op.args[i+3])
				if err != nil {
					return operations, err
				}
				if op.cmd == 'q' {
					x1 += float64(lastOp.x)
					y1 += float64(lastOp.y)
					x += float64(lastOp.x)
					y += float64(lastOp.y)
				}
				// Save the original control point
				pathOp.x1q = float32(x1)
				pathOp.y1q = float32(y1)
				// Calculate the coordinates of the cubic control points
				x1c := lastOp.x + float32((2.0/3.0)*(float32(x1)-lastOp.x))
				y1c := lastOp.y + float32((2.0/3.0)*(float32(y1)-lastOp.y))
				x2c := float32(x) + float32((2.0/3.0)*(float32(x1)-float32(x)))
				y2c := float32(y) + float32((2.0/3.0)*(float32(y1)-float32(y)))
				pathOp.setCubicPoints(x1c, y1c, x2c, y2c, float32(x), float32(y))
				operations = append(operations, pathOp)
				lastOp = pathOp
			}
		case 'T', 't':
			for i := 0; i <= len(op.args)-2; i += 2 {
				pathOp := newSVGPathOp('C')
				// The control point is the reflection of that of the curve
				// before, if it is a quadratic one, and else the current point.
				x1 := lastOp.x
				y1 := lastOp.y
				if lastOp.from == 'Q' || lastOp.from == 'T' {
					x1 = float32(2*lastOp.x) - lastOp.x1q
					y1 = float32(2*lastOp.y) - lastOp.y1q
				}
				pathOp.x1q = x1
				pathOp.y1q = y1
				x, err := svgNumber(op.args[i])
				if err != nil {
					return operations, err
				}
				y, err := svgNumber(op.args[i+1])
				if err != nil {
					return operations, err
				}
				if op.cmd == 't' {
					x += float64(lastOp.x)
					y += float64(lastOp.y)
				}
				// Calculate the coordinates of the cubic control points
				x1c := lastOp.x + float32((2.0/3.0)*(x1-lastOp.x))
				y1c := lastOp.y + float32((2.0/3.0)*(y1-lastOp.y))
				x2c := float32(x) + float32((2.0/3.0)*(x1-float32(x)))
				y2c := float32(y) + float32((2.0/3.0)*(y1-float32(y)))
				pathOp.setCubicPoints(x1c, y1c, x2c, y2c, float32(x), float32(y))
				// Each pair of numbers is another T, whose next one reflects
				// its control point too, as SVG 1.1 section 8.3.7 says.
				pathOp.from = 'T'
				operations = append(operations, pathOp)
				lastOp = pathOp
			}
		case 'C', 'c':
			for i := 0; i <= len(op.args)-6; i += 6 {
				pathOp := newSVGPathOp('C')
				x1, err := svgNumber(op.args[i])
				if err != nil {
					return operations, err
				}
				y1, err := svgNumber(op.args[i+1])
				if err != nil {
					return operations, err
				}
				x2, err := svgNumber(op.args[i+2])
				if err != nil {
					return operations, err
				}
				y2, err := svgNumber(op.args[i+3])
				if err != nil {
					return operations, err
				}
				x, err := svgNumber(op.args[i+4])
				if err != nil {
					return operations, err
				}
				y, err := svgNumber(op.args[i+5])
				if err != nil {
					return operations, err
				}
				if op.cmd == 'c' {
					x1 += float64(lastOp.x)
					y1 += float64(lastOp.y)
					x2 += float64(lastOp.x)
					y2 += float64(lastOp.y)
					x += float64(lastOp.x)
					y += float64(lastOp.y)
				}
				pathOp.setCubicPoints(
					float32(x1), float32(y1),
					float32(x2), float32(y2),
					float32(x), float32(y))
				operations = append(operations, pathOp)
				lastOp = pathOp
			}
		case 'S', 's':
			for i := 0; i <= len(op.args)-4; i += 4 {
				pathOp := newSVGPathOp('C')
				// The first control point is the reflection of the second of
				// the curve before, if it is a cubic one, and else the
				// current point.
				x1 := lastOp.x
				y1 := lastOp.y
				if lastOp.from == 'C' || lastOp.from == 'S' {
					x1 = float32(2*lastOp.x) - lastOp.x2
					y1 = float32(2*lastOp.y) - lastOp.y2
				}
				x2, err := svgNumber(op.args[i])
				if err != nil {
					return operations, err
				}
				y2, err := svgNumber(op.args[i+1])
				if err != nil {
					return operations, err
				}
				x, err := svgNumber(op.args[i+2])
				if err != nil {
					return operations, err
				}
				y, err := svgNumber(op.args[i+3])
				if err != nil {
					return operations, err
				}
				if op.cmd == 's' {
					x2 += float64(lastOp.x)
					y2 += float64(lastOp.y)
					x += float64(lastOp.x)
					y += float64(lastOp.y)
				}
				pathOp.setCubicPoints(
					x1, y1,
					float32(x2), float32(y2),
					float32(x), float32(y))
				// Each set of four numbers is another S, whose next one
				// reflects its control point too, as SVG 1.1 section 8.3.6 says.
				pathOp.from = 'S'
				operations = append(operations, pathOp)
				lastOp = pathOp
			}
		case 'A', 'a':
			for i := 0; i <= len(op.args)-7; i += 7 {
				rx, err := svgFloat(op.args[i])
				if err != nil {
					return operations, err
				}
				ry, err := svgFloat(op.args[i+1])
				if err != nil {
					return operations, err
				}
				rotation, err := svgFloat(op.args[i+2])
				if err != nil {
					return operations, err
				}
				largeArc := op.args[i+3] == "1"
				sweep := op.args[i+4] == "1"
				if !largeArc && op.args[i+3] != "0" || !sweep && op.args[i+4] != "0" {
					return operations, fmt.Errorf("invalid arc flags %q %q", op.args[i+3], op.args[i+4])
				}
				x, err := svgFloat(op.args[i+5])
				if err != nil {
					return operations, err
				}
				y, err := svgFloat(op.args[i+6])
				if err != nil {
					return operations, err
				}
				if op.cmd == 'a' {
					x += lastOp.x
					y += lastOp.y
				}
				lastOp = addArc(&operations, lastOp, rx, ry, rotation, largeArc, sweep, x, y)
			}
		case 'Z', 'z':
			pathOp := newSVGPathOp('Z')
			pathOp.x = x0
			pathOp.y = y0
			operations = append(operations, pathOp)
			lastOp = pathOp
		}
		for _, pathOp := range operations[first:] {
			pathOp.from = unicode.ToUpper(op.cmd)
		}
	}
	return operations, nil
}

func svgFloat(arg string) (float32, error) {
	value, err := svgNumber(arg)
	return float32(value), err
}

// svgNumber returns the number of path data, which is finite: an infinity
// or NaN, written as such or past the range of a float, is refused, in the
// four ports alike.
func svgNumber(arg string) (float64, error) {
	// A number of SVG's grammar, and no other that the parser of the language
	// reads, as 0x1p3 or 1_0, so that the four ports read the same numbers
	// (the review of 9 October 2026)
	if !isDecimalNumber(arg) {
		return 0, fmt.Errorf("the number %s is not a number of SVG", arg)
	}
	value, err := strconv.ParseFloat(arg, 32)
	if err == nil && (math.IsInf(value, 0) || math.IsNaN(value)) {
		err = fmt.Errorf("the number %s is not finite", arg)
	}
	return value, err
}

// addArc appends the cubic curves that draw the elliptical arc from the
// current point to (x, y), as svgParser 1.1 section F.6.5 describes: the arc is
// split into pieces of at most a quarter turn, each approximated by one curve.
// It returns the last operation appended, or lastOp when the arc is empty.
func addArc(operations *[]*svgPathOp, lastOp *svgPathOp,
	rx, ry, rotation float32, largeArc, sweep bool, x, y float32) *svgPathOp {
	x1 := lastOp.x
	y1 := lastOp.y
	if x1 == x && y1 == y {
		return lastOp
	}
	rx = float32(math.Abs(float64(rx)))
	ry = float32(math.Abs(float64(ry)))
	if rx == 0.0 || ry == 0.0 {
		line := newSVGPathOpXY('L', x, y)
		*operations = append(*operations, line)
		return line
	}
	phi := float64(float64(float64(rotation)*math.Pi) / 180.0)
	cosPhi := math.Cos(phi)
	sinPhi := math.Sin(phi)
	dx := float64(float64(x1-x) / 2.0)
	dy := float64(float64(y1-y) / 2.0)
	x1p := float64(cosPhi*dx) + float64(sinPhi*dy)
	y1p := float64(-sinPhi*dx) + float64(cosPhi*dy)
	lambda := (float64(x1p*x1p))/(float64(float64(rx)*float64(rx))) +
		(float64(y1p*y1p))/(float64(float64(ry)*float64(ry)))
	if lambda > 1.0 {
		rx = float32(rx * (float32(math.Sqrt(lambda))))
		ry = float32(ry * (float32(math.Sqrt(lambda))))
	}
	// The center is on the line through the middle of the chord, this far
	// from it. Radii that were scaled to fit put it on the chord itself: the
	// arc is half the ellipse, and what follows is exact. Computing it there
	// would be the square root of the difference of two nearly equal numbers,
	// which the ports do not round alike.
	coef := 0.0
	if lambda <= 1.0 {
		rx2 := float64(float64(rx) * float64(rx))
		ry2 := float64(float64(ry) * float64(ry))
		num := float64(rx2*ry2) - float64(float64(rx2*y1p)*y1p) - float64(float64(ry2*x1p)*x1p)
		den := float64(float64(rx2*y1p)*y1p) + float64(float64(ry2*x1p)*x1p)
		coef = math.Sqrt(math.Max(0.0, num/den))
		if largeArc == sweep {
			coef = -coef
		}
	}
	cxp := float64(float64(coef*float64(rx))*y1p) / float64(ry)
	cyp := float64(float64(-coef*float64(ry))*x1p) / float64(rx)
	cx := float64(cosPhi*cxp) - float64(sinPhi*cyp) + float64(float64(x1+x)/2.0)
	cy := float64(sinPhi*cxp) + float64(cosPhi*cyp) + float64(float64(y1+y)/2.0)
	ux := (x1p - cxp) / float64(rx)
	uy := (y1p - cyp) / float64(ry)
	vx := (-x1p - cxp) / float64(rx)
	vy := (-y1p - cyp) / float64(ry)
	theta := math.Atan2(uy, ux)
	delta := math.Atan2(float64(ux*vy)-float64(uy*vx), float64(ux*vx)+float64(uy*vy))
	if !sweep && delta > 0.0 {
		delta -= 2.0 * math.Pi
	} else if sweep && delta < 0.0 {
		delta += 2.0 * math.Pi
	}
	// The arc is drawn in pieces of at most a quarter turn. A sweep that is a
	// whole number of quarter turns is not split once more for a rounding
	// error: it is computed with atan2, whose last bit differs between the
	// ports, so that the same arc would be drawn with another number of
	// curves in each.
	quarters := float64(math.Abs(delta) / (math.Pi / 2.0))
	segments := int(math.Ceil(quarters - 1e-9))
	if segments < 1 && quarters > 0.0 {
		segments = 1 // A sweep smaller than the tolerance is still one piece.
	}
	if segments == 0 {
		return lastOp
	}
	step := delta / float64(segments)
	t := float64(4.0 / 3.0 * math.Tan(float64(step/4.0)))
	pathOp := lastOp
	for i := 0; i < segments; i++ {
		a1 := theta + float64(float64(i)*step)
		a2 := a1 + step
		p1x := math.Cos(a1)
		p1y := math.Sin(a1)
		p2x := math.Cos(a2)
		p2y := math.Sin(a2)
		c1 := onEllipse(cx, cy, float64(rx), float64(ry), cosPhi, sinPhi, p1x-float64(t*p1y), p1y+float64(t*p1x))
		c2 := onEllipse(cx, cy, float64(rx), float64(ry), cosPhi, sinPhi, p2x+float64(t*p2y), p2y-float64(t*p2x))
		p2 := [2]float32{x, y}
		if i < segments-1 {
			p2 = onEllipse(cx, cy, float64(rx), float64(ry), cosPhi, sinPhi, p2x, p2y)
		}
		pathOp = newSVGPathOp('C')
		pathOp.setCubicPoints(c1[0], c1[1], c2[0], c2[1], p2[0], p2[1])
		pathOp.inner = i < segments-1
		*operations = append(*operations, pathOp)
	}
	return pathOp
}

// onEllipse maps a point of the unit circle to the ellipse with the center
// (cx, cy), the radii rx and ry and the rotation with the given cosine and sine.
func onEllipse(cx, cy, rx, ry, cosPhi, sinPhi, u, v float64) [2]float32 {
	return [2]float32{
		float32(cx + float64(float64(rx*u)*cosPhi) - float64(float64(ry*v)*sinPhi)),
		float32(cy + float64(float64(rx*u)*sinPhi) + float64(float64(ry*v)*cosPhi))}
}
