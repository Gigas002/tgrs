use tdlib_rs::{
    enums::MessageContent,
    types::{AdvertisementSponsor, FormattedText, MessageText, SponsoredMessage as TdSponsored},
};

use super::sponsored_message_from_td;

#[test]
fn converts_text_sponsored_message() {
    let td = TdSponsored {
        message_id: 42,
        is_recommended: true,
        can_be_reported: true,
        content: MessageContent::MessageText(MessageText {
            text: FormattedText {
                text: "Read our release notes".to_owned(),
                entities: Vec::new(),
            },
            link_preview: None,
            link_preview_options: None,
        }),
        sponsor: AdvertisementSponsor {
            url: "https://t.me/example".to_owned(),
            photo: None,
            info: "Sponsor info".to_owned(),
        },
        title: "Example Channel".to_owned(),
        button_text: "View Channel".to_owned(),
        accent_color_id: 0,
        background_custom_emoji_id: 0,
        additional_info: "Extra info".to_owned(),
    };

    let msg = sponsored_message_from_td(&td);
    assert_eq!(msg.message_id, 42);
    assert!(msg.is_recommended);
    assert!(msg.can_be_reported);
    assert_eq!(msg.title, "Example Channel");
    assert_eq!(msg.body, "Read our release notes");
    assert_eq!(msg.button_text, "View Channel");
    assert_eq!(msg.sponsor_url, "https://t.me/example");
    assert_eq!(msg.sponsor_info, "Sponsor info");
    assert_eq!(msg.additional_info, "Extra info");
}
