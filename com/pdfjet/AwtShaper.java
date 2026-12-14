/*
 * AwtShaper.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.awt.font.FontRenderContext;
import java.awt.font.GlyphVector;
import java.awt.font.LineBreakMeasurer;
import java.awt.font.TextAttribute;
import java.awt.geom.AffineTransform;
import java.awt.geom.Point2D;
import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.OutputStream;
import java.text.AttributedCharacterIterator;
import java.text.AttributedString;
import java.util.ArrayList;
import java.util.List;
import java.util.HashMap;
import java.util.Map;
import java.util.WeakHashMap;

// The shaper of Java on servers and desktops: java.awt.font, part of every
// JDK, which shapes with HarfBuzz since Java 9. Each character is in the first
// font that has it; a line is broken where java.awt.font breaks it.
final class AwtShaper implements Shaper {
    // Fractional metrics, as a PDF has them: no rounding to whole pixels
    private static final FontRenderContext CONTEXT =
            new FontRenderContext(new AffineTransform(), true, true);

    // The fonts of the font files, read once
    private static final Map<byte[], java.awt.Font> FONTS = new WeakHashMap<byte[], java.awt.Font>();

    // Whether java.awt.font has started, checked once
    private static boolean started;

    // Starts java.awt.font. Its font manager reads the system's fonts through
    // fontconfig, and fails on a server that has neither, as AWS Lambda's Java
    // runtimes: then it starts from a font configuration of PDFjet's own, of
    // no fonts, as PDFjet gives it the font files themselves. A program that
    // set sun.awt.fontconfig keeps its own.
    private static void start() {
        if (started) {
            return;
        }
        try {
            fontManager();
        } catch (RuntimeException | InternalError e) {
            // InternalError: Java 9 to 17 wrap the font manager's failure in it
            if (System.getProperty("sun.awt.fontconfig") != null) {
                throw cannotStart(e);
            }
            try {
                File file = File.createTempFile("pdfjet-fontconfig", ".properties");
                file.deleteOnExit();
                OutputStream out = new FileOutputStream(file);
                try {
                    out.write("version=1\nsequence.allfonts=latin-1\n".getBytes("UTF-8"));
                } finally {
                    out.close();
                }
                System.setProperty("sun.awt.fontconfig", file.getPath());
                fontManager();
            } catch (Exception | InternalError | LinkageError again) {
                throw cannotStart(e);
            }
        } catch (LinkageError e) {
            throw cannotStart(e);
        }
        started = true;
    }

    // A font of java.awt.font's own, which starts its font manager
    private static void fontManager() {
        new java.awt.Font(java.awt.Font.DIALOG, java.awt.Font.PLAIN, 12).getFamily();
    }

    private static IllegalStateException cannotStart(Throwable cause) {
        return new IllegalStateException("Text such as Hindi or Khmer is shaped by Java's text engine, "
                + "java.awt.font, which could not start here: " + cause + ". A server needs the JDK's java.desktop "
                + "module and its libfreetype, and runs headless (-Djava.awt.headless=true).", cause);
    }

    private static java.awt.Font font(byte[] file) throws Exception {
        synchronized (FONTS) {
            start();
            java.awt.Font font = FONTS.get(file);
            if (font == null) {
                font = java.awt.Font.createFont(java.awt.Font.TRUETYPE_FONT, new ByteArrayInputStream(file));
                FONTS.put(file, font);
            }
            return font;
        }
    }

    @Override
    public List<ShapedLine> shape(ShapingRequest request) throws Exception {
        String text = request.getText();
        byte[][] fontFiles = request.getFontFiles();
        float fontSize = request.getFontSize();
        float width = request.getWidth();
        java.awt.Font[] fonts = new java.awt.Font[fontFiles.length];
        for (int i = 0; i < fonts.length; i++) {
            // At the size, kerned, as HarfBuzz and Chrome shape: java.awt.font
            // leaves a font's kerning out unless asked for it
            Map<TextAttribute, Object> attributes = new HashMap<TextAttribute, Object>();
            attributes.put(TextAttribute.SIZE, fontSize);
            attributes.put(TextAttribute.KERNING, TextAttribute.KERNING_ON);
            fonts[i] = font(fontFiles[i]).deriveFont(attributes);
        }
        // Each character in the first font that has it, else in the first
        AttributedString styled = new AttributedString(text);
        for (int i = 0; i < text.length(); ) {
            int c = text.codePointAt(i);
            int n = Character.charCount(c);
            java.awt.Font font = fonts[0];
            for (java.awt.Font f : fonts) {
                if (f.canDisplay(c)) {
                    font = f;
                    break;
                }
            }
            styled.addAttribute(TextAttribute.FONT, font, i, i + n);
            i += n;
        }

        List<ShapedLine> lines = new ArrayList<ShapedLine>();
        if (text.isEmpty()) {
            return lines;
        }
        char[] chars = text.toCharArray();
        // The JDK's line breaks, and the ends of the words of Lao, Khmer and
        // Burmese, which it breaks nowhere, by ICU's dictionaries
        LineBreakMeasurer measurer = new LineBreakMeasurer(styled.getIterator(), new DictionaryLineBreaks(), CONTEXT);
        while (measurer.getPosition() < text.length()) {
            int start = measurer.getPosition();
            // The width of the line without the white space at its end
            float visible = measurer.nextLayout(width).getVisibleAdvance();
            int end = measurer.getPosition();
            // The line, a run of one font at a time
            List<Integer> fontOf = new ArrayList<Integer>();
            List<Integer> glyphs = new ArrayList<Integer>();
            List<Float> positions = new ArrayList<Float>();
            AttributedCharacterIterator runs = styled.getIterator(null, start, end);
            float offset = 0f;
            int runStart = start;
            while (runStart < end) {
                runs.setIndex(runStart);
                int runEnd = Math.min(runs.getRunLimit(TextAttribute.FONT), end);
                java.awt.Font font = (java.awt.Font) runs.getAttribute(TextAttribute.FONT);
                int index = 0;
                while (fonts[index] != font) {
                    index++;
                }
                GlyphVector shaped = font.layoutGlyphVector(
                        CONTEXT, chars, runStart, runEnd, java.awt.Font.LAYOUT_LEFT_TO_RIGHT);
                int count = shaped.getNumGlyphs();
                for (int i = 0; i < count; i++) {
                    // 0xFFFF and 0xFFFE are java.awt.font's invisible glyphs, of a
                    // zero width non-joiner and the like: not glyphs of the font,
                    // and nothing to draw
                    if (shaped.getGlyphCode(i) >= 0xFFFE) {
                        continue;
                    }
                    Point2D p = shaped.getGlyphPosition(i);
                    fontOf.add(index);
                    glyphs.add(shaped.getGlyphCode(i));
                    positions.add(offset + (float) p.getX());
                    positions.add((float) p.getY());
                }
                offset += (float) shaped.getGlyphPosition(count).getX();
                runStart = runEnd;
            }
            lines.add(new ShapedLine(start, end, ints(fontOf), ints(glyphs), floats(positions), visible));
        }
        return lines;
    }

    private static int[] ints(List<Integer> list) {
        int[] array = new int[list.size()];
        for (int i = 0; i < array.length; i++) {
            array[i] = list.get(i);
        }
        return array;
    }

    private static float[] floats(List<Float> list) {
        float[] array = new float[list.size()];
        for (int i = 0; i < array.length; i++) {
            array[i] = list.get(i);
        }
        return array;
    }
}   // End of AwtShaper.java
