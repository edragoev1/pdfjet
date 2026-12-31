//! Eight columns of the data of Example_24 on portrait pages, the fields too
//! long for their columns wrapped, Example_51 of PDFjet for Java. Run from the
//! repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_51
use pdfjet::big_table::BigTable;
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};

// Make, Model, Model Year, City, Electric Vehicle Type, Clean Alternative Fuel
// Vehicle (CAFV) Eligibility, Electric Range and Electric Utility
const COLUMNS: [usize; 8] = [6, 7, 5, 2, 8, 9, 10, 15];

fn main() {
    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfA3aUa1, ..PdfOptions::default() });
    pdf.set_title("Electric Vehicle Population Data, wrapped");
    let read = |name: &str| std::fs::read(format!("rust/fonts/IBMPlexSans/IBMPlexSans-{name}.otf")).unwrap();
    let f1 = pdf.add_font(read("SemiBold").into()).unwrap();
    let f2 = pdf.add_font(read("Regular").into()).unwrap();
    pdf.fonts[f1].size = 9.0;
    pdf.fonts[f2].size = 8.0;
    let data = std::fs::read_to_string("resources/data/Electric_Vehicle_Population_10_Pages.csv").unwrap();
    let mut rows = data.lines().map(|l| l.split(',').map(String::from).collect::<Vec<_>>()).filter(|r| r.len() > 15);
    let header = rows.next().unwrap();
    let pick = |r: &[String]| COLUMNS.iter().map(|&c| r[c].clone()).collect::<Vec<_>>();
    let mut table = BigTable::new(f1, f2, (612.0, 792.0));
    table.set_table_rows(pick(&header), rows.map(|r| pick(&r)).collect());
    // Cut short in place of wrapped, with the argument "cut"
    table.set_wrap_text(std::env::args().nth(1).is_none_or(|a| a != "cut"));
    table.set_vertical_padding(2.0);
    table.set_location(20.0, 20.0);
    table.set_bottom_margin(30.0);
    table.complete(&mut pdf).unwrap();
    std::fs::write("Example_51.pdf", joined(pdf.complete().unwrap())).unwrap();
}
