//! The form XObjects of what an SVG image draws apart from its page: a group
//! a mask fades, the mask of it, and a stroke or a text of a gradient. A form
//! is drawn in the coordinates of the page, and names its own resources, as
//! PDF/A asks. The engine draws on pages it makes, not on those read from a
//! PDF: a form is written when it is drawn.

use crate::fastfloat::format_float32;
use crate::page::PageRef;
use crate::pdf::{Core, deflate};

/// What a form draws with: its category in the resources, its name there, and
/// the value of the name
pub(crate) struct Resource {
    category: &'static str,
    name: String,
    value: String,
}

/// A form being drawn, and what its page has meanwhile
pub(crate) struct FormDrawing {
    outer: Option<Box<FormDrawing>>,
    buf: Vec<u8>,
    rendering_mode_set: bool,
    resources: Vec<Resource>,
}

impl PageRef<'_> {
    /// Draws what follows in a form, until end_form. The form sets all it
    /// draws with: the graphics state the group of a soft mask starts with is
    /// not one a reader can be relied on for.
    pub(crate) fn begin_form(&mut self) {
        let p = &mut *self.page;
        p.form = Some(Box::new(FormDrawing {
            outer: p.form.take(),
            buf: std::mem::take(&mut p.buf),
            rendering_mode_set: p.rendering_mode_set,
            resources: Vec::new(),
        }));
        p.rendering_mode_set = true;
        self.save_graphics_state();
        let p = &mut *self.page;
        p.brush_color_written = false;
        p.pen_color_written = false;
        p.pen_width_written = false;
        p.written_font = None;
        self.s("[] 0 d\n0 J\n0 j\n4 M\n");
    }

    /// The number of the form drawn since begin_form, one for each content
    /// however often it is drawn: its bounding box on the page, and the color
    /// space of its transparency group, or "" for none
    pub(crate) fn end_form(&mut self, bx: [f64; 4], group: &str) -> i64 {
        self.restore_graphics_state();
        let p = &mut *self.page;
        let Some(form) = p.form.take() else { return 0 };
        let content = std::mem::replace(&mut p.buf, form.buf);
        p.rendering_mode_set = form.rendering_mode_set;
        p.form = form.outer;
        self.core.form_number(&bx.map(format_float32).join(" "), group, content, &form.resources)
    }

    /// The resource kept under its name, once, for the form being drawn; the
    /// resources of a page are those of the PDF
    pub(crate) fn keep_resource(&mut self, category: &'static str, name: String, value: impl FnOnce() -> String) {
        if let Some(form) = &mut self.page.form
            && !form.resources.iter().any(|kept| kept.name == name)
        {
            form.resources.push(Resource { category, name, value: value() });
        }
    }

    /// Draws the form on the page, or in the form being drawn
    pub(crate) fn draw_form(&mut self, form: i64) {
        self.keep_resource("/XObject", format!("/Fm{form}"), || format!("{form} 0 R"));
        self.s(&format!("/Fm{form} Do\n"));
    }

    /// Fades what is drawn next by the form: by its luminosity, or by its
    /// alpha
    pub(crate) fn set_form_mask(&mut self, form: i64, alpha: bool) {
        let n = self.core.form_mask_number(form, alpha);
        self.set_soft_mask(n);
    }

    /// Fades what is drawn next by the graphics state of the number
    pub(crate) fn set_soft_mask(&mut self, n: i64) {
        self.keep_resource("/ExtGState", format!("/SM{n}"), || format!("{n} 0 R"));
        self.s(&format!("/SM{n} gs\n"));
    }

    /// Paints the shading of the entries
    pub(crate) fn paint_shading(&mut self, shading: &str) {
        let n = self.core.shading_number(shading);
        self.keep_resource("/Shading", format!("/Sh{n}"), || format!("<< {shading} >>"));
        self.s(&format!("/Sh{n} sh\n"));
    }

    /// Sets the color of the fill, or of the stroke, in the form being drawn
    /// to the shading of the entries, by the matrix to the coordinates of the
    /// page, its six numbers written. A pattern is in the coordinates of the
    /// form it is a resource of, those of the page transformed or not, where a
    /// pattern on the page would not move with the page.
    pub(crate) fn set_pattern(&mut self, shading: &str, matrix: &str, stroke: bool) {
        let entries = format!("/Type /Pattern /PatternType 2 /Matrix [ {matrix} ] /Shading << {shading} >>");
        let value = format!("<< {entries} >>");
        let n = self.core.pattern_number(entries);
        self.keep_resource("/Pattern", format!("/P{n}"), || value);
        if stroke {
            self.s(&format!("/Pattern CS\n/P{n} SCN\n"));
            self.page.pen_color_written = false;
        } else {
            self.s(&format!("/Pattern cs\n/P{n} scn\n"));
            self.page.brush_color_written = false;
        }
    }
}

impl Core {
    /// The number of the object of the form of the content, written unless
    /// one is that is the same
    fn form_number(&mut self, bbox: &str, group: &str, content: Vec<u8>, resources: &[Resource]) -> i64 {
        let mut key = format!("{bbox}\n{group}\n").into_bytes();
        key.extend_from_slice(&content);
        if let Some(&n) = self.forms.get(&key) {
            return n;
        }
        let mut dict = format!("<< /Type /XObject /Subtype /Form /BBox [ {bbox} ]");
        if !group.is_empty() {
            dict += &format!(" /Group << /S /Transparency /CS {group} >>");
        }
        dict += " /Resources <<";
        for category in ["/ExtGState", "/Font", "/Pattern", "/Shading", "/XObject"] {
            let mut found = false;
            for resource in resources.iter().filter(|r| r.category == category) {
                if !found {
                    dict += &format!(" {category} <<");
                    found = true;
                }
                for part in [" ", &resource.name, " ", &resource.value] {
                    dict += part;
                }
            }
            if found {
                dict += " >>";
            }
        }
        dict += " >>";
        if self.compression {
            dict += " /Filter /FlateDecode";
        }
        let stream = self.crypt_owned(if self.compression { deflate(&content) } else { content });
        self.new_obj();
        self.s(&dict);
        self.s(&format!(" /Length {} >>\nstream\n", stream.len()));
        self.bytes_owned(stream);
        self.s("\nendstream\n");
        self.end_obj();
        let n = self.obj_number();
        self.forms.insert(key, n);
        self.form_numbers.push(n);
        n
    }

    /// The number of the object of the graphics state whose soft mask is the
    /// form: its luminosity, or its alpha
    fn form_mask_number(&mut self, form: i64, alpha: bool) -> i64 {
        let kind = if alpha { "/Alpha" } else { "/Luminosity" };
        let entries = format!("<< /Type /ExtGState /SMask << /Type /Mask /S {kind} /G {form} 0 R >> >>");
        if let Some(&n) = self.soft_masks.get(&entries) {
            return n;
        }
        self.new_obj();
        self.s(&entries);
        self.s("\n");
        self.end_obj();
        let n = self.obj_number();
        self.soft_masks.insert(entries, n);
        n
    }

    /// The number of the pattern of the entries, /P1 and on, one for each
    /// however often it is drawn with
    fn pattern_number(&mut self, entries: String) -> i64 {
        let next = self.patterns.len() as i64 + 1;
        *self.patterns.entry(entries).or_insert(next)
    }
}
