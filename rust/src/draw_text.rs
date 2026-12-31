//! The text, table and image elements of a document, drawn on a page.

use crate::color_names::text_color_on;
use crate::draw::color_of;
use crate::draw::{Drawing, El};
use crate::font::{FontId, f};
use crate::image::Image;
use crate::page::TRANSPARENT;
use crate::pdf::{PageId, Pdf};
use crate::table::{Cell, CellAlignment, Side, Table};
use crate::text_block::{Alignment, TextBlock};
use crate::text_line::TextLine;

/// A text element: a TextLine of the font, in its language
pub fn draw_text(pdf: &mut Pdf, page: PageId, e: El, fill: i64, d: &mut Drawing) -> Result<(), String> {
    let font = d.font(pdf, e.str("font"))?;
    let text = e.str("text");
    let mut line = TextLine::new(font, pdf.fonts[font].size, text);
    if !e.str("lang").is_empty() {
        line.language = e.str("lang").into();
    }
    line.set_location(e.num("x"), e.num("y"));
    line.set_font_size(e.num("size"));
    line.set_text_color(fill);
    if !e.str("uri").is_empty() {
        line.uri = e.str("uri").into();
        line.uri_alt_description = text.into();
        line.underline = true;
    }
    line.draw_on(&mut pdf.page(page));
    Ok(())
}

const HEADINGS: [&str; 6] = ["H1", "H2", "H3", "H4", "H5", "H6"];

/// A text block element: text of the width, broken into lines, in a
/// box of its padding, border and corner radius
pub fn draw_text_block(
    pdf: &mut Pdf,
    page: PageId,
    e: El,
    fill: i64,
    stroke: i64,
    d: &mut Drawing,
) -> Result<(), String> {
    if !e.str("uri").is_empty() {
        return Err("PDFjet does not draw a link yet.".into());
    }
    let font = d.font(pdf, e.str("font"))?;
    let mut block = TextBlock::new(font, pdf.fonts[font].size, e.str("text"));
    block.set_font_size(e.num("size"));
    block.set_location(e.num("x"), e.num("y"));
    block.set_size(e.num("width"), e.num("height"));
    block.set_text_color(fill);
    block.set_padding(e.num("padding"));
    block.set_corner_radius(e.num("rx"));
    block.alignment = alignment_of(e.str("align"));
    if !e.str("lang").is_empty() {
        block.language = e.str("lang").into();
    }
    let level = e.num("level");
    if (1.0..=6.0).contains(&level) && level.fract() == 0.0 {
        block.structure_type = HEADINGS[level as usize - 1].into();
    }
    if e.num("lineSpacing") > 0.0 {
        block.set_line_spacing(e.num("lineSpacing"));
    }
    if stroke != TRANSPARENT {
        block.set_border_color(stroke);
        if e.num("strokeWidth") > 0.0 {
            block.set_border_width(e.num("strokeWidth"));
        }
    }
    block.draw_on(&mut pdf.page(page));
    Ok(())
}

/// The alignment of an element, by name; left for any other
pub fn alignment_of(align: &str) -> Alignment {
    match align {
        "center" => Alignment::Center,
        "right" => Alignment::Right,
        _ => Alignment::Left,
    }
}

pub const CELL_PADDING_SIDE: f64 = 4.0;
pub const CELL_PADDING_VERTICAL: f64 = 3.0;
const CELL_BORDER_WIDTH: f64 = 0.5;
pub const CELL_BORDER_COLOR: i64 = 0x4d4d4d;

/// A table element, at its place on the page
pub fn draw_table(pdf: &mut Pdf, page: PageId, e: El, d: &mut Drawing) -> Result<(), String> {
    let mut table = new_table(pdf, d, e)?;
    table.set_location(e.num("x"), e.num("y"));
    table.draw_on(&mut pdf.page(page));
    Ok(())
}

/// The table of an element: a header row, then the rows, a row short of
/// cells made up with empty ones; each column its share of the width
pub fn new_table(pdf: &mut Pdf, d: &mut Drawing, e: El) -> Result<Table, String> {
    let size = e.num("size");
    let mut header_size = e.num("headerSize");
    if header_size <= 0.0 {
        header_size = size;
    }
    let font = d.font(pdf, e.str("font"))?;
    let header_font = d.font(pdf, e.str("headerFont"))?;
    let background = color_of(e.str("background"));
    let header_background = color_of(e.str("headerBackground"));
    let new_cell = |font: FontId, text: &str, size: f64| {
        let mut cell = Cell::new(font, pdf.fonts[font].size, text.chars().map(|c| c as u32).collect());
        cell.set_font_size(size);
        cell.set_padding(Side::Left, CELL_PADDING_SIDE);
        cell.set_padding(Side::Right, CELL_PADDING_SIDE);
        cell.set_padding(Side::Top, CELL_PADDING_VERTICAL);
        cell.set_padding(Side::Bottom, CELL_PADDING_VERTICAL);
        cell.border_width = CELL_BORDER_WIDTH;
        cell.border_color = CELL_BORDER_COLOR;
        cell
    };
    let columns = e.arr("columns");
    let header: Vec<Cell> = columns
        .iter()
        .map(|c| {
            let mut cell = new_cell(header_font, El(c).str("header"), header_size);
            if header_background != TRANSPARENT {
                cell.set_background_color(header_background);
                let color = color_of(&text_color_on(&format!("#{:06x}", header_background & 0xffffff)));
                if color != 0 {
                    cell.set_text_color(color);
                }
            }
            cell
        })
        .collect();
    let mut data = vec![header];
    for row in e.arr("rows") {
        let row = row.as_array().map_or(&[][..], |r| r.as_slice());
        data.push(
            (0..columns.len())
                .map(|i| {
                    let text = row.get(i).and_then(|v| v.as_str()).unwrap_or("");
                    let mut cell = new_cell(font, text, size);
                    if background != TRANSPARENT {
                        cell.set_background_color(background);
                    }
                    cell
                })
                .collect(),
        );
    }
    let mut table = Table::new(data);
    for (i, c) in columns.iter().enumerate() {
        table.set_text_alignment_in_column(
            i,
            match El(c).str("align") {
                "center" => CellAlignment::Center,
                "right" => CellAlignment::Right,
                _ => CellAlignment::Left,
            },
        );
    }
    let percents: Vec<f64> = columns.iter().map(|c| El(c).num("width")).collect();
    table.set_column_widths_in_percent(&percents);
    table.set_width(e.num("width"))?;
    table.set_cell_borders(e.bool("borders"));
    Ok(table)
}

/// An image element: a PNG or a JPEG added once however many
/// elements show it; an SVG as the paths it is made of
pub fn draw_image(pdf: &mut Pdf, page: PageId, e: El, alt: &str, d: &mut Drawing) -> Result<(), String> {
    let element_width = f(e.num("width"));
    let same = crate::draw::image_data_of(d.document, e)?.to_string();
    if !d.images.contains_key(&same) {
        // Its bytes moved into the image, not copied: d.images keeps it
        // for the next elements that show it
        let Some(read) = d.read.remove(&same) else {
            return crate::svg::draw_svg_element(pdf, page, e, alt, element_width, &same, d);
        };
        let image = Image::from(&mut pdf.core, read);
        let (w, h) = (image.width(), image.height());
        d.images.insert(same.clone(), (image, w, h));
    }
    let (image, sw, sh) = d.images.get_mut(&same).unwrap();
    let (mut width, mut height) = (*sw, *sh);
    if element_width > 0.0 {
        width = element_width;
        height = f(f(*sh * element_width) / *sw);
    }
    let (iw, ih) = (image.width(), image.height());
    image.scale_by_width_and_height(f(width / iw), f(height / ih));
    image.set_location(e.num("x"), e.num("y"));
    image.set_alt_description(alt);
    image.draw_on(&mut pdf.page(page));
    Ok(())
}
