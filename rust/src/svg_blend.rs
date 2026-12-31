//! The blend modes of an SVG image, the mix-blend-mode of its elements and the
//! mode of a feBlend, and the groups in which what is blended is mixed.
//!
//! An element with a blend mode is one path or one group that carries it. What
//! is blended is mixed with what is under it up to the element it is in that
//! isolates it, whose group is isolated then, or else the whole image.

use crate::svg_image::{Group, NONE, Output, SvgClip, SvgPath, new_path, shared};

/// The name of a blend mode in the PDF, or "" for the normal one, which needs
/// none
pub(crate) type BlendMode = &'static str;

/// The blend modes of the PDF by their names in SVG
pub(crate) const BLEND_MODES: [(&str, BlendMode); 18] = [
    ("normal", ""),
    ("initial", ""),
    ("unset", ""),
    ("multiply", "Multiply"),
    ("screen", "Screen"),
    ("overlay", "Overlay"),
    ("darken", "Darken"),
    ("lighten", "Lighten"),
    ("color-dodge", "ColorDodge"),
    ("color-burn", "ColorBurn"),
    ("hard-light", "HardLight"),
    ("soft-light", "SoftLight"),
    ("difference", "Difference"),
    ("exclusion", "Exclusion"),
    ("hue", "Hue"),
    ("saturation", "Saturation"),
    ("color", "Color"),
    ("luminosity", "Luminosity"),
];

/// The blend mode of the name in SVG, or None for a name that is none
pub(crate) fn blend_mode(name: &str) -> Option<BlendMode> {
    BLEND_MODES.iter().find(|(svg, _)| *svg == name).map(|&(_, mode)| mode)
}

/// How what an element draws is put on what is under it
pub(crate) struct Compositing {
    pub(crate) opacity: f64,
    pub(crate) blend: BlendMode,
    /// What is blended in it is mixed with what is in it alone
    pub(crate) isolates: bool,
    /// Its clip path waits until it is drawn, and is that of a mask or None
    pub(crate) clips: bool,
    pub(crate) clip: Option<SvgClip>,
}

/// The color space of a transparency group, and whether what is in it is
/// blended with what is in it alone
pub(crate) fn group_space(isolated: bool) -> &'static str {
    if isolated { "/DeviceRGB /I true" } else { "/DeviceRGB" }
}

impl Output {
    /// How many of the paths since before paint something, and where the last
    /// one that does is
    pub(crate) fn painted_since(&self, before: usize) -> (usize, usize) {
        let paints = |p: &SvgPath| {
            p.group.is_some() || p.text.is_some() || p.picture.is_some() || p.fill != NONE || p.stroke != NONE
        };
        let (mut painted, mut last) = (0, before);
        for (i, path) in self.paths.iter().enumerate().skip(before) {
            if paints(path) {
                painted += 1;
                last = i;
            }
        }
        (painted, last)
    }

    /// Makes the paths since before one group, and returns it
    pub(crate) fn group_since(&mut self, before: usize) -> &mut SvgPath {
        let paths = shared(self.paths.split_off(before));
        self.clip_shapes.extend(paths.iter().cloned());
        let mut path = new_path(Vec::new());
        path.group = Some(Group { paths, opacity: 1.0, mask: None, mask_alpha: false, mask_linear: false });
        self.paths.push(path);
        &mut self.paths[before]
    }

    /// Makes the paths since before, some of which are blended, a group in which
    /// they are blended with one another alone, unless they are one already:
    /// that of a filter or a mask
    pub(crate) fn isolate(&mut self, before: usize) {
        match &self.paths[before..] {
            [] => {}
            [path] if path.isolated && path.blend.is_empty() => {}
            _ => self.group_since(before).isolated = true,
        }
    }

    /// Blends what an element drew, the paths since before, as one: a shape of
    /// only a fill or only a stroke by itself, and anything else as a group. It
    /// returns false when nothing was drawn.
    pub(crate) fn blend(&mut self, mode: BlendMode, before: usize) -> bool {
        let (painted, last) = self.painted_since(before);
        if painted == 0 {
            return false;
        }
        let path = &self.paths[last];
        let mut one = painted == 1 && path.blend.is_empty() && path.text.is_none();
        if one && path.group.is_none() && path.picture.is_none() {
            one = (path.fill == NONE || path.stroke == NONE) && path.pattern.is_none() && path.stroke_pattern.is_none();
        }
        if one {
            self.paths[last].blend = mode;
        } else {
            let group = self.group_since(before);
            group.isolated = true;
            group.blend = mode;
        }
        true
    }
}
