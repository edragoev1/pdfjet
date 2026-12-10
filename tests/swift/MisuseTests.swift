/**
 * MisuseTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

/// A program that uses the API the wrong way has the misuse recorded, where
/// Java throws, and complete() then throws it, so no broken PDF is written.
@Suite struct MisuseTests {
    private let earlier = "The PDF was not completed because of an earlier error: "
    private let notWritable = "A coordinate, size or width is NaN, infinite or too large for a PDF."

    /// Returns the message complete() throws, or "" when it completes the PDF.
    private func completeMessage(_ pdf: PDF) -> String {
        do {
            try pdf.complete()
            return ""
        } catch {
            return TestSupport.message(error)
        }
    }

    @Test func aNumberThatIsNotFiniteOrTooLargeIsRefused() {
        let values: [Float] = [.nan, .infinity, -1e30, 2147483648]
        for bad in values {
            let pdf = TestSupport.newPDF()
            let page = Page(pdf, Letter.PORTRAIT)
            page.drawLine(10, 10, bad, 200)
            #expect(pdf.error == notWritable)
            // The number is written 0, so that the operator keeps its operands
            // and the content stream is valid syntax whatever the reader makes
            // of it, as in Go.
            #expect(TestSupport.content(page) == "10 782 m\n0 592 l\nS\n",
                    "\(TestSupport.content(page))")
            #expect(completeMessage(pdf) == earlier + notWritable)
        }
        let page = TestSupport.newPage()
        page.drawLine(0, 0, 100000000, 0)
        #expect(TestSupport.content(page).contains("100000000 792 l\n"), "\(TestSupport.content(page))")
        #expect(page.pdf.error == nil)
    }

    @Test func aNaNFontSizeIsRefused() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let page = Page(pdf, Letter.PORTRAIT)
        _ = font.setSize(.nan)
        TextLine(font, "Hello").setLocation(50, 50).drawOn(page)
        #expect(pdf.error == notWritable)
    }

    @Test func aDashPatternIsAnArrayAndAPhase() {
        let page = TestSupport.newPage()
        _ = page.setStrokeDashPattern("[] 0")
        _ = page.setStrokeDashPattern("[3 3] 0")
        _ = page.setStrokeDashPattern(" [2.5 .5 1]  0.5 ")
        #expect(TestSupport.content(page).hasSuffix(" [2.5 .5 1]  0.5  d\n"), "\(TestSupport.content(page))")
        #expect(page.pdf.error == nil)
        for bad in ["3 3", "[3 3]", "[a] 0", "[0 0] 0", "[-1 2] 0", "[3-3] 0", "[1.5.5] 0", "[3 3] 0 ET", ""] {
            let pdf = TestSupport.newPDF()
            let page2 = Page(pdf, Letter.PORTRAIT)
            _ = page2.setStrokeDashPattern(bad)
            #expect(pdf.error == "The dash pattern \"" + bad + "\" is not an array of non-negative numbers, " +
                    "not all zero, followed by a phase, such as \"[3 3] 0\".")
            #expect(TestSupport.content(page2) == "")
        }
    }

    @Test func aNegativePenWidthIsRefused() {
        let page = TestSupport.newPage()
        _ = page.setPenWidth(0)
        #expect(page.pdf.error == nil)
        _ = page.setPenWidth(-2)
        #expect(page.pdf.error == "The pen width cannot be negative.")
    }

    @Test func theGraphicsStatesMustBePaired() {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        page.restoreGraphicsState()
        #expect(pdf.error == "restoreGraphicsState was called without a matching saveGraphicsState.")
        #expect(TestSupport.content(page) == "")

        let pdf2 = TestSupport.newPDF()
        Page(pdf2, Letter.PORTRAIT).saveGraphicsState()
        _ = Page(pdf2, Letter.PORTRAIT)
        #expect(pdf2.error == "A page ends with a saveGraphicsState that has no restoreGraphicsState.")

        let pdf3 = TestSupport.newPDF()
        Page(pdf3, Letter.PORTRAIT).saveGraphicsState()
        #expect(completeMessage(pdf3) == "A page ends with a saveGraphicsState that has no restoreGraphicsState.")
    }

    @Test func theMarkedContentMustBePaired() {
        for compliance in [Compliance.PDF_1_7, Compliance.PDF_UA_1] {
            let pdf = PDF(OutputStream(toMemory: ()), compliance).setTitle("Test")
            let page = Page(pdf, Letter.PORTRAIT)
            page.addEMC()
            #expect(pdf.error == "addEMC was called without a matching addBDC or addArtifactBMC.")

            let pdf2 = PDF(OutputStream(toMemory: ()), compliance).setTitle("Test")
            Page(pdf2, Letter.PORTRAIT).addBDC(StructElem.P, "x", "x")
            #expect(completeMessage(pdf2) == "A page ends with an addBDC or addArtifactBMC that has no addEMC.")

            let pdf3 = PDF(OutputStream(toMemory: ()), compliance).setTitle("Test")
            let page3 = Page(pdf3, Letter.PORTRAIT)
            page3.addArtifactBMC()
            page3.addEMC()
            #expect(completeMessage(pdf3) == "")
        }
    }

    @Test func aWrittenPageCannotBeDrawnOn() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let page1 = Page(pdf, Letter.PORTRAIT)
        _ = Page(pdf, Letter.PORTRAIT)
        TextLine(font, "Late").setLocation(50, 50).drawOn(page1)
        let message = "The page was already written to the PDF: draw on a page before " +
                "creating the next page or completing the PDF."
        #expect(pdf.error == message)
        #expect(completeMessage(pdf) == earlier + message)
    }

    @Test func completeFinishesADocumentOnce() {
        let pdf = TestSupport.newPDF()
        _ = Page(pdf, Letter.PORTRAIT)
        #expect(completeMessage(pdf) == "")
        #expect(completeMessage(pdf) == "complete() was already called.")

        let pdf2 = TestSupport.newPDF()
        _ = Page(pdf2, Letter.PORTRAIT)
        #expect(completeMessage(pdf2) == "")
        _ = Page(pdf2, Letter.PORTRAIT)
        #expect(pdf2.error == "The PDF was already completed.")
    }

    @Test func aDocumentNeedsAPage() {
        #expect(completeMessage(TestSupport.newPDF()) == "A PDF needs at least one page.")
    }

    @Test func aPageIsAddedOnceAndToItsOwnDocument() {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT, Page.DETACHED)
        pdf.addPage(page)
        #expect(pdf.error == nil)
        pdf.addPage(page)
        #expect(pdf.error == "The page was already added to the PDF.")

        let pdf2 = TestSupport.newPDF()
        let pdf3 = TestSupport.newPDF()
        let foreign = Page(pdf3, Letter.PORTRAIT, Page.DETACHED)
        pdf2.addPage(foreign)
        #expect(pdf2.error == "The page belongs to another PDF.")
    }

    // A font of another PDF is refused and not changed: drawing it records no
    // glyph and no character in it; in Go, the race detector found 9 data
    // races when one font was drawn on 4 PDFs at once (review of 12 October
    // 2026, R23).
    @Test
    func aFontOfAnotherPDFIsNotChanged() throws {
        let other = TestSupport.newPDF()
        let font = try TestSupport.plexSans(other)
        let used = font.program!.used.bools()
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        TextLine(font, "Hello, world").setLocation(50, 50).drawOn(page)
        TextLine(font, "שלום عالم").setLocation(50, 80).drawOn(page)
        #expect(pdf.error == "The font belongs to another PDF.")
        #expect(font.program!.used.bools() == used)
        #expect(font.program!.chars.isEmpty)
    }

    @Test func fontsImagesStampsAndGroupsBelongToOneDocument() throws {
        let other = TestSupport.newPDF()

        let pdf1 = TestSupport.newPDF()
        let font = TestSupport.helvetica(other)
        TextLine(font, "Hello").setLocation(50, 50).drawOn(Page(pdf1, Letter.PORTRAIT))
        #expect(pdf1.error == "The font belongs to another PDF.")

        let pdf2 = TestSupport.newPDF()
        let image = try Image(other, TestSupport.open("tests/data/PngSuite/BASN2C08.PNG"))
        image.setLocation(50, 50).drawOn(Page(pdf2, Letter.PORTRAIT))
        #expect(pdf2.error == "The image belongs to another PDF.")

        let pdf3 = TestSupport.newPDF()
        let stamp = Stamp(other).setSize(50, 50)
        try stamp.complete()
        stamp.drawOn(Page(pdf3, Letter.PORTRAIT))
        #expect(pdf3.error == "The stamp belongs to another PDF.")

        let pdf4 = TestSupport.newPDF()
        Stamp(pdf4).setSize(50, 50).addFont(font)
        #expect(pdf4.error == "The font belongs to another PDF.")

        let pdf5 = TestSupport.newPDF()
        let group = OptionalContentGroup(other, "Layer")
        _ = group.add(Rect(0, 0, 1, 1))
        group.drawOn(Page(pdf5, Letter.PORTRAIT))
        #expect(pdf5.error == "The optional content group belongs to another PDF.")

        #expect(other.error == nil)
    }

    @Test func stampTextNeedsAFontAndAText() {
        let pdf = TestSupport.newPDF()
        _ = Stamp(pdf).setSize(100, 50).drawText(TextParameters().setText("Paid"))
        #expect(pdf.error == "Stamp text needs a font and a text.")

        let pdf2 = TestSupport.newPDF()
        _ = Stamp(pdf2).setSize(100, 50).drawText(TextParameters().setFont(TestSupport.helvetica(pdf2)))
        #expect(pdf2.error == "Stamp text needs a font and a text.")
    }

    @Test func aStampIsCompletedOnceBeforeItIsDrawn() throws {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        Stamp(pdf).setSize(50, 50).drawOn(page)
        #expect(pdf.error == "Call complete() on the stamp before drawing it.")

        let pdf2 = TestSupport.newPDF()
        let stamp2 = Stamp(pdf2).setSize(50, 50)
        try stamp2.complete()
        do {
            try stamp2.complete()
            Issue.record("complete() did not throw")
        } catch {
            #expect(TestSupport.message(error) == "complete() was already called on the stamp.")
        }

        let pdf3 = TestSupport.newPDF()
        let stamp3 = Stamp(pdf3).setSize(50, 50)
        try stamp3.complete()
        stamp3.drawRect(0, 0, 10, 10)
        #expect(pdf3.error == "The stamp was already completed.")
    }

    @Test func stampTextAddsItsFont() throws {
        let pdf = TestSupport.newPDF()
        Stamp(pdf).setSize(100, 50).drawText(TestSupport.helvetica(pdf), 12, 5, 20, "Paid")
        #expect(pdf.error == "A stamp draws text with an embedded font, not a core or CJK font.")

        let memory = MemoryPDF()
        let font = try Font(memory.pdf, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"))
        let stamp = Stamp(memory.pdf).setSize(100, 50)
        stamp.drawText(font, 12, 5, 20, "Paid")
        try stamp.complete()
        stamp.setLocation(50, 50).drawOn(Page(memory.pdf, Letter.PORTRAIT))
        try memory.pdf.complete()
        let raw = TestSupport.latin1(memory.bytes)
        #expect(raw.contains("/Font <<\n/F\(font.objNumber) \(font.objNumber) 0 R\n"))
    }

    @Test func encryptionAndComplianceComeBeforeTheContent() {
        let set = "Set the encryption before adding fonts, images or pages to the PDF."
        let setCompliance = "Set the compliance before adding fonts, images or pages to the PDF."

        let pdf = TestSupport.newPDF()
        _ = TestSupport.helvetica(pdf)
        _ = Encryption(pdf, Passwords(), Permissions())
        #expect(pdf.error == set)

        let pdf1 = TestSupport.newPDF()
        _ = TestSupport.helvetica(pdf1)
        _ = pdf1.setCompliance(Compliance.PDF_1_7)  // No change.
        #expect(pdf1.error == nil)
        _ = pdf1.setCompliance(Compliance.PDF_UA_1)
        #expect(pdf1.error == setCompliance)
        #expect(pdf1.getCompliance() == Compliance.PDF_1_7)

        let pdf2 = TestSupport.newPDF()
        _ = Page(pdf2, Letter.PORTRAIT, Page.DETACHED)
        _ = pdf2.setCompliance(Compliance.PDF_UA_1)
        #expect(pdf2.error == setCompliance)

        let pdf3 = TestSupport.newPDF()
        let encryption = Encryption(pdf3, Passwords(), Permissions())
        _ = TestSupport.helvetica(pdf3)
        _ = pdf3.setEncryption(encryption)
        #expect(pdf3.error == set)
    }

    @Test func aPageIsFromThreeTo14400PointsWideAndHigh() {
        let good = TestSupport.newPDF()
        _ = Page(good, PageSize(3, 3))
        _ = Page(good, PageSize(14400, 14400))
        #expect(good.error == nil)
        for bad in [PageSize(0, 0), PageSize(612, 2), PageSize(14401, 792), PageSize(.nan, 792)] {
            let pdf = TestSupport.newPDF()
            _ = Page(pdf, bad)
            #expect(pdf.error == "A page must be from 3 to 14400 points wide and high.")
        }
    }

    @Test func theXmpMetadataLeavesOutControlCharacters() throws {
        let memory = MemoryPDF(Compliance.PDF_UA_1)
        memory.pdf.setTitle("Test")
        _ = memory.pdf.setTitle("Report\u{01} 2026\u{FFFF} ")
        _ = Page(memory.pdf, Letter.PORTRAIT)
        try memory.pdf.complete()
        let raw = String(decoding: memory.bytes, as: UTF8.self)
        #expect(raw.contains("<rdf:li xml:lang=\"x-default\">Report 2026 </rdf:li>"))
    }

    @Test func aZeroSizeImageStampOrContainerDrawsNothing() throws {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        let image = try Image(pdf, TestSupport.open("tests/data/PngSuite/BASN2C08.PNG"))
        _ = image.scaleBy(0)
        image.setLocation(50, 50).drawOn(page)
        let stamp = Stamp(pdf).setSize(50, 50)
        try stamp.complete()
        stamp.scaleBy(0).setLocation(50, 50).drawOn(page)
        let container = Container(100, 100)
        _ = container.add(Rect(0, 0, 10, 10))
        _ = container.scaleBy(0).setLocation(50, 50).drawOn(page)
        #expect(!TestSupport.content(page).contains(" cm\n"), "\(TestSupport.content(page))")
        #expect(pdf.error == nil)
    }

    // The objects of a small PDF, as read(from:) returns them.
    private func existingObjects() throws -> [PDFobj] {
        let memory = MemoryPDF()
        TextLine(TestSupport.helvetica(memory.pdf), "Existing").setLocation(50, 50)
                .drawOn(Page(memory.pdf, Letter.PORTRAIT))
        try memory.pdf.complete()
        return try TestSupport.read(memory.bytes)
    }

    @Test func theObjectsOfAnExistingPdfComeBeforeTheContent() throws {
        let objects = try existingObjects()
        let message = "Add the objects of an existing PDF before fonts, images or pages "
                + "are added to the PDF: object 1 is already taken."

        let pdf = TestSupport.newPDF()
        _ = TestSupport.helvetica(pdf)      // Object 1, which the objects would replace.
        pdf.addResourceObjects(from: objects)
        #expect(pdf.error == message)
        #expect(completeMessage(pdf) == earlier + message)

        let pdf2 = TestSupport.newPDF()
        _ = TestSupport.helvetica(pdf2)
        do {
            try pdf2.addObjects(objects)
            Issue.record("addObjects did not throw")
        } catch {
            #expect(TestSupport.message(error) == message)
        }

        // An embedded font only reserves its number, written at complete():
        // the objects could take it too (the review of 9 October 2026).
        let pdf3 = TestSupport.newPDF()
        _ = try Font(pdf3, TestSupport.open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"))
        do {
            try pdf3.addObjects(objects)
            Issue.record("addObjects after an embedded font did not throw")
        } catch {
            #expect(TestSupport.message(error) == message)
        }

        // The objects first, and the font after them.
        let pdf4 = TestSupport.newPDF()
        pdf4.addResourceObjects(from: objects)
        _ = TestSupport.helvetica(pdf4)
        _ = Page(pdf4, Letter.PORTRAIT)
        try pdf4.complete()
    }

    @Test func theObjectsOfAnExistingPdfCannotBeAddedToAnEncryptedPdf() throws {
        let objects = try existingObjects()
        let pdf = TestSupport.newPDF()
        _ = pdf.setEncryption(Encryption(pdf, Passwords(), Permissions()))
        pdf.addResourceObjects(from: objects)
        let message = "The objects of an existing PDF cannot be added to an encrypted PDF."
        #expect(pdf.error == message)
        #expect(completeMessage(pdf) == earlier + message)
    }

    @Test func aPdfACannotBeEncrypted() throws {
        let pdf = MemoryPDF(Compliance.PDF_A_2B).pdf
        _ = pdf.setEncryption(Encryption(pdf, Passwords(), Permissions()))
        #expect(pdf.error == "A PDF/A document cannot be encrypted.")
        #expect(completeMessage(pdf) == earlier + "A PDF/A document cannot be encrypted.")

        // Nor one that is PDF/UA too
        let both = MemoryPDF(Compliance.PDF_A_3A_UA_1).pdf
        _ = both.setEncryption(Encryption(both, Passwords(), Permissions()))
        #expect(both.error == "A PDF/A document cannot be encrypted.")

        // A PDF/UA document can be.
        let ua = MemoryPDF(Compliance.PDF_UA_1).pdf
        _ = ua.setEncryption(Encryption(ua, Passwords(), Permissions()))
        #expect(ua.error == nil)
    }

    // Set after the encryption, a PDF/A compliance is refused for what it is,
    // and another compliance for the order, since the encryption is written
    // for it.
    @Test func theComplianceIsSetBeforeTheEncryption() throws {
        let pdf = TestSupport.newPDF()
        _ = pdf.setEncryption(Encryption(pdf, Passwords(), Permissions()))
        _ = pdf.setCompliance(Compliance.PDF_A_2B)
        #expect(pdf.error == "A PDF/A document cannot be encrypted.")

        let ua = TestSupport.newPDF()
        _ = ua.setEncryption(Encryption(ua, Passwords(), Permissions()))
        _ = ua.setCompliance(Compliance.PDF_UA_1)
        #expect(ua.error == "Set the compliance before the encryption, which is written for it.")
    }

    // Java throws from complete() for a number found while the page tree is
    // written; Swift used to return and leave a broken PDF.
    @Test func aNumberThatIsNotWritableInThePageTreeIsThrownByComplete() {
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, Letter.PORTRAIT)
        _ = page.setCropBox(0, 0, .nan, 100)
        #expect(completeMessage(pdf) == notWritable)
    }

    // The first page of a big table is a page of its PDF: one of another PDF
    // was drawn on, its mistakes recorded on the other (review of 17 October 2026)
    @Test func aBigTableStartsOnlyOnAPageOfItsPDF() {
        let pdf = TestSupport.newPDF()
        let font = TestSupport.helvetica(pdf)
        let other = TestSupport.newPDF()
        let foreign = Page(other, Letter.PORTRAIT)
        _ = BigTable(pdf, font, font, Letter.PORTRAIT).setFirstPage(foreign, 100)
        #expect(pdf.error == "The page belongs to another PDF.")
    }

    // The numbers of a /MediaBox are in decimal, as in the four ports: Java
    // read 595f and hex, and Go and Swift hex (review of 17 October 2026)
    @Test func theNumbersOfAMediaBoxAreInDecimal() {
        for width in ["595f", "0x253p0", "595d"] {
            let page = PDFobj()
            page.dict = ["<<", "/Type", "/Page", "/MediaBox", "[", "0", "0", width, "842", "]", ">>"]
            #expect(page.getPageSize().getWidth() == Letter.PORTRAIT.getWidth(), "\(width)")
        }
    }

    // A number in decimal, as the four ports read one of an image object or of
    // a /MediaBox (review of 17 October 2026)
    @Test func aDecimalNumber() {
        for text in ["1", "-1.5", ".5", "5.", "1e3", "1E-3", "+.5e+2", "0012"] {
            #expect(Util.isDecimalNumber(text), "\(text)")
        }
        for text in ["", "+", ".", "-.", "e3", "1e", "1e+", "0x10", "1f", " 1", "1 ", "1_0", "inf", "NaN", "1.2.3"] {
            #expect(!Util.isDecimalNumber(text), "\(text)")
        }
    }

    // NaN and absurd sizes are the port's error, not a hang or a crash (the review
    // of 30 October 2026, G6 to G8).
    @Test func naNAndAbsurdSizesAreRefused() {
        var pdf = TestSupport.newPDF()
        let frame = TextFrame(TestSupport.helvetica(pdf), ["Hello frame text"]).setWidth(120).setHeight(200)
        frame.setLocation(.nan, .nan)
        while frame.hasMoreText() {
            frame.drawOn(Page(pdf, Letter.PORTRAIT))
        }
        #expect(pdf.error == "The text frame's location and size must be numbers, not NaN or infinite.")

        pdf = TestSupport.newPDF()
        var font = TestSupport.helvetica(pdf)
        BarChart(font, font).setCategories("a").addSeries("one", [1]).setFractionDigits(1 << 30)
                .drawOn(Page(pdf, Letter.PORTRAIT))
        #expect(pdf.error == "The fraction digits of a chart are at most 100.")

        pdf = TestSupport.newPDF()
        font = TestSupport.helvetica(pdf)
        SimpleBarChart(font, font).add("a", 1).setFractionDigits(1 << 30).drawOn(Page(pdf, Letter.PORTRAIT))
        #expect(pdf.error == "The fraction digits of a chart are at most 100.")

        for size: Float in [.nan, .infinity, 1e30] {
            pdf = TestSupport.newPDF()
            font = TestSupport.helvetica(pdf)
            SimpleLineChart(font, font).setSize(size, size).setCategories("a", "b")
                    .addLine("one", [1, 2]).drawOn(Page(pdf, Letter.PORTRAIT))
            #expect(pdf.error == notWritable)
        }
    }

    // An annotation drawn on a page read from a PDF was lost without a word,
    // as the page keeps its own /Annots (9.2.4).
    @Test func anAnnotationOnAPageReadFromAPDFIsRefused() throws {
        let objects = try TestSupport.read(TestSupport.pdfWithObjects([
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"]))
        let pdf = TestSupport.newPDF()
        let page = Page(pdf, pdf.getPageObjects(from: objects)[0])
        let note = TextAnnotation()
        _ = note.setLocation(70, 70)
        _ = note.setSize(24, 24)
        _ = note.setContents("A note")
        _ = note.drawOn(page)
        let message = "A page read from a PDF cannot take annotations, links or attached files: "
                + "PDFjet draws on such a page, and keeps the annotations it has."
        #expect(pdf.error == message)
        #expect(completeMessage(pdf) == earlier + message)
    }
}
