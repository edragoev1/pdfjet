//! The document: a PDF that is PDF/A-3a and PDF/UA-1 at once, its objects
//! always in the same order. The bytes are
//! written as they are made; the offsets of the objects kept for the
//! cross-reference table. Compressed, its structure elements are packed in
//! object streams, and the cross-reference table is a stream too.

use crate::fastfloat::{EARLIER_ERROR, format_float32, push_float32, writable_float32};
use crate::font::{Font, FontId, f};
use crate::font_embedding::add_embedded_fonts;
use crate::page::{Page, PageRef};
use crate::strings::trim_space;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

pub(crate) const PRODUCER: &str = "PDFjet 9.3.4";

pub type PageId = usize;
pub type ElemId = usize;
pub type AnnotId = usize;

#[derive(Default, Clone)]
pub struct StructElement {
    pub obj_number: i64,
    pub structure: String,
    pub page_obj_number: i64,
    pub mcid: i64,
    pub attributes: String,
    pub parent: Option<ElemId>,
    pub language: String,
    pub actual_text: String,
    pub alt_description: String,
    pub kids: Vec<i64>,
    pub mcids: Vec<i64>,
    pub open: bool,
    pub annotation: Option<AnnotId>,
}

/// The structure elements of the document: each kept whole until it is
/// written, then let go, its object number and its type alone kept, which
/// the elements after it may still need (their /P, placedAsBlock). A kid or
/// a marked content added to an element already written adds nothing to
/// the PDF. 75,000 elements of a
/// table of 25,000 rows held some 20 MB (30 November 2026).
#[derive(Default)]
pub struct Elems {
    items: Vec<Option<Box<StructElement>>>,
    obj: Vec<i64>,
    kind: Vec<std::rc::Rc<str>>,
    intern: HashMap<String, std::rc::Rc<str>>,
}

impl Elems {
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn push(&mut self, e: StructElement) -> ElemId {
        let kind = match self.intern.get(&e.structure) {
            Some(k) => k.clone(),
            None => {
                let k: std::rc::Rc<str> = e.structure.as_str().into();
                self.intern.insert(e.structure.clone(), k.clone());
                k
            }
        };
        self.obj.push(e.obj_number);
        self.kind.push(kind);
        self.items.push(Some(Box::new(e)));
        self.items.len() - 1
    }

    /// The element, unless it is written
    pub fn get_mut(&mut self, id: ElemId) -> Option<&mut StructElement> {
        self.items[id].as_deref_mut()
    }

    pub fn obj_number(&self, id: ElemId) -> i64 {
        self.obj[id]
    }

    pub fn structure(&self, id: ElemId) -> &str {
        &self.kind[id]
    }

    fn take(&mut self, id: ElemId) -> Box<StructElement> {
        self.items[id].take().expect("an element written once")
    }
}

impl std::ops::Index<ElemId> for Elems {
    type Output = StructElement;
    fn index(&self, id: ElemId) -> &StructElement {
        self.items[id].as_deref().expect("an element not yet written")
    }
}

impl std::ops::IndexMut<ElemId> for Elems {
    fn index_mut(&mut self, id: ElemId) -> &mut StructElement {
        self.items[id].as_deref_mut().expect("an element not yet written")
    }
}

/// A link of a page: its box, from the top of the page until the page adds
/// it, where it goes, and what is said of it
#[derive(Default, Clone)]
pub struct Annotation {
    pub obj_number: i64,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub uri: String,
    pub language: String,
    pub actual_text: String,
    pub alt_description: String,
    pub link_element: Option<ElemId>,
}

#[allow(clippy::too_many_arguments)]
pub fn link_annotation(
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    uri: &str,
    language: &str,
    actual_text: &str,
    alt_description: &str,
    link: Option<ElemId>,
) -> Annotation {
    Annotation {
        obj_number: 0,
        x1: f(x1),
        y1: f(y1),
        x2: f(x2),
        y2: f(y2),
        uri: uri.into(),
        language: language.into(),
        actual_text: actual_text.into(),
        alt_description: alt_description.into(),
        link_element: link,
    }
}

pub struct Heading {
    pub level: i64,
    pub title: String,
    pub page: PageId,
    pub top: f64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Compliance {
    PdfA3aUa1,
    PdfUa1,
}

/// The bytes of a PDF, in pieces of about PIECE bytes, never one buffer that
/// doubles: the pieces are handed out one by one at the end, so the PDF is
/// never in memory twice
pub struct Out {
    pieces: Vec<Vec<u8>>,
    current: Vec<u8>,
    done: usize,
}

const PIECE: usize = 256 << 10;

impl Out {
    pub(crate) fn new() -> Out {
        Out { pieces: Vec::new(), current: Vec::with_capacity(PIECE), done: 0 }
    }

    /// An Out that grows as it is written, for a few KB: the objects of an
    /// object stream being filled
    fn small() -> Out {
        Out { pieces: Vec::new(), current: Vec::new(), done: 0 }
    }

    /// The bytes appended to `to`, and the Out emptied, keeping its memory
    /// for the next object stream: into_pieces would make a piece of 256 KB
    /// for each (18 of them, 4.6 MB, for a table of 3,000 cells)
    fn drain_into(&mut self, to: &mut Vec<u8>) {
        for p in self.pieces.drain(..) {
            to.extend_from_slice(&p);
        }
        to.extend_from_slice(&self.current);
        self.current.clear();
        self.done = 0;
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.done + self.current.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub fn push(&mut self, b: u8) {
        self.extend_from_slice(&[b]);
    }

    #[inline]
    pub fn extend_from_slice(&mut self, b: &[u8]) {
        if self.current.len() + b.len() <= PIECE {
            self.current.extend_from_slice(b);
            return;
        }
        self.flush();
        if b.len() >= PIECE {
            self.done += b.len();
            self.pieces.push(b.to_vec());
        } else {
            self.current.extend_from_slice(b);
        }
    }

    /// The bytes, given: a piece of their own when as large as a piece,
    /// moved, not copied (a photo's 450 KB of JPEG)
    pub fn push_owned(&mut self, b: Vec<u8>) {
        if self.current.len() + b.len() <= PIECE || b.len() < PIECE {
            self.extend_from_slice(&b);
            return;
        }
        self.flush();
        self.done += b.len();
        self.pieces.push(b);
    }

    fn flush(&mut self) {
        if !self.current.is_empty() {
            let mut full = std::mem::replace(&mut self.current, Vec::with_capacity(PIECE));
            // A piece far from full keeps only what it holds, not the 256 KB
            // it was made with: each large stream after a small one left a
            // nearly empty piece of 256 KB behind (WebAssembly's memory
            // never shrinks)
            if full.len() < PIECE / 2 {
                full.shrink_to_fit();
            }
            self.done += full.len();
            self.pieces.push(full);
        }
    }

    /// The pieces, in order
    pub fn into_pieces(mut self) -> Vec<Vec<u8>> {
        self.flush();
        self.pieces
    }
}

/// The bytes of a PDF in pieces, one after another
pub type Pieces = Vec<Vec<u8>>;

/// The pieces made one, for a caller that wants them so
pub fn joined(pieces: Pieces) -> Vec<u8> {
    let mut out = Vec::with_capacity(pieces.iter().map(|p| p.len()).sum());
    for p in pieces {
        out.extend_from_slice(&p);
    }
    out
}

/// The objects in an object stream (ISO 32000-1, 7.5.7) at most: as many
/// as other writers put in one, so that a reader decompresses little to
/// find one object
const PACKED_PER_STREAM: usize = 200;

/// The object stream being filled: the objects written so far, each its
/// number and where it starts, and whether one is being written
#[derive(Default)]
struct Pack {
    out: Option<Out>,
    objects: Vec<(i64, usize)>,
    in_object: bool,
}

/// What a page writes into: the bytes, the objects' numbers, the structure,
/// the graphics states, the headings and the first failure
pub struct Core {
    pub out: Out,
    obj_offsets: Vec<i64>,
    /// Of each object packed, by its number less one: the number of its
    /// object stream and its index there; 0 for an object not packed
    packed: Vec<(i64, u32)>,
    pack: Pack,
    pub elems: Elems,
    pub annots: Vec<Annotation>,
    states: HashMap<String, i64>,
    state_list: Vec<String>,
    /// The shadings of the gradients of SVG images, by their entries: their
    /// numbers, /Sh1 and on
    shadings: HashMap<String, i64>,
    /// The graphics states of the fades of SVG images, by their masks: the
    /// numbers of their objects
    pub(crate) soft_masks: HashMap<String, i64>,
    /// The forms SVG images draw apart from their page, by what they draw:
    /// the numbers of their objects, and those in their order
    pub(crate) forms: HashMap<Vec<u8>, i64>,
    pub(crate) form_numbers: Vec<i64>,
    /// What the filters of its SVG images have done, of a document that limits
    /// them together, or None where each drawing of an image has its own limit
    pub(crate) svg_filter_work: Option<i64>,
    /// The gradients of strokes and texts, by their entries: their numbers,
    /// /P1 and on
    pub(crate) patterns: HashMap<String, i64>,
    /// The pictures in SVG images, by their own numbers
    pub(crate) pictures: HashMap<u64, i64>,
    /// Whether content streams are compressed, as the PDF's options say
    pub compression: bool,
    pub(crate) compliance: Compliance,
    pub headings: Vec<Heading>,
    failure: Option<String>,
    /// The first error thrown: the drawing stops at it
    pub thrown: Option<String>,
    struct_tree_root_number: i64,
    parent_tree_number: i64,
    document_element_number: i64,
    pub images: Vec<i64>,
    /// The file key of an encrypted PDF (set_encryption, of the feature
    /// "encryption"), with which each string and stream is encrypted, and
    /// the number of its encryption dictionary
    pub(crate) file_key: Option<Vec<u8>>,
    pub(crate) encryption_obj: i64,
    /// The headings the next one may be under, each its level asked for
    /// and tagged (tag_heading)
    headings_open: Vec<(u8, u8)>,
}

impl Core {
    /// The level a heading is tagged with, of the level asked for: the
    /// first heading H1, and none more than one level below the one before
    /// it, as PDF/UA-1 has it (7.4.2). The headings it is under are kept,
    /// each asked and tagged level: one asked for at the level of one of
    /// them is tagged as that one, one below it one level deeper. A
    /// document whose levels already do so keeps them.
    pub fn tag_heading(&mut self, asked: u8) -> u8 {
        while self.headings_open.last().is_some_and(|&(a, _)| a > asked) {
            self.headings_open.pop();
        }
        let tagged = match self.headings_open.last() {
            Some(&(a, t)) if a == asked => {
                self.headings_open.pop();
                t
            }
            Some(&(_, t)) => t + 1,
            None => 1,
        };
        self.headings_open.push((asked, tagged));
        tagged
    }

    /// The first mistake recorded, which fails the PDF
    pub(crate) fn failure(&self) -> Option<&String> {
        self.failure.as_ref()
    }

    pub fn fail(&mut self, message: &str) {
        if self.failure.is_none() {
            self.failure = Some(message.to_string());
        }
    }

    /// A language tag that is not well formed fails the PDF: PDF/UA and
    /// PDF/A take only tags of BCP 47
    pub fn check_language(&mut self, tag: &str) {
        if !tag.is_empty() && !crate::strings::is_language_tag(tag) {
            self.fail(&format!("{} is not a language tag, such as \"en-US\"", crate::strings::quote(tag)));
        }
    }

    pub fn throw(&mut self, message: &str) {
        if self.thrown.is_none() {
            self.thrown = Some(message.to_string());
        }
    }

    pub fn state_number(&mut self, state: String) -> i64 {
        if let Some(&n) = self.states.get(&state) {
            return n;
        }
        let n = self.state_list.len() as i64 + 1;
        self.states.insert(state.clone(), n);
        self.state_list.push(state);
        n
    }

    /// The number of the shading of the entries, /Sh1 and on, one for each
    /// shading however often it is drawn: the gradients of SVG images
    pub fn shading_number(&mut self, shading: &str) -> i64 {
        if let Some(&n) = self.shadings.get(shading) {
            return n;
        }
        let n = self.shadings.len() as i64 + 1;
        self.shadings.insert(shading.to_string(), n);
        n
    }

    /// The number of the object of the graphics state whose soft mask is the
    /// luminosity of the shading of the entries, painted with the content in
    /// the box: the fade of a gradient of an SVG image. The mask is a
    /// transparency group, a form XObject of its own, and the graphics state
    /// another object, which refers to it; one of each for each mask, box and
    /// content however often it is drawn. The name is /SM and the number.
    pub fn soft_mask_number(&mut self, shading: &str, content: &str, bbox: &str) -> i64 {
        let key = format!("{bbox}\n{content}\n{shading}");
        if let Some(&n) = self.soft_masks.get(&key) {
            return n;
        }
        self.new_obj();
        self.s("<<\n/Type /XObject\n/Subtype /Form\n/BBox [");
        self.s(bbox);
        self.s("]\n/Group << /S /Transparency /CS /DeviceGray >>\n/Resources << /Shading << /Sh1 << ");
        self.s(shading);
        self.s(" >> >> >>\n");
        self.stream(content.as_bytes(), self.compression);
        self.end_obj();
        let group = self.obj_number();
        self.new_obj();
        self.s(&format!("<< /Type /ExtGState /SMask << /Type /Mask /S /Luminosity /G {group} 0 R >> >>\n"));
        self.end_obj();
        let n = self.obj_number();
        self.soft_masks.insert(key, n);
        n
    }

    #[inline]
    pub fn s(&mut self, text: &str) {
        self.out.extend_from_slice(text.as_bytes());
    }

    pub fn bytes(&mut self, b: &[u8]) {
        self.out.extend_from_slice(b);
    }

    /// The bytes, given: moved into the output when large, not copied
    pub fn bytes_owned(&mut self, b: Vec<u8>) {
        self.out.push_owned(b);
    }

    #[inline]
    pub fn integer(&mut self, v: i64) {
        if v < 0 {
            self.out.push(b'-');
        }
        // The digits on the stack: a number of every object, reference and
        // offset of the document, no allocation each
        let mut buf = [0u8; 20];
        self.out.extend_from_slice(crate::fastfloat::u64_digits(&mut buf, v.unsigned_abs()));
    }

    pub fn float32(&mut self, v: f64) -> Result<(), String> {
        let t = writable_float32(v)?;
        self.s(&t);
        Ok(())
    }

    pub fn new_obj(&mut self) {
        self.obj_offsets.push(self.out.len() as i64);
        let n = self.obj_offsets.len() as i64;
        self.integer(n);
        self.s(" 0 obj\n");
    }

    pub fn end_obj(&mut self) {
        self.s("endobj\n");
    }

    pub fn obj_number(&self) -> i64 {
        self.obj_offsets.len() as i64
    }

    pub fn reserve_obj_number(&mut self) -> i64 {
        self.obj_offsets.push(-1);
        self.obj_offsets.len() as i64
    }

    pub fn begin_reserved_obj(&mut self, number: i64) {
        self.obj_offsets[(number - 1) as usize] = self.out.len() as i64;
        self.integer(number);
        self.s(" 0 obj\n");
    }

    /// A reserved object, an object with no stream, begun in the object
    /// stream being filled when the PDF is compressed, else as any other
    /// (begin_reserved_obj); ended with end_packed_obj. What is written
    /// until then goes into the object stream, its strings not encrypted
    /// on their own: the object stream is (7.6.1)
    pub fn begin_packed_obj(&mut self, number: i64) {
        if !self.compression {
            self.begin_reserved_obj(number);
            return;
        }
        debug_assert!(!self.pack.in_object, "an object begun in another");
        let pack = self.pack.out.take().unwrap_or_else(Out::small);
        let file = std::mem::replace(&mut self.out, pack);
        self.pack.out = Some(file);
        self.pack.objects.push((number, self.out.len()));
        self.pack.in_object = true;
    }

    /// The end of an object begun with begin_packed_obj: the object stream
    /// written when it is full
    pub fn end_packed_obj(&mut self) {
        if !self.pack.in_object {
            self.end_obj();
            return;
        }
        self.s("\n");
        let file = self.pack.out.take().expect("the file's Out");
        self.pack.out = Some(std::mem::replace(&mut self.out, file));
        self.pack.in_object = false;
        if self.pack.objects.len() >= PACKED_PER_STREAM {
            self.write_object_stream();
        }
    }

    /// The object stream being filled, written: its objects' numbers and
    /// where each starts, then the objects, compressed (and encrypted when
    /// the PDF is)
    pub fn write_object_stream(&mut self) {
        if self.pack.objects.is_empty() {
            return;
        }
        let objects = std::mem::take(&mut self.pack.objects);
        let mut header = String::with_capacity(12 * objects.len());
        for (number, offset) in &objects {
            header += &format!("{number} {offset} ");
        }
        let mut all = Vec::with_capacity(header.len() + self.pack.out.as_ref().map_or(0, Out::len));
        all.extend_from_slice(header.as_bytes());
        if let Some(pack) = &mut self.pack.out {
            pack.drain_into(&mut all);
        }
        self.new_obj();
        let stream = self.obj_number();
        self.packed.resize(self.obj_offsets.len(), (0, 0));
        for (i, (number, _)) in objects.iter().enumerate() {
            self.packed[(number - 1) as usize] = (stream, i as u32);
        }
        self.s(&format!("<<\n/Type /ObjStm\n/N {}\n/First {}\n", objects.len(), header.len()));
        self.stream(&all, true);
        self.end_obj();
    }

    /// Whether any object is in an object stream: then the cross-reference
    /// table is a stream
    pub fn has_packed_objects(&self) -> bool {
        self.packed.iter().any(|&(stream, _)| stream > 0)
    }

    pub fn reserve_struct_tree_numbers(&mut self) {
        if self.struct_tree_root_number == 0 {
            self.struct_tree_root_number = self.reserve_obj_number();
            self.parent_tree_number = self.reserve_obj_number();
            self.document_element_number = self.reserve_obj_number();
        }
    }

    pub fn text_string(&mut self, text: &str) {
        let t = if self.file_key.is_some() { self.hex_string(&utf16_bytes(text)) } else { text_string_of(text) };
        self.s(&t);
    }

    pub fn byte_string(&mut self, text: &str) {
        let t = self.hex_string(text.as_bytes());
        self.s(&t);
    }

    /// The data of a string or a stream, encrypted when the PDF is
    #[allow(unused_variables)]
    pub fn crypt<'a>(&self, data: &'a [u8]) -> Cow<'a, [u8]> {
        #[cfg(feature = "encryption")]
        if let Some(key) = &self.file_key
            && !self.pack.in_object
        {
            return Cow::Owned(crate::encryption::encrypt(data, key));
        }
        Cow::Borrowed(data)
    }

    /// A string of bytes in hexadecimal, as <616263>, encrypted when the
    /// PDF is
    pub fn hex_string(&self, data: &[u8]) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let data = self.crypt(data);
        let mut s = String::with_capacity(2 + 2 * data.len());
        s.push('<');
        for b in data.iter() {
            s.push(HEX[(b >> 4) as usize] as char);
            s.push(HEX[(b & 15) as usize] as char);
        }
        s.push('>');
        s
    }

    /// A stream object: its dictionary's entries, compressed or not
    pub fn stream(&mut self, data: &[u8], compressed: bool) {
        if compressed {
            let c = self.crypt_owned(deflate(data));
            self.s(&format!("/Filter /FlateDecode\n/Length {}\n>>\nstream\n", c.len()));
            self.bytes_owned(c);
        } else {
            let data = self.crypt(data);
            self.s(&format!("/Length {}\n>>\nstream\n", data.len()));
            self.cow_bytes(data);
        }
        self.s("\nendstream\n");
    }

    /// Bytes borrowed or owned, as crypt gives them
    pub fn cow_bytes(&mut self, data: Cow<'_, [u8]>) {
        match data {
            Cow::Borrowed(b) => self.bytes(b),
            Cow::Owned(v) => self.bytes_owned(v),
        }
    }

    /// crypt of data owned, not copied when the PDF is not encrypted
    pub fn crypt_owned(&self, data: Vec<u8>) -> Vec<u8> {
        if self.file_key.is_some() { self.crypt(&data).into_owned() } else { data }
    }
}

struct EmbeddedFile {
    file_name: String,
    obj_number: i64,
}

pub struct Pdf {
    pub core: Core,
    pub fonts: Vec<Font>,
    pub pages: Vec<Page>,
    prev_page: Option<PageId>,
    title: String,
    // Empty for none, as the title
    author: String,
    subject: String,
    keywords: String,
    creator: String,
    pub language: String,
    create_date: String,
    uuid: String,
    pub compression: bool,
    compliance: Compliance,
    /// The standard ligatures turned on for each font added
    ligatures: bool,
    /// Whether the drawing of a JSON document kerns the fonts it adds: the
    /// document's "kerning", off unless asked for
    pub kerning: bool,
    annot_elements: Vec<ElemId>,
    uri_actions: HashMap<String, i64>,
    document_kids: Vec<i64>,
    roles: HashSet<String>,
    associated_files: Vec<EmbeddedFile>,
    /// The rdf:Description elements of the standards that ask for
    /// properties of their own in the metadata (AddMetadata)
    metadata: Vec<String>,
    completed: bool,
    metadata_obj_number: i64,
    output_intent_obj_number: i64,
    pages_obj_number: i64,
}

pub struct PdfOptions {
    pub create_date: Option<String>,
    pub uuid: Option<String>,
    pub compression: bool,
    pub compliance: Compliance,
    /// Of the drawing: PNGs read a row at a time, never whole (image.rs)
    pub low_memory_images: bool,
    /// The standard ligatures, fi, fl, ffi, of every font added drawn
    /// (Font::set_ligatures): the document's "ligatures"
    pub ligatures: bool,
    /// The kerning of the fonts a JSON document's drawing adds, off by
    /// default, as the ligatures: the document's "kerning"
    pub kerning: bool,
}

impl Default for PdfOptions {
    fn default() -> Self {
        PdfOptions {
            create_date: None,
            uuid: None,
            compression: true,
            compliance: Compliance::PdfA3aUa1,
            low_memory_images: false,
            ligatures: false,
            kerning: false,
        }
    }
}

impl Pdf {
    pub fn new(options: PdfOptions) -> Pdf {
        // Without a clock or a random source, as in WebAssembly, a date and
        // an ID not passed fail the PDF when it is completed
        let mut failure = None;
        let create_date = options.create_date.map_or_else(now_iso, Ok).unwrap_or_else(|e| {
            failure = Some(e);
            String::new()
        });
        let uuid = options.uuid.map_or_else(random_uuid, Ok).unwrap_or_else(|e| {
            failure.get_or_insert(e);
            String::new()
        });
        let mut core = Core {
            out: Out::new(),
            obj_offsets: Vec::new(),
            packed: Vec::new(),
            pack: Pack::default(),
            elems: Elems::default(),
            annots: Vec::new(),
            states: HashMap::new(),
            state_list: Vec::new(),
            shadings: HashMap::new(),
            soft_masks: HashMap::new(),
            forms: HashMap::new(),
            form_numbers: Vec::new(),
            svg_filter_work: None,
            patterns: HashMap::new(),
            pictures: HashMap::new(),
            compression: options.compression,
            compliance: options.compliance,
            headings: Vec::new(),
            failure: failure.map(String::from),
            thrown: None,
            struct_tree_root_number: 0,
            parent_tree_number: 0,
            document_element_number: 0,
            images: Vec::new(),
            file_key: None,
            encryption_obj: 0,
            headings_open: Vec::new(),
        };
        core.bytes(b"%PDF-1.7\n%\xF2\xF3\xF4\xF5\xF6\n");
        Pdf {
            core,
            fonts: Vec::new(),
            pages: Vec::new(),
            prev_page: None,
            title: String::new(),
            author: String::new(),
            subject: String::new(),
            keywords: String::new(),
            creator: String::new(),
            language: "en-US".into(),
            create_date,
            uuid,
            compression: options.compression,
            compliance: options.compliance,
            ligatures: options.ligatures,
            kerning: options.kerning,
            annot_elements: Vec::new(),
            uri_actions: HashMap::new(),
            document_kids: Vec::new(),
            roles: HashSet::new(),
            associated_files: Vec::new(),
            metadata: Vec::new(),
            completed: false,
            metadata_obj_number: 0,
            output_intent_obj_number: 0,
            pages_obj_number: 0,
        }
    }

    /// The moment the document was made, as a date string of PDF:
    /// D:20260131120000Z
    pub(crate) fn date_string(&self) -> String {
        format!("D:{}", self.create_date.replace(['-', 'T', ':'], ""))
    }

    /// The standards the PDF is written to
    pub fn compliance(&self) -> Compliance {
        self.compliance
    }

    pub fn set_title(&mut self, title: &str) {
        self.title = clean_text(title);
    }

    /// SetAuthor: who wrote the document
    pub fn set_author(&mut self, author: &str) {
        self.author = clean_text(author);
    }

    /// SetSubject: what the document is about
    pub fn set_subject(&mut self, subject: &str) {
        self.subject = clean_text(subject);
    }

    /// SetKeywords: the words to find the document by
    pub fn set_keywords(&mut self, keywords: &str) {
        self.keywords = clean_text(keywords);
    }

    /// SetCreator: the program the document was written in
    pub fn set_creator(&mut self, creator: &str) {
        self.creator = clean_text(creator);
    }

    pub fn set_language(&mut self, language: &str) {
        self.core.check_language(language);
        self.language = language.into();
    }

    pub fn fail(&mut self, message: &str) {
        self.core.fail(message);
    }

    /// NewFont: the font read and numbered, its id
    pub fn add_font(&mut self, bytes: std::sync::Arc<[u8]>) -> Result<FontId, String> {
        let n = self.core.obj_number() + 1;
        let mut font = Font::new(&self.fonts, bytes, n)?;
        if self.ligatures {
            font.set_ligatures(true);
        }
        // A font of a face the PDF has already is that font's object: one
        // Type0 font for both, the pages naming it once; each keeps its own
        // size, kerning and ligatures for drawing
        if let Some(o) = self.fonts.iter().find(|o| o.name == font.name && o.checksum == font.checksum) {
            font.obj_number = o.obj_number;
        } else {
            let reserved = self.core.reserve_obj_number();
            debug_assert_eq!(reserved, n);
        }
        self.fonts.push(font);
        Ok(self.fonts.len() - 1)
    }

    /// The page and what it draws with
    pub fn page(&mut self, id: PageId) -> PageRef<'_> {
        PageRef { id, page: &mut self.pages[id], core: &mut self.core, fonts: &self.fonts }
    }

    /// A page of `pages`, detached (Page::new), and what it draws with: for
    /// pages kept until all are drawn, as those with "Page 1 of 3" at the
    /// foot, then added in their order, with no other page added before them
    pub fn detached_page<'a>(&'a mut self, pages: &'a mut [Page], index: usize) -> PageRef<'a> {
        let id = self.pages.len() + index;
        PageRef { id, page: &mut pages[index], core: &mut self.core, fonts: &self.fonts }
    }

    /// NewPage: added at once; the content of the page before written
    pub fn new_page(&mut self, width: f64, height: f64) -> Result<PageId, String> {
        let page = Page::new(width, height)?;
        Ok(self.add_page(page))
    }

    pub fn add_page(&mut self, mut page: Page) -> PageId {
        page.obj_number = self.core.reserve_obj_number();
        for &e in &page.structures {
            self.core.elems[e].page_obj_number = page.obj_number;
        }
        self.pages.push(page);
        if let Some(prev) = self.prev_page {
            self.add_page_content(prev);
        }
        let id = self.pages.len() - 1;
        self.prev_page = Some(id);
        id
    }

    /// The content drawn on a page not yet added, written now as a stream of
    /// its own, compressed, and let go: a page of a long table done, its
    /// footer drawn on it later in a stream after this one (the page's
    /// /Contents an array). Only when it closes all it opens, else kept
    pub fn write_content_of(&mut self, page: &mut Page) {
        if page.is_empty_content() || !page.is_balanced() {
            return;
        }
        let content = page.take_content();
        self.core.new_obj();
        self.core.s("<<\n");
        self.core.stream(&content, self.compression);
        self.core.end_obj();
        page.contents.push(self.core.obj_number());
    }

    fn add_page_content(&mut self, id: PageId) {
        self.pages[id].check_balanced(&mut self.core);
        let page = &mut self.pages[id];
        page.written = true;
        let content = page.take_content();
        self.core.new_obj();
        self.core.s("<<\n");
        self.core.stream(&content, self.compression);
        self.core.end_obj();
        let n = self.core.obj_number();
        self.pages[id].contents.push(n);
        self.add_page_struct_elements(id);
    }

    fn add_page_struct_elements(&mut self, id: PageId) {
        if self.pages[id].structures.is_empty() {
            return;
        }
        let mut kept = Vec::new();
        let structures = std::mem::take(&mut self.pages[id].structures);
        for e in structures {
            let el = &self.core.elems[e];
            let (obj, parent, annotation, open) = (el.obj_number, el.parent, el.annotation, el.open);
            let page = &mut self.pages[id];
            for &m in std::iter::once(&el.mcid).chain(el.mcids.iter()) {
                if m < 0 {
                    continue;
                }
                let m = m as usize;
                if page.mcid_numbers.len() <= m {
                    page.mcid_numbers.resize(m + 1, 0);
                }
                page.mcid_numbers[m] = obj;
            }
            if parent.is_none() {
                self.document_kids.push(obj);
            }
            if annotation.is_some() {
                self.annot_elements.push(e);
            }
            if open || annotation.is_some() {
                kept.push(e);
                continue;
            }
            self.add_struct_element_object(e);
        }
        self.pages[id].structures = kept;
    }

    fn add_struct_element_object(&mut self, id: ElemId) {
        let el = self.core.elems.take(id);
        self.write_struct_element(&el);
    }

    fn write_struct_element(&mut self, el: &StructElement) {
        self.core.begin_packed_obj(el.obj_number);
        for (role, _) in ROLE_MAP {
            if el.structure == *role {
                self.roles.insert(role.to_string());
            }
        }
        let c = &mut self.core;
        // /Type /StructElem is optional, and left out: 18 bytes of each
        // element, a tenth of a large tagged table (7 December 2026)
        c.s("<</S /");
        c.s(&el.structure);
        c.s("\n/P ");
        let p = el.parent.map_or(c.document_element_number, |p| c.elems.obj_number(p));
        c.integer(p);
        c.s(" 0 R /Pg ");
        c.integer(el.page_obj_number);
        c.s(" 0 R\n");
        if let Some(a) = el.annotation {
            let mut k = String::from("/K [");
            if el.mcid >= 0 {
                k += &format!("{} ", el.mcid);
            }
            for kid in &el.kids {
                k += &format!("{kid} 0 R ");
            }
            k += &format!("<</Type /OBJR /Obj {} 0 R>>]\n", c.annots[a].obj_number);
            c.s(&k);
        } else if el.mcid >= 0 {
            c.s("/K ");
            c.integer(el.mcid);
            c.s("\n");
        } else if !el.mcids.is_empty() {
            c.s("/K [");
            for (i, &m) in el.mcids.iter().enumerate() {
                if i > 0 {
                    c.s(" ");
                }
                if m < 0 {
                    c.integer(-m);
                    c.s(" 0 R");
                } else {
                    c.integer(m);
                }
            }
            // The kids not drawn among them follow, like the P of a table
            // cell's text on the next page, which were left out of the tree
            let listed: std::collections::HashSet<_> = el.mcids.iter().filter(|&&m| m < 0).map(|&m| -m).collect();
            for &k in &el.kids {
                if !listed.contains(&k) {
                    c.s(" ");
                    c.integer(k);
                    c.s(" 0 R");
                }
            }
            c.s("]\n");
        } else if !el.kids.is_empty() {
            c.s("/K [");
            for &k in &el.kids {
                c.integer(k);
                c.s(" 0 R ");
            }
            c.s("]\n");
        }
        if placed_as_block(&c.elems, el) {
            let attributes = with_placement_block(&el.attributes);
            c.s("/A ");
            c.s(&attributes);
            c.s("\n");
        } else if !el.attributes.is_empty() {
            c.s("/A ");
            c.s(&el.attributes);
            c.s("\n");
        }
        let has_alt = !el.alt_description.is_empty();
        let has_actual_text = has_alt && !el.actual_text.is_empty();
        let language = if el.language.is_empty() && has_alt { &self.language } else { &el.language };
        if !language.is_empty() {
            c.check_language(language);
            c.s("/Lang ");
            let t = c.hex_string(language.as_bytes());
            c.s(&t);
            c.s("\n");
        }
        if has_actual_text {
            c.s("/ActualText ");
            c.text_string(&el.actual_text);
            c.s("\n");
        }
        if has_alt {
            c.s("/Alt ");
            c.text_string(&el.alt_description);
            c.s("\n");
        }
        c.s(">>\n");
        c.end_packed_obj();
    }

    /// Complete: the rest of the document, and its bytes
    pub fn complete(mut self) -> Result<Pieces, String> {
        if let Some(t) = self.core.thrown.take() {
            return Err(t);
        }
        if self.completed {
            return Err("Complete was already called.".into());
        }
        if let Some(f) = &self.core.failure {
            return Err(format!("{EARLIER_ERROR}{f}"));
        }
        if self.pages.is_empty() {
            return Err("A PDF needs at least one page.".into());
        }
        if trim_space(&self.title).is_empty() {
            return Err("A PDF/UA document needs a title: use SetTitle.".into());
        }
        if let Some(prev) = self.prev_page {
            self.add_page_content(prev);
            if let Some(f) = &self.core.failure {
                return Err(f.clone());
            }
        }
        self.completed = true;
        add_embedded_fonts(&mut self)?;
        self.metadata_obj_number = self.add_metadata_object("", false);
        self.output_intent_obj_number = self.add_output_intent_object();
        let resources = self.add_resources_object();
        self.add_all_pages(resources)?;
        self.add_pages_object();
        for p in 0..self.pages.len() {
            for e in std::mem::take(&mut self.pages[p].structures) {
                self.add_struct_element_object(e);
            }
        }
        self.core.reserve_struct_tree_numbers();
        let struct_tree_root = self.add_struct_tree_root_object();
        self.add_nums_parent_tree();
        self.add_struct_document_object(struct_tree_root);
        self.core.write_object_stream();
        let mut outlines = 0;
        if !self.core.headings.is_empty() {
            let list = bookmarks_of_headings(&self.core.headings, &self.pages);
            outlines = self.add_outline_dict(&list);
            for i in 1..list.len() {
                self.add_outline_item(outlines, &list, i)?;
            }
        }
        let info = self.add_info_object();
        let root = self.add_root_object(struct_tree_root, outlines);
        if self.core.has_packed_objects() {
            self.add_xref_stream(info, root);
        } else {
            let trailer = self.trailer_of(info, root)?;
            self.core.s(&trailer);
        }
        Ok(self.core.out.into_pieces())
    }

    pub fn add_metadata_object(&mut self, notice: &str, font_metadata: bool) -> i64 {
        let mut xml = String::from(
            "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"\n    x:xmptk=\"Adobe XMP Core 5.4-c005 78.147326, 2012/08/23-13:03:03\">\n<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n",
        );
        if font_metadata {
            xml += "<rdf:Description rdf:about=\"\" xmlns:xmpRights=\"http://ns.adobe.com/xap/1.0/rights/\">\n<xmpRights:UsageTerms>\n<rdf:Alt>\n<rdf:li xml:lang=\"x-default\">\n";
            xml += &escape_xml(notice);
            xml += "</rdf:li>\n</rdf:Alt>\n</xmpRights:UsageTerms>\n</rdf:Description>\n";
        } else {
            xml += "<rdf:Description rdf:about=\"\"\n    xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\"\n    xmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n    xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\"\n    xmlns:xapMM=\"http://ns.adobe.com/xap/1.0/mm/\"\n    xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\"\n    xmlns:pdfuaid=\"http://www.aiim.org/pdfua/ns/id/\">\n    <dc:format>application/pdf</dc:format>\n  <pdfuaid:part>1</pdfuaid:part>\n";
            if self.compliance == Compliance::PdfA3aUa1 {
                xml += "  <pdfaid:part>3</pdfaid:part>\n  <pdfaid:conformance>A</pdfaid:conformance>\n";
            }
            xml += &format!("  <pdf:Producer>{PRODUCER}</pdf:Producer>\n");
            const DEFAULT: &str = "<rdf:Alt><rdf:li xml:lang=\"x-default\">";
            for (text, begin, end) in [
                (&self.title, format!("<dc:title>{DEFAULT}"), "</rdf:li></rdf:Alt></dc:title>"),
                (&self.author, "<dc:creator><rdf:Seq><rdf:li>".into(), "</rdf:li></rdf:Seq></dc:creator>"),
                (&self.subject, format!("<dc:description>{DEFAULT}"), "</rdf:li></rdf:Alt></dc:description>"),
                (&self.keywords, "<pdf:Keywords>".into(), "</pdf:Keywords>"),
                (&self.creator, "<xmp:CreatorTool>".into(), "</xmp:CreatorTool>"),
            ] {
                if !text.is_empty() {
                    xml += &format!("  {begin}{}{end}\n", escape_xml(text));
                }
            }
            xml += &format!(
                "  <xmp:CreateDate>{}</xmp:CreateDate>\n  <xapMM:DocumentID>uuid:{}</xapMM:DocumentID>\n  <xapMM:InstanceID>uuid:{}</xapMM:InstanceID>\n</rdf:Description>\n",
                self.create_date, self.uuid, self.uuid
            );
            let mut descriptions = self.metadata.clone();
            if self.compliance == Compliance::PdfA3aUa1 && !with_pdf_ua_schema(&mut descriptions) {
                xml += PDF_UA_EXTENSION_SCHEMAS;
            }
            for d in &descriptions {
                xml += d;
                xml += "\n";
            }
            let pad = format!("{}\n", " ".repeat(100));
            xml += &pad.repeat(20);
        }
        xml += "</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>";
        let c = &mut self.core;
        c.new_obj();
        // Encrypted like every other stream, which /EncryptMetadata true says
        let xml = c.crypt_owned(xml.into_bytes());
        c.s(&format!("<<\n/Type /Metadata\n/Subtype /XML\n/Length {}\n>>\nstream\n", xml.len()));
        c.bytes_owned(xml);
        c.s("\nendstream\n");
        c.end_obj();
        c.obj_number()
    }

    fn add_output_intent_object(&mut self) -> i64 {
        let icc = crate::icc_profile::icc_profile();
        let c = &mut self.core;
        c.new_obj();
        let icc = c.crypt(icc);
        c.s(&format!("<<\n/N 3\n/Length {}\n/Filter /FlateDecode\n>>\nstream\n", icc.len()));
        c.cow_bytes(icc);
        c.s("\nendstream\n");
        c.end_obj();
        let id = c.hex_string(b"sRGB IEC61966-2.1");
        c.new_obj();
        c.s(&format!(
            "<<\n/Type /OutputIntent\n/S /GTS_PDFA1\n/OutputCondition {id}\n/OutputConditionIdentifier {id}\n/Info {id}\n/DestOutputProfile {} 0 R\n>>\n",
            c.obj_number() - 1
        ));
        c.end_obj();
        c.obj_number()
    }

    pub(crate) fn add_resources_object(&mut self) -> i64 {
        let c = &mut self.core;
        c.new_obj();
        c.s("<<\n");
        if !self.fonts.is_empty() {
            c.s("/Font\n<<\n");
            for (i, font) in self.fonts.iter().enumerate() {
                // Fonts of one face share one object, named once
                if self.fonts[..i].iter().any(|o| o.obj_number == font.obj_number) {
                    continue;
                }
                c.s(&format!("/F{0} {0} 0 R\n", font.obj_number));
            }
            c.s(">>\n");
        }
        if !c.images.is_empty() || !c.form_numbers.is_empty() {
            let mut t = String::from("/XObject\n<<\n");
            for image in &c.images {
                t += &format!("/Im{image} {image} 0 R\n");
            }
            for form in &c.form_numbers {
                t += &format!("/Fm{form} {form} 0 R\n");
            }
            t += ">>\n";
            c.s(&t);
        }
        if !c.state_list.is_empty() || !c.soft_masks.is_empty() {
            let mut t = String::from("/ExtGState <<\n");
            for (i, state) in c.state_list.iter().enumerate() {
                t += &format!("/GS{} <<{state}>>\n", i + 1);
            }
            // The fades, each an object of its own, as its mask refers to an
            // object
            let mut masks: Vec<i64> = c.soft_masks.values().copied().collect();
            masks.sort_unstable();
            for n in masks {
                t += &format!("/SM{n} {n} 0 R\n");
            }
            t += ">>\n";
            c.s(&t);
        }
        if !c.shadings.is_empty() {
            // Written once, as the PDF is completed: taken, not copied, as
            // a shading may be long
            let mut shadings: Vec<(String, i64)> = std::mem::take(&mut c.shadings).into_iter().collect();
            shadings.sort_by_key(|e| e.1);
            c.s("/Shading <<\n");
            for (shading, n) in shadings {
                c.s(&format!("/Sh{n} << "));
                c.s(&shading);
                c.s(" >>\n");
            }
            c.s(">>\n");
        }
        c.s(">>\n");
        c.end_obj();
        c.obj_number()
    }

    fn add_uri_action(&mut self, uri: &str) -> i64 {
        if let Some(&n) = self.uri_actions.get(uri) {
            return n;
        }
        let c = &mut self.core;
        c.new_obj();
        let string = c.hex_string(uri.as_bytes());
        c.s(&format!("<<\n/S /URI\n/URI {string}\n>>\n"));
        c.end_obj();
        let n = c.obj_number();
        self.uri_actions.insert(uri.into(), n);
        n
    }

    fn add_annotation_object(&mut self, aid: AnnotId, index: usize) -> Result<(), String> {
        let a = self.core.annots[aid].clone();
        let (x1, x2) = (a.x1.min(a.x2), a.x1.max(a.x2));
        let (y1, y2) = (a.y1.min(a.y2), a.y1.max(a.y2));
        if a.uri.is_empty() {
            return Err("PDFjet does not draw a link to a destination yet.".into());
        }
        let action = self.add_uri_action(&a.uri);
        let c = &mut self.core;
        c.new_obj();
        c.annots[aid].obj_number = c.obj_number();
        let rect = format!(
            "{} {} {} {}",
            writable_float32(x1)?,
            writable_float32(y1)?,
            writable_float32(x2)?,
            writable_float32(y2)?
        );
        c.s(&format!("<<\n/Type /Annot\n/Subtype /Link\n/Rect [{rect}]\n/Border [0 0 0]\n/F 4\n"));
        let description = if !a.alt_description.is_empty() { &a.alt_description } else { &a.uri };
        if !description.is_empty() {
            c.s("/Contents ");
            c.text_string(description);
            c.s("\n");
        }
        c.s(&format!("/A {action} 0 R\n/StructParent {index}\n>>\n"));
        c.end_obj();
        Ok(())
    }

    fn add_all_pages(&mut self, resources: i64) -> Result<(), String> {
        let mut index = self.pages.len();
        for e in self.annot_elements.clone() {
            if let Some(a) = self.core.elems[e].annotation {
                self.add_annotation_object(a, index)?;
                index += 1;
            }
        }
        self.pages_obj_number = self.core.reserve_obj_number();
        for i in 0..self.pages.len() {
            let page = &self.pages[i];
            let c = &mut self.core;
            c.begin_reserved_obj(page.obj_number);
            c.s(&format!("<<\n/Type /Page\n/Parent {} 0 R\n/MediaBox [0 0 ", self.pages_obj_number));
            c.float32(page.width)?;
            c.s(" ");
            c.float32(page.height)?;
            let contents: String = page.contents.iter().map(|n| format!("{n} 0 R ")).collect();
            c.s(&format!("]\n/Resources {resources} 0 R\n/Contents [ {contents}]\n"));
            if !page.annots.is_empty() {
                let annots: String = page.annots.iter().map(|&a| format!("{} 0 R ", c.annots[a].obj_number)).collect();
                c.s(&format!("/Annots [ {annots}]\n"));
            }
            c.s(&format!("/Tabs /S\n/StructParents {i}\n>>\n"));
            c.end_obj();
        }
        Ok(())
    }

    fn add_pages_object(&mut self) {
        let c = &mut self.core;
        c.begin_reserved_obj(self.pages_obj_number);
        let kids: String = self.pages.iter().map(|p| format!("{} 0 R\n", p.obj_number)).collect();
        c.s(&format!("<<\n/Type /Pages\n/Kids [\n{kids}]\n/Count {}\n>>\n", self.pages.len()));
        c.end_obj();
    }

    fn add_struct_tree_root_object(&mut self) -> i64 {
        let c = &mut self.core;
        let root = c.struct_tree_root_number;
        c.begin_reserved_obj(root);
        c.s(&format!(
            "<<\n/Type /StructTreeRoot\n/ParentTree {} 0 R\n/K [\n{} 0 R\n]\n",
            c.parent_tree_number, c.document_element_number
        ));
        if !self.roles.is_empty() {
            c.s("/RoleMap <<");
            for (from, to) in ROLE_MAP {
                if self.roles.contains(*from) {
                    c.s(&format!(" /{from} /{to}"));
                }
            }
            c.s(" >>\n");
        }
        c.s(">>\n");
        c.end_obj();
        root
    }

    fn add_nums_parent_tree(&mut self) {
        let c = &mut self.core;
        c.begin_reserved_obj(c.parent_tree_number);
        c.s("<<\n/Nums [\n");
        // Written as they go, no string made of each: a number for every
        // marked content of the document
        for (i, page) in self.pages.iter_mut().enumerate() {
            c.integer(i as i64);
            c.s(" [");
            for &n in &page.mcid_numbers {
                c.s(" ");
                c.integer(n);
                c.s(" 0 R");
            }
            c.s("]\n");
            page.mcid_numbers.clear();
        }
        for (sp, &e) in (self.pages.len()..).zip(&self.annot_elements) {
            let t = format!("{sp} {} 0 R\n", c.elems.obj_number(e));
            c.s(&t);
        }
        c.s("]\n>>\n");
        c.end_obj();
    }

    fn add_struct_document_object(&mut self, parent: i64) {
        let c = &mut self.core;
        c.begin_reserved_obj(c.document_element_number);
        let kids: String = self.document_kids.iter().map(|n| format!("{n} 0 R\n")).collect();
        c.s(&format!("<<\n/Type /StructElem\n/S /Document\n/P {parent} 0 R\n/K [\n{kids}]\n>>\n"));
        c.end_obj();
    }

    fn add_info_object(&mut self) -> i64 {
        let date = format!("D:{}", self.create_date.replace(['-', 'T', ':'], ""));
        let c = &mut self.core;
        c.new_obj();
        c.s("<<\n");
        for (key, text) in [
            ("/Title ", &self.title),
            ("/Author ", &self.author),
            ("/Subject ", &self.subject),
            ("/Keywords ", &self.keywords),
            ("/Creator ", &self.creator),
        ] {
            if !text.is_empty() {
                c.s(key);
                c.text_string(text);
                c.s("\n");
            }
        }
        c.s("/Producer ");
        c.text_string(PRODUCER);
        c.s("\n/CreationDate ");
        c.byte_string(&date);
        c.s("\n>>\n");
        c.end_obj();
        c.obj_number()
    }

    fn add_outline_dict(&mut self, list: &[Bookmark]) -> i64 {
        let c = &mut self.core;
        c.new_obj();
        let at = c.obj_number();
        let ch = &list[0].children;
        c.s(&format!(
            "<<\n/Type /Outlines\n/First {} 0 R\n/Last {} 0 R\n/Count {}\n>>\n",
            at + list[ch[0]].obj_number,
            at + list[*ch.last().unwrap()].obj_number,
            ch.len()
        ));
        c.end_obj();
        at
    }

    fn add_outline_item(&mut self, outlines: i64, list: &[Bookmark], i: usize) -> Result<(), String> {
        let b = &list[i];
        let c = &mut self.core;
        c.new_obj();
        c.s("<<\n/Title ");
        c.text_string(&b.title);
        c.s(&format!("\n/Parent {} 0 R\n", outlines + list[b.parent.unwrap()].obj_number));
        if let Some(p) = b.prev {
            c.s(&format!("/Prev {} 0 R\n", outlines + list[p].obj_number));
        }
        if let Some(n) = b.next {
            c.s(&format!("/Next {} 0 R\n", outlines + list[n].obj_number));
        }
        if !b.children.is_empty() {
            c.s(&format!(
                "/First {} 0 R\n/Last {} 0 R\n/Count {}\n",
                outlines + list[b.children[0]].obj_number,
                outlines + list[*b.children.last().unwrap()].obj_number,
                -(b.children.len() as i64)
            ));
        }
        c.s(&format!("/Dest [{} 0 R /XYZ 0 ", b.page_obj_number));
        c.float32(b.y)?;
        c.s(" 0]\n>>\n");
        c.end_obj();
        Ok(())
    }

    fn add_root_object(&mut self, struct_tree_root: i64, outlines: i64) -> i64 {
        let af = self.associated_files_entries();
        let c = &mut self.core;
        c.new_obj();
        c.s(&format!(
            "<<\n/Type /Catalog\n/Lang {}\n/StructTreeRoot {struct_tree_root} 0 R\n/MarkInfo <</Marked true>>\n/ViewerPreferences <</DisplayDocTitle true>>\n/Pages {} 0 R\n{af}/Metadata {} 0 R\n/OutputIntents [{} 0 R]\n{}>>\n",
            c.hex_string(self.language.as_bytes()),
            self.pages_obj_number,
            self.metadata_obj_number,
            self.output_intent_obj_number,
            if outlines > 0 { format!("/Outlines {outlines} 0 R\n") } else { String::new() }
        ));
        c.end_obj();
        c.obj_number()
    }

    /// AddMetadata: an rdf:Description of a standard that asks for
    /// properties of its own, such as the invoice standards that say which of
    /// the files the document carries is the invoice; written into the
    /// metadata as given, so XML
    pub fn add_metadata(&mut self, rdf_description: &str) {
        self.metadata.push(rdf_description.to_string());
    }

    /// NewEmbeddedFileWithRelationship and AddAssociatedFile
    pub fn add_associated_file(
        &mut self,
        file_name: &str,
        data: &[u8],
        media_type: &str,
        relationship: &str,
        description: &str,
    ) {
        let content = deflate(data);
        let date = format!("D:{}", self.create_date.replace(['-', 'T', ':'], ""));
        let c = &mut self.core;
        c.new_obj();
        c.s(&format!(
            "<<\n/Type /EmbeddedFile\n/Subtype {}\n/Params <</Size {} /ModDate ",
            to_name(media_type),
            data.len()
        ));
        c.byte_string(&date);
        let content = c.crypt_owned(content);
        c.s(&format!(">>\n/Filter /FlateDecode\n/Length {}\n>>\nstream\n", content.len()));
        c.bytes_owned(content);
        c.s("\nendstream\n");
        c.end_obj();
        c.new_obj();
        let f = c.hex_string(&file_spec_bytes(file_name));
        c.s(&format!("<<\n/Type /Filespec\n/F {f}\n/UF "));
        c.text_string(file_name);
        c.s(&format!("\n/AFRelationship {relationship}\n/Desc "));
        c.text_string(description);
        let stream = c.obj_number() - 1;
        c.s(&format!("\n/EF <</F {stream} 0 R /UF {stream} 0 R>>\n>>\n"));
        c.end_obj();
        self.associated_files.push(EmbeddedFile { file_name: file_name.into(), obj_number: c.obj_number() });
    }

    fn associated_files_entries(&self) -> String {
        if self.associated_files.is_empty() {
            return String::new();
        }
        let mut sorted: Vec<&EmbeddedFile> = self.associated_files.iter().collect();
        sorted.sort_by(|a, b| a.file_name.encode_utf16().cmp(b.file_name.encode_utf16()));
        let name = |f: &EmbeddedFile| {
            if self.core.file_key.is_some() {
                self.core.hex_string(&utf16_bytes(&f.file_name))
            } else {
                text_string_of(&f.file_name)
            }
        };
        let names: String = sorted.iter().map(|f| format!("{} {} 0 R", name(f), f.obj_number)).collect();
        let af: Vec<String> = self.associated_files.iter().map(|f| format!("{} 0 R", f.obj_number)).collect();
        format!("/AF [{}]\n/Names <</EmbeddedFiles <</Names [{names}]>>>>\n", af.join(" "))
    }

    /// The cross-reference stream (7.5.8), last: of each object where it
    /// starts, or its object stream and its index there, in as few bytes
    /// as the largest of them needs; the trailer's entries in its
    /// dictionary. Not encrypted (7.6.1)
    fn add_xref_stream(&mut self, info: i64, root: i64) {
        let c = &mut self.core;
        c.new_obj();
        let number = c.obj_number();
        let start = c.obj_offsets[(number - 1) as usize];
        let largest = c.obj_offsets.iter().copied().chain(c.packed.iter().map(|p| p.0)).max().unwrap_or(0).max(0);
        let width = (8 - (largest as u64).leading_zeros() as usize / 8).max(1);
        // Each row after a byte of PNG's Up predictor, the difference from
        // the row above: offsets that grow a little each row compress well
        let columns = width + 3;
        let mut rows = Vec::with_capacity((c.obj_offsets.len() + 1) * (columns + 1));
        let mut above = vec![0u8; columns];
        let mut row = |kind: u8, field: u64, last: u16| {
            let mut r = [0u8; 11];
            r[0] = kind;
            r[1..1 + width].copy_from_slice(&field.to_be_bytes()[8 - width..]);
            r[1 + width..columns].copy_from_slice(&last.to_be_bytes());
            rows.push(2);
            for i in 0..columns {
                rows.push(r[i].wrapping_sub(above[i]));
            }
            above.copy_from_slice(&r[..columns]);
        };
        row(0, 0, 65535);
        for (i, &offset) in c.obj_offsets.iter().enumerate() {
            match c.packed.get(i) {
                Some(&(stream, index)) if stream > 0 => row(2, stream as u64, index as u16),
                _ if offset < 0 => row(0, 0, 65535),
                _ => row(1, offset as u64, 0),
            }
        }
        let data = deflate(&rows);
        let encrypt = if c.file_key.is_some() { format!("/Encrypt {} 0 R\n", c.encryption_obj) } else { String::new() };
        let uuid = &self.uuid;
        c.s(&format!(
            "<<\n/Type /XRef\n/Size {}\n/W [1 {width} 2]\n/ID[<{uuid}><{uuid}>]\n{encrypt}/Info {info} 0 R\n/Root {root} 0 R\n/Filter /FlateDecode\n/DecodeParms <</Columns {columns} /Predictor 12>>\n/Length {}\n>>\nstream\n",
            number + 1,
            data.len()
        ));
        c.bytes_owned(data);
        c.s("\nendstream\nendobj\nstartxref\n");
        c.integer(start);
        c.s("\n%%EOF\n");
    }

    pub(crate) fn trailer_of(&self, info: i64, root: i64) -> Result<String, String> {
        debug_assert!(!self.core.has_packed_objects(), "packed objects need the cross-reference stream");
        // 20 bytes a line, made on the stack: a line for every object
        let mut t = String::with_capacity(64 + 20 * self.core.obj_offsets.len() + 160);
        t += &format!("xref\n0 {}\n0000000000 65535 f \n", root + 1);
        for &o in &self.core.obj_offsets {
            if o < 0 {
                t += "0000000000 65535 f \n";
                continue;
            }
            let mut buf = [0u8; 20];
            let digits = crate::fastfloat::u64_digits(&mut buf, o as u64);
            if digits.len() > 10 {
                return Err(format!("The PDF is too large for a cross-reference table: an object starts at byte {o}."));
            }
            for _ in digits.len()..10 {
                t.push('0');
            }
            t.push_str(std::str::from_utf8(digits).expect("digits"));
            t.push_str(" 00000 n \n");
        }
        let (size, uuid, startxref) = (root + 1, &self.uuid, self.core.out.len());
        t += &format!(
            "trailer\n<<\n/Size {size}\n/ID[<{uuid}><{uuid}>]\n{}/Info {info} 0 R\n/Root {root} 0 R\n>>\nstartxref\n{startxref}\n%%EOF\n",
            if self.core.file_key.is_some() {
                format!("/Encrypt {} 0 R\n", self.core.encryption_obj)
            } else {
                String::new()
            }
        );
        Ok(t)
    }
}

struct Bookmark {
    title: String,
    parent: Option<usize>,
    prev: Option<usize>,
    next: Option<usize>,
    children: Vec<usize>,
    page_obj_number: i64,
    y: f64,
    obj_number: i64,
}

/// The bookmarks of the headings, listed level by level from the root
fn bookmarks_of_headings(headings: &[Heading], pages: &[Page]) -> Vec<Bookmark> {
    let mut all = vec![Bookmark {
        title: String::new(),
        parent: None,
        prev: None,
        next: None,
        children: vec![],
        page_obj_number: 0,
        y: 0.0,
        obj_number: 0,
    }];
    let mut stack: Vec<(i64, usize)> = Vec::new();
    for h in headings {
        while stack.last().is_some_and(|s| s.0 >= h.level) {
            stack.pop();
        }
        let parent = stack.last().map_or(0, |s| s.1);
        let id = all.len();
        let page = &pages[h.page];
        let mut b = Bookmark {
            title: h.title.clone(),
            parent: Some(parent),
            prev: None,
            next: None,
            children: vec![],
            page_obj_number: page.obj_number,
            y: f(page.height - h.top),
            obj_number: 0,
        };
        if let Some(&last) = all[parent].children.last() {
            b.prev = Some(last);
            all[last].next = Some(id);
        }
        all.push(b);
        all[parent].children.push(id);
        stack.push((h.level, id));
    }
    // Numbered level by level from the root, breadth first; the list kept in
    // that order, each bookmark's links by its place in it
    let mut order = Vec::with_capacity(all.len());
    let mut queue = std::collections::VecDeque::from([0usize]);
    while let Some(b) = queue.pop_front() {
        order.push(b);
        queue.extend(all[b].children.iter().copied());
    }
    let mut place = vec![0usize; all.len()];
    for (i, &b) in order.iter().enumerate() {
        place[b] = i;
    }
    let mut list: Vec<Bookmark> = Vec::with_capacity(all.len());
    for &b in &order {
        let o = &all[b];
        list.push(Bookmark {
            title: o.title.clone(),
            parent: o.parent.map(|p| place[p]),
            prev: o.prev.map(|p| place[p]),
            next: o.next.map(|p| place[p]),
            children: o.children.iter().map(|&c| place[c]).collect(),
            page_obj_number: o.page_obj_number,
            y: o.y,
            obj_number: place[b] as i64,
        });
    }
    list
}

const ROLE_MAP: &[(&str, &str)] = &[("Title", "P"), ("Em", "Span"), ("Strong", "Span")];

fn placed_as_block(elems: &Elems, e: &StructElement) -> bool {
    const INLINE: &[&str] = &["Figure", "Formula", "Form", "Note", "Link", "Annot"];
    const GROUPING: &[&str] = &[
        "Document", "Part", "Art", "Sect", "Div", "BlockQuote", "Caption", "TOC", "TOCI", "Index", "NonStruct",
        "Private",
    ];
    if !INLINE.contains(&e.structure.as_str()) {
        return false;
    }
    match e.parent {
        None => true,
        Some(p) => GROUPING.contains(&elems.structure(p)),
    }
}

fn with_placement_block(attributes: &str) -> String {
    const LAYOUT: &str = "<</O /Layout ";
    if attributes.is_empty() {
        return "<</O /Layout /Placement /Block>>".into();
    }
    if let Some(rest) = attributes.strip_prefix(LAYOUT) {
        return format!("{LAYOUT}/Placement /Block {rest}");
    }
    format!("[{attributes} <</O /Layout /Placement /Block>>]")
}

/// The PDF/UA schema put in the extension
/// schemas of a description that has some, as PDF/A allows one list of
/// them; false when none has
fn with_pdf_ua_schema(descriptions: &mut [String]) -> bool {
    let start = PDF_UA_EXTENSION_SCHEMAS.find("<rdf:Bag>\n").expect("the bag") + "<rdf:Bag>\n".len();
    let end = PDF_UA_EXTENSION_SCHEMAS.find("    </rdf:Bag>").expect("its end");
    let item = PDF_UA_EXTENSION_SCHEMAS[start..end].trim_end_matches('\n');
    for d in descriptions.iter_mut() {
        let Some(schemas) = d.find("<pdfaExtension:schemas>") else { continue };
        let Some(bag) = d[schemas..].find("<rdf:Bag>") else { continue };
        let at = schemas + bag + "<rdf:Bag>".len();
        *d = format!("{}\n{}{}", &d[..at], item, &d[at..]);
        return true;
    }
    false
}

const PDF_UA_EXTENSION_SCHEMAS: &str = "<rdf:Description rdf:about=\"\"\n    xmlns:pdfaExtension=\"http://www.aiim.org/pdfa/ns/extension/\"\n    xmlns:pdfaSchema=\"http://www.aiim.org/pdfa/ns/schema#\"\n    xmlns:pdfaProperty=\"http://www.aiim.org/pdfa/ns/property#\">\n  <pdfaExtension:schemas>\n    <rdf:Bag>\n      <rdf:li rdf:parseType=\"Resource\">\n        <pdfaSchema:namespaceURI>http://www.aiim.org/pdfua/ns/id/</pdfaSchema:namespaceURI>\n        <pdfaSchema:prefix>pdfuaid</pdfaSchema:prefix>\n        <pdfaSchema:schema>PDF/UA identification schema</pdfaSchema:schema>\n        <pdfaSchema:property>\n          <rdf:Seq>\n            <rdf:li rdf:parseType=\"Resource\">\n              <pdfaProperty:category>internal</pdfaProperty:category>\n              <pdfaProperty:description>PDF/UA version identifier</pdfaProperty:description>\n              <pdfaProperty:name>part</pdfaProperty:name>\n              <pdfaProperty:valueType>Integer</pdfaProperty:valueType>\n            </rdf:li>\n          </rdf:Seq>\n        </pdfaSchema:property>\n      </rdf:li>\n    </rdf:Bag>\n  </pdfaExtension:schemas>\n</rdf:Description>\n";

/// A text string: UTF-16BE with its byte order mark, in hexadecimal
/// A text string's bytes: UTF-16BE with a byte order mark
pub fn utf16_bytes(text: &str) -> Vec<u8> {
    let mut bytes = vec![0xFE, 0xFF];
    for u in text.encode_utf16() {
        bytes.extend_from_slice(&u.to_be_bytes());
    }
    bytes
}

pub fn text_string_of(text: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut hex = String::with_capacity(6 + 4 * text.len());
    hex.push_str("<feff");
    for u in text.encode_utf16() {
        for shift in [12, 8, 4, 0] {
            hex.push(HEX[(u >> shift & 15) as usize] as char);
        }
    }
    hex.push('>');
    hex
}

fn file_spec_bytes(file_name: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    for ch in file_name.chars() {
        let c = ch as u32;
        if ch == '/' {
            bytes.extend_from_slice(b"\\/");
        } else if ch == '\\' || !(0x20..=0x7e).contains(&c) {
            bytes.push(b'_');
        } else {
            bytes.push(c as u8);
        }
    }
    bytes
}

fn to_name(media_type: &str) -> String {
    let mut name = String::from("/");
    for b in media_type.bytes() {
        if b > 0x20 && b < 0x7f && !b"()<>[]{}/%#".contains(&b) {
            name.push(b as char);
        } else {
            name += &format!("#{b:02X}");
        }
    }
    name
}

/// The text without what XML does not allow
pub fn clean_text(text: &str) -> String {
    text.chars()
        .filter(|&ch| {
            let c = ch as u32;
            c == 0x09 || c == 0x0a || c == 0x0d || (c >= 0x20 && c != 0xfffe && c != 0xffff)
        })
        .collect()
}

fn escape_xml(text: &str) -> String {
    let mut out = String::new();
    for ch in clean_text(text).chars() {
        match ch {
            '&' => out += "&amp;",
            '<' => out += "&lt;",
            '>' => out += "&gt;",
            '\r' => out += "&#13;",
            c => out.push(c),
        }
    }
    out
}

/// The UTF-8 bytes of the text, in hexadecimal
pub fn hex_of(text: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(text.len() * 2);
    for b in text.bytes() {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 15) as usize] as char);
    }
    s
}

/// zlib, as /FlateDecode reads it, at level 2, of the pages, the fonts and
/// the rest: zlib-rs's levels 1 to 3 its "fast" strategy. The fair test's
/// statement, its PDF 410.6 KB in 4.07 ms at 5, 415.2 KB in 3.39 ms at 2;
/// the report 1,847 KB in 4.89 ms, 1,850 KB in 4.59; the invoice 34.1 KB in
/// 1.50 ms, 34.3 KB in 1.45 (13 December 2026): at most 1.1% larger, up
/// to 17% faster. Level 1 made the statement 4% larger. The streams may
/// differ from those of other encoders, their content not: compare PDFs
/// uncompressed.
pub fn deflate(data: &[u8]) -> Vec<u8> {
    deflate_level(data, 2)
}

/// zlib at the level: 2, for the pages and the rest (deflate). A compressor of each level is
/// kept and reset, as in a pool: making one is most of
/// the time of a small stream, 50 µs of a font's 3 KB (30 November 2026).
pub fn deflate_level(data: &[u8], level: u32) -> Vec<u8> {
    use flate2::{Compress, Compression, FlushCompress, Status};
    thread_local! {
        static KEPT: std::cell::RefCell<Vec<(u32, Compress)>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    KEPT.with(|kept| {
        let mut kept = kept.borrow_mut();
        let i = match kept.iter().position(|(l, _)| *l == level) {
            Some(i) => i,
            None => {
                kept.push((level, Compress::new(Compression::new(level), true)));
                kept.len() - 1
            }
        };
        let c = &mut kept[i].1;
        c.reset();
        let mut out = Vec::with_capacity(data.len() / 3 + 64);
        loop {
            let before = c.total_in() as usize;
            let status =
                c.compress_vec(&data[before..], &mut out, FlushCompress::Finish).expect("deflate takes any bytes");
            if status == Status::StreamEnd {
                break;
            }
            out.reserve(out.capacity().max(4096));
        }
        out
    })
}

/// The time now, as 2026-12-02T10:20:30Z; in WebAssembly, which has no
/// clock without JavaScript, an error
#[cfg(not(target_arch = "wasm32"))]
fn now_iso() -> Result<String, &'static str> {
    let secs =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    Ok(format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem / 60 % 60, rem % 60))
}

#[cfg(target_arch = "wasm32")]
fn now_iso() -> Result<String, &'static str> {
    Err("PdfOptions needs a create_date in WebAssembly, which has no clock.")
}

#[cfg(not(target_arch = "wasm32"))]
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// 16 random bytes in hexadecimal, for the /ID: from /dev/urandom, or
/// where there is none, as on Windows, from the random keys of the
/// standard library's hash maps, which come from the system's random source;
/// in WebAssembly, which has none without JavaScript, an error
#[cfg(not(target_arch = "wasm32"))]
fn random_uuid() -> Result<String, &'static str> {
    use std::hash::{BuildHasher, Hasher};
    let mut bytes = [0u8; 16];
    let read = std::fs::File::open("/dev/urandom").and_then(|mut file| {
        use std::io::Read;
        file.read_exact(&mut bytes)
    });
    if read.is_err() {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        for (i, half) in bytes.chunks_mut(8).enumerate() {
            let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
            hasher.write_u128(nanos);
            hasher.write_usize(i);
            half.copy_from_slice(&hasher.finish().to_be_bytes());
        }
    }
    const HEX: &[u8; 16] = b"0123456789abcdef";
    Ok(bytes.iter().flat_map(|b| [HEX[(b >> 4) as usize] as char, HEX[(b & 15) as usize] as char]).collect())
}

#[cfg(target_arch = "wasm32")]
fn random_uuid() -> Result<String, &'static str> {
    Err("PdfOptions needs a uuid in WebAssembly, which has no random source.")
}

pub fn format_number(v: f64) -> String {
    format_float32(v)
}

pub fn push_number(out: &mut Vec<u8>, v: f64) {
    push_float32(out, v)
}
