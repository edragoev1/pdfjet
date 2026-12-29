/*
 * SVGBlendTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static com.pdfjet.SVGGradientTest.count;
import static com.pdfjet.SVGGradientTest.gradientPDF;
import static com.pdfjet.SVGGradientTest.newSVG;
import static com.pdfjet.SVGMaskTest.maskPDF;
import static com.pdfjet.SVGPatternTest.picture;
import static com.pdfjet.SVGPatternTest.repeat;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.junit.jupiter.api.Test;

/**
 * The blend modes of the SVG images.
 */
class SVGBlendTest {
    // Writes what is drawn: a shape is s, a text t, a picture i, and a group what
    // is in it in parentheses, after ! when it is isolated, each after its blend
    // mode.
    private static String tree(List<SVGPath> paths) {
        StringBuilder tree = new StringBuilder();
        for (SVGPath path : paths) {
            if (path.blend != null) {
                tree.append(path.blend.name).append(':');
            }
            if (path.group != null) {
                tree.append(path.isolated ? "!(" : "(").append(tree(path.group)).append(')');
            } else if (path.text != null) {
                tree.append('t');
            } else {
                tree.append((path.picture != null) ? 'i' : 's');
            }
        }
        return tree.toString();
    }

    private static String svgOf(String content) {
        return "<svg width='100' height='100'>" + content + "</svg>";
    }

    @Test
    void anElementIsBlendedUpToTheOneThatIsolatesIt() throws Exception {
        String under = "<rect width='50' height='50' fill='#e08020'/>";
        String blended = "<rect x='20' width='50' height='50' fill='#3080c0' style='mix-blend-mode:multiply'/>";
        String defs = "<defs><clipPath id='c'><rect width='50' height='50'/></clipPath><mask id='m'>"
                + "<rect width='50' height='50' fill='#fff'/></mask><filter id='f'><feDropShadow/></filter>"
                + "<rect id='r' width='50' height='50' style='mix-blend-mode:multiply'/></defs>";
        String[][] tests = {
            {under, "s"},
            {under + blended, "!(sMultiply:s)"},
            {under + "<g>" + blended + "</g>", "!(sMultiply:s)"},
            {under + "<g transform='rotate(5)'>" + blended + "</g>", "!(sMultiply:s)"},
            {under + "<svg width='50' height='50'>" + blended + "</svg>", "!(sMultiply:s)"},
            {under + "<use href='#r'/>", "!(sMultiply:s)"},
            {under + "<g opacity='.5'>" + blended + "</g>", "s!(Multiply:s)"},
            {under + "<g clip-path='url(#c)'>" + blended + "</g>", "s!(Multiply:s)"},
            {under + "<g clip-path='url(#none)'>" + blended + "</g>", "s!(Multiply:s)"},
            {under + "<g mask='url(#m)'>" + blended + "</g>", "s!(Multiply:s)"},
            {under + "<g filter='url(#f)'>" + blended + "</g>", "s!(Multiply:s)"},
            {under + "<g filter='url(#f)' mask='url(#m)' opacity='.5'>" + blended + "</g>", "s!(!(Multiply:s))"},
            {under + "<g style='isolation:isolate'>" + blended + "</g>", "s!(Multiply:s)"},
            {under + "<g isolation='isolate'>" + blended + "</g>", "!(sMultiply:s)"},
            {under + "<g style='isolation:isolate'><circle r='9'/></g>", "ss"},
            {under + "<g style='mix-blend-mode:screen'>" + blended + "</g>", "!(sScreen:!(Multiply:s))"},
            {under + "<g style='mix-blend-mode:normal'>" + blended + "</g>", "!(sMultiply:s)"},
            {under + "<g style='isolation:isolate'><g opacity='.5' style='mix-blend-mode:screen'>" + blended
                + "</g></g>", "s!(Screen:!(Multiply:s))"},
            // Nothing drawn is not blended
            {under + "<g style='mix-blend-mode:multiply'/>", "s"},
            {under + "<rect width='9' height='9' fill='none' style='mix-blend-mode:multiply'/>", "s"},
            // A shape of a fill and a stroke, two shapes and a text are blended as one
            {under + "<rect width='9' height='9' stroke='red' style='mix-blend-mode:multiply'/>", "!(sMultiply:!(s))"},
            {under + "<g style='mix-blend-mode:darken'><circle r='9'/><circle r='8'/></g>", "!(sDarken:!(ss))"},
            {under + "<text y='9' style='mix-blend-mode:darken'>a</text>", "!(sDarken:!(t))"},
            {under + "<g opacity='.5' style='mix-blend-mode:darken'><circle r='9'/><circle r='8'/></g>",
                "!(sDarken:(ss))"},
            {under + picture("width='9' height='9' style='mix-blend-mode:hue'"), "!(sHue:i)"},
            // A property of CSS, no attribute, in any case, the last one that is one, and not inherited
            {under + "<circle r='9' mix-blend-mode='multiply'/>", "ss"},
            {under + "<circle r='9' style='mix-blend-mode:MULTIPLY'/>", "!(sMultiply:s)"},
            {under + "<circle r='9' style='mix-blend-mode:multiply;mix-blend-mode:plus-lighter'/>", "!(sMultiply:s)"},
            {under + "<circle r='9' style='mix-blend-mode:plus-lighter'/>", "ss"},
            {"<style>.a{mix-blend-mode:color-dodge}</style>" + under + "<circle r='9' class='a'/>", "!(sColorDodge:s)"},
            {under + "<g style='mix-blend-mode:screen'><circle r='9' style='mix-blend-mode:inherit'/></g>",
                "!(sScreen:!(Screen:s))"},
        };
        for (String[] test : tests) {
            List<SVGPath> paths = newSVG(svgOf(defs + test[0])).paths;
            assertEquals(test[1], tree(paths), test[0]);
            // The groups are copied for an image with a switch
            assertEquals(test[1], tree(SVGImage.chosen(paths)), test[0]);
        }
    }

    @Test
    void theModesAreThoseOfThePDF() throws Exception {
        Set<String> names = new HashSet<String>();
        for (Map.Entry<String, BlendMode> entry : SVGBlend.MODES.entrySet()) {
            if (entry.getValue() == null) {
                continue;
            }
            String name = entry.getKey();
            String mode = entry.getValue().name;
            names.add(mode);
            String[] result = maskPDF("<rect width='50' height='50' fill='red'/><circle r='30' "
                    + "style='mix-blend-mode:" + name + "'/>", Compliance.PDF_1_7);
            // The image is one isolated group, so nothing is blended with the page
            assertFalse(result[0].contains(" gs\n"), result[0]);
            assertEquals(1, count(result[1], "/BM /" + mode + " "), name);
            assertEquals(1, count(result[1], "/Group << /S /Transparency /CS /DeviceRGB /I true >>"), name);
            assertTrue(name.replace("-", "").equalsIgnoreCase(mode), name + " is " + mode);
        }
        assertEquals(15, names.size());
    }

    @Test
    void anImageWithoutBlendModesHasNoGroup() throws Exception {
        String pdf = maskPDF("<g style='isolation:isolate;mix-blend-mode:normal'><circle r='30'/></g>",
                Compliance.PDF_1_7)[1];
        assertFalse(pdf.contains("/Group") || pdf.contains("/BM"), pdf);
    }

    @Test
    void whatATileOrAMaskBlendsIsInAGroupOfItsOwn() throws Exception {
        String blended = "<rect width='9' height='9' fill='red'/><circle r='5' style='mix-blend-mode:screen'/>";
        SVGImage image = newSVG(svgOf("<pattern id='p' width='10' height='10' patternUnits='userSpaceOnUse'>"
                + blended + "</pattern><mask id='m'>" + blended + "</mask>"
                + "<rect width='50' height='50' fill='url(#p)'/><rect width='50' height='50' mask='url(#m)'/>"));
        assertEquals("s(s)", tree(image.paths));
        assertEquals("!(sScreen:s)", tree(image.paths.get(0).pattern.tile.paths));
        assertEquals("!(sScreen:s)", tree(image.paths.get(1).mask));
    }

    @Test
    void aMarkerIsNotBlendedButWhatIsInItIs() throws Exception {
        for (String[] test : new String[][] {
                {"<marker id='k' style='mix-blend-mode:screen'><circle r='5'/></marker>", "ss"},
                {"<marker id='k'><circle r='5' style='mix-blend-mode:screen'/></marker>", "!(sScreen:s)"}}) {
            assertEquals(test[1], tree(newSVG(svgOf(test[0]
                    + "<path d='M5 5L50 50' stroke='red' marker-end='url(#k)'/>")).paths), test[0]);
        }
    }

    private static void assertModes(String steps, BlendMode... modes) throws Exception {
        List<BlendMode> found = new ArrayList<BlendMode>();
        for (SVGFilterDraw.Part part : SVGFilterTest.parts("<filter id='f'" + SRGB + ">" + steps
                + "</filter>" + SHAPE)) {
            found.add(part.blend);
        }
        assertEquals(Arrays.asList(modes), found, steps);
    }

    private static final String SRGB = " color-interpolation-filters='sRGB'";
    private static final String SHAPE =
            "<rect x='20' y='20' width='60' height='60' fill='#3080c0' filter='url(#f)'/>";

    @Test
    void aStepOfAFilterBlendsItsLayers() throws Exception {
        String flood = "<feFlood flood-color='#e08020' result='a'/>";
        String multiply = "<feBlend in='SourceGraphic' in2='a' mode='multiply'/>";
        assertModes(flood + multiply, null, BlendMode.MULTIPLY);
        assertModes(flood + "<feBlend in='SourceGraphic' in2='a'/>", null, null);
        assertModes(flood + "<feBlend in='a' in2='SourceGraphic' mode='soft-light'/>", null, BlendMode.SOFT_LIGHT);
        // Nothing is under it
        assertModes("<feFlood flood-opacity='0' result='a'/><feBlend in='SourceGraphic' in2='a' mode='overlay'/>",
                (BlendMode) null);
        // In one color, whatever was blended
        assertModes(flood + multiply + "<feColorMatrix values='0 0 0 0 1 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0'/>",
                null, null);
        // With what the filter draws, not with what is under the element
        String pdf = SVGFilterTest.filterPDF("<filter id='f'" + SRGB + ">" + flood + multiply + "</filter>"
                + SHAPE, Compliance.PDF_1_7)[1];
        assertEquals(1, count(pdf, "/CS /DeviceRGB /I true >>"));
        assertEquals(1, count(pdf, "/BM /Multiply "));
    }

    @Test
    void aShadowUnderABlendedElementIsNotCutByIt() throws Exception {
        // The shadow shows through the element that is multiplied with it
        List<SVGFilterDraw.Part> parts = SVGFilterTest.parts("<filter id='f'" + SRGB + ">"
                + "<feFlood flood-color='red' result='a'/>"
                + "<feComposite in='a' in2='SourceAlpha' operator='out' result='b'/>"
                + "<feBlend in='SourceGraphic' in2='b' mode='multiply'/></filter>"
                + "<rect x='20' y='20' width='60' height='60' filter='url(#f)'/>");
        assertEquals(2, parts.size());
        assertEquals(SVGFilter.Plane.OUT, parts.get(0).cut);
        assertEquals(BlendMode.MULTIPLY, parts.get(1).blend);
    }

    @Test
    void pdfA1HasNoBlendModes() throws Exception {
        String pdf = maskPDF("<rect width='50' height='50' fill='red'/><circle r='30' style='mix-blend-mode:screen'/>"
                + "<g style='mix-blend-mode:hue'><circle r='9'/><circle r='8'/></g>", Compliance.PDF_A_1A)[1];
        assertFalse(pdf.contains("/BM") || pdf.contains("/Transparency"));
    }

    @Test
    void deepAndManyBlendModesAreReadInTime() throws Exception {
        String g = "<g style='mix-blend-mode:multiply;isolation:isolate' opacity='.9'>";
        String[] svgs = {
            svgOf(repeat(g, 40) + repeat("<path d='M0 0L9 9 9 0' style='mix-blend-mode:screen'/>", 20000)
                    + repeat("</g>", 40)),
            svgOf(repeat(g + "<path d='M0 0L9 9 9 0'/><path d='M0 0L9 9'/></g>", 20000)),
        };
        long took = TestSupport.shortestMillis(10000, () -> {
            for (String svg : svgs) {
                PDF pdf = TestSupport.newPDF();
                newSVG(svg).drawOn(new Page(pdf, Letter.PORTRAIT));
                pdf.complete();
            }
        });
        assertTrue(took < 10000, took + " ms");
    }

    @Test
    void drawsTheSeedOfTheFuzzTestOfBlendModes() throws Exception {
        // The seed of the Go port's fuzz test for blend modes: in each other, in a
        // mask, in a pattern and in a filter.
        String svg = "<svg width='50' height='50'><style>.m{mix-blend-mode:multiply}.i{isolation:isolate}</style>"
                + "<filter id='f'><feFlood flood-color='red' result='a'/><feBlend in='SourceGraphic' in2='a' "
                + "mode='screen'/></filter><pattern id='p' width='.5' height='.5'><circle r='9' class='m'/></pattern>"
                + "<mask id='k'><rect width='40' height='40' fill='#fff' class='m'/></mask>"
                + "<g class='m' filter='url(#f)' mask='url(#k)'><circle r='20' fill='url(#p)' class='m'/>"
                + "<g class='i' opacity='.5'><text y='20' class='m'>a</text></g></g></svg>";
        String pdf = gradientPDF(svg, Compliance.PDF_1_7)[1];
        assertTrue(pdf.contains("/BM /Multiply ") && pdf.contains("/BM /Screen "));
        assertFalse(gradientPDF(svg, Compliance.PDF_A_1B)[1].contains("/BM"));
    }
}
