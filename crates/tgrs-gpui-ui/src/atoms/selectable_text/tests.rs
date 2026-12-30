use super::*;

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

#[test]
fn inline_and_block_code_use_code_font_size() {
    NightPalette::install(|_| 0);
    let size = |name: &str| if name == "code" { 10.0 } else { 20.0 };
    Typeface::install(|name| Face::new(None, size(name), false));
    let code = |range| StyledRun {
        range,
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
    let color = Hsla::default();
    let text = SelectableText::new("text", "run ls\nls -l\nplain", color, color)
        .styled_runs(vec![code(4..6), code(7..12)]);
    assert_eq!(text.run_font_size(false), px(20.0));
    assert_eq!(text.run_font_size(true), px(10.0));
    // Mixed inline-code paragraph triggers per-span shaping at `[fonts.code]` size.
    assert!(text.needs_mixed_shaping(0..6));
    // Whole-line code block uses the uniform-size fast path at `[fonts.code]` size.
    assert!(!text.needs_mixed_shaping(7..12));
    assert_eq!(text.line_size(7..12), px(10.0));
    // Plain paragraph uses the uniform-size fast path at body size.
    assert!(!text.needs_mixed_shaping(13..18));
    assert_eq!(text.line_size(13..18), px(20.0));
}

#[test]
fn safe_slice_handles_mid_utf8_and_out_of_bounds_ranges() {
    let s = "hi😀bye";
    // Mid-emoji byte offsets (emoji is bytes 2..6) must clamp instead of panicking.
    assert_eq!(safe_slice(s, 3, 5), "😀");
    assert_eq!(safe_slice(s, 0, 999), s);
    assert_eq!(safe_slice(s, 999, 1005), "");
    assert_eq!(safe_slice(s, 6, 2), "");
}
