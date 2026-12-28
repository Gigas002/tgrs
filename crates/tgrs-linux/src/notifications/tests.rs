use super::*;

#[test]
fn markup_is_escaped() {
    assert_eq!(
        escape_markup("<b>a & b</b>"),
        "&lt;b&gt;a &amp; b&lt;/b&gt;"
    );
}

#[test]
fn only_so_many_wait_for_a_click() {
    let taken = AtomicUsize::new(0);
    let mut slots: Vec<_> = (0..MAX_CLICKABLE).map(|_| Slot::take(&taken)).collect();
    assert!(slots.iter().all(Option::is_some));
    assert!(Slot::take(&taken).is_none());
    // One that is gone makes room for another
    slots.pop();
    assert!(Slot::take(&taken).is_some());
}
