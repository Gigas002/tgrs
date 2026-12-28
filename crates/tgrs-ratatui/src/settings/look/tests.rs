use ratatui::style::Color;

use super::*;
use crate::settings::HighlightGroup;

fn read(toml: &str) -> (Look, Vec<String>) {
    let table = toml::from_str(toml).unwrap();
    let (file, mut warnings) = crate::config::theme::parse(&table);
    let nowhere = std::path::Path::new("");
    let (shared, skipped) = shared::parse(&table, nowhere, nowhere);
    warnings.extend(skipped);
    (Look::resolve(&file, &shared, &mut warnings), warnings)
}

#[test]
fn the_bars_are_what_they_were_without_a_theme() {
    let (look, _) = read("");
    let title = vec![BarItem::Program, BarItem::Account];
    assert_eq!(look.title_items, [title, vec![]]);
    assert_eq!(look.status_items, [vec![BarItem::Hints], vec![]]);
}

#[test]
fn a_bar_lists_items_and_buttons_with_a_text() {
    let (look, warnings) = read(
        "[buttons.old]\ntext = 'Old'\naction = 'toggle_archive'\n\
         [ui.title_bar]\nleft = []\nright = ['unread', 'old']\n\
         [ui.status_bar]\nright = ['search', 'clock', 'chat']",
    );
    assert_eq!(warnings.len(), 2, "{warnings:#?}");
    assert!(
        warnings[0].contains("\"search\" has no text"),
        "{warnings:?}"
    );
    assert!(warnings[1].contains("\"clock\" is unknown"), "{warnings:?}");
    let [left, right] = look.title_items;
    assert_eq!(left, []);
    assert_eq!(right[0], BarItem::Unread);
    assert!(matches!(&right[1], BarItem::Button(b) if b.text.as_deref() == Some("Old")));
    assert_eq!(
        look.status_items,
        [vec![BarItem::Hints], vec![BarItem::Chat]]
    );
}

#[test]
fn the_example_lists_every_item() {
    let example = include_str!("../../../../../examples/theme.toml");
    let (_, terminal) = example.split_once("## The terminal").unwrap();
    let (_, items) = terminal.split_once("# Items: ").unwrap();
    let (items, _) = items.split_once('.').unwrap();
    let items = items.replace("\n#", "");
    let names: Vec<_> = items.split(", ").map(str::trim).collect();
    assert_eq!(names.len(), 6);
    for name in names {
        assert!(BarItem::from_name(name).is_some(), "{name}");
    }
}

#[test]
fn the_palette_names_colors_for_the_terminal_too() {
    let (look, warnings) = read(
        "[palette]\nmauve = '#cba6f7'\nblue = '#89b4fa80'\n[highlight.Normal]\n\
         foreground = 'mauve'\nbackground = 'blue'\n[highlight.Error]\nforeground = 'red'",
    );
    assert_eq!(warnings, [""; 0]);
    let normal = look.theme.style(HighlightGroup::Normal);
    assert_eq!(normal.fg, Some(Color::Rgb(0xcb, 0xa6, 0xf7)));
    // The theme's blue, not the terminal's
    assert_eq!(normal.bg, Some(Color::Rgb(0x89, 0xb4, 0xfa)));
    let error = look.theme.style(HighlightGroup::Error);
    assert_eq!(error.fg, Some(Color::Red));

    // What is wrong in the palette is told once
    let (_, warnings) = read("[palette]\nmauve = 'purple'");
    assert_eq!(warnings.len(), 1, "{warnings:?}");
}
