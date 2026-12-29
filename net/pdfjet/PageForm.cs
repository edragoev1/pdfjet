/*
 * PageForm.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;

namespace PDFjet.NET {
/// <summary>
/// A form XObject of what an SVG image draws apart from its page: a group a
/// mask fades, the mask of it, and a stroke or a text of a gradient. It is
/// drawn in the coordinates of the page, and names its own resources, as
/// PDF/A asks. On a page that was read it is added to the objects at Complete.
/// </summary>
internal sealed class PageForm {
    internal int n;             // The number of its object, or on a page that was read of its name
    internal String bbox;
    internal String group;      // The color space of its transparency group, or null for a form that is none
    internal String tiling;     // Of a tiling pattern, which is no form: its steps and its matrix, or null
    internal byte[] content;
    internal List<Page.ReadResource> resources;
    internal PDFobj obj = null; // On a page that was read, once it is added to the objects

    // A form being drawn, and what its page has meanwhile.
    internal sealed class Drawing {
        internal readonly Drawing outer;
        internal readonly MemoryStream buf;
        internal readonly bool renderingModeSet;
        internal readonly List<Page.ReadResource> resources = new List<Page.ReadResource>();
        internal readonly HashSet<String> names = new HashSet<String>(StringComparer.Ordinal);  // Those of them

        internal Drawing(Drawing outer, MemoryStream buf, bool renderingModeSet) {
            this.outer = outer;
            this.buf = buf;
            this.renderingModeSet = renderingModeSet;
        }
    }

    // Writes the form to the document.
    internal void Write(PDF pdf) {
        byte[] stream = content;
        if (pdf.contentStreamsCompression) {
            stream = Compressor.Deflate(stream);
        }
        stream = pdf.Encrypted(stream);
        pdf.NewObj();
        pdf.Append(String.Join(" ", Entries(delegate(Page.ReadResource resource) {
            Font font = resource.source as Font;
            if (font != null) {
                return Reference(font.objNumber);
            }
            if (resource.number != 0) {
                return Reference(resource.number);
            }
            return resource.value;
        })));
        if (pdf.contentStreamsCompression) {
            pdf.Append(" /Filter /FlateDecode");
        }
        pdf.Append(" /Length ");
        pdf.Append(stream.Length);
        pdf.Append(" >>\nstream\n");
        pdf.Append(stream);
        pdf.Append("\nendstream\n");
        pdf.EndObj();
        n = pdf.GetObjNumber();
        content = null;     // Written: it is the key of the form still
    }

    private static readonly String[] CATEGORIES = {"/ExtGState", "/Font", "/Pattern", "/Shading", "/XObject"};

    // Returns the dictionary of the form up to its filter and its length, each
    // of its resources the value given for it.
    private List<String> Entries(Func<Page.ReadResource, List<String>> value) {
        List<String> dict = new List<String> {"<<"};
        if (tiling != null) {
            dict.AddRange(new String[] {"/Type", "/Pattern", "/PatternType", "1", "/PaintType", "1",
                    "/TilingType", "1"});
            dict.AddRange(tiling.Split(' '));
        } else {
            dict.AddRange(new String[] {"/Type", "/XObject", "/Subtype", "/Form"});
        }
        dict.Add("/BBox");
        dict.Add("[");
        dict.AddRange(bbox.Split(' '));
        dict.Add("]");
        if (group != null) {
            dict.AddRange(new String[] {"/Group", "<<", "/S", "/Transparency", "/CS"});
            dict.AddRange(group.Split(' '));
            dict.Add(">>");
        }
        dict.Add("/Resources");
        dict.Add("<<");
        foreach (String category in CATEGORIES) {
            bool found = false;
            foreach (Page.ReadResource resource in resources) {
                if (resource.category == category) {
                    if (!found) {
                        dict.Add(category);
                        dict.Add("<<");
                        found = true;
                    }
                    dict.Add(resource.name);
                    dict.AddRange(value(resource));
                }
            }
            if (found) {
                dict.Add(">>");
            }
        }
        dict.Add(">>");
        return dict;
    }

    // Adds the form, and what it draws with, to the objects of a PDF that was
    // read, once for all the pages of the same objects, and returns a
    // reference to it.
    internal List<String> AddToObjects(Page page, List<PDFobj> objects) {
        if (!Page.InObjects(obj, objects)) {
            List<String> dict = Entries(delegate(Page.ReadResource resource) {
                return page.AddReadResource(resource, objects);
            });
            byte[] stream = content;
            if (page.pdf.contentStreamsCompression) {
                stream = Compressor.Deflate(stream);
                dict.Add("/Filter");
                dict.Add("/FlateDecode");
            }
            dict.AddRange(new String[] {"/Length", stream.Length.ToString(CultureInfo.InvariantCulture), ">>"});
            obj = new PDFobj();
            obj.number = objects.Count + 1;
            obj.dict.AddRange(dict);
            obj.stream = stream;
            objects.Add(obj);
        }
        return Reference(obj.number);
    }

    // Returns the graphics state whose soft mask is the form of the number: its
    // luminosity, or its alpha.
    internal static List<String> MaskEntries(int number, bool alpha) {
        return new List<String> {"<<", "/Type", "/ExtGState", "/SMask", "<<", "/Type", "/Mask", "/S",
                alpha ? "/Alpha" : "/Luminosity", "/G", number.ToString(CultureInfo.InvariantCulture), "0", "R",
                ">>", ">>"};
    }

    // Returns a reference to the object of the number.
    internal static List<String> Reference(int number) {
        return new List<String> {number.ToString(CultureInfo.InvariantCulture), "0", "R"};
    }
}   // End of PageForm.cs
}   // End of PDFjet.NET namespace
