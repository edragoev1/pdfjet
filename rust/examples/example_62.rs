//! A price list, Example_62 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_62
mod office;
use office::*;

/// The kinds of work, and the services of each with their prices in cents
const SECTIONS: [(&str, &[(&str, i64)]); 3] = [
    (
        "Design",
        &[
            ("Logo and business card", 45000),
            ("Brochure, up to 8 pages", 90000),
            ("Poster or flyer", 25000),
            ("Design and layout of larger work, per day", 80000),
        ],
    ),
    (
        "Print",
        &[
            ("Business cards, 250", 6000),
            ("Flyers, 500, color, both sides", 18000),
            ("Posters, 11 x 17 in, 25", 9500),
            ("Booklets up to 48 pages, saddle stitched, per copy", 600),
        ],
    ),
    (
        "Accessible PDFs",
        &[("PDF/UA edition of a printed piece, per page", 2500), ("Fillable PDF form, per page", 6000)],
    ),
];
/// Where the next pages start
const TOP: f64 = 64.0;

fn main() {
    let mut d = Office::new(&format!("Price list, {SELLER}"), SELLER, LETTER);
    let (left, right, width) = (d.left, d.right, d.width());
    let bottom = d.size.1 - FOOTER_ROOM;
    d.text_center(d.semi_bold, 26.0, "Price list", 72.0, BLUE, "H1");
    d.text_center(d.regular, 12.0, &format!("{SELLER} · Prices from November 1, 2026"), 96.0, BLACK, "P");
    d.rule(left, right, 116.0, RULE, 0.5);

    let mut y = 116.0;
    for (title, services) in SECTIONS {
        // The heading, the header row and two rows, about 90 points, or the
        // section starts on a new page
        if y + 90.0 > bottom {
            d.add_page();
            y = TOP - 36.0;
        }
        d.text(d.semi_bold, 14.0, title, left, y + 36.0, BLUE, "H2");
        let mut rows = vec![row(["Service", "Price"])];
        rows.extend(services.iter().map(|s| vec![s.0.into(), money(s.1)]));
        y = d.table(&rows, &[70.0, 30.0], &[1], y + 46.0, TOP - 16.0);
    }
    if y + 40.0 > bottom {
        d.add_page();
        y = TOP - 20.0;
    }
    d.block("Prices in Canadian dollars, before tax. Ask us for a quote for larger work.", left, y + 20.0, width);

    d.page_numbers(52.0);
    d.save("Example_62.pdf");
}
