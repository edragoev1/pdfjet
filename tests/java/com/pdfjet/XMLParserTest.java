/*
 * XMLParserTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayInputStream;
import java.nio.charset.StandardCharsets;
import java.util.List;
import org.junit.jupiter.api.Test;

// The XML reader of SVG images: what it reads, of an SVG and of the Cross
// Industry Invoice of PDFjet Pro, where it came from, and what it refuses.
class XMLParserTest {
    // An invoice as the Cross Industry Invoice of ZUGFeRD and Factur-X is
    // written: the prefixes of the namespaces, the codes in attributes, and a
    // line of goods.
    private static final String INVOICE =
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"
            + "<rsm:CrossIndustryInvoice\n"
            + "        xmlns:rsm=\"urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100\"\n"
            + "        xmlns:ram=\"urn:un:unece:uncefact:data:standard:ReusableAggregateBusinessInformationEntity:100\"\n"
            + "        xmlns:udt=\"urn:un:unece:uncefact:data:standard:UnqualifiedDataType:100\">\n"
            + "    <rsm:ExchangedDocumentContext>\n"
            + "        <ram:GuidelineSpecifiedDocumentContextParameter>\n"
            + "            <ram:ID>urn:factur-x.eu:1p0:basic</ram:ID>\n"
            + "        </ram:GuidelineSpecifiedDocumentContextParameter>\n"
            + "    </rsm:ExchangedDocumentContext>\n"
            + "    <rsm:ExchangedDocument>\n"
            + "        <ram:ID>RE-2026-0042</ram:ID>\n"
            + "        <ram:TypeCode>380</ram:TypeCode>\n"
            + "        <ram:IssueDateTime>\n"
            + "            <udt:DateTimeString format=\"102\">20260922</udt:DateTimeString>\n"
            + "        </ram:IssueDateTime>\n"
            + "        <ram:IncludedNote><ram:Content>Zahlbar ohne Abzug &amp; ohne Skonto</ram:Content></ram:IncludedNote>\n"
            + "    </rsm:ExchangedDocument>\n"
            + "    <rsm:SupplyChainTradeTransaction>\n"
            + "        <ram:IncludedSupplyChainTradeLineItem>\n"
            + "            <ram:SpecifiedTradeProduct><ram:Name>PDFjet für Java</ram:Name></ram:SpecifiedTradeProduct>\n"
            + "            <ram:SpecifiedLineTradeDelivery>\n"
            + "                <ram:BilledQuantity unitCode=\"C62\">1</ram:BilledQuantity>\n"
            + "            </ram:SpecifiedLineTradeDelivery>\n"
            + "        </ram:IncludedSupplyChainTradeLineItem>\n"
            + "        <ram:IncludedSupplyChainTradeLineItem>\n"
            + "            <ram:SpecifiedTradeProduct><ram:Name>Support</ram:Name></ram:SpecifiedTradeProduct>\n"
            + "            <ram:SpecifiedLineTradeDelivery>\n"
            + "                <ram:BilledQuantity unitCode=\"C62\">2</ram:BilledQuantity>\n"
            + "            </ram:SpecifiedLineTradeDelivery>\n"
            + "        </ram:IncludedSupplyChainTradeLineItem>\n"
            + "        <ram:ApplicableHeaderTradeSettlement>\n"
            + "            <ram:InvoiceCurrencyCode>EUR</ram:InvoiceCurrencyCode>\n"
            + "            <ram:SpecifiedTradeSettlementHeaderMonetarySummation>\n"
            + "                <ram:GrandTotalAmount>708.05</ram:GrandTotalAmount>\n"
            + "            </ram:SpecifiedTradeSettlementHeaderMonetarySummation>\n"
            + "        </ram:ApplicableHeaderTradeSettlement>\n"
            + "    </rsm:SupplyChainTradeTransaction>\n"
            + "</rsm:CrossIndustryInvoice>\n";

    private static XMLNode parse(String xml) throws Exception {
        return XMLParser.parse(xml.getBytes(StandardCharsets.UTF_8));
    }

    private static String message(String xml) {
        return assertThrows(XMLException.class, () -> parse(xml)).getMessage();
    }

    // The parse of an SVG image, which skips a DOCTYPE.
    private static XMLNode parseSkipping(String xml) throws Exception {
        return XMLParser.parseSkippingDoctype(xml.getBytes(StandardCharsets.UTF_8));
    }

    private static String messageSkipping(String xml) {
        return assertThrows(XMLException.class, () -> parseSkipping(xml)).getMessage();
    }

    @Test
    void readsTheValuesOfAnInvoiceByTheirPath() throws Exception {
        XMLNode invoice = parse(INVOICE);
        assertEquals("rsm:CrossIndustryInvoice", invoice.getName());
        assertEquals("CrossIndustryInvoice", invoice.getLocalName());
        assertEquals("urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100", invoice.getNamespace());
        assertEquals("RE-2026-0042", invoice.getValue("ExchangedDocument/ID"));
        assertEquals("380", invoice.getValue("ExchangedDocument/TypeCode"));
        assertEquals("20260922", invoice.getValue("ExchangedDocument/IssueDateTime/DateTimeString"));
        assertEquals("EUR", invoice.getValue(
                "SupplyChainTradeTransaction/ApplicableHeaderTradeSettlement/InvoiceCurrencyCode"));
        assertEquals("708.05", invoice.getValue("SupplyChainTradeTransaction/ApplicableHeaderTradeSettlement"
                + "/SpecifiedTradeSettlementHeaderMonetarySummation/GrandTotalAmount"));
        assertNull(invoice.getValue("ExchangedDocument/NotThere"));
    }

    @Test
    void readsTheLinesOfAnInvoiceAndTheirAttributes() throws Exception {
        XMLNode invoice = parse(INVOICE);
        List<XMLNode> lines = invoice.findAll(
                "SupplyChainTradeTransaction/IncludedSupplyChainTradeLineItem");
        assertEquals(2, lines.size());
        assertEquals("PDFjet für Java", lines.get(0).getValue("SpecifiedTradeProduct/Name"));
        assertEquals("Support", lines.get(1).getValue("SpecifiedTradeProduct/Name"));
        XMLNode quantity = lines.get(0).find("SpecifiedLineTradeDelivery/BilledQuantity");
        assertEquals("1", quantity.getText());
        assertEquals("C62", quantity.getAttribute("unitCode"));
        assertNull(quantity.getAttribute("currencyID"));
        // The namespace of an element is the one of its prefix.
        assertEquals("urn:un:unece:uncefact:data:standard:"
                + "ReusableAggregateBusinessInformationEntity:100", quantity.getNamespace());
        // A * in the path is an element of any name.
        assertEquals(2, invoice.findAll("SupplyChainTradeTransaction/*/SpecifiedTradeProduct").size());
    }

    @Test
    void readsTheEntitiesOfXMLAndTheNumericOnes() throws Exception {
        assertEquals("Zahlbar ohne Abzug & ohne Skonto",
                parse(INVOICE).getValue("ExchangedDocument/IncludedNote/Content"));
        assertEquals("< > & \" '", parse("<a>&lt; &gt; &amp; &quot; &apos;</a>").getText());
        assertEquals(" €😀", parse("<a>&#160;&#x20AC;&#x1F600;</a>").getText());
        assertEquals("a&b", parse("<a note=\"a&amp;b\"/>").getAttribute("note"));
    }

    @Test
    void readsCommentseCDATAAndProcessingInstructions() throws Exception {
        XMLNode node = parse("<?xml version=\"1.0\"?><!-- a note -->\n"
                + "<a><?target data?><b><![CDATA[ <not> & an element ]]></b><!--x--></a>");
        // getText is the text as it is, and getValue is it without the
        // spaces and line breaks at its ends.
        assertEquals(" <not> & an element ", node.find("b").getText());
        assertEquals("<not> & an element", node.getValue("b"));
    }

    @Test
    void readsTheTextOfAnElementAndNotOfTheElementsInIt() throws Exception {
        XMLNode node = parse("<a>one<b>two</b>three</a>");
        assertEquals("onethree", node.getText());
        assertEquals("two", node.getValue("b"));
        assertEquals(1, node.getChildren().size());
    }

    @Test
    void readsTagsThatCloseThemselvesAndAttributesInBothQuotes() throws Exception {
        XMLNode node = parse("<a><b id='1' note = \"two\" /><b id='2'/></a>");
        List<XMLNode> found = node.findAll("b");
        assertEquals(2, found.size());
        assertEquals("1", found.get(0).getAttribute("id"));
        assertEquals("two", found.get(0).getAttribute("note"));
        assertEquals("", found.get(1).getText());
        assertEquals(0, parse("<a/>").getChildren().size());
    }

    @Test
    void readsTheDefaultNamespaceAndTheOnesOfTheElementsInside() throws Exception {
        XMLNode node = parse("<a xmlns=\"urn:one\"><b><c xmlns=\"urn:two\"/></b></a>");
        assertEquals("urn:one", node.getNamespace());
        assertEquals("urn:one", node.find("b").getNamespace());
        assertEquals("urn:two", node.find("b/c").getNamespace());
        // The namespace of an element is not the one of the element after it.
        XMLNode other = parse("<a xmlns:p=\"urn:one\"><p:b/><c/></a>");
        assertEquals("urn:one", other.find("b").getNamespace());
        assertEquals("", other.find("c").getNamespace());
    }

    @Test
    void readsUTF8AndUTF16WithTheirByteOrderMarks() throws Exception {
        String xml = "<a>€</a>";
        byte[] utf8 = xml.getBytes(StandardCharsets.UTF_8);
        byte[] withMark = new byte[utf8.length + 3];
        withMark[0] = (byte) 0xEF;
        withMark[1] = (byte) 0xBB;
        withMark[2] = (byte) 0xBF;
        System.arraycopy(utf8, 0, withMark, 3, utf8.length);
        assertEquals("€", XMLParser.parse(withMark).getText());
        assertEquals("€", XMLParser.parse(("﻿" + xml).getBytes(StandardCharsets.UTF_16BE)).getText());
        assertEquals("€", XMLParser.parse(("﻿" + xml).getBytes(StandardCharsets.UTF_16LE)).getText());
        assertEquals("€", XMLParser.parse(
                new ByteArrayInputStream(xml.getBytes(StandardCharsets.UTF_8))).getText());
    }

    @Test
    void readsTheNumbersOfXMLAndNoOtherDigits() throws Exception {
        assertEquals("A", parse("<a>&#65;</a>").getText());
        assertEquals("A", parse("<a>&#x41;</a>").getText());
        assertEquals("A", parse("<a>&#X41;</a>").getText());
        assertEquals("😀", parse("<a>&#128512;</a>").getText());
        // The digits of another script are not the digits of XML, and neither
        // is a sign or a number that no character has. A reader that takes
        // them reads a document the four ports would not agree on.
        assertTrue(message("<a>&#١٢;</a>").contains("is not a number"));
        assertTrue(message("<a>&#x４１;</a>").contains("is not a number"));
        assertTrue(message("<a>&#-1;</a>").contains("is not a number"));
        assertTrue(message("<a>&#+65;</a>").contains("is not a number"));
        assertTrue(message("<a>&#;</a>").contains("is not a number"));
        assertTrue(message("<a>&#x;</a>").contains("is not a number"));
        assertTrue(message("<a>&#99999999999;</a>").contains("is not a number"));
        assertTrue(message("<a>&#1114112;</a>").contains("not a character of XML"));
    }

    @Test
    void readsWhatFollowsAHalfOfACharacterThatHasNoOtherHalf() throws Exception {
        // UTF-16 of "<a>", a high half alone, and "</a>". The decoder of Java
        // would swallow the < after the half and refuse the document; the
        // other three ports read the element, and so does this one.
        char[] units = {'﻿', '<', 'a', '>', '\uD800', '<', '/', 'a', '>'};
        byte[] bytes = new byte[2 * units.length];
        for (int i = 0; i < units.length; i++) {
            bytes[2 * i] = (byte) (units[i] >> 8);
            bytes[2 * i + 1] = (byte) units[i];
        }
        assertEquals("�", XMLParser.parse(bytes).getText());
        // A low half alone, and a last byte without its pair.
        units[4] = '\uDC00';
        for (int i = 0; i < units.length; i++) {
            bytes[2 * i] = (byte) (units[i] >> 8);
            bytes[2 * i + 1] = (byte) units[i];
        }
        assertEquals("�", XMLParser.parse(bytes).getText());
        // A last byte without its pair is a replacement character too, which
        // here stands after the document and is text the document may not
        // have, so the reader refuses it rather than leave the byte out.
        byte[] odd = new byte[bytes.length + 1];
        System.arraycopy(bytes, 0, odd, 0, bytes.length);
        odd[bytes.length] = 'x';
        assertTrue(assertThrows(XMLException.class, () -> XMLParser.parse(odd))
                .getMessage().contains("more than the one element"));
        // The halves of one character are one character, in both orders of the
        // bytes, and the text that follows is read as it stands.
        assertEquals("😀!", XMLParser.parse(
                ("﻿<a>😀!</a>").getBytes(StandardCharsets.UTF_16BE)).getText());
        assertEquals("😀!", XMLParser.parse(
                ("﻿<a>😀!</a>").getBytes(StandardCharsets.UTF_16LE)).getText());
    }

    @Test
    void skipsADocumentTypeDeclarationAndDoesNotReadTheEntitiesThatAttackAReader() throws Exception {
        // The files of the drawing programs have a DOCTYPE, which the parse of
        // an SVG image skips; the entities that read files and URLs, and those
        // that grow a short document into gigabytes, are not read, and a
        // reference to one is an error.
        XMLNode svg = parseSkipping("<?xml version=\"1.0\"?>\n"
                + "<!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" "
                + "\"http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd\">\n"
                + "<svg xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M0 0\"/></svg>");
        assertEquals("svg", svg.getName());
        assertEquals(1, svg.getChildren().size());
        parseSkipping("<!DOCTYPE a [<!-- a ] and a > in a comment --><!ENTITY x \"]>\">"
                + "<!ATTLIST a b CDATA \"x>\">]><a/>");
        assertTrue(messageSkipping("<!DOCTYPE a [<!ENTITY x SYSTEM \"file:///etc/passwd\">]><a>&x;</a>")
                .startsWith("The entity &x; is not one of XML"));
        assertTrue(messageSkipping("<!DOCTYPE a [<!ENTITY a \"xx\"><!ENTITY b \"&a;&a;\">]><a>&b;</a>")
                .startsWith("The entity &b; has an & in it that is not read"));
        assertTrue(messageSkipping("<a>&x;</a>").startsWith("The entity &x; is not one of XML"));
        assertTrue(messageSkipping("<!DOCTYPE a [<!ENTITY x \"y\">").contains("does not end"));
        assertEquals("svg", XMLParser.parseSkippingDoctype(new java.io.ByteArrayInputStream(
                "<!DOCTYPE svg><svg/>".getBytes(StandardCharsets.UTF_8))).getName());
    }

    @Test
    void refusesADocumentTypeDeclarationAndWithItTheEntitiesThatAttackAReader() throws Exception {
        // An electronic invoice has no DOCTYPE, and parse refuses one, its
        // entities with it, as the parser of PDFjet Pro's invoices always did.
        assertTrue(message("<!DOCTYPE a [<!ENTITY x SYSTEM \"file:///etc/passwd\">]><a>&x;</a>")
                .startsWith("A document type declaration is not read"));
        assertTrue(message("<!DOCTYPE a [<!ENTITY a \"xx\"><!ENTITY b \"&a;&a;\">]><a>&b;</a>")
                .startsWith("A document type declaration is not read"));
        assertTrue(message("<!DOCTYPE svg><svg/>")
                .startsWith("A document type declaration is not read, as its entities are not"));
        assertTrue(assertThrows(XMLException.class, () -> XMLParser.parse(new java.io.ByteArrayInputStream(
                "<!DOCTYPE svg><svg/>".getBytes(StandardCharsets.UTF_8)))).getMessage()
                .startsWith("A document type declaration is not read"));
        assertTrue(message("<a>&x;</a>").startsWith("The entity &x; is not one of XML"));
    }

    @Test
    void refusesWhatIsNotTheXMLOfAnInvoice() throws Exception {
        assertTrue(message("<a><b></a>").contains("is closed by the tag of"));
        assertTrue(message("<a><b></b>").contains("does not end"));
        assertTrue(message("</a>").contains("closes no element"));
        assertTrue(message("<a/><b/>").contains("more than the one element"));
        assertTrue(message("text<a/>").startsWith("The document starts with text"));
        assertTrue(message("<a b/>").contains("has no value"));
        assertTrue(message("<a b=c/>").contains("not in quotes"));
        assertTrue(message("<a b=\"<\"/>").contains("holds a <"));
        assertTrue(message("<a><!-- x</a>").contains("The comment does not end"));
        assertTrue(message("<a><![CDATA[x</a>").contains("The character data does not end"));
        assertTrue(message("<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><a/>")
                .contains("is not read, only UTF-8 and UTF-16"));
        assertTrue(message("<a>&#xD800;</a>").contains("not a character of XML"));
        assertTrue(message("   ").startsWith("The document has no element"));
        // XML has no attributes without a space between them, which the
        // parser of the invoices read (found by the fuzz replay of SVG, 8
        // October 2026).
        assertTrue(message("<a b=\"1\"c=\"2\"/>").contains("are not separated by a space"));
        parse("<a\tb='1'\nc=\"2\" />");
    }

    @Test
    void readsElementsThatNestNoDeeperThanMaxDepth() throws Exception {
        StringBuilder deep = new StringBuilder();
        for (int i = 0; i < XMLParser.MAX_DEPTH; i++) {
            deep.append("<a>");
        }
        deep.append("x");
        for (int i = 0; i < XMLParser.MAX_DEPTH; i++) {
            deep.append("</a>");
        }
        assertEquals("x", deepestText(parse(deep.toString())));
        StringBuilder deeper = new StringBuilder("<a>");
        deeper.append(deep);
        deeper.append("</a>");
        assertTrue(message(deeper.toString()).contains("nest more than " + XMLParser.MAX_DEPTH));
    }

    private static String deepestText(XMLNode node) {
        XMLNode deepest = node;
        while (!deepest.getChildren().isEmpty()) {
            deepest = deepest.getChildren().get(0);
        }
        return deepest.getText();
    }

    // A document of eight times as many lines is read in about eight times the
    // time, not sixty-four. The two times are measured in the same run, the
    // shortest of three each, so that a slow or busy computer slows both. The
    // shorter invoice is 10000 lines and the limit 32: four times linear, 8,
    // and half of quadratic, 64. With 5000 and 20000 lines and a limit of 10,
    // CI's Swedish locale of .NET took 11.3 times as long, 22 ms against
    // 255 ms, a pause in the longer one (15 October 2026).
    @Test
    void readsALargeInvoiceQuickly() throws Exception {
        long small = parseTime(10000);
        long large = parseTime(80000);
        assertTrue(large <= 32 * small, "an invoice of 80000 lines was read in " + large / 1000000
                + " ms, and one of 10000 in " + small / 1000000 + " ms");
    }

    // Reads an invoice of the lines three times, checks what it read, and
    // returns the shortest of the times it took, in nanoseconds.
    @Test
    void readsAnUndeclaredPrefixAsNoNamespaceWhenItSkipsADoctype() throws Exception {
        // An SVG copied from a web page has xlink:href without xmlns:xlink, and
        // one of a drawing program can have sodipodi: elements without their
        // declaration; refused, they no longer drew as they did before the parser
        // (the review of 9 October 2026). An invoice is read as strictly as ever.
        String xml = "<svg xmlns=\"http://www.w3.org/2000/svg\"><use xlink:href=\"#a\"/><sodipodi:namedview/></svg>";
        assertTrue(message(xml).contains("is not declared"), message(xml));
        XMLNode svg = parseSkipping(xml);
        assertEquals("#a", svg.getChildren().get(0).getAttribute("xlink:href"));
        assertEquals("#a", svg.getChildren().get(0).getAttribute("href"));
        XMLNode view = svg.getChildren().get(1);
        assertEquals("namedview", view.getLocalName());
        assertEquals("", view.getNamespace());
    }

    @Test
    void aDeclarationIsNotAnAttributeOfItsPrefix() throws Exception {
        XMLNode node = parse("<a xmlns:id=\"urn:x\" b=\"1\"/>");
        assertNull(node.getAttribute("id"), "xmlns:id read as the attribute id");
        assertEquals("1", node.getAttribute("b"));
    }

    @Test
    void refusesAnAttributeWrittenTwiceAmongMany() throws Exception {
        // Past 16 attributes they are compared by a set, before by one another.
        StringBuilder b = new StringBuilder("<a");
        for (int i = 0; i < 20; i++) {
            b.append(" a").append(i).append("='1'");
        }
        for (String twice : new String[] {" a3='2'", " a18='2'"}) {
            String m = message(b + twice + "/>");
            assertTrue(m.contains("is written twice"), m);
        }
        assertEquals(20, parse(b + "/>").getAttributes().size());
    }

    @Test
    void readsAStylesheetInstructionFirstAndAQuoteInAnInstructionOfTheDoctype() throws Exception {
        // A processing instruction whose name starts with xml, first, was read as
        // the declaration, and its pseudo-attribute as an encoding; a quote in an
        // instruction of a skipped DOCTYPE as the start of a string (the review
        // of 9 October 2026).
        assertEquals("1", parse("<?xml-stylesheet type=\"text/xsl\" encoding=\"latin1\" href=\"a.xsl\"?><a b=\"1\"/>")
                .getAttribute("b"));
        assertEquals("1", parseSkipping("<!DOCTYPE svg [<?pi don't ?>]><svg b=\"1\"/>").getAttribute("b"));
        String m = message("<?xml version=\"1.0\" encoding=\"latin1\"?><a/>");
        assertTrue(m.contains("is not read"), m);
        m = message("<a xmlns:=\"urn:x\"/>");
        assertTrue(m.contains("empty prefix"), m);
    }

    // What is not XML is an error: a name that is not one of XML, a declaration
    // after a space, -- in a comment, ]]> in text and an attribute written twice
    // under two prefixes of one namespace were read (review of 12 October 2026,
    // R30, R31). Names of other scripts, a prefixed name and a processing
    // instruction whose name starts with xml are read as before.
    @Test
    void refusesWhatIsNotXML() throws Exception {
        String m = message(" <?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><r>\u00e9</r>");
        assertTrue(m.contains("The XML declaration is not at the start of the document"), m);
        m = message("<r/><?XML x?>");
        assertTrue(m.contains("The XML declaration is not at the start"), m);
        for (String xml : new String[] {"<a\"b/>", "<1/>", "<!x/>", "<a&b/>", "<:a/>", "<a:/>", "<a:b:c/>"}) {
            m = message(xml);
            assertTrue(m.contains("is not a name of XML"), xml + ": " + m);
        }
        m = messageSkipping("<r><!DOCTYPE x/></r>");
        assertTrue(m.contains("is not a name of XML"), m);
        m = message("<r a\"b=\"1\"/>");
        assertTrue(m.contains("is not a name of XML"), m);
        m = message("<r>a ]]> b</r>");
        assertTrue(m.contains("The text has ]]> in it"), m);
        m = message("<r><!-- a -- b --></r>");
        assertTrue(m.contains("A comment has -- in it"), m);
        m = message("<r><!-- a ---></r>");
        assertTrue(m.contains("A comment has -- in it"), m);
        m = message("<r xmlns:a=\"urn:x\" xmlns:b=\"urn:x\" a:c=\"1\" b:c=\"2\"/>");
        assertTrue(m.contains("The attributes a:c and b:c of r are the same attribute"), m);
        parse("<?xml-stylesheet href=\"a.xsl\"?><Gr\u00f6\u00dfe \u03b5\u03bb\u03bb\u03b7\u03bd\u03b9\u03ba\u03ac=\"1\""
                + " a:b=\"2\" xmlns:a=\"urn:a\">x ] y ]] z</Gr\u00f6\u00dfe>");
        parse("<r><!-- a - b --></r>");
    }

    private static long parseTime(int count) throws Exception {
        StringBuilder xml = new StringBuilder("<rsm:CrossIndustryInvoice xmlns:rsm=\"urn:one\" xmlns:ram=\"urn:two\">");
        for (int i = 0; i < count; i++) {
            xml.append("<ram:IncludedSupplyChainTradeLineItem><ram:SpecifiedTradeProduct><ram:Name>Item ")
                    .append(i).append("</ram:Name></ram:SpecifiedTradeProduct>")
                    .append("<ram:BilledQuantity unitCode=\"C62\">").append(i)
                    .append("</ram:BilledQuantity></ram:IncludedSupplyChainTradeLineItem>");
        }
        xml.append("</rsm:CrossIndustryInvoice>");
        long shortest = Long.MAX_VALUE;
        for (int run = 0; run < 3; run++) {
            long time0 = System.nanoTime();
            XMLNode invoice = parse(xml.toString());
            shortest = Math.min(shortest, System.nanoTime() - time0);
            List<XMLNode> lines = invoice.findAll("IncludedSupplyChainTradeLineItem");
            assertEquals(count, lines.size());
            assertEquals("Item " + (count - 1), lines.get(count - 1).getValue("SpecifiedTradeProduct/Name"));
        }
        return shortest;
    }

    private static String many(int count) {
        StringBuilder xml = new StringBuilder("<a>");
        for (int i = 1; i < count; i++) {
            xml.append("<b/>");
        }
        return xml.append("</a>").toString();
    }

    @Test
    void readsAMillionElementsAndNoMore() throws Exception {
        // A document of 20 MB of tiny elements took hundreds of megabytes (the
        // review of 9 October 2026).
        parse(many(XMLParser.MAX_ELEMENTS));
        String m = message(many(XMLParser.MAX_ELEMENTS + 1));
        assertTrue(m.contains("more than 1000000 elements"), m);
    }

    // The reserved prefixes are refused as Namespaces in XML refuses them: xml
    // stands for its namespace alone, and xmlns and its namespace are never
    // declared. Both <a xmlns:xml='u'/> and <a xmlns:xmlns='u'/> were read
    // (review of 12 October 2026, C9).
    @Test
    void refusesTheReservedPrefixesDeclared() throws Exception {
        for (String xml : new String[] {
            "<a xmlns:xml=\"u\"/>",
            "<a xmlns:xmlns=\"u\"/>",
            "<a xmlns:p=\"http://www.w3.org/XML/1998/namespace\"/>",
            "<a xmlns=\"http://www.w3.org/XML/1998/namespace\"/>",
            "<a xmlns:p=\"http://www.w3.org/2000/xmlns/\"/>",
            "<a xmlns=\"http://www.w3.org/2000/xmlns/\"/>"}) {
            String m = message(xml);
            assertTrue(m.contains("declares a reserved prefix or namespace"), xml + ": " + m);
        }
        parse("<a xmlns:xml=\"http://www.w3.org/XML/1998/namespace\" xml:lang=\"en\"/>");
    }

    @Test
    void aCommentEndsAfterItsStartAndAProcessingInstructionHasATarget() throws Exception {
        // <!--> and <!---> do not end the comment they start (the review of
        // 16 November 2026): what follows up to --> is in it.
        for (String xml : new String[] {"<a><!--><b/>--></a>", "<a><!---><b/>--></a>"}) {
            XMLNode node = parse(xml);
            assertEquals(0, node.getChildren().size(), xml);
            assertEquals("", node.getText(), xml);
        }
        for (String xml : new String[] {"<a><!--></a>", "<a><?><b/></a>", "<a><?><b/>?></a>", "<a><? pi?></a>"}) {
            message(xml);
        }
        parse("<a><!----><?pi?><?pi data?></a>");
    }

    @Test
    void readsTheEntitiesOfTextOfASkippedDoctype() throws Exception {
        XMLNode svg = parseSkipping("<!DOCTYPE svg [\n"
                + "\t<!ENTITY ns_svg \"http://www.w3.org/2000/svg\"><!-- <!ENTITY red \"blue\"> -->\n"
                + "\t<!ENTITY % red \"blue\"><!ENTITY red 'fill:&quot;#f&#48;0\"'><!ENTITY red \"second\">\n"
                + "]><svg xmlns=\"&ns_svg;\" style=\"&red;\">a &red; b</svg>");
        assertEquals("http://www.w3.org/2000/svg", svg.getNamespace());
        assertEquals("fill:\"#f00\"", svg.getAttribute("style"));
        assertEquals("a fill:\"#f00\" b", svg.getText());
        assertTrue(messageSkipping("<!DOCTYPE a [<!ENTITY x \"<b/>\">]><a>&x;</a>")
                .startsWith("The entity &x; has markup in it"));
        // The characters they add have a limit
        StringBuilder text = new StringBuilder("<!DOCTYPE a [<!ENTITY x \"");
        for (int i = 0; i < 100000; i++) {
            text.append('x');
        }
        text.append("\">]><a>");
        for (int i = 0; i < 11; i++) {
            text.append("&x;");
        }
        assertTrue(messageSkipping(text.append("</a>").toString())
                .startsWith("The entities of the document type declaration add too much"));
    }

    @Test
    void latinIsReadWhereTheDoctypeIsSkipped() throws Exception {
        assertEquals("caf\u00e9", XMLParser.parseSkippingDoctype(("\ufeff<?xml version='1.0' encoding='ISO-8859-1'?>"
                + "<a b='caf\u00e9'/>").getBytes("UTF-8")).getAttribute("b"));
        String document = "<?xml version='1.0' encoding='ISO-8859-1'?><!DOCTYPE svg>"
                + "<a b=\"caf\u00e9 \u0093\u0081\"/>";
        XMLNode node = XMLParser.parseSkippingDoctype(document.getBytes(StandardCharsets.ISO_8859_1));
        assertEquals("caf\u00e9 \u201c\u0081", node.getAttribute("b"));
        assertThrows(XMLException.class, () -> XMLParser.parse(
                "<?xml version='1.0' encoding='ISO-8859-1'?><a/>".getBytes(StandardCharsets.US_ASCII)));
        assertThrows(XMLException.class, () -> parseSkipping("<?xml version='1.0' encoding='KOI8-R'?><a/>"));
    }
}
