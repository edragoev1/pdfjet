/*
 * SVGReader.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.io.ByteArrayInputStream;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

/**
 * What is needed while an SVG file is read: the elements by their ids, the
 * states of the elements being drawn, and the elements drawn again by a use
 * element or as a marker, which are not drawn inside themselves. An SVG file in
 * an image element of another has a reader of its own, which adds what it draws
 * to the same image.
 */
class SVGReader {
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
    // How many attributes an element has at most: they are gone through for each
    // of the elements that name it.
    static final int MAX_ATTRIBUTES = 1000;

    // The elements whose content is not drawn where it is, but used by other
    // elements, which PDFjet does not draw.
    private static final Set<String> TEMPLATES = setOf(
            "defs", "clipPath", "mask", "pattern", "symbol",
            "marker", "linearGradient", "radialGradient");
    // The elements that draw their children.
    private static final Set<String> CONTAINERS = setOf("svg", "g", "a", "symbol", "marker");
    // The elements PDFjet draws, and a switch can choose.
    private static final Set<String> DRAWN = setOf(
            "a", "circle", "ellipse", "g", "image", "line", "path", "polygon",
            "polyline", "rect", "svg", "switch", "text", "use");
    // The attributes that CSS has as properties.
    private static final Set<String> GEOMETRY = setOf(
            "x", "y", "width", "height", "cx", "cy", "r", "rx", "ry", "d");
    // The properties read here that are no attributes.
    private static final Set<String> ONLY_CSS = setOf(
            "mix-blend-mode", "isolation", "marker", "mask-mode",
            "background", "background-color", "transform-box");
    // The namespace of SVG. An element of none is read as one of it, as those of
    // an svg element in a page are.
    private static final String NAMESPACE = "http://www.w3.org/2000/svg";

    final SVGImage image;
    final XMLNode document;
    final ColorMap colorMap = ColorMap.SVG_COLORS;
    final SVGStyleSheet rules;
    final Map<String, XMLNode> ids = new HashMap<String, XMLNode>();
    final List<SVGState> stack = new ArrayList<SVGState>();
    boolean root = true;                // The svg element of the file is drawn next
    final Set<XMLNode> reusing = new HashSet<XMLNode>();
    final Set<XMLNode> drawing = new HashSet<XMLNode>();    // The element being drawn and those it is in
    boolean blended = false;    // Something in the element being read is blended with what is outside it
    private boolean embeddedRoot = false;   // The svg element of a file in an image element is about to be drawn
    private XMLNode unmoved = null;     // The element being measured, which is drawn without its transform
    // The bounding boxes of elements, see boxOf
    private final Map<List<Object>, SVGBox> boxes = new HashMap<List<Object>, SVGBox>();
    private int measuring = 0;  // How many of the elements being drawn are in need of their bounding box
    // What is in those and is not painted, but is in their bounding boxes
    private List<SVGPath> unpainted = new ArrayList<SVGPath>();
    // The states of the elements that are not drawn, and of those they are in,
    // once a color of theirs is read from them
    private final Map<XMLNode, SVGState> states = new HashMap<XMLNode, SVGState>();
    private final Map<XMLNode, Marker> markers = new HashMap<XMLNode, Marker>();    // The markers drawn
    private long reused = 0;
    private long counted = 0;           // The operations MAX_OPERATIONS limits
    private long attributeText = 0;     // The characters of attributes MAX_ATTRIBUTE_TEXT limits
    private long pixels = 0;            // Those SVGPicture.MAX_PIXELS limits
    private String[] useSize = {"", ""};    // The width and the height of the use element of the element drawn next
    private double[] marker = null;     // The viewport of the marker drawn next, in its user space, or null
    private final Map<XMLNode, Switch> switches = new HashMap<XMLNode, Switch>();
    private final Map<XMLNode, Switch> tests = new HashMap<XMLNode, Switch>();  // Of the systemLanguage of an element
    private final Map<SVGPattern.TileKey, SVGPattern.Tile> tiles =
            new HashMap<SVGPattern.TileKey, SVGPattern.Tile>();     // What the patterns draw
    // By their href, null for one that is not drawn
    private final Map<SVGPicture.Key, ImageData> pictures = new HashMap<SVGPicture.Key, ImageData>();
    private final Map<XMLNode, ImageData> pictureOf = new HashMap<XMLNode, ImageData>();    // By their elements
    // The SVG files in it, by their href, null for one that cannot be read, and by
    // their elements, null for another picture
    private final Map<String, SVGReader> embedded = new HashMap<String, SVGReader>();
    private final Map<XMLNode, SVGPicture.File> files = new HashMap<XMLNode, SVGPicture.File>();
    final Map<String, SVGFilter> filters = new HashMap<String, SVGFilter>();    // By their ids, null for one not drawn
    // The filters of the filter properties
    final Map<List<Object>, SVGFilter> functions = new HashMap<List<Object>, SVGFilter>();
    // The paths of the textPath elements, null for none
    private final Map<SVGCurve.Key, SVGCurve> curves = new HashMap<SVGCurve.Key, SVGCurve>();
    private int tspans = 0;             // How deep the tspan is whose pattern is read
    private boolean clipping = false;   // A text of a clip path is read, for each element it clips

    private static Set<String> setOf(String... names) {
        return new HashSet<String>(Arrays.asList(names));
    }

    /**
     * Returns the reader of the document, which adds what it draws to the image,
     * in its first state.
     */
    SVGReader(XMLNode document, SVGImage image) {
        this.document = document;
        this.image = image;
        this.rules = new SVGStyleSheet(document);
        // The first element of an id, in the order of the document, is the
        // one it names, as getElementById finds it: an element in a group
        // before another of its id, not the one less deep. A stack, not
        // recursion.
        List<XMLNode> elements = new ArrayList<XMLNode>();
        elements.add(document);
        while (!elements.isEmpty()) {
            XMLNode element = elements.remove(elements.size() - 1);
            if (element.countOfAttributes() > MAX_ATTRIBUTES) {
                throw new IllegalArgumentException(
                        "An element of the SVG has more than " + MAX_ATTRIBUTES + " attributes.");
            }
            String id = element.getAttribute("id");
            if (id != null && !id.isEmpty() && !ids.containsKey(id)) {
                ids.put(id, element);
            }
            if (element.getLocalName().equals("style")) {
                String kind = SVGState.trim(attribute(element, "type"));
                if (kind.isEmpty() || kind.equalsIgnoreCase("text/css")) {
                    rules.add(SVGStyleSheet.parse(element.getText()));
                }
            }
            List<XMLNode> children = element.getChildren();
            for (int i = children.size() - 1; i >= 0; i--) {
                elements.add(children.get(i));
            }
        }
        SVGState svg = new SVGState();
        svg.paints = gradientColors();
        svg.gradients = SVGGradient.readGradients(this);
        svg.patterns = SVGPattern.readPatterns(this);
        stack.add(svg);
    }

    // Returns the colors the gradients are drawn in, by their ids: the mean
    // of the colors of their stops, or of the stops of the gradient they name
    // with href when they have none. A gradient without stops is none, and
    // is left out.
    private Map<String, Integer> gradientColors() {
        Map<String, Integer> colors = new HashMap<String, Integer>();
        Map<XMLNode, Stops> read = new HashMap<XMLNode, Stops>();
        for (Map.Entry<String, XMLNode> entry : ids.entrySet()) {
            XMLNode gradient = entry.getValue();
            // Up to ten gradients along the hrefs, which may go round in a circle.
            for (int i = 0; i < 10 && gradient != null && SVGGradient.isGradient(gradient); i++) {
                Stops stops = read.get(gradient);
                if (stops == null) {
                    stops = gradientStops(gradient);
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
    private static final class Stops {
        int color = 0;
        boolean found = false;
        XMLNode next = null;
    }

    // Reads the gradient, once however many gradients name it: N gradients
    // that name one of N stops were N x N stops read, 50 s for 3.4 MB (review
    // of 30 October 2026).
    private Stops gradientStops(XMLNode gradient) {
        long r = 0;
        long g = 0;
        long b = 0;
        long count = 0;
        for (XMLNode stop : gradient.getChildren()) {
            if (!stop.getLocalName().equals("stop")) {
                continue;
            }
            SVGState state = new SVGState();
            String given = stop.getAttribute("stop-color");
            if (given == null) {
                given = "black";    // stop-color is black unless given
            }
            for (SVGState.Declaration declaration : stopDeclarations(stop)) {
                if (declaration.name.equals("stop-color")) {
                    given = declaration.value;
                }
            }
            state.setProperty(colorMap, "fill", colorOf(stop, given));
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
    List<SVGState.Declaration> stopDeclarations(XMLNode stop) {
        // Its variables are read by colorOf, as those it inherits are
        return rules.declarationsFor(stop, attribute(stop, "style"), new SVGState());
    }

    // Returns the property of an element that is not drawn, or "" for none: its
    // attribute, or what the rules for it and its style say.
    String property(XMLNode node, String name) {
        String value = properties(node, name).get(name);
        return (value == null) ? "" : value;
    }

    // Returns those of the properties of an element that is not drawn that it has.
    Map<String, String> properties(XMLNode node, String... names) {
        List<SVGState.Declaration> declarations = stopDeclarations(node);
        Map<String, String> properties = new HashMap<String, String>();
        for (String name : names) {
            String value = node.getAttribute(name);
            if (value != null) {
                properties.put(name, SVGState.trim(value));
            }
            for (SVGState.Declaration declaration : declarations) {
                if (declaration.name.equals(name)) {
                    properties.put(name, declaration.value);
                }
            }
            if (name.equals("flood-color")) {
                properties.put(name, colorOf(node, attribute(properties, name)));
            } else if (properties.containsKey(name)) {
                properties.put(name, valueOf(node, properties.get(name)));
            }
        }
        return properties;
    }

    // Returns a stop-color or a flood-color of the element with its variables
    // read, and the color property of the element for currentColor, both of which
    // the element may inherit.
    String colorOf(XMLNode node, String value) {
        boolean current = isCurrentColor(value);
        if (!current && !value.contains("var(")) {
            return value;
        }
        SVGState state = inherited(node);
        if (!current) {
            String read = rules.valueOf(value, state.variables);
            if (read == null || !isCurrentColor(read)) {
                return (read == null) ? "" : read;
            }
        }
        String alpha = String.format("%02x", (int) Math.round(((double) state.colorAlpha)*255.0));
        // The color of none has its sign, which is read as none again
        return "#" + ((state.color < 0) ? String.format("-%05x", -(long) state.color)
                : String.format("%06x", state.color)) + alpha;
    }

    private static boolean isCurrentColor(String value) {
        return SVGState.trim(value).equalsIgnoreCase("currentColor");
    }

    // Returns the value of another property of the element with its variables read,
    // or "" for one of a variable that has none.
    String valueOf(XMLNode node, String value) {
        if (!value.contains("var(")) {
            return value;
        }
        String read = rules.valueOf(value, inherited(node).variables);
        return (read == null) ? "" : SVGState.trim(read);
    }

    // Returns the state of an element that is not drawn, of what those it is in
    // give it, each read once. It is not to be changed.
    SVGState inherited(XMLNode node) {
        XMLNode copied = rules.setCopied(null);
        try {
            SVGState state = null;
            for (XMLNode element : rules.withAncestors(node)) {
                SVGState known = states.get(element);
                if (known == null) {
                    List<String> order = new ArrayList<String>();
                    Map<String, String> attributes = attributes(element, order);
                    known = elementState((state == null) ? new SVGState() : state,
                            colorMap, rules, element, attributes, order);
                    states.put(element, known);
                }
                state = known;
            }
            return state;
        } finally {
            rules.setCopied(copied);
        }
    }

    // Returns the id that the href of an element names, #id, or null.
    static String href(XMLNode node) {
        String href = hrefValue(node);
        return (href.length() > 1 && href.charAt(0) == '#') ? href.substring(1) : null;
    }

    // Returns the href of an element, with or without the xlink prefix, or an
    // empty value.
    static String hrefValue(XMLNode node) {
        String href = null;
        for (Map.Entry<String, String> attribute : node.getAttributes().entrySet()) {
            String name = attribute.getKey();
            if (name.equals("href") || href == null && name.endsWith(":href")) {
                href = attribute.getValue();
            }
        }
        return (href == null) ? "" : SVGState.trim(href);
    }

    // Returns the attributes of no namespace of the element, and adds their names
    // to the order, unless it is null: xlink:href and the namespaces' own
    // declarations, xmlns:..., are not read.
    static Map<String, String> attributes(XMLNode node, List<String> order) {
        Map<String, String> attributes = new HashMap<String, String>();
        for (Map.Entry<String, String> attribute : node.getAttributes().entrySet()) {
            String name = attribute.getKey();
            if (name.indexOf(':') == -1 || name.equals("xml:space")) {
                attributes.put(name, attribute.getValue());
                if (order != null) {
                    order.add(name);
                }
            }
        }
        return attributes;
    }

    // Returns the value of the attribute, or an empty one for an attribute
    // that is not given.
    static String attribute(Map<String, String> attributes, String name) {
        String value = attributes.get(name);
        return (value == null) ? "" : value;
    }

    // Returns the attribute of the element, or an empty value.
    static String attribute(XMLNode node, String name) {
        String value = node.getAttribute(name);
        return (value == null) ? "" : value;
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
    void countOperations(long count) {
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
    static long clipOperations(List<SVGPath> clips) {
        long count = 0;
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

    // Returns those of the list from the index on, in a list of their own.
    private static List<SVGPath> from(List<SVGPath> paths, int index) {
        return new ArrayList<SVGPath>(paths.subList(Math.min(index, paths.size()), paths.size()));
    }

    // Takes those from the index on away from the list.
    private static void truncate(List<SVGPath> paths, int size) {
        if (paths.size() > size) {
            paths.subList(size, paths.size()).clear();
        }
    }

    // Draws the element, then the ones in it, in the order of the document. An
    // element that is used, by a use element or as a marker, is drawn even where
    // it is a template, as a symbol or a marker is.
    void draw(XMLNode node, boolean used) throws Exception {
        if (isForeign(node) && !root) {
            return;
        }
        int before = image.paths.size();
        int unpaintedBefore = unpainted.size();
        boolean outer = blended;
        blended = false;
        SVGBlend own = new SVGBlend();
        SVGState masked = drawElement(node, used, own);
        if (masked != null && masked.filter != null && (image.paths.size() > before
                || !masked.hidden && (unpainted.size() > unpaintedBefore || fillsRegion(node, masked)))) {
            addFilter(masked, before, from(unpainted, unpaintedBefore));
        }
        if (own.clips && image.paths.size() > before) {
            clipDrawn(masked, before, from(unpainted, unpaintedBefore), own.clip);
        }
        if (masked != null && masked.mask != null && image.paths.size() > before) {
            mask(masked, before, from(unpainted, unpaintedBefore));
        }
        if (own.isolates && blended) {
            image.isolate(before);
            blended = false;
        }
        if (own.opacity != 1f) {
            image.fade(own.opacity, before);
        }
        if (own.mode != null && image.blend(own.mode, before)) {
            blended = true;
        }
        blended = blended || outer;
        if (measuring == 0) {
            unpainted = new ArrayList<SVGPath>();
        }
    }

    // Returns true when the element is a group of nothing whose filter draws in a
    // region that is not its own.
    private boolean fillsRegion(XMLNode node, SVGState state) {
        if (!node.getLocalName().equals("g") || !node.getChildren().isEmpty()) {
            return false;
        }
        try {
            SVGFilter filter = SVGFilter.of(this, state);
            return filter != null && filter.userSpace;
        } catch (Exception e) {
            return false;
        }
    }

    // Makes what an element drew, the paths since before, a group that its filter
    // draws.
    private void addFilter(SVGState state, int before, List<SVGPath> unpainted) throws Exception {
        SVGFilter filter = SVGFilter.of(this, state);
        if (filter == null) {
            return;
        }
        List<SVGPath> group = from(image.paths, before);
        image.clipShapes.addAll(group);
        SVGPath path = SVGImage.newGroup(group);
        path.choices = state.choices;
        path.clips = state.clips;
        path.isolated = blended;
        path.filter = new SVGFilterDraw.ElementFilter(filter, state.matrix, state.viewport, unpainted);
        countOperations(filter.steps.size() + clipOperations(state.clips));
        truncate(image.paths, before);
        image.paths.add(path);
    }

    // Draws the element for draw, and returns its state when it has a mask or a
    // filter or its clip path waits, or null, and sets own to how what it draws is
    // composited.
    private SVGState drawElement(XMLNode node, boolean used, SVGBlend own) throws Exception {
        if (stack.size() + tspans > MAX_DEPTH) {
            throw depthError();
        }
        drawing.add(node);
        String name = node.getLocalName();
        if (!reusing.isEmpty()) {
            countReused();
            countAttributes(node);
        }
        List<String> order = new ArrayList<String>();
        Map<String, String> attributes = attributes(node, order);
        SVGState parent = stack.get(stack.size() - 1);
        SVGState state = elementState(parent, colorMap, rules, node, attributes, order);
        if (state.originInBox && !SVGState.isIdentity(state.transform)) {
            transformInBox(node, used, state, parent, attributes);
        }
        if (TEMPLATES.contains(name) && !used) {
            state.hidden = true;
        }
        if (name.equals("use")) {
            // The element it names is drawn as its child, moved by its x and y, and
            // so are its clip path, its mask and its filter
            state.matrix = movedByXY(state, attributes);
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
        int lines = (state.lines == null) ? 0 : state.lines.size();
        if (lines > ((parent.lines == null) ? 0 : parent.lines.size())) {
            state.lines.get(lines - 1).alpha = state.drawnFillAlpha();      // Faded with the element
        }
        if (state.clipPath != null && !state.hidden) {
            Clip[] clip = {null};
            own.clips = clip(state, null, clip);
            own.clip = clip[0];
        }
        SVGState masked = null;
        if (state.mask != null || state.filter != null || own.clips) {
            masked = state.copy();
            measuring++;
        }
        String[] size = useSize;
        useSize = new String[] {"", ""};
        double[] viewport = marker;
        marker = null;
        if (name.equals("svg") && root) {
            root = false;
            readRoot(state, attributes);
        } else if (name.equals("svg") || name.equals("symbol") && used) {
            if (embeddedRoot) {
                embeddedRoot = false;
                enterEmbeddedRoot(state, parent);
            }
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
                addText(node, state, attributes);
            }
        } else if (name.equals("use")) {
            drawUse(node, state, attributes);
        } else {
            drawShape(node, state, attributes);
        }
        stack.remove(stack.size() - 1);
        if (masked != null) {
            measuring--;
        }
        drawing.remove(node);
        return masked;
    }

    // Transforms the element about its transform-origin in the bounding box of the
    // shape, or of what is in it, not in the viewport.
    private void transformInBox(XMLNode node, boolean used, SVGState state, SVGState parent,
            Map<String, String> attributes) throws Exception {
        String name = node.getLocalName();
        double[] box = SVGGradient.bounds(shapeOperations(name, attributes, state));
        if (box == null && (CONTAINERS.contains(name) && !name.equals("svg")
                || name.equals("use") || name.equals("switch") || name.equals("image"))) {
            if (node == unmoved) {
                state.transform = SVGState.IDENTITY;
                state.matrix = parent.matrix;
            } else {
                SVGBox drawn = boxOf(node, used);
                if (!drawn.isEmpty()) {
                    box = new double[] {drawn.x0, drawn.y0, drawn.x1, drawn.y1};
                }
            }
        }
        if (box == null) {
            return;
        }
        if (state.origin == null || state.origin.isEmpty()) {
            state.origin = "0 0";
        }
        SVGState moved = state.copy();
        moved.viewport = new double[] {box[2] - box[0], box[3] - box[1]};
        state.matrix = SVGState.multiply(SVGState.multiply(SVGState.multiply(parent.matrix,
                new double[] {1, 0, 0, 1, box[0], box[1]}), moved.transformed()),
                new double[] {1, 0, 0, 1, -box[0], -box[1]});
    }

    // Returns the matrix of the state, moved by the x and the y of its use element.
    private static double[] movedByXY(SVGState state, Map<String, String> attributes) {
        return SVGState.multiply(state.matrix, new double[] {1, 0, 0, 1,
                viewportLength(state, attribute(attributes, "x"), state.viewport[0], 0.0),
                viewportLength(state, attribute(attributes, "y"), state.viewport[1], 0.0)});
    }

    // Reads the size and the viewBox of the svg element of the file.
    private void readRoot(SVGState state, Map<String, String> attributes) throws Exception {
        String width = attribute(attributes, "width");
        String height = attribute(attributes, "height");
        image.w = SVGImage.rootLength(state, width);
        image.h = SVGImage.rootLength(state, height);
        // viewbox in lower case when there is no viewBox, as an HTML
        // page's parser reads an inline svg, whose files keep it
        image.viewBox = attributes.containsKey("viewBox")
                ? attribute(attributes, "viewBox") : attribute(attributes, "viewbox");
        image.preserveAspectRatio = attribute(attributes, "preserveAspectRatio");
        image.hasUnits = SVGImage.hasUnit(width) || SVGImage.hasUnit(height);
        image.inUnits = image.viewBox.isEmpty() && image.w > 0f && image.h > 0f && image.hasUnits;
        state.viewport = new double[] {image.w, image.h};
        if (image.inUnits) {
            state.viewport = new double[] {image.w/SVGImage.PIXEL, image.h/SVGImage.PIXEL};
        }
        double[] box = SVGState.parseNumbers(image.viewBox);
        if (box != null && box.length == 4) {
            state.viewport = new double[] {box[2], box[3]};
        }
        enterRoot(state);
    }

    // Draws the element that a use element names, as its child.
    private void drawUse(XMLNode node, SVGState state, Map<String, String> attributes) throws Exception {
        XMLNode target = ids.get(href(node));
        // A use of an element being drawn, one the use is in, is a
        // circular reference, which SVG 1.1 section 5.6 makes an error,
        // and is not drawn. A marker is drawn on paths alone.
        if (target == null || target.getLocalName().equals("marker") || state.hidden
                || reusing.contains(target) || drawing.contains(target)) {
            return;
        }
        SVGState parent = state.copy();
        parent.context = new SVGState.Context();    // A context-fill in it is that of the use
        parent.context.state = state;
        parent.context.uses = target;
        stack.add(parent);
        reusing.add(target);
        useSize = new String[] {attribute(attributes, "width"), attribute(attributes, "height")};
        XMLNode copied = rules.setCopied(target);
        draw(target, true);
        rules.setCopied(copied);
        reusing.remove(target);
        stack.remove(stack.size() - 1);
    }

    // Draws a shape, a picture, a switch or a group of elements.
    private void drawShape(XMLNode node, SVGState state, Map<String, String> attributes) throws Exception {
        String name = node.getLocalName();
        List<PathOp> operations = shapeOperations(name, attributes, state);
        long count = reusing.isEmpty() ? 0 : operations.size();
        if (!state.hidden && !operations.isEmpty()) {
            count += clipOperations(state.clips) + ((state.dashArray != null) ? state.dashArray.length : 0);
        }
        countOperations(count);
        SVGState drawn = state.copy();
        if (name.equals("line")) {
            drawn.fill = Color.transparent;     // A line has no inside to fill
            drawn.fillCurrent = false;
            drawn.fillPattern = null;
        }
        List<double[]> vertices = null;
        if (!drawn.hidden && !drawn.invisible && !operations.isEmpty()
                && (drawn.markerStart != null || drawn.markerMid != null || drawn.markerEnd != null)
                && (name.equals("path") || name.equals("line") || name.equals("polyline") || name.equals("polygon"))) {
            vertices = vertices(operations);    // Before addPath moves the points
        }
        if (name.equals("image")) {
            addPicture(drawn, attributes, node);
        }
        if (drawn.dashArray != null && !operations.isEmpty() && !attribute(attributes, "pathLength").isEmpty()) {
            drawn.fitDashes(operations, attribute(attributes, "pathLength"));
        }
        if (vertices == null) {
            addPath(drawn, operations);
        } else {
            addMarkedPath(drawn, operations, vertices);
        }

        if (name.equals("switch")) {
            drawSwitch(node);
            return;
        }
        // What is in a shape or a picture is not drawn, nor what is in an element
        // that is none of SVG's
        if (operations.isEmpty() && CONTAINERS.contains(name)) {
            for (XMLNode child : node.getChildren()) {
                draw(child, false);
            }
        }
    }

    // Returns true when the element is in another namespace than SVG.
    private static boolean isForeign(XMLNode node) {
        String namespace = node.getNamespace();
        return namespace != null && !namespace.isEmpty() && !namespace.equals(NAMESPACE);
    }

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
    static final class Switch {
        private final List<XMLNode> children = new ArrayList<XMLNode>();
        private final List<List<String>> languages = new ArrayList<List<String>>();
        private int chosen = -1;    // The child drawn in the language of the PDF, or -1

        // The test of the systemLanguage of an element: a switch of the one child.
        private Switch(List<String> languages) {
            this.languages.add(languages);
        }

        private Switch(XMLNode node) {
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
            if (!SVGState.trim(language).isEmpty()) {
                languages.add(primaryLanguage(language));
            }
        }
        return languages;
    }

    // Returns the primary subtag of a language, en-US's en, in lower case, and
    // en for no language.
    static String primaryLanguage(String language) {
        if (language == null) {
            return "en";
        }
        language = SVGState.trim(language);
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
        Switch test = tests.get(node);
        if (test == null) {
            test = new Switch(languages(value));
            tests.put(node, test);
            image.switches.add(test);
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
    private void drawSwitch(XMLNode node) throws Exception {
        Switch choice = switches.get(node);
        if (choice == null) {
            choice = new Switch(node);
            switches.put(node, choice);
            image.switches.add(choice);
        }
        SVGState state = stack.get(stack.size() - 1);
        List<Choice> choices = state.choices;
        for (int i = 0; i < choice.children.size(); i++) {
            state.choices = withChoice(choices, new Choice(choice, i));
            draw(choice.children.get(i), false);
        }
    }

    // Returns true when the value of a property that is an attribute too is one to
    // use for it: a length that can be read, and auto for the sizes that have it.
    // The attribute stays for any other, such as a calc(). An svg element in another
    // has the sizes of its attributes alone, as in a browser, and that of the file
    // those of its style unless they are of the page around it.
    private static boolean givesGeometry(
            SVGState state, String name, String value, XMLNode node, SVGStyleSheet rules) {
        value = SVGState.trim(value);
        boolean size = name.equals("width") || name.equals("height");
        if (node.getLocalName().equals("svg")
                && (node != rules.document || !size || value.equals("auto") || value.endsWith("%"))) {
            return false;
        }
        boolean radius = name.equals("rx") || name.equals("ry");
        if (value.equals("auto")) {
            return size || radius;
        }
        Double length = state.length(value, 100.0);
        return length != null && (length >= 0.0 || !radius && (name.endsWith("x") || name.endsWith("y")));
    }

    // Returns the state of an element whose parent has the given one: its
    // presentation attributes, in their order, then the rules of the style
    // sheet for it, the least specific first, then its style attribute, and its
    // transform.
    static SVGState elementState(SVGState parent, ColorMap colorMap, SVGStyleSheet rules, XMLNode node,
            Map<String, String> attributes, List<String> order) {
        SVGState state = parent.copy();
        state.maskMode = null;
        state.background = 0;
        state.backgroundAlpha = 0f;
        state.parentFontSize = parent.fontSize;
        state.parentFontWeight = parent.fontWeight;
        state.ownOpacity = 1f;
        state.ownShift = 0.0;
        state.undisplayed = false;
        state.nonScaling = false;
        state.clipPath = null;
        state.mask = null;
        state.filter = null;
        state.maskAlpha = false;
        state.overflow = null;
        state.blend = null;
        state.isolation = null;
        state.transform = SVGState.IDENTITY;
        state.origin = null;
        state.originInBox = false;
        List<SVGState.Declaration> declarations =
                rules.declarationsFor(node, attribute(attributes, "style"), state);
        // The font size first, which the em of the other properties are of
        if (attributes.containsKey("font-size")) {
            set(state, parent, colorMap, rules, "font-size", attributes.get("font-size"));
        }
        for (SVGState.Declaration declaration : declarations) {
            if (declaration.name.equals("font-size") || declaration.name.equals("font")) {
                set(state, parent, colorMap, rules, declaration.name, declaration.value);
            }
        }
        for (String name : order) {
            if (name.equals("font-size") || ONLY_CSS.contains(name)) {
                continue;   // Those are properties of CSS, which are no attributes
            }
            if (name.equals("transform")) {
                double[] matrix = SVGState.parseTransform(attributes.get(name), null);
                if (matrix != null) {
                    state.transform = matrix;
                }
                continue;
            }
            set(state, parent, colorMap, rules, name, attributes.get(name));
        }
        boolean geometry = node != null && !node.getLocalName().equals("text")
                && !node.getLocalName().equals("tspan");
        for (SVGState.Declaration declaration : declarations) {
            if (geometry && GEOMETRY.contains(declaration.name)) {
                // Its size and place, which are properties too, win over the attributes
                String value = rules.valueOf(declaration.value, state.variables);
                if (value != null && declaration.name.equals("d")) {
                    value = pathOf(value);
                }
                if (value != null && (declaration.name.equals("d")
                        || givesGeometry(state, declaration.name, value, node, rules))) {
                    attributes.put(declaration.name, value);
                }
            } else if (!declaration.name.equals("font-size")) {
                float fontSize = state.fontSize;
                set(state, parent, colorMap, rules, declaration.name, declaration.value);
                state.fontSize = fontSize;      // A font may be before the font-size that was read first
            }
        }
        state.hidden = state.hidden || state.undisplayed;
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
        if (state.decoration != 0) {
            int fill = state.fillCurrent ? state.color : state.fill;
            SVGText.Line line = new SVGText.Line(
                    state.decoration, state.invisible ? Color.transparent : fill, state.drawnFillAlpha());
            state.decoration = 0;
            state.lines = (state.lines == null)
                    ? new ArrayList<SVGText.Line>() : new ArrayList<SVGText.Line>(state.lines);
            state.lines.add(line);
        }
        if (!SVGState.isIdentity(state.transform)) {
            state.matrix = SVGState.multiply(parent.matrix, state.transformed());
        }
        return state;
    }

    // Returns the path data of a d property, path("..."), or null for another.
    private static String pathOf(String value) {
        if (!value.startsWith("path(")) {
            return null;
        }
        value = SVGState.trim(value.substring(5));
        int start = 0;
        int end = value.endsWith(")") ? value.length() - 1 : value.length();
        while (start < end && "\"' \t\r\n".indexOf(value.charAt(start)) >= 0) {
            start++;
        }
        while (end > start && "\"' \t\r\n".indexOf(value.charAt(end - 1)) >= 0) {
            end--;
        }
        return value.substring(start, end);
    }

    // Sets a property of the state of an element, with its variables read.
    private static void set(SVGState state, SVGState parent, ColorMap colorMap, SVGStyleSheet rules,
            String name, String text) {
        String value = rules.valueOf(text, state.variables);
        if (value == null && !rules.namesVariable(text)) {
            return;
        }
        String keyword = (value == null) ? "unset" : SVGState.trim(value);  // As if it were not given at all
        if (keyword.equals("unset")) {
            keyword = "inherit";
            if (name.equals("opacity") || name.equals("baseline-shift")) {  // Which are not inherited
                keyword = "initial";
            }
        }
        if (keyword.equals("inherit") && state.copyProperty(parent, name)
                || keyword.equals("initial") && state.copyProperty(new SVGState(), name) || value == null) {
            return;
        }
        state.setProperty(colorMap, name, value);
    }

    // Returns the PDF path operations of an element that draws a path or a
    // basic shape, in its user space, and none for another element or a shape
    // of no size.
    static List<PathOp> shapeOperations(String name, Map<String, String> attributes, SVGState state) {
        SVGImage.ShapeBuilder b = new SVGImage.ShapeBuilder();
        if (name.equals("path")) {
            // Path data that is in error is drawn up to there, as SVG 1.1 section
            // 8.3.2 says, and so is data that does not start with a moveto
            List<PathOp> operations = SVG.toPDF(SVG.getOperations(attribute(attributes, "d")));
            if (!operations.isEmpty() && operations.get(0).cmd != 'M') {
                return new ArrayList<PathOp>();
            }
            return operations;
        } else if (name.equals("rect")) {
            double x = number(attributes, "x", state);
            double y = number(attributes, "y", state);
            double w = number(attributes, "width", state);
            double h = number(attributes, "height", state);
            if (w <= 0.0 || h <= 0.0) {
                return b.operations;
            }
            // A radius that is not given is the other one, and neither is
            // more than half the side.
            double[] radii = radii(attributes, state);
            double rx = Math.min(radii[0], w/2.0);
            double ry = Math.min(radii[1], h/2.0);
            if (rx <= 0.0 || ry <= 0.0) {
                b.moveTo(x, y);
                b.lineTo(x + w, y);
                b.lineTo(x + w, y + h);
                b.lineTo(x, y + h);
                b.closePath();
                return b.operations;
            }
            double kx = SVGImage.KAPPA*rx;
            double ky = SVGImage.KAPPA*ry;
            b.moveTo(x + rx, y);
            b.lineTo(x + w - rx, y);
            b.curveTo(x + w - rx + kx, y, x + w, y + ry - ky, x + w, y + ry);
            b.lineTo(x + w, y + h - ry);
            b.curveTo(x + w, y + h - ry + ky, x + w - rx + kx, y + h, x + w - rx, y + h);
            b.lineTo(x + rx, y + h);
            b.curveTo(x + rx - kx, y + h, x, y + h - ry + ky, x, y + h - ry);
            b.lineTo(x, y + ry);
            b.curveTo(x, y + ry - ky, x + rx - kx, y, x + rx, y);
            b.closePath();
        } else if (name.equals("circle")) {
            double r = number(attributes, "r", state);
            if (r <= 0.0) {
                return b.operations;
            }
            b.ellipse(number(attributes, "cx", state), number(attributes, "cy", state), r, r);
        } else if (name.equals("ellipse")) {
            double[] radii = radii(attributes, state);      // One that is not given is the other
            if (radii[0] <= 0.0 || radii[1] <= 0.0) {
                return b.operations;
            }
            b.ellipse(number(attributes, "cx", state), number(attributes, "cy", state), radii[0], radii[1]);
        } else if (name.equals("line")) {
            b.moveTo(number(attributes, "x1", state), number(attributes, "y1", state));
            b.lineTo(number(attributes, "x2", state), number(attributes, "y2", state));
        } else if (name.equals("polyline") || name.equals("polygon")) {
            double[] points = SVG.readPoints(attribute(attributes, "points"), new boolean[1]);
            if (points.length < 4) {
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

    // Returns a coordinate or a size of a shape, 0 for one it cannot read.
    private static double number(Map<String, String> attributes, String name, SVGState state) {
        double whole;
        switch (name) {
        case "x":
        case "cx":
        case "x1":
        case "x2":
        case "width":
            whole = state.viewport[0];
            break;
        case "y":
        case "cy":
        case "y1":
        case "y2":
        case "height":
            whole = state.viewport[1];
            break;
        default:
            whole = state.diagonal();
            break;
        }
        String value = attribute(attributes, name);
        Double length = state.length(value, whole);
        if (length != null) {
            return length;
        }
        Float large = SVGState.parseLength(value);      // One too large for its unit is not 0
        return (large != null && Float.isInfinite(large)) ? (double) large : 0.0;
    }

    // Returns the rx and the ry of a rectangle or an ellipse: one that is not
    // given, is auto or is not a length of zero or more is the other one.
    private static double[] radii(Map<String, String> attributes, SVGState state) {
        Double rx = state.length(attribute(attributes, "rx"), state.viewport[0]);
        Double ry = state.length(attribute(attributes, "ry"), state.viewport[1]);
        boolean hasX = rx != null && rx >= 0.0;
        boolean hasY = ry != null && ry >= 0.0;
        if (!hasX && !hasY) {
            return new double[] {0.0, 0.0};
        }
        return new double[] {hasX ? rx : ry, hasY ? ry : rx};
    }

    // Keeps the operations of what is not painted, for the bounding box of the
    // element it is in, when that is needed.
    private void addUnpainted(List<PathOp> operations, double[] m) {
        if (measuring == 0) {
            return;
        }
        SVGPath path = SVGImage.newGroup(null);
        path.operations = operations;
        SVGImage.transform(m, path.operations);
        unpainted.add(path);
        image.clipShapes.add(path);     // Scaled and moved with the image
        countOperations(operations.size());
    }

    // Gives the svg element of the file its background, and its transform, which
    // moves the image as it is drawn, after its viewBox is fitted to its size, and
    // around the middle of it unless its transform-origin says where.
    private void enterRoot(SVGState state) throws Exception {
        boolean moves = !SVGState.isIdentity(state.transform);
        if (!moves && state.backgroundAlpha == 0f) {
            return;
        }
        double pixel = image.hasUnits ? 0.75 : 1.0;
        double w = ((double) image.w)/pixel;
        double h = ((double) image.h)/pixel;
        double[] fitted = SVGState.IDENTITY;
        double[] box = SVGState.parseNumbers(image.viewBox);
        if (box != null && box.length == 4 && box[2] > 0.0 && box[3] > 0.0) {
            if (w == 0.0 && h == 0.0) {
                w = box[2];
                h = box[3];
            } else if (w == 0.0) {
                w = h*box[2]/box[3];
            } else if (h == 0.0) {
                h = w*box[3]/box[2];
            }
            double[] fit = SVGImage.fit(box, w, h, image.preserveAspectRatio);
            fitted = new double[] {fit[0], 0, 0, fit[1], fit[2] - box[0]*fit[0], fit[3] - box[1]*fit[1]};
        }
        double[] inverse = SVGRaster.finiteInverse(fitted);
        if (inverse == null || !(w > 0.0 && h > 0.0)) {
            return;
        }
        if (moves) {
            SVGState moved = state.copy();
            moved.viewport = new double[] {w, h};
            if (moved.origin == null || moved.origin.isEmpty()) {
                moved.origin = "50% 50%";
            }
            state.matrix = SVGState.multiply(inverse, SVGState.multiply(moved.transformed(), fitted));
        }
        if (state.backgroundAlpha > 0f && !state.hidden) {
            SVGState behind = new SVGState();
            behind.matrix = inverse;
            behind.fill = state.background;
            behind.fillAlpha = state.backgroundAlpha;
            behind.choices = state.choices;
            addPath(behind, new SVGBox(0.0, 0.0, w, h).operations(SVGState.IDENTITY));
        }
    }

    // Does what enterRoot does for a file in an image element, whose size is that of
    // the viewport it is in.
    private void enterEmbeddedRoot(SVGState state, SVGState around) throws Exception {
        if (!SVGState.isIdentity(state.transform) && (state.origin == null || state.origin.isEmpty())) {
            state.origin = "50% 50%";
            state.matrix = SVGState.multiply(around.matrix, state.transformed());
        }
        if (state.backgroundAlpha == 0f || state.hidden) {
            return;
        }
        SVGState behind = new SVGState();
        behind.matrix = around.matrix;
        behind.fill = state.background;
        behind.fillAlpha = state.backgroundAlpha;
        behind.clips = around.clips;
        behind.choices = around.choices;
        addPath(behind, new SVGBox(0.0, 0.0, around.viewport[0], around.viewport[1]).operations(SVGState.IDENTITY));
    }

    // Takes the fill away from the state.
    private static void removeFill(SVGState state) {
        state.fill = Color.transparent;
        state.fillGradient = null;
        state.fillPattern = null;
        state.fillCurrent = false;
    }

    // Takes the stroke away from the state.
    private static void removeStroke(SVGState state) {
        state.stroke = Color.transparent;
        state.strokeGradient = null;
        state.strokePattern = null;
        state.strokeCurrent = false;
    }

    // Adds a path with markers, in the order of its paint-order: its fill, its
    // stroke and the markers.
    private void addMarkedPath(SVGState state, List<PathOp> operations, List<double[]> vertices) throws Exception {
        SVGState.Context context = new SVGState.Context();
        context.state = state;
        double[] box = SVGGradient.bounds(operations);
        if (box != null) {
            context.box = new ArrayList<PathOp>();
            context.box.add(new PathOp('M', (float) box[0], (float) box[1]));
            context.box.add(new PathOp('L', (float) box[2], (float) box[3]));
        }
        SVGState first = state.copy();
        SVGState last = state.copy();
        if (state.markersAt == 0) {
            removeFill(last);
            removeStroke(last);
        } else if (state.markersAt == 1 && state.strokeFirst) {
            removeFill(first);
            removeStroke(last);
        } else if (state.markersAt == 1) {
            removeStroke(first);
            removeFill(last);
        }
        if (state.markersAt < 2) {
            addPath(first, copyOf(operations));
        }
        drawMarkers(state, context, vertices);
        if (state.markersAt > 0) {
            addPath(last, operations);
        }
    }

    // Returns the bounding box of what an element draws, in the user space it is in,
    // by drawing it once more without its transform, once for each place it has other
    // sizes in. The size of a text is not known yet, so it is in none.
    private SVGBox boxOf(XMLNode node, boolean used) throws Exception {
        SVGState around = stack.get(stack.size() - 1);
        // The element, and what the sizes in it depend on where it is used. A template
        // that is used is drawn, which is not where it stands.
        List<Object> key = Arrays.<Object>asList(node, used, used ? useSize[0] : "", used ? useSize[1] : "",
                around.viewport[0], around.viewport[1], around.fontSize);
        SVGBox known = boxes.get(key);
        if (known != null) {
            return known;
        }
        double[] inverse = SVGRaster.finiteInverse(around.matrix);
        if (inverse == null) {
            return SVGBox.NONE;
        }
        int before = image.paths.size();
        boolean outer = blended;
        int unpaintedBefore = unpainted.size();
        String[] size = useSize;
        double[] viewport = marker;
        XMLNode measured = unmoved;
        unmoved = node;
        measuring++;
        drawing.remove(node);
        draw(node, used);
        drawing.add(node);
        measuring--;
        useSize = size;
        marker = viewport;
        unmoved = measured;
        blended = outer;
        SVGBox box = image.extent(from(image.paths, before), inverse, false);
        box = box.with(image.extent(from(unpainted, unpaintedBefore), inverse, false));
        truncate(image.paths, before);
        truncate(unpainted, unpaintedBefore);
        boxes.put(key, box);
        return box;
    }

    // Finds the bounding box of the use whose gradient or pattern the state paints
    // with, by drawing once more what it names.
    private void measureContexts(SVGState state) throws Exception {
        measureContext(state.fillContext, state.fillGradient != null || state.fillPattern != null);
        measureContext(state.strokeContext, state.strokeGradient != null || state.strokePattern != null);
    }

    private void measureContext(SVGState.Context context, boolean paints) throws Exception {
        if (context == null || context.uses == null || !paints) {
            return;
        }
        XMLNode target = context.uses;
        context.uses = null;
        double[] inverse = SVGRaster.finiteInverse(context.state.matrix);
        if (inverse == null) {
            return;
        }
        int before = image.paths.size();
        boolean outer = blended;
        int unpaintedBefore = unpainted.size();
        boolean reused = reusing.contains(target);
        SVGState around = context.state.copy();
        around.context = null;
        stack.add(around);
        reusing.add(target);
        measuring++;
        String[] size = useSize;
        double[] viewport = marker;
        XMLNode copied = rules.setCopied(target);
        draw(target, true);
        rules.setCopied(copied);
        useSize = size;
        marker = viewport;
        measuring--;
        if (!reused) {
            reusing.remove(target);
        }
        stack.remove(stack.size() - 1);
        blended = outer;
        SVGBox box = image.extent(from(image.paths, before), inverse, false);
        box = box.with(image.extent(from(unpainted, unpaintedBefore), inverse, false));
        truncate(image.paths, before);
        truncate(unpainted, unpaintedBefore);
        if (!box.isEmpty()) {
            context.box = box.operations(SVGState.IDENTITY);
        }
    }

    // Makes a subpath of no length, which a PDF does not draw the square caps of,
    // one of the least length, along the x of the user space.
    private static void stretchDots(List<PathOp> operations, double[] m) {
        double length = SVGCurve.distance(m[0], m[1]);
        if (!(length > 0.0)) {
            return;
        }
        int end;
        for (int i = 0; i < operations.size(); i = end) {
            PathOp start = operations.get(i);
            end = i + 1;
            boolean same = start.cmd == 'M';
            for (; end < operations.size() && operations.get(end).cmd != 'M'; end++) {
                PathOp op = operations.get(end);
                same = same && op.x == start.x && op.y == start.y
                        && (op.cmd != 'C' || op.x1 == op.x && op.y1 == op.y && op.x2 == op.x && op.y2 == op.y);
            }
            if (same && end > i + 1 && operations.get(i + 1).cmd != 'Z') {
                for (PathOp op : operations.subList(i + 1, end)) {
                    op.cmd = 'L';
                    op.x += (float) (m[0]/length*0.02);
                    op.y += (float) (m[1]/length*0.02);
                }
            }
        }
    }

    // Adds the operations of a path or a shape to the image, in the space of
    // the svg element, with what the state draws them with, unless they draw
    // nothing: a shape in <defs> or of no size, or with neither a fill nor a
    // stroke.
    private void addPath(SVGState state, List<PathOp> operations) throws Exception {
        double[] m = state.matrix;
        double det = m[0]*m[3] - m[1]*m[2];
        if (state.hidden || operations.isEmpty() || det == 0.0) {
            return;
        }
        if (state.invisible) {
            addUnpainted(operations, m);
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
        measureContexts(state);
        if (state.fillGradient != null && !state.fillCurrent && path.fill != Color.transparent) {
            SVGGradient.Fill f = state.fillGradient.fill(
                    state, state.fillContext, operations, 0.0, image.shadingPieces);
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
            double reach = SVGImage.strokeReach(state.strokeWidth, state.miterLimit);
            SVGGradient.Fill f = state.strokeGradient.fill(
                    state, state.strokeContext, operations, reach, image.shadingPieces);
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
            SVGPattern.Fill f = patternFill(state.fillPattern, state, state.fillContext, operations);
            if (f != null) {
                path.pattern = f;
                path.fill = Color.black;    // Not drawn: the pattern is
                path.fillAlpha = state.fillOpacity*state.opacity;
            }
        }
        if (state.strokePattern != null && state.strokeWidth > 0f) {
            SVGPattern.Fill f = patternFill(state.strokePattern, state, state.strokeContext, operations);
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
            addUnpainted(operations, m);
            return;
        }
        double scale = Math.sqrt(Math.abs(det));
        if (state.nonScaling) {     // As wide in the image as it says, whatever the transform
            scale = 1.0;
            path.nonScaling = true;
        } else if (path.stroke != Color.transparent) {
            path.pen = SVGImage.strokePen(m);
        }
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
        SVGImage.transform(m, operations);
        if (path.stroke != Color.transparent && state.lineCap == CapStyle.PROJECTING_SQUARE) {
            stretchDots(operations, m);
        }
        image.paths.add(path);
    }

    // What a clipPath element clips to: a path, the union of its shapes, or its
    // texts when it has none, and the clip paths of its own, inside which it is.
    // What a path cannot hold, several shapes of which one is even-odd or has a
    // clip path of its own, or shapes and texts, is what a mask draws.
    static final class Clip {
        final SVGPath path = new SVGPath();
        List<SVGPath> outer = new ArrayList<SVGPath>();
        List<SVGPath> mask = null;
        Clip within = null;     // The clip path of the clip path, when that is a mask too, or null

        Clip() {
            path.operations = new ArrayList<PathOp>();
        }
    }

    // Returns the clip paths with more after them, in a new list, as a state never
    // changes them in place, or null for none.
    private static List<SVGPath> withClips(List<SVGPath> clips, List<SVGPath> more) {
        List<SVGPath> with = (clips == null) ? new ArrayList<SVGPath>() : new ArrayList<SVGPath>(clips);
        if (more != null) {
            with.addAll(more);
        }
        return with.isEmpty() ? null : with;
    }

    // Adds the clip path the clip-path of the element names to those of the
    // state, when it can before the element is drawn: one in objectBoundingBox
    // units, for which there are no operations, null, and one that is a mask,
    // which it sets found to, wait until then, and it returns true. A clip path
    // that is not there, or that is being read, is left out; one with neither a
    // shape nor a glyph hides the element, as SVG clips all of it away.
    private boolean clip(SVGState state, List<PathOp> operations, Clip[] found) throws Exception {
        found[0] = null;
        XMLNode node = ids.get(state.clipPath);
        if (node == null || !node.getLocalName().equals("clipPath") || reusing.contains(node)) {
            return false;
        }
        double[] box = SVGState.IDENTITY;
        if (SVGState.trim(attribute(node, "clipPathUnits")).equals("objectBoundingBox")) {
            double[] b = (operations == null) ? null : SVGGradient.bounds(operations);
            if (b == null) {
                return operations == null;
            }
            if (!(b[2] > b[0] && b[3] > b[1])) {
                state.hidden = true;
                return false;
            }
            box = new double[] {b[2] - b[0], 0, 0, b[3] - b[1], b[0], b[1]};
        }
        Clip clip = readClip(node, state.matrix, box, state.viewport);
        if (clip == null) {
            state.hidden = true;
            return false;
        }
        state.clips = withClips(state.clips, clip.outer);
        if (clip.mask != null) {
            found[0] = clip;
            return true;
        }
        state.clips = withClips(state.clips, Collections.singletonList(clip.path));
        found[0] = clip.within;
        return clip.within != null;
    }

    // Reads the clipPath element for the user space of the matrix, in which the
    // box takes its units, or returns null for one that clips all away. Its
    // shapes are those of its children, or that a use in it names, moved by its x
    // and y. A clip path of one shape keeps the clip-rule of the shape; several
    // are one path whose nonzero rule draws their union, each turned the same way
    // round, as opposite ways would cancel out where they overlap. It is read
    // again for each element it clips, as the matrices of its texts are.
    private Clip readClip(XMLNode clipPath, double[] matrix, double[] box, double[] viewport) throws Exception {
        XMLNode copied = rules.setCopied(null);
        if (stack.size() + tspans + reusing.size() > 2*MAX_DEPTH) {
            throw depthError();
        }
        reusing.add(clipPath);
        Clip clip = readClipOnce(clipPath, matrix, box, viewport);
        reusing.remove(clipPath);
        rules.setCopied(copied);
        return clip;
    }

    private Clip readClipOnce(XMLNode clipPath, double[] matrix, double[] box, double[] viewport) throws Exception {
        countAttributes(clipPath);
        SVGState base = inherited(clipPath).copy();
        base.hidden = false;    // A clipPath element is not displayed anyway
        base.viewport = viewport;
        base.matrix = SVGState.multiply(SVGState.multiply(matrix, base.transformed()), box);
        base.opacity = 1f;
        base.clips = null;
        Clip clip = new Clip();
        Clip[] inner = {null};
        if (base.clipPath != null) {
            SVGState own = base.copy();
            own.matrix = matrix;
            clip(own, null, inner);
            if (own.hidden) {
                return null;
            }
            clip.outer = withClips(own.clips, null);
            clip.within = inner[0];
        }
        base.clipPath = null;
        List<SVGPath> parts = new ArrayList<SVGPath>();
        List<SVGPath> texts = new ArrayList<SVGPath>();
        long read = 0;      // What is read of the texts
        // The texts and the shapes, in the masks of their clip paths
        List<SVGPath> maskedTexts = new ArrayList<SVGPath>();
        List<SVGPath> maskedParts = new ArrayList<SVGPath>();
        boolean wrapped = false;
        boolean masked = false;
        for (XMLNode child : clipPath.getChildren()) {
            countAttributes(child);
            List<String> order = new ArrayList<String>();
            Map<String, String> attributes = attributes(child, order);
            SVGState shape = elementState(base, colorMap, rules, child, attributes, order);
            XMLNode node = child;
            String name = child.getLocalName();
            List<SVGState> own = new ArrayList<SVGState>();     // The states with the clip paths of the shape
            if (name.equals("use")) {
                shape.matrix = movedByXY(shape, attributes);
                own.add(shape);
                XMLNode target = ids.get(href(child));
                if (target == null) {
                    continue;
                }
                countAttributes(target);
                order = new ArrayList<String>();
                attributes = attributes(target, order);
                XMLNode copied = rules.setCopied(target);
                shape = elementState(shape, colorMap, rules, target, attributes, order);
                rules.setCopied(copied);
                node = target;
                name = target.getLocalName();
            }
            own.add(shape);
            if (shape.hidden || shape.invisible) {
                continue;
            }
            SVGPath path = new SVGPath();
            path.fill = Color.black;
            path.operations = new ArrayList<PathOp>();
            List<PathOp> operations = null;
            if (name.equals("text")) {
                SVGText text = readClipText(node, shape.copy(), attributes);
                read += text.operations();
                double[] m = shape.matrix;
                if (!text.clips() || m[0]*m[3] - m[1]*m[2] == 0.0) {
                    continue;
                }
                path.text = text;
            } else {
                operations = shapeOperations(name, attributes, shape);
                if (operations.isEmpty()) {
                    continue;
                }
            }
            boolean hidden = false;
            List<Clip> wraps = new ArrayList<Clip>();   // The clip paths of the shape that are masks
            for (SVGState of : own) {
                if (of.clipPath == null) {
                    continue;
                }
                SVGState state = of.copy();
                state.clips = path.clips;
                clip(state, operations, inner);
                hidden = hidden || state.hidden;
                path.clips = state.clips;
                for (Clip wrap = inner[0]; wrap != null; wrap = wrap.within) {
                    wraps.add(wrap);
                }
            }
            if (hidden) {
                continue;
            }
            masked = masked || path.clips != null && !path.clips.isEmpty();
            SVGPath drawn = path;
            for (Clip wrap : wraps) {
                List<SVGPath> group = new ArrayList<SVGPath>();
                group.add(drawn);
                drawn = SVGImage.newGroup(group);
                image.clipShapes.addAll(group);
                drawn.mask = wrap.mask;
                drawn.maskAlpha = true;
                drawn.flat = wrap.path;
            }
            wrapped = wrapped || !wraps.isEmpty();
            if (path.text != null) {
                texts.add(path);
                maskedTexts.add(drawn);
                continue;
            }
            maskedParts.add(drawn);
            SVGImage.transform(shape.matrix, operations);
            path.operations = operations;
            path.evenOdd = shape.clipEvenOdd;
            masked = masked || name.equals("path") && (path.evenOdd || turnsBothWays(operations));
            parts.add(path);
        }
        long count = clipPath.getChildren().size() + read;
        int shapes = parts.size() + texts.size();
        if (shapes == 0) {
            countOperations(count);
            return null;
        }
        if (shapes == 1) {
            // The clip paths of the only shape are clip paths of the element
            masked = false;
            SVGPath path = texts.isEmpty() ? parts.get(0) : texts.get(0);
            clip.outer = withClips(clip.outer, path.clips);
            path.clips = null;
        }
        masked = masked || wrapped || !parts.isEmpty() && !texts.isEmpty();
        if (masked) {
            clip.mask = withClips(maskedTexts, maskedParts);
            image.clipShapes.addAll(clip.mask);
        }
        for (SVGPath part : parts) {
            List<PathOp> operations = part.operations;
            clip.path.evenOdd = part.evenOdd && parts.size() == 1;
            if (masked) {
                operations = copyOf(operations);
            }
            if (parts.size() > 1 && area(operations) < 0.0) {
                operations = reversed(operations);
            }
            clip.path.operations.addAll(operations);
        }
        if (parts.isEmpty()) {
            clip.path.parts = texts;
            clip.path.glyphs = (int) read;
            if (!masked) {
                image.clipShapes.addAll(texts);
            }
        }
        image.clipShapes.add(clip.path);
        countOperations(count + clip.path.operations.size());
        return clip;
    }

    // Returns a text of a clip path, which is black whatever its colors.
    private SVGText readClipText(XMLNode node, SVGState state, Map<String, String> attributes) throws Exception {
        state.fill = Color.black;
        state.stroke = Color.transparent;
        state.fillCurrent = false;
        state.strokeCurrent = false;
        state.fillAlpha = 1f;
        state.fillOpacity = 1f;
        state.opacity = 1f;
        state.fillGradient = null;
        state.strokeGradient = null;
        clipping = true;
        SVGText text = readText(node, state, attributes);
        clipping = false;
        return text;
    }

    // Clips what an element drew, the paths since before, to a clip path that had
    // to wait for it: one in objectBoundingBox units, or one that is a mask, given.
    // The bounding box of an element with text is not known until its fonts are,
    // so there one in those units is left out.
    private void clipDrawn(SVGState state, int before, List<SVGPath> unpainted, Clip clip) throws Exception {
        if (clip == null) {
            List<PathOp> operations = new ArrayList<PathOp>();
            unpainted.addAll(from(image.paths, before));
            if (!addOperations(unpainted, operations)) {
                return;
            }
            countOperations(operations.size());
            double[] inverse = SVGGradient.inverse(state.matrix);
            if (inverse == null) {
                return;
            }
            SVGImage.transform(inverse, operations);
            SVGState own = state.copy();
            own.hidden = false;
            own.clips = null;
            Clip[] found = {null};
            clip(own, operations, found);
            clip = found[0];
            if (own.hidden) {
                truncate(image.paths, before);
                return;
            }
            clipPaths(image.paths.subList(before, image.paths.size()), own.clips);
        }
        for (; clip != null; clip = clip.within) {
            List<SVGPath> group = from(image.paths, before);
            image.clipShapes.addAll(group);
            SVGPath path = SVGImage.newGroup(group);
            path.choices = state.choices;
            path.mask = clip.mask;
            path.maskAlpha = true;
            path.flat = clip.path;
            path.isolated = blended;
            truncate(image.paths, before);
            image.paths.add(path);
        }
    }

    // Adds the clip paths to those of the paths, and of what is in them.
    private void clipPaths(List<SVGPath> paths, List<SVGPath> clips) {
        countOperations(paths.size()*(1 + clipOperations(clips)));
        for (SVGPath path : paths) {
            path.clips = withClips(path.clips, clips);
            if (path.group != null && path.filter == null) {
                clipPaths(path.group, clips);
            }
        }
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
    private void mask(SVGState state, int before, List<SVGPath> unpainted) throws Exception {
        XMLNode node = ids.get(state.mask);
        if (node == null || !node.getLocalName().equals("mask") || reusing.contains(node) || drawing.contains(node)) {
            return;
        }
        List<SVGPath> group = from(image.paths, before);
        Map<String, String> attributes = new HashMap<String, String>();
        SVGState base = stateOf(node, state, attributes);
        boolean maskAlpha = base.maskAlpha;
        if ("alpha".equals(state.maskMode)) {
            maskAlpha = true;
        } else if ("luminance".equals(state.maskMode)) {
            maskAlpha = false;
        }
        boolean linear = base.linear && !maskAlpha;
        boolean userSpace = SVGState.trim(attribute(attributes, "maskUnits")).equals("userSpaceOnUse");
        boolean inBox = SVGState.trim(attribute(attributes, "maskContentUnits")).equals("objectBoundingBox");
        double[] box = null;    // The x, y, width and height of the bounding box, or null
        if (!userSpace || inBox) {
            List<PathOp> operations = new ArrayList<PathOp>();
            unpainted.addAll(group);
            if (addOperations(unpainted, operations)) {
                countOperations(operations.size());
                box = boundingBox(operations, state.matrix);
                if (box == null && !userSpace) {
                    truncate(image.paths, before);      // In a mask of no size
                    return;
                }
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
            x = viewportLength(state, attribute(attributes, "x"), viewport[0], -0.1*viewport[0]);
            y = viewportLength(state, attribute(attributes, "y"), viewport[1], -0.1*viewport[1]);
            w = viewportLength(state, attribute(attributes, "width"), viewport[0], 1.2*viewport[0]);
            h = viewportLength(state, attribute(attributes, "height"), viewport[1], 1.2*viewport[1]);
            known = viewport[0] > 0.0 && viewport[1] > 0.0 || w > 0.0 && h > 0.0;
        } else if (known) {
            x = box[0] + SVGGradient.fraction(attribute(attributes, "x"), -0.1)*box[2];
            y = box[1] + SVGGradient.fraction(attribute(attributes, "y"), -0.1)*box[3];
            w = SVGGradient.fraction(attribute(attributes, "width"), 1.2)*box[2];
            h = SVGGradient.fraction(attribute(attributes, "height"), 1.2)*box[3];
        }
        truncate(image.paths, before);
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
        List<SVGPath> mask = drawApart(node, base);
        if (mask.isEmpty()) {
            return;
        }
        image.clipShapes.addAll(group);
        image.clipShapes.addAll(mask);
        SVGPath path = SVGImage.newGroup(group);
        path.choices = state.choices;
        path.mask = mask;
        path.maskAlpha = maskAlpha;
        path.maskLinear = linear;
        path.isolated = blended;
        image.paths.add(path);
    }

    // Returns the state of a mask or a pattern element, which inherits from the
    // elements it is in, not from the one it is used by, and adds its attributes
    // to those given. Such an element is not displayed, and is itself neither
    // moved, faded, clipped nor masked, as a browser has it.
    private SVGState stateOf(XMLNode node, SVGState state, Map<String, String> given) {
        XMLNode copied = rules.setCopied(null);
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
            if (element == node) {
                given.putAll(attributes);
            }
        }
        base.hidden = false;
        base.opacity = 1f;
        base.matrix = state.matrix;
        rules.setCopied(copied);
        return base;
    }

    // Returns what the children of the element draw in the state, which is not
    // added to the image.
    List<SVGPath> drawApart(XMLNode node, SVGState state) throws Exception {
        XMLNode copied = rules.setCopied(null);
        int before = image.paths.size();
        boolean outer = blended;
        blended = false;
        stack.add(state);
        reusing.add(node);
        for (XMLNode child : node.getChildren()) {
            draw(child, false);
        }
        reusing.remove(node);
        stack.remove(stack.size() - 1);
        if (blended) {      // With what is in it alone
            image.isolate(before);
        }
        blended = outer;
        List<SVGPath> apart = from(image.paths, before);
        truncate(image.paths, before);
        rules.setCopied(copied);
        return apart;
    }

    // Returns what an element that an feImage names draws, in its own user space, or
    // null for one that is being drawn.
    SVGPattern.Tile readFilterImage(XMLNode node) throws Exception {
        if (reusing.contains(node) || drawing.contains(node) || stack.isEmpty()) {
            return null;
        }
        XMLNode copied = rules.setCopied(null);
        List<XMLNode> elements = rules.withAncestors(node);
        SVGState state = (elements.size() > 1)
                ? inherited(elements.get(elements.size() - 2)).copy() : new SVGState();
        SVGState last = stack.get(stack.size() - 1);
        state.paints = last.paints;
        state.gradients = last.gradients;
        state.patterns = last.patterns;
        state.viewport = stack.get((stack.size() > 1) ? 1 : 0).viewport;
        state.hidden = false;
        state.opacity = 1f;
        state.matrix = SVGState.IDENTITY;
        state.clips = null;
        state.choices = null;
        int before = image.paths.size();
        boolean outer = blended;
        List<SVGPath> outerUnpainted = unpainted;
        int unpaintedBefore = unpainted.size();
        blended = false;
        stack.add(state);
        reusing.add(node);
        draw(node, true);
        truncate(outerUnpainted, unpaintedBefore);
        unpainted = outerUnpainted;     // Not of the element that has the filter
        reusing.remove(node);
        stack.remove(stack.size() - 1);
        blended = outer;
        rules.setCopied(copied);
        return tileOf(before);
    }

    // Returns what the SVG file that an feImage names draws, or null for nothing.
    SVGPattern.Tile readFilterFile(SVGPicture.File file) throws Exception {
        double[] size = file.natural;
        if (file.reader == null || !(size[0] > 0.0 && size[1] > 0.0) || stack.isEmpty()) {
            return null;
        }
        SVGState state = new SVGState();
        state.viewport = size;
        int before = image.paths.size();
        boolean outer = blended;
        List<SVGPath> outerUnpainted = unpainted;
        int unpaintedBefore = unpainted.size();
        addEmbedded(state, new HashMap<String, String>(), file);
        blended = outer;
        truncate(outerUnpainted, unpaintedBefore);
        unpainted = outerUnpainted;
        return tileOf(before);
    }

    // Takes the paths since before out of the image, as a tile of its own.
    private SVGPattern.Tile tileOf(int before) {
        SVGPattern.Tile tile = new SVGPattern.Tile(from(image.paths, before), SVGState.IDENTITY);
        truncate(image.paths, before);
        image.clipShapes.addAll(tile.paths);
        image.tiles.add(tile);
        return tile;
    }

    // Returns how a shape is filled with the pattern, or null when it is not
    // drawn with it, as one that is being drawn is not in itself.
    private SVGPattern.Fill patternFill(SVGPattern p, SVGState state, SVGState.Context context,
            List<PathOp> operations) throws Exception {
        if (context != null && context.box != null) {
            state = context.state;
            operations = context.box;
        }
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
        f.tile = readTile(p, f.scale(), viewport, state);
        return f;
    }

    // Reads what the pattern draws in a tile, as large as it is in the image or
    // up to twice as large: its points are written in hundredths, and one tile is
    // then that of shapes of about the same size.
    private SVGPattern.Tile readTile(SVGPattern p, double size, double[] viewport, SVGState state) throws Exception {
        double scale = 1.0;
        // The last bits of a size differ by the machine, as those of a sine do
        while (scale*1.000001 < size) {
            scale = scale*2.0;
        }
        while (scale/2.0*1.000001 >= size) {
            scale = scale/2.0;
        }
        SVGPattern.TileKey key = new SVGPattern.TileKey(p.node, scale, viewport);
        SVGPattern.Tile tile = tiles.get(key);
        if (tile != null) {
            return tile;
        }
        SVGState base = stateOf(p.node, state, new HashMap<String, String>());
        base.matrix = new double[] {scale, 0, 0, scale, 0, 0};
        base.viewport = viewport;
        base.choices = null;
        tile = new SVGPattern.Tile(drawApart(p.node, base), base.matrix);
        image.clipShapes.addAll(tile.paths);
        image.tiles.add(tile);
        tiles.put(key, tile);
        return tile;
    }

    // Returns the picture of the href of an image element, read once however many
    // elements have it, or null for one that is not drawn: a file or an address
    // outside the SVG, which PDFjet does not open, or data that is not a PNG,
    // JPEG, BMP or WebP file it can read.
    ImageData readPicture(String href, boolean smooth) {
        SVGPicture.Key key = new SVGPicture.Key(href, smooth);
        if (pictures.containsKey(key)) {
            return pictures.get(key);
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
                data.interpolated = smooth;
            } catch (Exception e) {
                data = null;    // One that cannot be read is left out
            }
        }
        pictures.put(key, data);
        return data;
    }

    // Adds the picture of an image element: in its x, y, width and height, one of
    // which is in proportion to the other when it is not given, or its pixels
    // when neither is, as its preserveAspectRatio fits it there. A JPEG is turned
    // as its Exif orientation says.
    private void addPicture(SVGState state, Map<String, String> attributes, XMLNode node) throws Exception {
        double[] m = state.matrix;
        if (state.hidden || state.invisible || m[0]*m[3] - m[1]*m[2] == 0.0) {
            return;
        }
        if (!files.containsKey(node)) {     // By the element: an href can be megabytes
            String href = hrefValue(node);
            files.put(node, SVGPicture.isSVG(href) ? new SVGPicture.File(embeddedOf(href)) : null);
        }
        SVGPicture.File file = files.get(node);
        if (file != null) {
            addEmbedded(state, attributes, file);
            return;
        }
        if (!pictureOf.containsKey(node)) {
            pictureOf.put(node, readPicture(hrefValue(node), !state.pixelated));
        }
        ImageData data = pictureOf.get(node);
        if (data == null) {
            return;
        }
        double across = data.pixelWidth;
        double down = data.pixelHeight;
        if (data.orientation >= 5) {
            across = data.pixelHeight;
            down = data.pixelWidth;
        }
        double x = viewportLength(state, attribute(attributes, "x"), state.viewport[0], 0.0);
        double y = viewportLength(state, attribute(attributes, "y"), state.viewport[1], 0.0);
        double[] size = SVGPicture.sizeOf(state, attributes, new double[] {across, down});
        if (size == null) {
            return;
        }
        double w = size[0];
        double h = size[1];
        double[] fit = SVGImage.fit(
                new double[] {0, 0, across, down}, w, h, attribute(attributes, "preserveAspectRatio"));
        double tx = fit[2];
        double ty = fit[3];
        across = across*fit[0];
        down = down*fit[1];
        SVGState drawn = state.copy();
        // Sliced, by more than rounding, and cut off whatever its overflow, as in a browser
        if (across > w*1.000001 || down > h*1.000001) {
            clipToViewport(drawn, x, y, w, h);
        }
        SVGImage.ShapeBuilder b = new SVGImage.ShapeBuilder();
        b.moveTo(x + tx, y + ty);
        b.lineTo(x + tx + across, y + ty);
        b.lineTo(x + tx + across, y + ty + down);
        b.lineTo(x + tx, y + ty + down);
        b.closePath();
        countOperations(b.operations.size() + clipOperations(drawn.clips));
        SVGImage.transform(m, b.operations);
        SVGPath path = new SVGPath();
        path.operations = b.operations;     // Its bounding box
        path.fillAlpha = state.opacity;
        path.clips = drawn.clips;
        path.choices = state.choices;
        path.picture = new SVGPicture(data, SVGState.multiply(m, new double[] {across, 0, 0, down, x + tx, y + ty}));
        image.paths.add(path);
    }

    // Returns the SVG file of an element, by its href, read once.
    SVGPicture.File fileOf(XMLNode node, String href) {
        SVGPicture.File file = files.get(node);
        if (file == null) {
            file = new SVGPicture.File(embeddedOf(href));
            files.put(node, file);
        }
        return file;
    }

    // Returns the reader of the SVG file in the href, read once, or null for one
    // that cannot be.
    private SVGReader embeddedOf(String href) {
        if (embedded.containsKey(href)) {
            return embedded.get(href);
        }
        SVGReader reader = null;
        byte[] buf = SVGPicture.dataOf(href);
        int comma = href.indexOf(',');
        if (buf == null && comma >= 0) {
            buf = SVGPicture.unescaped(href.substring(comma + 1));
        }
        if (buf != null) {
            try {
                XMLNode file = XMLParser.parseSkippingDoctype(new ByteArrayInputStream(buf));
                if (file.getLocalName().equals("svg")) {
                    reader = new SVGReader(file, image);
                    reader.root = false;
                }
            } catch (Exception e) {
                reader = null;      // One that cannot be read is left out
            }
        }
        embedded.put(href, reader);
        return reader;
    }

    // Draws the SVG file of an image element, as large as it is, or its viewBox,
    // fitted as a picture is. It inherits nothing, as a file of its own.
    void addEmbedded(SVGState state, Map<String, String> attributes, SVGPicture.File file) throws Exception {
        SVGReader inner = file.reader;
        if (inner == null || drawing.contains(inner.document)) {
            return;
        }
        countReused();
        double[] natural = {file.natural[0], file.natural[1]};
        double x = viewportLength(state, attribute(attributes, "x"), state.viewport[0], 0.0);
        double y = viewportLength(state, attribute(attributes, "y"), state.viewport[1], 0.0);
        double[] size = SVGPicture.sizeOf(state, attributes, natural);
        if (size == null) {
            return;
        }
        double w = size[0];
        double h = size[1];
        String aspect = attribute(attributes, "preserveAspectRatio");
        if (!file.sized && !SVGState.trim(aspect).startsWith("none")) {
            natural = new double[] {w, h};      // It fits its viewBox to that itself
        }
        double[] fit = SVGImage.fit(new double[] {0, 0, natural[0], natural[1]}, w, h, aspect);
        SVGState drawn = state.copy();
        clipToViewport(drawn, x, y, w, h);
        addUnpainted(new SVGBox(x, y, x + w, y + h).operations(SVGState.IDENTITY), state.matrix);
        SVGState first = inner.stack.get(0).copy();
        first.matrix = SVGState.multiply(state.matrix, new double[] {fit[0], 0, 0, fit[1], x + fit[2], y + fit[3]});
        first.viewport = natural;
        first.clips = drawn.clips;
        first.choices = state.choices;
        int before = image.paths.size();
        // What it draws counts for the limits of the file it is in
        inner.stack.clear();
        inner.stack.add(first);
        inner.tspans = stack.size() + tspans;
        inner.counted = counted;
        inner.attributeText = attributeText;
        inner.reused = reused;
        inner.pixels = pixels;
        inner.reusing.add(null);
        inner.blended = false;
        inner.embeddedRoot = true;
        inner.draw(inner.document, false);
        inner.tspans = 0;
        counted = inner.counted;
        attributeText = inner.attributeText;
        reused = inner.reused;
        pixels = inner.pixels;
        if (inner.blended) {
            image.isolate(before);
        }
        for (SVGPath path : image.paths.subList(before, image.paths.size())) {
            path.outside = true;    // The bounding box of the element is that of its width and height
        }
    }

    // Takes the operations back to the user space of the matrix, and returns
    // their bounding box there, its x, y, width and height, or null for one of
    // no width or height.
    private static double[] boundingBox(List<PathOp> operations, double[] matrix) {
        double[] inverse = SVGGradient.inverse(matrix);
        if (inverse == null) {
            return null;
        }
        SVGImage.transform(inverse, operations);
        double[] b = SVGGradient.bounds(operations);
        if (b == null || !(b[2] > b[0] && b[3] > b[1])) {
            return null;
        }
        return new double[] {b[0], b[1], b[2] - b[0], b[3] - b[1]};
    }

    // Returns copies of the operations.
    static List<PathOp> copyOf(List<PathOp> operations) {
        List<PathOp> copies = new ArrayList<PathOp>(operations.size());
        for (PathOp op : operations) {
            PathOp copy = new PathOp(op.cmd);
            copy.setCubicPoints(op.x1, op.y1, op.x2, op.y2, op.x, op.y);
            copies.add(copy);
        }
        return copies;
    }

    // Adds copies of the operations of the paths, and of those in the elements
    // with a mask among them, or returns false when there is a text, whose size
    // is not known before its font is.
    private static boolean addOperations(List<SVGPath> paths, List<PathOp> operations) {
        if (paths == null) {
            return true;
        }
        for (SVGPath path : paths) {
            if (path.outside) {
                continue;
            }
            if (path.text != null) {
                return false;
            }
            operations.addAll(copyOf(path.operations));
            if (!addOperations(path.group, operations)) {
                return false;
            }
        }
        return true;
    }

    // Adds the clip path to those of the element.
    private void addClip(SVGState state, SVGPath clip) {
        image.clipShapes.add(clip);
        state.clips = withClips(state.clips, Collections.singletonList(clip));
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
        String width = size[0].isEmpty() ? attribute(attributes, "width") : size[0];
        String height = size[1].isEmpty() ? attribute(attributes, "height") : size[1];
        double w = viewportLength(state, width, state.viewport[0], state.viewport[0]);
        double h = viewportLength(state, height, state.viewport[1], state.viewport[1]);
        double x = viewportLength(state, attribute(attributes, "x"), state.viewport[0], 0.0);
        double y = viewportLength(state, attribute(attributes, "y"), state.viewport[1], 0.0);
        double[] m = {1, 0, 0, 1, x, y};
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
            clipToViewport(state, x, y, w, h);
        }
        if (!fitted) {
            state.viewport = new double[] {w, h};
            state.matrix = SVGState.multiply(state.matrix, m);
            return;
        }
        double[] fit = SVGImage.fit(box, w, h, attribute(attributes, "preserveAspectRatio"));
        m = SVGState.multiply(m, new double[] {fit[0], 0, 0, fit[1], fit[2], fit[3]});
        m = SVGState.multiply(m, new double[] {1, 0, 0, 1, -box[0], -box[1]});
        state.viewport = new double[] {box[2], box[3]};
        state.matrix = SVGState.multiply(state.matrix, m);
    }

    // Clips the element to the rectangle, in the user space it is in before it
    // enters its viewport.
    void clipToViewport(SVGState state, double x, double y, double w, double h) {
        SVGImage.ShapeBuilder b = new SVGImage.ShapeBuilder();
        b.moveTo(x, y);
        b.lineTo(x + w, y);
        b.lineTo(x + w, y + h);
        b.lineTo(x, y + h);
        b.closePath();
        SVGImage.transform(state.matrix, b.operations);
        SVGPath clip = new SVGPath();
        clip.operations = b.operations;
        addClip(state, clip);
        countOperations(clip.operations.size());
    }

    // Reads an x, a y, a width or a height of a viewport, which may be a
    // percentage of the size of the one it is in, the given one if it has none.
    static double viewportLength(String value, double whole, double given, float fontSize) {
        value = SVGState.trim(value);
        if (value.isEmpty()) {
            return given;
        }
        if (isInFontUnits(value)) {
            Double length = SVGState.length(value, whole, fontSize);
            return (length == null) ? 0.0 : length;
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

    // The same for the font size of the element.
    static double viewportLength(SVGState state, String value, double whole, double given) {
        return viewportLength(value, whole, given, state.fontSize);
    }

    // Returns true when the length is in the units of a font size.
    static boolean isInFontUnits(String value) {
        value = SVGState.trim(value);
        return value.endsWith("em") || value.endsWith("ex");
    }

    // Returns the font size that lengths of an element that is not drawn are of,
    // such as those of a filter, or 0 when none of them is in its units.
    float fontSizeOf(XMLNode node, String... values) {
        for (String value : values) {
            if (isInFontUnits(value)) {
                return inherited(node).fontSize;
            }
        }
        return 0f;
    }

    // Returns true when subpaths of the path go round opposite ways, as those of
    // a hole do.
    private static boolean turnsBothWays(List<PathOp> operations) {
        double first = 0.0;
        int start = 0;
        for (int i = 1; i <= operations.size(); i++) {
            if (i == operations.size() || operations.get(i).cmd == 'M') {
                double area = area(operations.subList(start, i));
                if (area*first < 0.0) {
                    return true;
                }
                if (first == 0.0 && area != 0.0) {
                    first = Math.copySign(1.0, area);
                }
                start = i;
            }
        }
        return false;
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
        return area + (x*y0 - x0*y);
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
    static List<double[]> vertices(List<PathOp> operations) {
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
                // And its start comes from its end
                first[2] = closing[2];
                first[3] = closing[3];
            }
            x = op.x;
            y = op.y;
        }
        List<double[]> result = new ArrayList<double[]>();
        for (double[] v : vertices) {
            double inLength = SVGGradient.hypot(v[2], v[3]);
            double outLength = SVGGradient.hypot(v[4], v[5]);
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
            if (Math.abs(dx) < 1e-9 && Math.abs(dy) < 1e-9 && inLength > 0.0) {
                dx = -v[3];     // A path that turns back: halfway between the two
                dy = v[2];
                if (outLength > 0.0 && v[2]*1e-9 < v[4]) {
                    dx = v[3];
                    dy = -v[2];
                }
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
    private void drawMarkers(SVGState state, SVGState.Context context, List<double[]> vertices) throws Exception {
        int before = image.paths.size();
        int last = vertices.size() - 1;
        for (int i = 0; i <= last; i++) {
            if (i == 0) {
                drawMarker(state.markerStart, context, vertices.get(i), true);
            }
            if (i > 0 && i < last) {
                drawMarker(state.markerMid, context, vertices.get(i), false);
            }
            if (i == last) {
                drawMarker(state.markerEnd, context, vertices.get(i), false);
            }
        }
        for (SVGPath path : image.paths.subList(before, image.paths.size())) {
            path.outside = true;
        }
    }

    // Draws the marker at the vertex: its refX, refY there, turned as its
    // orient says, and its viewBox fitted to its markerWidth and
    // markerHeight, which are in units of the stroke width unless its
    // markerUnits are userSpaceOnUse. A size of nothing draws nothing. What is
    // drawn is clipped to that viewport, as hidden is the overflow of a marker
    // unless given, and the viewport is where the viewBox fitted to it leaves it.
    private void drawMarker(String id, SVGState.Context context, double[] vertex, boolean start) throws Exception {
        XMLNode node = (id == null) ? null : ids.get(id);
        if (node == null || !node.getLocalName().equals("marker") || reusing.contains(node)) {
            return;
        }
        SVGState state = context.state;
        Marker read = markerOf(node);
        double angle = read.angle;
        if (read.auto) {
            angle = (start && read.reversed) ? vertex[2] + 180.0 : vertex[2];
        }
        double units = read.userSpace ? 1.0 : (double) state.strokeWidth;
        double width = markerSize(read.width, state.viewport[0], read.fontSize);
        double height = markerSize(read.height, state.viewport[1], read.fontSize);
        if (width == 0.0 || height == 0.0) {
            return;
        }
        double sx = 1.0;
        double sy = 1.0;
        double[] viewport = {0.0, 0.0, width, height};
        double[] box = read.viewBox;
        if (box != null) {
            if (box[2] <= 0.0 || box[3] <= 0.0) {
                return;     // A viewBox of no size draws nothing
            }
            double[] fit = SVGImage.fit(box, width, height, read.aspect);
            sx = fit[0];
            sy = fit[1];
            viewport = new double[] {box[0] - fit[2]/sx, box[1] - fit[3]/sy, width/sx, height/sy};
        }
        double radians = angle*RADIANS;
        double cos = SVGState.steady(Math.cos(radians));
        double sin = SVGState.steady(Math.sin(radians));
        double[] m = SVGState.multiply(state.matrix, new double[] {cos, sin, -sin, cos, vertex[0], vertex[1]});
        m = SVGState.multiply(m, new double[] {units*sx, 0, 0, units*sy, 0, 0});
        m = SVGState.multiply(m, new double[] {1, 0, 0, 1,
                -markerPoint(read.refX, "left", "right", viewport[2], state.viewport[0], read.fontSize),
                -markerPoint(read.refY, "top", "bottom", viewport[3], state.viewport[1], read.fontSize)});
        // The marker inherits from the elements it is in, not from the path.
        SVGState base = read.around.copy();
        base.paints = state.paints;
        base.gradients = state.gradients;
        base.patterns = state.patterns;
        base.clips = state.clips;
        base.choices = state.choices;
        base.viewport = state.viewport;
        base.hidden = false;
        base.opacity = 1f;
        base.matrix = m;
        base.context = context;
        XMLNode copied = rules.setCopied(null);
        stack.add(base);
        reusing.add(node);
        this.marker = viewport;
        draw(node, true);
        reusing.remove(node);
        stack.remove(stack.size() - 1);
        rules.setCopied(copied);
    }

    // What the attributes of a marker element say, read once however many
    // vertices have it, and the state of the element it is in.
    private static final class Marker {
        boolean auto;
        boolean reversed;
        double angle = 0.0;
        boolean userSpace;
        String width;
        String height;
        double[] viewBox = null;
        String aspect;
        String refX;
        String refY;
        float fontSize;     // Of the marker element, when one of these is in its units
        SVGState around;
    }

    // Reads the marker element.
    private Marker markerOf(XMLNode node) {
        Marker marker = markers.get(node);
        if (marker != null) {
            return marker;
        }
        marker = new Marker();
        marker.width = shortAttribute(node, "markerWidth");
        marker.height = shortAttribute(node, "markerHeight");
        marker.aspect = shortAttribute(node, "preserveAspectRatio");
        marker.refX = shortAttribute(node, "refX");
        marker.refY = shortAttribute(node, "refY");
        marker.userSpace = shortAttribute(node, "markerUnits").equals("userSpaceOnUse");
        String orient = shortAttribute(node, "orient");
        marker.reversed = orient.equals("auto-start-reverse");
        marker.auto = orient.equals("auto") || marker.reversed;
        if (!marker.auto) {
            Double angle = SVGState.parseAngle(orient);
            marker.angle = (angle == null) ? 0.0 : angle;
        }
        double[] box = SVGState.parseNumbers(attribute(node, "viewBox"));
        if (box != null && box.length == 4) {
            marker.viewBox = box;
        }
        marker.fontSize = fontSizeOf(node, marker.width, marker.height, marker.refX, marker.refY);
        List<XMLNode> elements = rules.withAncestors(node);
        marker.around = (elements.size() > 1) ? inherited(elements.get(elements.size() - 2)) : new SVGState();
        markers.put(node, marker);
        return marker;
    }

    private static String shortAttribute(XMLNode node, String name) {
        return SVGState.trim(SVGPattern.shortValue(attribute(node, name)));
    }

    // Reads the refX or the refY, which may be a word, for a part of the marker,
    // or a percentage of the viewport it is in.
    private static double markerPoint(
            String value, String least, String most, double size, double whole, float fontSize) {
        if (value.equals(least)) {
            return 0.0;
        } else if (value.equals("center")) {
            return size/2.0;
        } else if (value.equals(most)) {
            return size;
        }
        return viewportLength(value, whole, 0.0, fontSize);
    }

    // Reads the markerWidth or the markerHeight: 3 unless given.
    private static double markerSize(String value, double whole, float fontSize) {
        if (SVGState.trim(value).isEmpty()) {
            return 3.0;
        }
        double size = viewportLength(value, whole, 0.0, fontSize);
        return (size > 0.0) ? size : 0.0;
    }

    // Adds a text element, with its tspan elements, as the runs of its
    // characters.
    private void addText(XMLNode node, SVGState given, Map<String, String> attributes) throws Exception {
        SVGState state = given.copy();
        state.shift = state.ownShift;
        SVGText text = readText(node, state, attributes);
        boolean empty = true;
        long count = 0;
        long clips = clipOperations(state.clips);
        for (SVGText.Run run : text.runs) {
            if (!run.text.isEmpty()) {
                empty = false;
            }
            count += clips;
            if (!reusing.isEmpty()) {
                count += 1 + run.text.codePointCount(0, run.text.length());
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
        image.paths.add(path);
    }

    // Returns the text of a text element, as its runs.
    private SVGText readText(XMLNode node, SVGState state, Map<String, String> attributes) throws Exception {
        SVGText text = new SVGText();
        text.matrix = state.matrix;
        text.viewport = state.viewport;
        addRuns(text, node, state, attributes, stack.size() + tspans);
        if (text.languages) {
            text.keepRuns();
        }
        text.collapseSpaces();
        countOperations(text.spread());
        return text;
    }

    // Adds the runs of a text or a tspan element. A tspan counts as a level of the
    // depth of the elements.
    private void addRuns(SVGText text, XMLNode node, SVGState state, Map<String, String> attributes, int depth)
            throws Exception {
        if (depth > MAX_DEPTH) {
            throw depthError();
        }
        if (clipping) {
            countOperations(1);
        }
        List<SVGText.Places> places = text.places;
        SVGText.Fit fit = text.fit;
        beginText(text, state, attributes);
        for (Object item : node.getContent()) {
            if (item instanceof String) {
                text.runs.add(newRun(text, state, (String) item, depth));
                continue;
            }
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
            childState.shift = state.shift + childState.ownShift;
            if (!clipping) {
                text.languages = text.languages || child.getAttribute("systemLanguage") != null;
                childState.choices = withLanguage(child, childState.choices);
            }
            if (childState.hidden) {
                continue;
            }
            SVGCurve.Text curve = text.curve;
            if (name.equals("textPath")) {
                text.curve = textCurve(child, childState);
                if (text.curve == null) {
                    continue;
                }
                childAttributes = new HashMap<String, String>();    // It has no x, y, dx and dy
            }
            addRuns(text, child, childState, childAttributes, depth + 1);
            text.curve = curve;
        }
        text.places = places;
        text.fit = fit;
    }

    // Returns the characters of an element of a text, with what the state draws
    // them with.
    private SVGText.Run newRun(SVGText text, SVGState state, String characters, int depth) throws Exception {
        SVGText.Run run = new SVGText.Run();
        run.text = characters;
        run.places = text.places;
        run.fit = text.fit;
        run.shift = state.shift;
        run.letterSpacing = state.letterSpacing;
        run.wordSpacing = state.wordSpacing;
        run.keepsSpaces = state.keepsSpaces;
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
        run.strokeWidth = state.strokeWidth;
        run.strokeFirst = state.strokeFirst;
        run.fillGradient = state.fillGradient;
        run.strokeGradient = state.strokeCurrent ? null : state.strokeGradient;
        run.lineJoin = state.lineJoin;
        run.miterLimit = state.miterLimit;
        run.choices = state.choices;
        run.curve = text.curve;
        run.lines = SVGText.Line.copyOf(state.lines);
        if (!state.invisible && !clipping && (state.fillPattern != null || state.strokePattern != null)) {
            // The size of the text is known once its font is: until then,
            // a box of about it is for how large the tile is read
            SVGImage.ShapeBuilder b = new SVGImage.ShapeBuilder();
            b.moveTo(0.0, 0.0);
            b.lineTo(((double) state.fontSize)*0.5*(1 + characters.codePointCount(0, characters.length())),
                    (double) state.fontSize);
            // The pattern is as deep as the tspan
            int outer = tspans;
            tspans = depth - stack.size();
            if (state.fillPattern != null) {
                SVGPattern.Fill f = patternFill(state.fillPattern, state, null, b.operations);
                if (f != null) {
                    run.fillPattern = f;
                    run.fill = Color.black;     // Not drawn: the pattern is
                    run.fillAlpha = state.fillOpacity*state.opacity;
                }
            }
            if (state.strokePattern != null && state.strokeWidth > 0f) {
                SVGPattern.Fill f = patternFill(state.strokePattern, state, null, b.operations);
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
        // The lines of an element around it in the same paint are drawn with it
        for (SVGText.Line line : run.lines) {
            line.own = line.fill == run.fill && line.alpha == run.fillAlpha;
        }
        return run;
    }

    // Reads a list of the lengths of a text, NaN for one it cannot read, of which
    // the numbers are of the whole.
    private static double[] textLengths(String value, double whole, SVGState state) {
        List<String> fields = SVGState.fields(value.replace(',', ' '));
        double[] lengths = new double[fields.size()];
        for (int i = 0; i < lengths.length; i++) {
            Double length = state.length(fields.get(i), whole);
            lengths[i] = (length == null) ? Double.NaN : length;
        }
        return lengths;
    }

    // Adds to the text what the element says of its characters: their places and
    // its textLength. They are taken away again when the text is as it was.
    private void beginText(SVGText text, SVGState state, Map<String, String> attributes) {
        double[][] at = {
            textLengths(attribute(attributes, "x"), state.viewport[0], state),
            textLengths(attribute(attributes, "y"), state.viewport[1], state),
            textLengths(attribute(attributes, "dx"), state.viewport[0], state),
            textLengths(attribute(attributes, "dy"), state.viewport[1], state)};
        List<String> fields = SVGState.fields(attribute(attributes, "rotate").replace(',', ' '));
        double[] rotate = new double[fields.size()];
        for (int i = 0; i < rotate.length; i++) {
            try {
                double angle = SVGState.parseNumber(fields.get(i), false);
                rotate[i] = Double.isInfinite(angle) ? 0.0 : angle;
            } catch (NumberFormatException e) {
                rotate[i] = 0.0;
            }
        }
        long count = rotate.length;
        for (double[] values : at) {
            count += values.length;
        }
        if (count > 0) {
            text.places = new ArrayList<SVGText.Places>(text.places);
            text.places.add(new SVGText.Places(at, rotate));
        }
        String value = attribute(attributes, "textLength");
        Double length = value.isEmpty() ? null : state.length(value, state.viewport[0]);
        if (length != null && length > 0.0) {
            text.fit = new SVGText.Fit(length,
                    SVGState.trim(attribute(attributes, "lengthAdjust")).equals("spacingAndGlyphs"), text.fit);
        }
        countOperations(count);
    }

    // Returns the path of a textPath element and where its text starts on it, or
    // null for one with no path, whose text is not drawn: its path attribute, or
    // the shape its href names, with the transform of the shape.
    private SVGCurve.Text textCurve(XMLNode node, SVGState state) {
        boolean reversed = SVGState.trim(attribute(node, "side")).equals("right");
        String data = node.getAttribute("path");
        XMLNode source = (data != null) ? node : ids.get(href(node));
        if (source == null) {
            return null;
        }
        SVGCurve.Key key = new SVGCurve.Key(source, reversed);
        if (!curves.containsKey(key)) {
            String name = "path";
            Map<String, String> attributes = new HashMap<String, String>();
            if (data != null) {
                attributes.put("d", data);
            } else {
                name = source.getLocalName();
                attributes = attributes(source, null);
            }
            SVGState path = new SVGState();
            path.viewport = state.viewport;
            List<PathOp> operations = shapeOperations(name, attributes, path);
            double[] matrix = SVGState.parseTransform(attribute(attributes, "transform"), null);
            if (matrix != null) {
                SVGImage.transform(matrix, operations);
            }
            SVGCurve made = SVGCurve.of(reversed ? reversed(operations) : operations);
            if (made != null) {
                Float given = SVGState.parseLength(attribute(attributes, "pathLength"));
                if (given != null && given > 0f) {
                    made.given = (double) given;
                }
            }
            curves.put(key, made);
        }
        SVGCurve curve = curves.get(key);
        if (curve == null) {
            return null;
        }
        double start = 0.0;
        String offset = shortAttribute(node, "startOffset");
        if (offset.endsWith("%")) {
            try {
                start = SVGState.parseNumber(offset.substring(0, offset.length() - 1), false)/100.0*curve.length;
            } catch (NumberFormatException e) {
                start = 0.0;
            }
        } else {
            Double value = state.length(offset, Double.NaN);
            if (value != null) {
                start = (curve.given > 0.0) ? value*curve.length/curve.given : value;
            }
        }
        return new SVGCurve.Text(curve, (Double.isInfinite(start) || Double.isNaN(start)) ? 0.0 : start);
    }
}   // End of SVGReader.java
