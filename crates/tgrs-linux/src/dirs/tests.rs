use std::path::Path;

use super::*;

/// The directories with `vars` set.
fn dirs(vars: &[(&str, &str)]) -> Option<BaseDirs> {
    BaseDirs::from_lookup(&|name: &str| {
        let found = vars.iter().find(|(known, _)| *known == name);
        found.map(|(_, value)| OsString::from(value))
    })
}

#[test]
fn fallbacks_without_xdg_vars() {
    let dirs = dirs(&[("HOME", "/home/u")]).unwrap();

    assert_eq!(dirs.home, Path::new("/home/u"));
    assert_eq!(dirs.config_home, Path::new("/home/u/.config"));
    assert_eq!(dirs.data_home, Path::new("/home/u/.local/share"));
    assert_eq!(dirs.state_home, Path::new("/home/u/.local/state"));
    assert_eq!(dirs.download_dir, Path::new("/home/u/Downloads"));
}

#[test]
fn xdg_vars_override_fallbacks() {
    let dirs = dirs(&[
        ("HOME", "/home/u"),
        ("XDG_CONFIG_HOME", "/cfg"),
        ("XDG_DATA_HOME", "/data"),
        ("XDG_STATE_HOME", "/state"),
        ("XDG_DOWNLOAD_DIR", "/downloads"),
    ])
    .unwrap();

    assert_eq!(dirs.config_home, Path::new("/cfg"));
    assert_eq!(dirs.data_home, Path::new("/data"));
    assert_eq!(dirs.state_home, Path::new("/state"));
    assert_eq!(dirs.download_dir, Path::new("/downloads"));
}

#[test]
fn relative_xdg_vars_are_ignored() {
    let dirs = dirs(&[("HOME", "/home/u"), ("XDG_CONFIG_HOME", "relative")]).unwrap();

    assert_eq!(dirs.config_home, Path::new("/home/u/.config"));
}

#[test]
fn without_a_home_there_are_none() {
    assert_eq!(dirs(&[]), None);
    assert_eq!(dirs(&[("HOME", "relative")]), None);
}

#[test]
fn the_cache_is_in_the_home_unless_it_is_moved() {
    let cache = |vars: &'static [(&str, &str)]| {
        cache_home(&move |name: &str| {
            let found = vars.iter().find(|(known, _)| *known == name);
            found.map(|(_, value)| OsString::from(value))
        })
    };
    assert_eq!(cache(&[]), None);
    let home = Some("/home/u/.cache".into());
    assert_eq!(cache(&[("HOME", "/home/u")]), home);
    assert_eq!(
        cache(&[("HOME", "/home/u"), ("XDG_CACHE_HOME", "relative")]),
        home
    );
    assert_eq!(
        cache(&[("HOME", "/home/u"), ("XDG_CACHE_HOME", "/cache")]),
        Some("/cache".into())
    );
}
