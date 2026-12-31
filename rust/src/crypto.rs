//! What encryption and decryption are made of: AES in CBC (and one block
//! in ECB), RC4, MD5, SHA-256, SHA-384 and SHA-512, and random
//! bytes. AES, the hashes and the randomness are RustCrypto's; CBC and RC4
//! are a few lines each, written here.

use aes::cipher::{Array, BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use aes::{Aes128, Aes192, Aes256};
use md5::Md5;
use sha2::{Digest, Sha256, Sha384, Sha512};

/// An AES cipher of a key of 16, 24 or 32 bytes
enum Cipher {
    A128(Box<Aes128>),
    A192(Box<Aes192>),
    A256(Box<Aes256>),
}

impl Cipher {
    fn new(key: &[u8]) -> Option<Cipher> {
        Some(match key.len() {
            16 => Cipher::A128(Box::new(Aes128::new_from_slice(key).ok()?)),
            24 => Cipher::A192(Box::new(Aes192::new_from_slice(key).ok()?)),
            32 => Cipher::A256(Box::new(Aes256::new_from_slice(key).ok()?)),
            _ => return None,
        })
    }

    fn encrypt(&self, block: &mut [u8; 16]) {
        let b: &mut Array<u8, _> = block.into();
        match self {
            Cipher::A128(c) => c.encrypt_block(b),
            Cipher::A192(c) => c.encrypt_block(b),
            Cipher::A256(c) => c.encrypt_block(b),
        }
    }

    fn decrypt(&self, block: &mut [u8; 16]) {
        let b: &mut Array<u8, _> = block.into();
        match self {
            Cipher::A128(c) => c.decrypt_block(b),
            Cipher::A192(c) => c.decrypt_block(b),
            Cipher::A256(c) => c.decrypt_block(b),
        }
    }
}

/// The data, whole blocks, encrypted with AES in CBC: None for a key that
/// is not of 16, 24 or 32 bytes
pub fn aes_cbc_encrypt(key: &[u8], iv: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    let cipher = Cipher::new(key)?;
    let mut out = data.to_vec();
    let mut previous: [u8; 16] = iv.try_into().ok()?;
    for block in out.as_chunks_mut::<16>().0 {
        for (b, p) in block.iter_mut().zip(previous) {
            *b ^= p;
        }
        cipher.encrypt(block);
        previous = *block;
    }
    Some(out)
}

/// The data, whole blocks, decrypted with AES in CBC: None for a key that
/// is not of 16, 24 or 32 bytes
pub fn aes_cbc_decrypt(key: &[u8], iv: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    let cipher = Cipher::new(key)?;
    let mut out = data.to_vec();
    let mut previous: [u8; 16] = iv.try_into().ok()?;
    for block in out.as_chunks_mut::<16>().0 {
        let encrypted = *block;
        cipher.decrypt(block);
        for (b, p) in block.iter_mut().zip(previous) {
            *b ^= p;
        }
        previous = encrypted;
    }
    Some(out)
}

/// The data, whole blocks, encrypted with AES in ECB
pub fn aes_ecb_encrypt(key: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    let cipher = Cipher::new(key)?;
    let mut out = data.to_vec();
    for block in out.as_chunks_mut::<16>().0 {
        cipher.encrypt(block);
    }
    Some(out)
}

/// The data encrypted or decrypted with RC4, the same thing; the data as
/// it is for a key of no bytes or more than 256, which RC4 does not take
pub fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    if key.is_empty() || key.len() > 256 {
        return data.to_vec();
    }
    let mut s: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut j: u8 = 0;
    for i in 0..256 {
        j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
        s.swap(i, j as usize);
    }
    let (mut i, mut j) = (0u8, 0u8);
    data.iter()
        .map(|&b| {
            i = i.wrapping_add(1);
            j = j.wrapping_add(s[i as usize]);
            s.swap(i as usize, j as usize);
            b ^ s[s[i as usize].wrapping_add(s[j as usize]) as usize]
        })
        .collect()
}

pub fn md5(data: &[u8]) -> [u8; 16] {
    Md5::digest(data).into()
}

pub fn sha256(data: &[u8]) -> Vec<u8> {
    Sha256::digest(data).to_vec()
}

pub fn sha384(data: &[u8]) -> Vec<u8> {
    Sha384::digest(data).to_vec()
}

pub fn sha512(data: &[u8]) -> Vec<u8> {
    Sha512::digest(data).to_vec()
}

/// An MD5 of data given in pieces
pub struct Md5Writer(Md5);

impl Md5Writer {
    pub fn new() -> Md5Writer {
        Md5Writer(Md5::new())
    }

    pub fn write(&mut self, data: &[u8]) {
        self.0.update(data);
    }

    pub fn sum(self) -> [u8; 16] {
        self.0.finalize().into()
    }
}

impl Default for Md5Writer {
    fn default() -> Self {
        Self::new()
    }
}

/// Random bytes from the system's secure source
pub fn random(buf: &mut [u8]) -> Result<(), String> {
    getrandom::fill(buf).map_err(|e| format!("No random bytes: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    // The vectors of FIPS 197 (AES), RFC 6229 (RC4) and RFC 1321 (MD5)
    fn hex(s: &str) -> Vec<u8> {
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
    }

    #[test]
    fn aes_of_fips_197() {
        let plain = hex("00112233445566778899aabbccddeeff");
        let key256 = hex("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f");
        let key128 = hex("000102030405060708090a0b0c0d0e0f");
        assert_eq!(aes_ecb_encrypt(&key256, &plain).unwrap(), hex("8ea2b7ca516745bfeafc49904b496089"));
        assert_eq!(aes_ecb_encrypt(&key128, &plain).unwrap(), hex("69c4e0d86a7b0430d8cdb78070b4c55a"));
        // CBC of one block with a zero IV is ECB; and decrypts back
        let iv = [0u8; 16];
        let two = [plain.clone(), plain.clone()].concat();
        let e = aes_cbc_encrypt(&key256, &iv, &two).unwrap();
        assert_eq!(&e[..16], &hex("8ea2b7ca516745bfeafc49904b496089")[..]);
        assert_ne!(e[..16], e[16..]);
        assert_eq!(aes_cbc_decrypt(&key256, &iv, &e).unwrap(), two);
        assert!(aes_cbc_encrypt(&[0u8; 5], &iv, &two).is_none());
    }

    #[test]
    fn rc4_of_rfc_6229() {
        let key = hex("0102030405");
        assert_eq!(rc4(&key, &[0u8; 16]), hex("b2396305f03dc027ccc3524a0a1118a8"));
    }

    #[test]
    fn md5_of_rfc_1321() {
        assert_eq!(md5(b"abc").to_vec(), hex("900150983cd24fb0d6963f7d28e17f72"));
        let mut w = Md5Writer::new();
        w.write(b"a");
        w.write(b"bc");
        assert_eq!(w.sum().to_vec(), hex("900150983cd24fb0d6963f7d28e17f72"));
    }
}
