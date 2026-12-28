/*
 * SVGStyleSheet.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * The rules of the style elements of an SVG file, in their order, and where
 * the rules for an id, a class, a name and any element are among them, so that
 * an element finds the rules that may be for it without going through all of
 * them.
 */
class SVGStyleSheet {
    // The most declarations the rules of a style sheet apply to elements: N
    // copies of a rule for a class and N elements of it were N x N declarations,
    // 20 s for 416 KB (review of 17 October 2026). A map of a million elements
    // that a rule for their name styles is below it.
    static final int MAX_APPLIED = 5000000;
    // The most parts of selectors compared with elements.
    static final int MAX_COMPARED = 50000000;

    private final List<Rule> rules = new ArrayList<Rule>();
    private final Map<String, List<Integer>> byId = new HashMap<String, List<Integer>>();
    private final Map<String, List<Integer>> byClass = new HashMap<String, List<Integer>>();
    private final Map<String, List<Integer>> byName = new HashMap<String, List<Integer>>();
    private final List<Integer> forAny = new ArrayList<Integer>();
    // The declarations its rules have applied to elements, MAX_APPLIED at most,
    // and the parts of selectors compared with elements, MAX_COMPARED at most
    private long applied = 0;
    private long compared = 0;
    private final XMLNode document;
    private Map<XMLNode, XMLNode> parents = null;   // The element each is in, once it is asked for
    // The classes of the elements compared
    private final Map<XMLNode, Set<String>> classes = new HashMap<XMLNode, Set<String>>();

    SVGStyleSheet(XMLNode document) {
        this.document = document;
    }

    /**
     * A part of a selector that is about one element: its name, or null for
     * any, its ids, and the classes it has to have. child is true when its
     * element is directly in that of the part before it, and false when it is
     * anywhere in it.
     */
    static final class Compound {
        String name = null;
        final List<String> ids = new ArrayList<String>(1);
        final List<String> classes = new ArrayList<String>(1);
        final boolean child;

        Compound(boolean child) {
            this.child = child;
        }
    }

    /**
     * A rule of the style sheet for one selector, with its declarations: the
     * parts of the selector, from the outermost element to the one it is for,
     * and how specific it is, by its ids, then its classes, then its names.
     */
    static final class Rule {
        final List<Compound> parts;
        final int specificity;
        List<String[]> declarations;
        int work;       // Its declarations, a long one as several

        Rule(List<Compound> parts, int specificity) {
            this.parts = parts;
            this.specificity = specificity;
        }
    }

    // Adds the rules of a style element after those before it, each where an
    // element finds it: by an id of its last part, or else a class, or its name.
    void add(List<Rule> newRules) {
        for (Rule rule : newRules) {
            Compound last = rule.parts.get(rule.parts.size() - 1);
            if (!last.ids.isEmpty()) {
                addIndex(byId, last.ids.get(0));
            } else if (!last.classes.isEmpty()) {
                addIndex(byClass, last.classes.get(0));
            } else if (last.name != null) {
                addIndex(byName, last.name);
            } else {
                forAny.add(rules.size());
            }
            rules.add(rule);
        }
    }

    // Adds the index of the next rule to those of the name.
    private void addIndex(Map<String, List<Integer>> map, String name) {
        List<Integer> indexes = map.get(name);
        if (indexes == null) {
            indexes = new ArrayList<Integer>();
            map.put(name, indexes);
        }
        indexes.add(rules.size());
    }

    // Returns the rules for the element, the least specific first, and of those
    // as specific as each other in the order of the style sheet.
    List<Rule> forElement(XMLNode node) {
        if (rules.isEmpty()) {
            return Collections.emptyList();
        }
        List<Integer> indexes = new ArrayList<Integer>(forAny);
        addAll(indexes, byName.get(node.getLocalName()));
        if (!byId.isEmpty()) {
            addAll(indexes, byId.get(node.getAttribute("id")));
        }
        if (!byClass.isEmpty()) {
            // A set, not the classes before each: one element of N classes was N x N
            for (String name : classesOf(node)) {
                addAll(indexes, byClass.get(name));
            }
        }
        List<Rule> found = new ArrayList<Rule>(indexes.size());
        Collections.sort(indexes);
        for (int index : indexes) {
            Rule rule = rules.get(index);
            if (isFor(rule, node)) {
                applied += rule.work;
                if (applied > MAX_APPLIED) {
                    throw new IllegalArgumentException(
                            "The style sheet of the SVG applies more than " + MAX_APPLIED + " declarations.");
                }
                found.add(rule);
            }
        }
        Collections.sort(found, (a, b) -> a.specificity - b.specificity);   // Stable
        return found;
    }

    private static void addAll(List<Integer> indexes, List<Integer> more) {
        if (more != null) {
            indexes.addAll(more);
        }
    }

    // Returns the classes of the element, read once.
    private Set<String> classesOf(XMLNode node) {
        Set<String> names = classes.get(node);
        if (names == null) {
            String value = node.getAttribute("class");
            names = (value == null) ? Collections.<String>emptySet() : new HashSet<String>(SVGState.fields(value));
            classes.put(node, names);
        }
        return names;
    }

    // Returns true when the rule is for the element: when its last part is, and
    // the parts before it are for elements that one is in, in their order. It
    // goes once along those for each part, whatever is between them.
    private boolean isFor(Rule rule, XMLNode node) {
        int last = rule.parts.size() - 1;
        if (!isPartFor(rule.parts.get(last), node)) {
            return false;
        }
        if (last == 0) {
            return true;
        }
        List<XMLNode> elements = withAncestors(node);
        int count = elements.size();
        // Whether the parts so far are for the elements up to each, the last of
        // them for that one
        boolean[] before = null;
        for (int i = 0; i <= last; i++) {
            Compound part = rule.parts.get(i);
            boolean[] reached = new boolean[count];
            boolean any = false;    // One of the elements before is reached
            boolean one = false;    // One is reached by this part
            for (int j = 0; j < count; j++) {
                if (i == 0 || part.child && j > 0 && before[j - 1] || !part.child && any) {
                    reached[j] = isPartFor(part, elements.get(j));
                    one = one || reached[j];
                }
                any = any || i > 0 && before[j];
            }
            if (!one) {
                return false;   // The parts after it reach none either
            }
            before = reached;
        }
        return before[count - 1];
    }

    // Returns true when the part of a selector is for the element.
    private boolean isPartFor(Compound part, XMLNode node) {
        compared += 1 + part.ids.size() + part.classes.size();
        if (compared > MAX_COMPARED) {
            throw new IllegalArgumentException("The style sheet of the SVG is compared with its elements more than "
                    + MAX_COMPARED + " times.");
        }
        if (part.name != null && !part.name.equals(node.getLocalName())) {
            return false;
        }
        if (!part.ids.isEmpty()) {
            String id = node.getAttribute("id");
            for (String name : part.ids) {
                if (!name.equals(id)) {
                    return false;
                }
            }
        }
        return part.classes.isEmpty() || classesOf(node).containsAll(part.classes);
    }

    // Returns the element after those it is in, from the svg element.
    List<XMLNode> withAncestors(XMLNode node) {
        if (parents == null) {
            parents = new HashMap<XMLNode, XMLNode>();
            List<XMLNode> open = new ArrayList<XMLNode>();
            open.add(document);
            while (!open.isEmpty()) {
                XMLNode element = open.remove(open.size() - 1);
                for (XMLNode child : element.getChildren()) {
                    parents.put(child, element);
                    open.add(child);
                }
            }
        }
        List<XMLNode> elements = new ArrayList<XMLNode>();
        for (XMLNode element = node; element != null; element = parents.get(element)) {
            elements.add(element);
        }
        Collections.reverse(elements);
        return elements;
    }

    // Returns the rules of the text of a style element whose selectors PDFjet
    // reads, in the order of the text: names of elements, ids, classes and *,
    // one or several together, in other elements or directly in them with >.
    // Selectors of other kinds are left out, and so are the rules in an @media
    // and the like, which are for a dark screen as often as not.
    static List<Rule> parse(String text) {
        // Comments are left out first; they may hold braces. A comment that
        // is not closed runs to the end of the text.
        StringBuilder uncommented = new StringBuilder();
        int from = 0;
        while (true) {
            int start = text.indexOf("/*", from);
            if (start < 0) {
                uncommented.append(text, from, text.length());
                break;
            }
            uncommented.append(text, from, start);
            int end = text.indexOf("*/", start + 2);
            if (end < 0) {
                break;
            }
            uncommented.append(' ');
            from = end + 2;
        }
        text = uncommented.toString();
        List<Rule> rules = new ArrayList<Rule>();
        from = 0;
        while (true) {
            while (from < text.length() && isSpace(text.charAt(from))) {
                from++;
            }
            if (text.startsWith("@", from)) {
                from = afterAtRule(text, from);
                continue;
            }
            int open = text.indexOf('{', from);
            if (open < 0) {
                return rules;
            }
            int end = text.indexOf('}', open);
            if (end < 0) {
                end = text.length();
            }
            List<String[]> declarations = SVGState.parseDeclarations(text.substring(open + 1, end));
            int work = 0;
            for (String[] declaration : declarations) {
                int size = Util.utf8(declaration[1]).length;
                work += (size > 64) ? size / 8 : 1;
            }
            for (String selector : splitSelectors(text.substring(from, open))) {
                Rule rule = parseSelector(selector);
                if (rule != null) {
                    rule.declarations = declarations;
                    rule.work = work;
                    rules.add(rule);
                }
            }
            from = Math.min(end + 1, text.length());
        }
    }

    // Returns true for the spaces of CSS.
    private static boolean isSpace(char ch) {
        return ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r' || ch == '\f';
    }

    // Returns where the text goes on after the rule with an @ that starts at
    // the index: after its ; or after the } of its {, whatever is in them.
    private static int afterAtRule(String text, int from) {
        int depth = 0;
        for (int i = from; i < text.length(); i++) {
            char ch = text.charAt(i);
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
        return text.length();
    }

    // Splits the selectors of a rule at their commas, those in parentheses and
    // brackets, as of :is(.a, .b), left out.
    private static List<String> splitSelectors(String text) {
        List<String> selectors = new ArrayList<String>(1);
        int depth = 0;
        int start = 0;
        for (int i = 0; i < text.length(); i++) {
            char ch = text.charAt(i);
            if (ch == '(' || ch == '[') {
                depth++;
            } else if (ch == ')' || ch == ']') {
                depth--;
            } else if (ch == ',' && depth == 0) {
                selectors.add(text.substring(start, i));
                start = i + 1;
            }
        }
        selectors.add(text.substring(start));
        return selectors;
    }

    // Returns the words of a selector, separated by the spaces of CSS, each >
    // a word of its own.
    private static List<String> words(String text) {
        List<String> words = new ArrayList<String>();
        int start = 0;
        for (int i = 0; i <= text.length(); i++) {
            char ch = (i < text.length()) ? text.charAt(i) : ' ';
            if (ch == '>' || isSpace(ch)) {
                if (i > start) {
                    words.add(text.substring(start, i));
                }
                if (ch == '>') {
                    words.add(">");
                }
                start = i + 1;
            }
        }
        return words;
    }

    // Reads a selector, or returns null for one of a kind that is left out.
    private static Rule parseSelector(String text) {
        List<Compound> parts = new ArrayList<Compound>();
        int ids = 0;
        int classes = 0;
        int names = 0;
        boolean child = false;
        for (String word : words(text)) {
            if (word.equals(">")) {
                if (child || parts.isEmpty()) {
                    return null;
                }
                child = true;
                continue;
            }
            Compound part = new Compound(child);
            child = false;
            for (int i = 0; i < word.length(); ) {
                int end = i + 1;
                while (end < word.length() && word.charAt(end) != '.' && word.charAt(end) != '#') {
                    end++;
                }
                String name = word.substring(i, end);
                char first = name.charAt(0);
                if (first == '.' || first == '#') {
                    name = name.substring(1);
                    if (name.isEmpty() || !isName(name)) {
                        return null;
                    }
                    if (first == '.') {
                        part.classes.add(name);
                        classes++;
                    } else {
                        part.ids.add(name);
                        ids++;
                    }
                } else if (!name.equals("*")) {
                    if (!isName(name)) {
                        return null;
                    }
                    part.name = name;
                    names++;
                }
                i = end;
            }
            parts.add(part);
        }
        if (child || parts.isEmpty()) {
            return null;
        }
        return new Rule(parts, Math.min(ids, 1000) << 20 | Math.min(classes, 1000) << 10 | Math.min(names, 1000));
    }

    // Returns true when the text is a name of a class, an id or an element
    // alone, without the pseudo-classes and the like of other selectors.
    private static boolean isName(String text) {
        for (int i = 0; i < text.length(); i++) {
            char ch = text.charAt(i);
            if (!(ch == '-' || ch == '_' || ch >= '0' && ch <= '9' ||
                    ch >= 'a' && ch <= 'z' || ch >= 'A' && ch <= 'Z' || ch > 127)) {
                return false;
            }
        }
        return true;
    }
}
