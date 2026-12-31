/**
 * LinkAddressesTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

/// The web and email addresses of a paragraph made links.
@Suite struct LinkAddressesTests {
    // The parts of the text: each address in brackets, with its URI.
    private func marked(_ str: String) -> String {
        let text = Array(str.unicodeScalars)
        func part(_ from: Int, _ to: Int) -> String {
            return String(String.UnicodeScalarView(text[from..<to]))
        }
        var result = ""
        var from = 0
        for address in Addresses.of(text) {
            result += part(from, address.start) + "[" + part(address.start, address.end) + " " + address.uri + "]"
            from = address.end
        }
        return result + part(from, text.count)
    }

    @Test func addressesAreFound() {
        let found = [
            ("See https://pdfjet.com/a.", "See [https://pdfjet.com/a https://pdfjet.com/a]."),
            ("(www.example.org)", "([www.example.org https://www.example.org])"),
            ("HTTP://Example.COM:8080?a=b#c", "[HTTP://Example.COM:8080?a=b#c HTTP://Example.COM:8080?a=b#c]"),
            ("Write to ana.k@example.co.uk, or call", "Write to [ana.k@example.co.uk mailto:ana.k@example.co.uk], or call"),
            ("https://a.org/wiki/B_(c)) x", "[https://a.org/wiki/B_(c) https://a.org/wiki/B_(c)]) x"),
            ("„http://bg.example/път“", "„[http://bg.example/път http://bg.example/%D0%BF%D1%8A%D1%82]“"),
            ("请看 https://a.com。", "请看 [https://a.com https://a.com]。"),
            ("😀 www.a.com/😀!", "😀 [www.a.com/😀 https://www.a.com/%F0%9F%98%80]!"),
            ("a@b.com c@d.com", "[a@b.com mailto:a@b.com] [c@d.com mailto:c@d.com]"),
        ]
        for (text, want) in found {
            #expect(marked(text) == want)
        }
        let none = [
            "", "www.", "http://", "https://x", "a@b", "@home", "me@host.c0m", "2 @ 3.50", "www..com", "e-mail@",
            "Ж@пример.бг", "https://bank.com@evil.com/", "javascript:alert(1)", "a.b", "x@y@z.com", "ftp://a.com",
            "https://.a.com", "https://a.com./x", "pdfjet.com",
        ]
        for text in none {
            #expect(marked(text) == text)
        }
    }

    @Test func addressesAreFoundInLinearTime() {
        let start = Date()
        for part in [")", "(", "www.a.", "a@", ".", "a@b.com "] {
            _ = Addresses.of(Array(("https://a.com/" + String(repeating: part, count: 200000)).unicodeScalars))
        }
        let elapsed = Date().timeIntervalSince(start)
        #expect(elapsed < 20, "took \(elapsed) s")
    }

    @Test func ofAParagraph() throws {
        let font = try TestSupport.plexSans(TestSupport.newPDF())
        let text = TextLine(font, "See www.a.com, or b@c.com").setDestination("here")
        text.lineBreaks = 1
        let paragraph = Paragraph()
            .add(TextLine(font, "Before").setTextColor(Color.red))
            .addJoined(text)
            .add(TextLine(font, "www.own.com").setURIAction("https://other.com"))
            .add(TextLine(font, "www.alt.com").setAltDescription("Our site"))
        paragraph.linkAddresses()
        paragraph.linkAddresses()   // Again: the links are links already
        let lines = paragraph.getTextLines()
        var parts = [String]()
        for (i, line) in lines.enumerated() {
            let uri = line.getURIAction() ?? ""
            let joined = i >= 1 && i < 5
            #expect(paragraph.joinsPrevious(i) == (joined && i != 2 && i != 4), "joined: \(i)")
            parts.append((joined ? "&" : "+") + (line.getText() ?? "") + "|" + uri + "|" + (line.getDestination() ?? ""))
            let linked = uri != "" && uri != "https://other.com"
            #expect(line.getUnderline() == linked)
            #expect((line.getTextColor() == [0, 0, 1]) == linked)
        }
        #expect(parts.joined(separator: " ") == "+Before|| &See ||here &www.a.com|https://www.a.com| &, or || &b@c.com|mailto:b@c.com| "
                + "+www.own.com|https://other.com| +www.alt.com||")
        #expect(lines[4].lineBreaks == 1 && lines[1].lineBreaks == 0)
    }

    // The words of a paragraph stay where they are when its addresses are links,
    // and in PDF/UA each link is a Link with its annotation.
    @Test func areDrawnWhereTheTextWas() throws {
        var ends = [[Float]]()
        var raw = ""
        for linked in [false, true] {
            let memory = MemoryPDF(Compliance.PDF_A_3A_UA_1)
            memory.pdf.setTitle("Test")
            memory.pdf.objectStreamsOff = true
            let paragraph = Paragraph(TextLine(try TestSupport.plexSans(memory.pdf),
                    "Our site is https://pdfjet.com/a, and (support@pdfjet.com) answers. "
                    + "Then the text goes on in rows."))
            if linked {
                paragraph.linkAddresses()
            }
            let page = Page(memory.pdf, Letter.PORTRAIT)
            let frame = TextFrame([paragraph])
            frame.setLocation(50, 50)
            ends.append(frame.setWidth(180).setHeight(400).drawOn(page))
            try memory.pdf.complete()
            raw = TestSupport.latin1(memory.bytes)
        }
        #expect(ends[0] == ends[1])
        #expect(raw.components(separatedBy: "/S /URI\n").count - 1 == 2)
        #expect(raw.contains("/Subtype /Link") && raw.contains("/S /Link"), "the links are not tagged")
    }
}
