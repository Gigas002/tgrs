//! From the JSON of an animation to its [`Model`].
//!
//! Only what makes the whole animation useless is an error. A value that is missing or
//! makes no sense is the one it has by default, as in Telegram Desktop's engine.

use std::collections::HashMap;

use serde_json::Value;
use vello_cpu::kurbo::{Cap, Join, Point, Vec2};
use vello_cpu::peniko::Fill;

use crate::Error;
use crate::model::{
    Content, Gradient, Item, Layer, Mask, MaskMode, Matte, Model, Nested, Paint, PaintColor,
    PaintKind, Place, Position, Stroke, Trim,
};
use crate::outline::Outline;
use crate::value::{Animated, Bend, Ease, Key, Mix};

#[cfg(test)]
mod tests;

/// No number of an animation is farther from 0 than this.
const FAR: f64 = 1_000_000.0;

/// The most frames an animation has, and the most of them in a second: more than Telegram
/// takes (3 seconds of 60), less than could keep a computer busy.
const MAX_FRAMES: i32 = 3_600;
const MAX_FRAME_RATE: f32 = 120.0;

/// How many layers a layer moves with, one with the other.
const MAX_PARENTS: usize = 100;

/// Reads the JSON of an animation.
pub(crate) fn model(json: &[u8]) -> Result<Model, Error> {
    let root: Value = serde_json::from_slice(json)?;
    let number_of = |key| number(root.get(key)).ok_or(Error::Missing(key));
    let (width, height) = (number_of("w")?, number_of("h")?);
    if width < 1.0 || height < 1.0 {
        return Err(Error::Missing("w"));
    }
    let frame_rate = number_of("fr")?;
    if frame_rate <= 0.0 {
        return Err(Error::Missing("fr"));
    }
    let (first, end) = (frame(root.get("ip")), frame(root.get("op")));
    if end <= first {
        return Err(Error::Missing("op"));
    }
    let layers = root.get("layers").and_then(Value::as_array);
    let layers = layers.ok_or(Error::Missing("layers"))?;

    let mut sources = vec![layers];
    let mut names = HashMap::new();
    for asset in list(root.get("assets")) {
        let id = asset.get("id").and_then(Value::as_str);
        let layers = asset.get("layers").and_then(Value::as_array);
        if let (Some(id), Some(layers)) = (id, layers) {
            names.insert(id, sources.len());
            sources.push(layers);
        }
    }
    Ok(Model {
        width,
        height,
        frame_rate: frame_rate.min(MAX_FRAME_RATE),
        first,
        frames: end.saturating_sub(first).min(MAX_FRAMES).unsigned_abs(),
        compositions: sources
            .into_iter()
            .map(|layers| composition(layers, &names))
            .collect(),
    })
}

fn composition(layers: &[Value], names: &HashMap<&str, usize>) -> Vec<Layer> {
    // Without a place a layer is none, and the one before it is cut out by the next
    let layers: Vec<&Value> = layers
        .iter()
        .filter(|layer| layer.get("ks").is_some())
        .collect();
    let mut ids = HashMap::new();
    for (i, layer) in layers.iter().enumerate() {
        if let Some(id) = whole(layer.get("ind")) {
            ids.entry(id).or_insert(i);
        }
    }
    let mut parents: Vec<Option<usize>> = layers
        .iter()
        .map(|layer| ids.get(&whole(layer.get("parent"))?).copied())
        .collect();
    for i in 0..parents.len() {
        // One that comes back to itself, or never ends, is none
        let above = std::iter::successors(parents[i], |&parent| parents[parent]);
        if above.take(MAX_PARENTS + 1).count() > MAX_PARENTS {
            parents[i] = None;
        }
    }
    layers
        .into_iter()
        .zip(parents)
        .map(|(layer, parent)| self::layer(layer, parent, names))
        .collect()
}

fn layer(layer: &Value, parent: Option<usize>, names: &HashMap<&str, usize>) -> Layer {
    let content = match whole(layer.get("ty")) {
        _ if flag(layer.get("hd")) => Content::Nothing,
        Some(0) => nested(layer, names).map_or(Content::Nothing, Content::Composition),
        Some(4) => Content::Shapes(items(layer.get("shapes"))),
        _ => Content::Nothing,
    };
    let masks = if flag(layer.get("hasMask")) {
        list(layer.get("masksProperties"))
            .iter()
            .filter_map(mask)
            .collect()
    } else {
        Vec::new()
    };
    let matte = match whole(layer.get("tt")) {
        Some(kind @ 1..=4) => Some(Matte {
            by_light: kind > 2,
            inverted: kind % 2 == 0,
        }),
        _ => None,
    };
    Layer {
        content,
        place: place(&layer["ks"]),
        parent,
        seen: frame(layer.get("ip"))..frame(layer.get("op")),
        masks,
        matte,
    }
}

fn nested(layer: &Value, names: &HashMap<&str, usize>) -> Option<Nested> {
    let size = (number(layer.get("w")), number(layer.get("h")));
    let stretch = number(layer.get("sr")).unwrap_or(1.0);
    Some(Nested {
        index: *names.get(layer.get("refId")?.as_str()?)?,
        size: match size {
            (Some(w), Some(h)) if w > 0.0 && h > 0.0 => Some(Point::new(w.into(), h.into())),
            _ => None,
        },
        start: number(layer.get("st")).unwrap_or_default() as i32,
        stretch: if stretch > 0.0 { stretch } else { 1.0 },
        time: match animated(layer.get("tm"), 0.0) {
            Animated::Fixed(_) => None,
            time @ Animated::Keys(_) => Some(time),
        },
    })
}

fn mask(mask: &Value) -> Option<Mask> {
    let mode = match mask.get("mode")?.as_str()? {
        "a" => MaskMode::Add,
        "s" => MaskMode::Subtract,
        "i" => MaskMode::Intersect,
        "f" => MaskMode::Difference,
        _ => return None,
    };
    Some(Mask {
        mode,
        inverted: flag(mask.get("inv")),
        outline: animated(mask.get("pt"), Outline::default()),
        opacity: animated(mask.get("o"), 100.0),
    })
}

fn place(place: &Value) -> Place {
    let point = |key: &str, default: f64| animated(place.get(key), Point::new(default, default));
    let position = match place.get("p") {
        Some(axes) if flag(axes.get("s")) => {
            Position::Axes(animated(axes.get("x"), 0.0), animated(axes.get("y"), 0.0))
        }
        _ => Position::Point(point("p", 0.0)),
    };
    // A layer that can be turned out of the plane has three rotations
    let rotation = place.get("r").or_else(|| place.get("rz"));
    Place {
        anchor: point("a", 0.0),
        position,
        scale: point("s", 100.0),
        rotation: animated(rotation, 0.0),
        opacity: animated(place.get("o"), 100.0),
    }
}

fn items(items: Option<&Value>) -> Vec<Item> {
    list(items)
        .iter()
        .filter(|item| !flag(item.get("hd")))
        .filter_map(item)
        .collect()
}

fn item(item: &Value) -> Option<Item> {
    let origin = Point::ZERO;
    // 3 runs against the clock
    let backwards = whole(item.get("d")) == Some(3);
    Some(match item.get("ty")?.as_str()? {
        "gr" => {
            let own = list(item.get("it"));
            let place = own.iter().find(|item| kind(item) == Some("tr"));
            Item::Group(
                items(item.get("it")),
                self::place(place.unwrap_or(&Value::Null)),
            )
        }
        "sh" => Item::Outline(animated(item.get("ks"), Outline::default())),
        "rc" => Item::Rectangle {
            center: animated(item.get("p"), origin),
            size: animated(item.get("s"), origin),
            radius: animated(item.get("r"), 0.0),
            backwards,
        },
        "el" => Item::Ellipse {
            center: animated(item.get("p"), origin),
            size: animated(item.get("s"), origin),
            backwards,
        },
        "tm" => Item::Trim(Trim {
            start: animated(item.get("s"), 0.0),
            end: animated(item.get("e"), 100.0),
            offset: animated(item.get("o"), 0.0),
            as_one: whole(item.get("m")) == Some(2),
        }),
        "fl" => paint(item, one_color(item), fill(item)),
        "st" => paint(item, one_color(item), stroke(item)),
        "gf" => paint(item, gradient(item)?, fill(item)),
        "gs" => paint(item, gradient(item)?, stroke(item)),
        _ => return None,
    })
}

fn kind(item: &Value) -> Option<&str> {
    item.get("ty").and_then(Value::as_str)
}

fn paint(item: &Value, color: PaintColor, kind: PaintKind) -> Item {
    Item::Paint(Paint {
        color,
        opacity: animated(item.get("o"), 100.0),
        kind,
    })
}

fn one_color(item: &Value) -> PaintColor {
    PaintColor::One(animated(item.get("c"), [1.0; 3]))
}

fn gradient(item: &Value) -> Option<PaintColor> {
    let origin = Point::ZERO;
    let stops = item.get("g")?;
    Some(PaintColor::Gradient(Gradient {
        radial: whole(item.get("t")) == Some(2),
        start: animated(item.get("s"), origin),
        end: animated(item.get("e"), origin),
        highlight: (animated(item.get("h"), 0.0), animated(item.get("a"), 0.0)),
        stops: animated(stops.get("k"), Vec::new()),
        colors: whole(stops.get("p"))
            .and_then(|count| usize::try_from(count).ok())
            .unwrap_or(usize::MAX),
    }))
}

fn fill(item: &Value) -> PaintKind {
    PaintKind::Fill(match whole(item.get("r")) {
        Some(2) => Fill::EvenOdd,
        _ => Fill::NonZero,
    })
}

fn stroke(item: &Value) -> PaintKind {
    let mut dashes = Vec::new();
    let mut dash_offset = Animated::Fixed(0.0);
    for dash in list(item.get("d")) {
        let length = animated(dash.get("v"), 0.0);
        if dash.get("n").and_then(Value::as_str) == Some("o") {
            dash_offset = length;
        } else {
            dashes.push(length);
        }
    }
    PaintKind::Stroke(Stroke {
        width: animated(item.get("w"), 0.0),
        cap: match whole(item.get("lc")) {
            Some(2) => Cap::Round,
            Some(3) => Cap::Square,
            _ => Cap::Butt,
        },
        join: match whole(item.get("lj")) {
            Some(2) => Join::Round,
            Some(3) => Join::Bevel,
            _ => Join::Miter,
        },
        miter_limit: number(item.get("ml")).unwrap_or(4.0),
        dashes,
        dash_offset,
    })
}

/// A value that JSON can hold.
trait Read: Mix {
    fn read(value: &Value) -> Option<Self>;
}

impl Read for f32 {
    /// A number, or the first one of a list.
    fn read(value: &Value) -> Option<Self> {
        number(Some(value)).or_else(|| number(value.get(0)))
    }
}

impl Read for Point {
    fn read(value: &Value) -> Option<Self> {
        let [x, y] = [0, 1].map(|i| number(value.get(i)));
        Some(Self::new(x?.into(), y?.into()))
    }
}

impl Read for [f32; 3] {
    fn read(value: &Value) -> Option<Self> {
        let [r, g, b] = [0, 1, 2].map(|i| number(value.get(i)));
        Some([r?, g?, b?])
    }
}

impl Read for Vec<f32> {
    fn read(value: &Value) -> Option<Self> {
        value.as_array()?.iter().map(|n| number(Some(n))).collect()
    }
}

impl Read for Outline {
    /// Corners, with the control points before and after each, from it.
    fn read(value: &Value) -> Option<Self> {
        // As the value of a key it is in a list
        let value = value.get(0).unwrap_or(value);
        let points = |key: &str| -> Option<Vec<Point>> {
            value
                .get(key)?
                .as_array()?
                .iter()
                .map(Point::read)
                .collect()
        };
        let (corners, into, out) = (points("v")?, points("i")?, points("o")?);
        if into.len() != corners.len() || out.len() != corners.len() {
            return None;
        }
        let closed = flag(value.get("c"));
        let curve = |from: usize, to: usize| {
            [
                corners[from] + out[from].to_vec2(),
                corners[to] + into[to].to_vec2(),
                corners[to],
            ]
        };
        let mut curves: Vec<_> = (1..corners.len()).map(|i| curve(i - 1, i)).collect();
        if closed && !corners.is_empty() {
            curves.push(curve(corners.len() - 1, 0));
        }
        Some(Self {
            start: corners.first().copied().unwrap_or_default(),
            curves,
            closed,
        })
    }
}

/// What a property is in every frame.
fn animated<T: Read>(property: Option<&Value>, default: T) -> Animated<T> {
    let Some(value) = property.and_then(|property| property.get("k")) else {
        return Animated::Fixed(default);
    };
    let keys = value.as_array().map_or(&[][..], Vec::as_slice);
    if keys.first().is_some_and(|key| key.get("t").is_some()) {
        let keys = self::keys(keys);
        if !keys.is_empty() {
            return Animated::Keys(keys);
        }
    }
    Animated::Fixed(T::read(value).unwrap_or(default))
}

fn keys<T: Read>(sources: &[Value]) -> Vec<Key<T>> {
    let time = |i: usize| number(sources.get(i).and_then(|key| key.get("t")));
    let value = |i: usize, name| sources.get(i)?.get(name).and_then(T::read);
    let mut keys = Vec::with_capacity(sources.len());
    let mut start = time(0).unwrap_or_default();
    for (i, source) in sources.iter().enumerate() {
        // One that is out of order takes no time
        let end = time(i + 1).map_or(start, |next| next.max(start));
        // The last one of older files has only a time: the value is in the one before it
        if let Some(from) = value(i, "s") {
            let to = value(i, "e").or_else(|| value(i + 1, "s"));
            keys.push(Key {
                start,
                end,
                to: to.unwrap_or_else(|| from.clone()),
                from,
                ease: (!flag(source.get("h"))).then(|| ease(source)),
                bend: bend(source),
            });
        }
        start = end;
    }
    keys
}

fn ease(key: &Value) -> Ease {
    let control = |name: &str, default: f32| {
        let point = key.get(name);
        ["x", "y"].map(|axis| {
            let value = point.and_then(|point| point.get(axis));
            value.and_then(f32::read).unwrap_or(default)
        })
    };
    Ease::new(control("o", 0.0), control("i", 1.0))
}

fn bend(key: &Value) -> Option<Bend> {
    let point = |name| {
        let point = key.get(name).and_then(Point::read);
        point.map_or(Vec2::ZERO, Point::to_vec2)
    };
    let bend = Bend {
        out: point("to"),
        into: point("ti"),
    };
    (bend != Bend::default()).then_some(bend)
}

fn list(value: Option<&Value>) -> &[Value] {
    value.and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn number(value: Option<&Value>) -> Option<f32> {
    Some(value?.as_f64()?.clamp(-FAR, FAR) as f32)
}

/// A whole number; some files have a point in it.
fn whole(value: Option<&Value>) -> Option<i64> {
    Some(value?.as_f64()?.clamp(-FAR, FAR) as i64)
}

fn frame(value: Option<&Value>) -> i32 {
    number(value).unwrap_or_default().round() as i32
}

/// A switch, which is a number in some files.
fn flag(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        value => number(value).is_some_and(|number| number != 0.0),
    }
}
