use super::*;

#[test]
fn compact_spacing_is_tighter_than_normal() {
    let normal = Spacing::new(false);
    let compact = Spacing::new(true);
    assert!(compact.md < normal.md);
    assert!(compact.sm < normal.sm);
}

#[test]
fn typography_scales_from_base() {
    let t = Typography::from_base(16.0);
    assert!(t.micro < t.small);
    assert!(t.small < t.body);
    assert!(t.body < t.heading);
    assert!(t.heading < t.title);
}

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
