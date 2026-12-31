use std::path::Path;

use super::*;
use crate::theme::parse;

#[test]
fn a_theme_says_what_is_in_the_menus() {
    let read = |file: &str| parse(&file.parse().unwrap(), Path::new(""), Path::new(""));
    assert_eq!(read("").0.menus, Menus::default());
    let (theme, warnings) =
        read("[menus]\nmain = 'drawer'\nmute = 'together'\nreactions = 'strip'");
    assert_eq!(warnings, [""; 0]);
    let menus = Menus {
        main: Main::Drawer,
        mute: Mute::Together,
        reactions: Reactions::Strip,
    };
    assert_eq!(theme.menus, menus);
    let (theme, warnings) = read("[menus]\nmute = \"loud\"\nunmute = 1");
    assert_eq!(theme.menus, Menus::default());
    assert_eq!(warnings.len(), 2, "{warnings:?}");
}
