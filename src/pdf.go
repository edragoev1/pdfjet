// pdf.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

// Package pdfjet is a library for creating PDF documents.
package pdfjet

// Floating point: every float multiplication in this file is wrapped in
// float32(...) or float64(...) on purpose, so that Go's arm64 compiler does
// not fuse it with an addition and round otherwise than amd64 and the other
// ports. Keep the wrapping; see "Floating point on ARM" in README.md.
// check-no-fma.sh fails if one is removed.

import (
	"bufio"
	"crypto/rand"
	"encoding/hex"
	"errors"
	"fmt"
	"os"
	"slices"
	"sort"
	"strconv"
	"strings"
	"time"
	"unicode/utf16"
	"unicode/utf8"

	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/internal/fastfloat"
	"github.com/edragoev1/pdfjet/v9/src/internal/token"
	"github.com/edragoev1/pdfjet/v9/src/pagelayout"
	"github.com/edragoev1/pdfjet/v9/src/pagemode"
	"github.com/edragoev1/pdfjet/v9/src/relationship"
	"github.com/edragoev1/pdfjet/v9/src/structelem"
)

// PDF is used to create PDF objects.
type PDF struct {
	writer           *bufio.Writer
	byteCount        int64
	objOffsets       []int64
	pack             objectPack    // The object stream being filled (objectstreams.go)
	packed           []packedPlace // Of each object packed, by its number less one, where it is
	objectStreamsOff bool          // For the tests that read the elements in the bytes of the file
	fonts            []*Font
	images           []*Image
	pages            []*Page
	destinations     map[string]*Destination
	uriActions       map[string]int // The object of the action of each URI a link goes to
	groups           []*OptionalContentGroup
	readGroups       []ocgObject // The groups of pages that were read, in their objects
	readGroupNames   int         // The groups named on pages that were read
	readStamps       int         // The stamps named on pages that were read
	states           map[string]int
	shadings         map[string]int // The shadings of the gradients of SVG images, by their entries
	softMasks        map[string]int // The graphics states of the fades of SVG images, by their masks
	readSoftMasks    map[string]*readSoftMask
	// The forms SVG images draw apart from their page, by what they draw
	forms                 map[string]*pageForm
	formNumbers           []int                       // The numbers of their objects
	patterns              map[string]int              // The gradients of strokes and texts, by their entries
	pictures              map[*ImageData]*Image       // The pictures in SVG images
	readPictures          map[*ImageData]*readPicture // Those on pages that were read
	stamps                []*Stamp
	bundledFonts          map[string]*Font // The fonts PDFjet carries that the document draws in, by their files
	metadataObjNumber     int
	outputIntentObjNumber int
	compliance            compliance.Compliance
	encryption            *Encryption
	title                 string
	author                string
	subject               string
	keywords              string
	producer              string
	creator               string
	createDate            string
	pagesObjNumber        int
	pageLayout            pagelayout.PageLayout
	pageMode              pagemode.PageMode
	language              string
	languageSet           bool // A PDF that is not of PDF/A or PDF/UA says it only then
	toc                   *Bookmark
	// The headings of a tagged document, and of a Markdown text in any
	// document, in the order they are drawn, which its bookmarks are made of
	// when it has none of its own
	headings           []heading
	associatedFiles    []*EmbeddedFile // The files the document carries, in the order they were added.
	metadata           []string        // The descriptions that a standard of its own asks the metadata to carry.
	importedFonts      []string
	importedXObjects   []string
	importedExtGStates []string
	// Where each name of the imported entries starts in its list, so that a
	// name is found at once, not by a look through the list for each entry
	// of each page: 1,000 pages of 2,000 fonts took 36 s (review of
	// 11 October 2026, #35)
	importedFontNames      map[string]int
	importedXObjectNames   map[string]int
	importedExtGStateNames map[string]int
	uuid                   string
	prevPage               *Page
	err                    error // The first misuse of the API or error writing to the writer; Complete returns it.
	completed              bool  // True after Complete.
	ended                  bool  // True once %%EOF is written: nothing is written after it
	// The files embedded in the document, and whether one is attached to a
	// page, which a document of PDF/A takes only as PDF/A-3's associated
	// files (review of 11 October 2026, #5)
	embeddedFiles             []*EmbeddedFile
	attachedFiles             []*EmbeddedFile     // Attached to pages, by FileAttachment
	pagesCreated              int                 // The pages made for this document, added or detached.
	annotElements             []*structElement    // The elements of the annotations
	readAnnots                []*annotationObject // Of the pages read from a PDF, written at Complete
	documentKids              []int               // The elements of the Document element, by number
	structTreeRootNumber      int                 // Reserved with the two numbers after it,
	parentTreeNumber          int                 // the parent tree and the Document element,
	documentElementNumber     int                 // before the first element is written
	roles                     map[string]bool     // The types of PDF 2.0 among the elements, which the role map maps
	contentStreamsCompression bool
	file                      *os.File
	scratch                   []byte // The digits of the number appendInteger or appendFloat32 writes

	// The /AcroForm of the catalog of a PDF whose objects were added, which
	// the catalog of this document carries over: without it a filled-in form
	// that was drawn on lost its fields, and viewers showed none of their
	// values (Stefan Ostermann's fork of PDFjet, 19 October 2026).
	acroForm []string
	// The /Info of the PDF whose objects were added: its title, author,
	// subject, keywords and creator stay, unless this document sets them.
	readInfo []string
}

// ocgObject holds an object number and a name.
type ocgObject struct {
	objNumber int
	name      string
	visible   bool
}

// NewPDF creates a PDF document that is written to the writer.
// Here is the layout of the PDF document:
//
// Metadata Object
// Output Intent Object
// Fonts
// Images
// Resources Object
// Content1
// Content2
// ...
// ContentN
// Annot1
// Annot2
// ...
// AnnotN
// Page1
// Page2
// ...
// PageN
// Pages
// StructElem1
// StructElem2
// ...
// StructElemN
// StructTreeRoot
// Info
// Root
// xref table
// Trailer
//
// SetCompliance makes it a PDF/UA or PDF/A document; PDF/A requires all fonts
// to be embedded.
func NewPDF(w *bufio.Writer) *PDF {
	pdf := new(PDF)
	pdf.contentStreamsCompression = true
	pdf.writer = w
	pdf.producer = "PDFjet 9.3.1"
	pdf.language = "en-US"

	pdf.destinations = make(map[string]*Destination)
	// The document ID for the trailer and the XMP metadata: 16 random bytes as
	// 32 hexadecimal digits, so documents made at the same time get different IDs.
	id := make([]byte, 16)
	if _, err := rand.Read(id); err != nil {
		panic(err)
	}
	pdf.uuid = hex.EncodeToString(id)

	// The creation date is in UTC, so the XMP metadata says so with a Z.
	pdf.createDate = time.Now().UTC().Format("2006-01-02T15:04:05") + "Z"

	pdf.states = make(map[string]int)
	pdf.shadings = make(map[string]int)
	pdf.softMasks = make(map[string]int)
	pdf.readSoftMasks = make(map[string]*readSoftMask)
	pdf.forms = make(map[string]*pageForm)
	pdf.patterns = make(map[string]int)
	pdf.pictures = make(map[*ImageData]*Image)
	pdf.readPictures = make(map[*ImageData]*readPicture)
	pdf.stamps = make([]*Stamp, 0)

	pdf.appendString("%PDF-1.7\n")
	pdf.appendString("%")
	pdf.appendByte(0xF2)
	pdf.appendByte(0xF3)
	pdf.appendByte(0xF4)
	pdf.appendByte(0xF5)
	pdf.appendByte(0xF6)
	pdf.appendString("\n")

	return pdf
}

// SetCompliance sets the PDF/UA or PDF/A compliance of this document. See the compliance package.
func (pdf *PDF) SetCompliance(level compliance.Compliance) *PDF {
	// Any number was taken, Compliance(42) a document that is none of them
	// (review of 17 October 2026)
	if level < compliance.PDF_1_7 || level > compliance.PDF_A_3A_UA_1 {
		pdf.fail("The compliance " + strconv.Itoa(int(level)) + " is not one: use one of the compliance package's.")
		return pdf
	}
	// ISO 19005 does not allow a PDF/A document to be encrypted, and the
	// encryption is written for the compliance: it grants a PDF/UA document
	// the permission to extract its content for accessibility.
	if pdf.encryption != nil && level != compliance.PDF_1_7 && level != compliance.PDF_UA_1 {
		pdf.fail("A PDF/A document cannot be encrypted.")
		return pdf
	}
	if pdf.encryption != nil && level != pdf.compliance {
		pdf.fail("Set the compliance before the encryption, which is written for it.")
		return pdf
	}
	// The fonts and the page content are written for the compliance.
	if level != pdf.compliance && (pdf.getObjNumber() > 0 || pdf.pagesCreated > 0) {
		pdf.fail("Set the compliance before adding fonts, images or pages to the PDF.")
		return pdf
	}
	pdf.compliance = level
	return pdf
}

// GetCompliance returns the PDF/UA or PDF/A compliance of this document. See the compliance package.
func (pdf *PDF) GetCompliance() compliance.Compliance {
	return pdf.compliance
}

// isTagged reports whether the content of the document is tagged, and follows
// the rules of PDF/UA: that of PDF_UA_1, of the A levels of PDF/A, which ask
// for tagged content, and of PDF_A_3A_UA_1, which is both.
func (pdf *PDF) isTagged() bool {
	switch pdf.compliance {
	case compliance.PDF_UA_1, compliance.PDF_A_1A, compliance.PDF_A_2A, compliance.PDF_A_3A,
		compliance.PDF_A_3A_UA_1:
		return true
	}
	return false
}

// isPDFA reports whether the document is of PDF/A, of any part and level.
func (pdf *PDF) isPDFA() bool {
	return pdf.compliance != compliance.PDF_1_7 && pdf.compliance != compliance.PDF_UA_1
}

// isPDFA1 reports whether the document is of PDF/A-1, which has no transparency.
func (pdf *PDF) isPDFA1() bool {
	return pdf.compliance == compliance.PDF_A_1A || pdf.compliance == compliance.PDF_A_1B
}

// SetEncryption sets the encryption applied to this document.
func (pdf *PDF) SetEncryption(encryption *Encryption) *PDF {
	// Every object after the encryption dictionary is encrypted.
	if encryption != nil && encryption.getObjNumber() != pdf.getObjNumber() {
		pdf.fail("Set the encryption before adding fonts, images or pages to the PDF.")
		return pdf
	}
	// ISO 19005 does not allow a PDF/A document to be encrypted.
	if encryption != nil && pdf.compliance != compliance.PDF_1_7 && pdf.compliance != compliance.PDF_UA_1 {
		pdf.fail("A PDF/A document cannot be encrypted.")
		return pdf
	}
	pdf.encryption = encryption
	return pdf
}

// NewPDFFile creates a PDF document that is written to the file at the
// specified path. Complete closes the file.
func NewPDFFile(filePath string) (*PDF, error) {
	file, err := os.Create(filePath)
	if err != nil {
		return nil, err
	}
	pdf := NewPDF(bufio.NewWriter(file))
	pdf.file = file
	return pdf, nil
}

// NewPDFReader creates a PDF that only reads existing documents with Read and
// ReadWithPassword, like the PDF() constructor of the other ports. Use NewPDF
// or NewPDFFile to write a document.
func NewPDFReader() *PDF {
	pdf := new(PDF)
	pdf.destinations = make(map[string]*Destination)
	pdf.states = make(map[string]int)
	pdf.shadings = make(map[string]int)
	pdf.softMasks = make(map[string]int)
	pdf.readSoftMasks = make(map[string]*readSoftMask)
	pdf.forms = make(map[string]*pageForm)
	pdf.patterns = make(map[string]int)
	pdf.pictures = make(map[*ImageData]*Image)
	pdf.readPictures = make(map[*ImageData]*readPicture)
	pdf.stamps = make([]*Stamp, 0)
	return pdf
}

// fail records the first misuse of the API and returns it as an error. The
// call that finds the misuse writes nothing broken where it can, and Complete
// refuses to finish the document, as the file would be broken.
func (pdf *PDF) fail(message string) error {
	err := errors.New(message)
	if pdf.err == nil {
		pdf.err = err
	}
	return err
}

func (pdf *PDF) newObj() {
	pdf.objOffsets = append(pdf.objOffsets, pdf.byteCount)
	pdf.appendInteger(len(pdf.objOffsets))
	pdf.appendString(" 0 obj\n")
}

func (pdf *PDF) endObj() {
	pdf.appendString("endobj\n")
}

func (pdf *PDF) getObjNumber() int {
	return len(pdf.objOffsets)
}

// setObjOffset records the offset of an object that carries its own number,
// growing the table with placeholders for any number that has no object yet.
func (pdf *PDF) setObjOffset(number int, offset int64) {
	if number <= 0 { // No number of its own - just append.
		pdf.objOffsets = append(pdf.objOffsets, offset)
		return
	}
	for len(pdf.objOffsets) < number {
		pdf.objOffsets = append(pdf.objOffsets, 0)
	}
	pdf.objOffsets[number-1] = offset
}

// xrefOffset returns the offset as the 10 digits of an entry of the
// cross-reference table, which cannot hold an offset of more than 10 digits:
// it returns an error for one, where the other ports throw.
func xrefOffset(offset int64) (string, error) {
	digits := strconv.FormatInt(offset, 10)
	if len(digits) > 10 {
		return "", fmt.Errorf("The PDF is too large for a cross-reference table: an object starts at byte %d.", offset)
	}
	return "0000000000"[len(digits):] + digits, nil
}

// The description of the PDF/UA identification schema, which PDF/A accepts
// only when the metadata describes it, as ISO 19005-3 6.6.2.3 asks: the
// metadata of PDF_A_3A_UA_1 names the part of PDF/UA as well as of PDF/A. It
// goes into the list of extension schemas of a description the document
// adds, such as that of Factur-X, as the metadata has one list, or into a
// list of its own, pdfUAExtensionSchemas, when the document adds none.
const (
	pdfUASchema = "      <rdf:li rdf:parseType=\"Resource\">\n" +
		"        <pdfaSchema:namespaceURI>http://www.aiim.org/pdfua/ns/id/</pdfaSchema:namespaceURI>\n" +
		"        <pdfaSchema:prefix>pdfuaid</pdfaSchema:prefix>\n" +
		"        <pdfaSchema:schema>PDF/UA identification schema</pdfaSchema:schema>\n" +
		"        <pdfaSchema:property>\n" +
		"          <rdf:Seq>\n" +
		"            <rdf:li rdf:parseType=\"Resource\">\n" +
		"              <pdfaProperty:category>internal</pdfaProperty:category>\n" +
		"              <pdfaProperty:description>PDF/UA version identifier</pdfaProperty:description>\n" +
		"              <pdfaProperty:name>part</pdfaProperty:name>\n" +
		"              <pdfaProperty:valueType>Integer</pdfaProperty:valueType>\n" +
		"            </rdf:li>\n" +
		"          </rdf:Seq>\n" +
		"        </pdfaSchema:property>\n" +
		"      </rdf:li>\n"
	pdfUAExtensionSchemas = "<rdf:Description rdf:about=\"\"\n" +
		"    xmlns:pdfaExtension=\"http://www.aiim.org/pdfa/ns/extension/\"\n" +
		"    xmlns:pdfaSchema=\"http://www.aiim.org/pdfa/ns/schema#\"\n" +
		"    xmlns:pdfaProperty=\"http://www.aiim.org/pdfa/ns/property#\">\n" +
		"  <pdfaExtension:schemas>\n" +
		"    <rdf:Bag>\n" +
		pdfUASchema +
		"    </rdf:Bag>\n" +
		"  </pdfaExtension:schemas>\n" +
		"</rdf:Description>\n"
)

// withPDFUASchema returns the descriptions the document adds, the first list
// of extension schemas among them with the PDF/UA identification schema, and
// whether one had such a list.
func withPDFUASchema(descriptions []string) ([]string, bool) {
	result := append([]string(nil), descriptions...)
	for i, description := range result {
		schemas := strings.Index(description, "<pdfaExtension:schemas>")
		if schemas == -1 {
			continue
		}
		bag := strings.Index(description[schemas:], "<rdf:Bag>")
		if bag == -1 {
			continue
		}
		at := schemas + bag + len("<rdf:Bag>")
		result[i] = description[:at] + "\n" + strings.TrimSuffix(pdfUASchema, "\n") + description[at:]
		return result, true
	}
	return result, false
}

func (pdf *PDF) addMetadataObject(notice string, fontMetadataObject bool) int {
	var sb strings.Builder
	// The header begins with the byte order mark, which ISO 16684-1 asks
	// of it (review of 11 October 2026, #28)
	sb.WriteString("<?xpacket begin=\"\uFEFF\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n")
	sb.WriteString("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"\n")
	sb.WriteString("    x:xmptk=\"Adobe XMP Core 5.4-c005 78.147326, 2012/08/23-13:03:03\">\n")
	sb.WriteString("<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n")

	if fontMetadataObject {
		sb.WriteString("<rdf:Description rdf:about=\"\" xmlns:xmpRights=\"http://ns.adobe.com/xap/1.0/rights/\">\n")
		sb.WriteString("<xmpRights:UsageTerms>\n")
		sb.WriteString("<rdf:Alt>\n")
		sb.WriteString("<rdf:li xml:lang=\"x-default\">\n")
		// The notice of a font is text, which may hold an ampersand, like
		// that of the Noto fonts of Japanese, Korean and Chinese.
		sb.WriteString(escapeXML(notice))
		sb.WriteString("</rdf:li>\n")
		sb.WriteString("</rdf:Alt>\n")
		sb.WriteString("</xmpRights:UsageTerms>\n")
		sb.WriteString("</rdf:Description>\n")
	} else {
		sb.WriteString("<rdf:Description rdf:about=\"\"\n")
		sb.WriteString("    xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\"\n")
		sb.WriteString("    xmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n")
		sb.WriteString("    xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\"\n")
		sb.WriteString("    xmlns:xapMM=\"http://ns.adobe.com/xap/1.0/mm/\"\n")
		sb.WriteString("    xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\"\n")
		sb.WriteString("    xmlns:pdfuaid=\"http://www.aiim.org/pdfua/ns/id/\">\n")

		sb.WriteString("    <dc:format>application/pdf</dc:format>\n")
		if pdf.compliance == compliance.PDF_UA_1 {
			sb.WriteString("  <pdfuaid:part>1</pdfuaid:part>\n")
		} else if pdf.compliance == compliance.PDF_A_1A {
			sb.WriteString("  <pdfaid:part>1</pdfaid:part>\n")
			sb.WriteString("  <pdfaid:conformance>A</pdfaid:conformance>\n")
		} else if pdf.compliance == compliance.PDF_A_1B {
			sb.WriteString("  <pdfaid:part>1</pdfaid:part>\n")
			sb.WriteString("  <pdfaid:conformance>B</pdfaid:conformance>\n")
		} else if pdf.compliance == compliance.PDF_A_2A {
			sb.WriteString("  <pdfaid:part>2</pdfaid:part>\n")
			sb.WriteString("  <pdfaid:conformance>A</pdfaid:conformance>\n")
		} else if pdf.compliance == compliance.PDF_A_2B {
			sb.WriteString("  <pdfaid:part>2</pdfaid:part>\n")
			sb.WriteString("  <pdfaid:conformance>B</pdfaid:conformance>\n")
		} else if pdf.compliance == compliance.PDF_A_3A {
			sb.WriteString("  <pdfaid:part>3</pdfaid:part>\n")
			sb.WriteString("  <pdfaid:conformance>A</pdfaid:conformance>\n")
		} else if pdf.compliance == compliance.PDF_A_3B {
			sb.WriteString("  <pdfaid:part>3</pdfaid:part>\n")
			sb.WriteString("  <pdfaid:conformance>B</pdfaid:conformance>\n")
		} else if pdf.compliance == compliance.PDF_A_3A_UA_1 {
			sb.WriteString("  <pdfuaid:part>1</pdfuaid:part>\n")
			sb.WriteString("  <pdfaid:part>3</pdfaid:part>\n")
			sb.WriteString("  <pdfaid:conformance>A</pdfaid:conformance>\n")
		}

		sb.WriteString("  <pdf:Producer>")
		sb.WriteString(pdf.producer)
		sb.WriteString("</pdf:Producer>\n")

		if pdf.title != "" {
			sb.WriteString("  <dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">")
			sb.WriteString(escapeXML(pdf.title))
			sb.WriteString("</rdf:li></rdf:Alt></dc:title>\n")
		}

		if pdf.author != "" {
			sb.WriteString("  <dc:creator><rdf:Seq><rdf:li>")
			sb.WriteString(escapeXML(pdf.author))
			sb.WriteString("</rdf:li></rdf:Seq></dc:creator>\n")
		}

		if pdf.subject != "" {
			sb.WriteString("  <dc:description><rdf:Alt><rdf:li xml:lang=\"x-default\">")
			sb.WriteString(escapeXML(pdf.subject))
			sb.WriteString("</rdf:li></rdf:Alt></dc:description>\n")
		}

		if pdf.keywords != "" {
			sb.WriteString("  <pdf:Keywords>")
			sb.WriteString(escapeXML(pdf.keywords))
			sb.WriteString("</pdf:Keywords>\n")
		}

		if pdf.creator != "" {
			sb.WriteString("  <xmp:CreatorTool>")
			sb.WriteString(escapeXML(pdf.creator))
			sb.WriteString("</xmp:CreatorTool>\n")
		}

		sb.WriteString("  <xmp:CreateDate>")
		sb.WriteString(pdf.createDate)
		sb.WriteString("</xmp:CreateDate>\n")

		sb.WriteString("  <xapMM:DocumentID>uuid:")
		sb.WriteString(pdf.uuid)
		sb.WriteString("</xapMM:DocumentID>\n")

		sb.WriteString("  <xapMM:InstanceID>uuid:")
		sb.WriteString(pdf.uuid)
		sb.WriteString("</xapMM:InstanceID>\n")

		sb.WriteString("</rdf:Description>\n")

		descriptions := pdf.metadata
		if pdf.compliance == compliance.PDF_A_3A_UA_1 {
			var described bool
			if descriptions, described = withPDFUASchema(descriptions); !described {
				sb.WriteString(pdfUAExtensionSchemas)
			}
		}

		for _, description := range descriptions {
			sb.WriteString(description)
			sb.WriteString("\n")
		}
	}

	if !fontMetadataObject {
		// Add the recommended 2000 bytes padding
		line := strings.Repeat(" ", 100) + "\n"
		sb.WriteString(strings.Repeat(line, 20))
	}

	sb.WriteString("</rdf:RDF>\n")
	sb.WriteString("</x:xmpmeta>\n")
	sb.WriteString("<?xpacket end=\"w\"?>")

	// The metadata is encrypted like every other stream, and the
	// encryption dictionary says so with /EncryptMetadata true. Readers do
	// not agree on which metadata streams to leave alone when it is false.
	xml := []byte(sb.String())
	if pdf.encryption != nil {
		xml = pdf.encryption.encrypt(xml)
	}

	// This is the metadata object
	pdf.newObj()
	pdf.appendByteArray(token.BeginDictionary)
	pdf.appendString("/Type /Metadata\n")
	pdf.appendString("/Subtype /XML\n")
	pdf.appendByteArray(token.Length)
	pdf.appendInteger(len(xml))
	pdf.appendByte(token.Newline)
	pdf.appendByteArray(token.EndDictionary)
	pdf.appendByteArray(token.Stream)
	pdf.appendByteArray(xml)
	pdf.appendByteArray(token.EndStream)
	pdf.endObj()

	return pdf.getObjNumber()
}

// escapeXML returns the text with the characters that have a meaning in XML
// escaped, and without what XML does not allow, which cleanText leaves out.
func escapeXML(text string) string {
	var sb strings.Builder
	for _, r := range cleanText(text) {
		switch r {
		case '&':
			sb.WriteString("&amp;")
		case '<':
			sb.WriteString("&lt;")
		case '>':
			sb.WriteString("&gt;")
		case '\r':
			// An XML reader turns the character itself into a line feed, and
			// the metadata did not say what the information dictionary says,
			// which PDF/A refused (review of 30 October 2026, B9)
			sb.WriteString("&#13;")
		default:
			sb.WriteRune(r)
		}
	}
	return sb.String()
}

// cleanText returns the text without what XML does not allow: invalid UTF-8,
// the control characters other than tab, line feed and carriage return,
// U+FFFE and U+FFFF, which would make the metadata unreadable. The title and
// the other properties of the document are cleaned when they are set, so
// that the information dictionary says what the metadata says, as PDF/A asks.
func cleanText(text string) string {
	var sb strings.Builder
	for i, r := range text {
		switch {
		case r == utf8.RuneError && strings.HasPrefix(text[i:], "\xef\xbf\xbd") == false:
			// Invalid UTF-8
		case r == '\t' || r == '\n' || r == '\r' || (r >= 0x20 && r != 0xFFFE && r != 0xFFFF):
			sb.WriteRune(r)
		}
	}
	return sb.String()
}

func (pdf *PDF) addOutputIntentObject() int {
	profile := iccBlackScaledProfile
	if pdf.encryption != nil {
		profile = pdf.encryption.encrypt(profile)
	}

	pdf.newObj()
	pdf.appendByteArray(token.BeginDictionary)
	pdf.appendString("/N 3\n")

	pdf.appendByteArray(token.Length)
	pdf.appendInteger(len(profile))
	pdf.appendByte(token.Newline)

	pdf.appendString("/Filter /FlateDecode\n")
	pdf.appendByteArray(token.EndDictionary)
	pdf.appendByteArray(token.Stream)
	pdf.appendByteArray(profile)
	pdf.appendByteArray(token.EndStream)
	pdf.endObj()

	identifierBytes := []byte("sRGB IEC61966-2.1")
	if pdf.encryption != nil {
		identifierBytes = pdf.encryption.encrypt(identifierBytes)
	}
	// OutputIntent object
	pdf.newObj()
	pdf.appendByteArray(token.BeginDictionary)
	pdf.appendString("/Type /OutputIntent\n")
	pdf.appendString("/S /GTS_PDFA1\n")

	pdf.appendString("/OutputCondition <")
	pdf.appendString(hex.EncodeToString(identifierBytes))
	pdf.appendString(">\n")

	pdf.appendString("/OutputConditionIdentifier <")
	pdf.appendString(hex.EncodeToString(identifierBytes))
	pdf.appendString(">\n")

	pdf.appendString("/Info <")
	pdf.appendString(hex.EncodeToString(identifierBytes))
	pdf.appendString(">\n")

	pdf.appendString("/DestOutputProfile ")
	pdf.appendInteger(pdf.getObjNumber() - 1)
	pdf.appendByteArray(token.ObjRef)
	pdf.appendByteArray(token.EndDictionary)
	pdf.endObj()

	return pdf.getObjNumber()
}

// appendImportedEntries writes the "/Name number 0 R" entries collected from a
// PDF that was read.
func (pdf *PDF) appendImportedEntries(tokens []string) {
	for _, token1 := range tokens {
		pdf.appendString(token1)
		if token1 == "R" {
			pdf.appendString("\n")
		} else {
			pdf.appendString(" ")
		}
	}
}

// checkPDFA1Size records the misuse of an array of more than 8191 entries, or
// a dictionary of more than 4095, in a document of PDF/A-1, which limits them
// so: veraPDF refused 4,100 tagged pages, 8,200 pages and 4,100 images
// (review of 12 October 2026, W1).
func (pdf *PDF) checkPDFA1Size(count, limit int, what string) {
	if pdf.isPDFA1() && count > limit {
		kind := "an array"
		if limit == maxPDFA1DictEntries {
			kind = "a dictionary"
		}
		pdf.fail("PDF/A-1 limits " + kind + " to " + strconv.Itoa(limit) + " entries, and " + what +
			" has " + strconv.Itoa(count) + ": make the document PDF/A-2 or PDF/A-3.")
	}
}

// The most entries of an array and of a dictionary of PDF/A-1, and the most
// objects of a document of PDF/A.
const (
	maxPDFA1ArrayEntries = 8191
	maxPDFA1DictEntries  = 4095
	maxPDFAObjects       = 8388607
)

func (pdf *PDF) addResourcesObject() int {
	pdf.newObj()
	pdf.appendByteArray(token.BeginDictionary)
	pdf.checkPDFA1Size(len(pdf.fonts)+len(pdf.importedFontNames), maxPDFA1DictEntries, "the /Font resources")
	pdf.checkPDFA1Size(len(pdf.images)+len(pdf.stamps)+len(pdf.formNumbers)+len(pdf.importedXObjectNames),
		maxPDFA1DictEntries, "the /XObject resources")
	pdf.checkPDFA1Size(len(pdf.states)+len(pdf.softMasks)+len(pdf.importedExtGStateNames), maxPDFA1DictEntries,
		"the /ExtGState resources")
	pdf.checkPDFA1Size(len(pdf.shadings), maxPDFA1DictEntries, "the /Shading resources")
	if len(pdf.fonts) > 0 || len(pdf.importedFonts) > 0 {
		pdf.appendString("/Font\n")
		pdf.appendByteArray(token.BeginDictionary)
		pdf.appendImportedEntries(pdf.importedFonts)
		named := make(map[int]bool)
		for _, font := range pdf.fonts {
			if font.outlinesOnly() {
				continue // Not written: DrawGlyphs alone drew with it, as outlines
			}
			if named[font.objNumber] {
				continue // Fonts of one face share one object, named once
			}
			named[font.objNumber] = true
			pdf.appendString("/F")
			pdf.appendInteger(font.objNumber)
			pdf.appendString(" ")
			pdf.appendInteger(font.objNumber)
			pdf.appendString(" 0 R\n")
		}
		pdf.appendByteArray(token.EndDictionary)
	}
	if len(pdf.images) > 0 || len(pdf.stamps) > 0 || len(pdf.formNumbers) > 0 || len(pdf.importedXObjects) > 0 {
		pdf.appendString("/XObject\n")
		pdf.appendByteArray(token.BeginDictionary)
		pdf.appendImportedEntries(pdf.importedXObjects)
		for _, image := range pdf.images {
			pdf.appendString("/Im")
			pdf.appendInteger(image.objNumber)
			pdf.appendString(" ")
			pdf.appendInteger(image.objNumber)
			pdf.appendString(" 0 R\n")
		}
		for _, stamp := range pdf.stamps {
			pdf.appendString("/Fm")
			pdf.appendInteger(stamp.objNumber)
			pdf.appendString(" ")
			pdf.appendInteger(stamp.objNumber)
			pdf.appendString(" 0 R\n")
		}
		for _, number := range pdf.formNumbers {
			pdf.appendString("/Fm")
			pdf.appendInteger(number)
			pdf.appendString(" ")
			pdf.appendInteger(number)
			pdf.appendString(" 0 R\n")
		}
		pdf.appendByteArray(token.EndDictionary)
	}
	if len(pdf.groups) > 0 {
		pdf.appendString("/Properties\n")
		pdf.appendByteArray(token.BeginDictionary)
		for i, ocg := range pdf.groups {
			pdf.appendString("/OC")
			pdf.appendInteger(i + 1)
			pdf.appendString(" ")
			pdf.appendInteger(ocg.objNumber)
			pdf.appendString(" 0 R\n")
		}
		pdf.appendByteArray(token.EndDictionary)
	}
	// The graphics states of a PDF that was read and those of the pages go in
	// the same dictionary.
	if len(pdf.states) > 0 || len(pdf.softMasks) > 0 || len(pdf.importedExtGStates) > 0 {
		pdf.appendString("/ExtGState <<\n")
		pdf.appendImportedEntries(pdf.importedExtGStates)
		keys := make([]string, 0, len(pdf.states))
		for key := range pdf.states {
			keys = append(keys, key)
		}
		sort.Slice(keys, func(i, j int) bool {
			return pdf.states[keys[i]] < pdf.states[keys[j]]
		})
		for _, key := range keys {
			pdf.appendString("/GS")
			pdf.appendInteger(pdf.states[key])
			pdf.appendString(" <<")
			pdf.appendString(key)
			pdf.appendByteArray(token.EndDictionary)
		}
		// The fades, each an object of its own, as its mask refers to an object
		masks := make([]int, 0, len(pdf.softMasks))
		for _, number := range pdf.softMasks {
			masks = append(masks, number)
		}
		sort.Ints(masks)
		for _, number := range masks {
			pdf.appendString("/SM")
			pdf.appendInteger(number)
			pdf.appendString(" ")
			pdf.appendInteger(number)
			pdf.appendString(" 0 R\n")
		}
		pdf.appendByteArray(token.EndDictionary)
	}
	if len(pdf.shadings) > 0 {
		pdf.appendString("/Shading <<\n")
		keys := make([]string, 0, len(pdf.shadings))
		for key := range pdf.shadings {
			keys = append(keys, key)
		}
		sort.Slice(keys, func(i, j int) bool {
			return pdf.shadings[keys[i]] < pdf.shadings[keys[j]]
		})
		for _, key := range keys {
			pdf.appendString("/Sh")
			pdf.appendInteger(pdf.shadings[key])
			pdf.appendString(" << ")
			pdf.appendString(key)
			pdf.appendString(" >>\n")
		}
		pdf.appendByteArray(token.EndDictionary)
	}
	pdf.appendByteArray(token.EndDictionary)
	pdf.endObj()
	return pdf.getObjNumber()
}

func (pdf *PDF) addPagesObject() {
	pdf.setObjOffset(pdf.pagesObjNumber, pdf.byteCount)
	pdf.appendInteger(pdf.pagesObjNumber)
	pdf.appendString(" 0 obj\n")
	pdf.appendByteArray(token.BeginDictionary)
	pdf.appendString("/Type /Pages\n")
	pdf.checkPDFA1Size(len(pdf.pages), maxPDFA1ArrayEntries, "the page tree")
	pdf.appendString("/Kids [\n")
	for _, page := range pdf.pages {
		pdf.appendInteger(page.objNumber)
		pdf.appendString(" 0 R\n")
	}
	pdf.appendString("]\n")
	pdf.appendString("/Count ")
	pdf.appendInteger(len(pdf.pages))
	pdf.appendByte('\n')
	pdf.appendByteArray(token.EndDictionary)
	pdf.endObj()
}

func (pdf *PDF) addStructTreeRootObject() int {
	pdf.setObjOffset(pdf.structTreeRootNumber, pdf.byteCount)
	pdf.appendInteger(pdf.structTreeRootNumber)
	pdf.appendString(" 0 obj\n")
	pdf.appendByteArray(token.BeginDictionary)
	pdf.appendString("/Type /StructTreeRoot\n")
	pdf.appendString("/ParentTree ")
	pdf.appendInteger(pdf.parentTreeNumber)
	pdf.appendString(" 0 R\n")
	pdf.appendString("/K [\n")
	pdf.appendInteger(pdf.documentElementNumber)
	pdf.appendString(" 0 R\n")
	pdf.appendString("]\n")
	// The types of PDF 2.0 that the document uses, which PDF 1.7 does not
	// have, are mapped to the standard types that PDF/UA-1 knows.
	if len(pdf.roles) > 0 {
		pdf.appendString("/RoleMap <<")
		for _, role := range pdf.roleMapOfCompliance() {
			if pdf.roles[role[0]] {
				pdf.appendString(" /")
				pdf.appendString(role[0])
				pdf.appendString(" /")
				pdf.appendString(role[1])
			}
		}
		pdf.appendString(" >>\n")
	}
	pdf.appendByteArray(token.EndDictionary)
	pdf.endObj()
	return pdf.structTreeRootNumber
}

// roleMap maps the structure types of PDF 2.0 that PDFjet writes to the
// standard types of PDF 1.7, in the order the role map lists them.
var roleMap = [][2]string{
	{string(structelem.Title), string(structelem.P)},
	{string(structelem.Em), string(structelem.Span)},
	{string(structelem.Strong), string(structelem.Span)},
}

// roleMapOfPDFA1 adds the types that PDF 1.5 brought, which PDF/A-1, of PDF
// 1.4, does not know: an annotation's element is mapped to a Span, which its
// reference to the annotation stays in (veraPDF, PDF/A-1 6.8.3.4).
var roleMapOfPDFA1 = append(append([][2]string{}, roleMap...),
	[2]string{string(structelem.Annot), string(structelem.Span)})

// roleMapOfCompliance returns the role map of the document's compliance.
func (pdf *PDF) roleMapOfCompliance() [][2]string {
	if pdf.compliance == compliance.PDF_A_1A || pdf.compliance == compliance.PDF_A_1B {
		return roleMapOfPDFA1
	}
	return roleMap
}

func (pdf *PDF) addStructDocumentObject(parent int) int {
	pdf.setObjOffset(pdf.documentElementNumber, pdf.byteCount)
	pdf.appendInteger(pdf.documentElementNumber)
	pdf.appendString(" 0 obj\n")
	pdf.appendByteArray(token.BeginDictionary)
	pdf.appendString("/Type /StructElem\n")
	pdf.appendString("/S /Document\n")
	pdf.appendString("/P ")
	pdf.appendInteger(parent)
	pdf.appendByteArray(token.ObjRef)
	pdf.checkPDFA1Size(len(pdf.documentKids), maxPDFA1ArrayEntries, "the Document element")
	pdf.appendString("/K [\n")
	for _, number := range pdf.documentKids {
		pdf.appendInteger(number)
		pdf.appendByteArray(token.ObjRef)
	}
	pdf.appendString("]\n")
	pdf.appendByteArray(token.EndDictionary)
	pdf.endObj()
	return pdf.documentElementNumber
}

// reserveStructTreeNumbers reserves the numbers of the structure tree root,
// the parent tree and the Document element, which the elements written with
// their pages refer to before the three are written.
func (pdf *PDF) reserveStructTreeNumbers() {
	if pdf.structTreeRootNumber == 0 {
		pdf.structTreeRootNumber = pdf.reserveObjNumber()
		pdf.parentTreeNumber = pdf.reserveObjNumber()
		pdf.documentElementNumber = pdf.reserveObjNumber()
	}
}

// addStructElementObject writes one structure element, under the number it was
// given when it was made.
func (pdf *PDF) addStructElementObject(element *structElement) {
	{
		pdf.beginPackedObj(element.objNumber)
		for _, role := range pdf.roleMapOfCompliance() {
			if element.structure == role[0] {
				if pdf.roles == nil {
					pdf.roles = make(map[string]bool)
				}
				pdf.roles[role[0]] = true
			}
		}
		// /Type /StructElem is optional, and left out: 18 bytes of each
		// element, a tenth of a large tagged table (7 December 2026)
		pdf.appendString("<</S /")
		pdf.appendString(element.structure)
		pdf.appendString("\n/P ")
		if element.parent != nil {
			pdf.appendInteger(element.parent.objNumber)
		} else {
			pdf.appendInteger(pdf.documentElementNumber)
		}
		pdf.appendString(" 0 R /Pg ")
		pdf.appendInteger(element.pageObjNumber)
		pdf.appendString(" 0 R\n")
		pdf.checkPDFA1Size(max(len(element.kids)+1, len(element.mcids)), maxPDFA1ArrayEntries,
			"a "+element.structure+" element")

		if element.annotation != nil {
			// A link: the marked content of its text, or the elements it
			// holds, like the Figure of an image, then its annotation
			pdf.appendString("/K [")
			if element.mcid >= 0 {
				pdf.appendInteger(element.mcid)
				pdf.appendString(" ")
			}
			for _, kid := range element.kids {
				pdf.appendInteger(kid)
				pdf.appendString(" 0 R ")
			}
			pdf.appendString("<</Type /OBJR /Obj ")
			pdf.appendInteger(element.annotation.objNumber)
			pdf.appendString(" 0 R>>]\n")
		} else if element.mcid >= 0 {
			pdf.appendString("/K ")
			pdf.appendInteger(element.mcid)
			pdf.appendString("\n")
		} else if len(element.mcids) > 0 {
			// The marked contents of a paragraph drawn word by word, and the
			// Link elements of its words that are links
			pdf.appendString("/K [")
			listed := make(map[int]bool)
			for i, mcid := range element.mcids {
				if i > 0 {
					pdf.appendString(" ")
				}
				if mcid < 0 {
					pdf.appendInteger(-mcid)
					pdf.appendString(" 0 R")
					listed[-mcid] = true
				} else {
					pdf.appendInteger(mcid)
				}
			}
			// The kids not drawn among them follow, like the P of a table
			// cell's text on the next page, which were left out of the tree
			for _, kid := range element.kids {
				if !listed[kid] {
					pdf.appendString(" ")
					pdf.appendInteger(kid)
					pdf.appendString(" 0 R")
				}
			}
			pdf.appendString("]\n")
		} else if len(element.kids) > 0 {
			pdf.appendString("/K [")
			for _, kid := range element.kids {
				pdf.appendInteger(kid)
				pdf.appendString(" 0 R ")
			}
			pdf.appendString("]\n")
		}

		attributes := element.attributes
		if placedAsBlock(element) {
			attributes = withPlacementBlock(attributes)
		}
		if attributes != "" {
			pdf.appendString("/A ")
			pdf.appendString(attributes)
			pdf.appendString("\n")
		}

		// The actual text is written only with an alternate description, since
		// a text block and a text box pass the text they draw as the actual
		// text without one.
		hasAltDescription := element.altDescription != ""
		hasActualText := hasAltDescription && element.actualText != ""
		language := element.language
		if language == "" && hasAltDescription {
			language = pdf.language
		}

		if language != "" {
			languageBytes := []byte(language)
			if pdf.encryption != nil {
				languageBytes = pdf.encryption.encrypt(languageBytes)
			}
			pdf.appendString("/Lang <")
			pdf.appendString(hex.EncodeToString(languageBytes))
			pdf.appendString(">\n")
		}

		if hasActualText {
			pdf.appendString("/ActualText ")
			pdf.appendTextString(element.actualText)
			pdf.appendString("\n")
		}

		if hasAltDescription {
			pdf.appendString("/Alt ")
			pdf.appendTextString(element.altDescription)
			pdf.appendString("\n")
		}

		pdf.appendString(">>\n")
		pdf.endPackedObj()
	}
}

func (pdf *PDF) addNumsParentTree() {
	pdf.setObjOffset(pdf.parentTreeNumber, pdf.byteCount)
	pdf.appendInteger(pdf.parentTreeNumber)
	pdf.appendString(" 0 obj\n")
	pdf.appendString("<<\n")
	annotations := 0
	for _, element := range pdf.annotElements {
		if element.annotation != nil {
			annotations++
		}
	}
	pdf.checkPDFA1Size(2*(len(pdf.pages)+annotations), maxPDFA1ArrayEntries, "the parent tree")
	pdf.appendString("/Nums [\n")
	// The keys must be listed in increasing order, so the page entries - whose
	// keys are the /StructParents values 0 .. len(pdf.pages)-1 - come first.
	// Each value is the array of struct elements of that page, indexed by the
	// MCID they were marked with.
	for i, page := range pdf.pages {
		pdf.appendInteger(i)
		pdf.checkPDFA1Size(len(page.mcidNumbers), maxPDFA1ArrayEntries, "the marked content of a page")
		pdf.appendString(" [")
		for _, number := range page.mcidNumbers {
			pdf.appendString(" ")
			pdf.appendInteger(number)
			pdf.appendString(" 0 R")
		}
		pdf.appendString("]\n")
		page.mcidNumbers = nil
	}
	// The annotations follow, keyed by the /StructParent values handed out by
	// addAnnotDictionaries, which continue where the pages left off.
	structParent := len(pdf.pages)
	for _, element := range pdf.annotElements {
		if element.annotation != nil {
			pdf.appendInteger(structParent)
			structParent++
			pdf.appendString(" ")
			pdf.appendInteger(element.objNumber)
			pdf.appendString(" 0 R\n")
		}
	}
	pdf.appendString("]\n")
	pdf.appendString(">>\n")
	pdf.endObj()
}

// addInfoObject adds the document information dictionary, which readers like
// pdfinfo show. It says what the XMP metadata of PDF/A and PDF/UA documents says.
func (pdf *PDF) addInfoObject() int {
	pdf.newObj()
	pdf.appendString("<<\n")
	pdf.appendInfoText("/Title", pdf.title)
	pdf.appendInfoText("/Author", pdf.author)
	pdf.appendInfoText("/Subject", pdf.subject)
	pdf.appendInfoText("/Keywords", pdf.keywords)
	pdf.appendInfoText("/Creator", pdf.creator)
	pdf.appendReadInfo("/Title", pdf.title)
	pdf.appendReadInfo("/Author", pdf.author)
	pdf.appendReadInfo("/Subject", pdf.subject)
	pdf.appendReadInfo("/Keywords", pdf.keywords)
	pdf.appendReadInfo("/Creator", pdf.creator)
	pdf.appendInfoText("/Producer", pdf.producer)
	pdf.appendInfoString("/CreationDate", []byte(pdf.getDate()))
	pdf.appendString(">>\n")
	pdf.endObj()
	return pdf.getObjNumber()
}

// getDate returns the moment the document was made, as a date string of PDF:
// the XMP creation date 2026-01-31T12:00:00Z is D:20260131120000Z.
func (pdf *PDF) getDate() string {
	return "D:" + strings.NewReplacer("-", "", "T", "", ":", "").Replace(pdf.createDate)
}

// appendReadInfo appends the entry of the information dictionary of the PDF
// whose objects were added, as it was read, when this document does not set it
// and its value is a string.
func (pdf *PDF) appendReadInfo(key, text string) {
	if text != "" || pdf.readInfo == nil {
		return
	}
	i := dictEntryIndex(pdf.readInfo, key)
	if i == -1 || i+1 >= len(pdf.readInfo) {
		return
	}
	value := pdf.readInfo[i+1]
	if strings.HasPrefix(value, "(") || (strings.HasPrefix(value, "<") && value != "<<") {
		pdf.appendString(key)
		pdf.appendString(" ")
		pdf.appendString(value)
		pdf.appendString("\n")
	}
}

// appendInfoText appends an entry of the information dictionary with the text,
// unless the text is empty.
func (pdf *PDF) appendInfoText(key, text string) {
	if text == "" {
		return
	}
	pdf.appendString(key)
	pdf.appendString(" ")
	pdf.appendTextString(text)
	pdf.appendString("\n")
}

// appendTextString appends a text string, like a bookmark title or an alternate
// description: UTF-16BE with a byte order mark in hexadecimal, encrypted if the
// document is encrypted. A text string without the mark is in PDFDocEncoding,
// so UTF-8 bytes would show as two or three wrong characters each.
func (pdf *PDF) appendTextString(text string) {
	bytes := []byte{0xFE, 0xFF}
	for _, unit := range utf16.Encode([]rune(text)) {
		bytes = append(bytes, byte(unit>>8), byte(unit))
	}
	if pdf.encryption != nil {
		bytes = pdf.encryption.encrypt(bytes)
	}
	pdf.appendString("<")
	pdf.appendString(hex.EncodeToString(bytes))
	pdf.appendString(">")
}

// appendInfoString appends an entry of the information dictionary with the
// bytes of a string, encrypted if the document is encrypted.
func (pdf *PDF) appendInfoString(key string, bytes []byte) {
	pdf.appendString(key)
	pdf.appendString(" ")
	pdf.appendByteString(bytes)
	pdf.appendString("\n")
}

// appendByteString appends a string of bytes, like a date, in hexadecimal,
// encrypted if the document is encrypted.
func (pdf *PDF) appendByteString(bytes []byte) {
	if pdf.encryption != nil {
		bytes = pdf.encryption.encrypt(bytes)
	}
	pdf.appendString("<")
	pdf.appendString(hex.EncodeToString(bytes))
	pdf.appendString(">")
}

// appendLiteralString appends a string of letters, which needs no escapes, as
// (Adobe), or encrypted in hexadecimal if the document is encrypted: written
// as it is, a reader decrypted it to bytes of no meaning (review of 11
// October 2026, #19 and #20).
func (pdf *PDF) appendLiteralString(text string) {
	if pdf.encryption != nil {
		pdf.appendByteString([]byte(text))
		return
	}
	pdf.appendString("(")
	pdf.appendString(text)
	pdf.appendString(")")
}

func (pdf *PDF) addRootObject(structTreeRootObjNumber, outlineDictNumber int) int {
	// Add the root object
	pdf.newObj()
	pdf.appendString("<<\n")
	pdf.appendString("/Type /Catalog\n")

	if pdf.compliance != compliance.PDF_1_7 || pdf.languageSet {
		languageBytes := []byte(pdf.language)
		if pdf.encryption != nil {
			languageBytes = pdf.encryption.encrypt(languageBytes)
		}

		pdf.appendString("/Lang <")
		pdf.appendString(hex.EncodeToString(languageBytes))
		pdf.appendString(">\n")
	}

	if pdf.compliance != compliance.PDF_1_7 {
		// Only a tagged document has a structure tree: a PDF/A of level B
		// that said it was marked would say its content is tagged, which it
		// is not.
		if pdf.isTagged() {
			pdf.appendString("/StructTreeRoot ")
			pdf.appendInteger(structTreeRootObjNumber)
			pdf.appendString(" 0 R\n")

			pdf.appendString("/MarkInfo <</Marked true>>\n")
		}
		pdf.appendString("/ViewerPreferences <</DisplayDocTitle true>>\n")
	}

	if pdf.pageLayout != "" {
		pdf.appendString("/PageLayout /")
		pdf.appendString(string(pdf.pageLayout))
		pdf.appendString("\n")
	}

	if pdf.pageMode != "" {
		pdf.appendString("/PageMode /")
		pdf.appendString(string(pdf.pageMode))
		pdf.appendString("\n")
	}

	pdf.addOCProperties()

	pdf.appendString("/Pages ")
	pdf.appendInteger(pdf.pagesObjNumber)
	pdf.appendString(" 0 R\n")

	if len(pdf.acroForm) > 0 {
		pdf.appendString("/AcroForm ")
		pdf.appendTokens(pdf.acroForm)
		pdf.appendString("\n")
	}

	pdf.addAssociatedFiles()

	if pdf.compliance != compliance.PDF_1_7 {
		pdf.appendString("/Metadata ")
		pdf.appendInteger(pdf.metadataObjNumber)
		pdf.appendString(" 0 R\n")

		pdf.appendString("/OutputIntents [")
		pdf.appendInteger(pdf.outputIntentObjNumber)
		pdf.appendString(" 0 R]\n")
	}

	if outlineDictNumber > 0 {
		pdf.appendString("/Outlines ")
		pdf.appendInteger(outlineDictNumber)
		pdf.appendString(" 0 R\n")
	}

	pdf.appendString(">>\n")
	pdf.endObj()
	return pdf.getObjNumber()
}

// addAssociatedFiles writes the files the document carries: /AF says which
// they are and how each of them relates to the document, and the name tree of
// /EmbeddedFiles is where a reader of the document looks for a file by its name.
func (pdf *PDF) addAssociatedFiles() {
	if len(pdf.associatedFiles) == 0 {
		return
	}
	pdf.appendString("/AF [")
	for i, file := range pdf.associatedFiles {
		if i > 0 {
			pdf.appendByte(token.Space)
		}
		pdf.appendInteger(file.objNumber)
		pdf.appendString(" 0 R")
	}
	pdf.appendString("]\n")

	// The names of a name tree are in order, which here means the order of
	// the characters of the names. The tree is one node, as a document
	// carries few files.
	sorted := slices.Clone(pdf.associatedFiles)
	slices.SortStableFunc(sorted, func(file1, file2 *EmbeddedFile) int {
		return compareUTF16(file1.fileName, file2.fileName)
	})
	pdf.appendString("/Names <</EmbeddedFiles <</Names [")
	for _, file := range sorted {
		pdf.appendTextString(file.fileName)
		pdf.appendByte(token.Space)
		pdf.appendInteger(file.objNumber)
		pdf.appendString(" 0 R")
	}
	pdf.appendString("]>>>>\n")
}

// compareUTF16 compares the two strings by their UTF-16 code units, as the
// other ports compare them, so that the names of the name tree are in the
// same order in every port. Go compares strings by their UTF-8 bytes, which
// puts a name whose character is outside the basic plane after one whose
// character is U+E000 or above, where UTF-16 puts it before.
func compareUTF16(text1, text2 string) int {
	units1 := utf16.Encode([]rune(text1))
	units2 := utf16.Encode([]rune(text2))
	for i := 0; i < len(units1) && i < len(units2); i++ {
		if units1[i] != units2[i] {
			return int(units1[i]) - int(units2[i])
		}
	}
	return len(units1) - len(units2)
}

func (pdf *PDF) addPageBox(boxName string, page *Page, rect []float32) {
	pdf.appendString("/")
	pdf.appendString(boxName)
	pdf.appendString(" [")
	pdf.appendFloat32(rect[0])
	pdf.appendString(" ")
	pdf.appendFloat32(page.height - rect[3])
	pdf.appendString(" ")
	pdf.appendFloat32(rect[2])
	pdf.appendString(" ")
	pdf.appendFloat32(page.height - rect[1])
	pdf.appendString("]\n")
}

// setDestinationObjNumbers gives every destination the object number of the
// page it is on, which the page was given when it was added. The names the
// document gives its destinations come first, and a bookmark's, dest#1 and
// on, that one of them has is named again: the link to dest#1 the document
// made went to the bookmark (review of 12 October 2026, F7).
func (pdf *PDF) setDestinationObjNumbers() {
	var bookmarks []*Destination
	for _, page := range pdf.pages {
		for _, destination := range page.destinations {
			destination.pageObjNumber = page.objNumber
			if destination.bookmark {
				bookmarks = append(bookmarks, destination)
			} else if pdf.destinations[destination.name] == nil {
				// The first of a name: the parts of a text line wrapped by a
				// TextFrame or a TextColumn all have its destination
				pdf.destinations[destination.name] = destination
			}
		}
	}
	taken := make(map[string]bool, len(bookmarks))
	for _, destination := range bookmarks {
		taken[destination.name] = true
	}
	next := len(bookmarks)
	for _, destination := range bookmarks {
		for pdf.destinations[destination.name] != nil {
			next++
			if name := "dest#" + strconv.Itoa(next); !taken[name] {
				destination.name = name
				taken[name] = true
			}
		}
		pdf.destinations[destination.name] = destination
	}
}

func (pdf *PDF) addAllPages(resObjNumber int) {
	pdf.setDestinationObjNumbers()
	pdf.addAnnotDictionaries()

	// Calculate the object number of the Pages object, which comes after the
	// objects of the pages drawn with PDFjet.
	pdf.pagesObjNumber = pdf.reserveObjNumber()

	for i, page := range pdf.pages {
		if page.mergedDict != nil {
			dict := setDictEntry(append([]string(nil), page.mergedDict...),
				"/Parent", []string{strconv.Itoa(pdf.pagesObjNumber), "0", "R"})
			pdf.setObjOffset(page.objNumber, pdf.byteCount)
			pdf.appendInteger(page.objNumber)
			pdf.appendString(" 0 obj\n")
			pdf.appendTokens(dict)
			pdf.appendString("\n")
			pdf.appendString("endobj\n")
			continue
		}
		// Page object, under the number it was given when it was added.
		pdf.setObjOffset(page.objNumber, pdf.byteCount)
		pdf.appendInteger(page.objNumber)
		pdf.appendString(" 0 obj\n")
		pdf.appendString("<<\n")
		pdf.appendString("/Type /Page\n")
		pdf.appendString("/Parent ")
		pdf.appendInteger(pdf.pagesObjNumber)
		pdf.appendString(" 0 R\n")
		pdf.appendString("/MediaBox [0 0 ")
		pdf.appendFloat32(page.width)
		pdf.appendString(" ")
		pdf.appendFloat32(page.height)
		pdf.appendString("]\n")

		if page.rotateDegrees != 0.0 {
			pdf.appendString("/Rotate ")
			pdf.appendFloat32(page.rotateDegrees)
			pdf.appendString("\n")
		}

		if page.cropBox != nil {
			pdf.addPageBox("CropBox", page, page.cropBox)
		}
		if page.bleedBox != nil {
			pdf.addPageBox("BleedBox", page, page.bleedBox)
		}
		if page.trimBox != nil {
			pdf.addPageBox("TrimBox", page, page.trimBox)
		}
		if page.artBox != nil {
			pdf.addPageBox("ArtBox", page, page.artBox)
		}

		pdf.appendString("/Resources ")
		pdf.appendInteger(resObjNumber)
		pdf.appendString(" 0 R\n")

		pdf.appendString("/Contents [ ")
		for _, n := range page.contents {
			pdf.appendInteger(n)
			pdf.appendString(" 0 R ")
		}
		pdf.appendString("]\n")

		if len(page.annots) > 0 {
			pdf.appendString("/Annots [ ")
			for _, annot := range page.annots {
				pdf.appendInteger(annot.objNumber)
				pdf.appendString(" 0 R ")
			}
			pdf.appendString("]\n")
		}

		if pdf.isTagged() {
			pdf.appendString("/Tabs /S\n")
			pdf.appendString("/StructParents ")
			pdf.appendInteger(i)
			pdf.appendString("\n")
		}

		pdf.appendString(">>\n")
		pdf.endObj()
	}
}

func (pdf *PDF) addPageContent(page *Page) {
	page.checkBalanced()
	page.written = true
	if pdf.contentStreamsCompression {
		buf := page.buf
		page.buf = nil // Release the page content memory!
		pdf.addCompressedStream(buf)
		page.contents = append(page.contents, pdf.getObjNumber())
	} else { // No compression. Used for diagnostics
		buf := page.buf
		if pdf.encryption != nil {
			buf = pdf.encryption.encrypt(buf)
		}
		page.buf = nil // Release the page content memory!

		pdf.newObj()
		pdf.appendString("<<\n")
		pdf.appendStreamBody(buf)
		page.contents = append(page.contents, pdf.getObjNumber())
	}
	pdf.addPageStructElements(page)
}

// addPageStructElements writes the structure elements of a page that is
// written, so that a document of many pages holds no more of them than the
// page it is drawing. What it keeps is the elements that are still open, the
// ones of an annotation, whose object is written when the document is
// completed, and the number of each element of the page by its marked
// content, which the parent tree is written from.
func (pdf *PDF) addPageStructElements(page *Page) {
	if !pdf.isTagged() || len(page.structures) == 0 {
		return
	}
	elements := page.structures
	kept := elements[:0]
	for _, element := range elements {
		setMcidNumber := func(mcid int) {
			if mcid < 0 {
				return
			}
			for len(page.mcidNumbers) <= mcid {
				page.mcidNumbers = append(page.mcidNumbers, 0)
			}
			page.mcidNumbers[mcid] = element.objNumber
		}
		// The element of an annotation alone has no marked content, its mcid
		// -1; the Link of a text has the marked content of the text too
		setMcidNumber(element.mcid)
		for _, mcid := range element.mcids {
			setMcidNumber(mcid)
		}
		if element.parent == nil {
			pdf.documentKids = append(pdf.documentKids, element.objNumber)
		}
		if element.annotation != nil {
			pdf.annotElements = append(pdf.annotElements, element)
		}
		if element.open || element.annotation != nil {
			kept = append(kept, element)
			continue
		}
		pdf.addStructElementObject(element)
	}
	// The elements that were written are let go of: the tail of the array
	// that is left over still points at them.
	for i := len(kept); i < len(elements); i++ {
		elements[i] = nil
	}
	// The elements still open are copied out, as the slice of them would keep
	// the page's whole array until Complete: 27% of the heap of a tagged
	// BigTable of a million rows (review of 12 October 2026, W2)
	page.structures = nil
	if len(kept) > 0 {
		page.structures = slices.Clone(kept)
	}
}

// addURIAction returns the action of a link to the URI, one object for every
// link to it, written before the first: each link carried the address itself,
// and twenty links to an address of 20,000 characters added about 800 KB.
func (pdf *PDF) addURIAction(uri string) int {
	if number, ok := pdf.uriActions[uri]; ok {
		return number
	}
	if pdf.uriActions == nil {
		pdf.uriActions = make(map[string]int)
	}
	bytes := []byte(uri)
	if pdf.encryption != nil {
		bytes = pdf.encryption.encrypt(bytes)
	}
	pdf.newObj()
	pdf.appendString("<<\n")
	pdf.appendString("/S /URI\n")
	pdf.appendString("/URI <")
	pdf.appendString(hex.EncodeToString(bytes))
	pdf.appendString(">\n")
	pdf.appendString(">>\n")
	pdf.endObj()
	pdf.uriActions[uri] = pdf.getObjNumber()
	return pdf.getObjNumber()
}

func (pdf *PDF) addAnnotationObject(annot *annotationObject, index int) int {
	// The rectangle of an annotation of vertices, a polygon, is the box of its
	// vertices, which are relative to its location; its second corner is not
	// set
	x1, y1, x2, y2 := annot.x1, annot.y1, annot.x2, annot.y2
	if len(annot.vertices) >= 2 {
		minX, maxX := annot.vertices[0], annot.vertices[0]
		minY, maxY := annot.vertices[1], annot.vertices[1]
		for i := 2; i+1 < len(annot.vertices); i += 2 {
			minX, maxX = min(minX, annot.vertices[i]), max(maxX, annot.vertices[i])
			minY, maxY = min(minY, annot.vertices[i+1]), max(maxY, annot.vertices[i+1])
		}
		x1, y1, x2, y2 = annot.x1+minX, annot.y1-maxY, annot.x1+maxX, annot.y1-minY
	}
	// The rectangle is written from its lower left corner to its upper right
	// one, as viewers expect: PDFium draws the icon of a note at its first y.
	x1, x2 = min(x1, x2), max(x1, x2)
	y1, y2 = min(y1, y2), max(y1, y2)

	// Every annotation but a link has an appearance of its own, which PDF/A
	// asks for, and without which each viewer draws it its own way, or not at
	// all: PDFium draws no polygon and no file attachment. It is written
	// before the annotation.
	appearance := 0
	if annot.annotationType != annotationLink {
		appearance = pdf.addAppearanceObject(annot, x1, y1, x2, y2)
	}
	uriAction := 0
	if annot.annotationType == annotationLink && annot.uri != "" {
		uriAction = pdf.addURIAction(annot.uri)
	}

	if annot.readNumber > 0 {
		pdf.setObjOffset(annot.readNumber, pdf.byteCount)
		pdf.appendInteger(annot.readNumber)
		pdf.appendString(" 0 obj\n")
		annot.objNumber = annot.readNumber
	} else {
		pdf.newObj()
		annot.objNumber = pdf.getObjNumber()
	}
	pdf.appendString("<<\n")
	pdf.appendString("/Type /Annot\n")
	pdf.appendString("/Subtype /")
	pdf.appendString(annot.annotationType)
	pdf.appendString("\n")
	pdf.appendString("/Rect [")
	pdf.appendFloat32(x1)
	pdf.appendString(" ")
	pdf.appendFloat32(y1)
	pdf.appendString(" ")
	pdf.appendFloat32(x2)
	pdf.appendString(" ")
	pdf.appendFloat32(y2)
	pdf.appendString("]\n")
	pdf.appendString("/Border [0 0 0]\n")
	// Every annotation is printed, as PDF/A asks.
	pdf.appendString("/F 4\n")
	if appearance > 0 {
		pdf.appendString("/AP <</N ")
		pdf.appendInteger(appearance)
		pdf.appendString(" 0 R>>\n")
	}

	if annot.annotationType == annotationFileAttachment {
		pdf.appendString("/FS ")
		pdf.appendString(strconv.Itoa(annot.fileAttachment.embeddedFile.objNumber))
		pdf.appendString(" 0 R\n")
		pdf.appendString("/Name /")
		pdf.appendString(annot.fileAttachment.icon)
		pdf.appendString("\n")

		pdf.appendTitleAndContents(annot.fileAttachment.title, annot.fileAttachment.contents)
	} else if annot.annotationType == annotationLink {
		// PDF/UA requires a link to carry an alternate description in its
		// Contents key.
		description := annot.contents
		if description == "" {
			description = annot.altDescription
		}
		if description == "" {
			description = annot.uri
		}
		if description == "" {
			description = annot.key
		}
		pdf.appendTitleAndContents("", description)
		if uriAction > 0 {
			pdf.appendString("/A ")
			pdf.appendInteger(uriAction)
			pdf.appendString(" 0 R\n")
		} else if annot.key != "" {
			destination := pdf.destinations[annot.key]
			if destination == nil {
				// A link to nowhere would do nothing when it is clicked.
				pdf.fail("The link goes to the destination " + annot.key +
					", which the document does not have.")
			} else {
				pdf.appendString("/Dest [")
				pdf.appendString(strconv.Itoa(destination.pageObjNumber))
				pdf.appendString(" 0 R /XYZ ")
				pdf.appendFloat32(destination.xPosition)
				pdf.appendString(" ")
				pdf.appendFloat32(destination.yPosition)
				pdf.appendString(" 0]\n")
			}
		}
	} else if annot.annotationType == annotationPolygon {
		pdf.appendString("/Vertices [ ")
		// Whole pairs only: an odd last value, which is no vertex, is left out,
		// as it is with a container and in the rectangle and the appearance.
		for i := 0; i+1 < len(annot.vertices); i += 2 {
			pdf.appendFloat32(annot.x1 + annot.vertices[i])
			pdf.appendString(" ")
			pdf.appendFloat32(annot.y1 - annot.vertices[i+1])
			pdf.appendString(" ")
		}
		pdf.appendString("]\n")

		pdf.appendFillAndOpacity(annot)
		pdf.appendTitleAndContents(annot.title, annot.contents)
	} else if annot.annotationType == annotationSquare ||
		annot.annotationType == annotationCircle {
		pdf.appendFillAndOpacity(annot)
		pdf.appendTitleAndContents(annot.title, annot.contents)
	} else if annot.annotationType == annotationText {
		pdf.appendString("/Name /Comment\n")

		pdf.appendTitleAndContents(annot.title, annot.contents)
	}

	if index != -1 {
		pdf.appendString("/StructParent ")
		pdf.appendInteger(index)
		pdf.appendString("\n")
		index++
	}
	pdf.appendString(">>\n")
	pdf.endObj()

	return index
}

// appendFillAndOpacity writes the fill color of a shape annotation and its
// opacity, which PDF/A-1, without transparency, does not have.
func (pdf *PDF) appendFillAndOpacity(annot *annotationObject) {
	pdf.appendString("/IC [")
	pdf.appendFloat32(annot.fillColor[0])
	pdf.appendString(" ")
	pdf.appendFloat32(annot.fillColor[1])
	pdf.appendString(" ")
	pdf.appendFloat32(annot.fillColor[2])
	pdf.appendString("]\n")
	if !pdf.isPDFA1() {
		pdf.appendString("/CA ")
		pdf.appendFloat32(annot.opacity)
		pdf.appendString("\n")
	}
}

// appendTitleAndContents writes the title and the text of an annotation,
// each when it has one.
func (pdf *PDF) appendTitleAndContents(title, contents string) {
	if title != "" {
		pdf.appendString("/T ")
		pdf.appendTextString(title)
		pdf.appendString("\n")
	}
	if contents != "" {
		pdf.appendString("/Contents ")
		pdf.appendTextString(contents)
		pdf.appendString("\n")
	}
}

// addAppearanceObject writes the appearance of an annotation that is not a
// link and returns its object number. It draws what a viewer draws for the
// annotation: the square, the circle or the polygon in its fill color, and a
// note or a file as its icon in a white box with a black frame. Its box is the
// rectangle of the annotation, from its lower left corner to its upper right
// one, in the coordinates of the page.
func (pdf *PDF) addAppearanceObject(annot *annotationObject, minX, minY, maxX, maxY float32) int {
	w, h := maxX-minX, maxY-minY
	var buf []byte
	number := func(value float32) {
		buf = fastfloat.Append(buf, value)
		buf = append(buf, ' ')
	}
	// A shape that is not opaque is drawn with its opacity, which a viewer
	// does not apply to an appearance of its own.
	transparent := false
	// PDF/A-1 has no transparency, so there the shape is drawn opaque.
	opacity := annot.opacity
	if pdf.isPDFA1() {
		opacity = 1
	}
	fill := func() {
		if opacity < 1 {
			transparent = true
			buf = append(buf, "/GS0 gs\n"...)
		}
		number(annot.fillColor[0])
		number(annot.fillColor[1])
		number(annot.fillColor[2])
		buf = append(buf, "rg\n"...)
	}
	switch annot.annotationType {
	case annotationSquare:
		fill()
		number(minX)
		number(minY)
		number(w)
		number(h)
		buf = append(buf, "re f\n"...)
	case annotationCircle:
		// Four Bezier curves, one for each quarter of the ellipse.
		const kappa = float32(0.55228475)
		rx, ry := float32(w/2), float32(h/2)
		cx, cy := minX+rx, minY+ry
		ox, oy := float32(rx*kappa), float32(ry*kappa)
		fill()
		number(cx + rx)
		number(cy)
		buf = append(buf, "m\n"...)
		for _, curve := range [][6]float32{
			{cx + rx, cy + oy, cx + ox, cy + ry, cx, cy + ry},
			{cx - ox, cy + ry, cx - rx, cy + oy, cx - rx, cy},
			{cx - rx, cy - oy, cx - ox, cy - ry, cx, cy - ry},
			{cx + ox, cy - ry, cx + rx, cy - oy, cx + rx, cy},
		} {
			for _, value := range curve {
				number(value)
			}
			buf = append(buf, "c\n"...)
		}
		buf = append(buf, "f\n"...)
	case annotationPolygon:
		fill()
		for i := 0; i+1 < len(annot.vertices); i += 2 {
			number(annot.x1 + annot.vertices[i])
			number(annot.y1 - annot.vertices[i+1])
			if i == 0 {
				buf = append(buf, "m\n"...)
			} else {
				buf = append(buf, "l\n"...)
			}
		}
		buf = append(buf, "h f\n"...)
	default:
		buf = append(buf, "1 g 0 G 0.5 w\n"...)
		number(minX + 0.25)
		number(minY + 0.25)
		number(w - 0.5)
		number(h - 0.5)
		buf = append(buf, "re B\n"...)
		// The icon, in a box of 1 by 1 scaled to the rectangle
		icon := noteIcon
		if annot.fileAttachment != nil {
			icon = pushPinIcon
			if annot.fileAttachment.icon == "Paperclip" {
				icon = paperclipIcon
			}
		}
		buf = append(buf, "q\n"...)
		number(w)
		buf = append(buf, "0 0 "...)
		number(h)
		number(minX)
		number(minY)
		buf = append(buf, "cm\n"...)
		buf = append(buf, icon...)
		buf = append(buf, "Q\n"...)
	}
	if pdf.encryption != nil {
		buf = pdf.encryption.encrypt(buf)
	}

	pdf.newObj()
	pdf.appendString("<<\n")
	pdf.appendString("/Type /XObject\n")
	pdf.appendString("/Subtype /Form\n")
	pdf.appendString("/BBox [")
	pdf.appendFloat32(minX)
	pdf.appendString(" ")
	pdf.appendFloat32(minY)
	pdf.appendString(" ")
	pdf.appendFloat32(maxX)
	pdf.appendString(" ")
	pdf.appendFloat32(maxY)
	pdf.appendString("]\n")
	if transparent {
		pdf.appendString("/Resources <</ExtGState <</GS0 <</CA ")
		pdf.appendFloat32(opacity)
		pdf.appendString(" /ca ")
		pdf.appendFloat32(opacity)
		pdf.appendString(">>>>>>\n")
	}
	pdf.appendStreamBody(buf)
	return pdf.getObjNumber()
}

func (pdf *PDF) addAnnotDictionaries() {
	index := len(pdf.pages)
	for _, element := range pdf.annotElements {
		if element.annotation != nil {
			index = pdf.addAnnotationObject(element.annotation, index)
			element.annotation.structParentWritten = true
		}
	}

	for _, page := range pdf.pages {
		for _, annot := range page.annots {
			// Skip the annotations that were already written above - writing
			// them twice would leave the page referencing a copy that has no
			// /StructParent key.
			if !annot.structParentWritten {
				pdf.addAnnotationObject(annot, -1)
			}
		}
	}
}

func (pdf *PDF) addOCProperties() {
	// The groups of the document, and those of pages that were read in their
	// objects, which AddObjects added
	groups := make([]ocgObject, 0, len(pdf.groups)+len(pdf.readGroups))
	for _, ocg := range pdf.groups {
		groups = append(groups, ocgObject{objNumber: ocg.objNumber, name: ocg.name, visible: ocg.visible})
	}
	groups = append(groups, pdf.readGroups...)
	if len(groups) > 0 {
		var list []ocgObject
		var buf strings.Builder
		for _, ocg := range groups {
			buf.WriteString(" ")
			buf.WriteString(strconv.Itoa(ocg.objNumber))
			buf.WriteString(" 0 R")
			list = append(list, ocg)
		}
		// The groups are in the order of their names, by the UTF-16 code
		// units as in every port, and those of the same name in the order
		// they were added.
		slices.SortStableFunc(list, func(ocg1, ocg2 ocgObject) int {
			return compareUTF16(ocg1.name, ocg2.name)
		})

		pdf.appendString("/OCProperties\n")
		pdf.appendString("<<\n")
		pdf.appendString("/OCGs [")
		pdf.appendString(buf.String())
		pdf.appendString(" ]\n")
		pdf.appendString("/D <<\n")

		// PDF/UA and PDF/A ask for the configuration to have a name and no
		// usage states, /AS, which say when a group is printed: a group set
		// not to print prints in such a document.
		if pdf.compliance == compliance.PDF_1_7 {
			pdf.appendString("/AS [\n")
			pdf.appendString("<< /Event /View /Category [/View] /OCGs [")
			pdf.appendString(buf.String())
			pdf.appendString(" ] >>\n")
			pdf.appendString("<< /Event /Print /Category [/Print] /OCGs [")
			pdf.appendString(buf.String())
			pdf.appendString(" ] >>\n")
			pdf.appendString("<< /Event /Export /Category [/Export] /OCGs [")
			pdf.appendString(buf.String())
			pdf.appendString(" ] >>\n")
			pdf.appendString("]\n")
		} else {
			pdf.appendString("/Name ")
			pdf.appendLiteralString("Default")
			pdf.appendString("\n")
		}

		// The groups hidden by default, for the viewers that read the
		// configuration and not the usage of each group
		var off strings.Builder
		for _, ocg := range groups {
			if !ocg.visible {
				off.WriteString(" ")
				off.WriteString(strconv.Itoa(ocg.objNumber))
				off.WriteString(" 0 R")
			}
		}
		if off.Len() > 0 {
			pdf.appendString("/OFF [")
			pdf.appendString(off.String())
			pdf.appendString(" ]\n")
		}

		pdf.appendString("/Order [")
		for _, ocg := range list {
			pdf.appendString(" ")
			pdf.appendInteger(ocg.objNumber)
			pdf.appendString(" 0 R ")
		}
		pdf.appendString("]\n")

		pdf.appendString(">>\n")
		pdf.appendString(">>\n")
	}
}

// AddPage adds page to the PDF.
func (pdf *PDF) AddPage(page *Page) {
	if page == nil {
		return
	}
	if pdf.completed {
		pdf.fail("The PDF was already completed.")
		return
	}
	if page.pdf != pdf {
		pdf.fail("The page belongs to another PDF.")
		return
	}
	if page.added {
		return // NewPage(pdf, size) adds it: adding it again changes nothing
	}
	if pdf.pagesObjNumber != 0 {
		// The page tree of the objects that AddObjects wrote does not list it.
		pdf.fail("A page cannot be added to a PDF that AddObjects added the objects of an existing PDF to.")
		return
	}
	page.added = true
	if page.objNumber == 0 {
		page.objNumber = pdf.reserveObjNumber()
	}
	// A page that was drawn before it was added has elements of its own.
	if pdf.isTagged() {
		page.setStructElementsPageObjNumber(page.objNumber)
	}
	pdf.pages = append(pdf.pages, page)
	if pdf.prevPage != nil {
		pdf.addPageContent(pdf.prevPage)
	}
	pdf.prevPage = page
}

// Merge adds all the pages of a document that was read with Read after the
// pages of this document, in their order. A PDF can merge several documents
// and draw pages of its own before, between and after them.
//
// The merged pages keep their content, resources, annotations and links. The
// parts of the read document that belong to the whole document are left out:
// its bookmarks, form fields, tagging, named destinations and optional content
// settings. The objects that the pages use are written at once, so the objects
// are not needed after the call.
//
// A PDF/UA or PDF/A document cannot merge pages, which were not made for its
// compliance, and Merge cannot be used with AddObjects: Merge records the
// mistake and returns it as an error.
func (pdf *PDF) Merge(objects []*PDFobj) error {
	if err := pdf.checkMerge(objects); err != nil {
		return err
	}
	pdf.mergePages(objects, pdf.GetPageObjects(objects))
	return nil
}

// MergePages adds the listed pages of a document that was read with Read after
// the pages of this document, in the order they are listed. A document is split
// by merging each part of it into a PDF of its own: the objects that Read
// returned can be merged into any number of PDFs.
//
// The merges of one Read's objects are made one after the other: Merge,
// MergePages and GetPageObjects fill in the objects as they read them, so a
// document split on several goroutines is read once on each.
//
// The pages are merged as Merge merges all of them, and a link to a page that
// is not merged leads nowhere. A page number that the document does not have,
// or one that is listed twice, is refused: MergePages records the mistake and
// returns it as an error.
func (pdf *PDF) MergePages(objects []*PDFobj, pageNumbers ...int) error {
	if err := pdf.checkMerge(objects); err != nil {
		return err
	}
	pageObjects := pdf.GetPageObjects(objects)
	listed := make([]*PDFobj, 0, len(pageNumbers))
	seen := make(map[int]bool)
	for _, number := range pageNumbers {
		if number < 1 || number > len(pageObjects) {
			return pdf.fail("The document has no page " + strconv.Itoa(number) + ".")
		}
		if seen[number] {
			return pdf.fail("Page " + strconv.Itoa(number) + " is listed twice.")
		}
		seen[number] = true
		listed = append(listed, pageObjects[number-1])
	}
	pdf.mergePages(objects, listed)
	return nil
}

// MergeExcept adds the pages of a document that was read with Read after the
// pages of this document, all but the listed ones: this is how pages are
// deleted from a PDF. To delete pages 2 and 5 of a document:
//
//	objects, err := pdf.Read(reader)
//	err = pdf.MergeExcept(objects, 2, 5)
//	pdf.Complete()
//
// MergePages(objects, 3, 1, 2) puts the pages in another order, and a page of
// this document made with NewPage(pdf, size) between two merges is a page
// inserted between them. The pages are merged as Merge merges all of them, and
// a link to a page that is left out leads nowhere. A page number that the
// document does not have is refused: MergeExcept records the mistake and
// returns it as an error.
func (pdf *PDF) MergeExcept(objects []*PDFobj, pageNumbers ...int) error {
	if err := pdf.checkMerge(objects); err != nil {
		return err
	}
	pageObjects := pdf.GetPageObjects(objects)
	left := make(map[int]bool)
	for _, number := range pageNumbers {
		if number < 1 || number > len(pageObjects) {
			return pdf.fail("The document has no page " + strconv.Itoa(number) + ".")
		}
		left[number] = true
	}
	listed := make([]*PDFobj, 0, len(pageObjects))
	for i, page := range pageObjects {
		if !left[i+1] {
			listed = append(listed, page)
		}
	}
	pdf.mergePages(objects, listed)
	return nil
}

// checkMerge refuses a merge that would break this document.
func (pdf *PDF) checkMerge(objects []*PDFobj) error {
	if pdf.completed {
		return pdf.fail("The PDF was already completed.")
	}
	if pdf.compliance != compliance.PDF_1_7 {
		return pdf.fail("Pages of an existing PDF cannot be merged into a PDF/UA or PDF/A document.")
	}
	if pdf.pagesObjNumber != 0 {
		return pdf.fail("Merge and AddObjects cannot be used on the same PDF.")
	}
	if pdf.getPagesObject(objects) == nil {
		return pdf.fail("The objects have no root /Pages object.")
	}
	return nil
}

// mergePages adds the pages, in their order, and every object that they use.
func (pdf *PDF) mergePages(objects []*PDFobj, pageObjects []*PDFobj) {
	// A font added to the objects, drawn on their pages, is filled in first,
	// as AddObjects does (the review of 9 October 2026: merged, it was lost)
	completeFontObjects(objects)
	mergedPages := make(map[int]bool)
	for _, page := range pageObjects {
		mergedPages[page.number] = true
	}

	// Each page and every object that it uses, found through the references,
	// gets a number of this document before anything is written, as the
	// objects refer to each other: a page to its annotations, and a link
	// annotation to the page it points at.
	numbers := make(map[int]int)
	values := make(map[int][]string)
	queue := make([]*PDFobj, 0)
	for _, page := range pageObjects {
		if _, ok := numbers[page.number]; !ok {
			numbers[page.number] = pdf.reserveObjNumber()
			queue = append(queue, page)
		}
	}
	nodes := make(pageTreeNodes)
	// A large /Resources that pages inherit from a node of the tree is an
	// object of its own here, written once, which each page refers to, as
	// the pages are no longer under the node: a number past those of the
	// objects stands for it until it gets one of this document.
	sharedNumbers := make(map[*PDFobj]int)
	shared := func(node *PDFobj, value []string) []string {
		number, ok := sharedNumbers[node]
		if !ok {
			number = len(objects) + 1 + len(sharedNumbers)
			sharedNumbers[node] = number
			numbers[number] = pdf.reserveObjNumber()
			obj := newPDFobj()
			obj.number = number
			obj.dict = value
			queue = append(queue, obj)
		}
		return []string{strconv.Itoa(number), "0", "R"}
	}
	for i := 0; i < len(queue); i++ {
		obj := queue[i]
		value := mergedValue(obj, mergedPages[obj.number], objects, nodes, shared)
		values[obj.number] = value
		for j := 0; j < len(value); j++ {
			if isObjectReference(value, j) {
				number, _ := strconv.Atoi(value[j])
				if _, ok := numbers[number]; !ok {
					written := objectNumbered(objects, number)
					if written != nil && written.annotation != nil {
						// An annotation of a page that was read, written at
						// Complete. Each merge writes a copy of its own: an
						// annotation is in the /Annots of one page only (ISO
						// 32000-1, 12.5.2), and the objects can be merged
						// again, or into another PDF, where the number of the
						// one annotation was taken over (review of 11
						// December 2026, A).
						annotation := *written.annotation
						annotation.readNumber = pdf.reserveObjNumber()
						pdf.readAnnots = append(pdf.readAnnots, &annotation)
						numbers[number] = annotation.readNumber
					} else if written != nil && written.writtenNumber != 0 {
						numbers[number] = written.writtenNumber
					} else if written != nil && written.group != nil && written.group.pdf == pdf {
						// A group of this document drawn on pages that were read: the
						// group itself, written now if no page of the document drew it
						if written.group.ocgNumber == -1 {
							written.group.write()
						}
						numbers[number] = written.group.objNumber
					} else if isMergedObject(number, objects, mergedPages) {
						numbers[number] = pdf.reserveObjNumber()
						queue = append(queue, objects[number-1])
					}
				}
				j += 2
			}
		}
	}

	for _, obj := range queue {
		if !mergedPages[obj.number] {
			pdf.addMergedObject(obj, numbers[obj.number], pdf.renumbered(values[obj.number], numbers))
		}
		if obj.group != nil {
			// A group of another document, drawn on pages that were read
			pdf.readGroups = append(pdf.readGroups,
				ocgObject{objNumber: numbers[obj.number], name: obj.group.name, visible: obj.group.visible})
		}
	}
	for _, page := range pageObjects {
		pdf.addReadDestinations(page, numbers[page.number])
	}
	for _, obj := range queue {
		if mergedPages[obj.number] {
			pdf.pages = append(pdf.pages,
				newMergedPage(pdf, numbers[obj.number], pdf.renumbered(values[obj.number], numbers)))
		}
	}
}

// inheritedKeys are the entries of a page that it can inherit from the page tree.
var inheritedKeys = []string{"/Resources", "/MediaBox", "/CropBox", "/Rotate"}

// reserveObjNumber reserves the next object number for an object written later.
func (pdf *PDF) reserveObjNumber() int {
	pdf.objOffsets = append(pdf.objOffsets, 0)
	return len(pdf.objOffsets)
}

// isObjectReference returns true when the tokens at index i are a reference: "n g R".
func isObjectReference(tokens []string, i int) bool {
	return i+2 < len(tokens) &&
		tokens[i+2] == "R" &&
		isObjectNumberToken(tokens[i]) &&
		isObjectNumberToken(tokens[i+1])
}

// isObjectNumberToken returns true for a number that can be an object number
// or a generation number: digits, which can have leading zeros, as pdf.js
// tests it in issue10491, "0000000003 0 R", and no more than nine others.
func isObjectNumberToken(token string) bool {
	if token == "" || len(strings.TrimLeft(token, "0")) > 9 {
		return false
	}
	for i := 0; i < len(token); i++ {
		if token[i] < '0' || token[i] > '9' {
			return false
		}
	}
	return true
}

// isMergedObject returns true for an object that the merged pages can use:
// not the page tree, the catalog, a page that is not merged or an object that
// is missing.
func isMergedObject(number int, objects []*PDFobj, mergedPages map[int]bool) bool {
	if number < 1 || number > len(objects) {
		return false
	}
	obj := objects[number-1]
	// A stream with no dictionary is the content that was drawn on a page.
	if obj == nil || (len(obj.dict) == 0 && obj.stream == nil) {
		return false
	}
	objType := obj.GetValue("/Type")
	if objType == "/Pages" || objType == "/Catalog" {
		return false
	}
	return !isPageObject(obj) || mergedPages[number]
}

// mergedValue returns the value of an object that was read, without its
// "n g obj" and its "stream" and "endobj" keywords, with a direct /Length for a
// stream, and for a page with the entries it inherits and without its /Parent.
func mergedValue(obj *PDFobj, isPage bool, objects []*PDFobj, nodes pageTreeNodes,
	shared func(node *PDFobj, value []string) []string) []string {
	value := objectValue(obj)
	if obj.stream != nil {
		if len(value) == 0 {
			value = []string{"<<", ">>"} // Content that was drawn on a page
		}
		value = setDictEntry(value, "/Length", []string{strconv.Itoa(len(obj.stream))})
	}
	if isPage {
		for _, key := range inheritedKeys {
			if dictEntryIndex(value, key) == -1 {
				node, inherited := inheritedPageEntry(obj, key, objects, nodes)
				if sharedInherited(key, inherited) {
					inherited = shared(node, inherited) // A reference to it, written once
				}
				if inherited == nil && key == "/MediaBox" {
					inherited = []string{"[", "0", "0", "612", "792", "]"} // Letter
				}
				if inherited != nil {
					value = setDictEntry(value, key, inherited)
				}
			}
		}
		value = removeDictEntry(value, "/Parent")
	}
	return value
}

func objectValue(obj *PDFobj) []string {
	return append([]string(nil), objectValueTokens(obj)...)
}

// objectValueTokens returns the tokens of the value of the object, not a copy.
func objectValueTokens(obj *PDFobj) []string {
	dict := obj.dict
	start := 0
	if len(dict) >= 3 && dict[2] == "obj" {
		start = 3
	}
	end := len(dict)
	if end > start && dict[end-1] == "endobj" {
		end--
	}
	if end > start && dict[end-1] == "stream" {
		end--
	}
	return dict[start:end]
}

// pageTreeNodes holds the entries of the nodes of a page tree, each by its
// key, the first of a key, as they are found.
type pageTreeNodes map[*PDFobj]map[string][]string

// maxCopiedInherited is the most tokens of an inherited dictionary that are
// copied into each page that inherits it. A larger /Resources is shared: the
// pages keep it by reference, and Merge writes it once, as an object of its
// own. 1,000 pages under a node of an inline /Resources of 20,000 entries,
// a PDF of 242 KB, took 2.9 GB, and Merge wrote 189 MB (review of
// 11 October 2026, #34).
const maxCopiedInherited = 64

// sharedInherited says whether an inherited value is shared rather than
// copied: a /Resources dictionary of more than maxCopiedInherited tokens.
func sharedInherited(key string, value []string) bool {
	return key == "/Resources" && len(value) > maxCopiedInherited && value[0] == "<<"
}

// tooLargeToInherit says whether an inherited value is too large for what it
// is, and is not inherited: a /MediaBox or a /CropBox is four numbers and
// /Rotate one, and a /Resources of more than maxCopiedInherited tokens that
// is not a dictionary is not one. 1,000 pages under a node of a /CropBox of
// 20,000 numbers, a PDF of 117 KB, took 6.2 GB in Go (review of 12 October
// 2026, R4).
func tooLargeToInherit(key string, value []string) bool {
	return len(value) > maxCopiedInherited && !sharedInherited(key, value)
}

// inheritedPageEntry returns the node of the page tree above the page that
// has the entry, the nearest, and its value, which is the node's and not a
// copy, or nil and nil. The entries of each node
// are found once and kept in nodes, as the node of a flat tree lists thousands
// of pages, and each of them looks up each entry it does not have: veraPDF's
// test of the implementation limits has 10,000 pages under one node, which
// took half a minute.
func inheritedPageEntry(page *PDFobj, key string, objects []*PDFobj, nodes pageTreeNodes) (*PDFobj, []string) {
	tokens := objectValue(page)
	var parent []string
	if i := dictEntryIndex(tokens, "/Parent"); i != -1 {
		parent = tokens[i+1 : dictValueEnd(tokens, i+1)]
	}
	for depth := 0; depth < 64; depth++ { // A loop in a broken tree ends here.
		if !isObjectReference(parent, 0) {
			return nil, nil
		}
		number, _ := strconv.Atoi(parent[0])
		if number < 1 || number > len(objects) || objects[number-1] == nil || len(objects[number-1].dict) == 0 {
			return nil, nil
		}
		node := objects[number-1]
		entries, ok := nodes[node]
		if !ok {
			entries = dictEntries(objectValue(node))
			nodes[node] = entries
		}
		if value, ok := entries[key]; ok {
			if tooLargeToInherit(key, value) {
				return nil, nil
			}
			return node, value
		}
		parent = entries["/Parent"]
	}
	return nil, nil
}

// dictEntries returns the entries of the dictionary, the first of each key, by
// key.
func dictEntries(tokens []string) map[string][]string {
	entries := make(map[string][]string)
	if len(tokens) == 0 || tokens[0] != "<<" {
		return entries
	}
	i := 1
	for i < len(tokens) && tokens[i] != ">>" {
		end := dictValueEnd(tokens, i+1)
		if _, ok := entries[tokens[i]]; !ok {
			entries[tokens[i]] = tokens[i+1 : end]
		}
		i = end
	}
	return entries
}

// dictValueEnd returns the index after the value that starts at index i.
func dictValueEnd(tokens []string, i int) int {
	if i >= len(tokens) {
		return len(tokens)
	}
	token := tokens[i]
	if token == "<<" || token == "[" {
		depth := 0
		for j := i; j < len(tokens); j++ {
			t := tokens[j]
			if t == "<<" || t == "[" {
				depth++
			} else if t == ">>" || t == "]" {
				depth--
				if depth == 0 {
					return j + 1
				}
			}
		}
		return len(tokens)
	}
	if isObjectReference(tokens, i) {
		return i + 3
	}
	return i + 1
}

// dictEntryIndex returns the index of the key of an entry of the dictionary,
// not of a dictionary inside it, or -1.
func dictEntryIndex(tokens []string, key string) int {
	if len(tokens) == 0 || tokens[0] != "<<" {
		return -1
	}
	i := 1
	for i < len(tokens) && tokens[i] != ">>" {
		if tokens[i] == key {
			return i
		}
		i = dictValueEnd(tokens, i+1)
	}
	return -1
}

// setDictEntry sets the value of an entry of the dictionary, adding the entry
// at its end, and returns the tokens.
func setDictEntry(tokens []string, key string, value []string) []string {
	if len(tokens) == 0 || tokens[0] != "<<" {
		return tokens
	}
	i := dictEntryIndex(tokens, key)
	if i != -1 {
		end := dictValueEnd(tokens, i+1)
		result := append([]string(nil), tokens[:i+1]...)
		result = append(result, value...)
		return append(result, tokens[end:]...)
	}
	end := dictValueEnd(tokens, 0) - 1 // The index of the closing >>
	result := append([]string(nil), tokens[:end]...)
	result = append(result, key)
	result = append(result, value...)
	return append(result, tokens[end:]...)
}

func removeDictEntry(tokens []string, key string) []string {
	i := dictEntryIndex(tokens, key)
	if i == -1 {
		return tokens
	}
	end := dictValueEnd(tokens, i+1)
	return append(append([]string(nil), tokens[:i]...), tokens[end:]...)
}

// renumbered returns the tokens with the references renumbered for this
// document, a reference to an object that is not merged replaced with null,
// and the strings encrypted when this document is encrypted.
func (pdf *PDF) renumbered(tokens []string, numbers map[int]int) []string {
	result := make([]string, 0, len(tokens))
	for i := 0; i < len(tokens); i++ {
		token := tokens[i]
		if isObjectReference(tokens, i) {
			old, _ := strconv.Atoi(token)
			if number, ok := numbers[old]; ok {
				result = append(result, strconv.Itoa(number), "0", "R")
			} else {
				result = append(result, "null")
			}
			i += 2
		} else if pdf.encryption != nil &&
			(strings.HasPrefix(token, "(") || (strings.HasPrefix(token, "<") && token != "<<")) {
			encrypted := pdf.encryption.encrypt(toBytes(token))
			result = append(result, "<"+hex.EncodeToString(encrypted)+">")
		} else {
			result = append(result, token)
		}
	}
	return result
}

func (pdf *PDF) addMergedObject(obj *PDFobj, number int, value []string) {
	stream := obj.stream
	if stream != nil && pdf.encryption != nil {
		stream = pdf.encryption.encrypt(stream)
		value = setDictEntry(value, "/Length", []string{strconv.Itoa(len(stream))})
	}
	pdf.setObjOffset(number, pdf.byteCount)
	pdf.appendInteger(number)
	pdf.appendString(" 0 obj\n")
	pdf.appendTokens(value)
	pdf.appendString("\n")
	if stream != nil {
		pdf.appendString("stream\n")
		pdf.appendByteArray(stream)
		pdf.appendString("\nendstream\n")
	}
	pdf.appendString("endobj\n")
}

func (pdf *PDF) appendTokens(tokens []string) {
	for i, token := range tokens {
		if i > 0 {
			pdf.appendString(" ")
		}
		pdf.appendString(token)
	}
}

// AddPages adds the pages to this document.
func (pdf *PDF) AddPages(pages []*Page) {
	for _, page := range pages {
		pdf.AddPage(page)
	}
}

// Complete writes the rest of the PDF, flushes the bufio.Writer and closes the
// file that NewPDFFile opened. It returns the first error writing the document.
func (pdf *PDF) Complete() error {
	err := pdf.complete()
	// The file that NewPDFFile created is closed, as the other ports close
	// their output stream, also when the document could not be completed.
	if pdf.file != nil {
		if closeErr := pdf.file.Close(); err == nil {
			err = closeErr
		}
		pdf.file = nil
	}
	return err
}

// complete writes the rest of the PDF and flushes the bufio.Writer.
func (pdf *PDF) complete() error {
	if pdf.completed {
		return pdf.fail("Complete was already called.")
	}
	if pdf.err != nil {
		return errors.New("The PDF was not completed because of an earlier error: " + pdf.err.Error())
	}
	if len(pdf.pages) == 0 && pdf.pagesObjNumber == 0 {
		return pdf.fail("A PDF needs at least one page.")
	}
	// PDF/UA asks for the title of the document, which a reader shows in
	// place of the name of the file.
	if (pdf.compliance == compliance.PDF_UA_1 || pdf.compliance == compliance.PDF_A_3A_UA_1) &&
		strings.TrimSpace(pdf.title) == "" {
		return pdf.fail("A PDF/UA document needs a title: use SetTitle.")
	}
	// PDF/A and PDF/UA ask for every font to be embedded, which a core font
	// and the deprecated CJK fonts are not: such a document was written as
	// what it was not (review of 11 October 2026, #6)
	if pdf.compliance != compliance.PDF_1_7 && !coreFontsInCompliance {
		for _, font := range pdf.fonts {
			if font.isCoreFont || font.isCJK {
				return pdf.fail("The font " + font.name + " is not embedded, which a document of " +
					pdf.compliance.String() + " needs: use a font that is, such as IBM Plex Sans.")
			}
		}
	}
	// PDF/A-1 carries no files, PDF/A-2 only documents of PDF/A, and PDF/A-3
	// each as an associated file, with its relationship: a file embedded or
	// attached to a page otherwise made a document that was not PDF/A
	// (review of 11 October 2026, #5)
	if pdf.isPDFA() {
		// A file attached to a page of PDF/A-3 that the document carries as an
		// associated file too is one PDF/A-3 allows, the annotation's /FS the
		// file specification that /AF lists: it was refused (review of
		// 12 October 2026, R24)
		pdfA3 := !pdf.isPDFA1() && pdf.compliance != compliance.PDF_A_2A && pdf.compliance != compliance.PDF_A_2B
		for _, file := range pdf.attachedFiles {
			if !pdfA3 || !slices.Contains(pdf.associatedFiles, file) {
				return pdf.fail("A document of " + pdf.compliance.String() +
					" cannot have a file attached to a page: carry it with AddAssociatedFile, in PDF/A-3.")
			}
		}
		for _, file := range pdf.embeddedFiles {
			if !slices.Contains(pdf.associatedFiles, file) {
				return pdf.fail("A document of " + pdf.compliance.String() + " cannot carry the file " +
					file.GetFileName() + " but as an associated file: use AddAssociatedFile, in PDF/A-3.")
			}
		}
	}
	if traceComplete != nil {
		traceComplete(pdf)
	}
	if pdf.prevPage != nil {
		pdf.addPageContent(pdf.prevPage)
		if pdf.err != nil {
			return pdf.err
		}
	}
	pdf.completed = true
	pdf.addEmbeddedFonts()
	if pdf.compliance != compliance.PDF_1_7 {
		pdf.metadataObjNumber = pdf.addMetadataObject("", false)
		pdf.outputIntentObjNumber = pdf.addOutputIntentObject()
	}

	if pdf.pagesObjNumber == 0 {
		pdf.addAllPages(pdf.addResourcesObject())
		pdf.addPagesObject()
	}
	for _, annotation := range pdf.readAnnots {
		pdf.addAnnotationObject(annotation, -1)
	}

	structTreeRootObjNumber := 0
	if pdf.isTagged() {
		// The elements of every page are written with it; the ones still open
		// and the ones of the annotations are what is left.
		for _, page := range pdf.pages {
			for _, element := range page.structures {
				pdf.addStructElementObject(element)
			}
			page.structures = nil
		}
		pdf.reserveStructTreeNumbers()
		structTreeRootObjNumber = pdf.addStructTreeRootObject()
		pdf.addNumsParentTree()
		pdf.addStructDocumentObject(structTreeRootObjNumber)
		pdf.writeObjectStream()
	}

	// A tagged document with headings, or a document with a Markdown text,
	// and no bookmarks of its own has the bookmarks of its headings, which a
	// reader shows as its outline, as PAC asks of a document with headings
	if pdf.toc == nil && len(pdf.headings) > 0 {
		pdf.toc = pdf.bookmarksOfHeadings()
	}
	var outlineDictNum = 0
	if pdf.toc != nil && pdf.toc.getChildren() != nil {
		list := pdf.toc.toArrayList()
		outlineDictNum = pdf.addOutlineDict(pdf.toc)
		for i := 1; i < len(list); i++ {
			pdf.addOutlineItem(outlineDictNum, list[i])
		}
	}

	infoObjNumber := pdf.addInfoObject()
	rootObjNumber := pdf.addRootObject(structTreeRootObjNumber, outlineDictNum)
	if pdf.isPDFA() && len(pdf.objOffsets) > maxPDFAObjects {
		// The limit of PDF/A, which was not checked (review of 12 October
		// 2026, W1)
		pdf.fail("PDF/A limits a document to " + strconv.Itoa(maxPDFAObjects) + " objects, and this one has " +
			strconv.Itoa(len(pdf.objOffsets)) + ".")
	}
	if pdf.hasPackedObjects() {
		pdf.addXRefStream(infoObjNumber, rootObjNumber)
		pdf.ended = true
		if pdf.err != nil {
			return pdf.err
		}
		return pdf.writer.Flush()
	}
	startxref := pdf.byteCount

	// Create the xref table
	pdf.appendString("xref\n")
	pdf.appendString("0 ")
	pdf.appendInteger(rootObjNumber + 1)
	pdf.appendString("\n")
	pdf.appendString("0000000000 65535 f \n")
	for _, offset := range pdf.objOffsets {
		if offset == 0 { // A number that no object was written for.
			pdf.appendString("0000000000 65535 f \n")
			continue
		}
		entry, err := xrefOffset(offset)
		if err != nil {
			return err
		}
		pdf.appendString(entry)
		pdf.appendString(" 00000 n \n")
	}
	pdf.appendString("trailer\n")
	pdf.appendString("<<\n")
	pdf.appendString("/Size ")
	pdf.appendInteger(rootObjNumber + 1)
	pdf.appendString("\n")

	pdf.appendString("/ID[<")
	pdf.appendString(pdf.uuid)
	pdf.appendString("><")
	pdf.appendString(pdf.uuid)
	pdf.appendString(">]\n")

	if pdf.encryption != nil {
		pdf.appendString("/Encrypt ")
		pdf.appendInteger(pdf.encryption.getObjNumber())
		pdf.appendString(" 0 R\n")
	}

	pdf.appendString("/Info ")
	pdf.appendInteger(infoObjNumber)
	pdf.appendString(" 0 R\n")

	pdf.appendString("/Root ")
	pdf.appendInteger(rootObjNumber)
	pdf.appendString(" 0 R\n")

	pdf.appendString(">>\n")
	pdf.appendString("startxref\n")
	pdf.appendString(strconv.FormatInt(startxref, 10))
	pdf.appendString("\n")
	pdf.appendString("%%EOF\n")
	pdf.ended = true

	if pdf.err != nil {
		return pdf.err
	}
	return pdf.writer.Flush()
}

// AddAssociatedFile adds a file that the document carries with it: a reader
// shows it beside the document, and a program that reads the document finds
// it by its name. This is how a document of PDF/A-3 carries the data behind
// what it shows, such as the XML of an invoice.
//
// The file names what it holds, how it relates to the document and what it
// is, so it has to be made with NewEmbeddedFileWithRelationship.
func (pdf *PDF) AddAssociatedFile(file *EmbeddedFile) *PDF {
	// A file of another PDF is no object of this one: /AF and /EmbeddedFiles
	// named an object of the other, as a FileAttachment's file is refused
	// (review of 12 October 2026, R11)
	if file.pdf != pdf {
		pdf.fail("The embedded file belongs to another PDF.")
		return pdf
	}
	// PDF/A-1 carries no files at all, and PDF/A-2 only other documents of
	// PDF/A, so a document of either that carries a file is not the document
	// it says it is.
	if pdf.compliance == compliance.PDF_A_1A || pdf.compliance == compliance.PDF_A_1B ||
		pdf.compliance == compliance.PDF_A_2A || pdf.compliance == compliance.PDF_A_2B {
		pdf.fail("A document of " + pdf.compliance.String() + " cannot carry the file " +
			file.GetFileName() + ": PDF/A-3 is the one that carries files.")
		return pdf
	}
	if file.relationship == "" {
		pdf.fail("The file " + file.GetFileName() +
			" was embedded without a media type, a relationship and a description, " +
			"which a file the document carries needs: use NewEmbeddedFileWithRelationship.")
		return pdf
	}
	// PDF/A-3 asks a file it carries for what it holds, its /Subtype, and for
	// its size and date, which are written with the media type.
	if file.mediaType == "" && (pdf.compliance == compliance.PDF_A_3A ||
		pdf.compliance == compliance.PDF_A_3B || pdf.compliance == compliance.PDF_A_3A_UA_1) {
		pdf.fail("The file " + file.GetFileName() +
			" was embedded without a media type, which a file of a document of PDF/A-3 needs.")
		return pdf
	}
	pdf.associatedFiles = append(pdf.associatedFiles, file)
	return pdf
}

// AttachText attaches the text, in UTF-8, as a file the document carries: an
// associated file of the relationship Source, of the media type "text/plain".
// The encoding is told in the description, since PDF/A-3 takes a media type
// with no parameters. This is how a document whose text is drawn as
// outlines, with Page.DrawGlyphs, which cannot be selected or searched,
// carries its exact text for anyone who needs it: a reader shows the file
// beside the document. It is attached only when this is called. A document of
// PDF/A-1, which carries no files, or of PDF/A-2, which carries only documents
// of PDF/A, refuses it.
func (pdf *PDF) AttachText(name, text string) *PDF {
	if name == "" {
		pdf.fail("AttachText needs the name of the file and the text.")
		return pdf
	}
	if pdf.compliance == compliance.PDF_A_1A || pdf.compliance == compliance.PDF_A_1B ||
		pdf.compliance == compliance.PDF_A_2A || pdf.compliance == compliance.PDF_A_2B {
		pdf.fail("A document of " + pdf.compliance.String() + " cannot carry the text " + name +
			": PDF/A-1 carries no files and PDF/A-2 only documents of PDF/A; PDF/A-3 and PDF/UA carry it.")
		return pdf
	}
	file := NewEmbeddedFileWithRelationship(pdf, name, strings.NewReader(text), true,
		"text/plain", relationship.Source, "The text of this document, in UTF-8.")
	return pdf.AddAssociatedFile(file)
}

// AddMetadata adds a description to the metadata of the document: the
// rdf:Description element of a standard that asks for properties of its own,
// such as the invoice standards that say which of the files the document
// carries is the invoice. The text is written into the metadata as it is
// given, so it has to be XML, and the document has to be of PDF/A or PDF/UA,
// which are the documents that carry metadata.
func (pdf *PDF) AddMetadata(rdfDescription string) *PDF {
	pdf.metadata = append(pdf.metadata, rdfDescription)
	return pdf
}

// SetLanguage sets the "Language" document property of the PDF file.
func (pdf *PDF) SetLanguage(language string) *PDF {
	pdf.language = language
	pdf.languageSet = true
	return pdf
}

// SetCompression sets whether the content of the pages is compressed. It is
// unless set. Uncompressed content is larger, and can be read in a text editor,
// to see what a page draws. The fonts, the images and the embedded files are
// compressed either way. A page is compressed when it is written, so set it
// before the pages are added.
func (pdf *PDF) SetCompression(compression bool) *PDF {
	pdf.contentStreamsCompression = compression
	return pdf
}

// SetTitle sets the "Title" document property of the PDF file.
func (pdf *PDF) SetTitle(title string) *PDF {
	pdf.title = cleanText(title)
	return pdf
}

// SetAuthor sets the "Author" document property of the PDF file.
func (pdf *PDF) SetAuthor(author string) *PDF {
	pdf.author = cleanText(author)
	return pdf
}

// SetSubject sets the "Subject" document property of the PDF file.
func (pdf *PDF) SetSubject(subject string) *PDF {
	pdf.subject = cleanText(subject)
	return pdf
}

// SetKeywords sets the keywords.
func (pdf *PDF) SetKeywords(keywords string) *PDF {
	pdf.keywords = cleanText(keywords)
	return pdf
}

// SetCreator sets the creator field of the PDF.
func (pdf *PDF) SetCreator(creator string) *PDF {
	pdf.creator = cleanText(creator)
	return pdf
}

// SetPageLayout sets the page layout. A value that is not one of
// pagelayout's is refused: it was written as it was, and "Single Page" broke
// the catalog (review of 12 October 2026, F18).
func (pdf *PDF) SetPageLayout(pageLayout pagelayout.PageLayout) *PDF {
	switch pageLayout {
	case pagelayout.SinglePage, pagelayout.OneColumn, pagelayout.TwoColumnLeft,
		pagelayout.TwoColumnRight, pagelayout.TwoPageLeft, pagelayout.TwoPageRight:
		pdf.pageLayout = pageLayout
	default:
		pdf.fail("The page layout " + string(pageLayout) + " is not one: use one of pagelayout.")
	}
	return pdf
}

// SetPageMode sets the page mode. A value that is not one of pagemode's is
// refused.
func (pdf *PDF) SetPageMode(pageMode pagemode.PageMode) *PDF {
	switch pageMode {
	case pagemode.UseNone, pagemode.UseOutlines, pagemode.UseThumbs,
		pagemode.FullScreen, pagemode.UseOC, pagemode.UseAttachments:
		pdf.pageMode = pageMode
	default:
		pdf.fail("The page mode " + string(pageMode) + " is not one: use one of pagemode.")
	}
	return pdf
}

// minObjNumberLimit is the highest object number read in a file of any size:
// its empty objects take about 70 MB.
const minObjNumberLimit = 262144

// getSortedObjects returns the objects by their number, with an empty object
// at the number of every one the PDF does not have, so that the object a
// reference names is the one at its number. A PDF may number its objects as it
// likes, and one that kept the numbers of the document it was cut from has
// few objects and high numbers, so a number up to minObjNumberLimit is read in
// any file, and a larger one in a file that has as many bytes. The empty
// objects up to a larger number would take the memory a file of a few bytes
// never names.
//
// The empty objects past minObjNumberLimit are taken from the budget as the
// objects of object streams are: each one takes about 290 bytes, and a file of
// 16 MB that numbered its one object 16,000,000 made 4.4 GB of them, more than
// the 128 bytes for each byte of the PDF that the reader may take.
func (pdf *PDF) getSortedObjects(objects []*PDFobj, size int, budget *decodeBudget) ([]*PDFobj, error) {
	maxObjNumber := 0
	for _, obj := range objects {
		if obj.number > maxObjNumber {
			maxObjNumber = obj.number
		}
	}
	if maxObjNumber > max(size, minObjNumberLimit) {
		return nil, fmt.Errorf(
			"The PDF of %d bytes cannot hold an object numbered %d.", size, maxObjNumber)
	}

	sorted := make([]*PDFobj, maxObjNumber)
	for _, obj := range objects {
		if obj.number > 0 {
			sorted[obj.number-1] = obj
		}
	}

	empty := -minObjNumberLimit
	for _, obj := range sorted {
		if obj == nil {
			empty++
		}
	}
	if empty > 0 {
		free := min(empty, budget.freeObjects)
		budget.freeObjects -= free
		if empty-free > budget.left/objectCost {
			return nil, fmt.Errorf(
				"The PDF of %d bytes cannot hold an object numbered %d.", size, maxObjNumber)
		}
		budget.left -= (empty - free) * objectCost
	}

	for i, obj := range sorted {
		if obj == nil {
			obj = newPDFobj()
			obj.setNumber(i + 1)
			sorted[i] = obj
		}
	}

	return sorted, nil
}

func contains(slice []string, text string) bool {
	for _, str := range slice {
		if str == text {
			return true
		}
	}
	return false
}

// Read returns the objects of the PDF in buf. An encrypted PDF is decrypted
// when it opens without a password. It returns an error if the PDF needs a
// password or cannot be read.
//
// The objects are filled in by the calls that use them, and are not safe to
// share between goroutines: each goroutine reads its own.
func (pdf *PDF) Read(buf []byte) ([]*PDFobj, error) {
	return pdf.ReadWithPassword(buf, "")
}

// ReadWithPassword returns a list of objects of type PDFobj read from the
// bytes of a PDF that is encrypted with the standard security handler. The
// PDF is decrypted with the password, which is its user or its owner
// password. It returns an error if the password is not correct or the PDF
// cannot be read.
func (pdf *PDF) ReadWithPassword(buf []byte, password string) (objects []*PDFobj, err error) {
	// The code that reads a malformed PDF panics where the Java port throws,
	// like a Flate stream that cannot be inflated; the panic is the error.
	defer func() {
		if r := recover(); r != nil {
			objects = nil
			if e, ok := r.(error); ok {
				err = e
			} else {
				err = fmt.Errorf("%v", r)
			}
		}
	}()
	objects1 := make([]*PDFobj, 0)
	budget := newDecodeBudget(len(buf)) // For all the streams of this PDF together
	trailer := func() (trailer *PDFobj) {
		defer func() {
			if r := recover(); r != nil {
				if _, ok := r.(errDecodedTotal); ok {
					panic(r) // Not a reason to scan the PDF for its objects
				}
				trailer = nil // A cross-reference stream that cannot be decoded.
			}
		}()
		return getObjects(buf, pdf.getStartXRef(buf), &objects1, 0, make(map[int]bool), budget)
	}()
	if trailer == nil || len(objects1) == 0 {
		// The cross-reference table is missing or wrong, like in a PDF
		// that was changed without updating it.
		objects1 = objects1[:0]
		trailer = getObjectsByScanning(buf, &objects1, budget)
	}
	dec, err := getDecryptor(trailer, objects1, password)
	if err != nil {
		return nil, err
	}

	// The object of each number, for a /Length that is an object of its own.
	// The newest version of an object that was updated comes last and wins.
	numbered := make(map[int]*PDFobj, len(objects1))
	for _, obj := range objects1 {
		numbered[obj.number] = obj
	}

	objects2 := make([]*PDFobj, 0)
	// The streams whose /Length is an object in an object stream, read when
	// the object streams have been: ISO 32000-1 7.5.7 keeps only the /Length
	// of an object stream out of one, and pdfTeX and Ghostscript put the
	// /Length of other streams in them. Read before, such a stream ended at
	// the first endstream, even one in its data.
	deferred := make([]*PDFobj, 0)
	for _, obj := range objects1 {
		objType := obj.GetValue("/Type")
		if objType == "/XRef" {
			continue // Skip the cross-reference streams.
		}
		if dec != nil {
			if obj.number == dec.objNumber {
				continue // Skip the encryption dictionary.
			}
			dec.decryptStrings(obj)
		}
		if contains(obj.dict, "stream") {
			if number := obj.lengthReference(); number > 0 && numbered[number] == nil && objType != "/ObjStm" {
				deferred = append(deferred, obj)
			} else {
				length := obj.getLength(numbered)
				obj.readObjects = numbered // For a /Filter that is an object of its own
				obj.setStreamAndData(buf, length, dec, budget)
			}
		}

		if objType == "/ObjStm" {
			// A malformed object stream is an error, as in the other ports,
			// and not a reason to stop the program.
			first, err := objectStreamNumber(obj.GetValue("/First"))
			if err != nil {
				return nil, err
			}
			data := obj.GetData()
			// Its objects are read in no more than its length in all, as
			// one whose offset is listed again was read again: a stream of
			// a few kilobytes that decodes to a megabyte, with an object
			// listed a thousand times, took seconds.
			streamBudget := &decodeBudget{readLeft: len(data)}
			// No more objects than its /N says, and each taken from the
			// PDF's budget as the memory it takes: a header of 64 MB of
			// "1 0 " made millions of objects, gigabytes, from a PDF of 65 KB
			// (review of 11 October 2026, #30). The header is read no further
			// than those numbers: one of 200 MB was split into its tokens
			// first, 10.8 GB (review of 12 October 2026, R6).
			pairs := budget.freeObjects + budget.left/objectCost + 1 // One more fails.
			if count, err := objectStreamNumber(obj.GetValue("/N")); err == nil {
				pairs = min(pairs, count)
			}
			header := objectStreamHeader(data[:min(first, len(data))], 2*pairs)
			for i := 0; i+1 < len(header); i += 2 {
				if budget.freeObjects > 0 {
					budget.freeObjects--
				} else if budget.left -= objectCost; budget.left < 0 {
					return nil, errDecodedTotal{maxDecodedTotal}
				}
				num := header[i]
				number, err := objectStreamNumber(num)
				if err != nil {
					return nil, err
				}
				off, err := objectStreamNumber(header[i+1])
				if err != nil {
					return nil, err
				}
				end := len(data)
				if i <= len(header)-4 {
					tmp, err := objectStreamNumber(header[i+3])
					if err != nil {
						return nil, err
					}
					end = min(first+tmp, len(data))
				}
				o3 := readObject(data, first+off, end, streamBudget)
				o3.setNumber(number)
				o3.dict = insertStringAt(o3.dict, "obj", 0)
				o3.dict = insertStringAt(o3.dict, "0", 0)
				o3.dict = insertStringAt(o3.dict, num, 0)
				objects2 = append(objects2, o3)
			}
		} else {
			objects2 = append(objects2, obj)
		}
	}

	if len(deferred) > 0 {
		// The objects of the object streams, whose numbers no object of the
		// PDF's own has: the newest one of a number comes last and wins.
		inStreams := make(map[int]*PDFobj)
		for _, obj := range objects2 {
			if numbered[obj.number] == nil {
				inStreams[obj.number] = obj
			}
		}
		for number, obj := range inStreams {
			numbered[number] = obj
		}
		for _, obj := range deferred {
			length := obj.getLength(numbered)
			obj.readObjects = numbered // For a /Filter that is an object of its own
			obj.setStreamAndData(buf, length, dec, budget)
		}
	}

	sorted, err := pdf.getSortedObjects(objects2, len(buf), budget)
	if err != nil {
		return nil, err
	}
	if root := objectNumbered(sorted, trailerRoot(trailer)); root != nil {
		root.root = true
	}
	if info := objectNumbered(sorted, trailerEntry(trailer, "/Info")); info != nil {
		info.info = true
	}
	readObjects := make(map[int]*PDFobj, len(sorted))
	for _, obj := range sorted {
		readObjects[obj.number] = obj
		obj.readObjects = readObjects
	}
	return sorted, nil
}

// trailerRoot returns the number of the catalog that the /Root of the trailer
// names, or 0. The trailer is the dictionary after the cross-reference table,
// or that of the cross-reference stream.
func trailerRoot(trailer *PDFobj) int {
	return trailerEntry(trailer, "/Root")
}

// trailerEntry returns the number of the object that the entry of the trailer
// names, or 0.
func trailerEntry(trailer *PDFobj, key string) int {
	if trailer == nil {
		return 0
	}
	open := slices.Index(trailer.dict, "<<")
	if open == -1 {
		return 0
	}
	tokens := trailer.dict[open:]
	i := dictEntryIndex(tokens, key)
	if i == -1 || !isObjectReference(tokens, i+1) {
		return 0
	}
	return toInteger(tokens[i+1])
}

// objectStreamNumber returns the number in the header of an object stream,
// which is digits and no more than the largest int of 32 bits, as in the other
// ports.
func objectStreamNumber(token string) (int, error) {
	number := toInteger(token)
	if number < 0 {
		return 0, fmt.Errorf(
			"The object stream of the PDF is malformed: %q is not a number.", token)
	}
	return number, nil
}

func process(obj *PDFobj, sb *strings.Builder, buf []byte, off int) bool {
	str := trimToken(sb.String())
	if str != "" {
		obj.dict = append(obj.dict, str)
	}
	sb.Reset()
	if str == "endobj" {
		return true
	} else if str == "stream" {
		// The keyword ends with CRLF or LF, and the tokenizer consumed the
		// first of those bytes, so only the LF of a CRLF is left to skip. A
		// data byte that is a line feed, like the first byte of the IV of an
		// encrypted stream, stays.
		obj.streamOffset = off
		if off > 0 && buf[off-1] == byte('\r') && off < len(buf) && buf[off] == byte('\n') {
			obj.streamOffset++
		}
		return true
	} else if str == "startxref" {
		return true
	}
	return false
}

// trimToken removes the bytes up to the space at both ends, like trim() in
// Java. strings.TrimSpace also removes Unicode spaces like the no-break space,
// whose UTF-8 bytes can end a name.
func trimToken(str string) string {
	start, end := 0, len(str)
	for start < end && str[start] <= ' ' {
		start++
	}
	for end > start && str[end-1] <= ' ' {
		end--
	}
	return str[start:end]
}

// getObjectAt returns the object at the offset, which has no tokens when the
// offset is outside of the PDF.
func getObjectAt(buf []byte, off int) *PDFobj {
	if off < 0 || off >= len(buf) {
		return newPDFobj()
	}
	return getObject(buf, off, len(buf))
}

// getObject returns the object at the offset, which ends at length at the
// latest.
// objectStreamHeader returns the numbers of the header of an object stream,
// split at white space, no more than count of them.
func objectStreamHeader(data []byte, count int) []string {
	header := make([]string, 0, max(0, min(count, 1024)))
	i := 0
	for i < len(data) && len(header) < count {
		for i < len(data) && isWhiteSpace(int(data[i])) {
			i++
		}
		start := i
		for i < len(data) && !isWhiteSpace(int(data[i])) {
			i++
		}
		// A token of more than 20 bytes is no number of a header, and only its
		// first 20 are copied, with "..." after them: a header of one token
		// as long as the stream was copied whole, uncharged (review of 12
		// October 2026, N3).
		if i-start > 20 {
			header = append(header, string(data[start:start+20])+"...")
		} else if i > start {
			header = append(header, string(data[start:i]))
		}
	}
	return header
}

func getObject(buf []byte, off, length int) *PDFobj {
	obj := newPDFobj()
	obj.offset = off
	obj.end = length

	var token1 strings.Builder
	p := 0 // The nesting level of the parentheses in a literal string
	done := false
	for !done && off < length {
		b2 := buf[off]
		off++
		if p > 0 {
			// A literal string is one token, with its white space and
			// delimiters. A backslash escapes the character after it.
			token1.WriteByte(b2)
			if b2 == '\\' {
				if off < length {
					token1.WriteByte(buf[off])
					off++
				}
			} else if b2 == '(' {
				p++
			} else if b2 == ')' {
				p--
				if p == 0 {
					done = process(obj, &token1, buf, off)
				}
			}
		} else if b2 == '(' {
			done = process(obj, &token1, buf, off)
			if !done {
				token1.WriteByte(b2)
				p = 1
			}
		} else if isWhiteSpace(int(b2)) {
			done = process(obj, &token1, buf, off)
		} else if b2 == '/' {
			done = process(obj, &token1, buf, off)
			if !done {
				token1.WriteByte(b2)
			}
		} else if b2 == '<' || b2 == '>' {
			done = process(obj, &token1, buf, off)
			if !done {
				if off < length && buf[off] == b2 {
					if b2 == '<' {
						obj.dict = append(obj.dict, "<<")
					} else {
						obj.dict = append(obj.dict, ">>")
					}
					off++
				} else if b2 == '<' {
					// A hexadecimal string is one token, without its white space.
					token1.WriteByte(b2)
					for off < length && buf[off] != '>' {
						if !isWhiteSpace(int(buf[off])) {
							token1.WriteByte(buf[off])
						}
						off++
					}
					token1.WriteByte('>')
					off++
					done = process(obj, &token1, buf, off)
				} else {
					obj.dict = append(obj.dict, ">")
				}
			}
		} else if b2 == '%' {
			// A comment ends at the end of the line.
			done = process(obj, &token1, buf, off)
			for !done && off < length && buf[off] != '\n' && buf[off] != '\r' {
				off++
			}
		} else if b2 == '[' || b2 == ']' || b2 == '{' || b2 == '}' {
			done = process(obj, &token1, buf, off)
			if !done {
				obj.dict = append(obj.dict, string(b2))
			}
		} else {
			token1.WriteByte(b2)
		}
	}
	if !done {
		process(obj, &token1, buf, off) // The last token, at the end of the data.
	}
	obj.read = off

	return obj
}

// readObject returns the object at the offset that a cross-reference section
// or an object stream names, or the section itself, which ends at end at the
// latest, and takes the bytes it reads from the budget. An object that what
// is left of the budget does not reach the end of has no tokens, as one that
// is outside of the PDF, and the PDF is then read by looking for its objects:
// a thousand sections chained by /Prev with no startxref after them, or a
// table that lists one object thousands of times, was each read to the end of
// the PDF or of the object.
func readObject(buf []byte, off, end int, budget *decodeBudget) *PDFobj {
	if off < 0 || off >= len(buf) {
		return newPDFobj()
	}
	end = min(end, len(buf))
	limit := min(end, off+max(budget.readLeft, 0))
	obj := getObject(buf, off, limit)
	budget.readLeft -= obj.read - off
	if limit < end && obj.read >= limit {
		return newPDFobj()
	}
	return obj
}

func isWhiteSpace(c int) bool {
	return c == 0x00 || // Null
		c == 0x09 || // Horizontal Tab
		c == 0x0A || // Line Feed (LF)
		c == 0x0C || // Form Feed
		c == 0x0D || // Carriage Return (CR)
		c == 0x20 // Space
}

// toInt converts an array of bytes to an integer.
func toInt(buf []byte, off, length int) int {
	i := 0
	for j := 0; j < length; j++ {
		i |= int(buf[off+j]) & int(0xFF)
		if j < length-1 {
			i = i << 8
		}
	}
	return i
}

// toInteger returns the value of the token, or -1 when it is not an integer.
func toInteger(token string) int {
	if !isInteger(token) {
		return -1
	}
	value, err := strconv.ParseInt(token, 10, 32)
	if err != nil {
		return -1
	}
	return int(value)
}

// isObject returns true when the tokens of the object start with "number
// generation obj", where the number is above 0, and is the number that is
// given unless that is -1.
func isObject(obj *PDFobj, number int) bool {
	if len(obj.dict) < 3 || obj.dict[2] != "obj" || !isInteger(obj.dict[1]) {
		return false
	}
	n := toInteger(obj.dict[0])
	return n > 0 && (number == -1 || n == number)
}

// getObjects adds the objects of the cross-reference section at the offset to
// the list, after the objects of the sections before it, so that the newest
// version of an object that was updated comes last. A section is a
// cross-reference table, which can have an /XRefStm stream for the objects in
// object streams, or a cross-reference stream. It returns the trailer of the
// section, which is the cross-reference stream object when there is no table,
// or nil when an offset in the section is not that of its object. A section
// that a /Prev leads back to, which visited holds the offset of, is a broken
// PDF, and is not read again: a /Prev that points at its own section read the
// section a thousand times.
func getObjects(
	buf []byte, offset int, objects *[]*PDFobj, depth int, visited map[int]bool, budget *decodeBudget) *PDFobj {
	if visited[offset] {
		return nil
	}
	visited[offset] = true
	xref := readObject(buf, offset, len(buf), budget)
	table := len(xref.dict) > 0 && xref.dict[0] == "xref"
	if depth > 1000 || (!table && !isObject(xref, -1)) {
		return nil
	}
	prev := xref.GetValue("/Prev")
	if prev != "" && getObjects(buf, toInteger(prev), objects, depth+1, visited, budget) == nil {
		return nil
	}
	if table {
		// The objects in the table replace those in the /XRefStm stream.
		xrefStm := xref.GetValue("/XRefStm")
		if xrefStm != "" &&
			!getStreamObjects(buf, readObject(buf, toInteger(xrefStm), len(buf), budget), objects, budget) {
			return nil
		}
		if !getTableObjects(buf, xref, objects, budget) {
			return nil
		}
	} else if !getStreamObjects(buf, xref, objects, budget) {
		return nil
	}
	return xref
}

// coreFontsInCompliance lets the tests of what a document of PDF/A or PDF/UA
// tags draw in a core font, whose text they find by its encoding: Complete
// refuses one otherwise. Never set outside the tests.
var coreFontsInCompliance = false

// minObjectBytes is the fewest bytes an object of a PDF takes, "1 0 obj
// endobj" less its spaces, and objectCost what an object read takes of the
// PDF's budget of decoded bytes, about the memory it takes, so that a PDF of
// a few KB cannot make millions of objects (review of 11 October 2026).
const (
	minObjectBytes = 12
	objectCost     = 256
)

// xrefEntry is the number and the offset of an object that a cross-reference
// section lists.
type xrefEntry struct {
	number int
	offset int
}

// getEntryObjects adds the objects of the entries, and returns false when an
// offset is not that of its object. An object ends where the next one of the
// section starts at the latest, as one with no endobj was read to the end of
// the PDF: a section of objects with no endobj took seconds for every hundred
// kilobytes.
func getEntryObjects(buf []byte, entries []xrefEntry, objects *[]*PDFobj, budget *decodeBudget) bool {
	offsets := make([]int, len(entries))
	for i, entry := range entries {
		offsets[i] = entry.offset
	}
	sort.Ints(offsets)
	for _, entry := range entries {
		end := len(buf)
		if j := sort.SearchInts(offsets, entry.offset+1); j < len(offsets) {
			end = min(offsets[j], len(buf))
		}
		obj := readObject(buf, entry.offset, end, budget)
		if !isObject(obj, entry.number) {
			return false
		}
		obj.number = entry.number
		*objects = append(*objects, obj)
	}
	return true
}

// getTableObjects adds the objects in use of a cross-reference table, and
// returns false when an offset is not that of its object.
func getTableObjects(buf []byte, xref *PDFobj, objects *[]*PDFobj, budget *decodeBudget) bool {
	entries := make([]xrefEntry, 0)
	dict := xref.dict
	i := 1
	// Each subsection starts with its first object number and the number of entries.
	for i+1 < len(dict) && isInteger(dict[i]) {
		number := toInteger(dict[i])
		count := toInteger(dict[i+1])
		i += 2
		for j := 0; j < count; j, number, i = j+1, number+1, i+3 {
			if i+2 >= len(dict) {
				return false
			}
			// The entry is the offset, the generation number and n for an
			// object in use. Object 0 heads the list of free objects, and one
			// that is marked in use, as pdf.js tests it in issue10004, is
			// skipped, as MuPDF skips it.
			if dict[i+2] == "n" && number != 0 {
				entries = append(entries, xrefEntry{number, toInteger(dict[i])})
			}
		}
	}
	return i < len(dict) && dict[i] == "trailer" && getEntryObjects(buf, entries, objects, budget)
}

// getStreamObjects adds the objects of a cross-reference stream that are not
// in object streams, and returns false when an offset is not that of its object.
func getStreamObjects(buf []byte, xref *PDFobj, objects *[]*PDFobj, budget *decodeBudget) bool {
	if !isObject(xref, -1) || xref.GetValue("/Type") != "/XRef" || !contains(xref.dict, "stream") {
		return false
	}
	// See page 50 in PDF32000_2008.pdf
	dict := xref.dict
	w := slices.Index(dict, "/W")
	if w == -1 || w+4 >= len(dict) {
		return false
	}
	n1 := toInteger(dict[w+2]) // Field 1 number of bytes
	n2 := toInteger(dict[w+3]) // Field 2 number of bytes
	n3 := toInteger(dict[w+4]) // Field 3 number of bytes
	length := toInteger(xref.GetValue("/Length"))
	if n1 < 0 || n2 < 0 || n3 < 0 || n1+n2+n3 == 0 ||
		length < 0 || xref.streamOffset+length > len(buf) {
		return false
	}
	// The /Index array has the first object number and the number of entries
	// of each subsection, and is [0 /Size] when it is missing.
	index := make([]int, 0)
	k := slices.Index(dict, "/Index")
	if k != -1 && k+1 < len(dict) && dict[k+1] == "[" {
		for k += 2; k+1 < len(dict) && isInteger(dict[k]); k += 2 {
			index = append(index, toInteger(dict[k]), toInteger(dict[k+1]))
		}
	} else {
		index = append(index, 0, toInteger(xref.GetValue("/Size")))
	}

	// setStreamAndData undoes the predictor, so each entry is a row of the data.
	xref.setStreamAndData(buf, length, nil, budget)
	n := n1 + n2 + n3 // Number of bytes per entry
	entries := make([]xrefEntry, 0)
	// An object in use is in the PDF, at an offset in it, and takes a few
	// bytes of it, "1 0 obj endobj" at the least: a stream of more entries
	// than that, or of an offset past the end, lists objects that are not
	// there, and the objects are looked for by scanning. Checked as each
	// entry is read, as keeping them all first, millions of a stream of a
	// few KB, took gigabytes (review of 11 October 2026, #31).
	maxEntries := len(buf) / minObjectBytes
	offset := 0
	for s := 0; s+1 < len(index); s += 2 {
		number := index[s]
		for j := 0; j < index[s+1] && offset+n <= len(xref.data); j++ {
			// Process the entries in a cross-reference stream.
			// Page 51 in PDF32000_2008.pdf
			entryType := 1
			if n1 > 0 {
				entryType = toInt(xref.data, offset, n1)
			}
			if entryType == 1 {
				entry := xrefEntry{number, toInt(xref.data, offset+n1, n2)}
				if entry.offset < 0 || entry.offset >= len(buf) || len(entries) >= maxEntries {
					return false
				}
				entries = append(entries, entry)
			}
			number++
			offset += n
		}
	}
	return getEntryObjects(buf, entries, objects, budget)
}

// getObjectsByScanning adds the objects of the PDF to the list by looking for
// "number generation obj" in it, for when the cross-reference table is missing
// or wrong. The objects of incremental updates are later in the PDF, so the
// newest version of an object comes last. It returns the last trailer, or the
// last cross-reference stream object when there is no trailer, or nil when
// there is neither.
//
// An object ends where the next one starts at the latest, as one with no
// endobj was read to the end of the PDF, and the last trailer is read once
// when the scan is done: a PDF of objects with no endobj took seconds for
// every hundred kilobytes.
func getObjectsByScanning(buf []byte, objects *[]*PDFobj, budget *decodeBudget) *PDFobj {
	var xrefStream *PDFobj
	trailerOffset := -1
	next := 0 // The start of the object after the one at i
	i := 0
	for i < len(buf) {
		if isObjectStart(buf, i) {
			if next <= i {
				next = nextObjectStart(buf, i+1)
			}
			obj := getObject(buf, i, next)
			if isObject(obj, -1) {
				obj.number = toInteger(obj.dict[0])
				*objects = append(*objects, obj)
				if obj.GetValue("/Type") == "/XRef" {
					xrefStream = obj
				}
				if contains(obj.dict, "stream") {
					// Skip the stream, as its bytes can look like an object:
					// to the endstream after its /Length, or else to the
					// first one before the next object, or to the next
					// object. The endstream was looked for to the end of the
					// PDF, and the objects after a stream with none were
					// not read.
					i = next
					length := toInteger(obj.GetValue("/Length"))
					if end := endstreamAfter(buf, obj.streamOffset, length, budget); end != -1 {
						i = end
					} else if end := indexOf(buf, "endstream", obj.streamOffset, next); end != -1 {
						i = end
					} else if end, after := streamPastNext(buf, obj.streamOffset, budget); end != -1 {
						// The next "number generation obj" is in the stream's
						// own bytes, as in an embedded PDF: the stream goes on
						// to the endstream and endobj that end it.
						obj.end = after
						i = end
					}
					continue
				}
			}
		} else if startsWith(buf, i, "trailer") {
			trailerOffset = i
		}
		i++
	}
	if trailerOffset != -1 {
		return getObjectAt(buf, trailerOffset)
	}
	return xrefStream
}

// streamPastNext returns the offset of the endstream that ends the stream at
// the offset, past the object start the scan found next, and the offset after
// the endobj that must follow it; or -1 and -1. It reads within what is left
// of the budget, so that a PDF of many streams with no endstream is not read
// to its end for each of them.
func streamPastNext(buf []byte, offset int, budget *decodeBudget) (int, int) {
	end := min(len(buf), offset+max(budget.readLeft, 0))
	found := endstreamOf(buf, offset, end)
	if found == -1 {
		budget.readLeft -= end - offset
		return -1, -1
	}
	budget.readLeft -= found - offset
	after := endobjAfter(buf, found)
	if after == -1 {
		return -1, -1
	}
	return found, after
}

// nextObjectStart returns the offset of the first "number generation obj"
// from the offset on, or the length of the PDF when there is none.
func nextObjectStart(buf []byte, off int) int {
	for i := off; i < len(buf); i++ {
		if isObjectStart(buf, i) {
			return i
		}
	}
	return len(buf)
}

// isObjectStart returns true when "number generation obj" starts at the
// offset, after white space or at the start of the PDF. An offset that is not
// at a number returns at once, as the white space after it was scanned at
// every offset of a run of white space.
func isObjectStart(buf []byte, off int) bool {
	if off > 0 && !isWhiteSpace(int(buf[off-1])) {
		return false
	}
	i := off
	for i < len(buf) && buf[i] >= '0' && buf[i] <= '9' {
		i++
	}
	if i == off {
		return false
	}
	j := i
	for j < len(buf) && isWhiteSpace(int(buf[j])) {
		j++
	}
	k := j
	for k < len(buf) && buf[k] >= '0' && buf[k] <= '9' {
		k++
	}
	m := k
	for m < len(buf) && isWhiteSpace(int(buf[m])) {
		m++
	}
	return j > i && k > j && m > k && startsWith(buf, m, "obj")
}

func startsWith(buf []byte, off int, str string) bool {
	if off+len(str) > len(buf) {
		return false
	}
	for i := 0; i < len(str); i++ {
		if buf[off+i] != str[i] {
			return false
		}
	}
	return true
}

// indexOf returns the offset of the first str from the offset from on that
// ends by the offset to, or -1.
func indexOf(buf []byte, str string, from, to int) int {
	for i := max(from, 0); i+len(str) <= min(to, len(buf)); i++ {
		if startsWith(buf, i, str) {
			return i
		}
	}
	return -1
}

// getStartXRef returns the offset after the last startxref, or -1 when there
// is none.
func (pdf *PDF) getStartXRef(buf []byte) int {
	for i := len(buf) - 9; i >= 0; i-- {
		if startsWith(buf, i, "startxref") {
			j := i + 9
			for j < len(buf) && isWhiteSpace(int(buf[j])) {
				j++
			}
			offset := 0
			k := j
			for k < len(buf) && buf[k] >= '0' && buf[k] <= '9' && offset <= 2147483647 {
				offset = offset*10 + int(buf[k]-'0')
				k++
			}
			if k > j && offset <= 2147483647 {
				return offset
			}
			return -1
		}
	}
	return -1
}

// addOutlineDict adds the outline dictionary and returns its object number.
// The bookmarks were numbered by toArrayList, level by level, and the object of
// a bookmark is that many objects after the outline dictionary.
func (pdf *PDF) addOutlineDict(toc *Bookmark) int {
	pdf.newObj()
	pdf.appendString("<<\n")
	pdf.appendString("/Type /Outlines\n")
	pdf.appendString("/First ")
	pdf.appendInteger(pdf.getObjNumber() + toc.getFirstChild().objNumber)
	pdf.appendString(" 0 R\n")
	pdf.appendString("/Last ")
	pdf.appendInteger(pdf.getObjNumber() + toc.getLastChild().objNumber)
	pdf.appendString(" 0 R\n")
	// The items that are visible: those of the first level, as the items with
	// children are closed.
	pdf.appendString("/Count ")
	pdf.appendInteger(len(toc.getChildren()))
	pdf.appendString("\n")
	pdf.appendString(">>\n")
	pdf.endObj()
	return pdf.getObjNumber()
}

// addOutlineItem adds an outline item for the bookmark, under the outline
// dictionary with the given object number.
func (pdf *PDF) addOutlineItem(outlines int, bm1 *Bookmark) {
	prev := 0
	if bm1.getPrevBookmark() != nil {
		prev = outlines + bm1.getPrevBookmark().objNumber
	}
	next := 0
	if bm1.getNextBookmark() != nil {
		next = outlines + bm1.getNextBookmark().objNumber
	}

	first := 0
	last := 0
	count := 0
	if len(bm1.getChildren()) > 0 {
		first = outlines + bm1.getFirstChild().objNumber
		last = outlines + bm1.getLastChild().objNumber
		// A closed item: the items that opening it would show.
		count = (-1) * len(bm1.getChildren())
	}

	pdf.newObj()
	pdf.appendString("<<\n")
	pdf.appendString("/Title ")
	pdf.appendTextString(bm1.GetTitle())
	pdf.appendString("\n")
	// The root of the bookmarks is the outline dictionary itself.
	pdf.appendString("/Parent ")
	pdf.appendInteger(outlines + bm1.GetParent().objNumber)
	pdf.appendString(" 0 R\n")
	if prev > 0 {
		pdf.appendString("/Prev ")
		pdf.appendInteger(prev)
		pdf.appendString(" 0 R\n")
	}
	if next > 0 {
		pdf.appendString("/Next ")
		pdf.appendInteger(next)
		pdf.appendString(" 0 R\n")
	}
	if first > 0 {
		pdf.appendString("/First ")
		pdf.appendInteger(first)
		pdf.appendString(" 0 R\n")
	}
	if last > 0 {
		pdf.appendString("/Last ")
		pdf.appendInteger(last)
		pdf.appendString(" 0 R\n")
	}
	if count != 0 {
		pdf.appendString("/Count ")
		pdf.appendInteger(count)
		pdf.appendString("\n")
	}
	if bm1.getDestination().pageObjNumber == 0 {
		// The page was not added: /Dest [0 0 R] went nowhere, and readers
		// refused the document (review of 12 October 2026, F8)
		pdf.fail("The bookmark " + bm1.GetTitle() + " is on a page that is not added to the PDF.")
	}
	pdf.appendString("/Dest [")
	pdf.appendInteger(bm1.getDestination().pageObjNumber)
	pdf.appendString(" 0 R /XYZ ")
	pdf.appendFloat32(bm1.getDestination().xPosition)
	pdf.appendString(" ")
	pdf.appendFloat32(bm1.getDestination().yPosition)
	pdf.appendString(" 0]\n")
	pdf.appendString(">>\n")
	pdf.endObj()
}

// AddObjects adds the specified objects to the PDF. The objects keep their
// numbers and are written as they are, so they are added before any font,
// image or page of this document, and an encrypted PDF cannot take them. A
// stamp, a group of optional content or the fade of an SVG gradient drawn on
// their pages is among them, added by Page.Complete. Their
// page tree is the page tree of this document, so it can have no pages of its
// own, before or after them, and it cannot be a PDF/UA or PDF/A document, as
// the pages were not made for its compliance. It records the mistake and
// returns it as an error, as it does when the objects have no root /Pages
// object.
func (pdf *PDF) AddObjects(objects []*PDFobj) error {
	for _, page := range pdf.pages {
		if page.mergedDict != nil {
			return pdf.fail("Merge and AddObjects cannot be used on the same PDF.")
		}
	}
	if pdf.compliance != compliance.PDF_1_7 {
		return pdf.fail("The objects of an existing PDF cannot be added to a PDF/UA or PDF/A document.")
	}
	if len(pdf.pages) > 0 {
		return pdf.fail("The objects of an existing PDF cannot be added to a PDF that has pages of its own.")
	}
	pagesObject := pdf.getPagesObject(objects)
	if pagesObject == nil {
		return pdf.fail("The objects have no root /Pages object.")
	}
	if err := pdf.checkObjects(objects); err != nil {
		return err
	}
	objNumber, err := strconv.Atoi(pagesObject.dict[0])
	if err != nil {
		return err
	}
	pdf.pagesObjNumber = objNumber
	// Its references take generation 0, as every object's does (review of
	// 20 October 2026): "7 1 R" named an object the PDF no longer had
	pdf.acroForm = generationZero(acroFormOf(objects))
	pdf.readInfo = infoOf(objects)
	completeFontObjects(objects)
	pdf.addObjectsToPDF(objects)
	return nil
}

// infoOf returns the dictionary of the information object of the objects, the
// one that the trailer's /Info names, or nil.
func infoOf(objects []*PDFobj) []string {
	for _, obj := range objects {
		if obj.info {
			tokens := objectValue(obj)
			if len(tokens) == 0 || tokens[0] != "<<" {
				return nil
			}
			return tokens
		}
	}
	return nil
}

// acroFormOf returns the value of the /AcroForm entry of the catalog of the
// objects, a dictionary or a reference to one, or nil. The objects keep their
// numbers, so a reference still names the same form.
func acroFormOf(objects []*PDFobj) []string {
	for _, obj := range objects {
		if obj.root {
			return slices.Clone(obj.valueTokens("/AcroForm"))
		}
	}
	return nil
}

// checkObjects refuses objects of a PDF that was read when writing them would
// break this document. They keep their numbers and are written as they are, so
// they have to come before the objects that this document numbers itself, and
// an encrypted document cannot take them.
func (pdf *PDF) checkObjects(objects []*PDFobj) error {
	if pdf.completed {
		return pdf.fail("The PDF was already completed.")
	}
	if pdf.encryption != nil {
		return pdf.fail("The objects of an existing PDF cannot be added to an encrypted PDF.")
	}
	// A number this document holds, written or only reserved, as that of a
	// font written at Complete, is taken (the review of 9 October 2026: a
	// font made before the objects were added took the number of one of them)
	for _, obj := range objects {
		if obj.number > 0 && obj.number <= len(pdf.objOffsets) {
			return pdf.fail("Add the objects of an existing PDF before fonts, images or pages " +
				"are added to the PDF: object " + strconv.Itoa(obj.number) + " is already taken.")
		}
	}
	return nil
}

// getPagesObject returns the root of the page tree: the node that the /Pages
// of the catalog names, the catalog that the trailer's /Root names, as MuPDF
// and pdf.js find it. A PDF can have another tree with no /Parent, before
// that one: one left from an earlier version of the document, as pdf.js tests
// it in issue19281, or the pages of an XFA form behind a tree of one page, in
// xfa_issue13556. Objects with no such catalog, like those of a PDF whose
// trailer is lost, have the first node with no /Parent as the root.
func (pdf *PDF) getPagesObject(objects []*PDFobj) *PDFobj {
	for _, obj := range objects {
		if obj.root {
			tokens := objectValue(obj)
			if i := dictEntryIndex(tokens, "/Pages"); i != -1 && isObjectReference(tokens, i+1) {
				pages := objectAt(objects, tokens[i+1])
				if pages != nil && dictEntryIndex(objectValue(pages), "/Kids") != -1 {
					return pages
				}
			}
			break
		}
	}
	for _, obj := range objects {
		if obj.GetValue("/Type") == "/Pages" && obj.GetValue("/Parent") == "" {
			return obj
		}
	}
	return nil
}

// GetPageObjects returns the page objects, each holding the entries it
// inherits from the page tree: /Resources, /MediaBox, /CropBox and /Rotate,
// which a PDF can write once on a node above the pages rather than on every
// page. A page that has an entry of its own keeps it, and the entries are
// added to the page the first time it is returned, so that GetPageSize and
// GetResourcesObject read what the page is.
func (pdf *PDF) GetPageObjects(objects []*PDFobj) []*PDFobj {
	pages := make([]*PDFobj, 0)
	if pagesObject := pdf.getPagesObject(objects); pagesObject != nil {
		pdf.getPageObjects(pagesObject, objects, &pages, make(map[int]bool), make(pageTreeNodes))
	}
	return pages
}

// The nodes of the page tree that were visited are skipped, as a node of a
// broken tree can list itself or a node above it as a kid. The tree is walked
// with a list of the kids still to visit, the last of them first, and not by
// recursion, as a tree of a hundred thousand nodes, one under the other,
// overflowed the stack of the other ports.
func (pdf *PDF) getPageObjects(
	root *PDFobj, objects []*PDFobj, pages *[]*PDFobj, visited map[int]bool, nodes pageTreeNodes) {
	stack := []*PDFobj{root}
	// A page that /Kids lists again is returned again, but has its entries
	// added once: one page of 2,000 fonts listed 2,000 times copied the page
	// at each, 5 seconds for a file of 35 KB (review of 12 October 2026, R5).
	prepared := make(map[*PDFobj]bool)
	for first := true; len(stack) > 0; first = false {
		obj := stack[len(stack)-1]
		stack = stack[:len(stack)-1]
		// The root is a node, whatever it is.
		if !first && (prepared[obj] || isPageObject(obj) || (!visited[obj.number] && typeLeaf(obj))) {
			if !prepared[obj] {
				prepared[obj] = true
				addInheritedEntries(obj, objects, nodes)
				resolveMediaBox(obj, objects)
				delete(nodes, obj) // A broken tree can have a page as a node.
			}
			*pages = append(*pages, obj)
			continue
		}
		if visited[obj.number] {
			continue
		}
		visited[obj.number] = true
		kids := getKids(obj, objects)
		for i := len(kids) - 1; i >= 0; i-- {
			if kids[i] >= 1 && kids[i] <= len(objects) { // A kid that the document has.
				stack = append(stack, objects[kids[i]-1])
			}
		}
	}
}

// typeLeaf gives a dictionary in the page tree with no /Type and no /Kids the
// /Type /Page it is, which is required but which other programs leave out, and
// returns true then: the PDF had no pages, with no error (review of 30 October
// 2026, B3).
func typeLeaf(obj *PDFobj) bool {
	value := objectValueTokens(obj)
	if len(value) == 0 || value[0] != "<<" ||
		dictEntryIndex(value, "/Type") != -1 || dictEntryIndex(value, "/Kids") != -1 {
		return false
	}
	obj.dict = insertArrayAt(obj.dict, []string{"/Type", "/Page"}, slices.Index(obj.dict, "<<")+1)
	return true
}

// getKids returns the object numbers of the /Kids of the node, which can be an
// array that is an object of its own, "/Kids 5 0 R".
func getKids(node *PDFobj, objects []*PDFobj) []int {
	kids := node.getObjectNumbers("/Kids")
	if i := node.entryIndexOf("/Kids"); i != -1 && isObjectReference(node.dict, i+1) && len(kids) == 1 {
		if array := objectNumbered(objects, kids[0]); array != nil {
			if tokens := objectValueTokens(array); len(tokens) > 0 && tokens[0] == "[" {
				kids = []int{}
				for j := 1; isObjectReference(tokens, j); j += 3 {
					number, _ := strconv.Atoi(tokens[j])
					kids = append(kids, number)
				}
			}
		}
	}
	return kids
}

// addInheritedEntries adds to the page the entries it inherits from the page
// tree and does not have itself. A page of another program's PDF often
// carries no /MediaBox or /Resources of its own, and Read gives the objects
// as the file has them, so the page holds what it is only after this.
func addInheritedEntries(page *PDFobj, objects []*PDFobj, nodes pageTreeNodes) {
	open := slices.Index(page.dict, "<<")
	if open == -1 {
		return
	}
	for _, key := range inheritedKeys {
		if dictEntryIndex(objectValue(page), key) != -1 {
			continue // An entry of its own.
		}
		node, value := inheritedPageEntry(page, key, objects, nodes)
		if sharedInherited(key, value) {
			page.inheritedResources = value
			page.inheritedFrom = node.number
		} else if value != nil {
			page.dict = insertArrayAt(page.dict, append([]string{key}, value...), open+1)
		}
	}
}

// resolveMediaBox writes the /MediaBox of the page as the array of numbers it
// is, when it is an object of its own, "/MediaBox 4 0 R", or holds references
// to its numbers, "[4 0 R 5 0 R 6 0 R 7 0 R]", so that GetPageSize reads it.
// A box that is not four numbers then is left as it is: a reference to
// anything else, like the page itself, would grow the page each time it is
// read.
func resolveMediaBox(page *PDFobj, objects []*PDFobj) {
	open := slices.Index(page.dict, "<<")
	if open == -1 {
		return
	}
	i := dictEntryIndex(page.dict[open:], "/MediaBox")
	if i == -1 {
		return
	}
	start := open + i + 1
	end := open + dictValueEnd(page.dict[open:], i+1)
	value := page.dict[start:end]
	// A box is 6 tokens, its numbers and its brackets, and an object it
	// refers to of more is not read: a page tree of 1,000 pages over an
	// array of a million numbers, a PDF of 2 MB, copied the array for each
	// page, 15 GB in Go (review of 12 October 2026, N1).
	if isObjectReference(value, 0) {
		number, _ := strconv.Atoi(value[0])
		obj := objectNumbered(objects, number)
		if obj == nil || len(objectValueTokens(obj)) > 6 {
			return
		}
		value = objectValueTokens(obj)
	}
	if len(value) == 0 || value[0] != "[" || len(value) > 16 {
		return
	}
	box := []string{}
	for j := 0; j < len(value); j++ {
		if isObjectReference(value, j) {
			number, _ := strconv.Atoi(value[j])
			obj := objectNumbered(objects, number)
			if obj == nil || len(objectValueTokens(obj)) > 6 {
				return
			}
			box = append(box, objectValueTokens(obj)...)
			j += 2
		} else {
			box = append(box, value[j])
		}
		if len(box) > 6 {
			return
		}
	}
	if len(box) != 6 || box[0] != "[" || box[5] != "]" {
		return
	}
	for _, number := range box[1:5] {
		if _, err := strconv.ParseFloat(number, 64); err != nil || !isDecimalNumber(number) {
			return
		}
	}
	// A box of numbers already, as on a second call, is left as it is: the
	// objects are only read then (review of 17 October 2026).
	if !slices.Equal(box, page.dict[start:end]) {
		page.dict = slices.Concat(page.dict[:start], box, page.dict[end:])
	}
}

func isPageObject(obj *PDFobj) bool {
	isPage := false
	for i, token1 := range obj.dict {
		if token1 == "/Type" && i+1 < len(obj.dict) && obj.dict[i+1] == "/Page" {
			isPage = true
		}
	}
	return isPage
}

// addExtGStates adds the entries of the /ExtGState dictionary of the
// resources, which can be an object of its own, with the names that an earlier
// page did not add.
func (pdf *PDF) addExtGStates(resources *PDFobj, objects []*PDFobj) {
	entries := pdf.getResourceEntries(resources, "/ExtGState", objects)
	i := 0
	for i < len(entries) {
		// The value after the name is a dictionary, a reference or one token.
		end := i + 1
		if end < len(entries) && entries[end] == "<<" {
			level := 0
			for {
				token1 := entries[end]
				end++
				if token1 == "<<" {
					level++
				} else if token1 == ">>" {
					level--
				}
				if level <= 0 || end >= len(entries) {
					break
				}
			}
		} else if end+2 < len(entries) && entries[end+2] == "R" {
			end += 3
		} else {
			end = min(end+1, len(entries))
		}
		if _, ok := pdf.importedExtGStateNames[entries[i]]; !ok {
			pdf.importedExtGStateNames = imported(pdf.importedExtGStateNames, entries[i], len(pdf.importedExtGStates))
			pdf.importedExtGStates = append(pdf.importedExtGStates, entries[i:end]...)
		} else {
			pdf.checkImportedName(pdf.importedExtGStates, pdf.importedExtGStateNames, entries[i:end])
		}
		i = end
	}
}

func (pdf *PDF) getFontObjects(resources *PDFobj, objects []*PDFobj) []*PDFobj {
	fonts := make([]*PDFobj, 0)
	// The /Font dictionary holds one "/Name number 0 R" entry per font, and can
	// be an object of its own. Every entry is written to the resources object,
	// so every font it names is collected here.
	entries := pdf.getResourceEntries(resources, "/Font", objects)
	i := 0
	for i < len(entries) {
		token1 := entries[i]
		if strings.HasPrefix(token1, "/") && i+3 < len(entries) && entries[i+3] == "R" {
			// Pages can carry separate resource dictionaries that name the same
			// fonts. They are merged into one /Font dictionary here, so a name
			// that is already present must not be added twice.
			if _, ok := pdf.importedFontNames[token1]; !ok {
				pdf.importedFontNames = imported(pdf.importedFontNames, token1, len(pdf.importedFonts))
				pdf.importedFonts = append(pdf.importedFonts, entries[i:i+4]...)
				if objNumber := toInteger(entries[i+1]); objNumber > 0 && objNumber <= len(objects) {
					fonts = append(fonts, objects[objNumber-1])
				}
			} else {
				pdf.checkImportedName(pdf.importedFonts, pdf.importedFontNames, entries[i:i+4])
			}
			i += 4
			continue
		}
		pdf.importedFonts = append(pdf.importedFonts, token1)
		i++
	}
	return fonts
}

// checkImportedName records the mistake when a name that an earlier page added
// to the resources has another value on this page, the entry: the pages of this
// document share one resources dictionary, where the name has the value of the
// first page, and the content of this page, drawn with DrawContents, would draw
// the resource of the first page.
func (pdf *PDF) checkImportedName(imported []string, names map[string]int, entry []string) {
	i, ok := names[entry[0]]
	if !ok || slices.Equal(imported[i+1:min(i+len(entry), len(imported))], entry[1:]) {
		return
	}
	pdf.fail("The pages of the PDF use the name " + entry[0] + " for different resources, " +
		"and the pages of this document share one resources dictionary.")
}

// imported records where the name starts in its list of imported entries,
// making the map at its first name.
func imported(names map[string]int, name string, at int) map[string]int {
	if names == nil {
		names = make(map[string]int)
	}
	names[name] = at
	return names
}

// resourceEntryObject returns the number of the object that is the
// sub-dictionary of the resources, like /Font, when it is an object of its
// own, or 0.
func resourceEntryObject(resources *PDFobj, name string) int {
	dict := resources.GetDict()
	i := slices.Index(dict, name) + 1
	if i == 0 || !isObjectReference(dict, i) {
		return 0
	}
	number, err := strconv.Atoi(dict[i])
	if err != nil {
		return 0
	}
	return number
}

// getResourceEntries returns the entries of a sub-dictionary of the resources,
// like /XObject, without the brackets around them. The sub-dictionary can also
// be an object of its own.
func (pdf *PDF) getResourceEntries(resources *PDFobj, name string, objects []*PDFobj) []string {
	entries := make([]string, 0)
	dict := resources.GetDict()
	i := slices.Index(dict, name) + 1
	if i == 0 || i >= len(dict) {
		return entries
	}
	if isInteger(dict[i]) { // "/XObject 12 0 R"
		objNumber, err := strconv.Atoi(dict[i])
		if err != nil || objNumber < 1 || objNumber > len(objects) {
			return entries
		}
		dict = objects[objNumber-1].GetDict()
		i = slices.Index(dict, "<<")
		if i == -1 {
			return entries
		}
	}
	if dict[i] != "<<" {
		return entries
	}
	level := 1
	for i++; i < len(dict); i++ {
		token1 := dict[i]
		if token1 == "<<" {
			level++
		} else if token1 == ">>" {
			level--
			if level == 0 {
				break
			}
		}
		entries = append(entries, token1)
	}
	return entries
}

func isInteger(token1 string) bool {
	if token1 == "" {
		return false
	}
	for _, c := range token1 {
		if c < '0' || c > '9' {
			return false
		}
	}
	return true
}

// getReferences returns the numbers of the objects that "number 0 R"
// references in the tokens refer to. A number that is too large for an int of
// 32 bits is left out, as in the other ports.
func (pdf *PDF) getReferences(tokens []string) []int {
	numbers := make([]int, 0)
	for i := 0; i+2 < len(tokens); i++ {
		if tokens[i+2] == "R" && isInteger(tokens[i]) && isInteger(tokens[i+1]) {
			if objNumber := toInteger(tokens[i]); objNumber >= 0 {
				numbers = append(numbers, objNumber)
			}
			i += 2
		}
	}
	return numbers
}

// addObjectTree collects the object with the given number and every object it
// refers to, directly or through other objects, like the color space of an
// image or the resources of a form XObject. The page tree is not followed.
// The objects are found with a list of the numbers still to visit, and not by
// recursion, as a chain of a hundred thousand objects, each referring to the
// next, overflowed the stack of the other ports.
func (pdf *PDF) addObjectTree(
	objNumber int, objects []*PDFobj, numbers map[int]bool, resources []*PDFobj) []*PDFobj {
	stack := []int{objNumber}
	for len(stack) > 0 {
		number := stack[len(stack)-1]
		stack = stack[:len(stack)-1]
		if number <= 0 || number > len(objects) || numbers[number] {
			continue
		}
		numbers[number] = true
		obj := objects[number-1]
		objType := obj.GetValue("/Type")
		if len(obj.dict) == 0 || objType == "/Page" || objType == "/Pages" || objType == "/Catalog" {
			continue
		}
		resources = append(resources, obj)
		references := pdf.getReferences(obj.dict)
		for i := len(references) - 1; i >= 0; i-- {
			stack = append(stack, references[i])
		}
	}
	return resources
}

// addXObjects collects the images and forms in the /XObject resources, with
// the objects they use, and adds their names to the resources object.
func (pdf *PDF) addXObjects(
	resObj *PDFobj, objects []*PDFobj, numbers map[int]bool, resources []*PDFobj) []*PDFobj {
	entries := pdf.getResourceEntries(resObj, "/XObject", objects)
	i := 0
	for i < len(entries) {
		token1 := entries[i]
		if strings.HasPrefix(token1, "/") && i+3 < len(entries) && entries[i+3] == "R" {
			// Like the fonts, a name that an earlier page added is kept.
			if _, ok := pdf.importedXObjectNames[token1]; !ok {
				pdf.importedXObjectNames = imported(pdf.importedXObjectNames, token1, len(pdf.importedXObjects))
				pdf.importedXObjects = append(pdf.importedXObjects, entries[i:i+4]...)
				resources = pdf.addObjectTree(toInteger(entries[i+1]), objects, numbers, resources)
			} else {
				pdf.checkImportedName(pdf.importedXObjects, pdf.importedXObjectNames, entries[i:i+4])
			}
			i += 4
		} else {
			i++
		}
	}
	return resources
}

// AddResourceObjects adds the fonts, images and graphics states used by the
// pages to this document. The objects keep their numbers and are written as
// they are, so they are added before any font, image or page of this document,
// and an encrypted PDF cannot take them: the mistake is recorded, and Complete
// returns it.
func (pdf *PDF) AddResourceObjects(objects []*PDFobj) {
	if pdf.checkObjects(objects) != nil {
		return
	}
	completeFontObjects(objects)
	resources := make([]*PDFobj, 0)
	numbers := make(map[int]bool)

	pages := pdf.GetPageObjects(objects)
	// A page that /Kids lists again has its resources added once, and so
	// have pages that share them, as an object of their own or from a node
	// of the page tree: one page listed 2,000 times over 2,000 fonts took
	// two minutes (review of 11 October 2026, #35), and 4,000 pages of one
	// resources object of 4,000 fonts allocated 4.8 GB in Go (review of
	// 12 October 2026, R8). The resources are known by the number of the
	// object that holds them: the resources object, the page or the node.
	done := make(map[*PDFobj]bool, len(pages))
	added := make(map[int]bool)
	addedEntries := make(map[string]map[int]bool)
	for _, page := range pages {
		if done[page] {
			continue
		}
		done[page] = true
		resObj := page.GetResourcesObject(objects)
		if resObj == nil {
			continue // A page without resources of its own.
		}
		holder := resObj.number
		if page.inheritedResources != nil {
			holder = page.inheritedFrom
		}
		if holder > 0 && added[holder] {
			continue
		}
		added[holder] = true
		// A /Font, /XObject or /ExtGState dictionary that is an object of its
		// own is added once too: small resources of each page that refer to
		// one /Font dictionary of 4,000 fonts, 4,000 pages in a PDF of 1 MB,
		// copied it for each page, 4.6 GB in Go (review of 12 October 2026,
		// N2).
		newEntries := func(name string) bool {
			number := resourceEntryObject(resObj, name)
			if number == 0 {
				return true
			}
			if addedEntries[name][number] {
				return false
			}
			if addedEntries[name] == nil {
				addedEntries[name] = make(map[int]bool)
			}
			addedEntries[name][number] = true
			return true
		}
		// A font is copied with every object that it refers to: its descriptor
		// and font file, and also the widths, the encoding and the other
		// entries that can be objects of their own.
		if newEntries("/Font") {
			for _, font := range pdf.getFontObjects(resObj, objects) {
				resources = pdf.addObjectTree(font.number, objects, numbers, resources)
			}
		}
		if newEntries("/XObject") {
			resources = pdf.addXObjects(resObj, objects, numbers, resources)
		}
		if newEntries("/ExtGState") {
			pdf.addExtGStates(resObj, objects)
			// The /ExtGState entries are copied as they are, so the objects
			// that they refer to have to be copied too.
			for _, objNumber := range pdf.getReferences(pdf.getResourceEntries(resObj, "/ExtGState", objects)) {
				resources = pdf.addObjectTree(objNumber, objects, numbers, resources)
			}
		}
	}
	sort.SliceStable(resources, func(i, j int) bool {
		return resources[i].number < resources[j].number
	})

	// An object can be collected twice, like a font that a form XObject uses
	// too, and must be written once.
	unique := make([]*PDFobj, 0, len(resources))
	for _, obj := range resources {
		if len(unique) == 0 || unique[len(unique)-1].number != obj.number {
			unique = append(unique, obj)
		}
	}
	pdf.addObjectsToPDF(unique)
}

// addReadDestinations makes the destinations added to a page read from a PDF
// known to this PDF, which writes the page under the number: a copy of each,
// as the page can be merged again or into another PDF. The first of a name is
// the one a link goes to, as it is for the pages of this document. A
// bookmark's destination, which only its bookmark uses, is left as it was.
func (pdf *PDF) addReadDestinations(page *PDFobj, number int) {
	for _, destination := range page.destinations {
		if !destination.bookmark && pdf.destinations[destination.name] == nil {
			copied := *destination
			copied.pageObjNumber = number
			pdf.destinations[destination.name] = &copied
		}
	}
}

func (pdf *PDF) addObjectsToPDF(objects []*PDFobj) {
	for _, obj := range objects {
		if obj.group != nil {
			// A group drawn on pages that were read, listed in the /OCProperties
			pdf.readGroups = append(pdf.readGroups,
				ocgObject{objNumber: obj.number, name: obj.group.name, visible: obj.group.visible})
		}
		pdf.addReadDestinations(obj, obj.number)
		if obj.annotation != nil {
			// Its number stays taken for the annotation, written at Complete.
			obj.annotation.readNumber = obj.number
			pdf.readAnnots = append(pdf.readAnnots, obj.annotation)
			pdf.setObjOffset(obj.number, 0)
			continue
		}
		obj.dict = generationZero(obj.dict)
		if len(obj.dict) == 0 && obj.stream == nil {
			// A number that the PDF that was read has no object for stays a
			// free entry of the cross-reference table.
			continue
		}
		if obj.offset == 0 {
			// Create new object.
			pdf.setObjOffset(obj.number, pdf.byteCount)
			pdf.appendInteger(obj.number)
			pdf.appendString(" 0 obj\n")
			if obj.dict != nil {
				for _, token1 := range obj.dict {
					pdf.appendString(token1)
					pdf.appendString(" ")
				}
			}
			if obj.stream != nil {
				if len(obj.dict) == 0 {
					pdf.appendString("<< /Length ")
					pdf.appendInteger(len(obj.stream))
					pdf.appendString(" >>")
				}
				pdf.appendString("\nstream\n")
				pdf.appendByteArray(obj.stream)
				pdf.appendString("\nendstream\n")
			}
			pdf.appendString("endobj\n")
		} else {
			pdf.setObjOffset(obj.number, pdf.byteCount)
			n := len(obj.dict)
			var token1 string
			for i := 0; i < n; i++ {
				token1 = obj.dict[i]
				pdf.appendString(token1)
				if i < (n - 1) {
					pdf.appendString(" ")
				} else {
					pdf.appendString("\n")
				}
			}
			if obj.stream != nil {
				pdf.appendByteArray(obj.stream)
				pdf.appendString("\nendstream\n")
			}
			if token1 != "endobj" {
				pdf.appendString("endobj\n")
			}
		}
	}
}

// generationZero returns the tokens with the generation of each object and
// each reference 0, "1 1 obj" as "1 0 obj" and "2 1 R" as "2 0 R", as the
// cross-reference table writes every generation as 0 and Merge renumbers to
// it: a PDF whose objects had another generation lost its pages, as a reader
// found none at the generation the references asked for (review of
// 11 October 2026, #4). The tokens themselves when none is another.
func generationZero(dict []string) []string {
	var zeroed []string
	for i := 0; i+2 < len(dict); i++ {
		if (dict[i+2] == "R" || dict[i+2] == "obj") && dict[i+1] != "0" &&
			isInteger(dict[i]) && isInteger(dict[i+1]) {
			if zeroed == nil {
				zeroed = slices.Clone(dict)
			}
			zeroed[i+1] = "0"
		}
	}
	if zeroed == nil {
		return dict
	}
	return zeroed
}

func (pdf *PDF) appendInteger(value int) {
	pdf.scratch = strconv.AppendInt(pdf.scratch[:0], int64(value), 10)
	pdf.appendByteArray(pdf.scratch)
}

func (pdf *PDF) appendFloat32(f float32) {
	if !fastfloat.IsWritable(f) {
		// The misuse is recorded, and the number is written all the same:
		// fastfloat writes 0 for it, so the object keeps its syntax, as in
		// the other ports.
		pdf.fail(notWritable)
	}
	pdf.scratch = fastfloat.Append(pdf.scratch[:0], f)
	pdf.appendByteArray(pdf.scratch)
}

// The append functions keep the first error of the writer for Complete to
// return, as the other ports let the exception of their stream propagate.
// After %%EOF they write nothing: an image made after Complete was written
// after it, into the writer of the caller (review of 12 October 2026, F14).
func (pdf *PDF) appendString(s string) {
	if pdf.ended {
		pdf.fail("The PDF was already completed.")
		return
	}
	if _, err := pdf.writer.WriteString(s); err != nil && pdf.err == nil {
		pdf.err = err
	}
	pdf.byteCount += int64(len(s))
}

func (pdf *PDF) appendByte(b byte) {
	if pdf.ended {
		pdf.fail("The PDF was already completed.")
		return
	}
	if err := pdf.writer.WriteByte(b); err != nil && pdf.err == nil {
		pdf.err = err
	}
	pdf.byteCount++
}

func (pdf *PDF) appendByteArray(buf []byte) {
	if pdf.ended {
		pdf.fail("The PDF was already completed.")
		return
	}
	if _, err := pdf.writer.Write(buf); err != nil && pdf.err == nil {
		pdf.err = err
	}
	pdf.byteCount += int64(len(buf))
}
