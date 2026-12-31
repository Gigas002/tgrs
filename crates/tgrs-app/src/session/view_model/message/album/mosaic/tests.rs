use super::super::{Room, tests::spots, tiles};
use crate::theme::chat::Albums;

const WIDE: (i32, i32) = (1280, 720);
const NARROW: (i32, i32) = (720, 1280);
const SQUARE: (i32, i32) = (1000, 1000);

fn placed(sizes: &[(i32, i32)], bubble: f32) -> Vec<[f32; 4]> {
    let room = Room {
        widest: 430.0,
        bubble,
        gap: 4.0,
    };
    spots(&tiles(sizes, Albums::Mosaic, room))
}

/// The numbers are those of Telegram Desktop's own `Ui::LayoutMediaGroup`, with
/// `historyGroupWidthMax`, `historyGroupWidthMin` and `historyGroupSkip`.
#[test]
fn the_tiles_are_where_telegram_desktop_has_them() {
    let cases: [(&[_], &[[f32; 4]]); 9] = [
        // Under each other
        (
            &[WIDE, (1600, 900)],
            &[[0., 0., 430., 213.], [0., 217., 430., 213.]],
        ),
        // Beside each other, equally wide and not
        (
            &[SQUARE, SQUARE],
            &[[0., 0., 213., 213.], [217., 0., 213., 213.]],
        ),
        (
            &[WIDE, NARROW],
            &[[0., 0., 256., 144.], [260., 0., 170., 144.]],
        ),
        // One beside two
        (
            &[NARROW, SQUARE, WIDE],
            &[
                [0., 0., 213., 430.],
                [217., 0., 213., 273.],
                [217., 277., 213., 153.],
            ],
        ),
        // One over two
        (
            &[WIDE, SQUARE, NARROW],
            &[
                [0., 0., 430., 242.],
                [0., 246., 213., 184.],
                [217., 246., 213., 184.],
            ],
        ),
        // One over three
        (
            &[WIDE, SQUARE, SQUARE, NARROW],
            &[
                [0., 0., 430., 242.],
                [0., 246., 165., 165.],
                [169., 246., 118., 165.],
                [291., 246., 139., 165.],
            ],
        ),
        // One beside three
        (
            &[SQUARE, WIDE, WIDE, SQUARE],
            &[
                [0., 0., 256., 430.],
                [260., 0., 170., 112.],
                [260., 116., 170., 112.],
                [260., 232., 170., 198.],
            ],
        ),
        // In lines: one is too wide for the others, or there are more than four
        (
            &[(2400, 800), WIDE, WIDE],
            &[
                [0., 0., 430., 156.],
                [0., 160., 430., 242.],
                [0., 406., 430., 242.],
            ],
        ),
        (
            &[WIDE, NARROW, SQUARE, WIDE, NARROW],
            &[
                [0., 0., 430., 242.],
                [0., 246., 213., 213.],
                [217., 246., 213., 213.],
                [0., 463., 273., 153.],
                [277., 463., 153., 153.],
            ],
        ),
    ];
    for (sizes, places) in cases {
        assert_eq!(placed(sizes, 430.0), places, "{sizes:?}");
    }
}

#[test]
fn a_narrow_window_makes_all_of_them_smaller() {
    let places = placed(&[NARROW, SQUARE, WIDE], 250.0);
    let expected = [
        [0., 0., 124., 250.],
        [126., 0., 124., 159.],
        [126., 161., 124., 89.],
    ];
    assert_eq!(places, expected);
}

#[test]
fn ten_narrow_pictures_have_four_in_the_middle_line() {
    let places = placed(&[NARROW; 10], 430.0);
    let tops: Vec<_> = places.iter().map(|place| place[1]).collect();
    let lines = [0., 0., 0., 215., 215., 215., 215., 376., 376., 376.];
    assert_eq!(tops, lines);
}

/// Pictures whose size isn't known, and more of them than Telegram has in an album.
#[test]
fn whatever_comes_has_a_place() {
    assert_eq!(placed(&[(0, 0); 3], 430.0).len(), 3);
    assert_eq!(placed(&[(-5, 7), (1, i32::MAX)], 430.0).len(), 2);
    assert_eq!(placed(&[WIDE; 13], 430.0).len(), 13);
    assert_eq!(placed(&[(1, i32::MAX); 12], 430.0).len(), 12);
}
