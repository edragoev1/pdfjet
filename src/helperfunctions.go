// helperfunctions.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"bufio"
	"bytes"
	"fmt"
	"io"
	"math"
	"os"
	"strconv"
	"strings"
	"unicode"
	"unicode/utf8"
)

// insertStringAt inserts the string s1 into a1 at the specified index
func insertStringAt(a1 []string, s1 string, index int) []string {
	a2 := make([]string, 0)
	a2 = append(a2, a1[:index]...)
	a2 = append(a2, s1)
	a2 = append(a2, a1[index:]...)
	return a2
}

// insertArrayAt inserts the array a2 into a1 at the specified index
func insertArrayAt(a1, a2 []string, index int) []string {
	a3 := make([]string, 0)
	a3 = append(a3, a1[:index]...)
	a3 = append(a3, a2...)
	a3 = append(a3, a1[index:]...)
	return a3
}

// readFully fills the buffer from the reader. It panics if the reader ends
// before the buffer is full, or cannot be read.
func readFully(r io.Reader, buf []byte) {
	_, err := io.ReadFull(r, buf)
	if err == io.EOF || err == io.ErrUnexpectedEOF {
		panic("Unexpected end of stream: expected " + strconv.Itoa(len(buf)) + " bytes")
	} else if err != nil {
		panic(err)
	}
}

// Pre-allocated lowercase hex digits. The ToUnicode CMap is written in
// lowercase, matching Java's Integer.toHexString. This is deliberately not
// the uppercase hexDigits table used for the page content streams.
var lowerHexDigits = [16]byte{
	'0', '1', '2', '3', '4', '5', '6', '7', '8', '9',
	'a', 'b', 'c', 'd', 'e', 'f',
}

// toHexString formats code as 4 lowercase hex digits, zero-padded.
// Callers only ever pass 16-bit CIDs/GIDs (0 - 0xFFFF).
// This used to go through fmt.Sprintf("%04x", code), which is fine
// for occasional use but far too slow when called tens of thousands
// of times while building a CJK font's ToUnicode CMap.
func toHexString(code int) string {
	b := [4]byte{
		lowerHexDigits[(code>>12)&0xF],
		lowerHexDigits[(code>>8)&0xF],
		lowerHexDigits[(code>>4)&0xF],
		lowerHexDigits[code&0xF],
	}
	return string(b[:])
}

// skipNBytes skips the next n bytes. It reads them as they come, so a count
// that the stream does not have, like the offset of the pixels of a BMP file,
// takes no memory.
func skipNBytes(reader io.Reader, n int) {
	if skipped, _ := io.CopyN(io.Discard, reader, int64(n)); skipped != int64(n) {
		panic("Unexpected end of stream: expected " + strconv.Itoa(n) + " bytes")
	}
}

// getNBytes reads n bytes. More than 64 KB are read in pieces, so that a
// size the stream does not have, as a row of a width in a header, takes no
// more memory than the stream has: a BMP of a 54-byte header took 256 MB
// before it failed at the end of its data (review of 11 October 2026, #37).
func getNBytes(r io.Reader, n int) []byte {
	if n <= 1<<16 {
		buf := make([]byte, n)
		readFully(r, buf)
		return buf
	}
	var buf bytes.Buffer
	if read, err := io.CopyN(&buf, r, int64(n)); read != int64(n) {
		if err != nil && err != io.EOF {
			panic(err)
		}
		panic("Unexpected end of stream: expected " + strconv.Itoa(n) + " bytes")
	}
	return buf.Bytes()
}

// isASCIIWhitespace reports the ASCII whitespace that Java's \s matches; a
// no-break space does not break a line.
func isASCIIWhitespace(r rune) bool {
	return r == ' ' || r == '\t' || r == '\n' || r == '\v' || r == '\f' || r == '\r'
}

// splitOnWhitespace splits the string into the words between its runs of
// ASCII whitespace, like split("\\s+") in Java, with no empty words; and, in
// text that is not Chinese or Japanese, at U+3000 IDEOGRAPHIC SPACE too, which
// some Korean input methods type between words. Chinese and Japanese keep it
// in their words, as wide as a character, as in a name: in such text, and
// between two Chinese or Japanese characters in other text, as in a Japanese
// name in an English sentence.
func splitOnWhitespace(s string) []string {
	if !strings.ContainsRune(s, ideographicSpace) || isCJK(s) {
		return strings.FieldsFunc(s, isASCIIWhitespace)
	}
	words := make([]string, 0)
	start := -1 // Where the word being read starts, or -1 between words
	for i := 0; i < len(s); {
		r, size := utf8.DecodeRuneInString(s[i:])
		end := i + size
		if r == ideographicSpace {
			// The whole run of them, decided once: a run kept in a word is
			// between two Chinese or Japanese characters.
			for strings.HasPrefix(s[end:], "\u3000") {
				end += size
			}
			before, _ := utf8.DecodeLastRuneInString(s[:i])
			after, _ := utf8.DecodeRuneInString(s[end:])
			if start >= 0 && isChineseOrJapanese(before) && isChineseOrJapanese(after) {
				i = end
				continue
			}
		}
		if r == ideographicSpace || isASCIIWhitespace(r) {
			if start >= 0 {
				words = append(words, s[start:i])
				start = -1
			}
		} else if start < 0 {
			start = i
		}
		i = end
	}
	if start >= 0 {
		words = append(words, s[start:])
	}
	return words
}

// isWordBreak reports whether the character at the start or the end of a text
// line that is not Chinese or Japanese ends its words there: ASCII whitespace,
// or U+3000 IDEOGRAPHIC SPACE, at which splitOnWhitespace splits such text
// unless it is between two Chinese or Japanese characters, and at an end of
// the text line it has no character on one side.
func isWordBreak(r rune) bool {
	return isASCIIWhitespace(r) || r == ideographicSpace
}

const ideographicSpace = '\u3000'

// saturatingInt returns the whole part of the value as Java casts a float to
// an int: NaN is 0, and a value past the range of a 32-bit int is the end of
// the range, where a conversion in Go gives a number that depends on the
// machine. An infinite count of lines, from a division by a leading of 0, is
// then as many lines as there can be.
func saturatingInt(value float32) int {
	switch {
	case value != value:
		return 0
	case value >= math.MaxInt32:
		return math.MaxInt32
	case value <= math.MinInt32:
		return math.MinInt32
	}
	return int(value)
}

// trimSpace removes the characters up to the space at both ends of the
// string, like String.trim in Java. strings.TrimSpace also removes Unicode
// spaces like the no-break space, which Java's does not.
func trimSpace(s string) string {
	return strings.TrimFunc(s, func(r rune) bool { return r <= ' ' })
}

// isJavaWhitespace reports whether the rune is whitespace as
// Character.isWhitespace in Java defines it: the space separators, line
// separators and paragraph separators, except the no-break spaces U+00A0,
// U+2007 and U+202F, and the control characters U+0009 - U+000D and
// U+001C - U+001F.
func isJavaWhitespace(r rune) bool {
	if (r >= 0x09 && r <= 0x0D) || (r >= 0x1C && r <= 0x1F) {
		return true
	}
	if r == 0x00A0 || r == 0x2007 || r == 0x202F {
		return false
	}
	return unicode.In(r, unicode.Zs, unicode.Zl, unicode.Zp)
}

// splitDelimited splits one line of a delimited data file into its fields, as
// RFC 4180 reads them: a field that starts with a quote runs to the closing
// quote, a doubled quote inside it stands for one quote, and a delimiter
// inside it is part of the text. A field that does not start with a quote
// keeps any quotes it holds. The quotes around a field are not part of it.
// A file that cannot be read this way is refused rather than guessed at.
//
// Every field is a slice of the line, as strings.Split makes them; the one
// copy is of a quoted field that holds a doubled quote. Only the tests split
// a line alone; Table and BigTable read their files with readDelimitedRecord,
// which splits each line as this does.
func splitDelimited(line, delimiter string) []string {
	fields, _ := splitDelimitedRecord(line, delimiter, false)
	return fields
}

// maxLinesInRecord is the most lines a record may take, so that a quote that
// is never closed fails instead of reading the rest of the file into one field.
const maxLinesInRecord = 10000

// readDelimitedRecord returns the fields of the record of a delimited data
// file that starts with the line. When a quoted field holds line breaks, the
// record goes on over the lines that nextLine returns, and each line break in
// the field is a space, as a table cell is drawn on one line. Only a record of
// several lines is looked at for them, so a line costs nothing more to read.
// nextLine returns false at the end of the file.
func readDelimitedRecord(line, delimiter string, nextLine func() (string, bool)) []string {
	if fields, closed := splitDelimitedRecord(line, delimiter, true); closed {
		return fields // Nearly every line ends here
	}
	return readDelimitedLines(line, delimiter, nextLine)
}

// delimitedError is what a data file that cannot be read as RFC 4180 reads
// it panics with: scanDataFile returns it as the error of BigTable,
// ReadTableFromFile returns it, and NewTableFromFile, which returns no error,
// panics with it.
type delimitedError string

func (err delimitedError) Error() string {
	return string(err)
}

// readDelimitedLines reads on from a line that ends inside a quoted field.
// Each line is read once, to see whether the record ends on it, and the
// record is split when it does: a record whose every line closes a quoted
// field and opens another was split again at each of its lines, which took
// time that grew with the square of its lines.
func readDelimitedLines(line, delimiter string, nextLine func() (string, bool)) []string {
	var record strings.Builder
	record.WriteString(line)
	lines := 1
	for {
		next, ok := nextLine()
		if !ok {
			panic(delimitedError("A quoted field is not closed by the end of the data file: " +
				excerptOfLine(record.String())))
		}
		lines++
		if lines > maxLinesInRecord {
			panic(delimitedError(fmt.Sprintf("A quoted field is not closed within %d lines of the data file: %s",
				maxLinesInRecord, excerptOfLine(record.String()))))
		}
		record.WriteByte('\n')
		record.WriteString(next)
		// The record ends on the line that leaves no quoted field open.
		if !endsInQuotedField(next, delimiter) {
			if fields, closed := splitDelimitedRecord(record.String(), delimiter, true); closed {
				for i, field := range fields {
					fields[i] = lineBreaksToSpaces(field)
				}
				return fields
			}
		}
	}
}

// endsInQuotedField returns true when the line, which starts inside a quoted
// field, ends inside one: that field, or one that opens after it. A quote
// closes the field unless it is one of a doubled pair, and a quote opens a
// field when it starts one, after a delimiter.
func endsInQuotedField(line, delimiter string) bool {
	if delimiter == "" {
		return false
	}
	quoted := true
	fieldStart := false
	for i := 0; i < len(line); {
		if quoted {
			quote := strings.IndexByte(line[i:], '"')
			if quote == -1 {
				return true
			}
			i += quote + 1
			if i < len(line) && line[i] == '"' {
				i++ // Two quotes stand for one
			} else {
				quoted = false
				fieldStart = false
			}
		} else if fieldStart && line[i] == '"' {
			quoted = true
			i++
		} else {
			end := strings.Index(line[i:], delimiter)
			if end == -1 {
				return false
			}
			i += end + len(delimiter)
			fieldStart = true
		}
	}
	return quoted
}

// lineBreaksToSpaces returns the text with each line break, "\r\n", "\r" or
// "\n", replaced by a space, for a table cell that is drawn on one line.
func lineBreaksToSpaces(text string) string {
	if hasLineBreak(text) {
		return lineBreaks.Replace(text)
	}
	return text
}

// hasLineBreak returns true when the text holds a "\r" or a "\n". BigTable
// calls it for every field it measures and draws, and a field is short, so a
// loop small enough to be inlined is faster than calls to IndexByte.
func hasLineBreak(text string) bool {
	for i := 0; i < len(text); i++ {
		if isLineBreak[text[i]] {
			return true
		}
	}
	return false
}

var isLineBreak = [256]bool{'\n': true, '\r': true}

var lineBreaks = strings.NewReplacer("\r\n", " ", "\r", " ", "\n", " ")

// splitDelimitedRecord splits the line as splitDelimited does. With open, a
// line that ends inside a quoted field returns false, for readDelimitedRecord
// to read on; without it the line is refused.
func splitDelimitedRecord(line, delimiter string, open bool) ([]string, bool) {
	if delimiter == "" {
		return []string{line}, true
	}
	fields := make([]string, 0, strings.Count(line, delimiter)+1)
	i := 0
	for {
		if i < len(line) && line[i] == '"' {
			i++ // The quote that opens the field
			start := i
			for {
				quote := strings.IndexByte(line[i:], '"')
				if quote == -1 {
					if open {
						return nil, false
					}
					panic(delimitedError("A quoted field is not closed on this line of the data file: " +
						excerptOfLine(line)))
				}
				i += quote + 1
				if i < len(line) && line[i] == '"' {
					i++ // Two quotes stand for one; the closing quote is the first single one
				} else {
					break // The quote that closes the field
				}
			}
			// The text between the quotes, where every quote is doubled.
			fields = append(fields, strings.ReplaceAll(line[start:i-1], `""`, `"`))
			if i < len(line) && !strings.HasPrefix(line[i:], delimiter) {
				panic(delimitedError("A quoted field is followed by text on this line of the data file: " +
					excerptOfLine(line)))
			}
		} else {
			end := strings.Index(line[i:], delimiter)
			if end == -1 {
				end = len(line)
			} else {
				end += i
			}
			fields = append(fields, line[i:end])
			i = end
		}
		if i == len(line) {
			break
		}
		i += len(delimiter) // Step over the delimiter
		if i == len(line) { // The line ends on a delimiter
			fields = append(fields, "")
			break
		}
	}
	return fields, true
}

// scanDataLines splits a data file into its lines for a bufio.Scanner, at a
// line feed, a carriage return or the two together, as Java's readLine does,
// so that a file splits into the same lines in every port. The lines are
// without their line breaks, and a file that ends with one has no empty line
// after it.
func scanDataLines(data []byte, atEOF bool) (advance int, token []byte, err error) {
	// A line feed is looked for first, and a carriage return before it, so
	// that a file of line feeds is read as fast as bufio.ScanLines reads it.
	end := bytes.IndexByte(data, '\n')
	limit := end
	if end == -1 {
		limit = len(data)
	}
	if cr := bytes.IndexByte(data[:limit], '\r'); cr != -1 {
		switch {
		case cr+1 == end:
			return end + 1, data[:cr], nil
		case cr+1 < len(data) || atEOF:
			return cr + 1, data[:cr], nil
		default:
			return 0, nil, nil // A line feed may follow in the next data
		}
	}
	if end != -1 {
		return end + 1, data[:end], nil
	}
	if atEOF && len(data) > 0 {
		return len(data), data, nil
	}
	return 0, nil, nil
}

// excerptOfLine returns the start of the line, for the message of a file that
// cannot be read.
func excerptOfLine(line string) string {
	if len(line) <= 60 {
		return line
	}
	return line[:60] + "..."
}

// isCJK returns true if more than half of the characters of the string are
// Chinese or Japanese: CJK Unified Ideographs (3400-4DBF, 4E00-9FFF,
// F900-FAFF, 20000-3FFFF), Hiragana (3040-309F) or Katakana (30A0-30FF).
// Such a line breaks between its characters. Korean is not counted, on
// purpose: it has spaces between its words, and breaks at them, keeping
// its words whole (keep-all), as Korean documents mostly do; its
// decomposed letters (Hangul Jamo, 1100-11FF) too, which a break between
// would split a syllable.
func isCJK(s string) bool {
	numOfCJK := 0
	count := 0
	for _, ch := range s {
		count++
		if isChineseOrJapanese(ch) {
			numOfCJK++
		}
	}
	return numOfCJK > (count / 2)
}

// isChineseOrJapanese reports whether the character is one that isCJK counts:
// a Han ideograph, or Hiragana or Katakana.
func isChineseOrJapanese(ch rune) bool {
	return (ch >= 0x4E00 && ch <= 0x9FFF) ||
		(ch >= 0x3400 && ch <= 0x4DBF) ||
		(ch >= 0xF900 && ch <= 0xFAFF) ||
		(ch >= 0x20000 && ch <= 0x3FFFF) ||
		(ch >= 0x3040 && ch <= 0x309F) ||
		(ch >= 0x30A0 && ch <= 0x30FF)
}

// The characters that do not start a line of Chinese or Japanese text: closing
// brackets and quotes, punctuation, iteration marks, the prolonged sound mark
// and small kana. And those that do not end one: opening brackets and quotes.
const (
	notAtLineStart = ")]},.:;!?、。，．・：；？！゛゜ヽヾゝゞ々〻ー‐゠–〜～）］｝」』】〕〉》〙〗〟’”｠»ぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶㇰㇱㇲㇳㇴㇵㇶㇷㇸㇹㇺㇻㇼㇽㇾㇿ"
	notAtLineEnd   = "([{（［｛「『【〔〈《〘〖〝‘“｟«"
)

// cannotStartLine returns true for a character that does not start a line of
// Chinese or Japanese text: those of notAtLineStart, and a combining mark, as
// the dakuten U+3099, which stays with the letter before it.
func cannotStartLine(ch rune) bool {
	return strings.ContainsRune(notAtLineStart, ch) || staysWithPrevious(ch)
}

// cjkLineEnd returns where a full line of Chinese or Japanese text ends when
// the next character does not fit on it, by the line breaking rules of these
// languages (kinsoku shori): when the next character does not start a line, the
// one before it moves to the next line with it, and so do opening brackets at
// the end of the line. A word in Latin letters is not cut. A line that has no
// other place to break ends where it is full.
func cjkLineEnd(line []rune, next rune) int {
	end := len(line)
	if cannotStartLine(next) {
		for end > 0 {
			end--
			if !cannotStartLine(line[end]) {
				break
			}
		}
	}
	for end > 0 && strings.ContainsRune(notAtLineEnd, line[end-1]) {
		end--
	}
	// A word in Latin letters or digits moves whole to the next line, unless
	// it fills the line.
	if end > 0 && isLatinWordCharacter(line[end-1]) && (end == len(line) && isLatinWordCharacter(next) ||
		end < len(line) && isLatinWordCharacter(line[end])) {
		start := end
		for start > 0 && isLatinWordCharacter(line[start-1]) {
			start--
		}
		if start > 0 {
			end = start
		}
	}
	if end == 0 {
		return len(line)
	}
	return end
}

// isLatinWordCharacter returns true for a letter or a digit of a word in Latin
// letters, up to the end of Latin Extended-B.
func isLatinWordCharacter(ch rune) bool {
	return (ch >= '0' && ch <= '9') || (ch >= 'A' && ch <= 'Z') || (ch >= 'a' && ch <= 'z') ||
		(ch >= 0x00C0 && ch <= 0x024F && ch != 0x00D7 && ch != 0x00F7)
}

// lowerAsJava returns the text in lower case as Java's toLowerCase of
// Locale.ROOT has it, which strings.ToLower, character by character, does not:
// İ is i and a combining dot, and a sigma that ends a word is ς. The keywords
// of a text block are highlighted as in Java (review of 17 October 2026).
func lowerAsJava(text string) string {
	if !strings.ContainsAny(text, "\u0130\u03A3") {
		return strings.ToLower(text)
	}
	runes := []rune(text)
	var buf strings.Builder
	for i, r := range runes {
		switch {
		case r == 0x0130:
			buf.WriteString("i\u0307")
		case r == 0x03A3 && finalSigma(runes, i):
			buf.WriteRune(0x03C2)
		default:
			buf.WriteRune(unicode.ToLower(r))
		}
	}
	return buf.String()
}

// finalSigma returns true when the sigma at i ends a word, as Unicode's
// Final_Sigma has it: a cased letter before it, and none after it, past the
// characters that case ignores.
func finalSigma(runes []rune, i int) bool {
	before := false
	for j := i - 1; j >= 0; j-- {
		if !caseIgnorable(runes[j]) {
			before = cased(runes[j])
			break
		}
	}
	if !before {
		return false
	}
	for j := i + 1; j < len(runes); j++ {
		if !caseIgnorable(runes[j]) {
			return !cased(runes[j])
		}
	}
	return true
}

func cased(r rune) bool {
	return unicode.IsUpper(r) || unicode.IsLower(r) || unicode.IsTitle(r)
}

func caseIgnorable(r rune) bool {
	switch r {
	case '\'', '.', ':', '^', '`', 0x00AD, 0x00B7, 0x2018, 0x2019, 0x2024, 0x2027:
		return true
	}
	return unicode.In(r, unicode.Mn, unicode.Me, unicode.Cf, unicode.Lm, unicode.Sk)
}

// isDecimalNumber returns true when the text is a number written in decimal,
// with an exponent or not, and not one in hexadecimal, with underscores, or
// named, as inf or nan, which the parsers of the four ports read differently
// (review of 17 October 2026). It is the number SVG writes too: a sign or
// none, digits with a fraction or a fraction alone, and an exponent or none.
//
// The characters are read one by one, not with a regular expression, which
// allocated for each number read under the race detector (17 October 2026).
func isDecimalNumber(text string) bool {
	i := 0
	if i < len(text) && (text[i] == '+' || text[i] == '-') {
		i++
	}
	digits := 0
	for i < len(text) && text[i] >= '0' && text[i] <= '9' {
		i++
		digits++
	}
	if i < len(text) && text[i] == '.' {
		i++
		for i < len(text) && text[i] >= '0' && text[i] <= '9' {
			i++
			digits++
		}
	}
	if digits == 0 {
		return false
	}
	if i < len(text) && (text[i] == 'e' || text[i] == 'E') {
		i++
		if i < len(text) && (text[i] == '+' || text[i] == '-') {
			i++
		}
		exponent := 0
		for i < len(text) && text[i] >= '0' && text[i] <= '9' {
			i++
			exponent++
		}
		if exponent == 0 {
			return false
		}
	}
	return i == len(text)
}

// readFile opens the file at the path, gives read a buffered reader of it,
// and closes it when read returns. It panics if the file cannot be opened or
// closed.
func readFile[T any](filePath string, read func(io.Reader) T) T {
	file, err := os.Open(filePath)
	if err != nil {
		panic(err)
	}
	defer func(file *os.File) {
		err := file.Close()
		if err != nil {
			panic("Error closing file: " + err.Error())
		}
	}(file)
	return read(bufio.NewReader(file))
}
