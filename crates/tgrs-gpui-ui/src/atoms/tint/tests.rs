use gpui::rgba;

use super::*;
use crate::atoms::picture::of_pixels;

/// Half of a blue over white, and nothing where nothing is seen.
#[test]
fn a_color_is_over_what_is_seen_of_a_picture() {
    let pixels = vec![255, 255, 255, 255, 0, 0, 0, 0, 200, 100, 0, 128];
    let picture = of_pixels(3, 1, pixels).unwrap();
    let blue = rgba(0x0000_ff80);
    let made = tinted(&picture, blue);
    let pixels = made.as_bytes(0).unwrap();
    assert_eq!(pixels[..4], [255, 127, 127, 255]);
    assert_eq!(pixels[7], 0);
    assert_eq!(pixels[8..], [128, 50, 100, 128]);
}

#[test]
fn a_picture_is_made_once_and_forgotten_with_what_it_is_of() {
    let picture = |grey| of_pixels(1, 1, vec![grey; 4]).unwrap();
    let (tints, still) = (Tints::default(), picture(1));
    let [blue, red] = [0x0000_ff80, 0xff00_0080].map(rgba);
    let made = tints.picture(&still, blue);
    assert!(Arc::ptr_eq(&made, &tints.picture(&still, blue)));
    assert!(!Arc::ptr_eq(&made, &tints.picture(&still, red)));
    // Frames come one after the other
    for grey in 2..100 {
        tints.picture(&picture(grey), blue);
    }
    assert_eq!(tints.0.borrow().len(), 3);
    let others: Vec<_> = (0..50).map(picture).collect();
    for other in &others {
        tints.picture(other, blue);
    }
    assert_eq!(tints.0.borrow().len(), KEPT);
}
