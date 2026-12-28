use super::*;

#[test]
fn a_bold_font_comes_before_the_regular_one() {
    let file = || {
        Some(FontFile {
            data: Arc::new(Vec::new()),
            index: 0,
            axes: vec![(*b"wght", 700.0)],
        })
    };
    let all = definitions(Fonts {
        text: file(),
        bold: file(),
        code: None,
        own: Vec::new(),
        fallback: file().into_iter().chain(file()).collect(),
    });
    let bold = &all.families[&FontFamily::Name(BOLD.into())];
    assert_eq!(&bold[..2], ["bold", "text"]);
    assert_eq!(all.families[&FontFamily::Proportional][0], "text");
    assert_ne!(all.families[&FontFamily::Monospace][0], "code");
    // Every text can take what it lacks from them, in their order
    for family in all.families.values() {
        assert!(family.ends_with(&["fallback 0".into(), "fallback 1".into()]));
    }
}

#[test]
fn bold_text_has_a_font_without_any_of_the_system() {
    let all = definitions(Fonts::default());
    assert!(!all.families[&FontFamily::Name(BOLD.into())].is_empty());
}

#[test]
fn a_family_of_an_element_is_there_even_without_its_font() {
    let own = |family: &str, file: Option<FontFile>| OwnFont {
        family: family.to_owned(),
        regular: file,
        bold: None,
    };
    let file = FontFile {
        data: Arc::new(Vec::new()),
        index: 0,
        axes: Vec::new(),
    };
    let all = definitions(Fonts {
        own: vec![own("Inter", Some(file)), own("Missing", None)],
        ..Fonts::default()
    });
    let plain = &all.families[&FontFamily::Proportional];
    let inter = &all.families[&family_name("Inter", false)];
    assert_eq!(&inter[1..], &plain[..]);
    assert_eq!(&all.families[&family_name("Missing", false)], plain);
    for family in ["Inter", "Missing"] {
        assert!(!all.families[&family_name(family, true)].is_empty());
    }
}
