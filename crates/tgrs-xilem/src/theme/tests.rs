use tgrs_app::theme::{FILE_NAME, load};
use tgrs_xilem_ui::icons::{Drawing, colored};

use super::*;

#[test]
fn another_theme_is_another_look() {
    let shared = Shared::default();
    let mut fonts = Fonts::load(&shared.fonts.family, &shared.fonts.fallback);
    let night = theme(&shared, &mut fonts);
    assert_eq!(night.faces.sender, Face::new(None, 12.5, true));
    assert_eq!(night.typography.body, 14.0);
    assert_ne!(night.palette.peer(1), night.palette.peer(2));

    let text = "[colors]\n\"surface.bg\" = \"#010203\"\n[sizes]\n\"space.md\" = 30\n[fonts]\nsize = 21\n[fonts.sender]\nsize = 9\nbold = false\n[motion]\nspinner = \"breathing\"";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    std::fs::write(&path, text).unwrap();
    let (shared, warnings) = load(&path, dir.path()).unwrap().unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let own = theme(&shared, &mut fonts);
    assert_ne!(own.palette.bg, night.palette.bg);
    assert_eq!(own.spacing.md, 30.0);
    assert_eq!(own.typography.body, 21.0);
    assert_eq!(own.faces.message.size, 21.0);
    assert_eq!(own.faces.sender, Face::new(None, 9.0, false));
    assert!(own.motion.breathing_spinner && !night.motion.breathing_spinner);
}

#[test]
fn a_theme_has_icons_of_its_own() {
    let shape = |icon: Icon| colored(icon.path(), Color::WHITE);
    look(&Shared::default());
    for icon in Icon::ALL {
        assert_ne!(*shape(*icon), Drawing::default(), "{icon:?}");
    }
    assert_ne!(shape(Icon::Pin), shape(Icon::PinFilled));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    std::fs::write(&path, "[icons]\npin = 'pin_filled'").unwrap();
    look(&load(&path, dir.path()).unwrap().unwrap().0);
    assert_eq!(shape(Icon::Pin), shape(Icon::PinFilled));
}
