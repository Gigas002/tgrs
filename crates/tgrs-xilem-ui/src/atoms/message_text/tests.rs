use super::*;
use crate::test_support::{dots, theme};

/// A text of dots in lines 20 high, what they are shaped with, and how wide one is.
fn laid(
    text: &str,
    fit: bool,
) -> (
    MessageTextWidget,
    FontContext,
    LayoutContext<BrushIndex>,
    f64,
) {
    let (face, mut fonts, mut context) = dots(20.0);
    let content = MessageText {
        text: text.into(),
        runs: Vec::new(),
        selection: None,
    };
    let look = Look::new(face.in_lines(20.0), Color::WHITE, &theme());
    let widget = |content| MessageTextWidget::new(content, Look { fit, ..look });
    let mut one = widget(MessageText {
        text: "a".into(),
        ..content.clone()
    });
    let letter = one.wrap((&mut fonts, &mut context), None).width();
    (widget(content), fonts, context, letter.into())
}

#[test]
fn the_time_is_in_the_last_row_if_there_is_room() {
    let (mut text, mut fonts, mut context, letter) = laid("abcdef ab", true);
    let mut sized = |width: f64, end: Option<f64>| {
        let end = end.map(|end| Size::new(end * letter, 12.0));
        let width = Some((width * letter) as f32);
        let size = text.size((&mut fonts, &mut context), width, end);
        (size.width / letter, size.height)
    };
    let near = |(width, height): (f64, f64), letters: f64, high: f64| {
        assert_eq!(height, high);
        // It is a whole number of pixels
        assert!(
            (0.0..1.0 / letter + 0.01).contains(&(width - letters)),
            "{width}"
        );
    };
    // As wide as the longest row, which isn't the last one
    near(sized(8.0, None), 6.0, 40.0);
    near(sized(8.0, Some(2.0)), 6.0, 40.0);
    near(sized(8.0, Some(5.0)), 7.0, 40.0);
    near(sized(8.0, Some(7.0)), 7.0, 52.0);
}

/// Regression: a bubble of two short lines was as wide as it may be.
#[test]
fn a_text_of_two_lines_is_not_a_wrapped_one() {
    let width = |text: &str, letters: f64| {
        let (mut text, mut fonts, mut context, letter) = laid(text, false);
        let width = (letters * letter) as f32;
        let size = text.size((&mut fonts, &mut context), Some(width), None);
        (size.width / letter, f64::from(width) / letter)
    };
    let (short, widest) = width("ab\nabc", 5.0);
    assert!(short < 4.0 && widest > 4.9);
    let (wrapped, widest) = width("abc abc", 5.0);
    assert_eq!(wrapped, widest);
}

#[test]
fn what_is_hidden_can_not_be_read() {
    let run = StyledRun {
        range: 0..3,
        link: true,
        code: true,
        strikethrough: true,
        color: Some(Color::WHITE),
        hidden: true,
        ..StyledRun::default()
    };
    let look = Look::of_message(true, &theme());
    let shown = styles(&run, OWN, &look);
    assert_eq!(shown[0], StyleProperty::Brush(BrushIndex(HIDDEN)));
    let lines = |styles: &[StyleProperty]| {
        let line = |style: &&StyleProperty| {
            matches!(
                style,
                StyleProperty::Underline(true) | StyleProperty::Strikethrough(true)
            )
        };
        styles.iter().filter(line).count()
    };
    assert_eq!(lines(&shown), 0);
    let shown = styles(
        &StyledRun {
            hidden: false,
            ..run
        },
        OWN,
        &look,
    );
    assert_eq!(shown[0], StyleProperty::Brush(BrushIndex(OWN)));
    assert_eq!(lines(&shown), 2);
}

#[test]
fn a_theme_says_how_links_look() {
    let run = StyledRun {
        link: true,
        ..StyledRun::default()
    };
    let look = Look::of_message(false, &theme());
    let underlined = |look: &Look| {
        let styles = styles(&run, OWN, look);
        assert_eq!(styles[0], StyleProperty::Brush(BrushIndex(LINK)));
        styles.contains(&StyleProperty::Underline(true))
    };
    assert!(underlined(&look));
    let plain = Look {
        plain_links: true,
        ..look
    };
    assert!(!underlined(&plain));
}

#[test]
fn clouds_over_spoilers_stand_still_where_nothing_is_to_move() {
    let moves = |still, dust| {
        let hidden = StyledRun {
            range: 0..2,
            hidden: true,
            ..StyledRun::default()
        };
        let mut theme = theme();
        theme.motion.still = still;
        let look = Look::new(theme.faces.message, Color::WHITE, &theme);
        let look = Look { dust, ..look };
        still_text::<()>("ab", vec![hidden], look).has_clouds()
    };
    assert!(moves(false, true));
    assert!(!moves(true, true));
    assert!(!moves(false, false));
}
