use super::*;

#[test]
fn a_picture_is_as_near_to_the_edges_as_its_shape_lets_it() {
    let place = [px(200.0), px(100.0)];
    assert_eq!(inset(place, (400, 200)), px(0.0));
    assert_eq!(inset(place, (400, 100)), px(25.0));
    assert_eq!(inset(place, (100, 100)), px(50.0));
    // Nothing is divided by them
    assert!(inset(place, (0, 0)).as_f32().is_finite());
}
