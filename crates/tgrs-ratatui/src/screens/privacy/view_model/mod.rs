//! What the privacy popup shows, from its state: the popup list's title, rows and selection.

use super::{LABEL_WIDTH, Privacy};
use crate::app::action::Action;
use ratatui::text::Span;
use tgrs_core::model::Exception;
use tgrs_ratatui_ui::molecules::popup_list::{PopupRow, Props};

/// The row after the settings.
const READ_TIME: &str = "Read time";

/// What `privacy` shows: None while it's closed.
pub fn build(privacy: &Privacy) -> Option<Props> {
    if !privacy.visible {
        return None;
    }
    let rows: Vec<PopupRow> = if privacy.settings.is_none() {
        vec![PopupRow {
            key: String::new(),
            label: vec![Span::raw("Loading…")],
            disabled: true,
        }]
    } else {
        texts(privacy)
            .into_iter()
            .map(|(label, value)| PopupRow {
                key: String::new(),
                label: vec![Span::raw(format!("{label:LABEL_WIDTH$}")), Span::raw(value)],
                disabled: false,
            })
            .collect()
    };
    let selected = if privacy.settings.is_some() {
        privacy.selected
    } else {
        usize::MAX
    };
    Some(Props {
        title: title(privacy),
        rows,
        selected,
        min_width: 56,
    })
}

fn title(privacy: &Privacy) -> String {
    let mut title = "Privacy".to_owned();
    if let Some(key) = privacy.key_of(Action::PrivacyCycle) {
        title.push_str(&format!(" · {key} changes"));
    }
    if let Some((_, name)) = &privacy.person {
        let keys: Vec<String> = [
            Action::PrivacyAlways,
            Action::PrivacyNever,
            Action::PrivacyFollow,
        ]
        .into_iter()
        .filter_map(|action| privacy.key_of(action))
        .collect();
        if keys.len() == 3 {
            title.push_str(&format!(
                " · {}/{}/{} {name} always/never/default",
                keys[0], keys[1], keys[2]
            ));
        }
    }
    title
}

/// The row texts, label and value.
pub(super) fn texts(privacy: &Privacy) -> Vec<(String, String)> {
    let Some(settings) = privacy.settings.as_ref() else {
        return Vec::new();
    };
    let mut texts: Vec<(String, String)> = settings
        .rules
        .iter()
        .map(|(setting, rules)| {
            let mut value = rules.summary();
            if let Some((user_id, name)) = &privacy.person {
                match rules.exception(*user_id) {
                    Some(Exception::Always) => value.push_str(&format!(" · {name}: always")),
                    Some(Exception::Never) => value.push_str(&format!(" · {name}: never")),
                    None => {}
                }
            }
            (setting.label().to_owned(), value)
        })
        .collect();
    let read = if settings.show_read_date {
        "Shown"
    } else {
        "Hidden (and others' from you)"
    };
    texts.push((READ_TIME.to_owned(), read.to_owned()));
    texts
}

#[cfg(test)]
mod tests;
