/*
 * BundledFontsTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.File;
import java.io.InputStream;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.util.List;
import java.util.Set;
import java.util.TreeSet;
import org.junit.jupiter.api.Test;

/**
 * The fonts PDFjet carries, in resources/fonts: each has a constant in
 * com.pdfjet.fonts, and each constant that is not deprecated names one of
 * them, which the library has.
 */
class BundledFontsTest {
    private static final String[] CLASSES = {
        "Arimo", "Tinos", "Cousine", "PDFjetSymbols",
        "IBMPlexMath", "IBMPlexMono", "IBMPlexSans", "IBMPlexSansArabic", "IBMPlexSansHebrew",
        "IBMPlexSansJP", "IBMPlexSansKR", "IBMPlexSansSC", "IBMPlexSansTC", "IBMPlexSansThai",
        "IBMPlexSerif", "JetBrainsMono", "CascadiaMono", "SourceSerif4", "NotoSans",
        "NotoSansBengali", "NotoSansDevanagari", "NotoSansGujarati", "NotoSansGurmukhi", "NotoSansKannada",
        "NotoSansKhmer", "NotoSansLao", "NotoSansMalayalam", "NotoSansMyanmar", "NotoSansOriya",
        "NotoSansSinhala", "NotoSansTamil", "NotoSansTelugu",
    };

    @Test
    void everyFontCarriedHasAConstantAndEveryConstantNotDeprecatedIsCarried() throws Exception {
        Set<String> carried = new TreeSet<String>();
        File root = TestSupport.file("resources/fonts");
        List<File> families = new java.util.ArrayList<File>();
        for (File family : root.listFiles()) {
            if (family.isDirectory() && !family.getName().equals("world")) {
                families.add(family);   // Not the Go and Swift files beside them
            }
        }
        for (File family : new File(root, "world").listFiles()) {
            if (family.isDirectory()) {
                families.add(family);   // The fonts of the other scripts, in resources/fonts/world
            }
        }
        for (File family : families) {
            for (File font : family.listFiles()) {
                if (font.getName().endsWith(".ttf") || font.getName().endsWith(".otf")) {
                    carried.add("fonts/" + family.getName() + "/" + font.getName());
                }
            }
        }
        assertEquals(111, carried.size());
        Set<String> constants = new TreeSet<String>();
        for (String name : CLASSES) {
            Class<?> c = Class.forName("com.pdfjet.fonts." + name);
            for (Field field : c.getFields()) {
                if (!Modifier.isStatic(field.getModifiers()) || field.getType() != String.class) {
                    continue;
                }
                String path = (String) field.get(null);
                boolean deprecated = field.isAnnotationPresent(Deprecated.class)
                        || c.isAnnotationPresent(Deprecated.class);
                if (deprecated) {
                    assertTrue(!carried.contains(path), name + "." + field.getName() + " is carried");
                } else {
                    assertTrue(carried.contains(path), name + "." + field.getName() + " is not carried");
                    // In the library, as the jar has it, not only in the folder
                    try (InputStream stream = BundledFonts.open(path)) {
                        assertNotNull(stream, path);
                    }
                    constants.add(path);
                }
            }
        }
        assertEquals(carried, constants);
    }

    @Test
    void aFontAddedToAnExistingPDFIsReadFromTheLibraryByItsPath() throws Exception {
        // The objects of a PDF of one page, and the constant of a font PDFjet
        // carries, with no fonts folder: the font is read from the library,
        // as Font(pdf, path) reads it
        java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        new Page(pdf, Letter.PORTRAIT);
        pdf.complete();
        List<PDFobj> objects = TestSupport.read(bos.toByteArray());
        Font font = new Font(objects, com.pdfjet.fonts.IBMPlexSans.Bold);
        assertEquals("IBMPlexSans-Bold", font.name);
        // A font it does not carry says so
        java.io.FileNotFoundException e = assertThrows(java.io.FileNotFoundException.class,
                () -> new Font(objects, "fonts/NotoSans/NotoSans-Regular.ttf"));
        assertTrue(e.getMessage().contains("nor one of the fonts PDFjet carries"), e.getMessage());
    }

    @Test
    void aWorldFontNotFoundNamesThePackageAndTheLinesToAdd() throws Exception {
        // No folder resources/fonts and a classpath without the jar
        // com.pdfjet:pdfjet-fonts-world: the font is not found, and the
        // error says what to add, in Maven's and in Gradle's words
        try (java.net.URLClassLoader loader = new java.net.URLClassLoader(new java.net.URL[0], null)) {
            assertEquals(null, BundledFonts.open(com.pdfjet.fonts.IBMPlexSansJP.Regular, "no-such-folder/", loader));
            assertEquals(null, BundledFonts.open(com.pdfjet.fonts.IBMPlexSansArabic.Regular, "no-such-folder/",
                    loader));
        }
        assertEquals(
                "fonts/IBMPlexSansArabic/IBMPlexSansArabic-Regular.otf is not a file, nor in resources/fonts/world. "
                + "IBM Plex Sans Arabic is in the package com.pdfjet:pdfjet-fonts-world, with PDFjet's fonts for "
                + "Chinese, Japanese, Korean, Arabic, Hebrew, Thai, the Indic scripts, Sinhala, Khmer, Lao and Myanmar. Add it next to com.pdfjet:pdfjet: "
                + "<dependency><groupId>com.pdfjet</groupId><artifactId>pdfjet-fonts-world</artifactId>"
                + "<version>" + BundledFonts.WORLD_VERSION + "</version></dependency> "
                + "(Gradle: implementation(\"com.pdfjet:pdfjet-fonts-world:" + BundledFonts.WORLD_VERSION + "\"))",
                BundledFonts.worldMissing(com.pdfjet.fonts.IBMPlexSansArabic.Regular));
        assertTrue(BundledFonts.WORLD_VERSION.matches("[0-9]+\\.[0-9]+\\.[0-9]+"), BundledFonts.WORLD_VERSION);
        assertTrue(BundledFonts.worldMissing(com.pdfjet.fonts.IBMPlexSansJP.Regular)
                .startsWith(
                        "fonts/IBMPlexSansJP/IBMPlexSansJP-Regular.otf is not a file, nor in resources/fonts/world. "
                + "IBM Plex Sans JP is in the package com.pdfjet:pdfjet-fonts-world"));
        assertTrue(BundledFonts.worldMissing(com.pdfjet.fonts.IBMPlexSansTC.Bold).contains("IBM Plex Sans TC is in"));
        assertTrue(BundledFonts.worldMissing(com.pdfjet.fonts.IBMPlexSansThai.Thin).contains(
                "IBM Plex Sans Thai is in"));
        assertTrue(BundledFonts.worldMissing(com.pdfjet.fonts.IBMPlexSansHebrew.Text).contains(
                "IBM Plex Sans Hebrew is in"));
        // Not for the European fonts, nor for a face PDFjet does not carry,
        // nor for IBM Plex Math, which it no longer carries
        assertEquals(null, BundledFonts.worldMissing(com.pdfjet.fonts.IBMPlexSans.Regular));
        assertEquals(null, BundledFonts.worldMissing("fonts/IBMPlexSansJP/IBMPlexSansJP-Thin.ttf"));
        assertEquals(null, BundledFonts.worldMissing("fonts/IBMPlexSansArabic/IBMPlexSansArabic-ExtraLight.ttf"));
        assertEquals(null, BundledFonts.worldMissing("fonts/IBMPlexMath/IBMPlexMath-Regular.ttf"));
    }

    @Test
    void aWorldFontIsFoundInTheJarOfTheWorldFontsOnTheClasspath() throws Exception {
        // A jar laid out as com.pdfjet:pdfjet-fonts-world is (package-maven.sh),
        // with no folder resources/fonts: the font is read from it
        File jar = File.createTempFile("pdfjet-fonts-world", ".jar");
        jar.deleteOnExit();
        String[] paths = {com.pdfjet.fonts.IBMPlexSansJP.Regular, com.pdfjet.fonts.IBMPlexSansKR.Bold,
                com.pdfjet.fonts.IBMPlexSansArabic.Regular};
        try (java.util.zip.ZipOutputStream zip = new java.util.zip.ZipOutputStream(new java.io.FileOutputStream(jar))) {
            for (String path : paths) {
                String name = BundledFonts.nameOf(path);
                zip.putNextEntry(new java.util.zip.ZipEntry("com/pdfjet/fonts/world/" + name));
                zip.write(java.nio.file.Files.readAllBytes(TestSupport.file("resources/fonts/world/" + name).toPath()));
                zip.closeEntry();
            }
        }
        try (java.net.URLClassLoader loader = new java.net.URLClassLoader(new java.net.URL[] {jar.toURI().toURL()},
                null)) {
            for (String path : paths) {
                try (InputStream stream = BundledFonts.open(path, "no-such-folder/", loader)) {
                    assertNotNull(stream, path);
                    Font font = new Font(new PDF(new java.io.ByteArrayOutputStream()), stream);
                    String family = BundledFonts.nameOf(path);
                    assertTrue(font.name.startsWith(family.substring(0, family.indexOf('/'))), font.name);
                }
            }
        }
        // And from the folder resources/fonts/world of the repository, the
        // working directory of the tests, before the classpath
        try (InputStream stream = BundledFonts.open(com.pdfjet.fonts.IBMPlexSansThai.SemiBold)) {
            assertTrue(stream instanceof java.io.FileInputStream);
        }
    }

    @Test
    void aPathOfTheOldStreamFilesOfAWorldFontIsNotAWorldFont() {
        // A .stream path is a path like any other, not the font of that name
        assertEquals(null, BundledFonts.worldMissing("fonts/IBMPlexSansKR/IBMPlexSansKR-Regular.otf.stream"));
        assertEquals(null, BundledFonts.worldMissing("fonts/IBMPlexSansThai/IBMPlexSansThai-Bold.otf.stream"));
        assertEquals(null, BundledFonts.worldMissing("fonts/IBMPlexSansJP/IBMPlexSansJP-Bold.ttf.stream"));
    }

    // The fonts PDFjet carries are .otf files, and a path loads the file it
    // names: a path to the .ttf of one of them, which is not a file, is not
    // found, from the folder resources/fonts nor from a jar, and the error
    // names the .otf path and the constant to write; a .ttf of one's own at
    // that path, or of that name in the folder, is read as any file is.
    @Test
    void aPathToTheTTFOfAFontPDFjetCarriesAsOTFNamesTheOTF(@org.junit.jupiter.api.io.TempDir File folder)
            throws Exception {
        java.io.FileNotFoundException e = assertThrows(java.io.FileNotFoundException.class,
                () -> new Font(TestSupport.newPDF(), "fonts/CascadiaMono/CascadiaMono-Regular.ttf"));
        assertEquals("No bundled font fonts/CascadiaMono/CascadiaMono-Regular.ttf; PDFjet carries it as "
                + "fonts/CascadiaMono/CascadiaMono-Regular.otf (or use the constant CascadiaMono.Regular).",
                e.getMessage());
        String[][] faces = {
            {com.pdfjet.fonts.IBMPlexSans.Regular, "IBMPlexSans.Regular"},
            {com.pdfjet.fonts.IBMPlexSans.Italic, "IBMPlexSans.Italic"},
            {com.pdfjet.fonts.IBMPlexSans.ThinItalic, "IBMPlexSans.ThinItalic"},
            {com.pdfjet.fonts.IBMPlexSerif.SemiBold, "IBMPlexSerif.SemiBold"},
            {com.pdfjet.fonts.CascadiaMono.SemiLightItalic, "CascadiaMono.SemiLightItalic"},
            {com.pdfjet.fonts.IBMPlexSansArabic.Regular, "IBMPlexSansArabic.Regular"},
            {com.pdfjet.fonts.IBMPlexSansHebrew.Thin, "IBMPlexSansHebrew.Thin"},
            {com.pdfjet.fonts.IBMPlexSansThai.Bold, "IBMPlexSansThai.Bold"},
            {com.pdfjet.fonts.IBMPlexSansJP.Regular, "IBMPlexSansJP.Regular"},
        };
        for (String[] face : faces) {
            String ttf = face[0].replace(".otf", ".ttf");
            assertEquals(null, BundledFonts.open(ttf), ttf);
            e = assertThrows(java.io.FileNotFoundException.class, () -> Font.open(ttf));
            assertEquals("No bundled font " + ttf + "; PDFjet carries it as " + face[0]
                    + " (or use the constant " + face[1] + ").", e.getMessage());
        }
        // Not from a jar of the .otf either
        File jar = new File(folder, "pdfjet.jar");
        try (java.util.zip.ZipOutputStream zip = new java.util.zip.ZipOutputStream(new java.io.FileOutputStream(jar))) {
            zip.putNextEntry(new java.util.zip.ZipEntry("com/pdfjet/fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
            zip.write(TestSupport.fontBytes(com.pdfjet.fonts.IBMPlexSans.Regular));
            zip.closeEntry();
        }
        try (java.net.URLClassLoader loader = new java.net.URLClassLoader(new java.net.URL[] {jar.toURI().toURL()},
                null)) {
            try (InputStream stream = BundledFonts.open(com.pdfjet.fonts.IBMPlexSans.Regular, "no-such-folder/",
                    loader)) {
                assertNotNull(stream);
            }
            assertEquals(null, BundledFonts.open("fonts/IBMPlexSans/IBMPlexSans-Regular.ttf", "no-such-folder/",
                    loader));
        }
        // A face PDFjet does not carry, and a font of a family it does not
        // carry, are not found, as before, with no .otf to name
        for (String path : new String[] {"fonts/IBMPlexSans/IBMPlexSans-ExtraLight.ttf",
                "fonts/CascadiaMono/CascadiaMono-ExtraLight.ttf", "fonts/IBMPlexMono/IBMPlexMono-Regular.ttf",
                "fonts/IBMPlexSansArabic/IBMPlexSansArabic-ExtraLight.ttf",
                "fonts/IBMPlexSans/IBMPlexSans-Regular.woff2"}) {
            assertEquals(null, BundledFonts.open(path), path);
            assertEquals(null, BundledFonts.otfInstead(path), path);
            e = assertThrows(java.io.FileNotFoundException.class, () -> Font.open(path));
            assertTrue(e.getMessage().contains("nor one of the fonts PDFjet carries"), e.getMessage());
        }
        assertEquals(null, BundledFonts.otfInstead(com.pdfjet.fonts.IBMPlexSans.Regular));
        // A .ttf of one's own at that path, and of that name in the folder
        byte[] ttf = TestSupport.fontBytes("tests/fonts/IBMPlexSans-Regular.ttf");
        File own = new File(folder, "fonts/IBMPlexSans/IBMPlexSans-Regular.ttf");
        File inFolder = new File(folder, "resources/fonts/IBMPlexSerif/IBMPlexSerif-Regular.ttf");
        for (File file : new File[] {own, inFolder}) {
            assertTrue(file.getParentFile().mkdirs());
            java.nio.file.Files.write(file.toPath(), ttf);
        }
        try (InputStream stream = Font.open(own.getPath())) {
            assertTrue(java.util.Arrays.equals(ttf, TestSupport.readAll(stream)));
        }
        try (InputStream stream = BundledFonts.open("fonts/IBMPlexSerif/IBMPlexSerif-Regular.ttf",
                new File(folder, "resources/fonts").getPath() + "/", null)) {
            assertTrue(java.util.Arrays.equals(ttf, TestSupport.readAll(stream)));
        }
    }

    // PDFjet in a server's shared lib, the world jar in the WEB-INF/lib of the
    // application: the jar is on the classpath of the context class loader alone.
    @Test
    void aWorldFontIsFoundThroughTheContextClassLoader(@org.junit.jupiter.api.io.TempDir File folder) throws Exception {
        String path = com.pdfjet.fonts.IBMPlexSansThai.Regular;
        String name = BundledFonts.nameOf(path);
        File jar = new File(folder, "pdfjet-fonts-world.jar");
        try (java.util.zip.ZipOutputStream zip = new java.util.zip.ZipOutputStream(new java.io.FileOutputStream(jar))) {
            zip.putNextEntry(new java.util.zip.ZipEntry("com/pdfjet/fonts/world/" + name));
            zip.write(java.nio.file.Files.readAllBytes(TestSupport.file("resources/fonts/world/" + name).toPath()));
            zip.closeEntry();
        }
        ClassLoader saved = Thread.currentThread().getContextClassLoader();
        try (java.net.URLClassLoader shared = new java.net.URLClassLoader(new java.net.URL[0], null);
                java.net.URLClassLoader application = new java.net.URLClassLoader(new java.net.URL[] {jar.toURI()
                        .toURL()}, null)) {
            assertEquals(null, BundledFonts.open(path, "no-such-folder/", shared));
            Thread.currentThread().setContextClassLoader(application);
            try (InputStream stream = BundledFonts.open(path, "no-such-folder/", shared)) {
                assertNotNull(stream);
            }
        } finally {
            Thread.currentThread().setContextClassLoader(saved);
        }
    }

    @Test
    void cssWeightsMatchFacesThatLookAlikeAcrossTheFamilies() {
        // Cascadia Mono SemiLight is as thick as IBM Plex Sans Regular: it
        // stands for 400, and Regular for 500
        String[][] cases = {
            {"0", "400", "IBMPlexSans/IBMPlexSans-Regular.otf"},
            {"0", "200", "IBMPlexSans/IBMPlexSans-Thin.otf"},
            {"0", "800", "IBMPlexSans/IBMPlexSans-Bold.otf"},
            {"1", "100", "IBMPlexSerif/IBMPlexSerif-Thin.otf"},
            {"1", "900", "IBMPlexSerif/IBMPlexSerif-Bold.otf"},
            {"2", "400", "CascadiaMono/CascadiaMono-SemiLight.otf"},
            {"2", "500", "CascadiaMono/CascadiaMono-Regular.otf"},
            {"2", "600", "CascadiaMono/CascadiaMono-SemiBold.otf"},
            {"2", "700", "CascadiaMono/CascadiaMono-Bold.otf"},
        };
        for (String[] c : cases) {
            assertEquals(c[2], BundledFonts.fileName(Integer.parseInt(c[0]), Integer.parseInt(c[1]), false),
                    c[0] + " " + c[1]);
        }
        assertEquals("CascadiaMono/CascadiaMono-SemiLightItalic.otf", BundledFonts.fileName(2, 400, true));
        assertEquals("CascadiaMono/CascadiaMono-Italic.otf", BundledFonts.fileName(2, 500, true));
        assertEquals("IBMPlexSans/IBMPlexSans-Italic.otf", BundledFonts.fileName(0, 400, true));
    }
}   // End of BundledFontsTest.java
