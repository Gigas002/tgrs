use rune::Key;
use tgrs_app::session::auth::cells::CellKey;

use super::cell_key;

#[test]
fn keys_mean_something_in_cells() {
    for (key, means) in [
        (Key::Text("1".to_owned()), Some(CellKey::Text("1"))),
        (Key::Right, Some(CellKey::Next)),
        (Key::Up, Some(CellKey::Before)),
        (Key::Home, Some(CellKey::First)),
        (Key::PageDown, Some(CellKey::Last)),
        (Key::Delete, Some(CellKey::Delete)),
        (Key::Backspace, Some(CellKey::Backspace)),
        (Key::Enter, None),
    ] {
        assert_eq!(cell_key(&key), means, "{key:?}");
    }
}
