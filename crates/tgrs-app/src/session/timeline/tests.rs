use tgrs_core::model::{Media, MediaKind, MessageContentType, TextSpan};

use super::*;

/// 2026-12-15 06:00 UTC: far from midnight in every time zone.
const BASE: i32 = 1_797_314_400;
const DAY: i32 = 86_400;
const ME: i64 = 1;
const ALICE: i64 = 2;

fn msg(id: i64, from: i64, at: i32) -> MessageEntry {
    MessageEntry::plain(id, TdMessageSender::User(from), "hi", at)
}

/// A photo from Alice in the album `album_id`.
fn photo(id: i64, album_id: i64) -> MessageEntry {
    let media = Media {
        kind: MediaKind::Photo,
        file_name: format!("p{id}.jpg"),
        width: 800,
        height: 600,
        ..Media::default()
    };
    MessageEntry::with_media(id, TdMessageSender::User(ALICE), media, BASE + id as i32)
        .with_media_album_id(Some(album_id))
}

fn layout(last_read_inbox: i64) -> RowLayout {
    RowLayout {
        today: day_label(BASE + DAY),
        me: ME,
        last_read_inbox,
        today_text: "Today".to_owned(),
        group_gap: GROUP_GAP_SECS,
        tz: None,
    }
}

fn message_row(idx: usize, is_grouped: bool, is_last_in_group: bool) -> TimelineRow {
    TimelineRow::Message {
        msg_index: idx,
        album_indices: Vec::new(),
        is_grouped,
        is_last_in_group,
    }
}

#[test]
fn rows_have_day_pills_groups_and_today() {
    let messages = vec![
        msg(1, ALICE, BASE),
        msg(2, ALICE, BASE + 60),
        msg(3, ME, BASE + 120),
        msg(4, ME, BASE + DAY),
    ];
    let rows = build_rows(&messages, &layout(0));
    assert_eq!(
        rows,
        vec![
            TimelineRow::DateDivider(day_label(BASE)),
            message_row(0, false, false),
            message_row(1, true, true),
            message_row(2, false, true),
            TimelineRow::DateDivider("Today".to_owned()),
            message_row(3, false, true),
        ]
    );
}

#[test]
fn a_long_gap_starts_a_new_group() {
    let messages = vec![
        msg(1, ALICE, BASE),
        msg(2, ALICE, BASE + GROUP_GAP_SECS + 1),
    ];
    let rows = build_rows(&messages, &layout(0));
    assert_eq!(rows[1], message_row(0, false, true));
    assert_eq!(rows[2], message_row(1, false, true));
}

#[test]
fn unread_divider_counts_incoming_messages_only() {
    let messages = vec![
        msg(1, ALICE, BASE),
        msg(2, ME, BASE + 10),
        msg(3, ALICE, BASE + 20),
        msg(4, ALICE, BASE + 30),
    ];
    let rows = build_rows(&messages, &layout(2));
    assert_eq!(rows[3], TimelineRow::UnreadDivider(2));
    assert_eq!(rows[4], message_row(2, false, false));
}

#[test]
fn no_unread_divider_without_a_read_mark() {
    let rows = build_rows(&[msg(1, ALICE, BASE)], &layout(0));
    assert!(
        !rows
            .iter()
            .any(|r| matches!(r, TimelineRow::UnreadDivider(_)))
    );
}

#[test]
fn refresh_reports_only_the_rows_that_changed() {
    let mut t = TimelineState::default();
    let first = t.refresh(vec![msg(5, ALICE, BASE)], &layout(0));
    assert_eq!(
        first,
        (
            TimelineChange::Reset { len: 2 },
            Some(TimelineScroll::Bottom)
        )
    );
    let prepended = t.refresh(
        vec![
            msg(3, ALICE, BASE - DAY),
            msg(4, ALICE, BASE - DAY + 1),
            msg(5, ALICE, BASE),
        ],
        &layout(0),
    );
    assert_eq!(
        prepended,
        (
            TimelineChange::Spliced {
                start: 0,
                old: 0,
                new: 3
            },
            None
        )
    );
    let replaced = t.refresh(
        vec![
            msg(3, ALICE, BASE - DAY),
            msg(4, ALICE, BASE - DAY + 1),
            msg(5, ALICE, BASE),
            msg(6, ALICE, BASE + 1),
        ],
        &layout(0),
    );
    assert_eq!(
        replaced,
        (
            TimelineChange::Spliced {
                start: 5,
                old: 0,
                new: 1
            },
            None
        )
    );
}

#[test]
fn jump_highlights_a_loaded_message_only() {
    let mut t = TimelineState::default();
    t.refresh(
        vec![msg(1, ALICE, BASE), msg(2, ALICE, BASE + DAY)],
        &layout(0),
    );
    assert_eq!(t.jump_to(2), Some(TimelineScroll::Row(3)));
    assert_eq!(t.highlighted, Some(2));
    assert_eq!(t.jump_to(99), None);
    assert_eq!(t.highlighted, Some(2));
}

#[test]
fn selection_toggles_ranges_and_sorts() {
    let mut t = TimelineState::default();
    t.refresh(
        vec![
            msg(1, ALICE, BASE),
            msg(2, ALICE, BASE + 1),
            msg(3, ME, BASE + 2),
        ],
        &layout(0),
    );
    t.select_range(3, 2);
    assert_eq!(t.selected_ids(), vec![2, 3]);
    t.toggle_selected(2);
    t.toggle_selected(1);
    assert_eq!(t.selected_ids(), vec![1, 3]);
    let ids: Vec<i64> = t.selected_messages().iter().map(|m| m.id()).collect();
    assert_eq!(ids, vec![1, 3]);
}

#[test]
fn last_own_text_message_skips_others() {
    let mut t = TimelineState::default();
    t.refresh(vec![msg(1, ME, BASE), msg(2, ALICE, BASE + 1)], &layout(0));
    assert_eq!(t.last_own_text_message(ME).map(MessageEntry::id), Some(1));
    assert_eq!(t.last_own_text_message(42).map(MessageEntry::id), None);
}

#[test]
fn chat_switch_forgets_per_chat_state() {
    let mut t = TimelineState::default();
    t.refresh(vec![msg(1, ALICE, BASE)], &layout(0));
    t.toggle_selected(1);
    t.highlighted = Some(1);
    t.reply_returns.push(1);
    t.clear_for_chat_switch();
    assert!(t.rows.is_empty() && t.selected.is_empty() && t.reply_returns.is_empty());
    assert_eq!(t.highlighted, None);
}

#[test]
fn a_page_is_asked_for_once() {
    let now = Instant::now();
    let mut t = TimelineState::default();
    assert!(!t.ask_more(Edge::Older, now));
    t.refresh(vec![msg(5, ALICE, BASE)], &layout(0));
    assert!(t.ask_more(Edge::Older, now));
    assert!(!t.ask_more(Edge::Older, now));
    assert!(t.ask_more(Edge::Older, now + RETRY_AFTER));
    // Something came: the next page can be asked for
    t.refresh(vec![msg(4, ALICE, BASE), msg(5, ALICE, BASE)], &layout(0));
    assert!(t.ask_more(Edge::Older, now + RETRY_AFTER));
}

#[test]
fn newer_messages_are_missing_only_after_a_jump_back() {
    let now = Instant::now();
    let mut t = TimelineState::default();
    t.refresh(vec![msg(50, ALICE, BASE)], &layout(0));
    assert!(!t.misses_newer() && !t.ask_more(Edge::Newer, now));
    t.refresh(vec![msg(5, ALICE, BASE)], &layout(0));
    assert!(t.misses_newer() && t.ask_more(Edge::Newer, now));
    t.clear_for_chat_switch();
    t.refresh(vec![msg(5, ALICE, BASE)], &layout(0));
    assert!(!t.misses_newer());
}

#[test]
fn consecutive_media_with_same_album_id_fold_into_one_row_and_row_of_finds_every_tile() {
    let mut t = TimelineState::default();
    t.refresh(
        vec![
            photo(10, 777),
            photo(11, 777),
            photo(12, 777),
            msg(13, ALICE, BASE + 20),
        ],
        &layout(0),
    );
    // DateDivider + 1 folded album row + 1 text message row
    assert_eq!(t.rows.len(), 3);
    assert_eq!(
        t.rows[1],
        TimelineRow::Message {
            msg_index: 0,
            album_indices: vec![0, 1, 2],
            is_grouped: false,
            is_last_in_group: false,
        }
    );
    assert_eq!(t.row_of(10), Some(1));
    assert_eq!(t.row_of(11), Some(1));
    assert_eq!(t.row_of(12), Some(1));
    assert_eq!(t.row_of(13), Some(2));
}

#[test]
fn an_album_is_selected_as_a_whole() {
    let mut t = TimelineState::default();
    let mut last = photo(12, 777);
    last.set_parsed_content(
        vec![vec![], vec![TextSpan::plain("The caption of all")]],
        MessageContentType::Media(last.media().cloned().unwrap()),
        None,
    );
    let album = [photo(10, 777), photo(11, 777), last];
    let mut messages = vec![msg(9, ME, BASE)];
    messages.extend(album);
    messages.push(msg(13, ME, BASE + 20));
    t.refresh(messages, &layout(0));
    // The row is that of the picture with the caption
    let shown = TimelineRow::Message {
        msg_index: 3,
        album_indices: vec![1, 2, 3],
        is_grouped: false,
        is_last_in_group: true,
    };
    assert!(t.rows.contains(&shown), "{:?}", t.rows);

    t.toggle_row(12);
    assert_eq!(t.selected_ids(), [10, 11, 12]);
    // What is left of it goes, whichever picture was pressed
    t.toggle_row(10);
    assert!(t.selected.is_empty());
    t.toggle_selected(11);
    t.toggle_row(12);
    assert_eq!(t.selected_ids(), [10, 11, 12]);
    t.selected.clear();
    t.select_row(11);
    assert_eq!(t.selected_ids(), [10, 11, 12]);
    t.selected.clear();
    // The pointer went from the album to the message under it, and from the one over it
    t.select_range(12, 13);
    assert_eq!(t.selected_ids(), [10, 11, 12, 13]);
    t.selected.clear();
    t.select_range(9, 11);
    assert_eq!(t.selected_ids(), [9, 10, 11, 12]);
}

#[test]
fn prior_year_same_month_day_is_not_labeled_today_and_last_own_skips_stickers() {
    let mut t = TimelineState::default();
    let one_year_ago = BASE + DAY - 365 * DAY;
    t.refresh(vec![msg(1, ALICE, one_year_ago)], &layout(0));
    assert!(
        matches!(&t.rows[0], TimelineRow::DateDivider(label) if label != "Today" && label.contains("2025")),
        "unexpected divider: {:?}",
        t.rows[0]
    );

    let sticker = tgrs_core::model::Media {
        kind: tgrs_core::model::MediaKind::Sticker,
        file: tgrs_core::model::MediaFile::default(),
        file_name: String::new(),
        mime_type: "image/webp".into(),
        duration_secs: 0,
        width: 512,
        height: 512,
        minithumbnail: None,
        preview: None,
        thumbnail: None,
        ..tgrs_core::model::Media::default()
    };
    let own_text = msg(10, ME, BASE);
    let own_sticker = MessageEntry::with_media(11, TdMessageSender::User(ME), sticker, BASE + 1);
    t.refresh(vec![own_text, own_sticker], &layout(0));
    assert_eq!(t.last_own_text_message(ME).map(MessageEntry::id), Some(10));
}
