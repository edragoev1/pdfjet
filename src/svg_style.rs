//! The style sheets of an SVG file: the rules of its <style> elements, by
//! their selectors, how specific each is, and the elements it is for.

use crate::strings::{fields, trim_space};
use crate::svg_image::attribute;
use crate::svg_state::{Declaration, MAX_SVG_PROPERTY, parse_svg_declarations, without_comments};
use crate::xml_parser::{NodeId, XmlDoc};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// The most declarations the rules of a style sheet apply to elements: N
/// copies of a rule for a class and N elements of it were N x N declarations,
/// 20 s for 416 KB. A map of a million elements that a rule for their name
/// styles is below it.
const MAX_SVG_APPLIED: i64 = 5000000;
/// The most parts of selectors compared with elements
const MAX_SVG_COMPARED: i64 = 50000000;
/// How deep variables of CSS that are of each other go
const MAX_VARIABLE_DEPTH: usize = 10;
/// The spaces of CSS
const SVG_SPACES: [char; 5] = [' ', '\t', '\n', '\r', '\x0c'];

/// A part of a selector that is about one element: its name, or "" for any,
/// its id, the classes it has to have, the tests of its attributes, and whether
/// it is :root, the svg element. child is true when its element is
/// directly in that of the part before it, and false when it is anywhere in it.
#[derive(Default)]
struct Compound {
    name: String,
    ids: Vec<String>,
    classes: Vec<String>,
    attributes: Vec<AttributeTest>,
    root: bool,
    child: bool,
}

/// A test of an attribute in a selector: that there is one, for an operator of
/// 0, or that it is the value, for =, has it among its words, for ~, is it or
/// starts with it and a -, for |, starts with it, for ^, ends with it, for $,
/// or has it somewhere, for *
struct AttributeTest {
    name: String,
    value: String,
    operator: u8,
}

impl AttributeTest {
    /// Whether an element with the value, or with none, passes the test
    fn is_for(&self, value: Option<&str>) -> bool {
        let Some(value) = value else { return false };
        let given = self.value.as_str();
        match self.operator {
            0 => true,
            b'=' => value == given,
            b'|' => value == given || value.strip_prefix(given).is_some_and(|rest| rest.starts_with('-')),
            _ if given.is_empty() => false,
            b'~' => fields(value).contains(&given),
            b'^' => value.starts_with(given),
            b'$' => value.ends_with(given),
            _ => value.contains(given),
        }
    }
}

/// The variables of CSS an element declares, by their names, which start with
/// --, and those it inherits. One of None, of variables that are not there,
/// hides that of an element around it.
#[derive(Default)]
pub(crate) struct SvgVariables {
    values: HashMap<String, Option<String>>,
    parent: Option<Rc<SvgVariables>>,
}

/// The declarations of a rule, shared by its selectors
type Declarations = Rc<Vec<Rc<Declaration>>>;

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
pub(crate) struct StyleSheet {
    doc: Rc<XmlDoc>,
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
    classes: HashMap<NodeId, Rc<HashSet<String>>>,
    /// The element a use names, while it is drawn for it
    copied: Option<NodeId>,
}

impl StyleSheet {
    /// The rules of all the <style> elements of the document, wherever they are
    pub(crate) fn of(doc: &Rc<XmlDoc>) -> StyleSheet {
        let mut sheet = StyleSheet {
            doc: doc.clone(),
            rules: Vec::new(),
            by_id: HashMap::new(),
            by_class: HashMap::new(),
            by_name: HashMap::new(),
            for_any: Vec::new(),
            applied: 0,
            compared: 0,
            parents: None,
            classes: HashMap::new(),
            copied: None,
        };
        // The elements are kept in the order of the document
        for node in doc.nodes.iter().filter(|n| n.local_name() == "style") {
            let kind = trim_space(attribute(&node.attributes, "type").unwrap_or(""));
            if kind.is_empty() || kind.eq_ignore_ascii_case("text/css") {
                sheet.add(parse_svg_style_sheet(&node.text));
            }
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
    fn for_element(&mut self, node: NodeId) -> Result<Vec<Declarations>, String> {
        if self.rules.is_empty() {
            return Ok(Vec::new());
        }
        let doc = self.doc.clone();
        let n = &doc.nodes[node];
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
            for class in self.classes_of(node).iter() {
                indexes.extend(self.by_class.get(class).into_iter().flatten());
            }
        }
        indexes.sort_unstable();
        let mut rules = Vec::with_capacity(indexes.len());
        // The element after those it is in, once asked for
        let mut around = None;
        for index in indexes {
            if around.is_none() && self.rules[index].parts.len() > 1 {
                around = Some(self.matched(node));
            }
            if self.is_for(index, node, around.as_deref().unwrap_or_default())? {
                let rule = &self.rules[index];
                self.applied += rule.work;
                self.check_applied()?;
                rules.push((rule.specificity, rule.declarations.clone()));
            }
        }
        rules.sort_by_key(|&(specificity, _)| specificity);
        Ok(rules.into_iter().map(|(_, declarations)| declarations).collect())
    }

    fn check_applied(&self) -> Result<(), String> {
        if self.applied > MAX_SVG_APPLIED {
            return Err(format!("The style sheet of the SVG applies more than {MAX_SVG_APPLIED} declarations."));
        }
        Ok(())
    }

    /// The declarations for an element in the order they apply: those of the
    /// rules for it, the least specific first, and of its style attribute, and
    /// then those of both that are !important. The variables they use are read.
    pub(crate) fn declarations_for(
        &mut self,
        node: NodeId,
        style: &str,
        variables: &mut Option<Rc<SvgVariables>>,
    ) -> Result<Vec<Rc<Declaration>>, String> {
        let mut rules = self.for_element(node)?;
        rules.push(Rc::new(parse_svg_declarations(style)));
        let mut declarations: Vec<Rc<Declaration>> = Vec::new();
        for important in [false, true] {
            let all = rules.iter().flat_map(|rule| rule.iter());
            declarations.extend(all.filter(|declaration| declaration.important == important).cloned());
        }
        let mut own = SvgVariables::default();
        for declaration in declarations.iter().filter(|declaration| declaration.name.starts_with("--")) {
            own.values.insert(declaration.name.clone(), Some(declaration.value.clone()));
        }
        if own.values.is_empty() {
            return Ok(declarations);
        }
        own.parent = variables.clone();
        // A variable of others has their values here, not where it is used
        let mut read = HashMap::with_capacity(own.values.len());
        for name in declarations.iter().map(|declaration| &declaration.name) {
            if name.starts_with("--") && !read.contains_key(name) {
                let given = own.values[name].as_deref().unwrap_or("");
                read.insert(name.clone(), self.value(given, Some(&own))?.map(Cow::into_owned));
            }
        }
        own.values = read;
        *variables = Some(Rc::new(own));
        Ok(declarations)
    }

    /// The value of a property with its var() read: the variable they name, or
    /// the value after the comma where there is none. None is for one with
    /// neither, or that is longer than a value may be, or that goes too deep, as
    /// variables of each other do.
    pub(crate) fn value<'a>(
        &mut self,
        text: &'a str,
        variables: Option<&SvgVariables>,
    ) -> Result<Option<Cow<'a, str>>, String> {
        if text.len() > MAX_SVG_PROPERTY {
            return Ok(None); // It is no value of a property
        }
        if !text.contains("var(") {
            return Ok(Some(text.into()));
        }
        let value = self.substitute(text, variables, 0);
        self.check_applied()?;
        Ok(value.map(Cow::from))
    }

    fn substitute(&mut self, mut text: &str, variables: Option<&SvgVariables>, depth: usize) -> Option<String> {
        let mut read = String::new();
        while let Some(start) = text.find("var(") {
            read += &text[..start];
            text = &text[start + "var(".len()..];
            let mut open = 1;
            let end = text.bytes().position(|b| {
                open += i64::from(b == b'(') - i64::from(b == b')');
                open == 0
            });
            self.applied += 1 + text.len() as i64 / 64;
            let end = end?;
            if depth == MAX_VARIABLE_DEPTH || read.len() > MAX_SVG_PROPERTY || self.applied > MAX_SVG_APPLIED {
                return None;
            }
            let (name, fallback) = match text[..end].split_once(',') {
                Some((name, fallback)) => (trim_space(name), Some(trim_space(fallback))),
                None => (trim_space(&text[..end]), None),
            };
            let mut value = None;
            let mut around = variables;
            while let Some(own) = around {
                self.applied += 1;
                if let Some(variable) = own.values.get(name) {
                    value = variable.as_deref();
                    break;
                }
                around = own.parent.as_deref();
            }
            let mut value = value.and_then(|value| self.substitute(value, variables, depth + 1));
            if value.is_none()
                && let Some(fallback) = fallback
            {
                value = self.substitute(fallback, variables, depth + 1);
            }
            read += &value?;
            text = &text[end + 1..];
        }
        read += text;
        (read.len() <= MAX_SVG_PROPERTY).then_some(read)
    }

    /// What its rules have cost: the parts of selectors compared with elements
    /// and the declarations applied to them
    pub(crate) fn work(&self) -> i64 {
        self.compared + self.applied
    }

    /// The classes of the element, read once
    fn classes_of(&mut self, node: NodeId) -> Rc<HashSet<String>> {
        let doc = &self.doc;
        let classes = self.classes.entry(node).or_insert_with(|| {
            let names = fields(attribute(&doc.nodes[node].attributes, "class").unwrap_or(""));
            Rc::new(names.into_iter().map(String::from).collect())
        });
        classes.clone()
    }

    /// Whether the rule is for the element: whether its last part is, and the
    /// parts before it are for elements that one is in, in their order. It goes
    /// once along those for each part, whatever is between them.
    fn is_for(&mut self, rule: usize, node: NodeId, elements: &[NodeId]) -> Result<bool, String> {
        let last = self.rules[rule].parts.len() - 1;
        let found = self.is_part_for(rule, last, node)?;
        if !found || last == 0 {
            return Ok(found);
        }
        if last + 1 > elements.len() {
            return Ok(false); // Each part is for an element of its own
        }
        // Whether the parts so far are for the elements up to each, the last of
        // them for that one
        let mut before: Vec<bool> = Vec::new();
        for i in 0..=last {
            let child = self.rules[rule].parts[i].child;
            let mut reached = vec![false; elements.len()];
            self.compared += 1 + elements.len() as i64 / 8;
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
        if !part.name.is_empty() && part.name != n.local_name() || part.root && node != self.doc.root {
            return Ok(false);
        }
        if !part.ids.is_empty() {
            let id = attribute(&n.attributes, "id").unwrap_or("");
            if part.ids.iter().any(|name| name != id) {
                return Ok(false);
            }
        }
        if !part.classes.is_empty() {
            let classes = self.classes_of(node);
            if !self.rules[rule].parts[index].classes.iter().all(|name| classes.contains(name)) {
                return Ok(false);
            }
        }
        let n = &self.doc.nodes[node];
        for test in &self.rules[rule].parts[index].attributes {
            let value = attribute(&n.attributes, &test.name);
            self.compared += 2 + n.attributes.len() as i64 / 8 + value.map_or(0, str::len) as i64 / 64;
            if !test.is_for(value) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The element after those it is in, from the svg element
    pub(crate) fn with_ancestors(&mut self, node: NodeId) -> Vec<NodeId> {
        let doc = &self.doc;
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

    /// The element after those it is in that a selector can name: the copy that
    /// a use draws is in none of those the element it names is in
    fn matched(&mut self, node: NodeId) -> Vec<NodeId> {
        let mut elements = self.with_ancestors(node);
        if let Some(copied) = self.copied
            && let Some(i) = elements.iter().position(|&element| element == copied)
        {
            elements.drain(..i);
        }
        elements
    }

    /// Sets the element a use names, or None while one is read where it is in
    /// the file, as a gradient, a clip path or a marker is, and returns the one
    /// before
    pub(crate) fn set_copied(&mut self, node: Option<NodeId>) -> Option<NodeId> {
        std::mem::replace(&mut self.copied, node)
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
/// the order of the text: names of elements, ids, classes, tests of attributes,
/// :root and *, one or several together, in other elements or directly in them
/// with >. Selectors of other kinds are left out, and so are the rules in an
/// @media and the like, which are for a dark screen as often as not.
fn parse_svg_style_sheet(text: &str) -> Vec<Rule> {
    let uncommented = without_comments(text); // Which may hold braces
    let mut text = &uncommented[..];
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
        let work = declarations.iter().map(|d| if d.value.len() > 64 { d.value.len() as i64 / 8 } else { 1 }).sum();
        for selector in split_selectors(selectors) {
            if let Some((parts, specificity)) = parse_selector(selector) {
                rules.push(Rule { parts, specificity, declarations: declarations.clone(), work });
            }
        }
        text = after;
    }
}

/// The text after the rule that starts with @ it starts with: after its ; or
/// after the } of its {, whatever is in them, in quotes and in parentheses among
/// them, as the url of an @import has a ;
fn after_at_rule(text: &str) -> &str {
    let mut depth = 0i64;
    let mut until = None; // What closes the quotes or the parentheses it is in
    for (i, b) in text.bytes().enumerate() {
        if until.is_some() {
            until = until.filter(|&close| b != close);
            continue;
        }
        match b {
            b'"' | b'\'' => until = Some(b),
            b'(' => until = Some(b')'),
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
            // A test to its ], or a name to the start of the next
            let end = if rest.starts_with('[') {
                rest.find(']').map_or(rest.len(), |i| i + 1)
            } else {
                rest.bytes().skip(1).position(|b| matches!(b, b'.' | b'#' | b'[' | b':')).map_or(rest.len(), |i| i + 1)
            };
            let (name, after) = rest.split_at(end);
            rest = after;
            if name.starts_with('[') {
                part.attributes.push(parse_attribute_test(name)?);
                classes += 1;
            } else if name == ":root" {
                part.root = true;
                classes += 1;
            } else if let Some(class) = name.strip_prefix('.') {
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

/// A test of an attribute, such as [id] and [class="a"], or None for one it
/// cannot read
fn parse_attribute_test(text: &str) -> Option<AttributeTest> {
    let text = text.strip_prefix('[')?.strip_suffix(']')?;
    let Some((mut name, value)) = text.split_once('=') else {
        return Some(AttributeTest { name: some_name(text)?, value: String::new(), operator: 0 });
    };
    let mut operator = b'=';
    if let Some(last @ (b'~' | b'|' | b'^' | b'$' | b'*')) = name.bytes().last() {
        operator = last;
        name = &name[..name.len() - 1];
    }
    let quoted = ['"', '\''].iter().find_map(|&quote| value.strip_prefix(quote)?.strip_suffix(quote));
    let value = match quoted {
        Some(value) => value.to_string(),
        None => some_name(value)?,
    };
    Some(AttributeTest { name: some_name(name)?, value, operator })
}

/// The text when it is a name of a class, an id or an element alone, without
/// the pseudo-classes and the like of other selectors
fn some_name(text: &str) -> Option<String> {
    let named = |c: char| c == '-' || c == '_' || c.is_ascii_alphanumeric() || c as u32 > 127;
    (!text.is_empty() && text.chars().all(named)).then(|| text.to_string())
}
