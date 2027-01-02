use super::*;

#[test]
fn a_ring_goes_on_when_the_window_is_drawn_again() {
    // Rune would begin anew with another picture
    assert_eq!(ring(20.0, 2.0), ring(20.0, 2.0));
    assert_ne!(ring(20.0, 2.0), ring(53.0, 3.0));
}

#[test]
fn a_breathing_ring_ends_as_it_began() {
    let svg = ring_svg(100.0, 0.0);
    let round = 100.0 * PI;
    let arc = |part: f64| format!("{:.3} {:.3}", round * part, round * (1.0 - part));
    let (least, most) = (arc(ARCS[0]), arc(ARCS[1]));
    let arcs = [&least, &least, &most, &most, &least].map(String::as_str);
    assert!(
        svg.contains(&format!("values='{}'", arcs.join(";"))),
        "{svg}"
    );
    // The end is as far ahead as the next breath begins, so nothing jumps
    let ahead = format!("0;0;0;0;-{:.3}'", round * 0.6875);
    assert!(svg.contains(&ahead), "{svg}");
    assert!(
        svg.contains("values='0 50 50;247.5 50 50;135 50 50;"),
        "{svg}"
    );
    assert!(
        svg.contains(";112.5 50 50'"),
        "and the last one the first: {svg}"
    );
}

#[test]
fn a_ring_is_as_long_as_there_is_something_of_what_it_shows() {
    assert_eq!(length(0.5), TAU * 361.0 / 720.0);
    assert_eq!((length(1.0), length(7.0)), (TAU, TAU));
    assert!(length(0.0) > 0.0);
}

#[test]
fn rune_takes_the_ring() {
    let svg = format!("<svg viewBox='0 0 53 53'>{}</svg>", ring_svg(53.0, 3.0));
    assert!(OwnedIcon::from_restricted_svg("ring", &svg).is_ok());
}
