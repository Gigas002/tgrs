use serde_json::{Value, json};

use crate::samples::{
    BLUE, GREEN, RED, animation, box_of, fill, fixed, group, layer, line, moving, nested, outline,
    pixels, read, rectangle, stroke, with,
};

const NONE: [u8; 4] = [0; 4];
const R: [u8; 4] = [255, 0, 0, 255];
const G: [u8; 4] = [0, 255, 0, 255];
const B: [u8; 4] = [0, 0, 255, 255];
const ALL: [f32; 4] = [0.0, 0.0, 100.0, 100.0];
const LEFT: [f32; 4] = [0.0, 0.0, 50.0, 100.0];

/// The left and the right half.
const HALVES: [(usize, usize); 2] = [(25, 50), (75, 50)];

fn one_layer(shapes: &[Value]) -> Value {
    animation(&[layer(shapes)], &[])
}

fn near(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2)
}

#[test]
fn what_comes_first_is_in_front() {
    let shapes = one_layer(&[box_of(LEFT, RED), box_of(ALL, GREEN)]);
    assert_eq!(pixels(&shapes, 0, HALVES), [R, G]);
    let layers = animation(
        &[layer(&[box_of(LEFT, BLUE)]), layer(&[box_of(ALL, GREEN)])],
        &[],
    );
    assert_eq!(pixels(&layers, 0, HALVES), [B, G]);
}

#[test]
fn it_is_in_the_middle_as_large_as_fits() {
    let rgba = read(&one_layer(&[box_of(ALL, RED)])).render(0, 40, 20);
    let seen: Vec<bool> = rgba[..40 * 4].chunks(4).map(|pixel| pixel == R).collect();
    let expected: Vec<bool> = (0..40).map(|x| (10..30).contains(&x)).collect();
    assert_eq!(seen, expected);
}

#[test]
fn a_fill_colors_all_outlines_before_it_as_one() {
    let inner = || rectangle([25.0, 25.0, 50.0, 50.0]);
    let points = [(10, 50), (50, 50)];
    let whole = one_layer(&[rectangle(ALL), inner(), fill(RED)]);
    assert_eq!(pixels(&whole, 0, points), [R, R]);
    let hole = with(fill(RED), "/r", json!(2));
    let ring = one_layer(&[rectangle(ALL), group(vec![inner()]), hole.clone()]);
    assert_eq!(pixels(&ring, 0, points), [R, NONE]);
    // One in a group of its own doesn't see those around it
    let apart = one_layer(&[rectangle(ALL), group(vec![inner(), hole])]);
    assert_eq!(pixels(&apart, 0, points), [NONE, R]);
}

#[test]
fn a_backwards_outline_in_another_is_a_hole() {
    let hole = with(rectangle([25.0, 25.0, 50.0, 50.0]), "/d", json!(3));
    let ring = one_layer(&[rectangle(ALL), hole, fill(RED)]);
    assert_eq!(pixels(&ring, 0, [(10, 50), (50, 50)]), [R, NONE]);
}

#[test]
fn a_layer_moves_turns_and_grows_with_its_parent() {
    let mut child = layer(&[box_of([0.0, 0.0, 10.0, 10.0], RED)]);
    child["parent"] = json!(7);
    let mut parent = json!({ "ty": 3, "ind": 7, "ip": 0, "op": 0 });
    parent["ks"] = json!({
        "p": moving((0, json!([50, 50])), (40, json!([90, 50]))),
        "r": fixed(180), "s": fixed(vec![200, 200]),
    });
    let animation = animation(&[child, parent], &[]);
    let points = [(40, 40), (60, 40), (60, 60)];
    assert_eq!(pixels(&animation, 0, points), [R, NONE, NONE]);
    assert_eq!(pixels(&animation, 20, points), [NONE, R, NONE]);
}

#[test]
fn a_layer_is_seen_in_its_frames_only() {
    let mut late = layer(&[box_of(ALL, RED)]);
    (late["ip"], late["op"]) = (json!(10), json!(20));
    let animation = animation(&[late], &[]);
    let seen = [9, 10, 19, 20].map(|frame| pixels(&animation, frame, [(50, 50)]) == [R]);
    assert_eq!(seen, [false, true, true, false]);
    let hidden = with(one_layer(&[box_of(ALL, RED)]), "/layers/0/hd", json!(true));
    assert_eq!(pixels(&hidden, 0, [(50, 50)]), [NONE]);
}

#[test]
fn a_matte_cuts_the_layer_behind_it_out() {
    let cut = |kind: i32, color: [f32; 3]| {
        let mut behind = layer(&[box_of(ALL, RED)]);
        behind["tt"] = json!(kind);
        animation(&[layer(&[box_of(LEFT, color)]), behind], &[])
    };
    assert_eq!(pixels(&cut(1, GREEN), 0, HALVES), [R, NONE]);
    assert_eq!(pixels(&cut(2, GREEN), 0, HALVES), [NONE, R]);
    let [left, right] = pixels(&cut(3, BLUE), 0, HALVES);
    assert!(
        near(left, [255, 0, 0, 29]) && right == NONE,
        "{left:?}, {right:?}"
    );
    let [left, right] = pixels(&cut(4, BLUE), 0, HALVES);
    assert!(
        near(left, [255, 0, 0, 226]) && right == R,
        "{left:?}, {right:?}"
    );
}

#[test]
fn masks_add_up_and_take_away() {
    let mask = |mode: &str, [x, y, w, h]: [f32; 4]| {
        let corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        json!({ "mode": mode, "inv": false, "pt": fixed(outline(&corners, true)), "o": fixed(100) })
    };
    let masked = |masks: Vec<Value>| {
        let mut layer = layer(&[box_of(ALL, RED)]);
        (layer["hasMask"], layer["masksProperties"]) = (json!(true), json!(masks));
        pixels(&animation(&[layer], &[]), 0, [(10, 50), (40, 50), (75, 50)])
    };
    let middle = [30.0, 0.0, 30.0, 100.0];
    assert_eq!(masked(vec![mask("a", LEFT)]), [R, R, NONE]);
    assert_eq!(
        masked(vec![mask("a", LEFT), mask("s", middle)]),
        [R, NONE, NONE]
    );
    assert_eq!(masked(vec![mask("s", middle)]), [R, NONE, R]);
    assert_eq!(
        masked(vec![mask("a", LEFT), mask("i", middle)]),
        [NONE, R, NONE]
    );
    assert_eq!(
        masked(vec![mask("a", LEFT), mask("f", ALL)]),
        [NONE, NONE, R]
    );
    assert_eq!(
        masked(vec![with(mask("a", LEFT), "/inv", json!(true))]),
        [NONE, NONE, R]
    );
    let half = with(mask("a", LEFT), "/o", fixed(50));
    assert!(near(masked(vec![half])[0], [255, 0, 0, 127]));
}

#[test]
fn a_composition_becomes_transparent_as_one() {
    let inner = json!({ "id": "a", "layers": [
        layer(&[box_of(LEFT, RED)]), layer(&[box_of(ALL, GREEN)]),
    ] });
    let outer = with(nested("a"), "/ks/o", fixed(50));
    let [left, right] = pixels(&animation(&[outer], &[inner]), 0, HALVES);
    assert!(
        near(left, [255, 0, 0, 128]),
        "no green through the red: {left:?}"
    );
    assert!(near(right, [0, 255, 0, 128]), "{right:?}");
}

#[test]
fn a_composition_has_a_size_and_a_time_of_its_own() {
    let mut late = layer(&[box_of(ALL, RED)]);
    (late["ip"], late["op"]) = (json!(20), json!(30));
    let inner = json!({ "id": "a", "layers": [late] });
    let shown = |outer: Value, frames: [u32; 4]| {
        let animation = animation(&[outer], std::slice::from_ref(&inner));
        frames.map(|frame| pixels(&animation, frame, [(25, 50)]) == [R])
    };
    let later = with(nested("a"), "/st", json!(5));
    assert_eq!(shown(later, [24, 25, 34, 35]), [false, true, true, false]);
    let slower = with(nested("a"), "/sr", json!(2));
    assert_eq!(shown(slower, [20, 40, 58, 59]), [false, true, true, true]);
    let still = with(
        nested("a"),
        "/tm",
        moving((0, json!([0.4])), (30, json!([0.0]))),
    );
    assert_eq!(shown(still, [0, 1, 20, 40]), [true, true, false, false]);
    let narrow = with(with(nested("a"), "/w", json!(50)), "/st", json!(-20));
    assert_eq!(
        pixels(&animation(&[narrow], &[inner]), 0, HALVES),
        [R, NONE]
    );
}

#[test]
fn a_composition_in_itself_ends() {
    let inner = json!({ "id": "a", "layers": [
        nested("a"), nested("a"), nested("a"), layer(&[box_of(ALL, RED)]),
    ] });
    let animation = animation(&[with(nested("a"), "/ks/o", fixed(50))], &[inner]);
    assert_eq!(read(&animation).render(0, 20, 20).len(), 1600);
}

#[test]
fn a_trim_leaves_a_part_of_a_line() {
    let trimmed = |start: Value, end: f32, offset: f32| {
        let trim = json!({ "ty": "tm", "s": start, "e": fixed(end), "o": fixed(offset), "m": 1 });
        let line = line(&[[0.0, 50.0], [100.0, 50.0]], false);
        one_layer(&[line, trim, stroke(RED, 10.0)])
    };
    let points = [(10, 50), (50, 50), (90, 50)];
    assert_eq!(
        pixels(&trimmed(fixed(30), 70.0, 0.0), 0, points),
        [NONE, R, NONE]
    );
    assert_eq!(
        pixels(&trimmed(fixed(30), 70.0, 180.0), 0, points),
        [R, NONE, R]
    );
    assert_eq!(
        pixels(&trimmed(fixed(30), 70.0, -180.0), 0, points),
        [R, NONE, R]
    );
    assert_eq!(pixels(&trimmed(fixed(30), 30.0, 0.0), 0, points), [NONE; 3]);
    let growing = trimmed(moving((0, json!([100])), (40, json!([0]))), 100.0, 0.0);
    assert_eq!(pixels(&growing, 0, points), [NONE; 3]);
    assert_eq!(pixels(&growing, 24, points), [NONE, R, R]);
    assert_eq!(pixels(&growing, 40, points), [R; 3]);
}

#[test]
fn a_trim_goes_along_one_line_after_the_other_or_along_each() {
    let trimmed = |kind: i32| {
        let trim = json!({ "ty": "tm", "s": fixed(0), "e": fixed(50), "m": kind });
        let line = |y: f32| line(&[[0.0, y], [100.0, y]], false);
        let animation = one_layer(&[line(20.0), line(80.0), trim, stroke(RED, 10.0)]);
        pixels(&animation, 0, [(25, 20), (75, 20), (25, 80), (75, 80)])
    };
    assert_eq!(trimmed(1), [R, NONE, R, NONE]);
    assert_eq!(trimmed(2), [R, R, NONE, NONE]);
}

#[test]
fn a_line_has_dashes_of_its_own_length_or_of_two() {
    let dashed = |dashes: Value| {
        let stroke = with(stroke(RED, 10.0), "/d", dashes);
        let line = line(&[[0.0, 50.0], [100.0, 50.0]], false);
        let animation = one_layer(&[line, stroke]);
        [5, 15, 25, 35].map(|x| pixels(&animation, 0, [(x, 50)]) == [R])
    };
    let part = |name: &str, length: f32| json!({ "n": name, "v": fixed(length) });
    assert_eq!(dashed(json!([part("d", 10.0)])), [true, false, true, false]);
    assert_eq!(
        dashed(json!([part("d", 10.0), part("o", 10.0)])),
        [false, true, false, true]
    );
    assert_eq!(
        dashed(json!([part("d", 10.0), part("g", 20.0)])),
        [true, false, false, true]
    );
    assert_eq!(
        dashed(json!([part("d", 0.0001)])),
        [true; 4],
        "too many are none"
    );
}

#[test]
fn what_is_far_larger_than_the_picture_is_left_out() {
    let circle = json!({
        "ty": "el", "p": fixed(vec![50, 50]), "s": fixed(vec![1_000_000, 1_000_000]),
    });
    for paint in [fill(RED), stroke(RED, 1_000_000.0)] {
        let animation = with(
            one_layer(&[circle.clone(), paint]),
            "/layers/0/ks/s",
            fixed(vec![1_000_000, 1_000_000]),
        );
        assert_eq!(pixels(&animation, 0, [(50, 50)]), [NONE]);
    }
}

#[test]
fn the_dashes_of_one_frame_have_an_end() {
    let dashed = with(
        stroke(RED, 2.0),
        "/d",
        json!([{ "n": "d", "v": fixed(0.01) }]),
    );
    let lines = |count: usize| {
        let mut shapes = vec![box_of(ALL, GREEN)];
        let line = line(&[[0.0, 50.0], [90.0, 50.0]], false);
        shapes.extend((0..count).map(|_| group(vec![line.clone(), dashed.clone()])));
        pixels(&one_layer(&shapes), 0, [(50, 50)])
    };
    // The green box in front of them comes last
    assert_eq!(lines(10), [G]);
    assert_ne!(lines(100), [G]);
}

#[test]
fn a_line_is_wider_when_it_is_larger() {
    let place = json!({ "ty": "tr", "s": fixed(vec![200, 200]) });
    let line = line(&[[0.0, 25.0], [50.0, 25.0]], false);
    let animation = one_layer(&[group(vec![line, stroke(RED, 10.0), place])]);
    assert_eq!(
        pixels(&animation, 0, [(50, 41), (50, 58), (50, 38), (50, 61)]),
        [R, R, NONE, NONE]
    );
}

fn gradient(kind: i32, end: [f32; 2], colors: usize, stops: Vec<f32>) -> Value {
    json!({
        "ty": "gf", "t": kind, "o": fixed(100), "s": fixed(vec![0, 0]), "e": fixed(end.to_vec()),
        "g": { "p": colors, "k": fixed(stops) },
    })
}

#[test]
fn a_gradient_goes_from_color_to_color() {
    let stops = vec![0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0];
    let straight = one_layer(&[rectangle(ALL), gradient(1, [100.0, 0.0], 2, stops.clone())]);
    let [start, middle, end] = pixels(&straight, 0, [(0, 9), (50, 99), (99, 50)]);
    assert!(
        near(start, [254, 0, 1, 255]) && near(end, [1, 0, 254, 255]),
        "{start:?}, {end:?}"
    );
    assert!(near(middle, [127, 0, 128, 255]), "{middle:?}");
    let round = one_layer(&[rectangle(ALL), gradient(2, [50.0, 0.0], 2, stops)]);
    let [center, side, below, out] = pixels(&round, 0, [(0, 0), (25, 0), (0, 25), (90, 90)]);
    assert!(
        near(center, [251, 0, 4, 255]) && out == B,
        "{center:?}, {out:?}"
    );
    assert!(
        side == below && near(side, [125, 0, 130, 255]),
        "{side:?}, {below:?}"
    );
}

#[test]
fn a_gradient_has_steps_of_opacity_of_its_own() {
    // From nothing to all of it at the middle, in one color
    let stops = vec![
        0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0,
    ];
    let fading = one_layer(&[rectangle(ALL), gradient(1, [100.0, 0.0], 2, stops)]);
    let [start, quarter, middle, end] = pixels(&fading, 0, [(0, 9), (25, 9), (52, 9), (99, 9)]);
    assert!(
        near(start, [255, 0, 0, 2]) && near(quarter, [255, 0, 0, 130]),
        "{start:?}, {quarter:?}"
    );
    assert_eq!([middle, end], [R, R]);
}
