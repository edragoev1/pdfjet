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
import java.util.IdentityHashMap;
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
    private XMLNode copied = null;  // The element a use names, while it is drawn for it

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
        // The tests of its attributes, and whether it is :root, the svg element
        final List<AttributeTest> attributes = new ArrayList<AttributeTest>(0);
        boolean root = false;
        final boolean child;

        Compound(boolean child) {
            this.child = child;
        }
    }

    /**
     * A test of an attribute in a selector: that there is one, for an operator of
     * 0, or that it is the value, for =, has it among its words, for ~, is it or
     * starts with it and a -, for |, starts with it, for ^, ends with it, for $,
     * or has it somewhere, for *.
     */
    static final class AttributeTest {
        String name;
        String value = "";
        char operator = 0;

        // Returns true when an element with the value, or with none, which is
        // null, passes the test.
        boolean isFor(String given) {
            if (given == null) {
                return false;
            }
            switch (operator) {
            case 0:
                return true;
            case '=':
                return given.equals(value);
            case '|':
                return given.equals(value) || given.startsWith(value + "-");
            default:
                break;
            }
            if (value.isEmpty()) {
                return false;
            }
            switch (operator) {
            case '~':
                return SVGState.fields(given).contains(value);
            case '^':
                return given.startsWith(value);
            case '$':
                return given.endsWith(value);
            default:
                return given.contains(value);
            }
        }
    }

    /**
     * The variables of CSS an element declares, by their names, which start with
     * --, and those it inherits. The value of one of variables that are not
     * there is null, which hides that of an element around it.
     */
    static final class Variables {
        Map<String, String> values = new HashMap<String, String>();
        final Variables parent;

        Variables(Variables parent) {
            this.parent = parent;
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
        List<SVGState.Declaration> declarations;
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
        List<XMLNode> around = null;    // The element after those it is in, once asked for
        for (int index : indexes) {
            Rule rule = rules.get(index);
            if (around == null && rule.parts.size() > 1) {
                around = matched(node);
            }
            if (isFor(rule, node, around)) {
                applied += rule.work;
                checkApplied();
                found.add(rule);
            }
        }
        Collections.sort(found, (a, b) -> a.specificity - b.specificity);   // Stable
        return found;
    }

    private void checkApplied() {
        if (applied > MAX_APPLIED) {
            throw new IllegalArgumentException(
                    "The style sheet of the SVG applies more than " + MAX_APPLIED + " declarations.");
        }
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
    private boolean isFor(Rule rule, XMLNode node, List<XMLNode> elements) {
        int last = rule.parts.size() - 1;
        if (!isPartFor(rule.parts.get(last), node)) {
            return false;
        }
        if (last == 0) {
            return true;
        }
        int count = elements.size();
        if (rule.parts.size() > count) {
            return false;       // Each part is for an element of its own
        }
        // Whether the parts so far are for the elements up to each, the last of
        // them for that one
        boolean[] before = null;
        for (int i = 0; i <= last; i++) {
            Compound part = rule.parts.get(i);
            boolean[] reached = new boolean[count];
            compared += 1 + count / 8;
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
                return false;   // Nor are the parts after it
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
        if (part.root && node != document) {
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
        if (!part.classes.isEmpty() && !classesOf(node).containsAll(part.classes)) {
            return false;
        }
        for (AttributeTest test : part.attributes) {
            String value = node.getAttribute(test.name);
            compared += 2 + node.countOfAttributes() / 8 + (value == null ? 0 : value.length() / 64);
            if (!test.isFor(value)) {
                return false;
            }
        }
        return true;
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

    // Returns the element after those it is in that a selector can name: the copy
    // that a use draws is in none of those the element it names is in.
    private List<XMLNode> matched(XMLNode node) {
        List<XMLNode> elements = withAncestors(node);
        if (copied != null) {
            int i = elements.indexOf(copied);
            if (i > 0) {
                elements = elements.subList(i, elements.size());
            }
        }
        return elements;
    }

    // Sets the element a use names, or null while one is read where it is in the
    // file, as a gradient, a clip path or a marker is, and returns the one before.
    XMLNode setCopied(XMLNode node) {
        XMLNode before = copied;
        copied = node;
        return before;
    }

    // Returns the declarations for an element in the order they apply: those of
    // the rules for it, the least specific first, and of its style attribute, and
    // then those of both that are !important. The variables they use are read,
    // and those they declare are the variables of the state.
    List<SVGState.Declaration> declarationsFor(XMLNode node, String style, SVGState state) {
        List<Rule> found = forElement(node);
        List<SVGState.Declaration> ofStyle = SVGState.parseDeclarations(style);
        List<SVGState.Declaration> declarations = new ArrayList<SVGState.Declaration>(ofStyle.size());
        for (int i = 0; i < 2; i++) {
            boolean important = i == 1;
            for (Rule rule : found) {
                addDeclarations(declarations, rule.declarations, important);
            }
            addDeclarations(declarations, ofStyle, important);
        }
        Variables own = null;
        for (SVGState.Declaration declaration : declarations) {
            if (declaration.name.startsWith("--")) {
                if (own == null) {
                    own = new Variables(state.variables);
                    state.variables = own;
                }
                own.values.put(declaration.name, declaration.value);
            }
        }
        if (own == null) {
            return declarations;
        }
        // A variable of others has their values here, not where it is used
        Map<String, String> read = new HashMap<String, String>(2 * own.values.size());
        for (String name : own.values.keySet()) {
            read.put(name, valueOf(own.values.get(name), own));
        }
        own.values = read;
        return declarations;
    }

    // Adds the declarations that are !important, or those that are not.
    private static void addDeclarations(
            List<SVGState.Declaration> to, List<SVGState.Declaration> from, boolean important) {
        for (SVGState.Declaration declaration : from) {
            if (declaration.important == important) {
                to.add(declaration);
            }
        }
    }

    private final Map<String, Boolean> longTexts = new IdentityHashMap<String, Boolean>();

    // Returns true when the value of a property names a variable. One too long to be
    // read is searched once: the href of a picture can be megabytes, and thousands of
    // elements can use it.
    boolean namesVariable(String text) {
        if (text.length() <= SVGState.MAX_PROPERTY) {
            return text.contains("var(");
        }
        Boolean found = longTexts.get(text);
        if (found == null) {
            found = text.contains("var(");
            longTexts.put(text, found);
        }
        return found;
    }

    // How deep variables of CSS that are of each other go.
    private static final int MAX_VARIABLE_DEPTH = 10;

    // Returns the value of a property with its var() read: the variable they
    // name, or the value after the comma where there is none. It is null for one
    // with neither, or that is longer than a value may be, or that goes too deep,
    // as variables of each other do.
    String valueOf(String text, Variables variables) {
        if (SVGState.isTooLong(text)) {
            return null;        // It is no value of a property
        }
        if (!text.contains("var(")) {
            return text;
        }
        String value = substitute(text, variables, 0);
        checkApplied();
        return value;
    }

    private String substitute(String text, Variables variables, int depth) {
        StringBuilder buf = new StringBuilder();
        int from = 0;
        while (true) {
            int start = text.indexOf("var(", from);
            if (start < 0) {
                buf.append(text, from, text.length());
                String value = buf.toString();
                return SVGState.isTooLong(value) ? null : value;
            }
            buf.append(text, from, start);
            from = start + "var(".length();
            int end = from;
            for (int open = 1; end < text.length(); end++) {
                char ch = text.charAt(end);
                if (ch == '(') {
                    open++;
                } else if (ch == ')' && --open == 0) {
                    break;
                }
            }
            applied += 1 + (text.length() - from) / 64;
            if (end == text.length() || depth == MAX_VARIABLE_DEPTH || buf.length() > SVGState.MAX_PROPERTY
                    || applied > MAX_APPLIED) {
                return null;
            }
            int comma = text.indexOf(',', from);
            boolean given = comma >= 0 && comma < end;
            String name = SVGState.trim(text.substring(from, given ? comma : end));
            String value = null;
            for (Variables v = variables; v != null; v = v.parent) {
                applied++;
                if (v.values.containsKey(name)) {
                    value = v.values.get(name);
                    break;
                }
            }
            if (value != null) {
                value = substitute(value, variables, depth + 1);
            }
            if (value == null && given) {
                value = substitute(SVGState.trim(text.substring(comma + 1, end)), variables, depth + 1);
            }
            if (value == null) {
                return null;
            }
            buf.append(value);
            from = end + 1;
        }
    }

    // Returns the rules of the text of a style element whose selectors PDFjet
    // reads, in the order of the text: names of elements, ids, classes, tests of
    // attributes, :root and *, one or several together, in other elements or
    // directly in them with >. Selectors of other kinds are left out, and so are the rules in an @media
    // and the like, which are for a dark screen as often as not.
    static List<Rule> parse(String text) {
        text = SVGState.withoutComments(text);  // Which may hold braces
        List<Rule> rules = new ArrayList<Rule>();
        int from = 0;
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
            List<SVGState.Declaration> declarations = SVGState.parseDeclarations(text.substring(open + 1, end));
            int work = 0;
            for (SVGState.Declaration declaration : declarations) {
                int size = Util.utf8(declaration.value).length;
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
    // the index: after its ; or after the } of its {, whatever is in them, in
    // quotes and in parentheses among them, as the url of an @import has a ;.
    private static int afterAtRule(String text, int from) {
        int depth = 0;
        boolean parentheses = false;
        char quote = 0;
        for (int i = from; i < text.length(); i++) {
            char ch = text.charAt(i);
            if (quote != 0) {
                if (ch == quote) {
                    quote = 0;
                }
            } else if (parentheses) {
                parentheses = ch != ')';
            } else if (ch == '"' || ch == '\'') {
                quote = ch;
            } else if (ch == '(') {
                parentheses = true;
            } else if (ch == ';') {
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
                boolean bracket = word.charAt(i) == '[';
                while (end < word.length() && (bracket ? word.charAt(end - 1) != ']'
                        : ".#[:".indexOf(word.charAt(end)) < 0)) {
                    end++;
                }
                String name = word.substring(i, end);
                char first = name.charAt(0);
                i = end;
                if (bracket) {
                    AttributeTest test = parseAttributeTest(name);
                    if (test == null) {
                        return null;
                    }
                    part.attributes.add(test);
                    classes++;
                    continue;
                }
                if (name.equals(":root")) {
                    part.root = true;
                    classes++;
                    continue;
                }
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
            }
            parts.add(part);
        }
        if (child || parts.isEmpty()) {
            return null;
        }
        return new Rule(parts, Math.min(ids, 1000) << 20 | Math.min(classes, 1000) << 10 | Math.min(names, 1000));
    }

    // Reads a test of an attribute, such as [id] and [class="a"], or returns null
    // for one it cannot read.
    private static AttributeTest parseAttributeTest(String text) {
        if (text.length() < 3 || text.charAt(text.length() - 1) != ']') {
            return null;
        }
        AttributeTest test = new AttributeTest();
        String name = text.substring(1, text.length() - 1);
        int equals = name.indexOf('=');
        if (equals >= 0) {
            String value = name.substring(equals + 1);
            name = name.substring(0, equals);
            test.operator = '=';
            if (!name.isEmpty() && "~|^$*".indexOf(name.charAt(name.length() - 1)) >= 0) {
                test.operator = name.charAt(name.length() - 1);
                name = name.substring(0, name.length() - 1);
            }
            int last = value.length() - 1;
            if (last >= 1 && (value.charAt(0) == '"' || value.charAt(0) == '\'')
                    && value.charAt(last) == value.charAt(0)) {
                value = value.substring(1, last);
            } else if (value.isEmpty() || !isName(value)) {
                return null;
            }
            test.value = value;
        }
        test.name = name;
        return !name.isEmpty() && isName(name) ? test : null;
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
