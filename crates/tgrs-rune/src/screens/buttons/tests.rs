use super::*;

#[test]
fn the_picker_opens_into_the_window() {
    let at = |panel, side, last| {
        let spot = spot(String::new(), panel, side, last);
        (spot.side, spot.align)
    };
    let composer = at(Panel::Composer, Side::Bottom, true);
    assert_eq!(composer, (rune::Side::Top, Align::End));
    let header = at(Panel::Header, Side::Top, false);
    assert_eq!(header, (rune::Side::Bottom, Align::Start));
    let folders = at(Panel::Folders, Side::Left, true);
    assert_eq!(folders, (rune::Side::Right, Align::End));
    let folders = at(Panel::Folders, Side::Right, false);
    assert_eq!(folders, (rune::Side::Left, Align::Start));
}
