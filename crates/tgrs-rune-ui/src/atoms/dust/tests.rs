use super::*;

#[test]
fn the_dots_stay_where_they_are_in_the_next_frame() {
    let of = |seed, size: f32| dots(size, 18.0, seed, Color::WHITE);
    assert_eq!(of(1, 100.0), of(1, 100.0));
    assert_ne!(of(1, 100.0), of(2, 100.0));
    assert!(of(1, 0.0).is_empty());
}

#[test]
fn a_life_ends_as_it_begins() {
    for life in LAYERS {
        let (first, last) = (life[0], life[life.len() - 1]);
        assert_eq!((first.opacity, first.translate), (1.0, [0.0; 2]));
        assert_eq!((last.opacity, last.translate), (1.0, [0.0; 2]));
        assert_eq!(last.at, LIFE);
        // Where a dot jumps back nobody sees it
        assert_eq!((life[2].opacity, life[3].opacity), (0.0, 0.0));
    }
}
