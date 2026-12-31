/*
 * SVGImage.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;

namespace PDFjet.NET {
/// <summary>
/// Used to embed SVG images in the PDF document.
/// <para>
/// It draws the path, rect, circle, ellipse, line, polyline and polygon
/// elements, in groups or not, with their transforms, and the fill, stroke,
/// stroke-width, stroke-dasharray, stroke-dashoffset, fill-rule,
/// stroke-linecap, stroke-linejoin, stroke-miterlimit, opacity, fill-opacity,
/// stroke-opacity, visibility, paint-order, clip-path, mask and markers they
/// have or inherit, as attributes, in a
/// style attribute or in the rules of a style element, wherever it is, for the
/// names of elements, ids, classes and *, one or several together, in others or,
/// with &gt;, directly in them; an @media and the like are left out,
/// and so is a value of a property of more than 4096 bytes. It
/// draws the elements a use element names, a symbol at the size
/// of the use, a nested svg at its x, y and viewBox, the first child of a switch
/// that it can draw and whose systemLanguage has the language of the PDF, which
/// is known when the image is drawn, and, of any element, one whose
/// systemLanguage has that language or that has none, and text and tspan
/// elements with their x, y, dx, dy, font-size, font-weight, text-anchor and
/// dominant-baseline, in the font set with SetFont and SetBoldFont, or else
/// in the fonts PDFjet carries, embedded: IBM Plex
/// Sans for sans-serif and the like, IBM Plex Serif for serif, Cascadia Mono
/// for monospace, and Arimo, Tinos and Cousine for Helvetica and Arial, Times
/// and Courier, in the face of the weight CSS matches to the font-weight, upright or
/// italic, as the font-family, font-weight and font-style of the text ask. A linearGradient or
/// radialGradient fill or stroke is drawn as a gradient of the PDF, a shading, with its
/// stops, gradientUnits, gradientTransform, spreadMethod and the attributes
/// and stops it takes by href; stops of different opacities fade it, through
/// a soft mask (opaque in PDF/A-1, which has no transparency). The stroke of a
/// text is drawn as a gradient in a soft mask, and in PDF/A-1 in the mean color
/// of the stops. The width,
/// height, viewBox and preserveAspectRatio of the svg element give the size of
/// the image, and what is drawn outside it is cut off, as a browser does, and so
/// is what a symbol, a marker or a nested svg draws outside its viewport, unless
/// its overflow is visible or auto.
/// A width or height in px, or with no unit, is that many points, where a
/// browser draws a px as three quarters of a point: a 24 px icon is 24
/// points wide, as in earlier releases. A size in in, mm, cm, pt or pc is
/// exact, so use one of those when the printed size matters.
/// A clipPath clips with its shapes and its text elements, in its units and
/// inside its own clip-path. One that a single path of a PDF cannot hold, as of
/// shapes of different rules, is drawn as a soft mask, and in PDF/A-1, which has
/// none, by the nonzero rule. A mask fades what its element draws, as one group,
/// by the luminosity or, with a mask-type or mask-mode of alpha, the alpha of
/// what is in it, in its maskUnits, maskContentUnits and color-interpolation;
/// PDF/A-1 has no transparency, so there the element is drawn whole. A pattern
/// fills or strokes as a tiling pattern of the PDF, with its units, transform,
/// viewBox and what it takes by href; the stroke of a text is drawn in the mean
/// color of the pattern in PDF/A-1, and tiles of less than a tenth of a point are
/// not drawn. An image element draws the PNG, JPEG, BMP, WebP or SVG picture that is in
/// the file itself, a data URL: PDFjet does not open the files and addresses an
/// SVG names. A picture with transparency is refused in PDF/A-1, as an Image is.
/// An opacity fades what an element draws as one group too, the fill and the
/// stroke of a shape together. A textPath element places the letters of its text
/// along the path its href names, or that of its path attribute, by its
/// startOffset and its side, and those past the ends of the path are not drawn. A
/// filter element draws with all the steps of SVG, and so do the functions of a
/// filter property, such as drop-shadow, blur, grayscale and sepia. Shadows,
/// blurs, blends and changes of color leave the shapes shapes, the texts texts and
/// a JPEG as it is in the file, with a picture under or over them for what is
/// blurred. The other steps, such as feTurbulence, feDiffuseLighting,
/// feConvolveMatrix and feDisplacementMap, make a picture of what the element
/// draws, of 72 to 360 pixels to the inch, in which a JPEG is not drawn: an
/// element that needs one there is drawn without its filter. PDF/A-1 has no
/// transparency, so there a filter that needs it is left out, and the element
/// drawn. An image with more filters than can be drawn in some seconds has coarser
/// ones, and then the PDF is not completed.
/// The mix-blend-mode of an element mixes it with what is under it in the image,
/// not with what is on the page under the image, and up to the element it is in
/// that has an opacity, a clip-path, a mask, a filter, a blend mode or the
/// isolation isolate, as in a browser; plus-lighter, and the blend mode of a
/// tspan, are not drawn, what a filter blurs in its own colors is blurred without
/// blend modes, and PDF/A-1 has none. It
/// throws for a file that nests what it draws more than 48 deep, or that draws
/// more than 4,000,000 path operations again, by use elements, markers, clip
/// paths and masks, or reads more than 20,000,000 characters of attributes again
/// for them, or whose PNG, BMP and WebP pictures have more than 50,000,000 pixels.
/// </para>
/// </summary>
public partial class SVGImage : IDrawable {
    float x = 0f;
    float y = 0f;
    internal float w = 0f;       // SVG width
    internal float h = 0f;       // SVG height
    internal String viewBox = null;
    internal String preserveAspectRatio = null;
    private bool inUnits = false;       // A size in a unit such as mm, and no viewBox

    internal List<SVGPath> paths = null;    // Internal for the tests
    /// <summary>The URI opened when the image is clicked.</summary>
    protected String uri = null;
    /// <summary>The destination key used by the GoTo action.</summary>
    protected String key = null;
    private String language = null;
    private String actualText = null;
    private String altDescription = null;
    private Font font = null;
    private Font boldFont = null;
    // The italic, bold italic and monospace fonts Markdown gives the image,
    // with its regular and bold ones, so that its text keeps the style the
    // SVG asks for in the fonts of the document (SetMarkdownFonts)
    private Font italicFont = null;
    private Font boldItalicFont = null;
    private Font monoFont = null;
    internal double scaled = 1.0;        // How much larger ScaleBy made it
    internal bool hasUnits = false;      // Its width or its height is in a unit
    internal List<SVGPath> clipShapes = new List<SVGPath>();    // The clip paths of the image
    internal List<Switch> switches = new List<Switch>();
    internal int shadingPieces = 0;     // The pieces of the shadings of its gradients, MAX_IMAGE_PIECES at most
    internal int drawnPieces = 0;       // The same, with those of its texts, as it is drawn
    // What its patterns draw, whose paths are among the clip paths, and what was
    // drawn of them since DrawOn
    internal List<SVGTile> tiles = new List<SVGTile>();
    private Dictionary<SVGTile, PageForm> drawnTiles;
    // What the filters draw, once it is drawn, the pictures of them, and what
    // SVGRaster.MAX_WORK limits
    internal Dictionary<SVGPath, List<SVGFilterPart>> filtered = null;   // Internal for the tests
    private Dictionary<String, ImageData> filterPictures = null;
    internal long filterWork = 0;
    private bool noPixels = false;      // It is drawn in PDF/A-1, which has no transparency
    private int outerClips = 0;         // The clip paths of what a filter draws, not of each thing in it
    private float reachX = 0f;          // How far outside the image what filters move into it is
    private float reachY = 0f;
    private int flats = 0;              // The clip paths in each other that are being drawn in PDF/A-1
    private bool inTile = false;        // A tile is being drawn, which can be outside the image

    /// <summary>
    /// Used to embed SVG images in the PDF document.
    /// </summary>
    /// <param name="svgPath">the path to the SVG file.</param>
    public SVGImage(String svgPath) {
        using (FileStream stream = new FileStream(svgPath, FileMode.Open, FileAccess.Read)) {
            Read(stream);
        }
    }

    /// <summary>
    /// Used to embed SVG images in the PDF document.
    /// </summary>
    /// <param name="stream">the input stream.</param>
    public SVGImage(Stream stream) {
        Read(stream);
    }

    // Reads the file, with a reader of its own, which adds what it draws to the
    // paths.
    private void Read(Stream stream) {
        paths = new List<SVGPath>();
        XMLNode document;
        try {
            document = XMLParser.ParseSkippingDoctype(stream);
        } catch (XMLException e) {
            throw new InvalidDataException("parsing SVG: " + e.Message, e);
        }
        SVGReader reader = new SVGReader(document, this);
        reader.Draw(document, false);
        if (reader.blended) {   // With what is in the image, not with the page under it
            Isolate(0);
        }
        ProcessPaths(paths);
    }

    // Reads the size and the viewBox of the svg element of the file, which give
    // the state its viewport.
    internal void ReadSize(Dictionary<String, String> attributes, SVGState state) {
        String width = SVGReader.Attribute(attributes, "width");
        String height = SVGReader.Attribute(attributes, "height");
        w = RootLength(state, width);
        h = RootLength(state, height);
        // viewbox in lower case when there is no viewBox, as an HTML page's
        // parser reads an inline svg, whose files keep it
        if (!attributes.TryGetValue("viewBox", out viewBox)) {
            attributes.TryGetValue("viewbox", out viewBox);
        }
        attributes.TryGetValue("preserveAspectRatio", out preserveAspectRatio);
        hasUnits = HasUnit(width) || HasUnit(height);
        inUnits = String.IsNullOrEmpty(viewBox) && w > 0f && h > 0f && hasUnits;
        state.viewport = new double[] {w, h};
        if (inUnits) {
            state.viewport = new double[] {w/PIXEL, h/PIXEL};
        }
        List<double> box = SVGState.ParseNumbers(viewBox ?? "");
        if (box != null && box.Count == 4) {
            state.viewport = new double[] {box[2], box[3]};
        }
    }

    // Fades what an element drew, the paths since before, by its opacity: more
    // than one as one group, so that shapes that overlap fade as one, and one by
    // its own. A shape with a fill and a stroke is one here, and its stroke shows
    // half of the fill under it: a group for each would make a chart of
    // thousands of circles several times larger.
    internal void Fade(float opacity, int before) {
        SVGPath last;
        int painted = PaintedSince(before, out last);
        if (painted > 1 || (painted == 1 && OverlapsSince(before))) {
            GroupSince(before);
        }
        for (int i = before; i < paths.Count; i++) {
            SVGPath path = paths[i];
            path.opacity = (float) (path.opacity * opacity);
            path.fillAlpha = (float) (path.fillAlpha * opacity);
            path.strokeAlpha = (float) (path.strokeAlpha * opacity);
            if (path.fillAlpha == 0f) {
                path.fill = Color.transparent;
            }
            if (path.strokeAlpha == 0f) {
                path.stroke = Color.transparent;
            }
            if (path.text != null) {
                FadeRuns(path.text.runs, opacity);
                if (path.text.all != null) {
                    FadeRuns(path.text.all, opacity);   // Which the runs are made of again for a language
                }
            }
        }
    }

    // Makes the runs as opaque as the opacity.
    private static void FadeRuns(List<SVGText.Run> runs, float opacity) {
        foreach (SVGText.Run run in runs) {
            run.fillAlpha = (float) (run.fillAlpha * opacity);
            run.strokeAlpha = (float) (run.strokeAlpha * opacity);
            if (run.lines != null && run.lines.Count > 0) {
                run.lines = SVGTextLine.CopyOf(run.lines);  // Which the runs of a text share
                foreach (SVGTextLine line in run.lines) {
                    line.alpha = (float) (line.alpha * opacity);
                }
            }
        }
    }

    // Returns true when what was drawn since is a shape whose stroke would show
    // its fill under it once both are faded. One whose fill and stroke are
    // opaque does not: a PDF fades what it fills and strokes at once as one.
    private bool OverlapsSince(int before) {
        for (int i = before; i < paths.Count; i++) {
            SVGPath path = paths[i];
            if (path.group != null) {
                continue;
            }
            if (path.text != null) {
                if (path.text.Overlaps()) {
                    return true;
                }
                continue;
            }
            if (path.fill == Color.transparent || path.stroke == Color.transparent || path.knocks) {
                continue;
            }
            if (!path.PaintsAtOnce() || IsUneven() || path.fillAlpha < 1f || path.strokeAlpha < 1f) {
                return true;
            }
            path.knocks = true;
        }
        return false;
    }

    // Returns true when the viewBox of the file may be stretched more in one
    // direction than in the other, which makes every pen uneven.
    private bool IsUneven() {
        return !String.IsNullOrEmpty(viewBox) && preserveAspectRatio != null
                && SVGState.Trim(preserveAspectRatio).StartsWith("none", StringComparison.Ordinal);
    }

    // Returns the path of an element that is drawn as one group.
    internal static SVGPath NewGroup(List<SVGPath> group) {
        SVGPath path = new SVGPath();
        path.operations = new List<PathOp>();
        path.group = group;
        return path;
    }

    // The elements PDFjet draws, and a switch can choose.
    private static readonly HashSet<String> DRAWN = new HashSet<String> {
        "a", "circle", "ellipse", "g", "image", "line", "path", "polygon",
        "polyline", "rect", "svg", "switch", "text", "use",
    };

    // Returns true when a switch can draw the element: one PDFjet draws,
    // which asks for no extension, as PDFjet has none.
    private static bool IsSwitchable(XMLNode node) {
        return DRAWN.Contains(node.GetLocalName()) && node.GetAttribute("requiredExtensions") == null;
    }

    // A switch element: the children it can draw, up to the first with no
    // systemLanguage, which is drawn when none before it is, and the languages
    // of each, null for no systemLanguage. A PDF has no reader's language, so
    // the language is that of the PDF, and an image is read before it is known:
    // each child is read, and the one that is drawn is chosen in DrawOn.
    internal sealed class Switch {
        internal readonly List<XMLNode> children = new List<XMLNode>();
        internal readonly List<List<String>> languages = new List<List<String>>();
        internal int chosen = -1;   // The child drawn in the language of the PDF, or -1

        // The test of the systemLanguage of an element: a switch of the one child.
        internal Switch(List<String> languages) {
            this.languages.Add(languages);
        }

        internal Switch(XMLNode node) {
            foreach (XMLNode child in node.GetChildren()) {
                if (!IsSwitchable(child)) {
                    continue;
                }
                children.Add(child);
                String value = child.GetAttribute("systemLanguage");
                if (value == null) {
                    languages.Add(null);
                    break;  // Nothing after it can be drawn
                }
                languages.Add(Languages(value));
            }
        }

        // Chooses the first child that has the language, or no systemLanguage.
        internal void Choose(String language) {
            chosen = -1;
            for (int i = 0; i < languages.Count; i++) {
                List<String> list = languages[i];
                if (list == null || list.Contains(language)) {
                    chosen = i;
                    return;
                }
            }
        }
    }

    // The child of a switch that an element is in.
    internal sealed class Choice {
        private readonly Switch of;
        private readonly int child;

        internal Choice(Switch of, int child) {
            this.of = of;
            this.child = child;
        }

        internal bool IsChosen() {
            return of.chosen == child;
        }
    }

    // Returns the primary subtags of the languages of a systemLanguage, a list
    // split by commas. That of an empty one has none: it matches no language,
    // as SVG says.
    internal static List<String> Languages(String value) {
        List<String> languages = new List<String>();
        foreach (String language in value.Split(',')) {
            if (language.Trim().Length > 0) {
                languages.Add(PrimaryLanguage(language));
            }
        }
        return languages;
    }

    // Returns the primary subtag of a language, en-US's en, in lower case, and
    // en for no language.
    private static String PrimaryLanguage(String language) {
        if (language == null) {
            return "en";
        }
        language = language.Trim();
        int dash = language.IndexOf('-');
        if (dash != -1) {
            language = language.Substring(0, dash);
        }
        return (language.Length == 0) ? "en" : language.ToLowerInvariant();
    }

    // Places the texts of the paths, in the fonts of the PDF of the page.
    private void PlaceTexts(List<SVGPath> paths, Page page) {
        foreach (SVGPath path in paths) {
            if (path.text != null) {
                path.text.Choose();
                foreach (SVGText.Run run in path.text.runs) {
                    run.font = FontOf(run, page);
                }
                path.text.Place();
            }
        }
    }

    // Returns the paths drawn in the language of the PDF, those in a child of a
    // switch that is not chosen left out.
    private List<SVGPath> ChosenPaths(String language) {
        if (switches.Count == 0) {
            return paths;
        }
        String primary = PrimaryLanguage(language);
        foreach (Switch choice in switches) {
            choice.Choose(primary);
        }
        return Chosen(paths);
    }

    // Returns the paths that are chosen, and those of the elements drawn as a
    // group and of their masks.
    internal static List<SVGPath> Chosen(List<SVGPath> paths) {
        List<SVGPath> chosen = new List<SVGPath>(paths.Count);
        foreach (SVGPath path in paths) {
            if (!path.IsChosen()) {
                continue;
            }
            if (path.group != null) {
                SVGPath masked = path.Copy();
                masked.group = Chosen(path.group);
                // None is not an empty one, which hides the group
                masked.mask = (path.mask != null) ? Chosen(path.mask) : null;
                chosen.Add(masked);
            } else {
                chosen.Add(path);
            }
        }
        return chosen;
    }

    // Returns what the mask of the path draws, in linear RGB, whose luminance is
    // the mask then, when it says so.
    internal List<SVGPath> MaskOf(SVGPath path) {
        if (!path.maskLinear) {
            return path.mask;
        }
        return SVGRecoloring.Paths(Recoloring(TO_LINEAR), path.mask);
    }

    // The step that takes the colors of sRGB to linear RGB.
    private static readonly SVGColorStep[] TO_LINEAR = NewToLinear();

    private static SVGColorStep[] NewToLinear() {
        byte[] table = new byte[256];
        for (int i = 0; i < table.Length; i++) {
            table[i] = (byte) ((SVGFilter.LINEARIZED[i] + 128)/257);
        }
        return new SVGColorStep[] {SVGColorStep.Of(null, new byte[][] {table, table, table}, false)};
    }

    // Moves the points of the operations by the matrix.
    internal static void Transform(double[] m, List<PathOp> operations) {
        if (SVGState.IsIdentity(m)) {
            return;
        }
        foreach (PathOp op in operations) {
            float[] point = Transform(m, op.x, op.y);
            op.x = point[0];
            op.y = point[1];
            if (op.cmd == 'C') {
                point = Transform(m, op.x1, op.y1);
                op.x1 = point[0];
                op.y1 = point[1];
                point = Transform(m, op.x2, op.y2);
                op.x2 = point[0];
                op.y2 = point[1];
            }
        }
    }

    // Returns the point that the matrix takes the point to.
    internal static float[] Transform(double[] m, float x, float y) {
        return new float[] {
            (float) (m[0]*x + m[2]*y + m[4]),
            (float) (m[1]*x + m[3]*y + m[5]),
        };
    }

    // A user unit of an svg element whose size is in a unit such as mm and
    // that has no viewBox, in points. Such a size is the size of its pixels,
    // 96 in an inch, and what is in it is drawn in those.
    internal const float PIXEL = 0.75f;

    // Returns true when the length has a unit that is not a pixel.
    private static bool HasUnit(String value) {
        String text = value.Trim();
        foreach (String unit in SVGState.UNITS) {
            if (!unit.Equals("px") && text.EndsWith(unit, StringComparison.Ordinal)) {
                return true;
            }
        }
        return false;
    }

    // Returns the width or the height of the svg element in points, and 0 for
    // a length that PDFjet cannot read, a percentage among them, which leaves
    // the size to the viewBox.
    private static float ParseLength(String value) {
        String text = value.Trim();
        float scale = 1f;
        for (int i = 0; i < SVGState.UNITS.Length; i++) {
            if (text.EndsWith(SVGState.UNITS[i], StringComparison.Ordinal)) {
                text = text.Substring(0, text.Length - SVGState.UNITS[i].Length).Trim();
                scale = SVGState.POINTS[i];
                break;
            }
        }
        float number;
        if (!SVGState.ParseFloat(text, out number) || float.IsInfinity(number) || float.IsNaN(number)) {
            return 0f;
        }
        return number*scale;
    }

    // Returns ParseLength of a length that may be in the units of the font size of
    // the svg element.
    private static float RootLength(SVGState state, String value) {
        if (SVGState.IsInFontUnits(value)) {
            double length;
            state.Length(value, 0.0, out length);
            return (float) length;
        }
        return ParseLength(value);
    }

    private void ProcessPaths(List<SVGPath> paths) {
        if ((viewBox == null || viewBox.Equals("")) && !inUnits) {
            return;
        }
        float[] box = new float[4];
        if (inUnits) {
            box[2] = w/PIXEL;
            box[3] = h/PIXEL;
        } else {
            List<double> list = SVGState.ParseNumbers(viewBox);
            if (list == null || list.Count != 4) {
                throw new InvalidDataException("Invalid SVG viewBox \"" + viewBox + "\": four numbers are needed.");
            }
            for (int i = 0; i < 4; i++) {
                box[i] = (float) list[i];
            }
            if (box[2] <= 0f || box[3] <= 0f) {
                throw new InvalidDataException(
                        "Invalid SVG viewBox \"" + viewBox + "\": its width and height have to be above zero.");
            }
        }
        // A size the file does not give, or one in a unit PDFjet cannot read,
        // is the other one in the proportions of the viewBox, or the size of
        // the viewBox when both are missing, where scaling it by a width of
        // zero would draw every path at the origin.
        if (w == 0f && h == 0f) {
            w = box[2];
            h = box[3];
        } else if (w == 0f) {
            w = h * box[2] / box[3];
        } else if (h == 0f) {
            h = w * box[3] / box[2];
        }
        if (!FastFloat.IsWritable(w) || !FastFloat.IsWritable(h)) {
            throw new InvalidDataException(
                    "The SVG is too large: its width and height have to be numbers below 2147483648.");
        }

        // The viewBox is scaled to the size, and, unless preserveAspectRatio
        // is none, by the same factor across and down, as large as it fits
        // (meet) or as small as it covers (slice), and placed as it says, in
        // the middle by default.
        float sx = w / box[2];
        float sy = h / box[3];
        float tx = 0f;
        float ty = 0f;
        String[] fields = (preserveAspectRatio == null) ? new String[0] : preserveAspectRatio.Split(
                default(char[]), StringSplitOptions.RemoveEmptyEntries);
        int first = (fields.Length > 0 && fields[0].Equals("defer")) ? 1 : 0;
        // The alignment is read in the bytes of UTF-8, one char for each
        // byte, as the Go port reads it.
        String align = (fields.Length > first) ?
                Encoding.Latin1.GetString(Encoding.UTF8.GetBytes(fields[first])) : "xMidYMid";
        bool uniform = !align.Equals("none") && sx != sy;
        if (uniform) {
            float scale = (float) Math.Min((double) sx, (double) sy);
            if (fields.Length > first + 1 && fields[first + 1].Equals("slice")) {
                scale = (float) Math.Max((double) sx, (double) sy);
            }
            sx = scale;
            sy = scale;
            if (align.Length != 8) {
                align = "xMidYMid";
            }
            tx = AlignOffset(align.Substring(1, 3), w - box[2]*scale);
            ty = AlignOffset(align.Substring(5, 3), h - box[3]*scale);
        }
        float strokeScale = (float) Math.Sqrt(((double) sx) * ((double) sy));
        double[] fitted = {(double) (w/box[2]), 0.0, 0.0, (double) (h/box[3]),
                -(double) (box[0]*(w/box[2])), -(double) (box[1]*(h/box[3]))};
        if (uniform) {
            fitted = new double[] {(double) sx, 0.0, 0.0, (double) sy,
                    (double) (-box[0]*sx) + (double) tx, (double) (-box[1]*sy) + (double) ty};
        }
        foreach (SVGTile tile in tiles) {
            tile.matrix = SVGState.Multiply(fitted, tile.matrix);
        }
        List<SVGPath> all = new List<SVGPath>(paths);
        all.AddRange(clipShapes);
        float fittedScale = strokeScale;
        foreach (SVGPath path in all) {
            strokeScale = fittedScale;
            if (path.nonScaling) {
                strokeScale = hasUnits ? PIXEL : 1f;
            } else if (fitted[0] != fitted[3] && path.stroke != Color.transparent) {
                double[] pen = {1.0, 0.0, 0.0, 1.0, 0.0, 0.0};
                if (path.pen != null) {
                    path.pen.CopyTo(pen, 0);
                }
                path.pen = StrokePen(SVGState.Multiply(
                        new double[] {fitted[0], 0.0, 0.0, fitted[3], 0.0, 0.0}, pen));
            }
            path.strokeWidth *= strokeScale;
            if (path.dashArray != null) {
                for (int i = 0; i < path.dashArray.Length; i++) {
                    path.dashArray[i] *= strokeScale;
                }
                path.dashOffset *= strokeScale;
            }
            if (path.text != null) {
                double[] m = path.text.matrix;
                double ax = uniform ? sx : w/box[2];
                double ay = uniform ? sy : h/box[3];
                double ox = uniform ? tx : 0.0;
                double oy = uniform ? ty : 0.0;
                path.text.matrix = new double[] {
                    m[0]*ax, m[1]*ay, m[2]*ax, m[3]*ay, (m[4] - box[0])*ax + ox, (m[5] - box[1])*ay + oy};
            }
            foreach (SVGGradientFill gradient in new SVGGradientFill[] {path.gradient, path.strokeGradient}) {
                if (gradient != null) {
                    gradient.matrix = SVGState.Multiply(fitted, gradient.matrix);
                }
            }
            path.TransformPaints(fitted);
            foreach (PathOp op in path.operations) {
                if (uniform) {
                    op.x = (op.x - box[0])*sx + tx;
                    op.y = (op.y - box[1])*sy + ty;
                    op.x1 = (op.x1 - box[0])*sx + tx;
                    op.y1 = (op.y1 - box[1])*sy + ty;
                    op.x2 = (op.x2 - box[0])*sx + tx;
                    op.y2 = (op.y2 - box[1])*sy + ty;
                } else {
                    op.x = (op.x - box[0]) * w / box[2];
                    op.y = (op.y - box[1]) * h / box[3];
                    op.x1 = (op.x1 - box[0]) * w / box[2];
                    op.y1 = (op.y1 - box[1]) * h / box[3];
                    op.x2 = (op.x2 - box[0]) * w / box[2];
                    op.y2 = (op.y2 - box[1]) * h / box[3];
                }
            }
        }
    }

    // Returns how far the viewBox is moved across or down in the space left
    // over by it: none for Min, half for Mid and all for Max.
    internal static float AlignOffset(String align, float space) {
        if (align.Equals("Min")) {
            return 0f;
        }
        if (align.Equals("Max")) {
            return space;
        }
        return space / 2f;
    }

    /// <summary>Sets the location of the top left corner of this image on the page.</summary>
    public SVGImage SetLocation(float x, float y) {
        this.x = x;
        this.y = y;
        return this;
    }

    IDrawable IDrawable.SetLocation(float x, float y) {
        return SetLocation(x, y);
    }

    /// <summary>Scales this SVG image by the specified factor.</summary>
    public SVGImage ScaleBy(float factor) {
        ForgetFilters();
        List<SVGPath> all = new List<SVGPath>(paths);
        all.AddRange(clipShapes);
        double[] scaled = {(double) factor, 0.0, 0.0, (double) factor, 0.0, 0.0};
        foreach (SVGTile tile in tiles) {
            tile.matrix = SVGState.Multiply(scaled, tile.matrix);
        }
        foreach (SVGPath path in all) {
            path.strokeWidth *= factor;
            if (path.dashArray != null) {
                for (int i = 0; i < path.dashArray.Length; i++) {
                    path.dashArray[i] *= factor;
                }
                path.dashOffset *= factor;
            }
            if (path.text != null) {
                double[] m = path.text.matrix;
                path.text.matrix = new double[] {
                    m[0]*factor, m[1]*factor, m[2]*factor, m[3]*factor, m[4]*factor, m[5]*factor};
            }
            foreach (SVGGradientFill gradient in new SVGGradientFill[] {path.gradient, path.strokeGradient}) {
                if (gradient != null) {
                    gradient.matrix = SVGState.Multiply(scaled, gradient.matrix);
                }
            }
            path.TransformPaints(scaled);
            foreach (PathOp op in path.operations) {
                op.x1 *= factor;
                op.y1 *= factor;
                op.x2 *= factor;
                op.y2 *= factor;
                op.x *= factor;
                op.y *= factor;
            }
        }
        this.scaled = this.scaled*(double) factor;
        this.w *= factor;
        this.h *= factor;
        return this;
    }

    /// <summary>Sets the URI for the "click box" action.</summary>
    public SVGImage SetURIAction(String uri) {
        this.uri = uri;
        return this;
    }

    /// <summary>Sets the destination key for the action.</summary>
    public SVGImage SetGoToAction(String key) {
        this.key = key;
        return this;
    }

    /// <summary>Sets the alternate description of this image.</summary>
    public SVGImage SetAltDescription(String altDescription) {
        this.altDescription = altDescription;
        return this;
    }

    /// <summary>Sets the actual text of this image.</summary>
    public SVGImage SetActualText(String actualText) {
        this.actualText = actualText;
        return this;
    }

    /// <summary>Sets the language of this image, for example "en-US".</summary>
    public SVGImage SetLanguage(String language) {
        this.language = language;
        return this;
    }

    /// <summary>
    /// Sets the font of the text of the image, in place of the fonts PDFjet
    /// carries: for the text of a language they do not have, such as Chinese,
    /// or for a font of one's own.
    /// </summary>
    /// <param name="font">the font.</param>
    /// <returns>this SVGImage object.</returns>
    public SVGImage SetFont(Font font) {
        ForgetFilters();
        this.font = font;
        return this;
    }

    /// <summary>
    /// Sets the font of the bold text of the image, whose font-weight is bold
    /// or 600 or more, when a font is set with SetFont; unless set, that font
    /// draws the bold text too.
    /// </summary>
    /// <param name="font">the bold font.</param>
    /// <returns>this SVGImage object.</returns>
    public SVGImage SetBoldFont(Font font) {
        ForgetFilters();
        this.boldFont = font;
        return this;
    }

    // Gives the image the italic, bold italic and monospace fonts of a
    // Markdown document, with the regular and bold ones of SetFont and
    // SetBoldFont: its text in the document's fonts keeps the style the SVG
    // asks for, where the regular and bold ones alone drew all of it upright
    // (code review, 23 November 2026).
    internal void SetMarkdownFonts(Font italic, Font boldItalic, Font mono) {
        ForgetFilters();
        this.italicFont = italic;
        this.boldItalicFont = boldItalic;
        this.monoFont = mono;
    }

    // Returns the font of a run: of the fonts set, the monospace one for a
    // monospace family, the bold italic or italic one for italic text, the
    // bold one for a weight of 600 or more, each when it is set, or else the
    // one of SetFont; with none set, the face of the fonts PDFjet carries of
    // its family, weight and style, from resources/fonts or the library. With
    // neither, as the small DLL run away from resources/fonts, it throws: the
    // text is never drawn in a core font.
    internal Font FontOf(SVGText.Run run, Page page) {
        if (font != null) {
            if ((run.family == BundledFonts.MONO || run.family == BundledFonts.COUSINE) && monoFont != null) {
                return monoFont;
            }
            if (run.italic && run.weight >= 600 && boldItalicFont != null) {
                return boldItalicFont;
            }
            if (run.italic && italicFont != null) {
                return italicFont;
            }
            return (run.weight >= 600 && boldFont != null) ? boldFont : font;
        }
        PDF pdf = page.pdf;
        // A font PDFjet carries would not reach the resources of a page that was
        // read: the text was lost, or the PDF did not open.
        if (page.pageObj != null) {
            pdf.Fail(new InvalidOperationException("The text of an SVG on a page read from a PDF needs a font: "
                    + "set one with SetFont, and add it to the page with AddResource."));
        }
        Font bundled = BundledFonts.Get(pdf, run.family, run.weight, run.italic);
        if (bundled == null) {
            pdf.Fail(new InvalidOperationException("The font "
                    + BundledFonts.FileName(run.family, run.weight, run.italic)
                    + " is not one of the fonts PDFjet carries, in resources/fonts or in PDFjet.dll: "
                    + "set a font with SetFont."));
        }
        return bundled;
    }

    /// <summary>Returns the width of this SVG image.</summary>
    public float GetWidth() {
        return this.w;
    }

    /// <summary>Returns the height of this SVG image.</summary>
    public float GetHeight() {
        return this.h;
    }

    // Whether a PDF can hold the points and the stroke width of the path
    // where it is drawn: a transform or a scale such as scale(1e30) can take
    // them out of its range, and such a path is not drawn.
    private bool IsWritable(SVGPath path, Page page) {
        if (!page.CanHold(path.strokeWidth)) {
            return false;
        }
        if (path.stroke != Color.transparent && path.dashArray != null) {
            foreach (float length in path.dashArray) {
                if (!page.CanHold(length)) {
                    return false;
                }
            }
            if (!page.CanHold(DashPhase(path))) {
                return false;
            }
        }
        return AreWritable(path.operations, page) && ClipsAreWritable(path.clips, page);
    }

    // Returns the dash offset as a PDF writes it, which is not below zero: an
    // offset below zero starts as far before the pattern, the same place as
    // that far from the end of the pattern (review of 30 October 2026).
    internal static float DashPhase(SVGPath path) {
        if (path.dashOffset >= 0f) {
            return path.dashOffset;
        }
        double sum = 0.0;
        foreach (float length in path.dashArray) {
            sum += length;
        }
        double phase = ((double) path.dashOffset) % sum;
        if (phase < 0.0) {
            phase += sum;
        }
        return (float) Math.Abs(phase);
    }

    // Whether a PDF can hold the clip paths.
    private bool ClipsAreWritable(List<SVGPath> clips, Page page) {
        if (clips != null) {
            foreach (SVGPath clip in clips) {
                if (!AreWritable(clip.operations, page) || !PartsAreWritable(clip, page)) {
                    return false;
                }
            }
        }
        return true;
    }

    // Returns true when a PDF can hold the text matrices and the font sizes of
    // the texts of the clip path.
    private bool PartsAreWritable(SVGPath clip, Page page) {
        if (clip.parts != null) {
            foreach (SVGPath part in clip.parts) {
                foreach (SVGText.Run run in part.text.runs) {
                    if (run.Clips()) {
                        if (!page.CanHold(run.fontSize)) {
                            return false;
                        }
                        if (!PiecesAreWritable(TextPieces(part.text, run, page), page)) {
                            return false;
                        }
                    }
                }
            }
        }
        return true;
    }

    // Whether a PDF can hold the matrices of the text.
    private static bool PiecesAreWritable(List<SVGTextPiece> pieces, Page page) {
        foreach (SVGTextPiece piece in pieces) {
            foreach (float value in piece.matrix) {
                if (!page.CanHold(value)) {
                    return false;
                }
            }
        }
        return true;
    }

    // Whether a PDF can hold the points of the operations.
    private bool AreWritable(List<PathOp> operations, Page page) {
        foreach (PathOp op in operations) {
            if (!IsWritable(op.x, op.y, page) || (op.cmd == 'C' &&
                    (!IsWritable(op.x1, op.y1, page) || !IsWritable(op.x2, op.y2, page)))) {
                return false;
            }
        }
        return true;
    }

    private bool IsWritable(float x, float y, Page page) {
        x += this.x;
        y += this.y;
        return FastFloat.IsWritable(x) && FastFloat.IsWritable(y) && FastFloat.IsWritable(page.height - y);
    }

    // Draws a path, filled and then stroked, or stroked first when its
    // paint-order says. An opacity, a line cap and a line join are set in a
    // graphics state of the path's own.
    private void drawPath(SVGPath path, Page page) {
        bool fill = path.fill != Color.transparent;
        bool stroke = path.stroke != Color.transparent;
        if (path.operations.Count == 0 || (!fill && !stroke) || !IsWritable(path, page)) {
            return;
        }
        // PDF/A-1 has no transparency, so there the path is drawn opaque, as
        // an annotation is (review of 12 October 2026, R9).
        bool alpha = !page.pdf.IsPDFA1() && ((fill && path.fillAlpha < 1f) || (stroke && path.strokeAlpha < 1f));
        bool lineCap = stroke && path.lineCap != CapStyle.BUTT;
        bool lineJoin = stroke && path.lineJoin != JoinStyle.MITER;
        // A limit of 4 is set around the whole image, in DrawOn
        bool miter = stroke && path.lineJoin == JoinStyle.MITER && path.miterLimit != 4f;
        bool dash = stroke && path.dashArray != null;
        bool state = alpha || lineCap || lineJoin || miter || dash || path.clips != null;
        if (state) {
            page.SaveGraphicsState();
            Clip(path.clips, page);
            if (dash) {
                AppendDash(path, page);
            }
            if (alpha) {
                GraphicsState gs = new GraphicsState();
                gs.SetAlphaNonStroking(path.fillAlpha);
                gs.SetAlphaStroking(path.strokeAlpha);
                page.SetGraphicsState(gs);
            }
            if (lineCap) {
                page.SetLineCapStyle(path.lineCap);
            }
            if (lineJoin) {
                page.SetLineJoinStyle(path.lineJoin);
            }
            if (miter) {
                page.Append(path.miterLimit);
                page.Append(" M\n");
            }
        }

        if (fill && stroke && path.PaintsAtOnce()
                && (path.knocks || (path.fillAlpha == 1f && path.strokeAlpha == 1f))) {
            page.SetBrushColor(path.fill);
            page.SetPenColor(path.stroke);
            page.SetPenWidth(path.strokeWidth);
            AppendPath(page, path.operations, true);
            page.Append(path.evenOdd ? "B*\n" : "B\n");
            if (state) {
                page.RestoreGraphicsState();
            }
            return;
        }

        for (int pass = 0; pass < 2; pass++) {
            bool strokePass = (pass == 0) == path.strokeFirst;
            if (!strokePass && fill && path.pattern != null) {
                PaintPattern(path.pattern, page, false, delegate() {
                    FillOperations(path, page);
                });
            } else if (!strokePass && fill && path.gradient != null) {
                FillGradient(path, page);
            } else if (!strokePass && fill) {
                page.SetBrushColor(path.fill);
                FillOperations(path, page);
            }

            if (strokePass && stroke && (path.strokeGradient != null || path.strokePattern != null)) {
                Action paint = delegate() {
                    if (dash) {
                        AppendDash(path, page);
                    }
                    if (lineCap) {
                        page.SetLineCapStyle(path.lineCap);
                    }
                    if (lineJoin) {
                        page.SetLineJoinStyle(path.lineJoin);
                    }
                    if (miter) {
                        page.Append(path.miterLimit);
                        page.Append(" M\n");
                    }
                    page.SetPenWidth(path.strokeWidth);
                    StrokePath(path, page);
                };
                if (path.strokePattern != null) {
                    // A tiling is drawn with the alpha of a fill, whatever it strokes
                    bool faded = alpha && path.strokeAlpha != path.fillAlpha;
                    if (faded) {
                        page.SaveGraphicsState();
                        GraphicsState gs = new GraphicsState();
                        gs.SetAlphaNonStroking(path.strokeAlpha);
                        gs.SetAlphaStroking(path.strokeAlpha);
                        page.SetGraphicsState(gs);
                    }
                    PaintPattern(path.strokePattern, page, true, paint);
                    if (faded) {
                        page.RestoreGraphicsState();
                    }
                } else {
                    PaintGradient(path.strokeGradient, page, true, paint);
                }
            } else if (strokePass && stroke) {
                page.SetPenColor(path.stroke);
                page.SetPenWidth(path.strokeWidth);
                // Z closes a subpath, and the path is stroked once, all of its
                // subpaths together, as SVG strokes it.
                StrokePath(path, page);
            }
        }

        if (state) {
            page.RestoreGraphicsState();
        }
    }

    // Fills the path, whose Z needs no operator, as a fill closes a subpath.
    private void FillOperations(SVGPath path, Page page) {
        AppendPath(page, path.operations, false);
        if (path.evenOdd) {
            page.Append("f*\n");
        } else {
            page.FillPath();
        }
    }

    // Strokes the path, with a pen that is not round when the transform of its
    // element is not as large across as it is down.
    private void StrokePath(SVGPath path, Page page) {
        if (path.pen != null && StrokeWithPen(path, page)) {
            return;
        }
        AppendPath(page, path.operations, true);
        page.StrokePath();
    }

    // Strokes the path with its pen, or returns false when it cannot.
    private bool StrokeWithPen(SVGPath path, Page page) {
        // The pen is that of the matrix, and the path goes through its inverse
        double[] m = {path.pen[0], path.pen[1], path.pen[2], path.pen[3], 0.0, 0.0};
        double[] inverse = SVGGradient.Inverse(m);
        if (inverse == null) {
            return false;
        }
        List<PathOp> operations = new List<PathOp>(path.operations.Count);
        foreach (PathOp op in path.operations) {
            operations.Add(op.Copy());
        }
        Transform(inverse, operations);
        double left = (double) x;
        double top = (double) page.height - (double) y;
        float tx = (float) (left - m[0]*left + m[2]*top);
        float ty = (float) (top + m[1]*left - m[3]*top);
        if (!AreWritable(operations, page) || !page.CanHold(tx) || !page.CanHold(ty)) {
            return false;
        }
        page.SaveGraphicsState();
        foreach (double value in new double[] {m[0], -m[1], -m[2], m[3]}) {
            page.AppendPrecise((float) value);
            page.Append(' ');
        }
        page.Append(tx);
        page.Append(' ');
        page.Append(ty);
        page.Append(" cm\n");
        AppendPath(page, operations, true);
        page.StrokePath();
        page.RestoreGraphicsState();
        return true;
    }

    // Returns the matrix of the pen of a stroke under the transform, of the area
    // of a round one, or null for one that is round.
    internal static double[] StrokePen(double[] m) {
        double across = m[0]*m[0] + m[1]*m[1];
        double down = m[2]*m[2] + m[3]*m[3];
        double skew = m[0]*m[2] + m[1]*m[3];
        double scale = Math.Sqrt(Math.Abs(m[0]*m[3] - m[1]*m[2]));
        if ((Math.Abs(across - down) <= 0.02*(across + down) && Math.Abs(skew) <= 0.01*(across + down))
                || !(scale > 1e-3*Math.Sqrt(across + down))) {
            return null;
        }
        return new double[] {m[0]/scale, m[1]/scale, m[2]/scale, m[3]/scale};
    }

    // Appends the operations, in the space of the image, to the path of the page:
    // its moves, lines and curves, and, when closes, the Z that closes a subpath,
    // which a stroke and a clip close and a fill needs not.
    internal void AppendPath(Page page, List<PathOp> operations, bool closes) {
        bool limited = page.pdf.IsPDFA1();      // Whose numbers are up to 32767
        float least = -32000f + page.height;
        foreach (PathOp op in operations) {
            if (op.cmd == 'Z') {
                if (closes) {
                    page.Append("h\n");
                }
                continue;
            }
            float px = op.x + x;
            float py = op.y + y;
            float x1 = op.x1 + x;
            float y1 = op.y1 + y;
            float x2 = op.x2 + x;
            float y2 = op.y2 + y;
            if (limited) {
                px = Math.Max(-32000f, Math.Min(32000f, px));
                py = Math.Max(least, Math.Min(32000f, py));
                x1 = Math.Max(-32000f, Math.Min(32000f, x1));
                y1 = Math.Max(least, Math.Min(32000f, y1));
                x2 = Math.Max(-32000f, Math.Min(32000f, x2));
                y2 = Math.Max(least, Math.Min(32000f, y2));
            }
            if (op.cmd == 'M') {
                page.MoveTo(px, py);
            } else if (op.cmd == 'L') {
                page.LineTo(px, py);
            } else if (op.cmd == 'C') {
                page.CurveTo(x1, y1, x2, y2, px, py);
            }
        }
    }

    // Sets the dashes of the stroke of the path.
    private static void AppendDash(SVGPath path, Page page) {
        page.Append('[');
        for (int i = 0; i < path.dashArray.Length; i++) {
            if (i > 0) {
                page.Append(' ');
            }
            page.Append(path.dashArray[i]);
        }
        page.Append("] ");
        page.Append(DashPhase(path));
        page.Append(" d\n");
    }

    // Draws the paths, the texts and the elements with a mask, in turn.
    private void DrawPaths(List<SVGPath> paths, Page page) {
        foreach (SVGPath path in paths) {
            bool blend = path.blend != null && !page.pdf.IsPDFA1();     // Which has no transparency
            if (blend) {
                page.SaveGraphicsState();
                page.SetGraphicsState(new GraphicsState().SetBlendMode(path.blend));
            }
            if (path.group != null) {
                DrawGroup(path, page);
            } else if (path.text != null) {
                DrawText(path.text, path.clips, page);
            } else if (path.picture != null) {
                DrawPicture(path, page);
            } else {
                drawPath(path, page);
            }
            if (blend) {
                page.RestoreGraphicsState();
            }
        }
    }

    // How many clip paths of elements in each other are drawn in PDF/A-1.
    private const int MAX_FLATS = 16;

    // Draws an element with a mask, an opacity or a blend mode: what it draws is one
    // transparency group, so that shapes in it that overlap fade as one, and
    // what its mask draws is the group of the soft mask that fades it. PDF/A-1
    // has no transparency, so there the element is drawn whole.
    private void DrawGroup(SVGPath path, Page page) {
        if (path.opacity == 0f) {
            return;
        }
        if (path.flat != null && page.pdf.IsPDFA1()) {
            // Which allows 28 graphics states inside each other: deeper ones are not clipped
            if (flats >= MAX_FLATS) {
                DrawFilterOrGroup(path, page);
                return;
            }
            flats++;
            page.SaveGraphicsState();
            int around = outerClips;
            outerClips = 0;     // It is none of the clip paths of what a filter draws
            Clip(new List<SVGPath> {path.flat}, page);
            outerClips = around;
            DrawFilterOrGroup(path, page);
            page.RestoreGraphicsState();
            flats--;
            return;
        }
        if (page.pdf.IsPDFA1() || (path.filter != null && path.mask == null && path.opacity == 1f
                && path.blend == null && !path.filter.filter.blends)) {
            DrawFilterOrGroup(path, page);
            return;
        }
        float[] box = FormBox(page);
        if (box == null) {
            return;
        }
        PageForm mask = null;
        if (path.mask != null) {
            int outer = outerClips;
            outerClips = 0;     // The paths of a mask have its clip paths alone
            page.BeginForm();
            DrawPaths(MaskOf(path), page);
            outerClips = outer;
            mask = page.EndForm(box, "/DeviceRGB");
        }
        page.BeginForm();
        DrawFilterOrGroup(path, page);
        PageForm group = page.EndForm(box, SVGBlend.GroupSpace(path.isolated
                || (path.filter != null && path.filter.filter.blends)));
        page.SaveGraphicsState();
        if (mask != null) {
            page.SetFormMask(mask, path.maskAlpha);
        }
        if (path.opacity < 1f) {
            GraphicsState gs = new GraphicsState();
            gs.SetAlphaNonStroking(path.opacity);
            gs.SetAlphaStroking(path.opacity);
            page.SetGraphicsState(gs);
        }
        page.DrawForm(group);
        page.RestoreGraphicsState();
    }

    private void DrawFilterOrGroup(SVGPath path, Page page) {
        if (path.filter != null) {
            DrawFilter(path, page);
        } else {
            DrawPaths(path.group, page);
        }
    }

    // Returns the bounding box of the forms of the image on the page: the
    // image, outside which nothing is drawn, or, of an image of no known size or
    // of what a pattern draws, which its tiling puts in the image, more than a
    // page. Returns null for one a PDF cannot hold.
    private float[] FormBox(Page page) {
        if (inTile || w <= 0f || h <= 0f) {
            return new float[] {-14400f, -14400f, 14400f, 14400f};
        }
        double top = (double) page.height - (double) y;
        float[] box = new float[] {
            (float) Math.Floor((double) x),
            (float) Math.Floor(top - (double) h),
            (float) Math.Ceiling((double) x + (double) w),
            (float) Math.Ceiling(top),
        };
        box[0] -= reachX;
        box[1] -= reachY;
        box[2] += reachX;
        box[3] += reachY;
        foreach (float v in box) {
            if (!page.CanHold(v)) {
                return null;
            }
        }
        return box;
    }

    // Returns how far a stroke is outside its path: its miter joins reach as far
    // as their limit, and square caps by their corner; a limit far above the
    // usual ones counts as 10.
    internal static double StrokeReach(float width, float miterLimit) {
        return ((double) width) / 2.0 * Math.Max(1.5, Math.Min((double) miterLimit, 10.0));
    }

    // Draws the stroke of a text in a gradient or a pattern, which fill draws
    // what it is given in: all over, in a soft mask whose shape is the stroke,
    // which paint draws. A stroke whose color is a pattern, as that of a path, is
    // drawn in black, or not at all, by some viewers when it is that of a text.
    // PDF/A-1 has no soft masks, so there it is drawn in the mean color.
    private void StrokeText(Action<Action> fill, float alpha, Page page, Action paint) {
        float[] box = FormBox(page);
        if (box == null) {
            return;
        }
        page.BeginForm();
        page.SetPenColor(Color.black);
        paint();
        PageForm mask = page.EndForm(box, "/DeviceRGB");
        page.BeginForm();
        fill(delegate() {
            AppendBox(page, box);
        });
        PageForm form = page.EndForm(box, "/DeviceRGB");
        page.SaveGraphicsState();
        page.SetFormMask(mask, true);
        if (alpha < 1f) {
            GraphicsState gs = new GraphicsState();
            gs.SetAlphaNonStroking(alpha);
            gs.SetAlphaStroking(alpha);
            page.SetGraphicsState(gs);
        }
        page.DrawForm(form);
        page.RestoreGraphicsState();
    }

    // Draws a stroke, or the fill of a text, in the gradient: what paint draws,
    // in a form whose color is a pattern of the shading. A fade is the same, in
    // the opacities of the stops, as a soft mask, but in PDF/A-1, which has no
    // transparency.
    private void PaintGradient(SVGGradientFill f, Page page, bool stroke, Action paint) {
        String matrix = GradientMatrix(f, page);
        if (matrix == null) {
            return;
        }
        float[] box = FormBox(page);
        if (box == null) {
            return;
        }
        page.SaveGraphicsState();
        if (f.mask != null && !page.pdf.IsPDFA1()) {
            page.BeginForm();
            page.SetPattern(f.mask, matrix, stroke);
            paint();
            page.SetFormMask(page.EndForm(box, "/DeviceGray"), false);
        }
        page.BeginForm();
        page.SetPattern(f.shading, matrix, stroke);
        paint();
        page.DrawForm(page.EndForm(box, null));
        page.RestoreGraphicsState();
    }

    // Returns the matrix from the space of the gradient's coordinates to the
    // page, its six numbers written, or null for one that a PDF cannot hold.
    private String GradientMatrix(SVGGradientFill f, Page page) {
        double[] m = f.matrix;
        float[] values = new float[] {
            (float) m[0], (float) -m[1], (float) m[2], (float) -m[3],
            (float) (m[4] + (double) x), (float) ((double) page.height - (double) y - m[5]),
        };
        StringBuilder cm = new StringBuilder(96);
        for (int i = 0; i < values.Length; i++) {
            float v = values[i];
            if (!page.CanHold(v)) {
                return null;
            }
            if (i < 4) {
                cm.Append(Encoding.ASCII.GetString(FastFloat.ToPreciseByteArray(v)));
            } else {
                cm.Append(Encoding.ASCII.GetString(FastFloat.ToByteArray(v)));
            }
            if (i < 5) {
                cm.Append(' ');
            }
        }
        return cm.ToString();
    }

    // Fills the path with its gradient: the shading painted inside the path as
    // a clip, in the space of the gradient's coordinates, which the matrix
    // takes to the image's and cm to the page's.
    private void FillGradient(SVGPath path, Page page) {
        String cm = GradientMatrix(path.gradient, page);
        if (cm == null) {
            return;
        }
        cm += " cm\n";
        page.SaveGraphicsState();
        // A fade: the shading of the opacities of the stops, painted the same,
        // is the soft mask of the fill. PDF/A-1 has no transparency, so there the
        // fill is drawn opaque, as the other paths are.
        if (path.gradient.mask != null && !page.pdf.IsPDFA1()) {
            double x0;
            double y0;
            double x1;
            double y1;
            if (SVGGradient.Bounds(path.operations, out x0, out y0, out x1, out y1)) {
                float[] box = new float[] {
                    (float) Math.Floor(x0 + (double) x),
                    (float) Math.Floor((double) page.height - (double) y - y1),
                    (float) Math.Ceiling(x1 + (double) x),
                    (float) Math.Ceiling((double) page.height - (double) y - y0),
                };
                page.Append(page.SoftMaskName(path.gradient.mask, cm + "/Sh1 sh\n", box));
                page.Append(" gs\n");
            }
        }
        AppendPath(page, path.operations, false);
        if (path.evenOdd) {
            page.Append("W*\nn\n");
        } else {
            page.ClipPath();
        }
        page.Append(cm);
        page.Append(page.ShadingName(path.gradient.shading));
        page.Append(" sh\n");
        page.RestoreGraphicsState();
    }

    // Clips what is drawn next to the clip paths, each in turn.
    private void Clip(List<SVGPath> clips, Page page) {
        if (clips == null) {
            return;
        }
        for (int i = outerClips; i < clips.Count; i++) {
            SVGPath clip = clips[i];
            if (clip.parts != null) {
                ClipToText(clip, page);
                continue;
            }
            AppendPath(page, clip.operations, true);
            if (clip.evenOdd) {
                page.Append("W*\nn\n");
            } else {
                page.ClipPath();
            }
        }
    }

    // Clips what is drawn next to the glyphs of the texts of the clip path,
    // their union, as they are in one text object.
    private void ClipToText(SVGPath clip, Page page) {
        page.BeginSVGClipText();
        foreach (SVGPath part in clip.parts) {
            foreach (SVGText.Run run in part.text.runs) {
                if (run.Clips()) {
                    page.AddSVGClipText(run.font, run.fontSize, TextPieces(part.text, run, page));
                }
            }
        }
        page.EndSVGClipText();
    }

    // Returns the text matrix that takes glyphs, whose y goes up, from the user
    // space of the text, where they start at the point, to the page.
    private float[] TextMatrix(double[] m, double px, double py, Page page) {
        return new float[] {
            (float) m[0],
            (float) -m[1],
            (float) -m[2],
            (float) m[3],
            (float) (m[0]*px + m[2]*py + m[4]) + x,
            page.height - ((float) (m[1]*px + m[3]*py + m[5]) + y)};
    }

    // Draws a text: each run with the lines of its text-decoration under and over
    // it.
    private void DrawText(SVGText text, List<SVGPath> clips, Page page) {
        foreach (SVGText.Run run in text.runs) {
            if (SVGText.Text(run).Length == 0 || !(run.fontSize > 0f)) {
                continue;
            }
            DrawLines(text, run, SVGText.UNDERLINE | SVGText.OVERLINE, clips, page);
            DrawRun(text, run, clips, page);
            DrawLines(text, run, SVGText.LINE_THROUGH, clips, page);
        }
    }

    // Draws the text-decoration of the elements around the run that are in
    // another color than it, those of the kinds.
    private void DrawLines(SVGText text, SVGText.Run run, int kinds, List<SVGPath> clips, Page page) {
        if (run.lines == null) {
            return;
        }
        foreach (SVGTextLine line in run.lines) {
            if (line.own || (line.kinds & kinds) == 0 || line.fill == Color.transparent) {
                continue;
            }
            SVGPath path = new SVGPath();
            path.operations = run.LinesOf(line, kinds);
            Transform(text.matrix, path.operations);
            path.fill = line.fill;
            path.fillAlpha = line.alpha;
            path.clips = clips;
            drawPath(path, page);
        }
    }

    // Draws the characters of a run, filled and then stroked, or stroked first
    // when its paint-order says.
    private void DrawRun(SVGText text, SVGText.Run run, List<SVGPath> clips, Page page) {
        double[] m = text.matrix;
        double scale = Math.Sqrt(Math.Abs(m[0]*m[3] - m[1]*m[2]));
        List<SVGTextPiece> pieces = TextPieces(text, run, page);
        // The font size too, which a run that a PDF cannot hold is not
        // drawn for, as a path is not.
        bool writable = ClipsAreWritable(clips, page) && page.CanHold(run.fontSize);
        writable = writable && pieces.Count > 0 && PiecesAreWritable(pieces, page);
        float strokeWidth = (float) (((double) run.strokeWidth)*scale);
        bool fill = run.fill != Color.transparent && run.fillAlpha > 0f;
        bool stroke = run.stroke != Color.transparent && run.strokeAlpha > 0f
                && strokeWidth > 0f && page.CanHold(strokeWidth);
        if (!writable || (!fill && !stroke)) {
            return;
        }
        int fillColor = run.fill;
        float fillAlpha = run.fillAlpha;
        SVGGradientFill fillGradient = null;
        if (fill && run.fillGradient != null) {
            fillGradient = text.Gradient(run.fillGradient, ref fillColor, ref fillAlpha, 0.0, ref drawnPieces);
        }
        int strokeColor = run.stroke;
        float strokeAlpha = run.strokeAlpha;
        SVGGradientFill strokeGradient = null;
        if (stroke && run.strokeGradient != null && !page.pdf.IsPDFA1()) {
            strokeGradient = text.Gradient(run.strokeGradient, ref strokeColor, ref strokeAlpha,
                    StrokeReach(run.strokeWidth, run.miterLimit), ref drawnPieces);
        }
        SVGPatternFill strokePattern = null;
        if (stroke && run.strokePattern != null) {
            if (page.pdf.IsPDFA1()) {
                stroke = MeanOf(run.strokePattern, page, ref strokeColor);
            } else {
                strokePattern = text.Pattern(run.strokePattern);
                stroke = strokePattern != null;
            }
            if (!stroke && !fill) {
                return;
            }
        }
        SVGPatternFill fillPattern = null;
        if (fill && run.fillPattern != null) {
            fillPattern = text.Pattern(run.fillPattern);
            if (fillPattern == null && !stroke) {
                return;
            }
            fill = fillPattern != null;
        }
        bool alpha = !page.pdf.IsPDFA1() && ((fill && fillAlpha < 1f) || (stroke && strokeAlpha < 1f));
        bool lineJoin = stroke && run.lineJoin != JoinStyle.MITER;
        bool miter = stroke && run.lineJoin == JoinStyle.MITER && run.miterLimit != 4f;
        bool state = alpha || lineJoin || miter || clips != null;
        if (state) {
            page.SaveGraphicsState();
            Clip(clips, page);
            if (alpha) {
                GraphicsState gs = new GraphicsState();
                gs.SetAlphaNonStroking(fillAlpha);
                gs.SetAlphaStroking(strokeAlpha);
                page.SetGraphicsState(gs);
            }
            if (lineJoin) {
                page.SetLineJoinStyle(run.lineJoin);
            }
            if (miter) {
                page.Append(run.miterLimit);
                page.Append(" M\n");
            }
        }
        List<PathOp> lines = run.OwnLines();
        Transform(m, lines);
        Action<int> show = delegate(int mode) {
            if (lines.Count > 0 && AreWritable(lines, page)) {
                AppendPath(page, lines, true);
                if (mode == 1) {
                    page.StrokePath();
                } else {
                    page.FillPath();
                }
            }
            page.DrawSVGText(run.font, run.fontSize, pieces, mode);
        };
        for (int pass = 0; pass < 2; pass++) {
            bool strokePass = (pass == 0) == run.strokeFirst;
            if (strokePass && stroke && (strokeGradient != null || strokePattern != null)) {
                if (!fill) {    // Found and read, though not drawn as text
                    page.DrawSVGText(run.font, run.fontSize, pieces, 3);
                }
                StrokeText(delegate(Action paint) {
                    if (strokePattern != null) {
                        PaintPattern(strokePattern, page, false, paint);
                    } else {
                        PaintGradient(strokeGradient, page, false, paint);
                    }
                }, strokeAlpha, page, delegate() {
                    if (lineJoin) {
                        page.SetLineJoinStyle(run.lineJoin);
                    }
                    if (miter) {
                        page.Append(run.miterLimit);
                        page.Append(" M\n");
                    }
                    page.SetPenWidth(strokeWidth);
                    show(1);
                });
            } else if (strokePass && stroke) {
                page.SetPenColor(strokeColor);
                page.SetPenWidth(strokeWidth);
                show(1);
            } else if (!strokePass && fill && fillPattern != null) {
                PaintPattern(fillPattern, page, false, delegate() {
                    show(0);
                });
            } else if (!strokePass && fill && fillGradient != null) {
                PaintGradient(fillGradient, page, false, delegate() {
                    show(0);
                });
            } else if (!strokePass && fill) {
                page.SetBrushColor(fillColor);
                show(0);
            }
        }
        if (state) {
            page.RestoreGraphicsState();
        }
    }

    // Returns true when a path or a run of a text is stroked with miter
    // joins and the limit of SVG unless given. What is in a form is drawn with
    // that limit already, so that of an element with a mask is looked at in
    // PDF/A-1 alone, where it is drawn on the page.
    private bool StrokesMiters(List<SVGPath> paths, Page page) {
        foreach (SVGPath path in paths) {
            if (path.group != null && (page.pdf.IsPDFA1() || path.filter != null) && StrokesMiters(path.group, page)) {
                return true;
            }
            if (path.text != null) {
                foreach (SVGText.Run run in path.text.runs) {
                    if (run.stroke != Color.transparent && run.lineJoin == JoinStyle.MITER && run.miterLimit == 4f) {
                        return true;
                    }
                }
            } else if (path.stroke != Color.transparent && path.lineJoin == JoinStyle.MITER && path.miterLimit == 4f) {
                return true;
            }
        }
        return false;
    }

    // Returns true when something of the image is drawn outside its size,
    // which is cut off then: a point of a path, wider by half its stroke, or
    // the box of a run of a text, from its ascent to its descent.
    private bool Overflows(List<SVGPath> paths, Page page) {
        if (w <= 0f || h <= 0f) {
            return false;
        }
        foreach (SVGPath path in paths) {
            if (path.filter != null || (path.group != null && Overflows(path.group, page))) {
                return true;
            }
            if (path.text != null) {
                double[] m = path.text.matrix;
                foreach (SVGText.Run run in path.text.runs) {
                    if (run.text.Length == 0) {
                        continue;
                    }
                    float stroke = 0f;
                    if (run.stroke != Color.transparent) {
                        stroke = (float) (StrokeReach(run.strokeWidth, run.miterLimit)*LargestScale(m));
                    }
                    foreach (float[] corner in run.Corners(run.fontSize, (float) (0.3f*run.fontSize))) {
                        float[] point = Transform(m, corner[0], corner[1]);
                        if (Outside(point[0], point[1], stroke)) {
                            return true;
                        }
                    }
                }
                continue;
            }
            if (!IsWritable(path, page)) {
                continue;   // Not drawn
            }
            float margin = (path.stroke != Color.transparent) ? ReachOfStroke(path) : 0f;
            foreach (PathOp op in path.operations) {
                if (Outside(op.x, op.y, margin) || (op.cmd == 'C'
                        && (Outside(op.x1, op.y1, margin) || Outside(op.x2, op.y2, margin)))) {
                    return true;
                }
            }
        }
        return false;
    }

    // Returns how far the stroke of the path is outside it, at most.
    private static float ReachOfStroke(SVGPath path) {
        double reach = ((double) path.strokeWidth)/2.0;
        if (path.lineCap == CapStyle.PROJECTING_SQUARE) {
            reach = reach*1.4142135623730951;
        }
        if (path.lineJoin == JoinStyle.MITER && path.operations.Count > 2) {
            reach = SVGBox.Most(reach, StrokeReach(path.strokeWidth, path.miterLimit));
        }
        if (path.pen != null) {
            reach = reach*LargestScale(path.pen);
        }
        return (float) reach;
    }

    // Returns how much longer the matrix makes a line, at most.
    internal static double LargestScale(double[] m) {
        double a = m[0]*m[0] + m[1]*m[1];
        double b = m[2]*m[2] + m[3]*m[3];
        double c = m[0]*m[2] + m[1]*m[3];
        double half = (a - b)/2.0;
        return Math.Sqrt((a + b)*0.5 + Math.Sqrt(half*half + c*c));
    }

    // Returns true for a point that, with the margin around it, half of its
    // stroke, is outside the size of the image by more than a hundredth of a
    // point.
    private bool Outside(float px, float py, float margin) {
        float e = 0.01f - margin;
        return px < -e || py < -e || px > w + e || py > h + e;
    }

    /// <summary>Draws this SVG image on the specified page.</summary>
    public float[] DrawOn(Page page) {
        if (page == null) {
            return new float[] {x + w, y + h};  // Measured, not drawn
        }
        // A linked image is a Figure in the Link its annotation joins
        StructElement link = null;
        if (uri != null || key != null) {
            link = page.BeginLink();
        }
        page.AddBDC(StructElem.FIGURE, language, actualText, altDescription);
        List<SVGPath> paths = ChosenPaths(page.pdf.language);
        if (switches.Count > 0) {   // What is chosen can be other than before
            ForgetFilters();
        }
        PlaceTexts(paths, page);
        PlaceTexts(clipShapes, page);
        PlaceTexts(recoloredTexts, page);
        // A path that sets no dash, cap or join has the ones of SVG, not the
        // caller's, which dashed its lines. Written only when the page has others.
        bool reset = page.strokeDashPattern != "[] 0" || page.lineCapStyle != CapStyle.BUTT
                || page.lineJoinStyle != JoinStyle.MITER;
        if (reset) {
            page.SaveGraphicsState();
            page.SetDefaultStrokeDashPattern();
            page.SetLineCapStyle(CapStyle.BUTT);
            page.SetLineJoinStyle(JoinStyle.MITER);
        }
        // The miter limit, set once: a stroked map has as many paths as a PDF
        // would hold, and the few with another limit set their own.
        bool miter = StrokesMiters(paths, page);
        if (miter) {
            page.SaveGraphicsState();
            page.Append(4f);
            page.Append(" M\n");
        }
        bool clip = Overflows(paths, page);
        if (clip) {
            page.SaveGraphicsState();
            page.ClipRect(x, y, w, h);
        }
        drawnPieces = shadingPieces;
        drawnTiles = new Dictionary<SVGTile, PageForm>();
        filterWork = 0;
        filterExtents = null;
        outerClips = 0;
        reachX = 0f;
        reachY = 0f;
        if (noPixels != page.pdf.IsPDFA1()) {
            ForgetFilters();
            noPixels = page.pdf.IsPDFA1();
        }
        if (filtered == null) {
            filtered = new Dictionary<SVGPath, List<SVGFilterPart>>();
            filterPictures = new Dictionary<String, ImageData>();
        }
        DrawPaths(paths, page);
        if (clip) {
            page.RestoreGraphicsState();
        }
        if (miter) {
            page.RestoreGraphicsState();
        }
        if (reset) {
            page.RestoreGraphicsState();
        }
        page.SetFigureBoundingBox(x, y, w, h);
        page.AddEMC();
        page.EndLink(link);
        if (uri != null || key != null) {
            page.AddAnnotation(Annotation.NewLink(
                    x, y, x + w, y + h,
                    uri, key, language, actualText, altDescription, link));
        }
        return new float[] {x + w, y + h};
    }
}   // End of SVGImage.cs
}   // End of PDFjet.NET namespace
