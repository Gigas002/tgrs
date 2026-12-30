use super::*;

#[test]
fn contact_filtering_and_add_contact_parser_work() {
    let c = ContactRecord {
        user_id: 42,
        first_name: "Ada".into(),
        last_name: "Lovelace".into(),
        phone_number: "+4412345678".into(),
        username: "ada".into(),
        is_online: true,
    };
    assert_eq!(c.full_name(), "Ada Lovelace");
    assert!(c.matches_query("lovelace"));
    assert!(c.matches_query("44123"));
    assert!(!c.matches_query("grace"));

    assert_eq!(
        parse_add_contact_input("Grace Hopper +15550199"),
        Some(("Grace".into(), "Hopper".into(), "+15550199".into()))
    );
    assert_eq!(
        parse_add_contact_input("Ada +4412345"),
        Some(("Ada".into(), String::new(), "+4412345".into()))
    );
    assert_eq!(parse_add_contact_input("onlyname"), None);
}
