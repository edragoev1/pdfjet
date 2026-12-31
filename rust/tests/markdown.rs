//! MarkdownParser and Markup against a reference: the blocks of each file
//! of testdata/markdown, and the text lines of each text in them, as
//! a reference implementation printed them into testdata/markdown_dump.txt.

use pdfjet::markdown_parser::{MarkdownBlock, MarkdownKind, MarkdownParser, MarkdownTask};
use pdfjet::markup::{Markup, SizedFont};
use pdfjet::table::CellAlignment;

fn j(s: &str) -> String {
    serde_json::to_string(s).unwrap()
}

fn kind(k: MarkdownKind) -> &'static str {
    match k {
        MarkdownKind::Heading => "heading",
        MarkdownKind::Paragraph => "paragraph",
        MarkdownKind::Code => "code",
        MarkdownKind::Quote => "quote",
        MarkdownKind::List => "list",
        MarkdownKind::Item => "item",
        MarkdownKind::Rule => "rule",
        MarkdownKind::Table => "table",
        MarkdownKind::Image => "image",
    }
}

fn task(t: MarkdownTask) -> &'static str {
    match t {
        MarkdownTask::None => "none",
        MarkdownTask::Open => "open",
        MarkdownTask::Done => "done",
    }
}

fn markup() -> Markup {
    let f = |i: usize| SizedFont { id: i, size: 11.0 + i as f64 };
    Markup::new(f(0), f(1), f(2), f(3), f(4))
}

fn dump_markup(m: &Markup, text: &str, out: &mut Vec<String>) {
    let p = m.paragraph(text);
    out.push(format!("M {} {}", j(text), j(&p.text())));
    for (i, l) in p.lines.iter().enumerate() {
        let color = format!("[{},{},{}]", l.text_color[0], l.text_color[1], l.text_color[2]);
        out.push(format!(
            "L {} {} {} {} {} {} {} {} {} {}",
            l.font,
            l.font_size,
            j(&l.text),
            l.underline,
            l.strikeout,
            j(&l.uri),
            l.keep_spaces,
            l.line_breaks,
            p.joins_previous(i),
            color
        ));
    }
}

fn dump(m: &Markup, blocks: &[MarkdownBlock], depth: usize, out: &mut Vec<String>) {
    for b in blocks {
        out.push(format!(
            "B {} {} {} {} {} {} {} {} {} {} {}",
            depth,
            kind(b.kind),
            b.level,
            b.ordered,
            b.start,
            b.loose,
            task(b.task),
            b.too_wide,
            b.cells,
            j(&b.text),
            j(&b.source)
        ));
        if b.kind == MarkdownKind::Table {
            let a: Vec<String> = b
                .alignments
                .iter()
                .map(|a| {
                    j(match a {
                        CellAlignment::Left => "left",
                        CellAlignment::Center => "center",
                        CellAlignment::Right => "right",
                    })
                })
                .collect();
            out.push(format!("A [{}]", a.join(",")));
            for row in &b.rows {
                out.push(format!("R {}", serde_json::to_string(row).unwrap()));
                for cell in row {
                    dump_markup(m, cell, out);
                }
            }
        }
        if matches!(b.kind, MarkdownKind::Heading | MarkdownKind::Paragraph | MarkdownKind::Image) {
            dump_markup(m, &b.text, out);
        }
        dump(m, &b.children, depth + 1, out);
    }
}

#[test]
fn markdown_as_typescript() {
    let expected = std::fs::read_to_string("testdata/markdown_dump.txt").unwrap();
    let dir = std::path::Path::new("testdata/markdown");
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".md"))
        .collect();
    names.sort();
    let m = markup();
    let mut out = Vec::new();
    for name in names {
        out.push(format!("F {name}"));
        let text = std::fs::read_to_string(dir.join(&name)).unwrap();
        dump(&m, &MarkdownParser::new().parse(&text), 0, &mut out);
    }
    let expected: Vec<&str> = expected.lines().collect();
    for (i, (got, want)) in out.iter().zip(expected.iter()).enumerate() {
        assert_eq!(got, want, "line {}", i + 1);
    }
    assert_eq!(out.len(), expected.len(), "number of lines");
}
