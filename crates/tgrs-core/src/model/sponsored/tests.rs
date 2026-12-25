use super::SponsoredMessage;

fn sample() -> SponsoredMessage {
    SponsoredMessage {
        message_id: 900_001,
        is_recommended: false,
        can_be_reported: true,
        title: "Rust Weekly".to_owned(),
        body: "Curated Rust news every Wednesday.".to_owned(),
        button_text: "View Channel".to_owned(),
        sponsor_url: "https://t.me/rust_weekly".to_owned(),
        sponsor_info: "Sponsored via Telegram Ads".to_owned(),
        additional_info: String::new(),
    }
}

#[test]
fn url_and_disclosure_lines_ignore_blanks() {
    let mut msg = sample();
    assert!(msg.has_url());
    assert_eq!(msg.disclosure_lines(), vec!["Sponsored via Telegram Ads"]);

    msg.sponsor_url = "   ".to_owned();
    msg.additional_info = "Shown in public channels".to_owned();
    assert!(!msg.has_url());
    assert_eq!(
        msg.disclosure_lines(),
        vec!["Sponsored via Telegram Ads", "Shown in public channels"]
    );
}
