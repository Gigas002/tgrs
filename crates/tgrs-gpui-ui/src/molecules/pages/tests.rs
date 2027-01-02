use super::*;

#[test]
fn a_page_comes_to_its_place_and_the_other_leaves() {
    for turn in [Turn::Ahead, Turn::Back, Turn::Uncover, Turn::Cover] {
        let (from, to) = (turn.page(0.0), turn.before(1.0));
        assert_eq!([from.seen, to.seen], [0.0, 0.0], "{turn:?}");
        assert_eq!(turn.page(1.0), Place::OWN, "{turn:?}");
        assert_eq!(turn.before(0.0), Place::OWN, "{turn:?}");
        let halfway = turn.page(0.5);
        assert!(halfway.seen > 0.0 && halfway.seen < 1.0, "{turn:?}");
    }
    let [ahead, back] = [Turn::Ahead, Turn::Back].map(|turn| turn.page(0.0).x);
    assert_eq!([ahead, back], [380.0, -380.0]);
    assert_eq!(Turn::Ahead.before(1.0).x, -380.0);
    // It is nearly there before it can be seen well
    let halfway = Turn::Ahead.page(0.5);
    assert!(halfway.x < 60.0 && halfway.seen < 0.2, "{halfway:?}");
}

#[test]
fn a_cover_goes_over_the_edge_and_comes_from_there() {
    assert_eq!(
        [0.0, 1.0].map(|part| Turn::Uncover.uncovered(part)),
        [0.0, 1.0]
    );
    assert_eq!(
        [0.0, 1.0].map(|part| Turn::Cover.uncovered(part)),
        [1.0, 0.0]
    );
    assert_eq!(Turn::Ahead.uncovered(0.5), 0.0);
}
