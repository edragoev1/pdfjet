/*
 * SVGStyleSheet.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Text;

namespace PDFjet.NET {
/// <summary>
/// The rules of the style elements of an SVG file, in their order, and where
/// the rules for an id, a class, a name and any element are among them, so that
/// an element finds the rules that may be for it without going through all of
/// them.
/// </summary>
internal class SVGStyleSheet {
    private static readonly List<SVGRule> NO_RULES = new List<SVGRule>();   // Never added to
    private static readonly HashSet<String> NO_CLASSES = new HashSet<String>();

    private readonly List<SVGRule> rules = new List<SVGRule>();
    private readonly Dictionary<String, List<int>> byId = new Dictionary<String, List<int>>();
    private readonly Dictionary<String, List<int>> byClass = new Dictionary<String, List<int>>();
    private readonly Dictionary<String, List<int>> byName = new Dictionary<String, List<int>>();
    private readonly List<int> forAny = new List<int>();
    // The declarations its rules have applied to elements, MAX_APPLIED at most,
    // and the parts of selectors compared with elements, MAX_COMPARED at most
    private long applied = 0;
    private long compared = 0;
    private readonly XMLNode document;
    private Dictionary<XMLNode, XMLNode> parents;   // The element each is in, once it is asked for
    // The classes of the elements compared
    private readonly Dictionary<XMLNode, HashSet<String>> classes = new Dictionary<XMLNode, HashSet<String>>();

    // The most declarations the rules of a style sheet apply to elements: N
    // copies of a rule for a class and N elements of it were N x N
    // declarations, 20 s for 416 KB (review of 17 October 2026). A map of a
    // million elements that a rule for their name styles is below it.
    internal const int MAX_APPLIED = 5000000;

    // How long the value of a property may be, in the bytes of UTF-8. A longer
    // one is left out, as it is read again for each element that has it: a rule
    // with a fill of 1 MB and 20,000 elements took 43 s.
    internal const int MAX_PROPERTY = 4096;

    // Returns true for a value that is too long to be read.
    internal static bool IsTooLong(String value) {
        return value.Length > MAX_PROPERTY
                || value.Length > MAX_PROPERTY / 3 && Encoding.UTF8.GetByteCount(value) > MAX_PROPERTY;
    }

    // The most parts of selectors compared with elements.
    internal const int MAX_COMPARED = 50000000;

    internal SVGStyleSheet(XMLNode document) {
        this.document = document;
    }

    // Adds the rules of a <style> element after those before it, each where an
    // element finds it: by an id of its last part, or else a class, or its name.
    internal void Add(List<SVGRule> newRules) {
        foreach (SVGRule rule in newRules) {
            rule.index = rules.Count;
            SVGRule.Part last = rule.parts[rule.parts.Count - 1];
            if (last.ids.Count > 0) {
                AddIndex(byId, last.ids[0], rule.index);
            } else if (last.classes.Count > 0) {
                AddIndex(byClass, last.classes[0], rule.index);
            } else if (last.name != null) {
                AddIndex(byName, last.name, rule.index);
            } else {
                forAny.Add(rule.index);
            }
            rules.Add(rule);
        }
    }

    private static void AddIndex(Dictionary<String, List<int>> by, String key, int index) {
        List<int> indexes;
        if (!by.TryGetValue(key, out indexes)) {
            indexes = new List<int>();
            by[key] = indexes;
        }
        indexes.Add(index);
    }

    private static void AddIndexes(List<int> indexes, Dictionary<String, List<int>> by, String key) {
        List<int> found;
        if (by.TryGetValue(key, out found)) {
            indexes.AddRange(found);
        }
    }

    // Returns the rules for the element, the least specific first, and of those
    // as specific as each other in the order of the style sheet.
    internal List<SVGRule> ForElement(XMLNode node) {
        if (rules.Count == 0) {
            return NO_RULES;
        }
        List<int> indexes = new List<int>(forAny);
        AddIndexes(indexes, byName, node.GetLocalName());
        if (byId.Count > 0) {
            String id = node.GetAttribute("id");
            if (id != null) {
                AddIndexes(indexes, byId, id);
            }
        }
        if (byClass.Count > 0) {
            // A set, not the classes before each: one element of N classes was
            // N x N
            foreach (String name in ClassesOf(node)) {
                AddIndexes(indexes, byClass, name);
            }
        }
        indexes.Sort();
        List<SVGRule> list = new List<SVGRule>(indexes.Count);
        foreach (int index in indexes) {
            SVGRule rule = rules[index];
            if (IsFor(rule, node)) {
                applied += rule.work;
                if (applied > MAX_APPLIED) {
                    throw new ArgumentException(
                            "The style sheet of the SVG applies more than " + MAX_APPLIED + " declarations.");
                }
                list.Add(rule);
            }
        }
        // List.Sort does not keep the order of equals, so by the index too
        list.Sort(delegate(SVGRule a, SVGRule b) {
            return (a.specificity != b.specificity)
                    ? a.specificity.CompareTo(b.specificity) : a.index.CompareTo(b.index);
        });
        return list;
    }

    // Returns the classes of the element, read once.
    private HashSet<String> ClassesOf(XMLNode node) {
        HashSet<String> names;
        if (!classes.TryGetValue(node, out names)) {
            names = NO_CLASSES;
            String value = node.GetAttribute("class");
            if (value != null) {
                String[] words = value.Split(default(char[]), StringSplitOptions.RemoveEmptyEntries);
                if (words.Length > 0) {
                    names = new HashSet<String>(words, StringComparer.Ordinal);
                }
            }
            classes[node] = names;
        }
        return names;
    }

    // Returns true when the rule is for the element: when its last part is, and
    // the parts before it are for elements that one is in, in their order. It
    // goes once along those for each part, whatever is between them.
    private bool IsFor(SVGRule rule, XMLNode node) {
        int last = rule.parts.Count - 1;
        if (!IsPartFor(rule.parts[last], node)) {
            return false;
        }
        if (last == 0) {
            return true;
        }
        List<XMLNode> elements = WithAncestors(node);
        // Whether the parts so far are for the elements up to each, the last of
        // them for that one
        bool[] before = null;
        for (int i = 0; i < rule.parts.Count; i++) {
            SVGRule.Part part = rule.parts[i];
            bool[] reached = new bool[elements.Count];
            bool any = false;   // One of the elements before is reached
            for (int j = 0; j < elements.Count; j++) {
                if (i == 0 || (part.child && j > 0 && before[j - 1]) || (!part.child && any)) {
                    reached[j] = IsPartFor(part, elements[j]);
                }
                any = any || (i > 0 && before[j]);
            }
            if (Array.IndexOf(reached, true) == -1) {
                return false;   // Nor are the parts after it
            }
            before = reached;
        }
        return before[elements.Count - 1];
    }

    // Returns true when the part of a selector is for the element.
    private bool IsPartFor(SVGRule.Part part, XMLNode node) {
        compared += 1 + part.ids.Count + part.classes.Count;
        if (compared > MAX_COMPARED) {
            throw new ArgumentException("The style sheet of the SVG is compared with its elements more than "
                    + MAX_COMPARED + " times.");
        }
        if (part.name != null && !part.name.Equals(node.GetLocalName())) {
            return false;
        }
        if (part.ids.Count > 0) {
            String id = node.GetAttribute("id");
            foreach (String name in part.ids) {
                if (!name.Equals(id)) {
                    return false;
                }
            }
        }
        if (part.classes.Count > 0) {
            HashSet<String> names = ClassesOf(node);
            foreach (String name in part.classes) {
                if (!names.Contains(name)) {
                    return false;
                }
            }
        }
        return true;
    }

    // Returns the element after those it is in, from the svg element.
    internal List<XMLNode> WithAncestors(XMLNode node) {
        List<XMLNode> elements = new List<XMLNode>();
        if (parents == null) {
            parents = new Dictionary<XMLNode, XMLNode>();
            elements.Add(document);
            while (elements.Count > 0) {
                XMLNode element = elements[elements.Count - 1];
                elements.RemoveAt(elements.Count - 1);
                foreach (XMLNode child in element.GetChildren()) {
                    parents[child] = element;
                    elements.Add(child);
                }
            }
        }
        while (node != null) {
            elements.Add(node);
            XMLNode parent;
            node = parents.TryGetValue(node, out parent) ? parent : null;
        }
        elements.Reverse();
        return elements;
    }
}

/// <summary>
/// A rule of the style sheet of an SVG file for one selector, with its
/// declarations: the parts of the selector, from the outermost element to the
/// one it is for, and how specific it is, by its ids, then its classes, then
/// its names.
/// </summary>
internal class SVGRule {
    internal readonly List<Part> parts = new List<Part>();
    internal int specificity = 0;
    internal List<String[]> declarations;
    internal int work = 0;      // Its declarations, a long one as several
    internal int index = 0;     // Its place in the style sheet

    // A part of a selector that is about one element: its name, or null for
    // any, its ids, and the classes it has to have. child is true when its
    // element is directly in that of the part before it, and false when it is
    // anywhere in it.
    internal sealed class Part {
        internal String name = null;
        internal readonly List<String> ids = new List<String>();
        internal readonly List<String> classes = new List<String>();
        internal bool child;
    }

    // Returns the rules of the text of a <style> element whose selectors PDFjet
    // reads, in the order of the text: names of elements, ids, classes and *,
    // one or several together, in other elements or directly in them with >.
    // Selectors of other kinds are left out, and so are the rules in an @media
    // and the like, which are for a dark screen as often as not.
    internal static List<SVGRule> ParseStyleSheet(String text) {
        // Comments are left out first; they may hold braces. A comment that
        // is not closed runs to the end of the text.
        StringBuilder uncommented = new StringBuilder();
        int from = 0;
        while (true) {
            int start = text.IndexOf("/*", from, StringComparison.Ordinal);
            if (start < 0) {
                uncommented.Append(text, from, text.Length - from);
                break;
            }
            uncommented.Append(text, from, start - from);
            int end = text.IndexOf("*/", start + 2, StringComparison.Ordinal);
            if (end < 0) {
                break;
            }
            uncommented.Append(' ');
            from = end + 2;
        }
        text = uncommented.ToString();
        List<SVGRule> rules = new List<SVGRule>();
        int at = 0;
        while (true) {
            while (at < text.Length && Array.IndexOf(SPACES, text[at]) != -1) {
                at++;
            }
            if (at < text.Length && text[at] == '@') {
                at = AfterAtRule(text, at);
                continue;
            }
            int open = text.IndexOf('{', at);
            if (open < 0) {
                return rules;
            }
            int end = text.IndexOf('}', open);
            if (end < 0) {
                end = text.Length;
            }
            List<String[]> declarations = ParseDeclarations(text.Substring(open + 1, end - open - 1));
            int work = 0;
            foreach (String[] declaration in declarations) {
                int size = Encoding.UTF8.GetByteCount(declaration[1]);
                work += (size > 64) ? size / 8 : 1;
            }
            foreach (String selector in SplitSelectors(text.Substring(at, open - at))) {
                SVGRule rule = ParseSelector(selector);
                if (rule != null) {
                    rule.declarations = declarations;
                    rule.work = work;
                    rules.Add(rule);
                }
            }
            at = Math.Min(end + 1, text.Length);
        }
    }

    // The spaces of CSS.
    private static readonly char[] SPACES = {' ', '\t', '\n', '\r', '\f'};

    // Returns where the text is after the rule that starts with @ at the place:
    // after its ; or after the } of its {, whatever is in them.
    private static int AfterAtRule(String text, int at) {
        int depth = 0;
        for (int i = at; i < text.Length; i++) {
            char ch = text[i];
            if (ch == ';') {
                if (depth == 0) {
                    return i + 1;
                }
            } else if (ch == '{') {
                depth++;
            } else if (ch == '}') {
                depth--;
                if (depth <= 0) {
                    return i + 1;
                }
            }
        }
        return text.Length;
    }

    // Splits the selectors of a rule at their commas, those in parentheses and
    // brackets, as of :is(.a, .b), left out.
    private static List<String> SplitSelectors(String text) {
        List<String> selectors = new List<String>();
        int depth = 0;
        int start = 0;
        for (int i = 0; i < text.Length; i++) {
            char ch = text[i];
            if (ch == '(' || ch == '[') {
                depth++;
            } else if (ch == ')' || ch == ']') {
                depth--;
            } else if (ch == ',' && depth == 0) {
                selectors.Add(text.Substring(start, i - start));
                start = i + 1;
            }
        }
        selectors.Add(text.Substring(start));
        return selectors;
    }

    // Reads a selector, or returns null for one of a kind that is left out.
    private static SVGRule ParseSelector(String text) {
        SVGRule rule = new SVGRule();
        int ids = 0;
        int classes = 0;
        int names = 0;
        bool child = false;
        foreach (String word in text.Replace(">", " > ").Split(SPACES, StringSplitOptions.RemoveEmptyEntries)) {
            if (word.Equals(">")) {
                if (child || rule.parts.Count == 0) {
                    return null;
                }
                child = true;
                continue;
            }
            Part part = new Part();
            part.child = child;
            child = false;
            for (int i = 0; i < word.Length; ) {
                int end = i + 1;
                while (end < word.Length && word[end] != '.' && word[end] != '#') {
                    end++;
                }
                String name = word.Substring(i, end - i);
                if (name[0] == '.' || name[0] == '#') {
                    if (name.Length == 1 || !IsName(name.Substring(1))) {
                        return null;
                    }
                    if (name[0] == '.') {
                        part.classes.Add(name.Substring(1));
                        classes++;
                    } else {
                        part.ids.Add(name.Substring(1));
                        ids++;
                    }
                } else if (!name.Equals("*")) {
                    if (!IsName(name)) {
                        return null;
                    }
                    part.name = name;
                    names++;
                }
                i = end;
            }
            rule.parts.Add(part);
        }
        rule.specificity = Math.Min(ids, 1000) << 20 | Math.Min(classes, 1000) << 10 | Math.Min(names, 1000);
        return (!child && rule.parts.Count > 0) ? rule : null;
    }

    // Returns true when the text is a name of a class, an id or an element
    // alone, without the pseudo-classes and the like of other selectors.
    private static bool IsName(String text) {
        foreach (char ch in text) {
            if (!(ch == '-' || ch == '_' || (ch >= '0' && ch <= '9') ||
                    (ch >= 'a' && ch <= 'z') || (ch >= 'A' && ch <= 'Z') || ch > 127)) {
                return false;
            }
        }
        return true;
    }

    // Returns the declarations of a style attribute or of a rule, name: value;
    // each, without !important, but for those too long.
    internal static List<String[]> ParseDeclarations(String text) {
        List<String[]> declarations = new List<String[]>();
        foreach (String declaration in text.Split(';')) {
            int colon = declaration.IndexOf(':');
            if (colon < 0) {
                continue;
            }
            String name = declaration.Substring(0, colon).Trim();
            String value = declaration.Substring(colon + 1).Trim();
            if (value.EndsWith("!important", StringComparison.Ordinal)) {
                value = value.Substring(0, value.Length - "!important".Length);
            }
            value = value.Trim();
            if (name.Length > 0 && value.Length > 0 && !SVGStyleSheet.IsTooLong(value)) {
                declarations.Add(new String[] {name, value});
            }
        }
        return declarations;
    }
}
}   // End of PDFjet.NET namespace
