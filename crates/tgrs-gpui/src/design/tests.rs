use tgrs_app::theme::{FILE_NAME, load};

use super::*;

#[test]
fn another_theme_replaces_the_tokens_and_the_text_size() {
    let night = Theme::default();
    install_tokens(&night);
    let before = NightPalette::bg();
    assert_ne!(NightPalette::peer(1), NightPalette::peer(2));
    assert_eq!(rem_size(&night), px(16.0));

    let text =
        "[colors]\n\"surface.bg\" = \"#010203\"\n[sizes]\n\"space.md\" = 30\n[fonts]\nsize = 21";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    std::fs::write(&path, text).unwrap();
    let (theme, warnings) = load(&path, dir.path()).unwrap().unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    install_tokens(&theme);
    assert_ne!(NightPalette::bg(), before);
    assert_eq!(Space::md(), px(30.0));
    assert_eq!(rem_size(&theme), px(24.0));
}
