mod pinned_order {
    use crate::model::{PinMoveError, move_pinned};

    #[test]
    fn a_pinned_chat_swaps_with_its_neighbour() {
        assert_eq!(move_pinned(&[1, 2, 3], 2, true), Ok(vec![2, 1, 3]));
        assert_eq!(move_pinned(&[1, 2, 3], 2, false), Ok(vec![1, 3, 2]));
        assert_eq!(move_pinned(&[1, 2], 2, true), Ok(vec![2, 1]));
    }

    #[test]
    fn ends_and_unpinned_chats_stay_put() {
        assert_eq!(move_pinned(&[1, 2, 3], 1, true), Err(PinMoveError::AtEdge));
        assert_eq!(move_pinned(&[1, 2, 3], 3, false), Err(PinMoveError::AtEdge));
        assert_eq!(move_pinned(&[1], 1, false), Err(PinMoveError::AtEdge));
        assert_eq!(move_pinned(&[1, 2], 9, true), Err(PinMoveError::NotPinned));
        assert_eq!(move_pinned(&[], 9, false), Err(PinMoveError::NotPinned));
    }
}

mod timestamps {
    use jiff::ZonedDateTime;
    use jiff::civil::{Date, date};
    use jiff::tz::TimeZone;

    use crate::model::{format_short_timestamp_on, format_timestamp_on};

    const TODAY: Date = date(2026, 3, 2);

    /// `y-m-d h:m` at UTC+3, so the date is the local one, not UTC's.
    fn at(y: i16, m: i8, d: i8, hour: i8, minute: i8) -> ZonedDateTime {
        date(y, m, d)
            .at(hour, minute, 0, 0)
            .to_zoned_datetime(TimeZone::fixed(jiff::tz::offset(3)))
            .unwrap()
    }

    #[test]
    fn full_timestamps_name_today_and_yesterday() {
        assert_eq!(format_timestamp_on(&at(2026, 3, 2, 0, 5), TODAY), "00:05");
        assert_eq!(
            format_timestamp_on(&at(2026, 3, 1, 23, 59), TODAY),
            "Yesterday 23:59"
        );
        assert_eq!(
            format_timestamp_on(&at(2026, 2, 28, 9, 0), TODAY),
            "2026-02-28 09:00"
        );
        // Yesterday across a month end, February's 28th.
        assert_eq!(
            format_timestamp_on(&at(2026, 2, 28, 9, 0), date(2026, 3, 1)),
            "Yesterday 09:00"
        );
    }

    #[test]
    fn short_timestamps_use_the_weekday_within_a_week() {
        assert_eq!(
            format_short_timestamp_on(&at(2026, 3, 2, 8, 30), TODAY),
            "08:30"
        );
        assert_eq!(
            format_short_timestamp_on(&at(2026, 3, 1, 8, 30), TODAY),
            "Sun"
        );
        assert_eq!(
            format_short_timestamp_on(&at(2026, 2, 24, 8, 30), TODAY),
            "Tue"
        );
        assert_eq!(
            format_short_timestamp_on(&at(2026, 2, 23, 8, 30), TODAY),
            "2026-02-23"
        );
        // A clock that ran ahead (a message "from tomorrow") shows the date.
        assert_eq!(
            format_short_timestamp_on(&at(2026, 3, 3, 8, 30), TODAY),
            "2026-03-03"
        );
    }
}

mod folder_filter {
    use crate::model::{ChatFolderFilter, ChatKind, ChatListEntry};

    fn entry(kind: ChatKind, unread: i32, marked: bool) -> ChatListEntry {
        ChatListEntry {
            kind,
            unread_count: unread,
            is_marked_as_unread: marked,
            ..ChatListEntry::default()
        }
    }

    #[test]
    fn matches_expected_chat_kinds_and_unread_state() {
        let priv_read = entry(ChatKind::Private, 0, false);
        let priv_unread = entry(ChatKind::Private, 3, false);
        let bot_marked = entry(ChatKind::Bot, 0, true);
        let group = entry(ChatKind::Group, 1, false);
        let channel = entry(ChatKind::Channel, 0, false);

        assert!(ChatFolderFilter::All.matches(&priv_read));
        assert!(ChatFolderFilter::All.matches(&channel));

        assert!(!ChatFolderFilter::Unread.matches(&priv_read));
        assert!(ChatFolderFilter::Unread.matches(&priv_unread));
        assert!(ChatFolderFilter::Unread.matches(&bot_marked));
        assert!(ChatFolderFilter::Unread.matches(&group));

        assert!(ChatFolderFilter::Personal.matches(&priv_read));
        assert!(ChatFolderFilter::Personal.matches(&bot_marked));
        assert!(!ChatFolderFilter::Personal.matches(&group));
        assert!(!ChatFolderFilter::Personal.matches(&channel));

        assert!(ChatFolderFilter::Groups.matches(&group));
        assert!(!ChatFolderFilter::Groups.matches(&priv_read));
        assert!(!ChatFolderFilter::Groups.matches(&channel));

        assert!(ChatFolderFilter::Channels.matches(&channel));
        assert!(!ChatFolderFilter::Channels.matches(&group));

        assert!(ChatFolderFilter::Archived.matches(&priv_read));
    }
}

mod reply_return_stack {
    use crate::model::ReplyReturnStack;

    #[test]
    fn pushes_pops_deduplicates_and_clears() {
        let mut stack = ReplyReturnStack::default();
        assert!(stack.is_empty());
        stack.push(0); // ignored
        assert!(stack.is_empty());

        stack.push(100);
        stack.push(100); // consecutive duplicate ignored
        stack.push(200);
        assert_eq!(stack.pop(), Some(200));
        assert_eq!(stack.pop(), Some(100));
        assert_eq!(stack.pop(), None);

        stack.push(300);
        stack.clear();
        assert!(stack.is_empty());
    }
}

mod formatted_entities {
    use crate::model::{MessageContentType, MessageEntry, TdMessageSender, TextSpan, TextStyle};

    #[test]
    fn detects_spoilers_and_extracts_code_blocks() {
        let entry = MessageEntry::from_parts(
            1,
            TdMessageSender::User(7),
            vec![vec![
                TextSpan::plain("Run "),
                TextSpan::styled("cargo test", TextStyle::CODE),
                TextSpan::plain(" and hide "),
                TextSpan::styled("secret", TextStyle::SPOILER),
            ]],
            MessageContentType::Text,
            None,
            None,
            0,
            false,
            false,
            Vec::new(),
            true,
        );
        assert!(entry.has_spoiler());
        assert_eq!(entry.code_blocks_text().as_deref(), Some("cargo test"));
        assert!(!MessageEntry::plain(2, TdMessageSender::User(7), "plain", 0).has_spoiler());
        assert_eq!(
            MessageEntry::plain(2, TdMessageSender::User(7), "plain", 0).code_blocks_text(),
            None
        );
    }

    #[test]
    fn transfer_percent_and_audience_next_do_not_overflow_or_panic() {
        use crate::model::{
            Audience, Media, MediaFile, MediaKind, Transfer, TransferPurpose, TransferState,
        };
        // Regression: `Transfer::percent` overflowed `i64` for sizes > i64::MAX / 100
        // and `Audience::next(&[])` panicked with divide-by-zero.
        let mut t = Transfer::new(
            Media {
                kind: MediaKind::Document,
                file: MediaFile {
                    id: 1,
                    local_path: String::new(),
                    is_downloaded: false,
                    size: i64::MAX - 1,
                },
                preview: None,
                thumbnail: None,
                minithumbnail: None,
                file_name: "huge.bin".to_owned(),
                mime_type: String::new(),
                width: 0,
                height: 0,
                duration_secs: 0,
                ..Media::default()
            },
            TransferPurpose::Open,
            1,
        );
        t.downloaded = (i64::MAX - 1) / 2;
        t.state = TransferState::Downloading;
        assert_eq!(t.percent(), Some(50));
        assert_eq!(Audience::Contacts.next(&[]), Audience::Contacts);
    }
}
