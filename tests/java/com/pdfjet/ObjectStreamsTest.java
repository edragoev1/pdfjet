/*
 * ObjectStreamsTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

import org.junit.jupiter.api.Test;

import com.pdfjet.encryption.Passwords;
import com.pdfjet.encryption.Permissions;
import com.pdfjet.encryption.UserAccess;

/**
 * The structure elements of a compressed document packed in object streams,
 * and its cross-reference table a stream: read back, the same elements as
 * the same document written plain; more than one object stream for a long
 * table; plain in PDF/A-1 and uncompressed; and in an encrypted document, the
 * strings of the packed elements readable once it is opened, the object
 * stream encrypted, not each string in it. As Go's objectstreams_test.go.
 */
public class ObjectStreamsTest {
    // A tagged document of a line in French and a table of 150 rows, more
    // than 400 elements, with its elements packed or not.
    private static byte[] document(Compliance compliance, boolean packed, boolean compressed) throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos, compliance);
        pdf.objectStreamsOff = !packed;
        pdf.setTitle("Packed");
        pdf.setCompression(compressed);
        Font font = TestSupport.plexSans(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(font, "Une ligne").setLanguage("fr-CA").setLocation(50f, 40f).drawOn(page);
        List<List<Cell>> data = new ArrayList<List<Cell>>();
        List<Cell> header = new ArrayList<Cell>();
        header.add(new Cell(font, "Name"));
        header.add(new Cell(font, "Value"));
        data.add(header);
        for (int i = 0; i < 150; i++) {
            List<Cell> row = new ArrayList<Cell>();
            row.add(new Cell(font, "Row " + i));
            row.add(new Cell(font, Integer.toString(7 * i)));
            data.add(row);
        }
        Table table = new Table().setTableData(data, 1).setLocation(50f, 60f);
        List<Page> pages = new ArrayList<Page>();
        table.drawOn(pdf, page, pages, Letter.PORTRAIT);
        for (Page p : pages) {
            pdf.addPage(p);
        }
        pdf.complete();
        return bos.toByteArray();
    }

    // The structure elements of a PDF read, each its tokens after "N 0 obj",
    // with each reference written as what it is to: the element's structure
    // type, or the page's place among the pages; sorted. The numbers of the
    // objects are not the same packed and plain: an object stream takes one.
    private static List<List<String>> elements(byte[] pdf, String password) throws Exception {
        List<PDFobj> objects = password == null ? TestSupport.read(pdf) : TestSupport.read(pdf, password);
        final Map<Integer, List<String>> dicts = new HashMap<Integer, List<String>>();
        final List<Integer> pages = new ArrayList<Integer>();
        for (PDFobj obj : objects) {
            List<String> d = obj.getDict();
            if (d.size() < 4 || obj.stream != null) {
                continue;
            }
            List<String> tokens = new ArrayList<String>(d.subList(3, d.size()));
            tokens.remove("endobj");
            dicts.put(obj.getNumber(), tokens);
            if (obj.getValue("/Type").equals("/Page")) {
                pages.add(obj.getNumber());
            }
        }
        Collections.sort(pages);
        List<List<String>> all = new ArrayList<List<String>>();
        for (List<String> d : dicts.values()) {
            if (d.size() < 3 || !d.get(1).equals("/S")) {
                continue;
            }
            List<String> out = new ArrayList<String>();
            for (int i = 0; i < d.size(); i++) {
                if (i + 2 < d.size() && d.get(i + 1).equals("0") && d.get(i + 2).equals("R")
                        && d.get(i).matches("\\d+")) {
                    int n = Integer.parseInt(d.get(i));
                    List<String> target = dicts.get(n);
                    if (pages.contains(n)) {
                        out.add("page " + pages.indexOf(n));
                    } else if (target != null && target.size() > 2 && target.get(1).equals("/S")) {
                        out.add(target.get(2));
                    } else {
                        out.add("object");
                    }
                    i += 2;
                    continue;
                }
                out.add(d.get(i));
            }
            all.add(out);
        }
        Collections.sort(all, new Comparator<List<String>>() {
            @Override
            public int compare(List<String> a, List<String> b) {
                return String.join("\u0000", a).compareTo(String.join("\u0000", b));
            }
        });
        return all;
    }

    private static int count(byte[] pdf, String text) {
        String s = new String(pdf, StandardCharsets.ISO_8859_1);
        int n = 0;
        for (int i = s.indexOf(text); i >= 0; i = s.indexOf(text, i + 1)) {
            n++;
        }
        return n;
    }

    @Test
    void holdTheElementsWrittenPlain() throws Exception {
        byte[] packed = document(Compliance.PDF_A_3A_UA_1, true, true);
        byte[] plain = document(Compliance.PDF_A_3A_UA_1, false, true);
        assertTrue(count(packed, "/Type /ObjStm") >= 2, "more than 200 elements, more than one object stream");
        assertEquals(1, count(packed, "/Type /XRef"));
        assertEquals(0, count(packed, "\nxref\n"));
        assertEquals(0, count(plain, "/Type /ObjStm") + count(plain, "/Type /XRef"));
        assertTrue(2 * packed.length < plain.length, packed.length + " bytes packed, " + plain.length + " plain");
        List<List<String>> a = elements(packed, null);
        List<List<String>> b = elements(plain, null);
        assertTrue(b.size() > 400, b.size() + " elements");
        assertEquals(b, a);
    }

    @Test
    void noneInPDFA1NorUncompressed() throws Exception {
        TestSupport.allowCoreFonts(true);
        try {
            for (byte[] pdf : new byte[][] {
                    document(Compliance.PDF_A_1A, true, true), document(Compliance.PDF_UA_1, true, false)}) {
                assertEquals(0, count(pdf, "/Type /ObjStm"));
                assertEquals(1, count(pdf, "\nxref\n"));
            }
        } finally {
            TestSupport.allowCoreFonts(false);
        }
    }

    @Test
    void anEncryptedPDFEncryptsTheStreamNotItsStrings() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos, Compliance.PDF_UA_1);
        pdf.setTitle("Encrypted and packed");
        pdf.setEncryption(new Encryption(pdf, new Passwords().setUserPassword("user").setOwnerPassword("owner"),
                new Permissions().grant(UserAccess.PRINT)));
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(TestSupport.plexSans(pdf), "Bonjour").setLanguage("fr-CA").setAltDescription("A greeting")
                .setLocation(50f, 50f).drawOn(page);
        pdf.complete();
        byte[] bytes = bos.toByteArray();
        assertEquals(1, count(bytes, "/Type /ObjStm"));
        boolean found = false;
        for (PDFobj obj : TestSupport.read(bytes, "user")) {
            if (obj.getValue("/Alt").isEmpty()) {
                continue;
            }
            found = true;
            assertEquals("<" + Util.toHexString("\uFEFFA greeting".getBytes(StandardCharsets.UTF_16BE)) + ">",
                    obj.getValue("/Alt").toLowerCase());
            assertEquals("<" + Util.toHexString("fr-CA".getBytes(StandardCharsets.US_ASCII)) + ">",
                    obj.getValue("/Lang").toLowerCase());
        }
        assertTrue(found, "no element with an Alt");
        assertFalse(count(bytes, "A greeting") > 0);
    }
}
