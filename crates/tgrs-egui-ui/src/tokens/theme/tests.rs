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
