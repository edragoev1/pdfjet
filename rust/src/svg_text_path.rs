//! The texts of an SVG file on a path, a textPath element: its letters are
//! placed one by one along the path, each turned the way the path goes there.
//!
//! The numbers are those of Go's svgtextpath.go, each operation in its order.

use crate::font::{Font, f};
use crate::strings::trim_space;
use crate::svg_image::{
    Attributes, Matrix, R, Reader, State, SvgImage, SvgText, TextRun, multiply, new_state, parse_svg_length,
    parse_svg_transform, reversed, runes_of, shape_operations, steady, svg_href, svg_text_length, transform_all,
    transform_point,
};
use crate::svg_path_data::{PathOp, parse_go_float};
use crate::svg_pattern::short;
use crate::trig;
use crate::xml_parser::NodeId;
use std::collections::hash_map::Entry;
use std::rc::Rc;

/// The path of a textPath element, in the user space of its text: its lines
/// and curves, each with how far along the path it starts
pub struct Curve {
    pieces: Vec<Piece>,
    pub(crate) length: f64,
    /// Where the text after the textPath goes on
    pub(crate) end: (f64, f64),
    /// The pathLength of the path, or 0
    pub(crate) given: f64,
}

/// How many chords the length of a curve is measured along
const STEPS: usize = 16;

/// A line or a curve of a path; a line has two points
struct Piece {
    x: [f64; 4],
    y: [f64; 4],
    line: bool,
    /// How far along the path it starts, and how long it is
    start: f64,
    length: f64,
}

/// A textPath element: its path, and how far along it its text starts
pub struct TextCurve {
    pub(crate) curve: Rc<Curve>,
    pub(crate) start: f64,
}

/// A character of a text on a path, with the marks on it: where it starts, on
/// its baseline, which way it goes, and its width
#[derive(Clone)]
pub(crate) struct Letter {
    pub(crate) text: Vec<u32>,
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) cos: f64,
    pub(crate) sin: f64,
    pub(crate) width: f64,
    /// How much wider than it is it is drawn
    pub(crate) stretch: f64,
}

impl Letter {
    /// The characters where they start at the point, as wide as they are
    pub(crate) fn at(text: Vec<u32>, x: f64, y: f64) -> Letter {
        Letter { text, x, y, cos: 1.0, sin: 0.0, width: 0.0, stretch: 1.0 }
    }

    /// The matrix from the space of the letter, where it starts at 0,0, to that
    /// of the text
    pub(crate) fn matrix(&self) -> Matrix {
        [self.cos * self.stretch, self.sin * self.stretch, -self.sin, self.cos, self.x, self.y]
    }
}

/// A string of a text and the text matrix it is drawn with
pub(crate) struct TextPiece {
    pub(crate) text: Vec<u32>,
    pub(crate) matrix: [f64; 6],
}

/// The length of the vector. Not hypot, whose last bit is not the same in
/// every port.
pub(crate) fn distance(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

/// The value of a cubic curve at t, and how fast it changes
pub(crate) fn cubic_at(p: &[f64; 4], t: f64) -> (f64, f64) {
    let mix = |a: f64, b: f64| a + t * (b - a);
    let (a, b, c) = (mix(p[0], p[1]), mix(p[1], p[2]), mix(p[2], p[3]));
    let (a, b) = (mix(a, b), mix(b, c));
    (mix(a, b), b - a)
}

impl Piece {
    /// How far along the curve each of its chords starts, and how long the
    /// curve is
    fn lengths(&self) -> [f64; STEPS + 1] {
        let mut lengths = [0.0; STEPS + 1];
        let (mut x, mut y) = (self.x[0], self.y[0]);
        for i in 1..=STEPS {
            let (to_x, to_y, _, _) = self.at(i as f64 / STEPS as f64);
            lengths[i] = lengths[i - 1] + distance(to_x - x, to_y - y);
            (x, y) = (to_x, to_y);
        }
        lengths
    }

    /// The point of the piece at t, from 0 to 1, and the way it goes there
    fn at(&self, t: f64) -> (f64, f64, f64, f64) {
        if self.line {
            let (dx, dy) = (self.x[1] - self.x[0], self.y[1] - self.y[0]);
            return (self.x[0] + t * dx, self.y[0] + t * dy, dx, dy);
        }
        let ((x, dx), (y, dy)) = (cubic_at(&self.x, t), cubic_at(&self.y, t));
        (x, y, dx, dy)
    }
}

impl Curve {
    /// The path of the operations, or None for one of no length
    pub(crate) fn new(operations: &[PathOp]) -> Option<Curve> {
        let mut curve = Curve { pieces: Vec::new(), length: 0.0, end: (0.0, 0.0), given: 0.0 };
        let (mut x, mut y, mut start_x, mut start_y) = (0.0, 0.0, 0.0, 0.0);
        let line = |x: f64, y: f64, to_x: f64, to_y: f64| Piece {
            x: [x, to_x, 0.0, 0.0],
            y: [y, to_y, 0.0, 0.0],
            line: true,
            start: 0.0,
            length: distance(to_x - x, to_y - y),
        };
        for op in operations {
            let (mut to_x, mut to_y) = (op.x, op.y);
            match op.cmd {
                'M' => (start_x, start_y) = (to_x, to_y),
                'L' => curve.add(line(x, y, to_x, to_y)),
                'C' => {
                    let mut piece = Piece {
                        x: [x, op.x1, op.x2, to_x],
                        y: [y, op.y1, op.y2, to_y],
                        line: false,
                        start: 0.0,
                        length: 0.0,
                    };
                    piece.length = piece.lengths()[STEPS];
                    curve.add(piece);
                }
                'Z' => {
                    (to_x, to_y) = (start_x, start_y);
                    curve.add(line(x, y, to_x, to_y));
                }
                _ => {}
            }
            (x, y) = (to_x, to_y);
        }
        curve.end = (x, y);
        (!curve.pieces.is_empty() && !curve.length.is_infinite()).then_some(curve)
    }

    fn add(&mut self, mut piece: Piece) {
        if !piece.length.is_finite() || piece.length <= 0.0 {
            return; // Nothing can be on it, and it has no direction
        }
        piece.start = self.length;
        self.length += piece.length;
        self.pieces.push(piece);
    }

    /// The point of the path that far along it, and the cosine and the sine of
    /// the way it goes there; None before its start and past its end
    fn at(&self, along: f64) -> Option<[f64; 4]> {
        if !(along >= 0.0 && along <= self.length) {
            return None;
        }
        let piece = &self.pieces[self.pieces.partition_point(|piece| piece.start <= along) - 1];
        let along = (along - piece.start).min(piece.length);
        let mut t = along / piece.length;
        if !piece.line {
            let lengths = piece.lengths();
            let mut step = 1;
            while step < STEPS && lengths[step] < along {
                step += 1;
            }
            let chord = lengths[step] - lengths[step - 1];
            t = (step - 1) as f64 / STEPS as f64;
            if chord > 0.0 {
                t += (along - lengths[step - 1]) / chord / STEPS as f64;
            }
        }
        let (x, y, mut dx, mut dy) = piece.at(t);
        if dx == 0.0 && dy == 0.0 {
            // The end of a curve whose control point is there too
            (_, _, dx, dy) = piece.at(if t > 0.5 { t - 1e-3 } else { t + 1e-3 });
        }
        let length = distance(dx, dy);
        if length.is_nan() || length <= 0.0 {
            return Some([x, y, 1.0, 0.0]);
        }
        Some([x, y, dx / length, dy / length])
    }
}

impl TextRun {
    /// Places the letters of the run, once the run is placed: on its path, as if
    /// that were a line, each with the middle of its width on the path and turned
    /// the way the path goes there, or in a line. One whose middle is before the
    /// start of the path or past its end is not drawn.
    pub(crate) fn place_letters(&mut self, font: &Font) {
        let text = runes_of(self.drawn());
        let clusters = clusters(&text);
        let mut letters = Vec::with_capacity(clusters.len());
        let mut along = self.px;
        let angle = self.turn * std::f64::consts::PI / 180.0;
        let (turn_cos, turn_sin) = (steady(trig::cos(angle)), steady(trig::sin(angle)));
        for (i, &cluster) in clusters.iter().enumerate() {
            let width = font.string_width(self.font_size, cluster);
            let mut letter = Letter { width, stretch: self.stretch, ..Letter::at(cluster.to_vec(), along, self.py) };
            let half = width * self.stretch / 2.0;
            let middle = along + half;
            along += self.spaced(font, &clusters, i);
            if let Some(curve) = &self.curve {
                let Some([x, y, cos, sin]) = curve.curve.at(middle).filter(|_| cluster != [0x20]) else { continue };
                (letter.cos, letter.sin) = (cos, sin);
                letter.x = x - cos * half - sin * self.py;
                letter.y = y - sin * half + cos * self.py;
            }
            if self.turn != 0.0 {
                let (cos, sin) = (letter.cos, letter.sin);
                letter.cos = cos * turn_cos - sin * turn_sin;
                letter.sin = sin * turn_cos + cos * turn_sin;
            }
            letters.push(letter);
        }
        self.letters = Some(letters);
    }

    /// How far the next of the characters is from one of them, the kerning
    /// between them in it
    pub(crate) fn advance(&self, font: &Font, clusters: &[&[u32]], i: usize) -> f64 {
        let Some(next) = clusters.get(i + 1) else { return font.string_width(self.font_size, clusters[i]) };
        let both = [clusters[i], next].concat();
        f(font.string_width(self.font_size, &both) - font.string_width(self.font_size, next))
    }

    /// The corners of the run, from above its baseline to below it, or those of
    /// each of its letters placed one by one, in the user space of the text
    pub(crate) fn corners(&self, above: f64, below: f64) -> Vec<(f64, f64)> {
        let Some(letters) = &self.letters else {
            let (top, bottom, right) = (f(self.py - above), f(self.py + below), f(self.px + self.width));
            return vec![(self.px, top), (right, top), (self.px, bottom), (right, bottom)];
        };
        let mut corners = Vec::with_capacity(4 * letters.len());
        for letter in letters {
            let m = letter.matrix();
            for (x, y) in [(0.0, -above), (letter.width, -above), (0.0, below), (letter.width, below)] {
                corners.push(transform_point(&m, x, y));
            }
        }
        corners
    }
}

/// Whether the character is one with that before it: a mark, a joiner or one that
/// is not drawn
pub(crate) fn is_continued(c: u32) -> bool {
    use crate::characters::{is_ignorable, is_joiner_or_rlm};
    crate::otf::is_mark(c) || is_joiner_or_rlm(c) || is_ignorable(c)
}

/// The characters of the text, each with the marks, the joiners and what else
/// is not drawn after it
pub(crate) fn clusters(text: &[u32]) -> Vec<&[u32]> {
    let mut clusters = Vec::with_capacity(text.len());
    let mut start = 0;
    for (i, &c) in text.iter().enumerate() {
        if i > start && !is_continued(c) {
            clusters.push(&text[start..i]);
            start = i;
        }
    }
    if start < text.len() {
        clusters.push(&text[start..]);
    }
    clusters
}

impl SvgImage {
    /// The text matrix that takes glyphs, whose y goes up, from the user space
    /// of the text, where they start at the point, to the page
    fn matrix_at(&self, m: &Matrix, px: f64, py: f64, page_height: f64) -> [f64; 6] {
        [
            f(m[0]),
            f(-m[1]),
            f(-m[2]),
            f(m[3]),
            f(f(m[0] * px + m[2] * py + m[4]) + self.x),
            f(page_height - f(f(m[1] * px + m[3] * py + m[5]) + self.y)),
        ]
    }

    /// The text matrix of the run on the page, at the location of the image
    pub fn text_matrix(&self, text: &SvgText, run: &TextRun, page_height: f64) -> [f64; 6] {
        self.matrix_at(&text.matrix, run.px, run.py, page_height)
    }

    /// What is drawn of the run on the page: its characters, or each of its
    /// letters placed one by one
    pub(crate) fn text_pieces(&self, text: &SvgText, run: &TextRun, page_height: f64) -> Vec<TextPiece> {
        let Some(letters) = &run.letters else {
            return vec![TextPiece { text: runes_of(run.drawn()), matrix: self.text_matrix(text, run, page_height) }];
        };
        let piece = |letter: &Letter| {
            let mut m = multiply(&text.matrix, &letter.matrix());
            (m[4], m[5]) = (0.0, 0.0);
            let mut matrix = self.matrix_at(&m, 0.0, 0.0, page_height);
            // Where it starts, as a run that is not on a path
            let at = self.matrix_at(&text.matrix, letter.x, letter.y, page_height);
            (matrix[4], matrix[5]) = (at[4], at[5]);
            TextPiece { text: letter.text.clone(), matrix }
        };
        letters.iter().map(piece).collect()
    }
}

/// Whether a PDF can hold the matrices of the text
pub(crate) fn pieces_are_writable(pieces: &[TextPiece]) -> bool {
    pieces.iter().all(|piece| piece.matrix.iter().all(|&v| crate::fastfloat::is_writable(v)))
}

impl Reader {
    /// The path of a textPath element and where its text starts on it, or None
    /// for one with no path, whose text is not drawn: its path attribute, or the
    /// shape its href names, with the transform of the shape
    pub(crate) fn text_curve(&mut self, node: NodeId, state: &State) -> R<Option<Rc<TextCurve>>> {
        let doc = self.doc.clone();
        let element = &doc.nodes[node];
        let value = |name: &str| crate::svg_image::attribute(&element.attributes, name).unwrap_or("");
        let reversed_path = trim_space(value("side")) == "right";
        let data = element.attribute("path");
        let source = match data {
            Some(_) => node,
            None => match self.ids.get(&svg_href(&element.attributes)) {
                Some(&source) => source,
                None => return Ok(None),
            },
        };
        let key = (source, reversed_path);
        if let Entry::Vacant(entry) = self.curves.entry(key) {
            let (mut name, mut attributes) = ("path", Attributes::default());
            match data {
                Some(data) => attributes.set("d", data.to_string()),
                None => (name, attributes) = (doc.nodes[source].local_name(), Attributes::of(&doc.nodes[source])),
            }
            let mut path = new_state();
            path.viewport = state.viewport;
            let mut operations = shape_operations(name, &attributes, &path);
            if let Some(matrix) = parse_svg_transform(attributes.or_empty("transform"), None) {
                transform_all(&matrix, &mut operations);
            }
            if reversed_path {
                operations = reversed(&operations);
            }
            let mut curve = Curve::new(&operations);
            if let Some(curve) = &mut curve {
                curve.given = parse_svg_length(attributes.or_empty("pathLength")).filter(|&l| l > 0.0).unwrap_or(0.0);
            }
            entry.insert(curve.map(Rc::new));
        }
        let Some(curve) = self.curves[&key].clone() else { return Ok(None) };
        let mut start = 0.0;
        let offset = trim_space(short(value("startOffset")));
        if let Some(percent) = offset.strip_suffix('%') {
            if let Some(value) = parse_go_float(percent, false) {
                start = value / 100.0 * curve.length;
            }
        } else {
            let value = svg_text_length(offset, state);
            if !value.is_nan() {
                start = if curve.given > 0.0 { value * curve.length / curve.given } else { value };
            }
        }
        Ok(Some(Rc::new(TextCurve { curve, start: if start.is_finite() { start } else { 0.0 } })))
    }
}
