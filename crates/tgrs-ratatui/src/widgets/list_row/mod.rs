//! A row of the chat, archive and topic lists: the selection marker, the icon and name
//! with the time of the last message, then a preview of that message with the badges,
//! and a blank line that keeps it apart from the next row.
//!
//! ```text
//! ▸ 👥 Rust ●                      12:30
//!      Ferris: hello there        📌 @  3
//! ```

use jiff::civil::Date;
use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span, Text},
    widgets::{List, ListDirection, ListState, Paragraph},
};
use tgrs_assets::Icon;
use tgrs_client::store::Store;
use tgrs_core::model::{ChatListEntry, MessageEntry, TopicEntry, format_short_timestamp_on};
use tgrs_i18n::t;
use tgrs_ratatui_ui::atoms::pane;
use unicode_width::UnicodeWidthStr;

use crate::{
    settings::{HighlightGroup, Theme},
    widgets::message,
};

/// Rows each list row takes: its two lines and a blank spacer.
pub const ROWS: u16 = 3;

/// Before the text of an unsent message.
pub fn draft_label() -> &'static str {
    t!("tui-list-row-draft")
}

/// A list row, as plain values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Props {
    /// The kind of chat or topic.
    pub icon: String,
    /// Its name.
    pub name: String,
    /// How the name reads.
    pub look: Look,
    /// After the name.
    pub mark: Option<Mark>,
    /// The time of the last message, if there is one.
    pub time: Option<String>,
    /// The second line.
    pub preview: Preview,
    /// At the end of the second line.
    pub badges: Badges,
}

/// How a row's name reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// Nothing to tell.
    Normal,
    /// Something unread.
    Unread,
    /// Muted, unread or not.
    Muted,
    /// The topic that is open.
    Open,
}

/// What follows a row's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// The person is online.
    Online,
    /// The topic is closed.
    Closed,
}

/// A row's second line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Preview {
    /// A summary given in its place.
    Summary(String),
    /// An unsent message.
    Draft(String),
    /// The last message's first line, after its author's name when it's worth saying.
    Message {
        /// "You", or the sender in a group.
        author: Option<String>,
        /// The first line of the text.
        text: String,
    },
    /// No message to show: what to say instead.
    Empty(String),
}

/// The badges at the end of a row.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Badges {
    /// Pinned.
    pub pinned: bool,
    /// Unread mentions.
    pub mention: bool,
    /// Unread messages.
    pub unread: i32,
    /// Muted: the counts are dimmed.
    pub muted: bool,
    /// Marked as unread with no unread message: an empty badge.
    pub marked_unread: bool,
}

/// The row of chat `entry`, with times as seen on `today`.
pub fn chat_props(entry: &ChatListEntry, store: &Store, today: Date) -> Props {
    let unread = entry.unread_count > 0 || entry.is_marked_as_unread;
    let look = if entry.is_muted {
        Look::Muted
    } else if unread {
        Look::Unread
    } else {
        Look::Normal
    };
    let online = entry.is_online;
    // An unsent message shows instead of the last one, like in Telegram,
    // except in the open chat, where it's in the prompt
    let open_id = store.open_chat_id().as_i64();
    let draft =
        (!entry.draft.trim().is_empty() && entry.chat_id != open_id).then(|| entry.draft.clone());
    let preview = match (&entry.summary, draft) {
        (Some(summary), _) => Preview::Summary(summary.clone()),
        (None, Some(draft)) => Preview::Draft(draft),
        (None, None) => message_preview(entry.last_message.as_ref(), entry.kind.is_group(), store),
    };
    Props {
        icon: entry.kind.icon().to_owned(),
        name: entry.chat_name.clone(),
        look,
        mark: online.then_some(Mark::Online),
        time: time(entry.last_message.as_ref(), today),
        preview,
        badges: Badges {
            pinned: entry.is_pinned,
            mention: entry.unread_mention_count > 0,
            unread: entry.unread_count,
            muted: entry.is_muted,
            marked_unread: entry.is_marked_as_unread && entry.unread_count == 0,
        },
    }
}

/// The row of `topic`, `open` or not, with times as seen on `today`.
pub fn topic_props(topic: &TopicEntry, store: &Store, today: Date, open: bool) -> Props {
    let look = if topic.is_muted {
        Look::Muted
    } else if topic.unread_count > 0 {
        Look::Unread
    } else if open {
        Look::Open
    } else {
        Look::Normal
    };
    // An unsent message shows instead of the last one, except in the open
    // topic, where it's in the prompt
    let preview = if !open && !topic.draft.trim().is_empty() {
        Preview::Draft(topic.draft.clone())
    } else {
        message_preview(topic.last_message.as_ref(), true, store)
    };
    Props {
        icon: topic.icon().to_owned(),
        name: topic.name.clone(),
        look,
        mark: topic.is_closed.then_some(Mark::Closed),
        time: time(topic.last_message.as_ref(), today),
        preview,
        badges: Badges {
            pinned: topic.is_pinned,
            mention: topic.unread_mention_count > 0,
            unread: topic.unread_count,
            muted: topic.is_muted,
            marked_unread: false,
        },
    }
}

/// The short time of `last_message`, as seen on `today`.
fn time(last_message: Option<&MessageEntry>, today: Date) -> Option<String> {
    last_message.map(|message| {
        format_short_timestamp_on(&crate::ui::clock::local_time(message.timestamp()), today)
    })
}

/// `You: text`, `Name: text` in groups, or the text of the last message.
pub fn message_preview(
    last_message: Option<&MessageEntry>,
    is_group: bool,
    store: &Store,
) -> Preview {
    let text = last_message
        .map(|message| message.message_content_to_string())
        .unwrap_or_default();
    let first_line = text.lines().map(str::trim).find(|line| !line.is_empty());
    let (Some(message), Some(first_line)) = (last_message, first_line) else {
        return Preview::Empty(t!("tui-list-row-no-messages").to_owned());
    };
    let author = if message.sender_id() == store.me() {
        Some(t!("tui-list-row-you").to_owned())
    } else if is_group {
        store.try_name_from_chats_or_users(message.sender_id())
    } else {
        None
    };
    Preview::Message {
        author,
        text: first_line.to_owned(),
    }
}

/// `props` laid out `width` columns wide, highlighted when `selected`.
pub fn render(props: &Props, theme: &Theme, width: usize, selected: bool) -> Text<'static> {
    let marker = pane::selection_marker(theme, selected);
    let icon = format!("{} ", props.icon);
    let indent = marker.width() + icon.width();

    // Line 1: icon, name, mark ... time
    let time: Vec<Span<'static>> = props
        .time
        .iter()
        .map(|time| Span::styled(time.clone(), theme.style(HighlightGroup::Timestamp)))
        .collect();
    let mark_span =
        |icon: Icon, group| Span::styled(format!(" {}", icon.glyph()), theme.style(group));
    let mark = props.mark.map(|mark| match mark {
        Mark::Online => mark_span(Icon::Online, HighlightGroup::PresenceOnline),
        Mark::Closed => mark_span(Icon::Lock, HighlightGroup::Muted),
    });
    let mark_width = mark.as_ref().map_or(0, Span::width);
    let name_group = match props.look {
        Look::Normal => HighlightGroup::Normal,
        Look::Unread => HighlightGroup::NavigationUnread,
        Look::Muted => HighlightGroup::MutedChat,
        Look::Open => HighlightGroup::Strong,
    };
    let (name, time) = name_and_time(&props.name, time, width.saturating_sub(indent + mark_width));
    let mut first = vec![
        marker,
        Span::styled(icon, theme.style(HighlightGroup::ChatTypeMarker)),
        Span::styled(name, theme.style(name_group)),
    ];
    first.extend(mark);

    // Line 2: preview ... badges
    let badges = badge_spans(theme, props.badges);
    let badges_width: usize = badges.iter().map(Span::width).sum();
    let preview_width = width.saturating_sub(indent + badges_width + 1).max(1);
    let mut second = vec![Span::raw(" ".repeat(indent))];
    second.extend(preview_spans(theme, &props.preview, preview_width));

    let mut lines = vec![spread(first, time, width), spread(second, badges, width)];
    if selected {
        // Not the spacer, so the highlight stays on the row itself
        for line in &mut lines {
            line.style = theme.style(HighlightGroup::SelectedRow);
        }
    }
    lines.push(Line::default());
    Text::from(lines)
}

/// A framed pane of rows, as plain values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneProps {
    /// The frame's title.
    pub title: String,
    /// Whether the pane has the focus.
    pub focused: bool,
    /// What to say when there are no rows; nothing when None.
    pub empty: Option<String>,
    /// The rows, top to bottom.
    pub rows: Vec<Props>,
}

/// Draws `props` framed in `area`, scrolled by `state`, which the list updates and whose
/// selection is highlighted; where the rows go, for the mouse.
pub fn render_pane(
    frame: &mut Frame<'_>,
    area: Rect,
    theme: &Theme,
    props: &PaneProps,
    state: &mut ListState,
) -> Rect {
    let block = pane::list_block(theme, pane::title(&props.title), props.focused);
    let inner = block.inner(area);
    if props.rows.is_empty()
        && let Some(empty) = &props.empty
    {
        let placeholder = Paragraph::new(Line::styled(
            empty.clone(),
            theme.style(HighlightGroup::Placeholder),
        ))
        .block(block);
        frame.render_widget(placeholder, area);
        return inner;
    }
    let width = usize::from(inner.width);
    let selected = state.selected();
    let items = props
        .rows
        .iter()
        .enumerate()
        .map(|(index, row)| render(row, theme, width, selected == Some(index)));
    // The selection is drawn by the rows: marker and highlighted background
    let list = List::new(items)
        .block(block)
        .direction(ListDirection::TopToBottom);
    frame.render_stateful_widget(list, area, state);
    inner
}

/// `left`, then `right` aligned to the end of a `width` columns wide row.
fn spread(mut left: Vec<Span<'static>>, right: Vec<Span<'static>>, width: usize) -> Line<'static> {
    let used: usize = left.iter().chain(&right).map(Span::width).sum();
    let gap = width.saturating_sub(used);
    // At least a space between the sides, none needed without a right one
    let gap = if right.is_empty() { gap } else { gap.max(1) };
    left.push(Span::raw(" ".repeat(gap)));
    left.extend(right);
    Line::from(left)
}

/// The name and time of a row's first line, `width` columns for both and the
/// space between them. The name wins: the time only shows when the whole name
/// fits next to it, otherwise it's dropped and the name gets all the width.
fn name_and_time(
    name: &str,
    time: Vec<Span<'static>>,
    width: usize,
) -> (String, Vec<Span<'static>>) {
    let time_width: usize = time.iter().map(Span::width).sum();
    let fits = name.width() + 1 + time_width <= width;
    let time = if fits { time } else { Vec::new() };
    (message::truncate_display_width(name, width.max(1)), time)
}

/// The badges at the end of a row: pinned, mentions and the unread count, a space apart;
/// or an empty unread badge for a chat marked as unread.
fn badge_spans(theme: &Theme, badges: Badges) -> Vec<Span<'static>> {
    let count_group = if badges.muted {
        HighlightGroup::MutedChat
    } else {
        HighlightGroup::NotificationBadge
    };
    let mut spans: Vec<Span<'static>> = Vec::new();
    if badges.pinned {
        spans.push(Span::styled(
            Icon::Pin.glyph(),
            theme.style(HighlightGroup::PinnedBadge),
        ));
    }
    if badges.mention {
        spans.push(Span::styled("@", theme.style(HighlightGroup::MentionBadge)));
    }
    if badges.unread > 0 {
        spans.push(Span::styled(
            format!(" {} ", badges.unread),
            theme.style(count_group),
        ));
    }
    let mut spans: Vec<Span<'static>> = spans
        .into_iter()
        .enumerate()
        .flat_map(|(index, badge)| {
            let gap = (index > 0).then(|| Span::raw(" "));
            gap.into_iter().chain(std::iter::once(badge))
        })
        .collect();
    if badges.marked_unread {
        if !spans.is_empty() {
            spans.push(Span::raw(" "));
        }
        spans.push(Span::styled("  ", theme.style(count_group)));
    }
    spans
}

/// The second line's text in `width` columns.
fn preview_spans(theme: &Theme, preview: &Preview, width: usize) -> Vec<Span<'static>> {
    match preview {
        Preview::Summary(summary) => vec![Span::styled(
            message::truncate_display_width(summary, width),
            theme.style(HighlightGroup::ChatPreview),
        )],
        Preview::Draft(draft) => {
            let label = format!("{} ", draft_label());
            let rest = width.saturating_sub(label.width()).max(1);
            vec![
                Span::styled(label, theme.style(HighlightGroup::Warning)),
                Span::styled(
                    message::truncate_display_width(&draft.replace('\n', " "), rest),
                    theme.style(HighlightGroup::ChatPreview),
                ),
            ]
        }
        Preview::Message { author, text } => {
            let mut spans = Vec::new();
            let mut left = width;
            // The name gives way, the `: ` after it stays; with no room for a few
            // letters of it, the text alone
            let name_width = (left / 2).saturating_sub(2);
            if let Some(author) = author
                .as_ref()
                .filter(|author| !author.is_empty() && name_width >= 3)
            {
                let name = message::truncate_display_width(author, name_width);
                let author = format!("{name}: ");
                left = left.saturating_sub(author.width());
                spans.push(Span::styled(author, theme.style(HighlightGroup::Muted)));
            }
            spans.push(Span::styled(
                message::truncate_display_width(text, left.max(1)),
                theme.style(HighlightGroup::ChatPreview),
            ));
            spans
        }
        Preview::Empty(text) => vec![Span::styled(
            text.clone(),
            theme.style(HighlightGroup::Placeholder),
        )],
    }
}

#[cfg(test)]
mod tests;
