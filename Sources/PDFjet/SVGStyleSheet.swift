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

    // How deep variables of CSS that are of each other go.
    private static let maxVariableDepth = 10

    // A part of a selector, its names as their numbers, and what a comparison
    // of it with an element counts. It is simple when it has a name alone, or none.
    private struct Part {
        let name: Int
        let ids: [Int]
        let classes: [Int]
        let attributes: [SVGRule.AttributeTest]
        let root: Bool
        let child: Bool
        let cost: Int
        let simple: Bool

        init(_ part: SVGRule.Compound, _ number: ([UInt8]) -> Int) {
            name = part.name.map(number) ?? SVGStyleSheet.anyName
            ids = part.ids.map(number)
            classes = part.classes.map(number)
            attributes = part.attributes
            root = part.root
            child = part.child
            cost = 1 + ids.count + classes.count
            simple = cost == 1 && attributes.isEmpty && !root
        }
    }

    // What the selectors ask of an element: the numbers of its name, its id and
    // its classes, those of its classes that are in a selector.
    private final class Element {
        let node: PDFjetXMLNode
        let name: Int
        let id: Int
        let classes: Set<Int>

        init(_ node: PDFjetXMLNode, _ name: Int, _ id: Int, _ classes: Set<Int>) {
            self.node = node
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
    private var copied: PDFjetXMLNode?                          // The element a use names, while it is drawn for it

    init(_ document: PDFjetXMLNode?) {
        self.document = document
    }

    /// Adds the rules of a <style> element after those before it, each where an
    /// element finds it: by an id of its last part, or else a class, or its
    /// name.
    func add(_ rules: [SVGRule]) {
        for rule in rules {
            let index = self.rules.count
            let parts = rule.parts.map { Part($0, number) }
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
        return Element(node, known(node.getLocalName()), known(node.getAttribute("id")), classes)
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
            elements = matched(node).dropLast().map { outer in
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
        if parts.count > within.count {
            return false    // Each part is for an element of its own
        }
        // Whether the parts so far are for the elements up to each, the last of
        // them for that one
        let count = within.count
        var before = [Bool](repeating: false, count: count)
        var i = 0
        while i <= last {
            let part = parts[i]
            let child = part.child
            compared += 1 + count / 8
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
        if part.simple {
            return true
        }
        if part.root && element.node !== document {
            return false
        }
        for id in part.ids where id != element.id {
            return false
        }
        for name in part.classes where !element.classes.contains(name) {
            return false
        }
        for test in part.attributes {
            let value = element.node.getAttribute(test.name)
            compared += 2 + element.node.getAttributes().count / 8 + (value?.utf8.count ?? 0) / 64
            if !test.isFor(value) {
                return false
            }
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

    // Returns the element after those it is in that a selector can name: the copy
    // that a use draws is in none of those the element it names is in.
    private func matched(_ node: PDFjetXMLNode) -> [PDFjetXMLNode] {
        let elements = withAncestors(node)
        if let copied = copied, let i = elements.firstIndex(where: { $0 === copied }) {
            return Array(elements[i...])
        }
        return elements
    }

    /// Sets the element a use names, or nil while one is read where it is in the
    /// file, as a gradient, a clip path or a marker is, and returns the one before.
    func setCopied(_ node: PDFjetXMLNode?) -> PDFjetXMLNode? {
        let before = copied
        copied = node
        return before
    }

    /// Returns the declarations for an element in the order they apply: those of
    /// the rules for it, the least specific first, and of its style attribute, and
    /// then those of both that are !important. The variables they use are read.
    func declarationsFor(_ node: PDFjetXMLNode, _ style: String,
            _ variables: inout SVGVariables?) throws -> [SVGState.Declaration] {
        let rules = try forElement(node)
        let ofStyle = style.isEmpty ? [] : SVGState.parseDeclarations(style)
        if rules.isEmpty && ofStyle.isEmpty {
            return []
        }
        var declarations = [SVGState.Declaration]()
        for important in [false, true] {
            for rule in rules {
                declarations += rule.declarations.lazy.filter { $0.important == important }
            }
            declarations += ofStyle.lazy.filter { $0.important == important }
        }
        var own: SVGVariables?
        for declaration in declarations where SVGState.hasPrefix(declaration.name, "--") {
            if own == nil {
                own = SVGVariables(variables)
                variables = own
            }
            own!.values[Array(declaration.name.utf8)] = .some(declaration.value)
        }
        guard let variables = own else {
            return declarations
        }
        // A variable of others has their values here, not where it is used
        var read = [[UInt8]: String?]()
        for declaration in declarations where SVGState.hasPrefix(declaration.name, "--") {
            let name = Array(declaration.name.utf8)
            if read[name] == nil {
                read[name] = .some(try value(variables.values[name]!!, variables))
            }
        }
        variables.values = read
        return declarations
    }

    /// Returns the value of a property with its var() read: the variable they name,
    /// or the value after the comma where there is none. It is nil for one with
    /// neither, or that is longer than a value may be, or that goes too deep, as
    /// variables of each other do.
    func value(_ text: String, _ variables: SVGVariables?) throws -> String? {
        if text.utf8.count > SVGState.maxProperty {
            return nil      // It is no value of a property
        }
        if !SVGStyleSheet.hasVariable(text) {
            return text
        }
        let bytes = Array(text.utf8)
        let value = substitute(bytes[...], variables, 0)
        if applied > SVGStyleSheet.maxApplied {
            throw PDFjetError(message:
                "The style sheet of the SVG applies more than \(SVGStyleSheet.maxApplied) declarations.")
        }
        return value.map { SVGState.string($0) }
    }

    /// Returns true when there is a var( in the text.
    static func hasVariable(_ text: String) -> Bool {
        var text = text
        return text.withUTF8 { (bytes: UnsafeBufferPointer<UInt8>) -> Bool in
            guard let first = bytes.baseAddress else {
                return false
            }
            let start = UnsafeRawPointer(first)
            // The text may be a picture of millions of bytes, so memchr looks for its v's
            var i = 0
            while i + 4 <= bytes.count, let found = memchr(start + i, 0x76, bytes.count - i - 3) {
                i = UnsafeRawPointer(found) - start
                if bytes[i + 1] == UInt8(ascii: "a") && bytes[i + 2] == UInt8(ascii: "r")
                        && bytes[i + 3] == UInt8(ascii: "(") {
                    return true
                }
                i += 1
            }
            return false
        }
    }

    // Returns where the next var( of the text is, or nil.
    private static func variable(_ text: ArraySlice<UInt8>) -> Int? {
        var i = text.startIndex
        while i + 4 <= text.endIndex {
            if text[i] == UInt8(ascii: "v") && text[i + 1] == UInt8(ascii: "a") && text[i + 2] == UInt8(ascii: "r")
                    && text[i + 3] == UInt8(ascii: "(") {
                return i
            }
            i += 1
        }
        return nil
    }

    private func substitute(_ text: ArraySlice<UInt8>, _ variables: SVGVariables?, _ depth: Int) -> [UInt8]? {
        var text = text
        var result = [UInt8]()
        while true {
            guard let start = SVGStyleSheet.variable(text) else {
                result += text
                return (result.count <= SVGState.maxProperty) ? result : nil
            }
            result += text[..<start]
            text = text[(start + 4)...]
            var end = text.startIndex
            var open = 1
            while end < text.endIndex {
                if text[end] == UInt8(ascii: "(") {
                    open += 1
                } else if text[end] == UInt8(ascii: ")") {
                    open -= 1
                    if open == 0 {
                        break
                    }
                }
                end += 1
            }
            applied += 1 + text.count / 64
            if end == text.endIndex || depth == SVGStyleSheet.maxVariableDepth
                    || result.count > SVGState.maxProperty || applied > SVGStyleSheet.maxApplied {
                return nil
            }
            let argument = text[..<end]
            let comma = argument.firstIndex(of: UInt8(ascii: ","))
            let name = Array(SVGState.trimSpace(SVGState.string(argument[..<(comma ?? end)])).utf8)
            var value: [UInt8]?
            var next = variables
            while let variables = next {
                applied += 1
                if let variable = variables.values[name] {
                    value = variable.map { Array($0.utf8) }
                    break
                }
                next = variables.parent
            }
            if let found = value {
                value = substitute(found[...], variables, depth + 1)
            }
            if value == nil, let comma = comma {
                let fallback = Array(SVGState.trimSpace(SVGState.string(argument[(comma + 1)...])).utf8)
                value = substitute(fallback[...], variables, depth + 1)
            }
            guard let found = value else {
                return nil
            }
            result += found
            text = text[(end + 1)...]
        }
    }
}

/// The variables of CSS an element declares, by the bytes of their names, which
/// start with --, and those it inherits. The value is nil for one of variables that
/// are not there, which hides that of an element around it.
final class SVGVariables {
    var values = [[UInt8]: String?]()
    let parent: SVGVariables?

    init(_ parent: SVGVariables?) {
        self.parent = parent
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
        var attributes = [AttributeTest]()  // The tests of its attributes
        var root = false                    // Whether it is :root, the svg element
        var child = false
    }

    /// A test of an attribute in a selector: that there is one, for an operator of
    /// 0, or that it is the value, for =, has it among its words, for ~, is it or
    /// starts with it and a -, for |, starts with it, for ^, ends with it, for $,
    /// or has it somewhere, for *.
    struct AttributeTest {
        let name: String
        let value: [UInt8]
        let operation: UInt8

        // Returns true when an element with the value, or with none, passes the test.
        func isFor(_ text: String?) -> Bool {
            guard let text = text else {
                return false
            }
            if operation == 0 {
                return true
            }
            let bytes = Array(text.utf8)
            switch operation {
            case UInt8(ascii: "="):
                return bytes == value
            case UInt8(ascii: "|"):
                return bytes == value || bytes.starts(with: value + [UInt8(ascii: "-")])
            case _ where value.isEmpty:
                return false
            case UInt8(ascii: "~"):
                return SVGState.fields(text).contains { $0.utf8.elementsEqual(value) }
            case UInt8(ascii: "^"):
                return bytes.starts(with: value)
            case UInt8(ascii: "$"):
                return bytes.count >= value.count && bytes[(bytes.count - value.count)...].elementsEqual(value)
            default:
                var i = 0
                while i + value.count <= bytes.count {
                    if bytes[i] == value[0] && bytes[i..<(i + value.count)].elementsEqual(value) {
                        return true
                    }
                    i += 1
                }
                return false
            }
        }
    }

    var parts = [Compound]()
    var specificity = 0
    var declarations = [SVGState.Declaration]()
    var work = 0    // Its declarations, a long one as several

    private static let dot = UInt8(ascii: ".")
    private static let hash = UInt8(ascii: "#")
    private static let bracket = UInt8(ascii: "[")
    private static let greater = UInt8(ascii: ">")
    private static let open = UInt8(ascii: "{")
    private static let close = UInt8(ascii: "}")

    /// Returns the rules of the text of a <style> element whose selectors
    /// PDFjet reads, in the order of the text: names of elements, ids, classes,
    /// tests of attributes, :root and *, one or several together, in other elements
    /// or directly in them with >. Selectors of other kinds are left out, and so are
    /// the rules in an @media and the like, which are for a dark screen as often as
    /// not.
    static func parseStyleSheet(_ text: String) -> [SVGRule] {
        let text = SVGState.withoutComments(Array(text.utf8))     // Which may hold braces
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
            for declaration in declarations {
                let size = declaration.value.utf8.count
                work += (size > 64) ? size / 8 : 1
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

    // Returns true for a space of CSS.
    private static func isSpace(_ ch: UInt8) -> Bool {
        return ch == 0x20 || ch == 0x09 || ch == 0x0A || ch == 0x0D || ch == 0x0C
    }

    // Returns where the text goes on after the rule that starts with @ at i:
    // after its ; or after the } of its {, whatever is in them, in quotes and in
    // parentheses among them, as the url of an @import has a ;.
    private static func afterAtRule(_ text: [UInt8], _ i: Int) -> Int {
        var depth = 0
        var parentheses = false
        var quote: UInt8 = 0
        for j in i..<text.count {
            if quote != 0 {
                if text[j] == quote {
                    quote = 0
                }
                continue
            }
            if parentheses {
                parentheses = text[j] != UInt8(ascii: ")")
                continue
            }
            switch text[j] {
            case UInt8(ascii: "\""), UInt8(ascii: "'"):
                quote = text[j]
            case UInt8(ascii: "("):
                parentheses = true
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
            let last = text[i...].firstIndex(where: { isSpace($0) || $0 == greater }) ?? text.endIndex
            while i < last {
                var end = i + 1
                if text[i] == bracket {
                    while end < last && text[end - 1] != UInt8(ascii: "]") {
                        end += 1
                    }
                } else {
                    while end < last && text[end] != dot && text[end] != hash && text[end] != bracket
                            && text[end] != UInt8(ascii: ":") {
                        end += 1
                    }
                }
                let name = text[i..<end]
                i = end
                if name.first == bracket {
                    guard let test = parseAttributeTest(name) else {
                        return nil
                    }
                    part.attributes.append(test)
                    classes += 1
                } else if name.elementsEqual(":root".utf8) {
                    part.root = true
                    classes += 1
                } else if name.first == dot || name.first == hash {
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
                } else if !(name.count == 1 && name.first == UInt8(ascii: "*")) {
                    if !isName(name) {
                        return nil
                    }
                    part.name = Array(name)
                    names += 1
                }
            }
            rule.parts.append(part)
        }
        rule.specificity = min(ids, 1000) << 20 | min(classes, 1000) << 10 | min(names, 1000)
        return (child || rule.parts.isEmpty) ? nil : rule
    }

    // Reads a test of an attribute, such as [id] and [class="a"], or returns nil for
    // one it cannot read.
    private static func parseAttributeTest(_ text: ArraySlice<UInt8>) -> AttributeTest? {
        if text.count < 3 || text.last != UInt8(ascii: "]") {
            return nil
        }
        let inner = text.dropFirst().dropLast()
        var name = inner
        var value = inner[inner.endIndex...]
        var operation: UInt8 = 0
        if let equals = inner.firstIndex(of: UInt8(ascii: "=")) {
            name = inner[..<equals]
            value = inner[(equals + 1)...]
            operation = UInt8(ascii: "=")
            if let last = name.last, "~|^$*".utf8.contains(last) {
                operation = last
                name = name.dropLast()
            }
            if value.count >= 2 && (value.first == UInt8(ascii: "\"") || value.first == UInt8(ascii: "'"))
                    && value.last == value.first {
                value = value.dropFirst().dropLast()
            } else if value.isEmpty || !isName(value) {
                return nil
            }
        }
        if name.isEmpty || !isName(name) {
            return nil
        }
        return AttributeTest(name: SVGState.string(name), value: Array(value), operation: operation)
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
