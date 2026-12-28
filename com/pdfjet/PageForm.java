/*
 * PageForm.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.io.IOException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.function.Function;

/**
 * A form XObject of what an SVG image draws apart from its page: a group a
 * mask fades, the mask of it, and a stroke or a text of a gradient. It is
 * drawn in the coordinates of the page, and names its own resources, as PDF/A
 * asks. On a page that was read it is added to the objects at complete.
 */
class PageForm {
    private static final String[] CATEGORIES = {"/ExtGState", "/Font", "/Pattern", "/Shading", "/XObject"};

    int n;                  // The number of its object, or on a page that was read of its name
    final String bbox;
    final String group;     // The color space of its transparency group, or "" for a form that is none
    final String tiling;    // Of a tiling pattern, which is no form: its steps and its matrix, or ""
    byte[] content;
    final List<Page.ReadResource> resources;
    PDFobj object = null;   // On a page that was read, once it is added to the objects

    PageForm(String bbox, String group, String tiling, byte[] content, List<Page.ReadResource> resources) {
        this.bbox = bbox;
        this.group = group;
        this.tiling = tiling;
        this.content = content;
        this.resources = resources;
    }

    // Writes the form to the document.
    void write(PDF pdf) throws IOException {
        byte[] stream = content;
        if (pdf.contentStreamsCompression) {
            stream = Compressor.deflate(stream);
        }
        if (pdf.encryption != null) {
            stream = AES256.encrypt(stream, pdf.encryption.getKey());
        }
        pdf.newObj();
        pdf.append(String.join(" ", entries(resource -> {
            if (resource.source instanceof Font) {
                return Page.reference(((Font) resource.source).objNumber);
            }
            if (resource.number != 0) {
                return Page.reference(resource.number);
            }
            return resource.value;
        })));
        if (pdf.contentStreamsCompression) {
            pdf.append(" /Filter /FlateDecode");
        }
        pdf.append(" /Length ");
        pdf.append(stream.length);
        pdf.append(" >>\nstream\n");
        pdf.append(stream);
        pdf.append("\nendstream\n");
        pdf.endObj();
        n = pdf.getObjNumber();
        content = null;     // Written: it is the key of the form still
    }

    // Returns the dictionary of the form up to its filter and its length, each
    // of its resources the value given for it.
    private List<String> entries(Function<Page.ReadResource, List<String>> value) {
        List<String> dict = new ArrayList<String>();
        if (tiling.isEmpty()) {
            dict.addAll(Arrays.asList("<<", "/Type", "/XObject", "/Subtype", "/Form"));
        } else {
            dict.addAll(Arrays.asList(
                    "<<", "/Type", "/Pattern", "/PatternType", "1", "/PaintType", "1", "/TilingType", "1"));
            dict.addAll(Arrays.asList(tiling.split(" ")));
        }
        dict.add("/BBox");
        dict.add("[");
        dict.addAll(Arrays.asList(bbox.split(" ")));
        dict.add("]");
        if (!group.isEmpty()) {
            dict.addAll(Arrays.asList("/Group", "<<", "/S", "/Transparency", "/CS"));
            dict.addAll(Arrays.asList(group.split(" ")));
            dict.add(">>");
        }
        dict.add("/Resources");
        dict.add("<<");
        for (String category : CATEGORIES) {
            boolean found = false;
            for (Page.ReadResource resource : resources) {
                if (resource.category.equals(category)) {
                    if (!found) {
                        dict.add(category);
                        dict.add("<<");
                        found = true;
                    }
                    dict.add(resource.name);
                    dict.addAll(value.apply(resource));
                }
            }
            if (found) {
                dict.add(">>");
            }
        }
        dict.add(">>");
        return dict;
    }

    // Adds the form, and what it draws with, to the objects of a PDF that was
    // read, once for all the pages of the same objects, and returns a
    // reference to it.
    List<String> addToObjects(Page page, List<PDFobj> objects) {
        if (!Page.inObjects(object, objects)) {
            List<String> dict = entries(resource -> page.addReadResource(resource, objects));
            byte[] stream = content;
            if (page.pdf.contentStreamsCompression) {
                stream = Compressor.deflate(stream);
                dict.add("/Filter");
                dict.add("/FlateDecode");
            }
            dict.addAll(Arrays.asList("/Length", String.valueOf(stream.length), ">>"));
            object = new PDFobj();
            object.number = objects.size() + 1;
            object.dict.addAll(dict);
            object.stream = stream;
            objects.add(object);
        }
        return Page.reference(object.number);
    }

    // Returns the graphics state whose soft mask is the form of the number:
    // its luminosity, or its alpha.
    static List<String> maskEntries(int number, boolean alpha) {
        return Arrays.asList("<<", "/Type", "/ExtGState", "/SMask", "<<", "/Type", "/Mask", "/S",
                alpha ? "/Alpha" : "/Luminosity", "/G", String.valueOf(number), "0", "R", ">>", ">>");
    }
}
