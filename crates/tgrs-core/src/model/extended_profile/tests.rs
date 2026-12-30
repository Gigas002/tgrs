use super::*;

#[test]
fn birthdate_parser_validates_day_month_and_optional_year() {
    let d1 = parse_birthdate("12.05.1995").unwrap();
    assert_eq!(d1.format(), "12.05.1995");
    let d2 = parse_birthdate("29.02").unwrap();
    assert_eq!(d2.format(), "29.02");
    assert_eq!(parse_birthdate("31.04.2000"), None);
    assert_eq!(parse_birthdate("00.10"), None);
    assert_eq!(parse_birthdate("10.13.1990"), None);
    assert_eq!(parse_birthdate("10.10.1800"), None);
    assert_eq!(parse_birthdate(""), None);
    assert_eq!(ProfileColorOption::ALL.len(), 7);
}

#[test]
fn birthdate_parser_rejects_non_leap_feb29_and_leading_plus() {
    // Regression: `parse_birthdate` accepted Feb 29 in non-leap years and leading `+` signs.
    assert_eq!(parse_birthdate("29.02.2023"), None);
    assert_eq!(parse_birthdate("29.02.1900"), None);
    assert!(parse_birthdate("29.02.2024").is_some());
    assert!(parse_birthdate("29.02.2000").is_some());
    assert_eq!(parse_birthdate("+12.+05.+1995"), None);
}
