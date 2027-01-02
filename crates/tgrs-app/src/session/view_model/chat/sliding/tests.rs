use super::*;
use crate::session::{
    Action,
    pointed::Spot,
    test_support::Harness,
    view_model::chat::{CornerVm, RowVm},
};

/// The open chat with so many selected messages, and the down button and mentions if they are
/// there.
fn chat(selected: usize, down: bool, mentions: i32) -> ChatVm {
    let mut vm = Harness::new().session.chat_vm(true).unwrap();
    vm.selection = (selected > 0).then_some(SelectionBarVm { count: selected });
    vm.corner = CornerVm {
        mentions,
        reactions: 0,
        unread: 0,
        down,
        can_return: false,
    };
    vm
}

/// The chat with the pointer over message `id` for longer than its buttons need to be there.
fn pointed_at(id: i64, is_over: bool) -> ChatVm {
    let mut h = Harness::new();
    h.act(Action::PointedAt(id, Spot::Reactions, true));
    if !is_over {
        h.act(Action::PointedAt(id, Spot::Reactions, false));
        h.wait(Duration::from_millis(500));
    }
    h.session.chat_vm(true).unwrap()
}

/// Has `sliding` follow `vm` so many milliseconds after `start`.
fn follow(sliding: &mut Sliding, vm: &ChatVm, start: Instant, after: u64) {
    let at = start + Duration::from_millis(after);
    sliding.follow(Some(vm), CornerButtons::Icons, at, true);
}

fn round(value: f32) -> f32 {
    (value * 100.0).round() / 100.0
}

#[test]
fn a_selection_comes_from_over_the_header_and_goes_there() {
    let start = Instant::now();
    let (none, two) = (chat(0, false, 0), chat(2, false, 0));
    let mut sliding = Sliding::default();
    let h = Harness::new();
    let rows = 0..h.session.timeline.rows.len();
    let mut messages = rows.filter_map(|row| match h.session.row_vm(row, false) {
        Some(RowVm::Message(message)) => Some(message),
        _ => None,
    });
    let message = messages.next_back().unwrap();
    let over = |sliding: &Sliding| sliding.bar().map(|(bar, over)| (bar.count, round(over)));
    follow(&mut sliding, &none, start, 0);
    assert_eq!((over(&sliding), sliding.marks()), (None, 0.0));
    assert!(!sliding.is_moving());

    follow(&mut sliding, &two, start, 1000);
    assert_eq!((over(&sliding), sliding.marks()), (Some((2, 1.0)), 0.0));
    follow(&mut sliding, &two, start, 1060);
    assert!(sliding.is_moving());
    // It is quick at first, and the marks are even
    assert_eq!(over(&sliding), Some((2, 0.29)));
    assert_eq!(round(sliding.marks()), 0.5);
    follow(&mut sliding, &two, start, 1200);
    assert_eq!((over(&sliding), sliding.marks()), (Some((2, 0.0)), 1.0));
    assert!(!sliding.is_moving());

    // The same way back
    follow(&mut sliding, &none, start, 2000);
    assert_eq!((over(&sliding), sliding.marks()), (Some((2, 0.0)), 1.0));
    follow(&mut sliding, &none, start, 2060);
    assert_eq!(over(&sliding), Some((2, 0.71)));
    // The marks tell that nothing is selected any more
    assert_eq!(sliding.check(&message, Selection::Bubbles), Some(false));
    assert_eq!(sliding.check(&message, Selection::Rows), None);
    follow(&mut sliding, &none, start, 2210);
    assert_eq!((over(&sliding), sliding.marks()), (None, 0.0));
    assert_eq!(sliding.check(&message, Selection::Bubbles), None);
    assert!(!sliding.is_moving());
}

#[test]
fn buttons_over_the_corner_make_room_for_one_under_them() {
    let start = Instant::now();
    let mut sliding = Sliding::default();
    let places = |sliding: &Sliding| -> Vec<_> {
        let buttons = sliding.corner().into_iter();
        let placed = buttons.map(|(button, place)| (button.name, place.left, place.below));
        placed
            .map(|(name, left, below)| (name, round(left), round(below)))
            .collect()
    };
    let mention = chat(0, false, 3);
    follow(&mut sliding, &chat(0, false, 0), start, 0);
    follow(&mut sliding, &mention, start, 0);
    follow(&mut sliding, &mention, start, 75);
    assert_eq!(places(&sliding), [("next-mention", 0.5, 0.0)]);
    follow(&mut sliding, &mention, start, 150);
    let both = chat(0, true, 3);
    follow(&mut sliding, &both, start, 200);
    follow(&mut sliding, &both, start, 275);
    let shown = [("down", 0.5, 0.0), ("next-mention", 0.0, 0.5)];
    assert_eq!(places(&sliding), shown);
    follow(&mut sliding, &both, start, 350);
    let shown = [("down", 0.0, 0.0), ("next-mention", 0.0, 1.0)];
    assert_eq!(places(&sliding), shown);
    assert!(!sliding.is_moving());
}

#[test]
fn the_buttons_of_a_message_fade_and_open() {
    let start = Instant::now();
    let mut sliding = Sliding::default();
    let mut h = Harness::new();
    h.session.config.beside.react = true;
    let message = |id| {
        let message = h.session.timeline.messages.iter().find(|m| m.id() == id);
        h.session.message_vm(message.unwrap(), false, true, false)
    };
    let ids: Vec<_> = h.session.timeline.messages.iter().map(|m| m.id()).collect();
    let [first, second] = [message(ids[0]), message(ids[1])];
    let seen = |sliding: &Sliding, m: &MessageVm| sliding.corners(m).map(round);

    let on_first = pointed_at(ids[0], true);
    follow(&mut sliding, &chat(0, false, 0), start, 0);
    follow(&mut sliding, &on_first, start, 0);
    follow(&mut sliding, &on_first, start, 60);
    assert!(sliding.is_moving());
    // This theme has none to reply; the other one is quick to open at first
    assert_eq!(seen(&sliding, &first), [0.0, 0.5, 0.6]);
    assert_eq!(seen(&sliding, &second), [0.0; 3]);
    follow(&mut sliding, &on_first, start, 310);
    assert_eq!(seen(&sliding, &first), [0.0, 1.0, 1.0]);
    assert!(!sliding.is_moving());

    // Those of another message come while they go
    let on_second = pointed_at(ids[1], true);
    follow(&mut sliding, &on_second, start, 1000);
    follow(&mut sliding, &on_second, start, 1030);
    assert_eq!(seen(&sliding, &first), [0.0, 0.75, 0.56]);
    assert_eq!(seen(&sliding, &second), [0.0, 0.25, 0.44]);
    let gone = pointed_at(ids[1], false);
    follow(&mut sliding, &gone, start, 1300);
    follow(&mut sliding, &gone, start, 1700);
    assert_eq!(seen(&sliding, &first), [0.0; 3]);
    assert_eq!(seen(&sliding, &second), [0.0; 3]);
    assert!(!sliding.is_moving());
}

#[test]
fn another_chat_is_there_at_once() {
    let start = Instant::now();
    let mut sliding = Sliding::default();
    let mut other = chat(1, true, 3);
    follow(&mut sliding, &chat(0, false, 0), start, 0);
    other.header.chat_id += 1;
    follow(&mut sliding, &other, start, 10);
    assert!(!sliding.is_moving());
    assert_eq!((sliding.marks(), sliding.corner().len()), (1.0, 2));
    // And so is everything in a theme where nothing slides
    other.selection = None;
    let at = start + Duration::from_millis(20);
    sliding.follow(Some(&other), CornerButtons::Icons, at, false);
    assert!(!sliding.is_moving() && sliding.bar().is_none());
    sliding.follow(None, CornerButtons::Icons, at, true);
    assert!(!sliding.is_moving() && sliding.corner().is_empty());
}
