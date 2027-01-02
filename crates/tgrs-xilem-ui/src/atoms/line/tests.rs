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

#[test]
fn the_name_of_a_file_is_cut_in_its_middle() {
    let (mut line, mut fonts, mut context) = dots(&["a long report.pdf"]);
    line.leaves_out = Cut::Middle;
    let letter = line.whole((&mut fonts, &mut context)).width() / 17.0;
    let mut cut = |line: &mut LineWidget, letters: f32| {
        line.fit((&mut fonts, &mut context), letters * letter + 0.5);
        let (_, cut) = line.cut.as_ref().expect("not all of it fits");
        (cut.width() / letter).round()
    };
    // "a lo….pdf", and one letter more of its beginning
    assert_eq!(cut(&mut line, 9.0), 9.0);
    assert_eq!(cut(&mut line, 10.0), 10.0);
    // The space before the dots is left out
    assert_eq!(cut(&mut line, 4.0), 3.0);
}

#[test]
fn a_line_that_leaves_nothing_out_is_never_cut() {
    let (mut line, mut fonts, mut context) = dots(&["x"]);
    line.leaves_out = Cut::Nothing;
    let whole = line.whole((&mut fonts, &mut context)).width();
    line.fit((&mut fonts, &mut context), whole / 2.0);
    assert!(line.cut.is_none());
}
