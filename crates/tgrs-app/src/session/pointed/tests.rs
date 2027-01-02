use super::*;

const MS: Duration = Duration::from_millis(1);

/// What is told `at` so many milliseconds: which message and spot, and whether the pointer is over
/// it.
type Told = (u32, i64, Spot, bool);

/// The buttons at the corners of message 1 `at` so many milliseconds.
fn buttons(told: &[Told], at: u32) -> [bool; 3] {
    let start = Instant::now();
    let mut pointed = Pointed::default();
    let mut told = told.iter().peekable();
    for now in 0..=at {
        let time = start + MS * now;
        pointed.time_passed(time);
        while let Some(&(_, id, spot, is_over)) = told.next_if(|told| told.0 == now) {
            pointed.tell(id, spot, is_over, time);
        }
    }
    pointed.buttons(1)
}

const NONE: [bool; 3] = [false; 3];
const REPLY: [bool; 3] = [true, false, false];
const BOTH: [bool; 3] = [true, true, false];
const OPEN: [bool; 3] = [true; 3];

#[test]
fn the_button_to_react_comes_a_little_later_than_that_to_reply() {
    let over = [(0, 1, Spot::Bubble, true)];
    assert_eq!(buttons(&over, 0), REPLY);
    assert_eq!(buttons(&over, 299), REPLY);
    assert_eq!(buttons(&over, 300), BOTH);
    assert_eq!(buttons(&over, 2000), BOTH);
    // Told twice, as when it comes over a button of the message
    let again = [over[0], (200, 1, Spot::Bubble, true)];
    assert_eq!(buttons(&again, 300), BOTH);
}

#[test]
fn they_go_a_little_later_than_the_pointer() {
    let left = [(0, 1, Spot::Bubble, true), (400, 1, Spot::Bubble, false)];
    assert_eq!(buttons(&left, 699), BOTH);
    assert_eq!(buttons(&left, 700), NONE);
    // It is back in time
    let back = [left[0], left[1], (600, 1, Spot::Bubble, true)];
    assert_eq!(buttons(&back, 2000), BOTH);
    // It was only on its way
    let passed = [(0, 1, Spot::Bubble, true), (100, 1, Spot::Bubble, false)];
    assert_eq!(buttons(&passed, 399), REPLY);
    assert_eq!(buttons(&passed, 400), NONE);
}

#[test]
fn another_message_has_them_at_once() {
    for left_first in [true, false] {
        let mut told = [(400, 1, Spot::Bubble, false), (400, 2, Spot::Bubble, true)];
        if !left_first {
            told.reverse();
        }
        let told = [(0, 1, Spot::Bubble, true), told[0], told[1]];
        assert_eq!(buttons(&told, 399), BOTH);
        assert_eq!(buttons(&told, 400), NONE);
    }
}

#[test]
fn the_reactions_stay_open_under_the_pointer() {
    let reactions = |at, is_over| (at, 1, Spot::Reactions, is_over);
    let over = (0, 1, Spot::Bubble, true);
    let left = (400, 1, Spot::Bubble, false);
    for told in [
        [over, left, reactions(400, true)],
        [over, reactions(400, true), left],
    ] {
        assert_eq!(buttons(&told, 400), OPEN);
        assert_eq!(buttons(&told, 2000), OPEN);
        // They are left for the message
        let [a, b, c] = told;
        let back = [a, b, c, reactions(900, false), (900, 1, Spot::Bubble, true)];
        assert_eq!(buttons(&back, 2000), BOTH);
        // Or for the chat
        let gone = [a, b, c, reactions(900, false)];
        assert_eq!(buttons(&gone, 949), BOTH);
        assert_eq!(buttons(&gone, 950), NONE);
    }
}

#[test]
fn the_reactions_open_up_if_they_can() {
    let list = [50.0, 600.0];
    assert!(opens_up([150.0, 182.0], list, 100.0));
    assert!(!opens_up([149.0, 181.0], list, 100.0));
    // Neither there nor under it
    assert!(opens_up([149.0, 181.0], [50.0, 280.0], 100.0));
}

#[test]
fn it_is_over_a_message_or_its_reactions() {
    let now = Instant::now();
    let mut pointed = Pointed::default();
    assert!(!pointed.is_over(1));
    pointed.tell(1, Spot::Bubble, true, now);
    assert!(pointed.is_over(1) && !pointed.is_over(2));
    pointed.tell(1, Spot::Reactions, true, now);
    pointed.tell(1, Spot::Bubble, false, now);
    assert!(pointed.is_over(1));
    // The buttons are still there
    pointed.tell(1, Spot::Reactions, false, now);
    assert!(!pointed.is_over(1) && pointed.message() == Some(1));
}
