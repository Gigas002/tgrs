//! What the search overlay shows, from its state: the query and a line per result.

use tgrs_core::model::{MessageEntry, format_timestamp_on, local_time};

use super::SearchOverlay;

/// Widest a result's text gets, in characters, before it is cut.
const PREVIEW_CHARS: usize = 50;

/// The search overlay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchVm {
    /// The frame's title.
    pub title: String,
    /// The query box's title.
    pub query_title: String,
    /// What was typed, with the cursor mark after it.
    pub query: String,
    /// The results box's title.
    pub results_title: String,
    /// A line per result.
    pub results: Vec<ResultLine>,
}

/// A result's line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultLine {
    /// When it was sent, read against today.
    pub time: String,
    /// Its text on one line, cut at 50 characters.
    pub preview: String,
}

/// What `overlay` shows: None while it's closed.
pub fn build(overlay: &SearchOverlay) -> Option<SearchVm> {
    if !overlay.visible {
        return None;
    }
    let today = overlay.app_context.today();
    Some(SearchVm {
        title: " Search messages (server) ".to_owned(),
        query_title: " Query (Enter to search) ".to_owned(),
        query: format!("{}_", overlay.query),
        results_title: " Results (Enter to jump) ".to_owned(),
        results: overlay
            .results
            .iter()
            .map(|entry| result_line(entry, today))
            .collect(),
    })
}

/// `entry`'s line, its time read against `today`.
fn result_line(entry: &MessageEntry, today: jiff::civil::Date) -> ResultLine {
    // One line: a caption follows its media label
    let preview = entry
        .message_content_to_string()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let preview = if preview.chars().count() > PREVIEW_CHARS {
        format!(
            "{}…",
            preview.chars().take(PREVIEW_CHARS - 3).collect::<String>()
        )
    } else {
        preview
    };
    ResultLine {
        time: format_timestamp_on(&local_time(entry.timestamp()), today),
        preview,
    }
}

#[cfg(test)]
mod tests;
