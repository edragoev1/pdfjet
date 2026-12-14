// font.go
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
	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"io"
	"io/fs"
	"os"
	"slices"
	"strconv"
	"strings"
	"unicode"
	"unicode/utf8"

	"github.com/edragoev1/pdfjet/v9/src/cjkfont"
	"github.com/edragoev1/pdfjet/v9/src/corefont"
)

// Font is used to create font objects.
// The font objects must be added to the PDF before they can be used to draw text.
type Font struct {
	name      string
	info      string
	objNumber int
	fontID    string
	pdf       *PDF // The PDF the font was added to, or nil for a font of an existing PDF

	fileObjNumber           int // The object number of the embedded font file
	fontDescriptorObjNumber int
	cidFontDictObjNumber    int
	toUnicodeCMapObjNumber  int
	cidSetObjNumber         int          // The CIDSet of a subset in PDF/A-1
	baseFont                string       // The name it is embedded under, with the tag of a subset
	program                 *fontProgram // The font program, until Complete
	objects                 *fontObjects // Of a font added to an existing PDF, until they are added
	// Whether DrawGlyphs drew with the font, which it draws as outlines, and
	// whether anything draws with it as a font, text or a stamp's: a font
	// DrawGlyphs alone drew with is not written into the document.
	drawnAsOutlines bool
	// The font file, for a TextBlock or TextLine whose text engine reads it: the path
	// it was loaded from, or the bytes it was loaded from, kept; read from the
	// path the first time a shaper needs it.
	fontPath   string
	fontFile   []byte
	referenced bool

	unitsPerEm             int
	bBoxLLx                int16 // Font bounding box
	bBoxLLy                int16
	bBoxURx                int16
	bBoxURy                int16
	fontAscent             int16
	fontDescent            int16
	fontLineGap            int16 // The space the font puts between its lines.
	italicAngle            int32 // The italic angle of the post table, as a 16.16 fixed number.
	firstChar              rune
	lastChar               rune
	capHeight              int16
	fontUnderlinePosition  int16
	fontUnderlineThickness int16
	advanceWidth           []uint16
	unicodeToGID           *glyphMap
	unicodeOf              []int32 // The character of each glyph, see unicodeOfGlyphs
	// The glyph and the advance width of each printable ASCII character,
	// U+0020 to U+007E, that the font has, from setASCIIGlyphs: glyph 0 for one
	// it lacks, which is looked up as any other character. Most text is
	// these characters, and they skip the tests that glyphOf and
	// advanceWidthOf make: a table of 2,546 pages took 37% longer in 9.0.7
	// than in 9.0.1 (15 October 2026).
	asciiGID     [95]uint16
	asciiAdvance [95]uint16
	// asciiPlain is true for a printable ASCII character drawn once already,
	// with its own glyph, so that it is not drawn as another character the
	// next time either: the first character drawn with a glyph never changes.
	asciiPlain [95]bool
	gpos       *gpos    // Read when a mark is first drawn, or nil
	kernTables *kerning // Read when the kerning is turned on, or nil
	// Read when the ligatures are turned on, or nil
	ligatureTables *ligatures
	ligaturesOn    bool
	cff            bool
	metrics        [][]int // Only used for core fonts.
	// checksum tells the font program this font was read from apart from
	// every other, so that a PDF embeds each one once.
	checksum uint64

	// Don't change the following default values!
	size       float32
	isCoreFont bool
	isCJK      bool
	skew15     bool
	kernPairs  bool
	// symbolic is true for Symbol and ZapfDingbats, whose characters are the
	// codes of their own encodings, not WinAnsi.
	symbolic bool

	ascent             float32
	descent            float32
	bodyHeight         float32
	underlinePosition  float32
	underlineThickness float32
}

const (
	defaultFontSize float32 = 12.0
)

// NewCoreFont is the constructor for the 14 standard fonts.
// Creates a font object and adds it to the PDF.
//
// Examples:
//
//		font1 := pdfjet.NewCoreFont(pdf, corefont.Helvetica())
//		font2 := pdfjet.NewCoreFont(pdf, corefont.TimesItalic())
//		font3 := pdfjet.NewCoreFont(pdf, corefont.ZapfDingbats())
//
//	  - pdf: the PDF to add this font to.
//	  - coreFont: the core font, for example corefont.Helvetica().
func NewCoreFont(pdf *PDF, coreFont *corefont.CoreFont) *Font {
	font := newCoreFontForPDFobj(coreFont)
	font.pdf = pdf

	pdf.newObj()
	pdf.appendString("<<\n")
	pdf.appendString("/Type /Font\n")
	pdf.appendString("/Subtype /Type1\n")
	pdf.appendString("/BaseFont /")
	pdf.appendString(font.name)
	pdf.appendString("\n")
	if font.name != "Symbol" && font.name != "ZapfDingbats" {
		pdf.appendString("/Encoding /WinAnsiEncoding\n")
	}
	pdf.appendString(">>\n")
	pdf.endObj()

	font.objNumber = pdf.getObjNumber()
	pdf.fonts = append(pdf.fonts, font)

	return font
}

// newCoreFontForPDFobj creates a core font that is not added to a PDF, for
// PDFobj.AddCoreFontResource, and the font NewCoreFont adds.
func newCoreFontForPDFobj(coreFont *corefont.CoreFont) *Font {
	font := new(Font)
	font.isCoreFont = true
	font.name = coreFont.Name
	font.size = defaultFontSize
	font.unitsPerEm = 1000
	font.firstChar = 32
	font.lastChar = 255
	font.bBoxLLx = coreFont.BBoxLLx
	font.bBoxLLy = coreFont.BBoxLLy
	font.bBoxURx = coreFont.BBoxURx
	font.bBoxURy = coreFont.BBoxURy
	font.metrics = coreFont.Metrics
	font.symbolic = coreFont.Name == "Symbol" || coreFont.Name == "ZapfDingbats"
	font.fontUnderlinePosition = coreFont.UnderlinePosition
	font.fontUnderlineThickness = coreFont.UnderlineThickness
	font.fontAscent = coreFont.BBoxURy
	font.fontDescent = coreFont.BBoxLLy
	font.SetSize(font.size)
	return font
}

// NewCJKFont is the constructor for CJK - Chinese, Japanese and Korean fonts.
// The font is not embedded: the PDF names it and the viewer supplies it, so a
// document in it is a few kilobytes, where an embedded CJK font adds hundreds.
// The viewer needs the Adobe Asian font pack, or a font of its own in its
// place, and the text takes the shapes of the font it finds; Latin letters and
// spaces are drawn full width; and a PDF with it cannot be PDF/A or PDF/UA. See
// Example_05. To ship the glyphs with the document, use an embedded font, such
// as IBMPlexSansJP, KR, SC or TC: see Example_02 and Example_03.
//
//   - pdf: the PDF to add this font to.
//   - cjkFont: the font.
func NewCJKFont(pdf *PDF, cjkFont cjkfont.Font) *Font {
	var fontName string
	switch cjkFont {
	case cjkfont.AdobeMingStdLight: // Chinese (Traditional) font
		fontName = "AdobeMingStd-Light"
	case cjkfont.STHeitiSCLight: // Chinese (Simplified) font
		fontName = "STHeitiSC-Light"
	case cjkfont.KozMinProVIRegular: // Japanese font
		fontName = "KozMinProVI-Regular"
	case cjkfont.AdobeMyungjoStdMedium: // Korean font
		fontName = "AdobeMyungjoStd-Medium"
	default:
		// Refused before anything is written: half of the font's objects
		// were written before the panic (review of 17 October 2026)
		panic("Unsupported font: cjkfont.Font(" + strconv.Itoa(int(cjkFont)) + ")")
	}

	font := new(Font)
	font.pdf = pdf
	font.isCJK = true
	font.name = fontName
	font.size = defaultFontSize
	font.unitsPerEm = 1000
	font.firstChar = 0x0020
	font.lastChar = 0xFFEE
	font.ascent = font.size
	font.descent = float32(font.size / 4)
	font.bodyHeight = font.ascent + font.descent

	// Font Descriptor
	pdf.newObj()
	pdf.appendString("<<\n")
	pdf.appendString("/Type /FontDescriptor\n")
	pdf.appendString("/FontName /")
	pdf.appendString(fontName)
	pdf.appendString("\n")
	pdf.appendString("/Flags 4\n")
	pdf.appendString("/FontBBox [0 0 0 0]\n")
	pdf.appendString(">>\n")
	pdf.endObj()

	// CIDFont Dictionary
	pdf.newObj()
	pdf.appendString("<<\n")
	pdf.appendString("/Type /Font\n")
	pdf.appendString("/Subtype /CIDFontType0\n")
	pdf.appendString("/BaseFont /")
	pdf.appendString(fontName)
	pdf.appendString("\n")
	pdf.appendString("/FontDescriptor ")
	pdf.appendInteger(pdf.getObjNumber() - 1)
	pdf.appendString(" 0 R\n")
	var ordering, supplement string
	if strings.HasPrefix(fontName, "AdobeMingStd") {
		ordering, supplement = "CNS1", "4"
	} else if strings.HasPrefix(fontName, "AdobeSongStd") || strings.HasPrefix(fontName, "STHeitiSC") {
		ordering, supplement = "GB1", "4"
	} else if strings.HasPrefix(fontName, "KozMinPro") {
		ordering, supplement = "Japan1", "4"
	} else if strings.HasPrefix(fontName, "AdobeMyungjoStd") {
		ordering, supplement = "Korea1", "1"
	} else {
		panic("Unsupported font: " + fontName)
	}
	pdf.appendString("/CIDSystemInfo <<\n")
	pdf.appendString("/Registry ")
	pdf.appendLiteralString("Adobe")
	pdf.appendString("\n")
	pdf.appendString("/Ordering ")
	pdf.appendLiteralString(ordering)
	pdf.appendString("\n")
	pdf.appendString("/Supplement ")
	pdf.appendString(supplement)
	pdf.appendString("\n")
	pdf.appendString(">>\n")
	pdf.appendString(">>\n")
	pdf.endObj()

	// Type0 Font Dictionary
	pdf.newObj()
	pdf.appendString("<<\n")
	pdf.appendString("/Type /Font\n")
	pdf.appendString("/Subtype /Type0\n")
	pdf.appendString("/BaseFont /")
	if strings.HasPrefix(fontName, "AdobeMingStd") {
		pdf.appendString(fontName + "-UniCNS-UTF16-H\n")
		pdf.appendString("/Encoding /UniCNS-UTF16-H\n")
	} else if strings.HasPrefix(fontName, "AdobeSongStd") || strings.HasPrefix(fontName, "STHeitiSC") {
		pdf.appendString(fontName + "-UniGB-UTF16-H\n")
		pdf.appendString("/Encoding /UniGB-UTF16-H\n")
	} else if strings.HasPrefix(fontName, "KozMinPro") {
		pdf.appendString(fontName + "-UniJIS-UCS2-H\n")
		pdf.appendString("/Encoding /UniJIS-UCS2-H\n")
	} else if strings.HasPrefix(fontName, "AdobeMyungjoStd") {
		pdf.appendString(fontName + "-UniKS-UCS2-H\n")
		pdf.appendString("/Encoding /UniKS-UCS2-H\n")
	} else {
		panic("Unsupported font: " + fontName)
	}
	pdf.appendString("/DescendantFonts [")
	pdf.appendInteger(pdf.getObjNumber() - 1)
	pdf.appendString(" 0 R]\n")
	pdf.appendString(">>\n")
	pdf.endObj()
	font.objNumber = pdf.getObjNumber()
	pdf.fonts = append(pdf.fonts, font)

	return font
}

// NewFontForObjects constructs a font from an OpenType or TrueType font, a
// .otf or a .ttf, and adds it to the objects of an existing PDF. It is
// embedded as a subset of the glyphs drawn, when the objects are added to the
// PDF, unless SetSubset(false) keeps it whole.
func NewFontForObjects(objects *[]*PDFobj, reader io.Reader) *Font {
	font := new(Font)
	addOpenTypeFontToObjects(objects, font, readFontData(reader))
	font.SetSize(defaultFontSize)
	return font
}

// NewFont constructs a font from an OpenType or TrueType font, a .otf or a
// .ttf, and adds it to the PDF.
func NewFont(pdf *PDF, reader io.Reader) *Font {
	font := new(Font)
	font.pdf = pdf
	registerOpenTypeFont(pdf, font, readFontData(reader))
	font.SetSize(defaultFontSize)
	return font
}

// NewFontFromFile creates a font from the .otf or .ttf file at the path and
// adds it to the PDF. A path to one of the fonts PDFjet carries, such as the
// constants of the packages IBMPlexSans and the others,
// fonts/IBMPlexSans/IBMPlexSans-Regular.otf for one, is read from the folder
// resources/fonts when there is no such file, or else from the library, which
// has the fonts of every script but the European ones, IBMPlexSansJP,
// IBMPlexSansArabic and the others, when the program imports the package
// github.com/edragoev1/pdfjet/v9/resources/fonts/world. The fonts
// PDFjet carries are .otf files: a path to a .ttf of one of them, such as
// fonts/IBMPlexSans/IBMPlexSans-Regular.ttf, that is not a file is an error
// that names the .otf path and the constant to write. It panics
// if the font cannot be read: for a font PDFjet does not carry, or a font of
// the package world it has not built in, with an error that is
// fs.ErrNotExist and says what to do. ReadFontFromFile returns the error
// instead.
func NewFontFromFile(pdf *PDF, filePath string) *Font {
	buf, err := readFontFile(filePath)
	if err != nil {
		panic(err)
	}
	font := new(Font)
	font.pdf = pdf
	// It reads the font before it adds anything to the PDF
	registerOpenTypeFont(pdf, font, buf)
	font.fontPath = filePath
	font.SetSize(defaultFontSize)
	return font
}

// NewFontFromBytes constructs a font from the bytes of an OpenType or
// TrueType font file, a .otf or a .ttf, such as one embedded in the program,
// and adds it to the PDF. The font keeps the bytes, as a shaper is given them
// to the text engine that shapes it.
func NewFontFromBytes(pdf *PDF, fontFile []byte) *Font {
	font := new(Font)
	font.pdf = pdf
	registerOpenTypeFont(pdf, font, fontFile)
	font.fontFile = fontFile
	font.SetSize(defaultFontSize)
	return font
}

// shapingFile returns the bytes of the font file, for a shaper: those it
// was loaded from, the TrueType font it keeps, or the file of its path read
// again; nil for a font loaded from a reader, a core font or a CJK font.
func (font *Font) shapingFile() ([]byte, error) {
	if font.fontFile == nil {
		if font.program != nil && !font.program.cff {
			font.fontFile = font.program.font
		} else if font.fontPath != "" {
			buf, err := readFontFile(font.fontPath)
			if err != nil {
				return nil, err
			}
			font.fontFile = buf
		}
	}
	return font.fontFile, nil
}

// ReadFontFromFile creates a font from the .otf or .ttf file at the path, as
// NewFontFromFile does, and returns the error, rather than panic, of a font
// that cannot be read, as the constructors of Java, C# and Swift throw it:
// for a path that is not a file, nor one of the fonts PDFjet carries, an
// error that is fs.ErrNotExist and says what to do. NewFontFromFile, which
// returns no error, panics with it. Nothing is added to the PDF for a font
// refused.
func ReadFontFromFile(pdf *PDF, filePath string) (font *Font, err error) {
	defer func() {
		if r := recover(); r != nil {
			font, err = nil, panicError(r)
		}
	}()
	return NewFontFromFile(pdf, filePath), nil
}

// NewFontFromFileForObjects creates a font from the .otf or .ttf file at the
// path and adds it to the objects of an existing PDF. A path to one of the
// fonts PDFjet carries, such as the constants of the packages IBMPlexSans and
// the others, is read from the folder resources/fonts when there is no such
// file, or else from the library, as by NewFontFromFile. It panics if the font cannot be read.
func NewFontFromFileForObjects(objects *[]*PDFobj, filePath string) *Font {
	buf, err := readFontFile(filePath)
	if err != nil {
		panic(err)
	}
	font := new(Font)
	addOpenTypeFontToObjects(objects, font, buf)
	font.SetSize(defaultFontSize)
	return font
}

// fontNotFoundError is the error of a path that is neither a file nor one of
// the fonts PDFjet carries: fs.ErrNotExist, with a message that says what
// to do.
type fontNotFoundError struct {
	message string
}

func (e *fontNotFoundError) Error() string {
	return e.message
}

func (e *fontNotFoundError) Is(target error) bool {
	return target == fs.ErrNotExist
}

// readFontFile returns the font file of the path in one read, or, when there
// is no such file, the font of that name that PDFjet carries, from the folder
// resources/fonts or else from the library; a font it does not carry is an
// error, and so is a font of the package world of a program that does not
// import it, which says so.
func readFontFile(fontPath string) ([]byte, error) {
	if _, err := os.Stat(fontPath); err != nil {
		if buf := bundledFontData(fontPath); buf != nil {
			return buf, nil
		}
		if message := bundledOtfInstead(fontPath); message != "" {
			return nil, &fontNotFoundError{message}
		}
		if message := bundledWorldMissing(fontPath); message != "" {
			return nil, &fontNotFoundError{message}
		}
		path := strings.ReplaceAll(fontPath, "\\", "/")
		if strings.HasPrefix(path, "fonts/") || strings.Contains(path, "/fonts/") {
			where := "in resources/fonts or in the library"
			// The tag named only of a font of a family PDFjet carries: of a
			// file of the program's own, the file is what is missing (the
			// review of 2 November 2026)
			if bundledFontsLeftOut() && bundledFamilyCarried(fontPath) {
				where = "in resources/fonts, and the program is built with the tag pdfjet_nofonts, without them"
			}
			return nil, &fontNotFoundError{fontPath + " is not a file, nor one of the fonts PDFjet carries, " +
				where + ": use a font file of your own."}
		}
	}
	return os.ReadFile(fontPath)
}

// checksumOf returns a number that identifies the font program: the units it
// is drawn in, its advance widths and its character map, which say what its
// glyphs are and which glyph each character has. Two fonts of one name that
// give the same number are the same program, whether it was read from a .otf
// or a .ttf file, and the PDF has one font for both: its program,
// descriptor, CID font, ToUnicode map and Type0 font, once. The name is not
// enough on its own: PDFjet ships subsets of the Noto CJK fonts under the
// name of the whole font, and the text of the one embedded second was drawn
// with the glyphs of the first.
func checksumOf(font *Font) uint64 {
	hash := uint64(0xcbf29ce484222325)
	hash = foldChecksum(hash, font.unitsPerEm)
	hash = foldChecksum(hash, len(font.advanceWidth))
	for _, width := range font.advanceWidth {
		hash = foldChecksum(hash, int(width))
	}
	// Each block of 256 characters the font has glyphs in, its number and
	// the glyph of each character, 0 for those the font has not; the blocks
	// it has none in, most of them, are left out
	if font.unicodeToGID != nil {
		for b, block := range font.unicodeToGID.blocks {
			if block == nil {
				continue
			}
			hash = foldChecksum(hash, b)
			for _, gid := range block {
				hash = foldChecksum(hash, int(gid))
			}
		}
	}
	return hash
}

// foldChecksum is one step of the FNV-1a hash, which is the same in the four
// ports.
func foldChecksum(hash uint64, value int) uint64 {
	return (hash ^ uint64(uint32(value))) * 0x100000001b3
}

// SetSize sets the size of this font.
func (font *Font) SetSize(fontSize float32) *Font {
	font.size = fontSize
	if font.isCJK {
		font.ascent = font.size
		font.descent = float32(font.size / 4)
		font.bodyHeight = font.ascent + font.descent
		return font
	}
	font.ascent = float32(float32(font.fontAscent)*font.size) / float32(font.unitsPerEm)
	font.descent = -(float32(float32(font.fontDescent)*font.size) / float32(font.unitsPerEm))
	font.bodyHeight = font.ascent + font.descent
	font.underlineThickness = float32(float32(font.fontUnderlineThickness)*
		font.size) / float32(font.unitsPerEm)
	font.underlinePosition = float32(-float32(font.fontUnderlinePosition)*
		font.size)/float32(font.unitsPerEm) + float32(font.underlineThickness/2.0)
	return font
}

// GetSize returns the current font size.
func (font *Font) GetSize() float32 {
	return font.size
}

// GetName returns the name of this font.
func (font *Font) GetName() string {
	return font.name
}

// SetKernPairs turns the kerning of the font on or off: the pairs of letters
// that go closer together or further apart, as AV and To. A standard font
// kerns with the pairs of its metrics; an OpenType or TrueType font with the
// kern feature of its GPOS table. Off by default, as text that does not ask
// for it is as fast as it was. A kerned font measures its text as it draws it:
// StringWidth, the wrapping and the alignment of TextLine, TextBlock and the
// table cells count the pairs. Right to left text and marks are not kerned.
func (font *Font) SetKernPairs(kernPairs bool) *Font {
	// The pairs are read now, so that measuring text does not change the font
	if kernPairs && font.kernTables != nil {
		font.kernTables.read(font)
	}
	font.kernPairs = kernPairs
	return font
}

// SetLigatures turns the standard ligatures of the font on or off: fi, fl,
// ffi and the others of the liga feature of its GSUB table, drawn as one
// glyph each where the font has one. Off by default, as text that does not
// ask for them is as fast as it was. A font with ligatures measures its text
// as it draws it: StringWidth, GetFitChars, the wrapping and the alignment
// of TextLine, TextBlock and the table cells count the ligatures' advances.
// Text copied or searched in the PDF is its letters, as a ligature's glyph
// maps to them. Latin, Greek, Cyrillic and Armenian text is drawn with
// ligatures; the text of other scripts, and of marks the font places, is
// drawn as it was.
func (font *Font) SetLigatures(ligatures bool) *Font {
	// The ligatures are read now, so that measuring text does not change the font
	if ligatures && font.ligatureTables != nil {
		font.ligatureTables.read()
	}
	font.ligaturesOn = ligatures
	return font
}

// ligates returns true if the font is an embedded font whose ligatures are
// on and that has ligatures, from its GSUB table.
func (font *Font) ligates() bool {
	return font.ligaturesOn && font.ligatureTables != nil && !font.isCoreFont && !font.isCJK &&
		len(font.ligatureTables.read().lookups) > 0
}

// kerns returns true if the font is an embedded font whose kerning is on and
// that has pairs to kern with, from its GPOS table.
func (font *Font) kerns() bool {
	return font.kernPairs && font.kernTables != nil && !font.isCoreFont && !font.isCJK
}

// glyphKerning returns how far the second glyph moves after the first, in font
// units, when both are drawn one after the other: 0 for a pair with a mark or
// a right to left letter, which shaping places, and for a glyph of no
// character, as .notdef.
func (font *Font) glyphKerning(first, second int) int {
	k := font.kernTables.read(font)
	if font.ligatureTables != nil && font.ligaturesOn {
		// A ligature's glyph has no character of its own, and is kerned as
		// the letters it is drawn for are
		l := font.ligatureTables.read()
		if l.isLigature(first) || l.isLigature(second) {
			if (k.isKernable(first) || l.isLigature(first)) && (k.isKernable(second) || l.isLigature(second)) {
				return k.pair(first, second)
			}
			return 0
		}
	}
	return k.glyphPair(first, second)
}

// drawnGlyph returns the glyph the character is drawn with, and whether it is
// drawn at all: an RLM, LRM, byte order mark or a character isIgnorable
// returns true for is not, nor a ZWNJ or ZWJ the font has no glyph for. Page
// draws the glyphs it gives, and the kerning measures the pairs of the same
// glyphs, so the two decide it in this one place.
func (font *Font) drawnGlyph(c rune) (int, bool) {
	if c >= 0x20 && c < 0x7F && font.asciiGID[c-0x20] != 0 {
		return int(font.asciiGID[c-0x20]), true
	}
	if c == 0x200E || c == 0x200F || c == 0xFEFF || isIgnorable(c) {
		return 0, false
	}
	if (c == 0x200C || c == 0x200D) && font.unicodeToGID.get(c) == 0 {
		return 0, false
	}
	return glyphOf(font, c), true
}

// textRun is what StringWidth sums of a text, kept so that TextBlock can
// measure a line as it grows, a word at a time, rather than the whole line
// again for each word: its advances and its kerning in font units, and the
// first and last glyph drawn, between which the kerning of two texts joined
// is.
type textRun struct {
	advance, kerning, first, last int
}

// measuresByRuns returns true if StringWidth of the font sums whole font
// units, so that a width can be made of runs: a font read from a .ttf or an
// .otf, and, with its ligatures on, one whose space no ligature takes in, so
// that none is drawn across the space where two runs of words are joined.
// TextBlock measured the whole line again for each word with them, five times
// the time of a text block without (11 December 2026).
func (font *Font) measuresByRuns() bool {
	if font.isCoreFont || font.isCJK {
		return false
	}
	if !font.ligates() {
		return true
	}
	space, _ := font.drawnGlyph(' ')
	return !font.ligatureTables.read().takesIn(space)
}

// run returns the run of the text, what StringWidth sums of it.
func (font *Font) run(text string) textRun {
	if glyphs, ok := font.ligatedText(text); ok {
		return font.ligatedRun(glyphs)
	}
	r := textRun{first: -1, last: -1}
	for _, c := range text {
		if c >= 0x20 && c < 0x7F && font.asciiGID[c-0x20] != 0 {
			r.advance += int(font.asciiAdvance[c-0x20])
		} else {
			r.advance += font.advanceWidthOf(c)
		}
	}
	kerns := font.kerns()
	for _, c := range text {
		gid, drawn := font.drawnGlyph(c)
		if !drawn {
			continue
		}
		if r.first < 0 {
			r.first = gid
		} else if kerns {
			r.kerning += font.glyphKerning(r.last, gid)
		}
		r.last = gid
	}
	return r
}

// ligatedRun returns the run of the glyphs of a text with its ligatures, what
// ligatedAdvance sums of them.
func (font *Font) ligatedRun(glyphs []ligatedGlyph) textRun {
	r := textRun{first: -1, last: -1}
	kerns := font.kerns()
	for _, g := range glyphs {
		r.advance += font.glyphAdvance(g.gid)
		if r.first < 0 {
			r.first = g.gid
		} else if kerns {
			r.kerning += font.glyphKerning(r.last, g.gid)
		}
		r.last = g.gid
	}
	return r
}

// joinRuns returns the run of two texts, one after the other.
func (font *Font) joinRuns(a, b textRun) textRun {
	r := textRun{advance: a.advance + b.advance, kerning: a.kerning + b.kerning, first: a.first, last: b.last}
	if font.kerns() && a.last >= 0 && b.first >= 0 {
		r.kerning += font.glyphKerning(a.last, b.first)
	}
	if r.first < 0 {
		r.first = b.first
	}
	if r.last < 0 {
		r.last = a.last
	}
	return r
}

// runWidth returns the width of the run at the font size, the width
// StringWidth gives of its text to the bit, or -1 when its units are too many
// to be summed exactly in a float32: below 2^24, the float32 sums of whole
// numbers that StringWidth makes are exact, whatever their order.
func (font *Font) runWidth(r textRun, fontSize float32) float32 {
	units := r.advance + r.kerning
	if r.advance >= 1<<24 || r.kerning >= 1<<24 || r.kerning <= -(1<<24) || units >= 1<<24 || units <= -(1<<24) {
		return -1
	}
	width := float32(r.advance)
	if font.kerns() {
		width += float32(r.kerning)
	}
	return float32(width*fontSize) / float32(font.unitsPerEm)
}

// textKerning returns the kerning of the text, in font units: the sum of the
// pairs of the glyphs drawn one after the other.
func (font *Font) textKerning(text string) int {
	total := 0
	previous := -1
	for _, c := range text {
		gid, drawn := font.drawnGlyph(c)
		if !drawn {
			continue
		}
		if previous >= 0 {
			total += font.glyphKerning(previous, gid)
		}
		previous = gid
	}
	return total
}

// GetAscent returns the ascent of this font at the font size.
func (font *Font) GetAscent(fontSize float32) float32 {
	if font.isCJK {
		return fontSize
	}
	return float32(float32(font.fontAscent)*fontSize) / float32(font.unitsPerEm)
}

// GetDescent returns the descent of this font at the font size.
func (font *Font) GetDescent(fontSize float32) float32 {
	if font.isCJK {
		return float32(fontSize / 4)
	}
	return float32(-float32(font.fontDescent)*fontSize) / float32(font.unitsPerEm)
}

// GetLineGap returns the line gap at the font size: the space the font puts
// between the descent of a line and the ascent of the next one. It is 0 for
// most fonts, which leave that space in their ascent and descent, and 1 em for
// the Japanese and Chinese IBM Plex fonts, whose ascent and descent add up to
// 1 em.
func (font *Font) GetLineGap(fontSize float32) float32 {
	if font.isCJK {
		return 0
	}
	return float32(float32(font.fontLineGap)*fontSize) / float32(font.unitsPerEm)
}

// GetBodyHeight returns the height of the body of the font at the font size.
func (font *Font) GetBodyHeight(fontSize float32) float32 {
	return font.GetAscent(fontSize) + font.GetDescent(fontSize)
}

// GetUnderlineThickness returns the underline thickness at the font size.
func (font *Font) GetUnderlineThickness(fontSize float32) float32 {
	return float32(float32(font.fontUnderlineThickness)*fontSize) / float32(font.unitsPerEm)
}

// GetUnderlinePosition returns the underline position at the font size.
func (font *Font) GetUnderlinePosition(fontSize float32) float32 {
	return -(float32(float32(font.fontUnderlinePosition)*fontSize) / float32(font.unitsPerEm)) +
		float32(font.GetUnderlineThickness(fontSize)/2.0)
}

// GetFitChars returns the number of characters from the specified text string
// that will fit within the specified width. They are counted in runes, not in
// bytes, so that string([]rune(text)[:n]) is the text that fits; Java and C#
// count UTF-16 chars, where a character outside the Basic Multilingual Plane
// is two.
func (font *Font) GetFitChars(text string, width float32) int {
	runes := []rune(text)
	// Text of no size has no width, and all of it fits in any width.
	if font.size <= 0 {
		if width < 0 {
			return 0
		}
		return len(runes)
	}
	// In no room nothing fits, not even a character not drawn
	if width < 0 {
		return 0
	}
	// The characters fit while their width, measured as StringWidth measures
	// it, in font units summed and then scaled, is no more than the width: so
	// the text StringWidth measures fits whole in its width. The width scaled
	// into font units instead was rounded below their sum at times, and the
	// last character did not fit (the ligature fuzzing of 11 December 2026:
	// one string in a hundred).
	if font.isCJK {
		// Every glyph of a CJK font is as wide as the font size, and the
		// characters not drawn take no width. In no width, or a width that is
		// not a number, none fit; a width of 1e30 or an infinity fits all,
		// counted with no int of it (review of 12 October 2026, T6).
		if !(width > 0) {
			return 0
		}
		drawn := 0
		i := 0
		for i < len(runes) {
			if !isNotDrawn(runes[i]) {
				if float32(float32(drawn+1)*font.size) > width {
					break
				}
				drawn++
			}
			i++
		}
		return i
	}

	if font.isCoreFont {
		return font.getCoreFontFitChars(text, width)
	}

	if glyphs, ok := font.ligatedRunes(runes); ok {
		// A ligature fits whole or not at all, with the characters not drawn
		// after it
		units := 0
		for i, g := range glyphs {
			units += font.glyphAdvance(g.gid)
			if i > 0 && font.kerns() {
				units += font.glyphKerning(glyphs[i-1].gid, g.gid)
			}
			if font.wider(units, width) {
				return g.start
			}
		}
		return len(runes)
	}

	kerned := font.kerns()
	previous := -1
	units := 0
	i := 0
	for i < len(runes) {
		advance := font.advanceWidthOf(runes[i])
		// A character fits with its kerning with the one drawn before it, as
		// StringWidth measures it: a pair kerned wider takes its room only
		// when its second character is there.
		if kerned {
			if gid, drawn := font.drawnGlyph(runes[i]); drawn {
				if previous >= 0 {
					advance += font.glyphKerning(previous, gid)
				}
				previous = gid
			}
		}
		units += advance
		if font.wider(units, width) {
			break
		}
		i++
	}

	return i
}

// wider returns true if so many font units are wider than the width at the
// font's size, scaled as StringWidth scales them, so that the text StringWidth
// measures fits in its width.
func (font *Font) wider(units int, width float32) bool {
	return float32(float32(units)*font.size)/float32(font.unitsPerEm) > width
}

func (font *Font) getCoreFontFitChars(text string, width float32) int {
	units := 0
	previous := -1

	runes := []rune(text)
	i := 0
	for i < len(runes) {
		if font.notDrawn(runes[i]) {
			i++
			continue
		}
		c1 := font.coreFontCode(runes[i])
		units += int(font.metrics[c1-32][1])
		// The kerning is with the character drawn before, as StringWidth's
		// is, and takes its room only when this one is there.
		if font.kernPairs && previous >= 0 {
			units += int(font.kerning(previous, c1))
		}
		previous = c1
		if font.wider(units, width) {
			return i
		}
		i++
	}

	return i
}

// withoutIgnorables returns the characters without those a core font of
// WinAnsi does not draw or measure, as no font does: the soft hyphen, as
// WinAnsi has a hyphen at its code, and a line broken at a soft hyphen ends
// with a hyphen of its own (review of 11 October 2026, #21), and the other
// characters not drawn, the marks of direction, the joiners, the byte order
// mark and those isIgnorable returns true for, which were drawn as spaces
// (review of 12 October 2026, R14). Symbol and ZapfDingbats keep theirs,
// their codes being their characters.
func (font *Font) withoutIgnorables(runes []rune) []rune {
	if !slices.ContainsFunc(runes, font.notDrawn) {
		return runes
	}
	kept := make([]rune, 0, len(runes))
	for _, c := range runes {
		if !font.notDrawn(c) {
			kept = append(kept, c)
		}
	}
	return kept
}

// notDrawn returns true for a character that a core font of WinAnsi does not
// draw or measure, see withoutIgnorables.
func (font *Font) notDrawn(c rune) bool {
	return !font.symbolic && isNotDrawn(c)
}

// isNotDrawn returns true for a character a font that is not embedded, a
// core font of WinAnsi or a CJK font, does not draw or measure: the marks of
// direction, the joiners, the byte order mark and those isIgnorable returns
// true for, the soft hyphen among them. A CJK font drew each 1 em wide
// (review of 12 October 2026, R20).
func isNotDrawn(c rune) bool {
	return isIgnorable(c) || isJoinerOrRLM(c) || c == 0xFEFF
}

// coreFontCode returns the code of the character in the encoding of this core
// font: WinAnsi, which puts ’ at 146, “ and ” at 147 and 148, the dashes at
// 150 and 151 and € at 128, or, for Symbol and ZapfDingbats, the character
// itself. A character that is not in the encoding is drawn as a space.
func (font *Font) coreFontCode(cp rune) int {
	if !font.symbolic {
		cp = winAnsiCode(cp)
	}
	if cp < 32 || cp > 255 {
		return 32
	}
	return int(cp)
}

// winAnsiCode returns the WinAnsi code of the character: the character itself
// below 127 and from 160 to 255, the code of the character WinAnsi puts from
// 128 to 159, and a space for any other character, the controls U+007F to
// U+009F too. WinAnsi draws a bullet at 127, ISO 32000, Annex D, where the
// widths of the core fonts have a space.
func winAnsiCode(cp rune) rune {
	if cp < 0x7F || (cp >= 0xA0 && cp <= 0xFF) {
		return cp
	}
	switch cp {
	case 0x20AC: // €
		return 128
	case 0x201A: // ‚
		return 130
	case 0x0192: // ƒ
		return 131
	case 0x201E: // „
		return 132
	case 0x2026: // …
		return 133
	case 0x2020: // †
		return 134
	case 0x2021: // ‡
		return 135
	case 0x02C6: // ˆ
		return 136
	case 0x2030: // ‰
		return 137
	case 0x0160: // Š
		return 138
	case 0x2039: // ‹
		return 139
	case 0x0152: // Œ
		return 140
	case 0x017D: // Ž
		return 142
	case 0x2018: // ‘
		return 145
	case 0x2019: // ’
		return 146
	case 0x201C: // “
		return 147
	case 0x201D: // ”
		return 148
	case 0x2022: // •
		return 149
	case 0x2013: // –
		return 150
	case 0x2014: // —
		return 151
	case 0x02DC: // ˜
		return 152
	case 0x2122: // ™
		return 153
	case 0x0161: // š
		return 154
	case 0x203A: // ›
		return 155
	case 0x0153: // œ
		return 156
	case 0x017E: // ž
		return 158
	case 0x0178: // Ÿ
		return 159
	}
	return 32
}

// kerning returns the kerning of a pair of characters of this core font, in
// 1/1000 of the font size: negative when the second character moves closer to
// the first, and 0 when the font has no kerning for the pair.
func (font *Font) kerning(c1, c2 int) int {
	row := font.metrics[c1-32]
	for j := 2; j < len(row); j += 2 {
		if row[j] == c2 {
			return row[j+1]
		}
	}
	return 0
}

// SetItalic sets the skew15 private variable.
// When the variable is set to 'true' all glyphs in the font are skewed on 15 degrees.
// This makes a regular font look like an italic type font.
// Use this method when you don't have real italic font in the font family,
// or when you want to generate smaller PDF files.
// For example, you could embed only the Regular and Bold fonts and synthesize the RegularItalic and BoldItalic.
func (font *Font) SetItalic(skew15 bool) *Font {
	font.skew15 = skew15
	return font
}

// StringWidth returns the width of the specified string when drawn on the
// page with this font using the current font size.
func (font *Font) StringWidth(fontSize float32, str string) float32 {
	var width float32 = 0.0
	if str == "" {
		return width
	}

	if font.isCJK {
		// Every glyph of a CJK font is as wide as the font size, and the
		// characters not drawn take no width.
		drawn := 0
		for _, c := range str {
			if !isNotDrawn(c) {
				drawn++
			}
		}
		return float32(float32(drawn) * fontSize)
	}

	if font.isCoreFont {
		runes := font.withoutIgnorables([]rune(str))
		for i, cp := range runes {
			c1 := font.coreFontCode(cp)
			width += float32(font.metrics[c1-32][1])
			if font.kernPairs && i < (len(runes)-1) {
				width += float32(font.kerning(c1, font.coreFontCode(runes[i+1])))
			}
		}
	} else if glyphs, ok := font.ligatedText(str); ok {
		width = float32(font.ligatedAdvance(glyphs))
	} else {
		for _, c1 := range str {
			if c1 >= 0x20 && c1 < 0x7F && font.asciiGID[c1-0x20] != 0 {
				width += float32(font.asciiAdvance[c1-0x20])
			} else {
				width += float32(font.advanceWidthOf(c1))
			}
		}
		if font.kerns() {
			width += float32(font.textKerning(str))
		}
	}

	return float32(width*fontSize) / float32(font.unitsPerEm)
}

// advanceWidthOf returns the advance width, in font units, of the glyph that
// Page draws for the character, the one glyphOf gives: none for an RLM, LRM,
// ZWNJ, ZWJ or byte order mark, which are not drawn, that of a space for a
// control character and that of the glyph missingGlyph gives for a character
// the font does not have.
func (font *Font) advanceWidthOf(c rune) int {
	if isJoinerOrRLM(c) || c == 0xFEFF || isIgnorable(c) {
		return 0
	}
	return font.glyphAdvance(glyphOf(font, c))
}

// setASCIIGlyphs reads the glyph and the advance width of each printable
// ASCII character the font has into asciiGID and asciiAdvance, once its
// character map and its widths are read. They are those glyphOf and
// advanceWidthOf give: none of these characters is a control character, an
// ignorable one or a mark.
func (font *Font) setASCIIGlyphs() {
	if len(font.advanceWidth) == 0 {
		return
	}
	for c := rune(0x20); c < 0x7F; c++ {
		if !font.lacks(c) {
			gid := font.unicodeToGID.get(c)
			font.asciiGID[c-0x20] = uint16(gid)
			font.asciiAdvance[c-0x20] = uint16(font.glyphAdvance(gid))
		}
	}
}

// glyphAdvance returns the advance width of the glyph, in font units. A font
// can list fewer advance widths than it has glyphs, and the glyphs past the
// end have the width of the last one, as OpenType says and the PDF font's /DW
// does.
func (font *Font) glyphAdvance(gid int) int {
	return int(font.advanceWidth[min(gid, len(font.advanceWidth)-1)])
}

// hasGlyph returns true if the font has a glyph for the character, so that it
// is not drawn with .notdef and the fallback font is not needed for it. A
// character past the end of the glyph table of the font, like an emoji, has
// none. A control character is drawn as a space, and a core font has the
// characters of its encoding.
func (font *Font) hasGlyph(c rune) bool {
	if isControl(c) {
		c = 0x20
	}
	if font.isCoreFont {
		return c == 32 || font.coreFontCode(c) != 32
	}
	return !font.isCJK && !font.lacks(c)
}

// lacks returns true if the font has no glyph for the character, which is not
// a control character. The character map of the font is read from its first
// to its last character, so a character outside that range has no glyph.
func (font *Font) lacks(c rune) bool {
	if isControl(c) {
		return false
	}
	return c < font.firstChar || c > font.lastChar || font.unicodeToGID.get(c) == 0
}

// missingGlyph returns the glyph a character the font does not have is drawn
// with: .notdef, glyph 0, in a document of no compliance. PDF/UA and PDF/A
// forbid .notdef -- ISO 14289-1 7.21.8 and ISO 19005-2 6.2.11.8 -- so a
// compliant document draws the replacement character U+FFFD of the font, or a
// question mark, or a space, the first the font has, and the character is its
// actual text. A font of a PDF that was read is of no compliance.
func (font *Font) missingGlyph() int {
	if font.pdf == nil || font.pdf.compliance == compliance.PDF_1_7 {
		return 0
	}
	for _, c := range []rune{0xFFFD, '?', ' '} {
		if c >= font.firstChar && c <= font.lastChar && font.unicodeToGID.get(c) != 0 {
			return font.unicodeToGID.get(c)
		}
	}
	return 0
}

// fontOf returns the font, of the font and its fallback font, that draws the
// character at byte index i of the text, when the character before it is drawn
// with the active font: the font when it has a glyph for the character, else
// the fallback font when that has one, else the font. A combining mark stays
// with the character before it when that font has it, and an RLM, LRM, ZWNJ or
// ZWJ goes with the character after it.
func fontOf(font, fallbackFont, active *Font, text string, i int) *Font {
	cp, size := utf8.DecodeRuneInString(text[i:])
	if i > 0 && unicode.Is(unicode.Mn, cp) && active.hasGlyph(cp) {
		return active
	}
	if isJoinerOrRLM(cp) && i+size < len(text) {
		cp, _ = utf8.DecodeRuneInString(text[i+size:])
	}
	if font.hasGlyph(cp) || !fallbackFont.hasGlyph(cp) {
		return font
	}
	return fallbackFont
}

// StringWidthUsingFallbackFont returns the width of text string drawn using main and fallback fonts.
func (font *Font) StringWidthUsingFallbackFont(fallbackFont *Font, fontSize float32, text string) float32 {
	return font.stringWidthFBSizes(fallbackFont, fontSize, fontSize, text)
}

// stringWidthFBSizes returns the width of a string drawn using two fonts, with
// the characters in the fallback font at the fallback font size.
func (font *Font) stringWidthFBSizes(fallbackFont *Font, fontSize, fallbackFontSize float32, text string) float32 {
	var width float32 = 0.0

	// A fallback font that is the font itself measures every character with
	// the font, as with no fallback font
	if font.isCJK || fallbackFont == nil || fallbackFont.isCJK ||
		(fallbackFont == font && fallbackFontSize == fontSize) {
		return font.StringWidth(fontSize, text)
	}

	activeFont := font
	activeSize := fontSize
	// The runs of text drawn with one font are the pieces of the string
	// between the characters that switch fonts, so measuring them copies
	// nothing: text that is all in the primary font is measured in one piece.
	start := 0
	for i := 0; i < len(text); {
		_, size := utf8.DecodeRuneInString(text[i:])
		if charFont := fontOf(font, fallbackFont, activeFont, text, i); charFont != activeFont {
			width += activeFont.StringWidth(activeSize, text[start:i])
			start = i
			activeFont = charFont
			activeSize = fontSize
			if activeFont != font {
				activeSize = fallbackFontSize
			}
		}
		i += size
	}
	width += activeFont.StringWidth(activeSize, text[start:])

	return width
}

// isJoinerOrRLM returns true for the right-to-left and left-to-right marks
// and the zero width non-joiner and joiner, which are not drawn: Page gives
// the glyph before or after them an actual text.
func isJoinerOrRLM(ch rune) bool {
	return ch == 0x200F || ch == 0x200E || ch == 0x200C || ch == 0x200D
}

// isIgnorable returns true for a character that Unicode says is not drawn
// when a font has no glyph for it, Default_Ignorable_Code_Point, but those
// that Page treats on their own: the marks of direction, the joiners and the
// byte order mark. A variation selector after ™ or ©, as text pasted from a
// phone has, a zero width space or a word joiner was drawn as a box with a
// width (review of 11 October 2026, #9); it takes no width, and nothing is
// drawn for it. The soft hyphen is one too: a line broken at it ends with a
// hyphen that TextBlock, TextFrame and a table's cells put there, and it was
// drawn as a hyphen wherever it was (#21).
func isIgnorable(ch rune) bool {
	switch {
	case ch == 0x00AD:
		return true
	case ch < 0x034F, ch > 0x034F && ch < 0x061C, ch > 0x3164 && ch < 0xFE00:
		return false // Greek, Cyrillic, Hebrew, the CJK ideographs and Hangul at once
	case ch == 0x034F, ch == 0x061C, ch == 0x115F, ch == 0x1160, ch == 0x17B4, ch == 0x17B5,
		ch >= 0x180B && ch <= 0x180F, ch == 0x200B, ch >= 0x202A && ch <= 0x202E,
		ch >= 0x2060 && ch <= 0x206F, ch == 0x3164, ch >= 0xFE00 && ch <= 0xFE0F, ch == 0xFFA0,
		ch >= 0xFFF0 && ch <= 0xFFF8, ch >= 0x1BCA0 && ch <= 0x1BCA3,
		ch >= 0x1D173 && ch <= 0x1D17A, ch >= 0xE0000 && ch <= 0xE0FFF:
		return true
	}
	return false
}

// isControl returns true for the C0 and C1 control characters and DEL, U+0000
// to U+001F and U+007F to U+009F, which have no glyph to draw: they are drawn
// as a space.
func isControl(ch rune) bool {
	return ch < 0x20 || (ch >= 0x7F && ch <= 0x9F)
}
