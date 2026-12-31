use serde_json::json;

use super::*;
use crate::samples::{animation, layer, rich};

fn read(animation: &Value) -> Model {
    model(animation.to_string().as_bytes()).unwrap()
}

#[test]
fn an_animation_needs_a_size_a_speed_frames_and_layers() {
    for key in ["w", "h", "fr", "op", "layers"] {
        let mut animation = rich();
        animation.as_object_mut().unwrap().remove(key);
        let error = model(animation.to_string().as_bytes()).unwrap_err();
        assert!(
            matches!(error, Error::Missing(missing) if missing == key),
            "{error}"
        );
    }
    let mut long = rich();
    (long["op"], long["fr"]) = (json!(1e9), json!(1e9));
    let long = read(&long);
    assert_eq!((long.frames, long.frame_rate), (3_600, 120.0));
}

#[test]
fn a_value_that_makes_no_sense_is_what_it_is_by_default() {
    let mut animation = animation(&[layer(&[])], &[]);
    animation["layers"][0]["ks"] = json!({ "s": { "k": "large" }, "o": 5, "r": { "k": [] } });
    let place = &read(&animation).compositions[0][0].place;
    assert_eq!(place.scale.at(0.0), Point::from_xy(100.0, 100.0));
    assert_eq!((place.opacity(0.0), place.rotation.at(0.0)), (1.0, 0.0));
}

#[test]
fn older_files_have_the_end_of_a_way_in_its_first_key() {
    let property = json!({ "k": [
        { "t": 0, "s": [1], "e": [2], "i": { "x": [1], "y": [1] }, "o": { "x": [0], "y": [0] } },
        { "t": 10, "s": [2], "e": [6], "i": { "x": 1, "y": 1 }, "o": { "x": 0, "y": 0 } },
        { "t": 20 },
    ] });
    let value: Animated<f32> = animated(Some(&property), 0.0);
    assert_eq!(
        [0.0, 5.0, 10.0, 15.0, 20.0, 30.0].map(|f| value.at(f)),
        [1.0, 1.5, 2.0, 4.0, 6.0, 6.0]
    );
}

#[test]
fn keys_out_of_order_take_no_time() {
    let property =
        json!({ "k": [{ "t": 10, "s": [1] }, { "t": 5, "s": [2] }, { "t": 20, "s": [3] }] });
    let value: Animated<f32> = animated(Some(&property), 0.0);
    assert_eq!(
        [0.0, 10.0, 15.0, 20.0].map(|f| value.at(f)),
        [1.0, 2.0, 2.5, 3.0]
    );
}

#[test]
fn a_closed_outline_goes_back_to_its_start() {
    let corners =
        json!({ "v": [[0, 0], [9, 0]], "o": [[1, 1], [2, 2]], "i": [[3, 3], [4, 4]], "c": true });
    let outline = Outline::read(&corners).unwrap();
    let point = Point::from_xy;
    assert_eq!(
        outline.curves,
        [
            [point(1.0, 1.0), point(13.0, 4.0), point(9.0, 0.0)],
            [point(11.0, 2.0), point(3.0, 3.0), point(0.0, 0.0)],
        ]
    );
    let uneven = json!({ "v": [[0, 0], [9, 0]], "o": [[1, 1]], "i": [[3, 3], [4, 4]] });
    assert_eq!(Outline::read(&uneven), None);
}

#[test]
fn a_layer_does_not_move_with_itself() {
    let layers = [(1, 2), (2, 3), (3, 2), (4, 4), (5, 9), (6, 1)]
        .map(|(id, parent)| json!({ "ty": 3, "ind": id, "parent": parent, "ks": {} }));
    let model = read(&animation(&layers, &[]));
    let parents: Vec<_> = model.compositions[0]
        .iter()
        .map(|layer| layer.parent)
        .collect();
    // The first of a ring stands still, and the others follow it
    assert_eq!(parents, [None, None, Some(1), None, None, Some(0)]);
}
