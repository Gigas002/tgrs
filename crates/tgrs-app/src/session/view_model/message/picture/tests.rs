use super::*;

const ROOM: Room = Room {
    bubble: 430.0,
    widest: 430.0,
    time: 60.0,
    others: None,
};

fn beside(others: f32) -> Room {
    Room {
        others: Some(others),
        ..ROOM
    }
}

fn covering(size: (f32, f32)) -> Place {
    Place { size, covers: true }
}

fn over_another(size: (f32, f32)) -> Place {
    Place {
        size,
        covers: false,
    }
}

/// As Telegram Desktop's `Photo::countCurrentSize` and `DecideFrameResize`.
#[test]
fn a_picture_is_as_large_as_it_is_or_as_fits() {
    assert_eq!(place((300, 200), ROOM), covering((300.0, 200.0)));
    assert_eq!(place((1720, 860), ROOM), covering((430.0, 215.0)));
    assert_eq!(place((600, 1200), ROOM), covering((215.0, 430.0)));
    let narrow = Room {
        bubble: 215.0,
        ..ROOM
    };
    assert_eq!(place((1720, 860), narrow), covering((215.0, 108.0)));
}

#[test]
fn a_picture_is_as_wide_as_what_is_under_it() {
    assert_eq!(place((300, 200), beside(390.0)), covering((390.0, 260.0)));
    // It is never narrower than this
    assert_eq!(place((160, 160), beside(50.0)), covering((200.0, 200.0)));
    // More than a quarter of its height would be cut off
    assert_eq!(
        place((600, 1200), beside(430.0)),
        over_another((430.0, 430.0))
    );
}

#[test]
fn a_very_long_picture_has_something_behind_it() {
    assert_eq!(place((100, 2000), ROOM), over_another((100.0, 430.0)));
    assert_eq!(place((2000, 100), ROOM), over_another((430.0, 100.0)));
    let time = Room {
        time: 120.0,
        ..ROOM
    };
    assert_eq!(place((100, 2000), time), over_another((120.0, 430.0)));
}

#[test]
fn a_picture_of_unknown_size_has_a_place() {
    assert_eq!(place((0, 0), ROOM), covering((430.0, 323.0)));
}

#[test]
fn what_has_no_bubble_is_only_made_smaller() {
    assert_eq!(floating((512, 512), 224.0), (224.0, 224.0));
    assert_eq!(floating((512, 300), 224.0), (224.0, 131.0));
    assert_eq!(floating((100, 80), 224.0), (100.0, 80.0));
    assert_eq!(floating((0, 0), 224.0), (224.0, 224.0));
}
