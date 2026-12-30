use super::*;
use crate::theme::{Theme, parse};

fn read(theme: &str, dir: &Path) -> (Theme, Vec<String>) {
    parse(&theme.parse().unwrap(), dir, Path::new(""))
}

#[test]
fn an_icon_can_look_like_another_or_be_a_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("my.svg"), "<svg/>").unwrap();
    let file = "[icons]\npin = 'pin_filled'\nbell = 'my.svg'";
    let (theme, warnings) = read(file, dir.path());
    assert_eq!(warnings, [""; 0]);
    assert_eq!(theme.icons.svg(Icon::Pin), Icon::PinFilled.svg());
    assert_eq!(theme.icons.svg(Icon::Bell), "<svg/>");
    assert_eq!(theme.icons.svg(Icon::Send), Icon::Send.svg());
}

#[test]
fn a_wrong_icon_keeps_its_drawing() {
    let dir = tempfile::tempdir().unwrap();
    let big = " ".repeat(usize::try_from(MAX_SVG).unwrap() + 1);
    std::fs::write(dir.path().join("big.svg"), big).unwrap();
    let file = "[icons]\nno_such = 'pin'\npin = 'needle'\nbell = 'gone.svg'\n\
                send = 'big.svg'\nback = 3";
    let (theme, warnings) = read(file, dir.path());
    assert_eq!(theme.icons, Icons::default());
    assert_eq!(warnings.len(), 5, "{warnings:?}");
}
