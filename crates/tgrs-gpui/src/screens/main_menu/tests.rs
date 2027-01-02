use super::slowing;

#[test]
fn the_menu_slows_down_until_it_is_there() {
    let places: Vec<_> = (0..=10).map(|time| slowing(time as f32 / 10.0)).collect();
    assert_eq!((places[0], places[10]), (0.0, 1.0));
    let steps: Vec<_> = places.windows(2).map(|two| two[1] - two[0]).collect();
    assert!(steps.windows(2).all(|two| two[1] < two[0] && two[1] > 0.0));
}
