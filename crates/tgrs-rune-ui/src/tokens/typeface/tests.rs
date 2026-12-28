use super::*;

#[test]
fn an_element_has_its_font_or_the_apps() {
    Typeface::install(|name| Font {
        family: (name == "sender").then(|| "Inter".to_owned()),
        size: if name == "time" { 9.0 } else { 14.0 },
        bold: name == "chat_name",
    });
    assert_eq!(Typeface::sender().family, Family::Named("Inter"));
    assert_eq!(Typeface::message().family, Family::Sans);
    assert_eq!(Typeface::code().family, Family::Mono);
    assert_eq!(Typeface::time().size, 9.0);
    assert_eq!(Typeface::chat_name().weight, BOLD);
}

#[test]
fn a_family_is_kept_once() {
    let first = kept("Inter".to_owned());
    assert!(std::ptr::eq(first, kept("Inter".to_owned())));
}

#[test]
fn a_name_that_would_be_a_list_is_left_out() {
    Typeface::install(|_| Font {
        family: Some("Inter, Arial".to_owned()),
        size: 14.0,
        bold: false,
    });
    assert_eq!(Typeface::message().family, Family::Sans);
}
