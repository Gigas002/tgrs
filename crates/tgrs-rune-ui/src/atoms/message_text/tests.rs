use super::*;
use crate::tokens::install_for_tests;

fn run(range: Range<usize>) -> StyledRun {
    StyledRun {
        range,
        ..StyledRun::default()
    }
}

#[test]
fn a_run_keeps_its_styles() {
    install_for_tests();
    let styled = StyledRun {
        bold: true,
        italic: true,
        code: true,
        link: true,
        ..run(2..5)
    };
    let span = span(&styled, true, P::text_primary());
    assert_eq!((span.start, span.end), (2, 5));
    assert_eq!(span.weight, Some(600.0));
    assert!(span.italic && span.mono && span.bg.is_some());
    assert_eq!(span.underline, Some(P::accent_text()));
}

#[test]
fn a_hidden_spoiler_has_the_color_of_what_is_behind_it() {
    install_for_tests();
    let hidden = StyledRun {
        spoiler: true,
        link: true,
        ..run(0..3)
    };
    let shown = span(&hidden, true, P::text_primary());
    assert_eq!((shown.bg, shown.color), (None, Some(P::accent_text())));
    let hidden = span(&hidden, false, P::text_primary());
    assert_eq!(hidden.bg, hidden.color);
    assert_eq!(hidden.underline, None);
}

#[test]
fn a_run_that_doesnt_fit_the_text_is_left_out() {
    install_for_tests();
    let runs = [run(0..1), run(0..90)];
    let _ = message_text(&MessageText {
        text: "жук",
        runs: &runs,
        ..MessageText::default()
    });
}
