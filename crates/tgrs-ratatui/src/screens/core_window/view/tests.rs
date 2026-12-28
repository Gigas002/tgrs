use super::*;

const AREA: Rect = Rect::new(0, 0, 100, 40);

fn vm() -> CoreVm {
    CoreVm {
        side_panes: vec![
            (ComponentName::ChatList, 20),
            (ComponentName::TopicList, 10),
        ],
        panes_right: false,
        reply_rows: Some(3),
        prompt_rows: 4,
        prompt_top: false,
    }
}

#[test]
fn the_chat_takes_what_the_side_panes_and_the_composer_leave() {
    let areas = layout(AREA, &vm());
    assert_eq!(areas.chat_list.width, 20);
    assert_eq!(areas.archive_list.width, 0);
    assert_eq!(areas.topic_list, Rect::new(20, 0, 10, 40));
    assert_eq!(areas.chat, Rect::new(30, 0, 70, 33));
    assert_eq!(areas.reply, Rect::new(30, 33, 70, 3));
    assert_eq!(areas.prompt, Rect::new(30, 36, 70, 4));
}

#[test]
fn the_panes_can_be_at_the_right_and_the_composer_at_the_top() {
    let vm = CoreVm {
        panes_right: true,
        prompt_top: true,
        ..vm()
    };
    let areas = layout(AREA, &vm);
    assert_eq!(areas.chat_list, Rect::new(80, 0, 20, 40));
    assert_eq!(areas.topic_list, Rect::new(70, 0, 10, 40));
    assert_eq!(areas.prompt, Rect::new(0, 0, 70, 4));
    assert_eq!(areas.reply, Rect::new(0, 4, 70, 3));
    assert_eq!(areas.chat, Rect::new(0, 7, 70, 33));
}
