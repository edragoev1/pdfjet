/*
 * SVGState.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Reflection;
using System.Text;

namespace PDFjet.NET {
/// <summary>
/// What an element of an SVG file draws with: the properties it inherits from
/// its parent, changed by its own attributes, the rules of the style sheet for
/// its classes and its style attribute, in that order, and the transform from
/// its user space to that of the svg element.
/// </summary>
internal class SVGState {
    internal int fill = Color.black;            // Color.transparent is none
    internal int stroke = Color.transparent;
    internal bool fillCurrent = false;          // currentColor: the color property, as it is where it is used
    internal bool strokeCurrent = false;
    internal int color = Color.black;           // The color property
    internal float fillAlpha = 1f;              // The alpha of the fill color, as #f008 or rgba() has one
    internal float strokeAlpha = 1f;
    internal float colorAlpha = 1f;
    internal float strokeWidth = 1f;            // In the user space of the element
    internal bool evenOdd = false;              // fill-rule="evenodd"
    internal bool clipEvenOdd = false;          // clip-rule="evenodd"
    internal CapStyle lineCap = CapStyle.BUTT;
    internal JoinStyle lineJoin = JoinStyle.MITER;
    internal float miterLimit = 4f;
    internal float fillOpacity = 1f;
    internal float strokeOpacity = 1f;
    internal float opacity = 1f;                // The opacities of the element and its ancestors, multiplied
    internal float ownOpacity = 1f;             // The opacity of the element itself, not inherited
    internal double[] matrix = IDENTITY;        // Replaced, never changed in place
    internal double[] viewport = {0.0, 0.0};    // The width and the height of the viewport, in user units; replaced too
    internal bool hidden = false;               // In <defs> and the like, or under display="none": not drawn
    internal bool undisplayed = false;          // display="none", of the element itself, not inherited
    internal bool nonScaling = false;           // vector-effect="non-scaling-stroke", not inherited
    internal SVGContext context = null;         // Of what is in a marker or a use: the element it is drawn for
    internal SVGContext fillContext = null;     // Whose bounding box the gradient or the pattern of the fill is in
    internal SVGContext strokeContext = null;
    internal bool invisible = false;            // visibility: not painted, but its children may be
    internal float[] dashArray = null;          // stroke-dasharray, in the user space; null is a solid line
    internal float dashOffset = 0f;
    internal bool strokeFirst = false;          // paint-order: the stroke drawn before the fill
    internal int markersAt = 0;                 // How many of the fill and the stroke are drawn after the markers
    internal bool pixelated = false;            // image-rendering, of a picture whose pixels stay squares
    internal bool linear = false;               // color-interpolation="linearRGB", of a gradient or a mask
    internal float fontSize = 16f;              // In the user space; medium, as a browser has it
    internal int fontWeight = 400;              // normal 400, bold 700
    // The size and the weight of the parent, which em, %, bolder and lighter are
    // relative to, whatever the element gave before them.
    internal float parentFontSize = 16f;
    internal int parentFontWeight = 400;
    internal bool italic = false;               // A font-style of italic or oblique
    internal int fontFamily = BundledFonts.SANS;    // The family of the bundled fonts its names stand for
    internal double letterSpacing = 0.0;
    internal double wordSpacing = 0.0;
    internal bool keepsSpaces = false;          // xml:space="preserve", or a white-space of pre
    internal double shift = 0.0;                // The baseline-shifts of a tspan and of those around it, upwards
    internal double ownShift = 0.0;
    internal int decoration = 0;                // The text-decoration of the element itself, not inherited
    // The text-decorations of the element and those around it, or null; never changed in place
    internal List<SVGTextLine> lines = null;
    internal int textAnchor = 0;                // 0 start, 1 middle, 2 end
    internal int baseline = 0;                  // dominant-baseline: SVGText.BASELINE_MIDDLE and the like
    internal String markerStart = null;         // The ids of the markers, inherited
    internal String markerMid = null;
    internal String markerEnd = null;
    internal String clipPath = null;            // The id of the clip path of the element itself, not inherited
    internal String mask = null;                // The id of its mask, not inherited
    internal String filter = null;              // Its filter, as written, not inherited; null for none
    internal String blend = null;               // mix-blend-mode, of the element itself, not inherited
    internal String isolation = null;           // isolation, not inherited
    internal bool maskAlpha = false;            // mask-type="alpha", of a mask element, not inherited
    internal double[] transform = IDENTITY;     // Of the element itself, not inherited
    internal String origin = null;              // transform-origin, as written, not inherited
    internal bool originInBox = false;          // Which is in the bounding box of the shape
    internal String maskMode = null;            // The first one, not inherited
    internal int background = 0;                // Of the svg element of the file
    internal float backgroundAlpha = 0f;
    internal SVGVariables variables = null;     // The variables of CSS it has or inherits
    internal String overflow = null;            // The overflow of the element, not inherited unless it says inherit
    internal List<SVGPath> clips = null;        // The clip paths of the element and of its ancestors
    // The children of the switches it is in, and its tests of systemLanguage; never changed in place
    internal List<SVGImage.Choice> choices = null;
    internal Dictionary<String, int> paints = null;     // The colors of the gradients, by id, shared by every state
    // The gradients, by id, shared by every state, and those the fill and the
    // stroke are, or null
    internal Dictionary<String, SVGGradient> gradients = null;
    internal SVGGradient fillGradient = null;
    internal SVGGradient strokeGradient = null;
    // The same of the patterns; the paint is the color after the url, if any
    internal Dictionary<String, SVGPattern> patterns = null;
    internal SVGPattern fillPattern = null;
    internal SVGPattern strokePattern = null;

    // The state of the svg element before its attributes: an SVG fills black,
    // strokes nothing, and a stroke is one unit wide.
    internal SVGState() {
    }

    // Returns a copy of this state, for a child element to change.
    internal SVGState Copy() {
        return (SVGState) MemberwiseClone();
    }

    // The colors of the names of CSS, lower case, and none.
    private static readonly Dictionary<String, int> COLORS = NewColorMap();

    private static Dictionary<String, int> NewColorMap() {
        Dictionary<String, int> colors = new Dictionary<String, int>();
        foreach (FieldInfo field in typeof(Color).GetFields(BindingFlags.Public | BindingFlags.Static)) {
            if (field.IsLiteral && field.FieldType == typeof(int)) {
                colors[field.Name.ToLowerInvariant()] = (int) field.GetRawConstantValue();
            }
        }
        colors["none"] = Color.transparent;
        return colors;
    }

    // Sets a property of the state, of a presentation attribute, a rule or a
    // style attribute. Properties that PDFjet does not draw, and values it
    // cannot read, are left as they are inherited.
    internal void SetProperty(String name, String value) {
        value = value.Trim();
        if (SVGStyleSheet.IsTooLong(value)) {
            return;
        }
        if (name.Equals("overflow")) {      // Read by ElementState, inherit too
            overflow = ToLower(value);
            return;
        }
        // Read by ElementState, inherit too, and a value that is none is left out
        if (name.Equals("mix-blend-mode")) {
            value = ToLower(value);
            if (SVGBlend.MODES.ContainsKey(value) || value.Equals("inherit")) {
                blend = value;
            }
            return;
        }
        if (name.Equals("isolation")) {
            isolation = ToLower(value);
            return;
        }
        if (value.Equals("inherit")) {
            // The parent's value, not one the element gave before: <text
            // font-size="40" style="font-size:inherit"> in a group of 16 drew
            // at 40. The other properties keep what they are.
            if (name.Equals("font-size")) {
                fontSize = parentFontSize;
            } else if (name.Equals("font-weight")) {
                fontWeight = parentFontWeight;
            }
            return;
        }
        switch (name) {
            case "fill":
            case "stroke":
                if (value.Equals("context-fill") || value.Equals("context-stroke")) {
                    TakePaint(name.Equals("stroke"), value.Equals("context-stroke"));
                    return;
                }
                int paint;
                float paintAlpha;
                bool current;
                if (!ParsePaint(paints, value, out paint, out paintAlpha, out current)) {
                    return;
                }
                SVGGradient gradient = null;
                SVGPattern pattern = null;
                if (IsURL(value)) {
                    String id = UrlId(value);
                    if (id != null && gradients != null) {
                        gradients.TryGetValue(id, out gradient);
                    }
                    if (id != null && patterns != null) {
                        patterns.TryGetValue(id, out pattern);
                    }
                }
                if (name.Equals("fill")) {
                    fillContext = null;
                    fill = paint;
                    fillAlpha = paintAlpha;
                    fillCurrent = current;
                    fillGradient = gradient;
                    fillPattern = pattern;
                } else {
                    strokeContext = null;
                    stroke = paint;
                    strokeAlpha = paintAlpha;
                    strokeCurrent = current;
                    strokeGradient = gradient;
                    strokePattern = pattern;
                }
                break;
            case "color":
                int c;
                float cAlpha;
                if (ParseColor(value, out c, out cAlpha)) {
                    color = c;
                    colorAlpha = cAlpha;
                }
                break;
            case "stroke-width":
                double width;
                if (Length(value, Diagonal(), out width) && width >= 0.0) {
                    strokeWidth = (float) width;
                }
                break;
            case "fill-rule":
                if (value.Equals("evenodd")) {
                    evenOdd = true;
                } else if (value.Equals("nonzero")) {
                    evenOdd = false;
                }
                break;
            case "clip-rule":
                if (value.Equals("evenodd")) {
                    clipEvenOdd = true;
                } else if (value.Equals("nonzero")) {
                    clipEvenOdd = false;
                }
                break;
            case "stroke-linecap":
                if (value.Equals("butt")) {
                    lineCap = CapStyle.BUTT;
                } else if (value.Equals("round")) {
                    lineCap = CapStyle.ROUND;
                } else if (value.Equals("square")) {
                    lineCap = CapStyle.PROJECTING_SQUARE;
                }
                break;
            case "stroke-linejoin":
                if (value.Equals("miter") || value.Equals("miter-clip") || value.Equals("arcs")) {
                    lineJoin = JoinStyle.MITER;
                } else if (value.Equals("round")) {
                    lineJoin = JoinStyle.ROUND;
                } else if (value.Equals("bevel")) {
                    lineJoin = JoinStyle.BEVEL;
                }
                break;
            case "opacity":
            case "fill-opacity":
            case "stroke-opacity":
                float alpha;
                if (!ParseOpacity(value, out alpha)) {
                    return;
                }
                if (name.Equals("opacity")) {
                    ownOpacity = alpha;
                } else if (name.Equals("fill-opacity")) {
                    fillOpacity = alpha;
                } else {
                    strokeOpacity = alpha;
                }
                break;
            case "display":
                undisplayed = value.Equals("none");
                break;
            case "stroke-miterlimit":
                // Below 1 is an error in SVG, and a PDF has to be able to hold it
                double limit;
                if (ParseNumber(value, true, out limit) && limit >= 1.0 && FastFloat.IsWritable((float) limit)) {
                    miterLimit = (float) limit;
                }
                break;
            case "visibility":
                if (value.Equals("hidden") || value.Equals("collapse")) {
                    invisible = true;
                } else if (value.Equals("visible")) {
                    invisible = false;
                }
                break;
            case "stroke-dasharray":
                dashArray = ParseDashArray(value);
                break;
            case "stroke-dashoffset":
                double offset;
                if (Length(value, Diagonal(), out offset)) {
                    dashOffset = (float) offset;
                }
                break;
            case "paint-order":
                List<String> order = Fields(value);
                for (int i = 0; i < order.Count; i++) {
                    String one = order[i];
                    if ((!one.Equals("fill") && !one.Equals("stroke") && !one.Equals("markers")
                            && (!one.Equals("normal") || order.Count > 1)) || order.IndexOf(one) < i) {
                        return;     // An error
                    }
                }
                // Those that are not named come after the others, in the usual order
                order.Remove("normal");
                foreach (String one in new String[] {"fill", "stroke", "markers"}) {
                    if (!order.Contains(one)) {
                        order.Add(one);
                    }
                }
                strokeFirst = order.IndexOf("stroke") < order.IndexOf("fill");
                markersAt = 2 - order.IndexOf("markers");
                break;
            case "image-rendering":
                pixelated = value.Equals("pixelated") || value.Equals("crisp-edges") || value.Equals("optimizeSpeed");
                break;
            case "color-interpolation":
                linear = value.Equals("linearRGB");
                break;
            case "background":
            case "background-color":
                int back;
                float backAlpha;
                if (ParseColor(value, out back, out backAlpha)) {
                    background = back;
                    backgroundAlpha = backAlpha;
                }
                break;
            case "mask-mode":
                String[] modes = value.Split(',');
                for (int i = 0; i < modes.Length; i++) {
                    modes[i] = Trim(modes[i]);
                    if (!modes[i].Equals("alpha") && !modes[i].Equals("luminance")
                            && !modes[i].Equals("match-source")) {
                        return;
                    }
                }
                maskMode = modes[0];
                break;
            case "font-size":
                float size;
                if (ParseFontSize(value, parentFontSize, out size)) {
                    fontSize = size;
                }
                break;
            case "font-weight":
                int weight;
                if (ParseFontWeight(value, parentFontWeight, out weight)) {
                    fontWeight = weight;
                }
                break;
            case "font-style":
                if (value.Equals("italic") || value.StartsWith("oblique", StringComparison.Ordinal)) {
                    italic = true;
                } else if (value.Equals("normal")) {
                    italic = false;
                }
                break;
            case "font-family":
                fontFamily = BundledFonts.FamilyOf(value);
                break;
            case "font":
                SetFont(value);
                break;
            case "text-anchor":
                if (value.Equals("start")) {
                    textAnchor = 0;
                } else if (value.Equals("middle")) {
                    textAnchor = 1;
                } else if (value.Equals("end")) {
                    textAnchor = 2;
                }
                break;
            case "letter-spacing":
            case "word-spacing":
                double spacing;
                if (!Length(value, fontSize, out spacing)) {
                    if (!value.Equals("normal")) {
                        return;
                    }
                    spacing = 0.0;
                }
                if (name.Equals("letter-spacing")) {
                    letterSpacing = spacing;
                } else {
                    wordSpacing = spacing;
                }
                break;
            case "xml:space":
                keepsSpaces = value.Equals("preserve");
                break;
            case "white-space":
                switch (value) {
                    case "pre":
                    case "pre-wrap":
                    case "break-spaces":
                    case "preserve":
                        keepsSpaces = true;
                        break;
                    case "normal":
                    case "nowrap":
                    case "pre-line":
                    case "collapse":
                        keepsSpaces = false;
                        break;
                }
                break;
            case "baseline-shift":
                double by;
                if (value.Equals("baseline")) {
                    ownShift = 0.0;
                } else if (value.Equals("sub")) {
                    ownShift = -0.2*parentFontSize;
                } else if (value.Equals("super")) {
                    ownShift = 0.33*parentFontSize;
                } else if (Length(value, fontSize, out by)) {
                    ownShift = by;
                }
                break;
            case "text-decoration":
            case "text-decoration-line":
                decoration = 0;
                foreach (String field in Fields(value)) {
                    if (field.Equals("underline")) {
                        decoration |= SVGText.UNDERLINE;
                    } else if (field.Equals("overline")) {
                        decoration |= SVGText.OVERLINE;
                    } else if (field.Equals("line-through")) {
                        decoration |= SVGText.LINE_THROUGH;
                    }
                }
                break;
            case "dominant-baseline":
            case "alignment-baseline":
                switch (value) {
                    case "middle":
                        baseline = SVGText.BASELINE_MIDDLE;
                        break;
                    case "central":
                        baseline = SVGText.BASELINE_CENTRAL;
                        break;
                    case "hanging":
                        baseline = SVGText.BASELINE_HANGING;
                        break;
                    case "auto":
                    case "alphabetic":
                    case "baseline":
                        baseline = SVGText.BASELINE_ALPHABETIC;
                        break;
                    case "ideographic":
                    case "text-after-edge":
                    case "after-edge":
                    case "text-bottom":
                        baseline = SVGText.BASELINE_BOTTOM;
                        break;
                    case "text-before-edge":
                    case "before-edge":
                    case "text-top":
                        baseline = SVGText.BASELINE_TOP;
                        break;
                    case "mathematical":
                        baseline = SVGText.BASELINE_MATHEMATICAL;
                        break;
                }
                break;
            case "marker-start":
                markerStart = UrlId(value);
                break;
            case "marker-mid":
                markerMid = UrlId(value);
                break;
            case "marker-end":
                markerEnd = UrlId(value);
                break;
            case "marker":
                markerStart = UrlId(value);
                markerMid = markerStart;
                markerEnd = markerStart;
                break;
            case "clip-path":
                clipPath = UrlId(value);
                break;
            case "mask":
                mask = UrlId(value);
                break;
            case "filter":
                filter = (value.Length == 0 || value.Equals("none")) ? null : value;
                break;
            case "transform":
                // One it cannot read is none
                double[] matrixOf = ParseTransform(value, viewport);
                if (matrixOf != null) {
                    transform = matrixOf;
                } else if (value.Equals("none")) {
                    transform = IDENTITY;
                }
                break;
            case "vector-effect":
                nonScaling = value.Equals("non-scaling-stroke");
                break;
            case "transform-origin":
                origin = value;
                break;
            case "transform-box":
                originInBox = value.Equals("fill-box");
                break;
            case "mask-type":
                maskAlpha = value.Equals("alpha");
                break;
        }
    }

    // Makes the fill or the stroke that of the path that has the marker the
    // element is in, or none.
    private void TakePaint(bool ofStroke, bool fromStroke) {
        int paint = Color.transparent;
        float alpha = 1f;
        SVGGradient gradient = null;
        SVGPattern pattern = null;
        SVGState from = null;
        SVGContext box = context;   // The gradient or the pattern is in the bounding box of the same element
        if (context != null) {
            from = context.state;
            if (fromStroke && from.strokeContext != null) {
                box = from.strokeContext;
            } else if (!fromStroke && from.fillContext != null) {
                box = from.fillContext;
            }
        }
        if (from != null && (fromStroke ? from.strokeCurrent : from.fillCurrent)) {
            paint = from.color;
            alpha = from.colorAlpha;
        } else if (from != null && fromStroke) {
            paint = from.stroke;
            alpha = from.strokeAlpha;
            gradient = from.strokeGradient;
            pattern = from.strokePattern;
        } else if (from != null) {
            paint = from.fill;
            alpha = from.fillAlpha;
            gradient = from.fillGradient;
            pattern = from.fillPattern;
        }
        if (ofStroke) {
            stroke = paint;
            strokeAlpha = alpha;
            strokeGradient = gradient;
            strokePattern = pattern;
            strokeCurrent = false;
            strokeContext = box;
        } else {
            fill = paint;
            fillAlpha = alpha;
            fillGradient = gradient;
            fillPattern = pattern;
            fillCurrent = false;
            fillContext = box;
        }
    }

    // Makes the property what it is in the other state, and returns false for
    // one that is not inherited, or not one of a state.
    internal bool CopyProperty(SVGState from, String name) {
        switch (name) {
            case "fill":
                fill = from.fill;
                fillAlpha = from.fillAlpha;
                fillCurrent = from.fillCurrent;
                fillGradient = from.fillGradient;
                fillPattern = from.fillPattern;
                fillContext = from.fillContext;
                return true;
            case "stroke":
                stroke = from.stroke;
                strokeAlpha = from.strokeAlpha;
                strokeCurrent = from.strokeCurrent;
                strokeGradient = from.strokeGradient;
                strokePattern = from.strokePattern;
                strokeContext = from.strokeContext;
                return true;
            case "color":
                color = from.color;
                colorAlpha = from.colorAlpha;
                return true;
            case "stroke-width":
                strokeWidth = from.strokeWidth;
                return true;
            case "fill-rule":
                evenOdd = from.evenOdd;
                return true;
            case "clip-rule":
                clipEvenOdd = from.clipEvenOdd;
                return true;
            case "stroke-linecap":
                lineCap = from.lineCap;
                return true;
            case "stroke-linejoin":
                lineJoin = from.lineJoin;
                return true;
            case "baseline-shift":
                ownShift = from.ownShift;
                return true;
            case "image-rendering":
                pixelated = from.pixelated;
                return true;
            case "color-interpolation":
                linear = from.linear;
                return true;
            case "paint-order":
                strokeFirst = from.strokeFirst;
                markersAt = from.markersAt;
                return true;
            case "stroke-miterlimit":
                miterLimit = from.miterLimit;
                return true;
            case "fill-opacity":
                fillOpacity = from.fillOpacity;
                return true;
            case "stroke-opacity":
                strokeOpacity = from.strokeOpacity;
                return true;
            case "visibility":
                invisible = from.invisible;
                return true;
            case "stroke-dasharray":
                dashArray = from.dashArray;
                return true;
            case "stroke-dashoffset":
                dashOffset = from.dashOffset;
                return true;
            case "font-size":
                fontSize = from.fontSize;
                return true;
            case "font-weight":
                fontWeight = from.fontWeight;
                return true;
            case "font-style":
                italic = from.italic;
                return true;
            case "font-family":
                fontFamily = from.fontFamily;
                return true;
            case "text-anchor":
                textAnchor = from.textAnchor;
                return true;
            case "letter-spacing":
                letterSpacing = from.letterSpacing;
                return true;
            case "word-spacing":
                wordSpacing = from.wordSpacing;
                return true;
            case "marker-start":
                markerStart = from.markerStart;
                return true;
            case "marker-mid":
                markerMid = from.markerMid;
                return true;
            case "marker-end":
                markerEnd = from.markerEnd;
                return true;
            case "opacity":
                ownOpacity = from.ownOpacity;
                return true;
            default:
                return false;
        }
    }

    // Makes the dashes those of a path whose length is the pathLength it is
    // given.
    internal void FitDashes(List<PathOp> operations, String pathLength) {
        float given;
        bool ok = ParseLength(pathLength, out given);
        if (ok && given == 0f) {
            dashArray = null;   // The dashes are without end
            return;
        }
        SVGCurve curve = SVGCurve.Of(operations);
        if (!ok || !(given > 0f) || curve == null) {
            return;
        }
        float scale = (float) (curve.length / (double) given);
        float[] dashes = new float[dashArray.Length];
        for (int i = 0; i < dashes.Length; i++) {
            dashes[i] = dashArray[i]*scale;
        }
        dashArray = dashes;
        dashOffset = dashOffset*scale;
    }

    // Returns true when the value starts as url(#id) does.
    internal static bool IsURL(String value) {
        return value.Length > 4 && String.Compare(value, 0, "url(", 0, 4, StringComparison.OrdinalIgnoreCase) == 0;
    }

    // Returns the id of a reference, url(#id), with or without quotes, and
    // null for none or for a value of another kind.
    internal static String UrlId(String value) {
        value = Trim(value);
        if (!IsURL(value)) {
            return null;
        }
        int end = value.IndexOf(')');
        if (end < 0) {
            return null;
        }
        String id = Trim(value.Substring(4, end - 4));
        if (id.Length >= 2 && (id[0] == '"' || id[0] == '\'') && id[id.Length - 1] == id[0]) {
            id = Trim(id.Substring(1, id.Length - 2));
        }
        if (id.Length < 2 || id[0] != '#') {
            return null;
        }
        return id.Substring(1);
    }

    // Reads a stroke-dasharray: the lengths of the dashes and the gaps, as
    // many again when they are an odd number. It returns null, a solid line,
    // for none, for a length below zero or one it cannot read, and for
    // lengths that are all zero.
    private float[] ParseDashArray(String value) {
        if (value.Equals("none")) {
            return null;
        }
        List<float> lengths = new List<float>();
        foreach (String field in Fields(value.Replace(',', ' '))) {
            double length;
            if (!Length(field, Diagonal(), out length) || length < 0.0) {
                return null;
            }
            lengths.Add((float) length);
        }
        float sum = 0f;
        foreach (float length in lengths) {
            sum += length;
        }
        if (lengths.Count == 0 || sum == 0f) {
            return null;
        }
        int count = lengths.Count;
        float[] dashes = new float[(count % 2 == 0) ? count : 2*count];
        for (int i = 0; i < dashes.Length; i++) {
            dashes[i] = lengths[i % count];
        }
        return dashes;
    }

    // The font sizes of the keywords, as a browser has them.
    private static readonly String[] SIZE_NAMES = {
        "xx-small", "x-small", "small", "medium", "large", "x-large", "xx-large",
        "xxx-large"};
    private static readonly float[] SIZES = {9f, 10f, 13f, 16f, 18f, 24f, 32f, 48f};

    // Reads a font-size: a length, a number of em or a percentage of the
    // font size of the parent, or a keyword. It returns false for a size it
    // cannot read or one below zero.
    internal static bool ParseFontSize(String value, float parentSize, out float size) {
        for (int i = 0; i < SIZE_NAMES.Length; i++) {
            if (value.Equals(SIZE_NAMES[i])) {
                size = SIZES[i];
                return true;
            }
        }
        if (value.Equals("larger")) {
            size = parentSize*1.2f;
            return true;
        } else if (value.Equals("smaller")) {
            size = parentSize/1.2f;
            return true;
        }
        bool ok;
        if (value.EndsWith("rem", StringComparison.Ordinal)) {
            ok = ParseFactor(value.Substring(0, value.Length - 3), out size);
            size = size*16f;
        } else if (value.EndsWith("ex", StringComparison.Ordinal)) {
            ok = ParseFactor(value.Substring(0, value.Length - 2), out size);
            size = size*parentSize/2f;
        } else if (value.EndsWith("em", StringComparison.Ordinal)) {
            ok = ParseFactor(value.Substring(0, value.Length - 2), out size);
            size = size*parentSize;
        } else if (value.EndsWith("%", StringComparison.Ordinal)) {
            ok = ParseFactor(value.Substring(0, value.Length - 1), out size);
            size = size*parentSize/100f;
        } else {
            ok = ParseLength(value, out size);
        }
        return ok && size >= 0f && !float.IsNaN(size) && !float.IsInfinity(size);
    }

    // Reads a number, or returns false.
    private static bool ParseFactor(String text, out float factor) {
        double number;
        bool ok = ParseNumber(Trim(text), true, out number);
        factor = ok ? (float) number : 0f;
        return ok;
    }

    // Reads a font-weight, from 1 to 1000: normal is 400 and bold 700, and
    // bolder and lighter are those of CSS, from the weight of the parent. It
    // returns false for a weight it cannot read.
    internal static bool ParseFontWeight(String value, int parentWeight, out int weight) {
        weight = 0;
        if (value.Equals("normal")) {
            weight = 400;
            return true;
        } else if (value.Equals("bold")) {
            weight = 700;
            return true;
        } else if (value.Equals("bolder")) {
            weight = (parentWeight < 350) ? 400 : (parentWeight < 550) ? 700 : 900;
            return true;
        } else if (value.Equals("lighter")) {
            weight = (parentWeight < 550) ? 100 : (parentWeight < 750) ? 400 : 700;
            return true;
        }
        float number;
        if (!ParseFactor(value, out number) || !(number >= 1f && number <= 1000f)) {
            return false;
        }
        // Rounded half up, as Java's Math.round
        weight = (int) Math.Floor((double) number + 0.5);
        return true;
    }

    // Sets the size, the weight, the style and the family of the font
    // shorthand, such as "bold 10px sans-serif": the words before the size,
    // then the size, which may have a line height after a slash, then the
    // family. A shorthand without a weight is normal.
    private void SetFont(String value) {
        int weight = 400;
        bool isItalic = false;
        List<String> fields = Fields(value);
        for (int i = 0; i < fields.Count; i++) {
            String field = fields[i];
            int slash = field.IndexOf('/');
            String size = (slash < 0) ? field : field.Substring(0, slash);
            // A size has a unit or is a keyword; a number alone is a weight.
            if (size.Length > 0 && (size[size.Length - 1] < '0' || size[size.Length - 1] > '9')) {
                float newSize;
                if (ParseFontSize(size, parentFontSize, out newSize)) {
                    fontSize = newSize;
                    fontWeight = weight;
                    italic = isItalic;
                    // The family after the size, and a line height after a
                    // slash written apart from it
                    int from = i + 1;
                    if (slash < 0 && from < fields.Count && fields[from].StartsWith("/", StringComparison.Ordinal)) {
                        from += fields[from].Equals("/") ? 2 : 1;
                    }
                    StringBuilder family = new StringBuilder();
                    for (int j = from; j < fields.Count; j++) {
                        family.Append(j > from ? " " : "").Append(fields[j]);
                    }
                    fontFamily = BundledFonts.FamilyOf(family.ToString());
                    return;
                }
            }
            if (field.Equals("italic") || field.Equals("oblique")) {
                isItalic = true;
                continue;
            }
            int w;
            if (ParseFontWeight(field, parentFontWeight, out w)) {
                weight = w;
            }
        }
    }

    // Returns the text in lower case, a code point at a time, whatever the
    // culture, as the Java port's Character.toLowerCase and the Go port's
    // strings.ToLower do: İ is i, its simple lower case, which .NET's
    // invariant culture leaves as it is.
    internal static String ToLower(String text) {
        int same = 0;   // The characters that are in lower case already
        while (same < text.Length && text[same] < 0x80 && !(text[same] >= 'A' && text[same] <= 'Z')) {
            same++;
        }
        if (same == text.Length) {
            return text;
        }
        StringBuilder buf = new StringBuilder(text.Length);
        for (int i = 0; i < text.Length; i++) {
            char ch = text[i];
            if (char.IsHighSurrogate(ch) && i + 1 < text.Length && char.IsLowSurrogate(text[i + 1])) {
                buf.Append(text.Substring(i, 2).ToLowerInvariant());
                i++;
            } else {
                buf.Append((ch == '\u0130') ? 'i' : char.ToLowerInvariant(ch));
            }
        }
        return buf.ToString();
    }

    // Reads the value of a fill or a stroke: none, currentColor, a color, or a
    // url of a gradient, whose color in the paints is the mean of its stops. A
    // url of anything else, a pattern, which SetProperty finds, or an element
    // that is not there, is the color after it, which SVG draws when it cannot
    // draw the url, or none, as a browser draws it. Returns false for a value
    // that leaves the paint as it is inherited. none and currentColor are
    // keywords of CSS, in any case.
    private static bool ParsePaint(Dictionary<String, int> paints, String value,
            out int paint, out float alpha, out bool current) {
        paint = 0;
        alpha = 1f;
        current = false;
        if (IsURL(value)) {
            int end = value.IndexOf(')');
            if (end < 0) {
                return false;
            }
            String id = UrlId(value.Substring(0, end + 1));
            if (id != null && paints != null && paints.TryGetValue(id, out paint)) {
                return true;
            }
            paint = 0;
            value = Trim(value.Substring(end + 1));
            if (value.Equals("")) {
                value = "none";
            }
        }
        String keyword = ToLower(value);
        if (keyword.Equals("none")) {
            paint = Color.transparent;
            return true;
        }
        if (keyword.Equals("currentcolor")) {
            current = true;
            return true;
        }
        return ParseColor(value, out paint, out alpha);
    }

    // Reports whether what the element draws outside its viewport is cut off:
    // hidden and scroll are, as a page has no scrolling.
    internal bool ClipsOverflow() {
        return overflow != "visible" && overflow != "auto";
    }

    // The alpha the fill is drawn with: its opacities and the alpha of its
    // color.
    internal float DrawnFillAlpha() {
        return fillOpacity * opacity * (fillCurrent ? colorAlpha : fillAlpha);
    }

    // The alpha the stroke is drawn with.
    internal float DrawnStrokeAlpha() {
        return strokeOpacity * opacity * (strokeCurrent ? colorAlpha : strokeAlpha);
    }

    // Reads a color and its alpha: #rgb, #rgba, #rrggbb, #rrggbbaa, rgb() of
    // three numbers or percentages, hsl(), with an alpha after them in either,
    // or a name. Returns false for a color it does not know.
    internal static bool ParseColor(String value, out int color, out float alpha) {
        color = 0;
        alpha = 1f;
        if (value.StartsWith("#", StringComparison.Ordinal)) {
            // The digits are counted and read in the bytes of UTF-8, one char
            // for each byte, as the Go port reads them.
            String hex = Encoding.Latin1.GetString(Encoding.UTF8.GetBytes(value.Substring(1)));
            if (hex.Length == 3 || hex.Length == 4) {
                StringBuilder doubled = new StringBuilder();
                foreach (char digit in hex) {
                    doubled.Append(digit).Append(digit);
                }
                hex = doubled.ToString();
            }
            if (hex.Length != 6 && hex.Length != 8) {
                return false;
            }
            int a = 255;
            if (!ParseHex(hex.Substring(0, 6), out color)
                    || (hex.Length == 8 && !ParseHex(hex.Substring(6), out a))) {
                color = 0;
                return false;
            }
            alpha = ((float) Math.Max(a, 0))/255f;
            return true;
        }
        // İ is i, its simple lower case, as in the other ports: .NET's
        // invariant culture left it as it was (review of 17 October 2026)
        String lower = value.Replace('\u0130', 'i').ToLowerInvariant();
        bool hsl = lower.StartsWith("hsl(", StringComparison.Ordinal) || lower.StartsWith("hsla(",
                StringComparison.Ordinal);
        if (hsl || lower.StartsWith("rgb(", StringComparison.Ordinal) || lower.StartsWith("rgba(",
                StringComparison.Ordinal)) {
            int open = lower.IndexOf('(');
            int end = lower.IndexOf(')');
            if (end < open) {
                return false;
            }
            String[] parts = lower.Substring(open + 1, end - (open + 1)).Split(
                    new char[] {',', '/', ' ', '\t', '\n', '\r'}, StringSplitOptions.RemoveEmptyEntries);
            if (parts.Length < 3) {
                return false;
            }
            float opacity;
            if (parts.Length > 3 && ParseOpacity(parts[3], out opacity)) {
                alpha = opacity;
            }
            if (hsl) {
                return ParseHSL(parts, out color);
            }
            int rgb = 0;
            int percents = 0;   // Of the three
            for (int i = 0; i < 3; i++) {
                String part = parts[i];
                double scale = 1.0;
                if (part.EndsWith("%", StringComparison.Ordinal)) {
                    part = part.Substring(0, part.Length - 1);
                    scale = 2.55;
                    percents++;
                }
                double number;
                if (!ParseDouble(part, out number) || double.IsNaN(number) || double.IsInfinity(number)) {
                    return false;
                }
                double channel = Math.Round(number*scale, MidpointRounding.AwayFromZero);
                rgb = rgb << 8 | (int) Math.Max(0.0, Math.Min(255.0, channel));
            }
            if (percents != 0 && percents != 3) {
                return false;   // Numbers and percentages
            }
            color = rgb;
            return true;
        }
        return COLORS.TryGetValue(lower, out color);
    }

    // Returns the color of the hue, the saturation and the lightness of
    // hsl(), by the formula of CSS Color 4, or false for one it cannot read.
    private static bool ParseHSL(String[] parts, out int color) {
        color = 0;
        double hue;
        double saturation;
        double lightness;
        if (!ParseHue(parts[0], out hue) || !ParsePercentage(parts[1], out saturation)
                || !ParsePercentage(parts[2], out lightness)) {
            return false;
        }
        double a = saturation*Math.Min(lightness, 1.0 - lightness);
        foreach (double n in new double[] {0.0, 8.0, 4.0}) {
            double k = (n + hue/30.0) % 12.0;
            double channel = lightness - a*Math.Max(-1.0, Math.Min(Math.Min(k - 3.0, 9.0 - k), 1.0));
            color = color << 8
                    | (int) Math.Max(0.0, Math.Min(255.0, Math.Round(channel*255.0, MidpointRounding.AwayFromZero)));
        }
        return true;
    }

    // Reads a hue, in degrees unless it has a unit, and returns it from 0 to
    // 360, or false for one it cannot read.
    private static bool ParseHue(String text, out double hue) {
        if (!ParseAngle(text, out hue)) {
            return false;
        }
        hue = hue % 360.0;
        if (hue < 0.0) {
            hue += 360.0;
        }
        return true;
    }

    // Reads an angle, in degrees unless it has a unit, and returns it in
    // degrees, or false for one it cannot read.
    internal static bool ParseAngle(String text, out double angle) {
        angle = 0.0;
        double scale = 1.0;
        if (text.EndsWith("deg", StringComparison.Ordinal)) {
            text = text.Substring(0, text.Length - 3);
        } else if (text.EndsWith("grad", StringComparison.Ordinal)) {
            text = text.Substring(0, text.Length - 4);
            scale = 0.9;
        } else if (text.EndsWith("rad", StringComparison.Ordinal)) {
            text = text.Substring(0, text.Length - 3);
            scale = 57.29577951308232;
        } else if (text.EndsWith("turn", StringComparison.Ordinal)) {
            text = text.Substring(0, text.Length - 4);
            scale = 360.0;
        }
        double number;
        if (!ParseNumber(text, false, out number) || double.IsNaN(number*scale) || double.IsInfinity(number*scale)) {
            return false;   // Or too large for its unit
        }
        angle = number*scale;
        return true;
    }

    // Reads a saturation or a lightness, with or without its percent sign,
    // and returns it between 0 and 1, or false for one it cannot read.
    private static bool ParsePercentage(String text, out double value) {
        value = 0.0;
        double number;
        if (text.EndsWith("%", StringComparison.Ordinal)) {
            text = text.Substring(0, text.Length - 1);
        }
        if (!ParseDouble(text, out number) || double.IsNaN(number) || double.IsInfinity(number)) {
            return false;
        }
        value = Math.Max(0.0, Math.Min(1.0, number/100.0));
        return true;
    }

    // Reads hexadecimal digits; a sign is read as the sign of the number, as
    // in the Go port.
    private static bool ParseHex(String hex, out int number) {
        number = 0;
        for (int i = (hex[0] == '+' || hex[0] == '-') ? 1 : 0; i < hex.Length; i++) {
            int digit = Decompressor.HexValue(hex[i]);
            if (digit < 0) {
                return false;
            }
            number = number*16 + digit;
        }
        if (hex[0] == '-') {
            number = -number;
        }
        return true;
    }

    // Reads an opacity, a number or a percentage, and returns it between 0 and 1.
    internal static bool ParseOpacity(String value, out float alpha) {
        alpha = 0f;
        double scale = 1.0;
        if (value.EndsWith("%", StringComparison.Ordinal)) {
            value = value.Substring(0, value.Length - 1);
            scale = 0.01;
        }
        double number;
        if (!ParseDouble(value.Trim(), out number) || double.IsNaN(number)) {
            return false;
        }
        alpha = (float) Math.Max(0.0, Math.Min(1.0, number*scale));
        return true;
    }

    // Reads a number as the Go port reads one: digits with a sign, a point and
    // an exponent, and no white space, or inf, infinity or nan, whatever their
    // case, which the callers turn down where they need a finite number. A
    // number too large for a double is not read.
    internal static bool ParseDouble(String text, out double number) {
        if (ParseSpecial(text, out number)) {
            return true;
        }
        if (!double.TryParse(text, NumberStyles.AllowLeadingSign | NumberStyles.AllowDecimalPoint |
                NumberStyles.AllowExponent, CultureInfo.InvariantCulture, out number)) {
            return false;
        }
        return !double.IsInfinity(number) && !double.IsNaN(number);
    }

    // The same for a float: a number too large for a float is not read.
    internal static bool ParseFloat(String text, out float number) {
        double special;
        if (ParseSpecial(text, out special)) {
            number = (float) special;
            return true;
        }
        if (!float.TryParse(text, NumberStyles.AllowLeadingSign | NumberStyles.AllowDecimalPoint |
                NumberStyles.AllowExponent, CultureInfo.InvariantCulture, out number)) {
            return false;
        }
        return !float.IsInfinity(number) && !float.IsNaN(number);
    }

    // Reads inf or infinity with or without a sign, and nan, whatever the case
    // of their ASCII letters.
    private static bool ParseSpecial(String text, out double number) {
        number = 0.0;
        StringBuilder buf = new StringBuilder(text.Length);
        foreach (char ch in text) {
            buf.Append((ch >= 'A' && ch <= 'Z') ? (char) (ch + 32) : ch);
        }
        String lower = buf.ToString();
        double sign = 1.0;
        String rest = lower;
        if (rest.StartsWith("+", StringComparison.Ordinal) || rest.StartsWith("-", StringComparison.Ordinal)) {
            sign = rest.StartsWith("-", StringComparison.Ordinal) ? -1.0 : 1.0;
            rest = rest.Substring(1);
        }
        if (rest.Equals("inf") || rest.Equals("infinity")) {
            number = sign*double.PositiveInfinity;
            return true;
        }
        if (lower.Equals("nan")) {
            number = double.NaN;
            return true;
        }
        return false;
    }

    // The units of a length in an SVG file, in its user units, pixels, of which
    // an inch has 96.
    private static readonly String[] USER_UNITS = {"px", "pt", "pc", "in", "mm", "cm", "Q"};
    private static readonly float[] USER_SIZES = {
        1f, (float) (96.0/72.0), 16f, 96f, (float) (96.0/25.4), (float) (96.0/2.54), (float) (96.0/101.6)};

    // The units of the width and the height of the svg element, in points. A
    // number without a unit is in the user unit of the file, which PDFjet draws
    // as a point, and so is a number in px.
    internal static readonly String[] UNITS = {"px", "pt", "pc", "in", "mm", "cm"};
    internal static readonly float[] POINTS = {1f, 1f, 12f, 72f, (float) (72.0/25.4), (float) (72.0/2.54)};

    // Returns the number of the length, its unit taken off, and the size of its
    // unit, 1 for a length without one.
    internal static String UnitOf(String value, String[] units, float[] sizes, out float size) {
        value = Trim(value);
        for (int i = 0; i < units.Length; i++) {
            if (value.EndsWith(units[i], StringComparison.Ordinal)) {
                size = sizes[i];
                return Trim(value.Substring(0, value.Length - units[i].Length));
            }
        }
        size = 1f;
        return value;
    }

    // Reads a length in user units, with or without a unit, of which an inch
    // has 96; an empty value is 0, as an omitted attribute.
    internal static bool ParseLength(String value, out float length) {
        length = 0f;
        float scale;
        String text = UnitOf(value, USER_UNITS, USER_SIZES, out scale);
        double number = 0.0;
        if (text.Length > 0 && !ParseNumber(text, true, out number)) {
            return false;
        }
        if (double.IsInfinity(number) || double.IsNaN(number)) {
            return false;
        }
        length = (float) number*scale;
        return true;
    }

    // Reads a length of the element, in user units: a percentage is of the
    // whole, and an em, an ex and a rem are of the font size. Returns false for
    // one it cannot read, or that is not finite as a float.
    internal bool Length(String value, double whole, out double length) {
        return Length(value, whole, fontSize, out length);
    }

    // Reads a length for a font size.
    internal static bool Length(String value, double whole, float fontSize, out double length) {
        length = 0.0;
        value = Trim(value);
        double unit;
        int size;
        if (value.EndsWith("%", StringComparison.Ordinal)) {
            unit = whole/100.0;
            size = 1;
        } else if (value.EndsWith("rem", StringComparison.Ordinal)) {
            unit = 16.0;
            size = 3;
        } else if (value.EndsWith("em", StringComparison.Ordinal)) {
            unit = fontSize;
            size = 2;
        } else if (value.EndsWith("ex", StringComparison.Ordinal)) {
            unit = fontSize/2.0;
            size = 2;
        } else {
            float single;
            if (value.Length == 0 || !ParseLength(value, out single) || float.IsInfinity(single)) {
                return false;
            }
            length = single;
            return true;
        }
        double number;
        if (!ParseNumber(Trim(value.Substring(0, value.Length - size)), false, out number)) {
            return false;
        }
        number = number*unit;
        if (double.IsNaN(number) || Math.Abs(number) > float.MaxValue) {
            return false;
        }
        length = number;
        return true;
    }

    // Returns true when the length is in the units of a font size.
    internal static bool IsInFontUnits(String value) {
        value = Trim(value);
        return value.EndsWith("em", StringComparison.Ordinal) || value.EndsWith("ex", StringComparison.Ordinal);
    }

    // Reads an x, a y, a width or a height of a viewport as
    // SVGReader.ViewportLength does, for the font size of the element.
    internal double ViewportLength(String value, double whole, double given) {
        return SVGReader.ViewportLength(value, whole, given, fontSize);
    }

    // Returns the transform of the element about its transform-origin.
    internal double[] Transformed() {
        if (String.IsNullOrEmpty(origin) || IsIdentity(transform)) {
            return transform;
        }
        double[] at = OriginOf(origin);
        return Multiply(new double[] {1.0, 0.0, 0.0, 1.0, at[0], at[1]},
                Multiply(transform, new double[] {1.0, 0.0, 0.0, 1.0, -at[0], -at[1]}));
    }

    // Returns what a percentage that is neither of a width nor of a height is
    // of: the diagonal of the viewport over the square root of 2.
    internal double Diagonal() {
        double w = viewport[0];
        double h = viewport[1];
        return Math.Sqrt(w*w + h*h) / 1.4142135623730951;
    }

    // Reads a coordinate or a size of a shape, and returns 0 for one it
    // cannot read, a percentage among them.
    internal static double ParseCoordinate(String value) {
        float length;
        if (!ParseLength(value, out length) || value.Trim().EndsWith("%", StringComparison.Ordinal)) {
            return 0.0;
        }
        return (double) length;
    }

    // Returns true for the white space of Unicode, as Go's unicode.IsSpace.
    internal static bool IsSpace(char ch) {
        if (ch <= 0xFF) {
            return ch == ' ' || (ch >= '\t' && ch <= '\r') || ch == 0x85 || ch == 0xA0;
        }
        UnicodeCategory category = CharUnicodeInfo.GetUnicodeCategory(ch);
        return category == UnicodeCategory.SpaceSeparator || category == UnicodeCategory.LineSeparator
                || category == UnicodeCategory.ParagraphSeparator;
    }

    // Returns the text without the white space at its ends.
    internal static String Trim(String text) {
        int start = 0;
        int end = text.Length;
        while (start < end && IsSpace(text[start])) {
            start++;
        }
        while (end > start && IsSpace(text[end - 1])) {
            end--;
        }
        return text.Substring(start, end - start);
    }

    // Returns the words of the text, separated by the white space of XML.
    internal static List<String> Fields(String text) {
        List<String> fields = new List<String>();
        int start = -1;
        for (int i = 0; i <= text.Length; i++) {
            if (i == text.Length || IsSpace(text[i])) {
                if (start >= 0) {
                    fields.Add(text.Substring(start, i - start));
                    start = -1;
                }
            } else if (start < 0) {
                start = i;
            }
        }
        return fields;
    }

    // Reads a number as the Java port's parseNumber does: inf or infinity
    // with or without a sign, nan without one, whatever the case of their
    // letters, or digits with a sign, a point and an exponent, read as a
    // float when single is true. Returns false for anything else and for a
    // number too large.
    internal static bool ParseNumber(String text, bool single, out double number) {
        number = 0.0;
        int start = (text.StartsWith("+", StringComparison.Ordinal) || text.StartsWith("-", StringComparison.Ordinal))
                ? 1 : 0;
        StringBuilder buf = new StringBuilder(text.Length);
        for (int i = start; i < text.Length; i++) {
            char ch = text[i];
            buf.Append((ch >= 'A' && ch <= 'Z') ? (char) (ch + 32) : ch);
        }
        String name = buf.ToString();
        if (name.Equals("inf") || name.Equals("infinity")) {
            number = text.StartsWith("-", StringComparison.Ordinal) ? double.NegativeInfinity : double.PositiveInfinity;
            return true;
        }
        if (start == 0 && name.Equals("nan")) {
            number = double.NaN;
            return true;
        }
        if (text.Length == 0) {
            return false;
        }
        foreach (char ch in text) {
            if ("0123456789.eE+-".IndexOf(ch) < 0) {
                return false;
            }
        }
        if (single) {
            float f;
            if (!ParseFloat(text, out f)) {
                return false;
            }
            number = f;
            return true;
        }
        return ParseDouble(text, out number);
    }

    // Reads a list of numbers, as the points of a polygon or the arguments of
    // a transform are written: separated by white space or a comma, or by
    // nothing where a sign or a second point starts the next one. Returns null
    // for a list with a number it cannot read.
    internal static List<double> ParseNumbers(String text) {
        List<double> numbers = new List<double>();
        StringBuilder buf = new StringBuilder();
        foreach (char ch in text) {
            if (SVG.IsSpace(ch) || ch == ',') {
                if (!Flush(buf, numbers)) {
                    return null;
                }
            } else if (((ch == '-' || ch == '+') && !AfterExponent(buf)) ||
                    (ch == '.' && buf.ToString().Contains("."))) {
                if (!Flush(buf, numbers)) {
                    return null;
                }
                buf.Append(ch);
            } else {
                buf.Append(ch);
            }
        }
        if (!Flush(buf, numbers)) {
            return null;
        }
        return numbers;
    }

    // Returns true when the number so far ends with the e of an exponent, so
    // that the sign of the exponent belongs to it: the numbers of path data
    // are written as SVG 1.1 section 8.3.9 gives them, sign, digits, point
    // and exponent.
    internal static bool AfterExponent(StringBuilder buf) {
        if (buf.Length == 0) {
            return false;
        }
        char last = buf[buf.Length - 1];
        return last == 'e' || last == 'E';
    }

    // Adds the number in the buffer, if any, to the list and empties the
    // buffer; returns false for one that is not a finite number.
    private static bool Flush(StringBuilder buf, List<double> numbers) {
        if (buf.Length == 0) {
            return true;
        }
        double number;
        bool ok = ParseDouble(buf.ToString(), out number) &&
                !double.IsInfinity(number) && !double.IsNaN(number);
        buf.Length = 0;
        if (ok) {
            numbers.Add(number);
        }
        return ok;
    }

    // The matrices of transforms are [a b c d e f], which take x, y to
    // a*x + c*y + e, b*x + d*y + f, as SVG writes them.
    internal static readonly double[] IDENTITY = {1.0, 0.0, 0.0, 1.0, 0.0, 0.0};

    internal static bool IsIdentity(double[] m) {
        for (int i = 0; i < 6; i++) {
            if (m[i] != IDENTITY[i]) {
                return false;
            }
        }
        return true;
    }

    // Returns a sine, a cosine or a tangent to 14 decimals: the last bits are not
    // the same in every language and on every computer, and may say whether what a
    // transform makes flat has a size at all.
    internal static double Steady(double value) {
        return Math.Floor(value*1e14 + 0.5) / 1e14;
    }

    // Returns the transform that is n, then m.
    internal static double[] Multiply(double[] m, double[] n) {
        return new double[] {
            m[0]*n[0] + m[2]*n[1],
            m[1]*n[0] + m[3]*n[1],
            m[0]*n[2] + m[2]*n[3],
            m[1]*n[2] + m[3]*n[3],
            m[0]*n[4] + m[2]*n[5] + m[4],
            m[1]*n[4] + m[3]*n[5] + m[5],
        };
    }

    // Returns the matrix of a transform, the list of its matrix, translate,
    // scale, rotate, skewX and skewY, applied from the last to the first, and
    // those of CSS alone: translateX and Y, scaleX and Y, and skew, lengths in px
    // and the other units or, of the viewport, in percent, and angles in deg,
    // grad, rad and turn. The transform attribute, which is read with no
    // viewport, has numbers alone. It returns null for a list PDFjet cannot
    // read, which is drawn as if the element had none.
    internal static double[] ParseTransform(String text, double[] viewport) {
        double[] matrix = IDENTITY;
        text = Trim(text);
        int start = 0;      // An index, as a copy of the rest for each transform is N x N characters
        while (start < text.Length) {
            int open = text.IndexOf('(', start);
            int end = text.IndexOf(')', start);
            if (open < 0 || end < open) {
                return null;
            }
            String name = Trim(text.Substring(start, open - start));
            List<double> args = ParseArguments(name, text.Substring(open + 1, end - (open + 1)), viewport);
            if (args == null) {
                return null;
            }
            start = end + 1;
            while (start < text.Length && SVG.IsSpace(text[start])) {
                start++;
            }
            if (start < text.Length && text[start] == ',') {
                start++;
                while (start < text.Length && SVG.IsSpace(text[start])) {
                    start++;
                }
                if (start == text.Length) {
                    return null;
                }
            }
            double[] m = TransformOf(name, args, viewport != null);
            if (m == null) {
                return null;
            }
            matrix = Multiply(matrix, m);
        }
        return matrix;
    }

    // Returns the matrix of a function of a transform, or null for one that is
    // none.
    private static double[] TransformOf(String name, List<double> args, bool ofCSS) {
        switch (name + "/" + args.Count.ToString(CultureInfo.InvariantCulture)) {
            case "matrix/6":
                return args.ToArray();
            case "translate/1":
                return new double[] {1.0, 0.0, 0.0, 1.0, args[0], 0.0};
            case "translate/2":
                return new double[] {1.0, 0.0, 0.0, 1.0, args[0], args[1]};
            case "translateX/1":
                return ofCSS ? new double[] {1.0, 0.0, 0.0, 1.0, args[0], 0.0} : null;
            case "translateY/1":
                return ofCSS ? new double[] {1.0, 0.0, 0.0, 1.0, 0.0, args[0]} : null;
            case "scale/1":
                return new double[] {args[0], 0.0, 0.0, args[0], 0.0, 0.0};
            case "scale/2":
                return new double[] {args[0], 0.0, 0.0, args[1], 0.0, 0.0};
            case "scaleX/1":
                return ofCSS ? new double[] {args[0], 0.0, 0.0, 1.0, 0.0, 0.0} : null;
            case "scaleY/1":
                return ofCSS ? new double[] {1.0, 0.0, 0.0, args[0], 0.0, 0.0} : null;
            case "rotate/1":
            case "rotate/3":
                double angle = Turn(args[0]);
                double cos = Steady(Math.Cos(angle));
                double sin = Steady(Math.Sin(angle));
                double[] m = {cos, sin, -sin, cos, 0.0, 0.0};
                if (args.Count == 3) {
                    m = Multiply(new double[] {1.0, 0.0, 0.0, 1.0, args[1], args[2]},
                            Multiply(m, new double[] {1.0, 0.0, 0.0, 1.0, -args[1], -args[2]}));
                }
                return m;
            case "skewX/1":
            case "skewY/1":
            case "skew/1":
            case "skew/2":
                if (Math.Abs(args[0]) % 180.0 == 90.0 || Math.Abs(args[args.Count - 1]) % 180.0 == 90.0) {
                    return null;    // A skew of 90 degrees flattens everything: not a transform
                }
                if (name.Equals("skewX")) {
                    return new double[] {1.0, 0.0, Steady(Math.Tan(Turn(args[0]))), 1.0, 0.0, 0.0};
                } else if (name.Equals("skewY")) {
                    return new double[] {1.0, Steady(Math.Tan(Turn(args[0]))), 0.0, 1.0, 0.0, 0.0};
                } else if (!ofCSS) {
                    return null;
                } else if (args.Count == 1) {
                    return new double[] {1.0, 0.0, Steady(Math.Tan(Turn(args[0]))), 1.0, 0.0, 0.0};
                }
                return new double[] {1.0, Steady(Math.Tan(Turn(args[1]))),
                        Steady(Math.Tan(Turn(args[0]))), 1.0, 0.0, 0.0};
            default:
                return null;
        }
    }

    // Returns the radians of an angle of a transform.
    internal static double Turn(double degrees) {
        return degrees*Math.PI / 180.0;
    }

    // Reads the arguments of a function of a transform: numbers, or, for those
    // of CSS, lengths and angles with their units. Returns null for those it
    // cannot read.
    private static List<double> ParseArguments(String name, String text, double[] viewport) {
        if (viewport == null) {
            bool ok;
            List<double> points = SVG.Points(text, out ok);
            return ok ? points : null;
        }
        List<double> args = ParseNumbers(text);
        if (args != null) {
            return args;
        }
        args = new List<double>();
        String[] fields = text.Split(new char[] {',', ' ', '\t', '\n', '\r'}, StringSplitOptions.RemoveEmptyEntries);
        for (int i = 0; i < fields.Length; i++) {
            double value = 0.0;
            bool ok = false;
            if (name.StartsWith("translate", StringComparison.Ordinal)) {
                double whole = (i == 1 || name.Equals("translateY")) ? viewport[1] : viewport[0];
                ok = new SVGState().Length(fields[i], whole, out value);
            } else if (name.StartsWith("skew", StringComparison.Ordinal) || (name.Equals("rotate") && i == 0)) {
                ok = ParseAngle(fields[i], out value);
            } else if (name.StartsWith("scale", StringComparison.Ordinal)) {
                value = SVGGradient.Fraction(fields[i], double.NaN);
                ok = !double.IsNaN(value);
            }
            if (!ok) {
                return null;
            }
            args.Add(value);
        }
        return args;
    }

    // Returns the point of a transform-origin, 0, 0 for one it cannot read: one
    // or two lengths or percentages of the viewport, or words.
    internal double[] OriginOf(String value) {
        List<String> fields = Fields(value);
        if (fields.Count == 0 || fields.Count > 3) {
            return new double[] {0.0, 0.0};
        }
        if (fields.Count == 1) {
            fields.Insert((fields[0].Equals("top") || fields[0].Equals("bottom")) ? 0 : 1, "center");
        }
        if (fields[0].Equals("top") || fields[0].Equals("bottom")
                || fields[1].Equals("left") || fields[1].Equals("right")) {
            String first = fields[0];
            fields[0] = fields[1];
            fields[1] = first;
        }
        for (int i = 0; i < 2; i++) {
            switch (fields[i]) {
                case "left":
                case "top":
                    fields[i] = "0%";
                    break;
                case "center":
                    fields[i] = "50%";
                    break;
                case "right":
                case "bottom":
                    fields[i] = "100%";
                    break;
            }
        }
        double x;
        double y;
        if (!Length(fields[0], viewport[0], out x) || !Length(fields[1], viewport[1], out y)) {
            return new double[] {0.0, 0.0};
        }
        return new double[] {x, y};
    }
}

/// <summary>
/// What a marker or a use is drawn for: the element whose fill and stroke are
/// the context-fill and the context-stroke of what is in it.
/// </summary>
internal sealed class SVGContext {
    internal SVGState state;
    internal List<PathOp> box;  // Its bounding box, in its user space, or null when it is not known
    internal XMLNode uses;      // The element a use names, until its box is
}
}   // End of PDFjet.NET namespace
