// main.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package main

import (
	"fmt"
	"log"
	"strconv"
	"time"

	pdfjet "github.com/edragoev1/pdfjet/v9/src"
	"github.com/edragoev1/pdfjet/v9/src/IBMPlexSans"
	"github.com/edragoev1/pdfjet/v9/src/color"
	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/letter"
	"github.com/edragoev1/pdfjet/v9/src/structelem"
)

// Example14 draws paragraphs of styled text with the Text component on Letter paper.
func Example14() {
	pdf, err := pdfjet.NewPDFFile("Example_14.pdf")
	if err != nil {
		log.Fatal(err)
	}
	pdf.SetCompliance(compliance.PDF_A_3A_UA_1)
	pdf.SetTitle("Paragraphs in a Text Frame")

	f1 := pdfjet.NewFontFromFile(pdf, IBMPlexSans.Regular)
	f1.SetSize(10.0)

	f2 := pdfjet.NewFontFromFile(pdf, IBMPlexSans.Bold)
	f2.SetSize(10.0)

	f3 := pdfjet.NewFontFromFile(pdf, IBMPlexSans.Italic)
	f3.SetSize(10.0)

	page := pdfjet.NewPage(pdf, letter.Portrait())

	paragraphs := make([]*pdfjet.Paragraph, 0)

	paragraph := pdfjet.NewParagraph()
	paragraph.Add(pdfjet.NewTextLine(f1,
		"The small business centres offer practical resources, from step-by-step info on setting up your business to sample business plans to a range of business-related articles and books in our resource libraries.").SetUnderline(true))
	paragraph.Add(pdfjet.NewTextLine(f2, "This text is bold!").SetTextColor(color.Blue))
	paragraphs = append(paragraphs, paragraph)

	paragraph = pdfjet.NewParagraph()
	paragraph.Add(pdfjet.NewTextLine(f1,
		"The centres also offer free one-on-one consultations with business advisors who can review your business plan and make recommendations to improve it.").SetUnderline(true))
	paragraph.Add(pdfjet.NewTextLine(f3, "This text is using italic font.").SetTextColor(color.Green))
	paragraphs = append(paragraphs, paragraph)

	// The two paragraphs are a numbered list. The number of a paragraph is
	// its label, which the text frame draws to the left of it and reads
	// before it.
	paragraphNumber := 1
	for _, p := range paragraphs {
		p.SetListLabel(pdfjet.NewTextLine(f2, strconv.Itoa(paragraphNumber)+"."), 15.0)
		paragraphNumber++
	}

	text := pdfjet.NewTextFrameFromParagraphs(paragraphs)
	text.SetLocation(70.0, 50.0)
	text.SetWidth(500.0)
	text.SetBorders(true)
	text.SetBorderColor(color.Blue)
	text.DrawOn(page)

	colorMap := make(map[string]int32)
	colorMap["Physics"] = color.Firebrick
	colorMap["physics"] = color.Firebrick
	colorMap["Experimentation"] = color.Sienna
	colorMap["science"] = color.Blue
	paragraphs = pdfjet.ParagraphsFromFile(f1, "resources/data/physics.txt")
	// The paragraphs under each heading are a numbered list. The number of a
	// paragraph is its label, which the text frame draws to the left of it
	// and reads before it.
	paragraphNumber = 1
	for _, p := range paragraphs {
		if p.StartsWith("**") {
			p.SetStructureType(structelem.H1)
			p.GetTextLines()[0].SetFont(f2).SetFontSize(24.0)
			p.GetTextLines()[0].SetTextColor(color.Navy)
			paragraphNumber = 1
		} else {
			p.SetTextColor(color.DimGray)
			p.SetHighlightColors(colorMap)
			p.SetListLabel(pdfjet.NewTextLine(f2, strconv.Itoa(paragraphNumber)+"."), 15.0)
			paragraphNumber++
		}
	}

	text = pdfjet.NewTextFrameFromParagraphs(paragraphs)
	text.SetLocation(70.0, 150.0)
	text.SetWidth(500.0)
	text.SetBorders(true)
	text.SetBorderColor(color.Blue)
	text.DrawOn(page)

	// The rule beside each paragraph reaches from its top to its bottom,
	// which the frame knows only after it has drawn it.
	for _, p := range paragraphs {
		if !p.StartsWith("**") {
			pdfjet.NewLine(
				p.GetX1()-3.0, p.GetY1(), p.GetX1()-3.0, p.GetY2()).SetStrokeColor(color.Navy).SetStrokeWidth(1.0).
				DrawOn(page)
		}
	}

	if err := pdf.Complete(); err != nil {
		log.Fatal(err)
	}
}

func main() {
	time0 := time.Now().UnixMilli()
	Example14()
	time1 := time.Now().UnixMilli()
	fmt.Printf("Example_14 => %4d ms\n", time1-time0)
}
