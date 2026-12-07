// main.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package main

import (
	"fmt"
	"log"
	"time"

	pdfjet "github.com/edragoev1/pdfjet/v9/src"
	"github.com/edragoev1/pdfjet/v9/src/IBMPlexSans"
	"github.com/edragoev1/pdfjet/v9/src/color"
	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/content"
	"github.com/edragoev1/pdfjet/v9/src/letter"
	"github.com/edragoev1/pdfjet/v9/src/structelem"
)

// Example01 demonstrates creating a PDF with multilingual text blocks
func Example01() {
	pdf, err := pdfjet.NewPDFFile("Example_01.pdf")
	if err != nil {
		log.Fatal(err)
	}
	pdf.SetCompliance(compliance.PDF_A_3A_UA_1)
	// pdf.SetCompliance(compliance.PDF_A_1A)
	// pdf.SetCompliance(compliance.PDF_A_1B)
	// pdf.SetCompliance(compliance.PDF_A_2A)
	// pdf.SetCompliance(compliance.PDF_A_2B)
	// pdf.SetCompliance(compliance.PDF_UA_1)
	// pdf.SetCompliance(compliance.PDF_A_3B)
	pdf.SetTitle("Document containing English, Greek and Bulgarian text blocks.")

	// Load font and set size
	font1 := pdfjet.NewFontFromFile(pdf, IBMPlexSans.Regular)
	font1.SetSize(12.0)

	// Create a new page in portrait orientation
	page := pdfjet.NewPage(pdf, letter.Portrait())

	colorMap := make(map[string]int32)
	colorMap["Everyone"] = color.DarkRed
	colorMap["Pay"] = color.DarkGreen
	colorMap["Freedom"] = color.Blue

	// The heading of the document, above the text blocks
	pdfjet.NewTextLine(font1, "English, Greek and Bulgarian Text").
		SetStructureType(structelem.H1).
		SetFontSize(18.0).
		SetLocation(50.0, 36.0).
		DrawOn(page)

	// English text block setup and drawing
	textBlock := pdfjet.NewTextBlock(font1,
		content.OfTextFile("resources/data/languages/english.txt"))
	textBlock.SetLocation(50, 50)
	textBlock.SetWidth(473) // Why 473f? To match the Google Fonts samples.
	textBlock.SetPadding(10)
	textBlock.SetBorderColor(color.Blue)
	textBlock.SetHighlightColors(colorMap)
	xy := textBlock.DrawOn(page)

	// Draw a small blue rectangle for testing ...
	rect := pdfjet.NewRect(xy[0], xy[1], 30.0, 30.0)
	rect.SetBorderColor(color.Blue)
	rect.DrawOn(page)

	// Greek text block, positioned below the English text
	textBlock = pdfjet.NewTextBlock(font1,
		content.OfTextFile("resources/data/languages/greek.txt"))
	textBlock.SetLanguage("el") // So that a screen reader reads it in Greek
	textBlock.SetLocation(50.0, xy[1]+30.0)
	textBlock.SetWidth(473.0)
	textBlock.SetPadding(10.0)
	xy = textBlock.DrawOn(page)

	// Bulgarian text block with blue border and rounded corners
	textBlock = pdfjet.NewTextBlock(font1,
		content.OfTextFile("resources/data/languages/bulgarian.txt"))
	textBlock.SetLanguage("bg") // So that a screen reader reads it in Bulgarian
	textBlock.SetLocation(50.0, xy[1]+30.0)
	textBlock.SetWidth(473.0)
	textBlock.SetPadding(10.0)
	textBlock.SetBorderColor(color.Blue)
	textBlock.SetCornerRadius(10.0)
	textBlock.SetUnderline(true)
	textBlock.DrawOn(page)

	// Complete the PDF file
	if err := pdf.Complete(); err != nil {
		log.Fatal(err)
	}
}

func main() {
	time0 := time.Now().UnixMilli()
	Example01()
	time1 := time.Now().UnixMilli()
	fmt.Printf("Example_01 => %4d ms\n", time1-time0)
}
