//! What to put into a message: emoji, stickers and GIFs.

use tgrs_app::{
    session::{Action, composer::PickerTab, view_model::composer::PickerVm},
    theme::panels::Panel,
};
use tgrs_i18n::t;
use tgrs_xilem_ui::{
    atoms::{
        button::chip,
        label::{label, muted_paragraph},
        tab::tab,
    },
    molecules::{
        action_row::{ActionRow, action_row},
        modal_shell::{Head, modal_shell},
    },
    tokens::{Control, Theme},
};
use xilem::{
    WidgetView,
    masonry::{layout::Length, properties::types::CrossAxisAlignment},
    style::Style,
    view::{button, flex_col, sized_box},
};

use super::{Any, act, flow, tile};
use crate::state::AppState;

/// Side of a sticker.
const STICKER: f64 = 68.0;
/// Width of an emoji to pick.
const EMOJI: f64 = 40.0;
/// Between two of anything.
const GAP: f64 = 4.0;

/// An emoji to pick.
fn glyph_button(emoji: &str) -> Any {
    let insert = act(Action::InsertText(emoji.to_owned()));
    let button = button(label(emoji).text_size(20.0), insert)
        .padding(Length::px(6.0))
        .corner_radius(Length::px(8.0));
    sized_box(button).width(Length::px(EMOJI)).boxed()
}

fn emojis(vm: &PickerVm) -> Any {
    flow(GAP, vm.emojis.iter().map(|&emoji| glyph_button(emoji)))
}

fn gifs(vm: &PickerVm, theme: Theme) -> Any {
    let topics = vm.gif_topics.iter().map(|(topic, text)| {
        let row = ActionRow {
            title: text.clone(),
            ..ActionRow::default()
        };
        let find = Action::StartGifQuery((*topic).to_owned());
        action_row(row, theme, Some(act(find))).boxed()
    });
    let topics = flex_col(topics.collect::<Vec<_>>())
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO);
    flex_col((muted_paragraph(vm.gif_hint.to_owned(), theme), topics))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(6.0))
        .boxed()
}

fn stickers(state: &mut AppState, vm: PickerVm, theme: Theme) -> Any {
    let sets = vm.sets.into_iter().map(|set| {
        let open = act(Action::OpenStickerSet(set.id));
        chip(set.title, set.active, theme, open).boxed()
    });
    let sets = flow(GAP, sets);
    let stickers = vm.stickers.into_iter().map(|one| {
        let send = Action::SendSticker(one.sticker.clone());
        let fallback = label(one.emoji).text_size(STICKER as f32 * 0.6).boxed();
        tile(state, one.image.as_deref(), fallback, STICKER, Some(send))
    });
    let stickers = flow(GAP, stickers.collect::<Vec<_>>());
    flex_col((sets, stickers))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(6.0))
        .boxed()
}

/// `vm` in the place of the info panel.
pub(super) fn picker(state: &mut AppState, vm: PickerVm, theme: Theme) -> Any {
    let tabs = vm.tabs.iter().map(|shown| {
        let show = act(Action::SetPickerTab(shown.tab));
        tab(shown.label.to_owned(), shown.active, theme, show).boxed()
    });
    let tabs = flow(GAP, tabs);
    let body = match vm.tab {
        PickerTab::Emoji => emojis(&vm),
        PickerTab::Gifs => gifs(&vm, theme),
        PickerTab::Stickers => stickers(state, vm, theme),
    };
    let head = Head {
        title: t!("gui-picker").to_owned(),
        subtitle: String::new(),
        height: f64::from(state.settings.theme.panels.get(Panel::Header).size),
        on_back: None,
    };
    let all = flex_col((tabs, body))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(8.0));
    let style = Some(theme.controls.get(Control::Menu));
    modal_shell(head, all, theme, style, act(Action::TogglePicker)).boxed()
}
