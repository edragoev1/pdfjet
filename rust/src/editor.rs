//! Editing existing PDFs: the pages of PDFs that were read, in any order,
//! any of them left out, turned, and drawn on, with new pages between them,
//! written as a new PDF 1.7 (14 December 2026). Java's merge and its pages
//! read, apart from Pdf, which makes only accessible PDFs: the pages of a
//! PDF that was read were not made for PDF/UA or PDF/A, so the PDF written
//! claims neither.
//!
//! What is drawn on a page goes into a form XObject of its own, drawn over
//! the page's content: it is drawn by the engine as on a page of Pdf, its
//! fonts, images and graphics states named in the engine's resources, which
//! cannot clash with the names of the page's. It is an artifact, as it is
//! no part of the page's tagged content.
//!
//! ```no_run
//! use pdfjet::editor::PdfEditor;
//! use pdfjet::pdf::{PdfOptions, joined};
//!
//! let mut editor = PdfEditor::new(PdfOptions::default());
//! let doc = editor.read(std::fs::read("in.pdf").unwrap()).unwrap();
//! let pages = editor.add_pages_except(doc, &[2]).unwrap(); // Page 2 deleted
//! editor.set_rotation(pages[0], editor.rotation(pages[0]) + 90);
//! std::fs::write("out.pdf", joined(editor.complete().unwrap())).unwrap();
//! ```
//!
//! The parts of a PDF read that belong to the whole document are left out,
//! as Java's merge leaves them out: its bookmarks, form fields, tagging and
//! named destinations. Its title, author, subject, keywords and creator are
//! kept, those of the first PDF whose pages are written, unless set.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::fastfloat::{EARLIER_ERROR, format_float32};
use crate::font::FontId;
use crate::font_embedding::add_embedded_fonts;
use crate::page::{Page, PageRef};
use crate::pdf::{Core, Out, PRODUCER, PageId, Pdf, PdfOptions, Pieces};
use crate::pdf_obj::{
    PdfObj, dict_entry_index, dict_value_end, is, is_object_reference, object_value_tokens, to_integer,
};
use crate::pdf_reader::read_document;

/// A PDF that was read, by the order it was read in: 0 for the first
pub type DocId = usize;

/// The entries a page inherits from the nodes of its page tree
const INHERITED: [&str; 4] = ["/Resources", "/MediaBox", "/CropBox", "/Rotate"];

/// The content an overlay has when nothing was drawn on it
const NOTHING_DRAWN: &[u8] = b"/Artifact BMC\nEMC\n";

/// The name of the overlay in the page's /XObject resources
const OVERLAY_NAME: &str = "/PDFjetOverlay";

type Tokens = Vec<Vec<u8>>;

/// A page of a PDF that was read
struct ReadPage {
    /// The number of its object
    number: i64,
    /// The entries it inherits, which it has not of its own
    inherited: Vec<(&'static str, Tokens)>,
    /// Its /MediaBox: the lower left corner, the width and the height
    media_box: [f64; 4],
    rotation: i64,
}

struct Document {
    objects: Vec<PdfObj>,
    pages: Vec<ReadPage>,
    /// The numbers of the page objects, and of the nodes of the page tree
    page_set: HashSet<i64>,
    tree_nodes: HashSet<i64>,
    /// The tokens of the information dictionary, or empty
    info: Tokens,
}

enum Source {
    /// The page of a document, counted from 0
    Read(DocId, usize),
    Blank,
}

/// A page of the PDF written: its overlay is the page of the same number in
/// the engine's PDF
struct OutPage {
    source: Source,
    rotation: i64,
}

/// What an editor writes: the PDFs read and the pages written, of which
/// the engine's PDF has the overlays (a Session of draw_api edits with it)
#[derive(Default)]
pub struct Edits {
    docs: Vec<Document>,
    out: Vec<OutPage>,
    title: Option<String>,
    author: Option<String>,
    subject: Option<String>,
    keywords: Option<String>,
    creator: Option<String>,
}

/// A PDF made of the pages of PDFs that were read, and of new ones
pub struct PdfEditor {
    /// The engine's PDF, whose pages are the overlays of the pages written,
    /// and whose fonts and images they draw with
    pub pdf: Pdf,
    pub edits: Edits,
}

fn object_at(objects: &[PdfObj], number: i64) -> Option<&PdfObj> {
    if number < 1 || number as usize > objects.len() {
        return None;
    }
    let obj = &objects[number as usize - 1];
    if obj.dict.is_empty() { None } else { Some(obj) }
}

fn value_of(obj: &PdfObj) -> &[Vec<u8>] {
    object_value_tokens(&obj.dict)
}

/// The value of an entry of the dictionary, or None
fn entry<'a>(tokens: &'a [Vec<u8>], key: &str) -> Option<&'a [Vec<u8>]> {
    let i = dict_entry_index(tokens, key)?;
    Some(&tokens[i + 1..dict_value_end(tokens, i + 1)])
}

fn is_reference(value: &[Vec<u8>]) -> bool {
    value.len() == 3 && is_object_reference(value, 0)
}

/// The value, or the value of the object it refers to
fn resolved<'a>(objects: &'a [PdfObj], value: &'a [Vec<u8>]) -> &'a [Vec<u8>] {
    if is_reference(value) {
        return object_at(objects, to_integer(&value[0])).map_or(&[], value_of);
    }
    value
}

fn number_of(token: &[u8]) -> Option<f64> {
    std::str::from_utf8(token).ok()?.parse::<f64>().ok().filter(|n| n.is_finite())
}

/// The rotation of a /Rotate: 0, 90, 180 or 270, and 0 for one that is
/// not a multiple of 90
fn rotation_of(value: Option<&[Vec<u8>]>) -> i64 {
    let degrees = value.filter(|v| v.len() == 1).and_then(|v| number_of(&v[0])).unwrap_or(0.0);
    if degrees.fract() != 0.0 || degrees as i64 % 90 != 0 {
        return 0;
    }
    (degrees as i64).rem_euclid(360)
}

/// The lower left corner, the width and the height of a box, Letter for one
/// that is not four numbers
fn box_of(objects: &[PdfObj], value: Option<&[Vec<u8>]>) -> [f64; 4] {
    let tokens = value.map_or(&[][..], |v| resolved(objects, v));
    let numbers: Vec<f64> = tokens.iter().filter_map(|t| number_of(t)).collect();
    if tokens.len() != 6 || numbers.len() != 4 {
        return [0.0, 0.0, 612.0, 792.0];
    }
    let (x1, y1, x2, y2) = (numbers[0], numbers[1], numbers[2], numbers[3]);
    [x1.min(x2), y1.min(y2), (x2 - x1).abs(), (y2 - y1).abs()]
}

/// Sets the value of an entry of the dictionary, adding it at the end
fn set_entry(tokens: &mut Tokens, key: &str, value: Tokens) {
    if tokens.is_empty() || !is(&tokens[0], "<<") {
        return;
    }
    if let Some(i) = dict_entry_index(tokens, key) {
        let end = dict_value_end(tokens, i + 1);
        tokens.splice(i + 1..end, value);
    } else {
        let end = dict_value_end(tokens, 0) - 1; // The closing >>
        tokens.splice(end..end, std::iter::once(key.as_bytes().to_vec()).chain(value));
    }
}

fn remove_entry(tokens: &mut Tokens, key: &str) {
    if let Some(i) = dict_entry_index(tokens, key) {
        let end = dict_value_end(tokens, i + 1);
        tokens.drain(i..end);
    }
}

fn reference(number: i64) -> Tokens {
    vec![number.to_string().into_bytes(), b"0".to_vec(), b"R".to_vec()]
}

/// The pages of the page tree, in their order, and the nodes of the tree.
/// The root is the node that the catalog's /Pages names; with no catalog, as
/// in a PDF whose trailer is lost, the first node with no /Parent.
fn page_tree(objects: &[PdfObj], root: i64) -> (Vec<ReadPage>, HashSet<i64>) {
    let mut top = object_at(objects, root)
        .and_then(|catalog| entry(value_of(catalog), "/Pages"))
        .filter(|v| is_reference(v))
        .map_or(0, |v| to_integer(&v[0]));
    if object_at(objects, top).is_none_or(|o| entry(value_of(o), "/Kids").is_none()) {
        top = objects
            .iter()
            .find(|o| {
                let v = value_of(o);
                entry(v, "/Type").is_some_and(|t| t.len() == 1 && is(&t[0], "/Pages")) && entry(v, "/Parent").is_none()
            })
            .map_or(0, |o| o.number);
    }
    let mut pages = Vec::new();
    let mut nodes = HashSet::new();
    let mut visited = HashSet::new();
    let mut stack: Vec<(i64, Vec<(&'static str, Tokens)>)> = vec![(top, Vec::new())];
    while let Some((number, inherited)) = stack.pop() {
        if !visited.insert(number) {
            continue; // A tree that names a node twice, or itself
        }
        let Some(obj) = object_at(objects, number) else { continue };
        let value = value_of(obj);
        let is_page = entry(value, "/Type").is_some_and(|t| t.len() == 1 && is(&t[0], "/Page"));
        if let Some(kids) = entry(value, "/Kids").filter(|_| !is_page) {
            nodes.insert(number);
            let mut passed = inherited.clone();
            for key in INHERITED {
                if let Some(own) = entry(value, key) {
                    passed.retain(|(k, _)| *k != key);
                    passed.push((key, own.to_vec()));
                }
            }
            let kids = resolved(objects, kids);
            let mut numbers = Vec::new();
            let mut i = 0;
            while i < kids.len() {
                if is_object_reference(kids, i) {
                    numbers.push(to_integer(&kids[i]));
                    i += 3;
                } else {
                    i += 1;
                }
            }
            for kid in numbers.into_iter().rev() {
                stack.push((kid, passed.clone()));
            }
            continue;
        }
        let missing: Vec<(&'static str, Tokens)> =
            inherited.into_iter().filter(|(key, _)| entry(value, key).is_none()).collect();
        let own_or_inherited = |key: &str| -> Option<&[Vec<u8>]> {
            entry(value, key).or_else(|| missing.iter().find(|(k, _)| *k == key).map(|(_, v)| v.as_slice()))
        };
        let media_box = box_of(objects, own_or_inherited("/MediaBox"));
        let rotation = rotation_of(own_or_inherited("/Rotate").map(|v| resolved(objects, v)));
        pages.push(ReadPage { number, inherited: missing, media_box, rotation });
    }
    (pages, nodes)
}

/// The objects copied into the PDF written, each under a number of its own
struct Copier {
    /// The pages of each document that are written, by their numbers: the
    /// number of the first page written of each
    page_target: Vec<HashMap<i64, i64>>,
    copied: Vec<HashMap<i64, i64>>,
    queue: Vec<(DocId, i64)>,
}

impl Copier {
    /// The tokens with the references renumbered, and the objects they refer
    /// to queued to be copied: a reference to a page that is not written, a
    /// node of the page tree, the catalog or an object the PDF does not have
    /// is null
    fn renumbered(&mut self, core: &mut Core, docs: &[Document], d: DocId, tokens: &[Vec<u8>]) -> Tokens {
        let mut out = Vec::with_capacity(tokens.len());
        let mut i = 0;
        while i < tokens.len() {
            if !is_object_reference(tokens, i) {
                out.push(tokens[i].clone());
                i += 1;
                continue;
            }
            let n = to_integer(&tokens[i]);
            i += 3;
            let doc = &docs[d];
            let target = if let Some(&t) = self.page_target[d].get(&n) {
                Some(t)
            } else if doc.page_set.contains(&n) || doc.tree_nodes.contains(&n) || !copied_object(doc, n) {
                None
            } else if let Some(&t) = self.copied[d].get(&n) {
                Some(t)
            } else {
                let t = core.reserve_obj_number();
                self.copied[d].insert(n, t);
                self.queue.push((d, n));
                Some(t)
            };
            match target {
                Some(t) => out.extend(reference(t)),
                None => out.push(b"null".to_vec()),
            }
        }
        out
    }
}

/// Whether an object a page uses is copied: not the catalog, nor a stream
/// of the cross-reference or of objects
fn copied_object(doc: &Document, number: i64) -> bool {
    let Some(obj) = object_at(&doc.objects, number) else { return false };
    let kind = entry(value_of(obj), "/Type");
    !kind.is_some_and(|t| t.len() == 1 && (is(&t[0], "/Catalog") || is(&t[0], "/ObjStm") || is(&t[0], "/XRef")))
}

fn write_tokens(core: &mut Core, tokens: &[Vec<u8>]) {
    let mut line = Vec::with_capacity(tokens.iter().map(|t| t.len() + 1).sum::<usize>() + 1);
    for (i, t) in tokens.iter().enumerate() {
        if i > 0 {
            line.push(b' ');
        }
        line.extend_from_slice(t);
    }
    line.push(b'\n');
    core.bytes_owned(line);
}

impl Edits {
    /// Reads a PDF whose pages are to be written: its number
    pub fn read(&mut self, pdf: Vec<u8>) -> Result<DocId, String> {
        self.read_with(pdf, "")
    }

    /// read of an encrypted PDF, opened with its user or owner password
    #[cfg(feature = "encryption")]
    pub fn read_with_password(&mut self, pdf: Vec<u8>, password: &str) -> Result<DocId, String> {
        self.read_with(pdf, password)
    }

    fn read_with(&mut self, pdf: Vec<u8>, password: &str) -> Result<DocId, String> {
        let read = read_document(pdf, password)?;
        let (pages, tree_nodes) = page_tree(&read.objects, read.root);
        if pages.is_empty() {
            return Err("The PDF has no pages.".into());
        }
        let page_set = pages.iter().map(|p| p.number).collect();
        let info = object_at(&read.objects, read.info)
            .map(|o| value_of(o).to_vec())
            .filter(|v| v.first().is_some_and(|t| is(t, "<<")))
            .unwrap_or_default();
        self.docs.push(Document { objects: read.objects, pages, page_set, tree_nodes, info });
        Ok(self.docs.len() - 1)
    }

    fn doc(&self, doc: DocId) -> Result<&Document, String> {
        self.docs.get(doc).ok_or_else(|| format!("No PDF was read as number {doc}."))
    }

    /// The number of pages of a PDF that was read
    pub fn page_count(&self, doc: DocId) -> usize {
        self.docs.get(doc).map_or(0, |d| d.pages.len())
    }

    /// Adds a page of the size, as the next page of the PDF written: a page
    /// inserted after the pages added before it
    pub fn new_page(&mut self, pdf: &mut Pdf, width: f64, height: f64) -> Result<PageId, String> {
        let page = Page::new(width, height)?;
        Ok(self.add_out_page(pdf, OutPage { source: Source::Blank, rotation: 0 }, page))
    }

    fn add_out_page(&mut self, pdf: &mut Pdf, out: OutPage, page: Page) -> PageId {
        pdf.pages.push(page);
        self.out.push(out);
        let id = self.out.len() - 1;
        // Whatever is drawn on it is an artifact: no part of the tagged
        // content of the page, if it has any
        pdf.page(id).add_artifact_bmc();
        id
    }

    fn add_read_page(&mut self, pdf: &mut Pdf, doc: DocId, index: usize) -> Result<PageId, String> {
        let page = &self.doc(doc)?.pages[index];
        let [_, _, w, h] = page.media_box;
        let rotation = page.rotation;
        let overlay = Page::new(w.clamp(3.0, 14400.0), h.clamp(3.0, 14400.0))?;
        Ok(self.add_out_page(pdf, OutPage { source: Source::Read(doc, index), rotation }, overlay))
    }

    /// Adds a page of a PDF that was read, counted from 1, as the next page
    /// of the PDF written: its number in the PDF written, to draw on it
    pub fn add_page(&mut self, pdf: &mut Pdf, doc: DocId, number: usize) -> Result<PageId, String> {
        let count = self.doc(doc)?.pages.len();
        if number < 1 || number > count {
            return Err(format!("The document has no page {number}."));
        }
        self.add_read_page(pdf, doc, number - 1)
    }

    /// Adds the listed pages of a PDF that was read, counted from 1, in the
    /// order listed: add_pages(doc, &[3, 1, 2]) puts them in another order.
    /// A page the document does not have, or one listed twice, is refused.
    pub fn add_pages(&mut self, pdf: &mut Pdf, doc: DocId, numbers: &[usize]) -> Result<Vec<PageId>, String> {
        let count = self.doc(doc)?.pages.len();
        let mut seen = HashSet::new();
        for &number in numbers {
            if number < 1 || number > count {
                return Err(format!("The document has no page {number}."));
            }
            if !seen.insert(number) {
                return Err(format!("Page {number} is listed twice."));
            }
        }
        numbers.iter().map(|&n| self.add_read_page(pdf, doc, n - 1)).collect()
    }

    /// Adds every page of a PDF that was read
    pub fn add_all_pages(&mut self, pdf: &mut Pdf, doc: DocId) -> Result<Vec<PageId>, String> {
        let count = self.doc(doc)?.pages.len();
        (0..count).map(|i| self.add_read_page(pdf, doc, i)).collect()
    }

    /// Adds every page of a PDF that was read but the listed ones, counted
    /// from 1: this is how pages are deleted. A page the document does not
    /// have is refused.
    pub fn add_pages_except(&mut self, pdf: &mut Pdf, doc: DocId, numbers: &[usize]) -> Result<Vec<PageId>, String> {
        let count = self.doc(doc)?.pages.len();
        if let Some(n) = numbers.iter().find(|&&n| n < 1 || n > count) {
            return Err(format!("The document has no page {n}."));
        }
        let left: HashSet<usize> = numbers.iter().copied().collect();
        (1..=count).filter(|n| !left.contains(n)).map(|n| self.add_read_page(pdf, doc, n - 1)).collect()
    }

    /// How far a page of the PDF written is turned clockwise when it is
    /// displayed: 0, 90, 180 or 270, as its /Rotate says unless it was set
    pub fn rotation(&self, page: PageId) -> i64 {
        self.out.get(page).map_or(0, |p| p.rotation)
    }

    /// Turns a page clockwise when it is displayed: a page scanned on its
    /// side is turned with set_rotation(page, rotation(page) + 90). Any
    /// multiple of 90; another angle is ignored, as Page.setRotation of
    /// Java ignores it. What is drawn on the page is drawn as on the page
    /// not turned.
    pub fn set_rotation(&mut self, page: PageId, degrees: i64) {
        if degrees % 90 != 0 {
            return;
        }
        if let Some(p) = self.out.get_mut(page) {
            p.rotation = degrees.rem_euclid(360);
        }
    }

    pub fn set_title(&mut self, title: &str) {
        self.title = Some(title.to_string());
    }

    pub fn set_author(&mut self, author: &str) {
        self.author = Some(author.to_string());
    }

    pub fn set_subject(&mut self, subject: &str) {
        self.subject = Some(subject.to_string());
    }

    pub fn set_keywords(&mut self, keywords: &str) {
        self.keywords = Some(keywords.to_string());
    }

    pub fn set_creator(&mut self, creator: &str) {
        self.creator = Some(creator.to_string());
    }

    /// The PDF written, in pieces (pdf::joined joins them)
    pub fn complete(self, mut pdf: Pdf) -> Result<Pieces, String> {
        if let Some(t) = pdf.core.thrown.take() {
            return Err(t);
        }
        if self.out.is_empty() {
            return Err("A PDF needs at least one page.".into());
        }
        for id in 0..self.out.len() {
            pdf.page(id).add_emc();
            let Pdf { pages, core, .. } = &mut pdf;
            pages[id].check_balanced(core);
        }
        if let Some(f) = pdf.core.failure() {
            return Err(format!("{EARLIER_ERROR}{f}"));
        }
        if !pdf.core.annots.is_empty() {
            return Err("Links and annotations cannot be drawn on the pages of a PDF that was read.".into());
        }
        add_embedded_fonts(&mut pdf)?;
        let resources = pdf.add_resources_object();
        let compression = pdf.compression;
        let core = &mut pdf.core;
        let pages_obj = core.reserve_obj_number();
        let page_numbers: Vec<i64> = self.out.iter().map(|_| core.reserve_obj_number()).collect();
        let mut copier = Copier {
            page_target: vec![HashMap::new(); self.docs.len()],
            copied: vec![HashMap::new(); self.docs.len()],
            queue: Vec::new(),
        };
        for (k, out) in self.out.iter().enumerate() {
            if let Source::Read(d, i) = out.source {
                copier.page_target[d].entry(self.docs[d].pages[i].number).or_insert(page_numbers[k]);
            }
        }

        for (k, out) in self.out.iter().enumerate() {
            let content = pdf.pages[k].take_content();
            let drawn = content != NOTHING_DRAWN;
            let (width, height) = (pdf.pages[k].width, pdf.pages[k].height);
            let core = &mut pdf.core;
            let mut page: Tokens = match out.source {
                Source::Blank => {
                    let contents = if drawn {
                        core.new_obj();
                        core.s("<<\n");
                        core.stream(&content, compression);
                        core.end_obj();
                        format!("/Contents {} 0 R ", core.obj_number())
                    } else {
                        String::new()
                    };
                    let text = format!(
                        "<< /Type /Page /MediaBox [ 0 0 {} {} ] /Resources {resources} 0 R {contents}>>",
                        format_float32(width),
                        format_float32(height)
                    );
                    text.split(' ').map(|t| t.as_bytes().to_vec()).collect()
                }
                Source::Read(d, i) => {
                    let doc = &self.docs[d];
                    let read = &doc.pages[i];
                    let obj = object_at(&doc.objects, read.number).ok_or("A page of the PDF is missing.")?;
                    let mut tokens = value_of(obj).to_vec();
                    for (key, value) in &read.inherited {
                        set_entry(&mut tokens, key, value.clone());
                    }
                    remove_entry(&mut tokens, "/Parent");
                    if drawn {
                        // The resources and their /XObject inside the page, to
                        // name the overlay among them
                        let own = entry(&tokens, "/Resources").map(|v| resolved(&doc.objects, v).to_vec());
                        let mut res = own
                            .filter(|v| v.first().is_some_and(|t| is(t, "<<")))
                            .unwrap_or_else(|| vec![b"<<".to_vec(), b">>".to_vec()]);
                        let xobjects = entry(&res, "/XObject").map(|v| resolved(&doc.objects, v).to_vec());
                        let xobjects = xobjects
                            .filter(|v| v.first().is_some_and(|t| is(t, "<<")))
                            .unwrap_or_else(|| vec![b"<<".to_vec(), b">>".to_vec()]);
                        set_entry(&mut res, "/XObject", xobjects);
                        set_entry(&mut tokens, "/Resources", res);
                    }
                    let mut tokens = copier.renumbered(core, &self.docs, d, &tokens);
                    if drawn {
                        let [x0, y0, _, _] = read.media_box;
                        core.new_obj();
                        core.s("<<\n/Type /XObject\n/Subtype /Form\n/BBox [0 0 ");
                        core.float32(width)?;
                        core.s(" ");
                        core.float32(height)?;
                        core.s(&format!("]\n/Resources {resources} 0 R\n"));
                        core.stream(&content, compression);
                        core.end_obj();
                        let overlay = core.obj_number();
                        // The name of the overlay, one the page does not have
                        let mut res = entry(&tokens, "/Resources").map(<[_]>::to_vec).unwrap_or_default();
                        let mut xobjects = entry(&res, "/XObject").map(<[_]>::to_vec).unwrap_or_default();
                        let mut name = OVERLAY_NAME.to_string();
                        let mut n = 1;
                        while dict_entry_index(&xobjects, &name).is_some() {
                            n += 1;
                            name = format!("{OVERLAY_NAME}{n}");
                        }
                        set_entry(&mut xobjects, &name, reference(overlay));
                        set_entry(&mut res, "/XObject", xobjects);
                        set_entry(&mut tokens, "/Resources", res);
                        // The page's content between q and Q, the overlay after it
                        core.new_obj();
                        core.s("<<\n");
                        core.stream(b"q\n", false);
                        core.end_obj();
                        let before = core.obj_number();
                        let mut draw = String::from("Q\nq\n");
                        if x0 != 0.0 || y0 != 0.0 {
                            draw += &format!("1 0 0 1 {} {} cm\n", format_float32(x0), format_float32(y0));
                        }
                        draw += &format!("{name} Do\nQ\n");
                        core.new_obj();
                        core.s("<<\n");
                        core.stream(draw.as_bytes(), false);
                        core.end_obj();
                        let after = core.obj_number();
                        let mut contents = vec![b"[".to_vec()];
                        contents.extend(reference(before));
                        if let Some(value) = entry(&tokens, "/Contents") {
                            if is(&value[0], "[") {
                                contents.extend_from_slice(&value[1..value.len() - 1]);
                            } else if value.len() == 3 {
                                contents.extend_from_slice(value);
                            }
                        }
                        contents.extend(reference(after));
                        contents.push(b"]".to_vec());
                        set_entry(&mut tokens, "/Contents", contents);
                    }
                    tokens
                }
            };
            set_entry(&mut page, "/Parent", reference(pages_obj));
            if out.rotation != 0 || entry(&page, "/Rotate").is_some() {
                set_entry(&mut page, "/Rotate", vec![out.rotation.to_string().into_bytes()]);
            }
            core.begin_reserved_obj(page_numbers[k]);
            write_tokens(core, &page);
            core.end_obj();
        }

        // The objects the pages use, and those they use
        let core = &mut pdf.core;
        while let Some((d, old)) = copier.queue.pop() {
            let number = copier.copied[d][&old];
            let doc = &self.docs[d];
            let obj = object_at(&doc.objects, old).expect("queued objects exist");
            let mut tokens = copier.renumbered(core, &self.docs, d, value_of(obj));
            core.begin_reserved_obj(number);
            match obj.stream() {
                Some(stream) => {
                    set_entry(&mut tokens, "/Length", vec![stream.len().to_string().into_bytes()]);
                    write_tokens(core, &tokens);
                    core.s("stream\n");
                    core.bytes(stream);
                    core.s("\nendstream\n");
                }
                _ => write_tokens(core, &tokens),
            }
            core.end_obj();
        }

        // The page tree, the information dictionary and the catalog
        core.begin_reserved_obj(pages_obj);
        let kids: String = page_numbers.iter().map(|n| format!("{n} 0 R ")).collect();
        core.s(&format!("<<\n/Type /Pages\n/Kids [ {kids}]\n/Count {}\n>>\n", page_numbers.len()));
        core.end_obj();
        let kept = self
            .out
            .iter()
            .find_map(|o| if let Source::Read(d, _) = o.source { Some(&self.docs[d].info) } else { None });
        let date = pdf.date_string();
        let core = &mut pdf.core;
        core.new_obj();
        core.s("<<\n");
        for (key, set) in [
            ("/Title", &self.title),
            ("/Author", &self.author),
            ("/Subject", &self.subject),
            ("/Keywords", &self.keywords),
            ("/Creator", &self.creator),
        ] {
            if let Some(text) = set {
                core.s(key);
                core.s(" ");
                core.text_string(text);
                core.s("\n");
            } else if let Some(value) = kept.and_then(|info| entry(info, key))
                && value.len() == 1
                && (value[0].starts_with(b"(") || (value[0].starts_with(b"<") && !is(&value[0], "<<")))
            {
                core.s(key);
                core.s(" ");
                core.bytes(&value[0]);
                core.s("\n");
            }
        }
        core.s("/Producer ");
        core.text_string(PRODUCER);
        core.s("\n/CreationDate ");
        core.byte_string(&date);
        core.s("\n>>\n");
        core.end_obj();
        let info = core.obj_number();
        core.new_obj();
        core.s(&format!("<<\n/Type /Catalog\n/Pages {pages_obj} 0 R\n>>\n"));
        core.end_obj();
        let root = core.obj_number();
        let trailer = pdf.trailer_of(info, root)?;
        pdf.core.s(&trailer);
        Ok(std::mem::replace(&mut pdf.core.out, Out::new()).into_pieces())
    }
}

impl PdfEditor {
    /// An editor of the options: the date and the ID of the PDF written, and
    /// whether its content streams are compressed. Its compliance is not
    /// used: the PDF written is PDF 1.7.
    pub fn new(options: PdfOptions) -> PdfEditor {
        PdfEditor { pdf: Pdf::new(options), edits: Edits::default() }
    }

    /// Reads a PDF whose pages are to be written: its number
    pub fn read(&mut self, pdf: Vec<u8>) -> Result<DocId, String> {
        self.edits.read(pdf)
    }

    /// read of an encrypted PDF, opened with its user or owner password
    #[cfg(feature = "encryption")]
    pub fn read_with_password(&mut self, pdf: Vec<u8>, password: &str) -> Result<DocId, String> {
        self.edits.read_with_password(pdf, password)
    }

    /// The number of pages of a PDF that was read
    pub fn page_count(&self, doc: DocId) -> usize {
        self.edits.page_count(doc)
    }

    /// Adds a page of the size, as the next page of the PDF written: a page
    /// inserted after the pages added before it
    pub fn new_page(&mut self, width: f64, height: f64) -> Result<PageId, String> {
        self.edits.new_page(&mut self.pdf, width, height)
    }

    /// Adds a page of a PDF that was read, counted from 1, as the next page
    /// of the PDF written: its number in the PDF written, to draw on it
    pub fn add_page(&mut self, doc: DocId, number: usize) -> Result<PageId, String> {
        self.edits.add_page(&mut self.pdf, doc, number)
    }

    /// Adds the listed pages of a PDF that was read, counted from 1, in the
    /// order listed: add_pages(doc, &[3, 1, 2]) puts them in another order.
    /// A page the document does not have, or one listed twice, is refused.
    pub fn add_pages(&mut self, doc: DocId, numbers: &[usize]) -> Result<Vec<PageId>, String> {
        self.edits.add_pages(&mut self.pdf, doc, numbers)
    }

    /// Adds every page of a PDF that was read
    pub fn add_all_pages(&mut self, doc: DocId) -> Result<Vec<PageId>, String> {
        self.edits.add_all_pages(&mut self.pdf, doc)
    }

    /// Adds every page of a PDF that was read but the listed ones, counted
    /// from 1: this is how pages are deleted. A page the document does not
    /// have is refused.
    pub fn add_pages_except(&mut self, doc: DocId, numbers: &[usize]) -> Result<Vec<PageId>, String> {
        self.edits.add_pages_except(&mut self.pdf, doc, numbers)
    }

    /// How far a page of the PDF written is turned clockwise when it is
    /// displayed: 0, 90, 180 or 270, as its /Rotate says unless it was set
    pub fn rotation(&self, page: PageId) -> i64 {
        self.edits.rotation(page)
    }

    /// Turns a page clockwise when it is displayed: a page scanned on its
    /// side is turned with set_rotation(page, rotation(page) + 90). Any
    /// multiple of 90; another angle is ignored, as Page.setRotation of
    /// Java ignores it. What is drawn on the page is drawn as on the page
    /// not turned.
    pub fn set_rotation(&mut self, page: PageId, degrees: i64) {
        self.edits.set_rotation(page, degrees)
    }

    /// A page of the PDF written, to draw on: what is drawn goes over its
    /// content, at the coordinates of its media box, from its top left corner
    pub fn page(&mut self, page: PageId) -> PageRef<'_> {
        self.pdf.page(page)
    }

    /// A font of the bytes of an .otf or a .ttf file, to draw with
    pub fn add_font(&mut self, bytes: Arc<[u8]>) -> Result<FontId, String> {
        self.pdf.add_font(bytes)
    }

    pub fn set_title(&mut self, title: &str) {
        self.edits.set_title(title)
    }

    pub fn set_author(&mut self, author: &str) {
        self.edits.set_author(author)
    }

    pub fn set_subject(&mut self, subject: &str) {
        self.edits.set_subject(subject)
    }

    pub fn set_keywords(&mut self, keywords: &str) {
        self.edits.set_keywords(keywords)
    }

    pub fn set_creator(&mut self, creator: &str) {
        self.edits.set_creator(creator)
    }

    /// The PDF written, in pieces (pdf::joined joins them)
    pub fn complete(self) -> Result<Pieces, String> {
        self.edits.complete(self.pdf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::joined;
    use crate::pdf_reader::read_pdf;

    /// A PDF of three pages, each showing its number, in a tree of two
    /// nodes: the first node gives its pages a MediaBox and a /Rotate, the
    /// third page has its own; a title in its /Info
    fn source() -> Vec<u8> {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [ 3 0 R 6 0 R ] /Count 3 >>",
            "<< /Type /Pages /Parent 2 0 R /Kids [ 4 0 R 5 0 R ] /Count 2 /MediaBox [ 0 0 400 600 ] /Rotate 90 >>",
            "<< /Type /Page /Parent 3 0 R /Contents 7 0 R /Annots [ 10 0 R ] >>",
            "<< /Type /Page /Parent 3 0 R /Contents 8 0 R >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [ 10 20 310 420 ] /Contents 9 0 R >>",
            "<< /Length 8 >>\nstream\n(P1) Tj\nendstream",
            "<< /Length 8 >>\nstream\n(P2) Tj\nendstream",
            "<< /Length 8 >>\nstream\n(P3) Tj\nendstream",
            "<< /Type /Annot /Subtype /Link /Rect [ 0 0 10 10 ] /Dest [ 5 0 R /Fit ] >>",
            "<< /Title (Quarterly report) /Author (Writer) >>",
        ];
        let mut pdf = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (i, o) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            pdf.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
        }
        let xref = pdf.len();
        pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
        for o in offsets {
            pdf.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        pdf.extend_from_slice(
            format!("trailer\n<< /Size {} /Root 1 0 R /Info 11 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1)
                .as_bytes(),
        );
        pdf
    }

    fn editor() -> PdfEditor {
        PdfEditor::new(PdfOptions {
            create_date: Some("2026-12-14T12:00:00Z".into()),
            uuid: Some("00000000000000000000000000000000".into()),
            ..PdfOptions::default()
        })
    }

    /// The pages of a PDF written: the data of each one's content, joined
    fn contents(pdf: &[u8]) -> Vec<String> {
        let objects = read_pdf(pdf).unwrap();
        let (pages, _) = page_tree(&objects, root_of(&objects));
        pages
            .iter()
            .map(|p| {
                let page = object_at(&objects, p.number).unwrap();
                let mut text = String::new();
                let value = entry(value_of(page), "/Contents").map(<[_]>::to_vec).unwrap_or_default();
                let mut i = 0;
                while i < value.len() {
                    if is_object_reference(&value, i) {
                        let obj = object_at(&objects, to_integer(&value[i])).unwrap();
                        text += &String::from_utf8_lossy(obj.get_data().unwrap_or(&[]));
                        i += 3;
                    } else {
                        i += 1;
                    }
                }
                text
            })
            .collect()
    }

    fn root_of(objects: &[PdfObj]) -> i64 {
        objects.iter().find(|o| entry(value_of(o), "/Type").is_some_and(|t| is(&t[0], "/Catalog"))).unwrap().number
    }

    fn written(editor: PdfEditor) -> Vec<u8> {
        joined(editor.complete().unwrap())
    }

    #[test]
    fn reads_the_pages_of_the_tree_with_what_they_inherit() {
        let mut e = editor();
        let doc = e.read(source()).unwrap();
        assert_eq!(e.page_count(doc), 3);
        let pages = e.add_all_pages(doc).unwrap();
        assert_eq!(e.rotation(pages[0]), 90);
        assert_eq!(e.rotation(pages[2]), 0);
        assert_eq!(e.edits.docs[doc].pages[2].media_box, [10.0, 20.0, 300.0, 400.0]);
        let pdf = written(e);
        let objects = read_pdf(&pdf).unwrap();
        let (pages, _) = page_tree(&objects, root_of(&objects));
        assert_eq!(pages.len(), 3);
        assert_eq!(pages[0].media_box, [0.0, 0.0, 400.0, 600.0]);
        assert_eq!(pages[0].rotation, 90);
        assert_eq!(contents(&pdf), ["(P1) Tj\n", "(P2) Tj\n", "(P3) Tj\n"]);
    }

    #[test]
    fn leaves_out_reorders_and_inserts_pages() {
        let mut e = editor();
        let doc = e.read(source()).unwrap();
        e.add_pages_except(doc, &[2]).unwrap();
        assert_eq!(contents(&written(e)), ["(P1) Tj\n", "(P3) Tj\n"]);

        let mut e = editor();
        let doc = e.read(source()).unwrap();
        e.add_pages(doc, &[3, 1]).unwrap();
        e.new_page(612.0, 792.0).unwrap();
        e.add_page(doc, 2).unwrap();
        assert_eq!(contents(&written(e)), ["(P3) Tj\n", "(P1) Tj\n", "", "(P2) Tj\n"]);
    }

    #[test]
    fn refuses_pages_the_document_does_not_have() {
        let mut e = editor();
        let doc = e.read(source()).unwrap();
        assert_eq!(e.add_pages_except(doc, &[4]).unwrap_err(), "The document has no page 4.");
        assert_eq!(e.add_pages(doc, &[1, 1]).unwrap_err(), "Page 1 is listed twice.");
        assert_eq!(e.add_page(doc, 0).unwrap_err(), "The document has no page 0.");
    }

    #[test]
    fn turns_pages() {
        let mut e = editor();
        let doc = e.read(source()).unwrap();
        let pages = e.add_all_pages(doc).unwrap();
        e.set_rotation(pages[0], -90);
        e.set_rotation(pages[2], e.rotation(pages[2]) + 90);
        e.set_rotation(pages[2], 45); // Ignored
        assert_eq!(e.rotation(pages[0]), 270);
        let pdf = written(e);
        let objects = read_pdf(&pdf).unwrap();
        let (pages, _) = page_tree(&objects, root_of(&objects));
        let rotations: Vec<i64> = pages.iter().map(|p| p.rotation).collect();
        assert_eq!(rotations, [270, 90, 90]);
    }

    #[test]
    fn a_link_to_a_page_left_out_leads_nowhere() {
        let mut e = editor();
        let doc = e.read(source()).unwrap();
        e.add_pages(doc, &[1]).unwrap();
        let pdf = written(e);
        let objects = read_pdf(&pdf).unwrap();
        let link = objects.iter().find(|o| entry(value_of(o), "/Subtype").is_some_and(|t| is(&t[0], "/Link")));
        assert_eq!(link.unwrap().get_value("/Dest"), b"[ null /Fit ]");

        let mut e = editor();
        let doc = e.read(source()).unwrap();
        let pages = e.add_pages(doc, &[1, 2]).unwrap();
        let pdf = written(e);
        let objects = read_pdf(&pdf).unwrap();
        let link = objects.iter().find(|o| entry(value_of(o), "/Subtype").is_some_and(|t| is(&t[0], "/Link")));
        let (written_pages, _) = page_tree(&objects, root_of(&objects));
        assert_eq!(pages.len(), 2);
        assert_eq!(link.unwrap().get_value("/Dest"), format!("[ {} 0 R /Fit ]", written_pages[1].number).into_bytes());
    }

    #[test]
    fn keeps_the_info_that_is_not_set() {
        let mut e = editor();
        let doc = e.read(source()).unwrap();
        e.add_all_pages(doc).unwrap();
        e.set_author("Reviewer");
        let pdf = written(e);
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Title (Quarterly report)"), "{text}");
        assert!(!text.contains("(Writer)"));
        assert!(text.contains("/Author "));
    }

    #[test]
    fn draws_over_a_page_in_an_overlay() {
        let mut e = editor();
        let doc = e.read(source()).unwrap();
        let pages = e.add_all_pages(doc).unwrap();
        e.page(pages[2]).draw_line(0.0, 0.0, 100.0, 100.0);
        let pdf = written(e);
        let contents = contents(&pdf);
        assert_eq!(contents[0], "(P1) Tj\n");
        // The page's content between q and Q, the overlay drawn at the corner
        // of its media box
        assert_eq!(contents[2], "q\n(P3) Tj\nQ\nq\n1 0 0 1 10 20 cm\n/PDFjetOverlay Do\nQ\n");
        let objects = read_pdf(&pdf).unwrap();
        let form = objects.iter().find(|o| entry(value_of(o), "/Subtype").is_some_and(|t| is(&t[0], "/Form"))).unwrap();
        let data = String::from_utf8_lossy(form.get_data().unwrap()).to_string();
        assert!(data.starts_with("/Artifact BMC\n") && data.ends_with("EMC\n"), "{data}");
    }
}
