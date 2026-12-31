//! A PDF encrypted with a password:
//! the standard security handler, revision 6, AES-256 (ISO 32000-2), a
//! random file key; the passwords prepared with SASLprep. Every string and
//! stream after the encryption dictionary is encrypted (Core::crypt and
//! Core::hex_string); the encryption is set before anything else is added.

use crate::crypto::{aes_cbc_encrypt, aes_ecb_encrypt, random, sha256, sha384, sha512};
use crate::pdf::{Compliance, Pdf};
use crate::saslprep::password_bytes;

/// What a user who opens the PDF with the user password may do: the bits
/// of /P (ISO 32000-2, Table 22).
pub mod user_access {
    pub const PRINT: u32 = 1 << 2;
    pub const MODIFY_CONTENTS: u32 = 1 << 3;
    pub const COPY_CONTENTS: u32 = 1 << 4;
    pub const MODIFY_ANNOTATIONS: u32 = 1 << 5;
    pub const FILL_FORM_FIELDS: u32 = 1 << 8;
    pub const EXTRACT_CONTENTS_FOR_ACCESSIBILITY: u32 = 1 << 9;
    pub const ASSEMBLE_DOCUMENT: u32 = 1 << 10;
    pub const PRINT_HIGH_QUALITY: u32 = 1 << 11;
    /// The bits a permission may have
    pub const VALID: u32 = 0xFFC;
}

/// The data encrypted with the file key: a random IV, then the data
/// padded (PKCS #7) and encrypted with AES-256 in CBC.
pub fn encrypt(data: &[u8], file_key: &[u8]) -> Vec<u8> {
    let mut iv = [0u8; 16];
    random(&mut iv).expect("random bytes");
    let padding = 16 - data.len() % 16;
    let mut padded = Vec::with_capacity(data.len() + padding);
    padded.extend_from_slice(data);
    padded.resize(data.len() + padding, padding as u8);
    let mut out = iv.to_vec();
    out.extend(aes_cbc_encrypt(file_key, &iv, &padded).expect("a key of 32 bytes"));
    out
}

/// The hash of algorithm 2.B of ISO 32000-2: of the password, the salt and,
/// for the owner password, the 48 bytes of /U.
pub fn compute_hash(password: &[u8], salt: &[u8], u: &[u8]) -> Vec<u8> {
    let mut k = sha256(&[password, salt, u].concat());
    let mut round = 0;
    loop {
        round += 1;
        // a) K1, 64 repetitions of the password, K and U
        let k1 = [password, &k, u].concat().repeat(64);
        // b) K1 encrypted with AES-128 in CBC, no padding: the key the
        // first 16 bytes of K, the IV the next 16
        let e = aes_cbc_encrypt(&k[..16], &k[16..32], &k1).expect("a key of 16 bytes");
        // c) and d) The hash the sum of the first 16 bytes of E modulo 3
        // says
        let sum: u32 = e[..16].iter().map(|&b| b as u32).sum();
        k = match sum % 3 {
            0 => sha256(&e),
            1 => sha384(&e),
            _ => sha512(&e),
        };
        // From round 64 on, until the last byte of E is no more than the
        // round less 32
        if round >= 64 && e[e.len() - 1] as i32 <= round - 32 {
            break;
        }
    }
    k.truncate(32);
    k
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

// U and UE of the user password (algorithm 8), or O and OE of the owner
// password with the U of the user's (algorithm 9)
fn keys(password: &[u8], u: &[u8], file_key: &[u8]) -> Result<(Vec<u8>, Vec<u8>), String> {
    let mut salts = [0u8; 16];
    random(&mut salts)?;
    let (validation_salt, key_salt) = salts.split_at(8);
    let hash = compute_hash(password, validation_salt, u);
    let first = [&hash[..], validation_salt, key_salt].concat();
    let hash = compute_hash(password, key_salt, u);
    let second = aes_cbc_encrypt(&hash, &[0u8; 16], file_key).ok_or("an AES key of 32 bytes")?;
    Ok((first, second))
}

impl Pdf {
    /// Encrypts the PDF: opened with the user password, or the owner
    /// password, which also lifts what access does not allow; AES-256,
    /// revision 6. Set before the fonts, images and pages are added, as each
    /// object after the encryption dictionary is encrypted, and only for a
    /// PDF/UA document (Compliance::PdfUa1), as PDF/A allows no encryption;
    /// a tagged PDF grants the extraction of its content for accessibility,
    /// as ISO 14289-1 7.16 asks.
    pub fn set_encryption(&mut self, user_password: &str, owner_password: &str, access: u32) -> Result<(), String> {
        if self.core.obj_number() > 0 {
            return Err("Set the encryption before adding fonts, images or pages to the PDF.".into());
        }
        if self.compliance() != Compliance::PdfUa1 {
            return Err("A PDF/A document cannot be encrypted.".into());
        }
        let mut file_key = vec![0u8; 32];
        random(&mut file_key)?;
        // The passwords prepared with SASLprep, as PDF 2.0 asks of AES-256
        let user_password = password_bytes(user_password)?;
        let owner_password = password_bytes(owner_password)?;
        let (u, ue) = keys(&user_password, &[], &file_key)?;
        let (o, oe) = keys(&owner_password, &u, &file_key)?;

        // A PDF/UA file grants the permission to extract content for
        // accessibility; the reserved bits 7, 8 and 13 to 32 set, as ISO
        // 32000-2 Table 22 asks, so the value is negative
        let access = (access & user_access::VALID) | user_access::EXTRACT_CONTENTS_FOR_ACCESSIBILITY;
        let p = access | 0xFFFF_F0C0;
        // The permissions block of algorithm 10: /P in 8 bytes, little
        // endian, its upper 32 bits set; 'T' for /EncryptMetadata true,
        // "adb", and 4 random bytes
        let mut perms = [0u8; 16];
        perms[..8].copy_from_slice(&(0xFFFF_FFFF_0000_0000u64 | p as u64).to_le_bytes());
        perms[8..12].copy_from_slice(b"Tadb");
        random(&mut perms[12..16])?;
        let perms = aes_ecb_encrypt(&file_key, &perms).ok_or("an AES key of 32 bytes")?;

        let c = &mut self.core;
        c.new_obj();
        c.s(&format!(
            "<<\n/Filter /Standard\n/V 5\n/R 6\n/Length 256\n/CF <<\n/StdCF <<\n/CFM /AESV3\n/Length 32\n/AuthEvent /DocOpen\n>>\n>>\n/StmF /StdCF\n/StrF /StdCF\n/U <{}>\n/O <{}>\n/UE <{}>\n/OE <{}>\n/EncryptMetadata true\n/P {}\n/Perms <{}>\n>>\n",
            hex(&u),
            hex(&o),
            hex(&ue),
            hex(&oe),
            p as i32,
            hex(&perms)
        ));
        c.end_obj();
        c.encryption_obj = c.obj_number();
        c.file_key = Some(file_key);
        Ok(())
    }
}
