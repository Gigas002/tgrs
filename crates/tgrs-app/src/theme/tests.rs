use super::*;

pub(super) fn read(toml: &str) -> (Theme, Vec<String>) {
    parse(
        &toml::from_str(toml).unwrap(),
        Path::new("/themes"),
        Path::new("/home/me"),
    )
}

#[test]
fn an_empty_file_is_the_night_theme() {
    assert_eq!(read(""), (Theme::default(), Vec::new()));
}

#[test]
fn colors_and_sizes_replace_the_tokens() {
    let (theme, warnings) = read(
        "[palette]\nblue = '#89b4fa'\n\
         [colors]\n'accent.primary' = 'blue'\n'surface.bg' = '#11111b80'\n\
         [sizes]\n'message.maxWidth' = 520",
    );
    assert_eq!(warnings, [""; 0]);
    assert_eq!(theme.tokens.color("accent.primary"), 0x89b4_faff);
    assert_eq!(theme.tokens.color("surface.bg"), 0x1111_1b80);
    assert_eq!(theme.tokens.size("message.maxWidth"), 520.0);
    let night = Tokens::new(14.0, false);
    assert_eq!(
        theme.tokens.color("text.primary"),
        night.color("text.primary")
    );
}

#[test]
fn a_wrong_entry_costs_only_itself() {
    let (theme, warnings) = read(
        "palette = 3\n[colors]\n'no.such' = '#ffffff'\n'text.primary' = 'red'\n\
         'text.accent' = '#010203'\n[sizes]\n'space.md' = -4\n[colours]\n",
    );
    assert_eq!(theme.tokens.color("text.accent"), 0x0102_03ff);
    assert_eq!(theme.tokens.size("space.md"), 12.0);
    for entry in [
        "[palette] must",
        "[colors] no.such",
        "[colors] text.primary",
        "[sizes] space.md",
        "[colours]",
    ] {
        let named = warnings.iter().filter(|w| w.starts_with(entry)).count();
        assert_eq!(named, 1, "{entry}: {warnings:?}");
    }
    assert_eq!(warnings.len(), 5, "{warnings:?}");
}

#[test]
fn the_sections_of_the_tui_are_no_mistake() {
    let (_, warnings) = read("[highlight.Title]\nbold = true\n[ui.border]\npane = 'plain'");
    assert_eq!(warnings, [""; 0]);
}

#[test]
fn a_missing_file_is_none_and_a_broken_one_names_itself() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    assert!(load(&path, dir.path()).unwrap().is_none());
    std::fs::write(&path, "[colors").unwrap();
    let error = load(&path, dir.path()).unwrap_err().to_string();
    assert!(error.contains(FILE_NAME), "{error}");
}

#[test]
fn the_background_is_found_beside_the_theme() {
    let image = |toml: &str| read(toml).0.background.image.unwrap();
    let beside = image("[background]\nimage = 'wall.png'");
    assert_eq!(beside, Path::new("/themes/wall.png"));
    let home = image("[background]\nimage = '~/wall.png'");
    assert_eq!(home, Path::new("/home/me/wall.png"));

    let (theme, warnings) = read("[background]\nfit = 'tile'\nopacity = 0.4");
    assert_eq!(warnings, [""; 0]);
    assert_eq!(theme.background.fit, Fit::Tile);
    assert_eq!(theme.background.opacity, 0.4);
    let (theme, warnings) = read("[background]\nfit = 'zoom'\nopacity = 2\nblur = 3");
    assert_eq!(theme, Theme::default());
    assert_eq!(warnings.len(), 3, "{warnings:?}");
}

#[test]
fn a_compact_chat_has_smaller_gaps() {
    let (theme, warnings) = read("[chat]\ncompact = true\navatars = false\nmedia_max_width = 200");
    assert_eq!(warnings, [""; 0]);
    assert_eq!(theme.tokens.size("space.md"), 8.0);
    assert!(!theme.chat.avatars);
    assert_eq!(theme.chat.media_max_width, 200.0);
}

#[test]
fn the_example_shows_every_default() {
    let example = include_str!("../../../../examples/theme.toml");
    let shared = &example[..example.find("## The terminal").unwrap()];
    let uncomment = |line: &'static str| match line.strip_prefix("# ") {
        // Examples that are no defaults have more space before them
        Some(rest) if rest.starts_with(['[', '"']) || rest.contains(" = ") => rest,
        _ => "",
    };
    let lines: Vec<_> = shared.lines().map(uncomment).collect();
    let lines = lines.iter().filter(|line| !line.starts_with(' '));
    let toml: String = lines.flat_map(|line| [line, "\n"]).collect();
    let (theme, warnings) = read(&toml);
    assert_eq!(warnings, [""; 0]);
    let night = Theme::default();
    assert_eq!(theme.fonts, night.fonts);
    assert_eq!(theme.background, night.background);
    assert_eq!(theme.chat, night.chat);
    assert_eq!(theme.panels, night.panels);
    // Every token is there, with its value
    let file: toml::Table = toml::from_str(&toml).unwrap();
    for section in ["colors", "sizes"] {
        for name in file[section].as_table().unwrap().keys() {
            assert_eq!(theme.tokens.find_color(name), night.tokens.find_color(name));
            assert_eq!(theme.tokens.find_size(name), night.tokens.find_size(name));
        }
    }
    let count = |section: &str| file[section].as_table().unwrap().len();
    assert_eq!((count("colors"), count("sizes")), (49, 24));
    for name in ["fonts", "panels"] {
        assert!(file.contains_key(name), "{name}");
    }
    for control in controls::Control::ALL {
        assert!(shared.contains(control.name()), "{}", control.name());
    }
    for (action, _) in buttons::actions() {
        assert!(shared.contains(action), "{action}");
    }
}
