use ratatui::text::Text;
use tgrs_core::model::{ChatKind, TopicEntry};

use super::*;
use crate::{
    app::context::AppContext,
    ui::tests::{create_mock_chat, create_mock_message, create_test_app_context},
};

/// The row of chat `entry` as the chat list draws it.
fn chat_row(
    entry: &ChatListEntry,
    app_context: &AppContext,
    width: usize,
    selected: bool,
) -> Text<'static> {
    render(
        &chat_props(entry, app_context.store(), app_context.today()),
        &app_context.look().theme,
        width,
        selected,
    )
}

/// The row of `topic` as the topic list draws it.
fn topic_row(
    topic: &TopicEntry,
    app_context: &AppContext,
    width: usize,
    selected: bool,
    open: bool,
) -> Text<'static> {
    render(
        &topic_props(topic, app_context.store(), app_context.today(), open),
        &app_context.look().theme,
        width,
        selected,
    )
}

#[test]
fn test_chat_list_entry_without_last_message_has_fixed_height() {
    let app_context = create_test_app_context();
    // No last_message.
    let entry = create_mock_chat(1, "Zöli");

    let text = chat_row(&entry, &app_context, 40, false);

    let line_count = text.iter().count();
    assert_eq!(
        line_count,
        usize::from(ROWS),
        "Chat list entry without last message must have a fixed height (name + [No message] + spacer) for click mapping; got {}",
        line_count
    );
}

#[test]
fn test_chat_list_entry_with_empty_last_message_has_fixed_height() {
    let app_context = create_test_app_context();
    let mut entry = create_mock_chat(1, "Pandúr Katinka");
    // last_message present but with empty content (e.g. "joined Telegram" → backend sends empty message).
    entry.last_message = Some(create_mock_message(1, ""));

    let text = chat_row(&entry, &app_context, 40, false);

    let line_count = text.iter().count();
    assert_eq!(
        line_count,
        usize::from(ROWS),
        "Chat list entry with empty last message (e.g. joined Telegram) must have a fixed height (name + [No message] + spacer); got {}",
        line_count
    );
}

fn row_text(text: &Text<'_>) -> Vec<String> {
    text.lines
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect()
        })
        .collect()
}

#[test]
fn rows_show_the_icon_time_preview_and_badges() {
    use ratatui::style::Style;
    use tgrs_core::model::{ChatKind, MessageEntry, TdMessageSender};
    use unicode_width::UnicodeWidthStr;
    let app_context = create_test_app_context();
    app_context.store().set_me(1);
    let mut entry = create_mock_chat(5, "Rust");
    entry.kind = ChatKind::Group;
    entry.is_pinned = true;
    entry.unread_count = 3;
    entry.unread_mention_count = 1;
    entry.last_message = Some(MessageEntry::plain(
        9,
        TdMessageSender::User(1),
        "see you\nlater",
        1_700_000_000,
    ));

    let text = chat_row(&entry, &app_context, 40, true);
    let rows = row_text(&text);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[2], "", "a blank spacer separates chats");
    // Selected lines are highlighted, the spacer isn't
    let selected = app_context.look().theme.style(HighlightGroup::SelectedRow);
    assert_eq!(text.lines[0].style, selected);
    assert_eq!(text.lines[2].style, Style::default());
    // Every row fills the width so the badges and time line up at the right
    for row in &rows[..2] {
        assert_eq!(row.width(), 40, "{row:?}");
    }
    assert!(rows[0].starts_with("▸ 👥 Rust"), "{rows:?}");
    assert!(
        rows[1].contains("You: see you"),
        "only the first line: {rows:?}"
    );
    assert!(rows[1].trim_end().ends_with("📌 @  3"), "{rows:?}");

    // Unselected rows keep the marker's width blank
    let text = chat_row(&entry, &app_context, 40, false);
    assert!(row_text(&text)[0].starts_with("  👥 Rust"));
}

#[test]
fn chats_without_messages_say_so() {
    let app_context = create_test_app_context();
    let text = chat_row(&create_mock_chat(1, "New"), &app_context, 30, false);
    assert!(row_text(&text)[1].contains("No messages"));
}

#[test]
fn the_archive_row_lists_its_chats() {
    let app_context = create_test_app_context();
    let entry = ChatListEntry {
        chat_name: "Archived chats".to_owned(),
        kind: ChatKind::Archive,
        summary: Some("Old group, Old bot".to_owned()),
        unread_count: 2,
        ..ChatListEntry::default()
    };
    let rows = row_text(&chat_row(&entry, &app_context, 40, false));
    assert!(rows[0].contains("📦 Archived chats"), "{rows:?}");
    assert!(rows[1].contains("Old group, Old bot"), "{rows:?}");
    assert!(rows[1].ends_with(" 2 "), "{rows:?}");
}

#[test]
fn a_chat_marked_as_unread_has_an_empty_badge() {
    let app_context = create_test_app_context();
    let mut entry = create_mock_chat(1, "Ferris");
    entry.is_marked_as_unread = true;
    let rows = row_text(&chat_row(&entry, &app_context, 30, false));
    assert!(rows[1].ends_with("  "), "{rows:?}");
    let text = chat_row(&entry, &app_context, 30, false);
    let badge = text.lines[1].spans.last().unwrap();
    assert_eq!(
        badge.style,
        app_context
            .look()
            .theme
            .style(HighlightGroup::NotificationBadge)
    );
}

#[test]
fn a_draft_shows_instead_of_the_last_message_except_in_the_open_chat() {
    let app_context = create_test_app_context();
    let mut entry = create_mock_chat(5, "Ada");
    entry.last_message = Some(create_mock_message(1, "the last one"));
    entry.draft = "half\na thought".to_owned();
    let row = |app_context: &AppContext| row_text(&chat_row(&entry, app_context, 60, false));

    let lines = row(&app_context);
    assert!(lines[1].contains("Draft: half a thought"), "{lines:?}");
    assert!(!lines[1].contains("the last one"));

    app_context.store().set_open_chat_id_i64(5);
    let lines = row(&app_context);
    assert!(lines[1].contains("the last one"), "{lines:?}");
    assert!(!lines[1].contains("Draft:"));
}

#[test]
fn the_name_wins_over_the_time_when_the_row_is_narrow() {
    use tgrs_core::model::{MessageEntry, TdMessageSender};
    use unicode_width::UnicodeWidthStr;
    let app_context = create_test_app_context();
    let mut entry = create_mock_chat(5, "A rather long chat name");
    entry.last_message = Some(MessageEntry::plain(
        9,
        TdMessageSender::User(1),
        "hi",
        1_700_000_000,
    ));
    let time = tgrs_core::model::format_short_timestamp_at(
        1_700_000_000,
        app_context.today(),
        &jiff::tz::TimeZone::system(),
    );

    // Wide enough for both
    let rows = row_text(&chat_row(&entry, &app_context, 60, false));
    assert!(rows[0].contains("A rather long chat name"), "{rows:?}");
    assert!(rows[0].ends_with(&time), "{rows:?}");

    // The whole name fits, but not next to the time: the time goes
    let width = 4 + "A rather long chat name".width() + 2;
    let rows = row_text(&chat_row(&entry, &app_context, width, false));
    assert!(rows[0].contains("A rather long chat name"), "{rows:?}");
    assert!(!rows[0].contains(&time), "{rows:?}");
    assert_eq!(rows[0].width(), width, "{rows:?}");

    // Narrower still: the name is cut, with no time
    let rows = row_text(&chat_row(&entry, &app_context, 16, false));
    assert!(rows[0].contains("A rather"), "{rows:?}");
    assert!(rows[0].trim_end().ends_with('…'), "{rows:?}");
    assert!(!rows[0].contains(&time), "{rows:?}");
}

#[test]
fn the_preview_keeps_the_colon_after_the_author_or_drops_the_author() {
    let app_context = create_test_app_context();
    app_context.store().set_me(1);
    let message = create_mock_message(1, "hello there");
    let text = |width| -> String {
        preview_spans(
            &app_context.look().theme,
            &message_preview(Some(&message), true, app_context.store()),
            width,
        )
        .iter()
        .map(|span| span.content.as_ref())
        .collect()
    };
    assert_eq!(text(40), "You: hello there");
    // No room for a readable name: the text alone, without a cut one
    assert_eq!(text(8), "hello t…");
}

fn topic(topic_id: i32, name: &str, order: i64) -> TopicEntry {
    TopicEntry {
        chat_id: -100,
        topic_id,
        name: name.to_owned(),
        order,
        is_general: topic_id == 1,
        ..TopicEntry::default()
    }
}

#[test]
fn rows_show_the_icon_name_and_badges() {
    let app_context = create_test_app_context();
    let mut entry = topic(2, "Rust", 0);
    entry.is_pinned = true;
    entry.is_closed = true;
    entry.unread_count = 4;

    let text = topic_row(&entry, &app_context, 30, false, false);
    let rows = row_text(&text);

    assert_eq!(text.lines.len(), usize::from(ROWS));
    assert!(rows[0].contains("💬 Rust 🔒"), "{rows:?}");
    assert!(rows[1].contains("No messages"), "{rows:?}");
    assert!(rows[1].ends_with("📌  4 "), "{rows:?}");
    assert!(
        row_text(&topic_row(
            &topic(1, "General", 0),
            &app_context,
            30,
            false,
            false
        ))[0]
            .contains("# General")
    );
}

#[test]
fn a_topic_s_draft_shows_unless_it_is_open() {
    let app_context = create_test_app_context();
    let mut entry = topic(3, "Rust", 1);
    entry.draft = "unsent".to_owned();
    let second_line = |open| row_text(&topic_row(&entry, &app_context, 50, false, open))[1].clone();
    assert!(second_line(false).contains("Draft: unsent"));
    assert!(!second_line(true).contains("Draft:"));
}

#[test]
fn an_empty_pane_says_so_in_its_frame() {
    use ratatui::{Terminal, backend::TestBackend, widgets::ListState};

    let theme = Theme::default();
    let props = PaneProps {
        title: "Topics".to_owned(),
        focused: false,
        empty: Some("Loading topics…".to_owned()),
        rows: vec![],
    };
    let mut terminal = Terminal::new(TestBackend::new(24, 4)).unwrap();
    let mut inner = None;
    terminal
        .draw(|frame| {
            inner = Some(render_pane(
                frame,
                frame.area(),
                &theme,
                &props,
                &mut ListState::default(),
            ));
        })
        .unwrap();
    let lines = crate::ui::tests::buffer_lines(terminal.backend().buffer());
    assert!(lines[0].contains("Topics"), "{lines:?}");
    // A blank line under the title, as above the rows
    assert_eq!(lines[1], "│                      │");
    assert_eq!(lines[2], "│Loading topics…       │");
    assert_eq!(inner.map(|rect| rect.y), Some(2));
}

#[test]
fn a_pane_lays_its_rows_out_at_its_width_and_scrolls() {
    use ratatui::{Terminal, backend::TestBackend, widgets::ListState};

    let app_context = create_test_app_context();
    let look = app_context.look();
    let theme = &look.theme;
    let rows: Vec<Props> = (1..=3)
        .map(|id| {
            chat_props(
                &create_mock_chat(id, &format!("Chat {id}")),
                app_context.store(),
                app_context.today(),
            )
        })
        .collect();
    let props = PaneProps {
        title: "Chats".to_owned(),
        focused: true,
        empty: None,
        rows,
    };
    let mut state = ListState::default().with_selected(Some(2));
    let mut terminal = Terminal::new(TestBackend::new(30, 6)).unwrap();
    terminal
        .draw(|frame| {
            render_pane(frame, frame.area(), theme, &props, &mut state);
        })
        .unwrap();
    let lines = crate::ui::tests::buffer_lines(terminal.backend().buffer());
    // Three rows to a chat: only the selected one fits under the title
    assert!(lines[2].contains("Chat 3"), "{lines:?}");
    assert_eq!(state.offset(), 2);
}
