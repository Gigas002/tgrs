use super::*;

#[test]
fn generic_names_are_told_from_families() {
    assert_eq!(generic(""), Some(GenericFamily::SansSerif));
    assert_eq!(generic("Sans-Serif"), Some(GenericFamily::SansSerif));
    assert_eq!(generic("monospace"), Some(GenericFamily::Monospace));
    assert_eq!(generic("Noto Sans"), None);
}

#[test]
fn a_family_stays_itself() {
    let mut fonts = Fonts {
        collection: Collection::new(CollectionOptions {
            shared: false,
            system_fonts: false,
        }),
        sources: SourceCache::default(),
    };
    assert_eq!(fonts.family("Noto Sans"), "Noto Sans");
    // Without fonts there is nothing better
    assert_eq!(fonts.family("monospace"), "monospace");
    assert!(fonts.file("monospace", true).is_none());
}
