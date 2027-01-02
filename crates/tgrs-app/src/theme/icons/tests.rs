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

#[test]
fn lines_are_as_wide_as_the_theme_says() {
    let dir = tempfile::tempdir().unwrap();
    let mine = r#"<svg stroke-width="3"/>"#;
    std::fs::write(dir.path().join("my.svg"), mine).unwrap();
    let file = "[icons]\nown = true\nline_width = 1.5\nbell = 'my.svg'\npin = 'back'";
    let (theme, warnings) = read(file, dir.path());
    assert_eq!(warnings, [""; 0]);
    assert!(theme.icons.own);
    let lock = theme.icons.svg(Icon::Lock);
    assert!(lock.contains(r#"stroke-width="1.5""#), "{lock}");
    assert_eq!(lock.matches("stroke-width").count(), 1);
    // Areas have no lines, and a drawing that was chosen is as it is
    assert_eq!(theme.icons.svg(Icon::Pin), Icon::Back.svg());
    assert_eq!(theme.icons.svg(Icon::PinFilled), Icon::PinFilled.svg());
    assert_eq!(theme.icons.svg(Icon::Bell), mine);
}

#[test]
fn a_shared_icon_stands_for_itself() {
    for icon in Icon::ALL {
        assert_eq!(shared(shared(*icon)), shared(*icon), "{icon:?}");
    }
}

#[test]
fn icons_dir_loads_matching_svgs_and_per_icon_entries_win() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let pack = dir.join("pack");
    std::fs::create_dir(&pack).unwrap();
    std::fs::write(pack.join("send.svg"), "<svg id='dir-send'/>").unwrap();
    std::fs::write(pack.join("pin.svg"), "<svg id='dir-pin'/>").unwrap();
    std::fs::write(pack.join("unused_extra.svg"), "<svg/>").unwrap();
    std::fs::write(dir.join("override_send.svg"), "<svg id='override-send'/>").unwrap();

    let file = "[icons]\nsend = 'override_send.svg'\ndir = 'pack'";
    let (theme, warnings) = read(file, dir);
    assert_eq!(warnings, [""; 0]);
    assert_eq!(theme.icons.dir, Some(pack));
    assert_eq!(theme.icons.svg(Icon::Pin), "<svg id='dir-pin'/>");
    assert_eq!(theme.icons.svg(Icon::Send), "<svg id='override-send'/>");
    assert_eq!(theme.icons.svg(Icon::Back), Icon::Back.svg());
}

#[test]
fn icons_dir_warns_when_missing() {
    let tmp = tempfile::tempdir().unwrap();
    let (theme, warnings) = read("[icons]\ndir = 'no_such_dir'", tmp.path());
    assert_eq!(theme.icons.dir, None);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("is not a directory"), "{warnings:?}");
}
