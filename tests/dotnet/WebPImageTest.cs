/*
 * WebPImageTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.IO;
using System.Linq;
using System.Text;
using Xunit;

namespace PDFjet.NET {
/// <summary>
/// The WebP files of tests/data/webp, which the tests of every port read, and
/// expected.txt there: the name, the width and the height of each, and the CRC-32
/// of its colors and of its alpha, or - for an opaque one.
/// </summary>
public class WebPImageTest {
    private const string END = "Unexpected end of the WebP stream.";
    private const string TOO_LARGE = "The WebP image is larger than 268435456 bytes.";

    // The small files, of which every start and every change of a byte is read
    private static readonly string[] SMALL = {
        "animation-lossless", "animation-lossy", "lossless-four", "lossless-ten",
        "lossless-two", "lossy-low", "lossy-sharp", "metadata"};

    private static byte[] WebP(string name) {
        return File.ReadAllBytes(TestSupport.RepoPath("tests/data/webp/" + name + ".webp"));
    }

    private static uint Crc(byte[] deflated) {
        return Convert.ToUInt32(TestSupport.Crc32(Decompressor.Inflate(deflated)), 16);
    }

    // Returns the line of expected.txt for the image, or the message of its error.
    private static string Line(string name, byte[] data) {
        try {
            WebPImage image = new WebPImage(data, false);
            return name + ".webp " + image.GetWidth() + " " + image.GetHeight() + " "
                    + Crc(image.GetData()).ToString("x") + " "
                    + (image.GetAlpha() == null ? "-" : Crc(image.GetAlpha()).ToString("x"));
        } catch (Exception e) when (e is InvalidDataException || e is EndOfStreamException
                || e is NotSupportedException) {
            return e.Message;
        }
    }

    [Fact]
    public void ThePixelsAreThoseExpected() {
        string[] lines = File.ReadAllLines(TestSupport.RepoPath("tests/data/webp/expected.txt"));
        Assert.Equal(21, lines.Length);
        foreach (string expected in lines) {
            string name = expected.Substring(0, expected.IndexOf('.'));
            byte[] data = WebP(name);
            Assert.Equal(expected, Line(name, data));
            ImageSize size = ImageSize.Read(new MemoryStream(data));
            Image image = new Image(TestSupport.NewPDF(), new MemoryStream(data));
            Assert.Equal(size.GetWidth(), image.GetWidth());
            Assert.Equal(size.GetHeight(), image.GetHeight());
        }
    }

    [Fact]
    public void OneCutShortIsRefused() {
        foreach (string name in SMALL) {
            byte[] data = WebP(name);
            string whole = Line(name, data);
            for (int length = 0; length < data.Length; length++) {
                string got = Line(name, data.Take(length).ToArray());
                // Whole without what comes after the image; one cut between two chunks has no image
                Assert.True(got == whole || got == END || got.EndsWith("has no image.", StringComparison.Ordinal)
                        || got.EndsWith("has no frame.", StringComparison.Ordinal), length + " bytes of " + name + ": " + got);
            }
            Assert.NotEqual(whole, Line(name, data.Take(data.Length / 2).ToArray()));
        }
    }

    // One made large is not decoded, as that of a few bytes can be of 256 MB.
    private static bool IsLarge(byte[] data) {
        try {
            WebPImage image = new WebPImage(data, true);
            return image.GetWidth()*image.GetHeight() > 1 << 20;
        } catch (Exception e) when (e is InvalidDataException || e is EndOfStreamException
                || e is NotSupportedException) {
            return false;
        }
    }

    [Fact]
    public void OneDamagedIsReadOrRefused() {
        foreach (string name in SMALL) {
            byte[] data = WebP(name);
            for (int i = 12; i < data.Length; i++) {
                foreach (byte change in new byte[] {0xFF, 0x10, 0x01}) {
                    byte[] damaged = (byte[]) data.Clone();
                    damaged[i] ^= change;
                    if (!IsLarge(damaged)) {
                        Line(name, damaged);
                    }
                }
            }
        }
    }

    private static byte[] Canvas(int width, int height) {
        byte[] data = WebP("metadata");
        for (int i = 0; i < 3; i++) {
            data[24 + i] = (byte) ((width - 1) >> 8 * i);
            data[27 + i] = (byte) ((height - 1) >> 8 * i);
        }
        return data;
    }

    private static void Refuses(byte[] data, string message) {
        Assert.Equal(message, Assert.ThrowsAny<Exception>(
                () => new Image(TestSupport.NewPDF(), new MemoryStream(data))).Message);
    }

    [Fact]
    public void WhatIsNotReadIsRefusedWithAMessage() {
        Refuses(Canvas(16384, 16384), TOO_LARGE);
        Assert.Equal(TOO_LARGE, Assert.ThrowsAny<Exception>(
                () => ImageSize.Read(new MemoryStream(Canvas(16384, 16384)))).Message);
        Refuses(Canvas(38, 21), "The WebP image is not of the size of its header.");
        Refuses(Encoding.ASCII.GetBytes("RIFF    WEBPABCD\u0004\0\0\0abcd"),
                "The WebP file does not start with its image.");
        Refuses(Encoding.ASCII.GetBytes("GIF89a and the rest of it, which is not read"),
                "The image is not a PNG, JPEG, BMP or WebP file.");
    }

    [Fact]
    public void OneIsDrawnInAnSVG() {
        string[] drawn = SVGMaskTest.MaskPDF("<image width=\"37\" href=\"data:image/webp;base64,"
                + Convert.ToBase64String(WebP("lossless-ten")) + "\"/>", Compliance.PDF_1_7);
        Assert.Contains("37 0 0 21 0 771 cm\n/Im", drawn[0]);
        Assert.Contains("/Width 37\n/Height 21\n", drawn[1]);
    }
}
}
