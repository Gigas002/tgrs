use super::*;

#[test]
fn what_a_field_is_for_makes_room_for_what_is_typed() {
    let (waits, busy) = (true, false);
    assert_eq!(purpose_at(Look::Field, waits), Some((27.0, 1.0)));
    assert_eq!(purpose_at(Look::Field, busy), Some((6.0, 0.8)));
    assert_eq!(purpose_at(Look::Example, waits), Some((27.0, 1.0)));
    assert_eq!(purpose_at(Look::Example, busy), None);
}
