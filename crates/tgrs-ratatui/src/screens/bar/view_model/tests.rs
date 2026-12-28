use super::*;
use crate::ui::tests::create_test_app_context;

fn text(app_context: &AppContext, item: &BarItem) -> Option<String> {
    let piece = build(app_context, item)?;
    Some(piece.spans.iter().map(|(text, _)| text.as_str()).collect())
}

#[test]
fn it_names_the_version_and_says_loading_until_the_name_comes() {
    let app_context = create_test_app_context();
    let version = format!(" tgrs - v{} ", env!("CARGO_PKG_VERSION"));
    assert_eq!(text(&app_context, &BarItem::Program), Some(version));
    let loading = " Loading... ".to_owned();
    assert_eq!(text(&app_context, &BarItem::Account), Some(loading));
}

#[test]
fn what_has_nothing_to_say_is_left_out() {
    let app_context = create_test_app_context();
    assert_eq!(text(&app_context, &BarItem::Chat), None);
    assert_eq!(text(&app_context, &BarItem::Unread), None);
    let folder = text(&app_context, &BarItem::Folder);
    assert_eq!(folder.as_deref(), Some(" All "));
}
