use super::*;

fn at(x: f32, y: f32) -> Point {
    Point::from_xy(x, y)
}

fn square(backwards: bool) -> Outline {
    Outline::rectangle(at(5.0, 5.0), at(10.0, 10.0), 0.0, backwards)
}

fn ends(outline: &Outline) -> Vec<(f32, f32)> {
    outline.curves.iter().map(|c| (c[2].x, c[2].y)).collect()
}

#[test]
fn a_rectangle_runs_down_from_its_upper_right_corner() {
    let outline = square(false);
    assert_eq!(outline.start, at(10.0, 0.0));
    let around = [(10.0, 10.0), (0.0, 10.0), (0.0, 0.0), (10.0, 0.0)];
    assert_eq!(ends(&outline), around);
    let backwards = square(true);
    assert_eq!(backwards.start, outline.start);
    assert_eq!(
        ends(&backwards),
        [(0.0, 0.0), (0.0, 10.0), (10.0, 10.0), (10.0, 0.0)]
    );
}

#[test]
fn round_corners_are_no_larger_than_the_sides() {
    let circle = Outline::rectangle(at(0.0, 0.0), at(20.0, 20.0), 99.0, false);
    let around = std::f32::consts::TAU * 10.0;
    assert!(
        (circle.length() - around).abs() < 0.2,
        "{}",
        circle.length()
    );
    let oval = Outline::ellipse(at(3.0, 4.0), at(20.0, 20.0), false);
    assert!((oval.length() - around).abs() < 0.2, "{}", oval.length());
}

#[test]
fn a_part_of_an_outline_is_cut_out_of_its_curves() {
    let part = square(false).between(0.125, 0.5).unwrap();
    assert_eq!(part.start, at(10.0, 5.0));
    assert_eq!(ends(&part), [(10.0, 10.0), (0.0, 10.0)]);
    let round = Outline::ellipse(at(0.0, 0.0), at(20.0, 20.0), false);
    let half = round.between(0.25, 0.75).unwrap();
    assert!((half.length() - round.length() / 2.0).abs() < 0.1);
    assert!(half.start.distance(at(10.0, 0.0)) < 0.1, "{:?}", half.start);
    assert!(round.between(0.5, 0.5).is_none());
}

#[test]
fn between_two_outlines_are_as_many_curves_as_both_have() {
    let line = Outline {
        start: at(20.0, 0.0),
        curves: vec![[at(20.0, 0.0), at(20.0, 20.0), at(20.0, 20.0)]],
        closed: false,
    };
    let middle = square(false).mix(&line, 0.5);
    assert_eq!(
        (middle.start, ends(&middle)),
        (at(15.0, 0.0), vec![(15.0, 15.0)])
    );
    assert!(middle.closed);
}
