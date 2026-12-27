use super::*;

#[test]
fn tgrs_has_a_directory_of_its_own_in_each() {
    let base = BaseDirs {
        home: "/home/u".into(),
        config_home: "/cfg".into(),
        data_home: "/data".into(),
        state_home: "/state".into(),
        download_dir: "/downloads".into(),
    };
    let dirs = AppDirs::new(&base);

    assert_eq!(dirs.config, Path::new("/cfg/tgrs"));
    assert_eq!(dirs.data, Path::new("/data/tgrs"));
    assert_eq!(dirs.state, Path::new("/state/tgrs"));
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
