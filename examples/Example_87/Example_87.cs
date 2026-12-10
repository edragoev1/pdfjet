/*
 * Example_87.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.IO;
using System.Diagnostics;
using PDFjet.NET;

/**
 * Example_87.cs
 * This example draws an SVG image whose shapes are filled with gradients:
 * linear and radial ones, a radial one lit from off its center, and one that
 * is reflected over and over. PDFjet draws each gradient as a gradient of the
 * PDF, a shading, so it stays smooth at any zoom and in print.
 */
public class Example_87 {
    public Example_87() {
        PDF pdf = new PDF(new BufferedStream(
                new FileStream("Example_87.pdf", FileMode.Create)));
        pdf.SetCompliance(Compliance.PDF_A_3A_UA_1);
        pdf.SetTitle("SVG Images with Gradients");

        Font f1 = new Font(pdf, IBMPlexSans.Regular);
        Font f2 = new Font(pdf, IBMPlexSans.SemiBold);

        Page page = new Page(pdf, Letter.PORTRAIT);

        TextLine text = new TextLine(f2, "SVG Images with Gradients");
        text.SetStructureType(StructElem.H1);
        text.SetFontSize(22f);
        text.SetLocation(50f, 80f);
        text.DrawOn(page);

        TextBlock textBlock = new TextBlock(f1,
                "The image below is an SVG file of four shapes filled with gradients: a linear "
                + "one from top to bottom, a radial one lit from above and to the left of its "
                + "center, a linear one reflected back and forth across the shape, and one in the "
                + "units of the image itself, its top lit by a white sheen that fades out. PDFjet "
                + "draws each as a gradient of the PDF, so it stays smooth at any zoom and in "
                + "print, and the text on the button stays text.");
        textBlock.SetFontSize(11f);
        textBlock.SetLineSpacing(1.5f);
        textBlock.SetLocation(50f, 95f);
        textBlock.SetWidth(512f);
        float[] xy = textBlock.DrawOn(page);

        SVGImage image = new SVGImage("resources/images/svg-test/gradients.svg");
        image.SetFont(f2);
        image.SetAltDescription("Four shapes filled with gradients: a rounded rectangle from deep blue "
                + "through purple to orange, a light blue sphere lit from the upper left, a rectangle "
                + "of diagonal yellow and brown stripes, and a dark green button with a fading "
                + "white sheen on top that reads Download.");
        image.SetLocation(50f, xy[1] + 20f);
        image.DrawOn(page);

        pdf.Complete();
    }

    public static void Main(String[] args) {
        Stopwatch sw = Stopwatch.StartNew();
        long time0 = sw.ElapsedMilliseconds;
        new Example_87();
        long time1 = sw.ElapsedMilliseconds;
        sw.Stop();
        Console.WriteLine($"Example_87 => {time1 - time0,4} ms");
    }
}   // End of Example_87.cs
