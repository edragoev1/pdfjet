//! Markdown read into blocks: headings of # and of a line of = or -,
//! paragraphs, fenced and indented code, quotes, lists ordered or not, loose
//! or tight, items of a task list, rules, tables of | with their alignments,
//! and an image alone in its paragraph. The indexes taken are in the spaces,
//! markers and other ASCII at the start of a line, where characters and
//! bytes count alike.

use crate::markup::is_text_space;
use crate::table::CellAlignment;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MarkdownKind {
    Heading,
    Paragraph,
    Code,
    Quote,
    List,
    Item,
    Rule,
    Table,
    Image,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MarkdownTask {
    None,
    Open,
    Done,
}

#[derive(Clone)]
pub struct MarkdownBlock {
    pub kind: MarkdownKind,
    pub level: i64,                     // Of a heading, 1 to 6
    pub text: String,                   // Of a heading or a paragraph, the code, or the alt text of an image
    pub source: String,                 // Of an image
    pub ordered: bool,                  // Of a list
    pub start: i64,                     // Of an ordered list
    pub loose: bool,                    // Of a list whose items are apart, with an empty line between them
    pub children: Vec<MarkdownBlock>,   // Of a quote, a list or an item
    pub rows: Vec<Vec<String>>,         // Of a table, the header row first
    pub alignments: Vec<CellAlignment>, // Of a table, of each column
    pub too_wide: bool,                 // Of a table of more than MAX_TABLE_COLUMNS, whose rows are not kept
    pub cells: usize,                   // Of a table, those of its rows, kept or not
    pub task: MarkdownTask,             // Of an item of a task list, whether it is checked
}

const MARKDOWN_MAX_DEPTH: usize = 32;
pub const MAX_TABLE_COLUMNS: usize = 64;
pub const MAX_TABLE_CELLS: usize = 100000;

fn new_block(kind: MarkdownKind) -> MarkdownBlock {
    MarkdownBlock {
        kind,
        level: 0,
        text: String::new(),
        source: String::new(),
        ordered: false,
        start: 1,
        loose: false,
        children: Vec::new(),
        rows: Vec::new(),
        alignments: Vec::new(),
        too_wide: false,
        cells: 0,
        task: MarkdownTask::None,
    }
}

/// The text with what is a space or less off both ends
fn trim_space(s: &str) -> &str {
    s.trim_matches(|c: char| (c as u32) <= 0x20)
}

/// The characters of the line from the index on
fn from(line: &str, index: usize) -> String {
    line.chars().skip(index).collect()
}

/// tableCells: the cells of the tables of the blocks, and whether one is too wide
pub fn table_cells(blocks: &[MarkdownBlock]) -> (usize, bool) {
    let mut cells = 0;
    let mut too_wide = false;
    for block in blocks {
        if block.kind == MarkdownKind::Table {
            cells += block.cells;
            too_wide = too_wide || block.too_wide;
        }
        let (inside, wide) = table_cells(&block.children);
        cells += inside;
        too_wide = too_wide || wide;
    }
    (cells, too_wide)
}

/// The marker of a list item: its indent, its kind (the marker's character,
/// or -1 for 1. and -2 for 1)), the column its text starts at, and its number
#[derive(Clone, Copy)]
struct ListMarker {
    kind: i64,
    column: usize,
    number: i64,
}

/// An opening fence: its character, length and indent
#[derive(Clone, Copy)]
struct Fence {
    ch: char,
    count: usize,
    indent: usize,
}

#[derive(Default)]
pub struct MarkdownParser {
    // The cells of the tables read, kept and not, shared by the parsers of
    // the quotes and the items in them
    table_cells: usize,
}

impl MarkdownParser {
    pub fn new() -> MarkdownParser {
        MarkdownParser { table_cells: 0 }
    }

    pub fn parse(&mut self, text: &str) -> Vec<MarkdownBlock> {
        let mut lines = Vec::new();
        let mut current = String::new();
        let mut chars = text.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch == '\n' || ch == '\r' {
                lines.push(expand_tabs(&current));
                current.clear();
                if ch == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
            } else {
                current.push(ch);
            }
        }
        lines.push(expand_tabs(&current));
        self.parse_blocks(&lines, 0)
    }

    fn parse_blocks(&mut self, lines: &[String], depth: usize) -> Vec<MarkdownBlock> {
        let mut blocks = Vec::new();
        let mut i = 0;
        while i < lines.len() {
            let line = &lines[i];
            if is_blank(line) {
                i += 1;
                continue;
            }
            if let Some(fence) = fence(line) {
                i = parse_fenced_code(lines, i, fence, &mut blocks);
            } else if atx_level(line) > 0 {
                let mut heading = new_block(MarkdownKind::Heading);
                heading.level = atx_level(line);
                heading.text = atx_text(line);
                blocks.push(heading);
                i += 1;
            } else if is_thematic_break(line) {
                blocks.push(new_block(MarkdownKind::Rule));
                i += 1;
            } else if depth < MARKDOWN_MAX_DEPTH && is_quote(line) {
                i = self.parse_quote(lines, i, depth, &mut blocks);
            } else if depth < MARKDOWN_MAX_DEPTH && list_marker(line).is_some() {
                i = self.parse_list(lines, i, depth, &mut blocks);
            } else if is_table_start(lines, i) {
                i = self.parse_table(lines, i, &mut blocks);
            } else if indent(line) >= 4 {
                i = parse_indented_code(lines, i, &mut blocks);
            } else {
                i = parse_paragraph(lines, i, &mut blocks);
            }
        }
        blocks
    }

    fn parse_quote(&mut self, lines: &[String], i: usize, depth: usize, blocks: &mut Vec<MarkdownBlock>) -> usize {
        let mut quoted: Vec<String> = Vec::new();
        let mut j = i;
        while j < lines.len() {
            let line = &lines[j];
            if is_quote(line) {
                quoted.push(strip_quote(line));
            } else if !is_blank(line) && quoted.last().is_some_and(|l| !is_blank(l)) && !interrupts(line) {
                quoted.push(line.clone());
            } else {
                break;
            }
            j += 1;
        }
        let mut quote = new_block(MarkdownKind::Quote);
        quote.children = self.parse_blocks(&quoted, depth + 1);
        blocks.push(quote);
        j
    }

    fn parse_list(
        &mut self,
        lines: &[String],
        from_line: usize,
        depth: usize,
        blocks: &mut Vec<MarkdownBlock>,
    ) -> usize {
        let mut i = from_line;
        let first = list_marker(&lines[i]).expect("a list marker");
        let mut list = new_block(MarkdownKind::List);
        list.ordered = first.kind < 0;
        list.start = if list.ordered { first.number } else { 1 };
        while i < lines.len() {
            let marker = match list_marker(&lines[i]) {
                Some(m) if m.kind == first.kind && !is_thematic_break(&lines[i]) => m,
                _ => break,
            };
            let column = marker.column;
            let line = &lines[i];
            let mut item_lines: Vec<String> =
                vec![if line.chars().count() > column { from(line, column) } else { String::new() }];
            let mut j = i + 1;
            while j < lines.len() {
                let next = &lines[j];
                let last = item_lines.last().unwrap();
                if is_blank(next) {
                    item_lines.push(String::new());
                } else if indent(next) >= column {
                    item_lines.push(from(next, column));
                } else if !is_blank(last) && !interrupts(next) && list_marker(next).is_none() {
                    item_lines.push(next.clone());
                } else {
                    break;
                }
                j += 1;
            }
            let mut blank_after = false;
            while item_lines.len() > 1 && item_lines.last().is_some_and(|l| l.is_empty()) {
                item_lines.pop();
                blank_after = true;
            }
            if item_lines.iter().any(|l| l.is_empty())
                || (blank_after && j < lines.len() && same_list(&lines[j], first))
            {
                list.loose = true;
            }
            let mut item = new_block(MarkdownKind::Item);
            let (task, text) = task_of(&item_lines[0]);
            item.task = task;
            item_lines[0] = text;
            item.children = self.parse_blocks(&item_lines, depth + 1);
            list.children.push(item);
            i = j;
        }
        blocks.push(list);
        i
    }

    fn parse_table(&mut self, lines: &[String], i: usize, blocks: &mut Vec<MarkdownBlock>) -> usize {
        let header = cells(&lines[i]);
        let delimiters = cells(&lines[i + 1]);
        let mut table = new_block(MarkdownKind::Table);
        for delimiter in &delimiters {
            let d = trim_space(delimiter);
            let left = d.starts_with(':');
            let right = d.ends_with(':');
            table.alignments.push(if left && right {
                CellAlignment::Center
            } else if right {
                CellAlignment::Right
            } else {
                CellAlignment::Left
            });
        }
        let columns = header.len();
        table.rows.push(header);
        table.too_wide = columns > MAX_TABLE_COLUMNS;
        table.cells = columns;
        self.table_cells += columns;
        let mut j = i + 2;
        while j < lines.len() && !is_blank(&lines[j]) && lines[j].contains('|') && !interrupts(&lines[j]) {
            table.cells += columns;
            self.table_cells += columns;
            if table.too_wide || self.table_cells > MAX_TABLE_CELLS {
                j += 1;
                continue;
            }
            let mut row = cells(&lines[j]);
            while row.len() < columns {
                row.push(String::new());
            }
            row.truncate(columns);
            table.rows.push(row);
            j += 1;
        }
        blocks.push(table);
        j
    }
}

/// expandTabs: each tab spaces to the next column of four, counted in
/// UTF-16 code units, two for a character above U+FFFF
fn expand_tabs(line: &str) -> String {
    if !line.contains('\t') {
        return line.to_string();
    }
    let mut buf = String::new();
    let mut length = 0usize;
    for ch in line.chars() {
        if ch == '\t' {
            loop {
                buf.push(' ');
                length += 1;
                if length.is_multiple_of(4) {
                    break;
                }
            }
        } else {
            buf.push(ch);
            length += if ch as u32 >= 0x10000 { 2 } else { 1 };
        }
    }
    buf
}

fn parse_fenced_code(lines: &[String], i: usize, fence: Fence, blocks: &mut Vec<MarkdownBlock>) -> usize {
    let mut code = String::new();
    let mut j = i + 1;
    while j < lines.len() {
        let line = &lines[j];
        if is_closing_fence(line, fence) {
            j += 1;
            break;
        }
        if !code.is_empty() || j > i + 1 {
            code.push('\n');
        }
        let strip = fence.indent.min(indent(line));
        code.push_str(&from(line, strip));
        j += 1;
    }
    let mut block = new_block(MarkdownKind::Code);
    block.text = code;
    blocks.push(block);
    j
}

fn parse_indented_code(lines: &[String], i: usize, blocks: &mut Vec<MarkdownBlock>) -> usize {
    let mut code: Vec<String> = Vec::new();
    let mut j = i;
    while j < lines.len() && (is_blank(&lines[j]) || indent(&lines[j]) >= 4) {
        let line = &lines[j];
        code.push(if is_blank(line) { String::new() } else { from(line, 4) });
        j += 1;
    }
    while code.last().is_some_and(|l| l.is_empty()) {
        code.pop();
    }
    let mut block = new_block(MarkdownKind::Code);
    block.text = code.join("\n");
    blocks.push(block);
    j
}

/// The markers are ASCII, so its bytes are read, not its characters: a
/// byte of a character past the first byte of ASCII is never one of them,
/// and up to there the bytes are the characters
fn task_of(line: &str) -> (MarkdownTask, String) {
    let b = line.as_bytes();
    let at = |i: usize| b.get(i).copied().unwrap_or(0);
    // Four characters of ASCII and one more: at least five UTF-16 units
    if line.len() < 5 || at(0) != b'[' || at(2) != b']' || (at(3) != b' ' && at(3) != b'\t') {
        return (MarkdownTask::None, line.to_string());
    }
    let text = &line[4..];
    if trim_space(text).is_empty() {
        return (MarkdownTask::None, line.to_string());
    }
    match at(1) {
        b' ' => (MarkdownTask::Open, text.to_string()),
        b'x' | b'X' => (MarkdownTask::Done, text.to_string()),
        _ => (MarkdownTask::None, line.to_string()),
    }
}

fn same_list(line: &str, first: ListMarker) -> bool {
    list_marker(line).is_some_and(|m| m.kind == first.kind)
}

fn is_table_start(lines: &[String], i: usize) -> bool {
    if i + 1 >= lines.len() || !lines[i].contains('|') || indent(&lines[i]) >= 4 {
        return false;
    }
    let delimiter_row = &lines[i + 1];
    if !delimiter_row.contains('-') || indent(delimiter_row) >= 4 {
        return false;
    }
    let delimiters = cells(delimiter_row);
    for delimiter in &delimiters {
        let d: Vec<char> = trim_space(delimiter).chars().collect();
        let from_index = if d.first() == Some(&':') { 1 } else { 0 };
        let mut to = d.len();
        if d.last() == Some(&':') && d.len() > from_index {
            to = d.len() - 1;
        }
        if to <= from_index {
            return false;
        }
        if d[from_index..to].iter().any(|&c| c != '-') {
            return false;
        }
    }
    cells(&lines[i]).len() == delimiters.len()
}

/// cells: the cells of a row of |, a \| a | of the cell, any other escape
/// kept for the inline Markdown of the cell
fn cells(line: &str) -> Vec<String> {
    let mut row = trim_space(line);
    if let Some(rest) = row.strip_prefix('|') {
        row = rest;
    }
    if row.ends_with('|') && !row.ends_with("\\|") {
        row = &row[..row.len() - 1];
    }
    let chars: Vec<char> = row.chars().collect();
    let mut out = Vec::new();
    let mut cell = String::new();
    let mut k = 0;
    while k < chars.len() {
        let ch = chars[k];
        if ch == '\\' && k + 1 < chars.len() {
            if chars[k + 1] != '|' {
                cell.push(ch);
            }
            cell.push(chars[k + 1]);
            k += 2;
            continue;
        } else if ch == '|' {
            out.push(trim_space(&cell).to_string());
            cell.clear();
        } else {
            cell.push(ch);
        }
        k += 1;
    }
    out.push(trim_space(&cell).to_string());
    out
}

fn parse_paragraph(lines: &[String], i: usize, blocks: &mut Vec<MarkdownBlock>) -> usize {
    let mut text: Vec<String> = Vec::new();
    let mut j = i;
    while j < lines.len() && !is_blank(&lines[j]) {
        let line = &lines[j];
        if j > i {
            let level = setext_level(line);
            if level > 0 {
                let mut heading = new_block(MarkdownKind::Heading);
                heading.level = level;
                heading.text = text.join("\n");
                blocks.push(heading);
                return j + 1;
            }
            if interrupts(line) || is_table_start(lines, j) {
                break;
            }
        }
        text.push(if line.ends_with("  ") { format!("{}  ", trim_space(line)) } else { trim_space(line).to_string() });
        j += 1;
    }
    if let Some(last) = text.last_mut() {
        *last = trim_space(last).to_string();
    }
    let paragraph = text.join("\n");
    if let Some(image) = image(&paragraph) {
        blocks.push(image);
    } else {
        let mut block = new_block(MarkdownKind::Paragraph);
        block.text = paragraph;
        blocks.push(block);
    }
    j
}

/// image: the block of an image alone in its paragraph, ![alt](source)
fn image(text: &str) -> Option<MarkdownBlock> {
    if !text.starts_with("![") || !text.ends_with(')') {
        return None;
    }
    let close = text.find("](")?;
    if text[2..].find(']').map(|k| k + 2) != Some(close) {
        return None;
    }
    let source = &text[close + 2..text.len() - 1];
    if source.is_empty() {
        return None;
    }
    if source.chars().any(|c| is_text_space(c as u32) || c == '(' || c == ')') {
        return None;
    }
    let mut block = new_block(MarkdownKind::Image);
    block.text = text[2..close].to_string();
    block.source = source.to_string();
    Some(block)
}

fn interrupts(line: &str) -> bool {
    if fence(line).is_some() || atx_level(line) > 0 || is_thematic_break(line) || is_quote(line) {
        return true;
    }
    match list_marker(line) {
        // The marker and the space after it are ASCII: its column a byte's
        Some(m) => !is_blank(&line[m.column.min(line.len())..]) && (m.kind >= 0 || m.number == 1),
        None => false,
    }
}

fn is_blank(line: &str) -> bool {
    trim_space(line).is_empty()
}

fn indent(line: &str) -> usize {
    line.bytes().take_while(|&b| b == b' ').count()
}

/// fence: the character, the length and the indent of an opening fence.
/// Read as bytes, as task_of reads its line: the markers are ASCII
fn fence(line: &str) -> Option<Fence> {
    let c = line.as_bytes();
    let n = indent(line);
    if n > 3 || n >= c.len() {
        return None;
    }
    let ch = c[n];
    if ch != b'`' && ch != b'~' {
        return None;
    }
    let mut count = 0;
    while n + count < c.len() && c[n + count] == ch {
        count += 1;
    }
    if count < 3 || (ch == b'`' && c[n + count..].contains(&b'`')) {
        return None;
    }
    Some(Fence { ch: ch as char, count, indent: n })
}

fn is_closing_fence(line: &str, fence: Fence) -> bool {
    let c = line.as_bytes();
    let n = indent(line);
    if n > 3 || !fence.ch.is_ascii() {
        return false;
    }
    let mut count = 0;
    while n + count < c.len() && c[n + count] == fence.ch as u8 {
        count += 1;
    }
    count >= fence.count && trim_space(&line[n + count..]).is_empty()
}

fn atx_level(line: &str) -> i64 {
    let c = line.as_bytes();
    let n = indent(line);
    if n > 3 {
        return 0;
    }
    let mut level = 0;
    while n + level < c.len() && c[n + level] == b'#' {
        level += 1;
    }
    if !(1..=6).contains(&level) {
        return 0;
    }
    let after = n + level;
    if after == c.len() || c[after] == b' ' { level as i64 } else { 0 }
}

fn atx_text(line: &str) -> String {
    let text = trim_space(line);
    let text = trim_space(text.trim_start_matches('#'));
    let end = text.trim_end_matches('#').len();
    if end == 0 || text.as_bytes()[end - 1] == b' ' {
        return trim_space(&text[..end]).to_string();
    }
    text.to_string()
}

fn is_thematic_break(line: &str) -> bool {
    if indent(line) > 3 {
        return false;
    }
    let mut mark = '\0';
    let mut count = 0;
    for ch in line.chars() {
        if ch == ' ' {
            continue;
        }
        if (ch != '*' && ch != '-' && ch != '_') || (mark != '\0' && ch != mark) {
            return false;
        }
        mark = ch;
        count += 1;
    }
    count >= 3
}

fn setext_level(line: &str) -> i64 {
    if indent(line) > 3 {
        return 0;
    }
    let text = trim_space(line);
    let Some(ch) = text.chars().next() else {
        return 0;
    };
    if ch != '=' && ch != '-' {
        return 0;
    }
    if text.chars().any(|c| c != ch) {
        return 0;
    }
    if ch == '=' { 1 } else { 2 }
}

fn is_quote(line: &str) -> bool {
    let n = indent(line);
    n <= 3 && line.as_bytes().get(n) == Some(&b'>')
}

fn strip_quote(line: &str) -> String {
    let mut n = indent(line) + 1;
    if line.as_bytes().get(n) == Some(&b' ') {
        n += 1;
    }
    line[n..].to_string()
}

/// listMarker: the kind (the marker's character, or -1 for 1. and -2 for
/// 1)), the column the text starts at, and the number
fn list_marker(line: &str) -> Option<ListMarker> {
    let c = line.as_bytes();
    let n = indent(line);
    if n > 3 || n >= c.len() {
        return None;
    }
    let ch = c[n];
    let end;
    let kind;
    let mut number = 0;
    if ch == b'-' || ch == b'+' || ch == b'*' {
        end = n + 1;
        kind = ch as i64;
    } else {
        let mut digits = 0;
        while n + digits < c.len() && digits < 10 && c[n + digits].is_ascii_digit() {
            digits += 1;
        }
        if digits == 0 || digits > 9 || n + digits >= c.len() {
            return None;
        }
        let delimiter = c[n + digits];
        if delimiter != b'.' && delimiter != b')' {
            return None;
        }
        number = line[n..n + digits].parse::<i64>().unwrap_or(0);
        end = n + digits + 1;
        kind = if delimiter == b'.' { -1 } else { -2 };
    }
    if end < c.len() && c[end] != b' ' {
        return None;
    }
    let mut spaces = 0;
    while end + spaces < c.len() && c[end + spaces] == b' ' {
        spaces += 1;
    }
    let mut column = end + 1;
    if (1..=4).contains(&spaces) && end + spaces < c.len() {
        column = end + spaces;
    }
    Some(ListMarker { kind, column, number })
}
