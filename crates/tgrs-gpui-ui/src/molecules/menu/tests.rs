use super::{After, Key, Walk};

/// The second of three entries opens a menu with two.
const MENUS: [usize; 3] = [0, 2, 0];

/// Where the last of `keys` leads, and what is to do after it.
fn after(keys: &[Key]) -> (Walk, After) {
    let mut walk = Walk::default();
    let mut last = After::Draw;
    for key in keys {
        last = walk.follow(*key, &MENUS);
    }
    (walk, last)
}

fn at(entry: usize) -> Walk {
    Walk {
        entry: Some(entry),
        ..Walk::default()
    }
}

#[test]
fn the_keys_go_round_a_menu() {
    use Key::{Down, First, Last, Up};
    assert_eq!(after(&[Down]).0, at(0));
    assert_eq!(after(&[Down, Down]).0, at(1));
    assert_eq!(after(&[Up]).0, at(2));
    assert_eq!(after(&[Up, Down]).0, at(0));
    assert_eq!(after(&[Down, Up]).0, at(2));
    assert_eq!(after(&[Last]).0, at(2));
    assert_eq!(after(&[Last, First]).0, at(0));
}

#[test]
fn the_keys_go_into_the_menu_beside_an_entry_and_back() {
    use Key::{Close, Do, Down, In, Out};
    let inside = |beside| Walk {
        entry: Some(1),
        open: true,
        beside: Some(beside),
    };
    for open in [In, Do] {
        assert_eq!(after(&[Down, Down, open]), (inside(0), After::Draw));
    }
    assert_eq!(after(&[Down, Down, In, Down]).0, inside(1));
    assert_eq!(after(&[Down, Down, In, Down, Down]).0, inside(0));
    assert_eq!(after(&[Down, Down, In, Do]), (inside(0), After::Do));
    for back in [Out, Close] {
        assert_eq!(after(&[Down, Down, In, back]), (at(1), After::Draw));
    }
    // There is none beside the first
    assert_eq!(after(&[Down, In]).0, at(0));
}

#[test]
fn an_entry_is_done_and_a_menu_closed() {
    use Key::{Close, Do, Down};
    assert_eq!(after(&[Do]), (Walk::default(), After::Draw));
    assert_eq!(after(&[Down, Do]), (at(0), After::Do));
    assert_eq!(after(&[Down, Close]).1, After::Close);
    assert_eq!(after(&[Close]).1, After::Close);
}

#[test]
fn the_pointer_opens_the_menu_of_an_entry() {
    let mut walk = Walk::default();
    walk.point_at(1, true);
    assert!(walk.open);
    // Escape closes what the pointer opened together with the menu it is of
    assert_eq!(walk.follow(Key::Close, &MENUS), After::Close);
    walk.point_at(2, false);
    assert_eq!(walk, at(2));
}
