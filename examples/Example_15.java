/*
 * Example_15.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package examples;

import java.io.*;
import java.util.*;
import com.pdfjet.*;
import com.pdfjet.fonts.*;

/**
 * Example_15.java
 */
public class Example_15 {
    public Example_15() throws Exception {
        PDF pdf = new PDF(
            new BufferedOutputStream(new FileOutputStream("Example_15.pdf")));
        pdf.setCompliance(Compliance.PDF_A_3A_UA_1);
        pdf.setTitle("Text flowing through columns");

        Font f1 = new Font(pdf, IBMPlexSans.Regular);
        f1.setSize(14f);

        List<String> paragraphs = new ArrayList<>(
                Arrays.asList(Content.ofTextFile("resources/data/dostoevsky.txt").split("\\n\\n")));

        float x = 50f;
        float y = 50f;
        float w = 230f;
        float h = 500f;
        float gap = 20f;

        Page page = null;
        TextFrame textFrame = new TextFrame(f1, paragraphs);
        boolean first = true;
        while (textFrame.hasMoreText()) {
            page = new Page(pdf, Letter.LANDSCAPE);
            if (first) {
                // The heading, on the first page only, which its columns start under
                new TextLine(f1, "The Idiot, by Fyodor Dostoevsky")
                        .setStructureType(StructElem.H1)
                        .setFontSize(20f)
                        .setLocation(50f, 50f)
                        .drawOn(page);
                y = 80f;
                first = false;
            }

            textFrame.setLocation(x, y);
            textFrame.setWidth(w);
            textFrame.setHeight(h);
            textFrame.drawOn(page);

            if (textFrame.hasMoreText()) {
                x += w + gap;
                textFrame.setLocation(x, y);
                textFrame.setWidth(w);
                textFrame.setHeight(h);
                textFrame.drawOn(page);
            }

            if (textFrame.hasMoreText()) {
                x += w + gap;
                textFrame.setLocation(x, y);
                textFrame.setWidth(w);
                textFrame.setHeight(h);
                textFrame.drawOn(page);
            }

            x = 50f;
            y = 50f;
        }

        pdf.complete();
    }

    public static void main(String[] args) throws Exception {
        long time0 = System.currentTimeMillis();
        new Example_15();
        long time1 = System.currentTimeMillis();
        System.out.printf("Example_15 => %4d ms%n", time1 - time0);
    }
}   // End of Example_15.java
