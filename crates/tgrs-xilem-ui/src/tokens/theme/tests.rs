use super::*;

#[test]
fn compact_spacing_is_tighter_than_normal() {
    let normal = Spacing::new(false);
    let compact = Spacing::new(true);
    assert!(compact.md < normal.md);
    assert!(compact.sm < normal.sm);
}

#[test]
fn typography_scales_from_base() {
    let t = Typography::from_base(16.0);
    assert!(t.micro < t.small);
    assert!(t.small < t.body);
    assert!(t.body < t.heading);
    assert!(t.heading < t.title);
}
