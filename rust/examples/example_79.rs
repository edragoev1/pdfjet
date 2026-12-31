//! A catalog with pictures, Example_79 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_79
mod office;
use office::*;
use pdfjet::font::f;
use pdfjet::page::color_to_rgb;
use pdfjet::qrcode::draw_qr_code;
use pdfjet::rect::draw_rect_on;
use pdfjet::svg::draw_svg_on;
use pdfjet::svg_image::{SvgImage, decode_svg};
use pdfjet::table::{CellAlignment, Table};
use pdfjet::text_block::TextBlock;
use pdfjet::text_line::TextLine;

struct Product {
    code: &'static str,
    name: &'static str,
    description: &'static str,
    /// In cents
    price: i64,
    colors: i64,
    /// An SVG file and what it shows
    picture: Option<(&'static str, &'static str)>,
}

const PRODUCTS: [Product; 8] = [
    Product {
        code: "NB-A5-L",
        name: "Lined notebook, A5",
        description: "160 pages of lined paper, 100 g/m², a navy linen cover.",
        price: 2400,
        colors: 4,
        picture: Some(("notebook-lined.svg", "A navy notebook with a cream label")),
    },
    Product {
        code: "NB-A5-D",
        name: "Dot grid notebook, A5",
        description: "160 pages with a 5 mm dot grid, for notes and sketches.",
        price: 2400,
        colors: 4,
        picture: Some(("notebook-dots.svg", "An open notebook of dotted pages")),
    },
    Product {
        code: "MG-350-B",
        name: "Stoneware mug",
        description: "350 ml, thrown by hand; dishwasher safe.",
        price: 3200,
        colors: 4,
        picture: Some(("mug.svg", "A brown stoneware mug")),
    },
    Product {
        code: "NB-A4-S",
        name: "Sketchbook, A4",
        description: "80 sheets of 160 g/m² paper for pencil, ink and washes.",
        price: 3600,
        colors: 2,
        picture: Some(("sketchbook.svg", "A sketchbook with a kraft cover and a spiral binding")),
    },
    Product {
        code: "MG-250-E",
        name: "Espresso cups, two",
        description: "90 ml each, in a teal glaze, with their saucers.",
        price: 3800,
        colors: 3,
        picture: Some(("espresso-cups.svg", "Two small teal cups on saucers")),
    },
    Product {
        code: "BW-180-S",
        name: "Serving bowl, 18 cm",
        description: "Wide and shallow, for salads and fruit; oven safe.",
        price: 5800,
        colors: 2,
        picture: Some(("serving-bowl.svg", "A wide sand-colored bowl with a teal rim")),
    },
    Product {
        code: "NB-A6-P",
        name: "Pocket notebook, A6, three",
        description: "",
        price: 2800,
        colors: 4,
        picture: None,
    },
    Product { code: "GC-050", name: "Gift card", description: "", price: 5000, colors: 0, picture: None },
];

const TITLE: &str = "Catalog 2026";
const ORDER_URL: &str = "https://example.com/order";
const NAVY: i64 = 0x1d3557;
const SAND: i64 = 0xf4eee4;
const CLAY: i64 = 0x6e4a2e;
const LEFT: f64 = 40.0;
const WIDTH: f64 = 532.0;
const GAP: f64 = 12.0;

struct Catalog {
    d: Office,
    serif: usize,
    serif_italic: usize,
    mono: usize,
}

impl Catalog {
    /// A heading in navy, its top at y; where the text under it starts
    fn heading(&mut self, text: &str, tag: &str, size: f64, x: f64, y: f64) -> f64 {
        let y = f(y);
        let ascent = self.d.pdf.fonts[self.d.semi_bold].get_ascent(size);
        self.d.text(self.d.semi_bold, size, text, x, y + ascent, NAVY, tag);
        f(f(y + ascent) + 10.0)
    }

    /// A paragraph in the serif font, its top at y; where it ends
    fn paragraph(&mut self, text: &str, x: f64, y: f64, width: f64) -> f64 {
        let mut block = TextBlock::new(self.serif, 11.0, text);
        block.set_text_color(INK);
        block.set_line_spacing(1.15);
        block.set_location(x, y);
        block.set_size(width, 0.0);
        block.draw_on(&mut self.d.page()).1
    }

    /// An SVG drawn as vectors, as wide as given or as it is; where it ends
    fn picture(&mut self, file: &str, alt: &str, x: f64, y: f64, width: Option<f64>) -> f64 {
        let bytes = std::fs::read(format!("resources/images/catalog/{file}")).unwrap();
        let mut svg = SvgImage::new_with_text(&decode_svg(&bytes).unwrap()).unwrap();
        if let Some(width) = width {
            svg.scale_by(f(width / svg.get_width()));
        }
        svg.set_location(x, y);
        let (regular, bold) = (self.d.regular, self.d.semi_bold);
        draw_svg_on(&mut self.d.page(), &svg, alt, "en-CA", Some(regular), Some(bold)).unwrap();
        f(y + svg.get_height())
    }

    /// The picture, the name, the description, and the code and the price,
    /// in a column; where they end
    fn product(&mut self, product: &Product, picture: (&str, &str), x: f64, y: f64, width: f64) -> f64 {
        let y = self.picture(picture.0, picture.1, x, y, Some(width));
        let y = self.heading(product.name, "H3", 12.0, x, y + 14.0);
        let y = f(self.paragraph(product.description, x, y, width) + 18.0);
        // The code padded, so the prices line up in the monospace font
        let price = format!("{:<10} ${}", product.code, money(product.price));
        self.d.text(self.mono, 10.0, &price, x, y, INK, "P");
        y
    }

    /// A swatch of each color, decoration, its name under it
    fn swatches(&mut self, y: f64) -> f64 {
        let width = (WIDTH - 3.0 * GAP) / 4.0;
        for (i, (name, color)) in
            [("Navy", NAVY), ("Teal", 0x0c727d), ("Sand", SAND), ("Clay", CLAY)].iter().enumerate()
        {
            let x = LEFT + i as f64 * (width + GAP);
            // The sand swatch is near the color of the paper, so it has a border
            let border = if *color == SAND { CLAY } else { *color };
            let (fill, border) = (Some(color_to_rgb(*color)), Some(color_to_rgb(border)));
            draw_rect_on(&mut self.d.page(), x, y, width, 40.0, 6.0, fill, border, 0.5);
            let sans = self.d.regular;
            let name_x = x + f(width - self.d.text_width(sans, 10.0, name)) / 2.0;
            self.d.text(sans, 10.0, name, name_x, y + 58.0, BLACK, "P");
        }
        y + 58.0
    }

    /// All the products: the header in white on navy, the rows on sand
    fn price_list(&mut self, y: f64) -> f64 {
        let bold = self.d.semi_bold;
        let mut rows = vec![["Code", "Item", "Colors", "Price"].map(|text| cell(bold, 10.0, text, 4.0, 3.0)).to_vec()];
        for p in &PRODUCTS {
            let colors = if p.colors == 0 { String::new() } else { p.colors.to_string() };
            let mut row = [p.code, p.name, &colors, &format!("${}", money(p.price))]
                .map(|text| cell(self.mono, 10.0, text, 4.0, 3.0));
            row.iter_mut().for_each(|c| c.set_background_color(SAND));
            rows.push(row.to_vec());
        }
        let mut table = Table::new(rows);
        table.set_header_row_style(&self.d.pdf.fonts, bold, 0xffffff, NAVY);
        table.set_cell_borders(false);
        table.set_column_widths_in_percent(&[20.0, 50.0, 15.0, 15.0]);
        table.set_width(WIDTH).unwrap();
        table.set_text_alignment(2, CellAlignment::Center);
        table.set_text_alignment(3, CellAlignment::Right);
        table.set_location(LEFT, y);
        self.d.draw_table(&mut table)
    }
}

fn main() {
    let mut d = Office::new(TITLE, SELLER, LETTER);
    let serif = font(&mut d.pdf, "IBMPlexSerif", "Regular");
    let serif_italic = font(&mut d.pdf, "IBMPlexSerif", "Italic");
    let mono = font(&mut d.pdf, "CascadiaMono", "Regular");
    d.pdf.fonts[d.semi_bold].size = 10.0;
    let mut c = Catalog { d, serif, serif_italic, mono };

    // Page 1: the logo, the title and a line about the studio, then the
    // products with a picture, three to a row
    c.picture("northwind-logo.svg", SELLER, LEFT, 52.0, None);
    let x = LEFT + WIDTH / 4.0 + GAP;
    c.heading(TITLE, "H1", 26.0, x, 50.0);
    let line = "Paper goods and ceramics, made by hand in our studio by the lake.";
    let mut tagline = TextBlock::new(c.serif_italic, 13.0, line);
    tagline.set_text_color(INK);
    tagline.set_location(x, 86.0);
    tagline.set_size(LEFT + WIDTH - x, 0.0);
    let y = tagline.draw_on(&mut c.d.page()).1 + 18.0;
    c.d.rule(LEFT, LEFT + WIDTH, y, RULE, 0.5);
    let y = c.heading("Notebooks and mugs", "H2", 16.0, LEFT, y + 20.0);
    let about = "Every notebook is sewn by hand and opens flat, on paper heavy enough for ink. Our mugs are thrown on \
                 the wheel and glazed in small batches, so no two are quite alike. Each item has its code and its \
                 price in Canadian dollars.";
    let mut top = c.paragraph(about, LEFT, y, WIDTH) + 18.0;
    let column = f((WIDTH - 2.0 * GAP) / 3.0);
    let pictured: Vec<_> = PRODUCTS.iter().filter_map(|p| p.picture.map(|picture| (p, picture))).collect();
    for row in pictured.chunks(3) {
        let mut end = top;
        for (i, (product, picture)) in row.iter().enumerate() {
            end = end.max(c.product(product, *picture, LEFT + i as f64 * (column + GAP), top, column));
        }
        top = f(end + 22.0);
    }

    // Page 2: the colors, the price list, and how to order
    c.d.add_page();
    let y = c.heading("Colors", "H2", 16.0, LEFT, 52.0);
    let colors = "Covers and glazes come in four colors; the price list says how many each item has. Name the color \
                  with the code when you order.";
    let y = c.paragraph(colors, LEFT, y, WIDTH);
    let y = c.swatches(y + 14.0);
    let y = c.heading("Price list", "H2", 16.0, LEFT, y + 30.0);
    let top = c.price_list(y + 4.0) + 30.0;

    // How to order on the left, the QR code of the shop on the right
    let qr_x = LEFT + 0.75 * WIDTH + GAP;
    let y = c.heading("Ordering", "H3", 12.0, LEFT, top);
    let how = "Prices in Canadian dollars, taxes extra. Orders over $150 ship free within Canada. Write to \
               orders@example.com with the codes and colors you would like, and we send an invoice within a day.";
    c.paragraph(how, LEFT, y, 0.75 * WIDTH - GAP);
    let y = c.heading("Order online", "H3", 12.0, qr_x, top);
    let alt = format!("QR code of {ORDER_URL}");
    draw_qr_code(&mut c.d.page(), ORDER_URL, qr_x, y + 4.0, 2.5, &alt, 0).unwrap();

    // The running header of each page, which a screen reader skips
    let Catalog { mut d, .. } = c;
    let count = d.pages.len();
    for i in 0..count {
        let mut left = TextLine::new(d.regular, 9.0, &format!("{SELLER} · {TITLE}"));
        left.set_location(LEFT, 26.0);
        let mut right = TextLine::new(d.regular, 9.0, &format!("Page {} of {count}", i + 1));
        right.set_location(LEFT + WIDTH - right.get_width(&d.pdf.fonts), 26.0);
        let mut page = d.pdf.detached_page(&mut d.pages, i);
        page.add_artifact_bmc();
        for line in [&mut left, &mut right] {
            line.set_text_color(DIM_GRAY);
            line.draw_on(&mut page);
        }
        page.add_emc();
    }
    d.save("Example_79.pdf");
}
