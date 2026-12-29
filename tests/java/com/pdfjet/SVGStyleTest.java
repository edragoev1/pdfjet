/*
 * SVGStyleTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static com.pdfjet.SVGGradientTest.count;
import static com.pdfjet.SVGGradientTest.gradientPDF;
import static com.pdfjet.SVGGradientTest.newSVG;
import static com.pdfjet.SVGImageTest.draw;
import static com.pdfjet.SVGMaskTest.forms;
import static com.pdfjet.SVGMaskTest.maskPDF;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import org.junit.jupiter.api.Test;

/** The rules of the style sheets of the SVG images, and the opacity of groups. */
class SVGStyleTest {
    // Returns the fill of the rect of class b and id i, in a g of class a, in
    // an svg, after the style.
    private static String styledFill(String style) throws Exception {
        String content = draw("<svg width=\"10\" height=\"10\"><style>" + style + "</style><g class=\"a\"><g>"
                + "<rect id=\"i\" class=\"b c\" width=\"5\" height=\"5\" fill=\"blue\"/></g></g></svg>");
        int end = content.indexOf(" rg\n");
        return (end < 0) ? content : content.substring(0, end);
    }

    private static String repeat(String text, int count) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < count; i++) {
            sb.append(text);
        }
        return sb.toString();
    }

    @Test
    void selectorsOfNamesIdsAndClasses() throws Exception {
        for (String selector : new String[] {
                "rect", "*", "#i", ".b", "rect.b", "rect#i.c.b", "*.c", "g rect", ".a .b",
                ".a>g>.b", ".a > g > rect", "svg g>rect", "svg > .a rect", "g > g rect", "g g .b", "\n svg\t#i ",
                "circle, .b", ":is(.x, .y), rect", "/* a */rect", ".a > * > .b", ":root rect",
                "svg:root g > .b", "[id]", "rect[id=i][width='5'].b", "[class~=\"c\"]", "[class^=b]", "[class$=c]",
                "[class*=c]", "[id|=i]"}) {
            assertEquals("1 0 0", styledFill(selector + "{fill:red}"), selector);
        }
        for (String selector : new String[] {
                "circle", ".a", "#b", ".a > .b", "svg > rect", "g > g > g > rect", "rect g",
                ".b.a", "rect#x", "Rect", "", ">", "g >", "> rect", "g > > rect", "rect:hover", "rect::before", "[x]",
                "rect:root", ":root", "[id=j]", "[id", "[]", "[=i]", "[class=b]", "[class~='']", "[id='i]", "[id^='']",
                "g + rect", "g ~ rect", ".", "#", ":is(.a, .b, .c)", "rect.", "..b", "rect*", "svg > svg g rect"}) {
            assertEquals("0 0 1", styledFill(selector + "{fill:red}"), selector);
        }
    }

    @Test
    void theMostSpecificRuleWins() throws Exception {
        String red = "{fill:red}";
        String lime = "{fill:lime}";
        for (String[] pair : new String[][] {
                {"#i", ".b.c"}, {".b", "svg g g rect"}, {".b", "rect"}, {"rect.b", ".b"},
                {".a .b", ".b"}, {"g rect", "rect"}, {"rect", "*"}, {"#i.b", "#i"}}) {
            for (String style : new String[] {pair[0] + red + pair[1] + lime, pair[1] + lime + pair[0] + red}) {
                assertEquals("1 0 0", styledFill(style), style);
            }
        }
        // The last of two as specific as each other
        assertEquals("1 0 0", styledFill(".c" + lime + ".b" + red));
    }

    @Test
    void atRulesAreLeftOut() throws Exception {
        for (String style : new String[] {
                "@media (prefers-color-scheme: dark) { .b{fill:lime} rect{fill:lime} #i{fill:lime} } rect{fill:red}",
                "@import url(a.css); rect{fill:red}",
                "@charset 'utf-8';@namespace svg url(x);rect{fill:red}",
                "@font-face { font-family: a; src: url(b) } rect{fill:red}",
                "rect{fill:red} @media print { rect{fill:lime}",
                "rect{fill:red"}) {
            assertEquals("1 0 0", styledFill(style), style);
        }
    }

    @Test
    void aRuleIsForTheElementsBeforeItAndForStops() throws Exception {
        String content = draw("<svg width=\"10\" height=\"10\"><rect width=\"5\" height=\"5\"/>"
                + "<style>rect{fill:red}</style></svg>");
        assertTrue(content.startsWith("1 0 0 rg\n"), content);
        String pdf = gradientPDF("<svg width=\"10\" height=\"10\">"
                + "<style>.x{stop-color:red} #g > .y{stop-color:lime}</style><linearGradient id=\"g\">"
                + "<stop class=\"x\"/><stop offset=\"1\" class=\"y\" stop-color=\"blue\"/></linearGradient>"
                + "<rect width=\"5\" height=\"5\" fill=\"url(#g)\"/></svg>", Compliance.PDF_1_7)[1];
        assertTrue(pdf.contains("/C0 [ 1 0 0 ] /C1 [ 0 1 0 ]"), "the rules are not for the stops");
        // An element drawn again is in no element of the file: neither in those around
        // it nor in those around the use, as in a browser
        content = draw("<svg width=\"10\" height=\"10\"><style>.u rect{fill:red} .d rect{stroke:blue}</style>"
                + "<g class=\"d\"><rect id=\"r\" width=\"5\" height=\"5\"/></g>"
                + "<g class=\"u\"><use href=\"#r\"/></g></svg>");
        assertFalse(content.contains("1 0 0 rg"), content);
        assertEquals(1, count(content, "h\nB\n"), content);
    }

    @Test
    void aValueOfMoreThan4096BytesIsLeftOut() throws Exception {
        for (String[] test : new String[][] {
                {repeat("x", 4086), "1 0 0", "1 0 0"}, {repeat("x", 4087), "0 0 1", "0 0 0"},
                {repeat("\u00e9", 2043), "1 0 0", "1 0 0"}, {repeat("\u00e9", 2043) + "x", "0 0 1", "0 0 0"}}) {
            String value = "url(#" + test[0] + ") red";
            assertEquals(test[1], styledFill("rect{fill:" + value + "}"));
            for (String attribute : new String[] {"fill=\"" + value + "\"", "style=\"fill:" + value + "\""}) {
                String content = draw("<svg width=\"10\" height=\"10\"><rect width=\"5\" height=\"5\" "
                        + attribute + "/></svg>");
                assertEquals(test[2], content.substring(0, content.indexOf(" rg\n")));
            }
        }
    }

    @Test
    void longValuesAreReadInLittleTime() throws Exception {
        long start = System.nanoTime();
        for (String declaration : new String[] {"fill:" + repeat("a() ", 250000),
                "stroke-dasharray:" + repeat("1 ", 500000), "font:" + repeat("1 ", 500000)}) {
            newSVG("<svg><style>rect{" + declaration + "}</style>" + repeat("<rect/>", 20000) + "</svg>");
        }
        // Many that are not too long count as more declarations
        String svg = "<svg><style>" + repeat("rect{fill:" + repeat("a() ", 1000) + "}", 40) + "</style>"
                + repeat("<rect/>", 20000) + "</svg>";
        Exception e = assertThrows(Exception.class, () -> newSVG(svg));
        assertTrue(e.getMessage().contains("applies more than 5000000 declarations"), e.getMessage());
        assertTrue(System.nanoTime() - start < 10_000_000_000L, "it took too long");
    }

    @Test
    void theComparisonsAreLimited() {
        long start = System.nanoTime();
        String svg = "<svg><style>" + repeat("g g g g g g g g g g rect,", 3000) + "x{fill:red}</style>"
                + repeat("<g>", 40) + repeat("<rect/>", 3000) + repeat("</g>", 40) + "</svg>";
        Exception e = assertThrows(Exception.class, () -> newSVG(svg));
        assertTrue(e.getMessage().contains("compared with its elements more than 50000000 times"), e.getMessage());
        assertTrue(System.nanoTime() - start < 10_000_000_000L, "it took too long");
    }

    // A selector of many parts, of which the first is for no element, is left
    // at that one, not taken along the elements for each part after it.
    @Test
    void aSelectorIsLeftAtThePartThatIsForNoElement() throws Exception {
        long start = System.nanoTime();
        newSVG("<svg><style>.x " + repeat("g ", 200000) + "rect{fill:red}</style>" + repeat("<rect/>", 20000)
                + "</svg>");
        assertTrue(System.nanoTime() - start < 10_000_000_000L, "it took too long");
    }

    private static final String OVERLAP =
            "<rect width=\"50\" height=\"50\"/><rect x=\"25\" width=\"50\" height=\"50\" fill=\"red\"/>";

    @Test
    void theOpacityOfAGroupFadesItAsOne() throws Exception {
        String[] result = maskPDF("<g opacity=\"0.5\">" + OVERLAP + "</g>", Compliance.PDF_1_7);
        List<String> forms = forms(result[1]);
        assertEquals(1, forms.size());
        assertFalse(forms.get(0).contains(" gs\n"), forms.get(0));
        assertTrue(forms.get(0).contains("1 0 0 rg\n"), forms.get(0));
        assertEquals(1, count(result[0], " gs\n"), result[0]);
        assertEquals(1, count(result[0], " Do\n"), result[0]);
        assertFalse(result[0].contains(" rg\n"), result[0]);
        assertFalse(result[1].contains("/SMask"));
        assertTrue(result[1].contains("/ca 0.5"));
    }

    // With a language in the image, whose elements are chosen when it is drawn,
    // a group of an opacity has no mask either: an empty one hid it.
    @Test
    void theOpacityOfAGroupIsNoMaskInAnImageWithLanguages() throws Exception {
        String[] result = maskPDF("<g systemLanguage=\"en\" opacity=\"0.5\">" + OVERLAP + "</g>", Compliance.PDF_1_7);
        assertEquals(1, forms(result[1]).size());
        assertFalse(result[1].contains("/SMask"));
        assertTrue(result[1].contains("/ca 0.5"));
    }

    @Test
    void theOpacityOfOneShapeIsItsOwn() throws Exception {
        String[] result = maskPDF("<g opacity=\"0.5\"><g opacity=\"0.5\">"
                + "<rect width=\"50\" height=\"50\" stroke=\"red\"/><path d=\"M0 0\" fill=\"none\"/></g></g>",
                Compliance.PDF_1_7);
        assertEquals(0, forms(result[1]).size());
        assertTrue(result[1].contains("/ca 0.25"));
        assertEquals(1, count(result[0], " gs\n"), result[0]);
    }

    @Test
    void anOpacityAndAMaskAreOneGroup() throws Exception {
        String[] result = maskPDF("<mask id=\"m\"><rect width=\"60\" height=\"60\" fill=\"white\"/></mask>"
                + "<g opacity=\"0.5\"><g mask=\"url(#m)\" opacity=\"0.5\">" + OVERLAP + "</g></g>",
                Compliance.PDF_1_7);
        assertEquals(2, forms(result[1]).size());
        assertEquals(2, count(result[0], " gs\n"), result[0]);
        assertTrue(result[1].contains("/ca 0.25"));
    }

    @Test
    void theOpacityOfGroupsInGroupsAndOfNone() throws Exception {
        List<String> forms = forms(maskPDF("<g opacity=\"0.5\"><g opacity=\"0.8\">" + OVERLAP
                + "</g><circle r=\"9\"/></g>", Compliance.PDF_1_7)[1]);
        assertEquals(2, forms.size());
        assertEquals(1, count(forms.get(1), " Do\n"), forms.get(1));
        assertEquals(1, count(forms.get(1), " gs\n"), forms.get(1));
        for (String opacity : new String[] {"0", "0%"}) {
            assertEquals("", maskPDF("<g opacity=\"" + opacity + "\">" + OVERLAP + "</g>", Compliance.PDF_1_7)[0]);
        }
    }

    @Test
    void anOpacityFadesTheMarkersOfAPathWithIt() throws Exception {
        String pdf = maskPDF("<marker id=\"k\"><rect width=\"3\" height=\"3\" fill=\"red\"/></marker>"
                + "<path d=\"M10 10L50 50\" stroke=\"blue\" marker-end=\"url(#k)\" opacity=\"0.5\"/>",
                Compliance.PDF_1_7)[1];
        List<String> forms = forms(pdf);
        assertEquals(1, forms.size());
        assertTrue(forms.get(0).contains("1 0 0 rg\n"), forms.get(0));
        assertTrue(pdf.contains("/ca 0.5"));
    }

    @Test
    void theOpacityOfAGroupIsNotDrawnInPDFA1() throws Exception {
        String[] result = maskPDF("<g opacity=\"0.5\">" + OVERLAP + "</g>", Compliance.PDF_A_1B);
        assertEquals(0, forms(result[1]).size());
        assertFalse(result[0].contains(" gs\n"), result[0]);
        assertTrue(result[0].contains("1 0 0 rg\n"), result[0]);
    }

    @Test
    void theOpacityOfATextAndOfItsSpans() throws Exception {
        String pdf = maskPDF("<text y=\"20\" opacity=\"0.5\">a<tspan opacity=\"0.5\">b</tspan></text>",
                Compliance.PDF_A_3A_UA_1)[1];
        assertTrue(pdf.contains("/ca 0.5") && pdf.contains("/ca 0.25"));
        assertEquals(0, forms(pdf).size());
    }

    @Test
    void theVariablesOfCSSAreRead() throws Exception {
        for (String[] test : new String[][] {
                {":root{--a:red}.b{fill:var(--a)}", "1 0 0"},
                // The class wins, and is inherited
                {"svg{--a:lime}.a{--a:red}g{--a:blue}g>g{--b:0}.a>g{--a:red}.b{fill:var( --a )}", "1 0 0"},
                {".b{fill:var(--A, red);--a:lime}", "1 0 0"},       // In the case they are written
                {".b{fill:rgb(var(--a),0,0);--a:var(--b);--b:255}", "1 0 0"},
                {".b{fill:var(--x, rgb(255, 0, 0))}", "1 0 0"},
                {".b{fill:red}.c{fill:var(--x)}", "0 0 0"},         // Of none: as if not given
                {".b{fill:var(--a)}.a{--a:var(--b);--b:red}.b{--b:lime}", "1 0 0"},     // Where it is declared
                {".b{fill:red}#i{fill:var(--a);--a:var(--b);--b:var(--a)}", "0 0 0"},   // Of each other
                {".b{fill:red!important}#i{fill:lime}", "1 0 0"},
                {".b{FILL:Red ! IMPORTANT}", "1 0 0"}}) {
            assertEquals(test[1], styledFill(test[0]), test[0]);
        }
        // Variables that name each other many times do not take long
        StringBuilder style = new StringBuilder(".b{--a0:x");
        for (int i = 1; i < 12; i++) {
            style.append(";--a").append(i).append(':').append(repeat("var(--a" + (i - 1) + ",)", 300));
        }
        long start = System.nanoTime();
        assertThrows(Exception.class, () -> newSVG("<svg><style>" + style + ";fill:var(--a11)}</style>"
                + "<rect class='b'/></svg>"));
        assertTrue(System.nanoTime() - start < 4000000000L, "the variables took long");
    }

    @Test
    void theColorsOfStopsMayBeTheCurrentColorOrAVariable() throws Exception {
        for (String stop : new String[] {"stop-color='currentColor'", "style='stop-color:var(--a)'",
                "style='color:red;stop-color:currentcolor'"}) {
            String content = draw("<svg width='10' height='10' color='red' style='--a:red'><g><linearGradient id='g'>"
                    + "<stop " + stop + "/></linearGradient></g><rect width='5' height='5' fill='url(#g)'/></svg>");
            assertTrue(content.startsWith("1 0 0 rg\n"), stop + " draws " + content);
        }
    }

    @Test
    void lengthsHaveUnitsAndPercentages() throws Exception {
        for (String[] test : new String[][] {
                {"<rect x='10%' y='10%' width='50%' height='1in'/>", "<rect x='20' y='10' width='100' height='96'/>"},
                {"<g font-size='10'><rect x='1em' width='2ex' height='1rem'/></g>",
                    "<rect x='10' width='10' height='16'/>"},
                {"<circle cx='3pc' cy='9pt' r='25.4mm'/>", "<circle cx='48' cy='12' r='96'/>"},
                {"<ellipse cx='9' cy='9' rx='5'/>", "<circle cx='9' cy='9' r='5'/>"},
                {"<ellipse cx='9' cy='9' rx='-1' ry='5'/>", "<circle cx='9' cy='9' r='5'/>"},
                {"<path d='M0 0H9' stroke='red' style='stroke-width:3pt'/>",
                    "<path d='M0 0H9' stroke='red' stroke-width='4'/>"},
                {"<rect width='9' height='9' style='transform:translate(5px,10%)'/>",
                    "<rect x='5' y='10' width='9' height='9'/>"},
                {"<rect width='9' height='9' transform='rotate(90)' transform-origin='4.5 4.5'/>",
                    "<rect width='9' height='9' transform='rotate(90 4.5 4.5)'/>"},
                {"<rect width='9' height='9' style='transform:rotate(.25turn);transform-origin:right 50%'/>",
                    "<rect width='9' height='9' transform='rotate(90 200 50)'/>"},
                {"<rect width='9' height='9'><rect width='99' height='9'/></rect>", "<rect width='9' height='9'/>"}}) {
            String want = draw("<svg width='200' height='100'>" + test[1] + "</svg>");
            assertFalse(want.isEmpty(), test[1]);
            assertEquals(want, draw("<svg width='200' height='100'>" + test[0] + "</svg>"), test[0]);
        }
    }
}
