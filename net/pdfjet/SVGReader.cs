/*
 * SVGReader.cs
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
/// Holds what is needed while an SVG file is read: the elements by their ids,
/// the states of the elements being drawn, and the elements drawn again by a use
/// element or as a marker, which are not drawn inside themselves. What it reads is
/// added to the image, which an SVG file in the file shares.
/// </summary>
internal sealed partial class SVGReader {
    // The elements whose content is not drawn where it is, but used by other
    // elements, which PDFjet does not draw.
    private static readonly HashSet<String> TEMPLATES = new HashSet<String> {
        "defs", "clipPath", "mask", "pattern", "symbol",
        "marker", "linearGradient", "radialGradient",
    };
    // The elements that draw their children.
    private static readonly HashSet<String> CONTAINERS = new HashSet<String> {
        "svg", "g", "a", "symbol", "marker",
    };
    // The attributes that CSS has as properties.
    private static readonly HashSet<String> GEOMETRY = new HashSet<String> {
        "x", "y", "width", "height", "cx", "cy", "r", "rx", "ry", "d",
    };
    // The properties read here that are no attributes.
    private static readonly HashSet<String> ONLY_CSS = new HashSet<String> {
        "mix-blend-mode", "isolation", "marker", "mask-mode", "background", "background-color", "transform-box",
    };
    // An element of no namespace is read as one of this, as those of an svg
    // element in a page are.
    private const String NAMESPACE = "http://www.w3.org/2000/svg";
    // How many attributes an element has at most: they are gone through for each
    // of the elements that name it.
    internal const int MAX_ATTRIBUTES = 1000;

    internal readonly SVGImage image;
    internal readonly XMLNode document;
    private readonly SVGStyleSheet rules;
    private List<SVGState> stack = new List<SVGState>();
    private bool root = true;
    private readonly Dictionary<String, XMLNode> ids = new Dictionary<String, XMLNode>(StringComparer.Ordinal);
    private readonly HashSet<XMLNode> reusing = new HashSet<XMLNode>();
    private readonly HashSet<XMLNode> drawing = new HashSet<XMLNode>();     // The element being drawn, those it is in
    // The states of the elements that are not drawn, and of those they are in,
    // once a color of theirs is read from them
    private readonly Dictionary<XMLNode, SVGState> states = new Dictionary<XMLNode, SVGState>();
    private readonly Dictionary<XMLNode, SVGMarker> markers = new Dictionary<XMLNode, SVGMarker>();
    private readonly Dictionary<XMLNode, SVGImage.Switch> switchOf = new Dictionary<XMLNode, SVGImage.Switch>();
    private readonly Dictionary<XMLNode, SVGImage.Switch> testOf = new Dictionary<XMLNode, SVGImage.Switch>();
    // The svg element of a file in an image element is about to be drawn
    private bool embeddedRoot = false;
    private XMLNode unmoved = null;     // The element being measured, which is drawn without its transform
    // The bounding boxes of elements, see BoxOf
    private readonly Dictionary<BoxKey, SVGBox> boxesOf = new Dictionary<BoxKey, SVGBox>();
    private int measuring = 0;          // How many of the elements being drawn are in need of their bounding box
    // What is in those and is not painted, but is in their bounding boxes
    private readonly List<SVGPath> unpainted = new List<SVGPath>();
    internal bool blended = false;      // Something in the element being read is blended with what is outside it
    private long reused = 0;
    private long counted = 0;           // The operations MAX_OPERATIONS limits
    private long attributeText = 0;     // The characters of attributes MAX_ATTRIBUTE_TEXT limits
    private String[] useSize = null;    // The width and the height of the use element of the element drawn next
    private double[] marker = null;     // The viewport of the marker drawn next, in its user space
    private int tspans = 0;             // How deep the tspan is whose pattern is read
    private bool clipping = false;      // A text of a clip path is read, for each element it clips

    // The filters by their ids, null for one that is not drawn, and those of the
    // filter properties
    private readonly Dictionary<String, SVGFilter> filters =
            new Dictionary<String, SVGFilter>(StringComparer.Ordinal);
    private readonly Dictionary<SVGFilter.FunctionsKey, SVGFilter> functions =
            new Dictionary<SVGFilter.FunctionsKey, SVGFilter>();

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
    /// Returns the reader of the document, which adds what it draws to the image,
    /// in its first state.
    /// </summary>
    internal SVGReader(XMLNode document, SVGImage image) {
        this.document = document;
        this.image = image;
        rules = new SVGStyleSheet(document);
        // The first element of an id, in the order of the document, is the
        // one it names, as getElementById finds it: an element in a group
        // before another of its id, not the one less deep. A stack, not
        // recursion.
        List<XMLNode> elements = new List<XMLNode>();
        elements.Add(document);
        while (elements.Count > 0) {
            XMLNode element = elements[elements.Count - 1];
            elements.RemoveAt(elements.Count - 1);
            if (element.CountAttributes() > MAX_ATTRIBUTES) {
                throw new ArgumentException(
                        "An element of the SVG has more than " + MAX_ATTRIBUTES + " attributes.");
            }
            String id = element.GetAttribute("id");
            if (!String.IsNullOrEmpty(id) && !ids.ContainsKey(id)) {
                ids[id] = element;
            }
            if (element.GetLocalName().Equals("style")) {
                String type = SVGState.Trim(Attribute(element, "type"));
                if (type.Length == 0 || type.Equals("text/css", StringComparison.OrdinalIgnoreCase)) {
                    rules.Add(SVGRule.ParseStyleSheet(element.GetText()));
                }
            }
            List<XMLNode> children = element.GetChildren();
            for (int i = children.Count - 1; i >= 0; i--) {
                elements.Add(children[i]);
            }
        }
        SVGState svg = new SVGState();
        svg.paints = GradientColors();
        svg.gradients = ReadGradients();
        svg.patterns = ReadPatterns();
        stack.Add(svg);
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
    private Dictionary<String, int> GradientColors() {
        Dictionary<String, int> colors = new Dictionary<String, int>(StringComparer.Ordinal);
        Dictionary<XMLNode, Stops> read = new Dictionary<XMLNode, Stops>();
        foreach (KeyValuePair<String, XMLNode> entry in ids) {
            XMLNode gradient = entry.Value;
            // Up to ten gradients along the hrefs, which may go round in a circle.
            for (int i = 0; i < 10 && gradient != null && IsGradient(gradient); i++) {
                Stops stops;
                if (!read.TryGetValue(gradient, out stops)) {
                    stops = GradientStops(gradient);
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
    private Stops GradientStops(XMLNode gradient) {
        long r = 0;
        long g = 0;
        long b = 0;
        int count = 0;
        foreach (XMLNode stop in gradient.GetChildren()) {
            if (!stop.GetLocalName().Equals("stop")) {
                continue;
            }
            SVGState state = new SVGState();
            String color = stop.GetAttribute("stop-color");
            if (color == null) {
                color = "black";    // stop-color is black unless given
            }
            foreach (SVGDeclaration declaration in StopDeclarations(stop)) {
                if (declaration.name.Equals("stop-color")) {
                    color = declaration.value;
                }
            }
            state.SetProperty("fill", ColorOf(stop, color));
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
    private Dictionary<String, SVGGradient> ReadGradients() {
        Dictionary<String, SVGGradient> gradients = new Dictionary<String, SVGGradient>(StringComparer.Ordinal);
        Dictionary<XMLNode, List<SVGStop>> stopsOf = new Dictionary<XMLNode, List<SVGStop>>();
        Dictionary<XMLNode, Link> links = new Dictionary<XMLNode, Link>();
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
            String units = "";
            String spread = "";
            bool haveUnits = false;
            bool haveTransform = false;
            bool haveSpread = false;
            bool haveStops = false;
            XMLNode chain = node;
            for (int i = 0; i < 10 && chain != null && IsGradient(chain); i++) {
                Link link = LinkOf(links, chain);
                String value;
                // The attributes of the other kind of gradient are none of this one's
                if (chain.GetLocalName().Equals(node.GetLocalName())) {
                    foreach (String name in names) {
                        if (!g.geometry.ContainsKey(name) && link.values.TryGetValue(name, out value)) {
                            g.geometry[name] = Short(value);
                        }
                    }
                }
                if (!haveUnits && link.values.TryGetValue("gradientUnits", out value)) {
                    units = Short(value);
                    haveUnits = true;
                }
                if (!haveTransform && link.values.TryGetValue("gradientTransform", out value)) {
                    double[] transform = TransformOf(transforms, chain, value);
                    haveTransform = transform != null;
                    g.transform = haveTransform ? transform : SVGState.IDENTITY;
                }
                if (!haveSpread && link.values.TryGetValue("spreadMethod", out value)) {
                    spread = Short(value);
                    haveSpread = true;
                }
                if (!haveStops) {
                    List<SVGStop> stops;
                    if (!stopsOf.TryGetValue(chain, out stops)) {
                        stops = ReadStops(chain);
                        stopsOf[chain] = stops;
                    }
                    if (stops.Count > 0) {
                        g.stops = stops;
                        haveStops = true;
                    }
                }
                chain = link.next;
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
            if (!SVGState.IsIdentity(g.transform)) {
                g.origin = Short(Attribute(Properties(node, "transform-origin"), "transform-origin"));
            }
            SVGState inherited = Inherited(node);
            g.fontSize = inherited.fontSize;
            if (inherited.linear) {
                g.stops = SVGGradient.LinearStops(g.stops);
            }
            gradients[entry.Key] = g;
        }
        return gradients;
    }

    // A gradient or a pattern element in a chain of those that take what they do
    // not have from the next by href: its own values, and the next element.
    private sealed class Link {
        internal readonly Dictionary<String, String> values = new Dictionary<String, String>(StringComparer.Ordinal);
        internal XMLNode next = null;
    }

    // The attributes that such an element has or takes.
    private static readonly HashSet<String> LINK_VALUES = new HashSet<String> {
        "x1", "y1", "x2", "y2", "cx", "cy", "r", "fx", "fy", "fr", "gradientUnits", "gradientTransform", "spreadMethod",
        "x", "y", "width", "height", "patternUnits", "patternContentUnits", "preserveAspectRatio", "patternTransform",
        "viewBox",
    };

    // Returns the link of the element, read once however many chains it is in.
    private Link LinkOf(Dictionary<XMLNode, Link> links, XMLNode node) {
        Link link;
        if (!links.TryGetValue(node, out link)) {
            link = new Link();
            link.next = ElementOf(Href(node));
            foreach (KeyValuePair<String, String> attribute in node.GetAttributes()) {
                if (LINK_VALUES.Contains(attribute.Key)) {
                    link.values[attribute.Key] = attribute.Value;
                }
            }
            links[node] = link;
        }
        return link;
    }

    // Reads the stops of a gradient element itself, at most
    // SVGGradient.MAX_STOPS: an offset is a number or a percentage, kept from 0
    // to 1 and never before the offset of the stop before it; a stop-color is
    // black and a stop-opacity 1 unless given, as attributes, in rules for it or
    // in its style.
    private List<SVGStop> ReadStops(XMLNode gradient) {
        List<SVGStop> stops = new List<SVGStop>();
        double previous = 0.0;
        foreach (XMLNode node in gradient.GetChildren()) {
            if (!node.GetLocalName().Equals("stop") || stops.Count == SVGGradient.MAX_STOPS) {
                continue;
            }
            String offset = Attribute(node, "offset");
            String stopColor = Attribute(node, "stop-color");
            String stopOpacity = Attribute(node, "stop-opacity");
            foreach (SVGDeclaration declaration in StopDeclarations(node)) {
                if (declaration.name.Equals("stop-color")) {
                    stopColor = declaration.value;
                } else if (declaration.name.Equals("stop-opacity")) {
                    stopOpacity = declaration.value;
                }
            }
            SVGStop stop = new SVGStop();
            stop.offset = Math.Max(previous, Math.Min(1.0, Math.Max(0.0, SVGGradient.Fraction(offset, 0.0))));
            previous = stop.offset;
            if (SVGState.Trim(stopColor).Equals("inherit")) {
                // From the gradient, which has it for nothing else
                stopColor = Attribute(Properties(gradient, "stop-color"), "stop-color");
            }
            if (stopColor.Length > 0) {
                int c;
                float alpha;
                bool ok = SVGState.ParseColor(SVGState.Trim(ColorOf(node, stopColor)), out c, out alpha);
                if (ok && c != Color.transparent) {
                    stop.color = c;
                    stop.opacity = (double) alpha;
                } else if (ok) {
                    stop.opacity = 0.0;
                }
            }
            stopOpacity = ValueOf(node, stopOpacity);
            if (stopOpacity.Length > 0) {
                stop.opacity = stop.opacity * Math.Min(1.0, Math.Max(0.0, SVGGradient.Fraction(stopOpacity, 1.0)));
            }
            stops.Add(stop);
        }
        return stops;
    }

    // Returns the declarations for a stop: those of the rules for it, and then
    // those of its style.
    private List<SVGDeclaration> StopDeclarations(XMLNode stop) {
        SVGVariables variables = null;  // Read by ColorOf, as those it inherits are
        return rules.DeclarationsFor(stop, Attribute(stop, "style"), ref variables);
    }

    // Returns a stop-color or a flood-color of the element with its variables
    // read, and the color property of the element for currentColor, both of which
    // the element may inherit.
    private String ColorOf(XMLNode node, String value) {
        bool current = IsCurrentColor(value);
        if (!current && value.IndexOf("var(", StringComparison.Ordinal) == -1) {
            return value;
        }
        SVGState state = Inherited(node);
        if (!current) {
            String read = rules.ValueOf(value, state.variables);
            if (read == null) {
                return "";
            }
            if (!IsCurrentColor(read)) {
                return read;
            }
        }
        int alpha = (int) Math.Round(((double) state.colorAlpha)*255.0, MidpointRounding.AwayFromZero);
        return "#" + state.color.ToString("x6") + alpha.ToString("x2");
    }

    // Returns the value of another property of the element with its variables read,
    // or "" for one of a variable that has none.
    private String ValueOf(XMLNode node, String value) {
        if (value.IndexOf("var(", StringComparison.Ordinal) == -1) {
            return value;
        }
        String read = rules.ValueOf(value, Inherited(node).variables);
        return (read == null) ? "" : SVGState.Trim(read);
    }

    private static bool IsCurrentColor(String value) {
        return SVGState.Trim(value).Equals("currentColor", StringComparison.OrdinalIgnoreCase);
    }

    // Returns the state of an element that is not drawn, of what those it is in
    // give it, each read once.
    private SVGState Inherited(XMLNode node) {
        XMLNode copied = rules.SetCopied(null);
        try {
            SVGState state = null;
            foreach (XMLNode element in rules.WithAncestors(node)) {
                SVGState parent = state;
                if (!states.TryGetValue(element, out state)) {
                    List<String> order = new List<String>();
                    Dictionary<String, String> attributes = Attributes(element, order);
                    state = ElementState((parent != null) ? parent : new SVGState(), element, attributes, order);
                    states[element] = state;
                }
            }
            return state;
        } finally {
            rules.SetCopied(copied);
        }
    }

    // Returns the properties of the names that the element has, by its
    // attributes, the rules for it, and its style.
    private Dictionary<String, String> Properties(XMLNode node, params String[] names) {
        List<SVGDeclaration> declarations = StopDeclarations(node);
        Dictionary<String, String> properties = new Dictionary<String, String>(StringComparer.Ordinal);
        foreach (String name in names) {
            String value = node.GetAttribute(name);
            if (value != null) {
                properties[name] = SVGState.Trim(value);
            }
            foreach (SVGDeclaration declaration in declarations) {
                if (declaration.name.Equals(name)) {
                    properties[name] = declaration.value;
                }
            }
            if (name.Equals("flood-color")) {
                properties[name] = ColorOf(node, Attribute(properties, name));
            } else if (properties.ContainsKey(name)) {
                properties[name] = ValueOf(node, properties[name]);
            }
        }
        return properties;
    }

    private static bool IsGradient(XMLNode node) {
        String name = node.GetLocalName();
        return name.Equals("linearGradient") || name.Equals("radialGradient");
    }

    // Returns the attribute of the element, or an empty value.
    internal static String Attribute(XMLNode node, String name) {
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
    // Returns the attributes of no namespace of the element, and their order:
    // xlink:href and the namespaces' own declarations, xmlns:..., are not read.
    private static Dictionary<String, String> Attributes(XMLNode node, List<String> order) {
        Dictionary<String, String> attributes = new Dictionary<String, String>(StringComparer.Ordinal);
        foreach (KeyValuePair<String, String> attribute in node.GetAttributes()) {
            if (attribute.Key.IndexOf(':') == -1 || attribute.Key.Equals("xml:space")) {
                attributes[attribute.Key] = attribute.Value;
                order.Add(attribute.Key);
            }
        }
        return attributes;
    }

    // Returns the value of the attribute, and "" for one the element does not have.
    internal static String Attribute(Dictionary<String, String> attributes, String name) {
        String value;
        return attributes.TryGetValue(name, out value) ? value : "";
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
    internal static int ClipOperations(List<SVGPath> clips) {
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
    internal void Draw(XMLNode node, bool used) {
        if (IsForeign(node) && !root) {
            return;
        }
        int before = image.paths.Count;
        int unpaintedBefore = unpainted.Count;
        bool outer = blended;
        blended = false;
        SVGCompositing own = new SVGCompositing();
        SVGState masked = DrawElement(node, used, own);
        if (masked != null) {
            if (masked.filter != null && (image.paths.Count > before
                    || !masked.hidden && (unpainted.Count > unpaintedBefore || FillsRegion(node, masked)))) {
                AddFilter(masked, before, UnpaintedSince(unpaintedBefore));
            }
            if (own.clips && image.paths.Count > before) {
                ClipDrawn(masked, before, UnpaintedSince(unpaintedBefore), own.clip);
            }
            if (masked.mask != null && image.paths.Count > before) {
                Mask(masked, before, UnpaintedSince(unpaintedBefore));
            }
        }
        if (own.isolates && blended) {
            image.Isolate(before);
            blended = false;
        }
        if (own.opacity != 1f) {
            image.Fade(own.opacity, before);
        }
        if (own.blend != null && image.Blend(own.blend.Value, before)) {
            blended = true;
        }
        blended = blended || outer;
        if (measuring == 0) {
            unpainted.Clear();
        }
    }

    private List<SVGPath> UnpaintedSince(int before) {
        return unpainted.GetRange(before, unpainted.Count - before);
    }

    // Draws the element for Draw, and returns its state when it has a mask, a
    // filter or a clip path that waits, or null, and sets own to how what it
    // draws is composited.
    private SVGState DrawElement(XMLNode node, bool used, SVGCompositing own) {
        if (stack.Count + tspans > MAX_DEPTH) {
            throw DepthError();
        }
        drawing.Add(node);
        String name = node.GetLocalName();
        if (reusing.Count > 0) {
            CountReused();
            CountAttributes(node);
        }
        SVGState parent = stack[stack.Count - 1];
        List<String> order = new List<String>();
        Dictionary<String, String> attributes = Attributes(node, order);
        SVGState state = ElementState(parent, node, attributes, order);
        if (state.originInBox && !SVGState.IsIdentity(state.transform)) {
            // The transform-origin is in the bounding box of the shape, not in the viewport
            double x0;
            double y0;
            double x1;
            double y1;
            bool ok = SVGGradient.Bounds(
                    ShapeOperations(name, attributes, state), out x0, out y0, out x1, out y1);
            if (!ok && ((CONTAINERS.Contains(name) && !name.Equals("svg"))
                    || name.Equals("use") || name.Equals("switch") || name.Equals("image"))) {
                if (node == unmoved) {
                    state.transform = SVGState.IDENTITY;
                    state.matrix = parent.matrix;
                } else {
                    SVGBox box = BoxOf(node, used);
                    x0 = box.x0;
                    y0 = box.y0;
                    x1 = box.x1;
                    y1 = box.y1;
                    ok = !box.IsEmpty();
                }
            }
            if (ok) {
                if (state.origin == null) {
                    state.origin = "0 0";
                }
                SVGState moved = state.Copy();
                moved.viewport = new double[] {x1 - x0, y1 - y0};
                state.matrix = SVGState.Multiply(SVGState.Multiply(SVGState.Multiply(
                        parent.matrix, Moved(x0, y0)), moved.Transformed()), Moved(-x0, -y0));
            }
        }
        if (TEMPLATES.Contains(name) && !used) {
            state.hidden = true;
        }
        if (name.Equals("use")) {
            // The element it names is drawn as its child, moved by its x and y,
            // and so are its clip path, its mask and its filter
            MoveUse(state, attributes);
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
        int lines = (state.lines == null) ? 0 : state.lines.Count;
        if (lines > ((parent.lines == null) ? 0 : parent.lines.Count)) {
            state.lines[lines - 1].alpha = state.DrawnFillAlpha();  // Faded with the element
        }
        if (state.clipPath != null && !state.hidden) {
            own.clips = Clip(state, null, out own.clip);
        }
        SVGState masked = null;
        if (state.mask != null || state.filter != null || own.clips) {
            masked = state.Copy();
            measuring++;
        }
        String[] size = useSize;
        useSize = null;
        double[] viewport = marker;
        marker = null;
        if (name.Equals("svg") && root) {
            root = false;
            image.ReadSize(attributes, state);
            EnterRoot(state);
        } else if (name.Equals("svg") || (name.Equals("symbol") && used)) {
            if (embeddedRoot) {
                embeddedRoot = false;
                EnterEmbeddedRoot(state);
            }
            EnterViewport(state, attributes, size);
        } else if (viewport != null) {
            if (state.overflow == null) {
                state.overflow = "hidden";
            }
            if (!state.hidden && state.ClipsOverflow()) {
                ClipToViewport(state, viewport[0], viewport[1], viewport[2], viewport[3]);
            }
        }
        stack.Add(state.Copy());
        DrawContent(node, name, state, attributes);
        stack.RemoveAt(stack.Count - 1);
        if (masked != null) {
            measuring--;
        }
        drawing.Remove(node);
        return masked;
    }

    // Moves what a use element draws by its x and y.
    private static void MoveUse(SVGState state, Dictionary<String, String> attributes) {
        state.matrix = SVGState.Multiply(state.matrix, Moved(
                state.ViewportLength(Attribute(attributes, "x"), state.viewport[0], 0.0),
                state.ViewportLength(Attribute(attributes, "y"), state.viewport[1], 0.0)));
    }

    private static double[] Moved(double x, double y) {
        return new double[] {1.0, 0.0, 0.0, 1.0, x, y};
    }

    // Draws what the element of the state is, and the elements in it.
    private void DrawContent(XMLNode node, String name, SVGState state, Dictionary<String, String> attributes) {
        if (name.Equals("text")) {
            if (!state.hidden) {
                AddText(node, state, attributes);
            }
            return;
        }
        if (name.Equals("use")) {
            XMLNode target = ElementOf(Href(node));
            // A use of an element being drawn, one the use is in, is a circular
            // reference, which SVG 1.1 section 5.6 makes an error, and is not
            // drawn. A marker is drawn on paths alone.
            if (target != null && !target.GetLocalName().Equals("marker") && !state.hidden
                    && !reusing.Contains(target) && !drawing.Contains(target)) {
                SVGState parent = state.Copy();
                parent.context = new SVGContext();  // A context-fill in it is that of the use
                parent.context.state = state;
                parent.context.uses = target;
                stack.Add(parent);
                reusing.Add(target);
                useSize = new String[] {Attribute(attributes, "width"), Attribute(attributes, "height")};
                XMLNode copied = rules.SetCopied(target);
                try {
                    Draw(target, true);
                } finally {
                    rules.SetCopied(copied);
                }
                reusing.Remove(target);
                stack.RemoveAt(stack.Count - 1);
            }
            return;
        }
        List<PathOp> operations = ShapeOperations(name, attributes, state);
        long count = (reusing.Count > 0) ? operations.Count : 0;
        if (!state.hidden && operations.Count > 0) {
            count += ClipOperations(state.clips) + ((state.dashArray == null) ? 0 : state.dashArray.Length);
        }
        CountOperations(count);
        if (name.Equals("line")) {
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
        String pathLength = Attribute(attributes, "pathLength");
        if (state.dashArray != null && operations.Count > 0 && pathLength.Length > 0) {
            state.FitDashes(operations, pathLength);
        }
        if (vertices == null) {
            AddPath(state, operations);
        } else {
            AddMarkedPath(state, operations, vertices);
        }

        if (name.Equals("switch")) {
            DrawSwitch(node);
            return;
        }
        if (operations.Count > 0 || name.Equals("image")) {
            return;     // What is in a shape or a picture is not drawn
        }
        if (!CONTAINERS.Contains(name)) {
            return;     // Nor what is in an element that is none of SVG's
        }
        foreach (XMLNode child in node.GetChildren()) {
            Draw(child, false);
        }
    }

    // Returns true when the element is in another namespace than SVG.
    private static bool IsForeign(XMLNode node) {
        String space = node.GetNamespace();
        return !String.IsNullOrEmpty(space) && !space.Equals(NAMESPACE);
    }

    // Returns the choices of an element with the test of its systemLanguage, by
    // the rule of a switch. It is the same test each time the element is drawn,
    // so the number of them is that of the file.
    private List<SVGImage.Choice> WithLanguage(XMLNode node, List<SVGImage.Choice> choices) {
        String value = node.GetAttribute("systemLanguage");
        if (value == null) {
            return choices;
        }
        SVGImage.Switch test;
        if (!testOf.TryGetValue(node, out test)) {
            test = new SVGImage.Switch(SVGImage.Languages(value));
            testOf[node] = test;
            image.switches.Add(test);
        }
        return WithChoice(choices, new SVGImage.Choice(test, 0));
    }

    // Returns the choices with one more, in a new list, as a state never changes
    // them in place.
    private static List<SVGImage.Choice> WithChoice(List<SVGImage.Choice> choices, SVGImage.Choice choice) {
        List<SVGImage.Choice> with = (choices == null)
                ? new List<SVGImage.Choice>() : new List<SVGImage.Choice>(choices);
        with.Add(choice);
        return with;
    }

    // Reads the children of the switch that may be drawn. A switch that is drawn
    // again by a use element is the same switch, so the number of switches is
    // that of the file.
    private void DrawSwitch(XMLNode node) {
        SVGImage.Switch choice;
        if (!switchOf.TryGetValue(node, out choice)) {
            choice = new SVGImage.Switch(node);
            switchOf[node] = choice;
            image.switches.Add(choice);
        }
        SVGState state = stack[stack.Count - 1];
        List<SVGImage.Choice> choices = state.choices;
        for (int i = 0; i < choice.children.Count; i++) {
            state.choices = WithChoice(choices, new SVGImage.Choice(choice, i));
            Draw(choice.children[i], false);
        }
    }

    // Returns true when the value of a property that is an attribute too is one to
    // use for it: a length that can be read, and auto for the sizes that have it.
    // The attribute stays for any other, such as a calc(). An svg element in another
    // has the sizes of its attributes alone, as in a browser, and that of the file
    // those of its style unless they are of the page around it.
    private bool GivesGeometry(SVGState state, String name, String value, XMLNode node) {
        value = SVGState.Trim(value);
        bool size = name.Equals("width") || name.Equals("height");
        if (node.GetLocalName().Equals("svg") && (node != document || !size
                || value.Equals("auto") || value.EndsWith("%", StringComparison.Ordinal))) {
            return false;
        }
        bool radius = name.Equals("rx") || name.Equals("ry");
        if (value.Equals("auto")) {
            return size || radius;
        }
        double length;
        return state.Length(value, 100.0, out length) && (length >= 0.0 || (!radius
                && (name.EndsWith("x", StringComparison.Ordinal) || name.EndsWith("y", StringComparison.Ordinal))));
    }

    // Returns the state of an element whose parent has the given one: its
    // presentation attributes, in their order, then the rules of the style
    // sheet for it, the least specific first, then its style attribute, and its
    // transform.
    private SVGState ElementState(SVGState parent, XMLNode node,
            Dictionary<String, String> attributes, List<String> order) {
        SVGState state = parent.Copy();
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
        List<SVGDeclaration> declarations = rules.DeclarationsFor(
                node, Attribute(attributes, "style"), ref state.variables);
        // The font size first, which the em of the other properties are of
        String size;
        if (attributes.TryGetValue("font-size", out size)) {
            SetProperty(state, parent, "font-size", size);
        }
        foreach (SVGDeclaration declaration in declarations) {
            if (declaration.name.Equals("font-size") || declaration.name.Equals("font")) {
                SetProperty(state, parent, declaration.name, declaration.value);
            }
        }
        foreach (String name in order) {
            if (name.Equals("font-size") || name.EndsWith("href", StringComparison.Ordinal)
                    || ONLY_CSS.Contains(name)) {
                continue;   // An href can be megabytes, and is no property
            }
            if (name.Equals("transform")) {
                double[] matrix = SVGState.ParseTransform(attributes[name], null);
                if (matrix != null) {
                    state.transform = matrix;
                }
                continue;
            }
            SetProperty(state, parent, name, attributes[name]);
        }
        bool geometry = !node.GetLocalName().Equals("text") && !node.GetLocalName().Equals("tspan");
        foreach (SVGDeclaration declaration in declarations) {
            if (geometry && GEOMETRY.Contains(declaration.name)) {
                // Its size and place, which are properties too, win over the attributes
                String value = rules.ValueOf(declaration.value, state.variables);
                if (value != null && declaration.name.Equals("d")) {
                    value = PathOf(value);
                }
                if (value != null
                        && (declaration.name.Equals("d") || GivesGeometry(state, declaration.name, value, node))) {
                    attributes[declaration.name] = value;
                }
                continue;
            }
            if (!declaration.name.Equals("font-size")) {
                float fontSize = state.fontSize;
                SetProperty(state, parent, declaration.name, declaration.value);
                state.fontSize = fontSize;  // A font may be before the font-size that was read first
            }
        }
        state.hidden = state.hidden || state.undisplayed;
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
        state.opacity = (float) (state.opacity * state.ownOpacity);
        if (state.decoration != 0) {
            SVGTextLine line = new SVGTextLine();
            line.kinds = state.decoration;
            line.fill = state.fillCurrent ? state.color : state.fill;
            line.alpha = state.DrawnFillAlpha();
            if (state.invisible) {
                line.fill = Color.transparent;
            }
            state.decoration = 0;
            state.lines = (state.lines == null) ? new List<SVGTextLine>() : new List<SVGTextLine>(state.lines);
            state.lines.Add(line);
        }
        if (!SVGState.IsIdentity(state.transform)) {
            state.matrix = SVGState.Multiply(parent.matrix, state.Transformed());
        }
        return state;
    }

    // Sets the property of the state of an element, its variables read.
    private void SetProperty(SVGState state, SVGState parent, String name, String text) {
        String value = rules.ValueOf(text, state.variables);
        bool given = value != null;
        if (!given) {
            if (text.IndexOf("var(", StringComparison.Ordinal) == -1) {
                return;
            }
            value = "unset";    // As if it were not given at all
        }
        String word = SVGState.Trim(value);
        if (word.Equals("unset")) {
            // The opacity and the baseline-shift are not inherited
            word = (name.Equals("opacity") || name.Equals("baseline-shift")) ? "initial" : "inherit";
        }
        bool copied = false;
        if (word.Equals("inherit")) {
            copied = state.CopyProperty(parent, name);
        } else if (word.Equals("initial")) {
            copied = state.CopyProperty(new SVGState(), name);
        }
        if (given && !copied) {
            state.SetProperty(name, value);
        }
    }

    // Returns the path data in the path() of CSS, or null for another value.
    private static String PathOf(String value) {
        if (!value.StartsWith("path(", StringComparison.Ordinal)) {
            return null;
        }
        value = SVGState.Trim(value.Substring(5));
        if (value.EndsWith(")", StringComparison.Ordinal)) {
            value = value.Substring(0, value.Length - 1);
        }
        return value.Trim('"', '\'', ' ', '\t', '\r', '\n');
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
    // of no size.
    internal static List<PathOp> ShapeOperations(
            String name, Dictionary<String, String> attributes, SVGState state) {
        Builder b = new Builder();
        if (name.Equals("path")) {
            // Path data that is in error is drawn up to there, as SVG 1.1 section
            // 8.3.2 says, and so is data that does not start with a moveto
            List<PathOp> operations = SVG.ToPDF(SVG.GetOperations(Attribute(attributes, "d")));
            if (operations.Count > 0 && operations[0].cmd != 'M') {
                return new List<PathOp>();
            }
            return operations;
        } else if (name.Equals("rect")) {
            double x = Number(state, attributes, "x");
            double y = Number(state, attributes, "y");
            double w = Number(state, attributes, "width");
            double h = Number(state, attributes, "height");
            if (w <= 0.0 || h <= 0.0) {
                return b.operations;
            }
            // A radius that is not given is the other one, and neither is more
            // than half the side.
            double rx;
            double ry;
            Radii(state, attributes, out rx, out ry);
            rx = SVGBox.Least(rx, w/2.0);
            ry = SVGBox.Least(ry, h/2.0);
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
            double r = Number(state, attributes, "r");
            if (r <= 0.0) {
                return b.operations;
            }
            b.Ellipse(Number(state, attributes, "cx"), Number(state, attributes, "cy"), r, r);
        } else if (name.Equals("ellipse")) {
            double rx;
            double ry;
            Radii(state, attributes, out rx, out ry);   // One that is not given is the other
            if (rx <= 0.0 || ry <= 0.0) {
                return b.operations;
            }
            b.Ellipse(Number(state, attributes, "cx"), Number(state, attributes, "cy"), rx, ry);
        } else if (name.Equals("line")) {
            b.MoveTo(Number(state, attributes, "x1"), Number(state, attributes, "y1"));
            b.LineTo(Number(state, attributes, "x2"), Number(state, attributes, "y2"));
        } else if (name.Equals("polyline") || name.Equals("polygon")) {
            bool ok;
            List<double> points = SVG.Points(Attribute(attributes, "points"), out ok);
            if (points.Count < 4) {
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

    // Returns the coordinate or the size of a shape in the attribute, a
    // percentage of the side of the viewport it is along.
    private static double Number(SVGState state, Dictionary<String, String> attributes, String name) {
        double whole = state.Diagonal();
        if (name.Equals("x") || name.Equals("cx") || name.Equals("x1") || name.Equals("x2") || name.Equals("width")) {
            whole = state.viewport[0];
        } else if (name.Equals("y") || name.Equals("cy") || name.Equals("y1") || name.Equals("y2")
                || name.Equals("height")) {
            whole = state.viewport[1];
        }
        double length;
        state.Length(Attribute(attributes, name), whole, out length);
        return length;
    }

    // Reads the rx and the ry of a rectangle or an ellipse: one that is not given,
    // is auto or is not a length of zero or more is the other one.
    private static void Radii(SVGState state, Dictionary<String, String> attributes, out double rx, out double ry) {
        bool rxSet = state.Length(Attribute(attributes, "rx"), state.viewport[0], out rx) && rx >= 0.0;
        bool rySet = state.Length(Attribute(attributes, "ry"), state.viewport[1], out ry) && ry >= 0.0;
        if (!rxSet) {
            rx = rySet ? ry : 0.0;
        }
        if (!rySet) {
            ry = rxSet ? rx : 0.0;
        }
    }

    // Keeps the operations of what is not painted, for the bounding box of the
    // element it is in, when that is needed.
    private void AddUnpainted(List<PathOp> operations, double[] m) {
        if (measuring == 0) {
            return;
        }
        SVGPath path = new SVGPath();
        path.operations = operations;
        SVGImage.Transform(m, path.operations);
        unpainted.Add(path);
        image.clipShapes.Add(path);     // Scaled and moved with the image
        CountOperations(operations.Count);
    }

    // Gives the svg element of the file its background, and its transform, which
    // moves the image as it is drawn, after its viewBox is fitted to its size,
    // and around the middle of it unless its transform-origin says where.
    private void EnterRoot(SVGState state) {
        if (SVGState.IsIdentity(state.transform) && state.backgroundAlpha == 0f) {
            return;
        }
        double pixel = image.hasUnits ? (double) SVGImage.PIXEL : 1.0;
        double w = (double) image.w/pixel;
        double h = (double) image.h/pixel;
        double[] fitted = SVGState.IDENTITY;
        List<double> box = SVGState.ParseNumbers(image.viewBox ?? "");
        if (box != null && box.Count == 4 && box[2] > 0.0 && box[3] > 0.0) {
            if (w == 0.0 && h == 0.0) {
                w = box[2];
                h = box[3];
            } else if (w == 0.0) {
                w = h*box[2]/box[3];
            } else if (h == 0.0) {
                h = w*box[3]/box[2];
            }
            double[] fit = Fit(box, w, h, image.preserveAspectRatio ?? "");
            fitted = new double[] {fit[0], 0.0, 0.0, fit[1], fit[2] - box[0]*fit[0], fit[3] - box[1]*fit[1]};
        }
        double[] inverse = SVGRaster.FiniteInverse(fitted);
        if (inverse == null || !(w > 0.0 && h > 0.0)) {
            return;
        }
        if (!SVGState.IsIdentity(state.transform)) {
            SVGState moved = state.Copy();
            moved.viewport = new double[] {w, h};
            if (String.IsNullOrEmpty(moved.origin)) {
                moved.origin = "50% 50%";
            }
            state.matrix = SVGState.Multiply(inverse, SVGState.Multiply(moved.Transformed(), fitted));
        }
        if (state.backgroundAlpha > 0f && !state.hidden) {
            SVGState behind = new SVGState();
            behind.matrix = inverse;
            behind.fill = state.background;
            behind.fillAlpha = state.backgroundAlpha;
            behind.choices = state.choices;
            AddPath(behind, new SVGBox(0.0, 0.0, w, h).Operations(SVGState.IDENTITY));
        }
    }

    // EnterRoot for a file in an image element, whose size is that of the viewport
    // it is in.
    private void EnterEmbeddedRoot(SVGState state) {
        SVGState around = stack[stack.Count - 1];
        if (!SVGState.IsIdentity(state.transform) && String.IsNullOrEmpty(state.origin)) {
            state.origin = "50% 50%";
            state.matrix = SVGState.Multiply(around.matrix, state.Transformed());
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
        AddPath(behind, new SVGBox(0.0, 0.0, around.viewport[0], around.viewport[1]).Operations(SVGState.IDENTITY));
    }

    // Adds a path with markers, in the order of its paint-order: its fill, its
    // stroke and the markers.
    private void AddMarkedPath(SVGState state, List<PathOp> operations, List<double[]> vertices) {
        SVGContext context = new SVGContext();
        context.state = state;
        double x0;
        double y0;
        double x1;
        double y1;
        if (SVGGradient.Bounds(operations, out x0, out y0, out x1, out y1)) {
            context.box = new List<PathOp> {
                new PathOp('M', (float) x0, (float) y0), new PathOp('L', (float) x1, (float) y1)};
        }
        SVGState first = state.Copy();
        SVGState last = state.Copy();
        if (state.markersAt == 0) {
            TakeFill(last);
            TakeStroke(last);
        } else if (state.markersAt == 1 && state.strokeFirst) {
            TakeFill(first);
            TakeStroke(last);
        } else if (state.markersAt == 1) {
            TakeStroke(first);
            TakeFill(last);
        }
        if (state.markersAt < 2) {
            List<PathOp> copied = new List<PathOp>();
            AddCopies(operations, copied);
            AddPath(first, copied);
        }
        DrawMarkers(state, context, vertices);
        if (state.markersAt > 0) {
            AddPath(last, operations);
        }
    }

    private static void TakeFill(SVGState state) {
        state.fill = Color.transparent;
        state.fillGradient = null;
        state.fillPattern = null;
        state.fillCurrent = false;
    }

    private static void TakeStroke(SVGState state) {
        state.stroke = Color.transparent;
        state.strokeGradient = null;
        state.strokePattern = null;
        state.strokeCurrent = false;
    }

    // What the bounding box of an element is of: the element, and what the sizes in
    // it depend on where it is used.
    private struct BoxKey : IEquatable<BoxKey> {
        private readonly XMLNode node;
        private readonly bool used;     // A template is drawn, which is not where it stands
        private readonly String width;
        private readonly String height;
        private readonly double w;
        private readonly double h;
        private readonly float fontSize;

        internal BoxKey(XMLNode node, bool used, String[] size, SVGState around) {
            this.node = node;
            this.used = used;
            this.width = (used && size != null) ? size[0] : "";
            this.height = (used && size != null) ? size[1] : "";
            this.w = around.viewport[0];
            this.h = around.viewport[1];
            this.fontSize = around.fontSize;
        }

        public bool Equals(BoxKey other) {
            return node == other.node && used == other.used && w == other.w && h == other.h
                    && fontSize == other.fontSize && width.Equals(other.width) && height.Equals(other.height);
        }

        public override bool Equals(Object other) {
            return other is BoxKey && Equals((BoxKey) other);
        }

        public override int GetHashCode() {
            int hash = 31*(31*node.GetHashCode() + width.GetHashCode()) + height.GetHashCode();
            return 31*(31*(31*hash + w.GetHashCode()) + h.GetHashCode()) + fontSize.GetHashCode();
        }
    }

    // Returns the bounding box of what an element draws, in the user space it is in,
    // by drawing it once more without its transform, once for each place it has other
    // sizes in. The size of a text is not known yet, so it is in none.
    private SVGBox BoxOf(XMLNode node, bool used) {
        SVGState around = stack[stack.Count - 1];
        BoxKey key = new BoxKey(node, used, useSize, around);
        SVGBox box;
        if (boxesOf.TryGetValue(key, out box)) {
            return box;
        }
        double[] inverse = SVGRaster.FiniteInverse(around.matrix);
        if (inverse == null) {
            return SVGBox.NONE;
        }
        int before = image.paths.Count;
        int unpaintedBefore = unpainted.Count;
        bool wasBlended = blended;
        String[] size = useSize;
        double[] viewport = marker;
        XMLNode outer = unmoved;
        unmoved = node;
        measuring++;
        drawing.Remove(node);
        Draw(node, used);
        drawing.Add(node);
        measuring--;
        useSize = size;
        marker = viewport;
        unmoved = outer;
        blended = wasBlended;
        box = image.Extent(image.paths.GetRange(before, image.paths.Count - before), inverse, false);
        unpaintedBefore = Math.Min(unpaintedBefore, unpainted.Count);
        box = box.With(image.Extent(UnpaintedSince(unpaintedBefore), inverse, false));
        image.paths.RemoveRange(before, image.paths.Count - before);
        unpainted.RemoveRange(unpaintedBefore, unpainted.Count - unpaintedBefore);
        boxesOf[key] = box;
        return box;
    }

    // Finds the bounding boxes of the uses whose gradients or patterns the state
    // paints with, by drawing once more what they name.
    private void MeasureContexts(SVGState state) {
        if (state.fillGradient != null || state.fillPattern != null) {
            MeasureContext(state.fillContext);
        }
        if (state.strokeGradient != null || state.strokePattern != null) {
            MeasureContext(state.strokeContext);
        }
    }

    private void MeasureContext(SVGContext context) {
        if (context == null || context.uses == null) {
            return;
        }
        XMLNode target = context.uses;
        context.uses = null;
        double[] inverse = SVGRaster.FiniteInverse(context.state.matrix);
        if (inverse == null) {
            return;
        }
        int before = image.paths.Count;
        int unpaintedBefore = unpainted.Count;
        bool wasBlended = blended;
        bool isNew = reusing.Add(target);
        SVGState around = context.state.Copy();
        around.context = null;
        stack.Add(around);
        measuring++;
        String[] size = useSize;
        double[] viewport = marker;
        XMLNode copied = rules.SetCopied(target);
        try {
            Draw(target, true);
        } finally {
            rules.SetCopied(copied);
        }
        useSize = size;
        marker = viewport;
        measuring--;
        if (isNew) {
            reusing.Remove(target);
        }
        stack.RemoveAt(stack.Count - 1);
        blended = wasBlended;
        SVGBox box = image.Extent(image.paths.GetRange(before, image.paths.Count - before), inverse, false);
        unpaintedBefore = Math.Min(unpaintedBefore, unpainted.Count);
        box = box.With(image.Extent(UnpaintedSince(unpaintedBefore), inverse, false));
        image.paths.RemoveRange(before, image.paths.Count - before);
        unpainted.RemoveRange(unpaintedBefore, unpainted.Count - unpaintedBefore);
        if (!box.IsEmpty()) {
            context.box = box.Operations(SVGState.IDENTITY);
        }
    }

    // Makes a subpath of no length, which a PDF does not draw the square caps of,
    // one of the least length, along the x of the user space.
    private static void StretchDots(List<PathOp> operations, double[] m) {
        double length = SVGCurve.Distance(m[0], m[1]);
        if (!(length > 0.0)) {
            return;
        }
        int i = 0;
        while (i < operations.Count) {
            PathOp start = operations[i];
            int end = i + 1;
            bool same = start.cmd == 'M';
            for (; end < operations.Count && operations[end].cmd != 'M'; end++) {
                PathOp op = operations[end];
                same = same && op.x == start.x && op.y == start.y && (op.cmd != 'C'
                        || (op.x1 == op.x && op.y1 == op.y && op.x2 == op.x && op.y2 == op.y));
            }
            if (same && end > i + 1 && operations[i + 1].cmd != 'Z') {
                for (int k = i + 1; k < end; k++) {
                    PathOp op = operations[k];
                    op.cmd = 'L';
                    op.x += (float) (m[0]/length*0.02);
                    op.y += (float) (m[1]/length*0.02);
                }
            }
            i = end;
        }
    }

    // Adds the operations of a path or a shape to the image, in the space of
    // the svg element, with what the state draws them with, unless they draw
    // nothing: a shape in <defs> or of no size, or with neither a fill nor a
    // stroke.
    private void AddPath(SVGState state, List<PathOp> operations) {
        double[] m = state.matrix;
        double det = m[0]*m[3] - m[1]*m[2];
        if (state.hidden || operations.Count == 0 || det == 0.0) {
            return;
        }
        if (state.invisible) {
            AddUnpainted(operations, m);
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
        MeasureContexts(state);
        if (state.fillGradient != null && !state.fillCurrent && path.fill != Color.transparent) {
            SVGGradientFill f = state.fillGradient.Fill(
                    state, state.fillContext, operations, 0.0, ref image.shadingPieces);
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
            double reach = SVGImage.StrokeReach(state.strokeWidth, state.miterLimit);
            SVGGradientFill f = state.strokeGradient.Fill(
                    state, state.strokeContext, operations, reach, ref image.shadingPieces);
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
            SVGPatternFill f = PatternFill(state.fillPattern, state, state.fillContext, operations);
            if (f != null) {
                path.pattern = f;
                path.fill = Color.black;    // Not drawn: the pattern is
                path.fillAlpha = (float) (state.fillOpacity * state.opacity);
            }
        }
        if (state.strokePattern != null && state.strokeWidth > 0f) {
            SVGPatternFill f = PatternFill(state.strokePattern, state, state.strokeContext, operations);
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
            AddUnpainted(operations, m);
            return;
        }
        double scale = Math.Sqrt(Math.Abs(det));
        if (state.nonScaling) {     // As wide in the image as it says, whatever the transform
            scale = 1.0;
            path.nonScaling = true;
        } else if (path.stroke != Color.transparent) {
            path.pen = SVGImage.StrokePen(m);
        }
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
        SVGImage.Transform(m, operations);
        if (path.stroke != Color.transparent && state.lineCap == CapStyle.PROJECTING_SQUARE) {
            StretchDots(operations, m);
        }
        image.paths.Add(path);
    }

    // Adds the clip path the clip-path of the element names to those of the
    // state, when it can before the element is drawn: one in objectBoundingBox
    // units and one that is a mask wait until then, and it returns true. A clip
    // path that is not there, or that is being read, is left out; one with
    // neither a shape nor a glyph hides the element, as SVG clips all of it away.
    private bool Clip(SVGState state, List<PathOp> operations, out SVGClip clip) {
        clip = null;
        XMLNode node = ElementOf(state.clipPath);
        if (node == null || !node.GetLocalName().Equals("clipPath") || reusing.Contains(node)) {
            return false;
        }
        double[] box = SVGState.IDENTITY;
        if (SVGState.Trim(Attribute(node, "clipPathUnits")).Equals("objectBoundingBox")) {
            double x0 = 0.0;
            double y0 = 0.0;
            double x1 = 0.0;
            double y1 = 0.0;
            if (operations == null || !SVGGradient.Bounds(operations, out x0, out y0, out x1, out y1)) {
                return operations == null;
            }
            if (!(x1 > x0 && y1 > y0)) {
                state.hidden = true;
                return false;
            }
            box = new double[] {x1 - x0, 0.0, 0.0, y1 - y0, x0, y0};
        }
        SVGClip read = ReadClip(node, state.matrix, box, state.viewport);
        if (read == null) {
            state.hidden = true;
            return false;
        }
        List<SVGPath> clips = (state.clips == null) ? new List<SVGPath>() : new List<SVGPath>(state.clips);
        clips.AddRange(read.outer);
        state.clips = (clips.Count > 0) ? clips : null;
        if (read.mask != null) {
            clip = read;
            return true;
        }
        clips.Add(read.path);
        state.clips = clips;
        clip = read.within;
        return clip != null;
    }

    // Reads the clipPath element for the user space of the matrix, in which the
    // box takes its units, or returns null for one that clips all away. Its
    // shapes are those of its children, or that a use in it names, moved by its x
    // and y. A clip path of one shape keeps the clip-rule of the shape; several
    // are one path whose nonzero rule draws their union, each turned the same way
    // round, as opposite ways would cancel out where they overlap. It is read
    // again for each element it clips, as the matrices of its texts are.
    private SVGClip ReadClip(XMLNode clipPath, double[] matrix, double[] box, double[] viewport) {
        XMLNode copied = rules.SetCopied(null);
        try {
            if (stack.Count + tspans + reusing.Count > 2*MAX_DEPTH) {
                throw DepthError();
            }
            reusing.Add(clipPath);
            SVGClip clip = ReadShapes(clipPath, matrix, box, viewport);
            reusing.Remove(clipPath);
            return clip;
        } finally {
            rules.SetCopied(copied);
        }
    }

    private SVGClip ReadShapes(XMLNode clipPath, double[] matrix, double[] box, double[] viewport) {
        CountAttributes(clipPath);
        SVGState around = Inherited(clipPath).Copy();
        around.hidden = false;      // A clipPath element is not displayed anyway
        around.viewport = viewport;
        around.matrix = SVGState.Multiply(SVGState.Multiply(matrix, around.Transformed()), box);
        around.opacity = 1f;
        around.clips = null;
        SVGClip clip = new SVGClip();
        SVGClip inner;
        if (around.clipPath != null) {
            SVGState own = around.Copy();
            own.matrix = matrix;
            Clip(own, null, out inner);
            if (own.hidden) {
                return null;
            }
            if (own.clips != null) {
                clip.outer.AddRange(own.clips);
            }
            clip.within = inner;
        }
        around.clipPath = null;
        List<SVGPath> parts = new List<SVGPath>();
        List<SVGPath> texts = new List<SVGPath>();
        int read = 0;       // What is read of the texts
        // The texts and the shapes, in the masks of their clip paths
        List<SVGPath> textMasks = new List<SVGPath>();
        List<SVGPath> shapeMasks = new List<SVGPath>();
        bool wrapped = false;
        bool masked = false;
        foreach (XMLNode child in clipPath.GetChildren()) {
            CountAttributes(child);
            List<String> order = new List<String>();
            Dictionary<String, String> attributes = Attributes(child, order);
            SVGState shape = ElementState(around, child, attributes, order);
            XMLNode node = child;
            String name = child.GetLocalName();
            List<SVGState> owners = new List<SVGState>();   // The states with the clip paths of the shape
            if (name.Equals("use")) {
                MoveUse(shape, attributes);
                owners.Add(shape.Copy());
                XMLNode target = ElementOf(Href(child));
                if (target == null) {
                    continue;
                }
                CountAttributes(target);
                order = new List<String>();
                attributes = Attributes(target, order);
                XMLNode outerCopied = rules.SetCopied(target);
                try {
                    shape = ElementState(shape, target, attributes, order);
                } finally {
                    rules.SetCopied(outerCopied);
                }
                node = target;
                name = target.GetLocalName();
            }
            owners.Add(shape.Copy());
            if (shape.hidden || shape.invisible) {
                continue;
            }
            SVGPath path = new SVGPath();
            path.fill = Color.black;
            path.operations = new List<PathOp>();
            List<PathOp> operations = null;
            if (name.Equals("text")) {
                TakeFill(shape);
                TakeStroke(shape);
                shape.fill = Color.black;
                shape.fillAlpha = 1f;
                shape.fillOpacity = 1f;
                shape.opacity = 1f;
                clipping = true;
                SVGText text = ReadText(node, shape, attributes);
                clipping = false;
                read += text.Operations();
                double[] m = shape.matrix;
                if (!text.Clips() || m[0]*m[3] - m[1]*m[2] == 0.0) {
                    continue;
                }
                path.text = text;
            } else {
                operations = ShapeOperations(name, attributes, shape);
                if (operations.Count == 0) {
                    continue;
                }
            }
            bool hidden = false;
            List<SVGClip> wraps = new List<SVGClip>();  // The clip paths of the shape that are masks
            foreach (SVGState state in owners) {
                if (state.clipPath == null) {
                    continue;
                }
                state.clips = path.clips;
                Clip(state, operations, out inner);
                hidden = hidden || state.hidden;
                path.clips = state.clips;
                for (; inner != null; inner = inner.within) {
                    wraps.Add(inner);
                }
            }
            if (hidden) {
                continue;
            }
            masked = masked || (path.clips != null && path.clips.Count > 0);
            SVGPath drawn = path;
            foreach (SVGClip wrap in wraps) {
                image.clipShapes.Add(drawn);
                drawn = SVGImage.NewGroup(new List<SVGPath> {drawn});
                drawn.mask = wrap.mask;
                drawn.maskAlpha = true;
                drawn.flat = wrap.path;
            }
            wrapped = wrapped || wraps.Count > 0;
            if (path.text != null) {
                texts.Add(path);
                textMasks.Add(drawn);
                continue;
            }
            shapeMasks.Add(drawn);
            SVGImage.Transform(shape.matrix, operations);
            path.operations = operations;
            path.evenOdd = shape.clipEvenOdd;
            masked = masked || (name.Equals("path") && (path.evenOdd || TurnsBothWays(operations)));
            parts.Add(path);
        }
        long count = (long) clipPath.GetChildren().Count + read;
        if (parts.Count + texts.Count == 0) {
            CountOperations(count);
            return null;
        }
        if (parts.Count + texts.Count == 1) {
            // The clip paths of the only shape are clip paths of the element
            masked = false;
            SVGPath only = (texts.Count == 1) ? texts[0] : parts[0];
            if (only.clips != null) {
                clip.outer.AddRange(only.clips);
                only.clips = null;
            }
        }
        masked = masked || wrapped || (parts.Count > 0 && texts.Count > 0);
        if (masked) {
            clip.mask = new List<SVGPath>(textMasks);
            clip.mask.AddRange(shapeMasks);
            image.clipShapes.AddRange(clip.mask);
        }
        foreach (SVGPath part in parts) {
            List<PathOp> operations = part.operations;
            clip.path.evenOdd = part.evenOdd && parts.Count == 1;
            if (masked) {
                operations = new List<PathOp>();
                AddCopies(part.operations, operations);
            }
            if (parts.Count > 1 && Area(operations) < 0.0) {
                operations = Reversed(operations);
            }
            clip.path.operations.AddRange(operations);
        }
        if (parts.Count == 0) {
            clip.path.parts = texts;
            clip.path.glyphs = read;
            if (!masked) {
                image.clipShapes.AddRange(texts);
            }
        }
        image.clipShapes.Add(clip.path);
        CountOperations(count + clip.path.operations.Count);
        return clip;
    }

    // Clips what an element drew, the paths since before, to a clip path that had
    // to wait for it: one in objectBoundingBox units, or one that is a mask,
    // given. The bounding box of an element with text is not known until its
    // fonts are, so there one in those units is left out.
    private void ClipDrawn(SVGState state, int before, List<SVGPath> unpainted, SVGClip clip) {
        List<SVGPath> paths = image.paths;
        if (clip == null) {
            List<PathOp> operations = new List<PathOp>();
            bool known = AddOperations(unpainted, operations)
                    && AddOperations(paths.GetRange(before, paths.Count - before), operations);
            CountOperations(known ? operations.Count : 0);
            if (!known) {
                return;
            }
            double[] inverse = SVGGradient.Inverse(state.matrix);
            if (inverse == null) {
                return;
            }
            SVGImage.Transform(inverse, operations);
            SVGState own = state.Copy();
            own.hidden = false;
            own.clips = null;
            Clip(own, operations, out clip);
            if (own.hidden) {
                paths.RemoveRange(before, paths.Count - before);
                return;
            }
            ClipPaths(paths.GetRange(before, paths.Count - before), own.clips);
        }
        for (; clip != null; clip = clip.within) {
            List<SVGPath> group = paths.GetRange(before, paths.Count - before);
            image.clipShapes.AddRange(group);
            SVGPath path = SVGImage.NewGroup(group);
            path.choices = state.choices;
            path.mask = clip.mask;
            path.maskAlpha = true;
            path.flat = clip.path;
            path.isolated = blended;
            paths.RemoveRange(before, paths.Count - before);
            paths.Add(path);
        }
    }

    // Adds the clip paths to those of the paths, and of what is in them.
    private void ClipPaths(List<SVGPath> paths, List<SVGPath> clips) {
        CountOperations(((long) paths.Count) * (1 + ClipOperations(clips)));
        foreach (SVGPath path in paths) {
            List<SVGPath> all = (path.clips == null) ? new List<SVGPath>() : new List<SVGPath>(path.clips);
            if (clips != null) {
                all.AddRange(clips);
            }
            path.clips = (all.Count > 0) ? all : null;
            if (path.group != null && path.filter == null) {
                ClipPaths(path.group, clips);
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
    private void Mask(SVGState state, int before, List<SVGPath> unpainted) {
        List<SVGPath> paths = image.paths;
        XMLNode node = ElementOf(state.mask);
        if (node == null || !node.GetLocalName().Equals("mask") || reusing.Contains(node) || drawing.Contains(node)) {
            return;
        }
        List<SVGPath> group = paths.GetRange(before, paths.Count - before);
        Dictionary<String, String> attributes;
        SVGState inside = StateOf(node, state, out attributes);
        bool maskAlpha = inside.maskAlpha;
        if (state.maskMode == "alpha") {
            maskAlpha = true;
        } else if (state.maskMode == "luminance") {
            maskAlpha = false;
        }
        bool linear = inside.linear && !maskAlpha;
        bool userSpace = SVGState.Trim(Attribute(attributes, "maskUnits")).Equals("userSpaceOnUse");
        bool inBox = SVGState.Trim(Attribute(attributes, "maskContentUnits")).Equals("objectBoundingBox");
        double[] box = new double[4];   // The x, y, width and height of the bounding box
        bool known = false;
        bool measured = false;
        if (!userSpace || inBox) {
            List<PathOp> operations = new List<PathOp>();
            measured = AddOperations(unpainted, operations) && AddOperations(group, operations);
            CountOperations(measured ? operations.Count : 0);
            known = measured && BoundingBox(operations, state.matrix, box);
        }
        if (!known && measured && !userSpace) {
            paths.RemoveRange(before, paths.Count - before);    // In a mask of no size
            return;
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
            x = state.ViewportLength(Attribute(attributes, "x"), vw, -0.1*vw);
            y = state.ViewportLength(Attribute(attributes, "y"), vh, -0.1*vh);
            w = state.ViewportLength(Attribute(attributes, "width"), vw, 1.2*vw);
            h = state.ViewportLength(Attribute(attributes, "height"), vh, 1.2*vh);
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
            ClipToViewport(inside, x, y, w, h);
        }
        if (inBox) {
            inside.matrix = SVGState.Multiply(
                    inside.matrix, new double[] {box[2], 0.0, 0.0, box[3], box[0], box[1]});
            inside.viewport = new double[] {1.0, 1.0};
        }
        List<SVGPath> mask = DrawApart(node, inside);
        if (mask.Count == 0) {
            return;
        }
        image.clipShapes.AddRange(group);
        image.clipShapes.AddRange(mask);
        SVGPath path = SVGImage.NewGroup(group);
        path.choices = state.choices;
        path.mask = mask;
        path.maskAlpha = maskAlpha;
        path.maskLinear = linear;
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
        SVGImage.Transform(SVGGradient.Inverse(matrix), operations);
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
    // with a mask among them. Returns false when there is a text, whose size is
    // not known before its font is.
    private static bool AddOperations(List<SVGPath> paths, List<PathOp> operations) {
        foreach (SVGPath path in paths) {
            if (path.outside) {
                continue;
            }
            if (path.text != null) {
                return false;
            }
            if (path.operations != null) {
                AddCopies(path.operations, operations);
            }
            if (path.group != null && !AddOperations(path.group, operations)) {
                return false;
            }
        }
        return true;
    }

    private static void AddCopies(List<PathOp> from, List<PathOp> operations) {
        foreach (PathOp op in from) {
            operations.Add(op.Copy());
        }
    }

    // Adds the clip path to those of the element.
    private void AddClip(SVGState state, SVGPath clip) {
        image.clipShapes.Add(clip);
        List<SVGPath> clips = (state.clips == null) ? new List<SVGPath>() : new List<SVGPath>(state.clips);
        clips.Add(clip);
        state.clips = clips;
    }

    // Returns true when subpaths of the path go round opposite ways, as those of a
    // hole do.
    private static bool TurnsBothWays(List<PathOp> operations) {
        double first = 0.0;
        int start = 0;
        for (int i = 1; i <= operations.Count; i++) {
            if (i == operations.Count || operations[i].cmd == 'M') {
                double area = Area(operations.GetRange(start, i - start));
                if (area*first < 0.0) {
                    return true;
                }
                if (first == 0.0 && area != 0.0) {
                    first = (area < 0.0) ? -1.0 : 1.0;
                }
                start = i;
            }
        }
        return false;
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
        double w = state.ViewportLength(width, state.viewport[0], state.viewport[0]);
        double h = state.ViewportLength(height, state.viewport[1], state.viewport[1]);
        double vx = state.ViewportLength(Attribute(attributes, "x"), state.viewport[0], 0.0);
        double vy = state.ViewportLength(Attribute(attributes, "y"), state.viewport[1], 0.0);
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
            sx = SVGBox.Least(sx, sy);
            if (fields.Count > 1 && fields[1].Equals("slice")) {
                sx = SVGBox.Most(w/box[2], h/box[3]);
            }
            sy = sx;
            if (align.Length != 8) {
                align = "xMidYMid";
            }
            tx = SVGImage.AlignOffset(align.Substring(1, 3), 1f)*(w - box[2]*sx);
            ty = SVGImage.AlignOffset(align.Substring(5, 3), 1f)*(h - box[3]*sy);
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
        SVGImage.Transform(state.matrix, b.operations);
        SVGPath clip = new SVGPath();
        clip.operations = b.operations;
        AddClip(state, clip);
        CountOperations(clip.operations.Count);
    }

    // Reads an x, a y, a width or a height of a viewport, which may be a
    // percentage of the size of the one it is in, the given one if it has none.
    internal static double ViewportLength(String value, double whole, double given, float fontSize) {
        value = SVGState.Trim(value);
        if (value.Length == 0) {
            return given;
        }
        if (SVGState.IsInFontUnits(value)) {
            double length;
            SVGState.Length(value, whole, fontSize, out length);
            return length;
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

    // Returns the font size that lengths of an element that is not drawn are of,
    // such as those of a filter, or 0 when none of them is in its units.
    private float FontSizeOf(XMLNode node, params String[] values) {
        foreach (String value in values) {
            if (SVGState.IsInFontUnits(value)) {
                return Inherited(node).fontSize;
            }
        }
        return 0f;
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
        return area + (x*y0 - x0*y);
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
    internal static List<double[]> Vertices(List<PathOp> operations) {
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
                // And its start comes from its end
                first[2] = closing[2];
                first[3] = closing[3];
            }
            x = op.x;
            y = op.y;
        }
        List<double[]> result = new List<double[]>();
        foreach (double[] v in vertices) {
            double inLength = SVGGradient.Hypot(v[2], v[3]);
            double outLength = SVGGradient.Hypot(v[4], v[5]);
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
            if (Math.Abs(dx) < 1e-9 && Math.Abs(dy) < 1e-9 && inLength > 0.0) {
                dx = -v[3];     // A path that turns back: halfway between the two
                dy = v[2];
                if (outLength > 0.0 && v[2]*1e-9 < v[4]) {
                    dx = v[3];
                    dy = -v[2];
                }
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
    private void DrawMarkers(SVGState state, SVGContext context, List<double[]> vertices) {
        int before = image.paths.Count;
        int last = vertices.Count - 1;
        for (int i = 0; i <= last; i++) {
            if (i == 0) {
                DrawMarker(state.markerStart, context, vertices[i], true);
            }
            if (i > 0 && i < last) {
                DrawMarker(state.markerMid, context, vertices[i], false);
            }
            if (i == last) {
                DrawMarker(state.markerEnd, context, vertices[i], false);
            }
        }
        for (int i = before; i < image.paths.Count; i++) {
            image.paths[i].outside = true;
        }
    }

    // Draws the marker at the vertex: its refX, refY there, turned as its
    // orient says, and its viewBox fitted to its markerWidth and
    // markerHeight, which are in units of the stroke width unless its
    // markerUnits are userSpaceOnUse. A size of nothing draws nothing. What is
    // drawn is clipped to that viewport, as hidden is the overflow of a marker
    // unless given, and the viewport is where the viewBox fitted to it leaves it.
    private void DrawMarker(String id, SVGContext context, double[] vertex, bool start) {
        XMLNode node = ElementOf(id);
        if (node == null || !node.GetLocalName().Equals("marker") || reusing.Contains(node)) {
            return;
        }
        XMLNode copied = rules.SetCopied(null);
        try {
            DrawMarker(node, context, vertex, start);
        } finally {
            rules.SetCopied(copied);
        }
    }

    private void DrawMarker(XMLNode node, SVGContext context, double[] vertex, bool start) {
        SVGState state = context.state;
        SVGMarker read = MarkerOf(node);
        double angle = read.angle;
        if (read.auto) {
            angle = (start && read.reversed) ? vertex[2] + 180.0 : vertex[2];
        }
        double units = read.userSpace ? 1.0 : (double) state.strokeWidth;
        double width = MarkerSize(read.width, state.viewport[0], read.fontSize);
        double height = MarkerSize(read.height, state.viewport[1], read.fontSize);
        if (width == 0.0 || height == 0.0) {
            return;
        }
        double sx = 1.0;
        double sy = 1.0;
        double[] viewport = {0.0, 0.0, width, height};
        List<double> box = read.viewBox;
        if (box != null) {
            if (box[2] <= 0.0 || box[3] <= 0.0) {
                return;     // A viewBox of no size draws nothing
            }
            double[] fit = Fit(box, width, height, read.aspect);
            sx = fit[0];
            sy = fit[1];
            viewport = new double[] {box[0] - fit[2]/sx, box[1] - fit[3]/sy, width/sx, height/sy};
        }
        double radians = ToRadians(angle);
        double cos = SVGState.Steady(Math.Cos(radians));
        double sin = SVGState.Steady(Math.Sin(radians));
        double[] m = SVGState.Multiply(state.matrix, new double[] {cos, sin, -sin, cos, vertex[0], vertex[1]});
        m = SVGState.Multiply(m, new double[] {units*sx, 0.0, 0.0, units*sy, 0.0, 0.0});
        m = SVGState.Multiply(m, Moved(
                -MarkerPoint(read.refX, "left", "right", viewport[2], state.viewport[0], read.fontSize),
                -MarkerPoint(read.refY, "top", "bottom", viewport[3], state.viewport[1], read.fontSize)));
        // The marker inherits from the elements it is in, not from the path.
        SVGState around = read.around.Copy();
        around.paints = state.paints;
        around.gradients = state.gradients;
        around.patterns = state.patterns;
        around.clips = state.clips;
        around.choices = state.choices;
        around.viewport = state.viewport;
        around.hidden = false;
        around.opacity = 1f;
        around.matrix = m;
        around.context = context;
        stack.Add(around);
        reusing.Add(node);
        marker = viewport;
        Draw(node, true);
        reusing.Remove(node);
        stack.RemoveAt(stack.Count - 1);
    }

    // What the attributes of a marker element say, read once however many
    // vertices have it, and the state of the element it is in.
    private sealed class SVGMarker {
        internal bool auto = false;
        internal bool reversed = false;
        internal double angle = 0.0;
        internal bool userSpace = false;
        internal String width;
        internal String height;
        internal List<double> viewBox = null;
        internal String aspect;
        internal String refX;
        internal String refY;
        internal float fontSize = 0f;   // Of the marker element, when one of these is in its units
        internal SVGState around;
    }

    // Reads the marker element.
    private SVGMarker MarkerOf(XMLNode node) {
        SVGMarker read;
        if (markers.TryGetValue(node, out read)) {
            return read;
        }
        read = new SVGMarker();
        read.width = ShortAttribute(node, "markerWidth");
        read.height = ShortAttribute(node, "markerHeight");
        read.aspect = ShortAttribute(node, "preserveAspectRatio");
        read.refX = ShortAttribute(node, "refX");
        read.refY = ShortAttribute(node, "refY");
        read.userSpace = ShortAttribute(node, "markerUnits").Equals("userSpaceOnUse");
        String orient = ShortAttribute(node, "orient");
        read.reversed = orient.Equals("auto-start-reverse");
        read.auto = orient.Equals("auto") || read.reversed;
        if (!read.auto) {
            SVGState.ParseAngle(orient, out read.angle);
        }
        List<double> box = SVGState.ParseNumbers(Attribute(node, "viewBox"));
        if (box != null && box.Count == 4) {
            read.viewBox = box;
        }
        read.fontSize = FontSizeOf(node, read.width, read.height, read.refX, read.refY);
        List<XMLNode> elements = rules.WithAncestors(node);
        read.around = (elements.Count > 1) ? Inherited(elements[elements.Count - 2]) : new SVGState();
        markers[node] = read;
        return read;
    }

    private static String ShortAttribute(XMLNode node, String name) {
        return SVGState.Trim(Short(Attribute(node, name)));
    }

    // Reads the refX or the refY, which may be a word, for a part of the marker, or
    // a percentage of the viewport it is in.
    private static double MarkerPoint(
            String value, String least, String most, double size, double whole, float fontSize) {
        if (value.Equals(least)) {
            return 0.0;
        }
        if (value.Equals("center")) {
            return size/2.0;
        }
        return value.Equals(most) ? size : ViewportLength(value, whole, 0.0, fontSize);
    }

    // Reads the markerWidth or the markerHeight: 3 unless given.
    private static double MarkerSize(String value, double whole, float fontSize) {
        if (SVGState.Trim(value).Length == 0) {
            return 3.0;
        }
        double size = ViewportLength(value, whole, 0.0, fontSize);
        return (size > 0.0) ? size : 0.0;
    }

    // Adds a text element, with its tspan elements, as the runs of its
    // characters.
    private void AddText(XMLNode node, SVGState state, Dictionary<String, String> attributes) {
        state.shift = state.ownShift;
        SVGText text = ReadText(node, state, attributes);
        bool empty = true;
        long count = 0;
        foreach (SVGText.Run run in text.runs) {
            if (run.text.Length > 0) {
                empty = false;
            }
            count += ClipOperations(state.clips);
            if (reusing.Count > 0) {
                count += 1 + Util.CodePointCount(run.text);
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
        image.paths.Add(path);
    }

    // Returns the text of a text element, as its runs.
    private SVGText ReadText(XMLNode node, SVGState state, Dictionary<String, String> attributes) {
        SVGText text = new SVGText();
        text.matrix = state.matrix;
        text.viewport = state.viewport;
        AddRuns(text, node, state, attributes, stack.Count + tspans);
        if (text.languages) {
            text.KeepRuns();
        }
        text.CollapseSpaces();
        CountOperations(text.Spread());
        return text;
    }

    // Adds the runs of a text or a tspan element. A tspan counts as a level of
    // the depth of the elements.
    private void AddRuns(SVGText text, XMLNode node, SVGState state, Dictionary<String, String> attributes,
            int depth) {
        if (depth > MAX_DEPTH) {
            throw DepthError();
        }
        if (clipping) {
            CountOperations(1);
        }
        List<SVGTextPlaces> places = text.places;
        SVGTextFit fit = text.fit;
        BeginText(text, state, attributes);
        foreach (object item in node.GetContent()) {
            String characters = item as String;
            if (characters != null) {
                AddRun(text, characters, state, depth);
                continue;
            }
            XMLNode child = (XMLNode) item;
            String name = child.GetLocalName();
            if (!name.Equals("tspan") && !name.Equals("a") && (!name.Equals("textPath") || text.curve != null)) {
                continue;   // A title or a desc is not drawn
            }
            if (reusing.Count > 0 || clipping) {
                CountAttributes(child);
            }
            List<String> childOrder = new List<String>();
            Dictionary<String, String> childAttributes = Attributes(child, childOrder);
            SVGState childState = ElementState(state, child, childAttributes, childOrder);
            childState.matrix = state.matrix;   // A tspan has no transform
            childState.shift = state.shift + childState.ownShift;
            if (!clipping) {
                text.languages = text.languages || child.GetAttribute("systemLanguage") != null;
                childState.choices = WithLanguage(child, childState.choices);
            }
            if (childState.hidden) {
                continue;
            }
            SVGTextCurve curve = text.curve;
            if (name.Equals("textPath")) {
                text.curve = TextCurve(child, childState);
                if (text.curve == null) {
                    continue;
                }
                childAttributes = new Dictionary<String, String>();     // It has no x, y, dx and dy
            }
            AddRuns(text, child, childState, childAttributes, depth + 1);
            text.curve = curve;
        }
        text.places = places;
        text.fit = fit;
    }

    // Adds a run of the characters, as the state draws them.
    private void AddRun(SVGText text, String characters, SVGState state, int depth) {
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
        run.fillAlpha = state.DrawnFillAlpha();
        run.strokeAlpha = state.DrawnStrokeAlpha();
        run.strokeWidth = state.strokeWidth;
        run.strokeFirst = state.strokeFirst;
        run.fillGradient = state.fillGradient;
        run.strokeGradient = state.strokeCurrent ? null : state.strokeGradient;
        run.lineJoin = state.lineJoin;
        run.miterLimit = state.miterLimit;
        run.choices = state.choices;
        run.curve = text.curve;
        run.lines = SVGTextLine.CopyOf(state.lines);
        if (!state.invisible && !clipping) {
            // The size of the text is known once its font is: until then, a box
            // of about it is for how large the tile is read
            Builder b = new Builder();
            b.MoveTo(0.0, 0.0);
            b.LineTo(((double) state.fontSize)*0.5*(double) (1 + Util.CodePointCount(characters)),
                    (double) state.fontSize);
            // The patterns are as deep as the tspan
            int outer = tspans;
            tspans = depth - stack.Count;
            if (state.fillPattern != null) {
                SVGPatternFill f = PatternFill(state.fillPattern, state, null, b.operations);
                if (f != null) {
                    run.fillPattern = f;
                    run.fill = Color.black;     // Not drawn: the pattern is
                    run.fillAlpha = (float) (state.fillOpacity * state.opacity);
                }
            }
            if (state.strokePattern != null && state.strokeWidth > 0f) {
                SVGPatternFill f = PatternFill(state.strokePattern, state, null, b.operations);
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
        if (run.lines != null) {
            // The lines of an element around it in the same paint are drawn with it
            foreach (SVGTextLine line in run.lines) {
                line.own = line.fill == run.fill && line.alpha == run.fillAlpha;
            }
        }
        text.runs.Add(run);
    }

    // Reads a length, and returns NaN for one it cannot read or a percentage.
    private static double TextLength(String value, SVGState state) {
        double length;
        return state.Length(value, double.NaN, out length) ? length : double.NaN;
    }

    // Reads a list of the lengths of a text, NaN for one it cannot read, of which
    // the numbers are of the whole.
    private static double[] TextLengths(String value, double whole, SVGState state) {
        List<String> fields = SVGState.Fields(value.Replace(',', ' '));
        double[] lengths = new double[fields.Count];
        for (int i = 0; i < lengths.Length; i++) {
            if (!state.Length(fields[i], whole, out lengths[i])) {
                lengths[i] = double.NaN;
            }
        }
        return lengths;
    }

    // Adds to the text what the element says of its characters: their places and
    // its textLength. They are taken away again when the element is read.
    private void BeginText(SVGText text, SVGState state, Dictionary<String, String> attributes) {
        SVGTextPlaces places = new SVGTextPlaces(
                TextLengths(Attribute(attributes, "x"), state.viewport[0], state),
                TextLengths(Attribute(attributes, "y"), state.viewport[1], state),
                TextLengths(Attribute(attributes, "dx"), state.viewport[0], state),
                TextLengths(Attribute(attributes, "dy"), state.viewport[1], state));
        foreach (String field in SVGState.Fields(Attribute(attributes, "rotate").Replace(',', ' '))) {
            double angle;
            if (!SVGState.ParseDouble(field, out angle) || double.IsInfinity(angle)) {
                angle = 0.0;
            }
            places.rotate.Add(angle);
        }
        int count = places.Count();
        if (count > 0) {
            text.places = (text.places == null) ? new List<SVGTextPlaces>() : new List<SVGTextPlaces>(text.places);
            text.places.Add(places);
        }
        double length;
        String given = Attribute(attributes, "textLength");
        if (given.Length > 0 && state.Length(given, state.viewport[0], out length) && length > 0.0) {
            text.fit = new SVGTextFit(length,
                    SVGState.Trim(Attribute(attributes, "lengthAdjust")).Equals("spacingAndGlyphs"), text.fit);
        }
        CountOperations(count);
    }
}

/// <summary>
/// What a clipPath element clips to: a path, the union of its shapes, or its
/// texts when it has none, and the clip paths of its own, inside which it is.
/// What a path cannot hold, several shapes of which one is even-odd or has a clip
/// path of its own, or shapes and texts, is what a mask draws.
/// </summary>
internal sealed class SVGClip {
    internal readonly SVGPath path = new SVGPath();
    internal readonly List<SVGPath> outer = new List<SVGPath>();
    internal List<SVGPath> mask = null;
    internal SVGClip within = null;     // The clip path of the clip path, when that is a mask too

    internal SVGClip() {
        path.operations = new List<PathOp>();
    }
}
}   // End of PDFjet.NET namespace
