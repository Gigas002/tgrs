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
fn a_theme_says_how_links_quotes_and_spoilers_are_drawn() {
    let (theme, warnings) = read(
        "[chat]\nlinks = 'plain'\nlink_row = false\nquotes = 'colored'\nspoilers = 'dust'\n\
         reactions = 'pills'\npinned = 'parts'\nmedia = 'edges'\namounts = 'long'\n\
         files = 'circle'\nbare = 'floating'\nbot_buttons = 'wide'\ncorner_buttons = 'icons'\n\
         selection = 'bubbles'\nselection_bar = 'filled'\nalbums = 'mosaic'\n\
         loading = 'ring'\npicture_time = 'pointed'\npreviews = 'blurred'\nbeside = ['share', 'reply', 'react']",
    );
    assert_eq!(warnings, [""; 0]);
    let chat = theme.chat;
    assert_eq!(chat.reactions, Reactions::Pills);
    assert_eq!(chat.pinned, PinnedStrip::Parts);
    assert_eq!((chat.media, chat.bare), (MediaPlace::Edges, Bare::Floating));
    assert_eq!((chat.albums, chat.loading), (Albums::Mosaic, Loading::Ring));
    assert_eq!(chat.previews, Previews::Blurred);
    assert_eq!(chat.picture_time, PictureTime::Pointed);
    assert_eq!(chat.bot_buttons, BotButtons::Wide);
    assert_eq!(chat.corner_buttons, CornerButtons::Icons);
    let Beside {
        share,
        reply,
        react,
    } = chat.beside;
    assert!(share && reply && react);
    assert_eq!(chat.selection, Selection::Bubbles);
    assert_eq!(chat.selection_bar, SelectionBar::Filled);
    assert_eq!((chat.amounts, chat.files), (Amounts::Long, Files::Circle));
    assert_eq!((chat.links, chat.link_row), (Links::Plain, false));
    assert_eq!(
        (chat.quotes, chat.spoilers),
        (Quotes::Colored, Spoilers::Dust)
    );
}

#[test]
fn buttons_beside_a_message_that_are_unknown_are_told() {
    for wrong in ["'share'", "['share', 'like']", "[1]"] {
        let (theme, warnings) = read(&format!("[chat]\nbeside = {wrong}"));
        assert_eq!(theme.chat.beside, Beside::default(), "{wrong}");
        assert_eq!(warnings.len(), 1, "{wrong}");
    }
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
    let (theme, warnings) = read(
        "[chat]\ndates = 'long'\ninitials = 'first_and_last'\nsender_names = 'groups'\n\
         statuses = 'small'",
    );
    assert_eq!(warnings, [""; 0]);
    assert_eq!(theme.chat.statuses, Statuses::Small);
    assert_eq!(theme.chat.sender_names, SenderNames::Groups);
    let written = (theme.chat.dates, theme.chat.initials);
    assert_eq!(written, (Dates::Long, Initials::FirstAndLast));
}
