use super::*;
use crate::tokens::install_for_tests;

fn bold(range: Range<usize>) -> StyledRun {
    StyledRun {
        range,
        bold: true,
        ..Default::default()
    }
}

#[test]
fn text_around_the_runs_stays_plain() {
    install_for_tests();
    let props = MessageText {
        text: "one two three",
        runs: &[bold(4..7)],
        ..Default::default()
    };
    let job = job(&props, 100.0);
    assert_eq!(job.text, props.text);
    let fonts: Vec<_> = job.sections.iter().map(|s| &s.format.font_id).collect();
    assert_eq!(fonts.len(), 3);
    assert_eq!(*fonts[1], crate::tokens::bold(Typeface::message()));
    assert_ne!(*fonts[2], crate::tokens::bold(Typeface::message()));
}

#[test]
fn a_run_outside_the_text_is_left_out() {
    install_for_tests();
    let props = MessageText {
        text: "short",
        runs: &[bold(2..90)],
        ..Default::default()
    };
    assert_eq!(job(&props, 100.0).text, "short");
}

#[test]
fn a_hidden_spoiler_has_the_color_of_its_background() {
    install_for_tests();
    let run = StyledRun {
        spoiler: true,
        link: true,
        ..Default::default()
    };
    let hidden = format(Some(&run), &MessageText::default());
    assert_eq!(hidden.color, hidden.background);
    assert_eq!(hidden.underline, Stroke::NONE);
    let shown = MessageText {
        spoilers: true,
        ..Default::default()
    };
    assert_eq!(format(Some(&run), &shown).background, Color32::TRANSPARENT);
}

#[test]
fn a_color_is_for_plain_text_only() {
    install_for_tests();
    let props = MessageText {
        color: Some(Color32::RED),
        ..Default::default()
    };
    let link = StyledRun {
        link: true,
        ..Default::default()
    };
    assert_eq!(format(None, &props).color, Color32::RED);
    assert_eq!(format(Some(&link), &props).color, P::accent_text());
}
