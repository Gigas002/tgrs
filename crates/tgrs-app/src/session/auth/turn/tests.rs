use super::*;

#[test]
fn pages_turn_to_where_they_are() {
    use AuthStep::{Code, Connecting, Password, Phone, Ready, Welcome};

    let turn = |before, after| Turn::between(before, after, false, true);
    assert_eq!(turn(Phone, Code), Some(Turn::Ahead));
    assert_eq!(turn(Welcome, Phone), Some(Turn::Uncover));
    assert_eq!(turn(Phone, Welcome), Some(Turn::Cover));
    for none in [(Connecting, Phone), (Password, Ready), (Code, Code)] {
        assert_eq!(turn(none.0, none.1), None, "{none:?}");
    }
    assert_eq!(Turn::between(Code, Phone, true, true), Some(Turn::Back));
    // Without a cover the start page is one like the others
    let plain = |before, after, back| Turn::between(before, after, back, false);
    assert_eq!(plain(Welcome, Phone, false), Some(Turn::Ahead));
    assert_eq!(plain(Phone, Welcome, true), Some(Turn::Back));
}
