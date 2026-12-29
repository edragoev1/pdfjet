/*
 * Page.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Globalization;
using System.IO;
using System.Text;
using System.Collections.Generic;

namespace PDFjet.NET {
/// <summary>
/// Used to create PDF page objects.
///
/// Please note:
/// <code>
/// The coordinate (0.0f, 0.0f) is the top left corner of the page.
/// The size of the pages are represented in points.
/// 1 point is 1/72 inches.
/// </code>
/// </summary>
public class Page {
    /// <summary>Pass to the Page constructor to create a page that is not added to the PDF right away.</summary>
    public const bool DETACHED = false;

    /// <summary>Index of the horizontal scale in an Android Matrix value array.</summary>
    public const int MSCALE_X = 0;
    /// <summary>Index of the horizontal skew in an Android Matrix value array.</summary>
    public const int MSKEW_X = 1;
    /// <summary>Index of the horizontal translation in an Android Matrix value array.</summary>
    public const int MTRANS_X = 2;
    /// <summary>Index of the vertical skew in an Android Matrix value array.</summary>
    public const int MSKEW_Y = 3;
    /// <summary>Index of the vertical scale in an Android Matrix value array.</summary>
    public const int MSCALE_Y = 4;
    /// <summary>Index of the vertical translation in an Android Matrix value array.</summary>
    public const int MTRANS_Y = 5;

    internal PDF pdf;
    internal PDFobj pageObj;
    // On a page that was read: what the names of the resources of the PDF are
    // raised by, past the names it holds, and the resources drawn with
    private int resourceBase;
    private readonly List<ReadResource> readResources = new List<ReadResource>();
    private readonly HashSet<String> readNames = new HashSet<String>(StringComparer.Ordinal);   // Those of them
    private PageForm.Drawing form = null;   // The form being drawn, or null
    internal int objNumber;

    internal MemoryStream buf;
    internal float width;
    internal float height;

    internal int renderingMode = 0;
    // Whether a text rendering mode other than 0 was written
    private bool renderingModeSet = false;

    internal float[] cropBox;
    internal float[] bleedBox;
    internal float[] trimBox;
    internal float[] artBox;

    private float[] brushColor = {0f, 0f, 0f};
    private float[] penColor = {0f, 0f, 0f};
    // A color passed to the methods that take an array, filled from a packed
    // color each time; those methods copy the colors they keep.
    private readonly float[] packedRGB = new float[3];
    // True when the content has set the brush or the pen to the RGB color above,
    // so setting it again writes nothing. False on a new page, whose colors are
    // not written yet, and after a CMYK color. The pen width and the font of the
    // text are kept the same way, and q and Q save and restore all of them, as
    // they save and restore the graphics state of the PDF.
    private bool brushColorWritten = false;
    private bool penColorWritten = false;
    private bool penWidthWritten = false;
    private Font writtenFont = null;        // The font of the last Tf, or null
    private float writtenFontSize = 0f;
    // The size was written as it is, for SVG text, not rounded to two places
    private bool writtenFontPrecise = false;

    private float[] tmx = {1f, 0f, 0f, 1f};
    private float textFontSize = 0f;    // The font size of the text drawn last
    private float textRise = 0f;
    // The font of the string of glyphs being drawn when it kerns, and the
    // glyph drawn last, or -1: AppendGlyph puts the kerning of each pair
    // between the two glyphs. For a core font, the code of the character
    // drawn last.
    private Font kernFont = null;
    private int kernPrevious = -1;
    // True while colored text is drawn, word by word: the kerning goes on
    // from the last glyph of a word to the first of the next, as StringWidth
    // measures the whole text.
    private bool kernChain = false;
    // The bytes of the text matrix, written for every string while the page
    // has a text rotation. SetTextRotation fills them, and DrawString reads
    // them only where tmx is not the identity, which is only after it ran.
    private byte[] tm0;
    private byte[] tm1;
    private byte[] tm2;
    private byte[] tm3;

    internal float penWidth = 1f;   // The PDF default, as no w is written first

    internal CapStyle lineCapStyle = CapStyle.BUTT;
    internal JoinStyle lineJoinStyle = JoinStyle.MITER;
    internal String strokeDashPattern = "[] 0";
    // The borders of the cells of the table being drawn on the page, which
    // the table writes as continuous lines, or null.
    internal TableLines tableLines = null;
    // Counts the calls that set the pen, so that the table can tell whether
    // the pen was set after the borders of the last cell it kept.
    internal int penChanges = 0;
    // The states that SaveGraphicsState saved and RestoreGraphicsState restores.
    private readonly List<State> savedStates = new List<State>();
    // The AddBDC and AddArtifactBMC calls that AddEMC has not ended yet.
    private int markedContentDepth = 0;
    // The markedContentDepth of the outermost artifact or figure, whose
    // content is marked no further, or 0 outside of both.
    // Content inside an artifact is not tagged, so an AddBDC there writes
    // nothing, and neither does its AddEMC.
    private int artifactDepth = 0;
    // The structure element that the elements of AddBDC and AddAnnotation
    // become the kids of, like a table cell, or null for the Document element.
    internal StructElement structParent = null;
    // The elements that BeginStructElement was called for and EndStructElement
    // has not been called for yet, innermost last.
    private readonly List<StructElement> structElementStack = new List<StructElement>();
    // While this is set, the marked content of what is drawn belongs to it
    // rather than to an element of its own: a paragraph is one element,
    // however many words it is drawn one at a time.
    internal StructElement mcidParent = null;
    // The element of the text line with an alternate description that is being
    // drawn among the words of mcidParent; see DescribedWords.
    private StructElement words = null;
    // The figure AddBDC began last, whose bounding box SetFigureBoundingBox
    // sets, or null.
    private StructElement figure = null;
    // The text line that the text line being drawn is a piece of, or null; and
    // the text line of the Figure that AddBDC made last, with the Figure. See
    // FigurePiece.
    internal TextLine pieceOf = null;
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
    internal bool added = false;
    // The dictionary of a page merged from a document that was read, with the
    // object numbers of this document, or null for a page drawn with PDFjet.
    internal List<String> mergedDict = null;

    internal float rotateDegrees = 0f;

    internal readonly List<Int32> contents = new List<Int32>();
    internal readonly List<Annotation> annots = new List<Annotation>();
    internal readonly List<Destination> destinations = new List<Destination>();
    internal List<StructElement> structures = new List<StructElement>();
    // The object number of the element of each marked content, which the
    // parent tree is written from. The elements themselves are written with
    // the page and let go of.
    internal List<int> mcidNumbers = new List<int>();

    private int mcid;

    /// <summary>
    /// Creates page object and add it to the PDF document.
    ///
    /// Please note:
    /// <code>
    /// The coordinate (0.0, 0.0) is the top left corner of the page.
    /// The size of the pages are represented in points.
    /// 1 point is 1/72 inches.
    /// </code>
    /// </summary>
    /// <param name="pdf">the pdf object.</param>
    /// <param name="pageSize">the page size of this page.</param>
    public Page(PDF pdf, PageSize pageSize) : this(pdf, pageSize, true) {
    }

    /// <summary>
    /// Creates page object and add it to the PDF document.
    ///
    /// Please note:
    /// <code>
    /// The coordinate (0.0, 0.0) is the top left corner of the page.
    /// The size of the pages are represented in points.
    /// 1 point is 1/72 inches.
    /// </code>
    /// </summary>
    /// <param name="pdf">the pdf object.</param>
    /// <param name="pageSize">the page size of this page.</param>
    /// <param name="addPageToPDF">bool flag.</param>
    public Page(PDF pdf, PageSize pageSize, bool addPageToPDF) {
        this.pdf = pdf;
        this.width = pageSize.GetWidth();
        this.height = pageSize.GetHeight();
        if (pdf.completed) {
            pdf.Fail(new InvalidOperationException("The PDF was already completed."));
        }
        // The page size limits of the PDF specification, in Annex C.
        if (!(width >= 3f && width <= 14400f && height >= 3f && height <= 14400f)) {
            pdf.Fail(new ArgumentException("A page must be from 3 to 14400 points wide and high."));
        }
        pdf.pagesCreated++;
        this.buf = new MemoryStream(8192);
        if (addPageToPDF) {
            pdf.AddPage(this);
        }
    }

    /// <summary>Creates a page from a page object read from an existing PDF.</summary>
    public Page(PDF pdf, PDFobj pageObj) {
        this.pdf = pdf;
        this.pageObj = RemoveComments(pageObj);
        PageSize pageSize = pageObj.GetPageSize();
        this.width = pageSize.GetWidth();
        this.height = pageSize.GetHeight();
        this.buf = new MemoryStream(8192);
        resourceBase = pageObj.MaxResourceNumber();
        SaveGraphicsState();
        float[] origin = pageObj.MediaBoxOrigin();
        if (origin[0] != 0f || origin[1] != 0f) {
            // The page starts at the corner of its /MediaBox: at 0, 0 of a box
            // of [100 100 712 892] the drawing was outside the page (review of
            // 12 October 2026, F2)
            Append("1 0 0 1 ");
            Append(origin[0]);
            Append(" ");
            Append(origin[1]);
            Append(" cm\n");
        }
        if (pageObj.gsNumber != -1) {
            Append("/GS");
            Append(pageObj.gsNumber + 1);
            Append(" gs\n");
        }
    }

    /// <summary>Finishes a page read from an existing PDF by adding its new content to the objects.</summary>
    public void Complete(List<PDFobj> objects) {
        // The content of the page is drawn first, in a q and a Q of its own,
        // so that what it leaves set, a scale or a text rendering mode, does
        // not change what is drawn after it; and a page with no content gets
        // this one (review of 12 October 2026, F2). The stamps, groups of
        // optional content and fades drawn on it are added to the objects,
        // once for the pages of the same objects.
        RestoreGraphicsState();
        CheckBalanced();
        List<String> categories = new List<String>();   // In their order, each of them added to the page once
        Dictionary<String, List<KeyValuePair<String, List<String>>>> entries =
                new Dictionary<String, List<KeyValuePair<String, List<String>>>>(StringComparer.Ordinal);
        foreach (ReadResource resource in readResources) {
            List<KeyValuePair<String, List<String>>> list;
            if (!entries.TryGetValue(resource.category, out list)) {
                list = new List<KeyValuePair<String, List<String>>>();
                entries[resource.category] = list;
                categories.Add(resource.category);
            }
            list.Add(new KeyValuePair<String, List<String>>(resource.name, AddReadResource(resource, objects)));
        }
        foreach (String category in categories) {
            pageObj.AddResourceEntries(category, entries[category], objects);
        }
        byte[] content = GetContent();
        byte[] after = new byte[content.Length + 2];
        after[0] = (byte) 'Q';
        after[1] = (byte) '\n';
        Array.Copy(content, 0, after, 2, content.Length);
        if (!pageObj.WrapContents(new byte[] {(byte) 'q', (byte) '\n'}, after, objects)) {
            pdf.Fail(new InvalidOperationException(
                    "The /Contents of the page is not a stream or an array of streams: nothing can be drawn on it."));
        }
        // The annotations join the page's own, each under a number of the
        // objects that is written with the PDF, at the corner of the /MediaBox
        // as the content is. They were lost without a word (9.2.4).
        float[] origin = pageObj.MediaBoxOrigin();
        foreach (Annotation annotation in annots) {
            annotation.x1 += origin[0];
            annotation.x2 += origin[0];
            annotation.y1 += origin[1];
            annotation.y2 += origin[1];
            PDFobj placeholder = new PDFobj();
            placeholder.number = objects.Count + 1;
            placeholder.annotation = annotation;
            objects.Add(placeholder);
            if (!pageObj.AddAnnotReference(placeholder.number, objects)) {
                pdf.Fail(new InvalidOperationException(
                        "The /Annots of the page is not an array: no annotation can be added to it."));
            }
        }
        annots.Clear();
        // The destinations of the page are known to the PDF the objects are
        // added to or merged into, under the number of the page there: a link
        // to one failed Complete (review of 11 December 2026, B).
        foreach (Destination destination in destinations) {
            destination.xPosition += origin[0];
            destination.yPosition += origin[1];
            pageObj.destinations.Add(destination);
        }
        destinations.Clear();
    }

    // Returns the value of the resource in the dictionary of its category, and
    // adds what it refers to to the objects.
    internal List<String> AddReadResource(ReadResource resource, List<PDFobj> objects) {
        int number = resource.number;
        if (resource.source is ReadSoftMask) {
            return AddSoftMaskObjects((ReadSoftMask) resource.source, objects);
        } else if (resource.source is Stamp) {
            return ((Stamp) resource.source).AddToObjects(objects);
        } else if (resource.source is OptionalContentGroup) {
            return ((OptionalContentGroup) resource.source).AddToObjects(objects);
        } else if (resource.source is PageForm) {
            return ((PageForm) resource.source).AddToObjects(this, objects);
        } else if (resource.source is ReadPicture) {
            return ((ReadPicture) resource.source).AddToObjects(objects);
        } else if (resource.source is Font) {
            Font font = (Font) resource.source;
            number = font.objNumber;
            if (font.pdf == null) {
                return PageForm.Reference(number);  // A font of the objects
            }
        }
        if (number == 0) {
            return resource.value;
        }
        PDFobj written = new PDFobj();
        written.number = objects.Count + 1;
        written.writtenNumber = number;
        objects.Add(written);
        return PageForm.Reference(written.number);
    }

    // Returns the name for a resource of the PDF on this page, and keeps it for
    // Complete on a page that was read: the resources of the PDF do not reach
    // that page, whose own resources have to name it, and its own names stay as
    // they are. The graphics states, stamps and optional content drawn on such a
    // page had no resource: the alpha was lost, and a stamp did not draw (review
    // of 30 October 2026, B2).
    internal String ResourceName(String category, String prefix, int n, List<String> value, int number) {
        return ReadResourceName(category, prefix, n, value, number, null);
    }

    // Returns the name, the prefix and the number, of what Complete adds to
    // the objects of this page that was read: a fade, a stamp, a group, a form or
    // a picture.
    internal String ReadResourceName(String category, String prefix, int n, Object source) {
        return ReadResourceName(category, prefix, n, null, 0, source);
    }

    // Returns true for an object that is among the objects.
    internal static bool InObjects(PDFobj obj, List<PDFobj> objects) {
        return obj != null && obj.number <= objects.Count && objects[obj.number - 1] == obj;
    }

    // Returns the number as it is written, 0 for one that cannot be.
    internal static String Number(float value) {
        return FastFloat.IsWritable(value) ? Encoding.ASCII.GetString(FastFloat.ToByteArray(value)) : "0";
    }

    // Returns the name of the resource, the prefix and the number, and keeps
    // the resource under it on a page that was read, and in a form, which names
    // its own.
    private String ReadResourceName(
            String category, String prefix, int n, List<String> value, int number, Object source) {
        if (pageObj != null) {
            n += resourceBase;
        }
        String name = prefix + n.ToString(CultureInfo.InvariantCulture);
        KeepResource(new ReadResource(category, name, value, number, source));
        return name;
    }

    // Keeps the resource under its name, once, for the form being drawn, or
    // else for the page that was read.
    private void KeepResource(ReadResource resource) {
        List<ReadResource> resources = readResources;
        HashSet<String> names = readNames;
        if (form != null) {
            resources = form.resources;
            names = form.names;
        } else if (pageObj == null) {
            return;
        }
        if (names.Add(resource.name)) {
            resources.Add(resource);
        }
    }

    // Checks that every SaveGraphicsState has its RestoreGraphicsState and every
    // AddBDC or AddArtifactBMC its AddEMC, before the page content is written.
    internal void CheckBalanced() {
        if (savedStates.Count > 0) {
            pdf.Fail(new InvalidOperationException(
                    "A page ends with a SaveGraphicsState that has no RestoreGraphicsState."));
        }
        if (markedContentDepth != 0) {
            pdf.Fail(new InvalidOperationException("A page ends with an AddBDC or AddArtifactBMC that has no AddEMC."));
        }
    }

    // The content of a page that was written to the PDF. Drawing on it fails,
    // as the drawing would be lost.
    internal sealed class WrittenContent : MemoryStream {
        private readonly PDF pdf;

        internal WrittenContent(PDF pdf) : base(0) {
            this.pdf = pdf;
        }

        public override void Write(byte[] buffer, int offset, int count) {
            Fail();
        }

        public override void Write(ReadOnlySpan<byte> buffer) {
            Fail();
        }

        public override void WriteByte(byte value) {
            Fail();
        }

        private void Fail() {
            pdf.Fail(new InvalidOperationException("The page was already written to the PDF: "
                    + "draw on a page before creating the next page or completing the PDF."));
        }
    }

    // A page merged from a document that was read. Its dictionary is written
    // when the PDF is completed, under the object number reserved for it, and
    // nothing can be drawn on it.
    internal Page(PDF pdf, int objNumber, List<String> mergedDict) {
        this.pdf = pdf;
        this.objNumber = objNumber;
        this.mergedDict = mergedDict;
        this.added = true;
        this.buf = new WrittenContent(pdf);
    }

    private PDFobj RemoveComments(PDFobj obj) {
        List<String> list = new List<String>();
        bool comment = false;
        foreach (String token in obj.dict) {
            if (token.Equals("%")) {
                comment = true;
            } else {
                if (token.StartsWith("/", StringComparison.Ordinal)) {
                    comment = false;
                    list.Add(token);
                } else {
                    if (!comment) {
                        list.Add(token);
                    }
                }
            }
        }
        obj.dict = list;
        return obj;
    }

    /// <summary>Adds a core font to the resources of this page and returns the font.</summary>
    public Font AddResource(int coreFont, List<PDFobj> objects) {
        return pageObj.AddResource(coreFont, objects);
    }

    /// <summary>Adds an image to the resources of this page.</summary>
    public void AddResource(Image image, List<PDFobj> objects) {
        pageObj.AddResource(image, objects);
    }

    /// <summary>Adds a font to the resources of this page.</summary>
    public void AddResource(Font font, List<PDFobj> objects) {
        pageObj.AddResource(font, objects);
    }

    /// <summary>
    /// Adds destination to this page.
    /// </summary>
    /// <param name="name">The destination name.</param>
    /// <param name="xPosition">The horizontal position of the destination on this page.</param>
    /// <param name="yPosition">The vertical position of the destination on this page.</param>
    /// <returns>the destination.</returns>
    public Destination AddDestination(String name, float xPosition, float yPosition) {
        // Moved and turned with the containers it is drawn in, as a link is
        float[] p = Transformed(xPosition, yPosition);
        Destination dest = new Destination(name, p[0], height - p[1]);
        destinations.Add(dest);
        return dest;
    }

    /// <summary>
    /// Adds destination to this page.
    /// </summary>
    /// <param name="name">The destination name.</param>
    /// <param name="yPosition">The vertical position of the destination on this page.</param>
    /// <returns>the destination.</returns>
    public Destination AddDestination(String name, float yPosition) {
        return AddDestination(name, 0f, yPosition);
    }

    /// <summary>
    /// Sets the page CropBox.
    /// See page 77 of the PDF32000_2008.pdf specification.
    /// </summary>
    /// <param name="upperLeftX">the top left X coordinate of the CropBox.</param>
    /// <param name="upperLeftY">the top left Y coordinate of the CropBox.</param>
    /// <param name="lowerRightX">the bottom right X coordinate of the CropBox.</param>
    /// <param name="lowerRightY">the bottom right Y coordinate of the CropBox.</param>
    /// <returns>this Page object.</returns>
    public Page SetCropBox(
            float upperLeftX, float upperLeftY, float lowerRightX, float lowerRightY) {
        this.cropBox = new float[] {upperLeftX, upperLeftY, lowerRightX, lowerRightY};
        return this;
    }

    /// <summary>
    /// Sets the page BleedBox.
    /// See page 77 of the PDF32000_2008.pdf specification.
    /// </summary>
    /// <param name="upperLeftX">the top left X coordinate of the BleedBox.</param>
    /// <param name="upperLeftY">the top left Y coordinate of the BleedBox.</param>
    /// <param name="lowerRightX">the bottom right X coordinate of the BleedBox.</param>
    /// <param name="lowerRightY">the bottom right Y coordinate of the BleedBox.</param>
    /// <returns>this Page object.</returns>
    public Page SetBleedBox(
            float upperLeftX, float upperLeftY, float lowerRightX, float lowerRightY) {
        this.bleedBox = new float[] {upperLeftX, upperLeftY, lowerRightX, lowerRightY};
        return this;
    }

    /// <summary>
    /// Sets the page TrimBox.
    /// See page 77 of the PDF32000_2008.pdf specification.
    /// </summary>
    /// <param name="upperLeftX">the top left X coordinate of the TrimBox.</param>
    /// <param name="upperLeftY">the top left Y coordinate of the TrimBox.</param>
    /// <param name="lowerRightX">the bottom right X coordinate of the TrimBox.</param>
    /// <param name="lowerRightY">the bottom right Y coordinate of the TrimBox.</param>
    /// <returns>this Page object.</returns>
    public Page SetTrimBox(
            float upperLeftX, float upperLeftY, float lowerRightX, float lowerRightY) {
        this.trimBox = new float[] {upperLeftX, upperLeftY, lowerRightX, lowerRightY};
        return this;
    }

    /// <summary>
    /// Sets the page ArtBox.
    /// See page 77 of the PDF32000_2008.pdf specification.
    /// </summary>
    /// <param name="upperLeftX">the top left X coordinate of the ArtBox.</param>
    /// <param name="upperLeftY">the top left Y coordinate of the ArtBox.</param>
    /// <param name="lowerRightX">the bottom right X coordinate of the ArtBox.</param>
    /// <param name="lowerRightY">the bottom right Y coordinate of the ArtBox.</param>
    /// <returns>this Page object.</returns>
    public Page SetArtBox(
            float upperLeftX, float upperLeftY, float lowerRightX, float lowerRightY) {
        this.artBox = new float[] {upperLeftX, upperLeftY, lowerRightX, lowerRightY};
        return this;
    }

    /// <summary>Draws the text line centered at the top of the page.</summary>
    public float[] AddHeader(TextLine textLine) {
        return AddHeader(textLine, 1.5f*textLine.font.GetAscent(textLine.fontSize));
    }

    /// <summary>Draws the text line centered at the top of the page, with its baseline at the specified
    /// offset.</summary>
    public float[] AddHeader(TextLine textLine, float offset) {
        textLine.SetLocation((GetWidth() - textLine.GetWidth())/2, offset);
        // A running header is no part of the content, which a screen reader skips.
        AddArtifactBDC("/Type /Pagination /Subtype /Header");
        float[] xy = textLine.DrawOn(this);
        AddEMC();
        xy[1] += textLine.font.GetDescent(textLine.fontSize);
        return xy;
    }

    /// <summary>Draws the text line centered at the bottom of the page.</summary>
    public float[] AddFooter(TextLine textLine) {
        if (textLine == null) {
            pdf.Fail(new ArgumentException(
                    "AddFooter needs a TextLine, such as new TextLine(font, \"Page 1 of 3\"): "
                    + "to have no footer, do not call it."));
        }
        return AddFooter(textLine, textLine.font.GetAscent(textLine.fontSize));
    }

    /// <summary>Draws the text line centered at the bottom of the page, with its baseline at the specified offset from
    /// the bottom.</summary>
    public float[] AddFooter(TextLine textLine, float offset) {
        if (textLine == null) {
            pdf.Fail(new ArgumentException(
                    "AddFooter needs a TextLine, such as new TextLine(font, \"Page 1 of 3\"): "
                    + "to have no footer, do not call it."));
        }
        textLine.SetLocation((GetWidth() - textLine.GetWidth())/2, GetHeight() - offset);
        // A running footer, like a page number, is no part of the content,
        // which a screen reader skips.
        AddArtifactBDC("/Type /Pagination /Subtype /Footer");
        float[] xy = textLine.DrawOn(this);
        AddEMC();
        return xy;
    }

    /// <summary>Draws the text as a watermark diagonally across the page.</summary>
    public void AddWatermark(Font font, String text) {
        float hypotenuse = (float)
                Math.Sqrt(this.height * this.height + this.width * this.width);
        float stringWidth = font.StringWidth(text);
        float offset = (hypotenuse - stringWidth) / 2f;
        double angle = Math.Atan(this.height / this.width);
        TextLine watermark = new TextLine(font);
        watermark.SetText(text);
        watermark.SetTextColor(Color.lightgrey);
        watermark.SetLocation(
                (float) (offset * Math.Cos(angle)),
                (this.height - (float) (offset * Math.Sin(angle))));
        watermark.SetTextRotation(-(int) (angle * (180.0 / Math.PI)));
        // A watermark is no part of the content, which a screen reader skips.
        AddArtifactBDC("/Type /Pagination /Subtype /Watermark");
        watermark.DrawOn(this);
        AddEMC();
    }

    /// <summary>Rotates this page clockwise when it is displayed, as every rotation in PDFjet turns and as /Rotate
    /// does, by 0, 90, 180 or 270 degrees; other angles are ignored.</summary>
    public Page SetRotation(int degrees) {
        if (degrees == 0 || degrees == 90 || degrees == 180 || degrees == 270) {
            this.rotateDegrees = degrees;
        }
        return this;
    }

    /// <summary>Flips the y axis, so the origin is the top left corner of the page and y grows downward.</summary>
    public void InvertYAxis() {
        Append("1 0 0 -1 0 ");
        Append(this.height);
        Append(" cm\n");
    }

    /// <summary>
    /// Concatenates a transformation matrix to the current one. Save the graphics
    /// state before and restore it after. The page height is divided by the
    /// vertical scale.
    /// </summary>
    /// <param name="values">the scale x, skew x, translate x, skew y, scale y and
    /// translate y at the MSCALE_X to MTRANS_Y indices, the first six values of an
    /// Android Matrix.getValues() array.</param>
    public void Transform(float[] values) {
        if (values.Length < 6) {
            pdf.Fail(new ArgumentException(TRANSFORM_COUNT));
        }
        float scalex = values[MSCALE_X];
        float scaley = values[MSCALE_Y];
        float transx = values[MTRANS_X];
        float transy = values[MTRANS_Y];

        AppendPrecise(scalex);
        Append(Token.Space);
        AppendPrecise(values[MSKEW_X]);
        Append(Token.Space);
        AppendPrecise(values[MSKEW_Y]);
        Append(Token.Space);
        AppendPrecise(scaley);
        Append(Token.Space);

        if (Math.Asin(values[MSKEW_Y]) != 0f) {
            transx -= values[MSKEW_Y] * height / scaley;
        }

        Append(transx);
        Append(Token.Space);
        Append(-transy);
        Append(" cm\n");

        this.height = this.height / scaley;
    }

    /// <summary>Returns the content stream of this page.</summary>
    public byte[] GetContent() {
        return buf.ToArray();
    }

    /// <summary>
    /// Returns the width of this page.
    /// </summary>
    /// <returns>the width of the page.</returns>
    public float GetWidth() {
        return width;
    }

    /// <summary>
    /// Returns the height of this page.
    /// </summary>
    /// <returns>the height of the page.</returns>
    public float GetHeight() {
        return height;
    }

    /// <summary>
    /// Draws a line on the page, using the current color, between the points (x1, y1) and (x2, y2).
    /// </summary>
    /// <param name="x1">the first point's x coordinate.</param>
    /// <param name="y1">the first point's y coordinate.</param>
    /// <param name="x2">the second point's x coordinate.</param>
    /// <param name="y2">the second point's y coordinate.</param>
    public void DrawLine(
            float x1,
            float y1,
            float x2,
            float y2) {
        MoveTo(x1, y1);
        LineTo(x2, y2);
        StrokePath();
    }

    /// <summary>Draws the string in black. The fallback font is used for characters the main font does not
    /// have.</summary>
    public void DrawString(
            Font font,
            Font fallbackFont,
            float fontSize,
            String str,
            float x,
            float y) {
        DrawString(font, fallbackFont, fontSize, str, x, y, new float[] {0f, 0f, 0f}, null);
    }

    /// <summary>
    /// Draws the text given by the specified string,
    /// using the specified Thai or Hebrew font and the current brush color.
    /// If the font is missing some glyphs - the fallback font is used.
    /// The baseline of the leftmost character is at position (x, y) on the page.
    /// </summary>
    /// <param name="font">the Thai or Hebrew font.</param>
    /// <param name="fallbackFont">the fallback font.</param>
    /// <param name="fontSize">the font size.</param>
    /// <param name="str">the string to be drawn.</param>
    /// <param name="x">the x coordinate.</param>
    /// <param name="y">the y coordinate.</param>
    /// <param name="textColor">the text color as an RGB array.</param>
    /// <param name="colors">the words to highlight and their colors.</param>
    internal void DrawString(
            Font font,
            Font fallbackFont,
            float fontSize,
            String str,
            float x,
            float y,
            float[] textColor,
            Dictionary<String, Int32> colors) {
        // A fallback font that is the font itself, as a TextLine has by
        // default, draws every character with the font: one run, drawn as
        // with no fallback font, without asking each character which font
        // has it (9 October 2026)
        if (str == null || font.isCJK || fallbackFont == null || fallbackFont.isCJK || fallbackFont == font) {
            DrawString(font, fontSize, str, x, y, textColor, colors);
        } else {
            // Each run of the characters drawn with one font is drawn after the run before it.
            Font activeFont = font;
            int start = 0;
            for (int i = 0; i < str.Length; i += Util.CharCount(str, i)) {
                Font charFont = Font.FontOf(font, fallbackFont, activeFont, str, i);
                if (charFont != activeFont) {
                    String run = str.Substring(start, i - start);
                    DrawString(activeFont, fontSize, run, x, y, textColor, colors);
                    x += activeFont.StringWidth(fontSize, run);
                    start = i;
                    activeFont = charFont;
                }
            }
            DrawString(activeFont, fontSize, str.Substring(start), x, y, textColor, colors);
        }
    }

    /// <summary>Draws the string in black with its baseline at the specified location.</summary>
    public void DrawString(
            Font font,
            float fontSize,
            String str,
            float x,
            float y) {
        DrawString(font, fontSize, str, x, y, new float[] {0f, 0f, 0f}, null);
    }

    /// <summary>
    /// Draws the text given by the specified string,
    /// using the specified font and the current brush color.
    /// The baseline of the leftmost character is at position (x, y) on the page.
    /// </summary>
    /// <param name="font">the font to use.</param>
    /// <param name="fontSize">the font size.</param>
    /// <param name="str">the string to be drawn.</param>
    /// <param name="x">the x coordinate.</param>
    /// <param name="y">the y coordinate.</param>
    /// <param name="textColor">the text color as an RGB array.</param>
    /// <param name="highlightColors">the words to highlight and their colors.</param>
    internal void DrawString(
            Font font,
            float fontSize,
            String str,
            float x,
            float y,
            float[] textColor,
            Dictionary<String, Int32> highlightColors) {
        if (str == null || str.Equals("")) {
            return;
        }

        Append("BT\n");
        SetTextFont(font, fontSize);
        // Tr is graphics state and lasts past ET, so once a mode other than 0 is
        // written, every text after it writes its mode, 0 too (review of 12
        // October 2026, F1).
        if (renderingMode != 0 || renderingModeSet) {
            renderingModeSet = renderingModeSet || renderingMode != 0;
            Append(renderingMode);
            Append(" Tr\n");
        }

        if (font.skew15 &&
                tmx[0] == 1f &&
                tmx[1] == 0f &&
                tmx[2] == 0f &&
                tmx[3] == 1f) {
            float skew = 0.26f;
            Append(tmx[0]);
            Append(' ');
            Append(tmx[1]);
            Append(' ');
            Append(tmx[2] + skew);
            Append(' ');
            Append(tmx[3]);
            Append(' ');
            Append(x);
            Append(' ');
            Append(height - y);
            Append(" Tm\n");
        } else if (tmx[0] == 1f && tmx[1] == 0f && tmx[2] == 0f && tmx[3] == 1f) {
            // BT sets the line matrix to the identity, which is the text matrix
            // here, so Td puts the text where Tm would, in fewer bytes.
            SetTextLocation(x, y);
        } else {
            Append(tm0);
            Append(' ');
            Append(tm1);
            Append(' ');
            Append(tm2);
            Append(' ');
            Append(tm3);
            Append(' ');
            Append(x);
            Append(' ');
            Append(height - y);
            Append(" Tm\n");
        }

        if (highlightColors == null) {
            SetBrushColor(textColor);
            if (font.isCoreFont) {
                Append("[<");
                DrawASCIIString(font, str);
                Append(">] TJ\n");
            } else {
                Append("<");
                DrawUnicodeString(font, str);
                Append("> Tj\n");
            }
        } else {
            DrawColoredString(font, str, textColor, highlightColors);
        }
        Append("ET\n");
    }

    // Draws the strings of an SVG image, each with its text matrix, in the brush
    // color, or stroked in the pen color and width for the rendering mode 1.
    internal void DrawSVGText(Font font, float fontSize, List<SVGTextPiece> pieces, int mode) {
        Append("BT\n");
        WriteTextFont(font, fontSize, true);
        if (mode != 0 || renderingModeSet) {
            renderingModeSet = true;
            Append(mode);
            Append(" Tr\n");
        }
        foreach (SVGTextPiece piece in pieces) {
            ShowSVGText(font, piece.text, piece.matrix);
        }
        Append("ET\n");
    }

    // Shows the string of an SVG image with the text matrix.
    private void ShowSVGText(Font font, String str, float[] tm) {
        // The scale and the rotation need more than hundredths, as in AppendPrecise.
        for (int i = 0; i < 6; i++) {
            if (i < 4) {
                AppendPrecise(tm[i]);
            } else {
                Append(tm[i]);
            }
            Append(' ');
        }
        Append("Tm\n");
        if (font.isCoreFont) {
            Append("[<");
            DrawASCIIString(font, str);
            Append(">] TJ\n");
        } else {
            Append("<");
            DrawUnicodeString(font, str);
            Append("> Tj\n");
        }
    }

    // Begins a text object whose glyphs clip what is drawn after it, by the
    // rendering mode 7 of ISO 32000-1, 9.3.6: at its ET they are one path,
    // filled by the nonzero rule, which the clip path is intersected with. The
    // graphics state saved around it brings the mode back.
    internal void BeginSVGClipText() {
        Append("BT\n");
        renderingModeSet = true;
        Append("7 Tr\n");
    }

    // Adds the strings of an SVG image to the text object begun by
    // BeginSVGClipText.
    internal void AddSVGClipText(Font font, float fontSize, List<SVGTextPiece> pieces) {
        WriteTextFont(font, fontSize, true);
        foreach (SVGTextPiece piece in pieces) {
            ShowSVGText(font, piece.text, piece.matrix);
        }
    }

    // Ends that text object.
    internal void EndSVGClipText() {
        Append("ET\n");
    }

    private void AppendByteAsHex(int b) {
        Span<byte> digits = stackalloc byte[2];
        digits[0] = HEX[(b >> 4) & 0xF];
        digits[1] = HEX[b & 0xF];
        buf.Write(digits);
    }

    private void DrawASCIIString(Font font, String str) {
        str = font.WithoutIgnorables(str);
        if (str.Length == 0) {
            return;
        }
        // The code of each character is looked up once, as the next one of the
        // kerning pair before it is the first one of the pair after it.
        int c1 = font.CoreFontCode(Util.CodePointAt(str, 0));
        for (int i = 0; i < str.Length; ) {
            AppendByteAsHex(c1);
            i += Util.CharCount(str, i);
            if (i == str.Length) {
                break;
            }
            int c2 = font.CoreFontCode(Util.CodePointAt(str, i));
            if (font.kernPairs) {
                int kerning = font.Kerning(c1, c2);
                if (kerning != 0) {
                    Append(">");
                    Append(-kerning);
                    Append("<");
                }
            }
            c1 = c2;
        }
    }

    internal void DrawUnicodeString(Font font, String str) {
        if (str == null || str.Length == 0) {
            return;
        }
        if (font.Kerns()) {
            if (!kernChain || kernFont != font) {
                kernPrevious = -1;
            }
            kernFont = font;
            if (!kernChain) {
                try {
                    DrawGlyphsOf(font, str);
                } finally {
                    kernFont = null;
                }
                return;
            }
        }
        DrawGlyphsOf(font, str);
    }

    // Draws the glyphs of the string, which is not empty, in the string of
    // glyphs the content is in.
    private void DrawGlyphsOf(Font font, String str) {
        // A string of PDF/A is 32767 bytes at most, and a glyph two of them: a
        // TextLine of 16384 characters failed veraPDF (review of 12 October
        // 2026, W1)
        if (pdf.IsPDFA() && Util.CodePointCount(str) > MAX_PDFA_STRING_GLYPHS) {
            pdf.Fail(new ArgumentException(PDFA_STRING_TOO_LONG));
        }
        if (font.isCJK) {
            // A CJK font that is not embedded is drawn by the characters
            // themselves, through a UCS-2 CMap, with the glyphs of the
            // reader's font. PDFjet does not know which characters that font
            // has, and so has no .notdef to draw: a character past its range
            // is a space. What it does not draw, see Font.IsNotDrawn, is
            // left out.
            int i = 0;
            while (i < str.Length) {
                int codePoint = Util.CodePointAt(str, i);  // A lone surrogate is drawn as .notdef
                if (!Font.IsNotDrawn(codePoint)) {
                    if (codePoint < font.firstChar || codePoint > font.lastChar) {
                        AppendCodePointAsHex(0x0020);       // Space fallback
                    } else {
                        AppendCodePointAsHex(codePoint);
                    }
                }
                i += Util.CharCount(str, i);
            }
        } else if (font.LigatedText(str, out LigatedGlyph[] glyphs)) {
            AppendLigatedGlyphs(font, str, glyphs);
        } else if (NeedsShaping(font, str) || !AppendPlainGlyphs(font, str)) {
            // The marks are moved to where the GPOS table of the font puts
            // them, the characters Bidi mirrored, each after an RLM, are given
            // the characters they stand for as actual text, and a zero width
            // non-joiner or joiner that the font has no glyph for is put in the
            // actual text of the glyph before it. A font that has a glyph for
            // it draws the glyph, which has no width.
            int[] codePoints = new int[str.Length];
            int[] gids = new int[str.Length];
            bool[] mirrored = null;
            int[] joiners = null;
            bool[] runEdge = null;      // An LRM before the glyph at the index
            int n = 0;
            bool hasMarks = false;
            bool hasNotdef = false;
            bool afterRLM = false;
            int i = 0;
            while (i < str.Length) {
                int codePoint = Util.CodePointAt(str, i);  // A lone surrogate is drawn as .notdef
                if (codePoint == 0x200F) {                  // RLM
                    afterRLM = true;
                } else if (codePoint == 0x200E) {           // LRM
                    // Bidi puts an LRM on each side of the brackets of a right
                    // to left pair around left to right text; the glyphs
                    // between the two are drawn in one span, see AppendRun.
                    if (runEdge == null) {
                        runEdge = new bool[str.Length + 1];
                    }
                    runEdge[n] = true;
                } else if ((codePoint == 0x200C || codePoint == 0x200D) && font.unicodeToGID.Get(codePoint) == 0) {
                    // A ZWNJ or ZWJ the font has no glyph for goes with the
                    // glyph before it. One with nothing before it is left out.
                    if (n > 0) {
                        if (joiners == null) {
                            joiners = new int[str.Length];
                        }
                        joiners[n - 1] = codePoint;
                    }
                } else if (font.DrawnGlyph(codePoint, out int gid)) {
                    if (afterRLM && Bidi.Mirrored(codePoint).HasValue) {
                        if (mirrored == null) {
                            mirrored = new bool[str.Length];
                        }
                        mirrored[n] = true;
                    }
                    afterRLM = false;
                    codePoints[n] = codePoint;
                    gids[n] = gid;
                    font.UseChar(codePoint, gids[n]);
                    hasMarks |= IsMark(codePoint);
                    hasNotdef |= IsMissing(font, codePoints, n);
                    n++;
                }
                i += Util.CharCount(str, i);
            }
            int[] offsets = null;
            if (hasMarks && font.gpos != null) {
                offsets = MarkOffsets(font, codePoints, gids, n);
            } else if (mirrored == null && joiners == null && runEdge == null && !hasNotdef) {
                for (int k = 0; k < n; k++) {
                    AppendGlyph(font, gids[k]);
                }
                return;
            }
            i = 0;
            while (i < n) {
                if (runEdge != null && runEdge[i]) {
                    int j = i + 1;
                    while (j < n && !runEdge[j]) {
                        j++;
                    }
                    AppendRun(font, codePoints, gids, offsets, joiners, i, j);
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
                    AppendWord(font, codePoints, gids, mirrored, offsets, k, j);
                    if (j < end) {
                        AppendGlyphWithActualText(font, codePoints, gids, offsets, mirrored, joiners, j);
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
    private void AppendRun(
            Font font, int[] codePoints, int[] gids, int[] offsets, int[] joiners, int start, int end) {
        StringBuilder text = new StringBuilder("\u200E");
        for (int k = start; k < end; k++) {
            text.Append(TextOf(codePoints[k]));
            if (joiners != null && joiners[k] != 0) {
                text.Append(char.ConvertFromUtf32(joiners[k]));
            }
        }
        text.Append("\u200E");
        Append("> Tj\n/Span <</ActualText <");
        Append(ToUTF16Hex(text.ToString()));
        Append(">>> BDC\n<");
        for (int k = start; k < end; k++) {
            if (offsets == null || (offsets[2*k] == 0 && offsets[2*k + 1] == 0)) {
                AppendGlyph(font, gids[k]);
            } else {
                AppendMovedGlyph(font, gids[k], offsets[2*k], offsets[2*k + 1]);
            }
        }
        Append("> Tj\nEMC\n<");
    }

    // Returns true if the glyph at k is drawn in a span of its own at an end
    // of a word: a character Bidi mirrored, or one the font does not have.
    private static bool AtWordEnd(Font font, int[] codePoints, bool[] mirrored, int k) {
        return (mirrored != null && mirrored[k]) || font.Lacks(codePoints[k]);
    }

    // Draws the glyphs of a word, or of the part of a word before a joiner,
    // in a marked content span with the text of the word when it has moved
    // marks, with the mirrored characters and the .notdef glyphs at its ends
    // in spans of their own. A glyph drawn for another character stays in the
    // word's span, whose actual text gives its character: in a span of its
    // own, the word's span began with a moved mark, after a space that stands
    // for it, and the word was copied with a space inside it (review of 12
    // October 2026, T1).
    private void AppendWord(
            Font font, int[] codePoints, int[] gids, bool[] mirrored, int[] offsets, int i, int end) {
        int wordStart = i;
        int wordEnd = end;
        while (wordStart < wordEnd && AtWordEnd(font, codePoints, mirrored, wordStart)) {
            wordStart++;
        }
        while (wordEnd > wordStart && AtWordEnd(font, codePoints, mirrored, wordEnd - 1)) {
            wordEnd--;
        }
        if (offsets != null && IsMoved(offsets, wordStart, wordEnd)) {
            AppendGlyphs(font, codePoints, gids, mirrored, i, wordStart);
            AppendWordWithMovedMarks(font, codePoints, gids, offsets, wordStart, wordEnd);
            AppendGlyphs(font, codePoints, gids, mirrored, wordEnd, end);
        } else {
            AppendGlyphs(font, codePoints, gids, mirrored, i, end);
        }
    }

    // Draws the glyphs from start to end, each character Bidi mirrored and
    // each .notdef glyph in a span of its own.
    private void AppendGlyphs(
            Font font, int[] codePoints, int[] gids, bool[] mirrored, int start, int end) {
        for (int k = start; k < end; k++) {
            if (InOwnSpan(font, codePoints, mirrored, k)) {
                AppendGlyphWithActualText(font, codePoints, gids, null, mirrored, null, k);
            } else {
                AppendGlyph(font, gids[k]);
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
    private void AppendGlyphWithActualText(
            Font font, int[] codePoints, int[] gids, int[] offsets, bool[] mirrored, int[] joiners, int k) {
        int codePoint = codePoints[k];
        int joiner = (joiners != null) ? joiners[k] : 0;
        StringBuilder text = new StringBuilder();
        if (mirrored != null && mirrored[k]) {
            text.Append(char.ConvertFromUtf32(Bidi.Mirrored(codePoint).Value));
        } else {
            text.Append(TextOf(codePoint));
        }
        if (joiner != 0) {
            text.Append(char.ConvertFromUtf32(joiner));
        }
        Append("> Tj\n/Span <</ActualText <");
        Append(ToUTF16Hex(text.ToString()));
        Append(">>> BDC\n");
        if (offsets != null && (offsets[2*k] != 0 || offsets[2*k + 1] != 0)) {
            Append("<");
            AppendMovedGlyph(font, gids[k], offsets[2*k], offsets[2*k + 1]);
            Append("> Tj\n");
        } else {
            Append("<");
            AppendGlyph(font, gids[k]);
            Append("> Tj\n");
        }
        if (joiner != 0) {
            int space = font.unicodeToGID.Get(0x0020);
            Append("[<");
            AppendGlyphUnkerned(font, space);
            Append("> ");
            Append(1000f * font.GlyphAdvance(space) / font.unitsPerEm);
            Append("] TJ\n");
        }
        Append("EMC\n<");
    }

    // Returns the text the glyph of the code point maps to: a control
    // character is a space, as it is drawn, and an Arabic letter form is its
    // letter. A character the font does not have is itself, though it is
    // drawn with .notdef, so that a copy of the text is the text that was
    // written.
    internal static String TextOf(int codePoint) {
        String letters = Bidi.LettersOf(codePoint);
        if (Font.IsControl(codePoint)) {
            return " ";
        } else if (letters != null) {
            return letters;
        } else if (codePoint >= 0xD800 && codePoint <= 0xDFFF) {
            return ((char) codePoint).ToString();  // A lone surrogate, as Java has it
        }
        return char.ConvertFromUtf32(codePoint);
    }

    // Returns the glyph ID the character is drawn with: that of a space for a
    // control character, which has no glyph to draw, and for a character the
    // font does not have the glyph MissingGlyph gives, .notdef in a document of
    // no compliance, so that a reader sees a box where the character is missing
    // and not a space, as other PDF writers draw it.
    internal static int GlyphOf(Font font, int codePoint) {
        if (Font.IsControl(codePoint)) {
            return font.unicodeToGID.Get(0x0020);
        }
        if (font.Lacks(codePoint)) {
            return font.MissingGlyph();
        }
        return font.unicodeToGID.Get(codePoint);
    }

    // Returns true if the character at k is one the font does not have, which
    // is drawn with the glyph MissingGlyph gives. The ToUnicode map of the font
    // maps that glyph to U+FFFD or to the character it is, so it is drawn in a
    // span whose actual text is the character that is missing. A character
    // whose glyph the ToUnicode map gives another character is drawn in such a
    // span too.
    private static bool IsMissing(Font font, int[] codePoints, int k) {
        return font.Lacks(codePoints[k]) || font.DrawnAsAnother(codePoints[k]);
    }

    // Draws the glyphs of text that needs no shaping, with its ligatures. A
    // glyph copied as another text, a ligature's or a character's, is drawn in
    // a span with its own text as its actual text.
    private void AppendLigatedGlyphs(Font font, string str, LigatedGlyph[] glyphs) {
        foreach (LigatedGlyph g in glyphs) {
            bool another = false;
            String text = null;
            if (!g.ligature) {
                int c = Util.CodePointAt(str, g.start);
                another = font.UseCharDrawnAsAnother(c, g.gid);
                if (another) {
                    text = TextOf(c);
                }
            } else {
                text = str.Substring(g.start, g.end - g.start);
                if (font.program != null) {
                    another = font.program.UseLigature(g.gid, text);
                }
            }
            if (!another) {
                AppendGlyph(font, g.gid);
                continue;
            }
            Append("> Tj\n/Span <</ActualText <");
            Append(ToUTF16Hex(text));
            Append(">>> BDC\n<");
            AppendGlyph(font, g.gid);
            Append("> Tj\nEMC\n<");
        }
    }

    // Draws the glyphs of text that needs no shaping, and returns true. It
    // draws nothing and returns false when a glyph is drawn for another
    // character too, which is drawn in a span of its own.
    private bool AppendPlainGlyphs(Font font, string str) {
        long start = buf.Length;
        // The glyph kerned with before the text, which the shaping path kerns
        // with again: the last of the word before it, in colored text
        int previous = kernPrevious;
        // Most text is not kerned, and its ASCII characters, most of what is
        // drawn, skip the test AppendGlyph makes for the kerning: with it,
        // Example_24 was 1.5% slower (24 October 2026).
        bool kerned = kernFont != null;
        int i = 0;
        while (i < str.Length) {
            int codePoint = Util.CodePointAt(str, i);  // A lone surrogate is drawn as .notdef
            bool ascii = codePoint >= 0x20 && codePoint < 0x7F && font.asciiGID[codePoint - 0x20] != 0;
            if (ascii && font.asciiPlain[codePoint - 0x20]) {
                if (kerned) {
                    AppendKernedGlyph(font, font.asciiGID[codePoint - 0x20]);
                } else {
                    AppendGlyphUnkerned(font, font.asciiGID[codePoint - 0x20]);
                }
                i++;
                continue;
            }
            if (font.DrawnGlyph(codePoint, out int gid)) {
                if (font.UseCharDrawnAsAnother(codePoint, gid)) {
                    buf.SetLength(start);
                    kernPrevious = previous;
                    return false;
                }
                if (ascii) {
                    font.asciiPlain[codePoint - 0x20] = true;
                }
                AppendGlyph(font, gid);
            }
            i += Util.CharCount(str, i);
        }
        return true;
    }

    // Returns true if the glyph at k is drawn in a marked content span of its
    // own, with the text it stands for as its actual text: a character Bidi
    // mirrored, and a character the font does not have.
    private static bool InOwnSpan(Font font, int[] codePoints, bool[] mirrored, int k) {
        return (mirrored != null && mirrored[k]) || IsMissing(font, codePoints, k);
    }

    // Returns the offsets that move the marks to where the GPOS table of the
    // font puts them, dx and dy in font units for each glyph. A mark goes on
    // the letter or ligature before it. Right to left text is drawn in visual
    // order, with the marks before their letter, so a Hebrew or Arabic mark
    // goes on the letter after it. A mark that attaches to the mark before it,
    // like a Thai tone mark above an upper vowel, goes on that mark instead.
    // The marks of a letter are taken in logical order, sorted as HarfBuzz
    // sorts them, so a fatha goes above a shadda whichever was typed first.
    internal static int[] MarkOffsets(Font font, int[] codePoints, int[] gids, int n) {
        // Where each glyph is drawn before it is moved, in font units.
        int[] x = new int[n];
        for (int i = 1; i < n; i++) {
            x[i] = x[i - 1] + font.GlyphAdvance(gids[i - 1]);
        }
        int[] offsets = new int[2*n];
        // The letter before a mark, and the letter after it, each found once
        // for all the marks beside it: looked for again for each mark, a
        // letter of thousands of marks took seconds.
        int before = -1;
        int after = -1;
        for (int i = 0; i < n; i++) {
            if (!IsMark(codePoints[i])) {
                before = i;
                continue;
            }
            int baseIndex = before;
            if (IsRightToLeft(codePoints[i])) {
                if (after <= i) {
                    after = i + 1;
                    while (after < n && IsMark(codePoints[after])) {
                        after++;
                    }
                }
                baseIndex = after;
            }
            if (baseIndex >= 0 && baseIndex < n) {
                int[] offset = MarkToBaseOffset(font, codePoints[baseIndex], gids[baseIndex], gids[i]);
                if (offset != null) {
                    offsets[2*i] = x[baseIndex] + offset[0] - x[i];
                    offsets[2*i + 1] = offset[1];
                }
            }
        }
        int[] order = new int[n];
        int start = 0;
        while (start < n) {
            if (!IsMark(codePoints[start])) {
                start++;
                continue;
            }
            // The marks from start to end - 1 go on the same letter.
            bool rightToLeft = IsRightToLeft(codePoints[start]);
            int end = start + 1;
            while (end < n && IsMark(codePoints[end]) && IsRightToLeft(codePoints[end]) == rightToLeft) {
                end++;
            }
            int count = end - start;
            for (int k = 0; k < count; k++) {
                order[k] = rightToLeft ? end - 1 - k : start + k;
            }
            SortMarks(codePoints, order, count);
            for (int k = 1; k < count; k++) {
                PlaceOnMark(font, gids, x, offsets, order[k], order[k - 1]);
            }
            start = end;
        }
        return offsets;
    }

    // Sorts the first count marks of order by their order, those of the same
    // order as they were typed. A mark of order 0 is never moved, and no mark
    // moves past it: each run of the marks between them is sorted by itself,
    // by its order and then its place in the run.
    private static void SortMarks(int[] codePoints, int[] order, int count) {
        int a = 0;
        while (a < count) {
            if (MarkOrder(codePoints[order[a]]) == 0) {
                a++;
                continue;
            }
            int b = a + 1;
            while (b < count && MarkOrder(codePoints[order[b]]) != 0) {
                b++;
            }
            int[] run = new int[b - a];
            Array.Copy(order, a, run, 0, b - a);
            long[] keys = new long[b - a];
            for (int k = 0; k < keys.Length; k++) {
                keys[k] = ((long) MarkOrder(codePoints[run[k]]) << 32) | (long) k;
            }
            Array.Sort(keys);
            for (int k = 0; k < keys.Length; k++) {
                order[a + k] = run[(int) (keys[k] & 0xFFFFFFFFL)];
            }
            a = b;
        }
    }

    // Returns the offset of the mark from the letter or ligature it goes on, in
    // font units, or null. A font can have the anchors of an isolated Arabic
    // letter form only for its letter, which looks the same.
    private static int[] MarkToBaseOffset(Font font, int baseCodePoint, int baseGID, int markGID) {
        int[] offset = AnchorOffset(font, baseGID, markGID);
        if (offset == null) {
            int letter = Bidi.LetterOfIsolatedForm(baseCodePoint);
            if (letter != 0) {
                offset = AnchorOffset(font, font.unicodeToGID.Get(letter), markGID);
            }
        }
        return offset;
    }

    // Returns the offset of the mark from the glyph it goes on, from the first
    // MarkToBase or MarkToLigature subtable that has an anchor for both, or null.
    private static int[] AnchorOffset(Font font, int baseGID, int markGID) {
        GPOS gpos = font.gpos.Read();
        for (int i = 0; i < gpos.markAnchors.Count; i++) {
            int[] mark;
            if (!gpos.markAnchors[i].TryGetValue(markGID, out mark)) {
                continue;
            }
            int[] anchors;
            gpos.baseAnchors[i].TryGetValue(baseGID, out anchors);
            int c = 3*mark[0];
            if (anchors != null && c + 2 < anchors.Length && anchors[c] == 1) {
                return new int[] {anchors[c + 1] - mark[1], anchors[c + 2] - mark[2]};
            }
        }
        return null;
    }

    // Moves the mark onto the other mark, if the font has an offset for the two.
    private static void PlaceOnMark(
            Font font, int[] gids, int[] x, int[] offsets, int mark, int other) {
        int[] offset;
        if (font.gpos.Read().markToMarkOffsets.TryGetValue((gids[other] << 16) | gids[mark], out offset)) {
            offsets[2*mark] = offsets[2*other] + x[other] + offset[0] - x[mark];
            offsets[2*mark + 1] = offsets[2*other + 1] + offset[1];
        }
    }

    // Returns true if the text has a character that is more than a glyph: an
    // RLM, LRM, ZWNJ or ZWJ, a mark that the GPOS table of the font puts in
    // place, or a character the font does not have, whose glyph is drawn with
    // the character as its actual text. Vectorized scans settle
    // text before U+0300, where there are no joiners or marks, and Greek and
    // Cyrillic text; from there each character is one bit of a table, so that
    // CJK text costs a load and a test for each.
    internal static bool NeedsShaping(Font font, string str) {
        if (HasNotdef(font, str)) {
            return true;
        }
        ReadOnlySpan<char> span = str.AsSpan();
        if (font.gpos == null) {
            return span.IndexOfAnyInRange('\u200C', '\u200F') >= 0;
        }
        int start = span.IndexOfAnyInRange('\u0300', '\uFFFF');
        if (start < 0) {
            return false;
        }
        span = span.Slice(start);
        if (span.IndexOfAnyExceptInRange('\u0000', '\u04FF') < 0) {
            // Latin, Greek and Cyrillic, whose only marks are the combining
            // diacritical marks and the Cyrillic ones: three vectorized scans.
            return span.IndexOfAnyInRange('\u0300', '\u036F') >= 0 ||
                    span.IndexOfAnyInRange('\u0483', '\u0489') >= 0;
        }
        byte[] table = shapingChars;
        for (int i = start; i < str.Length; i++) {
            char c = str[i];
            if ((table[c >> 3] & (1 << (c & 7))) == 0) {
                continue;
            }
            if (!char.IsHighSurrogate(c)) {
                return true;    // A joiner or a mark
            }
            // A pair of surrogates is one code point outside the plane, which
            // is looked up; either half alone is a surrogate, never a mark.
            if (i + 1 < str.Length && char.IsLowSurrogate(str[i + 1]) &&
                    IsMark(char.ConvertToUtf32(c, str[i + 1]))) {
                return true;
            }
        }
        return false;
    }

    // Returns true if the text has a character the font does not have: the
    // glyph of each character is looked up. A character outside the Basic
    // Multilingual Plane, a pair of surrogates, is past the last character of
    // every font, whose range is 16 bits.
    private static bool HasNotdef(Font font, string str) {
        for (int i = 0; i < str.Length; i++) {
            int c = str[i];
            if (char.IsHighSurrogate(str, i) && i + 1 < str.Length && char.IsLowSurrogate(str[i + 1])) {
                c = char.ConvertToUtf32(str[i], str[i + 1]);
                i++;
            }
            if (c >= 0x20 && c < 0x7F && font.asciiGID[c - 0x20] != 0) {
                continue;
            }
            // A character Unicode does not draw is left out, not drawn as
            // .notdef (review of 11 October 2026, #9)
            if (c != 0xFEFF && !Font.IsIgnorable(c) && font.Lacks(c)) {
                return true;
            }
        }
        return false;
    }

    // One bit for each character of the Basic Multilingual Plane that can
    // make text need shaping: the joiners, the marks and the high surrogates,
    // each of which starts a character outside the plane.
    private static readonly byte[] shapingChars = ShapingChars();

    private static byte[] ShapingChars() {
        byte[] table = new byte[8192];
        for (int c = 0x0300; c < 0x10000; c++) {
            bool set = (c >= 0x200C && c <= 0x200F) || (c >= 0xD800 && c <= 0xDBFF);
            if (!set && (c < 0xD800 || c > 0xDFFF)) {
                System.Globalization.UnicodeCategory category =
                        CharUnicodeInfo.GetUnicodeCategory(c);
                set = category == System.Globalization.UnicodeCategory.NonSpacingMark ||
                        category == System.Globalization.UnicodeCategory.EnclosingMark;
            }
            if (set) {
                table[c >> 3] |= (byte) (1 << (c & 7));
            }
        }
        return table;
    }

    internal static bool IsMark(int codePoint) {
        // The category of a code point, without a string made for it.
        System.Globalization.UnicodeCategory category =
                CharUnicodeInfo.GetUnicodeCategory(codePoint);
        return category == System.Globalization.UnicodeCategory.NonSpacingMark ||
                category == System.Globalization.UnicodeCategory.EnclosingMark;
    }

    // Returns true if the character is in the blocks of the right to left scripts.
    internal static bool IsRightToLeft(int codePoint) {
        return (codePoint >= 0x0590 && codePoint <= 0x08FF) ||
                (codePoint >= 0xFB1D && codePoint <= 0xFDFF) ||
                (codePoint >= 0xFE70 && codePoint <= 0xFEFF) ||
                (codePoint >= 0x10800 && codePoint <= 0x10FFF) ||
                (codePoint >= 0x1E800 && codePoint <= 0x1EFFF);
    }

    // Returns the order of a mark among the marks of its letter, or 0 for a
    // mark that stays where it is: the canonical combining class of the mark,
    // changed as in HarfBuzz to put the Hebrew points in the order of the SBL
    // Hebrew manual, and the Arabic shadda before the other Arabic vowel marks.
    private static int MarkOrder(int codePoint) {
        if (codePoint >= 0x05B0 && codePoint <= 0x05C7) {   // Hebrew points
            return hebrewMarkOrder[codePoint - 0x05B0];
        }
        if (codePoint >= 0x064B && codePoint <= 0x0652) {   // Arabic fathatan to sukun
            return arabicMarkOrder[codePoint - 0x064B];
        }
        switch (codePoint) {
            case 0x0670: return 35;     // ARABIC LETTER SUPERSCRIPT ALEF
            case 0x0E38: case 0x0E39: return 103;   // THAI SARA U, SARA UU
            case 0x0E3A: return 9;      // THAI PHINTHU
            case 0x0E48: case 0x0E49: case 0x0E4A: case 0x0E4B: return 107;  // THAI tone marks
            case 0x0EB8: case 0x0EB9: return 118;   // LAO VOWEL SIGN U, UU
            case 0x0EC8: case 0x0EC9: case 0x0ECA: case 0x0ECB: return 122;  // LAO tone marks
            default: return 0;
        }
    }

    private static readonly int[] hebrewMarkOrder = {
        22, 15, 16, 17, 23, 18, 19, 20,     // U+05B0 sheva to U+05B7 patah
        21, 14, 14, 24, 12, 25, 0, 13,      // U+05B8 qamats to U+05BF rafe
        0, 10, 11, 0, 230, 220, 0, 21       // U+05C0 to U+05C7 qamats qatan
    };

    private static readonly int[] arabicMarkOrder = {
        28, 29, 30, 31, 32, 33, 27, 34      // U+064B fathatan to U+0652 sukun
    };

    private static bool IsMoved(int[] offsets, int start, int end) {
        for (int k = start; k < end; k++) {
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
    private void AppendWordWithMovedMarks(
            Font font, int[] codePoints, int[] gids, int[] offsets, int start, int end) {
        bool leadingSpace = IsMoved(offsets, start, start + 1);
        StringBuilder text = new StringBuilder(leadingSpace ? " " : "");
        for (int k = start; k < end; k++) {
            text.Append(TextOf(codePoints[k]));     // The text the glyphs map to
        }
        Append("> Tj\n/Span <</ActualText <");
        Append(ToUTF16Hex(text.ToString()));
        Append(">>> BDC\n");
        if (leadingSpace) {
            int space = font.unicodeToGID.Get(0x0020);
            Append("[");
            Append(1000f * font.GlyphAdvance(space) / font.unitsPerEm);
            Append(" <");
            AppendGlyphUnkerned(font, space);
            Append(">] TJ\n");
        }
        Append("<");
        for (int k = start; k < end; k++) {
            if (offsets[2*k] == 0 && offsets[2*k + 1] == 0) {
                AppendGlyph(font, gids[k]);
            } else {
                AppendMovedGlyph(font, gids[k], offsets[2*k], offsets[2*k + 1]);
            }
        }
        Append("> Tj\nEMC\n<");
    }

    // Ends the string of glyphs, draws the glyph moved by dx and dy font units,
    // and starts the string again.
    private void AppendMovedGlyph(Font font, int gid, int dx, int dy) {
        // A mark, which kerns with neither glyph beside it, drawn in a string
        // or TJ array of its own
        if (kernFont == font) {
            kernPrevious = gid;
        }
        float fontSize = (textFontSize != 0f) ? textFontSize : font.size;
        Append("> Tj\n");
        Append(textRise + dy * fontSize / font.unitsPerEm);
        Append(" Ts\n");
        if (dx == 0) {
            Append("<");
            AppendGlyphUnkerned(font, gid);
            Append("> Tj\n");
        } else {
            float adjustment = 1000f * dx / font.unitsPerEm;
            Append("[");
            Append(-adjustment);
            Append(" <");
            AppendGlyphUnkerned(font, gid);
            Append("> ");
            Append(adjustment);
            Append("] TJ\n");
        }
        Append(textRise);
        Append(" Ts\n<");
    }

    /// <summary>
    /// Sets the brush color.
    /// Color.transparent leaves it unchanged.
    /// </summary>
    /// <param name="color">the color. See the Color class for predefined values or define your own using 0x00RRGGBB
    /// packed integers.</param>
    /// <returns>this Page object.</returns>
    public Page SetBrushColor(int color) {
        if (color == Color.transparent) {
            return this;
        }
        float r = ((color >> 16) & 0xff)/255f;
        float g = ((color >>  8) & 0xff)/255f;
        float b = ((color)       & 0xff)/255f;
        if (brushColorWritten && brushColor[0] == r && brushColor[1] == g && brushColor[2] == b) {
            return this;    // The content is drawn with this color already
        }
        return SetBrushColor(new float[] {r, g, b});
    }

    // Returns the components of a 0xRRGGBB color in an array that the next call fills again.
    internal float[] PackedToRGB(int color) {
        packedRGB[0] = ((color >> 16) & 0xff)/255f;
        packedRGB[1] = ((color >>  8) & 0xff)/255f;
        packedRGB[2] = ((color)       & 0xff)/255f;
        return packedRGB;
    }

    /// <summary>
    /// Sets the color for brush operations.
    /// </summary>
    /// <param name="rgbColor">the color.</param>
    /// <returns>this Page object.</returns>
    public Page SetBrushColor(float[] rgbColor) {
        if (!IsRGB(rgbColor)) {
            return this;
        }

        // Now set the brush color, to a copy that the caller cannot change
        if (brushColorWritten && brushColor[0] == rgbColor[0] && brushColor[1] == rgbColor[1]
                && brushColor[2] == rgbColor[2]) {
            return this;    // The content is drawn with this color already
        }
        this.brushColor = (float[]) rgbColor.Clone();
        brushColorWritten = true;

        // Proceed with setting the color (example)
        Append(rgbColor[0]);
        Append(Token.Space);
        Append(rgbColor[1]);
        Append(Token.Space);
        Append(rgbColor[2]);
        Append(" rg\n");
        return this;
    }

    /// <summary>
    /// Returns a copy of the current brush color as an RGB float array.
    /// </summary>
    /// <returns>
    /// A <c>float[]</c> containing the red, green, and blue components (0.0f to 1.0f) of the brush color.
    /// </returns>
    public float[] GetBrushColor() {
        return (float[]) brushColor.Clone();
    }

    /// <summary>
    /// Sets the pen color using a packed 0x00RRGGBB integer value.
    /// Color.transparent leaves it unchanged.
    /// </summary>
    /// <param name="color">
    /// The color value, where each component (red, green, blue) is packed into a 24-bit integer.
    /// You can use predefined colors from the <see cref="Color"/> class or define your own.
    /// </param>
    public Page SetPenColor(int color) {
        if (color == Color.transparent) {
            return this;
        }
        penChanges++;
        float r = ((color >> 16) & 0xff)/255f;
        float g = ((color >>  8) & 0xff)/255f;
        float b = ((color)       & 0xff)/255f;
        if (penColorWritten && penColor[0] == r && penColor[1] == g && penColor[2] == b) {
            return this;    // The content is drawn with this color already
        }
        return SetPenColor(new float[] {r, g, b});
    }

    /// <summary>
    /// Sets the pen color using an RGB color array.
    /// </summary>
    /// <param name="rgbColor">
    /// An array of three <see cref="float"/> values for red, green, and blue components (0.0f to 1.0f).
    /// </param>
    /// <remarks>
    /// Logs a warning and does not set the color if the values are out of range or the array is null.
    /// </remarks>
    public Page SetPenColor(float[] rgbColor) {
        penChanges++;
        if (!IsRGB(rgbColor)) {
            return this;
        }

        // Now set the pen color, to a copy that the caller cannot change
        if (penColorWritten && penColor[0] == rgbColor[0] && penColor[1] == rgbColor[1] && penColor[2] == rgbColor[2]) {
            return this;    // The content is drawn with this color already
        }
        this.penColor = (float[]) rgbColor.Clone();
        penColorWritten = true;

        // Proceed with setting the color (example)
        Append(rgbColor[0]);
        Append(Token.Space);
        Append(rgbColor[1]);
        Append(Token.Space);
        Append(rgbColor[2]);
        Append(" RG\n");
        return this;
    }

    /// <summary>
    /// Gets a copy of the current pen color as an RGB float array.
    /// </summary>
    /// <returns>
    /// A <c>float[]</c> with three elements: red, green, and blue components (0.0f to 1.0f).
    /// </returns>
    public float[] GetPenColor() {
        return (float[]) penColor.Clone();
    }

    /// <summary>
    /// Sets the color for brush operations using CMYK.
    /// This is the color used when drawing regular text and filling shapes.
    /// </summary>
    /// <param name="c">the cyan component is float value from 0.0f to 1.0f.</param>
    /// <param name="m">the magenta component is float value from 0.0f to 1.0f.</param>
    /// <param name="y">the yellow component is float value from 0.0f to 1.0f.</param>
    /// <param name="k">the black component is float value from 0.0f to 1.0f.</param>
    /// <returns>this Page object.</returns>
    public Page SetBrushColorCMYK(float c, float m, float y, float k) {
        AppendCMYK(c, m, y, k, " k\n");
        brushColor = CmykToRGB(c, m, y, k);
        brushColorWritten = false;
        return this;
    }

    /// <summary>
    /// Sets the color for stroking operations using CMYK.
    /// The pen color is used when drawing lines and splines.
    /// </summary>
    /// <param name="c">the cyan component is float value from 0.0f to 1.0f.</param>
    /// <param name="m">the magenta component is float value from 0.0f to 1.0f.</param>
    /// <param name="y">the yellow component is float value from 0.0f to 1.0f.</param>
    /// <param name="k">the black component is float value from 0.0f to 1.0f.</param>
    /// <returns>this Page object.</returns>
    public Page SetPenColorCMYK(float c, float m, float y, float k) {
        penChanges++;
        AppendCMYK(c, m, y, k, " K\n");
        penColor = CmykToRGB(c, m, y, k);
        penColorWritten = false;
        return this;
    }

    // Writes the color of c, m, y and k with the operator op, after
    // CheckCMYK.
    private void AppendCMYK(float c, float m, float y, float k, String op) {
        CheckCMYK();
        Append(c);
        Append(' ');
        Append(m);
        Append(' ');
        Append(y);
        Append(' ');
        Append(k);
        Append(op);
    }

    // Returns true for a color of red, green and blue values from 0 to 1;
    // false, which leaves the color as it was, for null, and for a value out
    // of range, of which it warns; and fails the document for fewer than
    // three values.
    private bool IsRGB(float[] rgbColor) {
        if (rgbColor == null) {
            return false;
        }
        if (rgbColor.Length < 3) {
            pdf.Fail(new ArgumentException(RGB_COUNT));
        }
        if (rgbColor[0] < 0f || rgbColor[0] > 1f ||
            rgbColor[1] < 0f || rgbColor[1] > 1f ||
            rgbColor[2] < 0f || rgbColor[2] > 1f) {
            Console.Error.WriteLine("Warning: RGB color values must be between 0f and 1f. Ignoring request.");
            return false;
        }
        return true;
    }

    // Fails the document when it cannot use a CMYK color. The output intent of
    // a PDF/A document is sRGB, an RGB profile, so its colors are gray or RGB
    // and not CMYK, as ISO 19005 asks of a device color space, as its images are.
    private void CheckCMYK() {
        if (pdf.IsPDFA()) {
            pdf.Fail(new InvalidOperationException("A document of " + pdf.compliance
                    + " cannot use a CMYK color: its output intent is sRGB, so its colors are gray or RGB."));
        }
    }

    // Returns a CMYK color converted to RGB the way the PDF specification
    // converts DeviceCMYK to DeviceRGB, for GetPenColor and GetBrushColor.
    private static float[] CmykToRGB(float c, float m, float y, float k) {
        return new float[] {
                1f - Math.Min(1f, c + k),
                1f - Math.Min(1f, m + k),
                1f - Math.Min(1f, y + k)};
    }

    /// <summary>
    /// Sets the line width to the default, 0.5 points, as every line PDFjet draws by default
    /// (9.1.9). SetPenWidth(0) is the thinnest line of the device, a pixel on a screen, faint or
    /// gone in print.
    /// </summary>
    /// <returns>this Page object.</returns>
    public Page SetDefaultPenWidth() {
        return SetPenWidth(0.5f);
    }

    /// <summary>
    /// The stroke dash pattern controls the pattern of dashes and gaps used to stroke paths.
    /// It is specified by a dash array and a dash phase.
    /// The elements of the dash array are positive numbers that specify the lengths of
    /// alternating dashes and gaps.
    /// The dash phase specifies the distance into the dash pattern at which to start the dash.
    /// The elements of both the dash array and the dash phase are expressed in user space units.
    /// <code>
    /// Examples of line dash patterns:
    ///
    ///     "[Array] Phase"     Appearance          Description
    ///     _______________     _________________   ____________________________________
    ///
    ///     "[] 0"              -----------------   Solid line
    ///     "[3] 0"             ---   ---   ---     3 units on, 3 units off, ...
    ///     "[2] 1"             -  --  --  --  --   1 on, 2 off, 2 on, 2 off, ...
    ///     "[2 1] 0"           -- -- -- -- -- --   2 on, 1 off, 2 on, 1 off, ...
    ///     "[3 5] 6"             ---     ---       2 off, 3 on, 5 off, 3 on, 5 off, ...
    ///     "[2 3] 11"          -   --   --   --    1 on, 3 off, 2 on, 3 off, 2 on, ...
    /// </code>
    /// </summary>
    /// <param name="strokeDashPattern">the stroke dash pattern.</param>
    /// <returns>this Page object.</returns>
    public Page SetStrokeDashPattern(String strokeDashPattern) {
        if (!IsDashPattern(strokeDashPattern)) {
            pdf.Fail(new ArgumentException("The dash pattern \"" + strokeDashPattern
                    + "\" is not an array of non-negative numbers, not all zero, "
                    + "followed by a phase, such as \"[3 3] 0\"."));
        }
        this.strokeDashPattern = strokeDashPattern;
        Append(strokeDashPattern);
        Append(" d\n");
        return this;
    }

    // The white space of the pattern is that of Go's \\s, which has no vertical tab.
    private const String WS = "[ \\t\\n\\f\\r]";
    // The message of a color of fewer than three components.
    internal const String RGB_COUNT = "An RGB color needs a red, a green and a blue value.";
    // The message of a transform of fewer than six values.
    internal const String TRANSFORM_COUNT =
            "A transform needs six values: the scale, the skew and the translation of x and y.";

    // The message of a path whose last curve has no end.
    internal const String PATH_ENDS_ON_CONTROL_POINT =
            "A path cannot end on a control point: a curve needs a point to end at after its control points.";

    // The most glyphs of a string of PDF/A, of two bytes each, and the message
    // of a text of more.
    internal const int MAX_PDFA_STRING_GLYPHS = 16383;
    internal const String PDFA_STRING_TOO_LONG =
            "A text of more than 16383 characters is a string longer than PDF/A allows, 32767 bytes: draw it as several lines.";

    // The message of a curve of the wrong control points.
    internal const String CURVE_CONTROL_POINTS =
            "A curve of a path has two \"c\" control points, or one \"v\" or \"y\" control point, before the point it ends at.";

    // Returns the error of the control points of the path, or null: a curve
    // has two "c" control points, or one "v" or "y" one, and a point to end
    // at. A "c" curve of one control point wrote "c" with four numbers, not
    // six, which readers refused (review of 12 October 2026, F11).
    internal static String PathError(List<Point> path) {
        int run = 0;
        char op = '\0';
        for (int i = 1; i < path.Count; i++) {
            char controlPoint = path[i].controlPoint;
            if (controlPoint != '\0') {
                if (run > 0 && controlPoint != op) {
                    return CURVE_CONTROL_POINTS;
                }
                op = controlPoint;
                run++;
            } else if (run > 0) {
                if ((op == 'c') != (run == 2) || run > 2) {
                    return CURVE_CONTROL_POINTS;
                }
                run = 0;
            }
        }
        return (run > 0) ? PATH_ENDS_ON_CONTROL_POINT : null;
    }

    private const String NUMBER = "[+-]?(?:[0-9]+(?:\\.[0-9]*)?|\\.[0-9]+)";
    private static readonly System.Text.RegularExpressions.Regex DASH_PATTERN =
            new System.Text.RegularExpressions.Regex(
                    "^" + WS + "*\\[" + WS + "*(" + NUMBER + "(?:" + WS + "+" + NUMBER + ")*)?" + WS + "*\\]" + WS
                    + "*" + NUMBER + WS + "*\\z");

    // Returns true for a dash array of non-negative numbers, not all zero, and a
    // phase, like "[3 3] 0"; "[] 0" is a solid line.
    internal static bool IsDashPattern(String pattern) {
        if (pattern == null) {
            return false;
        }
        System.Text.RegularExpressions.Match m = DASH_PATTERN.Match(pattern);
        if (!m.Success) {
            return false;
        }
        String lengths = m.Groups[1].Value;
        if (lengths.Length == 0) {
            return true;
        }
        bool notAllZero = false;
        foreach (String length in System.Text.RegularExpressions.Regex.Split(lengths, WS + "+")) {
            if (length.StartsWith("-", StringComparison.Ordinal)) {
                return false;
            }
            if (Double.Parse(length, System.Globalization.CultureInfo.InvariantCulture) != 0.0) {
                notAllZero = true;
            }
        }
        return notAllZero;
    }

    /// <summary>
    /// Sets the default stroke pattern to be solid line or curve.
    /// </summary>
    /// <returns>this Page object.</returns>
    public Page SetDefaultStrokeDashPattern() {
        this.strokeDashPattern = "[] 0";
        Append(strokeDashPattern);
        Append(" d\n");
        return this;
    }

    /// <summary>
    /// Sets the pen width that will be used to draw lines and splines on this page.
    /// </summary>
    /// <param name="width">the pen width.</param>
    /// <returns>this Page object.</returns>
    public Page SetPenWidth(float width) {
        penChanges++;
        if (width < 0f) {
            pdf.Fail(new ArgumentException("The pen width cannot be negative."));
        }
        if (penWidthWritten && width == this.penWidth) {
            return this;    // The content is drawn with this width already
        }
        this.penWidth = width;
        penWidthWritten = true;
        Append(width);
        Append(" w\n");
        return this;
    }

    /// <summary>Returns the current pen width.</summary>
    public float GetPenWidth() {
        return this.penWidth;
    }

    /// <summary>
    /// Sets the current line cap style.
    /// </summary>
    /// <param name="style">the cap style of the current line.
    /// Supported values: CapStyle.BUTT, CapStyle.ROUND and CapStyle.PROJECTING_SQUARE</param>
    /// <returns>this Page object.</returns>
    public Page SetLineCapStyle(CapStyle style) {
        this.lineCapStyle = style;
        Append((Int32) style);
        Append(" J\n");
        return this;
    }

    /// <summary>
    /// Sets the line join style.
    /// </summary>
    /// <param name="style">the line join style code.
    /// Supported values: JoinStyle.MITER, JoinStyle.ROUND and JoinStyle.BEVEL</param>
    /// <returns>this Page object.</returns>
    public Page SetLineJoinStyle(JoinStyle style) {
        this.lineJoinStyle = style;
        Append((Int32) style);
        Append(" j\n");
        return this;
    }

    /// <summary>
    /// Moves the pen to the absolute point (x, y) on the page.
    /// </summary>
    /// <param name="x">Horizontal coordinate of the new position.</param>
    /// <param name="y">Vertical coordinate (before Y‑axis flip).</param>
    /// <remarks>
    /// Converts Y to <c>height - y</c> because the renderer uses a top‑left origin.
    /// Appends a move‑to command in the form “x y m\n”.
    /// </remarks>
    public void MoveTo(float x, float y) {
        Append(x);
        Append(' ');
        Append(height - y);
        Append(" m\n");
    }

    /// <summary>
    /// Draws a line from the current pen position to the point with coordinates (x, y),
    /// </summary>
    /// <param name="x">The horizontal offset for the line endpoint.</param>
    /// <param name="y">The vertical offset for the line endpoint (before Y‑axis inversion).</param>
    public void LineTo(float x, float y) {
        Append(x);
        Append(' ');
        Append(height - y);
        Append(" l\n");
    }

    /// <summary>
    /// Strokes the current path using the active pen color.
    /// </summary>
    public void StrokePath() {
        Append("S\n");
    }

    /// <summary>
    /// Closes the current path and then strokes it using the active pen color.
    /// </summary>
    public void ClosePath() {
        Append("s\n");
    }

    /// <summary>
    /// Closes the current path and fills it using the active brush color.
    /// </summary>
    public void FillPath() {
        Append("f\n");
    }

    /// <summary>
    /// Draws the outline of a rectangle using the current pen color.
    /// </summary>
    /// <param name="x">X‑coordinate of the top left corner.</param>
    /// <param name="y">Y‑coordinate of the top left corner.</param>
    /// <param name="w">Rectangle width.</param>
    /// <param name="h">Rectangle height.</param>
    public void DrawRect(float x, float y, float w, float h) {
        MoveTo(x, y);
        LineTo(x + w, y);
        LineTo(x + w, y + h);
        LineTo(x, y + h);
        ClosePath();          // close and stroke
    }

    /// <summary>
    /// Fills a rectangle using the current brush color.
    /// </summary>
    /// <param name="x">X‑coordinate of the top left corner.</param>
    /// <param name="y">Y‑coordinate of the top left corner.</param>
    /// <param name="w">Rectangle width.</param>
    /// <param name="h">Rectangle height.</param>
    public void FillRect(float x, float y, float w, float h) {
        FillRectBetween(x, y, x + w, y + h);
    }

    // Fills the rectangle between the corners (x1, y1) and (x2, y2), for a
    // caller that has the corners, so its edges are not rounded from a width
    // and a height.
    internal void FillRectBetween(float x1, float y1, float x2, float y2) {
        float left = x1;
        float right = x2;
        float top = height - y1;
        float bottom = height - y2;
        if (Math.Abs(left) < 100000f && Math.Abs(right) < 100000f
                && Math.Abs(top) < 100000f && Math.Abs(bottom) < 100000f) {
            // One re operator, where four path operators drew the rectangle.
            // The corners are rounded as the path wrote them, and the width
            // and the height are their differences, so the edges stay where
            // the path put them; below 100000 a float holds hundredths
            // closely enough to be written back as the same hundredths.
            int xLeft = FastFloat.ToHundredths(left);
            int yBottom = FastFloat.ToHundredths(bottom);
            Append(xLeft / 100f);
            Append(' ');
            Append(yBottom / 100f);
            Append(' ');
            Append((FastFloat.ToHundredths(right) - xLeft) / 100f);
            Append(' ');
            Append((FastFloat.ToHundredths(top) - yBottom) / 100f);
            Append(" re\nf\n");
        } else {
            // Outside the page by far, or NaN, which MoveTo refuses.
            MoveTo(x1, y1);
            LineTo(x2, y1);
            LineTo(x2, y2);
            LineTo(x1, y2);
            FillPath();
        }
    }

    /// <summary>
    /// Draws a path consisting of multiple points using the specified path operator.
    /// Supports both straight line segments and Bézier curve segments with control points.
    /// </summary>
    /// <param name="path">The list of points defining the path. The first point sets the starting position,
    /// subsequent points define line segments or curve control points. Fewer than two points paint nothing.</param>
    /// <param name="pathOperator">The path painting operator to apply, for example PathOperator.STROKE or
    /// PathOperator.FILL.</param>
    /// <remarks>
    /// <para>
    /// The method processes points as follows:
    /// <list type="bullet">
    /// <item>Starts with MoveTo() to position at the first point</item>
    /// <item>For each subsequent point:
    /// <list type="bullet">
    /// <item>If the point has a controlPoint set: stores it for curve definition</item>
    /// <item>If the point has no controlPoint:
    /// <list type="bullet">
    /// <item>If previous point had controlPoint: completes curve definition</item>
    /// <item>Otherwise: creates straight line segment using LineTo()</item>
    /// </list>
    /// </item>
    /// </list>
    /// </item>
    /// <item>Applies the specified path operator at the end</item>
    /// </list>
    /// </para>
    /// <para>
    /// This method supports both simple polygonal paths and complex paths with Bézier curves.
    /// Control points should have their controlPoint property set to indicate curve type
    /// (e.g., 'C' for cubic Bézier, 'Q' for quadratic Bézier). A path that ends on a
    /// control point, whose curve has no end, is refused and nothing of it is drawn.
    /// </para>
    /// </remarks>
    /// <example>
    /// <code>
    /// // Drawing a rectangle with straight lines
    /// List&lt;Point&gt; rect = new List&lt;Point&gt; {
    ///     new Point(100, 100),
    ///     new Point(200, 100),
    ///     new Point(200, 200),
    ///     new Point(100, 200)
    /// };
    /// DrawPath(rect, PathOperator.STROKE);
    /// </code>
    ///
    /// <code>
    /// // Drawing a cubic Bézier curve
    /// List&lt;Point&gt; curve = new List&lt;Point&gt; {
    ///     new Point(100, 100),           // Start point
    ///     new Point(150, 50, Point.CONTROL_POINT_C),    // First control point
    ///     new Point(250, 150, Point.CONTROL_POINT_C),   // Second control point
    ///     new Point(300, 100)            // End point
    /// };
    /// DrawPath(curve, PathOperator.STROKE);
    /// </code>
    /// </example>
    /// <seealso cref="Point"/>
    /// <seealso cref="PathOperator"/>
    public void DrawPath(List<Point> path, PathOperator pathOperator) {
        if (path.Count < 2) {
            return; // A path needs two points to paint anything.
        }
        String message = PathError(path);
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

    /// <summary>
    /// Draws an ellipse on the page using the current pen color.
    /// </summary>
    /// <param name="x">the x coordinate of the center of the ellipse to be drawn.</param>
    /// <param name="y">the y coordinate of the center of the ellipse to be drawn.</param>
    /// <param name="r1">the horizontal radius of the ellipse to be drawn.</param>
    /// <param name="r2">the vertical radius of the ellipse to be drawn.</param>
    public void DrawEllipse(
            float x,
            float y,
            float r1,
            float r2) {
        DrawEllipse(x, y, r1, r2, PathOperator.STROKE);
    }

    /// <summary>
    /// Draws a circle on the page.
    /// The outline of the circle is drawn using the current pen color.
    /// </summary>
    /// <param name="x">the x coordinate of the center of the circle to be drawn.</param>
    /// <param name="y">the y coordinate of the center of the circle to be drawn.</param>
    /// <param name="r">the radius of the circle to be drawn.</param>
    public void DrawCircle(float x, float y, float r) {
        DrawEllipse(x, y, r, r, PathOperator.STROKE);
    }

    /// <summary>
    /// Fills an ellipse on the page using the current brush color.
    /// </summary>
    /// <param name="x">the x coordinate of the center of the ellipse to be drawn.</param>
    /// <param name="y">the y coordinate of the center of the ellipse to be drawn.</param>
    /// <param name="r1">the horizontal radius of the ellipse to be drawn.</param>
    /// <param name="r2">the vertical radius of the ellipse to be drawn.</param>
    public void FillEllipse(float x, float y, float r1, float r2) {
        DrawEllipse(x, y, r1, r2, PathOperator.FILL);
    }

    /// <summary>
    /// Fills a circle on the page using the current brush color.
    /// </summary>
    /// <param name="x">the x coordinate of the center of the circle to be filled.</param>
    /// <param name="y">the y coordinate of the center of the circle to be filled.</param>
    /// <param name="r">the radius of the circle to be filled.</param>
    public void FillCircle(float x, float y, float r) {
        DrawEllipse(x, y, r, r, PathOperator.FILL);
    }

    /// <summary>
    /// Draws an ellipse on the page and fills it using the current brush color.
    /// </summary>
    /// <param name="x">the x coordinate of the center of the ellipse to be drawn.</param>
    /// <param name="y">the y coordinate of the center of the ellipse to be drawn.</param>
    /// <param name="r1">the horizontal radius of the ellipse to be drawn.</param>
    /// <param name="r2">the vertical radius of the ellipse to be drawn.</param>
    /// <param name="pathOperator">the path operator.</param>
    internal void DrawEllipse(
            float x,
            float y,
            float r1,
            float r2,
            PathOperator pathOperator) {
        // The best 4-spline magic number
        float m4 = 0.55228f;
        // Starting point
        MoveTo(x, y - r2);

        AppendPointXY(x + m4*r1, y - r2);
        AppendPointXY(x + r1, y - m4*r2);
        AppendPointXY(x + r1, y);
        Append("c\n");

        AppendPointXY(x + r1, y + m4*r2);
        AppendPointXY(x + m4*r1, y + r2);
        AppendPointXY(x, y + r2);
        Append("c\n");

        AppendPointXY(x - m4*r1, y + r2);
        AppendPointXY(x - r1, y + m4*r2);
        AppendPointXY(x - r1, y);
        Append("c\n");

        AppendPointXY(x - r1, y - m4*r2);
        AppendPointXY(x - m4*r1, y - r2);
        AppendPointXY(x, y - r2);
        Append("c\n");

        Append(pathOperator.ToOperator());
        Append('\n');
    }

    /// <summary>
    /// Draws a point on the page using the current pen color.
    /// </summary>
    /// <param name="p">the point.</param>
    public void DrawPoint(Point p) {
        if (p.shape != Shape.INVISIBLE) {
            List<Point> list;
            if (p.shape == Shape.CIRCLE) {
                DrawEllipse(p.x, p.y, p.r, p.r, p.GetPathOperator());
            } else if (p.shape == Shape.DIAMOND) {
                list = new List<Point>();
                list.Add(new Point(p.x, p.y - p.r*1.2f));
                list.Add(new Point(p.x + p.r*1.2f, p.y));
                list.Add(new Point(p.x, p.y + p.r*1.2f));
                list.Add(new Point(p.x - p.r*1.2f, p.y));
                DrawPath(list, p.GetPathOperator());
            } else if (p.shape == Shape.BOX) {
                list = new List<Point>();
                list.Add(new Point(p.x - p.r*0.886f, p.y - p.r*0.886f));
                list.Add(new Point(p.x + p.r*0.886f, p.y - p.r*0.886f));
                list.Add(new Point(p.x + p.r*0.886f, p.y + p.r*0.886f));
                list.Add(new Point(p.x - p.r*0.886f, p.y + p.r*0.886f));
                DrawPath(list, p.GetPathOperator());
            } else if (p.shape == Shape.PLUS) {
                DrawLine(p.x - p.r, p.y, p.x + p.r, p.y);
                DrawLine(p.x, p.y - p.r, p.x, p.y + p.r);
            } else if (p.shape == Shape.UP_ARROW) {
                list = new List<Point>();
                list.Add(new Point(p.x, p.y - p.r));
                list.Add(new Point(p.x + p.r, p.y + p.r));
                list.Add(new Point(p.x - p.r, p.y + p.r));
                list.Add(new Point(p.x, p.y - p.r));
                DrawPath(list, p.GetPathOperator());
            } else if (p.shape == Shape.DOWN_ARROW) {
                list = new List<Point>();
                list.Add(new Point(p.x - p.r, p.y - p.r));
                list.Add(new Point(p.x + p.r, p.y - p.r));
                list.Add(new Point(p.x, p.y + p.r));
                list.Add(new Point(p.x - p.r, p.y - p.r));
                DrawPath(list, p.GetPathOperator());
            } else if (p.shape == Shape.LEFT_ARROW) {
                list = new List<Point>();
                list.Add(new Point(p.x + p.r, p.y + p.r));
                list.Add(new Point(p.x - p.r, p.y));
                list.Add(new Point(p.x + p.r, p.y - p.r));
                list.Add(new Point(p.x + p.r, p.y + p.r));
                DrawPath(list, p.GetPathOperator());
            } else if (p.shape == Shape.RIGHT_ARROW) {
                list = new List<Point>();
                list.Add(new Point(p.x - p.r, p.y - p.r));
                list.Add(new Point(p.x + p.r, p.y));
                list.Add(new Point(p.x - p.r, p.y + p.r));
                list.Add(new Point(p.x - p.r, p.y - p.r));
                DrawPath(list, p.GetPathOperator());
            } else if (p.shape == Shape.HORIZONTAL_DASH) {
                DrawLine(p.x - p.r, p.y, p.x + p.r, p.y);
            } else if (p.shape == Shape.VERTICAL_DASH) {
                DrawLine(p.x, p.y - p.r, p.x, p.y + p.r);
            } else if (p.shape == Shape.X_MARK) {
                DrawLine(p.x - p.r, p.y - p.r, p.x + p.r, p.y + p.r);
                DrawLine(p.x - p.r, p.y + p.r, p.x + p.r, p.y - p.r);
            } else if (p.shape == Shape.MULTIPLY) {
                DrawLine(p.x - p.r, p.y - p.r, p.x + p.r, p.y + p.r);
                DrawLine(p.x - p.r, p.y + p.r, p.x + p.r, p.y - p.r);
                DrawLine(p.x - p.r, p.y, p.x + p.r, p.y);
                DrawLine(p.x, p.y - p.r, p.x, p.y + p.r);
            } else if (p.shape == Shape.STAR) {
                list = new List<Point>();
                for (int i = 0; i < 10; i++) {
                    double theta = i * 36 * (Math.PI / 180.0);
                    double radius = (i % 2 == 0) ? p.r*1.147 : p.r*0.38196*1.147;
                    double x = p.x + radius * Math.Sin(theta);
                    double y = p.y - radius * Math.Cos(theta);  // minus because y grows down
                    list.Add(new Point((float) x, (float) y));
                }
                DrawPath(list, p.GetPathOperator());
            }
        }
    }

    /// <summary>
    /// Sets the text rendering mode.
    /// </summary>
    /// <param name="mode">the rendering mode.</param>
    /// <returns>this Page object.</returns>
    public Page SetTextRenderingMode(int mode) {
        if (mode >= 0 && mode <= 7) {
            this.renderingMode = mode;
        } else {
            throw new ArgumentException("Invalid text rendering mode: " + mode.ToString(CultureInfo.InvariantCulture));
        }
        return this;
    }

    /// <summary>
    /// Sets the rotation of the text that is drawn next. A positive angle turns
    /// clockwise, as every rotation in PDFjet turns, and a negative angle
    /// counterclockwise.
    /// </summary>
    /// <param name="degrees">the angle.</param>
    /// <returns>this Page object.</returns>
    public Page SetTextRotation(int degrees) {
        // The text matrix turns counterclockwise, as PDF does.
        degrees = -degrees;
        if (degrees > 360) degrees %= 360;
        if (degrees < 0) degrees = degrees % 360 + 360;
        if (degrees == 0) {
            tmx = new float[] {1f,  0f,  0f,  1f};
        } else if (degrees == 90) {
            tmx = new float[] {0f,  1f, -1f,  0f};
        } else if (degrees == 180) {
            tmx = new float[] {-1f,  0f,  0f, -1f};
        } else if (degrees == 270) {
            tmx = new float[] {0f, -1f,  1f,  0f};
        } else if (degrees == 360) {
            tmx = new float[] {1f,  0f,  0f,  1f};
        } else {
            float sinOfAngle = (float) Math.Sin(degrees * (Math.PI / 180));
            float cosOfAngle = (float) Math.Cos(degrees * (Math.PI / 180));
            tmx = new float[] {cosOfAngle, sinOfAngle, -sinOfAngle, cosOfAngle};
        }
        // The sine and the cosine are written with five decimals: hundredths
        // would turn the text by another angle, by 1.15 degrees for 1.
        tm0 = FastFloat.ToPreciseByteArray(tmx[0]);
        tm1 = FastFloat.ToPreciseByteArray(tmx[1]);
        tm2 = FastFloat.ToPreciseByteArray(tmx[2]);
        tm3 = FastFloat.ToPreciseByteArray(tmx[3]);
        return this;
    }

    /// <summary>
    /// Sets the text rotation and the text rendering mode of the page to none
    /// and to fill, the ones a chart draws its text with, and returns what puts
    /// back the ones the page had. The charts drew their text in the rotation
    /// and the mode the program had left on the page, and BarChart then set the
    /// rotation to none.
    /// </summary>
    internal Action PlainText() {
        float[] tmx = this.tmx;
        byte[] tm0 = this.tm0;
        byte[] tm1 = this.tm1;
        byte[] tm2 = this.tm2;
        byte[] tm3 = this.tm3;
        int mode = this.renderingMode;
        SetTextRotation(0);
        this.renderingMode = 0;
        return () => {
            this.tmx = tmx;
            this.tm0 = tm0;
            this.tm1 = tm1;
            this.tm2 = tm2;
            this.tm3 = tm3;
            this.renderingMode = mode;
        };
    }

    /// <summary>
    /// Draws a cubic bezier curve starting from the current point to the end point p3
    /// </summary>
    /// <param name="x1">first control point x</param>
    /// <param name="y1">first control point y</param>
    /// <param name="x2">second control point x</param>
    /// <param name="y2">second control point y</param>
    /// <param name="x3">end point x</param>
    /// <param name="y3">end point y</param>
    public void CurveTo(
            float x1, float y1, float x2, float y2, float x3, float y3) {
        Append(x1);
        Append(' ');
        Append(height - y1);
        Append(' ');
        Append(x2);
        Append(' ');
        Append(height - y2);
        Append(' ');
        Append(x3);
        Append(' ');
        Append(height - y3);
        Append(" c\n");
    }

    /// <summary>
    /// Adds a circular arc to the current path.
    /// </summary>
    /// <param name="x">the x coordinate of the center.</param>
    /// <param name="y">the y coordinate of the center.</param>
    /// <param name="r">the radius.</param>
    /// <param name="startAngle">the start angle in degrees.</param>
    /// <param name="sweepDegrees">the sweep angle in degrees.</param>
    /// <returns>the control points and the end point of the last curve segment.</returns>
    public float[] AddCircularArcToPath(
            float x, float y, float r, float startAngle, float sweepDegrees) {
        return AddArcToPath(x, y, r, r, startAngle, sweepDegrees);
    }

    /// <summary>
    /// Adds an elliptical arc to the current path.
    /// </summary>
    /// <param name="x">the x coordinate of the center.</param>
    /// <param name="y">the y coordinate of the center.</param>
    /// <param name="rx">the horizontal radius.</param>
    /// <param name="ry">the vertical radius.</param>
    /// <param name="startAngle">the start angle in degrees.</param>
    /// <param name="sweepDegrees">the sweep angle in degrees.</param>
    /// <returns>the control points and the end point of the last curve segment.</returns>
    public float[] AddArcToPath(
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

        if (!IsArcSweep(sweepDegrees)) {
            return new float[] { x1, y1, x2, y2, x3, y3 };
        }
        sweepDegrees = Math.Max(-360f, Math.Min(360f, sweepDegrees));
        int numSegments = (int)Math.Ceiling(Math.Abs(sweepDegrees) / 90.0);
        double angleRad = startAngle * Math.PI / 180.0;
        double deltaPerSeg = (sweepDegrees / numSegments) * Math.PI / 180.0;
        for (int i = 0; i < numSegments; i++) {
            double segStart = angleRad;
            double segEnd   = angleRad + deltaPerSeg;
            double deltaRad = segEnd - segStart; // guaranteed ≤ ±π/2

            // Calculate safe κ
            float k = (float)(4.0 / 3.0 * Math.Tan(deltaRad / 4.0));

            float cosStart = (float)Math.Cos(segStart);
            float sinStart = (float)Math.Sin(segStart);
            float cosEnd   = (float)Math.Cos(segEnd);
            float sinEnd   = (float)Math.Sin(segEnd);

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
                MoveTo(x0, y0);
            }
            CurveTo(x1, y1, x2, y2, x3, y3);

            angleRad = segEnd;
        }

        return new float[6] { x1, y1, x2, y2, x3, y3 };
    }

    // Returns false for a sweep of an arc that draws nothing: 0, or one that is
    // not a number or is infinite, which is refused, as it would take a curve
    // for every quarter turn of it. A sweep of more than a full turn either
    // way is drawn as a full turn.
    internal bool IsArcSweep(float sweepDegrees) {
        if (float.IsNaN(sweepDegrees) || float.IsInfinity(sweepDegrees)) {
            pdf.Fail(new ArgumentException("The sweep of an arc must be a finite number of degrees."));
            return false;
        }
        return sweepDegrees != 0f;
    }

    /// <summary>
    /// Draws a bezier curve starting from the current point.
    /// <strong>Please note:</strong> You must call the StrokePath,
    /// ClosePath or FillPath methods after the last BezierCurveTo call.
    /// <para><i>Author:</i> <strong>Pieter Libin</strong>, pieter@emweb.be</para>
    /// </summary>
    /// <param name="p1">this first control point.</param>
    /// <param name="p2">this second control point.</param>
    /// <param name="p3">this end point.</param>
    public void BezierCurveTo(Point p1, Point p2, Point p3) {
        Append(p1);
        Append(p2);
        Append(p3);
        Append("c\n");
    }

    /// <summary>Sets the font and font size used to draw text.</summary>
    internal Page SetTextFont(Font font, float fontSize) {
        return WriteTextFont(font, fontSize, false);
    }

    // Sets the text font; precise is for SVG text, whose size is in the units of
    // the image: with a scale in the text matrix, 0.125 written as 0.13 is 4% too
    // large, and 0.004 written as 0 draws nothing.
    private Page WriteTextFont(Font font, float fontSize, bool precise) {
        if (font.pdf != null && font.pdf != pdf) {
            pdf.Fail(new ArgumentException("The font belongs to another PDF."));
        }
        this.textFontSize = fontSize;
        // The size as it was written counts too: 0.125 written as 0.13 for text
        // drawn before is not the 0.125 of SVG text in the same font.
        if (writtenFont == font && writtenFontSize == fontSize
                && writtenFontPrecise == precise) {
            return this;    // The text is drawn in this font already
        }
        writtenFont = font;
        writtenFontSize = fontSize;
        writtenFontPrecise = precise;
        if (font.pdf == null || font.pdf == pdf) {
            font.referenced = true;     // Never a write to the font of another PDF
        }
        if (form != null) {
            String name = (font.fontID != null)
                    ? font.fontID : "F" + font.objNumber.ToString(CultureInfo.InvariantCulture);
            KeepResource(new ReadResource("/Font", "/" + name, null, 0, font));
        }
        if (font.fontID != null) {
            Append('/');
            Append(font.fontID);
        } else {
            Append("/F");
            Append(font.objNumber);
        }
        Append(Token.Space);
        if (precise) {
            AppendPrecise(fontSize);
        } else {
            Append(fontSize);
        }
        Append(" Tf\n");
        return this;
    }

    // Code provided by:
    // Dominique Andre Gunia <contact@dgunia.de>
    // <<
    /// <summary>Draws the outline of a rectangle with rounded corners using the current pen color.</summary>
    /// <param name="x">the x coordinate of the top left corner.</param>
    /// <param name="y">the y coordinate of the top left corner.</param>
    /// <param name="w">the width.</param>
    /// <param name="h">the height.</param>
    /// <param name="r1">the horizontal radius of the corners.</param>
    /// <param name="r2">the vertical radius of the corners.</param>
    public void DrawRoundedRect(float x, float y, float w, float h, float r1, float r2) {
        DrawRoundedRect(x, y, w, h, r1, r2, PathOperator.STROKE);
    }

    /// <summary>Fills a rectangle with rounded corners using the current brush color.</summary>
    /// <param name="x">the x coordinate of the top left corner.</param>
    /// <param name="y">the y coordinate of the top left corner.</param>
    /// <param name="w">the width.</param>
    /// <param name="h">the height.</param>
    /// <param name="r1">the horizontal radius of the corners.</param>
    /// <param name="r2">the vertical radius of the corners.</param>
    public void FillRoundedRect(float x, float y, float w, float h, float r1, float r2) {
        DrawRoundedRect(x, y, w, h, r1, r2, PathOperator.FILL);
    }

    // Draws a rectangle with rounded corners with the path operator.
    private void DrawRoundedRect(
            float x,
            float y,
            float w,
            float h,
            float r1,
            float r2,
            PathOperator pathOperator) {
        // The best 4-spline magic number
        float m4 = 0.55228f;
        List<Point> points = new List<Point>();

        // Starting point
        points.Add(new Point(x + w - r1, y));
        points.Add(new Point(x + w - r1 + m4*r1, y, Point.CONTROL_POINT_C));
        points.Add(new Point(x + w, y + r2 - m4*r2, Point.CONTROL_POINT_C));
        points.Add(new Point(x + w, y + r2));

        points.Add(new Point(x + w, y + h - r2));
        points.Add(new Point(x + w, y + h - r2 + m4*r2, Point.CONTROL_POINT_C));
        points.Add(new Point(x + w - m4*r1, y + h, Point.CONTROL_POINT_C));
        points.Add(new Point(x + w - r1, y + h));

        points.Add(new Point(x + r1, y + h));
        points.Add(new Point(x + r1 - m4*r1, y + h, Point.CONTROL_POINT_C));
        points.Add(new Point(x, y + h - m4*r2, Point.CONTROL_POINT_C));
        points.Add(new Point(x, y + h - r2));

        points.Add(new Point(x, y + r2));
        points.Add(new Point(x, y + r2 - m4*r2, Point.CONTROL_POINT_C));
        points.Add(new Point(x + m4*r1, y, Point.CONTROL_POINT_C));
        points.Add(new Point(x + r1, y));
        points.Add(new Point(x + w - r1, y));

        DrawPath(points, pathOperator);
    }

    /// <summary>
    /// Clips the path.
    /// </summary>
    public void ClipPath() {
        Append("W\n");
        Append("n\n");  // Close the path without painting it.
    }

    /// <summary>Sets the clipping path to the specified rectangle.</summary>
    public void ClipRect(float x, float y, float w, float h) {
        MoveTo(x, y);
        LineTo(x + w, y);
        LineTo(x + w, y + h);
        LineTo(x, y + h);
        ClipPath();
    }

    /// <summary>
    /// Saves the graphics state. Please see Example_30.
    /// </summary>
    public void SaveGraphicsState() {
        savedStates.Add(new State(brushColor, brushColorWritten, penColor, penColorWritten,
                penWidth, penWidthWritten, writtenFont, writtenFontSize,
                writtenFontPrecise, lineCapStyle, lineJoinStyle, strokeDashPattern, height));
        Append("q\n");
    }

    /// <summary>
    /// Sets the graphics state. Please see Example_30.
    /// </summary>
    /// <param name="gs">the graphics state to use.</param>
    /// <returns>this Page object.</returns>
    public Page SetGraphicsState(GraphicsState gs) {
        // PDF/A-1 has no transparency, and veraPDF refused the document
        // (review of 12 October 2026, R9).
        if (pdf.IsPDFA1() && (gs.GetAlphaStroking() < 1f || gs.GetAlphaNonStroking() < 1f)) {
            pdf.Fail(new InvalidOperationException("A document of " + pdf.compliance
                    + " cannot draw with an opacity below 1: PDF/A-1 has no transparency."));
        }
        if (pdf.IsPDFA1() && gs.GetBlendMode() != null && gs.GetBlendMode() != BlendMode.NORMAL) {
            pdf.Fail(new InvalidOperationException("A document of " + pdf.compliance
                    + " cannot draw with the blend mode " + gs.GetBlendMode().Value.ToPDFName()
                    + ": PDF/A-1 has no transparency."));
        }
        String state = gs.Entries();
        Int32 n;
        if (pdf.states.ContainsKey(state)) {
            n = pdf.states[state];
        } else {
            n = pdf.states.Count + 1;
            pdf.states[state] = n;
        }
        List<String> value = new List<String>(state.Split(' '));
        value.Insert(0, "<<");
        value.Add(">>");
        Append(ResourceName("/ExtGState", "/GS", n, value, 0));
        Append(" gs\n");
        return this;
    }

    // Returns the name of the shading of the entries in the resources, /Sh1
    // and on, one name for each shading however often it is drawn: the
    // gradients of SVG images.
    internal String ShadingName(String shading) {
        Int32 n;
        if (!pdf.shadings.TryGetValue(shading, out n)) {
            n = pdf.shadings.Count + 1;
            pdf.shadings[shading] = n;
        }
        List<String> value = new List<String>(shading.Split(' '));
        value.Insert(0, "<<");
        value.Add(">>");
        return ResourceName("/Shading", "/Sh", n, value, 0);
    }

    // Returns the name in the resources of the graphics state whose soft mask
    // is the luminosity of the shading of the entries, painted with the
    // content in the box: the fade of a gradient of an SVG image, whose
    // opacity changes from stop to stop. The mask is a transparency group, a
    // form XObject of its own, and the graphics state another object, which
    // refers to it; one of each for each mask however often it is drawn, /SM
    // and the number of the graphics state. On a page that was read they are
    // added to the objects at Complete, and the name is past those the page
    // holds.
    internal String SoftMaskName(String shading, String content, float[] box) {
        StringBuilder buf = new StringBuilder(64);
        for (int i = 0; i < box.Length; i++) {
            if (i > 0) {
                buf.Append(' ');
            }
            buf.Append(Encoding.ASCII.GetString(FastFloat.ToByteArray(box[i])));
        }
        String bbox = buf.ToString();
        String key = bbox + "\n" + content + "\n" + shading;
        if (pageObj != null) {
            ReadSoftMask mask;
            if (!pdf.readSoftMasks.TryGetValue(key, out mask)) {
                mask = new ReadSoftMask(pdf.readSoftMasks.Count + 1, bbox, content, shading);
                pdf.readSoftMasks[key] = mask;
            }
            return ReadResourceName("/ExtGState", "/SM", mask.n, mask);
        }
        Int32 n;
        if (!pdf.softMasks.TryGetValue(key, out n)) {
            byte[] stream = Encoding.ASCII.GetBytes(content);
            if (pdf.contentStreamsCompression) {
                stream = Compressor.Deflate(stream);
            }
            stream = pdf.Encrypted(stream);
            pdf.NewObj();
            pdf.Append("<<\n/Type /XObject\n/Subtype /Form\n/BBox [");
            pdf.Append(bbox);
            pdf.Append("]\n/Group << /S /Transparency /CS /DeviceGray >>\n/Resources << /Shading << /Sh1 << ");
            pdf.Append(shading);
            pdf.Append(" >> >> >>\n");
            if (pdf.contentStreamsCompression) {
                pdf.Append("/Filter /FlateDecode\n");
            }
            pdf.Append("/Length ");
            pdf.Append(stream.Length);
            pdf.Append("\n>>\nstream\n");
            pdf.Append(stream);
            pdf.Append("\nendstream\n");
            pdf.EndObj();
            int group = pdf.GetObjNumber();
            pdf.NewObj();
            pdf.Append("<< /Type /ExtGState /SMask << /Type /Mask /S /Luminosity /G ");
            pdf.Append(group);
            pdf.Append(" 0 R >> >>\n");
            pdf.EndObj();
            n = pdf.GetObjNumber();
            pdf.softMasks[key] = n;
        }
        return ResourceName("/ExtGState", "/SM", n, null, n);
    }

    // Adds the transparency group and the graphics state of the fade to the
    // objects, once for all the pages drawn on of the same objects, and returns
    // a reference to the graphics state.
    private List<String> AddSoftMaskObjects(ReadSoftMask mask, List<PDFobj> objects) {
        PDFobj state = mask.state;
        if (!InObjects(state, objects) && mask.form != null) {
            mask.form.AddToObjects(this, objects);
            state = new PDFobj();
            state.number = objects.Count + 1;
            state.dict.AddRange(PageForm.MaskEntries(mask.form.obj.number, mask.alpha));
            objects.Add(state);
            mask.state = state;
        } else if (!InObjects(state, objects)) {
            byte[] stream = Encoding.ASCII.GetBytes(mask.content);
            PDFobj group = new PDFobj();
            group.number = objects.Count + 1;
            group.dict.AddRange(new String[] {"<<", "/Type", "/XObject", "/Subtype", "/Form", "/BBox", "["});
            group.dict.AddRange(mask.bbox.Split(' '));
            group.dict.AddRange(new String[] {"]", "/Group", "<<", "/S", "/Transparency", "/CS", "/DeviceGray", ">>",
                    "/Resources", "<<", "/Shading", "<<", "/Sh1", "<<"});
            group.dict.AddRange(mask.shading.Split(' '));
            group.dict.AddRange(new String[] {">>", ">>", ">>"});
            if (pdf.contentStreamsCompression) {
                stream = Compressor.Deflate(stream);
                group.dict.AddRange(new String[] {"/Filter", "/FlateDecode"});
            }
            group.dict.AddRange(new String[] {"/Length", stream.Length.ToString(CultureInfo.InvariantCulture), ">>"});
            group.stream = stream;
            objects.Add(group);
            state = new PDFobj();
            state.number = objects.Count + 1;
            state.dict.AddRange(new String[] {"<<", "/Type", "/ExtGState", "/SMask", "<<", "/Type", "/Mask", "/S",
                    "/Luminosity", "/G", group.number.ToString(CultureInfo.InvariantCulture), "0", "R", ">>", ">>"});
            objects.Add(state);
            mask.state = state;
        }
        return new List<String> {state.number.ToString(CultureInfo.InvariantCulture), "0", "R"};
    }

    // Draws what follows in a form, until EndForm. The form sets all it draws
    // with: the graphics state the group of a soft mask starts with is not one
    // a reader can be relied on for.
    internal void BeginForm() {
        form = new PageForm.Drawing(form, buf, renderingModeSet);
        buf = new MemoryStream(8192);
        renderingModeSet = true;
        SaveGraphicsState();
        brushColorWritten = false;
        penColorWritten = false;
        penWidthWritten = false;
        writtenFont = null;
        Append("[] 0 d\n0 J\n0 j\n4 M\n");
    }

    // Returns the form drawn since BeginForm, one for each content however
    // often it is drawn: its bounding box on the page, and the color space of
    // its transparency group, or null for none.
    internal PageForm EndForm(float[] box, String group) {
        PageForm drawn = new PageForm();
        drawn.bbox = NumbersOf(box, 0);
        drawn.group = group;
        return EndFormOf(drawn);
    }

    // Returns the tiling pattern whose tile was drawn since BeginForm: its
    // bounding box, how far one tile is from the next, across and up, and the
    // matrix from its space to that of the form it is the color in.
    internal PageForm EndTiling(float[] bbox, float[] steps, float[] matrix) {
        PageForm drawn = new PageForm();
        drawn.bbox = NumbersOf(bbox, bbox.Length);
        drawn.tiling = "/XStep " + Precise(steps[0]) + " /YStep " + Precise(steps[1])
                + " /Matrix [ " + MatrixOf(matrix) + " ]";
        return EndFormOf(drawn);
    }

    // Returns the six numbers of a matrix: what it scales and turns by in more
    // decimals than what it moves by.
    internal static String MatrixOf(float[] matrix) {
        return NumbersOf(matrix, 4);
    }

    // Returns the numbers, a space between them, the first of them, as many as
    // precise, in more decimals.
    internal static String NumbersOf(float[] numbers, int precise) {
        StringBuilder buffer = new StringBuilder(96);
        for (int i = 0; i < numbers.Length; i++) {
            if (i > 0) {
                buffer.Append(' ');
            }
            buffer.Append((i < precise) ? Precise(numbers[i])
                    : Encoding.ASCII.GetString(FastFloat.ToByteArray(numbers[i])));
        }
        return buffer.ToString();
    }

    private static String Precise(float value) {
        return Encoding.ASCII.GetString(FastFloat.ToPreciseByteArray(value));
    }

    // Ends the form being drawn.
    private PageForm EndFormOf(PageForm drawn) {
        RestoreGraphicsState();
        drawn.content = buf.ToArray();
        drawn.resources = form.resources;
        buf = form.buf;
        renderingModeSet = form.renderingModeSet;
        form = form.outer;
        // The names of a page that was read are raised by a number of its own
        int raised = (pageObj != null) ? resourceBase : -1;
        String key = raised.ToString(CultureInfo.InvariantCulture) + "\n" + drawn.bbox + "\n"
                + drawn.group + drawn.tiling + "\n" + Encoding.Latin1.GetString(drawn.content);
        PageForm made;
        if (pdf.forms.TryGetValue(key, out made)) {
            return made;
        }
        if (pageObj != null) {
            drawn.n = ++pdf.readStamps;     // Named among the stamps
        } else {
            drawn.Write(pdf);
            if (drawn.tiling == null) {
                pdf.formNumbers.Add(drawn.n);
            }
        }
        pdf.forms[key] = drawn;
        return drawn;
    }

    // Draws the form on the page, or in the form being drawn.
    internal void DrawForm(PageForm drawn) {
        Append(ReadResourceName("/XObject", "/Fm", drawn.n, null, drawn.n, (pageObj != null) ? drawn : null));
        Append(" Do\n");
    }

    // Fades what is drawn next by the form: by its luminosity, or by its alpha.
    internal void SetFormMask(PageForm drawn, bool alpha) {
        String key = String.Join(" ", PageForm.MaskEntries(drawn.n, alpha));
        if (pageObj != null) {
            ReadSoftMask mask;
            if (!pdf.readSoftMasks.TryGetValue(key, out mask)) {
                mask = new ReadSoftMask(pdf.readSoftMasks.Count + 1, drawn, alpha);
                pdf.readSoftMasks[key] = mask;
            }
            Append(ReadResourceName("/ExtGState", "/SM", mask.n, mask));
        } else {
            Int32 n;
            if (!pdf.softMasks.TryGetValue(key, out n)) {
                pdf.NewObj();
                pdf.Append(key);
                pdf.Append("\n");
                pdf.EndObj();
                n = pdf.GetObjNumber();
                pdf.softMasks[key] = n;
            }
            Append(ResourceName("/ExtGState", "/SM", n, null, n));
        }
        Append(" gs\n");
    }

    // Returns the name of the picture on the page, or in the form being drawn,
    // and adds it to the PDF the first time, or returns null when the PDF cannot
    // hold it.
    internal String PictureName(ImageData data) {
        if (pageObj != null) {
            ReadPicture picture;
            if (!pdf.readPictures.TryGetValue(data, out picture)) {
                picture = new ReadPicture(++pdf.readStamps, data);
                pdf.readPictures[data] = picture;
            }
            return ReadResourceName("/XObject", "/Pic", picture.n, picture);
        }
        Image image;
        if (!pdf.pictures.TryGetValue(data, out image)) {
            image = new Image(pdf, data);
            pdf.pictures[data] = image;
        }
        if (image.objNumber == 0) {
            return null;
        }
        return ResourceName("/XObject", "/Im", image.objNumber, null, image.objNumber);
    }

    // Sets the color of the fill, or of the stroke, in the form being drawn to
    // the tiling pattern.
    internal void SetTiling(PageForm tiling, bool stroke) {
        AppendPattern(ReadResourceName("/Pattern", "/T", tiling.n, null, tiling.n,
                (pageObj != null) ? tiling : null), stroke);
    }

    // Sets the color of the fill, or of the stroke, in the form being drawn to
    // the shading of the entries, by the matrix to the coordinates of the page,
    // its six numbers written. A pattern is in the coordinates of the form it
    // is a resource of, those of the page transformed or not, where a pattern
    // on the page would not move with the page.
    internal void SetPattern(String shading, String matrix, bool stroke) {
        String entries = "/Type /Pattern /PatternType 2 /Matrix [ " + matrix + " ] /Shading << " + shading + " >>";
        Int32 n;
        if (!pdf.patterns.TryGetValue(entries, out n)) {
            n = pdf.patterns.Count + 1;
            pdf.patterns[entries] = n;
        }
        List<String> value = new List<String>(entries.Split(' '));
        value.Insert(0, "<<");
        value.Add(">>");
        AppendPattern(ResourceName("/Pattern", "/P", n, value, 0), stroke);
    }

    // Sets the color of the fill, or of the stroke, to the pattern of the name.
    private void AppendPattern(String name, bool stroke) {
        if (stroke) {
            Append("/Pattern CS\n" + name + " SCN\n");
            penColorWritten = false;
        } else {
            Append("/Pattern cs\n" + name + " scn\n");
            brushColorWritten = false;
        }
    }

    /// <summary>
    /// Restores the graphics state. Please see Example_30.
    /// </summary>
    public void RestoreGraphicsState() {
        if (savedStates.Count == 0) {
            pdf.Fail(new InvalidOperationException(
                    "RestoreGraphicsState was called without a matching SaveGraphicsState."));
        }
        if (savedStates.Count > 0) {
            State state = savedStates[savedStates.Count - 1];
            savedStates.RemoveAt(savedStates.Count - 1);
            penChanges++;
            brushColor = state.GetBrushColor();
            brushColorWritten = state.GetBrushColorWritten();
            penColor = state.GetPenColor();
            penColorWritten = state.GetPenColorWritten();
            penWidth = state.GetPenWidth();
            penWidthWritten = state.GetPenWidthWritten();
            writtenFont = state.GetWrittenFont();
            writtenFontSize = state.GetWrittenFontSize();
            writtenFontPrecise = state.GetWrittenFontPrecise();
            lineCapStyle = state.GetLineCapStyle();
            lineJoinStyle = state.GetLineJoinStyle();
            strokeDashPattern = state.GetStrokeDashPattern();
            // Transform divides the height of the page by the vertical scale,
            // so the y coordinates that follow are measured in the space it
            // made; the state the transformation was saved before has the
            // height back.
            height = state.GetHeight();
        }
        Append("Q\n");
    }

    internal void AppendPointXY(float x, float y) {
        Append(x);
        Append(' ');
        Append(height - y);
        Append(' ');
    }

    internal void Append(Point point) {
        Append(point.x);
        Append(' ');
        Append(height - point.y);
        Append(' ');
    }

    internal void Append(String str) {
        if (str.Length <= 256) {
            // An operator or a short string is encoded on the stack, without
            // an array of its own. A char takes at most 3 bytes in UTF-8.
            Span<byte> bytes = stackalloc byte[str.Length * 3];
            buf.Write(bytes.Slice(0, System.Text.Encoding.UTF8.GetBytes(str, bytes)));
        } else {
            byte[] bytes = System.Text.Encoding.UTF8.GetBytes(str);
            buf.Write(bytes, 0, bytes.Length);
        }
    }

    internal void Append(int num) {
        Span<byte> digits = stackalloc byte[11];
        num.TryFormat(digits, out int length, default, System.Globalization.CultureInfo.InvariantCulture);
        buf.Write(digits.Slice(0, length));
    }

    internal void Append(float f) {
        if (!FastFloat.IsWritable(f)) {
            pdf.Fail(new ArgumentException(FastFloat.NOT_WRITABLE));
        }
        Span<byte> bytes = stackalloc byte[FastFloat.MAX_LENGTH];
        buf.Write(bytes.Slice(0, FastFloat.Write(f, bytes)));
    }

    // Returns true when the PDF of the page can hold the number: PDF/A-1 has a
    // limit of its own for those with a decimal point.
    internal bool CanHold(float value) {
        if (pdf.IsPDFA1()) {
            return Math.Abs(value) <= 32767f;   // False for NaN
        }
        return FastFloat.IsWritable(value);
    }

    // Appends a number of a scale, written with five decimals, as hundredths
    // would change the size: 0.125 was written as 0.13, 4% too large, and 0.004
    // as 0, which drew nothing (review of 30 October 2026, B6).
    internal void AppendPrecise(float f) {
        if (!FastFloat.IsWritable(f)) {
            pdf.Fail(new ArgumentException(FastFloat.NOT_WRITABLE));
        }
        Append(FastFloat.ToPreciseByteArray(f));
    }

    // Appends the cm operator of the rotation with the cosine and the sine,
    // written with five decimals, as hundredths would turn it by another
    // angle, by 1.15 degrees for 1.
    internal void AppendRotation(float cos, float sin) {
        // A NaN or infinite angle fails the document, as a NaN coordinate
        // does: it wrote 0 0 0 0 0 0 cm, and the content vanished (review of
        // 12 October 2026, F12).
        if (!FastFloat.IsWritable(cos) || !FastFloat.IsWritable(sin)) {
            pdf.Fail(new ArgumentException(FastFloat.NOT_WRITABLE));
        }
        Append(FastFloat.ToPreciseByteArray(cos));
        Append(' ');
        Append(FastFloat.ToPreciseByteArray(sin));
        Append(' ');
        Append(FastFloat.ToPreciseByteArray(-sin));
        Append(' ');
        Append(FastFloat.ToPreciseByteArray(cos));
        Append(" 0 0 cm\n");
    }

    internal void Append(char ch) {
        buf.WriteByte((byte) ch);
    }

    internal void Append(byte b) {
        buf.WriteByte(b);
    }

    /// <summary>
    /// Appends the specified array of bytes to the page.
    /// </summary>
    internal void Append(byte[] buffer) {
        buf.Write(buffer, 0, buffer.Length);
    }

    internal static readonly byte[] HEX = {
        (byte)'0', (byte)'1', (byte)'2', (byte)'3', (byte)'4', (byte)'5', (byte)'6', (byte)'7', (byte)'8', (byte)'9',
        (byte)'A', (byte)'B', (byte)'C', (byte)'D', (byte)'E', (byte)'F'
    };
    // Appends the glyph number as hexadecimal and records that the font draws
    // it, so that a subset of the font keeps it.
    private void AppendGlyph(Font font, int gid) {
        if (kernFont != null) {
            AppendKernedGlyph(font, gid);
            return;
        }
        font.UseGlyph(gid);
        AppendCodePointAsHex(gid);
    }

    // Appends the glyph of a kerned string, with the kerning of the pair it
    // ends before it. Apart from AppendGlyph, which stays small, as almost
    // every glyph drawn is not kerned.
    private void AppendKernedGlyph(Font font, int gid) {
        if (kernFont == font) {
            if (kernPrevious >= 0) {
                int kerning = font.GlyphKerning(kernPrevious, gid);
                if (kerning != 0) {
                    AppendKerning(font, kerning);
                }
            }
            kernPrevious = gid;
        }
        AppendGlyphUnkerned(font, gid);
    }

    // Appends the glyph as AppendGlyph does, with no kerning before it: a
    // space that stands in for a joiner or for a moved mark, and a moved mark,
    // each drawn in a TJ array of its own.
    private void AppendGlyphUnkerned(Font font, int gid) {
        font.UseGlyph(gid);
        AppendCodePointAsHex(gid);
    }

    // Ends the string of glyphs, moves the next glyph by the kerning, in font
    // units, and starts the string again: a TJ of the move alone is valid
    // wherever a string of glyphs is, in a span of actual text too.
    private void AppendKerning(Font font, int kerning) {
        Append("> Tj\n[");
        Append(-(1000f * kerning) / font.unitsPerEm);
        Append("] TJ\n<");
    }

    // A character of a string, four hexadecimal digits for the Basic
    // Multilingual Plane and six above it, where the largest code point is
    // 0x10FFFF. This is the innermost loop of every string drawn, so the
    // digits go on the stack, as they do in Append(float) and Append(int).
    internal void AppendCodePointAsHex(int codePoint) {
        if (codePoint <= 0xFFFF) {
            Span<byte> digits = stackalloc byte[4];
            digits[0] = HEX[(codePoint >> 12) & 0xF];
            digits[1] = HEX[(codePoint >> 8)  & 0xF];
            digits[2] = HEX[(codePoint >> 4)  & 0xF];
            digits[3] = HEX[(codePoint)       & 0xF];
            buf.Write(digits);
        } else {
            Span<byte> digits = stackalloc byte[6];
            digits[0] = HEX[(codePoint >> 20) & 0xF];
            digits[1] = HEX[(codePoint >> 16) & 0xF];
            digits[2] = HEX[(codePoint >> 12) & 0xF];
            digits[3] = HEX[(codePoint >> 8)  & 0xF];
            digits[4] = HEX[(codePoint >> 4)  & 0xF];
            digits[5] = HEX[(codePoint)       & 0xF];
            buf.Write(digits);
        }
    }

    private void DrawWord(
            Font font,
            StringBuilder buf,
            float[] color,
            Dictionary<String, Int32> highlightColors) {
        if (buf.Length > 0) {
            String str = buf.ToString();
            // A keyword is matched as written, or ignoring case when the map
            // holds it in lower case, as TextBlock.SetHighlightColors does
            int highlight;
            if (highlightColors.TryGetValue(str, out highlight) ||
                    highlightColors.TryGetValue(Util.LowerAsJava(str), out highlight)) {
                SetBrushColor(highlight);
            } else {
                SetBrushColor(color);
            }
            if (font.isCoreFont) {
                DrawASCIIWord(font, str);
            } else {
                Append("<");
                DrawUnicodeString(font, str);
                Append("> Tj\n");
            }
            buf.Length = 0;
        }
    }

    // Draws a word of colored text in a core font in a TJ array of its own,
    // moved first by the kerning of the pair it starts with the last character
    // of the word before it: StringWidth measures the whole text, and "Y."
    // with a colored "Y" was drawn wider than it measured, as each word was
    // kerned on its own (the review of 28 October 2026).
    private void DrawASCIIWord(Font font, String str) {
        Append("[");
        if (font.kernPairs) {
            String drawn = font.WithoutIgnorables(str);
            if (drawn.Length > 0) {
                int c1 = font.CoreFontCode(Util.CodePointAt(drawn, 0));
                if (kernFont == font && kernPrevious >= 0) {
                    int kerning = font.Kerning(kernPrevious, c1);
                    if (kerning != 0) {
                        Append(-kerning);
                    }
                }
                int last = drawn.Length - 1;
                if (last > 0 && Char.IsSurrogatePair(drawn, last - 1)) {
                    last--;
                }
                kernFont = font;
                kernPrevious = font.CoreFontCode(Util.CodePointAt(drawn, last));
            }
        }
        Append("<");
        DrawASCIIString(font, str);
        Append(">] TJ\n");
    }

    internal void DrawColoredString(
            Font font,
            String str,
            float[] color,
            Dictionary<String, Int32> highlightColors) {
        kernChain = true;
        try {
            DrawColoredWords(font, str, color, highlightColors);
        } finally {
            kernChain = false;
            kernFont = null;
        }
    }

    private void DrawColoredWords(
            Font font,
            String str,
            float[] color,
            Dictionary<String, Int32> highlightColors) {
        StringBuilder buf1 = new StringBuilder();
        StringBuilder buf2 = new StringBuilder();
        bool inWord = false;
        for (int i = 0; i < str.Length; ) {
            int count = (Util.CodePointAt(str, i) > 0xFFFF) ? 2 : 1;
            // A combining mark belongs to the character before it, so that a
            // word keeps its accents, which are placed on their letters and
            // matched with the word.
            if (!Util.IsMark(str, i)) {
                // A letter or a digit, as Char.IsLetterOrDigit has it, from
                // CharUnicodeInfo, whose data the .NET Framework build brings
                UnicodeCategory category = CharUnicodeInfo.GetUnicodeCategory(str, i);
                inWord = category <= UnicodeCategory.OtherLetter ||
                        category == UnicodeCategory.DecimalDigitNumber;
            }
            if (inWord) {
                DrawWord(font, buf2, color, highlightColors);
                buf1.Append(str, i, count);
            } else {
                DrawWord(font, buf1, color, highlightColors);
                buf2.Append(str, i, count);
            }
            i += count;
        }
        DrawWord(font, buf1, color, highlightColors);
        DrawWord(font, buf2, color, highlightColors);
    }

    internal void SetStructElementsPageObjNumber(int pageObjNumber) {
        foreach (StructElement element in structures) {
            element.pageObjNumber = pageObjNumber;
        }
    }

    /// <summary>Begins a marked content sequence with the structure, actual text and alternate description.</summary>
    public void AddBDC(
            StructElem structure,
            String actualText,
            String altDescription) {
        AddBDC(structure, null, actualText, altDescription);
    }

    /// <summary>Begins a marked content sequence with the structure, language, actual text and alternate
    /// description.</summary>
    public void AddBDC(
            StructElem structure,
            String language,
            String actualText,
            String altDescription) {
        AddBDC(structure, language, actualText, altDescription, null);
    }

    // Begins the marked content of a structure element that has attributes of
    // its own, like a table cell that holds its text and nothing else and so
    // needs no paragraph under it.
    internal void AddBDC(
            StructElem structure,
            String language,
            String actualText,
            String altDescription,
            String attributes) {
        // An artifact is not an element of the structure: what is drawn as
        // one, like a text line of the structure type Artifact, is marked as one.
        if (structure == StructElem.ARTIFACT) {
            AddArtifactBMC();
            return;
        }
        markedContentDepth++;
        if (structure == StructElem.FIGURE) {
            figure = null;  // Until it is made below, if it is tagged
        }
        if (pdf.IsTagged() && artifactDepth == 0) {
            // A figure stands for what it draws, which only the one who draws
            // it can say, so PDF/UA asks for a description of every one.
            if (structure == StructElem.FIGURE &&
                    (altDescription == null || altDescription.Trim().Length == 0)) {
                pdf.Fail(new InvalidOperationException(
                        "A figure of a tagged document, PDF/UA or PDF/A of level A, needs an alternative description."));
            }
            // The marked content of a paragraph that is drawn word by word
            // belongs to the one element of the paragraph; a figure in it, as the
            // linked marker of a wrapped table cell, is an element of its own,
            // with its description (the review of 9 October 2026: it was lost).
            if (mcidParent != null && structure != StructElem.FIGURE) {
                StructElement parent = mcidParent;
                if (!string.IsNullOrEmpty(altDescription)) {
                    parent = DescribedWords(parent, altDescription);
                } else {
                    words = null;
                }
                parent.mcids.Add(mcid);
                Append("/");
                Append(parent.structure);
                Append(" <</MCID ");
                Append(mcid++);
                // A word of another language than its paragraph says so in its
                // marked content, as the paragraph is one element for all of them.
                if (!string.IsNullOrEmpty(language)) {
                    Append(" /Lang <");
                    Append(Util.ToHexString(System.Text.Encoding.UTF8.GetBytes(language)));
                    Append(">");
                }
                Append(">>\n");
                Append("BDC\n");
                return;
            }
            if (structure == StructElem.FIGURE && FigurePiece()) {
                return;
            }
            StructElement element = new StructElement();
            element.structure = structure.Type();
            element.mcid = mcid;
            element.language = language;
            element.actualText = actualText;
            element.altDescription = altDescription;
            element.attributes = attributes;
            AddStructure(element, structParent);
            AmongTheWords(element);

            Append("/");
            Append(structure.Type());
            Append(" <</MCID ");
            Append(mcid++);
            Append(">>\n");
            Append("BDC\n");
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
    private bool FigurePiece() {
        StructElement figure = piecesFigure;
        StructElement parent = mcidParent;
        if (pieceOf == null || pieces != pieceOf || figure == null ||
                parent == null || parent != structParent || figure.parent != parent ||
                parent.mcids.Count == 0 || parent.mcids[parent.mcids.Count - 1] != -figure.objNumber) {
            return false;
        }
        if (figure.mcid >= 0) {
            figure.mcids.Add(figure.mcid);
            figure.mcid = -1;
        }
        figure.mcids.Add(mcid);
        Append("/Figure <</MCID ");
        Append(mcid++);
        Append(">>\n");
        Append("BDC\n");
        artifactDepth = markedContentDepth;
        this.figure = figure;
        return true;
    }

    // Puts the element, a kid of a paragraph drawn word by word, like the
    // Figure of an image in a composite text line, among the words of the
    // paragraph, whose /K lists its marked contents and its kids in the order
    // they are drawn: it was left out, and read by no screen reader.
    private void AmongTheWords(StructElement element) {
        if (mcidParent != null && mcidParent == structParent) {
            mcidParent.mcids.Add(-element.objNumber);
        }
    }

    // Returns the Span of a text line with an alternate description that is
    // drawn in a paragraph word by word or row by row: the description is of
    // the whole text line, so its words are the marked content of one element,
    // which takes its place among the words of the paragraph and is read once.
    private StructElement DescribedWords(StructElement parent, String altDescription) {
        if (words == null || words.parent != parent || altDescription != words.altDescription) {
            words = new StructElement();
            words.structure = StructElem.SPAN.Type();
            words.mcid = -1;
            words.altDescription = altDescription;
            AddStructure(words, parent);
            parent.mcids.Add(-words.objNumber);
        }
        return words;
    }

    /// <summary>
    /// Sets the bounding box of the figure that AddBDC began last: the box it is
    /// drawn in, x and y its top left corner, w wide and h tall. PDF/UA asks for
    /// the bounding box of every figure, which a screen reader or a program that
    /// reflows the page uses to find it. The figures of the library, images, SVG
    /// images, charts, barcodes and QR codes, set it themselves; a figure drawn
    /// with AddBDC and AddEMC around other drawing needs it set before AddEMC. It
    /// does nothing in a document that is not tagged.
    /// </summary>
    public void SetFigureBoundingBox(float x, float y, float w, float h) {
        if (figure == null) {
            return;
        }
        // Moved and turned with the containers it is drawn in
        float[] box = TransformedBox(x, y, x + w, y + h);
        float x1 = box[0];
        float y1 = box[1];
        float x2 = box[2];
        float y2 = box[3];
        // In the coordinates of PDF, from the bottom left of the page
        figure.attributes = "<</O /Layout /BBox [" +
                BBoxNumber(x1) + " " + BBoxNumber(height - y2) + " " +
                BBoxNumber(x2) + " " + BBoxNumber(height - y1) + "]>>";
    }

    private static String BBoxNumber(float value) {
        return Encoding.ASCII.GetString(FastFloat.ToByteArray(value));
    }

    /// <summary>Begins an artifact marked content sequence.</summary>
    public void AddArtifactBMC() {
        markedContentDepth++;
        if (artifactDepth == 0) {
            artifactDepth = markedContentDepth;
            if (pdf.IsTagged()) {
                Append("/Artifact BMC\n");
            }
        }
    }

    // Begins marked content for an artifact of the type that the properties
    // give, like "/Type /Pagination /Subtype /Footer" for a running footer,
    // when the document is tagged, as AddArtifactBMC does.
    internal void AddArtifactBDC(String properties) {
        markedContentDepth++;
        if (artifactDepth == 0) {
            artifactDepth = markedContentDepth;
            if (pdf.IsTagged()) {
                Append("/Artifact <<");
                Append(properties);
                Append(">> BDC\n");
            }
        }
    }

    /// <summary>
    /// Draws glyphs that another text engine shaped -- HarfBuzz
    /// (HarfBuzzSharp), Java's java.awt.font, Android's TextShaper, Apple's
    /// Core Text -- by their numbers in the font, at their places, as
    /// outlines: each glyph is drawn as the shape the font file gives it,
    /// filled in the page's brush color. This is how text PDFjet does not
    /// shape itself, such as Hindi or Khmer, is drawn: the engine finds the
    /// glyphs and their places, and PDFjet draws them.
    /// </summary>
    /// <remarks>
    /// What the outlines give: the text looks as the engine shaped it, on any
    /// screen and in print, with no font in the document, as the font is only
    /// read for its outlines. The text they stand for is their actual text, in
    /// the language given, in any document. In a tagged document, PDF/UA or a
    /// PDF/A of level A, the glyphs are part of the content they are drawn in,
    /// such as a paragraph begun with AddBDC, or, drawn outside any, a
    /// paragraph of their own, and screen readers read their actual text. What they do not give: the text
    /// cannot be selected, copied or searched, as it is not text. A document
    /// that needs its exact text along can carry it with PDF.AttachText.
    /// Each glyph is drawn once, as a form XObject of its outline, and placed
    /// wherever it is drawn: a page of Hindi or Khmer draws some 150 glyphs
    /// some 2,000 times.
    /// The glyph numbers must be those of the font file the engine shaped
    /// with, loaded as this font: a TrueType font, or an OpenType font of CFF
    /// outlines; not a core font or a CJK font.
    /// </remarks>
    /// <param name="font">the font, loaded from the font file the engine shaped with.</param>
    /// <param name="glyphs">the glyph numbers, in the order they are drawn.</param>
    /// <param name="positions">the x and the baseline y of each glyph, in points from the top left corner of the page:
    /// x0, y0, x1, y1 and so on.</param>
    /// <param name="text">the text the glyphs stand for, as it is read.</param>
    /// <param name="language">the language of the text, such as "hi" or "km", or null.</param>
    public void DrawGlyphs(Font font, int[] glyphs, float[] positions, String text, String language) {
        if (!GlyphsDrawable(font, glyphs, positions)) {
            return;
        }
        bool tagged = pdf.IsTagged() && artifactDepth == 0;
        if (tagged && glyphs.Length > 0 && String.IsNullOrEmpty(text)) {
            pdf.Fail(new ArgumentException(
                    "DrawGlyphs in a tagged document needs the text the glyphs stand for, which screen readers read."));
            return;
        }
        if (glyphs.Length == 0) {
            return;
        }
        // A paragraph of their own, in a tagged document, drawn outside any
        bool own = tagged && !InsideTaggedContent();
        if (own) {
            AddBDC(StructElem.P, language, null, null);
        }
        BeginActualText(text, language);
        PlaceGlyphs(font, font.size, glyphs, positions);
        EndActualText();
        if (own) {
            AddEMC();
        }
    }

    // Checks the font, the glyphs and their positions for DrawGlyphs, and
    // reads the font's outlines the first time; false, the document failed,
    // when they cannot be drawn.
    internal bool GlyphsDrawable(Font font, int[] glyphs, float[] positions) {
        if (font == null || glyphs == null || positions == null) {
            pdf.Fail(new ArgumentException("DrawGlyphs needs a font, glyphs and their positions."));
            return false;
        }
        if (font.pdf != null && font.pdf != pdf) {
            pdf.Fail(new ArgumentException("The font belongs to another PDF."));
            return false;
        }
        if (font.isCoreFont || font.isCJK || font.program == null) {
            pdf.Fail(new ArgumentException(
                    "DrawGlyphs needs a font loaded from the font file the glyphs were shaped with."));
            return false;
        }
        if (positions.Length != 2 * glyphs.Length) {
            pdf.Fail(new ArgumentException("DrawGlyphs needs an x and a y for each glyph."));
            return false;
        }
        foreach (float v in positions) {
            if (!(Math.Abs(v) <= 1e6)) {    // NaN too
                pdf.Fail(new ArgumentException("DrawGlyphs needs positions between -1,000,000 and 1,000,000 points."));
                return false;
            }
        }
        // The size times the glyphs' matrix is written with 7 decimals
        if (!(font.size > 0f && font.size <= 10000f)) {    // NaN too
            pdf.Fail(new ArgumentException("DrawGlyphs needs a font size of more than 0 and at most 10,000 points."));
            return false;
        }
        Subset.Program program = font.program;
        try {
            program.Outlines();
        } catch (ArgumentException e) {
            pdf.Fail(e);
            return false;
        }
        foreach (int gid in glyphs) {
            if (gid < 0 || gid >= program.outline.Count()) {
                pdf.Fail(new ArgumentException("The font has no glyph number " + gid + "."));
                return false;
            }
        }
        return true;
    }

    // In any document but inside an artifact, begins the marked content of
    // glyphs drawn as outlines, with the text they stand for, and its
    // language, as its actual text (ISO 32000-1, 14.9.4); EndActualText ends
    // it.
    internal void BeginActualText(String text, String language) {
        // In any document, tagged or not: marked content of its own needs no
        // structure, and gives the outlines their text
        if (artifactDepth != 0) {
            return;
        }
        Append("/Span <<");
        if (!String.IsNullOrEmpty(language)) {
            Append("/Lang <");
            Append(Util.ToHexString(System.Text.Encoding.UTF8.GetBytes(language)));
            Append("> ");
        }
        Append("/ActualText <");
        Append(ToUTF16Hex(text));
        Append(">>> BDC\n");
    }

    internal void EndActualText() {
        if (artifactDepth == 0) {
            Append("EMC\n");
        }
    }

    // Draws the glyphs, checked by GlyphsDrawable, at the size, each as the
    // stamp of its outline, made the first time the glyph is drawn.
    internal void PlaceGlyphs(Font font, float size, int[] glyphs, float[] positions) {
        font.drawnAsOutlines = true;
        Subset.Program program = font.program;
        GlyphOutline outline = program.outline;
        for (int k = 0; k < glyphs.Length; k++) {
            int gid = glyphs[k];
            // The glyph's stamp, made the first time it is drawn; null for
            // a glyph of no outline, as the space
            if (!program.glyphStamps.ContainsKey(gid)) {
                GlyphOutline.Path path = OutlineOf(outline, gid);
                program.glyphStamps[gid] = (path.operators.Length == 0) ? null : Stamp.OfGlyph(pdf, path);
            }
            Stamp stamp = program.glyphStamps[gid];
            if (stamp != null) {
                stamp.PlaceGlyph(this, GlyphMatrix(outline.MatrixOf(gid), size,
                        positions[2 * k], height - positions[2 * k + 1]));
            }
        }
    }

    // The outline of the glyph; one that cannot be read fails the document.
    private GlyphOutline.Path OutlineOf(GlyphOutline outline, int gid) {
        try {
            return outline.Outline(gid);
        } catch (ArgumentException e) {
            pdf.Fail(e);
            throw;
        }
    }

    // The matrix that draws the units of a glyph at its place: its matrix to
    // the em, times the size, moved to x and y, in the coordinates of PDF.
    internal static String GlyphMatrix(double[] m, float size, float x, float y) {
        return GlyphOutline.Decimals(m[0] * size, 7) + " "
                + GlyphOutline.Decimals(m[1] * size, 7) + " "
                + GlyphOutline.Decimals(m[2] * size, 7) + " "
                + GlyphOutline.Decimals(m[3] * size, 7) + " "
                + GlyphOutline.Decimals(m[4] * size + x, 2) + " "
                + GlyphOutline.Decimals(m[5] * size + y, 2);
    }

    // Whether what is drawn now is inside real content of a tagged document:
    // marked content an AddBDC began and AddEMC has not ended, with no
    // artifact around it, like a paragraph whose letters are drawn as stamps.
    internal bool InsideTaggedContent() {
        return pdf.IsTagged() && markedContentDepth > 0 && artifactDepth == 0;
    }

    // Begins the marked content of a shape, like a line or an arc: a
    // paragraph when it is given an alternate description or an actual text,
    // which a screen reader reads, and otherwise an artifact, the decoration
    // it is.
    internal void AddShapeBDC(String language, String actualText, String altDescription) {
        if (String.IsNullOrEmpty(altDescription) && String.IsNullOrEmpty(actualText)) {
            AddArtifactBMC();
        } else {
            AddBDC(StructElem.P, language, actualText, altDescription);
        }
    }

    /// <summary>Ends the current marked content sequence.</summary>
    public void AddEMC() {
        if (markedContentDepth == 0) {
            pdf.Fail(new InvalidOperationException("AddEMC was called without a matching AddBDC or AddArtifactBMC."));
        }
        if (artifactDepth == 0 || artifactDepth == markedContentDepth) {
            artifactDepth = 0;
            // The figure ends here, and a bounding box set after it is not its own
            figure = null;
            if (pdf.IsTagged()) {
                Append("EMC\n");
            }
        }
        markedContentDepth--;
    }

    // Notes a heading of a tagged document, H1 to H6, with its text and the top
    // of its text at x, for the bookmarks that the document has when it has
    // none of its own. The top is moved with the containers the heading is
    // drawn in. A heading inside an artifact, like a running header, is not
    // noted, nor anything that is not a heading.
    internal void NoteHeading(StructElem structure, String text, float x, float top) {
        int level = Heading.Level(structure);
        if (level == 0 || !pdf.IsTagged() || artifactDepth != 0 || text == null) {
            return;
        }
        String title = System.Text.RegularExpressions.Regex.Replace(text.Trim(), @"\s+", " ");
        if (title.Length == 0) {
            return;
        }
        pdf.headings.Add(new Heading(level, title, this, Transformed(x, top)[1]));
    }

    // Begins the marked content of a text that is a link, and returns the Link
    // element its annotation joins, as PDF/UA asks: the Link holds the text and
    // the annotation both, so that a screen reader reads the text as the link.
    // The Link is a kid of the element of the text, structure, which it makes,
    // like the P of a text line, or it is among the words of a paragraph drawn
    // word by word. It returns null, and begins the marked content as AddBDC
    // does, in a document that is not tagged or inside an artifact or a figure,
    // where the link stays an element of its own.
    internal StructElement AddLinkBDC(
            StructElem structure,
            String language,
            String actualText,
            String altDescription) {
        if (!pdf.IsTagged() || artifactDepth != 0 || structure == StructElem.ARTIFACT) {
            AddBDC(structure, language, actualText, altDescription, null);
            return null;
        }
        markedContentDepth++;
        StructElement link = new StructElement();
        link.structure = StructElem.LINK.Type();
        link.mcid = mcid;
        link.language = language;
        if (mcidParent != null) {
            // A word of a paragraph: the Link takes its place among the words
            link.altDescription = altDescription;
            AddStructure(link, mcidParent);
            mcidParent.mcids.Add(-link.objNumber);
        } else if (structure == StructElem.LINK) {
            link.actualText = actualText;
            link.altDescription = altDescription;
            AddStructure(link, structParent);
        } else {
            StructElement element = AddStructElement(structParent, structure, null);
            element.language = language;
            element.actualText = actualText;
            element.altDescription = altDescription;
            AddStructure(link, element);
        }
        Append("/Link <</MCID ");
        Append(mcid++);
        Append(">>\n");
        Append("BDC\n");
        return link;
    }

    // Whether what is drawn now is tagged: in a tagged document, and not inside
    // an artifact or a figure.
    internal bool TagsContent() {
        return pdf.IsTagged() && artifactDepth == 0;
    }

    // Begins the Link element of content that is a link and is drawn as
    // elements of its own, like the Figure of an image, which become its kids;
    // EndLink ends it. Returns the Link, which the annotation of the link
    // joins, or null in a document that is not tagged or inside an artifact or
    // a figure.
    internal StructElement BeginLink() {
        StructElement link = AddStructElement(structParent, StructElem.LINK, null);
        if (link != null) {
            AmongTheWords(link);
            structElementStack.Add(structParent);
            structParent = link;
        }
        return link;
    }

    // Ends the Link that BeginLink began, if it began one.
    internal void EndLink(StructElement link) {
        if (link != null) {
            EndStructElement();
        }
    }

    // Adds a structure element that groups the elements added after it, like
    // a table row, as a kid of the parent, or of the Document element when the
    // parent is null. Returns null when the document is not tagged or the
    // content drawn is an artifact.
    internal StructElement AddStructElement(
            StructElement parent, StructElem structure, String attributes) {
        return AddStructElement(parent, structure, attributes, false);
    }

    /// <summary>
    /// Begins a structure element of a tagged document, PDF/UA or a PDF/A of level A, that what is drawn until
    /// EndStructElement becomes the kids of, like the L of a list whose items are
    /// drawn one at a time. The calls nest, and every one needs its EndStructElement.
    /// In a document that is not tagged both do nothing.
    /// </summary>
    public void BeginStructElement(StructElem structure) {
        BeginStructElement(structure, null);
    }

    // BeginStructElement, the element with attributes, as a list's
    // /ListNumbering.
    internal void BeginStructElement(StructElem structure, String attributes) {
        StructElement element = AddStructElement(structParent, structure, attributes);
        structElementStack.Add(structParent);
        if (element != null) {
            structParent = element;
        }
    }

    /// <summary>Ends the structure element that BeginStructElement began.</summary>
    public void EndStructElement() {
        if (structElementStack.Count == 0) {
            pdf.Fail(new InvalidOperationException(
                    "EndStructElement was called without a matching BeginStructElement."));
        }
        structParent = structElementStack[structElementStack.Count - 1];
        structElementStack.RemoveAt(structElementStack.Count - 1);
    }

    // Adds a structure element that groups its kids. An open element is one a
    // drawable goes on adding to after the page it was made on is written,
    // like the Table of a table that runs over pages.
    internal StructElement AddStructElement(
            StructElement parent, StructElem structure, String attributes, bool open) {
        if (!pdf.IsTagged() || artifactDepth != 0) {
            return null;
        }
        StructElement element = new StructElement();
        element.structure = structure.Type();
        element.mcid = -1;
        element.attributes = attributes;
        element.open = open;
        AddStructure(element, parent);
        return element;
    }

    // Gives the element its object number, which its parent and its kids refer
    // to before it is written, and adds it to its parent and to the page.
    private void AddStructure(StructElement element, StructElement parent) {
        // An artifact is marked content outside the structure, which PDF/UA
        // does not allow an element of the structure to be.
        if (StructElem.ARTIFACT.Type().Equals(element.structure)) {
            pdf.Fail(new InvalidOperationException("An artifact is not a structure element: "
                    + "draw it between AddArtifactBMC and AddEMC."));
        }
        pdf.ReserveStructTreeNumbers();
        element.objNumber = pdf.ReserveObjNumber();
        element.pageObjNumber = this.objNumber;
        element.parent = parent;
        if (parent != null) {
            parent.kids.Add(element.objNumber);
        }
        this.structures.Add(element);
    }

    internal void BeginTransform(
            float x, float y, float xScale, float yScale) {
        SaveGraphicsState();

        AppendPrecise(xScale);
        Append(" 0 0 ");
        AppendPrecise(yScale);
        Append(' ');
        Append(x);
        Append(' ');
        Append(y);
        Append(" cm\n");
    }

    internal void EndTransform() {
        RestoreGraphicsState();
    }

    /// <summary>Draws the content stream scaled and placed at the specified location.</summary>
    public void DrawContents(
            byte[] content,
            float h,    // The height of the graphics object in points.
            float x,
            float y,
            float xScale,
            float yScale) {
        BeginTransform(x, (this.height - yScale * h) - y, xScale, yScale);
        Append(content);
        Append(Token.Newline);      // The content can end with an operator, like ET.
        EndTransform();
    }

    /// <summary>
    /// Draws each character of <paramref name="str"/> at successive X positions,
    /// advancing by <paramref name="dx"/> after every glyph.
    /// </summary>
    /// <param name="font">Font used for rendering.</param>
    /// <param name="fontSize">Size of the font.</param>
    /// <param name="str">Text to draw.</param>
    /// <param name="x">Starting X coordinate.</param>
    /// <param name="y">Baseline Y coordinate.</param>
    /// <param name="dx">Horizontal offset applied after each character.</param>
    public void DrawString(
            Font font, float fontSize, String str, float x, float y, float dx) {
        float x1 = x;
        for (int i = 0; i < str.Length; ) {
            int count = (Util.CodePointAt(str, i) > 0xFFFF) ? 2 : 1;
            DrawString(font, fontSize, str.Substring(i, count), x1, y);
            x1 += dx;
            i += count;
        }
    }

    /// <summary>
    /// Sets the text location.
    /// </summary>
    /// <param name="x">the x coordinate of new text location.</param>
    /// <param name="y">the y coordinate of new text location.</param>
    internal void SetTextLocation(float x, float y) {
        Append(x);
        Append(Token.Space);
        Append(height - y);
        Append(" Td\n");
    }

    /// <summary>
    /// Draws a string at the specified location.
    /// </summary>
    /// <param name="font">the font.</param>
    /// <param name="str">the string.</param>
    /// <param name="x">the x coordinate.</param>
    /// <param name="y">the y coordinate.</param>
    internal void DrawTextLine(Font font, String str, float x, float y) {
        Append("BT\n");
        SetTextLocation(x, y);
        SetTextFont(font, font.size);
        if (font.isCoreFont) {
            Append("[<");
            DrawASCIIString(font, str);
            Append(">] TJ\n");
        } else {
            Append("<");
            DrawUnicodeString(font, str);
            Append("> Tj\n");
        }
        Append("ET\n");
    }

    // Returns the span lo to hi of an annotation at least size long around its
    // center, and moved inside 0 to limit, not cut, as long as it fits.
    private static float[] HitSpan(float lo, float hi, float size, float limit) {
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
            hi = Math.Min(hi - lo, limit);
            lo = 0f;
        }
        return new float[] {lo, hi};
    }

    // Returns where the point x, y of what is drawn is on the page, after the
    // transform of the containers it is drawn in.
    internal float[] Transformed(float x, float y) {
        float[] t = transform;
        if (t == null) {
            return new float[] {x, y};
        }
        return new float[] {t[0]*x + t[2]*y + t[4], t[1]*x + t[3]*y + t[5]};
    }

    // Returns the box, left, top, right and bottom, that holds the rectangle
    // between the corners x1, y1 and x2, y2 after the transform of the
    // containers it is drawn in, which can turn it.
    internal float[] TransformedBox(float x1, float y1, float x2, float y2) {
        if (transform == null) {
            return new float[] {
                    Math.Min(x1, x2), Math.Min(y1, y2), Math.Max(x1, x2), Math.Max(y1, y2)};
        }
        float[] a = Transformed(x1, y1);
        float[] b = Transformed(x2, y1);
        float[] c = Transformed(x2, y2);
        float[] d = Transformed(x1, y2);
        return new float[] {
                Math.Min(Math.Min(a[0], b[0]), Math.Min(c[0], d[0])),
                Math.Min(Math.Min(a[1], b[1]), Math.Min(c[1], d[1])),
                Math.Max(Math.Max(a[0], b[0]), Math.Max(c[0], d[0])),
                Math.Max(Math.Max(a[1], b[1]), Math.Max(c[1], d[1]))};
    }

    // Concatenates the transform of a container, in the order of Transformed,
    // to that of the containers it is in, and returns the transform that
    // PopTransform puts back after the container is drawn.
    internal float[] PushTransform(float[] m) {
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

    // Puts back the transform that PushTransform returned.
    internal void PopTransform(float[] saved) {
        transform = saved;
    }

    // Moves the rectangle of an annotation drawn in a container, and the
    // vertices of a polygon, with the container, as its drawing is moved. The
    // rectangle of a turned annotation is the box that holds it.
    private void TransformAnnotation(Annotation annotation) {
        if (transform == null) {
            return;
        }
        if (annotation.annotationType == Annotation.Polygon
                && annotation.vertices != null && annotation.vertices.Length >= 2) {
            // The vertices are relative to the first corner, and each is turned with it
            float[] p0 = Transformed(annotation.x1, annotation.y1);
            float[] vertices = new float[annotation.vertices.Length & ~1];
            for (int i = 0; i + 1 < annotation.vertices.Length; i += 2) {
                float[] p = Transformed(
                        annotation.x1 + annotation.vertices[i], annotation.y1 + annotation.vertices[i + 1]);
                vertices[i] = p[0] - p0[0];
                vertices[i + 1] = p[1] - p0[1];
            }
            annotation.vertices = vertices;
            float[] p2 = Transformed(annotation.x2, annotation.y2);
            annotation.x2 = p2[0];
            annotation.y2 = p2[1];
            annotation.x1 = p0[0];
            annotation.y1 = p0[1];
            return;
        }
        float[] box = TransformedBox(annotation.x1, annotation.y1, annotation.x2, annotation.y2);
        annotation.x1 = box[0];
        annotation.y1 = box[1];
        annotation.x2 = box[2];
        annotation.y2 = box[3];
    }

    internal void RotateAroundCenter(float centerX, float centerY, float degrees) {
        Append("1 0 0 1 ");
        Append(centerX);
        Append(" ");
        Append(centerY);
        Append(" cm\n");

        double radians = degrees * Math.PI / 180;
        AppendRotation((float) Math.Cos(radians), (float) Math.Sin(radians));

        Append("1 0 0 1 ");
        Append(-centerX);
        Append(" ");
        Append(-centerY);
        Append(" cm\n");
    }

    internal void AddAnnotation(Annotation annotation) {
        // The element of an annotation of a tagged document is written with
        // its page, and a page that was written has no place for it.
        if (pdf.IsTagged() && buf is WrittenContent) {
            pdf.Fail(new InvalidOperationException("The page was already written to the PDF: "
                    + "draw on a page before creating the next page or completing the PDF."));
        }
        // PDF/A-1 has the annotations of PDF 1.4 alone, and the polygon came with
        // PDF 1.5 (ISO 19005-1, 6.5.2): veraPDF refused the document.
        if (annotation.annotationType.Equals(Annotation.Polygon) && pdf.IsPDFA1()) {
            pdf.Fail(new InvalidOperationException("A document of " + pdf.compliance
                    + " cannot have a polygon annotation: PDF/A-1 has none; PDF/A-2 and PDF/A-3 have it."));
        }
        TransformAnnotation(annotation);
        if (annotation.hitSize > 0f) {
            float[] across = HitSpan(annotation.x1, annotation.x2, annotation.hitSize, this.width);
            float[] down = HitSpan(annotation.y1, annotation.y2, annotation.hitSize, this.height);
            annotation.x1 = across[0];
            annotation.x2 = across[1];
            annotation.y1 = down[0];
            annotation.y2 = down[1];
        }
        annotation.y1 = this.height - annotation.y1;
        annotation.y2 = this.height - annotation.y2;
        annots.Add(annotation);
        if (pdf.IsTagged()) {
            // A link joins the Link element of the content it is drawn on,
            // which its text stands for; its own description stays in its
            // Contents
            if (annotation.linkElement != null) {
                annotation.linkElement.annotation = annotation;
                return;
            }
            StructElement element = new StructElement();
            element.mcid = -1;  // It stands for the annotation, not for marked content
            // PDF/UA puts a link in a Link element, and any other annotation in an Annot element.
            element.structure = annotation.annotationType.Equals(Annotation.Link) ?
                    StructElem.LINK.Type() : StructElem.ANNOT.Type();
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
            if (String.IsNullOrEmpty(element.altDescription)) {
                element.altDescription = contents;
            }
            if (String.IsNullOrEmpty(element.altDescription)) {
                element.altDescription = title;
            }
            // An annotation stands for what it says, which only the one who
            // draws it can say, as a figure does.
            if (element.altDescription == null || element.altDescription.Trim().Length == 0) {
                pdf.Fail(new InvalidOperationException(
                        "An annotation of a tagged document, PDF/UA or PDF/A of level A, "
                        + "needs contents, a title or an alternative description."));
            }
            element.annotation = annotation;
            AddStructure(element, structParent);
        }
    }

    // Draws the shaped line as DrawShapedLine does, turned by the degrees,
    // clockwise, around its start at x on the baseline, as a TextLine's text
    // is turned. Returns false if the document failed.
    internal bool DrawTurnedShapedLine(ShapedText shaped, float x, float baseline, String language, int degrees) {
        if (degrees % 360 == 0) {
            return DrawShapedLine(shaped, x, baseline, language);
        }
        SaveGraphicsState();
        RotateAroundCenter(x, height - baseline, -degrees);
        bool drawn = DrawShapedLine(shaped, x, baseline, language);
        RestoreGraphicsState();
        return drawn;
    }

    // Draws the shaped line, its left at x and its baseline at baseline, in
    // the language: the glyphs of each font, one run at a time, tagged with
    // the line's text for screen readers and the copying of text. Returns
    // false if the document failed.
    internal bool DrawShapedLine(ShapedText shaped, float x, float baseline, String language) {
        ShapedLine line = shaped.line;
        if (line.Glyphs.Length == 0) {
            return true;
        }
        BeginActualText(shaped.text, language);
        int from = 0;
        while (from < line.Glyphs.Length) {
            int to = from;
            while (to < line.Glyphs.Length && line.FontIndexes[to] == line.FontIndexes[from]) {
                to++;
            }
            int index = line.FontIndexes[from];
            if (index >= 0 && index < shaped.fonts.Length) {
                int[] run = new int[to - from];
                float[] places = new float[2 * run.Length];
                for (int i = from; i < to; i++) {
                    run[i - from] = line.Glyphs[i];
                    places[2 * (i - from)] = x + line.Positions[2 * i];
                    places[2 * (i - from) + 1] = baseline + line.Positions[2 * i + 1];
                }
                if (!GlyphsDrawable(shaped.fonts[index], run, places)) {
                    return false;
                }
                PlaceGlyphs(shaped.fonts[index], shaped.size, run, places);
            }
            from = to;
        }
        EndActualText();
        return true;
    }

    internal void DrawTextBlock(
            Font font,
            Font fallbackFont,
            float fontSize,
            float fallbackFontSize,
            TextLine[] textLines,
            float x,
            float y,
            float leading,
            float[] color,
            Dictionary<String, Int32> highlightColors,
            String language) {
        if (textLines == null || textLines.Length == 0) {
            return;
        }
        // The fallback font is used as DrawString uses it.
        bool hasFallbackFont = fallbackFont != null && fallbackFont != font &&
                !font.isCJK && !fallbackFont.isCJK;

        // A span gives the language of the text, for screen readers and text extraction.
        bool hasLanguage = !String.IsNullOrEmpty(language);
        if (hasLanguage) {
            Append("/Span <</Lang <");
            Append(ToUTF16Hex(language));
            Append(">>> BDC\n");
        }
        Append("BT\n");
        SetBrushColor(color);
        SetTextFont(font, fontSize);
        float yText = y;
        foreach (TextLine textLine in textLines) {
            if (textLine.shaped != null) {
                // Glyphs a shaper found, drawn as outlines, out of the text object
                Append("ET\n");
                DrawShapedLine(textLine.shaped, x + textLine.xOffset, yText + font.GetAscent(fontSize), language);
                Append("BT\n");
                yText += leading;
                continue;
            }
            Append("1 0 0 1 ");
            Append(x + textLine.xOffset);
            Append(' ');
            Append(height - (yText + font.GetAscent(fontSize)));
            Append(" Tm\n");
            if (hasFallbackFont) {
                DrawTextBlockLine(font, fallbackFont, fontSize, fallbackFontSize, textLine.text, color,
                        highlightColors);
            } else if (highlightColors == null) {
                if (font.isCoreFont) {
                    Append("[<");
                    DrawASCIIString(font, textLine.text);
                    Append(">] TJ\n");
                } else {
                    Append("<");
                    DrawUnicodeString(font, textLine.text);
                    Append("> Tj\n");
                }
            } else {
                DrawColoredString(font, textLine.text, color, highlightColors);
            }
            if (textLine.trailingSpace) {
                // The space the line was wrapped at, drawn after it: no ink, and
                // the next line is placed with its own matrix, so nothing moves.
                if (font.isCoreFont) {
                    Append("[<");
                    DrawASCIIString(font, Single.space);
                    Append(">] TJ\n");
                } else {
                    Append("<");
                    DrawUnicodeString(font, Single.space);
                    Append("> Tj\n");
                }
            }
            yText += leading;
        }
        Append("ET\n");
        if (hasLanguage) {
            Append("EMC\n");
        }

        float yLine = y + font.GetBodyHeight(fontSize);
        float yStrike = y + font.GetAscent(fontSize) - font.GetBodyHeight(fontSize) / 4f;
        bool decorated = false;
        foreach (TextLine textLine in textLines) {
            if (textLine.underline || textLine.strikeout) {
                decorated = true;
                break;
            }
        }
        if (decorated) {
            // The lines are drawn in the color of the text and as thick as the
            // font says they are, as TextLine draws them.
            SetPenWidth(font.GetUnderlineThickness(fontSize));
            SetPenColor(color);
        }
        foreach (TextLine textLine in textLines) {
            if (textLine.underline || textLine.strikeout) {
                float width = textLine.shaped != null ? textLine.shaped.line.Width : hasFallbackFont ?
                        font.StringWidth(fallbackFont, fontSize, fallbackFontSize, textLine.text) :
                        font.StringWidth(fontSize, textLine.text);
                if (textLine.underline) {
                    MoveTo(x + textLine.xOffset, yLine);
                    LineTo(x + textLine.xOffset + width, yLine);
                    StrokePath();
                }
                if (textLine.strikeout) {
                    MoveTo(x + textLine.xOffset, yStrike);
                    LineTo(x + textLine.xOffset + width, yStrike);
                    StrokePath();
                }
            }
            yLine += leading;
            yStrike += leading;
        }
    }

    // Draws a line of a text block at the text position, with the characters the
    // font has no glyph for in the fallback font, as DrawString draws them.
    private void DrawTextBlockLine(
            Font font,
            Font fallbackFont,
            float fontSize,
            float fallbackFontSize,
            String str,
            float[] color,
            Dictionary<String, Int32> highlightColors) {
        Font activeFont = font;
        int start = 0;
        for (int i = 0; i < str.Length; i += Util.CharCount(str, i)) {
            Font charFont = Font.FontOf(font, fallbackFont, activeFont, str, i);
            if (charFont != activeFont) {
                DrawTextBlockRun(activeFont, str.Substring(start, i - start), color, highlightColors);
                start = i;
                activeFont = charFont;
                SetTextFont(activeFont, (activeFont == font) ? fontSize : fallbackFontSize);
            }
        }
        DrawTextBlockRun(activeFont, str.Substring(start), color, highlightColors);
        if (activeFont != font) {
            SetTextFont(font, fontSize);    // The next line starts in the font
        }
    }

    // Draws the string at the text position in the font set last.
    private void DrawTextBlockRun(
            Font font, String str, float[] color, Dictionary<String, Int32> highlightColors) {
        if (str.Length == 0) {
            return;
        }
        if (highlightColors != null) {
            DrawColoredString(font, str, color, highlightColors);
        } else if (font.isCoreFont) {
            Append("[<");
            DrawASCIIString(font, str);
            Append(">] TJ\n");
        } else {
            Append("<");
            DrawUnicodeString(font, str);
            Append("> Tj\n");
        }
    }

    // Returns the string as a PDF text string, in UTF-16BE with a byte order
    // mark, written in hexadecimal.
    internal static String ToUTF16Hex(String str) {
        const String digits = "0123456789ABCDEF";
        char[] chars = new char[4 + 4 * str.Length];
        "FEFF".CopyTo(0, chars, 0, 4);
        for (int i = 0; i < str.Length; i++) {
            char ch = str[i];
            chars[4 + 4 * i] = digits[(ch >> 12) & 0xF];
            chars[5 + 4 * i] = digits[(ch >> 8) & 0xF];
            chars[6 + 4 * i] = digits[(ch >> 4) & 0xF];
            chars[7 + 4 * i] = digits[ch & 0xF];
        }
        return new String(chars);
    }

    // A resource of the PDF that a page that was read, or a form, draws with. It goes in the
    // category of the resources of the page, like /ExtGState, under the name: the
    // value, or a reference to the object of the PDF with the number.
    internal sealed class ReadResource {
        internal readonly String category;
        internal readonly String name;
        internal readonly List<String> value;
        internal readonly int number;
        // A fade, a stamp, a group, a form or a picture of an SVG image, whose
        // objects Complete adds to the objects, or a font a form draws text in
        internal readonly Object source;

        internal ReadResource(String category, String name, List<String> value, int number, Object source) {
            this.category = category;
            this.name = name;
            this.value = value;
            this.number = number;
            this.source = source;
        }
    }

    // The fade of a gradient of an SVG image drawn on pages that were read. Its
    // transparency group and its graphics state are added to the objects at
    // Complete, after those of the PDF that was read, which keep their numbers:
    // written when it was drawn, the objects could no longer be added.
    internal sealed class ReadSoftMask {
        internal readonly int n; // The number of its name, past those the page holds
        internal readonly String bbox;
        internal readonly String content;
        internal readonly String shading;
        internal PDFobj state; // The graphics state, once it is added to the objects
        // The group of a mask of an SVG image, in place of the content and the
        // shading, whose alpha is the mask or else its luminosity
        internal readonly PageForm form;
        internal readonly bool alpha;

        internal ReadSoftMask(int n, String bbox, String content, String shading) {
            this.n = n;
            this.bbox = bbox;
            this.content = content;
            this.shading = shading;
        }

        internal ReadSoftMask(int n, PageForm form, bool alpha) {
            this.n = n;
            this.form = form;
            this.alpha = alpha;
        }
    }
}   // End of Page.cs
}   // End of namespace PDFjet.NET
