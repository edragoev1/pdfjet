/**
 * PageForm.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// A form XObject of what an SVG image draws apart from its page: a group a
/// mask fades, the mask of it, and a stroke or a text of a gradient; or a tiling
/// pattern, which is written as one. It is
/// drawn in the coordinates of the page, and names its own resources, as PDF/A
/// asks. On a page that was read it is added to the objects at complete.
final class PageForm {
    var n = 0               // The number of its object, or on a page that was read of its name
    let bbox: String
    let group: String       // The color space of its transparency group, or "" for a form that is none
    let tiling: String      // Of a tiling pattern, which is no form: its steps and its matrix
    private var content: [UInt8]
    private let resources: [Page.ReadResource]
    private var object: PDFobj?     // On a page that was read, once it is added to the objects

    init(_ bbox: String, _ group: String, _ tiling: String, _ content: [UInt8], _ resources: [Page.ReadResource]) {
        self.bbox = bbox
        self.group = group
        self.tiling = tiling
        self.content = content
        self.resources = resources
    }

    // Writes the form to the document.
    func write(_ pdf: PDF) {
        var stream = content
        if pdf.contentStreamsCompression {
            var compressed = [UInt8]()
            FlateEncode(&compressed, stream, pdf.flateMemory)
            stream = compressed
        }
        stream = pdf.encrypted(stream)
        pdf.newObj()
        pdf.append(entries { resource in
            if let font = resource.source as? Font {
                return [String(font.objNumber), "0", "R"]
            }
            if resource.number != 0 {
                return [String(resource.number), "0", "R"]
            }
            return resource.value
        }.joined(separator: " "))
        if pdf.contentStreamsCompression {
            pdf.append(" /Filter /FlateDecode")
        }
        pdf.append(" /Length ")
        pdf.append(stream.count)
        pdf.append(" >>\nstream\n")
        pdf.append(stream)
        pdf.append("\nendstream\n")
        pdf.endObj()
        n = pdf.getObjNumber()
        content = []        // Written: it is the key of the form still
    }

    // Returns the dictionary of the form up to its filter and its length, each
    // of its resources the value given for it.
    private func entries(_ value: (Page.ReadResource) -> [String]) -> [String] {
        var dict = ["<<", "/Type", "/XObject", "/Subtype", "/Form"]
        if !tiling.isEmpty {
            dict = ["<<", "/Type", "/Pattern", "/PatternType", "1", "/PaintType", "1", "/TilingType", "1"]
            dict += tiling.split(separator: " ", omittingEmptySubsequences: false).map(String.init)
        }
        dict += ["/BBox", "["]
        dict += bbox.split(separator: " ", omittingEmptySubsequences: false).map(String.init)
        dict.append("]")
        if !group.isEmpty {
            dict += ["/Group", "<<", "/S", "/Transparency", "/CS"]
            dict += group.split(separator: " ").map(String.init)
            dict += [">>"]
        }
        dict += ["/Resources", "<<"]
        for category in ["/ExtGState", "/Font", "/Pattern", "/Shading", "/XObject"] {
            var found = false
            for resource in resources where resource.category == category {
                if !found {
                    dict += [category, "<<"]
                    found = true
                }
                dict.append(resource.name)
                dict += value(resource)
            }
            if found {
                dict.append(">>")
            }
        }
        dict.append(">>")
        return dict
    }

    // Adds the form, and what it draws with, to the objects of a PDF that was
    // read, once for all the pages of the same objects, and returns a reference
    // to it.
    func addToObjects(_ page: Page, _ objects: inout [PDFobj]) -> [String] {
        if let object = object, Page.inObjects(object, objects) {
            return [String(object.number), "0", "R"]
        }
        var dict = entries { page.addReadResource($0, &objects) }
        var stream = content
        if page.pdf.contentStreamsCompression {
            var compressed = [UInt8]()
            FlateEncode(&compressed, stream, page.pdf.flateMemory)
            stream = compressed
            dict += ["/Filter", "/FlateDecode"]
        }
        dict += ["/Length", String(stream.count), ">>"]
        let obj = PDFobj()
        obj.number = objects.count + 1
        obj.dict = dict
        obj.stream = stream
        objects.append(obj)
        object = obj
        return [String(obj.number), "0", "R"]
    }

    // Returns the graphics state whose soft mask is the form of the number: its
    // luminosity, or its alpha.
    static func maskEntries(_ number: String, _ alpha: Bool) -> [String] {
        return ["<<", "/Type", "/ExtGState", "/SMask", "<<", "/Type", "/Mask", "/S", alpha ? "/Alpha" : "/Luminosity",
                "/G", number, "0", "R", ">>", ">>"]
    }
}

/// A form being drawn, and what its page has meanwhile.
final class FormDrawing {
    let outer: FormDrawing?
    var buf: [UInt8]
    let renderingModeSet: Bool
    var resources = [Page.ReadResource]()
    var names = Set<String>()       // Those of the resources

    init(_ outer: FormDrawing?, _ buf: [UInt8], _ renderingModeSet: Bool) {
        self.outer = outer
        self.buf = buf
        self.renderingModeSet = renderingModeSet
    }
}

extension Page {
    // Draws what follows in a form, until endForm. The form sets all it draws
    // with: the graphics state the group of a soft mask starts with is not one a
    // reader can be relied on for.
    final func beginForm() {
        form = FormDrawing(form, buf, renderingModeSet)
        buf = []
        renderingModeSet = true
        saveGraphicsState()
        brushColorWritten = false
        penColorWritten = false
        penWidthWritten = false
        writtenFont = nil
        append("[] 0 d\n0 J\n0 j\n4 M\n")
    }

    // Returns the form drawn since beginForm, one for each content however often
    // it is drawn: its bounding box on the page, and the color space of its
    // transparency group, or "" for none.
    final func endForm(_ box: [Float], _ group: String) -> PageForm {
        var bbox = [UInt8]()
        bbox.reserveCapacity(64)
        Page.appendNumbers(box[...], &bbox)
        return endForm(String(decoding: bbox, as: UTF8.self), group, "")
    }

    // Returns the tiling pattern whose tile was drawn since beginForm: its
    // bounding box, how far one tile is from the next, across and up, and the
    // matrix from its space to that of the form it is the color in.
    final func endTiling(_ bbox: [Float], _ steps: [Float], _ matrix: [Float]) -> PageForm {
        func precise(_ value: Float) -> String {
            return String(decoding: FastFloat.toPreciseByteArray(value), as: UTF8.self)
        }
        var numbers = [UInt8]()
        Page.appendMatrix(matrix, &numbers)
        let tiling = "/XStep " + precise(steps[0]) + " /YStep " + precise(steps[1])
                + " /Matrix [ " + String(decoding: numbers, as: UTF8.self) + " ]"
        return endForm(bbox.map(precise).joined(separator: " "), "", tiling)
    }

    // Appends the numbers, a space between them.
    static func appendNumbers(_ numbers: ArraySlice<Float>, _ buf: inout [UInt8]) {
        for (i, v) in numbers.enumerated() {
            if i > 0 {
                buf.append(UInt8(ascii: " "))
            }
            FastFloat.append(v, to: &buf)
        }
    }

    // Appends the six numbers of a matrix: what it scales and turns by in more
    // decimals than what it moves by.
    static func appendMatrix(_ matrix: [Float], _ buf: inout [UInt8]) {
        for v in matrix[..<4] {
            buf.append(contentsOf: FastFloat.toPreciseByteArray(v))
            buf.append(UInt8(ascii: " "))
        }
        appendNumbers(matrix[4...], &buf)
    }

    // Ends the form being drawn.
    private func endForm(_ bbox: String, _ group: String, _ tiling: String) -> PageForm {
        restoreGraphicsState()
        let drawing = form!
        let content = buf
        // The buffer of the page is its own again, not copied by the next append
        buf = drawing.buf
        drawing.buf = []
        renderingModeSet = drawing.renderingModeSet
        form = drawing.outer
        let pdf = self.pdf
        // The names of a page that was read are raised by a number of its own
        let base = (pageObj != nil) ? resourceBase : -1
        let key = Array("\(base)\n\(bbox)\n\(group)\(tiling)\n".utf8) + content
        if let made = pdf.forms[key] {
            return made
        }
        let made = PageForm(bbox, group, tiling, content, drawing.resources)
        if pageObj != nil {
            pdf.readStamps += 1     // Named among the stamps
            made.n = pdf.readStamps
        } else {
            made.write(pdf)
            if tiling.isEmpty {
                pdf.formNumbers.append(made.n)
            }
        }
        pdf.forms[key] = made
        return made
    }

    // Draws the form on the page, or in the form being drawn.
    final func drawForm(_ form: PageForm) {
        if pageObj != nil {
            append(readResourceName("/XObject", "/Fm", form.n, form))
        } else {
            append(resourceName("/XObject", "/Fm", form.n, [], form.n))
        }
        append(" Do\n")
    }

    // Fades what is drawn next by the form: by its luminosity, or by its alpha.
    final func setFormMask(_ form: PageForm, _ alpha: Bool) {
        let pdf = self.pdf
        let key = PageForm.maskEntries(String(form.n), alpha).joined(separator: " ")
        if pageObj != nil {
            var mask = pdf.readSoftMasks[key]
            if mask == nil {
                mask = ReadSoftMask(pdf.readSoftMasks.count + 1, form, alpha)
                pdf.readSoftMasks[key] = mask
            }
            append(readResourceName("/ExtGState", "/SM", mask!.n, mask!))
        } else {
            var n = pdf.softMasks[key]
            if n == nil {
                pdf.newObj()
                pdf.append(key)
                pdf.append("\n")
                pdf.endObj()
                n = pdf.getObjNumber()
                pdf.softMasks[key] = n
            }
            append(resourceName("/ExtGState", "/SM", n!, [], n!))
        }
        append(" gs\n")
    }

    // Sets the color of the fill, or of the stroke, in the form being drawn to
    // the tiling pattern.
    final func setTiling(_ tiling: PageForm, _ stroke: Bool) {
        if pageObj != nil {
            appendPattern(readResourceName("/Pattern", "/T", tiling.n, tiling), stroke)
        } else {
            appendPattern(resourceName("/Pattern", "/T", tiling.n, [], tiling.n), stroke)
        }
    }

    // Sets the color of the fill, or of the stroke, in the form being drawn to
    // the shading of the entries, by the matrix to the coordinates of the page,
    // its six numbers written. A pattern is in the coordinates of the form it is
    // a resource of, those of the page transformed or not, where a pattern on
    // the page would not move with the page.
    final func setPattern(_ shading: String, _ matrix: String, _ stroke: Bool) {
        let entries = "/Type /Pattern /PatternType 2 /Matrix [ " + matrix + " ] /Shading << " + shading + " >>"
        var n = pdf.patterns[entries]
        if n == nil {
            n = pdf.patterns.count + 1
            pdf.patterns[entries] = n
        }
        let value = ["<<"] + entries.split(separator: " ", omittingEmptySubsequences: false).map(String.init) + [">>"]
        appendPattern(resourceName("/Pattern", "/P", n!, value, 0), stroke)
    }

    // Sets the color of the fill, or of the stroke, to the pattern of the name.
    private func appendPattern(_ name: String, _ stroke: Bool) {
        if stroke {
            append("/Pattern CS\n" + name + " SCN\n")
            penColorWritten = false
        } else {
            append("/Pattern cs\n" + name + " scn\n")
            brushColorWritten = false
        }
    }
}   // End of PageForm.swift
