//! What the composer shows, from its state, for the area it is drawn in: the title, the
//! character count, and the text wrapped to the width (or how to start writing).

use super::PromptWindow;
use ratatui::text::Span;
use tgrs_app::assets::Icon;
use tgrs_i18n::t;
use tgrs_ratatui_ui::molecules::popup_list::PopupRow;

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
            Body::Placeholder(t!(
                "tui-prompt-hint",
                keys = prompt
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
        counter: prompt.focused.then(|| Counter {
            text: format!(" {character_count} / {MESSAGE_MAX_CHARS} "),
            over: character_count > MESSAGE_MAX_CHARS,
        }),
        body,
        extra_rows,
    }
}

/// The answers of an inline bot, over the composer.
#[derive(Debug, Clone, PartialEq)]
pub struct InlineVm {
    /// `@bot query`.
    pub title: String,
    /// The answers, or why there are none.
    pub rows: Vec<PopupRow>,
    /// The highlighted one; out of range for none.
    pub selected: usize,
}

/// The answers of the inline bot `prompt` asks, while it asks one.
pub fn inline(prompt: &PromptWindow) -> Option<InlineVm> {
    if !prompt.focused {
        return None;
    }
    let panel = prompt.app_context.session().composer_vm().inline?;
    let say = |text: String| PopupRow {
        label: vec![Span::raw(text)],
        disabled: true,
        ..PopupRow::default()
    };
    let mut rows: Vec<PopupRow> = panel
        .results
        .into_iter()
        .map(|result| PopupRow {
            label: vec![Span::raw(if result.description.is_empty() {
                result.label
            } else {
                format!("{} · {}", result.label, result.description)
            })],
            ..PopupRow::default()
        })
        .collect();
    let mut selected = prompt.inline_selected;
    if rows.is_empty() {
        selected = usize::MAX;
        rows.extend(panel.error.map(say));
        rows.extend(panel.notice.map(|notice| say(notice.to_owned())));
    }
    Some(InlineVm {
        title: panel.title,
        rows,
        selected,
    })
}

/// The title: the mode (sending, editing, replying), after whether it sends without sound.
fn title(prompt: &PromptWindow) -> String {
    let store = prompt.app_context.store();
    let session = prompt.app_context.session();
    let composer = &session.composer;
    // Edits aren't sent again
    if composer.editing.is_some() {
        return t!("tui-prompt-editing-message").to_owned();
    }
    let title = match (&composer.reply_to, store.name_of_open_chat_id()) {
        (Some((_, quote)), _) => reply_title(quote),
        (None, Some(name)) => match store.open_topic() {
            Some(topic) => t!("tui-prompt-message-topic", name = name, topic = topic.name),
            None => t!("tui-prompt-message-to", name = name),
        },
        (None, None) => t!("tui-prompt-message").to_owned(),
    };
    if composer.silent {
        t!(
            "tui-prompt-without-sound",
            icon = Icon::BellOff.glyph(),
            title = title
        )
    } else {
        title
    }
}

/// The title while replying: the replied message's text, cut at 40 characters.
fn reply_title(preview: &str) -> String {
    if preview.is_empty() {
        return t!("tui-prompt-replying-to-message").into();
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
            return t!("tui-prompt-replying-to-long", quote = &preview[..cutoff]);
        }
    }

    t!("tui-prompt-replying-to", quote = preview)
}

#[cfg(test)]
mod tests;
