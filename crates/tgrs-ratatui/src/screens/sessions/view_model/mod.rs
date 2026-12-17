//! What the sessions popup shows, from its state: the popup list's title, rows and selection.

use super::{Armed, Sessions};
use crate::app::action::Action;
use ratatui::text::Span;
use tgrs_ratatui_ui::molecules::popup_list::{PopupRow, Props};

/// What `sessions` shows: None while it's closed.
pub fn build(sessions: &Sessions) -> Option<Props> {
    if !sessions.visible {
        return None;
    }
    let placeholder = |text: &'static str| PopupRow {
        key: String::new(),
        label: vec![Span::raw(text)],
        disabled: true,
    };
    let rows: Vec<PopupRow> = match sessions.entries.as_ref() {
        None => vec![placeholder("Loading…")],
        Some(entries) if entries.is_empty() => vec![placeholder("No sessions")],
        Some(entries) => entries
            .iter()
            .map(|entry| PopupRow {
                key: String::new(),
                label: vec![Span::raw(format!(
                    "{} {}",
                    entry.device_kind.icon(),
                    entry.summary()
                ))],
                disabled: false,
            })
            .collect(),
    };
    let selected = if sessions.len() > 0 {
        sessions.selected
    } else {
        usize::MAX
    };
    Some(Props {
        title: title(sessions),
        rows,
        selected,
        min_width: 48,
    })
}

fn title(sessions: &Sessions) -> String {
    let count = match sessions.entries.as_ref() {
        Some(entries) if !entries.is_empty() => format!(" ({})", entries.len()),
        _ => String::new(),
    };
    let terminate = sessions.key_of(Action::SessionsTerminate);
    let others = sessions.key_of(Action::SessionsTerminateOthers);
    match sessions.armed {
        Some(Armed::One(_)) => match terminate {
            Some(key) => format!("Press {key} again to log it out"),
            None => "Press again to log it out".to_owned(),
        },
        Some(Armed::AllOthers) => match others {
            Some(key) => format!("Press {key} again to log out all others"),
            None => "Press again to log out all others".to_owned(),
        },
        None if sessions.len() > 1 => {
            let mut title = format!("Sessions{count}");
            if let Some(key) = terminate {
                title.push_str(&format!(" · {key} logs out"));
            }
            if let Some(key) = others {
                title.push_str(&format!(" · {key} all others"));
            }
            let unconfirmed = sessions
                .entries
                .iter()
                .flatten()
                .nth(sessions.selected)
                .is_some_and(|entry| entry.is_unconfirmed);
            if unconfirmed && let Some(key) = sessions.key_of(Action::SessionsConfirm) {
                title.push_str(&format!(" · {key} confirms it's you"));
            }
            title
        }
        None => format!("Sessions{count}"),
    }
}

#[cfg(test)]
mod tests;
