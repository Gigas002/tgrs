use std::path::Path;

use super::*;
use crate::theme::{Theme, parse};

fn read(theme: &str) -> (Theme, Vec<String>) {
    parse(&theme.parse().unwrap(), Path::new(""), Path::new(""))
}

#[test]
fn a_compact_chat_has_smaller_gaps() {
    let (theme, warnings) = read(
        "[chat]\ncompact = true\navatars = false\nmedia_max_width = 200\n\
         bubble_tails = false\ngroup_window_secs = 120",
    );
    assert_eq!(warnings, [""; 0]);
    assert_eq!(theme.tokens.size("space.md"), 8.0);
    assert!(!theme.chat.avatars);
    assert_eq!(theme.chat.media_max_width, 200.0);
    assert!(!theme.chat.bubble_tails);
    assert_eq!(theme.chat.group_window_secs, 120);
}

#[test]
fn a_theme_says_what_a_bubble_is_like() {
    let (theme, warnings) = read("[chat]\ntime = 'inline'\nfit_text = true\ntail_shape = 'curve'");
    assert_eq!(warnings, [""; 0]);
    assert_eq!((theme.chat.time, theme.chat.fit_text), (Time::Inline, true));
    assert_eq!(theme.chat.tail_shape, TailShape::Curve);
}

#[test]
fn a_theme_says_how_links_and_quotes_are_drawn() {
    let (theme, warnings) = read("[chat]\nlinks = 'plain'\nlink_row = false\nquotes = 'colored'");
    assert_eq!(warnings, [""; 0]);
    let Chat {
        links,
        link_row,
        quotes,
        ..
    } = theme.chat;
    let read = (links, link_row, quotes);
    assert_eq!(read, (Links::Plain, false, Quotes::Colored));
}

#[test]
fn people_have_the_colors_a_theme_lists() {
    let numbers = |file: &str| {
        let (theme, warnings) = read(file);
        (theme.chat.peer_colors.numbers().to_vec(), warnings.len())
    };
    let usual: Vec<u8> = (1..=8).collect();
    assert_eq!(numbers(""), (usual.clone(), 0));
    assert_eq!(numbers("[chat]\npeer_colors = [3, 1]"), (vec![3, 1], 0));
    for wrong in [
        "[]",
        "[0]",
        "[9]",
        "['1']",
        "[1, 1, 1, 1, 1, 1, 1, 1, 1]",
        "3",
    ] {
        let file = format!("[chat]\npeer_colors = {wrong}");
        assert_eq!(numbers(&file), (usual.clone(), 1), "{wrong}");
    }
}

#[test]
fn a_theme_says_how_days_and_names_are_written() {
    let (theme, warnings) =
        read("[chat]\ndates = 'long'\ninitials = 'first_and_last'\nsender_names = 'groups'");
    assert_eq!(warnings, [""; 0]);
    assert_eq!(theme.chat.sender_names, SenderNames::Groups);
    let written = (theme.chat.dates, theme.chat.initials);
    assert_eq!(written, (Dates::Long, Initials::FirstAndLast));
}
