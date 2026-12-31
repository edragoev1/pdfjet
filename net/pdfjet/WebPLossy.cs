/*
 * WebPLossy.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.IO;

namespace PDFjet.NET {
/// <summary>
/// The decoder of a lossy WebP image, a key frame of VP8.
/// </summary>
internal sealed class WebPLossy {
    // The predictions of a macroblock and of its blocks of 4 by 4 pixels. The
    // first four are of both.
    private const int DC = 0;                // The average of the pixels above and to the left
    private const int TRUE_MOTION = 1;       // The pixel above and that to the left, less the one between
    private const int VERTICAL = 2;          // The pixels above
    private const int HORIZONTAL = 3;        // The pixels to the left
    private const int LEFT_DOWN = 4;
    private const int RIGHT_DOWN = 5;
    private const int VERTICAL_RIGHT = 6;
    private const int VERTICAL_LEFT = 7;
    private const int HORIZONTAL_DOWN = 8;
    private const int HORIZONTAL_UP = 9;
    private const int BLOCKS_4 = 10;         // A macroblock whose 16 blocks have each their own

    private readonly int columns;      // Of macroblocks, 16 by 16 pixels
    private readonly int rows;

    private Bools header;           // The header and the predictions
    private Bools[] parts;          // The coefficients, of a row of macroblocks each in turn

    private bool segmented = false;      // If a macroblock has one of four levels
    private bool readsSegments = false;
    private bool segmentAbsolute = false;
    private readonly int[] segmentQuantity = new int[4];
    private readonly int[] segmentLevel = new int[4];
    private readonly int[] segmentChances = {255, 255, 255};

    private bool simpleFilter;
    private int filterLevel;
    private int sharpness;
    private bool filterDeltas;
    private int intraDelta = 0;     // The change of the level of a macroblock, all of a key frame
    private int blocks4Delta = 0;   // and of one whose blocks have each a prediction

    // The factors of the first coefficient of a block and of the others, for the
    // blocks of the luma, of its averages, and of the chroma, by the segment
    private readonly int[][] lumaFactors = new int[4][];
    private readonly int[][] averagesFactors = new int[4][];
    private readonly int[][] chromaFactors = new int[4][];
    private bool skips;
    private int skipChance;
    private readonly int[] chances = new int[1056];    // By the kind of the block, the band, the context and the node

    // The planes, with a column to the left and a row above of the pixels outside
    // the image, and four pixels to the right in the rows of the luma
    private readonly byte[] yPlane;
    private readonly byte[] uPlane;
    private readonly byte[] vPlane;
    private readonly int yStride;
    private readonly int uvStride;
    private readonly int[] aboveModes;                 // The predictions of the blocks above, four a macroblock
    private readonly int[] leftModes = new int[4];
    private readonly int[] aboveFull;                  // If the blocks above had coefficients: 4 Y, 2 U, 2 V, averages
    private readonly int[] leftFull = new int[9];
    private readonly int[] filterLevels;               // Of the macroblocks
    private readonly bool[] filterInner;            // If the edges of the blocks in it are smoothed too
    private readonly short[] coefficients = new short[400];    // Of 16 blocks of Y, 4 of U, 4 of V and the averages
    private readonly int[] modes = new int[16];        // The predictions of the blocks of the macroblock
    private readonly bool[] hasBlock = new bool[25];     // The blocks with coefficients other than 0
    private readonly int[] edge = new int[13];
    private readonly int[] sums = new int[16];

    // Returns the size in the header of a lossy image, 10 bytes.
    internal static int[] SizeOf(byte[] buf, int at, int end) {
        if (end - at < 10) {
            throw new EndOfStreamException(WebPImage.END);
        }
        // The first bit is 0 for a key frame, one drawn without another before it;
        // the version and the bit of a frame that is shown follow
        if ((buf[at] & 1) != 0 || ((buf[at] >> 1) & 7) > 3 || (buf[at] & 0x10) == 0 ||
                (buf[at + 3] & 0xFF) != 0x9D || buf[at + 4] != 0x01 || buf[at + 5] != 0x2A) {
            throw new InvalidDataException("Invalid header of the lossy WebP image.");
        }
        int width = ((buf[at + 6] & 0xFF) | ((buf[at + 7] & 0xFF) << 8)) & 0x3FFF;
        int height = ((buf[at + 8] & 0xFF) | ((buf[at + 9] & 0xFF) << 8)) & 0x3FFF;
        if (width == 0 || height == 0) {
            throw new InvalidDataException("Invalid size of the lossy WebP image.");
        }
        return new int[] {width, height};
    }

    /// <summary>
    /// Reads the bits of a lossy image, each coded with the probability that it is
    /// 0, of 256.
    /// </summary>
    private sealed class Bools {
        private readonly byte[] data;
        private readonly int end;
        private readonly bool invalid;
        private int next;           // The next byte
        private long value = 0;     // The bits read, less the start of the interval
        private int count = -8;     // How many of them are past the first 8
        private int width = 255;    // The width of the interval, 128 to 255
        private int past = 0;       // The bytes of zeros read past the end

        internal Bools(byte[] data, int at, int end) {
            this.data = data;
            this.next = at;
            this.end = end;
            // The number the data is starts below the interval's width, which is 255
            this.invalid = at < end && data[at] == 255;
        }

        // Reads a bit that is 0 with the probability, of 256.
        internal int Bit(int probability) {
            while (count < 0) {
                value <<= 8;
                if (next < end) {
                    value += data[next] & 0xFF;
                    next++;
                } else {
                    past++;
                }
                count += 8;
            }
            int split = 1 + (((width - 1)*probability) >> 8);
            long at = (long) split << count;
            int bit = 0;
            if (value >= at) {
                value -= at;
                width -= split;
                bit = 1;
            } else {
                width = split;
            }
            while (width < 128) {
                width <<= 1;
                count--;
            }
            return bit;
        }

        internal bool Flag() {
            return Bit(128) == 1;
        }

        // Reads a number of n bits, the first the largest.
        internal int Number(int n) {
            int number = 0;
            for (; n > 0; n--) {
                number = (number << 1) | Bit(128);
            }
            return number;
        }

        // Reads a bit and, when it is 1, a number of n bits and its sign, or
        // returns 0.
        internal int Optional(int n) {
            if (!Flag()) {
                return 0;
            }
            int number = Number(n);
            return Flag() ? -number : number;
        }

        // Throws when the reader went past the end of its data. A writer may leave
        // out the last bytes when they are 0. Throws too when no writer makes the data.
        internal void Check() {
            if (invalid) {
                throw new InvalidDataException("Invalid data of the lossy WebP image.");
            }
            if (past > 8) {
                throw new EndOfStreamException(WebPImage.END);
            }
        }
    }

    // Decodes the image into its planes.
    internal WebPLossy(byte[] buf, int at, int end, int width, int height) {
        columns = (width + 15) >> 4;
        rows = (height + 15) >> 4;
        ReadHeader(buf, at, end);
        yStride = 16*columns + 5;
        uvStride = 8*columns + 1;
        yPlane = Plane(yStride, 16*rows);
        uPlane = Plane(uvStride, 8*rows);
        vPlane = Plane(uvStride, 8*rows);
        aboveModes = new int[4*columns];
        aboveFull = new int[9*columns];
        filterLevels = new int[columns*rows];
        filterInner = new bool[columns*rows];
        for (int row = 0; row < rows; row++) {
            for (int i = 0; i < 4; i++) {
                leftModes[i] = DC;
            }
            for (int i = 0; i < 9; i++) {
                leftFull[i] = 0;
            }
            Bools part = parts[row % parts.Length];
            for (int column = 0; column < columns; column++) {
                ReadMacroblock(row, column, part);
            }
            header.Check();
            part.Check();
        }
        if (filterLevel > 0) {
            Smooth();
        }
    }

    // Returns a plane with 127 above the image and 129 to its left.
    private static byte[] Plane(int stride, int rows) {
        byte[] pixels = new byte[stride*(rows + 1)];
        for (int i = 0; i < stride; i++) {
            pixels[i] = 127;
        }
        for (int i = stride; i < pixels.Length; i += stride) {
            pixels[i] = (byte) 129;
        }
        return pixels;
    }

    // Reads the header of the frame.
    private void ReadHeader(byte[] buf, int at, int end) {
        int size = WebPImage.Uint24(buf, at) >> 5;
        at += 10;
        if (size > end - at) {
            throw new EndOfStreamException(WebPImage.END);
        }
        Bools r = new Bools(buf, at, at + size);
        header = r;
        at += size;
        r.Check();
        r.Number(2);    // The color space, of which there is one, and if values can be past 255
        segmented = r.Flag();
        if (segmented) {
            readsSegments = r.Flag();
            if (r.Flag()) {
                segmentAbsolute = r.Flag();
                for (int i = 0; i < 4; i++) {
                    segmentQuantity[i] = r.Optional(7);
                }
                for (int i = 0; i < 4; i++) {
                    segmentLevel[i] = r.Optional(6);
                }
            }
            if (readsSegments) {
                for (int i = 0; i < 3; i++) {
                    if (r.Flag()) {
                        segmentChances[i] = r.Number(8);
                    }
                }
            }
        }
        simpleFilter = r.Flag();
        filterLevel = r.Number(6);
        sharpness = r.Number(3);
        filterDeltas = r.Flag();
        if (filterDeltas && r.Flag()) {
            // Four of the frame a macroblock is predicted from, the first this one,
            // and four of its prediction, the first that of 16 blocks
            for (int i = 0; i < 8; i++) {
                int delta = r.Optional(6);
                if (i == 0) {
                    intraDelta = delta;
                } else if (i == 4) {
                    blocks4Delta = delta;
                }
            }
        }
        ReadParts(buf, at, end, 1 << r.Number(2));
        ReadFactors();
        r.Number(1);    // If the probabilities are kept for the next frame
        for (int i = 0; i < chances.Length; i++) {
            chances[i] = WebPTables.CHANCES[i];
            if (r.Bit(WebPTables.CHANCE_UPDATES[i]) == 1) {
                chances[i] = r.Number(8);
            }
        }
        skips = r.Flag();
        if (skips) {
            skipChance = r.Number(8);
        }
        r.Check();
    }

    // Finds the parts of the coefficients, whose lengths, but for the last, come
    // before them.
    private void ReadParts(byte[] buf, int lengths, int end, int number) {
        if (3*(number - 1) > end - lengths) {
            throw new EndOfStreamException(WebPImage.END);
        }
        int at = lengths + 3*(number - 1);
        parts = new Bools[number];
        for (int i = 0; i < number; i++) {
            int partEnd = end;
            if (i < number - 1) {
                int length = WebPImage.Uint24(buf, lengths + 3*i);
                if (length > end - at) {
                    throw new EndOfStreamException(WebPImage.END);
                }
                partEnd = at + length;
            }
            parts[i] = new Bools(buf, at, partEnd);
            at = partEnd;
        }
    }

    // Reads the factors of the coefficients, one set or one for each of the four
    // segments.
    private void ReadFactors() {
        int common = header.Number(7);
        int[] deltas = new int[5];
        for (int i = 0; i < 5; i++) {
            deltas[i] = header.Optional(4);
        }
        for (int i = 0; i < 4; i++) {
            int index = common;
            if (segmented) {
                index = segmentQuantity[i] + (segmentAbsolute ? 0 : common);
            }
            lumaFactors[i] = new int[] {
                    WebPTables.FIRST_FACTORS[FactorIndex(index + deltas[0])],
                    WebPTables.OTHER_FACTORS[FactorIndex(index)]};
            averagesFactors[i] = new int[] {
                    2*WebPTables.FIRST_FACTORS[FactorIndex(index + deltas[1])],
                    Math.Max(8, WebPTables.OTHER_FACTORS[FactorIndex(index + deltas[2])]*155/100)};
            chromaFactors[i] = new int[] {
                    Math.Min(132, WebPTables.FIRST_FACTORS[FactorIndex(index + deltas[3])]),
                    WebPTables.OTHER_FACTORS[FactorIndex(index + deltas[4])]};
        }
    }

    private static int FactorIndex(int index) {
        return Math.Min(127, Math.Max(0, index));
    }

    // Reads a macroblock, its predictions and its coefficients, and draws it.
    private void ReadMacroblock(int row, int column, Bools part) {
        Bools r = header;
        int segment = 0;
        if (readsSegments) {
            if (r.Bit(segmentChances[0]) == 0) {
                segment = r.Bit(segmentChances[1]);
            } else {
                segment = 2 + r.Bit(segmentChances[2]);
            }
        }
        bool skipped = skips && r.Bit(skipChance) == 1;
        int mode = ReadLumaMode(4*column);
        int chromaMode = DC;
        if (r.Bit(142) == 1) {
            if (r.Bit(114) == 0) {
                chromaMode = VERTICAL;
            } else if (r.Bit(183) == 0) {
                chromaMode = HORIZONTAL;
            } else {
                chromaMode = TRUE_MOTION;
            }
        }

        int above = 9*column;
        bool coded = false;
        for (int i = 0; i < 25; i++) {
            hasBlock[i] = false;
        }
        if (skipped) {
            // The averages of a macroblock without them are those of the last one
            // that has them
            int last = (mode == BLOCKS_4) ? 8 : 9;
            for (int i = 0; i < last; i++) {
                aboveFull[above + i] = 0;
                leftFull[i] = 0;
            }
        } else {
            for (int i = 0; i < 400; i++) {
                coefficients[i] = 0;
            }
            coded = ReadCoefficients(part, mode, above, segment);
        }
        SetFilter(row*columns + column, segment, mode, coded);

        int y = (16*row + 1)*yStride + 16*column + 1;
        if (mode == BLOCKS_4) {
            DrawBlocks(y, row, column);
        } else {
            Predict(yPlane, y, yStride, 16, mode, row > 0, column > 0);
            for (int i = 0; i < 16; i++) {
                if (hasBlock[i]) {
                    AddBlock(yPlane, y + 4*(i >> 2)*yStride + 4*(i & 3), yStride, 16*i);
                }
            }
        }
        int at = (8*row + 1)*uvStride + 8*column + 1;
        for (int i = 0; i < 2; i++) {
            byte[] plane = (i == 0) ? uPlane : vPlane;
            Predict(plane, at, uvStride, 8, chromaMode, row > 0, column > 0);
            for (int j = 0; j < 4; j++) {
                int block = 16 + 4*i + j;
                if (hasBlock[block]) {
                    AddBlock(plane, at + 4*(j >> 1)*uvStride + 4*(j & 1), uvStride, 16*block);
                }
            }
        }
    }

    // Reads the prediction of the luma of a macroblock, and those of its blocks,
    // each by those above and to the left of it.
    private int ReadLumaMode(int above) {
        Bools r = header;
        if (r.Bit(145) == 0) {
            for (int i = 0; i < 16; i++) {
                int x = above + (i & 3);
                int y = i >> 2;
                int mode = ReadBlockMode(r, 9*(10*aboveModes[x] + leftModes[y]));
                modes[i] = mode;
                aboveModes[x] = mode;
                leftModes[y] = mode;
            }
            return BLOCKS_4;
        }
        int all = DC;
        if (r.Bit(156) == 0) {
            if (r.Bit(163) == 1) {
                all = VERTICAL;
            }
        } else if (r.Bit(128) == 0) {
            all = HORIZONTAL;
        } else {
            all = TRUE_MOTION;
        }
        for (int i = 0; i < 4; i++) {
            aboveModes[above + i] = all;
            leftModes[i] = all;
        }
        return all;
    }

    // Reads the prediction of a block of 4 by 4 pixels, with the probabilities at
    // the offset.
    private static int ReadBlockMode(Bools r, int at) {
        int[] c = WebPTables.MODE_CHANCES;
        if (r.Bit(c[at]) == 0) {
            return DC;
        }
        if (r.Bit(c[at + 1]) == 0) {
            return TRUE_MOTION;
        }
        if (r.Bit(c[at + 2]) == 0) {
            return VERTICAL;
        }
        if (r.Bit(c[at + 3]) == 0) {
            if (r.Bit(c[at + 4]) == 0) {
                return HORIZONTAL;
            }
            return (r.Bit(c[at + 5]) == 0) ? RIGHT_DOWN : VERTICAL_RIGHT;
        }
        if (r.Bit(c[at + 6]) == 0) {
            return LEFT_DOWN;
        }
        if (r.Bit(c[at + 7]) == 0) {
            return VERTICAL_LEFT;
        }
        return (r.Bit(c[at + 8]) == 0) ? HORIZONTAL_DOWN : HORIZONTAL_UP;
    }

    // Reads the coefficients of the blocks of a macroblock, and returns whether it
    // has any.
    private bool ReadCoefficients(Bools r, int mode, int above, int segment) {
        bool coded = false;
        int kind = 3;       // Of the blocks of the luma: whole, or without their averages
        int first = 0;
        if (mode != BLOCKS_4) {
            kind = 0;
            first = 1;
            if (ReadBlock(r, 1, above + 8, 8, 0, averagesFactors[segment], 384)) {
                coded = true;
                UndoAverages();
                for (int i = 0; i < 16; i++) {
                    hasBlock[i] = coefficients[16*i] != 0;
                }
            }
        }
        for (int i = 0; i < 16; i++) {
            if (ReadBlock(r, kind, above + (i & 3), i >> 2, first, lumaFactors[segment], 16*i)) {
                coded = true;
                hasBlock[i] = true;
            }
        }
        for (int i = 16; i < 24; i++) {
            // Two across and two down of U, and then of V
            int plane = 4 + 2*((i - 16) >> 2);
            if (ReadBlock(r, 2, above + plane + (i & 1), plane + ((i >> 1) & 1), 0, chromaFactors[segment], 16*i)) {
                coded = true;
                hasBlock[i] = true;
            }
        }
        return coded;
    }

    // Reads the coefficients of a block, times their factors, from the first given,
    // and returns false for a block that ends before the first. The context is how
    // many of the blocks above and to the left had any.
    private bool ReadBlock(Bools r, int kind, int above, int left, int first, int[] factors, int block) {
        bool full = ReadBlock(r, kind, aboveFull[above] + leftFull[left], first, factors, block);
        aboveFull[above] = full ? 1 : 0;
        leftFull[left] = aboveFull[above];
        return full;
    }

    private bool ReadBlock(Bools r, int kind, int context, int first, int[] factors, int block) {
        int kindAt = 264*kind;
        int at = kindAt + 33*WebPTables.BANDS[first] + 11*context;
        if (r.Bit(chances[at]) == 0) {
            return false;
        }
        int i = first;
        while (true) {
            // A coefficient of 0 is not the last, so the end is not asked after it
            if (r.Bit(chances[at + 1]) == 0) {
                i++;
                if (i == 16) {
                    return true;
                }
                at = kindAt + 33*WebPTables.BANDS[i];
                continue;
            }
            int value = 1;
            if (r.Bit(chances[at + 2]) == 1) {
                value = ReadValue(r, at);
            }
            int next = (value > 1) ? 22 : 11;
            if (r.Flag()) {
                value = -value;
            }
            // In 16 bits, as the specification has it
            coefficients[block + WebPTables.ZIGZAG[i]] = (short) (value*factors[(i == 0) ? 0 : 1]);
            i++;
            if (i == 16) {
                return true;
            }
            at = kindAt + 33*WebPTables.BANDS[i] + next;
            if (r.Bit(chances[at]) == 0) {
                return true;
            }
        }
    }

    // Reads a coefficient of 2 or more, without its sign.
    private int ReadValue(Bools r, int at) {
        if (r.Bit(chances[at + 3]) == 0) {
            if (r.Bit(chances[at + 4]) == 0) {
                return 2;
            }
            return 3 + r.Bit(chances[at + 5]);
        }
        // The ranges of the values, each with the probabilities of its bits
        int kind;
        if (r.Bit(chances[at + 6]) == 0) {
            kind = r.Bit(chances[at + 7]);
        } else if (r.Bit(chances[at + 8]) == 0) {
            kind = 2 + r.Bit(chances[at + 9]);
        } else {
            kind = 4 + r.Bit(chances[at + 10]);
        }
        int value = 0;
        int[] extra = WebPTables.EXTRA_CHANCES[kind];
        for (int i = 0; i < extra.Length; i++) {
            value = (value << 1) | r.Bit(extra[i]);
        }
        return WebPTables.EXTRA_BASES[kind] + value;
    }

    // Undoes the Walsh-Hadamard transform of the averages of the 16 blocks of the
    // luma, and makes each the first coefficient of its block.
    private void UndoAverages() {
        short[] input = coefficients;
        int[] t = sums;
        for (int i = 0; i < 4; i++) {
            int at = 384 + i;
            int a = input[at] + input[at + 12];
            int b = input[at + 4] + input[at + 8];
            int c = input[at + 4] - input[at + 8];
            int d = input[at] - input[at + 12];
            t[i] = (short) (a + b);
            t[4 + i] = (short) (c + d);
            t[8 + i] = (short) (a - b);
            t[12 + i] = (short) (d - c);
        }
        for (int i = 0; i < 16; i += 4) {
            int a = t[i] + t[i + 3] + 3;
            int b = t[i + 1] + t[i + 2];
            int c = t[i + 1] - t[i + 2];
            int d = t[i] - t[i + 3] + 3;
            input[16*i] = (short) ((a + b) >> 3);
            input[16*i + 16] = (short) ((c + d) >> 3);
            input[16*i + 32] = (short) ((a - b) >> 3);
            input[16*i + 48] = (short) ((d - c) >> 3);
        }
    }

    private const int COSINE = 20091;    // sqrt(2)*cos(pi/8) - 1, of 65,536
    private const int SINE = 35468;      // sqrt(2)*sin(pi/8), of 65,536

    // Undoes the cosine transform of the block of 4 by 4 pixels whose coefficients
    // are at the offset, and adds it to the prediction in the plane.
    private void AddBlock(byte[] plane, int at, int stride, int block) {
        short[] input = coefficients;
        int[] t = sums;
        for (int i = 0; i < 4; i++) {
            int i0 = input[block + i];
            int i1 = input[block + 4 + i];
            int i2 = input[block + 8 + i];
            int i3 = input[block + 12 + i];
            int a = i0 + i2;
            int b = i0 - i2;
            int c = ((i1*SINE) >> 16) - i3 - ((i3*COSINE) >> 16);
            int d = i1 + ((i1*COSINE) >> 16) + ((i3*SINE) >> 16);
            t[i] = (short) (a + d);
            t[4 + i] = (short) (b + c);
            t[8 + i] = (short) (b - c);
            t[12 + i] = (short) (a - d);
        }
        for (int i = 0; i < 16; i += 4) {
            int i0 = t[i] + 4;
            int i1 = t[i + 1];
            int i2 = t[i + 2];
            int i3 = t[i + 3];
            int a = i0 + i2;
            int b = i0 - i2;
            int c = ((i1*SINE) >> 16) - i3 - ((i3*COSINE) >> 16);
            int d = i1 + ((i1*COSINE) >> 16) + ((i3*SINE) >> 16);
            Move(plane, at, (a + d) >> 3);
            Move(plane, at + 1, (b + c) >> 3);
            Move(plane, at + 2, (b - c) >> 3);
            Move(plane, at + 3, (a - d) >> 3);
            at += stride;
        }
    }

    // Draws the prediction of a square of the plane, 16 pixels of the luma or 8 of
    // the chroma, from the row above it and the column to its left.
    private static void Predict(
            byte[] plane, int at, int stride, int size, int mode, bool hasAbove, bool hasLeft) {
        if (mode == VERTICAL) {
            for (int y = 0; y < size; y++) {
                Array.Copy(plane, at - stride, plane, at + y*stride, size);
            }
        } else if (mode == HORIZONTAL) {
            for (int y = 0; y < size; y++) {
                Fill(plane, at + y*stride, size, plane[at + y*stride - 1]);
            }
        } else if (mode == TRUE_MOTION) {
            PredictTrueMotion(plane, at, stride, size);
        } else {
            // The average of the pixels that are in the image
            int sum = 0;
            int number = 0;
            if (hasAbove) {
                for (int x = 0; x < size; x++) {
                    sum += plane[at - stride + x] & 0xFF;
                }
                number += size;
            }
            if (hasLeft) {
                for (int y = 0; y < size; y++) {
                    sum += plane[at + y*stride - 1] & 0xFF;
                }
                number += size;
            }
            int average = (number > 0) ? (sum + number/2)/number : 128;
            for (int y = 0; y < size; y++) {
                Fill(plane, at + y*stride, size, (byte) average);
            }
        }
    }

    // Sets the pixels from the offset to the value.
    private static void Fill(byte[] plane, int at, int size, byte value) {
        for (int i = at; i < at + size; i++) {
            plane[i] = value;
        }
    }

    // Draws a square of the plane, each pixel the one above the square and the one to
    // its left, less the one at the corner.
    private static void PredictTrueMotion(byte[] plane, int at, int stride, int size) {
        int above = at - stride;
        int corner = plane[above - 1] & 0xFF;
        for (int y = 0; y < size; y++) {
            int row = at + y*stride;
            int change = (plane[row - 1] & 0xFF) - corner;
            for (int x = 0; x < size; x++) {
                plane[row + x] = (byte) WebPImage.Clamp((plane[above + x] & 0xFF) + change);
            }
        }
    }

    // Draws the luma of a macroblock whose blocks have each a prediction.
    private void DrawBlocks(int at, int row, int column) {
        // The four pixels above and to the right of the macroblock are those of its
        // blocks at the right that are lower too, as the macroblock there is not
        // drawn. There are none for the last of a row but the first
        int corner = at - yStride + 16;
        bool last = row > 0 && column == columns - 1;
        for (int i = 0; i < 16; i++) {
            int block = at + 4*(i >> 2)*yStride + 4*(i & 3);
            // The pixels to the left, from below, the corner and those above
            for (int j = 0; j < 4; j++) {
                edge[3 - j] = yPlane[block + j*yStride - 1] & 0xFF;
            }
            for (int j = 0; j < 9; j++) {
                int pixel = block - yStride - 1 + j;
                if (j > 4 && (i & 3) == 3) {
                    pixel = last ? corner - 1 : corner + j - 5;
                }
                edge[4 + j] = yPlane[pixel] & 0xFF;
            }
            PredictBlock(block, modes[i]);
            if (hasBlock[i]) {
                AddBlock(yPlane, block, yStride, 16*i);
            }
        }
    }

    // Returns the average of three pixels of the edge, the one in the middle twice.
    private byte Three(int i) {
        return (byte) ((edge[i - 1] + 2*edge[i] + edge[i + 1] + 2) >> 2);
    }

    // Returns the average of two pixels of the edge.
    private byte Two(int i) {
        return (byte) ((edge[i] + edge[i + 1] + 1) >> 1);
    }

    // Draws the prediction of a block of 4 by 4 pixels of the luma from its edge: the
    // four pixels to its left from below, the corner, and eight above.
    private void PredictBlock(int at, int mode) {
        if (mode == TRUE_MOTION) {
            PredictTrueMotion(yPlane, at, yStride, 4);
            return;
        }
        int sum = 4;
        for (int i = 0; i < 4; i++) {
            sum += edge[i] + edge[5 + i];
        }
        for (int y = 0; y < 4; y++) {
            for (int x = 0; x < 4; x++) {
                byte pixel;
                if (mode == DC) {
                    pixel = (byte) (sum >> 3);
                } else if (mode == VERTICAL) {
                    pixel = Three(5 + x);
                } else if (mode == HORIZONTAL) {
                    pixel = (y < 3) ? Three(3 - y) : LastLeft();
                } else if (mode == LEFT_DOWN) {
                    pixel = (x + y == 6) ? (byte) ((edge[11] + 3*edge[12] + 2) >> 2) : Three(6 + x + y);
                } else if (mode == RIGHT_DOWN) {
                    pixel = Three(4 + x - y);
                } else if (mode == VERTICAL_RIGHT) {
                    // Two pixels down for one across: along the row above, between its
                    // pixels in the even rows, and then down the column to the left
                    int place = 2*x - y;
                    pixel = (place < 0) ? Three(5 + place) :
                            (((place & 1) == 0) ? Two(4 + place/2) : Three(5 + place/2));
                } else if (mode == HORIZONTAL_DOWN) {
                    // The same, across for down
                    int place = 2*y - x;
                    pixel = (place < 0) ? Three(3 - place) :
                            (((place & 1) == 0) ? Two(3 - place/2) : Three(3 - place/2));
                } else if (mode == VERTICAL_LEFT) {
                    if (x == 3 && y >= 2) {     // These two do not follow the others
                        pixel = Three(8 + y);
                    } else {
                        pixel = ((y & 1) == 0) ? Two(5 + x + y/2) : Three(6 + x + y/2);
                    }
                } else {    // HORIZONTAL_UP
                    int place = 2*y + x;
                    if (place > 5) {
                        pixel = (byte) edge[0];
                    } else if (place == 5) {
                        pixel = LastLeft();
                    } else {
                        pixel = ((place & 1) == 0) ? Two(2 - place/2) : Three(2 - place/2);
                    }
                }
                yPlane[at + y*yStride + x] = pixel;
            }
        }
    }

    // Returns the average of the last two pixels to the left, which have none below.
    private byte LastLeft() {
        return (byte) ((edge[1] + 3*edge[0] + 2) >> 2);
    }

    // Sets how the edges of a macroblock are smoothed.
    private void SetFilter(int macroblock, int segment, int mode, bool coded) {
        int level = filterLevel;
        if (segmented) {
            level = segmentLevel[segment] + (segmentAbsolute ? 0 : level);
            level = Math.Min(63, Math.Max(0, level));
        }
        if (filterDeltas) {
            level += intraDelta;
            if (mode == BLOCKS_4) {
                level += blocks4Delta;
            }
            level = Math.Min(63, Math.Max(0, level));
        }
        filterLevels[macroblock] = level;
        filterInner[macroblock] = coded || mode == BLOCKS_4;
    }

    // Smooths the edges of the macroblocks and of the blocks in them, once all of
    // them are drawn: for each the edge to its left, those down it, the edge above it
    // and those across it.
    private void Smooth() {
        for (int row = 0; row < rows; row++) {
            for (int column = 0; column < columns; column++) {
                int level = filterLevels[row*columns + column];
                if (level == 0) {
                    continue;
                }
                bool hasInner = filterInner[row*columns + column];
                int inside = level;     // The most two pixels on a side of the edge differ
                if (sharpness > 0) {
                    inside >>= (sharpness > 4) ? 2 : 1;
                    inside = Math.Min(inside, 9 - sharpness);
                }
                inside = Math.Max(inside, 1);
                int inner = 2*level + inside;       // The most the pixels across it do
                int outer = inner + 4;
                int steep = (level >= 40) ? 2 : ((level >= 15) ? 1 : 0);
                int y = (16*row + 1)*yStride + 16*column + 1;
                int uv = (8*row + 1)*uvStride + 8*column + 1;
                for (int pass = 0; pass < 2; pass++) {
                    // The pixels across the edge are a step from one another, and
                    // those along it another step
                    bool down = pass == 0;
                    int across = down ? 1 : yStride;
                    int along = down ? yStride : 1;
                    int acrossUV = down ? 1 : uvStride;
                    int alongUV = down ? uvStride : 1;
                    bool first = (down ? column : row) == 0;
                    if (simpleFilter) {
                        if (!first) {
                            SmoothSimple(yPlane, y, across, along, outer);
                        }
                        for (int i = 4; i < 16 && hasInner; i += 4) {
                            SmoothSimple(yPlane, y + i*across, across, along, inner);
                        }
                        continue;
                    }
                    if (!first) {
                        SmoothOuter(yPlane, y, across, along, 16, outer, inside, steep);
                        SmoothOuter(uPlane, uv, acrossUV, alongUV, 8, outer, inside, steep);
                        SmoothOuter(vPlane, uv, acrossUV, alongUV, 8, outer, inside, steep);
                    }
                    if (hasInner) {
                        for (int i = 4; i < 16; i += 4) {
                            SmoothInner(yPlane, y + i*across, across, along, 16, inner, inside, steep);
                        }
                        SmoothInner(uPlane, uv + 4*acrossUV, acrossUV, alongUV, 8, inner, inside, steep);
                        SmoothInner(vPlane, uv + 4*acrossUV, acrossUV, alongUV, 8, inner, inside, steep);
                    }
                }
            }
        }
    }

    // Returns the value kept to a signed byte.
    private static int Signed(int value) {
        return Math.Min(127, Math.Max(-128, value));
    }

    // Adds the change to a pixel, kept to a byte.
    private static void Move(byte[] plane, int at, int change) {
        plane[at] = (byte) WebPImage.Clamp((plane[at] & 0xFF) + change);
    }

    // Returns how much the pixels at the two offsets differ.
    private static int Difference(byte[] plane, int a, int b) {
        return Math.Abs((plane[a] & 0xFF) - (plane[b] & 0xFF));
    }

    // Returns whether the two pixels on each side of the edge differ by more than
    // the limit.
    private static bool EdgeDiffers(byte[] plane, int at, int across, int limit) {
        return 2*Difference(plane, at - across, at) + (Difference(plane, at - 2*across, at + across) >> 1) > limit;
    }

    // Brings the two pixels at the edge closer, by the pixels past them too when wide
    // is true, and returns the change.
    private static int SmoothPair(byte[] plane, int at, int across, bool wide) {
        int change = 3*((plane[at] & 0xFF) - (plane[at - across] & 0xFF));
        if (wide) {
            change += Signed((plane[at - 2*across] & 0xFF) - (plane[at + across] & 0xFF));
        }
        change = Signed(change);
        int after = Signed(change + 4) >> 3;
        Move(plane, at - across, Signed(change + 3) >> 3);
        Move(plane, at, -after);
        return after;
    }

    // Smooths an edge of the luma with the simple filter.
    private static void SmoothSimple(byte[] plane, int at, int across, int along, int limit) {
        for (int i = 0; i < 16; i++) {
            if (!EdgeDiffers(plane, at, across, limit)) {
                SmoothPair(plane, at, across, true);
            }
            at += along;
        }
    }

    // Returns whether the four pixels on each side of the edge differ little enough
    // from the next for the edge to be smoothed.
    private static bool IsSmooth(byte[] plane, int at, int across, int limit, int inside) {
        return !EdgeDiffers(plane, at, across, limit) &&
                Difference(plane, at - 4*across, at - 3*across) <= inside &&
                Difference(plane, at - 3*across, at - 2*across) <= inside &&
                Difference(plane, at - 2*across, at - across) <= inside &&
                Difference(plane, at + 3*across, at + 2*across) <= inside &&
                Difference(plane, at + 2*across, at + across) <= inside &&
                Difference(plane, at + across, at) <= inside;
    }

    // Returns whether the two pixels on a side of the edge differ by more than the
    // limit.
    private static bool IsSteep(byte[] plane, int at, int across, int limit) {
        return Difference(plane, at - 2*across, at - across) > limit ||
                Difference(plane, at + across, at) > limit;
    }

    // Smooths an edge between two macroblocks.
    private static void SmoothOuter(
            byte[] plane, int at, int across, int along, int length, int limit, int inside, int steep) {
        for (; length > 0; length--) {
            if (IsSmooth(plane, at, across, limit, inside)) {
                if (IsSteep(plane, at, across, steep)) {
                    SmoothPair(plane, at, across, true);
                } else {
                    int w = Signed(Signed((plane[at - 2*across] & 0xFF) - (plane[at + across] & 0xFF)) +
                            3*((plane[at] & 0xFF) - (plane[at - across] & 0xFF)));
                    for (int i = 0; i < 3; i++) {
                        int change = ((27 - 9*i)*w + 63) >> 7;
                        Move(plane, at - (i + 1)*across, change);
                        Move(plane, at + i*across, -change);
                    }
                }
            }
            at += along;
        }
    }

    // Smooths an edge between two blocks of a macroblock.
    private static void SmoothInner(
            byte[] plane, int at, int across, int along, int length, int limit, int inside, int steep) {
        for (; length > 0; length--) {
            if (IsSmooth(plane, at, across, limit, inside)) {
                bool wide = IsSteep(plane, at, across, steep);
                int change = (SmoothPair(plane, at, across, wide) + 1) >> 1;
                if (!wide) {
                    Move(plane, at - 2*across, change);
                    Move(plane, at + across, -change);
                }
            }
            at += along;
        }
    }

    // Returns the red, green and blue of the pixels. The chroma, a pixel for two by two
    // of the luma, is weighed by its distance: 9 parts of the nearest, 3 of each of the
    // two beside it and 1 of the one across.
    internal byte[] Colors(int width, int height) {
        byte[] rgb = new byte[3*width*height];
        int lastX = (width + 1)/2 - 1;
        int lastY = (height + 1)/2 - 1;
        int j = 0;
        for (int y = 0; y < height; y++) {
            int luma = (y + 1)*yStride + 1;
            int near = y/2;
            int far = ((y & 1) == 1) ? Math.Min(lastY, near + 1) : Math.Max(0, near - 1);
            near = (near + 1)*uvStride + 1;
            far = (far + 1)*uvStride + 1;
            for (int x = 0; x < width; x++) {
                int a = x/2;
                int b = ((x & 1) == 1) ? Math.Min(lastX, a + 1) : Math.Max(0, a - 1);
                int u = Chroma(uPlane, near, far, a, b);
                int v = Chroma(vPlane, near, far, a, b);
                // ITU-R BT.601, whose luma is 16 to 235, in parts of 65,536
                int c = 76309*((yPlane[luma + x] & 0xFF) - 16) + 32768;
                rgb[j] = (byte) WebPImage.Clamp((c + 104597*v) >> 16);
                rgb[j + 1] = (byte) WebPImage.Clamp((c - 25675*u - 53279*v) >> 16);
                rgb[j + 2] = (byte) WebPImage.Clamp((c + 132201*u) >> 16);
                j += 3;
            }
        }
        return rgb;
    }

    private static int Chroma(byte[] plane, int near, int far, int a, int b) {
        return ((9*(plane[near + a] & 0xFF) + 3*(plane[near + b] & 0xFF) +
                3*(plane[far + a] & 0xFF) + (plane[far + b] & 0xFF) + 8) >> 4) - 128;
    }
}
}   // End of namespace PDFjet.NET
