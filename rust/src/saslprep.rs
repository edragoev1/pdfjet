//! A password prepared with SASLprep, RFC 4013, as PDF 2.0 asks of
//! AES-256: mapped, normalized to form KC of Unicode 3.2, and checked; then
//! at most 127 bytes of its UTF-8. Its tables are in saslprep_tables.rs.

use crate::saslprep_tables::*;

fn prepare(password: &str) -> Result<Vec<char>, String> {
    let mut mapped: Vec<i32> = Vec::with_capacity(password.len());
    for c in password.chars() {
        let c = c as i32;
        if in_ranges(SPACE, c) {
            mapped.push(' ' as i32);
        } else if !in_ranges(NOTHING, c) {
            mapped.push(c);
        }
    }
    let prepared = nfkc(mapped);
    let (mut has_rand_al, mut has_l) = (false, false);
    for &c in &prepared {
        if in_ranges(PROHIBITED, c) {
            return Err(format!("The password has the character U+{c:04X}, which PDF 2.0 does not allow in one."));
        }
        has_rand_al = has_rand_al || in_ranges(RANDAL, c);
        has_l = has_l || in_ranges(LCAT, c);
    }
    // Right to left text has no left to right character, and starts and
    // ends with a right to left one (RFC 3454, 6)
    if has_rand_al && (has_l || !in_ranges(RANDAL, prepared[0]) || !in_ranges(RANDAL, prepared[prepared.len() - 1])) {
        return Err(
            "The password mixes right to left with left to right text, which PDF 2.0 does not allow in one.".into()
        );
    }
    // A character of the tables is a char: they hold no surrogates
    Ok(prepared.iter().filter_map(|&c| char::from_u32(c as u32)).collect())
}

/// The bytes of the password prepared with SASLprep, at most 127.
pub fn password_bytes(password: &str) -> Result<Vec<u8>, String> {
    let prepared: String = prepare(password)?.into_iter().collect();
    Ok(truncate(&prepared))
}

/// The first 127 bytes of the password, as PDF 2.0 asks, even when that
/// cuts a character in two, as other readers and writers do.
pub fn truncate(password: &str) -> Vec<u8> {
    password.as_bytes()[..password.len().min(127)].to_vec()
}

// Whether the character is in one of the ranges, first and last, in order
fn in_ranges(ranges: &[i32], c: i32) -> bool {
    let pairs = ranges.as_chunks::<2>().0;
    let i = pairs.partition_point(|p| p[1] < c);
    i < pairs.len() && pairs[i][0] <= c
}

// The Hangul syllables, which decompose and compose by arithmetic
const S_BASE: i32 = 0xAC00;
const L_BASE: i32 = 0x1100;
const V_BASE: i32 = 0x1161;
const T_BASE: i32 = 0x11A7;
const L_COUNT: i32 = 19;
const V_COUNT: i32 = 21;
const T_COUNT: i32 = 28;
const N_COUNT: i32 = V_COUNT * T_COUNT;
const S_COUNT: i32 = L_COUNT * N_COUNT;

// The characters in normalization form KC: decomposed, the combining marks
// of each run put in the order of their classes, and composed again, as UAX
// #15 of Unicode 3.2 says
fn nfkc(chars: Vec<i32>) -> Vec<i32> {
    let mut decomposed = Vec::with_capacity(chars.len());
    for c in chars {
        append_decomposition(&mut decomposed, c);
    }
    // The marks of each run of non-zero classes, in the order of their
    // classes, the marks of one class kept in the order they are
    let mut i = 0;
    while i < decomposed.len() {
        if combining_class(decomposed[i]) == 0 {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < decomposed.len() && combining_class(decomposed[j]) != 0 {
            j += 1;
        }
        decomposed[i..j].sort_by_key(|&c| combining_class(c)); // Stable
        i = j;
    }
    compose(decomposed)
}

// The full compatibility decomposition of the character, appended
fn append_decomposition(out: &mut Vec<i32>, c: i32) {
    if (S_BASE..S_BASE + S_COUNT).contains(&c) {
        let s = c - S_BASE;
        out.push(L_BASE + s / N_COUNT);
        out.push(V_BASE + (s % N_COUNT) / T_COUNT);
        let t = s % T_COUNT;
        if t != 0 {
            out.push(T_BASE + t);
        }
        return;
    }
    let i = DECOMP_CODES.partition_point(|&d| d < c);
    if i < DECOMP_CODES.len() && DECOMP_CODES[i] == c {
        out.extend_from_slice(&DECOMP_VALUES[DECOMP_STARTS[i] as usize..DECOMP_STARTS[i + 1] as usize]);
        return;
    }
    out.push(c);
}

// The canonical combining class of the character
fn combining_class(c: i32) -> i32 {
    let pairs = CCC.as_chunks::<2>().0;
    let i = pairs.partition_point(|p| p[0] < c);
    if i < pairs.len() && pairs[i][0] == c { pairs[i][1] } else { 0 }
}

// What the pair composes to, or -1
fn compose_to(first: i32, second: i32) -> i32 {
    if (L_BASE..L_BASE + L_COUNT).contains(&first) && (V_BASE..V_BASE + V_COUNT).contains(&second) {
        return S_BASE + ((first - L_BASE) * V_COUNT + (second - V_BASE)) * T_COUNT;
    }
    if (S_BASE..S_BASE + S_COUNT).contains(&first)
        && (first - S_BASE) % T_COUNT == 0
        && second > T_BASE
        && second < T_BASE + T_COUNT
    {
        return first + (second - T_BASE);
    }
    let key = first as i64 * 0x110000 + second as i64;
    let i = COMPOSE_KEYS.partition_point(|&k| k < key);
    if i < COMPOSE_KEYS.len() && COMPOSE_KEYS[i] == key { COMPOSE_VALUES[i] } else { -1 }
}

// The decomposed characters composed, each with the last starter before it
// when nothing between them blocks it, as the sample code of UAX #15 does:
// a mark is blocked by a mark of its class or a higher one before it
fn compose(chars: Vec<i32>) -> Vec<i32> {
    if chars.is_empty() {
        return chars;
    }
    let mut out = vec![chars[0]];
    let mut starter = 0; // The index in out of the last starter
    let mut last_class = combining_class(chars[0]);
    if last_class != 0 {
        last_class = 256; // A mark first has no starter to compose with
    }
    for &c in &chars[1..] {
        let class = combining_class(c);
        let composite = compose_to(out[starter], c);
        if composite != -1 && (last_class < class || last_class == 0) {
            out[starter] = composite;
            continue;
        }
        if class == 0 {
            starter = out.len();
        }
        last_class = class;
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prepared(password: &str) -> Result<String, String> {
        prepare(password).map(|p| p.into_iter().collect())
    }

    // The tests' strings, with each character
    // that is not printable ASCII escaped
    #[test]
    fn prepares_the_examples_of_rfc_4013() {
        assert_eq!(prepared("I\u{AD}X").as_deref(), Ok("IX"));
        assert_eq!(prepared("user").as_deref(), Ok("user"));
        assert_eq!(prepared("USER").as_deref(), Ok("USER"));
        assert_eq!(prepared("\u{AA}").as_deref(), Ok("a"));
        assert_eq!(prepared("\u{2168}").as_deref(), Ok("IX"));
        assert!(prepared("\u{7}").is_err());
        assert!(prepared("\u{627}1").is_err());
        // Right to left text that starts and ends with a right to left character
        assert!(prepared("\u{627}1\u{628}").is_ok());
    }

    #[test]
    fn normalizes() {
        assert_eq!(prepared("cafe\u{301}").as_deref(), Ok("caf\u{E9}"));
        assert_eq!(prepared("caf\u{E9}").as_deref(), Ok("caf\u{E9}"));
        assert_eq!(prepared("\u{FF21}\u{FF22}").as_deref(), Ok("AB"));
        assert_eq!(prepared("a\u{A0}b").as_deref(), Ok("a b"));
        assert_eq!(prepared("\u{1100}\u{1161}\u{11A8}").as_deref(), Ok("\u{AC01}"));
        assert_eq!(prepared("\u{AC01}").as_deref(), Ok("\u{AC01}"));
        assert_eq!(prepared("\u{FB01}").as_deref(), Ok("fi"));
        assert_eq!(prepared("x\u{B2}").as_deref(), Ok("x2"));
        assert_eq!(prepared("q\u{301}\u{323}").as_deref(), Ok("q\u{323}\u{301}"));
        assert_eq!(prepared("A\u{301}\u{30A}").as_deref(), Ok("\u{C1}\u{30A}"));
        // A private use character
        assert!(prepared("pass\u{E000}").is_err());
    }

    #[test]
    fn truncate_cuts_at_127_bytes() {
        let password = format!("{}\u{E9}", "a".repeat(126));
        assert_eq!(truncate(&password), password.as_bytes()[..127].to_vec());
        assert_eq!(truncate(&"a".repeat(200)).len(), 127);
    }
}
