use super::*;

/// Every row is 10 high.
fn list(len: usize) -> ListState {
    let mut list = ListState::default();
    list.reset(len);
    list
}

fn place(list: &mut ListState, by: f32) -> Top {
    list.place(by, 25.0, &mut |_| 10.0)
}

fn top(row: usize, offset: f32) -> Top {
    Top { row, offset }
}

#[test]
fn it_starts_at_its_end() {
    let mut list = list(10);
    assert_eq!(place(&mut list, 0.0), top(7, 5.0));
    assert!(list.is_at_end());
}

#[test]
fn few_rows_are_at_the_bottom() {
    let mut list = list(2);
    assert_eq!(place(&mut list, 0.0), top(0, -5.0));
    assert_eq!(place(&mut list, 8.0), top(0, -5.0), "nothing to scroll");
    assert!(list.is_at_end());
}

#[test]
fn scrolling_stops_at_both_ends() {
    let mut list = list(10);
    assert_eq!(place(&mut list, 7.0), top(6, 8.0));
    assert!(!list.is_at_end());
    assert_eq!(place(&mut list, 900.0), top(0, 0.0));
    assert_eq!(place(&mut list, -900.0), top(7, 5.0));
    assert!(list.is_at_end());
}

#[test]
fn rows_added_above_dont_move_what_is_in_view() {
    let mut list = list(10);
    place(&mut list, 60.0);
    assert_eq!(list.top, Some(top(1, 5.0)));
    list.splice(0, 0, 4);
    assert_eq!(place(&mut list, 0.0), top(5, 5.0));
}

#[test]
fn a_row_replaced_at_the_top_leaves_the_others_in_place() {
    let mut list = list(10);
    place(&mut list, 72.0);
    assert_eq!(list.top, Some(top(0, 3.0)));
    // The day above the first message moves above the older ones
    list.splice(0, 1, 3);
    assert_eq!(place(&mut list, 0.0), top(2, 3.0));
}

#[test]
fn it_stays_at_the_end_when_a_row_is_added_there() {
    let mut list = list(10);
    place(&mut list, 0.0);
    list.splice(10, 0, 1);
    assert_eq!(place(&mut list, 0.0), top(8, 5.0));
}

#[test]
fn a_row_out_of_view_is_brought_to_the_middle() {
    let mut list = list(10);
    list.reveal(2);
    assert_eq!(place(&mut list, 0.0), top(1, 2.5));
    place(&mut list, 2.0);
    list.reveal(2);
    assert_eq!(place(&mut list, 0.0), top(1, 0.5), "in view already");
    list.reveal(9);
    place(&mut list, 0.0);
    assert!(list.is_at_end());
}

#[test]
fn a_list_that_lost_its_rows_goes_to_the_end() {
    let mut list = list(10);
    place(&mut list, 5.0);
    list.splice(0, 10, 0);
    assert!(list.is_at_end());
    assert_eq!(place(&mut list, 0.0).row, 0);
}

#[test]
fn only_rows_in_view_are_measured() {
    let mut list = list(1000);
    let mut measured = 0;
    list.place(0.0, 25.0, &mut |_| {
        measured += 1;
        10.0
    });
    assert_eq!(measured, 3);
}

#[test]
fn the_scrollbar_finds_the_row_it_was_dragged_to() {
    let mut list = list(10);
    place(&mut list, 0.0);
    assert_eq!(list.extent(top(7, 5.0)), (75.0, 100.0));
    assert_eq!(list.at(34.0), top(3, 4.0));
}
