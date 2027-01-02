use super::*;

#[test]
fn a_length_has_two_digits_for_its_minutes_or_as_many_as_it_needs() {
    let both = |secs| [Amounts::Short, Amounts::Long].map(|amounts| length(secs, amounts));
    assert_eq!(both(-1), ["0:00", "00:00"]);
    assert_eq!(both(65), ["1:05", "01:05"]);
    assert_eq!(both(600), ["10:00", "10:00"]);
    assert_eq!(both(3665), ["1:01:05", "1:01:05"]);
}

#[test]
fn a_size_is_written_with_one_of_two_names_for_the_same_unit() {
    let both = |bytes| [Amounts::Short, Amounts::Long].map(|amounts| size(bytes, amounts));
    assert_eq!(both(-5), ["0 B", "0 B"]);
    assert_eq!(both(1023), ["1023 B", "1023 B"]);
    assert_eq!(both(1536), ["1.5 KiB", "1.5 KB"]);
    // It is cut, not rounded, and stays in megabytes
    assert_eq!(both(MEGA - 1), ["1024.0 KiB", "1023.9 KB"]);
    assert_eq!(both(1536 * MEGA), ["1.5 GiB", "1536.0 MB"]);
    assert_eq!(size(i64::MAX, Amounts::Long), "8796093022207.9 MB");
}

#[test]
fn what_is_loaded_has_the_unit_of_the_whole() {
    let both =
        |bytes, total| [Amounts::Short, Amounts::Long].map(|amounts| loaded(bytes, total, amounts));
    assert_eq!(
        both(MEGA / 2, 3 * MEGA / 2),
        ["512.0 KiB / 1.5 MiB", "0.5 / 1.5 MB"]
    );
    assert_eq!(
        both(1536, 300 * KILO),
        ["1.5 KiB / 300.0 KiB", "1 / 300 KB"]
    );
    assert_eq!(both(10, 900), ["10 B / 900 B", "10 / 900 B"]);
    // Nobody knows how much it is
    assert_eq!(both(1536, 0), ["1.5 KiB", "1.5 KB"]);
}
