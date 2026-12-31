//! PDFjet in Rust: accessible PDFs from JSON, tagged for screen readers
//! (PDF/UA-1) and ready for archiving (PDF/A-3a), every one. A document is
//! the JSON of npm/README.md; `pdf` draws it, with the built-in fonts:
//!
//! ```no_run
//! let doc = r#"{"title": "Hello", "language": "en-US", "content": [{"heading": "Hello", "level": 1}]}"#;
//! let bytes = pdfjet::pdf(doc, &pdfjet::Options::new()).unwrap();
//! std::fs::write("hello.pdf", bytes).unwrap();
//! ```
//!
//! llms.txt is the guide for Rust programs: the rules, and samples of an
//! invoice, a report made from data, a label drawn at points and a PDF
//! stamped.
//!
//! The same engine compiled to WebAssembly is the npm package
//! `@pdfjet/core` (src/wasm.rs, npm/).

pub use document::{Font, Options, builtin_font, pdf};

pub mod bar_chart;
pub mod barcode;
pub mod base64;
pub mod bidi;
pub mod big_table;
pub mod bmp;
pub mod builtin_faces;
pub mod bytes;
pub mod cff_subset;
pub mod characters;
pub mod chart_scale;
pub mod check_box;
pub mod color_names;
#[cfg(feature = "encryption")]
pub mod crypto;
pub mod decompressor;
#[cfg(feature = "encryption")]
mod decryptor;
pub mod document;
pub mod donut_chart;
pub mod draw;
pub mod draw_api;
pub mod draw_text;
pub mod editor;
#[cfg(feature = "encryption")]
pub mod encryption;
pub mod fastfloat;
pub mod flow;
pub mod font;
pub mod font_embedding;
mod glyph_outline;
pub mod gpos;
pub mod icc_profile;
pub mod image;
pub mod inflate;
pub mod kerning;
pub mod ligature;
pub mod limits;
pub mod line_breaking;
pub mod line_chart;
pub mod markdown;
pub mod markdown_parser;
pub mod markup;
pub mod otf;
pub mod page;
mod page_form;
pub mod paragraph;
pub mod path;
pub mod pdf;
pub mod pdf_obj;
pub mod pdf_reader;
pub mod qrcode;
pub mod radio_button;
pub mod rect;
pub mod request;
#[cfg(feature = "encryption")]
pub mod saslprep;
#[cfg(feature = "encryption")]
mod saslprep_tables;
pub mod strings;
pub mod svg;
mod svg_blend;
#[cfg(test)]
mod svg_blend_tests;
mod svg_clip;
pub mod svg_cost;
#[cfg(test)]
mod svg_features_tests;
mod svg_filter;
mod svg_filter_draw;
#[cfg(test)]
mod svg_filter_tests;
pub mod svg_gradient;
pub mod svg_image;
mod svg_marker;
mod svg_noise;
pub mod svg_path_data;
mod svg_pattern;
mod svg_picture;
mod svg_pixels;
#[cfg(test)]
mod svg_pixels_tests;
mod svg_raster;
mod svg_recolor;
#[cfg(test)]
mod svg_recolor_tests;
#[cfg(test)]
mod svg_review_tests;
mod svg_state;
mod svg_style;
mod svg_text;
mod svg_text_path;
pub mod table;
pub mod table_lines;
pub mod text_block;
pub mod text_frame;
pub mod text_line;
pub mod trig;
pub mod varfont;
#[cfg(target_arch = "wasm32")]
pub mod wasm;
pub mod webp;
mod webp_lossless;
mod webp_lossy;
mod webp_tables;
pub mod xml_parser;
