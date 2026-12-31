//! The engine as a WebAssembly module, for a Worker or Node: JavaScript gives
//! it the fonts once (add_font), then each request (write), with the moment
//! and the document ID, which wasm32-unknown-unknown has no clock or random
//! numbers for; the PDF, or the words of its refusal, is read back in its
//! pieces (result_pieces, result_ptr, result_len), and let go (result_free).

use crate::flow::{Extension, write_json_with};
use crate::font::release_unused_fonts;
use crate::pdf::PdfOptions;
use crate::request::write_request;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

thread_local! {
    static FONTS: RefCell<HashMap<String, Arc<[u8]>>> = RefCell::new(HashMap::new());
    static RESULT: RefCell<Vec<Vec<u8>>> = const { RefCell::new(Vec::new()) };
    static LOW_MEMORY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The images and the user's fonts of the next document of PDFjet's
    /// JSON (doc_add_image, doc_add_font), let go once it is written
    static DOC_IMAGES: RefCell<HashMap<String, Vec<u8>>> = RefCell::new(HashMap::new());
    static DOC_FONTS: RefCell<HashMap<String, Arc<[u8]>>> = RefCell::new(HashMap::new());
    static DOC_FILES: RefCell<HashMap<String, Vec<u8>>> = RefCell::new(HashMap::new());
    // What JavaScript prepared once for many documents (prepareFont,
    // prepareImage), by the number this module gave it, until let go
    static KEPT: RefCell<HashMap<u32, Kept>> = RefCell::new(HashMap::new());
    static NEXT_KEPT: std::cell::Cell<u32> = const { std::cell::Cell::new(1) };
    static DOC_PREPARED: RefCell<HashMap<String, Arc<crate::image::ImageData>>> = RefCell::new(HashMap::new());
}

/// Room for n bytes, which JavaScript fills
/// The version of the module's interface with npm's core.js: the
/// functions and how they are called. core.js refuses a module of another,
/// which would fail obscurely, and names the PDFjet version to install.
/// 2 (2 December 2026): doc_add_image and doc_add_file take the bytes'
/// room from alloc, not a copy of them; JavaScript no longer frees it
pub const ABI: u32 = 2;

#[unsafe(no_mangle)]
pub extern "C" fn pdfjet_abi() -> u32 {
    ABI
}

/// The version of PDFjet this module was built from: major * 1,000,000 +
/// minor * 1,000 + patch, 1.0.1 as 1000001
#[unsafe(no_mangle)]
pub extern "C" fn pdfjet_version() -> u32 {
    let mut parts = env!("CARGO_PKG_VERSION").split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    let (major, minor, patch) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    major * 1_000_000 + minor * 1_000 + patch
}

#[unsafe(no_mangle)]
pub extern "C" fn alloc(n: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(n.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// # Safety
///
/// The pointer and the size are what `alloc` gave the caller.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dealloc(p: *mut u8, n: usize) {
    unsafe { drop(Vec::from_raw_parts(p, 0, n.max(1))) }
}

unsafe fn bytes<'a>(p: *const u8, n: usize) -> &'a [u8] {
    if n == 0 { &[] } else { unsafe { std::slice::from_raw_parts(p, n) } }
}

/// PNGs read a row at a time, never whole, from now on: 1, or 0 for whole
#[unsafe(no_mangle)]
pub extern "C" fn set_low_memory(on: i32) {
    LOW_MEMORY.with(|l| l.set(on != 0));
}

/// The font of the name, its .otf
///
/// # Safety
///
/// Each pointer and its length are bytes of this module's memory, as JavaScript
/// writes them there after `alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn add_font(name: *const u8, name_len: usize, data: *const u8, data_len: usize) {
    let name = String::from_utf8_lossy(unsafe { bytes(name, name_len) }).into_owned();
    let data: Arc<[u8]> = unsafe { bytes(data, data_len) }.into();
    FONTS.with(|f| f.borrow_mut().insert(name, data));
}

/// The PDF of the request: 0, and the PDF in the result, or 1, and the
/// words of its refusal
///
/// # Safety
///
/// Each pointer and its length are bytes of this module's memory, as JavaScript
/// writes them there after `alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn write(
    req: *const u8,
    req_len: usize,
    date: *const u8,
    date_len: usize,
    uuid: *const u8,
    uuid_len: usize,
) -> i32 {
    let data = unsafe { bytes(req, req_len) };
    let create_date = String::from_utf8_lossy(unsafe { bytes(date, date_len) }).into_owned();
    let uuid = String::from_utf8_lossy(unsafe { bytes(uuid, uuid_len) }).into_owned();
    let result = FONTS.with(|fonts| {
        let fonts = fonts.borrow();
        let loader =
            |name: &str| fonts.get(name).cloned().ok_or_else(|| format!("The font {name} is not one of the Worker's."));
        let has_font = |name: &str| fonts.contains_key(name);
        let low_memory_images = LOW_MEMORY.with(|l| l.get());
        let options =
            PdfOptions { create_date: Some(create_date), uuid: Some(uuid), low_memory_images, ..PdfOptions::default() };
        write_request(data, &loader, &has_font, options)
    });
    let (code, pieces) = match result {
        Ok(pdf) => (0, pdf),
        Err(e) => (1, vec![e.into_bytes()]),
    };
    RESULT.with(|r| *r.borrow_mut() = pieces);
    release_unused_fonts();
    code
}

/// PDFjet Pro's part of the document, registered by Pro's module when it is
/// loaded (its pro_init): the core's module and Pro's are one .wasm, the
/// core's exports its own
static EXTENSION: std::sync::OnceLock<&'static Extension> = std::sync::OnceLock::new();

/// The extension the documents are written with, from now on; once
pub fn register_extension(extension: &'static Extension) {
    let _ = EXTENSION.set(extension);
}

/// The bytes JavaScript wrote into the room of alloc(n), taken as they are:
/// not copied (a 10 MB photo needed 20 MB while it was), and freed with the
/// document
unsafe fn taken(p: *mut u8, n: usize) -> Vec<u8> {
    unsafe { Vec::from_raw_parts(p, n, n.max(1)) }
}

/// A font's bytes, kept so that its parsing is kept too (font.rs's cache
/// holds a font while its bytes are held); an image's bytes, and what was
/// read of a PNG, a JPEG, a BMP or a WebP, or why it could not be read
enum Kept {
    Font(Arc<[u8]>),
    Image { bytes: Vec<u8>, read: Option<Result<Arc<crate::image::ImageData>, String>> },
}

fn keep(kept: Kept) -> u32 {
    let n = NEXT_KEPT.with(|c| {
        let n = c.get();
        c.set(n.wrapping_add(1).max(1));
        n
    });
    KEPT.with(|k| k.borrow_mut().insert(n, kept));
    n
}

/// A font kept for many documents, its bytes in the room of alloc(len),
/// which the module keeps: its number, for doc_use_font
///
/// # Safety
///
/// The pointer and its length are bytes of this module's memory, as JavaScript
/// writes them there after `alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kept_font(data: *mut u8, data_len: usize) -> u32 {
    keep(Kept::Font(Arc::from(unsafe { taken(data, data_len) })))
}

/// An image kept for many documents, its bytes in the room of alloc(len),
/// which the module keeps; a PNG, a JPEG, a BMP or a WebP read now, once (an SVG is
/// read by each document): its number, for doc_use_image
///
/// # Safety
///
/// The pointer and its length are bytes of this module's memory, as JavaScript
/// writes them there after `alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kept_image(data: *mut u8, data_len: usize) -> u32 {
    let bytes = unsafe { taken(data, data_len) };
    let start = bytes.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(0);
    let read = if bytes[start..].starts_with(b"<") {
        None
    } else {
        let low_memory = LOW_MEMORY.with(|l| l.get());
        Some(crate::image::read_image_with(&bytes, low_memory).and_then(|read| {
            if read.color_space == "DeviceCMYK" {
                Err(crate::image::CMYK_REFUSED.to_string())
            } else {
                Ok(Arc::new(read))
            }
        }))
    };
    keep(Kept::Image { bytes, read })
}

/// What was kept under the number let go
#[unsafe(no_mangle)]
pub extern "C" fn kept_free(n: u32) {
    KEPT.with(|k| k.borrow_mut().remove(&n));
    release_unused_fonts();
}

/// A kept font as a face of the user's font for the next document, by its
/// key (as doc_add_font's): 0, or 1 if nothing is kept under the number
///
/// # Safety
///
/// The pointer and its length are bytes of this module's memory, as JavaScript
/// writes them there after `alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn doc_use_font(id: *const u8, id_len: usize, n: u32) -> i32 {
    let id = String::from_utf8_lossy(unsafe { bytes(id, id_len) }).into_owned();
    match KEPT.with(|k| match k.borrow().get(&n) {
        Some(Kept::Font(b)) => Some(b.clone()),
        _ => None,
    }) {
        Some(b) => {
            DOC_FONTS.with(|m| m.borrow_mut().insert(id, b));
            0
        }
        None => 1,
    }
}

/// A kept image as an image of the next document, by its id: 0, 1 if
/// nothing is kept under the number, or 2 if it could not be read, the
/// words of why in the result
///
/// # Safety
///
/// The pointer and its length are bytes of this module's memory, as JavaScript
/// writes them there after `alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn doc_use_image(id: *const u8, id_len: usize, n: u32) -> i32 {
    let id = String::from_utf8_lossy(unsafe { bytes(id, id_len) }).into_owned();
    KEPT.with(|k| match k.borrow().get(&n) {
        Some(Kept::Image { bytes, read }) => {
            if let Some(Err(e)) = read {
                RESULT.with(|r| *r.borrow_mut() = vec![format!("images.{id}: {e}").into_bytes()]);
                return 2;
            }
            if let Some(Ok(read)) = read {
                DOC_PREPARED.with(|m| m.borrow_mut().insert(id.clone(), read.clone()));
            }
            DOC_IMAGES.with(|m| m.borrow_mut().insert(id, bytes.clone()));
            0
        }
        _ => 1,
    })
}

/// An image of the next document of PDFjet's JSON, by its id; its bytes in
/// the room of alloc(data_len), which the module keeps (ABI 2)
///
/// # Safety
///
/// Each pointer and its length are bytes of this module's memory, as JavaScript
/// writes them there after `alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn doc_add_image(id: *const u8, id_len: usize, data: *mut u8, data_len: usize) {
    let id = String::from_utf8_lossy(unsafe { bytes(id, id_len) }).into_owned();
    let data = unsafe { taken(data, data_len) };
    DOC_IMAGES.with(|m| m.borrow_mut().insert(id, data));
}

/// A file the next document of PDFjet's JSON attaches, by its id; its bytes
/// in the room of alloc(data_len), which the module keeps (ABI 2)
///
/// # Safety
///
/// Each pointer and its length are bytes of this module's memory, as JavaScript
/// writes them there after `alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn doc_add_file(id: *const u8, id_len: usize, data: *mut u8, data_len: usize) {
    let id = String::from_utf8_lossy(unsafe { bytes(id, id_len) }).into_owned();
    let data = unsafe { taken(data, data_len) };
    DOC_FILES.with(|m| m.borrow_mut().insert(id, data));
}

/// A face of the user's font for the next document of PDFjet's JSON, by
/// its key: "myfont", "myfont/bold", "myfont/italic", "myfont/boldItalic"
///
/// # Safety
///
/// Each pointer and its length are bytes of this module's memory, as JavaScript
/// writes them there after `alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn doc_add_font(key: *const u8, key_len: usize, data: *const u8, data_len: usize) {
    let key = String::from_utf8_lossy(unsafe { bytes(key, key_len) }).into_owned();
    let data: Arc<[u8]> = unsafe { bytes(data, data_len) }.into();
    DOC_FONTS.with(|m| m.borrow_mut().insert(key, data));
}

/// An instance of a variable font, a .ttf or a .otf of CFF2 outlines, at the
/// values of its axes, given as JSON, {"wght": 350}: 0, and the static font
/// in the result, or 1, and the words of its refusal. JavaScript keeps the
/// instances it makes, in its own memory, which is let go, not in the
/// module's, which never shrinks
///
/// # Safety
///
/// Each pointer and its length are bytes of this module's memory, as JavaScript
/// writes them there after `alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn instance_font(data: *const u8, data_len: usize, axes: *const u8, axes_len: usize) -> i32 {
    let data = unsafe { bytes(data, data_len) };
    let axes = unsafe { bytes(axes, axes_len) };
    let result = axis_values(axes).and_then(|values| {
        let values: Vec<(&str, f32)> = values.iter().map(|(t, v)| (t.as_str(), *v)).collect();
        crate::varfont::instance_font(data, &values)
    });
    let (code, piece) = match result {
        Ok(font) => (0, font),
        Err(e) => (1, e.into_bytes()),
    };
    RESULT.with(|r| *r.borrow_mut() = vec![piece]);
    code
}

/// The axis values of the JSON, {"wght": 350, "wdth": 87.5}
fn axis_values(json: &[u8]) -> Result<Vec<(String, f32)>, String> {
    let value: serde_json::Value = serde_json::from_slice(json).map_err(|e| format!("the axes: {e}"))?;
    let Some(object) = value.as_object() else { return Err("the axes: an object, as {\"wght\": 350}".into()) };
    object
        .iter()
        .map(|(tag, v)| match v.as_f64() {
            Some(v) => Ok((tag.clone(), v as f32)),
            None => Err(format!("The value of the axis {tag} is not a number.")),
        })
        .collect()
}

/// The images and fonts given for the next document let go, when it is not
/// written after all
#[unsafe(no_mangle)]
pub extern "C" fn doc_clear() {
    DOC_IMAGES.with(|m| m.borrow_mut().clear());
    DOC_FONTS.with(|m| m.borrow_mut().clear());
    DOC_FILES.with(|m| m.borrow_mut().clear());
    DOC_PREPARED.with(|m| m.borrow_mut().clear());
}

/// The PDF of a document of PDFjet's JSON, with the images and fonts given
/// for it, which are let go: 0, and the PDF in the result, or 1, and the
/// words of its refusal. The bundled faces first, then those of add_font
///
/// # Safety
///
/// Each pointer and its length are bytes of this module's memory, as JavaScript
/// writes them there after `alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn write_document(
    json: *const u8,
    json_len: usize,
    date: *const u8,
    date_len: usize,
    uuid: *const u8,
    uuid_len: usize,
) -> i32 {
    let data = unsafe { bytes(json, json_len) };
    let create_date = String::from_utf8_lossy(unsafe { bytes(date, date_len) }).into_owned();
    let uuid = String::from_utf8_lossy(unsafe { bytes(uuid, uuid_len) }).into_owned();
    let images = DOC_IMAGES.with(|m| std::mem::take(&mut *m.borrow_mut()));
    let user_fonts = DOC_FONTS.with(|m| std::mem::take(&mut *m.borrow_mut()));
    let files = DOC_FILES.with(|m| std::mem::take(&mut *m.borrow_mut()));
    crate::image::set_prepared_images(DOC_PREPARED.with(|m| std::mem::take(&mut *m.borrow_mut())));
    let result = FONTS.with(|fonts| {
        let fonts = fonts.borrow();
        let loader = |name: &str| -> Result<Arc<[u8]>, String> {
            if let Some(b) = crate::builtin_faces::bundled_face(name) {
                return Ok(b);
            }
            fonts.get(name).cloned().ok_or_else(|| format!("the font {name} is not in the module"))
        };
        let low_memory_images = LOW_MEMORY.with(|l| l.get());
        let options =
            PdfOptions { create_date: Some(create_date), uuid: Some(uuid), low_memory_images, ..PdfOptions::default() };
        write_json_with(data, &images, &files, &loader, &user_fonts, options, EXTENSION.get().copied())
    });
    let (code, pieces) = match result {
        Ok(pdf) => (0, pdf),
        Err(e) => (1, vec![e.into_bytes()]),
    };
    RESULT.with(|r| *r.borrow_mut() = pieces);
    crate::image::set_prepared_images(HashMap::new());
    // The document's own fonts let go first, then what only the caches hold
    drop(user_fonts);
    release_unused_fonts();
    code
}

/// The pieces of the result, the PDF or the words of its refusal: their
/// number, and each one's bytes; JavaScript copies them out in order
#[unsafe(no_mangle)]
pub extern "C" fn result_pieces() -> usize {
    RESULT.with(|r| r.borrow().len())
}

#[unsafe(no_mangle)]
pub extern "C" fn result_ptr(i: usize) -> *const u8 {
    RESULT.with(|r| r.borrow()[i].as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn result_len(i: usize) -> usize {
    RESULT.with(|r| r.borrow()[i].len())
}

/// The result let go, once JavaScript has it
#[unsafe(no_mangle)]
pub extern "C" fn result_free() {
    RESULT.with(|r| r.borrow_mut().clear());
}

// @pdfjet/core/draw: PDFs drawn a call at a time (draw_api), by the number
// this module gave each, until completed or let go
thread_local! {
    static DRAWS: RefCell<HashMap<u32, crate::draw_api::Session>> = RefCell::new(HashMap::new());
    static NEXT_DRAW: std::cell::Cell<u32> = const { std::cell::Cell::new(1) };
}

/// The answer of a call of draw_api in the result: 0 and its JSON, or 1
/// and the words of its refusal
fn answer(result: Result<serde_json::Value, String>) -> i32 {
    let (code, bytes) = match result {
        Ok(v) => (0, v.to_string().into_bytes()),
        Err(e) => (1, e.into_bytes()),
    };
    RESULT.with(|r| *r.borrow_mut() = vec![bytes]);
    code
}

fn with_draw(n: u32, call: impl FnOnce(&mut crate::draw_api::Session) -> Result<serde_json::Value, String>) -> i32 {
    answer(DRAWS.with(|d| match d.borrow_mut().get_mut(&n) {
        Some(session) => call(session),
        None => Err("this PDF was completed or let go".into()),
    }))
}

/// A PDF to draw, of the options' JSON (draw_api::Session::new), with the
/// moment and the document ID: 0, and its number in the result as JSON, or
/// 1, and the words of its refusal
///
/// # Safety
///
/// Each pointer and its length are bytes of this module's memory, as JavaScript
/// writes them there after `alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn draw_new(
    json: *const u8,
    json_len: usize,
    date: *const u8,
    date_len: usize,
    uuid: *const u8,
    uuid_len: usize,
) -> i32 {
    let options = serde_json::from_slice(unsafe { bytes(json, json_len) }).map_err(|e| e.to_string());
    let date = String::from_utf8_lossy(unsafe { bytes(date, date_len) }).into_owned();
    let uuid = String::from_utf8_lossy(unsafe { bytes(uuid, uuid_len) }).into_owned();
    answer(options.and_then(|options| {
        let session =
            crate::draw_api::Session::new(&options, crate::builtin_faces::bundled_face, Some(date), Some(uuid))?;
        let n = NEXT_DRAW.with(|c| {
            let n = c.get();
            c.set(n.wrapping_add(1).max(1));
            n
        });
        DRAWS.with(|d| d.borrow_mut().insert(n, session));
        Ok(serde_json::json!({"pdf": n}))
    }))
}

/// One call of the PDF's drawing, its JSON (draw_api::Session::call)
///
/// # Safety
///
/// The pointer and its length are bytes of this module's memory, as JavaScript
/// writes them there after `alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn draw_call(n: u32, json: *const u8, json_len: usize) -> i32 {
    let op = serde_json::from_slice::<serde_json::Value>(unsafe { bytes(json, json_len) });
    match op {
        Ok(op) => with_draw(n, |s| s.call(&op)),
        Err(e) => answer(Err(e.to_string())),
    }
}

/// A font of the PDF, its bytes in the room of alloc(len), which the module
/// keeps: {"font": its number}
///
/// # Safety
///
/// The pointer and its length are bytes of this module's memory, as JavaScript
/// writes them there after `alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn draw_add_font(n: u32, data: *mut u8, data_len: usize) -> i32 {
    let bytes: Arc<[u8]> = Arc::from(unsafe { taken(data, data_len) });
    with_draw(n, |s| Ok(serde_json::json!({"font": s.add_font(bytes)?})))
}

/// A font prepared once (kept_font) as a font of the PDF: {"font": its
/// number}, the same font each time it is given
#[unsafe(no_mangle)]
pub extern "C" fn draw_use_font(n: u32, kept: u32) -> i32 {
    let bytes = KEPT.with(|k| match k.borrow().get(&kept) {
        Some(Kept::Font(b)) => Some(b.clone()),
        _ => None,
    });
    with_draw(n, |s| Ok(serde_json::json!({"font": s.add_font(bytes.ok_or("a prepared font was let go")?)?})))
}

/// An image of the PDF, a PNG, a JPEG, a BMP or a WebP: {"image", "width", "height"}
///
/// # Safety
///
/// The pointer and its length are bytes of this module's memory, as JavaScript
/// writes them there after `alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn draw_add_image(n: u32, data: *const u8, data_len: usize) -> i32 {
    let data = unsafe { bytes(data, data_len) };
    with_draw(n, |s| s.add_image(data))
}

/// An SVG of the PDF, read with its text: {"svg", "width", "height"}
///
/// # Safety
///
/// The pointer and its length are bytes of this module's memory, as JavaScript
/// writes them there after `alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn draw_add_svg(n: u32, data: *const u8, data_len: usize) -> i32 {
    let data = unsafe { bytes(data, data_len) };
    with_draw(n, |s| s.add_svg(data))
}

/// A PDF read, whose pages a PDF made with PDF.edit() takes: {"doc",
/// "pages"}
///
/// # Safety
///
/// The pointer and its length are bytes of this module's memory, as JavaScript
/// writes them there after `alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn draw_read(n: u32, data: *const u8, data_len: usize) -> i32 {
    let data = unsafe { bytes(data, data_len) }.to_vec();
    with_draw(n, |s| s.read(data, ""))
}

/// The PDF completed and let go: 0 and its bytes in the result, or 1 and
/// the words of its refusal
#[unsafe(no_mangle)]
pub extern "C" fn draw_complete(n: u32) -> i32 {
    let (code, pieces) = match DRAWS.with(|d| d.borrow_mut().remove(&n)) {
        Some(session) => match session.complete() {
            Ok(pieces) => (0, pieces),
            Err(e) => (1, vec![e.into_bytes()]),
        },
        None => (1, vec![b"this PDF was completed or let go".to_vec()]),
    };
    RESULT.with(|r| *r.borrow_mut() = pieces);
    release_unused_fonts();
    code
}

/// The PDF let go, not completed
#[unsafe(no_mangle)]
pub extern "C" fn draw_free(n: u32) {
    DRAWS.with(|d| d.borrow_mut().remove(&n));
    release_unused_fonts();
}
