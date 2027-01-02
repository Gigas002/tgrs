use std::path::PathBuf;

use super::*;
use crate::player::Frame;

struct Nothing;

impl Screen for Nothing {
    fn show(&self, _: Frame) {}
}

#[test]
fn what_is_not_asked_for_any_more_is_stopped() {
    let stage = Stage::new(|| Nothing);
    let [cat, dog] = ["cat", "dog"].map(PathBuf::from);
    let draw = |all: &[&PathBuf]| {
        stage.begin();
        for path in all {
            stage.play(path, (1, 1), Spot::Chat);
        }
    };

    draw(&[&cat, &dog, &cat]);
    assert_eq!(stage.playing(), 2, "the same one twice");
    draw(&[&dog]);
    assert_eq!(stage.playing(), 2, "the cat was in the window until now");
    draw(&[&dog]);
    assert_eq!(stage.playing(), 1);
    draw(&[]);
    draw(&[]);
    assert_eq!(stage.playing(), 0);
}
