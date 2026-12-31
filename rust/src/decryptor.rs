//! The strings and streams of an encrypted PDF decrypted as it is read: the
//! standard security handler, RC4
//! and AES-128 (revisions 2 to 4) and AES-256 (revisions 5 and 6), with the
//! user or the owner password, or none for a PDF that opens without one.

use crate::crypto::{Md5Writer, aes_cbc_decrypt, aes_cbc_encrypt, md5, rc4, sha256, sha384, sha512};
use crate::pdf_obj::{
    PdfObj, StreamDecrypt, dict_entry_index, dict_value_end, index_of, is, is_object_reference, object_value_tokens,
};
use crate::saslprep;

const PASSWORD_PADDING: [u8; 32] = [
    0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08, 0x2E, 0x2E, 0x00,
    0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A,
];

// The methods of the crypt filters
const CRYPT_NONE: u8 = 0;
const CRYPT_RC4: u8 = 1;
const CRYPT_AES128: u8 = 2;
const CRYPT_AES256: u8 = 3;

pub(crate) struct Decryptor {
    /// The object number of the encryption dictionary
    pub(crate) obj_number: i64,
    key: Vec<u8>,
    stream_method: u8,
    string_method: u8,
    encrypt_metadata: bool,
}

/// The decryptor of the PDF, or None when it is not encrypted. The trailer
/// is the cross-reference stream object's tokens when there is no trailer.
pub(crate) fn get_decryptor(
    trailer: &[Vec<u8>],
    objects: &[PdfObj],
    password: &str,
) -> Result<Option<Decryptor>, String> {
    let Some(i) = index_of(trailer, "/Encrypt") else { return Ok(None) };
    if i + 1 >= trailer.len() {
        return Ok(None);
    }
    let mut inline;
    let mut encrypt: Option<&PdfObj> = None;
    if is(&trailer[i + 1], "<<") {
        // The dictionary is in the trailer, so there is no object to skip
        inline = PdfObj::new();
        inline.number = -1;
        let mut level = 0;
        for token in &trailer[i + 1..] {
            inline.dict.push(token.clone());
            if is(token, "<<") {
                level += 1;
            } else if is(token, ">>") {
                level -= 1;
                if level == 0 {
                    break;
                }
            }
        }
        encrypt = Some(&inline);
    } else {
        for obj in objects {
            if obj.number.to_string().as_bytes() == trailer[i + 1].as_slice() {
                encrypt = Some(obj); // The last one is the newest
            }
        }
    }
    let Some(encrypt) = encrypt else {
        return Err("The encryption dictionary of the PDF was not found.".into());
    };
    let mut id = Vec::new();
    if let Some(i) = index_of(trailer, "/ID")
        && i + 2 < trailer.len()
        && is(&trailer[i + 1], "[")
    {
        id = to_bytes(&trailer[i + 2]);
    }
    new_decryptor(encrypt, objects, &id, password).map(Some)
}

fn new_decryptor(encrypt: &PdfObj, objects: &[PdfObj], id: &[u8], password: &str) -> Result<Decryptor, String> {
    let filter = encrypt.get_value("/Filter");
    if filter != b"/Standard" {
        return Err(format!("The security handler of the PDF is not supported: {}", String::from_utf8_lossy(&filter)));
    }
    let v = get_int(encrypt, "/V");
    let r = get_int(encrypt, "/R");
    let encrypt_metadata = encrypt.get_value("/EncryptMetadata") != b"false";
    let (stream_method, string_method) = if v == 1 || v == 2 {
        (CRYPT_RC4, CRYPT_RC4)
    } else if v == 4 || v == 5 {
        (
            get_crypt_method(encrypt, &encrypt.get_value("/StmF"), objects),
            get_crypt_method(encrypt, &encrypt.get_value("/StrF"), objects),
        )
    } else {
        return Err(format!("The encryption of the PDF is not supported: /V {v}"));
    };
    let u = to_bytes(&encrypt.get_value("/U"));
    let o = to_bytes(&encrypt.get_value("/O"));
    let key = if r == 5 || r == 6 {
        let (ue, oe) = (to_bytes(&encrypt.get_value("/UE")), to_bytes(&encrypt.get_value("/OE")));
        let mut result = Err(String::new());
        for candidate in aes256_passwords(password) {
            result = get_aes256_key(r, &candidate, &u, &o, &ue, &oe);
            if result.is_ok() {
                break;
            }
        }
        result?
    } else if (2..=4).contains(&r) {
        let mut length = get_int(encrypt, "/Length") / 8;
        if v == 1 || r == 2 {
            length = 5;
        } else if v == 4 {
            length = 16;
        }
        let length = length.clamp(5, 16) as usize;
        // AES-128 takes an object key of 16 bytes, which a key of fewer than
        // 11 bytes does not make, and AES-256 a key of 32 bytes, which only
        // revisions 5 and 6 have
        for method in [stream_method, string_method] {
            if (method == CRYPT_AES128 && length < 11) || method == CRYPT_AES256 {
                return Err(format!(
                    "The encryption of the PDF is not valid: /R {r} with a key of {} bits for AES",
                    8 * length
                ));
            }
        }
        get_rc4_key(r, length, &latin1_password(password), &o, &u, get_int(encrypt, "/P"), id, encrypt_metadata)?
    } else {
        return Err(format!("The encryption of the PDF is not supported: /R {r}"));
    };
    Ok(Decryptor { obj_number: encrypt.number, key, stream_method, string_method, encrypt_metadata })
}

// The method of the crypt filter with the name in the /CF dictionary. The
// /CF dictionary and each filter in it can be an object of its own
fn get_crypt_method(encrypt: &PdfObj, name: &[u8], objects: &[PdfObj]) -> u8 {
    let name = String::from_utf8_lossy(name);
    let filters = crypt_dict_value(object_value_tokens(&encrypt.dict), "/CF", objects);
    let filter = crypt_dict_value(&filters, &name, objects);
    let method = crypt_dict_value(&filter, "/CFM", objects);
    if method.len() != 1 {
        return CRYPT_NONE;
    }
    match method[0].as_slice() {
        b"/V2" => CRYPT_RC4,
        b"/AESV2" => CRYPT_AES128,
        b"/AESV3" => CRYPT_AES256,
        _ => CRYPT_NONE, // Like /Identity, the default
    }
}

// The value of the entry of the dictionary, or of the object it refers to,
// or none. The last object of a number is the newest
fn crypt_dict_value(dict: &[Vec<u8>], key: &str, objects: &[PdfObj]) -> Vec<Vec<u8>> {
    let Some(i) = dict_entry_index(dict, key) else { return Vec::new() };
    let value = &dict[i + 1..dict_value_end(dict, i + 1)];
    if !is_object_reference(value, 0) {
        return value.to_vec();
    }
    let referred = objects.iter().rev().find(|obj| obj.number.to_string().as_bytes() == value[0].as_slice());
    referred.map_or(Vec::new(), |obj| object_value_tokens(&obj.dict).to_vec())
}

// The bytes to try for the password of revisions 5 and 6: those of the
// password prepared with SASLprep, as PDF 2.0 asks, and, when they differ,
// its own UTF-8, at most 127 bytes of either
fn aes256_passwords(password: &str) -> Vec<Vec<u8>> {
    let raw = saslprep::truncate(password);
    match saslprep::password_bytes(password) {
        Ok(prepared) if prepared != raw => vec![prepared, raw],
        _ => vec![raw],
    }
}

// The password in PDFDocEncoding, which is Latin-1 for the characters a
// password is likely to have, at most 32 bytes of it: the password of
// revisions 2 to 4
fn latin1_password(password: &str) -> Vec<u8> {
    password.chars().take(32).map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect()
}

fn password_error(password: &[u8]) -> String {
    if password.is_empty() {
        "The PDF needs a password.".into()
    } else {
        "The password of the PDF is not correct.".into()
    }
}

// The key of revisions 2 to 4 from the password, algorithm 2 of ISO
// 32000-2, checked against /U with algorithms 4 and 5; when the password is
// not the user password, tried as the owner password, which algorithm 7
// turns into the user password with /O
#[allow(clippy::too_many_arguments)]
fn get_rc4_key(
    r: i64,
    length: usize,
    password: &[u8],
    o: &[u8],
    u: &[u8],
    p: i64,
    id: &[u8],
    encrypt_metadata: bool,
) -> Result<Vec<u8>, String> {
    let padded = pad_password(password);
    let key = compute_rc4_key(r, length, &padded, o, p, id, encrypt_metadata);
    if is_user_key(r, length, &key, u, id) {
        return Ok(key);
    }
    let mut hash = md5(&padded).to_vec();
    if r >= 3 {
        for _ in 0..50 {
            hash = md5(&hash).to_vec();
        }
    }
    let owner_key = &hash[..length];
    let mut user_password = vec![0u8; 32];
    let n = o.len().min(32);
    user_password[..n].copy_from_slice(&o[..n]);
    if r == 2 {
        user_password = rc4(owner_key, &user_password);
    } else {
        for i in (0..=19u8).rev() {
            user_password = rc4(&xor_key(owner_key, i), &user_password);
        }
    }
    let key = compute_rc4_key(r, length, &user_password, o, p, id, encrypt_metadata);
    if is_user_key(r, length, &key, u, id) {
        return Ok(key);
    }
    Err(password_error(password))
}

// The password padded or cut to 32 bytes, step a of algorithm 2
fn pad_password(password: &[u8]) -> Vec<u8> {
    let n = password.len().min(32);
    let mut padded = password[..n].to_vec();
    padded.extend_from_slice(&PASSWORD_PADDING[..32 - n]);
    padded
}

// Steps b to h of algorithm 2: the key from the padded password
fn compute_rc4_key(
    r: i64,
    length: usize,
    padded: &[u8],
    o: &[u8],
    p: i64,
    id: &[u8],
    encrypt_metadata: bool,
) -> Vec<u8> {
    let mut h = Md5Writer::new();
    h.write(padded);
    h.write(o);
    h.write(&[p as u8, (p >> 8) as u8, (p >> 16) as u8, (p >> 24) as u8]);
    h.write(id);
    if r >= 4 && !encrypt_metadata {
        h.write(&[0xff, 0xff, 0xff, 0xff]);
    }
    let mut hash = h.sum().to_vec();
    if r >= 3 {
        for _ in 0..50 {
            hash = md5(&hash[..length]).to_vec();
        }
    }
    hash[..length].to_vec()
}

// Whether the key computed from a password is the user key, which /U holds
// encrypted, with algorithms 4 and 5
fn is_user_key(r: i64, _length: usize, key: &[u8], u: &[u8], id: &[u8]) -> bool {
    let (check, n) = if r == 2 {
        (rc4(key, &PASSWORD_PADDING), 32)
    } else {
        let sum = md5(&[&PASSWORD_PADDING[..], id].concat());
        let mut check = rc4(key, &sum);
        for i in 1..=19u8 {
            check = rc4(&xor_key(key, i), &check);
        }
        (check, 16)
    };
    u.len() >= n && check[..n] == u[..n]
}

fn xor_key(key: &[u8], i: u8) -> Vec<u8> {
    key.iter().map(|k| k ^ i).collect()
}

// The key of revisions 5 and 6 from /UE with the user password, or from
// /OE with the owner password, with algorithms 2.A, 11 and 12 of ISO 32000-2
fn get_aes256_key(r: i64, password: &[u8], u: &[u8], o: &[u8], ue: &[u8], oe: &[u8]) -> Result<Vec<u8>, String> {
    if u.len() < 48 || ue.len() < 32 {
        return Err("The encryption dictionary of the PDF is not valid.".into());
    }
    let zero = [0u8; 16];
    if get_hash(r, password, &u[32..40], &[]) == u[..32] {
        return Ok(aes_cbc_decrypt(&get_hash(r, password, &u[40..48], &[]), &zero, &ue[..32]).unwrap_or_default());
    }
    if o.len() >= 48 && oe.len() >= 32 && get_hash(r, password, &o[32..40], &u[..48]) == o[..32] {
        return Ok(aes_cbc_decrypt(&get_hash(r, password, &o[40..48], &u[..48]), &zero, &oe[..32]).unwrap_or_default());
    }
    Err(password_error(password))
}

// The hash of the password, the salt and, for the owner password, the 48
// bytes of /U: SHA-256 in revision 5, and algorithm 2.B of ISO 32000-2 in
// revision 6
fn get_hash(r: i64, password: &[u8], salt: &[u8], udata: &[u8]) -> Vec<u8> {
    let mut k = sha256(&[password, salt, udata].concat());
    if r == 5 {
        return k;
    }
    let mut round = 1;
    loop {
        let k1 = [password, &k, udata].concat().repeat(64);
        let e = aes_cbc_encrypt(&k[..16], &k[16..32], &k1).expect("a key of 16 bytes");
        let total: u32 = e[..16].iter().map(|&b| b as u32).sum();
        k = match total % 3 {
            0 => sha256(&e),
            1 => sha384(&e),
            _ => sha512(&e),
        };
        if round >= 64 && e[e.len() - 1] as i32 <= round - 32 {
            break;
        }
        round += 1;
    }
    k.truncate(32);
    k
}

impl Decryptor {
    /// Decrypts the strings in the dictionary of the object, which become
    /// hexadecimal strings. The /Contents of a signature dictionary, the
    /// signature, is not encrypted, as ISO 32000-2 7.6.2 has it, and is
    /// left as it is.
    pub(crate) fn decrypt_strings(&self, obj: &mut PdfObj) {
        if self.string_method == CRYPT_NONE {
            return;
        }
        // The dictionary of each token and whether each is a signature
        // dictionary, found once
        let mut starts: Option<Vec<i64>> = None;
        let mut signatures: std::collections::HashMap<i64, bool> = std::collections::HashMap::new();
        for i in 0..obj.dict.len() {
            let token = &obj.dict[i];
            let is_string = token.first() == Some(&b'(') || (token.first() == Some(&b'<') && token.as_slice() != b"<<");
            if !is_string {
                continue;
            }
            if i > 0 && obj.dict[i - 1].as_slice() == b"/Contents" {
                let starts = starts.get_or_insert_with(|| dictionary_starts(&obj.dict));
                let start = starts[i];
                let signature = *signatures.entry(start).or_insert_with(|| is_signature_dict_from(&obj.dict, start));
                if signature {
                    continue;
                }
            }
            let decrypted = self.decrypt(&to_bytes(&obj.dict[i]), self.string_method, obj);
            let mut hex = Vec::with_capacity(2 + 2 * decrypted.len());
            hex.push(b'<');
            for b in decrypted {
                hex.extend_from_slice(format!("{b:02x}").as_bytes());
            }
            hex.push(b'>');
            obj.dict[i] = hex;
        }
    }

    /// Whether the stream of the object is left as it is: metadata not
    /// encrypted, or a stream of the Identity crypt filter (has_identity,
    /// which needs the objects, found by the caller)
    pub(crate) fn skips_stream(&self, obj: &PdfObj, has_identity: bool) -> bool {
        (!self.encrypt_metadata && obj.get_value("/Type") == b"/Metadata") || has_identity
    }

    // Decrypted with a key for each object in revisions 2 to 4, algorithm 1
    // of ISO 32000-2, and with the file key in revisions 5 and 6
    fn decrypt(&self, data: &[u8], method: u8, obj: &PdfObj) -> Vec<u8> {
        if method == CRYPT_NONE {
            return data.to_vec();
        }
        let mut object_key = self.key.clone();
        if method != CRYPT_AES256 {
            let number = obj.number;
            let generation: i64 = obj.dict.get(1).and_then(|g| std::str::from_utf8(g).ok()?.parse().ok()).unwrap_or(0);
            let mut h = Md5Writer::new();
            h.write(&self.key);
            h.write(&[
                number as u8,
                (number >> 8) as u8,
                (number >> 16) as u8,
                generation as u8,
                (generation >> 8) as u8,
            ]);
            if method == CRYPT_AES128 {
                h.write(b"sAlT");
            }
            object_key = h.sum()[..(self.key.len() + 5).min(16)].to_vec();
        }
        if method == CRYPT_RC4 {
            return rc4(&object_key, data);
        }
        // The data starts with the initialization vector, and is padded to
        // whole blocks
        if data.len() < 32 {
            return Vec::new();
        }
        let blocks = (data.len() - 16) / 16 * 16;
        let Some(mut decrypted) = aes_cbc_decrypt(&object_key, &data[..16], &data[16..16 + blocks]) else {
            return Vec::new();
        };
        if decrypted.is_empty() {
            return decrypted;
        }
        let padding = decrypted[decrypted.len() - 1] as usize;
        if (1..=16).contains(&padding) {
            decrypted.truncate(decrypted.len().saturating_sub(padding));
        }
        decrypted
    }
}

impl StreamDecrypt for Decryptor {
    fn decrypt_stream(&self, obj: &PdfObj, stream: &[u8]) -> Vec<u8> {
        self.decrypt(stream, self.stream_method, obj)
    }
}

// The index of the << of the dictionary each token is in, the innermost,
// or -1 for one in none, in one pass
fn dictionary_starts(dict: &[Vec<u8>]) -> Vec<i64> {
    let mut starts = vec![-1; dict.len()];
    let mut open: Vec<i64> = Vec::new();
    for (j, token) in dict.iter().enumerate() {
        if let Some(&last) = open.last() {
            starts[j] = last;
        }
        if token.as_slice() == b"<<" {
            open.push(j as i64);
        } else if token.as_slice() == b">>" {
            open.pop();
        }
    }
    starts
}

// Whether the dictionary whose << is at start is a signature dictionary: of
// /Type /Sig or /DocTimeStamp, or with a /ByteRange, which only a
// signature dictionary has
fn is_signature_dict_from(dict: &[Vec<u8>], start: i64) -> bool {
    // Its entries, not those of the dictionaries in it; a token in no
    // dictionary (-1) from the first token on
    let mut level = 0;
    for j in (start + 1) as usize..dict.len() {
        match dict[j].as_slice() {
            b"<<" => level += 1,
            b">>" => {
                if level == 0 {
                    return false;
                }
                level -= 1;
            }
            b"/ByteRange" if level == 0 => return true,
            b"/Type"
                if level == 0
                    && j + 1 < dict.len()
                    && (dict[j + 1].as_slice() == b"/Sig" || dict[j + 1].as_slice() == b"/DocTimeStamp") =>
            {
                return true;
            }
            _ => {}
        }
    }
    false
}

// The integer value of the key, or 0. /P can be written as an unsigned number
fn get_int(obj: &PdfObj, key: &str) -> i64 {
    std::str::from_utf8(&obj.get_value(key)).ok().and_then(|v| v.parse::<i64>().ok()).map_or(0, |v| v as i32 as i64)
}

fn hex_value(c: u8) -> Option<u8> {
    (c as char).to_digit(16).map(|d| d as u8)
}

/// The bytes of a literal string like (a\)b) or of a hexadecimal string
/// like <612962>.
pub(crate) fn to_bytes(token: &[u8]) -> Vec<u8> {
    let mut result = Vec::with_capacity(token.len());
    if token.first() == Some(&b'<') {
        let mut high: Option<u8> = None;
        for &c in &token[1..] {
            let Some(digit) = hex_value(c) else { continue };
            match high {
                None => high = Some(digit),
                Some(h) => {
                    result.push(h << 4 | digit);
                    high = None;
                }
            }
        }
        if let Some(h) = high {
            result.push(h << 4);
        }
    } else if token.first() == Some(&b'(') {
        let end = if token.last() == Some(&b')') && token.len() > 1 { token.len() - 1 } else { token.len() };
        let mut i = 1;
        while i < end {
            let mut c = token[i];
            if c == b'\\' && i + 1 < end {
                i += 1;
                c = token[i];
                if let Some(k) = b"nrtbf".iter().position(|&e| e == c) {
                    result.push(b"\n\r\t\x08\x0c"[k]);
                } else if (b'0'..=b'7').contains(&c) {
                    let mut value = (c - b'0') as u32;
                    let mut n = 1;
                    while n < 3 && i + 1 < end && (b'0'..=b'7').contains(&token[i + 1]) {
                        i += 1;
                        value = value * 8 + (token[i] - b'0') as u32;
                        n += 1;
                    }
                    result.push(value as u8);
                } else if c == b'\r' {
                    // A backslash at the end of a line continues the string
                    if i + 1 < end && token[i + 1] == b'\n' {
                        i += 1;
                    }
                } else if c != b'\n' {
                    result.push(c); // Like \( \) and \\
                }
            } else if c == b'\r' {
                // An end of line in a string is a line feed
                if i + 1 < end && token[i + 1] == b'\n' {
                    i += 1;
                }
                result.push(b'\n');
            } else {
                result.push(c);
            }
            i += 1;
        }
    }
    result
}
