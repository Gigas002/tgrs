use super::fit_media_box;

#[test]
fn fit_media_box_scales_photos_and_stickers_within_bounds() {
    let (w, h) = fit_media_box(1920, 1080, false);
    assert!((w - 340.0).abs() < 0.01);
    assert!(h <= 280.0 && h > 180.0);

    let (sw, sh) = fit_media_box(512, 512, true);
    assert!((sw - 180.0).abs() < 0.01);
    assert!((sh - 180.0).abs() < 0.01);

    assert_eq!(fit_media_box(0, 0, false), (260.0, 190.0));
    assert_eq!(fit_media_box(-1, 100, true), (160.0, 160.0));
}
