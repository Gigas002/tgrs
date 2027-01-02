//! The open chat: header or selection bar, pinned strip, the timeline and its messages,
//! drawn from the session's [`ChatVm`] and [`RowVm`]s.

mod corners;
mod files;
mod pictures;

use std::borrow::Cow;

use rune::{Color, Drag, El, GrowthSpec, Image, Phase, PointerPress, ScrollSpec, Tx, col, el, row};
use tgrs_app::{
    bridge::BackendCommand,
    player::Spot,
    session::{
        Action, Menu, MessageOp, Open,
        view_model::{
            chat::{
                ChatHeaderVm, ChatVm, CornerFace, CornerVm, PinnedStripVm, RowVm, SelectionBarVm,
                SelectionButtonVm, SelectionOp, SponsoredVm, no_chat,
            },
            message::{
                AlbumTileVm, BlockquoteVm, CodeBlockVm, LinkCardVm, MediaVm, MessageVm, ReplyVm,
                album, picture::Place,
            },
        },
    },
    theme::{
        self,
        chat::{CornerButtons, Links, Quotes, Reactions, SelectionBar, Spoilers, TailShape, Time},
        panels::{Panel, Side},
    },
};
use tgrs_assets::Icon;
use tgrs_core::{model::TextStyle, syntax::SyntaxTokenKind};
use tgrs_i18n::t;
use tgrs_rune_ui::{
    atoms::{
        avatar::{Avatar, Face, avatar},
        button::{ButtonKind, chip_with_icon, icon_button, pressable, text_button},
        label::{line, paragraph, strong, strong_line, strong_paragraph, text, titles},
        message_text::{End, MessageText, StyledRun, message_text},
        message_time::{message_time, time_at_end},
        picture::{Fit, background, contain, cover, selected_over},
        reaction::{Reaction, reaction},
        reveal::reveals,
        tag::{date_pill, unread_bar},
    },
    icons::icon,
    molecules::{
        beside::share_button,
        bubble::{Behind, Bubble, Tail, bubble, quote},
        corner_button::{self, CornerButton, corner_button},
        selection::{check, selection_button, selection_cancel},
        sliding,
        strip::{self, pinned_bar, pinned_bar_of, strip_button},
    },
    tokens::{Control, NightPalette as P, Size, Typeface},
};

#[cfg(feature = "bot-keyboards")]
use super::bot_buttons;
use super::{bar, chat_bar, marks, outer_line};
use crate::app::{Picture, TIMELINE, TelegramApp, run};

/// Highest thumbnail of a link preview.
const LARGE_THUMBNAIL: f32 = 190.0;
/// Width of the square one.
const SMALL_THUMBNAIL: f32 = 54.0;

/// The message a row of the timeline shows, to be found where the pointer is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MessageId(i64);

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

/// The key of the text of a message: there can be more than one in a bubble.
fn text_key(message_id: i64) -> String {
    format!("text-{message_id}")
}

impl TelegramApp {
    /// The chat in `width` of space.
    pub(crate) fn chat(&self, width: f32, narrow_back: bool, notice: Option<El>) -> El {
        let pane = col().grow(1.0).shrink().h_full().fill(P::bg());
        let Some(vm) = self.session.chat_vm(self.at_bottom) else {
            let pane = pane.children(self.background()).children(self.decorations(
                theme::decorations::Target::Chat,
                theme::decorations::Layer::Behind,
            ));
            return pane
                .center()
                .child(date_pill(no_chat()))
                .children(self.decorations(
                    theme::decorations::Target::Chat,
                    theme::decorations::Layer::Above,
                ));
        };
        self.open_chat(pane, vm, width, narrow_back, notice)
    }

    fn open_chat(
        &self,
        pane: El,
        vm: ChatVm,
        width: f32,
        narrow_back: bool,
        notice: Option<El>,
    ) -> El {
        let chat_id = vm.header.chat_id;
        let mut header = Some((vm.selection, vm.header));
        let mut pinned = vm.pinned;
        let panels = &self.settings.theme.panels;
        let mut bars = |side| -> Vec<El> {
            let drawn = |panel: Panel| {
                let high = panels.get(panel).size;
                let place = chat_bar(bar(high), side);
                match panel {
                    Panel::Header => header.take().map(|vm| match vm {
                        (Some(selection), _) => {
                            let look = self.settings.theme.chat.selection_bar;
                            let fill = |place| selection_bar(place, selection, look);
                            sliding::top_bar(place, high, ("selection", true), fill)
                        }
                        (None, header) => {
                            let buttons = self.buttons(panel);
                            let fill = |place| chat_header(place, header, buttons, narrow_back);
                            sliding::top_bar(place, high, ("header", false), fill)
                        }
                    }),
                    Panel::Pinned => pinned.take().map(|vm| pinned_strip(place, vm)),
                    Panel::Composer => Some(self.composer(side, width).key("composer")),
                    Panel::Folders | Panel::Chats | Panel::Info | Panel::Status => None,
                }
            };
            let shown = self.session.panels_at(panels, side);
            let shown = shown.into_iter().filter_map(drawn).enumerate();
            let shown = shown.map(|(at, bar)| {
                // The first is at the edge of the chat
                let next = (at > 0).then(|| outer_line(side)).flatten();
                bar.children(next)
            });
            shown.collect()
        };
        let over = bars(Side::Top);
        let mut under = bars(Side::Bottom);
        under.reverse();

        let is_group = vm.is_group;
        let rows = col()
            .growth(GrowthSpec::default())
            .virtual_rows(
                self.session.timeline.rows.len(),
                60.0,
                |app: &Self, i| Cow::Owned(app.row_key(i)),
                move |app: &Self, i| app.timeline_row(chat_id, i, is_group, width),
            )
            .on_visible_rows(|app: &mut Self, rows| {
                app.see_rows(rows);
                false
            });
        let within = self.session.end_within(Size::corner_after());
        let list = col()
            .key(TIMELINE)
            .w_full()
            .h_full()
            .scroll(ScrollSpec::stick_bottom())
            .on_scroll_tail_gap_if(within, |app: &mut Self, away| {
                app.is_at_bottom_later(!away);
                false
            })
            // Few messages are at the bottom
            .child(el().grow(1.0))
            .child(rows.pb(Size::list_bottom()));
        // Another chat's list isn't this one scrolled
        let space = col().key(chat_id.to_string()).w_full().grow(1.0).min_h(0.0);
        let bars = [(Side::Top, &over), (Side::Bottom, &under)];
        let bars = bars.into_iter().filter(|(_, bars)| !bars.is_empty());
        let lines = bars.filter_map(|(side, _)| outer_line(side));
        let space = space
            .children(self.background())
            .children(self.decorations(
                theme::decorations::Target::Chat,
                theme::decorations::Layer::Behind,
            ))
            .child(list)
            .children(self.decorations(
                theme::decorations::Target::Chat,
                theme::decorations::Layer::Above,
            ))
            .children(lines)
            .children(corner(&vm.corner, self.settings.theme.chat.corner_buttons))
            .children(notice);
        pane.children(over).child(space).children(under)
    }

    /// The theme's picture behind the messages.
    fn background(&self) -> Option<El> {
        let theme::Background { fit, opacity, .. } = &self.settings.theme.background;
        let fit = match fit {
            theme::Fit::Cover => Fit::Cover,
            theme::Fit::Contain => Fit::Contain,
            theme::Fit::Stretch => Fit::Stretch,
            theme::Fit::Tile => Fit::Tile,
            theme::Fit::Center => Fit::Center,
        };
        let image = self.background.as_ref()?;
        Some(background(image, fit, *opacity).key("background"))
    }

    fn timeline_row(&self, chat_id: i64, row: usize, is_group: bool, width: f32) -> El {
        match self.session.row_vm(row, is_group) {
            None => el(),
            Some(RowVm::Day(day)) => {
                let place = el().w_full().justify_center();
                let place = place.pt(Size::service_margin_top());
                place
                    .pb(Size::service_margin_bottom())
                    .child(date_pill(day))
            }
            Some(RowVm::Unread(label)) => {
                let place = el().w_full().pt(Size::unread_bar_top());
                place.pb(Size::unread_bar_bottom()).child(unread_bar(label))
            }
            Some(RowVm::Message(m)) => self.message_row(chat_id, &m, width),
            Some(RowVm::Sponsored(s)) => self.sponsored_row(&s, width),
        }
    }

    fn sponsored_row(&self, s: &SponsoredVm, width: f32) -> El {
        let chat_id = s.chat_id;
        let message_id = s.message_id;
        let max_w = (width - 2.0 * Size::lg()).clamp(80.0, Size::bubble_width());
        let header = row()
            .w_full()
            .items_center()
            .justify_between()
            .child(strong(s.badge, Size::small(), P::accent_text()))
            .child(text_button(s.about_label, ButtonKind::Plain).on_press(run(
                Action::OpenSponsoredInfo {
                    chat_id,
                    message_id,
                },
            )));
        let mut card = col()
            .key(format!("sponsored-{message_id}"))
            .max_w(max_w)
            .padding(12.0)
            .gap(6.0)
            .radius(10.0)
            .fill(P::surface())
            .border(1.0, P::accent())
            .child(header);
        if !s.title.is_empty() {
            card = card.child(strong_paragraph(
                s.title.clone(),
                Size::body(),
                P::text_primary(),
            ));
        }
        if !s.body.is_empty() {
            card = card.child(paragraph(s.body.clone(), Size::body(), P::text_secondary()));
        }
        if s.has_action {
            card = card.child(
                text_button(s.button_text.clone(), ButtonKind::Primary).on_press(run(
                    Action::ClickSponsoredMessage {
                        chat_id,
                        message_id,
                    },
                )),
            );
        }
        row().w_full().px(Size::lg()).py(Size::sm()).child(card)
    }

    fn message_row(&self, chat_id: i64, m: &MessageVm, width: f32) -> El {
        let above = if m.grouped {
            Size::group_gap()
        } else {
            Size::message_gap()
        };
        let column = if m.avatar_column {
            Size::message_avatar() + Size::message_avatar_gap()
        } else {
            0.0
        };
        let [near, far] = [Size::message_margin(), Size::message_far_margin()];
        let selection = self.settings.theme.chat.selection;
        let picked = m.check(selection);
        // The user's own messages make room for the marks
        let aside = picked.filter(|_| m.outgoing);
        let aside = aside.map_or(0.0, |_| (Size::check_room() - near).max(0.0));
        let floats = self.floats(m);
        let widest = if floats {
            f32::INFINITY
        } else {
            Size::bubble_width()
        };
        let max_width = (width - near - far - column).clamp(80.0, widest);
        let chat = &self.settings.theme.chat;
        let tail = chat.bubble_tails.then_some(match chat.tail_shape {
            TailShape::Corner => Tail::Corner,
            TailShape::Curve => Tail::Curve,
        });
        let mut look = Bubble {
            outgoing: m.outgoing,
            bare: m.bare,
            covered: floats,
            grouped: m.grouped,
            last_in_group: m.last_in_group,
            over_buttons: m.buttons_below,
            tail,
            max_width,
        };
        let pictures = self.picture_place(m, &look);
        if let Some(place) = pictures {
            look.max_width = place.size.0;
            look.covered = !m.has_more_over_media() && !self.has_more_under_media(m);
        }
        let message_id = m.id;
        let mut line = row()
            .w_full()
            .pl(if m.outgoing { far } else { near })
            .pr(if m.outgoing { near } else { far })
            .pt(above)
            .pb(Size::message_gap_below())
            .items_end()
            .data(MessageId(message_id))
            .on_drag(move |app: &mut Self, drag, tx| app.drag_message(message_id, drag, tx))
            .on_secondary_press(move |app: &mut Self, at: PointerPress, _: &mut Tx| {
                let menu = Menu::Message {
                    chat_id,
                    message_id,
                };
                app.open_menu(menu, [at.x, at.y, 0.0, 0.0]);
            });
        if m.has_colored_row(selection) {
            line = line.fill(P::selection_overlay());
        }

        if m.outgoing {
            line = line.justify_end();
        }
        if m.avatar_column {
            let pic = m
                .show_avatar
                .then(|| {
                    m.sender_avatar
                        .as_deref()
                        .and_then(|p| self.picture(p, Size::message_avatar()))
                })
                .flatten();
            let face = Avatar {
                face: match &pic {
                    Some(p) => Face::Picture(p.pixels()),
                    None => Face::Text(&m.initials),
                },
                colors: P::picture(m.sender_seed),
                dot: None,
            };
            let shown = m.show_avatar.then(|| avatar(face, Size::message_avatar()));
            line = line.child(el().w(column).children(shown));
        }
        let bubble = P::in_message(m.has_selected_colors(selection), || {
            bubble(look, self.message(m, &look, pictures))
        });
        let bubble = if m.time_waits {
            reveals(bubble)
        } else {
            bubble
        };
        let bubble = self.with_corners(bubble, m, max_width);
        #[cfg(feature = "bot-keyboards")]
        let (bubble, under) = if m.buttons_below {
            bot_buttons::under_message(bubble, m, &look)
        } else {
            (bubble, 0.0)
        };
        #[cfg(not(feature = "bot-keyboards"))]
        let under = 0.0;
        let check = picked.map(|picked| {
            let icon = picked.then(|| Icon::Picked.path());
            sliding::mark(check(icon, Size::message_gap_below() + under).key("check"))
        });
        let bubble = if m.outgoing {
            sliding::aside(bubble, aside)
        } else {
            bubble
        };
        let share = m.shares.then(|| {
            let forward = Action::Message(MessageOp::Forward, message_id);
            let path = Icon::ForwardFilled.path();
            share_button(path, t!("menu-forward"), under, |button| {
                button.on_press(run(forward))
            })
        });
        line.child(bubble).children(share).children(check)
    }

    /// Selects, or replies to, the messages the mouse is pressed on and dragged over, beside
    /// their texts and buttons.
    fn drag_message(&mut self, message_id: i64, drag: &Drag, tx: &mut Tx) {
        match drag.phase {
            Phase::Down => self.dispatch(Action::MessagePress {
                message_id,
                clicks: drag.clicks as usize,
                toggle: drag.press_mods.ctrl,
            }),
            Phase::Move => {
                // Rows are as wide as the timeline: only the height matters
                let inside = drag.window[0] - drag.x + 1.0;
                tx.elements_at(inside, drag.window[1], |app: &mut Self, under, _| {
                    let over = under.iter().find_map(|row| row.data::<MessageId>());
                    let pressed = app.session.timeline.pressed;
                    if let Some(&MessageId(over)) = over
                        && pressed.is_some_and(|id| id != over)
                    {
                        app.dispatch(Action::MessageDrag(over));
                    }
                });
            }
            Phase::Up => self.dispatch(Action::MessageRelease),
        }
    }

    /// Selects in the text of a message, and opens its links.
    fn drag_text(&mut self, message_id: i64, drag: &Drag, tx: &mut Tx) {
        let (phase, clicks) = (drag.phase, drag.clicks as usize);
        // While messages are being selected the press was on the message, not on its text
        let on_message = phase != Phase::Down && self.session.timeline.pressed.is_some();
        if drag.press_mods.ctrl || on_message {
            self.drag_message(message_id, drag, tx);
            return;
        }
        let moved = drag.dx != 0.0 || drag.dy != 0.0;
        if phase == Phase::Down {
            // Copying is for the message now, not for a text box
            tx.blur();
        }
        let [x, y] = drag.window;
        let text = text_key(message_id);
        tx.text_offset_at(text, x, y, move |app: &mut Self, at, _| {
            if let Some(at) = at {
                match phase {
                    Phase::Down => app.dispatch(Action::TextPress {
                        message_id,
                        at,
                        clicks,
                    }),
                    Phase::Move | Phase::Up if moved => app.dispatch(Action::TextDrag { at }),
                    Phase::Move | Phase::Up => {}
                }
            }
            if phase == Phase::Up {
                app.dispatch(Action::TextRelease);
            }
        });
    }

    /// The link of `m` that is there once more under its text.
    fn link_row<'a>(&self, m: &'a MessageVm) -> Option<&'a (String, String)> {
        let shown = self.settings.theme.chat.link_row;
        m.bare_link.as_ref().filter(|_| shown)
    }

    fn has_more_under_media(&self, m: &MessageVm) -> bool {
        m.has_more_under_media() || self.link_row(m).is_some()
    }

    /// What is in the bubble with this `look`; the place of `pictures` that go to its edges.
    fn message(&self, m: &MessageVm, look: &Bubble, pictures: Option<Place>) -> Vec<El> {
        let width = look.content_width();
        let inline = self.settings.theme.chat.time == Time::Inline && !m.bare;
        let mut end = inline.then(|| time_at_end(&m.time, marks(m.read)));
        let link_row = self.link_row(m);
        let floats = self.floats(m);
        let mut parts = Vec::new();
        if m.show_sender {
            let color = P::peer(m.sender_seed);
            let mut font = Typeface::sender();
            font.line_height = font.size * Size::name_line();
            parts.push(line(&*m.sender, font, color).key("sender"));
        }
        if floats {
            parts.push(self.floating(m, look.max_width));
        } else if let Some(from) = &m.forwarded {
            let from = strong_line(&**from, Size::quote_text(), service_color(m));
            parts.push(from.key("forwarded"));
        }
        if let Some(reply) = m.reply.as_ref().filter(|_| !floats) {
            parts.push(self.reply_quote(m, reply));
        }
        let others = [!parts.is_empty(), self.has_more_under_media(m)];
        self.files(m, look, others, &mut end, &mut parts);
        if let Some(place) = pictures {
            let last = !self.has_more_under_media(m);
            parts.push(self.pictures(m, look, place, [parts.is_empty(), last]));
            if last {
                // The time is on them
                return parts;
            }
        } else if !m.album.is_empty() {
            self.album(&m.album, width, &mut parts);
        } else if let Some(media) = m
            .media
            .as_ref()
            .filter(|media| !floats && media.file.is_none())
        {
            self.media(m.id, media, width, &mut parts);
        }
        if !m.bare {
            let is_last = m.link_card.is_none()
                && link_row.is_none()
                && m.reactions.is_empty()
                && !m.has_buttons_inside();
            self.words(m, width, is_last, &mut end, &mut parts);
        }
        if let Some(card) = &m.link_card {
            parts.push(self.link_card(m, card, width));
        }
        if let Some((url, shown)) = link_row {
            let link = row()
                .items_center()
                .gap(4.0)
                .child(icon(Icon::Link.path(), 13.0, P::accent_text()))
                .child(line(&**shown, Size::small(), P::accent_text()));
            parts.push(pressable(link).key("link").on_press(run(open_url(url))));
        }
        if !m.reactions.is_empty() {
            let last = !m.has_buttons_inside();
            parts.push(self.reactions(m, if last { end.take() } else { None }));
        }
        #[cfg(feature = "bot-keyboards")]
        if m.has_buttons_inside() {
            let mut kb = col().gap(4.0);
            for (r_idx, btn_row) in m.inline_keyboard.iter().enumerate() {
                let mut r = row().gap(4.0).key(format!("ikb-r-{r_idx}"));
                for (c_idx, btn) in btn_row.iter().enumerate() {
                    r = r.child(
                        chip_with_icon(None, btn.text.clone(), false)
                            .key(format!("ikb-{r_idx}-{c_idx}"))
                            .on_press(run(Action::PressInlineButton {
                                message_id: m.id,
                                action: btn.action.clone(),
                            })),
                    );
                }
                kb = kb.child(r);
            }
            parts.push(kb.key("inline-keyboard"));
        }
        if let Some(end) = end {
            parts.push(end.element.self_end());
        } else if !inline && !floats {
            parts.push(meta(m).key("meta"));
        }
        parts
    }

    /// The text of `m` and what is quoted in it. If that `is_last` in its bubble, the text ends
    /// with `end`.
    fn words(
        &self,
        m: &MessageVm,
        width: f32,
        is_last: bool,
        end: &mut Option<End>,
        parts: &mut Vec<El>,
    ) {
        if !m.text.text.is_empty() {
            let ends = is_last && m.code_blocks.is_empty() && m.blockquotes.is_empty();
            let end = if ends { end.take() } else { None };
            parts.push(self.message_text(m, width, end));
        }
        parts.extend(
            m.code_blocks
                .iter()
                .map(|block| code_block_card(m.id, block)),
        );
        parts.extend(
            m.blockquotes
                .iter()
                .map(|quoted| self.quote_card(m, quoted)),
        );
    }

    fn album(&self, tiles: &[AlbumTileVm], width: f32, parts: &mut Vec<El>) {
        let places = self.album_places(tiles, width, album::GAP);
        let shown = tiles.iter().zip(&places.tiles).map(|(tile, at)| {
            let (w, h) = (at.width, at.height);
            let tile_el = if let Some(picture) = self.media_picture(&tile.media, (w, h), true) {
                cover(&picture.pixels, w, h, 6.0)
                    .children(picture.coming)
                    .children(selected_over(w, h, [6.0; 4]))
                    .children(
                        self.stop_button(tile.message_id, &tile.media)
                            .map(|button| button.on((w, h))),
                    )
            } else {
                el().w(w)
                    .h(h)
                    .radius(6.0)
                    .fill(P::surface_elevated())
                    .items_center()
                    .justify_center()
                    .child(line(
                        tile.media.kind.label(),
                        Size::small(),
                        P::text_secondary(),
                    ))
            };
            let open = Action::MediaPress(tile.message_id);
            pressable(tile_el)
                .key(format!("album-tile-{}", tile.message_id))
                .label(t!("gui-open"))
                .on_press(run(open))
                .pin(Some(at.left), Some(at.top), None, None)
        });
        let (width, height) = places.size;
        parts.push(el().w(width).h(height).children(shown).key("album"));
    }

    fn media(&self, message_id: i64, media: &MediaVm, width: f32, parts: &mut Vec<El>) {
        let open = Action::MediaPress(message_id);
        if let Some(picture) = self.media_picture(media, media.size, false) {
            let scale = if media.size.0 > 0.0 {
                (width.max(1.0) / media.size.0).min(1.0)
            } else {
                1.0
            };
            let radius = if media.is_sticker { 0.0 } else { 8.0 };
            let (width, height) = (media.size.0 * scale, media.size.1 * scale);
            let shown = contain(&picture.pixels, width, height, radius).children(picture.coming);
            let over = (!media.is_sticker).then(|| selected_over(width, height, [radius; 4]));
            let button = self.stop_button(message_id, media);
            let button = button.map(|button| button.on((width, height)));
            let shown = shown.children(over.flatten()).children(button);
            parts.push(if media.opens_externally {
                pressable(shown)
                    .key("media")
                    .label(t!("gui-open"))
                    .on_press(run(open.clone()))
            } else {
                shown.key("media")
            });
        }
        if let Some(label) = &media.file_label {
            let file = row()
                .items_center()
                .gap(Size::sm())
                .px(8.0)
                .py(5.0)
                .radius(Size::radius())
                .child(line(&**label, Size::small(), P::text_primary()).grow(1.0))
                .child(strong(media.press(), Size::small(), P::accent_text()));
            parts.push(
                pressable(file)
                    .key("file")
                    .fill(P::surface_elevated())
                    .hover_fill(P::surface_hover())
                    .on_press(run(open)),
            );
        }
    }

    /// What `media` is seen as in a box of this `size`: all of it, or it `covers` the box.
    fn media_picture(&self, media: &MediaVm, size: (f32, f32), covers: bool) -> Option<Picture> {
        let still = self.small_picture(media, size.0.max(size.1));
        let still = still.map(|image| image.pixels().clone());
        let moving = media.moving.as_deref();
        self.moving(still, moving, media.pixels, size, covers, Spot::Chat)
    }

    /// The picture that is there before `media` is, to be drawn `size` large at most.
    fn small_picture(&self, media: &MediaVm, size: f32) -> Option<Image> {
        match (&media.image, &media.minithumbnail) {
            (Some(path), _) => self.picture(path, size),
            (None, Some(base64)) => self.preview(base64),
            (None, None) => None,
        }
    }

    /// The styled stretches of the text of `m`.
    fn text_runs(m: &MessageVm) -> Vec<StyledRun> {
        let runs = m.text.runs.iter();
        runs.map(|run| styled_run(run.range.clone(), run.style))
            .collect()
    }

    /// The text of `m` with these `runs`, `width` wide at most.
    fn text_of<'a>(&self, m: &'a MessageVm, runs: &'a [StyledRun], width: f32) -> MessageText<'a> {
        let chat = &self.settings.theme.chat;
        MessageText {
            text: &m.text.text,
            runs,
            spoilers: !m.has_spoiler || m.spoiler_revealed,
            selection: m.text_selection.clone(),
            color: Control::bubble(m.outgoing).style().foreground,
            outgoing: m.outgoing,
            plain_links: chat.links == Links::Plain,
            widest: width,
            fit: chat.fit_text,
            dust: chat.spoilers == Spoilers::Dust,
        }
    }

    /// The text of `m`, `width` wide at most, and what it ends with.
    fn message_text(&self, m: &MessageVm, width: f32, end: Option<End>) -> El {
        let runs = Self::text_runs(m);
        let text = self.text_of(m, &runs, width);
        let message_id = m.id;
        message_text(&text, end, move |text| {
            text.key(text_key(message_id))
                .on_drag(move |app: &mut Self, drag, tx| app.drag_text(message_id, drag, tx))
        })
    }

    /// The reactions to `m`, and what the last row of them ends with.
    fn reactions(&self, m: &MessageVm, end: Option<End>) -> El {
        let pills = self.settings.theme.chat.reactions == Reactions::Pills;
        let reactions = m.reactions.iter().map(|vm| {
            let react = MessageOp::React(vm.emoji.clone());
            let icon = vm.custom.then(|| Icon::Star.path());
            let shown = if pills {
                reaction(&Reaction {
                    icon,
                    emoji: &vm.emoji,
                    count: vm.count,
                    chosen: vm.chosen,
                    outgoing: m.outgoing,
                })
            } else if vm.custom {
                chip_with_icon(icon, vm.count.to_string(), vm.chosen)
            } else {
                chip_with_icon(None, vm.label.clone(), vm.chosen)
            };
            shown
                .key(vm.emoji.to_string())
                .on_press(run(Action::Message(react, m.id)))
        });
        let end = end.map(|end| {
            let room = row().grow(1.0).shrink_by(0.0).self_end().justify_end();
            room.pl(end.gap - Size::reaction_gap()).child(end.element)
        });
        row()
            .key("reactions")
            .flex_wrap()
            .gap(Size::reaction_gap())
            .mt(Size::reaction_margin())
            .ml(-Size::reaction_inset())
            .children(reactions)
            .children(end)
    }

    /// Something the message of `m` quotes, beside a bar of the color `bar`.
    fn quote(&self, bar: Color, clickable: bool, content: El) -> El {
        let behind = match self.settings.theme.chat.quotes {
            Quotes::Plain => Behind::Plain,
            Quotes::Colored => Behind::Bar,
        };
        quote(clickable, bar, behind, content)
    }

    fn reply_quote(&self, m: &MessageVm, reply: &ReplyVm) -> El {
        let floats = self.floats(m);
        let who = reply.sender_seed.map(P::peer);
        let colored = self.settings.theme.chat.quotes == Quotes::Colored;
        let (bar, sender) = match who {
            _ if floats => (P::service_color(), P::service_color()),
            // In a message of the user's own everything is a shade of its color
            _ if colored && m.outgoing => (reply_bar(m), service_color(m)),
            Some(who) if colored => (who, who),
            _ => (reply_bar(m), who.unwrap_or_else(|| service_color(m))),
        };
        let color = if floats { sender } else { P::quote_color() };
        let words = col()
            .gap(Size::quote_line_gap())
            .child(strong_line(&*reply.sender, Size::quote_text(), sender))
            .child(line(&*reply.text, Size::quote_text(), color));
        let clickable = reply.target.is_some();
        let quoted = if floats {
            quote(clickable, bar, Behind::Panel, words)
        } else {
            self.quote(bar, clickable, words)
        };
        let quoted = quoted.key("reply");
        match reply.target {
            Some(target) => quoted.on_press(run(Action::JumpTo {
                message_id: target,
                from: Some(m.id),
            })),
            None => quoted,
        }
    }

    fn quote_card(&self, m: &MessageVm, bq: &BlockquoteVm) -> El {
        let (message_id, index) = (m.id, bq.index);
        let words = paragraph(&*bq.text, Size::quote_text(), P::quote_color());
        let mut body = col().shrink().gap(3.0).child(words);
        if let Some(label) = bq.toggle_label {
            body = body.child(strong(label, Size::quote_text(), service_color(m)));
        }
        self.quote(reply_bar(m), true, body)
            .key(format!("quote-expand-{index}"))
            .on_press(run(Action::ToggleBlockquote { message_id, index }))
    }

    fn link_card(&self, m: &MessageVm, card: &LinkCardVm, width: f32) -> El {
        let words = [
            (&card.site_name, service_color(m), true),
            (&card.title, P::text_primary(), true),
            (&card.description, P::quote_color(), false),
        ];
        let words = words.into_iter().filter(|(words, ..)| !words.is_empty());
        let words = words.map(|(words, color, bold)| {
            if bold {
                strong_paragraph(&**words, Size::quote_text(), color)
            } else {
                paragraph(&**words, Size::quote_text(), color)
            }
        });
        let words = col().shrink().gap(1.0).children(words);
        let width = (width - 17.0).max(1.0);
        let picture = card.thumbnail.as_deref();
        let content = match picture.and_then(|path| self.picture(path, width)) {
            None => words,
            Some(picture) if card.large => {
                let height = (width * 0.55).min(LARGE_THUMBNAIL);
                let over = selected_over(width, height, [6.0; 4]);
                let picture = cover(picture.pixels(), width, height, 6.0);
                words.child(picture.children(over).mt(4.0))
            }
            Some(picture) => {
                let side = SMALL_THUMBNAIL;
                let picture = cover(picture.pixels(), side, side, 6.0);
                let picture = picture.children(selected_over(side, side, [6.0; 4]));
                row().gap(8.0).child(words.grow(1.0)).child(picture)
            }
        };
        self.quote(reply_bar(m), true, content)
            .key("card")
            .on_press(run(open_url(&card.url)))
    }
}

fn open_url(url: &str) -> Action {
    Action::Command(BackendCommand::OpenUrl(url.to_owned()))
}

fn syntax_token_color(kind: SyntaxTokenKind) -> Color {
    match kind {
        SyntaxTokenKind::Keyword => Color::srgb_u8(0xc7, 0x92, 0xea),
        SyntaxTokenKind::String => Color::srgb_u8(0xc3, 0xe8, 0x8d),
        SyntaxTokenKind::Comment => P::text_secondary(),
        SyntaxTokenKind::Number => Color::srgb_u8(0xf7, 0x8c, 0x6c),
        SyntaxTokenKind::Type => Color::srgb_u8(0xff, 0xcb, 0x6b),
        SyntaxTokenKind::Macro => Color::srgb_u8(0x82, 0xaa, 0xff),
        SyntaxTokenKind::DiffAdd => Color::srgb_u8(0x81, 0xc7, 0x84),
        SyntaxTokenKind::DiffDel => P::danger(),
        SyntaxTokenKind::Punctuation | SyntaxTokenKind::Plain => P::text_primary(),
    }
}

fn code_block_card(message_id: i64, block: &CodeBlockVm) -> El {
    let idx = block.index;
    let header = row()
        .w_full()
        .items_center()
        .justify_between()
        .px(8.0)
        .py(4.0)
        .fill(P::surface_elevated())
        .child(strong(
            block.header.clone(),
            Size::small(),
            P::accent_text(),
        ))
        .child(
            text_button(block.copy_label, ButtonKind::Plain)
                .key(format!("copy-code-{message_id}-{idx}"))
                .on_press(run(Action::CopyCodeBlock {
                    message_id,
                    index: idx,
                })),
        );
    let mut lines_col = col().w_full().px(8.0).py(6.0).gap(2.0);
    for (line_idx, line_tokens) in
        tgrs_core::syntax::split_spans_by_line(&block.code, &block.tokens)
            .into_iter()
            .enumerate()
    {
        let mut line_row = row().flex_wrap();
        if line_tokens.is_empty() {
            line_row = line_row.child(text(" ", Typeface::code(), P::text_primary()));
        } else {
            for (slice, kind) in line_tokens {
                line_row = line_row.child(text(slice, Typeface::code(), syntax_token_color(kind)));
            }
        }
        lines_col = lines_col.child(line_row.key(format!("code-line-{line_idx}")));
    }
    col()
        .key(format!("code-block-{idx}"))
        .w_full()
        .radius(6.0)
        .fill(P::surface())
        .border(1.0, P::border())
        .child(header)
        .child(lines_col)
}

fn selection_bar(place: El, vm: SelectionBarVm, look: SelectionBar) -> El {
    let press = |button: El, op: SelectionOp| button.key(op.name()).on_press(run(op.action()));
    let buttons = vm.buttons(look);
    let cancel = vm.cancel(look);
    let space = el().grow(1.0);
    if look == SelectionBar::Filled {
        let last = buttons.len().saturating_sub(1);
        let buttons = buttons.into_iter().enumerate().map(|(at, button)| {
            let count = button.count.unwrap_or_default();
            let shown = selection_button(&button.label, &count, [at == 0, at == last]);
            press(shown, button.op)
        });
        let cancel = press(selection_cancel(&cancel.label), cancel.op);
        let gap = Size::selection_gap();
        let place = place.px(gap).gap(gap).children(buttons);
        return place.child(space).child(cancel);
    }
    let button = |button: SelectionButtonVm| {
        let kind = match button.op {
            SelectionOp::Forward => ButtonKind::Primary,
            SelectionOp::Copy => ButtonKind::Plain,
            SelectionOp::Delete => ButtonKind::Danger,
            SelectionOp::Cancel => ButtonKind::Quiet,
        };
        press(text_button(button.label, kind), button.op)
    };
    let place = place.px(14.0).gap(10.0);
    let place = place.children(buttons.into_iter().map(button));
    place.child(space).child(button(cancel))
}

fn chat_header(
    place: El,
    h: ChatHeaderVm,
    [mut before, after]: [Vec<El>; 2],
    narrow_back: bool,
) -> El {
    if narrow_back {
        before.insert(
            0,
            icon_button(Icon::Back.path(), false)
                .key("narrow-back")
                .on_press(run(Action::NarrowBack)),
        );
    }
    let color = if h.subtitle_active {
        P::accent_text()
    } else {
        P::text_secondary()
    };
    let gap = if before.is_empty() { 0.0 } else { 8.0 };
    let title = titles(h.title, h.subtitle, color);
    let title = title.gap(Size::header_line_gap()).ml(gap);
    place
        .pl(Size::header_left())
        .pr(Size::header_right())
        .gap(Size::header_gap())
        .children(before)
        .child(title)
        .children(after)
}

fn pinned_strip(place: El, vm: PinnedStripVm) -> El {
    let bar = if vm.parts {
        pinned_bar_of(vm.count - 1 - vm.index, vm.count)
    } else {
        pinned_bar()
    };
    let (size, action) = if vm.hides {
        (Size::strip_button(), Action::HidePinned)
    } else {
        (Size::pinned_list(), Action::Open(Open::PinnedMessages))
    };
    let button = strip_button(vm.icon.path(), size).key("all-pinned");
    let button = button.on_press(run(action));
    strip::pinned(place, bar, &vm.label, &vm.snippet, button)
        .key("pinned")
        .on_press(run(Action::CyclePinned))
}

/// The buttons over the timeline's corner, as `look` says: unread reactions, unread mentions, and
/// down/return.
fn corner(vm: &CornerVm, look: CornerButtons) -> Vec<El> {
    let buttons = vm.buttons(look).into_iter().zip(0_u8..);
    let shown = buttons.map(|(vm, at)| {
        let button = corner_button(CornerButton {
            name: vm.name,
            face: match vm.face {
                CornerFace::Sign(sign) => corner_button::CornerFace::Sign(sign),
                CornerFace::Icon(icon) => corner_button::CornerFace::Icon(icon.path()),
            },
            accent: vm.accent,
            count: vm.count,
            count_on_top: look == CornerButtons::Icons,
        });
        let action = vm.action;
        let button = match action.clone() {
            Action::ScrollDownOrReturn(_) => {
                button.on_press(|app: &mut TelegramApp, tx: &mut Tx| {
                    app.dispatch(Action::ScrollDownOrReturn(tx.mods().ctrl));
                })
            }
            action => button.on_press(run(action)),
        };
        let above = f32::from(at) * (Size::corner_button() + Size::corner_gap());
        let up = Some(Size::corner_bottom() + above);
        let under = matches!(action, Action::ScrollDownOrReturn(_));
        sliding::corner(button, under).pin(None, None, Some(Size::corner_right()), up)
    });
    shown.collect()
}

/// The color of the bar beside something quoted in the message.
fn reply_bar(m: &MessageVm) -> Color {
    if m.outgoing {
        P::reply_bar_out()
    } else {
        P::reply_bar_in()
    }
}

/// The color of who the message is forwarded from, and the like.
fn service_color(m: &MessageVm) -> Color {
    if m.outgoing {
        P::from_out()
    } else {
        P::from_in()
    }
}

/// The time and what happened to the message, at the bubble's right.
fn meta(m: &MessageVm) -> El {
    let color = if m.bare {
        P::text_primary()
    } else if m.outgoing {
        P::meta_out()
    } else {
        P::meta_in()
    };
    let marked = if m.bare { color } else { P::message_sent() };
    let line = message_time(&m.time, marks(m.read), color, marked);
    if m.bare {
        let pill = el().px(7.0).py(1.0).radius(10.0).fill(P::date_pill());
        pill.child(line).self_end()
    } else {
        line.self_end()
    }
}

#[cfg(test)]
mod tests;
