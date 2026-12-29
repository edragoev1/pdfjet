/*
 * SVGState.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Pattern;

/**
 * What an element of an SVG file draws with: the properties it inherits from
 * its parent, changed by its own attributes, the rules of the style sheet for
 * it and its style attribute, in that order, and the transform from
 * its user space to that of the svg element.
 */
class SVGState implements Cloneable {
    int fill = Color.black;             // Color.transparent is none
    int stroke = Color.transparent;
    boolean fillCurrent = false;        // currentColor: the color property, as it is where it is used
    boolean strokeCurrent = false;
    int color = Color.black;            // The color property
    float fillAlpha = 1f;               // The alpha of the fill color, as #f008 or rgba() has one
    float strokeAlpha = 1f;
    float colorAlpha = 1f;
    float strokeWidth = 1f;             // In the user space of the element
    boolean evenOdd = false;            // fill-rule="evenodd"
    boolean clipEvenOdd = false;        // clip-rule="evenodd"
    CapStyle lineCap = CapStyle.BUTT;
    JoinStyle lineJoin = JoinStyle.MITER;
    float miterLimit = 4f;
    float fillOpacity = 1f;
    float strokeOpacity = 1f;
    float opacity = 1f;                 // The opacities of the element and its ancestors, multiplied
    float ownOpacity = 1f;              // The opacity of the element itself, not inherited
    double[] matrix = IDENTITY;         // Never changed in place: a new transform is a new array
    double[] viewport = {0.0, 0.0};     // The width and the height of the viewport, in user units; replaced too
    boolean hidden = false;             // In <defs> and the like, or under display="none": not drawn
    boolean undisplayed = false;        // display="none", of the element itself, not inherited
    boolean nonScaling = false;         // vector-effect="non-scaling-stroke", not inherited
    Context context = null;             // Of what is in a marker or a use: the element it is drawn for, or null
    Context fillContext = null;         // Whose bounding box the gradient or the pattern of the fill is in, or null
    Context strokeContext = null;
    boolean invisible = false;          // visibility: not painted, but its children may be
    float[] dashArray = null;           // stroke-dasharray, in the user space; null is a solid line
    float dashOffset = 0f;
    boolean strokeFirst = false;        // paint-order: the stroke drawn before the fill
    int markersAt = 0;                  // How many of the fill and the stroke are drawn after the markers
    boolean pixelated = false;          // image-rendering, of a picture whose pixels stay squares
    boolean linear = false;             // color-interpolation="linearRGB", of a gradient or a mask
    float fontSize = 16f;               // In the user space; medium, as a browser has it
    int fontWeight = 400;               // normal 400, bold 700
    // The size and the weight of the parent, which em, %, bolder and lighter are
    // relative to, whatever the element gave before them.
    float parentFontSize = 16f;
    int parentFontWeight = 400;
    boolean italic = false;             // A font-style of italic or oblique
    int fontFamily = BundledFonts.SANS; // The family of the bundled fonts its names stand for
    double letterSpacing = 0.0;
    double wordSpacing = 0.0;
    boolean keepsSpaces = false;        // xml:space="preserve", or a white-space of pre
    double shift = 0.0;                 // The baseline-shifts of a tspan and of those around it, upwards
    double ownShift = 0.0;
    int decoration = 0;                 // The text-decoration of the element itself, not inherited
    // The text-decorations of the element and those around it; never changed in place
    List<SVGText.Line> lines = null;
    int textAnchor = 0;                 // 0 start, 1 middle, 2 end
    int baseline = 0;                   // dominant-baseline: SVGText.BASELINE_MIDDLE and the like
    String markerStart = null;          // The ids of the markers, inherited
    String markerMid = null;
    String markerEnd = null;
    String clipPath = null;             // The id of the clip path of the element itself, not inherited
    String mask = null;                 // The id of its mask, not inherited
    String filter = null;               // Its filter, as written, not inherited, or null
    String blend = null;                // mix-blend-mode, of the element itself, not inherited
    String isolation = null;            // isolation, not inherited
    boolean maskAlpha = false;          // mask-type="alpha", of a mask element, not inherited
    double[] transform = IDENTITY;      // Of the element itself, not inherited
    String origin = null;               // transform-origin, as written, not inherited
    boolean originInBox = false;        // Which is in the bounding box of the shape
    String maskMode = null;             // The first one, not inherited
    int background = 0;                 // Of the svg element of the file
    float backgroundAlpha = 0f;
    SVGStyleSheet.Variables variables = null;   // The variables of CSS it has or inherits, or null
    String overflow = null;             // The overflow of the element, not inherited unless it says inherit
    List<SVGPath> clips = null;         // The clip paths of the element and of its ancestors; never changed in place
    // The children of the switches it is in, and its tests of systemLanguage; never changed in place
    List<SVGReader.Choice> choices = null;
    Map<String, Integer> paints = null; // The colors of the gradients, by id, shared by every state
    // The gradients, by id, shared by every state, and those the fill and the
    // stroke are, or null
    Map<String, SVGGradient> gradients = null;
    SVGGradient fillGradient = null;
    SVGGradient strokeGradient = null;
    // The same of the patterns; the paint is the color after the url, if any
    Map<String, SVGPattern> patterns = null;
    SVGPattern fillPattern = null;
    SVGPattern strokePattern = null;

    /**
     * The state of the svg element before its attributes: an SVG fills black,
     * strokes nothing, and a stroke is one unit wide.
     */
    SVGState() {
    }

    /** Returns a copy of the state, for a child element or a shape. */
    SVGState copy() {
        try {
            return (SVGState) super.clone();
        } catch (CloneNotSupportedException e) {
            throw new IllegalStateException(e);
        }
    }

    /**
     * What a marker or a use is drawn for: the element whose fill and stroke are
     * the context-fill and the context-stroke of what is in it.
     */
    static final class Context {
        SVGState state = null;
        List<PathOp> box = null;    // Its bounding box, in its user space, or null when it is not known
        XMLNode uses = null;        // The element a use names, until its box is
    }

    /** A declaration of a style attribute or of a rule. */
    static final class Declaration {
        final String name;
        final String value;
        final boolean important;

        Declaration(String name, String value, boolean important) {
            this.name = name;
            this.value = value;
            this.important = important;
        }
    }

    // Splits the text at every separator, keeping the empty parts, as the
    // Go port's strings.Split does.
    private static String[] split(String text, String separator) {
        return text.split(Pattern.quote(separator), -1);
    }

    // How long the value of a property may be, in bytes. A longer one is left
    // out, as it is read again for each element that has it: a rule with a fill
    // of 1 MB and 20,000 elements took 43 s.
    static final int MAX_PROPERTY = 4096;

    // Returns true for a value that is too long to be read. One of more
    // characters than the bytes allowed is not encoded to count them.
    static boolean isTooLong(String value) {
        return value.length() > MAX_PROPERTY
                || value.length() > MAX_PROPERTY / 3 && Util.utf8(value).length > MAX_PROPERTY;
    }

    // Returns the declarations of a style attribute or of a rule, name: value;
    // each, but for those too long. The names of properties are in any case, and
    // those of variables, which start with --, as they are written.
    static List<Declaration> parseDeclarations(String text) {
        List<Declaration> declarations = new ArrayList<Declaration>();
        for (String declaration : split(withoutComments(text), ";")) {
            int colon = declaration.indexOf(':');
            if (colon < 0) {
                continue;
            }
            String name = trim(declaration.substring(0, colon));
            if (!name.startsWith("--")) {
                name = toLower(name);
            }
            String value = trim(declaration.substring(colon + 1));
            boolean important = false;
            int mark = value.lastIndexOf('!');
            if (mark >= 0 && trim(value.substring(mark + 1)).equalsIgnoreCase("important")) {
                value = trim(value.substring(0, mark));
                important = true;
            }
            if (!name.isEmpty() && !value.isEmpty() && !isTooLong(value)) {
                declarations.add(new Declaration(name, value, important));
            }
        }
        return declarations;
    }

    // Returns the text of CSS without its comments, a space for each. One that is
    // not closed runs to the end of the text.
    static String withoutComments(String text) {
        int start = text.indexOf("/*");
        if (start < 0) {
            return text;
        }
        StringBuilder uncommented = new StringBuilder();
        int from = 0;
        while (start >= 0) {
            uncommented.append(text, from, start);
            int end = text.indexOf("*/", start + 2);
            if (end < 0) {
                return uncommented.toString();
            }
            uncommented.append(' ');
            from = end + 2;
            start = text.indexOf("/*", from);
        }
        uncommented.append(text, from, text.length());
        return uncommented.toString();
    }

    // Sets a property of the state, of a presentation attribute, a rule or a
    // style attribute. Properties that PDFjet does not draw, and values it
    // cannot read, are left as they are inherited.
    void setProperty(ColorMap colorMap, String name, String value) {
        value = trim(value);
        if (isTooLong(value)) {
            return;
        }
        if (name.equals("overflow")) {      // Read by elementState, inherit too
            this.overflow = toLower(value);
            return;
        }
        // Read by elementState, inherit too, and a value that is none is left out
        if (name.equals("mix-blend-mode")) {
            value = toLower(value);
            if (SVGBlend.MODES.containsKey(value) || value.equals("inherit")) {
                this.blend = value;
            }
            return;
        }
        if (name.equals("isolation")) {
            this.isolation = toLower(value);
            return;
        }
        if (value.equals("inherit")) {
            // The parent's value, not one the element gave before: <text
            // font-size="40" style="font-size:inherit"> in a group of 16 drew
            // at 40. The other properties keep what they are.
            if (name.equals("font-size")) {
                this.fontSize = this.parentFontSize;
            } else if (name.equals("font-weight")) {
                this.fontWeight = this.parentFontWeight;
            }
            return;
        }
        if ((name.equals("fill") || name.equals("stroke"))
                && (value.equals("context-fill") || value.equals("context-stroke"))) {
            takePaint(name.equals("stroke"), value.equals("context-stroke"));
        } else if (name.equals("fill") || name.equals("stroke")) {
            setPaint(colorMap, name, value);
        } else if (name.equals("color")) {
            float[] alpha = {1f};
            Integer c = parseColor(colorMap, value, alpha);
            if (c != null) {
                this.color = c;
                this.colorAlpha = alpha[0];
            }
        } else if (name.equals("stroke-width")) {
            Double width = length(value, diagonal());
            if (width != null && width >= 0.0) {
                this.strokeWidth = (float) (double) width;
            }
        } else if (name.equals("fill-rule")) {
            if (value.equals("evenodd")) {
                this.evenOdd = true;
            } else if (value.equals("nonzero")) {
                this.evenOdd = false;
            }
        } else if (name.equals("clip-rule")) {
            if (value.equals("evenodd")) {
                this.clipEvenOdd = true;
            } else if (value.equals("nonzero")) {
                this.clipEvenOdd = false;
            }
        } else if (name.equals("stroke-linecap")) {
            if (value.equals("butt")) {
                this.lineCap = CapStyle.BUTT;
            } else if (value.equals("round")) {
                this.lineCap = CapStyle.ROUND;
            } else if (value.equals("square")) {
                this.lineCap = CapStyle.PROJECTING_SQUARE;
            }
        } else if (name.equals("stroke-linejoin")) {
            if (value.equals("miter") || value.equals("miter-clip") || value.equals("arcs")) {
                this.lineJoin = JoinStyle.MITER;
            } else if (value.equals("round")) {
                this.lineJoin = JoinStyle.ROUND;
            } else if (value.equals("bevel")) {
                this.lineJoin = JoinStyle.BEVEL;
            }
        } else if (name.equals("stroke-miterlimit")) {
            // Below 1 is an error in SVG, and a PDF has to be able to hold it
            Float limit = parseNumberOf(value);
            if (limit != null && limit >= 1f && FastFloat.isWritable(limit)) {
                this.miterLimit = limit;
            }
        } else if (name.equals("opacity") || name.equals("fill-opacity") || name.equals("stroke-opacity")) {
            Float alpha = parseOpacity(value);
            if (alpha == null) {
                return;
            }
            if (name.equals("opacity")) {
                this.ownOpacity = alpha;
            } else if (name.equals("fill-opacity")) {
                this.fillOpacity = alpha;
            } else {
                this.strokeOpacity = alpha;
            }
        } else if (name.equals("display")) {
            this.undisplayed = value.equals("none");
        } else if (name.equals("visibility")) {
            if (value.equals("hidden") || value.equals("collapse")) {
                this.invisible = true;
            } else if (value.equals("visible")) {
                this.invisible = false;
            }
        } else if (name.equals("stroke-dasharray")) {
            this.dashArray = parseDashArray(value);
        } else if (name.equals("stroke-dashoffset")) {
            Double offset = length(value, diagonal());
            if (offset != null) {
                this.dashOffset = (float) (double) offset;
            }
        } else if (name.equals("paint-order")) {
            setPaintOrder(fields(value));
        } else if (name.equals("image-rendering")) {
            this.pixelated = value.equals("pixelated") || value.equals("crisp-edges")
                    || value.equals("optimizeSpeed");
        } else if (name.equals("color-interpolation")) {
            this.linear = value.equals("linearRGB");
        } else if (name.equals("background") || name.equals("background-color")) {
            float[] alpha = {1f};
            Integer c = parseColor(colorMap, value, alpha);
            if (c != null) {
                this.background = c;
                this.backgroundAlpha = alpha[0];
            }
        } else if (name.equals("mask-mode")) {
            String[] modes = split(value, ",");
            for (int i = 0; i < modes.length; i++) {
                modes[i] = trim(modes[i]);
                if (!modes[i].equals("alpha") && !modes[i].equals("luminance") && !modes[i].equals("match-source")) {
                    return;
                }
            }
            this.maskMode = modes[0];
        } else if (name.equals("font-size")) {
            Float size = parseFontSize(value, this.parentFontSize);
            if (size != null) {
                this.fontSize = size;
            }
        } else if (name.equals("font-weight")) {
            Integer weight = parseFontWeight(value, this.parentFontWeight);
            if (weight != null) {
                this.fontWeight = weight;
            }
        } else if (name.equals("font-style")) {
            if (value.equals("italic") || value.startsWith("oblique")) {
                this.italic = true;
            } else if (value.equals("normal")) {
                this.italic = false;
            }
        } else if (name.equals("font-family")) {
            this.fontFamily = BundledFonts.familyOf(value);
        } else if (name.equals("font")) {
            setFont(value);
        } else if (name.equals("text-anchor")) {
            if (value.equals("start")) {
                this.textAnchor = 0;
            } else if (value.equals("middle")) {
                this.textAnchor = 1;
            } else if (value.equals("end")) {
                this.textAnchor = 2;
            }
        } else if (name.equals("letter-spacing") || name.equals("word-spacing")) {
            Double spacing = value.equals("normal") ? (Double) 0.0 : length(value, (double) this.fontSize);
            if (spacing == null) {
                return;
            }
            if (name.equals("letter-spacing")) {
                this.letterSpacing = spacing;
            } else {
                this.wordSpacing = spacing;
            }
        } else if (name.equals("xml:space")) {
            this.keepsSpaces = value.equals("preserve");
        } else if (name.equals("white-space")) {
            if (value.equals("pre") || value.equals("pre-wrap") || value.equals("break-spaces")
                    || value.equals("preserve")) {
                this.keepsSpaces = true;
            } else if (value.equals("normal") || value.equals("nowrap") || value.equals("pre-line")
                    || value.equals("collapse")) {
                this.keepsSpaces = false;
            }
        } else if (name.equals("baseline-shift")) {
            if (value.equals("baseline")) {
                this.ownShift = 0.0;
            } else if (value.equals("sub")) {
                this.ownShift = -0.2*((double) this.parentFontSize);
            } else if (value.equals("super")) {
                this.ownShift = 0.33*((double) this.parentFontSize);
            } else {
                Double shift = length(value, (double) this.fontSize);
                if (shift != null) {
                    this.ownShift = shift;
                }
            }
        } else if (name.equals("text-decoration") || name.equals("text-decoration-line")) {
            this.decoration = 0;
            for (String field : fields(value)) {
                if (field.equals("underline")) {
                    this.decoration |= SVGText.UNDERLINE;
                } else if (field.equals("overline")) {
                    this.decoration |= SVGText.OVERLINE;
                } else if (field.equals("line-through")) {
                    this.decoration |= SVGText.LINE_THROUGH;
                }
            }
        } else if (name.equals("dominant-baseline") || name.equals("alignment-baseline")) {
            setBaseline(value);
        } else if (name.equals("marker-start")) {
            this.markerStart = urlId(value);
        } else if (name.equals("marker-mid")) {
            this.markerMid = urlId(value);
        } else if (name.equals("marker-end")) {
            this.markerEnd = urlId(value);
        } else if (name.equals("marker")) {
            this.markerStart = urlId(value);
            this.markerMid = this.markerStart;
            this.markerEnd = this.markerStart;
        } else if (name.equals("clip-path")) {
            this.clipPath = urlId(value);
        } else if (name.equals("mask")) {
            this.mask = urlId(value);
        } else if (name.equals("filter")) {
            this.filter = value.equals("none") || value.isEmpty() ? null : value;
        } else if (name.equals("transform")) {
            // One it cannot read is none
            double[] matrix = parseTransform(value, this.viewport);
            if (matrix != null) {
                this.transform = matrix;
            } else if (value.equals("none")) {
                this.transform = IDENTITY;
            }
        } else if (name.equals("vector-effect")) {
            this.nonScaling = value.equals("non-scaling-stroke");
        } else if (name.equals("transform-origin")) {
            this.origin = value;
        } else if (name.equals("transform-box")) {
            this.originInBox = value.equals("fill-box");
        } else if (name.equals("mask-type")) {
            this.maskAlpha = value.equals("alpha");
        }
    }

    // Sets the order of the fill, the stroke and the markers, unless the words
    // are in error.
    private void setPaintOrder(List<String> given) {
        List<String> order = new ArrayList<String>();
        for (String name : given) {
            if (!name.equals("fill") && !name.equals("stroke") && !name.equals("markers")
                    && (!name.equals("normal") || given.size() > 1) || order.contains(name)) {
                return;     // An error
            }
            order.add(name);
        }
        // Those that are not named come after the others, in the usual order
        for (String name : new String[] {"fill", "stroke", "markers"}) {
            if (!order.contains(name)) {
                order.add(name);
            }
        }
        order.remove("normal");
        this.strokeFirst = order.indexOf("stroke") < order.indexOf("fill");
        this.markersAt = 2 - order.indexOf("markers");
    }

    // Sets the baseline of a dominant-baseline or an alignment-baseline.
    private void setBaseline(String value) {
        if (value.equals("middle")) {
            this.baseline = SVGText.BASELINE_MIDDLE;
        } else if (value.equals("central")) {
            this.baseline = SVGText.BASELINE_CENTRAL;
        } else if (value.equals("hanging")) {
            this.baseline = SVGText.BASELINE_HANGING;
        } else if (value.equals("auto") || value.equals("alphabetic") || value.equals("baseline")) {
            this.baseline = SVGText.BASELINE_ALPHABETIC;
        } else if (value.equals("ideographic") || value.equals("text-after-edge")
                || value.equals("after-edge") || value.equals("text-bottom")) {
            this.baseline = SVGText.BASELINE_BOTTOM;
        } else if (value.equals("text-before-edge") || value.equals("before-edge") || value.equals("text-top")) {
            this.baseline = SVGText.BASELINE_TOP;
        } else if (value.equals("mathematical")) {
            this.baseline = SVGText.BASELINE_MATHEMATICAL;
        }
    }

    // Makes the fill or the stroke that of the path that has the marker the
    // element is in, or none.
    private void takePaint(boolean stroke, boolean fromStroke) {
        int paint = Color.transparent;
        float alpha = 1f;
        SVGGradient gradient = null;
        SVGPattern pattern = null;
        SVGState from = null;
        Context box = this.context;     // The gradient or the pattern is in the bounding box of the same element
        if (this.context != null) {
            from = this.context.state;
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
        if (stroke) {
            this.stroke = paint;
            this.strokeAlpha = alpha;
            this.strokeGradient = gradient;
            this.strokePattern = pattern;
            this.strokeCurrent = false;
            this.strokeContext = box;
        } else {
            this.fill = paint;
            this.fillAlpha = alpha;
            this.fillGradient = gradient;
            this.fillPattern = pattern;
            this.fillCurrent = false;
            this.fillContext = box;
        }
    }

    // Makes the property what it is in the other state, and returns false for
    // one that is not inherited, or not one of a state.
    boolean copyProperty(SVGState from, String name) {
        switch (name) {
        case "fill":
            this.fill = from.fill;
            this.fillAlpha = from.fillAlpha;
            this.fillCurrent = from.fillCurrent;
            this.fillGradient = from.fillGradient;
            this.fillPattern = from.fillPattern;
            this.fillContext = from.fillContext;
            break;
        case "stroke":
            this.stroke = from.stroke;
            this.strokeAlpha = from.strokeAlpha;
            this.strokeCurrent = from.strokeCurrent;
            this.strokeGradient = from.strokeGradient;
            this.strokePattern = from.strokePattern;
            this.strokeContext = from.strokeContext;
            break;
        case "color":
            this.color = from.color;
            this.colorAlpha = from.colorAlpha;
            break;
        case "stroke-width":
            this.strokeWidth = from.strokeWidth;
            break;
        case "fill-rule":
            this.evenOdd = from.evenOdd;
            break;
        case "clip-rule":
            this.clipEvenOdd = from.clipEvenOdd;
            break;
        case "stroke-linecap":
            this.lineCap = from.lineCap;
            break;
        case "stroke-linejoin":
            this.lineJoin = from.lineJoin;
            break;
        case "baseline-shift":
            this.ownShift = from.ownShift;
            break;
        case "image-rendering":
            this.pixelated = from.pixelated;
            break;
        case "color-interpolation":
            this.linear = from.linear;
            break;
        case "paint-order":
            this.strokeFirst = from.strokeFirst;
            this.markersAt = from.markersAt;
            break;
        case "stroke-miterlimit":
            this.miterLimit = from.miterLimit;
            break;
        case "fill-opacity":
            this.fillOpacity = from.fillOpacity;
            break;
        case "stroke-opacity":
            this.strokeOpacity = from.strokeOpacity;
            break;
        case "visibility":
            this.invisible = from.invisible;
            break;
        case "stroke-dasharray":
            this.dashArray = from.dashArray;
            break;
        case "stroke-dashoffset":
            this.dashOffset = from.dashOffset;
            break;
        case "font-size":
            this.fontSize = from.fontSize;
            break;
        case "font-weight":
            this.fontWeight = from.fontWeight;
            break;
        case "font-style":
            this.italic = from.italic;
            break;
        case "font-family":
            this.fontFamily = from.fontFamily;
            break;
        case "text-anchor":
            this.textAnchor = from.textAnchor;
            break;
        case "letter-spacing":
            this.letterSpacing = from.letterSpacing;
            break;
        case "word-spacing":
            this.wordSpacing = from.wordSpacing;
            break;
        case "marker-start":
            this.markerStart = from.markerStart;
            break;
        case "marker-mid":
            this.markerMid = from.markerMid;
            break;
        case "marker-end":
            this.markerEnd = from.markerEnd;
            break;
        case "opacity":
            this.ownOpacity = from.ownOpacity;
            break;
        default:
            return false;
        }
        return true;
    }

    // Makes the dashes those of a path whose length is the pathLength it is
    // given.
    void fitDashes(List<PathOp> operations, String pathLength) {
        Float given = parseLength(pathLength);
        if (given != null && given == 0f) {
            this.dashArray = null;      // The dashes are without end
            return;
        }
        SVGCurve curve = SVGCurve.of(operations);
        if (given == null || !(given > 0f) || curve == null) {
            return;
        }
        float scale = (float) (curve.length/((double) given));
        float[] dashes = new float[this.dashArray.length];
        for (int i = 0; i < dashes.length; i++) {
            dashes[i] = this.dashArray[i]*scale;
        }
        this.dashArray = dashes;
        this.dashOffset = this.dashOffset*scale;
    }

    // Returns true when the value starts as url(#id) does.
    static boolean isURL(String value) {
        return value.length() > 4 && toLower(value.substring(0, 4)).equals("url(");
    }

    // Returns the id of a reference, url(#id), with or without quotes, and
    // null for none or for a value of another kind.
    static String urlId(String value) {
        value = trim(value);
        if (!isURL(value)) {
            return null;
        }
        int end = value.indexOf(')');
        if (end < 0) {
            return null;
        }
        String id = trim(value.substring(4, end));
        if (id.length() >= 2 && (id.charAt(0) == '"' || id.charAt(0) == '\'')
                && id.charAt(id.length() - 1) == id.charAt(0)) {
            id = trim(id.substring(1, id.length() - 1));
        }
        if (id.length() < 2 || id.charAt(0) != '#') {
            return null;
        }
        return id.substring(1);
    }

    // Reads a stroke-dasharray: the lengths of the dashes and the gaps, as
    // many again when they are an odd number. It returns null, a solid line,
    // for none, for a length below zero or one it cannot read, and for
    // lengths that are all zero.
    private float[] parseDashArray(String value) {
        if (value.equals("none")) {
            return null;
        }
        List<Float> lengths = new ArrayList<Float>();
        for (String field : fields(value.replace(',', ' '))) {
            Double length = length(field, diagonal());
            if (length == null || length < 0.0) {
                return null;
            }
            lengths.add((float) (double) length);
        }
        float sum = 0f;
        for (float length : lengths) {
            sum += length;
        }
        if (lengths.isEmpty() || sum == 0f) {
            return null;
        }
        int count = lengths.size();
        float[] dashes = new float[(count % 2 == 0) ? count : 2*count];
        for (int i = 0; i < dashes.length; i++) {
            dashes[i] = lengths.get(i % count);
        }
        return dashes;
    }

    // The font sizes of the keywords, as a browser has them.
    private static final String[] SIZE_NAMES = {
            "xx-small", "x-small", "small", "medium", "large", "x-large", "xx-large", "xxx-large"};
    private static final float[] SIZES = {9f, 10f, 13f, 16f, 18f, 24f, 32f, 48f};

    // Reads a font-size: a length, a number of em or a percentage of the
    // font size of the parent, or a keyword. It returns null for a size it
    // cannot read or one below zero.
    static Float parseFontSize(String value, float parentSize) {
        for (int i = 0; i < SIZE_NAMES.length; i++) {
            if (value.equals(SIZE_NAMES[i])) {
                return SIZES[i];
            }
        }
        if (value.equals("larger")) {
            return parentSize*1.2f;
        } else if (value.equals("smaller")) {
            return parentSize/1.2f;
        }
        Float size;
        if (value.endsWith("rem")) {
            size = parseFactor(value.substring(0, value.length() - 3));
            size = (size == null) ? null : size*16f;
        } else if (value.endsWith("ex")) {
            size = parseFactor(value.substring(0, value.length() - 2));
            size = (size == null) ? null : size*parentSize/2f;
        } else if (value.endsWith("em")) {
            size = parseFactor(value.substring(0, value.length() - 2));
            size = (size == null) ? null : size*parentSize;
        } else if (value.endsWith("%")) {
            size = parseFactor(value.substring(0, value.length() - 1));
            size = (size == null) ? null : size*parentSize/100f;
        } else {
            size = parseLength(value);
        }
        if (size == null || size < 0f || Float.isNaN(size) || Float.isInfinite(size)) {
            return null;
        }
        return size;
    }

    // Reads a number with white space around it or not, or returns null.
    private static Float parseFactor(String text) {
        return parseNumberOf(trim(text));
    }

    // Reads a number, or returns null.
    private static Float parseNumberOf(String text) {
        try {
            return (float) parseNumber(text, true);
        } catch (NumberFormatException e) {
            return null;
        }
    }

    // Reads a font-weight, from 1 to 1000: normal is 400 and bold 700, and
    // bolder and lighter are those of CSS, from the weight of the parent. It
    // returns null for a weight it cannot read.
    static Integer parseFontWeight(String value, int parentWeight) {
        if (value.equals("normal")) {
            return 400;
        } else if (value.equals("bold")) {
            return 700;
        } else if (value.equals("bolder")) {
            return (parentWeight < 350) ? 400 : (parentWeight < 550) ? 700 : 900;
        } else if (value.equals("lighter")) {
            return (parentWeight < 550) ? 100 : (parentWeight < 750) ? 400 : 700;
        }
        Float weight = parseFactor(value);
        if (weight == null || !(weight >= 1f && weight <= 1000f)) {
            return null;
        }
        return Math.round(weight);
    }

    // Sets the size and the weight of the font shorthand, such as "bold 10px
    // sans-serif": the words before the size, then the size, which may have
    // a line height after a slash. A shorthand without a weight is normal.
    private void setFont(String value) {
        int weight = 400;
        boolean italic = false;
        List<String> fields = fields(value);
        for (int i = 0; i < fields.size(); i++) {
            String field = fields.get(i);
            int slash = field.indexOf('/');
            String size = (slash < 0) ? field : field.substring(0, slash);
            // A size has a unit or is a keyword; a number alone is a weight.
            char last = size.isEmpty() ? '0' : size.charAt(size.length() - 1);
            if (last < '0' || last > '9') {
                Float fontSize = parseFontSize(size, this.parentFontSize);
                if (fontSize != null) {
                    this.fontSize = fontSize;
                    this.fontWeight = weight;
                    this.italic = italic;
                    // The family after the size, and a line height after a
                    // slash written apart from it
                    int from = i + 1;
                    if (slash < 0 && from < fields.size() && fields.get(from).startsWith("/")) {
                        from += fields.get(from).equals("/") ? 2 : 1;
                    }
                    StringBuilder family = new StringBuilder();
                    for (int j = from; j < fields.size(); j++) {
                        family.append(j > from ? " " : "").append(fields.get(j));
                    }
                    this.fontFamily = BundledFonts.familyOf(family.toString());
                    return;
                }
            }
            if (field.equals("italic") || field.equals("oblique")) {
                italic = true;
                continue;
            }
            Integer w = parseFontWeight(field, this.parentFontWeight);
            if (w != null) {
                weight = w;
            }
        }
    }

    // Reports whether what the element draws outside its viewport is cut off:
    // hidden and scroll are, as a page has no scrolling.
    boolean clipsOverflow() {
        return !"visible".equals(overflow) && !"auto".equals(overflow);
    }

    // The alpha the fill is drawn with: its opacities and the alpha of its
    // color.
    float drawnFillAlpha() {
        return fillOpacity*opacity*(fillCurrent ? colorAlpha : fillAlpha);
    }

    // The alpha the stroke is drawn with.
    float drawnStrokeAlpha() {
        return strokeOpacity*opacity*(strokeCurrent ? colorAlpha : strokeAlpha);
    }

    // Sets the fill or the stroke: none, currentColor, a color, or a url of a
    // gradient (fillGradient, strokeGradient), whose color in the paints is the
    // mean of its stops. A url of anything else, a pattern (fillPattern,
    // strokePattern) or an element that is not there, is the color after it, which
    // SVG draws when it cannot draw the url, or none, as a browser draws it. A
    // value it cannot read leaves the paint as it is inherited. none and
    // currentColor are keywords of CSS, in any case.
    private void setPaint(ColorMap colorMap, String name, String value) {
        String given = value;
        Integer gradient = null;
        if (isURL(value)) {
            int end = value.indexOf(')');
            if (end < 0) {
                return;
            }
            String id = urlId(value.substring(0, end + 1));
            gradient = (id == null || paints == null) ? null : paints.get(id);
            value = trim(value.substring(end + 1));
            if (value.isEmpty()) {
                value = "none";
            }
        }
        int paint = 0;
        float[] alpha = {1f};
        boolean current = false;
        String keyword = toLower(value);
        if (gradient != null) {
            paint = gradient;
        } else if (keyword.equals("none")) {
            paint = Color.transparent;
        } else if (keyword.equals("currentcolor")) {
            current = true;
        } else {
            Integer c = parseColor(colorMap, value, alpha);
            if (c == null) {
                return;
            }
            paint = c;
        }
        SVGGradient shading = null;
        SVGPattern pattern = null;
        if (isURL(given)) {
            String id = urlId(given);
            shading = (id == null || gradients == null) ? null : gradients.get(id);
            pattern = (id == null || patterns == null) ? null : patterns.get(id);
        }
        if (name.equals("fill")) {
            this.fillContext = null;
            this.fill = paint;
            this.fillAlpha = alpha[0];
            this.fillCurrent = current;
            this.fillGradient = shading;
            this.fillPattern = pattern;
        } else {
            this.strokeContext = null;
            this.stroke = paint;
            this.strokeAlpha = alpha[0];
            this.strokeCurrent = current;
            this.strokeGradient = shading;
            this.strokePattern = pattern;
        }
    }

    // Reads a color, and its alpha into alpha[0]: #rgb, #rgba, #rrggbb,
    // #rrggbbaa, rgb() of three numbers or percentages, hsl(), with an alpha
    // after them in either, or a name. It returns null for a color it does
    // not know.
    // The digits are counted in bytes of UTF-8, as the Go port counts them.
    static Integer parseColor(ColorMap colorMap, String value, float[] alpha) {
        if (value.startsWith("#")) {
            byte[] hex = Util.utf8(value.substring(1));
            if (hex.length == 3 || hex.length == 4) {
                byte[] doubled = new byte[2*hex.length];
                for (int i = 0; i < hex.length; i++) {
                    doubled[2*i] = hex[i];
                    doubled[2*i + 1] = hex[i];
                }
                hex = doubled;
            }
            if (hex.length != 6 && hex.length != 8) {
                return null;
            }
            try {
                for (byte b : hex) {
                    if (b < 0) {
                        throw new NumberFormatException();  // Not ASCII, so not a digit
                    }
                }
                int rgb = Integer.parseInt(new String(hex, 0, 6, StandardCharsets.US_ASCII), 16);
                if (hex.length == 8) {
                    int a = Integer.parseInt(new String(hex, 6, 2, StandardCharsets.US_ASCII), 16);
                    alpha[0] = ((float) Math.max(a, 0))/255f;
                }
                return rgb;
            } catch (NumberFormatException e) {
                return null;
            }
        }
        String lower = toLower(value);
        boolean hsl = lower.startsWith("hsl(") || lower.startsWith("hsla(");
        if (hsl || lower.startsWith("rgb(") || lower.startsWith("rgba(")) {
            int open = lower.indexOf('(');
            int end = lower.indexOf(')');
            if (end < open) {
                return null;
            }
            List<String> parts = new ArrayList<String>();
            StringBuilder part = new StringBuilder();
            for (int i = open + 1; i <= end; i++) {
                char ch = (i < end) ? lower.charAt(i) : ',';
                if (ch == ',' || ch == '/' || isSVGSpace(ch)) {
                    if (part.length() > 0) {
                        parts.add(part.toString());
                        part.setLength(0);
                    }
                } else {
                    part.append(ch);
                }
            }
            if (parts.size() < 3) {
                return null;
            }
            if (parts.size() > 3) {
                Float opacity = parseOpacity(parts.get(3));
                if (opacity != null) {
                    alpha[0] = opacity;
                }
            }
            if (hsl) {
                return parseHSL(parts);
            }
            int rgb = 0;
            int percents = 0;
            for (int i = 0; i < 3; i++) {
                String number = parts.get(i);
                double scale = 1.0;
                if (number.endsWith("%")) {
                    number = number.substring(0, number.length() - 1);
                    scale = 2.55;
                    percents++;
                }
                double channel;
                try {
                    channel = parseNumber(number, false);
                } catch (NumberFormatException e) {
                    return null;
                }
                if (Double.isNaN(channel) || Double.isInfinite(channel)) {
                    return null;
                }
                channel = round(channel*scale);
                rgb = rgb << 8 | (int) Math.max(0.0, Math.min(255.0, channel));
            }
            if (percents != 0 && percents != 3) {
                return null;    // Numbers and percentages
            }
            return rgb;
        }
        return colorMap.map.get(lower);
    }

    // Returns the color of the hue, the saturation and the lightness of
    // hsl(), by the formula of CSS Color 4, or null for one it cannot read.
    private static Integer parseHSL(List<String> parts) {
        Double hue = parseHue(parts.get(0));
        Double saturation = parsePercentage(parts.get(1));
        Double lightness = parsePercentage(parts.get(2));
        if (hue == null || saturation == null || lightness == null) {
            return null;
        }
        double a = saturation*Math.min(lightness, 1.0 - lightness);
        int rgb = 0;
        for (double n : new double[] {0.0, 8.0, 4.0}) {
            double k = (n + hue/30.0) % 12.0;
            double channel = lightness - a*Math.max(-1.0, Math.min(Math.min(k - 3.0, 9.0 - k), 1.0));
            rgb = rgb << 8 | (int) Math.max(0.0, Math.min(255.0, round(channel*255.0)));
        }
        return rgb;
    }

    // Reads a hue, in degrees unless it has a unit, and returns it from 0 to
    // 360, or null for one it cannot read.
    private static Double parseHue(String text) {
        Double angle = parseAngle(text);
        if (angle == null) {
            return null;
        }
        double hue = angle % 360.0;
        return (hue < 0.0) ? hue + 360.0 : hue;
    }

    private static final String[] ANGLES = {"deg", "grad", "rad", "turn"};
    private static final double[] ANGLE_SCALES = {1.0, 0.9, 57.29577951308232, 360.0};

    // Reads an angle, in degrees unless it has a unit, and returns it in
    // degrees, or null for one it cannot read.
    static Double parseAngle(String text) {
        double scale = 1.0;
        for (int i = 0; i < ANGLES.length; i++) {
            if (text.endsWith(ANGLES[i])) {
                text = text.substring(0, text.length() - ANGLES[i].length());
                scale = ANGLE_SCALES[i];
                break;
            }
        }
        try {
            double angle = parseNumber(text, false)*scale;
            // It can be too large for its unit
            return (Double.isNaN(angle) || Double.isInfinite(angle)) ? null : (Double) angle;
        } catch (NumberFormatException e) {
            return null;
        }
    }

    // Reads a saturation or a lightness, with or without its percent sign,
    // and returns it between 0 and 1, or null for one it cannot read.
    private static Double parsePercentage(String text) {
        double number;
        try {
            number = parseNumber(text.endsWith("%") ? text.substring(0, text.length() - 1) : text, false);
        } catch (NumberFormatException e) {
            return null;
        }
        if (Double.isNaN(number) || Double.isInfinite(number)) {
            return null;
        }
        return Math.max(0.0, Math.min(1.0, number/100.0));
    }

    // Rounds half away from zero.
    private static double round(double x) {
        return (x < 0.0) ? -Math.round(-x) : Math.round(x);
    }

    // Reads an opacity, a number or a percentage, and returns it between 0
    // and 1, or null for one it cannot read.
    static Float parseOpacity(String value) {
        double scale = 1.0;
        if (value.endsWith("%")) {
            value = value.substring(0, value.length() - 1);
            scale = 0.01;
        }
        double number;
        try {
            number = parseNumber(trim(value), false);
        } catch (NumberFormatException e) {
            return null;
        }
        if (Double.isNaN(number)) {
            return null;
        }
        return (float) Math.max(0.0, Math.min(1.0, number*scale));
    }

    // The units of the width and the height of the svg element, in points. A
    // number without a unit is in the user unit of the file, which PDFjet draws
    // as a point, and so is a number in px.
    static final String[] UNITS = {"px", "pt", "pc", "in", "mm", "cm"};
    static final float[] POINTS = {1f, 1f, 12f, 72f, 72f/25.4f, 72f/2.54f};

    // The units of a length in an SVG file, in its user units, of which an inch
    // has 96.
    private static final String[] USER_UNITS = {"px", "pt", "pc", "in", "mm", "cm", "Q"};
    private static final float[] USER_SIZES = {
            1f, (float) (96.0/72.0), 16f, 96f, (float) (96.0/25.4), (float) (96.0/2.54), (float) (96.0/101.6)};

    // Reads a length in user units, with or
    // without a unit; an empty value is 0, as an omitted attribute. It returns
    // null for a length it cannot read.
    static Float parseLength(String value) {
        value = trim(value);
        float scale = 1f;
        for (int i = 0; i < USER_UNITS.length; i++) {
            if (value.endsWith(USER_UNITS[i])) {
                value = trim(value.substring(0, value.length() - USER_UNITS[i].length()));
                scale = USER_SIZES[i];
                break;
            }
        }
        if (value.isEmpty()) {
            return 0f*scale;
        }
        float number;
        try {
            number = (float) parseNumber(value, true);
        } catch (NumberFormatException e) {
            return null;
        }
        if (Float.isInfinite(number) || Float.isNaN(number)) {
            return null;
        }
        return number*scale;
    }

    // Reads a length of the element, in user units: a percentage is of the whole,
    // and an em, an ex and a rem are of the font size. It returns null for one it
    // cannot read, or that is not finite as a float.
    Double length(String value, double whole) {
        return length(value, whole, this.fontSize);
    }

    // The same for a font size.
    static Double length(String value, double whole, float fontSize) {
        value = trim(value);
        double unit;
        int size;
        if (value.endsWith("%")) {
            unit = whole/100.0;
            size = 1;
        } else if (value.endsWith("rem")) {
            unit = 16.0;
            size = 3;
        } else if (value.endsWith("em")) {
            unit = (double) fontSize;
            size = 2;
        } else if (value.endsWith("ex")) {
            unit = ((double) fontSize)/2.0;
            size = 2;
        } else {
            Float length = parseLength(value);
            return (length == null || value.isEmpty() || Float.isInfinite(length)) ? null : (Double) (double) length;
        }
        try {
            double length = parseNumber(trim(value.substring(0, value.length() - size)), false)*unit;
            return (Double.isNaN(length) || Math.abs(length) > Float.MAX_VALUE) ? null : (Double) length;
        } catch (NumberFormatException e) {
            return null;
        }
    }

    // Returns what a percentage that is neither of a width nor of a height is of:
    // the diagonal of the viewport over the square root of 2.
    double diagonal() {
        double w = viewport[0];
        double h = viewport[1];
        return Math.sqrt(w*w + h*h)/Math.sqrt(2.0);
    }

    // Reads a coordinate or a size of a shape, and returns 0 for one it
    // cannot read, a percentage among them.
    static double parseCoordinate(String value) {
        Float length = parseLength(value);
        if (length == null || trim(value).endsWith("%")) {
            return 0.0;
        }
        return (double) length;
    }

    // Reads a list of numbers, as the points of a polygon or the arguments of
    // a transform are written: separated by white space or a comma, or by
    // nothing where a sign or a second point starts the next one. It returns
    // null for a list with a number it cannot read.
    static double[] parseNumbers(String text) {
        List<Double> numbers = new ArrayList<Double>();
        StringBuilder buf = new StringBuilder();
        for (int i = 0; i < text.length(); i++) {
            char ch = text.charAt(i);
            if (isSVGSpace(ch) || ch == ',') {
                if (!flush(buf, numbers)) {
                    return null;
                }
            } else if ((ch == '-' || ch == '+') && !afterExponent(buf) ||
                    ch == '.' && buf.indexOf(".") >= 0) {
                if (!flush(buf, numbers)) {
                    return null;
                }
                buf.append(ch);
            } else {
                buf.append(ch);
            }
        }
        if (!flush(buf, numbers)) {
            return null;
        }
        double[] list = new double[numbers.size()];
        for (int i = 0; i < list.length; i++) {
            list[i] = numbers.get(i);
        }
        return list;
    }

    // Adds the number in the buffer, if any, to the list, and empties the
    // buffer; it returns false for a number it cannot read.
    private static boolean flush(StringBuilder buf, List<Double> numbers) {
        if (buf.length() == 0) {
            return true;
        }
        String text = buf.toString();
        buf.setLength(0);
        double number;
        try {
            number = parseNumber(text, false);
        } catch (NumberFormatException e) {
            return false;
        }
        if (Double.isInfinite(number) || Double.isNaN(number)) {
            return false;
        }
        numbers.add(number);
        return true;
    }

    // Returns true when the number so far ends with the e of an exponent, so
    // that the sign of the exponent belongs to it.
    private static boolean afterExponent(StringBuilder buf) {
        if (buf.length() == 0) {
            return false;
        }
        char last = buf.charAt(buf.length() - 1);
        return last == 'e' || last == 'E';
    }

    // The white space of SVG 1.1 section 8.3.9, which is the white space of XML.
    private static boolean isSVGSpace(char ch) {
        return ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r';
    }

    // Reads a number as the Go port does, with strconv.ParseFloat: no white
    // space around it and no suffix, as Java's parser takes, and inf,
    // infinity and nan in any case, as Java's does not. A number too large
    // for a float, or a double, throws; the infinity it names does not.
    static double parseNumber(String text, boolean single) {
        int start = (text.startsWith("+") || text.startsWith("-")) ? 1 : 0;
        String name = asciiLower(text.substring(start));
        if (name.equals("inf") || name.equals("infinity")) {
            return text.startsWith("-") ? Double.NEGATIVE_INFINITY : Double.POSITIVE_INFINITY;
        }
        if (start == 0 && name.equals("nan")) {
            return Double.NaN;
        }
        if (text.isEmpty() || "fFdD".indexOf(text.charAt(text.length() - 1)) >= 0) {
            throw new NumberFormatException("\"" + text + "\" is not a number");
        }
        // Only a number written in decimal: a hexadecimal number, as 0x1p3, or
        // one with underscores, as 1_000, is none of SVG's, and C# did not
        // read them (review of 17 October 2026)
        for (int i = 0; i < text.length(); i++) {
            if ("0123456789.eE+-".indexOf(text.charAt(i)) < 0) {
                throw new NumberFormatException("\"" + text + "\" is not a number");
            }
        }
        double number = single ? Float.parseFloat(text) : Double.parseDouble(text);
        if (Double.isInfinite(number)) {
            throw new NumberFormatException("\"" + text + "\" is out of range");
        }
        return number;
    }

    // Returns the text with the letters A to Z in lower case, and no other.
    private static String asciiLower(String text) {
        StringBuilder buf = new StringBuilder(text.length());
        for (int i = 0; i < text.length(); i++) {
            char ch = text.charAt(i);
            buf.append((ch >= 'A' && ch <= 'Z') ? (char) (ch + ('a' - 'A')) : ch);
        }
        return buf.toString();
    }

    // Returns the text in lower case, a code point at a time, whatever the
    // locale, as the Go port's strings.ToLower does.
    static String toLower(String text) {
        StringBuilder buf = new StringBuilder(text.length());
        int i = 0;
        while (i < text.length()) {
            int codePoint = text.codePointAt(i);
            buf.appendCodePoint(Character.toLowerCase(codePoint));
            i += Character.charCount(codePoint);
        }
        return buf.toString();
    }

    // Returns true for the white space of Unicode, as the Go port's
    // unicode.IsSpace does, which String.trim does not take.
    static boolean isSpace(char ch) {
        return Util.isSpace(ch);
    }

    // Returns the text without the white space at its ends.
    static String trim(String text) {
        int start = 0;
        int end = text.length();
        while (start < end && isSpace(text.charAt(start))) {
            start++;
        }
        while (end > start && isSpace(text.charAt(end - 1))) {
            end--;
        }
        return text.substring(start, end);
    }

    // Returns the words of the text, separated by white space.
    static List<String> fields(String text) {
        List<String> fields = new ArrayList<String>();
        int start = -1;
        for (int i = 0; i <= text.length(); i++) {
            if (i == text.length() || isSpace(text.charAt(i))) {
                if (start >= 0) {
                    fields.add(text.substring(start, i));
                    start = -1;
                }
            } else if (start < 0) {
                start = i;
            }
        }
        return fields;
    }

    // The matrices of transforms are [a b c d e f], which take x, y to
    // a*x + c*y + e, b*x + d*y + f, as SVG writes them.
    static final double[] IDENTITY = {1, 0, 0, 1, 0, 0};

    // Returns true for the identity, compared as numbers, so that -0 is 0.
    static boolean isIdentity(double[] m) {
        return m[0] == 1.0 && m[1] == 0.0 && m[2] == 0.0 && m[3] == 1.0 && m[4] == 0.0 && m[5] == 0.0;
    }

    // Returns a sine, a cosine or a tangent to 14 decimals: the last bits are not
    // the same in every language and on every computer, and may say whether what a
    // transform makes flat has a size at all.
    static double steady(double value) {
        return Math.floor(value*1e14 + 0.5) / 1e14;
    }

    // Returns the transform that is n, then m.
    static double[] multiply(double[] m, double[] n) {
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
    // grad, rad and turn. The transform attribute, which is read with no viewport,
    // has numbers alone. It returns null for a list PDFjet cannot read, which is
    // drawn as if the element had none.
    static double[] parseTransform(String text, double[] viewport) {
        double[] matrix = IDENTITY;
        String rest = trim(text);
        int next = 0;   // Where the next transform is: the rest was copied for each
        while (next < rest.length()) {
            int open = rest.indexOf('(', next);
            int end = rest.indexOf(')', next);
            if (open < 0 || end < open) {
                return null;
            }
            String name = trim(rest.substring(next, open));
            double[] args = parseArguments(name, rest.substring(open + 1, end), viewport);
            if (args == null) {
                return null;
            }
            next = afterSpaces(rest, end + 1);
            if (next < rest.length() && rest.charAt(next) == ',') {
                next = afterSpaces(rest, next + 1);
                if (next == rest.length()) {
                    return null;
                }
            }
            if (viewport == null && (name.endsWith("Y") && !name.equals("skewY")
                    || name.equals("translateX") || name.equals("scaleX") || name.equals("skew"))) {
                return null;
            }
            double[] m = matrixOf(name, args);
            if (m == null) {
                return null;
            }
            matrix = multiply(matrix, m);
        }
        return matrix;
    }

    // Returns where the text goes on after the white space at the index.
    private static int afterSpaces(String text, int index) {
        while (index < text.length() && isSVGSpace(text.charAt(index))) {
            index++;
        }
        return index;
    }

    // Returns the matrix of a function of a transform, or null for one it cannot
    // read.
    private static double[] matrixOf(String name, double[] args) {
        int count = args.length;
        switch (name) {
        case "matrix":
            return (count == 6) ? args : null;
        case "translate":
            if (count == 2) {
                return new double[] {1, 0, 0, 1, args[0], args[1]};
            }
            return (count == 1) ? new double[] {1, 0, 0, 1, args[0], 0} : null;
        case "translateX":
            return (count == 1) ? new double[] {1, 0, 0, 1, args[0], 0} : null;
        case "translateY":
            return (count == 1) ? new double[] {1, 0, 0, 1, 0, args[0]} : null;
        case "scale":
            if (count == 2) {
                return new double[] {args[0], 0, 0, args[1], 0, 0};
            }
            return (count == 1) ? new double[] {args[0], 0, 0, args[0], 0, 0} : null;
        case "scaleX":
            return (count == 1) ? new double[] {args[0], 0, 0, 1, 0, 0} : null;
        case "scaleY":
            return (count == 1) ? new double[] {1, 0, 0, args[0], 0, 0} : null;
        case "rotate":
            if (count != 1 && count != 3) {
                return null;
            }
            double angle = turn(args[0]);
            double cos = steady(Math.cos(angle));
            double sin = steady(Math.sin(angle));
            double[] m = {cos, sin, -sin, cos, 0, 0};
            if (count == 3) {
                m = multiply(new double[] {1, 0, 0, 1, args[1], args[2]},
                        multiply(m, new double[] {1, 0, 0, 1, -args[1], -args[2]}));
            }
            return m;
        case "skewX":
        case "skewY":
        case "skew":
            if (count == 0 || Math.abs(args[0]) % 180.0 == 90.0 || Math.abs(args[count - 1]) % 180.0 == 90.0) {
                return null;    // A skew of 90 degrees flattens everything: not a transform
            }
            if (count == 1 && name.equals("skewY")) {
                return new double[] {1, steady(Math.tan(turn(args[0]))), 0, 1, 0, 0};
            } else if (count == 1) {
                return new double[] {1, 0, steady(Math.tan(turn(args[0]))), 1, 0, 0};
            } else if (count == 2 && name.equals("skew")) {
                return new double[] {1, steady(Math.tan(turn(args[1]))), steady(Math.tan(turn(args[0]))), 1, 0, 0};
            }
            return null;
        default:
            return null;
        }
    }

    // Returns the radians of an angle of a transform.
    private static double turn(double degrees) {
        return degrees*Math.PI/180.0;
    }

    // Reads the arguments of a function of a transform: numbers, or, for those of
    // CSS, lengths and angles with their units. It returns null for ones it
    // cannot read.
    private static double[] parseArguments(String name, String text, double[] viewport) {
        if (viewport == null) {
            boolean[] valid = {false};
            double[] args = SVG.readPoints(text, valid);
            return valid[0] ? args : null;
        }
        double[] args = parseNumbers(text);
        if (args != null) {
            return args;
        }
        List<String> fields = new ArrayList<String>();
        for (int i = 0, start = 0; i <= text.length(); i++) {
            if (i == text.length() || text.charAt(i) == ',' || isSVGSpace(text.charAt(i))) {
                if (i > start) {
                    fields.add(text.substring(start, i));
                }
                start = i + 1;
            }
        }
        args = new double[fields.size()];
        for (int i = 0; i < args.length; i++) {
            Double value = null;
            if (name.startsWith("translate")) {
                double whole = (i == 1 || name.equals("translateY")) ? viewport[1] : viewport[0];
                value = length(fields.get(i), whole, 16f);
            } else if (name.startsWith("skew") || name.equals("rotate") && i == 0) {
                value = parseAngle(fields.get(i));
            } else if (name.startsWith("scale")) {
                value = SVGGradient.fraction(fields.get(i), Double.NaN);
            }
            if (value == null || Double.isNaN(value)) {
                return null;
            }
            args[i] = value;
        }
        return args;
    }

    // Returns the transform about the transform-origin.
    double[] transformed() {
        if (origin == null || origin.isEmpty() || isIdentity(transform)) {
            return transform;
        }
        double[] at = originOf(origin);
        return multiply(new double[] {1.0, 0.0, 0.0, 1.0, at[0], at[1]},
                multiply(transform, new double[] {1.0, 0.0, 0.0, 1.0, -at[0], -at[1]}));
    }

    // Returns the point of the transform-origin, 0, 0 for one it cannot read: one
    // or two lengths or percentages of the viewport, or words.
    double[] originOf(String value) {
        List<String> fields = (value == null) ? new ArrayList<String>() : fields(value);
        if (fields.isEmpty() || fields.size() > 3) {
            return new double[] {0.0, 0.0};
        }
        String first = fields.get(0);
        String second = (fields.size() > 1) ? fields.get(1) : "center";
        if (first.equals("top") || first.equals("bottom") || second.equals("left") || second.equals("right")) {
            String across = second;
            second = first;
            first = across;
        }
        Double x = length(ofWord(first), viewport[0]);
        Double y = length(ofWord(second), viewport[1]);
        return (x == null || y == null) ? new double[] {0.0, 0.0} : new double[] {x, y};
    }

    // Returns the percentage that a word of a transform-origin is, or the value.
    private static String ofWord(String value) {
        switch (value) {
        case "left":
        case "top":
            return "0%";
        case "center":
            return "50%";
        case "right":
        case "bottom":
            return "100%";
        default:
            return value;
        }
    }
}   // End of SVGState.java
