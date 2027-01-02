//! What to put into a message: emoji, stickers and GIFs, at the button that opens them.

use std::sync::Arc;

use tgrs_app::{
    player::Spot,
    session::{
        Action,
        composer::PickerTab,
        view_model::composer::{PickerVm, StickerVm},
    },
};
use tgrs_xilem_ui::{
    atoms::{
        button::chip,
        divider::h_divider,
        label::{label, muted_paragraph},
        picture::contained_under,
        push_button::button,
        scrolled::scrolled,
        tab::tab,
    },
    molecules::popup::popup,
    tokens::Theme,
};
use xilem::{
    Color, WidgetView,
    masonry::{
        layout::Length,
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{FlexExt, ScrollDirection, flex_col, flex_row, sized_box, virtual_scroll, zstack},
};

use super::{Any, act, flow, tile};
use crate::state::AppState;

#[cfg(test)]
mod tests;

/// Its width.
const WIDTH: f64 = 336.0;
/// The height of what is under its tabs.
const HEIGHT: f64 = 320.0;
/// Side of a sticker's tile, and how many of them are beside each other.
const STICKER: f64 = 68.0;
const COLUMNS: usize = 4;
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

/// A sticker to choose.
fn sticker(state: &mut AppState, one: &StickerVm) -> Any {
    /// How large it is, in its tile.
    const SIZE: f64 = 60.0;

    let still = one.image.as_deref().and_then(|path| state.image(path));
    let own = (one.sticker.width, one.sticker.height);
    let size = (SIZE as f32, SIZE as f32);
    let picture = state.moving(still, one.moving.as_deref(), own, size, false, Spot::Panel);
    let shown = match picture {
        Some(picture) => {
            let picture = contained_under(Color::TRANSPARENT, picture, [0.0; 4]);
            let picture = sized_box(picture).dims((Length::px(SIZE), Length::px(SIZE)));
            zstack((picture,)).boxed()
        }
        None => {
            let emoji = label(one.emoji.clone()).text_size(STICKER as f32 * 0.55);
            zstack::<AppState, (), _>((emoji,)).boxed()
        }
    };
    tile(
        shown,
        STICKER,
        Some(Action::SendSticker(one.sticker.clone())),
    )
}

fn stickers(vm: PickerVm, theme: Theme) -> Any {
    let sets = vm.sets.into_iter().map(|set| {
        let open = act(Action::OpenStickerSet(set.id));
        chip(set.title, set.active, theme, open).boxed()
    });
    let sets = flow(GAP, sets);
    // Only the rows in view are built: what moves in the others would be played for nobody
    let shown: Arc<[StickerVm]> = vm.stickers.into();
    let rows = shown.len().div_ceil(COLUMNS);
    let stickers = virtual_scroll(rows, move |state: &mut AppState, row: usize| {
        let those = shown.iter().skip(row * COLUMNS).take(COLUMNS);
        let those: Vec<_> = those.map(|one| sticker(state, one)).collect();
        flex_row(those)
            .gap(Length::px(GAP))
            .padding(Padding::bottom(Length::px(GAP)))
    });
    let stickers = stickers.direction(ScrollDirection::TopToBottom);
    flex_col((sets, stickers.flex(1.0)))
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
        PickerTab::Stickers => stickers(vm, theme),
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
