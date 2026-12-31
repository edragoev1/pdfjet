//! An SVG drawn on a page, and the SVG of an image element, read once and a
//! copy of it scaled for each width it is drawn at. An image element's SVG
//! is read without its text; an SVG read with its text (SvgImage::new_with_text, as pdfjet.com's
//! Markdown to PDF reads it) has it drawn in a regular font and a bold one.

use crate::draw::{Drawing, El};
use crate::fastfloat::{format_float32, is_writable};
use crate::font::{FontId, f};
use crate::image::ORIENTATION_MATRICES;
use crate::page::{BUTT, MITER_JOIN, PageRef};
use crate::page_form::matrix_of;
use crate::pdf::{PageId, Pdf};
use crate::svg_blend::group_space;
use crate::svg_filter_draw::{ElementFilter, Filtering, append_box, draw_filter};
use crate::svg_gradient::{GradientFill, bounds, inverse};
use crate::svg_image::{
    BLACK, Clip, Group, LINE_THROUGH, NONE, OVERLINE, SVG_MITER_LIMIT, SvgImage, SvgPath, SvgText, TextRun, UNDERLINE,
    dash_phase, decode_svg, determinant, multiply, new_path, run_clips, stroke_reach, transform_all,
};
use crate::svg_path_data::PathOp;
use crate::svg_pattern::{PatternFill, Tile};
use crate::svg_text_path::pieces_are_writable;
use std::collections::HashMap;
use std::rc::Rc;

pub fn draw_svg_element(
    pdf: &mut Pdf,
    page: PageId,
    e: El,
    alt: &str,
    element_width: f64,
    data: &str,
    d: &mut Drawing,
) -> Result<(), String> {
    // Read once, as it is, and a copy of it scaled to the width of each
    // element that shows it, drawn and let go: read again for each width,
    // and each kept, a document of many widths read the SVG again and again
    // and kept every reading
    if !d.svgs.contains_key(data) {
        let text = decode_svg(&crate::base64::base64_bytes(data))?;
        d.svgs.insert(data.to_string(), SvgImage::new(&text)?);
    }
    let svg = &d.svgs[data];
    let mut svg = if element_width > 0.0 && svg.width() > 0.0 {
        svg.scaled_copy(f(element_width / svg.width()))
    } else {
        svg.deep_clone()
    };
    pdf.core.svg_filter_work.get_or_insert(0);
    let language = pdf.language.clone();
    svg.set_location(e.num("x"), e.num("y"));
    draw_svg_on(&mut pdf.page(page), &svg, alt, &language, None, None)
}

/// An SVG drawn with its fonts, as pdfjet.com's Markdown to PDF
/// draws an SVG read with its text: the text in the regular font, and a
/// weight of 600 or more in the bold one
pub fn draw_svg_with_fonts(
    pdf: &mut Pdf,
    page: PageId,
    image: &SvgImage,
    alt: &str,
    regular: FontId,
    bold: FontId,
) -> Result<(), String> {
    let language = pdf.language.clone();
    draw_svg_on(&mut pdf.page(page), image, alt, &language, Some(regular), Some(bold))
}

/// DrawOn: a figure of the description, its paths in the language of the
/// PDF (the language given); its text, of an image read with text, in the
/// font, every run of a weight of 600 or more in the bold font when given.
/// An image with text and no font is refused.
pub fn draw_svg_on(
    p: &mut PageRef,
    image: &SvgImage,
    alt: &str,
    language: &str,
    font: Option<FontId>,
    bold_font: Option<FontId>,
) -> Result<(), String> {
    draw_svg_in_fonts(p, image, alt, language, font, bold_font, None)
}

/// The italic, bold italic and monospace fonts of a Markdown document, for
/// the text of its SVGs, as Go's setMarkdownFonts
#[derive(Clone, Copy)]
pub(crate) struct MarkdownFonts {
    pub italic: FontId,
    pub bold_italic: FontId,
    pub mono: FontId,
}

/// draw_svg_on, the text of the SVG in the style it asks for when the
/// fonts of a Markdown document are given: the code font for a monospace
/// family, bold italic, italic, bold for a weight of 600 or more, as Go's
/// fontOf; with the regular and bold ones alone, all of it was upright
/// and proportional, where Go's was not (markdown_pdf.sh, 13 December 2026)
pub(crate) fn draw_svg_in_fonts(
    p: &mut PageRef,
    image: &SvgImage,
    alt: &str,
    language: &str,
    font: Option<FontId>,
    bold_font: Option<FontId>,
    markdown: Option<MarkdownFonts>,
) -> Result<(), String> {
    p.add_bdc("Figure", "", "", alt);
    let paths = image.chosen_paths(language);
    for text in image.texts_of(&paths) {
        let Some(font) = font else {
            return Err("The text of an SVG needs a font.".into());
        };
        let mut text = text.borrow_mut();
        text.choose();
        // The font of each run: of the fonts given, the code font for a
        // monospace family, the bold italic or italic one for italic text,
        // the bold one for a weight of 600 or more, else the font
        for run in &mut text.runs {
            let bold = run.weight >= 600.0;
            run.font = Some(match (markdown, bold_font) {
                (Some(m), _) if run.family == crate::svg_image::BUNDLED_MONO => m.mono,
                (Some(m), _) if run.italic && bold => m.bold_italic,
                (Some(m), _) if run.italic => m.italic,
                (_, Some(b)) if bold => b,
                _ => font,
            });
        }
        text.place(p.fonts);
    }
    let reset =
        p.page.stroke_dash_pattern != "[] 0" || p.page.line_cap_style != BUTT || p.page.line_join_style != MITER_JOIN;
    if reset {
        p.save_graphics_state();
        p.set_default_stroke_dash_pattern();
        p.set_line_cap_style(BUTT);
        p.set_line_join_style(MITER_JOIN);
    }
    let miter = paths.iter().any(|path| strokes_miters(path));
    if miter {
        p.save_graphics_state();
        p.float(SVG_MITER_LIMIT);
        p.s(" M\n");
    }
    let clip = image.overflows(&paths, p.height());
    if clip {
        p.save_graphics_state();
        p.clip_rect(image.x, image.y, image.width(), image.height());
    }
    let mut used = vec![font, bold_font];
    used.extend(markdown.iter().flat_map(|m| [m.italic, m.bold_italic, m.mono].map(Some)));
    // What the filters of an image do is limited, or that of all the images of
    // a document that counts it
    let work = p.core.svg_filter_work.unwrap_or(0);
    let filtering = Filtering::new(image, p.fonts, &used, work);
    let mut drawing = Drawn {
        spent: image.shading_pieces(),
        tiles: HashMap::new(),
        in_tile: false,
        outer_clips: 0,
        reach: [0.0; 2],
        filtering,
    };
    for path in &paths {
        draw_any(p, image, path, &mut drawing);
    }
    if let Some(work) = &mut p.core.svg_filter_work {
        *work = drawing.filtering.work;
    }
    if clip {
        p.restore_graphics_state();
    }
    if miter {
        p.restore_graphics_state();
    }
    if reset {
        p.restore_graphics_state();
    }
    p.set_figure_bounding_box(image.x, image.y, image.width(), image.height());
    p.add_emc();
    Ok(())
}

/// What an image has drawn so far: the pieces of the shadings of its
/// gradients, with those of its texts, and the forms of the tiles of its
/// patterns; and whether a tile is being drawn, which can be outside the image
pub(crate) struct Drawn {
    spent: i64,
    tiles: HashMap<*const Tile, i64>,
    pub(crate) in_tile: bool,
    /// The clip paths of what a filter draws, not of each thing in it
    pub(crate) outer_clips: usize,
    /// How far outside the image what filters move into it is
    pub(crate) reach: [f64; 2],
    pub(crate) filtering: Filtering,
}

/// Whether the path strokes miters at the limit of an SVG on the page, or, of
/// an element with a filter, what it draws there
fn strokes_miters(path: &SvgPath) -> bool {
    let is_svg = |stroke, join, limit| stroke != NONE && join == MITER_JOIN && limit == SVG_MITER_LIMIT;
    if path.filter.is_some()
        && let Some(group) = &path.group
        && group.paths.iter().map(|path| path.borrow()).any(|path| path.is_chosen() && strokes_miters(&path))
    {
        return true;
    }
    match &path.text {
        Some(text) => text.borrow().runs.iter().any(|run| is_svg(run.stroke, run.line_join, run.miter_limit)),
        None => is_svg(path.stroke, path.line_join, path.miter_limit),
    }
}

/// drawPaths: those of the paths that are chosen
pub(crate) fn draw_paths(p: &mut PageRef, image: &SvgImage, paths: &[Clip], drawn: &mut Drawn) {
    for path in paths {
        let path = path.borrow();
        if path.is_chosen() {
            draw_any(p, image, &path, drawn);
        }
    }
}

/// A path, a text, a picture or an element that is one group, drawn in its
/// blend mode
fn draw_any(p: &mut PageRef, image: &SvgImage, path: &SvgPath, drawn: &mut Drawn) {
    let blend = !path.blend.is_empty();
    if blend {
        p.save_graphics_state();
        p.set_blend_mode(path.blend);
    }
    if let Some(group) = &path.group {
        draw_group(p, image, path, group, drawn);
    } else if let Some(text) = &path.text {
        draw_text(p, image, &text.borrow(), &path.clips, drawn);
    } else if path.picture.is_some() {
        draw_picture(p, image, path, drawn);
    } else {
        draw_path(p, image, path, drawn);
    }
    if blend {
        p.restore_graphics_state();
    }
}

/// drawGroup: what an element with a mask, an opacity or a blend mode draws is
/// one transparency group, so that shapes in it that overlap fade as one, and what
/// its mask draws is the group of the soft mask that fades it
fn draw_group(p: &mut PageRef, image: &SvgImage, path: &SvgPath, group: &Group, drawn: &mut Drawn) {
    if group.opacity == 0.0 {
        return;
    }
    let blends = path.filter.as_ref().is_some_and(ElementFilter::blends);
    if path.filter.is_some() && group.mask.is_none() && group.opacity == 1.0 && path.blend.is_empty() && !blends {
        draw_filter(p, image, path, drawn);
        return;
    }
    let Some(bx) = form_box(p, image, drawn) else { return };
    let mask = group.mask.as_ref().map(|paths| {
        // The paths of a mask have its clip paths alone
        let outer_clips = std::mem::take(&mut drawn.outer_clips);
        p.begin_form();
        let paths = drawn.filtering.mask_of(group, paths);
        draw_paths(p, image, &paths, drawn);
        drawn.outer_clips = outer_clips;
        p.end_form(bx, "/DeviceRGB")
    });
    p.begin_form();
    if path.filter.is_some() {
        draw_filter(p, image, path, drawn);
    } else {
        draw_paths(p, image, &group.paths, drawn);
    }
    let painted = p.end_form(bx, group_space(path.isolated || blends));
    p.save_graphics_state();
    if let Some(mask) = mask {
        p.set_form_mask(mask, group.mask_alpha);
    }
    if group.opacity < 1.0 {
        p.set_alphas(group.opacity, group.opacity);
    }
    p.draw_form(painted);
    p.restore_graphics_state();
}

/// formBox: the bounding box of the forms of the image on the page, the image,
/// outside which nothing is drawn, or, of an image of no known size or of what
/// a pattern draws, which its tiling puts in the image, more than a page; None
/// for one a PDF cannot hold. It is larger by what filters move into the image.
pub(crate) fn form_box(p: &PageRef, image: &SvgImage, drawn: &Drawn) -> Option<[f64; 4]> {
    let (w, h) = (image.width(), image.height());
    if drawn.in_tile || w <= 0.0 || h <= 0.0 {
        return Some([-14400.0, -14400.0, 14400.0, 14400.0]);
    }
    let top = p.height() - image.y;
    let [x, y] = drawn.reach;
    let bx =
        [f(f(image.x.floor()) - x), f(f((top - h).floor()) - y), f(f((image.x + w).ceil()) + x), f(f(top.ceil()) + y)];
    bx.iter().all(|&v| is_writable(v)).then_some(bx)
}

/// paintGradient: a stroke, or the fill of a text, in the gradient: what paint
/// draws, in a form whose color is a pattern of the shading. A fade is the
/// same, in the opacities of the stops, as a soft mask.
fn paint_gradient(
    p: &mut PageRef,
    image: &SvgImage,
    gradient: &GradientFill,
    stroke: bool,
    drawn: &Drawn,
    paint: impl Fn(&mut PageRef),
) {
    let Some(matrix) = gradient_matrix(p, image, gradient) else { return };
    let Some(bx) = form_box(p, image, drawn) else { return };
    let form = |p: &mut PageRef, shading: &str, group: &str| {
        p.begin_form();
        p.set_pattern(shading, &matrix, stroke);
        paint(p);
        p.end_form(bx, group)
    };
    p.save_graphics_state();
    if let Some(mask) = &gradient.mask {
        let mask = form(p, mask, "/DeviceGray");
        p.set_form_mask(mask, false);
    }
    let painted = form(p, &gradient.shading, "");
    p.draw_form(painted);
    p.restore_graphics_state();
}

/// strokeText: the stroke of a text in a gradient or a pattern, which fill draws
/// in the box it is given: all over, in a soft mask whose shape is the stroke,
/// which paint draws. A stroke whose color is a pattern, as that of a path, is
/// drawn in black, or not at all, by some viewers when it is that of a text.
fn stroke_text(
    p: &mut PageRef,
    image: &SvgImage,
    alpha: f64,
    drawn: &mut Drawn,
    fill: impl FnOnce(&mut PageRef, &mut Drawn, [f64; 4]),
    paint: impl Fn(&mut PageRef),
) {
    let Some(bx) = form_box(p, image, drawn) else { return };
    p.begin_form();
    p.set_pen_color(BLACK);
    paint(p);
    let mask = p.end_form(bx, "/DeviceRGB");
    p.begin_form();
    fill(p, drawn, bx);
    let painted = p.end_form(bx, "/DeviceRGB");
    p.save_graphics_state();
    p.set_form_mask(mask, true);
    if alpha < 1.0 {
        p.set_alphas(alpha, alpha);
    }
    p.draw_form(painted);
    p.restore_graphics_state();
}

/// paintPattern: a fill or a stroke in the pattern: what paint draws, in a form
/// whose color is a tiling pattern. What a tile draws is a form too, drawn once
/// however many shapes have the pattern, each with a tiling of its own.
fn paint_pattern(
    p: &mut PageRef,
    image: &SvgImage,
    fill: &PatternFill,
    stroke: bool,
    drawn: &mut Drawn,
    paint: impl Fn(&mut PageRef),
) {
    if !fill.is_drawn() {
        return;
    }
    let t = fill.tile.matrix.get();
    let m = multiply(&fill.matrix, &inverse(&t));
    // The tile is drawn as if it were the image, so its matrix goes from where
    // the image is on the page to there again
    let (left, top) = (image.x, p.height() - image.y);
    let matrix = [
        f(m[0]),
        f(-m[1]),
        f(-m[2]),
        f(m[3]),
        f(left - m[0] * left + m[2] * top + m[4]),
        f(top + m[1] * left - m[3] * top - m[5]),
    ];
    let cell = fill.cell;
    let x = left + t[0] * cell[0] + t[4];
    let y = top - (t[3] * (cell[1] + cell[3]) + t[5]);
    let (w, h) = (t[0] * cell[2], t[3] * cell[3]);
    let bbox = [f(x), f(y), f(x + w), f(y + h)];
    let steps = [f(w), f(h)];
    if !matrix.iter().chain(&bbox).chain(&steps).all(|&v| is_writable(v)) {
        return;
    }
    let Some(bx) = form_box(p, image, drawn) else { return };
    let content = match drawn.tiles.get(&Rc::as_ptr(&fill.tile)) {
        Some(&form) => form,
        None => {
            let in_tile = std::mem::replace(&mut drawn.in_tile, true);
            let outer_clips = std::mem::take(&mut drawn.outer_clips);
            let Some(tile_box) = form_box(p, image, drawn) else { return };
            p.begin_form();
            p.set_alphas(1.0, 1.0); // The opacity of the shape is that of the tiling, not of the tile too
            draw_paths(p, image, &fill.tile.paths, drawn);
            let form = p.end_form(tile_box, "");
            (drawn.in_tile, drawn.outer_clips) = (in_tile, outer_clips);
            drawn.tiles.insert(Rc::as_ptr(&fill.tile), form);
            form
        }
    };
    p.begin_form();
    if matrix[1] != 0.0 || matrix[2] != 0.0 {
        // The bounding box clips a tile, but not every viewer clips one that is
        // turned: what is outside it by more than an edge covered the next tiles
        const EDGE: f64 = 0.25;
        let height = p.height();
        let (from, to) = (f(x - EDGE), f(x + w + EDGE));
        let (upper, lower) = (f(height - (y + h + EDGE)), f(height - (y - EDGE)));
        p.move_to(from, upper);
        p.line_to(to, upper);
        p.line_to(to, lower);
        p.line_to(from, lower);
        p.clip_path();
    }
    p.draw_form(content);
    let tiling = p.end_tiling(bbox, steps, &matrix);
    p.begin_form();
    p.set_tiling(tiling, stroke);
    paint(p);
    let painted = p.end_form(bx, "");
    p.draw_form(painted);
}

/// drawPicture: the picture of an image element
pub(crate) fn draw_picture(p: &mut PageRef, image: &SvgImage, path: &SvgPath, drawn: &Drawn) {
    let Some(picture) = &path.picture else { return };
    let m = picture.matrix;
    let matrix =
        [f(m[0]), f(-m[1]), f(-m[2]), f(m[3]), f(m[2] + m[4] + image.x), f(p.height() - image.y - m[3] - m[5])];
    if !matrix.iter().all(|&v| is_writable(v)) || path.fill_alpha == 0.0 || !image.is_writable(path, p.height()) {
        return;
    }
    let name = p.picture_name(&picture.data);
    p.save_graphics_state();
    clip_to(p, image, &path.clips, drawn);
    if path.fill_alpha < 1.0 {
        p.set_alphas(path.fill_alpha, path.fill_alpha);
    }
    p.s(&matrix_of(&matrix));
    p.s(" cm\n");
    p.s(ORIENTATION_MATRICES.get(picture.data.image.orientation as usize).unwrap_or(&""));
    p.s(&name);
    p.s(" Do\n");
    p.restore_graphics_state();
}

/// The dashes of the stroke of the path
fn append_dash(p: &mut PageRef, path: &SvgPath) {
    p.s("[");
    for (i, &l) in path.dash_array.iter().flat_map(|dashes| dashes.iter()).enumerate() {
        if i > 0 {
            p.s(" ");
        }
        p.float(l);
    }
    p.s("] ");
    p.float(dash_phase(path));
    p.s(" d\n");
}

fn draw_path(p: &mut PageRef, image: &SvgImage, path: &SvgPath, drawn: &mut Drawn) {
    let fill = path.fill != NONE;
    let stroke = path.stroke != NONE;
    if path.operations.is_empty() || (!fill && !stroke) || !image.is_writable(path, p.height()) {
        return;
    }
    let alpha = (fill && path.fill_alpha < 1.0) || (stroke && path.stroke_alpha < 1.0);
    let line_cap = stroke && path.line_cap != BUTT;
    let line_join = stroke && path.line_join != MITER_JOIN;
    let miter = stroke && path.line_join == MITER_JOIN && path.miter_limit != SVG_MITER_LIMIT;
    let dash = stroke && path.dash_array.is_some();
    let state = alpha || line_cap || line_join || miter || dash || !path.clips.is_empty();
    if state {
        p.save_graphics_state();
        clip_to(p, image, &path.clips, drawn);
        if dash {
            append_dash(p, path);
        }
        if alpha {
            p.set_alphas(path.stroke_alpha, path.fill_alpha);
        }
        if line_cap {
            p.set_line_cap_style(path.line_cap);
        }
        if line_join {
            p.set_line_join_style(path.line_join);
        }
        if miter {
            p.float(path.miter_limit);
            p.s(" M\n");
        }
    }
    let opaque = path.fill_alpha == 1.0 && path.stroke_alpha == 1.0;
    if fill && stroke && path.paints_at_once() && (path.knocks || opaque) {
        p.set_brush_color(path.fill);
        p.set_pen_color(path.stroke);
        p.set_pen_width(path.stroke_width);
        append_operations(p, image, &path.operations, true);
        p.s(if path.even_odd { "B*\n" } else { "B\n" });
        if state {
            p.restore_graphics_state();
        }
        return;
    }
    for pass in 0..2 {
        let stroke_pass = (pass == 0) == path.stroke_first;
        if !stroke_pass
            && fill
            && let Some(pattern) = &path.pattern
        {
            paint_pattern(p, image, pattern, false, drawn, |p| {
                append_operations(p, image, &path.operations, false);
                p.s(if path.even_odd { "f*\n" } else { "f\n" });
            });
        } else if !stroke_pass && fill && path.gradient.is_some() {
            fill_gradient(p, image, path);
        } else if !stroke_pass && fill {
            p.set_brush_color(path.fill);
            append_operations(p, image, &path.operations, false);
            p.s(if path.even_odd { "f*\n" } else { "f\n" });
        }
        // In a form, which sets all it draws with
        let paint = |p: &mut PageRef| {
            if dash {
                append_dash(p, path);
            }
            if line_cap {
                p.set_line_cap_style(path.line_cap);
            }
            if line_join {
                p.set_line_join_style(path.line_join);
            }
            if miter {
                p.float(path.miter_limit);
                p.s(" M\n");
            }
            p.set_pen_width(path.stroke_width);
            stroke_path(p, image, path);
        };
        if stroke_pass
            && stroke
            && let Some(pattern) = &path.stroke_pattern
        {
            // A tiling is drawn with the alpha of a fill, whatever it strokes
            let own = alpha && path.stroke_alpha != path.fill_alpha;
            if own {
                p.save_graphics_state();
                p.set_alphas(path.stroke_alpha, path.stroke_alpha);
            }
            paint_pattern(p, image, pattern, true, drawn, paint);
            if own {
                p.restore_graphics_state();
            }
        } else if stroke_pass
            && stroke
            && let Some(gradient) = &path.stroke_gradient
        {
            paint_gradient(p, image, gradient, true, drawn, paint);
        } else if stroke_pass && stroke {
            p.set_pen_color(path.stroke);
            p.set_pen_width(path.stroke_width);
            stroke_path(p, image, path);
        }
    }
    if state {
        p.restore_graphics_state();
    }
}

/// Strokes the path, with a pen that is not round when the transform of its
/// element is not as large across as it is down
fn stroke_path(p: &mut PageRef, image: &SvgImage, path: &SvgPath) {
    if let Some([a, b, c, d]) = path.pen {
        // The pen is that of the matrix, and the path goes through its inverse
        let m = [a, b, c, d, 0.0, 0.0];
        let mut operations = path.operations.clone();
        transform_all(&inverse(&m), &mut operations);
        let (left, top) = (image.x, p.height() - image.y);
        let x = f(left - m[0] * left + m[2] * top);
        let y = f(top + m[1] * left - m[3] * top);
        if determinant(&m) != 0.0 && image.are_writable(&operations, p.height()) && is_writable(x) && is_writable(y) {
            p.save_graphics_state();
            p.s(&matrix_of(&[f(a), f(-b), f(-c), f(d), x, y]));
            p.s(" cm\n");
            append_operations(p, image, &operations, true);
            p.stroke_path();
            p.restore_graphics_state();
            return;
        }
    }
    // Z closes a subpath, and the path is stroked once, all of its subpaths
    // together, as SVG strokes it
    append_operations(p, image, &path.operations, true);
    p.stroke_path();
}

/// gradientMatrix: the matrix from the space of the gradient's coordinates to
/// the page, its six numbers written, or None for one that a PDF cannot hold
fn gradient_matrix(p: &PageRef, image: &SvgImage, gradient: &GradientFill) -> Option<String> {
    let m = gradient.matrix;
    let height = p.height();
    let values = [f(m[0]), f(-m[1]), f(m[2]), f(-m[3]), f(m[4] + image.x), f(height - image.y - m[5])];
    values.iter().all(|&v| is_writable(v)).then(|| matrix_of(&values))
}

/// fillGradient: the path filled with its gradient, the shading painted
/// inside the path as a clip, in the space of the gradient's coordinates,
/// which the matrix takes to the image's and cm to the page's; a fade, the
/// shading of the opacities of the stops painted the same, is the soft mask
/// of the fill
fn fill_gradient(p: &mut PageRef, image: &SvgImage, path: &SvgPath) {
    let Some(gradient) = &path.gradient else { return };
    let height = p.height();
    let Some(mut cm) = gradient_matrix(p, image, gradient) else { return };
    cm.push_str(" cm\n");
    p.save_graphics_state();
    if let Some(mask) = &gradient.mask
        && let Some((x0, y0, x1, y1)) = bounds(&path.operations)
    {
        let bbox = [
            f((x0 + image.x).floor()),
            f((height - image.y - y1).floor()),
            f((x1 + image.x).ceil()),
            f((height - image.y - y0).ceil()),
        ]
        .map(format_float32)
        .join(" ");
        let n = p.core.soft_mask_number(mask, &format!("{cm}/Sh1 sh\n"), &bbox);
        p.set_soft_mask(n);
    }
    append_operations(p, image, &path.operations, false);
    p.s(if path.even_odd { "W*\nn\n" } else { "W\nn\n" });
    p.s(&cm);
    p.paint_shading(&gradient.shading);
    p.restore_graphics_state();
}

/// clip: the clip paths, each a path of shapes or the glyphs of its texts, but for
/// those of what a filter draws, which it is clipped to as one
pub(crate) fn clip_to(p: &mut PageRef, image: &SvgImage, clips: &[Clip], drawn: &Drawn) {
    for clip in clips.iter().skip(drawn.outer_clips) {
        let c = clip.borrow();
        if !c.parts.is_empty() {
            p.begin_svg_clip_text();
            let height = p.height();
            for part in &c.parts {
                let part = part.borrow();
                let text = part.text.as_ref().expect("a text of the clip path").borrow();
                for run in &text.runs {
                    if run_clips(run) {
                        let font = run.font.expect("a font for the text");
                        p.add_svg_clip_pieces(font, run.font_size, &image.text_pieces(&text, run, height));
                    }
                }
            }
            p.end_text();
            continue;
        }
        append_operations(p, image, &c.operations, true);
        p.s(if c.even_odd { "W*\nn\n" } else { "W\nn\n" });
    }
}

/// drawText: each run of the text, with its lines under and over it
fn draw_text(p: &mut PageRef, image: &SvgImage, text: &SvgText, clips: &[Clip], drawn: &mut Drawn) {
    let m = &text.matrix;
    let scale = (m[0] * m[3] - m[1] * m[2]).abs().sqrt();
    for run in &text.runs {
        if run.drawn().is_empty() || run.font_size.is_nan() || run.font_size <= 0.0 {
            continue;
        }
        draw_lines(p, image, text, run, UNDERLINE | OVERLINE, clips, drawn);
        draw_run(p, image, text, run, scale, clips, drawn);
        draw_lines(p, image, text, run, LINE_THROUGH, clips, drawn);
    }
}

/// drawLines: the text-decoration of the elements around the run that are in
/// another color than it, those of the kinds
fn draw_lines(
    p: &mut PageRef,
    image: &SvgImage,
    text: &SvgText,
    run: &TextRun,
    kinds: u8,
    clips: &[Clip],
    drawn: &mut Drawn,
) {
    for line in run.lines.iter().filter(|line| !line.own && line.kinds & kinds != 0 && line.fill != NONE) {
        let mut path = new_path(run.lines_of(p.fonts, line, kinds));
        transform_all(&text.matrix, &mut path.operations);
        (path.fill, path.fill_alpha) = (line.fill, line.alpha);
        path.miter_limit = SVG_MITER_LIMIT;
        path.clips = clips.to_vec();
        draw_path(p, image, &path, drawn);
    }
}

/// drawRun: the characters of the run, filled and stroked as its paint-order
/// says, in the text matrix of its place
fn draw_run(
    p: &mut PageRef,
    image: &SvgImage,
    text: &SvgText,
    run: &TextRun,
    scale: f64,
    clips: &[Clip],
    drawn: &mut Drawn,
) {
    let pieces = image.text_pieces(text, run, p.height());
    let writable = image.clips_are_writable(clips, p.height())
        && is_writable(run.font_size)
        && !pieces.is_empty()
        && pieces_are_writable(&pieces);
    let stroke_width = f(run.stroke_width * scale);
    let mut fill = run.fill != NONE && run.fill_alpha > 0.0;
    let mut stroke = run.stroke != NONE && run.stroke_alpha > 0.0 && stroke_width > 0.0 && is_writable(stroke_width);
    if !writable || (!fill && !stroke) {
        return;
    }
    let (fill_color, fill_alpha, fill_gradient) = match &run.fill_gradient {
        Some(g) if fill => text.gradient(g, run.fill, run.fill_alpha, 0.0, &mut drawn.spent),
        _ => (run.fill, run.fill_alpha, None),
    };
    let (stroke_color, stroke_alpha, stroke_gradient) = match &run.stroke_gradient {
        Some(g) if stroke => {
            let reach = stroke_reach(run.stroke_width, run.miter_limit);
            text.gradient(g, run.stroke, run.stroke_alpha, reach, &mut drawn.spent)
        }
        _ => (run.stroke, run.stroke_alpha, None),
    };
    let mut stroke_pattern = None;
    if stroke && let Some(pattern) = &run.stroke_pattern {
        stroke_pattern = text.pattern(pattern);
        stroke = stroke_pattern.is_some();
        if !stroke && !fill {
            return;
        }
    }
    let mut fill_pattern = None;
    if fill && let Some(pattern) = &run.fill_pattern {
        fill_pattern = text.pattern(pattern);
        fill = fill_pattern.is_some();
        if !fill && !stroke {
            return;
        }
    }
    let alpha = (fill && fill_alpha < 1.0) || (stroke && stroke_alpha < 1.0);
    let line_join = stroke && run.line_join != MITER_JOIN;
    let miter = stroke && run.line_join == MITER_JOIN && run.miter_limit != SVG_MITER_LIMIT;
    let state = alpha || line_join || miter || !clips.is_empty();
    if state {
        p.save_graphics_state();
        clip_to(p, image, clips, drawn);
        if alpha {
            p.set_alphas(stroke_alpha, fill_alpha);
        }
        if line_join {
            p.set_line_join_style(run.line_join);
        }
        if miter {
            p.float(run.miter_limit);
            p.s(" M\n");
        }
    }
    let font = run.font.expect("a font for the text");
    let mut lines = run.own_lines(p.fonts);
    transform_all(&text.matrix, &mut lines);
    let lines = Some(lines).filter(|lines| !lines.is_empty() && image.are_writable(lines, p.height()));
    let show = |p: &mut PageRef, mode: i64| {
        if let Some(lines) = &lines {
            append_operations(p, image, lines, true);
            p.s(if mode == 1 { "S\n" } else { "f\n" });
        }
        p.draw_svg_pieces(font, run.font_size, &pieces, mode);
    };
    for pass in 0..2 {
        let stroke_pass = (pass == 0) == run.stroke_first;
        if stroke_pass && stroke && (stroke_gradient.is_some() || stroke_pattern.is_some()) {
            if !fill {
                // Found and read, though not drawn as text
                p.draw_svg_pieces(font, run.font_size, &pieces, 3);
            }
            let in_paint = |p: &mut PageRef, drawn: &mut Drawn, bx: [f64; 4]| {
                if let Some(pattern) = &stroke_pattern {
                    paint_pattern(p, image, pattern, false, drawn, |p| append_box(p, bx));
                } else if let Some(gradient) = &stroke_gradient {
                    paint_gradient(p, image, gradient, false, drawn, |p| append_box(p, bx));
                }
            };
            stroke_text(p, image, stroke_alpha, drawn, in_paint, |p| {
                if line_join {
                    p.set_line_join_style(run.line_join);
                }
                if miter {
                    p.float(run.miter_limit);
                    p.s(" M\n");
                }
                p.set_pen_width(stroke_width);
                show(p, 1);
            });
        } else if stroke_pass && stroke {
            p.set_pen_color(stroke_color);
            p.set_pen_width(stroke_width);
            show(p, 1);
        } else if !stroke_pass
            && fill
            && let Some(pattern) = &fill_pattern
        {
            paint_pattern(p, image, pattern, false, drawn, |p| show(p, 0));
        } else if !stroke_pass
            && fill
            && let Some(gradient) = &fill_gradient
        {
            paint_gradient(p, image, gradient, false, drawn, |p| show(p, 0));
        } else if !stroke_pass && fill {
            p.set_brush_color(fill_color);
            show(p, 0);
        }
    }
    if state {
        p.restore_graphics_state();
    }
}

pub(crate) fn append_operations(p: &mut PageRef, image: &SvgImage, ops: &[PathOp], close: bool) {
    let x = |v: f64| f(v + image.x);
    let y = |v: f64| f(v + image.y);
    for op in ops {
        match op.cmd {
            'M' => p.move_to(x(op.x), y(op.y)),
            'L' => p.line_to(x(op.x), y(op.y)),
            'C' => p.curve_to(x(op.x1), y(op.y1), x(op.x2), y(op.y2), x(op.x), y(op.y)),
            'Z' if close => p.s("h\n"),
            _ => {}
        }
    }
}
