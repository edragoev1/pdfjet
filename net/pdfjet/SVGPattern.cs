/*
 * SVGPattern.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Text;

namespace PDFjet.NET {
/// <summary>
/// A pattern as its element and the patterns its href names give it: the
/// element whose children are drawn, and where its tiles are.
/// </summary>
internal sealed class SVGPattern {
    internal XMLNode node = null;
    internal bool userSpace = false;        // patternUnits="userSpaceOnUse"
    internal float fontSize = 0f;           // Of the pattern element, when its x, y, width or height is in its units
    internal bool contentInBox = false;     // patternContentUnits="objectBoundingBox"
    internal String x = "";
    internal String y = "";
    internal String w = "";
    internal String h = "";
    internal double[] transform = SVGState.IDENTITY;
    internal String origin = "";            // Its transform-origin, or ""
    internal List<double> viewBox = null;   // Or null
    internal String aspect = "";

    // Returns how the shape of the operations, in the user space of the matrix,
    // is filled with the pattern, without its tile, or null when it is not: for
    // tiles of no size, a shape of no width or height for tiles in its bounding
    // box, or a transform that flattens it.
    internal SVGPatternFill Fill(double[] matrix, double[] viewport, List<PathOp> operations) {
        SVGPatternFill f = new SVGPatternFill();
        f.pattern = this;
        double bx = 0.0;
        double by = 0.0;
        double bw = 0.0;
        double bh = 0.0;
        if (!userSpace || (contentInBox && viewBox == null)) {
            double x0;
            double y0;
            double x1;
            double y1;
            bool ok = SVGGradient.Bounds(operations, out x0, out y0, out x1, out y1);
            bx = x0;
            by = y0;
            bw = x1 - x0;
            bh = y1 - y0;
            if (!ok || !(bw > 0.0 && bh > 0.0)) {
                return null;
            }
        }
        double tileX;
        double tileY;
        double tileW;
        double tileH;
        if (userSpace) {
            tileX = SVGReader.ViewportLength(x, viewport[0], 0.0, fontSize);
            tileY = SVGReader.ViewportLength(y, viewport[1], 0.0, fontSize);
            tileW = SVGReader.ViewportLength(w, viewport[0], 0.0, fontSize);
            tileH = SVGReader.ViewportLength(h, viewport[1], 0.0, fontSize);
        } else {
            tileX = bx + SVGGradient.Fraction(x, 0.0)*bw;
            tileY = by + SVGGradient.Fraction(y, 0.0)*bh;
            tileW = SVGGradient.Fraction(w, 0.0)*bw;
            tileH = SVGGradient.Fraction(h, 0.0)*bh;
        }
        if (!(tileW > 0.0 && tileH > 0.0)) {
            return null;
        }
        // The content starts at the corner of the tile, whatever its x and y
        double[] moved = transform;
        if (origin.Length > 0) {
            SVGState state = new SVGState();
            state.viewport = viewport;
            state.transform = transform;
            state.origin = origin;
            moved = state.Transformed();
        }
        double[] m = SVGState.Multiply(SVGState.Multiply(matrix, moved),
                new double[] {1.0, 0.0, 0.0, 1.0, tileX, tileY});
        f.cell = new double[] {0.0, 0.0, tileW, tileH};
        if (viewBox != null) {
            if (!(viewBox[2] > 0.0 && viewBox[3] > 0.0)) {
                return null;
            }
            double[] fit = SVGReader.Fit(viewBox, tileW, tileH, aspect);
            double sx = fit[0];
            double sy = fit[1];
            double tx = fit[2];
            double ty = fit[3];
            m = SVGState.Multiply(m, new double[] {
                sx, 0.0, 0.0, sy, tx - viewBox[0]*sx, ty - viewBox[1]*sy});
            f.cell = new double[] {viewBox[0] - tx/sx, viewBox[1] - ty/sy, tileW/sx, tileH/sy};
        } else if (contentInBox) {
            m = SVGState.Multiply(m, new double[] {bw, 0.0, 0.0, bh, 0.0, 0.0});
            f.cell = new double[] {0.0, 0.0, tileW/bw, tileH/bh};
        }
        f.matrix = m;
        double scale = f.Scale();
        return (scale > 1e-9 && scale < 1e9) ? f : null;
    }
}

/// <summary>
/// What a pattern draws in a tile, read once for all the shapes it fills at
/// about the same scale, and the matrix from its user space to that of the
/// paths, which only scales and moves.
/// </summary>
internal sealed class SVGTile {
    internal List<SVGPath> paths;
    internal double[] matrix;

    // What the paths of a tile depend on.
    internal struct Key : IEquatable<Key> {
        private readonly XMLNode node;
        private readonly double scale;
        private readonly double w;      // Of the viewport
        private readonly double h;

        internal Key(XMLNode node, double scale, double[] viewport) {
            this.node = node;
            this.scale = scale;
            this.w = viewport[0];
            this.h = viewport[1];
        }

        public bool Equals(Key other) {
            return node == other.node && scale == other.scale && w == other.w && h == other.h;
        }

        public override bool Equals(object other) {
            return other is Key && Equals((Key) other);
        }

        public override int GetHashCode() {
            return ((node.GetHashCode()*31 + scale.GetHashCode())*31 + w.GetHashCode())*31 + h.GetHashCode();
        }
    }
}

/// <summary>
/// What a shape is filled or stroked with by a pattern: the tile, where it is
/// in the user space of its content, its x, y, width and height, and the matrix
/// from that space to the image.
/// </summary>
internal sealed class SVGPatternFill {
    internal SVGPattern pattern;
    internal SVGTile tile = null;
    internal double[] cell;
    internal double[] matrix;
    // The mean color of what a tile draws, and its alpha, once a filter needs it
    internal bool averaged = false;
    internal bool unread = false;   // There is a picture in it, whose colors are not read
    internal int mean = 0;
    internal double meanAlpha = 0.0;

    // Returns a copy, for other colors.
    internal SVGPatternFill Copy() {
        return (SVGPatternFill) MemberwiseClone();
    }

    // Returns true when the other has the same tile in the same place, as the runs of
    // a text have.
    internal bool IsAt(SVGPatternFill other) {
        if (tile != other.tile) {
            return false;
        }
        for (int i = 0; i < 4; i++) {
            if (cell[i] != other.cell[i]) {
                return false;
            }
        }
        for (int i = 0; i < 6; i++) {
            if (matrix[i] != other.matrix[i]) {
                return false;
            }
        }
        return true;
    }

    // Returns how much larger the content is in the image than in its user space.
    internal double Scale() {
        double[] m = matrix;
        return Math.Sqrt(Math.Abs(m[0]*m[3] - m[1]*m[2]));
    }
}

internal sealed partial class SVGReader {
    private readonly Dictionary<SVGTile.Key, SVGTile> tilesByKey = new Dictionary<SVGTile.Key, SVGTile>();

    private static readonly String[] PATTERN_ATTRIBUTES = {
        "x", "y", "width", "height", "patternUnits", "patternContentUnits", "preserveAspectRatio",
    };

    // Reads the patterns of the file, by their ids: each with the attributes it
    // does not have, and the children when it has none, of the patterns its href
    // names, up to ten of them, which may go round in a circle. A pattern of no
    // children is none, and is left out.
    private Dictionary<String, SVGPattern> ReadPatterns() {
        Dictionary<String, SVGPattern> patterns = new Dictionary<String, SVGPattern>(StringComparer.Ordinal);
        Dictionary<XMLNode, double[]> transforms = new Dictionary<XMLNode, double[]>();
        Dictionary<XMLNode, List<double>> boxes = new Dictionary<XMLNode, List<double>>();
        Dictionary<XMLNode, Link> links = new Dictionary<XMLNode, Link>();
        foreach (KeyValuePair<String, XMLNode> entry in ids) {
            if (!entry.Value.GetLocalName().Equals("pattern")) {
                continue;
            }
            SVGPattern p = new SVGPattern();
            Dictionary<String, String> given = new Dictionary<String, String>();
            bool haveTransform = false;
            bool haveBox = false;
            XMLNode chain = entry.Value;
            for (int i = 0; i < 10 && chain != null && chain.GetLocalName().Equals("pattern"); i++) {
                Link link = LinkOf(links, chain);
                String value;
                foreach (String name in PATTERN_ATTRIBUTES) {
                    if (!given.ContainsKey(name) && link.values.TryGetValue(name, out value)) {
                        given[name] = Short(value);
                    }
                }
                if (!haveTransform && link.values.TryGetValue("patternTransform", out value)) {
                    double[] transform = TransformOf(transforms, chain, value);
                    haveTransform = transform != null;
                    p.transform = haveTransform ? transform : SVGState.IDENTITY;
                }
                if (!haveBox && link.values.TryGetValue("viewBox", out value)) {
                    List<double> box;
                    if (!boxes.TryGetValue(chain, out box)) {
                        box = SVGState.ParseNumbers(value);
                        if (box != null && box.Count != 4) {
                            box = null;
                        }
                        boxes[chain] = box;
                    }
                    p.viewBox = box;
                    haveBox = true;
                }
                if (p.node == null && chain.GetChildren().Count > 0) {
                    p.node = chain;
                }
                chain = link.next;
            }
            if (p.node == null) {
                continue;
            }
            p.x = Attribute(given, "x");
            p.y = Attribute(given, "y");
            p.w = Attribute(given, "width");
            p.h = Attribute(given, "height");
            p.fontSize = FontSizeOf(entry.Value, p.x, p.y, p.w, p.h);
            p.userSpace = SVGState.Trim(Attribute(given, "patternUnits")).Equals("userSpaceOnUse");
            p.contentInBox = SVGState.Trim(Attribute(given, "patternContentUnits")).Equals("objectBoundingBox");
            p.aspect = Attribute(given, "preserveAspectRatio");
            if (!SVGState.IsIdentity(p.transform)) {
                p.origin = Short(Attribute(Properties(entry.Value, "transform-origin"), "transform-origin"));
            }
            patterns[entry.Key] = p;
        }
        return patterns;
    }

    // Returns the transform of a gradient or a pattern element, or null for none
    // or for one that is an error, which leaves it to the one it names, read once
    // however many of them take it by href: N of them that name one of N
    // transforms were N x N read, 20 s for 416 KB.
    private static double[] TransformOf(Dictionary<XMLNode, double[]> read, XMLNode node, String value) {
        double[] m;
        if (!read.TryGetValue(node, out m)) {
            m = (SVGState.Trim(value).Length > 0) ? SVGState.ParseTransform(value, null) : null;
            read[node] = m;
        }
        return m;
    }

    // Returns the value of an attribute that is a number or a word or two, or ""
    // for one that is too long to be, which is read for each shape. The length is
    // in the bytes of UTF-8, as in the Go port.
    private static String Short(String value) {
        return (value.Length > 100 || Encoding.UTF8.GetByteCount(value) > 100) ? "" : value;
    }

    // Returns how a shape is filled with the pattern, or null when it is not
    // drawn with it, as one that is being drawn is not in itself.
    private SVGPatternFill PatternFill(
            SVGPattern p, SVGState state, SVGContext context, List<PathOp> operations) {
        if (context != null && context.box != null) {
            state = context.state;
            operations = context.box;
        }
        if (reusing.Contains(p.node) || drawing.Contains(p.node)) {
            return null;
        }
        SVGPatternFill f = p.Fill(state.matrix, state.viewport, operations);
        if (f == null) {
            return null;
        }
        double[] viewport = state.viewport;
        if (p.viewBox != null) {
            viewport = new double[] {p.viewBox[2], p.viewBox[3]};
        } else if (p.contentInBox) {
            viewport = new double[] {1.0, 1.0};
        }
        f.tile = ReadTile(p, f.Scale(), viewport, state);
        return f;
    }

    // Reads what the pattern draws in a tile, as large as it is in the image or
    // up to twice as large: its points are written in hundredths, and one tile
    // is then that of shapes of about the same size.
    private SVGTile ReadTile(SVGPattern p, double size, double[] viewport, SVGState state) {
        double scale = 1.0;
        // The last bits of a size differ by the machine, as those of a sine do
        while (scale*1.000001 < size) {
            scale = scale*2.0;
        }
        while (scale/2.0*1.000001 >= size) {
            scale = scale/2.0;
        }
        SVGTile.Key key = new SVGTile.Key(p.node, scale, viewport);
        SVGTile tile;
        if (tilesByKey.TryGetValue(key, out tile)) {
            return tile;
        }
        Dictionary<String, String> attributes;
        SVGState parent = StateOf(p.node, state, out attributes);
        parent.matrix = new double[] {scale, 0.0, 0.0, scale, 0.0, 0.0};
        parent.viewport = viewport;
        parent.choices = null;
        tile = new SVGTile();
        tile.paths = DrawApart(p.node, parent);
        tile.matrix = parent.matrix;
        image.clipShapes.AddRange(tile.paths);
        image.tiles.Add(tile);
        tilesByKey[key] = tile;
        return tile;
    }

    // Returns the state of a mask or a pattern element, which inherits from the
    // elements it is in, not from the one it is used by, and its attributes.
    // Such an element is not displayed, and is itself neither moved, faded,
    // clipped nor masked, as a browser has it.
    private SVGState StateOf(XMLNode node, SVGState state, out Dictionary<String, String> attributes) {
        XMLNode copied = rules.SetCopied(null);
        try {
            return StateIn(node, state, out attributes);
        } finally {
            rules.SetCopied(copied);
        }
    }

    private SVGState StateIn(XMLNode node, SVGState state, out Dictionary<String, String> attributes) {
        SVGState parent = new SVGState();
        parent.paints = state.paints;
        parent.gradients = state.gradients;
        parent.patterns = state.patterns;
        parent.choices = state.choices;
        parent.viewport = state.viewport;
        List<XMLNode> elements = rules.WithAncestors(node);
        CountOperations(elements.Count);
        attributes = null;
        foreach (XMLNode element in elements) {
            CountAttributes(element);
            List<String> order = new List<String>();
            attributes = Attributes(element, order);
            parent = ElementState(parent, element, attributes, order);
        }
        parent.hidden = false;
        parent.opacity = 1f;
        parent.matrix = state.matrix;
        return parent;
    }

    // Returns what the children of the element draw in the state, which is not
    // added to the image.
    private List<SVGPath> DrawApart(XMLNode node, SVGState state) {
        List<SVGPath> paths = image.paths;
        int before = paths.Count;
        bool outer = blended;
        blended = false;
        stack.Add(state);
        reusing.Add(node);
        XMLNode copied = rules.SetCopied(null);
        try {
            foreach (XMLNode child in node.GetChildren()) {
                Draw(child, false);
            }
        } finally {
            rules.SetCopied(copied);
        }
        reusing.Remove(node);
        stack.RemoveAt(stack.Count - 1);
        if (blended) {      // With what is in it alone
            image.Isolate(before);
        }
        blended = outer;
        List<SVGPath> drawn = paths.GetRange(before, paths.Count - before);
        paths.RemoveRange(before, paths.Count - before);
        return drawn;
    }
}

public partial class SVGImage {
    // The least width and height of a tile that is drawn, in points: a page of
    // smaller ones would have a viewer draw hundreds of millions. Not 0.1, which
    // the last bit of a sine would decide on.
    private const double MIN_TILE = 0.0999999999;

    // Draws a fill or a stroke in the pattern: what paint draws, in a form whose
    // color is a tiling pattern. What a tile draws is a form too, drawn once
    // however many shapes have the pattern, each with a tiling of its own.
    private void PaintPattern(SVGPatternFill f, Page page, bool stroke, Action paint) {
        double[] m = f.matrix;
        if (f.tile.paths.Count == 0 || f.cell[2]*SVGGradient.Hypot(m[0], m[1]) < MIN_TILE
                || f.cell[3]*SVGGradient.Hypot(m[2], m[3]) < MIN_TILE) {
            return;
        }
        double[] t = f.tile.matrix;
        if (t[0]*t[3] - t[1]*t[2] == 0.0) {
            return;
        }
        m = SVGState.Multiply(m, SVGGradient.Inverse(t));
        // The tile is drawn as if it were the image, so its matrix goes from
        // where the image is on the page to there again
        double left = (double) this.x;
        double top = (double) page.height - (double) this.y;
        float[] matrix = new float[] {
            (float) m[0], (float) -m[1], (float) -m[2], (float) m[3],
            (float) (left - m[0]*left + m[2]*top + m[4]),
            (float) (top + m[1]*left - m[3]*top - m[5]),
        };
        double x = left + t[0]*f.cell[0] + t[4];
        double y = top - (t[3]*(f.cell[1] + f.cell[3]) + t[5]);
        double w = t[0]*f.cell[2];
        double h = t[3]*f.cell[3];
        float[] bbox = new float[] {(float) x, (float) y, (float) (x + w), (float) (y + h)};
        float[] steps = new float[] {(float) w, (float) h};
        foreach (float[] values in new float[][] {matrix, bbox, steps}) {
            foreach (float v in values) {
                if (!page.CanHold(v)) {
                    return;
                }
            }
        }
        float[] box = FormBox(page);
        if (box == null) {
            return;
        }
        PageForm content;
        if (!drawnTiles.TryGetValue(f.tile, out content)) {
            List<SVGPath> drawn = f.tile.paths;
            if (switches.Count > 0) {
                drawn = Chosen(drawn);
            }
            bool outer = inTile;
            int clipped = outerClips;
            inTile = true;
            outerClips = 0;
            try {
                float[] tileBox = FormBox(page);
                page.BeginForm();
                if (!page.pdf.IsPDFA1()) {
                    // The opacity of the shape is that of the tiling, not of the tile too
                    page.SetGraphicsState(new GraphicsState());
                }
                DrawPaths(drawn, page);
                content = page.EndForm(tileBox, null);
            } finally {
                inTile = outer;     // The image can be drawn again after an error
                outerClips = clipped;
            }
            drawnTiles[f.tile] = content;
        }
        page.BeginForm();
        if (matrix[1] != 0f || matrix[2] != 0f) {
            // The bounding box clips a tile, but not every viewer clips one that
            // is turned: what is outside it by more than an edge covered the
            // next tiles
            const double edge = 0.25;
            double height = (double) page.height;
            page.MoveTo((float) (x - edge), (float) (height - (y + h + edge)));
            page.LineTo((float) (x + w + edge), (float) (height - (y + h + edge)));
            page.LineTo((float) (x + w + edge), (float) (height - (y - edge)));
            page.LineTo((float) (x - edge), (float) (height - (y - edge)));
            page.ClipPath();
        }
        page.DrawForm(content);
        PageForm tiling = page.EndTiling(bbox, steps, matrix);
        page.BeginForm();
        page.SetTiling(tiling, stroke);
        paint();
        page.DrawForm(page.EndForm(box, null));
    }

    // Returns true when a tile of the pattern draws something, and sets the
    // color to the mean of what it draws. For a tile with a picture, whose
    // colors are not read, the color stays as it is given.
    private bool MeanOf(SVGPatternFill f, Page page, ref int color) {
        SVGRaster raster = new SVGRaster(this, 0, 0, SVGState.IDENTITY, 0.0);
        double alpha;
        int mean = raster.MeanOf(f, out alpha);
        if (raster.spent) {
            page.pdf.Fail(new ArgumentException(TOO_MANY_FILTERS));
            return false;
        }
        if (raster.unread) {
            return true;
        }
        color = mean;
        return alpha > 0.0;
    }
}
}   // End of namespace PDFjet.NET
