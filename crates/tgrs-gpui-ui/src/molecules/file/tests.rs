use super::*;

#[test]
fn as_many_bars_as_there_is_room_for() {
    // Another size for each
    Size::install(|name| name.len() as f32);
    // Each takes 2 and 1 after it, but for the last
    let beside = Size::file_indent() + Size::file_size() + Size::file_gap();
    assert_eq!(most_bars(beside + px(299.0)), 100);
    assert_eq!(most_bars(beside + px(298.0)), 99);
    assert_eq!(most_bars(px(0.0)), 1);
}
