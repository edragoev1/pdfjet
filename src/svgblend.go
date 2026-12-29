// svgblend.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"slices"

	"github.com/edragoev1/pdfjet/v9/src/blendmode"
	"github.com/edragoev1/pdfjet/v9/src/color"
)

// svgBlendModes are the blend modes of the PDF by their names in SVG, "" for
// the normal one, which needs none.
var svgBlendModes = map[string]blendmode.BlendMode{
	"normal":      "",
	"initial":     "",
	"unset":       "",
	"multiply":    blendmode.Multiply,
	"screen":      blendmode.Screen,
	"overlay":     blendmode.Overlay,
	"darken":      blendmode.Darken,
	"lighten":     blendmode.Lighten,
	"color-dodge": blendmode.ColorDodge,
	"color-burn":  blendmode.ColorBurn,
	"hard-light":  blendmode.HardLight,
	"soft-light":  blendmode.SoftLight,
	"difference":  blendmode.Difference,
	"exclusion":   blendmode.Exclusion,
	"hue":         blendmode.Hue,
	"saturation":  blendmode.Saturation,
	"color":       blendmode.Color,
	"luminosity":  blendmode.Luminosity,
}

// svgCompositing is how what an element draws is put on what is under it.
type svgCompositing struct {
	opacity  float32
	blend    blendmode.BlendMode
	isolates bool // What is blended in it is mixed with what is in it alone
	clips    bool // Its clip path waits until it is drawn, and is that of a mask or nil
	clip     *svgClip
}

// svgGroupSpace returns the color space of a transparency group, and whether
// what is in it is blended with what is in it alone.
func svgGroupSpace(isolated bool) string {
	if isolated {
		return "/DeviceRGB /I true"
	}
	return "/DeviceRGB"
}

// paintedSince returns how many of the paths since before paint something, and
// the last one that does.
func (image *SVGImage) paintedSince(before int) (int, *svgPath) {
	painted := 0
	var last *svgPath
	for _, path := range image.paths[before:] {
		if path.group != nil || path.text != nil || path.picture != nil ||
			path.fill != color.Transparent || path.stroke != color.Transparent {
			painted++
			last = path
		}
	}
	return painted, last
}

// groupSince makes the paths since before one group, and returns it.
func (image *SVGImage) groupSince(before int) *svgPath {
	group := slices.Clone(image.paths[before:])
	image.clipShapes = append(image.clipShapes, group...)
	path := newSVGGroup(group)
	image.paths = append(image.paths[:before], path)
	return path
}

// isolate makes the paths since before, some of which are blended, a group in
// which they are blended with one another alone, unless they are one already:
// that of a filter or a mask.
func (image *SVGImage) isolate(before int) {
	if len(image.paths) == before {
		return
	}
	if len(image.paths) == before+1 && image.paths[before].isolated && image.paths[before].blend == "" {
		return
	}
	image.groupSince(before).isolated = true
}

// blend blends what an element drew, the paths since before, as one: a shape of
// only a fill or only a stroke by itself, and anything else as a group. It
// returns false when nothing was drawn.
func (image *SVGImage) blend(mode blendmode.BlendMode, before int) bool {
	painted, path := image.paintedSince(before)
	if painted == 0 {
		return false
	}
	one := painted == 1 && path.blend == "" && path.text == nil
	if one && path.group == nil && path.picture == nil {
		one = (path.fill == color.Transparent || path.stroke == color.Transparent) &&
			path.pattern == nil && path.strokePattern == nil
	}
	if !one {
		path = image.groupSince(before)
		path.isolated = true
	}
	path.blend = mode
	return true
}
