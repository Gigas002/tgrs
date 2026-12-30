use std::path::Path;

use super::*;
use crate::theme::parse;

fn read(theme: &str) -> (SignIn, Vec<String>) {
    let (theme, warnings) = parse(&theme.parse().unwrap(), Path::new(""), Path::new(""));
    (theme.sign_in, warnings)
}

#[test]
fn every_part_can_be_taken_from_either_look() {
    let (own, _) = read("");
    assert_eq!(own, SignIn::default());
    assert_eq!(own.width(), 420.0);
    let (theirs, warnings) = read("base = 'tdesktop'");
    assert_eq!(warnings, [] as [&str; 0]);
    assert_eq!((theirs.layout, theirs.width()), (Layout::Page, 300.0));
    assert!(theirs.wide_buttons && theirs.numbered_steps);
    let (mixed, _) = read("base = 'tdesktop'\n[sign_in]\nlayout = 'card'\nnumbered_steps = false");
    assert_eq!(mixed.width(), 420.0);
    assert!(mixed.wide_buttons && !mixed.numbered_steps);
}

#[test]
fn a_wrong_entry_keeps_the_bases() {
    let (sign_in, warnings) =
        read("base = 'tdesktop'\n[sign_in]\nlayout = 'tab'\nwidth = 5\nwide_buttons = 1\nx = 2");
    assert_eq!(sign_in, read("base = 'tdesktop'").0);
    assert_eq!(warnings.len(), 4);
}
