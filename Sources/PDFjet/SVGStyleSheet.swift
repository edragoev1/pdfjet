/**
 * SVGStyleSheet.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// The rules of the <style> elements of an SVG file, in their order, and where
/// the rules for an id, a class, a name and any element are among them, so that
/// an element finds the rules that may be for it without going through all of
/// them. A name is its bytes, as SVGState.equal compares names, and each name in
/// the selectors has a number, so that a comparison is one of two numbers.
final class SVGStyleSheet {
    // The most declarations the rules apply to elements: N copies of a rule for
    // a class and N elements of it were N x N declarations, 20 s for 416 KB
    // (review of 17 October 2026). A map of a million elements that a rule for
    // their name styles is below it.
    static let maxApplied = 5000000

    // The most parts of selectors compared with elements.
    static let maxCompared = 50000000

    // The number of a name that is in no selector.
    private static let unknown = -1

    // The name of a part of a selector that is for any element.
    private static let anyName = -2

    // A part of a selector, its names as their numbers, and what a comparison
    // of it with an element counts.
    private struct Part {
        let name: Int
        let ids: [Int]
        let classes: [Int]
        let child: Bool
        let cost: Int
    }

    // What the selectors ask of an element: the numbers of its name, its id and
    // its classes, those of its classes that are in a selector.
    private final class Element {
        let name: Int
        let id: Int
        let classes: Set<Int>

        init(_ name: Int, _ id: Int, _ classes: Set<Int>) {
            self.name = name
            self.id = id
            self.classes = classes
        }
    }

    private(set) var rules = [SVGRule]()
    private var parts = [[Part]]()          // Those of each rule
    private var numbers = [[UInt8]: Int]()  // Of the names in the selectors
    private var byId = [Int: [Int]]()
    private var byClass = [Int: [Int]]()
    private var byName = [Int: [Int]]()
    private var forAny = [Int]()
    private var applied = 0
    private var compared = 0
    private let document: PDFjetXMLNode?
    private var parents: [ObjectIdentifier: PDFjetXMLNode]?     // The element each is in, once it is asked for
    private var read = [ObjectIdentifier: Element]()            // The elements others are in, read once

    init(_ document: PDFjetXMLNode?) {
        self.document = document
    }

    /// Adds the rules of a <style> element after those before it, each where an
    /// element finds it: by an id of its last part, or else a class, or its
    /// name.
    func add(_ rules: [SVGRule]) {
        for rule in rules {
            let index = self.rules.count
            let parts = rule.parts.map {
                Part(name: $0.name.map(number) ?? SVGStyleSheet.anyName, ids: $0.ids.map(number),
                        classes: $0.classes.map(number), child: $0.child, cost: 1 + $0.ids.count + $0.classes.count)
            }
            let last = parts[parts.count - 1]
            if let id = last.ids.first {
                byId[id, default: []].append(index)
            } else if let name = last.classes.first {
                byClass[name, default: []].append(index)
            } else if last.name != SVGStyleSheet.anyName {
                byName[last.name, default: []].append(index)
            } else {
                forAny.append(index)
            }
            self.rules.append(rule)
            self.parts.append(parts)
        }
    }

    // Returns the number of a name in a selector.
    private func number(_ name: [UInt8]) -> Int {
        if let number = numbers[name] {
            return number
        }
        let number = numbers.count
        numbers[name] = number
        return number
    }

    /// Returns the rules for the element, the least specific first, and of those
    /// as specific as each other in the order of the style sheet.
    func forElement(_ node: PDFjetXMLNode) throws -> [SVGRule] {
        if rules.isEmpty {
            return []
        }
        let element = self.element(node)
        var indexes = forAny
        indexes += byName[element.name] ?? []
        indexes += byId[element.id] ?? []
        if !byClass.isEmpty {
            for name in element.classes {
                indexes += byClass[name] ?? []
            }
        }
        indexes.sort()
        var found = [Int]()
        var elements: [Element]?    // The element after those it is in, once a rule asks for them
        for index in indexes where try isFor(parts[index], node, element, &elements) {
            applied += rules[index].work
            if applied > SVGStyleSheet.maxApplied {
                throw PDFjetError(message:
                    "The style sheet of the SVG applies more than \(SVGStyleSheet.maxApplied) declarations.")
            }
            found.append(index)
        }
        if found.count > 1 {
            // By the order of the style sheet too, as the sort may not be stable
            found.sort { (rules[$0].specificity, $0) < (rules[$1].specificity, $1) }
        }
        return found.map { rules[$0] }
    }

    // Returns what the selectors ask of the element.
    private func element(_ node: PDFjetXMLNode) -> Element {
        func known(_ name: String?) -> Int {
            return name.flatMap { numbers[Array($0.utf8)] } ?? SVGStyleSheet.unknown
        }
        var classes = Set<Int>()
        if let value = node.getAttribute("class") {
            for name in SVGState.fields(value) {
                if let number = numbers[Array(name.utf8)] {
                    classes.insert(number)
                }
            }
        }
        return Element(known(node.getLocalName()), known(node.getAttribute("id")), classes)
    }

    // Returns true when the rule of the parts is for the element: when its last
    // part is, and the parts before it are for elements that one is in, in their
    // order. It goes once along those for each part, whatever is between them.
    private func isFor(_ parts: [Part], _ node: PDFjetXMLNode, _ element: Element,
            _ elements: inout [Element]?) throws -> Bool {
        let last = parts.count - 1
        if try !isPartFor(parts[last], element) {
            return false
        }
        if last == 0 {
            return true
        }
        if elements == nil {
            elements = withAncestors(node).dropLast().map { outer in
                let id = ObjectIdentifier(outer)
                if let element = read[id] {
                    return element
                }
                let element = self.element(outer)
                read[id] = element
                return element
            } + [element]
        }
        let within = elements!
        // Whether the parts so far are for the elements up to each, the last of
        // them for that one
        let count = within.count
        var before = [Bool](repeating: false, count: count)
        var i = 0
        while i <= last {
            let part = parts[i]
            let child = part.child
            // Whether the part may be for the first element: the first part may
            // be for any, and another for those after one that is reached
            var any = i == 0
            var reached = false
            var j = 0
            while j < count {
                let current = before[j]
                if any {
                    let found = try isPartFor(part, within[j])
                    before[j] = found
                    reached = reached || found
                } else if current {
                    before[j] = false
                }
                any = i == 0 || current || (!child && any)
                j += 1
            }
            if !reached {
                return false    // Nor are the parts after it
            }
            i += 1
        }
        return before[count - 1]
    }

    // Returns true when the part of a selector is for the element.
    private func isPartFor(_ part: Part, _ element: Element) throws -> Bool {
        compared += part.cost
        if compared > SVGStyleSheet.maxCompared {
            throw PDFjetError(message: "The style sheet of the SVG is compared with its elements more than "
                    + "\(SVGStyleSheet.maxCompared) times.")
        }
        if part.name != element.name && part.name != SVGStyleSheet.anyName {
            return false
        }
        if part.cost == 1 {
            return true     // It has neither ids nor classes
        }
        for id in part.ids where id != element.id {
            return false
        }
        for name in part.classes where !element.classes.contains(name) {
            return false
        }
        return true
    }

    /// Returns the element after those it is in, from the svg element.
    func withAncestors(_ node: PDFjetXMLNode) -> [PDFjetXMLNode] {
        if parents == nil {
            var parents = [ObjectIdentifier: PDFjetXMLNode]()
            var elements = [document!]
            while let element = elements.popLast() {
                for child in element.getChildren() {
                    parents[ObjectIdentifier(child)] = element
                    elements.append(child)
                }
            }
            self.parents = parents
        }
        var elements = [PDFjetXMLNode]()
        var next: PDFjetXMLNode? = node
        while let element = next {
            elements.append(element)
            next = parents![ObjectIdentifier(element)]
        }
        elements.reverse()
        return elements
    }
}

/// A rule of the style sheet of an SVG file for one selector, with its
/// declarations: the parts of the selector, from the outermost element to the
/// one it is for, and how specific it is, by its ids, then its classes, then its
/// names.
struct SVGRule {
    /// A part of a selector that is about one element: its name, or nil for
    /// any, its id, and the classes it has to have. child is true when its
    /// element is directly in that of the part before it, and false when it is
    /// anywhere in it.
    struct Compound {
        var name: [UInt8]?
        var ids = [[UInt8]]()
        var classes = [[UInt8]]()
        var child = false
    }

    var parts = [Compound]()
    var specificity = 0
    var declarations = [(String, String)]()
    var work = 0    // Its declarations, a long one as several

    private static let star = UInt8(ascii: "*")
    private static let slash = UInt8(ascii: "/")
    private static let dot = UInt8(ascii: ".")
    private static let hash = UInt8(ascii: "#")
    private static let greater = UInt8(ascii: ">")
    private static let open = UInt8(ascii: "{")
    private static let close = UInt8(ascii: "}")

    /// Returns the rules of the text of a <style> element whose selectors
    /// PDFjet reads, in the order of the text: names of elements, ids, classes
    /// and *, one or several together, in other elements or directly in them
    /// with >. Selectors of other kinds are left out, and so are the rules in an
    /// @media and the like, which are for a dark screen as often as not.
    static func parseStyleSheet(_ text: String) -> [SVGRule] {
        let text = withoutComments(Array(text.utf8))
        var rules = [SVGRule]()
        var i = 0
        while true {
            while i < text.count && isSpace(text[i]) {
                i += 1
            }
            if i < text.count && text[i] == UInt8(ascii: "@") {
                i = afterAtRule(text, i)
                continue
            }
            guard let start = text[i...].firstIndex(of: open) else {
                return rules
            }
            let end = text[start...].firstIndex(of: close) ?? text.count
            let declarations = SVGState.parseDeclarations(String(decoding: text[(start + 1)..<end], as: UTF8.self))
            var work = 0
            for (_, value) in declarations {
                work += (value.utf8.count > 64) ? value.utf8.count / 8 : 1
            }
            for selector in splitSelectors(text[i..<start]) {
                if var rule = parseSelector(selector) {
                    rule.declarations = declarations
                    rule.work = work
                    rules.append(rule)
                }
            }
            i = min(end + 1, text.count)
        }
    }

    // Returns the text without its comments, which may hold braces, a space for
    // each. A comment that is not closed runs to the end of the text.
    private static func withoutComments(_ text: [UInt8]) -> [UInt8] {
        var uncommented = [UInt8]()
        uncommented.reserveCapacity(text.count)
        var i = 0
        while i < text.count {
            if text[i] != slash || i + 1 == text.count || text[i + 1] != star {
                uncommented.append(text[i])
                i += 1
                continue
            }
            i += 2
            while i + 1 < text.count && !(text[i] == star && text[i + 1] == slash) {
                i += 1
            }
            if i + 1 >= text.count {
                break
            }
            uncommented.append(UInt8(ascii: " "))
            i += 2
        }
        return uncommented
    }

    // Returns true for a space of CSS.
    private static func isSpace(_ ch: UInt8) -> Bool {
        return ch == 0x20 || ch == 0x09 || ch == 0x0A || ch == 0x0D || ch == 0x0C
    }

    // Returns where the text goes on after the rule that starts with @ at i:
    // after its ; or after the } of its {, whatever is in them.
    private static func afterAtRule(_ text: [UInt8], _ i: Int) -> Int {
        var depth = 0
        for j in i..<text.count {
            switch text[j] {
            case UInt8(ascii: ";"):
                if depth == 0 {
                    return j + 1
                }
            case open:
                depth += 1
            case close:
                depth -= 1
                if depth <= 0 {
                    return j + 1
                }
            default:
                break
            }
        }
        return text.count
    }

    // Splits the selectors of a rule at their commas, those in parentheses and
    // brackets, as of :is(.a, .b), left out.
    private static func splitSelectors(_ text: ArraySlice<UInt8>) -> [ArraySlice<UInt8>] {
        var selectors = [ArraySlice<UInt8>]()
        var depth = 0
        var start = text.startIndex
        for i in text.indices {
            switch text[i] {
            case UInt8(ascii: "("), UInt8(ascii: "["):
                depth += 1
            case UInt8(ascii: ")"), UInt8(ascii: "]"):
                depth -= 1
            case UInt8(ascii: ","):
                if depth == 0 {
                    selectors.append(text[start..<i])
                    start = i + 1
                }
            default:
                break
            }
        }
        selectors.append(text[start...])
        return selectors
    }

    // Reads a selector, or returns nil for one of a kind that is left out.
    private static func parseSelector(_ text: ArraySlice<UInt8>) -> SVGRule? {
        var rule = SVGRule()
        var ids = 0
        var classes = 0
        var names = 0
        var child = false
        var i = text.startIndex
        while i < text.endIndex {
            if isSpace(text[i]) {
                i += 1
                continue
            }
            if text[i] == greater {
                if child || rule.parts.isEmpty {
                    return nil
                }
                child = true
                i += 1
                continue
            }
            var part = Compound(child: child)
            child = false
            while i < text.endIndex && !isSpace(text[i]) && text[i] != greater {
                var end = i + 1
                while end < text.endIndex && !isSpace(text[end]) && text[end] != greater
                        && text[end] != dot && text[end] != hash {
                    end += 1
                }
                let name = text[i..<end]
                if name.first == dot || name.first == hash {
                    if name.count == 1 || !isName(name.dropFirst()) {
                        return nil
                    }
                    if name.first == dot {
                        part.classes.append(Array(name.dropFirst()))
                        classes += 1
                    } else {
                        part.ids.append(Array(name.dropFirst()))
                        ids += 1
                    }
                } else if !(name.count == 1 && name.first == star) {
                    if !isName(name) {
                        return nil
                    }
                    part.name = Array(name)
                    names += 1
                }
                i = end
            }
            rule.parts.append(part)
        }
        rule.specificity = min(ids, 1000) << 20 | min(classes, 1000) << 10 | min(names, 1000)
        return (child || rule.parts.isEmpty) ? nil : rule
    }

    // Returns true when the text is a name of a class, an id or an element
    // alone, without the pseudo-classes and the like of other selectors.
    private static func isName(_ text: ArraySlice<UInt8>) -> Bool {
        return text.allSatisfy { ch in
            ch == UInt8(ascii: "-") || ch == UInt8(ascii: "_") || (ch >= 0x30 && ch <= 0x39)
                    || (ch >= 0x61 && ch <= 0x7A) || (ch >= 0x41 && ch <= 0x5A) || ch > 127
        }
    }
}   // End of SVGStyleSheet.swift
