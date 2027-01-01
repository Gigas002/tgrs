use super::*;
use crate::theme::parse;

#[test]
fn sounds_dir_discovers_events_and_explicit_entries_override_or_mute() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("theme");
    let sound_dir = dir.join("sounds");
    std::fs::create_dir_all(&sound_dir).unwrap();
    std::fs::write(sound_dir.join("receive.ogg"), b"OggS").unwrap();
    std::fs::write(sound_dir.join("send.wav"), b"RIFF").unwrap();
    std::fs::write(sound_dir.join("click.mp3"), b"ID3").unwrap();
    std::fs::write(dir.join("custom_receive.flac"), b"fLaC").unwrap();

    let toml = r#"
[sounds]
volume = 0.65
dir = "sounds"
receive = "custom_receive.flac"
click = "none"
"#;
    let (theme, warnings) = parse(&toml::from_str(toml).unwrap(), &dir, tmp.path());
    assert_eq!(warnings, [""; 0]);
    assert_eq!(theme.sounds.dir, Some(sound_dir.clone()));
    assert_eq!(theme.sounds.volume, 0.65);
    assert_eq!(
        theme.sounds.get(SoundEvent::Receive),
        Some(dir.join("custom_receive.flac").as_path())
    );
    assert_eq!(
        theme.sounds.get(SoundEvent::Send),
        Some(sound_dir.join("send.wav").as_path())
    );
    assert_eq!(theme.sounds.get(SoundEvent::Click), None);
    assert_eq!(theme.sounds.get(SoundEvent::Mention), None);
}

#[test]
fn sounds_reject_bad_extensions_empty_files_and_bad_volume() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    std::fs::write(dir.join("bad.txt"), b"hello").unwrap();
    std::fs::write(dir.join("empty.wav"), b"").unwrap();

    let toml = r#"
[sounds]
volume = 2.5
receive = "bad.txt"
send = "empty.wav"
unknown_event = "x.wav"
"#;
    let (theme, warnings) = parse(&toml::from_str(toml).unwrap(), dir, dir);
    assert!(theme.sounds.is_empty());
    assert_eq!(theme.sounds.volume, 1.0);
    assert_eq!(warnings.len(), 4, "{warnings:?}");
}
