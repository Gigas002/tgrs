use super::*;

#[test]
fn parses_inline_bot_queries_with_space() {
    assert_eq!(parse_inline_bot_query("@gif cat"), Some(("gif", "cat")));
    assert_eq!(parse_inline_bot_query("@gif "), Some(("gif", "")));
    assert_eq!(
        parse_inline_bot_query("@pic_bot sunset over tokyo"),
        Some(("pic_bot", "sunset over tokyo"))
    );
}

#[test]
fn ignores_non_inline_inputs() {
    assert_eq!(parse_inline_bot_query("hello @gif cat"), None);
    assert_eq!(parse_inline_bot_query("@gif"), None);
    assert_eq!(parse_inline_bot_query("@ab query"), None);
    assert_eq!(parse_inline_bot_query("@123bot query"), None);
    assert_eq!(parse_inline_bot_query("@bad-name query"), None);
}
