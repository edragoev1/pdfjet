/*
 * WebPLossless.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.ArrayList;
import java.util.List;

/**
 * The decoder of a lossless WebP image, and of the alpha of a lossy one.
 */
final class WebPLossless {
    private static final int LITERALS = 256;    // The values of a color, before the lengths in the first code
    private static final int LENGTHS = 24;
    private static final int TABLE_BITS = 8;

    // What is undone after the pixels are read
    private static final int PREDICTOR = 0;
    private static final int COLOR = 1;
    private static final int SUBTRACT_GREEN = 2;
    private static final int COLOR_TABLE = 3;

    private static final int RED_BLUE = 0x00FF00FF;
    private static final int ALPHA_GREEN = ~0x00FF00FF;
    private static final int BLACK = ~0x00FFFFFF;

    // The bits, the least of a byte first
    private final byte[] data;
    private final int end;
    private int next;           // The next byte
    private long value = 0;     // The bits read from the bytes and not yet taken
    private int count = 0;      // How many they are; past the end of the data they are zeros
    private long past = 0;      // The zeros added past the end

    private WebPLossless(byte[] data, int at, int end) {
        this.data = data;
        this.next = at;
        this.end = end;
    }

    // Returns the size in the header of a lossless image, 5 bytes.
    static int[] sizeOf(byte[] buf, int at, int end) throws Exception {
        if (end - at < 5) {
            throw new Exception(WebPImage.END);
        }
        if (buf[at] != 0x2F) {
            throw new Exception("Invalid header of the lossless WebP image.");
        }
        long header = WebPImage.uint32(buf, at + 1);
        if ((header >> 29) != 0) {
            throw new Exception("Unknown version of the lossless WebP image.");
        }
        return new int[] {(int) (header & 0x3FFF) + 1, (int) ((header >> 14) & 0x3FFF) + 1};
    }

    // Makes at least 32 bits ready.
    private void fill() {
        while (count < 32) {
            if (next < end) {
                value |= (long) (data[next] & 0xFF) << count;
                next++;
            } else {
                past += 8;
            }
            count += 8;
        }
    }

    // Returns the number in the next n bits, at most 24.
    private int read(int n) {
        fill();
        int number = (int) (value & ((1L << n) - 1));
        value >>= n;
        count -= n;
        return number;
    }

    // Throws when bits past the end of the data were taken.
    private void check() throws Exception {
        if (past > count) {
            throw new Exception(WebPImage.END);
        }
    }

    private static Exception invalidCode() {
        return new Exception("Invalid prefix code in the WebP image.");
    }

    // Returns the n bits of the value from the last to the first.
    private static int reverse(int value, int n) {
        int reversed = 0;
        for (int i = 0; i < n; i++) {
            reversed = (reversed << 1) | ((value >> i) & 1);
        }
        return reversed;
    }

    /**
     * A prefix code: a table of the symbols of the codes of up to 8 bits, by the
     * next bits, and the symbols of the longer ones in the order of their codes.
     */
    private static final class Code {
        int bits;           // Of the table
        short[] table;      // A symbol, shifted by 4, and the length of its code, or 0 for a longer one
        // Of the longer codes: how many have each length, and the symbols
        short[] counts = new short[0];
        short[] symbols;
        int first;          // The first code of a bit more than the table

        // The prefix code whose symbols have codes of the lengths, 0 for a symbol
        // without one. The code has to be complete, but for that of one symbol,
        // which takes no bits.
        Code(int[] lengths) throws Exception {
            int[] numbers = new int[16];
            int last = 0;
            for (int symbol = 0; symbol < lengths.length; symbol++) {
                if (lengths[symbol] > 0) {
                    numbers[lengths[symbol]]++;
                    last = symbol;
                }
            }
            int used = 0;
            int longest = 0;
            int space = 0;
            for (int length = 1; length < 16; length++) {
                used += numbers[length];
                space += numbers[length] << (15 - length);
                if (numbers[length] > 0) {
                    longest = length;
                }
            }
            if (used == 1) {
                table = new short[] {(short) (last << 4)};
                return;
            }
            if (space != 1 << 15) {
                throw invalidCode();
            }
            bits = Math.min(longest, TABLE_BITS);
            int[] codes = new int[16];      // The next code of each length
            int[] offsets = new int[16];    // And the place of its symbol
            int code = 0;
            int longer = 0;
            for (int length = 1; length < 16; length++) {
                code <<= 1;
                codes[length] = code;
                code += numbers[length];
                if (length > bits) {
                    offsets[length] = longer;
                    longer += numbers[length];
                }
            }
            table = new short[1 << bits];
            if (longer > 0) {
                first = codes[bits + 1];
                symbols = new short[longer];
                counts = new short[longest - bits];
                for (int i = 0; i < counts.length; i++) {
                    counts[i] = (short) numbers[bits + 1 + i];
                }
            }
            for (int symbol = 0; symbol < lengths.length; symbol++) {
                int length = lengths[symbol];
                if (length == 0) {
                    continue;
                }
                if (length > bits) {
                    symbols[offsets[length]] = (short) symbol;
                    offsets[length]++;
                    continue;
                }
                // A code is read from its first bit, the least of the table's index
                int reversed = reverse(codes[length], length);
                codes[length]++;
                for (int i = reversed; i < table.length; i += 1 << length) {
                    table[i] = (short) ((symbol << 4) | length);
                }
            }
        }
    }

    // Reads a symbol of the prefix code.
    private int symbol(Code c) throws Exception {
        if (count < 32) {
            fill();
        }
        int index = (int) value & (c.table.length - 1);
        int entry = c.table[index] & 0xFFFF;
        int length = entry & 15;
        if (length != 0 || c.bits == 0) {
            value >>= length;
            count -= length;
            return entry >> 4;
        }
        // The codes of a length follow one another, and those of the next length
        // follow the last of them with a bit more
        int code = reverse(index, c.bits);
        long rest = value >> c.bits;
        int first = c.first;
        int at = 0;
        for (int i = 0; i < c.counts.length; i++) {
            int number = c.counts[i];
            code = (code << 1) | (int) (rest & 1);
            rest >>= 1;
            if (code - first < number) {
                value = rest;
                count -= c.bits + i + 1;
                return c.symbols[at + code - first];
            }
            at += number;
            first = (first + number) << 1;
        }
        throw invalidCode();
    }

    // Reads a prefix code of the number of symbols.
    private Code readCode(int size) throws Exception {
        int[] lengths = new int[size];
        if (read(1) == 1) {     // One or two symbols
            boolean two = read(1) == 1;
            int symbol = read(1 + 7*read(1));
            // A distance has 40 symbols, and the numbers here can be larger
            if (symbol >= size) {
                throw invalidCode();
            }
            lengths[symbol] = 1;
            if (two) {
                symbol = read(8);
                if (symbol >= size) {
                    throw invalidCode();
                }
                lengths[symbol] = 1;
            }
            return new Code(lengths);
        }
        int[] codeLengths = new int[19];
        int number = 4 + read(4);
        for (int i = 0; i < number; i++) {
            codeLengths[WebPTables.CODE_LENGTH_ORDER[i]] = read(3);
        }
        int left = size;        // The lengths and the repeats to read
        if (read(1) == 1) {
            left = 2 + read(2 + 2*read(3));
            if (left > size) {
                throw invalidCode();
            }
        }
        Code code = new Code(codeLengths);
        int previous = 8;
        for (int at = 0; at < size && left > 0; left--) {
            int symbol = symbol(code);
            if (symbol < 16) {
                lengths[at] = symbol;
                at++;
                if (symbol != 0) {
                    previous = symbol;
                }
                continue;
            }
            int length = 0;
            int repeat;
            if (symbol == 16) {
                length = previous;
                repeat = 3 + read(2);
            } else if (symbol == 17) {
                repeat = 3 + read(3);
            } else {
                repeat = 11 + read(7);
            }
            if (at + repeat > size) {
                throw invalidCode();
            }
            for (; repeat > 0; repeat--) {
                lengths[at] = length;
                at++;
            }
        }
        return new Code(lengths);
    }

    // Reads the five prefix codes of a part of the image: of the green, the lengths
    // and the color cache; of the red; the blue; the alpha; the distances.
    private Code[] readGroup(int cacheSize) throws Exception {
        Code[] group = new Code[5];
        for (int i = 0; i < 5; i++) {
            int size = LITERALS;
            if (i == 0) {
                size += LENGTHS + cacheSize;
            } else if (i == 4) {
                size = 40;
            }
            group[i] = readCode(size);
            check();
        }
        return group;
    }

    // Returns the length or the distance of the prefix, with its bits.
    private int readLZ77(int prefix) {
        if (prefix < 4) {
            return prefix + 1;
        }
        int extra = (prefix - 2) >> 1;
        return ((2 + (prefix & 1)) << extra) + read(extra) + 1;
    }

    // Returns how many blocks of 1 << bits pixels the size takes.
    private static int blocksOf(int size, int bits) {
        return (size + (1 << bits) - 1) >> bits;
    }

    // Reads the pixels of an image, or of one of the small images of its
    // transforms and its groups of codes, which has a single group.
    // The array has room for the pixels of the capacity, when they are more.
    private int[] readPixels(int width, int height, boolean main, int capacity) throws Exception {
        int cacheBits = 0;
        int[] cache = new int[0];
        if (read(1) == 1) {
            cacheBits = read(4);
            if (cacheBits < 1 || cacheBits > 11) {
                throw new Exception("Invalid color cache in the WebP image.");
            }
            cache = new int[1 << cacheBits];
        }
        // The groups by their number, and which of them each block has
        Code[][] groups;
        int[] blocks = null;
        int blockBits = 0;
        int blockColumns = 0;
        if (main && read(1) == 1) {
            blockBits = read(3) + 2;
            blockColumns = blocksOf(width, blockBits);
            blocks = readPixels(blockColumns, blocksOf(height, blockBits), false, 0);
            int last = 0;
            for (int i = 0; i < blocks.length; i++) {
                blocks[i] = (blocks[i] >> 8) & 0xFFFF;
                last = Math.max(last, blocks[i]);
            }
            boolean[] used = new boolean[last + 1];
            for (int i = 0; i < blocks.length; i++) {
                used[blocks[i]] = true;
            }
            // A group no block has is read and not kept: the number of a block
            // can be 65,535 in an image of a few pixels
            groups = new Code[last + 1][];
            for (int i = 0; i <= last; i++) {
                Code[] codes = readGroup(cache.length);
                if (used[i]) {
                    groups[i] = codes;
                }
            }
        } else {
            groups = new Code[1][];
            groups[0] = readGroup(cache.length);
        }

        int size = width*height;
        int[] pixels = new int[Math.max(capacity, size)];
        Code[] group = groups[0];
        int cached = 0;         // The pixels in the color cache
        int at = 0;
        int x = 0;
        int y = 0;
        while (at < size) {
            if (blocks != null) {
                group = groups[blocks[(y >> blockBits)*blockColumns + (x >> blockBits)]];
            }
            int symbol = symbol(group[0]);
            if (symbol < LITERALS) {
                int red = symbol(group[1]);
                int blue = symbol(group[2]);
                int alpha = symbol(group[3]);
                pixels[at] = (alpha << 24) | (red << 16) | (symbol << 8) | blue;
                at++;
                x++;
            } else if (symbol < LITERALS + LENGTHS) {
                int length = readLZ77(symbol - LITERALS);
                int distance = readLZ77(symbol(group[4]));
                if (distance > 120) {
                    distance -= 120;
                } else {
                    distance = Math.max(1,
                            WebPTables.DISTANCES[2*distance - 2] + WebPTables.DISTANCES[2*distance - 1]*width);
                }
                if (distance > at || length > size - at) {
                    check();
                    throw new Exception("Invalid distance in the WebP image.");
                }
                for (int to = at + length; at < to; at++) {
                    pixels[at] = pixels[at - distance];
                }
                x += length;
            } else {
                for (; cached < at; cached++) {
                    cache[((pixels[cached]*0x1E35A7BD) >> (32 - cacheBits)) & (cache.length - 1)] = pixels[cached];
                }
                pixels[at] = cache[symbol - LITERALS - LENGTHS];
                at++;
                x++;
            }
            if (x >= width) {
                // A stream that ended is not read as zeros for all of the rows
                check();
                y += x/width;
                x %= width;
            }
        }
        return pixels;
    }

    /**
     * What is undone after the pixels are read: a prediction of each from those
     * before it, a prediction of its red and blue from its green, a subtraction of
     * its green, or its color as a number in a table.
     */
    private static final class Transform {
        int kind;
        int bits;       // Of the size of a block, or of the pixels in one for a table
        int width;      // The width of the image it gives
        int[] pixels;   // Of the blocks, or the colors of the table
    }

    // Returns the pixels of a lossless image, each its alpha, red, green and blue,
    // from the bytes after its size.
    static int[] decode(byte[] buf, int from, int end, int width, int height) throws Exception {
        WebPLossless r = new WebPLossless(buf, from, end);
        List<Transform> transforms = new ArrayList<Transform>();
        int seen = 0;
        int columns = width;    // Fewer when a table has several pixels in one
        while (r.read(1) == 1) {
            Transform t = new Transform();
            t.kind = r.read(2);
            t.width = columns;
            if ((seen & (1 << t.kind)) != 0) {
                throw new Exception("Repeated transform in the WebP image.");
            }
            seen |= 1 << t.kind;
            if (t.kind == PREDICTOR || t.kind == COLOR) {
                t.bits = r.read(3) + 2;
                t.pixels = r.readPixels(blocksOf(columns, t.bits), blocksOf(height, t.bits), false, 0);
            } else if (t.kind == COLOR_TABLE) {
                int size = r.read(8) + 1;
                int[] colors = r.readPixels(size, 1, false, 0);
                for (int i = 1; i < size; i++) {
                    colors[i] = add(colors[i], colors[i - 1]);
                }
                t.pixels = new int[256];    // Transparent black past the colors
                System.arraycopy(colors, 0, t.pixels, 0, size);
                t.bits = (size <= 2) ? 3 : ((size <= 4) ? 2 : ((size <= 16) ? 1 : 0));
                columns = blocksOf(columns, t.bits);
            }
            transforms.add(t);
        }
        int[] pixels = r.readPixels(columns, height, true, width*height);
        r.check();
        for (int i = transforms.size() - 1; i >= 0; i--) {
            Transform t = transforms.get(i);
            if (t.kind == PREDICTOR) {
                undoPredictor(t, pixels, height);
            } else if (t.kind == COLOR) {
                undoColor(t, pixels, height);
            } else if (t.kind == SUBTRACT_GREEN) {
                for (int j = 0; j < pixels.length; j++) {
                    int pixel = pixels[j];
                    int green = (pixel >> 8) & 0xFF;
                    pixels[j] = (pixel & ALPHA_GREEN) | (((pixel & RED_BLUE) + (green << 16) + green) & RED_BLUE);
                }
            } else {
                undoColorTable(t, pixels, height);
            }
        }
        return pixels;
    }

    // Adds two pixels, each of the four values on its own.
    private static int add(int a, int b) {
        return (((a & ALPHA_GREEN) + (b & ALPHA_GREEN)) & ALPHA_GREEN) |
                (((a & RED_BLUE) + (b & RED_BLUE)) & RED_BLUE);
    }

    // Returns the average of two pixels, each of the four values on its own and
    // rounded down.
    private static int average(int a, int b) {
        return (a & b) + (((a ^ b) >> 1) & 0x7F7F7F7F);
    }

    // Adds to each pixel its prediction from those before it.
    private static void undoPredictor(Transform t, int[] pixels, int height) {
        int width = t.width;
        pixels[0] = add(pixels[0], BLACK);
        for (int i = 1; i < width; i++) {   // The top row, from the left
            pixels[i] = add(pixels[i], pixels[i - 1]);
        }
        int blockColumns = blocksOf(width, t.bits);
        for (int y = 1; y < height; y++) {
            int row = y*width;
            pixels[row] = add(pixels[row], pixels[row - width]);    // The left column, from above
            int modes = (y >> t.bits)*blockColumns;
            int x = 1;
            while (x < width) {
                int mode = (t.pixels[modes + (x >> t.bits)] >> 8) & 0x0F;
                int to = Math.min(width, ((x >> t.bits) + 1) << t.bits);
                for (int i = row + x; i < row + to; i++) {
                    // The pixel after the one above the last of a row is the
                    // first of the row, as the specification has it
                    pixels[i] = add(pixels[i], predict(mode,
                            pixels[i - 1], pixels[i - width], pixels[i - width - 1], pixels[i - width + 1]));
                }
                x = to;
            }
        }
    }

    // Returns the prediction of a pixel from the one to its left, the one above it,
    // and those before and after that.
    private static int predict(int mode, int left, int above, int before, int after) {
        switch (mode) {
            case 1:
                return left;
            case 2:
                return above;
            case 3:
                return after;
            case 4:
                return before;
            case 5:
                return average(average(left, after), above);
            case 6:
                return average(left, before);
            case 7:
                return average(left, above);
            case 8:
                return average(before, above);
            case 9:
                return average(above, after);
            case 10:
                return average(average(left, before), average(above, after));
            case 11:
                return select(left, above, before);
            case 12:
                return clampFull(left, above, before);
            case 13:
                return clampHalf(average(left, above), before);
            default:
                return BLACK;
        }
    }

    // Returns the left pixel or the one above, that closer to the sum of the two
    // less the one before.
    private static int select(int left, int above, int before) {
        int toLeft = 0;
        int toAbove = 0;
        for (int shift = 0; shift < 32; shift += 8) {
            int b = (before >> shift) & 0xFF;
            toLeft += Math.abs(((above >> shift) & 0xFF) - b);
            toAbove += Math.abs(((left >> shift) & 0xFF) - b);
        }
        return (toLeft < toAbove) ? left : above;
    }

    // Returns a + b - c, each of the four values on its own.
    private static int clampFull(int a, int b, int c) {
        int pixel = 0;
        for (int shift = 0; shift < 32; shift += 8) {
            int sum = ((a >> shift) & 0xFF) + ((b >> shift) & 0xFF) - ((c >> shift) & 0xFF);
            pixel |= WebPImage.clamp(sum) << shift;
        }
        return pixel;
    }

    // Returns a + (a - b)/2, each of the four values on its own.
    private static int clampHalf(int a, int b) {
        int pixel = 0;
        for (int shift = 0; shift < 32; shift += 8) {
            int sum = (a >> shift) & 0xFF;
            sum += (sum - ((b >> shift) & 0xFF))/2;     // Rounded toward 0
            pixel |= WebPImage.clamp(sum) << shift;
        }
        return pixel;
    }

    // Adds to the red and the blue of each pixel their predictions, of the red from
    // the green and of the blue from the green and the red.
    private static void undoColor(Transform t, int[] pixels, int height) {
        int blockColumns = blocksOf(t.width, t.bits);
        int i = 0;
        for (int y = 0; y < height; y++) {
            int blocks = (y >> t.bits)*blockColumns;
            for (int x = 0; x < t.width; x++) {
                int block = t.pixels[blocks + (x >> t.bits)];
                int pixel = pixels[i];
                int green = (byte) (pixel >> 8);
                int red = (pixel >> 16) + (((byte) block*green) >> 5);
                int blue = pixel + (((byte) (block >> 8)*green) >> 5) + (((byte) (block >> 16)*(byte) red) >> 5);
                pixels[i] = (pixel & ALPHA_GREEN) | ((red & 0xFF) << 16) | (blue & 0xFF);
                i++;
            }
        }
    }

    // Makes the pixels those whose colors are those of the table at their green,
    // which has 1, 2, 4 or 8 of them. They are written over the others, from the last
    // to the first, as none is before the one it is made of.
    private static void undoColorTable(Transform t, int[] pixels, int height) {
        int columns = blocksOf(t.width, t.bits);
        int each = 8 >> t.bits;     // The bits of a pixel
        int i = t.width*height - 1;
        for (int y = height - 1; y >= 0; y--) {
            for (int x = t.width - 1; x >= 0; x--) {
                int green = (pixels[y*columns + (x >> t.bits)] >> 8) & 0xFF;
                int shift = (x & ((1 << t.bits) - 1))*each;
                pixels[i] = t.pixels[(green >> shift) & ((1 << each) - 1)];
                i--;
            }
        }
    }
}
