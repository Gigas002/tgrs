use std::sync::Arc;

use gpui::AssetSource;
use tgrs_app::theme::{FILE_NAME, load};
use tgrs_gpui_ui::icons::Icons;

use super::*;

#[test]
fn another_theme_replaces_the_tokens_and_the_text_size() {
    let night = Theme::default();
    let mut fonts = Fonts::load(&night.fonts.family, &night.fonts.fallback);
    install_tokens(&night, &mut fonts);
    assert_eq!(Typeface::sender().size, px(12.5));
    assert_eq!(Form::get(), Form::default());
    assert!(!Motion::get().breathing_spinner);
    let before = NightPalette::bg();
    assert_ne!(NightPalette::peer(1), NightPalette::peer(2));
    assert_eq!(rem_size(&night), px(16.0));

    let text = "[colors]\n\"surface.bg\" = \"#010203\"\n[sizes]\n\"space.md\" = 30\n[fonts]\nsize = 21\n[fonts.sender]\nsize = 9\nbold = false\n[forms]\nfields = \"underlined\"\ntext_size = 16\n[motion]\nspinner = \"breathing\"";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    std::fs::write(&path, text).unwrap();
    let (theme, warnings) = load(&path, dir.path()).unwrap().unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    install_tokens(&theme, &mut fonts);
    assert_ne!(NightPalette::bg(), before);
    assert_eq!(Size::md(), px(30.0));
    assert_eq!(rem_size(&theme), px(24.0));
    assert_eq!(Typeface::sender(), Face::new(None, 9.0, false));
    assert_eq!(Typeface::message().size, px(21.0));
    let form = Form {
        underlined: true,
        text_size: Some(px(16.0)),
    };
    assert_eq!(Form::get(), form);
    assert!(Motion::get().breathing_spinner);
}

#[test]
fn every_icon_can_be_drawn() {
    let renderer = SvgRenderer::new(Arc::new(Icons));
    install_drawings(&Theme::default(), &renderer);
    for icon in Icon::ALL {
        let svg = Icons.load(&format!("{}?0", icon.path())).unwrap();
        assert_eq!(svg.as_deref(), Some(icon.svg().as_bytes()), "{icon:?}");
    }
}
