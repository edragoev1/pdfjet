/*
 * PNGImageTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.IO;
using System.Text;
using Xunit;

namespace PDFjet.NET {
/// <summary>
/// PNG decoding against the PngSuite images. The samples are compared as the
/// CRC-32 of the decompressed data. MuPDF decodes the 8-bit, filtered and
/// palette images to the same samples; the 1, 2, 4 and 16 bit grayscale and 16
/// bit RGB samples keep their bit depth here, and MuPDF premultiplies alpha.
/// </summary>
public class PNGImageTest {
    // name, width, height, color type, bit depth, sample bytes, sample CRC, alpha bytes, alpha CRC
    private static readonly string[][] SUITE = {
        new[] {"BASN0G01", "32", "32", "0", "1", "128", "b71a0667", "", ""},
        new[] {"BASN0G02", "32", "32", "0", "2", "256", "c429db1d", "", ""},
        new[] {"BASN0G04", "32", "32", "0", "4", "512", "8089a6e9", "", ""},
        new[] {"BASN0G08", "32", "32", "0", "8", "1024", "784b4a4e", "", ""},
        new[] {"BASN0G16", "32", "32", "0", "16", "2048", "9362f0f0", "", ""},
        new[] {"BASN2C08", "32", "32", "2", "8", "3072", "7855b9bf", "", ""},
        new[] {"BASN2C16", "32", "32", "2", "16", "6144", "c278125a", "", ""},
        new[] {"BASN4A16", "32", "32", "4", "16", "2048", "992bd988", "1024", "8ce873a2"},
        new[] {"BASN6A16", "32", "32", "6", "16", "6144", "cd7d40ad", "1024", "8ce873a2"},
        new[] {"BGAN6A16", "32", "32", "6", "16", "6144", "cd7d40ad", "1024", "8ce873a2"},
        new[] {"BGGN4A16", "32", "32", "4", "16", "2048", "992bd988", "1024", "8ce873a2"},
        new[] {"BGYN6A16", "32", "32", "6", "16", "6144", "cd7d40ad", "1024", "8ce873a2"},
        new[] {"BASN3P01", "32", "32", "3", "1", "3072", "31ec284b", "", ""},
        new[] {"BASN3P02", "32", "32", "3", "2", "3072", "279a463a", "", ""},
        new[] {"BASN3P04", "32", "32", "3", "4", "3072", "3a9e038e", "", ""},
        new[] {"BASN3P08", "32", "32", "3", "8", "3072", "ff6e2940", "", ""},
        new[] {"BASN6A08", "32", "32", "6", "8", "3072", "a9b0c6b5", "1024", "fa6029ad"},
        new[] {"TP1N3P08", "32", "32", "3", "8", "3072", "8b0a6c2c", "1024", "f83b2838"},
        new[] {"F00N2C08", "32", "32", "2", "8", "3072", "3f1d66ad", "", ""},
        new[] {"F01N2C08", "32", "32", "2", "8", "3072", "11c1b27e", "", ""},
        new[] {"F02N2C08", "32", "32", "2", "8", "3072", "7f1ca785", "", ""},
        new[] {"F03N2C08", "32", "32", "2", "8", "3072", "31645d89", "", ""},
        new[] {"F04N2C08", "32", "32", "2", "8", "3072", "77056a6f", "", ""},
        new[] {"F00N0G08", "32", "32", "0", "8", "1024", "1f18265f", "", ""},
        new[] {"F04N0G08", "32", "32", "0", "8", "1024", "b8006228", "", ""},
        new[] {"S01N3P01", "1", "1", "3", "1", "3", "d243369f", "", ""},
        new[] {"S05N3P02", "5", "5", "3", "2", "75", "1242b6fb", "", ""},
        new[] {"BGAN6A08", "32", "32", "6", "8", "3072", "a9b0c6b5", "1024", "fa6029ad"},
        new[] {"F01N0G08", "32", "32", "0", "8", "1024", "1868217f", "", ""},
        new[] {"F02N0G08", "32", "32", "0", "8", "1024", "79b9c9de", "", ""},
        new[] {"F03N0G08", "32", "32", "0", "8", "1024", "a373c644", "", ""},
        new[] {"OI1N0G16", "32", "32", "0", "16", "2048", "9362f0f0", "", ""},
        new[] {"OI1N2C16", "32", "32", "2", "16", "6144", "c278125a", "", ""},
        new[] {"OI2N0G16", "32", "32", "0", "16", "2048", "9362f0f0", "", ""},
        new[] {"OI2N2C16", "32", "32", "2", "16", "6144", "c278125a", "", ""},
        new[] {"OI4N0G16", "32", "32", "0", "16", "2048", "9362f0f0", "", ""},
        new[] {"OI4N2C16", "32", "32", "2", "16", "6144", "c278125a", "", ""},
        new[] {"OI9N0G16", "32", "32", "0", "16", "2048", "9362f0f0", "", ""},
        new[] {"OI9N2C16", "32", "32", "2", "16", "6144", "c278125a", "", ""},
        new[] {"S02N3P01", "2", "2", "3", "1", "12", "9e931d85", "", ""},
        new[] {"S03N3P01", "3", "3", "3", "1", "27", "6916380e", "", ""},
        new[] {"S04N3P01", "4", "4", "3", "1", "48", "c2e0d49b", "", ""},
        new[] {"S06N3P02", "6", "6", "3", "2", "108", "d7589540", "", ""},
        new[] {"S07N3P02", "7", "7", "3", "2", "147", "d2ccf489", "", ""},
        new[] {"S08N3P02", "8", "8", "3", "2", "192", "2ba1b03e", "", ""},
        new[] {"S09N3P02", "9", "9", "3", "2", "243", "9762d2ed", "", ""},
        new[] {"S32N3P04", "32", "32", "3", "4", "3072", "ad01f44d", "", ""},
        new[] {"S33N3P04", "33", "33", "3", "4", "3267", "d2f4ae68", "", ""},
        new[] {"S34N3P04", "34", "34", "3", "4", "3468", "bbeda3f7", "", ""},
        new[] {"S35N3P04", "35", "35", "3", "4", "3675", "99293acf", "", ""},
        new[] {"S36N3P04", "36", "36", "3", "4", "3888", "f51a96e0", "", ""},
        new[] {"S37N3P04", "37", "37", "3", "4", "4107", "920758a4", "", ""},
        new[] {"S38N3P04", "38", "38", "3", "4", "4332", "eb3bf324", "", ""},
        new[] {"S39N3P04", "39", "39", "3", "4", "4563", "c06d7da1", "", ""},
        new[] {"S40N3P04", "40", "40", "3", "4", "4800", "0d4658a0", "", ""},
        new[] {"TBBN3P08", "32", "32", "3", "8", "3072", "8b0a6c2c", "1024", "f83b2838"},
        new[] {"TBGN3P08", "32", "32", "3", "8", "3072", "8b0a6c2c", "1024", "f83b2838"},
        new[] {"TBWN3P08", "32", "32", "3", "8", "3072", "8b0a6c2c", "1024", "f83b2838"},
        new[] {"TBYN3P08", "32", "32", "3", "8", "3072", "8b0a6c2c", "1024", "f83b2838"},
        new[] {"Z00N2C08", "32", "32", "2", "8", "3072", "f8f7d651", "", ""},
        new[] {"Z03N2C08", "32", "32", "2", "8", "3072", "f8f7d651", "", ""},
        new[] {"Z06N2C08", "32", "32", "2", "8", "3072", "f8f7d651", "", ""},
        new[] {"Z09N2C08", "32", "32", "2", "8", "3072", "f8f7d651", "", ""},
    };

    private static PNGImage Decode(string name) {
        using (Stream stream = TestSupport.Open("tests/data/PngSuite/" + name + ".PNG")) {
            return new PNGImage(stream);
        }
    }

    [Fact]
    public void DecodesThePngSuiteImages() {
        foreach (string[] row in SUITE) {
            PNGImage png = Decode(row[0]);
            string name = row[0];
            Assert.True(int.Parse(row[1]) == png.GetWidth(), name + " width");
            Assert.True(int.Parse(row[2]) == png.GetHeight(), name + " height");
            Assert.True(int.Parse(row[3]) == png.GetColorType(), name + " color type");
            Assert.True(int.Parse(row[4]) == png.GetBitDepth(), name + " bit depth");
            byte[] samples = Decompressor.Inflate(png.GetData());
            Assert.True(int.Parse(row[5]) == samples.Length, name + " sample bytes " + samples.Length);
            Assert.True(row[6] == TestSupport.Crc32(samples), name + " sample CRC " + TestSupport.Crc32(samples));
            if (row[7].Length == 0) {
                Assert.True(png.GetAlpha() == null, name + " has alpha");
            } else {
                byte[] alpha = Decompressor.Inflate(png.GetAlpha());
                Assert.True(int.Parse(row[7]) == alpha.Length, name + " alpha bytes " + alpha.Length);
                Assert.True(row[8] == TestSupport.Crc32(alpha), name + " alpha CRC " + TestSupport.Crc32(alpha));
            }
        }
    }

    [Fact]
    public void TheTransparentColorOfAGrayscaleOrTruecolorPngIsItsColorKeyMask() {
        // The samples are as they were, with no soft mask: TBRN2C08 has the
        // samples of TP1N3P08.
        PNGImage png = Decode("TBRN2C08");
        Assert.Equal("8b0a6c2c", TestSupport.Crc32(Decompressor.Inflate(png.GetData())));
        Assert.Null(png.GetAlpha());
        Assert.Equal(new int[] {127, 127, 127, 127, 127, 127}, png.GetColorKeyMask());
        // In the bits of the samples: 4 and 16 bits of gray, 16 bits of RGB.
        Assert.Equal(new int[] {7, 7}, Decode("TBBN1G04").GetColorKeyMask());
        Assert.Equal(new int[] {32639, 32639}, Decode("TBWN1G16").GetColorKeyMask());
        Assert.Equal(new int[] {32639, 32639, 32639, 32639, 32639, 32639}, Decode("TBBN2C16").GetColorKeyMask());
        Assert.Null(Decode("BASN2C08").GetColorKeyMask());
    }

    // A PNG of one pixel, a sample of the bit depth, of the color type, with
    // the tRNS chunk.
    private static byte[] PngWithTrns(int bitDepth, int colorType, byte[] trns) {
        int samples = (colorType == 2) ? 3 * bitDepth / 8 : 1;
        MemoryStream ms = new MemoryStream();
        ms.Write(new byte[] {0x89, (byte) 'P', (byte) 'N', (byte) 'G', (byte) '\r', (byte) '\n', 0x1A, (byte) '\n'});
        byte[] ihdr = new byte[13];
        PutInt(ihdr, 0, 1);
        PutInt(ihdr, 4, 1);
        ihdr[8] = (byte) bitDepth;
        ihdr[9] = (byte) colorType;
        WriteChunk(ms, "IHDR", ihdr);
        WriteChunk(ms, "tRNS", trns);
        WriteChunk(ms, "IDAT", Compressor.Deflate(new byte[1 + samples]));
        WriteChunk(ms, "IEND", new byte[0]);
        return ms.ToArray();
    }

    [Fact]
    public void TheBitsOfTheImageAreReadOfATrnsSampleAndAChunkOfAnotherLengthIsIgnored() {
        Assert.Equal(new int[] {200, 200},
                new PNGImage(new MemoryStream(PngWithTrns(8, 0, new byte[] {0, 200}))).GetColorKeyMask());
        // The bits of the image, as libpng reads them: 255 in 1 bit is white.
        Assert.Equal(new int[] {1, 1},
                new PNGImage(new MemoryStream(PngWithTrns(1, 0, new byte[] {0, 255}))).GetColorKeyMask());
        Assert.Equal(new int[] {0, 0},
                new PNGImage(new MemoryStream(PngWithTrns(4, 0, new byte[] {0, 16}))).GetColorKeyMask());
        // Chunks of another length than the samples of a pixel.
        foreach (byte[] png in new byte[][] {
                PngWithTrns(8, 0, new byte[] {0, 1, 0, 2, 0, 3}),
                PngWithTrns(8, 2, new byte[] {0, 1, 0, 2})}) {
            Assert.Null(new PNGImage(new MemoryStream(png)).GetColorKeyMask());
        }
    }

    [Fact]
    public void TheImageOfAPngWithATransparentColorHasItsMask() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        new Image(pdf, TestSupport.Open("tests/data/PngSuite/TBRN2C08.PNG"));
        new Image(pdf, TestSupport.Open("tests/data/PngSuite/TBWN1G16.PNG"));
        new Page(pdf, Letter.PORTRAIT);
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.Contains("/Mask [127 127 127 127 127 127]\n", raw);
        Assert.Contains("/Mask [32639 32639]\n", raw);
        Assert.DoesNotContain("/SMask", raw);
        // And an image added to the objects of a PDF that was read.
        System.Collections.Generic.List<PDFobj> objects = new System.Collections.Generic.List<PDFobj>();
        new Image(objects, TestSupport.Open("tests/data/PngSuite/TBRN2C08.PNG"));
        Assert.Contains("/Mask [ 127 127 127 127 127 127 ]", string.Join(" ", objects[objects.Count - 1].dict));
    }

    [Fact]
    public void RejectsDataThatIsNotAPng() {
        Assert.ThrowsAny<Exception>(() => new PNGImage(new MemoryStream(Encoding.ASCII.GetBytes("not a png file"))));
    }

    [Fact]
    public void AnImageFromAPngHasItsSize() {
        using (Stream stream = TestSupport.Open("tests/data/PngSuite/BASN2C08.PNG")) {
            Image image = new Image(TestSupport.NewPDF(), stream);
            Assert.Equal(32f, image.GetWidth());
            Assert.Equal(32f, image.GetHeight());
        }
    }

    // A PNG file with the IHDR of the size, bit depth and color type, a PLTE
    // chunk when there is a palette, and one IDAT chunk.
    // A PNG whose header claims rows of tens of millions of pixels over a few
    // bytes of image data fails as data shorter than the image, and takes
    // memory for the data it has, not for the rows it claims: fuzzing found
    // 88 bytes that took 1.2 GB.
    [Fact]
    public void AWideHeaderOverLittleDataTakesLittleMemory() {
        byte[] idat = Compressor.Deflate(new byte[1]);
        foreach (byte[] png in new byte[][] {
                Png(60000000, 1, 8, 0, null, idat),             // Gray, its IDAT embedded
                Png(20000000, 2, 8, 6, null, idat),             // RGB and alpha, decoded
                Png(50000000, 1, 8, 3, new byte[6], idat)}) {   // Palette, decoded
            long before = GC.GetAllocatedBytesForCurrentThread();
            Assert.Equal("The PNG image data is shorter than the image.", DecodeError(png));
            long allocated = GC.GetAllocatedBytesForCurrentThread() - before;
            Assert.True(allocated < 16 << 20, allocated + " bytes allocated");
        }
    }

    private static byte[] Png(int width, int height, int bitDepth, int colorType, byte[] palette, byte[] idat) {
        return Png(width, height, bitDepth, colorType, 0, 0, palette, idat);
    }

    // The same file with the compression and the filter method of its IHDR
    // chunk, which are 0 in every PNG file that is defined.
    private static byte[] Png(int width, int height, int bitDepth, int colorType,
            int compression, int filter, byte[] palette, byte[] idat) {
        MemoryStream ms = new MemoryStream();
        ms.Write(new byte[] {0x89, (byte) 'P', (byte) 'N', (byte) 'G', (byte) '\r', (byte) '\n', 0x1A, (byte) '\n'});
        byte[] ihdr = new byte[13];
        PutInt(ihdr, 0, width);
        PutInt(ihdr, 4, height);
        ihdr[8] = (byte) bitDepth;
        ihdr[9] = (byte) colorType;
        ihdr[10] = (byte) compression;
        ihdr[11] = (byte) filter;
        WriteChunk(ms, "IHDR", ihdr);
        if (palette != null) {
            WriteChunk(ms, "PLTE", palette);
        }
        if (idat != null) {
            WriteChunk(ms, "IDAT", idat);
        }
        WriteChunk(ms, "IEND", new byte[0]);
        return ms.ToArray();
    }

    private static void PutInt(byte[] buf, int offset, int value) {
        buf[offset] = (byte) (value >> 24);
        buf[offset + 1] = (byte) (value >> 16);
        buf[offset + 2] = (byte) (value >> 8);
        buf[offset + 3] = (byte) value;
    }

    private static void WriteChunk(MemoryStream ms, string type, byte[] data) {
        byte[] name = Encoding.ASCII.GetBytes(type);
        CRC32 crc = new CRC32();
        crc.Update(name, 0, 4);
        crc.Update(data, 0, data.Length);
        byte[] length = new byte[4];
        PutInt(length, 0, data.Length);
        ms.Write(length);
        ms.Write(name);
        ms.Write(data);
        byte[] checksum = new byte[4];
        PutInt(checksum, 0, unchecked((int) crc.GetValue()));
        ms.Write(checksum);
    }

    private static string DecodeError(byte[] png) {
        return Assert.ThrowsAny<Exception>(() => new PNGImage(new MemoryStream(png))).Message;
    }

    /// <summary>A stream that returns at most 3 bytes from each read.</summary>
    private sealed class FewBytesStream : MemoryStream {
        internal FewBytesStream(byte[] data) : base(data) {
        }

        public override int Read(byte[] buffer, int offset, int count) {
            return base.Read(buffer, offset, Math.Min(count, 3));
        }

        public override int Read(Span<byte> buffer) {
            return base.Read(buffer[..Math.Min(buffer.Length, 3)]);
        }
    }

    [Fact]
    public void DecodesTheRowsOfTheImageAndIgnoresDataAfterThem() {
        byte[] rgb = {1, 2, 3, 4, 5, 6};
        byte[] rows = {0, 1, 2, 3, 4, 5, 6};
        byte[] longer = {0, 1, 2, 3, 4, 5, 6, 9, 9, 9};
        foreach (byte[] data in new[] {rows, longer}) {
            PNGImage png = new PNGImage(new MemoryStream(Png(2, 1, 8, 2, null, Compressor.Deflate(data))));
            Assert.Equal(rgb, Decompressor.Inflate(png.GetData()));
        }
    }

    [Fact]
    public void RejectsImageDataShorterThanTheImage() {
        byte[] rows = {0, 1, 2, 3};
        Assert.Equal("The PNG image data is shorter than the image.",
                DecodeError(Png(2, 1, 8, 2, null, Compressor.Deflate(rows))));
    }

    [Fact]
    public void RejectsAnImageLargerThanTheLimitBeforeDecodingIt() {
        // 20000 x 20000 RGB samples are 1.2 GB.
        Assert.Equal("The PNG image is larger than 268435456 bytes.",
                DecodeError(Png(20000, 20000, 8, 2, null, Compressor.Deflate(new byte[1]))));
        // 10000 x 10000 palette indexes of 1 bit are 12.5 MB, but 400 MB of RGB and alpha.
        Assert.Equal("The PNG image is larger than 268435456 bytes.",
                DecodeError(Png(10000, 10000, 1, 3, new byte[6], Compressor.Deflate(new byte[1]))));
        // The largest size, where the sizes multiplied overflow a long.
        int max = int.MaxValue;
        Assert.Equal("The PNG image is larger than 268435456 bytes.",
                DecodeError(Png(max, max, 16, 6, null, Compressor.Deflate(new byte[1]))));
        Assert.Equal("The PNG image is larger than 268435456 bytes.",
                DecodeError(Png(max, max, 1, 3, new byte[6], Compressor.Deflate(new byte[1]))));
        Assert.Equal("The PNG image is larger than 268435456 bytes.",
                DecodeError(Png(max, 1, 16, 6, null, Compressor.Deflate(new byte[1]))));
    }

    [Fact]
    public void RejectsAnInvalidSizeBitDepthColorTypeOrPalette() {
        byte[] idat = Compressor.Deflate(new byte[] {0, 0, 0, 0});
        Assert.Equal("Invalid PNG image size.", DecodeError(Png(0, 1, 8, 2, null, idat)));
        Assert.Equal("Invalid PNG image size.", DecodeError(Png(-1, 1, 8, 2, null, idat)));
        Assert.Equal("Invalid PNG bit depth 4 for color type 2.", DecodeError(Png(1, 1, 4, 2, null, idat)));
        Assert.Equal("Invalid PNG color type 5.", DecodeError(Png(1, 1, 8, 5, null, idat)));
        Assert.Equal("Invalid PNG color type 200.", DecodeError(Png(1, 1, 8, 200, null, idat)));
        Assert.Equal("Invalid PNG bit depth 200 for color type 2.", DecodeError(Png(1, 1, 200, 2, null, idat)));
        Assert.Equal("The PNG palette image has no PLTE chunk.", DecodeError(Png(1, 1, 8, 3, null, idat)));
        Assert.Equal("The PNG image has no image data.", DecodeError(Png(1, 1, 8, 2, null, null)));
    }

    [Fact]
    public void APaletteIndexPastThePaletteIsBlack() {
        // A palette of 2 colors, and the indexes 1, 2 and 255.
        byte[] palette = {10, 20, 30, 40, 50, 60};
        PNGImage png = new PNGImage(new MemoryStream(
                Png(3, 1, 8, 3, palette, Compressor.Deflate(new byte[] {0, 1, 2, 255}))));
        Assert.Equal(new byte[] {40, 50, 60, 0, 0, 0, 0, 0, 0}, Decompressor.Inflate(png.GetData()));
    }

    [Fact]
    public void RejectsAPaletteOfNoColorsOrMoreThan256() {
        byte[] idat = Compressor.Deflate(new byte[] {0, 0});
        Assert.Equal("Incorrect palette length.", DecodeError(Png(1, 1, 8, 3, new byte[0], idat)));
        Assert.Equal("Incorrect palette length.", DecodeError(Png(1, 1, 8, 3, new byte[3*257], idat)));
        Assert.Equal("Incorrect palette length.", DecodeError(Png(1, 1, 8, 3, new byte[4], idat)));
    }

    [Fact]
    public void RejectsAnUnknownCompressionOrFilterMethod() {
        // Only the deflate compression method and the adaptive filter method
        // are defined. libpng refuses a file of another one, and so does
        // Pillow for the filter method, where the rows of this one would be
        // read as if it were 0.
        byte[] idat = Compressor.Deflate(new byte[] {0, 0});
        Assert.Equal("Unknown PNG compression method.",
                DecodeError(Png(1, 1, 8, 0, 1, 0, null, idat)));
        Assert.Equal("Unknown PNG filter method.",
                DecodeError(Png(1, 1, 8, 0, 0, 1, null, idat)));
        new PNGImage(new MemoryStream(Png(1, 1, 8, 0, 0, 0, null, idat)));
    }

    // A 1 x 1 gray PNG of the interlace method, with a chunk of the type and
    // data after its IHDR chunk when the type is not null.
    private static byte[] PngWithChunk(int interlace, string type, byte[] data) {
        MemoryStream ms = new MemoryStream();
        ms.Write(new byte[] {0x89, (byte) 'P', (byte) 'N', (byte) 'G', (byte) '\r', (byte) '\n', 0x1A, (byte) '\n'});
        WriteChunk(ms, "IHDR", new byte[] {0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, (byte) interlace});
        if (type != null) {
            WriteChunk(ms, type, data);
        }
        WriteChunk(ms, "IDAT", Compressor.Deflate(new byte[] {0, 0}));
        WriteChunk(ms, "IEND", new byte[0]);
        return ms.ToArray();
    }

    private static string SizeError(byte[] png) {
        return Assert.ThrowsAny<Exception>(() => ImageSize.Read(new MemoryStream(png))).Message;
    }

    [Fact]
    public void RejectsAnUnknownInterlaceMethodOrCriticalChunk() {
        // Only the interlace methods 0 and 1 are defined, and a critical chunk
        // that is not known cannot be passed over (ISO/IEC 15948, 11.2.2 and
        // 5.4). The rows of the image were read as if the method were 0, and
        // the chunk was passed over.
        foreach (int interlace in new int[] {2, 255}) {
            Assert.Equal("Unknown PNG interlace method.", DecodeError(PngWithChunk(interlace, null, null)));
            Assert.Equal("Unknown PNG interlace method.", SizeError(PngWithChunk(interlace, null, null)));
        }
        byte[] critical = PngWithChunk(0, "CgBI", new byte[4]);
        Assert.Equal("Unknown critical PNG chunk CgBI.", DecodeError(critical));
        Assert.Equal("Unknown critical PNG chunk CgBI.", SizeError(critical));
        // An unknown ancillary chunk, of a lowercase first letter, is passed over.
        byte[] ancillary = PngWithChunk(0, "cgBI", new byte[4]);
        new PNGImage(new MemoryStream(ancillary));
        ImageSize.Read(new MemoryStream(ancillary));
    }

    [Fact]
    public void RejectsAChunkLengthThatTheFileDoesNotHave() {
        byte[] valid = Png(1, 1, 8, 2, null, Compressor.Deflate(new byte[] {0, 0, 0, 0}));
        // The IDAT chunk starts after the signature and the 25 bytes of the IHDR chunk.
        byte[] lying = valid[..(33 + 18)];
        lying[33] = 0x7F;
        lying[34] = 0xFF;
        lying[35] = 0xFF;
        lying[36] = 0xF0;
        Assert.Equal("Unexpected end of the PNG stream.", DecodeError(lying));
    }

    [Fact]
    public void ReadsAStreamThatReturnsFewBytesAtATime() {
        byte[] file = File.ReadAllBytes(TestSupport.RepoPath("tests/data/PngSuite/BASN2C08.PNG"));
        PNGImage png = new PNGImage(new FewBytesStream(file));
        Assert.Equal("7855b9bf", TestSupport.Crc32(Decompressor.Inflate(png.GetData())));
    }

    [Fact]
    public void ATruecolorImageWithASuggestedPaletteIsDecodedAsTruecolor() {
        PNGImage png = Decode("PS1N2C16");
        Assert.Equal(2, png.GetColorType());
        Assert.Equal(6144, Decompressor.Inflate(png.GetData()).Length);
    }

    [Fact]
    public void DecodesGrayscaleWithAlpha() {
        PNGImage png = Decode("BASN4A08");
        Assert.Equal(32, png.GetWidth());
        Assert.Equal(32, png.GetHeight());
        Assert.Equal(4, png.GetColorType());
        Assert.Equal(8, png.GetBitDepth());
        byte[] gray = Decompressor.Inflate(png.GetData());
        Assert.Equal(1024, gray.Length);
        Assert.Equal("bfc7e22b", TestSupport.Crc32(gray));
        byte[] alpha = Decompressor.Inflate(png.GetAlpha());
        Assert.Equal(1024, alpha.Length);
        Assert.Equal("fa6029ad", TestSupport.Crc32(alpha));
    }

    [Fact]
    public void AnImageFromAGrayscalePngWithAlphaIsGrayWithASoftMask() {
        MemoryStream output = new MemoryStream();
        PDF pdf = new PDF(output);
        using (Stream stream = TestSupport.Open("tests/data/PngSuite/BASN4A08.PNG")) {
            Image image = new Image(pdf, stream);
            image.DrawOn(new Page(pdf, Letter.PORTRAIT));
        }
        pdf.Complete();
        string raw = TestSupport.Latin1(output.ToArray());
        Assert.Contains("DeviceGray", raw);
        Assert.Contains("/SMask", raw);
        Assert.DoesNotContain("DeviceRGB", raw);
    }

    [Fact]
    public void AnImageFromA16BitPngWithAlphaKeeps16BitsWithASoftMask() {
        foreach (string name in new string[] {"BASN4A16", "BASN6A16"}) {
            MemoryStream output = new MemoryStream();
            PDF pdf = new PDF(output);
            using (Stream stream = TestSupport.Open("tests/data/PngSuite/" + name + ".PNG")) {
                Image image = new Image(pdf, stream);
                image.DrawOn(new Page(pdf, Letter.PORTRAIT));
            }
            pdf.Complete();
            string raw = TestSupport.Latin1(output.ToArray());
            Assert.Contains("/BitsPerComponent 16", raw);
            Assert.Contains("/SMask", raw);
        }
    }

    [Fact]
    public void RejectsInterlacedImagesWithAClearError() {
        Exception e = Assert.ThrowsAny<Exception>(() => Decode("BASI0G08"));
        Assert.Equal("Interlaced PNG images are not supported.\n"
                + "Convert the image using OptiPNG:\noptipng -i0 -o7 myimage.png", e.Message);
    }
    // A truecolor PNG with a pHYs chunk of the given pixels per unit and unit:
    // 1 is the metre and 0 is a ratio of the axes with no size.
    private static byte[] PngWithPhys(int width, int height, int x, int y, int unit) {
        MemoryStream ms = new MemoryStream();
        ms.Write(new byte[] {0x89, (byte) 'P', (byte) 'N', (byte) 'G', (byte) '\r', (byte) '\n', 0x1A, (byte) '\n'});
        byte[] ihdr = new byte[13];
        PutInt(ihdr, 0, width);
        PutInt(ihdr, 4, height);
        ihdr[8] = 8;
        ihdr[9] = 2;
        WriteChunk(ms, "IHDR", ihdr);
        byte[] phys = new byte[9];
        PutInt(phys, 0, x);
        PutInt(phys, 4, y);
        phys[8] = (byte) unit;
        WriteChunk(ms, "pHYs", phys);
        WriteChunk(ms, "IDAT", Compressor.Deflate(new byte[height*(1 + 3*width)]));
        WriteChunk(ms, "IEND", new byte[0]);
        return ms.ToArray();
    }

    [Fact]
    public void ThePhysicalSizeChunkGivesTheSizeTheImageIsDrawnAt() {
        // A pHYs chunk whose unit is the metre says how large the image is
        // meant to be, so it is drawn that size rather than one point for each
        // of its pixels. 11811 pixels per metre is 300 dots per inch, and 1520
        // by 400 of them are 364.8 by 96 points.
        PNGImage png = new PNGImage(TestSupport.Open("resources/images/rgba-8bit-chunks.png"));
        Assert.Equal(1520, png.GetWidth());
        Assert.Equal(400, png.GetHeight());
        Assert.True(Math.Abs(png.GetPhysicalWidth() - 364.8f) < 0.01f);
        Assert.True(Math.Abs(png.GetPhysicalHeight() - 96f) < 0.01f);

        PDF pdf = TestSupport.NewPDF();
        Image image = new Image(pdf, TestSupport.Open("resources/images/rgba-8bit-chunks.png"));
        Assert.True(Math.Abs(image.GetWidth() - 364.8f) < 0.01f,
                "the image is not drawn at the size it asks for");
        Assert.True(Math.Abs(image.GetHeight() - 96f) < 0.01f,
                "the image is not drawn at the size it asks for");
    }

    [Fact]
    public void ThePhysicalSizeLeavesThePixelsOfTheImageObjectAlone() {
        // The size the image is drawn at is not the size of its samples: the
        // image object of the PDF holds the pixels, whatever the chunk says.
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Image image = new Image(pdf, TestSupport.Open("resources/images/rgba-8bit-chunks.png"));
        image.SetLocation(0f, 0f);
        image.DrawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.Contains("/Width 1520\n", raw);
        Assert.Contains("/Height 400\n", raw);
    }

    [Fact]
    public void AnImageWithNoPhysicalSizeIsDrawnAtOnePointForEachPixel() {
        // Most PNG files carry no pHYs chunk, and are drawn as they were.
        PNGImage png = new PNGImage(TestSupport.Open("tests/data/PngSuite/BASN2C08.PNG"));
        Assert.Equal(0f, png.GetPhysicalWidth());
        Assert.Equal(0f, png.GetPhysicalHeight());
        PDF pdf = TestSupport.NewPDF();
        Image image = new Image(pdf, TestSupport.Open("tests/data/PngSuite/BASN2C08.PNG"));
        Assert.True(Math.Abs(image.GetWidth() - 32f) < 0.01f);
        Assert.True(Math.Abs(image.GetHeight() - 32f) < 0.01f);
    }

    [Fact]
    public void APhysicalSizeChunkThatGivesNoSizeIsPassedOver() {
        // Unit 0 is the ratio of the two axes and says nothing about how large
        // the image is, and a count of zero pixels gives no size either.
        Assert.Equal(0f, new PNGImage(new MemoryStream(PngWithPhys(8, 8, 1, 4, 0))).GetPhysicalWidth());
        Assert.Equal(0f, new PNGImage(new MemoryStream(PngWithPhys(8, 8, 0, 4724, 1))).GetPhysicalWidth());
        Assert.Equal(0f, new PNGImage(new MemoryStream(PngWithPhys(8, 8, 4724, 0, 1))).GetPhysicalWidth());
    }

    [Fact]
    public void AnImageOfPixelsThatAreNotSquareIsDrawnWithEachAxisOfItsOwnSize() {
        // The chunk gives the pixels per metre of each axis on its own, so an
        // image of 4724 across and 2362 down is twice as tall as it is wide
        // for the same count of pixels.
        PNGImage png = new PNGImage(new MemoryStream(PngWithPhys(20, 20, 4724, 2362, 1)));
        Assert.True(Math.Abs(png.GetPhysicalWidth() - 12f) < 0.01f);
        Assert.True(Math.Abs(png.GetPhysicalHeight() - 24f) < 0.01f);
    }
    // The name of a file whose samples must be those of another, and why: the
    // PngSuite images of these groups are one image written in several ways,
    // so a decoder that reads them all gets the same pixels from each.
    private static readonly string[][] SAME = {
        new[] {"BASN0G16", "OI1N0G16", "OI2N0G16", "OI4N0G16", "OI9N0G16"},
        new[] {"BASN2C16", "OI1N2C16", "OI2N2C16", "OI4N2C16", "OI9N2C16"},
        new[] {"Z00N2C08", "Z03N2C08", "Z06N2C08", "Z09N2C08"},
        new[] {"TP1N3P08", "TBBN3P08", "TBGN3P08", "TBWN3P08", "TBYN3P08"},
        new[] {"BASN6A08", "BGAN6A08"},
    };

    [Fact]
    public void TheImagesThatAreOneImageWrittenSeveralWaysDecodeAlike() {
        // The IDAT chunks of an image may be split any way the writer likes,
        // its data deflated at any level, and a background color or a
        // background with alpha carried beside it; none of that is the image.
        // These are the groups of PngSuite that say so, and each of them is
        // one image: a decoder that reads the four OI files differently, or
        // the four Z files, has read the chunks and not the image.
        foreach (string[] group in SAME) {
            string first = TestSupport.Crc32(Decompressor.Inflate(Decode(group[0]).GetData()));
            for (int i = 1; i < group.Length; i++) {
                Assert.True(first == TestSupport.Crc32(Decompressor.Inflate(Decode(group[i]).GetData())),
                        group[i] + " does not have the samples of " + group[0]);
            }
        }
    }

    [Fact]
    public void AnImageOfEverySizeFromOneToFortyPixelsIsDecodedWhole() {
        // The rows of a palette image of 1, 2 or 4 bits end in the bits that
        // pad them to a byte, and a width that is not a whole number of bytes
        // is where a decoder reads the padding as pixels or loses the last
        // ones. PngSuite has a file of every such width.
        string[] names = {"S01N3P01", "S02N3P01", "S03N3P01", "S04N3P01",
                "S05N3P02", "S06N3P02", "S07N3P02", "S08N3P02", "S09N3P02",
                "S32N3P04", "S33N3P04", "S34N3P04", "S35N3P04", "S36N3P04",
                "S37N3P04", "S38N3P04", "S39N3P04", "S40N3P04"};
        foreach (string name in names) {
            PNGImage png = Decode(name);
            // The number in the name is the width and the height of the file.
            int size = int.Parse(name.Substring(1, 2));
            Assert.Equal(size, png.GetWidth());
            Assert.Equal(size, png.GetHeight());
            // A palette image is three bytes a pixel, whatever its bit depth.
            Assert.Equal(3*size*size, Decompressor.Inflate(png.GetData()).Length);
        }
    }

    // A PNG of the palette with the alpha of its colors.
    private static byte[] PalettePng(int width, int height, int bitDepth, byte[] palette, byte[] alpha, byte[] idat) {
        byte[] png = Png(width, height, bitDepth, 3, palette, idat);
        // The tRNS chunk goes after the signature, the IHDR and the PLTE chunks.
        int at = 8 + 25 + 12 + palette.Length;
        MemoryStream ms = new MemoryStream();
        ms.Write(png, 0, at);
        WriteChunk(ms, "tRNS", alpha);
        ms.Write(png, at, png.Length - at);
        return ms.ToArray();
    }

    // The PDF of a page with the image of the PNG, and the dictionary of the
    // image added to the objects of a PDF that was read.
    private static string[] Dictionaries(byte[] png) {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        new Image(pdf, new MemoryStream(png));
        new Page(pdf, Letter.PORTRAIT);
        pdf.Complete();
        System.Collections.Generic.List<PDFobj> objects = new System.Collections.Generic.List<PDFobj>();
        new Image(objects, new MemoryStream(png));
        return new string[] {
            TestSupport.Latin1(stream.ToArray()), string.Join(" ", objects[objects.Count - 1].dict)};
    }

    private static byte[] Concat(params byte[][] parts) {
        MemoryStream ms = new MemoryStream();
        foreach (byte[] part in parts) {
            ms.Write(part);
        }
        return ms.ToArray();
    }

    private static byte[] Repeat(byte value, int count) {
        byte[] bytes = new byte[count];
        Array.Fill(bytes, value);
        return bytes;
    }

    [Fact]
    public void TheIDATDataOfAGrayscaleTruecolorOrPaletteImageIsEmbeddedAsItIs() {
        byte[] gray = Compressor.Deflate(new byte[] {0, 0xA5, 0x80, 2, 0xFF, 0x00});
        byte[] rgb = Compressor.Deflate(new byte[] {1, 1, 2, 3, 4, 5, 6, 4, 1, 2, 3, 4, 5, 6});
        byte[] rgb16 = Compressor.Deflate(Concat(
                new byte[] {3}, Repeat(7, 12), new byte[] {2}, Repeat(9, 12)));
        byte[] indexes = Compressor.Deflate(new byte[] {0, 0x1B, 1, 0xE4});
        object[][] cases = {
            // name, PNG, IDAT data, the dictionary of the image object of the
            // PDF, and of the image added to the objects
            new object[] {"gray of 1 bit", Png(9, 2, 1, 0, null, gray), gray,
                "/ColorSpace /DeviceGray\n/BitsPerComponent 1\n" +
                    "/DecodeParms <</Predictor 15 /Colors 1 /BitsPerComponent 1 /Columns 9>>\n",
                "/ColorSpace /DeviceGray /BitsPerComponent 1 " +
                    "/DecodeParms << /Predictor 15 /Colors 1 /BitsPerComponent 1 /Columns 9 >>"},
            new object[] {"RGB of 8 bits", Png(2, 2, 8, 2, null, rgb), rgb,
                "/ColorSpace /DeviceRGB\n/BitsPerComponent 8\n" +
                    "/DecodeParms <</Predictor 15 /Colors 3 /BitsPerComponent 8 /Columns 2>>\n",
                "/ColorSpace /DeviceRGB /BitsPerComponent 8 " +
                    "/DecodeParms << /Predictor 15 /Colors 3 /BitsPerComponent 8 /Columns 2 >>"},
            new object[] {"RGB of 16 bits", Png(2, 2, 16, 2, null, rgb16), rgb16,
                "/ColorSpace /DeviceRGB\n/BitsPerComponent 16\n" +
                    "/DecodeParms <</Predictor 15 /Colors 3 /BitsPerComponent 16 /Columns 2>>\n",
                "/ColorSpace /DeviceRGB /BitsPerComponent 16 " +
                    "/DecodeParms << /Predictor 15 /Colors 3 /BitsPerComponent 16 /Columns 2 >>"},
            // Two colors, and the four indexes of 2 bits: the ones past the
            // palette are black.
            new object[] {"palette of 2 bits", Png(4, 2, 2, 3, new byte[] {10, 20, 30, 40, 50, 60}, indexes), indexes,
                "/ColorSpace [/Indexed /DeviceRGB 3 <0a141e28323c000000000000>]\n/BitsPerComponent 2\n" +
                    "/DecodeParms <</Predictor 15 /Colors 1 /BitsPerComponent 2 /Columns 4>>\n",
                "/ColorSpace [ /Indexed /DeviceRGB 3 <0a141e28323c000000000000> ] /BitsPerComponent 2 " +
                    "/DecodeParms << /Predictor 15 /Colors 1 /BitsPerComponent 2 /Columns 4 >>"},
        };
        foreach (object[] c in cases) {
            byte[] idat = (byte[]) c[2];
            string[] dictionaries = Dictionaries((byte[]) c[1]);
            Assert.Contains((string) c[3] + "/Length " + idat.Length + "\n>>\nstream\n" + TestSupport.Latin1(idat),
                    dictionaries[0]);
            Assert.DoesNotContain("/SMask", dictionaries[0]);
            Assert.Contains((string) c[4], dictionaries[1]);
        }
    }

    [Fact]
    public void ThePaletteImageWithAlphaHasTheSoftMaskOfItsIndexes() {
        // Two rows of 4 indexes of 2 bits, the second one filtered with Up,
        // and the alpha of the first two colors.
        byte[] idat = Compressor.Deflate(new byte[] {0, 0x1B, 2, 0xC9});
        byte[] png = PalettePng(4, 2, 2, new byte[] {10, 20, 30, 40, 50, 60}, new byte[] {0, 128}, idat);
        string[] dictionaries = Dictionaries(png);
        Assert.Contains("/ColorSpace /DeviceGray\n/BitsPerComponent 8\n", dictionaries[0]);
        Assert.Contains("/SMask ", dictionaries[0]);
        Assert.Contains("/ColorSpace [/Indexed /DeviceRGB 3 <0a141e28323c000000000000>]\n/BitsPerComponent 2\n" +
                "/DecodeParms <</Predictor 15 /Colors 1 /BitsPerComponent 2 /Columns 4>>\n" +
                "/Length " + idat.Length + "\n>>\nstream\n" + TestSupport.Latin1(idat), dictionaries[0]);
        Assert.Contains("/SMask", dictionaries[1]);
        Assert.Contains("/Indexed", dictionaries[1]);
        // The indexes 0 1 2 3 and, with the row above added, 3 2 1 0.
        PNGImage image = new PNGImage(new MemoryStream(png));
        Assert.Equal(new byte[] {0, 128, 255, 255, 255, 255, 128, 0}, Decompressor.Inflate(image.GetAlpha()));
        Assert.Equal(new byte[] {10, 20, 30, 40, 50, 60, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 40, 50, 60, 10, 20, 30},
                Decompressor.Inflate(image.GetData()));
    }

    [Fact]
    public void IDATDataThatIsMoreThanTheRowsIsDecodedAndCompressedAgain() {
        byte[] rows = {0, 1, 2, 3, 4, 5, 6};
        byte[] palette = {10, 20, 30, 40, 50, 60};
        byte[] deflated = Compressor.Deflate(rows);
        byte[][] pngs = {
            // Data after the rows, bytes after the stream, no checksum, and
            // a palette image with data after its rows.
            Png(2, 1, 8, 2, null, Compressor.Deflate(Concat(rows, new byte[] {9, 9, 9}))),
            Png(2, 1, 8, 2, null, Concat(deflated, new byte[] {0})),
            Png(2, 1, 8, 2, null, deflated[..^4]),
            Png(2, 1, 8, 3, palette, Compressor.Deflate(new byte[] {0, 1, 0, 0})),
        };
        foreach (byte[] png in pngs) {
            string[] dictionaries = Dictionaries(png);
            Assert.Contains("/ColorSpace /DeviceRGB\n/BitsPerComponent 8\n/Length ", dictionaries[0]);
            Assert.DoesNotContain("/DecodeParms", dictionaries[0]);
            Assert.DoesNotContain("/DecodeParms", dictionaries[1]);
        }
        PNGImage image = new PNGImage(new MemoryStream(Png(2, 1, 8, 2, null, Compressor.Deflate(Concat(rows,
                new byte[] {9})))));
        Assert.Equal(image.GetData(), image.stream);
        Assert.Equal(0, image.decodeColors);
    }

    [Fact]
    public void AnUnknownFilterTypeOfARowOfIDATDataEmbeddedAsItIsIsRefused() {
        byte[] palette = {10, 20, 30};
        Assert.Equal("Invalid PNG filter type 5.",
                DecodeError(Png(8, 2, 1, 0, null, Compressor.Deflate(new byte[] {0, 0xFF, 5, 0x00}))));
        Assert.Equal("Invalid PNG filter type 7.",
                DecodeError(Png(2, 2, 8, 2, null, Compressor.Deflate(new byte[] {1, 1, 2, 3, 4, 5, 6, 7, 1, 2, 3, 4, 5,
                6}))));
        Assert.Equal("Invalid PNG filter type 255.",
                DecodeError(Png(4, 1, 2, 3, palette, Compressor.Deflate(new byte[] {255, 0}))));
        Assert.Equal("Invalid PNG filter type 5.",
                DecodeError(PalettePng(4, 1, 2, palette, new byte[] {0}, Compressor.Deflate(new byte[] {5, 0}))));
    }

    [Fact]
    public void AnImageWhoseAlphaIsOpaqueInEveryPixelHasNoSoftMask() {
        // The second row of each image is filtered with Up, so that its alpha
        // is only 255 once the filter is undone.
        byte[] rgba = Compressor.Deflate(new byte[] {0, 1, 2, 3, 255, 4, 5, 6, 255, 2, 1, 1, 1, 0, 1, 1, 1, 0});
        byte[] grayAlpha = Compressor.Deflate(new byte[] {0, 7, 255, 8, 255, 2, 1, 0, 1, 0});
        byte[] palette = {10, 20, 30, 40, 50, 60};
        // Three indexes 0 of 2 bits, and the index 1 in the bits after them.
        byte[] indexes = Compressor.Deflate(new byte[] {0, 0x01, 0, 0x01});
        byte[] sixColors = {10, 20, 30, 10, 20, 30, 10, 20, 30, 10, 20, 30, 10, 20, 30, 10, 20, 30};
        object[][] cases = {
            new object[] {"RGBA", Png(2, 2, 8, 6, null, rgba), new byte[] {1, 2, 3, 4, 5, 6, 2, 3, 4, 5, 6, 7}},
            new object[] {"gray with alpha", Png(2, 2, 8, 4, null, grayAlpha), new byte[] {7, 8, 8, 9}},
            new object[] {"a palette of opaque colors",
                PalettePng(3, 2, 2, palette, new byte[] {255, 255}, indexes), sixColors},
            new object[] {"a transparent color that no pixel is",
                PalettePng(3, 2, 2, palette, new byte[] {255, 0}, indexes), sixColors},
        };
        foreach (object[] c in cases) {
            string[] dictionaries = Dictionaries((byte[]) c[1]);
            Assert.False(dictionaries[0].Contains("/SMask") || dictionaries[1].Contains("/SMask"), (string) c[0]);
            PNGImage image = new PNGImage(new MemoryStream((byte[]) c[1]));
            Assert.Null(image.GetAlpha());
            Assert.Equal((byte[]) c[2], Decompressor.Inflate(image.GetData()));
        }
        // One pixel that is not quite opaque keeps the alpha of all four.
        rgba = Compressor.Deflate(new byte[] {0, 1, 2, 3, 255, 4, 5, 6, 255, 2, 1, 1, 1, 0, 1, 1, 1, 255});
        PNGImage translucent = new PNGImage(new MemoryStream(Png(2, 2, 8, 6, null, rgba)));
        Assert.Equal(new byte[] {255, 255, 255, 254}, Decompressor.Inflate(translucent.GetAlpha()));
        // An image of alpha 0 in every pixel is transparent, and keeps its alpha.
        grayAlpha = Compressor.Deflate(new byte[] {0, 7, 0, 8, 0});
        PNGImage transparent = new PNGImage(new MemoryStream(Png(2, 1, 8, 4, null, grayAlpha)));
        Assert.Equal(new byte[] {0, 0}, Decompressor.Inflate(transparent.GetAlpha()));
    }

    [Fact]
    public void APDFA1DocumentHoldsAPngWithAlphaWhenEveryPixelIsOpaque() {
        // PDF/A-1 has no soft masks, and an image whose pixels are all opaque
        // needs none; one pixel that is not refuses the image.
        byte[] opaque = Compressor.Deflate(new byte[] {0, 1, 2, 3, 255, 4, 5, 6, 255});
        Assert.Equal("", ReviewMediaTest.PDFAImageError(Compliance.PDF_A_1B, Png(2, 1, 8, 6, null, opaque)));
        byte[] translucent = Compressor.Deflate(new byte[] {0, 1, 2, 3, 255, 4, 5, 6, 128});
        Assert.Equal("A document of PDF_A_1B cannot hold an image with transparency: "
                + "PDF/A-1 has no soft masks, so its images are opaque.",
                ReviewMediaTest.PDFAImageError(Compliance.PDF_A_1B, Png(2, 1, 8, 6, null, translucent)));
    }

    // PNG files whose IDAT data is embedded as it is, each with the samples
    // of its rows, the filters of the rows undone.
    private static object[][] SampleCases() {
        return new object[][] {
            // Two rows of 9 pixels of 1 bit, the second filtered with Up.
            new object[] {"gray of 1 bit", Png(9, 2, 1, 0, null, Compressor.Deflate(
                    new byte[] {0, 0xA5, 0x80, 2, 0xFF, 0x00})),
                new byte[] {0xA5, 0x80, 0xA4, 0x80}},
            // Sub, then Paeth.
            new object[] {"RGB of 8 bits", Png(2, 2, 8, 2, null, Compressor.Deflate(
                    new byte[] {1, 1, 2, 3, 4, 5, 6, 4, 1, 2, 3, 4, 5, 6})),
                new byte[] {1, 2, 3, 5, 7, 9, 2, 4, 6, 9, 12, 15}},
            // The indexes of 2 bits, not the colors, as the stream is /Indexed; Up.
            new object[] {"palette of 2 bits", Png(4, 2, 2, 3, new byte[] {10, 20, 30, 40, 50, 60},
                    Compressor.Deflate(new byte[] {0, 0x1B, 2, 0xE4})),
                new byte[] {0x1B, 0xFF}},
        };
    }

    // The image objects, in the order of their numbers.
    private static System.Collections.Generic.List<PDFobj> ImageObjects(
            System.Collections.Generic.List<PDFobj> objects) {
        System.Collections.Generic.List<PDFobj> images = new System.Collections.Generic.List<PDFobj>();
        foreach (PDFobj obj in objects) {
            if (obj.GetValue("/Subtype").Equals("/Image")) {
                images.Add(obj);
            }
        }
        return images;
    }

    // A PDF with a page that draws each PNG.
    private static byte[] PngSamplesDocument() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Page page = new Page(pdf, Letter.PORTRAIT);
        foreach (object[] c in SampleCases()) {
            new Image(pdf, new MemoryStream((byte[]) c[1])).DrawOn(page);
        }
        pdf.Complete();
        return stream.ToArray();
    }

    [Fact]
    public void TheDataOfAnImageEmbeddedAsItIsIsItsSamplesWhenRead() {
        System.Collections.Generic.List<PDFobj> images = ImageObjects(TestSupport.Read(PngSamplesDocument()));
        object[][] cases = SampleCases();
        Assert.Equal(cases.Length, images.Count);
        for (int i = 0; i < cases.Length; i++) {
            Assert.NotEqual("", images[i].GetValue("/DecodeParms"));
            Assert.Equal((byte[]) cases[i][2], images[i].GetData());
        }
    }

    [Fact]
    public void AnImageCopiedFromAPDFThatWasReadKeepsItsStream() {
        System.Collections.Generic.List<PDFobj> read = ImageObjects(TestSupport.Read(PngSamplesDocument()));
        // An image made from the object, and the page merged whole.
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Page page = new Page(pdf, Letter.PORTRAIT);
        foreach (PDFobj obj in read) {
            new Image(pdf, obj).DrawOn(page);
        }
        pdf.Complete();
        MemoryStream merged = new MemoryStream();
        PDF pdf2 = new PDF(merged);
        pdf2.Merge(TestSupport.Read(PngSamplesDocument()));
        pdf2.Complete();
        object[][] cases = SampleCases();
        foreach (byte[] copy in new byte[][] {stream.ToArray(), merged.ToArray()}) {
            System.Collections.Generic.List<PDFobj> copies = ImageObjects(TestSupport.Read(copy));
            Assert.Equal(read.Count, copies.Count);
            for (int i = 0; i < cases.Length; i++) {
                Assert.Equal(read[i].stream, copies[i].stream);
                Assert.Equal(read[i].GetValue("/DecodeParms"), copies[i].GetValue("/DecodeParms"));
                Assert.Equal(read[i].GetValue("/ColorSpace"), copies[i].GetValue("/ColorSpace"));
                Assert.Equal((byte[]) cases[i][2], copies[i].GetData());
            }
        }
    }

    // An image copied from a PDF that was read keeps its soft mask, the alpha
    // of a PNG, an image of its own copied with it, and its color key mask:
    // both were left out, and a logo on a transparent background was drawn
    // on a solid box (22 October 2026).
    [Fact]
    public void AnImageCopiedFromAPDFThatWasReadKeepsItsMasks() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Page page = new Page(pdf, Letter.PORTRAIT);
        foreach (string name in new string[] {"BASN6A08", "TBRN2C08"}) {
            using (Stream png = TestSupport.Open("tests/data/PngSuite/" + name + ".PNG")) {
                new Image(pdf, png).DrawOn(page);
            }
        }
        pdf.Complete();
        System.Collections.Generic.List<PDFobj> read = TestSupport.Read(stream.ToArray());
        System.Collections.Generic.List<PDFobj> drawn = DrawnImages(read);
        Assert.Equal(2, drawn.Count);
        Assert.NotEqual("", drawn[0].GetValue("/SMask"));
        Assert.NotEqual("", drawn[1].GetValue("/Mask"));
        var numbered = new System.Collections.Generic.Dictionary<int, PDFobj>();
        foreach (PDFobj obj in read) {
            numbered[obj.number] = obj;
        }
        foreach (bool encrypted in new bool[] {false, true}) {
            MemoryStream output = new MemoryStream();
            PDF copied = new PDF(output);
            if (encrypted) {
                copied.SetEncryption(new Encryption(copied, new Passwords(), new Permissions()));
            }
            Page copiedPage = new Page(copied, Letter.PORTRAIT);
            foreach (PDFobj obj in drawn) {
                new Image(copied, obj).DrawOn(copiedPage);
            }
            copied.Complete();
            System.Collections.Generic.List<PDFobj> objects = TestSupport.Read(output.ToArray(), "");
            var copies = new System.Collections.Generic.Dictionary<int, PDFobj>();
            foreach (PDFobj obj in objects) {
                copies[obj.number] = obj;
            }
            System.Collections.Generic.List<PDFobj> images = DrawnImages(objects);
            Assert.Equal(2, images.Count);
            PDFobj softMask = copies[images[0].GetObjectNumbers("/SMask")[0]];
            PDFobj alpha = numbered[drawn[0].GetObjectNumbers("/SMask")[0]];
            Assert.Equal(alpha.GetData(), softMask.GetData());
            Assert.Equal(drawn[1].GetValue("/Mask"), images[1].GetValue("/Mask"));
        }
    }

    // The images drawn, not their soft masks.
    private static System.Collections.Generic.List<PDFobj> DrawnImages(
            System.Collections.Generic.List<PDFobj> objects) {
        var drawn = new System.Collections.Generic.List<PDFobj>();
        foreach (PDFobj obj in ImageObjects(objects)) {
            if (obj.GetValue("/ColorSpace") != "/DeviceGray") {
                drawn.Add(obj);
            }
        }
        return drawn;
    }

    // The mask of an image that was not read from a PDF, which has no other
    // objects to copy it from, is refused, as a color space that refers to
    // one is.
    [Fact]
    public void AMaskThatCannotBeCopiedIsRefused() {
        PDFobj obj = new PDFobj();
        obj.dict = new System.Collections.Generic.List<string> {
                "<<", "/Width", "1", "/Height", "1", "/SMask", "5", "0", "R", ">>"};
        NotSupportedException e = Assert.Throws<NotSupportedException>(
                () => new Image(new PDF(new MemoryStream()), obj));
        Assert.Contains("/SMask 5 0 R", e.Message);
    }

    // The PDF of a page that draws the PngSuite images of the names.
    private static byte[] PngSuiteDocument(params string[] names) {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Page page = new Page(pdf, Letter.PORTRAIT);
        foreach (string name in names) {
            using (Stream png = TestSupport.Open("tests/data/PngSuite/" + name + ".PNG")) {
                new Image(pdf, png).DrawOn(page);
            }
        }
        pdf.Complete();
        return stream.ToArray();
    }

    // An image copied from a PDF that was read keeps its stencil mask, a /Mask
    // that refers to an image of one bit with /ImageMask true, copied with it
    // as its soft mask is: only the soft mask and the color key mask were
    // tested (the review of 28 October 2026). PDFjet draws no image with a
    // stencil mask, so the PDF read is one of two PNGs of 32 by 32 pixels, its
    // objects edited after they were read: the gray image of one bit made the
    // stencil mask of the color one.
    [Fact]
    public void AnImageCopiedFromAPDFThatWasReadKeepsItsStencilMask() {
        System.Collections.Generic.List<PDFobj> read =
                ImageObjects(TestSupport.Read(PngSuiteDocument("BASN2C08", "BASN0G01")));
        Assert.Equal(2, read.Count);
        PDFobj drawn = read[0];
        PDFobj stencil = read[1];
        int i = stencil.dict.IndexOf("/ColorSpace");
        Assert.True(i != -1 && stencil.dict[i + 1] == "/DeviceGray", string.Join(" ", stencil.dict));
        Assert.Equal("1", stencil.GetValue("/BitsPerComponent"));
        stencil.dict[i] = "/ImageMask";
        stencil.dict[i + 1] = "true";
        int open = drawn.dict.IndexOf("<<");
        drawn.dict.InsertRange(open + 1, new string[] {"/Mask", stencil.number.ToString(), "0", "R"});

        foreach (bool encrypted in new bool[] {false, true}) {
            MemoryStream output = new MemoryStream();
            PDF copied = new PDF(output);
            if (encrypted) {
                copied.SetEncryption(new Encryption(copied, new Passwords(), new Permissions()));
            }
            new Image(copied, drawn).DrawOn(new Page(copied, Letter.PORTRAIT));
            copied.Complete();
            System.Collections.Generic.List<PDFobj> objects = TestSupport.Read(output.ToArray(), "");
            var copies = new System.Collections.Generic.Dictionary<int, PDFobj>();
            foreach (PDFobj obj in objects) {
                copies[obj.number] = obj;
            }
            PDFobj image = null;
            foreach (PDFobj obj in ImageObjects(objects)) {
                if (obj.GetValue("/ImageMask") == "") {
                    image = obj;
                }
            }
            Assert.NotNull(image);
            System.Collections.Generic.List<string> tokens = image.ValueTokens("/Mask");
            Assert.True(tokens.Count == 3 && tokens[2] == "R",
                    "encrypted " + encrypted + ": /Mask " + string.Join(" ", tokens));
            Assert.True(copies.TryGetValue(image.GetObjectNumbers("/Mask")[0], out PDFobj mask));
            Assert.Equal("/Image", mask.GetValue("/Subtype"));
            Assert.Equal("true", mask.GetValue("/ImageMask"));
            Assert.Equal("", mask.GetValue("/ColorSpace"));
            Assert.Equal("32", mask.GetValue("/Width"));
            Assert.Equal(stencil.stream, mask.stream);
            Assert.Equal(stencil.GetValue("/DecodeParms"), mask.GetValue("/DecodeParms"));
        }
    }

    // The soft mask of an image copied from a PDF that was read keeps its
    // /Matte, the color the image was blended with (the review of 28 October
    // 2026). PDFjet writes no /Matte, so the soft mask of a PNG with alpha has
    // one added after it was read.
    [Fact]
    public void TheSoftMaskOfACopiedImageKeepsItsMatte() {
        PDFobj drawn = null;
        foreach (PDFobj obj in ImageObjects(TestSupport.Read(PngSuiteDocument("BASN6A08")))) {
            if (obj.GetValue("/SMask") != "") {
                drawn = obj;
            }
        }
        Assert.NotNull(drawn);
        PDFobj softMask = drawn.readObjects[drawn.GetObjectNumbers("/SMask")[0]];
        int open = softMask.dict.IndexOf("<<");
        softMask.dict.InsertRange(open + 1, new string[] {"/Matte", "[", "1", "1", "1", "]"});

        MemoryStream output = new MemoryStream();
        PDF copied = new PDF(output);
        new Image(copied, drawn).DrawOn(new Page(copied, Letter.PORTRAIT));
        copied.Complete();
        System.Collections.Generic.List<PDFobj> objects = TestSupport.Read(output.ToArray());
        var copies = new System.Collections.Generic.Dictionary<int, PDFobj>();
        foreach (PDFobj obj in objects) {
            copies[obj.number] = obj;
        }
        PDFobj image = null;
        foreach (PDFobj obj in ImageObjects(objects)) {
            if (obj.GetValue("/SMask") != "") {
                image = obj;
            }
        }
        Assert.NotNull(image);
        PDFobj mask = copies[image.GetObjectNumbers("/SMask")[0]];
        Assert.Equal("[ 1 1 1 ]", mask.GetValue("/Matte"));
        Assert.Equal(softMask.stream, mask.stream);
    }

    [Fact]
    public void TheDataOfEveryPngSuiteImageEmbeddedAsItIsHasNoFilterTypes() {
        int embedded = 0;
        foreach (string[] row in SUITE) {
            MemoryStream stream = new MemoryStream();
            PDF pdf = new PDF(stream);
            using (Stream input = TestSupport.Open("tests/data/PngSuite/" + row[0] + ".PNG")) {
                new Image(pdf, input).DrawOn(new Page(pdf, Letter.PORTRAIT));
            }
            pdf.Complete();
            foreach (PDFobj obj in ImageObjects(TestSupport.Read(stream.ToArray()))) {
                if (obj.GetValue("/DecodeParms").Equals("")) {
                    continue;
                }
                embedded++;
                int colors = row[3].Equals("2") ? 3 : 1;
                int rowLength = (int.Parse(row[1]) * colors * int.Parse(row[4]) + 7) / 8;
                Assert.True(int.Parse(row[2]) * rowLength == obj.GetData().Length, row[0]);
            }
        }
        Assert.True(embedded > 0);
    }

    // An image copied from a PDF into an encrypted one is encrypted with it,
    // its stream and the palette of its color space, which a reader decrypts
    // back to what they were: they were copied as they were, and a viewer
    // found no image (review of 11 October 2026, #11).
    [Fact]
    public void AnImageCopiedIntoAnEncryptedPDFIsEncrypted() {
        System.Collections.Generic.List<PDFobj> read = ImageObjects(TestSupport.Read(PngSamplesDocument()));
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.SetEncryption(new Encryption(pdf, new Passwords(), new Permissions()));
        Page page = new Page(pdf, Letter.PORTRAIT);
        foreach (PDFobj obj in read) {
            new Image(pdf, obj).DrawOn(page);
        }
        pdf.Complete();
        byte[] bytes = stream.ToArray();
        System.Collections.Generic.List<PDFobj> copies = ImageObjects(TestSupport.Read(bytes, ""));
        Assert.Equal(read.Count, copies.Count);
        string raw = TestSupport.Latin1(bytes);
        object[][] cases = SampleCases();
        int palettes = 0;
        for (int i = 0; i < cases.Length; i++) {
            string name = (string) cases[i][0];
            Assert.Equal(read[i].stream, copies[i].stream);
            string colorSpace = read[i].GetValue("/ColorSpace");
            Assert.Equal(colorSpace, copies[i].GetValue("/ColorSpace"));
            if (colorSpace.Contains("/Indexed")) {
                palettes++;
                int start = colorSpace.IndexOf('<') + 1;
                string palette = colorSpace.Substring(start, colorSpace.IndexOf('>') - start);
                Assert.False(raw.Contains(palette), name + ": the palette is in the PDF as it was");
            }
        }
        Assert.True(palettes > 0, "no image of a palette was copied");
    }

    // An image whose color space refers to another object of the PDF it was
    // read from is refused, as the object is not copied with it.
    [Fact]
    public void AnImageThatRefersToAnotherObjectIsRefused() {
        PDFobj obj = new PDFobj();
        obj.dict = new System.Collections.Generic.List<string> {"<<", "/Type", "/XObject", "/Subtype", "/Image",
                "/Width", "1", "/Height", "1", "/ColorSpace", "[", "/ICCBased", "5", "0", "R", "]",
                "/BitsPerComponent", "8", ">>"};
        Exception e = Assert.ThrowsAny<Exception>(() => new Image(TestSupport.NewPDF(), obj));
        Assert.Contains("/ICCBased 5 0 R", e.Message);
        obj.dict = new System.Collections.Generic.List<string> {"<<", "/Width", "1", "/Height", "1",
                "/ColorSpace", "5", "0", "R", ">>"};
        Assert.ThrowsAny<Exception>(() => new Image(TestSupport.NewPDF(), obj));
    }

    // IHDR is the first chunk, and the only IHDR: a tRNS before it was read for
    // a gray image, and an RGB image was written with the /Mask of a gray one
    // (review of 11 October 2026, #38).
    [Fact]
    public void TheIHDRChunkIsFirstAndOnce() {
        byte[] ihdr = new byte[13];
        PutInt(ihdr, 0, 1);
        PutInt(ihdr, 4, 1);
        ihdr[8] = 8;    // RGB of 8 bits
        ihdr[9] = 2;
        byte[] idat = Compressor.Deflate(new byte[] {0, 7, 7, 7});
        Func<(string, byte[])[], byte[]> png = chunks => {
            MemoryStream ms = new MemoryStream();
            ms.Write(new byte[] {0x89, (byte) 'P', (byte) 'N', (byte) 'G', (byte) '\r', (byte) '\n', 0x1A, (
                    byte) '\n'});
            foreach ((string type, byte[] data) in chunks) {
                WriteChunk(ms, type, data);
            }
            return ms.ToArray();
        };
        string want = "Invalid PNG: the IHDR chunk must be the first chunk, and only the first.";
        (string, byte[]) trns = ("tRNS", new byte[] {0, 7});
        Assert.Equal(want, DecodeError(png(new[] {trns, ("IHDR", ihdr), ("IDAT", idat), ("IEND", new byte[0])})));
        Assert.Equal(want, DecodeError(png(new[] {("IHDR", ihdr), ("IHDR", ihdr), ("IDAT", idat), ("IEND",
                new byte[0])})));
        // And ImageSize refuses what the constructor refuses (review of
        // 12 October 2026, R28)
        foreach (byte[] file in new[] {
                png(new[] {trns, ("IHDR", ihdr), ("IDAT", idat), ("IEND", new byte[0])}),
                png(new[] {("IHDR", ihdr), ("IHDR", ihdr), ("IDAT", idat), ("IEND", new byte[0])})}) {
            Exception e = Assert.ThrowsAny<Exception>(() => ImageSize.Read(new MemoryStream(file)));
            Assert.Equal(want, e.Message);
        }
        // In its place, the tRNS of an RGB image is its three samples.
        new PNGImage(new MemoryStream(png(new[] {("IHDR", ihdr), ("tRNS", new byte[] {0, 7, 0, 7, 0, 7}),
                ("IDAT", idat), ("IEND", new byte[0])})));
    }
}
}
