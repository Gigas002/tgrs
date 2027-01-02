use image::{DynamicImage, ImageFormat, Rgb, RgbImage, RgbaImage};

use super::*;

/// A picture 40 wide and 20 high, black at the left and white at the right, in base64.
fn halves() -> String {
    let picture = RgbImage::from_fn(40, 20, |x, _| Rgb([if x < 20 { 0 } else { 255 }; 3]));
    in_base64(&picture.into())
}

fn in_base64(picture: &DynamicImage) -> String {
    const DIGITS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut file = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut file, ImageFormat::Png).unwrap();
    let of = |three: &[u8]| {
        let mut bytes = [0; 4];
        bytes[1..=three.len()].copy_from_slice(three);
        let bits = u32::from_be_bytes(bytes);
        let digits = [18, 12, 6, 0].map(|by| DIGITS[(bits >> by & 63) as usize] as char);
        digits.into_iter().take(three.len() + 1).collect::<String>()
    };
    file.into_inner().chunks(3).map(of).collect()
}

/// The brightness in the middle of it at each of these parts of its width.
fn brightness(file: &[u8], at: [f32; 4]) -> [u8; 4] {
    let picture = image::load_from_memory(file).unwrap().into_rgb8();
    assert_eq!(picture.dimensions(), (160, 80));
    at.map(|part| picture.get_pixel((part * 160.0) as u32, 40).0[0])
}

#[test]
fn a_tiny_picture_is_larger_and_blurred_if_asked_for() {
    let at = [0.1, 0.45, 0.55, 0.9];
    let [left, near, past, right] = brightness(&enlarged(&halves(), false).unwrap(), at);
    assert!(left < 5 && near < 5 && past > 250 && right > 250);
    let [left, near, past, right] = brightness(&enlarged(&halves(), true).unwrap(), at);
    assert!(left < 5 && right > 250, "only what is around the edge");
    assert!((20..100).contains(&near) && (155..235).contains(&past));
}

#[test]
fn what_is_no_picture_is_as_it_came() {
    assert_eq!(enlarged("aGk=", true), Some(b"hi".to_vec()));
    assert_eq!(enlarged("-", true), None);
}

#[test]
fn what_can_be_seen_through_still_can() {
    let sticker = in_base64(&RgbaImage::new(2, 1).into());
    assert_eq!(enlarged(&sticker, true), decode_base64(&sticker));
}
