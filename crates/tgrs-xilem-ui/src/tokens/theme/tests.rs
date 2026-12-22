use super::*;

#[test]
fn font_family_resolves_generics_and_named_system_fonts() {
    assert_eq!(
        resolve_font_family("sans-serif"),
        FontFamily::Single(FontFamilyName::Generic(GenericFamily::SansSerif))
    );
    assert_eq!(
        resolve_font_family("monospace"),
        FontFamily::Single(FontFamilyName::Generic(GenericFamily::Monospace))
    );
    assert_eq!(
        resolve_font_family("Inter"),
        FontFamily::Single(FontFamilyName::Named(Cow::Borrowed("Inter")))
    );
}
