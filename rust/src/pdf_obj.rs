//! An object of a PDF that was read: its
//! number, the tokens of its dictionary, as the reader (pdf_reader.rs)
//! split them, its stream and the data the stream decodes to. The tokens
//! are bytes, not strings: a literal string of a PDF need not be
//! UTF-8.
//!
//! The stream of a cross-reference stream or an object stream is decoded
//! when the PDF is read; any other is decoded when its data is first asked
//! for, so that reading a PDF of large images takes the memory of none of
//! them. The streams of one PDF share a budget of 256 MiB of decoded data
//! (64 MiB in WebAssembly, whose Worker has 128 MB in all): a stream past
//! what is left of it, or one that cannot be decoded, has no data, None.
//! A stream is not copied out of the PDF: each keeps the PDF,
//! shared, and where in it the stream is, and the data of a stream with no
//! filter it decodes is the stream itself.
//!
//! Not done here: what is done to an object of a page that is copied into
//! another PDF (its contents, resources, fonts and images, its page size),
//! and decryption, which the reader refuses.

use std::borrow::Cow;
use std::cell::{Cell, OnceCell};
use std::collections::HashMap;
use std::rc::Rc;

use crate::decompressor::{
    DecodeError, MAX_DECODED_LENGTH, apply_predictor, ascii_hex_decode, ascii85_decode, inflate_stream, lzw_decode,
    run_length_decode,
};

/// What all the streams of one PDF may decode to together, 256 MiB (64
/// MiB in WebAssembly)
#[cfg(not(fuzzing))]
pub const MAX_DECODED_TOTAL: i64 = MAX_DECODED_LENGTH;
/// 1 MiB while fuzzing (fuzz/), as the Go port's FuzzPDFRead has it: a few
/// KB of input reach it, so that the ways past it are found
#[cfg(fuzzing)]
pub const MAX_DECODED_TOTAL: i64 = 1 << 20;

/// Why a PDF cannot be read: its streams decode to more than
/// MAX_DECODED_TOTAL together, which the reader never takes as a reason to
/// look for its objects by scanning it, or the words of any other error
/// that stops the reading
#[derive(Debug, Clone)]
pub enum ReadError {
    DecodedTotal,
    Message(String),
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::DecodedTotal => {
                write!(f, "the streams of the PDF decode to more than {MAX_DECODED_TOTAL} bytes together")
            }
            ReadError::Message(message) => f.write_str(message),
        }
    }
}

pub(crate) fn error(message: &str) -> ReadError {
    ReadError::Message(message.to_string())
}

/// The objects of the PDF by number, as the reader finds the one that a
/// /Filter or a /DecodeParms names: its tokens
pub(crate) trait Objects {
    fn dict_of(&self, number: i64) -> Option<&[Vec<u8>]>;
}

/// No objects: those of a cross-reference stream, which is read first
impl Objects for () {
    fn dict_of(&self, _: i64) -> Option<&[Vec<u8>]> {
        None
    }
}

/// The tokens of the objects that a stream's filters name, kept in it for
/// when its data is asked for
impl Objects for HashMap<i64, Vec<Vec<u8>>> {
    fn dict_of(&self, number: i64) -> Option<&[Vec<u8>]> {
        self.get(&number).map(|v| v.as_slice())
    }
}

/// An object of a PDF that was read: small, as a PDF of few objects with a
/// large number has an empty one at each number below it
#[derive(Clone, Default)]
pub struct PdfObj {
    pub(crate) number: i64,
    /// Where the object ends at the latest
    pub(crate) end: i64,
    /// The offset up to which its tokens were read
    pub(crate) read: usize,
    pub(crate) dict: Vec<Vec<u8>>,
    pub(crate) stream_offset: i64,
    /// The stream and its data, which most objects have not
    pub(crate) stream: Option<Box<Stream>>,
}

/// What decrypts the stream of an object of an encrypted PDF as it is read
/// (decryptor.rs, of the feature "encryption")
pub(crate) trait StreamDecrypt {
    fn decrypt_stream(&self, obj: &PdfObj, stream: &[u8]) -> Vec<u8>;
}

/// The stream of an object: where it is in the PDF, and its data
#[derive(Clone)]
pub(crate) struct Stream {
    /// The PDF, shared by its streams
    pdf: Rc<Vec<u8>>,
    start: usize,
    length: usize,
    pub(crate) data: OnceCell<Option<Data>>,
    /// The stream is decoded when the data is first asked for
    pub(crate) undecoded: bool,
    /// What the streams of the PDF may still decode to, shared by them
    budget: Rc<Cell<i64>>,
    /// The tokens of the objects its /Filter and /DecodeParms name
    pub(crate) refs: HashMap<i64, Vec<Vec<u8>>>,
}

impl Stream {
    fn bytes(&self) -> &[u8] {
        &self.pdf[self.start..self.start + self.length]
    }
}

/// The data of a stream: the stream itself, when no filter decoded it, or
/// what the filters decoded
#[derive(Clone)]
pub(crate) enum Data {
    Stream,
    Decoded(Vec<u8>),
}

impl Data {
    fn of(decoded: Cow<'_, [u8]>) -> Data {
        match decoded {
            Cow::Borrowed(_) => Data::Stream,
            Cow::Owned(data) => Data::Decoded(data),
        }
    }
}

pub(crate) fn is(token: &[u8], text: &str) -> bool {
    token == text.as_bytes()
}

/// slices.Index: the index of the first token that is the text, anywhere
pub(crate) fn index_of(tokens: &[Vec<u8>], text: &str) -> Option<usize> {
    tokens.iter().position(|t| is(t, text))
}

pub(crate) fn contains(tokens: &[Vec<u8>], text: &str) -> bool {
    index_of(tokens, text).is_some()
}

pub(crate) fn token_at(tokens: &[Vec<u8>], index: i64) -> &[u8] {
    if index < 0 || index as usize >= tokens.len() { b"" } else { &tokens[index as usize] }
}

/// Whether a token is an integer: digits, at least one
pub(crate) fn is_integer(token: &[u8]) -> bool {
    !token.is_empty() && token.iter().all(|c| c.is_ascii_digit())
}

/// The value of digits up to the largest int of 32 bits,
/// or -1
pub(crate) fn to_integer(token: &[u8]) -> i64 {
    if !is_integer(token) {
        return -1;
    }
    std::str::from_utf8(token).ok().and_then(|s| s.parse::<i32>().ok()).map_or(-1, |v| v as i64)
}

/// strconv.Atoi
pub(crate) fn atoi(token: &[u8]) -> Option<i64> {
    std::str::from_utf8(token).ok()?.parse::<i64>().ok()
}

/// Whether a token is a decimal number: a sign or none, digits with a fraction or a
/// fraction alone, and an exponent or none
pub(crate) fn is_decimal_number(text: &[u8]) -> bool {
    let mut i = 0;
    if i < text.len() && (text[i] == b'+' || text[i] == b'-') {
        i += 1;
    }
    let mut digits = 0;
    while i < text.len() && text[i].is_ascii_digit() {
        i += 1;
        digits += 1;
    }
    if i < text.len() && text[i] == b'.' {
        i += 1;
        while i < text.len() && text[i].is_ascii_digit() {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return false;
    }
    if i < text.len() && (text[i] == b'e' || text[i] == b'E') {
        i += 1;
        if i < text.len() && (text[i] == b'+' || text[i] == b'-') {
            i += 1;
        }
        let mut exponent = 0;
        while i < text.len() && text[i].is_ascii_digit() {
            i += 1;
            exponent += 1;
        }
        if exponent == 0 {
            return false;
        }
    }
    i == text.len()
}

/// Digits that can be an object number or a generation number, leading
/// zeros and no more than nine others
fn is_object_number_token(token: &[u8]) -> bool {
    if token.is_empty() || token.iter().skip_while(|&&c| c == b'0').count() > 9 {
        return false;
    }
    token.iter().all(|c| c.is_ascii_digit())
}

/// Whether the tokens at i are a reference, "n g R"
pub(crate) fn is_object_reference(tokens: &[Vec<u8>], i: usize) -> bool {
    i + 2 < tokens.len()
        && is(&tokens[i + 2], "R")
        && is_object_number_token(&tokens[i])
        && is_object_number_token(&tokens[i + 1])
}

/// The index after the value that starts at i
pub(crate) fn dict_value_end(tokens: &[Vec<u8>], i: usize) -> usize {
    if i >= tokens.len() {
        return tokens.len();
    }
    let token = &tokens[i];
    if is(token, "<<") || is(token, "[") {
        let mut depth = 0;
        for (j, t) in tokens.iter().enumerate().skip(i) {
            if is(t, "<<") || is(t, "[") {
                depth += 1;
            } else if is(t, ">>") || is(t, "]") {
                depth -= 1;
                if depth == 0 {
                    return j + 1;
                }
            }
        }
        return tokens.len();
    }
    if is_object_reference(tokens, i) {
        return i + 3;
    }
    i + 1
}

/// The index of the key of an entry of the dictionary, not of a dictionary
/// inside it
pub(crate) fn dict_entry_index(tokens: &[Vec<u8>], key: &str) -> Option<usize> {
    if tokens.is_empty() || !is(&tokens[0], "<<") {
        return None;
    }
    let mut i = 1;
    while i < tokens.len() && !is(&tokens[i], ">>") {
        if is(&tokens[i], key) {
            return Some(i);
        }
        i = dict_value_end(tokens, i + 1);
    }
    None
}

/// The tokens of the value of an object, without "n g obj", endobj and
/// stream
pub(crate) fn object_value_tokens(dict: &[Vec<u8>]) -> &[Vec<u8>] {
    let start = if dict.len() >= 3 && is(&dict[2], "obj") { 3 } else { 0 };
    let mut end = dict.len();
    if end > start && is(&dict[end - 1], "endobj") {
        end -= 1;
    }
    if end > start && is(&dict[end - 1], "stream") {
        end -= 1;
    }
    &dict[start..end]
}

/// The integer of the key of the parameters, or the default for one that
/// is not an int of 32 bits
fn get_decode_parm(parms: &[Vec<u8>], key: &str, default_value: i64) -> i64 {
    if let Some(i) = index_of(parms, key)
        && i + 1 < parms.len()
        && let Some(value) = std::str::from_utf8(&parms[i + 1]).ok().and_then(|s| s.parse::<i32>().ok())
    {
        return value as i64;
    }
    default_value
}

/// The /Length of a stream: a real number and null are other programs' ways to write
/// a /Length
pub(crate) fn to_length(token: &[u8]) -> Result<i64, ReadError> {
    if token == b"null" {
        return Ok(0);
    }
    if let Some(number) = atoi(token) {
        return Ok(number);
    }
    let value = std::str::from_utf8(token).ok().and_then(|s| s.parse::<f64>().ok());
    match value {
        Some(value) if is_decimal_number(token) && value.abs() <= i32::MAX as f64 => Ok(value as i64),
        _ => Err(error("The /Length of a stream is not a number.")),
    }
}

fn is_white_space(c: u8) -> bool {
    matches!(c, 0x00 | 0x09 | 0x0a | 0x0c | 0x0d | 0x20)
}

fn starts_with(buf: &[u8], off: i64, text: &str) -> bool {
    off >= 0
        && buf.len() >= text.len()
        && off as usize <= buf.len() - text.len()
        && buf[off as usize..].starts_with(text.as_bytes())
}

/// The offset of the first text from the offset from on that ends by to
pub(crate) fn index_of_bytes(buf: &[u8], text: &str, from: i64, to: i64) -> i64 {
    let end = to.min(buf.len() as i64);
    let mut i = from.max(0);
    while i + text.len() as i64 <= end {
        if starts_with(buf, i, text) {
            return i;
        }
        i += 1;
    }
    -1
}

/// What the streams of one PDF may still decode to, shared by its objects,
/// and what the reader may still read of it, eight times its length, so
/// that no PDF is read in more than linear time
pub(crate) struct DecodeBudget {
    pub left: Rc<Cell<i64>>,
    pub read_left: i64,
    /// The objects of the object streams that take nothing of the budget
    pub free_objects: i64,
}

impl PdfObj {
    pub(crate) fn new() -> PdfObj {
        PdfObj::default()
    }

    /// The object number
    pub fn number(&self) -> i64 {
        self.number
    }

    /// The tokens of the object: "n g obj", its dictionary or other value,
    /// and stream or endobj
    pub fn dict(&self) -> &[Vec<u8>] {
        &self.dict
    }

    /// The stream as it is in the PDF, with its filters, or None
    pub fn stream(&self) -> Option<&[u8]> {
        self.stream.as_ref().map(|s| s.bytes())
    }

    /// The data of the stream, decoded with the filters of its /Filter:
    /// None for an object with no stream, and for one that cannot be
    /// decoded or is past what is left of the PDF's budget. A filter that
    /// is not supported, like DCTDecode, ends the decoding, and the data is
    /// what the filters before it decoded.
    pub fn get_data(&self) -> Option<&[u8]> {
        let s = self.stream.as_deref()?;
        let data = s.data.get_or_init(|| if s.undecoded { self.decode_stream(&s.refs).unwrap_or(None) } else { None });
        match data.as_ref()? {
            Data::Stream => Some(s.bytes()),
            Data::Decoded(data) => Some(data),
        }
    }

    /// Whether the stream is decoded when its data is first asked for
    pub(crate) fn undecoded(&self) -> bool {
        self.stream.as_ref().is_some_and(|s| s.undecoded)
    }

    /// Sets the data of a stream decoded now
    pub(crate) fn set_data(&self, data: Option<Data>) {
        if let Some(s) = &self.stream {
            let _ = s.data.set(data);
        }
    }

    /// What the streams of the PDF may still decode to
    fn budget(&self) -> Option<&Rc<Cell<i64>>> {
        self.stream.as_ref().map(|s| &s.budget)
    }

    /// The value of the key, an entry of the dictionary of the object and
    /// not of a dictionary inside it, or empty when it has none. A
    /// dictionary or an array is its tokens, each followed by a space,
    /// after "<< " or "[ " and up to the first >> or ].
    pub fn get_value(&self, key: &str) -> Vec<u8> {
        let Some(open) = index_of(&self.dict, "<<") else { return Vec::new() };
        let Some(i) = dict_entry_index(&self.dict[open..], key) else { return Vec::new() };
        let i = i + open;
        if i + 1 >= self.dict.len() {
            return Vec::new();
        }
        let token = &self.dict[i + 1];
        if is(token, "<<") {
            self.value_up_to(i + 2, ">>", "<< ")
        } else if is(token, "[") {
            self.value_up_to(i + 2, "]", "[ ")
        } else {
            token.clone()
        }
    }

    fn value_up_to(&self, mut i: usize, closing: &str, opening: &str) -> Vec<u8> {
        let mut out = opening.as_bytes().to_vec();
        while i < self.dict.len() && !is(&self.dict[i], closing) {
            out.extend_from_slice(&self.dict[i]);
            out.push(b' ');
            i += 1;
        }
        out.extend_from_slice(closing.as_bytes());
        out
    }

    /// The elements of the array that is the value of the key, anywhere in
    /// the tokens, or the value itself when it is not an array
    fn get_values(&self, key: &str) -> Vec<Vec<u8>> {
        let mut values = Vec::new();
        let Some(i) = index_of(&self.dict, key) else { return values };
        let mut i = i + 1;
        if i >= self.dict.len() {
            return values;
        }
        if !is(&self.dict[i], "[") {
            values.push(self.dict[i].clone());
            return values;
        }
        i += 1;
        while i < self.dict.len() && !is(&self.dict[i], "]") {
            values.push(self.dict[i].clone());
            i += 1;
        }
        values
    }

    /// The filters of the stream, whose /Filter can be an object of its
    /// own, a name or an array
    fn get_filters(&self, objects: &dyn Objects) -> Vec<Vec<u8>> {
        let i = index_of(&self.dict, "/Filter").map_or(0, |i| i + 1);
        if i == 0 || !is_object_reference(&self.dict, i) {
            return self.get_values("/Filter");
        }
        let mut filters = Vec::new();
        let number = atoi(&self.dict[i]).unwrap_or(0);
        if let Some(filter) = objects.dict_of(number) {
            for token in object_value_tokens(filter) {
                if !is(token, "[") && !is(token, "]") {
                    filters.push(token.clone());
                }
            }
        }
        filters
    }

    /// The parameters of the filter at the index: /DecodeParms is a
    /// dictionary for a single filter, or an array with a dictionary or null
    /// for each, the value or its elements objects of their own or not
    fn get_decode_parms(&self, index: usize, objects: &dyn Objects) -> Vec<Vec<u8>> {
        let dict = &self.dict;
        let Some(i) = index_of(dict, "/DecodeParms") else { return Vec::new() };
        let i = i + 1;
        if i >= dict.len() {
            return Vec::new();
        }
        if is_object_reference(dict, i) {
            let value = referenced_decode_parms(&dict[i], objects);
            if value.is_empty() || !is(&value[0], "[") {
                return if index == 0 { value } else { Vec::new() };
            }
            return decode_parms_element(&value, 0, index, objects);
        }
        decode_parms_element(dict, i, index, objects)
    }

    fn apply_decode_parms(&self, decoded: Vec<u8>, index: usize, objects: &dyn Objects) -> Vec<u8> {
        let parms = self.get_decode_parms(index, objects);
        apply_predictor(
            decoded,
            get_decode_parm(&parms, "/Predictor", 1),
            get_decode_parm(&parms, "/Colors", 1),
            get_decode_parm(&parms, "/BitsPerComponent", 8),
            get_decode_parm(&parms, "/Columns", 1),
        )
    }

    /// Whether the stream's filters have a /Crypt of the Identity filter,
    /// which leaves it as it is: of no /Name, or of /Name /Identity
    pub(crate) fn has_identity_crypt(&self, objects: &dyn Objects) -> bool {
        for (i, filter) in self.get_filters(objects).iter().enumerate() {
            if is(filter, "/Crypt") {
                let parms = self.get_decode_parms(i, objects);
                if parms.is_empty() && self.decode_parms_have_unread_reference(objects) {
                    return false;
                }
                let j = index_of(&parms, "/Name");
                return j.is_none_or(|j| token_at(&parms, j as i64 + 1) == b"/Identity");
            }
        }
        false
    }

    /// Whether /DecodeParms is a reference, or an array with one, to an
    /// object that cannot be read. A null for a /Crypt in an array that is
    /// read is the Identity filter, not a name not known.
    fn decode_parms_have_unread_reference(&self, objects: &dyn Objects) -> bool {
        let mut tokens = self.value_tokens("/DecodeParms").to_vec();
        if is_object_reference(&tokens, 0) {
            let value = referenced_decode_parms(&tokens[0], objects);
            if value.is_empty() {
                return true;
            }
            tokens = value;
        }
        (0..tokens.len())
            .any(|j| is_object_reference(&tokens, j) && referenced_decode_parms(&tokens[j], objects).is_empty())
    }

    /// The tokens of the value of the key, an entry of the object's own
    /// dictionary: a reference's three, or a dictionary or an array whole
    fn value_tokens(&self, key: &str) -> &[Vec<u8>] {
        let Some(open) = index_of(&self.dict, "<<") else { return &[] };
        let Some(i) = dict_entry_index(&self.dict[open..], key) else { return &[] };
        let start = open + i + 1;
        if start + 2 < self.dict.len() && is(&self.dict[start + 2], "R") {
            return &self.dict[start..start + 3];
        }
        let mut depth = 0;
        for j in start..self.dict.len() {
            let t = &self.dict[j];
            if is(t, "[") || is(t, "<<") {
                depth += 1;
            } else if is(t, "]") || is(t, ">>") {
                depth -= 1;
            }
            if depth <= 0 {
                return &self.dict[start..j + 1];
            }
        }
        &self.dict[start..]
    }

    /// What a stream of the object may decode to: the limit of a stream, or
    /// what is left of the PDF's budget when that is less
    fn max_decoded_length(&self) -> i64 {
        match self.budget() {
            Some(left) if left.get() < MAX_DECODED_LENGTH => left.get(),
            _ => MAX_DECODED_LENGTH,
        }
    }

    /// The decoded data taken from the PDF's budget, or the error of the
    /// decoding: the budget's when the budget is what was passed
    fn decoded(&self, result: Result<Vec<u8>, DecodeError>) -> Result<Vec<u8>, ReadError> {
        match result {
            Err(e) => {
                if let Some(left) = self.budget()
                    && left.get() < MAX_DECODED_LENGTH
                    && e.message.contains("decodes to more than")
                {
                    return Err(ReadError::DecodedTotal);
                }
                Err(ReadError::Message(e.message))
            }
            Ok(data) => {
                if let Some(left) = self.budget() {
                    left.set(0.max(left.get() - data.len() as i64));
                }
                Ok(data)
            }
        }
    }

    /// The stream decoded with each filter of its /Filter in turn: the
    /// stream itself when no filter decodes it
    pub(crate) fn decode<'s>(&self, stream: &'s [u8], objects: &dyn Objects) -> Result<Cow<'s, [u8]>, ReadError> {
        let mut decoded = Cow::Borrowed(stream);
        for (i, filter) in self.get_filters(objects).iter().enumerate() {
            match filter.as_slice() {
                b"/Crypt" => {}
                b"/FlateDecode" | b"/Fl" => {
                    let data = self.decoded(inflate_stream(&decoded, self.max_decoded_length()))?;
                    decoded = Cow::Owned(self.apply_decode_parms(data, i, objects));
                }
                b"/LZWDecode" | b"/LZW" => {
                    let early_change = get_decode_parm(&self.get_decode_parms(i, objects), "/EarlyChange", 1);
                    let data = self.decoded(lzw_decode(&decoded, self.max_decoded_length(), early_change))?;
                    decoded = Cow::Owned(self.apply_decode_parms(data, i, objects));
                }
                b"/ASCIIHexDecode" | b"/AHx" => {
                    let data = ascii_hex_decode(&decoded);
                    if data.len() as i64 > self.max_decoded_length() {
                        let message = format!("the stream decodes to more than {} bytes", self.max_decoded_length());
                        self.decoded(Err(DecodeError { message }))?;
                    }
                    decoded = Cow::Owned(self.decoded(Ok(data))?);
                }
                b"/ASCII85Decode" | b"/A85" => {
                    decoded = Cow::Owned(self.decoded(ascii85_decode(&decoded, self.max_decoded_length()))?);
                }
                b"/RunLengthDecode" | b"/RL" => {
                    decoded = Cow::Owned(self.decoded(run_length_decode(&decoded, self.max_decoded_length()))?);
                }
                _ => return Ok(decoded),
            }
        }
        Ok(decoded)
    }

    fn is_xref_or_object_stream(&self) -> bool {
        let object_type = self.get_value("/Type");
        object_type == b"/XRef" || object_type == b"/ObjStm"
    }

    /// The decoded stream: an error of a cross-reference stream or an object
    /// stream, whose objects cannot be read, and no data of any other
    pub(crate) fn decode_stream(&self, objects: &dyn Objects) -> Result<Option<Data>, ReadError> {
        let stream = self.stream().unwrap_or(&[]);
        if self.is_xref_or_object_stream() {
            return self.decode(stream, objects).map(|d| Some(Data::of(d)));
        }
        Ok(self.decode(stream, objects).ok().map(Data::of))
    }

    /// Sets where the stream is in the PDF, its length the /Length when the
    /// endstream follows it and else where the endstream is. True for a
    /// cross-reference stream or an object stream, which the caller decodes
    /// now, as the objects in it are read now.
    pub(crate) fn set_stream(
        &mut self,
        pdf: &Rc<Vec<u8>>,
        mut length: i64,
        budget: &mut DecodeBudget,
        dec: Option<&dyn StreamDecrypt>,
    ) -> Result<bool, ReadError> {
        if self.stream.is_some() {
            return Ok(false);
        }
        let buf: &[u8] = pdf;
        let actual = stream_length(buf, self.stream_offset, length, self.end, budget);
        if actual != length {
            length = actual;
            self.set_length(length);
        }
        let n = buf.len() as i64;
        if length < 0 || self.stream_offset < 0 || length > n - self.stream_offset {
            return Err(error("The stream of an object is not in the PDF."));
        }
        let undecoded = !self.is_xref_or_object_stream();
        // Decrypted, the stream is a buffer of its own
        let (pdf, start, length) = match dec {
            Some(dec) => {
                let start = self.stream_offset as usize;
                let decrypted = dec.decrypt_stream(self, &buf[start..start + length as usize]);
                self.set_length(decrypted.len() as i64);
                let n = decrypted.len();
                (Rc::new(decrypted), 0, n)
            }
            None => (pdf.clone(), self.stream_offset as usize, length as usize),
        };
        self.stream = Some(Box::new(Stream {
            pdf,
            start,
            length,
            data: OnceCell::new(),
            undecoded,
            budget: budget.left.clone(),
            refs: HashMap::new(),
        }));
        Ok(!undecoded)
    }

    /// The stream and its data, for a stream decoded now
    pub(crate) fn set_stream_and_data(
        &mut self,
        pdf: &Rc<Vec<u8>>,
        length: i64,
        budget: &mut DecodeBudget,
        objects: &dyn Objects,
    ) -> Result<(), ReadError> {
        if self.set_stream(pdf, length, budget, None)? {
            let data = self.decode_stream(objects)?;
            self.set_data(data);
        }
        Ok(())
    }

    /// Sets the /Length of the stream, replacing a reference to the length,
    /// and adds it to a stream dictionary that has none
    fn set_length(&mut self, length: i64) {
        let Some(i) = index_of(&self.dict, "/Length") else {
            if let Some(open) = index_of(&self.dict, "<<") {
                let entry = [b"/Length".to_vec(), length.to_string().into_bytes()];
                self.dict.splice(open + 1..open + 1, entry);
            }
            return;
        };
        if i + 1 >= self.dict.len() {
            return;
        }
        if i + 3 < self.dict.len() && is(&self.dict[i + 3], "R") {
            self.dict.drain(i + 2..i + 4);
        }
        self.dict[i + 1] = length.to_string().into_bytes();
    }

    /// The /Length of the stream; one that is an object of its own found by
    /// its number in numbered, the newest version of each object
    pub(crate) fn get_length<'a>(&self, numbered: &dyn Fn(i64) -> Option<&'a PdfObj>) -> Result<i64, ReadError> {
        let Some(i) = self.length_index() else { return Ok(0) };
        let number = to_length(token_at(&self.dict, i as i64 + 1))?;
        if i + 2 >= self.dict.len() {
            return Err(error("The dictionary ends after the /Length."));
        }
        if is(&self.dict[i + 2], "0") {
            if i + 3 >= self.dict.len() {
                return Err(error("The dictionary ends after the /Length."));
            }
            if is(&self.dict[i + 3], "R") {
                return match numbered(number) {
                    None => Ok(0),
                    Some(obj) => to_length(token_at(&obj.dict, 3)),
                };
            }
        }
        Ok(number)
    }

    /// The number of the object that holds the /Length of the stream, or 0
    pub(crate) fn length_reference(&self) -> i64 {
        let Some(i) = self.length_index() else { return 0 };
        if i + 3 >= self.dict.len() || !is(&self.dict[i + 2], "0") || !is(&self.dict[i + 3], "R") {
            return 0;
        }
        to_integer(&self.dict[i + 1]).max(0)
    }

    /// The index of the /Length entry of the stream's dictionary
    fn length_index(&self) -> Option<usize> {
        let open = index_of(&self.dict, "<<")?;
        dict_entry_index(&self.dict[open..], "/Length").map(|i| i + open)
    }

    /// The numbers of the objects that the stream's /Filter and /DecodeParms
    /// name, with their values, kept for when its data is asked for
    pub(crate) fn refs_of(&self, objects: &dyn Objects) -> HashMap<i64, Vec<Vec<u8>>> {
        let recorder = Recorder { objects, seen: std::cell::RefCell::new(HashMap::new()) };
        let filters = self.get_filters(&recorder);
        for i in 0..filters.len() {
            self.get_decode_parms(i, &recorder);
        }
        recorder.seen.into_inner()
    }
}

/// Objects that keep the values asked for
struct Recorder<'a> {
    objects: &'a dyn Objects,
    seen: std::cell::RefCell<HashMap<i64, Vec<Vec<u8>>>>,
}

impl Objects for Recorder<'_> {
    fn dict_of(&self, number: i64) -> Option<&[Vec<u8>]> {
        let value = self.objects.dict_of(number)?;
        self.seen.borrow_mut().insert(number, value.to_vec());
        Some(value)
    }
}

/// The parameters of the filter at the index of the value of /DecodeParms
/// that starts at i of the tokens
fn decode_parms_element(dict: &[Vec<u8>], mut i: usize, index: usize, objects: &dyn Objects) -> Vec<Vec<u8>> {
    let array = is(&dict[i], "[");
    if array {
        i += 1;
    }
    let mut element = 0;
    while i < dict.len() && !is(&dict[i], "]") {
        let start = i;
        if is(&dict[i], "<<") {
            let mut level = 0;
            loop {
                let token = &dict[i];
                i += 1;
                if is(token, "<<") {
                    level += 1;
                } else if is(token, ">>") {
                    level -= 1;
                }
                if level <= 0 || i >= dict.len() {
                    break;
                }
            }
        } else if i + 2 < dict.len() && is(&dict[i + 2], "R") {
            i += 3;
        } else {
            i += 1; // null
        }
        if element == index {
            if is(&dict[start], "<<") {
                return dict[start..i].to_vec();
            }
            if i - start == 3 {
                return referenced_decode_parms(&dict[start], objects);
            }
            return Vec::new();
        }
        if !array {
            break;
        }
        element += 1;
    }
    Vec::new()
}

/// The parameters that are an object of their own, or none when the object
/// cannot be read
fn referenced_decode_parms(number: &[u8], objects: &dyn Objects) -> Vec<Vec<u8>> {
    let Some(n) = atoi(number) else { return Vec::new() };
    objects.dict_of(n).map_or(Vec::new(), |parms| object_value_tokens(parms).to_vec())
}

/// The length of the stream at the offset: the /Length when the endstream
/// follows it, and else the end of line before the next endstream, as MuPDF
/// and pdf.js read it; looked for before end and within the budget
pub(crate) fn stream_length(buf: &[u8], offset: i64, length: i64, end: i64, budget: &mut DecodeBudget) -> i64 {
    let n = buf.len() as i64;
    if offset < 0 || offset > n || endstream_after(buf, offset, length, budget) != -1 {
        return length;
    }
    let end = end.min(n).min(offset + budget.read_left).max(offset);
    let mut found = endstream_of(buf, offset, end);
    if found == -1 {
        found = index_of_bytes(buf, "endstream", offset, end);
    }
    if found == -1 {
        budget.read_left -= end - offset;
        return length;
    }
    budget.read_left -= found - offset;
    if found > offset && buf[found as usize - 1] == b'\n' {
        found -= 1;
    }
    if found > offset && buf[found as usize - 1] == b'\r' {
        found -= 1;
    }
    found - offset
}

/// The endstream that ends the stream from from, before to, or -1: the first
/// that ends no stream nested in it, as that of an embedded PDF, and not one
/// inside an object still open
pub(crate) fn endstream_of(buf: &[u8], from: i64, to: i64) -> i64 {
    let to = to.min(buf.len() as i64);
    let mut streams = 0;
    let mut objects = 0;
    let mut i = from.max(0);
    while i < to {
        let c = buf[i as usize];
        if c == b's' && i + 6 <= to && starts_with(buf, i, "stream") {
            if i - 3 >= from && starts_with(buf, i - 3, "end") {
                if streams == 0 {
                    if objects == 0 {
                        return i - 3;
                    }
                    return -1;
                }
                streams -= 1;
            } else if opens_stream(buf, i) {
                streams += 1;
            }
        } else if c == b'e' && starts_with(buf, i, "endobj") {
            if objects > 0 {
                objects -= 1;
            }
        } else if c.is_ascii_digit() && is_object_start(buf, i as usize) {
            objects += 1;
            while i < to && buf[i as usize] != b'j' {
                i += 1;
            }
        }
        i += 1;
    }
    -1
}

/// Whether the stream keyword at the offset opens a stream: after >> and
/// white space, and before an end of line
fn opens_stream(buf: &[u8], off: i64) -> bool {
    let after = (off + 6) as usize;
    if after >= buf.len() || (buf[after] != b'\r' && buf[after] != b'\n') {
        return false;
    }
    let mut i = off - 1;
    while i >= 0 && is_white_space(buf[i as usize]) {
        i -= 1;
    }
    i >= 1 && buf[i as usize] == b'>' && buf[i as usize - 1] == b'>'
}

/// The offset after the endobj that follows the endstream, or -1
pub(crate) fn endobj_after(buf: &[u8], endstream: i64) -> i64 {
    let mut i = endstream + 9;
    while (i as usize) < buf.len() && is_white_space(buf[i as usize]) {
        i += 1;
    }
    if starts_with(buf, i, "endobj") {
        return i + 6;
    }
    -1
}

/// The offset of the endstream that follows the /Length of the stream at
/// the offset, after white space taken from the budget, or -1
pub(crate) fn endstream_after(buf: &[u8], offset: i64, length: i64, budget: &mut DecodeBudget) -> i64 {
    let n = buf.len() as i64;
    if offset < 0 || length < 0 || length > n - offset {
        return -1;
    }
    let mut i = offset + length;
    let end = n.min(i + budget.read_left.max(0));
    while i < end && is_white_space(buf[i as usize]) {
        i += 1;
    }
    budget.read_left -= i - (offset + length);
    if starts_with(buf, i, "endstream") {
        return i;
    }
    -1
}

/// Whether "number generation obj" starts at the offset, after white space
/// or at the start of the PDF
pub(crate) fn is_object_start(buf: &[u8], off: usize) -> bool {
    if off > 0 && !is_white_space(buf[off - 1]) {
        return false;
    }
    let digits = |mut i: usize| {
        while i < buf.len() && buf[i].is_ascii_digit() {
            i += 1;
        }
        i
    };
    let spaces = |mut i: usize| {
        while i < buf.len() && is_white_space(buf[i]) {
            i += 1;
        }
        i
    };
    let i = digits(off);
    if i == off {
        return false;
    }
    let j = spaces(i);
    let k = digits(j);
    let m = spaces(k);
    j > i && k > j && m > k && starts_with(buf, m as i64, "obj")
}

pub(crate) fn white_space(c: u8) -> bool {
    is_white_space(c)
}

pub(crate) fn starts_with_at(buf: &[u8], off: i64, text: &str) -> bool {
    starts_with(buf, off, text)
}

#[cfg(test)]
mod tests {
    /// An empty object at each number a PDF does not have: small
    #[test]
    fn pdf_obj_is_small() {
        assert!(size_of::<super::PdfObj>() <= 64, "{}", size_of::<super::PdfObj>());
    }
}
