use super::*;
use crate::theme::parse;

#[cfg(feature = "media-preview")]
#[test]
fn decorations_parse_valid_entries_and_defaults() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("theme");
    let home = tmp.path().join("home");
    std::fs::create_dir(&dir).unwrap();
    std::fs::create_dir(&home).unwrap();
    image::GrayImage::new(4, 4)
        .save(dir.join("bust.png"))
        .unwrap();
    image::GrayImage::new(2, 2)
        .save(home.join("scanlines.png"))
        .unwrap();

    let toml = r#"
[[decorations]]
image = "bust.png"
size = 128

[[decorations]]
image = "~/scanlines.png"
target = "window"
layer = "above"
anchor = "fill"
fit = "tile"
size = [64, 32]
offset = [-12, 8.5]
opacity = 0.25
"#;
    let (theme, warnings) = parse(&toml::from_str(toml).unwrap(), &dir, &home);
    assert_eq!(warnings, [""; 0]);
    assert_eq!(theme.decorations.len(), 2);

    assert_eq!(
        theme.decorations[0],
        Decoration {
            image: dir.join("bust.png"),
            animated: false,
            target: Target::Chat,
            layer: Layer::Behind,
            anchor: Anchor::BottomRight,
            fit: Fit::Contain,
            size: Some([128.0, 128.0]),
            offset: [0.0, 0.0],
            opacity: 1.0,
        }
    );
    assert_eq!(
        theme.decorations[1],
        Decoration {
            image: home.join("scanlines.png"),
            animated: false,
            target: Target::Window,
            layer: Layer::Above,
            anchor: Anchor::Fill,
            fit: Fit::Tile,
            size: Some([64.0, 32.0]),
            offset: [-12.0, 8.5],
            opacity: 0.25,
        }
    );
}

#[cfg(feature = "playback")]
#[test]
fn decorations_detect_animated_gif_and_tgs_formats() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    image::RgbaImage::new(4, 4)
        .save(dir.join("spin.gif"))
        .unwrap();
    // Minimal gzip header for a .tgs sticker file
    std::fs::write(dir.join("mascot.tgs"), [0x1f, 0x8b, 0x08, 0, 0, 0, 0, 0]).unwrap();

    let toml = r#"
[[decorations]]
image = "spin.gif"
[[decorations]]
image = "mascot.tgs"
"#;
    let (theme, warnings) = parse(&toml::from_str(toml).unwrap(), dir, dir);
    assert_eq!(warnings, [""; 0]);
    assert_eq!(theme.decorations.len(), 2);
    assert!(theme.decorations[0].animated);
    assert!(theme.decorations[1].animated);
}

#[cfg(feature = "media-preview")]
#[test]
fn invalid_decorations_warn_and_cap_at_max() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    image::GrayImage::new(2, 2)
        .save(dir.join("ok.png"))
        .unwrap();

    let mut toml = String::from(
        "[[decorations]]\ntarget = 'chat'\n\
         [[decorations]]\nimage = 'ok.png'\ntarget = 'nope'\nopacity = 5\nsize = [0, 10]\noffset = [1]\n",
    );
    for _ in 0..=MAX_DECORATIONS {
        toml.push_str("[[decorations]]\nimage = 'ok.png'\n");
    }
    let (theme, warnings) = parse(&toml::from_str(&toml).unwrap(), dir, dir);
    assert_eq!(theme.decorations.len(), MAX_DECORATIONS);
    assert!(
        warnings.iter().any(|w| w.contains("must set image")),
        "{warnings:?}"
    );
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("exceeds the maximum of 16")),
        "{warnings:?}"
    );
}

#[test]
fn non_array_decorations_section_warns_cleanly() {
    let (theme, warnings) = parse(
        &toml::from_str("decorations = 'bad'").unwrap(),
        Path::new("/themes"),
        Path::new("/home/me"),
    );
    assert!(theme.decorations.is_empty());
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("[[decorations]]"));
}
