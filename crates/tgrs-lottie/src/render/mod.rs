//! One frame of an animation as pixels.

use std::cell::Cell;
use std::ops::Range;

use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Path, PathBuilder, Pixmap, PixmapPaint, Point,
    RadialGradient, Shader, SpreadMode, StrokeDash, Transform,
};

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

/// So many curves of an outline are a step.
const CURVES: usize = 16;

/// The most dashes of one line; with more it has no gaps.
const MAX_DASHES: f32 = 10_000.0;

/// Draws a frame, counted from 0. The result is empty if there is no room for anything.
pub(crate) fn frame(model: &Model, frame: u32, width: u32, height: u32) -> Vec<u8> {
    let Some(mut pixmap) = Pixmap::new(width, height) else {
        return Vec::new();
    };
    let frame = frame.min(model.frames - 1).cast_signed();
    let (w, h) = (width as f32, height as f32);
    let scale = (w / model.width).min(h / model.height);
    let matrix = Transform::from_translate(
        (w - model.width * scale) / 2.0,
        (h - model.height * scale) / 2.0,
    )
    .pre_scale(scale, scale);
    let renderer = Renderer {
        model,
        steps: Cell::new(MAX_STEPS),
    };
    let scene = Scene {
        frame: model.first.saturating_add(frame),
        matrix,
        opacity: 1.0,
        mask: None,
        depth: 0,
    };
    renderer.composition(&model.compositions[0], &scene, &mut pixmap);
    pixmap.take_demultiplied()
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
    matrix: Transform,
    opacity: f32,
    mask: Option<&'a tiny_skia::Mask>,
    depth: u32,
}

impl Renderer<'_> {
    /// Takes steps; false when there are none left.
    fn step(&self, steps: u32) -> bool {
        let left = self.steps.get().checked_sub(steps);
        self.steps.set(left.unwrap_or_default());
        left.is_some()
    }

    fn composition(&self, layers: &[Layer], scene: &Scene<'_>, into: &mut Pixmap) {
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
        into: &mut Pixmap,
    ) {
        let (Some(mut picture), Some(mut cutter)) = (self.aside(into), self.aside(into)) else {
            return;
        };
        self.layer(layers, layer, scene, &mut picture);
        self.layer(layers, by, scene, &mut cutter);
        for (pixel, by) in picture
            .data_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(cutter.pixels())
        {
            let there = if matte.by_light {
                let light = 299 * u32::from(by.red())
                    + 587 * u32::from(by.green())
                    + 114 * u32::from(by.blue());
                (light / 1000) as u8
            } else {
                by.alpha()
            };
            let there = if matte.inverted { 255 - there } else { there };
            for channel in pixel {
                *channel = times(*channel, there);
            }
        }
        draw(&picture, 1.0, into);
    }

    /// A transparent picture of the same size.
    fn aside(&self, like: &Pixmap) -> Option<Pixmap> {
        self.step(WHOLE)
            .then(|| Pixmap::new(like.width(), like.height()))?
    }

    fn layer(&self, layers: &[Layer], index: usize, scene: &Scene<'_>, into: &mut Pixmap) {
        let layer = &layers[index];
        let frame = scene.frame as f32;
        let opacity = scene.opacity * layer.place.opacity(frame);
        if opacity <= 0.0 || !self.step(1) || matches!(layer.content, Content::Nothing) {
            return;
        }
        let mut place = layer.place.matrix(frame);
        let mut parent = layer.parent;
        while let Some(index) = parent {
            place = place.post_concat(layers[index].place.matrix(frame));
            parent = layers[index].parent;
        }
        let matrix = scene.matrix.pre_concat(place);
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

    fn nested(&self, nested: &Nested, scene: &Scene<'_>, into: &mut Pixmap) {
        if scene.depth >= MAX_DEPTH {
            return;
        }
        let layers = &self.model.compositions[nested.index];
        let frame = match &nested.time {
            None => (scene.frame - nested.start) as f32,
            Some(seconds) => (seconds.at(scene.frame as f32) * self.model.frame_rate)
                .clamp(0.0, self.model.frames as f32 - 1.0),
        };
        let clip = match nested.size.and_then(|size| corners(size, scene.matrix)) {
            Some(path) if !covers(&path, into) => {
                let Some(mask) = outside_hidden(&path, scene.mask, into) else {
                    return;
                };
                Some(mask)
            }
            _ => None,
        };
        let mut scene = Scene {
            frame: (frame.trunc() / nested.stretch) as i32,
            mask: clip.as_ref().or(scene.mask),
            depth: scene.depth + 1,
            ..*scene
        };
        if scene.opacity >= 1.0 || layers.len() < 2 {
            self.composition(layers, &scene, into);
            return;
        }
        // Its layers become transparent together, not each through the others
        if let Some(mut picture) = self.aside(into) {
            let opacity = std::mem::replace(&mut scene.opacity, 1.0);
            self.composition(layers, &scene, &mut picture);
            draw(&picture, opacity, into);
        }
    }

    /// What the masks of a layer leave of it, and of what is left around it.
    fn mask(
        &self,
        layer: &Layer,
        matrix: Transform,
        scene: &Scene<'_>,
        like: &Pixmap,
    ) -> Option<tiny_skia::Mask> {
        let empty = || tiny_skia::Mask::new(like.width(), like.height());
        let mut whole = empty()?;
        for (i, mask) in layer.masks.iter().enumerate() {
            if !self.step(WHOLE) {
                return None;
            }
            let mut one = empty()?;
            let mut path = PathBuilder::new();
            let frame = scene.frame as f32;
            mask.outline.at(frame).add_to(&mut path, matrix);
            if let Some(path) = path.finish() {
                one.fill_path(&path, FillRule::Winding, true, Transform::identity());
            }
            let opacity = (part(&mask.opacity, frame) * 255.0) as u8;
            if i == 0 && matches!(mask.mode, MaskMode::Subtract | MaskMode::Intersect) {
                whole.invert();
            }
            for (whole, one) in whole.data_mut().iter_mut().zip(one.data()) {
                let one = times(*one, opacity);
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
            for (whole, around) in whole.data_mut().iter_mut().zip(around.data()) {
                *whole = times(*whole, *around);
            }
        }
        Some(whole)
    }

    fn shapes(&self, items: &[Item], scene: &Scene<'_>, into: &mut Pixmap) {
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
        outlines: &[(Vec<Outline>, Transform)],
        scene: &Scene<'_>,
        into: &mut Pixmap,
    ) {
        if painted.opacity <= 0.0 {
            return;
        }
        let outlines = &outlines[painted.outlines.clone()];
        let mut path = PathBuilder::new();
        for (pieces, matrix) in outlines {
            for piece in pieces {
                piece.add_to(&mut path, *matrix);
            }
        }
        let frame = scene.frame as f32;
        let (Some(path), Some(shader)) = (path.finish(), shader(painted, frame)) else {
            return;
        };
        let stroke = match &painted.paint.kind {
            PaintKind::Fill(_) => None,
            PaintKind::Stroke(stroke) => {
                let pieces = outlines.iter().flat_map(|(pieces, _)| pieces);
                Some(self::stroke(stroke, frame, painted.matrix, pieces))
            }
        };
        let bounds = path.bounds();
        let wider = stroke.as_ref().map_or(0.0, |stroke| stroke.width.max(0.0));
        let part = |length: f32, whole: u32| ((length + wider) / whole as f32).min(1.0);
        let part = part(bounds.width(), into.width()) * part(bounds.height(), into.height());
        if !self.step((part * WHOLE as f32) as u32 + (path.len() / CURVES) as u32) {
            return;
        }
        let paint = tiny_skia::Paint {
            shader,
            anti_alias: true,
            ..tiny_skia::Paint::default()
        };
        let place = Transform::identity();
        match (&painted.paint.kind, stroke) {
            (PaintKind::Fill(rule), _) => {
                into.fill_path(&path, &paint, *rule, place, scene.mask);
            }
            (_, Some(stroke)) if stroke.width > 0.0 => {
                into.stroke_path(&path, &paint, &stroke, place, scene.mask);
            }
            _ => {}
        }
    }

    /// Goes through shapes in the order of the file: a paint colors the outlines that came
    /// before it in the same group, a trim shortens them for every paint.
    fn collect<'a>(
        &self,
        items: &'a [Item],
        frame: f32,
        matrix: Transform,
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
                    let matrix = matrix.pre_concat(place.matrix(frame));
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
                    radius.at(frame),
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
    outlines: Vec<(Vec<Outline>, Transform)>,
    painted: Vec<Painted<'a>>,
}

/// A paint with the outlines it colors.
struct Painted<'a> {
    paint: &'a Paint,
    outlines: Range<usize>,
    matrix: Transform,
    opacity: f32,
}

/// Shortens outlines to what a trim leaves of them.
fn trimmed(trim: &Trim, frame: f32, outlines: &mut [(Vec<Outline>, Transform)]) {
    let (start, end) = (part(&trim.start, frame), part(&trim.end, frame));
    let (start, end) = (start.min(end), start.max(end));
    if end - start >= 1.0 {
        return;
    }
    let turn = (trim.offset.at(frame) / 360.0).rem_euclid(1.0);
    let (start, end) = (start + turn, end + turn);
    // What is over the end goes on from the start
    let spans = if start >= 1.0 {
        [(start - 1.0, end - 1.0), (0.0, 0.0)]
    } else {
        [(start, end.min(1.0)), (0.0, end - 1.0)]
    };
    let length = |pieces: &[Outline]| pieces.iter().map(Outline::length).sum::<f32>();
    let whole: f32 = if trim.as_one {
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
                let part = |at: f32| ((at * span - before) / length).clamp(0.0, 1.0);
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

fn stroke<'a>(
    stroke: &Stroke,
    frame: f32,
    matrix: Transform,
    outlines: impl Iterator<Item = &'a Outline>,
) -> tiny_skia::Stroke {
    let scale = scale(matrix);
    let lengths = stroke.dashes.iter().map(|dash| dash.at(frame).max(0.0));
    let mut dashes: Vec<f32> = lengths.collect();
    if dashes.len() % 2 == 1 {
        // A dash without a gap has one as long as itself
        dashes.extend(dashes.last().copied());
    }
    let few = !dashes.is_empty() && {
        let turn: f32 = dashes.iter().sum();
        let length: f32 = outlines.map(Outline::length).sum();
        length * dashes.len() as f32 <= turn * MAX_DASHES
    };
    let dash = few.then(|| {
        let dashes = dashes.iter().map(|dash| dash * scale).collect();
        StrokeDash::new(dashes, stroke.dash_offset.at(frame) * scale)
    });
    tiny_skia::Stroke {
        width: stroke.width.at(frame) * scale,
        miter_limit: stroke.miter_limit,
        line_cap: stroke.cap,
        line_join: stroke.join,
        dash: dash.flatten(),
    }
}

/// How much larger a transform makes things, on the diagonal.
fn scale(matrix: Transform) -> f32 {
    let x = matrix.sx + matrix.kx;
    let y = matrix.ky + matrix.sy;
    x.hypot(y) / std::f32::consts::SQRT_2
}

fn shader(painted: &Painted<'_>, frame: f32) -> Option<Shader<'static>> {
    match &painted.paint.color {
        PaintColor::One(color) => {
            let [r, g, b] = color.at(frame);
            Some(Shader::SolidColor(rgba(r, g, b, painted.opacity)))
        }
        PaintColor::Gradient(gradient) => {
            let stops = stops(gradient, frame, painted.opacity);
            let (start, end) = (gradient.start.at(frame), gradient.end.at(frame));
            if !gradient.radial {
                return LinearGradient::new(start, end, stops, SpreadMode::Pad, painted.matrix);
            }
            let radius = start.distance(end);
            let (length, angle) = &gradient.highlight;
            let length = (length.at(frame) / 100.0).clamp(-0.99, 0.99) * radius;
            let angle = (end.y - start.y).atan2(end.x - start.x) + angle.at(frame).to_radians();
            let focus = start + Point::from_xy(angle.cos() * length, angle.sin() * length);
            RadialGradient::new(
                focus,
                0.0,
                start,
                radius,
                stops,
                SpreadMode::Pad,
                painted.matrix,
            )
        }
    }
}

fn rgba(r: f32, g: f32, b: f32, a: f32) -> Color {
    let [r, g, b, a] = [r, g, b, a].map(|c| c.clamp(0.0, 1.0));
    Color::from_rgba(r, g, b, a).unwrap_or(Color::TRANSPARENT)
}

/// The colors of a gradient.
///
/// Its steps of opacity are at places of their own. They are joined to the colors as in
/// Telegram Desktop's engine, whose pictures people know, and not as exactly as could be: a
/// step has the color that comes after it, and the first step at or after a color is only
/// there for the opacity of that color.
fn stops(gradient: &Gradient, frame: f32, opacity: f32) -> Vec<GradientStop> {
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
    stops
        .into_iter()
        .map(|(place, [r, g, b, a])| GradientStop::new(place, rgba(r, g, b, a * opacity)))
        .collect()
}

/// The outline of a composition where it is drawn.
fn corners(size: Point, matrix: Transform) -> Option<Path> {
    let rect = tiny_skia::Rect::from_xywh(0.0, 0.0, size.x, size.y)?;
    PathBuilder::from_rect(rect).transform(matrix)
}

/// Whether a rectangle that isn't turned has the whole picture in it.
fn covers(path: &Path, picture: &Pixmap) -> bool {
    let points = path.points();
    let straight = points
        .windows(2)
        .all(|pair| pair[0].x == pair[1].x || pair[0].y == pair[1].y);
    let bounds = path.bounds();
    straight
        && bounds.left() <= 0.0
        && bounds.top() <= 0.0
        && bounds.right() >= picture.width() as f32
        && bounds.bottom() >= picture.height() as f32
}

fn outside_hidden(
    path: &Path,
    around: Option<&tiny_skia::Mask>,
    like: &Pixmap,
) -> Option<tiny_skia::Mask> {
    let identity = Transform::identity();
    if let Some(around) = around {
        let mut mask = around.clone();
        mask.intersect_path(path, FillRule::Winding, true, identity);
        return Some(mask);
    }
    let mut mask = tiny_skia::Mask::new(like.width(), like.height())?;
    mask.fill_path(path, FillRule::Winding, true, identity);
    Some(mask)
}

/// Puts one picture over another of the same size.
fn draw(picture: &Pixmap, opacity: f32, into: &mut Pixmap) {
    let paint = PixmapPaint {
        opacity,
        ..PixmapPaint::default()
    };
    into.draw_pixmap(0, 0, picture.as_ref(), &paint, Transform::identity(), None);
}

/// A part of a value, where 255 is all of it.
fn times(value: u8, part: u8) -> u8 {
    let product = u16::from(value) * u16::from(part) + 128;
    ((product + (product >> 8)) >> 8) as u8
}
