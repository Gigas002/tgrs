//! The open chat: header or selection bar, pinned strip, the timeline and its messages,
//! drawn from the session's [`ChatVm`] and [`RowVm`]s.

use egui::{
    Align, Align2, CentralPanel, Color32, Frame, Id, Layout, Margin, Panel, Rect, Role, Sense,
    Stroke, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use tgrs_app::{
    bridge::BackendCommand,
    session::{
        Action, Menu, MessageOp, Open,
        view_model::{
            chat::{
                ChatHeaderVm, ChatVm, CornerVm, PinnedStripVm, RowVm, SelectionBarVm, SponsoredVm,
                no_chat,
            },
            decode_base64,
            message::{LinkCardVm, MediaVm, MessageVm, ReplyVm},
        },
    },
    theme::{
        self,
        panels::{self, Side},
    },
};
use tgrs_assets::Icon;
use tgrs_core::model::TextStyle;
use tgrs_egui_ui::{
    atoms::{
        avatar::{Avatar, Face, paint_avatar},
        button::{ButtonKind, chip_with_icon, icon_button, pointing, text_button},
        label::{bold_font, label, line, strong, styled, text},
        message_text::{MessageText, StyledRun, TextEvent, message_text},
        picture::{self, Fit, paint_background, paint_contain, paint_cover},
        press::presses,
        tag::{date_pill, paint_badge, unread_colors},
    },
    icons::icon,
    molecules::{
        bubble::{Bubble, bubble, quote},
        title::title,
    },
    tokens::{Control, NightPalette as P, Size, Typeface},
};
use tgrs_i18n::t;

use super::{panel_at, title_lines};
use crate::app::{TelegramApp, minithumbnail_uri};

/// Width of a corner button.
const CORNER: f32 = 38.0;
/// Highest thumbnail of a link preview.
const LARGE_THUMBNAIL: f32 = 190.0;
/// Width of the square one.
const SMALL_THUMBNAIL: f32 = 54.0;

/// A [`TextStyle`] as the message text's run.
fn styled_run(range: std::ops::Range<usize>, s: TextStyle) -> StyledRun {
    StyledRun {
        range,
        bold: s.bold,
        italic: s.italic,
        underline: s.underline,
        strikethrough: s.strikethrough,
        dim: s.dim,
        code: s.code,
        link: s.link,
        mention: s.mention,
        spoiler: s.spoiler,
    }
}

/// A bar at `side` of the timeline, in the header's colors.
fn bar(id: &str, side: Side, height: f32) -> Panel {
    let frame = Frame::new()
        .fill(P::surface())
        .inner_margin(Margin::symmetric(14, 0));
    panel_at(side, id).exact_size(height).frame(frame)
}

impl TelegramApp {
    pub(crate) fn chat(&mut self, ui: &mut Ui) {
        let central = CentralPanel::default().frame(Frame::new().fill(P::bg()));
        let Some(vm) = self.session.chat_vm(self.timeline.is_at_end()) else {
            central.show(ui, |ui| {
                self.background(ui);
                ui.centered_and_justified(|ui| {
                    ui.with_layout(Layout::top_down(Align::Center), |ui| {
                        ui.add_space(ui.available_height() / 2.0);
                        date_pill(ui, no_chat());
                    });
                });
            });
            return;
        };
        central.show(ui, |ui| self.open_chat(ui, vm));
    }

    fn open_chat(&mut self, ui: &mut Ui, vm: ChatVm) {
        let chat_id = vm.header.chat_id;
        let mut header = Some(vm.header);
        let (mut selection, mut pinned) = (vm.selection, vm.pinned);
        for side in [Side::Top, Side::Bottom] {
            for panel in self.session.panels_at(&self.settings.theme.panels, side) {
                let size = self.settings.theme.panels.get(panel).size;
                match panel {
                    panels::Panel::Header => {
                        bar("chat-header", side, size).show(ui, |ui| {
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                if let Some(selection) = selection.take() {
                                    self.selection_bar(ui, selection);
                                } else if let Some(header) = header.take() {
                                    self.chat_header(ui, header);
                                }
                            });
                        });
                    }
                    panels::Panel::Pinned => {
                        if let Some(pinned) = pinned.take() {
                            let strip = bar("pinned", side, size);
                            strip.show(ui, |ui| self.pinned_strip(ui, pinned));
                        }
                    }
                    panels::Panel::Composer => self.composer(ui, side, size),
                    _ => {}
                }
            }
        }

        let space = ui.available_rect_before_wrap();
        self.background(ui);
        let mut timeline = std::mem::take(&mut self.timeline);
        timeline.show(ui, Id::unique(("timeline", chat_id)), &mut |ui, row| {
            self.timeline_row(ui, chat_id, row, vm.is_group);
        });
        self.timeline = timeline;
        for row in self.timeline.shown() {
            self.out.extend(self.session.row_shown(row));
        }
        self.corner(ui, space, &vm.corner);

        let released = ui.input(|i| i.pointer.primary_released());
        if released && self.session.timeline.pressed.is_some() {
            self.out.push(Action::MessageRelease);
        }
    }

    /// The theme's picture in the space that is left.
    fn background(&self, ui: &mut Ui) {
        let background = &self.settings.theme.background;
        let Some(path) = &background.image else {
            return;
        };
        let fit = match background.fit {
            theme::Fit::Cover => Fit::Cover,
            theme::Fit::Contain => Fit::Contain,
            theme::Fit::Stretch => Fit::Stretch,
            theme::Fit::Tile => Fit::Tile,
            theme::Fit::Center => Fit::Center,
        };
        let area = ui.available_rect_before_wrap();
        paint_background(ui, area, picture::file(path), fit, background.opacity);
    }

    fn selection_bar(&mut self, ui: &mut Ui, vm: SelectionBarVm) {
        ui.spacing_mut().item_spacing.x = 10.0;
        for (label, kind, action) in [
            (vm.forward, ButtonKind::Primary, Action::ForwardSelected),
            (vm.copy, ButtonKind::Plain, Action::CopySelected),
            (vm.delete, ButtonKind::Danger, Action::DeleteSelected(true)),
        ] {
            if text_button(ui, label, kind).clicked() {
                self.out.push(action);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if text_button(ui, vm.cancel, ButtonKind::Quiet).clicked() {
                self.out.push(Action::ClearSelection);
            }
        });
    }

    fn chat_header(&mut self, ui: &mut Ui, h: ChatHeaderVm) {
        let before = self.buttons_of(panels::Panel::Header, |place| &place.left);
        let after = self.buttons_of(panels::Panel::Header, |place| &place.right);
        ui.spacing_mut().item_spacing.x = 2.0;
        self.buttons(ui, &before);
        if !before.is_empty() {
            ui.add_space(8.0);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            self.buttons(ui, after.iter().rev());
            let color = if h.subtitle_active {
                P::accent_text()
            } else {
                P::text_secondary()
            };
            title(ui, 0.0, title_lines(h.title, h.subtitle, color));
        });
    }

    fn pinned_strip(&mut self, ui: &mut Ui, vm: PinnedStripVm) {
        let rect = ui.max_rect();
        let strip = ui.interact(rect, ui.scope_id().with("strip"), Sense::click());
        strip.widget_info(|| WidgetInfo::labeled(Role::Button, true, &vm.label));
        if strip.hovered() {
            ui.painter()
                .rect_filled(rect.expand2(vec2(14.0, 0.0)), 0.0, P::surface_hover());
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, Icon::Menu.path(), false).clicked() {
                self.out.push(Action::Open(Open::PinnedMessages));
            }
            let bar = vec2(3.0, (rect.height() - 16.0).max(8.0));
            let at = rect.left_center() + vec2(bar.x / 2.0, 0.0);
            let bar = Rect::from_center_size(at, bar);
            ui.painter().rect_filled(bar, 2.0, P::accent_text());
            let label = strong(vm.label, Size::small(), P::accent_text());
            let snippet = text(vm.snippet, Size::small(), P::text_secondary());
            title(ui, 13.0, [label, snippet]);
        });
        if pointing(ui, strip).clicked() {
            self.out.push(Action::CyclePinned);
        }
    }

    /// The buttons over the timeline's corner: to the next mention, and to the bottom or
    /// back to where a jump started.
    fn corner(&mut self, ui: &mut Ui, space: Rect, vm: &CornerVm) {
        let at = |up: f32| {
            let corner = space.right_bottom() - vec2(16.0 + CORNER, up + CORNER);
            Rect::from_min_size(corner, Vec2::splat(CORNER))
        };
        if vm.mentions > 0 {
            let rect = at(if vm.down { 60.0 } else { 12.0 });
            let button = corner_button(ui, rect, "next-mention", vm.mentions);
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                "@",
                bold_font(Size::body()),
                P::text_primary(),
            );
            if button.clicked() {
                self.out.push(Action::JumpNextMention);
            }
        }
        if vm.down {
            let rect = at(12.0);
            let unread = if vm.can_return { 0 } else { vm.unread };
            let (glyph, color) = if vm.can_return {
                (Icon::Return, P::accent_text())
            } else {
                (Icon::Down, P::text_primary())
            };
            let button = corner_button(ui, rect, glyph.path(), unread);
            let area = Rect::from_center_size(rect.center(), Vec2::splat(20.0));
            icon(glyph.path(), 20.0, color).paint_at(ui, area);
            if button.clicked() {
                let ctrl = ui.input(|i| i.modifiers.ctrl);
                self.out.push(Action::ScrollDownOrReturn(ctrl));
            }
        }
    }

    fn timeline_row(&mut self, ui: &mut Ui, chat_id: i64, row: usize, is_group: bool) {
        match self.session.row_vm(row, is_group) {
            None => {}
            Some(RowVm::Day(day)) => {
                ui.add_space(8.0);
                ui.vertical_centered(|ui| date_pill(ui, day));
                ui.add_space(8.0);
            }
            Some(RowVm::Unread(label)) => {
                ui.add_space(6.0);
                Frame::new()
                    .fill(P::surface())
                    .inner_margin(Margin::symmetric(0, 5))
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(strong(label, Size::small(), P::accent_text()));
                        });
                    });
                ui.add_space(6.0);
            }
            Some(RowVm::Message(m)) => {
                ui.push_id(m.id, |ui| self.message_row(ui, chat_id, &m));
            }
            Some(RowVm::Sponsored(s)) => {
                ui.push_id(("sponsored", s.message_id), |ui| {
                    self.sponsored_row(ui, &s);
                });
            }
        }
    }

    fn sponsored_row(&mut self, ui: &mut Ui, s: &SponsoredVm) {
        ui.add_space(Size::sm());
        ui.horizontal(|ui| {
            ui.add_space(Size::lg());
            Frame::new()
                .fill(P::surface())
                .stroke(Stroke::new(1.0, P::accent()))
                .corner_radius(10.0)
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_max_width(Size::bubble_width());
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.horizontal(|ui| {
                        label(ui, strong(s.badge, Size::small(), P::accent_text()));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if text_button(ui, s.about_label, ButtonKind::Plain).clicked() {
                                self.out.push(Action::OpenSponsoredInfo {
                                    chat_id: s.chat_id,
                                    message_id: s.message_id,
                                });
                            }
                        });
                    });
                    if !s.title.is_empty() {
                        label(ui, strong(&s.title, Size::body(), P::text_primary()));
                    }
                    if !s.body.is_empty() {
                        label(ui, text(&s.body, Size::body(), P::text_secondary()));
                    }
                    if s.has_action
                        && text_button(ui, &s.button_text, ButtonKind::Primary).clicked()
                    {
                        self.out.push(Action::ClickSponsoredMessage {
                            chat_id: s.chat_id,
                            message_id: s.message_id,
                        });
                    }
                });
        });
        ui.add_space(Size::sm());
    }

    fn message_row(&mut self, ui: &mut Ui, chat_id: i64, m: &MessageVm) {
        let row = ui.max_rect();
        if !ui.is_sizing_pass() {
            self.message_mouse(ui, chat_id, m, row);
        }
        let above = if m.grouped { 2.0 } else { Size::sm() };
        let (side, avatar_size) = (Size::lg(), Size::message_avatar());
        let column = if m.avatar_column {
            avatar_size + 8.0
        } else {
            0.0
        };
        let space = Rect::from_min_max(
            row.min + vec2(side + column, above),
            pos2(row.right() - side, row.bottom()),
        );
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(space)
                .layout(Layout::top_down(Align::Min)),
        );
        let look = Bubble {
            outgoing: m.outgoing,
            bare: m.bare,
            grouped: m.grouped,
            last_in_group: m.last_in_group,
            tails: self.settings.theme.chat.bubble_tails,
        };
        bubble(&mut inner, look, &mut |ui| self.message(ui, m));
        let bottom = inner.min_rect().bottom();
        if m.show_avatar {
            let corner = pos2(row.left() + side, bottom - avatar_size);
            let avatar = Avatar {
                face: Face::Text(&m.initials),
                color: P::peer(m.sender_seed),
                online: false,
            };
            paint_avatar(
                ui,
                Rect::from_min_size(corner, Vec2::splat(avatar_size)),
                avatar,
            );
        }
        ui.allocate_space(vec2(row.width(), bottom - row.top() + 1.0));
    }

    /// What the mouse does on a message beside its text and buttons: selects, replies,
    /// opens the menu.
    fn message_mouse(&mut self, ui: &mut Ui, chat_id: i64, m: &MessageVm, row: Rect) {
        if m.selected || m.highlighted {
            ui.painter().rect_filled(row, 0.0, P::selection_overlay());
        }
        let area = ui.interact(row, ui.scope_id().with("area"), Sense::click_and_drag());
        let clicks = presses(ui.ctx());
        let (toggle, at, down, menu) = ui.input(|i| {
            (
                i.modifiers.ctrl,
                i.pointer.latest_pos(),
                i.pointer.primary_down(),
                i.pointer.secondary_clicked(),
            )
        });
        let on_text = !toggle && !area.is_pointer_button_down_on();
        if clicks > 0 && !on_text && ui.rect_contains_pointer(row) {
            self.out.push(Action::MessagePress {
                message_id: m.id,
                clicks,
                toggle,
            });
        }
        let pressed = self.session.timeline.pressed;
        if down
            && pressed.is_some_and(|id| id != m.id)
            && at.is_some_and(|at| row.y_range().contains(at.y))
        {
            self.out.push(Action::MessageDrag(m.id));
        }
        if menu && ui.rect_contains_pointer(row) {
            self.open_menu(
                ui,
                Menu::Message {
                    chat_id,
                    message_id: m.id,
                },
            );
        }
    }

    /// What is in the bubble. Drawn twice, first only to see how big it is.
    fn message(&mut self, ui: &mut Ui, m: &MessageVm) {
        ui.spacing_mut().item_spacing = vec2(4.0, 3.0);
        if m.show_sender {
            let color = P::peer(m.sender_seed);
            line(ui, styled(&m.sender, Typeface::sender(), color));
        }
        if let Some(from) = &m.forwarded {
            line(ui, strong(from, Size::small(), P::accent_text()));
        }
        if let Some(reply) = &m.reply {
            self.reply(ui, m, reply);
        }
        if let Some(media) = &m.media {
            self.media(ui, m.id, media);
        }
        if !m.text.text.is_empty() && !m.bare {
            self.message_text(ui, m);
        }
        if let Some(card) = &m.link_card {
            self.link_card(ui, m, card);
        }
        if let Some((url, shown)) = &m.bare_link {
            let link = ui
                .horizontal(|ui| {
                    ui.add(icon(Icon::Link.path(), 13.0, P::accent_text()));
                    line(ui, text(shown, Size::small(), P::accent_text())).interact(Sense::click())
                })
                .inner;
            if pointing(ui, link).clicked() {
                self.open_url(url);
            }
        }
        if !m.reactions.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for reaction in &m.reactions {
                    let (icon_path, text) = if reaction.custom {
                        (Some(Icon::Star.path()), reaction.count.to_string())
                    } else {
                        (None, reaction.label.clone())
                    };
                    if chip_with_icon(ui, icon_path, text, reaction.chosen).clicked() {
                        let react = MessageOp::React(reaction.emoji.clone());
                        self.out.push(Action::Message(react, m.id));
                    }
                }
            });
        }
        meta(ui, m);
    }

    fn open_url(&mut self, url: &str) {
        let open = BackendCommand::OpenUrl(url.to_owned());
        self.out.push(Action::Command(open));
    }

    fn reply(&mut self, ui: &mut Ui, m: &MessageVm, reply: &ReplyVm) {
        let sender_color = reply.sender_seed.map_or_else(P::accent_text, P::peer);
        let quoted = quote(ui, reply.target.is_some(), reply_bar(m), |ui| {
            line(ui, strong(&reply.sender, Size::small(), sender_color));
            line(ui, text(&reply.text, Size::small(), P::text_secondary()));
        });
        if quoted.clicked()
            && let Some(target) = reply.target
        {
            self.out.push(Action::JumpTo {
                message_id: target,
                from: Some(m.id),
            });
        }
    }

    fn media(&mut self, ui: &mut Ui, message_id: i64, media: &MediaVm) {
        let open = Action::Message(MessageOp::OpenMedia, message_id);
        let source = match (&media.image, &media.minithumbnail) {
            (Some(path), _) => Some(self.picture(path)),
            (None, Some(base64)) => self.minithumbnail(message_id, base64),
            (None, None) => None,
        };
        if let Some(source) = source {
            let (width, height) = media.size;
            let scale = (ui.available_width() / width).min(1.0);
            let sense = if media.opens_externally {
                Sense::click()
            } else {
                Sense::hover()
            };
            let (rect, response) = ui.allocate_exact_size(vec2(width, height) * scale, sense);
            if ui.is_rect_visible(rect) {
                let radius = if media.is_sticker { 0.0 } else { 8.0 };
                paint_contain(ui, rect, source, radius);
            }
            if media.opens_externally && pointing(ui, response).clicked() {
                self.out.push(open.clone());
            }
        }
        if let Some(label) = &media.file_label {
            let file = Frame::new()
                .fill(P::surface_elevated())
                .corner_radius(Size::radius())
                .inner_margin(Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = Size::sm();
                        let open = t!("gui-open");
                        let used = open.chars().count() as f32 * Size::small();
                        ui.scope(|ui| {
                            ui.set_max_width((ui.available_width() - used).max(40.0));
                            line(ui, text(label, Size::small(), P::text_primary()));
                        });
                        ui.label(strong(open, Size::small(), P::accent_text()));
                    });
                })
                .response
                .interact(Sense::click());
            if pointing(ui, file).clicked() {
                self.out.push(open);
            }
        }
    }

    /// The tiny picture that came with the message, decoded once.
    fn minithumbnail(
        &mut self,
        message_id: i64,
        base64: &str,
    ) -> Option<egui::ImageSource<'static>> {
        let bytes = self
            .minithumbnails
            .entry(message_id)
            .or_insert_with(|| decode_base64(base64).map(Into::into))
            .clone()?;
        Some(egui::ImageSource::Bytes {
            uri: minithumbnail_uri(message_id).into(),
            bytes: egui::load::Bytes::Shared(bytes),
        })
    }

    fn message_text(&mut self, ui: &mut Ui, m: &MessageVm) {
        let runs: Vec<StyledRun> = m
            .text
            .runs
            .iter()
            .map(|run| styled_run(run.range.clone(), run.style))
            .collect();
        let shown = MessageText {
            text: &m.text.text,
            runs: &runs,
            spoilers: !m.has_spoiler || m.spoiler_revealed,
            selection: m.text_selection.clone(),
            dragging: m.text_dragging,
            color: Control::bubble(m.outgoing).style().foreground,
        };
        let action = match message_text(ui, shown) {
            None => return,
            Some(TextEvent::Press { at, clicks }) => {
                // Copying is for the message now, not for a text box
                ui.memory_mut(|memory| {
                    if let Some(id) = memory.focused() {
                        memory.surrender_focus(id);
                    }
                });
                Action::TextPress {
                    message_id: m.id,
                    at,
                    clicks,
                }
            }
            Some(TextEvent::Drag(at)) => Action::TextDrag { at },
            Some(TextEvent::Release(at)) => {
                self.out.extend(at.map(|at| Action::TextDrag { at }));
                Action::TextRelease
            }
        };
        self.out.push(action);
    }

    fn link_card(&mut self, ui: &mut Ui, m: &MessageVm, card: &LinkCardVm) {
        let thumbnail = card.thumbnail.as_deref().map(|path| self.picture(path));
        let words = |ui: &mut Ui| {
            for (words, color, bold) in [
                (&card.site_name, P::accent_text(), true),
                (&card.title, P::text_primary(), true),
                (&card.description, P::text_secondary(), false),
            ] {
                if !words.is_empty() {
                    let size = Size::small();
                    let words = if bold {
                        strong(words, size, color)
                    } else {
                        text(words, size, color)
                    };
                    label(ui, words);
                }
            }
        };
        let shown = quote(ui, true, reply_bar(m), |ui| match thumbnail {
            None => words(ui),
            Some(source) if card.large => {
                words(ui);
                ui.add_space(4.0);
                let width = ui.available_width();
                let size = vec2(width, (width * 0.55).min(LARGE_THUMBNAIL));
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                paint_cover(ui, rect, source, 6.0);
            }
            Some(source) => {
                let width = (ui.available_width() - SMALL_THUMBNAIL - 8.0).max(0.0);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_max_width(width);
                        if !ui.is_sizing_pass() {
                            ui.set_min_width(width);
                        }
                        words(ui);
                    });
                    ui.add_space(4.0);
                    let size = Vec2::splat(SMALL_THUMBNAIL);
                    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                    paint_cover(ui, rect, source, 6.0);
                });
            }
        });
        if shown.clicked() {
            self.open_url(&card.url);
        }
    }
}

/// The color of the bar beside what `m` quotes.
fn reply_bar(m: &MessageVm) -> Color32 {
    if m.outgoing {
        P::reply_bar_out()
    } else {
        P::reply_bar_in()
    }
}

/// The time and what happened to the message, at the bubble's right.
fn meta(ui: &mut Ui, m: &MessageVm) {
    let color = if m.bare {
        P::text_primary()
    } else if m.outgoing {
        P::meta_out()
    } else {
        P::meta_in()
    };
    let words = styled(&m.time, Typeface::time(), color);
    let read_icon = m.read.icon().map(Icon::path);
    let content = |ui: &mut Ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            ui.label(words.clone());
            if let Some(path) = read_icon {
                ui.add(icon(path, 13.0, color));
            }
        });
    };
    let draw = |ui: &mut Ui| {
        if m.bare {
            Frame::new()
                .fill(P::date_pill())
                .corner_radius(10.0)
                .inner_margin(Margin::symmetric(7, 1))
                .show(ui, content);
        } else {
            content(ui);
        }
    };
    if ui.is_sizing_pass() {
        draw(ui);
    } else {
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 0.0),
            Layout::right_to_left(Align::Min),
            draw,
        );
    }
}

/// A round button over the timeline, with how many are `unread` in its corner.
fn corner_button(ui: &mut Ui, rect: Rect, name: &'static str, unread: i32) -> egui::Response {
    let response = ui.interact(rect, ui.scope_id().with(name), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let fill = if response.hovered() || response.has_focus() {
        P::surface_hover()
    } else {
        P::to_down()
    };
    let painter = ui.painter();
    let border = Stroke::new(1.0, P::border());
    painter.circle(rect.center(), CORNER / 2.0, fill, border);
    if unread > 0 {
        let corner = pos2(rect.right() + 3.0, rect.top() - 5.0);
        let colors = unread_colors(false, false);
        paint_badge(ui, Align2::RIGHT_TOP, corner, &unread.to_string(), colors);
    }
    pointing(ui, response)
}
