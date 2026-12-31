//! Where the lines of a text break: those of a TextBlock and those of a
//! cell.
//! The text is its characters, code points.

use crate::bidi::{is_right_to_left_paragraph, reorder_visually_origins, reorder_visually_part};
use crate::font::{Font, TextRun, f};
use unicode_general_category::{GeneralCategory, get_general_category};

const ZERO_WIDTH_SPACE: u32 = 0x200b;
const SOFT_HYPHEN: u32 = 0x00ad;
const SPACE: u32 = 0x20;
const HYPHEN: u32 = 0x2d;

pub type Measure<'a> = &'a dyn Fn(&[u32]) -> f64;

/// A line of a text block: its characters, its offset, and whether it was
/// wrapped at a space, which it keeps, drawn but not measured
pub use crate::page::TextBlockLine as BrokenLine;

fn broken_line(text: Vec<u32>) -> BrokenLine {
    BrokenLine { text, x_offset: 0.0, trailing_space: false, right_to_left: false }
}

/// A line measured as it grows, a word at a time, by the runs of one font
pub struct Runs<'a> {
    pub font: &'a Font,
    pub size: f64,
}

/// The lines of the text in the width
/// A text's runs, and whether a piece of it is CJK.
pub type RunsOf<'a> = Option<(&'a Runs<'a>, &'a dyn Fn(&[u32]) -> bool)>;

pub fn text_block_lines(text: &[u32], width: f64, string_width: Measure, runs: RunsOf) -> Vec<BrokenLine> {
    let mut lines_out = Vec::new();
    let mut lines = split_runes(&without_crlf(text), 0x0a);
    while lines.len() > 1 && lines.last().unwrap().is_empty() {
        lines.pop();
    }
    for paragraph in &lines {
        if is_right_to_left_paragraph(paragraph) {
            let first = lines_out.len();
            append_right_to_left_lines(&mut lines_out, paragraph, width, string_width);
            for line in &mut lines_out[first..] {
                line.right_to_left = true;
            }
            continue;
        }
        let text: Vec<u32> = paragraph.iter().copied().filter(|&c| c != ZERO_WIDTH_SPACE).collect();
        let r = runs.and_then(|(r, usable)| usable(paragraph).then_some(r));
        if string_width(&text) <= width {
            lines_out.push(broken_line(text));
        } else if is_cjk(&text) {
            // The line measured as it grows, a character at a time, by its
            // run, not whole again after each character
            let mut sb: Vec<u32> = Vec::new();
            // A ligature is of the characters joined, not of the runs of
            // each: with ligatures, by runs a word at a time only
            let r = r.filter(|r| !r.font.ligates());
            let mut sb_run = r.map(|r| r.font.run(&[]));
            for &ch in &text {
                sb.push(ch);
                let grown = r.zip(sb_run).map(|(r, run)| r.font.join_runs(run, r.font.run(&[ch])));
                if measured_width(r, grown, &sb, string_width) <= width {
                    sb_run = grown;
                    continue;
                }
                sb.pop();
                if !sb.is_empty() {
                    let end = cjk_line_end(&sb, ch);
                    lines_out.push(broken_line(sb[..end].to_vec()));
                    sb = sb[end..].to_vec();
                }
                sb.push(ch);
                sb_run = r.map(|r| r.font.run(&sb));
            }
            let last = trim_space(&sb);
            if !last.is_empty() {
                lines_out.push(broken_line(last.to_vec()));
            }
        } else {
            wrap_words(&mut lines_out, paragraph, width, string_width, r);
        }
    }
    lines_out
}

/// The width of the text, from its run when it is given and exact, or else
/// measured: string_width's to the bit
fn measured_width(runs: Option<&Runs>, run: Option<TextRun>, text: &[u32], string_width: Measure) -> f64 {
    if let (Some(r), Some(run)) = (runs, run) {
        let width = r.font.run_width(run, r.size);
        if width >= 0.0 {
            return width;
        }
    }
    string_width(text)
}

struct GrowingLine<'a> {
    text: Vec<u32>,
    measured: Option<(&'a Runs<'a>, TextRun, TextRun)>,
}

impl<'a> GrowingLine<'a> {
    fn new(runs: Option<&'a Runs<'a>>) -> Self {
        GrowingLine { text: Vec::new(), measured: runs.map(|r| (r, r.font.run(&[]), r.font.run(&[SPACE]))) }
    }

    fn width_with(&self, word: &[u32], string_width: Measure) -> (f64, Option<TextRun>) {
        if let Some((r, run, _)) = &self.measured {
            let joined = r.font.join_runs(*run, r.font.run(word));
            let width = r.font.run_width(joined, r.size);
            if width >= 0.0 {
                return (width, Some(joined));
            }
        }
        (string_width(&concat(&[&self.text, word])), None)
    }

    fn add(&mut self, word: &[u32], separator: &[u32], joined: Option<TextRun>) {
        self.text.extend_from_slice(word);
        self.text.extend_from_slice(separator);
        if let Some((r, run, space)) = &mut self.measured {
            *run = match joined {
                None => r.font.run(&self.text),
                Some(j) => {
                    if separator.is_empty() {
                        j
                    } else {
                        r.font.join_runs(j, *space)
                    }
                }
            };
        }
    }

    fn reset(&mut self) {
        self.text.clear();
        if let Some((r, run, _)) = &mut self.measured {
            *run = r.font.run(&[]);
        }
    }
}

fn wrap_words(out: &mut Vec<BrokenLine>, paragraph: &[u32], width: f64, string_width: Measure, runs: Option<&Runs>) {
    let mut line = GrowingLine::new(runs);
    for token in split_on_whitespace(paragraph) {
        let words = split_runes(&token, ZERO_WIDTH_SPACE);
        for (i, w) in words.iter().enumerate() {
            let separator: &[u32] = if i < words.len() - 1 { &[] } else { &[SPACE] };
            let mut word = w.clone();
            loop {
                let (wd, joined) = line.width_with(&word, string_width);
                if wd <= width {
                    line.add(&word, separator, joined);
                    break;
                }
                let current = line.text.clone();
                let broken = soft_hyphen_break(&word, width, &|head: &[u32]| string_width(&concat(&[&current, head])));
                if let Some((head, rest)) = broken {
                    out.push(broken_line(concat(&[&current, &head])));
                    line.reset();
                    word = rest;
                    continue;
                }
                if !current.is_empty() {
                    let mut l = broken_line(trim_space(&current).to_vec());
                    l.trailing_space = *current.last().unwrap() == SPACE;
                    out.push(l);
                    line.reset();
                    continue;
                }
                // Broken a character at a time: by runs only with no ligatures
                let by_characters = runs.filter(|r| !r.font.ligates());
                let rest = append_broken_word_lines(out, &word, width, string_width, by_characters);
                if rest < word.len() {
                    line.add(&word[rest..], separator, None);
                }
                break;
            }
        }
    }
    let last = trim_space(&line.text);
    if !last.is_empty() {
        out.push(broken_line(last.to_vec()));
    }
}

fn append_broken_word_lines(
    out: &mut Vec<BrokenLine>,
    word: &[u32],
    width: f64,
    string_width: Measure,
    runs: Option<&Runs>,
) -> usize {
    // The line from start to next, measured as it grows a character at a
    // time, by its run, not from its start again at each character
    let run_of = |from: usize, to: usize| runs.map(|r| r.font.run(&word[from..to]));
    let mut start = 0;
    while start < word.len() {
        let mut end = next_character_break(word, start);
        let mut next = end;
        let mut run = run_of(start, next);
        while next < word.len() && measured_width(runs, run, &word[start..next], string_width) <= width {
            end = next;
            next = next_character_break(word, end);
            run = runs.zip(run).map(|(r, run)| r.font.join_runs(run, r.font.run(&word[end..next])));
        }
        if next == word.len() && measured_width(runs, run, &word[start..], string_width) <= width {
            break;
        }
        let k =
            soft_hyphen_line_end(word, start, next, &|k| string_width(&concat(&[&word[start..k], &[HYPHEN]])), width);
        if let Some(k) = k {
            out.push(broken_line(concat(&[&word[start..k], &[HYPHEN]])));
            start = k + 1;
            continue;
        }
        out.push(broken_line(word[start..end].to_vec()));
        start = end;
    }
    start
}

/// The part of the text from one character to
/// another, reordered and shaped in the context of the whole
fn rtl_part(text: &[u32], from: usize, to: usize) -> Vec<u32> {
    reorder_visually_part(text, from, to)
}

/// A line of right to left text: the line from the
/// character on, its spaces at the end left out, reordered
fn rtl_line(text: &[u32], from: usize) -> BrokenLine {
    let mut to = text.len();
    while to > 0 && is_text_space(text[to - 1]) {
        to -= 1;
    }
    broken_line(rtl_part(text, from, to.max(from)))
}

/// Whether a character is white space, trimmed at the end of a line
fn is_text_space(c: u32) -> bool {
    crate::markup::is_text_space(c)
}

/// A right to left word too wide for a line,
/// reordered and shaped once, whole, so that a part of it is measured by a
/// subtraction and made into a line in the time of its length
struct ShapedWord {
    chars: Vec<u32>,   // The word in visual order, shaped
    order: Vec<usize>, // The indexes of chars, in the order of the character each came from
    first: Vec<usize>, // For each character of the word, where the chars from it start in order
    widths: Vec<f64>,  // The width of the chars before each position of order, summed
}

impl ShapedWord {
    fn new(word: &[u32], string_width: Measure) -> ShapedWord {
        let (chars, origins) = reorder_visually_origins(word);
        let mut first = vec![0usize; word.len() + 2];
        for &o in &origins {
            first[o + 1] += 1;
        }
        for i in 1..first.len() {
            first[i] += first[i - 1];
        }
        let mut order = vec![0usize; chars.len()];
        let mut next = first.clone();
        for (k, &o) in origins.iter().enumerate() {
            order[next[o]] = k;
            next[o] += 1;
        }
        let mut widths = vec![0.0; order.len() + 1];
        for (j, &k) in order.iter().enumerate() {
            widths[j + 1] = f(widths[j] + string_width(&[chars[k]]));
        }
        first.truncate(word.len() + 1);
        ShapedWord { chars, order, first, widths }
    }

    fn width(&self, from: usize, to: usize) -> f64 {
        f(self.widths[self.first[to]] - self.widths[self.first[from]])
    }

    fn text(&self, from: usize, to: usize) -> Vec<u32> {
        let mut positions = self.order[self.first[from]..self.first[to]].to_vec();
        positions.sort_unstable();
        positions.into_iter().map(|k| self.chars[k]).collect()
    }
}

/// The lines of a right to left word too wide for one: its
/// lines, each a part of the word shaped as one, and where the rest starts
fn append_broken_rtl_word_lines(out: &mut Vec<BrokenLine>, word: &[u32], width: f64, string_width: Measure) -> usize {
    let shaped = ShapedWord::new(word, string_width);
    let hyphen = string_width(&[HYPHEN]);
    let mut start = 0;
    while start < word.len() {
        let mut end = next_character_break(word, start);
        let mut next = end;
        while next < word.len() && shaped.width(start, next) <= width {
            end = next;
            next = next_character_break(word, end);
        }
        if next == word.len() && shaped.width(start, word.len()) <= width {
            break;
        }
        let k = soft_hyphen_line_end(word, start, next, &|k| f(shaped.width(start, k) + hyphen), width);
        if let Some(k) = k {
            // The end of a right to left line is on its left
            out.push(broken_line(concat(&[&[HYPHEN], &shaped.text(start, k)])));
            start = k + 1;
            continue;
        }
        out.push(broken_line(shaped.text(start, end)));
        start = end;
    }
    start
}

/// The lines of a paragraph of right to left
/// text wrapped at its spaces and zero width spaces in logical order, each
/// line measured after it is reordered, as the shaped Arabic letters differ
/// in width from the letters they replace; a word too wide for a line by
/// itself broken between its characters
fn append_right_to_left_lines(out: &mut Vec<BrokenLine>, paragraph: &[u32], width: f64, string_width: Measure) {
    // sb: the words of the line in logical order; when the line starts with
    // the rest of a word broken over the lines, the whole word, the rest
    // from `from`, the part before it the context that shapes its first
    // letter
    let line_width = |text: &[u32], from: usize| string_width(&rtl_part(text, from, text.len()));
    let mut sb: Vec<u32> = Vec::new();
    let mut from = 0;
    for token in split_on_whitespace(paragraph) {
        let words = split_runes(&token, ZERO_WIDTH_SPACE);
        for (i, w) in words.iter().enumerate() {
            let separator: &[u32] = if i < words.len() - 1 { &[] } else { &[SPACE] };
            let mut word = w.clone();
            loop {
                if line_width(&concat(&[&sb, &word]), from) <= width {
                    sb.extend_from_slice(&word);
                    sb.extend_from_slice(separator);
                    break;
                }
                let line = sb.clone();
                if let Some((head, rest)) =
                    soft_hyphen_break(&word, width, &|head: &[u32]| line_width(&concat(&[&line, head]), from))
                {
                    out.push(rtl_line(&concat(&[&line, &head]), from));
                    sb.clear();
                    from = 0;
                    word = rest;
                    continue;
                }
                if sb.len() > from {
                    out.push(rtl_line(&line, from));
                    sb.clear();
                    from = 0;
                    continue;
                }
                let rest = append_broken_rtl_word_lines(out, &word, width, string_width);
                if rest < word.len() {
                    sb.extend_from_slice(&word);
                    sb.extend_from_slice(separator);
                    from = rest;
                }
                break;
            }
        }
    }
    // The last line, unless a word broken between its characters ended it,
    // as it does in a block with no room for text (a padding of half its
    // width or more), which drew an empty line under the text
    if sb.len() > from {
        out.push(rtl_line(&sb, from));
    }
}

/// The lines of the text of a cell
pub fn cell_lines(text: &[u32], cell_width: f64, width: Measure) -> Vec<Vec<u32>> {
    let mut lines = Vec::new();
    let mut buf: Vec<u32> = Vec::new();
    for mut token in split_on_whitespace(text) {
        let mut from = 0;
        let mut last_soft_hyphen = token.iter().rposition(|&c| c == SOFT_HYPHEN).map_or(-1, |i| i as i64);
        loop {
            let line = if !buf.is_empty() { concat(&[&buf, &[SPACE]]) } else { buf.clone() };
            if fits(&line, &token, from, cell_width, width) {
                buf = concat(&[&line, &token[from..]]);
                break;
            }
            if last_soft_hyphen >= from as i64 {
                let broken =
                    soft_hyphen_break(&token[from..], cell_width, &|head: &[u32]| width(&concat(&[&line, head])));
                if let Some((head, rest)) = broken {
                    lines.push(concat(&[&line, &head]));
                    buf.clear();
                    token = rest;
                    from = 0;
                    last_soft_hyphen = token.iter().rposition(|&c| c == SOFT_HYPHEN).map_or(-1, |i| i as i64);
                    continue;
                }
            }
            if !buf.is_empty() {
                lines.push(trim_space(&buf).to_vec());
                buf.clear();
                continue;
            }
            let end = fitting_end(&token, from, cell_width, width);
            if end == token.len() {
                buf = token[from..].to_vec();
                break;
            }
            lines.push(trim_space(&token[from..end]).to_vec());
            from = end;
        }
    }
    lines.push(trim_space(&buf).to_vec());
    lines
}

fn fits(line: &[u32], token: &[u32], from: usize, cell_width: f64, width: Measure) -> bool {
    let mut n = 64;
    while n < token.len() - from {
        if width(&concat(&[line, &token[from..from + n]])) > cell_width {
            return false;
        }
        n *= 2;
    }
    width(&concat(&[line, &token[from..]])) <= cell_width
}

fn fitting_end(token: &[u32], from: usize, cell_width: f64, width: Measure) -> usize {
    let length = token.len() - from;
    let start_fits = |n: usize| width(&token[from..from + n]) <= cell_width;
    let mut fit = 1;
    let over;
    let mut n = 2;
    loop {
        if n >= length {
            if start_fits(length) {
                return token.len();
            }
            over = length;
            break;
        }
        if !start_fits(n) {
            over = n;
            break;
        }
        fit = n;
        n *= 2;
    }
    let mut over = over;
    while over - fit > 1 {
        let mid = (fit + over) >> 1;
        if start_fits(mid) {
            fit = mid;
        } else {
            over = mid;
        }
    }
    from + fit
}

/// The lines that fit in the height, the last of them with an ellipsis
/// when some are left out
pub fn lines_that_fit<T>(
    mut lines: Vec<T>,
    height: f64,
    padding: f64,
    leading: f64,
    ellipsis: impl Fn(&T) -> T,
) -> Vec<T> {
    if leading <= 0.0 {
        return lines;
    }
    let fit = saturating_int(f(f(height - f(2.0 * padding)) / leading)).max(1) as usize;
    if fit >= lines.len() {
        return lines;
    }
    lines.truncate(fit);
    let last = ellipsis(&lines[fit - 1]);
    lines[fit - 1] = last;
    lines
}

/// The "..." of a right to left line, at its left, where it ends
pub fn with_ellipsis_left(text: &[u32]) -> Vec<u32> {
    let tail = if text.len() > 3 { &text[3..] } else { text };
    concat(&[&[0x2e, 0x2e, 0x2e], tail])
}

pub fn with_ellipsis(text: &[u32]) -> Vec<u32> {
    let head = if text.len() > 3 { &text[..text.len() - 3] } else { text };
    concat(&[head, &[0x2e, 0x2e, 0x2e]])
}

/// A float32 made an int: saturated, NaN 0
pub fn saturating_int(value: f64) -> i64 {
    if value.is_nan() {
        return 0;
    }
    value.trunc().clamp(-2147483648.0, 2147483647.0) as i64
}

fn without_crlf(text: &[u32]) -> Vec<u32> {
    let mut out = Vec::with_capacity(text.len());
    for i in 0..text.len() {
        if text[i] == 0x0d && text.get(i + 1) == Some(&0x0a) {
            continue;
        }
        out.push(text[i]);
    }
    out
}

fn split_runes(text: &[u32], sep: u32) -> Vec<Vec<u32>> {
    text.split(|&c| c == sep).map(|p| p.to_vec()).collect()
}

/// The words of the text, at its spaces and tabs; and, in text that is not
/// Chinese or Japanese, at U+3000 IDEOGRAPHIC SPACE too, which some Korean
/// input methods type between words: a space there, as U+0020 is. Chinese
/// and Japanese keep it, as wide as a character, as in a name: in such text,
/// and between two Chinese or Japanese characters in other text, as in a
/// Japanese name in an English sentence
pub fn split_on_whitespace(text: &[u32]) -> Vec<Vec<u32>> {
    if !text.contains(&IDEOGRAPHIC_SPACE) || is_cjk(text) {
        return text.split(|&c| is_ascii_whitespace(c)).filter(|w| !w.is_empty()).map(|w| w.to_vec()).collect();
    }
    let mut words = Vec::new();
    let mut start: Option<usize> = None; // Where the word being read starts
    let mut i = 0;
    while i < text.len() {
        let c = text[i];
        let mut end = i + 1;
        if c == IDEOGRAPHIC_SPACE {
            // The whole run of them, decided once: a run kept in a word is
            // between two Chinese or Japanese characters
            while end < text.len() && text[end] == IDEOGRAPHIC_SPACE {
                end += 1;
            }
            let before = i.checked_sub(1).map(|k| text[k]);
            let after = text.get(end).copied();
            if start.is_some()
                && before.is_some_and(is_chinese_or_japanese)
                && after.is_some_and(is_chinese_or_japanese)
            {
                i = end;
                continue;
            }
        }
        if is_word_break(c) {
            if let Some(s) = start.take() {
                words.push(text[s..i].to_vec());
            }
        } else if start.is_none() {
            start = Some(i);
        }
        i = end;
    }
    if let Some(s) = start {
        words.push(text[s..].to_vec());
    }
    words
}

pub(crate) fn is_ascii_whitespace(c: u32) -> bool {
    c == 0x20 || (0x09..=0x0d).contains(&c)
}

/// The character at the start or the end of a text line that is not Chinese
/// or Japanese ends its words there: ASCII whitespace, or U+3000 IDEOGRAPHIC
/// SPACE, at which split_on_whitespace splits such text unless it is between
/// two Chinese or Japanese characters, and at an end of the text line it has
/// no character on one side
pub fn is_word_break(c: u32) -> bool {
    is_ascii_whitespace(c) || c == IDEOGRAPHIC_SPACE
}

pub const IDEOGRAPHIC_SPACE: u32 = 0x3000;

/// Without the characters up to the space at both ends, as String.trim
pub fn trim_space(text: &[u32]) -> &[u32] {
    let mut start = 0;
    let mut end = text.len();
    while start < end && text[start] <= 0x20 {
        start += 1;
    }
    while end > start && text[end - 1] <= 0x20 {
        end -= 1;
    }
    &text[start..end]
}

fn utf8_length(c: u32) -> usize {
    if c < 0x80 {
        1
    } else if c < 0x800 {
        2
    } else if c < 0x10000 {
        3
    } else {
        4
    }
}

/// softHyphenBreak: the head up to its last soft hyphen that fits, with a
/// hyphen, and the rest of the word
pub fn soft_hyphen_break(word: &[u32], width: f64, measure: &dyn Fn(&[u32]) -> f64) -> Option<(Vec<u32>, Vec<u32>)> {
    soft_hyphen_break_at(word, width, measure).map(|k| (concat(&[&word[..k], &[HYPHEN]]), word[k + 1..].to_vec()))
}

/// softHyphenBreak: where the soft hyphen is, the head before it and the
/// rest after it, so that a caller that keeps the word copies no rest
pub fn soft_hyphen_break_at(word: &[u32], width: f64, measure: &dyn Fn(&[u32]) -> f64) -> Option<usize> {
    let mut end = word.len();
    let (mut cut, mut bytes) = (0usize, 0usize);
    let mut n = 64;
    loop {
        while bytes < n && cut < word.len() {
            bytes += utf8_length(word[cut]);
            cut += 1;
        }
        if bytes < n || (cut == word.len() && bytes == n) {
            break;
        }
        if measure(&word[..cut]) > width {
            end = cut;
            break;
        }
        n *= 2;
    }
    let mut i = word[..end].iter().rposition(|&c| c == SOFT_HYPHEN);
    while let Some(k) = i {
        let before = &word[..k];
        let blank = trim_space(&before.iter().copied().filter(|&c| c != SOFT_HYPHEN).collect::<Vec<_>>()).is_empty();
        if !(blank || k + 1 == word.len()) {
            let head = concat(&[before, &[HYPHEN]]);
            if measure(&head) <= width {
                return Some(k);
            }
        }
        i = if k > 0 { word[..k].iter().rposition(|&c| c == SOFT_HYPHEN) } else { None };
    }
    None
}

fn soft_hyphen_line_end(
    word: &[u32],
    start: usize,
    next: usize,
    hyphenated: &dyn Fn(usize) -> f64,
    width: f64,
) -> Option<usize> {
    let top = next.min(word.len().saturating_sub(2)) as i64;
    let mut k = top;
    while k > start as i64 {
        let ku = k as usize;
        k -= 1;
        if word[ku] != SOFT_HYPHEN {
            continue;
        }
        let blank =
            trim_space(&word[start..ku].iter().copied().filter(|&c| c != SOFT_HYPHEN).collect::<Vec<_>>()).is_empty();
        if blank {
            continue;
        }
        if hyphenated(ku) <= width {
            return Some(ku);
        }
    }
    None
}

/// nextCharacterBreak, for the flow's right to left text
pub fn next_character_break_at(word: &[u32], i: usize) -> usize {
    next_character_break(word, i)
}

fn next_character_break(word: &[u32], i: usize) -> usize {
    let mut ch = word[i];
    let mut i = i + 1;
    while is_leading_vowel(ch) && i < word.len() {
        ch = word[i];
        i += 1;
    }
    while i < word.len() && stays_with_previous(word[i]) {
        i += 1;
    }
    i
}

pub fn is_leading_vowel(ch: u32) -> bool {
    (0x0e40..=0x0e44).contains(&ch) || (0x0ec0..=0x0ec4).contains(&ch)
}

pub fn stays_with_previous(ch: u32) -> bool {
    if ch == 0x200c || ch == 0x200d {
        return true;
    }
    char::from_u32(ch).is_some_and(|c| {
        matches!(
            get_general_category(c),
            GeneralCategory::NonspacingMark | GeneralCategory::SpacingMark | GeneralCategory::EnclosingMark
        )
    }) || (0x0e2f..=0x0e3a).contains(&ch)
        || (0x0e45..=0x0e4e).contains(&ch)
        || (0x0eaf..=0x0ebc).contains(&ch)
        || (0x0ec6..=0x0ece).contains(&ch)
}

/// Chinese or Japanese: CJK Unified Ideographs (3400-4DBF, 4E00-9FFF,
/// F900-FAFF, 20000-3FFFF), Hiragana (3040-309F) or Katakana (30A0-30FF).
/// Such a line breaks between its characters. Korean is not counted, on
/// purpose: it has spaces between its words, and breaks at them, keeping
/// its words whole (keep-all), as Korean documents mostly do; its
/// decomposed letters (Hangul Jamo, 1100-11FF) too, which a break between
/// would split a syllable.
pub fn is_cjk(text: &[u32]) -> bool {
    is_cjk_chars(text.iter().copied())
}

/// is_cjk of the characters, as a string's, with no vector made of them
pub fn is_cjk_chars(text: impl Iterator<Item = u32>) -> bool {
    let (mut cjk, mut count) = (0usize, 0usize);
    for ch in text {
        count += 1;
        if is_chinese_or_japanese(ch) {
            cjk += 1;
        }
    }
    cjk > count / 2
}

/// A character is_cjk counts: a Han ideograph, or Hiragana or Katakana
pub fn is_chinese_or_japanese(ch: u32) -> bool {
    (0x4e00..=0x9fff).contains(&ch)
        || (0x3400..=0x4dbf).contains(&ch)
        || (0xf900..=0xfaff).contains(&ch)
        || (0x20000..=0x3ffff).contains(&ch)
        || (0x3040..=0x309f).contains(&ch)
        || (0x30a0..=0x30ff).contains(&ch)
}

const NOT_AT_LINE_START: &str = ")]},.:;!?、。，．・：；？！゛゜ヽヾゝゞ々〻ー‐゠–〜～）］｝」』】〕〉》〙〗〟’”｠»ぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶㇰㇱㇲㇳㇴㇵㇶㇷㇸㇹㇺㇻㇼㇽㇾㇿ";
const NOT_AT_LINE_END: &str = "([{（［｛「『【〔〈《〘〖〝‘“｟«";

fn in_set(set: &str, ch: u32) -> bool {
    char::from_u32(ch).is_some_and(|c| set.contains(c))
}

fn cannot_start_line(ch: u32) -> bool {
    in_set(NOT_AT_LINE_START, ch) || stays_with_previous(ch)
}

pub fn cjk_line_end(text: &[u32], next: u32) -> usize {
    let mut end = text.len();
    if cannot_start_line(next) {
        while end > 0 {
            end -= 1;
            if !cannot_start_line(text[end]) {
                break;
            }
        }
    }
    while end > 0 && in_set(NOT_AT_LINE_END, text[end - 1]) {
        end -= 1;
    }
    if end > 0
        && is_latin_word_character(text[end - 1])
        && ((end == text.len() && is_latin_word_character(next))
            || (end < text.len() && is_latin_word_character(text[end])))
    {
        let mut start = end;
        while start > 0 && is_latin_word_character(text[start - 1]) {
            start -= 1;
        }
        if start > 0 {
            end = start;
        }
    }
    if end == 0 { text.len() } else { end }
}

fn is_latin_word_character(ch: u32) -> bool {
    (0x30..=0x39).contains(&ch)
        || (0x41..=0x5a).contains(&ch)
        || (0x61..=0x7a).contains(&ch)
        || ((0xc0..=0x24f).contains(&ch) && ch != 0xd7 && ch != 0xf7)
}

pub fn concat(parts: &[&[u32]]) -> Vec<u32> {
    let mut out = Vec::with_capacity(parts.iter().map(|p| p.len()).sum());
    for p in parts {
        out.extend_from_slice(p);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // A sentence of the Constitution of Korea (article 10), and the same with
    // its syllables written as their letters, Hangul Jamo, as decomposed
    // (NFD) text has them
    const KOREAN: &str = "모든 국민은 인간으로서의 존엄과 가치를 가지며, 행복을 추구할 권리를 가진다.";

    fn decomposed(s: &str) -> Vec<u32> {
        let mut out = Vec::new();
        for c in s.chars().map(|c| c as u32) {
            if !(0xac00..=0xd7a3).contains(&c) {
                out.push(c);
                continue;
            }
            let i = c - 0xac00;
            out.push(0x1100 + i / 588);
            out.push(0x1161 + i % 588 / 28);
            if i % 28 != 0 {
                out.push(0x11a7 + i % 28);
            }
        }
        out
    }

    // Korean breaks at its spaces, its words whole, decomposed or not
    #[test]
    fn korean_breaks_at_its_spaces_keeping_its_words_whole() {
        let composed: Vec<u32> = KOREAN.chars().map(|c| c as u32).collect();
        for text in [composed.clone(), decomposed(KOREAN)] {
            assert!(!is_cjk(&text), "Korean is counted as Chinese or Japanese");
            let words: Vec<String> = String::from_iter(text.iter().filter_map(|&c| char::from_u32(c)))
                .split_whitespace()
                .map(String::from)
                .collect();
            for width in [100.0, 150.0, 200.0] {
                let lines = text_block_lines(&text, width, &|t: &[u32]| 5.0 * t.len() as f64, None);
                let got: Vec<String> = lines
                    .iter()
                    .flat_map(|l| {
                        String::from_iter(l.text.iter().filter_map(|&c| char::from_u32(c)))
                            .split_whitespace()
                            .map(String::from)
                            .collect::<Vec<_>>()
                    })
                    .collect();
                assert_eq!(got, words, "at {width}, a word is cut");
                if text == composed {
                    assert!(lines.len() >= 2, "at {width}, one line");
                }
            }
        }
        let japanese: Vec<u32> = "日本語の文書".chars().map(|c| c as u32).collect();
        let chinese: Vec<u32> = "中文文件".chars().map(|c| c as u32).collect();
        assert!(is_cjk(&japanese) && is_cjk(&chinese), "Japanese or Chinese is not counted");
    }

    // Korean written with U+3000 between its words breaks there as at its
    // spaces, its words whole; Japanese keeps U+3000 in its words
    #[test]
    fn korean_breaks_at_ideographic_spaces_keeping_its_words_whole() {
        let spaced: Vec<u32> = KOREAN.chars().map(|c| c as u32).collect();
        let wide: Vec<u32> = spaced.iter().map(|&c| if c == 0x20 { IDEOGRAPHIC_SPACE } else { c }).collect();
        assert_eq!(split_on_whitespace(&wide), split_on_whitespace(&spaced), "the words");
        let width = |t: &[u32]| 5.0 * t.len() as f64;
        for w in [100.0, 150.0, 200.0] {
            let got: Vec<Vec<u32>> = text_block_lines(&wide, w, &width, None).into_iter().map(|l| l.text).collect();
            let want: Vec<Vec<u32>> = text_block_lines(&spaced, w, &width, None).into_iter().map(|l| l.text).collect();
            assert_eq!(got, want, "at {w}, the lines");
            assert_eq!(cell_lines(&wide, w, &width), cell_lines(&spaced, w, &width), "at {w}, a cell's lines");
        }
        let name: Vec<u32> = "山田\u{3000}太郎".chars().map(|c| c as u32).collect();
        assert_eq!(split_on_whitespace(&name), vec![name.clone()], "a Japanese name is split");
    }

    // A Chinese or Japanese name in text that is mostly Latin keeps the U+3000
    // between its two parts, which is drawn as wide as a character; Korean in
    // such text still splits at it, as at a space
    #[test]
    fn a_japanese_name_in_latin_text_keeps_its_ideographic_space() {
        let runes = |s: &str| -> Vec<u32> { s.chars().map(|c| c as u32).collect() };
        let words = |s: &str| -> Vec<Vec<u32>> { s.split('|').map(runes).collect() };
        let cases = [
            (
                "Mr. \u{5c71}\u{7530}\u{3000}\u{592a}\u{90ce} and \u{ae40}\u{3000}\u{bbfc}\u{c900} met at\u{3000}noon.",
                "Mr.|\u{5c71}\u{7530}\u{3000}\u{592a}\u{90ce}|and|\u{ae40}|\u{bbfc}\u{c900}|met|at|noon.",
            ),
            // Two of them between the parts of the name stay too; one at the
            // end of the name, with no character after it, is a space
            (
                "Mr. \u{5c71}\u{7530}\u{3000}\u{3000}\u{592a}\u{90ce}\u{3000} called.",
                "Mr.|\u{5c71}\u{7530}\u{3000}\u{3000}\u{592a}\u{90ce}|called.",
            ),
        ];
        for (text, want) in cases {
            assert_eq!(split_on_whitespace(&runes(text)), words(want), "{text:?}");
        }
    }

    // A right to left word in a block with no room for text, a padding of half
    // its width or more, is a letter a line, and no empty line after them,
    // which made the block a line taller than Go's
    #[test]
    fn a_right_to_left_word_with_no_room_ends_with_its_last_letter() {
        let word: Vec<u32> = "مرحبا".chars().map(|c| c as u32).collect();
        let lines = text_block_lines(&word, 0.0, &|text: &[u32]| 10.0 * text.len() as f64, None);
        let letters: Vec<usize> = lines.iter().map(|line| line.text.len()).collect();
        assert_eq!(letters, vec![1; 5], "the lines' letters");
    }
}
