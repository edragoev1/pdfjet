//! XML read into elements, the parser of PDFjet's SVG images: refused in
//! words that name the line and column of the error. The elements are kept in one list, each with the
//! indexes of the elements in it. The text is read where it is, by the
//! bytes of its UTF-8, not copied into a character each (four bytes for
//! each of its bytes); the lines and columns are counted in characters.
//!
//! A DOCTYPE is refused in the XML of an invoice, and skipped in an SVG. The
//! entities it declares there are read as text, as the namespaces of
//! Illustrator are, and no others: an entity that names a file or a URL reads
//! what it should not, and the ones that stand for each other grow a short
//! document into gigabytes. An SVG may be in ISO-8859-1 or in Windows-1252.

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

// A namespace prefix and the URI it stands for
type Prefix = (String, Rc<str>);

const MAX_DEPTH: usize = 256;
const MAX_ELEMENTS: usize = 1000000;
const MAX_SIZE: usize = 20 << 20;
const NAMESPACE_XML: &str = "http://www.w3.org/XML/1998/namespace";
const NAMESPACE_XMLNS: &str = "http://www.w3.org/2000/xmlns/";

pub type NodeId = usize;

pub struct XmlNode {
    pub name: String,
    /// Where the name is after its prefix
    local: usize,
    /// Shared by the elements of a namespace
    pub namespace: Rc<str>,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<NodeId>,
    pub text: String,
    marks: Vec<usize>,
}

pub enum Content<'a> {
    Text(&'a str),
    Node(NodeId),
}

impl XmlNode {
    fn new(name: String, namespace: Rc<str>) -> XmlNode {
        let local = name.find(':').map_or(0, |c| c + 1);
        XmlNode {
            name,
            local,
            namespace,
            attributes: Vec::new(),
            children: Vec::new(),
            text: String::new(),
            marks: Vec::new(),
        }
    }

    /// The name without its prefix
    pub fn local_name(&self) -> &str {
        &self.name[self.local..]
    }

    fn add_text(&mut self, characters: &str) {
        if !self.children.is_empty() {
            self.marks.push(self.children.len());
            self.marks.push(self.text.len());
        }
        self.text += characters;
    }

    /// The text and the elements in it, in the order of the document
    pub fn content(&self) -> Vec<Content<'_>> {
        let mut out = Vec::new();
        let (mut child, mut from) = (0, 0);
        let mut i = 0;
        while i <= self.marks.len() {
            let (mut next_child, mut to) = (self.children.len(), self.text.len());
            if i < self.marks.len() {
                next_child = self.marks[i];
                to = self.marks[i + 1];
            }
            if to > from {
                out.push(Content::Text(&self.text[from..to]));
                from = to;
            }
            while child < next_child {
                out.push(Content::Node(self.children[child]));
                child += 1;
            }
            i += 2;
        }
        out
    }

    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes.iter().find(|a| a.0 == name).map(|a| a.1.as_str())
    }
}

pub struct XmlDoc {
    pub nodes: Vec<XmlNode>,
    pub root: NodeId,
}

/// The characters of the document: UTF-8, or the UTF-16 of a byte order
/// mark, without it; a document of more than 20 MB refused
pub fn decode_xml(bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > MAX_SIZE {
        return Err("The document is more than 20 MB.".into());
    }
    let utf16 = |b: &[u8], be: bool| {
        let units: Vec<u16> = b
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| if be { u16::from_be_bytes([p[0], p[1]]) } else { u16::from_le_bytes([p[0], p[1]]) })
            .collect();
        let mut s = String::from_utf16_lossy(&units);
        if b.len() % 2 == 1 {
            s.push('\u{fffd}');
        }
        s
    };
    if bytes.len() >= 2 && bytes[0] == 0xfe && bytes[1] == 0xff {
        return Ok(utf16(&bytes[2..], true));
    }
    if bytes.len() >= 2 && bytes[0] == 0xff && bytes[1] == 0xfe {
        return Ok(utf16(&bytes[2..], false));
    }
    if bytes.starts_with(&[0xef, 0xbb, 0xbf]) {
        return Ok(String::from_utf8_lossy(&bytes[3..]).into_owned());
    }
    Ok(String::from_utf8_lossy(bytes).into_owned())
}

/// The characters of an SVG, as decode_xml has them, or those of ISO-8859-1 and
/// Windows-1252, one of each byte, where its declaration says so
pub fn decode_xml_or_latin(bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > MAX_SIZE || !is_latin(bytes) {
        return decode_xml(bytes);
    }
    let character = |b: u8| match b {
        0x80..0xa0 if LATIN_CHARACTERS[b as usize - 0x80] != 0 => {
            char::from_u32(LATIN_CHARACTERS[b as usize - 0x80]).unwrap_or('\u{fffd}')
        }
        _ => b as char,
    };
    Ok(bytes.iter().map(|&b| character(b)).collect())
}

/// The characters of Windows-1252 from 0x80 to 0x9F, which browsers read in
/// ISO-8859-1 too; 0 is one it does not have.
const LATIN_CHARACTERS: [u32; 32] = [
    0x20ac, 0, 0x201a, 0x0192, 0x201e, 0x2026, 0x2020, 0x2021, 0x02c6, 0x2030, 0x0160, 0x2039, 0x0152, 0, 0x017d, 0, 0,
    0x2018, 0x2019, 0x201c, 0x201d, 0x2022, 0x2013, 0x2014, 0x02dc, 0x2122, 0x0161, 0x203a, 0x0153, 0, 0x017e, 0x0178,
];

/// Whether the declaration of the document says that it is in ISO-8859-1 or in
/// Windows-1252, as those of older drawing programs are
fn is_latin(bytes: &[u8]) -> bool {
    let declaration = &bytes[..bytes.len().min(200)];
    let Some(end) = index_of(declaration, "?>", 0, declaration.len()) else { return false };
    if !declaration.starts_with(b"<?xml") {
        return false;
    }
    let declaration = &declaration[..end];
    let Some(encoding) = index_of(declaration, "encoding", 0, end) else { return false };
    let mut i = encoding + "encoding".len();
    while i < end && b" \t\r\n=".contains(&declaration[i]) {
        i += 1;
    }
    if i == end || !b"\"'".contains(&declaration[i]) {
        return false;
    }
    let name = declaration[i + 1..].split(|b| *b == declaration[i]).next().unwrap_or_default();
    [&b"iso-8859-1"[..], b"latin1", b"windows-1252", b"us-ascii"].iter().any(|n| name.eq_ignore_ascii_case(n))
}

/// The document read, a DOCTYPE skipped, as ParseSkippingDoctype reads it
pub fn parse_xml_skipping_doctype(text: &str) -> Result<XmlDoc, String> {
    parse_text(text, true)
}

/// The document of the bytes, UTF-8 or the UTF-16 of
/// a byte order mark, 20 MB at most; a DOCTYPE refused, a prefix no element
/// declares an error. The invoices of PDFjet Pro are read with it.
pub fn parse_xml(bytes: &[u8]) -> Result<XmlDoc, String> {
    parse_text(&decode_xml(bytes)?, false)
}

fn parse_text(text: &str, skip_doctype: bool) -> Result<XmlDoc, String> {
    let text = normalize(text);
    let mut p = Parser::new(&text);
    p.skip_doctype = skip_doctype;
    p.latin = skip_doctype && is_latin(text.as_bytes());
    if let Some((bad, ch)) = text.char_indices().find(|&(_, c)| !is_xml_character(c as u32)) {
        p.skip_to(bad);
        let ch = ch as u32;
        return Err(p.error(&format!("The character U+{ch:04X} is not a character of XML")));
    }
    let root = p.document()?;
    Ok(XmlDoc { nodes: p.nodes, root })
}

/// The text with each CR LF, and each CR, an LF, as XML reads its lines
fn normalize(text: &str) -> Cow<'_, str> {
    if !text.contains('\r') {
        return Cow::Borrowed(text);
    }
    Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
}

fn is_xml_character(ch: u32) -> bool {
    ch == 0x09
        || ch == 0x0a
        || ch == 0x0d
        || (ch >= 0x20 && ch != 0xfffe && ch != 0xffff && !(0xd800..=0xdfff).contains(&ch) && ch <= 0x10ffff)
}

fn is_name(name: &str) -> bool {
    let (mut colons, mut start) = (0, true);
    for c in name.chars() {
        let ch = c as u32;
        if ch == 0x3a {
            colons += 1;
            if start || colons > 1 {
                return false;
            }
            start = true;
        } else if start {
            if !is_name_start(ch) {
                return false;
            }
            start = false;
        } else if !is_name_start(ch) && !is_name_rest(ch) {
            return false;
        }
    }
    !start
}

fn is_name_start(ch: u32) -> bool {
    (0x41..=0x5a).contains(&ch)
        || (0x61..=0x7a).contains(&ch)
        || ch == 0x5f
        || (0xc0..=0xd6).contains(&ch)
        || (0xd8..=0xf6).contains(&ch)
        || (0xf8..=0x2ff).contains(&ch)
        || (0x370..=0x37d).contains(&ch)
        || (0x37f..=0x1fff).contains(&ch)
        || (0x200c..=0x200d).contains(&ch)
        || (0x2070..=0x218f).contains(&ch)
        || (0x2c00..=0x2fef).contains(&ch)
        || (0x3001..=0xd7ff).contains(&ch)
        || (0xf900..=0xfdcf).contains(&ch)
        || (0xfdf0..=0xfffd).contains(&ch)
        || (0x10000..=0xeffff).contains(&ch)
}

fn is_name_rest(ch: u32) -> bool {
    ch == 0x2d
        || ch == 0x2e
        || (0x30..=0x39).contains(&ch)
        || ch == 0xb7
        || (0x300..=0x36f).contains(&ch)
        || (0x203f..=0x2040).contains(&ch)
}

fn is_whitespace(ch: u32) -> bool {
    ch == 0x20 || ch == 0x09 || ch == 0x0a || ch == 0x0d
}

const LT: u32 = 0x3c;
const GT: u32 = 0x3e;
const SLASH: u32 = 0x2f;
const EQUALS: u32 = 0x3d;
const AMPERSAND: u32 = 0x26;
const QUOTE: u32 = 0x22;
const APOSTROPHE: u32 = 0x27;

fn starts_with(xml: &[u8], index: usize, characters: &str) -> bool {
    xml.len() >= index && xml[index..].starts_with(characters.as_bytes())
}

/// Where the characters, of ASCII, are in the bytes from to end: always
/// where a character of the text starts
fn index_of(xml: &[u8], characters: &str, from: usize, end: usize) -> Option<usize> {
    let n = characters.len();
    let mut i = from;
    while i + n <= end {
        if starts_with(xml, i, characters) {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn utf16_len(text: &str) -> usize {
    text.chars().map(|c| if c as u32 > 0xffff { 2 } else { 1 }).sum()
}

fn equal_fold(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.eq_ignore_ascii_case(b)
}

fn prefix_of(name: &str) -> &str {
    name.find(':').map_or("", |c| &name[..c])
}

struct Parser<'a> {
    text: &'a str,
    /// The bytes of the text, which index is in
    xml: &'a [u8],
    index: usize,
    line: usize,
    column: usize,
    open: Vec<NodeId>,
    scopes: Vec<Option<Vec<Prefix>>>,
    elements: usize,
    skip_doctype: bool,
    /// Its declaration has one of the encodings that decode_xml_or_latin reads
    latin: bool,
    nodes: Vec<XmlNode>,
    /// The texts of the entities the DOCTYPE declares, those read already, and
    /// the characters their references have added, MAX_EXPANDED at most
    declared: HashMap<&'a str, &'a str>,
    expanded: HashMap<String, String>,
    added: usize,
}

/// The most characters the references to the entities of a DOCTYPE add to a
/// document, so that a short one does not grow into gigabytes
const MAX_EXPANDED: usize = 1 << 20;

type R<T> = Result<T, String>;

impl<'a> Parser<'a> {
    fn new(text: &'a str) -> Parser<'a> {
        Parser {
            text,
            xml: text.as_bytes(),
            index: 0,
            line: 1,
            column: 1,
            open: Vec::new(),
            scopes: Vec::new(),
            elements: 0,
            skip_doctype: false,
            latin: false,
            nodes: Vec::new(),
            declared: HashMap::new(),
            expanded: HashMap::new(),
            added: 0,
        }
    }

    fn document(&mut self) -> R<NodeId> {
        self.prolog()?;
        let root = self.element()?;
        while self.index < self.xml.len() {
            if is_whitespace(self.peek()) {
                self.next();
            } else if self.starts("<!--") {
                self.comment()?;
            } else if self.starts("<?") {
                self.processing_instruction()?;
            } else {
                return Err(self.error("There is more than the one element of the document"));
            }
        }
        Ok(root)
    }

    fn prolog(&mut self) -> R<()> {
        while self.index < self.xml.len() {
            if is_whitespace(self.peek()) {
                self.next();
            } else if self.index == 0
                && self.starts("<?xml")
                && self.index + 5 < self.xml.len()
                && is_whitespace(self.xml[self.index + 5] as u32)
            {
                self.declaration()?;
            } else if self.starts("<!--") {
                self.comment()?;
            } else if self.starts("<?") {
                self.processing_instruction()?;
            } else if self.starts("<!DOCTYPE") {
                if !self.skip_doctype {
                    return Err(self.error("A document type declaration is not read, as its entities are not"));
                }
                self.doctype()?;
            } else if self.peek() == LT {
                return Ok(());
            } else {
                return Err(self.error("The document starts with text"));
            }
        }
        Err(self.error("The document has no element"))
    }

    fn doctype(&mut self) -> R<()> {
        self.skip_to(self.index + "<!DOCTYPE".len());
        let mut depth = 0i64;
        while self.index < self.xml.len() {
            let ch = self.peek();
            if self.starts("<!ENTITY") {
                self.declare_entity();
            } else if self.starts("<!--") {
                let Some(end) = index_of(self.xml, "-->", self.index + 4, self.xml.len()) else {
                    return Err(self.error("A comment of the document type declaration does not end"));
                };
                self.skip_to(end + 3);
                continue;
            } else if self.starts("<?") {
                let Some(end) = index_of(self.xml, "?>", self.index + 2, self.xml.len()) else {
                    return Err(self.error("A processing instruction of the document type declaration does not end"));
                };
                self.skip_to(end + 2);
                continue;
            } else if ch == QUOTE || ch == APOSTROPHE {
                let quote = self.next();
                while self.index < self.xml.len() && self.peek() != quote {
                    self.next();
                }
                if self.index >= self.xml.len() {
                    return Err(self.error("A string of the document type declaration does not end"));
                }
            } else if ch == 0x5b {
                depth += 1;
            } else if ch == 0x5d {
                depth -= 1;
            } else if ch == GT && depth <= 0 {
                self.next();
                return Ok(());
            }
            self.next();
        }
        Err(self.error("The document type declaration does not end"))
    }

    fn declaration(&mut self) -> R<()> {
        let Some(end) = index_of(self.xml, "?>", self.index, self.xml.len()) else {
            return Err(self.error("The declaration does not end"));
        };
        let start = self.index;
        let declaration = &self.xml[start..end];
        if let Some(encoding) = index_of(declaration, "encoding", 0, declaration.len()) {
            let quote = (encoding + "encoding".len()..declaration.len())
                .find(|&i| declaration[i] as u32 == QUOTE || declaration[i] as u32 == APOSTROPHE);
            let closing = quote.and_then(|q| (q + 1..declaration.len()).find(|&i| declaration[i] == declaration[q]));
            let name = match (quote, closing) {
                (Some(q), Some(c)) => self.text[start + q + 1..start + c].to_string(),
                _ => String::new(),
            };
            if !self.latin && !["UTF-8", "UTF-16", "UTF-16BE", "UTF-16LE"].iter().any(|e| equal_fold(&name, e)) {
                return Err(self.error(&format!("The encoding {name} is not read, only UTF-8 and UTF-16")));
            }
        }
        self.skip_to(end + 2);
        Ok(())
    }

    fn comment(&mut self) -> R<()> {
        let Some(end) = index_of(self.xml, "-->", self.index + 4, self.xml.len()) else {
            return Err(self.error("The comment does not end"));
        };
        if index_of(self.xml, "--", self.index + 4, end).is_some()
            || (end > self.index + 4 && self.xml[end - 1] == b'-')
        {
            return Err(self.error("A comment has -- in it"));
        }
        self.skip_to(end + 3);
        Ok(())
    }

    fn processing_instruction(&mut self) -> R<()> {
        let Some(end) = index_of(self.xml, "?>", self.index + 2, self.xml.len()) else {
            return Err(self.error("The processing instruction does not end"));
        };
        let mut target = self.index + 2;
        while target < end && !is_whitespace(self.xml[target] as u32) {
            target += 1;
        }
        let t = &self.text[self.index + 2..target];
        if equal_fold(t, "xml") {
            return Err(self.error("The XML declaration is not at the start of the document"));
        }
        if !is_name(t) {
            return Err(self.error("The processing instruction has no target"));
        }
        self.skip_to(end + 2);
        Ok(())
    }

    fn element(&mut self) -> R<NodeId> {
        let mut root = None;
        loop {
            if self.index >= self.xml.len() {
                let name = self.open.last().map_or("undefined".to_string(), |&n| self.nodes[n].name.clone());
                return Err(self.error(&format!("The element {name} does not end")));
            }
            if self.starts("<!--") {
                self.comment()?;
            } else if self.starts("<![CDATA[") {
                self.character_data()?;
            } else if self.starts("<?") {
                self.processing_instruction()?;
            } else if self.starts("</") {
                self.close_tag()?;
                if self.open.is_empty()
                    && let Some(r) = root
                {
                    return Ok(r);
                }
            } else if self.peek() == LT {
                if self.open.len() >= MAX_DEPTH {
                    return Err(self.error(&format!("The elements nest more than {MAX_DEPTH} deep")));
                }
                if root.is_some() && self.open.is_empty() {
                    return Err(self.error("There is more than the one element of the document"));
                }
                if self.elements == MAX_ELEMENTS {
                    return Err(self.error(&format!("The document has more than {MAX_ELEMENTS} elements")));
                }
                self.elements += 1;
                let node = self.open_tag()?;
                let r = *root.get_or_insert(node);
                if self.open.is_empty() {
                    return Ok(r);
                }
            } else {
                self.text()?;
            }
        }
    }

    fn open_tag(&mut self) -> R<NodeId> {
        self.next();
        let name = self.name();
        if name.is_empty() {
            return Err(self.error("A tag has no name"));
        }
        if !is_name(&name) {
            return Err(self.error(&format!("The name of the tag {name} is not a name of XML")));
        }
        let mut declared: Option<Vec<(String, Rc<str>)>> = None;
        let mut attributes: Vec<(String, String)> = Vec::new();
        let mut seen: Option<std::collections::HashSet<String>> = None;
        let mut first = true;
        loop {
            let spaced = self.index < self.xml.len() && is_whitespace(self.peek());
            self.skip_whitespace();
            let ch = self.peek();
            if ch == GT || ch == SLASH {
                break;
            }
            if !spaced {
                if first {
                    return Err(self.error(&format!("The name of the tag {name} is not followed by a space")));
                }
                return Err(self.error(&format!("The attributes of {name} are not separated by a space")));
            }
            first = false;
            let an = self.name();
            if an.is_empty() {
                return Err(self.error(&format!("The attributes of {name} are not a name and a value")));
            }
            if !is_name(&an) && an != "xmlns:" {
                return Err(self.error(&format!("The name of the attribute {an} of {name} is not a name of XML")));
            }
            self.skip_whitespace();
            if self.peek() != EQUALS {
                return Err(self.error(&format!("The attribute {an} of {name} has no value")));
            }
            self.next();
            self.skip_whitespace();
            let value = self.attribute_value()?;
            // Each attribute against those before it: by a set once there
            // are many (35,000 attributes, compared each with all before it,
            // took some 600 million compares)
            let twice = if attributes.len() < 16 {
                attributes.iter().any(|a| a.0 == an)
            } else {
                let set = seen.get_or_insert_with(|| attributes.iter().map(|a| a.0.clone()).collect());
                set.contains(&an)
            };
            if twice {
                return Err(self.error(&format!("The attribute {an} of {name} is written twice")));
            }
            if let Some(set) = seen.as_mut() {
                set.insert(an.clone());
            }
            if an == "xmlns" || an.starts_with("xmlns:") {
                let d = declared.get_or_insert_with(Vec::new);
                let mut prefix = String::new();
                if an != "xmlns" {
                    prefix = an["xmlns:".len()..].to_string();
                    if prefix.is_empty() {
                        return Err(self.error(&format!("A namespace of {name} is declared for an empty prefix")));
                    }
                    if value.is_empty() {
                        return Err(self.error(&format!("The prefix {prefix} of {name} is declared as no namespace")));
                    }
                }
                if prefix == "xmlns" || (prefix == "xml") != (value == NAMESPACE_XML) || value == NAMESPACE_XMLNS {
                    return Err(
                        self.error(&format!("The attribute {an} of {name} declares a reserved prefix or namespace"))
                    );
                }
                if let Some(e) = d.iter_mut().find(|e| e.0 == prefix) {
                    e.1 = Rc::from(value.as_str());
                } else {
                    d.push((prefix, Rc::from(value.as_str())));
                }
            }
            attributes.push((an, value));
        }
        let namespace = self.namespace_of(prefix_of(&name), &declared);
        if namespace.is_none() && !self.skip_doctype {
            return Err(self.error(&format!("The prefix {} of {name} is not declared", prefix_of(&name))));
        }
        let mut node = XmlNode::new(name.clone(), namespace.unwrap_or_else(|| Rc::from("")));
        node.attributes = attributes;
        let id = self.nodes.len();
        self.nodes.push(node);
        if let Some(&parent) = self.open.last() {
            self.nodes[parent].children.push(id);
        }
        let empty = self.peek() == SLASH;
        if empty {
            self.next();
        }
        if self.peek() != GT {
            return Err(self.error(&format!("The tag {name} does not end with >")));
        }
        self.next();
        if !empty {
            self.open.push(id);
            self.scopes.push(declared);
        }
        Ok(id)
    }

    fn namespace_of(&self, prefix: &str, declared: &Option<Vec<(String, Rc<str>)>>) -> Option<Rc<str>> {
        if let Some(v) = declared.as_ref().and_then(|d| d.iter().find(|e| e.0 == prefix)) {
            return Some(v.1.clone());
        }
        for scope in self.scopes.iter().rev() {
            if let Some(v) = scope.as_ref().and_then(|d| d.iter().find(|e| e.0 == prefix)) {
                return Some(v.1.clone());
            }
        }
        match prefix {
            "" => Some(Rc::from("")),
            "xml" => Some(Rc::from(NAMESPACE_XML)),
            _ => None,
        }
    }

    fn close_tag(&mut self) -> R<()> {
        self.skip_to(self.index + 2);
        let name = self.name();
        self.skip_whitespace();
        if self.peek() != GT {
            return Err(self.error(&format!("The closing tag of {name} does not end with >")));
        }
        self.next();
        let Some(node) = self.open.pop() else {
            return Err(self.error(&format!("The closing tag of {name} closes no element")));
        };
        self.scopes.pop();
        if self.nodes[node].name != name {
            let n = self.nodes[node].name.clone();
            return Err(self.error(&format!("The element {n} is closed by the tag of {name}")));
        }
        Ok(())
    }

    fn character_data(&mut self) -> R<()> {
        let Some(end) = index_of(self.xml, "]]>", self.index, self.xml.len()) else {
            return Err(self.error("The character data does not end"));
        };
        let Some(&open) = self.open.last() else {
            return Err(self.error("There is text outside the element of the document"));
        };
        let t = &self.text[self.index + "<![CDATA[".len()..end];
        self.nodes[open].add_text(t);
        self.skip_to(end + 3);
        Ok(())
    }

    fn text(&mut self) -> R<()> {
        let mut buf = String::new();
        while self.index < self.xml.len() && self.peek() != LT {
            if self.peek() == 0x5d && self.starts("]]>") {
                return Err(self.error("The text has ]]> in it"));
            }
            let ch = self.next();
            if ch == AMPERSAND {
                let e = self.entity()?;
                buf += &e;
            } else {
                buf.push(char::from_u32(ch).unwrap_or('\u{fffd}'));
            }
        }
        let Some(&open) = self.open.last() else {
            if buf.chars().all(|c| c <= ' ') {
                return Ok(());
            }
            return Err(self.error("There is text outside the element of the document"));
        };
        self.nodes[open].add_text(&buf);
        Ok(())
    }

    /// Keeps the text of the entity whose declaration is next, as
    /// <!ENTITY ns_svg "http://www.w3.org/2000/svg">, the first of its name, as
    /// XML has it. An entity of a file or an address, and one of the DOCTYPE
    /// itself, with a %, are left out. The declaration is not skipped.
    fn declare_entity(&mut self) {
        let spaces = |t: &'a str| t.trim_start_matches([' ', '\t', '\n']);
        let text = self.text;
        let after = &text[self.index + "<!ENTITY".len()..];
        let rest = spaces(after);
        let end = rest.find(|c| !is_name_start(c as u32) && !is_name_rest(c as u32)).unwrap_or(rest.len());
        let (name, rest) = rest.split_at(end);
        let value = spaces(rest);
        if name.is_empty() || value.len() == rest.len() || after.starts_with(name) {
            return;
        }
        if let Some(quote) = value.chars().next().filter(|c| matches!(c, '"' | '\''))
            && let Some(end) = value[1..].find(quote)
        {
            self.declared.entry(name).or_insert(&value[1..1 + end]);
        }
    }

    /// The text of an entity of the DOCTYPE, in which the characters of XML and
    /// the numeric ones are read; markup and another entity of the DOCTYPE are
    /// not.
    fn declared_entity(&mut self, name: &str, value: &str) -> R<String> {
        if !self.expanded.contains_key(name) {
            let mut buf = String::new();
            let mut value = Parser::new(value);
            while value.index < value.xml.len() {
                match value.next() {
                    LT => return Err(self.error(&format!("The entity &{name}; has markup in it, which is not read"))),
                    AMPERSAND => match value.entity() {
                        Ok(characters) => buf += &characters,
                        Err(_) => {
                            return Err(self.error(&format!("The entity &{name}; has an & in it that is not read")));
                        }
                    },
                    0x09 | 0x0a => buf.push(' '),
                    ch => buf.push(char::from_u32(ch).unwrap_or('\u{fffd}')),
                }
            }
            self.expanded.insert(name.to_string(), buf);
        }
        let text = &self.expanded[name];
        self.added += text.chars().count();
        if self.added > MAX_EXPANDED {
            return Err(self.error("The entities of the document type declaration add too much to the document"));
        }
        Ok(text.clone())
    }

    fn entity(&mut self) -> R<String> {
        let end = index_of(self.xml, ";", self.index, self.xml.len());
        let Some(end) = end.filter(|&e| utf16_len(&self.text[self.index..e]) <= 64) else {
            return Err(self.error("An & that is not an entity, such as &amp;"));
        };
        let name = self.text[self.index..end].to_string();
        self.skip_to(end + 1);
        match name.as_str() {
            "lt" => return Ok("<".into()),
            "gt" => return Ok(">".into()),
            "amp" => return Ok("&".into()),
            "quot" => return Ok("\"".into()),
            "apos" => return Ok("'".into()),
            _ => {}
        }
        if let Some(digits) = name.strip_prefix('#') {
            let (digits, hex) = match digits.strip_prefix(['x', 'X']) {
                Some(d) => (d, true),
                None => (digits, false),
            };
            let ok = !digits.is_empty()
                && digits.chars().all(|c| if hex { c.is_ascii_hexdigit() } else { c.is_ascii_digit() });
            let code = if ok {
                u128::from_str_radix(digits, if hex { 16 } else { 10 }).unwrap_or(u128::MAX)
            } else {
                u128::MAX
            };
            if code > 0x7fffffff {
                return Err(self.error(&format!("The character &{name}; is not a number")));
            }
            if !is_xml_character(code as u32) {
                return Err(self.error(&format!("The character &{name}; is not a character of XML")));
            }
            return Ok(char::from_u32(code as u32).map(String::from).unwrap_or_default());
        }
        if let Some(&value) = self.declared.get(name.as_str()) {
            return self.declared_entity(&name, value);
        }
        Err(self.error(&format!("The entity &{name}; is not one of XML, and this reads no others")))
    }

    fn name(&mut self) -> String {
        let start = self.index;
        while self.index < self.xml.len() {
            let ch = self.peek();
            if is_whitespace(ch) || ch == EQUALS || ch == SLASH || ch == GT || ch == LT {
                break;
            }
            self.next();
        }
        self.text[start..self.index].to_string()
    }

    fn attribute_value(&mut self) -> R<String> {
        let quote = self.peek();
        if quote != QUOTE && quote != APOSTROPHE {
            return Err(self.error("The value of an attribute is not in quotes"));
        }
        self.next();
        let mut buf = String::new();
        loop {
            if self.index >= self.xml.len() {
                return Err(self.error("The value of an attribute does not end"));
            }
            let ch = self.next();
            if ch == quote {
                return Ok(buf);
            } else if ch == LT {
                return Err(self.error("The value of an attribute holds a <"));
            } else if ch == AMPERSAND {
                let e = self.entity()?;
                buf += &e;
            } else if ch == 0x09 || ch == 0x0a {
                buf.push(' ');
            } else {
                buf.push(char::from_u32(ch).unwrap_or('\u{fffd}'));
            }
        }
    }

    fn starts(&self, characters: &str) -> bool {
        starts_with(self.xml, self.index, characters)
    }

    fn peek(&self) -> u32 {
        match self.xml.get(self.index) {
            None => 0,
            Some(&b) if b < 0x80 => b as u32,
            Some(_) => self.text[self.index..].chars().next().map_or(0, |c| c as u32),
        }
    }

    fn next(&mut self) -> u32 {
        let ch = self.peek();
        self.index += char::from_u32(ch).map_or(1, char::len_utf8);
        if ch == 0x0a {
            self.line += 1;
            self.column = 1;
        } else if ch > 0xffff {
            self.column += 2;
        } else {
            self.column += 1;
        }
        ch
    }

    /// To the byte, a character at a time, the line and column counted
    fn skip_to(&mut self, to: usize) {
        while self.index < to && self.index < self.xml.len() {
            self.next();
        }
    }

    fn skip_whitespace(&mut self) {
        while self.index < self.xml.len() && is_whitespace(self.peek()) {
            self.next();
        }
    }

    fn error(&self, message: &str) -> String {
        format!("{message}, at line {} column {}", self.line, self.column)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(text: &str) -> String {
        parse_xml_skipping_doctype(text).err().unwrap_or_default()
    }

    #[test]
    fn a_skipped_doctype_gives_no_entities_that_attack_a_reader() {
        for (text, start) in [
            (r#"<!DOCTYPE a [<!ENTITY x SYSTEM "file:///etc/passwd">]><a>&x;</a>"#, "The entity &x; is not one of XML"),
            (
                r#"<!DOCTYPE a [<!ENTITY a "xx"><!ENTITY b "&a;&a;">]><a>&b;</a>"#,
                "The entity &b; has an & in it that is not read",
            ),
            (r#"<!DOCTYPE a [<!ENTITY x "<b/>">]><a>&x;</a>"#, "The entity &x; has markup in it"),
        ] {
            assert!(message(text).starts_with(start), "{text}: {}", message(text));
        }
        assert!(message(r#"<!DOCTYPE a [<!ENTITY x "y">"#).contains("does not end"));
        // The characters they add have a limit
        let long = format!(r#"<!DOCTYPE a [<!ENTITY x "{}">]><a>{}</a>"#, "x".repeat(100_000), "&x;".repeat(11));
        assert!(message(&long).starts_with("The entities of the document type declaration add too much"));
    }

    #[test]
    fn the_entities_of_text_of_a_skipped_doctype_are_read() {
        let doc = parse_xml_skipping_doctype(
            r##"<!DOCTYPE svg [
	<!ENTITY ns_svg "http://www.w3.org/2000/svg"><!-- <!ENTITY red "blue"> -->
	<!ENTITY % red "blue"><!ENTITY red 'fill:&quot;#f&#48;0"'><!ENTITY red "second">
]><svg xmlns="&ns_svg;" style="&red;">a &red; b</svg>"##,
        )
        .unwrap();
        let svg = &doc.nodes[doc.root];
        assert_eq!(svg.attribute("style"), Some(r##"fill:"#f00""##));
        assert_eq!(svg.text, r##"a fill:"#f00" b"##);
    }

    #[test]
    fn latin_is_read_where_the_doctype_is_skipped() {
        let document = b"<?xml version='1.0' encoding='ISO-8859-1'?><!DOCTYPE svg><a b=\"caf\xe9 \x93\x81\"/>";
        let doc = parse_xml_skipping_doctype(&decode_xml_or_latin(document).unwrap()).unwrap();
        assert_eq!(doc.nodes[doc.root].attribute("b"), Some("caf\u{e9} \u{201c}\u{81}"));
        assert!(parse_xml(b"<?xml version='1.0' encoding='ISO-8859-1'?><a/>").is_err(), "read as a message");
        assert!(message("<?xml version='1.0' encoding='KOI8-R'?><a/>").contains("KOI8-R"));
    }
}
