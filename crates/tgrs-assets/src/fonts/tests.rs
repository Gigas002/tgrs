use super::*;

/// A font with one letter, made for these tests.
const FONT: &[u8] = include_bytes!("test.ttf");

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
    assert_eq!(fonts.families(), ["Some Kanji", "Some Sans", "tgrs signs"]);
    assert_eq!(fonts.text().unwrap(), "Some Kanji");
    assert_eq!(fonts.emoji(), None);
    // Without a font for it, code looks like text
    assert_eq!(fonts.code().unwrap(), "Some Kanji");
}

#[test]
fn emoji_come_right_after_text() {
    let mut fonts = fonts("sans-serif", &["sans-serif", "monospace", "emoji"]);
    assert_eq!(
        fonts.families(),
        ["Some Sans", "Some Emoji", "Some Mono", "tgrs signs"]
    );
    assert_eq!(fonts.code().unwrap(), "Some Mono");
    assert_eq!(fonts.emoji().unwrap(), "Some Emoji");
}

#[test]
fn an_emoji_font_is_known_by_its_own_name() {
    let mut fonts = fonts("Some Sans", &["Some Kanji", "Some Emoji"]);
    assert_eq!(
        fonts.families(),
        ["Some Sans", "Some Emoji", "Some Kanji", "tgrs signs"]
    );
    assert_eq!(fonts.emoji().unwrap(), "Some Emoji");
}

#[test]
fn a_font_that_is_not_there_is_left_out() {
    assert_eq!(
        fonts("No Font", &["Some Kanji"]).families(),
        ["Some Kanji", "tgrs signs"]
    );
    assert_eq!(
        fonts("No Font", &[]).families(),
        ["Some Sans", "tgrs signs"]
    );
    let mut none = Fonts::from_collection(collection(&[]), "No Font", &["emoji".to_owned()]);
    assert_eq!(none.families(), ["tgrs signs"]);
    assert!(none.text().is_none());
}

#[test]
fn every_family_gives_its_file_once() {
    let mut fonts = fonts("Some Sans", &["Some Mono", "Some Mono"]);
    assert_eq!(fonts.files().len(), 3);
    let font = fonts.font("Some Sans", false).unwrap();
    assert_eq!((*font.data).as_ref().len(), FONT.len());
    assert!(fonts.font("No Font", true).is_none());
    // That of a single element too
    assert_eq!(fonts.find("Some Kanji").unwrap(), "Some Kanji");
    assert_eq!(fonts.files().len(), 4);
    assert_eq!(fonts.families(), ["Some Sans", "Some Mono", "tgrs signs"]);
}

#[test]
fn every_text_can_show_the_ticks() {
    let mut fonts = fonts("Some Sans", &[]);
    let signs = fonts.font("tgrs signs", true).unwrap();
    assert_eq!((*signs.data).as_ref(), SIGNS);
    let id = fonts.collection.family_id("tgrs signs").unwrap();
    let font = fonts.matching(id, FontStyle::Italic, FontWeight::BOLD);
    let data = Blob::new(Arc::new(SIGNS));
    let font = font.unwrap();
    let map = font.charmap_index().charmap(data.as_ref()).unwrap();
    for sign in ['✓', '✦'] {
        assert!(map.map(sign).is_some(), "{sign}");
    }
}

#[test]
fn a_family_is_found_by_its_name_or_its_kind() {
    let mut fonts = fonts("sans-serif", &[]);
    assert_eq!(fonts.find("Some Kanji").unwrap(), "Some Kanji");
    assert_eq!(fonts.find("monospace").unwrap(), "Some Mono");
    assert_eq!(fonts.find("Missing"), None);
    // What an element alone uses doesn't join the fonts of all text
    assert_eq!(fonts.families(), ["Some Sans", "tgrs signs"]);
}
