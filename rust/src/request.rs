//! A request, as the engine answers it: a
//! document, {title, language, document}, checked against the limits and
//! drawn; or a table, {title, language, table}, drawn by BigTable. Either
//! with "ligatures": true draws the standard ligatures of its fonts, and
//! with "kerning": true kerns them.

use crate::draw::{FontLoader, write_document};
use crate::limits::{check_document, check_image_limits, check_layout_bytes};
use crate::pdf::PdfOptions;
use serde_json::Value;

/// The PDF of the request's bytes, or the words of its refusal
pub fn write_request(
    data: &[u8],
    fonts: FontLoader,
    has_font: &dyn Fn(&str) -> bool,
    mut options: PdfOptions,
) -> Result<crate::pdf::Pieces, String> {
    let mut request: Value = serde_json::from_slice(data).map_err(|_| "The request is not JSON.".to_string())?;
    options.ligatures = match request.get("ligatures") {
        None => false,
        Some(Value::Bool(on)) => *on,
        Some(_) => return Err("ligatures: true or false".into()),
    };
    options.kerning = match request.get("kerning") {
        None => false,
        Some(Value::Bool(on)) => *on,
        Some(_) => return Err("kerning: true or false".into()),
    };
    if let Some(table) = request.get("table").filter(|t| !t.is_null()) {
        return crate::big_table::write_table_request(data, &request, table, fonts, options);
    }
    // Taken out of the request, not copied: the document, its images'
    // Base64 with it, was held twice
    let document = request.get_mut("document").map(Value::take).unwrap_or(Value::Null);
    if let Some(refused) = check_layout_bytes(data.len(), &document)
        .or_else(|| check_image_limits(&document))
        .or_else(|| check_document(has_font, &document))
    {
        return Err(refused);
    }
    let title = request.get("title").and_then(Value::as_str).unwrap_or("").trim();
    let title = if title.is_empty() { "Document" } else { title };
    let language = request.get("language").and_then(Value::as_str).unwrap_or("");
    if !language.is_empty() && !crate::strings::is_language_tag(language) {
        return Err(format!("language: {} is not a language tag, such as \"en-US\"", crate::strings::quote(language)));
    }
    write_document(&document, title, language, fonts, options)
}
