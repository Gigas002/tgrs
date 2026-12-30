use super::*;

#[test]
fn a_token_is_called_by_its_path() {
    let tokens = Tokens::new(14.0, false);
    assert_eq!(tokens.color("surface.window"), 0x17212bff);
    assert_eq!(tokens.color("message.selectionOverlay"), 0x5288c138);
    assert_eq!(tokens.size("space.md"), 12.0);
}

#[test]
fn text_and_space_follow_the_settings() {
    let tokens = Tokens::new(28.0, true);
    assert_eq!(tokens.size("text.body"), 28.0);
    assert_eq!(tokens.size("text.micro"), 22.0);
    assert_eq!(tokens.size("space.md"), 8.0);
    assert_eq!(tokens.size("radius.pill"), 18.0);
}

#[test]
fn a_person_keeps_their_color() {
    let tokens = Tokens::new(14.0, false);
    assert_eq!(tokens.peer(8), tokens.color("peer.1"));
    assert_eq!(tokens.peer(-3), tokens.color("peer.4"));
    tokens.peer(i64::MIN);
}

#[test]
fn a_wrong_value_names_its_token() {
    let error = Values::parse(r##"{"color": {"a": {"b": {"$value": "#12"}}}}"##).unwrap_err();
    assert!(error.contains("a.b"), "{error}");
}

#[test]
fn an_own_value_replaces_the_token() {
    let mut tokens = Tokens::new(28.0, true);
    tokens.set_color("surface.window", 0x0102_0304);
    tokens.set_color("peer.1", 0x0506_07ff);
    tokens.set_size("text.body", 15.0);
    tokens.set_size("space.md", 3.0);
    assert_eq!(tokens.color("surface.window"), 0x0102_0304);
    assert_eq!(tokens.peer(8), 0x0506_07ff);
    assert_eq!(tokens.size("text.body"), 15.0);
    assert_eq!(tokens.size("space.md"), 3.0);
    assert_eq!(tokens.size("text.micro"), 22.0);
    assert_eq!(tokens.find_color("no.such"), None);
    assert_eq!(tokens.find_size("no.such"), None);
}

#[test]
fn a_size_like_another_follows_it() {
    let compact = Tokens::new(28.0, true);
    assert_eq!(compact.size("message.gap"), compact.size("space.sm"));
    assert_eq!(compact.size("service.textSize"), compact.size("text.small"));
    let mut tokens = Tokens::new(14.0, false);
    tokens.set_size("space.sm", 3.0);
    assert_eq!(tokens.size("message.gap"), 3.0);
    tokens.set_size("message.gap", 5.0);
    assert_eq!(
        (tokens.size("message.gap"), tokens.size("space.sm")),
        (5.0, 3.0)
    );
    // None leads nowhere, or to itself
    for name in NIGHT.sizes.keys() {
        assert!(tokens.find_size(name).is_some(), "{name}");
    }
}

#[test]
fn a_color_like_another_follows_it() {
    let mut tokens = Tokens::new(14.0, false);
    let same = |tokens: &Tokens| {
        assert_eq!(
            tokens.color("accent.buttonHover"),
            tokens.color("accent.primary")
        );
    };
    same(&tokens);
    tokens.set_color("accent.primary", 0x0102_03ff);
    same(&tokens);
    tokens.set_color("accent.buttonHover", 0x0405_06ff);
    assert_eq!(tokens.color("accent.buttonHover"), 0x0405_06ff);
    // Of what is behind a box, only the color
    tokens.set_color("surface.bg", 0x1122_33ff);
    assert_eq!(tokens.color("surface.dim"), 0x1122_338c);
    // None leads nowhere, or to itself
    for name in NIGHT.colors.keys() {
        assert!(tokens.find_color(name).is_some(), "{name}");
    }
}

/// Everything in the folders `names` of `crates/`.
fn sources(names: &[&str]) -> String {
    fn read(dir: &std::path::Path, all: &mut String) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                read(&path, all);
            } else {
                all.push_str(&std::fs::read_to_string(path).unwrap());
            }
        }
    }
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut all = String::new();
    for name in names {
        read(&crates.with_file_name(name), &mut all);
    }
    all
}

/// What `roles` calls the token `name`: `bg` for `bg = "surface.bg",`.
fn role<'a>(roles: &'a str, name: &str) -> Option<&'a str> {
    let end = format!(" = \"{name}\",");
    roles
        .lines()
        .find_map(|line| line.trim().strip_suffix(&end))
}

#[test]
fn a_theme_offers_nothing_that_does_nothing() {
    // The elements of `[fonts]` have these, and the pictures of QR codes
    let shared = sources(&["tgrs-app/src/theme/fonts", "tgrs-app/src/theme/qr"]);
    // How the design systems name the groups of roles
    let functions = ["P::", "NightPalette::", "Size::"].as_slice();
    let fields = ["palette.", "p.", "spacing.", "gaps.", "typography."].as_slice();
    for (design, frontend, groups) in [
        ("tgrs-gpui-ui", "tgrs-gpui", functions),
        ("tgrs-xilem-ui", "tgrs-xilem", fields),
        ("tgrs-rune-ui", "tgrs-rune", functions),
    ] {
        let roles = sources(&[&format!("{design}/src/tokens")]);
        let uses = sources(&[&format!("{design}/src"), &format!("{frontend}/src")]);
        for name in NIGHT.colors.keys().chain(NIGHT.sizes.keys()) {
            // These two don't draw the parts of `theme.toml` yet that need them (M9)
            let later = [
                "avatar.",
                "avatarEnd.",
                "badge.",
                "banner.",
                "chatList.",
                "composer.",
                "drawer.",
                "edge.",
                "field.cell",
                "field.error",
                "folder.",
                "header.",
                "iconButton.",
                "menu.",
                "message.avatarGap",
                "message.farMargin",
                "message.gap",
                "message.groupGap",
                "message.inCode",
                "message.inFrom",
                "message.inLink",
                "message.lineHeight",
                "message.listBottom",
                "message.margin",
                "message.mark",
                "message.nameHeight",
                "message.outCode",
                "message.outFrom",
                "message.outLink",
                "message.partGap",
                "message.readRoom",
                "message.sent",
                "message.time",
                "option.",
                "picture.",
                "pinned.",
                "profile.",
                "qr.",
                "quote.",
                "reaction.",
                "search.",
                "service.",
                "signIn.",
                "splitter.",
                "strip.",
                "surface.dim",
                "toast.",
                "unreadBar.",
            ];
            let last = ["field.", "text.placeholder"];
            let missing = match design {
                "tgrs-rune-ui" => [].as_slice(),
                "tgrs-gpui-ui" => &[later.as_slice()],
                _ => &[later.as_slice(), &last],
            };
            let mut missing = missing.iter().flat_map(|names| names.iter());
            if missing.any(|name_of| name.starts_with(name_of)) {
                continue;
            }
            // The compact mode's are chosen by `Tokens::size`
            if name.starts_with("spaceCompact.") || shared.contains(&format!("\"{name}\"")) {
                continue;
            }
            let of_people = ["peer.", "avatar.", "avatarEnd."];
            if NIGHT.colors.contains_key(name) && of_people.iter().any(|of| name.starts_with(of)) {
                assert!(roles.contains(&format!("\"{name}\"")), "{design}: {name}");
                continue;
            }
            let role = role(&roles, name);
            let role = role.unwrap_or_else(|| panic!("{design} has no role for {name}"));
            let part_of_a_name =
                |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
            let used = groups.iter().any(|group| {
                let call = format!("{group}{role}");
                uses.match_indices(&call).any(|(at, _)| {
                    !part_of_a_name(uses[..at].chars().next_back())
                        && !part_of_a_name(uses[at + call.len()..].chars().next())
                })
            });
            assert!(used, "{frontend} draws nothing with {name}");
        }
    }
}
