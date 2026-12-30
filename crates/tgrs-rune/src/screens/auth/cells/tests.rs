use rune::Key;

use super::{Typed, typed};

fn text(letter: &str) -> Key {
    Key::Text(letter.to_owned())
}

fn code(code: &str, at: usize) -> Typed {
    Typed::Code(code.to_owned(), at)
}

#[test]
fn digits_go_into_the_cells() {
    assert_eq!(typed(&text("1"), "", 0, 5), code("1", 1));
    assert_eq!(typed(&text("5"), "1234", 4, 5), code("12345", 4));
    // Where one is already, the other takes its place
    assert_eq!(typed(&text("9"), "12345", 1, 5), code("19345", 2));
    assert_eq!(typed(&text("x"), "12", 2, 5), Typed::Refused);
    assert_eq!(typed(&Key::Enter, "12", 2, 5), Typed::Other);
}

#[test]
fn digits_go_out_of_the_cells() {
    assert_eq!(typed(&Key::Backspace, "12", 2, 5), code("1", 1));
    assert_eq!(typed(&Key::Backspace, "12345", 4, 5), code("1234", 4));
    assert_eq!(typed(&Key::Delete, "123", 0, 5), code("23", 0));
    assert_eq!(typed(&Key::Backspace, "", 0, 5), code("", 0));
    assert_eq!(typed(&Key::Delete, "", 0, 5), code("", 0));
}

#[test]
fn keys_go_from_cell_to_cell() {
    // Not to those after the next one to fill
    for (key, at, to) in [
        (Key::Right, 1, 2),
        (Key::Right, 2, 0),
        (text(" "), 0, 1),
        (Key::Left, 1, 0),
        (Key::Left, 0, 2),
        (Key::End, 0, 2),
        (Key::Home, 2, 0),
    ] {
        assert_eq!(typed(&key, "12", at, 5), Typed::Goes(to), "{key:?} at {at}");
    }
    assert_eq!(typed(&Key::End, "12345", 0, 5), Typed::Goes(4));
}
