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
    let shown = MessageText {
        spoilers: true,
        ..MessageText::default()
    };
    let span = super::span(&styled, &shown, P::text_primary());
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
    let props = MessageText::default();
    let all = MessageText {
        spoilers: true,
        ..MessageText::default()
    };
    let shown = span(&hidden, &all, P::text_primary());
    assert_eq!((shown.bg, shown.color), (None, Some(P::accent_text())));
    let hidden = span(&hidden, &props, P::text_primary());
    assert_eq!(hidden.bg, hidden.color);
    assert_eq!(hidden.underline, None);
}

#[test]
fn a_run_that_doesnt_fit_the_text_is_left_out() {
    install_for_tests();
    let runs = [run(0..1), run(0..90)];
    let _ = message_text(
        &MessageText {
            text: "жук",
            runs: &runs,
            ..MessageText::default()
        },
        None,
    );
}

#[test]
fn a_text_is_as_wide_as_its_longest_line_and_its_end() {
    install_for_tests();
    let style = Typeface::message();
    let wide = |text: &str, ends, widest| width(text, &[], style, ends, widest);
    let alone = |text: &str| measure_with(text, &[], style, None, RichLayoutOptions::default()).0;
    let line = alone("one line");
    assert_eq!(wide("one line", [0.0; 2], 900.0), line.ceil());
    assert_eq!(wide("one line", [5.0, 40.0], 900.0), (line + 45.0).ceil());
    // No room for the end there: it is in a line of its own
    assert_eq!(wide("one line", [5.0, 40.0], line + 40.0), line.ceil());
    // The longest line is another one than the last
    let two = "a long first line\nand";
    assert_eq!(
        wide(two, [5.0, 4.0], 900.0),
        alone("a long first line").ceil()
    );
    let bold = StyledRun {
        bold: true,
        ..run(18..21)
    };
    let spans = [span(&bold, &MessageText::default(), P::text_primary())];
    let both = width(two, &spans, style, [0.0, 400.0], 900.0);
    assert!(both > alone("and") + 400.0, "{both}");
    assert!(wide("", [5.0, 40.0], 900.0) >= 40.0);
}

#[test]
fn a_theme_draws_links_without_a_line() {
    install_for_tests();
    let link = StyledRun {
        link: true,
        ..run(0..3)
    };
    let props = MessageText {
        outgoing: true,
        plain_links: true,
        ..MessageText::default()
    };
    let drawn = span(&link, &props, P::text_primary());
    assert_eq!((drawn.color, drawn.underline), (Some(P::link_out()), None));
    let underlined = StyledRun {
        underline: true,
        ..link
    };
    let drawn = span(&underlined, &props, P::text_primary());
    assert_eq!(drawn.underline, Some(P::link_out()));
}
