//! The style sheets of an SVG file: the rules of its <style> elements, by
//! their selectors, how specific each is, and the elements it is for.

use crate::strings::fields;
use crate::svg_image::{attribute, parse_svg_declarations};
use crate::xml_parser::{NodeId, XmlDoc};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// The most declarations the rules of a style sheet apply to elements: N
/// copies of a rule for a class and N elements of it were N x N declarations,
/// 20 s for 416 KB. A map of a million elements that a rule for their name
/// styles is below it.
const MAX_SVG_APPLIED: i64 = 5000000;
/// The most parts of selectors compared with elements
const MAX_SVG_COMPARED: i64 = 50000000;
/// The spaces of CSS
const SVG_SPACES: [char; 5] = [' ', '\t', '\n', '\r', '\x0c'];

/// A part of a selector that is about one element: its name, or "" for any,
/// its id, and the classes it has to have. child is true when its element is
/// directly in that of the part before it, and false when it is anywhere in it.
#[derive(Default)]
struct Compound {
    name: String,
    ids: Vec<String>,
    classes: Vec<String>,
    child: bool,
}

/// The declarations of a rule, name and value, shared by its selectors
pub(crate) type Declarations = Rc<Vec<(String, String)>>;

/// A rule of the style sheet of an SVG file for one selector, with its
/// declarations: the parts of the selector, from the outermost element to the
/// one it is for, and how specific it is, by its ids, then its classes, then
/// its names
struct Rule {
    parts: Vec<Compound>,
    specificity: usize,
    declarations: Declarations,
    /// Its declarations, a long one as several
    work: i64,
}

/// The rules of the <style> elements of an SVG file, in their order, and where
/// the rules for an id, a class, a name and any element are among them, so that
/// an element finds the rules that may be for it without going through all of
/// them
pub(crate) struct StyleSheet<'a> {
    doc: &'a XmlDoc,
    rules: Vec<Rule>,
    by_id: HashMap<String, Vec<usize>>,
    by_class: HashMap<String, Vec<usize>>,
    by_name: HashMap<String, Vec<usize>>,
    for_any: Vec<usize>,
    /// The declarations its rules have applied to elements, MAX_SVG_APPLIED at
    /// most, and the parts of selectors compared with elements,
    /// MAX_SVG_COMPARED at most
    applied: i64,
    compared: i64,
    /// The element each is in, once it is asked for
    parents: Option<Vec<Option<NodeId>>>,
    /// The classes of the elements compared
    classes: HashMap<NodeId, Rc<HashSet<&'a str>>>,
}

impl<'a> StyleSheet<'a> {
    /// The rules of all the <style> elements of the document, wherever they are
    pub(crate) fn of(doc: &'a XmlDoc) -> StyleSheet<'a> {
        let mut sheet = StyleSheet {
            doc,
            rules: Vec::new(),
            by_id: HashMap::new(),
            by_class: HashMap::new(),
            by_name: HashMap::new(),
            for_any: Vec::new(),
            applied: 0,
            compared: 0,
            parents: None,
            classes: HashMap::new(),
        };
        // The elements are kept in the order of the document
        for node in doc.nodes.iter().filter(|n| n.local_name() == "style") {
            sheet.add(parse_svg_style_sheet(&node.text));
        }
        sheet
    }

    /// The rules of a <style> element added after those before it, each where
    /// an element finds it: by an id of its last part, or else a class, or its
    /// name
    fn add(&mut self, rules: Vec<Rule>) {
        for rule in rules {
            let index = self.rules.len();
            let Some(last) = rule.parts.last() else { continue };
            let indexes = if let Some(id) = last.ids.first() {
                self.by_id.entry(id.clone()).or_default()
            } else if let Some(class) = last.classes.first() {
                self.by_class.entry(class.clone()).or_default()
            } else if !last.name.is_empty() {
                self.by_name.entry(last.name.clone()).or_default()
            } else {
                &mut self.for_any
            };
            indexes.push(index);
            self.rules.push(rule);
        }
    }

    /// The declarations of the rules for the element, the least specific rule
    /// first, and of those as specific as each other in the order of the style
    /// sheet
    pub(crate) fn for_element(&mut self, node: NodeId) -> Result<Vec<Declarations>, String> {
        if self.rules.is_empty() {
            return Ok(Vec::new());
        }
        let n = &self.doc.nodes[node];
        let mut indexes = self.for_any.clone();
        indexes.extend(self.by_name.get(n.local_name()).into_iter().flatten());
        if !self.by_id.is_empty()
            && let Some(id) = attribute(&n.attributes, "id")
        {
            indexes.extend(self.by_id.get(id).into_iter().flatten());
        }
        if !self.by_class.is_empty() {
            // A set, not the classes before each: one element of N classes was
            // N x N
            for &class in self.classes_of(node).iter() {
                indexes.extend(self.by_class.get(class).into_iter().flatten());
            }
        }
        indexes.sort_unstable();
        let mut rules = Vec::with_capacity(indexes.len());
        for index in indexes {
            if self.is_for(index, node)? {
                let rule = &self.rules[index];
                self.applied += rule.work;
                if self.applied > MAX_SVG_APPLIED {
                    return Err(format!(
                        "The style sheet of the SVG applies more than {MAX_SVG_APPLIED} declarations."
                    ));
                }
                rules.push((rule.specificity, rule.declarations.clone()));
            }
        }
        rules.sort_by_key(|&(specificity, _)| specificity);
        Ok(rules.into_iter().map(|(_, declarations)| declarations).collect())
    }

    /// The declarations for a stop of a gradient: those of the rules for it,
    /// and then those of its style
    pub(crate) fn stop_declarations(&mut self, stop: NodeId) -> Result<Vec<(String, String)>, String> {
        let mut declarations = Vec::new();
        for rule in self.for_element(stop)? {
            declarations.extend(rule.iter().cloned());
        }
        let style = attribute(&self.doc.nodes[stop].attributes, "style").unwrap_or("");
        declarations.extend(parse_svg_declarations(style));
        Ok(declarations)
    }

    /// What its rules have cost: the parts of selectors compared with elements
    /// and the declarations applied to them
    pub(crate) fn work(&self) -> i64 {
        self.compared + self.applied
    }

    /// The classes of the element, read once
    fn classes_of(&mut self, node: NodeId) -> Rc<HashSet<&'a str>> {
        let doc = self.doc;
        let classes = self.classes.entry(node).or_insert_with(|| {
            Rc::new(fields(attribute(&doc.nodes[node].attributes, "class").unwrap_or("")).into_iter().collect())
        });
        classes.clone()
    }

    /// Whether the rule is for the element: whether its last part is, and the
    /// parts before it are for elements that one is in, in their order. It goes
    /// once along those for each part, whatever is between them.
    fn is_for(&mut self, rule: usize, node: NodeId) -> Result<bool, String> {
        let last = self.rules[rule].parts.len() - 1;
        let found = self.is_part_for(rule, last, node)?;
        if !found || last == 0 {
            return Ok(found);
        }
        let elements = self.with_ancestors(node);
        // Whether the parts so far are for the elements up to each, the last of
        // them for that one
        let mut before: Vec<bool> = Vec::new();
        for i in 0..=last {
            let child = self.rules[rule].parts[i].child;
            let mut reached = vec![false; elements.len()];
            let mut any = false; // One of the elements before is reached
            for (j, &element) in elements.iter().enumerate() {
                if i == 0 || (child && j > 0 && before[j - 1]) || (!child && any) {
                    reached[j] = self.is_part_for(rule, i, element)?;
                }
                any = any || (i > 0 && before[j]);
            }
            if !reached.contains(&true) {
                return Ok(false); // Nor is a part after it
            }
            before = reached;
        }
        Ok(before.last() == Some(&true))
    }

    /// Whether the part of the selector of the rule is for the element
    fn is_part_for(&mut self, rule: usize, index: usize, node: NodeId) -> Result<bool, String> {
        let part = &self.rules[rule].parts[index];
        self.compared += 1 + part.ids.len() as i64 + part.classes.len() as i64;
        if self.compared > MAX_SVG_COMPARED {
            return Err(format!(
                "The style sheet of the SVG is compared with its elements more than {MAX_SVG_COMPARED} times."
            ));
        }
        let n = &self.doc.nodes[node];
        if !part.name.is_empty() && part.name != n.local_name() {
            return Ok(false);
        }
        if !part.ids.is_empty() {
            let id = attribute(&n.attributes, "id").unwrap_or("");
            if part.ids.iter().any(|name| name != id) {
                return Ok(false);
            }
        }
        if part.classes.is_empty() {
            return Ok(true);
        }
        let classes = self.classes_of(node);
        Ok(self.rules[rule].parts[index].classes.iter().all(|name| classes.contains(name.as_str())))
    }

    /// The element after those it is in, from the svg element
    pub(crate) fn with_ancestors(&mut self, node: NodeId) -> Vec<NodeId> {
        let doc = self.doc;
        let parents = self.parents.get_or_insert_with(|| parents_of(doc));
        let mut elements = Vec::new();
        let mut element = Some(node);
        while let Some(e) = element {
            elements.push(e);
            element = parents[e];
        }
        elements.reverse();
        elements
    }
}

/// The element each element of the document is in, by their numbers
fn parents_of(doc: &XmlDoc) -> Vec<Option<NodeId>> {
    let mut parents = vec![None; doc.nodes.len()];
    for (element, node) in doc.nodes.iter().enumerate() {
        for &child in &node.children {
            parents[child] = Some(element);
        }
    }
    parents
}

/// The rules of the text of a <style> element whose selectors PDFjet reads, in
/// the order of the text: names of elements, ids, classes and *, one or several
/// together, in other elements or directly in them with >. Selectors of other
/// kinds are left out, and so are the rules in an @media and the like, which
/// are for a dark screen as often as not.
fn parse_svg_style_sheet(text: &str) -> Vec<Rule> {
    // Comments are left out first; they may hold braces. A comment that is not
    // closed runs to the end of the text.
    let mut uncommented = String::new();
    let mut text = text;
    loop {
        let Some(start) = text.find("/*") else {
            uncommented += text;
            break;
        };
        uncommented += &text[..start];
        let Some(end) = text[start + 2..].find("*/").map(|e| e + start + 2) else { break };
        uncommented.push(' ');
        text = &text[end + 2..];
    }
    let mut text = uncommented.as_str();
    let mut rules = Vec::new();
    loop {
        text = text.trim_start_matches(SVG_SPACES);
        if text.starts_with('@') {
            text = after_at_rule(text);
            continue;
        }
        let Some((selectors, rest)) = text.split_once('{') else { return rules };
        let (block, after) = rest.split_once('}').unwrap_or((rest, ""));
        let declarations = Rc::new(parse_svg_declarations(block));
        let work =
            declarations.iter().map(|(_, value)| if value.len() > 64 { value.len() as i64 / 8 } else { 1 }).sum();
        for selector in split_selectors(selectors) {
            if let Some((parts, specificity)) = parse_selector(selector) {
                rules.push(Rule { parts, specificity, declarations: declarations.clone(), work });
            }
        }
        text = after;
    }
}

/// The text after the rule that starts with @ it starts with: after its ; or
/// after the } of its {, whatever is in them
fn after_at_rule(text: &str) -> &str {
    let mut depth = 0i64;
    for (i, b) in text.bytes().enumerate() {
        match b {
            b';' if depth == 0 => return &text[i + 1..],
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth <= 0 {
                    return &text[i + 1..];
                }
            }
            _ => {}
        }
    }
    ""
}

/// The selectors of a rule, split at their commas, those in parentheses and
/// brackets, as of :is(.a, .b), left out
fn split_selectors(text: &str) -> Vec<&str> {
    let mut selectors = Vec::with_capacity(1);
    let mut depth = 0i64;
    let mut start = 0;
    for (i, b) in text.bytes().enumerate() {
        match b {
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth -= 1,
            b',' if depth == 0 => {
                selectors.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    selectors.push(&text[start..]);
    selectors
}

/// The parts of a selector and how specific it is, or None for one of a kind
/// that is left out
fn parse_selector(text: &str) -> Option<(Vec<Compound>, usize)> {
    let mut parts: Vec<Compound> = Vec::new();
    let (mut ids, mut classes, mut names) = (0usize, 0usize, 0usize);
    let mut child = false;
    let text = text.replace('>', " > ");
    for word in text.split(SVG_SPACES).filter(|w| !w.is_empty()) {
        if word == ">" {
            if child || parts.is_empty() {
                return None;
            }
            child = true;
            continue;
        }
        let mut part = Compound { child, ..Compound::default() };
        child = false;
        let mut rest = word;
        while !rest.is_empty() {
            // To the next . or #, past the first character
            let end = rest.char_indices().skip(1).find(|&(_, c)| c == '.' || c == '#').map_or(rest.len(), |(i, _)| i);
            let (name, after) = rest.split_at(end);
            rest = after;
            if let Some(class) = name.strip_prefix('.') {
                part.classes.push(some_name(class)?);
                classes += 1;
            } else if let Some(id) = name.strip_prefix('#') {
                part.ids.push(some_name(id)?);
                ids += 1;
            } else if name != "*" {
                part.name = some_name(name)?;
                names += 1;
            }
        }
        parts.push(part);
    }
    let specificity = ids.min(1000) << 20 | classes.min(1000) << 10 | names.min(1000);
    (!child && !parts.is_empty()).then_some((parts, specificity))
}

/// The text when it is a name of a class, an id or an element alone, without
/// the pseudo-classes and the like of other selectors
fn some_name(text: &str) -> Option<String> {
    let named = |c: char| c == '-' || c == '_' || c.is_ascii_alphanumeric() || c as u32 > 127;
    (!text.is_empty() && text.chars().all(named)).then(|| text.to_string())
}
