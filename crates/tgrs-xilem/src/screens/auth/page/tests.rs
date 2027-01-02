use super::top;

#[test]
fn a_step_is_in_the_middle_and_under_the_cover() {
    assert_eq!((top(800.0, false), top(800.0, true)), (197.0, 223.0));
    // The higher the window, the less further down
    assert_eq!(top(1000.0, true), top(1000.0, false));
    // Low windows keep some space over it
    assert_eq!(top(500.0, false), 76.0);
    assert_eq!(top(500.0, true), 106.0);
}
