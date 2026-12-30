use super::*;

#[test]
fn a_field_over_a_line_says_what_it_is_for_beside_what_is_typed() {
    let secret = Look::Secret { reveal: true };
    for look in [Look::Field, secret, Look::Example] {
        assert_eq!(purpose_at(look, true), Some((27.0, 1.0)), "{look:?}");
    }
    assert_eq!(purpose_at(Look::Field, false), Some((6.0, 0.8)));
    assert_eq!(purpose_at(secret, false), Some((6.0, 0.8)));
    // Nobody types over an example
    assert_eq!(purpose_at(Look::Example, false), None);
}

#[test]
fn a_field_is_as_high_as_its_text_needs() {
    Typeface::install(|_| Face::new(None, 14.0, false));
    let form = |text_size| Form {
        underlined: true,
        text_size,
    };
    form(None).install();
    assert_eq!(field_height(), px(27.0 + 24.5 + 6.0));
    assert!(Look::Field.tells_purpose());
    form(Some(px(16.0))).install();
    assert_eq!(field_height(), px(27.0 + 28.0 + 6.0));
    assert_eq!(form_font().size, px(16.0));
}
