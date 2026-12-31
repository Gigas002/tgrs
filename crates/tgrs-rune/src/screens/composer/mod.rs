//! The composer, its reply/edit banner, the inline bot panel and the emoji/sticker/GIF
//! picker, drawn from the session's
//! [`ComposerVm`](tgrs_app::session::view_model::composer::ComposerVm).

use std::{borrow::Cow, path::Path};

use rune::{El, GrowthSpec, PointerButton, PointerEvent, ScrollSpec, Tx, col, el, row};
#[cfg(feature = "bot-keyboards")]
use tgrs_app::theme::chat::BotButtons;
use tgrs_app::{
    player::Spot,
    session::{
        Action,
        composer::PickerTab,
        view_model::composer::{InlinePanelVm, InlineResultVm, PickerVm, StickerVm},
    },
    theme::panels::{Panel, Side},
};
use tgrs_assets::Icon;
use tgrs_rune_ui::{
    atoms::{
        button::{chip, emoji_button, icon_button, pressable, tab},
        label::{line, paragraph, strong_line, text},
        picture::{contain, cover},
        tag::badge,
    },
    molecules::{
        row::two_line_row,
        strip::{self, strip_button},
    },
    tokens::{NightPalette as P, Size},
};

#[cfg(feature = "bot-keyboards")]
use super::bot_buttons;
use super::{chat_bar, context_menu::popup};
use crate::app::{TelegramApp, run};

#[cfg(test)]
mod tests;

/// Width of the picker.
const PICKER_WIDTH: f32 = 336.0;
/// Height of what is under the picker's tabs.
const PICKER_HEIGHT: f32 = 320.0;
/// Side of a sticker's tile in it.
const STICKER: f32 = 68.0;
/// Side of the tile of a bot's result.
const INLINE_TILE: f32 = 104.0;
/// Between those and the edges of the chat.
const PANEL_PADDING: f32 = 6.0;
/// The key of the picker.
const PICKER: &str = "picker";

impl TelegramApp {
    /// The composer at `side` of the chat, and between it and the messages what is about
    /// the message being written. The chat is `width` wide.
    pub(super) fn composer(&self, side: Side, width: f32) -> El {
        let vm = self.session.composer_vm();
        let mut strips = Vec::new();
        if let Some(ac) = vm.autocomplete {
            let mut list = col()
                .key("autocomplete")
                .px(12.0)
                .py(4.0)
                .gap(2.0)
                .fill(P::surface_elevated());
            for item in ac.items {
                let idx = item.index;
                let mut r = row()
                    .px(8.0)
                    .py(4.0)
                    .gap(8.0)
                    .radius(Size::radius())
                    .items_center()
                    .child(strong_line(item.label, Size::small(), P::text_primary()));
                if !item.detail.is_empty() {
                    r = r.child(line(item.detail, Size::small(), P::text_secondary()));
                }
                let mut btn = pressable(r)
                    .key(format!("ac-{idx}"))
                    .hover_fill(P::surface_hover())
                    .on_press(run(Action::AcceptAutocomplete(Some(idx))));
                if item.selected {
                    btn = btn.fill(P::surface_selected());
                }
                list = list.child(btn);
            }
            strips.push(list);
        }
        if let Some(lp) = vm.link_preview {
            let bar = row()
                .key("link-preview-bar")
                .px(14.0)
                .py(4.0)
                .gap(6.0)
                .items_center()
                .fill(P::surface())
                .child(strong_line(lp.label, Size::small(), P::accent_text()))
                .child(line(lp.url, Size::small(), P::text_secondary()).grow(1.0))
                .child(
                    chip(lp.disable_label, lp.is_disabled)
                        .key("lp-disable")
                        .on_press(run(Action::ToggleLinkPreviewDisabled)),
                )
                .child(
                    chip(lp.above_label, lp.show_above_text)
                        .key("lp-above")
                        .on_press(run(Action::ToggleLinkPreviewAbove)),
                )
                .child(
                    chip(lp.small_label, lp.prefer_small_media)
                        .key("lp-small")
                        .on_press(run(Action::ToggleLinkPreviewSmall)),
                );
            strips.push(bar);
        }
        if let Some(inline) = vm.inline {
            strips.push(self.inline_panel(inline, width).key("inline-panel"));
        }
        #[cfg(feature = "bot-keyboards")]
        if vm.show_bot_start {
            strips.push(
                chip(tgrs_i18n::t!("composer-bot-start"), false)
                    .key("bot-start-cta")
                    .on_press(run(Action::BotStart)),
            );
        }
        #[cfg(feature = "bot-keyboards")]
        let below = self.settings.theme.chat.bot_buttons == BotButtons::Wide;
        #[cfg(feature = "bot-keyboards")]
        if let Some(rows) = vm.reply_keyboard.as_ref().filter(|_| !below) {
            let mut kb = col()
                .key("reply-keyboard")
                .px(12.0)
                .py(4.0)
                .gap(4.0)
                .fill(P::surface());
            for (r_idx, row_btns) in rows.iter().enumerate() {
                let mut r = row().gap(4.0).key(format!("rkb-r-{r_idx}"));
                for (c_idx, label) in row_btns.iter().enumerate() {
                    r = r.child(
                        chip(label.clone(), false)
                            .key(format!("rkb-{r_idx}-{c_idx}"))
                            .on_press(run(Action::SendReplyKeyboardButton(label.clone()))),
                    );
                }
                kb = kb.child(r);
            }
            strips.push(kb);
        }
        if let Some(banner) = vm.banner {
            let mark = if banner.editing {
                Icon::EditFilled
            } else {
                Icon::ReplyFilled
            };
            let close = strip_button(Icon::Close.path(), Size::strip_button())
                .key("banner-close")
                .on_press(run(Action::CancelReplyEdit));
            let shown = strip::banner(mark.path(), &banner.title, &banner.snippet, close);
            strips.push(shown.key("banner"));
        }

        // As high as the theme says, until the text needs more; the buttons stay in the
        // last row
        let height = self.settings.theme.panels.get(Panel::Composer).size;
        let [beside, around] = [Size::composer_x(), Size::composer_y()];
        let space = (height - around * 2.0).max(0.0);
        let row_of = |buttons: Vec<El>| {
            let row = row()
                .min_h(space)
                .shrink_by(0.0)
                .gap(Size::composer_gap())
                .items_center();
            row.children(buttons)
        };
        let [before, after] = self.buttons(Panel::Composer);
        let text = self.message_box(vm.placeholder).w_full();
        let text = col().grow(1.0).shrink().min_h(space).center().child(text);
        let line = row()
            .key("line")
            .px(beside)
            .py(around)
            .gap(Size::composer_gap())
            .items_end();
        let line = chat_bar(line, side)
            .child(row_of(before))
            .child(text)
            .child(row_of(after));
        strips.push(line);
        if side == Side::Top {
            strips.reverse();
        }
        #[cfg(feature = "bot-keyboards")]
        if let Some(rows) = vm.reply_keyboard.as_ref().filter(|_| below) {
            let under = if side == Side::Top { 1 } else { strips.len() };
            strips.insert(under, bot_buttons::answers(rows));
        }
        col().shrink_by(0.0).children(strips)
    }

    /// The emoji, stickers and GIFs while they are open.
    pub(crate) fn picker(&self) -> Option<El> {
        let vm = self.session.composer_vm().picker?;
        let tabs = vm.tabs.iter().map(|shown| {
            tab(shown.label, shown.active)
                .key(shown.label.to_string())
                .on_press(run(Action::SetPickerTab(shown.tab)))
        });
        let tabs = row().gap(4.0).children(tabs);
        let content = match vm.tab {
            PickerTab::Emoji => emojis(vm.emojis),
            PickerTab::Gifs => gifs(&vm),
            PickerTab::Stickers => stickers(vm),
        };
        let line = el().w_full().h(1.0).mb(6.0).fill(P::separator());
        let at = self.picker_spot();
        let picker = popup(PICKER)
            .w(PICKER_WIDTH)
            .child(tabs)
            .child(line)
            .child(content.h(PICKER_HEIGHT))
            .anchored(at.key, at.side, at.align, 8.0)
            .on_any_press(close_picker);
        Some(picker)
    }

    /// The sticker `at` this place of those to choose from.
    fn sticker(&self, sticker: &StickerVm, at: usize) -> El {
        /// How large it is, in its tile.
        const SIZE: f32 = 60.0;

        let still = sticker.image.as_deref();
        let still = still.and_then(|path| self.picture(path, SIZE));
        let still = still.map(|image| image.pixels().clone());
        let moving = sticker.moving.as_deref();
        let own = (sticker.sticker.width, sticker.sticker.height);
        let picture = self.moving(still, moving, own, (SIZE, SIZE), false, Spot::Panel);
        let tile = el().size(STICKER, STICKER).center().radius(Size::radius());
        let shown = match picture {
            None => emoji_button(&sticker.emoji, STICKER),
            Some(picture) => pressable(tile)
                .label(&*sticker.emoji)
                .hover_fill(P::surface_hover())
                .child(contain(&picture.pixels, SIZE, SIZE, 0.0).children(picture.coming)),
        };
        shown
            .key(at.to_string())
            .on_press(run(Action::SendSticker(sticker.sticker.clone())))
    }

    fn inline_panel(&self, vm: InlinePanelVm, width: f32) -> El {
        let close = icon_button(Icon::Close.path(), false);
        let mut head = row()
            .px(12.0)
            .py(2.0)
            .gap(Size::sm())
            .items_center()
            .child(badge(vm.badge, P::surface_elevated(), P::accent_text()))
            .child(text(vm.title, Size::small(), P::text_primary()));
        if let Some(notice) = vm.notice {
            head = head.child(line(notice, Size::small(), P::text_secondary()));
        }
        let head = head
            .child(el().grow(1.0))
            .child(close.on_press(run(Action::CloseInlineResults)));

        let mut results = col().padding(PANEL_PADDING);
        if let Some(error) = vm.error {
            results = results.child(paragraph(error, Size::small(), P::danger()));
        }
        if vm.grid {
            let shown = vm.results;
            let count = shown.len();
            let space = (width - PANEL_PADDING * 2.0, INLINE_TILE, 6.0);
            let tile = move |app: &Self, at| app.inline_tile(&shown[at]);
            results = results.child(tiles(count, space, tile));
        } else {
            results = results.children(vm.results.iter().map(|result| {
                let title = format!("[{}] {}", result.label, result.title);
                two_line_row(None, &title, &result.description, true)
                    .key(result.index.to_string())
                    .on_press(run(Action::SendInlineResult(result.index)))
            }));
        }
        let height = if vm.grid { 232.0 } else { 180.0 };
        col()
            .fill(P::surface())
            .child(head)
            .child(scrolled("inline").max_h(height).child(results))
    }

    fn inline_tile(&self, result: &InlineResultVm) -> El {
        let caption = [result.label.as_str(), &result.title];
        self.tile(
            INLINE_TILE,
            result.image.as_deref(),
            result.moving.as_deref(),
            &caption,
        )
        .key(result.index.to_string())
        .on_press(run(Action::SendInlineResult(result.index)))
    }

    /// A square to pick, `size` wide: a picture, which may move, or the `caption`'s lines.
    pub(crate) fn tile(
        &self,
        size: f32,
        image: Option<&Path>,
        moving: Option<&Path>,
        caption: &[&str],
    ) -> El {
        /// How many times wider than high a GIF may be to be sharp, for nothing tells of that.
        const WIDEST: f32 = 2.0;

        let tile = col().size(size, size).radius(Size::radius()).center();
        let tile = pressable(tile)
            .label(caption.join(" "))
            .fill(P::surface_elevated())
            .hover_fill(P::surface_hover())
            .border(1.0, P::border());
        let still = image.and_then(|path| self.picture(path, size));
        let still = still.map(|image| image.pixels().clone());
        let large = (size * WIDEST, size * WIDEST);
        if let Some(picture) = self.moving(still, moving, (0, 0), large, false, Spot::Panel) {
            let shown = cover(&picture.pixels, size, size, 8.0);
            return tile.child(shown.children(picture.coming));
        }
        let lines = caption.iter().enumerate().map(|(i, words)| {
            let line = if i == 0 && caption.len() > 1 {
                strong_line(*words, Size::small(), P::accent_text())
            } else {
                line(*words, Size::small(), P::text_secondary())
            };
            line.max_w(size - 12.0)
        });
        tile.children(lines)
    }
}

/// Closes the picker with a press beside it, which still does what it is for.
fn close_picker(_: &mut TelegramApp, _: PointerButton, at: PointerEvent, tx: &mut Tx) {
    let at = at.window();
    tx.elements_at(at.x, at.y, |app: &mut TelegramApp, under, _| {
        // Its button closes it itself
        let button = app.picker_spot().key;
        let keys = under.iter().filter_map(|element| element.key());
        let on_it = keys.into_iter().any(|key| key == PICKER || key == button);
        if !on_it && app.session.composer_vm().picker.is_some() {
            app.dispatch(Action::TogglePicker);
        }
    });
}

/// A part of the picker or the panel that scrolls.
fn scrolled(key: &'static str) -> El {
    col().key(key).min_h(0.0).scroll(ScrollSpec::default())
}

/// So many tiles with this side and this gap between them, in as many columns as there is space
/// for. Only the rows in view are built: what moves in the others would be played for nobody.
fn tiles(
    count: usize,
    (width, side, gap): (f32, f32, f32),
    tile: impl Fn(&TelegramApp, usize) -> El + 'static,
) -> El {
    let columns = (((width + gap) / (side + gap)) as usize).max(1);
    col().growth(GrowthSpec::default()).virtual_rows(
        count.div_ceil(columns),
        side + gap,
        |_: &TelegramApp, at| Cow::Owned(at.to_string()),
        move |app: &TelegramApp, at| {
            let first = at * columns;
            let those = first..(first + columns).min(count);
            let those = those.map(|at| tile(app, at));
            row().gap(gap).pb(gap).children(those)
        },
    )
}

fn stickers(vm: PickerVm) -> El {
    /// Between two of anything.
    const GAP: f32 = 4.0;

    let sets = vm.sets.iter().map(|set| {
        chip(&*set.title, set.active)
            .key(set.id.to_string())
            .on_press(run(Action::OpenStickerSet(set.id)))
    });
    let sets = row().gap(GAP).children(sets);
    let sets = el().key("sets").pb(6.0).scroll_x().child(sets);
    let shown = vm.stickers;
    let count = shown.len();
    let sticker = move |app: &TelegramApp, at: usize| app.sticker(&shown[at], at);
    let stickers = tiles(count, (PICKER_WIDTH, STICKER, GAP), sticker);
    col()
        .child(sets)
        .child(scrolled("stickers").grow(1.0).child(stickers))
}

fn emojis(emojis: &[&str]) -> El {
    let emojis = emojis.iter().map(|emoji| {
        emoji_button(emoji, 38.0)
            .key(emoji.to_string())
            .on_press(run(Action::InsertText((*emoji).to_owned())))
    });
    scrolled("emojis").child(row().flex_wrap().gap(2.0).children(emojis))
}

fn gifs(vm: &PickerVm) -> El {
    let topics = vm.gif_topics.iter().map(|(topic, name)| {
        chip(&**name, false)
            .key(topic.to_string())
            .on_press(run(Action::StartGifQuery((*topic).to_owned())))
    });
    col()
        .gap(6.0)
        .child(paragraph(vm.gif_hint, Size::small(), P::text_secondary()))
        .child(row().flex_wrap().gap(6.0).children(topics))
}
