use super::*;

#[test]
fn dots_come_drift_and_go() {
    let near =
        |(a, b): (f32, f32), (c, d): (f32, f32)| (a - c).abs() < 0.001 && (b - d).abs() < 0.001;
    assert!(near(life(0.0), (1.0, 0.0)));
    assert!(near(life(1.0 / 6.0), (1.0, 1.0 / 3.0)));
    // Unseen while they go back to where they come from
    assert!(near(life(0.4999), (0.0, 1.0)));
    assert!(near(life(0.5), (0.0, -1.0)));
    assert!(near(life(0.9999), (1.0, 0.0)));
}

#[test]
fn a_cloud_is_the_same_each_time_and_not_too_many_dots() {
    let cloud: Vec<_> = dots(100.0, 20.0, 1).collect();
    assert_eq!(cloud, dots(100.0, 20.0, 1).collect::<Vec<_>>());
    assert_ne!(cloud, dots(100.0, 20.0, 2).collect::<Vec<_>>());
    assert_eq!(cloud.len(), 100);
    let inside = |[x, y, _]: &[f32; 3]| (0.0..100.0).contains(x) && (0.0..20.0).contains(y);
    assert!(cloud.iter().all(inside));
    assert_eq!(dots(1e4, 1e4, 1).count(), 1000);
    assert_eq!(dots(0.0, -1.0, 1).count(), 0);
}
