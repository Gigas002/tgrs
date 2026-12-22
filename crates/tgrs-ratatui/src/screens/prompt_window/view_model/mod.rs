//! What the composer shows, from its state, for the area it is drawn in: the title, the
//! character count, and the text wrapped to the width (or how to start writing).

use super::{Mode, PromptWindow};
use crate::attachment;
use tgrs_app::assets::Icon;

/// Longest text message Telegram accepts, in characters.
const MESSAGE_MAX_CHARS: usize = 4096;

/// The composer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptVm {
    /// The frame's title.
    pub title: String,
    /// The character count, while writing a message.
    pub counter: Option<Counter>,
    /// What is in the frame.
    pub body: Body,
    /// Rows the text needs beyond the first, for the layout.
    pub extra_rows: u16,
}

/// The character count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counter {
    /// The count and the limit.
    pub text: String,
    /// Whether the text is over the limit.
    pub over: bool,
}

/// What is in the composer's frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    /// How to start writing, when it isn't focused.
    Placeholder(String),
    /// The text in view.
    Text {
        /// The rows in view, each as runs of text and whether the run is selected.
        rows: Vec<Vec<(String, bool)>>,
        /// The cursor's column and row, in the frame's inside.
        cursor: (u16, u16),
    },
}

/// What `prompt` shows in `area`, its borders included.
pub fn build(prompt: &PromptWindow, area: ratatui::layout::Rect) -> PromptVm {
    let input = &prompt.input;
    let character_count: usize =
        input.text().iter().map(Vec::len).sum::<usize>() + input.text().len().saturating_sub(1);
    // Inside the borders
    let width = usize::from(area.width.saturating_sub(2));
    let visible_rows = usize::from(area.height.saturating_sub(2)).max(1);
    let (rows, cursor_row, cursor_col) = input.rows(width);
    // The cursor's row stays in view
    let scroll = cursor_row.saturating_sub(visible_rows - 1);
    let (body, extra_rows) = if prompt.focused {
        let shown = rows
            .iter()
            .skip(scroll)
            .take(visible_rows)
            .map(|&(line, start, end)| {
                // One run per stretch of selected or unselected text
                input.text()[line][start..end]
                    .chunk_by(|a, b| a.selected == b.selected)
                    .map(|run| (run.iter().map(|cell| cell.c).collect(), run[0].selected))
                    .collect()
            })
            .collect();
        (
            Body::Text {
                rows: shown,
                cursor: (cursor_col as u16, (cursor_row - scroll) as u16),
            },
            u16::try_from(rows.len() - 1).unwrap_or(u16::MAX),
        )
    } else {
        (
            Body::Placeholder(format!(
                "Press {} to write a message",
                prompt
                    .focused_keys
                    .iter()
                    .map(|e| e.to_string())
                    .collect::<Vec<String>>()
                    .join(" or ")
            )),
            0,
        )
    };
    PromptVm {
        title: title(prompt),
        counter: (prompt.focused
            && matches!(input.mode, Mode::Normal | Mode::Edit(_) | Mode::Reply(_)))
        .then(|| Counter {
            text: format!(" {character_count} / {MESSAGE_MAX_CHARS} "),
            over: character_count > MESSAGE_MAX_CHARS,
        }),
        body,
        extra_rows,
    }
}

/// The title: the mode (sending, editing, replying, searching), after the attached files
/// and whether it sends without sound.
fn title(prompt: &PromptWindow) -> String {
    let store = prompt.app_context.store();
    let title: String = match &prompt.input.mode {
        Mode::SearchChatList => "Search chats".into(),
        Mode::SearchChatMessages => "Search messages".into(),
        Mode::Edit(_) => "Editing message".into(),
        Mode::Reply(_) => reply_title(&store.reply_message_text()),
        Mode::Normal => match (store.name_of_open_chat_id(), store.open_topic()) {
            (Some(name), Some(topic)) => format!("Message {name} › {}", topic.name),
            (Some(name), None) => format!("Message {name}"),
            (None, _) => "Message".into(),
        },
    };
    // Attached files come first: they go with the next message
    let title = if prompt.attachments.is_empty() || !prompt.can_attach() {
        title
    } else {
        format!(
            "{} {} · enter sends, esc makes it text · {title}",
            Icon::Attach.glyph(),
            attachment::names(&prompt.attachments)
        )
    };
    // Edits and searches aren't sent
    if store.sends_silently() && matches!(prompt.input.mode, Mode::Normal | Mode::Reply(_)) {
        format!("{} without sound · {title}", Icon::BellOff.glyph())
    } else {
        title
    }
}

/// The title while replying: the replied message's text, cut at 40 characters.
fn reply_title(preview: &str) -> String {
    if preview.is_empty() {
        return "Replying to message".into();
    }

    const MAX_TITLE_CHARS: usize = 40;
    const PREVIEW_CHARS: usize = MAX_TITLE_CHARS - 1;

    let mut cutoff = None;
    for (char_index, (byte_index, _)) in preview.char_indices().enumerate() {
        if char_index == PREVIEW_CHARS {
            cutoff = Some(byte_index);
        }

        if char_index == MAX_TITLE_CHARS {
            let cutoff = cutoff.unwrap_or(byte_index);
            return format!("Replying to: {}...", &preview[..cutoff]);
        }
    }

    format!("Replying to: {preview}")
}

#[cfg(test)]
mod tests;
