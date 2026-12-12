// main.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package main

import (
	"fmt"
	"log"
	"os"
	"regexp"
	"strconv"
	"strings"
	"time"

	pdfjet "github.com/edragoev1/pdfjet/v9/src"
	"github.com/edragoev1/pdfjet/v9/src/alignment"
	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/content"
	"github.com/edragoev1/pdfjet/v9/src/letter"
	"github.com/edragoev1/pdfjet/v9/src/structelem"
)

var (
	partRe    = regexp.MustCompile(`^PART [IVX]+$`)
	chapterRe = regexp.MustCompile(`^[IVXL]+\.$`)
	blockRe   = regexp.MustCompile(`\n\s*\n`)
)

// Example17 sets a whole novel, "The Idiot" by Fyodor Dostoyevsky, on
// landscape Letter pages of two columns that a TextFrame flows into: a title
// page, each part on a new page and each chapter at the top of a column, with
// the words in italics and a number on every page. The fonts are made from two
// variable fonts, Source Serif 4 Roman and Italic, at weight 350, a little
// lighter than Regular, and at the optical size of the 16 points they are set
// at, with the font's ligatures and kerning. The time it prints is the time
// PDFjet takes to set the 241,527 words of resources/data/the-idiot.txt.
func Example17() {
	pdf, err := pdfjet.NewPDFFile("Example_17.pdf")
	if err != nil {
		log.Fatal(err)
	}
	pdf.SetCompliance(compliance.PDF_A_3A_UA_1)
	pdf.SetTitle("The Idiot")
	pdf.SetAuthor("Fyodor Dostoyevsky")

	// A PDF holds static fonts only: each VariableFont makes the instances
	// asked for, static fonts, from one file of CFF2 outlines.
	roman := variableFont("examples/fonts/SourceSerif4/SourceSerif4Variable-Roman.otf")
	italics := variableFont("examples/fonts/SourceSerif4/SourceSerif4Variable-Italic.otf")
	regular := newFont(pdf, roman, 350.0, 16.0)
	italic := newFont(pdf, italics, 350.0, 16.0)
	semiBold := newFont(pdf, roman, 600.0, 24.0)
	regular.SetSize(16.0)
	italic.SetSize(16.0)

	pages := make([]*pdfjet.Page, 0)

	// The title page.
	title := []*pdfjet.Paragraph{
		centered(pdfjet.NewTextLine(semiBold, "The Idiot").SetFontSize(48.0), structelem.H1),
		centered(pdfjet.NewTextLine(regular, "Fyodor Dostoyevsky").SetFontSize(24.0), structelem.P),
		centered(pdfjet.NewTextLine(italic, "Translated by Eva Martin"), structelem.P),
	}
	titleFrame := pdfjet.NewTextFrameFromParagraphs(title)
	titleFrame.SetLocation(54.0, 200.0)
	titleFrame.SetWidth(684.0).SetParagraphGap(24.0)
	titleFrame.DrawOnPages(pdf, &pages, letter.Landscape())
	titlePages := len(pages)

	// The novel: parts begin with "PART I" and chapters with their number,
	// "I.", and the paragraphs are separated by an empty line.
	cols := &columns{pdf: pdf, pages: &pages}
	var chapter []*pdfjet.Paragraph
	part := false
	for _, block := range blockRe.Split(content.OfTextFile("resources/data/the-idiot.txt"), -1) {
		text := strings.Join(strings.Fields(block), " ")
		if partRe.MatchString(text) {
			cols.draw(chapter, part)
			chapter = []*pdfjet.Paragraph{
				centered(pdfjet.NewTextLine(semiBold, text).SetFontSize(24.0), structelem.H1),
			}
			part = true
		} else if chapterRe.MatchString(text) {
			if len(chapter) > 1 {
				cols.draw(chapter, part)
				chapter = nil
				part = false
			}
			chapter = append(chapter,
				centered(pdfjet.NewTextLine(semiBold, text).SetFontSize(20.0), structelem.H2))
		} else if text != "" {
			chapter = append(chapter, paragraph(text, regular, italic))
		}
	}
	cols.draw(chapter, part)

	// A number at the foot of every page but the title page.
	for i := titlePages; i < len(pages); i++ {
		number := pdfjet.NewTextLine(regular, strconv.Itoa(i-titlePages+1))
		number.SetFontSize(12.0)
		pages[i].AddFooterOffsetBy(number, 30.0)
	}
	pdf.AddPages(pages)
	if err := pdf.Complete(); err != nil {
		log.Fatal(err)
	}
}

func variableFont(path string) *pdfjet.VariableFont {
	file, err := os.ReadFile(path)
	if err != nil {
		log.Fatal(err)
	}
	vf, err := pdfjet.NewVariableFont(file)
	if err != nil {
		log.Fatal(err)
	}
	return vf
}

// newFont returns the instance of the variable font at the weight and the
// optical size, with its ligatures, fi, fl, ffi and the others, and kerning,
// pairs such as "Te", "Yo" and "r." drawn closer, as the designer spaced them.
func newFont(pdf *pdfjet.PDF, vf *pdfjet.VariableFont, weight, opticalSize float32) *pdfjet.Font {
	font, err := vf.NewFont(pdf, map[string]float32{"wght": weight, "opsz": opticalSize})
	if err != nil {
		log.Fatal(err)
	}
	font.SetLigatures(true)
	font.SetKernPairs(true)
	return font
}

// columns are the two columns of the pages of the novel, which a chapter is
// drawn into from the top of the next column, and a part from the top of a new
// page.
type columns struct {
	pdf    *pdfjet.PDF
	pages  *[]*pdfjet.Page
	page   *pdfjet.Page
	column int
}

func (c *columns) draw(chapter []*pdfjet.Paragraph, newPage bool) {
	if chapter == nil {
		return
	}
	if newPage {
		c.page = nil
	}
	frame := pdfjet.NewTextFrameFromParagraphs(chapter)
	frame.SetWidth(324.0).SetHeight(506.0).SetParagraphGap(8.0)
	for frame.HasMoreText() {
		c.column++
		if c.page == nil || c.column == 2 {
			c.page = pdfjet.NewPageDetached(c.pdf, letter.Landscape())
			*c.pages = append(*c.pages, c.page)
			c.column = 0
		}
		frame.SetLocation(54.0+360.0*float32(c.column), 54.0)
		frame.DrawOn(c.page)
	}
}

func centered(textLine *pdfjet.TextLine, structureType structelem.StructElem) *pdfjet.Paragraph {
	return pdfjet.NewParagraph().Add(textLine).SetTextAlignment(alignment.Center).
		SetStructureType(structureType)
}

// paragraph returns a left-aligned paragraph of the text, in which _underscores_
// mark the words in italics. A word in italics is set in italics whole, with
// the punctuation around it, since a paragraph puts a space between its text
// lines.
func paragraph(text string, regular, italic *pdfjet.Font) *pdfjet.Paragraph {
	p := pdfjet.NewParagraph().SetTextAlignment(alignment.Left)
	var run strings.Builder
	runItalic := false
	inItalic := false
	fontOf := func(isItalic bool) *pdfjet.Font {
		if isItalic {
			return italic
		}
		return regular
	}
	for _, word := range strings.Split(text, " ") {
		wordItalic := inItalic || strings.Contains(word, "_")
		for _, ch := range word {
			if ch == '_' {
				inItalic = !inItalic
			}
		}
		if run.Len() > 0 && wordItalic != runItalic {
			p.Add(pdfjet.NewTextLine(fontOf(runItalic), run.String()))
			run.Reset()
		}
		if run.Len() > 0 {
			run.WriteByte(' ')
		}
		run.WriteString(strings.ReplaceAll(word, "_", ""))
		runItalic = wordItalic
	}
	if run.Len() > 0 {
		p.Add(pdfjet.NewTextLine(fontOf(runItalic), run.String()))
	}
	return p
}

func main() {
	time0 := time.Now().UnixMilli()
	Example17()
	time1 := time.Now().UnixMilli()
	fmt.Printf("Example_17 => %4d ms\n", time1-time0)
}
