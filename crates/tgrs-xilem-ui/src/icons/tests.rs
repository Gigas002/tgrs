use super::*;

#[test]
fn all_builtin_icons_parse() {
    for icon in ALL_ICONS {
        for tone in ALL_TONES {
            let tree = icon_tree(icon, tone);
            assert!(tree.size().width() > 0.0);
            assert!(tree.size().height() > 0.0);
        }
    }
}
