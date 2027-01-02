use std::path::Path;

use super::*;
use crate::theme::{Theme, parse};

fn read(theme: &str) -> (Theme, Vec<String>) {
    parse(&theme.parse().unwrap(), Path::new(""), Path::new(""))
}

#[test]
fn a_theme_says_whose_frame_the_window_has() {
    let frame = |file: &str| read(file).0.window.frame;
    assert_eq!(frame(""), Frame::System);
    assert_eq!(frame("[window]\nframe = 'own'"), Frame::Own);
    assert_eq!(frame("base = 'tdesktop'"), Frame::Own);
    assert_eq!(
        frame("base = 'tdesktop'\n[window]\nframe = 'system'"),
        Frame::System
    );
}

#[test]
fn a_wrong_entry_keeps_the_bases() {
    let (theme, warnings) = read("base = 'tdesktop'\n[window]\nframe = 'none'\nwidth = 2");
    assert_eq!(theme.window.frame, Frame::Own);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
}
