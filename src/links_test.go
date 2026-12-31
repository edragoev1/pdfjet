// links_test.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bufio"
	"strings"
	"testing"
	"time"

	"github.com/edragoev1/pdfjet/v9/src/color"
	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

// The parts of the text: each address in brackets, with its URI.
func markedAddresses(text string) string {
	var buf strings.Builder
	runes := []rune(text)
	from := 0
	for _, address := range addressesIn(text) {
		buf.WriteString(string(runes[from:address.start]))
		buf.WriteString("[" + string(runes[address.start:address.end]) + " " + address.uri + "]")
		from = address.end
	}
	buf.WriteString(string(runes[from:]))
	return buf.String()
}

func TestAddressesAreFound(t *testing.T) {
	for _, c := range [][2]string{
		{"See https://pdfjet.com/a.", "See [https://pdfjet.com/a https://pdfjet.com/a]."},
		{"(www.example.org)", "([www.example.org https://www.example.org])"},
		{"HTTP://Example.COM:8080?a=b#c", "[HTTP://Example.COM:8080?a=b#c HTTP://Example.COM:8080?a=b#c]"},
		{"Write to ana.k@example.co.uk, or call", "Write to [ana.k@example.co.uk mailto:ana.k@example.co.uk], or call"},
		{"https://a.org/wiki/B_(c)) x", "[https://a.org/wiki/B_(c) https://a.org/wiki/B_(c)]) x"},
		{"„http://bg.example/път“", "„[http://bg.example/път http://bg.example/%D0%BF%D1%8A%D1%82]“"},
		{"请看 https://a.com。", "请看 [https://a.com https://a.com]。"},
		{"😀 www.a.com/😀!", "😀 [www.a.com/😀 https://www.a.com/%F0%9F%98%80]!"},
		{"a@b.com c@d.com", "[a@b.com mailto:a@b.com] [c@d.com mailto:c@d.com]"},
	} {
		if got := markedAddresses(c[0]); got != c[1] {
			t.Errorf("%q: %q, not %q", c[0], got, c[1])
		}
	}
	for _, text := range []string{
		"", "www.", "http://", "https://x", "a@b", "@home", "me@host.c0m", "2 @ 3.50", "www..com", "e-mail@",
		"Ж@пример.бг", "https://bank.com@evil.com/", "javascript:alert(1)", "a.b", "x@y@z.com", "ftp://a.com",
		"https://.a.com", "https://a.com./x", "pdfjet.com",
	} {
		if got := addressesIn(text); len(got) != 0 {
			t.Errorf("%q has the address %v", text, got)
		}
	}
}

func TestAddressesAreFoundInLinearTime(t *testing.T) {
	start := time.Now()
	for _, part := range []string{")", "(", "www.a.", "a@", ".", "a@b.com "} {
		addressesIn("https://a.com/" + strings.Repeat(part, 200000))
	}
	if elapsed := time.Since(start); elapsed > 5*time.Second {
		t.Errorf("took %v", elapsed)
	}
}

func TestLinkAddressesOfAParagraph(t *testing.T) {
	pdf := NewPDF(bufio.NewWriter(new(strings.Builder)))
	font := testPlexSans(pdf)
	paragraph := NewParagraph()
	paragraph.Add(NewTextLine(font, "Before").SetTextColor(color.Red))
	text := NewTextLine(font, "See www.a.com, or b@c.com").SetDestination("here")
	text.lineBreaks = 1
	paragraph.AddJoined(text)
	paragraph.Add(NewTextLine(font, "www.own.com").SetURIAction("https://other.com"))
	paragraph.Add(NewTextLine(font, "www.alt.com").SetAltDescription("Our site"))
	paragraph.LinkAddresses()
	paragraph.LinkAddresses() // Again: the links are links already
	var parts []string
	for i, line := range paragraph.GetTextLines() {
		mark := "+"
		if paragraph.joined[i] {
			mark = "&"
		}
		parts = append(parts, mark+line.text+"|"+line.uri+"|"+line.destination)
		linked := line.uri != "" && line.uri != "https://other.com"
		if line.underline != linked || (line.textColor == [3]float32{0, 0, 1}) != linked {
			t.Errorf("%q: underline %t, color %v", line.text, line.underline, line.textColor)
		}
	}
	want := "+Before|| &See ||here &www.a.com|https://www.a.com| &, or || &b@c.com|mailto:b@c.com| " +
		"+www.own.com|https://other.com| +www.alt.com||"
	if got := strings.Join(parts, " "); got != want {
		t.Errorf("%s\nnot\n%s", got, want)
	}
	if lines := paragraph.GetTextLines(); lines[4].lineBreaks != 1 || lines[1].lineBreaks != 0 {
		t.Error("the line break is not after the last part")
	}
}

// The words of a paragraph stay where they are when its addresses are links,
// and in PDF/UA each link is a Link with its annotation.
func TestLinkedAddressesAreDrawnWhereTheTextWas(t *testing.T) {
	const text = "Our site is https://pdfjet.com/a, and (support@pdfjet.com) answers. Then the text goes on in rows."
	ends := [2][2]float32{}
	var raw string
	for i := range ends {
		var buf strings.Builder
		writer := bufio.NewWriter(&buf)
		pdf := NewPDF(writer)
		pdf.SetCompliance(compliance.PDF_A_3A_UA_1)
		pdf.SetTitle("Test")
		pdf.objectStreamsOff = true
		paragraph := NewParagraph().Add(NewTextLine(testPlexSans(pdf), text))
		if i == 1 {
			paragraph.LinkAddresses()
		}
		page := NewPage(pdf, letter.Portrait())
		frame := NewTextFrameFromParagraphs([]*Paragraph{paragraph})
		frame.SetLocation(50, 50)
		ends[i] = frame.SetWidth(180).SetHeight(400).DrawOn(page)
		if err := pdf.Complete(); err != nil {
			t.Fatal(err)
		}
		writer.Flush()
		raw = buf.String()
	}
	if ends[0] != ends[1] {
		t.Errorf("the text ends at %v, and with links at %v", ends[0], ends[1])
	}
	if links := strings.Count(raw, "/S /URI\n"); links != 2 {
		t.Errorf("%d addresses are opened, not 2", links)
	}
	if !strings.Contains(raw, "/Subtype /Link") || !strings.Contains(raw, "/S /Link") {
		t.Error("the links are not tagged")
	}
}
