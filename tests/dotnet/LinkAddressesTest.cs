/*
 * LinkAddressesTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Text;
using Xunit;

namespace PDFjet.NET {
/// <summary>
/// The web and email addresses of a paragraph made links.
/// </summary>
public class LinkAddressesTest {
    // The parts of the text: each address in brackets, with its URI.
    private static string Marked(string text) {
        StringBuilder buf = new StringBuilder();
        int from = 0;
        foreach (Addresses.Address address in Addresses.In(text)) {
            buf.Append(text.Substring(from, address.start - from)).Append('[');
            buf.Append(text.Substring(address.start, address.end - address.start));
            buf.Append(' ').Append(address.uri).Append(']');
            from = address.end;
        }
        return buf.Append(text.Substring(from)).ToString();
    }

    [Fact]
    public void AddressesAreFound() {
        string[,] found = {
            {"See https://pdfjet.com/a.", "See [https://pdfjet.com/a https://pdfjet.com/a]."},
            {"(www.example.org)", "([www.example.org https://www.example.org])"},
            {"HTTP://Example.COM:8080?a=b#c", "[HTTP://Example.COM:8080?a=b#c HTTP://Example.COM:8080?a=b#c]"},
            {"Write to ana.k@example.co.uk, or call", "Write to [ana.k@example.co.uk mailto:ana.k@example.co.uk], or call"},
            {"https://a.org/wiki/B_(c)) x", "[https://a.org/wiki/B_(c) https://a.org/wiki/B_(c)]) x"},
            {"„http://bg.example/път“", "„[http://bg.example/път http://bg.example/%D0%BF%D1%8A%D1%82]“"},
            {"请看 https://a.com。", "请看 [https://a.com https://a.com]。"},
            {"😀 www.a.com/😀!", "😀 [www.a.com/😀 https://www.a.com/%F0%9F%98%80]!"},
            {"a@b.com c@d.com", "[a@b.com mailto:a@b.com] [c@d.com mailto:c@d.com]"},
        };
        for (int i = 0; i < found.GetLength(0); i++) {
            Assert.Equal(found[i, 1], Marked(found[i, 0]));
        }
        string[] none = {
            "", "www.", "http://", "https://x", "a@b", "@home", "me@host.c0m", "2 @ 3.50", "www..com", "e-mail@",
            "Ж@пример.бг", "https://bank.com@evil.com/", "javascript:alert(1)", "a.b", "x@y@z.com", "ftp://a.com",
            "https://.a.com", "https://a.com./x", "pdfjet.com",
        };
        foreach (string text in none) {
            Assert.Equal(text, Marked(text));
        }
    }

    [Fact]
    public void AddressesAreFoundInLinearTime() {
        Stopwatch time = Stopwatch.StartNew();
        foreach (string part in new[] {")", "(", "www.a.", "a@", ".", "a@b.com "}) {
            Addresses.In("https://a.com/" + String.Concat(Enumerable.Repeat(part, 200000)));
        }
        Assert.True(time.ElapsedMilliseconds < 5000, "took " + time.ElapsedMilliseconds + " ms");
    }

    [Fact]
    public void OfAParagraph() {
        Font font = TestSupport.PlexSans(new PDF(new MemoryStream()));
        TextLine text = new TextLine(font, "See www.a.com, or b@c.com").SetDestination("here");
        text.lineBreaks = 1;
        Paragraph paragraph = new Paragraph()
                .Add(new TextLine(font, "Before").SetTextColor(Color.red))
                .AddJoined(text)
                .Add(new TextLine(font, "www.own.com").SetURIAction("https://other.com"))
                .Add(new TextLine(font, "www.alt.com").SetAltDescription("Our site"));
        List<TextLine> lines = paragraph.GetTextLines();
        paragraph.LinkAddresses();
        paragraph.LinkAddresses();  // Again: the links are links already
        List<string> parts = new List<string>();
        for (int i = 0; i < lines.Count; i++) {
            TextLine line = lines[i];
            string uri = line.GetURIAction() ?? "";
            bool joined = i >= 1 && i < 5;
            Assert.Equal(joined && i != 2 && i != 4, paragraph.JoinsPrevious(i));
            parts.Add((joined ? "&" : "+") + line.GetText() + "|" + uri + "|" + line.GetDestination());
            bool linked = uri != "" && uri != "https://other.com";
            Assert.Equal(linked, line.GetUnderline());
            Assert.Equal(linked, line.GetTextColor().SequenceEqual(new[] {0f, 0f, 1f}));
        }
        Assert.Equal("+Before|| &See ||here &www.a.com|https://www.a.com| &, or || &b@c.com|mailto:b@c.com| "
                + "+www.own.com|https://other.com| +www.alt.com||", String.Join(" ", parts));
        Assert.Equal(1, lines[4].lineBreaks);
        Assert.Equal(0, lines[1].lineBreaks);
    }

    // The words of a paragraph stay where they are when its addresses are links,
    // and in PDF/UA each link is a Link with its annotation.
    [Fact]
    public void AreDrawnWhereTheTextWas() {
        float[][] ends = new float[2][];
        string raw = "";
        for (int i = 0; i < 2; i++) {
            MemoryStream stream = new MemoryStream();
            PDF pdf = new PDF(stream, Compliance.PDF_A_3A_UA_1).SetTitle("Test");
            pdf.objectStreamsOff = true;
            Paragraph paragraph = new Paragraph(new TextLine(TestSupport.PlexSans(pdf),
                    "Our site is https://pdfjet.com/a, and (support@pdfjet.com) answers. "
                    + "Then the text goes on in rows."));
            if (i == 1) {
                paragraph.LinkAddresses();
            }
            Page page = new Page(pdf, Letter.PORTRAIT);
            TextFrame frame = new TextFrame(new List<Paragraph> {paragraph});
            frame.SetLocation(50f, 50f);
            ends[i] = frame.SetWidth(180f).SetHeight(400f).DrawOn(page);
            pdf.Complete();
            raw = TestSupport.Latin1(stream.ToArray());
        }
        Assert.Equal(ends[0], ends[1]);
        Assert.Equal(2, raw.Split("/S /URI\n").Length - 1);
        Assert.Contains("/Subtype /Link", raw);
        Assert.Contains("/S /Link", raw);
    }
}
}   // End of namespace PDFjet.NET
