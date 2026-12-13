package pdfjet

import (
	"strings"
	"testing"

	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// The fuzzing of 9.2.7's paragraph gap: a frame of paragraphs in three fonts
// of different heights, IBM Plex Sans, Cascadia Mono and Noto Sans Devanagari,
// at sizes of 4 to 35 points, with SetParagraphGap or on the grid, at any line
// spacing. The frame ends, and with the gap set, two paragraphs drawn whole on
// one page are the gap apart, the bottom of the text of one to the top of the
// text of the next, in any font and size: they were measured from the main
// text's ascent and descent, so a deeper font overlapped (the review of 12
// December 2026).
func FuzzTextFrameParagraphGap(f *testing.F) {
	f.Add([]byte{0, 1, 2, 9, 3, 4, 9, 5}, []byte{10, 7, 22, 3}, uint16(300), uint8(6), uint8(0), true)
	f.Add([]byte{6, 6, 6, 9, 0, 9, 1, 9, 2}, []byte{4, 35, 12}, uint16(80), uint8(0), uint8(5), true)
	f.Add([]byte{3, 9, 7, 9, 8}, []byte{30, 10, 10}, uint16(400), uint8(0), uint8(0), false)
	f.Fuzz(func(t *testing.T, data, sizes []byte, width uint16, gap, spacing uint8, gapMode bool) {
		if len(data) > 200 || len(sizes) > 50 {
			return
		}
		pieces := []string{"Hello", "PDFjet", "2026", "WhatsApp", " ", "gjpqy", "ÁÉÍ", "Wq", "a"}
		var b strings.Builder
		for _, c := range data {
			if c%10 == 9 {
				b.WriteString("\n")
			} else {
				b.WriteString(pieces[int(c%10)])
			}
		}
		doc := testNewDoc()
		fonts := []*Font{fuzzFont(t, doc.pdf, testComplexLatin),
			fuzzFont(t, doc.pdf, "resources/fonts/CascadiaMono/CascadiaMono-Regular.otf"),
			fuzzFont(t, doc.pdf, testComplexDevanagari)}
		var paragraphs []*Paragraph
		which := map[*TextLine]int{} // The paragraph of each text line
		for i, part := range strings.Split(b.String(), "\n") {
			k := 0
			if len(sizes) > 0 {
				k = int(sizes[i%len(sizes)])
			}
			line := NewTextLine(fonts[k%3], part).SetFontSize(float32(k%32) + 4)
			which[line] = len(paragraphs)
			paragraphs = append(paragraphs, NewParagraph().Add(line))
		}
		w := float32(width%500) + 1
		frame := NewTextFrameFromParagraphs(paragraphs).SetWidth(w).SetHeight(500)
		frame.SetLineSpacing(1 + float32(spacing%10)/10)
		g := float32(gap % 30)
		if gapMode {
			frame.SetParagraphGap(g)
		}
		// The pages each paragraph has rows on
		pages := make([]map[int]bool, len(paragraphs))
		page := 0
		frame.SetListener(func(line *TextLine, x, y float32, source *TextLine) {
			if i, ok := which[source]; ok {
				if pages[i] == nil {
					pages[i] = map[int]bool{}
				}
				pages[i][page] = true
			}
		})
		limit := 2 + len(data) + len(b.String())
		for ; ; page++ {
			if page > limit {
				t.Fatalf("%d pages and more text: the frame does not end", page)
			}
			frame.SetLocation(20, 20)
			frame.DrawOn(NewPage(doc.pdf, letter.Portrait()))
			if doc.pdf.err != nil {
				t.Fatalf("the document failed: %v", doc.pdf.err)
			}
			if !frame.HasMoreText() {
				break
			}
		}
		if gapMode {
			for i := 1; i < len(paragraphs); i++ {
				a, b := pages[i-1], pages[i]
				if len(a) != 1 || len(b) != 1 {
					continue // Not drawn, or on more than one page
				}
				var pa, pb int
				for p := range a {
					pa = p
				}
				for p := range b {
					pb = p
				}
				if pa != pb {
					continue
				}
				space := paragraphs[i].GetY1() - paragraphs[i-1].GetY2()
				if d := space - g; d > 0.01 || d < -0.01 {
					t.Fatalf("paragraph %d is %g below paragraph %d, not the gap %g", i, space, i-1, g)
				}
			}
		}
		doc.complete()
	})
}
