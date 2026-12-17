use crossterm::event::KeyModifiers;

use super::*;

fn at(kind: MouseEventKind, column: u16, row: u16) -> MouseEvent {
    MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    }
}

#[test]
fn clicks_and_the_wheel_on_a_list() {
    let popup = Rect::new(10, 5, 20, 6);
    let click = |column, row| {
        list_hit(
            at(MouseEventKind::Down(MouseButton::Left), column, row),
            popup,
            3,
        )
    };
    assert_eq!(click(12, 6), MouseHit::Line(3));
    assert_eq!(click(12, 9), MouseHit::Line(6));
    assert_eq!(click(12, 5), MouseHit::None, "the top border");
    assert_eq!(click(12, 10), MouseHit::None, "the bottom border");
    assert_eq!(click(9, 6), MouseHit::Outside);
    assert_eq!(
        list_hit(at(MouseEventKind::ScrollUp, 0, 0), popup, 0),
        MouseHit::Previous
    );
    assert_eq!(
        list_hit(at(MouseEventKind::ScrollDown, 0, 0), popup, 0),
        MouseHit::Next
    );
}
