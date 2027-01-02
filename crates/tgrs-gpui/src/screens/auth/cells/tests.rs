use super::*;

#[test]
fn keys_mean_something_in_cells() {
    let key = |keys: &'static str, typed: Option<&str>| Keystroke {
        key_char: typed.map(str::to_owned),
        ..Keystroke::parse(keys).unwrap()
    };
    for (key, means) in [
        (key("1", Some("1")), Some(CellKey::Text("1"))),
        (key("space", Some(" ")), Some(CellKey::Text(" "))),
        (key("right", None), Some(CellKey::Next)),
        (key("up", None), Some(CellKey::Before)),
        (key("home", None), Some(CellKey::First)),
        (key("pagedown", None), Some(CellKey::Last)),
        (key("delete", None), Some(CellKey::Delete)),
        (key("backspace", None), Some(CellKey::Backspace)),
        (key("shift", None), None),
        (key("tab", Some("\t")), None),
        (key("ctrl-a", Some("a")), None),
    ] {
        assert_eq!(cell_key(&key), means, "{key:?}");
    }
}
