use super::*;
use crate::ui::tests::create_test_app_context;

#[test]
fn the_composer_grows_with_its_text_up_to_its_most() {
    let app_context = create_test_app_context();
    let window = CoreWindow::new(app_context.clone());
    let vm = build(&window);
    assert_eq!(vm.reply_rows, None);
    let width = window.size_chat_list;
    assert_eq!(vm.side_panes, [(ComponentName::ChatList, width)]);
    let rows = vm.prompt_rows;
    app_context.set_prompt_extra_rows(2);
    assert_eq!(build(&window).prompt_rows, rows + 2);
    app_context.set_prompt_extra_rows(500);
    assert_eq!(build(&window).prompt_rows, MAX_PROMPT_SIZE.max(rows));
}
