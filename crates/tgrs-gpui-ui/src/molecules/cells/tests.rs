use super::aside;

#[test]
fn a_shaken_cell_goes_from_side_to_side_and_back() {
    let at = |sixths: f32| aside(sixths / 6.0);
    assert_eq!([at(0.0), at(6.0)], [0.0, 0.0]);
    for (sixths, place) in [(1.0, 4.0), (2.0, -4.0), (1.5, 0.0), (5.5, 2.0)] {
        assert!(
            (at(sixths) - place).abs() < 1e-4,
            "{sixths}: {}",
            at(sixths)
        );
    }
    // An animation can go too far
    assert_eq!([aside(-0.1), aside(1.1)], [0.0, 0.0]);
}
