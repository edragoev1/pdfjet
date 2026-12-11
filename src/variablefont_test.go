// variablefont_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bytes"
	"strings"
	"sync"
	"testing"
)

func testNewVariableFont(t testing.TB) *VariableFont {
	vf, err := NewVariableFont(testReadVariableFont(t))
	if err != nil {
		t.Fatal(err)
	}
	return vf
}

func TestVariableFontInstancesAreThoseOfInstanceFont(t *testing.T) {
	vf := testNewVariableFont(t)
	for _, axes := range []map[string]float32{
		{"wght": 350}, {"wght": 550, "wdth": 87.5}, {"wght": 100}, nil, {"wght": 350},
	} {
		got, err := vf.Instance(axes)
		if err != nil {
			t.Fatal(err)
		}
		if !bytes.Equal(got, testInstance(t, axes)) {
			t.Errorf("%v: not the bytes of InstanceFont", axes)
		}
	}
}

func TestVariableFontKeepsEachInstanceOnce(t *testing.T) {
	vf := testNewVariableFont(t)
	for range 3 {
		if _, err := vf.NewFont(testNewPDF(), map[string]float32{"wght": 350}); err != nil {
			t.Fatal(err)
		}
	}
	if len(vf.cache) != 1 {
		t.Errorf("%d instances kept for one", len(vf.cache))
	}
	first, _ := vf.instance(map[string]float32{"wght": 350})
	again, _ := vf.instance(map[string]float32{"wght": 350})
	if &first[0] != &again[0] {
		t.Error("the instance was made again")
	}
	// The value out of range is the end of the axis, but its own key
	if _, err := vf.Instance(map[string]float32{"wght": 50}); err != nil {
		t.Fatal(err)
	}
	if _, err := vf.Instance(map[string]float32{"wght": 100}); err != nil {
		t.Fatal(err)
	}
	if len(vf.cache) != 2 {
		t.Errorf("%d instances kept for wght 350 and 100", len(vf.cache))
	}
}

func TestVariableFontKeepsAtMost4MBTheOnesUsedLast(t *testing.T) {
	vf := testNewVariableFont(t)
	// 20 weights of about 320 KB each: a dozen fit in 4 MB
	for i := range 20 {
		if _, err := vf.Instance(map[string]float32{"wght": float32(100 + 30*i)}); err != nil {
			t.Fatal(err)
		}
		// wght 100 used again after each: it stays
		if _, err := vf.Instance(map[string]float32{"wght": 100}); err != nil {
			t.Fatal(err)
		}
	}
	if vf.cached > variableFontCacheBytes {
		t.Errorf("%d bytes kept", vf.cached)
	}
	total := 0
	for _, entry := range vf.cache {
		total += len(entry.instance)
	}
	if total != vf.cached || len(vf.cache) < 10 {
		t.Errorf("%d instances of %d bytes kept, counted %d", len(vf.cache), total, vf.cached)
	}
	keys := map[string]bool{}
	for _, entry := range vf.cache {
		keys[entry.key] = true
	}
	key := func(w float32) string { return variableFontKey(vf.font.at(map[string]float32{"wght": w}).axes) }
	if !keys[key(100)] || !keys[key(100+30*19)] {
		t.Error("the instances used last were let go")
	}
	if keys[key(130)] {
		t.Error("an instance used first is still kept")
	}
}

// SetCacheSize: 0 keeps none, a smaller size lets go of the ones used least
// recently, and a size larger than 4 MB keeps more than 4 MB.
func TestVariableFontSetCacheSize(t *testing.T) {
	vf := testNewVariableFont(t)
	for _, w := range []float32{120, 140, 160} {
		if _, err := vf.Instance(map[string]float32{"wght": w}); err != nil {
			t.Fatal(err)
		}
	}
	last := vf.cache[len(vf.cache)-1].key
	one := len(vf.cache[len(vf.cache)-1].instance)
	if vf.SetCacheSize(one) != vf || len(vf.cache) != 1 || vf.cache[0].key != last || vf.cached != one {
		t.Errorf("a size of one instance: %d kept, %d bytes", len(vf.cache), vf.cached)
	}
	vf.SetCacheSize(0)
	if _, err := vf.Instance(map[string]float32{"wght": 200}); err != nil {
		t.Fatal(err)
	}
	if len(vf.cache) != 0 || vf.cached != 0 {
		t.Errorf("a size of 0: %d kept, %d bytes", len(vf.cache), vf.cached)
	}
	vf.SetCacheSize(-5)
	if vf.limit != 0 {
		t.Errorf("a negative size is %d", vf.limit)
	}
	vf.SetCacheSize(64 << 20)
	for w := float32(100); w <= 700; w += 25 {
		if _, err := vf.Instance(map[string]float32{"wght": w}); err != nil {
			t.Fatal(err)
		}
	}
	if len(vf.cache) != 25 || vf.cached <= variableFontCacheBytes {
		t.Errorf("a size of 64 MB: %d kept, %d bytes", len(vf.cache), vf.cached)
	}
}

func TestVariableFontInstanceIsACopy(t *testing.T) {
	vf := testNewVariableFont(t)
	got, _ := vf.Instance(map[string]float32{"wght": 350})
	clear(got)
	again, _ := vf.Instance(map[string]float32{"wght": 350})
	if !bytes.Equal(again, testInstance(t, map[string]float32{"wght": 350})) {
		t.Error("changing an instance returned changed the one kept")
	}
}

func TestVariableFontFileIsCopied(t *testing.T) {
	file := testReadVariableFont(t)
	vf, err := NewVariableFont(file)
	if err != nil {
		t.Fatal(err)
	}
	clear(file)
	got, err := vf.Instance(map[string]float32{"wght": 350})
	if err != nil || testOutlineHash(t, got) != 0xe75fcc1d7d611363 {
		t.Errorf("an instance after the file was changed: %v", err)
	}
}

func TestVariableFontManyGoroutines(t *testing.T) {
	vf := testNewVariableFont(t)
	weights := []float32{100, 350, 400, 550, 700}
	want := map[float32][]byte{}
	for _, w := range weights {
		want[w] = testInstance(t, map[string]float32{"wght": w})
	}
	var wg sync.WaitGroup
	for g := range 8 {
		wg.Go(func() {
			for i := range 10 {
				w := weights[(g+i)%len(weights)]
				got, err := vf.Instance(map[string]float32{"wght": w})
				if err != nil || !bytes.Equal(got, want[w]) {
					t.Errorf("goroutine %d, wght %v: %v", g, w, err)
				}
			}
		})
	}
	wg.Wait()
	if len(vf.cache) != len(weights) {
		t.Errorf("%d instances kept for %d weights", len(vf.cache), len(weights))
	}
}

func TestVariableFontAxesAndRefusals(t *testing.T) {
	vf := testNewVariableFont(t)
	axes := vf.Axes()
	if len(axes) != 2 || axes[0] != (FontAxis{"wght", 100, 400, 700}) || axes[1] != (FontAxis{"wdth", 75, 100, 100}) {
		t.Errorf("axes %v", axes)
	}
	if _, err := vf.NewFont(testNewPDF(), map[string]float32{"wdht": 90}); err == nil ||
		!strings.Contains(err.Error(), "no axis wdht") {
		t.Errorf("an unknown axis: %v", err)
	}
	if len(vf.cache) != 0 {
		t.Error("a refused instance was kept")
	}
	if _, err := NewVariableFont([]byte("not a font")); err == nil {
		t.Error("no error for bytes that are not a font")
	}
}

func BenchmarkVariableFontNewInstance(b *testing.B) {
	vf := testNewVariableFont(b)
	for b.Loop() {
		vf.mu.Lock()
		vf.cache, vf.cached = nil, 0 // Each made anew
		vf.mu.Unlock()
		if _, err := vf.instance(map[string]float32{"wght": 350}); err != nil {
			b.Fatal(err)
		}
	}
}

func BenchmarkVariableFontKeptInstance(b *testing.B) {
	vf := testNewVariableFont(b)
	for b.Loop() {
		if _, err := vf.instance(map[string]float32{"wght": 350}); err != nil {
			b.Fatal(err)
		}
	}
}
