use super::{CellKey, Typed};

fn code(code: &str, at: usize) -> Typed {
    Typed::Code(code.to_owned(), at)
}

#[test]
fn digits_go_into_the_cells() {
    assert_eq!(CellKey::Text("1").typed("", 0, 5), code("1", 1));
    assert_eq!(CellKey::Text("5").typed("1234", 4, 5), code("12345", 4));
    // Where one is already, the other takes its place
    assert_eq!(CellKey::Text("9").typed("12345", 1, 5), code("19345", 2));
    assert_eq!(CellKey::Text("x").typed("12", 2, 5), Typed::Refused);
}

#[test]
fn digits_go_out_of_the_cells() {
    assert_eq!(CellKey::Backspace.typed("12", 2, 5), code("1", 1));
    assert_eq!(CellKey::Backspace.typed("12345", 4, 5), code("1234", 4));
    assert_eq!(CellKey::Delete.typed("123", 0, 5), code("23", 0));
    assert_eq!(CellKey::Backspace.typed("", 0, 5), code("", 0));
    assert_eq!(CellKey::Delete.typed("", 0, 5), code("", 0));
}

#[test]
fn keys_go_from_cell_to_cell() {
    // Not to those after the next one to fill
    for (key, at, to) in [
        (CellKey::Next, 1, 2),
        (CellKey::Next, 2, 0),
        (CellKey::Text(" "), 0, 1),
        (CellKey::Before, 1, 0),
        (CellKey::Before, 0, 2),
        (CellKey::Last, 0, 2),
        (CellKey::First, 2, 0),
    ] {
        assert_eq!(key.typed("12", at, 5), Typed::Goes(to), "{key:?} at {at}");
    }
    assert_eq!(CellKey::Last.typed("12345", 0, 5), Typed::Goes(4));
}

#[test]
fn a_cell_that_cannot_be_active_is_the_last_that_can() {
    assert_eq!(CellKey::Text("3").typed("12", 4, 5), code("123", 3));
}
