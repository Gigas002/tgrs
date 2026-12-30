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
        |text| text,
    );
}

#[test]
fn a_text_is_as_wide_as_its_longest_line_and_its_end() {
    install_for_tests();
    fn laid<'a>(text: &'a str, spans: &'a [Span], widest: f32) -> Laid<'a> {
        Laid {
            text,
            spans,
            style: Typeface::message(),
            widest,
        }
    }
    let wide = |text, ends, widest| laid(text, &[], widest).width(ends);
    let alone = |text: &str| laid(text, &[], 900.0).wide(0..text.len());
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
    let both = laid(two, &spans, 900.0).width([0.0, 400.0]);
    assert!(both > alone("and") + 400.0, "{both}");
    assert!(wide("", [5.0, 40.0], 900.0) >= 40.0);
}

#[test]
fn a_part_of_a_text_is_found_in_each_of_its_lines() {
    install_for_tests();
    let laid = Laid {
        text: "one two\nthree",
        spans: &[],
        style: TextStyle::new(10.0, 400.0).lh(12.0),
        widest: 900.0,
    };
    let places = laid.places(&(4..13));
    assert_eq!(places.len(), 2, "{places:?}");
    assert_eq!(places[0], [laid.wide(0..4), 0.0, laid.wide(4..7), 12.0]);
    assert_eq!(places[1], [0.0, 12.0, laid.wide(8..13), 12.0]);
    assert!(laid.places(&(7..8)).is_empty());
}

#[test]
fn a_hidden_spoiler_can_be_a_cloud() {
    install_for_tests();
    let hidden = StyledRun {
        spoiler: true,
        ..run(0..3)
    };
    let shown = |text| {
        let props = MessageText {
            text,
            dust: true,
            ..MessageText::default()
        };
        span(&hidden, &props, P::text_primary())
    };
    let cloud = shown("abc");
    assert_eq!((cloud.bg, cloud.color.unwrap().a), (None, 0.0));
    // Its place isn't known in a text from right to left
    assert_eq!(shown("שלום").bg, Some(P::spoiler()));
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
