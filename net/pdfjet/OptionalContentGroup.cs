/*
 * OptionalContentGroup.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 *
 * Original author: Mark Paxton
 * Modified and adapted for use in PDFjet by Evgeni Dragoev
 */
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Text;

namespace PDFjet.NET {
/// <summary>
/// Container for drawable objects that can be drawn on a page as part of Optional Content Group.
/// Please see the PDF specification and Example_47 for more details.
/// </summary>
/// <remarks>Author: Mark Paxton</remarks>
public class OptionalContentGroup {
    internal PDF pdf;
    internal int objNumber;
    internal String name;
    internal int ocgNumber = -1;

    internal bool visible;
    private bool printable;
    private bool exportable;
    private List<IDrawable> components;
    // On pages that were read: the number of its name, past those a page
    // holds, and its copy in the objects of the last of them it was added to
    private int readNumber = 0;
    private PDFobj readCopy = null;

    /// <summary>Creates an optional content group, also called a layer.</summary>
    public OptionalContentGroup(PDF pdf, String name) {
        this.pdf = pdf;
        this.name = name;
        this.components = new List<IDrawable>();
    }

    /// <summary>Returns the name of this group.</summary>
    public String GetName() {
        return this.name;
    }

    /// <summary>Adds a drawable to this group.</summary>
    public OptionalContentGroup Add(IDrawable drawable) {
        components.Add(drawable);
        return this;
    }

    /// <summary>Sets whether this group is visible.</summary>
    public OptionalContentGroup SetVisible(bool visible) {
        this.visible = visible;
        return this;
    }

    /// <summary>Sets whether this group is printed. In a PDF/UA or PDF/A document
    /// every group that is shown is printed: they have no setting for a group that
    /// is not, and the viewers print what they show.</summary>
    public OptionalContentGroup SetPrintable(bool printable) {
        this.printable = printable;
        return this;
    }

    /// <summary>Sets whether this group is exported.</summary>
    public OptionalContentGroup SetExportable(bool exportable) {
        this.exportable = exportable;
        return this;
    }

    // Added by request from Planet Associates
    /// <summary>Removes all drawables from this group.</summary>
    public OptionalContentGroup Clear() {
        this.components.Clear();
        return this;
    }

    /// <summary>Returns the drawables in this group.</summary>
    public List<IDrawable> GetComponents() {
        return new List<IDrawable>(components);
    }

    /// <summary>Draws this group and its drawables on the specified page.</summary>
    /// <returns>the largest x and y coordinates of the bottom right corners of the drawables in this group.</returns>
    public float[] DrawOn(Page page) {
        if (page.pdf != pdf) {
            page.pdf.Fail(new ArgumentException("The optional content group belongs to another PDF."));
        }
        // veraPDF refused the document (review of 12 October 2026, R10)
        if (page.pdf.IsPDFA1()) {
            page.pdf.Fail(new InvalidOperationException("A document of " + page.pdf.compliance
                    + " cannot have optional content: PDF/A-1 has none; PDF/A-2 and PDF/A-3 have it."));
        }
        float[] xy = new float[] {0f, 0f};
        if (page.pageObj == null && this.ocgNumber == -1) {
            Write();
        }

        if (components.Count > 0) {
            page.Append("/OC ");
            page.Append(NameOn(page));
            page.Append(" BDC\n");
            foreach (IDrawable component in components) {
                float[] corner = component.DrawOn(page);
                xy[0] = Math.Max(xy[0], corner[0]);
                xy[1] = Math.Max(xy[1], corner[1]);
            }
            page.Append("\nEMC\n");
        }
        return xy;
    }

    // Writes this group to the document, which lists it in its /OCProperties.
    internal void Write() {
        pdf.NewObj();
        pdf.Append(Token.BeginDictionary);
        pdf.Append("/Type /OCG\n");

        pdf.Append("/Name ");
        pdf.AppendTextString(name);
        pdf.Append("\n");

        pdf.Append("/Usage <<\n");
        if (visible) {
            pdf.Append("/View << /ViewState /ON >>\n");
        } else {
            pdf.Append("/View << /ViewState /OFF >>\n");
        }
        if (printable) {
            pdf.Append("/Print << /PrintState /ON >>\n");
        } else {
            pdf.Append("/Print << /PrintState /OFF >>\n");
        }
        if (exportable) {
            pdf.Append("/Export << /ExportState /ON >>\n");
        } else {
            pdf.Append("/Export << /ExportState /OFF >>\n");
        }
        pdf.Append(">>\n");
        pdf.Append(Token.EndDictionary);
        pdf.EndObj();

        objNumber = pdf.GetObjNumber();

        this.pdf.groups.Add(this);
        this.ocgNumber = pdf.groups.Count;
    }

    // Returns the name of this group in the resources of the page: on a page
    // that was read that of its copy in the objects, which Page.Complete adds,
    // as the objects of an existing PDF are added before the document's.
    private String NameOn(Page page) {
        if (page.pageObj != null) {
            if (readNumber == 0) {
                readNumber = ++page.pdf.readGroupNames;
            }
            return page.ReadResourceName("/Properties", "/OC", readNumber, this);
        }
        return page.ResourceName("/Properties", "/OC", ocgNumber, null, objNumber);
    }

    // Adds this group to the objects of a PDF that was read, once for all the
    // pages of the same objects, and returns a reference to it. AddObjects
    // lists it in the /OCProperties of the document; Merge takes the
    // document's own group for it.
    internal List<String> AddToObjects(List<PDFobj> objects) {
        if (!Page.InObjects(readCopy, objects)) {
            StringBuilder hex = new StringBuilder("<feff");
            foreach (char c in name) {
                hex.Append(((int) c).ToString("x4", CultureInfo.InvariantCulture));
            }
            hex.Append('>');
            PDFobj obj = new PDFobj();
            obj.number = objects.Count + 1;
            obj.dict.AddRange(new String[] {"<<", "/Type", "/OCG", "/Name", hex.ToString(),
                    "/Usage", "<<", "/View", "<<", "/ViewState", visible ? "/ON" : "/OFF", ">>",
                    "/Print", "<<", "/PrintState", printable ? "/ON" : "/OFF", ">>",
                    "/Export", "<<", "/ExportState", exportable ? "/ON" : "/OFF", ">>", ">>", ">>"});
            obj.group = this;
            objects.Add(obj);
            readCopy = obj;
        }
        return new List<String> {readCopy.number.ToString(CultureInfo.InvariantCulture), "0", "R"};
    }
}   // End of OptionalContentGroup.cs
}   // End of namespace PDFjet.NET
