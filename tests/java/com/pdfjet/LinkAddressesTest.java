/*
 * LinkAddressesTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.junit.jupiter.api.Test;

class LinkAddressesTest {
    // The parts of the text: each address in brackets, with its URI.
    private static String marked(String text) {
        StringBuilder buf = new StringBuilder();
        int from = 0;
        for (Addresses.Address address : Addresses.in(text)) {
            buf.append(text, from, address.start);
            buf.append('[').append(text, address.start, address.end).append(' ').append(address.uri).append(']');
            from = address.end;
        }
        return buf.append(text.substring(from)).toString();
    }

    @Test
    void addressesAreFound() {
        String[][] found = {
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
        for (String[] c : found) {
            assertEquals(c[1], marked(c[0]));
        }
        String[] none = {
            "", "www.", "http://", "https://x", "a@b", "@home", "me@host.c0m", "2 @ 3.50", "www..com", "e-mail@",
            "Ж@пример.бг", "https://bank.com@evil.com/", "javascript:alert(1)", "a.b", "x@y@z.com", "ftp://a.com",
            "https://.a.com", "https://a.com./x", "pdfjet.com",
        };
        for (String text : none) {
            assertEquals(text, marked(text));
        }
    }

    @Test
    void addressesAreFoundInLinearTime() {
        long start = System.nanoTime();
        for (String part : new String[] {")", "(", "www.a.", "a@", ".", "a@b.com "}) {
            StringBuilder buf = new StringBuilder("https://a.com/");
            for (int i = 0; i < 200000; i++) {
                buf.append(part);
            }
            Addresses.in(buf.toString());
        }
        long elapsed = (System.nanoTime() - start)/1000000L;
        assertTrue(elapsed < 5000L, "took " + elapsed + " ms");
    }

    @Test
    void ofAParagraph() throws Exception {
        Font font = TestSupport.plexSans(new PDF(new ByteArrayOutputStream()));
        TextLine text = new TextLine(font, "See www.a.com, or b@c.com").setDestination("here");
        text.lineBreaks = 1;
        Paragraph paragraph = new Paragraph()
                .add(new TextLine(font, "Before").setTextColor(Color.red))
                .addJoined(text)
                .add(new TextLine(font, "www.own.com").setURIAction("https://other.com"))
                .add(new TextLine(font, "www.alt.com").setAltDescription("Our site"));
        List<TextLine> lines = paragraph.getTextLines();
        paragraph.linkAddresses();
        paragraph.linkAddresses();  // Again: the links are links already
        List<String> parts = new ArrayList<String>();
        for (int i = 0; i < lines.size(); i++) {
            TextLine line = lines.get(i);
            String uri = (line.getURIAction() == null) ? "" : line.getURIAction();
            String destination = (line.getDestination() == null) ? "" : line.getDestination();
            boolean joined = i >= 1 && i < 5;
            assertEquals(joined && i != 2 && i != 4, paragraph.joinsPrevious(i), "joined: " + i);
            parts.add((joined ? "&" : "+") + line.getText() + "|" + uri + "|" + destination);
            boolean linked = !uri.isEmpty() && !uri.equals("https://other.com");
            assertEquals(linked, line.getUnderline(), line.getText());
            assertEquals(linked, Arrays.equals(new float[] {0f, 0f, 1f}, line.getTextColor()), line.getText());
        }
        assertEquals("+Before|| &See ||here &www.a.com|https://www.a.com| &, or || &b@c.com|mailto:b@c.com| "
                + "+www.own.com|https://other.com| +www.alt.com||", String.join(" ", parts));
        assertEquals(1, lines.get(4).lineBreaks);
        assertEquals(0, lines.get(1).lineBreaks);
    }

    // The words of a paragraph stay where they are when its addresses are links,
    // and in PDF/UA each link is a Link with its annotation.
    @Test
    void areDrawnWhereTheTextWas() throws Exception {
        float[][] ends = new float[2][];
        String raw = "";
        for (int i = 0; i < 2; i++) {
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            PDF pdf = new PDF(bos, Compliance.PDF_A_3A_UA_1).setTitle("Test");
            pdf.objectStreamsOff = true;
            Paragraph paragraph = new Paragraph(new TextLine(TestSupport.plexSans(pdf),
                    "Our site is https://pdfjet.com/a, and (support@pdfjet.com) answers. "
                    + "Then the text goes on in rows."));
            if (i == 1) {
                paragraph.linkAddresses();
            }
            Page page = new Page(pdf, Letter.PORTRAIT);
            TextFrame frame = new TextFrame(Arrays.asList(paragraph));
            frame.setLocation(50f, 50f);
            ends[i] = frame.setWidth(180f).setHeight(400f).drawOn(page);
            pdf.complete();
            raw = TestSupport.latin1(bos.toByteArray());
        }
        assertArrayEquals(ends[0], ends[1]);
        assertEquals(2, raw.split("/S /URI\n", -1).length - 1);
        assertTrue(raw.contains("/Subtype /Link") && raw.contains("/S /Link"), "the links are not tagged");
    }
}
