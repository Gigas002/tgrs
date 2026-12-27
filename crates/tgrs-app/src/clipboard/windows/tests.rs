use super::*;

#[test]
fn registered_formats_have_the_mime_type_of_their_name() {
    assert_eq!(mime_type("PNG").as_deref(), Some("image/png"));
    assert_eq!(mime_type("JFIF").as_deref(), Some("image/jpeg"));
    assert_eq!(mime_type("image/webp").as_deref(), Some("image/webp"));
    assert_eq!(mime_type("HTML Format"), None);
}

#[test]
fn copied_files_are_a_uri_list_that_reads_back() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("100% фото #1.png");
    std::fs::write(&file, b"x").unwrap();
    let list = uri_list(std::slice::from_ref(&file));
    assert_eq!(crate::attachment::uri_list_files(&list), Some(vec![file]));
}

#[cfg(any(feature = "jxl", feature = "media-preview"))]
#[test]
fn a_bitmap_is_a_png_with_the_same_pixels() {
    let image = image::RgbImage::from_fn(3, 2, |x, y| image::Rgb([x as u8 * 80, y as u8 * 200, 7]));
    let mut bmp = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bmp, image::ImageFormat::Bmp).unwrap();
    let png = png(bmp.get_ref()).unwrap();
    assert_eq!(image::guess_format(&png).unwrap(), image::ImageFormat::Png);
    assert_eq!(image::load_from_memory(&png).unwrap().to_rgb8(), image);
}

#[cfg(any(feature = "jxl", feature = "media-preview"))]
#[test]
fn a_bitmap_is_offered_only_without_another_image() {
    let bitmap = (formats::CF_BITMAP, "image/png".to_owned());
    assert_eq!(with_bitmap(Vec::new(), true), [bitmap]);
    assert!(with_bitmap(Vec::new(), false).is_empty());
    let jpeg = vec![(50_000, "image/jpeg".to_owned())];
    assert_eq!(with_bitmap(jpeg.clone(), true), jpeg);
}
