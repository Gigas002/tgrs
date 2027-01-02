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
    assert_eq!(
        (theirs.phone, theirs.countries, theirs.code),
        (Phone::Split, Countries::Box, Code::Cells)
    );
    assert!(theirs.cover && theirs.wide_buttons && theirs.numbered_steps && theirs.start_at_once);
    assert!(theirs.settings && !own.settings);
    let (mixed, _) = read("base = 'tdesktop'\n[sign_in]\nlayout = 'card'\nnumbered_steps = false");
    assert_eq!(mixed.width(), 420.0);
    assert!(mixed.wide_buttons && !mixed.numbered_steps);
}

#[test]
fn a_logo_is_a_file_beside_the_theme() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("mine.SVG"), "<svg/>").unwrap();
    std::fs::write(dir.path().join("not.png"), "text").unwrap();
    let logo = |name: &str| {
        let file = format!("[sign_in]\nlogo = '{name}'").parse().unwrap();
        let (theme, warnings) = parse(&file, dir.path(), Path::new(""));
        (theme.logo, warnings)
    };
    assert_eq!(
        logo("mine.SVG"),
        (Some(dir.path().join("mine.SVG")), vec![])
    );
    for wrong in ["gone.svg", "not.png", "."] {
        let (found, warnings) = logo(wrong);
        assert_eq!(found, None);
        assert!(warnings[0].starts_with("[sign_in] logo"), "{warnings:?}");
    }
}

#[test]
fn a_wrong_entry_keeps_the_bases() {
    let (sign_in, warnings) = read(
        "base = 'tdesktop'\n[sign_in]\nlayout = 'tab'\nwidth = 5\nwide_buttons = 1\nphone = 2\ncountries = 'map'\ncode = 5\nx = 2",
    );
    assert_eq!(sign_in, read("base = 'tdesktop'").0);
    assert_eq!(warnings.len(), 7);
}
