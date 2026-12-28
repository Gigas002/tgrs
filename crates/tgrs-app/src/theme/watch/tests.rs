use super::*;
use crate::theme::FILE_NAME;

fn width(change: Option<Change>) -> f32 {
    match change {
        Some(Change::Theme(theme, _)) => theme.tokens.size("message.maxWidth"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn only_a_change_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    let mut watch = Watch::new(path.clone(), dir.path().to_owned());
    assert_eq!(watch.look(), None);

    // It appears, changes, breaks and goes; each write has another length
    fs::write(&path, "[sizes]\n'message.maxWidth' = 500").unwrap();
    assert_eq!(width(watch.look()), 500.0);
    assert_eq!(watch.look(), None);
    fs::write(&path, "[sizes]\n'message.maxWidth' = 1500").unwrap();
    assert_eq!(width(watch.look()), 1500.0);
    fs::write(&path, "[sizes").unwrap();
    let Some(Change::Broken(why)) = watch.look() else {
        panic!("a broken file isn't told");
    };
    assert!(why.contains(FILE_NAME), "{why}");
    fs::remove_file(&path).unwrap();
    assert_eq!(width(watch.look()), 430.0);
    assert_eq!(watch.look(), None);
}

#[test]
fn a_file_put_in_its_place_is_a_change() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    fs::write(&path, "").unwrap();
    let mut watch = Watch::new(path.clone(), dir.path().to_owned());
    let new = dir.path().join("new");
    fs::write(&new, "[sizes]\n'message.maxWidth' = 600").unwrap();
    fs::rename(&new, &path).unwrap();
    assert_eq!(width(watch.look()), 600.0);
}
