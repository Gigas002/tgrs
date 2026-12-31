//! What to put into a message: emoji, stickers and GIFs, at the button that opens them.

use tgrs_app::session::{Action, composer::PickerTab, view_model::composer::PickerVm};
use tgrs_xilem_ui::{
    atoms::{
        button::chip,
        divider::h_divider,
        label::{label, muted_paragraph},
        scrolled::scrolled,
        tab::tab,
    },
    molecules::popup::popup,
    tokens::Theme,
};
use xilem::{
    WidgetView,
    masonry::{layout::Length, properties::types::CrossAxisAlignment},
    style::Style,
    view::{FlexExt, button, flex_col, sized_box, zstack},
};

use super::{Any, act, flow, tile};
use crate::state::AppState;

#[cfg(test)]
mod tests;

/// Its width.
const WIDTH: f64 = 336.0;
/// The height of what is under its tabs.
const HEIGHT: f64 = 320.0;
/// Side of a sticker.
const STICKER: f64 = 68.0;
/// Side of an emoji to pick, and between two.
const EMOJI: f64 = 38.0;
const EMOJI_GAP: f64 = 2.0;
/// Between two of anything else.
const GAP: f64 = 4.0;

/// An emoji to pick.
fn glyph_button(emoji: &str) -> Any {
    let insert = act(Action::InsertText(emoji.to_owned()));
    let button = button(label(emoji).text_size(EMOJI as f32 * 0.55), insert)
        .padding(Length::ZERO)
        .corner_radius(Length::px(8.0));
    let side = Length::px(EMOJI);
    sized_box(button).dims((side, side)).boxed()
}

fn emojis(vm: &PickerVm) -> Any {
    let emojis = vm.emojis.iter().map(|&emoji| glyph_button(emoji));
    scrolled(flow(EMOJI_GAP, emojis)).boxed()
}

fn gifs(vm: PickerVm, theme: Theme) -> Any {
    let topics = vm.gif_topics.into_iter().map(|(topic, text)| {
        let find = Action::StartGifQuery(topic.to_owned());
        chip(text, false, theme, act(find)).boxed()
    });
    let hint = muted_paragraph(vm.gif_hint.to_owned(), theme);
    flex_col((hint, flow(6.0, topics)))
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
        let emoji = label(one.emoji).text_size(STICKER as f32 * 0.55);
        // In the middle
        let emoji = zstack::<AppState, (), _>((emoji,)).boxed();
        tile(state, one.image.as_deref(), emoji, STICKER, Some(send))
    });
    let stickers = flow(GAP, stickers.collect::<Vec<_>>());
    flex_col((sets, scrolled(stickers).flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(6.0))
        .boxed()
}

/// The emoji, stickers and GIFs while they are open.
pub fn picker(state: &mut AppState) -> Option<Any> {
    let vm = state.session.composer_vm().picker?;
    let theme = state.theme;
    let tabs = vm.tabs.iter().map(|shown| {
        let show = act(Action::SetPickerTab(shown.tab));
        tab(shown.label.to_owned(), shown.active, theme, show).boxed()
    });
    let tabs = flow(GAP, tabs);
    let body = match vm.tab {
        PickerTab::Emoji => emojis(&vm),
        PickerTab::Gifs => gifs(vm, theme),
        PickerTab::Stickers => stickers(state, vm, theme),
    };
    let body = sized_box(body).height(Length::px(HEIGHT));
    let tabs = flex_col((tabs, h_divider(theme)))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO);
    let inside = flex_col((tabs, body))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(6.0));
    let place = (state.picker_at, state.size);
    let close = act(Action::TogglePicker);
    Some(popup(inside, WIDTH, place, theme, close).boxed())
}
