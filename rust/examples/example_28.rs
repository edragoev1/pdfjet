//! Two donut charts, Example_28 of PDFjet for Java
use pdfjet::donut_chart::{DonutChart, DonutFonts, Slice};
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::text_line::TextLine;

fn slices(of: &[(&str, f32)]) -> Vec<Slice> {
    of.iter().map(|s| Slice { name: s.0.into(), value: s.1, color: None }).collect()
}

fn main() {
    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfA3aUa1, ..PdfOptions::default() });
    pdf.set_title("Fruit Donut Chart");
    let read = |name: &str| std::fs::read(format!("rust/fonts/IBMPlexSans/IBMPlexSans-{name}.otf")).unwrap();
    let regular = pdf.add_font(read("Regular").into()).unwrap();
    let bold = pdf.add_font(read("Bold").into()).unwrap();
    let fonts = DonutFonts { bold, regular, title_size: 12.0, subtitle_size: 12.0, size: 12.0, percent_size: 10.0 };

    let page = pdf.new_page(612.0, 792.0).unwrap();
    let mut heading = TextLine::new(bold, 18.0, "Fruit Donut Chart");
    heading.structure_type = "H1".into();
    heading.set_location(100.0, 100.0);
    heading.set_text_color(0);
    heading.set_decoration_color(0);
    heading.draw_on(&mut pdf.page(page));
    let week = DonutChart {
        title: "Fruit sold this week".into(),
        subtitle: "Share of 100 crates, in the default colors".into(),
        center_text: String::new(),
        alt: String::new(),
        slices: slices(&[("Apples", 25.0), ("Oranges", 20.0), ("Bananas", 30.0), ("Grapes", 15.0), ("Lemons", 10.0)]),
        hole: 0.6,
        legend: false,
    };
    week.draw(&mut pdf.page(page), fonts, 100.0, 200.0, 200.0, 100.0, 1000.0).unwrap();

    let page = pdf.new_page(612.0, 792.0).unwrap();
    let month = DonutChart {
        title: "Fruit sold this month".into(),
        subtitle: "Share of 100 crates, eight kinds, a color each".into(),
        center_text: "100 crates".into(),
        alt: String::new(),
        slices: slices(&[
            ("Apples", 31.0),
            ("Bananas", 24.0),
            ("Oranges", 17.0),
            ("Grapes", 10.0),
            ("Lemons", 7.0),
            ("Pears", 5.0),
            ("Plums", 4.0),
            ("Cherries", 2.0),
        ]),
        hole: 0.6,
        legend: true,
    };
    month.draw(&mut pdf.page(page), fonts, 100.0, 100.0, 150.0, 100.0, 1000.0).unwrap();
    std::fs::write("Example_28.pdf", joined(pdf.complete().unwrap())).unwrap();
}
