/*
 * Stamp.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.io.*;
import java.util.*;

/**
 * Content that is drawn once with the path and text methods of this class,
 * written to the document as a PDF form XObject by complete, and placed on
 * pages with drawOn, at a location, a rotation and a scale, as a Container is.
 * On a page read from an existing PDF it is added to the objects of that PDF
 * by Page.complete, once for the pages of the same objects, so that addObjects
 * can still add them.
 * <p>
 * What a stamp is good at: the content is in the file once, and each
 * placement is the q, the transform and the Do that name it -- 83 bytes for a
 * 200 by 50 point box with two lines of text, against the 367 a Container
 * writes into every page for the same drawing. From the fourth page on the
 * stamp is the smaller of the two: over 100 pages it saves 12,855 bytes of a
 * 104,530 byte file, and over 500 pages 66,052 of 275,553. The whole stamp is
 * one structure element in a PDF/UA document, with the alternate description,
 * the language and the actual text it is given, which is what a logo or a
 * watermark wants. A stamp given neither is an artifact, decoration; but
 * drawn between the addBDC and the addEMC of real content, such as a
 * paragraph whose letters are stamps, each drawn once and placed wherever it
 * appears, it is part of that content, read as its actual text.
 * <p>
 * What it costs: a stamp draws with the methods of this class -- moveTo,
 * lineTo, curveTo, drawRect, fillRect and drawText -- and holds no drawable
 * of its own, so it has no images, no annotations, no tables and no barcodes.
 * Its text needs a font that is embedded in the document: a core font and a
 * CJK font are refused, since a stamp has no map from their characters to
 * their glyphs. It has to be completed before it is drawn, and completed
 * once. On fewer than four pages it is the larger of the two, since its
 * XObject costs about 300 bytes of its own.
 * <p>
 * Use a Container instead to group drawable elements -- Rect, TextLine,
 * Image, Table, a chart, a barcode, an annotation -- that are moved, rotated
 * and scaled together, and to lay a group out once for one page. A container
 * can hold a stamp, so a header written once can be placed inside a group
 * that is rotated with the rest of it.
 * <p>
 * Please see Example_31.
 */
public class Stamp implements Drawable {
    /** The object number of this stamp. */
    protected int objNumber;

    private PDF pdf;
    private float x;
    private float y;
    private float width;
    private float height;
    private boolean drawn;      // Whether its content is drawn, at the height it had
    private float rotateDegrees = 0f;
    private float scaleX = 1f;
    private float scaleY = 1f;
    private ByteArrayOutputStream buf = new ByteArrayOutputStream();
    private List<Font> fonts = new ArrayList<Font>();
    private String language = null;
    private String actualText = null;
    private String altDescription = null;
    private boolean completed = false;
    // A glyph's stamp: its box and its content, compressed
    private String glyphBBox = null;
    private byte[] glyphContent = null;
    // On pages that were read: the number of its name, past those a page
    // holds, and its copy in the objects of the last of them it was added to
    private int readNumber = 0;
    private PDFobj readCopy = null;

    /**
     * Creates a stamp for the specified document.
     *
     * @param pdf the PDF document.
     */
    public Stamp(PDF pdf) {
        this.pdf = pdf;
    }

    /**
     * Sets the size of this stamp, before anything is drawn on it: its y runs
     * down from its top.
     *
     * @param width the width.
     * @param height the height.
     * @return this Stamp object.
     */
    public Stamp setSize(float width, float height) {
        if (drawn && height != this.height) {
            pdf.fail(new IllegalStateException(SIZE_FIRST));
        }
        this.width = width;
        this.height = height;
        return this;
    }

    // The message of a stamp drawn on before its size is set.
    static final String SIZE_FIRST = "Set the size of the stamp before drawing on it: its y runs down from its top.";

    // Returns the y of the stamp's content of the y from its top. Drawn before
    // the stamp had a size, the content was below it, and was not seen
    // (review of 12 October 2026, F13).
    private float stampY(float y) {
        if (height == 0f) {
            pdf.fail(new IllegalStateException(SIZE_FIRST));
        }
        drawn = true;
        return height - y;
    }

    /**
     * Adds a font used by the text on this stamp.
     *
     * @param font the font.
     * @return this Stamp object.
     */
    public Stamp addFont(Font font) {
        if (font.pdf != null && font.pdf != pdf) {
            pdf.fail(new IllegalArgumentException("The font belongs to another PDF."));
            return this;
        }
        font.referenced = true;
        // Fonts of one face share one object, named once
        for (Font f : fonts) {
            if (f.objNumber == font.objNumber) {
                return this;
            }
        }
        fonts.add(font);
        return this;
    }

    /**
     * Sets the location of the top left corner of this stamp on the page.
     *
     * @param x the x coordinate.
     * @param y the y coordinate.
     * @return this Stamp object.
     */
    public Stamp setLocation(float x, float y) {
        this.x = x;
        this.y = y;
        return this;
    }

    /**
     * Sets the language of this stamp, used for accessibility.
     *
     * @param language the language, for example "en-US".
     * @return this Stamp object.
     */
    public Stamp setLanguage(String language) {
        this.language = language;
        return this;
    }

    /**
     * Sets the alternate description of this stamp.
     *
     * @param altDescription the alternate description of the stamp.
     * @return this Stamp object.
     */
    public Stamp setAltDescription(String altDescription) {
        this.altDescription = altDescription;
        return this;
    }

    /**
     * Sets the actual text for this stamp.
     *
     * @param actualText the actual text for the stamp.
     * @return this Stamp object.
     */
    public Stamp setActualText(String actualText) {
        this.actualText = actualText;
        return this;
    }

    private void append(float value) {
        checkNotCompleted();
        if (!FastFloat.isWritable(value)) {
            pdf.fail(new IllegalArgumentException(FastFloat.NOT_WRITABLE));
        }
        byte[] bytes = FastFloat.toByteArray(value);
        buf.write(bytes, 0, bytes.length);
    }

    // A character of the content, an operator such as c or a newline: without
    // this, Java widened a char to a float and wrote 99 for c and 10 for a
    // newline (the cleanup scan of 23 November 2026)
    private void append(char c) {
        checkNotCompleted();
        buf.write((byte) c);
    }

    private void append(String str) {
        checkNotCompleted();
        byte[] bytes = Util.utf8(str);
        buf.write(bytes, 0, bytes.length);
    }

    // The content drawn after complete() would be lost.
    private void checkNotCompleted() {
        if (completed) {
            pdf.fail(new IllegalStateException("The stamp was already completed."));
        }
    }

    // Writes the three components of an RGB color and the operator, rg or RG.
    private void appendRGB(float[] rgbColor, String operator) {
        append(rgbColor[0]);
        append(" ");
        append(rgbColor[1]);
        append(" ");
        append(rgbColor[2]);
        append(operator);
    }

    /**
     * Sets the fill color for the content drawn after it.
     *
     * @param rgbColor the red, green and blue components, from 0.0 to 1.0.
     * @return this Stamp object.
     */
    public Stamp setFillColor(float[] rgbColor) {
        appendRGB(rgbColor, " rg\n");
        return this;
    }

    /**
     * Sets the fill color for the content drawn after it.
     * Color.transparent leaves it unchanged.
     *
     * @param color the color as a 0xRRGGBB value, for example Color.blue.
     * @return this Stamp object.
     */
    public Stamp setFillColor(int color) {
        if (color == Color.transparent) {
            return this;
        }
        return setFillColor(Util.toRGB(color));
    }

    /**
     * Sets the stroke color for the content drawn after it.
     *
     * @param rgbColor the red, green and blue components, from 0.0 to 1.0.
     * @return this Stamp object.
     */
    public Stamp setStrokeColor(float[] rgbColor) {
        appendRGB(rgbColor, " RG\n");
        return this;
    }

    /**
     * Sets the stroke color for the content drawn after it.
     * Color.transparent leaves it unchanged.
     *
     * @param color the color as a 0xRRGGBB value, for example Color.blue.
     * @return this Stamp object.
     */
    public Stamp setStrokeColor(int color) {
        if (color == Color.transparent) {
            return this;
        }
        return setStrokeColor(Util.toRGB(color));
    }

    /**
     * Sets the stroke width for the content drawn after it.
     *
     * @param width the stroke width.
     * @return this Stamp object.
     */
    public Stamp setStrokeWidth(float width) {
        if (width < 0f) {
            pdf.fail(new IllegalArgumentException("The stroke width cannot be negative."));
        }
        append(width);
        append(" w\n");
        return this;
    }

    /**
     * Begins a new path at the specified point.
     *
     * @param x the x coordinate.
     * @param y the y coordinate.
     * @return this Stamp object.
     */
    public Stamp moveTo(float x, float y) {
        append(x);
        append(" ");
        append(stampY(y));
        append(" m\n");
        return this;
    }

    /**
     * Adds a straight line from the current point to the specified point.
     *
     * @param x the x coordinate.
     * @param y the y coordinate.
     * @return this Stamp object.
     */
    public Stamp lineTo(float x, float y) {
        append(x);
        append(" ");
        append(stampY(y));
        append(" l\n");
        return this;
    }

    /**
     * Adds a cubic Bézier curve from the current point.
     *
     * @param x1 the x coordinate of the first control point.
     * @param y1 the y coordinate of the first control point.
     * @param x2 the x coordinate of the second control point.
     * @param y2 the y coordinate of the second control point.
     * @param x3 the x coordinate of the end point.
     * @param y3 the y coordinate of the end point.
     * @return this Stamp object.
     */
    public Stamp curveTo(
            float x1,
            float y1,
            float x2,
            float y2,
            float x3,
            float y3) {
        append(x1);
        append(" ");
        append(stampY(y1));
        append(" ");
        append(x2);
        append(" ");
        append(stampY(y2));
        append(" ");
        append(x3);
        append(" ");
        append(stampY(y3));
        append(" c\n");
        return this;
    }

    /**
     * Strokes the current path.
     *
     * @return this Stamp object.
     */
    public Stamp strokePath() {
        append("S\n");
        return this;
    }

    /**
     * Closes and strokes the current path.
     *
     * @return this Stamp object.
     */
    public Stamp closePath() {
        append("s\n");
        return this;
    }

    /**
     * Fills the current path.
     *
     * @return this Stamp object.
     */
    public Stamp fillPath() {
        append("f\n");
        return this;
    }

    /**
     * Closes, fills and strokes the current path.
     *
     * @return this Stamp object.
     */
    public Stamp closeFillAndStrokePath() {
        append("b\n");
        return this;
    }

    /**
     * Draws the outline of a rectangle.
     *
     * @param x the x coordinate of the top left corner.
     * @param y the y coordinate of the top left corner.
     * @param w the width.
     * @param h the height.
     * @return this Stamp object.
     */
    public Stamp drawRect(float x, float y, float w, float h) {
        moveTo(x, y);
        lineTo(x + w, y);
        lineTo(x + w, y + h);
        lineTo(x, y + h);
        closePath();
        return this;
    }

    /**
     * Draws a filled rectangle.
     *
     * @param x the x coordinate of the top left corner.
     * @param y the y coordinate of the top left corner.
     * @param w the width.
     * @param h the height.
     * @return this Stamp object.
     */
    public Stamp fillRect(float x, float y, float w, float h) {
        moveTo(x, y);
        lineTo(x + w, y);
        lineTo(x + w, y + h);
        lineTo(x, y + h);
        fillPath();
        return this;
    }

    /**
     * Draws text using the font, font size, location and text in the parameters.
     *
     * @param parameters the text parameters.
     * @return this Stamp object.
     */
    public Stamp drawText(TextParameters parameters) {
        return drawText(parameters.font, parameters.fontSize, parameters.x, parameters.y, parameters.text);
    }

    /**
     * Draws text on this stamp.
     *
     * @param font the font. The stamp adds it to its fonts.
     * @param fontSize the font size.
     * @param x the x coordinate.
     * @param y the y coordinate.
     * @param text the text.
     * @return this Stamp object.
     */
    public Stamp drawText(Font font, float fontSize, float x, float y, String text) {
        if (font == null || text == null) {
            pdf.fail(new IllegalArgumentException("Stamp text needs a font and a text."));
        }
        if (font.isCoreFont || font.isCJK) {
            pdf.fail(new IllegalArgumentException("A stamp draws text with an embedded font, not a core or CJK font."));
        }
        addFont(font);
        append("BT\n");
        append("/F");
        append(font.objNumber);
        append(" ");
        append(fontSize);
        append(" Tf\n");
        append(x);
        append(" ");
        append(stampY(y));
        append(" Td\n");
        append("<");
        drawText(font, text);
        append("> Tj\n");
        append("ET\n");
        return this;
    }

    /**
     * Rotates this stamp around its center: clockwise for a positive angle, as
     * every rotation in PDFjet turns, and counterclockwise for a negative angle.
     *
     * @param degrees the rotation angle in degrees.
     * @return this Stamp object.
     */
    public Stamp setRotation(float degrees) {
        // The rotation of the page turns counterclockwise.
        this.rotateDegrees = -degrees;
        return this;
    }

    /**
     * Scales this stamp around its center when it is placed on a page.
     *
     * @param factor the scale factor; 1 is the size of the stamp.
     * @return this Stamp object.
     */
    public Stamp scaleBy(float factor) {
        return scaleBy(factor, factor);
    }

    /**
     * Scales this stamp around its center when it is placed on a page.
     *
     * @param sx the horizontal scale factor.
     * @param sy the vertical scale factor.
     * @return this Stamp object.
     */
    public Stamp scaleBy(float sx, float sy) {
        this.scaleX = sx;
        this.scaleY = sy;
        return this;
    }

    /**
     * Writes this stamp to the document as a form XObject. Call it once, after
     * drawing the content and before drawOn. A stamp completed before anything
     * else is written to the document is written when it is first drawn on a
     * page of the document, as the objects of an existing PDF can still be
     * added then; on a page read from an existing PDF it is added to the
     * objects of that PDF by Page.complete, once for the pages of the same
     * objects.
     *
     * @throws Exception if an input or output exception occurred.
     */
    public void complete() throws Exception {
        if (completed) {
            pdf.fail(new IllegalStateException("complete() was already called on the stamp."));
        }
        completed = true;
        if (pdf.getObjNumber() > 0) {
            write();
        }
    }

    // Writes this stamp to the document as a form XObject.
    private void write() throws IOException {
        if (glyphContent != null) {
            writeGlyph();
            return;
        }
        pdf.newObj();
        pdf.append(Token.BEGIN_DICTIONARY);
        pdf.append("/Type /XObject\n");
        pdf.append("/Subtype /Form\n");

        pdf.append("/BBox [0 0 ");
        pdf.append(width);
        pdf.append(' ');
        pdf.append(height);
        pdf.append("]\n");

        pdf.append("/Resources <<\n");
        if (fonts.size() > 0) {
            pdf.append("/Font <<\n");
            for (Font font : fonts) {
                pdf.append("/F");
                pdf.append(font.objNumber);
                pdf.append(" ");
                pdf.append(font.objNumber);
                pdf.append(" 0 R\n");
            }
            pdf.append(">>\n");
        }
        pdf.append(">>\n");
        // Encrypted as every other stream of an encrypted document, which the
        // stamp's was not: a reader decrypted its plain bytes, and the stamp
        // was lost (review of 11 October 2026, #1)
        byte[] content = buf.toByteArray();
        if (pdf.encryption != null) {
            content = AES256.encrypt(content, pdf.encryption.getKey());
        }
        pdf.appendStreamBody(content);
        pdf.stamps.add(this);
        objNumber = pdf.getObjNumber();
    }

    // A stamp of the outline of a glyph, which Page.drawGlyphs draws once and
    // places wherever the glyph is drawn: the path in the units of the font,
    // y up, filled in the color of the page it is placed on, the box of its
    // points its bounding box, its content compressed. The placement scales
    // the units to the size of the font.
    static Stamp ofGlyph(PDF pdf, GlyphOutline.Path path) throws IOException {
        Stamp stamp = new Stamp(pdf);
        stamp.completed = true;
        stamp.width = (float) (path.xMax - path.xMin);
        stamp.height = (float) (path.yMax - path.yMin);
        stamp.glyphBBox = GlyphOutline.decimals(Math.floor(path.xMin), 0) + " "
                + GlyphOutline.decimals(Math.floor(path.yMin), 0) + " "
                + GlyphOutline.decimals(Math.ceil(path.xMax), 0) + " "
                + GlyphOutline.decimals(Math.ceil(path.yMax), 0);
        stamp.glyphContent = Compressor.deflate(Util.utf8(path.operators + "f\n"));
        return stamp;
    }

    // Writes the stamp of a glyph to the document, when it is first placed on
    // a page of the document.
    private void writeGlyph() throws IOException {
        byte[] content = glyphContent;
        if (pdf.encryption != null) {
            content = AES256.encrypt(content, pdf.encryption.getKey());
        }
        pdf.newObj();
        pdf.append("<<\n/Subtype /Form\n/BBox [");
        pdf.append(glyphBBox);
        pdf.append("]\n/Filter /FlateDecode\n");
        pdf.appendStreamBody(content);
        pdf.stamps.add(this);
        objNumber = pdf.getObjNumber();
    }

    // Places the stamp of a glyph on the page, by the matrix of the
    // placement, its six numbers written: q, the matrix, Do and Q.
    void placeGlyph(Page page, String matrix) {
        page.append("q ");
        page.append(matrix);
        page.append(" cm ");
        page.append(nameOn(page));
        page.append(" Do Q\n");
    }

    // Returns the name of this stamp in the resources of the page: on a page
    // of the document the stamp, written the first time, and on a page that
    // was read its copy in the objects, which Page.complete adds.
    private String nameOn(Page page) {
        if (page.pageObj != null) {
            if (readNumber == 0) {
                readNumber = ++page.pdf.readStamps;
            }
            return page.readResourceName("/XObject", "/Fm", readNumber, this);
        }
        if (objNumber == 0) {
            try {
                write();
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
        }
        return page.resourceName("/XObject", "/Fm", objNumber, null, objNumber);
    }

    // Adds this stamp to the objects of a PDF that was read, once for all the
    // pages of the same objects, and returns a reference to it. A font of the
    // objects is named by its number there; a font of the document, which only
    // merge can take, by a placeholder of its number.
    List<String> addToObjects(List<PDFobj> objects) {
        if (!Page.inObjects(readCopy, objects)) {
            List<String> dict = new ArrayList<String>();
            byte[] stream;
            if (glyphContent != null) {
                dict.addAll(Arrays.asList("<<", "/Subtype", "/Form", "/BBox", "["));
                dict.addAll(Arrays.asList(glyphBBox.split(" ")));
                dict.addAll(Arrays.asList("]", "/Filter", "/FlateDecode"));
                stream = glyphContent;
            } else {
                dict.addAll(Arrays.asList("<<", "/Type", "/XObject", "/Subtype", "/Form", "/BBox", "[", "0", "0",
                        Page.number(width), Page.number(height), "]", "/Resources", "<<"));
                if (!fonts.isEmpty()) {
                    dict.add("/Font");
                    dict.add("<<");
                    for (Font font : fonts) {
                        int number = font.objNumber;
                        if (font.pdf != null) {
                            PDFobj written = new PDFobj();
                            written.number = objects.size() + 1;
                            written.writtenNumber = font.objNumber;
                            objects.add(written);
                            number = written.number;
                        }
                        dict.addAll(Arrays.asList("/F" + font.objNumber, String.valueOf(number), "0", "R"));
                    }
                    dict.add(">>");
                }
                dict.add(">>");
                stream = buf.toByteArray();
            }
            dict.addAll(Arrays.asList("/Length", String.valueOf(stream.length), ">>"));
            PDFobj obj = new PDFobj();
            obj.number = objects.size() + 1;
            obj.dict.addAll(dict);
            obj.stream = stream;
            objects.add(obj);
            readCopy = obj;
        }
        return Arrays.asList(String.valueOf(readCopy.number), "0", "R");
    }

    /**
     * Draws the supplied text using the given {@link Font}.
     *
     * @param font the font that supplies glyph information
     * @param str  the text to render
     */
    private void drawText(Font font, String str) {
        final int length = str.length();            // number of UTF‑16 code units
        int i = 0;
        while (i < length) {
            int codePoint = str.codePointAt(i);     // full Unicode scalar value
            i += Character.charCount(codePoint);    // advance 1 or 2 char positions
            if (notDrawn(font, codePoint)) {
                continue;
            }

            // The glyphs Page draws. The .notdef glyph of a character the font
            // does not have is drawn in a marked content span with the
            // character as its actual text, as on a page, and so is a glyph
            // the ToUnicode map gives another character, and one with a joiner
            // after it that the font has no glyph for, whose actual text has
            // the joiner too: it was left out (review of 12 October 2026, R34).
            int gid = Page.glyphOf(font, codePoint);
            font.useGlyph(gid);
            font.useChar(codePoint, gid);
            int joiner = joinerAfter(font, str, i);
            if (font.lacks(codePoint) || font.drawnAsAnother(codePoint) || joiner != 0) {
                String text = Page.textOf(font, codePoint);
                if (joiner != 0) {
                    text += (char) joiner;
                }
                append("> Tj\n/Span <</ActualText <");
                append(Page.toUTF16Hex(text));
                append(">>> BDC\n<");
                appendCodePointAsHex(gid);
                append("> Tj\n");
                if (joiner != 0) {
                    // A space that takes no room stands in for the joiner, as
                    // on a page, see Page.appendGlyphWithActualText.
                    int space = font.unicodeToGID.get(0x0020);
                    font.useGlyph(space);
                    append("[<");
                    appendCodePointAsHex(space);
                    append("> ");
                    append(1000f * font.glyphAdvance(space) / font.unitsPerEm);
                    append("] TJ\n");
                }
                append("EMC\n<");
            } else {
                appendCodePointAsHex(gid);
            }
        }
    }

    // Returns true for what Page leaves out, which a stamp leaves out too: the
    // byte order mark, the marks of direction, a joiner the font has no glyph
    // for, and what Unicode does not draw; each was drawn as a box, wider than
    // stringWidth measured the text (review of 11 October 2026, #10).
    private static boolean notDrawn(Font font, int c) {
        return c == 0xFEFF || c == 0x200E || c == 0x200F || Font.isIgnorable(c)
                || ((c == 0x200C || c == 0x200D) && font.unicodeToGID.get(c) == 0);
    }

    // Returns the zero width non-joiner or joiner the font has no glyph for
    // that goes with the glyph before the index, the last of them before the
    // next character drawn, as on a page, or 0 if there is none.
    private static int joinerAfter(Font font, String str, int i) {
        int joiner = 0;
        while (i < str.length()) {
            int c = str.codePointAt(i);
            if (!notDrawn(font, c)) {
                break;
            }
            if (c == 0x200C || c == 0x200D) {
                joiner = c;
            }
            i += Character.charCount(c);
        }
        return joiner;
    }

    private void append(Point point) {
        append(point.x);
        append(" ");
        append(stampY(point.y));
        append(" ");
    }

    /**
     * Draws a path through the points.
     *
     * @param path the points. Control points define Bézier curves.
     * @param pathOperator the path operator, for example PathOperator.STROKE.
     * Fewer than two points paint nothing. A path that ends on a control
     * point, whose curve has no end, is refused and nothing of it is drawn.
     * @throws Exception if an input or output exception occurred.
     */
    public void drawPath(List<Point> path, PathOperator pathOperator) throws Exception {
        if (path.size() < 2) {
            return; // A path needs two points to paint anything.
        }
        String message = Page.pathError(path);
        if (message != null) {
            pdf.fail(new IllegalArgumentException(message));
            return;
        }
        Point point = path.get(0);
        moveTo(point.x, point.y);
        char controlPoint = '\0';
        for (int i = 1; i < path.size(); i++) {
            point = path.get(i);
            if (point.controlPoint != '\0') {
                controlPoint = point.controlPoint;
                append(point);
            } else {
                if (controlPoint != '\0') {
                    append(point);
                    append(controlPoint);
                    append('\n');
                    controlPoint = '\0';
                } else {
                    lineTo(point.x, point.y);
                }
            }
        }
        append(pathOperator.operator);
        append('\n');
    }

    private void appendCodePointAsHex(int codePoint) {
        buf.write(Page.HEX[(codePoint >> 12) & 0xF]);
        buf.write(Page.HEX[(codePoint >> 8)  & 0xF]);
        buf.write(Page.HEX[(codePoint >> 4)  & 0xF]);
        buf.write(Page.HEX[codePoint & 0xF]);
    }

    /**
     * Draws this stamp on the specified page.
     *
     * @param page the page.
     * @return the x and y coordinates of the bottom right corner of this stamp.
     */
    public float[] drawOn(Page page) {
        if (page == null) {
            return new float[] { this.x + width, this.y + height };  // Measured, not drawn
        }
        if (page.pdf != pdf) {
            page.pdf.fail(new IllegalArgumentException("The stamp belongs to another PDF."));
        }
        if (!completed) {
            page.pdf.fail(new IllegalStateException("Call complete() on the stamp before drawing it."));
        }
        if (width == 0f || height == 0f || scaleX == 0f || scaleY == 0f) {
            return new float[] { this.x + width, this.y + height };  // Nothing to paint.
        }
        // Described, the stamp is read; otherwise it is decoration. Undescribed
        // inside the real content of a tagged page, such as a paragraph whose
        // letters are stamps, it is part of that content: marked as an artifact
        // there it would break PDF/UA (ISO 14289-1, 7.1).
        boolean partOfContent = Util.isEmpty(altDescription) && Util.isEmpty(actualText)
                && page.insideTaggedContent();
        if (!partOfContent) {
            page.addShapeBDC(language, actualText, altDescription);
        }
        page.saveGraphicsState();

        float drawX = this.x;
        float drawY = (page.height - this.height) - this.y;

        // 5. POSITION: move to desired location on page
        page.append("1 0 0 1 ");
        page.append(drawX);
        page.append(' ');
        page.append(drawY);
        page.append(" cm\n");

        // 4. MOVE BACK: after rotation
        page.append("1 0 0 1 ");
        page.append(width/2);
        page.append(' ');
        page.append(height/2);
        page.append(" cm\n");

        // 3. ROTATE: rotate around origin
        double radians = rotateDegrees * (Math.PI / 180);
        page.appendRotation((float) Math.cos(radians), (float) Math.sin(radians));

        // SCALE: around the center, like a Container
        if (scaleX != 1f || scaleY != 1f) {
            page.appendPrecise(scaleX);
            page.append(" 0 0 ");
            page.appendPrecise(scaleY);
            page.append(" 0 0 cm\n");
        }

        // 2. MOVE: move the center of the object to origin
        page.append("1 0 0 1 ");
        page.append(-width/2);
        page.append(' ');
        page.append(-height/2);
        page.append(" cm\n");

        // 1. DRAW: draw the object
        page.append(nameOn(page));
        page.append(" Do\n");

        page.restoreGraphicsState();
        if (!partOfContent) {
            page.addEMC();
        }

        return new float[] { this.x + width, this.y + height };
    }
}   // End of Stamp.java

