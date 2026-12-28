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
    // To go when Xilem marks messages as the others do (docs/PLAN.md, M17)
    let later = "message.selectedBg";
    // The elements of `[fonts]` have these
    let fonts = sources(&["tgrs-app/src/theme/fonts"]);
    for (design, frontend) in [("tgrs-egui-ui", "tgrs-egui"), ("tgrs-gpui-ui", "tgrs-gpui")] {
        let roles = sources(&[&format!("{design}/src/tokens")]);
        let uses = sources(&[&format!("{design}/src"), &format!("{frontend}/src")]);
        for name in NIGHT.colors.keys().chain(NIGHT.sizes.keys()) {
            // The compact mode's are chosen by `Tokens::size`
            if name == later
                || name.starts_with("spaceCompact.")
                || fonts.contains(&format!("\"{name}\""))
            {
                continue;
            }
            if name.starts_with("peer.") {
                assert!(roles.contains(&format!("\"{name}\"")), "{design}: {name}");
                continue;
            }
            let role = role(&roles, name);
            let role = role.unwrap_or_else(|| panic!("{design} has no role for {name}"));
            let used = uses.match_indices(&format!("::{role}")).any(|(at, found)| {
                let palette = ["P", "NightPalette"]
                    .iter()
                    .any(|p| uses[..at].ends_with(p));
                if !palette && !uses[..at].ends_with("Size") {
                    return false;
                }
                let next = uses[at + found.len()..].chars().next();
                next.is_none_or(|c| !c.is_alphanumeric() && c != '_')
            });
            assert!(used, "{frontend} draws nothing with {name}");
        }
    }
}
