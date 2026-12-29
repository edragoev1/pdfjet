// svgstyle.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.

package pdfjet

import (
	"fmt"
	"slices"
	"strings"

	"github.com/edragoev1/pdfjet/v9/src/xmlparser"
)

// svgCompound is a part of a selector that is about one element: its name, or
// "" for any, its id, and the classes it has to have. child is true when its
// element is directly in that of the part before it, and false when it is
// anywhere in it.
type svgCompound struct {
	name    string
	ids     []string
	classes []string
	// The tests of its attributes, and whether it is :root, the svg element
	attributes []svgAttributeTest
	root       bool
	child      bool
}

// svgAttributeTest is a test of an attribute in a selector: that there is one,
// for an operator of 0, or that it is the value, for =, has it among its words,
// for ~, is it or starts with it and a -, for |, starts with it, for ^, ends with
// it, for $, or has it somewhere, for *.
type svgAttributeTest struct {
	name, value string
	operator    byte
}

// isFor reports whether an element with the value, or with none, passes the test.
func (test *svgAttributeTest) isFor(value string, found bool) bool {
	switch {
	case !found:
		return false
	case test.operator == 0:
		return true
	case test.operator == '=':
		return value == test.value
	case test.operator == '|':
		return value == test.value || strings.HasPrefix(value, test.value+"-")
	case test.value == "":
		return false
	case test.operator == '~':
		return slices.Contains(strings.Fields(value), test.value)
	case test.operator == '^':
		return strings.HasPrefix(value, test.value)
	case test.operator == '$':
		return strings.HasSuffix(value, test.value)
	}
	return strings.Contains(value, test.value)
}

// svgRule is a rule of the style sheet of an SVG file for one selector, with
// its declarations: the parts of the selector, from the outermost element to
// the one it is for, and how specific it is, by its ids, then its classes, then
// its names.
type svgRule struct {
	parts        []svgCompound
	specificity  int
	declarations []svgDeclaration
	work         int // Its declarations, a long one as several
}

// svgStyleSheet holds the rules of the <style> elements of an SVG file, in
// their order, and where the rules for an id, a class, a name and any element
// are among them, so that an element finds the rules that may be for it without
// going through all of them.
type svgStyleSheet struct {
	rules   []svgRule
	byId    map[string][]int
	byClass map[string][]int
	byName  map[string][]int
	forAny  []int
	// The declarations its rules have applied to elements, maxSVGApplied at
	// most, and the parts of selectors compared with elements, maxSVGCompared
	// at most
	applied  int
	compared int
	document *xmlparser.XMLNode
	parents  map[*xmlparser.XMLNode]*xmlparser.XMLNode // The element each is in, once it is asked for
	classes  map[*xmlparser.XMLNode]map[string]bool    // The classes of the elements compared
	copied   *xmlparser.XMLNode                        // The element a use names, while it is drawn for it
}

func newSVGStyleSheet(document *xmlparser.XMLNode) *svgStyleSheet {
	return &svgStyleSheet{
		byId:     make(map[string][]int),
		byClass:  make(map[string][]int),
		byName:   make(map[string][]int),
		document: document,
		classes:  make(map[*xmlparser.XMLNode]map[string]bool),
	}
}

// add adds the rules of a <style> element after those before it, each where an
// element finds it: by an id of its last part, or else a class, or its name.
func (sheet *svgStyleSheet) add(rules []svgRule) {
	for _, rule := range rules {
		index := len(sheet.rules)
		last := rule.parts[len(rule.parts)-1]
		if len(last.ids) > 0 {
			sheet.byId[last.ids[0]] = append(sheet.byId[last.ids[0]], index)
		} else if len(last.classes) > 0 {
			sheet.byClass[last.classes[0]] = append(sheet.byClass[last.classes[0]], index)
		} else if last.name != "" {
			sheet.byName[last.name] = append(sheet.byName[last.name], index)
		} else {
			sheet.forAny = append(sheet.forAny, index)
		}
		sheet.rules = append(sheet.rules, rule)
	}
}

// forElement returns the rules for the element, the least specific first, and
// of those as specific as each other in the order of the style sheet.
func (sheet *svgStyleSheet) forElement(node *xmlparser.XMLNode) ([]svgRule, error) {
	if len(sheet.rules) == 0 {
		return nil, nil
	}
	indexes := slices.Clone(sheet.forAny)
	indexes = append(indexes, sheet.byName[node.LocalName()]...)
	if len(sheet.byId) > 0 {
		if id, ok := node.Attribute("id"); ok {
			indexes = append(indexes, sheet.byId[id]...)
		}
	}
	if len(sheet.byClass) > 0 {
		// A set, not the classes before each: one element of N classes was N x N
		for class := range sheet.classesOf(node) {
			indexes = append(indexes, sheet.byClass[class]...)
		}
	}
	rules := make([]svgRule, 0, len(indexes))
	slices.Sort(indexes)
	var around []*xmlparser.XMLNode // The element after those it is in, once asked for
	for _, index := range indexes {
		rule := sheet.rules[index]
		if len(rule.parts) > 1 && around == nil {
			around = sheet.matched(node)
		}
		found, err := sheet.isFor(rule, node, around)
		if err != nil {
			return nil, err
		}
		if found {
			sheet.applied += rule.work
			if sheet.applied > maxSVGApplied {
				return nil, fmt.Errorf("The style sheet of the SVG applies more than %d declarations.", maxSVGApplied)
			}
			rules = append(rules, rule)
		}
	}
	slices.SortStableFunc(rules, func(a, b svgRule) int { return a.specificity - b.specificity })
	return rules, nil
}

// classesOf returns the classes of the element, read once.
func (sheet *svgStyleSheet) classesOf(node *xmlparser.XMLNode) map[string]bool {
	classes, ok := sheet.classes[node]
	if !ok {
		value, _ := node.Attribute("class")
		names := strings.Fields(value)
		if len(names) > 0 {
			classes = make(map[string]bool, len(names))
			for _, name := range names {
				classes[name] = true
			}
		}
		sheet.classes[node] = classes
	}
	return classes
}

// isFor reports whether the rule is for the element: whether its last part is,
// and the parts before it are for elements that one is in, in their order. It
// goes once along those for each part, whatever is between them.
func (sheet *svgStyleSheet) isFor(rule svgRule, node *xmlparser.XMLNode, elements []*xmlparser.XMLNode) (bool, error) {
	last := len(rule.parts) - 1
	found, err := sheet.isPartFor(rule.parts[last], node)
	if !found || last == 0 {
		return found, err
	}
	if len(rule.parts) > len(elements) {
		return false, nil // Each part is for an element of its own
	}
	// Whether the parts so far are for the elements up to each, the last of
	// them for that one
	var before []bool
	for i, part := range rule.parts {
		reached := make([]bool, len(elements))
		sheet.compared += 1 + len(elements)/8
		any := false // One of the elements before is reached
		for j, element := range elements {
			if i == 0 || (part.child && j > 0 && before[j-1]) || (!part.child && any) {
				if reached[j], err = sheet.isPartFor(part, element); err != nil {
					return false, err
				}
			}
			any = any || i > 0 && before[j]
		}
		if !slices.Contains(reached, true) {
			return false, nil // Nor are the parts after it
		}
		before = reached
	}
	return before[len(elements)-1], nil
}

// isPartFor reports whether the part of a selector is for the element.
func (sheet *svgStyleSheet) isPartFor(part svgCompound, node *xmlparser.XMLNode) (bool, error) {
	sheet.compared += 1 + len(part.ids) + len(part.classes)
	if sheet.compared > maxSVGCompared {
		return false, fmt.Errorf("The style sheet of the SVG is compared with its elements more than %d times.",
			maxSVGCompared)
	}
	if part.name != "" && part.name != node.LocalName() {
		return false, nil
	}
	if part.root && node != sheet.document {
		return false, nil
	}
	if len(part.ids) > 0 {
		id, _ := node.Attribute("id")
		for _, name := range part.ids {
			if name != id {
				return false, nil
			}
		}
	}
	if len(part.classes) > 0 {
		classes := sheet.classesOf(node)
		for _, name := range part.classes {
			if !classes[name] {
				return false, nil
			}
		}
	}
	for i := range part.attributes {
		test := &part.attributes[i]
		value, found := node.Attribute(test.name)
		sheet.compared += 2 + len(node.Attributes())/8 + len(value)/64
		if !test.isFor(value, found) {
			return false, nil
		}
	}
	return true, nil
}

// withAncestors returns the element after those it is in, from the svg element.
func (sheet *svgStyleSheet) withAncestors(node *xmlparser.XMLNode) []*xmlparser.XMLNode {
	if sheet.parents == nil {
		sheet.parents = make(map[*xmlparser.XMLNode]*xmlparser.XMLNode)
		elements := []*xmlparser.XMLNode{sheet.document}
		for len(elements) > 0 {
			element := elements[len(elements)-1]
			elements = elements[:len(elements)-1]
			for _, child := range element.Children() {
				sheet.parents[child] = element
				elements = append(elements, child)
			}
		}
	}
	elements := make([]*xmlparser.XMLNode, 0)
	for element := node; element != nil; element = sheet.parents[element] {
		elements = append(elements, element)
	}
	slices.Reverse(elements)
	return elements
}

// matched returns the element after those it is in that a selector can name: the
// copy that a use draws is in none of those the element it names is in.
func (sheet *svgStyleSheet) matched(node *xmlparser.XMLNode) []*xmlparser.XMLNode {
	elements := sheet.withAncestors(node)
	if sheet.copied != nil {
		if i := slices.Index(elements, sheet.copied); i > 0 {
			elements = elements[i:]
		}
	}
	return elements
}

// setCopied sets the element a use names, or nil while one is read where it is in
// the file, as a gradient, a clip path or a marker is, and returns the one before.
func (sheet *svgStyleSheet) setCopied(node *xmlparser.XMLNode) *xmlparser.XMLNode {
	before := sheet.copied
	sheet.copied = node
	return before
}

// declarationsFor returns the declarations for an element in the order they
// apply: those of the rules for it, the least specific first, and of its style
// attribute, and then those of both that are !important. The variables they use
// are read.
func (sheet *svgStyleSheet) declarationsFor(node *xmlparser.XMLNode, style string, variables **svgVariables) (
	[]svgDeclaration, error) {
	rules, err := sheet.forElement(node)
	if err != nil {
		return nil, err
	}
	ofStyle := parseSVGDeclarations(style)
	declarations := make([]svgDeclaration, 0, len(ofStyle))
	for _, important := range []bool{false, true} {
		for _, rule := range rules {
			declarations = appendSVGDeclarations(declarations, rule.declarations, important)
		}
		declarations = appendSVGDeclarations(declarations, ofStyle, important)
	}
	var own *svgVariables
	for _, declaration := range declarations {
		if strings.HasPrefix(declaration.name, "--") {
			if own == nil {
				own = &svgVariables{make(map[string]svgVariable), *variables}
				*variables = own
			}
			own.values[declaration.name] = svgVariable{declaration.value, true}
		}
	}
	if own == nil {
		return declarations, nil
	}
	// A variable of others has their values here, not where it is used
	read := make(map[string]svgVariable, len(own.values))
	for _, declaration := range declarations {
		name := declaration.name
		if _, done := read[name]; done || !strings.HasPrefix(name, "--") {
			continue
		}
		value, ok, err := sheet.value(own.values[name].value, own)
		if err != nil {
			return nil, err
		}
		read[name] = svgVariable{value, ok}
	}
	own.values = read
	return declarations, nil
}

// appendSVGDeclarations adds the declarations that are !important, or those that
// are not.
func appendSVGDeclarations(to, from []svgDeclaration, important bool) []svgDeclaration {
	for _, declaration := range from {
		if declaration.important == important {
			to = append(to, declaration)
		}
	}
	return to
}

// svgVariables are the variables of CSS an element declares, by their names,
// which start with --, and those it inherits.
type svgVariables struct {
	values map[string]svgVariable
	parent *svgVariables
}

// svgVariable is the value of a variable, or none for one of variables that are
// not there, which hides that of an element around it.
type svgVariable struct {
	value string
	ok    bool
}

// value returns the value of a property with its var() read: the variable they
// name, or the value after the comma where there is none. ok is false for one
// with neither, or that is longer than a value may be, or that goes too deep, as
// variables of each other do.
func (sheet *svgStyleSheet) value(text string, variables *svgVariables) (string, bool, error) {
	if len(text) > svgMaxProperty {
		return "", false, nil // It is no value of a property
	}
	if !strings.Contains(text, "var(") {
		return text, true, nil
	}
	value, ok := sheet.substitute(text, variables, 0)
	if sheet.applied > maxSVGApplied {
		return "", false, fmt.Errorf("The style sheet of the SVG applies more than %d declarations.", maxSVGApplied)
	}
	return value, ok, nil
}

func (sheet *svgStyleSheet) substitute(text string, variables *svgVariables, depth int) (string, bool) {
	var b strings.Builder
	for {
		start := strings.Index(text, "var(")
		if start < 0 {
			b.WriteString(text)
			return b.String(), b.Len() <= svgMaxProperty
		}
		b.WriteString(text[:start])
		text = text[start+len("var("):]
		end := 0
		for open := 1; end < len(text); end++ {
			if text[end] == '(' {
				open++
			} else if text[end] == ')' {
				if open--; open == 0 {
					break
				}
			}
		}
		sheet.applied += 1 + len(text)/64
		if end == len(text) || depth == svgMaxVariableDepth || b.Len() > svgMaxProperty ||
			sheet.applied > maxSVGApplied {
			return "", false
		}
		name, fallback, given := strings.Cut(text[:end], ",")
		name = strings.TrimSpace(name)
		value, ok := "", false
		for v := variables; v != nil; v = v.parent {
			sheet.applied++
			if variable, found := v.values[name]; found {
				value, ok = variable.value, variable.ok
				break
			}
		}
		if ok {
			value, ok = sheet.substitute(value, variables, depth+1)
		}
		if !ok && given {
			value, ok = sheet.substitute(strings.TrimSpace(fallback), variables, depth+1)
		}
		if !ok {
			return "", false
		}
		b.WriteString(value)
		text = text[end+1:]
	}
}

// svgMaxVariableDepth is how deep variables of CSS that are of each other go.
const svgMaxVariableDepth = 10

// maxSVGApplied is the most declarations the rules of a style sheet apply
// to elements: N copies of a rule for a class and N elements of it were N x
// N declarations, 20 s for 416 KB (review of 17 October 2026). A map of a
// million elements that a rule for their name styles is below it.
const maxSVGApplied = 5000000

// maxSVGCompared is the most parts of selectors compared with elements.
const maxSVGCompared = 50000000

// parseSVGStyleSheet returns the rules of the text of a <style> element whose
// selectors PDFjet reads, in the order of the text: names of elements, ids,
// classes, tests of attributes, :root and *, one or several together, in other
// elements or directly in them with >. Selectors of other kinds are left out, and so are the rules in an
// @media and the like, which are for a dark screen as often as not.
func parseSVGStyleSheet(text string) []svgRule {
	text = withoutSVGComments(text) // Which may hold braces
	rules := make([]svgRule, 0)
	for {
		text = strings.TrimLeft(text, svgSpaces)
		if strings.HasPrefix(text, "@") {
			text = afterSVGAtRule(text)
			continue
		}
		open := strings.IndexByte(text, '{')
		if open < 0 {
			return rules
		}
		end := strings.IndexByte(text[open:], '}')
		if end < 0 {
			end = len(text)
		} else {
			end += open
		}
		declarations := parseSVGDeclarations(text[open+1 : end])
		work := 0
		for _, declaration := range declarations {
			if size := len(declaration.value); size > 64 {
				work += size / 8
			} else {
				work++
			}
		}
		for _, selector := range splitSVGSelectors(text[:open]) {
			if rule, ok := parseSVGSelector(selector); ok {
				rule.declarations = declarations
				rule.work = work
				rules = append(rules, rule)
			}
		}
		text = text[min(end+1, len(text)):]
	}
}

// svgSpaces are the spaces of CSS.
const svgSpaces = " \t\n\r\f"

// afterSVGAtRule returns the text after the rule that starts with @ it starts
// with: after its ; or after the } of its {, whatever is in them, in quotes and
// in parentheses among them, as the url of an @import has a ;.
func afterSVGAtRule(text string) string {
	depth := 0
	parentheses := false
	quote := byte(0)
	for i := 0; i < len(text); i++ {
		if quote != 0 {
			if text[i] == quote {
				quote = 0
			}
			continue
		}
		if parentheses {
			parentheses = text[i] != ')'
			continue
		}
		switch text[i] {
		case '"', '\'':
			quote = text[i]
		case '(':
			parentheses = true
		case ';':
			if depth == 0 {
				return text[i+1:]
			}
		case '{':
			depth++
		case '}':
			depth--
			if depth <= 0 {
				return text[i+1:]
			}
		}
	}
	return ""
}

// splitSVGSelectors splits the selectors of a rule at their commas, those in
// parentheses and brackets, as of :is(.a, .b), left out.
func splitSVGSelectors(text string) []string {
	selectors := make([]string, 0, 1)
	depth := 0
	start := 0
	for i := 0; i < len(text); i++ {
		switch text[i] {
		case '(', '[':
			depth++
		case ')', ']':
			depth--
		case ',':
			if depth == 0 {
				selectors = append(selectors, text[start:i])
				start = i + 1
			}
		}
	}
	return append(selectors, text[start:])
}

// parseSVGSelector reads a selector, or returns false for one of a kind that is
// left out.
func parseSVGSelector(text string) (svgRule, bool) {
	rule := svgRule{}
	ids, classes, names := 0, 0, 0
	child := false
	for _, word := range strings.FieldsFunc(strings.ReplaceAll(text, ">", " > "), func(ch rune) bool {
		return strings.ContainsRune(svgSpaces, ch)
	}) {
		if word == ">" {
			if child || len(rule.parts) == 0 {
				return rule, false
			}
			child = true
			continue
		}
		part := svgCompound{child: child}
		child = false
		for i := 0; i < len(word); {
			end := i + 1
			for end < len(word) && (word[i] == '[' && word[end-1] != ']' ||
				word[i] != '[' && !strings.ContainsRune(".#[:", rune(word[end]))) {
				end++
			}
			name := word[i:end]
			if name[0] == '[' {
				test, ok := parseSVGAttributeTest(name)
				if !ok {
					return rule, false
				}
				part.attributes = append(part.attributes, test)
				classes++
				i = end
				continue
			}
			if name == ":root" {
				part.root = true
				classes++
				i = end
				continue
			}
			if name[0] == '.' || name[0] == '#' {
				if len(name) == 1 || !isSVGName(name[1:]) {
					return rule, false
				}
				if name[0] == '.' {
					part.classes = append(part.classes, name[1:])
					classes++
				} else {
					part.ids = append(part.ids, name[1:])
					ids++
				}
			} else if name != "*" {
				if !isSVGName(name) {
					return rule, false
				}
				part.name = name
				names++
			}
			i = end
		}
		rule.parts = append(rule.parts, part)
	}
	rule.specificity = min(ids, 1000)<<20 | min(classes, 1000)<<10 | min(names, 1000)
	return rule, !child && len(rule.parts) > 0
}

// parseSVGAttributeTest reads a test of an attribute, such as [id] and
// [class="a"], or returns false for one it cannot read.
func parseSVGAttributeTest(text string) (svgAttributeTest, bool) {
	test := svgAttributeTest{}
	if len(text) < 3 || text[len(text)-1] != ']' {
		return test, false
	}
	name, value, found := strings.Cut(text[1:len(text)-1], "=")
	if found {
		test.operator = '='
		if last := len(name) - 1; last >= 0 && strings.IndexByte("~|^$*", name[last]) >= 0 {
			test.operator = name[last]
			name = name[:last]
		}
		if len(value) >= 2 && (value[0] == '"' || value[0] == '\'') && value[len(value)-1] == value[0] {
			value = value[1 : len(value)-1]
		} else if value == "" || !isSVGName(value) {
			return test, false
		}
	}
	test.name, test.value = name, value
	return test, name != "" && isSVGName(name)
}

// isSVGName reports whether the text is a name of a class, an id or an element
// alone, without the pseudo-classes and the like of other selectors.
func isSVGName(text string) bool {
	for _, ch := range text {
		if !(ch == '-' || ch == '_' || ch >= '0' && ch <= '9' ||
			ch >= 'a' && ch <= 'z' || ch >= 'A' && ch <= 'Z' || ch > 127) {
			return false
		}
	}
	return true
}
