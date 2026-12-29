/*
 * Page.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.io.*;
import java.nio.charset.StandardCharsets;
import java.util.*;

/**
 * Used to create PDF page objects.
 *
 * Please note:
 * <pre>
 * The coordinate (0f, 0f) is the top left corner of the page.
 * The size of the pages are represented in points.
 * 1 point is 1/72 inches.
 * </pre>
 */
final public class Page {
    /** The PDF this page belongs to. */
    protected PDF pdf;
    /** The page object, when the page was read from an existing PDF. */
    protected PDFobj pageObj;
    // On a page that was read: what the names of the resources of the PDF are
    // raised by, past the names it holds, and the resources drawn with
    private int resourceBase;
    private final List<ReadResource> readResources = new ArrayList<ReadResource>();
    private final Set<String> readNames = new HashSet<String>();    // Those of the readResources
    private FormDrawing form = null;        // The form being drawn, or null
    /** The object number of this page. */
    protected int objNumber;
    /** The content stream of this page. */
    protected ByteArrayOutputStream buf;

    /** The text rendering mode. */
    protected int renderingMode = 0;
    /** Whether a text rendering mode other than 0 was written. */
    private boolean renderingModeSet = false;
    /** The page width. */
    protected float width;
    /** The page height. */
    protected float height;

    /** The crop box, or null. */
    protected float[] cropBox = null;
    /** The bleed box, or null. */
    protected float[] bleedBox = null;
    /** The trim box, or null. */
    protected float[] trimBox = null;
    /** The art box, or null. */
    protected float[] artBox = null;

    private float[] brushColor = {0f, 0f, 0f};
    // A color passed to the methods that take an array, filled from a packed
    // color each time; those methods copy the colors they keep.
    private final float[] packedRGB = new float[3];
    private float[] penColor = {0f, 0f, 0f};
    // True when the content has set the brush or the pen to the RGB color above,
    // so setting it again writes nothing. False on a new page, whose colors are
    // not written yet, and after a CMYK color. The pen width and the font of the
    // text are kept the same way, and q and Q save and restore all of them, as
    // they save and restore the graphics state of the PDF.
    private boolean brushColorWritten = false;
    private boolean penColorWritten = false;
    private boolean penWidthWritten = false;
    private Font writtenFont = null;        // The font of the last Tf, or null
    private float writtenFontSize = 0f;
    // The size was written as it is, for SVG text, not rounded to two places
    private boolean writtenFontPrecise = false;

    private float[] tmx = new float[] {1f, 0f, 0f, 1f};
    private float textFontSize = 0f;    // The font size of the text drawn last
    private float textRise = 0f;
    // The font of the string of glyphs being drawn when it kerns, and the
    // glyph drawn last, or -1: appendGlyph puts the kerning of each pair
    // between the two glyphs. For a core font, the code of the character
    // drawn last.
    private Font kernFont;
    private int kernPrevious = -1;
    // True while colored text is drawn, word by word: the kerning goes on
    // from the last glyph of a word to the first of the next, as stringWidth
    // measures the whole text.
    private boolean kernChain;
    // The bytes of the text matrix, written for every string while the page
    // has a text rotation. setTextRotation fills them, and drawString reads
    // them only where tmx is not the identity, which is only after it ran.
    private byte[] tm0;
    private byte[] tm1;
    private byte[] tm2;
    private byte[] tm3;

    private float penWidth = 1f;    // The PDF default, as no w is written first

    CapStyle lineCapStyle = CapStyle.BUTT;
    JoinStyle lineJoinStyle = JoinStyle.MITER;
    String strokeDashPattern = "[] 0";
    // The borders of the cells of the table being drawn on the page, which
    // the table writes as continuous lines, or null.
    TableLines tableLines = null;
    // Counts the calls that set the pen, so that the table can tell whether
    // the pen was set after the borders of the last cell it kept.
    int penChanges = 0;
    // The states that saveGraphicsState saved and restoreGraphicsState restores.
    private final List<State> savedStates = new ArrayList<State>();
    // The addBDC and addArtifactBMC calls that addEMC has not ended yet.
    private int markedContentDepth = 0;
    // The markedContentDepth of the outermost artifact or figure, whose
    // content is marked no further, or 0 outside of both.
    // Content inside an artifact is not tagged, so an addBDC there writes
    // nothing, and neither does its addEMC.
    private int artifactDepth = 0;
    // The structure element that the elements of addBDC and addAnnotation
    // become the kids of, like a table cell, or null for the Document element.
    StructElement structParent = null;
    // The elements that beginStructElement was called for and endStructElement
    // has not been called for yet, innermost last.
    private final List<StructElement> structElementStack = new ArrayList<StructElement>();
    // While this is set, the marked content of what is drawn belongs to it
    // rather than to an element of its own: a paragraph is one element,
    // however many words it is drawn one at a time.
    StructElement mcidParent = null;
    // The element of the text line with an alternate description that is being
    // drawn among the words of mcidParent; see describedWords.
    private StructElement words = null;
    // The figure addBDC began last, whose bounding box setFigureBoundingBox
    // sets, or null.
    private StructElement figure = null;
    // The text line that the text line being drawn is a piece of, or null; and
    // the text line of the Figure that addBDC made last, with the Figure. See
    // figurePiece.
    TextLine pieceOf = null;
    private TextLine pieces = null;
    private StructElement piecesFigure = null;
    // The transform of the containers that what is drawn is in, which moves,
    // turns and scales it with its cm operators, or null outside of one: a
    // point x, y of the drawing is at t[0]*x + t[2]*y + t[4], t[1]*x +
    // t[3]*y + t[5] on the page, from its top left corner. The rectangles of
    // the links and the bounding boxes of the figures drawn in a container
    // are moved with it, as the content stream does not move them.
    private float[] transform = null;
    // True once the page is added to its PDF.
    boolean added = false;
    // The dictionary of a page merged from a document that was read, with the
    // object numbers of this document, or null for a page drawn with PDFjet.
    List<String> mergedDict = null;

    /** The rotation of this page in degrees: 0, 90, 180 or 270. */
    protected float rotateDegrees = 0f;

    /** The object numbers of the content streams. */
    protected final List<Integer> contents = new ArrayList<Integer>();
    /** The annotations on this page. */
    protected final List<Annotation> annots = new ArrayList<Annotation>();
    /** The destinations on this page. */
    protected final List<Destination> destinations= new ArrayList<Destination>();
    /** The structure elements on this page. */
    protected List<StructElement> structures = new ArrayList<StructElement>();

    private int mcid = 0;

    /*
     * From Android's Matrix object:
     */
    /** Index of the horizontal scale in an Android Matrix value array. */
    public static final int MSCALE_X = 0;
    /** Index of the horizontal skew in an Android Matrix value array. */
    public static final int MSKEW_X  = 1;
    /** Index of the horizontal translation in an Android Matrix value array. */
    public static final int MTRANS_X = 2;
    /** Index of the vertical skew in an Android Matrix value array. */
    public static final int MSKEW_Y  = 3;
    /** Index of the vertical scale in an Android Matrix value array. */
    public static final int MSCALE_Y = 4;
    /** Index of the vertical translation in an Android Matrix value array. */
    public static final int MTRANS_Y = 5;

    /** Pass as addPageToPDF to create a page that is not added to the PDF right away. */
    public static final boolean DETACHED = false;

    /**
     *  Creates page object and add it to the PDF document.
     *
     *  Please note:
     *  <pre>
     *  The coordinate (0f, 0f) is the top left corner of the page.
     *  The size of the pages are represented in points.
     *  1 point is 1/72 inches.
     *  </pre>
     *
     *  @param pdf the pdf object.
     *  @param pageSize the page size of this page.
     *  @throws Exception  If an input or output
     *                     exception occurred
     */
    public Page(PDF pdf, PageSize pageSize) throws Exception {
        this(pdf, pageSize, true);
    }

    /**
     *  Creates page object and add it to the PDF document.
     *
     *  Please note:
     *  <pre>
     *  The coordinate (0f, 0f) is the top left corner of the page.
     *  The size of the pages are represented in points.
     *  1 point is 1/72 inches.
     *  </pre>
     *
     *  @param pdf the pdf object.
     *  @param pageSize the page size of this page.
     *  @param addPageToPDF boolean flag.
     *  @throws Exception  If an input or output exception occurred
     */
    public Page(PDF pdf, PageSize pageSize, boolean addPageToPDF) throws Exception {
        this.pdf = pdf;
        width = pageSize.getWidth();
        height = pageSize.getHeight();
        if (pdf.completed) {
            pdf.fail(new IllegalStateException("The PDF was already completed."));
        }
        // The page size limits of the PDF specification, in Annex C.
        if (!(width >= 3f && width <= 14400f && height >= 3f && height <= 14400f)) {
            pdf.fail(new IllegalArgumentException("A page must be from 3 to 14400 points wide and high."));
        }
        pdf.pagesCreated++;
        buf = new ContentBuffer(8192);
        if (addPageToPDF) {
            pdf.addPage(this);
        }
    }

    /**
     * Creates a page from a page object of an existing PDF.
     *
     * @param pdf the PDF document.
     * @param pageObj the page object.
     */
    public Page(PDF pdf, PDFobj pageObj) {
        this.pdf = pdf;
        this.pageObj = removeComments(pageObj);
        PageSize pageSize = pageObj.getPageSize();
        width = pageSize.getWidth();
        height = pageSize.getHeight();
        buf = new ContentBuffer(8192);
        resourceBase = pageObj.maxResourceNumber();
        this.saveGraphicsState();
        float[] origin = pageObj.mediaBoxOrigin();
        if (origin[0] != 0f || origin[1] != 0f) {
            // The page starts at the corner of its /MediaBox: at 0, 0 of a box
            // of [100 100 712 892] the drawing was outside the page (review of
            // 12 October 2026, F2)
            append("1 0 0 1 ");
            append(origin[0]);
            append(" ");
            append(origin[1]);
            append(" cm\n");
        }
        if (pageObj.gsNumber != -1) {
            append("/GS");
            append(pageObj.gsNumber + 1);
            append(" gs\n");
        }
    }

    // A page merged from a document that was read. Its dictionary is written
    // when the PDF is completed, under the object number reserved for it, and
    // nothing can be drawn on it.
    Page(PDF pdf, int objNumber, List<String> mergedDict) {
        this.pdf = pdf;
        this.objNumber = objNumber;
        this.mergedDict = mergedDict;
        this.added = true;
        this.buf = new WrittenContent(pdf);
    }

    private PDFobj removeComments(PDFobj obj) {
        List<String> list = new ArrayList<String>();
        boolean comment = false;
        for (String token : obj.dict) {
            if (token.equals("%")) {
                comment = true;
            } else {
                if (token.startsWith("/")) {
                    comment = false;
                    list.add(token);
                } else {
                    if (!comment) {
                        list.add(token);
                    }
                }
            }
        }
        obj.dict = list;
        return obj;
    }

    /**
     * Adds core font resource to the page.
     *
     * @param coreFont the core font.
     * @param objects the objects list.
     * @return the font object.
     */
    public Font addResource(int coreFont, List<PDFobj> objects) {
        return pageObj.addResource(coreFont, objects);
    }

    /**
     * Adds image resource to the page.
     *
     * @param image the image.
     * @param objects the page objects.
     */
    public void addResource(Image image, List<PDFobj> objects) {
        pageObj.addResource(image, objects);
    }

    /**
     * Adds resource to the page.
     *
     * @param font the font.
     * @param objects the objects list.
     */
    public void addResource(Font font, List<PDFobj> objects) {
        pageObj.addResource(font, objects);
    }

    /**
     * Completes adding content to the existing PDF. The content of the page
     * is drawn first, in a q and a Q of its own, so that what it leaves set, a
     * scale or a text rendering mode, does not change what is drawn after it;
     * and a page with no content gets this one (review of 12 October 2026,
     * F2).
     *
     * @param objects the objects of the PDF the page is of.
     */
    public void complete(List<PDFobj> objects) {
        // The stamps, groups of optional content and fades drawn on it are
        // added to the objects, once for the pages of the same objects.
        restoreGraphicsState();
        checkBalanced();
        // By category, in their order, each of them added to the page once
        Map<String, List<Object[]>> entries = new LinkedHashMap<String, List<Object[]>>();
        for (ReadResource resource : readResources) {
            List<Object[]> list = entries.get(resource.category);
            if (list == null) {
                list = new ArrayList<Object[]>();
                entries.put(resource.category, list);
            }
            list.add(new Object[] {resource.name, addReadResource(resource, objects)});
        }
        for (Map.Entry<String, List<Object[]>> category : entries.entrySet()) {
            pageObj.addResourceEntries(category.getKey(), category.getValue(), objects);
        }
        byte[] content = getContent();
        byte[] after = new byte[content.length + 2];
        after[0] = 'Q';
        after[1] = '\n';
        System.arraycopy(content, 0, after, 2, content.length);
        if (!pageObj.wrapContents(new byte[] {'q', '\n'}, after, objects)) {
            pdf.fail(new IllegalStateException(
                    "The /Contents of the page is not a stream or an array of streams: nothing can be drawn on it."));
        }
        // The annotations join the page's own, each under a number of the
        // objects that is written with the PDF, at the corner of the /MediaBox
        // as the content is. They were lost without a word (9.2.4).
        float[] origin = pageObj.mediaBoxOrigin();
        for (Annotation annotation : annots) {
            annotation.x1 += origin[0];
            annotation.x2 += origin[0];
            annotation.y1 += origin[1];
            annotation.y2 += origin[1];
            PDFobj placeholder = new PDFobj();
            placeholder.number = objects.size() + 1;
            placeholder.annotation = annotation;
            objects.add(placeholder);
            if (!pageObj.addAnnotReference(placeholder.number, objects)) {
                pdf.fail(new IllegalStateException(
                        "The /Annots of the page is not an array: no annotation can be added to it."));
            }
        }
        annots.clear();
        // The destinations of the page are known to the PDF the objects are
        // added to or merged into, under the number of the page there: a link
        // to one failed complete (review of 11 December 2026, B).
        for (Destination destination : destinations) {
            destination.xPosition += origin[0];
            destination.yPosition += origin[1];
            pageObj.destinations.add(destination);
        }
        destinations.clear();
    }

    // Returns the value of the resource in the dictionary of its category, and
    // adds what it refers to to the objects.
    List<String> addReadResource(ReadResource resource, List<PDFobj> objects) {
        int number = resource.number;
        if (resource.source instanceof ReadSoftMask) {
            return addSoftMaskObjects((ReadSoftMask) resource.source, objects);
        } else if (resource.source instanceof Stamp) {
            return ((Stamp) resource.source).addToObjects(objects);
        } else if (resource.source instanceof OptionalContentGroup) {
            return ((OptionalContentGroup) resource.source).addToObjects(objects);
        } else if (resource.source instanceof PageForm) {
            return ((PageForm) resource.source).addToObjects(this, objects);
        } else if (resource.source instanceof SVGPicture.ReadPicture) {
            return ((SVGPicture.ReadPicture) resource.source).addToObjects(objects);
        } else if (resource.source instanceof Font) {
            Font font = (Font) resource.source;
            number = font.objNumber;
            if (font.pdf == null) {
                return reference(number);   // A font of the objects
            }
        }
        if (number == 0) {
            return resource.value;
        }
        PDFobj written = new PDFobj();
        written.number = objects.size() + 1;
        written.writtenNumber = number;
        objects.add(written);
        return reference(written.number);
    }

    // Returns a reference to the object of the number.
    static List<String> reference(int number) {
        return Arrays.asList(String.valueOf(number), "0", "R");
    }

    // Returns the name for a resource of the PDF on this page, and keeps it for
    // complete on a page that was read: the resources of the PDF do not reach
    // that page, whose own resources have to name it, and its own names stay as
    // they are. The graphics states, stamps and optional content drawn on such a
    // page had no resource: the alpha was lost, and a stamp did not draw (review
    // of 30 October 2026, B2).
    String resourceName(String category, String prefix, int n, List<String> value, int number) {
        return readResourceName(category, prefix, n, value, number, null);
    }

    // Returns the name, the prefix and the number, of what complete adds to
    // the objects of this page that was read: a fade, a stamp, a group, a form or a picture.
    String readResourceName(String category, String prefix, int n, Object source) {
        return readResourceName(category, prefix, n, null, 0, source);
    }

    // Returns true for an object that is among the objects.
    static boolean inObjects(PDFobj obj, List<PDFobj> objects) {
        return obj != null && obj.number <= objects.size() && objects.get(obj.number - 1) == obj;
    }

    // Returns the number as it is written, 0 for one that cannot be.
    static String number(float value) {
        return FastFloat.isWritable(value)
                ? new String(FastFloat.toByteArray(value), StandardCharsets.US_ASCII) : "0";
    }

    // Returns the name of the resource, the prefix and the number, and keeps
    // the resource under it on a page that was read, and in a form, which names
    // its own.
    private String readResourceName(
            String category, String prefix, int n, List<String> value, int number, Object source) {
        if (pageObj != null) {
            n += resourceBase;
        }
        String name = prefix + n;
        keepResource(new ReadResource(category, name, value, number, source));
        return name;
    }

    // Keeps the resource under its name, once, for the form being drawn, or
    // else for the page that was read.
    private void keepResource(ReadResource resource) {
        List<ReadResource> resources = readResources;
        Set<String> names = readNames;
        if (form != null) {
            resources = form.resources;
            names = form.names;
        } else if (pageObj == null) {
            return;
        }
        if (names.add(resource.name)) {
            resources.add(resource);
        }
    }

    /**
     * Checks that every saveGraphicsState has its restoreGraphicsState and every
     * addBDC or addArtifactBMC its addEMC, before the page content is written.
     */
    void checkBalanced() {
        if (!savedStates.isEmpty()) {
            pdf.fail(new IllegalStateException(
                    "A page ends with a saveGraphicsState that has no restoreGraphicsState."));
        }
        if (markedContentDepth != 0) {
            pdf.fail(new IllegalStateException("A page ends with an addBDC or addArtifactBMC that has no addEMC."));
        }
    }

    /**
     * The content of a page. Its writes are not synchronized, as those of
     * ByteArrayOutputStream are, and it writes strings and numbers into its
     * array without making an array for each.
     */
    static class ContentBuffer extends ByteArrayOutputStream {
        ContentBuffer(int size) {
            super(size);
        }

        // Drops what was written after the first bytes.
        void truncate(int size) {
            count = size;
        }

        // Makes room for the bytes, doubling the array as ByteArrayOutputStream does.
        private void reserve(int minCapacity) {
            if (minCapacity < 0) {
                throw new OutOfMemoryError();
            }
            if (minCapacity > buf.length) {
                int capacity = buf.length << 1;
                buf = Arrays.copyOf(buf, capacity < minCapacity ? minCapacity : capacity);
            }
        }

        @Override
        public void write(int b) {
            reserve(count + 1);
            buf[count++] = (byte) b;
        }

        @Override
        public void write(byte[] b, int off, int len) {
            if (off < 0 || off > b.length || len < 0 || len > b.length - off) {
                throw new IndexOutOfBoundsException();
            }
            reserve(count + len);
            System.arraycopy(b, off, buf, count, len);
            count += len;
        }

        // Writes the string as UTF-8, as getBytes does. The characters of an
        // ASCII string, as the operators are, go straight into the array.
        void writeString(String str) {
            int length = str.length();
            reserve(count + length);
            for (int i = 0; i < length; i++) {
                char ch = str.charAt(i);
                if (ch >= 0x80) {
                    byte[] rest = Util.utf8(str.substring(i));
                    write(rest, 0, rest.length);
                    return;
                }
                buf[count++] = (byte) ch;
            }
        }

        // Writes the integer in decimal, as Integer.toString does.
        void writeInt(int n) {
            if (n < 0) {
                if (n == Integer.MIN_VALUE) {
                    writeString(Integer.toString(n));
                    return;
                }
                write('-');
                n = -n;
            }
            int digits = 1;
            for (int v = n; v >= 10; v /= 10) {
                digits++;
            }
            reserve(count + digits);
            for (int i = count + digits - 1; i >= count; i--) {
                buf[i] = (byte) ('0' + n % 10);
                n /= 10;
            }
            count += digits;
        }

        void writeFloat(float f) {
            reserve(count + FastFloat.MAX_LENGTH);
            count = FastFloat.write(f, buf, count);
        }

        // Writes the value as two hexadecimal digits.
        void writeHex2(int value) {
            reserve(count + 2);
            buf[count] = HEX[(value >> 4) & 0xF];
            buf[count + 1] = HEX[value & 0xF];
            count += 2;
        }

        // Writes the value as four hexadecimal digits. This runs for every
        // character of every string drawn, so it is written out straight.
        void writeHex4(int value) {
            reserve(count + 4);
            buf[count] = HEX[(value >> 12) & 0xF];
            buf[count + 1] = HEX[(value >> 8) & 0xF];
            buf[count + 2] = HEX[(value >> 4) & 0xF];
            buf[count + 3] = HEX[value & 0xF];
            count += 4;
        }

        // Writes the value as six hexadecimal digits.
        void writeHex6(int value) {
            reserve(count + 6);
            buf[count] = HEX[(value >> 20) & 0xF];
            buf[count + 1] = HEX[(value >> 16) & 0xF];
            buf[count + 2] = HEX[(value >> 12) & 0xF];
            buf[count + 3] = HEX[(value >> 8) & 0xF];
            buf[count + 4] = HEX[(value >> 4) & 0xF];
            buf[count + 5] = HEX[value & 0xF];
            count += 6;
        }
    }

    /**
     * The content of a page that was written to the PDF. Drawing on it fails,
     * as the drawing would be lost.
     */
    static final class WrittenContent extends ContentBuffer {
        private final PDF pdf;

        WrittenContent(PDF pdf) {
            super(0);
            this.pdf = pdf;
        }

        @Override
        public void write(int b) {
            fail();
        }

        @Override
        public void write(byte[] b, int off, int len) {
            fail();
        }

        @Override
        void writeString(String str) {
            fail();
        }

        @Override
        void writeInt(int n) {
            fail();
        }

        @Override
        void writeFloat(float f) {
            fail();
        }

        @Override
        void writeHex2(int value) {
            fail();
        }

        @Override
        void writeHex4(int value) {
            fail();
        }

        @Override
        void writeHex6(int value) {
            fail();
        }

        private void fail() {
            pdf.fail(new IllegalStateException("The page was already written to the PDF: "
                    + "draw on a page before creating the next page or completing the PDF."));
        }
    }

    /**
     * Returns the page content.
     *
     * @return the page content.
     */
    public byte[] getContent() {
        return buf.toByteArray();
    }

    /**
     *  Adds destination to this page.
     *
     *  @param name The destination name.
     *  @param xPosition The horizontal position of the destination on this page.
     *  @param yPosition The vertical position of the destination on this page.
     *
     *  @return the destination.
     */
    public Destination addDestination(String name, float xPosition, float yPosition) {
        // Moved and turned with the containers it is drawn in, as a link is
        float[] p = transformed(xPosition, yPosition);
        Destination dest = new Destination(name, p[0], height - p[1]);
        destinations.add(dest);
        return dest;
    }

    /**
     *  Adds destination to this page.
     *
     *  @param name The destination name.
     *  @param yPosition The vertical position of the destination on this page.
     *
     *  @return the destination.
     */
    public Destination addDestination(String name, float yPosition) {
        return addDestination(name, 0f, yPosition);
    }

    /**
     *  Returns the width of this page.
     *
     *  @return the width of the page.
     */
    public float getWidth() {
        return width;
    }

    /**
     *  Returns the height of this page.
     *
     *  @return the height of the page.
     */
    public float getHeight() {
        return height;
    }

    /**
     *  Draws a line on the page, using the current color, between the points (x1, y1) and (x2, y2).
     *
     *  @param x1 the first point's x coordinate.
     *  @param y1 the first point's y coordinate.
     *  @param x2 the second point's x coordinate.
     *  @param y2 the second point's y coordinate.
     */
    public void drawLine(
            float x1,
            float y1,
            float x2,
            float y2) {
        moveTo(x1, y1);
        lineTo(x2, y2);
        strokePath();
    }

    /**
     *  Draws string on the page using the specified fonts and coordinates.
     *
     *  @param font the primary font.
     *  @param fallbackFont the fallback font.
     *  @param fontSize the font size.
     *  @param str the string.
     *  @param x the x coordinate.
     *  @param y the y coordinate.
     */
    public void drawString(
            Font font,
            Font fallbackFont,
            float fontSize,
            String str,
            float x,
            float y) {
        drawString(font, fallbackFont, fontSize, str, x, y, new float[] {0f, 0f, 0f}, null);
    }

    /**
     *  Draws the text given by the specified string,
     *  using the specified main font and the current brush color.
     *  If the main font is missing some glyphs - the fallback font is used.
     *  The baseline of the leftmost character is at position (x, y) on the page.
     *
     *  @param font the main font.
     *  @param fallbackFont the fallback font.
     *  @param fontSize the font size.
     *  @param str the string to be drawn.
     *  @param x the x coordinate.
     *  @param y the y coordinate.
     *  @param textColor the text color.
     *  @param highlightColors map used to highlight specific words.
     */
    void drawString(
            Font font,
            Font fallbackFont,
            float fontSize,
            String str,
            float x,
            float y,
            float[] textColor,
            Map<String, Integer> highlightColors) {
        // A fallback font that is the font itself, as a TextLine has by
        // default, draws every character with the font: one run, drawn as
        // with no fallback font, without asking each character which font
        // has it (9 October 2026)
        if (str == null || font.isCJK || fallbackFont == null || fallbackFont.isCJK || fallbackFont == font) {
            drawString(font, fontSize, str, x, y, textColor, highlightColors);
        } else {
            // Each run of the characters drawn with one font is drawn after the run before it.
            Font activeFont = font;
            int start = 0;
            for (int i = 0; i < str.length(); i += Character.charCount(str.codePointAt(i))) {
                Font charFont = Font.fontOf(font, fallbackFont, activeFont, str, i);
                if (charFont != activeFont) {
                    String run = str.substring(start, i);
                    drawString(activeFont, fontSize, run, x, y, textColor, highlightColors);
                    x += activeFont.stringWidth(fontSize, run);
                    start = i;
                    activeFont = charFont;
                }
            }
            drawString(activeFont, fontSize, str.substring(start), x, y, textColor, highlightColors);
        }
    }

    /**
     * Draws the string in black using the specified font.
     * The baseline of the leftmost character is at position (x, y) on the page.
     *
     * @param font the font.
     * @param fontSize the font size.
     * @param str the string to be drawn.
     * @param x the x coordinate.
     * @param y the y coordinate.
     */
    public void drawString(
            Font font,
            float fontSize,
            String str,
            float x,
            float y) {
        drawString(font, fontSize, str, x, y, new float[] {0f, 0f, 0f}, null);
    }

    /**
     *  Draws the text given by the specified string,
     *  using the specified font and the current brush color.
     *  The baseline of the leftmost character is at position (x, y) on the page.
     *
     *  @param font the font to use.
     *  @param fontSize the font size.
     *  @param str the string to be drawn.
     *  @param x the x coordinate.
     *  @param y the y coordinate.
     *  @param textColor the text color.
     *  @param highlightColors map used to highlight specific words.
     */
    void drawString(
            Font font,
            float fontSize,
            String str,
            float x,
            float y,
            float[] textColor,
            Map<String, Integer> highlightColors) {
        if (str == null || str.isEmpty()) {
            return;
        }

        append("BT\n");
        setTextFont(font, fontSize);
        // Tr is graphics state and lasts past ET, so once a mode other than 0 is
        // written, every text after it writes its mode, 0 too (review of 12
        // October 2026, F1).
        if (renderingMode != 0 || renderingModeSet) {
            renderingModeSet = renderingModeSet || renderingMode != 0;
            append(renderingMode);
            append(" Tr\n");
        }

        if (font.skew15 &&
                tmx[0] == 1f &&
                tmx[1] == 0f &&
                tmx[2] == 0f &&
                tmx[3] == 1f) {
            float skew = 0.26f;
            append(tmx[0]);
            append(' ');
            append(tmx[1]);
            append(' ');
            append(tmx[2] + skew);
            append(' ');
            append(tmx[3]);
            append(' ');
            append(x);
            append(' ');
            append(height - y);
            append(" Tm\n");
        } else if (tmx[0] == 1f && tmx[1] == 0f && tmx[2] == 0f && tmx[3] == 1f) {
            // BT sets the line matrix to the identity, which is the text matrix
            // here, so Td puts the text where Tm would, in fewer bytes.
            setTextLocation(x, y);
        } else {
            append(tm0);
            append(' ');
            append(tm1);
            append(' ');
            append(tm2);
            append(' ');
            append(tm3);
            append(' ');
            append(x);
            append(' ');
            append(height - y);
            append(" Tm\n");
        }

        if (highlightColors == null) {
            setBrushColor(textColor);
            showText(font, str);

        } else {
            drawColoredString(font, str, textColor, highlightColors);
        }
        append("ET\n");
    }

    // Shows the string in the font: in a TJ array for a core font, which
    // the kerning needs, or with Tj for an embedded one.
    private void showText(Font font, String str) {
        if (font.isCoreFont) {
            append("[<");
            drawASCIIString(font, str);
            append(">] TJ\n");
        } else {
            append("<");
            drawUnicodeString(font, str);
            append("> Tj\n");
        }
    }

    // Draws the strings of an SVG image with their text matrices, in the brush
    // color, or stroked in the pen color and width for the rendering mode 1.
    void drawSVGText(Font font, float fontSize, List<SVGText.Piece> pieces, int mode) {
        append("BT\n");
        writeTextFont(font, fontSize, true);
        if (mode != 0 || renderingModeSet) {
            renderingModeSet = true;
            append(mode);
            append(" Tr\n");
        }
        for (SVGText.Piece piece : pieces) {
            showSVGText(font, piece.text, piece.matrix);
        }
        append("ET\n");
    }

    // Shows the string of an SVG image with the text matrix.
    private void showSVGText(Font font, String str, float[] tm) {
        // The scale and the rotation need more than hundredths, as in appendPrecise.
        for (int i = 0; i < 6; i++) {
            if (i < 4) {
                appendPrecise(tm[i]);
            } else {
                append(tm[i]);
            }
            append(' ');
        }
        append("Tm\n");
        showText(font, str);
    }

    // Begins a text object whose glyphs clip what is drawn after it, by the
    // rendering mode 7 of ISO 32000-1, 9.3.6: at its ET they are one path,
    // filled by the nonzero rule, which the clip path is intersected with. The
    // graphics state saved around it brings the mode back.
    void beginSVGClipText() {
        append("BT\n");
        renderingModeSet = true;
        append("7 Tr\n");
    }

    // Adds the strings of an SVG image to the text object begun by
    // beginSVGClipText.
    void addSVGClipText(Font font, float fontSize, List<SVGText.Piece> pieces) {
        writeTextFont(font, fontSize, true);
        for (SVGText.Piece piece : pieces) {
            showSVGText(font, piece.text, piece.matrix);
        }
    }

    // Ends that text object.
    void endSVGClipText() {
        append("ET\n");
    }

    private void appendByteAsHex(int b) {
        ((ContentBuffer) buf).writeHex2(b);
    }

    private void drawASCIIString(Font font, String str) {
        str = font.withoutIgnorables(str);
        if (str.isEmpty()) {
            return;
        }
        // The code of each character is looked up once, as the next one of the
        // kerning pair before it is the first one of the pair after it.
        int c1 = font.coreFontCode(str.codePointAt(0));
        for (int i = 0; i < str.length(); ) {
            appendByteAsHex(c1);
            i += Character.charCount(str.codePointAt(i));
            if (i == str.length()) {
                break;
            }
            int c2 = font.coreFontCode(str.codePointAt(i));
            if (font.kernPairs) {
                int kerning = font.kerning(c1, c2);
                if (kerning != 0) {
                    append(">");
                    append(-kerning);
                    append("<");
                }
            }
            c1 = c2;
        }
    }

    /**
     * Appends the string to the page content as hexadecimal glyph codes for the font.
     *
     * @param font the font.
     * @param str the string.
     */
    void drawUnicodeString(Font font, String str) {
        if (str == null || str.isEmpty()) {
            return;
        }
        // A string of PDF/A is 32767 bytes at most, and a glyph two of them: a
        // TextLine of 16384 characters failed veraPDF (review of 12 October
        // 2026, W1)
        if (pdf.isPDFA() && str.codePointCount(0, str.length()) > MAX_PDFA_STRING_GLYPHS) {
            pdf.fail(new IllegalArgumentException(PDFA_STRING_TOO_LONG));
        }
        if (font.kerns()) {
            if (!kernChain || kernFont != font) {
                kernPrevious = -1;
            }
            kernFont = font;
            if (!kernChain) {
                try {
                    appendUnicodeString(font, str);
                } finally {
                    kernFont = null;
                }
                return;
            }
        }
        appendUnicodeString(font, str);
    }

    // Appends the glyphs of the string, see drawUnicodeString.
    private void appendUnicodeString(Font font, String str) {
        // A plain loop over codePointAt()/charCount() is equivalent to
        // str.codePoints().forEach(...) - including surrogate-pair handling -
        // but avoids the Stream/Spliterator/lambda dispatch overhead on what
        // is often the hottest per-character loop in the library.
        int length = str.length();
        List<Ligatures.Glyph> ligated;
        if (font.isCJK) {
            // A CJK font that is not embedded is drawn by the characters
            // themselves, through a UCS-2 CMap, with the glyphs of the
            // reader's font. PDFjet does not know which characters that font
            // has, and so has no .notdef to draw: a character past its range
            // is a space. What it does not draw, see Font.isNotDrawn, is
            // left out.
            for (int i = 0; i < length; ) {
                int cp = str.codePointAt(i);
                i += Character.charCount(cp);
                if (!Font.isNotDrawn(cp)) {
                    if (cp < font.firstChar || cp > font.lastChar) {
                        appendCodePointAsHex(0x0020);
                    } else {
                        appendCodePointAsHex(cp);
                    }
                }
            }
        } else if ((ligated = font.ligatedText(str)) != null) {
            appendLigatedGlyphs(font, str, ligated);
        } else if (needsShaping(font, str) || !appendPlainGlyphs(font, str)) {
            // The marks are moved to where the GPOS table of the font puts
            // them, the characters Bidi mirrored, each after an RLM, are given
            // the characters they stand for as actual text, and a zero width
            // non-joiner or joiner that the font has no glyph for is put in the
            // actual text of the glyph before it. A font that has a glyph for
            // it draws the glyph, which has no width.
            int[] codePoints = new int[length];
            int[] gids = new int[length];
            boolean[] mirrored = null;
            int[] joiners = null;
            boolean[] runEdge = null;   // An LRM before the glyph at the index
            int n = 0;
            boolean hasMarks = false;
            boolean hasNotdef = false;
            boolean afterRLM = false;
            for (int i = 0; i < length; ) {
                int cp = str.codePointAt(i);
                i += Character.charCount(cp);
                if (cp == 0x200F) {     // RLM
                    afterRLM = true;
                } else if (cp == 0x200E) {      // LRM
                    // Bidi puts an LRM on each side of the brackets of a right
                    // to left pair around left to right text; the glyphs
                    // between the two are drawn in one span, see appendRun.
                    if (runEdge == null) {
                        runEdge = new boolean[length + 1];
                    }
                    runEdge[n] = true;
                } else if ((cp == 0x200C || cp == 0x200D) && font.unicodeToGID.get(cp) == 0) {
                    // A ZWNJ or ZWJ the font has no glyph for goes with the
                    // glyph before it. One with nothing before it is left out.
                    if (n > 0) {
                        if (joiners == null) {
                            joiners = new int[length];
                        }
                        joiners[n - 1] = cp;
                    }
                } else {
                    int gid = font.drawnGlyph(cp);
                    if (gid < 0) {
                        continue;
                    }
                    if (afterRLM && Bidi.mirrored(cp) != null) {
                        if (mirrored == null) {
                            mirrored = new boolean[length];
                        }
                        mirrored[n] = true;
                    }
                    afterRLM = false;
                    codePoints[n] = cp;
                    gids[n] = gid;
                    font.useChar(cp, gids[n]);
                    hasMarks |= isMark(cp);
                    hasNotdef |= isMissing(font, codePoints, n);
                    n++;
                }
            }
            int[] offsets = null;
            if (hasMarks && font.gpos != null) {
                offsets = markOffsets(font, codePoints, gids, n);
            } else if (mirrored == null && joiners == null && runEdge == null && !hasNotdef) {
                for (int i = 0; i < n; i++) {
                    appendGlyph(font, gids[i]);
                }
                return;
            }
            int i = 0;
            while (i < n) {
                if (runEdge != null && runEdge[i]) {
                    int j = i + 1;
                    while (j < n && !runEdge[j]) {
                        j++;
                    }
                    appendRun(font, codePoints, gids, offsets, joiners, i, j);
                    runEdge[j] = false;
                    i = j;
                    continue;
                }
                int end = i + 1;
                if (codePoints[i] != 0x20) {
                    while (end < n && codePoints[end] != 0x20 && (runEdge == null || !runEdge[end])) {
                        end++;
                    }
                }
                // A glyph with a joiner after it is drawn in a span of its own,
                // and so are the mirrored characters at the ends of a word with
                // moved marks, like its brackets: MuPDF leaves out or repeats
                // text when the glyphs of a span do not match its actual text
                // one by one.
                int k = i;
                while (k < end) {
                    int j = k;
                    while (j < end && (joiners == null || joiners[j] == 0)) {
                        j++;
                    }
                    appendWord(font, codePoints, gids, mirrored, offsets, k, j);
                    if (j < end) {
                        appendGlyphWithActualText(font, codePoints, gids, offsets, mirrored, joiners, j);
                    }
                    k = j + 1;
                }
                i = end;
            }
        }
    }

    // Draws the glyphs of a left to right run in brackets, nested in right to
    // left text, in a marked content span with the text of the run between
    // two left-to-right marks as its actual text. Poppler and MuPDF then keep
    // the brackets with the run when the text is copied; with the brackets in
    // spans of their own, or mirrored back like the other brackets, they come
    // out the wrong way round. No glyph stands in for the marks: MuPDF moves
    // the first bracket to the right to left text when one does. A zero width
    // non-joiner or joiner the font has no glyph for is in the actual text
    // after the glyph before it, as in a word: it was left out (review of 12
    // October 2026, T7).
    private void appendRun(
            Font font, int[] codePoints, int[] gids, int[] offsets, int[] joiners, int from, int to) {
        StringBuilder text = new StringBuilder("\u200E");
        for (int k = from; k < to; k++) {
            text.append(textOf(font, codePoints[k]));
            if (joiners != null && joiners[k] != 0) {
                text.appendCodePoint(joiners[k]);
            }
        }
        text.append("\u200E");
        append("> Tj\n/Span <</ActualText <");
        append(toUTF16Hex(text.toString()));
        append(">>> BDC\n<");
        for (int k = from; k < to; k++) {
            if (offsets == null || (offsets[2*k] == 0 && offsets[2*k + 1] == 0)) {
                appendGlyph(font, gids[k]);
            } else {
                appendMovedGlyph(font, gids[k], offsets[2*k], offsets[2*k + 1]);
            }
        }
        append("> Tj\nEMC\n<");
    }

    // Returns true if the glyph at k is drawn in a span of its own at an end
    // of a word: a character Bidi mirrored, or one the font does not have.
    private static boolean atWordEnd(Font font, int[] codePoints, boolean[] mirrored, int k) {
        return (mirrored != null && mirrored[k]) || font.lacks(codePoints[k]);
    }

    // Draws the glyphs of a word, or of the part of a word before a joiner,
    // in a marked content span with the text of the word when it has moved
    // marks, with the mirrored characters and the .notdef glyphs at its ends
    // in spans of their own. A glyph drawn for another character stays in the
    // word's span, whose actual text gives its character: in a span of its
    // own, the word's span began with a moved mark, after a space that stands
    // for it, and the word was copied with a space inside it (review of 12
    // October 2026, T1).
    private void appendWord(
            Font font, int[] codePoints, int[] gids, boolean[] mirrored, int[] offsets, int i, int end) {
        int from = i;
        int to = end;
        while (from < to && atWordEnd(font, codePoints, mirrored, from)) {
            from++;
        }
        while (to > from && atWordEnd(font, codePoints, mirrored, to - 1)) {
            to--;
        }
        if (offsets != null && isMoved(offsets, from, to)) {
            appendGlyphs(font, codePoints, gids, mirrored, i, from);
            appendWordWithMovedMarks(font, codePoints, gids, offsets, from, to);
            appendGlyphs(font, codePoints, gids, mirrored, to, end);
        } else {
            appendGlyphs(font, codePoints, gids, mirrored, i, end);
        }
    }

    // Draws the glyphs from one index to another, each character Bidi mirrored
    // and each .notdef glyph in a span of its own.
    private void appendGlyphs(
            Font font, int[] codePoints, int[] gids, boolean[] mirrored, int from, int to) {
        for (int k = from; k < to; k++) {
            if (inOwnSpan(font, codePoints, mirrored, k)) {
                appendGlyphWithActualText(font, codePoints, gids, null, mirrored, null, k);
            } else {
                appendGlyph(font, gids[k]);
            }
        }
    }

    // Draws a glyph in a marked content span that has the text it stands for
    // as its actual text: the character Bidi mirrored, since text extraction
    // reverses right to left text but does not mirror the brackets back, or
    // the text of the glyph followed by the zero width non-joiner or joiner
    // after it, which the font has no glyph for. A space glyph that takes no
    // room stands in for the joiner, so that the span has a glyph for each
    // character of its actual text but the last: MuPDF pairs the characters
    // with the glyphs, and repeats text when a glyph matches its character
    // after one that does not. Poppler takes the actual text as it is.
    private void appendGlyphWithActualText(
            Font font, int[] codePoints, int[] gids, int[] offsets, boolean[] mirrored, int[] joiners, int k) {
        int cp = codePoints[k];
        int joiner = (joiners != null) ? joiners[k] : 0;
        StringBuilder text = new StringBuilder();
        if (mirrored != null && mirrored[k]) {
            text.appendCodePoint(Bidi.mirrored(cp));
        } else {
            text.append(textOf(font, cp));
        }
        if (joiner != 0) {
            text.appendCodePoint(joiner);
        }
        append("> Tj\n/Span <</ActualText <");
        append(toUTF16Hex(text.toString()));
        append(">>> BDC\n");
        if (offsets != null && (offsets[2*k] != 0 || offsets[2*k + 1] != 0)) {
            append("<");
            appendMovedGlyph(font, gids[k], offsets[2*k], offsets[2*k + 1]);
            append("> Tj\n");
        } else {
            append("<");
            appendGlyph(font, gids[k]);
            append("> Tj\n");
        }
        if (joiner != 0) {
            int space = font.unicodeToGID.get(0x0020);
            append("[<");
            appendGlyphUnkerned(font, space);
            append("> ");
            append(1000f * font.glyphAdvance(space) / font.unitsPerEm);
            append("] TJ\n");
        }
        append("EMC\n<");
    }

    // Returns the text the glyph of the code point maps to: a control
    // character is a space, as it is drawn, and an Arabic letter form is its
    // letter. A character the font does not have is itself, though it is
    // drawn with .notdef, so that a copy of the text is the text that was
    // written.
    static String textOf(Font font, int cp) {
        String letters = Bidi.lettersOf(cp);
        if (Font.isControl(cp)) {
            return " ";
        } else if (letters != null) {
            return letters;
        }
        return new String(Character.toChars(cp));
    }

    private static boolean isMoved(int[] offsets, int from, int to) {
        for (int k = from; k < to; k++) {
            if (offsets[2*k] != 0 || offsets[2*k + 1] != 0) {
                return true;
            }
        }
        return false;
    }

    // Draws a word with moved marks in a marked content span that has the text
    // of the word as its actual text. Text extraction would otherwise take a
    // moved mark for text above or below the line, and break the word there.
    // Poppler puts the actual text where the first glyph of the span is drawn,
    // so a word that starts with a moved mark, like a Hebrew or Arabic word
    // drawn in visual order, starts with a space drawn back over the space
    // before it, and its actual text starts with a space. MuPDF takes the
    // glyphs that match the actual text as they are, and leaves out a space
    // drawn over a space.
    private void appendWordWithMovedMarks(
            Font font, int[] codePoints, int[] gids, int[] offsets, int from, int to) {
        boolean leadingSpace = isMoved(offsets, from, from + 1);
        StringBuilder text = new StringBuilder(leadingSpace ? " " : "");
        for (int k = from; k < to; k++) {
            text.append(textOf(font, codePoints[k]));     // The text the glyphs map to
        }
        append("> Tj\n/Span <</ActualText <");
        append(toUTF16Hex(text.toString()));
        append(">>> BDC\n");
        if (leadingSpace) {
            int space = font.unicodeToGID.get(0x0020);
            append("[");
            append(1000f * font.glyphAdvance(space) / font.unitsPerEm);
            append(" <");
            appendGlyphUnkerned(font, space);
            append(">] TJ\n");
        }
        append("<");
        for (int k = from; k < to; k++) {
            if (offsets[2*k] == 0 && offsets[2*k + 1] == 0) {
                appendGlyph(font, gids[k]);
            } else {
                appendMovedGlyph(font, gids[k], offsets[2*k], offsets[2*k + 1]);
            }
        }
        append("> Tj\nEMC\n<");
    }

    // Returns the glyph ID the character is drawn with: that of a space for a
    // control character, which has no glyph to draw, and for a character the
    // font does not have the glyph missingGlyph gives, .notdef in a document
    // of no compliance, so that a reader sees a box where the character is
    // missing and not a space, as other PDF writers draw it.
    static int glyphOf(Font font, int cp) {
        if (Font.isControl(cp)) {
            return font.unicodeToGID.get(0x0020);
        }
        if (font.lacks(cp)) {
            return font.missingGlyph();
        }
        return font.unicodeToGID.get(cp);
    }

    // Returns true if the character at k is one the font does not have, which
    // is drawn with the glyph missingGlyph gives. The ToUnicode map of the font
    // maps that glyph to U+FFFD or to the character it is, so it is drawn in a
    // span whose actual text is the character that is missing. A character
    // whose glyph the ToUnicode map gives another character is drawn in such a
    // span too.
    private static boolean isMissing(Font font, int[] codePoints, int k) {
        return font.lacks(codePoints[k]) || font.drawnAsAnother(codePoints[k]);
    }

    // Draws the glyphs of text that needs no shaping, with its ligatures. A
    // glyph copied as another text, a ligature's or a character's, is drawn in
    // a span with its own text as its actual text.
    private void appendLigatedGlyphs(Font font, String str, List<Ligatures.Glyph> glyphs) {
        for (Ligatures.Glyph g : glyphs) {
            boolean another = false;
            String text = null;
            int c = str.codePointAt(g.start);
            if (g.end - g.start == Character.charCount(c)) {
                another = font.useCharDrawnAsAnother(c, g.gid);
                if (another) {
                    text = textOf(font, c);
                }
            } else {
                text = str.substring(g.start, g.end);
                if (font.program != null) {
                    another = font.program.useLigature(g.gid, text);
                }
            }
            if (!another) {
                appendGlyph(font, g.gid);
                continue;
            }
            append("> Tj\n/Span <</ActualText <");
            append(toUTF16Hex(text));
            append(">>> BDC\n<");
            appendGlyph(font, g.gid);
            append("> Tj\nEMC\n<");
        }
    }

    // Draws the glyphs of text that needs no shaping, and returns true. It
    // draws nothing and returns false when a glyph is drawn for another
    // character too, which is drawn in a span of its own.
    private boolean appendPlainGlyphs(Font font, String str) {
        ContentBuffer content = (ContentBuffer) buf;
        int start = content.size();
        // The glyph kerned with before the text, which the shaping path kerns
        // with again: the last of the word before it, in colored text
        int kernBefore = kernPrevious;
        for (int i = 0; i < str.length(); ) {
            int cp = str.codePointAt(i);
            i += Character.charCount(cp);
            boolean ascii = cp >= 0x20 && cp < 0x7F && font.asciiGID[cp - 0x20] != 0;
            if (ascii && font.asciiPlain[cp - 0x20]) {
                appendGlyph(font, font.asciiGID[cp - 0x20]);
                continue;
            }
            int gid = font.drawnGlyph(cp);
            if (gid >= 0) {
                if (font.useCharDrawnAsAnother(cp, gid)) {
                    content.truncate(start);
                    kernPrevious = kernBefore;
                    return false;
                }
                if (ascii) {
                    font.asciiPlain[cp - 0x20] = true;
                }
                appendGlyph(font, gid);
            }
        }
        return true;
    }

    // Returns true if the glyph at k is drawn in a marked content span of its
    // own, with the text it stands for as its actual text: a character Bidi
    // mirrored, and a character the font does not have.
    private static boolean inOwnSpan(Font font, int[] codePoints, boolean[] mirrored, int k) {
        return (mirrored != null && mirrored[k]) || isMissing(font, codePoints, k);
    }

    // Returns the offsets that move the marks to where the GPOS table of the
    // font puts them, dx and dy in font units for each glyph. A mark goes on
    // the letter or ligature before it. Right to left text is drawn in visual
    // order, with the marks before their letter, so a Hebrew or Arabic mark
    // goes on the letter after it. A mark that attaches to the mark before it,
    // like a Thai tone mark above an upper vowel, goes on that mark instead.
    // The marks of a letter are taken in logical order, sorted as HarfBuzz
    // sorts them, so a fatha goes above a shadda whichever was typed first.
    static int[] markOffsets(Font font, int[] codePoints, int[] gids, int n) {
        // Where each glyph is drawn before it is moved, in font units.
        int[] x = new int[n];
        for (int i = 1; i < n; i++) {
            x[i] = x[i - 1] + font.glyphAdvance(gids[i - 1]);
        }
        int[] offsets = new int[2*n];
        // The letter before a mark, and the letter after it, each found once
        // for all the marks beside it: looked for again for each mark, a
        // letter of thousands of marks took seconds.
        int before = -1;
        int after = -1;
        for (int i = 0; i < n; i++) {
            if (!isMark(codePoints[i])) {
                before = i;
                continue;
            }
            int base = before;
            if (isRightToLeft(codePoints[i])) {
                if (after <= i) {
                    after = i + 1;
                    while (after < n && isMark(codePoints[after])) {
                        after++;
                    }
                }
                base = after;
            }
            if (base >= 0 && base < n) {
                int[] offset = markToBaseOffset(font, codePoints[base], gids[base], gids[i]);
                if (offset != null) {
                    offsets[2*i] = x[base] + offset[0] - x[i];
                    offsets[2*i + 1] = offset[1];
                }
            }
        }
        int[] order = new int[n];
        int i = 0;
        while (i < n) {
            if (!isMark(codePoints[i])) {
                i++;
                continue;
            }
            // The marks from i to j - 1 go on the same letter.
            boolean rightToLeft = isRightToLeft(codePoints[i]);
            int j = i + 1;
            while (j < n && isMark(codePoints[j]) && isRightToLeft(codePoints[j]) == rightToLeft) {
                j++;
            }
            int count = j - i;
            for (int k = 0; k < count; k++) {
                order[k] = rightToLeft ? j - 1 - k : i + k;
            }
            sortMarks(codePoints, order, count);
            for (int k = 1; k < count; k++) {
                placeOnMark(font, gids, x, offsets, order[k], order[k - 1]);
            }
            i = j;
        }
        return offsets;
    }

    // Sorts the first count marks of order by their order, those of the same
    // order as they were typed. A mark of order 0 is never moved, and no mark
    // moves past it: each run of the marks between them is sorted by itself,
    // by its order and then its place in the run.
    private static void sortMarks(int[] codePoints, int[] order, int count) {
        int a = 0;
        while (a < count) {
            if (markOrder(codePoints[order[a]]) == 0) {
                a++;
                continue;
            }
            int b = a + 1;
            while (b < count && markOrder(codePoints[order[b]]) != 0) {
                b++;
            }
            int[] run = Arrays.copyOfRange(order, a, b);
            long[] keys = new long[b - a];
            for (int k = 0; k < keys.length; k++) {
                keys[k] = ((long) markOrder(codePoints[run[k]]) << 32) | k;
            }
            Arrays.sort(keys);
            for (int k = 0; k < keys.length; k++) {
                order[a + k] = run[(int) (keys[k] & 0xFFFFFFFFL)];
            }
            a = b;
        }
    }

    // Returns the order of a mark among the marks of its letter, or 0 for a
    // mark that stays where it is: the canonical combining class of the mark,
    // changed as in HarfBuzz to put the Hebrew points in the order of the SBL
    // Hebrew manual, and the Arabic shadda before the other Arabic vowel marks.
    private static int markOrder(int cp) {
        if (cp >= 0x05B0 && cp <= 0x05C7) {     // Hebrew points
            return hebrewMarkOrder[cp - 0x05B0];
        }
        if (cp >= 0x064B && cp <= 0x0652) {     // Arabic fathatan to sukun
            return arabicMarkOrder[cp - 0x064B];
        }
        switch (cp) {
        case 0x0670: return 35;     // ARABIC LETTER SUPERSCRIPT ALEF
        case 0x0E38: case 0x0E39: return 103;   // THAI SARA U, SARA UU
        case 0x0E3A: return 9;      // THAI PHINTHU
        case 0x0E48: case 0x0E49: case 0x0E4A: case 0x0E4B: return 107;  // THAI tone marks
        case 0x0EB8: case 0x0EB9: return 118;   // LAO VOWEL SIGN U, UU
        case 0x0EC8: case 0x0EC9: case 0x0ECA: case 0x0ECB: return 122;  // LAO tone marks
        default: return 0;
        }
    }

    private static final int[] hebrewMarkOrder = {
        22, 15, 16, 17, 23, 18, 19, 20,     // U+05B0 sheva to U+05B7 patah
        21, 14, 14, 24, 12, 25, 0, 13,      // U+05B8 qamats to U+05BF rafe
        0, 10, 11, 0, 230, 220, 0, 21       // U+05C0 to U+05C7 qamats qatan
    };

    private static final int[] arabicMarkOrder = {
        28, 29, 30, 31, 32, 33, 27, 34      // U+064B fathatan to U+0652 sukun
    };

    // Returns the offset of the mark from the letter or ligature it goes on, in
    // font units, or null. A font can have the anchors of an isolated Arabic
    // letter form only for its letter, which looks the same.
    private static int[] markToBaseOffset(Font font, int baseCodePoint, int baseGID, int markGID) {
        int[] offset = anchorOffset(font, baseGID, markGID);
        if (offset == null) {
            int letter = Bidi.letterOfIsolatedForm(baseCodePoint);
            if (letter != 0) {
                offset = anchorOffset(font, font.unicodeToGID.get(letter), markGID);
            }
        }
        return offset;
    }

    // Returns the offset of the mark from the glyph it goes on, from the first
    // MarkToBase or MarkToLigature subtable that has an anchor for both, or null.
    private static int[] anchorOffset(Font font, int baseGID, int markGID) {
        GPOS gpos = font.gpos.read();
        for (int i = 0; i < gpos.markAnchors.size(); i++) {
            int[] mark = gpos.markAnchors.get(i).get(markGID);
            if (mark == null) {
                continue;
            }
            int[] base = gpos.baseAnchors.get(i).get(baseGID);
            int c = 3*mark[0];
            if (base != null && c + 2 < base.length && base[c] == 1) {
                return new int[] {base[c + 1] - mark[1], base[c + 2] - mark[2]};
            }
        }
        return null;
    }

    // Moves the mark onto the other mark, if the font has an offset for the two.
    private static void placeOnMark(
            Font font, int[] gids, int[] x, int[] offsets, int mark, int other) {
        int[] offset = font.gpos.read().markToMarkOffsets.get((gids[other] << 16) | gids[mark]);
        if (offset != null) {
            offsets[2*mark] = offsets[2*other] + x[other] + offset[0] - x[mark];
            offsets[2*mark + 1] = offsets[2*other + 1] + offset[1];
        }
    }

    // Returns true if the text has a character that is more than a glyph: an
    // RLM, LRM, ZWNJ or ZWJ, a mark that the GPOS table of the font puts in
    // place, or a character the font does not have, whose glyph is drawn with
    // the character as its actual text. Marks start at U+0300, so
    // most text is looked at once, with no more than two comparisons and the
    // lookup of its glyph for each character.
    static boolean needsShaping(Font font, String str) {
        for (int i = 0; i < str.length(); ) {
            int c = str.codePointAt(i);
            i += Character.charCount(c);
            if (c >= 0x20 && c < 0x7F && font.asciiGID[c - 0x20] != 0) {
                continue;
            }
            if (c >= 0x0300) {
                if (c >= 0x200C && c <= 0x200F) {
                    return true;
                }
                if (font.gpos != null && isMark(c)) {
                    return true;
                }
            }
            if (c != 0xFEFF && !Font.isIgnorable(c) && font.lacks(c)) {
                return true;
            }
        }
        return false;
    }

    static boolean isMark(int cp) {
        int type = UnicodeCategories.of(cp);
        return type == Character.NON_SPACING_MARK || type == Character.ENCLOSING_MARK;
    }

    // Returns true if the character is in the blocks of the right to left scripts.
    static boolean isRightToLeft(int cp) {
        return (cp >= 0x0590 && cp <= 0x08FF) ||
                (cp >= 0xFB1D && cp <= 0xFDFF) ||
                (cp >= 0xFE70 && cp <= 0xFEFF) ||
                (cp >= 0x10800 && cp <= 0x10FFF) ||
                (cp >= 0x1E800 && cp <= 0x1EFFF);
    }

    // Ends the string of glyphs, draws the glyph moved by dx and dy font units,
    // and starts the string again.
    private void appendMovedGlyph(Font font, int gid, int dx, int dy) {
        // A mark, which kerns with neither glyph beside it, drawn in a string
        // or TJ array of its own
        if (kernFont == font) {
            kernPrevious = gid;
        }
        float fontSize = (textFontSize != 0f) ? textFontSize : font.size;
        append("> Tj\n");
        append(textRise + dy * fontSize / font.unitsPerEm);
        append(" Ts\n");
        if (dx == 0) {
            append("<");
            appendGlyphUnkerned(font, gid);
            append("> Tj\n");
        } else {
            float adjustment = 1000f * dx / font.unitsPerEm;
            append("[");
            append(-adjustment);
            append(" <");
            appendGlyphUnkerned(font, gid);
            append("> ");
            append(adjustment);
            append("] TJ\n");
        }
        append(textRise);
        append(" Ts\n<");
    }

    // Returns the components of a 0xRRGGBB color in an array that the next call fills again.
    float[] packedToRGB(int color) {
        packedRGB[0] = ((color >> 16) & 0xff)/255f;
        packedRGB[1] = ((color >>  8) & 0xff)/255f;
        packedRGB[2] = ((color)       & 0xff)/255f;
        return packedRGB;
    }

    /**
     * Sets the brush color.
     * Color.transparent leaves it unchanged.
     *
     * @param color the color. See the Color class for predefined values or define your own using 0x00RRGGBB packed
     *     integers.
     * @return this Page object.
     */
    public Page setBrushColor(int color) {
        if (color == Color.transparent) {
            return this;
        }
        float[] rgb = Util.toRGB(color);
        if (brushColorWritten && brushColor[0] == rgb[0] && brushColor[1] == rgb[1] && brushColor[2] == rgb[2]) {
            return this;    // The content is drawn with this color already
        }
        setBrushColor(rgb);
        return this;
    }

    /**
     * Sets the brush color using an RGB color array.
     *
     * @param rgbColor An array of three floats representing the red, green, and blue components of the color.
     *                 Each value should be between 0.0f and 1.0f. If the array is null or values are out of range,
     *                 the method logs a warning and does not change the brush color.
     * @return this Page object.
     */
    public Page setBrushColor(float[] rgbColor) {
        if (!isColorToWrite(rgbColor, brushColor, brushColorWritten)) {
            return this;
        }
        // Now set the brush color, to a copy that the caller cannot change
        brushColor = rgbColor.clone();
        brushColorWritten = true;
        appendRGB(rgbColor, " rg\n");
        return this;
    }

    /**
     * Gets a copy of the current brush color.
     *
     * @return An array of three floats representing the RGB components of the brush color,
     *         with each value in the range 0.0f to 1.0f.
     */
    public float[] getBrushColor() {
        return brushColor.clone();
    }

    /**
     * Sets the pen color using a packed RGB integer.
     * The integer should be in the format 0xRRGGBB.
     * Color.transparent leaves it unchanged.
     *
     * @param color A packed RGB integer where:
     *              - The 16 most significant bits represent the red component,
     *              - The next 8 bits represent the green component,
     *              - The least significant 8 bits represent the blue component.
     * @return this Page object.
     */
    public Page setPenColor(int color) {
        if (color == Color.transparent) {
            return this;
        }
        penChanges++;
        float[] rgb = Util.toRGB(color);
        if (penColorWritten && penColor[0] == rgb[0] && penColor[1] == rgb[1] && penColor[2] == rgb[2]) {
            return this;    // The content is drawn with this color already
        }
        setPenColor(rgb);
        return this;
    }

    /**
     * Sets the pen color using an RGB array.
     * The array must contain three float values, representing red, green, and blue components.
     * Each component should be in the range of 0.0f to 1.0f.
     *
     * @param rgbColor An array of three float values for red, green, and blue (0.0f to 1.0f).
     * @return this Page object.
     */
    public Page setPenColor(float[] rgbColor) {
        penChanges++;
        if (!isColorToWrite(rgbColor, penColor, penColorWritten)) {
            return this;
        }
        // Now set the pen color, to a copy that the caller cannot change
        penColor = rgbColor.clone();
        penColorWritten = true;
        appendRGB(rgbColor, " RG\n");
        return this;
    }

    /**
     * Retrieves a copy of the current pen color.
     *
     * @return An array of three floats representing the RGB components of the pen color.
     *         Each value is in the range of 0.0f to 1.0f.
     */
    public float[] getPenColor() {
        return penColor.clone();
    }

    /**
     * Sets the brush color using CMYK components.
     * This color is applied when drawing regular text and filling shapes.
     *
     * @param c Cyan component (0.0f to 1.0f).
     * @param m Magenta component (0.0f to 1.0f).
     * @param y Yellow component (0.0f to 1.0f).
     * @param k Black component (0.0f to 1.0f).
     * @return this Page object.
     */
    public Page setBrushColorCMYK(float c, float m, float y, float k) {
        checkCMYK();
        appendCMYK(c, m, y, k, " k\n");
        brushColor = cmykToRGB(c, m, y, k);
        brushColorWritten = false;
        return this;
    }

    /**
     * Sets the pen color using CMYK components.
     * This color is used for stroking operations such as drawing lines and splines.
     *
     * @param c Cyan component (0.0f to 1.0f).
     * @param m Magenta component (0.0f to 1.0f).
     * @param y Yellow component (0.0f to 1.0f).
     * @param k Black component (0.0f to 1.0f).
     * @return this Page object.
     */
    public Page setPenColorCMYK(float c, float m, float y, float k) {
        penChanges++;
        checkCMYK();
        appendCMYK(c, m, y, k, " K\n");
        penColor = cmykToRGB(c, m, y, k);
        penColorWritten = false;
        return this;
    }

    // Returns whether setBrushColor or setPenColor writes the RGB color: not
    // when it is null; not when a component is out of range, which is logged;
    // and not when the content is drawn with it already. Fewer than three
    // components fail the document.
    private boolean isColorToWrite(float[] rgbColor, float[] current, boolean written) {
        if (rgbColor == null) {
            return false;
        }
        if (rgbColor.length < 3) {
            pdf.fail(new IllegalArgumentException(RGB_COUNT));
        }

        if (rgbColor[0] < 0f || rgbColor[0] > 1f ||
            rgbColor[1] < 0f || rgbColor[1] > 1f ||
            rgbColor[2] < 0f || rgbColor[2] > 1f) {
            PDF.Log.LOG.warning("Warning: RGB color values must be between 0f and 1f. Ignoring request.");
            return false;
        }

        return !(written && current[0] == rgbColor[0] && current[1] == rgbColor[1] && current[2] == rgbColor[2]);
    }

    // Writes the three components of an RGB color and the operator, rg or RG.
    private void appendRGB(float[] rgbColor, String operator) {
        append(rgbColor[0]);
        append(Token.SPACE);
        append(rgbColor[1]);
        append(Token.SPACE);
        append(rgbColor[2]);
        append(operator);
    }

    // Writes the four components of a CMYK color and the operator, k or K.
    private void appendCMYK(float c, float m, float y, float k, String operator) {
        append(c);
        append(' ');
        append(m);
        append(' ');
        append(y);
        append(' ');
        append(k);
        append(operator);
    }

    // Fails the document when it cannot use a CMYK color. The output intent of
    // a PDF/A document is sRGB, an RGB profile, so its colors are gray or RGB
    // and not CMYK, as ISO 19005 asks of a device color space, as its images are.
    private void checkCMYK() {
        if (pdf.isPDFA()) {
            pdf.fail(new IllegalStateException("A document of " + pdf.getCompliance()
                    + " cannot use a CMYK color: its output intent is sRGB, so its colors are gray or RGB."));
        }
    }

    // Returns a CMYK color converted to RGB the way the PDF specification
    // converts DeviceCMYK to DeviceRGB, for getPenColor and getBrushColor.
    private static float[] cmykToRGB(float c, float m, float y, float k) {
        return new float[] {
                1f - Math.min(1f, c + k),
                1f - Math.min(1f, m + k),
                1f - Math.min(1f, y + k)};
    }

    /**
     * Sets the line width to the default, 0.5 points, as every line PDFjet
     * draws by default (9.1.9). setPenWidth(0) is the thinnest line of the
     * device, a pixel on a screen, faint or gone in print.
     *
     * @return this Page object.
     */
    public Page setDefaultPenWidth() {
        return setPenWidth(0.5f);
    }

    /**
     * The line dash pattern controls the pattern of dashes and gaps used to stroke paths.
     * It is specified by a dash array and a dash phase.
     * The elements of the dash array are positive numbers that specify the lengths of
     * alternating dashes and gaps.
     * The dash phase specifies the distance into the dash pattern at which to start the dash.
     * The elements of both the dash array and the dash phase are expressed in user space units.
     * <pre>
     * Examples of line dash patterns:
     *
     *     "[Array] Phase"     Appearance          Description
     *     _______________     _________________   ____________________________________
     *     "[] 0"              -----------------   Solid line
     *     "[3] 0"             ---   ---   ---     3 units on, 3 units off, ...
     *     "[2] 1"             -  --  --  --  --   1 on, 2 off, 2 on, 2 off, ...
     *     "[2 1] 0"           -- -- -- -- -- --   2 on, 1 off, 2 on, 1 off, ...
     *     "[3 5] 6"             ---     ---       2 off, 3 on, 5 off, 3 on, 5 off, ...
     *     "[2 3] 11"          -   --   --   --    1 on, 3 off, 2 on, 3 off, 2 on, ...
     * </pre>
     *
     * @param strokeDashPattern the line dash pattern.
     * @return this Page object.
     */
    public Page setStrokeDashPattern(String strokeDashPattern) {
        if (!isDashPattern(strokeDashPattern)) {
            pdf.fail(new IllegalArgumentException("The dash pattern \"" + strokeDashPattern
                    + "\" is not an array of non-negative numbers, not all zero, "
                    + "followed by a phase, such as \"[3 3] 0\"."));
        }
        this.strokeDashPattern = strokeDashPattern;
        append(strokeDashPattern);
        append(" d\n");
        return this;
    }

    // The message of a color of fewer than three components.
    static final String RGB_COUNT = "An RGB color needs a red, a green and a blue value.";
    // The message of a transform of fewer than six values.
    static final String TRANSFORM_COUNT =
            "A transform needs six values: the scale, the skew and the translation of x and y.";

    // The message of a path whose last curve has no end.
    static final String PATH_ENDS_ON_CONTROL_POINT =
            "A path cannot end on a control point: a curve needs a point to end at after its control points.";

    // The most glyphs of a string of PDF/A, of two bytes each, and the message
    // of a text of more.
    static final int MAX_PDFA_STRING_GLYPHS = 16383;
    static final String PDFA_STRING_TOO_LONG =
            "A text of more than 16383 characters is a string longer than PDF/A allows, 32767 bytes: draw it as several lines.";

    // The message of a curve of the wrong control points.
    static final String CURVE_CONTROL_POINTS =
            "A curve of a path has two \"c\" control points, or one \"v\" or \"y\" control point, before the point it ends at.";

    // Returns the error of the control points of the path, or null: a curve
    // has two "c" control points, or one "v" or "y" one, and a point to end
    // at. A "c" curve of one control point wrote "c" with four numbers, not
    // six, which readers refused (review of 12 October 2026, F11).
    static String pathError(List<Point> path) {
        int run = 0;
        char operator = '\0';
        for (int i = 1; i < path.size(); i++) {
            char controlPoint = path.get(i).controlPoint;
            if (controlPoint != '\0') {
                if (run > 0 && controlPoint != operator) {
                    return CURVE_CONTROL_POINTS;
                }
                operator = controlPoint;
                run++;
            } else if (run > 0) {
                if ((operator == 'c') != (run == 2) || run > 2) {
                    return CURVE_CONTROL_POINTS;
                }
                run = 0;
            }
        }
        return (run > 0) ? PATH_ENDS_ON_CONTROL_POINT : null;
    }

    private static final String NUMBER = "[+-]?(?:\\d+(?:\\.\\d*)?|\\.\\d+)";
    // The white space of the pattern is that of Go's \\s, which has no vertical tab.
    private static final String SPACE = "[ \\t\\n\\f\\r]";
    private static final java.util.regex.Pattern DASH_PATTERN = java.util.regex.Pattern.compile(
            SPACE + "*\\[" + SPACE + "*(" + NUMBER + "(?:" + SPACE + "+" + NUMBER + ")*)?" +
            SPACE + "*\\]" + SPACE + "*" + NUMBER + SPACE + "*");

    // Returns true for a dash array of non-negative numbers, not all zero, and a
    // phase, like "[3 3] 0"; "[] 0" is a solid line.
    static boolean isDashPattern(String pattern) {
        if (pattern == null) {
            return false;
        }
        java.util.regex.Matcher m = DASH_PATTERN.matcher(pattern);
        if (!m.matches()) {
            return false;
        }
        String lengths = m.group(1);
        if (lengths == null) {
            return true;
        }
        boolean notAllZero = false;
        for (String length : lengths.split(SPACE + "+")) {
            if (length.startsWith("-")) {
                return false;
            }
            if (Double.parseDouble(length) != 0.0) {
                notAllZero = true;
            }
        }
        return notAllZero;
    }

    /**
     * Sets the default line dash pattern - solid line.
     *
     * @return this Page object.
     */
    public Page setDefaultStrokeDashPattern() {
        this.strokeDashPattern = "[] 0";
        append(strokeDashPattern);
        append(" d\n");
        return this;
    }

    /**
     * Sets the pen width that will be used to draw lines and splines on this page.
     *
     * @param width the pen width.
     * @return this Page object.
     */
    public Page setPenWidth(float width) {
        penChanges++;
        if (width < 0f) {
            pdf.fail(new IllegalArgumentException("The pen width cannot be negative."));
        }
        if (penWidthWritten && width == this.penWidth) {
            return this;    // The content is drawn with this width already
        }
        this.penWidth = width;
        penWidthWritten = true;
        append(width);
        append(" w\n");
        return this;
    }

    /**
     * Returns the current pen width.
     *
     * @return the pen width.
     */
    public float getPenWidth() {
        return penWidth;
    }

    /**
     * Sets the current line cap style.
     *
     * @param style the cap style of the current line.
     * Supported values: CapStyle.BUTT, CapStyle.ROUND and CapStyle.PROJECTING_SQUARE
     * @return this Page object.
     */
    public Page setLineCapStyle(CapStyle style) {
        lineCapStyle = style;
        append(lineCapStyle.ordinal());
        append(" J\n");
        return this;
    }

    /**
     * Sets the line join style.
     *
     * @param style the line join style code. Supported values: JoinStyle.MITER, JoinStyle.ROUND and JoinStyle.BEVEL
     * @return this Page object.
     */
    public Page setLineJoinStyle(JoinStyle style) {
        lineJoinStyle = style;
        append(lineJoinStyle.ordinal());
        append(" j\n");
        return this;
    }

    /**
     * Moves the pen to the point with coordinates (x, y) on the page.
     *
     * @param x the x coordinate of new pen position.
     * @param y the y coordinate of new pen position.
     */
    public void moveTo(float x, float y) {
        append(x);
        append(' ');
        append(height - y);
        append(" m\n");
    }

    /**
     * Draws a line from the current pen position to the point with coordinates (x, y),
     * using the current pen width and stroke color.
     * Make sure you call strokePath(), closePath() or fillPath() after the last call to this method.
     * @param x the x coordinate of the new pen position.
     * @param y the y coordinate of the new pen position.
     */
    public void lineTo(float x, float y) {
        append(x);
        append(' ');
        append(height - y);
        append(" l\n");
    }

    /**
     * Draws the path using the current pen color.
     */
    public void strokePath() {
        append("S\n");
    }

    /**
     * Closes the path and draws it using the current pen color.
     */
    public void closePath() {
        append("s\n");
    }

    /**
     * Closes and fills the path with the current brush color.
     */
    public void fillPath() {
        append("f\n");
    }

    /**
     * Draws the outline of the specified rectangle on the page.
     * The left and right edges of the rectangle are at x and x + w.
     * The top and bottom edges are at y and y + h.
     * The rectangle is drawn using the current pen color.
     *
     * @param x the x coordinate of the rectangle to be drawn.
     * @param y the y coordinate of the rectangle to be drawn.
     * @param w the width of the rectangle to be drawn.
     * @param h the height of the rectangle to be drawn.
     */
    public void drawRect(float x, float y, float w, float h) {
        moveTo(x, y);
        lineTo(x+w, y);
        lineTo(x+w, y+h);
        lineTo(x, y+h);
        closePath();
    }

    /**
     * Fills the specified rectangle on the page.
     * The left and right edges of the rectangle are at x and x + w.
     * The top and bottom edges are at y and y + h.
     * The rectangle is drawn using the current brush color.
     *
     * @param x the x coordinate of the rectangle to be drawn.
     * @param y the y coordinate of the rectangle to be drawn.
     * @param w the width of the rectangle to be drawn.
     * @param h the height of the rectangle to be drawn.
     */
    public void fillRect(float x, float y, float w, float h) {
        fillRectBetween(x, y, x + w, y + h);
    }

    // Fills the rectangle between the corners (x1, y1) and (x2, y2), for a
    // caller that has the corners, so its edges are not rounded from a width
    // and a height.
    void fillRectBetween(float x1, float y1, float x2, float y2) {
        float left = x1;
        float right = x2;
        float top = height - y1;
        float bottom = height - y2;
        if (Math.abs(left) < 100000f && Math.abs(right) < 100000f
                && Math.abs(top) < 100000f && Math.abs(bottom) < 100000f) {
            // One re operator, where four path operators drew the rectangle.
            // The corners are rounded as the path wrote them, and the width
            // and the height are their differences, so the edges stay where
            // the path put them; below 100000 a float holds hundredths
            // closely enough to be written back as the same hundredths.
            int xLeft = FastFloat.toHundredths(left);
            int yBottom = FastFloat.toHundredths(bottom);
            append(xLeft / 100f);
            append(' ');
            append(yBottom / 100f);
            append(' ');
            append((FastFloat.toHundredths(right) - xLeft) / 100f);
            append(' ');
            append((FastFloat.toHundredths(top) - yBottom) / 100f);
            append(" re\nf\n");
        } else {
            // Outside the page by far, or NaN, which moveTo refuses.
            moveTo(x1, y1);
            lineTo(x2, y1);
            lineTo(x2, y2);
            lineTo(x1, y2);
            fillPath();
        }
    }

    /**
     * Draws a path consisting of multiple points using the specified path operator.
     * The path can include straight line segments and Bézier curve segments controlled by control points.
     *
     * @param path the list of points defining the path. Fewer than two points paint nothing.
     * @param pathOperator the path painting operator to apply (e.g., PathOperator.STROKE, PathOperator.FILL)
     * @throws Exception if an input or output exception occurred
     *
     * <pre>
     * {@code
     * List<Point> path = new ArrayList<>();
     * path.add(new Point(100, 100));
     * path.add(new Point(200, 100));
     * path.add(new Point(200, 200));
     * path.add(new Point(100, 200));
     *
     * drawPath(path, PathOperator.FILL_AND_STROKE);
     * }
     * </pre>
     *
     * The method handles both straight line segments and Bézier curves:
     * - Straight lines: consecutive points without control points
     * - Bézier curves: points with control points ('C' for cubic, 'Q' for quadratic, etc.)
     * A path that ends on a control point, whose curve has no end, is refused
     * and nothing of it is drawn.
     *
     * @see Point
     * @see PathOperator
     */
    public void drawPath(List<Point> path, PathOperator pathOperator) throws Exception {
        if (path.size() < 2) {
            return; // A path needs two points to paint anything.
        }
        String message = pathError(path);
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

    /**
     * Draws a circle on the page.
     * The outline of the circle is drawn using the current pen color.
     *
     * @param x the x coordinate of the center of the circle to be drawn.
     * @param y the y coordinate of the center of the circle to be drawn.
     * @param r the radius of the circle to be drawn.
     */
    public void drawCircle(
            float x,
            float y,
            float r) {
        drawEllipse(x, y, r, r, PathOperator.STROKE);
    }

    /**
     * Fills a circle on the page using the current brush color.
     *
     * @param x the x coordinate of the center of the circle to be filled.
     * @param y the y coordinate of the center of the circle to be filled.
     * @param r the radius of the circle to be filled.
     */
    public void fillCircle(
            float x,
            float y,
            float r) {
        drawEllipse(x, y, r, r, PathOperator.FILL);
    }

    /**
     * Draws an ellipse on the page using the current pen color.
     *
     * @param x the x coordinate of the center of the ellipse to be drawn.
     * @param y the y coordinate of the center of the ellipse to be drawn.
     * @param r1 the horizontal radius of the ellipse to be drawn.
     * @param r2 the vertical radius of the ellipse to be drawn.
     */
    public void drawEllipse(
            float x,
            float y,
            float r1,
            float r2) {
        drawEllipse(x, y, r1, r2, PathOperator.STROKE);
    }

    /**
     * Fills an ellipse on the page using the current brush color.
     *
     * @param x the x coordinate of the center of the ellipse to be drawn.
     * @param y the y coordinate of the center of the ellipse to be drawn.
     * @param r1 the horizontal radius of the ellipse to be drawn.
     * @param r2 the vertical radius of the ellipse to be drawn.
     */
    public void fillEllipse(
            float x,
            float y,
            float r1,
            float r2) {
        drawEllipse(x, y, r1, r2, PathOperator.FILL);
    }

    /**
     * Draws an ellipse on the page and fills it using the current brush color.
     *
     * @param x the x coordinate of the center of the ellipse to be drawn.
     * @param y the y coordinate of the center of the ellipse to be drawn.
     * @param r1 the horizontal radius of the ellipse to be drawn.
     * @param r2 the vertical radius of the ellipse to be drawn.
     * @param pathOperator the path operator.
     */
    private void drawEllipse(
            float x,
            float y,
            float r1,
            float r2,
            PathOperator pathOperator) {
        // The best 4-spline magic number
        float m4 = 0.55228f;
        // Starting point
        moveTo(x, y - r2);

        appendPointXY(x + m4*r1, y - r2);
        appendPointXY(x + r1, y - m4*r2);
        appendPointXY(x + r1, y);
        append("c\n");

        appendPointXY(x + r1, y + m4*r2);
        appendPointXY(x + m4*r1, y + r2);
        appendPointXY(x, y + r2);
        append("c\n");

        appendPointXY(x - m4*r1, y + r2);
        appendPointXY(x - r1, y + m4*r2);
        appendPointXY(x - r1, y);
        append("c\n");

        appendPointXY(x - r1, y - m4*r2);
        appendPointXY(x - m4*r1, y - r2);
        appendPointXY(x, y - r2);
        append("c\n");

        append(pathOperator.operator);
        append('\n');
    }

    /**
     * Draws a point on the page using the current pen color.
     *
     * @param p the point.
     * @throws Exception  If an input or output exception occurred
     */
    public void drawPoint(Point p) throws Exception {
        if (p.shape != Shape.INVISIBLE) {
            List<Point> list;
            if (p.shape == Shape.CIRCLE) {
                drawEllipse(p.x, p.y, p.r, p.r, p.getPathOperator());
            } else if (p.shape == Shape.DIAMOND) {
                list = new ArrayList<Point>();
                list.add(new Point(p.x, p.y - p.r*1.2f));
                list.add(new Point(p.x + p.r*1.2f, p.y));
                list.add(new Point(p.x, p.y + p.r*1.2f));
                list.add(new Point(p.x - p.r*1.2f, p.y));
                drawPath(list, p.getPathOperator());
            } else if (p.shape == Shape.BOX) {
                list = new ArrayList<Point>();
                list.add(new Point(p.x - p.r*0.886f, p.y - p.r*0.886f));
                list.add(new Point(p.x + p.r*0.886f, p.y - p.r*0.886f));
                list.add(new Point(p.x + p.r*0.886f, p.y + p.r*0.886f));
                list.add(new Point(p.x - p.r*0.886f, p.y + p.r*0.886f));
                drawPath(list, p.getPathOperator());
            } else if (p.shape == Shape.PLUS) {
                drawLine(p.x - p.r, p.y, p.x + p.r, p.y);
                drawLine(p.x, p.y - p.r, p.x, p.y + p.r);
            } else if (p.shape == Shape.UP_ARROW) {
                list = new ArrayList<Point>();
                list.add(new Point(p.x, p.y - p.r));
                list.add(new Point(p.x + p.r, p.y + p.r));
                list.add(new Point(p.x - p.r, p.y + p.r));
                list.add(new Point(p.x, p.y - p.r));
                drawPath(list, p.getPathOperator());
            } else if (p.shape == Shape.DOWN_ARROW) {
                list = new ArrayList<Point>();
                list.add(new Point(p.x - p.r, p.y - p.r));
                list.add(new Point(p.x + p.r, p.y - p.r));
                list.add(new Point(p.x, p.y + p.r));
                list.add(new Point(p.x - p.r, p.y - p.r));
                drawPath(list, p.getPathOperator());
            } else if (p.shape == Shape.LEFT_ARROW) {
                list = new ArrayList<Point>();
                list.add(new Point(p.x + p.r, p.y + p.r));
                list.add(new Point(p.x - p.r, p.y));
                list.add(new Point(p.x + p.r, p.y - p.r));
                list.add(new Point(p.x + p.r, p.y + p.r));
                drawPath(list, p.getPathOperator());
            } else if (p.shape == Shape.RIGHT_ARROW) {
                list = new ArrayList<Point>();
                list.add(new Point(p.x - p.r, p.y - p.r));
                list.add(new Point(p.x + p.r, p.y));
                list.add(new Point(p.x - p.r, p.y + p.r));
                list.add(new Point(p.x - p.r, p.y - p.r));
                drawPath(list, p.getPathOperator());
            } else if (p.shape == Shape.HORIZONTAL_DASH) {
                drawLine(p.x - p.r, p.y, p.x + p.r, p.y);
            } else if (p.shape == Shape.VERTICAL_DASH) {
                drawLine(p.x, p.y - p.r, p.x, p.y + p.r);
            } else if (p.shape == Shape.X_MARK) {
                drawLine(p.x - p.r, p.y - p.r, p.x + p.r, p.y + p.r);
                drawLine(p.x - p.r, p.y + p.r, p.x + p.r, p.y - p.r);
            } else if (p.shape == Shape.MULTIPLY) {
                drawLine(p.x - p.r, p.y - p.r, p.x + p.r, p.y + p.r);
                drawLine(p.x - p.r, p.y + p.r, p.x + p.r, p.y - p.r);
                drawLine(p.x - p.r, p.y, p.x + p.r, p.y);
                drawLine(p.x, p.y - p.r, p.x, p.y + p.r);
            } else if (p.shape == Shape.STAR) {
                list = new ArrayList<Point>();
                for (int i = 0; i < 10; i++) {
                    double theta = i * 36 * (Math.PI / 180.0);
                    double radius = (i % 2 == 0) ? p.r*1.147 : p.r*0.38196*1.147;
                    double x = p.x + radius * Math.sin(theta);
                    double y = p.y - radius * Math.cos(theta);  // minus because y grows down
                    list.add(new Point((float) x, (float) y));
                }
                drawPath(list, p.getPathOperator());
            }
        }
    }

    /**
     * Sets the text rendering mode.
     *
     * @param mode the rendering mode.
     * @throws Exception  If an input or output exception occurred
     * @return this Page object.
     */
    public Page setTextRenderingMode(int mode) throws Exception {
        if (mode >= 0 && mode <= 7) {
            this.renderingMode = mode;
        } else {
            throw new Exception("Invalid text rendering mode: " + mode);
        }
        return this;
    }

    /**
     * Sets the rotation of the text that is drawn next. A positive angle turns
     * clockwise, as every rotation in PDFjet turns, and a negative angle
     * counterclockwise.
     *
     * @param degrees the angle.
     * @return this Page object.
     */
    public Page setTextRotation(int degrees) {
        // The text matrix turns counterclockwise, as PDF does.
        degrees = -degrees;
        if (degrees > 360) degrees %= 360;
        if (degrees < 0) degrees = degrees % 360 + 360;
        if (degrees == 0) {
            tmx = new float[] { 1f,  0f,  0f,  1f};
        } else if (degrees == 90) {
            tmx = new float[] { 0f,  1f, -1f,  0f};
        } else if (degrees == 180) {
            tmx = new float[] {-1f,  0f,  0f, -1f};
        } else if (degrees == 270) {
            tmx = new float[] { 0f, -1f,  1f,  0f};
        } else if (degrees == 360) {
            tmx = new float[] { 1f,  0f,  0f,  1f};
        } else {
            float sinOfAngle = (float) Math.sin(degrees * (Math.PI / 180));
            float cosOfAngle = (float) Math.cos(degrees * (Math.PI / 180));
            tmx = new float[] {cosOfAngle, sinOfAngle, -sinOfAngle, cosOfAngle};
        }
        // The sine and the cosine are written with five decimals: hundredths
        // would turn the text by another angle, by 1.15 degrees for 1.
        tm0 = FastFloat.toPreciseByteArray(tmx[0]);
        tm1 = FastFloat.toPreciseByteArray(tmx[1]);
        tm2 = FastFloat.toPreciseByteArray(tmx[2]);
        tm3 = FastFloat.toPreciseByteArray(tmx[3]);
        return this;
    }

    /**
     * Sets the text rotation and the text rendering mode of the page to none
     * and to fill, the ones a chart draws its text with, and returns what puts
     * back the ones the page had. The charts drew their text in the rotation
     * and the mode the program had left on the page, and BarChart then set the
     * rotation to none.
     */
    Runnable plainText() {
        final float[] tmx = this.tmx;
        final byte[] tm0 = this.tm0;
        final byte[] tm1 = this.tm1;
        final byte[] tm2 = this.tm2;
        final byte[] tm3 = this.tm3;
        final int mode = this.renderingMode;
        setTextRotation(0);
        this.renderingMode = 0;
        return () -> {
            this.tmx = tmx;
            this.tm0 = tm0;
            this.tm1 = tm1;
            this.tm2 = tm2;
            this.tm3 = tm3;
            this.renderingMode = mode;
        };
    }

    /**
     * Draws a cubic Bézier curve starting from the current point to the end point p3
     *
     * @param x1 first control point x
     * @param y1 first control point y
     * @param x2 second control point x
     * @param y2 second control point y
     * @param x3 end point x
     * @param y3 end point y
     */
    public void curveTo(
        float x1, float y1, float x2, float y2, float x3, float y3) {
        append(x1);
        append(' ');
        append(height - y1);
        append(' ');
        append(x2);
        append(' ');
        append(height - y2);
        append(' ');
        append(x3);
        append(' ');
        append(height - y3);
        append(" c\n");
    }

    /**
     * Adds a circular arc to the current path.
     *
     * @param x the x coordinate of the center.
     * @param y the y coordinate of the center.
     * @param r the radius.
     * @param startAngle the start angle in degrees.
     * @param sweepDegrees the sweep angle in degrees.
     * @return the control points and the end point of the last curve segment: x1, y1, x2, y2, x3, y3.
     */
    public float[] addCircularArcToPath(
            float x, float y, float r, float startAngle, float sweepDegrees) {
        return addArcToPath(x, y, r, r, startAngle, sweepDegrees);
    }

    /**
     * Adds an elliptical arc to the current path.
     *
     * @param x the x coordinate of the center.
     * @param y the y coordinate of the center.
     * @param rx the horizontal radius.
     * @param ry the vertical radius.
     * @param startAngle the start angle in degrees.
     * @param sweepDegrees the sweep angle in degrees.
     * @return the control points and the end point of the last curve segment: x1, y1, x2, y2, x3, y3.
     */
    public float[] addArcToPath(
            float x,
            float y,
            float rx,
            float ry,
            float startAngle,
            float sweepDegrees) {
        float x1 = 0f;
        float y1 = 0f;
        float x2 = 0f;
        float y2 = 0f;
        float x3 = 0f;
        float y3 = 0f;

        if (!isArcSweep(sweepDegrees)) {
            return new float[] { x1, y1, x2, y2, x3, y3 };
        }
        sweepDegrees = Math.max(-360f, Math.min(360f, sweepDegrees));
        int numSegments = (int)Math.ceil(Math.abs(sweepDegrees) / 90.0);
        double angleRad = startAngle * Math.PI / 180.0;
        double deltaPerSeg = (sweepDegrees / numSegments) * Math.PI / 180.0;
        for (int i = 0; i < numSegments; i++) {
            double segStart = angleRad;
            double segEnd   = angleRad + deltaPerSeg;
            double deltaRad = segEnd - segStart; // guaranteed ≤ ±π/2

            // Calculate safe κ
            float k = (float)(4.0 / 3.0 * Math.tan(deltaRad / 4.0));

            float cosStart = (float)Math.cos(segStart);
            float sinStart = (float)Math.sin(segStart);
            float cosEnd   = (float)Math.cos(segEnd);
            float sinEnd   = (float)Math.sin(segEnd);

            // End points
            float x0 = x + rx * cosStart;
            float y0 = y + ry * sinStart;
            x3 = x + rx * cosEnd;
            y3 = y + ry * sinEnd;

            // Control points
            x1 = x0 - (k * rx * sinStart);
            y1 = y0 + (k * ry * cosStart);
            x2 = x3 + (k * rx * sinEnd);
            y2 = y3 - (k * ry * cosEnd);

            if (i == 0) {
                moveTo(x0, y0);
            }
            curveTo(x1, y1, x2, y2, x3, y3);

            angleRad = segEnd;
        }

        return new float[] { x1, y1, x2, y2, x3, y3 };
    }

    // Returns false for a sweep of an arc that draws nothing: 0, or one that is
    // not a number or is infinite, which is refused, as it would take a curve
    // for every quarter turn of it. A sweep of more than a full turn either
    // way is drawn as a full turn.
    boolean isArcSweep(float sweepDegrees) {
        if (Float.isNaN(sweepDegrees) || Float.isInfinite(sweepDegrees)) {
            pdf.fail(new IllegalArgumentException("The sweep of an arc must be a finite number of degrees."));
            return false;
        }
        return sweepDegrees != 0f;
    }

    /**
     * Draws a Bézier curve starting from the current point.
     * <strong>Please note:</strong> You must call the fillPath,
     * closePath or strokePath method after the last bezierCurveTo call.
     * <p><i>Author:</i> <strong>Pieter Libin</strong>, pieter@emweb.be</p>
     *
     * @param p1 first control point
     * @param p2 second control point
     * @param p3 end point
     */
    public void bezierCurveTo(Point p1, Point p2, Point p3) {
        append(p1);
        append(p2);
        append(p3);
        append("c\n");
    }

    /**
     * Sets the font and font size used to draw text.
     *
     * @param font the font.
     * @param fontSize the font size.
     */
    protected void setTextFont(Font font, float fontSize) {
        writeTextFont(font, fontSize, false);
    }

    // Sets the text font; precise is for SVG text, whose size is in the units of
    // the image: with a scale in the text matrix, 0.125 written as 0.13 is 4% too
    // large, and 0.004 written as 0 draws nothing.
    private void writeTextFont(Font font, float fontSize, boolean precise) {
        if (font.pdf != null && font.pdf != pdf) {
            pdf.fail(new IllegalArgumentException("The font belongs to another PDF."));
        }
        this.textFontSize = fontSize;
        // The size as it was written counts too: 0.125 written as 0.13 for text
        // drawn before is not the 0.125 of SVG text in the same font.
        if (writtenFont == font && writtenFontSize == fontSize
                && writtenFontPrecise == precise) {
            return;         // The text is drawn in this font already
        }
        writtenFont = font;
        writtenFontSize = fontSize;
        writtenFontPrecise = precise;
        if (font.pdf == null || font.pdf == pdf) {
            font.referenced = true;     // Never a write to the font of another PDF
        }
        if (form != null) {
            String name = (font.fontID != null) ? font.fontID : "F" + font.objNumber;
            keepResource(new ReadResource("/Font", "/" + name, null, 0, font));
        }
        if (font.fontID != null) {
            append('/');
            append(font.fontID);
        } else {
            append("/F");
            append(font.objNumber);
        }
        append(Token.SPACE);
        if (precise) {
            appendPrecise(fontSize);
        } else {
            append(fontSize);
        }
        append(" Tf\n");
    }

    // Code provided by:
    // Dominique Andre Gunia <contact@dgunia.de>
    // <<
    /**
     * Draws the outline of a rectangle with rounded corners using the current pen color.
     *
     * @param x the x coordinate of the top left corner.
     * @param y the y coordinate of the top left corner.
     * @param w the width.
     * @param h the height.
     * @param r1 the horizontal radius of the corners.
     * @param r2 the vertical radius of the corners.
     * @throws Exception if the path cannot be drawn.
     */
    public void drawRoundedRect(float x, float y, float w, float h, float r1, float r2) throws Exception {
        drawRoundedRect(x, y, w, h, r1, r2, PathOperator.STROKE);
    }

    /**
     * Fills a rectangle with rounded corners using the current brush color.
     *
     * @param x the x coordinate of the top left corner.
     * @param y the y coordinate of the top left corner.
     * @param w the width.
     * @param h the height.
     * @param r1 the horizontal radius of the corners.
     * @param r2 the vertical radius of the corners.
     * @throws Exception if the path cannot be drawn.
     */
    public void fillRoundedRect(float x, float y, float w, float h, float r1, float r2) throws Exception {
        drawRoundedRect(x, y, w, h, r1, r2, PathOperator.FILL);
    }

    // Draws a rectangle with rounded corners with the path operator.
    private void drawRoundedRect(
            float x, float y, float w, float h, float r1, float r2, PathOperator pathOperator)
        throws Exception {
        // The best 4-spline magic number
        float m4 = 0.55228f;
        List<Point> list = new ArrayList<Point>();

        // Starting point
        list.add(new Point(x + w - r1, y));
        list.add(new Point(x + w - r1 + m4*r1, y, Point.CONTROL_POINT_C));
        list.add(new Point(x + w, y + r2 - m4*r2, Point.CONTROL_POINT_C));
        list.add(new Point(x + w, y + r2));

        list.add(new Point(x + w, y + h - r2));
        list.add(new Point(x + w, y + h - r2 + m4*r2, Point.CONTROL_POINT_C));
        list.add(new Point(x + w - m4*r1, y + h, Point.CONTROL_POINT_C));
        list.add(new Point(x + w - r1, y + h));

        list.add(new Point(x + r1, y + h));
        list.add(new Point(x + r1 - m4*r1, y + h, Point.CONTROL_POINT_C));
        list.add(new Point(x, y + h - m4*r2, Point.CONTROL_POINT_C));
        list.add(new Point(x, y + h - r2));

        list.add(new Point(x, y + r2));
        list.add(new Point(x, y + r2 - m4*r2, Point.CONTROL_POINT_C));
        list.add(new Point(x + m4*r1, y, Point.CONTROL_POINT_C));
        list.add(new Point(x + r1, y));
        list.add(new Point(x + w - r1, y));

        drawPath(list, pathOperator);
    }

    /**
     * Clips the path.
     */
    public void clipPath() {
        append("W\n");
        append("n\n");  // Close the path without painting it.
    }

    /**
     * Sets the clipping path to the specified rectangle.
     *
     * @param x the x coordinate of the top left corner.
     * @param y the y coordinate of the top left corner.
     * @param w the width.
     * @param h the height.
     */
    public void clipRect(float x, float y, float w, float h) {
        moveTo(x, y);
        lineTo(x + w, y);
        lineTo(x + w, y + h);
        lineTo(x, y + h);
        clipPath();
    }

    /**
     * Saves the graphics state. Please see Example_30.
     */
    public void saveGraphicsState() {
        savedStates.add(new State(brushColor, brushColorWritten, penColor, penColorWritten,
                penWidth, penWidthWritten, writtenFont, writtenFontSize,
                writtenFontPrecise, lineCapStyle, lineJoinStyle, strokeDashPattern, height));
        append("q\n");
    }

    /**
     * Sets the graphics state. Please see Example_30.
     *
     * @param gs the graphics state to use.
     * @return this Page object.
     */
    public Page setGraphicsState(GraphicsState gs) {
        // PDF/A-1 has no transparency, and veraPDF refused the document
        // (review of 12 October 2026, R9).
        if (pdf.isPDFA1() && (gs.getAlphaStroking() < 1f || gs.getAlphaNonStroking() < 1f)) {
            pdf.fail(new IllegalStateException("A document of " + pdf.compliance
                    + " cannot draw with an opacity below 1: PDF/A-1 has no transparency."));
        }
        if (pdf.isPDFA1() && gs.getBlendMode() != null && gs.getBlendMode() != BlendMode.NORMAL) {
            pdf.fail(new IllegalStateException("A document of " + pdf.compliance
                    + " cannot draw with the blend mode " + gs.getBlendMode().name
                    + ": PDF/A-1 has no transparency."));
        }
        String state = gs.entries();
        Integer n;
        if (pdf.states.containsKey(state)) {
            n = pdf.states.get(state);
        } else {
            n = pdf.states.size() + 1;
            pdf.states.put(state, n);
        }
        List<String> value = new ArrayList<String>(Arrays.asList(state.split(" ")));
        value.add(0, "<<");
        value.add(">>");
        append(resourceName("/ExtGState", "/GS", n, value, 0));
        append(" gs\n");
        return this;
    }

    // Returns the name of the shading of the entries in the resources, /Sh1
    // and on, one name for each shading however often it is drawn: the
    // gradients of SVG images.
    String shadingName(String shading) {
        Integer n;
        if (pdf.shadings.containsKey(shading)) {
            n = pdf.shadings.get(shading);
        } else {
            n = pdf.shadings.size() + 1;
            pdf.shadings.put(shading, n);
        }
        List<String> value = new ArrayList<String>(Arrays.asList(shading.split(" ")));
        value.add(0, "<<");
        value.add(">>");
        return resourceName("/Shading", "/Sh", n, value, 0);
    }

    // Returns the name in the resources of the graphics state whose soft mask
    // is the luminosity of the shading of the entries, painted with the
    // content in the box: the fade of a gradient of an SVG image, whose opacity
    // changes from stop to stop. The mask is a transparency group, a form
    // XObject of its own, and the graphics state another object, which refers
    // to it; one of each for each mask however often it is drawn, /SM and the
    // number of the graphics state. On a page that was read they are added to
    // the objects at complete, and the name is past those the page holds.
    String softMaskName(String shading, String content, float[] box) {
        StringBuilder buf = new StringBuilder(64);
        for (int i = 0; i < box.length; i++) {
            if (i > 0) {
                buf.append(' ');
            }
            if (FastFloat.isWritable(box[i])) {
                buf.append(new String(FastFloat.toByteArray(box[i]), StandardCharsets.US_ASCII));
            } else {
                buf.append('0');
            }
        }
        String bbox = buf.toString();
        String key = bbox + "\n" + content + "\n" + shading;
        if (pageObj != null) {
            ReadSoftMask mask = pdf.readSoftMasks.get(key);
            if (mask == null) {
                mask = new ReadSoftMask(pdf.readSoftMasks.size() + 1, bbox, content, shading);
                pdf.readSoftMasks.put(key, mask);
            }
            return readResourceName("/ExtGState", "/SM", mask.n, mask);
        }
        Integer n = pdf.softMasks.get(key);
        if (n == null) {
            try {
                byte[] stream = Util.utf8(content);
                if (pdf.contentStreamsCompression) {
                    stream = Compressor.deflate(stream);
                }
                if (pdf.encryption != null) {
                    stream = AES256.encrypt(stream, pdf.encryption.getKey());
                }
                pdf.newObj();
                pdf.append("<<\n/Type /XObject\n/Subtype /Form\n/BBox [");
                pdf.append(bbox);
                pdf.append("]\n/Group << /S /Transparency /CS /DeviceGray >>\n/Resources << /Shading << /Sh1 << ");
                pdf.append(shading);
                pdf.append(" >> >> >>\n");
                if (pdf.contentStreamsCompression) {
                    pdf.append("/Filter /FlateDecode\n");
                }
                pdf.append("/Length ");
                pdf.append(stream.length);
                pdf.append("\n>>\nstream\n");
                pdf.append(stream);
                pdf.append("\nendstream\n");
                pdf.endObj();
                int group = pdf.getObjNumber();
                pdf.newObj();
                pdf.append("<< /Type /ExtGState /SMask << /Type /Mask /S /Luminosity /G ");
                pdf.append(group);
                pdf.append(" 0 R >> >>\n");
                pdf.endObj();
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
            n = pdf.getObjNumber();
            pdf.softMasks.put(key, n);
        }
        return resourceName("/ExtGState", "/SM", n, null, n);
    }

    // Adds the transparency group and the graphics state of the fade to the
    // objects, once for all the pages drawn on of the same objects, and returns
    // a reference to the graphics state.
    private List<String> addSoftMaskObjects(ReadSoftMask mask, List<PDFobj> objects) {
        PDFobj state = mask.state;
        if (!inObjects(state, objects) && mask.form != null) {
            mask.form.addToObjects(this, objects);
            state = new PDFobj();
            state.number = objects.size() + 1;
            state.dict.addAll(PageForm.maskEntries(mask.form.object.number, mask.alpha));
            objects.add(state);
            mask.state = state;
        } else if (!inObjects(state, objects)) {
            byte[] stream = Util.utf8(mask.content);
            PDFobj group = new PDFobj();
            group.number = objects.size() + 1;
            group.dict.addAll(Arrays.asList("<<", "/Type", "/XObject", "/Subtype", "/Form", "/BBox", "["));
            group.dict.addAll(Arrays.asList(mask.bbox.split(" ")));
            group.dict.addAll(Arrays.asList("]", "/Group", "<<", "/S", "/Transparency", "/CS", "/DeviceGray", ">>",
                    "/Resources", "<<", "/Shading", "<<", "/Sh1", "<<"));
            group.dict.addAll(Arrays.asList(mask.shading.split(" ")));
            group.dict.addAll(Arrays.asList(">>", ">>", ">>"));
            if (pdf.contentStreamsCompression) {
                stream = Compressor.deflate(stream);
                group.dict.addAll(Arrays.asList("/Filter", "/FlateDecode"));
            }
            group.dict.addAll(Arrays.asList("/Length", String.valueOf(stream.length), ">>"));
            group.stream = stream;
            objects.add(group);
            state = new PDFobj();
            state.number = objects.size() + 1;
            state.dict.addAll(Arrays.asList("<<", "/Type", "/ExtGState", "/SMask", "<<", "/Type", "/Mask", "/S",
                    "/Luminosity", "/G", String.valueOf(group.number), "0", "R", ">>", ">>"));
            objects.add(state);
            mask.state = state;
        }
        return Arrays.asList(String.valueOf(state.number), "0", "R");
    }

    // A form being drawn, and what its page has meanwhile.
    private static final class FormDrawing {
        final FormDrawing outer;
        final ByteArrayOutputStream buf;
        final boolean renderingModeSet;
        final List<ReadResource> resources = new ArrayList<ReadResource>();
        final Set<String> names = new HashSet<String>();    // Those of the resources

        FormDrawing(FormDrawing outer, ByteArrayOutputStream buf, boolean renderingModeSet) {
            this.outer = outer;
            this.buf = buf;
            this.renderingModeSet = renderingModeSet;
        }
    }

    // Draws what follows in a form, until endForm. The form sets all it draws
    // with: the graphics state the group of a soft mask starts with is not one
    // a reader can be relied on for.
    void beginForm() {
        form = new FormDrawing(form, buf, renderingModeSet);
        buf = new ContentBuffer(1024);
        renderingModeSet = true;
        saveGraphicsState();
        brushColorWritten = false;
        penColorWritten = false;
        penWidthWritten = false;
        writtenFont = null;
        append("[] 0 d\n0 J\n0 j\n4 M\n");
    }

    // Returns the form drawn since beginForm, one for each content however often
    // it is drawn: its bounding box on the page, and the color space of its
    // transparency group, or "" for none.
    PageForm endForm(float[] box, String group) {
        StringBuilder bbox = new StringBuilder(64);
        appendNumbers(bbox, box, 0);
        return endFormOf(bbox.toString(), group, "");
    }

    // Returns the tiling pattern whose tile was drawn since beginForm: its
    // bounding box, how far one tile is from the next, across and up, and the
    // matrix from its space to that of the form it is the color in.
    PageForm endTiling(float[] bbox, float[] steps, float[] matrix) {
        StringBuilder box = new StringBuilder(64);
        for (int i = 0; i < bbox.length; i++) {
            if (i > 0) {
                box.append(' ');
            }
            appendPrecise(box, bbox[i]);
        }
        StringBuilder tiling = new StringBuilder("/XStep ");
        appendPrecise(tiling, steps[0]);
        tiling.append(" /YStep ");
        appendPrecise(tiling, steps[1]);
        tiling.append(" /Matrix [ ").append(matrixOf(matrix)).append(" ]");
        return endFormOf(box.toString(), "", tiling.toString());
    }

    private static void appendPrecise(StringBuilder buf, float value) {
        buf.append(new String(FastFloat.toPreciseByteArray(value), StandardCharsets.US_ASCII));
    }

    // Appends the numbers from the first given, a space between them.
    static void appendNumbers(StringBuilder buf, float[] numbers, int first) {
        for (int i = first; i < numbers.length; i++) {
            if (i > first) {
                buf.append(' ');
            }
            buf.append(new String(FastFloat.toByteArray(numbers[i]), StandardCharsets.US_ASCII));
        }
    }

    // Returns the six numbers of a matrix: what it scales and turns by in more
    // decimals than what it moves by.
    static String matrixOf(float[] matrix) {
        StringBuilder buf = new StringBuilder(96);
        for (int i = 0; i < 4; i++) {
            appendPrecise(buf, matrix[i]);
            buf.append(' ');
        }
        appendNumbers(buf, matrix, 4);
        return buf.toString();
    }

    // Ends the form being drawn.
    private PageForm endFormOf(String bbox, String group, String tiling) {
        restoreGraphicsState();
        PageForm drawn = new PageForm(bbox, group, tiling, buf.toByteArray(), form.resources);
        buf = form.buf;
        renderingModeSet = form.renderingModeSet;
        form = form.outer;
        // The names of a page that was read are raised by a number of its own
        int base = (pageObj != null) ? resourceBase : -1;
        String key = base + "\n" + bbox + "\n" + group + tiling + "\n"
                + new String(drawn.content, StandardCharsets.ISO_8859_1);
        PageForm made = pdf.forms.get(key);
        if (made != null) {
            return made;
        }
        if (pageObj != null) {
            drawn.n = ++pdf.readStamps;     // Named among the stamps
        } else {
            try {
                drawn.write(pdf);
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
            if (tiling.isEmpty()) {
                pdf.formNumbers.add(drawn.n);
            }
        }
        pdf.forms.put(key, drawn);
        return drawn;
    }

    // Draws the form on the page, or in the form being drawn.
    void drawForm(PageForm drawn) {
        if (pageObj != null) {
            append(readResourceName("/XObject", "/Fm", drawn.n, drawn));
        } else {
            append(resourceName("/XObject", "/Fm", drawn.n, null, drawn.n));
        }
        append(" Do\n");
    }

    // Fades what is drawn next by the form: by its luminosity, or by its alpha.
    void setFormMask(PageForm drawn, boolean alpha) {
        String key = String.join(" ", PageForm.maskEntries(drawn.n, alpha));
        if (pageObj != null) {
            ReadSoftMask mask = pdf.readSoftMasks.get(key);
            if (mask == null) {
                mask = new ReadSoftMask(pdf.readSoftMasks.size() + 1, drawn, alpha);
                pdf.readSoftMasks.put(key, mask);
            }
            append(readResourceName("/ExtGState", "/SM", mask.n, mask));
        } else {
            Integer n = pdf.softMasks.get(key);
            if (n == null) {
                try {
                    pdf.newObj();
                    pdf.append(key);
                    pdf.append("\n");
                    pdf.endObj();
                } catch (IOException e) {
                    throw new UncheckedIOException(e);
                }
                n = pdf.getObjNumber();
                pdf.softMasks.put(key, n);
            }
            append(resourceName("/ExtGState", "/SM", n, null, n));
        }
        append(" gs\n");
    }

    // Returns the name of the picture on the page, or in the form being drawn, and
    // adds it to the PDF the first time, or returns "" when the PDF cannot hold it.
    String pictureName(ImageData data) {
        if (pageObj != null) {
            SVGPicture.ReadPicture picture = pdf.readPictures.get(data);
            if (picture == null) {
                picture = new SVGPicture.ReadPicture(++pdf.readStamps, data);
                pdf.readPictures.put(data, picture);
            }
            return readResourceName("/XObject", "/Pic", picture.n, picture);
        }
        Image image = pdf.pictures.get(data);
        if (image == null) {
            try {
                image = new Image(pdf, data);
            } catch (RuntimeException e) {
                throw e;
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
            pdf.pictures.put(data, image);
        }
        if (image.objNumber == 0) {
            return "";
        }
        return resourceName("/XObject", "/Im", image.objNumber, null, image.objNumber);
    }

    // Returns true when the PDF of the page can hold the number: PDF/A-1 has a
    // limit of its own for those with a decimal point.
    boolean canHold(float value) {
        return pdf.isPDFA1() ? Math.abs(value) <= 32767f : FastFloat.isWritable(value);
    }

    // Sets the color of the fill, or of the stroke, in the form being drawn to
    // the tiling pattern.
    void setTiling(PageForm tiling, boolean stroke) {
        appendPattern(readResourceName("/Pattern", "/T", tiling.n, null, tiling.n,
                (pageObj != null) ? tiling : null), stroke);
    }

    // Sets the color of the fill, or of the stroke, in the form being drawn to
    // the shading of the entries, by the matrix to the coordinates of the page,
    // its six numbers written. A pattern is in the coordinates of the form it is
    // a resource of, those of the page transformed or not, where a pattern on
    // the page would not move with the page.
    void setPattern(String shading, String matrix, boolean stroke) {
        String entries = "/Type /Pattern /PatternType 2 /Matrix [ " + matrix + " ] /Shading << " + shading + " >>";
        Integer n = pdf.patterns.get(entries);
        if (n == null) {
            n = pdf.patterns.size() + 1;
            pdf.patterns.put(entries, n);
        }
        List<String> value = new ArrayList<String>(Arrays.asList(entries.split(" ")));
        value.add(0, "<<");
        value.add(">>");
        appendPattern(resourceName("/Pattern", "/P", n, value, 0), stroke);
    }

    // Sets the color of the fill, or of the stroke, to the pattern of the name.
    private void appendPattern(String name, boolean stroke) {
        if (stroke) {
            append("/Pattern CS\n" + name + " SCN\n");
            penColorWritten = false;
        } else {
            append("/Pattern cs\n" + name + " scn\n");
            brushColorWritten = false;
        }
    }

    /**
     * Restores the graphics state. Please see Example_30.
     */
    public void restoreGraphicsState() {
        if (savedStates.isEmpty()) {
            pdf.fail(new IllegalStateException(
                    "restoreGraphicsState was called without a matching saveGraphicsState."));
        }
        if (!savedStates.isEmpty()) {
            State state = savedStates.remove(savedStates.size() - 1);
            penChanges++;
            brushColor = state.getBrushColor();
            brushColorWritten = state.getBrushColorWritten();
            penColor = state.getPenColor();
            penColorWritten = state.getPenColorWritten();
            penWidth = state.getPenWidth();
            penWidthWritten = state.getPenWidthWritten();
            writtenFont = state.getWrittenFont();
            writtenFontSize = state.getWrittenFontSize();
            writtenFontPrecise = state.getWrittenFontPrecise();
            lineCapStyle = state.getLineCapStyle();
            lineJoinStyle = state.getLineJoinStyle();
            strokeDashPattern = state.getStrokeDashPattern();
            // transform divides the height of the page by the vertical scale,
            // so the y coordinates that follow are measured in the space it
            // made; the state the transformation was saved before has the
            // height back.
            height = state.getHeight();
        }
        append("Q\n");
    }

    /**
     * Sets the page CropBox.
     * See page 77 of the PDF32000_2008.pdf specification.
     *
     * @param upperLeftX the top left X coordinate of the CropBox.
     * @param upperLeftY the top left Y coordinate of the CropBox.
     * @param lowerRightX the bottom right X coordinate of the CropBox.
     * @param lowerRightY the bottom right Y coordinate of the CropBox.
     * @return this Page object.
     */
    public Page setCropBox(
            float upperLeftX, float upperLeftY, float lowerRightX, float lowerRightY) {
        this.cropBox = new float[] {upperLeftX, upperLeftY, lowerRightX, lowerRightY};
        return this;
    }

    /**
     * Sets the page BleedBox.
     * See page 77 of the PDF32000_2008.pdf specification.
     *
     * @param upperLeftX the top left X coordinate of the BleedBox.
     * @param upperLeftY the top left Y coordinate of the BleedBox.
     * @param lowerRightX the bottom right X coordinate of the BleedBox.
     * @param lowerRightY the bottom right Y coordinate of the BleedBox.
     * @return this Page object.
     */
    public Page setBleedBox(
            float upperLeftX, float upperLeftY, float lowerRightX, float lowerRightY) {
        this.bleedBox = new float[] {upperLeftX, upperLeftY, lowerRightX, lowerRightY};
        return this;
    }

    /**
     * Sets the page TrimBox.
     * See page 77 of the PDF32000_2008.pdf specification.
     *
     * @param upperLeftX the top left X coordinate of the TrimBox.
     * @param upperLeftY the top left Y coordinate of the TrimBox.
     * @param lowerRightX the bottom right X coordinate of the TrimBox.
     * @param lowerRightY the bottom right Y coordinate of the TrimBox.
     * @return this Page object.
     */
    public Page setTrimBox(
            float upperLeftX, float upperLeftY, float lowerRightX, float lowerRightY) {
        this.trimBox = new float[] {upperLeftX, upperLeftY, lowerRightX, lowerRightY};
        return this;
    }

    /**
     * Sets the page ArtBox.
     * See page 77 of the PDF32000_2008.pdf specification.
     *
     * @param upperLeftX the top left X coordinate of the ArtBox.
     * @param upperLeftY the top left Y coordinate of the ArtBox.
     * @param lowerRightX the bottom right X coordinate of the ArtBox.
     * @param lowerRightY the bottom right Y coordinate of the ArtBox.
     * @return this Page object.
     */
    public Page setArtBox(
            float upperLeftX, float upperLeftY, float lowerRightX, float lowerRightY) {
        this.artBox = new float[] {upperLeftX, upperLeftY, lowerRightX, lowerRightY};
        return this;
    }

    private void appendPointXY(float x, float y) {
        append(x);
        append(' ');
        append(height - y);
        append(' ');
    }

    private void append(Point point) {
        append(point.x);
        append(' ');
        append(height - point.y);
        append(' ');
    }

    void append(String str) {
        ((ContentBuffer) buf).writeString(str);
    }

    void append(int n) {
        ((ContentBuffer) buf).writeInt(n);
    }

    void append(float f) {
        if (!FastFloat.isWritable(f)) {
            pdf.fail(new IllegalArgumentException(FastFloat.NOT_WRITABLE));
        }
        ((ContentBuffer) buf).writeFloat(f);
    }

    // Appends a number of a scale, written with five decimals, as hundredths
    // would change the size: 0.125 was written as 0.13, 4% too large, and 0.004
    // as 0, which drew nothing (review of 30 October 2026, B6).
    void appendPrecise(float f) {
        if (!FastFloat.isWritable(f)) {
            pdf.fail(new IllegalArgumentException(FastFloat.NOT_WRITABLE));
        }
        append(FastFloat.toPreciseByteArray(f));
    }

    // Appends the cm operator of the rotation with the cosine and the sine,
    // written with five decimals, as hundredths would turn it by another
    // angle, by 1.15 degrees for 1.
    void appendRotation(float cos, float sin) {
        // A NaN or infinite angle fails the document, as a NaN coordinate
        // does: it wrote 0 0 0 0 0 0 cm, and the content vanished (review of
        // 12 October 2026, F12).
        if (!FastFloat.isWritable(cos) || !FastFloat.isWritable(sin)) {
            pdf.fail(new IllegalArgumentException(FastFloat.NOT_WRITABLE));
        }
        append(FastFloat.toPreciseByteArray(cos));
        append(' ');
        append(FastFloat.toPreciseByteArray(sin));
        append(' ');
        append(FastFloat.toPreciseByteArray(-sin));
        append(' ');
        append(FastFloat.toPreciseByteArray(cos));
        append(" 0 0 cm\n");
    }

    void append(char ch) {
        buf.write(ch);
    }

    private void append(byte b) {
        buf.write(b);
    }

    /**
     * Appends the specified array of bytes to the page.
     * @param buffer the array of bytes that is appended.
     */
    void append(byte[] buffer) {
        try {
            buf.write(buffer);
        } catch (IOException e) {
        }
    }

    /** The hexadecimal digits. */
    protected static final byte[] HEX = {
        '0', '1', '2', '3', '4', '5', '6', '7', '8', '9',
        'A', 'B', 'C', 'D', 'E', 'F'
    };

    // A character of a string, four hexadecimal digits for the Basic
    // Multilingual Plane and six above it, where the largest code point is
    // 0x10FFFF. This is the innermost loop of every string drawn, so the
    // digits go into the page's buffer rather than through an array.
    // Appends the glyph number as hexadecimal and records that the font draws
    // it, so that a subset of the font keeps it.
    private void appendGlyph(Font font, int gid) {
        if (kernFont != null) {
            appendKernedGlyph(font, gid);
            return;
        }
        font.useGlyph(gid);
        appendCodePointAsHex(gid);
    }

    // Appends the glyph of a kerned string, with the kerning of the pair it
    // ends before it. Apart from appendGlyph, which stays small, as almost
    // every glyph drawn is not kerned.
    private void appendKernedGlyph(Font font, int gid) {
        if (kernFont == font) {
            if (kernPrevious >= 0) {
                int kerning = font.glyphKerning(kernPrevious, gid);
                if (kerning != 0) {
                    appendKerning(font, kerning);
                }
            }
            kernPrevious = gid;
        }
        appendGlyphUnkerned(font, gid);
    }

    // Appends the glyph as appendGlyph does, with no kerning before it: a
    // space that stands in for a joiner or for a moved mark, and a moved mark,
    // each drawn in a TJ array of its own.
    private void appendGlyphUnkerned(Font font, int gid) {
        font.useGlyph(gid);
        appendCodePointAsHex(gid);
    }

    // Ends the string of glyphs, moves the next glyph by the kerning, in font
    // units, and starts the string again: a TJ of the move alone is valid
    // wherever a string of glyphs is, in a span of actual text too.
    private void appendKerning(Font font, int kerning) {
        append("> Tj\n[");
        append(-(1000f * kerning) / font.unitsPerEm);
        append("] TJ\n<");
    }

    private void appendCodePointAsHex(int codePoint) {
        if (codePoint <= 0xFFFF) {
            ((ContentBuffer) buf).writeHex4(codePoint);
        } else {
            ((ContentBuffer) buf).writeHex6(codePoint);
        }
    }

    private void drawWord(
            Font font, StringBuilder buf, float[] color, Map<String, Integer> highlightColors) {
        if (buf.length() > 0) {
            String str = buf.toString();
            // A keyword is matched as written, or ignoring case when the map
            // holds it in lower case, as TextBlock.setHighlightColors does
            Integer highlight = highlightColors.get(str);
            if (highlight == null) {
                highlight = highlightColors.get(str.toLowerCase(java.util.Locale.ROOT));
            }
            if (highlight != null) {
                setBrushColor(highlight);
            } else {
                setBrushColor(color);
            }

            if (font.isCoreFont) {
                drawASCIIWord(font, str);
            } else {
                append("<");
                drawUnicodeString(font, str);
                append("> Tj\n");
            }

            buf.setLength(0);
        }
    }

    // Draws a word of colored text in a core font in a TJ array of its own,
    // moved first by the kerning of the pair it starts with the last character
    // of the word before it: stringWidth measures the whole text, and "Y."
    // with a colored "Y" was drawn wider than it measured, as each word was
    // kerned on its own (the review of 28 October 2026).
    private void drawASCIIWord(Font font, String str) {
        append("[");
        if (font.kernPairs) {
            String drawn = font.withoutIgnorables(str);
            if (!drawn.isEmpty()) {
                int c1 = font.coreFontCode(drawn.codePointAt(0));
                if (kernFont == font && kernPrevious >= 0) {
                    int kerning = font.kerning(kernPrevious, c1);
                    if (kerning != 0) {
                        append(-kerning);
                    }
                }
                kernFont = font;
                kernPrevious = font.coreFontCode(drawn.codePointBefore(drawn.length()));
            }
        }
        append("<");
        drawASCIIString(font, str);
        append(">] TJ\n");
    }

    private void drawColoredString(
            Font font,
            String str,
            float[] color,
            Map<String, Integer> highlightColors) {
        kernChain = true;
        try {
            drawColoredWords(font, str, color, highlightColors);
        } finally {
            kernChain = false;
            kernFont = null;
        }
    }

    private void drawColoredWords(
            Font font,
            String str,
            float[] color,
            Map<String, Integer> highlightColors) {
        StringBuilder buf1 = new StringBuilder();
        StringBuilder buf2 = new StringBuilder();
        boolean inWord = false;
        for (int i = 0; i < str.length(); ) {
            int cp = str.codePointAt(i);
            // A combining mark belongs to the character before it, so that a
            // word keeps its accents, which are placed on their letters and
            // matched with the word.
            if (!Util.isMark(cp)) {
                inWord = UnicodeCategories.isLetterOrDigit(cp);
            }
            if (inWord) {
                drawWord(font, buf2, color, highlightColors);
                buf1.appendCodePoint(cp);
            } else {
                drawWord(font, buf1, color, highlightColors);
                buf2.appendCodePoint(cp);
            }
            i += Character.charCount(cp);
        }
        drawWord(font, buf1, color, highlightColors);
        drawWord(font, buf2, color, highlightColors);
    }

    // The object number of the element of each marked content, which the
    // parent tree is written from. The elements themselves are written with
    // the page and let go of.
    List<Integer> mcidNumbers = new ArrayList<Integer>();

    void setStructElementsPageObjNumber(int pageObjNumber) {
        for (StructElement element : structures) {
            element.pageObjNumber = pageObjNumber;
        }
    }

    /**
     * Begins marked content for a structure element with BDC, when the document
     * is tagged: PDF/UA, or a PDF/A of level A.
     *
     * @param structure the structure.
     * @param actualText the actual text.
     * @param altDescription the alternative description.
     */
    public void addBDC(
            StructElem structure,
            String actualText,
            String altDescription) {
        addBDC(structure, null, actualText, altDescription);
    }

    /**
     * Begins marked content for a structure element with BDC, when the document
     * is tagged: PDF/UA, or a PDF/A of level A.
     *
     * @param structure the structure.
     * @param language the language.
     * @param actualText the actual text.
     * @param altDescription the alternative description.
     */
    public void addBDC(
            StructElem structure,
            String language,
            String actualText,
            String altDescription) {
        addBDC(structure, language, actualText, altDescription, null);
    }

    // Begins the marked content of a structure element that has attributes of
    // its own, like a table cell that holds its text and nothing else and so
    // needs no paragraph under it.
    void addBDC(
            StructElem structure,
            String language,
            String actualText,
            String altDescription,
            String attributes) {
        // An artifact is not an element of the structure: what is drawn as
        // one, like a text line of the structure type Artifact, is marked as one.
        if (structure == StructElem.ARTIFACT) {
            addArtifactBMC();
            return;
        }
        markedContentDepth++;
        if (structure == StructElem.FIGURE) {
            figure = null;  // Until it is made below, if it is tagged
        }
        if (pdf.isTagged() && artifactDepth == 0) {
            // A figure stands for what it draws, which only the one who draws
            // it can say, so PDF/UA asks for a description of every one.
            if (structure == StructElem.FIGURE &&
                    (altDescription == null || Util.trimSpace(altDescription).isEmpty())) {
                pdf.fail(new IllegalStateException(
                        "A figure of a tagged document, PDF/UA or PDF/A of level A, needs an alternative description."));
            }
            // The marked content of a paragraph that is drawn word by word
            // belongs to the one element of the paragraph; a figure in it, as the
            // linked marker of a wrapped table cell, is an element of its own,
            // with its description (the review of 9 October 2026: it was lost).
            if (mcidParent != null && structure != StructElem.FIGURE) {
                StructElement parent = mcidParent;
                if (altDescription != null && !altDescription.isEmpty()) {
                    parent = describedWords(parent, altDescription);
                } else {
                    words = null;
                }
                parent.mcids.add(this.mcid);
                append("/");
                append(parent.structure);
                append(" <</MCID ");
                append(mcid++);
                // A word of another language than its paragraph says so in its
                // marked content, as the paragraph is one element for all of them.
                if (language != null && !language.isEmpty()) {
                    append(" /Lang <");
                    append(Util.toHexString(Util.utf8(language)));
                    append(">");
                }
                append(">>\n");
                append("BDC\n");
                return;
            }
            if (structure == StructElem.FIGURE && figurePiece()) {
                return;
            }
            StructElement element = new StructElement();
            element.structure = structure.type;
            element.mcid = this.mcid;
            element.language = language;
            element.actualText = actualText;
            element.altDescription = altDescription;
            element.attributes = attributes;
            addStructure(element, structParent);
            amongTheWords(element);

            append("/");
            append(structure.type);
            append(" <</MCID ");
            append(mcid++);
            append(">>\n");
            append("BDC\n");
            // The content of a figure is the figure: what it draws inside, such as the
            // bars and the digits of a barcode, is neither tagged again nor marked as
            // an artifact, as it would be inside an artifact, since its description
            // stands for it.
            if (structure == StructElem.FIGURE) {
                artifactDepth = markedContentDepth;
                figure = element;
                pieces = pieceOf;
                piecesFigure = element;
            }
        }
    }

    // Begins the marked content of a piece of a Figure text line that a
    // TextFrame or TextColumn draws in rows, or word by word, as one more of
    // the Figure of the piece drawn just before it in the paragraph, and
    // returns true; or false when it is the first piece. A figure is one
    // element whose description a screen reader reads once: each piece was a
    // Figure of its own, with the description of the whole line again.
    private boolean figurePiece() {
        StructElement figure = piecesFigure;
        StructElement parent = mcidParent;
        if (pieceOf == null || pieces != pieceOf || figure == null ||
                parent == null || parent != structParent || figure.parent != parent ||
                parent.mcids.isEmpty() || parent.mcids.get(parent.mcids.size() - 1) != -figure.objNumber) {
            return false;
        }
        if (figure.mcid >= 0) {
            figure.mcids.add(figure.mcid);
            figure.mcid = -1;
        }
        figure.mcids.add(this.mcid);
        append("/Figure <</MCID ");
        append(mcid++);
        append(">>\n");
        append("BDC\n");
        artifactDepth = markedContentDepth;
        this.figure = figure;
        return true;
    }

    // Puts the element, a kid of a paragraph drawn word by word, like the
    // Figure of an image in a composite text line, among the words of the
    // paragraph, whose /K lists its marked contents and its kids in the order
    // they are drawn: it was left out, and read by no screen reader.
    private void amongTheWords(StructElement element) {
        if (mcidParent != null && mcidParent == structParent) {
            mcidParent.mcids.add(-element.objNumber);
        }
    }

    // Returns the Span of a text line with an alternate description that is
    // drawn in a paragraph word by word or row by row: the description is of
    // the whole text line, so its words are the marked content of one element,
    // which takes its place among the words of the paragraph and is read once.
    private StructElement describedWords(StructElement parent, String altDescription) {
        if (words == null || words.parent != parent || !altDescription.equals(words.altDescription)) {
            words = new StructElement();
            words.structure = StructElem.SPAN.type;
            words.mcid = -1;
            words.altDescription = altDescription;
            addStructure(words, parent);
            parent.mcids.add(-words.objNumber);
        }
        return words;
    }

    /**
     * Sets the bounding box of the figure that addBDC began last: the box it is
     * drawn in, x and y its top left corner, w wide and h tall. PDF/UA asks for
     * the bounding box of every figure, which a screen reader or a program that
     * reflows the page uses to find it. The figures of the library, images, SVG
     * images, charts, barcodes and QR codes, set it themselves; a figure drawn
     * with addBDC and addEMC around other drawing needs it set before addEMC. It
     * does nothing in a document that is not tagged.
     *
     * @param x the x coordinate of the top left corner of the figure.
     * @param y the y coordinate of the top left corner of the figure.
     * @param w the width of the figure.
     * @param h the height of the figure.
     */
    public void setFigureBoundingBox(float x, float y, float w, float h) {
        if (figure == null) {
            return;
        }
        // Moved and turned with the containers it is drawn in
        float[] box = transformedBox(x, y, x + w, y + h);
        float x1 = box[0];
        float y1 = box[1];
        float x2 = box[2];
        float y2 = box[3];
        // In the coordinates of PDF, from the bottom left of the page
        figure.attributes = "<</O /Layout /BBox [" +
                bboxNumber(x1) + " " + bboxNumber(height - y2) + " " +
                bboxNumber(x2) + " " + bboxNumber(height - y1) + "]>>";
    }

    private static String bboxNumber(float value) {
        return new String(FastFloat.toByteArray(value), StandardCharsets.US_ASCII);
    }

    /**
     * Begins marked content for an artifact, when the document is tagged: PDF/UA, or a PDF/A of level A.
     */
    public void addArtifactBMC() {
        markedContentDepth++;
        if (artifactDepth == 0) {
            artifactDepth = markedContentDepth;
            if (pdf.isTagged()) {
                append("/Artifact BMC\n");
            }
        }
    }

    // Begins marked content for an artifact of the type that the properties
    // give, like "/Type /Pagination /Subtype /Footer" for a running footer,
    // when the document is tagged, as addArtifactBMC does.
    void addArtifactBDC(String properties) {
        markedContentDepth++;
        if (artifactDepth == 0) {
            artifactDepth = markedContentDepth;
            if (pdf.isTagged()) {
                append("/Artifact <<");
                append(properties);
                append(">> BDC\n");
            }
        }
    }

    /**
     * Draws glyphs that another text engine shaped -- Java's java.awt.font,
     * Android's TextShaper, Apple's Core Text, HarfBuzz -- by their numbers in
     * the font, at their places, as outlines: each glyph is drawn as the
     * shape the font file gives it, filled in the page's brush color. This is
     * how text PDFjet does not shape itself, such as Hindi or Khmer, is drawn:
     * the engine finds the glyphs and their places, and PDFjet draws them.
     * <p>
     * What the outlines give: the text looks as the engine shaped it, on any
     * screen and in print, with no font in the document, as the font is only
     * read for its outlines. The text they stand for is their actual text, in
     * the language given, in any document. In a tagged document, PDF/UA or a
     * PDF/A of level A, the glyphs are part of the content they are drawn in,
     * such as a paragraph begun with addBDC, or, drawn outside any, a
     * paragraph of their own, and screen readers read their actual text. What they do not give: the text
     * cannot be selected, copied or searched, as it is not text. A document
     * that needs its exact text along can carry it with PDF.attachText.
     * <p>
     * Each glyph is drawn once, as a form XObject of its outline, and placed
     * wherever it is drawn: a page of Hindi or Khmer draws some 150 glyphs
     * some 2,000 times.
     * The glyph numbers must be those of the font file the engine shaped with,
     * loaded as this font: a TrueType font, or an OpenType font of CFF
     * outlines; not a core font or a CJK font.
     *
     * @param font the font, loaded from the font file the engine shaped with.
     * @param glyphs the glyph numbers, in the order they are drawn.
     * @param positions the x and the baseline y of each glyph, in points from
     *     the top left corner of the page: x0, y0, x1, y1 and so on.
     * @param text the text the glyphs stand for, as it is read.
     * @param language the language of the text, such as "hi" or "km", or null.
     * @throws IOException if writing the outline of a glyph fails.
     */
    public void drawGlyphs(Font font, int[] glyphs, float[] positions, String text, String language)
            throws IOException {
        if (!glyphsDrawable(font, glyphs, positions)) {
            return;
        }
        boolean tagged = pdf.isTagged() && artifactDepth == 0;
        if (tagged && glyphs.length > 0 && (text == null || text.isEmpty())) {
            pdf.fail(new IllegalArgumentException(
                    "drawGlyphs in a tagged document needs the text the glyphs stand for, which screen readers read."));
            return;
        }
        if (glyphs.length == 0) {
            return;
        }
        // A paragraph of their own, in a tagged document, drawn outside any
        boolean own = tagged && !insideTaggedContent();
        if (own) {
            addBDC(StructElem.P, language, null, null);
        }
        beginActualText(text, language);
        placeGlyphs(font, font.size, glyphs, positions);
        endActualText();
        if (own) {
            addEMC();
        }
    }

    // Checks the font, the glyphs and their positions for drawGlyphs, and
    // reads the font's outlines the first time; false, the document failed,
    // when they cannot be drawn.
    boolean glyphsDrawable(Font font, int[] glyphs, float[] positions) {
        if (font == null || glyphs == null || positions == null) {
            pdf.fail(new IllegalArgumentException("drawGlyphs needs a font, glyphs and their positions."));
            return false;
        }
        if (font.pdf != null && font.pdf != pdf) {
            pdf.fail(new IllegalArgumentException("The font belongs to another PDF."));
            return false;
        }
        if (font.isCoreFont || font.isCJK || font.program == null) {
            pdf.fail(new IllegalArgumentException(
                    "drawGlyphs needs a font loaded from the font file the glyphs were shaped with."));
            return false;
        }
        if (positions.length != 2 * glyphs.length) {
            pdf.fail(new IllegalArgumentException("drawGlyphs needs an x and a y for each glyph."));
            return false;
        }
        for (float v : positions) {
            if (!(Math.abs(v) <= 1e6)) {    // NaN too
                pdf.fail(new IllegalArgumentException(
                        "drawGlyphs needs positions between -1,000,000 and 1,000,000 points."));
                return false;
            }
        }
        // The size times the glyphs' matrix is written with 7 decimals
        if (!(font.size > 0f && font.size <= 10000f)) {    // NaN too
            pdf.fail(new IllegalArgumentException(
                    "drawGlyphs needs a font size of more than 0 and at most 10,000 points."));
            return false;
        }
        Subset.Program program = font.program;
        try {
            program.outlines();
        } catch (IllegalArgumentException e) {
            pdf.fail(e);
            return false;
        }
        for (int gid : glyphs) {
            if (gid < 0 || gid >= program.outline.count()) {
                pdf.fail(new IllegalArgumentException("The font has no glyph number " + gid + "."));
                return false;
            }
        }
        return true;
    }

    // In any document but inside an artifact, begins the marked content of
    // glyphs drawn as outlines, with the text they stand for, and its
    // language, as its actual text (ISO 32000-1, 14.9.4); endActualText ends
    // it.
    void beginActualText(String text, String language) {
        // In any document, tagged or not: marked content of its own needs no
        // structure, and gives the outlines their text
        if (artifactDepth != 0) {
            return;
        }
        append("/Span <<");
        if (language != null && !language.isEmpty()) {
            append("/Lang <");
            append(Util.toHexString(Util.utf8(language)));
            append("> ");
        }
        append("/ActualText <");
        append(toUTF16Hex(text));
        append(">>> BDC\n");
    }

    void endActualText() {
        if (artifactDepth == 0) {
            append("EMC\n");
        }
    }

    // Draws the glyphs, checked by glyphsDrawable, at the size, each as the
    // stamp of its outline, made the first time the glyph is drawn.
    void placeGlyphs(Font font, float size, int[] glyphs, float[] positions) throws IOException {
        font.drawnAsOutlines = true;
        Subset.Program program = font.program;
        GlyphOutline outline = program.outline;
        for (int k = 0; k < glyphs.length; k++) {
            int gid = glyphs[k];
            // The glyph's stamp, made the first time it is drawn; null for
            // a glyph of no outline, as the space
            if (!program.glyphStamps.containsKey(gid)) {
                GlyphOutline.Path path = outlineOf(outline, gid);
                program.glyphStamps.put(gid, path.operators.isEmpty() ? null : Stamp.ofGlyph(pdf, path));
            }
            Stamp stamp = program.glyphStamps.get(gid);
            if (stamp != null) {
                stamp.placeGlyph(this, glyphMatrix(outline.matrixOf(gid), size,
                        positions[2 * k], height - positions[2 * k + 1]));
            }
        }
    }

    // The outline of the glyph; one that cannot be read fails the document.
    private GlyphOutline.Path outlineOf(GlyphOutline outline, int gid) {
        try {
            return outline.outline(gid);
        } catch (IllegalArgumentException e) {
            pdf.fail(e);
            throw e;
        }
    }

    // The matrix that draws the units of a glyph at its place: its matrix to
    // the em, times the size, moved to x and y, in the coordinates of PDF.
    static String glyphMatrix(double[] m, float size, float x, float y) {
        return GlyphOutline.decimals(m[0] * size, 7) + " "
                + GlyphOutline.decimals(m[1] * size, 7) + " "
                + GlyphOutline.decimals(m[2] * size, 7) + " "
                + GlyphOutline.decimals(m[3] * size, 7) + " "
                + GlyphOutline.decimals(m[4] * size + x, 2) + " "
                + GlyphOutline.decimals(m[5] * size + y, 2);
    }

    // Whether what is drawn now is inside real content of a tagged document:
    // marked content an addBDC began and addEMC has not ended, with no
    // artifact around it, like a paragraph whose letters are drawn as stamps.
    boolean insideTaggedContent() {
        return pdf.isTagged() && markedContentDepth > 0 && artifactDepth == 0;
    }

    // Begins the marked content of a shape, like a line or an arc: a
    // paragraph when it is given an alternate description or an actual text,
    // which a screen reader reads, and otherwise an artifact, the decoration
    // it is.
    void addShapeBDC(String language, String actualText, String altDescription) {
        if (Util.isEmpty(altDescription) && Util.isEmpty(actualText)) {
            addArtifactBMC();
        } else {
            addBDC(StructElem.P, language, actualText, altDescription);
        }
    }

    /**
     * Ends the current marked content, when the document is tagged: PDF/UA, or a PDF/A of level A.
     */
    public void addEMC() {
        if (markedContentDepth == 0) {
            pdf.fail(new IllegalStateException("addEMC was called without a matching addBDC or addArtifactBMC."));
        }
        if (artifactDepth == 0 || artifactDepth == markedContentDepth) {
            artifactDepth = 0;
            // The figure ends here, and a bounding box set after it is not its own
            figure = null;
            if (pdf.isTagged()) {
                append("EMC\n");
            }
        }
        markedContentDepth--;
    }

    // Notes a heading of a tagged document, H1 to H6, with its text and the
    // top of its text at x, for the bookmarks that the document has when it
    // has none of its own. The top is moved with the containers the heading is
    // drawn in. A heading inside an artifact, like a running header, is not
    // noted, nor anything that is not a heading.
    void noteHeading(StructElem structure, String text, float x, float top) {
        int level = Heading.levelOf(structure);
        if (level == 0 || !pdf.isTagged() || artifactDepth != 0 || text == null) {
            return;
        }
        String title = Util.joinFields(text);
        if (title.isEmpty()) {
            return;
        }
        pdf.headings.add(new Heading(level, title, this, transformed(x, top)[1]));
    }

    // Begins the marked content of a check box or a radio button: a P in the
    // Link of its uri when it has one, returned; a shape when it has no label,
    // as a box or a button with no label, nor a description, has nothing to
    // read; or else a P. It returns null but for a link.
    StructElement addControlBDC(
            String uri,
            String label,
            String language,
            String actualText,
            String altDescription) {
        if (!Util.isEmpty(uri)) {
            return addLinkBDC(StructElem.P, language, actualText, altDescription);
        } else if (Util.isEmpty(label)) {
            addShapeBDC(language, actualText, altDescription);
        } else {
            addBDC(StructElem.P, language, actualText, altDescription);
        }
        return null;
    }

    // Begins the marked content of a text that is a link, and returns the Link
    // element its annotation joins, as PDF/UA asks: the Link holds the text
    // and the annotation both, so that a screen reader reads the text as the
    // link. The Link is a kid of the element of the text, structure, which it
    // makes, like the P of a text line, or it is among the words of a
    // paragraph drawn word by word. It returns null, and begins the marked
    // content as addBDC does, in a document that is not tagged or inside an
    // artifact or a figure, where the link stays an element of its own.
    StructElement addLinkBDC(
            StructElem structure,
            String language,
            String actualText,
            String altDescription) {
        if (!pdf.isTagged() || artifactDepth != 0 || structure == StructElem.ARTIFACT) {
            addBDC(structure, language, actualText, altDescription, null);
            return null;
        }
        markedContentDepth++;
        StructElement link = new StructElement();
        link.structure = StructElem.LINK.type;
        link.mcid = this.mcid;
        link.language = language;
        if (mcidParent != null) {
            // A word of a paragraph: the Link takes its place among the words
            StructElement parent = mcidParent;
            link.altDescription = altDescription;
            addStructure(link, parent);
            parent.mcids.add(-link.objNumber);
        } else if (structure == StructElem.LINK) {
            link.actualText = actualText;
            link.altDescription = altDescription;
            addStructure(link, structParent);
        } else {
            StructElement element = addStructElement(structParent, structure, null);
            element.language = language;
            element.actualText = actualText;
            element.altDescription = altDescription;
            addStructure(link, element);
        }
        append("/Link <</MCID ");
        append(mcid++);
        append(">>\n");
        append("BDC\n");
        return link;
    }

    // Begins the Link element of content that is a link and is drawn as
    // elements of its own, like the Figure of an image, which become its
    // kids; endLink ends it. Returns the Link, which the annotation of the
    // link joins, or null in a document that is not tagged or inside an
    // artifact or a figure.
    StructElement beginLink() {
        StructElement link = addStructElement(structParent, StructElem.LINK, null);
        if (link != null) {
            amongTheWords(link);
            structElementStack.add(structParent);
            structParent = link;
        }
        return link;
    }

    // Returns whether what is drawn now is tagged: the document is tagged, and
    // it is not inside an artifact or a figure.
    boolean tagsContent() {
        return pdf.isTagged() && artifactDepth == 0;
    }

    // Ends the Link that beginLink began, if it began one.
    void endLink(StructElement link) {
        if (link != null) {
            endStructElement();
        }
    }

    // Adds a structure element that groups the elements added after it, like
    // a table row, as a kid of the parent, or of the Document element when the
    // parent is null. Returns null when the document is not tagged or the
    // content drawn is an artifact.
    StructElement addStructElement(
            StructElement parent, StructElem structure, String attributes) {
        return addStructElement(parent, structure, attributes, false);
    }

    /**
     * Begins a structure element of a tagged document, PDF/UA or a PDF/A of level A, that what is drawn until
     * endStructElement becomes the kids of, like the L of a list whose items
     * are drawn one at a time. The calls nest, and every one needs its
     * endStructElement. In a document that is not tagged both do nothing.
     *
     * @param structure the structure element type.
     */
    public void beginStructElement(StructElem structure) {
        beginStructElement(structure, null);
    }

    // beginStructElement, the element with attributes, as a list's
    // /ListNumbering.
    void beginStructElement(StructElem structure, String attributes) {
        StructElement element = addStructElement(structParent, structure, attributes);
        structElementStack.add(structParent);
        if (element != null) {
            structParent = element;
        }
    }

    /** Ends the structure element that beginStructElement began. */
    public void endStructElement() {
        if (structElementStack.isEmpty()) {
            pdf.fail(new IllegalStateException(
                    "endStructElement was called without a matching beginStructElement."));
            return;
        }
        structParent = structElementStack.remove(structElementStack.size() - 1);
    }

    // Adds a structure element that groups its kids. An open element is one a
    // drawable goes on adding to after the page it was made on is written,
    // like the Table of a table that runs over pages.
    StructElement addStructElement(
            StructElement parent, StructElem structure, String attributes, boolean open) {
        if (!pdf.isTagged() || artifactDepth != 0) {
            return null;
        }
        StructElement element = new StructElement();
        element.structure = structure.type;
        element.mcid = -1;
        element.attributes = attributes;
        element.open = open;
        addStructure(element, parent);
        return element;
    }

    // Gives the element its object number, which its parent and its kids refer
    // to before it is written, and adds it to its parent and to the page.
    private void addStructure(StructElement element, StructElement parent) {
        // An artifact is marked content outside the structure, which PDF/UA
        // does not allow an element of the structure to be.
        if (StructElem.ARTIFACT.type.equals(element.structure)) {
            pdf.fail(new IllegalStateException("An artifact is not a structure element: "
                    + "draw it between addArtifactBMC and addEMC."));
        }
        pdf.reserveStructTreeNumbers();
        element.objNumber = pdf.reserveObjNumber();
        element.pageObjNumber = this.objNumber;
        element.parent = parent;
        if (parent != null) {
            parent.addKidObjNumber(element.objNumber);
        }
        this.structures.add(element);
    }

    void addAnnotation(Annotation annotation) {
        // The element of an annotation of a tagged document is written with
        // its page, and a page that was written has no place for it.
        if (pdf.isTagged() && buf instanceof WrittenContent) {
            pdf.fail(new IllegalStateException("The page was already written to the PDF: "
                    + "draw on a page before creating the next page or completing the PDF."));
        }
        // PDF/A-1 has the annotations of PDF 1.4 alone, and the polygon came with
        // PDF 1.5 (ISO 19005-1, 6.5.2): veraPDF refused the document.
        if (annotation.annotationType.equals(Annotation.Polygon) && pdf.isPDFA1()) {
            pdf.fail(new IllegalStateException("A document of " + pdf.compliance
                    + " cannot have a polygon annotation: PDF/A-1 has none; PDF/A-2 and PDF/A-3 have it."));
        }
        transformAnnotation(annotation);
        if (annotation.hitSize > 0f) {
            float[] across = hitSpan(annotation.x1, annotation.x2, annotation.hitSize, this.width);
            float[] down = hitSpan(annotation.y1, annotation.y2, annotation.hitSize, this.height);
            annotation.x1 = across[0];
            annotation.x2 = across[1];
            annotation.y1 = down[0];
            annotation.y2 = down[1];
        }
        annotation.y1 = this.height - annotation.y1;
        annotation.y2 = this.height - annotation.y2;
        annots.add(annotation);
        if (pdf.isTagged()) {
            // A link joins the Link element of the content it is drawn on,
            // which its text stands for; its own description stays in its
            // Contents.
            if (annotation.linkElement != null) {
                annotation.linkElement.annotation = annotation;
                return;
            }
            StructElement element = new StructElement();
            element.mcid = -1;  // It stands for the annotation, not for marked content
            // PDF/UA puts a link in a Link element, and any other annotation in an Annot element.
            element.structure = annotation.annotationType.equals(Annotation.Link) ?
                    StructElem.LINK.type : StructElem.ANNOT.type;
            element.language = annotation.language;
            element.actualText = annotation.actualText;
            element.altDescription = annotation.altDescription;
            // An annotation that is not a link, a note, a shape or a file, is
            // described by what it says, or by its title, as a viewer shows them:
            // its element has no text of its own, which PAC would read as text of
            // only whitespace
            String contents = annotation.contents;
            String title = annotation.title;
            FileAttachment file = annotation.fileAttachment;
            if (file != null) {
                contents = file.contents;
                title = file.title;
            }
            if (element.altDescription == null || element.altDescription.isEmpty()) {
                element.altDescription = contents;
            }
            if (element.altDescription == null || element.altDescription.isEmpty()) {
                element.altDescription = title;
            }
            // An annotation stands for what it says, which only the one who
            // draws it can say, as a figure does. A no-break space says
            // nothing, as in the other ports (review of 17 October 2026).
            if (element.altDescription == null || Util.trimSpace(element.altDescription).isEmpty()) {
                pdf.fail(new IllegalStateException("An annotation of a tagged document, PDF/UA or PDF/A of level A, "
                        + "needs contents, a title or an alternative description."));
            }
            element.annotation = annotation;
            addStructure(element, structParent);
        }
    }

    private void beginTransform(
            float x, float y, float xScale, float yScale) {
        saveGraphicsState();

        appendPrecise(xScale);
        append(" 0 0 ");
        appendPrecise(yScale);
        append(' ');
        append(x);
        append(' ');
        append(y);
        append(" cm\n");
    }

    private void endTransform() {
        restoreGraphicsState();
    }

    /**
     * Draws the content stream scaled and placed at the specified location.
     *
     * @param content the content stream.
     * @param h the height of the graphics object in points.
     * @param x the x coordinate of the top left corner.
     * @param y the y coordinate of the top left corner.
     * @param xScale the horizontal scaling factor.
     * @param yScale the vertical scaling factor.
     * @throws Exception if an input or output exception occurred.
     */
    public void drawContents(
            byte[] content,
            float h,    // The height of the graphics object in points.
            float x,
            float y,
            float xScale,
            float yScale) throws Exception {
        beginTransform(x, (this.height - yScale * h) - y, xScale, yScale);
        append(content);
        append(Token.NEWLINE);      // The content can end with an operator, like ET.
        endTransform();
    }

    /**
     * Draws the string one character at a time, moving each character dx points to the right.
     *
     * @param font the font.
     * @param fontSize the font size.
     * @param str the string to be drawn.
     * @param x the x coordinate.
     * @param y the y coordinate.
     * @param dx the distance between the characters.
     */
    public void drawString(
            Font font, float fontSize, String str, float x, float y, float dx) {
        float x1 = x;
        for (int i = 0; i < str.length(); ) {
            int count = Character.charCount(str.codePointAt(i));
            drawString(font, fontSize, str.substring(i, i + count), x1, y);
            x1 += dx;
            i += count;
        }
    }

    /**
     * Draws the text as a light grey watermark diagonally across the page.
     *
     * @param font the font.
     * @param text the watermark text.
     * @throws Exception if an input or output exception occurred.
     */
    public void addWatermark(
            Font font, String text) throws Exception {
        float hypotenuse = (float)
                Math.sqrt(this.height * this.height + this.width * this.width);
        float stringWidth = font.stringWidth(text);
        float offset = (hypotenuse - stringWidth) / 2f;
        double angle = Math.atan(this.height / this.width);
        TextLine watermark = new TextLine(font);
        watermark.setTextColor(Color.lightgrey);
        watermark.setText(text);
        watermark.setLocation(
                (float) (offset * Math.cos(angle)),
                (this.height - (float) (offset * Math.sin(angle))));
        watermark.setTextRotation(-(int) (angle * (180.0 / Math.PI)));
        // A watermark is no part of the content, which a screen reader skips.
        addArtifactBDC("/Type /Pagination /Subtype /Watermark");
        watermark.drawOn(this);
        addEMC();
    }

    /**
     * Rotates this page clockwise when it is displayed, as every rotation in
     * PDFjet turns and as /Rotate does. Other angles are ignored.
     *
     * @param degrees the angle: 0, 90, 180 or 270.
     * @return this Page object.
     */
    public Page setRotation(int degrees) {
        if (degrees == 0 || degrees == 90 || degrees == 180 || degrees == 270) {
            this.rotateDegrees = degrees;
        }
        return this;
    }

    /**
     * Flips the y axis, so the origin is the top left corner of the page and y grows downward.
     */
    public void invertYAxis() {
        append("1 0 0 -1 0 ");
        append(this.height);
        append(" cm\n");
    }

    /**
     * Concatenates a transformation matrix to the current one. Save the graphics
     * state before and restore it after. The page height is divided by the
     * vertical scale.
     *
     * @param values the scale x, skew x, translate x, skew y, scale y and translate y
     *        at the MSCALE_X to MTRANS_Y indices, the first six values of an Android
     *        Matrix.getValues() array.
     */
    public void transform(float[] values) {
        if (values.length < 6) {
            pdf.fail(new IllegalArgumentException(TRANSFORM_COUNT));
        }
        float scalex = values[MSCALE_X];
        float scaley = values[MSCALE_Y];
        float transx = values[MTRANS_X];
        float transy = values[MTRANS_Y];

        appendPrecise(scalex);
        append(Token.SPACE);
        appendPrecise(values[MSKEW_X]);
        append(Token.SPACE);
        appendPrecise(values[MSKEW_Y]);
        append(Token.SPACE);
        appendPrecise(scaley);
        append(Token.SPACE);

        if (Math.asin(values[MSKEW_Y]) != 0f) {
            transx -= values[MSKEW_Y] * height / scaley;
        }

        append(transx);
        append(Token.SPACE);
        append(-transy);
        append(" cm\n");

        // The y coordinates are computed from the page height, so it is scaled too.
        height = height / scaley;
    }

    /**
     * Draws the text line centered at the top of the page.
     *
     * @param textLine the text line.
     * @return the x and y coordinates of the bottom right corner of the header.
     * @throws Exception if an input or output exception occurred.
     */
    public float[] addHeader(TextLine textLine) throws Exception {
        return addHeader(textLine, 1.5f*textLine.font.getAscent(textLine.fontSize));
    }

    /**
     * Draws the text line centered at the top of the page.
     *
     * @param textLine the text line.
     * @param offset the distance from the top of the page to the baseline.
     * @return the x and y coordinates of the bottom right corner of the header.
     * @throws Exception if an input or output exception occurred.
     */
    public float[] addHeader(TextLine textLine, float offset) throws Exception {
        textLine.setLocation((getWidth() - textLine.getWidth())/2, offset);
        // A running header is no part of the content, which a screen reader skips.
        addArtifactBDC("/Type /Pagination /Subtype /Header");
        float[] xy = textLine.drawOn(this);
        addEMC();
        xy[1] += textLine.font.getDescent(textLine.fontSize);
        return xy;
    }

    /**
     * Draws the text line centered at the bottom of the page.
     *
     * @param textLine the text line.
     * @return the x and y coordinates of the bottom right corner of the footer.
     * @throws Exception if an input or output exception occurred.
     */
    public float[] addFooter(TextLine textLine) throws Exception {
        if (textLine == null) {
            pdf.fail(new IllegalArgumentException(
                    "addFooter needs a TextLine, such as new TextLine(font, \"Page 1 of 3\"): "
                    + "to have no footer, do not call it."));
        }
        return addFooter(textLine, textLine.font.getAscent(textLine.fontSize));
    }

    /**
     * Draws the text line centered at the bottom of the page.
     *
     * @param textLine the text line.
     * @param offset the distance from the bottom of the page to the baseline.
     * @return the x and y coordinates of the bottom right corner of the footer.
     * @throws Exception if an input or output exception occurred.
     */
    public float[] addFooter(TextLine textLine, float offset) throws Exception {
        if (textLine == null) {
            pdf.fail(new IllegalArgumentException(
                    "addFooter needs a TextLine, such as new TextLine(font, \"Page 1 of 3\"): "
                    + "to have no footer, do not call it."));
        }
        textLine.setLocation((getWidth() - textLine.getWidth())/2, getHeight() - offset);
        // A running footer, like a page number, is no part of the content,
        // which a screen reader skips.
        addArtifactBDC("/Type /Pagination /Subtype /Footer");
        float[] xy = textLine.drawOn(this);
        addEMC();
        return xy;
    }

    /**
     * Sets the text location.
     *
     * @param x the x coordinate of new text location.
     * @param y the y coordinate of new text location.
     */
    private void setTextLocation(float x, float y) {
        append(x);
        append(Token.SPACE);
        append(height - y);
        append(" Td\n");
    }

    /**
     * Draws a string at the correct location.
     * @param font the font.
     * @param str the string.
     * @param x the x coordinate.
     * @param y the y coordinate.
     */
    protected void drawTextLine(Font font, String str, float x, float y) {
        append("BT\n");
        setTextLocation(x, y);
        setTextFont(font, font.size);
        showText(font, str);
        append("ET\n");
    }

    // Returns the span lo to hi of an annotation at least size long around its
    // center, and moved inside 0 to limit, not cut, as long as it fits.
    private static float[] hitSpan(float lo, float hi, float size, float limit) {
        if (hi - lo < size) {
            float center = (lo + hi) / 2f;
            lo = center - size / 2f;
            hi = lo + size;
        }
        if (hi > limit) {
            lo -= hi - limit;
            hi = limit;
        }
        if (lo < 0f) {
            hi = Math.min(hi - lo, limit);
            lo = 0f;
        }
        return new float[] {lo, hi};
    }

    // Returns where the point x, y of what is drawn is on the page, after the
    // transform of the containers it is drawn in.
    float[] transformed(float x, float y) {
        float[] t = transform;
        if (t == null) {
            return new float[] {x, y};
        }
        return new float[] {t[0]*x + t[2]*y + t[4], t[1]*x + t[3]*y + t[5]};
    }

    // Returns the box, left, top, right and bottom, that holds the rectangle
    // between the corners x1, y1 and x2, y2 after the transform of the
    // containers it is drawn in, which can turn it.
    float[] transformedBox(float x1, float y1, float x2, float y2) {
        if (transform == null) {
            return new float[] {
                    Math.min(x1, x2), Math.min(y1, y2), Math.max(x1, x2), Math.max(y1, y2)};
        }
        float[] a = transformed(x1, y1);
        float[] b = transformed(x2, y1);
        float[] c = transformed(x2, y2);
        float[] d = transformed(x1, y2);
        return new float[] {
                Math.min(Math.min(a[0], b[0]), Math.min(c[0], d[0])),
                Math.min(Math.min(a[1], b[1]), Math.min(c[1], d[1])),
                Math.max(Math.max(a[0], b[0]), Math.max(c[0], d[0])),
                Math.max(Math.max(a[1], b[1]), Math.max(c[1], d[1]))};
    }

    // Concatenates the transform of a container, in the order of transformed,
    // to that of the containers it is in, and returns the transform that
    // popTransform puts back after the container is drawn.
    float[] pushTransform(float[] m) {
        float[] saved = transform;
        float[] t = saved;
        if (t != null) {
            m = new float[] {
                    t[0]*m[0] + t[2]*m[1],
                    t[1]*m[0] + t[3]*m[1],
                    t[0]*m[2] + t[2]*m[3],
                    t[1]*m[2] + t[3]*m[3],
                    t[0]*m[4] + t[2]*m[5] + t[4],
                    t[1]*m[4] + t[3]*m[5] + t[5]};
        }
        transform = m;
        return saved;
    }

    // Puts back the transform that pushTransform returned.
    void popTransform(float[] saved) {
        transform = saved;
    }

    // Moves the rectangle of an annotation drawn in a container, and the
    // vertices of a polygon, with the container, as its drawing is moved. The
    // rectangle of a turned annotation is the box that holds it.
    private void transformAnnotation(Annotation annotation) {
        if (transform == null) {
            return;
        }
        if (Annotation.Polygon.equals(annotation.annotationType)
                && annotation.vertices != null && annotation.vertices.length >= 2) {
            // The vertices are relative to the first corner, and each is turned with it
            float[] p0 = transformed(annotation.x1, annotation.y1);
            float[] vertices = new float[annotation.vertices.length & ~1];
            for (int i = 0; i + 1 < annotation.vertices.length; i += 2) {
                float[] p = transformed(
                        annotation.x1 + annotation.vertices[i], annotation.y1 + annotation.vertices[i + 1]);
                vertices[i] = p[0] - p0[0];
                vertices[i + 1] = p[1] - p0[1];
            }
            annotation.vertices = vertices;
            float[] p2 = transformed(annotation.x2, annotation.y2);
            annotation.x2 = p2[0];
            annotation.y2 = p2[1];
            annotation.x1 = p0[0];
            annotation.y1 = p0[1];
            return;
        }
        float[] box = transformedBox(annotation.x1, annotation.y1, annotation.x2, annotation.y2);
        annotation.x1 = box[0];
        annotation.y1 = box[1];
        annotation.x2 = box[2];
        annotation.y2 = box[3];
    }

    void rotateAroundCenter(float centerX, float centerY, float degrees) {
        append("1 0 0 1 ");
        append(centerX);
        append(" ");
        append(centerY);
        append(" cm\n");

        double radians = degrees * Math.PI / 180;
        appendRotation((float) Math.cos(radians), (float) Math.sin(radians));

        append("1 0 0 1 ");
        append(-centerX);
        append(" ");
        append(-centerY);
        append(" cm\n");
    }

    /**
     * Draws lines of text, one below the other, highlighting the specified words.
     * The characters the font has no glyph for are drawn in the fallback font.
     *
     * @param font the font.
     * @param fallbackFont the fallback font, or null.
     * @param fontSize the font size.
     * @param fallbackFontSize the font size of the fallback font.
     * @param textLines the lines of text.
     * @param x the x coordinate.
     * @param y the y coordinate of the first line.
     * @param leading the distance between the lines.
     * @param color the text color as an RGB array.
     * @param highlightColors the words to highlight and their colors.
     * @param language the language of the text, or null.
     */
    // Draws the shaped line as drawShapedLine does, turned by the degrees,
    // clockwise, around its start at x on the baseline, as a TextLine's text
    // is turned. Returns false if the document failed.
    boolean drawTurnedShapedLine(ShapedText shaped, float x, float baseline, String language, int degrees)
            throws IOException {
        if (degrees % 360 == 0) {
            return drawShapedLine(shaped, x, baseline, language);
        }
        saveGraphicsState();
        rotateAroundCenter(x, height - baseline, -degrees);
        boolean drawn = drawShapedLine(shaped, x, baseline, language);
        restoreGraphicsState();
        return drawn;
    }

    // Draws the shaped line, its left at x and its baseline at baseline, in
    // the language: the glyphs of each font, one run at a time, tagged with
    // the line's text for screen readers and the copying of text. Returns
    // false if the document failed.
    boolean drawShapedLine(ShapedText shaped, float x, float baseline, String language) throws IOException {
        ShapedLine line = shaped.line;
        int[] fontOf = line.getFontIndexes();
        int[] glyphs = line.getGlyphs();
        float[] positions = line.getPositions();
        if (glyphs.length == 0) {
            return true;
        }
        beginActualText(shaped.text, language);
        int from = 0;
        while (from < glyphs.length) {
            int to = from;
            while (to < glyphs.length && fontOf[to] == fontOf[from]) {
                to++;
            }
            int index = fontOf[from];
            if (index >= 0 && index < shaped.fonts.length) {
                int[] run = new int[to - from];
                float[] places = new float[2 * run.length];
                for (int i = from; i < to; i++) {
                    run[i - from] = glyphs[i];
                    places[2 * (i - from)] = x + positions[2 * i];
                    places[2 * (i - from) + 1] = baseline + positions[2 * i + 1];
                }
                if (!glyphsDrawable(shaped.fonts[index], run, places)) {
                    return false;
                }
                placeGlyphs(shaped.fonts[index], shaped.size, run, places);
            }
            from = to;
        }
        endActualText();
        return true;
    }

    protected void drawTextBlock(
            Font font,
            Font fallbackFont,
            float fontSize,
            float fallbackFontSize,
            TextLine[] textLines,
            float x,
            float y,
            float leading,
            float[] color,
            Map<String, Integer> highlightColors,
            String language) throws IOException {
        if (textLines == null || textLines.length == 0) {
            return;
        }
        // The fallback font is used as drawString uses it.
        boolean hasFallbackFont = fallbackFont != null && fallbackFont != font &&
                !font.isCJK && !fallbackFont.isCJK;

        // A span gives the language of the text, for screen readers and text extraction.
        boolean hasLanguage = language != null && !language.isEmpty();
        if (hasLanguage) {
            append("/Span <</Lang <");
            append(toUTF16Hex(language));
            append(">>> BDC\n");
        }
        append("BT\n");
        setBrushColor(color);
        setTextFont(font, fontSize);
        float yText = y;
        for (TextLine textLine : textLines) {
            if (textLine.shaped != null) {
                // Glyphs a shaper found, drawn as outlines, out of the text object
                append("ET\n");
                drawShapedLine(textLine.shaped, x + textLine.xOffset, yText + font.getAscent(fontSize), language);
                append("BT\n");
                yText += leading;
                continue;
            }
            append("1 0 0 1 ");
            append(x + textLine.xOffset);
            append(' ');
            append(height - (yText + font.getAscent(fontSize)));
            append(" Tm\n");
            if (hasFallbackFont) {
                drawTextBlockLine(font, fallbackFont, fontSize, fallbackFontSize, textLine.text, color,
                        highlightColors);
            } else if (highlightColors == null) {
                showText(font, textLine.text);
            } else {
                drawColoredString(font, textLine.text, color, highlightColors);
            }
            if (textLine.trailingSpace) {
                // The space the line was wrapped at, drawn after it: no ink, and
                // the next line is placed with its own matrix, so nothing moves.
                showText(font, Single.space);
            }
            yText += leading;
        }
        append("ET\n");
        if (hasLanguage) {
            append("EMC\n");
        }

        float yLine = y + font.getBodyHeight(fontSize);
        float yStrike = y + font.getAscent(fontSize) - font.getBodyHeight(fontSize) / 4f;
        boolean decorated = false;
        for (TextLine textLine : textLines) {
            if (textLine.underline || textLine.strikeout) {
                decorated = true;
                break;
            }
        }
        if (decorated) {
            // The lines are drawn in the color of the text and as thick as the
            // font says they are, as TextLine draws them.
            setPenWidth(font.getUnderlineThickness(fontSize));
            setPenColor(color);
        }
        for (TextLine textLine : textLines) {
            if (textLine.underline || textLine.strikeout) {
                float width = textLine.shaped != null ? textLine.shaped.line.getWidth() : hasFallbackFont ?
                        font.stringWidth(fallbackFont, fontSize, fallbackFontSize, textLine.text) :
                        font.stringWidth(fontSize, textLine.text);
                if (textLine.underline) {
                    moveTo(x + textLine.xOffset, yLine);
                    lineTo(x + textLine.xOffset + width, yLine);
                    strokePath();
                }
                if (textLine.strikeout) {
                    moveTo(x + textLine.xOffset, yStrike);
                    lineTo(x + textLine.xOffset + width, yStrike);
                    strokePath();
                }
            }
            yLine += leading;
            yStrike += leading;
        }
    }

    // Draws a line of a text block at the text position, with the characters the
    // font has no glyph for in the fallback font, as drawString draws them.
    private void drawTextBlockLine(
            Font font,
            Font fallbackFont,
            float fontSize,
            float fallbackFontSize,
            String str,
            float[] color,
            Map<String, Integer> highlightColors) {
        Font activeFont = font;
        int start = 0;
        for (int i = 0; i < str.length(); i += Character.charCount(str.codePointAt(i))) {
            Font charFont = Font.fontOf(font, fallbackFont, activeFont, str, i);
            if (charFont != activeFont) {
                drawTextBlockRun(activeFont, str.substring(start, i), color, highlightColors);
                start = i;
                activeFont = charFont;
                setTextFont(activeFont, (activeFont == font) ? fontSize : fallbackFontSize);
            }
        }
        drawTextBlockRun(activeFont, str.substring(start), color, highlightColors);
        if (activeFont != font) {
            setTextFont(font, fontSize);    // The next line starts in the font
        }
    }

    // Draws the string at the text position in the font set last.
    private void drawTextBlockRun(
            Font font, String str, float[] color, Map<String, Integer> highlightColors) {
        if (str.isEmpty()) {
            return;
        }
        if (highlightColors != null) {
            drawColoredString(font, str, color, highlightColors);
        } else if (font.isCoreFont) {
            append("[<");
            drawASCIIString(font, str);
            append(">] TJ\n");
        } else {
            append("<");
            drawUnicodeString(font, str);
            append("> Tj\n");
        }
    }

    /**
     * Returns the string as a PDF text string, in UTF-16BE with a byte order
     * mark, written in hexadecimal.
     */
    static String toUTF16Hex(String str) {
        final String digits = "0123456789ABCDEF";
        StringBuilder sb = new StringBuilder("FEFF");
        for (int i = 0; i < str.length(); i++) {
            char ch = str.charAt(i);
            sb.append(digits.charAt((ch >> 12) & 0xF));
            sb.append(digits.charAt((ch >> 8) & 0xF));
            sb.append(digits.charAt((ch >> 4) & 0xF));
            sb.append(digits.charAt(ch & 0xF));
        }
        return sb.toString();
    }

    // A resource of the PDF that a page that was read, or a form, draws with. It goes in the
    // category of the resources of the page, like /ExtGState, under the name: the
    // value, or a reference to the object of the PDF with the number.
    static final class ReadResource {
        final String category;
        final String name;
        final List<String> value;
        final int number;
        // A fade, a stamp, a group, or a form or a picture of an SVG image, whose objects
        // complete adds to the objects, or a font a form draws text in
        final Object source;

        ReadResource(String category, String name, List<String> value, int number, Object source) {
            this.category = category;
            this.name = name;
            this.value = value;
            this.number = number;
            this.source = source;
        }
    }

    // The fade of a gradient of an SVG image drawn on pages that were read. Its
    // transparency group and its graphics state are added to the objects at
    // complete, after those of the PDF that was read, which keep their numbers:
    // written when it was drawn, the objects could no longer be added.
    static final class ReadSoftMask {
        final int n; // The number of its name, past those the page holds
        final String bbox;
        final String content;
        final String shading;
        // The group of a mask of an SVG image, in place of the content and the
        // shading, whose alpha is the mask or else its luminosity
        final PageForm form;
        final boolean alpha;
        PDFobj state; // The graphics state, once it is added to the objects

        ReadSoftMask(int n, String bbox, String content, String shading) {
            this.n = n;
            this.bbox = bbox;
            this.content = content;
            this.shading = shading;
            this.form = null;
            this.alpha = false;
        }

        ReadSoftMask(int n, PageForm form, boolean alpha) {
            this.n = n;
            this.bbox = null;
            this.content = null;
            this.shading = null;
            this.form = form;
            this.alpha = alpha;
        }
    }
}   // End of Page.java
