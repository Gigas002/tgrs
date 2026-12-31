use tgrs_xilem_ui::tokens::font::DOTS_FILE;
use xilem::masonry::kurbo::Point;

use super::*;
use crate::test_support::PICTURES;

fn font(file: &'static [u8]) -> FontData {
    FontData::new(Blob::new(Arc::new(file)), 0)
}

/// The picture of `glyph` where one em is `size` pixels: its width, its pixels, and its left
/// top and right bottom in ems.
fn picture(glyph: u32, size: f64) -> (u32, Vec<[u8; 4]>, [Point; 2]) {
    let mut signs = Signs::default();
    let Sign::Picture { image, place } = signs.sign(&font(PICTURES), glyph, size) else {
        panic!("{glyph} isn't a picture");
    };
    assert_eq!(image.alpha_type, ImageAlphaType::AlphaPremultiplied);
    let corner = Point::new(image.width.into(), image.height.into());
    let pixels = image.data.as_ref().as_chunks().0.to_vec();
    (image.width, pixels, [*place * Point::ZERO, *place * corner])
}

#[test]
fn a_font_of_pictures_is_known() {
    let mut signs = Signs::default();
    assert!(signs.are_in(&font(PICTURES)));
    assert!(!signs.are_in(&font(DOTS_FILE)));
    assert!(!signs.are_in(&font(b"not a font")));
}

#[test]
fn a_picture_is_where_the_font_says() {
    let (width, pixels, [from, to]) = picture(2, 64.0);
    assert_eq!((width, pixels.len()), (64, 64 * 64));
    assert_eq!((pixels[31], pixels[32]), ([255, 0, 0, 255], [0; 4]));
    // 8 pixels after the start of the sign and 48 over its line, of 64 in an em
    assert_eq!(from, Point::new(0.125, -0.75));
    assert_eq!(to, Point::new(1.125, 0.25));
}

#[test]
fn a_picture_is_at_most_twice_as_large_as_it_is_seen() {
    for (size, wide) in [(200.0, 64), (33.0, 64), (32.0, 32), (17.0, 32), (14.0, 16)] {
        let (width, pixels, place) = picture(2, size);
        assert_eq!(width, wide, "{size}");
        let middle = width as usize / 2;
        let row = &pixels[..width as usize];
        assert!(row[..middle].iter().all(|pixel| *pixel == [255, 0, 0, 255]));
        assert!(row[middle..].iter().all(|pixel| *pixel == [0; 4]));
        assert_eq!(place, [Point::new(0.125, -0.75), Point::new(1.125, 0.25)]);
    }
}

#[test]
fn halves_are_the_middle_of_four_pixels() {
    let pixels = Pixels {
        all: vec![[100; 4], [200; 4], [40; 4], [0; 4], [0; 4], [80; 4]],
        width: 3,
    };
    let halved = pixels.halved();
    assert_eq!((halved.width, halved.all), (2, vec![[75; 4], [30; 4]]));
}

#[test]
fn a_picture_in_shades_of_gray_is_read_too() {
    let (_, pixels, _) = picture(3, 64.0);
    assert!(pixels.iter().all(|pixel| *pixel == [128, 128, 128, 255]));
}

#[test]
fn signs_that_are_no_pictures_are_told_from_broken_ones() {
    let mut signs = Signs::default();
    let font = font(PICTURES);
    assert!(matches!(signs.sign(&font, 1, 16.0), Sign::Outline));
    assert!(matches!(signs.sign(&font, 4, 16.0), Sign::Broken));
    assert!(matches!(signs.sign(&font, 999, 16.0), Sign::Outline));
}

#[test]
fn only_so_many_signs_are_kept() {
    let mut signs = Signs::default();
    let font = font(PICTURES);
    for glyph in 0..KEPT as u32 + 10 {
        signs.sign(&font, glyph, 16.0);
    }
    assert!(signs.signs.len() <= KEPT);
}
