//! The names of the faces of the built-in families, as the JSON's font
//! loader is asked for them: a face of a weight that a static file has,
//! as that file is named (IBMPlexSans-SemiBold, CascadiaMono-Regular), any
//! other as IBMPlexSans-wght350-wdth87.5. A loader of static files, as
//! the native one of fonts/, finds the first; the WebAssembly module makes
//! every one an instance of its variable font, as BuiltinFonts does.

use crate::varfont::VariableFont;
use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

/// The weights of the faces of static files, by their names' styles
const STYLES: [(&str, f64); 8] = [
    ("Thin", 100.0),
    ("ExtraLight", 200.0),
    ("Light", 300.0),
    ("Regular", 400.0),
    ("Text", 450.0),
    ("Medium", 500.0),
    ("SemiBold", 600.0),
    ("Bold", 700.0),
];

/// The width of a face that is not condensed, of every static file
pub const NORMAL_WIDTH: f64 = 100.0;

/// The name of a face of the family of the file prefix (IBMPlexSans) at
/// the weight and the width
pub fn face_name(file: &str, weight: f64, width: f64, italic: bool) -> String {
    if width == NORMAL_WIDTH
        && let Some((style, _)) = STYLES.iter().find(|(_, w)| *w == weight)
    {
        return match (*style, italic) {
            (_, false) => format!("{file}-{style}"),
            ("Regular", true) => format!("{file}-Italic"),
            (_, true) => format!("{file}-{style}Italic"),
        };
    }
    format!("{file}-wght{weight}-wdth{width}{}", if italic { "-Italic" } else { "" })
}

/// A face of a name face_name makes: its family's file prefix, weight,
/// width and slant
#[derive(Debug, PartialEq)]
pub struct Face<'a> {
    pub file: &'a str,
    pub weight: f64,
    pub width: f64,
    pub italic: bool,
}

/// The face of a name face_name makes, or None for another name
pub fn face_of(name: &str) -> Option<Face<'_>> {
    let (file, style) = name.split_once('-')?;
    if let Some(rest) = style.strip_prefix("wght") {
        let (rest, italic) = match rest.strip_suffix("-Italic") {
            Some(r) => (r, true),
            None => (rest, false),
        };
        let (weight, width) = rest.split_once("-wdth")?;
        let (weight, width) = (weight.parse::<f64>().ok()?, width.parse::<f64>().ok()?);
        if !weight.is_finite() || !width.is_finite() {
            return None;
        }
        return Some(Face { file, weight, width, italic });
    }
    let (upright, italic) = match style.strip_suffix("Italic") {
        Some("") => ("Regular", true),
        Some(s) => (s, true),
        None => (style, false),
    };
    let (_, weight) = STYLES.iter().find(|(s, _)| *s == upright)?;
    Some(Face { file, weight: *weight, width: NORMAL_WIDTH, italic })
}

/// The variable fonts of the built-in faces, each read the first time
/// one of its faces is asked for, and its instances kept by its
/// VariableFont, up to 4 MB of them: IBM Plex Sans upright and italic,
/// Cascadia Mono upright, as the WebAssembly module carries them
pub struct BuiltinFonts {
    fonts: [Builtin; 3],
}

/// A variable font of the built-in faces: their files' prefix, its slant,
/// its bytes, and the font read from them the first time
type Builtin = (&'static str, bool, Cow<'static, [u8]>, OnceLock<Option<VariableFont>>);

impl BuiltinFonts {
    /// Of the bytes of IBM Plex Sans Var's upright and italic and of
    /// Cascadia Mono's variable font
    pub fn new(
        plex_sans: Cow<'static, [u8]>,
        plex_sans_italic: Cow<'static, [u8]>,
        cascadia_mono: Cow<'static, [u8]>,
    ) -> Self {
        BuiltinFonts {
            fonts: [
                ("IBMPlexSans", false, plex_sans, OnceLock::new()),
                ("IBMPlexSans", true, plex_sans_italic, OnceLock::new()),
                ("CascadiaMono", false, cascadia_mono, OnceLock::new()),
            ],
        }
    }

    /// Of the files of the folder of the crate's fonts (fonts/)
    pub fn from_folder(fonts: &std::path::Path) -> std::io::Result<Self> {
        let read = |path: &str| std::fs::read(fonts.join(path)).map(Cow::Owned);
        Ok(BuiltinFonts::new(
            read("IBMPlexSansVar/IBM Plex Sans Var-Roman.ttf")?,
            read("IBMPlexSansVar/IBM Plex Sans Var-Italic.ttf")?,
            read("CascadiaMonoVar/CascadiaMono.ttf")?,
        ))
    }

    /// The face of the name (face_name): the instance of its variable font
    /// at its weight, and at its width when the font has a width axis, the
    /// same Arc while it is kept; None for a face of no font here, such as
    /// Cascadia Mono's italic
    pub fn face(&self, name: &str) -> Option<Arc<[u8]>> {
        let face = face_of(name)?;
        let (_, _, bytes, font) =
            self.fonts.iter().find(|(file, italic, _, _)| *file == face.file && *italic == face.italic)?;
        let font = font.get_or_init(|| VariableFont::new(bytes).ok()).as_ref()?;
        let mut axes = vec![("wght", face.weight as f32)];
        if font.axes().iter().any(|a| a.tag == "wdth") {
            axes.push(("wdth", face.width as f32));
        }
        font.instance(&axes).ok()
    }
}

/// The variable fonts in the module: IBM Plex Sans upright and italic
/// (weight 100 to 700, width 85 to 100), the family of nearly every
/// document made by a program, and Cascadia Mono upright (weight 200 to
/// 700), for Markdown's code (bold in a heading). Each face is an instance
/// of one (builtin_faces), made the first time it is asked for and kept
/// (13 December 2026: in place of 4 static faces of Plex Sans and 2 of
/// Cascadia Mono; 714 KB of fonts compressed before, 905 KB after, for
/// every weight). Plex Serif and Cascadia Mono's italics, which few
/// documents use, are files of the package (npm/fonts), given in the
/// options as any font; PDFjet Pro's module carries them
#[cfg(feature = "bundled-fonts")]
const BUNDLED: Option<[&[u8]; 3]> = Some([
    include_bytes!("../fonts/IBMPlexSansVar/IBM Plex Sans Var-Roman.ttf"),
    include_bytes!("../fonts/IBMPlexSansVar/IBM Plex Sans Var-Italic.ttf"),
    include_bytes!("../fonts/CascadiaMonoVar/CascadiaMono.ttf"),
]);
#[cfg(not(feature = "bundled-fonts"))]
const BUNDLED: Option<[&[u8]; 3]> = None;

/// A built-in face's bytes, by its name (builtin_faces): the instance of
/// its variable font at its weight and width, made the first time and kept,
/// up to 4 MB of instances of each font, so that the same Arc is given
/// again while it is kept (font.rs's caches are by the bytes' address: an
/// Arc made for each document missed them, and each document's fonts
/// stayed, 0.85 MB a document, 2 December 2026); None for a face the
/// module has not, such as Cascadia Mono's italic, and None for every
/// face without the feature bundled-fonts
pub fn bundled_face(name: &str) -> Option<Arc<[u8]>> {
    use std::borrow::Cow::Borrowed;
    static FONTS: std::sync::OnceLock<Option<BuiltinFonts>> = std::sync::OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        BUNDLED.map(|[sans, italic, mono]| BuiltinFonts::new(Borrowed(sans), Borrowed(italic), Borrowed(mono)))
    });
    fonts.as_ref()?.face(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_of_the_faces() {
        assert_eq!(face_name("IBMPlexSans", 400.0, 100.0, false), "IBMPlexSans-Regular");
        assert_eq!(face_name("IBMPlexSans", 400.0, 100.0, true), "IBMPlexSans-Italic");
        assert_eq!(face_name("IBMPlexSans", 700.0, 100.0, true), "IBMPlexSans-BoldItalic");
        assert_eq!(face_name("IBMPlexSans", 600.0, 100.0, false), "IBMPlexSans-SemiBold");
        assert_eq!(face_name("CascadiaMono", 700.0, 100.0, false), "CascadiaMono-Bold");
        assert_eq!(face_name("IBMPlexSans", 350.0, 100.0, false), "IBMPlexSans-wght350-wdth100");
        assert_eq!(face_name("IBMPlexSans", 400.0, 87.5, true), "IBMPlexSans-wght400-wdth87.5-Italic");
    }

    #[test]
    fn a_name_read_back() {
        for (weight, width, italic) in
            [(400.0, 100.0, false), (700.0, 100.0, true), (350.0, 100.0, false), (450.0, 85.0, true)]
        {
            let name = face_name("IBMPlexSans", weight, width, italic);
            assert_eq!(face_of(&name), Some(Face { file: "IBMPlexSans", weight, width, italic }), "{name}");
        }
        assert_eq!(face_of("IBMPlexSans-Heavy"), None);
        assert_eq!(face_of("IBMPlexSans"), None);
        assert_eq!(face_of("IBMPlexSans-wghtNaN-wdth100"), None);
        assert_eq!(face_of("IBMPlexSans-wght400"), None);
    }
}
