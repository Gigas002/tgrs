use std::io::Write as _;

use flate2::{Compression, write::GzEncoder};
use serde_json::{Value, json};

use super::*;
use crate::samples::{RED, animation, box_of, layer, read, rich};

fn packed(content: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(content).unwrap();
    encoder.finish().unwrap()
}

#[test]
fn a_sticker_is_a_packed_animation() {
    let json = animation(&[layer(&[box_of([0.0, 0.0, 100.0, 100.0], RED)])], &[]);
    let sticker = Animation::from_tgs(&packed(json.to_string().as_bytes())).unwrap();
    assert_eq!(sticker.size(), (100.0, 100.0));
    assert_eq!((sticker.frames(), sticker.frame_rate()), (60, 60.0));
    assert_eq!(sticker.render(0, 1, 1), [255, 0, 0, 255]);
}

#[test]
fn a_file_that_is_no_sticker_is_an_error() {
    assert!(matches!(Animation::from_tgs(b"PNG"), Err(Error::Unpack(_))));
    assert!(matches!(
        Animation::from_tgs(&packed(b"no")),
        Err(Error::Json(_))
    ));
    let whole = packed(rich().to_string().as_bytes());
    let cut = Animation::from_tgs(&whole[..whole.len() / 2]);
    assert!(matches!(cut, Err(Error::Unpack(_))));
    let error = Animation::from_json(b"{}").unwrap_err();
    assert_eq!(error.to_string(), "not an animation: no usable `w`");
}

#[test]
fn a_small_file_does_not_unpack_to_a_huge_one() {
    let bomb = packed(&vec![b' '; 64 * 1024 * 1024]);
    assert!(bomb.len() < 1024 * 1024);
    assert!(matches!(Animation::from_tgs(&bomb), Err(Error::TooLarge)));
}

#[test]
fn there_is_a_picture_of_every_size_and_frame() {
    let sticker = read(&rich());
    assert!(sticker.render(0, 0, 10).is_empty());
    assert_eq!(sticker.render(0, 3, 5).len(), 60);
    assert_eq!(sticker.render(1000, 8, 8), sticker.render(59, 8, 8));
    assert_ne!(sticker.render(0, 8, 8), sticker.render(59, 8, 8));
}

/// Every value of an animation, by its JSON pointer.
fn pointers(value: &Value, at: &str, into: &mut Vec<String>) {
    into.push(at.to_owned());
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                pointers(value, &format!("{at}/{key}"), into);
            }
        }
        Value::Array(list) => {
            for (i, value) in list.iter().enumerate() {
                pointers(value, &format!("{at}/{i}"), into);
            }
        }
        _ => {}
    }
}

#[test]
fn nothing_in_a_file_makes_it_panic() {
    let whole = rich();
    let mut places = Vec::new();
    pointers(&whole, "", &mut places);
    let odd = [
        Value::Null,
        json!(0),
        json!(-1),
        json!(1e300),
        json!(-1e-30),
        json!("inner"),
        json!([]),
        json!({}),
        json!([[], {}, 1]),
    ];
    let draw = |odd: &Value| {
        let mut drawn = 0;
        for place in &places {
            let mut animation = whole.clone();
            *animation.pointer_mut(place).unwrap() = odd.clone();
            if let Ok(sticker) = Animation::from_json(animation.to_string().as_bytes()) {
                for frame in [0, 29, u32::MAX] {
                    assert_eq!(sticker.render(frame, 9, 7).len(), 9 * 7 * 4);
                }
                drawn += 1;
            }
        }
        drawn
    };
    let drawn: usize = std::thread::scope(|scope| {
        let threads = odd.each_ref().map(|odd| scope.spawn(|| draw(odd)));
        threads.map(|thread| thread.join().unwrap()).iter().sum()
    });
    assert!(drawn > places.len() * odd.len() / 2, "{drawn}");
}
