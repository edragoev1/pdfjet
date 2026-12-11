/*
 * OptionalContentGroup.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 *
 * Original author: Mark Paxton
 * Modified and adapted for use in PDFjet by Evgeni Dragoev
 */
package com.pdfjet;

import java.io.IOException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * Container for drawable objects that can be drawn on a page as part of Optional Content Group.
 * Please see the PDF specification and Example_47 for more details.
 *
 * @author Mark Paxton
 */
public class OptionalContentGroup {
    /** The object number of this group. */
    protected int objNumber;
    /** The name of this group. */
    protected String name;

    final PDF pdf;
    private int ocgNumber = -1;
    boolean visible;
    private boolean printable;
    private boolean exportable;
    private final List<Drawable> components;
    // On pages that were read: the number of its name, past those a page
    // holds, and its copy in the objects of the last of them it was added to
    private int readNumber = 0;
    private PDFobj readCopy = null;

    /**
     * Creates OptionalContentGroup object
     *
     * @param pdf the PDF.
     * @param name the name of the group.
     */
    public OptionalContentGroup(PDF pdf, String name) {
        this.pdf = pdf;
        this.name = name;
        this.components = new ArrayList<Drawable>();
    }

    /**
     * Returns the name of this group.
     *
     * @return the name of the group.
     */
    public String getName() {
        return this.name;
    }

    /**
     * Add drawable object to the group
     *
     * @param drawable the drawable object
     * @return this OptionalContentGroup object.
     */
    public OptionalContentGroup add(Drawable drawable) {
        components.add(drawable);
        return this;
    }

    /**
     * Removes all drawable objects from the group.
     *
     * @return this OptionalContentGroup object.
     */
    public OptionalContentGroup clear() {
        components.clear();
        return this;
    }

    /**
     * Returns the drawable objects in the group.
     *
     * @return the list of drawable objects.
     */
    public List<Drawable> getComponents() {
        return new ArrayList<Drawable>(components);
    }

    /**
     * Sets the visibility of this group
     *
     * @param visible flag
     * @return this OptionalContentGroup object.
     */
    public OptionalContentGroup setVisible(boolean visible) {
        this.visible = visible;
        return this;
    }

    /**
     * Sets whether this group is printed. In a PDF/UA or PDF/A document every
     * group that is shown is printed: they have no setting for a group that is
     * not, and the viewers print what they show.
     *
     * @param printable flag
     * @return this OptionalContentGroup object.
     */
    public OptionalContentGroup setPrintable(boolean printable) {
        this.printable = printable;
        return this;
    }

    /**
     * Sets the exportability of this group
     *
     * @param exportable flag
     * @return this OptionalContentGroup object.
     */
    public OptionalContentGroup setExportable(boolean exportable) {
        this.exportable = exportable;
        return this;
    }

    /**
     * Draws this content group on a page
     *
     * @param page the page to draw on
     * @return the largest x and y coordinates of the bottom right corners of the drawables in this group.
     * @throws Exception if there is a problem
     */
    public float[] drawOn(Page page) throws Exception {
        if (page.pdf != pdf) {
            page.pdf.fail(new IllegalArgumentException("The optional content group belongs to another PDF."));
        }
        // veraPDF refused the document (review of 12 October 2026, R10)
        if (page.pdf.isPDFA1()) {
            page.pdf.fail(new IllegalStateException("A document of " + page.pdf.compliance
                    + " cannot have optional content: PDF/A-1 has none; PDF/A-2 and PDF/A-3 have it."));
        }
        float[] xy = new float[] {0f, 0f};
        if (page.pageObj == null && this.ocgNumber == -1) {
            write();
        }

        if (!components.isEmpty()) {
            page.append("/OC ");
            page.append(nameOn(page));
            page.append(" BDC\n");
            for (Drawable component : components) {
                float[] corner = component.drawOn(page);
                xy[0] = Math.max(xy[0], corner[0]);
                xy[1] = Math.max(xy[1], corner[1]);
            }
            page.append("\nEMC\n");
        }
        return xy;
    }

    // Writes this group to the document, which lists it in its /OCProperties.
    void write() throws IOException {
        pdf.newObj();
        pdf.append("<<\n");
        pdf.append("/Type /OCG\n");

        pdf.append("/Name ");
        pdf.appendTextString(name);
        pdf.append("\n");

        pdf.append("/Usage <<\n");
        if (visible) {
            pdf.append("/View << /ViewState /ON >>\n");
        } else {
            pdf.append("/View << /ViewState /OFF >>\n");
        }
        if (printable) {
            pdf.append("/Print << /PrintState /ON >>\n");
        } else {
            pdf.append("/Print << /PrintState /OFF >>\n");
        }
        if (exportable) {
            pdf.append("/Export << /ExportState /ON >>\n");
        } else {
            pdf.append("/Export << /ExportState /OFF >>\n");
        }
        pdf.append(">>\n");
        pdf.append(">>\n");
        pdf.endObj();

        objNumber = pdf.getObjNumber();

        pdf.groups.add(this);
        this.ocgNumber = pdf.groups.size();
    }

    // Returns the name of this group in the resources of the page: on a page
    // that was read that of its copy in the objects, which Page.complete adds,
    // as the objects of an existing PDF are added before the document's.
    private String nameOn(Page page) {
        if (page.pageObj != null) {
            if (readNumber == 0) {
                readNumber = ++page.pdf.readGroupNames;
            }
            return page.readResourceName("/Properties", "/OC", readNumber, this);
        }
        return page.resourceName("/Properties", "/OC", ocgNumber, null, objNumber);
    }

    // Adds this group to the objects of a PDF that was read, once for all the
    // pages of the same objects, and returns a reference to it. addObjects
    // lists it in the /OCProperties of the document; merge takes the
    // document's own group for it.
    List<String> addToObjects(List<PDFobj> objects) {
        if (!Page.inObjects(readCopy, objects)) {
            StringBuilder hex = new StringBuilder("<feff");
            for (char c : name.toCharArray()) {
                String digits = Integer.toHexString(c);
                hex.append("0000", digits.length(), 4).append(digits);
            }
            hex.append('>');
            PDFobj obj = new PDFobj();
            obj.number = objects.size() + 1;
            obj.dict.addAll(Arrays.asList("<<", "/Type", "/OCG", "/Name", hex.toString(),
                    "/Usage", "<<", "/View", "<<", "/ViewState", visible ? "/ON" : "/OFF", ">>",
                    "/Print", "<<", "/PrintState", printable ? "/ON" : "/OFF", ">>",
                    "/Export", "<<", "/ExportState", exportable ? "/ON" : "/OFF", ">>", ">>", ">>"));
            obj.group = this;
            objects.add(obj);
            readCopy = obj;
        }
        return Arrays.asList(String.valueOf(readCopy.number), "0", "R");
    }

    boolean isWritten() {
        return ocgNumber != -1;
    }
}   // End of OptionalContentGroup.java
