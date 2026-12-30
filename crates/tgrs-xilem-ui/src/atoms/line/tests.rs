use super::*;
use crate::test_support;

/// A line of dots, and what they are shaped with.
fn dots(parts: &[&str]) -> (LineWidget, FontContext, LayoutContext<BrushIndex>) {
    let (face, fonts, context) = test_support::dots(20.0);
    let parts = parts.iter().map(|part| Part::new(*part, Color::WHITE));
    (LineWidget::new(parts.collect(), face), fonts, context)
}

#[test]
fn a_text_is_cut_where_it_does_not_fit() {
    let (mut line, mut fonts, mut context) = dots(&["Ann: ", "good morning"]);
    let whole = line.whole((&mut fonts, &mut context)).width();
    line.fit((&mut fonts, &mut context), whole);
    assert!(line.cut.is_none());

    let of = whole / 2.0;
    line.fit((&mut fonts, &mut context), of);
    let (_, cut) = line.cut.as_ref().expect("half of it doesn't fit");
    let letter = whole / 17.0;
    assert!(cut.width() <= of && cut.width() > of - 2.0 * letter);
    assert_eq!(cut.height(), 25.0);

    line.fit((&mut fonts, &mut context), whole + 1.0);
    assert!(line.cut.is_none());
}

#[test]
fn nothing_but_dots_stay_where_there_is_no_room() {
    let (mut line, mut fonts, mut context) = dots(&["", "hello"]);
    line.fit((&mut fonts, &mut context), 1.0);
    let (_, cut) = line.cut.as_ref().unwrap();
    let letter = line.whole.as_ref().unwrap().width() / 5.0;
    assert_eq!(cut.width(), letter);
}
