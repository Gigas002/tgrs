use fontique::Blob;

use super::*;

/// A font with one letter, made for these tests.
const FONT: &[u8] = include_bytes!("test.ttf");

/// The same with an "a" for its letter: a font of text.
fn font_of_text() -> Vec<u8> {
    let mut font = FONT.to_vec();
    let letter = b"\0A\xff\xff\0\0\0A\xff\xff\xff\xc0";
    let at = font.windows(letter.len()).position(|part| part == letter);
    let at = at.unwrap();
    font[at..at + letter.len()].copy_from_slice(b"\0a\xff\xff\0\0\0a\xff\xff\xff\xa0");
    font
}

/// A system without fonts, but the ones `with` adds.
fn collection(with: &[(&str, GenericFamily)]) -> Collection {
    let mut collection = Collection::new(CollectionOptions {
        shared: false,
        system_fonts: false,
    });
    for (name, generic) in with {
        let info = fontique::FontInfoOverride {
            family_name: Some(name),
            ..Default::default()
        };
        let font = Blob::new(Arc::new(FONT.to_vec()));
        let (id, _) = collection.register_fonts(font, Some(info))[0];
        collection.append_generic_families(*generic, std::iter::once(id));
    }
    collection
}

fn fonts(text: &str, fallback: &[&str]) -> Fonts {
    let system = collection(&[
        ("Some Sans", GenericFamily::SansSerif),
        ("Some Mono", GenericFamily::Monospace),
        ("Some Emoji", GenericFamily::Emoji),
        ("Some Kanji", GenericFamily::Serif),
    ]);
    let fallback: Vec<String> = fallback.iter().map(|name| (*name).to_owned()).collect();
    Fonts::from_collection(system, text, &fallback)
}

#[test]
fn generic_names_are_told_from_families() {
    assert_eq!(generic(""), Some(GenericFamily::SansSerif));
    assert_eq!(generic("Sans-Serif"), Some(GenericFamily::SansSerif));
    assert_eq!(generic("monospace"), Some(GenericFamily::Monospace));
    assert_eq!(generic("Noto Sans"), None);
}

#[test]
fn only_the_fonts_asked_for_are_used() {
    let mut fonts = fonts("Some Kanji", &["Some Sans"]);
    assert_eq!(fonts.families(), ["Some Kanji", "Some Sans"]);
    assert_eq!(fonts.text().unwrap(), "Some Kanji");
    assert_eq!(fonts.emoji(), None);
    // Without a font for it, code looks like text
    assert_eq!(fonts.code().unwrap(), "Some Kanji");
}

#[test]
fn system_is_any_other_font() {
    assert!(!fonts("sans-serif", &["emoji"]).any_other());
    let mut fonts = fonts("sans-serif", &["system", "emoji"]);
    assert!(fonts.any_other());
    assert_eq!(fonts.families(), ["Some Sans", "Some Emoji"]);
}

#[test]
fn a_script_and_mathematics_have_fonts_of_their_own() {
    let load = |fallback: &[&str]| {
        let mut system = collection(&[
            ("Some Sans", GenericFamily::SansSerif),
            ("Some Kanji", GenericFamily::Serif),
            ("Some Math", GenericFamily::Math),
        ]);
        let kanji = system.family_id("Some Kanji").unwrap();
        system.set_fallbacks(Script::from_bytes(*b"Hani"), std::iter::once(kanji));
        let fallback: Vec<String> = fallback.iter().map(|name| (*name).to_owned()).collect();
        Fonts::from_collection(system, "Some Sans", &fallback)
    };
    let mut fonts = load(&["system"]);
    let kanji = (*b"Hani", "Some Kanji".to_owned());
    assert_eq!(fonts.others(), (vec![kanji], Some("Some Math".to_owned())));
    assert_eq!(fonts.families(), ["Some Sans"]);
    assert_eq!(fonts.files().len(), 3);
    assert_eq!(load(&[]).others(), (Vec::new(), None));
}

#[test]
fn emoji_come_right_after_text() {
    let mut fonts = fonts("sans-serif", &["sans-serif", "monospace", "emoji"]);
    assert_eq!(fonts.families(), ["Some Sans", "Some Emoji", "Some Mono"]);
    assert_eq!(fonts.code().unwrap(), "Some Mono");
    assert_eq!(fonts.emoji().unwrap(), "Some Emoji");
}

#[test]
fn an_emoji_font_is_known_by_its_own_name() {
    let mut fonts = fonts("Some Sans", &["Some Kanji", "Some Emoji"]);
    assert_eq!(fonts.families(), ["Some Sans", "Some Emoji", "Some Kanji"]);
    assert_eq!(fonts.emoji().unwrap(), "Some Emoji");
}

#[test]
fn a_font_of_text_is_none_of_emoji() {
    let mut system = collection(&[
        ("Some Emoji", GenericFamily::Emoji),
        ("Some Mono", GenericFamily::Monospace),
    ]);
    let info = fontique::FontInfoOverride {
        family_name: Some("Some Sans"),
        ..Default::default()
    };
    let text = Blob::new(Arc::new(font_of_text()));
    let (id, _) = system.register_fonts(text, Some(info))[0];
    system.append_generic_families(GenericFamily::SansSerif, std::iter::once(id));
    // It has a few of them, so the system names it too
    system.append_generic_families(GenericFamily::Emoji, std::iter::once(id));
    let fallback = ["monospace", "emoji"].map(str::to_owned);
    let mut fonts = Fonts::from_collection(system, "sans-serif", &fallback);
    assert_eq!(fonts.emoji().unwrap(), "Some Emoji");
    assert_eq!(fonts.families(), ["Some Sans", "Some Emoji", "Some Mono"]);
}

#[test]
fn a_font_that_is_not_there_is_left_out() {
    assert_eq!(fonts("No Font", &["Some Kanji"]).families(), ["Some Kanji"]);
    assert_eq!(fonts("No Font", &[]).families(), ["Some Sans"]);
    let mut none = Fonts::from_collection(collection(&[]), "No Font", &["emoji".to_owned()]);
    assert!(none.families().is_empty());
    assert!(none.text().is_none());
}

#[test]
fn every_family_gives_its_file_once() {
    let mut fonts = fonts("Some Sans", &["Some Mono", "Some Mono"]);
    assert_eq!(fonts.files().len(), 2);
    let font = fonts.font("Some Sans", false).unwrap();
    assert_eq!((*font.data).as_ref().len(), FONT.len());
    assert!(fonts.font("No Font", true).is_none());
    // That of a single element too
    assert_eq!(fonts.find("Some Kanji").unwrap(), "Some Kanji");
    assert_eq!(fonts.files().len(), 3);
    assert_eq!(fonts.families(), ["Some Sans", "Some Mono"]);
}

#[test]
fn a_family_is_found_by_its_name_or_its_kind() {
    let mut fonts = fonts("sans-serif", &[]);
    assert_eq!(fonts.find("Some Kanji").unwrap(), "Some Kanji");
    assert_eq!(fonts.find("monospace").unwrap(), "Some Mono");
    assert_eq!(fonts.find("Missing"), None);
    // What an element alone uses doesn't join the fonts of all text
    assert_eq!(fonts.families(), ["Some Sans"]);
}
