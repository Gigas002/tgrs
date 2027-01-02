use tgrs_app::player::Spot;

use super::*;

/// Two pixels that are red, then blue, each for 50 ms.
const GIF: &[u8] = b"GIF89a\x02\0\x01\0\x81\0\0\xff\0\0\0\0\0\0\0\0\0\0\0!\xff\x0bNETSCAPE2.0\
    \x03\x01\0\0\0!\xf9\x04\0\x05\0\0\0,\0\0\0\0\x02\0\x01\0\0\x08\x05\0\x01\0\x08\x08\0!\xf9\x04\
    \x01\x05\0\x02\0,\0\0\0\0\x02\0\x01\0\x81\0\0\xff\0\0\0\0\0\0\0\0\0\x08\x05\0\x01\0\x08\x08\0;";

#[tokio::test]
async fn each_frame_is_another_picture_and_told_of() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cat");
    std::fs::write(&path, GIF).unwrap();
    let news = Arc::<Notify>::default();
    let playing = stage(Arc::clone(&news)).play(&path, (2, 1), Spot::Chat);
    news.notified().await;
    let first = playing.screen().frame().expect("a frame");
    news.notified().await;
    let second = playing.screen().frame().expect("another one");
    assert_ne!(first.id, second.id);
}
