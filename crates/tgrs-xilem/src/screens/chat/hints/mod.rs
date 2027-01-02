//! What is beside the composer about the text in it: names, tags, commands and emoji to go on
//! with, how the preview of a link is sent, and the answers that a bot offers.

use tgrs_app::session::{
    Action,
    view_model::composer::{AutocompleteVm, LinkPreviewBarVm},
};
use tgrs_xilem_ui::{
    atoms::{
        button::chip,
        line::line,
        pressable::{Fill, pressable},
        ripple::Ripple,
    },
    tokens::{Theme, sides},
};
use xilem::{
    Color, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::types::CrossAxisAlignment,
    },
    style::Style,
    view::{FlexExt, flex_col, flex_row, sized_box},
};

use crate::screens::{Any, act};

#[cfg(test)]
mod tests;

/// `rows` under each other, this far apart, in a bar of this `color`.
fn bar_of(rows: Vec<Any>, gap: f64, color: Color) -> Any {
    let rows = flex_col(rows)
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(gap));
    sized_box(rows)
        .padding(sides([12.0, 4.0]))
        .width(Dim::Stretch)
        .background_color(color)
        .boxed()
}

/// What the text can go on with; the one that a key takes has a color.
pub(super) fn suggestions(vm: AutocompleteVm, theme: Theme) -> Any {
    let palette = theme.palette;
    let face = theme.text(theme.typography.small);
    let rows = vm.items.into_iter().map(|item| {
        let detail = Some(item.detail).filter(|detail| !detail.is_empty());
        let detail = detail.map(|detail| line(&detail, face, palette.text_secondary));
        let label = line(&item.label, face.bold(), palette.text_primary);
        let words = flex_row((label, detail.map(|detail| detail.flex(1.0))))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(Length::px(8.0));
        let words = sized_box(words)
            .padding(sides([8.0, 4.0]))
            .width(Dim::Stretch);
        let usual = if item.selected {
            palette.surface_selected
        } else {
            Color::TRANSPARENT
        };
        let fill = Fill {
            colors: [usual, palette.surface_hover],
            corners: [theme.spacing.radius; 4],
            bar: None,
            ripple: Ripple::NONE,
        };
        let accept = act(Action::AcceptAutocomplete(Some(item.index)));
        pressable(words, fill, Some(accept)).boxed()
    });
    bar_of(rows.collect(), 2.0, palette.surface_elevated)
}

/// How the preview of the link in the text is sent.
pub(super) fn link_preview(vm: &LinkPreviewBarVm, theme: Theme) -> Any {
    let palette = theme.palette;
    let face = theme.text(theme.typography.small);
    let toggle = |label: &str, on, action| chip(label.to_owned(), on, theme, act(action));
    let row = flex_row((
        line(vm.label, face.bold(), palette.accent_text),
        line(&vm.url, face, palette.text_secondary).flex(1.0),
        toggle(
            vm.disable_label,
            vm.is_disabled,
            Action::ToggleLinkPreviewDisabled,
        ),
        toggle(
            vm.above_label,
            vm.show_above_text,
            Action::ToggleLinkPreviewAbove,
        ),
        toggle(
            vm.small_label,
            vm.prefer_small_media,
            Action::ToggleLinkPreviewSmall,
        ),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(6.0));
    let row = sized_box(row).padding(sides([14.0, 4.0]));
    row.width(Dim::Stretch)
        .background_color(palette.surface)
        .boxed()
}

/// The answers that a bot offers.
#[cfg(feature = "bot-keyboards")]
pub(super) fn answers(rows: Vec<Vec<String>>, theme: Theme) -> Any {
    let rows = rows.into_iter().map(|labels| {
        let labels = labels.into_iter().map(|label| {
            let send = act(Action::SendReplyKeyboardButton(label.clone()));
            chip(label, false, theme, send).boxed()
        });
        let labels: Vec<_> = labels.collect();
        flex_row(labels).gap(Length::px(4.0)).boxed()
    });
    bar_of(rows.collect(), 4.0, theme.palette.surface)
}

/// The button to start a bot.
#[cfg(feature = "bot-keyboards")]
pub(super) fn start(theme: Theme) -> Any {
    let label = tgrs_i18n::t!("composer-bot-start").to_owned();
    let start = chip(label, false, theme, act(Action::BotStart));
    bar_of(vec![start.boxed()], 0.0, theme.palette.surface)
}
