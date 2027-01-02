use std::path::Path;

use super::*;
use crate::theme::{Theme, parse};

fn read(theme: &str) -> (Theme, Vec<String>) {
    parse(&theme.parse().unwrap(), Path::new(""), Path::new(""))
}

#[test]
fn a_theme_says_what_moves() {
    assert_eq!(read("").0.motion, Motion::default());
    let file = "[motion]\npages = 'slide'\nspinner = 'breathing'\nnotices = 'fade'\n\
                chat = 'slide'\npress = 'ripple'";
    let (theme, warnings) = read(file);
    assert_eq!(warnings, [] as [&str; 0]);
    let moves = Motion {
        pages: Pages::Slide,
        spinner: Spinner::Breathing,
        notices: Notices::Fade,
        chat: Chat::Slide,
        press: Press::Ripple,
    };
    assert_eq!(theme.motion, moves);
}

#[test]
fn a_wrong_entry_keeps_the_bases() {
    let file = "base = \"tdesktop\"\n[motion]\nspinner = \"round\"\nspeed = 2";
    let (theme, warnings) = read(file);
    assert_eq!(theme.motion.spinner, Spinner::Breathing);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
}
