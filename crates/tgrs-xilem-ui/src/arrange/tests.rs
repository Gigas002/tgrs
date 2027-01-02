use super::*;

const PILLS: [Size; 3] = [
    Size::new(30.0, 20.0),
    Size::new(40.0, 20.0),
    Size::new(25.0, 12.0),
];

#[test]
fn what_has_no_room_beside_the_others_is_in_the_next_row() {
    let at = |places: [(f64, f64); 3]| places.map(Point::from).to_vec();
    let whole = in_rows(&PILLS, false, 5.0, f64::INFINITY);
    let one = at([(0.0, 0.0), (35.0, 0.0), (80.0, 0.0)]);
    assert_eq!(whole, (one, Size::new(105.0, 20.0)));
    let narrow = in_rows(&PILLS, false, 5.0, 80.0);
    let two = at([(0.0, 0.0), (35.0, 0.0), (0.0, 25.0)]);
    assert_eq!(narrow, (two, Size::new(75.0, 37.0)));
}

#[test]
fn the_time_is_at_the_end_of_the_last_row() {
    let place = |width| in_rows(&PILLS, true, 5.0, width).0[2];
    assert_eq!(place(120.0), Point::new(95.0, 8.0));
    assert_eq!(place(80.0), Point::new(55.0, 25.0));
    // Nothing is before it here
    let alone = in_rows(&PILLS[2..], true, 5.0, 80.0);
    assert_eq!(alone, (vec![Point::new(55.0, 0.0)], Size::new(25.0, 12.0)));
}
