/*
 * SVGPixels.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.IO;

// A filter whose steps SVGFilter.Layers cannot say exactly is drawn as pixels,
// each step from those of the steps before it, as the Filter Effects Module of
// the W3C defines it, and what comes out is a picture.
namespace PDFjet.NET {
/// <summary>
/// What a step of a filter needs to be drawn as pixels, besides what an
/// SVGFilterStep has.
/// </summary>
internal sealed class SVGPixelStep {
    internal String[] box = {"", "", "", ""};   // Its x, y, width and height, "" for one not given
    internal bool given = false;                // One of them is
    internal float fontSize = 0f;               // Of the element, when one of them is in its units
    internal SVGFilter region = null;           // The one it is of, of several filters
    internal double[] matrix = null;            // Of feColorMatrix
    internal SVGTransfer[] transfer = null;     // Of feComponentTransfer, null for a channel that stays
    internal SVGConvolution convolve = null;
    internal SVGFilterImage image = null;
    internal SVGTurbulence noise = null;
    internal SVGLight light = null;
    internal double scale = 0.0;                // Of feDisplacementMap
    internal int[] channels = {0, 0};           // Its xChannelSelector and yChannelSelector, 0 the alpha

    internal SVGPixelStep Copy() {
        return (SVGPixelStep) MemberwiseClone();
    }
}

/// <summary>
/// A function of an feComponentTransfer.
/// </summary>
internal sealed class SVGTransfer {
    // How many values of a channel a function is worked out for.
    internal const int LEVELS = 4096;

    internal readonly char kind;    // 't' for a table, 'd' for a discrete one, 'l' for a line and 'g' for a gamma
    internal List<double> values = null;
    internal double a = 0.0;        // The slope and the intercept, or the amplitude and the offset
    internal double b = 0.0;
    internal double power = 0.0;
    private ushort[] table = null;  // Its values for each of the levels, once they are asked for

    internal SVGTransfer(char kind) {
        this.kind = kind;
    }

    // Returns the value of the function, from 0 to 1.
    private double Of(double c) {
        double value = c;
        switch (kind) {
            case 't':
                double at = c*(double) (values.Count - 1);
                int k = Math.Min((int) at, values.Count - 1);
                int next = Math.Min(k + 1, values.Count - 1);
                value = values[k] + (at - (double) k)*(values[next] - values[k]);
                break;
            case 'd':
                value = values[Math.Min((int) (c*(double) values.Count), values.Count - 1)];
                break;
            case 'l':
                value = a*c + b;
                break;
            case 'g':
                value = a*Math.Pow(c, power) + b;
                break;
        }
        if (double.IsNaN(value)) {
            return 0.0;
        }
        return Math.Max(0.0, Math.Min(1.0, value));
    }

    // Returns the values of the function for each of the levels, worked out once.
    internal ushort[] Levels() {
        if (table == null) {
            ushort[] levels = new ushort[LEVELS];
            for (int i = 0; i < levels.Length; i++) {
                levels[i] = (ushort) SVGRaster.Fixed(Of((double) i/(double) (LEVELS - 1)));
            }
            table = levels;
        }
        return table;
    }
}

/// <summary>
/// What an feConvolveMatrix does.
/// </summary>
internal sealed class SVGConvolution {
    // The most numbers of its kernelMatrix.
    internal const int MAX_KERNEL = 1024;

    internal int columns;
    internal int rows;
    internal int targetX;
    internal int targetY;
    internal double[] kernel;   // Divided already, and turned around as it is used
    internal double bias;
    internal String edge;
    internal bool keepsAlpha;
}

/// <summary>
/// What an feImage draws: a picture or an element.
/// </summary>
internal sealed class SVGFilterImage {
    internal ImageData picture = null;
    internal String aspect = "";
    internal SVGTile tile = null;
    internal double width = 0.0;    // Of a tile that is a file of its own, fitted in the box as a picture is
    internal double height = 0.0;
}

internal sealed partial class SVGReader {
    // Reads the rest of a primitive of a filter.
    private SVGPixelStep ReadPixelStep(XMLNode node, SVGFilterStep step) {
        SVGPixelStep p = new SVGPixelStep();
        String[] names = {"x", "y", "width", "height"};
        for (int i = 0; i < 4; i++) {
            p.box[i] = FilterAttribute(node, names[i]);
            p.given = p.given || p.box[i].Length > 0;
        }
        p.fontSize = FontSizeOf(node, p.box);
        switch (step.name) {
            case "feColorMatrix":
                p.matrix = step.matrix;
                if (SVGState.Trim(Attribute(node, "type")).Equals("luminanceToAlpha")) {
                    p.matrix = new double[20];
                    p.matrix[15] = 0.2125;
                    p.matrix[16] = 0.7154;
                    p.matrix[17] = 0.0721;
                }
                break;
            case "feComponentTransfer":
                p.transfer = new SVGTransfer[4];
                foreach (XMLNode child in node.GetChildren()) {
                    String name = child.GetLocalName();
                    if (name.Length == 7 && name.StartsWith("feFunc", StringComparison.Ordinal)) {
                        int channel = "ARGB".IndexOf(name[6]);
                        if (channel >= 0) {
                            p.transfer[channel] = TransferOf(child);
                        }
                    }
                }
                break;
            case "feConvolveMatrix":
                p.convolve = ConvolutionOf(node);
                break;
            case "feTurbulence":
                p.noise = ReadTurbulence(node);
                break;
            case "feDisplacementMap":
                p.scale = FilterNumber(node, "scale", 0.0);
                p.channels = new int[] {ChannelOf(node, "xChannelSelector"), ChannelOf(node, "yChannelSelector")};
                break;
            case "feDiffuseLighting":
            case "feSpecularLighting":
                p.light = ReadLight(node);
                break;
            case "feImage":
                p.image = new SVGFilterImage();
                p.image.aspect = FilterAttribute(node, "preserveAspectRatio");
                XMLNode target = ElementOf(Href(node));
                if (target != null) {
                    p.image.tile = ReadFilterImage(target);
                    break;
                }
                String href = HrefValue(node);
                if (IsSVG(href)) {
                    ReadFilterFile(node, p.image);
                } else {
                    p.image.picture = ReadPicture(href, true);
                }
                break;
        }
        return p;
    }

    // Returns the channel that an attribute names, the alpha for what is not one.
    private static int ChannelOf(XMLNode node, String name) {
        String value = FilterAttribute(node, name);
        return (value.Length == 1) ? Math.Max(0, "ARGB".IndexOf(value[0])) : 0;
    }

    // Reads what an element that an feImage names draws, in its own user space.
    private SVGTile ReadFilterImage(XMLNode node) {
        if (reusing.Contains(node) || drawing.Contains(node) || stack.Count == 0) {
            return null;
        }
        XMLNode copied = rules.SetCopied(null);
        try {
            SVGState around = new SVGState();
            List<XMLNode> elements = rules.WithAncestors(node);
            if (elements.Count > 1) {
                around = Inherited(elements[elements.Count - 2]);
            }
            SVGState state = around.Copy();
            SVGState last = stack[stack.Count - 1];
            state.paints = last.paints;
            state.gradients = last.gradients;
            state.patterns = last.patterns;
            state.viewport = stack[(stack.Count > 1) ? 1 : 0].viewport;
            state.hidden = false;
            state.opacity = 1f;
            state.matrix = SVGState.IDENTITY;
            state.clips = null;
            state.choices = null;
            int before = image.paths.Count;
            bool outer = blended;
            List<SVGPath> kept = new List<SVGPath>(unpainted);
            blended = false;
            stack.Add(state);
            reusing.Add(node);
            Draw(node, true);
            unpainted.Clear();      // Not of the element that has the filter
            unpainted.AddRange(kept);
            reusing.Remove(node);
            stack.RemoveAt(stack.Count - 1);
            blended = outer;
            return TileSince(before);
        } finally {
            rules.SetCopied(copied);
        }
    }

    // Returns the paths since before as a tile, which are drawn there alone.
    private SVGTile TileSince(int before) {
        SVGTile tile = new SVGTile();
        tile.paths = image.paths.GetRange(before, image.paths.Count - before);
        tile.matrix = SVGState.IDENTITY;
        image.paths.RemoveRange(before, image.paths.Count - before);
        image.clipShapes.AddRange(tile.paths);
        image.tiles.Add(tile);
        return tile;
    }

    // Reads what the SVG file that an feImage names draws, and its size.
    private void ReadFilterFile(XMLNode node, SVGFilterImage to) {
        SVGFile file = FileOf(node);
        to.width = file.width;
        to.height = file.height;
        if (file.reader == null || !(file.width > 0.0 && file.height > 0.0) || stack.Count == 0) {
            return;
        }
        SVGState state = new SVGState();
        state.viewport = new double[] {file.width, file.height};
        int before = image.paths.Count;
        bool outer = blended;
        List<SVGPath> kept = new List<SVGPath>(unpainted);
        AddEmbedded(state, new Dictionary<String, String>(), file);
        blended = outer;
        unpainted.Clear();
        unpainted.AddRange(kept);
        to.tile = TileSince(before);
    }

    // Reads a function of an feComponentTransfer, or returns null for one that
    // changes nothing.
    private static SVGTransfer TransferOf(XMLNode node) {
        String type = SVGState.Trim(Attribute(node, "type"));
        SVGTransfer transfer;
        switch (type) {
            case "linear":
                transfer = new SVGTransfer('l');
                transfer.a = FilterNumber(node, "slope", 1.0);
                transfer.b = FilterNumber(node, "intercept", 0.0);
                return transfer;
            case "gamma":
                transfer = new SVGTransfer('g');
                transfer.a = FilterNumber(node, "amplitude", 1.0);
                transfer.b = FilterNumber(node, "offset", 0.0);
                transfer.power = FilterNumber(node, "exponent", 1.0);
                return transfer;
            case "table":
            case "discrete":
                List<double> values = SVGState.ParseNumbers(Short(Attribute(node, "tableValues")));
                if (values == null || values.Count == 0) {
                    return null;
                }
                transfer = new SVGTransfer(type[0]);
                transfer.values = values;
                return transfer;
        }
        return null;
    }

    // Reads an feConvolveMatrix, or returns null for one that is an error, which
    // draws nothing.
    private static SVGConvolution ConvolutionOf(XMLNode node) {
        double[] order = {3.0, 3.0};
        String value = Short(Attribute(node, "order"));
        if (value.Length > 0) {
            List<double> numbers = SVGState.ParseNumbers(value);
            if (numbers == null || numbers.Count == 0 || numbers.Count > 2) {
                return null;
            }
            order[0] = numbers[0];
            order[1] = numbers[numbers.Count - 1];
        }
        foreach (double v in order) {
            if (!(v >= 1.0 && v <= (double) SVGConvolution.MAX_KERNEL) || v != Math.Floor(v)) {
                return null;
            }
        }
        SVGConvolution c = new SVGConvolution();
        c.columns = (int) order[0];
        c.rows = (int) order[1];
        c.edge = SVGState.Trim(Attribute(node, "edgeMode"));
        c.bias = FilterNumber(node, "bias", 0.0);
        c.keepsAlpha = SVGState.Trim(Attribute(node, "preserveAlpha")).Equals("true");
        String text = Attribute(node, "kernelMatrix");
        if (c.columns*c.rows > SVGConvolution.MAX_KERNEL || text.Length > 40*SVGConvolution.MAX_KERNEL) {
            return null;
        }
        List<double> kernel = SVGState.ParseNumbers(text);
        if (kernel == null || kernel.Count != c.columns*c.rows) {
            return null;
        }
        double divisor = FilterNumber(node, "divisor", 0.0);
        if (divisor == 0.0) {
            foreach (double v in kernel) {
                divisor += v;
            }
            if (divisor == 0.0) {
                divisor = 1.0;
            }
        }
        c.kernel = kernel.ToArray();
        for (int i = 0; i < c.kernel.Length; i++) {
            c.kernel[i] /= divisor;
            if (!(Math.Abs(c.kernel[i]) < 1e12)) {
                return null;
            }
        }
        double x = FilterNumber(node, "targetX", Math.Floor(order[0]/2.0));
        double y = FilterNumber(node, "targetY", Math.Floor(order[1]/2.0));
        if (!(x >= 0.0 && x < order[0] && y >= 0.0 && y < order[1]) || x != Math.Floor(x) || y != Math.Floor(y)) {
            return null;
        }
        c.targetX = (int) x;
        c.targetY = (int) y;
        return c;
    }
}

internal sealed partial class SVGFilter {
    // Sets how much wider than the element what the filter draws can be, on each
    // side, in the user space, or infinity for one that fills its region.
    internal void Reach(double width, double height, out double x, out double y) {
        x = 0.0;
        y = 0.0;
        double scaleX = inBox ? width : 1.0;
        double scaleY = inBox ? height : 1.0;
        foreach (SVGFilterStep step in steps) {
            double dx = Math.Abs(step.x*scaleX);
            double dy = Math.Abs(step.y*scaleY);
            bool endless = false;
            switch (step.name) {
                case "feOffset":
                case "feMorphology":
                    x = x + dx;
                    y = y + dy;
                    break;
                case "feGaussianBlur":
                    x = x + 3.0*dx;
                    y = y + 3.0*dy;
                    break;
                case "feDropShadow":
                    x += dx + 3.0*step.k[0]*scaleX;
                    y += dy + 3.0*step.k[1]*scaleY;
                    break;
                case "feMerge":
                case "feBlend":
                    break;
                case "feComposite":
                    endless = step.operation.Equals("arithmetic") && step.k[3] != 0.0;
                    break;
                case "feColorMatrix":
                    endless = step.matrix == null || step.matrix[19] != 0.0;
                    break;
                default:
                    endless = true;
                    break;
            }
            if (endless) {
                x = double.PositiveInfinity;
                y = double.PositiveInfinity;
                return;
            }
        }
    }
}

internal sealed partial class SVGRaster {
    // Returns what the filter of the path draws of the paths, in sRGB, or null for
    // nothing. The bounds are the bounding box of the element, and the region that
    // of the filter, in its user space.
    internal ushort[][] Filtered(SVGElementFilter element, List<SVGPath> paths, SVGBox bounds, SVGBox region) {
        return new SVGPixelFilter(this, element, paths, bounds, region).Draw();
    }

    // Changes the colors of the plane by the steps.
    internal void Recolor(ushort[][] plane, SVGColorStep[] steps) {
        if (plane.Length < 4 || !Spend(24L*steps.Length*plane[0].Length)) {
            return;
        }
        int known = -1;
        int made = 0;
        for (int i = 0; i < plane[0].Length; i++) {
            long alpha = plane[0][i];
            if (alpha == 0) {
                continue;
            }
            int c = 0;
            for (int k = 1; k < 4; k++) {
                c = (c << 8) | (int) Math.Min(255L, ((long) plane[k][i]*255 + alpha/2)/alpha);
            }
            if (c != known) {
                known = c;
                made = SVGColorStep.Recolored(steps, c);
            }
            for (int k = 1; k < 4; k++) {
                plane[k][i] = (ushort) Times(((made >> (24 - 8*k)) & 0xFF)*257, (int) alpha);
            }
        }
    }

    // Returns the pixels of a PNG, a BMP or a WebP, read once, or null for a JPEG, which is
    // not decoded, and for one that cannot be read.
    private SVGPictureSamples SamplesOf(ImageData data) {
        if (image.samples == null) {
            image.samples = new Dictionary<ImageData, SVGPictureSamples>();
        }
        SVGPictureSamples samples;
        if (!image.samples.TryGetValue(data, out samples)) {
            samples = ReadSamples(data);
            image.samples[data] = samples;
        }
        return samples;
    }

    private SVGPictureSamples ReadSamples(ImageData data) {
        int w = data.pixelWidth;
        int h = data.pixelHeight;
        if (data.imageType == ImageType.JPG || "DeviceCMYK".Equals(data.colorSpace) || !Spend(8L*w*h)) {
            return null;
        }
        SVGPictureSamples samples = new SVGPictureSamples();
        try {
            if (data.bitsPerComponent < 8 || data.palette != null) {
                samples.colors = Unpacked(data);
            } else {
                samples.colors = new SVGRecoloring(image, new SVGColorStep[0]).Pixels(data, out samples.alpha);
            }
            if (samples.colors == null) {
                return null;
            }
            if (samples.alpha != null) {
                return samples;
            }
            if (data.alpha != null) {
                bool exact;
                samples.alpha = Decompressor.InflateExact(data.alpha, w*h, out exact);
                return exact ? samples : null;
            }
        } catch (IOException) {
            return null;
        } catch (InvalidDataException) {
            return null;
        }
        if (data.colorKeyMask != null) {
            samples.alpha = new byte[w*h];
            for (int i = 0; i < samples.alpha.Length; i++) {
                int gray = samples.colors[3*i]*((1 << data.bitsPerComponent) - 1)/255;
                if (data.palette != null || gray != data.colorKeyMask[0]) {
                    samples.alpha[i] = 255;
                }
            }
        }
        return samples;
    }

    // Returns the colors of a picture of a palette, or of a gray of less than 8
    // bits.
    private static byte[] Unpacked(ImageData data) {
        int w = data.pixelWidth;
        int h = data.pixelHeight;
        int bits = data.bitsPerComponent;
        int row = (w*bits + 7)/8;
        int filtered = (data.decodeColors != 0) ? 1 : 0;
        bool exact;
        byte[] packed = Decompressor.InflateExact(data.data, h*(row + filtered), out exact);
        if (packed.Length != h*(row + filtered)) {
            return null;
        }
        if (filtered != 0) {
            packed = Decompressor.ApplyPredictor(packed, 15, 1, bits, w);
            if (packed.Length != h*row) {
                return null;
            }
        }
        byte[] colors = new byte[3*w*h];
        int most = (1 << bits) - 1;
        for (int y = 0; y < h; y++) {
            for (int x = 0; x < w; x++) {
                int at = x*bits;
                int value = (packed[y*row + at/8] >> (8 - bits - at%8)) & most;
                int to = 3*(y*w + x);
                if (data.palette == null) {
                    byte gray = (byte) (value*255/most);
                    colors[to] = gray;
                    colors[to + 1] = gray;
                    colors[to + 2] = gray;
                } else if (3*value + 2 < data.palette.Length) {
                    Array.Copy(data.palette, 3*value, colors, to, 3);
                }
            }
        }
        return colors;
    }

    // Draws the paths in the plane, taken by the matrix.
    internal void DrawApart(ushort[][] plane, List<SVGPath> paths, double[] m) {
        SVGRaster drawn = Copy();
        drawn.matrix = m;
        drawn.scale = Math.Sqrt(Math.Abs(m[0]*m[3] - m[1]*m[2]));
        drawn.outerClips = 0;
        drawn.clips = new Dictionary<SVGPath, ushort[]>();
        drawn.tiles = null;
        drawn.Draw(plane, SVGImage.Chosen(paths));
        spent = spent || drawn.spent;
        unread = unread || drawn.unread;
    }

    // Returns how much of each pixel the box, taken by the matrix to the pixels,
    // covers, as Coverage does.
    internal ushort[] CoverageOf(SVGBox box, double[] m, int[] at) {
        return Coverage(Polygons(box.Operations(m), SVGGradient.Inverse(matrix)), false, at);
    }
}

/// <summary>
/// Draws a filter as pixels.
/// </summary>
internal sealed partial class SVGPixelFilter {
    private const int ONE = SVGRaster.ONE;

    // What a step draws: its pixels, in linear RGB or in sRGB, and the box they are
    // in, in the user space of the element.
    private sealed class StepPixels {
        internal ushort[][] plane;
        internal bool linear;
        internal SVGBox box;
        internal SVGBox whole;      // Before the region of the filter cuts it
    }

    private ushort[][] all = null;          // The element, with what is outside the region of the filter
    private readonly SVGBox extent;         // Of the element, with its strokes
    private readonly SVGRaster raster;
    private readonly int width;
    private readonly int height;
    private readonly SVGElementFilter element;
    private readonly List<SVGPath> paths;
    private readonly double[] matrix;       // From the user space of the element to the pixels
    private readonly double[] inverse;
    private readonly double[] across;       // The pixels in a unit across, of a blur and the like
    private readonly SVGBox bounds;         // The bounding box of the element
    private readonly SVGBox region;
    private readonly StepPixels[] results;
    private readonly int[] last;            // The last step that needs each of the results
    private ushort[][] source = null;

    internal SVGPixelFilter(SVGRaster raster, SVGElementFilter element, List<SVGPath> paths, SVGBox bounds,
            SVGBox region) {
        this.raster = raster;
        this.width = raster.width;
        this.height = raster.height;
        this.element = element;
        this.paths = paths;
        this.bounds = bounds;
        this.region = region;
        double[] toElement = SVGRaster.FiniteInverse(element.matrix);
        this.extent = (toElement != null) ? raster.image.Extent(paths, toElement, true)
                : new SVGBox(double.NegativeInfinity, double.NegativeInfinity,
                        double.PositiveInfinity, double.PositiveInfinity);
        double[] m = SVGState.Multiply(raster.matrix, element.matrix);
        this.matrix = m;
        this.inverse = SVGRaster.FiniteInverse(m);
        this.across = new double[] {SVGCurve.Distance(m[0], m[1]), SVGCurve.Distance(m[2], m[3])};
        if (Math.Abs(m[1]) > Math.Abs(m[0])) {  // Turned on its side
            this.across = new double[] {across[1], across[0]};
        }
        this.results = new StepPixels[element.filter.steps.Count];
        this.last = new int[results.Length];
    }

    // Returns what the filter draws, or null for nothing.
    internal ushort[][] Draw() {
        if (inverse == null) {
            return null;
        }
        List<SVGFilterStep> steps = element.filter.steps;
        for (int i = 0; i < steps.Count; i++) {
            foreach (int input in steps[i].inputs) {
                if (input >= 0) {
                    last[input] = i;
                }
            }
        }
        for (int i = 0; i < steps.Count; i++) {
            results[i] = Step(i);
            if (raster.spent || raster.unread) {
                return null;
            }
            for (int k = 0; k < i; k++) {
                if (last[k] <= i) {
                    results[k] = null;      // Its pixels are not needed
                }
            }
        }
        StepPixels result = results[results.Length - 1];
        ushort[][] drawn = In(result.plane, result.linear, false);
        Cut(drawn, region);
        if (element.recolor != null && element.recolor.Length > 0 && !raster.spent) {
            raster.Recolor(drawn, element.recolor);
        }
        return drawn;
    }

    // Copies the channel, or what there is of it once the work is spent.
    private static void CopyChannel(ushort[] from, ushort[] to) {
        Array.Copy(from, to, Math.Min(from.Length, to.Length));
    }

    // Returns the plane in linear RGB or in sRGB, itself when it is.
    private ushort[][] In(ushort[][] plane, bool linear, bool wanted) {
        if (linear == wanted) {
            return plane;
        }
        ushort[][] copied = Copied(plane);
        if (!raster.spent) {
            SVGRaster.Convert(copied, wanted);
        }
        return copied;
    }

    private ushort[][] Copied(ushort[][] plane) {
        ushort[][] copied = raster.NewPlane(true);
        for (int k = 0; k < plane.Length; k++) {
            CopyChannel(plane[k], copied[k]);
        }
        return copied;
    }

    // Returns the pixels of an input of a step, in linear RGB or in sRGB, which are
    // not changed; whole is for the element with what is outside the region.
    private ushort[][] Input(int input, bool linear, bool whole) {
        if (input == SVGFilter.NO_SOURCE) {
            return raster.NewPlane(true);
        }
        if (input >= 0) {
            return In(results[input].plane, results[input].linear, linear);
        }
        if (source == null) {
            source = raster.NewPlane(true);
            raster.Draw(source, paths);
            all = source;       // With what is outside the region, for the steps that move it
            if (!region.Contains(extent)) {
                source = Copied(all);
                Cut(source, region);
            }
        }
        ushort[][] from = whole ? all : source;
        if (input == SVGFilter.SOURCE_GRAPHIC) {
            return In(from, false, linear);
        }
        ushort[][] shape = raster.NewPlane(true);
        CopyChannel(from[0], shape[0]);
        return shape;
    }

    // Returns the subregion of the step: as given, or around those of its inputs, or
    // the region of the filter; and sets the same before the region cuts it.
    private SVGBox BoxOf(SVGFilterStep step, out SVGBox whole) {
        SVGBox uncut = SVGBox.NONE;
        SVGFilter filter = element.filter;
        SVGBox region = this.region;
        if (step.pixels.region != null) {   // One of several filters
            filter = step.pixels.region;
            SVGBox own;
            if (filter.RegionOf(element, bounds, out own)) {
                region = region.Within(own);
            }
        } else if (element.filter.unbounded) {
            whole = region;
            return region;      // A function has none of its own
        }
        bool tiles = step.name.Equals("feTile");
        SVGBox box = (step.inputs.Count == 0 || tiles) ? region : SVGBox.NONE;
        foreach (int input in step.inputs) {
            if (input < 0) {
                box = region;
                uncut = region;
            } else if (!tiles) {
                box = box.With(results[input].box);
                uncut = uncut.With(results[input].whole);
            }
        }
        if (!step.pixels.given) {
            whole = uncut.IsEmpty() ? box : uncut;
            return box.Within(region);
        }
        SVGBox around = box.IsEmpty() ? region : box;   // What is not given is as it is without the others
        double[] own4 = {around.x0, around.y0, around.x1 - around.x0, around.y1 - around.y0};
        double[] size = {bounds.x1 - bounds.x0, bounds.y1 - bounds.y0};
        for (int i = 0; i < 4; i++) {
            String value = step.pixels.box[i];
            if (value.Length == 0) {
                continue;
            }
            int k = i & 1;
            if (filter.inBox) {
                own4[i] = SVGGradient.Fraction(value, 0.0)*size[k];
                if (i < 2) {
                    own4[i] += (k == 0) ? bounds.x0 : bounds.y0;
                }
            } else {
                own4[i] = SVGReader.ViewportLength(value, element.viewport[k], 0.0, step.pixels.fontSize);
            }
        }
        if (!(own4[2] > 0.0 && own4[3] > 0.0)) {
            whole = SVGBox.NONE;
            return SVGBox.NONE;
        }
        whole = new SVGBox(own4[0], own4[1], own4[0] + own4[2], own4[1] + own4[3]);
        return whole.Within(region);
    }

    // Leaves of the plane what is in the box.
    private void Cut(ushort[][] plane, SVGBox box) {
        SVGBox pixels = box.Around(matrix);
        if (matrix[1] == 0.0 && matrix[2] == 0.0 && pixels.x0 <= 0.01 && pixels.y0 <= 0.01
                && pixels.x1 >= (double) width - 0.01 && pixels.y1 >= (double) height - 0.01) {
            return;
        }
        ushort[] cover = null;
        int[] at = new int[4];
        if (!box.IsEmpty()) {
            cover = raster.CoverageOf(box, matrix, at);
        }
        if (raster.spent || !raster.Spend((long) width*height)) {
            return;
        }
        for (int y = 0; y < height; y++) {
            for (int x = 0; x < width; x++) {
                int inside = 0;
                if (cover != null && x >= at[0] && x < at[0] + at[2] && y >= at[1] && y < at[1] + at[3]) {
                    inside = cover[(y - at[1])*at[2] + x - at[0]];
                }
                if (inside == ONE) {
                    continue;
                }
                foreach (ushort[] channel in plane) {
                    channel[y*width + x] = (ushort) SVGRaster.Times(channel[y*width + x], inside);
                }
            }
        }
    }

    // Sets the pixel of a point of the user space.
    private void PixelOf(double x, double y, out double px, out double py) {
        double[] m = matrix;
        px = m[0]*x + m[2]*y + m[4];
        py = m[1]*x + m[3]*y + m[5];
    }

    // Sets the point of the user space of the middle of a pixel.
    private void PointOf(int px, int py, out double x, out double y) {
        double[] m = inverse;
        double dx = (double) px + 0.5;
        double dy = (double) py + 0.5;
        x = m[0]*dx + m[2]*dy + m[4];
        y = m[1]*dx + m[3]*dy + m[5];
    }

    // Draws a step of the filter.
    private StepPixels Step(int i) {
        SVGRaster r = raster;
        SVGFilterStep step = element.filter.steps[i];
        StepPixels result = new StepPixels();
        result.linear = step.linear;
        result.box = BoxOf(step, out result.whole);
        double scaleX = 1.0;
        double scaleY = 1.0;
        if (IsInBox(step)) {
            scaleX = bounds.x1 - bounds.x0;
            scaleY = bounds.y1 - bounds.y0;
        }
        double x = step.x*scaleX;
        double y = step.y*scaleY;
        ushort[][] first = null;
        ushort[][] second = null;
        if (!step.name.Equals("feMerge")) {
            if (step.inputs.Count > 0) {
                first = Input(step.inputs[0], step.linear, SVGFilter.MovesSource(step.name));
            }
            if (step.inputs.Count > 1) {
                second = Input(step.inputs[1], step.linear, false);
            }
        }
        ushort[][] drawn = r.NewPlane(true);
        result.plane = drawn;
        long size = (long) width*height;
        if (r.spent || r.unread || !r.Spend(8*size)) {
            return result;
        }
        double[] m = matrix;
        switch (step.name) {
            case "feFlood":
                Flood(drawn, step.color, step.alpha, step.linear);
                break;
            case "feOffset":
                r.Shift(drawn, first, m[0]*x + m[2]*y, m[1]*x + m[3]*y);
                break;
            case "feGaussianBlur":
                for (int k = 0; k < 4; k++) {
                    CopyChannel(first[k], drawn[k]);
                    r.Blur(drawn[k], x*across[0], y*across[1]);
                }
                break;
            case "feDropShadow":
                ushort[][] shape = r.NewPlane(true);
                CopyChannel(first[0], shape[0]);
                r.Blur(shape[0], step.k[0]*scaleX*across[0], step.k[1]*scaleY*across[1]);
                ushort[][] moved = r.NewPlane(true);
                if (r.spent) {
                    return result;
                }
                r.Shift(moved, shape, m[0]*x + m[2]*y, m[1]*x + m[3]*y);
                Flood(drawn, step.color, step.alpha, step.linear);
                Keep(drawn, moved[0]);
                Over(drawn, first);
                break;
            case "feMorphology":
                for (int k = 0; k < 4; k++) {
                    CopyChannel(first[k], drawn[k]);
                    if (x > 0.0 || y > 0.0) {
                        r.Spread(drawn[k], x*across[0], y*across[1], !step.operation.Equals("dilate"));
                    }
                }
                break;
            case "feMerge":
                foreach (int input in step.inputs) {
                    ushort[][] layer = Input(input, step.linear, false);
                    if (r.Spend(8*size) && !r.unread) {
                        Over(drawn, layer);
                    }
                }
                break;
            case "feBlend":
                Blend(drawn, first, second, step.blend);
                break;
            case "feComposite":
                Composite(drawn, first, second, step);
                break;
            case "feColorMatrix":
                ColorMatrix(drawn, first, step.pixels.matrix);
                break;
            case "feComponentTransfer":
                Transfer(drawn, first, step.pixels.transfer);
                break;
            case "feConvolveMatrix":
                Convolve(drawn, first, step.pixels.convolve);
                break;
            case "feDisplacementMap":
                Displace(drawn, first, second, step.pixels.scale*Math.Sqrt(Math.Abs(scaleX*scaleY)),
                        step.pixels.channels);
                break;
            case "feTile":
                Tile(drawn, first, (step.inputs[0] >= 0) ? results[step.inputs[0]].whole : region);
                break;
            case "feImage":
                Image(drawn, step.pixels.image, result.whole);
                if (step.linear && !r.spent && !r.unread) {
                    SVGRaster.Convert(drawn, true);
                }
                break;
            case "feTurbulence":
                Turbulence(drawn, step.pixels.noise, result.box);
                break;
            case "feDiffuseLighting":
            case "feSpecularLighting":
                Lighting(drawn, first, step);
                break;
            default:
                for (int k = 0; first != null && k < 4; k++) {
                    CopyChannel(first[k], drawn[k]);
                }
                break;
        }
        if (!r.spent) {
            Cut(drawn, result.box);
        }
        return result;
    }

    // Returns true when the numbers of the step are fractions of the bounding box.
    private bool IsInBox(SVGFilterStep step) {
        return element.filter.inBox || (step.pixels.region != null && step.pixels.region.inBox);
    }

    // Fills the plane with the color.
    private static void Flood(ushort[][] plane, int c, double alpha, bool linear) {
        int a = SVGRaster.Fixed(alpha);
        for (int k = 0; k < 4; k++) {
            int value = a;
            if (k > 0) {
                value = (c >> (24 - 8*k)) & 0xFF;
                value = SVGRaster.Times(linear ? SVGFilter.LINEARIZED[value] : value*257, a);
            }
            ushort[] channel = plane[k];
            for (int i = 0; i < channel.Length; i++) {
                channel[i] = (ushort) value;
            }
        }
    }

    // Leaves of the plane what the coverage has.
    internal static void Keep(ushort[][] plane, ushort[] cover) {
        foreach (ushort[] channel in plane) {
            for (int i = 0; i < channel.Length; i++) {
                channel[i] = (ushort) SVGRaster.Times(channel[i], cover[i]);
            }
        }
    }

    // Draws the layer over what is in the plane.
    internal static void Over(ushort[][] plane, ushort[][] layer) {
        for (int i = 0; i < layer[0].Length; i++) {
            int alpha = layer[0][i];
            if (alpha == 0) {
                continue;
            }
            for (int k = 0; k < plane.Length; k++) {
                plane[k][i] = (ushort) Math.Min(ONE, SVGRaster.Times(plane[k][i], ONE - alpha) + layer[k][i]);
            }
        }
    }

    // Puts the two inputs of an feComposite together.
    private static void Composite(ushort[][] drawn, ushort[][] first, ushort[][] second, SVGFilterStep step) {
        if (step.operation.Equals("arithmetic")) {
            double[] k = step.k;
            for (int i = 0; i < drawn[0].Length; i++) {
                for (int n = 0; n < 4; n++) {
                    double va = (double) first[n][i]/(double) ONE;
                    double vb = (double) second[n][i]/(double) ONE;
                    int value = SVGRaster.Fixed(k[0]*va*vb + k[1]*va + k[2]*vb + k[3]);
                    drawn[n][i] = (ushort) ((n > 0) ? Math.Min(value, (int) drawn[0][i]) : value);
                }
            }
            return;
        }
        for (int i = 0; i < drawn[0].Length; i++) {
            int a = first[0][i];
            int b = second[0][i];
            int fa = ONE;
            int fb = ONE - a;
            switch (step.operation) {
                case "in":
                    fa = b;
                    fb = 0;
                    break;
                case "out":
                    fa = ONE - b;
                    fb = 0;
                    break;
                case "atop":
                    fa = b;
                    break;
                case "xor":
                    fa = ONE - b;
                    break;
                case "lighter":
                    fb = ONE;
                    break;
            }
            for (int n = 0; n < 4; n++) {
                drawn[n][i] = (ushort) Math.Min(ONE,
                        SVGRaster.Times(first[n][i], fa) + SVGRaster.Times(second[n][i], fb));
            }
        }
    }

    // Blends the first input with the second, under it.
    internal static void Blend(ushort[][] drawn, ushort[][] first, ushort[][] second, BlendMode? mode) {
        double[] over = new double[3];
        double[] backdrop = new double[3];
        for (int i = 0; i < drawn[0].Length; i++) {
            int a = first[0][i];
            int b = second[0][i];
            if (a == 0 || b == 0 || mode == null) {
                for (int n = 0; n < 4; n++) {
                    drawn[n][i] = (ushort) Math.Min(ONE, first[n][i] + SVGRaster.Times(second[n][i], ONE - a));
                }
                continue;
            }
            for (int n = 0; n < 3; n++) {
                over[n] = Math.Min(1.0, (double) first[n + 1][i]/(double) a);
                backdrop[n] = Math.Min(1.0, (double) second[n + 1][i]/(double) b);
            }
            double[] mixed = Blended(mode.Value, backdrop, over);
            drawn[0][i] = (ushort) Math.Min(ONE, a + SVGRaster.Times(b, ONE - a));
            int both = SVGRaster.Times(a, b);
            for (int n = 0; n < 3; n++) {
                int value = SVGRaster.Times(first[n + 1][i], ONE - b) + SVGRaster.Times(second[n + 1][i], ONE - a)
                        + SVGRaster.Times(SVGRaster.Fixed(mixed[n]), both);
                drawn[n + 1][i] = (ushort) Math.Min(ONE, value);
            }
        }
    }

    // Returns the color of the source blended with the backdrop, by the formulas of
    // ISO 32000-1, 11.3.5.
    private static double[] Blended(BlendMode mode, double[] b, double[] s) {
        switch (mode) {
            case BlendMode.HUE:
                return WithLuminosity(WithSaturation(s, SaturationOf(b)), LuminosityOf(b));
            case BlendMode.SATURATION:
                return WithLuminosity(WithSaturation(b, SaturationOf(s)), LuminosityOf(b));
            case BlendMode.COLOR:
                return WithLuminosity(s, LuminosityOf(b));
            case BlendMode.LUMINOSITY:
                return WithLuminosity(b, LuminosityOf(s));
        }
        double[] result = new double[3];
        for (int i = 0; i < 3; i++) {
            result[i] = BlendedChannel(mode, b[i], s[i]);
        }
        return result;
    }

    private static double Hard(double b, double s) {
        if (s <= 0.5) {
            return b*(2.0*s);
        }
        s = 2.0*s - 1.0;
        return b + s - b*s;
    }

    private static double BlendedChannel(BlendMode mode, double b, double s) {
        switch (mode) {
            case BlendMode.MULTIPLY:
                return b*s;
            case BlendMode.SCREEN:
                return b + s - b*s;
            case BlendMode.OVERLAY:
                return Hard(s, b);
            case BlendMode.DARKEN:
                return Math.Min(b, s);
            case BlendMode.LIGHTEN:
                return Math.Max(b, s);
            case BlendMode.COLOR_DODGE:
                if (b == 0.0) {
                    return 0.0;
                }
                return (s >= 1.0) ? 1.0 : Math.Min(1.0, b/(1.0 - s));
            case BlendMode.COLOR_BURN:
                if (b >= 1.0) {
                    return 1.0;
                }
                return (s <= 0.0) ? 0.0 : 1.0 - Math.Min(1.0, (1.0 - b)/s);
            case BlendMode.HARD_LIGHT:
                return Hard(b, s);
            case BlendMode.SOFT_LIGHT:
                if (s <= 0.5) {
                    return b - (1.0 - 2.0*s)*b*(1.0 - b);
                }
                double d = Math.Sqrt(b);
                if (b <= 0.25) {
                    d = ((16.0*b - 12.0)*b + 4.0)*b;
                }
                return b + (2.0*s - 1.0)*(d - b);
            case BlendMode.DIFFERENCE:
                return Math.Abs(b - s);
            case BlendMode.EXCLUSION:
                return b + s - 2.0*b*s;
        }
        return s;
    }

    private static double LuminosityOf(double[] c) {
        return 0.3*c[0] + 0.59*c[1] + 0.11*c[2];
    }

    private static double Least(double[] c) {
        return Math.Min(c[0], Math.Min(c[1], c[2]));
    }

    private static double Most(double[] c) {
        return Math.Max(c[0], Math.Max(c[1], c[2]));
    }

    private static double SaturationOf(double[] c) {
        return Most(c) - Least(c);
    }

    private static double[] WithLuminosity(double[] from, double luminosity) {
        double d = luminosity - LuminosityOf(from);
        double[] c = {from[0] + d, from[1] + d, from[2] + d};
        double l = LuminosityOf(c);
        double least = Least(c);
        double most = Most(c);
        for (int i = 0; i < 3; i++) {
            if (least < 0.0) {
                c[i] = l + (c[i] - l)*l/(l - least);
            }
            if (most > 1.0) {
                c[i] = l + (c[i] - l)*(1.0 - l)/(most - l);
            }
        }
        return c;
    }

    private static double[] WithSaturation(double[] c, double saturation) {
        double least = Least(c);
        double range = SaturationOf(c);
        double[] result = new double[3];
        for (int i = 0; i < 3; i++) {
            result[i] = (range > 0.0) ? (c[i] - least)*saturation/range : 0.0;
        }
        return result;
    }

    private static readonly double[] UNCHANGED = SVGFilter.FadeMatrix(1.0);

    // Changes the pixels by the matrix, which goes by the colors not times the alpha,
    // or leaves them as they are for none.
    private static void ColorMatrix(ushort[][] drawn, ushort[][] first, double[] m) {
        if (m == null) {
            m = UNCHANGED;
        }
        double[] from = new double[4];
        double[] to = new double[4];
        for (int i = 0; i < first[0].Length; i++) {
            int alpha = first[0][i];
            for (int k = 0; k < 3; k++) {
                from[k] = (alpha > 0) ? Math.Min(1.0, (double) first[k + 1][i]/(double) alpha) : 0.0;
            }
            from[3] = (double) alpha/(double) ONE;
            for (int row = 0; row < 4; row++) {
                to[row] = m[5*row]*from[0] + m[5*row + 1]*from[1] + m[5*row + 2]*from[2] + m[5*row + 3]*from[3]
                        + m[5*row + 4];
            }
            int a = SVGRaster.Fixed(to[3]);
            drawn[0][i] = (ushort) a;
            if (a > 0) {
                for (int k = 0; k < 3; k++) {
                    drawn[k + 1][i] = (ushort) SVGRaster.Times(SVGRaster.Fixed(to[k]), a);
                }
            }
        }
    }

    // Changes each channel by its function.
    private static void Transfer(ushort[][] drawn, ushort[][] first, SVGTransfer[] functions) {
        ushort[][] levels = new ushort[4][];
        for (int k = 0; k < 4; k++) {
            levels[k] = (functions[k] != null) ? functions[k].Levels() : null;
        }
        for (int i = 0; i < first[0].Length; i++) {
            long alpha = first[0][i];
            int a = Level(levels[0], (int) alpha);
            drawn[0][i] = (ushort) a;
            if (a == 0) {
                continue;
            }
            for (int k = 1; k < 4; k++) {
                int value = 0;
                if (alpha > 0) {
                    value = (int) Math.Min((long) ONE, ((long) first[k][i]*ONE + alpha/2)/alpha);
                }
                drawn[k][i] = (ushort) SVGRaster.Times(Level(levels[k], value), a);
            }
        }
    }

    private static int Level(ushort[] levels, int value) {
        return (levels == null) ? value : levels[(value*(SVGTransfer.LEVELS - 1) + ONE/2)/ONE];
    }

    // Sets each pixel to the sum of those around it, a pixel of the image apart, each
    // times its number in the kernel.
    private void Convolve(ushort[][] drawn, ushort[][] first, SVGConvolution c) {
        if (c == null || !raster.Spend(4L*width*height*c.kernel.Length)) {
            return;
        }
        // A pixel of the image in its own size apart, or one of these
        double unit = raster.scale*raster.image.scaled;
        if (raster.image.hasUnits) {
            unit = unit*SVGImage.PIXEL;
        }
        unit = Math.Max(1.0, Math.Floor(Math.Min(1e6, unit) + 0.5));
        int count = c.kernel.Length;
        int[] movesX = new int[count];      // Of the pixels, for each number of the kernel
        int[] movesY = new int[count];
        double[] numbers = new double[count];
        for (int row = 0; row < c.rows; row++) {
            for (int column = 0; column < c.columns; column++) {
                int i = row*c.columns + column;
                movesX[i] = WholeMove((double) (column - c.targetX)*unit);
                movesY[i] = WholeMove((double) (row - c.targetY)*unit);
                numbers[i] = c.kernel[count - 1 - i];
            }
        }
        bool none = c.edge.Equals("none");
        bool wrap = c.edge.Equals("wrap");
        double[] sums = new double[4];
        for (int y = 0; y < height; y++) {
            for (int x = 0; x < width; x++) {
                Array.Clear(sums, 0, 4);
                int at = y*width + x;
                for (int i = 0; i < count; i++) {
                    int px = x + movesX[i];
                    int py = y + movesY[i];
                    if (px < 0 || py < 0 || px >= width || py >= height) {
                        if (none) {
                            continue;
                        }
                        if (wrap) {
                            px = Wrapped(px, width);
                            py = Wrapped(py, height);
                        } else {
                            px = Math.Max(0, Math.Min(width - 1, px));
                            py = Math.Max(0, Math.Min(height - 1, py));
                        }
                    }
                    int from = py*width + px;
                    for (int k = 0; k < 4; k++) {
                        double value;
                        if (k > 0 && c.keepsAlpha && first[0][from] > 0) {
                            value = (double) first[k][from]/(double) first[0][from];
                        } else {
                            value = (double) first[k][from]/(double) ONE;
                        }
                        sums[k] += numbers[i]*value;
                    }
                }
                double alpha = (double) first[0][at]/(double) ONE;
                double bias = c.bias*alpha;     // None where there is nothing
                if (!c.keepsAlpha) {
                    alpha = Math.Max(0.0, Math.Min(1.0, sums[0] + bias));
                }
                drawn[0][at] = (ushort) SVGRaster.Fixed(alpha);
                for (int k = 1; k < 4; k++) {
                    if (c.keepsAlpha) {
                        double value = Math.Max(0.0, Math.Min(1.0, sums[k] + c.bias));
                        drawn[k][at] = (ushort) SVGRaster.Fixed(value*alpha);
                    } else {
                        drawn[k][at] = (ushort) SVGRaster.Fixed(Math.Min(alpha, sums[k] + bias));
                    }
                }
            }
        }
    }

    // Returns the number of pixels nearest to a move, which may be far.
    private static int WholeMove(double move) {
        return (int) Math.Floor(Math.Max(-1e6, Math.Min(1e6, move)) + 0.5);
    }

    // Returns the index in a row that goes round.
    private static int Wrapped(int i, int size) {
        i %= size;
        return (i < 0) ? i + size : i;
    }

    // Takes each pixel from where the colors of the second input say.
    private void Displace(ushort[][] drawn, ushort[][] first, ushort[][] second, double scale, int[] channels) {
        double[] m = matrix;
        double[] move = new double[2];
        for (int i = 0; i < drawn[0].Length; i++) {
            int alpha = second[0][i];
            for (int k = 0; k < 2; k++) {
                double value = 0.0;
                if (channels[k] == 0) {
                    value = (double) alpha/(double) ONE;
                } else if (alpha > 0) {
                    value = Math.Min(1.0, (double) second[channels[k]][i]/(double) alpha);
                }
                move[k] = scale*(value - 0.5);
            }
            int x = i%width + WholeMove(m[0]*move[0] + m[2]*move[1]);
            int y = i/width + WholeMove(m[1]*move[0] + m[3]*move[1]);
            if (x < 0 || y < 0 || x >= width || y >= height) {
                continue;
            }
            for (int k = 0; k < 4; k++) {
                drawn[k][i] = first[k][y*width + x];
            }
        }
    }

    // Repeats what is in the box.
    private void Tile(ushort[][] drawn, ushort[][] first, SVGBox box) {
        double w = box.x1 - box.x0;
        double h = box.y1 - box.y0;
        if (!(w > 0.0 && h > 0.0)) {
            return;
        }
        for (int i = 0; i < drawn[0].Length; i++) {
            double x;
            double y;
            PointOf(i%width, i/width, out x, out y);
            x = x - Math.Floor((x - box.x0)/w)*w;
            y = y - Math.Floor((y - box.y0)/h)*h;
            double px;
            double py;
            PixelOf(x, y, out px, out py);
            int column = (int) Math.Floor(Math.Max(-1.0, Math.Min(1e6, px)));
            int row = (int) Math.Floor(Math.Max(-1.0, Math.Min(1e6, py)));
            if (column < 0 || row < 0 || column >= width || row >= height) {
                continue;
            }
            for (int k = 0; k < 4; k++) {
                drawn[k][i] = first[k][row*width + column];
            }
        }
    }

    // Draws what an feImage names: a picture in its box, or an element in the user
    // space.
    private void Image(ushort[][] drawn, SVGFilterImage from, SVGBox box) {
        if (box.IsEmpty() || (from.tile == null && from.picture == null)) {
            return;
        }
        double w = box.x1 - box.x0;
        double h = box.y1 - box.y0;
        if (from.tile != null) {
            // Its user space starts at the corner of the subregion, as in a browser
            double[] fitted = {1.0, 0.0, 0.0, 1.0, box.x0, box.y0};
            if (from.width > 0.0) {
                double[] to = SVGReader.Fit(new List<double> {0.0, 0.0, from.width, from.height}, w, h, from.aspect);
                fitted = new double[] {to[0], 0.0, 0.0, to[1], box.x0 + to[2], box.y0 + to[3]};
            }
            raster.DrawApart(drawn, from.tile.paths, SVGState.Multiply(
                    SVGState.Multiply(matrix, fitted), SVGGradient.Inverse(from.tile.matrix)));
            return;
        }
        ImageData data = from.picture;
        double wide = (double) data.pixelWidth;
        double high = (double) data.pixelHeight;
        double[] fit = SVGReader.Fit(new List<double> {0.0, 0.0, wide, high}, w, h, from.aspect);
        double[] placed = SVGState.Multiply(element.matrix, new double[] {
            wide*fit[0], 0.0, 0.0, high*fit[1], box.x0 + fit[2], box.y0 + fit[3]});
        SVGPath path = new SVGPath();
        path.operations = new SVGBox(0.0, 0.0, 1.0, 1.0).Operations(placed);
        path.picture = new SVGPicture(data, placed);
        int outer = raster.outerClips;
        raster.outerClips = 0;
        raster.DrawPicture(drawn, path);
        raster.outerClips = outer;
    }
}
}   // End of PDFjet.NET namespace
