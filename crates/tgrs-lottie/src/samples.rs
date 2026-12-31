//! Animations for the tests, put together from their parts.

use serde_json::{Value, json};

use crate::Animation;

pub(crate) const RED: [f32; 3] = [1.0, 0.0, 0.0];
pub(crate) const GREEN: [f32; 3] = [0.0, 1.0, 0.0];
pub(crate) const BLUE: [f32; 3] = [0.0, 0.0, 1.0];

/// An animation of 100 × 100 with 60 frames, one second.
pub(crate) fn animation(layers: &[Value], assets: &[Value]) -> Value {
    json!({
        "w": 100, "h": 100, "fr": 60, "ip": 0, "op": 60, "layers": layers, "assets": assets
    })
}

/// A value that stays.
pub(crate) fn fixed(value: impl Into<Value>) -> Value {
    json!({ "a": 0, "k": value.into() })
}

/// A value that goes from one to the other between two frames, as evenly as time.
pub(crate) fn moving(start: (i32, Value), end: (i32, Value)) -> Value {
    json!({ "a": 1, "k": [
        { "t": start.0, "s": start.1, "o": { "x": 0.3, "y": 0.3 }, "i": { "x": 0.7, "y": 0.7 } },
        { "t": end.0, "s": end.1 },
    ] })
}

/// A layer of shapes, seen in all frames.
pub(crate) fn layer(shapes: &[Value]) -> Value {
    json!({ "ty": 4, "ip": 0, "op": 60, "st": 0, "ks": {}, "shapes": shapes })
}

/// A layer with a composition of the same size.
pub(crate) fn nested(id: &str) -> Value {
    json!({ "ty": 0, "ip": 0, "op": 60, "st": 0, "ks": {}, "refId": id, "w": 100, "h": 100 })
}

/// A value with others set, `path` as in a JSON pointer.
pub(crate) fn with(mut value: Value, path: &str, new: Value) -> Value {
    let (parent, key) = path.rsplit_once('/').unwrap();
    value.pointer_mut(parent).unwrap()[key] = new;
    value
}

/// A rectangle by its corner and size, in one color.
pub(crate) fn box_of(rect: [f32; 4], color: [f32; 3]) -> Value {
    group(vec![rectangle(rect), fill(color)])
}

pub(crate) fn group(items: Vec<Value>) -> Value {
    json!({ "ty": "gr", "it": items })
}

pub(crate) fn rectangle([x, y, w, h]: [f32; 4]) -> Value {
    json!({
        "ty": "rc",
        "p": fixed(vec![x + w / 2.0, y + h / 2.0]),
        "s": fixed(vec![w, h]),
        "r": fixed(0),
    })
}

pub(crate) fn fill(color: [f32; 3]) -> Value {
    json!({ "ty": "fl", "c": fixed(color.to_vec()), "o": fixed(100), "r": 1 })
}

/// A line around, without round ends.
pub(crate) fn stroke(color: [f32; 3], width: f32) -> Value {
    json!({
        "ty": "st", "c": fixed(color.to_vec()), "o": fixed(100), "w": fixed(width),
        "lc": 1, "lj": 1, "ml": 4,
    })
}

/// A line from corner to corner.
pub(crate) fn line(corners: &[[f32; 2]], closed: bool) -> Value {
    json!({ "ty": "sh", "ks": fixed(outline(corners, closed)) })
}

pub(crate) fn outline(corners: &[[f32; 2]], closed: bool) -> Value {
    let straight = vec![[0.0, 0.0]; corners.len()];
    json!({ "v": corners, "i": straight, "o": straight, "c": closed })
}

/// One with everything there is.
pub(crate) fn rich() -> Value {
    let gradient = json!({
        "ty": "gf", "t": 2, "o": fixed(80), "r": 2, "s": fixed(vec![0, 0]),
        "e": fixed(vec![20, 0]), "h": fixed(50), "a": fixed(30),
        "g": { "p": 2, "k": moving(
            (0, json!([0, 1, 0, 0, 1, 0, 0, 1, 0, 1, 0.5, 0.2])),
            (30, json!([0, 0, 1, 0, 1, 1, 1, 1, 0.1, 1, 1, 0])),
        ) },
    });
    let dashed = json!({
        "ty": "gs", "t": 1, "o": fixed(100), "w": moving((0, json!([2])), (30, json!([6]))),
        "lc": 2, "lj": 2, "s": fixed(vec![0, 0]), "e": fixed(vec![50, 0]),
        "g": { "p": 2, "k": fixed(vec![0, 1, 1, 1, 1, 0, 0, 0]) },
        "d": [{ "n": "d", "v": fixed(3) }, { "n": "g", "v": fixed(2) }, { "n": "o", "v": fixed(1) }],
    });
    let shapes = [
        group(vec![
            json!({ "ty": "el", "p": fixed(vec![30, 30]), "s": fixed(vec![40, 30]), "d": 3 }),
            rectangle([10.0, 10.0, 50.0, 30.0]),
            json!({ "ty": "tm", "m": 2, "s": moving((0, json!([0])), (40, json!([60]))),
                "e": fixed(80), "o": fixed(90) }),
            gradient,
            dashed,
            json!({ "ty": "tr", "p": fixed(vec![5, 5]), "a": fixed(vec![1, 1]),
                "s": fixed(vec![90, 110]), "r": fixed(15), "o": fixed(90) }),
        ]),
        json!({ "ty": "sh", "ks": moving(
            (0, json!([outline(&[[0.0, 0.0], [50.0, 0.0], [50.0, 50.0]], true)])),
            (30, json!([outline(&[[9.0, 9.0], [90.0, 0.0], [50.0, 90.0]], true)])),
        ) }),
        fill(BLUE),
    ];
    let mut masked = layer(&shapes);
    masked["ind"] = json!(1);
    masked["parent"] = json!(2);
    masked["hasMask"] = json!(true);
    masked["masksProperties"] = json!(["a", "s", "i", "f"].map(|mode| json!({
        "mode": mode, "inv": mode == "f", "o": fixed(70),
        "pt": fixed(outline(&[[0.0, 0.0], [80.0, 0.0], [80.0, 80.0], [0.0, 80.0]], true)),
    })));
    masked["ks"] = json!({
        "p": { "s": true, "x": fixed(3), "y": moving((0, json!([0])), (59, json!([20]))) },
        "a": fixed(vec![2, 2]), "s": fixed(vec![80, 80]), "r": fixed(10), "o": fixed(60),
    });
    let mut parent = json!({ "ty": 3, "ind": 2, "ip": 0, "op": 60, "ks": {} });
    parent["ks"]["p"] = json!({ "a": 1, "k": [
        { "t": 0, "s": [0, 0, 0], "to": [10, 0, 0], "ti": [0, 10, 0],
          "o": { "x": [0.2], "y": [0] }, "i": { "x": [0.8], "y": [1] } },
        { "t": 30, "s": [20, 20, 0], "h": 1 },
        { "t": 50, "s": [0, 0, 0] },
    ] });
    let mut inner = nested("inner");
    inner["tt"] = json!(3);
    inner["ks"]["o"] = fixed(50);
    inner["sr"] = json!(2);
    inner["st"] = json!(-5);
    let mut timed = nested("inner");
    timed["tm"] = moving((0, json!([0])), (59, json!([0.5])));
    timed["w"] = json!(60);
    let simple = layer(&[box_of([0.0, 0.0, 50.0, 100.0], RED)]);
    animation(
        &[simple, inner, timed],
        &[json!({ "id": "inner", "layers": [parent, masked] })],
    )
}

/// The animation as it is drawn.
pub(crate) fn read(animation: &Value) -> Animation {
    Animation::from_json(animation.to_string().as_bytes()).unwrap()
}

/// The red, green, blue and opacity of points of a frame, drawn as large as it is.
pub(crate) fn pixels<const N: usize>(
    animation: &Value,
    frame: u32,
    points: [(usize, usize); N],
) -> [[u8; 4]; N] {
    let rgba = read(animation).render(frame, 100, 100);
    points.map(|(x, y)| std::array::from_fn(|i| rgba[(y * 100 + x) * 4 + i]))
}
