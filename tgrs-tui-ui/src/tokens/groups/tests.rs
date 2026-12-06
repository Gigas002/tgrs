use super::*;

#[test]
fn names_round_trip() {
    for &group in HighlightGroup::ALL {
        assert_eq!(HighlightGroup::from_name(group.name()), Some(group));
    }
    assert_eq!(
        HighlightGroup::from_name("normal"),
        None,
        "names are case-sensitive"
    );
    assert_eq!(BorderSurface::from_name("pane"), Some(BorderSurface::Pane));
    assert_eq!(BorderSurface::from_name("Pane"), None);
}

#[test]
fn the_composer_and_messages_are_rounded_by_default() {
    let rounded: Vec<BorderSurface> = BorderSurface::ALL
        .iter()
        .copied()
        .filter(|surface| surface.rounded_by_default())
        .collect();
    assert_eq!(rounded, [BorderSurface::Composer, BorderSurface::Message]);
}
