//! The clip paths and the masks of an SVG: what its clipPath and mask elements
//! say, read for each element they are of.

use crate::strings::trim_space;
use crate::svg_gradient::{bounds, fraction, inverse};
use crate::svg_image::{
    Attributes, BLACK, Clip, Group, IDENTITY, MAX_SVG_DEPTH, Matrix, NONE, R, Reader, SVG_MITER_LIMIT, State, SvgPath,
    attribute, clip_operations, depth_error, determinant, multiply, new_path, shape_operations, shared, svg_href,
    transform_all, translate,
};
use crate::svg_path_data::{PathOp, new_path_op};
use std::cell::RefCell;
use std::rc::Rc;

/// What a clipPath element clips to: a path, the union of its shapes, or its
/// texts when it has none, and the clip paths of its own, inside which it is.
/// What a path cannot hold, several shapes of which one is even-odd or has a
/// clip path of its own, or shapes and texts, is what a mask draws.
pub(crate) struct SvgClip {
    path: Clip,
    outer: Vec<Clip>,
    mask: Option<Vec<Clip>>,
    /// The clip path of the clip path, when that is a mask too, or None
    within: Option<Box<SvgClip>>,
}

/// A group of the paths, which a mask fades
fn masked_group(paths: Vec<Clip>, mask: Vec<Clip>, mask_alpha: bool, mask_linear: bool) -> SvgPath {
    let mut path = new_path(Vec::new());
    path.group = Some(Group { paths, opacity: 1.0, mask: Some(mask), mask_alpha, mask_linear });
    path
}

impl Reader {
    /// Adds the clip path that the clip-path of the element names to those of
    /// the state, when it can before the element is drawn: one in
    /// objectBoundingBox units and one that is a mask wait until then, and it
    /// returns true. A clip path that is not there, or that is being read, is
    /// left out; one with neither a shape nor a glyph hides the element, as SVG
    /// clips all of it away.
    pub(crate) fn clip(&mut self, state: &mut State, operations: Option<&[PathOp]>) -> R<(Option<SvgClip>, bool)> {
        let doc = self.doc.clone();
        let node = self.ids.get(&state.clip_path).copied();
        let Some(node) = node.filter(|n| doc.nodes[*n].local_name() == "clipPath" && !self.reusing.contains(n)) else {
            return Ok((None, false));
        };
        let mut bx = IDENTITY;
        let units = attribute(&doc.nodes[node].attributes, "clipPathUnits").unwrap_or("");
        if trim_space(units) == "objectBoundingBox" {
            let Some((x0, y0, x1, y1)) = bounds(operations.unwrap_or(&[])) else {
                return Ok((None, operations.is_none()));
            };
            if !(x1 > x0 && y1 > y0) {
                state.hidden = true;
                return Ok((None, false));
            }
            bx = [x1 - x0, 0.0, 0.0, y1 - y0, x0, y0];
        }
        let copied = self.rules.set_copied(None);
        let clip = self.read_clip(node, &state.matrix, &bx, state.viewport);
        self.rules.set_copied(copied);
        let Some(mut clip) = clip? else {
            state.hidden = true;
            return Ok((None, false));
        };
        state.clips.append(&mut clip.outer);
        if clip.mask.is_some() {
            return Ok((Some(clip), true));
        }
        state.clips.push(clip.path);
        let waits = clip.within.is_some();
        Ok((clip.within.map(|within| *within), waits))
    }

    /// The clipPath element for the user space of the matrix, in which the box
    /// takes its units, or None for one that clips all away. Its shapes are those
    /// of its children, or that a use in it names, moved by its x and y. A clip
    /// path of one shape keeps the clip-rule of the shape; several are one path
    /// whose nonzero rule draws their union, each turned the same way round, as
    /// opposite ways would cancel out where they overlap. It is read again for
    /// each element it clips, as the matrices of its texts are.
    fn read_clip(&mut self, clip_path: usize, matrix: &Matrix, bx: &Matrix, viewport: [f64; 2]) -> R<Option<SvgClip>> {
        if self.stack.len() + self.tspans + self.reusing.len() > 2 * MAX_SVG_DEPTH {
            return Err(depth_error());
        }
        self.reusing.insert(clip_path);
        let clip = self.read_clip_path(clip_path, matrix, bx, viewport);
        self.reusing.remove(&clip_path);
        clip
    }

    fn read_clip_path(
        &mut self,
        clip_path: usize,
        matrix: &Matrix,
        bx: &Matrix,
        viewport: [f64; 2],
    ) -> R<Option<SvgClip>> {
        self.count_attributes(clip_path)?;
        let mut base = (*self.inherited(clip_path)?).clone();
        base.hidden = false; // A clipPath element is not displayed anyway
        base.viewport = viewport;
        base.matrix = multiply(&multiply(matrix, &base.transformed()), bx);
        base.opacity = 1.0;
        base.clips = Vec::new();
        let (mut outer, mut within) = (Vec::new(), None);
        if !base.clip_path.is_empty() {
            let mut own = base.clone();
            own.matrix = *matrix;
            let (inner, _) = self.clip(&mut own, None)?;
            if own.hidden {
                return Ok(None);
            }
            outer = own.clips;
            within = inner.map(Box::new);
        }
        base.clip_path = String::new();
        let mut parts: Vec<Clip> = Vec::new();
        let mut texts: Vec<Clip> = Vec::new();
        let mut read = 0; // What is read of the texts
        // The texts and the shapes, in the masks of their clip paths
        let (mut masked_texts, mut masked_parts) = (Vec::new(), Vec::new());
        let (mut wrapped, mut masked) = (false, false);
        let doc = self.doc.clone();
        for &child in &doc.nodes[clip_path].children {
            self.count_attributes(child)?;
            let mut attributes = Attributes::of(&doc.nodes[child]);
            let mut shape = self.element_state(&base, child, &mut attributes)?;
            let mut node = child;
            let mut own = Vec::new(); // The states with the clip paths of the shape
            if doc.nodes[child].local_name() == "use" {
                let x = shape.viewport_length(attributes.or_empty("x"), shape.viewport[0], 0.0);
                let y = shape.viewport_length(attributes.or_empty("y"), shape.viewport[1], 0.0);
                shape.matrix = multiply(&shape.matrix, &translate(x, y));
                let Some(&target) = self.ids.get(&svg_href(&doc.nodes[child].attributes)) else { continue };
                self.count_attributes(target)?;
                attributes = Attributes::of(&doc.nodes[target]);
                let copied = self.rules.set_copied(Some(target));
                let used = self.element_state(&shape, target, &mut attributes);
                self.rules.set_copied(copied);
                own.push(std::mem::replace(&mut shape, used?));
                node = target;
            }
            let name = doc.nodes[node].local_name();
            if shape.hidden || shape.invisible {
                continue;
            }
            let mut path = new_path(Vec::new());
            (path.fill, path.fill_alpha) = (BLACK, 1.0);
            path.miter_limit = SVG_MITER_LIMIT;
            let mut operations = Vec::new();
            if name == "text" {
                (shape.fill, shape.stroke) = (BLACK, NONE);
                (shape.fill_current, shape.stroke_current) = (false, false);
                (shape.fill_alpha, shape.fill_opacity, shape.opacity) = (1.0, 1.0, 1.0);
                (shape.fill_gradient, shape.stroke_gradient) = (None, None);
                self.clipping = true;
                let text = self.read_text(node, &shape, &attributes);
                self.clipping = false;
                let text = text?;
                read += text.operations();
                if !text.clips() || determinant(&shape.matrix) == 0.0 {
                    continue;
                }
                path.text = Some(Rc::new(RefCell::new(text)));
            } else {
                operations = shape_operations(name, &attributes, &shape);
                if operations.is_empty() {
                    continue;
                }
            }
            own.push(shape);
            let mut hidden = false;
            let mut wraps = Vec::new(); // The clip paths of the shape that are masks
            for state in own.iter_mut().filter(|state| !state.clip_path.is_empty()) {
                let clips = std::mem::replace(&mut state.clips, std::mem::take(&mut path.clips));
                let (mut inner, _) = self.clip(state, Some(&operations))?;
                hidden = hidden || state.hidden;
                path.clips = std::mem::replace(&mut state.clips, clips);
                while let Some(clip) = inner {
                    inner = clip.within.map(|within| *within);
                    wraps.extend(clip.mask);
                }
            }
            if hidden {
                continue;
            }
            let shape = &own[own.len() - 1];
            masked = masked || !path.clips.is_empty();
            let is_text = path.text.is_some();
            if !is_text {
                transform_all(&shape.matrix, &mut operations);
                path.even_odd = shape.clip_even_odd;
                masked = masked || name == "path" && (path.even_odd || turns_both_ways(&operations));
                path.operations = operations;
            }
            let path = Rc::new(RefCell::new(path));
            wrapped = wrapped || !wraps.is_empty();
            let mut drawn = path.clone();
            for mask in wraps {
                self.out.clip_shapes.push(drawn.clone());
                drawn = Rc::new(RefCell::new(masked_group(vec![drawn], mask, true, false)));
            }
            let (kept, drawings) =
                if is_text { (&mut texts, &mut masked_texts) } else { (&mut parts, &mut masked_parts) };
            kept.push(path);
            drawings.push(drawn);
        }
        let count = doc.nodes[clip_path].children.len() as i64 + read;
        if parts.len() + texts.len() == 0 {
            self.count_operations(count)?;
            return Ok(None);
        }
        if parts.len() + texts.len() == 1 {
            // The clip paths of the only shape are clip paths of the element
            masked = false;
            for path in texts.iter().chain(&parts) {
                outer.append(&mut path.borrow_mut().clips);
            }
        }
        masked = masked || wrapped || !parts.is_empty() && !texts.is_empty();
        let mut mask = None;
        if masked {
            masked_texts.append(&mut masked_parts);
            self.out.clip_shapes.extend(masked_texts.iter().cloned());
            mask = Some(masked_texts);
        }
        let mut path = new_path(Vec::new());
        for part in &parts {
            let part = part.borrow();
            path.even_odd = part.even_odd && parts.len() == 1;
            if parts.len() > 1 && area(&part.operations) < 0.0 {
                path.operations.append(&mut reversed(&part.operations));
            } else {
                path.operations.extend_from_slice(&part.operations);
            }
        }
        if parts.is_empty() {
            path.glyphs = read;
            if !masked {
                self.out.clip_shapes.extend(texts.iter().cloned());
            }
            path.parts = texts;
        }
        self.count_operations(count + path.operations.len() as i64)?;
        let path = Rc::new(RefCell::new(path));
        self.out.clip_shapes.push(path.clone());
        Ok(Some(SvgClip { path, outer, mask, within }))
    }

    /// Clips what an element drew, the paths since before, to a clip path that
    /// had to wait for it: one in objectBoundingBox units, or one that is a mask,
    /// given. The bounding box of an element with text is not known until its
    /// fonts are, so there one in those units is left out.
    pub(crate) fn clip_drawn(
        &mut self,
        state: &State,
        before: usize,
        unpainted: &[Clip],
        clip: Option<SvgClip>,
    ) -> R<()> {
        let mut clip = clip;
        if clip.is_none() {
            let Some(mut operations) = self.drawn_operations(before, unpainted)? else { return Ok(()) };
            if determinant(&state.matrix) == 0.0 {
                return Ok(());
            }
            transform_all(&inverse(&state.matrix), &mut operations);
            let mut own = State { hidden: false, clips: Vec::new(), ..state.clone() };
            (clip, _) = self.clip(&mut own, Some(&operations))?;
            if own.hidden {
                self.out.paths.truncate(before);
                return Ok(());
            }
            let added = 1 + clip_operations(&own.clips);
            self.count_operations((self.out.paths.len() - before) as i64 * added)?;
            let mut paths = self.out.paths.split_off(before);
            for path in &mut paths {
                self.add_clips(path, &own.clips)?;
            }
            self.out.paths.append(&mut paths);
        }
        while let Some(SvgClip { mask, within, .. }) = clip {
            let group = shared(self.out.paths.split_off(before));
            self.out.clip_shapes.extend(group.iter().cloned());
            let mut path = masked_group(group, mask.unwrap_or_default(), true, false);
            path.choices = state.choices.clone();
            path.isolated = self.blended;
            self.out.paths.push(path);
            clip = within.map(|within| *within);
        }
        Ok(())
    }

    /// The operations of what an element drew, the paths since before, and of
    /// what it does not paint, counted, or None when there is a text among them
    fn drawn_operations(&mut self, before: usize, unpainted: &[Clip]) -> R<Option<Vec<PathOp>>> {
        let mut operations = Vec::new();
        let known = unpainted.iter().all(|path| add_operations(&path.borrow(), &mut operations))
            && self.out.paths[before..].iter().all(|path| add_operations(path, &mut operations));
        self.count_operations(if known { operations.len() as i64 } else { 0 })?;
        Ok(known.then_some(operations))
    }

    /// Adds the clip paths to those of the path, and of what is in it
    fn add_clips(&mut self, path: &mut SvgPath, clips: &[Clip]) -> R<()> {
        path.clips.extend(clips.iter().cloned());
        if let Some(group) = path.group.as_ref().filter(|_| path.filter.is_none()) {
            self.count_operations(group.paths.len() as i64 * (1 + clip_operations(clips)))?;
            for path in &group.paths {
                self.add_clips(&mut path.borrow_mut(), clips)?;
            }
        }
        Ok(())
    }

    /// Makes what an element drew, the paths since before, a group that its mask
    /// fades: what the mask element draws, in the user space of the element,
    /// inside its x, y, width and height, by its luminosity, or by its alpha for
    /// a mask-type of alpha. A mask that is not there, or that is being drawn, is
    /// left out; one that draws nothing hides the element. The mask is read again
    /// for each element it masks, and counted as an element drawn again is. The
    /// bounding box of an element with text is not known until its fonts are: a
    /// mask in objectBoundingBox units is then not cut to its x, y, width and
    /// height, and one whose content is in those units is left out.
    pub(crate) fn mask(&mut self, state: &State, before: usize, unpainted: &[Clip]) -> R<()> {
        let doc = self.doc.clone();
        let Some(&node) = self.ids.get(&state.mask) else { return Ok(()) };
        if doc.nodes[node].local_name() != "mask" || self.reusing.contains(&node) || self.drawing.contains(&node) {
            return Ok(());
        }
        let (mut base, attributes) = self.state_of(&doc, node, state)?;
        let mask_alpha = match &state.mask_mode[..] {
            "alpha" => true,
            "luminance" => false,
            _ => base.mask_alpha,
        };
        let linear = base.linear && !mask_alpha;
        let user_space = trim_space(attributes.or_empty("maskUnits")) == "userSpaceOnUse";
        let in_box = trim_space(attributes.or_empty("maskContentUnits")) == "objectBoundingBox";
        let mut bx = None; // The x, y, width and height of the bounding box
        if (!user_space || in_box)
            && let Some(mut operations) = self.drawn_operations(before, unpainted)?
        {
            bx = bounding_box(&mut operations, &state.matrix);
            if bx.is_none() && !user_space {
                self.out.paths.truncate(before); // In a mask of no size
                return Ok(());
            }
        }
        if in_box && bx.is_none() {
            return Ok(());
        }
        let known = bx.is_some();
        let bx = bx.unwrap_or([0.0; 4]);
        let given = |name: &str| attributes.or_empty(name);
        let place = if user_space {
            let [across, down] = state.viewport;
            let w = state.viewport_length(given("width"), across, 1.2 * across);
            let h = state.viewport_length(given("height"), down, 1.2 * down);
            let x = state.viewport_length(given("x"), across, -0.1 * across);
            let y = state.viewport_length(given("y"), down, -0.1 * down);
            (across > 0.0 && down > 0.0 || w > 0.0 && h > 0.0).then_some([x, y, w, h])
        } else {
            known.then(|| {
                [
                    bx[0] + fraction(given("x"), -0.1) * bx[2],
                    bx[1] + fraction(given("y"), -0.1) * bx[3],
                    fraction(given("width"), 1.2) * bx[2],
                    fraction(given("height"), 1.2) * bx[3],
                ]
            })
        };
        let group = self.out.paths.split_off(before);
        if let Some([x, y, w, h]) = place {
            if !(w > 0.0 && h > 0.0) {
                return Ok(()); // Nothing is inside the mask
            }
            self.clip_to_viewport(&mut base, x, y, w, h)?;
        }
        if in_box {
            base.matrix = multiply(&base.matrix, &[bx[2], 0.0, 0.0, bx[3], bx[0], bx[1]]);
            base.viewport = [1.0, 1.0];
        }
        let mask = self.draw_apart(node, base)?;
        if mask.is_empty() {
            return Ok(());
        }
        let group = shared(group);
        self.out.clip_shapes.extend(group.iter().chain(&mask).cloned());
        let mut path = masked_group(group, mask, mask_alpha, linear);
        path.choices = state.choices.clone();
        path.isolated = self.blended;
        self.out.paths.push(path);
        Ok(())
    }
}

/// The operations taken back to the user space of the matrix, and their bounding
/// box there, its x, y, width and height, or None for one of no width or height
fn bounding_box(operations: &mut [PathOp], matrix: &Matrix) -> Option<[f64; 4]> {
    if determinant(matrix) == 0.0 {
        return None;
    }
    transform_all(&inverse(matrix), operations);
    let (x0, y0, x1, y1) = bounds(operations)?;
    (x1 > x0 && y1 > y0).then_some([x0, y0, x1 - x0, y1 - y0])
}

/// Copies of the operations of the path added, and of those in an element with a
/// mask, or false for a text, whose size is not known before its font is
fn add_operations(path: &SvgPath, operations: &mut Vec<PathOp>) -> bool {
    if path.outside {
        return true;
    }
    if path.text.is_some() {
        return false;
    }
    operations.extend_from_slice(&path.operations);
    path.group.iter().flat_map(|g| &g.paths).all(|p| add_operations(&p.borrow(), operations))
}

/// Whether subpaths of the path go round opposite ways, as those of a hole do
fn turns_both_ways(operations: &[PathOp]) -> bool {
    let (mut first, mut start) = (0.0, 0);
    for i in 1..=operations.len() {
        if i == operations.len() || operations[i].cmd == 'M' {
            let area = area(&operations[start..i]);
            if area * first < 0.0 {
                return true;
            }
            if first == 0.0 && area != 0.0 {
                first = 1.0f64.copysign(area);
            }
            start = i;
        }
    }
    false
}

/// Twice the area of the path, its sign the way it goes round, by the points of
/// its lines and curves, and closed
fn area(ops: &[PathOp]) -> f64 {
    let mut sum = 0.0;
    let (mut x0, mut y0, mut x, mut y) = (0.0, 0.0, 0.0, 0.0);
    let mut line = |px: f64, py: f64, x: &mut f64, y: &mut f64| {
        sum += *x * py - px * *y;
        *x = px;
        *y = py;
    };
    for op in ops {
        if op.cmd == 'M' {
            line(x0, y0, &mut x, &mut y);
            x0 = op.x;
            y0 = op.y;
            x = x0;
            y = y0;
            continue;
        }
        if op.cmd == 'C' {
            line(op.x1, op.y1, &mut x, &mut y);
            line(op.x2, op.y2, &mut x, &mut y);
        }
        line(op.x, op.y, &mut x, &mut y);
    }
    line(x0, y0, &mut x, &mut y);
    sum
}

/// The path going the other way round, each subpath from its end. Only a clip
/// path needs this, whose subpaths close of themselves.
pub(crate) fn reversed(ops: &[PathOp]) -> Vec<PathOp> {
    let mut result = Vec::new();
    let mut start = 0;
    for end in 1..=ops.len() {
        if end < ops.len() && ops[end].cmd != 'M' {
            continue;
        }
        let last = &ops[end - 1];
        result.push(new_path_op('M', last.x, last.y));
        let mut i = end - 1;
        while i > start {
            let op = &ops[i];
            let before = &ops[i - 1];
            if op.cmd == 'C' {
                let mut c = new_path_op('C', before.x, before.y);
                c.x1 = op.x2;
                c.y1 = op.y2;
                c.x2 = op.x1;
                c.y2 = op.y1;
                result.push(c);
            } else {
                result.push(new_path_op('L', before.x, before.y));
            }
            i -= 1;
        }
        start = end;
    }
    result
}
