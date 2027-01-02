//! One frame of an animation as pixels.

use std::cell::Cell;
use std::ops::Range;

use vello_cpu::kurbo::{self, Affine, BezPath, Point, Rect, Shape as _, Vec2};
use vello_cpu::peniko::color::{AlphaColor, DynamicColor, Srgb};
use vello_cpu::peniko::{self, ColorStop, Fill, ImageAlphaType, InterpolationAlphaSpace};
use vello_cpu::{Mask, PaintType, Pixmap, RenderContext, Resources};

use crate::model::{
    Content, Gradient, Item, Layer, MaskMode, Matte, Model, Nested, Paint, PaintColor, PaintKind,
    Stroke, Trim, part,
};
use crate::outline::Outline;

#[cfg(test)]
mod tests;

/// How deep compositions are nested; one inside itself would never end.
const MAX_DEPTH: u32 = 12;

/// How much one frame may take: every layer and shape is a step, and coloring the whole
/// picture once is [`WHOLE`] of them. Telegram Desktop's own stickers take up to 2,700.
const MAX_STEPS: u32 = 20_000;
const WHOLE: u32 = 100;

/// So many curves of an outline, or dashes of a line, are a step.
const CURVES: usize = 16;

/// How far from the picture's corner, in pixels, something may be that is drawn. It takes longer
/// the larger it is, seen or not.
const FAR: f64 = 100_000.0;

/// The most dashes of one line; with more it has no gaps.
const MAX_DASHES: f64 = 10_000.0;

/// Draws a frame, counted from 0. The result is empty if there is no room for anything, or too
/// much of it.
pub(crate) fn frame(model: &Model, frame: u32, width: u32, height: u32) -> Vec<u8> {
    let (Ok(w @ 1..), Ok(h @ 1..)) = (u16::try_from(width), u16::try_from(height)) else {
        return Vec::new();
    };
    let mut picture = RenderContext::new(w, h);
    let frame = frame.min(model.frames - 1).cast_signed();
    let (width, height) = (f64::from(model.width), f64::from(model.height));
    let (w, h) = (f64::from(w), f64::from(h));
    let scale = (w / width).min(h / height);
    let renderer = Renderer {
        model,
        steps: Cell::new(MAX_STEPS),
    };
    let scene = Scene {
        frame: model.first.saturating_add(frame),
        matrix: Affine::translate(((w - width * scale) / 2.0, (h - height * scale) / 2.0))
            * Affine::scale(scale),
        opacity: 1.0,
        mask: None,
        depth: 0,
    };
    renderer.composition(&model.compositions[0], &scene, &mut picture);
    pixels(picture).take_rgba8(ImageAlphaType::Alpha)
}

/// What was drawn, as pixels.
fn pixels(mut picture: RenderContext) -> Pixmap {
    let mut pixels = Pixmap::new(picture.width(), picture.height());
    picture.flush();
    picture.render(&mut pixels, &mut Resources::new());
    pixels
}

struct Renderer<'a> {
    model: &'a Model,
    /// How many are left.
    steps: Cell<u32>,
}

/// What is around the layers that are drawn.
#[derive(Clone, Copy)]
struct Scene<'a> {
    frame: i32,
    matrix: Affine,
    opacity: f32,
    mask: Option<&'a Mask>,
    depth: u32,
}

impl Renderer<'_> {
    /// Takes steps; false when there are none left.
    fn step(&self, steps: u32) -> bool {
        let left = self.steps.get().checked_sub(steps);
        self.steps.set(left.unwrap_or_default());
        left.is_some()
    }

    fn composition(&self, layers: &[Layer], scene: &Scene<'_>, into: &mut RenderContext) {
        let mut cut_out: Option<(usize, Matte)> = None;
        for (i, layer) in layers.iter().enumerate().rev() {
            if let Some(matte) = layer.matte {
                cut_out = Some((i, matte));
                continue;
            }
            let seen = layer.seen.contains(&scene.frame);
            match cut_out.take() {
                None if seen => self.layer(layers, i, scene, into),
                Some((below, matte)) if seen && layers[below].seen.contains(&scene.frame) => {
                    self.cut_out(layers, (below, i), matte, scene, into);
                }
                _ => {}
            }
        }
    }

    /// Draws a layer as far as the one in front of it is there.
    fn cut_out(
        &self,
        layers: &[Layer],
        (layer, by): (usize, usize),
        matte: Matte,
        scene: &Scene<'_>,
        into: &mut RenderContext,
    ) {
        if !self.step(2 * WHOLE) {
            return;
        }
        let mut cutter = RenderContext::new(into.width(), into.height());
        self.layer(layers, by, scene, &mut cutter);
        let cutter = pixels(cutter);
        let there = cutter.data().iter().map(|by| {
            let there = if matte.by_light {
                let light = 299 * u32::from(by.r) + 587 * u32::from(by.g) + 114 * u32::from(by.b);
                (light / 1000) as u8
            } else {
                by.a
            };
            if matte.inverted { 255 - there } else { there }
        });
        let there = Mask::from_parts(there.collect(), into.width(), into.height());
        into.push_mask_layer(there);
        self.layer(layers, layer, scene, into);
        into.pop_layer();
    }

    fn layer(&self, layers: &[Layer], index: usize, scene: &Scene<'_>, into: &mut RenderContext) {
        let layer = &layers[index];
        let frame = scene.frame as f32;
        let opacity = scene.opacity * layer.place.opacity(frame);
        if opacity <= 0.0 || !self.step(1) || matches!(layer.content, Content::Nothing) {
            return;
        }
        let mut place = layer.place.matrix(frame);
        let mut parent = layer.parent;
        while let Some(index) = parent {
            place = layers[index].place.matrix(frame) * place;
            parent = layers[index].parent;
        }
        let matrix = scene.matrix * place;
        let mask = if layer.masks.is_empty() {
            None
        } else {
            let Some(mask) = self.mask(layer, matrix, scene, into) else {
                return;
            };
            Some(mask)
        };
        let scene = Scene {
            matrix,
            opacity,
            mask: mask.as_ref().or(scene.mask),
            ..*scene
        };
        match &layer.content {
            Content::Nothing => {}
            Content::Shapes(items) => self.shapes(items, &scene, into),
            Content::Composition(nested) => self.nested(nested, &scene, into),
        }
    }

    fn nested(&self, nested: &Nested, scene: &Scene<'_>, into: &mut RenderContext) {
        if scene.depth >= MAX_DEPTH {
            return;
        }
        let layers = &self.model.compositions[nested.index];
        let frame = match &nested.time {
            None => (scene.frame - nested.start) as f32,
            Some(seconds) => (seconds.at(scene.frame as f32) * self.model.frame_rate)
                .clamp(0.0, self.model.frames as f32 - 1.0),
        };
        let mut scene = Scene {
            frame: (frame.trunc() / nested.stretch) as i32,
            depth: scene.depth + 1,
            ..*scene
        };
        // Its layers become transparent together, not each through the others
        let together = scene.opacity < 1.0 && layers.len() > 1;
        if together && !self.step(WHOLE) {
            return;
        }
        let edges = nested.size.and_then(|size| edges(size, scene.matrix, into));
        if let Some(edges) = &edges {
            into.set_fill_rule(Fill::NonZero);
            into.push_clip_path(edges);
        }
        if together {
            into.push_opacity_layer(std::mem::replace(&mut scene.opacity, 1.0));
        }
        self.composition(layers, &scene, into);
        if together {
            into.pop_layer();
        }
        if edges.is_some() {
            into.pop_clip();
        }
    }

    /// What the masks of a layer leave of it, and of what is left around it.
    fn mask(
        &self,
        layer: &Layer,
        matrix: Affine,
        scene: &Scene<'_>,
        like: &RenderContext,
    ) -> Option<Mask> {
        let (w, h) = (like.width(), like.height());
        let mut whole = vec![0_u8; usize::from(w) * usize::from(h)];
        for (i, mask) in layer.masks.iter().enumerate() {
            if !self.step(WHOLE) {
                return None;
            }
            let frame = scene.frame as f32;
            let mut path = BezPath::new();
            mask.outline.at(frame).add_to(&mut path, matrix);
            let mut one = RenderContext::new(w, h);
            one.fill_path(&path);
            let opacity = (part(&mask.opacity, frame) * 255.0) as u8;
            if i == 0 && matches!(mask.mode, MaskMode::Subtract | MaskMode::Intersect) {
                whole.fill(255);
            }
            for (whole, one) in whole.iter_mut().zip(pixels(one).data()) {
                let one = times(one.a, opacity);
                let one = if mask.inverted { 255 - one } else { one };
                *whole = match mask.mode {
                    MaskMode::Add => whole.saturating_add(times(one, 255 - *whole)),
                    MaskMode::Subtract => times(*whole, 255 - one),
                    MaskMode::Intersect => times(*whole, one),
                    MaskMode::Difference => whole.abs_diff(one),
                };
            }
        }
        if let Some(around) = scene.mask {
            let places = (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
            for (whole, (x, y)) in whole.iter_mut().zip(places) {
                *whole = times(*whole, around.sample(x, y));
            }
        }
        Some(Mask::from_parts(whole, w, h))
    }

    fn shapes(&self, items: &[Item], scene: &Scene<'_>, into: &mut RenderContext) {
        let mut shapes = Shapes::default();
        self.collect(
            items,
            scene.frame as f32,
            scene.matrix,
            scene.opacity,
            &mut shapes,
        );
        // What comes first in a file is in front
        for painted in shapes.painted.iter().rev() {
            self.paint(painted, &shapes.outlines, scene, into);
        }
    }

    fn paint(
        &self,
        painted: &Painted<'_>,
        outlines: &[(Vec<Outline>, Affine)],
        scene: &Scene<'_>,
        into: &mut RenderContext,
    ) {
        if painted.opacity <= 0.0 {
            return;
        }
        let outlines = &outlines[painted.outlines.clone()];
        let mut path = BezPath::new();
        for (pieces, matrix) in outlines {
            for piece in pieces {
                piece.add_to(&mut path, *matrix);
            }
        }
        let frame = scene.frame as f32;
        if path.is_empty() {
            return;
        }
        let Some(color) = color(painted, frame) else {
            return;
        };
        let (stroke, dashes) = match &painted.paint.kind {
            PaintKind::Fill(_) => (None, 0),
            PaintKind::Stroke(stroke) => {
                let pieces = outlines.iter().flat_map(|(pieces, _)| pieces);
                let (stroke, dashes) = self::stroke(stroke, frame, painted.matrix, pieces);
                (Some(stroke), dashes)
            }
        };
        let bounds = path.control_box();
        let wider = stroke.as_ref().map_or(0.0, |stroke| stroke.width.max(0.0));
        let places = [bounds.x0, bounds.y0, bounds.x1, bounds.y1, wider];
        if !places.iter().all(|place| place.abs() <= FAR) {
            return;
        }
        let part = |length: f64, whole: u16| ((length + wider) / f64::from(whole)).min(1.0);
        let part = part(bounds.width(), into.width()) * part(bounds.height(), into.height());
        let curves = (path.elements().len() + dashes) / CURVES;
        if !self.step((part * f64::from(WHOLE)) as u32 + curves as u32) {
            return;
        }
        into.set_paint(color);
        into.set_paint_transform(painted.matrix);
        if let Some(mask) = scene.mask {
            into.set_mask(mask.clone());
        }
        match (&painted.paint.kind, stroke) {
            (PaintKind::Fill(rule), _) => {
                into.set_fill_rule(*rule);
                into.fill_path(&path);
            }
            (_, Some(stroke)) if stroke.width > 0.0 => {
                into.set_stroke(stroke);
                into.stroke_path(&path);
            }
            _ => {}
        }
        into.reset_mask();
    }

    /// Goes through shapes in the order of the file: a paint colors the outlines that came
    /// before it in the same group, a trim shortens them for every paint.
    fn collect<'a>(
        &self,
        items: &'a [Item],
        frame: f32,
        matrix: Affine,
        opacity: f32,
        shapes: &mut Shapes<'a>,
    ) {
        let first = shapes.outlines.len();
        for item in items {
            if !self.step(1) {
                return;
            }
            let outline = match item {
                Item::Group(items, place) => {
                    let matrix = matrix * place.matrix(frame);
                    let opacity = opacity * place.opacity(frame);
                    self.collect(items, frame, matrix, opacity, shapes);
                    continue;
                }
                Item::Trim(trim) => {
                    trimmed(trim, frame, &mut shapes.outlines[first..]);
                    continue;
                }
                Item::Paint(paint) => {
                    shapes.painted.push(Painted {
                        paint,
                        outlines: first..shapes.outlines.len(),
                        matrix,
                        opacity: opacity * part(&paint.opacity, frame),
                    });
                    continue;
                }
                Item::Outline(outline) => outline.at(frame),
                Item::Rectangle {
                    center,
                    size,
                    radius,
                    backwards,
                } => Outline::rectangle(
                    center.at(frame),
                    size.at(frame),
                    radius.at(frame).into(),
                    *backwards,
                ),
                Item::Ellipse {
                    center,
                    size,
                    backwards,
                } => Outline::ellipse(center.at(frame), size.at(frame), *backwards),
            };
            if !self.step((outline.curves.len() / CURVES) as u32) {
                return;
            }
            shapes.outlines.push((vec![outline], matrix));
        }
    }
}

/// The shapes of a layer in one frame.
#[derive(Default)]
struct Shapes<'a> {
    /// Each with where it is, in as many pieces as it was cut into.
    outlines: Vec<(Vec<Outline>, Affine)>,
    painted: Vec<Painted<'a>>,
}

/// A paint with the outlines it colors.
struct Painted<'a> {
    paint: &'a Paint,
    outlines: Range<usize>,
    matrix: Affine,
    opacity: f32,
}

/// Shortens outlines to what a trim leaves of them.
fn trimmed(trim: &Trim, frame: f32, outlines: &mut [(Vec<Outline>, Affine)]) {
    let part = |percent| f64::from(part(percent, frame));
    let (start, end) = (part(&trim.start), part(&trim.end));
    let (start, end) = (start.min(end), start.max(end));
    if end - start >= 1.0 {
        return;
    }
    let turn = (f64::from(trim.offset.at(frame)) / 360.0).rem_euclid(1.0);
    let (start, end) = (start + turn, end + turn);
    // What is over the end goes on from the start
    let spans = if start >= 1.0 {
        [(start - 1.0, end - 1.0), (0.0, 0.0)]
    } else {
        [(start, end.min(1.0)), (0.0, end - 1.0)]
    };
    let length = |pieces: &[Outline]| pieces.iter().map(Outline::length).sum::<f64>();
    let whole = if trim.as_one {
        outlines.iter().map(|(pieces, _)| length(pieces)).sum()
    } else {
        0.0
    };
    let mut passed = 0.0;
    for (pieces, _) in outlines {
        let own = length(pieces);
        // Where this outline is in all of them, or in itself
        let (from, span) = if trim.as_one {
            (passed, whole)
        } else {
            (0.0, own)
        };
        passed += own;
        let mut left = Vec::new();
        for (start, end) in spans {
            let mut before = from;
            for piece in pieces.iter() {
                let length = piece.length();
                let part = |at: f64| ((at * span - before) / length).clamp(0.0, 1.0);
                if length > 0.0 && part(end) > part(start) {
                    left.extend(piece.between(part(start), part(end)));
                }
                before += length;
            }
        }
        for piece in &mut left {
            piece.closed = false;
        }
        *pieces = left;
    }
}

/// How a line is drawn, and how many dashes it has.
fn stroke<'a>(
    stroke: &Stroke,
    frame: f32,
    matrix: Affine,
    outlines: impl Iterator<Item = &'a Outline>,
) -> (kurbo::Stroke, usize) {
    let scale = scale(matrix);
    let lengths = stroke.dashes.iter().map(|dash| dash.at(frame).max(0.0));
    let mut dashes: Vec<f64> = lengths.map(f64::from).collect();
    if dashes.len() % 2 == 1 {
        // A dash without a gap has one as long as itself
        dashes.extend(dashes.last().copied());
    }
    let turn: f64 = dashes.iter().sum();
    let length: f64 = outlines.map(Outline::length).sum();
    let line = kurbo::Stroke::new(f64::from(stroke.width.at(frame)) * scale)
        .with_miter_limit(stroke.miter_limit.into())
        .with_caps(stroke.cap)
        .with_join(stroke.join);
    let count = length * dashes.len() as f64 / turn;
    if turn <= 0.0 || count > MAX_DASHES {
        return (line, 0);
    }
    let line = line.with_dashes(
        f64::from(stroke.dash_offset.at(frame)) * scale,
        dashes.iter().map(|dash| dash * scale),
    );
    (line, count as usize)
}

/// How much larger a transform makes things, on the diagonal.
fn scale(matrix: Affine) -> f64 {
    let [a, b, c, d, ..] = matrix.as_coeffs();
    (a + c).hypot(b + d) / std::f64::consts::SQRT_2
}

/// What a shape is painted with, by the coordinates of its group.
fn color(painted: &Painted<'_>, frame: f32) -> Option<PaintType> {
    let gradient = match &painted.paint.color {
        PaintColor::One(color) => {
            let [r, g, b] = color.at(frame);
            return Some(rgba(r, g, b, painted.opacity).into());
        }
        PaintColor::Gradient(gradient) => gradient,
    };
    let stops = stops(gradient, frame, painted.opacity);
    if stops.is_empty() {
        return None;
    }
    let (start, end) = (gradient.start.at(frame), gradient.end.at(frame));
    let shades = if gradient.radial {
        let radius = start.distance(end);
        let (length, angle) = &gradient.highlight;
        let length = f64::from(length.at(frame) / 100.0).clamp(-0.99, 0.99) * radius;
        let angle = (end - start).angle() + f64::from(angle.at(frame)).to_radians();
        let focus = start + Vec2::from_angle(angle) * length;
        peniko::Gradient::new_two_point_radial(focus, 0.0, start, radius as f32)
    } else {
        peniko::Gradient::new_linear(start, end)
    };
    let space = InterpolationAlphaSpace::Unpremultiplied;
    Some(
        shades
            .with_stops(&*stops)
            .with_interpolation_alpha_space(space)
            .into(),
    )
}

fn rgba(r: f32, g: f32, b: f32, a: f32) -> AlphaColor<Srgb> {
    AlphaColor::new([r, g, b, a].map(|c| c.clamp(0.0, 1.0)))
}

/// The colors of a gradient, each at the last one's place or after it.
///
/// Its steps of opacity are at places of their own. They are joined to the colors as in
/// Telegram Desktop's engine, whose pictures people know, and not as exactly as could be: a
/// step has the color that comes after it, and the first step at or after a color is only
/// there for the opacity of that color.
fn stops(gradient: &Gradient, frame: f32, opacity: f32) -> Vec<ColorStop> {
    let numbers = gradient.stops.at(frame);
    let count = gradient.colors.min(numbers.len() / 4);
    let (colors, steps) = numbers.split_at(count * 4);
    let (colors, _) = colors.as_chunks::<4>();
    let (mut steps, odd) = steps.as_chunks::<2>();
    if !odd.is_empty() || (steps.len() < 2 && count > steps.len()) {
        steps = &[];
    }
    let mut stops: Vec<(f32, [f32; 4])> = Vec::with_capacity(count + steps.len());
    let mut next = 0;
    for &[place, r, g, b] in colors {
        if steps.is_empty() {
            stops.push((place, [r, g, b, 1.0]));
            continue;
        }
        if next < steps.len() {
            while let Some(&[before, a]) = steps.get(next).filter(|step| step[0] < place) {
                stops.push((before, [r, g, b, a]));
                next += 1;
            }
            if next == steps.len() {
                continue;
            }
        }
        let a = match (next.min(steps.len() - 1), next == steps.len()) {
            (0, _) => steps[0][1],
            (last, true) if place > steps[last][0] => steps[last][1],
            (i, _) => {
                let ([start, from], [end, to]) = (steps[i - 1], steps[i]);
                let t = if end > start {
                    (place - start) / (end - start)
                } else {
                    1.0
                };
                from + (to - from) * t
            }
        };
        stops.push((place, [r, g, b, a]));
        next = (next + 1).min(steps.len());
    }
    let mut last = 0.0;
    let stop = |(place, [r, g, b, a]): (f32, [f32; 4])| {
        last = place.clamp(last, 1.0);
        ColorStop {
            offset: last,
            color: DynamicColor::from_alpha_color(rgba(r, g, b, a * opacity)),
        }
    };
    stops.into_iter().map(stop).collect()
}

/// The outline of a composition where it is drawn, unless the whole picture is in it.
fn edges(size: Point, matrix: Affine, picture: &RenderContext) -> Option<BezPath> {
    let inner = Rect::from_origin_size(Point::ORIGIN, size.to_vec2().to_size());
    let [a, b, c, d, ..] = matrix.as_coeffs();
    let straight = (b == 0.0 && c == 0.0) || (a == 0.0 && d == 0.0);
    let bounds = matrix.transform_rect_bbox(inner);
    let covers = straight
        && bounds.x0 <= 0.0
        && bounds.y0 <= 0.0
        && bounds.x1 >= picture.width().into()
        && bounds.y1 >= picture.height().into();
    (!covers).then(|| matrix * inner.to_path(0.1))
}

/// A part of a value, where 255 is all of it.
fn times(value: u8, part: u8) -> u8 {
    let product = u16::from(value) * u16::from(part) + 128;
    ((product + (product >> 8)) >> 8) as u8
}
