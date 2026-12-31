//! A novel in two columns, in instances of a variable font, Example_17 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_17
use pdfjet::page::Page;
use pdfjet::paragraph::{Paragraph, ParagraphAlignment};
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::text_frame::TextFrame;
use pdfjet::text_line::TextLine;
use pdfjet::varfont::VariableFont;

const SIZE: (f64, f64) = (792.0, 612.0);

fn variable_font(style: &str) -> VariableFont {
    let file = format!("examples/fonts/SourceSerif4/SourceSerif4Variable-{style}.otf");
    VariableFont::new(&std::fs::read(file).unwrap()).unwrap()
}

/// The instance at the weight and the optical size, with its ligatures, and
/// pairs such as "Te" and "Yo" drawn closer, as the designer spaced them
fn add_font(pdf: &mut Pdf, font: &VariableFont, weight: f32, optical_size: f32) -> usize {
    let id = pdf.add_font(font.instance(&[("wght", weight), ("opsz", optical_size)]).unwrap()).unwrap();
    pdf.fonts[id].set_ligatures(true);
    pdf.fonts[id].set_kern_pairs(true);
    id
}

fn centered(font: usize, size: f64, text: &str, tag: &str) -> Paragraph {
    let mut paragraph = Paragraph::new();
    paragraph.add(TextLine::new(font, size, text));
    paragraph.set_text_alignment(ParagraphAlignment::Center);
    paragraph.set_structure_type(tag);
    paragraph
}

/// The text, in which _underscores_ mark the words in italics. A word in
/// italics is set in italics whole, with the punctuation around it, since a
/// paragraph puts a space between its text lines
fn paragraph(text: &str, regular: usize, italic: usize) -> Paragraph {
    let mut runs: Vec<(usize, String)> = Vec::new();
    let mut in_italic = false;
    for word in text.split(' ') {
        let font = if in_italic || word.contains('_') { italic } else { regular };
        in_italic ^= word.matches('_').count() % 2 == 1;
        let word = word.replace('_', "");
        match runs.last_mut() {
            Some(run) if run.0 == font => run.1 += &format!(" {word}"),
            _ => runs.push((font, word)),
        }
    }
    let mut paragraph = Paragraph::new();
    paragraph.set_text_alignment(ParagraphAlignment::Left);
    for (font, run) in runs {
        paragraph.add(TextLine::new(font, 14.0, &run));
    }
    paragraph
}

/// The pages, and the column the last chapter ended in
struct Book {
    pdf: Pdf,
    pages: Vec<Page>,
    column: usize,
}

impl Book {
    /// A chapter in the two columns of the pages, from the top of the next
    /// column, or of a new page for a part
    fn draw_chapter(&mut self, chapter: Vec<Paragraph>, new_page: bool) {
        if chapter.is_empty() {
            return;
        }
        if new_page {
            self.column = 1;
        }
        let mut frame = TextFrame::new(chapter);
        frame.set_width(324.0);
        frame.set_height(500.0);
        while frame.has_more_text() {
            self.column += 1;
            if self.column == 2 {
                self.pages.push(Page::new(SIZE.0, SIZE.1).unwrap());
                self.column = 0;
            }
            frame.set_location(54.0 + 360.0 * self.column as f64, 54.0);
            let last = self.pages.len() - 1;
            let mut page = self.pdf.detached_page(&mut self.pages, last);
            let fonts = page.fonts;
            frame.draw_on(fonts, Some(&mut page));
        }
    }
}

fn main() {
    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfA3aUa1, ..PdfOptions::default() });
    pdf.set_title("The Idiot");
    pdf.set_author("Fyodor Dostoyevsky");
    let (roman, italics) = (variable_font("Roman"), variable_font("Italic"));
    let regular = add_font(&mut pdf, &roman, 375.0, 14.0);
    let italic = add_font(&mut pdf, &italics, 375.0, 14.0);
    let semi_bold = add_font(&mut pdf, &roman, 600.0, 24.0);
    let mut book = Book { pdf, pages: vec![Page::new(SIZE.0, SIZE.1).unwrap()], column: 1 };

    // The title page
    let mut title = TextFrame::new(vec![
        centered(semi_bold, 48.0, "The Idiot", "H1"),
        centered(regular, 24.0, "Fyodor Dostoyevsky", "P"),
        centered(italic, 14.0, "Translated by Eva Martin", "P"),
    ]);
    title.set_location(54.0, 200.0);
    title.set_width(684.0);
    title.set_height(SIZE.1 - 200.0);
    let mut page = book.pdf.detached_page(&mut book.pages, 0);
    let fonts = page.fonts;
    title.draw_on(fonts, Some(&mut page));

    // The novel: parts begin with "PART I" and chapters with their number,
    // "I.", and the paragraphs are separated by an empty line
    let text = std::fs::read_to_string("resources/data/the-idiot.txt").unwrap().replace('\r', "");
    let is_number = |text: &str, digits: &str| !text.is_empty() && text.chars().all(|c| digits.contains(c));
    let mut chapter: Vec<Paragraph> = Vec::new();
    let mut part = false;
    let mut block = String::new();
    for line in text.lines().chain([""]) {
        if !line.trim().is_empty() {
            block = format!("{block} {line}");
            continue;
        }
        let text = std::mem::take(&mut block).split_whitespace().collect::<Vec<_>>().join(" ");
        if text.strip_prefix("PART ").is_some_and(|n| is_number(n, "IVX")) {
            book.draw_chapter(std::mem::take(&mut chapter), part);
            chapter.push(centered(semi_bold, 24.0, &text, "H1"));
            part = true;
        } else if text.strip_suffix('.').is_some_and(|n| is_number(n, "IVXL")) {
            if chapter.len() > 1 {
                book.draw_chapter(std::mem::take(&mut chapter), part);
                part = false;
            }
            chapter.push(centered(semi_bold, 20.0, &text, "H2"));
        } else if !text.is_empty() {
            chapter.push(paragraph(&text, regular, italic));
        }
    }
    book.draw_chapter(chapter, part);

    // A number at the foot of every page but the title page
    let Book { mut pdf, mut pages, .. } = book;
    for i in 1..pages.len() {
        TextLine::new(regular, 12.0, &i.to_string()).draw_as_footer(&mut pdf.detached_page(&mut pages, i), 30.0);
    }
    for page in pages {
        pdf.add_page(page);
    }
    std::fs::write("Example_17.pdf", joined(pdf.complete().unwrap())).unwrap();
}
