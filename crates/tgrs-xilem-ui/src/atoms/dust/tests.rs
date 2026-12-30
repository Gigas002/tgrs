use super::*;

/// The most a layer may jump from one end of its life to the other.
const NONE: f64 = 0.01;

#[test]
fn a_dot_comes_and_goes_without_a_jump() {
    let (gone, end) = life(0.5 - 1e-6);
    assert!(gone < NONE && end > 1.0 - NONE);
    let (coming, start) = life(0.5);
    assert!(coming < NONE && start < NONE - 1.0);
    let (seen, middle) = life(1.0 - 1e-6);
    assert!(seen > 1.0 - NONE && middle.abs() < NONE);
}

#[test]
fn a_cloud_has_the_same_dots_each_time_and_not_too_many() {
    let size = Size::new(100.0, 20.0);
    let cloud: Vec<Rect> = dots(size, 3).collect();
    assert_eq!(cloud.len(), 100);
    assert!(dots(size, 3).eq(cloud.iter().copied()));
    assert!(!dots(size, 4).eq(cloud.iter().copied()));
    assert!(
        cloud
            .iter()
            .all(|dot| size.to_rect().contains(dot.origin()))
    );
    assert_eq!(dots(Size::new(1e4, 1e4), 0).count(), MOST as usize);
}
