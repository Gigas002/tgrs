//! What the picker shows, from its state: the popup list's title, rows and selection.

use super::{Picker, indexed_shortcut};
use crate::{app::action::PickerKind, settings::HighlightGroup};
use ratatui::text::Span;
use tgrs_ratatui_ui::molecules::popup_list::{PopupRow, Props};

/// What `picker` shows: None while it's closed.
pub fn build(picker: &Picker) -> Option<Props> {
    let kind = picker.kind.as_ref()?;
    let rows = rows(picker);
    let min_width = match kind {
        PickerKind::Links(_) => 54,
        _ => 28,
    };
    Some(Props {
        title: title(picker).to_owned(),
        rows,
        selected: picker.selected,
        min_width,
    })
}

fn title(picker: &Picker) -> &'static str {
    match picker.kind {
        Some(PickerKind::Reactions { .. }) => "Choose reaction",
        Some(PickerKind::Links(_)) => "Open URL",
        None => "",
    }
}

fn rows(picker: &Picker) -> Vec<PopupRow> {
    let theme = picker.app_context.theme();
    let key = |index| {
        indexed_shortcut(index)
            .map(String::from)
            .unwrap_or_default()
    };
    match &picker.kind {
        Some(PickerKind::Reactions { reactions, .. }) => reactions
            .iter()
            .enumerate()
            .map(|(index, reaction)| {
                let mut label = vec![Span::styled(
                    reaction.emoji.clone(),
                    theme.style(if reaction.chosen {
                        HighlightGroup::SelfReaction
                    } else {
                        HighlightGroup::Reaction
                    }),
                )];
                if reaction.chosen {
                    label.push(Span::styled("  remove", theme.style(HighlightGroup::Muted)));
                }
                PopupRow {
                    key: key(index),
                    label,
                    disabled: false,
                }
            })
            .collect(),
        Some(PickerKind::Links(links)) => links
            .iter()
            .enumerate()
            .map(|(index, link)| PopupRow {
                key: key(index),
                label: vec![Span::styled(
                    link.clone(),
                    theme.style(HighlightGroup::MessageLink),
                )],
                disabled: false,
            })
            .collect(),
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests;
