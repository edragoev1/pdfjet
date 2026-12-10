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
	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/letter"
	"github.com/edragoev1/pdfjet/v9/src/structelem"
)

// Example87 draws an SVG image whose shapes are filled with gradients: linear
// and radial ones, a radial one lit from off its center, and one that is
// reflected over and over. PDFjet draws each gradient as a gradient of the
// PDF, a shading, so it stays smooth at any zoom and in print.
func Example87() {
	pdf, err := pdfjet.NewPDFFile("Example_87.pdf")
	if err != nil {
		log.Fatal(err)
	}
	pdf.SetCompliance(compliance.PDF_A_3A_UA_1)
	pdf.SetTitle("SVG Images with Gradients")

	f1 := pdfjet.NewFontFromFile(pdf, IBMPlexSans.Regular)
	f2 := pdfjet.NewFontFromFile(pdf, IBMPlexSans.SemiBold)

	page := pdfjet.NewPage(pdf, letter.Portrait())

	text := pdfjet.NewTextLine(f2, "SVG Images with Gradients")
	text.SetStructureType(structelem.H1)
	text.SetFontSize(22.0)
	text.SetLocation(50.0, 80.0)
	text.DrawOn(page)

	textBlock := pdfjet.NewTextBlock(f1,
		"The image below is an SVG file of four shapes filled with gradients: a linear "+
			"one from top to bottom, a radial one lit from above and to the left of its "+
			"center, a linear one reflected back and forth across the shape, and one in the "+
			"units of the image itself, its top lit by a white sheen that fades out. PDFjet "+
			"draws each as a gradient of the PDF, so it stays smooth at any zoom and in "+
			"print, and the text on the button stays text.")
	textBlock.SetFontSize(11.0)
	textBlock.SetLineSpacing(1.5)
	textBlock.SetLocation(50.0, 95.0)
	textBlock.SetWidth(512.0)
	xy := textBlock.DrawOn(page)

	image, err := pdfjet.NewSVGImageFromFile("resources/images/svg-test/gradients.svg")
	if err != nil {
		log.Fatal(err)
	}
	image.SetFont(f2)
	image.SetAltDescription("Four shapes filled with gradients: a rounded rectangle from deep blue " +
		"through purple to orange, a light blue sphere lit from the upper left, a rectangle " +
		"of diagonal yellow and brown stripes, and a dark green button with a fading " +
		"white sheen on top that reads Download.")
	image.SetLocation(50.0, xy[1]+20.0)
	image.DrawOn(page)

	if err := pdf.Complete(); err != nil {
		log.Fatal(err)
	}
}

func main() {
	time0 := time.Now().UnixMilli()
	Example87()
	time1 := time.Now().UnixMilli()
	fmt.Printf("Example_87 => %4d ms\n", time1-time0)
}
