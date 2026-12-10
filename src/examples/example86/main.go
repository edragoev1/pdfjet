// main.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package main

import (
	"fmt"
	"log"
	"os"
	"strconv"
	"time"

	pdfjet "github.com/edragoev1/pdfjet/v9/src"
	"github.com/edragoev1/pdfjet/v9/src/IBMPlexSans"
	"github.com/edragoev1/pdfjet/v9/src/color"
	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/letter"
	"github.com/edragoev1/pdfjet/v9/src/structelem"
)

// The named weights of IBM Plex Sans, by their values
var named = map[int]string{
	100: "Thin", 200: "ExtraLight", 300: "Light", 400: "Regular",
	500: "Medium", 600: "SemiBold", 700: "Bold",
}

// Example86 draws one line at 25 weights and three widths of one variable
// font, IBM Plex Sans as a single .ttf with a weight axis from 100 to 700
// and a width axis from 75 to 100, in examples/fonts. A PDF holds static
// fonts only: a VariableFont reads the variable font once and makes each
// weight the page asks for, a static font, the first time, and keeps it for
// the next document. Each weight is a font of its own in the PDF, embedded
// as a subset of the glyphs it draws.
func Example86() {
	pdf, err := pdfjet.NewPDFFile("Example_86.pdf")
	if err != nil {
		log.Fatal(err)
	}
	pdf.SetCompliance(compliance.PDF_A_3A_UA_1)
	pdf.SetTitle("One Variable Font, Any Weight")

	f1 := pdfjet.NewFontFromFile(pdf, IBMPlexSans.Regular)
	f2 := pdfjet.NewFontFromFile(pdf, IBMPlexSans.SemiBold)

	file, err := os.ReadFile("examples/fonts/IBMPlexSans/IBMPlexSans-Variable.ttf")
	if err != nil {
		log.Fatal(err)
	}
	plex, err := pdfjet.NewVariableFont(file)
	if err != nil {
		log.Fatal(err)
	}

	page := pdfjet.NewPage(pdf, letter.Portrait())

	text := pdfjet.NewTextLine(f2, "One Variable Font, Any Weight")
	text.SetStructureType(structelem.H1)
	text.SetFontSize(22.0)
	text.SetLocation(50.0, 80.0)
	text.DrawOn(page)

	textBlock := pdfjet.NewTextBlock(f1,
		"IBM Plex Sans as one variable font: a single .ttf file of 537 KB, with a weight "+
			"axis from 100 to 700 and a width axis from 75 to 100. A PDF holds static fonts "+
			"only, so a VariableFont makes each weight the page asks for, the first time, and "+
			"keeps it for the next document. Below, the same line at 25 weights, in steps of "+
			"25, and at three widths: the named weights of the font and every weight between "+
			"them. Each is a font of its own in this PDF, embedded as a subset.")
	textBlock.SetFontSize(11.0)
	textBlock.SetLineSpacing(1.5)
	textBlock.SetLocation(50.0, 95.0)
	textBlock.SetWidth(512.0)
	xy := textBlock.DrawOn(page)

	sample := "Hamburg, Αθήνα, София: the quick brown fox"
	y := xy[1] + 30.0
	for weight := 100; weight <= 700; weight += 25 {
		name, ok := named[weight]
		label := strconv.Itoa(weight)
		if ok {
			label += " " + name
		}
		text = pdfjet.NewTextLine(f1, label)
		text.SetFontSize(9.0)
		if ok {
			text.SetTextColor(color.Black)
		} else {
			text.SetTextColor(color.DimGray)
		}
		text.SetLocation(50.0, y)
		text.DrawOn(page)

		font, err := plex.NewFont(pdf, map[string]float32{"wght": float32(weight)})
		if err != nil {
			log.Fatal(err)
		}
		text = pdfjet.NewTextLine(font, sample)
		text.SetFontSize(14.0)
		text.SetLocation(160.0, y)
		text.DrawOn(page)
		y += 18.0
	}

	y += 14.0
	text = pdfjet.NewTextLine(f2, "Widths, at the weight 400")
	text.SetStructureType(structelem.H2)
	text.SetFontSize(14.0)
	text.SetLocation(50.0, y)
	text.DrawOn(page)
	y += 24.0

	widths := []float32{75.0, 87.5, 100.0}
	names := []string{"75 Condensed", "87.5 SemiCondensed", "100 Normal"}
	for i := range widths {
		text = pdfjet.NewTextLine(f1, names[i])
		text.SetFontSize(9.0)
		text.SetLocation(50.0, y)
		text.DrawOn(page)

		font, err := plex.NewFont(pdf, map[string]float32{"wght": 400.0, "wdth": widths[i]})
		if err != nil {
			log.Fatal(err)
		}
		text = pdfjet.NewTextLine(font, sample)
		text.SetFontSize(14.0)
		text.SetLocation(160.0, y)
		text.DrawOn(page)
		y += 18.0
	}

	if err := pdf.Complete(); err != nil {
		log.Fatal(err)
	}
}

func main() {
	time0 := time.Now().UnixMilli()
	Example86()
	time1 := time.Now().UnixMilli()
	fmt.Printf("Example_86 => %4d ms\n", time1-time0)
}
