// ligature_fuzz_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"fmt"
	"os"
	"path/filepath"
	"testing"
	"unicode/utf8"
)

// The fonts of FuzzLigaturesMeasuredByRunsAsWhole, read once for each worker:
// Source Serif 4 with its ligatures on, measured by runs, and the same font
// whose space a ligature takes in, which makes TextBlock and BigTable measure
// each line whole.
var fuzzLigatureFonts [2][2]*Font

func fuzzLigatureFont(t *testing.T, kern, whole bool) *Font {
	k, w := 0, 0
	if kern {
		k = 1
	}
	if whole {
		w = 1
	}
	if fuzzLigatureFonts[k][w] == nil {
		data, err := os.ReadFile(filepath.Join("..", testSerifFont))
		if err != nil {
			t.Fatal(err)
		}
		font := NewFontFromBytes(testNewPDF(), data).SetKernPairs(kern).SetLigatures(true)
		font.SetSize(9.5)
		if whole {
			space, _ := font.drawnGlyph(' ')
			l := font.ligatureTables.read()
			l.mark(&l.parts, space)
		}
		fuzzLigatureFonts[k][w] = font
	}
	return fuzzLigatureFonts[k][w]
}

// With ligatures on, the lines of a TextBlock and of a BigTable field are
// the same measured by runs, a word at a time, as measured whole, for any
// text and width; and nothing panics.
func FuzzLigaturesMeasuredByRunsAsWhole(f *testing.F) {
	for _, s := range []string{"office affluent fjord ffi ffl ft \uFB01 fifty", "of\u00ADfice f\u200Ci e\u0301 f\u200Bi",
		"The official baffled by the ruffled waffles filed a final shuffle", "ﬁ fi ﬂ fl AV To", ""} {
		f.Add(s, float32(120), true)
		f.Add(s, float32(37.5), false)
	}
	f.Fuzz(func(t *testing.T, text string, width float32, kern bool) {
		if !utf8.ValidString(text) || utf8.RuneCountInString(text) > 2000 || width != width || width < 1 || width > 2000 {
			return
		}
		lines := func(font *Font) string {
			var all []string
			for _, line := range NewTextBlock(font, text).SetFontSize(9.5).SetWidth(width).getTextLines() {
				all = append(all, line.text)
			}
			return fmt.Sprint(all, bigTableWrap(text, bigTableMeasure{font: font}, width))
		}
		byRuns := lines(fuzzLigatureFont(t, kern, false))
		whole := lines(fuzzLigatureFont(t, kern, true))
		if byRuns != whole {
			t.Fatalf("%q at %v, kern %v:\n by runs %s\n whole   %s", text, width, kern, byRuns, whole)
		}
	})
}
