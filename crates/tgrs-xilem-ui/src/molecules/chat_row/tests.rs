use super::*;

const COLORS: Colors = Colors {
    name: Color::WHITE,
    date: Color::BLACK,
    sent: Color::BLACK,
    lead: Color::from_rgb8(0, 0, 0xff),
    text: Color::from_rgb8(0x80, 0x80, 0x80),
    draft: Color::BLACK,
    icon: Color::BLACK,
};

#[test]
fn the_last_message_has_its_parts_in_their_colors() {
    let chat = ChatRow {
        lead: "You:".to_owned(),
        snippet: "hello".to_owned(),
        ..ChatRow::default()
    };
    let parts = [
        Part::new("You: ", COLORS.lead),
        Part::new("hello", COLORS.text),
    ];
    assert_eq!(last_message(&chat, &COLORS), parts);

    // The author is before the icon, if there is one
    let mut chat = ChatRow {
        author: "You:".to_owned(),
        lead: "sea.pdf,".to_owned(),
        ..chat
    };
    let author = Part::new("You: ", COLORS.lead);
    assert_eq!(last_message(&chat, &COLORS)[0], author);
    chat.sign = Some(Sign::Icon(""));
    let name = Part::new("sea.pdf, ", COLORS.lead);
    assert_eq!(last_message(&chat, &COLORS)[0], name);

    let chat = ChatRow {
        snippet: "Ann, Bob, Cé, Di".to_owned(),
        bright: vec![5..8, 10..13],
        ..ChatRow::default()
    };
    let parts = [
        Part::new("Ann, ", COLORS.text),
        Part::new("Bob", COLORS.name),
        Part::new(", ", COLORS.text),
        Part::new("Cé", COLORS.name),
        Part::new(", Di", COLORS.text),
    ];
    assert_eq!(last_message(&chat, &COLORS), parts);
}
