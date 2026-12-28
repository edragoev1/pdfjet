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
/// Sans for sans-serif, Helvetica, Arial and the like, IBM Plex Serif for
/// serif, Times and the like, Cascadia Mono for monospace, Courier and the
/// like, regular, semibold or bold, upright or italic, as the font-family,
/// font-weight and font-style of the text ask. A linearGradient or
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
/// A clipPath clips with its shapes or, when it has
/// none, with its text elements, in those fonts, by the text rendering mode 7 of
/// a PDF. A text cannot be in one path with other shapes, as a text object holds
/// no path and clip paths do not add up, so the texts of a clipPath that has
/// shapes too are left out, and the glyphs of a text clip by the nonzero rule,
/// whatever its clip-rule. The shapes of a clipPath of several are one path, their
/// union, by the nonzero rule, so a clip-rule of evenodd is drawn only in a
/// clipPath of one shape: clip paths in a PDF only intersect and a path has one
/// rule, so even-odd shapes in one union would have to be cut where they cross,
/// and a soft mask, which PDF/A-1 forbids, is not used for it. A mask
/// fades what its element draws, as one group, by the luminosity or, with a
/// mask-type of alpha, the alpha of what is in it, in its maskUnits and
/// maskContentUnits; PDF/A-1 has no transparency, so there the element is drawn
/// whole. A pattern fills or strokes as a tiling pattern of the PDF, with its
/// units, transform, viewBox and what it takes by href; the stroke of a text is
/// drawn in the mean color of the pattern in PDF/A-1, and tiles of less than a
/// tenth of a point are not drawn. An image element draws the PNG, JPEG or BMP
/// picture that is in the file itself, a data URL in base64: PDFjet does not
/// open the files and addresses an SVG names. A picture with transparency is
/// refused in PDF/A-1, as an Image is. An opacity fades what an element draws as one group too, but for the
/// fill and the stroke of one shape, each faded by itself. A textPath element
/// places the letters of its text along the path its href names, or that of its
/// path attribute, by its startOffset and its side, and those past the ends of
/// the path are not drawn. A filter element draws shadows, blurs and changes of
/// color: its feGaussianBlur, feDropShadow, feOffset, feFlood, feComposite,
/// feMerge, feMorphology, feBlend, feColorMatrix and feComponentTransfer; and so
/// do all the functions of a filter property, such as drop-shadow, blur,
/// grayscale and sepia. A change of color changes the colors of the shapes, the
/// texts and the pictures, and none becomes a picture for it: a JPEG stays in
/// the PDF as it is, drawn through a function, but for a CMYK one, whose colors
/// do not change. An alpha made of the colors, as by luminanceToAlpha, is not
/// drawn. What is blurred is a picture
/// under the element or over it, of 72 to 360 pixels to the inch, and the
/// element itself is drawn as it is without one. The steps of other kinds are
/// left out, an element that would not be drawn without them is drawn as it is,
/// and so is a picture blurred in its own colors. PDF/A-1 has no transparency, so
/// there only the element is drawn. An image with more shadows and blurs than can
/// be drawn in some seconds has coarser ones, and then the PDF is not completed.
/// The mix-blend-mode of an element mixes it with what is under it in the image,
/// not with what is on the page under the image, and up to the element it is in
/// that has an opacity, a clip-path, a mask, a filter, a blend mode or the
/// isolation isolate, as in a browser; plus-lighter, and the blend mode of a
/// tspan, are not drawn, what a filter blurs in its own colors is blurred without
/// blend modes, and PDF/A-1 has none. It
/// throws for a file that nests what it draws more than 48 deep, or that draws
/// more than 4,000,000 path operations again, by use elements, markers, clip
/// paths and masks, or reads more than 20,000,000 characters of attributes again
/// for them, or whose PNG and BMP pictures have more than 50,000,000 pixels.
/// </para>
/// </summary>
public partial class SVGImage : IDrawable {
    float x = 0f;
    float y = 0f;
    float w = 0f;       // SVG width
    float h = 0f;       // SVG height
    String viewBox = null;
    String preserveAspectRatio = null;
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

    // While the file is read: the elements by their ids, the clip paths of
    // the image, and the elements drawn again by a use element or as a
    // marker, which are not drawn inside themselves.
    private Dictionary<String, XMLNode> ids;
    private Dictionary<XMLNode, XMLNode> hrefs;     // What the hrefs of the gradients and the patterns name
    private List<SVGPath> clipShapes = new List<SVGPath>();
    private HashSet<XMLNode> reusing;
    private bool blended = false;       // Something in the element being read is blended with what is outside it
    private HashSet<XMLNode> drawing;   // The element being drawn and those it is in
    private long reused = 0;
    private long counted = 0;
    private long attributeText = 0;     // The characters of attributes counted by MAX_ATTRIBUTE_TEXT
    private String[] useSize = null;    // The width and the height of the use element of the element drawn next
    private double[] marker = null;     // The viewport of the marker drawn next, in its user space
    private bool clipping = false;      // A text of a clip path is read, for each element it clips
    private Dictionary<XMLNode, Switch> switchOf;
    private Dictionary<XMLNode, Switch> testOf;
    private List<Switch> switches = new List<Switch>();
    private int shadingPieces = 0;      // The pieces of the shadings of its gradients, MAX_IMAGE_PIECES at most
    private int drawnPieces = 0;        // The same, with those of its texts, as it is drawn
    // What its patterns draw, whose paths are among the clip paths, and by what
    // they depend on while the file is read
    private List<SVGTile> tiles = new List<SVGTile>();
    private Dictionary<SVGTile.Key, SVGTile> tilesByKey;
    private Dictionary<SVGTile, PageForm> drawnTiles;   // Those drawn since DrawOn
    // What the filters draw, once it is drawn, the pictures of them, and what
    // SVGRaster.MAX_WORK limits
    internal Dictionary<SVGPath, List<SVGFilterPart>> filtered = null;   // Internal for the tests
    private Dictionary<String, ImageData> filterPictures = null;
    internal long filterWork = 0;
    private bool inTile = false;        // A tile is being drawn, which can be outside the image
    private Dictionary<String, ImageData> pictures;     // By their href, null for one that is not drawn
    private long pixels = 0;            // Those SVGPicture.MAX_PIXELS limits
    private Dictionary<XMLNode, ImageData> pictureOf;   // The pictures by their elements
    private Dictionary<String, SVGFilter> filters;      // By their ids, null for one that is not drawn
    private Dictionary<SVGFilter.FunctionsKey, SVGFilter> functions;    // The filters of the filter properties
    private Dictionary<SVGTextCurve.Key, SVGCurve> curves;  // The paths of the textPath elements, null for none
    private int tspans = 0;             // How deep the tspan is whose pattern is read
    // The elements drawn again, by use elements and as markers, at most: a
    // use of a group of uses, and so on, draws ten to the power of the
    // number of groups, as an XML of entities in entities does.
    internal const long MAX_REUSED = 1000000;
    // The path operations drawn again, by use elements and as markers, and
    // written for the clip paths of what is drawn, at most: a use of a path of N
    // operations was N operations for each element counted by the limit above,
    // 506 MB for a file of 200 KB, and a clip path of N operations is read for
    // every element it clips and written for every path in it, 800 MB of page
    // for 320 KB (review of 30 October 2026). The operations of a file drawn
    // once are not counted: they grow with the file.
    internal const long MAX_OPERATIONS = 4000000;
    // The characters of attributes read again, at most: those of the elements
    // drawn again, by use elements and as markers, and of the clipPath
    // elements, their shapes and the tspans of their texts, read for each
    // element they clip. Each reading sets the properties, classes, styles and
    // transforms again: a use of an element of N attributes cost N for each
    // element counted by MAX_REUSED, and no operation, 24 s for 249 KB (review
    // of 16 November 2026). An attribute counts as it is written, its name, its
    // value, the = and the quotes, and a space; the limit is the most a file
    // holds. The attributes of a file read once are not counted: they grow
    // with the file.
    // Path data, the d of a path and the points of a polyline or a polygon,
    // counts a quarter of its characters, about 4 for each operation
    // MAX_OPERATIONS counts: counted whole, a path of 1,000 operations used
    // 1,700 times, 73 KB drawn in 2 s, was refused, and a quarter still
    // refuses path data padded with spaces or long numbers, few operations and
    // many characters, at 80,000,000 characters read again (review of 16
    // November 2026).
    internal const long MAX_ATTRIBUTE_TEXT = 20000000;
    // How deep the elements being drawn may nest, by groups, use elements and
    // markers, a state on the stack for each: a chain of use elements is flat in
    // the file, so the limit of the XML parser does not see it, and each level
    // is a call. The number is the same in the four ports and leaves every one
    // of them room on a stack of 512 KB, where a level takes 7.8 KB of a debug
    // build of Swift (review of 30 October 2026).
    internal const int MAX_DEPTH = 48;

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

    // The elements whose content is not drawn where it is, but used by other
    // elements, which PDFjet does not draw.
    private static readonly HashSet<String> TEMPLATES = new HashSet<String> {
        "defs", "clipPath", "mask", "pattern", "symbol",
        "marker", "linearGradient", "radialGradient",
    };

    private void Read(Stream stream) {
        paths = new List<SVGPath>();
        XMLNode document;
        try {
            document = XMLParser.ParseSkippingDoctype(stream);
        } catch (XMLException e) {
            throw new InvalidDataException("parsing SVG: " + e.Message, e);
        }
        SVGStyleSheet rules = new SVGStyleSheet(document);
        ids = new Dictionary<String, XMLNode>();
        hrefs = new Dictionary<XMLNode, XMLNode>();
        reusing = new HashSet<XMLNode>();
        drawing = new HashSet<XMLNode>();
        switchOf = new Dictionary<XMLNode, Switch>();
        testOf = new Dictionary<XMLNode, Switch>();
        tilesByKey = new Dictionary<SVGTile.Key, SVGTile>();
        pictures = new Dictionary<String, ImageData>();
        pictureOf = new Dictionary<XMLNode, ImageData>();
        filters = new Dictionary<String, SVGFilter>();
        functions = new Dictionary<SVGFilter.FunctionsKey, SVGFilter>();
        curves = new Dictionary<SVGTextCurve.Key, SVGCurve>();
        // The first element of an id, in the order of the document, is the
        // one it names, as getElementById finds it: an element in a group
        // before another of its id, not the one less deep. A stack, not
        // recursion.
        List<XMLNode> elements = new List<XMLNode>();
        elements.Add(document);
        while (elements.Count > 0) {
            XMLNode element = elements[elements.Count - 1];
            elements.RemoveAt(elements.Count - 1);
            String id = element.GetAttribute("id");
            if (id != null && !ids.ContainsKey(id)) {
                ids[id] = element;
            }
            if (element.GetLocalName().Equals("style")) {
                rules.Add(SVGRule.ParseStyleSheet(element.GetText()));
            }
            List<XMLNode> children = element.GetChildren();
            for (int i = children.Count - 1; i >= 0; i--) {
                elements.Add(children[i]);
            }
        }
        SVGState svg = new SVGState();
        svg.paints = GradientColors(rules);
        svg.gradients = ReadGradients(rules);
        svg.patterns = ReadPatterns();
        List<SVGState> stack = new List<SVGState>();
        stack.Add(svg);
        bool root = true;
        Draw(document, stack, rules, ref root, false);
        if (blended) {      // With what is in the image, not with the page under it
            Isolate(0);
        }
        ProcessPaths(paths);
        ids = null;
        hrefs = null;
        reusing = null;
        drawing = null;
        tilesByKey = null;
        pictures = null;
        pictureOf = null;
        filters = null;
        functions = null;
        curves = null;
    }

    // Returns the element that the href of a gradient or a pattern names, or null
    // for none, found once however many of them it is in the hrefs of: an href
    // can be megabytes, which were copied for each.
    private XMLNode HrefElement(XMLNode node) {
        XMLNode element;
        if (!hrefs.TryGetValue(node, out element)) {
            element = ElementOf(Href(node));
            hrefs[node] = element;
        }
        return element;
    }

    // Returns the element of the id, or null for none.
    private XMLNode ElementOf(String id) {
        XMLNode element;
        return (id != null && ids.TryGetValue(id, out element)) ? element : null;
    }

    // Returns the colors the gradients are drawn in, by their ids: the mean
    // of the colors of their stops, or of the stops of the gradient they name
    // with href when they have none. A gradient without stops is none, and
    // is left out.
    private Dictionary<String, int> GradientColors(SVGStyleSheet rules) {
        Dictionary<String, int> colors = new Dictionary<String, int>();
        Dictionary<XMLNode, Stops> read = new Dictionary<XMLNode, Stops>();
        foreach (KeyValuePair<String, XMLNode> entry in ids) {
            XMLNode gradient = entry.Value;
            // Up to ten gradients along the hrefs, which may go round in a circle.
            for (int i = 0; i < 10 && gradient != null && IsGradient(gradient); i++) {
                Stops stops;
                if (!read.TryGetValue(gradient, out stops)) {
                    stops = GradientStops(gradient, rules);
                    read[gradient] = stops;
                }
                if (stops.found) {
                    colors[entry.Key] = stops.color;
                    break;
                }
                gradient = stops.next;
            }
        }
        return colors;
    }

    // What a gradient itself says of its color: the mean of its stops, if it
    // has any, and the gradient its href names.
    private class Stops {
        internal int color = 0;
        internal bool found = false;
        internal XMLNode next = null;
    }

    // Reads the gradient, once however many gradients name it: N gradients
    // that name one of N stops were N x N stops read, 50 s for 3.4 MB (review
    // of 30 October 2026).
    private Stops GradientStops(XMLNode gradient, SVGStyleSheet rules) {
        long r = 0;
        long g = 0;
        long b = 0;
        int count = 0;
        foreach (XMLNode stop in gradient.GetChildren()) {
            if (!stop.GetLocalName().Equals("stop")) {
                continue;
            }
            SVGState state = new SVGState();
            state.fill = Color.black;   // stop-color is black unless given
            String color = stop.GetAttribute("stop-color");
            if (color != null) {
                state.SetProperty("fill", color);
            }
            foreach (String[] declaration in StopDeclarations(stop, rules)) {
                if (declaration[0].Equals("stop-color")) {
                    state.SetProperty("fill", declaration[1]);
                }
            }
            int c = (state.fill == Color.transparent) ? Color.black : state.fill;
            r += (c >> 16) & 0xFF;
            g += (c >> 8) & 0xFF;
            b += c & 0xFF;
            count++;
        }
        Stops stops = new Stops();
        if (count > 0) {
            stops.color = (int) ((r + count/2)/count << 16 | (g + count/2)/count << 8 | (b + count/2)/count);
            stops.found = true;
        }
        stops.next = ElementOf(Href(gradient));
        return stops;
    }

    // Reads the gradients of the file, by their ids: each with the attributes
    // and the stops it inherits by href from the gradients it names, up to ten
    // of them, which may go round in a circle. A gradient without stops is
    // none, and is left out, as GradientColors leaves it out.
    private Dictionary<String, SVGGradient> ReadGradients(SVGStyleSheet rules) {
        Dictionary<String, SVGGradient> gradients = new Dictionary<String, SVGGradient>();
        Dictionary<XMLNode, List<SVGStop>> stopsOf = new Dictionary<XMLNode, List<SVGStop>>();
        Dictionary<XMLNode, double[]> transforms = new Dictionary<XMLNode, double[]>();
        foreach (KeyValuePair<String, XMLNode> entry in ids) {
            XMLNode node = entry.Value;
            if (!IsGradient(node)) {
                continue;
            }
            SVGGradient g = new SVGGradient();
            g.radial = node.GetLocalName().Equals("radialGradient");
            String[] names = g.radial
                    ? new String[] {"cx", "cy", "r", "fx", "fy", "fr"} : new String[] {"x1", "y1", "x2", "y2"};
            g.transform = SVGState.IDENTITY;
            String units = "";
            String spread = "";
            bool haveUnits = false;
            bool haveTransform = false;
            bool haveSpread = false;
            bool haveStops = false;
            XMLNode chain = node;
            for (int i = 0; i < 10 && chain != null && IsGradient(chain); i++) {
                foreach (String name in names) {
                    String value = chain.GetAttribute(name);
                    if (!g.geometry.ContainsKey(name) && value != null) {
                        g.geometry[name] = Short(value);
                    }
                }
                String attribute = chain.GetAttribute("gradientUnits");
                if (attribute != null && !haveUnits) {
                    units = Short(attribute);
                    haveUnits = true;
                }
                attribute = chain.GetAttribute("gradientTransform");
                if (attribute != null && !haveTransform) {
                    g.transform = TransformOf(transforms, chain, attribute);
                    haveTransform = true;
                }
                attribute = chain.GetAttribute("spreadMethod");
                if (attribute != null && !haveSpread) {
                    spread = Short(attribute);
                    haveSpread = true;
                }
                if (!haveStops) {
                    List<SVGStop> stops;
                    if (!stopsOf.TryGetValue(chain, out stops)) {
                        stops = ReadStops(chain, rules);
                        stopsOf[chain] = stops;
                    }
                    if (stops.Count > 0) {
                        g.stops = stops;
                        haveStops = true;
                    }
                }
                chain = HrefElement(chain);
            }
            if (!haveStops) {
                continue;
            }
            g.userSpace = SVGState.Trim(units).Equals("userSpaceOnUse");
            String method = SVGState.Trim(spread);
            if (method.Equals("reflect")) {
                g.spread = SVGGradient.SPREAD_REFLECT;
            } else if (method.Equals("repeat")) {
                g.spread = SVGGradient.SPREAD_REPEAT;
            }
            gradients[entry.Key] = g;
        }
        return gradients;
    }

    // Reads the stops of a gradient element itself, at most
    // SVGGradient.MAX_STOPS: an offset is a number or a percentage, kept from 0
    // to 1 and never before the offset of the stop before it; a stop-color is
    // black and a stop-opacity 1 unless given, as attributes, in rules for it or
    // in its style.
    private static List<SVGStop> ReadStops(XMLNode gradient, SVGStyleSheet rules) {
        List<SVGStop> stops = new List<SVGStop>();
        double previous = 0.0;
        foreach (XMLNode node in gradient.GetChildren()) {
            if (!node.GetLocalName().Equals("stop") || stops.Count == SVGGradient.MAX_STOPS) {
                continue;
            }
            String offset = Attribute(node, "offset");
            String stopColor = Attribute(node, "stop-color");
            String stopOpacity = Attribute(node, "stop-opacity");
            foreach (String[] declaration in StopDeclarations(node, rules)) {
                if (declaration[0].Equals("stop-color")) {
                    stopColor = declaration[1];
                } else if (declaration[0].Equals("stop-opacity")) {
                    stopOpacity = declaration[1];
                }
            }
            SVGStop stop = new SVGStop();
            stop.offset = Math.Max(previous, Math.Min(1.0, Math.Max(0.0, SVGGradient.Fraction(offset, 0.0))));
            previous = stop.offset;
            if (stopColor.Length > 0) {
                int c;
                float alpha;
                bool ok = SVGState.ParseColor("stop-color", SVGState.Trim(stopColor), out c, out alpha);
                if (ok && c != Color.transparent) {
                    stop.color = c;
                    stop.opacity = (double) alpha;
                } else if (ok) {
                    stop.opacity = 0.0;
                }
            }
            if (stopOpacity.Length > 0) {
                stop.opacity = stop.opacity * Math.Min(1.0, Math.Max(0.0, SVGGradient.Fraction(stopOpacity, 1.0)));
            }
            stops.Add(stop);
        }
        return stops;
    }

    // Returns the declarations for a stop: those of the rules for it, and then
    // those of its style.
    private static List<String[]> StopDeclarations(XMLNode stop, SVGStyleSheet rules) {
        List<String[]> style = SVGRule.ParseDeclarations(Attribute(stop, "style"));
        List<SVGRule> ofStop = rules.ForElement(stop);
        if (ofStop.Count == 0) {
            return style;
        }
        List<String[]> declarations = new List<String[]>();
        foreach (SVGRule rule in ofStop) {
            declarations.AddRange(rule.declarations);
        }
        declarations.AddRange(style);
        return declarations;
    }

    private static bool IsGradient(XMLNode node) {
        String name = node.GetLocalName();
        return name.Equals("linearGradient") || name.Equals("radialGradient");
    }

    // Returns the attribute of the element, or an empty value.
    private static String Attribute(XMLNode node, String name) {
        String value = node.GetAttribute(name);
        return (value == null) ? "" : value;
    }

    // Returns the id that the href of an element names, #id, or null.
    private static String Href(XMLNode node) {
        String href = HrefValue(node);
        return (href.Length > 1 && href[0] == '#') ? href.Substring(1) : null;
    }

    // Returns the href of an element, with or without the xlink prefix, or "".
    private static String HrefValue(XMLNode node) {
        String href = null;
        foreach (KeyValuePair<String, String> attribute in node.GetAttributes()) {
            String name = attribute.Key;
            if (name.Equals("href") || (href == null && name.EndsWith(":href", StringComparison.Ordinal))) {
                href = attribute.Value;
            }
        }
        return (href == null) ? "" : SVGState.Trim(href);
    }

    // Counts an element drawn again, and throws when there are too many.
    private void CountReused() {
        if (++reused > MAX_REUSED) {
            throw new ArgumentException(
                    "The SVG draws more than " + MAX_REUSED + " elements again, with use elements or markers.");
        }
    }

    // Counts operations drawn again or written again, and throws when there
    // are too many.
    private void CountOperations(long count) {
        counted += count;
        if (counted > MAX_OPERATIONS) {
            throw new ArgumentException("The SVG draws more than " + MAX_OPERATIONS
                    + " path operations again, with use elements, markers, clip paths or masks.");
        }
    }

    // Counts the characters of the attributes of an element read again, and
    // throws when there are too many.
    private void CountAttributes(XMLNode node) {
        foreach (KeyValuePair<String, String> attribute in node.GetAttributes()) {
            if (attribute.Key == "d" || attribute.Key == "points") {
                // Path data: a quarter of its characters
                attributeText += Util.CodePointCount(attribute.Value) / 4;
                continue;
            }
            if (node.GetLocalName().Equals("image") && attribute.Key.EndsWith("href", StringComparison.Ordinal)) {
                continue;   // The data of a picture, which is read once
            }
            attributeText += 4 + Util.CodePointCount(attribute.Key) + Util.CodePointCount(attribute.Value);
        }
        if (attributeText > MAX_ATTRIBUTE_TEXT) {
            throw new ArgumentException("The SVG reads more than " + MAX_ATTRIBUTE_TEXT
                    + " characters of attributes again, with use elements, markers, clip paths or masks.");
        }
    }

    // Returns the operations written for the clip paths of one path, and of
    // a run of a text.
    private static int ClipOperations(List<SVGPath> clips) {
        int count = 0;
        if (clips != null) {
            foreach (SVGPath clip in clips) {
                count += clip.operations.Count + clip.glyphs;
            }
        }
        return count;
    }

    // The error of elements nested too deep.
    private static ArgumentException DepthError() {
        return new ArgumentException(
                "The SVG nests elements, use elements and markers more than " + MAX_DEPTH + " deep.");
    }

    // Draws the element, then the ones in it, in the order of the document. An
    // element that is used, by a use element or as a marker, is drawn even where
    // it is a template, as a symbol or a marker is.
    private void Draw(XMLNode node, List<SVGState> stack, SVGStyleSheet rules, ref bool root, bool used) {
        int before = paths.Count;
        bool outer = blended;
        blended = false;
        SVGCompositing own = new SVGCompositing();
        SVGState masked = DrawElement(node, stack, rules, ref root, used, own);
        if (masked != null && masked.filter != null && paths.Count > before) {
            AddFilter(masked, rules, before);
        }
        if (masked != null && masked.mask != null && paths.Count > before) {
            Mask(masked, stack, rules, ref root, before);
        }
        if (own.isolates && blended) {
            Isolate(before);
            blended = false;
        }
        if (own.opacity != 1f) {
            Fade(own.opacity, before);
        }
        if (own.blend != null && Blend(own.blend.Value, before)) {
            blended = true;
        }
        blended = blended || outer;
    }

    // Fades what an element drew, the paths since before, by its opacity: more
    // than one as one group, so that shapes that overlap fade as one, and one by
    // its own. A shape with a fill and a stroke is one here, and its stroke shows
    // half of the fill under it: a group for each would make a chart of
    // thousands of circles several times larger.
    private void Fade(float opacity, int before) {
        SVGPath last;
        if (PaintedSince(before, out last) > 1) {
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
                foreach (SVGText.Run run in path.text.runs) {
                    run.fillAlpha = (float) (run.fillAlpha * opacity);
                    run.strokeAlpha = (float) (run.strokeAlpha * opacity);
                }
            }
        }
    }

    // Returns the path of an element that is drawn as one group.
    private static SVGPath NewGroup(List<SVGPath> group) {
        SVGPath path = new SVGPath();
        path.operations = new List<PathOp>();
        path.group = group;
        return path;
    }

    // Draws the element for Draw, and returns its state when it has a mask or
    // a filter, or null, and sets own to how what it draws is composited.
    private SVGState DrawElement(XMLNode node, List<SVGState> stack, SVGStyleSheet rules, ref bool root,
            bool used, SVGCompositing own) {
        if (stack.Count + tspans > MAX_DEPTH) {
            throw DepthError();
        }
        drawing.Add(node);
        String name = node.GetLocalName();
        if (reusing.Count > 0) {
            CountReused();
            CountAttributes(node);
        }
        // The attributes of no namespace, in the order of the element:
        // xlink:href, xml:space and the namespaces' own declarations,
        // xmlns:..., are not read.
        Dictionary<String, String> attributes = new Dictionary<String, String>();
        List<String> order = new List<String>();
        foreach (KeyValuePair<String, String> attribute in node.GetAttributes()) {
            if (attribute.Key.IndexOf(':') == -1) {
                attributes[attribute.Key] = attribute.Value;
                order.Add(attribute.Key);
            }
        }
        SVGState state = ElementState(stack[stack.Count - 1], rules, node, attributes, order);
        if (TEMPLATES.Contains(name) && !used) {
            state.hidden = true;
        }
        state.choices = WithLanguage(node, state.choices);
        own.opacity = state.opacity;
        own.isolates = state.opacity != 1f || state.clipPath != null || state.mask != null || state.filter != null
                || state.isolation == "isolate";
        if (!name.Equals("marker")) {   // It is not blended, as in a browser
            own.blend = SVGBlend.ModeOf(state.blend);
            own.isolates = own.isolates || own.blend != null;
        }
        state.opacity = 1f;
        if (state.clipPath != null && !state.hidden) {
            Clip(state, rules, stack.Count + tspans);
        }
        SVGState masked = (state.mask != null || state.filter != null) ? state.Copy() : null;
        String[] size = useSize;
        useSize = null;
        double[] viewport = marker;
        marker = null;
        if (name.Equals("svg") && root) {
            root = false;
            this.w = ParseLength(Attribute(attributes, "width"));
            this.h = ParseLength(Attribute(attributes, "height"));
            // viewbox in lower case when there is no viewBox, as an
            // HTML page's parser reads an inline svg, whose files keep it
            if (!attributes.TryGetValue("viewBox", out this.viewBox)) {
                attributes.TryGetValue("viewbox", out this.viewBox);
            }
            attributes.TryGetValue("preserveAspectRatio", out this.preserveAspectRatio);
            this.inUnits = (this.viewBox == null || this.viewBox.Equals("")) && this.w > 0f && this.h > 0f
                    && (HasUnit(Attribute(attributes, "width")) || HasUnit(Attribute(attributes, "height")));
            List<double> box = SVGState.ParseNumbers(this.viewBox ?? "");
            state.viewport = (box != null && box.Count == 4)
                    ? new double[] {box[2], box[3]} : new double[] {this.w, this.h};
            if (this.inUnits) {
                state.viewport = new double[] {this.w/PIXEL, this.h/PIXEL};
            }
        } else if (name.Equals("svg") || (name.Equals("symbol") && used)) {
            EnterViewport(state, attributes, size);
        } else if (viewport != null) {
            if (state.overflow == null) {
                state.overflow = "hidden";
            }
            if (!state.hidden && state.ClipsOverflow()) {
                ClipToViewport(state, viewport[0], viewport[1], viewport[2], viewport[3]);
            }
        }
        stack.Add(state);

        if (name.Equals("text")) {
            if (!state.hidden) {
                AddText(node, rules, state, attributes, stack);
            }
            stack.RemoveAt(stack.Count - 1);
            drawing.Remove(node);
            return masked;
        }
        if (name.Equals("use")) {
            XMLNode target = ElementOf(Href(node));
            // A use of an element being drawn, one the use is in, is a
            // circular reference, which SVG 1.1 section 5.6 makes an error,
            // and is not drawn.
            if (target != null && !state.hidden && !reusing.Contains(target) && !drawing.Contains(target)) {
                // The element is drawn as a child of the use element, moved
                // by its x and y.
                SVGState parent = state.Copy();
                parent.matrix = SVGState.Multiply(state.matrix, new double[] {
                    1.0, 0.0, 0.0, 1.0, Number(attributes, "x"), Number(attributes, "y")});
                stack.Add(parent);
                reusing.Add(target);
                useSize = new String[] {Attribute(attributes, "width"), Attribute(attributes, "height")};
                Draw(target, stack, rules, ref root, true);
                reusing.Remove(target);
                stack.RemoveAt(stack.Count - 1);
            }
            stack.RemoveAt(stack.Count - 1);
            drawing.Remove(node);
            return masked;
        }
        List<PathOp> operations = ShapeOperations(name, attributes);
        int count = (reusing.Count > 0) ? operations.Count : 0;
        if (!state.hidden && operations.Count > 0) {
            count += ClipOperations(state.clips) + ((state.dashArray != null) ? state.dashArray.Length : 0);
        }
        CountOperations(count);
        if (name.Equals("line")) {
            state = state.Copy();
            state.fill = Color.transparent;     // A line has no inside to fill
            state.fillCurrent = false;
            state.fillPattern = null;
        }
        List<double[]> vertices = null;
        if (!state.hidden && !state.invisible && operations.Count > 0
                && (state.markerStart != null || state.markerMid != null || state.markerEnd != null)
                && (name.Equals("path") || name.Equals("line") || name.Equals("polyline") || name.Equals("polygon"))) {
            vertices = Vertices(operations);    // Before AddPath moves the points
        }
        if (name.Equals("image")) {
            AddPicture(state, attributes, node);
        }
        AddPath(state, operations, stack, rules);
        if (vertices != null) {
            DrawMarkers(state, vertices, rules, stack, ref root);
        }

        if (name.Equals("switch")) {
            DrawSwitch(node, stack, rules, ref root);
        } else {
            foreach (XMLNode child in node.GetChildren()) {
                Draw(child, stack, rules, ref root, false);
            }
        }
        stack.RemoveAt(stack.Count - 1);
        drawing.Remove(node);
        return masked;
    }

    // Returns the value of the attribute, and "" for one the element does not have.
    private static String Attribute(Dictionary<String, String> attributes, String name) {
        String value;
        return attributes.TryGetValue(name, out value) ? value : "";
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
    private static List<String> Languages(String value) {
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

    // Returns the choices of an element with the test of its systemLanguage, by
    // the rule of a switch. It is the same test each time the element is drawn,
    // so the number of them is that of the file.
    private List<Choice> WithLanguage(XMLNode node, List<Choice> choices) {
        String value = node.GetAttribute("systemLanguage");
        if (value == null) {
            return choices;
        }
        Switch test;
        if (!testOf.TryGetValue(node, out test)) {
            test = new Switch(Languages(value));
            testOf[node] = test;
            switches.Add(test);
        }
        return WithChoice(choices, new Choice(test, 0));
    }

    // Returns the choices with one more, in a new list, as a state never changes
    // them in place.
    private static List<Choice> WithChoice(List<Choice> choices, Choice choice) {
        List<Choice> with = (choices == null) ? new List<Choice>() : new List<Choice>(choices);
        with.Add(choice);
        return with;
    }

    // Reads the children of the switch that may be drawn. A switch that is drawn
    // again by a use element is the same switch, so the number of switches is
    // that of the file.
    private void DrawSwitch(XMLNode node, List<SVGState> stack, SVGStyleSheet rules, ref bool root) {
        Switch choice;
        if (!switchOf.TryGetValue(node, out choice)) {
            choice = new Switch(node);
            switchOf[node] = choice;
            switches.Add(choice);
        }
        SVGState state = stack[stack.Count - 1];
        List<Choice> choices = state.choices;
        for (int i = 0; i < choice.children.Count; i++) {
            state.choices = WithChoice(choices, new Choice(choice, i));
            Draw(choice.children[i], stack, rules, ref root, false);
        }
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

    // Returns the state of an element whose parent has the given one: its
    // presentation attributes, in their order, then the rules of the style
    // sheet for it, the least specific first, then its style attribute, and its
    // transform.
    private static SVGState ElementState(SVGState parent, SVGStyleSheet rules, XMLNode node,
            Dictionary<String, String> attributes, List<String> order) {
        SVGState state = parent.Copy();
        state.parentFontSize = parent.fontSize;
        state.parentFontWeight = parent.fontWeight;
        state.ownOpacity = 1f;
        state.clipPath = null;
        state.mask = null;
        state.filter = null;
        state.maskAlpha = false;
        state.overflow = null;
        state.blend = null;
        state.isolation = null;
        foreach (String name in order) {
            if (name.Equals("mix-blend-mode") || name.Equals("isolation")) {
                continue;   // Properties of CSS, which are no attributes
            }
            state.SetProperty(name, attributes[name]);
        }
        foreach (SVGRule rule in rules.ForElement(node)) {
            foreach (String[] declaration in rule.declarations) {
                state.SetProperty(declaration[0], declaration[1]);
            }
        }
        foreach (String[] declaration in SVGRule.ParseDeclarations(Attribute(attributes, "style"))) {
            state.SetProperty(declaration[0], declaration[1]);
        }
        if (state.overflow == "inherit") {
            // What an element has unless given
            state.overflow = (parent.overflow != null) ? parent.overflow : "visible";
        }
        if (state.blend == "inherit") {
            state.blend = parent.blend;
        }
        if (state.isolation == "inherit") {
            state.isolation = parent.isolation;
        }
        state.opacity *= state.ownOpacity;
        String transform;
        if (attributes.TryGetValue("transform", out transform)) {
            double[] matrix = SVGState.ParseTransform(transform);
            if (matrix != null) {
                state.matrix = SVGState.Multiply(parent.matrix, matrix);
            }
        }
        return state;
    }

    // How far the control points of the cubic curve that draws a quarter of a
    // circle are from its ends, for a radius of 1.
    private const double KAPPA = 0.5522847498307936;

    // Builds the PDF path operations of a shape.
    internal class Builder {
        internal List<PathOp> operations = new List<PathOp>();
        private double x0 = 0.0;    // The start of the subpath
        private double y0 = 0.0;

        internal void MoveTo(double x, double y) {
            x0 = x;
            y0 = y;
            operations.Add(new PathOp('M', (float) x, (float) y));
        }

        internal void LineTo(double x, double y) {
            operations.Add(new PathOp('L', (float) x, (float) y));
        }

        internal void CurveTo(double x1, double y1, double x2, double y2, double x, double y) {
            operations.Add(new PathOp('C').SetCubicPoints(
                    (float) x1, (float) y1, (float) x2, (float) y2, (float) x, (float) y));
        }

        internal void ClosePath() {
            operations.Add(new PathOp('Z', (float) x0, (float) y0));
        }

        // Adds the ellipse as four cubic curves, from its right end.
        internal void Ellipse(double cx, double cy, double rx, double ry) {
            double kx = KAPPA * rx;
            double ky = KAPPA * ry;
            MoveTo(cx + rx, cy);
            CurveTo(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry);
            CurveTo(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy);
            CurveTo(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry);
            CurveTo(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy);
            ClosePath();
        }
    }

    // Returns the PDF path operations of an element that draws a path or a
    // basic shape, in its user space, and none for another element or a shape
    // of no size. Throws for path data that is not numbers.
    private static List<PathOp> ShapeOperations(String name, Dictionary<String, String> attributes) {
        Builder b = new Builder();
        if (name.Equals("path")) {
            List<PathOp> operations = SVG.ToPDF(SVG.GetOperations(Attribute(attributes, "d")));
            // Path data starts with a moveto; data that does not is in error
            // from its start, and SVG 1.1 section 8.3.2 draws it up to there.
            if (operations.Count > 0 && operations[0].cmd != 'M') {
                return new List<PathOp>();
            }
            return operations;
        } else if (name.Equals("rect")) {
            double x = Number(attributes, "x");
            double y = Number(attributes, "y");
            double w = Number(attributes, "width");
            double h = Number(attributes, "height");
            if (w <= 0.0 || h <= 0.0) {
                return b.operations;
            }
            // A radius that is not given is the other one, and neither is more
            // than half the side.
            double rx;
            double ry;
            bool rxSet = Radius(Attribute(attributes, "rx"), out rx);
            bool rySet = Radius(Attribute(attributes, "ry"), out ry);
            if (!rxSet) {
                rx = ry;
            }
            if (!rySet) {
                ry = rx;
            }
            rx = Math.Min(rx, w/2.0);
            ry = Math.Min(ry, h/2.0);
            if (rx <= 0.0 || ry <= 0.0) {
                b.MoveTo(x, y);
                b.LineTo(x + w, y);
                b.LineTo(x + w, y + h);
                b.LineTo(x, y + h);
                b.ClosePath();
                return b.operations;
            }
            double kx = KAPPA * rx;
            double ky = KAPPA * ry;
            b.MoveTo(x + rx, y);
            b.LineTo(x + w - rx, y);
            b.CurveTo(x + w - rx + kx, y, x + w, y + ry - ky, x + w, y + ry);
            b.LineTo(x + w, y + h - ry);
            b.CurveTo(x + w, y + h - ry + ky, x + w - rx + kx, y + h, x + w - rx, y + h);
            b.LineTo(x + rx, y + h);
            b.CurveTo(x + rx - kx, y + h, x, y + h - ry + ky, x, y + h - ry);
            b.LineTo(x, y + ry);
            b.CurveTo(x, y + ry - ky, x + rx - kx, y, x + rx, y);
            b.ClosePath();
        } else if (name.Equals("circle")) {
            double r = Number(attributes, "r");
            if (r <= 0.0) {
                return b.operations;
            }
            b.Ellipse(Number(attributes, "cx"), Number(attributes, "cy"), r, r);
        } else if (name.Equals("ellipse")) {
            double rx = Number(attributes, "rx");
            double ry = Number(attributes, "ry");
            if (rx <= 0.0 || ry <= 0.0) {
                return b.operations;
            }
            b.Ellipse(Number(attributes, "cx"), Number(attributes, "cy"), rx, ry);
        } else if (name.Equals("line")) {
            b.MoveTo(Number(attributes, "x1"), Number(attributes, "y1"));
            b.LineTo(Number(attributes, "x2"), Number(attributes, "y2"));
        } else if (name.Equals("polyline") || name.Equals("polygon")) {
            List<double> points = SVGState.ParseNumbers(Attribute(attributes, "points"));
            if (points == null || points.Count < 4) {
                return b.operations;    // Drawn as far as it can be read, which is not a line
            }
            b.MoveTo(points[0], points[1]);
            for (int i = 2; i + 1 < points.Count; i += 2) {
                b.LineTo(points[i], points[i + 1]);
            }
            if (name.Equals("polygon")) {
                b.ClosePath();
            }
        }
        return b.operations;
    }

    // Returns the coordinate or the size of a shape in the attribute.
    private static double Number(Dictionary<String, String> attributes, String name) {
        return SVGState.ParseCoordinate(Attribute(attributes, name));
    }

    // Reads the rx or the ry of a rectangle; returns false when it is not
    // given, is auto or is not a length of zero or more.
    private static bool Radius(String value, out double radius) {
        radius = 0.0;
        value = value.Trim();
        if (value.Equals("") || value.Equals("auto")) {
            return false;
        }
        float length;
        if (!SVGState.ParseLength(value, out length) || length < 0f || value.EndsWith("%", StringComparison.Ordinal)) {
            return false;
        }
        radius = (double) length;
        return true;
    }

    // Adds the operations of a path or a shape to the image, in the space of
    // the svg element, with what the state draws them with, unless they draw
    // nothing: a shape in <defs> or of no size, or with neither a fill nor a
    // stroke.
    private void AddPath(SVGState state, List<PathOp> operations, List<SVGState> stack, SVGStyleSheet rules) {
        double[] m = state.matrix;
        double det = m[0]*m[3] - m[1]*m[2];
        if (state.hidden || state.invisible || operations.Count == 0 || det == 0.0) {
            return;
        }
        SVGPath path = new SVGPath();
        path.operations = operations;
        path.fill = state.fillCurrent ? state.color : state.fill;
        path.stroke = state.strokeCurrent ? state.color : state.stroke;
        path.fillAlpha = state.DrawnFillAlpha();
        path.strokeAlpha = state.DrawnStrokeAlpha();
        // A fill of a gradient: its shading, or its one color, at the opacity of
        // its stops, in the space of the shape as it is before it is moved
        if (state.fillGradient != null && !state.fillCurrent && path.fill != Color.transparent) {
            SVGGradientFill f = state.fillGradient.Fill(state, operations, 0.0, ref shadingPieces);
            if (f != null) {
                if (f.solid) {
                    path.fill = f.color;
                } else {
                    path.gradient = f;
                }
                path.fillAlpha = (float) (((double) path.fillAlpha) * f.alpha);
            }
        }
        if (state.strokeGradient != null && !state.strokeCurrent && path.stroke != Color.transparent
                && state.strokeWidth > 0f) {
            double reach = StrokeReach(state.strokeWidth, state.miterLimit);
            SVGGradientFill f = state.strokeGradient.Fill(state, operations, reach, ref shadingPieces);
            if (f != null) {
                if (f.solid) {
                    path.stroke = f.color;
                } else {
                    path.strokeGradient = f;
                }
                path.strokeAlpha = (float) (((double) path.strokeAlpha) * f.alpha);
            }
        }
        if (state.fillPattern != null) {
            SVGPatternFill f = PatternFill(state.fillPattern, state, operations, stack, rules);
            if (f != null) {
                path.pattern = f;
                path.fill = Color.black;    // Not drawn: the pattern is
                path.fillAlpha = (float) (state.fillOpacity * state.opacity);
            }
        }
        if (state.strokePattern != null && state.strokeWidth > 0f) {
            SVGPatternFill f = PatternFill(state.strokePattern, state, operations, stack, rules);
            if (f != null) {
                path.strokePattern = f;
                path.stroke = Color.black;
                path.strokeAlpha = (float) (state.strokeOpacity * state.opacity);
            }
        }
        if (path.fillAlpha == 0f) {
            path.fill = Color.transparent;
        }
        if (path.strokeAlpha == 0f || state.strokeWidth == 0f) {
            path.stroke = Color.transparent;
        }
        if (path.fill == Color.transparent && path.stroke == Color.transparent) {
            return;
        }
        double scale = Math.Sqrt(Math.Abs(det));
        path.strokeWidth = (float) (((double) state.strokeWidth) * scale);
        path.evenOdd = state.evenOdd;
        path.lineCap = state.lineCap;
        path.lineJoin = state.lineJoin;
        path.miterLimit = state.miterLimit;
        path.strokeFirst = state.strokeFirst;
        if (state.dashArray != null) {
            path.dashArray = new float[state.dashArray.Length];
            for (int i = 0; i < path.dashArray.Length; i++) {
                path.dashArray[i] = (float) (((double) state.dashArray[i]) * scale);
            }
            path.dashOffset = (float) (((double) state.dashOffset) * scale);
        }
        path.clips = state.clips;
        path.choices = state.choices;
        Transform(m, operations);
        paths.Add(path);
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

    // The attributes of no namespace of the element, and their order.
    private static Dictionary<String, String> Attributes(XMLNode node, List<String> order) {
        Dictionary<String, String> attributes = new Dictionary<String, String>();
        foreach (KeyValuePair<String, String> attribute in node.GetAttributes()) {
            if (attribute.Key.IndexOf(':') == -1) {
                attributes[attribute.Key] = attribute.Value;
                order.Add(attribute.Key);
            }
        }
        return attributes;
    }

    // Sets the clip paths of the element: those of its ancestors and the one
    // its clip-path names, the shapes of the clipPath element in the user
    // space of the element. A use in it names a shape, moved by its x and y. A
    // clip path of one shape keeps the clip-rule of the shape; several are
    // one path whose nonzero rule draws their union, each turned the same way
    // round, as opposite ways would cancel out where they overlap. A clip path
    // with no shape clips with its texts, which are read again, as their
    // matrices are, for each element it clips. A clip path that is not there,
    // or one in objectBoundingBox units, which PDFjet does not draw, is left
    // out; one with neither a shape nor a glyph hides the element, as SVG clips
    // all of it away.
    private void Clip(SVGState state, SVGStyleSheet rules, int depth) {
        XMLNode clipPath = ElementOf(state.clipPath);
        if (clipPath == null || !clipPath.GetLocalName().Equals("clipPath")
                || SVGState.Trim(Attribute(clipPath, "clipPathUnits")).Equals("objectBoundingBox")) {
            return;
        }
        CountAttributes(clipPath);
        SVGState svg = new SVGState();
        svg.matrix = state.matrix;
        List<String> order = new List<String>();
        Dictionary<String, String> attributes = Attributes(clipPath, order);
        SVGState parent = ElementState(svg, rules, clipPath, attributes, order);
        parent.hidden = false;  // A clipPath element is not displayed anyway
        SVGPath clip = new SVGPath();
        clip.operations = new List<PathOp>();
        List<List<PathOp>> shapes = new List<List<PathOp>>();
        List<SVGPath> texts = new List<SVGPath>();
        int read = 0;   // What is read of the texts
        foreach (XMLNode child in clipPath.GetChildren()) {
            CountAttributes(child);
            order = new List<String>();
            attributes = Attributes(child, order);
            SVGState shape = ElementState(parent, rules, child, attributes, order);
            XMLNode node = child;
            String name = child.GetLocalName();
            if (name.Equals("use")) {
                XMLNode target = ElementOf(Href(child));
                if (target == null) {
                    continue;
                }
                CountAttributes(target);
                shape.matrix = SVGState.Multiply(shape.matrix, new double[] {
                    1.0, 0.0, 0.0, 1.0, Number(attributes, "x"), Number(attributes, "y")});
                order = new List<String>();
                attributes = Attributes(target, order);
                shape = ElementState(shape, rules, target, attributes, order);
                node = target;
                name = target.GetLocalName();
            }
            if (shape.hidden || shape.invisible) {
                continue;
            }
            if (name.Equals("text")) {
                clipping = true;
                SVGText text = ReadText(node, rules, shape, attributes, null, depth);
                clipping = false;
                read += text.Operations();
                double[] m = shape.matrix;
                if (text.Clips() && m[0]*m[3] - m[1]*m[2] != 0.0) {
                    SVGPath part = new SVGPath();
                    part.operations = new List<PathOp>();
                    part.text = text;
                    texts.Add(part);
                }
                continue;
            }
            List<PathOp> operations = ShapeOperations(name, attributes);
            if (operations.Count == 0) {
                continue;
            }
            Transform(shape.matrix, operations);
            shapes.Add(operations);
            clip.evenOdd = shape.clipEvenOdd;
        }
        foreach (List<PathOp> operations in shapes) {
            List<PathOp> added = operations;
            if (shapes.Count > 1) {
                clip.evenOdd = false;
                if (Area(operations) < 0.0) {
                    added = Reversed(operations);
                }
            }
            clip.operations.AddRange(added);
        }
        CountOperations(clipPath.GetChildren().Count + clip.operations.Count + read);
        if (shapes.Count == 0 && texts.Count > 0) {
            clip.parts = texts;
            clip.glyphs = read;
            clipShapes.AddRange(texts);
        }
        if (clip.operations.Count == 0 && clip.parts == null) {
            state.hidden = true;
            return;
        }
        AddClip(state, clip);
    }

    // Makes what an element drew, the paths since before, a group that its mask
    // fades: what the mask element draws, in the user space of the element,
    // inside its x, y, width and height, by its luminosity, or by its alpha for
    // a mask-type of alpha. A mask that is not there, or that is being drawn,
    // is left out; one that draws nothing hides the element. The mask is read
    // again for each element it masks, and counted as an element drawn again
    // is. The bounding box of an element with text is not known until its fonts
    // are: a mask in objectBoundingBox units is then not cut to its x, y, width
    // and height, and one whose content is in those units is left out.
    private void Mask(SVGState state, List<SVGState> stack, SVGStyleSheet rules, ref bool root, int before) {
        XMLNode node = ElementOf(state.mask);
        if (node == null || !node.GetLocalName().Equals("mask") || reusing.Contains(node) || drawing.Contains(node)) {
            return;
        }
        List<SVGPath> group = paths.GetRange(before, paths.Count - before);
        Dictionary<String, String> attributes;
        SVGState parent = StateOf(node, state, rules, out attributes);
        bool maskAlpha = parent.maskAlpha;
        bool userSpace = SVGState.Trim(Attribute(attributes, "maskUnits")).Equals("userSpaceOnUse");
        bool inBox = SVGState.Trim(Attribute(attributes, "maskContentUnits")).Equals("objectBoundingBox");
        double[] box = new double[4];   // The x, y, width and height of the bounding box
        bool known = false;
        if (!userSpace || inBox) {
            List<PathOp> operations = new List<PathOp>();
            known = AddOperations(group, operations);
            CountOperations(known ? operations.Count : 0);
            if (known) {
                known = BoundingBox(operations, state.matrix, box);
            }
        }
        if (inBox && !known) {
            return;
        }
        double x;
        double y;
        double w;
        double h;
        if (userSpace) {
            double vw = state.viewport[0];
            double vh = state.viewport[1];
            x = ViewportLength(Attribute(attributes, "x"), vw, -0.1*vw);
            y = ViewportLength(Attribute(attributes, "y"), vh, -0.1*vh);
            w = ViewportLength(Attribute(attributes, "width"), vw, 1.2*vw);
            h = ViewportLength(Attribute(attributes, "height"), vh, 1.2*vh);
            known = (vw > 0.0 && vh > 0.0) || (w > 0.0 && h > 0.0);
        } else {
            x = box[0] + SVGGradient.Fraction(Attribute(attributes, "x"), -0.1)*box[2];
            y = box[1] + SVGGradient.Fraction(Attribute(attributes, "y"), -0.1)*box[3];
            w = SVGGradient.Fraction(Attribute(attributes, "width"), 1.2)*box[2];
            h = SVGGradient.Fraction(Attribute(attributes, "height"), 1.2)*box[3];
        }
        paths.RemoveRange(before, paths.Count - before);
        if (known) {
            if (!(w > 0.0 && h > 0.0)) {
                return;     // Nothing is inside the mask
            }
            ClipToViewport(parent, x, y, w, h);
        }
        if (inBox) {
            parent.matrix = SVGState.Multiply(parent.matrix, new double[] {box[2], 0.0, 0.0, box[3], box[0], box[1]});
            parent.viewport = new double[] {1.0, 1.0};
        }
        List<SVGPath> mask = DrawApart(node, parent, stack, rules);
        if (mask.Count == 0) {
            return;
        }
        clipShapes.AddRange(group);
        clipShapes.AddRange(mask);
        SVGPath path = NewGroup(group);
        path.choices = state.choices;
        path.mask = mask;
        path.maskAlpha = maskAlpha;
        path.isolated = blended;
        paths.Add(path);
    }

    // Takes the operations back to the user space of the matrix, and sets the
    // box to their bounding box there, its x, y, width and height. Returns
    // false for one of no width or height.
    private static bool BoundingBox(List<PathOp> operations, double[] matrix, double[] box) {
        if (matrix[0]*matrix[3] - matrix[1]*matrix[2] == 0.0) {
            return false;
        }
        Transform(SVGGradient.Inverse(matrix), operations);
        double x0;
        double y0;
        double x1;
        double y1;
        bool ok = SVGGradient.Bounds(operations, out x0, out y0, out x1, out y1);
        box[0] = x0;
        box[1] = y0;
        box[2] = x1 - x0;
        box[3] = y1 - y0;
        return ok && x1 > x0 && y1 > y0;
    }

    // Adds copies of the operations of the paths, and of those in the elements
    // with a mask among them, or returns false when there is a text, whose size
    // is not known before its font is.
    private static bool AddOperations(List<SVGPath> paths, List<PathOp> operations) {
        foreach (SVGPath path in paths) {
            if (path.text != null) {
                return false;
            }
            foreach (PathOp op in path.operations) {
                PathOp moved = new PathOp(op.cmd, op.x, op.y);
                moved.x1 = op.x1;
                moved.y1 = op.y1;
                moved.x2 = op.x2;
                moved.y2 = op.y2;
                operations.Add(moved);
            }
            if (path.group != null && !AddOperations(path.group, operations)) {
                return false;
            }
        }
        return true;
    }

    // Adds the clip path to those of the element.
    private void AddClip(SVGState state, SVGPath clip) {
        clipShapes.Add(clip);
        List<SVGPath> clips = (state.clips == null) ? new List<SVGPath>() : new List<SVGPath>(state.clips);
        clips.Add(clip);
        state.clips = clips;
    }

    // Sets the user space of a nested svg element, or of a symbol a use
    // element draws: moved by its x and y, and its viewBox fitted to its width
    // and height, which the use element may give, and which are those of the
    // viewport it is in unless given; a percentage is of that viewport. A
    // viewBox or a size of nothing draws nothing. What is drawn is clipped to
    // the viewport, as hidden is the overflow of these elements unless given
    // or inherit, the value of the parent; a viewport of no known size clips nothing.
    private void EnterViewport(SVGState state, Dictionary<String, String> attributes, String[] size) {
        if (state.overflow == null) {
            state.overflow = "hidden";
        }
        String width = (size != null && size[0].Length > 0) ? size[0] : Attribute(attributes, "width");
        String height = (size != null && size[1].Length > 0) ? size[1] : Attribute(attributes, "height");
        double w = ViewportLength(width, state.viewport[0], state.viewport[0]);
        double h = ViewportLength(height, state.viewport[1], state.viewport[1]);
        double vx = ViewportLength(Attribute(attributes, "x"), state.viewport[0], 0.0);
        double vy = ViewportLength(Attribute(attributes, "y"), state.viewport[1], 0.0);
        double[] m = new double[] {1.0, 0.0, 0.0, 1.0, vx, vy};
        List<double> box = SVGState.ParseNumbers(Attribute(attributes, "viewBox"));
        bool fitted = box != null && box.Count == 4;
        // A viewport of no known size, of an svg element with neither a size
        // nor a viewBox, leaves the viewBox as it is.
        if (fitted && w == 0.0 && width.Length == 0) {
            w = box[2];
        }
        if (fitted && h == 0.0 && height.Length == 0) {
            h = box[3];
        }
        if (fitted && (box[2] <= 0.0 || box[3] <= 0.0)
                || width.Length > 0 && w <= 0.0 || height.Length > 0 && h <= 0.0) {
            state.hidden = true;
            return;
        }
        if (!state.hidden && w > 0.0 && h > 0.0 && state.ClipsOverflow()) {
            ClipToViewport(state, vx, vy, w, h);
        }
        if (!fitted) {
            state.viewport = new double[] {w, h};
            state.matrix = SVGState.Multiply(state.matrix, m);
            return;
        }
        double[] fit = Fit(box, w, h, Attribute(attributes, "preserveAspectRatio"));
        m = SVGState.Multiply(m, new double[] {fit[0], 0.0, 0.0, fit[1], fit[2], fit[3]});
        m = SVGState.Multiply(m, new double[] {1.0, 0.0, 0.0, 1.0, -box[0], -box[1]});
        state.viewport = new double[] {box[2], box[3]};
        state.matrix = SVGState.Multiply(state.matrix, m);
    }

    // Returns the scales and the move, sx, sy, tx and ty, that fit a viewBox to a
    // viewport of the width and the height, as its preserveAspectRatio says.
    internal static double[] Fit(List<double> box, double w, double h, String aspect) {
        double sx = w/box[2];
        double sy = h/box[3];
        double tx = 0.0;
        double ty = 0.0;
        List<String> fields = SVGState.Fields(aspect);
        if (fields.Count > 0 && fields[0].Equals("defer")) {
            fields.RemoveAt(0);
        }
        // The alignment is read in the bytes of UTF-8, one char for each
        // byte, as the Go port reads it.
        String align = (fields.Count > 0) ? Encoding.Latin1.GetString(Encoding.UTF8.GetBytes(fields[0])) : "xMidYMid";
        if (!align.Equals("none")) {
            sx = Math.Min(sx, sy);
            if (fields.Count > 1 && fields[1].Equals("slice")) {
                sx = Math.Max(w/box[2], h/box[3]);
            }
            sy = sx;
            if (align.Length != 8) {
                align = "xMidYMid";
            }
            tx = AlignOffset(align.Substring(1, 3), 1f)*(w - box[2]*sx);
            ty = AlignOffset(align.Substring(5, 3), 1f)*(h - box[3]*sy);
        }
        return new double[] {sx, sy, tx, ty};
    }

    // Clips the element to the rectangle, in the user space it is in before it
    // enters its viewport.
    private void ClipToViewport(SVGState state, double x, double y, double w, double h) {
        Builder b = new Builder();
        b.MoveTo(x, y);
        b.LineTo(x + w, y);
        b.LineTo(x + w, y + h);
        b.LineTo(x, y + h);
        b.ClosePath();
        Transform(state.matrix, b.operations);
        SVGPath clip = new SVGPath();
        clip.operations = b.operations;
        AddClip(state, clip);
        CountOperations(clip.operations.Count);
    }

    // Reads an x, a y, a width or a height of a viewport, which may be a
    // percentage of the size of the one it is in, the given one if it has none.
    internal static double ViewportLength(String value, double whole, double given) {
        value = SVGState.Trim(value);
        if (value.Length == 0) {
            return given;
        }
        if (value.EndsWith("%", StringComparison.Ordinal)) {
            double number;
            if (!SVGState.ParseDouble(value.Substring(0, value.Length - 1), out number)
                    || double.IsNaN(number) || double.IsInfinity(number)) {
                return given;
            }
            return number*whole/100.0;
        }
        return SVGState.ParseCoordinate(value);
    }

    // Returns twice the area of the path, its sign the way it goes round, by
    // the points of its lines and curves, and closed.
    private static double Area(List<PathOp> operations) {
        double area = 0.0;
        double x0 = 0.0;
        double y0 = 0.0;
        double x = 0.0;
        double y = 0.0;
        foreach (PathOp op in operations) {
            if (op.cmd == 'M') {
                area += x*y0 - x0*y;
                x0 = op.x;
                y0 = op.y;
                x = x0;
                y = y0;
                continue;
            }
            if (op.cmd == 'C') {
                area += x*op.y1 - ((double) op.x1)*y;
                area += ((double) op.x1)*op.y2 - ((double) op.x2)*op.y1;
                x = op.x2;
                y = op.y2;
            }
            area += x*op.y - ((double) op.x)*y;
            x = op.x;
            y = op.y;
        }
        return area + x*y0 - x0*y;
    }

    // Returns the path going the other way round, each subpath from its end.
    // Only a clip path needs this, whose subpaths close of themselves.
    private static List<PathOp> Reversed(List<PathOp> operations) {
        List<PathOp> reversed = new List<PathOp>(operations.Count);
        int start = 0;
        for (int end = 1; end <= operations.Count; end++) {
            if (end < operations.Count && operations[end].cmd != 'M') {
                continue;
            }
            PathOp last = operations[end - 1];
            reversed.Add(new PathOp('M', last.x, last.y));
            for (int i = end - 1; i > start; i--) {
                PathOp op = operations[i];
                PathOp before = operations[i - 1];
                if (op.cmd == 'C') {
                    PathOp curve = new PathOp('C');
                    curve.SetCubicPoints(op.x2, op.y2, op.x1, op.y1, before.x, before.y);
                    reversed.Add(curve);
                } else {
                    reversed.Add(new PathOp('L', before.x, before.y));
                }
            }
            start = end;
        }
        return reversed;
    }

    // The length of the vector x, y. Its coordinates come from floats, whose
    // squares a double holds without overflow or underflow.
    private static double Hypot(double x, double y) {
        return Math.Sqrt(x*x + y*y);
    }

    // An angle in radians in degrees, and one in degrees in radians, as the
    // Java port's Math.toDegrees and Math.toRadians have them.
    private static double ToDegrees(double radians) {
        return radians * 57.29577951308232;
    }

    internal static double ToRadians(double degrees) {
        return degrees * 0.017453292519943295;
    }

    // Returns the vertices of the path, where its markers are drawn, in its
    // user space: x, y and the angle of the path there, in degrees, which is
    // halfway between the directions in and out of a vertex in the middle.
    private static List<double[]> Vertices(List<PathOp> operations) {
        List<double[]> vertices = new List<double[]>();     // x, y, in x, in y, out x, out y
        double x = 0.0;
        double y = 0.0;
        int start = 0;      // The vertex where the subpath starts
        foreach (PathOp op in operations) {
            double[] into;
            double[] outOf;
            if (op.cmd == 'M' && op.inner) {
                // The moveto after Z: the next subpath starts at the vertex
                // the Z ends at, which goes on as the command after it does.
                if (vertices.Count > 0) {
                    start = vertices.Count - 1;
                    vertices[start][4] = 0.0;
                    vertices[start][5] = 0.0;
                }
                x = op.x;
                y = op.y;
                continue;
            } else if (op.cmd == 'M') {
                start = vertices.Count;
                vertices.Add(new double[] {op.x, op.y, 0.0, 0.0, 0.0, 0.0});
                x = op.x;
                y = op.y;
                continue;
            } else if (op.cmd == 'C') {
                outOf = Direction(x, y, op.x1, op.y1, op.x2, op.y2, op.x, op.y);
                into = Direction(op.x, op.y, op.x2, op.y2, op.x1, op.y1, x, y);
                into = new double[] {-into[0], -into[1]};
            } else {
                // A line, or Z, the line back to the start of the subpath.
                outOf = new double[] {op.x - x, op.y - y};
                into = outOf;
            }
            if (vertices.Count == 0) {
                continue;
            }
            double[] last = vertices[vertices.Count - 1];
            if (last[4] == 0.0 && last[5] == 0.0) {
                last[4] = outOf[0];
                last[5] = outOf[1];
            }
            if (op.inner) {
                // A point inside an elliptical arc, which is one segment of
                // the path data, as SVG 1.1 section 11.6.2 has the vertices.
                x = op.x;
                y = op.y;
                continue;
            }
            vertices.Add(new double[] {op.x, op.y, into[0], into[1], 0.0, 0.0});
            if (op.cmd == 'Z') {
                // The vertex that closes the subpath goes on as its start does.
                double[] first = vertices[start];
                double[] closing = vertices[vertices.Count - 1];
                closing[4] = first[4];
                closing[5] = first[5];
            }
            x = op.x;
            y = op.y;
        }
        List<double[]> result = new List<double[]>();
        foreach (double[] v in vertices) {
            double inLength = Hypot(v[2], v[3]);
            double outLength = Hypot(v[4], v[5]);
            double dx = 0.0;
            double dy = 0.0;
            if (inLength > 0.0) {
                dx += v[2]/inLength;
                dy += v[3]/inLength;
            }
            if (outLength > 0.0) {
                dx += v[4]/outLength;
                dy += v[5]/outLength;
            }
            if (dx == 0.0 && dy == 0.0 && inLength > 0.0) {
                dx = v[2];      // A path that turns back: the direction in
                dy = v[3];
            }
            result.Add(new double[] {v[0], v[1], ToDegrees(Math.Atan2(dy, dx))});
        }
        return result;
    }

    // Returns the direction from x, y to the first of the points that is not
    // there, as a curve leaves its start.
    private static double[] Direction(double x, double y, params double[] points) {
        for (int i = 0; i + 1 < points.Length; i += 2) {
            if (points[i] != x || points[i + 1] != y) {
                return new double[] {points[i] - x, points[i + 1] - y};
            }
        }
        return new double[] {0.0, 0.0};
    }

    // Draws the markers of a path at its vertices: the start marker at the
    // first, the end marker at the last and the mid marker at the others.
    private void DrawMarkers(SVGState state, List<double[]> vertices, SVGStyleSheet rules,
            List<SVGState> stack, ref bool root) {
        int last = vertices.Count - 1;
        for (int i = 0; i <= last; i++) {
            if (i == 0) {
                DrawMarker(state.markerStart, state, vertices[i], true, rules, stack, ref root);
            }
            if (i > 0 && i < last) {
                DrawMarker(state.markerMid, state, vertices[i], false, rules, stack, ref root);
            }
            if (i == last) {
                DrawMarker(state.markerEnd, state, vertices[i], false, rules, stack, ref root);
            }
        }
    }

    // Draws the marker at the vertex: its refX, refY there, turned as its
    // orient says, and its viewBox fitted to its markerWidth and
    // markerHeight, which are in units of the stroke width unless its
    // markerUnits are userSpaceOnUse. A size of nothing draws nothing. What is
    // drawn is clipped to that viewport, as hidden is the overflow of a marker
    // unless given, and the viewport is where the viewBox fitted to it leaves it.
    private void DrawMarker(String id, SVGState state, double[] vertex, bool start,
            SVGStyleSheet rules, List<SVGState> stack, ref bool root) {
        XMLNode marker = ElementOf(id);
        if (marker == null || !marker.GetLocalName().Equals("marker") || reusing.Contains(marker)) {
            return;
        }
        String orient = SVGState.Trim(Attribute(marker, "orient"));
        double angle = 0.0;
        if (orient.Equals("auto")) {
            angle = vertex[2];
        } else if (orient.Equals("auto-start-reverse")) {
            angle = start ? vertex[2] + 180.0 : vertex[2];
        } else {
            if (orient.EndsWith("deg", StringComparison.Ordinal)) {
                orient = orient.Substring(0, orient.Length - 3);
            }
            if (!SVGState.ParseNumber(SVGState.Trim(orient), false, out angle)) {
                angle = 0.0;
            }
            if (double.IsNaN(angle) || double.IsInfinity(angle)) {
                angle = 0.0;
            }
        }
        double units = SVGState.Trim(Attribute(marker, "markerUnits")).Equals("userSpaceOnUse")
                ? 1.0 : state.strokeWidth;
        double width = MarkerSize(Attribute(marker, "markerWidth"));
        double height = MarkerSize(Attribute(marker, "markerHeight"));
        if (width == 0.0 || height == 0.0) {
            return;
        }
        double sx = 1.0;
        double sy = 1.0;
        double[] viewport = {0.0, 0.0, width, height};
        List<double> box = SVGState.ParseNumbers(Attribute(marker, "viewBox"));
        if (box != null && box.Count == 4) {
            if (box[2] <= 0.0 || box[3] <= 0.0) {
                return;     // A viewBox of no size draws nothing
            }
            double[] fit = Fit(box, width, height, Attribute(marker, "preserveAspectRatio"));
            sx = fit[0];
            sy = fit[1];
            viewport = new double[] {box[0] - fit[2]/sx, box[1] - fit[3]/sy, width/sx, height/sy};
        }
        double radians = ToRadians(angle);
        double cos = Math.Cos(radians);
        double sin = Math.Sin(radians);
        double[] m = SVGState.Multiply(state.matrix, new double[] {cos, sin, -sin, cos, vertex[0], vertex[1]});
        m = SVGState.Multiply(m, new double[] {units*sx, 0.0, 0.0, units*sy, 0.0, 0.0});
        m = SVGState.Multiply(m, new double[] {
            1.0, 0.0, 0.0, 1.0, -SVGState.ParseCoordinate(Attribute(marker, "refX")),
            -SVGState.ParseCoordinate(Attribute(marker, "refY"))});
        // The marker inherits from the svg element, not from the path.
        SVGState svg = new SVGState();
        svg.paints = state.paints;
        svg.gradients = state.gradients;
        svg.patterns = state.patterns;
        svg.clips = state.clips;
        svg.choices = state.choices;
        svg.matrix = m;
        stack.Add(svg);
        reusing.Add(marker);
        this.marker = viewport;
        Draw(marker, stack, rules, ref root, true);
        reusing.Remove(marker);
        stack.RemoveAt(stack.Count - 1);
    }

    // Reads the markerWidth or the markerHeight: 3 unless given.
    private static double MarkerSize(String value) {
        if (SVGState.Trim(value).Length == 0) {
            return 3.0;
        }
        double size = SVGState.ParseCoordinate(value);
        return (size > 0.0) ? size : 0.0;
    }

    // Adds a text element, with its tspan elements, as the runs of its
    // characters.
    private void AddText(XMLNode node, SVGStyleSheet rules, SVGState state,
            Dictionary<String, String> attributes, List<SVGState> stack) {
        SVGText text = ReadText(node, rules, state, attributes, stack, stack.Count + tspans);
        bool empty = true;
        long count = 0;
        foreach (SVGText.Run run in text.runs) {
            if (run.text.Length > 0) {
                empty = false;
            }
            count += ClipOperations(state.clips);
            if (reusing.Count > 0) {
                count += 1 + run.text.Length;
            }
        }
        CountOperations(count);
        double[] m = state.matrix;
        if (empty || m[0]*m[3] - m[1]*m[2] == 0.0) {
            return;
        }
        SVGPath path = new SVGPath();
        path.operations = new List<PathOp>();
        path.text = text;
        path.clips = state.clips;
        path.choices = state.choices;
        paths.Add(path);
    }

    // Returns the text of a text element, as its runs. The stack is for the
    // patterns it is filled with, and is null for a text that clips.
    private SVGText ReadText(XMLNode node, SVGStyleSheet rules, SVGState state,
            Dictionary<String, String> attributes, List<SVGState> stack, int depth) {
        SVGText text = new SVGText();
        text.matrix = state.matrix;
        text.viewport = state.viewport;
        AddRuns(text, node, rules, state, attributes,
                new double[] {double.NaN, double.NaN, 0.0, 0.0}, stack, depth);
        if (text.languages) {
            text.KeepRuns();
        }
        text.CollapseSpaces();
        return text;
    }

    // Adds the runs of a text or a tspan element. Its x, y, dx and dy apply to
    // its first character, which may be in a tspan in it; they are kept in
    // pending until then. A tspan counts as a level of the depth of the
    // elements.
    private void AddRuns(SVGText text, XMLNode node, SVGStyleSheet rules,
            SVGState state, Dictionary<String, String> attributes, double[] pending,
            List<SVGState> stack, int depth) {
        if (depth > MAX_DEPTH) {
            throw DepthError();
        }
        if (clipping) {
            CountOperations(1);
        }
        SVGText.Move move = new SVGText.Move(state.choices, new double[] {
            TextLength(Attribute(attributes, "x"), state.fontSize),
            TextLength(Attribute(attributes, "y"), state.fontSize),
            TextLength(Attribute(attributes, "dx"), state.fontSize),
            TextLength(Attribute(attributes, "dy"), state.fontSize)});
        move.ApplyTo(pending);
        text.moves.Add(move);
        foreach (object item in node.GetContent()) {
            String characters = item as String;
            if (characters != null) {
                SVGText.Run run = new SVGText.Run();
                run.text = characters;
                run.x = pending[0];
                run.y = pending[1];
                run.dx = pending[2];
                run.dy = pending[3];
                pending[0] = double.NaN;
                pending[1] = double.NaN;
                pending[2] = 0.0;
                pending[3] = 0.0;
                run.fontSize = state.fontSize;
                run.weight = state.fontWeight;
                run.italic = state.italic;
                run.family = state.fontFamily;
                run.anchor = state.textAnchor;
                run.baseline = state.baseline;
                run.fill = state.fillCurrent ? state.color : state.fill;
                run.stroke = state.strokeCurrent ? state.color : state.stroke;
                run.fillAlpha = state.DrawnFillAlpha();
                run.strokeAlpha = state.DrawnStrokeAlpha();
                if (!state.invisible && !clipping) {
                    // The size of the text is known once its font is: until
                    // then, a box of about it is for how large the tile is read
                    Builder b = new Builder();
                    b.MoveTo(0.0, 0.0);
                    b.LineTo(((double) state.fontSize)*0.5*(double) (1 + Util.CodePointCount(characters)),
                            (double) state.fontSize);
                    // The patterns are as deep as the tspan
                    int outer = tspans;
                    tspans = depth - stack.Count;
                    if (state.fillPattern != null) {
                        SVGPatternFill f = PatternFill(state.fillPattern, state, b.operations, stack, rules);
                        if (f != null) {
                            run.fillPattern = f;
                            run.fill = Color.black;     // Not drawn: the pattern is
                            run.fillAlpha = (float) (state.fillOpacity * state.opacity);
                        }
                    }
                    if (state.strokePattern != null && state.strokeWidth > 0f) {
                        SVGPatternFill f = PatternFill(state.strokePattern, state, b.operations, stack, rules);
                        if (f != null) {
                            run.strokePattern = f;
                            if (run.stroke == Color.transparent) {  // Or the color after the pattern
                                run.stroke = Color.black;
                            }
                            run.strokeAlpha = (float) (state.strokeOpacity * state.opacity);
                        }
                    }
                    tspans = outer;
                }
                if (state.invisible) {
                    // It keeps its place in the text
                    run.fill = Color.transparent;
                    run.stroke = Color.transparent;
                    run.invisible = true;
                }
                run.strokeWidth = state.strokeWidth;
                run.strokeFirst = state.strokeFirst;
                run.fillGradient = state.fillGradient;
                run.strokeGradient = state.strokeCurrent ? null : state.strokeGradient;
                run.lineJoin = state.lineJoin;
                run.miterLimit = state.miterLimit;
                run.choices = state.choices;
                run.curve = text.curve;
                run.moves = text.moves;
                text.moves = new List<SVGText.Move>();
                text.runs.Add(run);
            } else {
                XMLNode child = (XMLNode) item;
                String name = child.GetLocalName();
                if (!name.Equals("tspan") && !name.Equals("a")
                        && (!name.Equals("textPath") || text.curve != null)) {
                    continue;   // A title or a desc is not drawn
                }
                if (reusing.Count > 0 || clipping) {
                    CountAttributes(child);
                }
                List<String> childOrder = new List<String>();
                Dictionary<String, String> childAttributes = Attributes(child, childOrder);
                SVGState childState = ElementState(state, rules, child, childAttributes, childOrder);
                childState.matrix = state.matrix;   // A tspan has no transform
                if (!clipping) {
                    text.languages = text.languages || child.GetAttribute("systemLanguage") != null;
                    childState.choices = WithLanguage(child, childState.choices);
                }
                if (childState.hidden) {
                    continue;
                }
                SVGTextCurve curve = text.curve;
                if (name.Equals("textPath")) {
                    text.curve = TextCurve(child, childState.fontSize);
                    if (text.curve == null) {
                        continue;
                    }
                    childAttributes = new Dictionary<String, String>();     // It has no x, y, dx and dy
                }
                AddRuns(text, child, rules, childState, childAttributes, pending, stack, depth + 1);
                text.curve = curve;
            }
        }
    }

    // Reads the first length of an x, y, dx or dy of a text, which may be in
    // em of its font size, and returns NaN for none.
    private static double TextLength(String value, float fontSize) {
        List<String> fields = SVGState.Fields(value.Replace(',', ' '));
        if (fields.Count == 0) {
            return double.NaN;
        }
        String first = fields[0];
        double length;
        if (first.EndsWith("em", StringComparison.Ordinal)) {
            double number;
            if (!SVGState.ParseNumber(first.Substring(0, first.Length - 2), false, out number)) {
                return double.NaN;
            }
            length = number*fontSize;
        } else if (first.EndsWith("%", StringComparison.Ordinal)) {
            return double.NaN;
        } else {
            float points;
            if (!SVGState.ParseLength(first, out points)) {
                return double.NaN;
            }
            length = points;
        }
        return double.IsInfinity(length) ? double.NaN : length;
    }

    // A user unit of an svg element whose size is in a unit such as mm and
    // that has no viewBox, in points. Such a size is the size of its pixels,
    // 96 in an inch, and what is in it is drawn in those.
    private const float PIXEL = 0.75f;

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
        foreach (SVGPath path in all) {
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
    private static float AlignOffset(String align, float space) {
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
            if (run.family == BundledFonts.MONO && monoFont != null) {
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
        if (!FastFloat.IsWritable(path.strokeWidth)) {
            return false;
        }
        if (path.stroke != Color.transparent && path.dashArray != null) {
            foreach (float length in path.dashArray) {
                if (!FastFloat.IsWritable(length)) {
                    return false;
                }
            }
            if (!FastFloat.IsWritable(DashPhase(path))) {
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
                        if (!FastFloat.IsWritable(run.fontSize)) {
                            return false;
                        }
                        if (!PiecesAreWritable(TextPieces(part.text, run, page))) {
                            return false;
                        }
                    }
                }
            }
        }
        return true;
    }

    // Whether a PDF can hold the matrices of the text.
    private static bool PiecesAreWritable(List<SVGTextPiece> pieces) {
        foreach (SVGTextPiece piece in pieces) {
            foreach (float value in piece.matrix) {
                if (!FastFloat.IsWritable(value)) {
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
            Clip(path, page);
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
                    AppendClosed(path.operations, page);
                    page.StrokePath();
                };
                if (path.strokePattern != null) {
                    PaintPattern(path.strokePattern, page, true, paint);
                } else {
                    PaintGradient(path.strokeGradient, page, true, paint);
                }
            } else if (strokePass && stroke) {
                page.SetPenColor(path.stroke);
                page.SetPenWidth(path.strokeWidth);
                // Z closes a subpath, and the path is stroked once, all of its
                // subpaths together, as SVG strokes it.
                AppendClosed(path.operations, page);
                page.StrokePath();
            }
        }

        if (state) {
            page.RestoreGraphicsState();
        }
    }

    // Fills the path, whose Z needs no operator, as a fill closes a subpath.
    private void FillOperations(SVGPath path, Page page) {
        foreach (PathOp op in path.operations) {
            if (op.cmd == 'M') {
                page.MoveTo(op.x + x, op.y + y);
            } else if (op.cmd == 'L') {
                page.LineTo(op.x + x, op.y + y);
            } else if (op.cmd == 'C') {
                page.CurveTo(
                    op.x1 + x, op.y1 + y,
                    op.x2 + x, op.y2 + y,
                    op.x + x, op.y + y);
            }
        }
        if (path.evenOdd) {
            page.Append("f*\n");
        } else {
            page.FillPath();
        }
    }

    // Appends the operations of a path that is stroked or clips, whose Z closes
    // a subpath.
    private void AppendClosed(List<PathOp> operations, Page page) {
        foreach (PathOp op in operations) {
            if (op.cmd == 'M') {
                page.MoveTo(op.x + x, op.y + y);
            } else if (op.cmd == 'L') {
                page.LineTo(op.x + x, op.y + y);
            } else if (op.cmd == 'C') {
                page.CurveTo(op.x1 + x, op.y1 + y, op.x2 + x, op.y2 + y, op.x + x, op.y + y);
            } else if (op.cmd == 'Z') {
                page.Append("h\n");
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

    // Draws an element with a mask, an opacity or a blend mode: what it draws is one
    // transparency group, so that shapes in it that overlap fade as one, and
    // what its mask draws is the group of the soft mask that fades it. PDF/A-1
    // has no transparency, so there the element is drawn whole.
    private void DrawGroup(SVGPath path, Page page) {
        if (path.opacity == 0f) {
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
            page.BeginForm();
            DrawPaths(path.mask, page);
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
        foreach (float v in box) {
            if (!FastFloat.IsWritable(v)) {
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
            page.pdf.Fail(new ArgumentException(FastFloat.NOT_WRITABLE));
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
            if (!FastFloat.IsWritable(v)) {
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
            page.pdf.Fail(new ArgumentException(FastFloat.NOT_WRITABLE));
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
        foreach (PathOp op in path.operations) {
            if (op.cmd == 'M') {
                page.MoveTo(op.x + x, op.y + y);
            } else if (op.cmd == 'L') {
                page.LineTo(op.x + x, op.y + y);
            } else if (op.cmd == 'C') {
                page.CurveTo(
                    op.x1 + x, op.y1 + y,
                    op.x2 + x, op.y2 + y,
                    op.x + x, op.y + y);
            }
        }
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

    // Clips what is drawn next to the clip paths of the path, each in turn.
    private void Clip(SVGPath path, Page page) {
        if (path.clips == null) {
            return;
        }
        foreach (SVGPath clip in path.clips) {
            if (clip.parts != null) {
                ClipToText(clip, page);
                continue;
            }
            AppendClosed(clip.operations, page);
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

    // Draws a text: each run filled and then stroked, or stroked first when
    // its paint-order says.
    private void DrawText(SVGText text, List<SVGPath> clips, Page page) {
        double[] m = text.matrix;
        double scale = Math.Sqrt(Math.Abs(m[0]*m[3] - m[1]*m[2]));
        foreach (SVGText.Run run in text.runs) {
            if (SVGText.Text(run).Length == 0 || !(run.fontSize > 0f)) {
                continue;
            }
            List<SVGTextPiece> pieces = TextPieces(text, run, page);
            // The font size too, which a run that a PDF cannot hold is not
            // drawn for, as a path is not.
            bool writable = ClipsAreWritable(clips, page) && FastFloat.IsWritable(run.fontSize);
            writable = writable && pieces.Count > 0 && PiecesAreWritable(pieces);
            float strokeWidth = (float) (run.strokeWidth*scale);
            bool fill = run.fill != Color.transparent && run.fillAlpha > 0f;
            bool stroke = run.stroke != Color.transparent && run.strokeAlpha > 0f
                    && strokeWidth > 0f && FastFloat.IsWritable(strokeWidth);
            if (!writable || (!fill && !stroke)) {
                continue;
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
                    continue;
                }
            }
            SVGPatternFill fillPattern = null;
            if (fill && run.fillPattern != null) {
                fillPattern = text.Pattern(run.fillPattern);
                if (fillPattern == null && !stroke) {
                    continue;
                }
                fill = fillPattern != null;
            }
            bool alpha = !page.pdf.IsPDFA1() && ((fill && fillAlpha < 1f) || (stroke && strokeAlpha < 1f));
            bool lineJoin = stroke && run.lineJoin != JoinStyle.MITER;
            bool miter = stroke && run.lineJoin == JoinStyle.MITER && run.miterLimit != 4f;
            bool state = alpha || lineJoin || miter || clips != null;
            if (state) {
                page.SaveGraphicsState();
                SVGPath clipped = new SVGPath();
                clipped.clips = clips;
                Clip(clipped, page);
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
                        page.DrawSVGText(run.font, run.fontSize, pieces, 1);
                    });
                } else if (strokePass && stroke) {
                    page.SetPenColor(strokeColor);
                    page.SetPenWidth(strokeWidth);
                    page.DrawSVGText(run.font, run.fontSize, pieces, 1);
                } else if (!strokePass && fill && fillPattern != null) {
                    PaintPattern(fillPattern, page, false, delegate() {
                        page.DrawSVGText(run.font, run.fontSize, pieces, 0);
                    });
                } else if (!strokePass && fill && fillGradient != null) {
                    PaintGradient(fillGradient, page, false, delegate() {
                        page.DrawSVGText(run.font, run.fontSize, pieces, 0);
                    });
                } else if (!strokePass && fill) {
                    page.SetBrushColor(fillColor);
                    page.DrawSVGText(run.font, run.fontSize, pieces, 0);
                }
            }
            if (state) {
                page.RestoreGraphicsState();
            }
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
                    foreach (float[] corner in run.Corners(run.fontSize, (float) (0.3f*run.fontSize))) {
                        float[] point = Transform(m, corner[0], corner[1]);
                        if (Outside(point[0], point[1], 0f)) {
                            return true;
                        }
                    }
                }
                continue;
            }
            if (!IsWritable(path, page)) {
                continue;   // Not drawn
            }
            float margin = (path.stroke != Color.transparent) ? path.strokeWidth/2f : 0f;
            foreach (PathOp op in path.operations) {
                if (Outside(op.x, op.y, margin) || (op.cmd == 'C'
                        && (Outside(op.x1, op.y1, margin) || Outside(op.x2, op.y2, margin)))) {
                    return true;
                }
            }
        }
        return false;
    }

    // Returns true for a point outside the size of the image, by more than a
    // hundredth of a point and the margin.
    private bool Outside(float px, float py, float margin) {
        float e = 0.01f + margin;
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