use super::*;

fn iso2(country: Option<&Country>) -> &str {
    country.map_or("", |country| country.iso2)
}

#[test]
fn a_code_that_several_have_is_the_last_ones() {
    assert_eq!(iso2(by_code("1")), "US");
    assert_eq!(iso2(by_code("7")), "RU");
    assert_eq!(iso2(by_code("994")), "AZ");
    assert_eq!(by_code("0"), None);
}

#[test]
fn the_longest_calling_code_counts() {
    assert_eq!(calling_code("12425551234"), "1242");
    assert_eq!(calling_code("12025551234"), "1");
    assert_eq!(calling_code("000"), "");
}

#[test]
fn a_number_has_the_groups_of_its_country() {
    assert_eq!(groups("994"), [3, 2, 3, 4]);
    assert_eq!(groups("1202"), [1, 3, 3, 4]);
    // Argentina's are written in many ways
    assert_eq!(groups("54"), [2]);
    assert!(groups("0").is_empty());
}

#[test]
fn a_number_is_written_as_in_its_country() {
    assert_eq!(format_phone("994501234567"), "+994 50 123 4567");
    assert_eq!(format_phone("54123"), "+54 123");
    assert_eq!(format_phone("99450123456789"), "+994 50 123 456789");
    assert_eq!(format_phone(""), "+");
}

#[test]
fn a_search_goes_by_the_starts_of_words() {
    let found = |query| {
        let found = search(query, None).into_iter();
        found.map(|country| country.iso2).collect::<Vec<_>>()
    };
    assert_eq!(found("united st"), ["US"]);
    assert_eq!(found("azer"), ["AZ"]);
    assert!(found("zerb").is_empty());
    assert_eq!(found("").len(), all().len());
}

#[test]
fn the_chosen_country_comes_first_and_once() {
    let all = search("", by_iso2("AZ"));
    assert_eq!(all[0].iso2, "AZ");
    assert_eq!(all.iter().filter(|c| c.iso2 == "AZ").count(), 1);
}
