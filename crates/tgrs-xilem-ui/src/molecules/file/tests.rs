use super::*;

#[test]
fn as_many_bars_as_there_is_room_for() {
    // Another size for each
    let sizes = Spacing::new(|name| name.len() as f32);
    // Each takes 2 and 1 after it, but for the last
    let beside = sizes.file_indent + sizes.file_size + sizes.file_gap;
    assert_eq!(most_bars(beside + 299.0, &sizes), 100);
    assert_eq!(most_bars(beside + 298.0, &sizes), 99);
    assert_eq!(most_bars(0.0, &sizes), 1);
}
