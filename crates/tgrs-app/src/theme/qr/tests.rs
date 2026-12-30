use std::path::Path;

use super::*;
use crate::theme::{Theme, parse};

fn read(theme: &str) -> (Theme, Vec<String>) {
    parse(&theme.parse().unwrap(), Path::new(""), Path::new(""))
}

#[test]
fn the_code_to_sign_in_is_as_large_as_telegram_desktops() {
    let (theme, warnings) = read("base = \"tdesktop\"");
    assert_eq!(warnings, [] as [&str; 0]);
    let Plate {
        picture,
        padding,
        radius,
        mark,
    } = theme.qr.plate(41);
    // Measured in its window: a plate of 188 pixels
    assert_eq!((picture, padding, radius), (164.0, 12.0, 8.0));
    assert!((mark.unwrap() - 44.0).abs() < 0.01);
    let style = theme.qr.style(&theme.tokens);
    assert_eq!((style.marked, style.quiet_zone), (true, false));
    assert_eq!(style.color, 0x0000_00ff);
}

#[test]
fn without_a_margin_the_empty_modules_are_in_the_picture() {
    let (theme, _) = read("");
    let plate = theme.qr.plate(33);
    assert_eq!(
        (plate.picture, plate.padding, plate.mark),
        (220.0, 10.0, None)
    );
    assert_eq!(theme.qr.style(&theme.tokens), Style::default());
    let marked = QrCodes {
        mark: true,
        ..theme.qr
    };
    let mark = marked.plate(33).mark.unwrap();
    // Of the 33 modules, not of the 41 with the empty ones
    assert!((mark - 220.0 * 33.0 / 41.0 * MARK).abs() < 0.01);
}

#[test]
fn a_wrong_entry_keeps_the_bases() {
    let (theme, warnings) =
        read("base = \"tdesktop\"\n[qr]\nmargin = -1\nsize = \"big\"\nlogo = 1");
    assert_eq!(theme.qr.margin, Some(12.0));
    assert_eq!(theme.qr.size, 180.0);
    assert_eq!(warnings.len(), 3);
}
