/*
 * Example_86.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package examples;

import java.io.*;
import java.nio.file.*;
import java.util.*;
import com.pdfjet.*;
import com.pdfjet.fonts.*;

/**
 * Example_86.java
 * This example draws one line at 25 weights and three widths of one variable
 * font, IBM Plex Sans as a single .ttf with a weight axis from 100 to 700
 * and a width axis from 75 to 100, in examples/fonts. A PDF holds static
 * fonts only: a VariableFont reads the variable font once and makes each
 * weight the page asks for, a static font, the first time, and keeps it for
 * the next document. Each weight is a font of its own in the PDF, embedded
 * as a subset of the glyphs it draws.
 */
public class Example_86 {
    // The named weights of IBM Plex Sans, by their values
    private static final Map<Integer, String> NAMED = new HashMap<Integer, String>();
    static {
        NAMED.put(100, "Thin");
        NAMED.put(200, "ExtraLight");
        NAMED.put(300, "Light");
        NAMED.put(400, "Regular");
        NAMED.put(500, "Medium");
        NAMED.put(600, "SemiBold");
        NAMED.put(700, "Bold");
    }

    public Example_86() throws Exception {
        PDF pdf = new PDF(
                new BufferedOutputStream(new FileOutputStream("Example_86.pdf")));
        pdf.setCompliance(Compliance.PDF_A_3A_UA_1);
        pdf.setTitle("One Variable Font, Any Weight");

        Font f1 = new Font(pdf, IBMPlexSans.Regular);
        Font f2 = new Font(pdf, IBMPlexSans.SemiBold);

        VariableFont plex = new VariableFont(
                Files.readAllBytes(Paths.get("examples/fonts/IBMPlexSans/IBMPlexSans-Variable.ttf")));

        Page page = new Page(pdf, Letter.PORTRAIT);

        TextLine text = new TextLine(f2, "One Variable Font, Any Weight");
        text.setStructureType(StructElem.H1);
        text.setFontSize(22f);
        text.setLocation(50f, 80f);
        text.drawOn(page);

        TextBlock textBlock = new TextBlock(f1,
                "IBM Plex Sans as one variable font: a single .ttf file of 537 KB, with a weight "
                + "axis from 100 to 700 and a width axis from 75 to 100. A PDF holds static fonts "
                + "only, so a VariableFont makes each weight the page asks for, the first time, and "
                + "keeps it for the next document. Below, the same line at 25 weights, in steps of "
                + "25, and at three widths: the named weights of the font and every weight between "
                + "them. Each is a font of its own in this PDF, embedded as a subset.");
        textBlock.setFontSize(11f);
        textBlock.setLineSpacing(1.5f);
        textBlock.setLocation(50f, 95f);
        textBlock.setWidth(512f);
        float[] xy = textBlock.drawOn(page);

        String sample = "Hamburg, Αθήνα, София: the quick brown fox";
        float y = xy[1] + 30f;
        for (int weight = 100; weight <= 700; weight += 25) {
            String name = NAMED.get(weight);
            text = new TextLine(f1, name == null ? String.valueOf(weight) : weight + " " + name);
            text.setFontSize(9f);
            text.setTextColor(name == null ? Color.dimgray : Color.black);
            text.setLocation(50f, y);
            text.drawOn(page);

            text = new TextLine(plex.newFont(pdf, Collections.singletonMap("wght", (float) weight)), sample);
            text.setFontSize(14f);
            text.setLocation(160f, y);
            text.drawOn(page);
            y += 18f;
        }

        y += 14f;
        text = new TextLine(f2, "Widths, at the weight 400");
        text.setStructureType(StructElem.H2);
        text.setFontSize(14f);
        text.setLocation(50f, y);
        text.drawOn(page);
        y += 24f;

        float[] widths = {75f, 87.5f, 100f};
        String[] names = {"75 Condensed", "87.5 SemiCondensed", "100 Normal"};
        for (int i = 0; i < widths.length; i++) {
            text = new TextLine(f1, names[i]);
            text.setFontSize(9f);
            text.setLocation(50f, y);
            text.drawOn(page);

            Map<String, Float> axes = new HashMap<String, Float>();
            axes.put("wght", 400f);
            axes.put("wdth", widths[i]);
            text = new TextLine(plex.newFont(pdf, axes), sample);
            text.setFontSize(14f);
            text.setLocation(160f, y);
            text.drawOn(page);
            y += 18f;
        }

        pdf.complete();
    }

    public static void main(String[] args) throws Exception {
        long time0 = System.currentTimeMillis();
        new Example_86();
        long time1 = System.currentTimeMillis();
        System.out.printf("Example_86 => %4d ms%n", time1 - time0);
    }
}   // End of Example_86.java
