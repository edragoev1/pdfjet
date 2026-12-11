/**
 *  OptionalContentGroup.swift
 *
 *  Copyright (c) 2026 PDFjet Software
 *  Licensed under the MIT License. See LICENSE file in the project root.
 *
 *  Original author: Mark Paxton
 *  Modified and adapted for use in PDFjet by Evgeni Dragoev
 */
import Foundation

///
/// Container for drawable objects that can be drawn on a page as part of Optional Content Group.
/// Please see the PDF specification and Example_47 for more details.
///
///  @author Mark Paxton
///
public class OptionalContentGroup {
    var objNumber = 0
    var name: String?

    // The document of this group, held weakly: the document holds the groups
    // drawn on its pages, and a strong reference back would keep both. The
    // caller holds the PDF while it draws its groups.
    private weak var document: PDF?
    private var pdf: PDF {
        guard let document = document else {
            preconditionFailure(
                    "The PDF of this optional content group was freed: keep the PDF while drawing the group.")
        }
        return document
    }
    private var ocgNumber: Int = -1
    var visible = false
    private var printable = false
    private var exportable = false
    private var components = [Drawable]()
    // On pages that were read: the number of its name, past those a page
    // holds, and its copy in the objects of the last of them it was added to
    private var readNumber = 0
    private var readCopy: PDFobj?

    /// Creates an optional content group, also called a layer.
    public init(_ pdf: PDF, _ name: String) {
        self.document = pdf
        self.name = name
    }

    /// Returns the name of this group.
    public func getName() -> String {
        return self.name!
    }

    /// Adds a drawable to this group.
    @discardableResult
    public func add(_ drawable: Drawable) -> OptionalContentGroup {
        components.append(drawable)
        return self
    }

    /// Removes all drawables from this group.
    @discardableResult
    public func clear() -> OptionalContentGroup {
        components.removeAll()
        return self
    }

    /// Returns the drawables in this group.
    public func getComponents() -> [Drawable] {
        return components
    }

    /// Sets whether this group is visible.
    @discardableResult
    public func setVisible(_ visible: Bool) -> OptionalContentGroup {
        self.visible = visible
        return self
    }

    /// Sets whether this group is printed. In a PDF/UA or PDF/A document every
    /// group that is shown is printed: they have no setting for a group that is
    /// not, and the viewers print what they show.
    @discardableResult
    public func setPrintable(_ printable: Bool) -> OptionalContentGroup {
        self.printable = printable
        return self
    }

    /// Sets whether this group is exported.
    @discardableResult
    public func setExportable(_ exportable: Bool) -> OptionalContentGroup {
        self.exportable = exportable
        return self
    }

    /// Draws this group and its drawables on the specified page.
    ///
    /// - Returns: the largest x and y coordinates of the bottom right corners of the drawables in this group.
    @discardableResult
    public func drawOn(_ page: Page) -> [Float] {
        if page.pdf !== pdf {
            page.pdf.fail("The optional content group belongs to another PDF.")
            return [0.0, 0.0]
        }
        // veraPDF refused the document (review of 12 October 2026, R10)
        if page.pdf.isPDFA1() {
            page.pdf.fail("A document of \(page.pdf.compliance)"
                    + " cannot have optional content: PDF/A-1 has none; PDF/A-2 and PDF/A-3 have it.")
            return [0.0, 0.0]
        }
        var xy: [Float] = [0.0, 0.0]
        if page.pageObj == nil && ocgNumber == -1 {
            write()
        }

        if components.count > 0 {
            page.append("/OC ")
            page.append(nameOn(page))
            page.append(" BDC\n")
            for component in components {
                let corner = component.drawOn(page)
                xy[0] = max(xy[0], corner[0])
                xy[1] = max(xy[1], corner[1])
            }
            page.append("\nEMC\n")
        }
        return xy
    }

    // Writes this group to the document, which lists it in its /OCProperties.
    func write() {
        pdf.newObj()
        pdf.append(Token.beginDictionary)
        pdf.append("/Type /OCG\n")
        pdf.append("/Name <")
        pdf.append(pdf.textString(name!))
        pdf.append(">\n")
        pdf.append("/Usage <<\n")
        if visible {
            pdf.append("/View << /ViewState /ON >>\n")
        } else {
            pdf.append("/View << /ViewState /OFF >>\n")
        }
        if printable {
            pdf.append("/Print << /PrintState /ON >>\n")
        } else {
            pdf.append("/Print << /PrintState /OFF >>\n")
        }
        if exportable {
            pdf.append("/Export << /ExportState /ON >>\n")
        } else {
            pdf.append("/Export << /ExportState /OFF >>\n")
        }
        pdf.append(">>\n")
        pdf.append(Token.endDictionary)
        pdf.endObj()

        objNumber = pdf.getObjNumber()

        pdf.groups.append(self)
        ocgNumber = pdf.groups.count
    }

    // Whether this group is written to the document.
    var isWritten: Bool {
        return ocgNumber != -1
    }

    // Returns the name of this group in the resources of the page: on a page
    // that was read that of its copy in the objects, which Page.complete adds,
    // as the objects of an existing PDF are added before the document's.
    private func nameOn(_ page: Page) -> String {
        if page.pageObj != nil {
            if readNumber == 0 {
                page.pdf.readGroupNames += 1
                readNumber = page.pdf.readGroupNames
            }
            return page.readResourceName("/Properties", "/OC", readNumber, self)
        }
        return page.resourceName("/Properties", "/OC", ocgNumber, [], objNumber)
    }

    // The document of this group, for merge to tell its own groups.
    var owner: PDF? {
        return document
    }

    // Adds this group to the objects of a PDF that was read, once for all the
    // pages of the same objects, and returns a reference to it. addObjects
    // lists it in the /OCProperties of the document; merge takes the
    // document's own group for it.
    func addToObjects(_ objects: inout [PDFobj]) -> [String] {
        if !Page.inObjects(readCopy, objects) {
            var hex = "<feff"
            for unit in (name ?? "").utf16 {
                let digits = String(unit, radix: 16)
                hex += String(repeating: "0", count: 4 - digits.count) + digits
            }
            hex += ">"
            let obj = PDFobj()
            obj.number = objects.count + 1
            obj.dict = ["<<", "/Type", "/OCG", "/Name", hex,
                    "/Usage", "<<", "/View", "<<", "/ViewState", visible ? "/ON" : "/OFF", ">>",
                    "/Print", "<<", "/PrintState", printable ? "/ON" : "/OFF", ">>",
                    "/Export", "<<", "/ExportState", exportable ? "/ON" : "/OFF", ">>", ">>", ">>"]
            obj.group = self
            objects.append(obj)
            readCopy = obj
        }
        return [String(readCopy!.number), "0", "R"]
    }
}   // End of OptionalContentGroup.swift
