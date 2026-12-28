use super::*;
use crate::theme::tests;

fn read(toml: &str) -> (Fonts, Vec<String>) {
    let (theme, warnings) = tests::read(toml);
    (theme.fonts, warnings)
}

#[test]
fn an_element_has_a_font_of_its_own() {
    let (fonts, warnings) = read(
        "[fonts]\nfamily = 'Inter'\n[fonts.message]\nsize = 18\n\
         [fonts.time]\nfamily = 'Iosevka'\nbold = true\n[fonts.code]\nfamily = 'Iosevka'",
    );
    assert_eq!(warnings, [""; 0]);
    assert_eq!(fonts.family, "Inter");
    assert_eq!(fonts.get(Element::Message).size, 18.0);
    let time = Font {
        family: Some("Iosevka".to_owned()),
        size: 11.0,
        bold: true,
    };
    assert_eq!(fonts.get(Element::Time), &time);
    assert_eq!(fonts.get(Element::Folder).size, 11.0);
    assert_eq!(fonts.families(), ["Iosevka"]);
}

#[test]
fn every_text_follows_the_size_but_what_has_its_own() {
    let (fonts, _) = read("[fonts]\nsize = 28\n[fonts.badge]\nsize = 9");
    assert_eq!(fonts.get(Element::Message).size, 28.0);
    assert_eq!(fonts.get(Element::Time).size, 22.0);
    assert_eq!(fonts.get(Element::Badge).size, 9.0);
}

#[test]
fn a_wrong_font_is_skipped() {
    let (fonts, warnings) = read(
        "[fonts]\nsize = 1000\nfallback = 'emoji'\nweight = 3\n\
         [fonts.message]\nsize = 'big'\nbold = 1\nslant = 2",
    );
    assert_eq!(fonts, Fonts::new(&Tokens::new(14.0, false)));
    assert_eq!(warnings.len(), 6, "{warnings:?}");
}

#[test]
fn a_size_that_would_be_cut_is_told() {
    for size in [9, 29] {
        let (fonts, warnings) = read(&format!("[fonts]\nsize = {size}"));
        assert_eq!(fonts.size, 14.0);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
    }
}

#[test]
fn only_other_families_need_other_files() {
    let fonts = |file| read(file).0;
    let plain = fonts("");
    assert!(plain.same_files(&fonts("[fonts]\nsize = 20\n[fonts.badge]\nsize = 9")));
    for other in [
        "[fonts]\nfamily = 'Inter'",
        "[fonts]\nfallback = ['emoji']",
        "[fonts.badge]\nfamily = 'Inter'",
    ] {
        assert!(!plain.same_files(&fonts(other)), "{other}");
    }
}
