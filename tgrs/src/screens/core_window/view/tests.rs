use super::*;

#[test]
fn the_chat_takes_what_the_side_panes_and_the_composer_leave() {
    let vm = CoreVm {
        chat_list: 20,
        archive_list: 0,
        topic_list: 10,
        reply_rows: Some(3),
        prompt_rows: 4,
    };
    let areas = layout(Rect::new(0, 0, 100, 40), &vm);
    assert_eq!(areas.chat_list.width, 20);
    assert_eq!(areas.archive_list.width, 0);
    assert_eq!(areas.topic_list, Rect::new(20, 0, 10, 40));
    assert_eq!(areas.chat, Rect::new(30, 0, 70, 33));
    assert_eq!(areas.reply, Rect::new(30, 33, 70, 3));
    assert_eq!(areas.prompt, Rect::new(30, 36, 70, 4));
}
