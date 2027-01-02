use super::*;
use crate::icons::install_icons;

const ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M0 0h24v24z"/></svg>"#;

#[test]
fn a_side_is_a_drawing_with_every_icon() {
    install_icons([("icon.svg", ICON)]);
    for mirrored in [false, true] {
        let svg = art(mirrored, ["icon.svg"; 4], Color::WHITE, 200.0);
        let drawing = Drawing::parse(&svg).expect(&svg);
        assert_eq!(drawing.size(), Size::new(200.0, HEIGHT));
        assert_eq!(svg.matches("<circle").count() + 4, drawing.shapes());
    }
}
