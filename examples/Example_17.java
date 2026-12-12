/*
 * Example_17.java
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
 * Example_17.java
 * A whole novel, "The Idiot" by Fyodor Dostoyevsky, set on landscape Letter
 * pages of two columns that a TextFrame flows into: a title page, each part
 * on a new page and each chapter at the top of a column, with the words in
 * italics and a number on every page. The fonts are made from two variable
 * fonts, Source Serif 4 Roman and Italic, at weight 350, a little lighter
 * than Regular, and at the optical size of the 16 points they are set at,
 * with the font's ligatures and kerning. The time it prints is the time
 * PDFjet takes to set the 241,527 words of resources/data/the-idiot.txt.
 */
public class Example_17 {
    private final PDF pdf;
    private final List<Page> pages = new ArrayList<Page>();
    private Page page = null;
    private int column = 0;

    public Example_17() throws Exception {
        pdf = new PDF(
                new BufferedOutputStream(new FileOutputStream("Example_17.pdf")));
        pdf.setCompliance(Compliance.PDF_A_3A_UA_1);
        pdf.setTitle("The Idiot");
        pdf.setAuthor("Fyodor Dostoyevsky");

        // A PDF holds static fonts only: each VariableFont makes the instances
        // asked for, static fonts, from one file of CFF2 outlines.
        VariableFont roman = variableFont("examples/fonts/SourceSerif4/SourceSerif4Variable-Roman.otf");
        VariableFont italics = variableFont("examples/fonts/SourceSerif4/SourceSerif4Variable-Italic.otf");
        Font regular = newFont(roman, 350f, 16f);
        Font italic = newFont(italics, 350f, 16f);
        Font semiBold = newFont(roman, 600f, 24f);
        regular.setSize(16f);
        italic.setSize(16f);

        // The title page.
        List<Paragraph> title = new ArrayList<Paragraph>();
        title.add(centered(new TextLine(semiBold, "The Idiot").setFontSize(48f), StructElem.H1));
        title.add(centered(new TextLine(regular, "Fyodor Dostoyevsky").setFontSize(24f), StructElem.P));
        title.add(centered(new TextLine(italic, "Translated by Eva Martin"), StructElem.P));
        new TextFrame(title).setLocation(54f, 200f).setWidth(684f).setParagraphGap(24f)
                .drawOn(pdf, pages, Letter.LANDSCAPE);
        int titlePages = pages.size();

        // The novel: parts begin with "PART I" and chapters with their number,
        // "I.", and the paragraphs are separated by an empty line.
        String[] blocks = Content.ofTextFile("resources/data/the-idiot.txt").split("\n\\s*\n");
        List<Paragraph> chapter = null;
        boolean part = false;
        for (String block : blocks) {
            String text = block.trim().replaceAll("\\s+", " ");
            if (text.matches("PART [IVX]+")) {
                drawChapter(chapter, part);
                chapter = new ArrayList<Paragraph>();
                chapter.add(centered(new TextLine(semiBold, text).setFontSize(24f), StructElem.H1));
                part = true;
            } else if (text.matches("[IVXL]+\\.")) {
                if (chapter != null && chapter.size() > 1) {
                    drawChapter(chapter, part);
                    chapter = new ArrayList<Paragraph>();
                    part = false;
                }
                chapter.add(centered(new TextLine(semiBold, text).setFontSize(20f), StructElem.H2));
            } else if (!text.isEmpty()) {
                chapter.add(paragraph(text, regular, italic));
            }
        }
        drawChapter(chapter, part);

        // A number at the foot of every page but the title page.
        for (int i = titlePages; i < pages.size(); i++) {
            TextLine number = new TextLine(regular, String.valueOf(i - titlePages + 1));
            number.setFontSize(12f);
            pages.get(i).addFooter(number, 30f);
        }
        pdf.addPages(pages);
        pdf.complete();
    }

    private static VariableFont variableFont(String path) throws Exception {
        return new VariableFont(Files.readAllBytes(Paths.get(path)));
    }

    // The instance of the variable font at the weight and the optical size,
    // with its ligatures, fi, fl, ffi and the others, and kerning, pairs such
    // as "Te", "Yo" and "r." drawn closer, as the designer spaced them.
    private Font newFont(VariableFont vf, float weight, float opticalSize) throws Exception {
        Map<String, Float> axes = new HashMap<String, Float>();
        axes.put("wght", weight);
        axes.put("opsz", opticalSize);
        Font font = vf.newFont(pdf, axes);
        font.setLigatures(true);
        font.setKernPairs(true);
        return font;
    }

    // Draws a chapter into the two columns of the pages, from the top of the
    // next column, or of a new page for a part.
    private void drawChapter(List<Paragraph> chapter, boolean newPage) throws Exception {
        if (chapter == null) {
            return;
        }
        if (newPage) {
            page = null;
        }
        TextFrame frame = new TextFrame(chapter).setWidth(324f).setHeight(506f).setParagraphGap(8f);
        while (frame.hasMoreText()) {
            column++;
            if (page == null || column == 2) {
                page = new Page(pdf, Letter.LANDSCAPE, false);
                pages.add(page);
                column = 0;
            }
            frame.setLocation(54f + 360f * column, 54f);
            frame.drawOn(page);
        }
    }

    private static Paragraph centered(TextLine textLine, StructElem structureType) {
        return new Paragraph(textLine).setTextAlignment(Alignment.CENTER)
                .setStructureType(structureType);
    }

    // A left-aligned paragraph of the text, in which _underscores_ mark the
    // words in italics. A word in italics is set in italics whole, with the
    // punctuation around it, since a paragraph puts a space between its text
    // lines.
    private static Paragraph paragraph(String text, Font regular, Font italic) {
        Paragraph paragraph = new Paragraph().setTextAlignment(Alignment.LEFT);
        StringBuilder run = new StringBuilder();
        boolean runItalic = false;
        boolean inItalic = false;
        for (String word : text.split(" ")) {
            boolean wordItalic = inItalic || word.indexOf('_') != -1;
            for (int i = 0; i < word.length(); i++) {
                if (word.charAt(i) == '_') {
                    inItalic = !inItalic;
                }
            }
            if (run.length() > 0 && wordItalic != runItalic) {
                paragraph.add(new TextLine(runItalic ? italic : regular, run.toString()));
                run.setLength(0);
            }
            if (run.length() > 0) {
                run.append(' ');
            }
            run.append(word.replace("_", ""));
            runItalic = wordItalic;
        }
        if (run.length() > 0) {
            paragraph.add(new TextLine(runItalic ? italic : regular, run.toString()));
        }
        return paragraph;
    }

    public static void main(String[] args) throws Exception {
        long time0 = System.currentTimeMillis();
        new Example_17();
        long time1 = System.currentTimeMillis();
        System.out.printf("Example_17 => %4d ms%n", time1 - time0);
    }
}   // End of Example_17.java
