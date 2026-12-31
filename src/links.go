// links.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"strings"

	"github.com/edragoev1/pdfjet/v9/src/color"
)

// The marks an address in a text can stand between, which are not part of it.
const (
	marksBeforeAddress = "([{<\"'«„“‘‚（「『【《"
	marksAfterAddress  = ".,;:!?)]}>\"'»”’“…。，、；：！？）」』】》"
)

// addressInText is a web or email address in a text: where it starts and ends
// among the characters, and the URI that it opens.
type addressInText struct {
	start, end int
	uri        string
}

// LinkAddresses makes a link of each web and email address in the text of
// this paragraph, blue and underlined: https://pdfjet.com, www.pdfjet.com,
// which opens as https, and support@pdfjet.com, which opens as an email to it.
// An address is a word of its own, without the punctuation around it, as the
// period of a sentence. In a PDF/UA document each is tagged as a link.
//
// Call it after the text is added and its fonts and colors are set. A text line
// with an address is replaced with text lines for the address and the text
// around it. One that is a link already, that has an alternate description of
// its own, or that is `code` of Markup, is left as it is.
func (paragraph *Paragraph) LinkAddresses() *Paragraph {
	lines := paragraph.lines
	joined := paragraph.joined
	paragraph.lines = make([]*TextLine, 0, len(lines))
	paragraph.joined = nil
	for i, line := range lines {
		wasJoined := i < len(joined) && joined[i]
		var addresses []addressInText
		if line.uri == "" && line.key == "" && !line.keepSpaces && line.altDescription == line.text {
			addresses = addressesIn(line.text)
		}
		if len(addresses) == 0 {
			paragraph.lines = append(paragraph.lines, line)
			paragraph.setJoined(len(paragraph.lines)-1, wasJoined)
			continue
		}
		text := []rune(line.text)
		first := len(paragraph.lines)
		from := 0
		for _, address := range addresses {
			paragraph.addPart(line, string(text[from:address.start]), wasJoined, first)
			link := paragraph.addPart(line, string(text[address.start:address.end]), wasJoined, first)
			link.SetURIAction(address.uri)
			link.SetTextColor(color.Blue)
			link.SetDecorationColor(color.Blue)
			link.SetUnderline(true)
			from = address.end
		}
		paragraph.addPart(line, string(text[from:]), wasJoined, first)
		paragraph.lines[len(paragraph.lines)-1].lineBreaks = line.lineBreaks
	}
	return paragraph
}

// addPart adds a part of the text of the line, joined to the part before it.
// The first part, at the index first, is joined to the text before the line as
// the line was, and has its destination.
func (paragraph *Paragraph) addPart(line *TextLine, text string, joined bool, first int) *TextLine {
	if text == "" {
		return nil
	}
	part := line.copyWithText(text)
	part.pieceOf = nil // A text line of its own, not a row of the line
	index := len(paragraph.lines)
	if index > first {
		part.destination = ""
		joined = true
	}
	paragraph.lines = append(paragraph.lines, part)
	paragraph.setJoined(index, joined)
	return part
}

// addressesIn returns the web and email addresses of the text, in order.
func addressesIn(str string) []addressInText {
	if !strings.ContainsAny(str, "@/.") {
		return nil
	}
	var addresses []addressInText
	text := []rune(str)
	for i := 0; i < len(text); {
		if isJavaWhitespace(text[i]) {
			i++
			continue
		}
		end := i
		for end < len(text) && !isJavaWhitespace(text[end]) {
			end++
		}
		start, stop := withoutMarks(text, i, end)
		if uri := uriOfAddress(string(text[start:stop])); uri != "" {
			addresses = append(addresses, addressInText{start, stop, uri})
		}
		i = end
	}
	return addresses
}

// withoutMarks returns where the word starts and ends without the marks around
// it. A closing parenthesis that closes one in the word is part of it, as in
// the addresses of Wikipedia.
func withoutMarks(text []rune, start, end int) (int, int) {
	for start < end && strings.ContainsRune(marksBeforeAddress, text[start]) {
		start++
	}
	open := 0 // The parentheses that are opened less those that are closed
	for _, ch := range text[start:end] {
		if ch == '(' {
			open++
		} else if ch == ')' {
			open--
		}
	}
	for end > start && strings.ContainsRune(marksAfterAddress, text[end-1]) {
		if text[end-1] == ')' {
			if open >= 0 {
				break
			}
			open++
		}
		end--
	}
	return start, end
}

// uriOfAddress returns the URI the word opens, or "" for a word that is no web
// or email address.
func uriOfAddress(word string) string {
	switch {
	case startsWithASCII(word, "https://"):
		if hostEnd(word, len("https://")) == -1 {
			return ""
		}
	case startsWithASCII(word, "http://"):
		if hostEnd(word, len("http://")) == -1 {
			return ""
		}
	case startsWithASCII(word, "www."):
		if hostEnd(word, 0) == -1 {
			return ""
		}
		word = "https://" + word
	case isEmailAddress(word):
		word = "mailto:" + word
	default:
		return ""
	}
	return percentEncoded(word)
}

// startsWithASCII returns true if the word starts with the prefix, which is in
// lower case, in capitals or not.
func startsWithASCII(word, prefix string) bool {
	if len(word) < len(prefix) {
		return false
	}
	for i := 0; i < len(prefix); i++ {
		ch := word[i]
		if ch >= 'A' && ch <= 'Z' {
			ch += 'a' - 'A'
		}
		if ch != prefix[i] {
			return false
		}
	}
	return true
}

// hostEnd returns where the host that starts at the index ends: at the end of
// the word or at a / ? # or :. It returns -1 when it is no host, which is two
// labels or more of ASCII letters, digits and hyphens with a dot between them.
func hostEnd(word string, start int) int {
	i := start
	label := 0 // The length of the label the index is in
	dots := 0
	for ; i < len(word); i++ {
		ch := word[i]
		if ch == '/' || ch == '?' || ch == '#' || ch == ':' {
			break
		}
		if ch == '.' {
			if label == 0 {
				return -1
			}
			dots++
			label = 0
		} else if isASCIILetter(ch) || (ch >= '0' && ch <= '9') || ch == '-' {
			label++
		} else {
			return -1
		}
	}
	if label == 0 || dots == 0 {
		return -1
	}
	return i
}

// isEmailAddress returns true for a name of ASCII letters, digits and . _ % +
// -, an @, and a host whose last label is two letters or more.
func isEmailAddress(word string) bool {
	at := strings.IndexByte(word, '@')
	if at < 1 {
		return false
	}
	for i := 0; i < at; i++ {
		ch := word[i]
		if !isASCIILetter(ch) && (ch < '0' || ch > '9') && strings.IndexByte("._%+-", ch) == -1 {
			return false
		}
	}
	if hostEnd(word, at+1) != len(word) {
		return false
	}
	last := word[strings.LastIndexByte(word, '.')+1:]
	for i := 0; i < len(last); i++ {
		if !isASCIILetter(last[i]) {
			return false
		}
	}
	return len(last) >= 2
}

func isASCIILetter(ch byte) bool {
	return (ch >= 'a' && ch <= 'z') || (ch >= 'A' && ch <= 'Z')
}

// percentEncoded returns the URI in ASCII, as a PDF has it: each byte in UTF-8
// of another character as %XX.
func percentEncoded(uri string) string {
	const digits = "0123456789ABCDEF"
	var buf strings.Builder
	for i := 0; i < len(uri); i++ {
		if uri[i] < 0x80 {
			buf.WriteByte(uri[i])
		} else {
			buf.WriteByte('%')
			buf.WriteByte(digits[uri[i]>>4])
			buf.WriteByte(digits[uri[i]&0x0F])
		}
	}
	return buf.String()
}
