use super::alone;

fn found(text: &str) -> Vec<String> {
    alone(text).unwrap_or_default()
}

#[test]
fn an_emoji_can_be_of_many_signs() {
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let scotland = "\u{1f3f4}\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}";
    for one in [
        "👍",
        "👍🏽",
        "❤",
        "❤\u{fe0f}",
        "❤\u{fe0f}\u{200d}🔥",
        "🏳\u{fe0f}\u{200d}🌈",
        "©\u{fe0f}",
        "1\u{fe0f}\u{20e3}",
        "🇯🇵",
        family,
        scotland,
    ] {
        assert_eq!(found(one), [one]);
    }
}

#[test]
fn up_to_three_are_alone() {
    assert_eq!(found("👍❤🇯🇵"), ["👍", "❤", "🇯🇵"]);
    assert_eq!(found("🇯🇵🇺🇸"), ["🇯🇵", "🇺🇸"]);
    let others = [
        "",
        "👍👍👍👍",
        "👍 ",
        "👍 👍",
        "ok 👍",
        "👍ok",
        "a",
        "1",
        "1👍",
        "©",
        "✓",
        "🇯",
        "👍\u{200d}",
        "a\u{fe0f}",
    ];
    for other in others {
        assert_eq!(alone(other), None, "{other:?}");
    }
}
