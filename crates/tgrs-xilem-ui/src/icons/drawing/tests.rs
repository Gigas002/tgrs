use super::*;

const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 12">
<g opacity="0.5" transform="translate(2 3)">
<path d="M0 0h8v6z" fill="#ff0000" fill-rule="evenodd" fill-opacity="0.5"/>
<path d="M0 0h8" fill="none" stroke="#00ff00" stroke-width="2" stroke-linecap="round"/>
</g></svg>"##;

#[test]
fn areas_and_lines_are_where_the_svg_says() {
    let drawing = Drawing::parse(SVG).unwrap();
    assert_eq!(drawing.size(), Size::new(24.0, 12.0));
    let [area, line] = &drawing.shapes[..] else {
        panic!("{:?}", drawing.shapes);
    };
    assert_eq!(area.path, BezPath::from_svg("M0 0H8V6Z").unwrap());
    assert_eq!(area.place, Affine::translate((2.0, 3.0)));
    assert_eq!(area.brush, Brush::Area(Fill::EvenOdd));
    assert_eq!(
        area.color.to_rgba8(),
        Color::from_rgba8(255, 0, 0, 64).to_rgba8()
    );
    let round = Stroke::new(2.0)
        .with_caps(Cap::Round)
        .with_join(Join::Miter);
    assert_eq!(line.brush, Brush::Line(round.with_miter_limit(4.0)));
    assert_eq!(
        line.color.to_rgba8(),
        Color::from_rgba8(0, 255, 0, 128).to_rgba8()
    );
}

#[test]
fn what_is_no_svg_is_no_drawing() {
    assert_eq!(Drawing::parse("a picture"), None);
}
