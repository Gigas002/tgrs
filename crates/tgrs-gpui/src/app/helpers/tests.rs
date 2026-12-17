use super::*;

#[test]
fn fit_media_box_respects_sticker_and_photo_bounds() {
    let (sw, sh) = fit_media_box(512, 512, true);
    assert!(sw <= 180.0 && sh <= 180.0);
    let (pw, ph) = fit_media_box(1920, 1080, false);
    assert!(pw <= 340.0 && ph <= 280.0);
    assert!(pw > ph);
}

#[test]
fn decode_base64_decodes_known_bytes() {
    assert_eq!(
        decode_base64("SGVsbG8=").as_deref(),
        Some(b"Hello".as_slice())
    );
}
