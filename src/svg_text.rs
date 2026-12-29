//! The texts of an SVG: the runs of the characters of a text element and of the
//! tspan elements in it, and where they are.

use crate::font::{Font, FontId, f};
use crate::strings::{fields, trim_space};
use crate::svg_gradient::{Gradient, GradientFill, max, min};
use crate::svg_image::{
    Attributes, BLACK, Builder, Choice, Matrix, NONE, R, Reader, SvgPath, are_chosen, clip_operations, depth_error,
    determinant, new_path, new_state, rune_count, transform_point,
};
use crate::svg_path_data::{PathOp, new_path_op, parse_go_float};
use crate::svg_pattern::{Pattern, PatternFill};
use crate::svg_state::{Baseline, LINE_THROUGH, OVERLINE, State, TextLine, UNDERLINE};
use crate::svg_text_path::{Letter, TextCurve, clusters, is_continued};
use crate::xml_parser::{Content, NodeId};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// What a run counts for as operations, as it is as large as some
const RUN_COST: i64 = 8;
/// What a gradient or a pattern of a run counts for: each run has its own
const PAINT_COST: i64 = 50;

/// Where a text or a tspan element puts its characters, those in the elements
/// in it among them: its x, y, dx, dy and rotate, one value for each character
/// (SVG 1.1 section 10.5). The last rotate is that of the rest.
#[derive(Default)]
pub(crate) struct TextPlaces {
    at: [Vec<f64>; 4],
    rotate: Vec<f64>,
    /// The characters placed so far
    count: Cell<usize>,
}

/// The textLength of an element, which its characters are spread or stretched
/// to
pub(crate) struct TextFit {
    length: f64,
    /// The lengthAdjust: the glyphs are stretched too
    glyphs: bool,
    /// That of an element around it, or None
    outer: Option<Rc<TextFit>>,
}

/// The runs that a textLength is of, and whether they are fitted to it
struct TextFitted {
    fit: Rc<TextFit>,
    first: usize,
    end: usize,
    depth: usize,
    fitted: bool,
}

/// The textLengths of a run, that of the closest element first
fn fits_of(run: &TextRun) -> impl Iterator<Item = &Rc<TextFit>> {
    std::iter::successors(run.fit.as_ref(), |fit| fit.outer.as_ref())
}

/// The characters of a text or a tspan element between the elements in it
#[derive(Clone)]
pub struct TextRun {
    pub text: String,
    /// Where the run starts, if it says, or NaN: a new chunk
    pub x: f64,
    pub y: f64,
    /// How far it moves from where the run before it ends
    pub dx: f64,
    pub dy: f64,
    pub font_size: f64,
    pub weight: f64,
    pub italic: bool,
    pub family: usize,
    /// 0 start, 1 middle, 2 end
    pub anchor: i64,
    pub(crate) baseline: Baseline,
    /// The baseline-shift, upwards
    pub(crate) shift: f64,
    pub(crate) letter_spacing: f64,
    pub(crate) word_spacing: f64,
    /// The rotate of its characters, in degrees
    pub(crate) turn: f64,
    /// Its white space is not collapsed
    pub(crate) keeps_spaces: bool,
    /// Of its element and those around it, the closest last
    pub(crate) places: Vec<Rc<TextPlaces>>,
    /// The textLength of the closest of them that has one, or None
    pub(crate) fit: Option<Rc<TextFit>>,
    /// Its text-decoration
    pub(crate) lines: Vec<TextLine>,
    pub fill: i64,
    pub stroke: i64,
    pub fill_alpha: f64,
    pub stroke_alpha: f64,
    /// In the user space of the text element
    pub stroke_width: f64,
    /// The gradient the fill is, or None
    pub fill_gradient: Option<Rc<Gradient>>,
    /// The gradient the stroke is, or None
    pub stroke_gradient: Option<Rc<Gradient>>,
    /// The same of a pattern, without where its tiles are
    pub(crate) fill_pattern: Option<PatternFill>,
    pub(crate) stroke_pattern: Option<PatternFill>,
    pub stroke_first: bool,
    pub miter_limit: f64,
    pub line_join: i64,
    /// It keeps its place in the text, and a clip path leaves it out
    pub invisible: bool,
    /// Those of its element, and of the text
    pub choices: Vec<Choice>,
    /// The text as read, of a text with languages
    pub read: String,
    /// Where the run is placed: its start, on its baseline, and its width
    pub px: f64,
    pub py: f64,
    pub width: f64,
    pub font: Option<FontId>,
    /// How far apart its characters are, besides their widths, and how much
    /// wider than they are, as its spacing and its textLength ask
    pub(crate) spacing: f64,
    pub(crate) stretch: f64,
    /// Of the characters in a textPath: its path, where px and py are along it
    /// and off it
    pub(crate) curve: Option<Rc<TextCurve>>,
    /// The characters placed one by one, on a path, turned or spaced, once they
    /// are placed, or None
    pub(crate) letters: Option<Vec<Letter>>,
}

/// The text of a text element: its runs, in the user space of the element, as
/// its matrix places it. The runs are placed when the text is drawn, as their
/// widths are those of the font it is drawn with.
pub struct SvgText {
    pub matrix: Matrix,
    /// Of the svg element it is in, in user units, for its gradients
    viewport: [f64; 2],
    pub runs: Vec<TextRun>,
    /// A tspan has a systemLanguage: an image is read before the language is
    /// known, so all the runs are kept as they were read, and the ones drawn are
    /// chosen, placed and collapsed when it is drawn
    languages: bool,
    pub(crate) all: Option<Vec<TextRun>>,
    /// Two corners of its bounding box, once it is placed
    bx: Vec<PathOp>,
    /// Of what is being read: the textPath, or None, the places of the elements,
    /// and the textLength, or None
    curve: Option<Rc<TextCurve>>,
    places: Vec<Rc<TextPlaces>>,
    fit: Option<Rc<TextFit>>,
}

fn same<T>(a: &Option<Rc<T>>, b: &Option<Rc<T>>) -> bool {
    a.as_ref().map(Rc::as_ptr) == b.as_ref().map(Rc::as_ptr)
}

/// A line of white space or a space, as XML has them
fn is_space(ch: char) -> bool {
    matches!(ch, '\n' | '\r' | '\t' | ' ')
}

impl SvgText {
    fn new(matrix: Matrix, viewport: [f64; 2]) -> SvgText {
        SvgText {
            matrix,
            viewport,
            runs: Vec::new(),
            languages: false,
            all: None,
            bx: Vec::new(),
            curve: None,
            places: Vec::new(),
            fit: None,
        }
    }

    /// Whether the text has glyphs for a clip path to clip with
    pub fn clips(&self) -> bool {
        self.runs.iter().any(run_clips)
    }

    /// The text of the runs, and of all of them when it has languages
    pub(crate) fn of_runs(&self, runs: Vec<TextRun>, all: Option<Vec<TextRun>>) -> SvgText {
        let bx = self.bx.clone();
        SvgText { runs, all, languages: self.languages, bx, ..SvgText::new(self.matrix, self.viewport) }
    }

    /// The text, once it is placed, with what is made of each of its runs. Those
    /// of the other languages are made too, as Go counts them, but not kept.
    pub(crate) fn with_runs(&self, mut made: impl FnMut(&TextRun) -> TextRun) -> SvgText {
        let runs = self.runs.iter().map(&mut made).collect();
        for run in self.all.iter().flatten().filter(|run| !are_chosen(&run.choices)) {
            made(run);
        }
        self.of_runs(runs, None)
    }

    /// What a clip path writes for the text, as operations
    pub(crate) fn operations(&self) -> i64 {
        self.runs.iter().map(|r| 1 + rune_count(&r.text)).sum()
    }

    /// Keeps the runs as they were read, for choose
    fn keep_runs(&mut self) {
        for run in &mut self.runs {
            run.read = run.text.clone();
        }
        self.all = Some(self.runs.clone());
    }

    /// Makes the runs those of the language chosen, each where the elements
    /// chosen put it, and white space collapsed among them alone
    pub fn choose(&mut self) {
        let Some(all) = &self.all else { return };
        let chosen = all.iter().filter(|run| are_chosen(&run.choices));
        self.runs = chosen.map(|run| TextRun { text: run.read.clone(), ..run.clone() }).collect();
        self.collapse_spaces();
        self.spread();
    }

    /// Gives the characters the places of the elements they are in: a run is
    /// divided where a character has one, or a rotate, of its own. A character
    /// takes each of x, y, dx and dy from the element closest to it that has it,
    /// and a mark stays with its letter. It returns about how much it made, as
    /// operations.
    fn spread(&mut self) -> i64 {
        for places in self.runs.iter().flat_map(|run| &run.places) {
            places.count.set(0);
        }
        let mut made = 0;
        let mut runs = Vec::with_capacity(self.runs.len());
        for run in std::mem::take(&mut self.runs) {
            let mut cost = RUN_COST * (1 + run.lines.len() as i64);
            for painted in [
                run.fill_gradient.is_some() || run.fill_pattern.is_some(),
                run.stroke_gradient.is_some() || run.stroke_pattern.is_some(),
            ] {
                cost += if painted { PAINT_COST } else { 0 };
            }
            if run.curve.is_some() {
                // Whose letters have their lines each
                made += RUN_COST * run.lines.len() as i64 * rune_count(&run.text);
            }
            // Where each part starts, and where its places and its turn put it
            let mut parts = vec![(0, [f64::NAN, f64::NAN, 0.0, 0.0], 0.0)];
            for (i, c) in run.text.char_indices() {
                let mut at = [f64::NAN, f64::NAN, 0.0, 0.0];
                let mut turn = 0.0;
                let mut more = false;
                for places in &run.places {
                    let count = places.count.get();
                    for (at, values) in at.iter_mut().zip(&places.at) {
                        if let Some(&value) = values.get(count) {
                            more = true;
                            if !value.is_nan() {
                                *at = value;
                            }
                        }
                    }
                    if let Some(&last) = places.rotate.last() {
                        more = true;
                        turn = places.rotate.get(count).copied().unwrap_or(last);
                    }
                    places.count.set(count + 1);
                }
                let (start, _, turned) = parts[parts.len() - 1];
                if !more && turned == 0.0 {
                    break; // None of the characters after it has either
                }
                if i > start && is_continued(c as u32) {
                    continue;
                }
                if i > 0 {
                    let moves = !at[0].is_nan() || !at[1].is_nan() || at[2] != 0.0 || at[3] != 0.0;
                    if !moves && turn == 0.0 && turned == 0.0 {
                        continue;
                    }
                    made += cost;
                    parts.push((i, at, turn));
                } else {
                    parts[0] = (0, at, turn);
                }
            }
            if let [(_, [x, y, dx, dy], turn)] = parts[..] {
                runs.push(TextRun { x, y, dx, dy, turn, ..run }); // Not divided
                continue;
            }
            // Taken, as each part has a copy of the rest of the run
            let mut run = run;
            let text = std::mem::take(&mut run.text);
            run.read = String::new();
            for (k, &(start, [x, y, dx, dy], turn)) in parts.iter().enumerate() {
                let end = parts.get(k + 1).map_or(text.len(), |next| next.0);
                runs.push(TextRun { text: text[start..end].to_string(), x, y, dx, dy, turn, ..run.clone() });
            }
        }
        self.runs = runs;
        made
    }

    /// Fades the runs, and those of the other languages, by the opacity
    pub(crate) fn fade(&mut self, opacity: f64) {
        for run in self.runs.iter_mut().chain(self.all.iter_mut().flatten()) {
            run.fill_alpha = f(run.fill_alpha * opacity);
            run.stroke_alpha = f(run.stroke_alpha * opacity);
            for line in &mut run.lines {
                line.alpha = f(line.alpha * opacity);
            }
        }
    }

    /// Whether parts of the text are over each other: a fill and a stroke, or a
    /// line and the letters
    pub(crate) fn overlaps(&self) -> bool {
        let over =
            |run: &TextRun| !run.lines.is_empty() || run.letter_spacing < 0.0 || run.fill != NONE && run.stroke != NONE;
        self.runs.iter().any(over)
    }

    /// Collapses the white space of the runs as a browser does: a newline or a
    /// tab is a space, spaces one after the other are one, and the text has none
    /// at its start and at its end
    fn collapse_spaces(&mut self) {
        let mut space = true; // A space before the text: one at its start is left out
        for run in &mut self.runs {
            if run.keeps_spaces {
                // As xml:space="preserve" asks
                run.text = run.text.replace("\r\n", " ").replace(is_space, " ");
                if !run.text.is_empty() {
                    space = run.text.ends_with(' ');
                }
                continue;
            }
            let mut buf = String::with_capacity(run.text.len());
            for ch in run.text.chars() {
                if !is_space(ch) {
                    buf.push(ch);
                } else if !space {
                    buf.push(' ');
                }
                space = is_space(ch);
            }
            run.text = buf;
        }
        if let Some(run) = self.runs.iter_mut().rev().find(|run| !run.text.is_empty())
            && run.text.ends_with(' ')
            && !run.keeps_spaces
        {
            run.text.pop();
        }
    }

    /// Places the runs, in the user space of the text element, in the fonts they
    /// are given: each where it says or after the run before it, and each chunk,
    /// the runs from one that says where it starts to the next, moved by its
    /// width as its text-anchor asks. A textPath is a chunk too, whose x is along
    /// its path, whose dy is off it, and whose y is none; the text after it goes
    /// on from the end of the path.
    pub fn place(&mut self, fonts: &[Font]) {
        self.measure(fonts);
        let (mut x, mut y) = (0.0f64, 0.0f64);
        let mut chunk = 0; // The first run of the chunk
        // A run before has characters, and how far dy moved the text before the
        // first of them
        let (mut drawn, mut down) = (false, 0.0);
        let mut curve: Option<Rc<TextCurve>> = None;
        for i in 0..self.runs.len() {
            let run = &self.runs[i];
            let moves = !same(&run.curve, &curve);
            if i == 0 || !run.x.is_nan() || !run.y.is_nan() && run.curve.is_none() || moves {
                self.anchor(chunk, i);
                chunk = i;
            }
            let run = &mut self.runs[i];
            if moves {
                match (&run.curve, &curve) {
                    (Some(next), _) => {
                        y = down;
                        if drawn {
                            (x, y) = (0.0, 0.0);
                        }
                        x += next.start;
                    }
                    (None, Some(before)) => (x, y) = before.curve.end,
                    (None, None) => {}
                }
                curve = run.curve.clone();
            }
            if !run.x.is_nan() {
                x = run.x;
                if let Some(curve) = &curve {
                    x += curve.start;
                }
            }
            if !run.y.is_nan() && curve.is_none() {
                y = run.y;
            }
            down += run.dy;
            drawn = drawn || !run.text.is_empty();
            x += run.dx;
            y += run.dy;
            run.px = f(x);
            run.py = f(f(f(y) + run.baseline_offset(fonts)) - f(run.shift));
            x += run.width;
        }
        self.anchor(chunk, self.runs.len());
        for run in &mut self.runs {
            if let Some(font) = run.font
                && (run.curve.is_some() || run.turn != 0.0 || run.is_spaced())
            {
                run.place_letters(&fonts[font]);
            }
        }
        self.bx = self.bounds(fonts);
    }

    /// Measures the runs in their fonts, with the spacing of their characters,
    /// and spreads or stretches those of an element with a textLength to it, those
    /// of an element in another first
    fn measure(&mut self, fonts: &[Font]) {
        for run in &mut self.runs {
            run.letters = None;
            (run.spacing, run.stretch) = (run.letter_spacing, 1.0);
            run.width = run.measured(fonts);
        }
        let mut all: Vec<TextFitted> = Vec::new();
        let mut index: HashMap<*const TextFit, usize> = HashMap::new();
        for (i, run) in self.runs.iter().enumerate() {
            for fit in fits_of(run) {
                let of = *index.entry(Rc::as_ptr(fit)).or_insert_with(|| {
                    let depth = std::iter::successors(fit.outer.as_ref(), |fit| fit.outer.as_ref()).count();
                    all.push(TextFitted { fit: fit.clone(), first: i, end: i, depth, fitted: false });
                    all.len() - 1
                });
                all[of].end = i + 1;
            }
        }
        let mut order: Vec<usize> = (0..all.len()).collect();
        order.sort_by_key(|&of| std::cmp::Reverse(all[of].depth));
        for of in order {
            self.fit_runs(fonts, of, &mut all, &index);
        }
    }

    /// Fits the runs of an element with a textLength to it: n characters have n - 1
    /// spaces between them, those of an element in it that are fitted to a length of
    /// their own being one. One whose characters start again at an x of their own is
    /// left as it is.
    fn fit_runs(&mut self, fonts: &[Font], of: usize, all: &mut [TextFitted], index: &HashMap<*const TextFit, usize>) {
        let (fit, first, last_end) = (all[of].fit.clone(), all[of].first, all[of].end);
        // The end of the runs from k that are one, and whether they are fitted
        let unit = |runs: &[TextRun], k: usize| {
            let inner = fits_of(&runs[k]).take_while(|inner| !Rc::ptr_eq(inner, &fit));
            let fitted = inner.map(|inner| &all[index[&Rc::as_ptr(inner)]]).filter(|inner| inner.fitted).last();
            fitted.map_or((k + 1, false), |inner| (inner.end, true))
        };
        let (mut length, mut count) = (0.0, 0);
        let mut last = None; // The last run with a text
        let mut k = first;
        while k < last_end {
            let (end, fitted) = unit(&self.runs, k);
            let mut drawn = false;
            for (k, run) in self.runs.iter().enumerate().take(end).skip(k).filter(|(_, run)| !run.text.is_empty()) {
                if last.is_some() {
                    if !run.x.is_nan() || !run.y.is_nan() {
                        return;
                    }
                    length += run.dx;
                }
                length += run.width;
                if !fitted {
                    count += clusters(&runes_of(run.drawn())).len();
                }
                drawn = true;
                last = Some(k);
            }
            count += usize::from(fitted && drawn);
            k = end;
        }
        let Some(last) = last else { return };
        if count == 0 || length.is_nan() || length <= 0.0 || !fit.glyphs && count == 1 {
            return;
        }
        let stretch = fit.length / length;
        let extra = (fit.length - length) / (count as f64 - 1.0);
        let mut k = first;
        while k <= last {
            let (end, fitted) = unit(&self.runs, k);
            if fitted {
                // It keeps its length, and what is after it is moved
                let (mut width, mut at) = (0.0, None);
                for (k, run) in self.runs.iter().enumerate().take(end).skip(k).filter(|(_, run)| !run.text.is_empty()) {
                    width += run.width;
                    at = Some(k);
                }
                if let Some(at) = at {
                    let run = &mut self.runs[at];
                    if fit.glyphs {
                        run.width = f(run.width + f(width * (stretch - 1.0)));
                    } else if at != last {
                        run.width = f(run.width + f(extra));
                    }
                }
                k = end;
                continue;
            }
            let run = &mut self.runs[k];
            if fit.glyphs {
                run.stretch = stretch;
                run.width = f(run.width * stretch);
            } else {
                run.spacing += extra;
                run.width = run.measured(fonts);
                if k == last {
                    run.width = f(run.width - f(extra));
                }
            }
            k += 1;
        }
        all[of].fitted = true;
    }

    /// Moves the runs of a chunk by its width as the text-anchor of its first
    /// run with text asks: the spaces before a tspan collapse to nothing
    fn anchor(&mut self, from: usize, to: usize) {
        if from >= to {
            return;
        }
        let runs = &mut self.runs[from..to];
        // Of a width or not, as of a font-size of 0
        let anchor = runs.iter().find(|run| !run.text.is_empty()).unwrap_or(&runs[0]).anchor;
        let mut moved = false; // With a dx after the first characters
        let mut reach: Option<(f64, f64, f64)> = None;
        for run in runs.iter().filter(|run| !run.text.is_empty()) {
            moved = moved || reach.is_some() && run.dx != 0.0;
            let (start, left, right) = reach.unwrap_or((run.px, run.px, run.px));
            reach = Some((start, min(left, run.px), max(right, run.px + run.width)));
        }
        let shift = if moved && let Some((start, left, right)) = reach {
            f(match anchor {
                1 => start - (left + right) / 2.0,
                2 => start - right,
                _ => start - left,
            })
        } else {
            let width = runs.iter().fold(0.0, |width, run| f(width + run.width));
            match anchor {
                0 => return,
                1 => f(-width / 2.0),
                _ => -width,
            }
        };
        for run in runs {
            run.px = f(run.px + shift);
        }
    }

    /// How a run of the text is drawn in the gradient: the color and the
    /// alpha, those given unless the gradient is one color, and the gradient
    /// itself, or None when it is one color or cannot be drawn. The bounding
    /// box of a gradient in objectBoundingBox units is that of the whole text
    /// element, from the ascent to the descent of its fonts, once its runs are
    /// placed. reach and spent are as in Gradient::fill.
    pub(crate) fn gradient(
        &self,
        gradient: &Gradient,
        color: i64,
        alpha: f64,
        reach: f64,
        spent: &mut i64,
    ) -> (i64, f64, Option<GradientFill>) {
        let mut state = new_state();
        (state.matrix, state.viewport) = (self.matrix, self.viewport);
        let Some(fill) = gradient.fill(&state, None, &self.bx, reach, spent) else { return (color, alpha, None) };
        let alpha = f(alpha * fill.alpha);
        if fill.solid {
            return (fill.color, alpha, None);
        }
        (color, alpha, Some(fill))
    }

    /// How a run of the text is drawn in the pattern of it, or None when it
    /// cannot be. The bounding box is as for a gradient.
    pub(crate) fn pattern(&self, fill: &PatternFill) -> Option<PatternFill> {
        let (cell, matrix) = fill.pattern.place(&self.matrix, self.viewport, &self.bx)?;
        Some(PatternFill { cell, matrix, mean: Cell::new(None), ..fill.clone() })
    }

    /// Two corners of the bounding box of the text, once its runs are placed
    fn bounds(&self, fonts: &[Font]) -> Vec<PathOp> {
        let mut reach: Option<[f64; 4]> = None;
        for run in &self.runs {
            let Some(font) = run.font.map(|font| &fonts[font]) else { continue };
            if run.drawn().is_empty() || run.font_size.is_nan() || run.font_size <= 0.0 {
                continue;
            }
            for (x, y) in run.corners(font.get_ascent(run.font_size), font.get_descent(run.font_size)) {
                let [x0, y0, x1, y1] = reach.get_or_insert([x, y, x, y]);
                if x < *x0 {
                    *x0 = x;
                }
                if y < *y0 {
                    *y0 = y;
                }
                if x > *x1 {
                    *x1 = x;
                }
                if y > *y1 {
                    *y1 = y;
                }
            }
        }
        let [x0, y0, x1, y1] = reach.unwrap_or_default();
        vec![new_path_op('M', x0, y0), new_path_op('L', x1, y1)]
    }
}

impl TextRun {
    /// The characters of the run as its font draws them
    pub(crate) fn drawn(&self) -> &str {
        &self.text
    }

    /// Whether the characters are not as far apart as in the font
    fn is_spaced(&self) -> bool {
        self.spacing != 0.0 || self.word_spacing != 0.0 || self.stretch != 1.0
    }

    /// The width of the run, with the spacing of its characters
    fn measured(&self, fonts: &[Font]) -> f64 {
        let Some(font) = self.font.map(|font| &fonts[font]) else { return 0.0 };
        let text = runes_of(self.drawn());
        if !self.is_spaced() {
            return font.string_width(self.font_size, &text);
        }
        let clusters = clusters(&text);
        f((0..clusters.len()).fold(0.0, |width, i| width + self.spaced(font, &clusters, i)))
    }

    /// How far the next of the characters is from one of them, with the spacing
    pub(crate) fn spaced(&self, font: &Font, clusters: &[&[u32]], i: usize) -> f64 {
        let mut advance = self.advance(font, clusters, i) + self.spacing;
        if matches!(clusters[i], [0x20 | 0xA0]) {
            advance += self.word_spacing;
        }
        advance * self.stretch
    }

    /// How far below its baseline the run is drawn: by the font, but for the
    /// middle ones and the hanging one, which are about where they are in the
    /// fonts of a browser
    fn baseline_offset(&self, fonts: &[Font]) -> f64 {
        let size = self.font_size;
        let of_font = |height: fn(&Font, f64) -> f64| self.font.map_or(0.0, |font| height(&fonts[font], size));
        match self.baseline {
            Baseline::Alphabetic => 0.0,
            Baseline::Central => f(f(0.35) * size),
            Baseline::Hanging => f(f(0.8) * size),
            Baseline::Middle => f(f(0.26) * size), // Half of the height of an x
            Baseline::Mathematical => f(0.5 * size),
            Baseline::Bottom => -of_font(Font::get_descent),
            Baseline::Top => of_font(Font::get_ascent),
        }
    }

    /// Adds a line of the text-decoration of the run, one of the kinds, as a
    /// path in the space of the text, along the run or under each of its letters
    /// on a path. It is where a browser has it, and as thick.
    fn decoration(&self, font: &Font, kind: u8, b: &mut Builder) {
        let thickness = f(self.font_size / 10.0);
        // Below the baseline by half of the line
        let middle = match kind {
            OVERLINE => f(f(thickness / -2.0) - font.get_ascent(self.font_size)),
            LINE_THROUGH => f(font.get_ascent(self.font_size) / -3.0),
            _ => thickness,
        };
        let half = f(thickness / 2.0);
        let (above, below) = (f(half - middle), f(half + middle));
        let mut quad = |m: &Matrix, width: f64| {
            for (i, (x, y)) in [(0.0, -above), (width, -above), (width, below), (0.0, below)].into_iter().enumerate() {
                let (x, y) = transform_point(m, x, y);
                if i == 0 {
                    b.move_to(x, y);
                } else {
                    b.line_to(x, y);
                }
            }
            b.close_path();
        };
        if self.curve.is_none() {
            quad(&[1.0, 0.0, 0.0, 1.0, self.px, self.py], self.width);
            return;
        }
        for letter in self.letters.iter().flatten() {
            quad(&letter.matrix(), letter.width);
        }
    }

    /// The lines of the text-decoration that are of the kinds, in the space of
    /// the text
    pub(crate) fn lines_of(&self, fonts: &[Font], line: &TextLine, kinds: u8) -> Vec<PathOp> {
        let mut b = Builder::default();
        if let Some(font) = self.font {
            for kind in [UNDERLINE, OVERLINE, LINE_THROUGH] {
                if line.kinds & kinds & kind != 0 {
                    self.decoration(&fonts[font], kind, &mut b);
                }
            }
        }
        b.operations
    }

    /// The lines that are in the paint of the run
    pub(crate) fn own_lines(&self, fonts: &[Font]) -> Vec<PathOp> {
        self.lines.iter().filter(|line| line.own).flat_map(|line| self.lines_of(fonts, line, line.kinds)).collect()
    }
}

/// Whether the run adds glyphs to a clip path
pub fn run_clips(run: &TextRun) -> bool {
    !run.text.is_empty() && run.font_size > 0.0 && !run.invisible
}

/// The code points of the text
pub fn runes_of(text: &str) -> Vec<u32> {
    text.chars().map(|c| c as u32).collect()
}

/// A length, or NaN for one it cannot read or a percentage
pub(crate) fn svg_text_length(value: &str, state: &State) -> f64 {
    state.length(value, f64::NAN).unwrap_or(f64::NAN)
}

/// A list of the lengths of a text, NaN for one it cannot read, of which the
/// numbers in percent are of the whole
fn text_lengths(value: &str, whole: f64, state: &State) -> Vec<f64> {
    fields(&value.replace(',', " ")).into_iter().map(|field| state.length(field, whole).unwrap_or(f64::NAN)).collect()
}

impl Reader {
    /// Adds a text element, with its tspan elements, as the runs of its
    /// characters
    pub(crate) fn add_text(&mut self, node: NodeId, state: &State, attributes: &Attributes) -> R<()> {
        let mut state = state.clone();
        state.shift = state.own_shift;
        let text = self.read_text(node, &state, attributes)?;
        let clips = clip_operations(&state.clips);
        let again = !self.reusing.is_empty();
        let count = text.runs.iter().map(|run| clips + if again { 1 + rune_count(&run.text) } else { 0 }).sum();
        self.count_operations(count)?;
        if text.runs.iter().all(|run| run.text.is_empty()) || determinant(&state.matrix) == 0.0 {
            return Ok(());
        }
        let mut path: SvgPath = new_path(Vec::new());
        path.text = Some(Rc::new(RefCell::new(text)));
        path.clips = state.clips;
        path.choices = state.choices;
        self.out.paths.push(path);
        Ok(())
    }

    /// The text of a text element, as its runs
    pub(crate) fn read_text(&mut self, node: NodeId, state: &State, attributes: &Attributes) -> R<SvgText> {
        let mut text = SvgText::new(state.matrix, state.viewport);
        self.add_runs(&mut text, node, state, attributes, self.stack.len() + self.tspans)?;
        if text.languages {
            text.keep_runs();
        }
        text.collapse_spaces();
        self.count_operations(text.spread())?;
        Ok(text)
    }

    /// Adds the runs of a text or a tspan element. A tspan counts as a level of
    /// the depth of the elements.
    fn add_runs(
        &mut self,
        text: &mut SvgText,
        node: NodeId,
        state: &State,
        attributes: &Attributes,
        depth: usize,
    ) -> R<()> {
        if depth > crate::svg_image::MAX_SVG_DEPTH {
            return Err(depth_error());
        }
        if self.clipping {
            self.count_operations(1)?;
        }
        let (places, fit) = (text.places.clone(), text.fit.clone());
        self.begin_text(text, state, attributes)?;
        let doc = self.doc.clone();
        for item in doc.nodes[node].content() {
            match item {
                Content::Text(characters) => {
                    let run = self.run_of(text, characters, state, depth)?;
                    text.runs.push(run);
                }
                Content::Node(child) => self.add_child_runs(text, child, state, depth)?,
            }
        }
        (text.places, text.fit) = (places, fit);
        Ok(())
    }

    /// The run of the characters of an element of the state
    fn run_of(&mut self, text: &SvgText, characters: &str, state: &State, depth: usize) -> R<TextRun> {
        let mut run = TextRun {
            text: characters.to_string(),
            x: f64::NAN,
            y: f64::NAN,
            dx: 0.0,
            dy: 0.0,
            font_size: state.font_size,
            weight: state.font_weight,
            italic: state.italic,
            family: state.font_family,
            anchor: state.text_anchor,
            baseline: state.baseline,
            shift: state.shift,
            letter_spacing: state.letter_spacing,
            word_spacing: state.word_spacing,
            turn: 0.0,
            keeps_spaces: state.keeps_spaces,
            places: text.places.clone(),
            fit: text.fit.clone(),
            lines: state.lines.to_vec(),
            fill: if state.fill_current { state.color } else { state.fill },
            stroke: if state.stroke_current { state.color } else { state.stroke },
            fill_alpha: state.drawn_fill_alpha(),
            stroke_alpha: state.drawn_stroke_alpha(),
            stroke_width: state.stroke_width,
            fill_gradient: state.fill_gradient.clone(),
            stroke_gradient: state.stroke_gradient.clone().filter(|_| !state.stroke_current),
            fill_pattern: None,
            stroke_pattern: None,
            stroke_first: state.stroke_first,
            miter_limit: state.miter_limit,
            line_join: state.line_join,
            invisible: state.invisible,
            choices: state.choices.clone(),
            read: String::new(),
            px: 0.0,
            py: 0.0,
            width: 0.0,
            font: None,
            spacing: 0.0,
            stretch: 1.0,
            curve: text.curve.clone(),
            letters: None,
        };
        if state.invisible {
            (run.fill, run.stroke) = (NONE, NONE); // It keeps its place in the text
        } else if !self.clipping {
            // The size of the text is known once its font is: until then, a box
            // of about it is for how large the tile is read
            let width = state.font_size * 0.5 * (1 + rune_count(characters)) as f64;
            let about = [new_path_op('M', 0.0, 0.0), new_path_op('L', f(width), state.font_size)];
            let mut read = |pattern: &Rc<Pattern>| {
                // The pattern is as deep as the tspan
                let tspans = std::mem::replace(&mut self.tspans, depth - self.stack.len());
                let fill = self.pattern_fill(pattern, state, None, &about);
                self.tspans = tspans;
                fill
            };
            if let Some(pattern) = &state.fill_pattern
                && let Some(fill) = read(pattern)?
            {
                run.fill_pattern = Some(fill);
                run.fill = BLACK; // Not drawn: the pattern is
                run.fill_alpha = f(state.fill_opacity * state.opacity);
            }
            if let Some(pattern) = &state.stroke_pattern
                && state.stroke_width > 0.0
                && let Some(stroke) = read(pattern)?
            {
                run.stroke_pattern = Some(stroke);
                if run.stroke == NONE {
                    run.stroke = BLACK; // Or the color after the pattern
                }
                run.stroke_alpha = f(state.stroke_opacity * state.opacity);
            }
        }
        // The lines of an element around it in the same paint are drawn with it
        for line in &mut run.lines {
            line.own = line.fill == run.fill && line.alpha == run.fill_alpha;
        }
        Ok(run)
    }

    /// Adds the runs of an element in a text or a tspan element
    fn add_child_runs(&mut self, text: &mut SvgText, node: NodeId, state: &State, depth: usize) -> R<()> {
        let doc = self.doc.clone();
        let child = &doc.nodes[node];
        let on_path = child.local_name() == "textPath";
        if child.local_name() != "tspan" && child.local_name() != "a" && (!on_path || text.curve.is_some()) {
            return Ok(()); // A title or a desc is not drawn
        }
        if !self.reusing.is_empty() || self.clipping {
            self.count_attributes(node)?;
        }
        let mut attributes = Attributes::of(child);
        let mut child_state = self.element_state(state, node, &mut attributes)?;
        child_state.matrix = state.matrix; // A tspan has no transform
        child_state.shift = state.shift + child_state.own_shift;
        if !self.clipping {
            text.languages = text.languages || child.attribute("systemLanguage").is_some();
            child_state.choices = self.with_language(node, &child_state.choices);
        }
        if child_state.hidden {
            return Ok(());
        }
        if !on_path {
            return self.add_runs(text, node, &child_state, &attributes, depth + 1);
        }
        text.curve = self.text_curve(node, &child_state)?;
        if text.curve.is_some() {
            // It has no x, y, dx and dy
            let read = self.add_runs(text, node, &child_state, &Attributes::default(), depth + 1);
            text.curve = None;
            read?;
        }
        Ok(())
    }

    /// Adds to the text what the element says of its characters: their places
    /// and its textLength
    fn begin_text(&mut self, text: &mut SvgText, state: &State, attributes: &Attributes) -> R<()> {
        let [w, h] = state.viewport;
        let read = |name: &str, whole: f64| text_lengths(attributes.or_empty(name), whole, state);
        let angle = |field: &str| parse_go_float(field, false).filter(|angle| !angle.is_infinite()).unwrap_or(0.0);
        let places = TextPlaces {
            at: [read("x", w), read("y", h), read("dx", w), read("dy", h)],
            rotate: fields(&attributes.or_empty("rotate").replace(',', " ")).into_iter().map(angle).collect(),
            count: Cell::new(0),
        };
        let count = places.rotate.len() + places.at.iter().map(Vec::len).sum::<usize>();
        if count > 0 {
            text.places.push(Rc::new(places));
        }
        if let Some(length) = state.length(attributes.or_empty("textLength"), w).filter(|&length| length > 0.0) {
            let glyphs = trim_space(attributes.or_empty("lengthAdjust")) == "spacingAndGlyphs";
            text.fit = Some(Rc::new(TextFit { length, glyphs, outer: text.fit.take() }));
        }
        self.count_operations(count as i64)
    }
}
