/*
 * SVGPixelsTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static com.pdfjet.SVGFilterTest.at;
import static com.pdfjet.SVGFilterTest.filterPDF;
import static com.pdfjet.SVGFilterTest.parts;
import static com.pdfjet.SVGGradientTest.newSVG;
import static com.pdfjet.SVGPatternTest.repeat;
import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.Arrays;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * The filters of the SVG images that are drawn as pixels.
 */
class SVGPixelsTest {
    private static final String RECT = "<rect x='50' y='50' width='60' height='40' filter='url(#f)'/>";
    // Steps that change nothing, and are drawn as pixels
    private static final String SAME = "<feConvolveMatrix kernelMatrix='0 0 0 0 1 0 0 0 0'/>";
    private static final String SRGB = " color-interpolation-filters='sRGB'";
    private static final String PIXELS = "<filter id='f'" + SRGB + ">" + SAME + "</filter>";

    // Returns the picture that the filter of the element draws, or fails when it
    // draws none.
    private static SVGPicture picture(String svg) throws Exception {
        List<SVGFilterDraw.Part> parts = parts(svg);
        assertEquals(1, parts.size(), svg);
        assertNotNull(parts.get(0).picture, svg);
        return parts.get(0).picture;
    }

    // want: the red, the green, the blue and the alpha, or none for a pixel that is
    // not drawn
    private static void assertPixel(String name, SVGPicture picture, double x, double y,
            int... want) throws Exception {
        int[] at = at(picture, x, y);
        int[] got = {at[1], at[2], at[3], at[0]};
        if (want.length == 0) {
            assertEquals(0, got[3], name);
            return;
        }
        for (int k = 0; k < 4; k++) {
            assertTrue(Math.abs(got[k] - want[k]) <= 3,
                    name + " at " + x + ", " + y + ": " + Arrays.toString(got) + ", not " + Arrays.toString(want));
        }
    }

    private static void assertStep(String steps, double x, double y, int... want) throws Exception {
        String svg = "<filter id='f'" + SRGB + ">" + steps + "</filter>"
                + "<rect x='50' y='50' width='60' height='40' fill='#ff8000' filter='url(#f)'/>";
        assertPixel(steps, picture(svg), x, y, want);
    }

    @Test
    void theStepsOfAFilter() throws Exception {
        // A flood in its subregion, given in the units of the filter
        String flood = "<feFlood flood-color='blue' x='60' y='60' width='10' height='10'/>";
        assertStep(flood, 65, 65, 0, 0, 255, 255);
        assertStep(flood, 75, 65);
        assertStep("<feFlood flood-color='blue' x='60' y='60' width='0' height='10'/><feMerge><feMergeNode/>"
                + "<feMergeNode in='SourceGraphic'/></feMerge>", 65, 65, 255, 128, 0, 255);
        // The tile repeats what is in the subregion of its input
        String tile = "<feFlood flood-color='blue' x='60' y='60' width='4' height='4'/>"
                + "<feOffset x='60' y='60' width='10' height='10'/><feTile/>";
        assertStep(tile, 82, 82, 0, 0, 255, 255);
        assertStep(tile, 87, 87);
        // The luminance of the color becomes the alpha
        assertStep("<feColorMatrix type='luminanceToAlpha'/>", 80, 70, 0, 0, 0, 146);
        String table = "<feComponentTransfer><feFuncA type='table' tableValues='1 0.5'/></feComponentTransfer>";
        assertStep(table, 80, 70, 255, 128, 0, 128);
        assertStep(table, 47, 70, 0, 0, 0, 255);
        // The light of a flat surface is that of its angle
        assertStep("<feDiffuseLighting lighting-color='white'><feDistantLight elevation='30'/></feDiffuseLighting>",
                80, 70, 128, 128, 128, 255);
        assertStep("<feSpecularLighting lighting-color='lime'><feDistantLight elevation='90'/></feSpecularLighting>",
                80, 70, 0, 255, 0, 255);
        String spot = "<feDiffuseLighting><feSpotLight x='80' y='70' z='50' pointsAtX='80' pointsAtY='70' "
                + "limitingConeAngle='10'/></feDiffuseLighting>";
        assertStep(spot, 80, 70, 255, 255, 255, 255);
        assertStep(spot, 100, 70, 0, 0, 0, 255);
        // The kernel moves the element by its one number
        assertStep("<feConvolveMatrix order='3' kernelMatrix='0 0 0 0 0 1 0 0 0'/>", 110.4, 70, 255, 128, 0, 255);
        assertStep("<feConvolveMatrix order='1' kernelMatrix='1' divisor='2' preserveAlpha='true'/>",
                80, 70, 128, 64, 0, 255);
        // A displacement by a color that is the same everywhere is an offset
        String displace = "<feFlood flood-color='red' result='a'/><feDisplacementMap in='SourceGraphic' in2='a' "
                + "scale='20' xChannelSelector='R' yChannelSelector='A'/>";
        assertStep(displace, 47, 47, 255, 128, 0, 255);
        assertStep(displace, 105, 85);
        assertStep("<feFlood flood-color='blue' result='a'/><feComposite in='SourceGraphic' in2='a' "
                + "operator='lighter'/>",
                80, 70, 255, 128, 255, 255);
    }

    @Test
    void aFilterInLinearRGB() throws Exception {
        SVGPicture picture = picture("<filter id='f'><feFlood flood-color='white' flood-opacity='.5'/>"
                + "<feBlend in2='SourceGraphic'/></filter>" + RECT);
        assertPixel("white over black", picture, 80, 70, 188, 188, 188, 255);
    }

    @Test
    void anFeImage() throws Exception {
        SVGPicture picture = picture("<defs><circle id='c' cx='10' cy='10' r='5' fill='red'/></defs><filter id='f'>"
                + "<feImage href='#c' x='60' y='60'/></filter>" + RECT);
        assertPixel("element", picture, 70, 70, 255, 0, 0, 255);
        assertPixel("beside", picture, 63, 63);
        // One that names the element that has the filter does not end in a circle
        filterPDF("<filter id='f'><feImage href='#r'/></filter><g id='r'>" + RECT + "</g>", Compliance.PDF_1_7);
    }

    private static SVGPicture noise(String attributes) throws Exception {
        return picture("<filter id='f' x='0' y='0' width='1' height='1' color-interpolation-filters='sRGB'>"
                + "<feTurbulence baseFrequency='.05' type='fractalNoise'" + attributes + "/></filter>" + RECT);
    }

    @Test
    void turbulence() throws Exception {
        SVGPicture picture = noise("");
        SVGPicture again = noise("");
        SVGPicture other = noise(" seed='4'");
        boolean same = true;
        for (double x = 52.0; x < 108.0; x += 7.0) {
            assertArrayEquals(at(picture, x, 63), at(again, x, 63), "not the same noise each time");
            same = same && Arrays.equals(at(picture, x, 63), at(other, x, 63));
        }
        assertFalse(same, "the seed changes nothing");
        // The points of the lattice are 0, which a fractalNoise takes to the middle
        assertPixel("lattice", picture, 60, 60, 128, 128, 128, 128);
    }

    @Test
    void turbulenceIsStitched() {
        assertEquals(0.03, SVGNoise.fitted(0.03, 100.0));
        assertEquals(0.03, SVGNoise.fitted(0.034, 100.0), 1e-12);
        assertEquals(0.01, SVGNoise.fitted(0.001, 100.0), 1e-12);
    }

    @Test
    void aPatternInAFilter() throws Exception {
        SVGPicture picture = picture("<pattern id='p' width='20' height='20' patternUnits='userSpaceOnUse'>"
                + "<rect width='10' height='20' fill='red'/></pattern><filter id='f'><feConvolveMatrix order='1' "
                + "kernelMatrix='1'/></filter><rect x='40' y='40' width='80' height='40' fill='url(#p)' "
                + "filter='url(#f)'/>");
        assertPixel("stripe", picture, 65, 60, 255, 0, 0, 255);
        assertPixel("between", picture, 75, 60);
    }

    @Test
    void filtersInAList() throws Exception {
        SVGPicture picture = picture("<filter id='a' x='0' y='0' width='1' height='1'><feFlood flood-color='red'/>"
                + "</filter><filter id='b' x='0' y='0' width='.5' height='1'><feOffset/></filter><rect x='50' y='50' "
                + "width='60' "
                + "height='40' filter='url(#a) url(#none) url(#b) opacity(.5)'/>");
        assertPixel("in both", picture, 60, 70, 255, 0, 0, 128);
        assertPixel("in one", picture, 100, 70);
        // A function that is an error undoes all of them
        String content = filterPDF("<rect x='50' y='50' width='60' height='40' fill='red' "
                + "filter='opacity(.5) none(1)'/>", Compliance.PDF_1_7)[0];
        assertTrue(content.contains("1 0 0 rg\n"), content);
        assertFalse(content.contains(" gs\n"), content);
    }

    @Test
    void oneThatDrawsNothingHidesTheElement() throws Exception {
        for (String filter : new String[] {
                "<filter id='f'/>", "<filter id='f' width='0'><feOffset/></filter>",
                "<filter id='f'><feOffset/><feTurbulence numOctaves='0'/></filter>",
                "<filter id='f'><feDiffuseLighting/></filter>",
                "<filter id='f'><feConvolveMatrix order='3' kernelMatrix='1 1 1 1 1 1 1 1'/></filter>"}) {
            String content = filterPDF(filter + RECT, Compliance.PDF_1_7)[0];
            assertFalse(content.contains(" rg\n") || content.contains(" Do\n"), filter + ": " + content);
        }
    }

    @Test
    void aFilterFillsARegionWithNothingInIt() throws Exception {
        for (String element : new String[] {"<g filter='url(#f)'/>",
                "<rect x='5' y='5' width='9' height='9' fill='none' filter='url(#f)'/>"}) {
            SVGPicture picture = picture("<filter id='f' filterUnits='userSpaceOnUse' x='20' y='20' width='30' "
                    + "height='30'><feFlood flood-color='lime'/></filter>" + element);
            assertPixel(element, picture, 30, 30, 0, 255, 0, 255);
        }
    }

    @Test
    void whatIsSharpIsDrawnInPDFA1() throws Exception {
        for (String[] test : new String[][] {
                {"<feOffset dx='10'/>", "1 0 0 rg\n"},
                {"<feOffset dx='10' in='SourceAlpha'/>", "0 0 0 rg\n"},
                {"<feGaussianBlur stdDeviation='3'/>", "1 0 0 rg\n"},
                {"<feTurbulence baseFrequency='.1'/>", "1 0 0 rg\n"},
                {"<feDropShadow stdDeviation='3' dx='9'/>", "1 0 0 rg\n"}}) {
            String content = filterPDF("<filter id='f'>" + test[0] + "</filter><rect x='50' y='50' width='60' "
                    + "height='40' "
                    + "fill='red' filter='url(#f)'/>", Compliance.PDF_A_1B)[0];
            assertTrue(content.contains(test[1]), test[0] + ": " + content);
            assertFalse(content.contains(" Do\n"), test[0] + ": " + content);
        }
    }

    @Test
    void whatIsInAFilterIsDrawn() throws Exception {
        String name = "a blend mode";
        SVGPicture picture = picture(PIXELS + "<g filter='url(#f)'><rect x='50' y='50' width='60' height='40' "
                + "fill='red'/>"
                + "<rect x='50' y='50' width='30' height='40' fill='blue' style='mix-blend-mode:screen'/></g>");
        assertPixel(name, picture, 60, 70, 255, 0, 255, 255);
        assertPixel(name, picture, 100, 70, 255, 0, 0, 255);
        name = "an uneven pen";
        picture = picture(PIXELS + "<g filter='url(#f)'><path transform='scale(4 1)' d='M10 80H30V20' fill='none' "
                + "stroke='red' stroke-width='4'/></g>");
        assertPixel(name, picture, 113, 60, 255, 0, 0, 255);
        assertPixel(name, picture, 127, 60, 255, 0, 0, 255);
        assertPixel(name, picture, 60, 81, 255, 0, 0, 255);
        assertPixel(name, picture, 60, 84);
        name = "two stops at the start";
        picture = picture(PIXELS + "<linearGradient id='g' x1='.5'><stop stop-color='blue'/><stop stop-color='red'/>"
                + "<stop offset='1' stop-color='red'/></linearGradient><rect x='50' y='50' width='60' height='40' "
                + "fill='url(#g)' filter='url(#f)'/>");
        assertPixel(name, picture, 60, 70, 0, 0, 255, 255);
        assertPixel(name, picture, 100, 70, 255, 0, 0, 255);
        name = "a dash of no length";
        picture = picture(PIXELS + "<path d='M60 70H140V71' fill='none' stroke='red' stroke-width='10' "
                + "stroke-linecap='round' stroke-dasharray='0 20' filter='url(#f)'/>");
        assertPixel(name, picture, 60, 70, 255, 0, 0, 255);
        assertPixel(name, picture, 70, 70);
        assertPixel(name, picture, 80, 70, 255, 0, 0, 255);
        name = "a large cell of a pattern";
        picture = picture(PIXELS + "<pattern id='p' width='9000' height='9000' patternUnits='userSpaceOnUse'>"
                + "<rect x='60' y='60' width='1' height='20' fill='red'/></pattern><rect x='50' y='50' width='60' "
                + "height='40' "
                + "fill='url(#p)' filter='url(#f)'/>");
        assertPixel(name, picture, 60.5, 70, 255, 0, 0, 255);
        assertPixel(name, picture, 61.5, 70);
        assertPixel(name, picture, 59.5, 70);
        name = "dashes too short to be seen, in many subpaths";
        picture = picture(PIXELS + "<path d='" + repeat("M20 20H180", 100) + "M50 70H150' fill='none' stroke='red' "
                + "stroke-width='10' stroke-dasharray='.01' filter='url(#f)'/>");
        assertPixel(name, picture, 100.01, 70, 255, 0, 0, 255);
        // A filter in a filter that draws outside its shapes
        parts(PIXELS + "<filter id='i' x='-1' y='-1' width='3' height='3'" + SRGB + "><feOffset dx='50'/></filter>"
                + "<g filter='url(#f)'><g filter='url(#f)'><rect x='50' y='50' width='40' height='40' fill='red' "
                + "filter='url(#i)'/></g></g>");
        name = "a filter in a turned group";
        picture = picture("<filter id='f' x='-3' y='-3' width='7' height='7'" + SRGB + ">" + SAME + "</filter>"
                + "<filter id='i' x='-1' y='-1' width='3' height='3'" + SRGB + "><feMorphology operator='dilate' "
                + "radius='20 0'/></filter><g filter='url(#f)'><rect x='90' y='-100' width='20' height='20' "
                + "fill='red' "
                + "transform='rotate(90)' filter='url(#i)'/></g>");
        assertPixel(name, picture, 90, 75, 255, 0, 0, 255);
        assertPixel(name, picture, 90, 125, 255, 0, 0, 255);
        assertPixel(name, picture, 75, 100);
    }

    @Test
    void theInputsAndTheBoxesOfTheStepsOfAFilter() throws Exception {
        String filter = "<filter id='f'" + SRGB + ">";
        SVGPicture picture = picture(filter + "<feFlood flood-color='lime' result='g'/><feMerge>"
                + repeat("<feMergeNode in='SourceGraphic'/>", 18) + "<feMergeNode in='g'/></feMerge></filter>"
                + RECT);
        assertPixel("more than 16 inputs", picture, 70, 70, 0, 255, 0, 255);
        picture = picture(filter + "<feFlood flood-color='lime'/><feOffset dx='0' in='BackgroundImage'/>" + SAME
                + "</filter>" + RECT);
        assertPixel("BackgroundImage after a step", picture, 70, 70, 0, 255, 0, 255);
        String name = "the box of a step without a width";
        picture = picture(filter + "<feFlood x='60' y='60' width='20' height='10' flood-color='lime'/>"
                + "<feOffset dx='0' x='65'/></filter>" + RECT);
        assertPixel(name, picture, 70, 65, 0, 255, 0, 255);
        assertPixel(name, picture, 62, 65);
        assertPixel(name, picture, 70, 75);
        name = "an SVG file";
        picture = picture("<filter id='f' primitiveUnits='userSpaceOnUse' x='0' y='0' width='1' height='1'" + SRGB
                + "><feImage preserveAspectRatio='none' href="
                + "\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='10' height='10'%3E"
                + "%3Crect width='5' height='10' fill='lime'/%3E%3C/svg%3E\"/></filter>" + RECT);
        assertPixel(name, picture, 60, 70, 0, 255, 0, 255);
        assertPixel(name, picture, 100, 70);
        name = "the parts of a region outside it";
        picture = picture("<filter id='f' filterUnits='userSpaceOnUse' x='70' y='60' width='40' height='20'" + SRGB
                + "><feGaussianBlur stdDeviation='4'/>" + SAME + "</filter><rect x='40' y='30' width='100' "
                + "height='80' "
                + "fill='green' filter='url(#f)'/>");
        assertPixel(name, picture, 71, 61, 0, 128, 0, 255);
        assertPixel(name, picture, 109, 79, 0, 128, 0, 255);
        name = "the units of the bounding box";
        picture = picture("<filter id='f' x='0' y='0' width='1' height='1' primitiveUnits='objectBoundingBox'" + SRGB
                + "><feFlood flood-color='lime' x='0' y='0' width='.5' height='1'/></filter>" + RECT);
        assertPixel(name, picture, 60, 70, 0, 255, 0, 255);
        assertPixel(name, picture, 100, 70);
    }

    @Test
    void layersAreMixedAsOne() throws Exception {
        picture("<filter id='f'" + SRGB + "><feMerge><feMergeNode in='SourceGraphic'/><feMergeNode "
                + "in='SourceGraphic'/>"
                + "</feMerge><feGaussianBlur stdDeviation='5'/></filter>" + RECT);
        // A see-through element over its shadow
        String shadow = "<filter id='f'><feDropShadow stdDeviation='0'/></filter>";
        picture(shadow + "<rect x='50' y='50' width='60' height='40' fill-opacity='.5' filter='url(#f)'/>");
        List<SVGFilterDraw.Part> parts = parts(shadow + RECT);
        assertEquals(2, parts.size());
        assertNull(parts.get(0).picture);
    }

    @Test
    void filtersThatAreTooMuchEnd() throws Exception {
        StringBuilder clips = new StringBuilder();
        StringBuilder open = new StringBuilder();
        for (int i = 0; i < 15; i++) {
            clips.append("<clipPath id='c").append(i).append("'><path d='M0 0h200v").append(140
                    + i).append("H0z'/></clipPath>");
            open.append("<g clip-path='url(#c").append(i).append(")'>");
        }
        String gamma = "<feComponentTransfer><feFuncR type='gamma' exponent='2.1'/></feComponentTransfer>";
        for (String svg : new String[] {
                "<filter id='o'>" + SAME + "</filter><filter id='i'>" + SAME + "</filter>" + clips
                + "<g filter='url(#o)'>"
                        + open + repeat("<rect width='200' height='150' filter='url(#i)'/>", 60) + repeat("</g>", 16),
                "<filter id='f'>" + repeat(gamma, 60) + "</filter>"
                        + repeat("<rect width='9' height='9' filter='url(#f)'/>", 100),
                // Numbers that are none
                "<filter id='f'><feConvolveMatrix kernelMatrix='1 1 1 1 1 1 1 1 1' divisor='1e-310'/></filter>"
                        + "<filter id='g'><feSpecularLighting "
                        + "specularExponent='-1e6'><feDistantLight/></feSpecularLighting>"
                        + "</filter><filter id='h'><feTurbulence baseFrequency='1e6' numOctaves='9'/></filter>"
                        + "<rect width='9' height='9' filter='url(#f)'/><rect width='9' height='9' filter='url(#g)'/>"
                        + "<rect width='9' height='9' filter='url(#h)'/>"}) {
            SVGImage image = newSVG("<svg width='200' height='150'>" + svg + "</svg>");
            PDF pdf = TestSupport.newPDF();
            long start = System.nanoTime();
            try {
                image.drawOn(new Page(pdf, Letter.PORTRAIT));
                pdf.complete();
            } catch (IllegalStateException e) {
                assertTrue(e.getMessage().contains("too many to draw"), e.toString());
            }
            assertTrue(System.nanoTime() - start < 20000000000L, svg.substring(0, 60));
        }
    }
}   // End of SVGPixelsTest.java
