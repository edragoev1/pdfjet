/*
 * ImageDataTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.IO;
using System.Reflection;
using Xunit;

namespace PDFjet.NET {
/// <summary>
/// An image read once as ImageData and written into many PDFs: each PDF is the
/// one the bytes of the file make, and the data does not change.
/// </summary>
public sealed class ImageDataTest {
    private static readonly String[] Files = {
        "resources/images/rgba-8bit-chunks.png", "resources/images/qrcode.png", "resources/images/cmyk.jpg",
        "resources/images/palette.bmp", "resources/images/up-arrow.png"};

    // The PDF of a page with the image of make, with the date and the ID of
    // every PDF made here
    private static byte[] Pdf(Func<PDF, Image> make, bool encrypted) {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Set(pdf, "createDate", "2026-12-12T17:00:00Z");
        Set(pdf, "uuid", "00000000000000000000000000000000");
        if (encrypted) {
            pdf.SetEncryption(new Encryption(pdf, new Passwords(), new Permissions()));
        }
        Page page = new Page(pdf, Letter.PORTRAIT);
        Image image = make(pdf);
        image.SetLocation(50f, 50f);
        image.DrawOn(page);
        pdf.Complete();
        return stream.ToArray();
    }

    private static void Set(PDF pdf, String name, String value) {
        typeof(PDF).GetField(name, BindingFlags.NonPublic | BindingFlags.Instance).SetValue(pdf, value);
    }

    private static byte[] Read(String file) {
        return File.ReadAllBytes(TestSupport.RepoPath(file));
    }

    [Fact]
    public void APdfOfImageDataIsThePdfOfTheBytes() {
        foreach (String file in Files) {
            byte[] bytes = Read(file);
            ImageData data = new ImageData(bytes);
            byte[] fromBytes = Pdf(pdf => new Image(pdf, bytes), false);
            Assert.Equal(fromBytes, Pdf(pdf => new Image(pdf, data), false));
            Assert.Equal(fromBytes, Pdf(pdf => new Image(pdf, new ImageData(TestSupport.RepoPath(file))), false));
        }
    }

    [Fact]
    public void OneImageDataMakesManyPdfsAnEncryptedOneAmongThem() {
        foreach (String file in Files) {
            byte[] bytes = Read(file);
            ImageData data = new ImageData(bytes);
            byte[] first = Pdf(pdf => new Image(pdf, data), false);
            byte[] encrypted = Pdf(pdf => new Image(pdf, data), true);
            Assert.NotEqual(first, encrypted);
            // The encrypted PDF encrypted its own copy: the data is as it was
            Assert.Equal(first, Pdf(pdf => new Image(pdf, data), false));
            Assert.Equal(Pdf(pdf => new Image(pdf, bytes), true).Length, encrypted.Length);
        }
    }

    [Fact]
    public void TheBytesOfAJpegCanChangeAfterItIsRead() {
        byte[] bytes = Read("resources/images/cmyk.jpg");
        byte[] before = Pdf(pdf => new Image(pdf, (byte[]) bytes.Clone()), false);
        ImageData data = new ImageData(bytes);
        Array.Clear(bytes, 100, bytes.Length - 100);
        Assert.Equal(before, Pdf(pdf => new Image(pdf, data), false));
    }

    [Fact]
    public void TheSizeIsThePixelsOfTheFile() {
        ImageData data = new ImageData(TestSupport.RepoPath("resources/images/qrcode.png"));
        PNGImage png = new PNGImage(new MemoryStream(Read("resources/images/qrcode.png")));
        Assert.Equal(png.GetWidth(), data.GetPixelWidth());
        Assert.Equal(png.GetHeight(), data.GetPixelHeight());
    }
}
}   // End of namespace PDFjet.NET
