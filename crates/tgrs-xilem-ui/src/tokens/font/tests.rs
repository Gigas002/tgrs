use super::*;

#[test]
fn other_fonts_replace_the_ones_before() {
    let names = |names: &[&'static str]| {
        let names = names.iter().map(|&n| FontFamilyName::Named(n.into()));
        let any = FontFamilyName::Generic(GenericFamily::SansSerif);
        FontFamily::List(names.chain([any]).collect())
    };
    install_fonts(&["One".into(), "Two".into()]);
    install_fonts(&["Three".into()]);
    assert_eq!(font_family(), names(&["Three"]));
    assert_eq!(own_family(Some("Own")), names(&["Own", "Three"]));
}
