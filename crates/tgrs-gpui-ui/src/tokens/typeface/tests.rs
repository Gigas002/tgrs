use gpui::{Styled, div};

use super::*;

#[test]
fn an_element_without_a_family_keeps_the_one_around_it() {
    let mut plain = div().face(Face::new(None, 12.0, true));
    assert_eq!(plain.text_style().font_family, None);
    assert_eq!(plain.text_style().font_weight, Some(FontWeight::SEMIBOLD));
    let mut own = div().face(Face::new(Some("Serif".into()), 12.0, false));
    assert_eq!(own.text_style().font_family, Some("Serif".into()));
    assert_eq!(own.text_style().font_size, Some(px(12.0).into()));
}

#[test]
fn each_element_has_its_own_font() {
    Typeface::install(|name| Face::new(Some(name.to_owned()), 14.0, false));
    assert_eq!(Typeface::chat_name().family, Some("chat_name".into()));
    Typeface::install(|_| Face::new(None, 20.0, true));
    assert_eq!(Typeface::chat_name(), Face::new(None, 20.0, true));
}
