use gpui::{FontId, GlyphId, ShapedGlyph, ShapedRun, WrapBoundary, WrappedLineLayout};

use super::*;
use crate::tokens::Face;

fn run(range: Range<usize>) -> StyledRun {
    StyledRun {
        range,
        ..StyledRun::default()
    }
}

/// `text` with letters 10 wide, in rows of `row` of them.
fn laid(text: &'static str, row: usize) -> Laid {
    let glyphs = text.char_indices().enumerate();
    let glyphs = glyphs.map(|(at, (index, _))| ShapedGlyph {
        id: GlyphId(0),
        position: point(px(10.0) * at as f32, px(0.0)),
        index,
        is_emoji: false,
    });
    let count = text.chars().count();
    let layout = LineLayout {
        width: px(10.0) * count as f32,
        runs: vec![ShapedRun {
            font_id: FontId(0),
            glyphs: gpui::ShapedGlyphs::from_vec(glyphs.collect()),
        }],
        len: text.len(),
        ..LineLayout::default()
    };
    let ends = (row..count).step_by(row);
    let mut line = WrappedLine::default();
    *line = Arc::new(WrappedLineLayout {
        unwrapped_layout: Arc::new(layout),
        wrap_boundaries: ends
            .map(|glyph_ix| WrapBoundary {
                run_ix: 0,
                glyph_ix,
            })
            .collect(),
        wrap_width: None,
    });
    Laid {
        text: text.into(),
        lines: vec![Line::wrapped(0, line)],
        line_height: px(20.0),
    }
}

#[test]
fn a_line_is_cut_where_its_look_changes() {
    let runs = [run(6..15), run(17..21)];
    let cut = |line| -> Vec<_> {
        let pieces = pieces(line, runs.iter()).into_iter();
        pieces.map(|(len, run)| (len, run.is_some())).collect()
    };
    assert_eq!(cut(0..10), [(6, false), (4, true)]);
    assert_eq!(cut(11..23), [(4, true), (2, false), (4, true), (2, false)]);
    assert_eq!(cut(3..3), []);
}

#[test]
fn a_run_that_is_not_in_the_text_is_left_out() {
    let text = MessageText {
        text: "hi😀bye".into(),
        runs: [run(0..2), run(3..5), run(5..99)].into(),
        ..MessageText::default()
    };
    assert_eq!(text.runs().count(), 1);
}

#[test]
fn what_is_hidden_can_not_be_read() {
    P::install(|name| {
        if name == "message.spoiler" {
            0x1122_33ff
        } else {
            0xffff_ffff
        }
    });
    Typeface::install(|_| Face::new(None, 14.0, false));
    let hidden = StyledRun {
        spoiler: true,
        link: true,
        strikethrough: true,
        ..run(0..5)
    };
    let look = |dust, text: &'static str| {
        let text = MessageText {
            text: text.into(),
            dust,
            ..MessageText::default()
        };
        let run = text.text_run(&gpui::font("a"), 5, Some(&hidden));
        assert_eq!((run.underline, run.strikethrough), (None, None));
        (run.color.a, run.background_color == Some(run.color))
    };
    assert_eq!(look(false, "abcde"), (1.0, true));
    assert_eq!(look(true, "abcde"), (0.0, false));
    // Where it is isn't known for these: a cloud could be beside it
    assert_eq!(look(true, "אבגדה"), (1.0, true));
}

#[test]
fn a_row_ends_where_a_word_does() {
    let fits = |text: &str, room: usize, may| fitting(text, room, |end| end <= room, may);
    assert_eq!(fits("one two three", 9, false), 8);
    // The space after a word needs no room
    assert_eq!(fits("one two  three", 7, false), 9);
    assert_eq!(fits("well-known", 7, false), 5);
    assert_eq!(fits("longword", 4, false), 4);
    // It can begin the next row instead
    assert_eq!(fits("longword", 4, true), 0);
    assert_eq!(fits("я", 0, false), 2);
    // These have no spaces between words, but signs that don't begin a row
    assert_eq!(fits("日本語", 7, false), 6);
    assert_eq!(fits("日本。", 6, false), 3);
    assert_eq!(fits("", 0, false), 0);
}

#[test]
fn a_part_of_the_text_is_where_its_letters_are() {
    let text = laid("abcdefgh", 3);
    let places = text.places(&(1..7)).into_iter();
    let places: Vec<_> = places
        .map(|at| [at.left(), at.top(), at.right(), at.bottom()].map(f32::from))
        .collect();
    let rows = [
        [10.0, 0.0, 30.0, 20.0],
        [0.0, 20.0, 30.0, 40.0],
        [0.0, 40.0, 10.0, 60.0],
    ];
    assert_eq!(places, rows);
    assert_eq!(text.places(&(2..2)), []);
    assert_eq!(text.height(), px(60.0));

    let nearest = |x: f32, y: f32| text.nearest(point(px(x), px(y)));
    assert_eq!(nearest(11.0, 25.0), 4);
    assert_eq!(nearest(-5.0, -5.0), 0);
    assert_eq!(nearest(500.0, 25.0), 6);
    assert_eq!(nearest(500.0, 500.0), 8);
}

#[test]
fn the_time_is_in_the_last_row_if_there_is_room() {
    let text = laid("abcdefgh", 3);
    let end = |width: f32| Some((px(5.0), size(px(width), px(12.0))));
    // As wide as the longest row, which isn't the last one
    assert_eq!(sized(&text, px(100.0), None), size(px(30.0), px(60.0)));
    assert_eq!(sized(&text, px(100.0), end(4.0)), size(px(30.0), px(60.0)));
    assert_eq!(sized(&text, px(100.0), end(40.0)), size(px(65.0), px(60.0)));
    assert_eq!(sized(&text, px(50.0), end(40.0)), size(px(40.0), px(72.0)));
}

#[test]
fn a_text_of_two_lines_is_not_a_wrapped_one() {
    let mut text = laid("abcdefgh", 8);
    text.lines.extend(laid("abc", 8).lines);
    assert_eq!((text.rows(), text.is_wrapped()), (2, false));
    assert!(laid("abcdefgh", 3).is_wrapped());
}
