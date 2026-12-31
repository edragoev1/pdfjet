//! A PDF read into its objects: the same objects for the same PDF, token
//! for token and byte for byte, and a broken PDF refused in the words the
//! reader has always given. The objects are found
//! through the last startxref, its cross-reference tables and streams and
//! the sections their /Prev chains lead to; when those are missing or
//! wrong, by scanning the PDF for "n g obj". The objects of the object
//! streams are read out of them, a /Length that is an object of its own
//! found even in an object stream, and the objects are returned by number,
//! an empty one at each number the PDF does not have.
//!
//! A PDF of a few bytes can say it holds gigabytes: what its streams decode
//! to together, how many objects its object streams make and how much of
//! it is read are limited, each in its own words.
//!
//! An encrypted PDF, whose trailer has an /Encrypt, is decrypted
//! (decryptor.rs), with the feature "encryption": with the
//! password read_pdf_with_password is given, or none. Without the feature
//! it is refused; PDF/A forbids encryption, so a Factur-X invoice never is.
//! Not done here: what is done with the objects after (importing, stamping
//! and merging pages).

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::pdf_obj::{
    DecodeBudget, MAX_DECODED_TOTAL, Objects, PdfObj, ReadError, contains, endobj_after, endstream_after, endstream_of,
    index_of, index_of_bytes, is, is_integer, is_object_reference, is_object_start, starts_with_at, to_integer,
    white_space,
};

#[cfg(feature = "encryption")]
use crate::decryptor::{Decryptor, get_decryptor};
use crate::pdf_obj::StreamDecrypt;

// The objects of each object stream, by their numbers
type Refs = HashMap<i64, Vec<Vec<u8>>>;

/// What decrypts a PDF when the feature "encryption" is not built in: none,
/// an encrypted PDF refused
#[cfg(not(feature = "encryption"))]
struct Decryptor {
    obj_number: i64,
}

#[cfg(not(feature = "encryption"))]
impl Decryptor {
    fn decrypt_strings(&self, _: &mut PdfObj) {}
    fn skips_stream(&self, _: &PdfObj, _: bool) -> bool {
        true
    }
}

#[cfg(not(feature = "encryption"))]
impl StreamDecrypt for Decryptor {
    fn decrypt_stream(&self, _: &PdfObj, stream: &[u8]) -> Vec<u8> {
        stream.to_vec()
    }
}

#[cfg(not(feature = "encryption"))]
fn get_decryptor(trailer: &[Vec<u8>], _: &[PdfObj], _: &str) -> Result<Option<Decryptor>, String> {
    match index_of(trailer, "/Encrypt") {
        Some(i) if i + 1 < trailer.len() => Err(ENCRYPTED.to_string()),
        _ => Ok(None),
    }
}

/// Objects found by a function, as the deferred streams look them up
struct ByFn<'a>(&'a dyn Fn(i64) -> Option<&'a PdfObj>);

impl Objects for ByFn<'_> {
    fn dict_of(&self, number: i64) -> Option<&[Vec<u8>]> {
        (self.0)(number).map(|o| o.dict())
    }
}

/// The words of an encrypted PDF
pub const ENCRYPTED: &str = "The PDF is encrypted, and PDFjet for Rust does not read encrypted PDFs yet.";

/// The highest object number read in a file of any size
const MIN_OBJ_NUMBER_LIMIT: i64 = 262144;
/// How many times its length the reader may read of a PDF
const READ_PER_BYTE: i64 = 8;
/// The bytes of a PDF for each object of its object streams that takes
/// nothing of the budget
const BYTES_PER_FREE_OBJECT: i64 = 8;
/// The fewest bytes an object takes, "1 0 obj endobj" less its spaces
const MIN_OBJECT_BYTES: usize = 12;
/// What an object read takes of the budget of decoded bytes
const OBJECT_COST: i64 = 256;

impl DecodeBudget {
    fn new(size: usize) -> DecodeBudget {
        let size = size as i64;
        DecodeBudget {
            left: Rc::new(Cell::new(MAX_DECODED_TOTAL)),
            read_left: READ_PER_BYTE * size,
            free_objects: size / BYTES_PER_FREE_OBJECT,
        }
    }
}

/// The objects of the PDF in buf, by number: the object numbered n is at
/// n - 1. An encrypted PDF is refused. The objects keep a copy of the PDF,
/// shared by their streams; read_pdf_owned keeps the PDF itself.
pub fn read_pdf(buf: &[u8]) -> Result<Vec<PdfObj>, String> {
    read_pdf_owned(buf.to_vec())
}

/// read_pdf of a PDF that the objects keep, not a copy of it
pub fn read_pdf_owned(pdf: Vec<u8>) -> Result<Vec<PdfObj>, String> {
    read(&Rc::new(pdf), "").map_err(|e| e.to_string())
}

/// read_pdf of an encrypted PDF, decrypted with the password, its user or
/// its owner password. "The PDF needs a password."
/// or "The password of the PDF is not correct." when it does not open.
#[cfg(feature = "encryption")]
pub fn read_pdf_with_password(buf: &[u8], password: &str) -> Result<Vec<PdfObj>, String> {
    read(&Rc::new(buf.to_vec()), password).map_err(|e| e.to_string())
}

/// The objects of the PDF read so far by number, the newest of each
struct Numbered<'a> {
    objects: &'a [PdfObj],
    numbered: &'a HashMap<i64, usize>,
}

impl Objects for Numbered<'_> {
    fn dict_of(&self, number: i64) -> Option<&[Vec<u8>]> {
        self.numbered.get(&number).map(|&i| self.objects[i].dict.as_slice())
    }
}

/// An object of the list that the objects come from: one of the PDF's
/// own, by its index, or one of an object stream
enum Slot {
    Read(usize),
    Stream(PdfObj),
}

/// A PDF read for editing (editor.rs): its objects, as read_pdf returns
/// them, and the numbers of the catalog and the information dictionary
/// that its trailer names, 0 for none
pub(crate) struct ReadDocument {
    pub(crate) objects: Vec<PdfObj>,
    pub(crate) root: i64,
    pub(crate) info: i64,
}

/// read_pdf of a PDF to edit, the password of an encrypted one given ("" for
/// none: an encrypted PDF needs the feature "encryption")
pub(crate) fn read_document(buf: Vec<u8>, password: &str) -> Result<ReadDocument, String> {
    read_with_trailer(&Rc::new(buf), password)
        .map(|(objects, root, info)| ReadDocument { objects, root, info })
        .map_err(|e| e.to_string())
}

/// The number of the object that the entry of the trailer names, or 0
fn trailer_entry(trailer: &Option<Vec<Vec<u8>>>, key: &str) -> i64 {
    let Some(trailer) = trailer else { return 0 };
    let Some(open) = trailer.iter().position(|t| is(t, "<<")) else { return 0 };
    let tokens = &trailer[open..];
    match crate::pdf_obj::dict_entry_index(tokens, key) {
        Some(i) if is_object_reference(tokens, i + 1) => to_integer(&tokens[i + 1]),
        _ => 0,
    }
}

fn read(pdf: &Rc<Vec<u8>>, password: &str) -> Result<Vec<PdfObj>, ReadError> {
    read_with_trailer(pdf, password).map(|(objects, _, _)| objects)
}

fn read_with_trailer(pdf: &Rc<Vec<u8>>, password: &str) -> Result<(Vec<PdfObj>, i64, i64), ReadError> {
    let buf: &[u8] = pdf;
    let mut objects1: Vec<PdfObj> = Vec::new();
    let mut budget = DecodeBudget::new(buf.len()); // For all the streams of this PDF together
    let mut visited = HashSet::new();
    let trailer = match get_objects(pdf, get_start_xref(buf), &mut objects1, &mut visited, &mut budget) {
        Ok(trailer) => trailer,
        Err(ReadError::DecodedTotal) => return Err(ReadError::DecodedTotal), // Not a reason to scan
        Err(_) => None, // A cross-reference stream that cannot be decoded
    };
    let trailer = if trailer.is_none() || objects1.is_empty() {
        // The cross-reference table is missing or wrong, like in a PDF
        // that was changed without updating it
        objects1.clear();
        get_objects_by_scanning(buf, &mut objects1, &mut budget)
    } else {
        trailer
    };
    let (root, info) = (trailer_entry(&trailer, "/Root"), trailer_entry(&trailer, "/Info"));
    let dec: Option<Decryptor> = match &trailer {
        Some(trailer) => get_decryptor(trailer, &objects1, password).map_err(ReadError::Message)?,
        None => None,
    };

    // The object of each number, for a /Length that is an object of its
    // own: the newest version of an object that was updated comes last
    let mut numbered: HashMap<i64, usize> = HashMap::with_capacity(objects1.len());
    for (i, obj) in objects1.iter().enumerate() {
        numbered.insert(obj.number, i);
    }

    let mut objects2: Vec<Slot> = Vec::new();
    // The streams whose /Length is an object in an object stream, read when
    // the object streams have been
    let mut deferred: Vec<usize> = Vec::new();
    for idx in 0..objects1.len() {
        let obj_type = objects1[idx].get_value("/Type");
        if obj_type == b"/XRef" {
            continue; // Skip the cross-reference streams
        }
        if let Some(d) = &dec {
            if objects1[idx].number == d.obj_number {
                continue; // Skip the encryption dictionary
            }
            d.decrypt_strings(&mut objects1[idx]);
        }
        if contains(&objects1[idx].dict, "stream") {
            let number = objects1[idx].length_reference();
            if number > 0 && !numbered.contains_key(&number) && obj_type != b"/ObjStm" {
                deferred.push(idx);
            } else {
                let length = objects1[idx].get_length(&|n| numbered.get(&n).map(|&i| &objects1[i]))?;
                let decrypt = dec.as_ref().filter(|d| {
                    let lookup = Numbered { objects: &objects1, numbered: &numbered };
                    !d.skips_stream(&objects1[idx], objects1[idx].has_identity_crypt(&lookup))
                });
                if objects1[idx].set_stream(pdf, length, &mut budget, decrypt.map(|d| d as &dyn StreamDecrypt))? {
                    let lookup = Numbered { objects: &objects1, numbered: &numbered };
                    let data = objects1[idx].decode_stream(&lookup)?;
                    objects1[idx].set_data(data);
                }
            }
        }

        if obj_type == b"/ObjStm" {
            let obj = &objects1[idx];
            let first = object_stream_number(&obj.get_value("/First"))?;
            let data: &[u8] = obj.get_data().unwrap_or(&[]);
            // Its objects are read in no more than its length in all
            let mut stream_budget =
                DecodeBudget { left: Rc::new(Cell::new(0)), read_left: data.len() as i64, free_objects: 0 };
            // No more objects than its /N says, and each taken from the
            // PDF's budget as the memory it takes
            let mut pairs = budget.free_objects + budget.left.get() / OBJECT_COST + 1; // One more fails
            if let Ok(count) = object_stream_number(&obj.get_value("/N")) {
                pairs = pairs.min(count);
            }
            let header = object_stream_header(&data[..(first as usize).min(data.len())], 2 * pairs);
            let mut i = 0;
            while i + 1 < header.len() {
                if budget.free_objects > 0 {
                    budget.free_objects -= 1;
                } else {
                    budget.left.set(budget.left.get() - OBJECT_COST);
                    if budget.left.get() < 0 {
                        return Err(ReadError::DecodedTotal);
                    }
                }
                let num = &header[i];
                let number = object_stream_number(num)?;
                let off = object_stream_number(&header[i + 1])?;
                let mut end = data.len() as i64;
                if i + 4 <= header.len() {
                    let tmp = object_stream_number(&header[i + 3])?;
                    end = (first + tmp).min(data.len() as i64);
                }
                let mut o3 = read_object(data, first + off, end, &mut stream_budget);
                o3.number = number;
                o3.dict.splice(0..0, [num.clone(), b"0".to_vec(), b"obj".to_vec()]);
                objects2.push(Slot::Stream(o3));
                i += 2;
            }
        } else {
            objects2.push(Slot::Read(idx));
        }
    }

    if !deferred.is_empty() {
        // The objects of the object streams, whose numbers no object of the
        // PDF's own has: the newest one of a number comes last and wins
        let mut in_streams: HashMap<i64, usize> = HashMap::new();
        for (k, slot) in objects2.iter().enumerate() {
            if let Slot::Stream(obj) = slot
                && !numbered.contains_key(&obj.number)
            {
                in_streams.insert(obj.number, k);
            }
        }
        for idx in deferred {
            let length = {
                let lookup = |n: i64| -> Option<&PdfObj> {
                    if let Some(&i) = numbered.get(&n) {
                        return Some(&objects1[i]);
                    }
                    match in_streams.get(&n).map(|&k| &objects2[k]) {
                        Some(Slot::Stream(obj)) => Some(obj),
                        _ => None,
                    }
                };
                let length = objects1[idx].get_length(&lookup)?;
                let skip = dec
                    .as_ref()
                    .is_none_or(|d| d.skips_stream(&objects1[idx], objects1[idx].has_identity_crypt(&ByFn(&lookup))));
                (length, skip)
            };
            let (length, skip) = length;
            let decrypt = if skip { None } else { dec.as_ref().map(|d| d as &dyn StreamDecrypt) };
            // Neither a cross-reference stream nor an object stream: its
            // data is decoded when it is asked for
            objects1[idx].set_stream(pdf, length, &mut budget, decrypt)?;
        }
    }

    let mut read: Vec<Option<PdfObj>> = objects1.into_iter().map(Some).collect();
    let objects: Vec<PdfObj> = objects2
        .into_iter()
        .map(|slot| match slot {
            Slot::Read(i) => read[i].take().unwrap(),
            Slot::Stream(obj) => obj,
        })
        .collect();
    let mut sorted = get_sorted_objects(objects, buf.len(), &mut budget)?;

    // The objects that the filters of a stream decoded later name: those of
    // the PDF as it is returned
    let refs: Vec<(usize, Refs)> = {
        let all = Sorted(&sorted);
        sorted.iter().enumerate().filter(|(_, obj)| obj.undecoded()).map(|(i, obj)| (i, obj.refs_of(&all))).collect()
    };
    for (i, r) in refs {
        if let Some(stream) = &mut sorted[i].stream {
            stream.refs = r;
        }
    }
    Ok((sorted, root, info))
}

/// The objects as they are returned, the object numbered n at n - 1
struct Sorted<'a>(&'a [PdfObj]);

impl Objects for Sorted<'_> {
    fn dict_of(&self, number: i64) -> Option<&[Vec<u8>]> {
        if number < 1 || number as usize > self.0.len() {
            return None;
        }
        Some(&self.0[number as usize - 1].dict)
    }
}

/// The objects by their number, with an empty object at the number of
/// every one the PDF does not have. A number up to MIN_OBJ_NUMBER_LIMIT is
/// read in any file, and a larger one in a file that has as many bytes; the
/// empty objects past it are taken from the budget, before any is made.
fn get_sorted_objects(objects: Vec<PdfObj>, size: usize, budget: &mut DecodeBudget) -> Result<Vec<PdfObj>, ReadError> {
    let max_obj_number = objects.iter().map(|o| o.number).fold(0, i64::max);
    if max_obj_number > (size as i64).max(MIN_OBJ_NUMBER_LIMIT) {
        return Err(ReadError::Message(format!(
            "The PDF of {size} bytes cannot hold an object numbered {max_obj_number}."
        )));
    }
    // The numbers the PDF has, counted before the empty objects are made
    let mut numbers: Vec<i64> = objects.iter().map(|o| o.number).filter(|&n| n > 0).collect();
    numbers.sort_unstable();
    numbers.dedup();
    let empty = max_obj_number - numbers.len() as i64 - MIN_OBJ_NUMBER_LIMIT;
    drop(numbers);
    if empty > 0 {
        let free = empty.min(budget.free_objects);
        budget.free_objects -= free;
        if empty - free > budget.left.get() / OBJECT_COST {
            return Err(ReadError::Message(format!(
                "The PDF of {size} bytes cannot hold an object numbered {max_obj_number}."
            )));
        }
        budget.left.set(budget.left.get() - (empty - free) * OBJECT_COST);
    }
    let mut sorted: Vec<PdfObj> = (1..=max_obj_number).map(|number| PdfObj { number, ..PdfObj::new() }).collect();
    for obj in objects {
        if obj.number > 0 {
            let i = obj.number as usize - 1;
            sorted[i] = obj;
        }
    }
    Ok(sorted)
}

/// The number in the header of an object stream: digits, and no more than
/// the largest int of 32 bits
fn object_stream_number(token: &[u8]) -> Result<i64, ReadError> {
    let number = to_integer(token);
    if number < 0 {
        return Err(ReadError::Message(format!(
            "The object stream of the PDF is malformed: {} is not a number.",
            crate::strings::quote_bytes(token)
        )));
    }
    Ok(number)
}

/// The numbers of the header of an object stream, split at white space, no
/// more than count of them; a token of more than 20 bytes cut there, with
/// "..." after
fn object_stream_header(data: &[u8], count: i64) -> Vec<Vec<u8>> {
    let mut header = Vec::with_capacity(count.clamp(0, 1024) as usize);
    let mut i = 0;
    while i < data.len() && (header.len() as i64) < count {
        while i < data.len() && white_space(data[i]) {
            i += 1;
        }
        let start = i;
        while i < data.len() && !white_space(data[i]) {
            i += 1;
        }
        if i - start > 20 {
            let mut token = data[start..start + 20].to_vec();
            token.extend_from_slice(b"...");
            header.push(token);
        } else if i > start {
            header.push(data[start..i].to_vec());
        }
    }
    header
}

/// A token trimmed: the bytes up to the space removed at both ends
fn trim_token(token: &[u8]) -> &[u8] {
    let mut start = 0;
    let mut end = token.len();
    while start < end && token[start] <= b' ' {
        start += 1;
    }
    while end > start && token[end - 1] <= b' ' {
        end -= 1;
    }
    &token[start..end]
}

/// Ends the token: true at endobj, stream and startxref, which end the
/// object. The stream starts after the end of line of its keyword.
fn process(obj: &mut PdfObj, token: &mut Vec<u8>, buf: &[u8], off: usize) -> bool {
    let text = trim_token(token).to_vec();
    token.clear();
    if !text.is_empty() {
        obj.dict.push(text.clone());
    }
    if text == b"endobj" {
        true
    } else if text == b"stream" {
        obj.stream_offset = off as i64;
        if off > 0 && buf[off - 1] == b'\r' && off < buf.len() && buf[off] == b'\n' {
            obj.stream_offset += 1;
        }
        true
    } else {
        text == b"startxref"
    }
}

/// The object at the offset, its tokens split at white space and
/// delimiters, which ends at length at the latest
fn get_object(buf: &[u8], mut off: usize, length: usize) -> PdfObj {
    let mut obj = PdfObj::new();
    obj.end = length as i64;
    let mut token: Vec<u8> = Vec::new();
    let mut p = 0; // The nesting level of the parentheses of a literal string
    let mut done = false;
    while !done && off < length {
        let b2 = buf[off];
        off += 1;
        if p > 0 {
            // A literal string is one token, with its white space and
            // delimiters; a backslash escapes the character after it
            token.push(b2);
            if b2 == b'\\' {
                if off < length {
                    token.push(buf[off]);
                    off += 1;
                }
            } else if b2 == b'(' {
                p += 1;
            } else if b2 == b')' {
                p -= 1;
                if p == 0 {
                    done = process(&mut obj, &mut token, buf, off);
                }
            }
        } else if b2 == b'(' {
            done = process(&mut obj, &mut token, buf, off);
            if !done {
                token.push(b2);
                p = 1;
            }
        } else if white_space(b2) {
            done = process(&mut obj, &mut token, buf, off);
        } else if b2 == b'/' {
            done = process(&mut obj, &mut token, buf, off);
            if !done {
                token.push(b2);
            }
        } else if b2 == b'<' || b2 == b'>' {
            done = process(&mut obj, &mut token, buf, off);
            if !done {
                if off < length && buf[off] == b2 {
                    obj.dict.push(if b2 == b'<' { b"<<".to_vec() } else { b">>".to_vec() });
                    off += 1;
                } else if b2 == b'<' {
                    // A hexadecimal string is one token, without its white space
                    token.push(b2);
                    while off < length && buf[off] != b'>' {
                        if !white_space(buf[off]) {
                            token.push(buf[off]);
                        }
                        off += 1;
                    }
                    token.push(b'>');
                    off += 1;
                    done = process(&mut obj, &mut token, buf, off);
                } else {
                    obj.dict.push(b">".to_vec());
                }
            }
        } else if b2 == b'%' {
            // A comment ends at the end of the line
            done = process(&mut obj, &mut token, buf, off);
            while !done && off < length && buf[off] != b'\n' && buf[off] != b'\r' {
                off += 1;
            }
        } else if matches!(b2, b'[' | b']' | b'{' | b'}') {
            done = process(&mut obj, &mut token, buf, off);
            if !done {
                obj.dict.push(vec![b2]);
            }
        } else {
            token.push(b2);
        }
    }
    if !done {
        process(&mut obj, &mut token, buf, off); // The last token, at the end of the data
    }
    obj.read = off;
    obj
}

/// The object at the offset, which has no tokens when it is outside of the
/// PDF
fn get_object_at(buf: &[u8], off: i64) -> PdfObj {
    if off < 0 || off as usize >= buf.len() {
        return PdfObj::new();
    }
    get_object(buf, off as usize, buf.len())
}

/// The object at the offset that a cross-reference section or an object
/// stream names, or the section itself, which ends at end at the latest,
/// its bytes taken from the budget: one that what is left of the budget
/// does not reach the end of has no tokens
fn read_object(buf: &[u8], off: i64, end: i64, budget: &mut DecodeBudget) -> PdfObj {
    if off < 0 || off as usize >= buf.len() {
        return PdfObj::new();
    }
    let end = end.min(buf.len() as i64);
    let limit = end.min(off + budget.read_left.max(0));
    let obj = get_object(buf, off as usize, limit.max(0) as usize);
    budget.read_left -= obj.read as i64 - off;
    if limit < end && obj.read as i64 >= limit {
        return PdfObj::new();
    }
    obj
}

/// Whether the tokens start with "number generation obj", the number above
/// 0, and the number given unless that is -1
fn is_object(obj: &PdfObj, number: i64) -> bool {
    let dict = &obj.dict;
    if dict.len() < 3 || !is(&dict[2], "obj") || !is_integer(&dict[1]) {
        return false;
    }
    let n = to_integer(&dict[0]);
    n > 0 && (number == -1 || n == number)
}

/// Adds the objects of the cross-reference section at the offset to the
/// list, after those of the sections before it, and returns the tokens of
/// its trailer: the cross-reference stream's when there is no table. None
/// when an offset in it is not that of its object, or a /Prev leads back.
/// The sections of the /Prev chain are read first, newest to oldest, up to
/// 1001 of them, and their objects added oldest first.
fn get_objects(
    pdf: &Rc<Vec<u8>>,
    offset: i64,
    objects: &mut Vec<PdfObj>,
    visited: &mut HashSet<i64>,
    budget: &mut DecodeBudget,
) -> Result<Option<Vec<Vec<u8>>>, ReadError> {
    let buf: &[u8] = pdf;
    let mut chain: Vec<(PdfObj, bool)> = Vec::new();
    let mut offset = offset;
    loop {
        if !visited.insert(offset) {
            return Ok(None);
        }
        let xref = read_object(buf, offset, buf.len() as i64, budget);
        let table = !xref.dict.is_empty() && is(&xref.dict[0], "xref");
        if chain.len() > 1000 || (!table && !is_object(&xref, -1)) {
            return Ok(None);
        }
        let prev = xref.get_value("/Prev");
        chain.push((xref, table));
        if prev.is_empty() {
            break;
        }
        offset = to_integer(&prev);
    }
    while let Some((mut xref, table)) = chain.pop() {
        if table {
            // The objects in the table replace those in the /XRefStm stream
            let xref_stm = xref.get_value("/XRefStm");
            if !xref_stm.is_empty() {
                let mut stm = read_object(buf, to_integer(&xref_stm), buf.len() as i64, budget);
                if !get_stream_objects(pdf, &mut stm, objects, budget)? {
                    return Ok(None);
                }
            }
            if !get_table_objects(buf, &xref, objects, budget) {
                return Ok(None);
            }
        } else if !get_stream_objects(pdf, &mut xref, objects, budget)? {
            return Ok(None);
        }
        if chain.is_empty() {
            return Ok(Some(xref.dict));
        }
    }
    Ok(None)
}

/// The number and the offset of an object that a section lists
struct XrefEntry {
    number: i64,
    offset: i64,
}

/// Adds the objects of the entries, each ending where the next one of the
/// section starts at the latest; false when an offset is not that of its
/// object
fn get_entry_objects(buf: &[u8], entries: &[XrefEntry], objects: &mut Vec<PdfObj>, budget: &mut DecodeBudget) -> bool {
    let mut offsets: Vec<i64> = entries.iter().map(|e| e.offset).collect();
    offsets.sort_unstable();
    for entry in entries {
        let mut end = buf.len() as i64;
        let j = offsets.partition_point(|&o| o < entry.offset + 1);
        if j < offsets.len() {
            end = offsets[j].min(buf.len() as i64);
        }
        let mut obj = read_object(buf, entry.offset, end, budget);
        if !is_object(&obj, entry.number) {
            return false;
        }
        obj.number = entry.number;
        objects.push(obj);
    }
    true
}

/// Adds the objects in use of a cross-reference table; false when an
/// offset is not that of its object
fn get_table_objects(buf: &[u8], xref: &PdfObj, objects: &mut Vec<PdfObj>, budget: &mut DecodeBudget) -> bool {
    let mut entries = Vec::new();
    let dict = &xref.dict;
    let mut i = 1;
    // Each subsection starts with its first object number and the number
    // of entries
    while i + 1 < dict.len() && is_integer(&dict[i]) {
        let mut number = to_integer(&dict[i]);
        let count = to_integer(&dict[i + 1]);
        i += 2;
        let mut j = 0;
        while j < count {
            if i + 2 >= dict.len() {
                return false;
            }
            // Object 0 heads the list of free objects, and one marked in
            // use is skipped, as MuPDF skips it
            if is(&dict[i + 2], "n") && number != 0 {
                entries.push(XrefEntry { number, offset: to_integer(&dict[i]) });
            }
            j += 1;
            number += 1;
            i += 3;
        }
    }
    i < dict.len() && is(&dict[i], "trailer") && get_entry_objects(buf, &entries, objects, budget)
}

/// The bytes as a big-endian integer
fn to_int(buf: &[u8], off: usize, length: usize) -> i64 {
    let mut i: i64 = 0;
    for j in 0..length {
        i |= buf[off + j] as i64;
        if j + 1 < length {
            i <<= 8;
        }
    }
    i
}

/// Adds the objects of a cross-reference stream that are not in object
/// streams; false when an offset is not that of its object
fn get_stream_objects(
    pdf: &Rc<Vec<u8>>,
    xref: &mut PdfObj,
    objects: &mut Vec<PdfObj>,
    budget: &mut DecodeBudget,
) -> Result<bool, ReadError> {
    let buf: &[u8] = pdf;
    if !is_object(xref, -1) || xref.get_value("/Type") != b"/XRef" || !contains(&xref.dict, "stream") {
        return Ok(false);
    }
    let dict = &xref.dict;
    let Some(w) = index_of(dict, "/W") else { return Ok(false) };
    if w + 4 >= dict.len() {
        return Ok(false);
    }
    let n1 = to_integer(&dict[w + 2]);
    let n2 = to_integer(&dict[w + 3]);
    let n3 = to_integer(&dict[w + 4]);
    let length = to_integer(&xref.get_value("/Length"));
    if n1 < 0 || n2 < 0 || n3 < 0 || n1 + n2 + n3 == 0 || length < 0 || xref.stream_offset + length > buf.len() as i64 {
        return Ok(false);
    }
    // The first object number and the number of entries of each
    // subsection, [0 /Size] when there is no /Index
    let mut index: Vec<i64> = Vec::new();
    match index_of(dict, "/Index") {
        Some(k) if k + 1 < dict.len() && is(&dict[k + 1], "[") => {
            let mut k = k + 2;
            while k + 1 < dict.len() && is_integer(&dict[k]) {
                index.push(to_integer(&dict[k]));
                index.push(to_integer(&dict[k + 1]));
                k += 2;
            }
        }
        _ => {
            index.push(0);
            index.push(to_integer(&xref.get_value("/Size")));
        }
    }

    // The predictor undone, each entry is a row of the data
    xref.set_stream_and_data(pdf, length, budget, &())?;
    let data: &[u8] = xref.get_data().unwrap_or(&[]);
    // A row wider than the data is none: summed in 64 bits, as /W can be
    // three widths of 2^31 - 1 and usize 32 bits in WebAssembly
    if n1 + n2 + n3 > data.len() as i64 {
        return Ok(get_entry_objects(buf, &[], objects, budget));
    }
    let (n1, n2) = (n1 as usize, n2 as usize);
    let n = n1 + n2 + n3 as usize;
    let mut entries = Vec::new();
    // An object in use takes a few bytes of the PDF at the least: a stream
    // of more entries than that lists objects that are not there
    let max_entries = buf.len() / MIN_OBJECT_BYTES;
    let mut offset = 0usize;
    let mut s = 0;
    while s + 1 < index.len() {
        let mut number = index[s];
        let mut j = 0;
        while j < index[s + 1] && offset + n <= data.len() {
            let entry_type = if n1 > 0 { to_int(data, offset, n1) } else { 1 };
            if entry_type == 1 {
                let entry = XrefEntry { number, offset: to_int(data, offset + n1, n2) };
                if entry.offset < 0 || entry.offset >= buf.len() as i64 || entries.len() >= max_entries {
                    return Ok(false);
                }
                entries.push(entry);
            }
            number += 1;
            offset += n;
            j += 1;
        }
        s += 2;
    }
    Ok(get_entry_objects(buf, &entries, objects, budget))
}

/// Adds the objects of the PDF by looking for "n g obj" in it, for when the
/// cross-reference sections are missing or wrong, and returns the tokens of
/// the last trailer, or of the last cross-reference stream when there is no
/// trailer. An object ends where the next one starts at the latest, and a
/// stream is skipped, as its bytes can look like an object.
fn get_objects_by_scanning(buf: &[u8], objects: &mut Vec<PdfObj>, budget: &mut DecodeBudget) -> Option<Vec<Vec<u8>>> {
    let mut xref_stream: Option<usize> = None;
    let mut trailer_offset: i64 = -1;
    let mut next = 0usize; // The start of the object after the one at i
    let mut i = 0usize;
    while i < buf.len() {
        if is_object_start(buf, i) {
            if next <= i {
                next = next_object_start(buf, i + 1);
            }
            let mut obj = get_object(buf, i, next);
            if is_object(&obj, -1) {
                obj.number = to_integer(&obj.dict[0]);
                let has_stream = contains(&obj.dict, "stream");
                if obj.get_value("/Type") == b"/XRef" {
                    xref_stream = Some(objects.len());
                }
                if has_stream {
                    // To the endstream after its /Length, or else to the
                    // first one before the next object, or past the next
                    // object to the endstream and endobj that end it, as in
                    // an embedded PDF
                    i = next;
                    let length = to_integer(&obj.get_value("/Length"));
                    let end = endstream_after(buf, obj.stream_offset, length, budget);
                    if end != -1 {
                        i = end as usize;
                    } else {
                        let end = index_of_bytes(buf, "endstream", obj.stream_offset, next as i64);
                        if end != -1 {
                            i = end as usize;
                        } else {
                            let (end, after) = stream_past_next(buf, obj.stream_offset, budget);
                            if end != -1 {
                                obj.end = after;
                                i = end as usize;
                            }
                        }
                    }
                    objects.push(obj);
                    continue;
                }
                objects.push(obj);
            }
        } else if starts_with_at(buf, i as i64, "trailer") {
            trailer_offset = i as i64;
        }
        i += 1;
    }
    if trailer_offset != -1 {
        return Some(get_object_at(buf, trailer_offset).dict);
    }
    xref_stream.map(|k| objects[k].dict.clone())
}

/// The endstream that ends the stream at the offset past the next object
/// start, and the offset after the endobj that follows it; or -1 and -1
fn stream_past_next(buf: &[u8], offset: i64, budget: &mut DecodeBudget) -> (i64, i64) {
    let end = (buf.len() as i64).min(offset + budget.read_left.max(0));
    let found = endstream_of(buf, offset, end);
    if found == -1 {
        budget.read_left -= end - offset;
        return (-1, -1);
    }
    budget.read_left -= found - offset;
    let after = endobj_after(buf, found);
    if after == -1 {
        return (-1, -1);
    }
    (found, after)
}

/// The offset of the first "n g obj" from the offset on, or the length of
/// the PDF
fn next_object_start(buf: &[u8], off: usize) -> usize {
    (off..buf.len()).find(|&i| is_object_start(buf, i)).unwrap_or(buf.len())
}

/// The offset after the last startxref, or -1 when there is none
fn get_start_xref(buf: &[u8]) -> i64 {
    let mut i = buf.len() as i64 - 9;
    while i >= 0 {
        if starts_with_at(buf, i, "startxref") {
            let mut j = i as usize + 9;
            while j < buf.len() && white_space(buf[j]) {
                j += 1;
            }
            let mut offset: i64 = 0;
            let mut k = j;
            while k < buf.len() && buf[k].is_ascii_digit() && offset <= 2147483647 {
                offset = offset * 10 + (buf[k] - b'0') as i64;
                k += 1;
            }
            if k > j && offset <= 2147483647 {
                return offset;
            }
            return -1;
        }
        i -= 1;
    }
    -1
}
