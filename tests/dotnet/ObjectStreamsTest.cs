/*
 * ObjectStreamsTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using Xunit;

namespace PDFjet.NET {
// The structure elements of a compressed document packed in object streams,
// and its cross-reference table a stream: read back, the same elements as the
// same document written plain; more than one object stream for a long table;
// plain in PDF/A-1 and uncompressed; and in an encrypted document, the strings
// of the packed elements readable once it is opened, the object stream
// encrypted, not each string in it. As Go's objectstreams_test.go.
public sealed class ObjectStreamsTest {
    // A tagged document of a line in French and a table of 150 rows, more than
    // 400 elements, with its elements packed or not.
    private static byte[] Document(Compliance compliance, bool packed, bool compressed) {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, compliance);
        pdf.objectStreamsOff = !packed;
        pdf.SetTitle("Packed");
        pdf.SetCompression(compressed);
        Font font = TestSupport.PlexSans(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(font, "Une ligne").SetLanguage("fr-CA").SetLocation(50f, 40f).DrawOn(page);
        List<List<Cell>> data = new List<List<Cell>>();
        data.Add(new List<Cell> { new Cell(font, "Name"), new Cell(font, "Value") });
        for (int i = 0; i < 150; i++) {
            data.Add(new List<Cell> { new Cell(font, "Row " + i), new Cell(font, (7 * i).ToString()) });
        }
        Table table = new Table().SetTableData(data, 1).SetLocation(50f, 60f);
        List<Page> pages = new List<Page>();
        table.DrawOn(pdf, page, pages, Letter.PORTRAIT);
        foreach (Page p in pages) {
            pdf.AddPage(p);
        }
        pdf.Complete();
        return stream.ToArray();
    }

    // The structure elements of a PDF read, each its tokens after "N 0 obj",
    // with each reference written as what it is to: the element's structure
    // type, or the page's place among the pages; sorted. The numbers of the
    // objects are not the same packed and plain: an object stream takes one.
    private static List<string> Elements(byte[] pdf) {
        Dictionary<int, List<string>> dicts = new Dictionary<int, List<string>>();
        List<int> pages = new List<int>();
        foreach (PDFobj obj in TestSupport.Read(pdf)) {
            List<string> d = obj.GetDict();
            if (d.Count < 4 || obj.stream != null) {
                continue;
            }
            List<string> tokens = d.GetRange(3, d.Count - 3);
            tokens.Remove("endobj");
            dicts[obj.GetNumber()] = tokens;
            if (obj.GetValue("/Type") == "/Page") {
                pages.Add(obj.GetNumber());
            }
        }
        pages.Sort();
        List<string> all = new List<string>();
        foreach (List<string> d in dicts.Values) {
            if (d.Count < 3 || d[1] != "/S") {
                continue;
            }
            List<string> output = new List<string>();
            for (int i = 0; i < d.Count; i++) {
                int n;
                if (i + 2 < d.Count && d[i + 1] == "0" && d[i + 2] == "R" && int.TryParse(d[i], out n)) {
                    List<string> target;
                    if (pages.Contains(n)) {
                        output.Add("page " + pages.IndexOf(n));
                    } else if (dicts.TryGetValue(n, out target) && target.Count > 2 && target[1] == "/S") {
                        output.Add(target[2]);
                    } else {
                        output.Add("object");
                    }
                    i += 2;
                    continue;
                }
                output.Add(d[i]);
            }
            all.Add(string.Join(" ", output));
        }
        all.Sort(string.CompareOrdinal);
        return all;
    }

    private static int Count(byte[] pdf, string text) {
        string s = Encoding.Latin1.GetString(pdf);
        int n = 0;
        for (int i = s.IndexOf(text, StringComparison.Ordinal); i >= 0;
                i = s.IndexOf(text, i + 1, StringComparison.Ordinal)) {
            n++;
        }
        return n;
    }

    [Fact]
    public void HoldTheElementsWrittenPlain() {
        byte[] packed = Document(Compliance.PDF_A_3A_UA_1, true, true);
        byte[] plain = Document(Compliance.PDF_A_3A_UA_1, false, true);
        Assert.True(Count(packed, "/Type /ObjStm") >= 2, "more than 200 elements, more than one object stream");
        Assert.Equal(1, Count(packed, "/Type /XRef"));
        Assert.Equal(0, Count(packed, "\nxref\n"));
        Assert.Equal(0, Count(plain, "/Type /ObjStm") + Count(plain, "/Type /XRef"));
        Assert.True(2 * packed.Length < plain.Length, packed.Length + " bytes packed, " + plain.Length + " plain");
        List<string> a = Elements(packed);
        List<string> b = Elements(plain);
        Assert.True(b.Count > 400, b.Count + " elements");
        Assert.Equal(b, a);
    }

    [Fact]
    public void NoneInPDFA1NorUncompressed() {
        using (TestSupport.AllowCoreFonts()) {
            foreach (byte[] pdf in new byte[][] {
                    Document(Compliance.PDF_A_1A, true, true), Document(Compliance.PDF_UA_1, true, false) }) {
                Assert.Equal(0, Count(pdf, "/Type /ObjStm"));
                Assert.Equal(1, Count(pdf, "\nxref\n"));
            }
        }
    }

    [Fact]
    public void AnEncryptedPDFEncryptsTheStreamNotItsStrings() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1);
        pdf.SetTitle("Encrypted and packed");
        pdf.SetEncryption(new Encryption(pdf, new Passwords().SetUserPassword("user").SetOwnerPassword("owner"),
                new Permissions().Grant(UserAccess.PRINT)));
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(TestSupport.PlexSans(pdf), "Bonjour").SetLanguage("fr-CA").SetAltDescription("A greeting")
                .SetLocation(50f, 50f).DrawOn(page);
        pdf.Complete();
        byte[] bytes = stream.ToArray();
        Assert.Equal(1, Count(bytes, "/Type /ObjStm"));
        Assert.Equal(0, Count(bytes, "A greeting"));
        bool found = false;
        foreach (PDFobj obj in TestSupport.Read(bytes, "user")) {
            if (obj.GetValue("/Alt") == "") {
                continue;
            }
            found = true;
            byte[] alt = new byte[] { 0xFE, 0xFF }.Concat(Encoding.BigEndianUnicode.GetBytes("A greeting")).ToArray();
            Assert.Equal("<" + Util.ToHexString(alt).ToLowerInvariant() + ">", obj.GetValue("/Alt").ToLowerInvariant());
            Assert.Equal("<" + Util.ToHexString(Encoding.ASCII.GetBytes("fr-CA")).ToLowerInvariant() + ">",
                    obj.GetValue("/Lang").ToLowerInvariant());
        }
        Assert.True(found, "no element with an Alt");
    }
}
}
