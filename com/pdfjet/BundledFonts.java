/*
 * BundledFonts.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.io.InputStream;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * The fonts PDFjet carries in itself, in resources/fonts, each family in a
 * folder of its name, with its license: IBM Plex Sans and Serif, from Thin
 * to Bold, and Cascadia Mono, from Light to Bold, as .otf, upright
 * and italic, and Arimo, Tinos and Cousine, Regular and Bold, upright and
 * italic, as wide as Helvetica, Times and Courier, for every European
 * language, in Latin, Greek and Cyrillic, and PDFjetSymbols, the characters of
 * Symbol and ZapfDingbats; and, in
 * resources/fonts/world, IBM Plex Sans Arabic, Hebrew and Thai, Thin to Bold,
 * IBM Plex Sans JP, KR, SC and TC, Regular, SemiBold and Bold, and Noto Sans
 * of the scripts TextBlock shapes, Regular and Bold, as .otf.
 * All are under the SIL Open Font License 1.1. A path to one of them, such as
 * fonts/IBMPlexSans/IBMPlexSans-Regular.otf, the constants of
 * com.pdfjet.fonts, is read from the folder resources/fonts when there is no
 * such file, or else from the classpath, and the text of an SVG image is
 * drawn in them unless a font is set. The jar of Maven Central,
 * com.pdfjet:pdfjet, carries the European fonts; the others are in the jar
 * com.pdfjet:pdfjet-fonts-world, at com/pdfjet/fonts/world, found on the
 * classpath when a program has it. The PDFjet.jar of the releases on GitHub
 * carries none, and is small, its package having them in resources/fonts.
 */
final class BundledFonts {
    private BundledFonts() {
    }

    // Where the fonts are: the folder resources/fonts of the working
    // directory, as in the repository and the packages of the releases on
    // GitHub, whose PDFjet.jar is small; or else the classpath, as with the
    // jar of Maven Central, which carries the European fonts, and the jar
    // com.pdfjet:pdfjet-fonts-world, which carries the others.
    static final String FOLDER = "resources/fonts/";
    private static final String RESOURCES = "com/pdfjet/fonts/";

    // The families of the fonts of resources/fonts/world and the jar
    // com.pdfjet:pdfjet-fonts-world, apart from the European ones, as they
    // are about 54 MB, and the styles of the faces of each that PDFjet
    // carries, all .otf.
    private static final Map<String, List<String>> WORLD_FACES = worldFaces();

    private static Map<String, List<String>> worldFaces() {
        Map<String, List<String>> faces = new HashMap<String, List<String>>();
        for (String family : new String[] {"IBMPlexSansJP", "IBMPlexSansKR", "IBMPlexSansSC", "IBMPlexSansTC"}) {
            List<String> files = new ArrayList<String>();
            for (String style : new String[] {"Regular", "SemiBold", "Bold"}) {
                files.add(family + "-" + style + ".otf");
            }
            faces.put(family, files);
        }
        for (String family : new String[] {"IBMPlexSansArabic", "IBMPlexSansHebrew", "IBMPlexSansThai"}) {
            List<String> files = new ArrayList<String>();
            for (String style : new String[] {"Thin", "Light", "Text", "Regular", "Medium", "SemiBold", "Bold"}) {
                files.add(family + "-" + style + ".otf");
            }
            faces.put(family, files);
        }
        // Noto Sans of the scripts TextBlock shapes, Regular and Bold
        for (String family : new String[] {
                "NotoSansBengali", "NotoSansDevanagari", "NotoSansGujarati", "NotoSansGurmukhi", "NotoSansKannada",
                        "NotoSansKhmer", "NotoSansLao", "NotoSansMalayalam", "NotoSansMyanmar", "NotoSansOriya",
                        "NotoSansSinhala", "NotoSansTamil", "NotoSansTelugu"}) {
            List<String> files = new ArrayList<String>();
            for (String style : new String[] {"Regular", "Bold"}) {
                files.add(family + "-" + style + ".otf");
            }
            faces.put(family, files);
        }
        return faces;
    }

    // The version of com.pdfjet:pdfjet-fonts-world to add, the release its
    // fonts last changed in: it is published again only then, not with every
    // release of PDFjet (maven/pdfjet-fonts-world.version, which
    // util/check-version.sh holds this to).
    static final String WORLD_VERSION = "9.2.7";

    // What the fonts of the jar com.pdfjet:pdfjet-fonts-world are for.
    static final String WORLD_SCRIPTS =
            "with PDFjet's fonts for Chinese, Japanese, Korean, Arabic, Hebrew, Thai, the Indic scripts, Sinhala, Khmer, Lao and Myanmar";

    // Returns the name of a font under resources/fonts, Family/File, of a
    // path to it, such as fonts/IBMPlexSans/IBMPlexSans-Regular.otf: its
    // last two parts.
    static String nameOf(String fontPath) {
        String path = fontPath.replace('\\', '/');
        int file = path.lastIndexOf('/');
        if (file <= 0) {
            return null;
        }
        int family = path.lastIndexOf('/', file - 1);
        return path.substring(family + 1);
    }

    // Returns the family of a name, Family/File, if it is one of the families
    // of resources/fonts/world, or null.
    private static String worldFamilyOf(String name) {
        int slash = name.indexOf('/');
        String family = (slash < 0) ? name : name.substring(0, slash);
        return WORLD_FACES.containsKey(family) ? family : null;
    }

    // Returns the name of a family as people write it, such as IBM Plex Sans
    // Arabic of IBMPlexSansArabic.
    static String familyName(String family) {
        return family.replaceFirst("^IBMPlex", "IBM Plex ").replaceFirst("^Noto", "Noto ").replaceFirst("Sans",
                "Sans ");
    }

    // Returns the path of a font under resources/fonts, and under
    // com/pdfjet/fonts in the jars, by its name, Family/File: the name, or
    // world/ and the name for a font of resources/fonts/world, such as
    // world/IBMPlexSansJP/IBMPlexSansJP-Regular.otf.
    static String folderPathOf(String name) {
        return (worldFamilyOf(name) != null) ? "world/" + name : name;
    }

    // Opens the font of the path that PDFjet carries, or returns null: from
    // the folder resources/fonts, or else from the classpath.
    static InputStream open(String fontPath) {
        return open(fontPath, FOLDER, BundledFonts.class.getClassLoader());
    }

    // Opens the font of the path that PDFjet carries, or returns null: from
    // the folder, or else from the jar of the library, or else, for a font of
    // resources/fonts/world, from the classpath of the loader, which has the
    // jar com.pdfjet:pdfjet-fonts-world when the program does, or else from
    // that of the thread's context class loader: PDFjet in a server's shared
    // lib does not see the jar in the WEB-INF/lib of the application.
    static InputStream open(String fontPath, String folder, ClassLoader loader) {
        String name = nameOf(fontPath);
        if (name == null || name.indexOf("..") >= 0) {
            return null;
        }
        return openName(name, folder, loader);
    }

    // Opens the font of the name, Family/File, as open does, or returns null.
    private static InputStream openName(String name, String folder, ClassLoader loader) {
        String path = folderPathOf(name);
        java.io.File file = new java.io.File(folder + path);
        if (file.isFile()) {
            try {
                return new java.io.FileInputStream(file);
            } catch (java.io.FileNotFoundException e) {
                // Read from the jar then
            }
        }
        // The resources of a jar of a named module are read through the
        // class loader, as they are not in the module of PDFjet.
        InputStream stream = BundledFonts.class.getResourceAsStream("/" + RESOURCES + path);
        if (stream == null && loader != null) {
            stream = loader.getResourceAsStream(RESOURCES + path);
        }
        ClassLoader context = Thread.currentThread().getContextClassLoader();
        if (stream == null && context != null && context != loader) {
            stream = context.getResourceAsStream(RESOURCES + path);
        }
        return stream;
    }

    // Returns what to write for a .ttf of a font that PDFjet carries as .otf,
    // such as fonts/CascadiaMono/CascadiaMono-Regular.ttf, which is not a
    // file: the .otf path, or its constant; null for any other path. PDFjet
    // never reads one file for another: the path names the file it reads.
    static String otfInstead(String fontPath) {
        String name = nameOf(fontPath);
        if (name == null || !name.endsWith(".ttf")) {
            return null;
        }
        String otf = name.substring(0, name.length() - ".ttf".length()) + ".otf";
        if (!isCarried(otf)) {
            return null;
        }
        String family = otf.substring(0, otf.indexOf('/'));
        String style = otf.substring(family.length() + 1 + family.length() + 1, otf.length() - ".otf".length());
        return "No bundled font " + fontPath + "; PDFjet carries it as fonts/" + otf
                + " (or use the constant " + family + "." + style + ").";
    }

    // Tells if PDFjet carries the font of the name, Family/File, such as
    // IBMPlexSans/IBMPlexSans-Regular.otf, whether or not it is installed.
    static boolean isCarried(String name) {
        int slash = name.indexOf('/');
        if (slash < 0) {
            return false;
        }
        String family = name.substring(0, slash);
        String file = name.substring(slash + 1);
        List<String> faces = WORLD_FACES.get(family);
        if (faces != null) {
            return faces.contains(file);
        }
        for (int f = 0; f < FAMILIES.length; f++) {
            if (FAMILIES[f].equals(family)) {
                for (String style : STYLES[f]) {
                    String italic = style.equals("Regular") ? "Italic" : style + "Italic";
                    if (file.equals(family + "-" + style + ".otf") || file.equals(family + "-" + italic + ".otf")) {
                        return true;
                    }
                }
            }
        }
        return false;
    }

    // Returns what to do when the font of the path is one of the fonts of
    // resources/fonts/world that PDFjet carries, which is in neither that
    // folder nor the classpath, or null for any other font: add the jar
    // com.pdfjet:pdfjet-fonts-world.
    static String worldMissing(String fontPath) {
        String name = nameOf(fontPath);
        if (name == null) {
            return null;
        }
        String family = worldFamilyOf(name);
        if (family == null) {
            return null;
        }
        String file = name.substring(family.length() + 1);
        List<String> faces = WORLD_FACES.get(family);
        if (!faces.contains(file)) {
            return null;
        }
        return fontPath + " is not a file, nor in resources/fonts/world. "
                + familyName(family) + " is in the package com.pdfjet:pdfjet-fonts-world, " + WORLD_SCRIPTS + ". "
                + "Add it next to com.pdfjet:pdfjet: "
                + "<dependency><groupId>com.pdfjet</groupId><artifactId>pdfjet-fonts-world</artifactId>"
                + "<version>" + WORLD_VERSION + "</version></dependency> "
                + "(Gradle: implementation(\"com.pdfjet:pdfjet-fonts-world:" + WORLD_VERSION + "\"))";
    }

    static final int SANS = 0;
    static final int SERIF = 1;
    static final int MONO = 2;
    static final int ARIMO = 3;     // For Helvetica and Arial, as wide
    static final int TINOS = 4;     // For Times and Times New Roman
    static final int COUSINE = 5;   // For Courier and Courier New
    private static final String[] FAMILIES = {
        "IBMPlexSans", "IBMPlexSerif", "CascadiaMono", "Arimo", "Tinos", "Cousine"
    };
    // The CSS weights the faces of each family stand for, and their styles.
    // Cascadia Mono's strokes are heavier than IBM Plex Sans's at the same
    // weight: its SemiLight is as thick as Plex Sans Regular, so it stands
    // for 400, and its Regular for 500, as in PDFjet Forms (the owner, 29
    // October 2026); its SemiBold and Bold match Plex Sans's as they are.
    private static final int[][] WEIGHTS = {
        {100, 300, 400, 450, 500, 600, 700},
        {100, 300, 400, 450, 500, 600, 700},
        {300, 400, 500, 600, 700},
        {400, 700},
        {400, 700},
        {400, 700},
    };
    private static final String[][] STYLES = {
        {"Thin", "Light", "Regular", "Text", "Medium", "SemiBold", "Bold"},
        {"Thin", "Light", "Regular", "Text", "Medium", "SemiBold", "Bold"},
        {"Light", "SemiLight", "Regular", "SemiBold", "Bold"},
        {"Regular", "Bold"},
        {"Regular", "Bold"},
        {"Regular", "Bold"},
    };

    // Returns the name of a face of an SVG family, Family/File: the weight
    // CSS matches to the one asked for among those the family has, and
    // italic or upright.
    static String fileName(int family, int weight, boolean italic) {
        int w = match(WEIGHTS[family], weight);
        String style = "Regular";
        for (int i = 0; i < WEIGHTS[family].length; i++) {
            if (WEIGHTS[family][i] == w) {
                style = STYLES[family][i];
            }
        }
        if (italic) {
            style = style.equals("Regular") ? "Italic" : style + "Italic";
        }
        return FAMILIES[family] + "/" + FAMILIES[family] + "-" + style + ".otf";
    }

    // Returns the weight CSS matches to the one asked for, of the weights a
    // family has in order (CSS Fonts 4, 5.2): that weight; from 400 to 500,
    // the weights up to 500, then the lighter ones, then the heavier ones;
    // below 400, the lighter ones, then the heavier ones; above 500, the
    // heavier ones, then the lighter ones; each nearest first.
    static int match(int[] weights, int weight) {
        int lighter = -1;     // The nearest lighter weight
        int heavier = -1;     // The nearest heavier weight
        int upTo500 = -1;     // The nearest heavier weight up to 500
        for (int w : weights) {
            if (w == weight) {
                return w;
            } else if (w < weight) {
                lighter = w;
            } else if (heavier < 0) {
                heavier = w;
            }
            if (w > weight && w <= 500 && upTo500 < 0) {
                upTo500 = w;
            }
        }
        if (weight >= 400 && weight <= 500 && upTo500 >= 0) {
            return upTo500;
        }
        if (weight <= 500) {
            return (lighter >= 0) ? lighter : heavier;
        }
        return (heavier >= 0) ? heavier : lighter;
    }

    // Returns the face for the document, read once for it, or null when the
    // library was built without it.
    static Font get(PDF pdf, int family, int weight, boolean italic) {
        String name = fileName(family, weight, italic);
        Font font = pdf.bundledFonts.get(name);
        if (font != null) {
            return font;
        }
        try (InputStream stream = open(name)) {
            if (stream == null) {
                return null;
            }
            font = new Font(pdf, stream);
            font.setKernPairs(true);    // As a browser draws a text
        } catch (Exception e) {
            throw new IllegalStateException("Reading the font " + name + ": " + e.getMessage(), e);
        }
        pdf.bundledFonts.put(name, font);
        return font;
    }

    // Returns the family of a font-family list of an SVG file: the first of
    // its names that PDFjet knows, as serif, monospace or sans-serif, and
    // sans-serif for none.
    static int familyOf(String fontFamily) {
        for (String name : fontFamily.split(",", -1)) {
            name = SVGState.toLower(SVGState.trim(name));
            if (name.length() >= 2 && (name.charAt(0) == '"' || name.charAt(0) == '\'')
                    && name.charAt(name.length() - 1) == name.charAt(0)) {
                name = SVGState.trim(name.substring(1, name.length() - 1));
            }
            for (int i = 0; i < NAMES.length; i++) {
                for (String known : NAMES[i]) {
                    if (name.equals(known)) {
                        return i;
                    }
                }
            }
        }
        return SANS;
    }

    // The names of the fonts of each family, in lower case: the generic one
    // and those that systems and charts name most, and the fonts that Arimo,
    // Tinos and Cousine are as wide as.
    private static final String[][] NAMES = {
        {"sans-serif", "system-ui", "-apple-system", "blinkmacsystemfont",
                "segoe ui", "roboto", "verdana", "tahoma", "trebuchet ms", "open sans", "noto sans",
                "dejavu sans", "ibm plex sans", "inter"},
        {"serif", "georgia", "garamond", "cambria", "palatino",
                "book antiqua", "dejavu serif", "noto serif", "source serif 4",
                "source serif pro", "ibm plex serif"},
        {"monospace", "consolas", "menlo", "monaco", "ui-monospace",
                "sfmono-regular", "lucida console", "dejavu sans mono",
                "jetbrains mono", "ibm plex mono", "source code pro", "cascadia mono", "cascadia code"},
        {"helvetica", "arial", "liberation sans", "arimo"},
        {"times", "times new roman", "liberation serif", "tinos"},
        {"courier", "courier new", "liberation mono", "cousine"},
    };
}   // End of BundledFonts.java
