/*
 * Stamp.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.IO;
using System.Text;
using System.Collections.Generic;
using System.Globalization;

namespace PDFjet.NET {
/// <summary>
/// Content that is drawn once with the path and text methods of this class,
/// written to the document as a PDF form XObject by Complete, and placed on
/// pages with DrawOn, at a location, a rotation and a scale, as a Container
/// is. On a page read from an existing PDF it is added to the objects of that
/// PDF by Page.Complete, once for the pages of the same objects, so that
/// AddObjects can still add them.
///
/// What a stamp is good at: the content is in the file once, and each
/// placement is the q, the transform and the Do that name it -- 83 bytes for a
/// 200 by 50 point box with two lines of text, against the 367 a Container
/// writes into every page for the same drawing. From the fourth page on the
/// stamp is the smaller of the two: over 100 pages it saves 12,855 bytes of a
/// 104,530 byte file, and over 500 pages 66,052 of 275,553. The whole stamp is
/// one structure element in a PDF/UA document, with the alternate description,
/// the language and the actual text it is given, which is what a logo or a
/// watermark wants. A stamp given neither is an artifact, decoration; but
/// drawn between the AddBDC and the AddEMC of real content, such as a
/// paragraph whose letters are stamps, each drawn once and placed wherever it
/// appears, it is part of that content, read as its actual text.
///
/// What it costs: a stamp draws with the methods of this class -- MoveTo,
/// LineTo, CurveTo, DrawRect, FillRect and DrawText -- and holds no
/// drawable of its own, so it has no images, no annotations, no tables and no
/// barcodes. Its text needs a font that is embedded in the document: a core
/// font and a CJK font are refused, since a stamp has no map from their
/// characters to their glyphs. It has to be completed before it is drawn, and
/// completed once. On fewer than four pages it is the larger of the two, since
/// its XObject costs about 300 bytes of its own.
///
/// Use a Container instead to group drawable elements -- Rect, TextLine,
/// Image, Table, a chart, a barcode, an annotation -- that are moved, rotated
/// and scaled together, and to lay a group out once for one page. A container
/// can hold a stamp, so a header written once can be placed inside a group
/// that is rotated with the rest of it.
///
/// Please see Example_31.
/// </summary>
public class Stamp : IDrawable {
    internal int objNumber;

    private PDF pdf;
    private float x;
    private float y;
    private float width;
    private float height;
    private bool drawn;         // Whether its content is drawn, at the height it had
    private float rotateDegrees = 0f;
    private float scaleX = 1f;
    private float scaleY = 1f;
    private MemoryStream buf = new MemoryStream();
    private List<Font> fonts = new List<Font>();
    private String language = null;
    private String actualText = null;
    private String altDescription = null;
    private bool completed = false;
    // A glyph's stamp: its box and its content, compressed
    private String glyphBBox = null;
    private byte[] glyphContent = null;
    // On pages that were read: the number of its name, past those a page
    // holds, and its copy in the objects of the last of them it was added to
    private int readNumber = 0;
    private PDFobj readCopy = null;

    /// <summary>Creates a stamp for the specified document.</summary>
    public Stamp(PDF pdf) {
        this.pdf = pdf;
    }

    /// <summary>Sets the size of this stamp, before anything is drawn on it:
    /// its y runs down from its top.</summary>
    public Stamp SetSize(float width, float height) {
        if (drawn && height != this.height) {
            pdf.Fail(new InvalidOperationException(SIZE_FIRST));
        }
        this.width = width;
        this.height = height;
        return this;
    }

    // The message of a stamp drawn on before its size is set.
    internal const string SIZE_FIRST = "Set the size of the stamp before drawing on it: its y runs down from its top.";

    // Returns the y of the stamp's content of the y from its top. Drawn before
    // the stamp had a size, the content was below it, and was not seen
    // (review of 12 October 2026, F13).
    private float StampY(float y) {
        if (height == 0f) {
            pdf.Fail(new InvalidOperationException(SIZE_FIRST));
        }
        drawn = true;
        return height - y;
    }

    /// <summary>Adds a font used by the text on this stamp.</summary>
    public Stamp AddFont(Font font) {
        if (font.pdf != null && font.pdf != pdf) {
            pdf.Fail(new ArgumentException("The font belongs to another PDF."));
            return this;
        }
        font.referenced = true;
        // Fonts of one face share one object, named once
        foreach (Font f in fonts) {
            if (f.objNumber == font.objNumber) {
                return this;
            }
        }
        fonts.Add(font);
        return this;
    }

    IDrawable IDrawable.SetLocation(float x, float y) {
        return SetLocation(x, y);
    }

    /// <summary>Sets the location of the top left corner of this stamp on the page.</summary>
    public Stamp SetLocation(float x, float y) {
        this.x = x;
        this.y = y;
        return this;
    }

    /// <summary>Sets the language of this stamp, used for accessibility.</summary>
    public Stamp SetLanguage(String language) {
        this.language = language;
        return this;
    }

    /// <summary>Sets the alternate description of this stamp.</summary>
    public Stamp SetAltDescription(String altDescription) {
        this.altDescription = altDescription;
        return this;
    }

    /// <summary>Sets the actual text for this stamp.</summary>
    public Stamp SetActualText(String actualText) {
        this.actualText = actualText;
        return this;
    }

    private void Append(float value) {
        CheckNotCompleted();
        if (!FastFloat.IsWritable(value)) {
            pdf.Fail(new ArgumentException(FastFloat.NOT_WRITABLE));
        }
        byte[] bytes = FastFloat.ToByteArray(value);
        buf.Write(bytes, 0, bytes.Length);
    }

    // A character of the content, an operator such as c or a newline: without
    // this, C# converted a char to a float and wrote 99 for c and 10 for a
    // newline (the cleanup scan of 23 November 2026)
    private void Append(char c) {
        CheckNotCompleted();
        buf.WriteByte((byte) c);
    }

    private void Append(String str) {
        CheckNotCompleted();
        byte[] bytes = Encoding.UTF8.GetBytes(str);
        buf.Write(bytes, 0, bytes.Length);
    }

    // The content drawn after Complete() would be lost.
    private void CheckNotCompleted() {
        if (completed) {
            pdf.Fail(new InvalidOperationException("The stamp was already completed."));
        }
    }

    /// <summary>Sets the fill color for the content drawn after it, from an array of red, green and blue
    /// values.</summary>
    public Stamp SetFillColor(float[] rgbColor) {
        Append(rgbColor[0]);
        Append(" ");
        Append(rgbColor[1]);
        Append(" ");
        Append(rgbColor[2]);
        Append(" rg\n");
        return this;
    }

    /// <summary>Sets the fill color for the content drawn after it, as a 0xRRGGBB value. Color.transparent leaves it
    /// unchanged.</summary>
    public Stamp SetFillColor(int color) {
        if (color == Color.transparent) {
            return this;
        }
        return SetFillColor(Util.ToRGB(color));
    }

    /// <summary>Sets the stroke color for the content drawn after it, from an array of red, green and blue
    /// values.</summary>
    public Stamp SetStrokeColor(float[] rgbColor) {
        Append(rgbColor[0]);
        Append(" ");
        Append(rgbColor[1]);
        Append(" ");
        Append(rgbColor[2]);
        Append(" RG\n");
        return this;
    }

    /// <summary>Sets the stroke color for the content drawn after it, as a 0xRRGGBB value. Color.transparent leaves it
    /// unchanged.</summary>
    public Stamp SetStrokeColor(int color) {
        if (color == Color.transparent) {
            return this;
        }
        return SetStrokeColor(Util.ToRGB(color));
    }

    /// <summary>Sets the stroke width for the content drawn after it.</summary>
    public Stamp SetStrokeWidth(float width) {
        if (width < 0f) {
            pdf.Fail(new ArgumentException("The stroke width cannot be negative."));
        }
        Append(width);
        Append(" w\n");
        return this;
    }

    /// <summary>Begins a new path at the specified point.</summary>
    public Stamp MoveTo(float x, float y) {
        Append(x);
        Append(" ");
        Append(StampY(y));
        Append(" m\n");
        return this;
    }

    /// <summary>Adds a straight line from the current point to the specified point.</summary>
    public Stamp LineTo(float x, float y) {
        Append(x);
        Append(" ");
        Append(StampY(y));
        Append(" l\n");
        return this;
    }

    /// <summary>Adds a cubic Bézier curve from the current point to x3, y3, using x1, y1 and x2, y2 as control
    /// points.</summary>
    public Stamp CurveTo(
            float x1,
            float y1,
            float x2,
            float y2,
            float x3,
            float y3) {
        Append(x1);
        Append(" ");
        Append(StampY(y1));
        Append(" ");
        Append(x2);
        Append(" ");
        Append(StampY(y2));
        Append(" ");
        Append(x3);
        Append(" ");
        Append(StampY(y3));
        Append(" c\n");
        return this;
    }

    /// <summary>Strokes the current path.</summary>
    public Stamp StrokePath() {
        Append("S\n");
        return this;
    }

    /// <summary>Closes and strokes the current path.</summary>
    public Stamp ClosePath() {
        Append("s\n");
        return this;
    }

    /// <summary>Fills the current path.</summary>
    public Stamp FillPath() {
        Append("f\n");
        return this;
    }

    /// <summary>Closes, fills and strokes the current path.</summary>
    public Stamp CloseFillAndStrokePath() {
        Append("b\n");
        return this;
    }

    /// <summary>Draws the outline of a rectangle.</summary>
    public Stamp DrawRect(float x, float y, float w, float h) {
        MoveTo(x, y);
        LineTo(x + w, y);
        LineTo(x + w, y + h);
        LineTo(x, y + h);
        ClosePath();
        return this;
    }

    /// <summary>Draws a filled rectangle.</summary>
    public Stamp FillRect(float x, float y, float w, float h) {
        MoveTo(x, y);
        LineTo(x + w, y);
        LineTo(x + w, y + h);
        LineTo(x, y + h);
        FillPath();
        return this;
    }

    /// <summary>Draws text using the font, font size, location and text in the parameters.</summary>
    public Stamp DrawText(TextParameters parameters) {
        return DrawText(parameters.font, parameters.fontSize, parameters.x, parameters.y, parameters.text);
    }

    /// <summary>Draws text on this stamp with an embedded font, which the stamp adds to its fonts.</summary>
    public Stamp DrawText(Font font, float fontSize, float x, float y, String text) {
        if (font == null || text == null) {
            pdf.Fail(new ArgumentException("Stamp text needs a font and a text."));
        }
        if (font.isCoreFont || font.isCJK) {
            pdf.Fail(new ArgumentException("A stamp draws text with an embedded font, not a core or CJK font."));
        }
        AddFont(font);
        Append("BT\n");
        Append("/F");
        Append(font.objNumber);
        Append(" ");
        Append(fontSize);
        Append(" Tf\n");
        Append(x);
        Append(" ");
        Append(StampY(y));
        Append(" Td\n");
        Append("<");
        DrawText(font, text);
        Append("> Tj\n");
        Append("ET\n");
        return this;
    }

    /// <summary>
    /// Rotates this stamp around its center: clockwise for a positive angle, as
    /// every rotation in PDFjet turns, and counterclockwise for a negative angle.
    /// </summary>
    /// <param name="degrees">The rotation angle in degrees.</param>
    public Stamp SetRotation(float degrees) {
        // The rotation of the page turns counterclockwise.
        this.rotateDegrees = -degrees;
        return this;
    }

    /// <summary>Scales this stamp around its center when it is placed on a page; 1 is its size.</summary>
    public Stamp ScaleBy(float factor) {
        return ScaleBy(factor, factor);
    }

    /// <summary>Scales this stamp around its center when it is placed on a page.</summary>
    public Stamp ScaleBy(float sx, float sy) {
        this.scaleX = sx;
        this.scaleY = sy;
        return this;
    }

    /// <summary>
    /// Writes this stamp to the document as a form XObject. Call it once, after
    /// drawing the content and before DrawOn. A stamp completed before anything
    /// else is written to the document is written when it is first drawn on a
    /// page of the document, as the objects of an existing PDF can still be
    /// added then; on a page read from an existing PDF it is added to the
    /// objects of that PDF by Page.Complete, once for the pages of the same
    /// objects.
    /// </summary>
    public void Complete() {
        if (completed) {
            pdf.Fail(new InvalidOperationException("Complete() was already called on the stamp."));
        }
        completed = true;
        if (pdf.GetObjNumber() > 0) {
            Write();
        }
    }

    // Writes this stamp to the document as a form XObject.
    private void Write() {
        if (glyphContent != null) {
            WriteGlyph();
            return;
        }
        pdf.NewObj();
        pdf.Append(Token.BeginDictionary);
        pdf.Append("/Type /XObject\n");
        pdf.Append("/Subtype /Form\n");

        pdf.Append("/BBox [0 0 ");
        pdf.Append(width);
        pdf.Append(' ');
        pdf.Append(height);
        pdf.Append("]\n");

        pdf.Append("/Resources <<\n");
        if (fonts.Count > 0) {
            pdf.Append("/Font <<\n");
            foreach (Font font in fonts) {
                pdf.Append("/F");
                pdf.Append(font.objNumber);
                pdf.Append(" ");
                pdf.Append(font.objNumber);
                pdf.Append(" 0 R\n");
            }
            pdf.Append(">>\n");
        }
        pdf.Append(">>\n");
        // Encrypted as every other stream of an encrypted document, which the
        // stamp's was not: a reader decrypted its plain bytes, and the stamp
        // was lost (review of 11 October 2026, #1)
        byte[] content = pdf.Encrypted(buf.ToArray());
        pdf.AppendStreamBody(content);
        pdf.stamps.Add(this);
        objNumber = pdf.GetObjNumber();
    }

    // A stamp of the outline of a glyph, which Page.DrawGlyphs draws once and
    // places wherever the glyph is drawn: the path in the units of the font,
    // y up, filled in the color of the page it is placed on, the box of its
    // points its bounding box, its content compressed. The placement scales
    // the units to the size of the font.
    internal static Stamp OfGlyph(PDF pdf, GlyphOutline.Path path) {
        Stamp stamp = new Stamp(pdf);
        stamp.completed = true;
        stamp.width = (float) (path.xMax - path.xMin);
        stamp.height = (float) (path.yMax - path.yMin);
        stamp.glyphBBox = GlyphOutline.Decimals(Math.Floor(path.xMin), 0) + " "
                + GlyphOutline.Decimals(Math.Floor(path.yMin), 0) + " "
                + GlyphOutline.Decimals(Math.Ceiling(path.xMax), 0) + " "
                + GlyphOutline.Decimals(Math.Ceiling(path.yMax), 0);
        stamp.glyphContent = Compressor.Deflate(System.Text.Encoding.UTF8.GetBytes(path.operators + "f\n"));
        return stamp;
    }

    // Writes the stamp of a glyph to the document, when it is first placed on
    // a page of the document.
    private void WriteGlyph() {
        byte[] content = pdf.Encrypted(glyphContent);
        pdf.NewObj();
        pdf.Append("<<\n/Subtype /Form\n/BBox [");
        pdf.Append(glyphBBox);
        pdf.Append("]\n/Filter /FlateDecode\n");
        pdf.AppendStreamBody(content);
        pdf.stamps.Add(this);
        objNumber = pdf.GetObjNumber();
    }

    // Places the stamp of a glyph on the page, by the matrix of the
    // placement, its six numbers written: q, the matrix, Do and Q.
    internal void PlaceGlyph(Page page, String matrix) {
        page.Append("q ");
        page.Append(matrix);
        page.Append(" cm ");
        page.Append(NameOn(page));
        page.Append(" Do Q\n");
    }

    // Returns the name of this stamp in the resources of the page: on a page
    // of the document the stamp, written the first time, and on a page that
    // was read its copy in the objects, which Page.Complete adds.
    private String NameOn(Page page) {
        if (page.pageObj != null) {
            if (readNumber == 0) {
                readNumber = ++page.pdf.readStamps;
            }
            return page.ReadResourceName("/XObject", "/Fm", readNumber, this);
        }
        if (objNumber == 0) {
            Write();
        }
        return page.ResourceName("/XObject", "/Fm", objNumber, null, objNumber);
    }

    // Adds this stamp to the objects of a PDF that was read, once for all the
    // pages of the same objects, and returns a reference to it. A font of the
    // objects is named by its number there; a font of the document, which only
    // Merge can take, by a placeholder of its number.
    internal List<String> AddToObjects(List<PDFobj> objects) {
        if (!Page.InObjects(readCopy, objects)) {
            List<String> dict = new List<String>();
            byte[] stream;
            if (glyphContent != null) {
                dict.AddRange(new String[] {"<<", "/Subtype", "/Form", "/BBox", "["});
                dict.AddRange(glyphBBox.Split(' '));
                dict.AddRange(new String[] {"]", "/Filter", "/FlateDecode"});
                stream = glyphContent;
            } else {
                dict.AddRange(new String[] {"<<", "/Type", "/XObject", "/Subtype", "/Form", "/BBox", "[", "0", "0",
                        Page.Number(width), Page.Number(height), "]", "/Resources", "<<"});
                if (fonts.Count > 0) {
                    dict.Add("/Font");
                    dict.Add("<<");
                    foreach (Font font in fonts) {
                        int number = font.objNumber;
                        if (font.pdf != null) {
                            PDFobj written = new PDFobj();
                            written.number = objects.Count + 1;
                            written.writtenNumber = font.objNumber;
                            objects.Add(written);
                            number = written.number;
                        }
                        dict.AddRange(new String[] {"/F" + font.objNumber.ToString(CultureInfo.InvariantCulture),
                                number.ToString(CultureInfo.InvariantCulture), "0", "R"});
                    }
                    dict.Add(">>");
                }
                dict.Add(">>");
                stream = buf.ToArray();
            }
            dict.AddRange(new String[] {"/Length", stream.Length.ToString(CultureInfo.InvariantCulture), ">>"});
            PDFobj obj = new PDFobj();
            obj.number = objects.Count + 1;
            obj.dict.AddRange(dict);
            obj.stream = stream;
            objects.Add(obj);
            readCopy = obj;
        }
        return new List<String> {readCopy.number.ToString(CultureInfo.InvariantCulture), "0", "R"};
    }

    private void DrawText(Font font, string str) {
        int i = 0;
        while (i < str.Length) {
            // A lone surrogate is a character the font does not have, as in
            // Java and Go: ConvertToUtf32 threw on it (review of 12 October
            // 2026, T8).
            int codePoint = Util.CodePointAt(str, i);
            i += Util.CharCount(str, i);
            if (NotDrawn(font, codePoint)) {
                continue;
            }

            // The glyphs Page draws. The .notdef glyph of a character the font
            // does not have is drawn in a marked content span with the
            // character as its actual text, as on a page, and so is a glyph
            // the ToUnicode map gives another character, and one with a joiner
            // after it that the font has no glyph for, whose actual text has
            // the joiner too: it was left out (review of 12 October 2026, R34).
            int gid = Page.GlyphOf(font, codePoint);
            font.UseGlyph(gid);
            font.UseChar(codePoint, gid);
            int joiner = JoinerAfter(font, str, i);
            if (font.Lacks(codePoint) || font.DrawnAsAnother(codePoint) || joiner != 0) {
                string text = Page.TextOf(codePoint);
                if (joiner != 0) {
                    text += (char) joiner;
                }
                Append("> Tj\n/Span <</ActualText <");
                Append(Page.ToUTF16Hex(text));
                Append(">>> BDC\n<");
                AppendCodePointAsHex(gid);
                Append("> Tj\n");
                if (joiner != 0) {
                    // A space that takes no room stands in for the joiner, as
                    // on a page, see Page.AppendGlyphWithActualText.
                    int space = font.unicodeToGID.Get(0x0020);
                    font.UseGlyph(space);
                    Append("[<");
                    AppendCodePointAsHex(space);
                    Append("> ");
                    Append(1000f * font.GlyphAdvance(space) / font.unitsPerEm);
                    Append("] TJ\n");
                }
                Append("EMC\n<");
            } else {
                AppendCodePointAsHex(gid);
            }
        }
    }

    // Returns true for what Page leaves out, which a stamp leaves out too: the
    // byte order mark, the marks of direction, a joiner the font has no glyph
    // for, and what Unicode does not draw; each was drawn as a box, wider than
    // StringWidth measured the text (review of 11 October 2026, #10).
    private static bool NotDrawn(Font font, int c) {
        return c == 0xFEFF || c == 0x200E || c == 0x200F || Font.IsIgnorable(c) ||
                ((c == 0x200C || c == 0x200D) && font.unicodeToGID.Get(c) == 0);
    }

    // Returns the zero width non-joiner or joiner the font has no glyph for
    // that goes with the glyph before the index, the last of them before the
    // next character drawn, as on a page, or 0 if there is none.
    private static int JoinerAfter(Font font, string str, int i) {
        int joiner = 0;
        while (i < str.Length) {
            int c = Util.CodePointAt(str, i);
            if (!NotDrawn(font, c)) {
                break;
            }
            if (c == 0x200C || c == 0x200D) {
                joiner = c;
            }
            i += Util.CharCount(str, i);
        }
        return joiner;
    }

    private void Append(Point point) {
        Append(point.x);
        Append(" ");
        Append(StampY(point.y));
        Append(" ");
    }

    /// <summary>
    /// Draws a path through the points. Control points define Bézier curves.
    /// Fewer than two points paint nothing. A path that ends on a control
    /// point, whose curve has no end, is refused and nothing of it is drawn.
    /// </summary>
    public void DrawPath(List<Point> path, PathOperator pathOperator) {
        if (path.Count < 2) {
            return; // A path needs two points to paint anything.
        }
        String message = Page.PathError(path);
        if (message != null) {
            pdf.Fail(new ArgumentException(message));
            return;
        }
        Point point = path[0];
        MoveTo(point.x, point.y);
        char controlPoint = '\0';
        for (int i = 1; i < path.Count; i++) {
            point = path[i];
            if (point.controlPoint != '\0') {
                controlPoint = point.controlPoint;
                Append(point);
            } else {
                if (controlPoint != '\0') {
                    Append(point);
                    Append(controlPoint);
                    Append('\n');
                    controlPoint = '\0';
                } else {
                    LineTo(point.x, point.y);
                }
            }
        }
        Append(pathOperator.ToOperator());
        Append('\n');
    }

    private void AppendCodePointAsHex(int codePoint) {
        buf.WriteByte(Page.HEX[(codePoint >> 12) & 0xF]);
        buf.WriteByte(Page.HEX[(codePoint >> 8)  & 0xF]);
        buf.WriteByte(Page.HEX[(codePoint >> 4)  & 0xF]);
        buf.WriteByte(Page.HEX[codePoint & 0xF]);
    }

    /// <summary>Draws this stamp on the specified page and returns the x and y coordinates of its bottom right
    /// corner.</summary>
    public float[] DrawOn(Page page) {
        if (page == null) {
            return new float[] { this.x + width, this.y + height };  // Measured, not drawn
        }
        if (page.pdf != pdf) {
            page.pdf.Fail(new ArgumentException("The stamp belongs to another PDF."));
        }
        if (!completed) {
            page.pdf.Fail(new InvalidOperationException("Call Complete() on the stamp before drawing it."));
        }
        if (width == 0f || height == 0f || scaleX == 0f || scaleY == 0f) {
            return new float[] { this.x + width, this.y + height };  // Nothing to paint.
        }
        // Described, the stamp is read; otherwise it is decoration. Undescribed
        // inside the real content of a tagged page, such as a paragraph whose
        // letters are stamps, it is part of that content: marked as an artifact
        // there it would break PDF/UA (ISO 14289-1, 7.1).
        bool partOfContent = String.IsNullOrEmpty(altDescription) && String.IsNullOrEmpty(actualText)
                && page.InsideTaggedContent();
        if (!partOfContent) {
            page.AddShapeBDC(language, actualText, altDescription);
        }
        page.SaveGraphicsState();

        float drawX = this.x;
        float drawY = (page.height - this.height) - this.y;

        // 5. POSITION: move to desired location on page
        page.Append("1 0 0 1 ");
        page.Append(drawX);
        page.Append(' ');
        page.Append(drawY);
        page.Append(" cm\n");

        // 4. MOVE BACK: after rotation
        page.Append("1 0 0 1 ");
        page.Append(width/2);
        page.Append(' ');
        page.Append(height/2);
        page.Append(" cm\n");

        // 3. ROTATE: rotate around origin
        double radians = rotateDegrees * (Math.PI / 180);
        page.AppendRotation((float) Math.Cos(radians), (float) Math.Sin(radians));

        // SCALE: around the center, like a Container
        if (scaleX != 1f || scaleY != 1f) {
            page.AppendPrecise(scaleX);
            page.Append(" 0 0 ");
            page.AppendPrecise(scaleY);
            page.Append(" 0 0 cm\n");
        }

        // 2. MOVE: move the center of the object to origin
        page.Append("1 0 0 1 ");
        page.Append(-width/2);
        page.Append(' ');
        page.Append(-height/2);
        page.Append(" cm\n");

        // 1. DRAW: draw the object
        page.Append(NameOn(page));
        page.Append(" Do\n");

        page.RestoreGraphicsState();
        if (!partOfContent) {
            page.AddEMC();
        }

        return new float[] { this.x + width, this.y + height };
    }
}   // End of Stamp.cs
}   // End of PDFjet.NET
