/*
 * Example_87.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package examples;

import java.io.*;
import com.pdfjet.*;
import com.pdfjet.fonts.*;

/**
 * Example_87.java
 * This example draws an SVG image whose shapes are filled with gradients:
 * linear and radial ones, a radial one lit from off its center, and one that
 * is reflected over and over. PDFjet draws each gradient as a gradient of the
 * PDF, a shading, so it stays smooth at any zoom and in print.
 */
public class Example_87 {
    public Example_87() throws Exception {
        PDF pdf = new PDF(
                new BufferedOutputStream(new FileOutputStream("Example_87.pdf")));
        pdf.setCompliance(Compliance.PDF_A_3A_UA_1);
        pdf.setTitle("SVG Images with Gradients");

        Font f1 = new Font(pdf, IBMPlexSans.Regular);
        Font f2 = new Font(pdf, IBMPlexSans.SemiBold);

        Page page = new Page(pdf, Letter.PORTRAIT);

        TextLine text = new TextLine(f2, "SVG Images with Gradients");
        text.setStructureType(StructElem.H1);
        text.setFontSize(22f);
        text.setLocation(50f, 80f);
        text.drawOn(page);

        TextBlock textBlock = new TextBlock(f1,
                "The image below is an SVG file of four shapes filled with gradients: a linear "
                + "one from top to bottom, a radial one lit from above and to the left of its "
                + "center, a linear one reflected back and forth across the shape, and one in the "
                + "units of the image itself, its top lit by a white sheen that fades out. PDFjet "
                + "draws each as a gradient of the PDF, so it stays smooth at any zoom and in "
                + "print, and the text on the button stays text.");
        textBlock.setFontSize(11f);
        textBlock.setLineSpacing(1.5f);
        textBlock.setLocation(50f, 95f);
        textBlock.setWidth(512f);
        float[] xy = textBlock.drawOn(page);

        SVGImage image = new SVGImage("resources/images/svg-test/gradients.svg");
        image.setFont(f2);
        image.setAltDescription("Four shapes filled with gradients: a rounded rectangle from deep blue "
                + "through purple to orange, a light blue sphere lit from the upper left, a rectangle "
                + "of diagonal yellow and brown stripes, and a dark green button with a fading "
                + "white sheen on top that reads Download.");
        image.setLocation(50f, xy[1] + 20f);
        image.drawOn(page);

        pdf.complete();
    }

    public static void main(String[] args) throws Exception {
        long time0 = System.currentTimeMillis();
        new Example_87();
        long time1 = System.currentTimeMillis();
        System.out.printf("Example_87 => %4d ms%n", time1 - time0);
    }
}   // End of Example_87.java
