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
	child   bool
}

// svgRule is a rule of the style sheet of an SVG file for one selector, with
// its declarations: the parts of the selector, from the outermost element to
// the one it is for, and how specific it is, by its ids, then its classes, then
// its names.
type svgRule struct {
	parts        []svgCompound
	specificity  int
	declarations [][2]string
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
	for _, index := range indexes {
		rule := sheet.rules[index]
		found, err := sheet.isFor(rule, node)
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
func (sheet *svgStyleSheet) isFor(rule svgRule, node *xmlparser.XMLNode) (bool, error) {
	last := len(rule.parts) - 1
	found, err := sheet.isPartFor(rule.parts[last], node)
	if !found || last == 0 {
		return found, err
	}
	elements := sheet.withAncestors(node)
	// Whether the parts so far are for the elements up to each, the last of
	// them for that one
	var before []bool
	for i, part := range rule.parts {
		reached := make([]bool, len(elements))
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

// maxSVGApplied is the most declarations the rules of a style sheet apply
// to elements: N copies of a rule for a class and N elements of it were N x
// N declarations, 20 s for 416 KB (review of 17 October 2026). A map of a
// million elements that a rule for their name styles is below it.
const maxSVGApplied = 5000000

// maxSVGCompared is the most parts of selectors compared with elements.
const maxSVGCompared = 50000000

// parseSVGStyleSheet returns the rules of the text of a <style> element whose
// selectors PDFjet reads, in the order of the text: names of elements, ids,
// classes and *, one or several together, in other elements or directly in them
// with >. Selectors of other kinds are left out, and so are the rules in an
// @media and the like, which are for a dark screen as often as not.
func parseSVGStyleSheet(text string) []svgRule {
	// Comments are left out first; they may hold braces. A comment that is
	// not closed runs to the end of the text.
	var uncommented strings.Builder
	for {
		start := strings.Index(text, "/*")
		if start < 0 {
			uncommented.WriteString(text)
			break
		}
		uncommented.WriteString(text[:start])
		end := strings.Index(text[start+2:], "*/")
		if end < 0 {
			break
		}
		uncommented.WriteString(" ")
		text = text[start+2+end+2:]
	}
	text = uncommented.String()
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
			if size := len(declaration[1]); size > 64 {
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
// with: after its ; or after the } of its {, whatever is in them.
func afterSVGAtRule(text string) string {
	depth := 0
	for i := 0; i < len(text); i++ {
		switch text[i] {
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
			for end < len(word) && word[end] != '.' && word[end] != '#' {
				end++
			}
			name := word[i:end]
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
