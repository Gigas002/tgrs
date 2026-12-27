use super::*;

/// What a program that knows only XDG names finds with `vars` set.
fn find(vars: &[(&str, &str)], var: &str) -> Option<String> {
    let lookup = |name: &str| {
        let found = vars.iter().find(|(known, _)| *known == name);
        found.map(|(_, value)| OsString::from(value))
    };
    as_xdg(&lookup)(var).map(|path| path.into_string().unwrap())
}

const HOME: (&str, &str) = ("USERPROFILE", r"C:\Users\u");

#[test]
fn directories_are_in_the_profile() {
    let found = |var| find(&[HOME], var);
    assert_eq!(found("HOME").unwrap(), r"C:\Users\u");
    assert_eq!(
        found("XDG_CONFIG_HOME").unwrap(),
        r"C:\Users\u\AppData\Roaming"
    );
    assert_eq!(found("XDG_DATA_HOME").unwrap(), r"C:\Users\u\AppData\Local");
    assert_eq!(found("XDG_DOWNLOAD_DIR"), None);
}

#[test]
fn moved_directories_and_xdg_ones_come_first() {
    let vars = [
        HOME,
        ("APPDATA", r"D:\Roaming"),
        ("LOCALAPPDATA", r"D:\Local"),
        ("XDG_STATE_HOME", r"D:\State"),
        ("XDG_DATA_HOME", "relative"),
    ];
    assert_eq!(find(&vars, "XDG_CONFIG_HOME").unwrap(), r"D:\Roaming");
    assert_eq!(find(&vars, "XDG_DATA_HOME").unwrap(), r"D:\Local");
    assert_eq!(find(&vars, "XDG_STATE_HOME").unwrap(), r"D:\State");
}

#[test]
fn without_a_profile_there_are_none() {
    assert_eq!(find(&[], "HOME"), None);
    assert_eq!(find(&[], "XDG_CONFIG_HOME"), None);
}
