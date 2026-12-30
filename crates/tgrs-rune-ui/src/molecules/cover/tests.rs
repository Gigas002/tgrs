use super::*;
use crate::{icons::install_icons, tokens::install_for_tests};

const DOT: &str = r#"<svg viewBox="0 0 24 24" fill="currentColor"><path d="M4 4h9v9z"/></svg>"#;

/// Rune turns icons by themselves: what turns other elements does nothing to them.
#[test]
fn the_icons_over_the_clouds_are_turned() {
    install_for_tests();
    install_icons([("icons/dot.svg", DOT)]);
    let cover = cover(1200.0, el(), [["icons/dot.svg"; 4]; 2]);
    let turned = cover.children.iter().map(|part| part.vis.cold.icon_turn);
    let turned: Vec<f32> = turned.filter(|turn| *turn != 0.0).collect();
    let places = PLACES.iter().flat_map(|places| places.iter());
    assert_eq!(turned, places.map(|[_, _, turn]| *turn).collect::<Vec<_>>());
}
