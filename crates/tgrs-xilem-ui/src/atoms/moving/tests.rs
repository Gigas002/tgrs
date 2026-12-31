use xilem::{Blob, ImageFormat, peniko::ImageAlphaType, peniko::ImageData};

use super::*;

fn picture(red: u8) -> ImageBrush {
    ImageBrush::new(ImageData {
        data: Blob::from(vec![red, 0, 0, 255]),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::Alpha,
        width: 1,
        height: 1,
    })
}

#[test]
fn frames_come_in_the_place_of_the_still_picture() {
    let (still, first, second) = (picture(1), picture(2), picture(3));
    let (sender, frames) = watch::channel(None);
    assert!(Shown::new(None, None).is_none());
    assert!(Shown::new(None, Some(frames.clone())).is_none(), "not yet");

    let shown = Shown::new(Some(still.clone()), Some(frames.clone())).unwrap();
    assert_eq!(shown.now(), Some(still.clone()));
    for frame in [first, second] {
        sender.send_replace(Some(frame.clone()));
        assert_eq!(shown.now(), Some(frame));
    }
    assert!(Shown::new(None, Some(frames.clone())).is_some());

    // It is the same one whatever it shows now
    assert_eq!(
        shown,
        Shown::new(Some(still.clone()), Some(frames)).unwrap()
    );
    assert_ne!(shown, Shown::from(still.clone()));
    let (_sender, other) = watch::channel(None);
    assert_ne!(shown, Shown::new(Some(still), Some(other)).unwrap());
}
