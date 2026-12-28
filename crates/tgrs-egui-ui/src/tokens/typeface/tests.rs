use super::*;

fn install(family: Option<&str>, bold: bool) {
    Typeface::install(|_| Font {
        family: family.map(str::to_owned),
        size: 12.0,
        bold,
    });
}

#[test]
fn an_element_without_a_family_has_the_apps() {
    install(None, false);
    assert_eq!(Typeface::time(), FontId::proportional(12.0));
    assert_eq!(Typeface::code(), FontId::monospace(12.0));
    install(None, true);
    let strong = FontId::new(12.0, FontFamily::Name(BOLD.into()));
    assert_eq!(Typeface::time(), strong);
    assert_eq!(bold(FontId::proportional(12.0)), strong);
    assert_eq!(bold(strong.clone()), strong);
}

#[test]
fn a_family_has_a_bold_font_too() {
    install(Some("Inter"), true);
    let strong = Typeface::time();
    install(Some("Inter"), false);
    assert_ne!(Typeface::time(), strong);
    assert_eq!(bold(Typeface::time()), strong);
}
