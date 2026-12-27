use std::{collections::HashMap, ffi::OsString, path::Path};

use super::*;

fn lookup(vars: &[(&'static str, &'static str)]) -> impl Fn(&str) -> Option<OsString> + use<> {
    let vars: HashMap<&str, OsString> = vars.iter().map(|(k, v)| (*k, (*v).into())).collect();
    move |key| vars.get(key).cloned()
}

#[cfg(not(windows))]
#[test]
fn fallbacks_without_xdg_vars() {
    let xdg = XdgDirs::from_lookup(&lookup(&[("HOME", "/home/u")])).unwrap();

    assert_eq!(xdg.config_home, Path::new("/home/u/.config"));
    assert_eq!(xdg.data_home, Path::new("/home/u/.local/share"));
    assert_eq!(xdg.state_home, Path::new("/home/u/.local/state"));
}

#[cfg(not(windows))]
#[test]
fn xdg_vars_override_fallbacks() {
    let xdg = XdgDirs::from_lookup(&lookup(&[
        ("HOME", "/home/u"),
        ("XDG_CONFIG_HOME", "/cfg"),
        ("XDG_DATA_HOME", "/data"),
        ("XDG_STATE_HOME", "/state"),
    ]))
    .unwrap();
    let dirs = AppDirs::new(&xdg);

    assert_eq!(dirs.config, Path::new("/cfg/tgrs"));
    assert_eq!(dirs.data, Path::new("/data/tgrs"));
    assert_eq!(dirs.state, Path::new("/state/tgrs"));
}

#[cfg(not(windows))]
#[test]
fn relative_xdg_vars_are_ignored() {
    let xdg = XdgDirs::from_lookup(&lookup(&[
        ("HOME", "/home/u"),
        ("XDG_CONFIG_HOME", "relative"),
    ]))
    .unwrap();

    assert_eq!(xdg.config_home, Path::new("/home/u/.config"));
}

#[test]
fn missing_home_is_an_error() {
    assert_eq!(
        XdgDirs::from_lookup(&lookup(&[])).unwrap_err(),
        PathsError::NoHome
    );
}

#[test]
fn expand_tilde_only_expands_leading_tilde() {
    let home = Path::new("/home/u");

    assert_eq!(expand_tilde(Path::new("~"), home), home);
    assert_eq!(expand_tilde(Path::new("~/tg"), home), home.join("tg"));
    assert_eq!(
        expand_tilde(Path::new("~other/tg"), home),
        Path::new("~other/tg")
    );
    assert_eq!(expand_tilde(Path::new("/abs"), home), Path::new("/abs"));
}

#[cfg(windows)]
#[test]
fn windows_directories_are_used_without_xdg_vars() {
    let home = ("USERPROFILE", r"C:\Users\u");
    let xdg = XdgDirs::from_lookup(&lookup(&[home])).unwrap();
    assert_eq!(xdg.config_home, Path::new(r"C:\Users\u\AppData\Roaming"));
    assert_eq!(xdg.data_home, Path::new(r"C:\Users\u\AppData\Local"));
    assert_eq!(xdg.download_dir, Path::new(r"C:\Users\u\Downloads"));

    let xdg = XdgDirs::from_lookup(&lookup(&[
        home,
        ("APPDATA", r"D:\Roaming"),
        ("LOCALAPPDATA", r"D:\Local"),
        ("XDG_STATE_HOME", r"D:\State"),
    ]))
    .unwrap();
    let dirs = AppDirs::new(&xdg);
    assert_eq!(dirs.config, Path::new(r"D:\Roaming\tgrs"));
    assert_eq!(dirs.data, Path::new(r"D:\Local\tgrs"));
    assert_eq!(dirs.state, Path::new(r"D:\State\tgrs"));
}
