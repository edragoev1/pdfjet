/*
 * EncryptionTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.RegularExpressions;
using Xunit;

namespace PDFjet.NET {
/// <summary>AES-256 encryption with the standard security handler, read back with the passwords.</summary>
public class EncryptionTest {
    private static byte[] Encrypted(Compliance compliance, Passwords passwords, Permissions permissions) {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, compliance);
        pdf.SetTitle("Encrypted title");
        pdf.SetEncryption(new Encryption(pdf, passwords, permissions));
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(new Font(pdf, CoreFont.HELVETICA), "Secret text").SetLocation(50f, 50f).DrawOn(page);
        pdf.Complete();
        return stream.ToArray();
    }

    private static byte[] Encrypted(string user, string owner) {
        return Encrypted(Compliance.PDF_1_7,
                new Passwords().SetUserPassword(user).SetOwnerPassword(owner),
                new Permissions().Grant(UserAccess.PRINT));
    }

    private static int AccessValue(byte[] pdf) {
        Match match = Regex.Match(TestSupport.Latin1(pdf), "/P (-?\\d+)");
        Assert.True(match.Success);
        return int.Parse(match.Groups[1].Value, System.Globalization.CultureInfo.InvariantCulture);
    }

    private static string Title(List<PDFobj> objects) {
        return TestSupport.Utf16Hex(TestSupport.FindObject(objects, "/Producer").GetValue("/Title"));
    }

    [Fact]
    public void ReadsBackWithTheUserOrTheOwnerPassword() {
        byte[] pdf = Encrypted("hello", "world");
        foreach (string password in new[] {"hello", "world"}) {
            List<PDFobj> objects = TestSupport.Read(pdf, password);
            Assert.Single(new PDF().GetPageObjects(objects));
            Assert.Equal("Encrypted title", Title(objects));
        }
    }

    [Fact]
    public void TheTitleIsNotInTheFileInPlainText() {
        string raw = TestSupport.Latin1(Encrypted("hello", "world"));
        Assert.DoesNotContain("feff0045006e0063", raw);
        Assert.Contains("/Encrypt ", raw);
    }

    [Fact]
    public void AWrongOrMissingPasswordFailsWithAMessage() {
        byte[] pdf = Encrypted("hello", "world");
        // UnauthorizedAccessException, not a plain Exception (review of 17 October 2026)
        Exception wrong = Assert.Throws<UnauthorizedAccessException>(() => TestSupport.Read(pdf, "wrong"));
        Assert.Equal("The password of the PDF is not correct.", wrong.Message);
        Exception missing = Assert.Throws<UnauthorizedAccessException>(() => TestSupport.Read(pdf));
        Assert.Equal("The PDF needs a password.", missing.Message);
    }

    [Fact]
    public void AnEmptyUserPasswordOpensWithoutAPassword() {
        Assert.Equal("Encrypted title", Title(TestSupport.Read(Encrypted("", "owner"))));
    }

    [Fact]
    public void ANonAsciiPasswordIsUtf8() {
        byte[] pdf = Encrypted("пароль", "owner");
        Assert.Equal("Encrypted title", Title(TestSupport.Read(pdf, "пароль")));
    }

    [Fact]
    public void PasswordsAreCutAt127Bytes() {
        string password = new string('a', 200);
        byte[] pdf = Encrypted(password, "owner");
        Assert.Equal("Encrypted title", Title(TestSupport.Read(pdf, password.Substring(0, 127))));
        Assert.ThrowsAny<Exception>(() => TestSupport.Read(pdf, password.Substring(0, 126)));
    }

    [Fact]
    public void TheDictionarySaysTheKeyIs256BitsForAcrobat() {
        // Adobe Acrobat opens no AES-256 file without /Length, though PDF 2.0
        // leaves it optional for V 5 (found on 1 October 2026, with Example_47)
        Assert.Contains("/R 6\n/Length 256\n", TestSupport.Latin1(Encrypted("", "world")));
    }

    [Fact]
    public void PermissionsAreANegativeNumberWithTheReservedBitsSet() {
        Assert.Equal(-3900, AccessValue(Encrypted("hello", "world")));
    }

    [Fact]
    public void PdfUaGrantsExtractionForAccessibility() {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        byte[] pdf = Encrypted(Compliance.PDF_UA_1,
                new Passwords().SetUserPassword("hello").SetOwnerPassword("world"),
                new Permissions().Grant(UserAccess.PRINT));
        int access = AccessValue(pdf);
        Assert.Equal(-3388, access);
        Assert.True(((UserAccess) access).HasFlag(UserAccess.EXTRACT_CONTENTS_FOR_ACCESSIBILITY));
    }

    [Fact]
    public void ACryptFilterThatIsAnObjectOfItsOwnIsFollowed() {
        // The /CF dictionary and the filter in it as objects of their own, as
        // pdf.js tests them in issue7665: the method was not found, and the
        // streams and the strings of the PDF were left encrypted.
        Func<int, string, PDFobj> obj = (number, raw) => {
            PDFobj o = new PDF().GetObject(System.Text.Encoding.Latin1.GetBytes(raw), 0);
            o.number = number;
            return o;
        };
        List<PDFobj> objects = new List<PDFobj> {
            obj(7, "7 0 obj << /StdCF 8 0 R >> endobj"),
            obj(8, "8 0 obj << /AuthEvent /DocOpen /CFM /AESV3 /Length 32 >> endobj"),
            obj(9, "9 0 obj << /StdCF << /CFM /AESV2 >> >> endobj"),
        };
        var cases = new (string cf, int want)[] {
            ("7 0 R", Decryptor.AES_256),
            ("9 0 R", Decryptor.AES_128),
            ("<< /StdCF 8 0 R >>", Decryptor.AES_256),
            ("<< /StdCF << /CFM /V2 >> >>", Decryptor.RC4),
            ("99 0 R", Decryptor.NONE),
        };
        foreach (var c in cases) {
            PDFobj encrypt = obj(6, "6 0 obj << /Filter /Standard /V 5 /CF " + c.cf + " /StmF /StdCF >> endobj");
            Assert.Equal((c.cf, c.want), (c.cf, Decryptor.GetMethod(encrypt, "/StdCF", objects)));
        }
    }
    // A stamp's stream is encrypted as every other stream of an encrypted
    // document, and reads back as it was drawn (review of 11 October 2026, #1).
    [Fact]
    public void EncryptsTheStreamOfAStamp() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.SetEncryption(new Encryption(pdf,
                new Passwords().SetUserPassword("hello").SetOwnerPassword("world"),
                new Permissions().Grant(UserAccess.PRINT)));
        Page page = new Page(pdf, Letter.PORTRAIT);
        Stamp stamp = new Stamp(pdf).SetSize(20f, 10f);
        stamp.FillRect(0f, 0f, 20f, 10f);
        stamp.Complete();
        stamp.DrawOn(page);
        pdf.Complete();
        PDFobj form = null;
        foreach (PDFobj obj in TestSupport.Read(stream.ToArray(), "hello")) {
            if (obj.GetValue("/Subtype").Equals("/Form")) {
                form = obj;
            }
        }
        Assert.NotNull(form);
        Assert.Contains("20 0 l", TestSupport.Latin1(form.GetData()));
    }

    // A password is prepared with SASLprep, as PDF 2.0 asks of AES-256: the
    // PDF opens with an accented letter typed as one character or as a letter
    // and an accent, with a full-width letter or its ASCII one, and a password
    // of a character PDF 2.0 does not allow is refused (review of 11 October
    // 2026, #27).
    [Fact]
    public void ThePasswordIsPreparedWithSASLprep() {
        var cases = new (string set, string open)[] {
            ("cafe\u0301", "caf\u00e9"),
            ("caf\u00e9", "cafe\u0301"),
            ("\uff30\uff21\uff33\uff33", "PASS"),
            ("I\u00adX", "\u2168"),
        };
        foreach (var c in cases) {
            byte[] pdf = Encrypted(c.set, "owner");
            Assert.Equal("Encrypted title", Title(TestSupport.Read(pdf, c.open)));
            Assert.Equal("Encrypted title", Title(TestSupport.Read(pdf, c.set)));
        }
        PDF doc = new PDF(new MemoryStream());
        Exception e = Assert.ThrowsAny<Exception>(() => new Encryption(doc,
                new Passwords().SetUserPassword("bell\u0007"), new Permissions()));
        Assert.Contains("U+0007", e.Message);
    }

    // A PDF whose password was taken as it was, before 9.0.5 and by other
    // writers, still opens with it: the password's own bytes are tried after
    // the prepared ones.
    [Fact]
    public void APasswordTakenAsItWasStillOpens() {
        List<byte[]> got = Decryptor.Aes256Passwords("cafe\u0301");
        Assert.Equal(2, got.Count);
        Assert.Equal("caf\u00e9", System.Text.Encoding.UTF8.GetString(got[0]));
        Assert.Equal("cafe\u0301", System.Text.Encoding.UTF8.GetString(got[1]));
        Assert.Single(Decryptor.Aes256Passwords("ascii"));
    }

    // A password of revisions 2 to 4 has one '?' for a character past U+FFFF,
    // as in Go and Swift, and not one for each UTF-16 unit (review of
    // 17 October 2026)
    [Fact]
    public void ACharacterPastFFFFIsOneQuestionMarkOfThePassword() {
        var method = typeof(PDF).Assembly.GetType("PDFjet.NET.Decryptor").GetMethod("Latin1Password",
                System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Static);
        Assert.Equal(new byte[] {(byte) 'a', (byte) '?', 0xE9},
                (byte[]) method.Invoke(null, new object[] {"a\uD83D\uDE00\u00E9"}));
        Assert.Equal(32, ((byte[]) method.Invoke(null, new object[] {string.Concat(Enumerable.Repeat("\uD83D\uDE00",
                40))})).Length);
    }
}
}
