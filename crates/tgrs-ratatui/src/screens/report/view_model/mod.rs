//! What the report popup shows, from its stage: a reason to pick, details to write, or a
//! message while sending or after failing.

use ratatui::text::Span;
use tgrs_ratatui_ui::molecules::popup_list::{PopupRow, Props};

use super::{Report, Stage};
use crate::{ui::text_input::TextInput, widgets::message};

/// Widest the chat's name gets in the popup title.
const TITLE_NAME_WIDTH: usize = 30;

/// The report popup.
#[derive(Debug, Clone, PartialEq)]
pub enum ReportVm {
    /// The reasons Telegram offers.
    Choose(Props),
    /// Details to write.
    Write {
        /// The frame's title.
        title: String,
        /// Before the input.
        prompt: String,
        /// What was typed, with the cursor.
        input: TextInput,
        /// Under the input.
        hint: String,
        /// Whether the cursor shows.
        focused: bool,
    },
    /// A message alone under the title.
    Message {
        /// The frame's title.
        title: String,
        /// The message.
        note: Note,
    },
}

/// A report popup's message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// Sending.
    Progress(String),
    /// Why the report can't go on.
    Error(String),
}

/// What `report` shows: None while it's closed.
pub fn build(report: &Report) -> Option<ReportVm> {
    report.target.as_ref()?;
    Some(match &report.stage {
        Stage::Sending => ReportVm::Message {
            title: subject(report),
            note: Note::Progress("Sending…".to_owned()),
        },
        Stage::Failed(message) => ReportVm::Message {
            title: subject(report),
            note: Note::Error(message.clone()),
        },
        Stage::Choose {
            title,
            options,
            selected,
        } => ReportVm::Choose(Props {
            title: if title.is_empty() {
                subject(report)
            } else {
                title.clone()
            },
            rows: options
                .iter()
                .enumerate()
                .map(|(index, option)| PopupRow {
                    key: if index < 9 {
                        (index + 1).to_string()
                    } else {
                        String::new()
                    },
                    label: vec![Span::raw(option.text.clone())],
                    disabled: false,
                })
                .collect(),
            selected: *selected,
            min_width: 36,
        }),
        Stage::Write {
            optional, input, ..
        } => ReportVm::Write {
            title: subject(report),
            prompt: "Details: ".to_owned(),
            input: input.clone(),
            hint: if *optional {
                "optional; enter sends the report"
            } else {
                "enter sends the report"
            }
            .to_owned(),
            focused: report.focused,
        },
    })
}

/// The title: what is reported.
fn subject(report: &Report) -> String {
    let Some((chat_id, message_ids)) = report.target.as_ref() else {
        return "Report".to_owned();
    };
    let name = report
        .app_context
        .store()
        .name_from_chats(*chat_id)
        .map(|name| message::truncate_display_width(&name, TITLE_NAME_WIDTH))
        .unwrap_or_default();
    match (message_ids.len(), name.is_empty()) {
        (0, false) => format!("Report {name}"),
        (0, true) => "Report chat".to_owned(),
        (1, _) => "Report message".to_owned(),
        (n, _) => format!("Report {n} messages"),
    }
}

#[cfg(test)]
mod tests;
