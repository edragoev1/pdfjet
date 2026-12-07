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
	"github.com/edragoev1/pdfjet/v9/src/letter"
	"github.com/edragoev1/pdfjet/v9/src/structelem"
)

// Example08 shows the ascent, descent and baseline of the text in a TextBlock.
func Example08() {
	pdf, err := pdfjet.NewPDFFile("Example_08.pdf")
	if err != nil {
		log.Fatal(err)
	}
	pdf.SetCompliance(compliance.PDF_A_3A_UA_1)
	pdf.SetTitle("The Ascent and Descent of a Font")

	f1 := pdfjet.NewFontFromFile(pdf, IBMPlexSans.Regular)
	f1.SetSize(72.0)

	f2 := pdfjet.NewFontFromFile(pdf, IBMPlexSans.Regular)
	f2.SetSize(24.0)

	page := pdfjet.NewPage(pdf, letter.Portrait())

	x1 := float32(90.0)
	y1 := float32(100.0)

	// A heading, which PAC asks a document for
	pdfjet.NewTextLine(f2, "The Ascent and Descent of a Font").
		SetStructureType(structelem.H1).
		SetFontSize(18.0).
		SetLocation(x1, 45.0).
		DrawOn(page)

	textLine := pdfjet.NewTextLine(f2, "(x1, y1)")
	textLine.SetLocation(x1, y1-15.0)
	textLine.DrawOn(page)

	textBlock := pdfjet.NewTextBlock(f1,
		"Hello, World! This example shows the functionality of the TextBlock.")
	textBlock.SetLocation(x1, y1)
	textBlock.SetWidth(500.0)
	textBlock.SetBorderColor(0xF1F3F6)     // The slate of the charts
	textBlock.SetBackgroundColor(0xF1F3F6) // The slate of the charts
	textBlock.SetTextColor(color.Black)
	xy := textBlock.DrawOn(page)

	// Text on the left
	ascentText := pdfjet.NewTextLine(f2, "Ascent")
	ascentText.SetFontSize(18.0)
	ascentText.SetLocation(x1-85.0, y1+40.0)
	ascentText.DrawOn(page)

	descentText := pdfjet.NewTextLine(f2, "Descent")
	descentText.SetFontSize(18.0)
	descentText.SetLocation(x1-85.0, y1+f1.GetAscent(f1.GetSize())+15.0)
	descentText.DrawOn(page)

	// Line beside the text ascent
	ascentMark := pdfjet.NewLine(
		x1-10.0,
		y1,
		x1-10.0,
		y1+f1.GetAscent(f1.GetSize()))
	ascentMark.SetStrokeColor(0x1F3A5F) // Navy
	ascentMark.SetStrokeWidth(3.0)
	ascentMark.DrawOn(page)

	// Line beside the text descent
	descentMark := pdfjet.NewLine(
		x1-10.0,
		y1+f1.GetAscent(f1.GetSize()),
		x1-10.0,
		y1+f1.GetAscent(f1.GetSize())+f1.GetDescent(f1.GetSize()))
	descentMark.SetStrokeColor(0xA7AFB8) // Gray
	descentMark.SetStrokeWidth(3.0)
	descentMark.DrawOn(page)

	baseLine := pdfjet.NewLine(
		x1,
		y1+f1.GetAscent(f1.GetSize()),
		xy[0],
		y1+f1.GetAscent(f1.GetSize()))
	baseLine.DrawOn(page)

	descentLine := pdfjet.NewLine(
		x1,
		y1+(f1.GetAscent(f1.GetSize())+f1.GetDescent(f1.GetSize())),
		xy[0],
		y1+(f1.GetAscent(f1.GetSize())+f1.GetDescent(f1.GetSize())))
	descentLine.DrawOn(page)

	ascentLine := pdfjet.NewLine(
		x1,
		y1+f1.GetBodyHeight(f1.GetSize())+f1.GetAscent(f1.GetSize()),
		xy[0],
		y1+f1.GetBodyHeight(f1.GetSize())+f1.GetAscent(f1.GetSize()))
	ascentLine.DrawOn(page)

	p1 := pdfjet.NewPoint(x1, y1)
	p1.SetRadius(5.0)
	p1.SetStrokeColor(0x1F3A5F)
	p1.DrawOn(page)

	p2 := pdfjet.NewPoint(xy[0], xy[1])
	p2.SetRadius(5.0)
	p2.SetStrokeColor(0x1F3A5F)
	p2.DrawOn(page)

	f2.SetSize(24.0)
	textLine3 := pdfjet.NewTextLine(f2, "(x2, y2)")
	textLine3.SetLocation(xy[0]-80.0, xy[1]+30.0)
	textLine3.DrawOn(page)

	rect := pdfjet.NewRect(xy[0], xy[1], 20.0, 20.0)
	rect.SetBorderColor(0x1F3A5F)
	rect.DrawOn(page)

	if err := pdf.Complete(); err != nil {
		log.Fatal(err)
	}
}

func main() {
	time0 := time.Now().UnixMilli()
	Example08()
	time1 := time.Now().UnixMilli()
	fmt.Printf("Example_08 => %4d ms\n", time1-time0)
}
