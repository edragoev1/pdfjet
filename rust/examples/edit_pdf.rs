//! Edits a PDF: page 2 left out, page 1 turned and stamped APPROVED, a new
//! page after it, and the title kept. cargo run --example edit_pdf in.pdf out.pdf
use pdfjet::editor::PdfEditor;
use pdfjet::pdf::{PdfOptions, joined};
use pdfjet::text_line::TextLine;
use std::sync::Arc;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let mut editor = PdfEditor::new(PdfOptions::default());
    let doc = editor.read(std::fs::read(&args[1]).map_err(|e| e.to_string())?)?;
    let font: Arc<[u8]> = std::fs::read("fonts/IBMPlexSans/IBMPlexSans-Bold.otf").map_err(|e| e.to_string())?.into();
    let bold = editor.add_font(font)?;
    let pages = editor.add_pages_except(doc, &[2])?;
    editor.set_rotation(pages[0], editor.rotation(pages[0]) + 90);
    let mut stamp = TextLine::new(bold, 36.0, "APPROVED");
    stamp.set_text_color(0xff0000);
    stamp.set_location(300.0, 100.0);
    stamp.draw_on(&mut editor.page(pages[0]));
    let blank = editor.new_page(612.0, 792.0)?;
    TextLine::new(bold, 24.0, "A page inserted").draw_on(&mut editor.page(blank));
    editor.set_author("Reviewer");
    std::fs::write(&args[2], joined(editor.complete()?)).map_err(|e| e.to_string())?;
    Ok(())
}
