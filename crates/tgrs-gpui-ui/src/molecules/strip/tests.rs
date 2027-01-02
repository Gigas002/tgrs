use super::BarParts;

/// As Telegram Desktop's `MessageBar::countBarState`, with its bar of 36 and gaps of 2.
#[test]
fn four_parts_of_a_bar_fit_and_the_shown_one_is_in_view() {
    let parts = |shown, count| BarParts::new(shown, count, 36.0, 2.0);
    let of = |size, scrolled| BarParts { size, scrolled };
    assert_eq!(parts(0, 1), of(36.0, 0.0));
    assert_eq!(parts(1, 2), of(17.0, 0.0));
    assert_eq!(parts(3, 4), of(7.5, 0.0));
    // Six are 55 high
    assert_eq!(parts(1, 6), of(7.5, 0.0));
    assert_eq!(parts(2, 6), of(7.5, 19.0 - 14.25));
    assert_eq!(parts(4, 6), of(7.5, 19.0));
}
