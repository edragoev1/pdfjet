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
	"github.com/edragoev1/pdfjet/v9/src/direction"
	"github.com/edragoev1/pdfjet/v9/src/letter"
	"github.com/edragoev1/pdfjet/v9/src/structelem"
)

// Example36 draws a Code 128, a Code 39, a UPC-A and an EAN-13 barcode,
// each next to a label, and then barcodes drawn from top to bottom and from
// bottom to top.
func Example36() {
	pdf, err := pdfjet.NewPDFFile("Example_36.pdf")
	if err != nil {
		log.Fatal(err)
	}
	pdf.SetCompliance(compliance.PDF_A_3A_UA_1)
	pdf.SetTitle("Linear Barcodes")

	f1 := pdfjet.NewFontFromFile(pdf, IBMPlexSans.Regular)
	f1.SetSize(12.0)

	f2 := pdfjet.NewFontFromFile(pdf, IBMPlexSans.SemiBold)
	f2.SetSize(12.0)

	page := pdfjet.NewPage(pdf, letter.Portrait())

	text := pdfjet.NewTextLine(f2, "Linear Barcodes")
	text.SetStructureType(structelem.H1)
	text.SetFontSize(22.0)
	text.SetLocation(70.0, 80.0)
	text.DrawOn(page)

	labels := []string{
		"Code 128",
		"Code 39",
		"UPC-A",
		"EAN-13",
		"GS1-128",
	}
	notes := []string{
		"Letters, digits and symbols",
		"Upper case letters and digits",
		"11 digits, the check digit is added",
		"12 digits, the check digit is added",
		"GS1 data: a GTIN and a batch number",
	}
	barcodes := []*pdfjet.Barcode{
		pdfjet.NewBarcode(pdfjet.CODE_128, "Hellö, World!"),
		pdfjet.NewBarcode(pdfjet.CODE_39, "WIKIPEDIA"),
		pdfjet.NewBarcode(pdfjet.UPC_A, "51234567890"),
		pdfjet.NewBarcode(pdfjet.EAN_13, "051234567890"),
		pdfjet.NewBarcode(pdfjet.GS1_128, "(01)09506000134352(10)ABC123"),
	}
	// UPC-A and EAN-13 need wider bars for the digits under them.
	moduleLengths := []float32{0.75, 0.75, 1.0, 1.0, 0.75}

	y := float32(130.0)
	for i := 0; i < len(barcodes); i++ {
		pdfjet.NewTextLine(f2, labels[i]).SetLocation(70.0, y+15.0).DrawOn(page)
		note := pdfjet.NewTextLine(f1, notes[i])
		note.SetFontSize(10.0)
		note.SetTextColor(color.DimGray)
		note.SetLocation(70.0, y+32.0)
		note.DrawOn(page)

		barcode := barcodes[i]
		barcode.SetLocation(290.0, y)
		barcode.SetModuleLength(moduleLengths[i])
		barcode.SetFont(f1)
		xy := barcode.DrawOn(page)
		y = xy[1] + 30.0
	}

	// The same barcodes can be drawn from top to bottom and from bottom to top.
	pdfjet.NewTextLine(f2, "Vertical barcodes").SetLocation(70.0, y+15.0).DrawOn(page)

	barcode := pdfjet.NewBarcode(pdfjet.CODE_128, "G86513JVW0C")
	barcode.SetLocation(70.0, y+35.0)
	barcode.SetModuleLength(0.75)
	barcode.SetDirection(direction.TopToBottom)
	barcode.SetFont(f1)
	xy := barcode.DrawOn(page)

	barcode = pdfjet.NewBarcode(pdfjet.CODE_39, "CODE39")
	barcode.SetLocation(xy[0]+60.0, y+35.0)
	barcode.SetModuleLength(0.75)
	barcode.SetDirection(direction.BottomToTop)
	barcode.SetFont(f1)
	xy = barcode.DrawOn(page)

	barcode = pdfjet.NewBarcode(pdfjet.EAN_13, "051234567890")
	barcode.SetLocation(xy[0]+60.0, y+35.0)
	barcode.SetModuleLength(1.0)
	barcode.SetDirection(direction.BottomToTop)
	barcode.SetFont(f1)
	barcode.DrawOn(page)

	// ITF-14, the GTIN of a carton, framed by bearer bars.
	page2 := pdfjet.NewPage(pdf, letter.Portrait())
	heading2 := pdfjet.NewTextLine(f2, "Barcodes for Cartons")
	heading2.SetStructureType(structelem.H2)
	heading2.SetFontSize(18.0)
	heading2.SetLocation(70.0, 80.0)
	heading2.DrawOn(page2)

	pdfjet.NewTextLine(f2, "ITF-14").SetLocation(70.0, 135.0).DrawOn(page2)
	cartonNote := pdfjet.NewTextLine(f1,
		"The GTIN of a carton, 13 digits and the check digit PDFjet adds, framed by bearer bars")
	cartonNote.SetFontSize(10.0)
	cartonNote.SetTextColor(color.DimGray)
	cartonNote.SetLocation(70.0, 152.0)
	cartonNote.DrawOn(page2)

	itf := pdfjet.NewBarcode(pdfjet.ITF_14, "1540014128876")
	itf.SetLocation(70.0, 175.0)
	itf.SetModuleLength(1.0)
	itf.SetFont(f1)
	itf.DrawOn(page2)

	if err := pdf.Complete(); err != nil {
		log.Fatal(err)
	}
}

func main() {
	time0 := time.Now().UnixMilli()
	Example36()
	time1 := time.Now().UnixMilli()
	fmt.Printf("Example_36 => %4d ms\n", time1-time0)
}
