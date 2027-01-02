use std::path::Path;

use super::*;
use crate::theme::parse;

#[test]
fn a_theme_says_what_is_in_the_menus() {
    let read = |file: &str| parse(&file.parse().unwrap(), Path::new(""), Path::new(""));
    assert_eq!(read("").0.menus, Menus::default());
    let (theme, warnings) =
        read("[menus]\nmain = 'drawer'\nmute = 'together'\nreactions = 'strip'\nfitting = true");
    assert_eq!(warnings, [""; 0]);
    let menus = Menus {
        main: Main::Drawer,
        mute: Mute::Together,
        reactions: Reactions::Strip,
        fitting: true,
        ..Menus::default()
    };
    assert_eq!(theme.menus, menus);
    let (theme, warnings) = read("[menus]\nmute = \"loud\"\nunmute = 1");
    assert_eq!(theme.menus, Menus::default());
    assert_eq!(warnings.len(), 2, "{warnings:?}");
}

#[test]
fn a_theme_lists_the_entries_of_a_menu() {
    let read = |file: &str| parse(&file.parse().unwrap(), Path::new(""), Path::new(""));
    let (theme, warnings) =
        read("[menus]\nmessage = ['pin', 'line', 'fly', 'reply']\nopen_chat = []\nchat = 'mute'");
    let list = [Some(MessageItem::Pin), None, Some(MessageItem::Reply)];
    assert_eq!(theme.menus.message, list);
    assert_eq!(theme.menus.open_chat, []);
    assert_eq!(theme.menus.chat, Menus::default().chat);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(
        warnings.iter().any(|w| w.contains("\"fly\" is unknown")),
        "{warnings:?}"
    );
}

#[test]
fn every_entry_has_a_name_of_its_own() {
    let mut names: Vec<_> = MessageItem::ALL.iter().map(|item| item.name()).collect();
    let all = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), all);
    assert!(!names.contains(&"line"));
}
