use super::*;
use crate::theme::parse;

fn sample_alert(is_silent: bool, is_mention: bool) -> MessageAlert {
    MessageAlert {
        chat_id: 10,
        message_id: 20,
        chat_title: "Vaporwave".into(),
        sender_name: Some("Alice".into()),
        text: Some("hello".into()),
        is_silent,
        is_mention,
    }
}

fn notifications_with_sound() -> Notifications {
    Notifications {
        enabled: true,
        show_preview: true,
        sound: Some("message-new-instant".into()),
        quiet_hours: None,
        open_on_click: true,
        unread_in_title: true,
    }
}

#[test]
fn theme_sound_suppresses_os_sound_when_feature_enabled() {
    let dir = tempfile::tempdir().unwrap();
    let recv = dir.path().join("receive.wav");
    let mention = dir.path().join("mention.ogg");
    std::fs::write(&recv, b"RIFF").unwrap();
    std::fs::write(&mention, b"OggS").unwrap();

    let toml = "[sounds]\nvolume = 0.7\nreceive = 'receive.wav'\nmention = 'mention.ogg'";
    let (theme, warnings) = parse(&toml::from_str(toml).unwrap(), dir.path(), dir.path());
    assert!(warnings.is_empty(), "{warnings:?}");

    let notifications = notifications_with_sound();
    assert_eq!(
        resolve_alert_sound_with(
            &sample_alert(false, false),
            &notifications,
            &theme.sounds,
            true
        ),
        AlertSound::Theme {
            path: recv.clone(),
            volume: 0.7,
        }
    );
    assert_eq!(
        resolve_alert_sound_with(
            &sample_alert(false, true),
            &notifications,
            &theme.sounds,
            true
        ),
        AlertSound::Theme {
            path: mention,
            volume: 0.7,
        }
    );
    // Silent alerts stay silent even when both theme and OS sounds are configured.
    assert_eq!(
        resolve_alert_sound_with(
            &sample_alert(true, true),
            &notifications,
            &theme.sounds,
            true
        ),
        AlertSound::Silent
    );
    // When theme-sounds feature is off, OS notification sound remains untouched.
    assert_eq!(
        resolve_alert_sound_with(
            &sample_alert(false, false),
            &notifications,
            &theme.sounds,
            false
        ),
        AlertSound::Os("message-new-instant".into())
    );
}

#[test]
fn mention_falls_back_to_receive_and_zero_volume_falls_back_to_os() {
    let dir = tempfile::tempdir().unwrap();
    let recv = dir.path().join("receive.wav");
    std::fs::write(&recv, b"RIFF").unwrap();

    let toml = "[sounds]\nreceive = 'receive.wav'";
    let (theme, _) = parse(&toml::from_str(toml).unwrap(), dir.path(), dir.path());
    let notifications = notifications_with_sound();
    assert_eq!(
        resolve_alert_sound_with(
            &sample_alert(false, true),
            &notifications,
            &theme.sounds,
            true
        ),
        AlertSound::Theme {
            path: recv,
            volume: 1.0,
        }
    );

    let muted_toml = "[sounds]\nvolume = 0\nreceive = 'receive.wav'";
    let (muted, _) = parse(&toml::from_str(muted_toml).unwrap(), dir.path(), dir.path());
    assert_eq!(
        resolve_alert_sound_with(
            &sample_alert(false, false),
            &notifications,
            &muted.sounds,
            true
        ),
        AlertSound::Os("message-new-instant".into())
    );
}
