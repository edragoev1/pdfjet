/**
 * BundledFonts.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// The fonts PDFjet carries, in resources/fonts, each family in a folder of
/// its name, with its license: IBM Plex Sans and Serif, from Thin to Bold,
/// and Cascadia Mono, from Light to Bold, as .otf, upright and
/// italic, and Arimo, Tinos and Cousine, Regular and Bold, upright and italic,
/// as wide as Helvetica, Times and Courier, for every European language, in
/// Latin, Greek and Cyrillic, and PDFjetSymbols, the characters of Symbol and
/// ZapfDingbats; and, in
/// resources/fonts/world, IBM Plex Sans Arabic, Devanagari, Hebrew and Thai, Thin to
/// Bold, and IBM Plex Sans JP, KR, SC and TC, Regular, SemiBold and Bold, as
/// .otf. All are under the SIL Open Font License 1.1. A path to one of them,
/// such as fonts/IBMPlexSans/IBMPlexSans-Regular.otf, the constants of the
/// font structs, is read, when there is no such file, from the folder
/// resources/fonts of the working directory, or else from the resource
/// bundle of the module PDFjetFonts, which PDFjet depends on, or of the
/// product PDFjetFontsWorld for the fonts of resources/fonts/world, and the
/// text of an SVG image is drawn in them unless a font is set.
///
/// The library does not depend on PDFjetFontsWorld, so that an app carries
/// the 52 MB of those fonts only when its developer adds that product (the
/// owner, 30 October 2026). Swift has no code run on import, so PDFjet finds
/// the bundle by its name, which SwiftPM gives it, PackageName_TargetName:
/// from the command line, PDFjet_PDFjetFontsWorld.bundle, or .resources on
/// Linux with the native build system, beside the executable; in an app that
/// Xcode builds, PDFjet_PDFjetFontsWorld.bundle among the resources of the
/// app, or of the framework that links PDFjet. Those are the places the
/// bundle's own accessor, Bundle.module, looks in, so the bundle is found
/// where the module would find it, and the developer writes no code. So is
/// the bundle of PDFjetFonts: Bundle.module stops the process when its bundle
/// is missing, as for an executable copied alone, where a font path that is no
/// file is to be an error.
enum BundledFonts {
    // Where the fonts are on disk: the folder resources/fonts of the working
    // directory, as in the repository and the packages of the releases.
    static let FOLDER = "resources/fonts/"

    // The families of the fonts of resources/fonts/world and the product
    // PDFjetFontsWorld, apart from the European ones, as they are about 52
    // MB, and the files of the faces of each that PDFjet carries, all .otf.
    private static let worldFaces: [String: [String]] = {
        var faces = [String: [String]]()
        for family in ["IBMPlexSansJP", "IBMPlexSansKR", "IBMPlexSansSC", "IBMPlexSansTC"] {
            faces[family] = ["Regular", "SemiBold", "Bold"].map { family + "-" + $0 + ".otf" }
        }
        for family in ["IBMPlexSansArabic", "IBMPlexSansHebrew", "IBMPlexSansThai"] {
            faces[family] = ["Thin", "Light", "Text", "Regular", "Medium", "SemiBold", "Bold"].map {
                family + "-" + $0 + ".otf"
            }
        }
        // Noto Sans of the scripts TextBlock shapes, Regular and Bold
        for family in [
                "NotoSansBengali", "NotoSansDevanagari", "NotoSansGujarati", "NotoSansGurmukhi", "NotoSansKannada",
                        "NotoSansKhmer", "NotoSansLao", "NotoSansMalayalam", "NotoSansMyanmar", "NotoSansOriya",
                        "NotoSansSinhala", "NotoSansTamil", "NotoSansTelugu"] {
            faces[family] = [family + "-Regular.otf", family + "-Bold.otf"]
        }
        return faces
    }()

    // The names SwiftPM gives the resource bundle of the target
    // PDFjetFontsWorld of the package PDFjet, on Apple's systems and on Linux.
    private static let worldBundleNames = ["PDFjet_PDFjetFontsWorld.bundle", "PDFjet_PDFjetFontsWorld.resources"]

    // The names SwiftPM gives the resource bundle of the target PDFjetFonts.
    static let bundleNames = ["PDFjet_PDFjetFonts.bundle", "PDFjet_PDFjetFonts.resources"]

    // The resource bundle of the European fonts, of the module PDFjetFonts,
    // which PDFjet depends on, or nil when the program was moved without it,
    // found once.
    static let bundle: Bundle? = findBundle(bundleNames)

    // The resource bundle of the product PDFjetFontsWorld, or nil when the
    // program was built without it, found once.
    static let worldBundle: Bundle? = findBundle(worldBundleNames)

    // Looks for a bundle of one of the names where SwiftPM and Xcode put it.
    static func findBundle(_ names: [String]) -> Bundle? {
        var folders = [URL]()
        if let url = Bundle.main.resourceURL {
            folders.append(url)
        }
        folders.append(Bundle.main.bundleURL)
        if let url = Bundle.main.executableURL {
            folders.append(url.deletingLastPathComponent())
        }
        // The framework or the test bundle that has PDFjet, and the folder it
        // is in, as for the tests on macOS
        for other in [Bundle(for: BundleFinder.self)] + Bundle.allBundles + Bundle.allFrameworks {
            if let url = other.resourceURL {
                folders.append(url)
            }
            folders.append(other.bundleURL)
            folders.append(other.bundleURL.deletingLastPathComponent())
        }
        for folder in folders {
            for name in names {
                let url = folder.appendingPathComponent(name)
                if FileManager.default.fileExists(atPath: url.path), let bundle = Bundle(url: url) {
                    return bundle
                }
            }
        }
        return nil
    }

    // The line of the product PDFjetFontsWorld for Package.swift.
    static let WORLD_PRODUCT = ".product(name: \"PDFjetFontsWorld\", package: \"pdfjet\")"

    // What the fonts of the product PDFjetFontsWorld are for.
    static let WORLD_SCRIPTS =
            "with PDFjet's fonts for Chinese, Japanese, Korean, Arabic, Hebrew, Thai, the Indic scripts, Sinhala, Khmer, Lao and Myanmar"

    // Returns the name of a font under resources/fonts, Family/File, of a
    // path to it, such as fonts/IBMPlexSans/IBMPlexSans-Regular.otf: its
    // last two parts.
    static func nameOf(_ fontPath: String) -> String? {
        let path = fontPath.replacingOccurrences(of: "\\", with: "/")
        guard let file = path.range(of: "/", options: .backwards), file.lowerBound > path.startIndex else {
            return nil
        }
        if let family = path.range(of: "/", options: .backwards, range: path.startIndex..<file.lowerBound) {
            return String(path[family.upperBound...])
        }
        return path
    }

    // Returns the family of a name, Family/File, if it is one of the
    // families of resources/fonts/world, or nil.
    private static func worldFamilyOf(_ name: String) -> String? {
        guard let family = name.split(separator: "/", maxSplits: 1, omittingEmptySubsequences: false)
                .first.map(String.init), worldFaces[family] != nil else {
            return nil
        }
        return family
    }

    // Returns the name of a family as people write it, such as IBM Plex Sans
    // Arabic of IBMPlexSansArabic.
    static func familyName(_ family: String) -> String {
        var name = family.hasPrefix("Noto")
                ? "Noto " + family.dropFirst("Noto".count)
                : "IBM Plex " + family.dropFirst("IBMPlex".count)
        if let sans = name.range(of: "Sans"), sans.upperBound < name.endIndex {
            name.insert(" ", at: sans.upperBound)
        }
        return name
    }

    // Returns the path of a font under resources/fonts by its name,
    // Family/File: the name, or world/ and the name for a font of
    // resources/fonts/world, such as world/IBMPlexSansJP/IBMPlexSansJP-Regular.otf.
    static func folderPathOf(_ name: String) -> String {
        return (worldFamilyOf(name) != nil) ? "world/" + name : name
    }

    // Returns the URL of the font of the path that PDFjet carries, or nil:
    // in the folder resources/fonts, or else in the bundle of PDFjetFonts,
    // or of PDFjetFontsWorld for a font of resources/fonts/world.
    static func url(_ fontPath: String, _ folder: String = FOLDER,
            _ bundle: Bundle? = BundledFonts.bundle, _ worldBundle: Bundle? = BundledFonts.worldBundle) -> URL? {
        guard let name = nameOf(fontPath), !name.contains(".."), !name.hasPrefix("/") else {
            return nil
        }
        return url(name: name, folder, bundle, worldBundle)
    }

    // Returns what to write for a .ttf of a font that PDFjet carries as .otf,
    // such as fonts/CascadiaMono/CascadiaMono-Regular.ttf, which is not a
    // file: the .otf path, or its constant; nil for any other path. PDFjet
    // never reads one file for another: the path names the file it reads.
    static func otfInstead(_ fontPath: String) -> String? {
        guard let name = nameOf(fontPath), name.hasSuffix(".ttf") else {
            return nil
        }
        let otf = String(name.dropLast(".ttf".count)) + ".otf"
        guard isCarried(otf), let slash = otf.firstIndex(of: "/") else {
            return nil
        }
        let family = String(otf[..<slash])
        let style = String(otf.dropFirst(family.count + 1 + family.count + 1).dropLast(".otf".count))
        return "No bundled font " + fontPath + "; PDFjet carries it as fonts/" + otf
                + " (or use the constant " + family + "." + style + ")."
    }

    // Tells if PDFjet carries the font of the name, Family/File, such as
    // IBMPlexSans/IBMPlexSans-Regular.otf, whether or not it is installed.
    static func isCarried(_ name: String) -> Bool {
        guard let slash = name.firstIndex(of: "/") else {
            return false
        }
        let family = String(name[..<slash])
        let file = String(name[name.index(after: slash)...])
        if let faces = worldFaces[family] {
            return faces.contains(file)
        }
        for (f, carried) in families.enumerated() where carried == family {
            for style in styles[f] {
                let italic = (style == "Regular") ? "Italic" : style + "Italic"
                if file == family + "-" + style + ".otf" || file == family + "-" + italic + ".otf" {
                    return true
                }
            }
        }
        return false
    }

    // Returns the URL of the font of the name, Family/File, as url does, or nil.
    private static func url(name: String, _ folder: String, _ bundle: Bundle?, _ worldBundle: Bundle?) -> URL? {
        let file = folder + folderPathOf(name)
        var isDirectory: ObjCBool = false
        if FileManager.default.fileExists(atPath: file, isDirectory: &isDirectory), !isDirectory.boolValue {
            return URL(fileURLWithPath: file)
        }
        // The bundle has the files of the family folders side by side, as
        // .process puts them, each font's name its own, and Arimo, Tinos,
        // Cousine and PDFjetSymbols in folders of their own, as .copy puts them
        guard let bundle = (worldFamilyOf(name) != nil) ? worldBundle : bundle,
                let slash = name.firstIndex(of: "/") else {
            return nil
        }
        let base = String(name[name.index(after: slash)...]) as NSString
        return bundle.url(forResource: base.deletingPathExtension, withExtension: base.pathExtension)
                ?? bundle.url(forResource: base.deletingPathExtension, withExtension: base.pathExtension,
                        subdirectory: String(name[..<slash]))
    }

    // Returns what to do when the font of the path is one of the fonts of
    // resources/fonts/world that PDFjet carries, which is in neither that
    // folder nor the program, or nil for any other font: add the product
    // PDFjetFontsWorld.
    static func worldMissing(_ fontPath: String) -> String? {
        guard let name = nameOf(fontPath), let family = worldFamilyOf(name), let faces = worldFaces[family] else {
            return nil
        }
        let file = String(name.dropFirst(family.count + 1))
        guard faces.contains(file) else {
            return nil
        }
        return fontPath + " is not a file, nor in resources/fonts/world. " + familyName(family)
                + " is in the product PDFjetFontsWorld, " + WORLD_SCRIPTS
                + ": add it to the dependencies of your target in Package.swift, " + WORLD_PRODUCT
    }

    static let SANS = 0
    static let SERIF = 1
    static let MONO = 2
    static let ARIMO = 3        // For Helvetica and Arial, as wide
    static let TINOS = 4        // For Times and Times New Roman
    static let COUSINE = 5      // For Courier and Courier New
    private static let families = ["IBMPlexSans", "IBMPlexSerif", "CascadiaMono", "Arimo", "Tinos", "Cousine"]
    // The CSS weights the faces of each family stand for, and their styles.
    // Cascadia Mono's strokes are heavier than IBM Plex Sans's at the same
    // weight: its SemiLight is as thick as Plex Sans Regular, so it stands
    // for 400, and its Regular for 500, as in PDFjet Forms (the owner, 29
    // October 2026); its SemiBold and Bold match Plex Sans's as they are.
    private static let weights: [[Int]] = [
        [100, 300, 400, 450, 500, 600, 700],
        [100, 300, 400, 450, 500, 600, 700],
        [300, 400, 500, 600, 700],
        [400, 700],
        [400, 700],
        [400, 700],
    ]
    private static let styles: [[String]] = [
        ["Thin", "Light", "Regular", "Text", "Medium", "SemiBold", "Bold"],
        ["Thin", "Light", "Regular", "Text", "Medium", "SemiBold", "Bold"],
        ["Light", "SemiLight", "Regular", "SemiBold", "Bold"],
        ["Regular", "Bold"],
        ["Regular", "Bold"],
        ["Regular", "Bold"],
    ]

    /// Returns the name of a face of an SVG family, Family/File: the weight
    /// CSS matches to the one asked for among those the family has, and
    /// italic or upright.
    static func fileName(_ family: Int, _ weight: Int, _ italic: Bool) -> String {
        let w = match(weights[family], weight)
        var style = "Regular"
        for (i, faceWeight) in weights[family].enumerated() where faceWeight == w {
            style = styles[family][i]
        }
        if italic {
            style = (style == "Regular") ? "Italic" : style + "Italic"
        }
        return families[family] + "/" + families[family] + "-" + style + ".otf"
    }

    /// Returns the weight CSS matches to the one asked for, of the weights a
    /// family has in order (CSS Fonts 4, 5.2): that weight; from 400 to 500,
    /// the weights up to 500, then the lighter ones, then the heavier ones;
    /// below 400, the lighter ones, then the heavier ones; above 500, the
    /// heavier ones, then the lighter ones; each nearest first.
    static func match(_ weights: [Int], _ weight: Int) -> Int {
        var lighter = -1    // The nearest lighter weight
        var heavier = -1    // The nearest heavier weight
        var upTo500 = -1    // The nearest heavier weight up to 500
        for w in weights {
            if w == weight {
                return w
            } else if w < weight {
                lighter = w
            } else if heavier < 0 {
                heavier = w
            }
            if w > weight && w <= 500 && upTo500 < 0 {
                upTo500 = w
            }
        }
        if weight >= 400 && weight <= 500 && upTo500 >= 0 {
            return upTo500
        }
        if weight <= 500 {
            return (lighter >= 0) ? lighter : heavier
        }
        return (heavier >= 0) ? heavier : lighter
    }

    /// Returns the face for the document, read once for it, or nil when it is
    /// neither in resources/fonts nor in the bundle of PDFjetFonts, which
    /// PDFjet depends on.
    static func get(_ pdf: PDF, _ family: Int, _ weight: Int, _ italic: Bool) -> Font? {
        let name = fileName(family, weight, italic)
        if let font = pdf.bundledFonts[name] {
            return font
        }
        guard let url = url(name), let stream = InputStream(url: url) else {
            return nil
        }
        defer { stream.close() }
        let font: Font
        do {
            font = try Font(pdf, stream)
        } catch {
            // A file of the module that cannot be read is a library built
            // wrong; it is drawn in Helvetica, and the document says why
            pdf.fail("Reading the font " + name + ": \(error)")
            return nil
        }
        font.setKernPairs(true)     // As a browser draws a text
        pdf.bundledFonts[name] = font
        return font
    }

    /// Returns the family of a font-family list of an SVG file: the first of
    /// its names that PDFjet knows, as serif, monospace or sans-serif, and
    /// sans-serif for none.
    static func familyOf(_ fontFamily: String) -> Int {
        for part in fontFamily.unicodeScalars.split(separator: ",", omittingEmptySubsequences: false) {
            var name = Array(SVGState.toLower(SVGState.trimSpace(SVGState.string(part))).unicodeScalars)
            if name.count >= 2 && (name[0] == "\"" || name[0] == "'") && name[name.count - 1] == name[0] {
                name = Array(SVGState.trimSpace(SVGState.string(name[1..<(name.count - 1)])).unicodeScalars)
            }
            for (i, known) in names.enumerated() where known.contains(
                    where: { $0.unicodeScalars.elementsEqual(name) }) {
                return i
            }
        }
        return SANS
    }

    // The names of the fonts of each family, in lower case: the generic one and
    // those that systems and charts name most, and the fonts that Arimo, Tinos
    // and Cousine are as wide as.
    private static let names: [[String]] = [
        ["sans-serif", "system-ui", "-apple-system", "blinkmacsystemfont",
                "segoe ui", "roboto", "verdana", "tahoma", "trebuchet ms", "open sans", "noto sans",
                "dejavu sans", "ibm plex sans", "inter"],
        ["serif", "georgia", "garamond", "cambria", "palatino",
                "book antiqua", "dejavu serif", "noto serif", "source serif 4",
                "source serif pro", "ibm plex serif"],
        ["monospace", "consolas", "menlo", "monaco", "ui-monospace",
                "sfmono-regular", "lucida console", "dejavu sans mono",
                "jetbrains mono", "ibm plex mono", "source code pro", "cascadia mono", "cascadia code"],
        ["helvetica", "arial", "liberation sans", "arimo"],
        ["times", "times new roman", "liberation serif", "tinos"],
        ["courier", "courier new", "liberation mono", "cousine"],
    ]
}

// A class of the module, whose bundle is that of the framework that has it.
private final class BundleFinder {}
// End of BundledFonts.swift
