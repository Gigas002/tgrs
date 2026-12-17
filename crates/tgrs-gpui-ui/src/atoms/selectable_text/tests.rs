use super::*;

#[test]
fn word_bounds_selects_surrounding_word() {
    let text = "Hello Telegram Desktop!";
    assert_eq!(&text[word_bounds_at(text, 7)], "Telegram");
    assert_eq!(&text[word_bounds_at(text, 0)], "Hello");
    assert_eq!(&text[word_bounds_at(text, 18)], "Desktop!");
}

#[test]
fn word_bounds_handles_unicode_and_empty() {
    assert_eq!(word_bounds_at("", 0), 0..0);
    let ru = "Привет мир";
    let range = word_bounds_at(ru, 2);
    assert_eq!(&ru[range], "Привет");
}

#[test]
fn slice_runs_for_line_fills_gaps_and_clips_to_line_bounds() {
    let bold = StyledRun {
        range: 6..15,
        bold: true,
        italic: false,
        underline: false,
        strikethrough: false,
        dim: false,
        code: false,
        link: false,
        mention: false,
        spoiler: false,
    };
    let code = StyledRun {
        range: 17..21,
        bold: false,
        italic: false,
        underline: false,
        strikethrough: false,
        dim: false,
        code: true,
        link: false,
        mention: false,
        spoiler: false,
    };
    // First line: 0..10 overlaps bold (6..10)
    let first = slice_runs_for_line(0..10, &[bold.clone(), code.clone()]);
    assert_eq!(first.len(), 2);
    assert_eq!(first[0], (6, None));
    assert_eq!(first[1].0, 4);
    assert!(first[1].1.as_ref().is_some_and(|r| r.bold));

    // Second line: 11..23 covers rest of bold (11..15), plain gap (15..17), code (17..21), tail (21..23)
    let second = slice_runs_for_line(11..23, &[bold, code]);
    let total: usize = second.iter().map(|(l, _)| *l).sum();
    assert_eq!(total, 12);
    assert_eq!(second.len(), 4);
    assert!(second[0].1.as_ref().is_some_and(|r| r.bold));
    assert_eq!(second[1], (2, None));
    assert!(second[2].1.as_ref().is_some_and(|r| r.code));
    assert_eq!(second[3], (2, None));
}
