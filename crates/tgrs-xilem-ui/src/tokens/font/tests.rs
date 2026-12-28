use super::*;

#[test]
fn other_fonts_replace_the_ones_before() {
    install_fonts(&["One".into(), "Two".into()], "Mono");
    install_fonts(&["Three".into()], "Code");
    let any = FontFamilyName::Generic(GenericFamily::SansSerif);
    assert_eq!(
        font_family(),
        FontFamily::List(vec![named("Three"), any].into())
    );
    let any = FontFamilyName::Generic(GenericFamily::Monospace);
    assert_eq!(
        code_family(),
        FontFamily::List(vec![named("Code"), named("Three"), any].into())
    );
}
