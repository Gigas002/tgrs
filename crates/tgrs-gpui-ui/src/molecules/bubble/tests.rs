use super::*;
use crate::tokens::Control;

fn installed() -> Bubble {
    Control::install(|_| Default::default());
    Size::install(|name| match name {
        "message.radiusLarge" => 16.0,
        "message.radiusSmall" => 6.0,
        _ => 10.0,
    });
    Bubble {
        outgoing: false,
        bare: false,
        covered: false,
        grouped: true,
        last_in_group: true,
        over_buttons: false,
        tail: Some(Tail::Corner),
        max_width: px(4.0),
    }
}

#[test]
fn what_is_in_a_bubble_has_some_width() {
    assert_eq!(installed().content_width(), px(1.0));
}

#[test]
fn the_corners_tell_who_wrote_it() {
    let bubble = installed();
    let corners = |bubble: Bubble| bubble.corners().map(f32::from);
    assert_eq!(corners(bubble), [6.0, 16.0, 16.0, 6.0]);
    let outgoing = Bubble {
        outgoing: true,
        grouped: false,
        ..bubble
    };
    assert_eq!(corners(outgoing), [16.0, 16.0, 6.0, 16.0]);
    let curved = Bubble {
        tail: Some(Tail::Curve),
        ..bubble
    };
    assert_eq!(corners(curved), [6.0, 16.0, 16.0, 0.0]);
    // A picture over all of it has no tip
    let covered = Bubble {
        covered: true,
        ..curved
    };
    assert_eq!(corners(covered), [6.0, 16.0, 16.0, 16.0]);
    // Buttons under it end the message
    let over = Bubble {
        over_buttons: true,
        ..curved
    };
    assert_eq!(corners(over), [6.0, 16.0, 6.0, 6.0]);
    assert_eq!(over.shown_tail(), None);
    assert_eq!(over.corners_of_buttons(), [px(16.0); 2]);
    let followed = Bubble {
        last_in_group: false,
        ..over
    };
    assert_eq!(followed.corners_of_buttons(), [px(6.0), px(16.0)]);
}
