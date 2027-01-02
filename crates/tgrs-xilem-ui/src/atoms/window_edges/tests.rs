use super::*;

#[test]
fn a_window_is_sized_by_its_edges_and_corners() {
    use ResizeDirection as To;

    let (across, down) = (Size::new(800.0, WIDE), Size::new(WIDE, 600.0));
    for (edge, size, at, expected) in [
        (Edge::Top, across, (3.0, 1.0), To::NorthWest),
        (Edge::Top, across, (400.0, 1.0), To::North),
        (Edge::Top, across, (795.0, 1.0), To::NorthEast),
        (Edge::Bottom, across, (3.0, 1.0), To::SouthWest),
        (Edge::Bottom, across, (400.0, 1.0), To::South),
        (Edge::Bottom, across, (795.0, 1.0), To::SouthEast),
        (Edge::Left, down, (1.0, 3.0), To::NorthWest),
        (Edge::Left, down, (1.0, 300.0), To::West),
        (Edge::Left, down, (1.0, 595.0), To::SouthWest),
        (Edge::Right, down, (1.0, 3.0), To::NorthEast),
        (Edge::Right, down, (1.0, 300.0), To::East),
        (Edge::Right, down, (1.0, 595.0), To::SouthEast),
    ] {
        assert_eq!(edge.sizes(at.into(), size), expected, "{edge:?} at {at:?}");
    }
}
