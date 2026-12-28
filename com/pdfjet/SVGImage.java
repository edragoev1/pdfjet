/*
 * SVGImage.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.io.*;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.function.Consumer;

/**
 * Used to embed SVG images in the PDF document.
 *
 * It draws the path, rect, circle, ellipse, line, polyline and polygon
 * elements, in groups or not, with their transforms, and the fill, stroke,
 * stroke-width, stroke-dasharray, stroke-dashoffset, fill-rule,
 * stroke-linecap, stroke-linejoin, stroke-miterlimit, opacity, fill-opacity,
 * stroke-opacity, visibility, paint-order, clip-path, mask and markers they
 * have or inherit, as attributes, in a
 * style attribute or in the rules of a style element, wherever it is, for the
 * names of elements, ids, classes and *, one or several together, in others or,
 * with &gt;, directly in them; an &#64;media and the like are left out,
 * and so is a value of a property of more than 4096 bytes. It draws
 * the elements a use element names, a symbol at the size of the use, a nested
 * svg at its x, y and viewBox, the first child of a switch that it can draw
 * and whose systemLanguage has the language of the PDF, which
 * is known when the image is drawn, and, of any element, one whose
 * systemLanguage has that language or that has none, and text and tspan
 * elements with their x, y, dx, dy, font-size, font-weight, text-anchor and
 * dominant-baseline, in the font set with setFont and setBoldFont, or else
 * in the fonts PDFjet carries, embedded: IBM Plex
 * Sans for sans-serif, Helvetica, Arial and the like, IBM Plex Serif for
 * serif, Times and the like, Cascadia Mono for monospace, Courier and the
 * like, regular, semibold or bold, upright or italic, as the font-family,
 * font-weight and font-style of the text ask. A linearGradient or
 * radialGradient fill or stroke is drawn as a gradient of the PDF, a shading, with its
 * stops, gradientUnits, gradientTransform, spreadMethod and the attributes and
 * stops it takes by href; stops of different opacities fade it, through a
 * soft mask (opaque in PDF/A-1, which has no transparency). The stroke of a
 * text is drawn as a gradient in a soft mask, and in PDF/A-1 in the mean color
 * of the stops. The width, height, viewBox and preserveAspectRatio of the svg element give the size of
 * the image, and what is drawn outside it is cut off, as a browser does, and so
 * is what a symbol, a marker or a nested svg draws outside its viewport, unless
 * its overflow is visible or auto.
 * A width or height in px, or with no unit, is that many points, where a
 * browser draws a px as three quarters of a point: a 24 px icon is 24
 * points wide, as in earlier releases. A size in in, mm, cm, pt or pc is
 * exact, so use one of those when the printed size matters.
 * A clipPath clips with its shapes or, when it has
 * none, with its text elements, in those fonts, by the text rendering mode 7 of
 * a PDF. A text cannot be in one path with other shapes, as a text object holds
 * no path and clip paths do not add up, so the texts of a clipPath that has
 * shapes too are left out, and the glyphs of a text clip by the nonzero rule,
 * whatever its clip-rule. The shapes of a clipPath of several are one path, their
 * union, by the nonzero rule, so a clip-rule of evenodd is drawn only in a
 * clipPath of one shape: clip paths in a PDF only intersect and a path has one
 * rule, so even-odd shapes in one union would have to be cut where they cross,
 * and a soft mask, which PDF/A-1 forbids, is not used for it. A mask element
 * fades what its element draws, as one group, by the luminosity or, with a
 * mask-type of alpha, the alpha of what is in it, in its maskUnits and
 * maskContentUnits; PDF/A-1 has no transparency, so there the element is drawn
 * whole. A pattern element fills or strokes as a tiling pattern of the PDF, with
 * its units, transform, viewBox and what it takes by href; the stroke of a text
 * is drawn in the mean color of the pattern in PDF/A-1, and tiles of less than a
 * tenth of a point are not drawn. An image element draws the PNG, JPEG or BMP
 * picture that is in the file itself, a data URL in base64: PDFjet does not open
 * the files and addresses an SVG names. A picture with transparency is refused
 * in PDF/A-1, as an Image is. An opacity fades what an element draws as one
 * group too, but for the fill and the stroke of one shape, each faded by itself.
 * A textPath places the letters of its text along the path its href names, or
 * that of its path attribute, by its startOffset and its side, and those past the
 * ends of the path are not drawn. A filter draws shadows, blurs and changes of
 * color: its feGaussianBlur, feDropShadow, feOffset, feFlood, feComposite,
 * feMerge, feMorphology, feBlend, feColorMatrix and feComponentTransfer; and so
 * do all the functions of a filter property, such as drop-shadow, blur,
 * grayscale and sepia. A change of color changes the colors of the shapes, the
 * texts and the pictures, and none becomes a picture for it: a JPEG stays in the
 * PDF as it is, drawn through a function, but for a CMYK one, whose colors do
 * not change. An alpha made of the colors, as by luminanceToAlpha, is not drawn.
 * What is blurred is a picture under the element or over it, of 72 to 360 pixels
 * to the inch, and the element itself is drawn as it is without one. The steps
 * of other kinds are left out, an element that would not be drawn without them
 * is drawn as it is, and so is a picture blurred in its own colors. PDF/A-1 has
 * no transparency, so there only the element is drawn. An image with more
 * shadows and blurs than can be drawn in some seconds has coarser ones, and then
 * the PDF is not completed. The mix-blend-mode of an element mixes it with what
 * is under it in the image, not with what is on the page under the image, and up
 * to the element it is in that has an opacity, a clip-path, a mask, a filter, a
 * blend mode or the isolation isolate, as in a browser; plus-lighter, and the
 * blend mode of a tspan, are not drawn, what a filter blurs in its own colors is
 * blurred without blend modes, and PDF/A-1 has none. It throws for a file that
 * nests what it draws more than 48 deep, or that draws more than 4,000,000 path
 * operations again, by use elements, markers, clip paths and masks, or reads
 * more than 20,000,000 characters of attributes again for them, or whose PNG and
 * BMP pictures have more than 50,000,000 pixels.
 */
public class SVGImage implements Drawable {
    float x = 0f;
    float y = 0f;
    float w = 0f;       // SVG width
    float h = 0f;       // SVG height
    String viewBox = "";
    String preserveAspectRatio = "";
    private boolean inUnits = false;    // A size in a unit such as mm, and no viewBox

    List<SVGPath> paths = null;
    /** The URI opened when the image is clicked. */
    protected String uri = null;
    /** The destination key used by the GoTo action. */
    protected String key = null;
    private String language = null;
    private String actualText = null;
    private String altDescription = null;
    private Font font = null;
    private Font boldFont = null;
    // The italic, bold italic and monospace fonts Markdown gives the image,
    // with its regular and bold ones, so that its text keeps the style the
    // SVG asks for in the fonts of the document (setMarkdownFonts)
    private Font italicFont = null;
    private Font boldItalicFont = null;
    private Font monoFont = null;

    // While the file is read: the elements by their ids, the clip paths of
    // the image, and the elements drawn again by a use element or as a
    // marker, which are not drawn inside themselves.
    private Map<String, XMLNode> ids;
    private List<SVGPath> clipShapes = new ArrayList<SVGPath>();
    private Set<XMLNode> reusing;
    private boolean blended = false;    // Something in the element being read is blended with what is outside it
    private Set<XMLNode> drawing;       // The element being drawn and those it is in
    private long reused = 0;
    private long counted = 0;
    private long attributeText = 0;     // The characters of attributes counted by MAX_ATTRIBUTE_TEXT
    private String[] useSize = null;    // The width and the height of the use element of the element drawn next
    private double[] marker = null;     // The viewport of the marker drawn next, in its user space
    private boolean clipping = false;   // A text of a clip path is read, for each element it clips
    private Map<XMLNode, Switch> switchOf;
    private Map<XMLNode, Switch> testOf;
    private List<Switch> switches = new ArrayList<Switch>();
    private Map<SVGPattern.TileKey, SVGPattern.Tile> tileOf;    // What the patterns draw, while the file is read
    private Map<String, ImageData> pictureOf;   // By their href, null for one that is not drawn
    private Map<XMLNode, ImageData> pictureOfNode;      // The same by their elements
    private int tspans = 0;             // How deep the tspan is whose pattern is read
    private long pixels = 0;            // Those SVGPicture.MAX_PIXELS limits
    // The pieces of the shadings of its gradients, SVGGradient.MAX_IMAGE_PIECES at most
    private final int[] shadingPieces = {0};
    private final int[] drawnPieces = {0};      // The same, with those of its texts, as it is drawn
    // What its patterns draw, whose paths are among the clip paths, and the
    // forms of those drawn since drawOn
    private final List<SVGPattern.Tile> tiles = new ArrayList<SVGPattern.Tile>();
    private Map<SVGPattern.Tile, PageForm> drawnTiles;
    boolean inTile = false;     // A tile is being drawn, which can be outside the image
    private Map<String, SVGFilter> filters;     // By their ids, null for one that is not drawn
    // The filters of the filter properties, by the property and what else its
    // functions depend on: the color, its alpha and the font size
    private Map<List<Object>, SVGFilter> functions;
    // The paths of the textPath elements, as they are and reversed, null for none
    private Map<XMLNode, SVGCurve> curves;
    private Map<XMLNode, SVGCurve> reversedCurves;
    // What the filters draw, once it is drawn, the pictures of them, and what
    // SVGRaster.MAX_WORK limits
    Map<SVGPath, List<SVGFilterDraw.Part>> filtered = null;
    Map<String, ImageData> filterPictures;
    long filterWork = 0;
    // The new colors that filters give what is drawn, and the texts in them,
    // placed as the others are
    SVGRecolor recolorings = null;
    List<SVGPath> recoloredTexts = new ArrayList<SVGPath>();
    // The elements drawn again, by use elements and as markers, at most: a
    // use of a group of uses, and so on, draws ten to the power of the
    // number of groups, as an XML of entities in entities does.
    static final long MAX_REUSED = 1000000;
    // The path operations drawn again, by use elements and as markers, and
    // written for the clip paths of what is drawn, at most: a use of a path of N
    // operations was N operations for each element counted by the limit above,
    // 506 MB for a file of 200 KB, and a clip path of N operations is read for
    // every element it clips and written for every path in it, 800 MB of page
    // for 320 KB (review of 30 October 2026). The operations of a file drawn
    // once are not counted: they grow with the file.
    static final long MAX_OPERATIONS = 4000000;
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
    static final long MAX_ATTRIBUTE_TEXT = 20000000;
    // How deep the elements being drawn may nest, by groups, use elements and
    // markers, a state on the stack for each: a chain of use elements is flat in
    // the file, so the limit of the XML parser does not see it, and each level
    // is a call. The number is the same in the four ports and leaves every one
    // of them room on a stack of 512 KB, where a level takes 7.8 KB of a debug
    // build of Swift (review of 30 October 2026).
    static final int MAX_DEPTH = 48;

    /**
     * Used to embed SVG images in the PDF document.
     *
     * @param filePath the file path.
     * @throws Exception if exception occurred.
     */
    public SVGImage(String filePath) throws Exception {
        try (InputStream stream = new BufferedInputStream(new FileInputStream(filePath))) {
            read(stream);
        }
    }

    /**
     * Used to embed SVG images in the PDF document.
     *
     * @param stream the input stream.
     * @throws Exception if exception occurred.
     */
    public SVGImage(InputStream stream) throws Exception {
        read(stream);
    }

    // The elements whose content is not drawn where it is, but used by other
    // elements, which PDFjet does not draw.
    private static final Set<String> TEMPLATES = new HashSet<String>(Arrays.asList(
            "defs", "clipPath", "mask", "pattern", "symbol",
            "marker", "linearGradient", "radialGradient"));

    private void read(InputStream stream) throws Exception {
        paths = new ArrayList<SVGPath>();
        XMLNode document;
        try {
            document = XMLParser.parseSkippingDoctype(stream);
        } catch (XMLException e) {
            throw new Exception("parsing SVG: " + e.getMessage(), e);
        }
        ids = new HashMap<String, XMLNode>();
        reusing = new HashSet<XMLNode>();
        drawing = new HashSet<XMLNode>();
        switchOf = new HashMap<XMLNode, Switch>();
        testOf = new HashMap<XMLNode, Switch>();
        tileOf = new HashMap<SVGPattern.TileKey, SVGPattern.Tile>();
        pictureOf = new HashMap<String, ImageData>();
        pictureOfNode = new HashMap<XMLNode, ImageData>();
        filters = new HashMap<String, SVGFilter>();
        functions = new HashMap<List<Object>, SVGFilter>();
        curves = new HashMap<XMLNode, SVGCurve>();
        reversedCurves = new HashMap<XMLNode, SVGCurve>();
        // The first element of an id, in the order of the document, is the
        // one it names, as getElementById finds it: an element in a group
        // before another of its id, not the one less deep. A stack, not
        // recursion.
        SVGStyleSheet rules = new SVGStyleSheet(document);
        List<XMLNode> elements = new ArrayList<XMLNode>();
        elements.add(document);
        while (!elements.isEmpty()) {
            XMLNode element = elements.remove(elements.size() - 1);
            String id = element.getAttribute("id");
            if (id != null && !ids.containsKey(id)) {
                ids.put(id, element);
            }
            if (element.getLocalName().equals("style")) {
                rules.add(SVGStyleSheet.parse(element.getText()));
            }
            List<XMLNode> children = element.getChildren();
            for (int i = children.size() - 1; i >= 0; i--) {
                elements.add(children.get(i));
            }
        }
        SVGState svg = new SVGState();
        svg.paints = gradientColors(ColorMap.SVG_COLORS, rules);
        svg.gradients = SVGGradient.readGradients(ids, ColorMap.SVG_COLORS, rules);
        svg.patterns = SVGPattern.readPatterns(ids);
        List<SVGState> stack = new ArrayList<SVGState>();
        stack.add(svg);
        boolean[] root = {true};
        draw(document, ColorMap.SVG_COLORS, rules, stack, root, false);
        if (blended) {      // With what is in the image, not with the page under it
            isolate(0);
        }
        processPaths(paths);
        ids = null;
        reusing = null;
        drawing = null;
        tileOf = null;
        pictureOf = null;
        pictureOfNode = null;
        filters = null;
        functions = null;
        curves = null;
        reversedCurves = null;
    }

    // Returns the colors the gradients are drawn in, by their ids: the mean
    // of the colors of their stops, or of the stops of the gradient they name
    // with href when they have none. A gradient without stops is none, and
    // is left out.
    private Map<String, Integer> gradientColors(ColorMap colorMap, SVGStyleSheet rules) {
        Map<String, Integer> colors = new HashMap<String, Integer>();
        Map<XMLNode, Stops> read = new HashMap<XMLNode, Stops>();
        for (Map.Entry<String, XMLNode> entry : ids.entrySet()) {
            XMLNode gradient = entry.getValue();
            // Up to ten gradients along the hrefs, which may go round in a circle.
            for (int i = 0; i < 10 && gradient != null && isGradient(gradient); i++) {
                Stops stops = read.get(gradient);
                if (stops == null) {
                    stops = gradientStops(gradient, colorMap, rules);
                    read.put(gradient, stops);
                }
                if (stops.found) {
                    colors.put(entry.getKey(), stops.color);
                    break;
                }
                gradient = stops.next;
            }
        }
        return colors;
    }

    // What a gradient itself says of its color: the mean of its stops, if it
    // has any, and the gradient its href names.
    private static class Stops {
        int color = 0;
        boolean found = false;
        XMLNode next = null;
    }

    // Reads the gradient, once however many gradients name it: N gradients
    // that name one of N stops were N x N stops read, 50 s for 3.4 MB (review
    // of 30 October 2026).
    private Stops gradientStops(XMLNode gradient, ColorMap colorMap, SVGStyleSheet rules) {
        long r = 0;
        long g = 0;
        long b = 0;
        int count = 0;
        for (XMLNode stop : gradient.getChildren()) {
            if (!stop.getLocalName().equals("stop")) {
                continue;
            }
            SVGState state = new SVGState();
            state.fill = Color.black;   // stop-color is black unless given
            String color = stop.getAttribute("stop-color");
            if (color != null) {
                state.setProperty(colorMap, "fill", color);
            }
            for (String[] declaration : stopDeclarations(stop, rules)) {
                if (declaration[0].equals("stop-color")) {
                    state.setProperty(colorMap, "fill", declaration[1]);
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
        stops.next = ids.get(href(gradient));
        return stops;
    }

    // Returns the declarations for a stop: those of the rules for it, and then
    // those of its style.
    static List<String[]> stopDeclarations(XMLNode stop, SVGStyleSheet rules) {
        List<String[]> declarations = new ArrayList<String[]>();
        for (SVGStyleSheet.Rule rule : rules.forElement(stop)) {
            declarations.addAll(rule.declarations);
        }
        declarations.addAll(SVGState.parseDeclarations(attribute(stop, "style")));
        return declarations;
    }

    static boolean isGradient(XMLNode node) {
        String name = node.getLocalName();
        return name.equals("linearGradient") || name.equals("radialGradient");
    }

    // Returns the attribute of the element, or an empty value.
    private static String attribute(XMLNode node, String name) {
        String value = node.getAttribute(name);
        return (value == null) ? "" : value;
    }

    // Returns the id that the href of an element names, #id, or null.
    static String href(XMLNode node) {
        String href = hrefValue(node);
        return (href.length() > 1 && href.charAt(0) == '#') ? href.substring(1) : null;
    }

    // Returns the element that the href of a gradient or a pattern names, or null
    // for none, found once however many of them it is in the hrefs of: an href
    // can be megabytes, which were copied for each.
    static XMLNode hrefElement(Map<String, XMLNode> ids, Map<XMLNode, XMLNode> hrefs, XMLNode node) {
        if (!hrefs.containsKey(node)) {
            hrefs.put(node, ids.get(href(node)));
        }
        return hrefs.get(node);
    }

    // Returns the href of an element, with or without the xlink prefix, or an
    // empty value.
    private static String hrefValue(XMLNode node) {
        String href = null;
        for (Map.Entry<String, String> attribute : node.getAttributes().entrySet()) {
            String name = attribute.getKey();
            if (name.equals("href") || href == null && name.endsWith(":href")) {
                href = attribute.getValue();
            }
        }
        return (href == null) ? "" : SVGState.trim(href);
    }

    // Counts an element drawn again, and throws when there are too many.
    private void countReused() {
        if (++reused > MAX_REUSED) {
            throw new IllegalArgumentException(
                    "The SVG draws more than " + MAX_REUSED + " elements again, with use elements or markers.");
        }
    }

    // Counts operations drawn again or written again, and throws when there
    // are too many.
    private void countOperations(long count) {
        counted += count;
        if (counted > MAX_OPERATIONS) {
            throw new IllegalArgumentException("The SVG draws more than " + MAX_OPERATIONS
                    + " path operations again, with use elements, markers, clip paths or masks.");
        }
    }

    // Counts the characters of the attributes of an element read again, and
    // throws when there are too many.
    private void countAttributes(XMLNode node) {
        for (Map.Entry<String, String> attribute : node.getAttributes().entrySet()) {
            String name = attribute.getKey();
            String value = attribute.getValue();
            if (name.equals("d") || name.equals("points")) {
                // Path data: a quarter of its characters
                attributeText += value.codePointCount(0, value.length()) / 4;
                continue;
            }
            if (name.endsWith("href") && node.getLocalName().equals("image")) {
                continue;   // The data of a picture, which is read once
            }
            attributeText += 4 + name.codePointCount(0, name.length()) + value.codePointCount(0, value.length());
        }
        if (attributeText > MAX_ATTRIBUTE_TEXT) {
            throw new IllegalArgumentException("The SVG reads more than " + MAX_ATTRIBUTE_TEXT
                    + " characters of attributes again, with use elements, markers, clip paths or masks.");
        }
    }

    // Returns the operations written for the clip paths of one path, and of
    // a run of a text.
    private static int clipOperations(List<SVGPath> clips) {
        int count = 0;
        if (clips != null) {
            for (SVGPath clip : clips) {
                count += clip.operations.size() + clip.glyphs;
            }
        }
        return count;
    }

    // The error of elements nested too deep.
    private static IllegalArgumentException depthError() {
        return new IllegalArgumentException(
                "The SVG nests elements, use elements and markers more than " + MAX_DEPTH + " deep.");
    }

    // Draws the element, then the ones in it, in the order of the document. An
    // element that is used, by a use element or as a marker, is drawn even where
    // it is a template, as a symbol or a marker is.
    private void draw(XMLNode node, ColorMap colorMap, SVGStyleSheet rules,
            List<SVGState> stack, boolean[] root, boolean used) throws Exception {
        int before = paths.size();
        boolean outer = blended;
        blended = false;
        SVGBlend own = new SVGBlend();
        SVGState masked = drawElement(node, colorMap, rules, stack, root, used, own);
        if (masked != null && masked.filter != null && paths.size() > before) {
            addFilter(masked, before, colorMap, rules);
        }
        if (masked != null && masked.mask != null && paths.size() > before) {
            mask(masked, before, colorMap, rules, stack, root);
        }
        if (own.isolates && blended) {
            isolate(before);
            blended = false;
        }
        if (own.opacity != 1f) {
            fade(own.opacity, before);
        }
        if (own.mode != null && blend(own.mode, before)) {
            blended = true;
        }
        blended = blended || outer;
    }

    // Returns those of the paths since before that paint something.
    private List<SVGPath> paintedSince(int before) {
        List<SVGPath> painted = new ArrayList<SVGPath>();
        for (SVGPath path : paths.subList(before, paths.size())) {
            if (path.group != null || path.text != null || path.picture != null
                    || path.fill != Color.transparent || path.stroke != Color.transparent) {
                painted.add(path);
            }
        }
        return painted;
    }

    // Makes the paths since before one group, and returns it.
    private SVGPath groupSince(int before) {
        List<SVGPath> drawn = paths.subList(before, paths.size());
        List<SVGPath> group = new ArrayList<SVGPath>(drawn);
        clipShapes.addAll(group);
        drawn.clear();
        SVGPath path = newGroup(group);
        paths.add(path);
        return path;
    }

    // Makes the paths since before, some of which are blended, a group in which
    // they are blended with one another alone, unless they are one already: that
    // of a filter or a mask.
    private void isolate(int before) {
        if (paths.size() == before) {
            return;
        }
        SVGPath first = paths.get(before);
        if (paths.size() == before + 1 && first.isolated && first.blend == null) {
            return;
        }
        groupSince(before).isolated = true;
    }

    // Blends what an element drew, the paths since before, as one: a shape of only
    // a fill or only a stroke by itself, and anything else as a group. It returns
    // false when nothing was drawn.
    private boolean blend(BlendMode mode, int before) {
        List<SVGPath> painted = paintedSince(before);
        if (painted.isEmpty()) {
            return false;
        }
        SVGPath path = painted.get(painted.size() - 1);
        boolean one = painted.size() == 1 && path.blend == null && path.text == null;
        if (one && path.group == null && path.picture == null) {
            one = (path.fill == Color.transparent || path.stroke == Color.transparent)
                    && path.pattern == null && path.strokePattern == null;
        }
        if (!one) {
            path = groupSince(before);
            path.isolated = true;
        }
        path.blend = mode;
        return true;
    }

    // Makes what an element drew, the paths since before, a group that its filter
    // draws.
    private void addFilter(SVGState state, int before, ColorMap colorMap, SVGStyleSheet rules) {
        SVGFilter filter = filterOf(state, colorMap, rules);
        if (filter == null) {
            return;
        }
        List<SVGPath> drawn = paths.subList(before, paths.size());
        List<SVGPath> group = new ArrayList<SVGPath>(drawn);
        clipShapes.addAll(group);
        SVGPath path = newGroup(group);
        path.choices = state.choices;
        path.clips = state.clips;
        path.isolated = blended;
        path.filter = new SVGFilterDraw.ElementFilter(filter, state.matrix, state.viewport);
        countOperations(filter.steps.size() + clipOperations(state.clips));
        drawn.clear();
        paths.add(path);
    }

    // Returns the filter of the element whose state it is, read once, or null for
    // none, or for one that is not there or is not drawn.
    private SVGFilter filterOf(SVGState state, ColorMap colorMap, SVGStyleSheet rules) {
        String id = SVGState.urlId(state.filter);
        if (id == null) {
            if (state.filter == null) {
                return null;
            }
            List<Object> key = Arrays.<Object>asList(state.filter, state.color, state.colorAlpha, state.fontSize);
            if (!functions.containsKey(key)) {
                functions.put(key, SVGFilter.functions(colorMap, state));
            }
            return functions.get(key);
        }
        if (!filters.containsKey(id)) {
            XMLNode node = ids.get(id);
            filters.put(id, (node != null && node.getLocalName().equals("filter"))
                    ? SVGFilter.read(node, colorMap, rules) : null);
        }
        return filters.get(id);
    }

    // Fades what an element drew, the paths since before, by its opacity: more
    // than one as one group, so that shapes that overlap fade as one, and one by
    // its own. A shape with a fill and a stroke is one here, and its stroke shows
    // half of the fill under it: a group for each would make a chart of
    // thousands of circles several times larger.
    private void fade(float opacity, int before) {
        if (paintedSince(before).size() > 1) {
            groupSince(before);
        }
        for (SVGPath path : paths.subList(before, paths.size())) {
            path.opacity *= opacity;
            path.fillAlpha *= opacity;
            path.strokeAlpha *= opacity;
            if (path.fillAlpha == 0f) {
                path.fill = Color.transparent;
            }
            if (path.strokeAlpha == 0f) {
                path.stroke = Color.transparent;
            }
            if (path.text != null) {
                for (SVGText.Run run : path.text.runs) {
                    run.fillAlpha *= opacity;
                    run.strokeAlpha *= opacity;
                }
            }
        }
    }

    // Returns the path of an element that is drawn as one group.
    private static SVGPath newGroup(List<SVGPath> group) {
        SVGPath path = new SVGPath();
        path.operations = new ArrayList<PathOp>();
        path.group = group;
        return path;
    }

    // Draws the element for draw, and returns its state when it has a mask or a
    // filter, or null, and sets own to how what it draws is composited.
    private SVGState drawElement(XMLNode node, ColorMap colorMap, SVGStyleSheet rules,
            List<SVGState> stack, boolean[] root, boolean used, SVGBlend own) throws Exception {
        if (stack.size() + tspans > MAX_DEPTH) {
            throw depthError();
        }
        drawing.add(node);
        String name = node.getLocalName();
        if (!reusing.isEmpty()) {
            countReused();
            countAttributes(node);
        }
        Map<String, String> attributes = new HashMap<String, String>();
        List<String> order = new ArrayList<String>();
        for (Map.Entry<String, String> attribute : node.getAttributes().entrySet()) {
            // The attributes of no namespace: xlink:href, xml:space and the
            // namespaces' own declarations, xmlns:..., are not read.
            if (attribute.getKey().indexOf(':') == -1) {
                attributes.put(attribute.getKey(), attribute.getValue());
                order.add(attribute.getKey());
            }
        }
        SVGState state = elementState(stack.get(stack.size() - 1), colorMap, rules, node, attributes, order);
        if (TEMPLATES.contains(name) && !used) {
            state.hidden = true;
        }
        state.choices = withLanguage(node, state.choices);
        own.opacity = state.opacity;
        own.isolates = state.opacity != 1f || state.clipPath != null || state.mask != null || state.filter != null
                || "isolate".equals(state.isolation);
        if (!name.equals("marker")) {   // It is not blended, as in a browser
            own.mode = SVGBlend.MODES.get(state.blend);
            own.isolates = own.isolates || own.mode != null;
        }
        state.opacity = 1f;
        if (state.clipPath != null && !state.hidden) {
            clip(state, colorMap, rules, stack.size() + tspans);
        }
        SVGState masked = (state.mask != null || state.filter != null) ? new SVGState(state) : null;
        String[] size = useSize;
        useSize = null;
        double[] viewport = marker;
        marker = null;
        if (name.equals("svg") && root[0]) {
            root[0] = false;
            this.w = parseLength(attribute(attributes, "width"));
            this.h = parseLength(attribute(attributes, "height"));
            // viewbox in lower case when there is no viewBox, as an HTML
            // page's parser reads an inline svg, whose files keep it
            this.viewBox = attributes.containsKey("viewBox")
                    ? attribute(attributes, "viewBox") : attribute(attributes, "viewbox");
            this.preserveAspectRatio = attribute(attributes, "preserveAspectRatio");
            this.inUnits = this.viewBox.isEmpty() && this.w > 0f && this.h > 0f
                    && (hasUnit(attribute(attributes, "width")) || hasUnit(attribute(attributes, "height")));
            double[] box = SVGState.parseNumbers(this.viewBox);
            state.viewport = (box != null && box.length == 4)
                    ? new double[] {box[2], box[3]} : new double[] {this.w, this.h};
            if (this.inUnits) {
                state.viewport = new double[] {this.w/PIXEL, this.h/PIXEL};
            }
        } else if (name.equals("svg") || name.equals("symbol") && used) {
            enterViewport(state, attributes, size);
        } else if (viewport != null) {
            if (state.overflow == null) {
                state.overflow = "hidden";
            }
            if (!state.hidden && state.clipsOverflow()) {
                clipToViewport(state, viewport[0], viewport[1], viewport[2], viewport[3]);
            }
        }
        stack.add(state);

        if (name.equals("text")) {
            if (!state.hidden) {
                addText(node, colorMap, rules, stack, root, state, attributes);
            }
            stack.remove(stack.size() - 1);
            drawing.remove(node);
            return masked;
        }
        if (name.equals("use")) {
            XMLNode target = ids.get(href(node));
            // A use of an element being drawn, one the use is in, is a
            // circular reference, which SVG 1.1 section 5.6 makes an error,
            // and is not drawn.
            if (target != null && !state.hidden && !reusing.contains(target) && !drawing.contains(target)) {
                // The element is drawn as a child of the use element, moved
                // by its x and y.
                SVGState parent = new SVGState(state);
                parent.matrix = SVGState.multiply(state.matrix, new double[] {
                        1, 0, 0, 1, number(attributes, "x"), number(attributes, "y")});
                stack.add(parent);
                reusing.add(target);
                useSize = new String[] {attribute(attributes, "width"), attribute(attributes, "height")};
                draw(target, colorMap, rules, stack, root, true);
                reusing.remove(target);
                stack.remove(stack.size() - 1);
            }
            stack.remove(stack.size() - 1);
            drawing.remove(node);
            return masked;
        }
        List<PathOp> operations = shapeOperations(name, attributes);
        int count = reusing.isEmpty() ? 0 : operations.size();
        if (!state.hidden && !operations.isEmpty()) {
            count += clipOperations(state.clips) + ((state.dashArray != null) ? state.dashArray.length : 0);
        }
        countOperations(count);
        if (name.equals("line")) {
            state = new SVGState(state);
            state.fill = Color.transparent;     // A line has no inside to fill
            state.fillCurrent = false;
            state.fillPattern = null;
        }
        List<double[]> vertices = null;
        if (!state.hidden && !state.invisible && !operations.isEmpty()
                && (state.markerStart != null || state.markerMid != null || state.markerEnd != null)
                && (name.equals("path") || name.equals("line") || name.equals("polyline") || name.equals("polygon"))) {
            vertices = vertices(operations);    // Before addPath moves the points
        }
        if (name.equals("image")) {
            addPicture(state, attributes, node);
        }
        addPath(state, operations, colorMap, rules, stack, root);
        if (vertices != null) {
            drawMarkers(state, vertices, colorMap, rules, stack, root);
        }

        if (name.equals("switch")) {
            drawSwitch(node, colorMap, rules, stack, root);
        } else {
            for (XMLNode child : node.getChildren()) {
                draw(child, colorMap, rules, stack, root, false);
            }
        }
        stack.remove(stack.size() - 1);
        drawing.remove(node);
        return masked;
    }

    // Returns the value of the attribute, or an empty one for an attribute
    // that is not given.
    private static String attribute(Map<String, String> attributes, String name) {
        String value = attributes.get(name);
        return (value == null) ? "" : value;
    }

    // The elements PDFjet draws, and a switch can choose.
    private static final Set<String> DRAWN = new HashSet<String>(Arrays.asList(
            "a", "circle", "ellipse", "g", "image", "line", "path", "polygon",
            "polyline", "rect", "svg", "switch", "text", "use"));

    // Returns true when a switch can draw the element: one PDFjet draws,
    // which asks for no extension, as PDFjet has none.
    private static boolean isSwitchable(XMLNode node) {
        return DRAWN.contains(node.getLocalName()) && node.getAttribute("requiredExtensions") == null;
    }

    // A switch element: the children it can draw, up to the first with no
    // systemLanguage, which is drawn when none before it is, and the languages
    // of each, null for no systemLanguage. A PDF has no reader's language, so
    // the language is that of the PDF, and an image is read before it is known:
    // each child is read, and the one that is drawn is chosen in drawOn.
    private static final class Switch {
        final List<XMLNode> children = new ArrayList<XMLNode>();
        final List<List<String>> languages = new ArrayList<List<String>>();
        int chosen = -1;    // The child drawn in the language of the PDF, or -1

        // The test of the systemLanguage of an element: a switch of the one child.
        Switch(List<String> languages) {
            this.languages.add(languages);
        }

        Switch(XMLNode node) {
            for (XMLNode child : node.getChildren()) {
                if (!isSwitchable(child)) {
                    continue;
                }
                children.add(child);
                String value = child.getAttribute("systemLanguage");
                if (value == null) {
                    languages.add(null);
                    break;  // Nothing after it can be drawn
                }
                languages.add(languages(value));
            }
        }

        // Chooses the first child that has the language, or no systemLanguage.
        void choose(String language) {
            chosen = -1;
            for (int i = 0; i < languages.size(); i++) {
                List<String> list = languages.get(i);
                if (list == null || list.contains(language)) {
                    chosen = i;
                    return;
                }
            }
        }
    }

    // The child of a switch that an element is in.
    static final class Choice {
        private final Switch of;
        private final int child;

        Choice(Switch of, int child) {
            this.of = of;
            this.child = child;
        }

        boolean isChosen() {
            return of.chosen == child;
        }
    }

    // Returns the primary subtags of the languages of a systemLanguage, a list
    // split by commas. That of an empty one has none: it matches no language,
    // as SVG says.
    private static List<String> languages(String value) {
        List<String> languages = new ArrayList<String>();
        for (String language : value.split(",", -1)) {
            if (!language.trim().isEmpty()) {
                languages.add(primaryLanguage(language));
            }
        }
        return languages;
    }

    // Returns the primary subtag of a language, en-US's en, in lower case, and
    // en for no language.
    private static String primaryLanguage(String language) {
        if (language == null) {
            return "en";
        }
        language = language.trim();
        int dash = language.indexOf('-');
        if (dash != -1) {
            language = language.substring(0, dash);
        }
        return language.isEmpty() ? "en" : language.toLowerCase(Locale.ROOT);
    }

    // Returns the choices of an element with the test of its systemLanguage, by
    // the rule of a switch. It is the same test each time the element is drawn,
    // so the number of them is that of the file.
    private List<Choice> withLanguage(XMLNode node, List<Choice> choices) {
        String value = node.getAttribute("systemLanguage");
        if (value == null) {
            return choices;
        }
        Switch test = testOf.get(node);
        if (test == null) {
            test = new Switch(languages(value));
            testOf.put(node, test);
            switches.add(test);
        }
        return withChoice(choices, new Choice(test, 0));
    }

    // Returns the choices with one more, in a new list, as a state never changes
    // them in place.
    private static List<Choice> withChoice(List<Choice> choices, Choice choice) {
        List<Choice> with = (choices == null) ? new ArrayList<Choice>() : new ArrayList<Choice>(choices);
        with.add(choice);
        return with;
    }

    // Reads the children of the switch that may be drawn. A switch that is drawn
    // again by a use element is the same switch, so the number of switches is
    // that of the file.
    private void drawSwitch(XMLNode node, ColorMap colorMap, SVGStyleSheet rules,
            List<SVGState> stack, boolean[] root) throws Exception {
        Switch choice = switchOf.get(node);
        if (choice == null) {
            choice = new Switch(node);
            switchOf.put(node, choice);
            switches.add(choice);
        }
        SVGState state = stack.get(stack.size() - 1);
        List<Choice> choices = state.choices;
        for (int i = 0; i < choice.children.size(); i++) {
            state.choices = withChoice(choices, new Choice(choice, i));
            draw(choice.children.get(i), colorMap, rules, stack, root, false);
        }
    }

    // Places the texts of the paths, in the fonts of the PDF of the page.
    private void placeTexts(List<SVGPath> paths, Page page) {
        for (SVGPath path : paths) {
            if (path.text != null) {
                path.text.choose();
                for (SVGText.Run run : path.text.runs) {
                    run.font = fontOf(run, page);
                }
                path.text.place();
            }
        }
    }

    // Returns the paths drawn in the language of the PDF, those in a child of a
    // switch that is not chosen left out.
    private List<SVGPath> chosenPaths(String language) {
        if (switches.isEmpty()) {
            return paths;
        }
        String primary = primaryLanguage(language);
        for (Switch choice : switches) {
            choice.choose(primary);
        }
        return chosen(paths);
    }

    // Returns the paths that are chosen, and those of the elements with a mask
    // and of their masks.
    static List<SVGPath> chosen(List<SVGPath> paths) {
        List<SVGPath> chosen = new ArrayList<SVGPath>(paths.size());
        for (SVGPath path : paths) {
            if (!path.isChosen()) {
                continue;
            }
            if (path.group != null) {
                SVGPath group = newGroup(chosen(path.group));
                group.opacity = path.opacity;
                group.choices = path.choices;
                // A group without a mask still has none
                group.mask = (path.mask != null) ? chosen(path.mask) : null;
                group.maskAlpha = path.maskAlpha;
                group.blend = path.blend;
                group.isolated = path.isolated;
                group.clips = path.clips;
                group.filter = path.filter;
                path = group;
            }
            chosen.add(path);
        }
        return chosen;
    }

    // Returns the state of an element whose parent has the given one: its
    // presentation attributes, in their order, then the rules of the style
    // sheet for it, the least specific first, then its style attribute, and its
    // transform.
    static SVGState elementState(SVGState parent, ColorMap colorMap, SVGStyleSheet rules, XMLNode node,
            Map<String, String> attributes, List<String> order) {
        SVGState state = new SVGState(parent);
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
        for (String name : order) {
            if (name.equals("mix-blend-mode") || name.equals("isolation")) {
                continue;   // Properties of CSS, which are no attributes
            }
            state.setProperty(colorMap, name, attributes.get(name));
        }
        for (SVGStyleSheet.Rule rule : rules.forElement(node)) {
            for (String[] declaration : rule.declarations) {
                state.setProperty(colorMap, declaration[0], declaration[1]);
            }
        }
        for (String[] declaration : SVGState.parseDeclarations(attribute(attributes, "style"))) {
            state.setProperty(colorMap, declaration[0], declaration[1]);
        }
        if ("inherit".equals(state.overflow)) {
            // What an element has unless given
            state.overflow = (parent.overflow != null) ? parent.overflow : "visible";
        }
        if ("inherit".equals(state.blend)) {
            state.blend = parent.blend;
        }
        if ("inherit".equals(state.isolation)) {
            state.isolation = parent.isolation;
        }
        state.opacity *= state.ownOpacity;
        String transform = attributes.get("transform");
        if (transform != null) {
            double[] matrix = SVGState.parseTransform(transform);
            if (matrix != null) {
                state.matrix = SVGState.multiply(parent.matrix, matrix);
            }
        }
        return state;
    }

    // How far the control points of the cubic curve that draws a quarter of a
    // circle are from its ends, for a radius of 1.
    private static final double KAPPA = 0.5522847498307936;

    // Builds the PDF path operations of a shape.
    static class ShapeBuilder {
        List<PathOp> operations = new ArrayList<PathOp>();
        double x0;  // The start of the subpath
        double y0;

        void moveTo(double x, double y) {
            x0 = x;
            y0 = y;
            operations.add(new PathOp('M', (float) x, (float) y));
        }

        void lineTo(double x, double y) {
            operations.add(new PathOp('L', (float) x, (float) y));
        }

        void curveTo(double x1, double y1, double x2, double y2, double x, double y) {
            PathOp op = new PathOp('C');
            op.setCubicPoints((float) x1, (float) y1, (float) x2, (float) y2, (float) x, (float) y);
            operations.add(op);
        }

        void closePath() {
            operations.add(new PathOp('Z', (float) x0, (float) y0));
        }

        // Adds the ellipse as four cubic curves, from its right end.
        void ellipse(double cx, double cy, double rx, double ry) {
            double kx = KAPPA*rx;
            double ky = KAPPA*ry;
            moveTo(cx + rx, cy);
            curveTo(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry);
            curveTo(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy);
            curveTo(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry);
            curveTo(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy);
            closePath();
        }
    }

    // Returns the PDF path operations of an element that draws a path or a
    // basic shape, in its user space, and none for another element or a shape
    // of no size.
    private static List<PathOp> shapeOperations(String name, Map<String, String> attributes) {
        ShapeBuilder b = new ShapeBuilder();
        if (name.equals("path")) {
            List<PathOp> operations = SVG.toPDF(SVG.getOperations(attribute(attributes, "d")));
            // Path data starts with a moveto; data that does not is in error
            // from its start, and SVG 1.1 section 8.3.2 draws it up to there.
            if (!operations.isEmpty() && operations.get(0).cmd != 'M') {
                return new ArrayList<PathOp>();
            }
            return operations;
        } else if (name.equals("rect")) {
            double x = number(attributes, "x");
            double y = number(attributes, "y");
            double w = number(attributes, "width");
            double h = number(attributes, "height");
            if (w <= 0.0 || h <= 0.0) {
                return b.operations;
            }
            // A radius that is not given is the other one, and neither is
            // more than half the side.
            double[] rx = radius(attribute(attributes, "rx"));
            double[] ry = radius(attribute(attributes, "ry"));
            if (rx == null) {
                rx = ry;
            }
            if (ry == null) {
                ry = rx;
            }
            double rx0 = Math.min((rx == null) ? 0.0 : rx[0], w/2.0);
            double ry0 = Math.min((ry == null) ? 0.0 : ry[0], h/2.0);
            if (rx0 <= 0.0 || ry0 <= 0.0) {
                b.moveTo(x, y);
                b.lineTo(x + w, y);
                b.lineTo(x + w, y + h);
                b.lineTo(x, y + h);
                b.closePath();
                return b.operations;
            }
            double kx = KAPPA*rx0;
            double ky = KAPPA*ry0;
            b.moveTo(x + rx0, y);
            b.lineTo(x + w - rx0, y);
            b.curveTo(x + w - rx0 + kx, y, x + w, y + ry0 - ky, x + w, y + ry0);
            b.lineTo(x + w, y + h - ry0);
            b.curveTo(x + w, y + h - ry0 + ky, x + w - rx0 + kx, y + h, x + w - rx0, y + h);
            b.lineTo(x + rx0, y + h);
            b.curveTo(x + rx0 - kx, y + h, x, y + h - ry0 + ky, x, y + h - ry0);
            b.lineTo(x, y + ry0);
            b.curveTo(x, y + ry0 - ky, x + rx0 - kx, y, x + rx0, y);
            b.closePath();
        } else if (name.equals("circle")) {
            double r = number(attributes, "r");
            if (r <= 0.0) {
                return b.operations;
            }
            b.ellipse(number(attributes, "cx"), number(attributes, "cy"), r, r);
        } else if (name.equals("ellipse")) {
            double rx = number(attributes, "rx");
            double ry = number(attributes, "ry");
            if (rx <= 0.0 || ry <= 0.0) {
                return b.operations;
            }
            b.ellipse(number(attributes, "cx"), number(attributes, "cy"), rx, ry);
        } else if (name.equals("line")) {
            b.moveTo(number(attributes, "x1"), number(attributes, "y1"));
            b.lineTo(number(attributes, "x2"), number(attributes, "y2"));
        } else if (name.equals("polyline") || name.equals("polygon")) {
            double[] points = SVGState.parseNumbers(attribute(attributes, "points"));
            if (points == null || points.length < 4) {
                return b.operations;    // Drawn as far as it can be read, which is not a line
            }
            b.moveTo(points[0], points[1]);
            for (int i = 2; i + 1 < points.length; i += 2) {
                b.lineTo(points[i], points[i + 1]);
            }
            if (name.equals("polygon")) {
                b.closePath();
            }
        }
        return b.operations;
    }

    // Returns a coordinate or a size of a shape.
    private static double number(Map<String, String> attributes, String name) {
        return SVGState.parseCoordinate(attribute(attributes, name));
    }

    // Reads the rx or the ry of a rectangle; it returns null when it is not
    // given, is auto or is not a length of zero or more.
    private static double[] radius(String value) {
        value = SVGState.trim(value);
        if (value.isEmpty() || value.equals("auto")) {
            return null;
        }
        Float length = SVGState.parseLength(value);
        if (length == null || length < 0f || value.endsWith("%")) {
            return null;
        }
        return new double[] {(double) length};
    }

    // Adds the operations of a path or a shape to the image, in the space of
    // the svg element, with what the state draws them with, unless they draw
    // nothing: a shape in <defs> or of no size, or with neither a fill nor a
    // stroke.
    private void addPath(SVGState state, List<PathOp> operations, ColorMap colorMap, SVGStyleSheet rules,
            List<SVGState> stack, boolean[] root) throws Exception {
        double[] m = state.matrix;
        double det = m[0]*m[3] - m[1]*m[2];
        if (state.hidden || state.invisible || operations.isEmpty() || det == 0.0) {
            return;
        }
        SVGPath path = new SVGPath();
        path.operations = operations;
        path.fill = state.fillCurrent ? state.color : state.fill;
        path.stroke = state.strokeCurrent ? state.color : state.stroke;
        path.fillAlpha = state.drawnFillAlpha();
        path.strokeAlpha = state.drawnStrokeAlpha();
        // A fill of a gradient: its shading, or its one color, at the opacity of
        // its stops, in the space of the shape as it is before it is moved
        if (state.fillGradient != null && !state.fillCurrent && path.fill != Color.transparent) {
            SVGGradient.Fill f = state.fillGradient.fill(state, operations, 0.0, shadingPieces);
            if (f != null) {
                if (f.solid) {
                    path.fill = f.color;
                } else {
                    path.gradient = f;
                }
                path.fillAlpha = (float) (((double) path.fillAlpha)*f.alpha);
            }
        }
        if (state.strokeGradient != null && !state.strokeCurrent && path.stroke != Color.transparent
                && state.strokeWidth > 0f) {
            double reach = strokeReach(state.strokeWidth, state.miterLimit);
            SVGGradient.Fill f = state.strokeGradient.fill(state, operations, reach, shadingPieces);
            if (f != null) {
                if (f.solid) {
                    path.stroke = f.color;
                } else {
                    path.strokeGradient = f;
                }
                path.strokeAlpha = (float) (((double) path.strokeAlpha)*f.alpha);
            }
        }
        if (state.fillPattern != null) {
            SVGPattern.Fill f = patternFill(state.fillPattern, state, operations, colorMap, rules, stack, root);
            if (f != null) {
                path.pattern = f;
                path.fill = Color.black;    // Not drawn: the pattern is
                path.fillAlpha = state.fillOpacity*state.opacity;
            }
        }
        if (state.strokePattern != null && state.strokeWidth > 0f) {
            SVGPattern.Fill f = patternFill(state.strokePattern, state, operations, colorMap, rules, stack, root);
            if (f != null) {
                path.strokePattern = f;
                path.stroke = Color.black;
                path.strokeAlpha = state.strokeOpacity*state.opacity;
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
        double scale = Math.sqrt(Math.abs(det));
        path.strokeWidth = (float) (((double) state.strokeWidth)*scale);
        path.evenOdd = state.evenOdd;
        path.lineCap = state.lineCap;
        path.lineJoin = state.lineJoin;
        path.miterLimit = state.miterLimit;
        path.strokeFirst = state.strokeFirst;
        if (state.dashArray != null) {
            path.dashArray = new float[state.dashArray.length];
            for (int i = 0; i < path.dashArray.length; i++) {
                path.dashArray[i] = (float) (((double) state.dashArray[i])*scale);
            }
            path.dashOffset = (float) (((double) state.dashOffset)*scale);
        }
        path.clips = state.clips;
        path.choices = state.choices;
        transform(m, operations);
        paths.add(path);
    }

    // Moves the points of the operations by the matrix.
    static void transform(double[] m, List<PathOp> operations) {
        if (SVGState.isIdentity(m)) {
            return;
        }
        for (PathOp op : operations) {
            float[] point = transform(m, op.x, op.y);
            op.x = point[0];
            op.y = point[1];
            if (op.cmd == 'C') {
                point = transform(m, op.x1, op.y1);
                op.x1 = point[0];
                op.y1 = point[1];
                point = transform(m, op.x2, op.y2);
                op.x2 = point[0];
                op.y2 = point[1];
            }
        }
    }

    // The attributes of no namespace of the element, and their order.
    private static Map<String, String> attributes(XMLNode node, List<String> order) {
        Map<String, String> attributes = new HashMap<String, String>();
        for (Map.Entry<String, String> attribute : node.getAttributes().entrySet()) {
            if (attribute.getKey().indexOf(':') == -1) {
                attributes.put(attribute.getKey(), attribute.getValue());
                order.add(attribute.getKey());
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
    private void clip(SVGState state, ColorMap colorMap, SVGStyleSheet rules, int depth) throws Exception {
        XMLNode clipPath = ids.get(state.clipPath);
        if (clipPath == null || !clipPath.getLocalName().equals("clipPath")
                || SVGState.trim(attribute(clipPath, "clipPathUnits")).equals("objectBoundingBox")) {
            return;
        }
        countAttributes(clipPath);
        SVGState base = new SVGState();
        base.matrix = state.matrix;
        List<String> order = new ArrayList<String>();
        Map<String, String> attributes = attributes(clipPath, order);
        base = elementState(base, colorMap, rules, clipPath, attributes, order);
        base.hidden = false;    // A clipPath element is not displayed anyway
        SVGPath clip = new SVGPath();
        clip.operations = new ArrayList<PathOp>();
        List<List<PathOp>> shapes = new ArrayList<List<PathOp>>();
        List<SVGPath> texts = new ArrayList<SVGPath>();
        int read = 0;   // What is read of the texts
        for (XMLNode child : clipPath.getChildren()) {
            countAttributes(child);
            order = new ArrayList<String>();
            attributes = attributes(child, order);
            SVGState shape = elementState(base, colorMap, rules, child, attributes, order);
            XMLNode node = child;
            String name = child.getLocalName();
            if (name.equals("use")) {
                XMLNode target = ids.get(href(child));
                if (target == null) {
                    continue;
                }
                countAttributes(target);
                shape.matrix = SVGState.multiply(shape.matrix, new double[] {
                        1, 0, 0, 1, number(attributes, "x"), number(attributes, "y")});
                order = new ArrayList<String>();
                attributes = attributes(target, order);
                shape = elementState(shape, colorMap, rules, target, attributes, order);
                node = target;
                name = target.getLocalName();
            }
            if (shape.hidden || shape.invisible) {
                continue;
            }
            if (name.equals("text")) {
                clipping = true;
                // No stack: a text of a clip path has no pattern to read
                SVGText text = readText(node, colorMap, rules, null, null, shape, attributes, depth);
                clipping = false;
                read += text.operations();
                double[] m = shape.matrix;
                if (text.clips() && m[0]*m[3] - m[1]*m[2] != 0.0) {
                    SVGPath part = new SVGPath();
                    part.operations = new ArrayList<PathOp>();
                    part.text = text;
                    texts.add(part);
                }
                continue;
            }
            List<PathOp> operations = shapeOperations(name, attributes);
            if (operations.isEmpty()) {
                continue;
            }
            transform(shape.matrix, operations);
            shapes.add(operations);
            clip.evenOdd = shape.clipEvenOdd;
        }
        for (List<PathOp> operations : shapes) {
            if (shapes.size() > 1) {
                clip.evenOdd = false;
                if (area(operations) < 0.0) {
                    operations = reversed(operations);
                }
            }
            clip.operations.addAll(operations);
        }
        countOperations(clipPath.getChildren().size() + clip.operations.size() + read);
        if (shapes.isEmpty() && !texts.isEmpty()) {
            clip.parts = texts;
            clip.glyphs = read;
            clipShapes.addAll(texts);
        }
        if (clip.operations.isEmpty() && clip.parts == null) {
            state.hidden = true;
            return;
        }
        addClip(state, clip);
    }

    // Makes what an element drew, the paths since before, a group that its mask
    // fades: what the mask element draws, in the user space of the element,
    // inside its x, y, width and height, by its luminosity, or by its alpha for a
    // mask-type of alpha. A mask that is not there, or that is being drawn, is
    // left out; one that draws nothing hides the element. The mask is read again
    // for each element it masks, and counted as an element drawn again is. The
    // bounding box of an element with text is not known until its fonts are: a
    // mask in objectBoundingBox units is then not cut to its x, y, width and
    // height, and one whose content is in those units is left out.
    private void mask(SVGState state, int before, ColorMap colorMap, SVGStyleSheet rules,
            List<SVGState> stack, boolean[] root) throws Exception {
        XMLNode node = ids.get(state.mask);
        if (node == null || !node.getLocalName().equals("mask") || reusing.contains(node) || drawing.contains(node)) {
            return;
        }
        List<SVGPath> drawn = paths.subList(before, paths.size());
        List<SVGPath> group = new ArrayList<SVGPath>(drawn);
        SVGState base = stateOf(node, state, colorMap, rules);
        Map<String, String> attributes = attributes(node, new ArrayList<String>());
        boolean maskAlpha = base.maskAlpha;
        boolean userSpace = SVGState.trim(attribute(attributes, "maskUnits")).equals("userSpaceOnUse");
        boolean inBox = SVGState.trim(attribute(attributes, "maskContentUnits")).equals("objectBoundingBox");
        double[] box = null;    // The x, y, width and height of the bounding box, or null
        if (!userSpace || inBox) {
            List<PathOp> operations = new ArrayList<PathOp>();
            if (addOperations(group, operations)) {
                countOperations(operations.size());
                box = boundingBox(operations, state.matrix);
            }
        }
        if (inBox && box == null) {
            return;
        }
        boolean known = box != null;
        double x = 0.0;
        double y = 0.0;
        double w = 0.0;
        double h = 0.0;
        if (userSpace) {
            double[] viewport = state.viewport;
            x = viewportLength(attribute(attributes, "x"), viewport[0], -0.1*viewport[0]);
            y = viewportLength(attribute(attributes, "y"), viewport[1], -0.1*viewport[1]);
            w = viewportLength(attribute(attributes, "width"), viewport[0], 1.2*viewport[0]);
            h = viewportLength(attribute(attributes, "height"), viewport[1], 1.2*viewport[1]);
            known = viewport[0] > 0.0 && viewport[1] > 0.0 || w > 0.0 && h > 0.0;
        } else if (known) {
            x = box[0] + SVGGradient.fraction(attribute(attributes, "x"), -0.1)*box[2];
            y = box[1] + SVGGradient.fraction(attribute(attributes, "y"), -0.1)*box[3];
            w = SVGGradient.fraction(attribute(attributes, "width"), 1.2)*box[2];
            h = SVGGradient.fraction(attribute(attributes, "height"), 1.2)*box[3];
        }
        drawn.clear();
        if (known) {
            if (!(w > 0.0 && h > 0.0)) {
                return;     // Nothing is inside the mask
            }
            clipToViewport(base, x, y, w, h);
        }
        if (inBox) {
            base.matrix = SVGState.multiply(base.matrix, new double[] {box[2], 0, 0, box[3], box[0], box[1]});
            base.viewport = new double[] {1.0, 1.0};
        }
        List<SVGPath> mask = drawApart(node, base, colorMap, rules, stack, root);
        if (mask.isEmpty()) {
            return;
        }
        clipShapes.addAll(group);
        clipShapes.addAll(mask);
        SVGPath path = newGroup(group);
        path.choices = state.choices;
        path.mask = mask;
        path.maskAlpha = maskAlpha;
        path.isolated = blended;
        paths.add(path);
    }

    // Returns the state of a mask or a pattern element, which inherits from the
    // elements it is in, not from the one it is used by. Such an element is not
    // displayed, and is itself neither moved, faded, clipped nor masked, as a
    // browser has it.
    private SVGState stateOf(XMLNode node, SVGState state, ColorMap colorMap, SVGStyleSheet rules) {
        SVGState base = new SVGState();
        base.paints = state.paints;
        base.gradients = state.gradients;
        base.patterns = state.patterns;
        base.choices = state.choices;
        base.viewport = state.viewport;
        List<XMLNode> elements = rules.withAncestors(node);
        countOperations(elements.size());
        for (XMLNode element : elements) {
            countAttributes(element);
            List<String> order = new ArrayList<String>();
            Map<String, String> attributes = attributes(element, order);
            base = elementState(base, colorMap, rules, element, attributes, order);
        }
        base.hidden = false;
        base.opacity = 1f;
        base.matrix = state.matrix;
        return base;
    }

    // Returns what the children of the element draw in the state, which is not
    // added to the image.
    private List<SVGPath> drawApart(XMLNode node, SVGState state, ColorMap colorMap, SVGStyleSheet rules,
            List<SVGState> stack, boolean[] root) throws Exception {
        int before = paths.size();
        boolean outer = blended;
        blended = false;
        stack.add(state);
        reusing.add(node);
        for (XMLNode child : node.getChildren()) {
            draw(child, colorMap, rules, stack, root, false);
        }
        reusing.remove(node);
        stack.remove(stack.size() - 1);
        if (blended) {      // With what is in it alone
            isolate(before);
        }
        blended = outer;
        List<SVGPath> drawn = paths.subList(before, paths.size());
        List<SVGPath> apart = new ArrayList<SVGPath>(drawn);
        drawn.clear();
        return apart;
    }

    // Returns how a shape is filled with the pattern, or null when it is not
    // drawn with it, as one that is being drawn is not in itself.
    private SVGPattern.Fill patternFill(SVGPattern p, SVGState state, List<PathOp> operations, ColorMap colorMap,
            SVGStyleSheet rules, List<SVGState> stack, boolean[] root) throws Exception {
        if (reusing.contains(p.node) || drawing.contains(p.node)) {
            return null;
        }
        SVGPattern.Fill f = p.fill(state.matrix, state.viewport, operations);
        if (f == null) {
            return null;
        }
        double[] viewport = state.viewport;
        if (p.viewBox != null) {
            viewport = new double[] {p.viewBox[2], p.viewBox[3]};
        } else if (p.contentInBox) {
            viewport = new double[] {1.0, 1.0};
        }
        f.tile = readTile(p, f.scale(), viewport, state, colorMap, rules, stack, root);
        return f;
    }

    // Reads what the pattern draws in a tile, as large as it is in the image or
    // up to twice as large: its points are written in hundredths, and one tile is
    // then that of shapes of about the same size.
    private SVGPattern.Tile readTile(SVGPattern p, double size, double[] viewport, SVGState state,
            ColorMap colorMap, SVGStyleSheet rules, List<SVGState> stack, boolean[] root) throws Exception {
        double scale = 1.0;
        // The last bits of a size differ by the machine, as those of a sine do
        while (scale*1.000001 < size) {
            scale = scale*2.0;
        }
        while (scale/2.0*1.000001 >= size) {
            scale = scale/2.0;
        }
        SVGPattern.TileKey key = new SVGPattern.TileKey(p.node, scale, viewport);
        SVGPattern.Tile tile = tileOf.get(key);
        if (tile != null) {
            return tile;
        }
        SVGState base = stateOf(p.node, state, colorMap, rules);
        base.matrix = new double[] {scale, 0, 0, scale, 0, 0};
        base.viewport = viewport;
        base.choices = null;
        tile = new SVGPattern.Tile(drawApart(p.node, base, colorMap, rules, stack, root), base.matrix);
        clipShapes.addAll(tile.paths);
        tiles.add(tile);
        tileOf.put(key, tile);
        return tile;
    }

    // Returns the picture of the href of an image element, read once however many
    // elements have it, or null for one that is not drawn: a file or an address
    // outside the SVG, which PDFjet does not open, or data that is not a PNG,
    // JPEG or BMP file it can read.
    private ImageData readPicture(String href) {
        if (pictureOf.containsKey(href)) {
            return pictureOf.get(href);
        }
        ImageData data = null;
        byte[] buf = SVGPicture.dataOf(href);
        long count = (buf == null) ? -1 : SVGPicture.pixelsOf(buf);
        if (count >= 0) {
            pixels += count;
            if (pixels > SVGPicture.MAX_PIXELS) {
                throw new IllegalArgumentException(
                        "The pictures of the SVG have more than " + SVGPicture.MAX_PIXELS + " pixels.");
            }
            try {
                data = new ImageData(buf, false);
            } catch (Exception e) {
                data = null;    // One that cannot be read is left out
            }
        }
        pictureOf.put(href, data);
        return data;
    }

    // Adds the picture of an image element: in its x, y, width and height, one of
    // which is in proportion to the other when it is not given, or its pixels
    // when neither is, as its preserveAspectRatio fits it there. A JPEG is turned
    // as its Exif orientation says.
    private void addPicture(SVGState state, Map<String, String> attributes, XMLNode node) {
        double[] m = state.matrix;
        if (state.hidden || state.invisible || m[0]*m[3] - m[1]*m[2] == 0.0) {
            return;
        }
        // By the element too: an href can be megabytes
        if (!pictureOfNode.containsKey(node)) {
            pictureOfNode.put(node, readPicture(hrefValue(node)));
        }
        ImageData data = pictureOfNode.get(node);
        if (data == null) {
            return;
        }
        double across = data.pixelWidth;
        double down = data.pixelHeight;
        if (data.orientation >= 5) {
            across = data.pixelHeight;
            down = data.pixelWidth;
        }
        String width = SVGPicture.givenLength(attribute(attributes, "width"));
        String height = SVGPicture.givenLength(attribute(attributes, "height"));
        double x = viewportLength(attribute(attributes, "x"), state.viewport[0], 0.0);
        double y = viewportLength(attribute(attributes, "y"), state.viewport[1], 0.0);
        double w = viewportLength(width, state.viewport[0], -1.0);
        double h = viewportLength(height, state.viewport[1], -1.0);
        if (width.isEmpty()) {
            w = across;
            if (!height.isEmpty()) {
                w = h*across/down;
            }
        }
        if (height.isEmpty()) {
            h = w*down/across;
        }
        if (!(w > 0.0 && h > 0.0)) {
            return;
        }
        double[] fit = fit(new double[] {0, 0, across, down}, w, h, attribute(attributes, "preserveAspectRatio"));
        double tx = fit[2];
        double ty = fit[3];
        across = across*fit[0];
        down = down*fit[1];
        SVGState drawn = new SVGState(state);
        // Sliced, by more than rounding, and cut off whatever its overflow, as in a browser
        if (across > w*1.000001 || down > h*1.000001) {
            clipToViewport(drawn, x, y, w, h);
        }
        ShapeBuilder b = new ShapeBuilder();
        b.moveTo(x + tx, y + ty);
        b.lineTo(x + tx + across, y + ty);
        b.lineTo(x + tx + across, y + ty + down);
        b.lineTo(x + tx, y + ty + down);
        b.closePath();
        countOperations(b.operations.size() + clipOperations(drawn.clips));
        transform(m, b.operations);
        SVGPath path = new SVGPath();
        path.operations = b.operations;     // Its bounding box
        path.fillAlpha = state.opacity;
        path.clips = drawn.clips;
        path.choices = state.choices;
        path.picture = new SVGPicture(data, SVGState.multiply(m, new double[] {across, 0, 0, down, x + tx, y + ty}));
        paths.add(path);
    }

    // Takes the operations back to the user space of the matrix, and returns
    // their bounding box there, its x, y, width and height, or null for one of
    // no width or height.
    private static double[] boundingBox(List<PathOp> operations, double[] matrix) {
        if (matrix[0]*matrix[3] - matrix[1]*matrix[2] == 0.0) {
            return null;
        }
        transform(SVGGradient.inverse(matrix), operations);
        double[] b = SVGGradient.bounds(operations);
        if (b == null || !(b[2] > b[0] && b[3] > b[1])) {
            return null;
        }
        return new double[] {b[0], b[1], b[2] - b[0], b[3] - b[1]};
    }

    // Adds copies of the operations of the paths, and of those in the elements
    // with a mask among them, or returns false when there is a text, whose size
    // is not known before its font is.
    private static boolean addOperations(List<SVGPath> paths, List<PathOp> operations) {
        for (SVGPath path : paths) {
            if (path.text != null) {
                return false;
            }
            for (PathOp op : path.operations) {
                PathOp moved = new PathOp(op.cmd);
                moved.setCubicPoints(op.x1, op.y1, op.x2, op.y2, op.x, op.y);
                operations.add(moved);
            }
            if (path.group != null && !addOperations(path.group, operations)) {
                return false;
            }
        }
        return true;
    }

    // Adds the clip path to those of the element.
    private void addClip(SVGState state, SVGPath clip) {
        clipShapes.add(clip);
        List<SVGPath> clips = (state.clips == null) ? new ArrayList<SVGPath>() : new ArrayList<SVGPath>(state.clips);
        clips.add(clip);
        state.clips = clips;
    }

    // Sets the user space of a nested svg element, or of a symbol a use
    // element draws: moved by its x and y, and its viewBox fitted to its width
    // and height, which the use element may give, and which are those of the
    // viewport it is in unless given; a percentage is of that viewport. A
    // viewBox or a size of nothing draws nothing. What is drawn is clipped to
    // the viewport, as hidden is the overflow of these elements unless given
    // or inherit, the value of the parent; a viewport of no known size clips nothing.
    private void enterViewport(SVGState state, Map<String, String> attributes, String[] size) {
        if (state.overflow == null) {
            state.overflow = "hidden";
        }
        String width = (size != null && !size[0].isEmpty()) ? size[0] : attribute(attributes, "width");
        String height = (size != null && !size[1].isEmpty()) ? size[1] : attribute(attributes, "height");
        double w = viewportLength(width, state.viewport[0], state.viewport[0]);
        double h = viewportLength(height, state.viewport[1], state.viewport[1]);
        double vx = viewportLength(attribute(attributes, "x"), state.viewport[0], 0.0);
        double vy = viewportLength(attribute(attributes, "y"), state.viewport[1], 0.0);
        double[] m = {1, 0, 0, 1, vx, vy};
        double[] box = SVGState.parseNumbers(attribute(attributes, "viewBox"));
        boolean fitted = box != null && box.length == 4;
        // A viewport of no known size, of an svg element with neither a size
        // nor a viewBox, leaves the viewBox as it is.
        if (fitted && w == 0.0 && width.isEmpty()) {
            w = box[2];
        }
        if (fitted && h == 0.0 && height.isEmpty()) {
            h = box[3];
        }
        if (fitted && (box[2] <= 0.0 || box[3] <= 0.0)
                || !width.isEmpty() && w <= 0.0 || !height.isEmpty() && h <= 0.0) {
            state.hidden = true;
            return;
        }
        if (!state.hidden && w > 0.0 && h > 0.0 && state.clipsOverflow()) {
            clipToViewport(state, vx, vy, w, h);
        }
        if (!fitted) {
            state.viewport = new double[] {w, h};
            state.matrix = SVGState.multiply(state.matrix, m);
            return;
        }
        double[] fit = fit(box, w, h, attribute(attributes, "preserveAspectRatio"));
        m = SVGState.multiply(m, new double[] {fit[0], 0, 0, fit[1], fit[2], fit[3]});
        m = SVGState.multiply(m, new double[] {1, 0, 0, 1, -box[0], -box[1]});
        state.viewport = new double[] {box[2], box[3]};
        state.matrix = SVGState.multiply(state.matrix, m);
    }

    // Returns the scales and the move, sx, sy, tx and ty, that fit a viewBox to a
    // viewport of the width and the height, as its preserveAspectRatio says.
    static double[] fit(double[] box, double w, double h, String aspect) {
        double sx = w/box[2];
        double sy = h/box[3];
        double tx = 0.0;
        double ty = 0.0;
        List<String> fields = SVGState.fields(aspect);
        if (!fields.isEmpty() && fields.get(0).equals("defer")) {
            fields = fields.subList(1, fields.size());
        }
        String align = fields.isEmpty() ? "xMidYMid" : fields.get(0);
        if (!align.equals("none")) {
            sx = Math.min(sx, sy);
            if (fields.size() > 1 && fields.get(1).equals("slice")) {
                sx = Math.max(w/box[2], h/box[3]);
            }
            sy = sx;
            // The value is read in bytes of UTF-8, as the Go port reads it.
            byte[] bytes = Util.utf8(align);
            if (bytes.length != 8) {
                bytes = "xMidYMid".getBytes(StandardCharsets.US_ASCII);
            }
            tx = alignOffset(new String(bytes, 1, 3, StandardCharsets.ISO_8859_1), 1f)*(w - box[2]*sx);
            ty = alignOffset(new String(bytes, 5, 3, StandardCharsets.ISO_8859_1), 1f)*(h - box[3]*sy);
        }
        return new double[] {sx, sy, tx, ty};
    }

    // Clips the element to the rectangle, in the user space it is in before it
    // enters its viewport.
    private void clipToViewport(SVGState state, double x, double y, double w, double h) {
        ShapeBuilder b = new ShapeBuilder();
        b.moveTo(x, y);
        b.lineTo(x + w, y);
        b.lineTo(x + w, y + h);
        b.lineTo(x, y + h);
        b.closePath();
        transform(state.matrix, b.operations);
        SVGPath clip = new SVGPath();
        clip.operations = b.operations;
        addClip(state, clip);
        countOperations(clip.operations.size());
    }

    // Reads an x, a y, a width or a height of a viewport, which may be a
    // percentage of the size of the one it is in, the given one if it has none.
    static double viewportLength(String value, double whole, double given) {
        value = SVGState.trim(value);
        if (value.isEmpty()) {
            return given;
        }
        if (value.endsWith("%")) {
            double number;
            try {
                number = SVGState.parseNumber(value.substring(0, value.length() - 1), false);
            } catch (NumberFormatException e) {
                return given;
            }
            if (Double.isNaN(number) || Double.isInfinite(number)) {
                return given;
            }
            return number*whole/100.0;
        }
        return SVGState.parseCoordinate(value);
    }

    // Returns twice the area of the path, its sign the way it goes round, by
    // the points of its lines and curves, and closed.
    private static double area(List<PathOp> operations) {
        double area = 0.0;
        double x0 = 0.0;
        double y0 = 0.0;
        double x = 0.0;
        double y = 0.0;
        for (PathOp op : operations) {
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
    private static List<PathOp> reversed(List<PathOp> operations) {
        List<PathOp> reversed = new ArrayList<PathOp>(operations.size());
        int start = 0;
        for (int end = 1; end <= operations.size(); end++) {
            if (end < operations.size() && operations.get(end).cmd != 'M') {
                continue;
            }
            PathOp last = operations.get(end - 1);
            reversed.add(new PathOp('M', last.x, last.y));
            for (int i = end - 1; i > start; i--) {
                PathOp op = operations.get(i);
                PathOp before = operations.get(i - 1);
                if (op.cmd == 'C') {
                    PathOp curve = new PathOp('C');
                    curve.setCubicPoints(op.x2, op.y2, op.x1, op.y1, before.x, before.y);
                    reversed.add(curve);
                } else {
                    reversed.add(new PathOp('L', before.x, before.y));
                }
            }
            start = end;
        }
        return reversed;
    }

    // Returns the vertices of the path, where its markers are drawn, in its
    // user space: x, y and the angle of the path there, in degrees, which is
    // halfway between the directions in and out of a vertex in the middle.
    private static List<double[]> vertices(List<PathOp> operations) {
        List<double[]> vertices = new ArrayList<double[]>();  // x, y, in x, in y, out x, out y
        double x = 0.0;
        double y = 0.0;
        int start = 0;      // The vertex where the subpath starts
        for (PathOp op : operations) {
            double[] in;
            double[] out;
            if (op.cmd == 'M' && op.inner) {
                // The moveto after Z: the next subpath starts at the vertex
                // the Z ends at, which goes on as the command after it does.
                if (!vertices.isEmpty()) {
                    start = vertices.size() - 1;
                    vertices.get(start)[4] = 0;
                    vertices.get(start)[5] = 0;
                }
                x = op.x;
                y = op.y;
                continue;
            } else if (op.cmd == 'M') {
                start = vertices.size();
                vertices.add(new double[] {op.x, op.y, 0, 0, 0, 0});
                x = op.x;
                y = op.y;
                continue;
            } else if (op.cmd == 'C') {
                out = direction(x, y, op.x1, op.y1, op.x2, op.y2, op.x, op.y);
                in = direction(op.x, op.y, op.x2, op.y2, op.x1, op.y1, x, y);
                in = new double[] {-in[0], -in[1]};
            } else {
                // A line, or Z, the line back to the start of the subpath.
                out = new double[] {op.x - x, op.y - y};
                in = out;
            }
            if (vertices.isEmpty()) {
                continue;
            }
            double[] last = vertices.get(vertices.size() - 1);
            if (last[4] == 0.0 && last[5] == 0.0) {
                last[4] = out[0];
                last[5] = out[1];
            }
            if (op.inner) {
                // A point inside an elliptical arc, which is one segment of
                // the path data, as SVG 1.1 section 11.6.2 has the vertices.
                x = op.x;
                y = op.y;
                continue;
            }
            vertices.add(new double[] {op.x, op.y, in[0], in[1], 0, 0});
            if (op.cmd == 'Z') {
                // The vertex that closes the subpath goes on as its start does.
                double[] first = vertices.get(start);
                double[] closing = vertices.get(vertices.size() - 1);
                closing[4] = first[4];
                closing[5] = first[5];
            }
            x = op.x;
            y = op.y;
        }
        List<double[]> result = new ArrayList<double[]>();
        for (double[] v : vertices) {
            double inLength = Math.hypot(v[2], v[3]);
            double outLength = Math.hypot(v[4], v[5]);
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
            result.add(new double[] {v[0], v[1], Math.atan2(dy, dx)*DEGREES});
        }
        return result;
    }

    // The degrees of a radian and the radians of a degree, which Java 8's
    // Math.toDegrees and toRadians computed in another order, and so in
    // another last bit than the other ports.
    private static final double DEGREES = 57.29577951308232;
    private static final double RADIANS = 0.017453292519943295;

    // Returns the direction from x, y to the first of the points that is not
    // there, as a curve leaves its start.
    private static double[] direction(double x, double y, double... points) {
        for (int i = 0; i + 1 < points.length; i += 2) {
            if (points[i] != x || points[i + 1] != y) {
                return new double[] {points[i] - x, points[i + 1] - y};
            }
        }
        return new double[] {0, 0};
    }

    // Draws the markers of a path at its vertices: the start marker at the
    // first, the end marker at the last and the mid marker at the others.
    private void drawMarkers(SVGState state, List<double[]> vertices, ColorMap colorMap,
            SVGStyleSheet rules, List<SVGState> stack, boolean[] root) throws Exception {
        int last = vertices.size() - 1;
        for (int i = 0; i <= last; i++) {
            if (i == 0) {
                drawMarker(state.markerStart, state, vertices.get(i), true, colorMap, rules, stack, root);
            }
            if (i > 0 && i < last) {
                drawMarker(state.markerMid, state, vertices.get(i), false, colorMap, rules, stack, root);
            }
            if (i == last) {
                drawMarker(state.markerEnd, state, vertices.get(i), false, colorMap, rules, stack, root);
            }
        }
    }

    // Draws the marker at the vertex: its refX, refY there, turned as its
    // orient says, and its viewBox fitted to its markerWidth and
    // markerHeight, which are in units of the stroke width unless its
    // markerUnits are userSpaceOnUse. A size of nothing draws nothing. What is
    // drawn is clipped to that viewport, as hidden is the overflow of a marker
    // unless given, and the viewport is where the viewBox fitted to it leaves it.
    private void drawMarker(String id, SVGState state, double[] vertex, boolean start, ColorMap colorMap,
            SVGStyleSheet rules, List<SVGState> stack, boolean[] root) throws Exception {
        XMLNode marker = (id == null) ? null : ids.get(id);
        if (marker == null || !marker.getLocalName().equals("marker") || reusing.contains(marker)) {
            return;
        }
        String orient = SVGState.trim(attribute(marker, "orient"));
        double angle = 0.0;
        if (orient.equals("auto")) {
            angle = vertex[2];
        } else if (orient.equals("auto-start-reverse")) {
            angle = start ? vertex[2] + 180.0 : vertex[2];
        } else {
            if (orient.endsWith("deg")) {
                orient = orient.substring(0, orient.length() - 3);
            }
            try {
                angle = SVGState.parseNumber(SVGState.trim(orient), false);
            } catch (NumberFormatException e) {
                angle = 0.0;
            }
            if (Double.isNaN(angle) || Double.isInfinite(angle)) {
                angle = 0.0;
            }
        }
        double units = SVGState.trim(attribute(marker, "markerUnits")).equals("userSpaceOnUse")
                ? 1.0 : state.strokeWidth;
        double width = markerSize(attribute(marker, "markerWidth"));
        double height = markerSize(attribute(marker, "markerHeight"));
        if (width == 0.0 || height == 0.0) {
            return;
        }
        double sx = 1.0;
        double sy = 1.0;
        double[] viewport = {0.0, 0.0, width, height};
        double[] box = SVGState.parseNumbers(attribute(marker, "viewBox"));
        if (box != null && box.length == 4) {
            if (box[2] <= 0.0 || box[3] <= 0.0) {
                return;     // A viewBox of no size draws nothing
            }
            double[] fit = fit(box, width, height, attribute(marker, "preserveAspectRatio"));
            sx = fit[0];
            sy = fit[1];
            viewport = new double[] {box[0] - fit[2]/sx, box[1] - fit[3]/sy, width/sx, height/sy};
        }
        double radians = angle*RADIANS;
        double cos = Math.cos(radians);
        double sin = Math.sin(radians);
        double[] m = SVGState.multiply(state.matrix, new double[] {cos, sin, -sin, cos, vertex[0], vertex[1]});
        m = SVGState.multiply(m, new double[] {units*sx, 0, 0, units*sy, 0, 0});
        m = SVGState.multiply(m, new double[] {
                1, 0, 0, 1, -SVGState.parseCoordinate(attribute(marker, "refX")),
                -SVGState.parseCoordinate(attribute(marker, "refY"))});
        // The marker inherits from the svg element, not from the path.
        SVGState base = new SVGState();
        base.paints = state.paints;
        base.gradients = state.gradients;
        base.patterns = state.patterns;
        base.clips = state.clips;
        base.choices = state.choices;
        base.matrix = m;
        stack.add(base);
        reusing.add(marker);
        this.marker = viewport;
        draw(marker, colorMap, rules, stack, root, true);
        reusing.remove(marker);
        stack.remove(stack.size() - 1);
    }

    // Reads the markerWidth or the markerHeight: 3 unless given.
    private static double markerSize(String value) {
        if (SVGState.trim(value).isEmpty()) {
            return 3.0;
        }
        double size = SVGState.parseCoordinate(value);
        return (size > 0.0) ? size : 0.0;
    }

    // Adds a text element, with its tspan elements, as the runs of its
    // characters.
    private void addText(XMLNode node, ColorMap colorMap, SVGStyleSheet rules, List<SVGState> stack, boolean[] root,
            SVGState state, Map<String, String> attributes) throws Exception {
        SVGText text = readText(node, colorMap, rules, stack, root, state, attributes, stack.size() + tspans);
        boolean empty = true;
        long count = 0;
        for (SVGText.Run run : text.runs) {
            if (!run.text.isEmpty()) {
                empty = false;
            }
            count += clipOperations(state.clips);
            if (!reusing.isEmpty()) {
                count += 1 + run.text.length();
            }
        }
        countOperations(count);
        double[] m = state.matrix;
        if (empty || m[0]*m[3] - m[1]*m[2] == 0.0) {
            return;
        }
        SVGPath path = new SVGPath();
        path.operations = new ArrayList<PathOp>();
        path.text = text;
        path.clips = state.clips;
        path.choices = state.choices;
        paths.add(path);
    }

    // Returns the text of a text element, as its runs.
    private SVGText readText(XMLNode node, ColorMap colorMap, SVGStyleSheet rules, List<SVGState> stack,
            boolean[] root, SVGState state, Map<String, String> attributes, int depth) throws Exception {
        SVGText text = new SVGText();
        text.matrix = state.matrix;
        text.viewport = state.viewport;
        addRuns(text, node, colorMap, rules, stack, root, state, attributes,
                new double[] {Double.NaN, Double.NaN, 0, 0}, depth);
        if (text.languages) {
            text.keepRuns();
        }
        text.collapseSpaces();
        return text;
    }

    // Adds the runs of a text or a tspan element. Its x, y, dx and dy apply to
    // its first character, which may be in a tspan in it; they are kept in
    // pending until then. A tspan counts as a level of the depth of the
    // elements.
    private void addRuns(SVGText text, XMLNode node, ColorMap colorMap, SVGStyleSheet rules, List<SVGState> stack,
            boolean[] root, SVGState state, Map<String, String> attributes, double[] pending, int depth)
            throws Exception {
        if (depth > MAX_DEPTH) {
            throw depthError();
        }
        if (clipping) {
            countOperations(1);
        }
        SVGText.Move move = new SVGText.Move(state.choices, new double[] {
                textLength(attribute(attributes, "x"), state.fontSize),
                textLength(attribute(attributes, "y"), state.fontSize),
                textLength(attribute(attributes, "dx"), state.fontSize),
                textLength(attribute(attributes, "dy"), state.fontSize)});
        move.applyTo(pending);
        text.moves.add(move);
        for (Object item : node.getContent()) {
            if (item instanceof String) {
                SVGText.Run run = new SVGText.Run();
                run.text = (String) item;
                run.x = pending[0];
                run.y = pending[1];
                run.dx = pending[2];
                run.dy = pending[3];
                pending[0] = Double.NaN;
                pending[1] = Double.NaN;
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
                run.fillAlpha = state.drawnFillAlpha();
                run.strokeAlpha = state.drawnStrokeAlpha();
                if ((state.fillPattern != null || state.strokePattern != null) && !state.invisible && !clipping) {
                    // The size of the text is known once its font is: until then,
                    // a box of about it is for how large the tile is read
                    ShapeBuilder b = new ShapeBuilder();
                    b.moveTo(0.0, 0.0);
                    b.lineTo(((double) state.fontSize)*0.5*(1 + run.text.codePointCount(0, run.text.length())),
                            (double) state.fontSize);
                    // The pattern is as deep as the tspan
                    int outer = tspans;
                    tspans = depth - stack.size();
                    if (state.fillPattern != null) {
                        SVGPattern.Fill f = patternFill(
                                state.fillPattern, state, b.operations, colorMap, rules, stack, root);
                        if (f != null) {
                            run.fillPattern = f;
                            run.fill = Color.black;     // Not drawn: the pattern is
                            run.fillAlpha = state.fillOpacity*state.opacity;
                        }
                    }
                    if (state.strokePattern != null && state.strokeWidth > 0f) {
                        SVGPattern.Fill f = patternFill(
                                state.strokePattern, state, b.operations, colorMap, rules, stack, root);
                        if (f != null) {
                            run.strokePattern = f;
                            if (run.stroke == Color.transparent) {
                                run.stroke = Color.black;   // Or the color after the pattern
                            }
                            run.strokeAlpha = state.strokeOpacity*state.opacity;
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
                text.moves = new ArrayList<SVGText.Move>();
                text.runs.add(run);
            } else {
                XMLNode child = (XMLNode) item;
                String name = child.getLocalName();
                if (!name.equals("tspan") && !name.equals("a")
                        && (!name.equals("textPath") || text.curve != null)) {
                    continue;   // A title or a desc is not drawn
                }
                if (!reusing.isEmpty() || clipping) {
                    countAttributes(child);
                }
                List<String> childOrder = new ArrayList<String>();
                Map<String, String> childAttributes = attributes(child, childOrder);
                SVGState childState = elementState(state, colorMap, rules, child, childAttributes, childOrder);
                childState.matrix = state.matrix;   // A tspan has no transform
                if (!clipping) {
                    text.languages = text.languages || child.getAttribute("systemLanguage") != null;
                    childState.choices = withLanguage(child, childState.choices);
                }
                if (childState.hidden) {
                    continue;
                }
                SVGCurve.Text curve = text.curve;
                if (name.equals("textPath")) {
                    text.curve = textCurve(child, childState.fontSize);
                    if (text.curve == null) {
                        continue;
                    }
                    childAttributes = new HashMap<String, String>();    // It has no x, y, dx and dy
                }
                addRuns(text, child, colorMap, rules, stack, root, childState, childAttributes,
                        pending, depth + 1);
                text.curve = curve;
            }
        }
    }

    // Returns the path of a textPath element and where its text starts on it, or
    // null for one with no path, whose text is not drawn: its path attribute, or
    // the shape its href names, with the transform of the shape.
    private SVGCurve.Text textCurve(XMLNode node, float fontSize) {
        boolean reversed = SVGState.trim(attribute(node, "side")).equals("right");
        String data = node.getAttribute("path");
        XMLNode source = (data != null) ? node : ids.get(href(node));
        if (source == null) {
            return null;
        }
        Map<XMLNode, SVGCurve> read = reversed ? reversedCurves : curves;
        if (!read.containsKey(source)) {
            String name = "path";
            Map<String, String> attributes = new HashMap<String, String>();
            if (data != null) {
                attributes.put("d", data);
            } else {
                name = source.getLocalName();
                attributes = attributes(source, new ArrayList<String>());
            }
            List<PathOp> operations = shapeOperations(name, attributes);
            double[] matrix = SVGState.parseTransform(attribute(attributes, "transform"));
            if (matrix != null) {
                transform(matrix, operations);
            }
            SVGCurve made = SVGCurve.of(reversed ? reversed(operations) : operations);
            if (made != null) {
                Float given = SVGState.parseLength(attribute(attributes, "pathLength"));
                if (given != null && given > 0f) {
                    made.given = (double) given;
                }
            }
            read.put(source, made);
        }
        SVGCurve curve = read.get(source);
        if (curve == null) {
            return null;
        }
        double start = 0.0;
        String offset = SVGState.trim(SVGPattern.shortValue(attribute(node, "startOffset")));
        if (offset.endsWith("%")) {
            try {
                start = SVGState.parseNumber(offset.substring(0, offset.length() - 1), false)/100.0*curve.length;
            } catch (NumberFormatException e) {
                start = 0.0;
            }
        } else {
            double value = textLength(offset, fontSize);
            if (!Double.isNaN(value)) {
                start = (curve.given > 0.0) ? value*curve.length/curve.given : value;
            }
        }
        return new SVGCurve.Text(curve, (Double.isInfinite(start) || Double.isNaN(start)) ? 0.0 : start);
    }

    // Reads the first length of an x, y, dx or dy of a text, which may be in
    // em of its font size, and returns NaN for none.
    static double textLength(String value, float fontSize) {
        List<String> fields = SVGState.fields(value.replace(',', ' '));
        if (fields.isEmpty()) {
            return Double.NaN;
        }
        String first = fields.get(0);
        try {
            double length;
            if (first.endsWith("em")) {
                length = SVGState.parseNumber(first.substring(0, first.length() - 2), false)*fontSize;
            } else if (first.endsWith("%")) {
                return Double.NaN;
            } else {
                Float points = SVGState.parseLength(first);
                if (points == null) {
                    return Double.NaN;
                }
                length = points;
            }
            return (Double.isInfinite(length)) ? Double.NaN : length;
        } catch (NumberFormatException e) {
            return Double.NaN;
        }
    }

    // Returns the point that the matrix takes the point to.
    static float[] transform(double[] m, float x, float y) {
        return new float[] {
            (float) (m[0]*x + m[2]*y + m[4]),
            (float) (m[1]*x + m[3]*y + m[5]),
        };
    }

    // A user unit of an svg element whose size is in a unit such as mm and
    // that has no viewBox, in points. Such a size is the size of its pixels,
    // 96 in an inch, and what is in it is drawn in those.
    private static final float PIXEL = 0.75f;

    // Returns true when the length has a unit that is not a pixel.
    private static boolean hasUnit(String value) {
        String text = SVGState.trim(value);
        for (String unit : SVGState.UNITS) {
            if (!unit.equals("px") && text.endsWith(unit)) {
                return true;
            }
        }
        return false;
    }

    // Returns the width or the height of the svg element in points, and 0 for
    // a length that PDFjet cannot read, a percentage among them, which leaves
    // the size to the viewBox.
    private static float parseLength(String value) {
        String text = SVGState.trim(value);
        float scale = 1f;
        for (int i = 0; i < SVGState.UNITS.length; i++) {
            if (text.endsWith(SVGState.UNITS[i])) {
                text = SVGState.trim(text.substring(0, text.length() - SVGState.UNITS[i].length()));
                scale = SVGState.POINTS[i];
                break;
            }
        }
        try {
            double number = SVGState.parseNumber(text, true);
            if (Double.isInfinite(number) || Double.isNaN(number)) {
                return 0f;
            }
            return ((float) number)*scale;
        } catch (NumberFormatException e) {
            return 0f;
        }
    }

    private void processPaths(List<SVGPath> paths) throws Exception {
        if (viewBox.isEmpty() && !inUnits) {
            return;
        }
        float[] box = new float[4];
        if (inUnits) {
            box[2] = w/PIXEL;
            box[3] = h/PIXEL;
        } else {
            double[] list = SVGState.parseNumbers(viewBox);
            if (list == null || list.length != 4) {
                throw new Exception("Invalid SVG viewBox \"" + viewBox + "\": four numbers are needed.");
            }
            for (int i = 0; i < 4; i++) {
                box[i] = (float) list[i];
            }
            if (box[2] <= 0f || box[3] <= 0f) {
                throw new Exception(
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
            w = h*box[2]/box[3];
        } else if (h == 0f) {
            h = w*box[3]/box[2];
        }

        // The viewBox is scaled to the size, and, unless preserveAspectRatio
        // is none, by the same factor across and down, as large as it fits
        // (meet) or as small as it covers (slice), and placed as it says, in
        // the middle by default.
        float sx = w/box[2];
        float sy = h/box[3];
        float tx = 0f;
        float ty = 0f;
        List<String> fields = SVGState.fields(preserveAspectRatio);
        if (!fields.isEmpty() && fields.get(0).equals("defer")) {
            fields.remove(0);
        }
        String align = "xMidYMid";
        if (!fields.isEmpty()) {
            align = fields.get(0);
        }
        boolean uniform = !align.equals("none") && sx != sy;
        if (uniform) {
            float scale = Math.min(sx, sy);
            if (fields.size() > 1 && fields.get(1).equals("slice")) {
                scale = Math.max(sx, sy);
            }
            sx = scale;
            sy = scale;
            // The value is read in bytes of UTF-8, as the Go port reads it.
            byte[] bytes = Util.utf8(align);
            if (bytes.length != 8) {
                bytes = "xMidYMid".getBytes(StandardCharsets.US_ASCII);
            }
            tx = alignOffset(new String(bytes, 1, 3, StandardCharsets.ISO_8859_1), w - box[2]*scale);
            ty = alignOffset(new String(bytes, 5, 3, StandardCharsets.ISO_8859_1), h - box[3]*scale);
        }
        float strokeScale = (float) Math.sqrt(((double) sx)*((double) sy));
        double[] fitted = {(double) (w/box[2]), 0, 0, (double) (h/box[3]),
                -((double) (box[0]*(w/box[2]))), -((double) (box[1]*(h/box[3])))};
        if (uniform) {
            fitted = new double[] {(double) sx, 0, 0, (double) sy,
                    ((double) (-box[0]*sx)) + ((double) tx), ((double) (-box[1]*sy)) + ((double) ty)};
        }
        for (SVGPattern.Tile tile : tiles) {
            tile.matrix = SVGState.multiply(fitted, tile.matrix);
        }
        List<SVGPath> all = new ArrayList<SVGPath>(paths);
        all.addAll(clipShapes);
        for (SVGPath path : all) {
            path.strokeWidth *= strokeScale;
            if (path.dashArray != null) {
                for (int i = 0; i < path.dashArray.length; i++) {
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
            for (SVGGradient.Fill gradient : new SVGGradient.Fill[] {path.gradient, path.strokeGradient}) {
                if (gradient != null) {
                    gradient.matrix = SVGState.multiply(fitted, gradient.matrix);
                }
            }
            path.transformPaints(fitted);
            for (PathOp op : path.operations) {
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
    private static float alignOffset(String align, float space) {
        if (align.equals("Min")) {
            return 0f;
        } else if (align.equals("Max")) {
            return space;
        }
        return space/2f;
    }

    /**
     * Sets the location of this SVG on the page.
     *
     * @param x the x coordinate of the top left corner of this box when drawn on the page.
     * @param y the y coordinate of the top left corner of this box when drawn on the page.
     * @return this SVG object.
     */
    public SVGImage setLocation(float x, float y) {
        this.x = x;
        this.y = y;
        return this;
    }

    // Has what the filters draw made again when it is drawn next.
    private void forgetFilters() {
        filtered = null;
        recolorings = null;
        recoloredTexts = new ArrayList<SVGPath>();
    }

    // Returns the recoloring of the steps, the same for the same ones, or null for
    // none.
    SVGRecolor recoloring(List<SVGRecolor.Step> steps) {
        if (steps.isEmpty()) {
            return null;
        }
        if (recolorings == null) {
            recolorings = new SVGRecolor(this, SVGRecolor.NONE);
        }
        SVGRecolor made = recolorings;      // Of no steps, and from there a step at a time
        for (int i = 0; i < steps.size(); i++) {
            SVGRecolor next = made.next.get(steps.get(i));
            if (next == null) {
                next = new SVGRecolor(this, new ArrayList<SVGRecolor.Step>(steps.subList(0, i + 1)));
                made.next.put(steps.get(i), next);
            }
            made = next;
        }
        return made;
    }

    /**
     * Scales the SVG image.
     *
     * @param factor the scale factor.
     * @return this SVGImage object.
     */
    public SVGImage scaleBy(float factor) {
        forgetFilters();
        double f = (double) factor;
        double[] scaled = {f, 0, 0, f, 0, 0};
        for (SVGPattern.Tile tile : tiles) {
            tile.matrix = SVGState.multiply(scaled, tile.matrix);
        }
        List<SVGPath> all = new ArrayList<SVGPath>(paths);
        all.addAll(clipShapes);
        for (SVGPath path : all) {
            path.strokeWidth *= factor;
            if (path.dashArray != null) {
                for (int i = 0; i < path.dashArray.length; i++) {
                    path.dashArray[i] *= factor;
                }
                path.dashOffset *= factor;
            }
            if (path.text != null) {
                double[] m = path.text.matrix;
                path.text.matrix = new double[] {
                        m[0]*factor, m[1]*factor, m[2]*factor, m[3]*factor, m[4]*factor, m[5]*factor};
            }
            for (SVGGradient.Fill gradient : new SVGGradient.Fill[] {path.gradient, path.strokeGradient}) {
                if (gradient != null) {
                    gradient.matrix = SVGState.multiply(scaled, gradient.matrix);
                }
            }
            path.transformPaints(scaled);
            for (PathOp op : path.operations) {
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

    /**
     * Sets the URI for the "click box" action.
     *
     * @param uri the URI.
     * @return this SVGImage object.
     */
    public SVGImage setURIAction(String uri) {
        this.uri = uri;
        return this;
    }

    /**
     * Sets the destination key for the action.
     *
     * @param key the destination name.
     * @return this SVGImage object.
     */
    public SVGImage setGoToAction(String key) {
        this.key = key;
        return this;
    }

    /**
     * Sets the alternate description of this image.
     *
     * @param altDescription the alternate description.
     * @return this SVGImage object.
     */
    public SVGImage setAltDescription(String altDescription) {
        this.altDescription = altDescription;
        return this;
    }

    /**
     * Sets the actual text of this image.
     *
     * @param actualText the actual text.
     * @return this SVGImage object.
     */
    public SVGImage setActualText(String actualText) {
        this.actualText = actualText;
        return this;
    }

    /**
     * Sets the language of this image.
     *
     * @param language the language, for example "en-US".
     * @return this SVGImage object.
     */
    public SVGImage setLanguage(String language) {
        this.language = language;
        return this;
    }

    /**
     * Sets the font of the text of the image, in place of the fonts PDFjet
     * carries: for the text of a language they do not have, such as Chinese,
     * or for a font of one's own.
     *
     * @param font the font.
     * @return this SVGImage object.
     */
    public SVGImage setFont(Font font) {
        forgetFilters();
        this.font = font;
        return this;
    }

    /**
     * Sets the font of the bold text of the image, whose font-weight is bold
     * or 600 or more, when a font is set with setFont; unless set, that font
     * draws the bold text too.
     *
     * @param font the bold font.
     * @return this SVGImage object.
     */
    public SVGImage setBoldFont(Font font) {
        forgetFilters();
        this.boldFont = font;
        return this;
    }

    // Gives the image the italic, bold italic and monospace fonts of a
    // Markdown document, with the regular and bold ones of setFont and
    // setBoldFont: its text in the document's fonts keeps the style the SVG
    // asks for, where the regular and bold ones alone drew all of it upright
    // (code review, 23 November 2026).
    void setMarkdownFonts(Font italic, Font boldItalic, Font mono) {
        forgetFilters();
        this.italicFont = italic;
        this.boldItalicFont = boldItalic;
        this.monoFont = mono;
    }

    // Returns the font of a run: of the fonts set, the monospace one for a
    // monospace family, the bold italic or italic one for italic text, the
    // bold one for a weight of 600 or more, each when it is set, or else the
    // one of setFont; with none set, the face of the fonts PDFjet carries of
    // its family, weight and style, from resources/fonts or the jar; when it
    // is in neither, it throws: the text is never drawn in a core font.
    Font fontOf(SVGText.Run run, Page page) {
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
            pdf.fail(new IllegalStateException("The text of an SVG on a page read from a PDF needs a font: "
                    + "set one with setFont, and add it to the page with addResource."));
        }
        Font bundled = BundledFonts.get(pdf, run.family, run.weight, run.italic);
        if (bundled == null) {
            pdf.fail(new IllegalStateException("The font "
                    + BundledFonts.fileName(run.family, run.weight, run.italic)
                    + " is not one of the fonts PDFjet carries, in resources/fonts or in PDFjet.jar: "
                    + "set a font with setFont."));
        }
        return bundled;
    }

    /**
     * Returns the width of the SVG image.
     *
     * @return the width of the SVG image.
     */
    public float getWidth() {
        return this.w;
    }

    // Whether a PDF can hold the points and the stroke width of the path
    // where it is drawn: a transform or a scale such as scale(1e30) can take
    // them out of its range, and such a path is not drawn.
    private boolean isWritable(SVGPath path, Page page) {
        if (!FastFloat.isWritable(path.strokeWidth)) {
            return false;
        }
        if (path.stroke != Color.transparent && path.dashArray != null) {
            for (float length : path.dashArray) {
                if (!FastFloat.isWritable(length)) {
                    return false;
                }
            }
            if (!FastFloat.isWritable(dashPhase(path))) {
                return false;
            }
        }
        return areWritable(path.operations, page) && clipsAreWritable(path.clips, page);
    }

    // Returns the dash offset as a PDF writes it, which is not below zero: an
    // offset below zero starts as far before the pattern, the same place as
    // that far from the end of the pattern (review of 30 October 2026).
    static float dashPhase(SVGPath path) {
        if (path.dashOffset >= 0f) {
            return path.dashOffset;
        }
        double sum = 0.0;
        for (float length : path.dashArray) {
            sum += length;
        }
        double phase = ((double) path.dashOffset) % sum;
        if (phase < 0.0) {
            phase += sum;
        }
        return (float) Math.abs(phase);
    }

    // Returns true when a PDF can hold the clip paths.
    boolean clipsAreWritable(List<SVGPath> clips, Page page) {
        if (clips != null) {
            for (SVGPath clip : clips) {
                if (!areWritable(clip.operations, page) || !partsAreWritable(clip, page)) {
                    return false;
                }
            }
        }
        return true;
    }

    // Returns true when a PDF can hold the text matrices and the font sizes of
    // the texts of the clip path.
    private boolean partsAreWritable(SVGPath clip, Page page) {
        if (clip.parts != null) {
            for (SVGPath part : clip.parts) {
                for (SVGText.Run run : part.text.runs) {
                    if (run.clips() && (!FastFloat.isWritable(run.fontSize)
                            || !piecesAreWritable(textPieces(part.text, run, page)))) {
                        return false;
                    }
                }
            }
        }
        return true;
    }

    // Returns true when a PDF can hold the matrices of the text.
    private static boolean piecesAreWritable(List<SVGText.Piece> pieces) {
        for (SVGText.Piece piece : pieces) {
            for (float value : piece.matrix) {
                if (!FastFloat.isWritable(value)) {
                    return false;
                }
            }
        }
        return true;
    }

    // Returns true when a PDF can hold the points of the operations.
    boolean areWritable(List<PathOp> operations, Page page) {
        for (PathOp op : operations) {
            if (!isWritable(op.x, op.y, page) || op.cmd == 'C' &&
                    (!isWritable(op.x1, op.y1, page) || !isWritable(op.x2, op.y2, page))) {
                return false;
            }
        }
        return true;
    }

    private boolean isWritable(float x, float y, Page page) {
        x += this.x;
        y += this.y;
        return FastFloat.isWritable(x) && FastFloat.isWritable(y) && FastFloat.isWritable(page.height - y);
    }

    /**
     * Returns the height of the SVG image.
     *
     * @return the height of the SVG image.
     */
    public float getHeight() {
        return this.h;
    }

    // Draws a path, filled and then stroked, or stroked first when its
    // paint-order says. An opacity, a line cap and a line join are set in a
    // graphics state of the path's own.
    private void drawPath(SVGPath path, Page page) {
        boolean fill = path.fill != Color.transparent;
        boolean stroke = path.stroke != Color.transparent;
        if (path.operations.isEmpty() || !fill && !stroke || !isWritable(path, page)) {
            return;
        }
        // PDF/A-1 has no transparency, so there the path is drawn opaque, as
        // an annotation is (review of 12 October 2026, R9).
        boolean alpha = !page.pdf.isPDFA1() && (fill && path.fillAlpha < 1f || stroke && path.strokeAlpha < 1f);
        boolean lineCap = stroke && path.lineCap != CapStyle.BUTT;
        boolean lineJoin = stroke && path.lineJoin != JoinStyle.MITER;
        // A limit of 4 is set around the whole image, in drawOn
        boolean miter = stroke && path.lineJoin == JoinStyle.MITER && path.miterLimit != 4f;
        boolean dash = stroke && path.dashArray != null;
        boolean state = alpha || lineCap || lineJoin || miter || dash || path.clips != null;
        if (state) {
            page.saveGraphicsState();
            clip(path, page);
            if (dash) {
                appendDash(path, page);
            }
            if (alpha) {
                GraphicsState gs = new GraphicsState();
                gs.setAlphaNonStroking(path.fillAlpha);
                gs.setAlphaStroking(path.strokeAlpha);
                page.setGraphicsState(gs);
            }
            if (lineCap) {
                page.setLineCapStyle(path.lineCap);
            }
            if (lineJoin) {
                page.setLineJoinStyle(path.lineJoin);
            }
            if (miter) {
                page.append(path.miterLimit);
                page.append(" M\n");
            }
        }

        for (int pass = 0; pass < 2; pass++) {
            boolean strokePass = (pass == 0) == path.strokeFirst;
            if (!strokePass && fill && path.pattern != null) {
                paintPattern(path.pattern, page, false, () -> {
                    appendPath(page, path.operations, false);
                    if (path.evenOdd) {
                        page.append("f*\n");
                    } else {
                        page.fillPath();
                    }
                });
            } else if (!strokePass && fill && path.gradient != null) {
                fillGradient(path, page);
            } else if (!strokePass && fill) {
                page.setBrushColor(path.fill);
                appendPath(page, path.operations, false);
                if (path.evenOdd) {
                    page.append("f*\n");
                } else {
                    page.fillPath();
                }
            }

            if (strokePass && stroke && (path.strokeGradient != null || path.strokePattern != null)) {
                Runnable paint = () -> {
                    if (dash) {
                        appendDash(path, page);
                    }
                    if (lineCap) {
                        page.setLineCapStyle(path.lineCap);
                    }
                    if (lineJoin) {
                        page.setLineJoinStyle(path.lineJoin);
                    }
                    if (miter) {
                        page.append(path.miterLimit);
                        page.append(" M\n");
                    }
                    page.setPenWidth(path.strokeWidth);
                    appendPath(page, path.operations, true);
                    page.strokePath();
                };
                if (path.strokePattern != null) {
                    paintPattern(path.strokePattern, page, true, paint);
                } else {
                    paintGradient(path.strokeGradient, page, true, paint);
                }
            } else if (strokePass && stroke) {
                page.setPenColor(path.stroke);
                page.setPenWidth(path.strokeWidth);
                // Z closes a subpath, and the path is stroked once, all of its
                // subpaths together, as SVG strokes it.
                appendPath(page, path.operations, true);
                page.strokePath();
            }
        }

        if (state) {
            page.restoreGraphicsState();
        }
    }

    // Sets the dashes of the stroke of the path.
    private static void appendDash(SVGPath path, Page page) {
        page.append('[');
        for (int i = 0; i < path.dashArray.length; i++) {
            if (i > 0) {
                page.append(' ');
            }
            page.append(path.dashArray[i]);
        }
        page.append("] ");
        page.append(dashPhase(path));
        page.append(" d\n");
    }

    // Draws the paths, the texts and the elements with a mask, in turn.
    void drawPaths(List<SVGPath> paths, Page page) {
        for (SVGPath path : paths) {
            boolean blend = path.blend != null && !page.pdf.isPDFA1();  // Which has no transparency
            if (blend) {
                page.saveGraphicsState();
                page.setGraphicsState(new GraphicsState().setBlendMode(path.blend));
            }
            if (path.group != null) {
                drawGroup(path, page);
            } else if (path.text != null) {
                drawText(path.text, path.clips, page);
            } else if (path.picture != null) {
                drawPicture(path, page);
            } else {
                drawPath(path, page);
            }
            if (blend) {
                page.restoreGraphicsState();
            }
        }
    }

    // Draws an element with a mask, an opacity or a blend mode: what it draws is
    // one transparency group, so that shapes in it that overlap fade as one, and what
    // its mask draws is the group of the soft mask that fades it. PDF/A-1 has no
    // transparency, so there the element is drawn whole.
    private void drawGroup(SVGPath path, Page page) {
        if (path.opacity == 0f) {
            return;
        }
        if (page.pdf.isPDFA1() || path.filter != null && path.mask == null && path.opacity == 1f
                && path.blend == null && !path.filter.filter.blends) {
            drawContent(path, page);
            return;
        }
        float[] box = formBox(page);
        if (box == null) {
            return;
        }
        PageForm mask = null;
        if (path.mask != null) {
            page.beginForm();
            drawPaths(path.mask, page);
            mask = page.endForm(box, "/DeviceRGB");
        }
        page.beginForm();
        drawContent(path, page);
        PageForm group = page.endForm(box,
                SVGBlend.groupSpace(path.isolated || path.filter != null && path.filter.filter.blends));
        page.saveGraphicsState();
        if (mask != null) {
            page.setFormMask(mask, path.maskAlpha);
        }
        if (path.opacity < 1f) {
            GraphicsState gs = new GraphicsState();
            gs.setAlphaNonStroking(path.opacity);
            gs.setAlphaStroking(path.opacity);
            page.setGraphicsState(gs);
        }
        page.drawForm(group);
        page.restoreGraphicsState();
    }

    // Draws what is in a group, by its filter when it has one.
    private void drawContent(SVGPath path, Page page) {
        if (path.filter != null) {
            new SVGFilterDraw(this).draw(path, page);
        } else {
            drawPaths(path.group, page);
        }
    }

    // Returns the bounding box of the forms of the image on the page: the image,
    // outside which nothing is drawn, or, of an image of no known size or of what
    // a pattern draws, which its tiling puts in the image, more than a page. It returns null for one a PDF cannot hold.
    float[] formBox(Page page) {
        if (inTile || w <= 0f || h <= 0f) {
            return new float[] {-14400f, -14400f, 14400f, 14400f};
        }
        double top = (double) page.height - (double) y;
        float[] box = {
            (float) Math.floor((double) x),
            (float) Math.floor(top - (double) h),
            (float) Math.ceil((double) x + (double) w),
            (float) Math.ceil(top),
        };
        for (float v : box) {
            if (!FastFloat.isWritable(v)) {
                return null;
            }
        }
        return box;
    }

    // Draws the picture of an image element. A PDF/A-1 file cannot hold one with
    // transparency, as it cannot an Image.
    void drawPicture(SVGPath path, Page page) {
        double[] m = path.picture.matrix;
        float[] matrix = {
            (float) m[0], (float) -m[1], (float) -m[2], (float) m[3],
            (float) (m[2] + m[4] + (double) x),
            (float) ((double) page.height - (double) y - m[3] - m[5]),
        };
        for (float v : matrix) {
            if (!FastFloat.isWritable(v)) {
                return;
            }
        }
        if (path.fillAlpha == 0f || !isWritable(path, page)) {
            return;
        }
        String name = page.pictureName(path.picture.data);
        if (name.isEmpty()) {
            return;
        }
        page.saveGraphicsState();
        clip(path, page);
        if (path.fillAlpha < 1f && !page.pdf.isPDFA1()) {
            GraphicsState gs = new GraphicsState();
            gs.setAlphaNonStroking(path.fillAlpha);
            gs.setAlphaStroking(path.fillAlpha);
            page.setGraphicsState(gs);
        }
        page.append(Page.matrixOf(matrix));
        page.append(" cm\n");
        page.append(Image.orientationMatrix(path.picture.data));
        page.append(name);
        page.append(" Do\n");
        page.restoreGraphicsState();
    }

    // Draws a fill or a stroke in the pattern: what paint draws, in a form whose
    // color is a tiling pattern. What a tile draws is a form too, drawn once
    // however many shapes have the pattern, each with a tiling of its own.
    private void paintPattern(SVGPattern.Fill f, Page page, boolean stroke, Runnable paint) {
        double[] m = f.matrix;
        if (f.tile.paths.isEmpty() || f.cell[2]*Math.hypot(m[0], m[1]) < SVGPattern.MIN_TILE
                || f.cell[3]*Math.hypot(m[2], m[3]) < SVGPattern.MIN_TILE) {
            return;
        }
        double[] t = f.tile.matrix;
        if (t[0]*t[3] - t[1]*t[2] == 0.0) {
            return;
        }
        m = SVGState.multiply(m, SVGGradient.inverse(t));
        // The tile is drawn as if it were the image, so its matrix goes from
        // where the image is on the page to there again
        double left = (double) this.x;
        double top = (double) page.height - (double) this.y;
        float[] matrix = {
            (float) m[0], (float) -m[1], (float) -m[2], (float) m[3],
            (float) (left - m[0]*left + m[2]*top + m[4]),
            (float) (top + m[1]*left - m[3]*top - m[5]),
        };
        double x = left + t[0]*f.cell[0] + t[4];
        double y = top - (t[3]*(f.cell[1] + f.cell[3]) + t[5]);
        double w = t[0]*f.cell[2];
        double h = t[3]*f.cell[3];
        float[] bbox = {(float) x, (float) y, (float) (x + w), (float) (y + h)};
        float[] steps = {(float) w, (float) h};
        for (float[] values : new float[][] {matrix, bbox, steps}) {
            for (float v : values) {
                if (!FastFloat.isWritable(v)) {
                    return;
                }
            }
        }
        float[] box = formBox(page);
        if (box == null) {
            return;
        }
        PageForm content = drawnTiles.get(f.tile);
        if (content == null) {
            List<SVGPath> drawn = switches.isEmpty() ? f.tile.paths : chosen(f.tile.paths);
            boolean outer = inTile;
            inTile = true;
            try {
                float[] tileBox = formBox(page);
                page.beginForm();
                drawPaths(drawn, page);
                content = page.endForm(tileBox, "");
            } finally {
                inTile = outer;
            }
            drawnTiles.put(f.tile, content);
        }
        page.beginForm();
        if (matrix[1] != 0f || matrix[2] != 0f) {
            // The bounding box clips a tile, but not every viewer clips one that
            // is turned: what is outside it by more than an edge covered the
            // next tiles
            double edge = 0.25;
            double height = (double) page.height;
            page.moveTo((float) (x - edge), (float) (height - (y + h + edge)));
            page.lineTo((float) (x + w + edge), (float) (height - (y + h + edge)));
            page.lineTo((float) (x + w + edge), (float) (height - (y - edge)));
            page.lineTo((float) (x - edge), (float) (height - (y - edge)));
            page.clipPath();
        }
        page.drawForm(content);
        PageForm tiling = page.endTiling(bbox, steps, matrix);
        page.beginForm();
        page.setTiling(tiling, stroke);
        paint.run();
        page.drawForm(page.endForm(box, ""));
    }

    // Returns how far a stroke is outside its path: its miter joins reach as far
    // as their limit, and square caps by their corner; a limit far above the usual
    // ones counts as 10.
    static double strokeReach(float width, float miterLimit) {
        return ((double) width)/2.0*Math.max(1.5, Math.min((double) miterLimit, 10.0));
    }

    // Draws the stroke of a text in a gradient or a pattern, which fill draws what
    // it is given in: all over, in a soft mask whose shape is the stroke, which
    // paint draws. A stroke whose color is a pattern, as that of a path, is drawn
    // in black, or not at all, by some viewers when it is that of a text. PDF/A-1
    // has no soft masks, so there it is drawn in the mean color.
    private void strokeText(Consumer<Runnable> fill, float alpha, Page page, Runnable paint) {
        float[] box = formBox(page);
        if (box == null) {
            return;
        }
        page.beginForm();
        page.setPenColor(Color.black);
        paint.run();
        PageForm mask = page.endForm(box, "/DeviceRGB");
        page.beginForm();
        fill.accept(() -> SVGFilterDraw.fillBox(page, box));
        PageForm form = page.endForm(box, "/DeviceRGB");
        page.saveGraphicsState();
        page.setFormMask(mask, true);
        if (alpha < 1f) {
            page.setGraphicsState(new GraphicsState().setAlphaNonStroking(alpha).setAlphaStroking(alpha));
        }
        page.drawForm(form);
        page.restoreGraphicsState();
    }

    // Draws a stroke, or the fill of a text, in the gradient: what paint draws,
    // in a form whose color is a pattern of the shading. A fade is the same, in
    // the opacities of the stops, as a soft mask, but in PDF/A-1, which has no
    // transparency.
    private void paintGradient(SVGGradient.Fill f, Page page, boolean stroke, Runnable paint) {
        String matrix = gradientMatrix(f, page);
        if (matrix == null) {
            page.pdf.fail(new IllegalArgumentException(FastFloat.NOT_WRITABLE));
            return;
        }
        float[] box = formBox(page);
        if (box == null) {
            return;
        }
        page.saveGraphicsState();
        if (f.mask != null && !page.pdf.isPDFA1()) {
            page.setFormMask(patternForm(f.mask, "/DeviceGray", matrix, box, page, stroke, paint), false);
        }
        page.drawForm(patternForm(f.shading, "", matrix, box, page, stroke, paint));
        page.restoreGraphicsState();
    }

    // Returns the form of what paint draws in the pattern of the shading.
    private static PageForm patternForm(String shading, String group, String matrix, float[] box, Page page,
            boolean stroke, Runnable paint) {
        page.beginForm();
        page.setPattern(shading, matrix, stroke);
        paint.run();
        return page.endForm(box, group);
    }

    // Returns the matrix from the space of the gradient's coordinates to the
    // page, its six numbers written, or null for one that a PDF cannot hold.
    private String gradientMatrix(SVGGradient.Fill f, Page page) {
        double[] m = f.matrix;
        float[] values = {
            (float) m[0], (float) -m[1], (float) m[2], (float) -m[3],
            (float) (m[4] + (double) x), (float) ((double) page.height - (double) y - m[5]),
        };
        StringBuilder cm = new StringBuilder(96);
        for (int i = 0; i < values.length; i++) {
            float v = values[i];
            if (!FastFloat.isWritable(v)) {
                return null;
            }
            if (i < 4) {
                cm.append(new String(FastFloat.toPreciseByteArray(v), StandardCharsets.US_ASCII));
            } else {
                cm.append(new String(FastFloat.toByteArray(v), StandardCharsets.US_ASCII));
            }
            if (i < 5) {
                cm.append(' ');
            }
        }
        return cm.toString();
    }

    // Fills the path with its gradient: the shading painted inside the path as
    // a clip, in the space of the gradient's coordinates, which the matrix
    // takes to the image's and cm to the page's.
    private void fillGradient(SVGPath path, Page page) {
        String cm = gradientMatrix(path.gradient, page);
        if (cm == null) {
            page.pdf.fail(new IllegalArgumentException(FastFloat.NOT_WRITABLE));
            return;
        }
        cm += " cm\n";
        page.saveGraphicsState();
        // A fade: the shading of the opacities of the stops, painted the same,
        // is the soft mask of the fill. PDF/A-1 has no transparency, so there the
        // fill is drawn opaque, as the other paths are.
        if (path.gradient.mask != null && !page.pdf.isPDFA1()) {
            double[] b = SVGGradient.bounds(path.operations);
            if (b != null) {
                float[] box = {
                    (float) Math.floor(b[0] + (double) x),
                    (float) Math.floor((double) page.height - (double) y - b[3]),
                    (float) Math.ceil(b[2] + (double) x),
                    (float) Math.ceil((double) page.height - (double) y - b[1]),
                };
                page.append(page.softMaskName(path.gradient.mask, cm + "/Sh1 sh\n", box));
                page.append(" gs\n");
            }
        }
        appendPath(page, path.operations, false);
        if (path.evenOdd) {
            page.append("W*\nn\n");
        } else {
            page.clipPath();
        }
        page.append(cm);
        page.append(page.shadingName(path.gradient.shading));
        page.append(" sh\n");
        page.restoreGraphicsState();
    }

    // Writes the moves, lines and curves of the path, moved to x, y; and its
    // closes too, h, when the subpaths are closed: for a stroke and a clip,
    // and not for a fill, which closes them itself.
    void appendPath(Page page, List<PathOp> operations, boolean close) {
        for (PathOp op : operations) {
            if (op.cmd == 'M') {
                page.moveTo(op.x + x, op.y + y);
            } else if (op.cmd == 'L') {
                page.lineTo(op.x + x, op.y + y);
            } else if (op.cmd == 'C') {
                page.curveTo(
                    op.x1 + x, op.y1 + y,
                    op.x2 + x, op.y2 + y,
                    op.x + x, op.y + y);
            } else if (op.cmd == 'Z' && close) {
                page.append("h\n");
            }
        }
    }

    // Clips what is drawn next to the clip paths of the path, each in turn.
    void clip(SVGPath path, Page page) {
        if (path.clips == null) {
            return;
        }
        for (SVGPath clip : path.clips) {
            if (clip.parts != null) {
                clipToText(clip, page);
                continue;
            }
            appendPath(page, clip.operations, true);
            if (clip.evenOdd) {
                page.append("W*\nn\n");
            } else {
                page.clipPath();
            }
        }
    }

    // Clips what is drawn next to the glyphs of the texts of the clip path,
    // their union, as they are in one text object.
    private void clipToText(SVGPath clip, Page page) {
        page.beginSVGClipText();
        for (SVGPath part : clip.parts) {
            for (SVGText.Run run : part.text.runs) {
                if (run.clips()) {
                    page.addSVGClipText(run.font, run.fontSize, textPieces(part.text, run, page));
                }
            }
        }
        page.endSVGClipText();
    }

    // Returns what is drawn of the run on the page: its characters, or each of its
    // letters on a path.
    private List<SVGText.Piece> textPieces(SVGText text, SVGText.Run run, Page page) {
        if (run.curve == null) {
            return Collections.singletonList(new SVGText.Piece(SVGText.text(run),
                    textMatrix(text.matrix, (double) run.px, (double) run.py, page)));
        }
        List<SVGText.Piece> pieces = new ArrayList<SVGText.Piece>(run.letters.size());
        for (SVGCurve.Letter letter : run.letters) {
            double[] m = SVGState.multiply(text.matrix,
                    new double[] {letter.cos, letter.sin, -letter.sin, letter.cos, 0, 0});
            m[4] = 0.0;
            m[5] = 0.0;
            float[] matrix = textMatrix(m, 0.0, 0.0, page);
            // Where it starts, as a run that is not on a path
            float[] at = textMatrix(text.matrix, letter.x, letter.y, page);
            matrix[4] = at[4];
            matrix[5] = at[5];
            pieces.add(new SVGText.Piece(letter.text, matrix));
        }
        return pieces;
    }

    // Returns the text matrix that takes glyphs, whose y goes up, from the user
    // space of the text, where they start at the point, to the page.
    private float[] textMatrix(double[] m, double px, double py, Page page) {
        return new float[] {
            (float) m[0],
            (float) -m[1],
            (float) -m[2],
            (float) m[3],
            (float) (m[0]*px + m[2]*py + m[4]) + x,
            page.height - ((float) (m[1]*px + m[3]*py + m[5]) + y)};
    }

    // Returns the mean color of what a tile of the pattern draws, or null when it
    // draws nothing, or the given color for a tile with a picture, whose colors are
    // not read.
    private Integer meanOf(SVGPattern.Fill f, int given, Page page) {
        SVGRaster raster = new SVGRaster(this, 0, 0, SVGState.IDENTITY, 1.0, new double[] {0.0, 0.0}, 0);
        raster.findMean(f);
        if (raster.spent) {
            page.pdf.fail(new IllegalStateException(SVGFilterDraw.TOO_MANY));
            return null;
        }
        if (raster.unread) {
            return given;
        }
        return (f.meanAlpha > 0.0) ? f.mean : null;
    }

    // Draws a text: each run filled and then stroked, or stroked first when
    // its paint-order says.
    private void drawText(SVGText text, List<SVGPath> clips, Page page) {
        double[] m = text.matrix;
        double scale = Math.sqrt(Math.abs(m[0]*m[3] - m[1]*m[2]));
        for (SVGText.Run run : text.runs) {
            if (SVGText.text(run).isEmpty() || !(run.fontSize > 0f)) {
                continue;
            }
            List<SVGText.Piece> pieces = textPieces(text, run, page);
            // The font size too, which a run that a PDF cannot hold is not
            // drawn for, as a path is not.
            boolean writable = clipsAreWritable(clips, page) && FastFloat.isWritable(run.fontSize)
                    && !pieces.isEmpty() && piecesAreWritable(pieces);
            float strokeWidth = (float) (run.strokeWidth*scale);
            boolean fill = run.fill != Color.transparent && run.fillAlpha > 0f;
            boolean stroke = run.stroke != Color.transparent && run.strokeAlpha > 0f
                    && strokeWidth > 0f && FastFloat.isWritable(strokeWidth);
            if (!writable || !fill && !stroke) {
                continue;
            }
            SVGText.Paint paint = (fill && run.fillGradient != null)
                    ? text.gradient(run.fillGradient, run.fill, run.fillAlpha, 0.0, drawnPieces)
                    : new SVGText.Paint(run.fill, run.fillAlpha, null);
            SVGText.Paint pen = (stroke && run.strokeGradient != null && !page.pdf.isPDFA1())
                    ? text.gradient(run.strokeGradient, run.stroke, run.strokeAlpha,
                            strokeReach(run.strokeWidth, run.miterLimit), drawnPieces)
                    : new SVGText.Paint(run.stroke, run.strokeAlpha, null);
            int strokeColor = pen.color;
            SVGPattern.Fill strokePattern = (stroke && run.strokePattern != null && !page.pdf.isPDFA1())
                    ? text.pattern(run.strokePattern) : null;
            if (stroke && run.strokePattern != null) {
                if (page.pdf.isPDFA1()) {
                    Integer mean = meanOf(run.strokePattern, strokeColor, page);
                    stroke = mean != null;
                    strokeColor = stroke ? mean : strokeColor;
                } else {
                    stroke = strokePattern != null;
                }
                if (!stroke && !fill) {
                    continue;
                }
            }
            SVGPattern.Fill fillPattern = null;
            if (fill && run.fillPattern != null) {
                fillPattern = text.pattern(run.fillPattern);
                if (fillPattern == null && !stroke) {
                    continue;
                }
                fill = fillPattern != null;
            }
            boolean alpha = !page.pdf.isPDFA1() && (fill && paint.alpha < 1f || stroke && pen.alpha < 1f);
            boolean lineJoin = stroke && run.lineJoin != JoinStyle.MITER;
            boolean miter = stroke && run.lineJoin == JoinStyle.MITER && run.miterLimit != 4f;
            boolean state = alpha || lineJoin || miter || clips != null;
            if (state) {
                page.saveGraphicsState();
                SVGPath clipped = new SVGPath();
                clipped.clips = clips;
                clip(clipped, page);
                if (alpha) {
                    GraphicsState gs = new GraphicsState();
                    gs.setAlphaNonStroking(paint.alpha);
                    gs.setAlphaStroking(pen.alpha);
                    page.setGraphicsState(gs);
                }
                if (lineJoin) {
                    page.setLineJoinStyle(run.lineJoin);
                }
                if (miter) {
                    page.append(run.miterLimit);
                    page.append(" M\n");
                }
            }
            for (int pass = 0; pass < 2; pass++) {
                boolean strokePass = (pass == 0) == run.strokeFirst;
                if (strokePass && stroke && (pen.gradient != null || strokePattern != null)) {
                    if (!fill) {    // Found and read, though not drawn as text
                        page.drawSVGText(run.font, run.fontSize, pieces, 3);
                    }
                    strokeText(shape -> {
                        if (strokePattern != null) {
                            paintPattern(strokePattern, page, false, shape);
                        } else {
                            paintGradient(pen.gradient, page, false, shape);
                        }
                    }, pen.alpha, page, () -> {
                        if (lineJoin) {
                            page.setLineJoinStyle(run.lineJoin);
                        }
                        if (miter) {
                            page.append(run.miterLimit);
                            page.append(" M\n");
                        }
                        page.setPenWidth(strokeWidth);
                        page.drawSVGText(run.font, run.fontSize, pieces, 1);
                    });
                } else if (strokePass && stroke) {
                    page.setPenColor(strokeColor);
                    page.setPenWidth(strokeWidth);
                    page.drawSVGText(run.font, run.fontSize, pieces, 1);
                } else if (!strokePass && fill && fillPattern != null) {
                    paintPattern(fillPattern, page, false,
                            () -> page.drawSVGText(run.font, run.fontSize, pieces, 0));
                } else if (!strokePass && fill && paint.gradient != null) {
                    paintGradient(paint.gradient, page, false,
                            () -> page.drawSVGText(run.font, run.fontSize, pieces, 0));
                } else if (!strokePass && fill) {
                    page.setBrushColor(paint.color);
                    page.drawSVGText(run.font, run.fontSize, pieces, 0);
                }
            }
            if (state) {
                page.restoreGraphicsState();
            }
        }
    }

    // Returns true when a path or a run of a text is stroked with miter
    // joins and the limit of SVG unless given. What is in a form is drawn with
    // that limit already, so that of an element with a mask is looked at in
    // PDF/A-1 alone, where it is drawn on the page.
    private boolean strokesMiters(List<SVGPath> paths, Page page) {
        for (SVGPath path : paths) {
            if (path.group != null && (page.pdf.isPDFA1() || path.filter != null)
                    && strokesMiters(path.group, page)) {
                return true;
            }
            if (path.text != null) {
                for (SVGText.Run run : path.text.runs) {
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
    private boolean overflows(List<SVGPath> paths, Page page) {
        if (w <= 0f || h <= 0f) {
            return false;
        }
        for (SVGPath path : paths) {
            if (path.filter != null || path.group != null && overflows(path.group, page)) {
                return true;
            }
            if (path.text != null) {
                double[] m = path.text.matrix;
                for (SVGText.Run run : path.text.runs) {
                    for (float[] corner : run.corners(run.fontSize, 0.3f*run.fontSize)) {
                        float[] point = transform(m, corner[0], corner[1]);
                        if (outside(point[0], point[1], 0f)) {
                            return true;
                        }
                    }
                }
                continue;
            }
            if (!isWritable(path, page)) {
                continue;   // Not drawn
            }
            float margin = (path.stroke != Color.transparent) ? path.strokeWidth/2f : 0f;
            for (PathOp op : path.operations) {
                if (outside(op.x, op.y, margin) || op.cmd == 'C'
                        && (outside(op.x1, op.y1, margin) || outside(op.x2, op.y2, margin))) {
                    return true;
                }
            }
        }
        return false;
    }

    // Returns true for a point outside the size of the image, by more than a
    // hundredth of a point and the margin.
    private boolean outside(float px, float py, float margin) {
        float e = 0.01f + margin;
        return px < -e || py < -e || px > w + e || py > h + e;
    }

    /**
     * Draws the SVGImage on the page.
     *
     * @param page the page.
     * @return the array containing the x and y of the SVG image.
     */
    public float[] drawOn(Page page) {
        if (page == null) {
            return new float[] {x + w, y + h};  // Measured, not drawn
        }
        // A linked image is a Figure in the Link its annotation joins.
        StructElement link = null;
        if (uri != null || key != null) {
            link = page.beginLink();
        }
        page.addBDC(StructElem.FIGURE, language, actualText, altDescription);
        List<SVGPath> paths = chosenPaths(page.pdf.language);
        if (!switches.isEmpty()) {      // What is chosen can be other than before
            forgetFilters();
        }
        placeTexts(paths, page);
        placeTexts(clipShapes, page);
        placeTexts(recoloredTexts, page);
        // A path that sets no dash, cap or join has the ones of SVG, not the
        // caller's, which dashed its lines. Written only when the page has others.
        boolean reset = !page.strokeDashPattern.equals("[] 0") || page.lineCapStyle != CapStyle.BUTT
                || page.lineJoinStyle != JoinStyle.MITER;
        if (reset) {
            page.saveGraphicsState();
            page.setDefaultStrokeDashPattern();
            page.setLineCapStyle(CapStyle.BUTT);
            page.setLineJoinStyle(JoinStyle.MITER);
        }
        // The miter limit, set once: a stroked map has as many paths as a PDF
        // would hold, and the few with another limit set their own.
        boolean miter = strokesMiters(paths, page);
        if (miter) {
            page.saveGraphicsState();
            page.append(4f);
            page.append(" M\n");
        }
        boolean clip = overflows(paths, page);
        if (clip) {
            page.saveGraphicsState();
            page.clipRect(x, y, w, h);
        }
        drawnPieces[0] = shadingPieces[0];
        drawnTiles = new HashMap<SVGPattern.Tile, PageForm>();
        filterWork = 0;
        if (filtered == null) {
            filtered = new IdentityHashMap<SVGPath, List<SVGFilterDraw.Part>>();
            filterPictures = new HashMap<String, ImageData>();
        }
        drawPaths(paths, page);
        drawnTiles = null;
        if (clip) {
            page.restoreGraphicsState();
        }
        if (miter) {
            page.restoreGraphicsState();
        }
        if (reset) {
            page.restoreGraphicsState();
        }
        page.setFigureBoundingBox(x, y, w, h);
        page.addEMC();
        page.endLink(link);
        if (uri != null || key != null) {
            Annotation linkAnnotation = Annotation.link(
                    x, y, x + w, y + h,
                    uri, key, language, actualText, altDescription);
            linkAnnotation.linkElement = link;
            page.addAnnotation(linkAnnotation);
        }
        return new float[] {x + w, y + h};
    }
}   // End of SVGImage.java