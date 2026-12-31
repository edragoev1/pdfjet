//! A BigTable of ten pages from a CSV file, Example_24 of PDFjet for Java
use pdfjet::big_table::BigTable;
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::text_line::TextLine;

fn main() {
    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfA3aUa1, ..PdfOptions::default() });
    pdf.set_title("Electric Vehicle Population Data");
    let read = |name: &str| std::fs::read(format!("rust/fonts/IBMPlexSans/IBMPlexSans-{name}.otf")).unwrap();
    let f1 = pdf.add_font(read("SemiBold").into()).unwrap();
    let f2 = pdf.add_font(read("Regular").into()).unwrap();
    pdf.fonts[f1].size = 10.0;
    pdf.fonts[f2].size = 9.0;
    let data = std::fs::read_to_string("resources/data/Electric_Vehicle_Population_10_Pages.csv").unwrap();
    let mut rows = data.lines().map(|l| l.split(',').take(9).map(String::from).collect::<Vec<_>>());
    let header = rows.next().unwrap();
    let mut table = BigTable::new(f1, f2, (792.0, 612.0));
    table.set_table_rows(header, rows.filter(|r| r.len() == 9).collect());
    table.right_align_numbers();
    table.set_fields_fit();
    table.set_header_color(0xf0f0f0);
    table.set_shading_color(0xf0f0f0);
    table.set_location(0.0, 0.0);
    table.set_bottom_margin(20.0);
    let ascent = pdf.fonts[f1].get_ascent(10.0);
    table.set_on_page(move |p, number, pages| {
        let mut footer = TextLine::new(f1, 10.0, &format!("Page {number} of {pages}"));
        footer.set_text_color(0);
        footer.set_decoration_color(0);
        footer.draw_as_footer(p, ascent);
    });
    table.complete(&mut pdf).unwrap();
    std::fs::write("Example_24.pdf", joined(pdf.complete().unwrap())).unwrap();
}
