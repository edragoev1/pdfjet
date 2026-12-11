// variablefont.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"math"
	"strings"
	"sync"
)

// variableFontCacheBytes is how many bytes of instances a VariableFont
// keeps unless SetCacheSize sets another size: 4 MB, a dozen instances of
// IBM Plex Sans, of about 320 KB each. The one used least recently goes
// first.
const variableFontCacheBytes = 4 << 20

// VariableFont is a variable font, a .ttf or a .otf, read once, whose
// instances are made for the axis values asked and kept, up to 4 MB of them,
// so that a program that makes many documents makes each weight once:
//
//	file, _ := os.ReadFile("IBMPlexSans[wdth,wght].ttf")
//	plex, err := pdfjet.NewVariableFont(file)
//	...
//	font, err := plex.NewFont(pdf, map[string]float32{"wght": 350})
//
// An instance is the same as InstanceFont makes: see it for the axis values
// and for what an instance is. The instance used least recently is let go
// when keeping a new one would pass 4 MB, and one larger than 4 MB alone is
// made and not kept; SetCacheSize sets another size. A VariableFont can be
// used by many goroutines at once.
type VariableFont struct {
	font *fontInstancer // The tables and the glyphs, read once

	mu     sync.Mutex
	cache  []variableFontEntry // The one used most recently last
	cached int                 // Their bytes
	limit  int                 // The most bytes kept
}

// variableFontEntry is an instance kept, by the values of the font's axes,
// in the order of its fvar table, each in its range.
type variableFontEntry struct {
	key      string
	instance []byte
}

// FontAxis is an axis of a variable font: its tag, such as wght, and the
// smallest, the default and the largest of its values.
type FontAxis struct {
	Tag               string
	Min, Default, Max float32
}

// NewVariableFont reads a variable font, a .ttf with an fvar and a gvar
// table or a .otf with an fvar and a CFF2 table, from the bytes of its file,
// which it copies. It returns an
// error for a font that is not one, or not valid, as InstanceFont does.
func NewVariableFont(fontFile []byte) (vf *VariableFont, err error) {
	defer func() {
		if r := recover(); r != nil {
			vf, err = nil, panicError(r)
		}
	}()
	font := parseVariableFont(append([]byte(nil), fontFile...))
	return &VariableFont{font: font, limit: variableFontCacheBytes}, nil
}

// SetCacheSize sets how many bytes of instances the font keeps, 4 MB unless
// set: more for a font whose instances are large, such as Noto Sans CJK, of
// 18 MB each, or 0 to keep none. The instances used least recently are let
// go until those kept fit; a negative size is 0.
func (vf *VariableFont) SetCacheSize(bytes int) *VariableFont {
	vf.mu.Lock()
	defer vf.mu.Unlock()
	vf.limit = max(bytes, 0)
	vf.trim(0)
	return vf
}

// trim lets go of the instances used least recently until those kept and
// the bytes more fit in the size; the lock is held.
func (vf *VariableFont) trim(more int) {
	for len(vf.cache) > 0 && vf.cached+more > vf.limit {
		vf.cached -= len(vf.cache[0].instance)
		// Moved down, not resliced, so that the array does not keep it
		copy(vf.cache, vf.cache[1:])
		vf.cache[len(vf.cache)-1] = variableFontEntry{}
		vf.cache = vf.cache[:len(vf.cache)-1]
	}
}

// Axes returns the axes of the font, in the order of its fvar table.
func (vf *VariableFont) Axes() []FontAxis {
	in := vf.font.at(nil)
	axes := make([]FontAxis, len(in.axes))
	for i, axis := range in.axes {
		axes[i] = FontAxis{strings.TrimRight(axis.tag, " "), float32(axis.min), float32(axis.defValue),
			float32(axis.max)}
	}
	return axes
}

// Instance returns the static TrueType font of the instance at the axis
// values, as InstanceFont makes it: a copy of the one kept, for the caller
// to change if it wants, or one made and kept.
func (vf *VariableFont) Instance(axes map[string]float32) ([]byte, error) {
	instance, err := vf.instance(axes)
	if err != nil {
		return nil, err
	}
	return append([]byte(nil), instance...), nil
}

// NewFont returns a font of the instance at the axis values, added to the
// PDF, as NewFontFromBytes(pdf, instance) would; the instance is made the
// first time and kept.
func (vf *VariableFont) NewFont(pdf *PDF, axes map[string]float32) (font *Font, err error) {
	instance, err := vf.instance(axes)
	if err != nil {
		return nil, err
	}
	defer func() {
		if r := recover(); r != nil {
			font, err = nil, panicError(r)
		}
	}()
	return NewFontFromBytes(pdf, instance), nil
}

// instance returns the instance at the axis values, the one kept or one made
// and kept; it is shared, and must not be changed.
func (vf *VariableFont) instance(axes map[string]float32) (instance []byte, err error) {
	defer func() {
		if r := recover(); r != nil {
			instance, err = nil, panicError(r)
		}
	}()
	in := vf.font.at(axes) // Refuses an axis the font has not
	key := variableFontKey(in.axes)
	if instance := vf.lookup(key); instance != nil {
		return instance, nil
	}
	// Made outside the lock: two goroutines asking for one new instance at
	// once both make it, and the second keeps its own
	in.copyGlyphs(vf.font)
	instance = in.instance()
	vf.keep(key, instance)
	return instance, nil
}

// variableFontKey returns the key of the instance at the axes' values.
func variableFontKey(axes []varAxis) string {
	var key strings.Builder
	for _, axis := range axes {
		bits := math.Float64bits(axis.value)
		for i := 0; i < 8; i++ {
			key.WriteByte(byte(bits >> (8 * i)))
		}
	}
	return key.String()
}

// lookup returns the instance kept for the key, now the one used most
// recently, or nil.
func (vf *VariableFont) lookup(key string) []byte {
	vf.mu.Lock()
	defer vf.mu.Unlock()
	for i, entry := range vf.cache {
		if entry.key == key {
			copy(vf.cache[i:], vf.cache[i+1:])
			vf.cache[len(vf.cache)-1] = entry
			return entry.instance
		}
	}
	return nil
}

// keep keeps the instance, letting go of those used least recently until
// it fits in the size of the cache; one larger alone is not kept.
func (vf *VariableFont) keep(key string, instance []byte) {
	vf.mu.Lock()
	defer vf.mu.Unlock()
	if len(instance) > vf.limit {
		return
	}
	for _, entry := range vf.cache {
		if entry.key == key {
			return // Made by another goroutine meanwhile
		}
	}
	vf.trim(len(instance))
	vf.cache = append(vf.cache, variableFontEntry{key, instance})
	vf.cached += len(instance)
}
