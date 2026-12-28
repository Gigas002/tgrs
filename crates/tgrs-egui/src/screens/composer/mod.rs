//! The composer, its reply/edit banner, the inline bot panel and the emoji/sticker/GIF
//! picker, drawn from the session's
//! [`ComposerVm`](tgrs_app::session::view_model::composer::ComposerVm).

use egui::{
    Align, Frame, Key, Layout, Margin, Panel, Popup, PopupCloseBehavior, Rect, RectAlign, Role,
    ScrollArea, Sense, Stroke, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use tgrs_app::{
    session::{
        Action, Input,
        composer::PickerTab,
        view_model::composer::{InlinePanelVm, InlineResultVm, PickerVm},
    },
    theme::panels::Side,
};
use tgrs_assets::Icon;
use tgrs_egui_ui::{
    atoms::{
        button::{
            chip, emoji_button, icon_button, icon_button_size, main_icon_button, pointing, tab,
        },
        label::{label, line, strong, text},
        picture::{paint_contain, paint_cover},
        tag::badge,
        text_box::{composer, composer_height},
    },
    molecules::row::two_line_row,
    tokens::{NightPalette as P, Size},
};

use super::panel_at;
use crate::app::{TelegramApp, input_id};

/// Width and height of the picker.
const PICKER: Vec2 = Vec2::new(336.0, 360.0);

/// The composer, or a strip between it and the messages, at `side` of them.
fn strip(id: &str, side: Side, margin: Margin) -> Panel {
    panel_at(side, id).frame(Frame::new().fill(P::surface()).inner_margin(margin))
}

impl TelegramApp {
    pub(crate) fn composer(&mut self, ui: &mut Ui, side: Side, height: f32) {
        let vm = self.session.composer_vm();
        strip("composer", side, Margin::symmetric(10, 8)).show(ui, |ui| {
            let (gap, icon) = (Size::xs(), icon_button_size());
            ui.spacing_mut().item_spacing.x = gap;
            // Two buttons before the box, three after it
            let (before, after) = (2.0 * (icon.x + gap), 3.0 * (icon.x + gap));
            let width = ui.available_width() - before - after;
            let text = composer_height(ui, &self.session.composer.text, width);
            // As high as the theme says, until the text needs more
            let row = icon.y.max(height - 16.0);
            let size = vec2(ui.available_width(), text.max(row));
            let (space, _) = ui.allocate_exact_size(size, Sense::hover());
            let part = |left: f32, width: f32, height: f32| {
                let bottom = space.bottom() - (row - height).max(0.0) / 2.0;
                let rect = Rect::from_min_max(
                    pos2(space.left() + left, bottom - height),
                    pos2(space.left() + left + width, bottom),
                );
                let layout = Layout::left_to_right(Align::Min);
                UiBuilder::new().max_rect(rect).layout(layout)
            };
            ui.scope_builder(part(0.0, before, icon.y), |ui| {
                if icon_button(ui, Icon::Attach.path(), false).clicked() {
                    self.out.push(Action::PickFiles);
                }
                if icon_button(ui, Icon::Paste.path(), false).clicked() {
                    self.out.push(Action::PasteAttachment);
                }
            });
            ui.scope_builder(part(before, width, text), |ui| {
                self.message_box(ui, vm.placeholder);
            });
            ui.scope_builder(part(before + width + gap, after, icon.y), |ui| {
                self.picker(ui, vm.picker);
                let bell = if vm.silent { Icon::BellOff } else { Icon::Bell };
                if icon_button(ui, bell.path(), vm.silent).clicked() {
                    self.out.push(Action::ToggleSilent);
                }
                if main_icon_button(ui, Icon::Send.path()).clicked() {
                    self.out.push(Action::SendComposer);
                }
            });
        });
        if let Some(banner) = vm.banner {
            strip("banner", side, Margin::symmetric(14, 2)).show(ui, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Close.path(), false).clicked() {
                        self.out.push(Action::CancelReplyEdit);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        line(ui, text(banner.text, Size::small(), P::accent_text()));
                    });
                });
            });
        }
        if let Some(inline) = vm.inline {
            strip("inline", side, Margin::ZERO).show(ui, |ui| self.inline_panel(ui, inline));
        }
    }

    fn message_box(&mut self, ui: &mut Ui, placeholder: &str) {
        let id = input_id(Input::Composer);
        let send = ui.memory(|memory| memory.has_focus(id))
            && ui.input_mut(|i| {
                !i.modifiers.shift && i.consume_key(egui::Modifiers::NONE, Key::Enter)
            });
        let mut written = self.session.composer.text.clone();
        if composer(ui, id, &mut written, placeholder).changed() {
            self.out.push(Action::SetComposerText(written));
        }
        if send {
            self.out.push(Action::SendComposer);
        }
    }

    fn picker(&mut self, ui: &mut Ui, vm: Option<PickerVm>) {
        let button = icon_button(ui, Icon::Emoji.path(), vm.is_some());
        let mut open = vm.is_some();
        if let Some(vm) = vm {
            Popup::from_response(&button)
                .align(RectAlign::TOP_END)
                .open_bool(&mut open)
                .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    ui.set_min_size(PICKER);
                    ui.set_max_size(PICKER);
                    self.picker_tabs(ui, &vm);
                    match vm.tab {
                        PickerTab::Emoji => self.emojis(ui, vm.emojis),
                        PickerTab::Gifs => self.gifs(ui, &vm),
                        PickerTab::Stickers => self.stickers(ui, &vm),
                    }
                });
            if !open {
                self.out.push(Action::TogglePicker);
                return;
            }
        }
        if button.clicked() {
            self.out.push(Action::TogglePicker);
        }
    }

    fn picker_tabs(&mut self, ui: &mut Ui, vm: &PickerVm) {
        ui.horizontal(|ui| {
            for shown in &vm.tabs {
                if tab(ui, shown.label, shown.active).clicked() {
                    self.out.push(Action::SetPickerTab(shown.tab));
                }
            }
        });
        ui.separator();
    }

    fn emojis(&mut self, ui: &mut Ui, emojis: &[&str]) {
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for emoji in emojis {
                    if emoji_button(ui, emoji, 38.0).clicked() {
                        self.out.push(Action::InsertText((*emoji).to_owned()));
                    }
                }
            });
        });
    }

    fn gifs(&mut self, ui: &mut Ui, vm: &PickerVm) {
        label(ui, text(vm.gif_hint, Size::small(), P::text_secondary()));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(6.0);
            for (topic, name) in &vm.gif_topics {
                if chip(ui, name, false).clicked() {
                    self.out.push(Action::StartGifQuery((*topic).to_owned()));
                }
            }
        });
    }

    fn stickers(&mut self, ui: &mut Ui, vm: &PickerVm) {
        ScrollArea::horizontal().id_salt("sets").show(ui, |ui| {
            ui.horizontal(|ui| {
                for set in &vm.sets {
                    if chip(ui, &set.title, set.active).clicked() {
                        self.out.push(Action::OpenStickerSet(set.id));
                    }
                }
            });
        });
        let area = ScrollArea::vertical().id_salt("stickers");
        area.auto_shrink(false).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for sticker in &vm.stickers {
                    let response = match &sticker.image {
                        None => emoji_button(ui, &sticker.emoji, 68.0),
                        Some(path) => {
                            let size = Vec2::splat(68.0);
                            let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                            if response.hovered() {
                                ui.painter().rect_filled(rect, 8.0, P::surface_hover());
                            }
                            let source = self.picture(path);
                            paint_contain(ui, rect.shrink(4.0), source, 0.0);
                            pointing(ui, response)
                        }
                    };
                    if response.clicked() {
                        self.out.push(Action::SendSticker(sticker.sticker.clone()));
                    }
                }
            });
        });
    }

    fn inline_panel(&mut self, ui: &mut Ui, vm: InlinePanelVm) {
        Frame::new()
            .inner_margin(Margin::symmetric(12, 2))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = Size::sm();
                    badge(ui, vm.badge, P::surface_elevated(), P::accent_text());
                    ui.label(text(vm.title, Size::small(), P::text_primary()));
                    if let Some(notice) = vm.notice {
                        ui.label(text(notice, Size::small(), P::text_secondary()));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Close.path(), false).clicked() {
                            self.out.push(Action::CloseInlineResults);
                        }
                    });
                });
            });
        let height = if vm.grid { 232.0 } else { 180.0 };
        ScrollArea::vertical().max_height(height).show(ui, |ui| {
            ui.set_width(ui.available_width());
            Frame::new().inner_margin(Margin::same(6)).show(ui, |ui| {
                if let Some(error) = vm.error {
                    label(ui, text(error, Size::small(), P::danger()));
                }
                if vm.grid {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                        for result in &vm.results {
                            self.inline_tile(ui, result);
                        }
                    });
                } else {
                    for result in &vm.results {
                        let title = format!("[{}] {}", result.label, result.title);
                        if two_line_row(ui, None, &title, &result.description, true).clicked() {
                            self.out.push(Action::SendInlineResult(result.index));
                        }
                    }
                }
            });
        });
    }

    fn inline_tile(&mut self, ui: &mut Ui, result: &InlineResultVm) {
        let caption = [result.label.as_str(), &result.title];
        let image = result.image.as_deref();
        if self.tile(ui, 104.0, image, &caption).clicked() {
            self.out.push(Action::SendInlineResult(result.index));
        }
    }

    /// A square to pick, `size` wide: a picture, or the `caption`'s lines.
    pub(crate) fn tile(
        &mut self,
        ui: &mut Ui,
        size: f32,
        image: Option<&std::path::Path>,
        caption: &[&str],
    ) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, caption.join(" ")));
        let border = if response.hovered() || response.has_focus() {
            P::accent()
        } else {
            P::border()
        };
        ui.painter().rect(
            rect,
            8.0,
            P::surface_elevated(),
            Stroke::new(1.0, border),
            egui::StrokeKind::Outside,
        );
        if let Some(path) = image {
            let source = self.picture(path);
            paint_cover(ui, rect, source, 8.0);
        } else {
            let inner = rect.shrink(6.0);
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(inner));
            ui.add_space((inner.height() - caption.len() as f32 * Size::body() * 1.4) / 2.0);
            ui.vertical_centered(|ui| {
                for (i, words) in caption.iter().enumerate() {
                    let words = if i == 0 && caption.len() > 1 {
                        strong(*words, Size::small(), P::accent_text())
                    } else {
                        text(*words, Size::small(), P::text_secondary())
                    };
                    line(ui, words);
                }
            });
        }
        pointing(ui, response)
    }
}
