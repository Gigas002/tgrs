use super::*;
use crate::ui::tests::create_mock_media_message;

fn message(sender: i64, timestamp: i32) -> MessageEntry {
    MessageEntry::plain(1, TdMessageSender::User(sender), "text", timestamp)
}

// 2023-11-14 12:00 UTC: far from midnight in every time zone but a few
const NOON: i32 = 1_699_963_200;

#[test]
fn author_groups_break_on_sender_and_gaps() {
    let first = message(1, NOON);
    assert!(starts_author_group(None, &first));
    assert!(!starts_author_group(Some(&first), &message(1, NOON + 60)));
    assert!(starts_author_group(Some(&first), &message(2, NOON + 60)));
    let late = message(1, NOON + AUTHOR_GROUP_MAX_GAP_SECS);
    assert!(starts_author_group(Some(&first), &late));
    assert!(starts_new_day(Some(&first), &message(1, NOON + 86_400)));
    assert!(!starts_new_day(Some(&first), &message(1, NOON + 60)));
}

#[test]
fn attachments_are_labelled_with_name_and_size() {
    let entry = create_mock_media_message(1, "report.zip");
    assert_eq!(
        attachment_label(entry.media().unwrap()),
        "[file: report.zip] 2.0 KiB"
    );
}

#[test]
fn long_text_is_cut_with_an_ellipsis() {
    assert_eq!(truncate_display_width("short", 10), "short");
    assert_eq!(truncate_display_width("abcdefgh", 5), "abcd…");
    // Wide characters count as two columns
    assert_eq!(truncate_display_width("日本語テキスト", 7), "日本語…");
}

#[test]
fn links_mentions_and_code_use_their_theme_groups() {
    let theme = Theme::default();
    let body = ContentStyle::message_body(&theme);
    let link = TextStyle {
        link: true,
        ..TextStyle::default()
    };
    let mention = TextStyle {
        mention: true,
        ..TextStyle::default()
    };
    let code = TextStyle {
        code: true,
        ..TextStyle::default()
    };
    let expected = |group| {
        theme
            .style(HighlightGroup::MessageBody)
            .patch(theme.style(group))
    };
    assert_eq!(body.merge(link), expected(HighlightGroup::MessageLink));
    assert_eq!(body.merge(mention), expected(HighlightGroup::MentionOther));
    assert_eq!(body.merge(code), expected(HighlightGroup::InlineCode));

    // Previews keep their own color and only mark the text
    let preview = ContentStyle::from(Style::default());
    assert_eq!(
        preview.merge(link),
        Style::default().add_modifier(Modifier::UNDERLINED)
    );
}

/// A message's time reads against the context's day, not the system's.
#[test]
fn the_timestamp_reads_against_the_clocks_day() {
    use std::sync::Arc;

    use crate::{app::context::AppContext, ui::clock::ManualClock};

    let day = local_time(NOON).date();
    let time = local_time(NOON).strftime("%H:%M").to_string();
    let shown = |today| {
        let app_context = AppContext::for_tests_with_clock(Arc::new(ManualClock::on(today)));
        full_props(&message(1, NOON), false, &app_context, true).time
    };
    assert_eq!(shown(day), time);
    assert_eq!(shown(day.tomorrow().unwrap()), format!("Yesterday {time}"));
}

fn row() -> MessageRow {
    MessageRow {
        show_header: true,
        ..MessageRow::default()
    }
}

#[test]
fn your_message_carries_its_receipt_and_a_media_message_its_label() {
    let app_context = crate::ui::tests::create_test_app_context();
    app_context.store().set_me(1);
    let props = props(&message(1, NOON), row(), &app_context, 40);
    let header = props.header.expect("a header");
    assert!(header.mine);
    assert_eq!(header.read, Some(false));
    assert_eq!(props.attachment, None);
    assert_eq!(props.card, None);

    let media = create_mock_media_message(2, "report.zip");
    let media_props = super::props(
        &media,
        MessageRow {
            selected: true,
            ..MessageRow::default()
        },
        &app_context,
        40,
    );
    assert_eq!(
        media_props.attachment.as_deref(),
        Some("[file: report.zip] 2.0 KiB")
    );
    // The media summary line is replaced by the label
    assert_eq!(media_props.text, media.content()[1..]);
    assert!(media_props.header.is_none());
    assert!(media_props.card.is_some());
}

fn plain(text: &str) -> Props {
    Props {
        date: None,
        unread_divider: false,
        header: None,
        reply: None,
        attachment: None,
        text: vec![vec![tgrs_core::model::TextSpan {
            text: text.to_owned(),
            style: TextStyle::default(),
            url: None,
        }]],
        preview_rows: 0,
        pinned: false,
        reactions: Vec::new(),
        reply_target: false,
        card: None,
        bottom_gap: false,
    }
}

fn text_of(lines: &[Line<'_>]) -> Vec<String> {
    lines.iter().map(ToString::to_string).collect()
}

#[test]
fn the_date_and_unread_lines_come_before_the_message() {
    let props = Props {
        date: Some(" 2026-12-06 ".to_owned()),
        unread_divider: true,
        preview_rows: 2,
        ..plain("hi")
    };
    let laid_out = render(&props, &Theme::default(), 20);
    let lines = text_of(&laid_out.lines);
    assert_eq!(lines[0], "──── 2026-12-06 ────");
    assert_eq!(lines[1], "─────────────── New ");
    assert_eq!(lines[2], "  hi");
    // After the two separators and the text
    assert_eq!(laid_out.preview_row, Some(3));
}

#[test]
fn a_selected_message_without_header_is_framed_with_its_time_below() {
    let props = Props {
        card: Some("12:00".to_owned()),
        preview_rows: 1,
        ..plain("hi")
    };
    let laid_out = render(&props, &Theme::default(), 20);
    let lines = text_of(&laid_out.lines);
    assert_eq!(lines.len(), 4, "{lines:?}");
    assert!(
        lines[0].starts_with('╭') || lines[0].starts_with('┌'),
        "{lines:?}"
    );
    assert!(lines[1].contains("hi"), "{lines:?}");
    assert!(lines[3].contains(" 12:00 "), "{lines:?}");
    // The top border pushes the preview down a row
    assert_eq!(laid_out.preview_row, Some(2));
}

#[test]
fn a_message_in_full_says_whether_yours_was_seen() {
    let app_context = crate::ui::tests::create_test_app_context();
    let shown = |is_unread| full_props(&message(1, NOON), true, &app_context, is_unread);
    let sent = shown(true);
    let seen = shown(false);
    assert_ne!(sent.status, seen.status);
    assert!(!sent.status.is_empty());
    assert!(
        full_props(&message(1, NOON), false, &app_context, true)
            .status
            .is_empty()
    );
}
