//! The inline Markdown of a paragraph made text lines: bold, italic and
//! strikethrough by their runs of * _ and ~, code by its backticks, links by
//! [text](url) and by a web address, and hard line breaks by two spaces, a
//! backslash or <br>, its text read as code points.

use std::collections::HashMap;

use crate::font::{Font, FontId};
use crate::page::TRANSPARENT;
use crate::paragraph::Paragraph;
use crate::text_line::TextLine;
use unicode_general_category::{GeneralCategory, get_general_category};

const MARKUP_BOLD: u32 = 1;
const MARKUP_ITALIC: u32 = 2;
const MARKUP_CODE: u32 = 4;
const MARKUP_STRIKE: u32 = 8;
const MARKUP_BREAK: u32 = 16; // A hard line break

/// color.Blue of pdfjet
const BLUE: i64 = 0x0000ff;

fn markup_entity(name: &str) -> Option<u32> {
    Some(match name {
        "amp" => 0x26,
        "lt" => 0x3c,
        "gt" => 0x3e,
        "quot" => 0x22,
        "apos" => 0x27,
        "nbsp" => 0xa0,
        "copy" => 0xa9,
        "reg" => 0xae,
        "trade" => 0x2122,
        "mdash" => 0x2014,
        "ndash" => 0x2013,
        "hellip" => 0x2026,
        "lsquo" => 0x2018,
        "rsquo" => 0x2019,
        "ldquo" => 0x201c,
        "rdquo" => 0x201d,
        "laquo" => 0xab,
        "raquo" => 0xbb,
        "bull" => 0x2022,
        "middot" => 0xb7,
        "deg" => 0xb0,
        "times" => 0xd7,
        "divide" => 0xf7,
        "plusmn" => 0xb1,
        "sect" => 0xa7,
        "para" => 0xb6,
        "euro" => 0x20ac,
        "pound" => 0xa3,
        "yen" => 0xa5,
        "cent" => 0xa2,
        "shy" => 0xad,
        _ => return None,
    })
}

/// White space: the Unicode categories Zs, Zl and Zp but for the no-break
/// spaces, and tab, line feed, vertical tab, form feed, carriage return and
/// U+001C to U+001F
pub fn is_text_space(r: u32) -> bool {
    if (0x09..=0x0d).contains(&r) || (0x1c..=0x1f).contains(&r) {
        return true;
    }
    if r == 0x00a0 || r == 0x2007 || r == 0x202f {
        return false;
    }
    char::from_u32(r).is_some_and(|c| {
        matches!(
            get_general_category(c),
            GeneralCategory::SpaceSeparator | GeneralCategory::LineSeparator | GeneralCategory::ParagraphSeparator
        )
    })
}

pub fn is_ascii_punctuation(ch: u32) -> bool {
    (0x21..=0x2f).contains(&ch)
        || (0x3a..=0x40).contains(&ch)
        || (0x5b..=0x60).contains(&ch)
        || (0x7b..=0x7e).contains(&ch)
}

/// The text with the characters of a space or less off its ends
pub fn trim_ascii_space(s: &str) -> &str {
    s.trim_matches(|c: char| (c as u32) <= 0x20)
}

pub(crate) fn str_of(runes: &[u32]) -> String {
    // ASCII, most text, a byte a character (23 December 2026: a frame
    // makes the text of each word it draws)
    if runes.iter().all(|&r| r < 0x80) {
        return runes.iter().map(|&r| char::from(r as u8)).collect();
    }
    runes.iter().map(|&r| char::from_u32(r).unwrap_or('\u{fffd}')).collect()
}

pub(crate) fn runes_of(text: &str) -> Vec<u32> {
    crate::font::runes_of(text)
}

fn markup_line_feeds(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

#[derive(Clone)]
struct MarkupNode {
    text: String,
    flags: u32,
    link: String,
    run: bool,
    ch: u32,
    index: usize,
    count: usize,
    can_open: bool,
    can_close: bool,
    opens: Option<[i64; 3]>,
    closes: Option<[i64; 3]>,
}

fn node(text: String, flags: u32, link: &str) -> MarkupNode {
    MarkupNode {
        text,
        flags,
        link: link.into(),
        run: false,
        ch: 0,
        index: 0,
        count: 0,
        can_open: false,
        can_close: false,
        opens: None,
        closes: None,
    }
}

/// A font of the markup and its size, as a TextLine of it is made at
#[derive(Clone, Copy)]
pub struct SizedFont {
    pub id: FontId,
    pub size: f64,
}

impl SizedFont {
    pub fn of(fonts: &[Font], id: FontId) -> SizedFont {
        SizedFont { id, size: fonts[id].size }
    }
}

pub struct Markup {
    link_color: i64,
    link_underline: bool,
    regular: SizedFont,
    bold: SizedFont,
    italic: SizedFont,
    bold_italic: SizedFont,
    code: SizedFont,
}

impl Markup {
    pub fn new(
        regular: SizedFont,
        bold: SizedFont,
        italic: SizedFont,
        bold_italic: SizedFont,
        code: SizedFont,
    ) -> Markup {
        Markup { link_color: BLUE, link_underline: true, regular, bold, italic, bold_italic, code }
    }

    pub fn set_link_color(&mut self, link_color: i64) {
        if link_color != TRANSPARENT {
            self.link_color = link_color;
        }
    }

    pub fn set_link_underline(&mut self, underline: bool) {
        self.link_underline = underline;
    }

    /// Paragraph: the text lines of a paragraph of the markup, a run of text
    /// lines each of one font and link
    pub fn paragraph(&self, text: &str) -> Paragraph {
        let mut parser = MarkupParser::new(runes_of(&markup_line_feeds(text)));
        let end = parser.trailing_break();
        if end < parser.text.len() {
            parser = MarkupParser::new(parser.text[..end].to_vec());
        }
        let n = parser.text.len();
        let mut nodes = Vec::new();
        parser.parse(0, n, "", &mut nodes);
        let mut paragraph = Paragraph::new();
        let mut buf = String::new();
        let mut flags = 0;
        let mut link = String::new();
        let mut joined = false;
        for n in &nodes {
            if n.flags & MARKUP_BREAK != 0 {
                if !buf.is_empty() {
                    self.add_run(&mut paragraph, &buf, flags, &link, joined);
                    buf.clear();
                }
                if let Some(last) = paragraph.lines.last_mut() {
                    last.line_breaks += 1;
                }
                joined = false;
                continue;
            }
            if !buf.is_empty() && (n.flags != flags || n.link != link) {
                joined = self.add_run(&mut paragraph, &buf, flags, &link, joined);
                buf.clear();
            }
            flags = n.flags;
            link = n.link.clone();
            buf.push_str(&n.text);
        }
        if !buf.is_empty() {
            self.add_run(&mut paragraph, &buf, flags, &link, joined);
        }
        paragraph
    }

    fn add_run(&self, paragraph: &mut Paragraph, text: &str, flags: u32, link: &str, joined: bool) -> bool {
        if trim_ascii_space(text).is_empty() {
            return false;
        }
        let mut font = self.regular;
        if flags & MARKUP_CODE != 0 {
            font = self.code;
        } else if flags & MARKUP_BOLD != 0 && flags & MARKUP_ITALIC != 0 {
            font = self.bold_italic;
        } else if flags & MARKUP_BOLD != 0 {
            font = self.bold;
        } else if flags & MARKUP_ITALIC != 0 {
            font = self.italic;
        }
        let mut line = TextLine::new(font.id, font.size, text);
        line.keep_spaces = flags & MARKUP_CODE != 0;
        if flags & MARKUP_STRIKE != 0 {
            line.strikeout = true;
        }
        if !link.is_empty() {
            line.uri = link.into();
            line.set_text_color(self.link_color);
            line.set_decoration_color(self.link_color);
            line.underline = self.link_underline;
        }
        if joined {
            paragraph.add_joined(line);
        } else {
            paragraph.add(line);
        }
        true
    }
}

/// A run of the markup, for PDFjet's JSON: its text, as written but for
/// its markers, and what it is; a hard line break a line feed at the end of
/// the run before it
pub struct MarkupRun {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub strike: bool,
    pub link: String,
}

/// The runs of a paragraph of the markup, read as Markup::paragraph reads
/// it, each of one look and link, struck through or not
pub fn markup_runs(text: &str) -> Vec<MarkupRun> {
    let mut parser = MarkupParser::new(runes_of(&markup_line_feeds(text)));
    let end = parser.trailing_break();
    if end < parser.text.len() {
        parser = MarkupParser::new(parser.text[..end].to_vec());
    }
    let n = parser.text.len();
    let mut nodes = Vec::new();
    parser.parse(0, n, "", &mut nodes);
    let mut runs: Vec<MarkupRun> = Vec::new();
    for node in &nodes {
        if node.flags & MARKUP_BREAK != 0 {
            match runs.last_mut() {
                Some(last) => last.text.push('\n'),
                None => continue,
            }
            continue;
        }
        let (bold, italic, code) =
            (node.flags & MARKUP_BOLD != 0, node.flags & MARKUP_ITALIC != 0, node.flags & MARKUP_CODE != 0);
        let strike = node.flags & MARKUP_STRIKE != 0;
        match runs.last_mut() {
            Some(last)
                if last.bold == bold
                    && last.italic == italic
                    && last.code == code
                    && last.strike == strike
                    && last.link == node.link
                    && !last.text.ends_with('\n') =>
            {
                last.text.push_str(&node.text)
            }
            _ => runs.push(MarkupRun { text: node.text.clone(), bold, italic, code, strike, link: node.link.clone() }),
        }
    }
    runs
}

struct MarkupParser {
    text: Vec<u32>,
    closing_bracket: Vec<i64>,
    closing_parenthesis: Vec<i64>,
    next_space: Vec<usize>,
    backtick_runs: HashMap<usize, Vec<usize>>,
    backtick_cursor: HashMap<usize, usize>,
}

impl MarkupParser {
    fn new(text: Vec<u32>) -> MarkupParser {
        let n = text.len();
        let mut closing_bracket = vec![-1i64; n];
        let mut open: Vec<usize> = Vec::new();
        let mut i = 0;
        while i < n {
            let ch = text[i];
            if ch == 0x5c && i + 1 < n {
                i += 1;
            } else if ch == 0x5b {
                open.push(i);
            } else if ch == 0x5d
                && let Some(o) = open.pop()
            {
                closing_bracket[o] = i as i64;
            }
            i += 1;
        }
        let mut closing_parenthesis = vec![-1i64; n];
        open.clear();
        for (i, &ch) in text.iter().enumerate() {
            if ch == 0x28 {
                open.push(i);
            } else if ch == 0x29
                && let Some(o) = open.pop()
            {
                closing_parenthesis[o] = i as i64;
            }
        }
        let mut next_space = vec![0usize; n + 1];
        next_space[n] = n;
        for i in (0..n).rev() {
            next_space[i] = if is_text_space(text[i]) { i } else { next_space[i + 1] };
        }
        let mut backtick_runs: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut backtick_cursor: HashMap<usize, usize> = HashMap::new();
        let mut i = 0;
        while i < n {
            if text[i] == 0x5c && i + 1 < n && text[i + 1] != 0x60 {
                i += 2;
            } else if text[i] == 0x60 {
                let start = i;
                while i < n && text[i] == 0x60 {
                    i += 1;
                }
                let length = i - start;
                backtick_runs.entry(length).or_insert_with(|| {
                    backtick_cursor.insert(length, 0);
                    Vec::new()
                });
                backtick_runs.get_mut(&length).unwrap().push(start);
            } else {
                i += 1;
            }
        }
        MarkupParser { text, closing_bracket, closing_parenthesis, next_space, backtick_runs, backtick_cursor }
    }

    fn parse(&mut self, start: usize, end: usize, link: &str, nodes: &mut Vec<MarkupNode>) {
        let first = nodes.len();
        let mut buf: Vec<u32> = Vec::new();
        let mut spaces = 0usize;
        let mut space_end = start;
        let mut i = start;
        fn flush(buf: &mut Vec<u32>, nodes: &mut Vec<MarkupNode>, link: &str) {
            if !buf.is_empty() {
                nodes.push(node(str_of(buf), 0, link));
                buf.clear();
            }
        }
        while i < end {
            let ch = self.text[i];
            let break_end = self.break_end(i, end);
            if break_end > i || ch == 0x0a {
                if ch == 0x5c && self.only_space_from(break_end) {
                    buf.push(ch);
                    i = end;
                    continue;
                }
                if ch == 0x0a && space_end == i {
                    let keep = buf.len().saturating_sub(spaces);
                    buf.truncate(keep);
                }
                spaces = 0;
                if break_end > i {
                    flush(&mut buf, nodes, link);
                    nodes.push(node(String::new(), MARKUP_BREAK, link));
                    i = break_end;
                } else {
                    if !buf.is_empty() || nodes.last().is_some_and(|n| n.flags & MARKUP_BREAK == 0) {
                        buf.push(0x20);
                        spaces = 1;
                    }
                    i += 1;
                }
                if self.text[i - 1] == 0x0a {
                    i = self.line_start(i, end);
                    space_end = i;
                }
                continue;
            }
            let (code, entity_end) = self.entity(i, end);
            if entity_end > i {
                buf.push(code);
                i = entity_end;
            } else if ch == 0x5c && i + 1 < end && is_ascii_punctuation(self.text[i + 1]) {
                buf.push(self.text[i + 1]);
                i += 2;
            } else if ch == 0x60 {
                let mut length = 1;
                while i + length < end && self.text[i + length] == 0x60 {
                    length += 1;
                }
                let close = self.closing_backticks(length, i + length, end);
                match close {
                    None => {
                        buf.extend_from_slice(&self.text[i..i + length]);
                        i += length;
                    }
                    Some(close) => {
                        flush(&mut buf, nodes, link);
                        nodes.push(node(markup_code_text(&self.text[i + length..close]), MARKUP_CODE, link));
                        i = close + length;
                    }
                }
            } else if ch == 0x2a || ch == 0x5f || ch == 0x7e {
                let mut length = 1;
                while i + length < end && self.text[i + length] == ch {
                    length += 1;
                }
                if ch == 0x7e && length != 2 {
                    buf.extend_from_slice(&self.text[i..i + length]);
                    i += length;
                    continue;
                }
                flush(&mut buf, nodes, link);
                let mut run = node(String::new(), 0, link);
                run.run = true;
                run.ch = ch;
                run.index = nodes.len();
                run.count = length;
                let left = i + length < end && !is_text_space(self.text[i + length]);
                let right = i > start && !is_text_space(self.text[i - 1]);
                run.can_open = left;
                run.can_close = right;
                if ch == 0x5f {
                    run.can_open = left && (!right || is_ascii_punctuation(self.text[i - 1]));
                    run.can_close = right && (!left || is_ascii_punctuation(self.text[i + length]));
                }
                nodes.push(run);
                i += length;
            } else {
                let url_end = self.autolink_end(i, start, end, link);
                if url_end > i {
                    flush(&mut buf, nodes, link);
                    let url = if ch == 0x3c {
                        str_of(&self.text[i + 1..url_end - 1])
                    } else {
                        str_of(&self.text[i..url_end])
                    };
                    let url_link = url.clone();
                    nodes.push(node(url, 0, &url_link));
                    i = url_end;
                } else if ch == 0x5b && link.is_empty() && self.is_link(i, end) {
                    let close = self.closing_bracket[i] as usize;
                    let link_end = self.closing_parenthesis[close + 1] as usize;
                    flush(&mut buf, nodes, link);
                    let decoded = self.decoded(close + 2, link_end);
                    self.parse(i + 1, close, &decoded, nodes);
                    i = link_end + 1;
                } else {
                    if ch == 0x20 || ch == 0x09 {
                        if space_end != i {
                            spaces = 0;
                        }
                        spaces += 1;
                        space_end = i + 1;
                    }
                    buf.push(if is_text_space(ch) { 0x20 } else { ch });
                    i += 1;
                }
            }
        }
        flush(&mut buf, nodes, link);
        markup_match_emphasis(nodes, first);
    }

    fn trailing_break(&self) -> usize {
        let n = self.text.len();
        let mut start = n;
        while start > 0 && is_text_space(self.text[start - 1]) {
            start -= 1;
        }
        for i in start..n {
            if self.break_end(i, n) > i {
                return start;
            }
        }
        n
    }

    fn only_space_from(&self, from: usize) -> bool {
        self.text[from.min(self.text.len())..].iter().all(|&c| is_text_space(c))
    }

    fn line_start(&self, from: usize, end: usize) -> usize {
        let mut i = from;
        while i < end && (self.text[i] == 0x20 || self.text[i] == 0x09) {
            i += 1;
        }
        i
    }

    fn break_end(&self, i: usize, end: usize) -> usize {
        let text = &self.text;
        let ch = text[i];
        if ch == 0x0a && i >= 2 && text[i - 1] == 0x20 && text[i - 2] == 0x20 {
            return i + 1;
        }
        if ch == 0x5c && i + 1 < end && text[i + 1] == 0x0a {
            return i + 2;
        }
        if ch == 0x3c
            && i + 3 < end
            && (text[i + 1] == 0x62 || text[i + 1] == 0x42)
            && (text[i + 2] == 0x72 || text[i + 2] == 0x52)
        {
            let mut j = i + 3;
            while j < end && text[j] == 0x20 {
                j += 1;
            }
            if j < end && text[j] == 0x2f {
                j += 1;
            }
            if j < end && text[j] == 0x3e {
                return j + 1;
            }
        }
        i
    }

    fn entity(&self, i: usize, end: usize) -> (u32, usize) {
        let text = &self.text;
        if text[i] != 0x26 {
            return (0, i);
        }
        let mut semicolon = None;
        let mut j = i + 1;
        while j < end && j <= i + 10 {
            if text[j] == 0x3b {
                semicolon = Some(j);
                break;
            }
            j += 1;
        }
        let Some(semicolon) = semicolon else {
            return (0, i);
        };
        let name = &text[i + 1..semicolon];
        if let Some(code) = markup_entity(&str_of(name)) {
            return (code, semicolon + 1);
        }
        if name.len() < 2 || name[0] != 0x23 {
            return (0, i);
        }
        let hex = name[1] == 0x78 || name[1] == 0x58;
        let (digits, max_digits, base) = if hex { (&name[2..], 6, 16u32) } else { (&name[1..], 7, 10u32) };
        if digits.is_empty() || digits.len() > max_digits {
            return (0, i);
        }
        let mut value: u32 = 0;
        for &ch in digits {
            let Some(digit) = markup_ascii_digit(ch, hex) else {
                return (0, i);
            };
            value = value * base + digit;
        }
        if value == 0 || value > 0x10ffff || (0xd800..=0xdfff).contains(&value) {
            return (0, i);
        }
        if value < 0x20 || (0x7f..=0x9f).contains(&value) {
            value = 0x20; // A control character is a space: &#10; broke the line of a table cell
        }
        (value, semicolon + 1)
    }

    fn decoded(&self, start: usize, end: usize) -> String {
        let mut out = Vec::new();
        let mut i = start;
        while i < end {
            let (code, next) = self.entity(i, end);
            if next > i {
                out.push(code);
                i = next;
            } else {
                out.push(self.text[i]);
                i += 1;
            }
        }
        str_of(&out)
    }

    fn is_link(&self, i: usize, end: usize) -> bool {
        let close = self.closing_bracket[i];
        if close == -1 || close as usize + 1 >= end || self.text[close as usize + 1] != 0x28 {
            return false;
        }
        let close = close as usize;
        let url_end = self.closing_parenthesis[close + 1];
        url_end >= 0
            && (url_end as usize) < end
            && url_end as usize > close + 2
            && self.next_space[close + 2] > url_end as usize
    }

    fn autolink_end(&self, i: usize, start: usize, end: usize, link: &str) -> usize {
        let text = &self.text;
        if !link.is_empty() || (text[i] != 0x3c && text[i] != 0x68 && text[i] != 0x48) {
            return i;
        }
        let mut from = i;
        if text[i] == 0x3c {
            from = i + 1;
        } else if i > start && !is_text_space(text[i - 1]) && !matches!(text[i - 1], 0x28 | 0x2a | 0x5f | 0x7e) {
            return i;
        }
        let Some(host) = markup_scheme_end(text, from, end) else {
            return i;
        };
        if host >= end || !markup_is_host_char(text[host]) {
            return i;
        }
        let mut j = host;
        while j < end && !is_text_space(text[j]) && text[j] != 0x3c && text[j] != 0x3e {
            j += 1;
        }
        if text[i] == 0x3c {
            return if j < end && text[j] == 0x3e { j + 1 } else { i };
        }
        let span = &text[from..j];
        let opening = span.iter().filter(|&&c| c == 0x28).count();
        let mut closing = span.iter().filter(|&&c| c == 0x29).count();
        while j > host {
            let last = text[j - 1];
            if matches!(last, 0x3f | 0x21 | 0x2e | 0x2c | 0x3a | 0x2a | 0x5f | 0x7e) {
                j -= 1;
            } else if last == 0x29 && opening < closing {
                j -= 1;
                closing -= 1;
            } else {
                break;
            }
        }
        if j == host { i } else { j }
    }

    fn closing_backticks(&mut self, length: usize, from: usize, end: usize) -> Option<usize> {
        let runs = self.backtick_runs.get(&length)?;
        let mut cursor = *self.backtick_cursor.get(&length).unwrap_or(&0);
        while cursor < runs.len() && runs[cursor] < from {
            cursor += 1;
        }
        let found = if cursor < runs.len() && runs[cursor] + length <= end { Some(runs[cursor]) } else { None };
        self.backtick_cursor.insert(length, cursor);
        found
    }
}

fn markup_ascii_digit(ch: u32, hex: bool) -> Option<u32> {
    if (0x30..=0x39).contains(&ch) {
        return Some(ch - 0x30);
    }
    if hex && (0x61..=0x66).contains(&ch) {
        return Some(ch - 0x61 + 10);
    }
    if hex && (0x41..=0x46).contains(&ch) {
        return Some(ch - 0x41 + 10);
    }
    None
}

fn markup_scheme_end(text: &[u32], i: usize, end: usize) -> Option<usize> {
    for scheme in ["https://", "http://"] {
        let n = scheme.len();
        if i + n > end {
            continue;
        }
        let bytes = scheme.as_bytes();
        let mut k = 0;
        while k < n {
            let mut ch = text[i + k];
            if (0x41..=0x5a).contains(&ch) {
                ch += 0x20;
            }
            if ch != bytes[k] as u32 {
                break;
            }
            k += 1;
        }
        if k == n {
            return Some(i + n);
        }
    }
    None
}

fn markup_is_host_char(ch: u32) -> bool {
    (0x61..=0x7a).contains(&ch) || (0x41..=0x5a).contains(&ch) || (0x30..=0x39).contains(&ch) || ch > 0x7f
}

fn markup_code_text(code_in: &[u32]) -> String {
    let mut code: Vec<u32> = code_in.iter().map(|&ch| if ch == 0x0a { 0x20 } else { ch }).collect();
    if code.len() >= 2
        && code[0] == 0x20
        && code[code.len() - 1] == 0x20
        && !trim_ascii_space(&str_of(&code)).is_empty()
    {
        code = code[1..code.len() - 1].to_vec();
    }
    str_of(&code)
}

fn markup_add(levels: Option<[i64; 3]>, flag: u32) -> [i64; 3] {
    let mut out = levels.unwrap_or([0, 0, 0]);
    if flag == MARKUP_BOLD {
        out[0] += 1;
    } else if flag == MARKUP_ITALIC {
        out[1] += 1;
    } else {
        out[2] += 1;
    }
    out
}

fn markup_level(levels: &Option<[i64; 3]>, k: usize) -> i64 {
    levels.map_or(0, |l| l[k])
}

fn markup_emphasis(levels: &[i64; 3]) -> u32 {
    let mut flags = 0;
    if levels[0] > 0 {
        flags |= MARKUP_BOLD;
    }
    if levels[1] > 0 {
        flags |= MARKUP_ITALIC;
    }
    if levels[2] > 0 {
        flags |= MARKUP_STRIKE;
    }
    flags
}

/// The openers are indexes into nodes
fn markup_drop_after(openers: &mut Vec<usize>, nodes: &[MarkupNode], index: usize) {
    while openers.last().is_some_and(|&o| nodes[o].index > index) {
        openers.pop();
    }
}

fn markup_match_emphasis(nodes: &mut [MarkupNode], first: usize) {
    let mut stars: Vec<usize> = Vec::new();
    let mut underscores: Vec<usize> = Vec::new();
    let mut tildes: Vec<usize> = Vec::new();
    for i in first..nodes.len() {
        if !nodes[i].run {
            continue;
        }
        if nodes[i].ch == 0x7e {
            if nodes[i].can_close
                && let Some(opener) = tildes.pop()
            {
                let index = nodes[opener].index;
                markup_drop_after(&mut stars, nodes, index);
                markup_drop_after(&mut underscores, nodes, index);
                nodes[opener].opens = Some(markup_add(nodes[opener].opens, MARKUP_STRIKE));
                nodes[i].closes = Some(markup_add(nodes[i].closes, MARKUP_STRIKE));
                nodes[opener].count = 0;
                nodes[i].count = 0;
            }
            if nodes[i].count > 0 && nodes[i].can_open {
                tildes.push(i);
            }
            continue;
        }
        let underscore = nodes[i].ch == 0x5f;
        if nodes[i].can_close {
            loop {
                let own = if underscore { &underscores } else { &stars };
                if nodes[i].count == 0 || own.is_empty() {
                    break;
                }
                let opener = *own.last().unwrap();
                let index = nodes[opener].index;
                if underscore {
                    markup_drop_after(&mut stars, nodes, index);
                } else {
                    markup_drop_after(&mut underscores, nodes, index);
                }
                markup_drop_after(&mut tildes, nodes, index);
                let using = if nodes[i].count >= 2 && nodes[opener].count >= 2 { 2 } else { 1 };
                let flag = if using == 2 { MARKUP_BOLD } else { MARKUP_ITALIC };
                nodes[opener].opens = Some(markup_add(nodes[opener].opens, flag));
                nodes[i].closes = Some(markup_add(nodes[i].closes, flag));
                nodes[opener].count -= using;
                nodes[i].count -= using;
                if nodes[opener].count == 0 {
                    if underscore {
                        underscores.pop();
                    } else {
                        stars.pop();
                    }
                }
            }
        }
        if nodes[i].count > 0 && nodes[i].can_open {
            if underscore {
                underscores.push(i);
            } else {
                stars.push(i);
            }
        }
    }
    let mut levels = [0i64; 3];
    for n in nodes.iter_mut().skip(first) {
        if n.run {
            for (k, level) in levels.iter_mut().enumerate() {
                *level -= markup_level(&n.closes, k);
            }
            n.text = char::from_u32(n.ch).map_or(String::new(), |c| c.to_string().repeat(n.count));
            n.run = false;
            n.flags = markup_emphasis(&levels);
            for (k, level) in levels.iter_mut().enumerate() {
                *level += markup_level(&n.opens, k);
            }
        } else {
            n.flags |= markup_emphasis(&levels);
        }
    }
}
