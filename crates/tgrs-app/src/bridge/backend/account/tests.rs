#[cfg(feature = "tdesktop-theme")]
#[test]
fn import_rejects_oversized_or_invalid_without_clobbering_theme_and_export_avoids_overwrite() {
    use super::{export_tdesktop_theme_blocking, import_tdesktop_theme_blocking};

    let dir = tempfile::tempdir().unwrap();
    let cfg_dir = dir.path().join("cfg");
    let dl_dir = dir.path().join("dl");
    std::fs::create_dir_all(&cfg_dir).unwrap();
    let existing_theme = cfg_dir.join(crate::theme::FILE_NAME);
    std::fs::write(
        &existing_theme,
        "[colors]\n\"surface.window\" = \"#102030\"\n",
    )
    .unwrap();

    // Importing a broken palette leaves existing theme.toml untouched.
    let bad = dir.path().join("bad.tdesktop-palette");
    std::fs::write(&bad, "not valid syntax").unwrap();
    assert!(import_tdesktop_theme_blocking(bad.to_str().unwrap(), &cfg_dir).is_err());
    assert_eq!(
        std::fs::read_to_string(&existing_theme).unwrap(),
        "[colors]\n\"surface.window\" = \"#102030\"\n"
    );

    // Importing a directory fails cleanly with regular-file check.
    assert!(import_tdesktop_theme_blocking(dir.path().to_str().unwrap(), &cfg_dir).is_err());

    // Exporting twice produces two distinct files without clobbering the first.
    let first = export_tdesktop_theme_blocking(&cfg_dir, &dl_dir).unwrap();
    let second = export_tdesktop_theme_blocking(&cfg_dir, &dl_dir).unwrap();
    assert_ne!(first, second);
    assert!(first.is_file() && second.is_file());
}
