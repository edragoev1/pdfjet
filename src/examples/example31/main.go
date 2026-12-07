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

// Example31 draws a stamp and a hierarchy of nested containers.
func Example31() {
	pdf, err := pdfjet.NewPDFFile("Example_31.pdf")
	if err != nil {
		log.Fatal(err)
	}
	pdf.SetCompliance(compliance.PDF_A_3A_UA_1)
	pdf.SetTitle("Containers and Stamps")

	page := pdfjet.NewPage(pdf, letter.Portrait())

	f1 := pdfjet.NewFontFromFile(pdf, IBMPlexSans.Regular)
	f1.SetSize(14.0)

	f2 := pdfjet.NewFontFromFile(pdf, IBMPlexSans.Bold)
	f2.SetSize(14.0)

	// The heading, above the drawings, which are 40 points lower for it
	pdfjet.NewTextLine(f2, "Containers and Stamps").
		SetStructureType(structelem.H1).
		SetFontSize(18.0).
		SetLocation(50.0, 30.0).
		DrawOn(page)

	// Base container
	container := pdfjet.NewContainer(400.0, 400.0)
	container.SetLocation(100.0, 140.0)

	// Add a rectangle to container
	rect := pdfjet.NewRect(0.0, 0.0, 400.0, 400.0)
	rect.SetFillColor(color.Gray)
	container.Add(rect)

	stamp := pdfjet.NewStamp(pdf).
		SetSize(400.0, 400.0).
		AddFont(f1).
		AddFont(f2)

	// Draw path ...
	stamp.SetFillColor(color.LightBlue).
		SetStrokeColor(color.Red).
		SetStrokeWidth(4.0).
		MoveTo(0.0, 0.0).
		LineTo(400.0, 0.0).
		LineTo(400.0, 400.0).
		LineTo(0.0, 400.0).
		CloseFillAndStrokePath()

	// Draw Rectangle
	stamp.SetStrokeColor(color.Blue).
		SetStrokeWidth(1.0).
		DrawRect(10.0, 10.0, 380.0, 380.0)

	// Fill Rectangle
	stamp.SetFillColor(color.DarkGreen).
		FillRect(10.0, 10.0, 20.0, 20.0)

	// Draw some text
	params := pdfjet.NewTextParameters().
		SetFont(f1).
		SetFontSize(14.0).
		SetLocation(40.0, 25.0). // Clear of the square, which the text would run over
		SetText("Hello, World!")
	stamp.DrawTextUsingParams(params)

	// Change some parameters and draw the text again
	params.SetFont(f2).SetLocation(40.0, 50.0)
	stamp.SetFillColor(color.DarkGreen).DrawTextUsingParams(params)

	stamp.Complete() // The stamp is complete!

	stamp.SetLocation(50.0, 90.0).DrawOn(page)

	// Rotate the stamp counter clockwise and draw it again
	stamp.SetRotation(-15).DrawOn(page)

	// Rotate the stamp clockwise and draw it again
	stamp.SetRotation(15).DrawOn(page)

	// Draw the stamp again at a quarter of its size
	stamp.SetRotation(0).ScaleBy(0.25).SetLocation(360.0, 520.0).DrawOn(page)

	// Add a text line to container
	title := pdfjet.NewTextLine(f1, "Container")
	title.SetLocation(150.0, 20.0)
	container.Add(title)

	// Nested container #1
	nested1 := pdfjet.NewContainer(200.0, 200.0)
	nested1.SetLocation(0.0, 0.0)
	nested1.SetRotation(-30)
	nested1.ScaleBy(0.8)

	innerRect := pdfjet.NewRect(0.0, 0.0, 200.0, 200.0)
	innerRect.SetFillColor(color.Blue)
	nested1.Add(innerRect)

	innerText := pdfjet.NewTextLine(f1, "Nested 1")
	innerText.SetLocation(50.0, 100.0)
	innerText.SetTextColor(color.White) // On the blue of the rectangle
	nested1.Add(innerText)

	container.Add(nested1)

	// Nested container #2
	nested2 := pdfjet.NewContainer(100.0, 100.0)
	nested2.SetLocation(250.0, 250.0)
	nested2.SetRotation(-45)

	smallRect := pdfjet.NewRect(0.0, 0.0, 100.0, 100.0)
	smallRect.SetFillColor(color.Red)
	nested2.Add(smallRect)

	smallText := pdfjet.NewTextLine(f1, "Nested 2")
	smallText.SetLocation(10.0, 50.0)
	nested2.Add(smallText)

	container.Add(nested2)

	container.SetRotation(45)
	// Draw the entire hierarchy on the page
	container.DrawOn(page)

	container5 := pdfjet.NewContainer(200.0, 20.0)
	rect5 := pdfjet.NewRect(0.0, 0.0, 200.0, 20.0)
	container5.Add(rect5)

	rect6 := pdfjet.NewRect(0.0, 0.0, 10.0, 10.0)
	rect6.SetFillColor(color.Blue)
	container5.Add(rect6)

	rect7 := pdfjet.NewRect(190.0, 10.0, 10.0, 10.0)
	rect7.SetBorderColor(color.Red)
	rect7.SetBorderWidth(2.0)
	container5.Add(rect7)

	container5.SetLocation(50.0, 640.0)
	container5.DrawOn(page)

	container5.SetRotation(90)
	container5.DrawOn(page)

	if err := pdf.Complete(); err != nil {
		log.Fatal(err)
	}
}

func main() {
	time0 := time.Now().UnixMilli()
	Example31()
	time1 := time.Now().UnixMilli()
	fmt.Printf("Example_31 => %4d ms\n", time1-time0)
}
