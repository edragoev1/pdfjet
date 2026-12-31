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
import java.util.Collections;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;

/**
 * Used to embed SVG images in the PDF document.
 *
 * It draws the path, rect, circle, ellipse, line, polyline and polygon
 * elements, in groups or not, with their transforms, and the fill, stroke,
 * stroke-width, stroke-dasharray, stroke-dashoffset, fill-rule, stroke-linecap,
 * stroke-linejoin, stroke-miterlimit, opacity, fill-opacity, stroke-opacity,
 * visibility, paint-order, clip-path, mask and markers they have or inherit, as
 * attributes, in a style attribute or in the rules of a style element, wherever
 * it is, for the names of elements, ids, classes and *, one or several
 * together, in others or, with &gt;, directly in them; an &#64;media and the
 * like are left out, and so is a value of a property of more than 4096 bytes.
 * It draws the elements a use element names, a symbol at the size of the use, a
 * nested svg at its x, y and viewBox, the first child of a switch that it can
 * draw and whose systemLanguage has the language of the PDF, which is known
 * when the image is drawn, and, of any element, one whose systemLanguage has
 * that language or that has none, and text and tspan elements with their x, y,
 * dx, dy, font-size, font-weight, text-anchor and dominant-baseline, in the
 * font set with setFont and setBoldFont, or else in the fonts PDFjet carries,
 * embedded: IBM Plex Sans for sans-serif and the like, IBM Plex Serif for
 * serif, Cascadia Mono for monospace, and Arimo, Tinos and Cousine for
 * Helvetica and Arial, Times and Courier, in the face of the weight CSS matches to the
 * font-weight, upright or italic, as the font-family, font-weight and
 * font-style of the text ask. A linearGradient or radialGradient fill or stroke
 * is drawn as a gradient of the PDF, a shading, with its stops, gradientUnits,
 * gradientTransform, spreadMethod and the attributes and stops it takes by
 * href; stops of different opacities fade it, through a soft mask (opaque in
 * PDF/A-1, which has no transparency). The stroke of a text is drawn as a
 * gradient in a soft mask, and in PDF/A-1 in the mean color of the stops. The
 * width, height, viewBox and preserveAspectRatio of the svg element give the
 * size of the image, and what is drawn outside it is cut off, as a browser
 * does, and so is what a symbol, a marker or a nested svg draws outside its
 * viewport, unless its overflow is visible or auto. A width or height in px, or
 * with no unit, is that many points, where a browser draws a px as three
 * quarters of a point: a 24 px icon is 24 points wide, as in earlier releases.
 * A size in in, mm, cm, pt or pc is exact, so use one of those when the printed
 * size matters. A clipPath clips with its shapes and its text elements, in its
 * units and inside its own clip-path. One that a single path of a PDF cannot
 * hold, as of shapes of different rules, is drawn as a soft mask, and in
 * PDF/A-1, which has none, by the nonzero rule. A mask fades what its element
 * draws, as one group, by the luminosity or, with a mask-type or mask-mode of
 * alpha, the alpha of what is in it, in its maskUnits, maskContentUnits and
 * color-interpolation; PDF/A-1 has no transparency, so there the element is
 * drawn whole. A pattern fills or strokes as a tiling pattern of the PDF, with
 * its units, transform, viewBox and what it takes by href; the stroke of a text
 * is drawn in the mean color of the pattern in PDF/A-1, and tiles of less than
 * a tenth of a point are not drawn. An image draws the PNG, JPEG, BMP, WebP or SVG
 * picture that is in the file itself, a data URL: PDFjet does not open the
 * files and addresses an SVG names. A picture with transparency is refused in
 * PDF/A-1, as an Image is. An opacity fades what an element draws as one group
 * too, the fill and the stroke of a shape together. A textPath places the
 * letters of its text along the path its href names, or that of its path
 * attribute, by its startOffset and its side, and those past the ends of the
 * path are not drawn. A filter draws with all the steps of SVG, and so do the
 * functions of a filter property, such as drop-shadow, blur, grayscale and
 * sepia. Shadows, blurs, blends and changes of color leave the shapes shapes,
 * the texts texts and a JPEG as it is in the file, with a picture under or over
 * them for what is blurred. The other steps, such as feTurbulence,
 * feDiffuseLighting, feConvolveMatrix and feDisplacementMap, make a picture of
 * what the element draws, of 72 to 360 pixels to the inch, in which a JPEG is
 * not drawn: an element that needs one there is drawn without its filter.
 * PDF/A-1 has no transparency, so there a filter that needs it is left out, and
 * the element drawn. An image with more filters than can be drawn in some
 * seconds has coarser ones, and then the PDF is not completed. The
 * mix-blend-mode of an element mixes it with what is under it in the image, not
 * with what is on the page under the image, and up to the element it is in that
 * has an opacity, a clip-path, a mask, a filter, a blend mode or the isolation
 * isolate, as in a browser; plus-lighter, and the blend mode of a tspan, are
 * not drawn, what a filter blurs in its own colors is blurred without blend
 * modes, and PDF/A-1 has none. It throws for a file that nests what it draws
 * more than 48 deep, or that draws more than 4,000,000 path operations again,
 * by use elements, markers, clip paths and masks, or reads more than 20,000,000
 * characters of attributes again for them, or whose PNG, BMP and WebP pictures have
 * more than 50,000,000 pixels.
 */
public class SVGImage implements Drawable {
    // Of SVGReader, which counts what it draws
    static final int MAX_DEPTH = SVGReader.MAX_DEPTH;

    // How many clip paths of elements in each other are drawn in PDF/A-1.
    private static final int MAX_FLATS = 16;
    // The stroke-miterlimit of SVG, unless given.
    static final float MITER_LIMIT = 4f;

    float x = 0f;
    float y = 0f;
    float w = 0f;       // SVG width
    float h = 0f;       // SVG height
    String viewBox = "";
    String preserveAspectRatio = "";
    boolean inUnits = false;    // A size in a unit such as mm, and no viewBox
    boolean hasUnits = false;   // Its width or its height is in a unit

    List<SVGPath> paths = new ArrayList<SVGPath>();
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

    double scaled = 1.0;        // How much larger scaleBy made it
    List<SVGPath> clipShapes = new ArrayList<SVGPath>();    // The clip paths of the image
    List<SVGReader.Switch> switches = new ArrayList<SVGReader.Switch>();
    // The pieces of the shadings of its gradients, SVGGradient.MAX_IMAGE_PIECES at most
    final int[] shadingPieces = {0};
    private final int[] drawnPieces = {0};      // The same, with those of its texts, as it is drawn
    // What its patterns draw, whose paths are among the clip paths, and the
    // forms of those drawn since drawOn
    final List<SVGPattern.Tile> tiles = new ArrayList<SVGPattern.Tile>();
    private Map<SVGPattern.Tile, PageForm> drawnTiles = new IdentityHashMap<SVGPattern.Tile, PageForm>();
    boolean inTile = false;     // A tile is being drawn, which can be outside the image
    private int flats = 0;      // The clip paths in each other that are being drawn in PDF/A-1
    boolean noPixels = false;   // It is drawn in PDF/A-1, which has no transparency
    int outerClips = 0;         // The clip paths of what a filter draws, not of each thing in it
    float[] reach = {0f, 0f};   // How far outside the image what filters move into it is
    // What the filters draw, once it is drawn, the pictures of them, and what
    // SVGRaster.MAX_WORK limits
    Map<SVGPath, List<SVGFilterDraw.Part>> filtered = null;
    Map<String, ImageData> filterPictures = null;
    long filterWork = 0;
    Map<SVGFilterDraw.ElementFilter, SVGBox> filterExtents = null;  // Of what the filters of the elements draw
    // The new colors that filters give what is drawn, and the texts in them,
    // placed as the others are
    SVGRecolor recolorings = null;
    List<SVGPath> recoloredTexts = new ArrayList<SVGPath>();
    // The patterns of the texts that are drawn as pixels, the colors of the
    // gradients and the pixels of the pictures that filters draw
    Map<List<Object>, SVGPattern.Fill> textPatterns = null;
    Map<SVGRaster.GradientKey, SVGRaster.GradientTable> gradientTables = null;
    Map<ImageData, SVGPixels.Samples> samples = null;

    /**
     * Used to embed SVG images in the PDF document.
     *
     * @param filePath the file path.
     * @throws Exception if exception occurred.
     */
    @SuppressWarnings("this-escape")    // To its reader, which calls nothing that can be overridden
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
    @SuppressWarnings("this-escape")    // To its reader, which calls nothing that can be overridden
    public SVGImage(InputStream stream) throws Exception {
        read(stream);
    }

    // The image of an SVG file in an image element of another, whose reader
    // reads it.
    SVGImage() {
    }

    private void read(InputStream stream) throws Exception {
        XMLNode document;
        try {
            document = XMLParser.parseSkippingDoctype(stream);
        } catch (XMLException e) {
            throw new Exception("parsing SVG: " + e.getMessage(), e);
        }
        SVGReader reader = new SVGReader(document, this);
        reader.draw(document, false);
        if (reader.blended) {   // With what is in the image, not with the page under it
            isolate(0);
        }
        processPaths(paths);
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
    void isolate(int before) {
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
    boolean blend(BlendMode mode, int before) {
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

    // Fades what an element drew, the paths since before, by its opacity: more
    // than one as one group, so that shapes that overlap fade as one, and one by
    // its own. A shape with a fill and a stroke is one here, and its stroke shows
    // half of the fill under it: a group for each would make a chart of
    // thousands of circles several times larger.
    void fade(float opacity, int before) {
        int painted = paintedSince(before).size();
        if (painted > 1 || painted == 1 && overlapsSince(before)) {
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
                fadeRuns(path.text.runs, opacity);
                if (path.text.all != null) {    // Which the runs are made of again for a language
                    fadeRuns(path.text.all, opacity);
                }
            }
        }
    }

    // Makes the runs as opaque as the opacity.
    private static void fadeRuns(List<SVGText.Run> runs, float opacity) {
        for (SVGText.Run run : runs) {
            run.fillAlpha *= opacity;
            run.strokeAlpha *= opacity;
            if (!run.lines.isEmpty()) {
                run.lines = SVGText.Line.copyOf(run.lines);     // Which the runs of a text share
                for (SVGText.Line line : run.lines) {
                    line.alpha *= opacity;
                }
            }
        }
    }

    // Returns true when what was drawn since is a shape whose stroke would show
    // its fill under it once both are faded. One whose fill and stroke are opaque
    // does not: a PDF fades what it fills and strokes at once as one.
    private boolean overlapsSince(int before) {
        for (SVGPath path : paths.subList(before, paths.size())) {
            if (path.group != null) {
                continue;
            }
            if (path.text != null) {
                if (path.text.overlaps()) {
                    return true;
                }
                continue;
            }
            if (path.fill == Color.transparent || path.stroke == Color.transparent || path.knocks) {
                continue;
            }
            if (!paintsAtOnce(path) || isUneven() || path.fillAlpha < 1f || path.strokeAlpha < 1f) {
                return true;
            }
            path.knocks = true;
        }
        return false;
    }

    // Returns true when the viewBox of the file may be stretched more in one
    // direction than in the other, which makes every pen uneven.
    private boolean isUneven() {
        return !viewBox.isEmpty() && SVGState.trim(preserveAspectRatio).startsWith("none");
    }

    // Returns true when one operator can fill and stroke the path.
    private static boolean paintsAtOnce(SVGPath path) {
        return !path.strokeFirst && path.pen == null && path.gradient == null && path.strokeGradient == null
                && path.pattern == null && path.strokePattern == null && !path.nonScaling;
    }

    // Returns the path of an element that is drawn as one group.
    static SVGPath newGroup(List<SVGPath> group) {
        SVGPath path = new SVGPath();
        path.operations = new ArrayList<PathOp>();
        path.group = group;
        return path;
    }

    private static boolean hasText(List<SVGPath> paths) {
        for (SVGPath path : paths) {
            if (path.text != null) {
                return true;
            }
        }
        return false;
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
        String primary = SVGReader.primaryLanguage(language);
        for (SVGReader.Switch choice : switches) {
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
                SVGPath masked = path.clone();
                masked.group = chosen(path.group);
                if (path.mask != null) {    // None is not an empty one, which hides the group
                    masked.mask = chosen(path.mask);
                }
                path = masked;
            }
            chosen.add(path);
        }
        return chosen;
    }

    // The step that takes the colors of sRGB to linear RGB.
    private static final List<SVGRecolor.Step> TO_LINEAR = Collections.singletonList(toLinear());

    private static SVGRecolor.Step toLinear() {
        int[] table = new int[256];
        for (int i = 0; i < table.length; i++) {
            table[i] = (SVGFilter.LINEARIZED[i] + 128)/257;
        }
        return SVGRecolor.Step.of(null, new int[][] {table, table, table}, false);
    }

    // Returns what the mask of the path draws, in linear RGB, whose luminance is
    // the mask then, when it says so.
    List<SVGPath> maskOf(SVGPath path) {
        return path.maskLinear ? recoloring(TO_LINEAR).paths(path.mask) : path.mask;
    }

    // How far the control points of the cubic curve that draws a quarter of a
    // circle are from its ends, for a radius of 1.
    static final double KAPPA = 0.5522847498307936;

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
    static final float PIXEL = 0.75f;

    // Returns true when the length has a unit that is not a pixel.
    static boolean hasUnit(String value) {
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
    static float parseLength(String value) {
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

    // The same for a length that may be in the units of the font size of the svg
    // element.
    static float rootLength(SVGState state, String value) {
        if (SVGReader.isInFontUnits(value)) {
            Double length = state.length(value, 0.0);
            return (length == null) ? 0f : (float) (double) length;
        }
        return parseLength(value);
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
        if (!FastFloat.isWritable(w) || !FastFloat.isWritable(h)) {
            throw new Exception(
                    "The SVG is too large: its width and height have to be numbers below 2147483648.");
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
        float fittedScale = (float) Math.sqrt(((double) sx)*((double) sy));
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
            float strokeScale = fittedScale;
            if (path.nonScaling) {
                strokeScale = hasUnits ? PIXEL : 1f;
            } else if (fitted[0] != fitted[3] && path.stroke != Color.transparent) {
                double[] pen = {1, 0, 0, 1, 0, 0};
                if (path.pen != null) {
                    pen = new double[] {path.pen[0], path.pen[1], path.pen[2], path.pen[3], 0, 0};
                }
                path.pen = strokePen(SVGState.multiply(new double[] {fitted[0], 0, 0, fitted[3], 0, 0}, pen));
            }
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

    // Returns the box of the paths taken by the matrix, with their strokes or
    // without.
    SVGBox extent(List<SVGPath> paths, double[] m, boolean strokes) {
        return new SVGFilterDraw(this).extent(paths, m, strokes);
    }

    // Has what the filters draw made again when it is drawn next.
    void forgetFilters() {
        filtered = null;
        recolorings = null;
        gradientTables = null;
        samples = null;
        textPatterns = null;
        filterExtents = null;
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
        double[] larger = {f, 0, 0, f, 0, 0};
        for (SVGPattern.Tile tile : tiles) {
            tile.matrix = SVGState.multiply(larger, tile.matrix);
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
                    gradient.matrix = SVGState.multiply(larger, gradient.matrix);
                }
            }
            path.transformPaints(larger);
            for (PathOp op : path.operations) {
                op.x1 *= factor;
                op.y1 *= factor;
                op.x2 *= factor;
                op.y2 *= factor;
                op.x *= factor;
                op.y *= factor;
            }
        }
        this.scaled *= f;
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
    // monospace family or Courier, the bold italic or italic one for italic text, the
    // bold one for a weight of 600 or more, each when it is set, or else the
    // one of setFont; with none set, the face of the fonts PDFjet carries of
    // its family, weight and style, from resources/fonts or the jar; when it
    // is in neither, it throws: the text is never drawn in a core font.
    Font fontOf(SVGText.Run run, Page page) {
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
        if (!page.canHold(path.strokeWidth)) {
            return false;
        }
        if (path.stroke != Color.transparent && path.dashArray != null) {
            for (float length : path.dashArray) {
                if (!page.canHold(length)) {
                    return false;
                }
            }
            if (!page.canHold(dashPhase(path))) {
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
                    if (run.clips() && (!page.canHold(run.fontSize)
                            || !piecesAreWritable(textPieces(part.text, run, page), page))) {
                        return false;
                    }
                }
            }
        }
        return true;
    }

    // Returns true when a PDF can hold the matrices of the text.
    private static boolean piecesAreWritable(List<SVGText.Piece> pieces, Page page) {
        for (SVGText.Piece piece : pieces) {
            for (float value : piece.matrix) {
                if (!page.canHold(value)) {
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
        boolean miter = stroke && path.lineJoin == JoinStyle.MITER && path.miterLimit != MITER_LIMIT;
        boolean dash = stroke && path.dashArray != null;
        boolean state = alpha || lineCap || lineJoin || miter || dash || path.clips != null;
        if (state) {
            page.saveGraphicsState();
            clip(path.clips, page);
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

        if (fill && stroke && paintsAtOnce(path)
                && (path.knocks || path.fillAlpha == 1f && path.strokeAlpha == 1f)) {
            page.setBrushColor(path.fill);
            page.setPenColor(path.stroke);
            page.setPenWidth(path.strokeWidth);
            appendPath(page, path.operations, true);
            page.append(path.evenOdd ? "B*\n" : "B\n");
            if (state) {
                page.restoreGraphicsState();
            }
            return;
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
                    strokePath(path, page);
                };
                if (path.strokePattern != null) {
                    // A tiling is drawn with the alpha of a fill, whatever it strokes
                    boolean own = alpha && path.strokeAlpha != path.fillAlpha;
                    if (own) {
                        page.saveGraphicsState();
                        page.setGraphicsState(new GraphicsState().setAlphaNonStroking(path.strokeAlpha)
                                .setAlphaStroking(path.strokeAlpha));
                    }
                    paintPattern(path.strokePattern, page, true, paint);
                    if (own) {
                        page.restoreGraphicsState();
                    }
                } else {
                    paintGradient(path.strokeGradient, page, true, paint);
                }
            } else if (strokePass && stroke) {
                page.setPenColor(path.stroke);
                page.setPenWidth(path.strokeWidth);
                // Z closes a subpath, and the path is stroked once, all of its
                // subpaths together, as SVG strokes it.
                strokePath(path, page);
            }
        }

        if (state) {
            page.restoreGraphicsState();
        }
    }

    // Strokes the path, with a pen that is not round when the transform of its
    // element is not as large across as it is down.
    private void strokePath(SVGPath path, Page page) {
        if (path.pen != null) {
            // The pen is that of the matrix, and the path goes through its inverse
            double[] m = {path.pen[0], path.pen[1], path.pen[2], path.pen[3], 0.0, 0.0};
            double[] inverse = SVGGradient.inverse(m);
            if (inverse != null) {
                List<PathOp> operations = SVGReader.copyOf(path.operations);
                transform(inverse, operations);
                double left = (double) this.x;
                double top = (double) page.height - (double) this.y;
                float x = (float) (left - m[0]*left + m[2]*top);
                float y = (float) (top + m[1]*left - m[3]*top);
                if (areWritable(operations, page) && page.canHold(x) && page.canHold(y)) {
                    page.saveGraphicsState();
                    for (double value : new double[] {m[0], -m[1], -m[2], m[3]}) {
                        page.appendPrecise((float) value);
                        page.append(' ');
                    }
                    page.append(x);
                    page.append(' ');
                    page.append(y);
                    page.append(" cm\n");
                    appendPath(page, operations, true);
                    page.strokePath();
                    page.restoreGraphicsState();
                    return;
                }
            }
        }
        appendPath(page, path.operations, true);
        page.strokePath();
    }

    // Returns the matrix of the pen of a stroke under the transform, of the area
    // of a round one, or null for one that is round.
    static double[] strokePen(double[] m) {
        double across = m[0]*m[0] + m[1]*m[1];
        double down = m[2]*m[2] + m[3]*m[3];
        double skew = m[0]*m[2] + m[1]*m[3];
        double scale = Math.sqrt(Math.abs(m[0]*m[3] - m[1]*m[2]));
        if (Math.abs(across - down) <= 0.02*(across + down) && Math.abs(skew) <= 0.01*(across + down)
                || !(scale > 1e-3*Math.sqrt(across + down))) {
            return null;
        }
        return new double[] {m[0]/scale, m[1]/scale, m[2]/scale, m[3]/scale};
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
        if (path.flat != null && page.pdf.isPDFA1()) {
            // Which allows 28 graphics states inside each other: deeper ones are not clipped
            if (flats >= MAX_FLATS) {
                drawContent(path, page);
                return;
            }
            flats++;
            page.saveGraphicsState();
            int outer = outerClips;
            outerClips = 0;     // It is none of the clip paths of what a filter draws
            clip(Collections.singletonList(path.flat), page);
            outerClips = outer;
            drawContent(path, page);
            page.restoreGraphicsState();
            flats--;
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
            int outer = outerClips;
            outerClips = 0;     // The paths of a mask have its clip paths alone
            page.beginForm();
            drawPaths(maskOf(path), page);
            outerClips = outer;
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
    // a pattern draws, which its tiling puts in the image, more than a page. It
    // returns null for one a PDF cannot hold.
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
        box[0] -= reach[0];
        box[1] -= reach[1];
        box[2] += reach[0];
        box[3] += reach[1];
        for (float v : box) {
            if (!page.canHold(v)) {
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
            if (!page.canHold(v)) {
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
        clip(path.clips, page);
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
        if (f.tile.paths.isEmpty() || f.cell[2]*SVGGradient.hypot(m[0], m[1]) < SVGPattern.MIN_TILE
                || f.cell[3]*SVGGradient.hypot(m[2], m[3]) < SVGPattern.MIN_TILE) {
            return;
        }
        double[] t = f.tile.matrix;
        double[] inverse = SVGGradient.inverse(t);
        if (inverse == null) {
            return;
        }
        m = SVGState.multiply(m, inverse);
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
                if (!page.canHold(v)) {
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
            int clips = outerClips;
            inTile = true;
            outerClips = 0;
            try {
                float[] tileBox = formBox(page);
                page.beginForm();
                if (!page.pdf.isPDFA1()) {
                    // The opacity of the shape is that of the tiling, not of the tile too
                    page.setGraphicsState(new GraphicsState());
                }
                drawPaths(drawn, page);
                content = page.endForm(tileBox, "");
            } finally {
                inTile = outer;
                outerClips = clips;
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
            if (!page.canHold(v)) {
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
        boolean near = page.pdf.isPDFA1();
        for (PathOp op : operations) {
            if (op.cmd == 'M') {
                page.moveTo(atX(op.x, near), atY(op.y, near, page));
            } else if (op.cmd == 'L') {
                page.lineTo(atX(op.x, near), atY(op.y, near, page));
            } else if (op.cmd == 'C') {
                page.curveTo(
                    atX(op.x1, near), atY(op.y1, near, page),
                    atX(op.x2, near), atY(op.y2, near, page),
                    atX(op.x, near), atY(op.y, near, page));
            } else if (op.cmd == 'Z' && close) {
                page.append("h\n");
            }
        }
    }

    // Return where a point of the image is on the page, near it in PDF/A-1, whose
    // numbers are up to 32767.
    private float atX(float px, boolean near) {
        px += x;
        return near ? Math.max(-32000f, Math.min(32000f, px)) : px;
    }

    private float atY(float py, boolean near, Page page) {
        py += y;
        return near ? Math.max(-32000f + page.height, Math.min(32000f, py)) : py;
    }

    // Clips what is drawn next to the clip paths, each in turn, but for those of
    // what a filter draws.
    void clip(List<SVGPath> clips, Page page) {
        if (clips == null) {
            return;
        }
        for (SVGPath clip : clips.subList(Math.min(outerClips, clips.size()), clips.size())) {
            if (clip.parts != null && !clip.parts.isEmpty()) {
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
    // letters when they are placed one by one.
    List<SVGText.Piece> textPieces(SVGText text, SVGText.Run run, Page page) {
        if (run.letters == null) {
            return Collections.singletonList(new SVGText.Piece(run.drawn(),
                    textMatrix(text.matrix, (double) run.px, (double) run.py, page)));
        }
        List<SVGText.Piece> pieces = new ArrayList<SVGText.Piece>(run.letters.size());
        for (SVGCurve.Letter letter : run.letters) {
            double[] m = SVGState.multiply(text.matrix, letter.matrix());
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
        SVGRaster raster = new SVGRaster(this);
        raster.meanOf(f);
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
            if (run.drawn().isEmpty() || !(run.fontSize > 0f)) {
                continue;
            }
            drawLines(text, run, SVGText.UNDERLINE | SVGText.OVERLINE, clips, page);
            drawRun(text, run, scale, clips, page);
            drawLines(text, run, SVGText.LINE_THROUGH, clips, page);
        }
    }

    // Draws the characters of a run of a text, whose lines are drawn under and
    // over them.
    private void drawRun(SVGText text, SVGText.Run run, double scale, List<SVGPath> clips, Page page) {
        List<SVGText.Piece> pieces = textPieces(text, run, page);
        // The font size too, which a run that a PDF cannot hold is not
        // drawn for, as a path is not.
        boolean writable = clipsAreWritable(clips, page) && page.canHold(run.fontSize)
                && !pieces.isEmpty() && piecesAreWritable(pieces, page);
        float strokeWidth = (float) (run.strokeWidth*scale);
        boolean fill = run.fill != Color.transparent && run.fillAlpha > 0f;
        boolean stroke = run.stroke != Color.transparent && run.strokeAlpha > 0f
                && strokeWidth > 0f && page.canHold(strokeWidth);
        if (!writable || !fill && !stroke) {
            return;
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
                return;
            }
        }
        SVGPattern.Fill fillPattern = null;
        if (fill && run.fillPattern != null) {
            fillPattern = text.pattern(run.fillPattern);
            if (fillPattern == null && !stroke) {
                return;
            }
            fill = fillPattern != null;
        }
        boolean alpha = !page.pdf.isPDFA1() && (fill && paint.alpha < 1f || stroke && pen.alpha < 1f);
        boolean lineJoin = stroke && run.lineJoin != JoinStyle.MITER;
        boolean miter = stroke && run.lineJoin == JoinStyle.MITER && run.miterLimit != MITER_LIMIT;
        boolean state = alpha || lineJoin || miter || clips != null;
        if (state) {
            page.saveGraphicsState();
            clip(clips, page);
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
        List<PathOp> lines = run.ownLines();
        transform(text.matrix, lines);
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
                    show(run, pieces, lines, page, 1);
                });
            } else if (strokePass && stroke) {
                page.setPenColor(strokeColor);
                page.setPenWidth(strokeWidth);
                show(run, pieces, lines, page, 1);
            } else if (!strokePass && fill && fillPattern != null) {
                paintPattern(fillPattern, page, false, () -> show(run, pieces, lines, page, 0));
            } else if (!strokePass && fill && paint.gradient != null) {
                paintGradient(paint.gradient, page, false, () -> show(run, pieces, lines, page, 0));
            } else if (!strokePass && fill) {
                page.setBrushColor(paint.color);
                show(run, pieces, lines, page, 0);
            }
        }
        if (state) {
            page.restoreGraphicsState();
        }
    }

    // Draws the characters and the lines that are drawn as they are, filled for a
    // mode of 0 and stroked for 1.
    private void show(SVGText.Run run, List<SVGText.Piece> pieces, List<PathOp> lines, Page page, int mode) {
        if (!lines.isEmpty() && areWritable(lines, page)) {
            appendPath(page, lines, true);
            if (mode == 1) {
                page.strokePath();
            } else {
                page.fillPath();
            }
        }
        page.drawSVGText(run.font, run.fontSize, pieces, mode);
    }

    // Draws the text-decoration of the elements around the run that are in another
    // color than it, those of the kinds.
    private void drawLines(SVGText text, SVGText.Run run, int kinds, List<SVGPath> clips, Page page) {
        for (SVGText.Line line : run.lines) {
            if (line.own || (line.kinds & kinds) == 0 || line.fill == Color.transparent) {
                continue;
            }
            SVGPath path = new SVGPath();
            path.operations = run.linesOf(line, kinds);
            transform(text.matrix, path.operations);
            path.fill = line.fill;
            path.fillAlpha = line.alpha;
            path.clips = clips;
            drawPath(path, page);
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
                    if (run.stroke != Color.transparent && run.lineJoin == JoinStyle.MITER
                            && run.miterLimit == MITER_LIMIT) {
                        return true;
                    }
                }
            } else if (path.stroke != Color.transparent && path.lineJoin == JoinStyle.MITER
                    && path.miterLimit == MITER_LIMIT) {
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
                    if (run.text.isEmpty()) {
                        continue;
                    }
                    float margin = 0f;
                    if (run.stroke != Color.transparent) {
                        margin = (float) (strokeReach(run.strokeWidth, run.miterLimit)*largestScale(m));
                    }
                    for (float[] corner : run.corners(run.fontSize, 0.3f*run.fontSize)) {
                        float[] point = transform(m, corner[0], corner[1]);
                        if (outside(point[0], point[1], margin)) {
                            return true;
                        }
                    }
                }
                continue;
            }
            if (!isWritable(path, page)) {
                continue;   // Not drawn
            }
            float margin = (path.stroke != Color.transparent) ? reachOfStroke(path) : 0f;
            for (PathOp op : path.operations) {
                if (outside(op.x, op.y, margin) || op.cmd == 'C'
                        && (outside(op.x1, op.y1, margin) || outside(op.x2, op.y2, margin))) {
                    return true;
                }
            }
        }
        return false;
    }

    // Returns how far the stroke of the path is outside it, at most.
    private static float reachOfStroke(SVGPath path) {
        double reach = ((double) path.strokeWidth)/2.0;
        if (path.lineCap == CapStyle.PROJECTING_SQUARE) {
            reach *= Math.sqrt(2.0);
        }
        if (path.lineJoin == JoinStyle.MITER && path.operations.size() > 2) {
            reach = Math.max(reach, strokeReach(path.strokeWidth, path.miterLimit));
        }
        if (path.pen != null) {
            reach *= largestScale(path.pen);
        }
        return (float) reach;
    }

    // Returns how much longer the matrix makes a line, at most.
    static double largestScale(double[] m) {
        double a = m[0]*m[0] + m[1]*m[1];
        double b = m[2]*m[2] + m[3]*m[3];
        double c = m[0]*m[2] + m[1]*m[3];
        double half = (a - b)/2.0;
        return Math.sqrt((a + b)*0.5 + Math.sqrt(half*half + c*c));
    }

    // Returns true for a point that, with the margin around it, half of its
    // stroke, is outside the size of the image by more than a hundredth of a
    // point.
    private boolean outside(float px, float py, float margin) {
        float e = 0.01f - margin;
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
        // A font PDFjet carries would not reach the resources of a page that was
        // read: the text was lost, or the PDF did not open.
        if (font == null && page.pageObj != null
                && (hasText(paths) || hasText(clipShapes) || hasText(recoloredTexts))) {
            page.addEMC();
            page.endLink(link);
            page.pdf.fail(new IllegalStateException("The text of an SVG on a page read from a PDF needs a font: "
                    + "set one with setFont, and add it to the page with addResource."));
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
            page.append(MITER_LIMIT);
            page.append(" M\n");
        }
        boolean clip = overflows(paths, page);
        if (clip) {
            page.saveGraphicsState();
            page.clipRect(x, y, w, h);
        }
        drawnPieces[0] = shadingPieces[0];
        drawnTiles = new IdentityHashMap<SVGPattern.Tile, PageForm>();
        flats = 0;
        filterWork = 0;
        filterExtents = null;
        outerClips = 0;
        reach = new float[] {0f, 0f};
        if (noPixels != page.pdf.isPDFA1()) {
            forgetFilters();
            noPixels = page.pdf.isPDFA1();
        }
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