use std::f32::consts::PI;

use super::*;

/// How much is in there.
fn area(outline: &[At]) -> f32 {
    let ends = outline.iter().cycle().skip(1);
    let twice = outline
        .iter()
        .zip(ends)
        .map(|(from, to)| from[0] * to[1] - to[0] * from[1]);
    twice.sum::<f32>() / 2.0
}

fn is_about(is: f32, should: f32) {
    assert!((is - should).abs() < 0.01 * should, "{is} {should}");
}

#[test]
fn a_button_has_the_corners_it_says() {
    let sharp = rounded([30.0, 20.0], [0.0; 4]);
    assert_eq!(sharp, [[0.0, 0.0], [30.0, 0.0], [30.0, 20.0], [0.0, 20.0]]);
    let corner = (1.0 - PI / 4.0) * 64.0;
    is_about(area(&rounded([30.0, 20.0], [8.0; 4])), 600.0 - 4.0 * corner);
    let one = rounded([30.0, 20.0], [0.0, 8.0, 0.0, 0.0]);
    is_about(area(&one), 600.0 - corner);
    assert!(!one.contains(&[30.0, 0.0]), "the second is at the right");
    // As round as it can be
    is_about(area(&rounded([20.0; 2], [99.0; 4])), 100.0 * PI);
}

#[test]
fn of_a_circle_only_what_is_in_the_button_is_left() {
    let button = rounded([30.0, 20.0], [0.0; 4]);
    let within = cut(circle([15.0, 10.0], 5.0), &button);
    is_about(area(&within), 25.0 * PI);
    let quarter = cut(circle([0.0, 0.0], 10.0), &button);
    is_about(area(&quarter), 25.0 * PI);
    let whole = cut(circle([15.0, 10.0], 99.0), &button);
    is_about(area(&whole), 600.0);
    let round = rounded([30.0, 20.0], [10.0; 4]);
    let whole = cut(circle([15.0, 10.0], 99.0), &round);
    is_about(area(&whole), area(&round));
    assert_eq!(cut(circle([90.0, 90.0], 5.0), &button), [[0.0; 2]; 0]);
    assert_eq!(cut(Vec::new(), &button), [[0.0; 2]; 0]);
}
