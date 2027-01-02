use super::*;
use crate::tokens::install_for_tests;

#[test]
fn a_name_has_the_room_that_the_sign_leaves() {
    install_for_tests();
    let beside = Size::file_indent() + Size::file_gap();
    let circle = 408.0 - beside - Size::file_size();
    assert_eq!(name_room(408.0, false), circle);
    // A picture begins 6 further to the left, and the name 3 further beside it
    let picture = 408.0 - beside + 6.0 - Size::file_picture() - 3.0;
    assert_eq!(name_room(408.0, true), picture);
    assert!(name_width("a longer name") > name_width("a name"));
}

#[test]
fn as_many_bars_as_there_is_room_for() {
    install_for_tests();
    // Each takes 2 and 1 after it, but for the last
    let beside = 408.0 - name_room(408.0, false);
    assert_eq!(most_bars(beside + 299.0), 100);
    assert_eq!(most_bars(beside + 298.0), 99);
    assert_eq!(most_bars(0.0), 1);
}
