//! What an animation is made of, as it is drawn: numbers read, references resolved.

use vello_cpu::kurbo::{Affine, Cap, Join, Point};
use vello_cpu::peniko::Fill;

use crate::outline::Outline;
use crate::value::Animated;

/// A whole animation.
#[derive(Debug)]
pub(crate) struct Model {
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) frame_rate: f32,
    /// Its first frame, by the numbers of its layers.
    pub(crate) first: i32,
    pub(crate) frames: u32,
    /// Its compositions; the first one is the animation itself.
    pub(crate) compositions: Vec<Vec<Layer>>,
}

/// One layer of a composition, the front one first.
#[derive(Debug)]
pub(crate) struct Layer {
    pub(crate) content: Content,
    pub(crate) place: Place,
    /// The layer it moves with, by its index.
    pub(crate) parent: Option<usize>,
    /// The first frame it is seen in, and the one after the last.
    pub(crate) seen: std::ops::Range<i32>,
    pub(crate) masks: Vec<Mask>,
    /// How the layer in front of it, which isn't drawn then, cuts it out.
    pub(crate) matte: Option<Matte>,
}

#[derive(Debug)]
pub(crate) enum Content {
    /// Nothing to see; other layers may move with it.
    Nothing,
    Shapes(Vec<Item>),
    Composition(Nested),
}

/// A composition as a layer of another.
#[derive(Debug)]
pub(crate) struct Nested {
    /// Which one, by its index.
    pub(crate) index: usize,
    /// What isn't inside this size isn't drawn.
    pub(crate) size: Option<Point>,
    /// The frame of the outer composition it starts at.
    pub(crate) start: i32,
    /// How many times slower it runs.
    pub(crate) stretch: f32,
    /// The time in it, in seconds, if it doesn't just run.
    pub(crate) time: Option<Animated<f32>>,
}

/// Where a layer or a group is, how it is turned and how much of it is seen.
#[derive(Debug)]
pub(crate) struct Place {
    pub(crate) anchor: Animated<Point>,
    pub(crate) position: Position,
    /// In percent.
    pub(crate) scale: Animated<Point>,
    /// In degrees, clockwise.
    pub(crate) rotation: Animated<f32>,
    /// In percent.
    pub(crate) opacity: Animated<f32>,
}

#[derive(Debug)]
pub(crate) enum Position {
    Point(Animated<Point>),
    /// Each axis with keys of its own.
    Axes(Animated<f32>, Animated<f32>),
}

impl Place {
    /// From its own coordinates to those around it.
    pub(crate) fn matrix(&self, frame: f32) -> Affine {
        let position = match &self.position {
            Position::Point(point) => point.at(frame),
            Position::Axes(x, y) => Point::new(x.at(frame).into(), y.at(frame).into()),
        };
        let (anchor, scale) = (self.anchor.at(frame), self.scale.at(frame));
        Affine::translate(position.to_vec2())
            * Affine::rotate(f64::from(self.rotation.at(frame)).to_radians())
            * Affine::scale_non_uniform(scale.x / 100.0, scale.y / 100.0)
            * Affine::translate(-anchor.to_vec2())
    }

    /// How much of it is seen, 0 to 1.
    pub(crate) fn opacity(&self, frame: f32) -> f32 {
        part(&self.opacity, frame)
    }
}

/// A value in percent, as a part of 1.
pub(crate) fn part(percent: &Animated<f32>, frame: f32) -> f32 {
    (percent.at(frame) / 100.0).clamp(0.0, 1.0)
}

/// An outline that shows or hides parts of a layer.
#[derive(Debug)]
pub(crate) struct Mask {
    pub(crate) mode: MaskMode,
    /// Everything outside of the outline instead.
    pub(crate) inverted: bool,
    pub(crate) outline: Animated<Outline>,
    /// In percent.
    pub(crate) opacity: Animated<f32>,
}

/// What a mask does with those before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MaskMode {
    Add,
    Subtract,
    Intersect,
    Difference,
}

/// How a layer is cut out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Matte {
    /// By how light the other layer is, not by how opaque.
    pub(crate) by_light: bool,
    pub(crate) inverted: bool,
}

/// One of the shapes of a layer or a group, the front one first.
#[derive(Debug)]
pub(crate) enum Item {
    Group(Vec<Item>, Place),
    Outline(Animated<Outline>),
    Rectangle {
        center: Animated<Point>,
        size: Animated<Point>,
        radius: Animated<f32>,
        backwards: bool,
    },
    Ellipse {
        center: Animated<Point>,
        size: Animated<Point>,
        backwards: bool,
    },
    /// Leaves a part of the outlines before it.
    Trim(Trim),
    /// Colors the outlines before it.
    Paint(Paint),
}

/// What is left of an outline, in percent of its length.
#[derive(Debug)]
pub(crate) struct Trim {
    pub(crate) start: Animated<f32>,
    pub(crate) end: Animated<f32>,
    /// In degrees, where 360 are the whole length.
    pub(crate) offset: Animated<f32>,
    /// Of all outlines together, one after the other.
    pub(crate) as_one: bool,
}

#[derive(Debug)]
pub(crate) struct Paint {
    pub(crate) color: PaintColor,
    /// In percent.
    pub(crate) opacity: Animated<f32>,
    pub(crate) kind: PaintKind,
}

#[derive(Debug)]
pub(crate) enum PaintColor {
    One(Animated<[f32; 3]>),
    Gradient(Gradient),
}

#[derive(Debug)]
pub(crate) enum PaintKind {
    Fill(Fill),
    Stroke(Stroke),
}

#[derive(Debug)]
pub(crate) struct Stroke {
    pub(crate) width: Animated<f32>,
    pub(crate) cap: Cap,
    pub(crate) join: Join,
    pub(crate) miter_limit: f32,
    /// How long a dash and a gap are, in turns; empty for a line without gaps.
    pub(crate) dashes: Vec<Animated<f32>>,
    /// Where in them the line starts.
    pub(crate) dash_offset: Animated<f32>,
}

#[derive(Debug)]
pub(crate) struct Gradient {
    pub(crate) radial: bool,
    pub(crate) start: Animated<Point>,
    pub(crate) end: Animated<Point>,
    /// How far the point it shines from is from the center, in percent of the radius, and at
    /// which angle.
    pub(crate) highlight: (Animated<f32>, Animated<f32>),
    /// Position, red, green and blue of every color, then position and opacity of every
    /// step of opacity.
    pub(crate) stops: Animated<Vec<f32>>,
    /// How many of them are colors.
    pub(crate) colors: usize,
}
